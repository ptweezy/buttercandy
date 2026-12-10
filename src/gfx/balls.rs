//! The Orchestrion's balls, and how they move.
//!
//! Every ball is solid steel. One fired at an instrument flies the arc it
//! was aimed along until it strikes (orchestrion.rs aims it), and bounces
//! off what it struck to the place in the funnel it was aimed at: it was
//! fired spinning just so, and the face it strikes grips it and turns that
//! spin into speed along the face. Every other ball is loose. It falls,
//! bounces and rolls under gravity, knocks into the other balls, and rests
//! on, rolls along or glances off the parts of the machine it meets, each
//! here as the shape it is drawn as.
//!
//! Loose balls roll round the funnel and drop through its throat to the
//! foot of the lift, which carries them up the glass column and the riser
//! into the globe on the crown. The globe lets them out onto the rails down
//! to the mortar and the gun. While the globe is full, the lift turns its
//! balls out of the port in the column instead (one every `RUN_GAP` at
//! most), down the run that winds round the column and out along its
//! chute, off the end of which they drop into the funnel's outer part,
//! rolling round it. On the rails, the run and the lift, a ball keeps to its
//! track.
//!
//! The tune's carriage, on the funnel's rim, feeds itself: its ladle dips
//! into the funnel, takes a ball that rolls up to its cup, swings it up and
//! tips it onto the carriage's tray, down which it rolls to the mortar's
//! breech. A ball in the ladle or on the tray goes where they take it.
//!
//! Loose balls move in steps of `STEP`, whatever the frame rate: each step
//! moves them on, pushes every overlap apart, and then corrects the speeds
//! that leaves for how steel bounces. This is position-based dynamics, as in
//! M. Müller, B. Heidelberger, M. Hennix and J. Ratcliff, "Position based
//! dynamics" (2007), taken in many small steps as in M. Macklin, K. Storey,
//! M. Lu, P. Terdiman, N. Chentanez, S. Jeschke and M. Müller, "Small steps
//! in physics simulation" (2019).

use std::f32::consts::{PI, TAU};

use super::orchestrion::{
    BALL, BAR_FIRST, BAR_INNER, BAR_LONGEST, BAR_LOW, BAR_STEP, BAR_THICK, BAR_WIDTH, BARS, CARRIAGE_OUT, CARRIAGE_UP,
    CHUTE_BENDS, CHUTE_DROP, CHUTE_REACH, COLUMN_R, CROWN_LOW, CYMBAL_R, CYMBALS, DAIS_R, DAIS_Y, FEED_IN, FUNNEL_HOLE,
    FUNNEL_HOLE_Y, FUNNEL_K, FUNNEL_RIM, FUNNEL_RIM_Y, GLOBE, GLOBE_FLOOR, GLOBE_R, GRAVITY, GUN, KICK_HEAD, KICK_R,
    LADLE_ARM, LADLE_AXLE, LADLE_DOWN, LADLE_TURN, LADLE_UP, LIFT_LOW, LIFT_PITCH, LIFT_R, LIFT_SLOTS, RAIL_MAX,
    RIM_OUT, RIM_UP, RISER_R, RISER_TOP, RODS, RUN_END, RUN_LOW, RUN_MAX, RUN_R, RUN_RISE, RUN_TOP, RUN_TURNS,
    SNARE_FACING, SNARE_HEAD, SNARE_R, TRAY_FOOT, TRAY_MOST, TROUGH_SLOPE, TROUGH_Y, V3, add, bar_angle, bar_length,
    bar_top, cross, cymbal, cymbal_up, dot, funnel_y, hash, length, mortar_way, mul, normalize, run_at, sub,
};

/// Loose balls move on in steps this long (seconds).
pub const STEP: f32 = 1.0 / 480.0;
/// Each step pushes the overlaps apart this many times over.
const PASSES: usize = 2;
/// How much of its speed into another ball a ball has back out of it.
const CLACK: f32 = 0.82;
/// Coming in slower than this (meters a second), a ball does not bounce
/// but settles.
const SETTLE: f32 = 2.0 * GRAVITY * STEP;
/// What rolling costs: a slowing in proportion to the ball's weight on what
/// it rolls on, and one in proportion to its speed (a second).
const ROLLING: f32 = 0.001;
const DRAG: f32 = 0.005;
/// The trough is lined with felt, which a ball rolls on less easily.
const FELT: f32 = 0.03;
/// What a knock against the machine takes of a ball's speed along it.
const SCUFF: f32 = 0.05;
/// How much faster than it already was a push out of an overlap may leave
/// a ball moving away from what it overlapped (meters a second).
const SEPARATE: f32 = 0.05;
/// The most loose balls at once: past it, the one nearest the funnel's
/// throat goes down it early.
pub const MAX_LOOSE: usize = 150;
/// The globe holds this many before the lift turns balls onto the run. Past
/// `GLOBE_MOST`, the lift lets the balls it brings to the port back down
/// inside the column, to the store at its foot, rather than take them on up
/// to the globe; and it never brings the globe more than `GLOBE_CAP`.
pub const GLOBE_FULL: usize = 24;
const GLOBE_MOST: usize = 30;
const GLOBE_CAP: usize = 48;
/// The most balls that wait at the lift's foot.
const SUMP_MOST: u32 = 64;
/// What a ball no fired voice has lit belongs to.
pub const PLAIN: usize = 4;
/// How long the carriage's ladle takes to swing up with a ball, and to swing
/// down again for another (seconds); and how near its cup a ball must roll
/// to be drawn into it (meters, middle to middle).
const LADLE_RAISE: f32 = 0.2;
const LADLE_LOWER: f32 = 0.17;
const LADLE_REACH: f32 = 0.15;
/// The port lets a ball onto the run only this long (seconds) after the
/// last, so that they come round the funnel spaced for the ladle to take
/// one after another.
const RUN_GAP: f32 = 0.5;

/// The run: from the lift through the port in the column, then down round
/// it. The port is a short straight run outward at the angle the run's top
/// is at, falling a little.
pub fn port_angle() -> f32 {
    RUN_END.to_radians() + RUN_TURNS * TAU
}
pub const PORT_LEN: f32 = RUN_R - LIFT_R;
pub const PORT_DROP: f32 = 0.03;
/// The height of a ball's middle where the port meets the lift.
pub const PORT_Y: f32 = RUN_TOP + RUN_RISE + PORT_DROP;

/// How long the winding part of the run is, along the balls' way.
pub fn helix_len() -> f32 {
    (RUN_TURNS * TAU * RUN_R).hypot(RUN_TOP - RUN_LOW)
}

/// The chute at the run's foot (see `CHUTE_BENDS`), seen from above: how
/// far past a quarter turn its second bend turns, to end going round the
/// axis; how long its straight part is; and how long it is. Then how long
/// it is along its way, falling.
fn chute_swing() -> f32 {
    let [b0, b1] = CHUTE_BENDS;
    ((b0 + b1) / (CHUTE_REACH - b1)).asin()
}
fn chute_straight() -> f32 {
    let [b0, b1] = CHUTE_BENDS;
    (CHUTE_REACH - b1) * chute_swing().cos() - RUN_R - b0
}
fn chute_plan() -> f32 {
    let [b0, b1] = CHUTE_BENDS;
    b0 * 0.5 * PI + chute_straight() + b1 * (0.5 * PI + chute_swing())
}
pub fn chute_len() -> f32 {
    chute_plan().hypot(CHUTE_DROP)
}

/// Where a ball's middle is `s` meters along the chute, and the way it goes.
fn chute_place(s: f32) -> (V3, V3) {
    let [b0, b1] = CHUTE_BENDS;
    let plan = chute_plan();
    let q = s.clamp(0.0, chute_len()) * plan / chute_len();
    let straight = chute_straight();
    let (l0, l1) = (b0 * 0.5 * PI, b0 * 0.5 * PI + straight);
    // From the run's foot, along the run's way and out from the axis; and
    // the way it goes so.
    let (a, b, ha, hb) = if q < l0 {
        let f = q / b0;
        (b0 * f.sin(), b0 * (1.0 - f.cos()), f.cos(), f.sin())
    } else if q < l1 {
        (b0, b0 + q - l0, 0.0, 1.0)
    } else {
        let f = (q - l1) / b1;
        (b0 + b1 - b1 * f.cos(), b0 + straight + b1 * f.sin(), f.sin(), f.cos())
    };
    let t = RUN_END.to_radians();
    let along = [-t.cos(), 0.0, t.sin()];
    let out = [t.sin(), 0.0, t.cos()];
    let foot = run_at(1.0);
    let p = add(add(foot, mul(along, a)), mul(out, b));
    let way = add(mul(along, ha * plan), mul(out, hb * plan));
    (
        [p[0], foot[1] - CHUTE_DROP * q / plan, p[2]],
        normalize([way[0], -CHUTE_DROP, way[2]]),
    )
}
/// How long the whole run is: port, winding run and chute.
pub fn run_len() -> f32 {
    PORT_LEN + helix_len() + chute_len()
}

/// Where a ball `s` meters along the run is, and the way it is going.
pub fn run_place(s: f32) -> (V3, V3) {
    let a = port_angle();
    let out = [a.sin(), 0.0, a.cos()];
    if s < PORT_LEN {
        let k = s / PORT_LEN;
        let y = PORT_Y - PORT_DROP * k;
        let way = normalize([out[0] * PORT_LEN, -PORT_DROP, out[2] * PORT_LEN]);
        return (add(mul(out, LIFT_R + s), [0.0, y, 0.0]), way);
    }
    let len = helix_len();
    if s > PORT_LEN + len {
        return chute_place(s - PORT_LEN - len);
    }
    let u = ((s - PORT_LEN) / len).clamp(0.0, 1.0);
    let a = (RUN_END + RUN_TURNS * 360.0 * (1.0 - u)).to_radians();
    let turn = -RUN_TURNS * TAU;
    let way = mul(
        [RUN_R * a.cos() * turn, RUN_LOW - RUN_TOP, -RUN_R * a.sin() * turn],
        1.0 / len,
    );
    (run_at(u), way)
}

