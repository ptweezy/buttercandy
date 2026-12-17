//! The capture simulator: music as a microphone or system audio would hand
//! it to the analyzer, made in code. The measures hear clean songs, decoded
//! at 48 kHz and handed over in even 10 ms pieces; the app mostly hears
//! system audio and microphones. A `Condition` is one way the music may
//! reach the analyzer: through a speaker, a room and a microphone with its
//! own processing, with noise in the room, with what happens on a computer
//! while it plays (the player's volume moved, a notification sound, the
//! codec it was streamed through), and handed over as a sound card hands it
//! over. `Condition::apply` makes what the analyzer would be given, and
//! `feed` hands it over as the app does.
//!
//! - **A condition keeps time.** The direct sound reaches the microphone at
//!   once (its time through the air is taken out: a listener beside the
//!   microphone hears the music that much later too), and every stage is
//!   aligned, so a song's marks stay where they were and every scorer works
//!   unchanged. Only the handing over is late, as a sound card's is: `feed`
//!   says where in the music the picture stands, and keeps what is told of
//!   each hop and each look in step with the music.
//! - **Everything is deterministic.** A named condition's dice come from its
//!   name (or its twin's) and the piece's seed; its room from its name
//!   alone, so that every piece is heard in the same room.
//! - **`clean` is today, bit for bit.**
//! - **Songs one after another,** paused, talked over and broken into by
//!   ads, are laid in streams.rs; a stream is then heard through a
//!   condition like any music.
//! - **Teaching and measuring are kept apart.** Measuring uses the named
//!   conditions (`named`, `battery`, `apart`). Teaching draws its parts from
//!   ranges (`Condition::draw`, its dice salted with `TEACH_SALT`), never a
//!   named part, and never these whole families, so that what is measured
//!   through them was never taught: the hall, the phone's speaker, the
//!   headset's microphone, babble and typing.
//!
//! Nothing is read but the music: rooms are image sources with a ringing
//! tail, talk comes from a talker made of pulses, formants and noise, and so
//! on. Levels are in dB under full scale, as a sine's: a sine of amplitude
//! `a` reads `20 log10 a`. A noise set against the music is set by
//! A-weighted power, roughly as loud as the ear finds it.

use std::collections::BTreeSet;
use std::f32::consts::{FRAC_1_SQRT_2, LN_10, PI, TAU};
use std::ops::Range;
use std::sync::Mutex;

use super::Source;
use super::analysis::{Analysis, PACE};
use super::band::Rng;
use super::grid::Told;
use super::looks::{EARLY, EVERY, FLUX, Looker, MEASURES, WIDTH};
use super::resample::Resampler;
use super::ring::Tap;

mod streams;
pub use streams::*;

/// The simulator's version. Raise it whenever what a condition makes of the
/// music changes while its definition stays the same, so that sound kept
/// from an older simulator (a cache) is refused.
pub const VERSION: u32 = 3;

/// Mixed into the dice of every condition drawn for teaching, so that no
/// teaching draw repeats a measuring one.
pub const TEACH_SALT: u64 = 0x5eed_7eac_c0de_2026;

/// How loud music is played into a speaker (its mean level): a volume set by
/// ear, the same for every song.
const PLAYED: f32 = -16.0;
/// The speed of sound, meters a second.
const SOUND: f32 = 343.0;
/// The middles of the octaves a room's ringing is given in, Hz.
pub const OCTAVES: [f32; 6] = [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0];

// ---- the conditions --------------------------------------------------------------

/// One way the music may reach the analyzer.
#[derive(Clone, Debug, PartialEq)]
pub struct Condition {
    /// A named condition's name, or `draw-<seed>` for one drawn for teaching.
    pub name: String,
    /// What plays the music into the room.
    pub speaker: Option<Speaker>,
    /// The room, and where the speaker stands in it.
    pub room: Option<Room>,
    /// How far the microphone is from the speaker, meters.
    pub distance: f32,
    /// What picks the music up (none: the computer's own output is heard).
    pub mic: Option<Mic>,
    /// What else sounds.
    pub noise: Vec<Noise>,
    /// What happens on the computer while the music plays.
    pub events: Events,
    /// The lossy codec the music was streamed through, if any.
    pub codec: Option<Codec>,
    /// How the sound card hands the sound over.
    pub deliver: Deliver,
    /// 0 for measuring, `TEACH_SALT` for teaching: every die is salted with it.
    pub salt: u64,
}

/// What happens on the computer while the music plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Events {
    /// The player's volume is moved: steps of 3-12 dB about every 20 s, half
    /// of them ramps of 1-2 s.
    pub volume: bool,
    /// Notification sounds every 30-90 s, 6-18 dB under the music.
    pub dings: bool,
}

/// The named conditions of the battery, in its order.
pub const BATTERY: [&str; 12] = [
    "clean", "rate44", "blocks", "volume", "dings", "system", "room", "living", "phone", "desk", "party", "headset",
];

/// Named conditions reported apart: `blocks` with no frame of the picture
/// late, `system` with a stopped player's silence handed over as zeros
/// (loopback that does not stall), and `living` through the strong noise
/// suppression some systems put on a microphone. Each rolls its twin's
/// dice, so that only what sets it apart differs. And `laptop`, one that
/// hears its own speakers, which have no low end.
pub const APART: [&str; 4] = ["blocks-smooth", "system-zeros", "suppressed", "laptop"];

/// Whose dice a condition rolls: its own, or its twin's (one without some
/// of its parts, the whole one's).
fn twin(name: &str) -> &str {
    match name.split("-no-").next().unwrap_or(name) {
        "blocks-smooth" => "blocks",
        "system-zeros" => "system",
        "suppressed" => "living",
        name => name,
    }
}

/// The music as it is: today's measures.
pub fn clean() -> Condition {
    Condition {
        name: "clean".into(),
        speaker: None,
        room: None,
        distance: 0.0,
        mic: None,
        noise: Vec::new(),
        events: Events {
            volume: false,
            dings: false,
        },
        codec: None,
        deliver: Deliver::IDEAL,
        salt: 0,
    }
}

/// A named condition with some of its parts turned off, to tell which of
/// them costs what: "living-no-agc", "living-no-room-no-noise". The others
/// are as they were, and so are its dice (`twin`). The parts:
/// - `speaker`: it plays the music as it is, from where it stood;
/// - `limiter`: the speaker's, or its compressor;
/// - `room`: the speaker is heard with nothing around it;
/// - `noise`: what else sounds, and the microphone's own hiss;
/// - `agc`: the gain control;
/// - `clip`: what is too loud for the microphone;
/// - `mic`: what the microphone's response takes from the sound;
/// - `lowcut` and `topcut`: what the speaker and the microphone take from
///   the low end and from the top.
fn without(name: &str) -> Option<Condition> {
    let (whole, parts) = name.split_once("-no-")?;
    let mut c = Condition {
        name: name.into(),
        ..named(whole)?
    };
    for part in parts.split("-no-") {
        let (speaker, mic) = (c.speaker.as_mut(), c.mic.as_mut());
        match part {
            "speaker" => speaker.map(|s| (s.curve, s.squeeze) = (Vec::new(), None)),
            "limiter" => speaker.map(|s| s.squeeze = None),
            "room" => c.room.take().map(|_| ()),
            "noise" => {
                c.noise.clear();
                mic.map(|m| m.hiss = -200.0)
            }
            "agc" => mic.map(|m| m.agc = None),
            "clip" => mic.map(|m| m.clip = 0.0),
            "mic" => mic.map(|m| m.curve.clear()),
            "lowcut" | "topcut" => {
                let cut = if part == "lowcut" { Shape::High } else { Shape::Low };
                for curve in [speaker.map(|s| &mut s.curve), mic.map(|m| &mut m.curve)] {
                    curve?.retain(|f| f.shape != cut);
                }
                Some(())
            }
            _ => None,
        }?;
    }
    Some(c)
}

/// A named condition (the battery's, or one reported apart), or one of
/// them without some of its parts (`without`).
pub fn named(name: &str) -> Option<Condition> {
    if name.contains("-no-") {
        return without(name);
    }
    let blocks = Deliver {
        blocks: Blocks::Drawn,
        jitter: 0.3,
        delay: (0.01, 0.06),
        slow: true,
        ..Deliver::IDEAL
    };
    let mut c = Condition {
        name: name.into(),
        ..clean()
    };
    match name {
        "clean" => {}
        "rate44" => c.deliver.rate = 44_100,
        "blocks" => c.deliver = blocks,
        "blocks-smooth" => c.deliver = Deliver { slow: false, ..blocks },
        "volume" => c.events.volume = true,
        "dings" => c.events.dings = true,
        "system" | "system-zeros" => {
            c.events = Events {
                volume: true,
                dings: true,
            };
            c.codec = Some(Codec::STREAMED);
            c.deliver = Deliver {
                rate: 44_100,
                stall: name == "system",
                ..blocks
            };
        }
        "room" => {
            (c.speaker, c.room, c.distance) = (Speaker::named("full"), Room::named("living"), 3.0);
            c.mic = Some(Mic {
                level: -26.0,
                ..Mic::named("usb")?
            });
            c.noise = vec![Noise::Fan(Level::Snr(20.0))];
            c.deliver.channels = 1;
        }
        "living" | "suppressed" => {
            (c.speaker, c.room, c.distance) = (Speaker::named("bluetooth"), Room::named("living"), 3.0);
            c.mic = Some(Mic {
                level: -32.0,
                agc: Some(Agc::NAMED),
                suppress: if name == "suppressed" {
                    Suppress::Strong
                } else {
                    Suppress::Off
                },
                ..Mic::named("laptop")?
            });
            c.noise = vec![Noise::Fan(Level::Snr(35.0))];
        }
        // (As loud, and as far over the noise, as a real one recorded itself
        // on 2026-12-16. Its speaker and microphone together took as much of
        // the low end as this speaker alone, `laptop-no-mic`: 21 dB at 100 Hz.)
        "laptop" => {
            (c.speaker, c.room, c.distance) = (Speaker::named("laptop"), Room::named("living"), 0.5);
            c.mic = Some(Mic {
                level: -25.0,
                ..Mic::named("laptop")?
            });
            c.noise = vec![Noise::Fan(Level::Snr(28.0))];
        }
        "phone" => {
            (c.speaker, c.room, c.distance) = (Speaker::named("phone"), Room::named("bedroom"), 1.0);
            c.mic = Some(Mic {
                level: -30.0,
                ..Mic::named("laptop")?
            });
            c.noise = vec![
                Noise::Hum {
                    hz: 60.0,
                    harmonics: HUM,
                    level: Level::Dbfs(-62.0),
                },
                Noise::Hiss(Level::Dbfs(-70.0)),
            ];
        }
        "desk" => {
            (c.speaker, c.room, c.distance) = (Speaker::named("full"), Room::named("office"), 1.5);
            c.mic = Some(Mic {
                level: -26.0,
                suppress: Suppress::Mild,
                ..Mic::named("usb")?
            });
            c.noise = vec![Noise::Typing(Level::Snr(40.0))];
            (c.deliver.rate, c.deliver.channels) = (44_100, 1);
        }
        "party" => {
            (c.speaker, c.room, c.distance) = (Speaker::named("pa"), Room::named("hall"), 6.0);
            c.mic = Some(Mic {
                level: -20.0,
                agc: Some(Agc::NAMED),
                clip: 0.035,
                ..Mic::named("laptop")?
            });
            c.noise = vec![Noise::Babble {
                talkers: (6, 10),
                level: Level::Snr(10.0),
            }];
        }
        "headset" => {
            (c.speaker, c.room, c.distance) = (Speaker::named("bluetooth"), Room::named("living"), 2.0);
            c.mic = Some(Mic {
                level: -30.0,
                agc: Some(Agc::NAMED),
                ..Mic::named("headset")?
            });
            c.noise = vec![Noise::Fan(Level::Snr(30.0))];
            c.deliver = Deliver {
                rate: 16_000,
                channels: 1,
                blocks: Blocks::Seconds(0.02),
                jitter: 0.3,
                delay: (0.03, 0.06),
                ..Deliver::IDEAL
            };
        }
        _ => return None,
    }
    Some(c)
}

/// The battery's named conditions, in its order.
pub fn battery() -> Vec<Condition> {
    BATTERY.iter().copied().filter_map(named).collect()
}

/// The named conditions reported apart.
pub fn apart() -> Vec<Condition> {
    APART.iter().copied().filter_map(named).collect()
}

/// The condition `BUTTERCANDY_CAPTURE` names.
pub fn from_env() -> Option<Condition> {
    wanted(std::env::var("BUTTERCANDY_CAPTURE").ok().as_deref())
}

/// The condition a value of `BUTTERCANDY_CAPTURE` names: none when it is
/// unset, empty or `clean` (the measures then hear as they always have).
/// `draw` and `draw-loud` are for teaching only, where each song draws its
/// own.
pub fn wanted(value: Option<&str>) -> Option<Condition> {
    match value.map(str::trim) {
        None | Some("" | "clean") => None,
        Some(name @ ("draw" | "draw-loud")) => {
            panic!("BUTTERCANDY_CAPTURE={name} is for teaching, which draws a condition for each song")
        }
        Some(name) if name.starts_with("life") => panic!(
            "BUTTERCANDY_CAPTURE={name} is a stream of songs: only the measures of streams hear one (trials/capture.rs)"
        ),
        Some(name) => Some(named(name).unwrap_or_else(|| {
            panic!(
                "BUTTERCANDY_CAPTURE={name} names no condition. These do: {}",
                [&BATTERY[..], &APART[..]].concat().join(", ")
            )
        })),
    }
}

/// The condition a song is taught through: as `wanted` reads
/// `BUTTERCANDY_CAPTURE`, or with `draw`, one drawn for the song from its
/// own seed (`Condition::draw`; with `draw-loud`, `Condition::draw_loud`).
pub fn for_teaching(music: &[f32]) -> Option<Condition> {
    taught(std::env::var("BUTTERCANDY_CAPTURE").ok().as_deref(), music)
}

/// `for_teaching`, for a value of `BUTTERCANDY_CAPTURE`.
pub fn taught(value: Option<&str>, music: &[f32]) -> Option<Condition> {
    match value.map(str::trim) {
        Some("draw") => Some(Condition::draw(seed_of(music))),
        Some("draw-loud") => Some(Condition::draw_loud(seed_of(music))),
        value => wanted(value),
    }
}

/// What is heard through the condition `BUTTERCANDY_CAPTURE` names is kept
/// as: the condition's name, and a stamp of its definition and of the
/// simulator's version (for `draw`, of the version alone: the ranges drawn
/// from are the code's). None when no condition is named.
pub fn kept_as() -> Option<(String, Vec<u8>)> {
    stamp_for(std::env::var("BUTTERCANDY_CAPTURE").ok().as_deref())
}

/// `kept_as`, for a value of `BUTTERCANDY_CAPTURE`.
pub fn stamp_for(value: Option<&str>) -> Option<(String, Vec<u8>)> {
    let (name, digest) = match value.map(str::trim) {
        Some(name @ ("draw" | "draw-loud")) => (
            name.to_string(),
            fnv(format!("{VERSION}:{name}:{TEACH_SALT}").as_bytes()),
        ),
        value => {
            let c = wanted(value)?;
            (c.name.clone(), c.digest())
        }
    };
    let stamp = format!("buttercandy capture {name} {digest:016x}\n").into_bytes();
    Some((name, stamp))
}

/// The conditions something has been heard through, in this run of the
/// tests.
static THROUGH: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// Notes that something is heard through the condition named `name` (or is
/// read from where it was kept, heard through it before).
pub fn heard_through(name: &str) {
    let mut through = THROUGH.lock().unwrap_or_else(|e| e.into_inner());
    if !through.contains(name) {
        through.insert(name.into());
    }
}

/// Refuses a score where `BUTTERCANDY_CAPTURE` names a condition and nothing
/// has been heard through it: a measure that does not know the switch (it
/// feeds an analyzer for itself) has heard the music clean, and its scores
/// may not be kept as heard through a condition.
pub fn refuse_unheard() {
    let value = std::env::var("BUTTERCANDY_CAPTURE").unwrap_or_default();
    let through = THROUGH.lock().unwrap_or_else(|e| e.into_inner()).clone();
    assert!(
        is_heard(&value, &through),
        "nothing was heard through BUTTERCANDY_CAPTURE={value}, only through {through:?}: this measure does not know \
         the switch (it must hear through judge::play or capture::hand_over)"
    );
}

/// Whether a score may be kept as heard through what `value` (of
/// `BUTTERCANDY_CAPTURE`) names, with `through` heard through so far.
fn is_heard(value: &str, through: &BTreeSet<String>) -> bool {
    match value.trim() {
        "" | "clean" => true,
        // (A stream's microphone is named after the `@`.)
        name => through.contains(name.rsplit('@').next().unwrap_or(name)),
    }
}

