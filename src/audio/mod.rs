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
mod listen;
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
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig};

use ahead::Ahead;
pub use listen::hears_system;
use listen::{Listening, Wanted};
use player::{Cmd, PlayerShared, TrackInfo};
use ring::Tap;
use volume::Found;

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
    /// What was listened to was lost, and is again, through the device of
    /// this name: another one, as where the system plays through other
    /// speakers now, or the same.
    Moved(String),
    /// Nothing is played or listened to any more, and why, in words to show.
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
use for_format;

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
    listening: Listening,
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
            listening: Listening::new(tap.clone()),
            tap,
            source: Source::None,
            shared,
            out_stream: None,
            out_rate: 48_000,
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

    /// Start decoding and playing a file.
    pub fn play_file(&mut self, id: u64, path: PathBuf) -> Result<(), String> {
        self.ensure_output()?;
        self.listening.stop();
        self.tap.set_rate(self.out_rate);
        self.shared.paused.store(false, Ordering::Relaxed);
        self.shared.mode.store(MODE_PLAYER, Ordering::Relaxed);
        self.source = Source::Player;
        let _ = self.commands.send(Cmd::Load { id, path });
        Ok(())
    }

    pub fn start_demo(&mut self) -> Result<(), String> {
        self.ensure_output()?;
        self.listening.stop();
        self.tap.set_rate(self.out_rate);
        self.shared.paused.store(false, Ordering::Relaxed);
        self.shared.mode.store(MODE_PLAYER, Ordering::Relaxed);
        self.source = Source::Demo;
        // The demo plays from the decoder thread, as a file does, so that it
        // is scored ahead of the speakers too.
        let _ = self.commands.send(Cmd::Demo);
        Ok(())
    }

    /// Capture what the system is playing (`loopback`) or the default input
    /// device. Returns the name of the device being captured, and whether it
    /// is heard as asked. If it is not, an input stands in for what the
    /// system plays: on a Mac the output's own, and on Linux the default one,
    /// which the user then has to route by hand.
    pub fn start_capture(&mut self, loopback: bool) -> Result<(String, bool), String> {
        let (source, wanted) = match loopback {
            true => (Source::System, Wanted::System { or_input: true }),
            false => (Source::Mic, Wanted::Mic(None)),
        };
        let (capture, opened) = self.listening.open(wanted)?;
        let started = (opened.name.clone(), opened.as_asked);
        // (Only now: what is played goes on until there is this to hear.)
        self.stop();
        self.source = source;
        self.listening.hear(capture, opened, Instant::now());
        Ok(started)
    }

    /// Stop everything and return to the idle state.
    pub fn stop(&mut self) {
        self.shared.mode.store(MODE_SILENT, Ordering::Relaxed);
        self.listening.stop();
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

    /// Hand the listener's settings on for the scorer to hear with.
    pub fn tune(&self, sensitivity: f32, reactivity: f32) {
        if let Ok(mut score) = self.shared.player.score.lock() {
            (score.sensitivity, score.reactivity) = (sensitivity, reactivity);
        }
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

    /// Drain pending events. Call once per frame, with the output that the
    /// system was last `found` to play through (`SystemVolume::output`).
    pub fn poll(&mut self, found: Option<Found>) -> Vec<AudioEvent> {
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
        match self.listening.follow(Instant::now(), found) {
            Some(Ok(name)) => events.push(AudioEvent::Moved(name)),
            Some(Err(why)) => {
                self.stop();
                events.push(AudioEvent::DeviceLost(why));
            }
            None => {}
        }
        events
    }
}