/// The angle round the axis of a ball in the lift whose middle is at height
/// `y`: the lift is a spiral that meets the port.
#[cfg_attr(not(test), allow(dead_code))] // only the shader and the tests
pub fn lift_angle(y: f32) -> f32 {
    port_angle() + TAU * (y - PORT_Y) / LIFT_PITCH
}

/// The height of place `m` of the lift when the lift has made `turns`.
pub fn lift_height(turns: f64, m: i64) -> f32 {
    LIFT_LOW + LIFT_PITCH * (turns - m as f64 / RODS as f64) as f32
}

/// The angle round the axis of the gate low in the column's foot that the
/// lift takes its balls in through: where its spiral starts.
pub fn gate_angle() -> f32 {
    port_angle() + TAU * (LIFT_LOW - PORT_Y) / LIFT_PITCH
}

/// How far out from the axis the trough's middle is.
pub const TROUGH_R: f32 = 0.5 * (COLUMN_R + 0.025 + FUNNEL_HOLE);

/// The height of the trough's floor at angle `a` round the axis: lowest at
/// the gate, rising round either way from it (rounded at the bottom); and
/// how steeply it rises at `a`, going round the way the angle grows.
pub fn trough_floor(a: f32) -> (f32, f32) {
    let off = (a - gate_angle() + PI).rem_euclid(TAU) - PI;
    let soft = (off * off + TROUGH_ROUND * TROUGH_ROUND).sqrt();
    (
        TROUGH_Y + TROUGH_SLOPE * TROUGH_R * (soft - TROUGH_ROUND),
        TROUGH_SLOPE * off / soft,
    )
}
/// How round the bottom of the trough's floor is (radians round the axis).
const TROUGH_ROUND: f32 = 0.15;

/// Where a ball waiting at the gate is.
pub fn gate() -> V3 {
    let a = gate_angle();
    [TROUGH_R * a.sin(), TROUGH_Y + BALL, TROUGH_R * a.cos()]
}

/// Whether a ball of radius `r` drops through the trough's grate.
pub fn through_grate(r: f32) -> bool {
    r < BALL - 0.005
}

/// Where a rail's balls set out from: the hole low in the globe's side
/// toward cannon `k` (the mortar, then the gun).
pub fn outlet(k: usize) -> V3 {
    let way = if k == 0 {
        mortar_way()
    } else {
        normalize([GUN[0], 0.0, GUN[2]])
    };
    add(mul(way, FEED_IN), [0.0, GLOBE_FLOOR + BALL, 0.0])
}

/// The angle of the carriage's ladle's arm (see `LADLE_DOWN`) when it has
/// swung `up` of the way up (0..1), easing off at either end.
pub fn ladle_angle(up: f32) -> f32 {
    let e = up * up * (3.0 - 2.0 * up);
    LADLE_DOWN + (LADLE_UP - LADLE_DOWN) * e
}

/// Where the middle of a ball in the ladle's cup is, with the carriage at
/// angle `a` round the rim and the ladle's arm at angle `arm`.
pub fn cup(a: f32, arm: f32) -> V3 {
    let b = a + LADLE_TURN;
    let out = [b.sin(), 0.0, b.cos()];
    add(
        mul(out, LADLE_AXLE[0] + LADLE_ARM * arm.cos()),
        [0.0, LADLE_AXLE[1] + LADLE_ARM * arm.sin(), 0.0],
    )
}

/// The carriage's tray, with the carriage at angle `a`: where a ball's
/// middle is at its head, where the ladle tips it, and at its foot, waiting
/// at the mortar's breech.
pub fn tray(a: f32) -> (V3, V3) {
    let out = [a.sin(), 0.0, a.cos()];
    let along = [a.cos(), 0.0, -a.sin()];
    let foot = add(
        add(mul(out, TRAY_FOOT[0]), [0.0, TRAY_FOOT[1], 0.0]),
        mul(along, TRAY_FOOT[2]),
    );
    (cup(a, LADLE_UP), foot)
}

/// How long the tray is, along the balls' way.
pub fn tray_len() -> f32 {
    let (head, foot) = tray(0.0);
    length(sub(foot, head))
}

/// What a ball is doing.
#[derive(Clone, Copy, Debug)]
pub enum How {
    /// Fired to strike what it was sent for on beat `land`: flying the arc
    /// from `from` to `to`, fired on beat `launch`. `span` is how long the
    /// flight was to take, in seconds, when it was fired: the arc's height
    /// is set by it.
    Flight {
        from: V3,
        to: V3,
        launch: f64,
        land: f64,
        span: f32,
    },
    /// Loose, under gravity and among the others.
    Loose,
    /// Carried by the tune's carriage: in its ladle's cup (`s` less than 0),
    /// or `s` meters down its tray from the head, rolling at `v` meters a
    /// second.
    Carried { s: f32, v: f32 },
}

/// The face of what a fired ball strikes: the way it faces, how much of the
/// ball's speed into it it gives back, and how hard it grips the ball.
#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub n: V3,
    pub give: f32,
    pub grip: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Ball {
    /// Its own number, which it keeps.
    pub id: u32,
    pub p: V3,
    pub v: V3,
    /// How fast it turns (radians a second, round this axis), and how far it
    /// has turned (a quaternion, x y z w).
    pub spin: V3,
    pub turn: [f32; 4],
    pub r: f32,
    pub how: How,
    /// A fired ball's: the face it is to strike, and where in the funnel it
    /// is to come down after (its middle, as it touches down).
    pub face: Face,
    pub aim: V3,
    /// The angle round the axis of what it is fired at, which its aim in
    /// the funnel is found near.
    pub toward: f32,
    /// What it plays (orchestrion.rs keeps these): the voice that fired it
    /// (`PLAIN` for none), what it was sent to strike, how hard the hit it
    /// played was, whether it has struck and whether the instrument has
    /// answered, seconds since it struck, the light it has from its strike,
    /// how sure the machine was of its hit and how hard it foresaw it,
    /// where it struck, and whether what it played was a hit the analyser
    /// only nearly heard (which a hit heard after it takes the place of).
    pub voice: usize,
    pub target: usize,
    pub played: f32,
    pub landed: bool,
    pub struck: bool,
    pub since: f32,
    pub flash: f32,
    pub sure: f32,
    pub hit: f32,
    pub at: V3,
    pub nearly: bool,
    /// A ball sent for a hit the music is known to hold (orchestrion.rs):
    /// the frame of the tap that hit sounds at, which its landing is kept on.
    pub sounds_at: Option<u64>,
    /// Where it was a step ago; the face of what it last rolled on, and how
    /// many steps ago that was.
    prev: V3,
    under: V3,
    under_age: u8,
}

impl Ball {
    pub fn new(p: V3, r: f32) -> Self {
        Self {
            id: 0,
            p,
            v: [0.0; 3],
            spin: [0.0; 3],
            turn: [0.0, 0.0, 0.0, 1.0],
            r,
            how: How::Loose,
            face: Face {
                n: [0.0, 1.0, 0.0],
                give: 0.5,
                grip: 0.5,
            },
            aim: p,
            toward: 0.0,
            voice: PLAIN,
            target: 0,
            played: 0.0,
            landed: false,
            struck: false,
            since: 10.0,
            flash: 0.0,
            sure: 0.0,
            hit: 0.0,
            at: p,
            nearly: false,
            sounds_at: None,
            prev: p,
            under: [0.0, 1.0, 0.0],
            under_age: u8::MAX,
        }
    }

    pub fn loose(&self) -> bool {
        matches!(self.how, How::Loose)
    }

    /// Whether it is rolling on something (it touched it a step or two ago).
    pub fn rolling(&self) -> bool {
        self.under_age < 3
    }
}

/// Where a fired ball is along its arc and how fast it is going, at `beats`
/// of the grid with a beat `period` seconds long; and how far along it is
/// (0..1).
pub fn arc(from: V3, to: V3, launch: f64, land: f64, span: f32, beats: f64, period: f32) -> (V3, V3, f32) {
    let s = (((beats - launch) / (land - launch).max(1e-6)) as f32).clamp(0.0, 1.0);
    let lift = 0.5 * GRAVITY * span * span;
    let p = add(add(from, mul(sub(to, from), s)), [0.0, lift * s * (1.0 - s), 0.0]);
    let now_span = ((land - launch) as f32 * period).max(1e-3);
    let v = mul(add(sub(to, from), [0.0, lift * (1.0 - 2.0 * s), 0.0]), 1.0 / now_span);
    (p, v, s)
}

/// A ball on a track: how far along it is (meters), how fast it is going
/// along it, and its radius.
#[derive(Clone, Copy, Debug)]
pub struct Rolling {
    pub s: f32,
    pub v: f32,
    pub r: f32,
}

/// A ball turned on by `w` (radians a second) for `h` seconds.
fn spun(q: [f32; 4], w: V3, h: f32) -> [f32; 4] {
    let [x, y, z, s] = q;
    let (a, b, c) = (0.5 * h * w[0], 0.5 * h * w[1], 0.5 * h * w[2]);
    let n = [
        x + a * s + b * z - c * y,
        y + b * s + c * x - a * z,
        z + c * s + a * y - b * x,
        s - a * x - b * y - c * z,
    ];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2] + n[3] * n[3]).sqrt().max(1e-9);
    n.map(|v| v / l)
}

// ---- Bouncing a fired ball where it is wanted ---------------------------------

