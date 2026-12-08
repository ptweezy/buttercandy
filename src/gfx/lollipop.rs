//! Lollipop's fall into a Julia set, steered by the harmony.
//!
//! The picture is the Julia set of z -> z^2 + c, seen from a fixed point z*
//! of the map that pushes its neighbours away. Measured from z*, the map is
//!
//!   g(v) = L v + v^2,   L = 2 z*   (the multiplier),
//!
//! and close to z* it is all but v -> L v: a small zoom and a turn. There is
//! one way of bending the plane, a function P with P(u) = u + b2 u^2 + ...,
//! that makes it exactly that everywhere:
//!
//!   P(L u) = g(P(u)).
//!
//! Seen through P the set is carried onto itself by u -> L u: a spiral with
//! an exact wrap, however far in the eye goes. So the shader never iterates
//! a point close to z*. It turns each pixel's u by a whole power of L into
//! one thin ring of the plane, |u| just under `r0`, where the series for P
//! converges fast, and starts iterating g from there: no pixel is deeper than
//! one ring, and 32-bit floats do for any depth.
//!
//! This driver keeps what the shader cannot:
//!
//! - where the harmony sits, followed slowly, and the multiplier that goes
//!   with it (`multiplier`): a closed path just outside the Mandelbrot set,
//!   beside the disc of period 2, where the Julia sets are two-armed spirals
//!   of lace;
//! - the fall: the zoom and the turn since the last wrap, in 64 bits. It is
//!   wrapped by the multiplier of the moment, so the picture never jumps and
//!   a change of key only winds the spiral tighter or looser about a ring
//!   near the edge of the picture;
//! - the series for P at this multiplier, and the ring it is good in;
//! - the lowest point of the channel between the arms, from which the
//!   shader counts its ropes of candy (`Chart::lowest`).
//!
//! `BUTTERCANDY_KEY=<0..1>` holds the key at one place on the circle of
//! fifths whatever is heard, for looking at one shape.
//!
//! The functions P are those of G. Koenigs ("Recherches sur les integrales
//! de certaines equations fonctionnelles", 1884) and H. Poincare ("Sur une
//! classe nouvelle de transcendantes uniformes", 1890). The smooth count of
//! steps is the potential of A. Douady and J. Hubbard ("Etude dynamique des
//! polynomes complexes", 1984). The distance estimate the shader shades by
//! is the one set out for Julia sets by J. Milnor ("Dynamics in One Complex
//! Variable", third edition, 2006, appendix H), which R. P. Munafo's Mu-Ency
//! credits to W. Thurston.
//!
//! The start of the shader's `place` is repeated in the tests here in 32
//! bits (`shader_start`), against the 64-bit one: change them together.

use std::f64::consts::{PI, TAU};
use std::ops::{Add, Div, Mul, Sub};

use super::driver::{Driver, PARAMS};
use crate::audio::analysis::Analysis;

/// Terms of the series for P that the shader gets (b1 = 1 is not sent).
const TERMS: usize = 13;
/// Terms worked out, to see how far the ones not sent can be neglected.
const TAIL: usize = 40;
/// How much of |u| the terms not sent may come to, at the ring.
const NEGLECT: f64 = 2e-6;
/// The shader's bailout: |z|^2 beyond which a point has left (BAIL in
/// lollipop.wgsl).
const BAIL: f64 = 1e4;
/// Screen units to units of u at the start of a wrap. The ring where a
/// change of key moves the picture least (|u| about a half) then sits near
/// the top and bottom edges of the picture.
const SPAN: f64 = 0.5;
/// The fall, in e-folds a second and to each unit of the music's own clock.
/// Slow: every rope on screen moves with it.
const FALL: f64 = 0.027;
const FALL_PHASE: f64 = 0.0105;
/// How fast the key followed is drawn to the harmony heard, per second, and
/// the fastest it goes, in turns of the circle a second. A step in key winds
/// or unwinds every coil between the edge of the picture and its centre, so
/// the picture moves many times faster than the key does: a far-off chord is
/// come to over a quarter of a minute, not at once.
const FOLLOW: f64 = 0.9;
const SLEW: f64 = 0.012;
/// In silence the analyser lets the harmony wander round the circle faster
/// than a shape should change. The key then goes round by itself, this many
/// times a second.
const DRIFT: f64 = 0.008;
/// The kick's push into the fall, in e-folds, at full reactivity.
const PUSH: f64 = 0.0045;

