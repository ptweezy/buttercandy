//! Audio I/O: file playback, the built-in demo synth, system-audio loopback
//! and microphone capture. Whatever is sounding is mirrored into a [`Tap`]
//! for the analyzer. A file or the demo, played here, is also heard a few
//! seconds before it sounds, and scored (ahead.rs).

pub mod ahead;
pub mod analysis;
pub mod arc;
#[cfg(test)]
pub mod band;
#[cfg(test)]
pub mod capture;
#[cfg(test)]
mod changes;
#[cfg(test)]
mod cues;
pub mod demo;
pub mod drums;
pub mod ear;
pub mod feel;
mod fft;
pub mod form;
pub mod grid;
pub mod harmony;
pub mod hearing;
mod id3;
#[cfg(test)]
pub mod judge;
mod key;
mod key_tables;
#[cfg(test)]
mod kit;
pub mod level;
pub mod looks;
pub mod mind;
pub mod net;
pub mod parts;
pub mod phrase;
pub mod player;
pub mod pull;
mod pull_tables;
#[cfg(test)]
mod real;
mod resample;
pub mod ring;
pub mod roles;
#[cfg(test)]
mod scores;
pub mod sense;
pub mod survey;
#[cfg(test)]
mod teach;
#[cfg(test)]
mod train;
#[cfg(test)]
mod trials;
pub mod tune;
pub mod volume;
pub mod who;
pub mod whole;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, Sample, SampleFormat, SizedSample, StreamConfig};

use ahead::Ahead;
use player::{Cmd, PlayerShared, TrackInfo};
use ring::Tap;

use crate::support::Support;

pub enum AudioEvent {
    /// A file opened and started playing.
    Loaded { id: u64, info: TrackInfo },
    /// Cover art for the playing file (`ART_SIZE` square RGBA), if it has any.
    Art { id: u64, rgba: Option<Vec<u8>> },
    /// A file could not be opened or decoded.
    Failed { id: u64, error: String },
    /// A file played through to its end.
    Ended { id: u64 },
    /// Tags for a queued file, read in the background.
    Meta { id: u64, info: TrackInfo },
    /// What was being captured has another device now, by this name: the
    /// system plays through other speakers, say, or the one before is gone.
    Moved(String),
    /// An audio device went away.
    DeviceLost(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    None,
    Player,
    Demo,
    System,
    Mic,
}

const MODE_SILENT: u8 = 0;
const MODE_PLAYER: u8 = 1;

/// State the output callback reads.
struct OutShared {
    mode: AtomicU8,
    paused: AtomicBool,
    volume: AtomicU32,
    failed: AtomicBool,
    player: Arc<PlayerShared>,
    tap: Arc<Tap>,
}

/// Fill `buf` (interleaved stereo) with whatever should be playing right now.
fn render(shared: &OutShared, buf: &mut [f32]) {
    let p = &shared.player;
    p.honour_flush(shared.tap.written());
    let paused = shared.paused.load(Ordering::Relaxed);
    match shared.mode.load(Ordering::Relaxed) {
        MODE_PLAYER if !paused => {
            let n = p.ring.pop(buf);
            buf[n..].fill(0.0);
            p.played.fetch_add((n / 2) as u64, Ordering::Relaxed);
            // Only what was played goes to the analyser (not the silence
            // that fills out a short read), so that the tap counts the
            // stream's frames, which the score is reckoned in.
            if n > 0 {
                shared.tap.push_interleaved(&buf[..n], 2);
            }
            if n < buf.len() {
                let eof = p.eof.load(Ordering::Acquire);
                if eof != 0 && p.ring.len() == 0 {
                    p.finished.store(eof, Ordering::Release);
                }
            }
        }
        _ => buf.fill(0.0),
    }
}

fn output_stream<T>(
    device: &cpal::Device,
    config: StreamConfig,
    shared: Arc<OutShared>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels.max(1) as usize;
    let mut scratch = vec![0.0f32; 16384];
    let mut volume = 0.0f32;
    let on_error = shared.clone();
    device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            let frames = data.len() / channels;
            if scratch.len() < frames * 2 {
                scratch.resize(frames * 2, 0.0);
            }
            let buf = &mut scratch[..frames * 2];
            render(&shared, buf);
            let target = f32::from_bits(shared.volume.load(Ordering::Relaxed));
            for (frame, s) in data.chunks_exact_mut(channels).zip(buf.as_chunks::<2>().0) {
                // Glide the gain so volume changes never click.
                volume += (target - volume) * 0.002;
                let (l, r) = (s[0] * volume, s[1] * volume);
                if channels == 1 {
                    frame[0] = T::from_sample((l + r) * 0.5);
                } else {
                    frame[0] = T::from_sample(l);
                    frame[1] = T::from_sample(r);
                    for extra in &mut frame[2..] {
                        *extra = T::from_sample(0.0);
                    }
                }
            }
        },
        move |err: cpal::Error| match err.kind() {
            // Not fatal: the stream goes on, on the new default device where
            // that changed (macOS). Where it cannot, it is said to be invalid
            // (Windows), and opened again (`poll`).
            ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied => {
                log::debug!("audio output: {err}")
            }
            _ => {
                log::warn!("audio output failed: {err}");
                on_error.failed.store(true, Ordering::Relaxed);
            }
        },
        None,
    )
}

