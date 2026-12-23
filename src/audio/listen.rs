//! Listening to what the system plays, or to a microphone: opening a
//! capture, and keeping one going while devices come and go.
//!
//! A capture belongs to the device it was opened on. Once headphones are
//! plugged in the system plays through those, and all there is to capture
//! of the speakers is their silence, so the new output is captured instead.
//! It shows by the output that the volume's thread last found
//! (volume/mod.rs), which is not the one that is captured then. (Windows
//! also says that the capture before is over.)
//!
//! A microphone is not given up for another. It goes on hearing the room
//! when another becomes the default, and to open that of a Bluetooth
//! headset would spoil what its wearer listens to. (On Linux that is for
//! the sound server to say, which leads a capture of the default microphone
//! to another by itself.)

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{DeviceId, ErrorKind, FromSample, Sample, SampleFormat, SizedSample, StreamConfig};

use super::ring::Tap;
use super::volume::Found;
use super::{device_name, for_format, output_host};
use crate::support::Support;

/// What to listen to.
#[derive(Clone, Debug, PartialEq)]
pub enum Wanted {
    /// What the system plays, through whichever output that is. Where that
    /// cannot be had it may be an input instead (`or_input`), if someone
    /// asks for it: the default one on Linux, where no sound server offers a
    /// monitor source, and those of the output itself on a Mac (`find`).
    System { or_input: bool },
    /// The microphone of this id, or the default one.
    Mic(Option<DeviceId>),
}

/// Why there is nothing to listen to where there was.
const GONE: &str = "The capture device went away";

impl Wanted {
    /// What to open in the place of a capture of this that is lost, which
    /// was of the device `id`: nothing that was not asked for.
    fn again(&self, as_asked: bool, id: Option<DeviceId>) -> Self {
        match self {
            Wanted::System { .. } => Wanted::System { or_input: !as_asked },
            Wanted::Mic(_) => Wanted::Mic(id),
        }
    }
}

/// A capture that was opened.
pub struct Opened {
    /// The name of its device.
    pub name: String,
    /// False where an input stands in for what the system plays.
    pub as_asked: bool,
    rate: u32,
    /// The id of the output it is of (`output_id`), where it is of one.
    output: Option<String>,
    /// What to open in its place, should it be lost.
    next: Wanted,
}

impl Opened {
    /// Whether the system plays through another output now, by what was
    /// `found` last. (Found before `since`, when this one was opened, it may
    /// be the output before.)
    fn is_left(&self, found: Option<Found>, since: Instant) -> bool {
        let Some((of, found)) = self.output.as_deref().zip(found) else {
            return false;
        };
        found.at > since && *found.id != *of
    }
}

/// What a capture's callbacks share with the rest of the program.
#[derive(Default)]
struct Line {
    /// Where its sound goes, while it is listened to. (A piece is handed over
    /// under this lock, so that none is on its way once the line is cut: the
    /// tap takes one writer at a time.)
    to: Mutex<Option<Arc<Tap>>>,
    /// Whether the capture is over, whatever the reason.
    dead: AtomicBool,
}

impl Line {
    /// Hand over a piece of sound, on the sound system's thread, which is
    /// never kept waiting: one that comes just as the line is laid or cut is
    /// let go.
    fn give(&self, sound: &[f32], channels: usize) {
        if let Ok(to) = self.to.try_lock()
            && let Some(tap) = &*to
        {
            tap.push_interleaved(sound, channels);
        }
    }

    fn lead(&self, to: Option<Arc<Tap>>) {
        *self.to.lock().unwrap_or_else(PoisonError::into_inner) = to;
    }
}

fn input_stream<T>(device: &cpal::Device, config: StreamConfig, line: &Arc<Line>) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels.max(1) as usize;
    let mut scratch: Vec<f32> = Vec::with_capacity(16384);
    let (line, on_error) = (line.clone(), line.clone());
    device.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            scratch.clear();
            scratch.extend(data.iter().map(|&s| f32::from_sample(s)));
            line.give(&scratch, channels);
        },
        move |err: cpal::Error| match err.kind() {
            ErrorKind::Xrun | ErrorKind::RealtimeDenied => log::debug!("audio input: {err}"),
            // (`DeviceChanged` too: the system has led the capture to another
            // device, and which one to go on with is for `follow` to say.)
            _ => {
                log::warn!("audio input failed: {err}");
                on_error.dead.store(true, Ordering::Relaxed);
            }
        },
        None,
    )
}

