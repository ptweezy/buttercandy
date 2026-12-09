//! Jawbreaker's fall into the Mandelbrot set, worked out in 64-bit floats.
//!
//! The shader has 32-bit floats, which run out about five thousand times
//! deep. So it does not iterate each pixel's own point c. It iterates the
//! *difference* between the pixel's orbit and one orbit worked out here in
//! 64 bits, the reference orbit, and a difference stays accurate however
//! small it is (perturbation). This driver supplies:
//!
//! - the place to fall to: the center (nucleus) of a miniature copy of the
//!   set, found by `find_leg`, small enough to be a hundred thousand million
//!   times deep or more;
//! - that nucleus's orbit, which is periodic, as the reference, two steps
//!   of it to each entry of the table the shader reads it from (`Leg::write`):
//!   reading the table is the slowest part of a step, and this way the shader
//!   reads it once in two;
//! - where to start: the first few thousand iterations move every pixel of
//!   the view almost alike, so the view's orbits are a cubic polynomial in
//!   the pixel's offset there (`Series`), and the shader starts from that
//!   instead of from zero;
//! - the view itself, falling at a pace set by the music.
//!
//! A miniature copy is, to a very good approximation, the whole set scaled
//! and turned by one complex number (`size`). So when the copy is big enough
//! to see, the picture dissolves from the copy to the whole set drawn in its
//! place, and the fall goes on from the top toward the next copy: one fall
//! without end, a new path each time.
//!
//! None of these methods is new: they are how deep-zoom renderers of the set
//! work (perturbation, series approximation, starting the reference again
//! when a pixel comes nearer to 0 than to it), and how nuclei are hunted (the
//! period of a box of the plane, then Newton's method).
//!
//! The shader's loop is repeated here (`shader_orbit`) to test it against
//! plain 64-bit iteration: change it and `iterate` in jawbreaker.wgsl
//! together.
//!
//! To look at a place far down without waiting to fall there, set the
//! environment variable `BUTTERCANDY_DIVE` to a number of e-folds (20 is
//! about the length of a leg) and the fall starts that deep.

use std::f64::consts::TAU;
use std::ops::{Add, Div, Mul, Sub};
use std::sync::mpsc::{Receiver, channel};

use super::driver::{DATA_LEN, Driver, PARAMS};
use crate::audio::analysis::Analysis;

/// A complex number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Z {
    pub re: f64,
    pub im: f64,
}

impl Z {
    const ZERO: Z = Z { re: 0.0, im: 0.0 };
    const ONE: Z = Z { re: 1.0, im: 0.0 };

    const fn new(re: f64, im: f64) -> Z {
        Z { re, im }
    }

    fn polar(r: f64, th: f64) -> Z {
        Z::new(r * th.cos(), r * th.sin())
    }

    /// |z| squared.
    fn norm(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    fn abs(self) -> f64 {
        self.norm().sqrt()
    }

    fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }

    fn scale(self, k: f64) -> Z {
        Z::new(self.re * k, self.im * k)
    }

    fn finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }

    fn f32s(self) -> [f32; 2] {
        [self.re as f32, self.im as f32]
    }
}

impl Add for Z {
    type Output = Z;
    fn add(self, o: Z) -> Z {
        Z::new(self.re + o.re, self.im + o.im)
    }
}

impl Sub for Z {
    type Output = Z;
    fn sub(self, o: Z) -> Z {
        Z::new(self.re - o.re, self.im - o.im)
    }
}

impl Mul for Z {
    type Output = Z;
    fn mul(self, o: Z) -> Z {
        Z::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}

impl Div for Z {
    type Output = Z;
    fn div(self, o: Z) -> Z {
        let n = o.norm();
        Z::new(
            (self.re * o.re + self.im * o.im) / n,
            (self.im * o.re - self.re * o.im) / n,
        )
    }
}

/// How many iterations c takes to leave, or `None` if it has not by `cap`.
fn escape_time(c: Z, cap: u32) -> Option<u32> {
    let mut z = Z::ZERO;
    for n in 0..cap {
        z = z * z + c;
        if z.norm() > 256.0 {
            return Some(n);
        }
    }
    None
}

/// The lowest period of any nucleus in the square of half-width `half` round
/// `center`, if one shows itself within `cap` iterations. The four corners
/// are iterated together; the first time their images surround the origin,
/// some point of the square has come back to it.
fn box_period(center: Z, half: f64, cap: u32) -> Option<u32> {
    let corners =
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| center + Z::new(x * half, y * half));
    let mut z = [Z::ZERO; 4];
    for period in 1..=cap {
        for i in 0..4 {
            z[i] = z[i] * z[i] + corners[i];
            if z[i].norm() > 1e20 {
                return None;
            }
        }
        // Does a ray from the origin along +x cross the outline an odd number
        // of times?
        let mut inside = false;
        for i in 0..4 {
            let (a, b) = (z[i], z[(i + 1) % 4]);
            if (a.im > 0.0) != (b.im > 0.0) && a.re + (0.0 - a.im) * (b.re - a.re) / (b.im - a.im) > 0.0 {
                inside = !inside;
            }
        }
        if inside {
            return Some(period);
        }
    }
    None
}

/// The nucleus of the given period nearest `guess`, by Newton's method on
/// "0 comes back to 0 after `period` steps".
fn nucleus(guess: Z, period: u32) -> Option<Z> {
    let mut c = guess;
    for _ in 0..64 {
        let (mut z, mut dz) = (Z::ZERO, Z::ZERO);
        for _ in 0..period {
            dz = (z * dz).scale(2.0) + Z::ONE;
            z = z * z + c;
        }
        let step = z / dz;
        if !step.finite() {
            return None;
        }
        c = c - step;
        // As near as 64 bits can put it.
        if step.norm() <= 1e-30 * c.norm().max(1e-12) {
            return Some(c);
        }
    }
    None
}