fn input_stream<T>(
    device: &cpal::Device,
    config: StreamConfig,
    tap: Arc<Tap>,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels.max(1) as usize;
    let mut scratch: Vec<f32> = Vec::with_capacity(16384);
    device.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            scratch.clear();
            scratch.extend(data.iter().map(|&s| f32::from_sample(s)));
            tap.push_interleaved(&scratch, channels);
        },
        move |err: cpal::Error| match err.kind() {
            ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied => {
                log::debug!("audio input: {err}")
            }
            _ => {
                log::warn!("audio input failed: {err}");
                failed.store(true, Ordering::Relaxed);
            }
        },
        None,
    )
}

/// Dispatch on the device's native sample format.
macro_rules! for_format {
    ($format:expr, $build:ident ( $($arg:expr),* )) => {
        match $format {
            SampleFormat::F32 => $build::<f32>($($arg),*),
            SampleFormat::F64 => $build::<f64>($($arg),*),
            SampleFormat::I8 => $build::<i8>($($arg),*),
            SampleFormat::I16 => $build::<i16>($($arg),*),
            // 24-bit is what a Bluetooth speaker's monitor source offers.
            SampleFormat::I24 => $build::<cpal::I24>($($arg),*),
            SampleFormat::I32 => $build::<i32>($($arg),*),
            SampleFormat::I64 => $build::<i64>($($arg),*),
            SampleFormat::U8 => $build::<u8>($($arg),*),
            SampleFormat::U16 => $build::<u16>($($arg),*),
            SampleFormat::U24 => $build::<cpal::U24>($($arg),*),
            SampleFormat::U32 => $build::<u32>($($arg),*),
            SampleFormat::U64 => $build::<u64>($($arg),*),
            other => return Err(format!("unsupported sample format {other}")),
        }
    };
}

/// The host sound is played through. Given the choice cpal prefers to talk
/// to the sound server directly, but ALSA's default device ends up at the same
/// server and is the path the player has been tested on.
fn output_host() -> cpal::Host {
    #[cfg(target_os = "linux")]
    if let Ok(host) = cpal::host_from_id(cpal::HostId::Alsa) {
        return host;
    }
    cpal::default_host()
}

/// The host that knows what the system plays through.
fn system_host() -> Option<cpal::Host> {
    #[cfg(target_os = "linux")]
    return cpal::host_from_id(cpal::HostId::PulseAudio).ok();
    #[cfg(not(target_os = "linux"))]
    Some(cpal::default_host())
}

/// The monitor source of the default output: whatever the system is playing.
/// `None` if there is no PulseAudio-compatible sound server to ask.
#[cfg(target_os = "linux")]
fn output_monitor() -> Option<cpal::Device> {
    let host = system_host()?;
    let monitor = output_id(&host)? + MONITOR;
    host.input_devices()
        .ok()?
        .find(|d| d.id().is_ok_and(|id| id.id() == monitor))
}

#[cfg(not(target_os = "linux"))]
fn output_monitor() -> Option<cpal::Device> {
    None
}

/// What a sound server adds to an output's name for its monitor's.
const MONITOR: &str = ".monitor";

/// What tells the device the system plays through now from any other.
fn output_id(host: &cpal::Host) -> Option<String> {
    Some(host.default_output_device()?.id().ok()?.id().to_string())
}

