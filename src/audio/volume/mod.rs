//! The system's own volume: how loud the default sound output is set, and
//! whether it is muted.
//!
//! While buttercandy listens (to what the system plays, or to the
//! microphone) it plays nothing itself, so its own volume has nothing to
//! act on. The volume slider, the mute button and the arrow keys then show
//! and set the system's volume instead, as the system's own slider would:
//! the level runs 0..1 over the same range, and a change made anywhere
//! else (the keyboard's volume keys, the system's settings) shows here too.
//!
//! The system is asked from a thread of its own, since each system answers
//! in its own time: a sound server over a socket on Linux (pulse.rs), Core
//! Audio on macOS (coreaudio.rs), the audio endpoint on Windows
//! (wasapi.rs). The thread looks a few times a second while it is being
//! [watched](SystemVolume::watch), and not at all otherwise. Nothing here
//! changes the system's volume unless it is told to.
//!
//! The thread asks for the default output each time it looks, so it also
//! says which that is: what is captured of the system has to follow it
//! (listen.rs).

#[cfg(target_os = "macos")]
mod coreaudio;
#[cfg(target_os = "linux")]
mod pulse;
#[cfg(windows)]
mod wasapi;

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How the output is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// 0..1, as the system's own volume slider shows it.
    pub volume: f32,
    pub muted: bool,
    /// Whether the output can be muted apart from its volume. Where it
    /// cannot, muting is turning it down to nothing.
    pub can_mute: bool,
}

/// Why the system's volume cannot be shown or set: words for a tip.
pub type Unavailable = &'static str;

/// Before the system has answered for the first time.
const NOT_READ: Unavailable = "Reading the system volume…";
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
const UNSUPPORTED: Unavailable = "The system volume cannot be set from here on this system";

/// How often the system is asked while being watched. A change made
/// somewhere else shows within this long.
const LOOK_EVERY: Duration = Duration::from_millis(200);
/// The shortest time between two changes. The slider asks for one with
/// every frame it is dragged, far more often than a sound output wants to
/// hear (a Bluetooth speaker is told of each): those in between are
/// dropped, and the last one always arrives.
const PACE: Duration = Duration::from_millis(15);
/// How long [`SystemVolume::watch`] waits for the first answer. (Longer in
/// a test: on a busy machine the thread may be late in getting its turn.)
const FIRST_LOOK: Duration = Duration::from_millis(if cfg!(test) { 5_000 } else { 150 });
/// Two levels closer than this are the same.
const SAME: f32 = 1e-4;

/// The default sound output, as one system has it.
trait Output: Sized {
    fn open() -> Result<Self, Unavailable>;
    fn level(&mut self) -> Result<Level, Unavailable>;
    fn set_volume(&mut self, volume: f32) -> Result<(), Unavailable>;
    fn set_muted(&mut self, muted: bool) -> Result<(), Unavailable>;
    /// What tells it from any other output, as cpal has it. `None` where it
    /// is not known. (Asked for after its level.)
    fn id(&mut self) -> Option<String> {
        None
    }
}

#[cfg(target_os = "macos")]
pub use coreaudio::output_is_virtual;

#[cfg(target_os = "linux")]
type Native = pulse::Sink;
#[cfg(target_os = "macos")]
type Native = coreaudio::Device;
#[cfg(windows)]
type Native = wasapi::Endpoint;
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
type Native = Nowhere;

/// A system whose volume buttercandy does not know how to set.
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
struct Nowhere;

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
impl Output for Nowhere {
    fn open() -> Result<Self, Unavailable> {
        Err(UNSUPPORTED)
    }
    fn level(&mut self) -> Result<Level, Unavailable> {
        Err(UNSUPPORTED)
    }
    fn set_volume(&mut self, _: f32) -> Result<(), Unavailable> {
        Err(UNSUPPORTED)
    }
    fn set_muted(&mut self, _: bool) -> Result<(), Unavailable> {
        Err(UNSUPPORTED)
    }
}

