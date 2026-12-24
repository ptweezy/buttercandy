//! Humbug's weights, and its fall into the point at infinity.
//!
//! The picture is Newton's method for a function with five roots, each
//! raised to a power of its own:
//!
//! ```text
//! f(z) = (z - r_0)^w_0 ... (z - r_4)^w_4      N(z) = z - 1 / sum_k w_k / (z - r_k)
//! ```
//!
//! Every root pulls in the points round it (its basin), and a heavier root
//! pulls in more: far out, root k owns the share w_k / W of the directions,
//! W being the sum of the weights. There is one root for each of the five
//! voices, and this driver keeps the weights: each follows how much of its
//! voice there has been over the last few seconds, so that the instruments
//! which are playing own more of the picture. A weight never follows a hit
//! itself, only this slow measure of them, because a small change to a
//! weight moves every boundary in the picture.
//!
//! The fall is into the one point that lies on the edge of every basin:
//! infinity. In the coordinate u = 1/z it is u = 0, and the map is
//!
//! ```text
//! u -> u T / (T - 1),   T = sum_k w_k / (1 - r_k u)
//! ```
//!
//! which pushes points away from 0 by the factor L = W / (W - 1): a real
//! number, so a pure zoom. A map can be straightened round such a point
//! (G. Koenigs, 1884): there is a coordinate zeta, in which u is a series
//! zeta + b_2 zeta^2 + b_3 zeta^3 and so on, and one step of the map is
//! exactly zeta -> L zeta. Drawn in that coordinate, the picture L times
//! further in is the same picture one step of the map later, at every scale
//! and not only near the center. So the fall never has to go deeper than one
//! factor of L: it wraps, and nothing is lost to 32-bit floats however long
//! it runs. This driver works out the b_n in 64 bits (`linearizer`) and
//! carries the fall; the shader turns a pixel into zeta, zeta into u, and
//! iterates.
//!
//! The weights always add up to five, which keeps L at 5/4. What is carried
//! from frame to frame is the fall since the last wrap, as a log of scale,
//! and a wrap is taken whenever that has reached log L.

use std::f64::consts::TAU;
use std::ops::{Add, Div, Mul, Sub};

use super::driver::{Driver, PARAMS};
use crate::audio::analysis::Analysis;

/// A complex number.
#[derive(Clone, Copy, Debug, PartialEq)]
struct C {
    re: f64,
    im: f64,
}

impl C {
    const ZERO: C = C { re: 0.0, im: 0.0 };
    const ONE: C = C { re: 1.0, im: 0.0 };

    fn polar(r: f64, th: f64) -> C {
        C {
            re: r * th.cos(),
            im: r * th.sin(),
        }
    }

    fn scale(self, k: f64) -> C {
        C {
            re: self.re * k,
            im: self.im * k,
        }
    }

    #[cfg(test)]
    fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
}

impl Add for C {
    type Output = C;
    fn add(self, o: C) -> C {
        C {
            re: self.re + o.re,
            im: self.im + o.im,
        }
    }
}

impl Sub for C {
    type Output = C;
    fn sub(self, o: C) -> C {
        C {
            re: self.re - o.re,
            im: self.im - o.im,
        }
    }
}

impl Mul for C {
    type Output = C;
    fn mul(self, o: C) -> C {
        C {
            re: self.re * o.re - self.im * o.im,
            im: self.re * o.im + self.im * o.re,
        }
    }
}

impl Div for C {
    type Output = C;
    fn div(self, o: C) -> C {
        let n = o.re * o.re + o.im * o.im;
        C {
            re: (self.re * o.re + self.im * o.im) / n,
            im: (self.im * o.re - self.re * o.im) / n,
        }
    }
}

/// The voices, in the order of the shader's KICK, SNARE, HATS, BASS, TUNE.
const VOICES: usize = 5;

/// Where each voice's basin lies on screen, in turns anticlockwise from the
/// right: the kick to the left, the snare and the hats overhead, the bass at
/// the bottom and the tune to the right.
const PLACES: [f64; VOICES] = [0.55, 0.35, 0.15, 0.75, 0.95];

