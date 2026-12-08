//! Pearl's group and its fall, worked out in 64-bit floats.
//!
//! The picture is the limit set of a group of Möbius maps with two
//! generators,
//!
//!     a(z) = mu + 1/z        b(z) = z + 2
//!
//! (the Maskit slice of D. Mumford, C. Series and D. Wright's "Indra's
//! Pearls"). One complex number, mu, shapes all of it. This driver moves mu
//! slowly round a small loop as the harmony moves, and hands the shader what
//! it needs to find its way about the group for that mu:
//!
//! - the two fixed points of `a`. Seen from them `a` is plain multiplication
//!   by one complex number, lambda: a turn and a shrink. The picture is
//!   drawn in that coordinate, so that it falls for ever into the fixed
//!   point at its centre and one step of lambda later is the same picture;
//! - a short basis of the lattice that log(lambda) and 2*pi*i span. The
//!   shader takes a point to its best copy under all the powers of `a` at
//!   once by rounding in that basis;
//! - how far the fall has got: e-folds and a turn, kept in 64 bits and
//!   wrapped by one step of lambda whenever they have gone that far, which
//!   changes nothing that is drawn. So the numbers the shader gets stay
//!   small however long the fall lasts, and when mu moves, the view does
//!   not jump.
//!
//! The strings wind tightest, and the picture is fullest, just inside the
//! edge of the part of the slice where the group is discrete, which is also
//! where the shader's way of folding a point is exact. The loop runs along
//! that edge and keeps inside it: the tests measure how far (`clearance`),
//! hold the loop to it, and check the shader's fold, redone here in its own
//! 32-bit floats, against pearls found by writing out the group's words.
//!
//! To look at one place on the loop, set the environment variable
//! `BUTTERCANDY_PEARL` to a number from 0 to 1 and the harmony is ignored.

use std::f64::consts::TAU;

use super::driver::{Driver, PARAMS};
use crate::audio::analysis::Analysis;

type C = (f64, f64);

fn div(a: C, b: C) -> C {
    let n = b.0 * b.0 + b.1 * b.1;
    ((a.0 * b.0 + a.1 * b.1) / n, (a.1 * b.0 - a.0 * b.1) / n)
}

fn abs(a: C) -> f64 {
    a.0.hypot(a.1)
}

/// The principal square root.
fn sqrt(a: C) -> C {
    let r = abs(a);
    let re = ((r + a.0) * 0.5).max(0.0).sqrt();
    let im = ((r - a.0) * 0.5).max(0.0).sqrt();
    (re, if a.1 < 0.0 { -im } else { im })
}

/// The centre of the loop mu goes round, the half-axes of the loop (along
/// the edge of the slice, and away from it), and the direction along the
/// edge there. The edge is scalloped: the loop lies off the stretch of it
/// between the cusps where a^10 b^-1 and a^11 b^-1 turn parabolic, so the
/// necklace has ten or eleven pearls to a turn. Move it, and the tests have
/// to pass again: the shader's rounding is only sure of the best power of
/// `a` where the lattice is as square as it is here.
const CENTRE: C = (0.0355, 1.9238);
const ALONG: f64 = 0.007;
const ACROSS: f64 = 0.003;
const EDGE: C = (0.61, -0.79);

/// mu, for the harmony at `h` (0..1, cyclic). `hand` is 1 or -1: the two
/// mirror images of the picture.
fn mu_at(h: f64, hand: f64) -> C {
    let (s, c) = (TAU * h).sin_cos();
    let x = CENTRE.0 + ALONG * c * EDGE.0 - ACROSS * s * EDGE.1;
    let y = CENTRE.1 + ALONG * c * EDGE.1 + ACROSS * s * EDGE.0;
    (hand * x, y)
}

/// What the shader needs to know about the group for one mu.
#[derive(Clone, Copy, Debug)]
struct Group {
    mu: C,
    /// The fixed points of `a`: the one it draws everything towards, and
    /// the one it draws everything away from.
    sink: C,
    source: C,
    /// log(lambda), lambda being what `a` multiplies by, seen from its
    /// fixed points: (log of the shrink, the turn).
    step: C,
    /// A short basis of the lattice spanned by `step` and (0, 2 pi).
    basis: [C; 2],
}

