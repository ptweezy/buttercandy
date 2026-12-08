//! Rock Candy's numbers, worked out again on the CPU.
//!
//! The Rock Candy shader runs one rule over and over: mirror, turn, enlarge,
//! shift. Some of its constants are chosen by hand and the rest follow from
//! them (the turn as a matrix, the shift that keeps STAR where it is, the
//! radius of the shell the fall is drawn in, the box that holds every
//! crystal), and the picture is only whole, and the fall only seamless,
//! while they agree. This works the second group out from the first, both
//! read from the shader's own source, and prints what they should be when
//! they have drifted. It also runs the shader's distance function to check
//! what the constants are for: that the box test never changes an answer,
//! that one shell meets the next without a step, and that the eye's path
//! keeps clear of the crystals.
//!
//! The rule is repeated here (`Rule::gem`, `Rule::dist`): change it and the
//! shader's `gem` and `dist` together.

use super::presets::{PRESETS, index_of};

type V3 = [f64; 3];
/// Columns, as WGSL writes a matrix.
type M3 = [V3; 3];

/// The radius of the shell, as a share of the room STAR has: to the nearer
/// mirror, or to the first crystal. Less than 1, so that the mirrors of a
/// shell's own first pass stay well away from everything drawn in it.
const SHELL: f64 = 0.8;

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(a: V3) -> f64 {
    dot(a, a).sqrt()
}

fn mul(m: &M3, v: V3) -> V3 {
    add(add(scale(m[0], v[0]), scale(m[1], v[1])), scale(m[2], v[2]))
}

fn transposed(m: &M3) -> M3 {
    [0, 1, 2].map(|i| [m[0][i], m[1][i], m[2][i]])
}

/// `v` turned by `angle` about the unit vector `axis`.
fn turned(v: V3, axis: V3, angle: f64) -> V3 {
    let (s, c) = angle.sin_cos();
    add(
        add(scale(v, c), scale(cross(axis, v), s)),
        scale(axis, dot(axis, v) * (1.0 - c)),
    )
}

/// The numbers of `const NAME: type = value;` in the shader. The value may
/// run over several lines.
fn constant(src: &str, name: &str) -> Vec<f64> {
    let key = format!("\nconst {name}: ");
    let at = src
        .find(&key)
        .unwrap_or_else(|| panic!("the shader has no constant {name}"));
    let rest = &src[at + key.len()..];
    let value = &rest[rest.find('=').unwrap() + 1..rest.find(';').unwrap()];
    value
        .replace("mat3x3f", "")
        .replace("vec3f", "")
        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap_or_else(|_| panic!("{name} = {value}?")))
        .collect()
}

fn scalar(src: &str, name: &str) -> f64 {
    constant(src, name)[0]
}

fn vector(src: &str, name: &str) -> V3 {
    let v = constant(src, name);
    assert_eq!(v.len(), 3, "{name} is not a vec3f");
    [v[0], v[1], v[2]]
}

fn matrix(src: &str, name: &str) -> M3 {
    let v = constant(src, name);
    assert_eq!(v.len(), 9, "{name} is not a mat3x3f");
    [0, 1, 2].map(|c| [v[c * 3], v[c * 3 + 1], v[c * 3 + 2]])
}

fn show(v: V3) -> String {
    format!("vec3f({:.7}, {:.7}, {:.7})", v[0], v[1], v[2])
}

fn show_matrix(m: &M3) -> String {
    format!("mat3x3f(\n  {},\n  {},\n  {},\n)", show(m[0]), show(m[1]), show(m[2]))
}

fn near(a: V3, b: V3) -> bool {
    length(sub(a, b)) < 2e-6
}

struct Rule {
    sc: f64,
    theta: f64,
    axis: V3,
    star: V3,
    hb: V3,
    na: V3,
    da: f64,
    nb: V3,
    db: f64,
    turn: M3,
    step: M3,
    off: V3,
    r0: f64,
    kc: V3,
    ke: V3,
    passes: usize,
}

impl Rule {
    fn read() -> (&'static str, Rule) {
        let src = PRESETS[index_of("rock-candy")].source;
        // The rule worked here is the shader's only while they share it.
        assert!(src.contains("let o = max(a - HB * g, vec3f(0.0));"));
        assert!(src.contains("return max(length(o), max(dot(a, NA) - DA * g, dot(a, NB) - DB * g));"));
        assert!(src.contains("p = STEP * vec3f(a.xy, p.z) - OFF;"));
        assert!(src.contains("var d = (SC - 1.0) * R0;"));
        assert!(src.contains("let out = max(abs(p - KC) - KE, vec3f(0.0));"));
        let rule = Rule {
            sc: scalar(src, "SC"),
            theta: scalar(src, "THETA"),
            axis: vector(src, "AXIS"),
            star: vector(src, "STAR"),
            hb: vector(src, "HB"),
            na: vector(src, "NA"),
            da: scalar(src, "DA"),
            nb: vector(src, "NB"),
            db: scalar(src, "DB"),
            turn: matrix(src, "TURN"),
            step: matrix(src, "STEP"),
            off: vector(src, "OFF"),
            r0: scalar(src, "R0"),
            kc: vector(src, "KC"),
            ke: vector(src, "KE"),
            passes: scalar(src, "ITER") as usize,
        };
        (src, rule)
    }

