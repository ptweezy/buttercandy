//! Drum kits made up at random, and music made up around them: what the
//! drum net (drums.rs) is taught on, by train.rs.
//!
//! No two kits are alike. Each drum is put together from what a drum is
//! made of (a skin's few tones falling in pitch, a burst of noise through
//! a filter, a click) with every measure of it drawn afresh: from a dull
//! thud of a kick to a long tuned boom, from a tight dry snare to a wash
//! of wires, from a tick of a hat to an open sizzle. The patterns come
//! from every kind of music, played tight or loose, and the kit plays
//! alone, or in a made-up song of the band's instruments (band.rs) that is
//! sometimes far louder than it; some pieces have no drums at all. The net
//! never hears a real recording: those are kept to check it by (real.rs).

use std::f32::consts::TAU;
use std::sync::OnceLock;

use super::band::{Inst, Lp, Note, RATE, Reson, Rng, Room, SR, coef, hz_of, level, sound};
use super::demo::DemoSynth;

/// A made-up piece: its sound (48 kHz stereo, interleaved) and what was
/// struck in it.
pub struct Clip {
    /// What it is: drums alone, drums in music, or music alone.
    pub kind: &'static str,
    pub audio: Vec<f32>,
    /// The kick's hits, the snare's (and claps) and the hats' (and rides):
    /// when, and how hard.
    pub hits: [Vec<(f64, f32)>; 3],
    /// Moments at which that drum may be heard or not, and neither is a
    /// mistake: a tom is no kick but near enough to one, a crash is no hat.
    pub unsure: [Vec<f64>; 3],
}

fn range(rng: &mut Rng, lo: f32, hi: f32) -> f32 {
    lo + (hi - lo) * rng.unit()
}

/// The same, with as much chance of each octave (or doubling) of the range.
fn spread(rng: &mut Rng, lo: f32, hi: f32) -> f32 {
    lo * (hi / lo).powf(rng.unit())
}

fn chance(rng: &mut Rng, p: f32) -> bool {
    rng.unit() < p
}

fn secs(s: f32) -> usize {
    (s * SR) as usize
}

/// A lowpass with a knee (the cookbook biquad): four in a row leave next
/// to nothing an octave over `hz`.
#[derive(Default, Clone, Copy)]
struct Cut {
    b: [f32; 3],
    a: [f32; 2],
    x: [f32; 2],
    y: [f32; 2],
}

impl Cut {
    fn new(hz: f32) -> Self {
        let w = TAU * hz.min(SR * 0.45) / SR;
        let alpha = w.sin() / (2.0 * 0.707);
        let (cos, a0) = (w.cos(), 1.0 + alpha);
        Self {
            b: [(1.0 - cos) / 2.0 / a0, (1.0 - cos) / a0, (1.0 - cos) / 2.0 / a0],
            a: [-2.0 * cos / a0, (1.0 - alpha) / a0],
            ..Self::default()
        }
    }