/// The roots: on the unit circle, and since the screen shows 1/z, each at
/// the mirror image of its basin's place.
fn roots() -> [C; VOICES] {
    PLACES.map(|turns| C::polar(1.0, -TAU * turns))
}

/// The series goes up to zeta to this power.
const ORDER: usize = 8;

/// The coordinate that straightens the map round infinity: b_1 to b_ORDER
/// of u = zeta + b_2 zeta^2 + ..., for which one step of the map in u is
/// zeta -> L zeta. (b_0 is 0 and b_1 is 1.)
fn linearizer(roots: &[C; VOICES], weights: &[f64; VOICES]) -> [C; ORDER + 1] {
    let total: f64 = weights.iter().sum();
    let lam = total / (total - 1.0);
    // T(u) - 1 = (W - 1) + m_1 u + m_2 u^2 + ..., with m_n = sum_k w_k r_k^n.
    let mut m = [C::ZERO; ORDER + 1];
    let mut power = [C::ONE; VOICES];
    for mn in m.iter_mut().skip(1) {
        for (p, (&r, &w)) in power.iter_mut().zip(roots.iter().zip(weights)) {
            *p = *p * r;
            *mn = *mn + p.scale(w);
        }
    }
    // g = 1 / (T - 1), term by term.
    let mut g = [C::ZERO; ORDER + 1];
    g[0] = C::ONE.scale(1.0 / (total - 1.0));
    for n in 1..=ORDER {
        let sum = (1..=n).fold(C::ZERO, |sum, j| sum + m[j] * g[n - j]);
        g[n] = sum.scale(-1.0 / (total - 1.0));
    }
    // The map is u (1 + g(u)) = L u + g_1 u^2 + g_2 u^3 + ..., and matching
    // the zeta^n terms of map(u(zeta)) = u(L zeta) gives b_n from the ones
    // before it: (L^n - L) b_n = the zeta^n term of sum_{j >= 2} g_{j-1} u^j.
    let mut b = [C::ZERO; ORDER + 1];
    b[1] = C::ONE;
    for n in 2..=ORDER {
        let mut term = C::ZERO;
        // u^j, as far as zeta^n.
        let mut uj = b;
        for &gj in &g[1..n] {
            let mut next = [C::ZERO; ORDER + 1];
            for a in 1..n {
                for c in 1..=n - a {
                    next[a + c] = next[a + c] + uj[a] * b[c];
                }
            }
            uj = next;
            term = term + gj * uj[n];
        }
        b[n] = term.scale(1.0 / (lam.powi(n as i32) - lam));
    }
    b
}

/// A voice's presence follows what is heard of it through two equal lags of
/// this many seconds, one after the other: it has no sudden starts, and is
/// most of the way there in three seconds.
const SLOW: f64 = 1.1;
/// A drum is as present as its last four hits are recent: each counts for
/// its strength, fading over this many seconds, and this much makes it fully
/// present.
const DRUM_HOLD: f64 = 1.2;
const DRUM_FULL: f64 = 1.5;
/// What every voice has of the picture before it has played a note, against
/// a presence of 1.
const FLOOR: f64 = 0.22;
/// How far a weight leaves 1 for a voice's share of the picture, at the
/// default reactivity: a voice alone comes to about 2, and the four silent
/// ones to about 0.75.
const SWING: f64 = 0.5;
/// The weights also wander a little on their own, this far with music and
/// this far without, so that the picture is never quite symmetric and never
/// quite still.
const WANDER_LIVE: f64 = 0.05;
const WANDER_IDLE: f64 = 0.2;
/// A root lighter than 1/2 pulls nothing in, and the nearer one comes to it
/// the more ragged its basin; a very heavy one leaves the rest slivers.
const LIGHTEST: f64 = 0.64;
const HEAVIEST: f64 = 2.5;
/// What the weights add up to: one each.
const TOTAL: f64 = VOICES as f64;
/// The fall, in logs of scale a second: steady, and faster when the music
/// is louder.
const FALL: f64 = 0.085;
const FALL_LOUD: f64 = 0.03;
/// The picture rocks slowly from side to side, this far (radians).
const SWAY: f64 = 0.14;
/// The shader numbers its stripes from this many wraps round: as many as
/// there are numbers to its `nth`, so that no stripe changes color when the
/// count begins again.
const WRAP_COUNT: u32 = 4096;

