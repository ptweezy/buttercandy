//! A fighter's body, for the Duel: a stick figure of fourteen joints, posed
//! by the angles of its bones.
//!
//! A pose is eighteen numbers: where the hips are, how the spine leans and
//! curls and the head nods, the angles of the shoulders, elbows, hips, knees
//! and ankles, and three for the body as a whole: how far it has turned head
//! over heels (`spin`), how far it has turned round to face the other way
//! (`yaw`, which a flat picture shows by narrowing the figure) and where its
//! weapon points (`prop`). Angles blend well: half way between two poses is
//! a pose, and a limb swings from one to the other on an arc, as limbs do.
//!
//! Angles alone do not put a fist on a chin, or keep a foot where it was set
//! down. So the ends of the limbs can be placed (`place_arm`, `place_leg`),
//! and the elbow or knee is then found from the two bones' lengths.
//!
//! Everything is in the room's units: the cube the fight is in is 2 across,
//! and a fighter stands about 0.62 tall in it. A pose is written as for a
//! fighter facing right; `joints` turns it round for one facing left.

use std::f32::consts::PI;

pub type V2 = [f32; 2];

pub fn add(a: V2, b: V2) -> V2 {
    [a[0] + b[0], a[1] + b[1]]
}
pub fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}
pub fn mul(a: V2, k: f32) -> V2 {
    [a[0] * k, a[1] * k]
}
#[cfg_attr(not(test), allow(dead_code))] // only the tests
pub fn dot(a: V2, b: V2) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
pub fn cross(a: V2, b: V2) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}
pub fn length(a: V2) -> f32 {
    a[0].hypot(a[1])
}
pub fn dist(a: V2, b: V2) -> f32 {
    length(sub(a, b))
}
pub fn lerp(a: V2, b: V2, t: f32) -> V2 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// `a` as a direction of length 1 (or `or`, if it has no length).
pub fn unit(a: V2, or: V2) -> V2 {
    let l = length(a);
    if l > 1e-6 { mul(a, 1.0 / l) } else { or }
}
/// `a` turned counterclockwise by `angle`.
pub fn turn(a: V2, angle: f32) -> V2 {
    let (s, c) = angle.sin_cos();
    [a[0] * c - a[1] * s, a[0] * s + a[1] * c]
}
pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ---- The bones --------------------------------------------------------------

// A fighter is drawn long in the limb and short in the body, as stick
// figures are: its legs are more than half its height and its arms reach
// farther than its spine is long, so a lunge or a kick is a wide, plain
// shape, and the two of them can strike each other from where neither
// stands in the other.
pub const HEAD_R: f32 = 0.052;
/// From the shoulders to the foot of the head.
pub const NECK: f32 = 0.03;
/// The spine, in two bones: hips to chest, chest to shoulders.
pub const SPINE: [f32; 2] = [0.085, 0.085];
/// Upper arm and forearm (to the middle of the fist).
pub const ARM: [f32; 2] = [0.12, 0.12];
/// Thigh and shin.
pub const LEG: [f32; 2] = [0.17, 0.17];
pub const FOOT: f32 = 0.055;
/// How high the hips are above the floor when a fighter stands at ease, its
/// knees a little bent.
pub const STAND: f32 = 0.32;

/// The joints, as they are numbered in `Joints` (and in the shader).
pub const HIP: usize = 0;
pub const CHEST: usize = 1;
pub const NECK_AT: usize = 2;
pub const HEAD: usize = 3;
/// Of the two arms and the two legs, the first is the one on the side of the
/// body toward the viewer.
pub const ELBOW: [usize; 2] = [4, 6];
pub const HAND: [usize; 2] = [5, 7];
pub const KNEE: [usize; 2] = [8, 11];
pub const ANKLE: [usize; 2] = [9, 12];
pub const TOE: [usize; 2] = [10, 13];
pub const JOINTS: usize = 14;

pub type Joints = [V2; JOINTS];

// ---- Poses ------------------------------------------------------------------