/// A piece of music's seed, from its samples: so a song is heard through a
/// condition alike in every measure, wherever it stands in whatever list.
pub fn seed_of(music: &[f32]) -> u64 {
    music.iter().fold(0xcbf2_9ce4_8422_2325, |h, v| {
        (h ^ v.to_bits() as u64).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Hand `music` (stereo, at `rate`) to `a` as it would reach the analyzer
/// through `c`, at `fps` frames of the picture a second (`feed`), the
/// analyzer told where the music comes from as the app would tell it.
pub fn hand_over(
    c: &Condition,
    music: &[f32],
    rate: u32,
    a: &mut Analysis,
    fps: f32,
    each: impl FnMut(&mut Analysis, f64),
) {
    a.heard_by(c.source());
    feed(&c.apply(music, rate, seed_of(music)), a, fps, each);
}

impl Condition {
    /// Where the app would say the music comes from: a microphone, or the
    /// system's own sound.
    pub fn source(&self) -> Source {
        if self.mic.is_some() {
            Source::Mic
        } else {
            Source::System
        }
    }

    /// A key for what this condition makes of the music: its whole
    /// definition and the simulator's version. Sound kept under another key
    /// is not this condition's.
    pub fn digest(&self) -> u64 {
        fnv(format!("{VERSION}:{self:?}").as_bytes())
    }

    fn dice(&self, part: &str, piece: u64) -> Rng {
        dice(twin(&self.name), part, piece, self.salt)
    }

    /// Whether it leaves the music as it is (its rate and channels aside).
    fn untouched(&self) -> bool {
        self.speaker.is_none()
            && self.mic.is_none()
            && self.noise.is_empty()
            && self.codec.is_none()
            && !self.events.volume
            && !self.events.dings
    }

    /// What the analyzer would be given of `music` (interleaved stereo at
    /// `rate`) under this condition, for the piece seeded `seed`.
    pub fn apply(&self, music: &[f32], rate: u32, seed: u64) -> Captured {
        heard_through(&self.name);
        let frames = music.len() / 2;
        let mut spans = vec![Span {
            from: 0.0,
            to: frames as f64 / rate as f64,
            kind: Kind::Music(0),
        }];
        let mut clipped = 0.0;
        let channels = self.deliver.channels.max(1);
        let audio = if self.untouched() && self.deliver.rate == rate && channels == 2 {
            music[..2 * frames].to_vec()
        } else {
            let (mut left, mut right): (Vec<f32>, Vec<f32>) =
                music.as_chunks::<2>().0.iter().map(|&[l, r]| (l, r)).unzip();
            let loud = level(music);
            // (The music was streamed before the computer plays it: its
            // codec does not hear the volume moved, nor the dings.)
            if let Some(codec) = &self.codec {
                code(&mut left, rate, codec);
                code(&mut right, rate, codec);
            }
            if self.events.volume {
                volume(&mut left, &mut right, rate, &mut self.dice("volume", seed), &mut spans);
            }
            if self.events.dings {
                dings(
                    &mut left,
                    &mut right,
                    rate,
                    loud,
                    &mut self.dice("dings", seed),
                    &mut spans,
                );
            }
            let heard = match &self.mic {
                Some(mic) => {
                    let (heard, share) = self.hear(mic, left, right, rate, seed);
                    clipped = share;
                    heard
                }
                None => resample(vec![left, right], rate, self.deliver.rate),
            };
            interleave(&heard, channels)
        };
        let (blocks, slow) = self.deliver.schedule(&audio, channels, &mut self.dice("deliver", seed));
        Captured {
            audio,
            channels,
            rate: self.deliver.rate,
            blocks,
            spans,
            slow,
            clipped,
        }
    }

    /// The music played into the room and picked up: what each of the
    /// microphone's capsules gives at the device's rate, and the share of
    /// samples clipped.
    fn hear(&self, mic: &Mic, left: Vec<f32>, right: Vec<f32>, rate: u32, seed: u64) -> (Vec<Vec<f32>>, f32) {
        let frames = left.len();
        let (sources, spread, q) = match &self.speaker {
            Some(s) => (s.play(&left, &right, rate), s.spread, s.q),
            None => (vec![left, right], 0.3, 2.0),
        };
        let (mut capsules, spots) = match &self.room {
            Some(room) => {
                let (from, to) = room.places(self.distance, sources.len(), spread, mic.capsules);
                let paths = room.impulses(&from, &to, q, rate, &mut self.dice("room", 0));
                (convolve(&sources, &paths, frames), to)
            }
            None => {
                let mono: Vec<f32> = (0..frames)
                    .map(|i| sources.iter().map(|s| s[i]).sum::<f32>() / sources.len() as f32)
                    .collect();
                (vec![mono; mic.capsules.max(1)], Vec::new())
            }
        };
        drop(sources);
        // How loud the music reaches the microphone.
        let now = mean_level(&capsules);
        if now > -200.0 {
            let g = gain(mic.level - now);
            for c in &mut capsules {
                scale(c, g);
            }
        }
        let reference = weighted(&capsules[0], rate);
        // The room's noise, the microphone's response, then its own hiss and
        // what its circuit picks up.
        let mut rng = self.dice("noise", seed);
        let places = self.room.as_ref().map(|room| (room, spots.as_slice()));
        let count = capsules.len();
        for noise in self.noise.iter().filter(|n| n.acoustic()) {
            let made = noise.make(frames, rate, count, places, &mut rng);
            add(&mut capsules, made, noise.level(), reference, rate);
        }
        for c in &mut capsules {
            shape(&mic.curve, rate as f32, c);
        }
        let hiss = (0..count).map(|_| white(frames, &mut rng)).collect();
        add(&mut capsules, hiss, Level::Dbfs(mic.hiss), reference, rate);
        for noise in self.noise.iter().filter(|n| !n.acoustic()) {
            let made = noise.make(frames, rate, count, places, &mut rng);
            add(&mut capsules, made, noise.level(), reference, rate);
        }
        // The device: its rate, its gain and full scale, then what it does
        // to the sound.
        let device = self.deliver.rate;
        let mut capsules = resample(capsules, rate, device);
        if mic.clip > 0.0 {
            drive(&mut capsules, mic.clip);
        }
        let (mut over, mut total) = (0usize, 0usize);
        for v in capsules.iter_mut().flatten() {
            total += 1;
            if v.abs() > 1.0 {
                over += 1;
                *v = v.clamp(-1.0, 1.0);
            }
        }
        for c in &mut capsules {
            suppress(c, device, mic.suppress);
        }
        if let Some(how) = mic.agc {
            agc(&mut capsules, device, how);
        }
        for v in capsules.iter_mut().flatten() {
            *v = (v.clamp(-1.0, 1.0) * 32768.0).round().clamp(-32768.0, 32767.0) / 32768.0;
        }
        (capsules, over as f32 / total.max(1) as f32)
    }

    /// A condition drawn for teaching from the teaching spread: one speaker,
    /// room, distance (1-6 m), microphone, a gain control or none, some
    /// suppression or none, and a noise or two, each drawn from ranges of
    /// parts. It never gives a named part (one that comes too close is drawn
    /// again), never a hall, a phone's speaker, a headset's microphone,
    /// babble, typing or strong suppression, and nothing that moves the
    /// music in time.
    pub fn draw(seed: u64) -> Self {
        let mut rng = dice("draw", "condition", seed, TEACH_SALT);
        loop {
            let c = drawn(seed, &mut rng);
            if !c.near_named() {
                return c;
            }
        }
    }

    /// `draw`, with the microphone driven to its limit as it is close to
    /// loud music: one in two hundred to one in sixteen of the samples it
    /// hears is clipped.
    pub fn draw_loud(seed: u64) -> Self {
        let mut drawn = Self::draw(seed);
        if let Some(mic) = &mut drawn.mic {
            mic.clip = dice("draw", "limit", seed, TEACH_SALT).ratio(0.005, 0.06);
        }
        drawn
    }

    /// Whether its speaker, room or microphone comes close to a named one:
    /// curves within 3 dB at every third of an octave from 50 Hz to 16 kHz;
    /// a room within 15% in every dimension and 20% in every octave's
    /// ringing; a gain control within 2 dB of the same level and 1.5 times
    /// the same speeds; or a suppression that takes off about as much.
    fn near_named(&self) -> bool {
        let thirds: Vec<f32> = (0..26).map(|i| 50.0 * 2f32.powf(i as f32 / 3.0)).collect();
        let close = |a: &[Filter], b: &[Filter]| {
            thirds
                .iter()
                .all(|&hz| (curve_db(a, hz, 48_000.0) - curve_db(b, hz, 48_000.0)).abs() < 3.0)
        };
        let speaker = self.speaker.as_ref().is_some_and(|s| {
            SPEAKERS
                .iter()
                .copied()
                .filter_map(Speaker::named)
                .any(|n| close(&s.curve, &n.curve))
        });
        let mic = self.mic.as_ref().is_some_and(|m| {
            MICS.iter()
                .copied()
                .filter_map(Mic::named)
                .any(|n| close(&m.curve, &n.curve))
        });
        let room = self.room.as_ref().is_some_and(|r| {
            ROOMS.iter().copied().filter_map(Room::named).any(|n| {
                (0..3).all(|d| (r.size[d] / n.size[d] - 1.0).abs() < 0.15)
                    && (0..6).all(|b| (r.rt60[b] / n.rt60[b] - 1.0).abs() < 0.2)
            })
        });
        let gains = self.mic.as_ref().and_then(|m| m.agc).is_some_and(|g| {
            let times = |a: f32, b: f32| (a / b).max(b / a);
            (g.target - Agc::NAMED.target).abs() < 2.0
                && times(g.attack, Agc::NAMED.attack) < 1.5
                && times(g.release, Agc::NAMED.release) < 1.5
        });
        let cleans = self.mic.as_ref().is_some_and(|m| match m.suppress {
            Suppress::Off => false,
            Suppress::Mild | Suppress::Strong => true,
            Suppress::By { over, most } => (over - 1.5).abs() < 0.2 && (most - 15.0).abs() < 2.0,
        });
        speaker || mic || room || gains || cleans
    }
}

/// One try at a teaching draw (`Condition::draw` keeps those far from the
/// named parts).
fn drawn(seed: u64, rng: &mut Rng) -> Condition {
    // The speaker.
    let mut curve = Filter::highs(rng.ratio(40.0, 250.0), if rng.chance(0.5) { 2 } else { 4 });
    curve.extend(Filter::lows(rng.ratio(9000.0, 20_000.0), 2));
    for _ in 0..rng.below(4) {
        curve.push(Filter::peak(
            rng.ratio(80.0, 8000.0),
            rng.within(-6.0, 6.0),
            rng.within(0.7, 2.5),
        ));
    }
    let squeeze = rng.chance(0.6).then(|| Squeeze {
        threshold: rng.within(-20.0, -4.0),
        ratio: rng.ratio(2.0, 20.0),
        attack: rng.within(0.001, 0.01),
        release: rng.within(0.05, 0.3),
    });
    let mono = rng.chance(0.5);
    let mut speaker = Speaker {
        name: "drawn".into(),
        curve,
        squeeze,
        mono,
        spread: if mono { 0.0 } else { rng.within(0.2, 2.5) },
        q: rng.within(1.0, 5.0),
    };
    // The room, and where the speaker and the microphone stand in it.
    let size = [rng.within(2.5, 8.0), rng.within(2.5, 7.0), rng.within(2.3, 3.5)];
    let mid = rng.within(0.2, 0.8);
    let lean = [
        rng.within(1.0, 1.5),
        rng.within(1.0, 1.25),
        rng.within(0.9, 1.1),
        1.0,
        rng.within(0.9, 1.1),
        rng.within(0.7, 1.0),
    ];
    // (Leaning so that 500 Hz and 1 kHz ring `mid` between them.)
    let middle = 0.5 * (lean[2] + lean[3]);
    let mut room = Room {
        name: "drawn".into(),
        size,
        rt60: lean.map(|l| mid * l / middle),
        speaker_at: [size[0] / 2.0, size[1] / 2.0, 1.0],
        toward: 0.0,
        mic_height: rng.within(0.6, 1.5),
    };
    speaker.spread = speaker.spread.min(size[0].min(size[1]) - 1.0);
    let capsules = 1 + rng.below(2);
    let mut distance = rng.within(1.0, 6.0);
    let mut placed = false;
    for attempt in 0..200 {
        room.speaker_at = [
            rng.within(0.3, size[0] - 0.3),
            rng.within(0.3, size[1] - 0.3),
            rng.within(0.5, 1.8),
        ];
        room.toward = rng.within(-PI, PI);
        let (from, to) = room.places(distance, 2, speaker.spread, 2);
        if from.iter().chain(&to).all(|&p| room.inside(p, 0.2)) {
            placed = true;
            break;
        }
        if attempt % 20 == 19 {
            distance = (distance * 0.85).max(1.0);
        }
    }
    if !placed {
        (room.speaker_at, room.toward, distance) = ([size[0] / 2.0, size[1] / 2.0, 1.0], 0.0, 1.0);
    }
    // The microphone.
    let mut curve = Filter::highs(rng.ratio(50.0, 200.0), 2);
    curve.extend(Filter::lows(
        rng.ratio(8500.0, 18_000.0),
        if rng.chance(0.5) { 2 } else { 4 },
    ));
    for _ in 0..rng.below(3) {
        curve.push(Filter::peak(
            rng.ratio(1000.0, 6000.0),
            rng.within(-4.0, 4.0),
            rng.within(0.7, 2.0),
        ));
    }
    let mic = Mic {
        name: "drawn".into(),
        curve,
        hiss: rng.within(-85.0, -65.0),
        capsules,
        level: rng.within(-40.0, -20.0),
        clip: if rng.chance(0.25) { rng.within(0.0, 0.03) } else { 0.0 },
        agc: rng.chance(0.5).then(|| Agc {
            target: rng.within(-28.0, -14.0),
            attack: rng.ratio(0.005, 0.1),
            release: rng.ratio(0.4, 6.0),
            least: rng.within(-20.0, -6.0),
            most: rng.within(12.0, 36.0),
        }),
        suppress: if rng.chance(0.25) {
            Suppress::By {
                over: rng.within(1.0, 2.2),
                most: rng.within(6.0, 20.0),
            }
        } else {
            Suppress::Off
        },
    };
    // A noise or two.
    let mut noise = Vec::new();
    for _ in 0..1 + rng.below(2) {
        noise.push(match rng.below(3) {
            0 => {
                let mut curve = Filter::highs(rng.ratio(20.0, 200.0), 2);
                curve.extend(Filter::lows(rng.ratio(1000.0, 16_000.0), 2));
                if rng.chance(0.5) {
                    curve.push(Filter::peak(rng.ratio(100.0, 4000.0), rng.within(-6.0, 6.0), 1.0));
                }
                Noise::Shaped {
                    pink: rng.unit(),
                    curve,
                    level: Level::Snr(rng.within(10.0, 40.0)),
                }
            }
            1 => Noise::Hum {
                hz: if rng.chance(0.5) { 50.0 } else { 60.0 },
                harmonics: [1.0, rng.within(0.0, 0.8), rng.within(0.0, 0.6), rng.within(0.0, 0.4)],
                level: Level::Dbfs(rng.within(-80.0, -55.0)),
            },
            _ => Noise::Hiss(Level::Dbfs(rng.within(-85.0, -60.0))),
        });
    }
    Condition {
        name: format!("draw-{seed}"),
        speaker: Some(speaker),
        room: Some(room),
        distance,
        mic: Some(mic),
        noise,
        events: Events {
            volume: false,
            dings: false,
        },
        codec: None,
        deliver: Deliver {
            rate: if rng.chance(0.5) { 44_100 } else { 48_000 },
            channels: capsules,
            ..Deliver::IDEAL
        },
        salt: TEACH_SALT,
    }
}

// ---- what comes out, and how it is handed over --------------------------------------

/// What the analyzer would be given.
#[derive(Clone, Debug)]
pub struct Captured {
    /// Interleaved, `channels` to a frame, at `rate`.
    pub audio: Vec<f32>,
    pub channels: usize,
    pub rate: u32,
    /// How the sound card hands it over: none for even pieces at every
    /// frame of the picture (as the measures always have).
    pub blocks: Vec<Block>,
    /// What sounds when, seconds into the music.
    pub spans: Vec<Span>,
    /// Frames of the picture that come late: when (seconds) and how long.
    pub slow: Vec<(f64, f32)>,
    /// The share of samples the microphone clipped.
    pub clipped: f32,
}

/// One block of frames as a sound card hands it over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    /// Its first frame.
    pub start: usize,
    pub frames: usize,
    /// When it is handed over, seconds into the music.
    pub arrives: f64,
    /// Whether it is handed over at all (loopback may send nothing once the
    /// player has stopped).
    pub sent: bool,
}

impl Block {
    /// The delay cpal reports for it: from when its first frame was captured
    /// to when it is handed over.
    pub fn reported(&self, rate: u32) -> f64 {
        self.arrives - self.start as f64 / rate as f64
    }
}

/// What sounds from when to when, seconds into the music.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub from: f64,
    pub to: f64,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// A piece of music (which one, in a stream of several).
    Music(usize),
    /// Somebody talking.
    Talk,
    /// Somebody talking over a piece of music (which one).
    TalkOver(usize),
    /// An ad.
    Ad,
    /// Nothing but the room's own noise, as a microphone hears silence.
    Room,
    /// Nothing at all.
    Silence,
    /// Music going on with the player muted.
    Muted,
    /// A notification sound.
    Ding,
    /// The player's volume moved, from and to (dB).
    Volume { from: f32, to: f32 },
}

/// How the sound card hands the sound over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deliver {
    /// The device's sample rate.
    pub rate: u32,
    /// Its channels: 1 is a mono mix, and from 3 up the music is on the
    /// front pair.
    pub channels: usize,
    pub blocks: Blocks,
    /// How far a block's arrival wanders, as a share of its length (either
    /// way).
    pub jitter: f32,
    /// The device's delay beyond a block's own length, seconds: drawn for
    /// each piece between these.
    pub delay: (f32, f32),
    /// Whether frames of the picture come late now and then: 0.3 s about
    /// every 20 s, and 1 s about every 2 min.
    pub slow: bool,
    /// Whether nothing is handed over once the player has stopped, as
    /// Windows loopback sends nothing while nothing plays: from the first
    /// block of a silence of `STOPPED` seconds.
    pub stall: bool,
}

/// How long a silence lasts where the player has stopped, at the least,
/// seconds. One that is running hands over the silence in its music, and
/// the music must not close up over it: the longest inside 220 songs is
/// 1.4 s of nothing but zeros.
pub const STOPPED: f64 = 1.5;

/// How big the blocks are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Blocks {
    /// No blocks: whole frames at every frame of the picture, as the
    /// measures always have.
    Ideal,
    /// Blocks this many seconds long.
    Seconds(f32),
    /// Drawn for each piece: 10 ms (WASAPI), 512 or 1024 frames (as at
    /// 48 kHz: 10.7 and 21.3 ms; PipeWire's), or 40 ms (a Bluetooth input).
    Drawn,
}

impl Deliver {
    pub const IDEAL: Self = Self {
        rate: 48_000,
        channels: 2,
        blocks: Blocks::Ideal,
        jitter: 0.0,
        delay: (0.0, 0.0),
        slow: false,
        stall: false,
    };

    /// The blocks `audio` is handed over in, and the frames of the picture
    /// that come late.
    fn schedule(&self, audio: &[f32], channels: usize, rng: &mut Rng) -> (Vec<Block>, Vec<(f64, f32)>) {
        let blocks = self.cut(audio, channels, rng);
        // (Drawn after the blocks, which are then the same without them.)
        let slow = if self.slow {
            slow_frames((audio.len() / channels) as f64 / self.rate as f64, rng)
        } else {
            Vec::new()
        };
        (blocks, slow)
    }

    /// `audio` cut into the blocks it is handed over in.
    fn cut(&self, audio: &[f32], channels: usize, rng: &mut Rng) -> Vec<Block> {
        let rate = self.rate as f64;
        let frames = audio.len() / channels;
        let size = match self.blocks {
            Blocks::Ideal => return Vec::new(),
            Blocks::Seconds(s) => (s as f64 * rate).round() as usize,
            Blocks::Drawn => match rng.below(4) {
                0 => (0.01 * rate).round() as usize,
                1 => 512,
                2 => 1024,
                _ => (0.04 * rate).round() as usize,
            },
        }
        .max(1);
        let period = size as f64 / rate;
        let delay = rng.within(self.delay.0, self.delay.1) as f64;
        let stopped = if self.stall {
            silences(audio, channels, (STOPPED * rate).round() as usize)
        } else {
            Vec::new()
        };
        let mut blocks = Vec::with_capacity(frames / size + 1);
        let (mut start, mut last) = (0, 0.0f64);
        while start < frames {
            let n = size.min(frames - start);
            let done = (start + n) as f64 / rate;
            let wander = rng.within(-self.jitter, self.jitter) as f64 * period;
            let arrives = (done + delay + wander).max(done + 0.0005).max(last);
            let sent = !stopped.iter().any(|s| s.start <= start && start + n <= s.end);
            blocks.push(Block {
                start,
                frames: n,
                arrives,
                sent,
            });
            (start, last) = (start + n, arrives);
        }
        blocks
    }
}

/// Where `audio` (`channels` to a frame) is nothing but zeros for `least`
/// frames or more.
fn silences(audio: &[f32], channels: usize, least: usize) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = None;
    for (i, frame) in audio.chunks_exact(channels).enumerate() {
        if frame.iter().all(|&v| v == 0.0) {
            from.get_or_insert(i);
        } else if let Some(from) = from.take() {
            found.push(from..i);
        }
    }
    found.extend(from.map(|from| from..audio.len() / channels));
    found.retain(|s: &Range<usize>| s.len() >= least);
    found
}

/// When frames of the picture come late, in `secs` of music: 0.3 s every
/// 15-25 s, and 1 s every 100-140 s, each from a time of its own.
fn slow_frames(secs: f64, rng: &mut Rng) -> Vec<(f64, f32)> {
    let mut slow = Vec::new();
    for (length, first, every) in [(0.3, (5.0, 25.0), (15.0, 25.0)), (1.0, (30.0, 150.0), (100.0, 140.0))] {
        let mut t = rng.within(first.0, first.1) as f64;
        while t < secs {
            slow.push((t, length));
            t += rng.within(every.0, every.1) as f64;
        }
    }
    slow.sort_by(|a, b| a.0.total_cmp(&b.0));
    slow
}

/// One frame of the picture: how long it took, what is handed over in it
/// (ranges of frames), and how far into the music that has come.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub dt: f32,
    pub push: Vec<Range<usize>>,
    pub heard: f64,
}

/// The frames of the picture at `fps` that hand `c` over: with no blocks,
/// whole frames each (the last few in a frame of their own), as the
/// measures have always handed songs over; with blocks, each block in the
/// first frame after it arrives (a block not sent is skipped, though the
/// music has come past it).
pub fn turns(c: &Captured, fps: f32) -> Vec<Turn> {
    let (rate, each) = (c.rate as f64, fps as f64);
    let total = c.audio.len() / c.channels.max(1);
    let mut slow = c.slow.iter().copied().peekable();
    let (mut base, mut count, mut last) = (0.0f64, 0u64, 0.0f64);
    let (mut played, mut next, mut heard) = (0usize, 0usize, 0.0f64);
    let mut turns = Vec::new();
    loop {
        let finished = if c.blocks.is_empty() {
            played >= total
        } else {
            next >= c.blocks.len()
        };
        if finished {
            break;
        }
        // (Whole samples each frame and none lost, counted as the measures
        // count them until a frame comes late.)
        let (now, dt, until) = match slow.peek() {
            Some(&(when, length)) if when <= last => {
                slow.next();
                (base, count) = (last + length as f64, 0);
                (base, length, (base * rate).round())
            }
            _ => {
                count += 1;
                if base == 0.0 {
                    (count as f64 / each, 1.0 / fps, (count as f64 * rate / each).round())
                } else {
                    let now = base + count as f64 / each;
                    (now, 1.0 / fps, (now * rate).round())
                }
            }
        };
        last = now;
        let mut push = Vec::new();
        if c.blocks.is_empty() {
            let until = (until as usize).min(total);
            if until > played {
                push.push(played..until);
                played = until;
            }
            heard = played as f64 / rate;
        } else {
            while let Some(b) = c.blocks.get(next).filter(|b| b.arrives <= now) {
                if b.sent {
                    push.push(b.start..b.start + b.frames);
                }
                heard = (b.start + b.frames) as f64 / rate;
                next += 1;
            }
        }
        turns.push(Turn { dt, push, heard });
    }
    turns
}

/// Hand `c` over to the analyzer as the app does, at `fps` frames of the
/// picture a second: `each` sees the analyzer after every frame, with where
/// in the music the picture then stands (seconds). That is as far as the
/// analyzer has heard, and on from there by the picture's own clock until
/// the next block comes: the count it shows, and how old it says each hit
/// is, are by that clock. What it keeps of every hop and every look
/// (`Analysis::told`, `looks`) is kept in step with the music (`line_up`).
pub fn feed(c: &Captured, a: &mut Analysis, fps: f32, mut each: impl FnMut(&mut Analysis, f64)) {
    let tap = Tap::new();
    tap.set_rate(c.rate);
    let (rate, channels) = (c.rate as f64, c.channels.max(1));
    let (mut kept, mut stands) = ([0; 2], 0.0f64);
    for turn in turns(c, fps) {
        if let Some(first) = turn.push.first().filter(|_| !a.flowing) {
            begin_again(a, first.start as f64 / rate, &mut kept);
        }
        for r in &turn.push {
            tap.push_interleaved(&c.audio[r.start * channels..r.end * channels], channels);
        }
        a.update(Some(&tap), turn.dt);
        let now = turn.heard - (tap.written() as f64 - a.heard_to() as f64) / rate;
        line_up(a, now - (a.est - a.fed as f64).max(0.0) / rate, &mut kept);
        // (In a silence that stalls, the clock may come a hair behind what
        // it has shown.)
        stands = stands.max(now);
        each(a, stands);
    }
}

/// Where sound comes in after a wait, for the first block of all or for a
/// player that had stopped: until then the analyzer heard silence by the
/// picture's clock, for longer than the music is silent. What `a` keeps is
/// cut back to where the sound starts, `start` seconds into the music, and
/// the look at hand begins with it (so to the nearest look).
fn begin_again(a: &mut Analysis, start: f64, kept: &mut [usize; 2]) {
    let start = (start / PACE + 1e-6) as usize;
    if let Some(told) = &mut a.told {
        told.truncate(start);
        kept[0] = told.len();
    }
    if let Some(looks) = &mut a.looks {
        looks.truncate((start + EVERY / 2) / EVERY);
        kept[1] = looks.len();
        a.looker = Looker::new();
    }
}

/// Keeps what `a` keeps of every hop and every look in step with the music,
/// `heard` seconds into it: a measure takes the time of each from its place
/// in the list, and a teacher its marks. They fall behind where the sound
/// came in while a frame of the picture was late and was let go, for the
/// first moment after a player has stopped, and at 44.1 kHz all along: a
/// hop there is 221 samples, 5.011 ms, which is half a second in four
/// minutes. What is short is made up by hops that nobody heard
/// (`Told::missed_after`) and looks like them: the sound before going on,
/// with nothing new in it. And the silence that is heard until the first
/// block comes (up to a tenth of a second) is left out. `kept` is how many
/// of each there were before this frame.
fn line_up(a: &mut Analysis, heard: f64, kept: &mut [usize; 2]) {
    let due = (heard / PACE + 1e-6) as usize;
    if due == 0 {
        a.told.iter_mut().for_each(|told| told.truncate(kept[0]));
        a.looks.iter_mut().for_each(|looks| looks.truncate(kept[1]));
        return;
    }
    if let Some(told) = &mut a.told {
        let short = due.saturating_sub(told.len());
        if short > 0 {
            let missed = Told::missed_after(told[..kept[0]].last());
            told.splice(kept[0]..kept[0], std::iter::repeat_n(missed, short));
        }
        kept[0] = told.len();
    }
    if let Some(looks) = &mut a.looks {
        // (To the nearest look: the one at hand is not whole yet.)
        let short = ((due + EVERY / 2) / EVERY).saturating_sub(looks.len() + 1);
        if short > 0 {
            let mut like = looks[..kept[1]].last().copied().unwrap_or([0.0; WIDTH]);
            like[FLUX..MEASURES].fill(0.0);
            like[EARLY..].fill(0.0);
            looks.splice(kept[1]..kept[1], std::iter::repeat_n(like, short));
        }
        kept[1] = looks.len();
    }
}

// ---- speakers ---------------------------------------------------------------------

/// What plays the music into the room.
#[derive(Clone, Debug, PartialEq)]
pub struct Speaker {
    pub name: String,
    /// Its response.
    pub curve: Vec<Filter>,
    /// Its limiter or compressor.
    pub squeeze: Option<Squeeze>,
    /// One speaker for both channels, or a pair.
    pub mono: bool,
    /// How far apart a pair stands, meters.
    pub spread: f32,
    /// How much it beams forward (its directivity factor): the more, the
    /// less of the room is heard against it.
    pub q: f32,
}

/// A limiter or compressor: above its threshold (dB under full scale, of
/// the peak), the level rises only by one `ratio`th.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Squeeze {
    pub threshold: f32,
    pub ratio: f32,
    /// Seconds.
    pub attack: f32,
    pub release: f32,
}

/// The named speakers.
pub const SPEAKERS: [&str; 5] = ["full", "bluetooth", "laptop", "phone", "pa"];