/// What a sound server adds to an output's name for its monitor's.
const MONITOR: &str = ".monitor";

/// The monitor source of the default output: whatever the system is playing.
/// `None` if there is no PulseAudio-compatible sound server to ask.
fn output_monitor() -> Option<cpal::Device> {
    #[cfg(target_os = "linux")]
    {
        let host = cpal::host_from_id(cpal::HostId::PulseAudio).ok()?;
        let monitor = output_id(&host)? + MONITOR;
        host.input_devices()
            .ok()?
            .find(|d| d.id().is_ok_and(|id| id.id() == monitor))
    }
    #[cfg(not(target_os = "linux"))]
    None
}

/// What tells the device the system plays through now from any other.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn output_id(host: &cpal::Host) -> Option<String> {
    Some(host.default_output_device()?.id().ok()?.id().to_string())
}

/// The microphone of this id, or the default one.
fn microphone(id: Option<&DeviceId>) -> Result<cpal::Device, &'static str> {
    let host = output_host();
    let default = || host.default_input_device().ok_or("No audio input device found");
    if cfg!(target_os = "linux") {
        // (Always ALSA's default: the sound server chooses.)
        return default();
    }
    if let Some(id) = id {
        return host.device_by_id(id).ok_or(GONE);
    }
    // The default one by its id as well: a capture of "the default input"
    // goes on from another microphone, or is over, once that is the default.
    let default = default()?;
    let itself = default.id().ok().and_then(|id| host.device_by_id(&id));
    Ok(itself.unwrap_or(default))
}

/// Windows (WASAPI) and macOS 14.6+ can record an output device directly.
/// On Linux the sound server exposes a "monitor" source for each output
/// instead.
const DIRECT: bool = !cfg!(target_os = "linux");

/// The device to capture, and whether it is what is `wanted` or only the
/// nearest to it there is.
fn find(wanted: &Wanted) -> Result<(cpal::Device, bool), String> {
    Ok(match wanted {
        Wanted::Mic(id) => (microphone(id.as_ref())?, true),
        Wanted::System { or_input } => {
            let output = match DIRECT {
                true => output_host().default_output_device(),
                false => output_monitor(),
            };
            match output {
                None if *or_input && !DIRECT => (microphone(None)?, false),
                None => return Err("No audio output device to capture".into()),
                // cpal records what a Mac's output plays only where that
                // has no inputs of its own, as an audio interface or a
                // headset may have: it records those otherwise. (A virtual
                // device gives back as its input what it is played.)
                #[cfg(target_os = "macos")]
                Some(output) if output.supports_input() && !super::volume::output_is_virtual() => {
                    if !or_input {
                        let name = device_name(&output);
                        return Err(format!("{name} also has inputs, and only those can be heard"));
                    }
                    (output, false)
                }
                Some(output) => (output, true),
            }
        }
    })
}

/// Whether what the system plays can be heard as such, with no input in its
/// place, which is not something to open without being asked.
pub fn hears_system() -> bool {
    Support::detect().system_audio.is_ok() && find(&Wanted::System { or_input: false }).is_ok()
}

/// Open what is `wanted`, its sound to go down `line`. How long that takes
/// is up to the system. (Of what the system plays on Linux, the first sound
/// is waited for.)
fn open(wanted: &Wanted, line: &Arc<Line>) -> Result<(cpal::Stream, Opened), String> {
    let system = matches!(wanted, Wanted::System { .. });
    // On a Mac without process taps, the functions cpal would call are
    // missing. Weak linking (build.rs) lets the program start there, but
    // calling one would crash it.
    if system && let Err(needs) = Support::detect().system_audio {
        return Err(format!("System audio needs {needs}"));
    }
    let (device, as_asked) = find(wanted)?;
    // (Before it is opened, so that it shows if the system plays through
    // another by the time it is.)
    let id = device.id().ok();
    let output = system && as_asked;
    let supported = match output && DIRECT {
        true => device.default_output_config(),
        false => device.default_input_config(),
    }
    .map_err(|e| e.to_string())?;
    let format = supported.sample_format();
    let mut config: StreamConfig = supported.into();
    let rate = config.sample_rate;
    // Ask for the sound in pieces of about 10 ms. Left to choose, a
    // sound server hands a recording over in pieces of up to a second
    // or two, and the picture trails the music by as much.
    if output && !DIRECT {
        config.buffer_size = cpal::BufferSize::Fixed((rate / 100).max(64));
    }
    let stream = for_format!(format, input_stream(&device, config, line))
        .map_err(|e| format!("Could not start capture: {e}"))?;
    stream.play().map_err(|e| e.to_string())?;
    let name = device_name(&device);
    log::info!("capturing {name} @ {rate} Hz");
    // (Where an input stands in, on a Mac it is still the output's own.)
    let of = id.as_ref().filter(|_| output || system && DIRECT).map(|id| id.id());
    let opened = Opened {
        name,
        as_asked,
        rate,
        output: of.map(|of| of.strip_suffix(MONITOR).unwrap_or(of).to_string()),
        next: wanted.again(as_asked, id),
    };
    Ok((stream, opened))
}

