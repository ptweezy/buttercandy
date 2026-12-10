//! The Orchestrion's camera: one view of the whole machine, from just to
//! the right of its front and a little above it, looking down onto the
//! heads of both drums and into the funnel, with the bass along the front
//! and the organ behind. It does not move of itself.
//!
//! The listener may take it: a drag turns it round what it looks at, and
//! the wheel takes it nearer (toward the pointer) or further off. Left
//! alone for a while, it turns back round to its view.

use std::f32::consts::{PI, TAU};

use super::orchestrion::{V3, add, clearance, cross, length, mix, mul, normalize, sub};

/// The camera: where it stands, what it looks at, the tangent of half its
/// field of view (top to bottom), how far it is turned about the way it
/// looks (radians; the picture turns the other way), and its lens: how far
/// away it is focused, and the radius of its aperture, in meters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub eye: V3,
    pub look: V3,
    pub tan: f32,
    pub roll: f32,
    pub focus: f32,
    pub aperture: f32,
}

/// The view: the camera stands `TURN` degrees round the tower from the
/// front (toward the right), `OUT` from its axis and `UP` high, and looks
/// at `LOOK` (and is focused there), its field of view `FOV` degrees from
/// top to bottom and the radius of its aperture `APERTURE` meters.
const TURN: f32 = 4.0;
const OUT: f32 = 10.5;
const UP: f32 = 5.3;
const LOOK: V3 = [0.0, 2.55, 0.0];
const FOV: f32 = 42.5;
const APERTURE: f32 = 0.008;
/// Seconds the listener's camera is kept after it was last moved, and
/// seconds it takes to turn back round to the view.
const KEEP: f32 = 15.0;
const RETURN: f32 = 3.0;
/// The nearest the listener may take the camera to the machine.
const NEAR: f32 = 0.35;

/// The camera as it stands when the listener has not taken it.
fn view() -> Pose {
    let a = TURN.to_radians();
    let eye = [OUT * a.sin(), UP, OUT * a.cos()];
    Pose {
        eye,
        look: LOOK,
        tan: (FOV.to_radians() * 0.5).tan(),
        roll: 0.0,
        focus: length(sub(LOOK, eye)),
        aperture: APERTURE,
    }
}

/// An angle brought within half a turn of 0.
fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix3(a: V3, b: V3, t: f32) -> V3 {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}

/// The camera at `eye`, moved out of the machine to at least `margin` from
/// it if it is nearer: away from what it is nearest, and up off the stage.
fn clear_of_machine(mut eye: V3, margin: f32) -> V3 {
    for _ in 0..12 {
        let d = clearance(eye);
        if d >= margin {
            break;
        }
        let h = 0.02;
        let g = [
            clearance(add(eye, [h, 0.0, 0.0])) - clearance(sub(eye, [h, 0.0, 0.0])),
            clearance(add(eye, [0.0, h, 0.0])) - clearance(sub(eye, [0.0, h, 0.0])),
            clearance(add(eye, [0.0, 0.0, h])) - clearance(sub(eye, [0.0, 0.0, h])),
        ];
        // Deep inside, where nothing is nearer one way than another: out
        // from the tower, and a little up.
        let way = if length(g) > 1e-6 {
            normalize(g)
        } else {
            normalize([eye[0], 0.3 * length([eye[0], 0.0, eye[2]]).max(0.1), eye[2]])
        };
        eye = add(eye, mul(way, (margin - d).max(0.1)));
    }
    eye[1] = eye[1].max(0.45);
    eye
}

/// The ray through `at` (across the window from its middle, in half its
/// height, up positive) of a camera posed `p`, as the shader casts it.
fn ray_through(p: &Pose, at: [f32; 2]) -> V3 {
    let f = normalize(sub(p.look, p.eye));
    let r0 = normalize(cross(f, [0.0, 1.0, 0.0]));
    let u0 = cross(r0, f);
    let (c, s) = (p.roll.cos(), p.roll.sin());
    let r = add(mul(r0, c), mul(u0, s));
    let u = sub(mul(u0, c), mul(r0, s));
    normalize(add(f, mul(add(mul(r, at[0]), mul(u, at[1])), p.tan)))
}