impl Speaker {
    /// A named speaker:
    /// - full: 40 Hz-18 kHz, flat, a pair;
    /// - bluetooth: 70 Hz-16 kHz, +4 dB near 100 Hz, a limiter;
    /// - laptop: a fourth-order high-pass at 200 Hz, a limiter, a pair 30 cm
    ///   apart;
    /// - phone: 400 Hz-12 kHz, hard compression;
    /// - pa: 35 Hz-16 kHz, loud and compressed.
    pub fn named(name: &str) -> Option<Self> {
        let limiter = |threshold, release| {
            Some(Squeeze {
                threshold,
                ratio: 20.0,
                attack: 0.001,
                release,
            })
        };
        let (curve, squeeze, mono, spread, q) = match name {
            "full" => (
                [Filter::highs(40.0, 2), Filter::lows(18_000.0, 2)].concat(),
                None,
                false,
                1.8,
                3.0,
            ),
            "bluetooth" => (
                [
                    Filter::highs(82.0, 4),
                    vec![Filter::peak(100.0, 5.0, 1.0)],
                    Filter::lows(16_000.0, 2),
                ]
                .concat(),
                limiter(-6.0, 0.1),
                true,
                0.0,
                2.0,
            ),
            "laptop" => (Filter::highs(200.0, 4), limiter(-8.0, 0.08), false, 0.3, 2.0),
            "phone" => (
                [Filter::highs(400.0, 4), Filter::lows(12_000.0, 2)].concat(),
                Some(Squeeze {
                    threshold: -24.0,
                    ratio: 8.0,
                    attack: 0.002,
                    release: 0.05,
                }),
                true,
                0.0,
                1.5,
            ),
            "pa" => (
                [Filter::highs(35.0, 4), Filter::lows(16_000.0, 2)].concat(),
                Some(Squeeze {
                    threshold: -14.0,
                    ratio: 4.0,
                    attack: 0.005,
                    release: 0.15,
                }),
                true,
                0.0,
                5.0,
            ),
            _ => return None,
        };
        Some(Self {
            name: name.into(),
            curve,
            squeeze,
            mono,
            spread,
            q,
        })
    }

    /// What it makes of the music (its left and right): one source or two,
    /// played at the same mean level whatever the song.
    fn play(&self, left: &[f32], right: &[f32], rate: u32) -> Vec<Vec<f32>> {
        let mut out = if self.mono {
            vec![left.iter().zip(right).map(|(l, r)| 0.5 * (l + r)).collect()]
        } else {
            vec![left.to_vec(), right.to_vec()]
        };
        let now = mean_level(&out);
        if now > -200.0 {
            let g = gain(PLAYED - now);
            for x in &mut out {
                scale(x, g);
            }
        }
        self.sound(&mut out, rate);
        out
    }

    /// Its response and its squeeze.
    fn sound(&self, out: &mut [Vec<f32>], rate: u32) {
        for x in out.iter_mut() {
            shape(&self.curve, rate as f32, x);
        }
        if let Some(s) = &self.squeeze {
            s.run(out, rate);
        }
    }
}

impl Squeeze {
    /// Squeeze the channels together (one gain for all).
    fn run(&self, chans: &mut [Vec<f32>], rate: u32) {
        let sr = rate as f32;
        let edge = gain(self.threshold);
        let (attack, release) = ((-1.0 / (self.attack * sr)).exp(), (-1.0 / (self.release * sr)).exp());
        let slope = 1.0 / self.ratio - 1.0;
        let mut follow = 0.0f32;
        let frames = chans.first().map_or(0, Vec::len);
        for i in 0..frames {
            let peak = chans.iter().fold(0.0f32, |m, c| m.max(c[i].abs()));
            follow = peak + (follow - peak) * if peak > follow { attack } else { release };
            if follow > edge {
                let g = (follow / edge).powf(slope);
                for c in chans.iter_mut() {
                    c[i] *= g;
                }
            }
        }
    }
}

// ---- rooms -------------------------------------------------------------------------

/// A room: a box with its ringing time in each octave, and where the
/// speaker stands and which way the microphone is from it.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub name: String,
    /// Meters: length, width, height.
    pub size: [f32; 3],
    /// Its ringing time (RT60) in each of `OCTAVES`, seconds.
    pub rt60: [f32; 6],
    /// Where the speaker (the middle of a pair) stands.
    pub speaker_at: [f32; 3],
    /// Which way the microphone is from it, across the floor (radians).
    pub toward: f32,
    /// How high the microphone is.
    pub mic_height: f32,
}

/// The named rooms.
pub const ROOMS: [&str; 4] = ["bedroom", "living", "office", "hall"];

impl Room {
    /// A named room:
    /// - bedroom: 3 x 3.5 x 2.5 m, RT60 0.35 s;
    /// - living: 5 x 4 x 2.7 m, 0.5 s (0.7 s at 125 Hz);
    /// - office: 6 x 5 x 3 m, 0.45 s;
    /// - hall: 15 x 10 x 5 m, 1.2 s.
    pub fn named(name: &str) -> Option<Self> {
        let (size, rt60, speaker_at, toward) = match name {
            "bedroom" => ([3.0, 3.5, 2.5], [0.35; 6], [0.5, 1.6, 1.0], 0.08),
            "living" => ([5.0, 4.0, 2.7], [0.7, 0.5, 0.5, 0.5, 0.5, 0.5], [0.5, 1.9, 1.0], 0.1),
            "office" => ([6.0, 5.0, 3.0], [0.45; 6], [0.6, 2.3, 1.0], 0.12),
            "hall" => ([15.0, 10.0, 5.0], [1.2; 6], [0.8, 4.6, 2.2], 0.07),
            _ => return None,
        };
        Some(Self {
            name: name.into(),
            size,
            rt60,
            speaker_at,
            toward,
            mic_height: 0.8,
        })
    }

    fn volume(&self) -> f32 {
        self.size.iter().product()
    }

    fn area(&self) -> f32 {
        let [x, y, z] = self.size;
        2.0 * (x * y + x * z + y * z)
    }

    /// Its ringing time in the middle (500 Hz and 1 kHz).
    fn mid(&self) -> f32 {
        0.5 * (self.rt60[2] + self.rt60[3])
    }

    fn inside(&self, p: [f32; 3], margin: f32) -> bool {
        (0..3).all(|d| p[d] >= margin && p[d] <= self.size[d] - margin)
    }

    /// Where the sources and the capsules are: the speaker (or a pair
    /// `spread` apart) where it stands, the capsules (a pair 10 cm apart)
    /// `distance` from it toward the microphone, across the line between
    /// them.
    fn places(&self, distance: f32, sources: usize, spread: f32, capsules: usize) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
        let s = self.speaker_at;
        let rise = self.mic_height - s[2];
        let flat = (distance * distance - rise * rise).max(0.01).sqrt();
        let (sin, cos) = self.toward.sin_cos();
        let mic = [s[0] + flat * cos, s[1] + flat * sin, self.mic_height];
        let pair = |at: [f32; 3], gap: f32, n: usize| -> Vec<[f32; 3]> {
            if n < 2 {
                return vec![at];
            }
            [-0.5f32, 0.5]
                .iter()
                .map(|side| [at[0] - side * gap * sin, at[1] + side * gap * cos, at[2]])
                .collect()
        };
        (pair(s, spread, sources), pair(mic, 0.1, capsules))
    }

    /// A place `distance` from `from` toward `angle`, kept 30 cm from the
    /// walls.
    fn away(&self, from: [f32; 3], distance: f32, angle: f32, height: f32) -> [f32; 3] {
        let (sin, cos) = angle.sin_cos();
        [
            (from[0] + distance * cos).clamp(0.3, self.size[0] - 0.3),
            (from[1] + distance * sin).clamp(0.3, self.size[1] - 0.3),
            height.clamp(0.3, self.size[2] - 0.3),
        ]
    }

    /// How the room carries sound from each source to each capsule
    /// (`[source][capsule]`), at `rate`: the usual hybrid. The direct sound
    /// of the nearest pair comes at once, at full strength; the walls'
    /// reflections to the third order are image sources, at their own
    /// delays (Allen and Berkley), each wall taking what Sabine's formula
    /// says it takes; and the ringing is noise dying away in each octave as
    /// the room's RT60 says, coming in over the mixing time and joined there
    /// with the energy a diffuse field still holds then: as strong against
    /// the direct sound as the critical distance (from the speaker's
    /// directivity `q`) makes the whole field, less what has died away by
    /// the mixing time.
    fn impulses(
        &self,
        sources: &[[f32; 3]],
        capsules: &[[f32; 3]],
        q: f32,
        rate: u32,
        rng: &mut Rng,
    ) -> Vec<Vec<Vec<f32>>> {
        let sr = rate as f32;
        let (v, mid) = (self.volume(), self.mid());
        let reflects = (1.0 - (0.161 * v / (self.area() * mid)).min(0.9)).sqrt();
        let critical = 0.057 * (q * v / mid).sqrt();
        let near = sources
            .iter()
            .flat_map(|&s| capsules.iter().map(move |&c| gap(s, c)))
            .fold(f32::MAX, f32::min);
        let ringing = (near / critical).powi(2);
        let longest = self.rt60.iter().copied().fold(0.0, f32::max);
        let len = ((1.05 * longest + 0.05) * sr).ceil() as usize;
        let mixing = self.mixing();
        let joined = ringing * (-2.0 * 6.908 * mixing / mid).exp();
        let mut all = Vec::with_capacity(sources.len());
        for &s in sources {
            let mut row = Vec::with_capacity(capsules.len());
            for &c in capsules {
                let mut h = vec![0.0f32; len];
                for flips in 0..8usize {
                    for shifts in 0..125usize {
                        let flip = [flips & 1, (flips >> 1) & 1, (flips >> 2) & 1].map(|b| b as i32);
                        let shift = [shifts % 5, (shifts / 5) % 5, shifts / 25].map(|m| m as i32 - 2);
                        let order: i32 = (0..3).map(|d| (shift[d] - flip[d]).abs() + shift[d].abs()).sum();
                        if order > 3 {
                            continue;
                        }
                        let image: [f32; 3] = std::array::from_fn(|d| {
                            (1 - 2 * flip[d]) as f32 * s[d] + 2.0 * shift[d] as f32 * self.size[d]
                        });
                        let r = gap(image, c);
                        let at = ((r - near) / SOUND * sr).round() as usize;
                        if at < len {
                            h[at] += near / r * reflects.powi(order);
                        }
                    }
                }
                let tail = self.tail(len, rate, mixing, rng);
                let after: f32 = tail[((mixing * sr) as usize).min(len)..].iter().map(|v| v * v).sum();
                if after > 0.0 {
                    let k = (joined / after).sqrt();
                    for (h, t) in h.iter_mut().zip(&tail) {
                        *h += k * t;
                    }
                }
                row.push(h);
            }
            all.push(row);
        }
        all
    }

    /// When the reflections have become a diffuse field, seconds: 2 ms for
    /// every square root of a cubic meter.
    fn mixing(&self) -> f32 {
        0.002 * self.volume().sqrt()
    }

    /// The room's ringing, at no level in particular: noise in each octave
    /// dying away as the room rings there, coming in over the mixing time.
    /// Each octave's noise is made in its own share of the spectrum: all of
    /// it between the geometric middles of the octaves, handed over to the
    /// next across a sixth of an octave, the squares of the shares adding up
    /// to one (filters with gentler skirts let a slower octave's ringing
    /// into its neighbor: the living room's 250 Hz octave rang 16% long).
    /// And it is evened out over eight of its own cycles: left as it comes,
    /// it would ring up to a fifth longer or shorter than the room in an
    /// octave by chance (as a real room does when measured from one place),
    /// and a named room must ring as it is built from its own impulse.
    fn tail(&self, len: usize, rate: u32, mixing: f32, rng: &mut Rng) -> Vec<f32> {
        let sr = rate as f32;
        let n = len.next_power_of_two().max(4);
        let fourier = Fourier::new(n);
        let edges: Vec<f32> = OCTAVES.windows(2).map(|w| (w[0] * w[1]).sqrt()).collect();
        // (How far across an edge's hand-over `hz` lies, 0 to 1.)
        let across = |edge: f32, hz: f32| ((hz / edge).log2() * 6.0 + 0.5).clamp(0.0, 1.0);
        let share = |band: usize, hz: f32| {
            let below = if band > 0 {
                (0.5 * PI * across(edges[band - 1], hz)).sin()
            } else {
                1.0
            };
            let above = if band < edges.len() {
                (0.5 * PI * across(edges[band], hz)).cos()
            } else {
                1.0
            };
            below * above
        };
        let mut tail = vec![0.0f32; len];
        // (Two octaves at a time: one as the real part of what is turned
        // back, the other as the imaginary.)
        for pair in (0..OCTAVES.len()).step_by(2) {
            let (mut re, mut im) = (vec![0.0f32; n], vec![0.0f32; n]);
            for k in 1..n / 2 {
                let hz = k as f32 * sr / n as f32;
                let (a, b) = (share(pair, hz), share(pair + 1, hz));
                let (ar, ai, br, bi) = (rng.noise(), rng.noise(), rng.noise(), rng.noise());
                (re[k], im[k]) = (a * ar - b * bi, a * ai + b * br);
                (re[n - k], im[n - k]) = (a * ar + b * bi, b * br - a * ai);
            }
            fourier.run(&mut re, &mut im, true);
            for (band, mut noise) in [(pair, re), (pair + 1, im)] {
                noise.truncate(len);
                even_out(&mut noise, (8.0 * sr / OCTAVES[band]) as usize);
                let fall = (-6.908 / (sr as f64 * self.rt60[band].max(0.01) as f64)).exp();
                let mut strength = 1.0f64;
                for (i, (t, v)) in tail.iter_mut().zip(&noise).enumerate() {
                    let s = i as f32 / sr;
                    let ramp = if s < mixing {
                        0.5 - 0.5 * (PI * s / mixing).cos()
                    } else {
                        1.0
                    };
                    *t += v * strength as f32 * ramp;
                    strength *= fall;
                }
            }
        }
        tail
    }
}

fn gap(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter().zip(&b).map(|(x, y)| (x - y) * (x - y)).sum::<f32>().sqrt()
}

/// Even out a signal's power over `width` samples around each, keeping its
/// mean power.
fn even_out(x: &mut [f32], width: usize) {
    let mut sums = vec![0.0f64; x.len() + 1];
    for (i, v) in x.iter().enumerate() {
        sums[i + 1] = sums[i] + (*v as f64).powi(2);
    }
    let mean = sums[x.len()] / x.len().max(1) as f64;
    let half = width / 2;
    for (i, v) in x.iter_mut().enumerate() {
        let (from, to) = (i.saturating_sub(half), (i + half + 1).min(sums.len() - 1));
        let local = (sums[to] - sums[from]) / (to - from) as f64;
        if local > 0.0 {
            *v *= (mean / local).sqrt() as f32;
        }
    }
}

// ---- microphones --------------------------------------------------------------------

/// What picks the music up, and what the device does with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Mic {
    pub name: String,
    /// Its response.
    pub curve: Vec<Filter>,
    /// Its own hiss, dB under full scale.
    pub hiss: f32,
    /// One capsule, or a pair 10 cm apart (as many channels).
    pub capsules: usize,
    /// How loud the music reaches it (its mean, dB under full scale).
    pub level: f32,
    /// Overdriven: its gain is set so that this share of samples clips (0:
    /// not overdriven).
    pub clip: f32,
    pub agc: Option<Agc>,
    pub suppress: Suppress,
}

/// Automatic gain control: toward `target` (dB under full scale), 90% of
/// the way there in `attack` seconds where the sound grows and `release`
/// where it falls, its gain from `least` to `most` dB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Agc {
    pub target: f32,
    pub attack: f32,
    pub release: f32,
    pub least: f32,
    pub most: f32,
}

impl Agc {
    /// The one the named conditions have.
    pub const NAMED: Self = Self {
        target: -20.0,
        attack: 0.02,
        release: 2.0,
        least: -12.0,
        most: 24.0,
    };
}

/// Noise suppression, which learns the noise from the quietest its sound
/// has been in each band over a second and a half (minimum statistics)
/// and takes it off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Suppress {
    Off,
    /// At most 15 dB off.
    Mild,
    /// Up to 30 dB off, taking off three times what it learns: the strong
    /// suppression some systems put on a microphone.
    Strong,
    /// At most `most` dB off, taking off `over` times what it learns.
    By {
        over: f32,
        most: f32,
    },
}

/// The named microphones.
pub const MICS: [&str; 3] = ["laptop", "usb", "headset"];

impl Mic {
    /// A named microphone:
    /// - laptop: 150 Hz-8 kHz, +3 dB at 3 kHz, its own hiss at -68 dB, two
    ///   capsules;
    /// - usb: 80 Hz-15 kHz;
    /// - headset (in Bluetooth call mode): 100 Hz-7.5 kHz (its device runs at
    ///   16 kHz, mono).
    pub fn named(name: &str) -> Option<Self> {
        let (curve, hiss, capsules) = match name {
            "laptop" => (
                [
                    Filter::highs(150.0, 2),
                    Filter::lows(8000.0, 4),
                    vec![Filter::peak(3000.0, 3.0, 1.0)],
                ]
                .concat(),
                -68.0,
                2,
            ),
            "usb" => ([Filter::highs(80.0, 2), Filter::lows(15_000.0, 2)].concat(), -80.0, 1),
            "headset" => ([Filter::highs(100.0, 2), Filter::lows(7500.0, 4)].concat(), -70.0, 1),
            _ => return None,
        };
        Some(Self {
            name: name.into(),
            curve,
            hiss,
            capsules,
            level: -30.0,
            clip: 0.0,
            agc: None,
            suppress: Suppress::Off,
        })
    }
}

/// Raise the sound until `share` of its samples reach full scale.
fn drive(chans: &mut [Vec<f32>], share: f32) {
    let mut sizes: Vec<f32> = chans.iter().flatten().map(|v| v.abs()).collect();
    if sizes.is_empty() {
        return;
    }
    let k = (((1.0 - share as f64) * sizes.len() as f64) as usize).min(sizes.len() - 1);
    let (_, &mut edge, _) = sizes.select_nth_unstable_by(k, f32::total_cmp);
    if edge > 0.0 {
        for c in chans {
            scale(c, 1.0 / edge);
        }
    }
}

/// Noise suppression on one channel (see `Suppress`): in frames of about
/// 20 ms, half overlapped and centered (so that it keeps time), each
/// band's smoothed power against the least it has been over the last 1.5 s
/// (the least of eight stretches, raised for the least's own shortfall).
fn suppress(x: &mut [f32], rate: u32, how: Suppress) {
    let (over, floor) = match how {
        Suppress::Off => return,
        Suppress::Mild => (1.5, gain(-15.0)),
        Suppress::Strong => (3.0, gain(-30.0)),
        Suppress::By { over, most } => (over, gain(-most)),
    };
    let n = if rate <= 24_000 { 512 } else { 1024 };
    let (hop, bins) = (n / 2, n / 2 + 1);
    let fourier = Fourier::new(n);
    let window: Vec<f32> = (0..n).map(|i| (PI * (i as f32 + 0.5) / n as f32).sin()).collect();
    let len = x.len();
    let mut padded = vec![0.0f32; hop];
    padded.extend_from_slice(x);
    padded.resize(len + 2 * n, 0.0);
    let mut out = vec![0.0f32; padded.len()];
    let stretch = (1.5 * rate as f32 / hop as f32 / 8.0).ceil().max(1.0) as usize;
    let mut smooth = vec![0.0f32; bins];
    let mut least = vec![f32::MAX; bins];
    let mut known = vec![f32::MAX; bins];
    let mut past: Vec<Vec<f32>> = Vec::new();
    let (mut re, mut im) = (vec![0.0f32; n], vec![0.0f32; n]);
    let (mut frame, mut at) = (0usize, 0usize);
    while at < len + hop {
        for ((r, i), (v, w)) in re
            .iter_mut()
            .zip(im.iter_mut())
            .zip(padded[at..at + n].iter().zip(&window))
        {
            (*r, *i) = (v * w, 0.0);
        }
        fourier.run(&mut re, &mut im, false);
        for k in 0..bins {
            let p = re[k] * re[k] + im[k] * im[k];
            smooth[k] = if frame == 0 { p } else { 0.8 * smooth[k] + 0.2 * p };
            least[k] = least[k].min(smooth[k]);
            let noise = 2.5 * known[k].min(least[k]);
            let g = (1.0 - over * noise / smooth[k].max(1e-30)).max(floor);
            re[k] *= g;
            im[k] *= g;
            if k > 0 && k < n / 2 {
                re[n - k] *= g;
                im[n - k] *= g;
            }
        }
        frame += 1;
        if frame % stretch == 0 {
            past.push(std::mem::replace(&mut least, vec![f32::MAX; bins]));
            if past.len() > 8 {
                past.remove(0);
            }
            for (k, known) in known.iter_mut().enumerate() {
                *known = past.iter().map(|p| p[k]).fold(f32::MAX, f32::min);
            }
        }
        fourier.run(&mut re, &mut im, true);
        let norm = 1.0 / n as f32;
        for ((o, r), w) in out[at..at + n].iter_mut().zip(&re).zip(&window) {
            *o += r * norm * w;
        }
        at += hop;
    }
    x.copy_from_slice(&out[hop..hop + len]);
}

/// Automatic gain control (`how`), in 1 ms steps: each step's gain is what
/// the level sensed before it asks for, eased in across the step.
fn agc(chans: &mut [Vec<f32>], rate: u32, how: Agc) {
    let step = (rate / 1000).max(1) as usize;
    // (Attack and release as the times to come 90% of the way.)
    let each = step as f32 / rate as f32;
    let attack = 1.0 - (-each * LN_10 / how.attack).exp();
    let release = 1.0 - (-each * LN_10 / how.release).exp();
    let frames = chans.first().map_or(0, Vec::len);
    let (mut sensed, mut was, mut start) = (how.target, 1.0f32, 0);
    while start < frames {
        let end = (start + step).min(frames);
        let now = gain((how.target - sensed).clamp(how.least, how.most));
        let mut power = 0.0f64;
        for c in chans.iter_mut() {
            for (i, v) in c[start..end].iter_mut().enumerate() {
                power += (*v as f64).powi(2);
                *v *= was + (now - was) * (i + 1) as f32 / (end - start) as f32;
            }
        }
        let heard = db(power / ((end - start) * chans.len()) as f64).max(-100.0);
        sensed += (heard - sensed) * if heard > sensed { attack } else { release };
        (was, start) = (now, end);
    }
}

// ---- noise ---------------------------------------------------------------------------

/// How loud a noise is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    /// This many dB under the music where it is picked up (A-weighted).
    Snr(f32),
    /// Its mean, dB under full scale.
    Dbfs(f32),
}

/// The weights of mains hum's harmonics (1, 2, 3 and 5).
const HUM: [f32; 4] = [1.0, 0.5, 0.35, 0.2];

/// What else sounds.
#[derive(Clone, Debug, PartialEq)]
pub enum Noise {
    /// A fan: pink noise, low-passed at 2 kHz, all around the room.
    Fan(Level),
    /// Mains hum in the microphone's circuit: `hz` and its 2nd, 3rd and 5th
    /// harmonics, as strong as `harmonics` says against each other.
    Hum { hz: f32, harmonics: [f32; 4], level: Level },
    /// Hiss in the microphone's circuit: white noise.
    Hiss(Level),
    /// A room of people talking: between so many code-made talkers, in the
    /// room 2 m from the microphone.
    Babble { talkers: (usize, usize), level: Level },
    /// Typing by the microphone: clicks of 5-20 ms at 2-5 kHz, 5-8 a
    /// second, in bouts of 5-15 s.
    Typing(Level),
    /// Noise of a drawn color (for teaching): between white and pink (by
    /// `pink`), through `curve`, all around the room.
    Shaped {
        pink: f32,
        curve: Vec<Filter>,
        level: Level,
    },
}