/// One period of a nucleus's orbit, from 0.
fn orbit_of(nucleus: Z, period: u32) -> Vec<Z> {
    let mut orbit = Vec::with_capacity(period as usize);
    let mut z = Z::ZERO;
    for _ in 0..period {
        orbit.push(z);
        z = z * z + nucleus;
    }
    orbit
}

/// The size and turn of the miniature copy of the set round a nucleus, as
/// one complex number: the copy is roughly `nucleus + size * (the whole
/// set)`. `orbit` is one period of the nucleus's orbit.
///
/// A copy is there because, near the nucleus, a whole period of steps acts
/// as a single step of the same kind, only smaller. How much smaller comes
/// from the orbit: with `stretch` the product of 2z over the orbit after its
/// start, and `sum` one plus the reciprocals of that product as it builds
/// up, the factor is 1 / (sum * stretch^2).
fn size(orbit: &[Z]) -> Z {
    let mut stretch = Z::ONE;
    let mut sum = Z::ONE;
    for z in &orbit[1..] {
        stretch = stretch * z.scale(2.0);
        sum = sum + Z::ONE / stretch;
    }
    Z::ONE / (sum * stretch * stretch)
}

/// The Taylor series, in a point's offset dc from the nucleus, of how far
/// its orbit is from the nucleus's after n steps:
/// a[n] dc + b[n] dc^2 + c[n] dc^3.
struct Series {
    a: Vec<Z>,
    b: Vec<Z>,
    c: Vec<Z>,
}

/// Steps the series is worked out for. Past this the shader iterates.
const SERIES: usize = 1 << 16;
/// The cubic term may be this fraction of the linear one at the edge of the
/// view before the series is no longer trusted.
const TRUST: f64 = 1e-4;

impl Series {
    fn new(orbit: &[Z]) -> Series {
        let mut s = Series {
            a: vec![Z::ZERO],
            b: vec![Z::ZERO],
            c: vec![Z::ZERO],
        };
        let (mut a, mut b, mut c) = (Z::ZERO, Z::ZERO, Z::ZERO);
        for n in 0..SERIES {
            let z2 = orbit[n % orbit.len()].scale(2.0);
            (a, b, c) = (z2 * a + Z::ONE, z2 * b + a * a, z2 * c + (a * b).scale(2.0));
            if !(a.finite() && b.finite() && c.finite()) {
                break;
            }
            s.a.push(a);
            s.b.push(b);
            s.c.push(c);
        }
        s
    }

    /// Can the first n steps be skipped, for offsets up to `reach` screen
    /// units at `scale` plane units to the screen unit?
    fn trusted(&self, n: usize, scale: f64, reach: f64) -> bool {
        let r = scale * reach;
        n < self.a.len() && self.c[n].abs() * r * r <= TRUST * self.a[n].abs()
    }

    /// The most steps that can be skipped, given that `from` could be a
    /// moment ago.
    fn skip(&self, from: usize, scale: f64, reach: f64) -> usize {
        let mut n = from.min(self.a.len() - 1);
        while n > 0 && !self.trusted(n, scale, reach) {
            n -= 1;
        }
        while self.trusted(n + 1, scale, reach) {
            n += 1;
        }
        n
    }
}

/// One fall: from wherever the view is to a miniature copy of the set.
struct Leg {
    nucleus: Z,
    size: Z,
    /// The nucleus's orbit, one period of it, from 0.
    orbit: Vec<Z>,
    series: Series,
}

/// Entries of the table a leg's orbit may take: half of it, so that two legs
/// fit while one dissolves into the next.
const ORBIT: usize = DATA_LEN / 8;

impl Leg {
    fn new(nucleus: Z, period: u32) -> Leg {
        let orbit = orbit_of(nucleus, period);
        Leg {
            nucleus,
            size: size(&orbit),
            series: Series::new(&orbit),
            orbit,
        }
    }

    /// The step of the orbit after its beginning, as the shader has it. The
    /// shader starts the orbit again and again, and is handed this with the
    /// view to save it a look at the table each time.
    fn first_step(&self) -> [f32; 2] {
        self.orbit[1 % self.orbit.len()].f32s()
    }

    /// Put the orbit in the leg's half of the table: in entry m, step m and
    /// the step after it, which after the last is step 0 again.
    fn write(&self, half: &mut [f32]) {
        let period = self.orbit.len();
        for (m, z) in self.orbit.iter().enumerate() {
            half[m * 4..m * 4 + 2].copy_from_slice(&z.f32s());
            half[m * 4 + 2..m * 4 + 4].copy_from_slice(&self.orbit[(m + 1) % period].f32s());
        }
    }
}

/// A small generator of random numbers: the path has to repeat exactly in a
/// headless run.
struct Rng(u64);