/// The camera as the listener has turned it: round `pivot`, `dist` away,
/// `yaw` round the vertical (0 from the front) and `pitch` above level, each
/// easing to where it was last sent; the view's roll and aperture easing
/// away; and seconds since it was last moved.
#[derive(Clone, Copy, Debug)]
struct Explore {
    pivot: V3,
    pivot_to: V3,
    yaw: f32,
    yaw_to: f32,
    pitch: f32,
    pitch_to: f32,
    dist: f32,
    dist_to: f32,
    tan: f32,
    roll: f32,
    aperture: f32,
    idle: f32,
}

impl Explore {
    /// Taking over a camera posed `p`: turning it round what it is focused
    /// on.
    fn from_pose(p: &Pose) -> Self {
        let f = normalize(sub(p.look, p.eye));
        let dist = p.focus.clamp(1.0, 14.0);
        let pitch = (-f[1]).clamp(-1.0, 1.0).asin();
        let yaw = (-f[0]).atan2(-f[2]);
        let pivot = add(p.eye, mul(f, dist));
        Self {
            pivot,
            pivot_to: pivot,
            yaw,
            yaw_to: yaw,
            pitch,
            pitch_to: pitch.clamp(-0.3, 1.45),
            dist,
            dist_to: dist,
            tan: p.tan,
            roll: p.roll,
            aperture: p.aperture,
            idle: 0.0,
        }
    }

    fn update(&mut self, dt: f32) {
        self.idle += dt;
        let k = |tau: f32| 1.0 - (-dt / tau).exp();
        self.yaw = mix(self.yaw, self.yaw_to, k(0.07));
        self.pitch = mix(self.pitch, self.pitch_to, k(0.07));
        self.dist = mix(self.dist, self.dist_to, k(0.12));
        self.pivot = mix3(self.pivot, self.pivot_to, k(0.12));
        self.roll = mix(self.roll, 0.0, k(0.4));
        self.aperture = mix(self.aperture, 0.012, k(0.4));
    }

    fn eye(&self) -> V3 {
        let c = self.pitch.cos();
        add(
            self.pivot,
            mul([c * self.yaw.sin(), self.pitch.sin(), c * self.yaw.cos()], self.dist),
        )
    }

    fn pose(&self) -> Pose {
        let eye = clear_of_machine(self.eye(), NEAR);
        Pose {
            eye,
            look: self.pivot,
            tan: self.tan,
            roll: self.roll,
            focus: length(sub(self.pivot, eye)),
            aperture: self.aperture,
        }
    }

    /// Part way (`w`, 0..1) from this camera to `to`: round the machine the
    /// shorter way, not through it.
    fn toward(&self, to: &Explore, w: f32) -> Explore {
        Explore {
            pivot: mix3(self.pivot, to.pivot, w),
            yaw: self.yaw + wrap(to.yaw - self.yaw) * w,
            pitch: mix(self.pitch, to.pitch, w),
            dist: mix(self.dist, to.dist, w),
            tan: mix(self.tan, to.tan, w),
            roll: mix(self.roll, to.roll, w),
            aperture: mix(self.aperture, to.aperture, w),
            ..*self
        }
    }
}

/// The camera: its view, or the listener's.
pub struct Camera {
    /// The listener's camera, if they have taken it, and how far it has
    /// turned back round to the view (0..1).
    explore: Option<Explore>,
    back: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self::new()
    }
}

impl Camera {
    pub fn new() -> Self {
        Self {
            explore: None,
            back: 0.0,
        }
    }