impl Noise {
    fn level(&self) -> Level {
        match self {
            Noise::Fan(level) | Noise::Hiss(level) | Noise::Typing(level) => *level,
            Noise::Hum { level, .. } | Noise::Babble { level, .. } | Noise::Shaped { level, .. } => *level,
        }
    }

    /// Whether it sounds in the room (the microphone's response shapes it),
    /// or comes in after the microphone.
    fn acoustic(&self) -> bool {
        !matches!(self, Noise::Hum { .. } | Noise::Hiss(_))
    }

    /// The noise as each capsule has it, at no level in particular.
    fn make(
        &self,
        frames: usize,
        rate: u32,
        capsules: usize,
        places: Option<(&Room, &[[f32; 3]])>,
        rng: &mut Rng,
    ) -> Vec<Vec<f32>> {
        match self {
            Noise::Fan(_) => (0..capsules).map(|_| fan(frames, rate, rng)).collect(),
            Noise::Hiss(_) => (0..capsules).map(|_| white(frames, rng)).collect(),
            Noise::Shaped { pink, curve, .. } => {
                (0..capsules).map(|_| shaped(frames, rate, *pink, curve, rng)).collect()
            }
            Noise::Hum { hz, harmonics, .. } => vec![hum(frames, rate, *hz, harmonics, rng); capsules],
            Noise::Typing(_) => vec![typing(frames, rate, rng); capsules],
            Noise::Babble { talkers, .. } => {
                let count = talkers.0 + rng.below(talkers.1.saturating_sub(talkers.0) + 1);
                let crowd = babble(frames, count, rate, rng.next() as u64);
                match places {
                    Some((room, mics)) if !mics.is_empty() => {
                        let middle: [f32; 3] =
                            std::array::from_fn(|d| mics.iter().map(|m| m[d]).sum::<f32>() / mics.len() as f32);
                        let at = room.away(middle, 2.0, room.toward + 2.2, 1.5);
                        let paths = room.impulses(&[at], mics, 1.0, rate, rng);
                        convolve(&[crowd], &paths, frames)
                    }
                    _ => vec![crowd; capsules],
                }
            }
        }
    }
}

/// Add a noise to each capsule's sound, as loud as asked: against the
/// music where it is picked up (`reference`, its A-weighted level), or in
/// dB under full scale.
fn add(capsules: &mut [Vec<f32>], noise: Vec<Vec<f32>>, level: Level, reference: f32, rate: u32) {
    let g = match level {
        Level::Snr(snr) => {
            let now = weighted(&noise[0], rate);
            if now < -200.0 {
                return;
            }
            gain(reference - snr - now)
        }
        Level::Dbfs(db) => {
            let now = mean_level(&noise);
            if now < -200.0 {
                return;
            }
            gain(db - now)
        }
    };
    for (c, n) in capsules.iter_mut().zip(&noise) {
        for (v, x) in c.iter_mut().zip(n) {
            *v += g * x;
        }
    }
}

/// White noise at 0 dB.
fn white(frames: usize, rng: &mut Rng) -> Vec<f32> {
    // (Even noise between -1 and 1 has a mean power of a third.)
    let k = 1.5f32.sqrt();
    (0..frames).map(|_| k * rng.noise()).collect()
}

/// Pink noise (Paul Kellet's filter of white noise).
fn pink(frames: usize, rng: &mut Rng) -> Vec<f32> {
    let (mut b0, mut b1, mut b2) = (0.0f32, 0.0f32, 0.0f32);
    (0..frames)
        .map(|_| {
            let w = rng.noise();
            b0 = 0.99765 * b0 + w * 0.099046;
            b1 = 0.963 * b1 + w * 0.2965164;
            b2 = 0.57 * b2 + w * 1.0526913;
            b0 + b1 + b2 + w * 0.1848
        })
        .collect()
}

fn fan(frames: usize, rate: u32, rng: &mut Rng) -> Vec<f32> {
    let mut x = pink(frames, rng);
    shape(
        &[Filter::lows(2000.0, 2), Filter::highs(20.0, 2)].concat(),
        rate as f32,
        &mut x,
    );
    x
}

fn shaped(frames: usize, rate: u32, pinkness: f32, curve: &[Filter], rng: &mut Rng) -> Vec<f32> {
    let mut x = white(frames, rng);
    let mut p = pink(frames, rng);
    to_unit(&mut p);
    for (x, p) in x.iter_mut().zip(&p) {
        *x = (1.0 - pinkness).sqrt() * *x + pinkness.sqrt() * p;
    }
    shape(curve, rate as f32, &mut x);
    x
}

fn hum(frames: usize, rate: u32, hz: f32, harmonics: &[f32; 4], rng: &mut Rng) -> Vec<f32> {
    let steps = [1.0f64, 2.0, 3.0, 5.0].map(|k| k * hz as f64 / rate as f64);
    let mut phases = [0.0f64; 4].map(|_| rng.unit() as f64);
    (0..frames)
        .map(|_| {
            let mut v = 0.0f32;
            for ((p, s), a) in phases.iter_mut().zip(steps).zip(harmonics) {
                v += a * (TAU * *p as f32).sin();
                *p = (*p + s).fract();
            }
            v
        })
        .collect()
}

fn typing(frames: usize, rate: u32, rng: &mut Rng) -> Vec<f32> {
    let sr = rate as f32;
    let secs = frames as f32 / sr;
    let mut out = vec![0.0f32; frames];
    let mut t = rng.within(0.0, 3.0);
    while t < secs {
        let (end, pace) = (t + rng.within(5.0, 15.0), rng.within(5.0, 8.0));
        while t < end.min(secs) {
            let (length, hz, loud) = (
                rng.within(0.005, 0.02),
                rng.within(2000.0, 5000.0),
                rng.within(0.4, 1.0),
            );
            let mut click = Biquad::of(Filter::pass(hz, 1.5), sr);
            let fade = 0.25 * length * sr;
            let at = ((t * sr) as usize).min(frames);
            for (i, v) in out[at..].iter_mut().take((length * sr) as usize).enumerate() {
                *v += loud * (-(i as f32) / fade).exp() * click.run(rng.noise());
            }
            t += rng.within(0.5, 1.5) / pace;
        }
        t = end + rng.within(2.0, 8.0);
    }
    out
}

// ---- talk ------------------------------------------------------------------------------

/// A talker's voice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voice {
    /// Its middle pitch, Hz.
    pub pitch: f32,
    /// How far its pitch falls across a phrase, semitones.
    pub range: f32,
    /// Its formants against an average man's (a shorter tract is higher).
    pub tract: f32,
    /// Syllables a second.
    pub pace: f32,
    /// How breathy it is.
    pub breath: f32,
}

impl Voice {
    /// A voice to measure with: a chosen one for an even seed, a held one
    /// for an odd seed, whose formants lie outside the chosen voices'
    /// (0.92-1.08 of a man's; held voices 0.85-0.92 or 1.08-1.15).
    pub fn of(seed: u64) -> Self {
        let mut rng = dice("voice", "", seed, 0);
        let tract = if seed.is_multiple_of(2) {
            rng.within(0.92, 1.08)
        } else {
            let u = rng.unit();
            if u < 0.5 {
                0.85 + 0.069 * 2.0 * u
            } else {
                1.081 + 0.069 * 2.0 * (u - 0.5)
            }
        };
        Self {
            pitch: rng.ratio(95.0, 215.0),
            range: rng.within(3.0, 7.0),
            tract,
            pace: rng.within(3.8, 6.0),
            breath: rng.within(0.02, 0.08),
        }
    }
}

/// Talk, and what it is made of (seconds into it).
#[derive(Clone, Debug)]
pub struct Talk {
    /// Mono, its mean 20 dB under full scale.
    pub audio: Vec<f32>,
    pub syllables: Vec<(f32, f32)>,
    pub phrases: Vec<(f32, f32)>,
    pub vowels: Vec<(f32, f32)>,
    /// Where it hisses (its fricatives).
    pub hisses: Vec<(f32, f32)>,
    /// Its pitch every 10 ms while the voice sounds (0 while it does not).
    pub pitch: Vec<f32>,
}

/// The four formants of seven vowels (an average man's), Hz.
const VOWELS: [[f32; 4]; 7] = [
    [730.0, 1090.0, 2440.0, 3400.0],
    [270.0, 2290.0, 3010.0, 3600.0],
    [300.0, 870.0, 2240.0, 3400.0],
    [530.0, 1840.0, 2480.0, 3500.0],
    [570.0, 840.0, 2410.0, 3400.0],
    [500.0, 1500.0, 2500.0, 3500.0],
    [660.0, 1720.0, 2410.0, 3500.0],
];
/// A nasal's formants (its antiformant is a notch near 1.4 kHz).
const NASAL: [f32; 4] = [250.0, 1100.0, 2300.0, 3400.0];
/// The formants' bandwidths, Hz.
const WIDTHS: [f32; 4] = [80.0, 100.0, 140.0, 200.0];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sound {
    Quiet,
    Vowel(usize),
    /// A fricative, its noise centered here (Hz).
    Hiss(f32),
    /// A stop's closure.
    Closed,
    /// A stop's release.
    Burst,
    /// Aspiration after a stop.
    Breath,
    Nasal,
}

#[derive(Clone, Copy, Debug)]
struct Seg {
    from: f32,
    to: f32,
    sound: Sound,
    gain: f32,
    /// How far the pitch rises on it, semitones.
    accent: f32,
    phrase: usize,
}

fn put(segs: &mut Vec<Seg>, t: &mut f32, length: f32, sound: Sound, gain: f32, phrase: usize) {
    segs.push(Seg {
        from: *t,
        to: *t + length,
        sound,
        gain,
        accent: 0.0,
        phrase,
    });
    *t += length;
}

/// A consonant: a fricative (60-150 ms of noise at 2.5-8 kHz), a stop (a
/// closure, then a burst, and after an onset maybe a breath), or a nasal.
fn consonant(segs: &mut Vec<Seg>, t: &mut f32, rng: &mut Rng, onset: bool, phrase: usize) {
    let u = rng.unit();
    let (hiss, stop) = if onset { (0.3, 0.75) } else { (0.4, 0.7) };
    if u < hiss {
        let (length, hz, loud) = (
            rng.within(0.06, if onset { 0.15 } else { 0.12 }),
            rng.within(3000.0, 6500.0),
            rng.within(-6.0, 4.0),
        );
        put(segs, t, length, Sound::Hiss(hz), gain(loud), phrase);
    } else if u < stop {
        put(
            segs,
            t,
            rng.within(0.04, if onset { 0.09 } else { 0.08 }),
            Sound::Closed,
            1.0,
            phrase,
        );
        put(segs, t, rng.within(0.005, 0.015), Sound::Burst, 1.0, phrase);
        if onset && rng.chance(0.6) {
            put(segs, t, rng.within(0.01, 0.03), Sound::Breath, 1.0, phrase);
        }
    } else {
        put(segs, t, rng.within(0.04, 0.08), Sound::Nasal, 1.0, phrase);
    }
}

/// What a talker says when: phrases of 1.5-4 s (and the syllable that
/// runs over) with 0.15-0.8 s between them, of words of one to three
/// syllables, a gap of 50-150 ms after half of them; syllables at the
/// voice's pace (give or take a quarter), each a vowel with a consonant
/// before it seven times in ten and after it four in ten.
#[allow(clippy::type_complexity)]
fn plan(seconds: f32, voice: &Voice, rng: &mut Rng) -> (Vec<Seg>, Vec<(f32, f32)>, Vec<(f32, f32)>) {
    let mut segs = Vec::new();
    let (mut syllables, mut phrases) = (Vec::new(), Vec::new());
    let mut t = 0.0;
    put(&mut segs, &mut t, rng.within(0.05, 0.3), Sound::Quiet, 0.0, 0);
    while t < seconds {
        let (start, end) = (t, t + rng.within(1.5, 4.0));
        let phrase = phrases.len();
        let mut word = 1 + rng.below(3);
        while t < end {
            // (Between words, now and then, a short gap.)
            if word == 0 {
                word = 1 + rng.below(3);
                if rng.chance(0.5) {
                    put(&mut segs, &mut t, rng.within(0.05, 0.15), Sound::Quiet, 0.0, phrase);
                }
            }
            word -= 1;
            let first = t;
            if rng.chance(0.7) {
                consonant(&mut segs, &mut t, rng, true, phrase);
            }
            let coda = rng.chance(0.4);
            let length = rng.within(0.75, 1.25) / voice.pace;
            let vowel = (length - (t - first) - if coda { 0.06 } else { 0.0 }).max(0.06);
            let (which, loud) = (rng.below(VOWELS.len()), rng.within(-4.0, 2.0));
            let accent = if rng.chance(0.25) { rng.within(2.0, 4.0) } else { 0.0 };
            segs.push(Seg {
                from: t,
                to: t + vowel,
                sound: Sound::Vowel(which),
                gain: gain(loud),
                accent,
                phrase,
            });
            t += vowel;
            if coda {
                consonant(&mut segs, &mut t, rng, false, phrase);
            }
            syllables.push((first, t));
        }
        phrases.push((start, t));
        put(&mut segs, &mut t, rng.within(0.15, 0.8), Sound::Quiet, 0.0, phrase + 1);
    }
    (segs, syllables, phrases)
}

/// One formant: a two-pole resonator of unit gain at 0 Hz (Klatt's).
#[derive(Clone, Copy, Default)]
struct Klatt {
    a: f32,
    b: f32,
    c: f32,
    y1: f32,
    y2: f32,
}

impl Klatt {
    fn tune(&mut self, hz: f32, width: f32, sr: f32) {
        let r = (-PI * width / sr).exp();
        self.c = -r * r;
        self.b = 2.0 * r * (TAU * hz / sr).cos();
        self.a = 1.0 - self.b - self.c;
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.a * x + self.b * self.y1 + self.c * self.y2;
        (self.y2, self.y1) = (self.y1, y);
        y
    }
}

/// `seconds` of talk by `voice`, at `rate`. A source and a filter: pulses
/// from the glottis, falling in level up the spectrum, with jitter and
/// shimmer, their pitch falling across each phrase, rising on accents and
/// wavering; four formants gliding between vowels, each vowel swelling and
/// fading; fricatives of noise at
/// 2.5-8 kHz; stops (a closure, then a burst); nasals (low formants and an
/// antiformant). It is not language, but what tells speech from music is
/// there: loudness that comes and goes at the pace of syllables, gaps
/// between words, pitch that glides, and no steady beat.
pub fn talk(seconds: f32, voice: &Voice, rate: u32, seed: u64) -> Talk {
    let (sr, hop) = (rate as f32, (rate / 100).max(1) as usize);
    let n = (seconds * sr) as usize;
    let (segs, syllables, phrases) = plan(seconds, voice, &mut dice("talk", "plan", seed, 0));
    let mut rng = dice("talk", "sound", seed, 0);
    let ease = 1.0 - (-1.0 / (0.004 * sr)).exp();
    let glide = 1.0 - (-32.0 / (0.025 * sr)).exp();
    let tilt = 1.0 - (-TAU * 200.0 / sr).exp();
    let mut formants = VOWELS[5].map(|f| f * voice.tract);
    let mut tract = [Klatt::default(); 4];
    let (mut hiss, mut hiss_high, mut hiss_low) = (
        Biquad::of(Filter::pass(4500.0, 1.0), sr),
        Biquad::of(Filter::highs(2500.0, 2)[0], sr),
        Biquad::of(Filter::lows(8000.0, 2)[0], sr),
    );
    let mut burst = Biquad::of(Filter::highs(1500.0, 2)[0], sr);
    let mut notch = Biquad::of(Filter::peak(1400.0 * voice.tract, -20.0, 2.0), sr);
    let (mut voicing, mut hissing, mut bursting, mut breathing, mut nasal) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let (mut phase, mut source, mut f0, mut jitter, mut shimmer) = (0.0f32, 0.0f32, voice.pitch, 1.0f32, 1.0f32);
    let (mut at, mut tuned) = (0usize, 0.0f32);
    let (mut voiced, mut hissed, mut popped) = (vec![0.0f32; n], vec![0.0f32; n], vec![0.0f32; n]);
    let mut pitch = Vec::with_capacity(n / hop + 1);
    for i in 0..n {
        let t = i as f32 / sr;
        while at + 1 < segs.len() && t >= segs[at].to {
            at += 1;
        }
        let seg = segs[at];
        let sound = if t < seg.to { seg.sound } else { Sound::Quiet };
        let (v, h, b, a, m) = match sound {
            // (A vowel swells and fades, its power a half sine.)
            Sound::Vowel(_) => {
                let u = ((t - seg.from) / (seg.to - seg.from)).clamp(0.0, 1.0);
                (seg.gain * (PI * u).sin().sqrt(), 0.0, 0.0, 0.0, 0.0)
            }
            Sound::Nasal => (0.5, 0.0, 0.0, 0.0, 1.0),
            Sound::Hiss(_) => (0.0, seg.gain, 0.0, 0.0, 0.0),
            Sound::Burst => (0.0, 0.0, 1.0, 0.0, 0.0),
            Sound::Breath => (0.0, 0.0, 0.0, 1.0, 0.0),
            Sound::Quiet | Sound::Closed => (0.0, 0.0, 0.0, 0.0, 0.0),
        };
        voicing += (v - voicing) * ease;
        hissing += (h - hissing) * ease;
        bursting += (b - bursting) * ease;
        breathing += (a - breathing) * ease;
        nasal += (m - nasal) * ease;
        if i % 32 == 0 {
            let target = match sound {
                Sound::Vowel(k) => Some(VOWELS[k]),
                Sound::Nasal => Some(NASAL),
                _ => None,
            };
            if let Some(target) = target {
                for (f, g) in formants.iter_mut().zip(target) {
                    *f += (g * voice.tract - *f) * glide;
                }
            }
            for ((r, f), w) in tract.iter_mut().zip(formants).zip(WIDTHS) {
                r.tune(f, w, sr);
            }
            if let Sound::Hiss(hz) = sound
                && hz != tuned
            {
                tuned = hz;
                hiss.c = Filter::pass(hz, 1.0).coefs(sr).map(|c| c as f32);
            }
            let (from, to) = phrases.get(seg.phrase).copied().unwrap_or((0.0, 1.0));
            let along = ((t - from) / (to - from).max(0.1)).clamp(0.0, 1.0);
            let bump = match sound {
                Sound::Vowel(_) => seg.accent * (PI * (t - seg.from) / (seg.to - seg.from)).sin(),
                _ => 0.0,
            };
            let semitones = voice.range * (0.4 - 0.8 * along) + bump + 0.3 * (TAU * 0.7 * t).sin();
            f0 = (voice.pitch * 2f32.powf(semitones / 12.0)).clamp(85.0, 255.0);
        }
        phase += f0 * jitter / sr;
        let mut pulse = 0.0;
        if phase >= 1.0 {
            phase -= 1.0;
            pulse = shimmer * (100.0 / f0).sqrt();
            jitter = 1.0 + 0.01 * rng.noise();
            shimmer = 1.0 + 0.08 * rng.noise();
        }
        source += (pulse - source) * tilt;
        let excite = source * voicing + 0.1 * rng.noise() * (voice.breath * voicing + 0.3 * breathing);
        let y = tract.iter_mut().fold(excite, |y, r| r.run(y));
        voiced[i] = y + (notch.run(y) - y) * nasal;
        hissed[i] = hiss_low.run(hiss_high.run(hiss.run(rng.noise()))) * hissing;
        popped[i] = burst.run(rng.noise()) * bursting;
        if i % hop == 0 {
            pitch.push(if voicing > 0.3 { f0 } else { 0.0 });
        }
    }
    let within = |sounds: fn(Sound) -> bool| -> Vec<(f32, f32)> {
        segs.iter()
            .filter(|s| sounds(s.sound))
            .map(|s| (s.from, s.to))
            .collect()
    };
    let vowels = within(|s| matches!(s, Sound::Vowel(_)));
    let hisses = within(|s| matches!(s, Sound::Hiss(_)));
    let bursts = within(|s| s == Sound::Burst);
    // Fricatives 12 dB under the vowels, bursts 8 dB under, whatever the
    // voice's formants and pitch make of the vowels.
    let vowel = rms_within(&voiced, &vowels, sr);
    for (x, spans, under) in [(&mut hissed, &hisses, 12.0), (&mut popped, &bursts, 8.0)] {
        let now = rms_within(x, spans, sr);
        if now > 0.0 {
            scale(x, vowel * gain(-under) / now);
        }
    }
    let mut audio: Vec<f32> = voiced
        .iter()
        .zip(&hissed)
        .zip(&popped)
        .map(|((v, h), p)| v + h + p)
        .collect();
    let now = level(&audio);
    if now > -200.0 {
        scale(&mut audio, gain(-20.0 - now));
    }
    Talk {
        audio,
        syllables,
        phrases,
        vowels,
        hisses,
        pitch,
    }
}

fn rms_within(x: &[f32], spans: &[(f32, f32)], rate: f32) -> f32 {
    let (mut sum, mut count) = (0.0f64, 0usize);
    for &(from, to) in spans {
        let (a, b) = ((from * rate) as usize, ((to * rate) as usize).min(x.len()));
        if a < b {
            sum += x[a..b].iter().map(|&v| (v as f64).powi(2)).sum::<f64>();
            count += b - a;
        }
    }
    (sum / count.max(1) as f64).sqrt() as f32
}

/// A room of people talking: `count` code-made talkers, each at its own
/// level and from its own moment, `frames` long at `rate`.
pub fn babble(frames: usize, count: usize, rate: u32, seed: u64) -> Vec<f32> {
    const AT: u32 = 24_000;
    let mut rng = dice("babble", "", seed, 0);
    let seconds = frames as f32 / rate as f32;
    let n = (seconds * AT as f32).ceil() as usize + 1;
    let mut crowd = vec![0.0f32; n];
    for _ in 0..count {
        let voice = Voice::of(rng.next() as u64);
        let skip = rng.within(0.0, 2.0);
        let mut said = talk(seconds + skip + 0.1, &voice, AT, rng.next() as u64).audio;
        to_unit(&mut said);
        let g = gain(rng.within(-4.0, 4.0));
        let from = ((skip * AT as f32) as usize).min(said.len());
        for (c, v) in crowd.iter_mut().zip(&said[from..]) {
            *c += g * v;
        }
    }
    let mut out = resample(vec![crowd], AT, rate).swap_remove(0);
    out.resize(frames, 0.0);
    out
}

// ---- dings ------------------------------------------------------------------------------

/// A notification sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ding {
    /// A chime of two notes.
    Chime2,
    /// A chime of three notes.
    Chime3,
    Click,
    /// A sweep of filtered noise.
    Whoosh,
}