/// How many numbers a pose is.
pub const N: usize = 18;
pub const HIP_X: usize = 0;
pub const HIP_Y: usize = 1;
pub const LEAN: usize = 2;
pub const CURL: usize = 3;
pub const NOD: usize = 4;
pub const ARMS: usize = 5;
pub const LEGS: usize = 9;
pub const FEET: usize = 13;
pub const SPIN: usize = 15;
pub const YAW: usize = 16;
pub const PROP: usize = 17;

const DEG: f32 = PI / 180.0;

/// A pose: the offset of the hips from where the fighter stands, then angles
/// in radians. The builders below take degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose(pub [f32; N]);

impl Pose {
    /// Standing straight, arms at the sides.
    pub const ZERO: Pose = Pose([0.0; N]);

    /// The hips, from where the fighter stands: forward and up, as shares
    /// of how high they are when it stands at ease (so -0.5 for `y` is a
    /// crouch half way to the floor).
    pub const fn hips(mut self, x: f32, y: f32) -> Self {
        self.0[HIP_X] = x * STAND;
        self.0[HIP_Y] = y * STAND;
        self
    }

    /// The spine: how far the lower back leans forward of upright, how far
    /// the upper back curls forward of that, and the head of that again.
    pub const fn spine(mut self, lean: f32, curl: f32, nod: f32) -> Self {
        self.0[LEAN] = lean * DEG;
        self.0[CURL] = curl * DEG;
        self.0[NOD] = nod * DEG;
        self
    }

    /// The near arm: the upper arm's angle forward of hanging down along the
    /// body, and how far the elbow is bent (which brings the forearm forward
    /// and up).
    pub const fn near(mut self, shoulder: f32, elbow: f32) -> Self {
        self.0[ARMS] = shoulder * DEG;
        self.0[ARMS + 1] = elbow * DEG;
        self
    }

    /// The far arm, likewise.
    pub const fn far(mut self, shoulder: f32, elbow: f32) -> Self {
        self.0[ARMS + 2] = shoulder * DEG;
        self.0[ARMS + 3] = elbow * DEG;
        self
    }

    /// The near leg, when it is not standing on the ground: the thigh's angle
    /// forward of straight down, and how far the knee is bent (which takes
    /// the shin back).
    pub const fn near_leg(mut self, hip: f32, knee: f32) -> Self {
        self.0[LEGS] = hip * DEG;
        self.0[LEGS + 1] = knee * DEG;
        self
    }

    /// The far leg, likewise.
    pub const fn far_leg(mut self, hip: f32, knee: f32) -> Self {
        self.0[LEGS + 2] = hip * DEG;
        self.0[LEGS + 3] = knee * DEG;
        self
    }

    /// The feet: how far each toe is raised from square to its shin.
    pub const fn feet(mut self, near: f32, far: f32) -> Self {
        self.0[FEET] = near * DEG;
        self.0[FEET + 1] = far * DEG;
        self
    }

    /// The whole body turned head over heels, forward, about its hips.
    pub const fn spin(mut self, degrees: f32) -> Self {
        self.0[SPIN] = degrees * DEG;
        self
    }

    /// The whole body turned round, toward facing the other way (180 is).
    pub const fn yaw(mut self, degrees: f32) -> Self {
        self.0[YAW] = degrees * DEG;
        self
    }

    /// The weapon: its angle forward of pointing straight up.
    pub const fn prop(mut self, degrees: f32) -> Self {
        self.0[PROP] = degrees * DEG;
        self
    }

    /// Part of the way from this pose to `to`.
    pub fn toward(&self, to: &Pose, t: f32) -> Pose {
        Pose(std::array::from_fn(|i| mix(self.0[i], to.0[i], t)))
    }

    /// This pose with `k` of `more` added to it.
    pub fn plus(&self, more: &[f32; N], k: f32) -> Pose {
        Pose(std::array::from_fn(|i| self.0[i] + more[i] * k))
    }