/// Looks out, while the system's sound is captured, for it to be played
/// through another device.
///
/// A capture belongs to the device it was opened on. Once headphones are
/// plugged in the system plays through those, and all there is to capture of
/// the speakers is their silence. Windows says that such a capture is over;
/// macOS and Linux say nothing. So the output device is asked for now and
/// then, on a thread of its own, as a sound server may take longer to answer
/// than a frame of the picture lasts.
///
/// (A microphone is not looked out for. It goes on hearing the room when
/// another becomes the default, and to open that of a Bluetooth headset
/// would spoil what its wearer listens to.)
struct Lookout {
    moved: Arc<AtomicBool>,
    /// Dropped with the lookout, which ends its thread.
    _stop: Sender<()>,
}

impl Lookout {
    const EVERY: Duration = Duration::from_secs(1);

    /// For a capture of what is played through `output` (its `output_id`).
    fn new(output: String) -> Option<Self> {
        let moved = Arc::new(AtomicBool::new(false));
        let (stop, stopped) = mpsc::channel();
        let told = moved.clone();
        std::thread::Builder::new()
            .name("device-lookout".into())
            .spawn(move || {
                let mut host = None;
                while matches!(stopped.recv_timeout(Self::EVERY), Err(RecvTimeoutError::Timeout)) {
                    // (A host that has no answer may have lost its sound
                    // server, so it is asked for anew.)
                    let now = host.as_ref().and_then(output_id);
                    if now.is_none() {
                        host = system_host();
                    } else if now.as_ref() != Some(&output) {
                        told.store(true, Ordering::Relaxed);
                        return;
                    }
                }
            })
            .ok()?;
        Some(Self { moved, _stop: stop })
    }

    fn moved(&self) -> bool {
        self.moved.load(Ordering::Relaxed)
    }
}

/// When a capture that was lost is begun again: at once, and then now and
/// then, for as long as a device may take to come back (a headset that
/// changes its mode, a sound server that begins again), until it has been
/// tried too often.
#[derive(Default)]
struct Again {
    /// How often it has been tried, since one last stayed.
    tries: u32,
    next: Option<Instant>,
}

impl Again {
    const TRIES: u32 = 8;
    const APART: Duration = Duration::from_millis(750);
    /// How long a capture runs before it is taken to stay.
    const STAYS: Duration = Duration::from_secs(5);

    /// A capture that had run for `ran` was lost. False where it is given up.
    fn lost(&mut self, now: Instant, ran: Duration) -> bool {
        if ran >= Self::STAYS {
            self.tries = 0;
        }
        self.next =
            (self.tries < Self::TRIES).then(|| now + if self.tries == 0 { Duration::ZERO } else { Self::APART });
        self.next.is_some()
    }

    /// Whether it is to be begun again now.
    fn due(&mut self, now: Instant) -> bool {
        let due = self.next.is_some_and(|next| now >= next);
        if due {
            self.next = None;
            self.tries += 1;
        }
        due
    }
}

fn device_name(device: &cpal::Device) -> String {
    device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "audio device".into())
}

pub struct Engine {
    pub tap: Arc<Tap>,
    pub source: Source,
    shared: Arc<OutShared>,
    out_stream: Option<cpal::Stream>,
    out_rate: u32,
    in_stream: Option<cpal::Stream>,
    in_failed: Arc<AtomicBool>,
    /// When the capture began, and whether it is of the device asked for
    /// (`start_capture`).
    in_since: Instant,
    in_as_asked: bool,
    lookout: Option<Lookout>,
    again: Again,
    commands: Sender<Cmd>,
    events_tx: Sender<AudioEvent>,
    events_rx: Receiver<AudioEvent>,
}

impl Engine {
    pub fn new() -> Self {
        let tap = Arc::new(Tap::new());
        let player = Arc::new(PlayerShared::new());
        let shared = Arc::new(OutShared {
            mode: AtomicU8::new(MODE_SILENT),
            paused: AtomicBool::new(false),
            volume: AtomicU32::new(0.6f32.to_bits()),
            failed: AtomicBool::new(false),
            player: player.clone(),
            tap: tap.clone(),
        });
        let (commands, command_rx) = mpsc::channel();
        let (events_tx, events_rx) = mpsc::channel();
        let thread_events = events_tx.clone();
        std::thread::Builder::new()
            .name("decoder".into())
            .spawn(move || player::run(player, command_rx, thread_events))
            .expect("spawn decoder thread");
        Self {
            tap,
            source: Source::None,
            shared,
            out_stream: None,
            out_rate: 48_000,
            in_stream: None,
            in_failed: Arc::new(AtomicBool::new(false)),
            in_since: Instant::now(),
            in_as_asked: true,
            lookout: None,
            again: Again::default(),
            commands,
            events_tx,
            events_rx,
        }
    }