/// The log of the wrap ratio L.
fn ln_ratio() -> f64 {
    (TOTAL / (TOTAL - 1.0)).ln()
}

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much of each voice there is right now, 0..1.
fn heard(analysis: &Analysis) -> [f64; VOICES] {
    let live = 1.0 - analysis.idle.clamp(0.0, 1.0) as f64;
    let drum = |v: usize| {
        let onset = &analysis.onsets[v];
        let recent: f64 = (0..4)
            .map(|k| onset.hits[k] as f64 * (-(onset.ages[k] as f64) / DRUM_HOLD).exp())
            .sum();
        (recent / DRUM_FULL).min(1.0) * live
    };
    [
        drum(0),
        drum(1),
        drum(2),
        smoothstep(0.08, 0.7, analysis.bassline as f64) * live,
        smoothstep(0.05, 0.6, analysis.melody as f64) * live,
    ]
}

pub struct Fall {
    roots: [C; VOICES],
    /// Each voice's presence, and the first of the two lags it comes through.
    lag: [f64; VOICES],
    presence: [f64; VOICES],
    weights: [f64; VOICES],
    /// How far the view has fallen since the last wrap, as a log of scale,
    /// and how many wraps there have been.
    fall: f64,
    wraps: u32,
    /// Seconds of the picture's own time, which reactivity slows.
    clock: f64,
    /// The analyzer's clock when last seen.
    phase: f32,
    params: [[f32; 4]; PARAMS],
}

impl Fall {
    pub fn new() -> Fall {
        let mut fall = Fall {
            roots: roots(),
            lag: [0.0; VOICES],
            presence: [0.0; VOICES],
            weights: [1.0; VOICES],
            fall: 0.0,
            wraps: 0,
            clock: 0.0,
            phase: 0.0,
            params: [[0.0; 4]; PARAMS],
        };
        fall.weigh(1.0, 1.0);
        fall.pack();
        fall
    }

    /// Set the weights from the voices' presence. `heft` is how much weight
    /// a present voice puts on (the shaders' `fracHeft`), and `idle` how far
    /// nothing is playing.
    fn weigh(&mut self, heft: f64, idle: f64) {
        let sum: f64 = self.presence.iter().map(|p| FLOOR + p).sum();
        let wander = WANDER_LIVE + (WANDER_IDLE - WANDER_LIVE) * idle;
        let mut w = [0.0; VOICES];
        for (v, w) in w.iter_mut().enumerate() {
            let share = (FLOOR + self.presence[v]) / sum;
            // Each voice wanders at its own unhurried rate.
            let turn = self.clock * (0.031 + 0.011 * v as f64) + 1.7 * v as f64;
            *w = SWING * heft * (VOICES as f64 * share - 1.0) + wander * (TAU * turn).sin();
        }
        // The wandering moves weight between the roots and adds none.
        let mean = w.iter().sum::<f64>() / VOICES as f64;
        for (weight, w) in self.weights.iter_mut().zip(w) {
            *weight = (1.0 + w - mean).clamp(LIGHTEST, HEAVIEST);
        }
        // What the limits added or took away comes off, or goes on, the
        // rest, each by how far it is from the limit on that side, so that
        // the total stays put and no weight jumps.
        let over = self.weights.iter().sum::<f64>() - TOTAL;
        let room = |w: f64| if over > 0.0 { w - LIGHTEST } else { HEAVIEST - w };
        let rooms: f64 = self.weights.iter().map(|&w| room(w)).sum();
        for weight in &mut self.weights {
            *weight -= over * room(*weight) / rooms;
        }
    }