impl Rng {
    /// In 0..1.
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A copy has to be at least this small to be worth the fall, and no smaller
/// than this for 64 bits to place it.
const BIGGEST: f64 = 1e-9;
const SMALLEST: f64 = 1e-13;

/// The first leg of every run: a copy found by `find_leg`, kept here so that
/// the preset opens at once and opens well.
const FIRST: (Z, u32) = (Z::new(-0.744_535_257_930_44, -0.133_230_561_064_629_9), 114);

/// Of `tries` points drawn by `draw`, one of those that take longest to
/// leave, and so lie nearest the boundary of the set: the very slowest for a
/// `rank` of 0, the median for 0.5.
fn slow(tries: usize, cap: u32, rank: f64, mut draw: impl FnMut() -> Z) -> Option<Z> {
    let mut left: Vec<(u32, Z)> = (0..tries)
        .filter_map(|_| {
            let p = draw();
            escape_time(p, cap).map(|n| (n, p))
        })
        .collect();
    left.sort_by_key(|a| std::cmp::Reverse(a.0));
    left.get((rank * left.len() as f64) as usize).map(|&(_, p)| p)
}

/// How far c is from the set, roughly, or `None` if it has not left by `cap`.
fn distance(c: Z, cap: usize) -> Option<f64> {
    let (mut z, mut dz) = (Z::ZERO, Z::ZERO);
    for _ in 0..cap {
        if z.norm() > 1e6 {
            return Some(z.abs() * z.abs().ln() / dz.abs());
        }
        dz = (z * dz).scale(2.0) + Z::ONE;
        z = z * z + c;
    }
    None
}

/// Look for a miniature copy to fall to: first somewhere on the boundary of
/// the set, then the copy nearest it, then a copy in the filaments round
/// that copy, and so on down, each much smaller than the last, until one is
/// small enough.
fn try_leg(rng: &mut Rng) -> Option<Leg> {
    let mut center = Z::new(-0.75, 0.0);
    let mut half = 1.3;
    // How near the thick of things to go: the very slowest points are in the
    // densest tangles, the next few in the open ground beside them.
    let rank = 0.2 * rng.next() * rng.next();
    for step in 0..5 {
        center = slow(40, 400 * (step + 2), rank, || {
            center + Z::new((rng.next() * 2.0 - 1.0) * half, (rng.next() * 2.0 - 1.0) * half)
        })?;
        half *= 0.2;
    }
    let mut period = box_period(center, half, ORBIT as u32)?;
    let mut at = nucleus(center, period)?;
    for _ in 0..8 {
        let r = size(&orbit_of(at, period)).abs();
        if !r.is_finite() || r < SMALLEST {
            return None;
        }
        if r <= BIGGEST {
            return Some(Leg::new(at, period));
        }
        // A point in this copy's filaments, some sizes out from it.
        let near = slow(24, 60 * period + 4000, rank, || {
            at + Z::polar(r * (4.0 + 10.0 * rng.next()), TAU * rng.next())
        })?;
        let reach = (near - at).abs() * 0.25;
        let p = box_period(near, reach, ORBIT as u32)?;
        let n = nucleus(near, p)?;
        if (n - near).abs() > 4.0 * reach || p <= period {
            return None;
        }
        (period, at) = (p, n);
    }
    None
}

/// How much of the fall to a copy is over open ground, 0..1: the share of the
/// picture, at four depths on the way down, that the shader can resolve and
/// that is more than a few pixels from the set. The rest is tangle.
fn openness(leg: &Leg) -> f64 {
    let (top, bottom) = (1.5f64.ln(), (DISSOLVE_FROM * leg.size.abs()).ln());
    let mut open = 0;
    let mut all = 0;
    let mut skip = 0;
    for depth in [0.25, 0.45, 0.65, 0.85] {
        let s = (top + depth * (bottom - top)).exp();
        skip = leg.series.skip(skip, s, REACH);
        for k in 0..48 {
            let u = Z::new(((k % 8) as f64 + 0.5) / 4.0 - 1.0, ((k / 8) as f64 + 0.5) / 3.0 - 1.0);
            let d = distance(leg.nucleus + Z::new(u.re * 1.6, u.im * 0.9).scale(s), skip + STEPS);
            all += 1;
            open += d.is_some_and(|d| d > 0.004 * s) as usize;
        }
    }
    open as f64 / all as f64
}

/// Steps the shader gives every pixel after the skipped ones: `MAXIT` in
/// jawbreaker.wgsl.
const STEPS: usize = 640;

/// The share of open ground that looks best: tangle and terraces in about
/// equal parts.
const OPEN: f64 = 0.55;

/// The next copy to fall to: of the first few the search turns up, the one
/// whose fall is nearest to half open ground, half tangle.
fn find_leg(seed: u64) -> Leg {
    let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let mut best: Option<(f64, Leg)> = None;
    let mut found = 0;
    for _ in 0..800 {
        if let Some(leg) = try_leg(&mut rng) {
            let off = (openness(&leg) - OPEN).abs();
            if best.as_ref().is_none_or(|(least, _)| off < *least) {
                best = Some((off, leg));
            }
            found += 1;
            if found == 10 {
                break;
            }
        }
    }
    best.map_or_else(first_leg, |(_, leg)| leg)
}

fn first_leg() -> Leg {
    Leg::new(FIRST.0, FIRST.1)
}

/// A screen unit (half the picture's height) is this many times the copy's
/// size when the dissolve to the whole set begins, and this many when it is
/// over: the copy is a small jewel at the center throughout. Nearer than
/// that its pixels need thousands of iterations each.
const DISSOLVE_FROM: f64 = 60.0;
const DISSOLVE_TO: f64 = 16.0;
/// The edge of the picture, in screen units from its center, with room for a
/// very wide window.
const REACH: f64 = 2.8;

/// A view of the plane: the point at the center of the picture, the log of
/// how many plane units a screen unit is, and the turn.
#[derive(Clone, Copy)]
struct View {
    center: Z,
    ln_s: f64,
    theta: f64,
}

/// What the shader does to a screen direction to turn it by `a`:
/// `rot(a) * v` in preset_header.wgsl.
fn turn(a: f64, v: Z) -> Z {
    let (s, c) = a.sin_cos();
    Z::new(c * v.re + s * v.im, c * v.im - s * v.re)
}

pub struct Dive {
    leg: Leg,
    /// Which half of the table the leg's orbit is in.
    half: usize,
    /// The leg after this one, once it has been found.
    next: Option<Leg>,
    search: Option<Receiver<Leg>>,
    seed: u64,
    /// Where this leg's fall began, and where the view is now.
    start: View,
    view: View,
    /// The view of the frame before, in this leg's terms.
    before: View,
    skip: usize,
    /// The analyzer's clock when last seen.
    phase: f32,
    table: Vec<f32>,
    dirty: bool,
    /// What the shader has kept is no use for the next frame: it is of
    /// another leg, or there is none yet.
    renew: bool,
    params: [[f32; 4]; PARAMS],
}

impl Dive {
    pub fn new() -> Dive {
        let view = View {
            center: Z::new(-0.6, 0.0),
            ln_s: 1.5f64.ln(),
            theta: 0.0,
        };
        let mut dive = Dive {
            leg: first_leg(),
            half: 0,
            next: None,
            search: None,
            seed: 0x5eed_cafe_f00d_d00d,
            start: view,
            view,
            before: view,
            skip: 0,
            phase: 0.0,
            table: vec![0.0; DATA_LEN],
            dirty: true,
            renew: true,
            params: [[0.0; 4]; PARAMS],
        };
        dive.write_orbit(0);
        dive.pack(0.0);
        // A testing aid: start this many e-folds into the fall.
        if let Some(deep) = std::env::var("BUTTERCANDY_DIVE")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
        {
            dive.fast_forward(deep);
        }
        dive
    }