    /// Open the default output device if it is not open already.
    fn ensure_output(&mut self) -> Result<(), String> {
        if self.out_stream.is_some() {
            return Ok(());
        }
        let host = output_host();
        let device = host.default_output_device().ok_or("No audio output device found")?;
        let supported = device.default_output_config().map_err(|e| e.to_string())?;
        let format = supported.sample_format();
        let config: StreamConfig = supported.into();
        let rate = config.sample_rate;
        let stream = for_format!(format, output_stream(&device, config, self.shared.clone()))
            .map_err(|e| format!("Could not open audio output: {e}"))?;
        stream.play().map_err(|e| e.to_string())?;
        log::info!("audio output: {} @ {rate} Hz", device_name(&device));
        self.out_rate = rate;
        self.shared.player.rate.store(rate, Ordering::Relaxed);
        self.shared.failed.store(false, Ordering::Relaxed);
        self.out_stream = Some(stream);
        Ok(())
    }

    fn stop_capture(&mut self) {
        self.in_stream = None;
        self.lookout = None;
        self.again = Again::default();
    }

    /// Start decoding and playing a file.
    pub fn play_file(&mut self, id: u64, path: PathBuf) -> Result<(), String> {
        self.ensure_output()?;
        self.stop_capture();
        self.tap.set_rate(self.out_rate);
        self.shared.paused.store(false, Ordering::Relaxed);
        self.shared.mode.store(MODE_PLAYER, Ordering::Relaxed);
        self.source = Source::Player;
        let _ = self.commands.send(Cmd::Load { id, path });
        Ok(())
    }

    pub fn start_demo(&mut self) -> Result<(), String> {
        self.ensure_output()?;
        self.stop_capture();
        self.tap.set_rate(self.out_rate);
        self.shared.paused.store(false, Ordering::Relaxed);
        self.shared.mode.store(MODE_PLAYER, Ordering::Relaxed);
        self.source = Source::Demo;
        // The demo plays from the decoder thread, as a file does, so that it
        // is scored ahead of the speakers too.
        let _ = self.commands.send(Cmd::Demo);
        Ok(())
    }

    /// Whether what the system is playing can be captured as such. Where it
    /// cannot, `start_capture(true)` refuses (a Mac older than the system
    /// audio needs) or falls back to the microphone (Linux with no sound
    /// server offering a monitor source), which is not something to open
    /// without being asked.
    pub fn system_audio_available() -> bool {
        Support::detect().system_audio.is_ok() && (!cfg!(target_os = "linux") || output_monitor().is_some())
    }

    /// Capture what the system is playing (`loopback`) or the default input
    /// device. Returns the name of the device being captured, and whether it
    /// is the one that was asked for: on Linux without a sound server to
    /// provide a monitor source, `loopback` falls back to the default input,
    /// which the user then has to route by hand.
    pub fn start_capture(&mut self, loopback: bool) -> Result<(String, bool), String> {
        let started = self.capture(loopback, true)?;
        self.again = Again::default();
        Ok(started)
    }