    /// Not a cut at all but a band made louder or quieter (by `db`)
    /// around `hz`: what a microphone's place, or a mixing desk, does to
    /// a drum.
    fn peak(hz: f32, db: f32, q: f32) -> Self {
        let w = TAU * hz.min(SR * 0.45) / SR;
        let amp = 10f32.powf(db / 40.0);
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha / amp;
        Self {
            b: [(1.0 + alpha * amp) / a0, -2.0 * w.cos() / a0, (1.0 - alpha * amp) / a0],
            a: [-2.0 * w.cos() / a0, (1.0 - alpha / amp) / a0],
            ..Self::default()
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1]
            - self.a[0] * self.y[0]
            - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

// ---- the drums -----------------------------------------------------------------

struct Kick {
    /// The pitch it falls to, the pitch it starts at, and how fast it falls.
    end: f32,
    from: f32,
    sweep: f32,
    decay: f32,
    drive: f32,
    /// The beater's click: how loud, a band of noise where, how wide, how
    /// long.
    click: f32,
    click_hz: f32,
    click_q: f32,
    click_len: f32,
    /// How much of the click is plain noise, from the bottom to the very
    /// top (a drum machine's tick), and not that band of it.
    click_plain: f32,
    /// The shell's own tone: how loud, and how far above the skin's.
    shell: f32,
    ratio: f32,
    /// The thud of the air moved: low noise, how loud, under which pitch,
    /// how long.
    thud: f32,
    thud_hz: f32,
    thud_len: f32,
    attack: f32,
}

impl Kick {
    fn new(rng: &mut Rng, machine: bool) -> Self {
        let end = if machine {
            spread(rng, 36.0, 75.0)
        } else {
            spread(rng, 45.0, 105.0)
        };
        Self {
            end,
            // (A drum machine's kick swoops down to its pitch; a real one
            // is all but there from the first.)
            from: end
                * if machine {
                    range(rng, 1.5, 5.0)
                } else {
                    range(rng, 1.0, 2.2)
                },
            sweep: if machine {
                spread(rng, 0.004, 0.03)
            } else {
                spread(rng, 0.008, 0.04)
            },
            decay: if machine {
                spread(rng, 0.08, 0.7)
            } else {
                spread(rng, 0.04, 0.25)
            },
            drive: range(rng, 0.8, 4.0),
            click: if chance(rng, 0.15) { 0.0 } else { spread(rng, 0.03, 0.6) },
            click_hz: spread(rng, 1000.0, 5000.0),
            click_q: spread(rng, 0.5, 2.5),
            click_len: spread(rng, 0.002, 0.01),
            click_plain: if chance(rng, 0.65) { 0.0 } else { range(rng, 0.3, 1.0) },
            shell: if chance(rng, 0.4) { 0.0 } else { range(rng, 0.05, 0.5) },
            ratio: range(rng, 1.4, 2.4),
            thud: match machine {
                true if chance(rng, 0.6) => 0.0,
                true => range(rng, 0.1, 0.5),
                false => range(rng, 0.2, 1.0),
            },
            thud_hz: spread(rng, 90.0, 400.0),
            thud_len: spread(rng, 0.01, 0.04),
            attack: spread(rng, 0.0002, 0.002),
        }
    }

    fn play(&self, rng: &mut Rng, vel: f32, out: &mut Vec<f32>) {
        let (mut phase, mut shell) = (0.0f32, 0.0f32);
        let (mut l1, mut l2) = (Lp::default(), Lp::default());
        let mut beater = Reson::default();
        beater.tune(self.click_hz, self.click_q);
        let thud_a = coef(self.thud_hz);
        let level = self.drive.tanh();
        // (Struck harder, the beater clicks louder still.)
        let click = self.click * (0.4 + 0.6 * vel);
        for i in 0..secs((self.decay * 6.0).min(1.5)) {
            let t = i as f32 / SR;
            let hz = self.end + (self.from - self.end) * (-t / self.sweep).exp();
            phase += hz / SR;
            shell += hz * self.ratio / SR;
            let body = (TAU * phase).sin() * (-t / self.decay).exp()
                + (TAU * shell).sin() * (-t / (self.decay * 0.35)).exp() * self.shell;
            let nz = rng.noise();
            let tick = (beater.run(nz) * 2.0 * (1.0 - self.click_plain) + nz * 0.5 * self.click_plain)
                * (-t / self.click_len).exp()
                * click;
            let thud = l2.run(l1.run(nz, thud_a), thud_a) * (-t / self.thud_len).exp() * self.thud * 7.0;
            out.push(((body * self.drive).tanh() / level + tick + thud) * (t / self.attack).min(1.0) * vel);
        }
    }
}

struct Snare {
    /// The skin's tones: pitch, loudness, and how long each rings.
    tones: Vec<(f32, f32, f32)>,
    /// How far the pitch starts above where it settles.
    bend: f32,
    body: f32,
    /// The wires: the band of noise they make (it tails off gently either
    /// side), how long it lasts, how loud, and how long it takes to come in.
    wires_lo: f32,
    wires_hi: f32,
    hiss: f32,
    wires: f32,
    wires_in: f32,
    snap: f32,
}

impl Snare {
    fn new(rng: &mut Rng, machine: bool) -> Self {
        let f0 = spread(rng, 140.0, 290.0);
        let ring = spread(rng, 0.03, 0.2);
        let count = 2 + rng.below(3);
        // (The tones of a round skin are not whole multiples of its lowest.)
        let ratios = [1.0, 1.59, 2.14, 2.65];
        let tones = (0..count)
            .map(|k| {
                let hz = f0 * ratios[k] * range(rng, 0.95, 1.05);
                let amp = if k == 0 { 1.0 } else { range(rng, 0.2, 0.9) };
                (hz, amp, ring * range(rng, 0.5, 1.0))
            })
            .collect();
        Self {
            tones,
            bend: range(rng, 0.0, if machine { 0.6 } else { 0.25 }),
            body: if chance(rng, 0.08) { 0.0 } else { spread(rng, 0.4, 1.3) },
            wires_lo: spread(rng, 150.0, 1800.0),
            wires_hi: spread(rng, 2500.0, 14_000.0),
            hiss: spread(rng, 0.05, 0.3),
            wires: spread(rng, 0.4, 1.8),
            wires_in: range(rng, 0.0, 0.004),
            snap: range(rng, 0.0, 0.6),
        }
    }

    fn play(&self, rng: &mut Rng, vel: f32, out: &mut Vec<f32>) {
        let mut phases = [0.0f32; 4];
        let (mut lp, mut hp) = (Lp::default(), Lp::default());
        let (lo, hi) = (coef(self.wires_lo), coef(self.wires_hi));
        let longest = self.tones.iter().map(|t| t.2).fold(self.hiss, f32::max);
        // (Struck softly, a snare is more skin than wires.)
        let wires = self.wires * (0.35 + 0.65 * vel);
        for i in 0..secs((longest * 5.0).min(1.2)) {
            let t = i as f32 / SR;
            let bend = 1.0 + self.bend * (-t / 0.015).exp();
            let mut body = 0.0;
            for (phase, (hz, amp, ring)) in phases.iter_mut().zip(&self.tones) {
                *phase += hz * bend / SR;
                body += (TAU * *phase).sin() * amp * (-t / ring).exp();
            }
            let nz = rng.noise();
            let band = lp.run(nz, hi);
            let band = band - hp.run(band, lo);
            let come_in = if self.wires_in > 0.0 {
                (t / self.wires_in).min(1.0)
            } else {
                1.0
            };
            let snap = nz * (-t / 0.0015).exp() * self.snap;
            out.push((body * self.body * 0.7 + band * wires * 1.5 * come_in * (-t / self.hiss).exp() + snap) * vel);
        }
    }
}

struct Clap {
    hz: f32,
    q: f32,
    hands: usize,
    gap: f32,
    burst: f32,
    tail: f32,
    under: f32,
}

impl Clap {
    fn new(rng: &mut Rng) -> Self {
        Self {
            hz: spread(rng, 750.0, 2800.0),
            q: spread(rng, 0.7, 3.0),
            hands: 2 + rng.below(3),
            gap: range(rng, 0.007, 0.015),
            burst: range(rng, 0.003, 0.009),
            tail: spread(rng, 0.035, 0.24),
            under: spread(rng, 400.0, 1300.0),
        }
    }

    fn play(&self, rng: &mut Rng, vel: f32, out: &mut Vec<f32>) {
        let mut band = Reson::default();
        band.tune(self.hz, self.q);
        let mut hp = Lp::default();
        let under = coef(self.under);
        let last = (self.hands - 1) as f32 * self.gap;
        for i in 0..secs((last + self.tail * 5.0).min(1.0)) {
            let t = i as f32 / SR;
            let bursts: f32 = (0..self.hands)
                .map(|h| h as f32 * self.gap)
                .map(|at| if t >= at { (-(t - at) / self.burst).exp() } else { 0.0 })
                .sum();
            let tail = if t >= last {
                (-(t - last) / self.tail).exp()
            } else {
                0.0
            };
            let nz = rng.noise();
            let x = band.run(nz) * 2.5 + (nz - hp.run(nz, under)) * 0.25;
            out.push(x * (bursts * 0.6 + tail * 0.7) * vel);
        }
    }
}

/// A cymbal of any kind: a hi-hat (closed, open or pedaled), a ride, a
/// crash, a shaker.
#[derive(Clone)]
struct Cymbal {
    /// Less and less under `cut`, less still under `under`, and little
    /// over `top`; `metal` of it is the clang of square waves (`tune`
    /// times a drum machine's), the rest noise.
    cut: f32,
    under: f32,
    top: f32,
    metal: f32,
    tune: f32,
    /// A ringing band of it: where, how sharp, how loud.
    peak: f32,
    peak_q: f32,
    peak_mix: f32,
    decay: f32,
    attack: f32,
    /// A ride's bell: tones, how loud, how long.
    bell: Vec<(f32, f32)>,
    bell_decay: f32,
}

impl Cymbal {
    fn hat(rng: &mut Rng) -> Self {
        Self {
            cut: spread(rng, 1500.0, 9000.0),
            under: spread(rng, 200.0, 2500.0),
            top: spread(rng, 9000.0, 22_000.0),
            metal: if chance(rng, 0.35) { 0.0 } else { range(rng, 0.1, 0.65) },
            tune: range(rng, 4.0, 11.0),
            peak: spread(rng, 4500.0, 13_000.0),
            peak_q: spread(rng, 1.5, 9.0),
            peak_mix: if chance(rng, 0.4) { 0.0 } else { range(rng, 0.1, 0.7) },
            decay: spread(rng, 0.008, 0.075),
            attack: spread(rng, 0.0001, 0.0012),
            bell: Vec::new(),
            bell_decay: 0.0,
        }
    }

    /// The same hat, let ring; and with the foot.
    fn open(&self, rng: &mut Rng) -> Self {
        Self {
            decay: spread(rng, 0.14, 0.75),
            ..self.clone()
        }
    }

    fn pedal(&self, rng: &mut Rng) -> Self {
        Self {
            decay: spread(rng, 0.012, 0.05),
            attack: spread(rng, 0.001, 0.005),
            ..self.clone()
        }
    }

    fn ride(rng: &mut Rng) -> Self {
        let bell = (0..rng.below(5))
            .map(|_| (spread(rng, 380.0, 5500.0), range(rng, 0.02, 0.2)))
            .collect();
        Self {
            cut: spread(rng, 1200.0, 6500.0),
            decay: spread(rng, 0.2, 1.1),
            attack: spread(rng, 0.0002, 0.002),
            bell,
            bell_decay: spread(rng, 0.2, 1.0),
            ..Self::hat(rng)
        }
    }

    fn crash(rng: &mut Rng) -> Self {
        Self {
            cut: spread(rng, 300.0, 3000.0),
            under: spread(rng, 100.0, 600.0),
            decay: spread(rng, 0.5, 2.2),
            attack: spread(rng, 0.001, 0.012),
            ..Self::hat(rng)
        }
    }

    fn shaker(rng: &mut Rng) -> Self {
        Self {
            cut: spread(rng, 3500.0, 9000.0),
            metal: 0.0,
            decay: spread(rng, 0.02, 0.09),
            attack: spread(rng, 0.006, 0.03),
            ..Self::hat(rng)
        }
    }

    fn play(&self, rng: &mut Rng, vel: f32, out: &mut Vec<f32>) {
        const SQUARES: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
        let mut phases = [0.0f32; 6];
        let mut bells = [0.0f32; 4];
        let (mut h1, mut h2, mut lp) = (Lp::default(), Lp::default(), Lp::default());
        let mut ring = Reson::default();
        ring.tune(self.peak, self.peak_q);
        let (cut, under, top) = (coef(self.cut), coef(self.under), coef(self.top));
        let longest = self.decay.max(self.bell_decay);
        for i in 0..secs((longest * 5.0 + self.attack).min(4.0)) {
            let t = i as f32 / SR;
            let mut x = rng.noise() * (1.0 - self.metal);
            if self.metal > 0.0 {
                let mut squares = 0.0;
                for (p, f) in phases.iter_mut().zip(SQUARES) {
                    *p = (*p + f * self.tune / SR).fract();
                    squares += if *p < 0.5 { 1.0 } else { -1.0 };
                }
                x += squares / 6.0 * self.metal;
            }
            let y = x - h1.run(x, cut);
            let y = y - h2.run(y, under);
            let y = lp.run(y, top) + ring.run(x) * self.peak_mix * 2.0;
            let mut bell = 0.0;
            for (phase, (hz, amp)) in bells.iter_mut().zip(&self.bell) {
                *phase += hz / SR;
                bell += (TAU * *phase).sin() * amp;
            }
            let come_in = (t / self.attack).min(1.0);
            out.push((y * (-t / self.decay).exp() + bell * (-t / self.bell_decay.max(0.01)).exp()) * come_in * vel);
        }
    }
}

struct Tom {
    hz: f32,
    bend: f32,
    decay: f32,
    skin: f32,
}

impl Tom {
    fn new(rng: &mut Rng, hz: f32) -> Self {
        Self {
            hz,
            bend: range(rng, 0.1, 0.8),
            decay: spread(rng, 0.09, 0.45),
            skin: range(rng, 0.02, 0.3),
        }
    }

    fn play(&self, rng: &mut Rng, vel: f32, out: &mut Vec<f32>) {
        let mut phase = 0.0f32;
        let mut lp = Lp::default();
        for i in 0..secs((self.decay * 5.0).min(1.5)) {
            let t = i as f32 / SR;
            phase += self.hz * (1.0 + self.bend * (-t / 0.04).exp()) / SR;
            let skin = lp.run(rng.noise(), coef(3000.0)) * (-t / 0.02).exp() * self.skin;
            out.push(((TAU * phase).sin() * (-t / self.decay).exp() + skin) * (t / 0.001).min(1.0) * vel);
        }
    }
}

/// A stick on the rim, a wood block, a cowbell: a click that rings in a
/// band or two.
struct Knock {
    bands: [(f32, f32); 2],
    decay: f32,
    click: f32,
}

impl Knock {
    fn new(rng: &mut Rng) -> Self {
        Self {
            bands: [
                (spread(rng, 330.0, 950.0), spread(rng, 5.0, 25.0)),
                (spread(rng, 1300.0, 3000.0), spread(rng, 4.0, 20.0)),
            ],
            decay: spread(rng, 0.008, 0.12),
            click: range(rng, 0.1, 0.6),
        }
    }

    fn play(&self, rng: &mut Rng, vel: f32, out: &mut Vec<f32>) {
        let mut rings = [Reson::default(); 2];
        for (ring, (hz, q)) in rings.iter_mut().zip(self.bands) {
            ring.tune(hz, q);
        }
        for i in 0..secs((self.decay * 6.0).min(0.6)) {
            let t = i as f32 / SR;
            let hit = rng.noise() * (-t / 0.001).exp();
            let x = rings[0].run(hit) * 8.0 + rings[1].run(hit) * 5.0 + hit * self.click;
            out.push(x * (-t / self.decay).exp().max((-t / 0.004).exp()) * vel);
        }
    }
}

/// What can be struck.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Piece {
    Kick,
    Snare,
    Clap,
    Knock,
    Hat,
    Open,
    Pedal,
    Ride,
    Crash,
    Tom(usize),
    Shaker,
}

/// A kit, and how its drums sit in the mix.
struct Kit {
    kick: Kick,
    snare: Snare,
    clap: Clap,
    knock: Knock,
    hat: Cymbal,
    open: Cymbal,
    pedal: Cymbal,
    ride: Cymbal,
    crash: Cymbal,
    shaker: Cymbal,
    toms: [Tom; 3],
    /// Each piece's loudness, how much of it goes to the room, and where
    /// it sits from left to right; in the order of `slot`.
    mix: [(f32, f32, f32); 11],
    /// And how each is colored on its way to the mix: two bands of it
    /// brought up or down.
    color: [[Cut; 2]; 11],
}

fn slot(piece: Piece) -> usize {
    match piece {
        Piece::Kick => 0,
        Piece::Snare => 1,
        Piece::Clap => 2,
        Piece::Knock => 3,
        Piece::Hat => 4,
        Piece::Open => 5,
        Piece::Pedal => 6,
        Piece::Ride => 7,
        Piece::Crash => 8,
        Piece::Tom(_) => 9,
        Piece::Shaker => 10,
    }
}

impl Kit {
    fn new(rng: &mut Rng) -> Self {
        let machine = chance(rng, 0.45);
        let hat = Cymbal::hat(rng);
        let low = spread(rng, 65.0, 130.0);
        let (mid, high) = (low * range(rng, 1.3, 1.7), low * range(rng, 1.9, 2.6));
        // (Loudest and quietest, and the most that goes to the room.)
        let ranges = [
            (0.4, 1.0, 0.1),
            (0.35, 1.3, 0.4),
            (0.3, 1.0, 0.4),
            (0.25, 0.6, 0.3),
            (0.1, 0.8, 0.15),
            (0.1, 0.7, 0.15),
            (0.05, 0.3, 0.15),
            (0.1, 0.5, 0.15),
            (0.15, 0.5, 0.3),
            (0.35, 0.8, 0.4),
            (0.05, 0.3, 0.2),
        ];
        Self {
            kick: Kick::new(rng, machine),
            snare: Snare::new(rng, machine),
            clap: Clap::new(rng),
            knock: Knock::new(rng),
            open: hat.open(rng),
            pedal: hat.pedal(rng),
            hat,
            ride: Cymbal::ride(rng),
            crash: Cymbal::crash(rng),
            shaker: Cymbal::shaker(rng),
            toms: [Tom::new(rng, low), Tom::new(rng, mid), Tom::new(rng, high)],
            mix: ranges.map(|(lo, hi, room)| (spread(rng, lo, hi), range(rng, 0.0, room), range(rng, -0.5, 0.5))),
            color: std::array::from_fn(|_| {
                let band = |rng: &mut Rng| {
                    Cut::peak(
                        spread(rng, 50.0, 10_000.0),
                        range(rng, -10.0, 10.0),
                        spread(rng, 0.5, 2.0),
                    )
                };
                [band(rng), band(rng)]
            }),
        }
    }