/// A ball coming in at `v`, spinning at `w`, off `face`: the speed and the
/// spin it leaves with. The face gives back `give` of the speed into it, and
/// its grip stops the ball's slipping across it if it can (the ball then
/// rolls off it), or else slows the slip as much as its grip allows.
pub fn bounce(v: V3, w: V3, r: f32, face: Face) -> (V3, V3) {
    let n = face.n;
    let vn = dot(v, n);
    if vn >= 0.0 {
        return (v, w);
    }
    let vt = sub(v, mul(n, vn));
    // How fast the touching point slips across the face.
    let slip = sub(vt, mul(cross(w, n), r));
    // A solid ball: two sevenths of the slip goes from its speed, the rest
    // from its spin.
    let mut jt = mul(slip, -2.0 / 7.0);
    let most = face.grip * (1.0 + face.give) * -vn;
    let l = length(jt);
    if l > most {
        jt = mul(jt, most / l);
    }
    let v2 = add(add(vt, jt), mul(n, -face.give * vn));
    let w2 = sub(w, mul(cross(n, jt), 2.5 / r));
    (v2, w2)
}

/// The spin a ball coming in at `v` needs, to leave `n`'s face with `d` as
/// its speed along the face.
fn spin_for(v: V3, d: V3, r: f32, n: V3) -> V3 {
    let vt = sub(v, mul(n, dot(v, n)));
    mul(cross(n, sub(mul(d, 3.5), mul(vt, 2.5))), 1.0 / r)
}

/// For a ball leaving `face` from `at` (its middle), having come in at `v`:
/// the speed along the face that brings its middle to `to`, and when.
fn plan(at: V3, v: V3, face: Face, to: V3) -> Option<(V3, f32)> {
    let n = face.n;
    let out = -face.give * dot(v, n);
    if out <= 0.0 {
        return None;
    }
    let g = [0.0, -GRAVITY, 0.0];
    let gn = dot(g, n);
    let gap = dot(sub(to, at), n);
    let t = if gn.abs() < 1e-5 {
        gap / out
    } else {
        let disc = out * out + 2.0 * gn * gap;
        if disc < 0.0 {
            return None;
        }
        // The later of the two times: on the way down.
        (-out - disc.sqrt()) / gn
    };
    if !(0.12..=2.5).contains(&t) {
        return None;
    }
    let w = mul(sub(sub(to, at), mul(g, 0.5 * t * t)), 1.0 / t);
    Some((sub(w, mul(n, dot(w, n))), t))
}

/// Where the middle of a ball of radius `r` resting in the funnel at `rad`
/// from the axis, at angle `a`, is.
pub fn on_dish(a: f32, rad: f32, r: f32) -> V3 {
    let k = FUNNEL_K / (rad * rad);
    let l = (1.0 + k * k).sqrt();
    let out = [a.sin(), 0.0, a.cos()];
    add(
        [rad * out[0], funnel_y(rad), rad * out[2]],
        mul([-k / l * out[0], 1.0 / l, -k / l * out[2]], r),
    )
}

/// Whether a ball flying from `at` at `v` for `t` seconds keeps clear of the
/// machine on the way (by a little more than its radius, looked at every
/// half radius of the way).
fn path_clear(at: V3, v: V3, t: f32, r: f32, carriage: f32, touches: &mut Vec<Touch>) -> bool {
    let g = [0.0, -GRAVITY, 0.0];
    let fastest = length(v).max(length(add(v, mul(g, t))));
    let steps = ((fastest * t / (0.5 * r)) as usize).clamp(32, 400);
    (1..steps).all(|k| {
        let tau = t * k as f32 / steps as f32;
        if tau < 0.05 || tau > t - 0.03 {
            return true;
        }
        let p = add(add(at, mul(v, tau)), mul(g, 0.5 * tau * tau));
        touch_machine(p, r * 1.1, carriage, touches);
        touches.is_empty()
    })
}

/// How far from the axis a bounced ball may be aimed to come down in the
/// funnel, and the angles round the axis (radians, from that of what it
/// bounces off) it may be aimed at.
const AIM_RADII: [f32; 3] = [1.55, 1.75, 1.95];
const AIM_FIRST: f32 = -1.5;
const AIM_STEP: f32 = 0.15;
const AIM_TURNS: usize = 17;

/// How fast a ball rolls round the funnel at `rad` from the axis to stay
/// there: the slope's pull (five sevenths of it, for a ball that rolls)
/// holds it to its circle.
pub fn orbit_speed(rad: f32) -> f32 {
    (5.0 / 7.0 * GRAVITY * FUNNEL_K / rad).sqrt()
}

/// Where a ball fired to strike `face` at `at` (its middle), coming in at
/// `v`, is to come down in the funnel, and the spin it is fired with to get
/// there. Of the places in the funnel near angle `toward` round the axis
/// that the face's grip can send it to on a way clear of the machine, the
/// one where it comes down most nearly as a ball rolling round the funnel
/// goes: the way the funnel's balls go round (as the run sends them, the
/// angle falling), as fast as keeps a ball at that height. (What it loses
/// coming down and rolling winds it down to the throat.)
pub fn aim(at: V3, v: V3, r: f32, face: Face, toward: f32, carriage: f32) -> (V3, V3) {
    let n = face.n;
    let vn = dot(v, n);
    let vt = sub(v, mul(n, vn));
    let most = face.grip * (1.0 + face.give) * (-vn).max(0.0);
    let mut touches = Vec::new();
    let mut best: Option<(f32, V3, V3)> = None;
    for rad in AIM_RADII {
        let speed = orbit_speed(rad);
        for k in 0..AIM_TURNS {
            let a = toward + AIM_FIRST + AIM_STEP * k as f32;
            let to = on_dish(a, rad, r);
            let Some((d, t)) = plan(at, v, face, to) else {
                continue;
            };
            let over = (length(sub(vt, d)) - most).max(0.0);
            let away = add(d, mul(n, -face.give * vn));
            let round = [-a.cos() * speed, 0.0, a.sin() * speed];
            let miss = length(sub([away[0], 0.0, away[2]], round));
            let score = miss + 20.0 * over;
            if best.is_some_and(|b| score >= b.0) || !path_clear(at, away, t, r, carriage, &mut touches) {
                continue;
            }
            best = Some((score, to, d));
        }
    }
    match best {
        Some((_, to, d)) => (to, spin_for(v, d, r, n)),
        None => (on_dish(toward, AIM_RADII[1], r), [0.0; 3]),
    }
}

/// A fired ball strikes, coming in at `v`: where in the funnel it makes for
/// now that where it strikes and how it comes in are known exactly, and how
/// it leaves, spun as it needs to be to get there.
fn strike(b: &Ball, v: V3, carriage: f32) -> (V3, V3, V3) {
    let (to, w) = aim(b.p, v, b.r, b.face, b.toward, carriage);
    let (v2, w2) = bounce(v, w, b.r, b.face);
    (to, v2, w2)
}

// ---- The machine, as balls meet it ----------------------------------------------

/// Something a ball overlaps: the way out of it, how deep the ball is in, and
/// how much of the ball's speed into it it gives back.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub n: V3,
    pub depth: f32,
    pub give: f32,
}

/// The way out from the axis at `p`, and how far out it is.
fn outward(p: V3) -> (V3, f32) {
    let rho = p[0].hypot(p[2]);
    if rho > 1e-5 {
        ([p[0] / rho, 0.0, p[2] / rho], rho)
    } else {
        ([1.0, 0.0, 0.0], rho)
    }
}

/// A thin disc round `c` facing `n`, met from either side or at its edge.
fn disc(p: V3, r: f32, c: V3, n: V3, radius: f32, give: f32, out: &mut Vec<Touch>) {
    let q = sub(p, c);
    let d = dot(q, n);
    if d.abs() >= r {
        return;
    }
    let flat = sub(q, mul(n, d));
    let f = length(flat);
    if f <= radius {
        let side = if d >= 0.0 { 1.0 } else { -1.0 };
        out.push(Touch {
            n: mul(n, side),
            depth: r - d.abs(),
            give,
        });
    } else {
        let w = sub(q, mul(flat, radius / f));
        let l = length(w);
        if l < r && l > 1e-6 {
            out.push(Touch {
                n: mul(w, 1.0 / l),
                depth: r - l,
                give,
            });
        }
    }
}

/// A ring round the axis, `big` out from it at height `y`, as thick as
/// `small` is (0 for a sharp edge).
fn ring(p: V3, r: f32, big: f32, y: f32, small: f32, give: f32, out: &mut Vec<Touch>) {
    let (o, rho) = outward(p);
    let (dr, dy) = (rho - big, p[1] - y);
    let d = dr.hypot(dy);
    if d < r + small && d > 1e-6 {
        out.push(Touch {
            n: [dr / d * o[0], dy / d, dr / d * o[2]],
            depth: r + small - d,
            give,
        });
    }
}

/// The side of an upright cylinder round (`x`, `z`), from `y0` to `y1`,
/// kept out of.
fn post(p: V3, r: f32, x: f32, z: f32, radius: f32, y0: f32, y1: f32, give: f32, out: &mut Vec<Touch>) {
    if p[1] < y0 || p[1] > y1 {
        return;
    }
    let (dx, dz) = (p[0] - x, p[2] - z);
    let d = dx.hypot(dz);
    if d < radius + r && d > 1e-6 {
        out.push(Touch {
            n: [dx / d, 0.0, dz / d],
            depth: radius + r - d,
            give,
        });
    }
}

/// The wall of an upright cylinder round the axis, `radius` out, from `y0`
/// to `y1`, met from either side or over its top edge.
fn wall(p: V3, r: f32, radius: f32, y0: f32, y1: f32, give: f32, out: &mut Vec<Touch>) {
    let (o, rho) = outward(p);
    if p[1] > y1 {
        ring(p, r, radius, y1, 0.0, give, out);
    } else if p[1] >= y0 {
        let d = rho - radius;
        if d.abs() < r {
            let side = if d >= 0.0 { 1.0 } else { -1.0 };
            out.push(Touch {
                n: mul(o, side),
                depth: r - d.abs(),
                give,
            });
        }
    }
}