    /// The joints of a fighter in this pose who stands at `root` (where its
    /// hips are when it stands at ease) facing `facing` (1 right, -1 left).
    /// The legs are as their angles put them; a foot on the ground is put
    /// there afterward with `place_leg`.
    pub fn joints(&self, root: V2, facing: f32) -> Joints {
        let p = &self.0;
        // Up, leaning forward by `a`; and down, swung forward by `a`.
        let up = |a: f32| [a.sin(), a.cos()];
        let down = |a: f32| [a.sin(), -a.cos()];
        let mut j = [[0.0; 2]; JOINTS];
        let (low, high) = (p[LEAN], p[LEAN] + p[CURL]);
        j[CHEST] = mul(up(low), SPINE[0]);
        j[NECK_AT] = add(j[CHEST], mul(up(high), SPINE[1]));
        j[HEAD] = add(j[NECK_AT], mul(up(high + p[NOD]), NECK + HEAD_R));
        for i in 0..2 {
            // An arm hangs along the upper back.
            let a = p[ARMS + 2 * i] - high;
            j[ELBOW[i]] = add(j[NECK_AT], mul(down(a), ARM[0]));
            j[HAND[i]] = add(j[ELBOW[i]], mul(down(a + p[ARMS + 2 * i + 1]), ARM[1]));
            let b = p[LEGS + 2 * i];
            let shin = b - p[LEGS + 2 * i + 1];
            j[KNEE[i]] = mul(down(b), LEG[0]);
            j[ANKLE[i]] = add(j[KNEE[i]], mul(down(shin), LEG[1]));
            j[TOE[i]] = add(j[ANKLE[i]], mul(down(shin + PI / 2.0 + p[FEET + i]), FOOT));
        }
        // Head over heels about the hips, forward; then turned round, which
        // the picture shows as narrower; then to where it stands.
        let narrow = facing * p[YAW].cos();
        for q in &mut j {
            let s = turn(*q, -p[SPIN]);
            *q = [root[0] + (p[HIP_X] + s[0]) * narrow, root[1] + p[HIP_Y] + s[1]];
        }
        j
    }

    /// The direction the weapon points, for a fighter facing `facing`.
    pub fn prop_way(&self, facing: f32) -> V2 {
        let a = self.0[PROP] + self.0[SPIN];
        [a.sin() * facing * self.0[YAW].cos(), a.cos()]
    }
}

/// A limb of two bones (`l1` then `l2` long) from `from`, its end put at
/// `to` or as near as it reaches: where its middle joint is, and its end.
/// `side` says which way the middle bends: 1 to the left of the way from
/// `from` to `to`, -1 to the right.
pub fn reach(from: V2, to: V2, l1: f32, l2: f32, side: f32) -> (V2, V2) {
    let d = dist(from, to).clamp((l1 - l2).abs() + 1e-4, l1 + l2 - 1e-4);
    let way = unit(sub(to, from), [0.0, -1.0]);
    let cos = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let mid = add(from, mul(turn(way, side.signum() * cos.acos()), l1));
    (mid, add(from, mul(way, d)))
}

/// Put the hand of arm `i` at `to` (or as near as it reaches). The elbow
/// stays on the side it was on, or drops below the arm if it was straight.
pub fn place_arm(j: &mut Joints, i: usize, to: V2, facing: f32) {
    let shoulder = j[NECK_AT];
    let was = cross(sub(j[HAND[i]], shoulder), sub(j[ELBOW[i]], shoulder));
    let side = if was.abs() > 2e-4 { was } else { -facing };
    let (elbow, hand) = reach(shoulder, to, ARM[0], ARM[1], side);
    j[ELBOW[i]] = elbow;
    j[HAND[i]] = hand;
}

/// Put the ankle of leg `i` at `to` (or as near as it reaches), the knee
/// bent forward, and the foot along `sole` from it (a direction).
pub fn place_leg(j: &mut Joints, i: usize, to: V2, facing: f32, sole: V2) {
    let (knee, ankle) = reach(j[HIP], to, LEG[0], LEG[1], facing);
    j[KNEE[i]] = knee;
    j[ANKLE[i]] = ankle;
    j[TOE[i]] = add(ankle, mul(sole, FOOT));
}