    fn play(&self, piece: Piece, rng: &mut Rng, vel: f32, out: &mut Vec<f32>) {
        out.clear();
        match piece {
            Piece::Kick => self.kick.play(rng, vel, out),
            Piece::Snare => self.snare.play(rng, vel, out),
            Piece::Clap => self.clap.play(rng, vel, out),
            Piece::Knock => self.knock.play(rng, vel, out),
            Piece::Hat => self.hat.play(rng, vel, out),
            Piece::Open => self.open.play(rng, vel, out),
            Piece::Pedal => self.pedal.play(rng, vel * 0.6, out),
            Piece::Ride => self.ride.play(rng, vel, out),
            Piece::Crash => self.crash.play(rng, vel, out),
            Piece::Tom(which) => self.toms[which.min(2)].play(rng, vel, out),
            Piece::Shaker => self.shaker.play(rng, vel, out),
        }
        let [mut first, mut second] = self.color[slot(piece)];
        for x in out.iter_mut() {
            *x = second.run(first.run(*x));
        }
    }
}

/// One drum of a made-up kit by itself (0 its kick, 1 its snare, 2 its
/// hat), struck `times` times `every` seconds apart: 48 kHz, one channel.
pub fn alone(seed: u32, drum: usize, every: f32, times: usize) -> Vec<f32> {
    let rng = &mut Rng(seed.wrapping_mul(2_654_435_761) | 1);
    let kit = Kit::new(rng);
    let piece = [Piece::Kick, Piece::Snare, Piece::Hat][drum];
    let mut audio = vec![0.0; secs(every * times as f32)];
    let mut hit = Vec::new();
    for k in 0..times {
        kit.play(piece, rng, 0.9, &mut hit);
        for (out, x) in audio[secs(every * k as f32)..].iter_mut().zip(&hit) {
            *out += x * 0.5;
        }
    }
    audio
}

// ---- what is played ------------------------------------------------------------

/// A bar of drums: what is struck on each step, and how hard.
type Bar = Vec<Vec<(Piece, f32)>>;

/// The time-keeping part: a hat, a ride or a shaker on `every` step in
/// `of`, the off ones softer.
fn ticking(rng: &mut Rng, bar: &mut Bar, per_beat: usize) {
    let piece = match rng.below(10) {
        0..=5 => Piece::Hat,
        6 | 7 => Piece::Ride,
        8 => Piece::Shaker,
        _ => return,
    };
    // Every step, every other, the off-beats alone, or the beats alone.
    let kind = rng.below(4);
    let (on, off) = (range(rng, 0.6, 1.0), range(rng, 0.3, 0.9));
    let opens = if piece == Piece::Hat && chance(rng, 0.4) {
        range(rng, 0.05, 0.4)
    } else {
        0.0
    };
    for (s, step) in bar.iter_mut().enumerate() {
        let in_beat = s % per_beat;
        let half = per_beat / 2;
        let plays = match kind {
            0 => true,
            1 => in_beat == 0 || (per_beat == 4 && in_beat == half) || (per_beat == 3 && in_beat == 2),
            2 => (per_beat == 4 && in_beat == half) || (per_beat == 3 && in_beat == 2),
            _ => in_beat == 0,
        };
        if !plays {
            continue;
        }
        let vel = if in_beat == 0 { on } else { off } * range(rng, 0.85, 1.1);
        let open = in_beat != 0 && chance(rng, opens);
        step.push((if open { Piece::Open } else { piece }, vel.min(1.0)));
    }
}

/// A bar's pattern of some kind of music, `per_beat` steps to each of its
/// `meter` beats.
fn pattern(rng: &mut Rng, meter: usize, per_beat: usize) -> Bar {
    let steps = meter * per_beat;
    let mut bar: Bar = vec![Vec::new(); steps];
    let backbeat = if chance(rng, 0.3) { Piece::Clap } else { Piece::Snare };
    let beat = |b: usize| (b % meter) * per_beat;
    let hard = |rng: &mut Rng| range(rng, 0.7, 1.0);
    match rng.below(8) {
        // Four on the floor.
        0 => {
            for b in 0..meter {
                bar[beat(b)].push((Piece::Kick, hard(rng)));
                if b % 2 == 1 && chance(rng, 0.9) {
                    bar[beat(b)].push((backbeat, hard(rng)));
                }
            }
            ticking(rng, &mut bar, per_beat);
        }
        // A backbeat: the kick on the first beat and where it likes, the
        // snare on the second and fourth.
        1 | 2 => {
            let busy = range(rng, 0.0, 0.3);
            for (s, step) in bar.iter_mut().enumerate() {
                let on_beat = s % per_beat == 0;
                let b = s / per_beat;
                if s == 0
                    || (on_beat && b.is_multiple_of(2) && chance(rng, 0.6))
                    || chance(rng, busy * if on_beat { 0.3 } else { 1.0 })
                {
                    step.push((Piece::Kick, hard(rng)));
                }
                if on_beat && b % 2 == 1 {
                    step.push((backbeat, hard(rng)));
                } else if chance(rng, busy * 0.5) {
                    // (A ghost note.)
                    step.push((Piece::Snare, range(rng, 0.12, 0.35)));
                }
            }
            ticking(rng, &mut bar, per_beat);
        }
        // Half time: the snare on the third beat alone.
        3 => {
            let busy = range(rng, 0.05, 0.3);
            for (s, step) in bar.iter_mut().enumerate() {
                if s == 0 || chance(rng, busy) {
                    step.push((Piece::Kick, hard(rng)));
                }
                if s == beat(meter / 2) {
                    step.push((backbeat, hard(rng)));
                }
            }
            ticking(rng, &mut bar, per_beat);
        }
        // A break: kick and snare trading places off the beat.
        4 => {
            for (s, step) in bar.iter_mut().enumerate() {
                let on_beat = s % per_beat == 0;
                let b = s / per_beat;
                if s == 0 || (!on_beat && chance(rng, 0.2)) {
                    step.push((Piece::Kick, hard(rng)));
                } else if (on_beat && b % 2 == 1) || chance(rng, 0.12) {
                    let ghost = !on_beat && chance(rng, 0.5);
                    step.push((Piece::Snare, if ghost { range(rng, 0.12, 0.35) } else { hard(rng) }));
                }
            }
            ticking(rng, &mut bar, per_beat);
        }
        // Jazz time: the ride, the foot on two and four, the rest in passing.
        5 => {
            for (s, step) in bar.iter_mut().enumerate() {
                let (in_beat, b) = (s % per_beat, s / per_beat);
                if in_beat == 0 || (b % 2 == 1 && in_beat + 1 == per_beat) {
                    step.push((Piece::Ride, range(rng, 0.5, 0.95)));
                }
                if in_beat == 0 && b % 2 == 1 {
                    step.push((Piece::Pedal, range(rng, 0.5, 0.9)));
                }
                if chance(rng, 0.08) {
                    step.push((Piece::Kick, range(rng, 0.45, 0.9)));
                }
                if chance(rng, 0.1) {
                    step.push((Piece::Snare, range(rng, 0.15, 0.8)));
                }
            }
        }
        // Whatever falls: each drum as often as it likes.
        6 => {
            let often: [f32; 5] = std::array::from_fn(|_| if chance(rng, 0.3) { 0.0 } else { range(rng, 0.03, 0.4) });
            let pieces = [Piece::Kick, Piece::Snare, Piece::Hat, Piece::Clap, Piece::Open];
            for step in bar.iter_mut() {
                for (piece, p) in pieces.iter().zip(often) {
                    if chance(rng, p) {
                        step.push((*piece, range(rng, 0.45, 1.0)));
                    }
                }
            }
        }
        // One drum alone, or two.
        _ => {
            let pieces = [
                Piece::Kick,
                Piece::Snare,
                Piece::Hat,
                Piece::Clap,
                Piece::Ride,
                Piece::Kick,
                Piece::Hat,
            ];
            for _ in 0..1 + rng.below(2) {
                let piece = pieces[rng.below(pieces.len())];
                let often = range(rng, 0.1, 0.6);
                let on_beats = chance(rng, 0.5);
                for (s, step) in bar.iter_mut().enumerate() {
                    if (on_beats && s % per_beat == 0) || (!on_beats && chance(rng, often)) {
                        step.push((piece, range(rng, 0.5, 1.0)));
                    }
                }
            }
        }
    }
    // And now and then something else: a knock, a tom, a crash on the one.
    if chance(rng, 0.25) {
        let often = range(rng, 0.03, 0.2);
        for step in bar.iter_mut() {
            if chance(rng, often) {
                step.push((Piece::Knock, range(rng, 0.4, 1.0)));
            }
        }
    }
    if chance(rng, 0.2) {
        let s = rng.below(steps);
        bar[s].push((Piece::Tom(rng.below(3)), range(rng, 0.5, 1.0)));
    }
    bar
}

/// A fill: the last beats of the bar given over to a run on the snare and
/// the toms, growing louder.
fn fill(rng: &mut Rng, bar: &mut Bar, per_beat: usize) {
    let steps = bar.len();
    let from = steps - per_beat * (1 + rng.below(2)).min(steps / per_beat);
    let every = 1 + rng.below(2);
    let toms = chance(rng, 0.5);
    for (s, step) in bar.iter_mut().enumerate().skip(from) {
        step.retain(|(piece, _)| matches!(piece, Piece::Kick | Piece::Hat | Piece::Ride));
        if !(s - from).is_multiple_of(every) {
            continue;
        }
        let through = (s - from) as f32 / (steps - from) as f32;
        let piece = if toms && through > 0.3 {
            Piece::Tom(2 - (through * 2.99) as usize)
        } else {
            Piece::Snare
        };
        step.push((piece, (0.5 + 0.5 * through) * range(rng, 0.85, 1.0)));
    }
}

/// One thing struck, or one note played, placed in the mix.
struct Sounding {
    at: f64,
    /// The sound, on its own, and its loudness left and right.
    mono: Vec<f32>,
    gains: (f32, f32),
    room: f32,
    /// Which drum it is and how hard it was struck, if it is a drum's hit.
    hit: Option<(Piece, f32)>,
    /// A deep plain bass note that comes in at once: in its first
    /// instants, all but a kick.
    thumps: bool,
}

fn pan(at: f32, gain: f32) -> (f32, f32) {
    let angle = (at.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (angle.cos() * gain, angle.sin() * gain)
}

/// The music around the drums: a bass, chords, a tune; any of them, or none.
fn music(
    rng: &mut Rng,
    when: &dyn Fn(f64) -> f64,
    bars: usize,
    meter: usize,
    per_beat: usize,
    out: &mut Vec<Sounding>,
) {
    const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
    const MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
    let tonic = rng.below(12) as i32;
    let scale = if chance(rng, 0.5) { MAJOR } else { MINOR };
    // A chord a bar, on some degree of the scale; four bars round.
    let degrees: Vec<usize> = (0..4).map(|_| [0, 0, 3, 4, 5, 1, 2][rng.below(7)]).collect();
    let chord = |bar: usize| {
        let d = degrees[bar % 4];
        [0usize, 2, 4, 6].map(|up| tonic + scale[(d + up) % 7] + 12 * ((d + up) / 7) as i32)
    };
    let steps = meter * per_beat;
    let beat_of = |bar: usize, step: usize| (bar * meter) as f64 + step as f64 / per_beat as f64;
    let mut seed = rng.next();
    let mut hisses: Vec<Sounding> = Vec::new();
    let mut made: Vec<Sounding> = Vec::new();
    // (`come_in` is how long a note takes to reach its loudness, on top of
    // what the instrument takes anyway: fingers are softer than picks.)
    let inst_thumps = |inst: Inst| inst == Inst::SubBass;
    let mut play = |rng: &mut Rng,
                    inst: Inst,
                    beat: f64,
                    beats: f64,
                    midi: f32,
                    vel: f32,
                    gain: f32,
                    tone: (f32, f32),
                    place: f32,
                    late: f64| {
        let (tone, come_in) = tone;
        let at = when(beat) + late;
        let note = Note {
            at,
            len: (when(beat + beats) - when(beat)).max(0.03),
            hz: hz_of(midi),
            vel,
            inst,
            pan: place,
        };
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let mut mono = Vec::new();
        sound(&note, seed, &mut mono);
        // (Duller or brighter than the band plays it.)
        let mut lp = Lp::default();
        let a = coef(tone);
        for (i, x) in mono.iter_mut().enumerate() {
            *x = lp.run(*x, a) * (i as f32 / (come_in * SR).max(1.0)).min(1.0);
        }
        let (loud, room) = level(inst);
        made.push(Sounding {
            at,
            mono,
            gains: pan(place, loud * gain),
            room: room * range(rng, 0.0, 2.0),
            hit: None,
            thumps: inst_thumps(inst) && come_in < 0.005,
        });
    };

    // The bass.
    if chance(rng, 0.8) {
        let inst = [Inst::SynthBass, Inst::SubBass, Inst::PluckBass][rng.below(3)];
        let gain = spread(rng, 0.5, 1.8);
        let tone = (spread(rng, 1500.0, 16_000.0), spread(rng, 0.0005, 0.03));
        let often = range(rng, 0.1, 0.6);
        let on_beats = chance(rng, 0.5);
        let rhythm: Vec<bool> = (0..steps)
            .map(|s| s == 0 || (on_beats && s % per_beat == 0) || chance(rng, often))
            .collect();
        let hold = range(rng, 0.4, 1.0) as f64;
        for bar in 0..bars {
            let root = chord(bar)[0];
            let low = (28 + (root - 28).rem_euclid(12)) as f32
                + if inst == Inst::PluckBass && chance(rng, 0.3) {
                    12.0
                } else {
                    0.0
                };
            let mut s = 0;
            while s < steps {
                let mut len = 1;
                while s + len < steps && !rhythm[s + len] {
                    len += 1;
                }
                if rhythm[s] {
                    let up = if chance(rng, 0.2) {
                        [7.0, 12.0][rng.below(2)]
                    } else {
                        0.0
                    };
                    let beats = len as f64 / per_beat as f64 * hold;
                    let vel = range(rng, 0.6, 1.0);
                    play(rng, inst, beat_of(bar, s), beats, low + up, vel, gain, tone, 0.0, 0.0);
                }
                s += len;
            }
        }
    }
    // The chords.
    if chance(rng, 0.8) {
        let insts = [
            Inst::Piano,
            Inst::Pad,
            Inst::Organ,
            Inst::Guitar,
            Inst::CleanGuitar,
            Inst::Stab,
            Inst::Pluck,
        ];
        let inst = insts[rng.below(insts.len())];
        let (gain, tone) = (spread(rng, 0.4, 1.8), (spread(rng, 2000.0, 18_000.0), 0.0));
        // Held for the bar, on each beat, or struck where it likes.
        let kind = if inst == Inst::Pad { 0 } else { rng.below(3) };
        let often = range(rng, 0.15, 0.5);
        let rhythm: Vec<bool> = (0..steps)
            .map(|s| match kind {
                0 => s == 0,
                1 => s % per_beat == 0,
                _ => s == 0 || chance(rng, often),
            })
            .collect();
        let strum = if matches!(inst, Inst::Guitar | Inst::CleanGuitar) {
            range(rng, 0.004, 0.022) as f64
        } else {
            0.0
        };
        let hold = range(rng, 0.3, 1.0) as f64;
        for bar in 0..bars {
            let notes = chord(bar);
            let count = 3 + rng.below(2);
            let mut s = 0;
            while s < steps {
                let mut len = 1;
                while s + len < steps && !rhythm[s + len] {
                    len += 1;
                }
                if rhythm[s] {
                    let vel = range(rng, 0.5, 1.0);
                    for (i, &n) in notes.iter().take(count).enumerate() {
                        let midi = (48 + (n - 48).rem_euclid(12) + if i >= 2 { 12 } else { 0 }) as f32;
                        let place = (i as f32 / count as f32 - 0.4) * 0.6;
                        let beats = len as f64 / per_beat as f64 * hold;
                        play(
                            rng,
                            inst,
                            beat_of(bar, s),
                            beats,
                            midi,
                            vel,
                            gain,
                            tone,
                            place,
                            i as f64 * strum,
                        );
                    }
                }
                s += len;
            }
        }
    }
    // The tune; and if it is sung, the hiss of its words.
    if chance(rng, 0.65) {
        let insts = [
            Inst::Lead,
            Inst::Voice,
            Inst::Voice,
            Inst::Pluck,
            Inst::Piano,
            Inst::CleanGuitar,
            Inst::Organ,
        ];
        let inst = insts[rng.below(insts.len())];
        let (gain, tone) = (spread(rng, 0.5, 2.0), (spread(rng, 2500.0, 18_000.0), 0.0));
        let often = range(rng, 0.15, 0.6);
        let low = 57 + rng.below(12) as i32;
        let ladder: Vec<i32> = (low..low + 17)
            .filter(|m| scale.contains(&(m - tonic).rem_euclid(12)))
            .collect();
        let mut place = rng.below(ladder.len());
        let hold = range(rng, 0.5, 1.0) as f64;
        for bar in 0..bars {
            let rhythm: Vec<bool> = (0..steps).map(|_| chance(rng, often)).collect();
            let mut s = 0;
            while s < steps {
                let mut len = 1;
                while s + len < steps && !rhythm[s + len] {
                    len += 1;
                }
                if rhythm[s] {
                    let moves = [-2i32, -1, -1, 1, 1, 2, 3, -3];
                    place = (place as i32 + moves[rng.below(8)]).clamp(0, ladder.len() as i32 - 1) as usize;
                    let beats = len as f64 / per_beat as f64 * hold;
                    let late = range(rng, 0.0, 0.02) as f64;
                    let vel = range(rng, 0.5, 1.0);
                    play(
                        rng,
                        inst,
                        beat_of(bar, s),
                        beats,
                        ladder[place] as f32,
                        vel,
                        gain,
                        tone,
                        0.1,
                        late,
                    );
                    if inst == Inst::Voice && chance(rng, 0.35) {
                        // An "s" or a "t" before the note: noise up where
                        // the hats are, but coming in slowly.
                        let mut mono = Vec::new();
                        let shape = Cymbal {
                            attack: spread(rng, 0.012, 0.05),
                            decay: spread(rng, 0.02, 0.09),
                            metal: 0.0,
                            ..Cymbal::shaker(rng)
                        };
                        let vel = range(rng, 0.3, 1.0);
                        shape.play(rng, vel, &mut mono);
                        hisses.push(Sounding {
                            at: (when(beat_of(bar, s)) - range(rng, 0.03, 0.12) as f64).max(0.0),
                            mono,
                            gains: pan(0.1, gain * range(rng, 0.03, 0.2)),
                            room: 0.1,
                            hit: None,
                            thumps: false,
                        });
                    }
                }
                s += len;
            }
        }
    }
    out.append(&mut made);
    out.append(&mut hisses);
}

/// Make up piece number `seed`.
/// The demo's own music (demo.rs), from where its bass comes in to its
/// end: the bass alone, the tune alone, both, or its kick alone. A buzzing
/// bass whose filter opens on every note and an arpeggio with its echoes:
/// neither is a drum, and the band (band.rs) plays nothing quite like
/// them. And a kick with a tick of plain noise to it, which is a kick
/// and no hat.
fn demo_take(which: usize) -> &'static [f32] {
    static TAKES: OnceLock<[Vec<f32>; 4]> = OnceLock::new();
    let takes = TAKES.get_or_init(|| {
        [[3, 3], [4, 4], [3, 4], [0, 0]].map(|voices| {
            let mut synth = DemoSynth::new(RATE);
            synth.voices = std::array::from_fn(|v| voices.contains(&v));
            let mut audio = vec![0.0f32; 2 * 100 * RATE as usize];
            synth.render(&mut audio);
            audio.split_off(2 * 23 * RATE as usize)
        })
    });
    &takes[which]
}

pub fn clip(seed: u32) -> Clip {
    let mut rng = Rng(seed.wrapping_mul(2_654_435_761) ^ 0x1234_5678 | 1);
    for _ in 0..8 {
        rng.next();
    }
    let rng = &mut rng;
    let bpm = spread(rng, 58.0, 195.0) as f64;
    let meter = if chance(rng, 0.12) { 3 } else { 4 };
    // Straight sixteenths, or three to the beat.
    let per_beat = if chance(rng, 0.2) { 3 } else { 4 };
    let swing = if per_beat == 4 && chance(rng, 0.3) {
        range(rng, 0.05, 0.33) as f64
    } else {
        0.0
    };
    let loose = if chance(rng, 0.4) {
        0.0
    } else {
        spread(rng, 0.001, 0.012) as f64
    };
    let bar_len = meter as f64 * 60.0 / bpm;
    let bars = ((range(rng, 9.0, 14.0) as f64 / bar_len).round() as usize).max(2);
    let lead_in = range(rng, 0.05, 0.7) as f64;
    let seconds = lead_in + bars as f64 * bar_len + 0.6;
    let when = move |beat: f64| {
        let step = beat * per_beat as f64;
        let pushed = if per_beat == 4 && (step.round() as i64) % 2 == 1 && (step - step.round()).abs() < 1e-6 {
            swing
        } else {
            0.0
        };
        lead_in + (beat + pushed / per_beat as f64) * 60.0 / bpm
    };
    // Drums alone, drums in music, or music alone.
    let kind = rng.below(20);
    let (with_drums, with_music) = (kind < 17, kind >= 5);

    let mut sounds: Vec<Sounding> = Vec::new();
    // (Now and then the music is the demo's: see `demo_take`.)
    let demo = (with_music && chance(rng, 0.15)).then(|| (rng.below(4), rng.unit(), range(rng, 0.25, 0.9)));
    if with_music && demo.is_none() {
        music(rng, &when, bars, meter, per_beat, &mut sounds);
    }
    let kit = Kit::new(rng);
    if with_drums {
        let base = pattern(rng, meter, per_beat);
        let other = if chance(rng, 0.4) {
            pattern(rng, meter, per_beat)
        } else {
            base.clone()
        };
        // (Some come in a bar or two late, or drop out for one.)
        let enters = if chance(rng, 0.2) { 1 + rng.below(2) } else { 0 };
        let rest = if chance(rng, 0.15) { Some(rng.below(bars)) } else { None };
        for b in enters..bars {
            if rest == Some(b) {
                continue;
            }
            let mut bar = if b % 4 == 3 { other.clone() } else { base.clone() };
            for step in bar.iter_mut() {
                step.retain(|_| !chance(rng, 0.05));
            }
            if (b % 4 == 3 || b + 1 == bars) && chance(rng, 0.35) {
                fill(rng, &mut bar, per_beat);
            }
            if b % 4 == 0 && b > 0 && chance(rng, 0.3) {
                bar[0].push((Piece::Crash, range(rng, 0.6, 1.0)));
            }
            for (s, step) in bar.iter().enumerate() {
                for &(piece, vel) in step {
                    let beat = (b * meter) as f64 + s as f64 / per_beat as f64;
                    let late = (rng.unit() as f64 - 0.5) * 2.0 * loose;
                    let at = (when(beat) + late).max(0.0);
                    let (gain, room, place) = kit.mix[slot(piece)];
                    let mut mono = Vec::new();
                    kit.play(piece, rng, vel, &mut mono);
                    sounds.push(Sounding {
                        at,
                        mono,
                        gains: pan(place, gain),
                        room,
                        hit: Some((piece, vel)),
                        thumps: false,
                    });
                    // A flam now and then: a grace note just before.
                    if piece == Piece::Snare && vel > 0.5 && chance(rng, 0.03) {
                        let mut grace = Vec::new();
                        kit.play(piece, rng, vel * 0.3, &mut grace);
                        sounds.push(Sounding {
                            at: (at - range(rng, 0.02, 0.035) as f64).max(0.0),
                            mono: grace,
                            gains: pan(place, gain),
                            room,
                            hit: Some((piece, vel * 0.3)),
                            thumps: false,
                        });
                    }
                }
            }
        }
    }

    // ---- the mix ----
    let frames = (seconds * SR as f64) as usize;
    let mut buses = [vec![0.0f32; frames * 2], vec![0.0f32; frames * 2]];
    let mut send = vec![0.0f32; frames * 2];
    // How loud the music is beside the drums: from well under them to
    // well over.
    let beside = if with_drums && with_music {
        10f32.powf(range(rng, -14.0, 8.0) / 20.0)
    } else {
        1.0
    };
    for s in &sounds {
        let bus = &mut buses[s.hit.is_some() as usize];
        let gain = if s.hit.is_some() { 1.0 } else { beside };
        let first = (s.at * SR as f64).round() as usize;
        for (j, &x) in s.mono.iter().enumerate() {
            let f = first + j;
            if f >= frames {
                break;
            }
            bus[f * 2] += x * s.gains.0 * gain;
            bus[f * 2 + 1] += x * s.gains.1 * gain;
            send[f * 2] += x * s.gains.0 * gain * s.room;
            send[f * 2 + 1] += x * s.gains.1 * gain * s.room;
        }
    }
    // The kick may duck the music, as a compressor keyed to it would.
    let mut kicks: Vec<f64> = sounds
        .iter()
        .filter(|s| matches!(s.hit, Some((Piece::Kick, _))))
        .map(|s| s.at)
        .collect();
    kicks.sort_by(f64::total_cmp);
    if with_music && !kicks.is_empty() && chance(rng, 0.2) {
        let depth = range(rng, 0.3, 0.9);
        let (mut next, mut since) = (0, f32::MAX);
        for f in 0..frames {
            while next < kicks.len() && kicks[next] * SR as f64 <= f as f64 {
                since = 0.0;
                next += 1;
            }
            let gain = 1.0 - depth * (-since / 0.11).exp();
            buses[0][f * 2] *= gain;
            buses[0][f * 2 + 1] *= gain;
            since += 1.0 / SR;
        }
    }
    if let Some((take, from, peak)) = demo {
        let take = demo_take(take);
        let first = 2 * (from as f64 * (take.len() / 2).saturating_sub(frames) as f64) as usize;
        let cut = &take[first..(first + frames * 2).min(take.len())];
        let top = cut.iter().fold(1e-3f32, |m, x| m.max(x.abs()));
        for (out, x) in buses[0].iter_mut().zip(cut) {
            *out += x * beside * peak / top;
        }
    }
    let [music_bus, drum_bus] = &buses;
    let wet = if chance(rng, 0.3) { 0.0 } else { range(rng, 0.2, 1.5) };
    let mut rooms = [Room::new(rng.below(40)), Room::new(23 + rng.below(40))];
    let mut audio: Vec<f32> = (0..frames * 2)
        .map(|i| music_bus[i] + drum_bus[i] + rooms[i % 2].run(send[i]) * wet)
        .collect();

    // Which hits can be heard at all: one that is next to nothing beside
    // everything else in its first instants may be missed.
    let mut clip = Clip {
        kind: match (with_drums, with_music) {
            (true, true) => "drums in music",
            (true, false) => "drums alone",
            _ => "music alone",
        },
        audio: Vec::new(),
        hits: Default::default(),
        unsure: Default::default(),
    };
    for s in &sounds {
        if s.thumps {
            clip.unsure[0].push(s.at);
        }
        let Some((piece, vel)) = s.hit else { continue };
        let first = (s.at * SR as f64).round() as usize;
        let span = secs(0.02).min(s.mono.len());
        let (mut own, mut all) = (0.0f32, 0.0f32);
        // (And of their tops alone: each sample less the one before, the
        // hit's and everything else's.)
        let (mut own_top, mut rest_top) = (0.0f32, 0.0f32);
        let mut last = [0.0f32; 4];
        for j in 0..span {
            let f = first + j;
            if f >= frames {
                break;
            }
            let (l, r) = (s.mono[j] * s.gains.0, s.mono[j] * s.gains.1);
            own += l * l + r * r;
            all += audio[f * 2] * audio[f * 2] + audio[f * 2 + 1] * audio[f * 2 + 1];
            let rest = [audio[f * 2] - l, audio[f * 2 + 1] - r];
            own_top += (l - last[0]).powi(2) + (r - last[1]).powi(2);
            rest_top += (rest[0] - last[2]).powi(2) + (rest[1] - last[3]).powi(2);
            last = [l, r, rest[0], rest[1]];
        }
        let buried = own < 0.002 * (all - own).max(0.0);
        // A hat is heard by its top: where something brighter sounds with
        // it (a snare, a crash) it is not heard at all, and the top of
        // that is no hat.
        let masked = own_top < rest_top;
        let class = match piece {
            Piece::Kick => Some(0),
            Piece::Snare | Piece::Clap => Some(1),
            Piece::Hat | Piece::Open | Piece::Ride => Some(2),
            _ => None,
        };
        match class {
            Some(c) if buried || (c == 2 && masked) => clip.unsure[c].push(s.at),
            Some(c) => clip.hits[c].push((s.at, vel)),
            None => {}
        }
        match piece {
            Piece::Knock => clip.unsure[1].push(s.at),
            Piece::Pedal | Piece::Shaker => clip.unsure[2].push(s.at),
            Piece::Crash => {
                clip.unsure[1].push(s.at);
                clip.unsure[2].push(s.at);
            }
            Piece::Tom(which) => {
                clip.unsure[1].push(s.at);
                if which == 0 {
                    clip.unsure[0].push(s.at);
                }
            }
            _ => {}
        }
    }
    for hits in &mut clip.hits {
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    // (Where the demo's kick falls is not written down: of a kick, any
    // answer is as good as another all through such a piece.)
    if matches!(demo, Some((3, ..))) {
        clip.unsure[0].extend((0..(seconds / 0.015) as usize).map(|k| k as f64 * 0.015));
    }

    // ---- the master ----
    // Some recordings are dull, some thin, some pushed hard; some hiss.
    let dull = if chance(rng, 0.25) {
        coef(spread(rng, 5500.0, 15_000.0))
    } else {
        1.0
    };
    let thin = coef(spread(rng, 15.0, 70.0));
    let push = if chance(rng, 0.5) { range(rng, 1.0, 4.0) } else { 0.0 };
    let hiss = if chance(rng, 0.3) {
        spread(rng, 0.0003, 0.004)
    } else {
        0.0
    };
    // (And some have nothing at all over some pitch: they have been
    // through a tape, a radio, or a file made small.)
    let mut cuts = [[Cut::new(if chance(rng, 0.4) {
        spread(rng, 6000.0, 16_000.0)
    } else {
        30_000.0
    }); 4]; 2];
    let peak = audio.iter().fold(1e-6f32, |p, x| p.max(x.abs()));
    let (mut lows, mut tops) = ([Lp::default(); 2], [Lp::default(); 2]);
    for (i, x) in audio.iter_mut().enumerate() {
        let c = i % 2;
        let mut y = *x / peak;
        y -= lows[c].run(y, thin);
        y = tops[c].run(y, dull);
        if push > 0.0 {
            y = (y * push).tanh() / push.tanh();
        }
        y += rng.noise() * hiss;
        for cut in &mut cuts[c] {
            y = cut.run(y);
        }
        *x = y;
    }
    let peak = audio.iter().fold(1e-6f32, |p, x| p.max(x.abs()));
    let loud = spread(rng, 0.04, 0.95) / peak;
    for x in &mut audio {
        *x *= loud;
    }
    clip.audio = audio;
    clip
}

/// How long a clip is, in seconds.
pub fn seconds(clip: &Clip) -> f64 {
    (clip.audio.len() / 2) as f64 / RATE as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_are_made_up_the_same_each_time() {
        let (a, b) = (clip(7), clip(7));
        assert_eq!(a.audio, b.audio);
        assert_eq!(a.hits, b.hits);
        let mut drums = 0;
        for seed in 0..24 {
            let c = clip(seed);
            let secs = seconds(&c);
            assert!((8.0..17.0).contains(&secs), "clip {seed} is {secs} s long");
            let peak = c.audio.iter().fold(0.0f32, |p, x| p.max(x.abs()));
            assert!(peak > 0.03 && peak < 1.0, "clip {seed} peaks at {peak}");
            assert!(c.audio.iter().all(|x| x.is_finite()));
            drums += c.hits.iter().map(Vec::len).sum::<usize>();
            for hits in &c.hits {
                assert!(hits.iter().all(|h| h.0 >= 0.0 && h.0 < secs));
            }
        }
        assert!(drums > 500, "only {drums} hits in 24 clips");
    }
}
