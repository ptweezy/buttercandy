//! A test band: music in a dozen styles, written here so that every hit,
//! note, beat, chord and section of it is known exactly. The analyzer is
//! scored against it (judge.rs).
//!
//! The demo track is one song, and the analyzer was tuned on it alone; a
//! detector that hears house music may know nothing of a waltz, a swung
//! hi-hat or a slapped bass. Each song here is made to be awkward in its own
//! way: a plucked bass with no kick, a kick that is also the bass, a sung
//! note that wavers, a bar of three, a tempo that drifts or jumps, music
//! with no drums or no beat at all.
//!
//! Nothing here is meant to sound good, only to be made of the things music
//! is made of, by instruments different enough from one another: drums that
//! are bursts of noise and swept sines, strings that are plucked (Karplus
//! and Strong's), a piano built from its partials, a voice from a pulse and
//! three formants.

use std::f32::consts::TAU;

pub const RATE: u32 = 48_000;
pub(super) const SR: f32 = RATE as f32;

/// An instrument of the band.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Inst {
    /// A dance kick, an acoustic one with a hard beater, and a long tuned
    /// one that is the bass as well.
    Kick,
    KickHard,
    Kick808,
    Snare,
    Clap,
    Rim,
    Hat,
    OpenHat,
    Ride,
    Crash,
    Tom,
    /// Basses: a filtered sawtooth, a sine, and a plucked string.
    SynthBass,
    SubBass,
    PluckBass,
    Piano,
    Pad,
    Lead,
    Organ,
    /// A plucked string an octave or two up, overdriven or clean.
    Guitar,
    CleanGuitar,
    Voice,
    /// A short synth pluck (an arpeggio's), and a brass stab.
    Pluck,
    Stab,
    /// A rising sweep of noise.
    Riser,
}

/// What a note is to the music: which of the analyzer's voices should hear it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role {
    Drum,
    Bass,
    /// A note of the tune or a chord struck: something the note voice
    /// should hear begin.
    Tune,
    /// Sound that begins too softly or slowly to be a note (a pad's swell).
    Back,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Note {
    /// When it begins and how long it is held, in seconds.
    pub at: f64,
    pub len: f64,
    pub hz: f32,
    pub vel: f32,
    pub inst: Inst,
    /// -1 (left) to 1.
    pub pan: f32,
}

/// Everything known of a song.
#[derive(Default, Clone)]
pub struct Truth {
    /// Each drum's hits: when, and how hard (0..1). A hit softer than
    /// `FIRM` is a ghost note: fine to hear, and fine to miss.
    pub kicks: Vec<(f64, f32)>,
    pub snares: Vec<(f64, f32)>,
    pub hats: Vec<(f64, f32)>,
    /// Hits that are none of those (toms, a crash): whatever is heard at
    /// one is no mistake.
    pub other: Vec<f64>,
    /// The tune's notes and struck chords: when, the highest pitch struck
    /// (MIDI), and how hard.
    pub tune: Vec<(f64, f32, f32)>,
    /// And every pitch struck in the tune: when, and which (MIDI).
    pub struck: Vec<(f64, f32)>,
    /// The bass line's notes: from, to, pitch (MIDI).
    pub bass: Vec<(f64, f64, f32)>,
    /// The lead's notes (one at a time): from, to, pitch (MIDI).
    pub lead: Vec<(f64, f64, f32)>,
    /// When each beat falls, and of those the first of each bar; beats to
    /// the bar. (Empty for music with no beat.)
    pub beats: Vec<f64>,
    pub downbeats: Vec<f64>,
    pub meter: usize,
    /// Chords: from, to, root (0 is C) and whether minor.
    pub chords: Vec<(f64, f64, u8, bool)>,
    /// The key: its tonic and whether minor.
    pub key: (u8, bool),
    /// Sections: when each begins, and its name. Sections of the same name
    /// are the same music come round again.
    pub sections: Vec<(f64, &'static str)>,
    /// Build-ups (from, to) and the drops they end in.
    pub builds: Vec<(f64, f64)>,
    pub drops: Vec<f64>,
    /// How long the song is, in seconds.
    pub seconds: f64,
}

/// How hard a hit must be for missing it to count.
pub const FIRM: f32 = 0.4;

/// A song of the band's: its sound (48 kHz stereo, interleaved) and what is
/// known of it.
pub struct Track {
    pub name: &'static str,
    pub audio: Vec<f32>,
    pub truth: Truth,
    /// Every note the band played, as it was written: when, how long, its
    /// pitch, how hard, which instrument and where, and the part it plays.
    /// In the order they were written, not in that of time: a bar's bass
    /// line may stand before its drums. (What a measure needs to know of a
    /// song beyond `truth`, it reads here, in its own file. Empty for a
    /// recording.)
    #[allow(dead_code)]
    pub(super) notes: Vec<(Note, Role)>,
}

// ---- the sound ---------------------------------------------------------------

pub(super) struct Rng(pub u32);

impl Rng {
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// -1..1.
    pub fn noise(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 8_388_608.0 - 1.0
    }

    /// 0..1.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u32) as usize
    }
}

/// A one-pole lowpass (what it leaves out is the highpass).
#[derive(Default, Clone, Copy)]
pub(super) struct Lp(pub f32);

impl Lp {
    pub fn run(&mut self, x: f32, a: f32) -> f32 {
        self.0 += (x - self.0) * a;
        self.0
    }
}

pub(super) fn coef(hz: f32) -> f32 {
    1.0 - (-TAU * hz / SR).exp()
}

/// A resonant bandpass (the cookbook biquad, unity gain at its peak).
#[derive(Default, Clone, Copy)]
pub(super) struct Reson {
    b: f32,
    a1: f32,
    a2: f32,
    x: (f32, f32),
    y: (f32, f32),
}

impl Reson {
    pub fn tune(&mut self, hz: f32, q: f32) {
        let w = TAU * hz.min(SR * 0.45) / SR;
        let alpha = w.sin() / (2.0 * q);
        self.b = alpha / (1.0 + alpha);
        self.a1 = -2.0 * w.cos() / (1.0 + alpha);
        self.a2 = (1.0 - alpha) / (1.0 + alpha);
    }

    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.b * (x - self.x.1) - self.a1 * self.y.0 - self.a2 * self.y.1;
        self.x = (x, self.x.0);
        self.y = (y, self.y.0);
        y
    }
}

/// A sawtooth without the worst of its aliasing.
#[derive(Default, Clone, Copy)]
struct Saw(f32);

impl Saw {
    fn run(&mut self, hz: f32) -> f32 {
        let inc = hz / SR;
        let t = self.0;
        self.0 = (self.0 + inc).fract();
        let blep = if t < inc {
            let x = t / inc;
            2.0 * x - x * x - 1.0
        } else if t > 1.0 - inc {
            let x = (t - 1.0) / inc;
            x * x + 2.0 * x + 1.0
        } else {
            0.0
        };
        2.0 * t - 1.0 - blep
    }
}

/// A note's envelope at sample `i`: up over `attack` seconds, and down over
/// `release` once it has been held for `held` samples.
fn env(i: usize, held: usize, attack: f32, release: f32) -> f32 {
    let t = i as f32 / SR;
    let up = (t / attack).min(1.0);
    let down = if i > held {
        (1.0 - (i - held) as f32 / (release * SR)).max(0.0)
    } else {
        1.0
    };
    up * down
}

/// A plucked string (Karplus and Strong): a burst of noise going round a
/// delay as long as the note's period, losing its top each time round.
/// `bright` is how much top the pluck has (a lowpass coefficient) and
/// `keep` how much of the string's motion each round keeps.
fn pluck(mono: &mut Vec<f32>, rng: &mut Rng, hz: f32, samples: usize, bright: f32, keep: f32) {
    let delay = SR / hz - 0.5;
    let len = delay.ceil() as usize + 2;
    let mut line = vec![0.0f32; len];
    let mut lp = Lp::default();
    for v in &mut line {
        *v = lp.run(rng.noise(), bright);
    }
    let (mut at, mut last) = (0usize, 0.0f32);
    for _ in 0..samples {
        let back = at as f32 + len as f32 - delay;
        let (i, f) = (back.floor() as usize, back.fract());
        let x = line[i % len] * (1.0 - f) + line[(i + 1) % len] * f;
        line[at] = (x + last) * 0.5 * keep;
        last = x;
        at = (at + 1) % len;
        mono.push(x);
    }
}