enum Cmd {
    Volume(f32),
    Mute(bool),
    Watch(bool),
}

/// The output the system plays through.
#[derive(Clone, Debug)]
pub struct Found {
    /// What tells it from any other (cpal's id of it).
    pub id: Arc<str>,
    /// When the system was asked.
    pub at: Instant,
}

/// What the thread last saw.
struct Seen {
    state: Result<Level, Unavailable>,
    output: Option<Found>,
    /// How many changes of ours had been made when `state` was read.
    applied: u64,
    /// How many times the system has been read.
    looks: u64,
}

struct Shared {
    seen: Mutex<Seen>,
    looked: Condvar,
}

impl Shared {
    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The system's volume, as the interface shows and sets it.
pub struct SystemVolume {
    shared: Arc<Shared>,
    /// The thread's inbox, once there is a thread.
    commands: Option<Sender<Cmd>>,
    /// How many changes have been asked for.
    sent: u64,
    /// What was asked for and may not be done yet: shown meanwhile, so
    /// that the slider follows the pointer and not the system's answer.
    asked_volume: Option<f32>,
    asked_muted: Option<bool>,
    watching: bool,
    /// The volume an output that cannot be muted was turned down from by
    /// the mute button, to go back to.
    unmuted: Option<f32>,
}

impl SystemVolume {
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Shared {
                seen: Mutex::new(Seen {
                    state: Err(NOT_READ),
                    output: None,
                    applied: 0,
                    looks: 0,
                }),
                looked: Condvar::new(),
            }),
            commands: None,
            sent: 0,
            asked_volume: None,
            asked_muted: None,
            watching: false,
            unmuted: None,
        }
    }

    fn send(&mut self, cmd: Cmd) {
        self.send_to::<Native>(cmd);
    }

    /// Hand `cmd` to the thread, starting it at the first one.
    fn send_to<O: Output>(&mut self, cmd: Cmd) {
        let commands = self.commands.get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel();
            let shared = self.shared.clone();
            // If no thread can be had the commands go nowhere, and the
            // volume stays "not read", which the interface shows dimmed.
            let _ = std::thread::Builder::new()
                .name("system-volume".into())
                .spawn(move || run::<O>(rx, &shared));
            tx
        });
        let _ = commands.send(cmd);
    }

    /// Start or stop following the system's volume. Starting waits a
    /// moment for the system's first answer, so that what [`Self::level`]
    /// says next is how things stand now.
    pub fn watch(&mut self, on: bool) {
        self.watch_as::<Native>(on);
    }

    fn watch_as<O: Output>(&mut self, on: bool) {
        if on == self.watching {
            return;
        }
        self.watching = on;
        let before = self.shared.seen().looks;
        self.send_to::<O>(Cmd::Watch(on));
        if on {
            let seen = self.shared.seen();
            let _ = self
                .shared
                .looked
                .wait_timeout_while(seen, FIRST_LOOK, |seen| seen.looks == before);
        }
    }

    /// How the output is set, or why that cannot be known or changed. A
    /// change asked for here shows at once, ahead of the system's answer.
    pub fn level(&self) -> Result<Level, Unavailable> {
        let seen = self.shared.seen();
        let mut level = seen.state?;
        if seen.applied < self.sent {
            level.volume = self.asked_volume.unwrap_or(level.volume);
            level.muted = self.asked_muted.unwrap_or(level.muted);
        }
        Ok(level)
    }

    /// The output the system plays through, as the last look found it.
    pub fn output(&self) -> Option<Found> {
        self.shared.seen().output.clone()
    }

    /// Forget what was asked for once all of it has been done.
    fn settle(&mut self) {
        if self.shared.seen().applied >= self.sent {
            self.asked_volume = None;
            self.asked_muted = None;
        }
    }

    /// Set the output's volume, 0..1 as the system's own slider has it. A
    /// muted output is unmuted, as it is when the system's slider is moved.
    pub fn set_volume(&mut self, volume: f32) {
        self.settle();
        if self.level().is_ok_and(|level| level.muted) {
            self.asked_muted = Some(false);
            self.sent += 1;
            self.send(Cmd::Mute(false));
        }
        let volume = volume.clamp(0.0, 1.0);
        self.asked_volume = Some(volume);
        self.sent += 1;
        self.send(Cmd::Volume(volume));
    }

    /// What the mute button does: mute or unmute the output, or turn one
    /// that cannot be muted down to nothing and back.
    pub fn toggle_mute(&mut self) {
        self.settle();
        let Ok(level) = self.level() else { return };
        match mute_step(level, self.unmuted) {
            MuteStep::Mute(muted) => {
                self.asked_muted = Some(muted);
                self.sent += 1;
                self.send(Cmd::Mute(muted));
            }
            MuteStep::Volume(volume) => {
                if volume == 0.0 {
                    self.unmuted = Some(level.volume);
                }
                self.asked_volume = Some(volume);
                self.sent += 1;
                self.send(Cmd::Volume(volume));
            }
        }
    }
}