    pub fn update(&mut self, dt: f32) {
        // The listener's camera, left alone a while, turns back round to
        // the view.
        let Some(x) = &mut self.explore else { return };
        x.update(dt);
        if x.idle > KEEP {
            self.back += dt / RETURN;
            if self.back >= 1.0 {
                self.explore = None;
                self.back = 0.0;
            }
        }
    }

    pub fn pose(&self) -> Pose {
        let Some(x) = &self.explore else {
            return view();
        };
        if self.back <= 0.0 {
            return x.pose();
        }
        x.toward(&Explore::from_pose(&view()), smoothstep(0.0, 1.0, self.back))
            .pose()
    }

    /// Shown again after a while away: the camera is back at its view.
    pub fn reset(&mut self) {
        self.explore = None;
        self.back = 0.0;
    }

    /// The listener moves the camera: `drag` is how far the pointer moved
    /// while held over the picture (in window heights, right and down),
    /// `zoom` how far the wheel turned (lines, away from the listener
    /// positive), and `at` where the pointer is (from the middle of the
    /// window, in half its height, up positive).
    pub fn explore(&mut self, drag: [f32; 2], zoom: f32, at: [f32; 2]) {
        if self.explore.is_none() || self.back > 0.0 {
            // From wherever the camera is now, turned back part way or not.
            let p = self.pose();
            self.explore = Some(Explore::from_pose(&p));
            self.back = 0.0;
        }
        let Some(x) = &mut self.explore else { return };
        // The picture turns the way it is dragged.
        x.yaw_to -= 3.0 * drag[0];
        x.pitch_to = (x.pitch_to + 3.0 * drag[1]).clamp(-0.3, 1.45);
        if zoom != 0.0 {
            let k = (-0.12 * zoom).exp();
            if k < 1.0 {
                // In toward what the pointer is over, as far off as what the
                // camera turns round.
                let ray = ray_through(&x.pose(), at);
                let toward = add(x.eye(), mul(ray, x.dist_to));
                x.pivot_to = mix3(x.pivot_to, toward, 1.0 - k);
                let out = length([x.pivot_to[0], 0.0, x.pivot_to[2]]);
                let keep = 6.0 / out.max(6.0);
                x.pivot_to = [
                    x.pivot_to[0] * keep,
                    x.pivot_to[1].clamp(0.2, 6.6),
                    x.pivot_to[2] * keep,
                ];
            }
            x.dist_to = (x.dist_to * k).clamp(0.8, 16.0);
        }
        x.idle = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::orchestrion::{
        BAR_INNER, BARS, CYMBALS, KICK_HEAD, KICK_R, ORGAN_FIRST, ORGAN_R, ORGAN_STEP, PIPES, SNARE_HEAD, bar_angle,
        bar_length, bar_top, cymbal, dot,
    };

    /// Where `q` falls in the picture of a camera posed `p`: across from its
    /// middle and up, in half the picture's height; and how far in front of
    /// the camera it is.
    fn on_screen(p: &Pose, q: V3) -> ([f32; 2], f32) {
        let f = normalize(sub(p.look, p.eye));
        let r = normalize(cross(f, [0.0, 1.0, 0.0]));
        let u = cross(r, f);
        let d = sub(q, p.eye);
        let z = dot(d, f);
        ([dot(d, r) / (z * p.tan), dot(d, u) / (z * p.tan)], z)
    }

    /// The view takes in the whole machine, in a picture 16:9 or a little
    /// narrower (as a window under a title bar is): both drums, the
    /// cymbals round the crown, the governor on top, both ends of the
    /// marimba and of the organ. And nothing of the machine stands between
    /// it and either drum.
    #[test]
    fn the_view_takes_in_the_whole_machine() {
        let v = view();
        assert!(clearance(v.eye) > 2.0, "the view is in the machine");
        let at = |turn: f32, out: f32, up: f32| {
            let a = turn.to_radians();
            [out * a.sin(), up, out * a.cos()]
        };
        let last_pipe = ORGAN_FIRST + ORGAN_STEP * (PIPES - 1) as f32;
        let last_bar = (BARS - 1) as f32;
        let mut parts = vec![
            ("the kettledrum", KICK_HEAD),
            ("the kettledrum's far edge", add(KICK_HEAD, [-KICK_R, 0.0, 0.0])),
            ("the snare", SNARE_HEAD),
            ("the governor", [0.0, 6.3, 0.0]),
            ("the organ's first pipe", at(ORGAN_FIRST, ORGAN_R, 3.6)),
            ("the organ's last pipe", at(last_pipe, ORGAN_R, 3.6)),
            (
                "the marimba's low end",
                at(bar_angle(0.0).to_degrees(), BAR_INNER + bar_length(0.0), bar_top(0.0)),
            ),
            (
                "the marimba's high end",
                at(
                    bar_angle(last_bar).to_degrees(),
                    BAR_INNER + bar_length(last_bar),
                    bar_top(last_bar),
                ),
            ),
        ];
        parts.extend((0..CYMBALS).map(|i| ("a cymbal", cymbal(i))));
        for aspect in [16.0 / 9.0, 1920.0 / 1140.0] {
            for (name, q) in &parts {
                let ([x, y], z) = on_screen(&v, *q);
                assert!(
                    z > 0.0 && x.abs() < aspect - 0.05 && y.abs() < 0.97,
                    "{name} is out of the picture at {aspect}: {x}, {y}"
                );
            }
        }
        for (name, head) in [("kettledrum", KICK_HEAD), ("snare", SNARE_HEAD)] {
            let way = sub(head, v.eye);
            let far = length(way);
            for k in 0..200 {
                let p = add(v.eye, mul(way, k as f32 / 200.0));
                if far * (1.0 - k as f32 / 200.0) < 1.6 {
                    break;
                }
                assert!(clearance(p) > 0.0, "the machine hides the {name} at {p:?}");
            }
        }
    }

    /// Left to itself, the camera holds its view.
    #[test]
    fn the_camera_holds_still() {
        let mut c = Camera::new();
        for _ in 0..60 * 120 {
            c.update(1.0 / 60.0);
            assert_eq!(c.pose(), view());
        }
    }

    /// The listener drags and wheels the camera round: it stays out of the
    /// machine and above the stage. Left alone, it turns back round to its
    /// view without a jump, and then holds it.
    #[test]
    fn the_listener_can_take_the_camera() {
        let mut c = Camera::new();
        let dt = 1.0 / 60.0;
        for i in 0..3600 {
            let f = i as f32;
            let drag = [0.02 * (f * 0.013).sin(), 0.015 * (f * 0.007).cos()];
            let zoom = if i % 40 == 0 { 3.0 * (f * 0.002).sin() } else { 0.0 };
            c.explore(drag, zoom, [0.8 * (f * 0.01).sin(), 0.5 * (f * 0.017).cos()]);
            c.update(dt);
            let p = c.pose();
            assert!(clearance(p.eye) >= NEAR - 0.01, "the camera went to {:?}", p.eye);
            assert!(p.eye[1] >= 0.45);
            assert!(p.eye.iter().chain(p.look.iter()).all(|x| x.is_finite()));
        }
        assert_ne!(c.pose(), view());
        let mut was = c.pose();
        for _ in 0..((KEEP + RETURN + 1.0) / dt) as i32 {
            c.update(dt);
            let p = c.pose();
            assert!(clearance(p.eye) >= NEAR - 0.01, "on the way back, at {:?}", p.eye);
            assert!(
                length(sub(p.eye, was.eye)) < 0.6,
                "a jump from {:?} to {:?}",
                was.eye,
                p.eye
            );
            was = p;
        }
        assert!(c.explore.is_none(), "the camera was not given back");
        assert_eq!(c.pose(), view());
    }
}