    /// Work out `params` for the weights and the fall as they stand.
    fn pack(&mut self) {
        let b = linearizer(&self.roots, &self.weights);
        let (w, r) = (self.weights.map(|w| w as f32), self.roots);
        let pair = |a: C, b: C| [a.re as f32, a.im as f32, b.re as f32, b.im as f32];
        let sway = SWAY * (TAU * self.clock * 0.013).sin();
        self.params = [
            [w[0], w[1], w[2], w[3]],
            [w[4], self.fall as f32, self.wraps as f32, sway as f32],
            pair(b[2], b[3]),
            pair(b[4], b[5]),
            pair(b[6], b[7]),
            pair(b[8], C::ZERO),
            pair(r[0], r[1]),
            pair(r[2], r[3]),
            pair(r[4], C::ZERO),
            [0.0; 4],
        ];
    }
}

impl Driver for Fall {
    fn update(&mut self, analysis: &Analysis, dt: f32) {
        let dt = dt.max(0.0) as f64;
        let react = analysis.reactivity.clamp(0.0, 1.0) as f64;
        let pace = 0.5 + 0.5 * react;
        self.clock += dt * pace;

        // Two equal lags in a row, stepped exactly, so that the frame rate
        // does not come into it.
        let heard = heard(analysis);
        let keep = (-dt / SLOW).exp();
        for (v, &h) in heard.iter().enumerate() {
            self.presence[v] = h + (self.presence[v] - h) * keep + (self.lag[v] - h) * (dt / SLOW) * keep;
            self.lag[v] = h + (self.lag[v] - h) * keep;
        }
        self.weigh(0.67 + 0.66 * react, analysis.idle.clamp(0.0, 1.0) as f64);

        let dphase = (analysis.phase - self.phase).clamp(0.0, 0.2) as f64;
        self.phase = analysis.phase;
        self.fall += (FALL * dt + FALL_LOUD * dphase) * pace;
        // One wrap ratio further in, the picture is the same one step of
        // the map later.
        let ratio = ln_ratio();
        while self.fall >= ratio {
            self.fall -= ratio;
            self.wraps = (self.wraps + 1) % WRAP_COUNT;
        }
        self.pack();
    }

    fn params(&self) -> [[f32; 4]; PARAMS] {
        self.params
    }

    fn take_data(&mut self) -> Option<&[f32]> {
        None
    }