/// The volume to go back to from silence when none is remembered.
const UNMUTED: f32 = 0.5;

/// What the mute button does to the system's volume.
#[derive(Clone, Copy, Debug, PartialEq)]
enum MuteStep {
    Mute(bool),
    /// For an output that cannot be muted: turn it to this volume instead.
    Volume(f32),
}

/// What pressing mute does at `level`. An output that cannot be muted is
/// turned down to nothing and, pressed again, back up to `remembered`: the
/// volume it was turned down from.
fn mute_step(level: Level, remembered: Option<f32>) -> MuteStep {
    if level.can_mute {
        MuteStep::Mute(!level.muted)
    } else if level.volume > 0.001 {
        MuteStep::Volume(0.0)
    } else {
        MuteStep::Volume(remembered.filter(|v| *v > 0.001).unwrap_or(UNMUTED))
    }
}

/// The thread: makes the changes asked for, and reads the system after each
/// and every [`LOOK_EVERY`] while watched. Ends when the sender is dropped.
fn run<O: Output>(commands: Receiver<Cmd>, shared: &Shared) {
    let mut output: Option<O> = None;
    let mut watching = false;
    // The last volume asked for, and what the system then said it was.
    let mut last: Option<(f32, f32)> = None;
    loop {
        let first = if watching {
            match commands.recv_timeout(LOOK_EVERY) {
                Ok(cmd) => Some(cmd),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        } else {
            match commands.recv() {
                Ok(cmd) => Some(cmd),
                Err(_) => return,
            }
        };
        // Of several changes waiting, only the last of each kind counts.
        let (mut volume, mut muted, mut changes) = (None, None, 0);
        for cmd in first.into_iter().chain(commands.try_iter()) {
            match cmd {
                Cmd::Volume(v) => {
                    volume = Some(v);
                    changes += 1;
                }
                Cmd::Mute(m) => {
                    muted = Some(m);
                    changes += 1;
                }
                Cmd::Watch(on) => watching = on,
            }
        }
        if !watching && changes == 0 {
            // Told to stop watching, and nothing else: let go of the output.
            output = None;
            continue;
        }
        let began = Instant::now();
        let mut state = turn(&mut output, volume, muted, &mut last);
        if state.is_err() && output.take().is_some() {
            // The output that was open may have gone stale (a sound server
            // restarted): once more, from the start.
            state = turn(&mut output, volume, muted, &mut last);
        }
        // (Asked of an output without a volume too, as a display's is.)
        let id = output.as_mut().and_then(O::id);
        if state.is_err() {
            output = None;
            last = None;
        }
        {
            let mut seen = shared.seen();
            seen.state = state;
            seen.output = id.map(|id| Found {
                id: id.into(),
                at: began,
            });
            seen.applied += changes;
            seen.looks += 1;
        }
        shared.looked.notify_all();
        if !watching {
            // Hold nothing of the system's while nobody looks.
            output = None;
        }
        if changes > 0 {
            std::thread::sleep(PACE.saturating_sub(began.elapsed()));
        }
    }
}

/// Make the changes asked for, then read how the output is set.
fn turn<O: Output>(
    output: &mut Option<O>,
    volume: Option<f32>,
    muted: Option<bool>,
    last: &mut Option<(f32, f32)>,
) -> Result<Level, Unavailable> {
    let out = match output {
        Some(out) => out,
        None => output.insert(O::open()?),
    };
    if let Some(muted) = muted {
        out.set_muted(muted)?;
    }
    if let Some(volume) = volume {
        // A slider held still asks for the same volume with every frame,
        // where the output cannot be set to exactly that (one with a few
        // steps). Asked once, it is not asked again while the output stays
        // where that left it.
        let done = match *last {
            Some((asked, left)) => (volume - asked).abs() < SAME && (out.level()?.volume - left).abs() < SAME,
            None => false,
        };
        if !done {
            out.set_volume(volume)?;
        }
    }
    let level = out.level()?;
    if let Some(volume) = volume {
        *last = Some((volume, level.volume));
    }
    Ok(level)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// An output that exists only here: 16 steps of volume, as a Bluetooth
    /// speaker has, and a count of how often it was told to change.
    struct Stepped;

    static VOLUME: Mutex<f32> = Mutex::new(0.25);
    static MUTED: Mutex<bool> = Mutex::new(false);
    static CAN_MUTE: Mutex<bool> = Mutex::new(true);
    static BROKEN: Mutex<bool> = Mutex::new(false);
    static FIXED: Mutex<bool> = Mutex::new(false);
    static NAME: Mutex<&str> = Mutex::new("speaker");
    /// When it was last asked who it is.
    static ASKED: Mutex<Option<Instant>> = Mutex::new(None);
    static WRITES: AtomicU32 = AtomicU32::new(0);
    /// The tests share the one pretend output, so they take turns.
    static TURN: Mutex<()> = Mutex::new(());

    impl Output for Stepped {
        fn open() -> Result<Self, Unavailable> {
            if *BROKEN.lock().unwrap() {
                Err("No sound output found")
            } else {
                Ok(Stepped)
            }
        }
        fn level(&mut self) -> Result<Level, Unavailable> {
            if *FIXED.lock().unwrap() {
                return Err("This sound output has no volume control");
            }
            Ok(Level {
                volume: *VOLUME.lock().unwrap(),
                muted: *MUTED.lock().unwrap(),
                can_mute: *CAN_MUTE.lock().unwrap(),
            })
        }
        fn set_volume(&mut self, volume: f32) -> Result<(), Unavailable> {
            WRITES.fetch_add(1, Ordering::Relaxed);
            *VOLUME.lock().unwrap() = (volume * 16.0).round() / 16.0;
            Ok(())
        }
        fn set_muted(&mut self, muted: bool) -> Result<(), Unavailable> {
            *MUTED.lock().unwrap() = muted;
            Ok(())
        }
        fn id(&mut self) -> Option<String> {
            *ASKED.lock().unwrap() = Some(Instant::now());
            Some(NAME.lock().unwrap().to_string())
        }
    }

    /// The pretend output at `volume`, as every test finds it, for as long as
    /// the test has its turn.
    fn fresh(volume: f32) -> MutexGuard<'static, ()> {
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        *VOLUME.lock().unwrap() = volume;
        *MUTED.lock().unwrap() = false;
        *CAN_MUTE.lock().unwrap() = true;
        *BROKEN.lock().unwrap() = false;
        *FIXED.lock().unwrap() = false;
        *NAME.lock().unwrap() = "speaker";
        WRITES.store(0, Ordering::Relaxed);
        turn
    }

    /// The same, and a watcher of it. The thread is the pretend output's
    /// from its first command on, whatever is asked of the watcher
    /// afterwards.
    fn watched(volume: f32) -> (MutexGuard<'static, ()>, SystemVolume) {
        let turn = fresh(volume);
        let mut sv = SystemVolume::new();
        sv.watch_as::<Stepped>(true);
        (turn, sv)
    }

    /// Wait until everything asked of `sv` has been done.
    fn settled(sv: &SystemVolume) {
        let seen = sv.shared.seen();
        let (_seen, timeout) = sv
            .shared
            .looked
            .wait_timeout_while(seen, Duration::from_secs(5), |seen| seen.applied < sv.sent)
            .unwrap();
        assert!(!timeout.timed_out(), "the thread never caught up");
    }

    /// Wait for a look at the output that began after this was called.
    fn looked_again(sv: &SystemVolume) {
        let seen = sv.shared.seen();
        // The look under way may have read the output already: the one
        // after it has not.
        let after = seen.looks + 2;
        let (_seen, timeout) = sv
            .shared
            .looked
            .wait_timeout_while(seen, Duration::from_secs(5), |seen| seen.looks < after)
            .unwrap();
        assert!(!timeout.timed_out(), "the thread stopped looking");
    }

    #[test]
    fn unread_until_watched_then_read_at_once() {
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        assert_eq!(SystemVolume::new().level(), Err(NOT_READ));
        drop(turn);
        // No waiting here: `watch` itself waits for the first answer.
        let (_turn, sv) = watched(0.25);
        assert_eq!(
            sv.level(),
            Ok(Level {
                volume: 0.25,
                muted: false,
                can_mute: true
            })
        );
    }

    #[test]
    fn a_change_shows_at_once_and_then_as_the_system_has_it() {
        let (_turn, mut sv) = watched(0.25);
        sv.set_volume(0.6);
        // Asked for, done or not: the slider is where it was put.
        let shown = sv.level().unwrap().volume;
        assert!(shown == 0.6 || shown == 0.625, "{shown}");
        settled(&sv);
        // Done: the nearest step the output has.
        assert_eq!(sv.level().unwrap().volume, 0.625);
        assert_eq!(*VOLUME.lock().unwrap(), 0.625);
    }

    #[test]
    fn follows_a_change_made_somewhere_else() {
        let (_turn, sv) = watched(0.25);
        *VOLUME.lock().unwrap() = 0.75;
        *MUTED.lock().unwrap() = true;
        looked_again(&sv);
        let level = sv.level().unwrap();
        assert_eq!((level.volume, level.muted), (0.75, true));
    }

    #[test]
    fn says_which_output_it_is_and_when_it_was_asked() {
        let began = Instant::now();
        let (_turn, sv) = watched(0.25);
        let first = sv.output().expect("an output");
        assert_eq!(&*first.id, "speaker");
        // (From before it was asked: by the time it is told, the output may
        // be another.)
        assert!(first.at >= began && Some(first.at) <= *ASKED.lock().unwrap());
        let moved = Instant::now();
        *NAME.lock().unwrap() = "headphones";
        looked_again(&sv);
        let second = sv.output().expect("another output");
        assert_eq!(&*second.id, "headphones");
        assert!(second.at >= moved);
        // (A display's sound has no volume, and is an output all the same.)
        *FIXED.lock().unwrap() = true;
        looked_again(&sv);
        assert!(sv.level().is_err());
        assert_eq!(&*sv.output().expect("still an output").id, "headphones");
    }

    #[test]
    fn stops_looking_when_unwatched() {
        let (_turn, mut sv) = watched(0.25);
        sv.watch(false);
        std::thread::sleep(LOOK_EVERY);
        let looks = sv.shared.seen().looks;
        std::thread::sleep(LOOK_EVERY * 3);
        assert_eq!(sv.shared.seen().looks, looks);
        // And picks up where the output is by then.
        *VOLUME.lock().unwrap() = 0.5;
        sv.watch(true);
        assert_eq!(sv.level().unwrap().volume, 0.5);
    }

    #[test]
    fn a_slider_held_still_tells_the_output_once() {
        let (_turn, mut sv) = watched(0.25);
        // 0.6 is between two steps, so the output never reads back as
        // asked, and a held slider goes on asking.
        for _ in 0..20 {
            sv.set_volume(0.6);
            settled(&sv);
        }
        assert_eq!(WRITES.load(Ordering::Relaxed), 1);
        // Unless the output was moved from somewhere else meanwhile.
        *VOLUME.lock().unwrap() = 0.125;
        sv.set_volume(0.6);
        settled(&sv);
        assert_eq!(WRITES.load(Ordering::Relaxed), 2);
        assert_eq!(*VOLUME.lock().unwrap(), 0.625);
    }

    #[test]
    fn many_changes_at_once_end_at_the_last() {
        let (_turn, mut sv) = watched(0.25);
        for i in 0..=200 {
            sv.set_volume(i as f32 / 200.0);
        }
        settled(&sv);
        assert_eq!(*VOLUME.lock().unwrap(), 1.0);
        // Paced, not one for one.
        assert!(WRITES.load(Ordering::Relaxed) < 20);
    }

    #[test]
    fn moving_the_slider_unmutes() {
        let (_turn, mut sv) = watched(0.25);
        *MUTED.lock().unwrap() = true;
        looked_again(&sv);
        sv.set_volume(0.5);
        assert_eq!(
            sv.level(),
            Ok(Level {
                volume: 0.5,
                muted: false,
                can_mute: true
            })
        );
        settled(&sv);
        assert!(!*MUTED.lock().unwrap());
        assert_eq!(*VOLUME.lock().unwrap(), 0.5);
    }

    #[test]
    fn the_mute_button_mutes_and_unmutes() {
        let (_turn, mut sv) = watched(0.25);
        sv.toggle_mute();
        assert!(sv.level().unwrap().muted);
        settled(&sv);
        assert!(*MUTED.lock().unwrap());
        sv.toggle_mute();
        settled(&sv);
        assert!(!*MUTED.lock().unwrap());
        // The volume was left alone throughout.
        assert_eq!(*VOLUME.lock().unwrap(), 0.25);
        assert_eq!(WRITES.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn an_output_with_no_mute_goes_to_nothing_and_back() {
        let (_turn, mut sv) = watched(0.75);
        *CAN_MUTE.lock().unwrap() = false;
        looked_again(&sv);
        sv.toggle_mute();
        settled(&sv);
        assert_eq!(*VOLUME.lock().unwrap(), 0.0);
        assert!(!*MUTED.lock().unwrap());
        sv.toggle_mute();
        settled(&sv);
        assert_eq!(*VOLUME.lock().unwrap(), 0.75);
    }

    #[test]
    fn says_why_when_there_is_no_output_and_recovers() {
        let turn = fresh(0.25);
        *BROKEN.lock().unwrap() = true;
        let mut sv = SystemVolume::new();
        sv.watch_as::<Stepped>(true);
        assert_eq!(sv.level(), Err("No sound output found"));
        // Nothing to set, and no harm in trying.
        sv.set_volume(0.5);
        sv.toggle_mute();
        settled(&sv);
        assert_eq!(WRITES.load(Ordering::Relaxed), 0);
        *BROKEN.lock().unwrap() = false;
        looked_again(&sv);
        assert_eq!(sv.level().map(|level| level.volume), Ok(0.25));
        drop(sv);
        drop(turn);
    }

    #[test]
    fn mute_toggles_or_turns_down() {
        let can = Level {
            volume: 0.4,
            muted: false,
            can_mute: true,
        };
        assert_eq!(mute_step(can, None), MuteStep::Mute(true));
        assert_eq!(mute_step(Level { muted: true, ..can }, None), MuteStep::Mute(false));
        // An output with no mute of its own goes to nothing and back.
        let cannot = Level { can_mute: false, ..can };
        assert_eq!(mute_step(cannot, None), MuteStep::Volume(0.0));
        let silent = Level { volume: 0.0, ..cannot };
        assert_eq!(mute_step(silent, Some(0.4)), MuteStep::Volume(0.4));
        assert_eq!(mute_step(silent, None), MuteStep::Volume(UNMUTED));
    }
}