/// A capture, with a thread of its own on which it is opened, held and
/// closed: to open or close one may take the system longer than the picture
/// can wait. Dropped, it is unheard from then on, and closed there. (One
/// that is still being opened, once it is open.)
pub struct Capture {
    line: Arc<Line>,
    /// What comes of opening it.
    answer: Receiver<Result<Opened, String>>,
    /// The thread holds the capture for as long as this is there.
    _hold: Sender<()>,
}

impl Capture {
    /// Have `open` open one.
    fn begin<S>(open: impl FnOnce(&Arc<Line>) -> Result<(S, Opened), String> + Send + 'static) -> Self {
        let line = Arc::new(Line::default());
        let (tell, answer) = mpsc::channel();
        let (hold, held) = mpsc::channel();
        let theirs = line.clone();
        // (Where no thread can be had, there is no one left to answer.)
        let _ = std::thread::Builder::new()
            .name("capture".into())
            .spawn(move || match open(&theirs) {
                Ok((stream, opened)) => {
                    let _ = tell.send(Ok(opened));
                    let _ = held.recv();
                    drop(stream);
                }
                Err(why) => {
                    let _ = tell.send(Err(why));
                }
            });
        Self {
            line,
            answer,
            _hold: hold,
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.line.lead(None);
    }
}

/// Where the listening stands.
#[derive(Default)]
enum State {
    #[default]
    Off,
    On {
        capture: Capture,
        opened: Opened,
        since: Instant,
    },
    /// What was listened to is gone, and another is to be opened when due.
    Lost { wanted: Wanted, due: Instant },
    Opening {
        capture: Capture,
        wanted: Wanted,
        since: Instant,
    },
}

/// Listens to one capture at a time, and keeps on listening.
pub struct Listening {
    tap: Arc<Tap>,
    /// Begins to open what is wanted.
    begin: Box<dyn Fn(Wanted) -> Capture>,
    state: State,
    /// How often it was tried to open one again, since one last stayed.
    tries: u32,
}

const NO_ANSWER: &str = "The sound system does not answer";

impl Listening {
    /// How often it is tried before it is given up: at once, and then so
    /// far apart, for as long as a device may take to come back (a headset
    /// that changes its mode, a sound server that begins again).
    const TRIES: u32 = 8;
    const APART: Duration = Duration::from_millis(750);
    /// How long a capture runs before it is taken to stay.
    const STAYS: Duration = Duration::from_secs(5);
    /// How long the system has for opening one. (A Mac has longer where
    /// someone asks for it. It may then ask them whether it may, and wait
    /// for as long as they take to answer.)
    const PATIENCE: Duration = Duration::from_secs(5);
    const BY_HAND: Duration = if cfg!(target_os = "macos") {
        Duration::from_secs(600)
    } else {
        Self::PATIENCE
    };

    pub fn new(tap: Arc<Tap>) -> Self {
        Self::with(tap, |wanted| Capture::begin(move |line| open(&wanted, line)))
    }

    fn with(tap: Arc<Tap>, begin: impl Fn(Wanted) -> Capture + 'static) -> Self {
        Self {
            tap,
            begin: Box::new(begin),
            state: State::Off,
            tries: 0,
        }
    }