    fn resend(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn newton(z: C, roots: &[C; VOICES], w: &[f64; VOICES]) -> C {
        let sum = roots
            .iter()
            .zip(w)
            .fold(C::ZERO, |sum, (&r, &w)| sum + C::ONE.scale(w) / (z - r));
        z - C::ONE / sum
    }

    /// The same step in u = 1/z.
    fn newton_u(u: C, roots: &[C; VOICES], w: &[f64; VOICES]) -> C {
        let t = roots
            .iter()
            .zip(w)
            .fold(C::ZERO, |t, (&r, &w)| t + C::ONE.scale(w) / (C::ONE - r * u));
        u * t / (t - C::ONE)
    }

    fn series(b: &[C; ORDER + 1], zeta: C) -> C {
        b.iter().rev().fold(C::ZERO, |u, &bn| u * zeta + bn)
    }

    const UNEVEN: [f64; VOICES] = [0.7, 1.8, 0.75, 1.1, 0.65];
    /// As uneven as the weights get: one voice alone, as heavy as it can be.
    const ALONE: [f64; VOICES] = [0.64, 0.64, 0.72, 0.64, 2.36];

    #[test]
    fn the_step_in_u_is_the_step_in_z() {
        let roots = roots();
        let u = C::polar(0.21, 1.9);
        let a = newton_u(u, &roots, &UNEVEN);
        let b = C::ONE / newton(C::ONE / u, &roots, &UNEVEN);
        assert!((a - b).abs() < 1e-14);
    }

    #[test]
    fn infinity_pushes_away_by_the_wrap_ratio() {
        let roots = roots();
        let total: f64 = UNEVEN.iter().sum();
        let u = C::polar(1e-7, 0.7);
        let pushed = newton_u(u, &roots, &UNEVEN).abs() / u.abs();
        assert!((pushed - total / (total - 1.0)).abs() < 1e-6);
    }

    /// One step of the map from u(zeta) lands on u(L zeta): the picture one
    /// wrap further in is the same picture a step later. Checked out to the
    /// corner of a 16:9 picture (|zeta| = 0.3), where a hundred-thousandth
    /// is a fiftieth of a pixel at 3840x2160, and well beyond.
    #[test]
    fn a_wrap_is_one_step_of_the_map() {
        let roots = roots();
        for w in [[1.0; VOICES], UNEVEN, ALONE] {
            let total: f64 = w.iter().sum();
            assert!((total - TOTAL).abs() < 1e-12);
            let lam = total / (total - 1.0);
            let b = linearizer(&roots, &w);
            for (reach, tolerance) in [(0.3, 1e-5), (0.5, 6e-4)] {
                for turn in 0..24 {
                    let zeta = C::polar(reach, TAU * turn as f64 / 24.0);
                    let stepped = newton_u(series(&b, zeta.scale(1.0 / lam)), &roots, &w);
                    let wrapped = series(&b, zeta);
                    assert!(
                        (stepped - wrapped).abs() < tolerance * reach,
                        "{w:?} at {reach}: {}",
                        (stepped - wrapped).abs() / reach
                    );
                }
            }
        }
    }

    fn silence() -> Analysis {
        Analysis::new()
    }

    /// The weights share out five between them whatever is playing, so the
    /// wrap ratio stays at 5/4, and none goes where its basin breaks up.
    #[test]
    fn the_weights_stay_in_bounds() {
        let mut fall = Fall::new();
        let mut reached = (f64::MAX, f64::MIN);
        for step in 0..4000 {
            fall.clock = step as f64 * 0.37;
            for (v, presence) in fall.presence.iter_mut().enumerate() {
                *presence = ((step * (v + 3)) % 7) as f64 / 6.0;
            }
            fall.weigh(1.33, (step % 2) as f64);
            let total: f64 = fall.weights.iter().sum();
            assert!((total - TOTAL).abs() < 1e-9, "{total}");
            for &w in &fall.weights {
                assert!((LIGHTEST - 1e-9..=HEAVIEST + 1e-9).contains(&w), "{w}");
                reached = (reached.0.min(w), reached.1.max(w));
            }
        }
        // And the test went where the lower limit matters.
        assert!(reached.0 < LIGHTEST + 0.01 && reached.1 > 1.5, "{reached:?}");
    }

    /// The fall goes on in silence, wraps, and stays within one wrap.
    #[test]
    fn the_fall_wraps() {
        let analysis = silence();
        let mut fall = Fall::new();
        let mut wraps = 0;
        for _ in 0..(120.0 * 60.0) as usize {
            let before = fall.wraps;
            fall.update(&analysis, 1.0 / 60.0);
            wraps += (fall.wraps != before) as u32;
            assert!((0.0..ln_ratio()).contains(&fall.fall));
        }
        assert!(wraps >= 10, "{wraps} wraps in two minutes");
    }

    /// The same twenty seconds at 60 and at 240 frames a second end in the
    /// same place.
    #[test]
    fn the_frame_rate_does_not_come_into_it() {
        let analysis = silence();
        let run = |fps: f64| {
            let mut fall = Fall::new();
            for _ in 0..(20.0 * fps) as usize {
                fall.update(&analysis, (1.0 / fps) as f32);
            }
            (fall.wraps as f64 * ln_ratio() + fall.fall, fall.weights)
        };
        let (a, wa) = run(60.0);
        let (b, wb) = run(240.0);
        assert!((a - b).abs() < 2e-3, "{a} and {b}");
        assert!(wa.iter().zip(wb).all(|(a, b)| (a - b).abs() < 1e-3));
    }
}