    /// The same, for a capture that is begun again too, which may be told
    /// not to fall back to the microphone (`or_input`).
    fn capture(&mut self, loopback: bool, or_input: bool) -> Result<(String, bool), String> {
        // On a Mac without process taps, the functions cpal would call are
        // missing. Weak linking (build.rs) lets the program start there, but
        // calling one would crash it.
        if loopback && let Err(needs) = Support::detect().system_audio {
            return Err(format!("System audio needs {needs}"));
        }
        let host = output_host();
        // Windows (WASAPI) and macOS 14.6+ can record an output device
        // directly. On Linux the sound server exposes a "monitor" source
        // for each output instead.
        let monitor = if loopback { output_monitor() } else { None };
        let direct_loopback = loopback && !cfg!(target_os = "linux");
        let monitor_used = monitor.is_some();
        let as_asked = !loopback || direct_loopback || monitor_used;
        let (device, supported) = if direct_loopback {
            let device = host
                .default_output_device()
                .ok_or("No audio output device to capture")?;
            let config = device.default_output_config().map_err(|e| e.to_string())?;
            (device, config)
        } else {
            let device = match monitor {
                Some(device) => device,
                None if loopback && !or_input => return Err("No audio output device to capture".into()),
                None => host.default_input_device().ok_or("No audio input device found")?,
            };
            let config = device.default_input_config().map_err(|e| e.to_string())?;
            (device, config)
        };
        let format = supported.sample_format();
        let mut config: StreamConfig = supported.into();
        let rate = config.sample_rate;
        // Ask for the sound in pieces of about 10 ms. Left to choose, a
        // sound server hands a recording over in pieces of up to a second
        // or two, and the picture trails the music by as much.
        if cfg!(target_os = "linux") && monitor_used {
            config.buffer_size = cpal::BufferSize::Fixed((rate / 100).max(64));
        }
        // (A flag of its own: the stream before may still have its end to
        // tell.)
        let failed = Arc::new(AtomicBool::new(false));
        let stream = for_format!(format, input_stream(&device, config, self.tap.clone(), failed.clone()))
            .map_err(|e| format!("Could not start capture: {e}"))?;
        stream.play().map_err(|e| e.to_string())?;

        self.shared.mode.store(MODE_SILENT, Ordering::Relaxed);
        let _ = self.commands.send(Cmd::Stop);
        self.tap.set_rate(rate);
        self.in_stream = Some(stream);
        self.in_failed = failed;
        self.in_since = Instant::now();
        self.in_as_asked = as_asked;
        self.lookout = match device.id() {
            Ok(id) if loopback && as_asked => Lookout::new(id.id().trim_end_matches(MONITOR).to_string()),
            _ => None,
        };
        self.source = if loopback { Source::System } else { Source::Mic };
        let name = device_name(&device);
        log::info!("capturing {name} @ {rate} Hz");
        Ok((name, as_asked))
    }

    /// Stop everything and return to the idle state.
    pub fn stop(&mut self) {
        self.shared.mode.store(MODE_SILENT, Ordering::Relaxed);
        self.stop_capture();
        let _ = self.commands.send(Cmd::Stop);
        self.source = Source::None;
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.shared.paused.store(paused, Ordering::Relaxed);
    }

    pub fn paused(&self) -> bool {
        self.shared.paused.load(Ordering::Relaxed)
    }

    /// True when sound is flowing (or would be, for live capture).
    pub fn playing(&self) -> bool {
        match self.source {
            Source::None => false,
            Source::Player | Source::Demo => !self.paused(),
            Source::System | Source::Mic => true,
        }
    }

    pub fn seek(&self, seconds: f64) {
        let _ = self.commands.send(Cmd::Seek(seconds));
    }

    pub fn position(&self) -> f64 {
        self.shared.player.position()
    }

    pub fn duration(&self) -> f64 {
        self.shared.player.duration()
    }

    /// Linear slider position in 0..1, mapped to a perceptual gain curve.
    pub fn set_volume(&self, v: f32) {
        let v = v.clamp(0.0, 1.0);
        self.shared.volume.store((v * v).to_bits(), Ordering::Relaxed);
    }

    /// The tap to analyze, or `None` while nothing is sounding.
    pub fn active_tap(&self) -> Option<&Tap> {
        self.playing().then_some(&*self.tap)
    }

    /// What is known of the music about frame `now` of the tap (as far as
    /// the analyser has heard), when it is a file or the demo, played here:
    /// `None` for music from elsewhere. The listener's settings are handed
    /// on for the scorer to hear with.
    pub fn ahead(&self, now: u64, sensitivity: f32, reactivity: f32) -> Option<Ahead> {
        let mut score = self.shared.player.score.lock().ok()?;
        score.sensitivity = sensitivity;
        score.reactivity = reactivity;
        if !matches!(self.source, Source::Player | Source::Demo) {
            return None;
        }
        score.ahead(now, self.out_rate)
    }