impl Group {
    fn new(mu: C) -> Group {
        // z = mu + 1/z: z^2 - mu z - 1 = 0. The roots multiply to -1, and
        // the derivative of `a` at a root z is -1/z^2: the root outside the
        // unit circle draws.
        let root = sqrt((mu.0 * mu.0 - mu.1 * mu.1 + 4.0, 2.0 * mu.0 * mu.1));
        let one = ((mu.0 + root.0) * 0.5, (mu.1 + root.1) * 0.5);
        let other = ((mu.0 - root.0) * 0.5, (mu.1 - root.1) * 0.5);
        let (sink, source) = if abs(one) > abs(other) {
            (one, other)
        } else {
            (other, one)
        };
        let lambda = div(source, sink);
        let step = (abs(lambda).ln(), lambda.1.atan2(lambda.0));

        // Lagrange's reduction: take the shorter from the longer until
        // nothing shorter comes of it.
        let dot = |a: C, b: C| a.0 * b.0 + a.1 * b.1;
        let (mut u, mut v) = (step, (0.0, TAU));
        for _ in 0..64 {
            if dot(u, u) > dot(v, v) {
                (u, v) = (v, u);
            }
            let k = (dot(u, v) / dot(u, u)).round();
            if k == 0.0 {
                break;
            }
            v = (v.0 - k * u.0, v.1 - k * u.1);
        }
        Group {
            mu,
            sink,
            source,
            step,
            basis: [u, v],
        }
    }
}

pub struct Necklace {
    /// Where on the loop mu is, 0..1: the harmony, followed slowly.
    place: f64,
    /// A place to hold to, whatever the harmony does (a testing aid).
    pinned: Option<f64>,
    hand: f64,
    group: Group,
    /// The fall since the last wrap: e-folds, and the turn of the view.
    fall: f64,
    turn: f64,
    /// How many times the fall has wrapped, counted round `WAVE`.
    wraps: u32,
    /// The analyser's clock when last seen.
    phase: f32,
    started: bool,
}

impl Necklace {
    pub fn new() -> Necklace {
        let pinned = std::env::var("BUTTERCANDY_PEARL")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .map(|v| v.rem_euclid(1.0));
        let place = pinned.unwrap_or(0.0);
        Necklace {
            place,
            pinned,
            hand: 1.0,
            group: Group::new(mu_at(place, 1.0)),
            fall: 0.0,
            turn: 0.0,
            wraps: 0,
            phase: 0.0,
            started: false,
        }
    }

    /// Fall `fall` e-folds further and turn the view by `turn`, wrapping by
    /// whole steps of lambda: a step later the picture is the same picture.
    fn advance(&mut self, fall: f64, turn: f64) {
        let (shrink, twist) = (-self.group.step.0, self.group.step.1);
        self.fall += fall;
        self.turn += turn;
        while self.fall >= shrink {
            self.fall -= shrink;
            self.turn -= twist;
            self.wraps = (self.wraps + 1) % WAVE;
        }
        while self.fall < 0.0 {
            self.fall += shrink;
            self.turn += twist;
            self.wraps = (self.wraps + WAVE - 1) % WAVE;
        }
        self.turn = (self.turn + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5;
    }

    /// Move mu to `place` on its loop. Lambda moves with it, and each pearl
    /// of the necklace moves the more, the more steps of lambda it is from
    /// the pearl the view is fixed to. So the view is fixed to the pearl
    /// `HELD` steps in, half way into the picture: that one stays where it
    /// is, and the necklace winds a little tighter or looser round it.
    fn move_to(&mut self, place: f64) {
        let before = self.group.step;
        self.place = place;
        self.group = Group::new(mu_at(place, self.hand));
        let after = self.group.step;
        self.advance(-HELD * (after.0 - before.0), HELD * (after.1 - before.1));
    }
}

/// The pearl the view is fixed to when mu moves: this many steps of lambda
/// in from the edge of the picture, which is about one turn of the necklace.
const HELD: f64 = 10.0;

/// How fast mu may go round its loop, in loops a second, and how fast the
/// view falls, in e-folds a second. The first is kept small against the
/// second: mu winds the necklace, and wound too fast the pearls deep in the
/// picture would run back up the fall.
const FOLLOW: f64 = 0.015;
const FALL: f64 = 0.05;

/// The pearls' colours come in waves down the strings, and fall with the
/// pearls: a wave is this many steps of lambda long. The shader is told how
/// far through a wave the fall is, so a wrap does not move the colours.
const WAVE: u32 = 7;

/// How fast the view turns for each e-fold it falls, as a share of the turn
/// that would hold the necklace still on the screen while its pearls ran out
/// along it. At 0 the pearls run straight out from the centre and the
/// necklace wheels round.
const RIDE: f64 = 0.5;

impl Driver for Necklace {
    fn update(&mut self, analysis: &Analysis, dt: f32) {
        let dt = dt as f64;
        let react = analysis.reactivity.clamp(0.0, 1.0) as f64;
        let pace = 0.5 + 0.5 * react;

        // mu follows the harmony the short way round, and slowly: a small
        // change to it moves every pearl there is.
        let want = self.pinned.unwrap_or(analysis.harmony as f64);
        if !self.started {
            self.place = want;
            self.started = true;
        }
        let gap = (want - self.place + 0.5).rem_euclid(1.0) - 0.5;
        let ease = 1.0 - (-dt / 8.0).exp();
        let step = (gap * ease).clamp(-FOLLOW * dt, FOLLOW * dt);
        self.move_to((self.place + step).rem_euclid(1.0));

        // The fall: steady, and faster when the music is louder.
        let dphase = (analysis.phase - self.phase).clamp(0.0, 0.2) as f64;
        self.phase = analysis.phase;
        let fall = (FALL * dt + 0.02 * dphase) * pace;
        let (shrink, twist) = (-self.group.step.0, self.group.step.1);
        self.advance(fall, -RIDE * fall * twist / shrink);
    }