/// A sphere, kept out of.
fn ball(p: V3, r: f32, c: V3, radius: f32, give: f32, out: &mut Vec<Touch>) {
    let w = sub(p, c);
    let d = length(w);
    if d < radius + r && d > 1e-6 {
        out.push(Touch {
            n: mul(w, 1.0 / d),
            depth: radius + r - d,
            give,
        });
    }
}

/// A box centered on `c`, with its sides along `x`, `y` and `z` (unit, at
/// right angles), `half` its size along each.
fn block(p: V3, r: f32, c: V3, axes: [V3; 3], half: V3, give: f32, out: &mut Vec<Touch>) {
    let q = sub(p, c);
    let local = [dot(q, axes[0]), dot(q, axes[1]), dot(q, axes[2])];
    let near = [
        local[0].clamp(-half[0], half[0]),
        local[1].clamp(-half[1], half[1]),
        local[2].clamp(-half[2], half[2]),
    ];
    let w = sub(local, near);
    let l = length(w);
    let (n, depth) = if l > 1e-6 {
        if l >= r {
            return;
        }
        (mul(w, 1.0 / l), r - l)
    } else {
        // Its middle is inside: out by the nearest side.
        let gaps = [
            half[0] - local[0].abs(),
            half[1] - local[1].abs(),
            half[2] - local[2].abs(),
        ];
        let k = (0..3).min_by(|&a, &b| gaps[a].total_cmp(&gaps[b])).unwrap_or(1);
        let mut n = [0.0; 3];
        n[k] = if local[k] >= 0.0 { 1.0 } else { -1.0 };
        (n, gaps[k] + r)
    };
    out.push(Touch {
        n: add(add(mul(axes[0], n[0]), mul(axes[1], n[1])), mul(axes[2], n[2])),
        depth,
        give,
    });
}

/// The funnel's dish, met from above (or below), short of its two edges.
fn dish(p: V3, r: f32, out: &mut Vec<Touch>) {
    let (o, rho) = outward(p);
    // The nearest point on its curve: where the ball's middle is out from
    // along the dish's face.
    let mut rs = rho.clamp(FUNNEL_HOLE, FUNNEL_RIM);
    for _ in 0..4 {
        let k = FUNNEL_K / (rs * rs);
        rs = (rho + r * k / (1.0 + k * k).sqrt()).clamp(FUNNEL_HOLE, FUNNEL_RIM);
    }
    if rs <= FUNNEL_HOLE || rs >= FUNNEL_RIM {
        return;
    }
    let k = FUNNEL_K / (rs * rs);
    let l = (1.0 + k * k).sqrt();
    let (nr, ny) = (-k / l, 1.0 / l);
    let d = (rho - rs) * nr + (p[1] - funnel_y(rs)) * ny;
    if d.abs() < r {
        let side = if d >= 0.0 { 1.0 } else { -1.0 };
        out.push(Touch {
            n: mul([nr * o[0], ny, nr * o[2]], side),
            depth: r - d.abs(),
            give: 0.25,
        });
    }
}

/// The globe on the crown: its glass from inside, its floor, and the riser
/// in its middle with the flap on top that lets balls out but not in.
fn globe(p: V3, r: f32, out: &mut Vec<Touch>) {
    let g = sub(p, GLOBE);
    let d = length(g);
    let inner = GLOBE_R - 0.008;
    if d + r > inner && d > 1e-6 {
        out.push(Touch {
            n: mul(g, -1.0 / d),
            depth: d + r - inner,
            give: 0.4,
        });
    }
    let depth = GLOBE_FLOOR + r - p[1];
    if depth > 0.0 {
        out.push(Touch {
            n: [0.0, 1.0, 0.0],
            depth,
            give: 0.3,
        });
    }
    if p[1] < RISER_TOP {
        post(p, r, 0.0, 0.0, RISER_R, GLOBE_FLOOR, RISER_TOP, 0.4, out);
    } else {
        disc(p, r, [0.0, RISER_TOP, 0.0], [0.0, 1.0, 0.0], RISER_R, 0.3, out);
    }
}

/// The bars of the marimba near `p`.
fn bars(p: V3, r: f32, out: &mut Vec<Touch>) {
    let (_, rho) = outward(p);
    if rho < BAR_INNER - r || rho > BAR_INNER + BAR_LONGEST + r {
        return;
    }
    if p[1] < BAR_LOW - BAR_THICK - r || p[1] > bar_top((BARS - 1) as f32) + r {
        return;
    }
    let a = p[0].atan2(p[2]).to_degrees();
    let i0 = ((a - BAR_FIRST) / BAR_STEP - 0.5).round() as i32;
    for i in i0 - 1..=i0 + 1 {
        if i < 0 || i >= BARS as i32 {
            continue;
        }
        let fi = i as f32;
        let ba = bar_angle(fi);
        let way = [ba.sin(), 0.0, ba.cos()];
        let side = [ba.cos(), 0.0, -ba.sin()];
        let len = bar_length(fi);
        let c = add(
            mul(way, BAR_INNER + len * 0.5),
            [0.0, bar_top(fi) - BAR_THICK * 0.5, 0.0],
        );
        let had = out.len();
        block(
            p,
            r,
            c,
            [side, [0.0, 1.0, 0.0], way],
            [BAR_WIDTH * 0.5, BAR_THICK * 0.5, len * 0.5],
            0.45,
            out,
        );
        // A ball the strike left on a bar rolls off it, outward, as if the
        // bar were tipped a little that way.
        if let Some(t) = out.get_mut(had)
            && t.n[1] > 0.9
        {
            t.n = normalize(add(t.n, mul(way, 0.12)));
        }
    }
}

/// The carriage on the funnel's rim, at angle `a`: the mortar's cart and
/// the mortar on it, and the ladle's cart. (The ladle and the tray keep
/// out of the balls' way; the balls they carry are in it.)
fn carriage(p: V3, r: f32, a: f32, out: &mut Vec<Touch>) {
    for (k, c) in [a, a + LADLE_TURN].into_iter().enumerate() {
        let way = [c.sin(), 0.0, c.cos()];
        let base = add(mul(way, FUNNEL_RIM), [0.0, FUNNEL_RIM_Y, 0.0]);
        if length(sub(p, base)) > 0.45 + r {
            continue;
        }
        let side = [c.cos(), 0.0, -c.sin()];
        let long = if k == 0 { 0.12 } else { 0.1 };
        block(
            p,
            r,
            add(base, [0.0, 0.105, 0.0]),
            [side, [0.0, 1.0, 0.0], way],
            [long, 0.03, 0.075],
            0.4,
            out,
        );
        if k == 0 {
            let muzzle = add(mul(way, CARRIAGE_OUT), [0.0, FUNNEL_RIM_Y + CARRIAGE_UP, 0.0]);
            let bore = normalize(sub([0.0, 0.98, 0.0], mul(way, 0.21)));
            ball(p, r, sub(muzzle, mul(bore, 0.16)), 0.09, 0.4, out);
            ball(p, r, sub(muzzle, mul(bore, 0.05)), 0.1, 0.4, out);
        }
    }
}

/// Everything of the machine a ball of radius `r` at `p` overlaps, into
/// `out`. `car` is the angle the carriage is at.
pub fn touch_machine(p: V3, r: f32, car: f32, out: &mut Vec<Touch>) {
    out.clear();
    let g = sub(p, GLOBE);
    if dot(g, g) < (GLOBE_R + 0.05) * (GLOBE_R + 0.05) {
        globe(p, r, out);
        return;
    }
    let (o, rho) = outward(p);
    // The stage, tipped outward a hair: a ball that strays onto it rolls off
    // into the dark.
    if rho < FUNNEL_HOLE + 0.1 {
        // (Under the throat is the stem the funnel stands on.)
    } else if rho <= DAIS_R {
        let depth = DAIS_Y + r - p[1];
        if depth > 0.0 && depth < 2.0 * r {
            out.push(Touch {
                n: normalize([o[0] * 0.02, 1.0, o[2] * 0.02]),
                depth,
                give: 0.3,
            });
        }
    } else if p[1] < r {
        out.push(Touch {
            n: [0.0, 1.0, 0.0],
            depth: r - p[1],
            give: 0.3,
        });
    }
    if p[1] > FUNNEL_HOLE_Y - 0.4 && p[1] < FUNNEL_RIM_Y + RIM_UP + r && rho < FUNNEL_RIM + RIM_OUT + r {
        dish(p, r, out);
        // Its rim, and its throat down into the trough.
        wall(
            p,
            r,
            FUNNEL_RIM + RIM_OUT,
            FUNNEL_RIM_Y - RIM_OUT,
            FUNNEL_RIM_Y + RIM_UP,
            0.5,
            out,
        );
        wall(p, r, FUNNEL_HOLE, TROUGH_Y - 0.3, FUNNEL_HOLE_Y, 0.4, out);
    }
    // The trough's floor, which the smaller balls drop through.
    if rho < FUNNEL_HOLE && rho > COLUMN_R && p[1] < FUNNEL_HOLE_Y && !through_grate(r) {
        let (y, rise) = trough_floor(p[0].atan2(p[2]));
        let depth = y + r - p[1];
        if depth > 0.0 && depth < 2.0 * r {
            // Tipped down toward the gate. (The way round that the angle
            // grows.)
            let round = [o[2], 0.0, -o[0]];
            out.push(Touch {
                n: normalize(sub([0.0, 1.0, 0.0], mul(round, rise))),
                depth,
                give: 0.3,
            });
        }
    }
    carriage(p, r, car, out);
    // The glass column, with a brass band round its foot.
    if rho < COLUMN_R + 0.03 + r {
        let band = FUNNEL_HOLE_Y + 0.14;
        post(p, r, 0.0, 0.0, COLUMN_R + 0.025, TROUGH_Y - 0.3, band, 0.4, out);
        post(p, r, 0.0, 0.0, COLUMN_R, band, CROWN_LOW, 0.6, out);
    }
    // The kettledrum's head and its bowl.
    let k = sub(p, KICK_HEAD);
    if dot(k, k) < (KICK_R + 0.9) * (KICK_R + 0.9) {
        disc(p, r, KICK_HEAD, [0.0, 1.0, 0.0], KICK_R + 0.02, 0.55, out);
        post(
            p,
            r,
            KICK_HEAD[0],
            KICK_HEAD[2],
            KICK_R,
            KICK_HEAD[1] - 0.85,
            KICK_HEAD[1] - 0.03,
            0.4,
            out,
        );
    }
    // The snare's head.
    let s = sub(p, SNARE_HEAD);
    if dot(s, s) < (SNARE_R + 0.3) * (SNARE_R + 0.3) {
        disc(p, r, SNARE_HEAD, normalize(SNARE_FACING), SNARE_R + 0.015, 0.6, out);
    }
    // The cymbals.
    if p[1] > 4.7 {
        for i in 0..CYMBALS {
            let c = cymbal(i);
            let w = sub(p, c);
            if dot(w, w) < (CYMBAL_R + r + 0.05) * (CYMBAL_R + r + 0.05) {
                disc(p, r, c, cymbal_up(i), CYMBAL_R, 0.5, out);
            }
        }
    }
    bars(p, r, out);
}