/// One note's sound, on its own.
pub(super) fn sound(n: &Note, seed: u32, mono: &mut Vec<f32>) {
    mono.clear();
    let mut rng = Rng(seed | 1);
    let hz = n.hz;
    let held = (n.len * SR as f64) as usize;
    let secs = |s: f32| (s * SR) as usize;
    match n.inst {
        Inst::Kick | Inst::KickHard | Inst::Kick808 => {
            let (from, to, sweep, decay, click, len) = match n.inst {
                Inst::Kick => (165.0, 50.0, 0.030, 0.16, 0.3, 0.5),
                Inst::KickHard => (130.0, 64.0, 0.018, 0.085, 0.6, 0.3),
                _ => (140.0, hz, 0.014, (n.len as f32).max(0.3) * 0.6, 0.2, n.len as f32 + 0.3),
            };
            let (mut phase, mut hp) = (0.0f32, Lp::default());
            for i in 0..secs(len) {
                let t = i as f32 / SR;
                phase += (to + (from - to) * (-t / sweep).exp()) / SR;
                let body = (TAU * phase).sin() * (-t / decay).exp();
                let nz = rng.noise();
                let tick = (nz - hp.run(nz, coef(2500.0))) * (-t / 0.004).exp() * click;
                mono.push(((body * 1.4).tanh() * 0.9 + tick) * (t / 0.001).min(1.0));
            }
        }
        Inst::Snare | Inst::Rim => {
            let rim = n.inst == Inst::Rim;
            let (mut lp, mut hp) = (Lp::default(), Lp::default());
            let (mut p0, mut p1) = (0.0f32, 0.0f32);
            let (f0, f1, ring, hiss) = if rim {
                (430.0, 1700.0, 0.012, 0.02)
            } else {
                (185.0, 331.0, 0.05, 0.085)
            };
            for i in 0..secs(if rim { 0.1 } else { 0.35 }) {
                let t = i as f32 / SR;
                p0 += (f0 + 60.0 * (-t / 0.02).exp()) / SR;
                p1 += f1 / SR;
                let body =
                    (TAU * p0).sin() * (-t / ring).exp() * 0.55 + (TAU * p1).sin() * (-t / (ring * 0.7)).exp() * 0.3;
                let band = lp.run(rng.noise(), coef(9000.0));
                let wires = (band - hp.run(band, coef(1400.0))) * (-t / hiss).exp();
                mono.push(body + wires * if rim { 0.4 } else { 0.9 });
            }
        }
        Inst::Clap => {
            let (mut lp, mut hp) = (Lp::default(), Lp::default());
            for i in 0..secs(0.3) {
                let t = i as f32 / SR;
                // Three hands a hundredth of a second apart, then the room.
                let bursts: f32 = [0.0f32, 0.011, 0.022]
                    .iter()
                    .map(|&at| if t >= at { (-(t - at) / 0.006).exp() } else { 0.0 })
                    .sum();
                let tail = if t >= 0.022 { (-(t - 0.022) / 0.07).exp() } else { 0.0 };
                let band = lp.run(rng.noise(), coef(4500.0));
                mono.push((band - hp.run(band, coef(900.0))) * (bursts * 0.6 + tail * 0.7) * 1.6);
            }
        }
        Inst::Hat | Inst::OpenHat | Inst::Ride | Inst::Crash => {
            let (decay, len, cut, metal) = match n.inst {
                Inst::Hat => (0.022, 0.12, 7000.0, 0.35),
                Inst::OpenHat => (0.16, 0.6, 6500.0, 0.4),
                Inst::Ride => (0.32, 1.2, 4500.0, 0.6),
                _ => (0.75, 3.0, 3000.0, 0.45),
            };
            // (The six square waves of a drum machine's cymbal.)
            const SQUARES: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
            let mut phases = [0.0f32; 6];
            let (mut h1, mut h2) = (Lp::default(), Lp::default());
            let a = coef(cut);
            for i in 0..secs(len) {
                let t = i as f32 / SR;
                let mut squares = 0.0;
                for (p, f) in phases.iter_mut().zip(SQUARES) {
                    *p = (*p + f * 8.0 / SR).fract();
                    squares += if *p < 0.5 { 1.0 } else { -1.0 };
                }
                let x = rng.noise() * (1.0 - metal) + squares / 6.0 * metal;
                let y = x - h1.run(x, a);
                let y = y - h2.run(y, a);
                mono.push(y * (-t / decay).exp() * (t / 0.0005).min(1.0));
            }
        }
        Inst::Tom => {
            let mut phase = 0.0f32;
            for i in 0..secs(0.5) {
                let t = i as f32 / SR;
                phase += hz * (1.0 + 0.5 * (-t / 0.04).exp()) / SR;
                let skin = rng.noise() * (-t / 0.02).exp() * 0.12;
                mono.push(((TAU * phase).sin() * (-t / 0.18).exp() + skin) * (t / 0.001).min(1.0));
            }
        }
        Inst::SynthBass => {
            let (mut saw, mut l1, mut l2) = (Saw::default(), Lp::default(), Lp::default());
            for i in 0..held + secs(0.03) {
                let t = i as f32 / SR;
                let a = coef(hz * 3.0 + 1400.0 * (-t / 0.12).exp());
                let x = l2.run(l1.run(saw.run(hz), a), a);
                mono.push(x * env(i, held, 0.004, 0.03));
            }
        }
        Inst::SubBass => {
            let mut phase = 0.0f32;
            for i in 0..held + secs(0.04) {
                let t = i as f32 / SR;
                phase += hz / SR;
                let x = ((TAU * phase).sin() * 1.3).tanh() * (-t / 1.4).exp();
                mono.push(x * env(i, held, 0.006, 0.04));
            }
        }
        Inst::PluckBass => {
            pluck(
                mono,
                &mut rng,
                hz,
                held + secs(0.06),
                coef(1800.0 + 2500.0 * n.vel),
                0.997,
            );
            let mut lp = Lp::default();
            for (i, x) in mono.iter_mut().enumerate() {
                *x = lp.run(*x, coef(2400.0)) * env(i, held, 0.001, 0.06) * 1.6;
            }
        }
        Inst::Guitar | Inst::CleanGuitar => {
            pluck(mono, &mut rng, hz, held + secs(0.05), coef(5000.0), 0.9985);
            let drive = if n.inst == Inst::Guitar { 4.0 } else { 1.0 };
            for (i, x) in mono.iter_mut().enumerate() {
                *x = (*x * drive).tanh() * env(i, held, 0.001, 0.05);
            }
        }
        Inst::Piano => {
            // Its partials, each a little sharp of a whole multiple (a
            // stiff string's), the higher ones dying sooner; and the thump
            // of the hammer.
            let count = ((14_000.0 / hz) as usize).clamp(1, 14);
            let long = 1.8 * (220.0 / hz).powf(0.4).clamp(0.4, 2.5);
            let mut phases = [0.0f32; 14];
            let mut thump = Lp::default();
            for i in 0..held + secs(0.09) {
                let t = i as f32 / SR;
                let mut x = 0.0;
                for (k, phase) in phases.iter_mut().enumerate().take(count) {
                    let k1 = (k + 1) as f32;
                    *phase += k1 * hz * (1.0 + 0.0003 * k1 * k1).sqrt() / SR;
                    let amp = (std::f32::consts::PI * k1 * 0.12).sin().abs() / k1.powf(1.2);
                    x += (TAU * *phase).sin() * amp * (-t * (1.0 + 0.25 * k as f32) / long).exp();
                }
                let hammer = thump.run(rng.noise(), coef(1000.0)) * (-t / 0.008).exp() * 0.5;
                mono.push((x + hammer) * env(i, held, 0.003, 0.09));
            }
        }
        Inst::Pad => {
            let mut saws = [Saw::default(), Saw(0.37), Saw(0.71)];
            let (mut l1, mut l2) = (Lp::default(), Lp::default());
            let a = coef(900.0 + 1400.0 * n.vel);
            for i in 0..held + secs(0.45) {
                let x = saws[0].run(hz) + saws[1].run(hz * 1.004) + saws[2].run(hz * 0.996);
                mono.push(l2.run(l1.run(x / 3.0, a), a) * env(i, held, 0.35, 0.45));
            }
        }
        Inst::Lead => {
            let (mut saw, mut lp) = (Saw::default(), Lp::default());
            for i in 0..held + secs(0.06) {
                let t = i as f32 / SR;
                // The vibrato comes in once the note has been held a while.
                let depth = 0.015 * ((t - 0.18) / 0.15).clamp(0.0, 1.0);
                let f = hz * (1.0 + depth * (TAU * 5.5 * t).sin());
                mono.push(lp.run(saw.run(f), coef(3200.0)) * env(i, held, 0.012, 0.06));
            }
        }
        Inst::Organ => {
            const DRAWBARS: [(f32, f32); 6] =
                [(1.0, 1.0), (2.0, 0.7), (3.0, 0.5), (4.0, 0.35), (6.0, 0.2), (8.0, 0.15)];
            let mut phase = 0.0f32;
            for i in 0..held + secs(0.03) {
                phase += hz / SR;
                let x: f32 = DRAWBARS.iter().map(|(k, a)| (TAU * phase * k).sin() * a).sum();
                mono.push(x / 2.9 * env(i, held, 0.006, 0.03));
            }
        }
        Inst::Voice => {
            // A pulse through three formants: a vowel, picked by the note.
            const VOWELS: [[f32; 3]; 3] = [[730.0, 1090.0, 2440.0], [300.0, 870.0, 2240.0], [270.0, 2290.0, 3010.0]];
            let vowel = VOWELS[(seed as usize / 7) % 3];
            let mut formants = [Reson::default(); 3];
            for (f, hz) in formants.iter_mut().zip(vowel) {
                f.tune(hz, 9.0);
            }
            let mut saw = Saw::default();
            for i in 0..held + secs(0.09) {
                let t = i as f32 / SR;
                // It scoops up to the note, and wavers once it is there.
                let scoop = 2f32.powf(-1.5 / 12.0 * (1.0 - t / 0.07).max(0.0));
                let depth = 0.022 * ((t - 0.25) / 0.2).clamp(0.0, 1.0);
                let src = saw.run(hz * scoop * (1.0 + depth * (TAU * 5.8 * t).sin())) + rng.noise() * 0.03;
                let x = formants[0].run(src) + formants[1].run(src) * 0.5 + formants[2].run(src) * 0.25;
                mono.push(x * 3.0 * env(i, held, 0.035, 0.09));
            }
        }
        Inst::Pluck => {
            let (mut saw, mut l1, mut l2) = (Saw::default(), Lp::default(), Lp::default());
            for i in 0..held.min(secs(0.5)) + secs(0.05) {
                let t = i as f32 / SR;
                let a = coef(600.0 + 3800.0 * (-t / 0.09).exp());
                let x = l2.run(l1.run(saw.run(hz), a), a);
                mono.push(x * (-t / 0.18).exp() * env(i, held.min(secs(0.5)), 0.002, 0.05));
            }
        }
        Inst::Stab => {
            let (mut s0, mut s1, mut lp) = (Saw::default(), Saw(0.5), Lp::default());
            for i in 0..held + secs(0.04) {
                let t = i as f32 / SR;
                let x = lp.run((s0.run(hz * 1.003) + s1.run(hz * 0.997)) * 0.5, coef(2600.0));
                mono.push(x * (0.6 + 0.4 * (-t / 0.15).exp()) * env(i, held, 0.008, 0.04));
            }
        }
        Inst::Riser => {
            let mut band = Reson::default();
            for i in 0..held {
                let x = i as f32 / held.max(1) as f32;
                if i % 64 == 0 {
                    band.tune(300.0 * 30f32.powf(x), 2.5);
                }
                mono.push(band.run(rng.noise()) * x * x * 2.0);
            }
        }
    }
    for x in mono.iter_mut() {
        *x *= n.vel;
    }
}