/// How far out a limb of two bones reaches when it is straight.
#[cfg_attr(not(test), allow(dead_code))] // only the tests
pub const ARM_REACH: f32 = ARM[0] + ARM[1];
pub const LEG_REACH: f32 = LEG[0] + LEG[1];

// ---- Motion carried over ------------------------------------------------------

/// What is left of the motion a fighter was making when it was given a new
/// one: the new motion starts from the pose the old one had reached, and
/// this adds the old one's speed, dying away, so that a limb cut off in mid
/// swing eases into the new one instead of stopping dead. (The idea is that
/// of inertialized blending: see THIRD-PARTY.md.)
#[derive(Clone, Copy)]
pub struct Carry {
    x: [f32; N],
    v: [f32; N],
}

/// How fast what is carried over dies away, per second.
const CARRY: f32 = 26.0;

impl Default for Carry {
    fn default() -> Self {
        Self {
            x: [0.0; N],
            v: [0.0; N],
        }
    }
}

impl Carry {
    /// Begin again from rest with speed `v` (radians, or units, a second).
    pub fn set(&mut self, v: [f32; N]) {
        self.x = [0.0; N];
        // A fast limb would otherwise swing far past where it was cut off.
        self.v = v.map(|v| v.clamp(-12.0, 12.0));
    }

    /// Advance by `dt` seconds, and say what there is to add to the pose.
    /// (A critically damped spring let go from x with speed v, exactly.)
    pub fn step(&mut self, dt: f32) -> &[f32; N] {
        let e = (-CARRY * dt).exp();
        for i in 0..N {
            let (x, v) = (self.x[i], self.v[i]);
            let k = v + CARRY * x;
            self.x[i] = (x + k * dt) * e;
            self.v[i] = (v - k * CARRY * dt) * e;
        }
        &self.x
    }
}

/// A weight on a spring, for what a blow sets swinging: a head snapped back,
/// a body rocked on its feet. It rests at 0.
#[derive(Clone, Copy, Default)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
}