    /// Open what is `wanted`, and wait until it is open, which the picture
    /// does too: only where someone asks for it. (What is heard meanwhile
    /// goes on, until `hear`.)
    pub fn open(&self, wanted: Wanted) -> Result<(Capture, Opened), String> {
        let capture = (self.begin)(wanted);
        let opened = capture.answer.recv_timeout(Self::BY_HAND).map_err(|_| NO_ANSWER)??;
        Ok((capture, opened))
    }

    /// Listen to this one, and to no other.
    pub fn hear(&mut self, capture: Capture, opened: Opened, now: Instant) {
        // (The one before is cut off first: the tap takes one writer.)
        self.state = State::Off;
        self.tap.set_rate(opened.rate);
        capture.line.lead(Some(self.tap.clone()));
        self.state = State::On {
            capture,
            opened,
            since: now,
        };
    }

    pub fn stop(&mut self) {
        (self.state, self.tries) = (State::Off, 0);
    }

    /// Go on listening where the capture is over, or the system was `found`
    /// to play through another output. Returns the name of what is listened
    /// to instead, once it is, or why nothing is any more. Call once per
    /// frame.
    pub fn follow(&mut self, now: Instant, found: Option<Found>) -> Option<Result<String, String>> {
        match std::mem::take(&mut self.state) {
            State::On { capture, opened, since } => {
                let left = opened.is_left(found, since);
                if !left && !capture.line.dead.load(Ordering::Relaxed) {
                    self.state = State::On { capture, opened, since };
                    return None;
                }
                // (One left for another output has not failed.)
                if left || now.duration_since(since) >= Self::STAYS {
                    self.tries = 0;
                }
                self.lost(opened.next, GONE.into(), now)
            }
            State::Lost { wanted, due } if now >= due => {
                self.state = State::Opening {
                    capture: (self.begin)(wanted.clone()),
                    wanted,
                    since: now,
                };
                None
            }
            State::Opening { capture, wanted, since } => match capture.answer.try_recv() {
                Ok(Ok(opened)) => {
                    let name = opened.name.clone();
                    self.hear(capture, opened, now);
                    Some(Ok(name))
                }
                Ok(Err(why)) => self.lost(wanted, why, now),
                Err(TryRecvError::Empty)
                    if !capture.line.dead.load(Ordering::Relaxed) && now.duration_since(since) < Self::PATIENCE =>
                {
                    self.state = State::Opening { capture, wanted, since };
                    None
                }
                Err(_) => self.lost(wanted, NO_ANSWER.into(), now),
            },
            state => {
                self.state = state;
                None
            }
        }
    }

    /// Have what is `wanted` opened again, or give up.
    fn lost(&mut self, wanted: Wanted, why: String, now: Instant) -> Option<Result<String, String>> {
        if self.tries == Self::TRIES {
            self.stop();
            return Some(Err(format!("Stopped listening · {why}")));
        }
        let pause = if self.tries == 0 { Duration::ZERO } else { Self::APART };
        self.tries += 1;
        self.state = State::Lost {
            wanted,
            due: now + pause,
        };
        None
    }
}

#[cfg(test)]
mod tests {
    use super::super::{AudioEvent, Engine, Source};
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::thread::{self, ThreadId};

    const SYSTEM: Wanted = Wanted::System { or_input: false };
    const FRAME: Duration = Duration::from_millis(16);
    const MINUTE: Duration = Duration::from_secs(60);

    /// A capture of the output of this name.
    fn of(output: &str) -> Opened {
        Opened {
            name: output.into(),
            as_asked: true,
            rate: 44_100,
            output: Some(output.into()),
            next: SYSTEM,
        }
    }

    /// The far end of a capture that was begun.
    struct Begun {
        wanted: Wanted,
        line: Arc<Line>,
        answer: Sender<Result<Opened, String>>,
        held: Receiver<()>,
    }

    impl Begun {
        fn is_held(&self) -> bool {
            self.held.try_recv() == Err(TryRecvError::Empty)
        }
    }

    /// A program that listens on a pretend system, whose captures open when
    /// the test says so.
    struct Desk {
        listening: Listening,
        tap: Arc<Tap>,
        /// Every capture that was begun, in order.
        begun: Rc<RefCell<Vec<Begun>>>,
        now: Instant,
    }