    /// The shader's `gem`: how far `p` is outside a crystal grown to `g` of
    /// its full size.
    fn gem(&self, p: V3, g: f64) -> f64 {
        let a = p.map(f64::abs);
        let o = [0, 1, 2].map(|i| (a[i] - self.hb[i] * g).max(0.0));
        length(o)
            .max(dot(a, self.na) - self.da * g)
            .max(dot(a, self.nb) - self.db * g)
    }

    /// The shader's `dist` at `tau` of the fall: the distance, and the most
    /// it could have been in that shell. `fine` is the shader's (infinite
    /// for every crystal full grown and none too small to draw), and `boxed`
    /// is whether to stop a pass early by the box test, as the shader does.
    fn dist(&self, x: V3, tau: f64, fine: f64, boxed: bool) -> (f64, f64) {
        let l = -0.5 * dot(x, x).ln() / self.sc.ln();
        let e = (tau + l).floor() - tau;
        let sc = self.sc.powf(e);
        let unit = self.r0 * sc;
        let mut p = add(self.star, scale(turned(x, self.axis, self.theta * e), unit));
        let lim = fine / sc;
        let most = (self.sc - 1.0) * self.r0;
        let (mut d, mut k) = (most, 1.0);
        for _ in 0..self.passes {
            d = d.min(self.gem(p, (1.25 * lim / k - 1.25).clamp(0.0, 1.0)) / k);
            p = sub(mul(&self.step, [p[0].abs(), p[1].abs(), p[2]]), self.off);
            k *= self.sc;
            if k > lim {
                break;
            }
            if boxed {
                let out = [0, 1, 2].map(|i| ((p[i] - self.kc[i]).abs() - self.ke[i]).max(0.0));
                if dot(out, out) > d * d * k * k {
                    break;
                }
            }
        }
        (d / unit, most / unit)
    }

    /// The box that holds every crystal, in the first crystal's frame: its
    /// centre and half its size. Crystals are followed down `depth` passes,
    /// each as the box round it, and the box is widened by the most that
    /// anything smaller could add.
    fn hold(&self, depth: usize) -> (V3, V3) {
        let back = transposed(&self.turn);
        let (mut lo, mut hi) = (scale(self.hb, -1.0), self.hb);
        let unit: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        // A crystal: its centre, its axes, and its size beside the first.
        let mut crystals = vec![([0.0; 3], unit, 1.0)];
        for _ in 0..depth {
            let mut next = Vec::with_capacity(crystals.len() * 4);
            for (c, m, s) in &crystals {
                // Where the pass before this one must have been to land there.
                let c = scale(mul(&back, add(*c, self.off)), 1.0 / self.sc);
                let m = m.map(|col| mul(&back, col));
                let s = s / self.sc;
                let corners: Vec<V3> = (0..8)
                    .map(|i| {
                        let sign = [0, 1, 2].map(|b| if i >> b & 1 == 1 { 1.0 } else { -1.0 });
                        add(c, scale(mul(&m, [0, 1, 2].map(|a| sign[a] * self.hb[a])), s))
                    })
                    .collect();
                // Wholly behind a mirror, it is never reached.
                if (0..2).any(|a| corners.iter().all(|p| p[a] < 0.0)) {
                    continue;
                }
                for p in &corners {
                    for a in 0..2 {
                        hi[a] = hi[a].max(p[a].abs());
                        lo[a] = -hi[a];
                    }
                    lo[2] = lo[2].min(p[2]);
                    hi[2] = hi[2].max(p[2]);
                }
                for mirror in [[1.0, 1.0], [-1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]] {
                    let flip = |v: V3| [v[0] * mirror[0], v[1] * mirror[1], v[2]];
                    next.push((flip(c), m.map(flip), s));
                }
            }
            crystals = next;
        }
        // Nothing lies further from the first crystal's centre than this, so
        // nothing lies further from a crystal `depth` passes down than this
        // made that much smaller.
        let reach = length(self.hb).max(length(self.off) / (self.sc - 1.0));
        let pad = reach * self.sc.powi(-(depth as i32)) + 1e-3;
        (scale(add(lo, hi), 0.5), [0, 1, 2].map(|a| (hi[a] - lo[a]) * 0.5 + pad))
    }
}

/// Numbers between 0 and 1, the same ones every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn direction(&mut self) -> V3 {
        loop {
            let v = [0, 1, 2].map(|_| self.roll() * 2.0 - 1.0);
            let l = length(v);
            if l > 0.1 && l < 1.0 {
                return scale(v, 1.0 / l);
            }
        }
    }
}