    /// The seed for the next search.
    fn next_seed(&mut self) -> u64 {
        self.seed = self.seed.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(1);
        self.seed
    }

    /// Fall `fall` e-folds further, going on to the next leg when this one
    /// is over.
    fn advance(&mut self, fall: f64) {
        let size = self.leg.size.abs().ln();
        let mut ln_s = self.view.ln_s - fall;
        if self.next.is_none() {
            // Wait at the brink until there is somewhere to go on to.
            ln_s = ln_s.max(DISSOLVE_FROM.ln() + size).min(self.view.ln_s);
        }
        self.view.ln_s = ln_s;
        self.view.center = self.center_at(ln_s);

        if ln_s <= DISSOLVE_TO.ln() + size
            && let Some(next) = self.next.take()
        {
            // The copy is the whole set now: go on from the top.
            let (view, before) = (self.handed_on(self.view), self.handed_on(self.before));
            self.leg = next;
            self.half = 1 - self.half;
            (self.start, self.view, self.before) = (view, view, before);
            self.skip = 0;
            self.renew = true;
        }
    }

    /// Fall `e_folds` at once, finding each next leg on the spot.
    fn fast_forward(&mut self, e_folds: f64) {
        let mut left = e_folds;
        while left > 0.0 {
            if self.next.is_none() {
                let seed = self.next_seed();
                self.next = Some(find_leg(seed));
                self.write_orbit(1);
            }
            self.advance(left.min(0.05));
            left -= 0.05;
        }
        self.pack(0.0);
        self.before = self.view;
        self.pack(0.0);
        self.renew = true;
    }

    /// Put the orbit of the leg (0) or of the one after it (1) in its half
    /// of the table.
    fn write_orbit(&mut self, which: usize) {
        let (leg, half) = match which {
            0 => (&self.leg, self.half),
            _ => match &self.next {
                Some(leg) => (leg, 1 - self.half),
                None => return,
            },
        };
        leg.write(&mut self.table[half * ORBIT * 4..][..ORBIT * 4]);
        self.dirty = true;
    }

    /// The center of the picture when a screen unit is `ln_s`: it slides
    /// from where the leg began to the nucleus, twice as fast as the view
    /// shrinks, so the copy is centered long before it can be seen.
    fn center_at(&self, ln_s: f64) -> Z {
        let k = (2.0 * (ln_s - self.start.ln_s)).exp().min(1.0);
        self.leg.nucleus + (self.start.center - self.leg.nucleus).scale(k)
    }