    impl Desk {
        /// Listening to `opened`, if to anything.
        fn new(opened: Option<Opened>) -> Self {
            let (tap, begun) = (Arc::new(Tap::new()), Rc::new(RefCell::new(Vec::new())));
            let theirs = begun.clone();
            let listening = Listening::with(tap.clone(), move |wanted| {
                let (line, (answer, answered), (hold, held)) = (Arc::default(), mpsc::channel(), mpsc::channel());
                let capture = Capture {
                    line: Arc::clone(&line),
                    answer: answered,
                    _hold: hold,
                };
                theirs.borrow_mut().push(Begun {
                    wanted,
                    line,
                    answer,
                    held,
                });
                capture
            });
            let mut desk = Self {
                listening,
                tap,
                begun,
                now: Instant::now(),
            };
            if let Some(opened) = opened {
                let capture = (desk.listening.begin)(opened.next.clone());
                desk.listening.hear(capture, opened, desk.now);
            }
            desk
        }

        /// A frame of the picture, so long after the last.
        fn frame(&mut self, after: Duration) -> Option<Result<String, String>> {
            self.now += after;
            self.listening.follow(self.now, None)
        }

        fn last<T>(&self, of: impl FnOnce(&Begun) -> T) -> T {
            of(self.begun.borrow().last().expect("one that was begun"))
        }

        fn count(&self) -> usize {
            self.begun.borrow().len()
        }

        /// The one under way is over.
        fn lose(&self) {
            self.last(|begun| begun.line.dead.store(true, Ordering::Relaxed));
        }

        fn answer(&self, answer: Result<Opened, &str>) {
            self.last(|begun| begun.answer.send(answer.map_err(String::from)).expect("someone waits"));
        }
    }

    #[test]
    fn what_is_lost_is_opened_again_at_once() {
        let mut desk = Desk::new(Some(of("speakers")));
        // Headphones plugged in, and out again, all evening.
        for name in ["headphones", "speakers"].repeat(20) {
            let before = desk.count();
            assert_eq!(desk.frame(MINUTE), None);
            assert_eq!(desk.count(), before, "nothing was lost yet");
            desk.lose();
            assert_eq!(desk.frame(FRAME), None);
            assert_eq!(desk.frame(FRAME), None);
            assert_eq!(desk.count(), before + 1);
            assert!(!desk.begun.borrow()[before - 1].is_held());
            assert_eq!(desk.frame(FRAME), None, "it is not open yet");
            desk.answer(Ok(of(name)));
            assert_eq!(desk.frame(FRAME), Some(Ok(name.into())));
            assert_eq!(desk.count(), before + 1, "once");
        }
    }

    #[test]
    fn it_is_given_up_after_some_seconds_and_the_reason_told() {
        // It opens each time and is over at once, or it does not open.
        for opens in [true, false] {
            let mut desk = Desk::new(Some(of("speakers")));
            desk.now += MINUTE;
            desk.lose();
            let (from, mut told) = (desk.now, None);
            while !matches!(told, Some(Err(_))) {
                let before = desk.count();
                told = desk.frame(FRAME);
                if desk.count() > before && opens {
                    desk.answer(Ok(of("speakers")));
                    desk.lose();
                } else if desk.count() > before {
                    desk.answer(Err("No sound output"));
                }
                assert!(desk.now - from < MINUTE, "it is tried for ever");
            }
            assert_eq!(desk.count() - 1, Listening::TRIES as usize);
            assert!((4.0..8.0).contains(&(desk.now - from).as_secs_f32()));
            let why = if opens { GONE } else { "No sound output" };
            assert_eq!(told, Some(Err(format!("Stopped listening · {why}"))));
            assert_eq!(desk.frame(MINUTE), None);
            assert_eq!(desk.count() - 1, Listening::TRIES as usize, "tried on");
        }
    }

    #[test]
    fn the_next_try_is_so_long_after_the_end_of_the_last() {
        let mut desk = Desk::new(Some(of("speakers")));
        desk.lose();
        desk.frame(FRAME);
        desk.frame(FRAME);
        // (A system that takes its time to say no.)
        assert_eq!(desk.frame(Duration::from_secs(4)), None);
        desk.answer(Err("No sound output"));
        assert_eq!(desk.frame(FRAME), None);
        let before = desk.count();
        desk.frame(Listening::APART - FRAME);
        assert_eq!(desk.count(), before);
        desk.frame(FRAME);
        assert_eq!(desk.count(), before + 1);
    }