impl Spring {
    /// Advance by `dt` seconds: `rate` is how fast it swings (radians a
    /// second), `damp` how soon it settles (1 just without swinging past).
    pub fn step(&mut self, dt: f32, rate: f32, damp: f32) {
        let steps = (dt * 240.0).ceil().max(1.0);
        let h = dt / steps;
        for _ in 0..steps as usize {
            self.v += (-rate * rate * self.x - 2.0 * damp * rate * self.v) * h;
            self.x += self.v * h;
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn a_standing_figure_is_as_tall_as_its_bones() {
        let j = Pose::ZERO.joints([0.0, LEG_REACH], 1.0);
        assert!((j[HIP][1] - LEG_REACH).abs() < 1e-6);
        assert!(j[ANKLE[0]][1].abs() < 1e-6 && j[ANKLE[1]][1].abs() < 1e-6);
        let top = j[HEAD][1] + HEAD_R;
        let tall = LEG_REACH + SPINE[0] + SPINE[1] + NECK + 2.0 * HEAD_R;
        assert!((top - tall).abs() < 1e-5, "{top} against {tall}");
        // Arms hang down, feet point forward.
        assert!((j[HAND[0]][1] - (j[NECK_AT][1] - ARM_REACH)).abs() < 1e-6);
        assert!((j[TOE[0]][0] - FOOT).abs() < 1e-6 && (j[TOE[0]][1]).abs() < 1e-6);
    }

    #[test]
    fn a_figure_facing_left_is_the_mirror_of_one_facing_right() {
        let p = Pose::ZERO
            .hips(0.03, -0.02)
            .spine(12.0, 8.0, -5.0)
            .near(80.0, 30.0)
            .far(20.0, 110.0)
            .near_leg(40.0, 70.0)
            .far_leg(-20.0, 10.0);
        let (r, l) = (p.joints([0.2, 0.3], 1.0), p.joints([0.2, 0.3], -1.0));
        for i in 0..JOINTS {
            assert!((r[i][0] - 0.2 + l[i][0] - 0.2).abs() < 1e-6, "joint {i}");
            assert!((r[i][1] - l[i][1]).abs() < 1e-6, "joint {i}");
        }
        // A raised arm points the way the fighter faces, and a bent elbow
        // brings the fist up.
        assert!(r[HAND[0]][0] > r[NECK_AT][0] && l[HAND[0]][0] < l[NECK_AT][0]);
        assert!(r[HAND[1]][1] > r[ELBOW[1]][1]);
        // A bent knee takes the foot back.
        assert!(r[ANKLE[0]][0] < r[KNEE[0]][0]);
    }

    #[test]
    fn a_placed_limb_keeps_its_bones_lengths() {
        let mut j = Pose::ZERO.near(60.0, 40.0).joints([0.0, STAND], 1.0);
        for to in [[0.15, 0.4], [0.05, 0.3], [0.5, 0.5], [-0.1, 0.45]] {
            place_arm(&mut j, 0, to, 1.0);
            assert!((dist(j[NECK_AT], j[ELBOW[0]]) - ARM[0]).abs() < 1e-5);
            assert!((dist(j[ELBOW[0]], j[HAND[0]]) - ARM[1]).abs() < 1e-5);
            if dist(j[NECK_AT], to) < ARM_REACH {
                assert!(dist(j[HAND[0]], to) < 1e-4, "the hand at {:?} for {to:?}", j[HAND[0]]);
            }
        }
        for to in [[0.08, 0.0], [-0.09, 0.0], [0.0, 0.1], [0.3, 0.0]] {
            place_leg(&mut j, 1, to, 1.0, [1.0, 0.0]);
            assert!((dist(j[HIP], j[KNEE[1]]) - LEG[0]).abs() < 1e-5);
            assert!((dist(j[KNEE[1]], j[ANKLE[1]]) - LEG[1]).abs() < 1e-5);
            if dist(j[HIP], to) < LEG_REACH {
                assert!(
                    dist(j[ANKLE[1]], to) < 1e-4,
                    "the ankle at {:?} for {to:?}",
                    j[ANKLE[1]]
                );
            }
            // The knee bends forward.
            let mid = lerp(j[HIP], j[ANKLE[1]], 0.5);
            assert!(j[KNEE[1]][0] > mid[0] - 1e-4, "knee at {:?}", j[KNEE[1]]);
        }
    }

    #[test]
    fn what_is_carried_over_dies_away() {
        let mut c = Carry::default();
        let mut v = [0.0; N];
        v[LEAN] = 4.0;
        c.set(v);
        let first = c.step(1.0 / 60.0)[LEAN];
        assert!(first > 0.03 && first < 0.07, "{first}");
        let mut most = 0.0f32;
        for _ in 0..120 {
            most = most.max(c.step(1.0 / 60.0)[LEAN]);
        }
        assert!(most < 0.08, "it swung on by {most}");
        assert!(c.step(1.0 / 60.0)[LEAN].abs() < 1e-4);
        // The same at another frame rate.
        let (mut a, mut b) = (Carry::default(), Carry::default());
        a.set(v);
        b.set(v);
        let mut xa = 0.0;
        for _ in 0..6 {
            xa = a.step(1.0 / 60.0)[LEAN];
        }
        let mut xb = 0.0;
        for _ in 0..24 {
            xb = b.step(1.0 / 240.0)[LEAN];
        }
        assert!((xa - xb).abs() < 1e-4);
    }

    // ---- Drawing, for looking at poses ---------------------------------------

    /// A picture to draw figures on, for the sheets the tests can save: white
    /// lines on black, the room's units scaled to pixels.
    pub struct Sheet {
        pub w: usize,
        pub h: usize,
        px: Vec<u8>,
    }

    impl Sheet {
        pub fn new(w: usize, h: usize) -> Self {
            Self {
                w,
                h,
                px: vec![0; w * h * 3],
            }
        }

        /// A line from `a` to `b` in pixels (y down), `r` pixels thick each
        /// side, in `color`.
        pub fn line(&mut self, a: V2, b: V2, r: f32, color: [u8; 3]) {
            let (x0, x1) = (a[0].min(b[0]) - r - 1.0, a[0].max(b[0]) + r + 1.0);
            let (y0, y1) = (a[1].min(b[1]) - r - 1.0, a[1].max(b[1]) + r + 1.0);
            let ab = sub(b, a);
            let ll = dot(ab, ab).max(1e-9);
            for y in y0.max(0.0) as usize..(y1.max(0.0) as usize + 1).min(self.h) {
                for x in x0.max(0.0) as usize..(x1.max(0.0) as usize + 1).min(self.w) {
                    let p = [x as f32 + 0.5, y as f32 + 0.5];
                    let t = (dot(sub(p, a), ab) / ll).clamp(0.0, 1.0);
                    let d = dist(p, add(a, mul(ab, t)));
                    let cover = (r + 0.5 - d).clamp(0.0, 1.0);
                    if cover > 0.0 {
                        let at = (y * self.w + x) * 3;
                        for c in 0..3 {
                            let old = self.px[at + c] as f32;
                            self.px[at + c] = (old + (color[c] as f32 - old) * cover) as u8;
                        }
                    }
                }
            }
        }

        /// A circle's outline.
        pub fn ring(&mut self, c: V2, radius: f32, r: f32, color: [u8; 3]) {
            let n = 24;
            for k in 0..n {
                let (a, b) = (
                    k as f32 / n as f32 * std::f32::consts::TAU,
                    (k + 1) as f32 / n as f32 * std::f32::consts::TAU,
                );
                self.line(
                    [c[0] + radius * a.cos(), c[1] + radius * a.sin()],
                    [c[0] + radius * b.cos(), c[1] + radius * b.sin()],
                    r,
                    color,
                );
            }
        }

        /// A figure: `origin` is where the room's (0, 0) is in the picture,
        /// `scale` pixels to a unit. The far arm and leg are drawn darker.
        pub fn figure(&mut self, j: &Joints, origin: V2, scale: f32, color: [u8; 3]) {
            let at = |p: V2| [origin[0] + p[0] * scale, origin[1] - p[1] * scale];
            let dim = color.map(|c| (c as f32 * 0.55) as u8);
            let r = 0.011 * scale;
            for (i, shade) in [(1, dim), (0, color)] {
                self.line(at(j[NECK_AT]), at(j[ELBOW[i]]), r, shade);
                self.line(at(j[ELBOW[i]]), at(j[HAND[i]]), r, shade);
                self.line(at(j[HIP]), at(j[KNEE[i]]), r, shade);
                self.line(at(j[KNEE[i]]), at(j[ANKLE[i]]), r, shade);
                self.line(at(j[ANKLE[i]]), at(j[TOE[i]]), r, shade);
            }
            self.line(at(j[HIP]), at(j[CHEST]), r, color);
            self.line(at(j[CHEST]), at(j[NECK_AT]), r, color);
            let foot = add(j[NECK_AT], mul(unit(sub(j[HEAD], j[NECK_AT]), [0.0, 1.0]), NECK));
            self.line(at(j[NECK_AT]), at(foot), r, color);
            self.ring(at(j[HEAD]), HEAD_R * scale, r * 0.8, color);
        }

        pub fn save(&self, path: &std::path::Path) {
            image::save_buffer(
                path,
                &self.px,
                self.w as u32,
                self.h as u32,
                image::ExtendedColorType::Rgb8,
            )
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        }
    }

    /// Where the tests that draw save their sheets: the folder named by
    /// BUTTERCANDY_SHEETS, if it is set.
    pub fn sheets() -> Option<std::path::PathBuf> {
        std::env::var_os("BUTTERCANDY_SHEETS").map(std::path::PathBuf::from)
    }
}