/// How loud each instrument sits in the mix, and how much of it goes to
/// the room.
pub(super) fn level(inst: Inst) -> (f32, f32) {
    match inst {
        Inst::Kick | Inst::KickHard => (0.95, 0.0),
        Inst::Kick808 => (0.9, 0.0),
        Inst::Snare => (0.6, 0.15),
        Inst::Clap => (0.55, 0.2),
        Inst::Rim => (0.5, 0.1),
        Inst::Hat => (0.3, 0.02),
        Inst::OpenHat => (0.28, 0.05),
        Inst::Ride => (0.24, 0.05),
        Inst::Crash => (0.3, 0.1),
        Inst::Tom => (0.6, 0.1),
        Inst::SynthBass => (0.5, 0.0),
        Inst::SubBass => (0.6, 0.0),
        Inst::PluckBass => (0.6, 0.0),
        Inst::Piano => (0.4, 0.15),
        Inst::Pad => (0.22, 0.2),
        Inst::Lead => (0.26, 0.2),
        Inst::Organ => (0.2, 0.1),
        Inst::Guitar => (0.2, 0.08),
        Inst::CleanGuitar => (0.3, 0.1),
        Inst::Voice => (0.4, 0.25),
        Inst::Pluck => (0.3, 0.25),
        Inst::Stab => (0.26, 0.15),
        Inst::Riser => (0.3, 0.1),
    }
}

/// A small room: four combs and two allpasses (Schroeder's).
pub(super) struct Room {
    combs: Vec<(Vec<f32>, usize, f32)>,
    passes: Vec<(Vec<f32>, usize)>,
}

impl Room {
    pub fn new(spread: usize) -> Self {
        let size = |n: usize| (n + spread) * RATE as usize / 44_100;
        Self {
            combs: [1116, 1277, 1422, 1557]
                .iter()
                .map(|&n| (vec![0.0; size(n)], 0, 0.0))
                .collect(),
            passes: [556, 341].iter().map(|&n| (vec![0.0; size(n)], 0)).collect(),
        }
    }

    pub fn run(&mut self, x: f32) -> f32 {
        let mut y = 0.0;
        for (buf, at, store) in &mut self.combs {
            let out = buf[*at];
            *store = out * 0.72 + *store * 0.28;
            buf[*at] = x + *store * 0.8;
            *at = (*at + 1) % buf.len();
            y += out;
        }
        for (buf, at) in &mut self.passes {
            let b = buf[*at];
            buf[*at] = y + b * 0.5;
            *at = (*at + 1) % buf.len();
            y = b - y;
        }
        y * 0.25
    }
}

// ---- the band ------------------------------------------------------------------

/// A song being written.
struct Band {
    name: &'static str,
    /// When each beat begins, in seconds: one more than there are beats.
    beats: Vec<f64>,
    meter: usize,
    /// How far the off-sixteenths are pushed back, as a share of a beat;
    /// and the off-eighths (a shuffle).
    swing: f64,
    shuffle: f64,
    /// How far from its place a note may fall, in seconds: no player is a
    /// machine.
    loose: f64,
    /// How deep the kick ducks the pads and the bass (a sidechain), 0..1.
    pump: f32,
    notes: Vec<(Note, Role)>,
    truth: Truth,
    rng: Rng,
}

pub(super) fn hz_of(midi: f32) -> f32 {
    440.0 * 2f32.powf((midi - 69.0) / 12.0)
}

impl Band {
    /// A song of `beats` beats, `meter` to the bar, whose every beat `b` is
    /// played at `bpm(b)` beats a minute.
    fn new(name: &'static str, beats: usize, meter: usize, bpm: impl Fn(usize) -> f64) -> Self {
        let mut times = vec![0.25f64];
        for b in 0..beats {
            times.push(times[b] + 60.0 / bpm(b));
        }
        let mut truth = Truth {
            meter,
            ..Truth::default()
        };
        truth.beats = times[..beats].to_vec();
        truth.downbeats = times[..beats].iter().copied().step_by(meter).collect();
        truth.seconds = times[beats] + 0.5;
        Self {
            name,
            beats: times,
            meter,
            swing: 0.0,
            shuffle: 0.0,
            loose: 0.0,
            pump: 0.0,
            notes: Vec::new(),
            truth,
            rng: Rng(0x9E37_79B9 ^ (beats as u32).wrapping_mul(2_654_435_761)),
        }
    }

    /// When beat `beat` (counted from 0, with its fraction) is played.
    fn at(&self, beat: f64) -> f64 {
        let (whole, mut frac) = (beat.floor(), beat.fract());
        // (A sixteenth off the eighths, or an eighth off the beat.)
        let on = |x: f64| (frac - x).abs() < 1e-6;
        if on(0.25) || on(0.75) {
            frac += self.swing;
        } else if on(0.5) {
            frac += self.shuffle;
        }
        let b = (whole as usize).min(self.beats.len() - 2);
        self.beats[b] + (self.beats[b + 1] - self.beats[b]) * (frac + whole - b as f64)
    }

    fn bar(&self, bar: usize) -> f64 {
        (bar * self.meter) as f64
    }

    /// Play a note: `beats` long from `beat`, at MIDI pitch `midi`.
    #[allow(clippy::too_many_arguments)]
    fn play(&mut self, inst: Inst, beat: f64, beats: f64, midi: f32, vel: f32, role: Role, pan: f32) {
        let late = (self.rng.unit() as f64 - 0.5) * 2.0 * self.loose;
        let at = (self.at(beat) + late).max(0.0);
        let len = (self.at(beat + beats) - self.at(beat)).max(0.02);
        let note = Note {
            at,
            len,
            hz: hz_of(midi),
            vel,
            inst,
            pan,
        };
        self.notes.push((note, role));
        match role {
            Role::Drum => match inst {
                Inst::Kick | Inst::KickHard | Inst::Kick808 => self.truth.kicks.push((at, vel)),
                Inst::Snare | Inst::Clap | Inst::Rim => self.truth.snares.push((at, vel)),
                Inst::Hat | Inst::OpenHat | Inst::Ride => self.truth.hats.push((at, vel)),
                _ => self.truth.other.push(at),
            },
            Role::Bass => self.truth.bass.push((at, at + len, midi)),
            Role::Tune => self.truth.tune.push((at, midi, vel)),
            Role::Back => {}
        }
    }