    #[test]
    fn a_system_that_does_not_answer_is_asked_again() {
        let mut desk = Desk::new(Some(of("speakers")));
        desk.lose();
        desk.frame(FRAME);
        desk.frame(FRAME);
        desk.frame(Listening::PATIENCE - FRAME);
        assert!(desk.last(Begun::is_held));
        assert_eq!(desk.frame(FRAME), None);
        assert!(!desk.last(Begun::is_held));
        let before = desk.count();
        desk.frame(Listening::APART);
        assert_eq!(desk.count(), before + 1);
        // One that opens after all is none that is waited for.
        let late = &desk.begun.borrow()[before - 1];
        assert!(late.answer.send(Ok(of("speakers"))).is_err());
        late.line.give(&[1.0; 8], 2);
        assert_eq!(desk.tap.written(), 0);
    }

    #[test]
    fn one_that_is_over_before_it_is_open_is_not_waited_for() {
        let mut desk = Desk::new(Some(of("speakers")));
        for count in [2, 3] {
            desk.lose();
            desk.frame(FRAME);
            desk.frame(Listening::APART);
            assert_eq!(desk.count(), count);
        }
    }

    #[test]
    fn another_output_is_followed() {
        let (before, after) = (Duration::ZERO, Duration::from_secs(1));
        for (of_output, found, at, follows) in [
            (Some("speakers"), "speakers", after, false),
            (Some("speakers"), "headphones", after, true),
            // (Found while the speakers were not captured yet.)
            (Some("speakers"), "headphones", before, false),
            // (A microphone, or what stands in for the system's sound.)
            (None, "headphones", after, false),
        ] {
            let output = of_output.map(String::from);
            let mut desk = Desk::new(Some(Opened {
                output,
                ..of("speakers")
            }));
            let found = Found {
                id: found.into(),
                at: desk.now + at,
            };
            desk.now += after;
            for _ in 0..2 {
                assert_eq!(desk.listening.follow(desk.now, Some(found.clone())), None);
            }
            assert_eq!(desk.count() == 2, follows, "{of_output:?}, then {found:?}");
        }
    }

    #[test]
    fn it_is_followed_however_often() {
        let mut desk = Desk::new(Some(of("speakers")));
        // Someone tries one output after the other.
        for name in ["headphones", "speakers"].repeat(20) {
            desk.now += FRAME;
            let found = Found {
                id: name.into(),
                at: desk.now,
            };
            assert_eq!(desk.listening.follow(desk.now, Some(found)), None);
            assert_eq!(desk.frame(FRAME), None);
            desk.answer(Ok(of(name)));
            assert_eq!(desk.frame(FRAME), Some(Ok(name.into())));
        }
    }

    #[test]
    fn nothing_is_opened_that_was_not_asked_for() {
        let id = || Some(DeviceId::new(cpal::ALL_HOSTS[0], "a desk's"));
        // What the system plays is no reason to open a microphone, unless
        // one had to stand in for it from the start.
        let or_input = Wanted::System { or_input: true };
        assert_eq!(or_input.again(true, id()), SYSTEM);
        assert_eq!(SYSTEM.again(true, id()), SYSTEM);
        assert_eq!(or_input.again(false, id()), or_input);
        // A microphone is no reason to open another.
        assert_eq!(Wanted::Mic(None).again(true, id()), Wanted::Mic(id()));
        for next in [SYSTEM, or_input, Wanted::Mic(id())] {
            let mut desk = Desk::new(Some(Opened { next, ..of("speakers") }));
            desk.lose();
            for _ in 0..4 {
                desk.frame(MINUTE);
                desk.last(|begun| begun.answer.send(Err("gone".into())).ok());
            }
            let begun = desk.begun.borrow();
            assert!(begun.len() > 2 && begun.iter().all(|b| b.wanted == begun[0].wanted));
        }
    }

    #[test]
    #[cfg(not(target_os = "linux"))]
    fn a_microphone_is_told_by_its_id() {
        // (Whichever this machine has, if any.)
        let id = |mic: Option<cpal::Device>| mic.and_then(|mic| mic.id().ok());
        let default = id(output_host().default_input_device());
        assert_eq!(id(microphone(None).ok()), default);
        assert_eq!(id(microphone(default.as_ref()).ok()), default);
        let unknown = DeviceId::new(cpal::ALL_HOSTS[0], "a desk's");
        assert_eq!(microphone(Some(&unknown)).err(), Some(GONE));
    }