/// A notification sound at `rate`, mono. Chimes are sines with bell-like
/// partials (frequency modulated), each note 150-800 ms, dying away.
pub fn ding(kind: Ding, rate: u32, seed: u64) -> Vec<f32> {
    let mut rng = dice("ding", &format!("{kind:?}"), seed, 0);
    let sr = rate as f32;
    match kind {
        Ding::Chime2 | Ding::Chime3 => {
            let notes = if kind == Ding::Chime2 { 2 } else { 3 };
            let root = 523.25 * 2f32.powf(rng.below(12) as f32 / 12.0);
            let tunes = [[0.0, 4.0, 7.0], [7.0, 4.0, 0.0], [0.0, 7.0, 12.0], [12.0, 7.0, 4.0]];
            let tune = tunes[rng.below(tunes.len())];
            let (apart, ring) = (rng.within(0.08, 0.2), rng.within(0.15, 0.8));
            let mut out = vec![0.0f32; ((apart * (notes - 1) as f32 + ring) * sr) as usize + 1];
            for (k, semitones) in tune.iter().take(notes).enumerate() {
                let hz = root * 2f32.powf(semitones / 12.0);
                let start = (k as f32 * apart * sr) as usize;
                for (j, v) in out[start..].iter_mut().take((ring * sr) as usize).enumerate() {
                    let t = j as f32 / sr;
                    let fade = (-5.0 * t / ring).exp() * (t / 0.002).min(1.0);
                    let index = 2.0 * (-8.0 * t / ring).exp();
                    let bell = (TAU * hz * t + index * (TAU * 1.4 * hz * t).sin()).sin();
                    *v += fade * (0.6 * (TAU * hz * t).sin() + 0.4 * bell);
                }
            }
            out
        }
        Ding::Click => {
            let (length, hz) = ((rng.within(0.003, 0.008) * sr) as usize, rng.within(2000.0, 4000.0));
            (0..length)
                .map(|j| {
                    let t = j as f32 / sr;
                    (TAU * hz * t).sin() * (-t / 0.0015).exp()
                })
                .collect()
        }
        Ding::Whoosh => {
            let length = (rng.within(0.3, 0.7) * sr) as usize;
            let (a, b) = if rng.chance(0.5) {
                (500.0f32, 5000.0f32)
            } else {
                (5000.0, 500.0)
            };
            let mut sweep = Biquad::of(Filter::pass(a, 2.0), sr);
            (0..length)
                .map(|j| {
                    let u = j as f32 / length as f32;
                    if j % 32 == 0 {
                        sweep.c = Filter::pass(a * (b / a).powf(u), 2.0).coefs(sr).map(|c| c as f32);
                    }
                    sweep.run(rng.noise()) * (PI * u).sin()
                })
                .collect()
        }
    }
}

// ---- events inside a piece ----------------------------------------------------------------

/// One move of the player's volume: when it begins (seconds), how long it
/// takes, and from how many dB to how many.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Move {
    at: f64,
    ramp: f64,
    from: f32,
    to: f32,
}

/// Moves of the player's volume over `seconds`: steps of 3-12 dB starting
/// at full, kept between -24 and 0 dB, half of them ramps of 1-2 s; the
/// first so many seconds in, and each so many after the last.
fn moves(seconds: f64, first: (f32, f32), every: (f32, f32), rng: &mut Rng) -> Vec<Move> {
    let mut moves = Vec::new();
    let (mut now, mut t) = (0.0f32, rng.within(first.0, first.1) as f64);
    while t < seconds {
        let size = rng.within(3.0, 12.0);
        let mut to = if rng.chance(0.5) { now + size } else { now - size };
        if !(-24.0..=0.0).contains(&to) {
            to = 2.0 * now - to;
        }
        let to = to.clamp(-24.0, 0.0);
        let ramp = if rng.chance(0.5) {
            rng.within(1.0, 2.0) as f64
        } else {
            0.0
        };
        moves.push(Move {
            at: t,
            ramp,
            from: now,
            to,
        });
        now = to;
        t += ramp + rng.within(every.0, every.1) as f64;
    }
    moves
}

impl Move {
    fn span(&self) -> Span {
        Span {
            from: self.at,
            to: self.at + self.ramp,
            kind: Kind::Volume {
                from: self.from,
                to: self.to,
            },
        }
    }
}

/// One channel with the volume moved, a ramp moving evenly in dB.
fn turned(x: &mut [f32], rate: u32, moves: &[Move]) {
    let (sr, n) = (rate as f64, x.len());
    let (mut g, mut done) = (gain(moves.first().map_or(0.0, |m| m.from)), 0);
    for m in moves {
        let (start, end) = (
            ((m.at * sr) as usize).clamp(done, n),
            (((m.at + m.ramp) * sr) as usize).clamp(done, n),
        );
        scale(&mut x[done..start], g);
        let length = (end - start).max(1) as f32;
        for (i, v) in x[start..end].iter_mut().enumerate() {
            *v *= gain(m.from + (m.to - m.from) * i as f32 / length);
        }
        (g, done) = (gain(m.to), end);
    }
    scale(&mut x[done..], g);
}

/// The player's volume moved over a piece (see `Events::volume`).
fn volume(left: &mut [f32], right: &mut [f32], rate: u32, rng: &mut Rng, spans: &mut Vec<Span>) {
    let moves = moves(left.len() as f64 / rate as f64, (2.0, 14.0), (12.0, 28.0), rng);
    turned(left, rate, &moves);
    turned(right, rate, &moves);
    spans.extend(moves.iter().map(Move::span));
}

/// A notification sound `t` seconds in, in the middle of the picture, 6-18
/// dB under `loud`, and when it sounds.
fn rung(left: &mut [f32], right: &mut [f32], rate: u32, t: f64, kind: Ding, loud: f32, rng: &mut Rng) -> Span {
    let sr = rate as f64;
    let mut sound = ding(kind, rate, rng.next() as u64);
    to_unit(&mut sound);
    scale(&mut sound, gain(loud.max(-60.0) + rng.within(-18.0, -6.0)));
    let at = ((t * sr) as usize).min(left.len());
    for ((l, r), v) in left[at..].iter_mut().zip(&mut right[at..]).zip(&sound) {
        *l += v;
        *r += v;
    }
    Span {
        from: t,
        to: t + sound.len() as f64 / sr,
        kind: Kind::Ding,
    }
}

/// Notification sounds over a piece (see `Events::dings`), against the
/// music's mean level `loud`; the first comes 3-30 s in.
fn dings(left: &mut [f32], right: &mut [f32], rate: u32, loud: f32, rng: &mut Rng, spans: &mut Vec<Span>) {
    let seconds = left.len() as f64 / rate as f64;
    let mut t = rng.within(3.0, 30.0) as f64;
    while t < seconds {
        let kind = [Ding::Chime2, Ding::Chime3, Ding::Click, Ding::Whoosh][rng.below(4)];
        spans.push(rung(left, right, rate, t, kind, loud, rng));
        t += rng.within(30.0, 90.0) as f64;
    }
}

// ---- the codec ------------------------------------------------------------------------------

/// What a lossy codec (AAC, Opus, Vorbis) does to streamed music, made in
/// code: nothing above its cutoff, and its rounding noise spread across
/// each transform's whole window, so that a hit is smeared ahead of
/// itself. The transform is an MDCT of 1024 bands (windows of 2048 with a
/// sine window, without the short windows a coder switches to at a hit);
/// each quarter octave (at least four bands) is rounded so that its noise
/// is `snr` dB under it, and no finer than `floor` dB under the frame's
/// loudest band, so that quiet bands go missing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Codec {
    /// Hz.
    pub cutoff: f32,
    pub snr: f32,
    pub floor: f32,
}

impl Codec {
    /// Music as a streaming service sends it.
    pub const STREAMED: Self = Self {
        cutoff: 16_000.0,
        snr: 18.0,
        floor: 50.0,
    };
}

/// One channel through `codec`.
fn code(x: &mut [f32], rate: u32, codec: &Codec) {
    use std::f64::consts::PI as PI64;
    const M: usize = 1024;
    let n2 = 2 * M;
    let fourier = Fourier::new(n2);
    let window: Vec<f32> = (0..n2).map(|i| (PI * (i as f32 + 0.5) / n2 as f32).sin()).collect();
    // (The MDCT and its inverse as an FFT of twice the bands, turned before
    // and after.)
    let n0 = 0.5 + M as f64 / 2.0;
    let turn = |a: f64| (a.cos() as f32, a.sin() as f32);
    let pre: Vec<(f32, f32)> = (0..n2).map(|i| turn(-PI64 * i as f64 / n2 as f64)).collect();
    let post: Vec<(f32, f32)> = (0..M).map(|k| turn(-PI64 * n0 * (k as f64 + 0.5) / M as f64)).collect();
    let back: Vec<(f32, f32)> = (0..M).map(|k| turn(PI64 * n0 * k as f64 / M as f64)).collect();
    let after: Vec<(f32, f32)> = (0..n2).map(|i| turn(PI64 * (i as f64 + n0) / n2 as f64)).collect();
    // (With a window that meets Princen and Bradley's condition, the
    // inverse is scaled by 2/M for the lapped halves to add up to the
    // input.)
    let scale = 2.0 / M as f32;
    let bands = bands_of(M, rate, codec.cutoff);
    let (keep, floor) = (10f32.powf(-codec.snr / 10.0), 10f32.powf(-codec.floor / 10.0));
    let len = x.len();
    let frames = len.div_ceil(M) + 1;
    let mut padded = vec![0.0f32; (frames + 1) * M];
    padded[M..M + len].copy_from_slice(x);
    let mut out = vec![0.0f32; padded.len()];
    let (mut re, mut im) = (vec![0.0f32; n2], vec![0.0f32; n2]);
    let (mut coefs, mut rounded) = (vec![0.0f32; M], vec![0.0f32; M]);
    let mut energies = vec![0.0f32; bands.len()];
    for f in 0..frames {
        let at = f * M;
        for (i, ((r, m), (v, w))) in re
            .iter_mut()
            .zip(im.iter_mut())
            .zip(padded[at..at + n2].iter().zip(&window))
            .enumerate()
        {
            let v = v * w;
            (*r, *m) = (v * pre[i].0, v * pre[i].1);
        }
        fourier.run(&mut re, &mut im, false);
        for (k, c) in coefs.iter_mut().enumerate() {
            *c = re[k] * post[k].0 - im[k] * post[k].1;
        }
        for (e, b) in energies.iter_mut().zip(&bands) {
            *e = coefs[b.clone()].iter().map(|c| c * c).sum::<f32>() / b.len() as f32;
        }
        let loudest = energies.iter().copied().fold(0.0, f32::max);
        rounded.fill(0.0);
        for (b, e) in bands.iter().zip(&energies) {
            let noise = (e * keep).max(loudest * floor);
            if noise > 0.0 {
                let step = (12.0 * noise).sqrt();
                for k in b.clone() {
                    rounded[k] = (coefs[k] / step).round() * step;
                }
            }
        }
        for (k, (r, m)) in re.iter_mut().zip(im.iter_mut()).enumerate() {
            (*r, *m) = match rounded.get(k) {
                Some(&c) => (c * back[k].0, c * back[k].1),
                None => (0.0, 0.0),
            };
        }
        fourier.run(&mut re, &mut im, true);
        for (i, (o, w)) in out[at..at + n2].iter_mut().zip(&window).enumerate() {
            *o += (re[i] * after[i].0 - im[i] * after[i].1) * scale * w;
        }
    }
    x.copy_from_slice(&out[M..M + len]);
}

/// The codec's bands of coefficients below `cutoff`: one up to 100 Hz,
/// then a quarter octave each, and at least four coefficients.
fn bands_of(m: usize, rate: u32, cutoff: f32) -> Vec<Range<usize>> {
    let hz = |k: usize| (k as f32 + 0.5) * rate as f32 / (2 * m) as f32;
    let top = (0..m).take_while(|&k| hz(k) < cutoff).count();
    let mut bands = Vec::new();
    let mut start = 0;
    while start < top {
        let edge = if start == 0 { 100.0 } else { hz(start) * 2f32.powf(0.25) };
        let mut end = start;
        while end < top && hz(end) < edge {
            end += 1;
        }
        let end = end.max(start + 4).min(top);
        bands.push(start..end);
        start = end;
    }
    bands
}

// ---- dice ---------------------------------------------------------------------------------

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

/// SplitMix64's finish: every bit of what goes in moves every bit of what
/// comes out.
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The dice for one part of a condition and one piece: from the
/// condition's name, the part's, the piece's seed and a salt.
fn dice(name: &str, part: &str, piece: u64, salt: u64) -> Rng {
    let h = mix(fnv(name.as_bytes()) ^ mix(fnv(part.as_bytes()) ^ mix(piece ^ salt)));
    let s = (h ^ (h >> 32)) as u32;
    Rng(if s == 0 { 0x9e37_79b9 } else { s })
}

trait Roll {
    fn within(&mut self, lo: f32, hi: f32) -> f32;
    fn chance(&mut self, p: f32) -> bool;
    /// Between `lo` and `hi`, evenly by ratio (for frequencies).
    fn ratio(&mut self, lo: f32, hi: f32) -> f32;
}

impl Roll for Rng {
    fn within(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }

    fn ratio(&mut self, lo: f32, hi: f32) -> f32 {
        lo * (hi / lo).powf(self.unit())
    }
}

// ---- levels ---------------------------------------------------------------------------------

/// A mean power, in dB under full scale.
fn db(power: f64) -> f32 {
    (10.0 * (2.0 * power).max(1e-30).log10()) as f32
}

fn power(x: &[f32]) -> f64 {
    x.iter().map(|&v| v as f64 * v as f64).sum::<f64>() / x.len().max(1) as f64
}

fn level(x: &[f32]) -> f32 {
    db(power(x))
}

fn mean_level(chans: &[Vec<f32>]) -> f32 {
    let count: usize = chans.iter().map(Vec::len).sum();
    db(chans.iter().map(|c| power(c) * c.len() as f64).sum::<f64>() / count.max(1) as f64)
}

fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

fn scale(x: &mut [f32], by: f32) {
    for v in x {
        *v *= by;
    }
}

/// Bring a sound's mean level to 0 dB (silence stays silent).
fn to_unit(x: &mut [f32]) {
    let p = power(x);
    if p > 1e-24 {
        scale(x, (0.5 / p).sqrt() as f32);
    }
}

/// How the ear weighs a frequency for loudness (A-weighting), as a factor
/// on power, 1 at 1 kHz.
fn a_weight(hz: f64) -> f64 {
    let f2 = hz * hz;
    let ra = 12194f64.powi(2) * f2 * f2
        / ((f2 + 20.6f64.powi(2))
            * ((f2 + 107.7f64.powi(2)) * (f2 + 737.9f64.powi(2))).sqrt()
            * (f2 + 12194f64.powi(2)));
    (ra * 10f64.powf(2.0 / 20.0)).powi(2)
}

/// The A-weighted level of a sound, from its spectra 4096 samples at a time,
/// on a scale of its own: only the difference between two means anything.
pub fn weighted(x: &[f32], rate: u32) -> f32 {
    const N: usize = 4096;
    let fourier = Fourier::new(N);
    let window: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (TAU * i as f32 / N as f32).cos()).collect();
    let weights: Vec<f64> = (0..N / 2)
        .map(|k| a_weight(k as f64 * rate as f64 / N as f64))
        .collect();
    let (mut re, mut im) = (vec![0.0f32; N], vec![0.0f32; N]);
    let (mut total, mut count) = (0.0f64, 0usize);
    for piece in x.chunks(N) {
        re.fill(0.0);
        im.fill(0.0);
        for ((r, v), w) in re.iter_mut().zip(piece).zip(&window) {
            *r = v * w;
        }
        fourier.run(&mut re, &mut im, false);
        total += (1..N / 2)
            .map(|k| ((re[k] as f64).powi(2) + (im[k] as f64).powi(2)) * weights[k])
            .sum::<f64>();
        count += 1;
    }
    (10.0 * (total / count.max(1) as f64).max(1e-30).log10()) as f32
}

// ---- filters ----------------------------------------------------------------------------------

/// What a filter does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    High,
    Low,
    /// A bell, raised (or lowered) this many dB at its middle.
    Peak(f32),
    /// A band, at 0 dB in its middle.
    Pass,
}

/// One filter of two poles (the cookbook's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    pub shape: Shape,
    pub hz: f32,
    pub q: f32,
}

impl Filter {
    pub fn peak(hz: f32, db: f32, q: f32) -> Self {
        Self {
            shape: Shape::Peak(db),
            hz,
            q,
        }
    }

    pub fn pass(hz: f32, q: f32) -> Self {
        Self {
            shape: Shape::Pass,
            hz,
            q,
        }
    }

    /// A Butterworth high-pass of order 2 or 4, as its sections.
    pub fn highs(hz: f32, order: usize) -> Vec<Self> {
        Self::butterworth(Shape::High, hz, order)
    }

    /// A Butterworth low-pass of order 2 or 4, as its sections.
    pub fn lows(hz: f32, order: usize) -> Vec<Self> {
        Self::butterworth(Shape::Low, hz, order)
    }

    fn butterworth(shape: Shape, hz: f32, order: usize) -> Vec<Self> {
        let qs = if order >= 4 {
            vec![1.0 / (2.0 * (PI / 8.0).cos()), 1.0 / (2.0 * (3.0 * PI / 8.0).cos())]
        } else {
            vec![FRAC_1_SQRT_2]
        };
        qs.into_iter().map(|q| Self { shape, hz, q }).collect()
    }

    /// Whether it does anything at `rate` (a low-pass above what the rate
    /// reaches passes everything).
    fn acts(&self, rate: f32) -> bool {
        !(self.shape == Shape::Low && self.hz >= 0.45 * rate)
    }

    /// Its coefficients at `rate`: b0, b1, b2, a1, a2 (a0 is 1).
    fn coefs(&self, rate: f32) -> [f64; 5] {
        let hz = (self.hz as f64).min(0.49 * rate as f64);
        let w = std::f64::consts::TAU * hz / rate as f64;
        let (c, s) = (w.cos(), w.sin());
        let alpha = s / (2.0 * self.q as f64);
        let (b, a) = match self.shape {
            Shape::Low => (
                [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0],
                [1.0 + alpha, -2.0 * c, 1.0 - alpha],
            ),
            Shape::High => (
                [(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0],
                [1.0 + alpha, -2.0 * c, 1.0 - alpha],
            ),
            Shape::Pass => ([alpha, 0.0, -alpha], [1.0 + alpha, -2.0 * c, 1.0 - alpha]),
            Shape::Peak(db) => {
                let g = 10f64.powf(db as f64 / 40.0);
                (
                    [1.0 + alpha * g, -2.0 * c, 1.0 - alpha * g],
                    [1.0 + alpha / g, -2.0 * c, 1.0 - alpha / g],
                )
            }
        };
        [b[0] / a[0], b[1] / a[0], b[2] / a[0], a[1] / a[0], a[2] / a[0]]
    }

    /// Its gain at `hz`, dB, from its coefficients.
    pub fn db_at(&self, hz: f32, rate: f32) -> f32 {
        if !self.acts(rate) {
            return 0.0;
        }
        let [b0, b1, b2, a1, a2] = self.coefs(rate);
        let w = std::f64::consts::TAU * hz as f64 / rate as f64;
        let (c1, s1, c2, s2) = (w.cos(), -w.sin(), (2.0 * w).cos(), -(2.0 * w).sin());
        let num = (b0 + b1 * c1 + b2 * c2, b1 * s1 + b2 * s2);
        let den = (1.0 + a1 * c1 + a2 * c2, a1 * s1 + a2 * s2);
        (10.0 * ((num.0 * num.0 + num.1 * num.1) / (den.0 * den.0 + den.1 * den.1)).log10()) as f32
    }
}

/// A curve's gain at `hz` (its filters one after another), dB.
pub fn curve_db(curve: &[Filter], hz: f32, rate: f32) -> f32 {
    curve.iter().map(|f| f.db_at(hz, rate)).sum()
}

/// Run a sound through a curve.
fn shape(curve: &[Filter], rate: f32, x: &mut [f32]) {
    for f in curve.iter().filter(|f| f.acts(rate)) {
        let mut q = Biquad::of(*f, rate);
        for v in x.iter_mut() {
            *v = q.run(*v);
        }
    }
}

/// One filter, run a sample at a time.
#[derive(Clone, Copy)]
struct Biquad {
    c: [f32; 5],
    z: (f32, f32),
}

impl Biquad {
    fn of(f: Filter, rate: f32) -> Self {
        Self {
            c: f.coefs(rate).map(|c| c as f32),
            z: (0.0, 0.0),
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        let [b0, b1, b2, a1, a2] = self.c;
        let y = b0 * x + self.z.0;
        self.z = (b1 * x - a1 * y + self.z.1, b2 * x - a2 * y);
        y
    }
}

// ---- the sound's frames and channels ------------------------------------------------------------

/// Channels (one or two, planar) laid out as the device hands them over.
fn interleave(chans: &[Vec<f32>], channels: usize) -> Vec<f32> {
    let frames = chans.first().map_or(0, Vec::len);
    let mut out = Vec::with_capacity(frames * channels);
    for (i, &left) in chans.first().into_iter().flatten().enumerate() {
        let right = chans.get(1).map_or(left, |c| c[i]);
        if channels == 1 {
            out.push(if chans.len() > 1 { 0.5 * (left + right) } else { left });
        } else {
            out.extend([left, right]);
            out.extend(std::iter::repeat_n(0.0, channels - 2));
        }
    }
    out
}

/// Channels brought from one rate to another with the player's resampler
/// (which keeps time: its first frame out is its first in), as long as
/// they should be.
fn resample(chans: Vec<Vec<f32>>, from: u32, to: u32) -> Vec<Vec<f32>> {
    if from == to {
        return chans;
    }
    let frames = chans.first().map_or(0, Vec::len);
    let want = ((frames as u64 * to as u64 + from as u64 / 2) / from as u64) as usize;
    let mut out = Vec::with_capacity(chans.len());
    for pair in chans.chunks(2) {
        let mut both = Vec::with_capacity((frames + 64) * 2);
        for (i, &l) in pair[0].iter().enumerate() {
            both.extend([l, pair.get(1).map_or(0.0, |r| r[i])]);
        }
        both.resize((frames + 64) * 2, 0.0);
        let mut got = Vec::with_capacity(want * 2 + 256);
        Resampler::new(from, to).process(&both, &mut got);
        got.resize(want * 2, 0.0);
        out.push(got.iter().step_by(2).copied().collect());
        if pair.len() > 1 {
            out.push(got.iter().skip(1).step_by(2).copied().collect());
        }
    }
    out
}

// ---- the Fourier transform, and convolution ----------------------------------------------------

/// A complex FFT of one size (radix 2, in place).
struct Fourier {
    n: usize,
    rev: Vec<u32>,
    /// The twiddles of every stage: the stage of `half` butterflies has
    /// them from `half - 1`.
    twiddles: Vec<(f32, f32)>,
}

impl Fourier {
    fn new(n: usize) -> Self {
        assert!(n.is_power_of_two() && n >= 2);
        let bits = n.trailing_zeros();
        let rev = (0..n as u32).map(|i| i.reverse_bits() >> (32 - bits)).collect();
        let mut twiddles = Vec::with_capacity(n);
        let mut half = 1;
        while half < n {
            for k in 0..half {
                let w = std::f64::consts::PI * k as f64 / half as f64;
                twiddles.push((w.cos() as f32, w.sin() as f32));
            }
            half *= 2;
        }
        Self { n, rev, twiddles }
    }