    fn drum(&mut self, inst: Inst, beat: f64, vel: f32) {
        let pan = match inst {
            Inst::Hat | Inst::OpenHat => 0.25,
            Inst::Ride => -0.3,
            Inst::Crash => 0.35,
            _ => 0.0,
        };
        self.play(inst, beat, 0.25, 45.0, vel, Role::Drum, pan);
    }

    /// A bar of a drum, written out step by step: `X` an accent, `x` a
    /// hit, `o` a soft one, `g` a ghost note, anything else a rest.
    fn pat(&mut self, inst: Inst, bar: usize, pattern: &str, vel: f32) {
        let steps = pattern.len() as f64;
        for (i, c) in pattern.chars().enumerate() {
            let hit = match c {
                'X' => 1.0,
                'x' => 0.8,
                'o' => 0.55,
                'g' => 0.25,
                _ => continue,
            };
            self.drum(inst, self.bar(bar) + i as f64 * self.meter as f64 / steps, hit * vel);
        }
    }

    /// The same for a pitched instrument playing one pitch: each note lasts
    /// `gate` of the way to the next step.
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, inst: Inst, bar: usize, pattern: &str, midi: f32, vel: f32, gate: f64, role: Role) {
        let step = self.meter as f64 / pattern.len() as f64;
        for (i, c) in pattern.chars().enumerate() {
            let (hit, up) = match c {
                'X' => (1.0, 0.0),
                'x' => (0.8, 0.0),
                'o' => (0.55, 0.0),
                // (An octave up, and a seventh.)
                '8' => (0.85, 12.0),
                '7' => (0.7, 10.0),
                '5' => (0.75, 7.0),
                _ => continue,
            };
            self.play(
                inst,
                self.bar(bar) + i as f64 * step,
                step * gate,
                midi + up,
                hit * vel,
                role,
                0.0,
            );
        }
    }

    /// Strike a chord: every pitch of `midi` at once, or strummed `strum`
    /// beats apart. One note of the tune, as far as the truth goes.
    #[allow(clippy::too_many_arguments)]
    fn strike(&mut self, inst: Inst, beat: f64, beats: f64, midi: &[f32], vel: f32, strum: f64, role: Role) {
        for (i, &m) in midi.iter().enumerate() {
            let pan = (i as f32 / midi.len().max(2) as f32 - 0.4) * 0.6;
            self.play(inst, beat + i as f64 * strum, beats, m, vel, role, pan);
        }
    }

    /// A tune made up as it goes: one note for each `x` of `rhythm`, each
    /// held until the next, wandering by steps over `scale` (pitch classes)
    /// from `low` up an octave and a half. `place` is where on that ladder
    /// the tune is, and is left where it ended.
    #[allow(clippy::too_many_arguments)]
    fn tune(&mut self, inst: Inst, bar: usize, rhythm: &str, scale: &[i32], low: i32, vel: f32, place: &mut usize) {
        let ladder: Vec<i32> = (low..low + 18).filter(|m| scale.contains(&m.rem_euclid(12))).collect();
        let step = self.meter as f64 / rhythm.len() as f64;
        let hits: Vec<usize> = rhythm
            .char_indices()
            .filter(|(_, c)| matches!(c, 'x' | 'X'))
            .map(|(i, _)| i)
            .collect();
        for (k, &i) in hits.iter().enumerate() {
            let moves = [-2i32, -1, -1, 1, 1, 2, 3, -3];
            let to = *place as i32 + moves[self.rng.below(moves.len())];
            *place = to.clamp(0, ladder.len() as i32 - 1) as usize;
            let until = hits.get(k + 1).copied().unwrap_or(rhythm.len());
            let beat = self.bar(bar) + i as f64 * step;
            let beats = (until - i) as f64 * step * 0.95;
            let midi = ladder[*place] as f32;
            let from = self.at(beat);
            self.play(inst, beat, beats, midi, vel, Role::Tune, 0.1);
            self.truth.lead.push((from, self.at(beat + beats), midi));
        }
    }

    /// The chord from beat `beat` for `beats`: its root (MIDI, any octave)
    /// and whether it is minor.
    fn chord(&mut self, beat: f64, beats: f64, root: i32, minor: bool) {
        let (from, to) = (self.at(beat), self.at(beat + beats));
        self.truth.chords.push((from, to, root.rem_euclid(12) as u8, minor));
    }

    fn section(&mut self, bar: usize, name: &'static str) {
        self.truth.sections.push((self.at(self.bar(bar)), name));
    }

    /// A build-up over the bars from `from` to `to`: a roll on the snare
    /// that doubles its pace bar by bar, and a rising sweep of noise. The
    /// drop is the first beat after it.
    fn build(&mut self, from: usize, to: usize) {
        let (start, end) = (self.bar(from), self.bar(to));
        self.play(Inst::Riser, start, end - start, 60.0, 0.9, Role::Back, 0.0);
        for bar in from..to {
            let through = (bar - from) as f64 / (to - from) as f64;
            let steps = [4usize, 8, 16, 16][((through * 4.0) as usize).min(3)] * self.meter / 4;
            for i in 0..steps {
                let beat = self.bar(bar) + i as f64 * self.meter as f64 / steps as f64;
                let vel = 0.45 + 0.5 * ((beat - start) / (end - start)) as f32;
                self.drum(Inst::Snare, beat, vel);
            }
        }
        self.truth.builds.push((self.at(start), self.at(end)));
        self.truth.drops.push(self.at(end));
    }

    /// Mix it down.
    fn finish(mut self) -> Track {
        let frames = (self.truth.seconds * SR as f64) as usize;
        let mut dry = vec![0.0f32; frames * 2];
        let mut ducked = vec![0.0f32; frames * 2];
        let mut send = vec![0.0f32; frames * 2];
        let mut mono = Vec::new();
        for (i, (n, _)) in self.notes.iter().enumerate() {
            sound(n, (i as u32).wrapping_mul(2_246_822_519) ^ 0x5bd1_e995, &mut mono);
            let (gain, room) = level(n.inst);
            let angle = (n.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
            let (l, r) = (angle.cos() * gain, angle.sin() * gain);
            let pumped = matches!(
                n.inst,
                Inst::Pad | Inst::SynthBass | Inst::SubBass | Inst::Pluck | Inst::Organ
            );
            let bus = if pumped && self.pump > 0.0 {
                &mut ducked
            } else {
                &mut dry
            };
            let first = (n.at * SR as f64).round() as usize;
            for (j, &x) in mono.iter().enumerate() {
                let f = first + j;
                if f >= frames {
                    break;
                }
                bus[f * 2] += x * l;
                bus[f * 2 + 1] += x * r;
                send[f * 2] += x * l * room;
                send[f * 2 + 1] += x * r * room;
            }
        }
        // The kick ducks what is to be ducked, as a compressor keyed to it
        // would.
        if self.pump > 0.0 {
            let mut kicks: Vec<f64> = self.truth.kicks.iter().map(|k| k.0).collect();
            kicks.sort_by(f64::total_cmp);
            let mut next = 0;
            let mut since = f32::MAX;
            for f in 0..frames {
                while next < kicks.len() && kicks[next] * SR as f64 <= f as f64 {
                    since = 0.0;
                    next += 1;
                }
                let gain = 1.0 - self.pump * (-since / 0.11).exp();
                ducked[f * 2] *= gain;
                ducked[f * 2 + 1] *= gain;
                since += 1.0 / SR;
            }
        }
        let mut rooms = [Room::new(0), Room::new(23)];
        let mut peak = 0.0f32;
        for f in 0..frames {
            for (c, room) in rooms.iter_mut().enumerate() {
                let i = f * 2 + c;
                dry[i] += ducked[i] + room.run(send[i]);
                peak = peak.max(dry[i].abs());
            }
        }
        // As loud as a mastered track, short of clipping.
        let gain = 0.8 / peak.max(1e-6);
        for x in &mut dry {
            *x *= gain;
        }

        let t = &mut self.truth;
        for hits in [&mut t.kicks, &mut t.snares, &mut t.hats] {
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        t.other.sort_by(f64::total_cmp);
        t.bass.sort_by(|a, b| a.0.total_cmp(&b.0));
        t.lead.sort_by(|a, b| a.0.total_cmp(&b.0));
        t.chords.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Notes struck together are one note of the tune: the highest of
        // them, as hard as the hardest.
        t.tune.sort_by(|a, b| a.0.total_cmp(&b.0));
        t.struck = t.tune.iter().map(|n| (n.0, n.1)).collect();
        let mut tune: Vec<(f64, f32, f32)> = Vec::new();
        for &(at, midi, vel) in &t.tune {
            match tune.last_mut() {
                Some(last) if at - last.0 < 0.04 => *last = (last.0, last.1.max(midi), last.2.max(vel)),
                _ => tune.push((at, midi, vel)),
            }
        }
        t.tune = tune;
        Track {
            name: self.name,
            audio: dry,
            truth: self.truth,
            notes: self.notes,
        }
    }
}

/// The bass note under a chord on `root`: that pitch class, where a bass
/// plays it (from the E at 41 Hz up to the D# at 78).
fn bass_of(root: i32) -> f32 {
    (28 + (root - 28).rem_euclid(12)) as f32
}

fn triad(root: i32, minor: bool) -> [f32; 3] {
    [
        root as f32,
        (root + if minor { 3 } else { 4 }) as f32,
        (root + 7) as f32,
    ]
}

fn seventh(root: i32, minor: bool) -> [f32; 4] {
    let t = triad(root, minor);
    [t[0], t[1], t[2], (root + 10) as f32]
}

// ---- the songs -------------------------------------------------------------------

/// The pitch classes of a major scale on C, and of its relative minor.
const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

fn scale(tonic: i32) -> Vec<i32> {
    MAJOR.iter().map(|d| (d + tonic).rem_euclid(12)).collect()
}

/// House at 124: four on the floor, claps, off-beat hats and bass, a pad
/// pumped by the kick, an arpeggio. What the demo is, with other sounds.
fn house() -> Track {
    let mut b = Band::new("house", 36 * 4, 4, |_| 124.0);
    b.pump = 0.7;
    b.loose = 0.001;
    b.truth.key = (9, true);
    let chords = [(57, true), (53, false), (48, false), (55, false)];
    let keys = scale(0);
    let mut place = 6;
    for bar in 0..36 {
        let (root, minor) = chords[bar % 4];
        b.chord(b.bar(bar), 4.0, root, minor);
        let part = match bar {
            0..=3 => 0,
            4..=11 => 1,
            12..=19 => 2,
            20..=23 => 3,
            24..=27 => 4,
            _ => 5,
        };
        let pad: Vec<f32> = seventh(root, minor).to_vec();
        b.strike(Inst::Pad, b.bar(bar), 4.0, &pad, 0.7, 0.0, Role::Back);
        if matches!(part, 1 | 2 | 5) {
            b.pat(Inst::Kick, bar, "x...x...x...x...", 1.0);
            b.line(
                Inst::SynthBass,
                bar,
                "..x...x...x..x.x",
                bass_of(root),
                0.9,
                0.8,
                Role::Bass,
            );
        }
        if matches!(part, 2 | 5) {
            b.pat(Inst::Clap, bar, "....x.......x...", 1.0);
            b.pat(Inst::Hat, bar, "o.x.o.xoo.x.o.x.", 1.0);
            b.pat(Inst::OpenHat, bar, "..............x.", 0.9);
        } else if part != 4 {
            b.pat(Inst::Hat, bar, "..x...x...x...x.", 0.9);
        }
        if part == 4 {
            b.pat(Inst::Hat, bar, "xxxxxxxxxxxxxxxx", 0.7);
        }
        if matches!(part, 0 | 3) {
            b.tune(Inst::Pluck, bar, "x..x..x...x..x..", &keys, 69, 0.8, &mut place);
        } else if matches!(part, 2 | 5) {
            b.tune(Inst::Pluck, bar, "x.xxx.x.xx.xx.x.", &keys, 69, 0.85, &mut place);
        }
        if part == 5 {
            if bar == 28 {
                b.drum(Inst::Crash, b.bar(bar), 0.9);
            }
            b.tune(Inst::Lead, bar, "x...x.x...x.....", &keys, 81, 0.8, &mut place);
        }
    }
    for (bar, name) in [
        (0, "intro"),
        (4, "groove"),
        (12, "full"),
        (20, "break"),
        (24, "build"),
        (28, "full"),
    ] {
        b.section(bar, name);
    }
    b.build(24, 28);
    b.finish()
}

/// Rock at 132: an acoustic kit with ghost notes and tom fills, a picked
/// bass, overdriven chords, a lead in the chorus.
fn rock() -> Track {
    let mut b = Band::new("rock", 32 * 4, 4, |_| 132.0);
    b.loose = 0.004;
    b.truth.key = (4, true);
    let chords = [(52, true), (48, false), (55, false), (50, false)];
    let keys = [4, 7, 9, 11, 2];
    let mut place = 4;
    for bar in 0..32 {
        let (root, minor) = chords[(bar / 2) % 4];
        b.chord(b.bar(bar), 4.0, root, minor);
        let chorus = (bar / 8) % 2 == 1;
        let fill = bar % 8 == 7;
        b.pat(
            Inst::KickHard,
            bar,
            if chorus { "x.....x.x...x..." } else { "x.....x.x......." },
            1.0,
        );
        if fill {
            b.pat(Inst::Snare, bar, "....X..g........", 1.0);
            for (i, midi) in [57.0f32, 57.0, 52.0, 52.0, 47.0, 47.0, 43.0, 43.0].iter().enumerate() {
                b.play(
                    Inst::Tom,
                    b.bar(bar) + 2.0 + i as f64 * 0.25,
                    0.25,
                    *midi,
                    0.8,
                    Role::Drum,
                    0.3 - i as f32 * 0.08,
                );
            }
        } else {
            b.pat(Inst::Snare, bar, "....X..g.g..X...", 1.0);
        }
        if chorus {
            b.pat(Inst::Ride, bar, "x.x.x.x.x.x.x.x.", 0.9);
            if bar % 4 == 0 {
                b.drum(Inst::Crash, b.bar(bar), 1.0);
            }
        } else {
            b.pat(Inst::Hat, bar, "X.x.X.x.X.x.X.x.", 0.9);
        }
        b.line(
            Inst::PluckBass,
            bar,
            "x.x.x.x.x.x.x.x.",
            root as f32 - 12.0,
            0.9,
            0.9,
            Role::Bass,
        );
        let power = [root as f32, root as f32 + 7.0, root as f32 + 12.0];
        if chorus {
            for beat in [0.0, 1.5, 2.0, 3.5] {
                b.strike(Inst::Guitar, b.bar(bar) + beat, 1.4, &power, 0.8, 0.012, Role::Tune);
            }
            b.tune(Inst::Lead, bar, "x...x.x...x.x...", &keys, 76, 0.85, &mut place);
        } else {
            for beat in [0.0, 0.75, 1.5, 2.5, 3.0] {
                b.strike(Inst::Guitar, b.bar(bar) + beat, 0.3, &power, 0.7, 0.008, Role::Tune);
            }
        }
    }
    for (bar, name) in [(0, "verse"), (8, "chorus"), (16, "verse"), (24, "chorus")] {
        b.section(bar, name);
    }
    b.finish()
}

/// Hip-hop at 88, swung: a long tuned kick that is the bass as well, claps,
/// rolling hats, electric-piano chords.
fn hiphop() -> Track {
    let mut b = Band::new("hiphop", 20 * 4, 4, |_| 88.0);
    b.swing = 0.07;
    b.loose = 0.003;
    b.truth.key = (0, true);
    let chords = [(48, true), (44, false), (51, false), (46, false)];
    let keys = scale(3);
    let mut place = 5;
    for bar in 0..20 {
        let (root, minor) = chords[bar % 4];
        b.chord(b.bar(bar), 4.0, root, minor);
        let drums = !matches!(bar, 0 | 1 | 10 | 11);
        // (Down where a tuned kick sits: 35 to 65 Hz.)
        let low = (root - if root >= 50 { 24 } else { 12 }) as f32;
        if drums {
            let kicks: &[f64] = if bar % 2 == 0 {
                &[0.0, 2.0, 2.5]
            } else {
                &[0.0, 1.75, 2.5]
            };
            for &beat in kicks {
                let at = b.bar(bar) + beat;
                b.play(Inst::Kick808, at, 1.2, low, 1.0, Role::Drum, 0.0);
                let from = b.at(at);
                b.truth.bass.push((from, from + 0.6, low));
            }
            b.pat(Inst::Clap, bar, "....x.......x...", 1.0);
            b.pat(Inst::Snare, bar, "....o.......o...", 0.8);
            b.pat(Inst::Hat, bar, "xoxoxoxoxoxoxoxo", 0.9);
            if bar % 2 == 1 {
                // A roll: six to the last half beat.
                for i in 0..6 {
                    b.drum(Inst::Hat, b.bar(bar) + 3.5 + i as f64 / 12.0, 0.5 + 0.05 * i as f32);
                }
            }
        }
        let keys4: Vec<f32> = seventh(root + 12, minor).to_vec();
        b.strike(Inst::Piano, b.bar(bar), 1.4, &keys4, 0.7, 0.0, Role::Tune);
        b.strike(Inst::Piano, b.bar(bar) + 2.5, 1.2, &keys4, 0.6, 0.0, Role::Tune);
        if bar % 2 == 1 && bar > 2 {
            b.tune(Inst::Pluck, bar, "..x..x.x....x...", &keys, 72, 0.7, &mut place);
        }
    }
    for (bar, name) in [(0, "intro"), (2, "beat"), (10, "break"), (12, "beat")] {
        b.section(bar, name);
    }
    b.finish()
}

/// Drum and bass at 174: a two-step break, ghost snares, and a long low
/// bass that is all but a sine (no overtones to know it by).
fn dnb() -> Track {
    let mut b = Band::new("dnb", 40 * 4, 4, |_| 174.0);
    b.loose = 0.002;
    b.truth.key = (5, true);
    let chords = [(53, true), (49, false), (56, false), (51, false)];
    let keys = scale(8);
    let mut place = 6;
    for bar in 0..40 {
        let (root, minor) = chords[(bar / 2) % 4];
        b.chord(b.bar(bar), 4.0, root, minor);
        let part = match bar {
            0..=7 => 0,
            8..=23 => 1,
            24..=27 => 2,
            _ => 3,
        };
        let pad: Vec<f32> = triad(root + 12, minor).to_vec();
        b.strike(Inst::Pad, b.bar(bar), 4.0, &pad, 0.8, 0.0, Role::Back);
        if matches!(part, 1 | 3) {
            b.pat(Inst::KickHard, bar, "x.........x.....", 1.0);
            b.pat(Inst::Snare, bar, "....X..g.g..X..g", 1.0);
            b.pat(
                if part == 3 { Inst::Ride } else { Inst::Hat },
                bar,
                "x.x.x.x.x.x.x.x.",
                0.85,
            );
            if bar % 2 == 0 {
                b.play(Inst::SubBass, b.bar(bar), 7.5, bass_of(root), 1.0, Role::Bass, 0.0);
            }
        } else {
            b.pat(Inst::Hat, bar, "..x...x...x...x.", 0.8);
        }
        if part == 3 {
            b.tune(Inst::Pluck, bar, "x.x.x.x.x.x.x.x.", &keys, 72, 0.8, &mut place);
        } else if part == 2 {
            b.tune(Inst::Lead, bar, "x.......x...x...", &keys, 77, 0.8, &mut place);
        }
        if bar == 8 || bar == 28 {
            b.drum(Inst::Crash, b.bar(bar), 1.0);
        }
    }
    for (bar, name) in [(0, "intro"), (8, "break"), (24, "calm"), (28, "break")] {
        b.section(bar, name);
    }
    b.finish()
}

/// A waltz at 150: three to the bar, a plucked bass on the one with no
/// kick near it, chords on the two and three, a lead that wavers.
fn waltz() -> Track {
    let mut b = Band::new("waltz", 48 * 3, 3, |_| 150.0);
    b.loose = 0.004;
    b.truth.key = (7, false);
    let chords = [55, 55, 50, 50, 50, 50, 55, 55, 48, 48, 55, 55, 50, 50, 55, 55];
    let keys = scale(7);
    let mut place = 5;
    for bar in 0..48 {
        let root = chords[bar % 16];
        b.chord(b.bar(bar), 3.0, root, false);
        let low = (root - 12) as f32 - if bar % 2 == 1 { 5.0 } else { 0.0 };
        b.play(Inst::PluckBass, b.bar(bar), 0.9, low, 0.9, Role::Bass, 0.0);
        let hand: Vec<f32> = triad(root + 12, false).to_vec();
        for beat in [1.0, 2.0] {
            b.strike(Inst::Piano, b.bar(bar) + beat, 0.5, &hand, 0.6, 0.0, Role::Tune);
        }
        if bar >= 4 {
            let rhythm = ["x.....", "x...x.", "x.x.x.", "x....."][bar % 4];
            b.tune(Inst::Lead, bar, rhythm, &keys, 74, 0.85, &mut place);
        }
        // The last time round, a kit joins in: oom, pah, pah.
        if bar >= 32 {
            b.pat(Inst::Kick, bar, "x..", 0.8);
            b.pat(Inst::Hat, bar, ".xx", 0.8);
        }
    }
    for (bar, name) in [(0, "round"), (16, "round"), (32, "round with drums")] {
        b.section(bar, name);
    }
    b.finish()
}

/// A piano alone, played freely: the tempo breathes, and slows at the end.
/// No drums at all.
fn piano() -> Track {
    let bpm = |beat: usize| {
        let slowing = ((beat as f64 - 56.0) / 8.0).clamp(0.0, 1.0);
        72.0 * (1.0 + 0.07 * (beat as f64 / 4.5).sin()) * (1.0 - 0.3 * slowing)
    };
    let mut b = Band::new("piano", 16 * 4, 4, bpm);
    b.loose = 0.008;
    b.truth.key = (0, false);
    let chords = [
        (48, false),
        (45, true),
        (41, false),
        (43, false),
        (48, false),
        (40, true),
        (41, false),
        (43, false),
    ];
    let keys = scale(0);
    let mut place = 5;
    for bar in 0..16 {
        let (root, minor) = chords[bar % 8];
        b.chord(b.bar(bar), 4.0, root, minor);
        let t = triad(root, minor);
        // The left hand rolls the chord in eighths, softly (notes of the
        // tune's that need not be heard); its lowest note is the bass.
        let roll = [t[0] - 12.0, t[2] - 12.0, t[0], t[1], t[2], t[1], t[0], t[2] - 12.0];
        for (i, &midi) in roll.iter().enumerate() {
            let (role, vel) = if i == 0 { (Role::Bass, 0.7) } else { (Role::Tune, 0.35) };
            b.play(Inst::Piano, b.bar(bar) + i as f64 * 0.5, 0.9, midi, vel, role, -0.2);
        }
        let rhythm = [
            "x...x...x.x.x...",
            "x.....x.x...x...",
            "x...x.x.x...x.x.",
            "x.......x.......",
        ][bar % 4];
        b.tune(Inst::Piano, bar, rhythm, &keys, 72, 0.8, &mut place);
    }
    b.section(0, "piece");
    b.finish()
}

/// No beat at all: slow pads and a voice holding long wavering notes.
fn ambient() -> Track {
    let mut b = Band::new("ambient", 60, 4, |_| 60.0);
    b.truth.beats.clear();
    b.truth.downbeats.clear();
    b.truth.key = (9, true);
    let chords = [
        (57, true),
        (53, false),
        (48, false),
        (55, false),
        (57, true),
        (52, true),
        (53, false),
        (55, false),
    ];
    let notes = [69.0f32, 72.0, 76.0, 74.0, 72.0, 71.0, 69.0, 67.0, 69.0, 72.0, 71.0];
    for (i, &(root, minor)) in chords.iter().enumerate() {
        let beat = i as f64 * 7.5;
        b.chord(beat, 7.5, root, minor);
        let pad: Vec<f32> = seventh(root, minor).to_vec();
        b.strike(Inst::Pad, beat, 7.3, &pad, 0.9, 0.0, Role::Back);
        b.play(Inst::Pad, beat, 7.3, (root - 24) as f32, 0.9, Role::Back, 0.0);
    }
    for (i, &midi) in notes.iter().enumerate() {
        let beat = 2.0 + i as f64 * 5.1;
        let from = b.at(beat);
        b.play(Inst::Voice, beat, 4.2, midi, 0.9, Role::Tune, 0.0);
        b.truth.lead.push((from, b.at(beat + 4.2), midi));
    }
    b.section(0, "drift");
    b.finish()
}

/// Funk at 104: sixteenths everywhere, ghost notes, a slapped bass, muted
/// guitar, brass stabs off the beat.
fn funk() -> Track {
    let mut b = Band::new("funk", 24 * 4, 4, |_| 104.0);
    b.loose = 0.003;
    b.swing = 0.02;
    b.truth.key = (4, true);
    let chords = [40, 40, 45, 40];
    for bar in 0..24 {
        let root = chords[bar % 4];
        b.chord(b.bar(bar), 4.0, root, false);
        b.pat(
            Inst::KickHard,
            bar,
            if bar % 2 == 0 {
                "x..x..x...x..x.."
            } else {
                "x..x......x.x..."
            },
            1.0,
        );
        b.pat(Inst::Snare, bar, "....X..g.g..X..g", 1.0);
        b.pat(
            Inst::Hat,
            bar,
            if bar % 2 == 0 {
                "xoxoxoxoxoxoxoxo"
            } else {
                "xoxoxoxoxoxoxo.o"
            },
            0.9,
        );
        if bar % 2 == 1 {
            b.pat(Inst::OpenHat, bar, "..............x.", 0.9);
        }
        b.line(
            Inst::PluckBass,
            bar,
            "x..8.x7...x.8.x5",
            root as f32,
            1.0,
            0.6,
            Role::Bass,
        );
        // A ninth chord's top three notes, choked.
        let chick = [root as f32 + 28.0, root as f32 + 34.0, root as f32 + 38.0];
        for step in [2, 4, 7, 9, 12, 14] {
            b.strike(
                Inst::CleanGuitar,
                b.bar(bar) + step as f64 * 0.25,
                0.1,
                &chick,
                0.6,
                0.004,
                Role::Tune,
            );
        }
        if bar % 4 >= 2 {
            let brass = [
                root as f32 + 24.0,
                root as f32 + 28.0,
                root as f32 + 31.0,
                root as f32 + 34.0,
            ];
            for step in [0, 3, 11] {
                b.strike(
                    Inst::Stab,
                    b.bar(bar) + step as f64 * 0.25,
                    0.2,
                    &brass,
                    0.9,
                    0.0,
                    Role::Tune,
                );
            }
        }
    }
    b.section(0, "groove");
    b.finish()
}

/// A shuffle at 96: twelve bars of blues, a ride in triplets, a walking
/// bass, an organ, a guitar's licks.
fn shuffle() -> Track {
    let mut b = Band::new("shuffle", 24 * 4, 4, |_| 96.0);
    b.shuffle = 1.0 / 6.0;
    b.loose = 0.005;
    b.truth.key = (9, false);
    let chords = [45, 45, 45, 45, 50, 50, 45, 45, 52, 50, 45, 52];
    let blues = [9, 0, 2, 3, 4, 7];
    let mut place = 4;
    for bar in 0..24 {
        let root = chords[bar % 12];
        b.chord(b.bar(bar), 4.0, root, false);
        b.pat(Inst::Ride, bar, "x.xxx.xx", 0.9);
        b.pat(Inst::Kick, bar, "x...x...", 0.9);
        b.pat(Inst::Snare, bar, "..x...x.", 0.9);
        for (beat, up) in [0.0f32, 4.0, 7.0, 9.0].iter().enumerate() {
            b.play(
                Inst::PluckBass,
                b.bar(bar) + beat as f64,
                0.9,
                (root - 12) as f32 + up,
                0.85,
                Role::Bass,
                0.0,
            );
        }
        let organ = [root as f32 + 12.0, root as f32 + 16.0, root as f32 + 22.0];
        b.strike(Inst::Organ, b.bar(bar), 3.8, &organ, 0.7, 0.0, Role::Back);
        if bar % 4 >= 2 {
            b.tune(Inst::CleanGuitar, bar, "x.xx..x.x...", &blues, 69, 0.9, &mut place);
        }
    }
    b.section(0, "chorus");
    b.section(12, "chorus");
    b.finish()
}

/// Dance music at 128 with its whole shape: an intro, a verse, a build-up
/// and a drop, a breakdown with a voice, and the build-up and drop again.
fn edm() -> Track {
    let mut b = Band::new("edm", 68 * 4, 4, |_| 128.0);
    b.pump = 0.75;
    b.loose = 0.001;
    b.truth.key = (5, true);
    let chords = [(53, true), (49, false), (56, false), (51, false)];
    let keys = scale(8);
    let (mut place, mut sung) = (6, 5);
    // Intro 8, verse 8, build 4, drop 16, break 8, build 4, drop 16, outro 4.
    let part = |bar: usize| match bar {
        0..=7 => "intro",
        8..=15 => "verse",
        16..=19 | 44..=47 => "build",
        20..=35 | 48..=63 => "drop",
        36..=43 => "break",
        _ => "outro",
    };
    for bar in 0..68 {
        let (root, minor) = chords[bar % 4];
        b.chord(b.bar(bar), 4.0, root, minor);
        let part = part(bar);
        let pad: Vec<f32> = seventh(root, minor).to_vec();
        match part {
            "intro" | "outro" => {
                b.strike(Inst::Pad, b.bar(bar), 4.0, &pad, 0.6, 0.0, Role::Back);
                b.pat(Inst::Kick, bar, "x...x...x...x...", 0.9);
                b.pat(Inst::Hat, bar, "..x...x...x...x.", 0.8);
            }
            "verse" => {
                b.strike(Inst::Pad, b.bar(bar), 4.0, &pad, 0.7, 0.0, Role::Back);
                b.pat(Inst::Kick, bar, "x...x...x...x...", 1.0);
                b.pat(Inst::Clap, bar, "....x.......x...", 0.9);
                b.pat(Inst::Hat, bar, "..x...x...x...x.", 0.9);
                b.line(
                    Inst::SynthBass,
                    bar,
                    "..x...x...x...x.",
                    bass_of(root),
                    0.9,
                    0.8,
                    Role::Bass,
                );
                b.tune(Inst::Pluck, bar, "x..x..x...x..x..", &keys, 68, 0.8, &mut place);
            }
            "build" => {
                b.strike(Inst::Pad, b.bar(bar), 4.0, &pad, 0.9, 0.0, Role::Back);
                b.tune(Inst::Pluck, bar, "x.x.x.x.x.x.x.x.", &keys, 72, 0.8, &mut place);
            }
            "drop" => {
                b.strike(Inst::Pad, b.bar(bar), 4.0, &pad, 1.0, 0.0, Role::Back);
                b.pat(Inst::Kick, bar, "x...x...x...x...", 1.0);
                b.pat(Inst::Clap, bar, "....x.......x...", 1.0);
                b.pat(Inst::Hat, bar, "o.x.o.xoo.x.o.x.", 1.0);
                b.pat(Inst::OpenHat, bar, "..x...x...x...x.", 0.6);
                b.line(
                    Inst::SynthBass,
                    bar,
                    "..x..x.x..x..x.x",
                    bass_of(root),
                    1.0,
                    0.8,
                    Role::Bass,
                );
                // The drop's tune is the same each time it comes round.
                let hook = [0.0f32, 3.0, 7.0, 3.0, 10.0, 7.0, 3.0, 0.0];
                for (i, up) in hook.iter().enumerate() {
                    let beat = b.bar(bar) + i as f64 * 0.5;
                    let midi = 77.0 + up + if bar % 2 == 1 && i >= 6 { 12.0 } else { 0.0 };
                    let from = b.at(beat);
                    b.play(Inst::Lead, beat, 0.45, midi, 0.85, Role::Tune, 0.1);
                    b.truth.lead.push((from, b.at(beat + 0.45), midi));
                }
            }
            _ => {
                b.strike(Inst::Pad, b.bar(bar), 4.0, &pad, 0.9, 0.0, Role::Back);
                b.tune(Inst::Voice, bar, "x.......x...x...", &keys, 65, 0.9, &mut sung);
            }
        }
        if matches!(bar, 20 | 48) {
            b.drum(Inst::Crash, b.bar(bar), 1.0);
        }
    }
    let mut last = "";
    for bar in 0..68 {
        if part(bar) != last {
            last = part(bar);
            b.section(bar, last);
        }
    }
    b.build(16, 20);
    b.build(44, 48);
    b.finish()
}

/// A song that changes its tempo outright: 100, then 132.
fn change() -> Track {
    let mut b = Band::new("change", 28 * 4, 4, |beat| if beat < 48 { 100.0 } else { 132.0 });
    b.loose = 0.003;
    b.truth.key = (2, false);
    let chords = [(50, false), (47, true), (43, false), (45, false)];
    for bar in 0..28 {
        let (root, minor) = chords[bar % 4];
        b.chord(b.bar(bar), 4.0, root, minor);
        b.pat(Inst::Kick, bar, "x.......x.x.....", 1.0);
        b.pat(Inst::Snare, bar, "....x.......x...", 1.0);
        b.pat(Inst::Hat, bar, "x.x.x.x.x.x.x.x.", 0.9);
        b.line(
            Inst::PluckBass,
            bar,
            "x.....x.x.....x.",
            (root - 12) as f32,
            0.9,
            0.9,
            Role::Bass,
        );
        let hand: Vec<f32> = triad(root + 12, minor).to_vec();
        for beat in [0.0, 1.5, 2.5] {
            b.strike(Inst::Piano, b.bar(bar) + beat, 0.8, &hand, 0.7, 0.0, Role::Tune);
        }
    }
    b.section(0, "slow");
    b.section(12, "fast");
    b.finish()
}

/// Pop at 116 with a singer: a voice that scoops and wavers over strummed
/// guitar, bass and a plain kit; verse and chorus, twice.
fn pop() -> Track {
    let mut b = Band::new("pop", 32 * 4, 4, |_| 116.0);
    b.loose = 0.004;
    b.truth.key = (0, false);
    let chords = [(48, false), (43, false), (45, true), (41, false)];
    let keys = scale(0);
    let mut place = 5;
    for bar in 0..32 {
        let (root, minor) = chords[bar % 4];
        b.chord(b.bar(bar), 4.0, root, minor);
        let chorus = (bar / 8) % 2 == 1;
        b.pat(
            Inst::Kick,
            bar,
            if chorus { "x.....x.x.x....." } else { "x.......x.x....." },
            1.0,
        );
        // (A stick across the rim in the verse, the snare in the chorus.)
        b.pat(
            if chorus { Inst::Snare } else { Inst::Rim },
            bar,
            "....x.......x...",
            1.0,
        );
        b.pat(
            Inst::Hat,
            bar,
            if chorus { "x.x.x.x.x.x.x.x." } else { "x...x...x...x..." },
            0.9,
        );
        b.line(
            Inst::PluckBass,
            bar,
            "x.....x.x.......",
            (root - 12) as f32,
            0.9,
            0.9,
            Role::Bass,
        );
        let strum: Vec<f32> = [0.0, 7.0, 12.0, 16.0, 19.0]
            .iter()
            .map(|up| root as f32 + up - if minor && *up == 16.0 { 1.0 } else { 0.0 })
            .collect();
        for beat in [0.0, 1.0, 1.5, 2.5, 3.0, 3.5] {
            b.strike(
                Inst::CleanGuitar,
                b.bar(bar) + beat,
                0.45,
                &strum,
                0.6,
                0.015,
                Role::Tune,
            );
        }
        if chorus {
            let pad: Vec<f32> = triad(root + 12, minor).to_vec();
            b.strike(Inst::Pad, b.bar(bar), 4.0, &pad, 0.8, 0.0, Role::Back);
            if bar % 8 == 0 {
                b.drum(Inst::Crash, b.bar(bar), 1.0);
            }
            b.tune(Inst::Voice, bar, "x...x...x.x.....", &keys, 67, 0.95, &mut place);
        } else if bar % 2 == 0 {
            b.tune(Inst::Voice, bar, "..x.x...x.......", &keys, 64, 0.9, &mut place);
        }
    }
    for (bar, name) in [(0, "verse"), (8, "chorus"), (16, "verse"), (24, "chorus")] {
        b.section(bar, name);
    }
    b.finish()
}

/// A ballad in 12/8 at 84: a kick on one and three, a snare on two and
/// four, and three eighths to each beat, on the hats and in the piano's
/// broken chords.
fn ballad() -> Track {
    let mut b = Band::new("ballad", 8 * 4, 4, |_| 84.0);
    b.loose = 0.005;
    b.truth.key = (9, true);
    let chords = [(45, true), (41, false), (48, false), (43, false)];
    for bar in 0..8 {
        let (root, minor) = chords[bar % 4];
        b.chord(b.bar(bar), 4.0, root, minor);
        b.pat(Inst::Kick, bar, "x.....x.....", 1.0);
        b.pat(Inst::Snare, bar, "...x.....x..", 1.0);
        b.pat(Inst::Hat, bar, "xxxxxxxxxxxx", 0.8);
        let (low, hand) = ((root - 12) as f32, triad(root + 12, minor));
        b.line(Inst::PluckBass, bar, "x.....x.....", low, 1.0, 5.0, Role::Bass);
        for beat in 0..4 {
            let from = b.bar(bar) + beat as f64;
            b.strike(Inst::Piano, from, 0.33, &hand, 0.5, 1.0 / 3.0, Role::Tune);
        }
    }
    b.section(0, "verse");
    b.finish()
}

/// Fast rock in fours at 146, the kick on one and three and the snare on
/// two and four, under a riff on every third eighth.
fn riff() -> Track {
    let mut b = Band::new("riff", 12 * 4, 4, |_| 146.0);
    b.loose = 0.003;
    b.truth.key = (4, true);
    let chords = [(40, true), (48, false), (43, false), (50, false)];
    for bar in 0..12 {
        let (root, minor) = chords[(bar / 2) % 4];
        b.chord(b.bar(bar), 4.0, root, minor);
        b.pat(Inst::KickHard, bar, "x...x...", 1.0);
        b.pat(Inst::Snare, bar, "..x...x.", 0.8);
        b.pat(Inst::Ride, bar, "xxxxxxxx", 0.9);
        let low = root as f32;
        for eighth in (0..8).filter(|eighth| (8 * bar + eighth) % 3 == 0) {
            let from = b.bar(bar) + 0.5 * eighth as f64;
            b.play(Inst::PluckBass, from, 1.2, low, 1.0, Role::Bass, 0.0);
            let power = [low + 12.0, low + 19.0, low + 24.0];
            b.strike(Inst::Guitar, from, 1.0, &power, 0.8, 0.006, Role::Tune);
        }
    }
    b.section(0, "verse");
    b.finish()
}

/// House at 128, the kick on every beat and the snare on two and four,
/// under a stab and a bass note on every third sixteenth.
fn stabs() -> Track {
    let mut b = Band::new("stabs", 12 * 4, 4, |_| 128.0);
    b.loose = 0.002;
    b.truth.key = (4, true);
    let chords = [(40, true), (48, false), (43, false), (50, false)];
    for bar in 0..12 {
        let (root, minor) = chords[(bar / 2) % 4];
        b.chord(b.bar(bar), 4.0, root, minor);
        b.pat(Inst::Kick, bar, "x...x...x...x...", 1.0);
        b.pat(Inst::Snare, bar, "....x.......x...", 0.9);
        b.pat(Inst::Hat, bar, "xoxoxoxoxoxoxoxo", 1.2);
        let hand = seventh(root + 24, minor);
        for sixteenth in (0..16).filter(|sixteenth| (16 * bar + sixteenth) % 3 == 0) {
            let from = b.bar(bar) + 0.25 * sixteenth as f64;
            b.play(Inst::SynthBass, from, 0.6, root as f32, 1.0, Role::Bass, 0.0);
            b.strike(Inst::Stab, from, 0.3, &hand, 1.0, 0.0, Role::Tune);
        }
    }
    b.section(0, "groove");
    b.finish()
}

/// The names of the band's songs. (Not those of the ballad, the riff and
/// the stabs, which are there for a test of the survey: what is scored on
/// the band is scored on these.)
pub const SONGS: [&str; 12] = [
    "house", "rock", "hiphop", "dnb", "waltz", "piano", "ambient", "funk", "shuffle", "edm", "change", "pop",
];

/// One of the band's songs, by name.
pub fn song(name: &str) -> Track {
    match name {
        "house" => house(),
        "rock" => rock(),
        "hiphop" => hiphop(),
        "dnb" => dnb(),
        "waltz" => waltz(),
        "piano" => piano(),
        "ambient" => ambient(),
        "funk" => funk(),
        "shuffle" => shuffle(),
        "edm" => edm(),
        "change" => change(),
        "pop" => pop(),
        "ballad" => ballad(),
        "riff" => riff(),
        "stabs" => stabs(),
        other => panic!("the band has no song called {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every song is sound, as long as it says, and written the same way
    /// each time it is asked for.
    #[test]
    fn the_band_plays_its_songs() {
        for name in ["waltz", "funk"] {
            let track = song(name);
            let t = &track.truth;
            assert_eq!(track.audio.len(), (t.seconds * SR as f64) as usize * 2);
            let peak = track.audio.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!((peak - 0.8).abs() < 1e-3, "{name} peaks at {peak}");
            assert!(track.audio.iter().all(|x| x.is_finite()));
            assert!(!t.beats.is_empty() && !t.tune.is_empty() && !t.bass.is_empty());
            assert!(t.downbeats.len() * t.meter >= t.beats.len());
            assert!(t.chords.windows(2).all(|c| c[0].0 < c[1].0));
            let again = song(name);
            assert!(
                track.audio == again.audio,
                "{name} came out differently the second time"
            );
        }
        // A waltz is in three, and has no kick until its last round.
        let waltz = song("waltz").truth;
        assert_eq!(waltz.meter, 3);
        assert!(waltz.kicks.iter().all(|k| k.0 > 38.0));
    }
}