    #[test]
    fn only_what_is_listened_to_is_heard() {
        let mut desk = Desk::new(None);
        let say = |i: usize| desk.begun.borrow()[i].line.give(&[0.5; 20], 2);
        let begin = |desk: &Desk| (desk.listening.begin)(SYSTEM);
        let (first, second) = (begin(&desk), begin(&desk));
        say(0);
        assert_eq!(desk.tap.written(), 0);
        desk.listening.hear(first, of("speakers"), desk.now);
        assert_eq!(desk.tap.rate(), 44_100);
        say(0);
        say(1);
        assert_eq!(desk.tap.written(), 10);
        desk.listening.hear(second, of("headphones"), desk.now);
        say(0);
        say(1);
        assert_eq!(desk.tap.written(), 20);
        desk.listening.stop();
        say(1);
        assert_eq!(desk.tap.written(), 20);
    }

    #[test]
    fn the_engine_says_what_is_heard_now_and_when_nothing_is() {
        let mut engine = Engine::new();
        let line: Arc<Line> = Arc::default();
        let theirs = line.clone();
        let answers = [
            Err("No sound output".to_string()),
            Ok(of("speakers")),
            Ok(of("headphones")),
        ];
        let answers = RefCell::new(answers.into_iter());
        engine.listening = Listening::with(engine.tap.clone(), move |_| {
            let ((tell, answer), (hold, _)) = (mpsc::channel(), mpsc::channel());
            tell.send(answers.borrow_mut().next().expect("an answer")).unwrap();
            Capture {
                line: theirs.clone(),
                answer,
                _hold: hold,
            }
        });
        // What plays goes on until there is something else to hear.
        engine.source = Source::Demo;
        assert_eq!(engine.start_capture(true), Err("No sound output".into()));
        assert_eq!(engine.source, Source::Demo);
        assert_eq!(engine.start_capture(true), Ok(("speakers".into(), true)));
        assert_eq!(engine.source, Source::System);
        assert!(engine.poll(None).is_empty());
        let found = Some(Found {
            id: "headphones".into(),
            at: Instant::now() + MINUTE,
        });
        let events: Vec<_> = (0..4).flat_map(|_| engine.poll(found.clone())).collect();
        assert!(matches!(&events[..], [AudioEvent::Moved(name)] if name == "headphones"));
        // (Lost once more than it is tried to open it again.)
        engine.listening.tries = Listening::TRIES;
        line.dead.store(true, Ordering::Relaxed);
        let events = engine.poll(None);
        assert!(matches!(&events[..], [AudioEvent::DeviceLost(why)] if why.starts_with("Stopped listening")));
        assert_eq!(engine.source, Source::None);
    }

    /// A stream that says where it was closed.
    struct Stream(Sender<ThreadId>);

    impl Drop for Stream {
        fn drop(&mut self) {
            let _ = self.0.send(thread::current().id());
        }
    }

    #[test]
    fn a_capture_is_opened_and_closed_on_its_own_thread() {
        const LONG: Duration = Duration::from_secs(20);
        for late in [false, true] {
            let ((tell, told), (go, gone)) = (mpsc::channel(), mpsc::channel());
            let capture = Capture::begin(move |_| {
                let _: Result<(), _> = gone.recv();
                let _ = tell.send(thread::current().id());
                Ok((Stream(tell), of("speakers")))
            });
            let mut capture = Some(capture);
            if late {
                // Let go of before it is open, with no wait for it.
                capture = None;
            }
            go.send(()).expect("the thread waits");
            let opened = told.recv_timeout(LONG).expect("it is opened");
            if let Some(capture) = capture {
                assert!(capture.answer.recv_timeout(LONG).is_ok_and(|answer| answer.is_ok()));
                let closed = told.recv_timeout(Duration::from_millis(50));
                assert!(closed.is_err(), "it is held");
            }
            assert_eq!(told.recv_timeout(LONG), Ok(opened));
            assert_ne!(opened, thread::current().id());
        }
    }
}