    /// `X[k] = sum of x[j] e^(-2 pi i jk/n)`; or, `inverse`, the same with
    /// `+`, unscaled.
    fn run(&self, re: &mut [f32], im: &mut [f32], inverse: bool) {
        for (i, &j) in self.rev.iter().enumerate() {
            let j = j as usize;
            if j > i {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let sign = if inverse { -1.0f32 } else { 1.0 };
        let mut half = 1;
        while half < self.n {
            let len = 2 * half;
            let twiddles = &self.twiddles[half - 1..len - 1];
            for (block_re, block_im) in re.chunks_exact_mut(len).zip(im.chunks_exact_mut(len)) {
                // (Each butterfly joins `u` in the first half with `v` in the
                // second.)
                let (u_re, v_re) = block_re.split_at_mut(half);
                let (u_im, v_im) = block_im.split_at_mut(half);
                for ((((ur, vr), ui), vi), &(c, s)) in u_re
                    .iter_mut()
                    .zip(v_re.iter_mut())
                    .zip(u_im.iter_mut())
                    .zip(v_im.iter_mut())
                    .zip(twiddles)
                {
                    let s = s * sign;
                    let tr = *vr * c + *vi * s;
                    let ti = *vi * c - *vr * s;
                    (*vr, *vi) = (*ur - tr, *ui - ti);
                    (*ur, *ui) = (*ur + tr, *ui + ti);
                }
            }
            half = len;
        }
    }
}

/// The spectra at bin `k` of the two real signals packed into one
/// transform as `a + ib`.
fn part(re: &[f32], im: &[f32], k: usize) -> [(f32, f32); 2] {
    let j = (re.len() - k) % re.len();
    let (zr, zi, wr, wi) = (re[k], im[k], re[j], im[j]);
    [(0.5 * (zr + wr), 0.5 * (zi - wi)), (0.5 * (zi + wi), 0.5 * (wr - zr))]
}

/// Each source through each of its responses to each capsule, summed at
/// the capsules (`responses[source][capsule]`; one or two of each), `len`
/// long: by FFT, overlap-added, two real signals packed into each complex
/// transform.
fn convolve(sources: &[Vec<f32>], responses: &[Vec<Vec<f32>>], len: usize) -> Vec<Vec<f32>> {
    let capsules = responses.first().map_or(0, Vec::len);
    assert!(sources.len() <= 2 && capsules <= 2 && responses.len() == sources.len());
    let m = responses.iter().flatten().map(Vec::len).max().unwrap_or(1).max(1);
    let n = (2 * m).next_power_of_two().max(4096);
    let (half, block) = (n / 2, n - m + 1);
    let fourier = Fourier::new(n);
    let (mut re, mut im) = (vec![0.0f32; n], vec![0.0f32; n]);
    let mut spectra = Vec::with_capacity(responses.len());
    for paths in responses {
        re.fill(0.0);
        im.fill(0.0);
        re[..paths[0].len()].copy_from_slice(&paths[0]);
        if let Some(b) = paths.get(1) {
            im[..b.len()].copy_from_slice(b);
        }
        fourier.run(&mut re, &mut im, false);
        spectra.push((0..=half).map(|k| part(&re, &im, k)).collect::<Vec<_>>());
    }
    let mut out = vec![vec![0.0f32; len]; capsules];
    let frames = sources.first().map_or(0, Vec::len).min(len);
    let mut start = 0;
    while start < frames {
        let end = (start + block).min(frames);
        re.fill(0.0);
        im.fill(0.0);
        re[..end - start].copy_from_slice(&sources[0][start..end]);
        if let Some(b) = sources.get(1) {
            im[..end - start].copy_from_slice(&b[start..end]);
        }
        fourier.run(&mut re, &mut im, false);
        for k in 0..=half {
            let x = part(&re, &im, k);
            let mut y = [(0.0f32, 0.0f32); 2];
            for (spectrum, &(xr, xi)) in spectra.iter().zip(&x) {
                for (y, &(hr, hi)) in y.iter_mut().zip(&spectrum[k]).take(capsules) {
                    y.0 += hr * xr - hi * xi;
                    y.1 += hr * xi + hi * xr;
                }
            }
            // (Both capsules packed into one transform again.)
            let j = (n - k) % n;
            (re[k], im[k]) = (y[0].0 - y[1].1, y[0].1 + y[1].0);
            if j != k {
                (re[j], im[j]) = (y[0].0 + y[1].1, y[1].0 - y[0].1);
            }
        }
        fourier.run(&mut re, &mut im, true);
        let norm = 1.0 / n as f32;
        for (c, out) in out.iter_mut().enumerate() {
            let from = if c == 0 { &re } else { &im };
            for (o, v) in out[start..].iter_mut().zip(from) {
                *o += v * norm;
            }
        }
        start = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::audio::band::{self, RATE};
    use crate::audio::looks::{BANDS, HITS, Look};
    use crate::audio::{real, teach};

    /// The first `seconds` of a band song.
    fn excerpt(name: &str, seconds: f32) -> Vec<f32> {
        let mut audio = band::song(name).audio;
        audio.truncate(2 * (seconds * RATE as f32) as usize);
        audio
    }

    fn bits(x: &[f32]) -> Vec<u32> {
        x.iter().map(|v| v.to_bits()).collect()
    }

    /// A sine of `amplitude`.
    fn tone(hz: f32, amplitude: f32, seconds: f32, rate: u32) -> Vec<f32> {
        let step = hz as f64 / rate as f64;
        (0..(seconds * rate as f32) as usize)
            .map(|i| amplitude * (std::f64::consts::TAU * (i as f64 * step).fract()).sin() as f32)
            .collect()
    }

    /// The sound as one channel, as the analyzer's middle has it.
    fn middle(c: &Captured) -> Vec<f32> {
        c.audio
            .chunks_exact(c.channels)
            .map(|f| if c.channels == 1 { f[0] } else { 0.5 * (f[0] + f[1]) })
            .collect()
    }

    /// The share of a sound's power between two frequencies.
    fn share_between(x: &[f32], rate: f32, bands: &[(f32, f32)]) -> f32 {
        let n = x.len().next_power_of_two();
        let fourier = Fourier::new(n);
        let (mut re, mut im) = (vec![0.0f32; n], vec![0.0f32; n]);
        re[..x.len()].copy_from_slice(x);
        fourier.run(&mut re, &mut im, false);
        let (mut inside, mut all) = (0.0f64, 0.0f64);
        for k in 1..n / 2 {
            let (hz, p) = (
                k as f32 * rate / n as f32,
                (re[k] as f64).powi(2) + (im[k] as f64).powi(2),
            );
            all += p;
            if bands.iter().any(|&(lo, hi)| (lo..=hi).contains(&hz)) {
                inside += p;
            }
        }
        (inside / all.max(1e-30)) as f32
    }

    /// How `real::told` hears a song today (its loop, as it stands).
    #[test]
    fn clean_feeds_as_before() {
        let numbers = |t: &[Told]| t.iter().flat_map(|t| t.numbers().map(f32::to_bits)).collect::<Vec<_>>();
        let looks = |l: &[Look]| l.iter().flat_map(|l| l.map(f32::to_bits)).collect::<Vec<_>>();
        // (Against the measures as they hear with no condition named.)
        assert!(from_env().is_none(), "heard with BUTTERCANDY_CAPTURE unset");
        // A whole song, and part of one that ends partway through a piece.
        for (name, seconds) in [("house", 600.0), ("waltz", 20.004)] {
            let audio = excerpt(name, seconds);
            let heard = clean().apply(&audio, RATE, 0);
            assert_eq!(bits(&heard.audio), bits(&audio), "{name}");
            assert!(heard.blocks.is_empty() && heard.slow.is_empty() && heard.channels == 2 && heard.rate == RATE);
            let mut a = Analysis::new();
            (a.told, a.looks) = (Some(Vec::new()), Some(Vec::new()));
            feed(&heard, &mut a, 100.0, |_, _| {});
            let told = a.told.take().unwrap();
            assert!(!told.is_empty());
            assert_eq!(numbers(&told), numbers(&real::told(&audio)), "{name}: what is told");
            assert_eq!(
                looks(&a.looks.take().unwrap()),
                looks(&teach::looks_of(&audio, RATE)),
                "{name}: the looks"
            );
        }
    }

    /// How loud each hop and each look was that is kept of a piece.
    fn loudness(heard: &Captured) -> (Vec<f32>, Vec<f32>) {
        let mut a = Analysis::new();
        (a.told, a.looks) = (Some(Vec::new()), Some(Vec::new()));
        feed(heard, &mut a, 100.0, |_, _| {});
        let (told, looks) = (a.told.take().unwrap(), a.looks.take().unwrap());
        (
            told.iter().map(|hop| hop.level.iter().sum()).collect(),
            looks.iter().map(|look| look[..BANDS].iter().sum()).collect(),
        )
    }

    /// How unlike `a` the loudness `b` is at `at`, moved by some places.
    fn unlike(a: &[f32], b: &[f32], at: Range<usize>, by: isize) -> f32 {
        at.map(|i| (a[i] - b.get(i.wrapping_add_signed(by)).copied().unwrap_or(0.0)).abs())
            .sum()
    }

    /// How many places late `b` is against `a`.
    fn late(a: &[f32], b: &[f32], at: Range<usize>) -> isize {
        let off = |by: &isize| unlike(a, b, at.clone(), *by);
        (-40..=40).min_by(|x, y| off(x).total_cmp(&off(y))).unwrap()
    }

    /// `music` through `c`, once for each length a block can have.
    fn in_blocks(c: &Condition, music: &[f32]) -> Vec<Captured> {
        let mut each: Vec<Captured> = Vec::new();
        for piece in 0..12 {
            let heard = c.apply(music, RATE, piece);
            let size = heard.blocks[0].frames;
            if each.iter().all(|other| other.blocks[0].frames != size) {
                each.push(heard);
            }
        }
        assert_eq!(each.len(), 4);
        each
    }

    /// Music that is only cut into blocks, none of it lost, is kept as it is
    /// clean: every hop and every look in its own place, whatever a block's
    /// length and its delay.
    #[test]
    fn music_only_cut_into_blocks_is_kept_in_its_place() {
        let music = excerpt("house", 12.0);
        let (hops, looks) = loudness(&clean().apply(&music, RATE, 0));
        for heard in in_blocks(&named("blocks-smooth").unwrap(), &music) {
            let size = heard.blocks[0].frames;
            let (there, seen) = loudness(&heard);
            assert!(there.len().abs_diff(hops.len()) <= 2, "{size}: {} hops", there.len());
            assert!(seen.len().abs_diff(looks.len()) <= 1, "{size}: {} looks", seen.len());
            let moved = late(&hops, &there, 0..hops.len());
            assert!(
                moved.abs() <= 1,
                "in blocks of {size}, the hops are kept {moved} places late"
            );
            let [before, here, after] = [-1, 0, 1].map(|by| unlike(&looks, &seen, 1..looks.len() - 1, by));
            assert!(
                3.0 * here < before.min(after),
                "in blocks of {size}, the looks are off by {before}, {here}, {after}"
            );
        }
    }

    /// Where the player stops and goes on, the music after it is kept in its
    /// place as well: the stop is as long as it was, not a block longer.
    #[test]
    fn a_stop_is_kept_as_long_as_it_was() {
        let mut music = excerpt("house", 16.0);
        let frames = |s: usize| 2 * s * RATE as usize;
        music[frames(6)..frames(9)].fill(0.0);
        let (hops, looks) = loudness(&clean().apply(&music, RATE, 0));
        let mut c = named("blocks-smooth").unwrap();
        c.deliver.stall = true;
        for heard in in_blocks(&c, &music) {
            let size = heard.blocks[0].frames;
            assert!(heard.blocks.iter().any(|block| !block.sent));
            let (there, seen) = loudness(&heard);
            let moved = late(&hops, &there, 1850..3150);
            let [before, here, after] = [-1, 0, 1].map(|by| unlike(&looks, &seen, 185..315, by));
            println!("in blocks of {size}, after a stop: hops {moved} late, looks off by {before}, {here}, {after}");
            assert!(
                moved.abs() <= 2,
                "in blocks of {size}, the hops after a stop are kept {moved} places late"
            );
            assert!(
                here < before.min(after),
                "in blocks of {size}, the looks after a stop are off by {before}, {here}, {after}"
            );
        }
    }

    /// What is kept of every hop and every look stands where it sounded,
    /// whatever the rate of the device and however late a frame comes.
    #[test]
    fn hops_and_looks_keep_step_with_the_music() {
        let music = excerpt("house", 40.0);
        let kept = |heard: &Captured| {
            let mut a = Analysis::new();
            (a.told, a.looks) = (Some(Vec::new()), Some(Vec::new()));
            feed(heard, &mut a, 100.0, |_, _| {});
            (a.told.take().unwrap(), a.looks.take().unwrap())
        };
        // When a kick was told (hops), and the looks that hold one.
        let kicks = |told: &[Told]| -> Vec<usize> {
            let found = told.iter().enumerate().filter(|(_, hop)| hop.kick.is_some());
            found.map(|(i, _)| i).collect()
        };
        let struck = |looks: &[Look]| -> Vec<usize> {
            let found = looks.iter().enumerate().filter(|(_, look)| look[HITS] > 0.0);
            found.map(|(i, _)| i).collect()
        };
        let (told, looks) = kept(&clean().apply(&music, RATE, 0));
        assert!(told.iter().all(|hop| !hop.missed));
        for name in ["rate44", "blocks", "system"] {
            let mut heard = named(name).unwrap().apply(&music, RATE, 3);
            if name != "rate44" {
                heard.slow = vec![(8.0, 1.0), (15.0, 0.3)];
            }
            let (there, seen) = kept(&heard);
            assert!(there.len().abs_diff(told.len()) <= 2, "{name}: {} hops", there.len());
            assert!(seen.len().abs_diff(looks.len()) <= 1, "{name}: {} looks", seen.len());
            let missed = there.iter().filter(|hop| hop.missed).count() as f64 * PACE;
            assert!(missed <= 1.0, "{name}: {missed} s missed");
            // After the late frames, the kicks are where they were.
            let late = |all: &[usize], from: usize| all.iter().copied().filter(|&i| i >= from).collect::<Vec<_>>();
            for (a, b, from, near) in [
                (kicks(&told), kicks(&there), 4000, 3),
                (struck(&looks), struck(&seen), 400, 1),
            ] {
                let (a, b) = (late(&a, from), late(&b, from));
                let same = a.iter().filter(|&&i| b.iter().any(|&j| i.abs_diff(j) <= near)).count();
                assert!(
                    a.len() >= 30 && 10 * same >= 9 * a.len(),
                    "{name}: {same} of {} kicks",
                    a.len()
                );
                assert!(
                    b.len() <= a.len() + a.len() / 10,
                    "{name}: {} kicks, not {}",
                    b.len(),
                    a.len()
                );
            }
            // And a kept hop comes back as it was, missed or not.
            let back: Vec<Told> = there.iter().map(|hop| Told::of(&hop.numbers())).collect();
            assert!(
                there
                    .iter()
                    .zip(&back)
                    .all(|(a, b)| (a.missed, a.live, a.kick, a.level) == (b.missed, b.live, b.kick, b.level))
            );
        }
    }

    /// Between one block and the next the picture's clock runs on, and the
    /// time it is at is told by that clock: in steps of a frame, not of a
    /// block.
    #[test]
    fn the_time_runs_on_between_blocks() {
        let mut c = named("blocks-smooth").unwrap();
        (c.deliver.blocks, c.deliver.jitter) = (Blocks::Seconds(0.04), 0.0);
        let heard = c.apply(&excerpt("rock", 6.0), RATE, 1);
        let mut times = Vec::new();
        feed(&heard, &mut Analysis::new(), 240.0, |_, t| times.push(t));
        assert!(times.windows(2).all(|w| w[1] >= w[0]));
        let steps = times.windows(2).skip(240).filter(|w| w[1] - w[0] > 0.0);
        let longest = steps.map(|w| w[1] - w[0]).fold(0.0, f64::max);
        assert!(longest < 0.008, "a step of {longest:.4} s");
        // (Never past what has sounded: the block's own length and the
        // device's delay after it.)
        for (n, &t) in times.iter().enumerate() {
            let now = (n + 1) as f64 / 240.0;
            assert!(t <= now && (n < 240 || t >= now - 0.11), "{t} at {now}");
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_sound() {
        let music = excerpt("funk", 6.0);
        for c in battery().into_iter().chain(apart()).chain([Condition::draw(5)]) {
            let (a, b) = (c.apply(&music, RATE, 3), c.apply(&music, RATE, 3));
            assert!(
                bits(&a.audio) == bits(&b.audio) && a.blocks == b.blocks && a.spans == b.spans && a.slow == b.slow,
                "{}",
                c.name
            );
            // (Those whose dice choose something within six seconds.)
            let chosen = [
                "blocks",
                "system",
                "system-zeros",
                "room",
                "living",
                "suppressed",
                "laptop",
                "phone",
                "desk",
                "party",
                "headset",
            ];
            if chosen.contains(&c.name.as_str()) || c.salt == TEACH_SALT {
                let other = c.apply(&music, RATE, 4);
                assert!(
                    bits(&a.audio) != bits(&other.audio) || a.blocks != other.blocks,
                    "{}",
                    c.name
                );
            }
        }
        assert_eq!(Condition::draw(5), Condition::draw(5));
        assert_ne!(Condition::draw(5), Condition::draw(6));
    }

    #[test]
    fn speakers_and_mics_pass_their_band() {
        let at = |curve: &[Filter], hz: f32| curve_db(curve, hz, RATE as f32);
        // A quiet tone comes out of each part as its curve says.
        for name in SPEAKERS {
            let speaker = Speaker::named(name).unwrap();
            assert_eq!(speaker.name, name);
            for hz in [100.0, 1000.0, 10_000.0] {
                let mut x = vec![tone(hz, 0.01, 1.0, RATE)];
                speaker.sound(&mut x, RATE);
                let (heard, want) = (level(&x[0][RATE as usize / 2..]) + 40.0, at(&speaker.curve, hz));
                assert!(
                    (heard - want).abs() < 0.5,
                    "{name} at {hz} Hz: {heard:.2} dB, its curve {want:.2}"
                );
            }
        }
        for name in MICS {
            let mic = Mic::named(name).unwrap();
            assert_eq!(mic.name, name);
            for hz in [100.0, 1000.0, 3000.0, 10_000.0] {
                let mut x = tone(hz, 0.01, 1.0, RATE);
                shape(&mic.curve, RATE as f32, &mut x);
                let (heard, want) = (level(&x[RATE as usize / 2..]) + 40.0, at(&mic.curve, hz));
                assert!(
                    (heard - want).abs() < 0.5,
                    "{name} at {hz} Hz: {heard:.2} dB, its curve {want:.2}"
                );
            }
        }
        // And the curves are as defined (part, Hz, dB, give or take).
        let speaker = |name: &str| Speaker::named(name).unwrap().curve;
        let mic = |name: &str| Mic::named(name).unwrap().curve;
        let defined = [
            (speaker("full"), 40.0, -3.0, 0.5),
            (speaker("full"), 100.0, 0.0, 1.0),
            (speaker("full"), 1000.0, 0.0, 1.0),
            (speaker("full"), 10_000.0, 0.0, 1.0),
            (speaker("full"), 18_000.0, -3.0, 0.5),
            (speaker("bluetooth"), 70.0, -3.0, 1.0),
            (speaker("bluetooth"), 100.0, 4.0, 1.0),
            (speaker("bluetooth"), 1000.0, 0.0, 1.0),
            (speaker("bluetooth"), 10_000.0, 0.0, 1.0),
            (speaker("bluetooth"), 16_000.0, -3.0, 0.5),
            (speaker("laptop"), 100.0, -24.0, 1.0),
            (speaker("laptop"), 200.0, -3.0, 0.5),
            (speaker("laptop"), 1000.0, 0.0, 1.0),
            (speaker("laptop"), 10_000.0, 0.0, 1.0),
            (speaker("phone"), 100.0, -48.0, 2.0),
            (speaker("phone"), 400.0, -3.0, 0.5),
            (speaker("phone"), 1000.0, 0.0, 1.0),
            (speaker("phone"), 10_000.0, -1.3, 1.0),
            (speaker("phone"), 12_000.0, -3.0, 0.5),
            (speaker("pa"), 35.0, -3.0, 0.5),
            (speaker("pa"), 100.0, 0.0, 1.0),
            (speaker("pa"), 1000.0, 0.0, 1.0),
            (speaker("pa"), 10_000.0, 0.0, 1.0),
            (speaker("pa"), 16_000.0, -3.0, 0.5),
            (mic("laptop"), 150.0, -3.0, 0.5),
            (mic("laptop"), 3000.0, 3.0, 0.5),
            (mic("laptop"), 8000.0, -3.0, 1.0),
            (mic("usb"), 80.0, -3.0, 0.5),
            (mic("usb"), 15_000.0, -3.0, 0.5),
            (mic("headset"), 100.0, -3.0, 0.5),
            (mic("headset"), 7500.0, -3.0, 0.5),
        ];
        for (curve, hz, want, within) in defined {
            let got = at(&curve, hz);
            assert!((got - want).abs() <= within, "{hz} Hz: {got:.2} dB, defined as {want}");
        }
    }

    /// A room's ringing time in one octave, from impulses of it (one, or
    /// several as a room is measured from several places): each kept to the
    /// octave
    /// (its edges eased over a sixth of an octave), their energies summed
    /// back from the end (Schroeder's), and the fall from -5 to -25 dB
    /// fitted, three times over (T20).
    fn ring_time(hs: &[Vec<f32>], hz: f32, rate: u32) -> f32 {
        let len = hs[0].len();
        let n = (2 * len).next_power_of_two();
        let fourier = Fourier::new(n);
        let (inner, outer) = (0.5 - 1.0 / 12.0, 0.5 + 1.0 / 12.0);
        let mut energy = vec![0.0f64; len];
        for h in hs {
            let (mut re, mut im) = (vec![0.0f32; n], vec![0.0f32; n]);
            re[..len].copy_from_slice(h);
            fourier.run(&mut re, &mut im, false);
            for (k, (r, i)) in re.iter_mut().zip(im.iter_mut()).enumerate() {
                let f = k.min(n - k) as f32 * rate as f32 / n as f32;
                let off = (f.max(1.0) / hz).log2().abs();
                let w = if off < inner {
                    1.0
                } else if off < outer {
                    0.5 + 0.5 * (PI * (off - inner) / (outer - inner)).cos()
                } else {
                    0.0
                };
                (*r, *i) = (*r * w, *i * w);
            }
            fourier.run(&mut re, &mut im, true);
            for (e, v) in energy.iter_mut().zip(&re) {
                *e += (*v as f64).powi(2);
            }
        }
        let total: f64 = energy.iter().sum();
        let mut left = total;
        let mut points = Vec::new();
        for (i, e) in energy.iter().enumerate() {
            let d = 10.0 * (left / total).log10();
            if (-25.0..=-5.0).contains(&d) {
                points.push((i as f64 / rate as f64, d));
            }
            left -= e;
        }
        let n = points.len() as f64;
        let (sx, sy) = (
            points.iter().map(|p| p.0).sum::<f64>(),
            points.iter().map(|p| p.1).sum::<f64>(),
        );
        let sxx = points.iter().map(|p| p.0 * p.0).sum::<f64>();
        let sxy = points.iter().map(|p| p.0 * p.1).sum::<f64>();
        let slope = (n * sxy - sx * sy) / (n * sxx - sx * sx);
        (-60.0 / slope) as f32
    }

    #[test]
    fn rooms_ring_as_built() {
        // Each named condition's own paths through its room, as it hears
        // the music through them.
        let mut worst = (0.0f32, String::new());
        let mut rooms = Vec::new();
        for c in battery() {
            let (Some(room), Some(mic)) = (&c.room, &c.mic) else {
                continue;
            };
            rooms.push(room.name.clone());
            let (sources, spread, q) = match &c.speaker {
                Some(s) => (if s.mono { 1 } else { 2 }, s.spread, s.q),
                None => (2, 0.3, 2.0),
            };
            let (from, to) = room.places(c.distance, sources, spread, mic.capsules);
            assert!(from.iter().chain(&to).all(|&p| room.inside(p, 0.2)), "{}", c.name);
            let paths: Vec<Vec<f32>> = room
                .impulses(&from, &to, q, RATE, &mut c.dice("room", 0))
                .into_iter()
                .flatten()
                .collect();
            // The direct sound of the nearest pair comes first, at once, and
            // whole.
            let nearest = paths.iter().max_by(|a, b| a[0].total_cmp(&b[0])).unwrap();
            let loudest = (0..nearest.len())
                .max_by(|&a, &b| nearest[a].abs().total_cmp(&nearest[b].abs()))
                .unwrap();
            assert_eq!(loudest, 0, "{}", c.name);
            assert!((nearest[0] - 1.0).abs() < 0.1, "{}: {}", c.name, nearest[0]);
            for h in &paths {
                // The room has gone quiet by the end.
                let total: f32 = h.iter().map(|v| v * v).sum();
                let end: f32 = h[h.len() * 19 / 20..].iter().map(|v| v * v).sum();
                assert!(
                    end < 1e-5 * total,
                    "{}: {:.1} dB at the end",
                    c.name,
                    10.0 * (end / total).log10()
                );
            }
            // And it rings as built in every octave, measured from the
            // condition's own paths together (each alone printed too: in a
            // low octave of a small room, one path's ringing is only a few
            // dozen cycles long and reads up to a fifth off by chance).
            for (band, &hz) in OCTAVES.iter().enumerate() {
                let (rings, built) = (ring_time(&paths, hz, RATE), room.rt60[band]);
                let each: Vec<String> = paths
                    .iter()
                    .map(|h| format!("{:.3}", ring_time(std::slice::from_ref(h), hz, RATE)))
                    .collect();
                let said = format!(
                    "{} ({}) at {hz} Hz rings {rings:.3} s (each path {}), built for {built}",
                    c.name,
                    room.name,
                    each.join(", ")
                );
                println!("{said}");
                let off = (rings / built - 1.0).abs();
                if off > worst.0 {
                    worst = (off, said);
                }
            }
        }
        rooms.sort();
        rooms.dedup();
        assert_eq!(rooms, ["bedroom", "hall", "living", "office"]);
        println!("worst: {}", worst.1);
        assert!(worst.0 < 0.15, "{}", worst.1);
    }

    #[test]
    fn agc_follows_as_built() {
        let sr = RATE as f32;
        let at = |x: &[f32], from: f32, to: f32| level(&x[(from * sr) as usize..(to * sr) as usize]);
        // A tone at -40 dB comes to -20 dB, give or take 2, within 3 s.
        let mut x = vec![tone(1000.0, 0.01, 3.2, RATE)];
        agc(&mut x, RATE, Agc::NAMED);
        let reached = at(&x[0], 2.9, 3.0);
        assert!((reached + 20.0).abs() <= 2.0, "{reached:.2}");
        // After a fall of 20 dB, its gain comes 90% of the way back up in its
        // release (2 s, give or take 20%).
        let mut fall = vec![[tone(1000.0, 0.1, 3.0, RATE), tone(1000.0, 0.01, 3.0, RATE)].concat()];
        agc(&mut fall, RATE, Agc::NAMED);
        assert!((at(&fall[0], 2.9, 3.0) + 20.0).abs() < 0.5);
        let back = (0..3000)
            .map(|i| i as f32 * 0.001)
            .find(|&t| at(&fall[0], 3.0 + t, 3.001 + t) + 40.0 >= 18.0);
        assert!(back.is_some_and(|t| (1.6..=2.4).contains(&t)), "{back:?}");
        // After a rise of 20 dB, 90% of the way down in its attack (20 ms,
        // give or take 20%).
        let mut rise = vec![[tone(1000.0, 0.01, 5.0, RATE), tone(1000.0, 0.1, 1.0, RATE)].concat()];
        agc(&mut rise, RATE, Agc::NAMED);
        assert!((at(&rise[0], 4.99, 5.0) + 20.0).abs() < 0.5);
        let down = (0..100)
            .map(|i| i as f32 * 0.001)
            .find(|&t| at(&rise[0], 5.0 + t, 5.001 + t) + 20.0 <= 2.0);
        assert!(down.is_some_and(|t| (0.016..=0.024).contains(&t)), "{down:?}");
        // It raises by 24 dB at most, and lowers by 12 at most.
        let mut quiet = vec![tone(1000.0, 0.001, 20.0, RATE)];
        agc(&mut quiet, RATE, Agc::NAMED);
        assert!((at(&quiet[0], 19.0, 20.0) + 36.0).abs() < 0.3);
        assert!((0..200).all(|i| at(&quiet[0], i as f32 * 0.1, (i + 1) as f32 * 0.1) <= -36.0 + 0.01));
        let mut loud = vec![tone(1000.0, 0.8, 2.0, RATE)];
        agc(&mut loud, RATE, Agc::NAMED);
        assert!((at(&loud[0], 1.5, 2.0) - (20.0 * 0.8f32.log10() - 12.0)).abs() < 0.3);
    }

    #[test]
    fn party_clips_its_share() {
        let music = excerpt("rock", 8.0);
        let party = named("party").unwrap();
        let heard = party.apply(&music, RATE, 1);
        assert!((0.02..=0.05).contains(&heard.clipped), "{}", heard.clipped);
        // As what comes out shows, with the gain control off.
        let mut plain = party.clone();
        plain.mic.as_mut().unwrap().agc = None;
        let heard = plain.apply(&music, RATE, 1);
        let rail =
            heard.audio.iter().filter(|v| v.abs() >= 32767.0 / 32768.0).count() as f32 / heard.audio.len() as f32;
        assert!((0.02..=0.05).contains(&rail), "{rail}");
    }

    /// A short stretch's pitch by autocorrelation: the first peak nearly as
    /// good as the best, between 70 and 300 Hz.
    fn pitch_of(x: &[f32], rate: f32) -> f32 {
        let shortest = (rate / 300.0) as usize;
        let score = |lag: usize| {
            let (a, b) = (&x[..x.len() - lag], &x[lag..]);
            let xy: f32 = a.iter().zip(b).map(|(p, q)| p * q).sum();
            let (xx, yy): (f32, f32) = (a.iter().map(|p| p * p).sum(), b.iter().map(|q| q * q).sum());
            xy / (xx * yy).sqrt().max(1e-12)
        };
        let scores: Vec<f32> = (shortest..=(rate / 70.0) as usize).map(score).collect();
        let best = scores.iter().copied().fold(f32::MIN, f32::max);
        let i = (1..scores.len() - 1)
            .find(|&i| scores[i] >= scores[i - 1] && scores[i] >= scores[i + 1] && scores[i] >= 0.85 * best)
            .unwrap();
        let (a, b, c) = (scores[i - 1], scores[i], scores[i + 1]);
        let shift = 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-9);
        rate / ((shortest + i) as f32 + shift)
    }

    /// An envelope's modulation (sampled at `rate`) as power in each octave
    /// around a frequency, as speech's and music's are compared: Welch's
    /// average of its spectra over 5 s stretches, half overlapped, averaged
    /// over a sixth of an octave and weighed by the frequency.
    fn modulation(envelope: &[f32], rate: f32) -> impl Fn(f32) -> f32 {
        const N: usize = 512;
        let fourier = Fourier::new(N);
        let window: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (TAU * i as f32 / N as f32).cos()).collect();
        let mut spectrum = vec![0.0f32; N / 2];
        for piece in envelope.windows(N).step_by(N / 2) {
            let mean = piece.iter().sum::<f32>() / N as f32;
            let (mut re, mut im) = (vec![0.0f32; N], vec![0.0f32; N]);
            for ((r, v), w) in re.iter_mut().zip(piece).zip(&window) {
                *r = (v - mean) * w;
            }
            fourier.run(&mut re, &mut im, false);
            for (k, s) in spectrum.iter_mut().enumerate() {
                *s += re[k] * re[k] + im[k] * im[k];
            }
        }
        let bin = rate / N as f32;
        move |hz: f32| {
            let lo = (hz * 2f32.powf(-1.0 / 12.0) / bin).round() as usize;
            let hi = ((hz * 2f32.powf(1.0 / 12.0) / bin).round() as usize).max(lo);
            hz * spectrum[lo..=hi].iter().sum::<f32>() / (hi - lo + 1) as f32
        }
    }

    #[test]
    fn talk_sounds_like_talk() {
        let rate = 24_000.0;
        for seed in 0..4u64 {
            let voice = Voice::of(seed);
            // Chosen voices' formants are in the chosen range, held ones' outside it.
            assert_eq!((0.92..=1.08).contains(&voice.tract), seed % 2 == 0);
            let said = talk(24.0, &voice, rate as u32, seed);
            assert_eq!(said.audio.len(), 24 * rate as usize);
            // 3-6 syllables a second while it talks, in phrases of 1.5-4 s
            // (and the syllable that runs over) with 0.15-0.8 s between them.
            let talking: f32 = said.phrases.iter().map(|(a, b)| b - a).sum();
            let pace = said.syllables.len() as f32 / talking;
            assert!((3.0..=6.0).contains(&pace), "{seed}: {pace:.2} a second");
            for (i, w) in said.phrases.windows(2).enumerate() {
                assert!((1.5..=4.5).contains(&(w[0].1 - w[0].0)), "{seed}: phrase {i}");
                assert!(
                    (0.1499..=0.8001).contains(&(w[1].0 - w[0].1)),
                    "{seed}: after phrase {i}"
                );
            }
            // 40-70% of it is voiced, at 85-255 Hz, and what is heard in the
            // middle of a vowel is what was made.
            let voiced: Vec<f32> = said.pitch.iter().copied().filter(|&f| f > 0.0).collect();
            assert!(voiced.iter().all(|f| (85.0..=255.0).contains(f)));
            let share = voiced.len() as f32 / said.pitch.len() as f32;
            assert!((0.4..=0.7).contains(&share), "{seed}: voiced {share:.2} of the time");
            for &(a, b) in said.vowels.iter().filter(|(a, b)| b - a > 0.1).take(25) {
                let mid = 0.5 * (a + b);
                let heard = pitch_of(
                    &said.audio[((mid - 0.02) * rate) as usize..((mid + 0.02) * rate) as usize],
                    rate,
                );
                let made = said.pitch[(mid * 100.0) as usize];
                assert!(
                    (heard / made - 1.0).abs() < 0.06,
                    "{seed}: {heard:.1} Hz heard at {mid:.2} s, {made:.1} made"
                );
            }
            // Its loudness comes and goes at the pace of syllables: the
            // modulation of its envelope (every 10 ms), as power in each
            // octave (as speech's and music's are compared), is strongest
            // between 3 and 7 Hz.
            let envelope: Vec<f32> = said.audio.chunks(240).map(|c| power(c).sqrt() as f32).collect();
            let modulation = modulation(&envelope, 100.0);
            let strongest = (0..=21)
                .map(|c| 2f32.powf(c as f32 / 6.0))
                .max_by(|&a, &b| modulation(a).total_cmp(&modulation(b)))
                .unwrap();
            println!("talk {seed}: {pace:.2} a second, voiced {share:.2}, moves most at {strongest:.2} Hz");
            assert!(
                (3.0..=7.0).contains(&strongest),
                "{seed}: its loudness moves most at {strongest:.2} Hz"
            );
            // It has gaps: 15-35% of 50 ms frames lie 20 dB or more under
            // their phrase's level (or, between phrases, the last one's).
            let frames: Vec<f32> = said.audio.chunks(1200).map(level).collect();
            let phrase: Vec<f32> = said
                .phrases
                .iter()
                .map(|&(a, b)| level(&said.audio[(a * rate) as usize..((b * rate) as usize).min(said.audio.len())]))
                .collect();
            let under = frames
                .iter()
                .enumerate()
                .filter(|&(i, &l)| {
                    let t = (i as f32 + 0.5) * 0.05;
                    l <= phrase[said.phrases.iter().rposition(|&(a, _)| a <= t).unwrap_or(0)] - 20.0
                })
                .count() as f32
                / frames.len() as f32;
            println!("talk {seed}: {under:.2} of it 20 dB under");
            assert!((0.15..=0.35).contains(&under), "{seed}: {under:.2} of it under");
            // And its fricatives hiss at 2.5-8 kHz.
            let hisses: Vec<&(f32, f32)> = said.hisses.iter().filter(|(a, b)| b - a >= 0.08 && *b < 23.9).collect();
            assert!(!hisses.is_empty());
            for &&(a, b) in &hisses {
                let mid = 0.5 * (a + b);
                let x = &said.audio[((mid - 0.02) * rate) as usize..((mid + 0.02) * rate) as usize];
                let share = share_between(x, rate, &[(2500.0, 8000.0)]);
                assert!(share > 0.6, "{seed}: the hiss at {mid:.2} s is {share:.2} at 2.5-8 kHz");
            }
        }
    }

    #[test]
    fn deliver_hands_over_as_defined() {
        fn check(heard: &Captured, size: usize, delay: (f64, f64)) {
            let period = size as f64 / heard.rate as f64;
            let blocks = &heard.blocks;
            // Every frame once, in blocks of the size (the last may be short).
            let mut next = 0;
            for (i, b) in blocks.iter().enumerate() {
                assert_eq!(b.start, next);
                assert!(b.frames == size || i + 1 == blocks.len());
                next += b.frames;
            }
            assert_eq!(next, heard.audio.len() / heard.channels);
            assert!(blocks.windows(2).all(|w| w[1].arrives >= w[0].arrives));
            // The delays reported: a block's own length, the device's delay,
            // and a wander of up to 30% of a block either way (never before
            // the block is whole).
            let late: Vec<f64> = blocks[..blocks.len() - 1]
                .iter()
                .map(|b| b.reported(heard.rate) - period)
                .collect();
            let mean = late.iter().sum::<f64>() / late.len() as f64;
            assert!(mean > delay.0 - 0.002 && mean < delay.1 + 0.002, "{mean}");
            let (lo, hi) = late
                .iter()
                .fold((f64::MAX, f64::MIN), |(lo, hi), &l| (lo.min(l), hi.max(l)));
            assert!(lo >= (delay.0 - 0.3 * period).max(0.0005) - 1e-9 && hi <= delay.1 + 0.3 * period + 1e-9);
            assert!(
                hi - lo > 0.3 * period && hi - lo <= 0.6 * period + 1e-9,
                "wander {:.4} in {period:.4}",
                hi - lo
            );
        }
        let music = excerpt("house", 30.0);
        let mut sizes = HashSet::new();
        for seed in 0..8 {
            let heard = named("blocks").unwrap().apply(&music, RATE, seed);
            let size = heard.blocks[0].frames;
            assert!([480, 512, 1024, 1920].contains(&size), "{size}");
            sizes.insert(size);
            check(&heard, size, (0.01, 0.06));
            // Frames of the picture come late, 0.3 s about every 20 s.
            assert!(heard.slow.iter().all(|&(_, length)| length == 0.3 || length == 1.0));
            assert!(
                heard
                    .slow
                    .windows(2)
                    .all(|w| w[1].0 - w[0].0 >= 15.0 || w[0].1 != w[1].1)
            );
        }
        assert!(sizes.len() >= 2, "the sizes are drawn: {sizes:?}");
        let headset = named("headset").unwrap().apply(&music, RATE, 1);
        assert_eq!((headset.rate, headset.channels), (16_000, 1));
        check(&headset, 320, (0.03, 0.06));
    }

    #[test]
    fn feed_delivers_every_sample_once() {
        let music = excerpt("pop", 20.0);
        for name in ["clean", "rate44", "blocks", "headset", "system-zeros"] {
            let heard = named(name).unwrap().apply(&music, RATE, 2);
            let total = heard.audio.len() / heard.channels;
            for fps in [60.0, 144.0, 240.0] {
                let (mut next, mut clock, mut was) = (0usize, 0.0f64, 0.0f64);
                for turn in turns(&heard, fps) {
                    clock += turn.dt as f64;
                    for r in &turn.push {
                        assert_eq!(r.start, next, "{name} at {fps}");
                        next = r.end;
                        // (Nothing is handed over before it has come.)
                        if let Ok(i) = heard.blocks.binary_search_by_key(&r.start, |b| b.start) {
                            assert!(heard.blocks[i].arrives <= clock + 1e-4, "{name} at {fps}");
                        }
                    }
                    assert!(turn.heard >= was && turn.heard * heard.rate as f64 >= next as f64 - 0.5);
                    was = turn.heard;
                }
                assert_eq!(next, total, "{name} at {fps}");
                assert!((was - total as f64 / heard.rate as f64).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn loopback_stalls_where_the_player_has_stopped() {
        // (Stopped for two seconds; and silent for one, which is music.)
        let mut music = excerpt("house", 12.0);
        music[2 * 4 * RATE as usize..2 * 6 * RATE as usize].fill(0.0);
        music[2 * 8 * RATE as usize..2 * 9 * RATE as usize].fill(0.0);
        let quiet = |name: &str| Condition {
            events: Events {
                volume: false,
                dings: false,
            },
            ..named(name).unwrap()
        };
        let heard = quiet("system").apply(&music, RATE, 1);
        let (rate, channels) = (heard.rate as f64, heard.channels);
        let total = heard.audio.len() / channels;
        // The blocks that are not sent are the two seconds, from the first
        // that is all silence to the last (the codec spreads the music a
        // little into them).
        let unsent: Vec<&Block> = heard.blocks.iter().filter(|b| !b.sent).collect();
        let (first, last) = (unsent[0], unsent[unsent.len() - 1]);
        assert!(unsent.windows(2).all(|w| w[0].start + w[0].frames == w[1].start));
        let (from, to) = (first.start as f64 / rate, (last.start + last.frames) as f64 / rate);
        assert!(
            (4.0..4.1).contains(&from) && (5.9..=6.0).contains(&to),
            "{from} to {to}"
        );
        let silent = |b: &Block| {
            heard.audio[b.start * channels..(b.start + b.frames) * channels]
                .iter()
                .all(|&v| v == 0.0)
        };
        assert!(unsent.iter().all(|b| silent(b)));
        for b in heard
            .blocks
            .iter()
            .filter(|b| b.start + b.frames == first.start || b.start == last.start + last.frames)
        {
            assert!(!silent(b), "all of the silence, and at once");
        }
        // The second of silence in the music is handed over as it is.
        let passed = heard.blocks.iter().filter(|b| silent(b) && b.sent);
        let passed: usize = passed.filter(|b| b.start as f64 >= 8.0 * rate).map(|b| b.frames).sum();
        assert!(passed as f64 > 0.8 * rate, "{} s of silence sent", passed as f64 / rate);
        // What is not sent is not handed over, though the music comes past it.
        let silent: usize = unsent.iter().map(|b| b.frames).sum();
        let (mut pushed, mut was) = (0, 0.0);
        for turn in turns(&heard, 60.0) {
            pushed += turn.push.iter().map(|r| r.len()).sum::<usize>();
            assert!(turn.heard >= was);
            was = turn.heard;
        }
        assert_eq!(pushed + silent, total);
        assert!((was * rate - total as f64).abs() < 0.5);
        // With the stall off, every block is sent.
        assert!(
            quiet("system-zeros")
                .apply(&music, RATE, 1)
                .blocks
                .iter()
                .all(|b| b.sent)
        );
    }

    /// How late `b` is against `a`, seconds, by the phase of their cross
    /// spectrum alone (GCC-PHAT), within 50 ms either way.
    fn lag_of(a: &[f32], b: &[f32], rate: u32) -> f64 {
        let n = (2 * a.len().max(b.len())).next_power_of_two();
        let fourier = Fourier::new(n);
        let (mut both_re, mut both_im) = (vec![0.0f32; n], vec![0.0f32; n]);
        both_re[..a.len()].copy_from_slice(a);
        both_im[..b.len()].copy_from_slice(b);
        fourier.run(&mut both_re, &mut both_im, false);
        let (mut re, mut im) = (vec![0.0f32; n], vec![0.0f32; n]);
        for (k, (r, i)) in re.iter_mut().zip(im.iter_mut()).enumerate() {
            let [(xr, xi), (yr, yi)] = part(&both_re, &both_im, k);
            let (cr, ci) = (xr * yr + xi * yi, xr * yi - xi * yr);
            let size = cr.hypot(ci).max(1e-20);
            (*r, *i) = (cr / size, ci / size);
        }
        fourier.run(&mut re, &mut im, true);
        let reach = (0.05 * rate as f64) as usize;
        let best = (0..=reach)
            .chain(n - reach..n)
            .max_by(|&i, &j| re[i].total_cmp(&re[j]))
            .unwrap();
        let lag = if best > n / 2 {
            best as i64 - n as i64
        } else {
            best as i64
        };
        lag as f64 / rate as f64
    }

    #[test]
    fn conditions_keep_time() {
        // (Only the named ones: a drawn microphone may stand by a corner,
        // where two walls' reflections together come in stronger than the
        // direct sound, a few ms after it. Such a condition still keeps
        // time, the direct sound coming at once, but a correlation cannot
        // tell.)
        let music = excerpt("funk", 4.0);
        let (left, right): (Vec<f32>, Vec<f32>) = music.as_chunks::<2>().0.iter().map(|&[l, r]| (l, r)).unzip();
        for c in battery().into_iter().chain(apart()).filter(|c| c.name != "clean") {
            let heard = c.apply(&music, RATE, 1);
            let both = resample(vec![left.clone(), right.clone()], RATE, heard.rate);
            let reference: Vec<f32> = both[0].iter().zip(&both[1]).map(|(l, r)| 0.5 * (l + r)).collect();
            let lag = lag_of(&reference, &middle(&heard), heard.rate);
            assert!(lag.abs() <= 0.001, "{} is {:.2} ms late", c.name, 1000.0 * lag);
        }
    }

    #[test]
    fn noise_is_as_loud_as_asked() {
        let frames = 4 * RATE as usize;
        let mut rng = Rng(7);
        let mut music = pink(frames, &mut rng);
        to_unit(&mut music);
        scale(&mut music, gain(-26.0));
        let reference = weighted(&music, RATE);
        let room = Room::named("living").unwrap();
        let (_, mics) = room.places(3.0, 1, 0.0, 2);
        for noise in [
            Noise::Fan(Level::Snr(20.0)),
            Noise::Typing(Level::Snr(40.0)),
            Noise::Babble {
                talkers: (6, 10),
                level: Level::Snr(10.0),
            },
            Noise::Hum {
                hz: 60.0,
                harmonics: HUM,
                level: Level::Dbfs(-62.0),
            },
            Noise::Hiss(Level::Dbfs(-70.0)),
        ] {
            let made = noise.make(frames, RATE, 2, Some((&room, &mics)), &mut rng);
            let mut capsules = vec![vec![0.0f32; frames]; 2];
            add(&mut capsules, made, noise.level(), reference, RATE);
            let got = match noise.level() {
                Level::Snr(_) => reference - weighted(&capsules[0], RATE),
                Level::Dbfs(_) => mean_level(&capsules),
            };
            let (Level::Snr(want) | Level::Dbfs(want)) = noise.level();
            assert!((got - want).abs() < 0.1, "{noise:?}: {got:.2}");
        }
        // Each sounds where it should.
        let sr = RATE as f32;
        let share = share_between(&fan(frames, RATE, &mut rng), sr, &[(0.0, 2500.0)]);
        assert!(share > 0.9, "the fan: {share:.2} under 2.5 kHz");
        let share = share_between(&typing(frames, RATE, &mut rng), sr, &[(1500.0, 6000.0)]);
        assert!(share > 0.6, "typing: {share:.2} at 1.5-6 kHz");
        let hum = hum(frames, RATE, 60.0, &HUM, &mut rng);
        let share = share_between(
            &hum,
            sr,
            &[(58.0, 62.0), (118.0, 122.0), (178.0, 182.0), (298.0, 302.0)],
        );
        assert!(share > 0.95, "hum: {share:.2} at its harmonics");
        // Its harmonics as strong against the first as asked.
        let amplitude = |hz: f64| {
            let (mut c, mut s) = (0.0f64, 0.0f64);
            for (i, &v) in hum.iter().enumerate() {
                let (sin, cos) = (std::f64::consts::TAU * hz * i as f64 / RATE as f64).sin_cos();
                (c, s) = (c + v as f64 * cos, s + v as f64 * sin);
            }
            c.hypot(s)
        };
        let first = amplitude(60.0);
        for (k, want) in [2.0, 3.0, 5.0].iter().zip(&HUM[1..]) {
            let got = 20.0 * (amplitude(60.0 * k) / first).log10();
            let want = 20.0 * (*want as f64).log10();
            assert!(
                (got - want).abs() < 0.5,
                "hum's harmonic {k}: {got:.2} dB, asked {want:.2}"
            );
        }
    }

    #[test]
    fn the_codec_cuts_and_smears() {
        let codec = Codec::STREAMED;
        for (hz, kept) in [(1000.0, true), (10_000.0, true), (17_000.0, false), (18_000.0, false)] {
            let mut x = tone(hz, 0.1, 2.0, RATE);
            code(&mut x, RATE, &codec);
            let change = level(&x[RATE as usize / 2..3 * RATE as usize / 2]) + 20.0;
            println!("the codec: a tone at {hz} Hz comes out {change:.2} dB");
            assert!(
                if kept { change.abs() < 1.0 } else { change < -40.0 },
                "{hz} Hz: {change:.1} dB"
            );
        }
        // Without its rounding it gives back what it was given: the lapped
        // transform loses nothing.
        let mut rng = Rng(3);
        let original = white(20_000, &mut rng);
        let mut x = original.clone();
        let exact = Codec {
            cutoff: 48_000.0,
            snr: 300.0,
            floor: 300.0,
        };
        code(&mut x, RATE, &exact);
        let worst = x.iter().zip(&original).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        println!("the codec without rounding: off by {worst:.1e} at most");
        assert!(worst < 1e-3, "{worst}");
        // A click is smeared ahead of itself.
        let mut click = vec![0.0f32; RATE as usize];
        let at = RATE as usize / 2;
        for v in &mut click[at..at + 48] {
            *v = 0.5 * rng.noise();
        }
        code(&mut click, RATE, &codec);
        let energy = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
        let ahead = 10.0 * (energy(&click[at - 960..at - 48]) / energy(&click[at..at + 48])).log10();
        println!("the codec: {ahead:.1} dB in the 19 ms ahead of a click, against the click");
        assert!((-40.0..=-10.0).contains(&ahead), "{ahead:.1} dB ahead of the click");
        // On music, its noise is well under the music.
        let music: Vec<f32> = excerpt("pop", 10.0).as_chunks::<2>().0.iter().map(|f| f[0]).collect();
        let mut coded = music.clone();
        code(&mut coded, RATE, &codec);
        let noise: Vec<f32> = coded.iter().zip(&music).map(|(a, b)| a - b).collect();
        let snr = level(&music) - level(&noise);
        println!("the codec: its noise {snr:.1} dB under the music");
        assert!((12.0..=30.0).contains(&snr), "{snr:.1} dB");
    }

    #[test]
    fn suppression_takes_off_steady_noise() {
        let mut rng = Rng(11);
        let frames = 6 * RATE as usize;
        let mut noise = white(frames, &mut rng);
        scale(&mut noise, gain(-50.0));
        let note = tone(1000.0, 0.1, 6.0, RATE);
        // A tone over the noise every other half second.
        let half = RATE as usize / 2;
        let x: Vec<f32> = noise
            .iter()
            .zip(&note)
            .enumerate()
            .map(|(i, (n, t))| if (i / half) % 2 == 1 { n + t } else { *n })
            .collect();
        let pick = |z: &[f32], odd: usize| -> Vec<f32> {
            (6..12)
                .filter(|k| k % 2 == odd)
                .flat_map(|k| z[k * half + half / 5..k * half + 9 * half / 10].to_vec())
                .collect()
        };
        for (how, least, most) in [(Suppress::Mild, 10.0, 15.5), (Suppress::Strong, 20.0, 31.0)] {
            let mut y = x.clone();
            suppress(&mut y, RATE, how);
            let taken = level(&pick(&x, 0)) - level(&pick(&y, 0));
            assert!(
                (least..=most).contains(&taken),
                "{how:?} takes {taken:.1} dB off steady noise"
            );
            let moved = level(&pick(&y, 1)) - level(&pick(&x, 1));
            println!("{how:?} suppression takes {taken:.1} dB off steady noise and moves a tone {moved:.2} dB");
            assert!(moved.abs() < 1.0, "{how:?} moves the tone {moved:.2} dB");
        }
    }

    #[test]
    fn draws_keep_the_measuring_parts_out() {
        let named_rooms: Vec<Room> = ROOMS.iter().copied().filter_map(Room::named).collect();
        for seed in 0..400 {
            let c = Condition::draw(seed);
            assert_eq!((c.salt, c.name.clone()), (TEACH_SALT, format!("draw-{seed}")));
            assert!(!c.near_named(), "{seed}");
            let (speaker, room, mic) = (
                c.speaker.as_ref().unwrap(),
                c.room.as_ref().unwrap(),
                c.mic.as_ref().unwrap(),
            );
            assert!(named_rooms.iter().all(|n| n != room));
            // No hall: at most 200 m3, ringing at most 0.8 s in the middle.
            assert!(room.volume() <= 200.0 && room.mid() <= 0.8 + 1e-3, "{seed}");
            // No phone's speaker: nothing cut above 250 Hz.
            assert!(
                speaker
                    .curve
                    .iter()
                    .filter(|f| f.shape == Shape::High)
                    .all(|f| f.hz <= 250.0)
            );
            // No headset's microphone: nothing cut under 8.5 kHz, and a
            // device at 44.1 or 48 kHz.
            assert!(
                mic.curve
                    .iter()
                    .filter(|f| f.shape == Shape::Low)
                    .all(|f| f.hz >= 8500.0)
            );
            assert!([44_100, 48_000].contains(&c.deliver.rate));
            // No babble, no typing, no strong suppression.
            assert!(
                c.noise
                    .iter()
                    .all(|n| !matches!(n, Noise::Babble { .. } | Noise::Typing(_)))
            );
            // A gain control and a suppression of its own, if any.
            assert_ne!(mic.agc, Some(Agc::NAMED));
            match mic.suppress {
                Suppress::Off => {}
                Suppress::By { over, most } => assert!(over <= 2.2 && most <= 20.0, "{seed}"),
                named => panic!("{seed}: {named:?}"),
            }
            for n in &c.noise {
                if let Level::Snr(snr) = n.level() {
                    assert!((10.0..=40.0).contains(&snr));
                }
            }
            // Nothing that moves the music in time, and all of it in the room.
            assert!(c.deliver.blocks == Blocks::Ideal && !c.deliver.slow && !c.deliver.stall);
            assert!(c.codec.is_none() && !c.events.volume && !c.events.dings);
            assert!((1.0..=6.0).contains(&c.distance));
            let sources = if speaker.mono { 1 } else { 2 };
            let (from, to) = room.places(c.distance, sources, speaker.spread, mic.capsules);
            assert!(from.iter().chain(&to).all(|&p| room.inside(p, 0.2)), "{seed}");
        }
    }

    #[test]
    fn the_battery_is_as_defined() {
        let names: Vec<String> = battery().into_iter().map(|c| c.name).collect();
        assert_eq!(names, BATTERY);
        let c = |name: &str| named(name).unwrap();
        // (The arc's gate is measured through `living` with its gain control on.)
        let living = c("living");
        assert!(living.mic.as_ref().unwrap().agc == Some(Agc::NAMED) && living.mic.as_ref().unwrap().name == "laptop");
        assert_eq!(
            (living.speaker.unwrap().name, living.room.unwrap().name),
            ("bluetooth".into(), "living".into())
        );
        assert_eq!(c("room").mic.unwrap().name, "usb");
        assert_eq!(c("phone").speaker.unwrap().name, "phone");
        assert_eq!(c("party").room.unwrap().name, "hall");
        assert_eq!(c("headset").mic.unwrap().name, "headset");
        assert_eq!(c("desk").mic.unwrap().suppress, Suppress::Mild);
        assert_eq!(c("suppressed").mic.unwrap().suppress, Suppress::Strong);
        let laptop = c("laptop");
        assert_eq!(
            (laptop.speaker.unwrap().name, laptop.mic.unwrap().name),
            ("laptop".into(), "laptop".into())
        );
        let system = c("system");
        assert!(system.codec.is_some() && system.deliver.stall && system.deliver.rate == 44_100);
        assert!(!c("system-zeros").deliver.stall);
        // What the switch names.
        assert!(wanted(None).is_none() && wanted(Some("")).is_none() && wanted(Some("clean")).is_none());
        assert_eq!(wanted(Some("living")), named("living"));
        assert!(std::panic::catch_unwind(|| wanted(Some("nowhere"))).is_err());
        assert!(std::panic::catch_unwind(|| wanted(Some("draw"))).is_err());
        assert!(std::panic::catch_unwind(|| wanted(Some("life@living"))).is_err());
        if std::env::var_os("BUTTERCANDY_CAPTURE").is_none() {
            assert!(from_env().is_none());
        }
        // A score is kept as heard through a condition only where something
        // was.
        let through = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<String>>();
        for (value, names, kept) in [
            ("", &[][..], true),
            ("clean", &[], true),
            ("living", &["living"], true),
            ("life@living", &["living"], true),
            ("life", &["life"], true),
            ("living", &[], false),
            ("living", &["blocks", "room"], false),
            ("life@living", &["life"], false),
        ] {
            assert_eq!(is_heard(value, &through(names)), kept, "{value} with {names:?} heard");
        }
        // One key for each definition, and a new one for any change.
        let keys: HashSet<u64> = battery().iter().chain(&apart()).map(Condition::digest).collect();
        assert_eq!(keys.len(), BATTERY.len() + APART.len());
        let mut moved = c("living");
        moved.distance += 0.01;
        assert_ne!(moved.digest(), c("living").digest());
        assert_eq!(c("living").digest(), c("living").digest());
    }

    #[test]
    fn a_condition_is_heard_without_some_of_its_parts() {
        let c = |name: &str| named(name).unwrap();
        let living = c("living");
        let mut plain = living.clone();
        plain.name = "living-no-agc".into();
        plain.mic.as_mut().unwrap().agc = None;
        assert_eq!(c("living-no-agc"), plain);
        plain.name = "living-no-agc-no-room".into();
        plain.room = None;
        assert_eq!(c("living-no-agc-no-room"), plain);
        // The cuts are the passes of the speaker and the microphone, and a
        // speaker that takes nothing from the sound still stands there.
        let curves = |c: &Condition| [c.speaker.clone().unwrap().curve, c.mic.clone().unwrap().curve].concat();
        assert!(curves(&c("living-no-lowcut")).iter().all(|f| f.shape != Shape::High));
        assert!(curves(&c("living-no-topcut")).iter().all(|f| f.shape != Shape::Low));
        assert_eq!(curves(&c("living-no-lowcut-no-topcut")).len(), 2);
        let bare = c("living-no-speaker").speaker.unwrap();
        assert!(bare.curve.is_empty() && bare.squeeze.is_none() && bare.mono);
        assert!(c("living-no-noise").noise.is_empty() && c("living-no-mic").mic.unwrap().curve.is_empty());
        // Its dice are the whole one's: with the gain control off, the rest
        // is the same to the bit.
        let music = excerpt("rock", 4.0);
        let mut off = living.clone();
        off.mic.as_mut().unwrap().agc = None;
        let (a, b) = (off.apply(&music, RATE, 2), c("living-no-agc").apply(&music, RATE, 2));
        assert_eq!(bits(&a.audio), bits(&b.audio));
        // What is no part of one names nothing, nor what it does not have.
        for name in [
            "living-no-",
            "living-no-window",
            "system-no-room",
            "clean-no-speaker",
            "nowhere-no-agc",
        ] {
            assert!(named(name).is_none(), "{name}");
        }
    }

    #[test]
    fn the_apart_differ_from_their_twins_only_as_said() {
        let mut music = excerpt("rock", 8.0);
        music[2 * 3 * RATE as usize..2 * 5 * RATE as usize].fill(0.0);
        let (system, zeros) = (
            named("system").unwrap().apply(&music, RATE, 2),
            named("system-zeros").unwrap().apply(&music, RATE, 2),
        );
        assert_eq!(bits(&system.audio), bits(&zeros.audio));
        assert_eq!((&system.spans, &system.slow), (&zeros.spans, &zeros.slow));
        assert!(
            system
                .blocks
                .iter()
                .zip(&zeros.blocks)
                .all(|(a, b)| (a.start, a.frames, a.arrives) == (b.start, b.frames, b.arrives))
        );
        assert!(system.blocks.iter().any(|b| !b.sent) && zeros.blocks.iter().all(|b| b.sent));
        // (Long enough for a frame to be late.)
        let long = excerpt("rock", 30.0);
        let [blocks, smooth] = ["blocks", "blocks-smooth"].map(|name| named(name).unwrap().apply(&long, RATE, 2));
        assert_eq!(
            (bits(&blocks.audio), &blocks.blocks),
            (bits(&smooth.audio), &smooth.blocks)
        );
        assert!(!blocks.slow.is_empty() && smooth.slow.is_empty());
        let (living, suppressed) = (named("living").unwrap(), named("suppressed").unwrap());
        let mut plain = suppressed.clone();
        plain.mic.as_mut().unwrap().suppress = Suppress::Off;
        let (a, b) = (living.apply(&music, RATE, 2), plain.apply(&music, RATE, 2));
        assert_eq!(bits(&a.audio), bits(&b.audio), "the same room, noise and microphone");
        assert_ne!(bits(&a.audio), bits(&suppressed.apply(&music, RATE, 2).audio));
    }

    #[test]
    fn the_switch_reads_as_defined() {
        let (house, rock) = (excerpt("house", 3.0), excerpt("rock", 3.0));
        // A song's seed is of its samples alone.
        assert_eq!(seed_of(&house), seed_of(&house.clone()));
        assert_ne!(seed_of(&house), seed_of(&rock));
        // Teaching: a named condition as the measures have it, or one drawn
        // for each song.
        assert_eq!(taught(Some("living"), &house), named("living"));
        assert_eq!(taught(None, &house), None);
        assert_eq!(taught(Some("draw"), &house), Some(Condition::draw(seed_of(&house))));
        assert_ne!(taught(Some("draw"), &house), taught(Some("draw"), &rock));
        // (The same one, its microphone at its limit.)
        let (drawn, mut loud) = (
            Condition::draw(seed_of(&house)),
            taught(Some("draw-loud"), &house).unwrap(),
        );
        let mic = loud.mic.as_mut().unwrap();
        assert!((0.005..=0.06).contains(&mic.clip), "{}", mic.clip);
        mic.clip = drawn.mic.as_ref().unwrap().clip;
        assert_eq!(loud, drawn);
        // What is kept is stamped with the definition and the version.
        assert_eq!(stamp_for(None), None);
        assert_eq!(stamp_for(Some("clean")), None);
        let (name, stamp) = stamp_for(Some("living")).unwrap();
        assert_eq!(name, "living");
        let digest = format!("{:016x}", named("living").unwrap().digest());
        assert_eq!(
            String::from_utf8(stamp).unwrap(),
            format!("buttercandy capture living {digest}\n")
        );
        assert_ne!(stamp_for(Some("draw")), stamp_for(Some("living")));
        assert_ne!(stamp_for(Some("draw")), stamp_for(Some("draw-loud")));
        // Where the app would say the music comes from.
        assert_eq!(named("system").unwrap().source(), Source::System);
        assert_eq!(named("blocks").unwrap().source(), Source::System);
        assert_eq!(named("living").unwrap().source(), Source::Mic);
        assert_eq!(Condition::draw(1).source(), Source::Mic);
    }

    #[test]
    fn volume_steps_and_dings_are_as_defined() {
        let music = excerpt("house", 600.0);
        let end = music.len() as f64 / 2.0 / RATE as f64;
        let heard = named("volume").unwrap().apply(&music, RATE, 2);
        let Kind::Music(piece) = heard.spans[0].kind else {
            panic!("the music first")
        };
        assert_eq!(piece, 0);
        let steps: Vec<(f64, f64, f32, f32)> = heard
            .spans
            .iter()
            .filter_map(|s| match s.kind {
                Kind::Volume { from, to } => Some((s.from, s.to, from, to)),
                _ => None,
            })
            .collect();
        assert!(steps.len() >= 2 && steps[0].2 == 0.0);
        let first = (steps[0].0 * RATE as f64) as usize;
        assert_eq!(bits(&heard.audio[..2 * first]), bits(&music[..2 * first]));
        for (i, &(start, stop, from, to)) in steps.iter().enumerate() {
            assert!((3.0..=12.0).contains(&(to - from).abs()) && (-24.0..=0.0).contains(&to));
            assert!(stop == start || (1.0..=2.0).contains(&(stop - start)));
            let next = steps.get(i + 1).map_or(end, |n| n.0);
            assert!(i + 1 == steps.len() || (12.0..=28.0).contains(&(next - stop)));
            // Past it, the music is as much quieter as it says.
            let (a, b) = (
                ((stop + 0.1) * RATE as f64) as usize,
                ((stop + 2.0).min(next) * RATE as f64) as usize,
            );
            if a < b {
                let change = level(&heard.audio[2 * a..2 * b]) - level(&music[2 * a..2 * b]);
                assert!((change - to).abs() < 0.01, "{change:.3} against {to:.3}");
            }
        }
        let heard = named("dings").unwrap().apply(&music, RATE, 2);
        let dings: Vec<&Span> = heard.spans.iter().filter(|s| s.kind == Kind::Ding).collect();
        assert!(!dings.is_empty() && (3.0..=30.0).contains(&dings[0].from));
        assert!(
            dings
                .windows(2)
                .all(|w| (30.0..=90.0).contains(&(w[1].from - w[0].from)))
        );
        let loud = level(&music);
        for d in dings.iter().filter(|d| d.to < end) {
            let (a, b) = ((d.from * RATE as f64) as usize, (d.to * RATE as f64) as usize);
            let added: Vec<f32> = heard.audio[2 * a..2 * b]
                .iter()
                .zip(&music[2 * a..2 * b])
                .map(|(h, m)| h - m)
                .collect();
            let under = loud - level(&added);
            assert!((5.9..=18.1).contains(&under), "a ding {under:.2} dB under the music");
        }
    }

    #[test]
    fn music_is_streamed_before_the_computer_plays_it() {
        // A codec's noise is under the music it is given: past a move of
        // the volume, it moves with the music.
        let music = excerpt("house", 40.0);
        let coded = Condition {
            codec: Some(Codec::STREAMED),
            ..named("volume").unwrap()
        };
        let still = Condition {
            events: clean().events,
            ..coded.clone()
        };
        let (moved, still) = (coded.apply(&music, RATE, 2), still.apply(&music, RATE, 2));
        let step = moved.spans.iter().find_map(|s| match s.kind {
            Kind::Volume { to, .. } => Some((s.to, to)),
            _ => None,
        });
        let (from, to) = step.expect("a move of the volume in 40 s");
        let a = 2 * ((from + 0.01) * RATE as f64) as usize;
        let moves = moved.spans.iter().filter(|s| matches!(s.kind, Kind::Volume { .. }));
        let until = moves.map(|s| s.from).find(|&t| t > from).unwrap_or(40.0);
        let b = 2 * ((until - 0.01) * RATE as f64) as usize;
        assert!(b > a + 2 * RATE as usize);
        for (m, s) in moved.audio[a..b].iter().zip(&still.audio[a..b]) {
            assert!((m - s * gain(to)).abs() < 1e-5, "{m} of {s} at {to} dB");
        }
    }

    #[test]
    fn channels_are_laid_out_as_devices_do() {
        let (l, r) = (vec![0.1f32, 0.2, 0.3], vec![-0.1f32, 0.0, 0.5]);
        assert_eq!(interleave(&[l.clone(), r.clone()], 2), [0.1, -0.1, 0.2, 0.0, 0.3, 0.5]);
        let mono = interleave(&[l.clone(), r.clone()], 1);
        assert!(mono.iter().zip([0.0, 0.1, 0.4]).all(|(a, b)| (a - b).abs() < 1e-6));
        let eight = interleave(&[l.clone(), r.clone()], 8);
        assert_eq!(eight.len(), 24);
        assert!(
            eight
                .chunks(8)
                .zip(l.iter().zip(&r))
                .all(|(f, (a, b))| f[0] == *a && f[1] == *b && f[2..].iter().all(|&v| v == 0.0))
        );
        assert_eq!(interleave(&[l], 2), [0.1, 0.1, 0.2, 0.2, 0.3, 0.3]);
    }

    /// How fast each named condition (and two drawn for teaching) makes
    /// 30 s of the first RWC song (from its middle) on one core: at least
    /// 20 times real time. And how long the analyzer takes to hear it at
    /// 60 fps. (Run it alone, in release, pinned to one core.)
    #[test]
    #[ignore]
    fn capture_speed() {
        use std::time::Instant;
        let (name, path, _) = crate::audio::real::rwc().into_iter().next().expect("the RWC songs");
        let song = crate::audio::player::decode(&path, RATE).expect("the song");
        let from = (song.len() / 4 * 2).saturating_sub(30 * RATE as usize);
        let music = &song[from..(from + 60 * RATE as usize).min(song.len())];
        println!(
            "{name}, {:.1} s from {:.1} s",
            music.len() as f64 / 2.0 / RATE as f64,
            from as f64 / 2.0 / RATE as f64
        );
        let seconds = music.len() as f64 / 2.0 / RATE as f64;
        println!("condition\tmade in (s)\ttimes real time\theard in (s)");
        let mut slowest = f64::MAX;
        for c in battery()
            .into_iter()
            .chain(apart())
            .chain([Condition::draw(1), Condition::draw(2)])
        {
            let start = Instant::now();
            let heard = c.apply(music, RATE, 1);
            let made = start.elapsed().as_secs_f64();
            // (The analyzer's own faults are told, not hidden: the speed
            // asked for is the simulator's.)
            let start = Instant::now();
            let fed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                feed(&heard, &mut Analysis::new(), 60.0, |_, _| {});
            }));
            let fed = match fed {
                Ok(()) => format!("{:.2}", start.elapsed().as_secs_f64()),
                Err(_) => "panicked".into(),
            };
            println!("{}\t{made:.3}\t{:.1}\t{fed}", c.name, seconds / made);
            slowest = slowest.min(seconds / made);
        }
        assert!(slowest >= 20.0, "{slowest:.1} times real time");
    }
}