    /// How far the dissolve to the next leg has come, 0..1.
    fn dissolve(&self) -> f64 {
        let size = self.leg.size.abs().ln();
        let t = ((DISSOLVE_FROM.ln() + size - self.view.ln_s) / (DISSOLVE_FROM / DISSOLVE_TO).ln()).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// The same view, seen from the leg after this one: there the copy this
    /// leg falls to is the whole set.
    fn handed_on(&self, v: View) -> View {
        View {
            center: (v.center - self.leg.nucleus) / self.leg.size,
            ln_s: v.ln_s - self.leg.size.abs().ln(),
            theta: v.theta + self.leg.size.arg(),
        }
    }

    /// One view's sixteen numbers: where each pixel starts, and from which
    /// step. (A seventeenth, the other half of the orbit's first step, is in
    /// the last row of `params`.)
    fn pack_view(leg: &Leg, half: usize, v: View, skip: usize) -> [[f32; 4]; 4] {
        let s = v.ln_s.exp();
        let off = (v.center - leg.nucleus).scale(1.0 / s);
        let (a, b, c) = (
            leg.series.a[skip].scale(s),
            leg.series.b[skip].scale(s * s),
            leg.series.c[skip].scale(s * s * s),
        );
        let period = leg.orbit.len();
        [
            [off.re as f32, off.im as f32, s as f32, v.theta.rem_euclid(TAU) as f32],
            [
                v.ln_s as f32,
                period as f32,
                (skip % period) as f32,
                (half * ORBIT) as f32,
            ],
            [a.re as f32, a.im as f32, b.re as f32, b.im as f32],
            // The steps skipped, for the shader to count on from, and the
            // real part of the orbit's first step.
            [c.re as f32, c.im as f32, skip as f32, leg.first_step()[0]],
        ]
    }

    /// Work out `params` for the view as it stands; `push` is the kick's
    /// push into the fall, in logs of scale.
    fn pack(&mut self, push: f64) {
        let mut view = self.view;
        view.ln_s -= push;
        view.center = self.center_at(view.ln_s);
        let s = view.ln_s.exp();
        let reach = (view.center - self.leg.nucleus).abs() / s + REACH;
        self.skip = self.leg.series.skip(self.skip, s, reach);
        let a = Self::pack_view(&self.leg, self.half, view, self.skip);

        // Where this frame's pixels were in the frame before:
        // q * turn(dth) * ps + t.
        let before = self.before;
        let q = (view.ln_s - before.ln_s).exp();
        let t = turn(-before.theta, (view.center - before.center).scale((-before.ln_s).exp()));
        let dth = view.theta - before.theta;
        self.before = view;

        let dissolve = if self.next.is_some() { self.dissolve() } else { 0.0 };
        let mut b = [[0.0; 4]; 4];
        // The imaginary parts of the two orbits' first steps.
        let mut first = [self.leg.first_step()[1], 0.0];
        if let (Some(next), true) = (&self.next, dissolve > 0.0) {
            let v = self.handed_on(view);
            let s = v.ln_s.exp();
            let reach = (v.center - next.nucleus).abs() / s + REACH;
            b = Self::pack_view(next, 1 - self.half, v, next.series.skip(0, s, reach));
            first[1] = next.first_step()[1];
        }
        self.params = [
            a[0],
            a[1],
            a[2],
            a[3],
            b[0],
            b[1],
            b[2],
            b[3],
            [(q * dth.cos()) as f32, (q * dth.sin()) as f32, t.re as f32, t.im as f32],
            [dissolve as f32, 0.0, first[0], first[1]],
        ];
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

impl Driver for Dive {
    fn update(&mut self, analysis: &Analysis, dt: f32) {
        // The next leg is looked for while this one falls.
        if self.next.is_none() {
            match &self.search {
                None => {
                    let (tx, rx) = channel();
                    let seed = self.next_seed();
                    std::thread::spawn(move || {
                        let _ = tx.send(find_leg(seed));
                    });
                    self.search = Some(rx);
                }
                Some(rx) => {
                    if let Ok(leg) = rx.try_recv() {
                        self.next = Some(leg);
                        self.search = None;
                        self.write_orbit(1);
                    }
                }
            }
        }

        // The fall: steady, and faster when the music is louder.
        let react = analysis.reactivity.clamp(0.0, 1.0) as f64;
        let pace = 0.5 + 0.5 * react;
        let dphase = (analysis.phase - self.phase).clamp(0.0, 0.2) as f64;
        self.phase = analysis.phase;
        let fall = (0.09 * dt as f64 + 0.03 * dphase) * pace;
        self.view.theta += 0.012 * dt as f64 * pace;

        self.advance(fall);

        self.pack(0.012 * (0.35 + 0.65 * react) * kick_sum(analysis) as f64);
        self.params[9][1] = std::mem::take(&mut self.renew) as u8 as f32;
    }

    fn params(&self) -> [[f32; 4]; PARAMS] {
        self.params
    }

    fn take_data(&mut self) -> Option<&[f32]> {
        if !self.dirty {
            return None;
        }
        self.dirty = false;
        Some(&self.table)
    }

    fn resend(&mut self) {
        self.dirty = true;
        self.renew = true;
    }

    fn shuffle(&mut self, seed: u64) {
        self.seed ^= seed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_period_three_copy() {
        let center = Z::new(-1.76, 0.0);
        assert_eq!(box_period(center, 0.02, 100), Some(3));
        let n = nucleus(center, 3).unwrap();
        assert!(
            (n.re + 1.754_877_666_246_693).abs() < 1e-13 && n.im.abs() < 1e-13,
            "{n:?}"
        );
        // It runs from its cusp at -1.75 to its tip at about -1.7903: the
        // whole set runs from 0.25 to -2.
        let s = size(&orbit_of(n, 3));
        assert!((s.re - 0.0179).abs() < 0.002 && s.im.abs() < 1e-9, "{s:?}");
    }

    #[test]
    fn a_copy_is_the_whole_set_scaled_by_its_size() {
        // The whole set has a period-2 disc centered on -1, so a copy of
        // period p has one of period 2p at nucleus - size, near enough.
        for (guess, half) in [(Z::new(-1.76, 0.0), 0.02), (Z::new(-0.1565, 1.0323), 0.01)] {
            let p = box_period(guess, half, 1000).unwrap();
            let n = nucleus(guess, p).unwrap();
            let s = size(&orbit_of(n, p));
            let disc = nucleus(n - s, 2 * p).unwrap();
            assert!(
                (disc - (n - s)).abs() < 0.1 * s.abs(),
                "period {p}: {disc:?} vs {:?}",
                n - s
            );
        }
    }

    /// Plain iteration in 64 bits: the step at which c leaves a circle of
    /// radius 1000, as the shader counts it.
    fn plain_escape(c: Z, cap: usize) -> Option<usize> {
        let mut z = Z::ZERO;
        for n in 0..cap {
            if z.norm() > 1e6 {
                return Some(n);
            }
            z = z * z + c;
        }
        None
    }

    /// How the shader's loop ends for a pixel: it leaves, its slope is too
    /// steep to go on, or it is out of steps.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum End {
        Left,
        Steep,
        Spent,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Ended {
        end: End,
        /// Steps taken, as the shader counts them: the skipped ones included.
        n: usize,
        z: C,
        slope: C,
    }

    impl Ended {
        /// The log of the distance to the set, in screen units, as `place`
        /// in the shader has it.
        fn log_distance(&self) -> f64 {
            let m = dot(self.z) as f64;
            (m.sqrt() * 0.5 * m.ln() / (dot(self.slope) as f64).sqrt()).ln()
        }

        /// Is it drawn as glaze for want of steps? (One out of steps whose
        /// slope is gentle is drawn as the set's body.)
        fn unfinished(&self) -> bool {
            self.end == End::Spent && dot(self.slope) > GENTLE * GENTLE
        }
    }

    type C = [f32; 2];

    fn mul(a: C, b: C) -> C {
        [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
    }

    fn add(a: C, b: C) -> C {
        [a[0] + b[0], a[1] + b[1]]
    }

    fn dot(a: C) -> f32 {
        a[0] * a[0] + a[1] * a[1]
    }

    fn ends(full: C, slope: C) -> Option<End> {
        if dot(full) > 1e6 {
            Some(End::Left)
        } else if dot(slope) > 1e11 {
            Some(End::Steep)
        } else {
            None
        }
    }

    /// One step of the slope, and one of the difference from the reference
    /// orbit where that is at `z`.
    fn step(slope: C, full: C, dz: C, z: C, s: f32, dc: C) -> (C, C) {
        (
            add(mul([2.0 * full[0], 2.0 * full[1]], slope), [s, 0.0]),
            add(mul(dz, add([2.0 * z[0], 2.0 * z[1]], dz)), dc),
        )
    }

    /// Where the shader starts the pixel `u` screen units from the nucleus:
    /// `viewAt` and the top of `iterate`.
    struct Start {
        s: f32,
        dz: C,
        slope: C,
        dc: C,
        m: usize,
        period: usize,
        /// The orbit's first step, as the view has it.
        z1: C,
    }

    fn start(leg: &Leg, v: View, skip: usize, u: C) -> Start {
        let p = Dive::pack_view(leg, 0, v, skip);
        let s = p[0][2];
        let (a, b, c) = ([p[2][0], p[2][1]], [p[2][2], p[2][3]], [p[3][0], p[3][1]]);
        Start {
            s,
            dz: mul(u, add(a, mul(u, add(b, mul(u, c))))),
            slope: add(
                a,
                mul(u, add([2.0 * b[0], 2.0 * b[1]], mul([3.0 * u[0], 3.0 * u[1]], c))),
            ),
            dc: [s * u[0], s * u[1]],
            m: p[1][2] as usize,
            period: p[1][1] as usize,
            z1: [p[3][3], leg.first_step()[1]],
        }
    }

    /// A leg's half of the table, as the shader is sent it.
    fn table(leg: &Leg) -> Vec<f32> {
        let mut half = vec![0.0; ORBIT * 4];
        leg.write(&mut half);
        half
    }

    /// The shader's loop, in the shader's 32-bit floats: `steps` steps for
    /// the pixel (the shader's MAXIT), and `extra` more (its EXTRA) if it is
    /// then still going and too steep to be the set's body.
    fn shader_orbit(leg: &Leg, table: &[f32], v: View, skip: usize, u: C, steps: usize, extra: usize) -> Ended {
        assert!(steps.is_multiple_of(2) && extra.is_multiple_of(2));
        let Start {
            s,
            mut dz,
            mut slope,
            dc,
            mut m,
            period,
            z1,
        } = start(leg, v, skip, u);
        let entry = |m: usize| -> [f32; 4] { table[m * 4..m * 4 + 4].try_into().unwrap() };
        // The orbit's beginning: 0, and the step after it.
        let first = [0.0, 0.0, z1[0], z1[1]];
        let mut e = entry(m);
        let mut full = add([e[0], e[1]], dz);
        let mut end = End::Spent;
        let mut i = 0;
        let mut limit = steps;
        for _ in 0..2 {
            while i < limit {
                if let Some(how) = ends(full, slope) {
                    end = how;
                    break;
                }
                (slope, dz) = step(slope, full, dz, [e[0], e[1]], s, dc);
                m += 1;
                if m >= period {
                    m = 0;
                }
                let mut z = [e[2], e[3]];
                full = add(z, dz);
                if dot(full) < dot(dz) {
                    dz = full;
                    m = 0;
                    z = [0.0, 0.0];
                }
                if let Some(how) = ends(full, slope) {
                    end = how;
                    i += 1;
                    break;
                }
                (slope, dz) = step(slope, full, dz, z, s, dc);
                m += 1;
                if m >= period {
                    m = 0;
                }
                e = entry(m);
                full = add([e[0], e[1]], dz);
                if dot(full) < dot(dz) {
                    dz = full;
                    m = 0;
                    e = first;
                }
                i += 2;
            }
            if end != End::Spent || dot(slope) <= GENTLE * GENTLE {
                break;
            }
            limit = steps + extra;
        }
        Ended {
            end,
            n: skip + if end == End::Spent { steps } else { i },
            z: full,
            slope,
        }
    }

    /// The same steps taken one at a time, each with its own look at the
    /// orbit: the loop as it was before the table held two steps to an
    /// entry.
    fn single_steps(leg: &Leg, v: View, skip: usize, u: C, steps: usize) -> Ended {
        let Start {
            s,
            mut dz,
            mut slope,
            dc,
            mut m,
            period,
            ..
        } = start(leg, v, skip, u);
        let mut z = leg.orbit[m].f32s();
        let mut full = add(z, dz);
        for i in 0..steps {
            if let Some(end) = ends(full, slope) {
                return Ended {
                    end,
                    n: skip + i,
                    z: full,
                    slope,
                };
            }
            (slope, dz) = step(slope, full, dz, z, s, dc);
            m += 1;
            if m >= period {
                m = 0;
            }
            z = leg.orbit[m].f32s();
            full = add(z, dz);
            if dot(full) < dot(dz) {
                dz = full;
                m = 0;
                z = [0.0, 0.0];
            }
        }
        Ended {
            end: End::Spent,
            n: skip + steps,
            z: full,
            slope,
        }
    }

    /// The same pixel's orbit in 64 bits, a step at a time, as the difference
    /// from the reference orbit (the pixel's own c has too few digits left
    /// this deep to iterate it plainly): how it ends, at which step, and the
    /// log of its distance from the set if it leaves.
    fn true_orbit(leg: &Leg, v: View, skip: usize, u: Z, steps: usize) -> (End, usize, f64) {
        let s = v.ln_s.exp();
        let (a, b, c) = (
            leg.series.a[skip].scale(s),
            leg.series.b[skip].scale(s * s),
            leg.series.c[skip].scale(s * s * s),
        );
        let period = leg.orbit.len();
        let mut dz = u * (a + u * (b + u * c));
        let mut slope = a + u * (b.scale(2.0) + (u * c).scale(3.0));
        let dc = u.scale(s);
        let mut m = skip % period;
        let mut full = leg.orbit[m] + dz;
        for n in 0..steps {
            if full.norm() > 1e6 {
                let log_distance = (full.abs() * full.abs().ln() / slope.abs()).ln();
                return (End::Left, skip + n, log_distance);
            }
            if slope.norm() > 1e11 {
                return (End::Steep, skip + n, f64::NEG_INFINITY);
            }
            slope = (full * slope).scale(2.0) + Z::new(s, 0.0);
            dz = dz * (leg.orbit[m].scale(2.0) + dz) + dc;
            m = (m + 1) % period;
            full = leg.orbit[m] + dz;
            if full.norm() < dz.norm() {
                dz = full;
                m = 0;
            }
        }
        (End::Spent, skip + steps, f64::NEG_INFINITY)
    }

    #[test]
    fn the_shaders_loop_agrees_with_plain_iteration() {
        let leg = find_leg(7);
        let half = table(&leg);
        let size = leg.size.abs();
        assert!((SMALLEST..=BIGGEST).contains(&size), "size {size:e}");
        // From the whole set down to where the dissolve is over.
        let mut ln_s = 0.0;
        let mut skip = 0;
        let (mut same, mut left, mut all) = (0, 0, 0);
        while ln_s > (DISSOLVE_TO * size).ln() {
            let v = View {
                center: leg.nucleus,
                ln_s,
                theta: 0.0,
            };
            let s = ln_s.exp();
            skip = leg.series.skip(skip, s, REACH);
            let grid = 24;
            // The soonest any point of the view leaves.
            let mut soonest = usize::MAX;
            let mut found = Vec::new();
            for k in 0..grid * grid {
                let (i, j) = (k % grid, k / grid);
                let u = Z::new(
                    ((i as f64 + 0.5) / grid as f64 * 2.0 - 1.0) * 1.78,
                    (j as f64 + 0.5) / grid as f64 * 2.0 - 1.0,
                );
                if let Some(n) = plain_escape(leg.nucleus + u.scale(s), skip + 4000) {
                    // A point that leaves before the skipped steps are over
                    // would mean the series was trusted too far.
                    assert!(
                        n > skip,
                        "at scale {s:e} a point leaves at {n}, before the {skip} skipped"
                    );
                    soonest = soonest.min(n);
                    found.push((u, n));
                }
            }
            // Past a few dozen steps of the boundary's chaos, 32 bits and 64
            // part company point by point (the picture as a whole does not:
            // the 32-bit one is the 64-bit one moved by far less than a
            // pixel). So compare the points that leave soonest.
            for (u, n) in found {
                if n <= soonest + 25 {
                    all += 1;
                    // (A few the shader does not see leave: on the way out
                    // their slope passes the steepness that ends a pixel.)
                    let got = shader_orbit(&leg, &half, v, skip, u.f32s(), 4000, 0);
                    left += (got.end == End::Left) as usize;
                    same += (got.end == End::Left && got.n == n) as usize;
                }
            }
            ln_s -= 0.7;
        }
        assert!(all > 300, "only {all} points to compare");
        assert!(left * 100 >= all * 90, "{left} of {all} leave");
        assert!(same * 100 >= left * 97, "{same} of {left} agree");
    }

    #[test]
    fn the_search_repeats_and_varies() {
        let (a, b, c) = (find_leg(11), find_leg(11), find_leg(12));
        assert_eq!(a.nucleus, b.nucleus);
        assert_ne!(a.nucleus, c.nucleus);
        for leg in [&a, &c] {
            assert!(leg.orbit.len() <= ORBIT);
            assert!((SMALLEST..=BIGGEST).contains(&leg.size.abs()));
        }
    }

    #[test]
    fn the_first_leg_is_a_copy() {
        let leg = first_leg();
        assert!(
            (SMALLEST..=BIGGEST).contains(&leg.size.abs()),
            "size {:e}",
            leg.size.abs()
        );
        // Its orbit closes.
        let last = *leg.orbit.last().unwrap();
        assert!((last * last + leg.nucleus).abs() < 1e-6);
    }

    /// EXTRA and GENTLE in jawbreaker.wgsl: the steps a pixel has after its
    /// first `STEPS` if it is still going, and the slope under which it is
    /// taken for the set's body and has none.
    const EXTRA: usize = 256;
    const GENTLE: f32 = 100.0;

    #[test]
    fn the_shader_and_the_driver_agree_on_their_numbers() {
        let source = crate::gfx::presets::PRESETS[crate::gfx::presets::index_of("jawbreaker")].source;
        assert!(source.contains(&format!("const MAXIT: i32 = {STEPS};")));
        assert!(source.contains(&format!("const EXTRA: i32 = {EXTRA};")));
        assert!(source.contains(&format!("const GENTLE: f32 = {GENTLE:?};")));
        // The shader takes its steps two at a time.
        const { assert!(STEPS.is_multiple_of(2) && EXTRA.is_multiple_of(2)) };
    }

    #[test]
    fn the_table_holds_the_orbit_two_steps_to_an_entry() {
        for leg in [first_leg(), find_leg(7)] {
            let half = table(&leg);
            let period = leg.orbit.len();
            for m in 0..period {
                assert_eq!(half[m * 4..m * 4 + 2], leg.orbit[m].f32s(), "step {m}");
                if m + 1 < period {
                    assert_eq!(half[m * 4 + 2..m * 4 + 4], leg.orbit[m + 1].f32s(), "after step {m}");
                }
            }
            // The orbit starts from 0, and a round of it ends there.
            assert_eq!(half[..2], [0.0, 0.0]);
            assert_eq!(half[2..4], leg.first_step());
            assert_eq!(half[period * 4 - 2..period * 4], [0.0, 0.0]);
            assert!(half[period * 4..].iter().all(|&x| x == 0.0));
        }
    }

    /// A view some way down the first legs of the fall, and pixels of it:
    /// a grid over the whole picture and another over the middle of it,
    /// where the copy is, as offsets from the nucleus in screen units.
    fn pixels(depth: f64) -> (Dive, Vec<Z>) {
        let mut dive = Dive::new();
        dive.fast_forward(depth);
        let v = dive.view;
        let off = (v.center - dive.leg.nucleus).scale((-v.ln_s).exp());
        let mut pts = Vec::new();
        for spread in [1.0, 0.08] {
            for k in 0..24 * 24 {
                let ps = Z::new(
                    ((k % 24) as f64 + 0.37) / 12.0 - 1.0,
                    ((k / 24) as f64 + 0.61) / 12.0 - 1.0,
                );
                pts.push(off + turn(v.theta, Z::new(ps.re * 1.7 * spread, ps.im * 0.95 * spread)));
            }
        }
        (dive, pts)
    }

    #[test]
    fn each_view_is_handed_its_orbits_first_step() {
        // In the dissolve, where there are two views.
        let (dive, _) = pixels(18.7);
        let p = dive.params;
        assert!(p[9][0] > 0.0, "no dissolve");
        assert_eq!([p[3][3], p[9][2]], dive.leg.orbit[1].f32s());
        assert_eq!([p[7][3], p[9][3]], dive.next.as_ref().unwrap().orbit[1].f32s());
    }

    /// Depths of the fall to test at: near the top of the first leg, down
    /// it, in the dissolve at its end, and the same of the second.
    const DEPTHS: [f64; 8] = [4.0, 10.0, 17.9, 18.7, 19.4, 24.0, 37.5, 41.3];

    #[test]
    fn two_steps_to_a_read_are_the_same_two_steps() {
        // Not nearly the same: the same numbers, to the last bit.
        for depth in DEPTHS {
            let (dive, pts) = pixels(depth);
            let (leg, v, skip) = (&dive.leg, dive.view, dive.skip);
            let half = table(leg);
            let mut left = 0;
            for &u in &pts {
                let two = shader_orbit(leg, &half, v, skip, u.f32s(), STEPS + EXTRA, 0);
                let one = single_steps(leg, v, skip, u.f32s(), STEPS + EXTRA);
                assert_eq!(two, one, "depth {depth}, pixel {u:?}");
                left += (two.end == End::Left) as usize;
            }
            assert!(left > 200, "depth {depth}: only {left} pixels leave");
        }
    }

    #[test]
    fn the_terraces_are_where_plain_iteration_puts_them() {
        let px = 2.0 / 2160.0;
        for depth in DEPTHS {
            let (dive, pts) = pixels(depth);
            let (leg, v, skip) = (&dive.leg, dive.view, dive.skip);
            let half = table(leg);
            let (mut left, mut late, mut other, mut ended) = (0, 0, 0, 0);
            let mut furthest: f64 = 0.0;
            for &u in &pts {
                let truth = true_orbit(leg, v, skip, u, STEPS + EXTRA);
                let got = shader_orbit(leg, &half, v, skip, u.f32s(), STEPS, EXTRA);
                if truth.0 == End::Spent || got.end == End::Spent {
                    continue;
                }
                ended += 1;
                // (A pixel that leaves in one and is too steep in the other
                // is one whose slope, on the way out, comes within a
                // hundredth of the steepness that ends a pixel.)
                other += (got.end != truth.0) as usize;
                if got.end == End::Left && truth.0 == End::Left {
                    left += 1;
                    late += (got.n != truth.1) as usize;
                    // An error in the log of the distance is the same as
                    // moving the pixel by that share of the distance.
                    furthest = furthest.max((got.log_distance() - truth.2).abs() * truth.2.exp() / px);
                }
            }
            assert!(left > 200, "depth {depth}: only {left} pixels leave");
            assert!(furthest < 0.1, "depth {depth}: a pixel moved {furthest} px");
            assert!(
                late * 200 <= left,
                "depth {depth}: {late} of {left} leave at another step"
            );
            assert!(
                other * 100 <= ended,
                "depth {depth}: {other} of {ended} end another way"
            );
        }
    }

    #[test]
    fn the_second_pass_finishes_most_of_what_the_first_leaves() {
        // Of the pixels that do end, given steps enough: those drawn as glaze
        // only for want of steps, with the second pass and without it.
        let (mut before, mut after) = (0, 0);
        for depth in DEPTHS {
            let (dive, pts) = pixels(depth);
            let (leg, v, skip) = (&dive.leg, dive.view, dive.skip);
            let half = table(leg);
            for &u in &pts {
                if true_orbit(leg, v, skip, u, 60_000).0 == End::Spent {
                    continue;
                }
                before += shader_orbit(leg, &half, v, skip, u.f32s(), STEPS, 0).unfinished() as usize;
                after += shader_orbit(leg, &half, v, skip, u.f32s(), STEPS, EXTRA).unfinished() as usize;
            }
        }
        assert!(before >= 100, "only {before} unfinished after the first pass");
        assert!(
            after * 3 <= before,
            "{after} unfinished after the second pass, {before} after the first"
        );
    }

    #[test]
    fn the_search_finds_half_open_ground() {
        for seed in [3, 4, 5] {
            let open = openness(&find_leg(seed));
            assert!((0.3..=0.8).contains(&open), "seed {seed}: {open}");
        }
    }

    #[test]
    fn falls_through_leg_after_leg() {
        let mut dive = Dive::new();
        let first = dive.leg.nucleus;
        let mut legs = 0;
        let mut at = first;
        for _ in 0..200 {
            dive.fast_forward(0.5);
            if dive.leg.nucleus != at {
                legs += 1;
                at = dive.leg.nucleus;
                // A new leg starts at the top, looking at the whole set.
                assert!(
                    (dive.view.ln_s - DISSOLVE_TO.ln()).abs() < 0.6,
                    "starts at {}",
                    dive.view.ln_s
                );
                assert!(dive.view.center.abs() < 2.0);
            }
            // Never nearer the copy than where the dissolve ends.
            assert!(dive.view.ln_s > (DISSOLVE_TO * dive.leg.size.abs()).ln() - 0.06);
            assert!(dive.params.iter().flatten().all(|x| x.is_finite()));
        }
        assert!(legs >= 3, "{legs} legs in 100 e-folds");
    }

    #[test]
    fn the_handover_keeps_the_picture() {
        // A point of the plane is at the same place on screen in a view and
        // in that view handed on to the next leg.
        let dive = Dive::new();
        let v = View {
            center: dive.leg.nucleus + Z::new(3.0, -2.0).scale(dive.leg.size.abs()),
            ln_s: (5.0 * dive.leg.size.abs()).ln(),
            theta: 0.7,
        };
        let w = dive.handed_on(v);
        let ps = Z::new(0.4, -0.3);
        let here = v.center + turn(v.theta, ps).scale(v.ln_s.exp());
        let there = w.center + turn(w.theta, ps).scale(w.ln_s.exp());
        let back = dive.leg.nucleus + there * dive.leg.size;
        assert!((here - back).abs() < 1e-6 * v.ln_s.exp(), "{here:?} vs {back:?}");
    }
}