// ---- The balls ----------------------------------------------------------------------

/// Two balls touching (`j` is `usize::MAX` for the machine): the way from
/// `j` to `i`, how fast they were closing along it before the step pushed
/// them apart, and how much of that the knock gives back.
#[derive(Clone, Copy)]
struct Contact {
    i: usize,
    j: usize,
    n: V3,
    before: f32,
    give: f32,
}

/// Every ball, wherever it is.
pub struct Balls {
    /// The fired and the loose.
    pub list: Vec<Ball>,
    /// On the rails down to the mortar and the gun, the one at the breech
    /// first: meters along from the globe.
    pub rails: [Vec<Rolling>; 2],
    /// Each rail's length and the sine of its slope, as the cannons are
    /// aimed now.
    pub rail_len: [f32; 2],
    rail_sin: [f32; 2],
    rail_way: [V3; 2],
    /// On the run, the lowest first: meters along from the lift, out
    /// through the port and down round the column; and how long since the
    /// port let the last onto it.
    pub run: Vec<Rolling>,
    since_run: f32,
    /// The lift's places, by number modulo `LIFT_SLOTS`: whether each holds
    /// a ball, and whether that ball came in through the gate (rather than
    /// up from the store at the lift's foot). Place m is at height
    /// `lift_height(turns, m)`.
    pub lift: [bool; LIFT_SLOTS],
    pub through_gate: [bool; LIFT_SLOTS],
    pub turns: f64,
    /// Balls that wait at the lift's foot, out of sight, to be carried up
    /// when no ball waits at its gate: a store the machine starts with, and
    /// balls that fell out of the way (off the stage, say).
    pub sump: u32,
    /// The balls that struck what they were fired at this frame.
    pub landed: Vec<u32>,
    /// The angle round the rim the carriage is at, which is in the way; and
    /// the angle it was at when the last step was taken (it glides from
    /// that to this over the steps of a frame).
    pub carriage: f32,
    carriage_was: f32,
    /// How far the carriage's ladle has swung up, 0 (its cup down in the
    /// funnel) to 1 (over the head of the tray, tipping).
    pub ladle: f32,
    /// How long the ball nearest each of the globe's holes, and the ladle's
    /// cup, has been drawn toward it without dropping in.
    drawn: [f32; 3],
    /// The ball the ladle's cup is drawing in, if any, and where the cup was
    /// the step before.
    drawing: Option<u32>,
    cup_was: V3,
    next: u32,
    left: f32,
    order: Vec<usize>,
    contacts: Vec<Contact>,
    touches: Vec<Touch>,
    /// Balls on the tracks that loose ones can knock against (as if they
    /// could not be moved): where each is, and its radius.
    fixed: Vec<(V3, f32)>,
    /// The balls on the carriage's tray, the one at the breech first: their
    /// places in the list, and how they roll.
    tray_of: Vec<usize>,
    tray: Vec<Rolling>,
}

impl Default for Balls {
    fn default() -> Self {
        Self::new()
    }
}

impl Balls {
    pub fn new() -> Self {
        let mut b = Self {
            list: Vec::new(),
            rails: [Vec::new(), Vec::new()],
            rail_len: [0.55; 2],
            rail_sin: [0.2; 2],
            rail_way: [
                normalize(sub(outlet(0), [0.0, GLOBE_FLOOR + BALL, 0.0])),
                normalize(sub(outlet(1), [0.0, GLOBE_FLOOR + BALL, 0.0])),
            ],
            run: Vec::new(),
            since_run: RUN_GAP,
            lift: [true; LIFT_SLOTS],
            through_gate: [false; LIFT_SLOTS],
            turns: 0.0,
            sump: 12,
            landed: Vec::new(),
            carriage: 0.0,
            carriage_was: 0.0,
            ladle: 1.0,
            drawn: [0.0; 3],
            drawing: None,
            cup_was: [0.0; 3],
            next: 1,
            left: 0.0,
            order: Vec::new(),
            contacts: Vec::new(),
            touches: Vec::new(),
            fixed: Vec::new(),
            tray_of: Vec::new(),
            tray: Vec::new(),
        };
        // The globe starts full, and lets its balls settle; the rails start
        // with a ball at each breech and others behind it, and the
        // carriage's tray full, its ladle up.
        for k in 0..20 {
            let a = k as f32 * 2.4;
            let up = (k / 7) as f32;
            let rad = 0.22 - 0.02 * up;
            b.add(Ball::new(
                [rad * a.sin(), GLOBE_FLOOR + BALL + 0.02 + up * 0.13, rad * a.cos()],
                BALL,
            ));
        }
        for k in 0..2 {
            for j in 0..3 {
                b.rails[k].push(Rolling {
                    s: b.rail_len[k] - 2.0 * BALL * j as f32,
                    v: 0.0,
                    r: BALL,
                });
            }
        }
        for j in 0..TRAY_MOST {
            let mut ball = Ball::new([0.0; 3], BALL);
            ball.how = How::Carried {
                s: tray_len() - 2.0 * BALL * j as f32,
                v: 0.0,
            };
            b.add(ball);
        }
        for _ in 0..(1.5 / STEP) as usize {
            b.step(0.0, 0.5);
        }
        b
    }

    /// Put a ball in, numbered; its number.
    pub fn add(&mut self, mut ball: Ball) -> u32 {
        ball.id = self.next;
        ball.prev = ball.p;
        self.next = self.next.wrapping_add(1).max(1);
        self.list.push(ball);
        ball.id
    }

    /// Load cannon `k` (the mortar, then the gun) from its rail: whether
    /// there was a ball at its breech, or near enough to be rammed home.
    pub fn load(&mut self, k: usize) -> bool {
        let len = self.rail_len[k];
        match self.rails[k].first() {
            Some(b) if b.s >= len - 2.0 * BALL => {
                self.rails[k].remove(0);
                true
            }
            _ => false,
        }
    }

    /// Load the carriage's mortar from its tray: whether a ball waited at its
    /// breech, or near enough to be rammed home.
    pub fn load_carriage(&mut self) -> bool {
        let end = tray_len() - 2.0 * BALL;
        let at = self
            .list
            .iter()
            .position(|b| matches!(b.how, How::Carried { s, .. } if s >= end));
        if let Some(i) = at {
            self.list.swap_remove(i);
        }
        at.is_some()
    }

    /// How many balls the carriage holds: in its ladle, and on its tray.
    #[cfg(test)]
    pub fn carried(&self) -> (usize, usize) {
        let mut n = (0, 0);
        for b in &self.list {
            match b.how {
                How::Carried { s, .. } if s < 0.0 => n.0 += 1,
                How::Carried { .. } => n.1 += 1,
                _ => {}
            }
        }
        n
    }

    /// How many big balls wait in the trough for the lift.
    pub fn queue(&self) -> usize {
        self.list
            .iter()
            .filter(|b| {
                b.loose() && !through_grate(b.r) && b.p[1] < FUNNEL_HOLE_Y && b.p[0].hypot(b.p[2]) < FUNNEL_HOLE
            })
            .count()
    }

    /// How many balls are in the globe.
    pub fn in_globe(&self) -> usize {
        self.list
            .iter()
            .filter(|b| b.loose() && length(sub(b.p, GLOBE)) < GLOBE_R)
            .count()
    }

    /// Move on by `dt` seconds, in which the grid went from `from` beats to
    /// `to`, a beat `period` seconds long. The lift turns by `lift` turns;
    /// the rails' breeches are at `ends` (their balls' middles there).
    pub fn advance(&mut self, dt: f32, from: f64, to: f64, period: f32, lift: f64, ends: [V3; 2]) {
        self.landed.clear();
        for (k, end) in ends.into_iter().enumerate() {
            let way = sub(end, outlet(k));
            let len = length(way).max(0.1);
            self.rail_len[k] = len;
            self.rail_sin[k] = -way[1] / len;
            self.rail_way[k] = mul(way, 1.0 / len);
        }
        self.since_run += dt;
        self.turn_lift(lift);
        let total = self.left + dt;
        let steps = ((total / STEP) as usize).min(160);
        let late = self.left;
        self.left = (total - steps as f32 * STEP).clamp(0.0, STEP);
        let (glide_from, glide_to) = (self.carriage_was, self.carriage);
        for k in 1..=steps {
            let f = ((k as f32 * STEP - late) / dt.max(1e-6)).clamp(0.0, 1.0);
            self.carriage = glide_from + (glide_to - glide_from) * f;
            self.step(from + (to - from) * f as f64, period);
        }
        self.carriage = glide_to;
        self.carriage_was = glide_to;
    }