#[test]
fn rock_candy_constants_follow() {
    let (_, rule) = Rule::read();
    assert!((length(rule.axis) - 1.0).abs() < 1e-6, "AXIS should be a unit vector");
    assert!((length(rule.na) - 1.0).abs() < 1e-6, "NA should be a unit vector");
    assert!((length(rule.nb) - 1.0).abs() < 1e-6, "NB should be a unit vector");

    let unit: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let turn = unit.map(|v| turned(v, rule.axis, rule.theta));
    let step = turn.map(|v| scale(v, rule.sc));
    let off = sub(mul(&step, rule.star), rule.star);
    // The room STAR has: to the nearer of the two mirrors, and to the first
    // crystal.
    let room = rule.star[0].min(rule.star[1]).min(rule.gem(rule.star, 1.0));
    assert!(room > 0.0, "STAR lies inside the first crystal");
    let r0 = SHELL * room;
    let (kc, ke) = rule.hold(7);
    let fix = format!(
        "in rock-candy.wgsl these should read\nconst LOGSC: f32 = {:.7};\nconst TURN: mat3x3f = {};\n\
         const STEP: mat3x3f = {};\nconst OFF: vec3f = {};\nconst R0: f32 = {r0:.7};\n\
         const KC: vec3f = {};\nconst KE: vec3f = {};",
        rule.sc.ln(),
        show_matrix(&turn),
        show_matrix(&step),
        show(off),
        show(kc),
        show(ke),
    );
    let (src, _) = Rule::read();
    assert!((scalar(src, "LOGSC") - rule.sc.ln()).abs() < 1e-6, "LOGSC: {fix}");
    for c in 0..3 {
        assert!(near(rule.turn[c], turn[c]), "TURN: {fix}");
        assert!(near(rule.step[c], step[c]), "STEP: {fix}");
    }
    assert!(near(rule.off, off), "OFF: {fix}");
    assert!((rule.r0 - r0).abs() < 1e-6, "R0: {fix}");
    // A box too small cuts crystals off; one too big costs every pixel.
    assert!(near(rule.kc, kc), "KC: {fix}");
    assert!(near(rule.ke, ke), "KE: {fix}");
}

#[test]
fn rock_candy_box_changes_nothing() {
    let (_, rule) = Rule::read();
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    for _ in 0..40_000 {
        let x = scale(dice.direction(), 0.03 * 400f64.powf(dice.roll()));
        let tau = dice.roll();
        let (with, _) = rule.dist(x, tau, f64::INFINITY, true);
        let (without, _) = rule.dist(x, tau, f64::INFINITY, false);
        assert!(
            (with - without).abs() < 1e-9,
            "at {x:?}, {tau} of the way through a fall, the box test gives {with} for {without}: \
             KC and KE do not hold every crystal"
        );
    }
}

#[test]
fn rock_candy_shells_meet() {
    let (_, rule) = Rule::read();
    let mut dice = Dice(0x2545_F491_4F6C_DD1D);
    for _ in 0..40_000 {
        let tau = dice.roll();
        // Where one shell ends and the next begins.
        let edge = rule.sc.powf(tau - (dice.roll() * 8.0).floor() + 3.0);
        let u = dice.direction();
        // Crystals down to a few hundredths of the shell's size, some of
        // them part grown: well short of the last pass the shader allows, as
        // its own cut by pixels is.
        let fine = 100.0 * 30f64.powf(dice.roll()) / edge;
        assert!(2.0 * fine * edge < rule.sc.powi(rule.passes as i32 - 1));
        let (inner, most) = rule.dist(scale(u, edge * (1.0 - 1e-9)), tau, fine, true);
        let (outer, _) = rule.dist(scale(u, edge * (1.0 + 1e-9)), tau, fine, true);
        // The outer shell may answer with more, where there is nothing
        // near: up to what the inner one may answer they must agree.
        assert!(
            (outer.min(most) - inner).abs() < 1e-6 * edge,
            "{tau} of the way through a fall, at {edge} along {u:?}, the shell inside answers \
             {inner} and the one outside {outer}: the fall has a seam"
        );
    }
}

#[test]
fn rock_candy_eye_keeps_clear() {
    let (src, rule) = Rule::read();
    assert!(src.contains("let ro = normalize(CAM + SWAY * vec3f(sin("));
    assert!(src.contains("var t = NEAR;"));
    let (cam, sway, near) = (vector(src, "CAM"), scalar(src, "SWAY"), scalar(src, "NEAR"));
    let mut least = f64::MAX;
    for i in 0..7 * 7 * 7 {
        let lean = [i % 7, i / 7 % 7, i / 49].map(|n| n as f64 / 3.0 - 1.0);
        let eye = add(cam, scale(lean, sway));
        let eye = scale(eye, 1.0 / length(eye));
        for step in 0..96 {
            least = least.min(rule.dist(eye, step as f64 / 96.0, f64::INFINITY, true).0);
        }
    }
    // The eye is 1 from the far end of the fall, and a ray starts NEAR out
    // from the eye.
    assert!(
        least > near + 0.05,
        "the eye passes within {least:.3} of a crystal: move CAM, or make SWAY or NEAR smaller"
    );
}