    fn params(&self) -> [[f32; 4]; PARAMS] {
        let g = &self.group;
        let [u, v] = g.basis;
        let det = u.0 * v.1 - u.1 * v.0;
        let mut p = [[0.0; 4]; PARAMS];
        p[0] = [g.mu.0 as f32, g.mu.1 as f32, self.fall as f32, self.turn as f32];
        p[1] = [g.sink.0 as f32, g.sink.1 as f32, g.source.0 as f32, g.source.1 as f32];
        p[2] = [u.0 as f32, u.1 as f32, v.0 as f32, v.1 as f32];
        // The inverse of the basis: a point's two coordinates in it.
        p[3] = [
            (v.1 / det) as f32,
            (-v.0 / det) as f32,
            (-u.1 / det) as f32,
            (u.0 / det) as f32,
        ];
        let through = (self.wraps as f64 + self.fall / -g.step.0) / WAVE as f64;
        p[4] = [-g.step.0 as f32, g.step.1 as f32, through as f32, WAVE as f32];
        p
    }

    fn take_data(&mut self) -> Option<&[f32]> {
        None
    }

    fn resend(&mut self) {}

    fn shuffle(&mut self, seed: u64) {
        // Either mirror image, and anywhere in the turn.
        let bits = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.hand = if bits >> 63 == 0 { 1.0 } else { -1.0 };
        self.turn = ((bits >> 11) as f64 / (1u64 << 53) as f64 - 0.5) * TAU;
        self.group = Group::new(mu_at(self.place, self.hand));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mul(a: C, b: C) -> C {
        (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
    }

    fn sub(a: C, b: C) -> C {
        (a.0 - b.0, a.1 - b.1)
    }

    impl Group {
        /// The circle on which the k-th power of `a` neither stretches nor
        /// shrinks (its isometric circle), as (centre, radius). Inside it the
        /// power stretches, and the shader's fold applies it.
        fn stretch_circle(&self, k: i32) -> (C, f64) {
            let l = (self.step.0 * k as f64).exp();
            let (s, c) = (self.step.1 * k as f64).sin_cos();
            let lam = (l * c, l * s);
            let less = (lam.0 - 1.0, lam.1);
            let centre = div(sub(mul(self.sink, lam), self.source), less);
            (centre, l.sqrt() * abs(sub(self.sink, self.source)) / abs(less))
        }

        /// How far the stretch circles of all the powers of `a` keep from the
        /// same circles moved along by `b`, apart from the two pairs that touch
        /// by construction. While this is positive the powers of `a` and the
        /// powers of `b` each have their own ground (Klein's combination
        /// theorem): the group is discrete, and folding by the two in turn, as
        /// the shader does, is exact.
        fn clearance(&self, powers: i32) -> f64 {
            let circles: Vec<(C, f64, i32)> = (-powers..=powers)
                .filter(|&k| k != 0)
                .map(|k| {
                    let (c, r) = self.stretch_circle(k);
                    (c, r, k)
                })
                .collect();
            let mut least = f64::INFINITY;
            for &(c1, r1, k1) in &circles {
                for &(c2, r2, k2) in &circles {
                    if k1 == k2 && k1.abs() == 1 {
                        continue;
                    }
                    least = least.min(abs(sub(c1, (c2.0 + 2.0, c2.1))) - r1 - r2);
                }
            }
            least
        }
    }

    fn close(a: C, b: C, eps: f64) -> bool {
        abs(sub(a, b)) < eps
    }

    fn a(mu: C, z: C) -> C {
        let inv = div((1.0, 0.0), z);
        (mu.0 + inv.0, mu.1 + inv.1)
    }

    #[test]
    fn the_fixed_points_are_fixed() {
        for i in 0..24 {
            for hand in [1.0, -1.0] {
                let g = Group::new(mu_at(i as f64 / 24.0, hand));
                assert!(close(a(g.mu, g.sink), g.sink, 1e-12));
                assert!(close(a(g.mu, g.source), g.source, 1e-12));
                // The sink draws: lambda is inside the unit circle.
                assert!(g.step.0 < 0.0);
                // And a step of lambda is `a`: try it on a point.
                let z = (0.3, 0.7);
                let seen = |z: C| div(sub(z, g.sink), sub(z, g.source));
                let lam = ((g.step.0).exp() * g.step.1.cos(), (g.step.0).exp() * g.step.1.sin());
                assert!(close(seen(a(g.mu, z)), mul(lam, seen(z)), 1e-12));
            }
        }
    }

    #[test]
    fn the_basis_is_short_and_spans_the_lattice() {
        for i in 0..48 {
            let g = Group::new(mu_at(i as f64 / 48.0, 1.0));
            let [u, v] = g.basis;
            // Same lattice: the same area, and both vectors whole
            // combinations of the two it is made from.
            let det = u.0 * v.1 - u.1 * v.0;
            assert!((det.abs() - (g.step.0 * TAU).abs()).abs() < 1e-9);
            for w in [u, v] {
                let k = w.0 / g.step.0;
                let j = (w.1 - k * g.step.1) / TAU;
                assert!((k - k.round()).abs() < 1e-9 && (j - j.round()).abs() < 1e-9);
            }
            // Short: neither can be shortened by the other.
            let dot = u.0 * v.0 + u.1 * v.1;
            assert!(2.0 * dot.abs() <= (u.0 * u.0 + u.1 * u.1) * (1.0 + 1e-9));
            assert!(u.0 * u.0 + u.1 * u.1 <= v.0 * v.0 + v.1 * v.1);
        }
    }

    #[test]
    fn the_first_stretch_circles_are_the_unit_circles() {
        let g = Group::new(mu_at(0.3, 1.0));
        // `a` stretches inside the unit circle, its inverse inside the unit
        // circle round mu.
        let (c, r) = g.stretch_circle(1);
        assert!(close(c, (0.0, 0.0), 1e-12) && (r - 1.0).abs() < 1e-12);
        let (c, r) = g.stretch_circle(-1);
        assert!(close(c, g.mu, 1e-12) && (r - 1.0).abs() < 1e-12);
    }

    #[test]
    fn the_loop_keeps_inside_the_slice() {
        for i in 0..240 {
            for hand in [1.0, -1.0] {
                let g = Group::new(mu_at(i as f64 / 240.0, hand));
                let clear = g.clearance(80);
                assert!(clear > 0.1, "at {i}/240: clearance {clear}");
            }
        }
        // The measure does tell: just over the edge, by the cusp where
        // a^10 b^-1 turns parabolic, it fails.
        assert!(Group::new((0.0363, 1.905)).clearance(80) < 0.0);
        // And far inside it is the plain half unit between the unit circles.
        assert!(Group::new((0.5, 2.5)).clearance(80) > 0.4);
    }

    type F = [f32; 2];

    fn fmul(a: F, b: F) -> F {
        [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
    }

    fn fdiv(a: F, b: F) -> F {
        let n = b[0] * b[0] + b[1] * b[1];
        [(a[0] * b[0] + a[1] * b[1]) / n, (a[1] * b[0] - a[0] * b[1]) / n]
    }

    fn fsub(a: F, b: F) -> F {
        [a[0] - b[0], a[1] - b[1]]
    }

    fn fadd(a: F, b: F) -> F {
        [a[0] + b[0], a[1] + b[1]]
    }

    fn fscale(a: F, k: f32) -> F {
        [a[0] * k, a[1] * k]
    }

    fn fdot(a: F, b: F) -> f32 {
        a[0] * b[0] + a[1] * b[1]
    }

    /// pearl.wgsl's `spread`, `settle` and `fold` and the disc `scene` makes
    /// of them, in the shader's own 32-bit floats and from the numbers the
    /// driver sends: the pearl the screen point `ps` is on, as (centre,
    /// radius) on the screen, or `None` on the dark. Change them together.
    fn shader_pearl(params: &[[f32; 4]; PARAMS], ps: F, px: f32) -> Option<(F, f32)> {
        let mu = [params[0][0], params[0][1]];
        let (fall, turn) = (params[0][2], params[0][3]);
        let sink = [params[1][0], params[1][1]];
        let source = [params[1][2], params[1][3]];
        let gu = [params[2][0], params[2][1]];
        let gv = [params[2][2], params[2][3]];
        let inv = params[3];
        let spread = |v: F| {
            let e = v[0].exp();
            0.5 * (e + 1.0 / e) - v[1].cos()
        };
        let settle = |v: F| {
            let t = [inv[0] * v[0] + inv[1] * v[1], inv[2] * v[0] + inv[3] * v[1]];
            let c = [(t[0] + 0.5).floor(), (t[1] + 0.5).floor()];
            let f = fsub(t, c);
            let r = fsub(fsub(v, fscale(gu, c[0])), fscale(gv, c[1]));
            let du = fscale(gu, if f[0] >= 0.0 { 1.0 } else { -1.0 });
            let dv = fscale(gv, if f[1] >= 0.0 { 1.0 } else { -1.0 });
            let mut best = r;
            let mut least = spread(r);
            let ra = fsub(r, du);
            for cand in [ra, fsub(r, dv), fsub(ra, dv)] {
                if spread(cand) < least {
                    least = spread(cand);
                    best = cand;
                }
            }
            best
        };
        let one = [1.0, 0.0];
        let gap = fsub(sink, source);
        let len = |a: F| fdot(a, a).sqrt();
        let v0 = settle([len(ps).max(1e-30).ln() - fall, ps[1].atan2(ps[0]) + turn]);
        let mut xi = fscale([v0[1].cos(), v0[1].sin()], v0[0].exp());
        let c = fdiv(xi, ps);
        let (mut p, mut q, mut r, mut s) = (fmul(source, c), fscale(sink, -1.0), c, [-1.0, 0.0]);
        let mut w = fdiv(fsub(fmul(source, xi), sink), fsub(xi, one));
        let mut grow = len(c) * len(gap) / fdot(fsub(xi, one), fsub(xi, one));
        for _ in 0..24 {
            let mid = if w[1] < 0.5 * mu[1] { 0.0 } else { mu[0] };
            let m = 2.0 * ((w[0] - mid) * 0.5 + 0.5).floor();
            w[0] -= m;
            p = fsub(p, fscale(r, m));
            q = fsub(q, fscale(s, m));
            let room = 1.0f32.max((-w[1]).max(w[1] - mu[1]));
            if grow * px > 0.35 * room {
                break;
            }
            let x0 = fdiv(fsub(w, sink), fsub(w, source));
            let v = [0.5 * fdot(x0, x0).max(1e-30).ln(), x0[1].atan2(x0[0])];
            let v1 = settle(v);
            if spread(v1) > spread(v) * 0.99999 - 1e-7 {
                break;
            }
            xi = fscale([v1[1].cos(), v1[1].sin()], v1[0].exp());
            let l = fdiv(xi, x0);
            let a = fsub(fmul(source, l), sink);
            let b = fsub(l, one);
            let d = fsub(source, fmul(sink, l));
            let k = 1.0 / (fdot(a, a) + 2.0 * fdot(b, b) + fdot(d, d)).sqrt();
            let p1 = fscale(fadd(fmul(a, p), fmul(b, r)), k);
            let q1 = fscale(fadd(fmul(a, q), fmul(b, s)), k);
            r = fscale(fadd(fmul(b, p), fmul(d, r)), k);
            s = fscale(fadd(fmul(b, q), fmul(d, s)), k);
            (p, q) = (p1, q1);
            let w1 = fdiv(fsub(fmul(source, xi), sink), fsub(xi, one));
            grow *= len(l) * fdot(fsub(w1, source), fsub(w1, source)) / fdot(fsub(w, source), fsub(w, source));
            w = w1;
        }
        let top = mu[1];
        let (below, above) = (w[1] < 0.0, w[1] > top);
        if !below && !above {
            return None;
        }
        let mut wty = w[1];
        if above {
            p = fsub(p, fscale([-r[1], r[0]], top));
            q = fsub(q, fscale([-s[1], s[0]], top));
            wty = top - w[1];
        }
        let lean = p[1] * r[0] - p[0] * r[1];
        let k = [
            p[0] * s[0] + p[1] * s[1] - q[0] * r[0] - q[1] * r[1],
            p[0] * s[1] - p[1] * s[0] - q[1] * r[0] + q[0] * r[1],
        ];
        let zs = [k[1] / (2.0 * lean), -k[0] / (2.0 * lean)];
        let h = -wty / grow;
        let off = len(fsub(ps, zs));
        Some((zs, h + (h * h + off * off).sqrt()))
    }

    type M = [C; 4];

    fn mmul(a: M, b: M) -> M {
        let add = |x: C, y: C| (x.0 + y.0, x.1 + y.1);
        [
            add(mul(a[0], b[0]), mul(a[1], b[2])),
            add(mul(a[0], b[1]), mul(a[1], b[3])),
            add(mul(a[2], b[0]), mul(a[3], b[2])),
            add(mul(a[2], b[1]), mul(a[3], b[3])),
        ]
    }

    /// Every disc inside the strip that a word of the group, up to `length`
    /// letters, carries the lower half plane to, as (centre, radius): the
    /// pearls, found the slow and certain way.
    fn pearls_by_words(mu: C, length: usize) -> Vec<(C, f64)> {
        let (o, l) = ((0.0, 0.0), (1.0, 0.0));
        // a, its inverse, b, its inverse.
        let letters: [M; 4] = [
            [mu, l, l, o],
            [o, l, l, (-mu.0, -mu.1)],
            [l, (2.0, 0.0), o, l],
            [l, (-2.0, 0.0), o, l],
        ];
        let mut found: Vec<(C, f64)> = Vec::new();
        let mut words: Vec<(usize, M)> = vec![(usize::MAX, [l, o, o, l])];
        for _ in 0..length {
            let mut longer = Vec::new();
            for &(last, m) in &words {
                for (i, letter) in letters.iter().enumerate() {
                    // Not a letter straight after its own inverse.
                    if last != usize::MAX && (last ^ 1) == i {
                        continue;
                    }
                    let mut n = mmul(m, *letter);
                    let size = n.iter().map(|&x| abs(x)).fold(0.0, f64::max);
                    n = n.map(|x| (x.0 / size, x.1 / size));
                    longer.push((i, n));
                    // Where it takes the real line: a circle, centred on the
                    // image of the mirror image of the point it sends to
                    // infinity.
                    if abs(n[2]) < 1e-12 {
                        continue;
                    }
                    let pole = div((-n[3].0, -n[3].1), n[2]);
                    if pole.1.abs() < 1e-9 {
                        continue;
                    }
                    let at = |z: C| {
                        let num = mul(n[0], z);
                        let den = mul(n[2], z);
                        div((num.0 + n[1].0, num.1 + n[1].1), (den.0 + n[3].0, den.1 + n[3].1))
                    };
                    let centre = at((pole.0, -pole.1));
                    let radius = abs(sub(centre, at((0.3, 0.0))));
                    if centre.1 > 0.0 && centre.1 < mu.1 && radius < 1.0 {
                        let centre = (centre.0.rem_euclid(2.0), centre.1);
                        if !found
                            .iter()
                            .any(|&(c, r)| abs(sub(c, centre)) < 1e-7 && (r - radius).abs() < 1e-7)
                        {
                            found.push((centre, radius));
                        }
                    }
                }
            }
            words = longer;
        }
        found
    }

    /// The circle through three points, as (centre, radius).
    fn circle_through(a: C, b: C, c: C) -> (C, f64) {
        let (ab, ac) = (sub(b, a), sub(c, a));
        let d = 2.0 * (ab.0 * ac.1 - ab.1 * ac.0);
        let (lb, lc) = (ab.0 * ab.0 + ab.1 * ab.1, ac.0 * ac.0 + ac.1 * ac.1);
        let centre = (a.0 + (ac.1 * lb - ab.1 * lc) / d, a.1 + (ab.0 * lc - ac.0 * lb) / d);
        (centre, abs(sub(centre, a)))
    }

    #[test]
    fn the_shaders_fold_finds_the_pearls_the_words_make() {
        for (place, hand) in [(0.0, 1.0), (0.3, 1.0), (0.55, -1.0), (0.8, 1.0)] {
            let mut n = Necklace::new();
            n.hand = hand;
            n.place = place;
            n.group = Group::new(mu_at(place, hand));
            // Some way into the fall, and turned.
            n.advance(0.07, 1.1);
            let g = n.group;
            let params = n.params();
            let mut pearls = pearls_by_words(g.mu, 7);
            pearls.sort_by(|a, b| b.1.total_cmp(&a.1));
            assert!(pearls.len() > 500);
            // The first of them hang from the two lines: a's image of the
            // lower half plane's edge is a circle of diameter 1 / Im mu.
            assert!((pearls[0].1 - 0.5 / g.mu.1).abs() < 1e-9);
            // Where the screen shows a point of the group's plane: seen from
            // a's fixed points, then by the view.
            let shown = |z: C| {
                let seen = div(sub(z, g.sink), sub(z, g.source));
                let scale = n.fall.exp();
                let (st, ct) = (-n.turn).sin_cos();
                mul((seen.0 * scale, seen.1 * scale), (ct, st))
            };
            let mut tried = 0;
            for (i, &(centre, radius)) in pearls.iter().take(400).enumerate() {
                let on = |th: f64, out: f64| (centre.0 + out * th.cos(), centre.1 + out * th.sin());
                // The pearl as the screen shows it: a circle still.
                let (mid, size) =
                    circle_through(shown(on(0.0, radius)), shown(on(2.1, radius)), shown(on(4.2, radius)));
                // Only what a screen has room for, and can tell from a dot.
                if abs(mid) > 2.0 || !(2e-4..1.0).contains(&size) {
                    continue;
                }
                for j in 0..4 {
                    let ps = shown(on(1.7 * i as f64 + 2.3 * j as f64, radius * (0.2 + 0.2 * j as f64)));
                    let found = shader_pearl(&params, [ps.0 as f32, ps.1 as f32], 1e-9);
                    let (zs, rs) = found.unwrap_or_else(|| panic!("pearl {i} at {centre:?} was missed"));
                    // To a hundredth of a pixel of a big screen, or a
                    // five-hundredth of the pearl.
                    let slack = 1e-5 + 2e-3 * size;
                    let zs = (zs[0] as f64, zs[1] as f64);
                    assert!(
                        abs(sub(zs, mid)) < slack && (rs as f64 - size).abs() < slack,
                        "pearl {i}: {zs:?} {rs} on the screen, for {mid:?} {size}"
                    );
                    tried += 1;
                }
            }
            assert!(tried > 600, "only {tried} points tried");
        }
    }

    #[test]
    fn a_wrap_moves_no_pearl() {
        // The picture just before the fall wraps and just after, by the
        // shader's own arithmetic, all over a screen.
        let mut n = Necklace::new();
        n.move_to(0.4);
        let shrink = -n.group.step.0;
        n.advance(shrink - n.fall - 1e-7, 0.7);
        let before = n.params();
        n.advance(2e-7, 0.0);
        let after = n.params();
        assert!(after[0][2] < before[0][2]);
        let (mut pearls, mut differ) = (0, 0);
        for i in 0..90 {
            for j in 0..50 {
                let ps = [-1.77 + 0.04 * i as f32, -0.99 + 0.04 * j as f32];
                match (shader_pearl(&before, ps, 1e-9), shader_pearl(&after, ps, 1e-9)) {
                    (Some((za, ra)), Some((zb, rb))) => {
                        pearls += 1;
                        let slack = 1e-5 + 2e-3 * ra;
                        if (za[0] - zb[0]).hypot(za[1] - zb[1]) > slack || (ra - rb).abs() > slack {
                            differ += 1;
                        }
                    }
                    (None, None) => {}
                    // On a rim, where the last bit of a float decides.
                    _ => differ += 1,
                }
            }
        }
        assert!(pearls > 1000, "only {pearls} points on pearls");
        assert!(differ * 200 < pearls, "{differ} of {pearls} points differ");
    }

    #[test]
    fn the_fall_wraps_without_a_jump() {
        let mut n = Necklace::new();
        let (shrink, twist) = (-n.group.step.0, n.group.step.1);
        n.advance(shrink * 0.999, 0.3);
        let before = (n.fall, n.turn);
        n.advance(shrink * 0.002, 0.0);
        // One step of lambda was taken off, and the same step off the turn.
        assert!((n.fall - (before.0 + shrink * 0.002 - shrink)).abs() < 1e-12);
        let turned = (before.1 - twist - n.turn).rem_euclid(TAU);
        assert!(turned < 1e-9 || TAU - turned < 1e-9);
        assert!(n.fall >= 0.0 && n.fall < shrink);
    }

    #[test]
    fn mu_moves_and_the_middle_of_the_picture_stays() {
        let mut n = Necklace::new();
        n.move_to(0.2);
        n.advance(0.05, 0.4);
        // Where the screen shows the pearl k steps of lambda in: how far
        // out (as a logarithm), and how far round.
        let shown = |n: &Necklace, k: f64| (k * n.group.step.0 + n.fall, k * n.group.step.1 - n.turn);
        let wraps = n.wraps;
        let (held, edge) = (shown(&n, HELD), shown(&n, 0.0));
        n.move_to(0.23);
        assert_eq!(n.wraps, wraps);
        assert!(close(shown(&n, HELD), held, 1e-12));
        assert!(!close(shown(&n, 0.0), edge, 1e-4));
    }

    #[test]
    fn the_fall_outruns_the_winding() {
        // At the slowest the view falls (reactivity 0), and mu going round
        // as fast as it may, no pearl within a turn of the one the view is
        // fixed to is carried back up the fall.
        for hand in [1.0, -1.0] {
            for i in 0..240 {
                let at = |h: f64| -Group::new(mu_at(h, hand)).step.0;
                let h = i as f64 / 240.0;
                let winding = (at(h + 1e-4) - at(h - 1e-4)) / 2e-4 * FOLLOW;
                assert!(11.0 * winding.abs() < 0.5 * FALL, "at {i}/240: {winding}");
            }
        }
    }

    #[test]
    fn the_numbers_stay_small_however_long_the_fall() {
        let mut n = Necklace::new();
        let shrink = -n.group.step.0;
        // Some hours of frames, of uneven lengths.
        for i in 0..2_000_000 {
            n.advance(0.0008 + 0.0002 * (i % 7) as f64, -0.004);
            if i % 1000 == 0 {
                let p = n.params();
                assert!((0.0..=shrink as f32).contains(&p[0][2]), "fall {}", p[0][2]);
                assert!(p[0][3].abs() <= std::f32::consts::PI, "turn {}", p[0][3]);
                assert!((0.0..=1.0).contains(&p[4][2]), "wave {}", p[4][2]);
            }
        }
    }

    #[test]
    fn the_colours_keep_their_place_over_a_wrap() {
        let mut n = Necklace::new();
        let shrink = -n.group.step.0;
        // How far through a wave of colour the fall is: it goes on evenly
        // through every wrap, and comes round after WAVE of them.
        let mut last = n.params()[4][2] as f64;
        let mut round = 0;
        for _ in 0..(WAVE * 40 + 5) {
            n.advance(shrink / 40.0, 0.0);
            let now = n.params()[4][2] as f64;
            let step = (now - last).rem_euclid(1.0);
            assert!((step - 1.0 / (40.0 * WAVE as f64)).abs() < 1e-6, "a step of {step}");
            if now < last {
                round += 1;
            }
            last = now;
        }
        assert_eq!(round, 1);
    }
}