    /// One step.
    fn step(&mut self, beats: f64, period: f32) {
        let h = STEP;
        let g = [0.0, -GRAVITY, 0.0];

        // Fired balls fly their arcs; one at the end of its arc strikes.
        let carriage = self.carriage;
        for b in self.list.iter_mut() {
            let How::Flight {
                from,
                to,
                launch,
                land,
                span,
            } = b.how
            else {
                continue;
            };
            let (p, v, s) = arc(from, to, launch, land, span, beats, period);
            if s >= 1.0 {
                b.p = to;
                let (aim, v2, w2) = strike(b, v, carriage);
                b.aim = aim;
                b.v = v2;
                b.spin = w2;
                b.prev = to;
                b.how = How::Loose;
                b.at = sub(to, mul(b.face.n, b.r));
                b.landed = true;
                b.since = 0.0;
                self.landed.push(b.id);
            } else {
                b.p = p;
                b.v = v;
                b.prev = p;
            }
            b.turn = spun(b.turn, b.spin, h);
        }

        // Loose balls fall, or roll down what they rest on.
        for b in self.list.iter_mut() {
            if !b.loose() {
                continue;
            }
            let mut a = g;
            if b.rolling() {
                let n = b.under;
                let gn = dot(g, n);
                // A rolling ball: five sevenths of the pull down the slope
                // go into its speed, the rest into its spin.
                a = sub(a, mul(sub(g, mul(n, gn)), 2.0 / 7.0));
                let vt = sub(b.v, mul(n, dot(b.v, n)));
                let sp = length(vt);
                if sp > 1e-5 {
                    let (_, rho) = outward(b.p);
                    let rub = if rho < FUNNEL_HOLE && b.p[1] < FUNNEL_HOLE_Y {
                        FELT
                    } else {
                        ROLLING
                    };
                    let slow = (rub * -gn.min(0.0) + DRAG * sp).min(sp / h);
                    a = sub(a, mul(vt, slow / sp));
                }
            }
            b.v = add(b.v, mul(a, h));
            b.prev = b.p;
            b.p = add(b.p, mul(b.v, h));
        }

        // What loose balls can knock against on the tracks.
        self.fixed.clear();
        for k in 0..2 {
            let start = outlet(k);
            for r in &self.rails[k] {
                if r.s < 0.3 {
                    self.fixed.push((add(start, mul(self.rail_way[k], r.s)), r.r));
                }
            }
        }
        for m in self.lift_span(RISER_TOP - BALL, RISER_TOP + BALL + 0.01) {
            if self.lift[slot(m)] {
                self.fixed.push(([0.0, lift_height(self.turns, m), 0.0], BALL));
            }
        }

        // Every overlap pushed apart.
        self.contacts.clear();
        for pass in 0..PASSES {
            self.push_apart(pass == 0);
        }

        // The speeds those pushes leave. A push out of an overlap the ball
        // was already in moves it but does not send it flying: it leaves
        // each thing it touches no faster than it was already leaving it.
        for b in self.list.iter_mut() {
            if b.loose() {
                b.v = mul(sub(b.p, b.prev), 1.0 / h);
            }
        }
        for c in &self.contacts {
            let wi = weight(&self.list[c.i]);
            let (vj, wj) = if c.j == usize::MAX {
                ([0.0; 3], 0.0)
            } else {
                (self.list[c.j].v, weight(&self.list[c.j]))
            };
            if wi + wj <= 0.0 {
                continue;
            }
            let vn = dot(sub(self.list[c.i].v, vj), c.n);
            let over = vn - c.before.max(0.0) - SEPARATE;
            if over > 0.0 {
                let bi = &mut self.list[c.i];
                bi.v = sub(bi.v, mul(c.n, over * wi / (wi + wj)));
                if c.j != usize::MAX {
                    let bj = &mut self.list[c.j];
                    bj.v = add(bj.v, mul(c.n, over * wj / (wi + wj)));
                }
            }
        }
        // Then bounced as steel bounces.
        for c in &self.contacts {
            let wi = weight(&self.list[c.i]);
            let (vj, wj) = if c.j == usize::MAX {
                ([0.0; 3], 0.0)
            } else {
                (self.list[c.j].v, weight(&self.list[c.j]))
            };
            if wi + wj <= 0.0 || c.before > -SETTLE {
                continue;
            }
            let vi = self.list[c.i].v;
            let vn = dot(sub(vi, vj), c.n);
            let dv = -c.give * c.before - vn;
            if dv <= 0.0 {
                continue;
            }
            let bi = &mut self.list[c.i];
            bi.v = add(bi.v, mul(c.n, dv * wi / (wi + wj)));
            if c.j == usize::MAX {
                let vt = sub(bi.v, mul(c.n, dot(bi.v, c.n)));
                bi.v = sub(bi.v, mul(vt, SCUFF));
            } else {
                let bj = &mut self.list[c.j];
                bj.v = sub(bj.v, mul(c.n, dv * wj / (wi + wj)));
            }
        }

        // What each rolls on; its spin; settling.
        for b in self.list.iter_mut() {
            if !b.loose() {
                continue;
            }
            b.under_age = b.under_age.saturating_add(1);
            b.turn = spun(b.turn, b.spin, h);
        }
        for c in &self.contacts {
            if c.j == usize::MAX && c.n[1] > 0.2 {
                let b = &mut self.list[c.i];
                b.under = c.n;
                b.under_age = 0;
            }
        }
        for b in self.list.iter_mut() {
            if b.loose() && b.under_age == 0 {
                b.spin = mul(cross(b.under, b.v), 1.0 / b.r);
                // A ball all but still on something all but level settles.
                let level = b.under[1] > 0.9995;
                if level && dot(b.v, b.v) < 0.03 * 0.03 {
                    b.v = mul(b.v, 0.7);
                }
            }
        }

        // The globe lets balls out onto rails with room.
        for k in 0..2 {
            let room = self.rails[k].len() < RAIL_MAX && self.rails[k].last().is_none_or(|b| b.s > b.r + BALL + 0.01);
            if !room {
                self.drawn[k] = 0.0;
                continue;
            }
            let at = outlet(k);
            let near = self
                .list
                .iter()
                .enumerate()
                .filter(|(_, b)| b.loose() && b.r == BALL)
                .map(|(i, b)| (i, length(sub(b.p, at))))
                .filter(|&(_, d)| d < 0.1)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if near.is_none() {
                self.drawn[k] = 0.0;
            }
            if let Some((i, d)) = near {
                // (The balls round it can wedge it short of the hole, and
                // the cannon would starve with the globe full: after a
                // quarter second it drops in all the same.)
                if d < 0.045 || self.drawn[k] > 0.25 {
                    self.drawn[k] = 0.0;
                    let b = self.list.swap_remove(i);
                    self.rails[k].push(Rolling {
                        s: 0.0,
                        v: dot(b.v, self.rail_way[k]).max(0.0),
                        r: b.r,
                    });
                } else {
                    // The floor dips into the hole: the nearest ball drops
                    // into it, shouldering the others aside.
                    self.drawn[k] += h;
                    let b = &mut self.list[i];
                    b.p = add(b.p, mul(sub(at, b.p), (h / 0.05).min(1.0)));
                }
            }
        }

        // The carriage's ladle and tray, and the tracks.
        self.carry(h);
        self.roll_rails(h);
        self.roll_run(h);

        // Through the trough's grate (the smaller balls, back to their
        // magazines), or lost (the others wait at the lift's foot out of
        // sight); and too many.
        let mut lost = 0;
        self.list.retain(|b| {
            let (_, rho) = outward(b.p);
            let down = b.p[1] < TROUGH_Y - 0.1 && rho < FUNNEL_HOLE + 0.05;
            // (Off the edge of the stage, into the dark.)
            let away = b.p[1] < -1.0 || rho > DAIS_R + 0.2;
            let gone = b.loose() && (down || away);
            if gone && !through_grate(b.r) {
                lost += 1;
            }
            !gone
        });
        self.sump = (self.sump + lost).min(SUMP_MOST);
        let loose = self.list.iter().filter(|b| b.loose()).count();
        if loose > MAX_LOOSE {
            let inner = self
                .list
                .iter()
                .enumerate()
                .filter(|(_, b)| b.loose() && b.p[1] < FUNNEL_RIM_Y + 0.1)
                .min_by(|a, b| outward(a.1.p).1.total_cmp(&outward(b.1.p).1))
                .map(|(i, _)| i);
            if let Some(i) = inner {
                let b = self.list.swap_remove(i);
                if !through_grate(b.r) {
                    self.sump = (self.sump + 1).min(SUMP_MOST);
                }
            }
        }
    }