    /// What is known of the music at frame `now` of the tap (where the
    /// picture's clock stands: the analyzer's `heard_to`), when it is a
    /// file that has been heard through that far (survey.rs): `None` for
    /// any other music, and for a file with no beat.
    pub fn known(&self, now: u64) -> Option<survey::Known> {
        if !matches!(self.source, Source::Player) {
            return None;
        }
        let player = &self.shared.player;
        // Where in the file that is: the stream began at `origin` of the
        // tap, `base` seconds into the file.
        let origin = player.score.lock().ok()?.origin?;
        let since = now.checked_sub(origin)? as f64 / self.out_rate as f64;
        let seconds = f64::from_bits(player.base.load(Ordering::Relaxed)) + since;
        player.song.lock().ok()?.at(seconds)
    }

    /// Read tags for queued files off the main thread.
    pub fn scan(&self, items: Vec<(u64, PathBuf)>) {
        let events = self.events_tx.clone();
        let _ = std::thread::Builder::new().name("tag-scan".into()).spawn(move || {
            for (id, path) in items {
                if let Some(info) = player::probe(&path)
                    && events.send(AudioEvent::Meta { id, info }).is_err()
                {
                    return;
                }
            }
        });
    }

    /// Drain pending events. Call once per frame.
    pub fn poll(&mut self) -> Vec<AudioEvent> {
        let mut events: Vec<AudioEvent> = self.events_rx.try_iter().collect();
        let ended = self.shared.player.finished.swap(0, Ordering::AcqRel);
        if ended != 0 {
            events.push(AudioEvent::Ended { id: ended });
        }
        if self.shared.failed.swap(false, Ordering::Relaxed) {
            // Reopen on whatever the default device is now.
            let (rate, position) = (self.out_rate, self.position());
            self.out_stream = None;
            if matches!(self.source, Source::Player | Source::Demo) {
                if let Err(e) = self.ensure_output() {
                    self.stop();
                    events.push(AudioEvent::DeviceLost(e));
                } else if self.out_rate != rate {
                    // What is queued, and the clock, count frames of the rate
                    // before: go on from the same place in the file, or begin
                    // the demo again.
                    self.tap.set_rate(self.out_rate);
                    let _ = self.commands.send(match self.source {
                        Source::Demo => Cmd::Demo,
                        _ => Cmd::Seek(position),
                    });
                }
            }
        }
        events.extend(self.follow_device(Instant::now()));
        events
    }

    /// Go on capturing where the default device is another one now, or the
    /// one that was captured went away.
    fn follow_device(&mut self, now: Instant) -> Option<AudioEvent> {
        const GONE: &str = "The capture device went away";
        let moved = self.lookout.as_ref().is_some_and(Lookout::moved);
        if self.in_stream.is_some() && (moved || self.in_failed.load(Ordering::Relaxed)) {
            (self.in_stream, self.lookout) = (None, None);
            if !self.again.lost(now, now.duration_since(self.in_since)) {
                self.stop();
                return Some(AudioEvent::DeviceLost(GONE.into()));
            }
        }
        if !self.again.due(now) {
            return None;
        }
        // (Not the microphone in place of the system's sound, unless that is
        // what it had been: nobody asked for it.)
        match self.capture(self.source == Source::System, !self.in_as_asked) {
            Ok((name, _)) => Some(AudioEvent::Moved(name)),
            Err(e) => {
                log::debug!("not captured again yet: {e}");
                if self.again.lost(now, Duration::ZERO) {
                    return None;
                }
                self.stop();
                Some(AudioEvent::DeviceLost(GONE.into()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A capture that is lost is begun again at once, and one that is lost
    /// each time, or finds no device, every so often for some seconds. Then
    /// it is given up.
    #[test]
    fn a_lost_capture_is_begun_again_for_a_while() {
        let minute = Duration::from_secs(60);
        let mut now = Instant::now();
        let mut again = Again::default();
        assert!(!again.due(now), "nothing was lost yet");
        for _ in 0..20 {
            // Headphones plugged in, and out again.
            now += minute;
            assert!(again.lost(now, minute));
            assert!(again.due(now), "at once");
            assert!(!again.due(now), "once");
        }
        let (from, mut tries) = (now, 1);
        while again.lost(now, Duration::ZERO) {
            assert!(!again.due(now));
            now += Again::APART;
            assert!(again.due(now));
            tries += 1;
        }
        assert_eq!(tries, Again::TRIES);
        assert!((4.0..8.0).contains(&(now - from).as_secs_f32()));
        assert!(!again.due(now + minute));
    }
}