/// A complex number.
#[derive(Clone, Copy, Debug, PartialEq)]
struct C {
    re: f64,
    im: f64,
}

impl C {
    const ZERO: C = C { re: 0.0, im: 0.0 };
    const ONE: C = C { re: 1.0, im: 0.0 };

    const fn new(re: f64, im: f64) -> C {
        C { re, im }
    }

    fn polar(r: f64, th: f64) -> C {
        C::new(r * th.cos(), r * th.sin())
    }

    /// |z| squared.
    fn norm(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    fn abs(self) -> f64 {
        self.norm().sqrt()
    }

    fn scale(self, k: f64) -> C {
        C::new(self.re * k, self.im * k)
    }
}

impl Add for C {
    type Output = C;
    fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
}

impl Sub for C {
    type Output = C;
    fn sub(self, o: C) -> C {
        C::new(self.re - o.re, self.im - o.im)
    }
}

impl Mul for C {
    type Output = C;
    fn mul(self, o: C) -> C {
        C::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}

impl Div for C {
    type Output = C;
    fn div(self, o: C) -> C {
        let n = o.norm();
        C::new(
            (self.re * o.re + self.im * o.im) / n,
            (self.im * o.re - self.re * o.im) / n,
        )
    }
}

/// The multiplier for a place on the circle of fifths, `key` in 0..1 and
/// cyclic, as (log of its size, its turn beyond a half turn).
///
/// A multiplier of size 1 puts c on the edge of the Mandelbrot set's main
/// body, and one just over 1, turning by nearly a half, puts it beside the
/// disc of period 2 (c = L/2 - L^2/4 is near -3/4). There the set is dust
/// strung along two arms that spiral into z*, and how tightly they wind is
/// turn / log size. The path is a loop in that pocket: once round it the
/// arms go from a few broad coils to many fine ones and back, and the lace
/// on them from open rosettes to a close braid. Every multiplier on it is
/// bigger than 1, so z* always repels, and outside the disc of period 2, so
/// the set has no inside for a pixel to be lost in.
fn multiplier(key: f64) -> (f64, f64) {
    let a = TAU * key;
    let log_size = 0.068 + 0.026 * a.cos();
    // The disc of period 2 reaches this far round from the half turn.
    let edge = (log_size * (0.5 - log_size)).sqrt();
    (log_size, -edge * (1.27 + 0.20 * a.sin()))
}

/// The coefficients b1..b[TAIL] of P for multiplier `lam` (b[0] is unused).
/// Putting the series into P(L u) = L P(u) + P(u)^2 and matching powers:
/// b_n (L^n - L) = the sum of b_i b_(n-i).
fn series(lam: C) -> [C; TAIL + 1] {
    let mut b = [C::ZERO; TAIL + 1];
    b[1] = C::ONE;
    let mut power = lam;
    for n in 2..=TAIL {
        power = power * lam;
        let mut sum = C::ZERO;
        for i in 1..n {
            sum = sum + b[i] * b[n - i];
        }
        b[n] = sum / (power - lam);
    }
    b
}

/// The biggest |u| at which the terms of P and of its slope beyond `TERMS`
/// come to less than `NEGLECT` of the first.
fn ring_radius(b: &[C; TAIL + 1]) -> f64 {
    let lost = |r: f64| {
        (TERMS + 1..=TAIL)
            .map(|n| n as f64 * b[n].abs() * r.powi(n as i32 - 1))
            .sum::<f64>()
    };
    let (mut lo, mut hi) = (1e-4f64, 4.0f64);
    for _ in 0..48 {
        let mid = (lo * hi).sqrt();
        if lost(mid) < NEGLECT {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// The plane as P bends it, for one multiplier: what the shader is sent.
struct Chart {
    lam: C,
    log_size: f64,
    /// The multiplier's turn, less a half turn.
    turn: f64,
    /// The ring: |u| from r0 / |L| up to r0.
    r0: f64,
    /// b2 r0, b3 r0^2, ...: the series in u / r0.
    a: [C; TERMS - 1],
}

impl Chart {
    fn new(log_size: f64, turn: f64) -> Chart {
        let lam = C::polar(log_size.exp(), PI + turn);
        let b = series(lam);
        let r0 = ring_radius(&b);
        let mut a = [C::ZERO; TERMS - 1];
        let mut power = 1.0;
        for (n, a) in a.iter_mut().enumerate() {
            power *= r0;
            *a = b[n + 2].scale(power);
        }
        Chart {
            lam,
            log_size,
            turn,
            r0,
            a,
        }
    }

    /// The point u = exp(lu + i phi), turned into the ring: P of it less z*,
    /// the slope of that against u, and how many times L it was divided by.
    fn start(&self, lu: f64, phi: f64) -> (C, C, f64) {
        let k = ((lu - self.r0.ln()) / self.log_size).ceil();
        let t = C::polar(
            (lu - k * self.log_size - self.r0.ln()).exp(),
            phi - k * (PI + self.turn),
        );
        let mut s = self.a[TERMS - 2];
        let mut ds = s.scale(TERMS as f64);
        for n in (0..TERMS - 2).rev() {
            s = s * t + self.a[n];
            ds = ds * t + self.a[n].scale(n as f64 + 2.0);
        }
        s = s * t + C::ONE;
        ds = ds * t + C::ONE;
        // The slope against the u asked for, which is L^k times the one in
        // the ring.
        let back = C::polar((-k * self.log_size).exp(), -k * (PI + self.turn));
        (t.scale(self.r0) * s, ds * back, k)
    }

    /// Follow u = exp(lu + i phi) until it leaves, `cap` steps at most: the
    /// smooth count of steps it took, and its distance from the set in the
    /// units of u, as the shader finds them.
    fn escape(&self, lu: f64, phi: f64, cap: u32) -> Option<(f64, f64)> {
        let (mut v, mut d, k) = self.start(lu, phi);
        let zs = self.lam.scale(0.5);
        for n in 0..cap {
            let z = zs + v;
            let m = z.norm();
            if m > BAIL {
                return Some((
                    n as f64 + 1.0 - (0.5 * m.ln() / (0.5 * BAIL.ln())).log2() - k,
                    m.sqrt() * 0.5 * m.ln() / d.abs(),
                ));
            }
            d = z.scale(2.0) * d;
            v = v * (v + self.lam);
        }
        None
    }

    /// What the ropes are bands of: the count of steps a point takes to
    /// leave, plus what the multiplier would have added to it between the
    /// centre and there. Unchanged by u -> L u.
    fn band(&self, lu: f64, phi: f64) -> f64 {
        match self.escape(lu, phi, 600) {
            Some((count, _)) => count + lu / self.log_size,
            None => f64::INFINITY,
        }
    }

    /// The least `band` anywhere: the bottom of the channel between the
    /// arms. One ring holds every value there is, so that is where it is
    /// looked for: all round it, and then closer and closer about the best.
    fn lowest(&self) -> f64 {
        const ROUND: usize = 200;
        let lr = self.r0.ln();
        let mut best = (f64::INFINITY, 0.0, 0.0);
        for i in 0..ROUND {
            for j in 0..2 {
                let lu = lr - self.log_size * (j as f64 + 0.5) / 2.0;
                let phi = TAU * i as f64 / ROUND as f64;
                let b = self.band(lu, phi);
                if b < best.0 {
                    best = (b, lu, phi);
                }
            }
        }
        let mut step = TAU / ROUND as f64;
        while step > 1e-7 {
            let mut moved = false;
            for (dl, dp) in [(step, 0.0), (-step, 0.0), (0.0, step), (0.0, -step)] {
                let b = self.band(best.1 + dl, best.2 + dp);
                if b < best.0 {
                    best = (b, best.1 + dl, best.2 + dp);
                    moved = true;
                }
            }
            if !moved {
                step *= 0.5;
            }
        }
        best.0
    }
}

/// The kick's push, as the shaders' `kickSum` has it.
fn kick_sum(analysis: &Analysis) -> f32 {
    let react = analysis.reactivity.clamp(0.0, 1.0);
    let rise = 0.06 * (1.0 + 2.5 * (1.0 - react));
    let kick = &analysis.onsets[0];
    let sum: f32 = (0..4)
        .map(|k| {
            let age = kick.ages[k];
            let t = (age / rise).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t) * (-(age - rise).max(0.0) / 0.20).exp() * kick.hits[k]
        })
        .sum();
    (sum * (0.35 + 0.65 * react)).min(1.0)
}

/// A number from the environment, for looking at one thing at a time.
fn env_number(name: &str) -> Option<f64> {
    std::env::var(name).ok()?.trim().parse().ok()
}

pub struct Swirl {
    /// Where the harmony is taken to sit, 0..1 round the circle of fifths:
    /// what the analyser hears, followed slowly. `None` until the first
    /// frame, which starts on what is heard.
    key: Option<f64>,
    /// The zoom (e-folds) and the turn (radians) since the last wrap.
    zoom: f64,
    turn: f64,
    /// The music's clock when it was last read.
    phase: f32,
    chart: Chart,
    /// The key the chart and `lowest` were worked out for.
    charted: f64,
    lowest: f64,
    /// A key to hold whatever is heard (`BUTTERCANDY_KEY`).
    pinned: Option<f64>,
    params: [[f32; 4]; PARAMS],
}

impl Default for Swirl {
    fn default() -> Self {
        Self::new()
    }
}

impl Swirl {
    pub fn new() -> Self {
        let (log_size, turn) = multiplier(0.0);
        let chart = Chart::new(log_size, turn);
        let lowest = chart.lowest();
        let mut swirl = Self {
            key: None,
            zoom: 0.0,
            turn: 0.0,
            phase: 0.0,
            chart,
            charted: 0.0,
            lowest,
            pinned: env_number("BUTTERCANDY_KEY").map(|k| k.rem_euclid(1.0)),
            params: [[0.0; 4]; PARAMS],
        };
        swirl.pack(0.0);
        swirl
    }

    /// Fall `by` e-folds while the key goes from `from` by `moved` (the
    /// chart is already that of where it ends), and wrap on the way. A wrap
    /// takes one multiplier off the view, which changes nothing that can be
    /// seen so long as it is the multiplier of the instant the wrap falls
    /// due. Taking the frame's instead would leave the view depending, a
    /// little, on where the frames fall.
    fn advance(&mut self, by: f64, from: f64, moved: f64) {
        if by > 0.0 {
            // Through the frame (0 to 1) the zoom and the log of the
            // multiplier's size both go as near as makes no difference in
            // straight lines: a wrap is due where they meet.
            let start = multiplier(from).0;
            let closing = by - (self.chart.log_size - start);
            let mut done = 0.0;
            loop {
                let size = start + (self.chart.log_size - start) * done;
                let at = done + (size - self.zoom) / closing;
                if closing <= 0.0 || at > 1.0 {
                    break;
                }
                let at = at.max(done);
                self.zoom = 0.0;
                self.turn -= PI + multiplier(from + moved * at).1;
                done = at;
            }
            self.zoom += by * (1.0 - done);
        }
        // (A key that moves with no fall can still leave the zoom past a
        // wrap.)
        while self.zoom >= self.chart.log_size {
            self.zoom -= self.chart.log_size;
            self.turn -= PI + self.chart.turn;
        }
        self.turn = self.turn.rem_euclid(TAU);
    }

    /// What multiplies a place on screen to give its u, with the kick's
    /// `push` added to the fall for this frame only.
    fn view(&self, push: f64) -> C {
        C::polar(SPAN * (-self.zoom - push).exp(), -self.turn)
    }

    fn pack(&mut self, push: f64) {
        let c = &self.chart;
        let m = self.view(push);
        self.params[0] = [m.re as f32, m.im as f32, c.lam.re as f32, c.lam.im as f32];
        self.params[1] = [c.log_size as f32, c.turn as f32, c.r0 as f32, c.r0.ln() as f32];
        self.params[2] = [self.lowest as f32, 0.0, 0.0, 0.0];
        for (i, a) in c.a.iter().enumerate() {
            self.params[4 + i / 2][i % 2 * 2] = a.re as f32;
            self.params[4 + i / 2][i % 2 * 2 + 1] = a.im as f32;
        }
    }
}

impl Driver for Swirl {
    fn update(&mut self, analysis: &Analysis, dt: f32) {
        let react = analysis.reactivity.clamp(0.0, 1.0) as f64;
        let dt = dt as f64;

        // The key: the short way round to the harmony heard, and round by
        // itself when there is nothing to hear.
        let heard = analysis.harmony as f64;
        let (from, moved) = match (self.pinned, self.key) {
            (Some(pinned), _) => (pinned, 0.0),
            (None, None) => (heard.rem_euclid(1.0), 0.0),
            (None, Some(key)) => {
                let idle = analysis.idle.clamp(0.0, 1.0) as f64;
                let gap = heard - key;
                let pull = ((gap - gap.round()) * (1.0 - (-dt * FOLLOW).exp())).clamp(-SLEW * dt, SLEW * dt);
                (key, pull * (1.0 - idle) + DRIFT * dt * idle)
            }
        };
        let key = (from + moved).rem_euclid(1.0);
        if self.key.is_none() {
            self.phase = analysis.phase;
        }
        self.key = Some(key);
        if key != self.charted {
            let (log_size, turn) = multiplier(key);
            self.chart = Chart::new(log_size, turn);
            self.lowest = self.chart.lowest();
            self.charted = key;
        }

        // The fall: steady, and faster when the music is louder.
        let pace = 0.5 + 0.5 * react;
        let dphase = (analysis.phase - self.phase).clamp(0.0, 0.2) as f64;
        self.phase = analysis.phase;
        self.advance((FALL * dt + FALL_PHASE * dphase) * pace, from, moved);

        self.pack(PUSH * (0.35 + 0.65 * react) * kick_sum(analysis) as f64);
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

    /// Keys all round the circle.
    fn keys(n: usize) -> impl Iterator<Item = f64> {
        (0..n).map(move |i| i as f64 / n as f64)
    }

    fn chart_for(key: f64) -> Chart {
        let (log_size, turn) = multiplier(key);
        Chart::new(log_size, turn)
    }

    /// P(u) less z*, from all the terms worked out.
    fn bend(b: &[C; TAIL + 1], u: C) -> C {
        (1..=TAIL).rev().fold(C::ZERO, |sum, n| (sum + b[n]) * u)
    }

    #[test]
    fn the_series_makes_the_map_a_zoom_and_a_turn() {
        for key in keys(12) {
            let chart = chart_for(key);
            let b = series(chart.lam);
            for i in 0..24 {
                // Across the ring: P(L u) = g(P(u)).
                let u = C::polar(chart.r0 / chart.lam.abs(), TAU * i as f64 / 24.0);
                let v = bend(&b, u);
                let stepped = v * (v + chart.lam);
                let through = bend(&b, u * chart.lam);
                assert!(
                    (stepped - through).abs() < 1e-9 * u.abs(),
                    "key {key}: {stepped:?} vs {through:?}"
                );
                // And the terms the shader gets are enough of them there.
                let (sent, _, k) = chart.start(
                    (u * chart.lam).abs().ln() - 1e-9,
                    TAU * i as f64 / 24.0 + PI + chart.turn,
                );
                assert_eq!(k, 0.0);
                assert!(
                    (sent - through).abs() < 2.0 * NEGLECT * chart.r0,
                    "key {key}: {sent:?} vs {through:?}"
                );
            }
        }
    }

    #[test]
    fn every_key_is_outside_the_set() {
        let mut rings = (f64::INFINITY, 0.0f64);
        for key in keys(360) {
            let (log_size, turn) = multiplier(key);
            // z* repels, and c is clear of the disc of period 2.
            assert!(log_size > 0.03, "key {key}: {log_size}");
            let edge = (log_size * (0.5 - log_size)).sqrt();
            assert!(turn.abs() > 1.05 * edge, "key {key}: {turn} vs {edge}");
            // So the point every bounded orbit would have to catch leaves.
            let lam = C::polar(log_size.exp(), PI + turn);
            let c = lam.scale(0.5) - (lam * lam).scale(0.25);
            let mut z = C::ZERO;
            let left = (0..400).find(|_| {
                z = z * z + c;
                z.norm() > BAIL
            });
            assert!(left.is_some(), "key {key}: c = {c:?} does not leave");
            let chart = Chart::new(log_size, turn);
            rings = (rings.0.min(chart.r0), rings.1.max(chart.r0));
        }
        // The ring is a sensible size all the way round: the shader's
        // series is good there, and the ring is not so small that the points
        // in it take long to get anywhere.
        assert!(rings.0 > 0.1 && rings.1 < 0.5, "{rings:?}");
    }

    #[test]
    fn nothing_shows_where_the_ring_closes() {
        for key in keys(12) {
            let chart = chart_for(key);
            let lr = chart.r0.ln();
            for i in 0..48 {
                let phi = TAU * (i as f64 + 0.37) / 48.0;
                // Either side of the edge of the ring, where one side starts
                // a whole multiplier further in than the other.
                let (Some(inside), Some(outside)) =
                    (chart.escape(lr - 1e-7, phi, 600), chart.escape(lr + 1e-7, phi, 600))
                else {
                    continue;
                };
                assert!(chart.start(lr - 1e-7, phi).2 + 1.0 == chart.start(lr + 1e-7, phi).2);
                // How far apart the two put the same rope, and the set
                // itself, as a part of the way to the centre: a pixel is a
                // thousandth of that, at its smallest.
                let slip = (inside.0 - outside.0).abs() * inside.1 * std::f64::consts::LN_2;
                assert!(slip < 1e-5 * chart.r0, "key {key}, count: {inside:?} vs {outside:?}");
                assert!(
                    (inside.1 - outside.1).abs() < 2e-4 * inside.1 + 2e-6 * chart.r0,
                    "key {key}, distance: {inside:?} vs {outside:?}"
                );
            }
        }
    }

    #[test]
    fn a_wrap_changes_nothing() {
        let mut swirl = Swirl::new();
        swirl.zoom = swirl.chart.log_size - 1e-9;
        swirl.turn = 1.3;
        let chart = chart_for(0.0);
        let ps = C::new(0.31, -0.22);
        let place = |swirl: &Swirl| {
            let u = ps * swirl.view(0.0);
            (u.abs().ln(), u.im.atan2(u.re))
        };
        let (lu, phi) = place(&swirl);
        let before = (chart.band(lu, phi), chart.escape(lu, phi, 600).unwrap().1);
        swirl.advance(2e-9, 0.0, 0.0);
        assert!(swirl.zoom < 1e-8, "{}", swirl.zoom);
        let (lu, phi) = place(&swirl);
        let after = (chart.band(lu, phi), chart.escape(lu, phi, 600).unwrap().1);
        // The band is the same; the distance, in units of u, is one
        // multiplier bigger, as the view is.
        assert!((before.0 - after.0).abs() < 1e-6, "{before:?} vs {after:?}");
        assert!(
            (after.1 / before.1 / chart.log_size.exp() - 1.0).abs() < 1e-6,
            "{before:?} vs {after:?}"
        );
    }

    #[test]
    fn the_ropes_are_counted_from_the_bottom_of_the_channel() {
        for key in keys(8) {
            let chart = chart_for(key);
            let low = chart.lowest();
            assert!(low.is_finite());
            // Nowhere is lower, on a grid finer than the search began with.
            for i in 0..720 {
                for j in 0..8 {
                    let lu = chart.r0.ln() - chart.log_size * j as f64 / 8.0;
                    let b = chart.band(lu, TAU * i as f64 / 720.0);
                    assert!(b > low - 1e-6, "key {key}: {b} under {low}");
                }
            }
        }
    }

    #[test]
    fn neighbouring_keys_give_neighbouring_pictures() {
        // Which rope each point of a grid over the picture is on (26 is
        // ROPES in lollipop.wgsl), in one key and in the next, for the ropes
        // broad enough to be drawn as ropes. A step in key winds the spiral
        // a little, the more the nearer the centre: it moves a point a small
        // part of a rope as a rule and never many ropes, and it moves the
        // floor the ropes are counted from hardly at all.
        let step = 1.0 / 3600.0;
        let (mut most, mut sum, mut floor) = (0.0f64, 0.0f64, 0.0f64);
        let mut looked_at = 0;
        for key in keys(360) {
            let (a, b) = (chart_for(key), chart_for(key + step));
            let (la, lb) = (a.lowest(), b.lowest());
            floor = floor.max((la * a.log_size - lb * b.log_size).abs() * 26.0);
            for i in 0..100 {
                let ps = C::new(-1.7 + 3.4 * (i % 10) as f64 / 9.0, -0.95 + 1.9 * (i / 10) as f64 / 9.0);
                let u = ps.scale(SPAN);
                let (lu, phi) = (u.abs().ln(), u.im.atan2(u.re));
                let ra = (a.band(lu, phi) - la) * 26.0 * a.log_size;
                let rb = (b.band(lu, phi) - lb) * 26.0 * b.log_size;
                if ra < 5.0 && rb < 5.0 {
                    most = most.max((ra - rb).abs());
                    sum += (ra - rb).abs();
                    looked_at += 1;
                }
            }
        }
        let mean = sum / looked_at as f64;
        assert!(looked_at > 10_000, "{looked_at}");
        assert!(mean < 0.02 && most < 2.5 && floor < 0.03, "{mean} {most} {floor}");
    }

    #[test]
    fn a_far_chord_is_come_to_slowly() {
        let mut analysis = Analysis::new();
        analysis.idle = 0.0;
        analysis.harmony = 0.1;
        let mut swirl = Swirl::new();
        swirl.pinned = None;
        swirl.update(&analysis, 1.0 / 60.0);
        analysis.harmony = 0.9;
        for _ in 0..300 {
            swirl.update(&analysis, 1.0 / 60.0);
        }
        // The short way round, and no faster than SLEW.
        let key = swirl.key.unwrap();
        assert!((key - (0.1 - 5.0 * SLEW)).abs() < 1e-6, "{key}");
        // And all the way there in the end, to stay.
        for _ in 0..3000 {
            swirl.update(&analysis, 1.0 / 60.0);
        }
        assert!((swirl.key.unwrap() - 0.9).abs() < 1e-6, "{:?}", swirl.key);
    }

    fn fall(fps: f32, seconds: f32) -> Swirl {
        let mut analysis = Analysis::new();
        analysis.reactivity = 0.5;
        analysis.idle = 0.0;
        analysis.harmony = 0.2;
        let mut swirl = Swirl::new();
        swirl.pinned = None;
        let frames = (seconds * fps).round() as usize;
        for i in 0..=frames {
            let t = i as f32 / fps;
            // A chord change part of the way through.
            analysis.harmony = if t < 2.0 { 0.2 } else { 0.45 };
            analysis.phase = 1.3 * t;
            swirl.update(&analysis, if i == 0 { 0.0 } else { 1.0 / fps });
        }
        swirl
    }

    #[test]
    fn the_fall_does_not_depend_on_the_frame_rate() {
        let slow = fall(60.0, 8.0);
        for fps in [144.0, 240.0] {
            let fast = fall(fps, 8.0);
            let (a, b) = (slow.view(0.0), fast.view(0.0));
            // The same key, and the same view up to a whole wrap or so of
            // difference in when each last wrapped: compare where a point of
            // the screen falls in the ring.
            assert!(
                (slow.key.unwrap() - fast.key.unwrap()).abs() < 2e-3,
                "{fps}: key {:?} vs {:?}",
                slow.key,
                fast.key
            );
            let ring = |m: C, chart: &Chart| {
                let lu = m.abs().ln();
                let k = ((lu - chart.r0.ln()) / chart.log_size).ceil();
                let turn = (m.im.atan2(m.re) - k * (PI + chart.turn)).rem_euclid(TAU);
                (lu - k * chart.log_size, turn)
            };
            let (ra, mut rb) = (ring(a, &slow.chart), ring(b, &fast.chart));
            // (Either side of the edge of the ring is the same place.)
            let wraps = ((ra.0 - rb.0) / slow.chart.log_size).round();
            rb = (
                rb.0 + wraps * slow.chart.log_size,
                rb.1 + wraps * (PI + slow.chart.turn),
            );
            // (What is left is the chord change itself, which is heard a
            // frame late at worst.)
            let gap = (ra.1 - rb.1 + PI).rem_euclid(TAU) - PI;
            assert!(
                (ra.0 - rb.0).abs() < 1e-3 && gap.abs() < 2e-3,
                "{fps}: {ra:?} vs {rb:?}"
            );
        }
    }

    #[test]
    fn falls_for_an_hour_and_stays_in_range() {
        let mut analysis = Analysis::new();
        analysis.reactivity = 1.0;
        let mut swirl = Swirl::new();
        swirl.pinned = None;
        let mut wraps = 0;
        let mut zoom = swirl.zoom;
        for i in 0..216_000 {
            // One frame in thirty, so an hour is not a long test.
            let t = i as f32 * 0.5;
            analysis.harmony = (0.013 * t).rem_euclid(1.0);
            analysis.idle = if i % 4000 < 300 { 1.0 } else { 0.0 };
            analysis.phase = 1.1 * t;
            swirl.update(&analysis, 1.0 / 60.0);
            if swirl.zoom < zoom {
                wraps += 1;
            }
            zoom = swirl.zoom;
            assert!((0.0..swirl.chart.log_size + 1e-12).contains(&swirl.zoom));
            assert!((0.0..=TAU).contains(&swirl.turn));
            assert!(swirl.params.iter().flatten().all(|x| x.is_finite()));
        }
        assert!(wraps > 100, "{wraps} wraps");
    }

    #[test]
    fn silence_takes_the_key_round_slowly() {
        let mut analysis = Analysis::new();
        analysis.idle = 1.0;
        let mut swirl = Swirl::new();
        swirl.pinned = None;
        swirl.update(&analysis, 1.0 / 60.0);
        let from = swirl.key.unwrap();
        for i in 0..600 {
            // The analyser's own drift, five times as fast.
            analysis.harmony = (0.04 * i as f32 / 60.0).rem_euclid(1.0);
            swirl.update(&analysis, 1.0 / 60.0);
        }
        let moved = (swirl.key.unwrap() - from).rem_euclid(1.0);
        assert!((moved - 10.0 * DRIFT).abs() < 1e-6, "{moved}");
    }

    /// The start of `place` in lollipop.wgsl, in the shader's 32-bit floats
    /// and from what the shader is sent: where the pixel `ps` starts (less
    /// z*), its slope against `ps`, and how many multipliers it was turned
    /// by.
    fn shader_start(p: &[[f32; 4]; PARAMS], ps: [f32; 2]) -> ([f32; 2], [f32; 2], f32) {
        fn mul(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
            [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
        }
        fn div(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
            let n = b[0] * b[0] + b[1] * b[1];
            [(a[0] * b[0] + a[1] * b[1]) / n, (a[1] * b[0] - a[0] * b[1]) / n]
        }
        let term = |n: usize| [p[4 + n / 2][n % 2 * 2], p[4 + n / 2][n % 2 * 2 + 1]];
        let (m, lrho, turn, r0, lr0) = ([p[0][0], p[0][1]], p[1][0], p[1][1], p[1][2], p[1][3]);
        let w = mul(ps, m);
        let lw = 0.5 * (w[0] * w[0] + w[1] * w[1]).ln();
        let k = ((lw - lr0) / lrho).ceil();
        let lu = lw - k * lrho;
        let au = w[1].atan2(w[0]) - k * turn;
        let flip = 1.0 - 2.0 * k.rem_euclid(2.0);
        let size = flip * (lu - lr0).exp();
        let t = [size * au.cos(), size * au.sin()];
        let mut s = term(TERMS - 2);
        let mut ds = [TERMS as f32 * s[0], TERMS as f32 * s[1]];
        for n in (0..TERMS - 2).rev() {
            let a = term(n);
            s = mul(s, t);
            s = [s[0] + a[0], s[1] + a[1]];
            ds = mul(ds, t);
            ds = [ds[0] + (n as f32 + 2.0) * a[0], ds[1] + (n as f32 + 2.0) * a[1]];
        }
        s = mul(s, t);
        s[0] += 1.0;
        ds = mul(ds, t);
        ds[0] += 1.0;
        let v = mul(t, s);
        let d = mul(ds, div([r0 * t[0], r0 * t[1]], ps));
        ([r0 * v[0], r0 * v[1]], d, k)
    }

    #[test]
    fn thirty_two_bits_do_at_any_depth() {
        let mut analysis = Analysis::new();
        analysis.idle = 0.0;
        let mut swirl = Swirl::new();
        swirl.pinned = None;
        let mut worst = (0.0f64, 0.0f64);
        for frame in 0..4000 {
            // Another key, and somewhere else in the wrap, at every look.
            analysis.harmony = (0.618 * frame as f32).rem_euclid(1.0);
            swirl.key = None;
            swirl.advance(0.731 * (frame % 97) as f64, swirl.charted, 0.0);
            swirl.update(&analysis, 1.0 / 60.0);
            let m = swirl.view(0.0);
            // From the middle of the picture to its corners.
            let r = 2.0 * (-(frame % 40) as f32 * 0.35).exp();
            let th = 0.37 * frame as f32;
            let ps = [r * th.cos(), r * th.sin()];
            let (v, d, k) = shader_start(&swirl.params, ps);
            let u = C::new(ps[0] as f64, ps[1] as f64) * m;
            let (v64, du, k64) = swirl.chart.start(u.abs().ln(), u.im.atan2(u.re));
            if k as f64 != k64 {
                // On the edge of the ring, where either side will do.
                continue;
            }
            let d64 = du * m;
            let v = C::new(v[0] as f64, v[1] as f64);
            let d = C::new(d[0] as f64, d[1] as f64);
            worst = (
                worst.0.max((v - v64).abs() / v64.abs()),
                worst.1.max((d - d64).abs() / d64.abs()),
            );
        }
        assert!(worst.0 < 1e-4 && worst.1 < 1e-4, "{worst:?}");
    }
}