    /// Push every loose ball out of the machine and away from every other
    /// ball it overlaps, noting (on the first pass) how fast each pair was
    /// closing.
    fn push_apart(&mut self, note: bool) {
        let car = self.carriage;
        for i in 0..self.list.len() {
            if !self.list[i].loose() {
                continue;
            }
            let (p, r) = (self.list[i].p, self.list[i].r);
            touch_machine(p, r, car, &mut self.touches);
            for (c, cr) in &self.fixed {
                ball(p, r, *c, *cr, CLACK, &mut self.touches);
            }
            let b = &mut self.list[i];
            for t in &self.touches {
                b.p = add(b.p, mul(t.n, t.depth));
                if note {
                    self.contacts.push(Contact {
                        i,
                        j: usize::MAX,
                        n: t.n,
                        before: dot(b.v, t.n),
                        give: t.give,
                    });
                }
            }
        }
        // Pairs, found by sweeping along x.
        self.order.clear();
        self.order.extend(0..self.list.len());
        let list = &self.list;
        self.order
            .sort_unstable_by(|&a, &b| (list[a].p[0] - list[a].r).total_cmp(&(list[b].p[0] - list[b].r)));
        for a in 0..self.order.len() {
            let i = self.order[a];
            let reach = self.list[i].p[0] + self.list[i].r;
            for &j in &self.order[a + 1..] {
                if self.list[j].p[0] - self.list[j].r > reach {
                    break;
                }
                let (bi, bj) = (&self.list[i], &self.list[j]);
                let (wi, wj) = (weight(bi), weight(bj));
                if wi + wj <= 0.0 {
                    continue;
                }
                let d = sub(bi.p, bj.p);
                let rr = bi.r + bj.r;
                let d2 = dot(d, d);
                if d2 >= rr * rr || d2 < 1e-12 {
                    continue;
                }
                let dist = d2.sqrt();
                let n = mul(d, 1.0 / dist);
                let pen = rr - dist;
                let before = dot(sub(bi.v, bj.v), n);
                let (ki, kj) = (wi / (wi + wj), wj / (wi + wj));
                self.list[i].p = add(self.list[i].p, mul(n, pen * ki));
                self.list[j].p = sub(self.list[j].p, mul(n, pen * kj));
                if note {
                    self.contacts.push(Contact {
                        i,
                        j,
                        n,
                        before,
                        give: CLACK,
                    });
                }
            }
        }
    }

    /// The carriage's ladle and tray. Down in the funnel, the ladle takes
    /// the ball that rolls up to its cup, swings it up and tips it onto the
    /// tray, down which it rolls to the mortar's breech; and it swings down
    /// for another while the tray has room.
    fn carry(&mut self, h: f32) {
        let a = self.carriage;
        let (mut in_cup, mut on_tray) = (None, 0);
        for (i, b) in self.list.iter().enumerate() {
            match b.how {
                How::Carried { s, .. } if s < 0.0 => in_cup = Some(i),
                How::Carried { .. } => on_tray += 1,
                _ => {}
            }
        }
        if let Some(i) = in_cup {
            self.ladle = (self.ladle + h / LADLE_RAISE).min(1.0);
            if self.ladle >= 1.0 {
                self.list[i].how = How::Carried { s: 0.0, v: 0.0 };
            }
        } else if on_tray < TRAY_MOST {
            self.ladle = (self.ladle - h / LADLE_LOWER).max(0.0);
            if self.ladle <= 0.0 {
                self.scoop(cup(a, LADLE_DOWN), h);
            }
        }
        if self.ladle > 0.0 {
            self.drawn[2] = 0.0;
            self.drawing = None;
        }

        // The tray's balls roll down it, each stopped by the one in front of
        // it, and the first by the breech.
        let (head, foot) = tray(a);
        let len = length(sub(foot, head));
        let way = mul(sub(foot, head), 1.0 / len);
        let sin = (head[1] - foot[1]) / len;
        self.tray.clear();
        self.tray_of.clear();
        for (i, b) in self.list.iter().enumerate() {
            if let How::Carried { s, v } = b.how
                && s >= 0.0
            {
                let k = self.tray.iter().position(|r| r.s < s).unwrap_or(self.tray.len());
                self.tray.insert(k, Rolling { s, v, r: b.r });
                self.tray_of.insert(k, i);
            }
        }
        for b in self.tray.iter_mut() {
            let acc = GRAVITY * sin * 5.0 / 7.0 - 2.0 * b.v * b.v.abs() - 0.5 * b.v;
            b.v += acc * h;
            b.s += b.v * h;
        }
        knock_along(&mut self.tray, len, 0.3);
        for (&i, r) in self.tray_of.iter().zip(&self.tray) {
            self.list[i].how = How::Carried { s: r.s, v: r.v };
        }

        // Where the carried balls are now.
        let arm = ladle_angle(self.ladle);
        let roll = cross([0.0, 1.0, 0.0], way);
        for b in self.list.iter_mut() {
            let How::Carried { s, v } = b.how else {
                continue;
            };
            let p = if s < 0.0 { cup(a, arm) } else { add(head, mul(way, s)) };
            // (A ball that has just dropped into the cup, or a carriage set
            // down somewhere new, does not count as moving.)
            let moved = sub(p, b.p);
            b.v = if length(moved) < 0.05 {
                mul(moved, 1.0 / h)
            } else {
                [0.0; 3]
            };
            b.prev = b.p;
            b.p = p;
            b.spin = if s < 0.0 { [0.0; 3] } else { mul(roll, v / b.r) };
            b.turn = spun(b.turn, b.spin, h);
        }
    }

    /// The ladle's cup is down in the funnel, a ball in it to be at `at`:
    /// the nearest ball within reach rolls into it, slowing as it is drawn
    /// in, and going along with the cup as the carriage glides round. (The
    /// balls round it can wedge it short of the cup: after a quarter second
    /// it drops in all the same.)
    fn scoop(&mut self, at: V3, h: f32) {
        let held = self
            .drawing
            .and_then(|id| self.list.iter().position(|b| b.id == id && b.loose()));
        if let Some(i) = held {
            let b = &mut self.list[i];
            b.p = add(b.p, sub(at, self.cup_was));
        }
        self.cup_was = at;
        let near = held.map(|i| (i, length(sub(self.list[i].p, at)))).or_else(|| {
            self.list
                .iter()
                .enumerate()
                .filter(|(_, b)| b.loose() && b.r == BALL)
                .map(|(i, b)| (i, length(sub(b.p, at))))
                .filter(|&(_, d)| d < LADLE_REACH)
                .min_by(|x, y| x.1.total_cmp(&y.1))
        });
        let Some((i, d)) = near else {
            self.drawn[2] = 0.0;
            self.drawing = None;
            return;
        };
        let b = &mut self.list[i];
        if d < 0.02 || self.drawn[2] > 0.25 {
            self.drawn[2] = 0.0;
            self.drawing = None;
            b.how = How::Carried { s: -1.0, v: 0.0 };
        } else {
            self.drawing = Some(b.id);
            self.drawn[2] += h;
            b.v = mul(b.v, (1.0 - h / 0.03).max(0.0));
            b.p = add(b.p, mul(sub(at, b.p), (h / 0.04).min(1.0)));
        }
    }

    /// The balls on the rails roll down to the breeches, each stopped by the
    /// one in front of it.
    fn roll_rails(&mut self, h: f32) {
        for k in 0..2 {
            let (len, sin) = (self.rail_len[k], self.rail_sin[k]);
            let rail = &mut self.rails[k];
            for b in rail.iter_mut() {
                let a = GRAVITY * sin * 5.0 / 7.0 - 2.0 * b.v * b.v.abs() - 0.5 * b.v;
                b.v += a * h;
                b.s += b.v * h;
            }
            knock_along(rail, len, 0.3);
        }
    }

    /// The balls on the run roll out through the port, down round the
    /// column and out along the chute, and drop off its end into the funnel.
    fn roll_run(&mut self, h: f32) {
        let len = helix_len();
        let sin = (RUN_TOP - RUN_LOW) / len;
        let end = run_len();
        for b in self.run.iter_mut() {
            let a = if b.s < PORT_LEN {
                GRAVITY * PORT_DROP / PORT_LEN * 5.0 / 7.0
            } else if b.s < PORT_LEN + len {
                GRAVITY * sin * 5.0 / 7.0 - 1.5 * b.v * b.v.abs()
            } else {
                // (The chute's rails hold its balls back just so much that
                // they drop off its end at the speed that keeps them circling
                // the funnel's outer part once they land.)
                GRAVITY * CHUTE_DROP / chute_len() * 5.0 / 7.0 - 0.165 * b.v * b.v.abs()
            };
            b.v += a * h;
            b.s += b.v * h;
        }
        knock_along(&mut self.run, f32::MAX, 0.7);
        while let Some(f) = self.run.first() {
            if f.s < end {
                break;
            }
            let f = self.run.remove(0);
            let (p, way) = run_place(end);
            let mut b = Ball::new(p, f.r);
            b.v = mul(way, f.v);
            self.add(b);
        }
    }

    /// The lift's places within heights `lo` to `hi`.
    fn lift_span(&self, lo: f32, hi: f32) -> std::ops::RangeInclusive<i64> {
        let n = RODS as f64;
        let m0 = ((self.turns - (hi - LIFT_LOW) as f64 / LIFT_PITCH as f64) * n).ceil() as i64;
        let m1 = ((self.turns - (lo - LIFT_LOW) as f64 / LIFT_PITCH as f64) * n).floor() as i64;
        m0..=m1
    }

    /// The lift turns by `d` turns: places come in at its foot (holding a
    /// ball if one is waiting), pass the port (where, while the globe is
    /// full, their balls are turned out onto the run), and reach the top of
    /// the riser in the globe, where their balls are pushed out.
    fn turn_lift(&mut self, d: f64) {
        if d <= 0.0 {
            return;
        }
        let n = RODS as f64;
        let before = self.turns;
        self.turns += d;
        let crossing = |at: f32| {
            let s = (at - LIFT_LOW) as f64 / LIFT_PITCH as f64;
            let m0 = ((before - s) * n).floor() as i64 + 1;
            let m1 = ((self.turns - s) * n).floor() as i64;
            m0..=m1
        };
        let (fill, port, top) = (crossing(LIFT_LOW), crossing(PORT_Y), crossing(RISER_TOP + BALL));
        for m in fill {
            // The ball waiting at the gate, if there is one; or one of those
            // that have fallen out of the way.
            let at = gate();
            let waiting = self
                .list
                .iter()
                .enumerate()
                .filter(|(_, b)| b.loose() && !through_grate(b.r))
                .map(|(i, b)| (i, length(sub(b.p, at))))
                .filter(|&(_, d)| d < 0.09)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let has = if let Some((i, _)) = waiting {
                self.list.swap_remove(i);
                true
            } else if self.sump > 0 {
                self.sump -= 1;
                true
            } else {
                false
            };
            self.lift[slot(m)] = has;
            self.through_gate[slot(m)] = waiting.is_some();
        }
        let full = self.in_globe() >= GLOBE_FULL;
        let over = self.in_globe() >= GLOBE_MOST;
        for m in port {
            if !self.lift[slot(m)] {
                continue;
            }
            let clear = self.run.len() < RUN_MAX
                && self.since_run >= RUN_GAP
                && self.run.last().is_none_or(|b| b.s > 2.0 * BALL + 0.02);
            if full && clear {
                self.lift[slot(m)] = false;
                self.since_run = 0.0;
                self.run.push(Rolling {
                    s: 0.0,
                    v: 0.6,
                    r: BALL,
                });
            } else if over {
                // Down inside the column, out of sight, to the store.
                self.lift[slot(m)] = false;
                self.sump = (self.sump + 1).min(SUMP_MOST);
            }
        }
        let capped = self.in_globe() >= GLOBE_CAP;
        for m in top {
            if !self.lift[slot(m)] {
                continue;
            }
            self.lift[slot(m)] = false;
            if capped {
                self.sump = (self.sump + 1).min(SUMP_MOST);
                continue;
            }
            // Out of the riser's top, tipped off to one side.
            let a = hash(m as u64 ^ 0x51FE) * TAU;
            let mut b = Ball::new([0.0, RISER_TOP + BALL, 0.0], BALL);
            b.v = [0.45 * a.sin(), 0.7, 0.45 * a.cos()];
            self.add(b);
        }
    }
}

/// The place in `lift` of the lift's place `m`.
pub fn slot(m: i64) -> usize {
    m.rem_euclid(LIFT_SLOTS as i64) as usize
}

/// How readily a ball is pushed: a fired one not at all, a loose one as its
/// weight (which goes as its radius cubed) allows.
fn weight(b: &Ball) -> f32 {
    if b.loose() { 1.0 / (b.r * b.r * b.r) } else { 0.0 }
}

/// Balls on a track, the furthest along first: the first stopped at `end`,
/// and each kept behind the one in front, knocking into it with `give` of
/// their closing speed given back.
fn knock_along(track: &mut [Rolling], end: f32, give: f32) {
    if let Some(f) = track.first_mut()
        && f.s > end
    {
        f.s = end;
        f.v = -0.2 * f.v.max(0.0);
    }
    for i in 1..track.len() {
        let gap = track[i - 1].s - track[i].s - (track[i - 1].r + track[i].r);
        if gap < 0.0 {
            track[i].s += gap;
            let (vf, vb) = (track[i - 1].v, track[i].v);
            if vb > vf {
                let mid = 0.5 * (vf + vb);
                let d = 0.5 * (vb - vf) * give;
                track[i - 1].v = mid + d;
                track[i].v = mid - d;
            }
        }
    }
    for b in track.iter_mut() {
        if b.s < 0.0 {
            b.s = 0.0;
            b.v = b.v.max(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ball set rolling round the funnel winds down it, many times round,
    /// drops through the throat into the trough, and comes to rest at the
    /// gate into the lift; a pellet drops through the trough's grate.
    /// The ladle's cup, down, holds its ball resting on the funnel's
    /// enamel, wherever round the rim the carriage is. With the carriage's
    /// tray emptied and balls rolling round the funnel, the ladle takes
    /// them one by one and fills the tray again; every ball on the tray is
    /// on it, between its head and its foot.
    #[test]
    fn the_ladle_fills_the_tray() {
        let mut out = Vec::new();
        for a in [-2.0f32, 0.0, 1.5] {
            let c = cup(a, LADLE_DOWN);
            touch_machine(c, BALL + 0.003, a, &mut out);
            assert!(!out.is_empty(), "the cup floats above the funnel at {a}");
            touch_machine(c, BALL - 0.003, a, &mut out);
            assert!(out.is_empty(), "the cup sinks into the funnel at {a}");
        }
        // The tray emptied, each ball loaded as it reaches the breech.
        let mut b = Balls::new();
        for _ in 0..(3.0 / STEP) as usize {
            b.step(0.0, 0.5);
            b.load_carriage();
        }
        assert_eq!(b.carried(), (0, 0));
        // Balls rolling round the outer part of the funnel, as the run sends
        // them.
        for k in 0..12 {
            let a = k as f32 * TAU / 12.0;
            let rad = 1.75 + 0.04 * (k % 6) as f32;
            let mut ball = Ball::new(on_dish(a, rad, BALL), BALL);
            let s = orbit_speed(rad);
            ball.v = [-a.cos() * s, 0.0, a.sin() * s];
            b.add(ball);
        }
        let len = tray_len();
        let (head, foot) = tray(b.carriage);
        let way = mul(sub(foot, head), 1.0 / len);
        for _ in 0..(20.0 / STEP) as usize {
            b.step(0.0, 0.5);
            for x in &b.list {
                if let How::Carried { s, .. } = x.how
                    && s >= 0.0
                {
                    assert!((0.0..=len + 1e-4).contains(&s), "a ball {s} m down the tray");
                    let off = sub(sub(x.p, head), mul(way, s));
                    assert!(length(off) < 1e-4, "a ball off the tray by {off:?}");
                }
            }
        }
        assert_eq!(b.carried(), (0, TRAY_MOST), "the tray did not fill");
        assert!(b.ladle >= 1.0, "the ladle is not up with the tray full");
    }

    #[test]
    fn a_ball_rolls_down_the_funnel() {
        let mut w = Balls::new();
        // (The carriage's tray stays full, so its ladle stays up.)
        w.list.retain(|b| !b.loose());
        w.rails = [Vec::new(), Vec::new()];
        let a = 1.0f32;
        for (r, a) in [(BALL, a), (0.045, a + PI)] {
            let mut b = Ball::new(on_dish(a, 1.8, r), r);
            b.p[1] += 0.005;
            b.v = mul([-a.cos(), 0.0, a.sin()], orbit_speed(1.8));
            w.add(b);
        }
        let (mut turned, mut was) = (0.0f32, a);
        let mut dropped = None;
        for k in 0..(40.0 / STEP) as usize {
            w.step(0.0, 0.5);
            if w.list.iter().filter(|b| b.loose()).count() < 2 && dropped.is_none() {
                dropped = Some(k as f32 * STEP);
            }
            let Some(b) = w.list.iter().find(|b| b.r == BALL && b.loose()) else {
                panic!("the ball went down the throat");
            };
            let (_, rho) = outward(b.p);
            assert!(rho < FUNNEL_RIM + 0.1, "it left the funnel at {:?}", b.p);
            if rho > FUNNEL_HOLE {
                let now = b.p[0].atan2(b.p[2]);
                turned += ((was - now + PI).rem_euclid(TAU) - PI).abs();
                was = now;
            }
        }
        let b = w.list.iter().find(|b| b.r == BALL && b.loose()).unwrap();
        println!(
            "round {:.1} times; the pellet dropped after {dropped:?} s",
            turned / TAU
        );
        assert!(turned > 3.0 * TAU, "only {:.1} times round", turned / TAU);
        assert!(dropped.is_some(), "the pellet never dropped through the grate");
        assert!(length(sub(b.p, gate())) < 0.05, "it rests at {:?}, not the gate", b.p);
        assert!(length(b.v) < 0.02);
    }

    /// Balls poured into the globe come to rest there without overlapping.
    #[test]
    fn the_globe_heap_settles() {
        let mut w = Balls::new();
        for k in 0..6 {
            let mut b = Ball::new([0.0, RISER_TOP + BALL + 0.02, 0.0], BALL);
            let a = k as f32;
            b.v = [0.4 * a.sin(), 0.5, 0.4 * a.cos()];
            w.add(b);
            for _ in 0..(0.4 / STEP) as usize {
                w.step(0.0, 0.5);
            }
        }
        for _ in 0..(3.0 / STEP) as usize {
            w.step(0.0, 0.5);
        }
        // (The balls the carriage's tray starts with stay on it.)
        let heap: Vec<&Ball> = w.list.iter().filter(|b| b.loose()).collect();
        let fastest = heap.iter().map(|b| length(b.v)).fold(0.0, f32::max);
        assert!(fastest < 0.05, "still moving at {fastest}");
        for (i, a) in heap.iter().enumerate() {
            assert!(
                length(sub(a.p, GLOBE)) < GLOBE_R,
                "a ball got out of the globe at {:?}",
                a.p
            );
            for b in &heap[i + 1..] {
                let gap = length(sub(a.p, b.p)) - a.r - b.r;
                assert!(gap > -0.01, "two balls overlap by {}", -gap);
            }
        }
    }

    /// A ball's bounce off a face sends it where it was aimed.
    #[test]
    fn a_spun_ball_bounces_to_its_aim() {
        let face = Face {
            n: [0.0, 1.0, 0.0],
            give: 0.55,
            grip: 0.5,
        };
        let at = add(KICK_HEAD, [0.2, BALL, 0.1]);
        let v = [-2.0, -11.0, 1.5];
        let toward = KICK_HEAD[0].atan2(KICK_HEAD[2]);
        let (to, spin) = aim(at, v, BALL, face, toward, 0.0);
        let (v2, _) = bounce(v, spin, BALL, face);
        // Follow it down.
        let mut p = at;
        let mut u = v2;
        let mut closest = f32::MAX;
        for _ in 0..2000 {
            u[1] -= GRAVITY * STEP;
            p = add(p, mul(u, STEP));
            closest = closest.min(length(sub(p, to)));
        }
        assert!(closest < 0.03, "it passed {closest} from where it was aimed");
    }
}
