//! The Orchestrion's machinery, worked out once a frame: every ball in it,
//! where each is going and what it struck, the tune's carriage, the bass
//! strings, the organ, the pattern barrel, the governor and the lights, and
//! the camera (camera.rs). The shader (shaders/presets/orchestrion.wgsl)
//! draws what this hands it. It keeps its own copy of the layout below:
//! change the two together (a test compares them).
//!
//! The machine plays the drums by throwing balls at them. The conductor
//! (conductor.rs) learns each drum's pattern and says when its next hit is
//! due, and a ball is fired in time to land on it: the kick's mortar on the
//! crown of the tower lobs a ball high onto the kettledrum at the front, the
//! snare's gun fires one down across to the snare, and the turret round the
//! globe on top hops pellets onto the cymbals round the crown, on the side
//! the hats sit between the speakers. A ball's flight is timed in beats of
//! the grid, not in seconds, so that it keeps time with the music as the
//! grid does and lands when the beat it was sent for comes round. What the
//! conductor has learned is pinned to the crown, which turns as a barrel
//! once every two bars: each pin passes its cannon as the cannon fires.
//!
//! What is heard is matched with what was sent. A hit that comes as a ball
//! lands (within `SLACK` of it) was played by that ball, and the instrument
//! answers once both have happened. A hit with no ball on its way was not
//! foreseen, and the instrument's own beater plays it. A ball whose hit
//! never comes lands dark.
//!
//! When the music is a file or the demo, played here, it is heard a few
//! seconds before it sounds (`Analysis::ahead`), and nothing is guessed: each
//! hit the score holds gets its ball, fired as it comes within its cannon's
//! reach, and what is heard is what the score says has sounded. The barrel's
//! pins then stand for the hits the score holds, as far as it reaches; the
//! tune's hammers play each note at the height the score heard it at, and
//! the carriage sets off for the bar of the next note before it sounds.
//!
//! The tune is played on a marimba that winds round the tower, low notes at
//! the back on the left, rising through the front to the back on the right. A
//! carriage runs round the rim of the funnel with the pitch, under the bar
//! the tune is at. Each note heard, the hammer under its bar plays at once;
//! and on the off-beat after it (half way between two beats, where no drum's
//! ball comes down) the carriage's mortar spits a ball up onto the bar, to
//! come down on it a beat or two later and ring it again. Nothing of the
//! tune is foreseen: the carriage answers what it has heard, on a beat of its
//! own.
//! The chords sound on an organ at the back, one pipe for each name of note,
//! in the order of the circle of fifths: the chord sounding lights its
//! three, which puff as it comes, and the key's tonic wears a crown.
//!
//! Every ball is steel, and moves as steel does (balls.rs). A ball bounces
//! off what it struck into the funnel round the foot of the tower, fired
//! spinning so that it does, and rolls round the funnel among the others,
//! faster as it sinks, until it drops through the throat to the lift in the
//! glass column. The lift carries it up into the globe on the crown, which
//! lets it out onto the rails down to the mortar and the gun; while the
//! globe is full, the lift turns its balls out onto the run that winds down
//! round the column and out along a chute, which drops them into the
//! funnel's edge to roll round it past the carriage. The carriage takes its
//! balls from the funnel: its ladle dips in for one that rolls by and tips
//! it onto the tray that feeds the carriage's mortar.

use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

use super::balls::{self, Ball, Balls, Face, How, PLAIN};
use super::camera::{Camera, Pose};
use super::conductor::{Conductor, Due, Heard, Hearing, PER_BEAT, SURE};
use super::driver::{DATA_LEN, Driver, PARAMS};
use crate::audio::analysis::{Analysis, BINS};
use crate::audio::harmony::Chord;

pub type V3 = [f32; 3];

pub(super) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub(super) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(super) fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub(super) fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(super) fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub(super) fn length(a: V3) -> f32 {
    dot(a, a).sqrt()
}
pub(super) fn normalize(a: V3) -> V3 {
    mul(a, 1.0 / length(a).max(1e-9))
}
pub(super) fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// An angle brought within half a turn of 0.
fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}
/// Where angle `a` (radians, 0 toward the front, turning toward the right)
/// at `r` from the axis points, on the floor.
pub(super) fn round_axis(a: f32, r: f32) -> V3 {
    [r * a.sin(), 0.0, r * a.cos()]
}
/// How far `x` gets toward `to` in `dt` seconds, easing in with time
/// constant `tau`.
pub(super) fn ease(x: f32, to: f32, dt: f32, tau: f32) -> f32 {
    x + (to - x) * (1.0 - (-dt / tau.max(1e-4)).exp())
}
/// The `i`th number of the van der Corput sequence in base `b`: 0..1, each
/// next one falling in the widest gap the ones before it left.
fn halton(mut i: u64, b: u64) -> f32 {
    let (mut f, mut r) = (1.0, 0.0);
    while i > 0 {
        f /= b as f32;
        r += f * (i % b) as f32;
        i /= b;
    }
    r
}

pub(super) fn hash(n: u64) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 32;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

// ---- The layout (orchestrion.wgsl keeps a copy) -----------------------------
//
// Meters, y up; the tower stands on the axis x = z = 0 and the audience
// looks at it from +z.

/// Gravity, meters a second a second. The machine is big but light: what
/// flies in it is quicker than a real ball would be.
pub const GRAVITY: f32 = 16.0;

/// The kettledrum at the front on the left, standing with its head up: the
/// center of the head, and its radius.
pub const KICK_HEAD: V3 = [-2.55, 1.15, 2.0];
pub const KICK_R: f32 = 0.85;
/// Where its own beater strikes the head, from the center (x and z).
pub const KICK_BEATER: [f32; 2] = [-0.5, 0.0];

/// The mortar on the crown's roof, aimed at the kettledrum: its trunnion,
/// and the length from there to the muzzle.
pub const MORTAR: V3 = [-0.66, 4.82, 0.52];
pub const MORTAR_LEN: f32 = 0.62;

pub(super) fn mortar_way() -> V3 {
    normalize([KICK_HEAD[0] - MORTAR[0], 0.0, KICK_HEAD[2] - MORTAR[2]])
}

/// The snare, on a stand to the right, its head tipped toward the gun.
pub const SNARE_HEAD: V3 = [2.75, 1.35, 1.3];
pub const SNARE_FACING: V3 = [-0.38, 0.901, 0.21];
pub const SNARE_R: f32 = 0.36;
/// The gun on the crown's roof that fires at it: its ball joint, and its
/// length.
pub const GUN: V3 = [0.74, 4.7, 0.34];
pub const GUN_LEN: f32 = 0.46;

/// The turret round the globe on top, which fires the hats' pellets: its
/// middle, and how far out its muzzle is. The cymbals stand round the crown
/// on booms.
pub const TURRET: V3 = [0.0, 5.28, 0.0];
pub const TURRET_R: f32 = 0.62;
pub const CYMBALS: usize = 6;
pub const CYMBAL_RING: f32 = 1.35;
pub const CYMBAL_R: f32 = 0.28;
pub const CYMBAL_ANGLES: [f32; CYMBALS] = [-150.0, -100.0, -10.0, 25.0, 115.0, 160.0];
pub const CYMBAL_HEIGHTS: [f32; CYMBALS] = [5.06, 5.16, 5.26, 5.26, 5.16, 5.06];

pub fn cymbal(i: usize) -> V3 {
    let mut p = round_axis(CYMBAL_ANGLES[i].to_radians(), CYMBAL_RING);
    p[1] = CYMBAL_HEIGHTS[i];
    p
}

/// How far each cymbal is tipped toward the turret, and canted round the
/// way the funnel's balls go round (the tangents of the angles): together
/// they are a pinwheel that flicks the pellets round into the swirl.
pub const CYMBAL_TIP: f32 = 0.12;
pub const CYMBAL_CANT: f32 = 0.36;

/// The way cymbal i faces.
pub fn cymbal_up(i: usize) -> V3 {
    let a = CYMBAL_ANGLES[i].to_radians();
    let out = [a.sin(), 0.0, a.cos()];
    let round = [-a.cos(), 0.0, a.sin()];
    normalize(add(sub([0.0, 1.0, 0.0], mul(out, CYMBAL_TIP)), mul(round, CYMBAL_CANT)))
}

/// The crown: a drum round the top of the column, from `CROWN_LOW` to
/// `CROWN_HIGH`, that turns as the pattern barrel.
#[cfg_attr(not(test), allow(dead_code))] // only the shader and the tests
pub const CROWN_R: f32 = 0.72;
#[cfg_attr(not(test), allow(dead_code))]
pub const CROWN_LOW: f32 = 4.1;
#[cfg_attr(not(test), allow(dead_code))]
pub const CROWN_HIGH: f32 = 4.55;
/// The glass column the lift climbs.
pub const COLUMN_R: f32 = 0.42;

/// Every ball the globe holds, the lift carries and the mortar and the gun
/// fire: its radius. The hats' pellets and the tune's balls are smaller,
/// and come from magazines in the turret and the carriage.
pub const BALL: f32 = 0.07;

/// The stage: a round dais this high and this wide.
pub const DAIS_Y: f32 = 0.12;
pub const DAIS_R: f32 = 5.6;

/// The glass globe on the crown that holds the balls the lift brings up:
/// its middle and its radius, its floor, and the riser up its middle that
/// the lift pushes them out of.
pub const GLOBE: V3 = [0.0, 5.18, 0.0];
pub const GLOBE_R: f32 = 0.44;
pub const GLOBE_FLOOR: f32 = 4.845;
pub const RISER_R: f32 = 0.1;
pub const RISER_TOP: f32 = 5.24;
/// How far out from the axis the holes low in the globe's side are, which
/// let its balls out onto the rails down to the mortar and the gun; how
/// high above the rails a ball's middle rides; and the most balls a rail
/// holds.
pub const FEED_IN: f32 = 0.21;
pub const FEED_RISE: f32 = 0.0709;
pub const RAIL_MAX: usize = 4;

/// The lift in the glass column: the height it takes a ball up from (the
/// ball's middle), how far out from the axis its balls ride, how far they
/// rise in a turn, how many rods push them round (so how many places a
/// turn has), and how many places are counted before their numbers come
/// round again.
pub const LIFT_LOW: f32 = 0.5;
pub const LIFT_R: f32 = 0.24;
pub const LIFT_PITCH: f32 = 0.3;
pub const RODS: usize = 4;
pub const LIFT_SLOTS: usize = 128;

/// The marimba: 36 bars, a semitone apart from B3 up to A#6 (the range the
/// tune's pitch is measured over), winding round the column. Bar i stands at
/// an angle round the axis and a height (of its top), reaching out from
/// `BAR_INNER` by a length that shortens as it climbs.
pub const BARS: usize = 36;
pub const BAR_FIRST: f32 = -135.0;
pub const BAR_STEP: f32 = 7.5;
pub const BAR_LOW: f32 = 1.45;
pub const BAR_RISE: f32 = 0.0629;
pub const BAR_INNER: f32 = 0.75;
pub const BAR_LONGEST: f32 = 0.78;
pub const BAR_SHORTEST: f32 = 0.45;
/// A bar's width, and its thickness.
pub const BAR_WIDTH: f32 = 0.085;
pub const BAR_THICK: f32 = 0.045;

/// The bar a note at the tune's height `pitch` (0..1) is played on.
fn bar_of(pitch: f32) -> usize {
    (pitch.clamp(0.0, 1.0) * (BARS - 1) as f32).round() as usize
}

pub fn bar_angle(i: f32) -> f32 {
    (BAR_FIRST + (i + 0.5) * BAR_STEP).to_radians()
}
pub fn bar_top(i: f32) -> f32 {
    BAR_LOW + i * BAR_RISE
}
pub fn bar_length(i: f32) -> f32 {
    mix(BAR_LONGEST, BAR_SHORTEST, i / (BARS - 1) as f32)
}

/// Where a ball of radius `r` comes down on bar `i`: on its outer part.
fn bar_landing(i: usize, r: f32) -> V3 {
    let i = i as f32;
    let mut to = round_axis(bar_angle(i), BAR_INNER + bar_length(i) * 0.7);
    to[1] = bar_top(i) + r;
    to
}

/// The funnel round the foot of the tower: a gravity well, its surface at
/// y = RIM_Y - K (1/r - 1/RIM), steeper as it narrows, from its rim down to
/// the hole in its middle.
pub const FUNNEL_RIM: f32 = 2.2;
pub const FUNNEL_RIM_Y: f32 = 1.2;
pub const FUNNEL_HOLE: f32 = 0.62;
pub const FUNNEL_HOLE_Y: f32 = 0.3;
pub const FUNNEL_K: f32 = (FUNNEL_RIM_Y - FUNNEL_HOLE_Y) / (1.0 / FUNNEL_HOLE - 1.0 / FUNNEL_RIM);

/// The funnel's rim: a brass wall this far out from the dish's edge, rising
/// this far above it.
pub const RIM_OUT: f32 = 0.035;
pub const RIM_UP: f32 = 0.07;

/// The trough round the column's foot, under the funnel's throat, that the
/// balls drop into: its floor's height at the gate into the lift, and how
/// steeply it rises from there round either way (meters a meter). It is a
/// grate that the hats' pellets drop through.
pub const TROUGH_Y: f32 = 0.18;
pub const TROUGH_SLOPE: f32 = 0.06;

pub fn funnel_y(r: f32) -> f32 {
    FUNNEL_RIM_Y - FUNNEL_K * (1.0 / r - 1.0 / FUNNEL_RIM)
}

/// The tune's carriage, which runs round the funnel's rim: how far out from
/// the axis its mortar's muzzle is, and how far above the rim.
pub const CARRIAGE_OUT: f32 = 2.1;
pub const CARRIAGE_UP: f32 = 0.3;
/// The carriage's ladle, on a cart of its own coupled to the mortar's, this
/// far round the rim from it (radians, toward where the funnel's balls come
/// round from). Its arm turns on an axle this far out from the axis and up
/// (in the plane through the axis at the ladle's cart), and is this long; it
/// is at these angles in that plane (from straight out, toward up) with its
/// cup down in the funnel, a ball in it resting on the enamel, and up over
/// the head of the tray, tipping. The tray runs from there down to the
/// mortar's breech, where the first of its balls waits (its middle: out
/// from the axis, up, and along the rim from the mortar), and holds this
/// many.
pub const LADLE_TURN: f32 = 0.22;
pub const LADLE_AXLE: [f32; 2] = [2.09, 1.34];
pub const LADLE_ARM: f32 = 0.31;
pub const LADLE_DOWN: f32 = -2.662;
pub const LADLE_UP: f32 = -5.274;
pub const TRAY_FOOT: V3 = [2.13, 1.41, 0.17];
pub const TRAY_MOST: usize = 3;

/// The run that winds round the column, from under the crown down to just
/// above the funnel: its radius, top and foot (its middle line, between its
/// two rails), how many turns it makes, the angle its foot is at (degrees),
/// and the most balls on it at once. Its rails are `RAIL_GAP` either side
/// of the middle line and `RAIL_UP` above it, `RAIL_R` thick, and a ball
/// rests on them with its middle `RUN_RISE` above the line.
pub const RUN_R: f32 = 0.6;
pub const RUN_TOP: f32 = 3.82;
pub const RUN_LOW: f32 = 1.6;
pub const RUN_TURNS: f32 = 2.25;
pub const RUN_END: f32 = 180.0;
pub const RUN_MAX: usize = 16;
#[cfg_attr(not(test), allow(dead_code))] // only the shader and the tests
pub const RAIL_GAP: f32 = 0.035;
#[cfg_attr(not(test), allow(dead_code))]
pub const RAIL_UP: f32 = 0.004;
#[cfg_attr(not(test), allow(dead_code))]
pub const RAIL_R: f32 = 0.008;
pub const RUN_RISE: f32 = 0.0737;

/// At its foot the run turns out over the funnel in a chute: seen from
/// above, a bend outward (of radius `CHUTE_BENDS[0]`), straight on out, and
/// a bend back round (of radius `CHUTE_BENDS[1]`) into the way the funnel's
/// balls go round, ending `CHUTE_REACH` out from the axis. It falls
/// `CHUTE_DROP` along its length, ending clear above the balls rolling
/// round beneath it, and its balls drop off its end into the funnel's outer
/// part rolling round, so that they circle past the carriage, whose ladle
/// scoops them, before they wind down to the throat.
pub const CHUTE_BENDS: [f32; 2] = [0.3, 0.35];
pub const CHUTE_REACH: f32 = 1.93;
pub const CHUTE_DROP: f32 = 0.295;

/// Where a ball's middle is `u` (0..1) of the way down the run.
pub fn run_at(u: f32) -> V3 {
    let a = (RUN_END + RUN_TURNS * 360.0 * (1.0 - u)).to_radians();
    [RUN_R * a.sin(), mix(RUN_TOP, RUN_LOW, u) + RUN_RISE, RUN_R * a.cos()]
}

/// The organ at the back of the stage: its pipes stand on an arc of radius
/// `ORGAN_R`, the first (on the left, from the front) at `ORGAN_FIRST`
/// degrees round the tower, each next `ORGAN_STEP` further. Pipe k sounds
/// the pitch class 3 + 7k: they run round the circle of fifths, E flat to
/// G sharp, so that the notes of a key stand side by side.
pub const PIPES: usize = 12;
pub const ORGAN_R: f32 = 4.1;
#[cfg_attr(not(test), allow(dead_code))]
pub const ORGAN_FIRST: f32 = 210.0;
#[cfg_attr(not(test), allow(dead_code))]
pub const ORGAN_STEP: f32 = -5.454_545;

/// The pipe that sounds pitch class `pc`.
pub fn pipe_of(pc: u8) -> usize {
    (7 * (pc as usize + 9)) % 12
}

/// The bass strings, along the front of the stage from the nut on the left
/// to the bridge on the right; string s at a height and a depth.
pub const STRINGS: usize = 4;
pub const NUT_X: f32 = -3.3;
pub const BRIDGE_X: f32 = 3.3;
/// The open notes of the strings, as pitch classes (E, A, D and G), lowest
/// at the front.
const OPEN: [u8; STRINGS] = [4, 9, 2, 7];

/// The radius of each voice's balls: the kick's, the snare's, the hats'
/// pellets and the tune's.
pub const BALL_R: [f32; 4] = [BALL, BALL, 0.045, BALL];

/// Slots round the pattern barrel: two bars of the conductor's.
pub const SLOTS: usize = 96;

// ---- What the shader gets -----------------------------------------------------

/// The most balls the shader is told of, and of them, the most in flight.
pub const MAX_BALLS: usize = 192;
pub const MAX_FLIGHTS: usize = 48;
/// How fast a tune ball is to be falling, at the least, as it comes down on
/// its bar (meters a second).
const TUNE_FALL: f32 = 1.2;
/// Where things are in the table, in texels. Each ball has three: where it
/// is and its radius; its velocity, and its voice and light; and how far it
/// has turned (a quaternion). They come in four runs: those in flight, the
/// rest in the air, those in the funnel and those in the globe (`uDrive[9]`
/// says how many of each). Then for each ball in flight, the arc it flies
/// along: from where it set out and how high the arc rises above the
/// straight way, to where it is going and how far along it is. Then where
/// each of the last four strikes fell on the kick drum and on the snare,
/// and each cymbal's and bar's last strike.
pub const ARC_AT: usize = 3 * MAX_BALLS;
pub const KICK_AT: usize = ARC_AT + 2 * MAX_FLIGHTS;
pub const SNARE_AT: usize = KICK_AT + 4;
pub const CYMBAL_AT: usize = SNARE_AT + 4;
pub const BAR_AT: usize = CYMBAL_AT + CYMBALS;
/// Then the camera of the frame before (where it stood and the tangent of
/// half its field of view; what it looked at and how far it was turned),
/// which the shader follows what it kept along; how far off the middle of
/// each pixel this frame's rays pass, in pixels, nothing (0), and the
/// carriage's angle the frame before; and the lens: where it is focused
/// and its aperture, and how fast the lift turns (turns a second), which the
/// shader follows the lift's balls by.
pub const CAMERA_AT: usize = BAR_AT + BARS;
/// Then the pattern pinned to the barrel: for each slot, how likely each
/// voice is to hit in it. Each organ pipe: its light, and seconds since it
/// puffed. Each ball on the run: how far along it is (meters, from the
/// lift), its radius, how fast it is going, and 1. Each ball on the rails
/// to the mortar and the gun (`RAIL_MAX` places for each): how far along
/// it is (0 at the globe, 1 at the breech), its radius, how fast it goes
/// (rails a second), and 1.
/// For each of the lift's places, four to a texel: 0 if it holds no ball,
/// 1 if its ball came in through the gate, 2 if up from the store. And
/// six texels of this and that (see `pack`).
pub const PATTERN_AT: usize = CAMERA_AT + 4;
pub const ORGAN_AT: usize = PATTERN_AT + SLOTS;
pub const RUN_AT: usize = ORGAN_AT + PIPES;
pub const RAIL_AT: usize = RUN_AT + RUN_MAX;
pub const LIFT_AT: usize = RAIL_AT + 2 * RAIL_MAX;
pub const MISC_AT: usize = LIFT_AT + LIFT_SLOTS / 4;

/// How near a hit must come to a ball's landing to be the one it played,
/// in seconds.
const SLACK: f32 = 0.07;

/// How near the analyser must come to hearing a hit, as a share of what
/// makes it one, for a ball due on it to play it; and how near the
/// ball's landing that must be, in seconds. (The analyser misses many hits
/// it comes this near to; and it comes this near where nothing was played
/// seldom enough, against a ball sent where the pattern foretold a hit.)
const NEARLY: f32 = 0.8;
const NEARLY_WITHIN: f32 = 0.06;

/// The bands of the spectrum the snare's and the hats' places between the
/// speakers are read from: 1 to 5 kHz, and 6 kHz up (the texture's bins run
/// from 30 Hz to 16 kHz on a log scale).
const SNARE_BAND: (usize, usize) = (286, 417);
const HATS_BAND: (usize, usize) = (432, BINS);

/// A note heard that the carriage is to spit a ball for on the next
/// off-beat: how hard it was, the bar its hammer played, and whether it has
/// waited an off-beat already for want of a ball.
#[derive(Clone, Copy)]
struct Pending {
    hit: f32,
    bar: usize,
    waited: bool,
}

/// A ball to send flying: whose it is; where it flies from and to, what it
/// strikes there and that thing's face, and the angle round the axis it is
/// to bounce on into the funnel from; the beats it is fired on and is to
/// strike on; how sure the machine is of its hit, and how hard it foresees
/// it.
struct Shot {
    voice: usize,
    from: V3,
    to: V3,
    target: usize,
    face: Face,
    toward: f32,
    launch: f64,
    land: f64,
    sure: f32,
    hit: f32,
    /// The frame of the tap its hit sounds at, when the score holds it.
    sounds_at: Option<u64>,
}

/// The strikes an instrument has taken: seconds since each of the last four,
/// newest first; how hard each was (less than 0 if its beater played it, not
/// a ball); and where each fell.
#[derive(Clone, Copy)]
struct Strikes {
    ages: [f32; 4],
    hits: [f32; 4],
    at: [V3; 4],
}

impl Strikes {
    fn new() -> Self {
        Self {
            ages: [10.0; 4],
            hits: [0.0; 4],
            at: [[0.0; 3]; 4],
        }
    }
    fn strike(&mut self, hit: f32, at: V3, beater: bool) {
        self.ages.rotate_right(1);
        self.hits.rotate_right(1);
        self.at.rotate_right(1);
        self.ages[0] = 0.0;
        self.hits[0] = if beater { -hit.max(0.05) } else { hit.max(0.05) };
        self.at[0] = at;
    }
    fn tick(&mut self, dt: f32) {
        for a in &mut self.ages {
            *a = (*a + dt).min(10.0);
        }
    }
}

/// How brightly ball `b` glows in its voice's color, at `beats` of the grid.
fn glow(b: &Ball, beats: f64) -> f32 {
    match b.how {
        How::Flight { launch, land, .. } => {
            // Brighter as it nears what it is to strike, the brighter for a
            // hit the machine is sure of and foresees loud.
            let s = (((beats - launch) / (land - launch).max(1e-6)) as f32).clamp(0.0, 1.0);
            (0.2 + 0.9 * s * s * s) * (0.6 + 0.4 * b.sure) * (0.75 + 0.25 * b.hit)
        }
        How::Loose if b.voice == PLAIN => 0.0,
        How::Loose if b.struck => b.flash,
        // Landed, and nothing came: it goes out.
        How::Loose if b.landed => 1.1 * (-b.since / 0.07).exp(),
        How::Loose | How::Carried { .. } => 0.0,
    }
}

/// Which run of the table ball `b` goes in: in flight, in the air (or on
/// the carriage), in the funnel, or in the globe.
fn group(b: &Ball) -> u8 {
    match b.how {
        How::Flight { .. } => return 0,
        How::Carried { .. } => return 1,
        How::Loose => {}
    }
    let rho = b.p[0].hypot(b.p[2]);
    if length(sub(b.p, GLOBE)) < GLOBE_R + 0.02 {
        3
    } else if rho < FUNNEL_RIM + 0.1 && b.p[1] < FUNNEL_RIM_Y + 0.3 && b.p[1] > FUNNEL_HOLE_Y - 0.3 {
        2
    } else {
        1
    }
}

/// Where a sound in `band` of the spectrum sits between the speakers, -1
/// (left) to 1 (right), weighted toward the loudest of it; none for a mono
/// source.
fn pan_of(a: &Analysis, band: (usize, usize)) -> Option<f32> {
    if a.stereo < 0.5 {
        return None;
    }
    let (mut sum, mut weight) = (0.0, 0.0);
    for i in band.0..band.1 {
        let w = (a.tex[BINS * 3 + i] as f32 / 255.0).powi(4);
        sum += w * (a.tex[BINS * 5 + i] as f32 / 255.0 * 2.0 - 1.0);
        weight += w;
    }
    (weight > 1e-4).then(|| (sum / weight).clamp(-1.0, 1.0))
}

/// How far a camera at `at` is from the machine: from the nearest of
/// the cylinders and the boxes its parts stand in.
pub(super) fn clearance(at: V3) -> f32 {
    let cylinder = |x: f32, z: f32, r: f32, top: f32| {
        let out = ((at[0] - x).powi(2) + (at[2] - z).powi(2)).sqrt() - r;
        out.max(0.0).hypot((at[1] - top).max(0.0))
    };
    let gap = |lo: f32, hi: f32, x: f32| (lo - x).max(x - hi).max(0.0);
    let bass = length([
        gap(NUT_X - 0.5, BRIDGE_X + 0.4, at[0]),
        gap(0.0, 1.0, at[1]),
        gap(3.6, 4.4, at[2]),
    ]);
    // The organ: an arc of pipes behind the tower, up to 3.6 high.
    let r = (at[0] * at[0] + at[2] * at[2]).sqrt();
    let a = at[0].atan2(at[2]).to_degrees().rem_euclid(360.0);
    let last = ORGAN_FIRST + ORGAN_STEP * (PIPES - 1) as f32;
    let organ = if (last - 4.0..=ORGAN_FIRST + 4.0).contains(&a) {
        ((r - ORGAN_R).abs() - 0.35).max(0.0).hypot((at[1] - 3.6).max(0.0))
    } else {
        f32::MAX
    };
    [
        cylinder(0.0, 0.0, CYMBAL_RING + CYMBAL_R + 0.1, 6.4),
        cylinder(0.0, 0.0, FUNNEL_RIM + 0.1, FUNNEL_RIM_Y + 0.25),
        cylinder(KICK_HEAD[0], KICK_HEAD[2], KICK_R + 0.3, KICK_HEAD[1] + 0.45),
        cylinder(SNARE_HEAD[0], SNARE_HEAD[2], 0.75, SNARE_HEAD[1] + 0.55),
        bass,
        organ,
    ]
    .into_iter()
    .fold(f32::MAX, f32::min)
}

pub struct Machine {
    /// With `BUTTERCANDY_HITS=<file>`, what the machine is told each frame
    /// is written there, a line a frame: a recording of real music, to
    /// measure the conductor on (see `foresight_on_recordings`, in the
    /// conductor's tests).
    trace: Option<std::io::BufWriter<std::fs::File>>,
    conductor: Conductor,
    heard: Vec<Heard>,
    due: Vec<Due>,
    /// When the music is known ahead (`Analysis::ahead`): the stream the
    /// score is of; for each voice, the last of its hits in the score a ball
    /// was sent for (or let go, as coming too soon) and the last that has
    /// sounded, as frames of the tap; the tune's height at each hit heard
    /// this frame; and the slots of the drums' hits the score holds, and
    /// the slots it covers.
    score: Option<u64>,
    asked: [u64; 4],
    told: [u64; 4],
    heard_pitch: Vec<f32>,
    known: [Vec<i64>; 3],
    known_span: Option<(i64, i64)>,
    balls: Balls,
    kick: Strikes,
    snare: Strikes,
    /// Each cymbal's last strike: seconds since, and how hard. Each bar's:
    /// seconds since, how hard, and 1 if its hammer struck it.
    cymbals: [[f32; 2]; CYMBALS],
    bars: [[f32; 3]; BARS],
    /// Where along the marimba the carriage on the funnel's rim is, in
    /// bars, and how fast it is going (it follows the tune); and the bar the
    /// tune is at.
    tune: f32,
    tune_v: f32,
    pitch_bar: usize,
    /// A note heard that the carriage is to spit a ball for on the next
    /// off-beat; and the slots of the off-beats it has spat on lately, which
    /// the pins on the barrel's tune track stand for.
    pending: Option<Pending>,
    spat: VecDeque<i64>,
    /// The cannons: seconds since each last fired (the mortar, the gun, the
    /// turret and the carriage), the mortar's elevation and the turret's
    /// heading, both eased toward the next shot.
    fired: [f32; 4],
    elevation: f32,
    heading: f32,
    heading_to: f32,
    elevation_to: f32,
    /// Where the hats and the snare have sat between the speakers lately,
    /// -1 (left) to 1 (right).
    hats_pan: f32,
    snare_pan: f32,
    /// The bass: the string being played and where along it the finger
    /// stops it (both eased), how hard it rings, seconds since the bass note
    /// changed, and the note.
    string: f32,
    clamp: f32,
    ring: f32,
    plucked: f32,
    bass_note: Option<u8>,
    /// How fast the lift turns, in turns a beat (eased: it stops while the
    /// music does).
    lift_speed: f32,
    /// The organ: each pipe's light (eased) and seconds since it last
    /// puffed; the chord last lit; where the key's crown stands along the
    /// pipes (eased), and how sure the key is (eased).
    pipes: [[f32; 2]; PIPES],
    chord: Option<Chord>,
    crown: f32,
    crown_sure: f32,
    /// The pattern barrel's turn (radians), and how far it lags the beat
    /// after the grid has jumped; the governor's turn, how fast it turns
    /// (radians a second), and how far its balls have flown out, 0..1.
    barrel: f32,
    barrel_lag: f32,
    governor: f32,
    governor_speed: f32,
    governor_lift: f32,
    /// How much each voice has been playing lately, for its follow spot:
    /// the kick, the snare, the hats, the bass and the tune.
    spots: [f32; 5],
    camera: Camera,
    /// The camera the frame before, where the carriage and its ladle's arm
    /// were then, and frames drawn so far.
    before: Pose,
    carriage_was: f32,
    ladle_was: f32,
    frames: u64,
    /// The grid's beats and the beat's length in seconds, this frame; seconds
    /// since the machine began; balls fired so far.
    beats: f64,
    period: f32,
    clock: f64,
    shots: u64,
    table: Vec<f32>,
    fresh: bool,
    /// How many balls of each run of the table it holds (see `ARC_AT`).
    groups: [usize; 4],
    /// Every landing so far, the second it happened and the voice, how many
    /// balls of each voice an instrument answered, and how many played what
    /// the analyser nearly heard. For the tests.
    #[cfg(test)]
    landings: Vec<(f64, usize)>,
    #[cfg(test)]
    answered: [usize; 4],
    #[cfg(test)]
    nearly_played: [usize; 4],
    #[cfg(test)]
    beaten: [usize; 4],
    /// How often the mortar and the gun had nothing to fire; and how often
    /// the carriage had no ball to spit for a note, once (and the note
    /// waited) and again (and it got none). For the tests.
    #[cfg(test)]
    empty: [usize; 2],
    #[cfg(test)]
    dry: [usize; 2],
}

impl Default for Machine {
    fn default() -> Self {
        Self::new()
    }
}

impl Machine {
    pub fn new() -> Self {
        let camera = Camera::new();
        let before = camera.pose();
        Self {
            trace: std::env::var_os("BUTTERCANDY_HITS")
                .and_then(|p| std::fs::File::create(p).ok())
                .map(std::io::BufWriter::new),
            conductor: Conductor::new(),
            heard: Vec::new(),
            due: Vec::new(),
            score: None,
            asked: [0; 4],
            told: [0; 4],
            heard_pitch: Vec::new(),
            known: Default::default(),
            known_span: None,
            balls: Balls::new(),
            kick: Strikes::new(),
            snare: Strikes::new(),
            cymbals: [[10.0, 0.0]; CYMBALS],
            bars: [[10.0, 0.0, 0.0]; BARS],
            tune: 17.5,
            tune_v: 0.0,
            pitch_bar: 17,
            pending: None,
            spat: VecDeque::new(),
            fired: [10.0; 4],
            elevation: 0.95,
            heading: 0.0,
            heading_to: 0.0,
            elevation_to: 0.95,
            hats_pan: 0.0,
            snare_pan: 0.0,
            string: 0.0,
            clamp: 0.0,
            ring: 0.0,
            plucked: 10.0,
            bass_note: None,
            lift_speed: 0.0,
            pipes: [[0.0, 10.0]; PIPES],
            chord: None,
            crown: 3.0,
            crown_sure: 0.0,
            barrel: 0.0,
            barrel_lag: 0.0,
            governor: 0.0,
            governor_speed: 0.0,
            governor_lift: 0.0,
            spots: [0.0; 5],
            camera,
            before,
            carriage_was: 0.0,
            ladle_was: LADLE_UP,
            frames: 0,
            beats: 0.0,
            period: 0.5,
            clock: 0.0,
            shots: 0,
            table: vec![0.0; DATA_LEN],
            fresh: true,
            groups: [0; 4],
            #[cfg(test)]
            landings: Vec::new(),
            #[cfg(test)]
            answered: [0; 4],
            #[cfg(test)]
            nearly_played: [0; 4],
            #[cfg(test)]
            beaten: [0; 4],
            #[cfg(test)]
            empty: [0; 2],
            #[cfg(test)]
            dry: [0; 2],
        }
    }

    /// How many beats ahead each drum fires: the whole or half beat that
    /// makes its flight closest to the time it looks best at.
    fn lead(&self, voice: usize) -> f64 {
        let (best, steps): (f32, &[f64]) = match voice {
            0 => (0.95, &[1.0, 1.5, 2.0, 2.5, 3.0]),
            1 => (0.45, &[0.5, 0.75, 1.0, 1.5]),
            _ => (0.4, &[0.5, 0.75, 1.0]),
        };
        let period = self.period as f64;
        steps
            .iter()
            .copied()
            .min_by(|a, b| ((a * period - best as f64).abs()).total_cmp(&(b * period - best as f64).abs()))
            .unwrap_or(1.0)
    }

    /// The mortar's muzzle at an elevation (radians above level, toward the
    /// front).
    fn muzzle(elevation: f32) -> V3 {
        let way = mortar_way();
        add(
            MORTAR,
            add(
                mul(way, MORTAR_LEN * elevation.cos()),
                [0.0, MORTAR_LEN * elevation.sin(), 0.0],
            ),
        )
    }

    fn turret_muzzle(heading: f32) -> V3 {
        add(TURRET, [TURRET_R * heading.sin(), 0.04, TURRET_R * heading.cos()])
    }

    /// The carriage's muzzle, at angle `a` round the funnel's rim.
    fn carriage_muzzle(a: f32) -> V3 {
        let mut p = round_axis(a, CARRIAGE_OUT);
        p[1] = FUNNEL_RIM_Y + CARRIAGE_UP;
        p
    }

    /// The cymbal the hats' hit in `slot` goes to: they take their places
    /// in the beat in turn (so a run of sixteenths sweeps round the ring),
    /// from among the cymbals on the side the hats sit between the speakers.
    fn cymbal_for(&self, slot: i64) -> usize {
        let pan = self.hats_pan;
        let spread = 1.2 - 0.8 * pan.abs();
        let mut near = [0usize; CYMBALS];
        let mut n = 0;
        for (i, a) in CYMBAL_ANGLES.iter().enumerate() {
            if (a.to_radians().sin() - pan).abs() < spread {
                near[n] = i;
                n += 1;
            }
        }
        if n == 0 {
            return (0..CYMBALS)
                .min_by(|&a, &b| {
                    let off = |i: usize| (CYMBAL_ANGLES[i].to_radians().sin() - pan).abs();
                    off(a).total_cmp(&off(b))
                })
                .unwrap_or(0);
        }
        near[(slot / 3).rem_euclid(n as i64) as usize]
    }

    /// Where the rails' balls wait at the breeches of the mortar and the gun
    /// (their middles), as the two are aimed now.
    fn breeches(&self) -> [V3; 2] {
        let way = mortar_way();
        let el = self.elevation;
        let dir = [way[0] * el.cos(), el.sin(), way[2] * el.cos()];
        let mortar = add(sub(MORTAR, mul(dir, 0.2)), [0.0, FEED_RISE, 0.0]);
        let gun = add(sub(GUN, mul(self.gun_dir(), 0.14)), [0.0, FEED_RISE, 0.0]);
        [mortar, gun]
    }

    /// The way the gun points: at the snare, across its head toward the side
    /// the snare sits between the speakers.
    fn gun_dir(&self) -> V3 {
        let n = normalize(SNARE_FACING);
        let across = normalize(sub([1.0, 0.0, 0.0], mul(n, n[0])));
        normalize(sub(add(SNARE_HEAD, mul(across, 0.45 * SNARE_R * self.snare_pan)), GUN))
    }

    /// How many balls are in flight.
    fn flying(&self) -> usize {
        self.balls
            .list
            .iter()
            .filter(|b| matches!(b.how, How::Flight { .. }))
            .count()
    }

    /// Fire a ball to play `due` for drum `voice`, if there is time, room
    /// and a ball to fire; `sounds_at` is the frame of the tap the hit
    /// sounds at, when the score holds it.
    fn fire(&mut self, voice: usize, due: &Due, sounds_at: Option<u64>) {
        let lead = self.lead(voice);
        let flight = due.beat - self.beats;
        if self.flying() >= MAX_FLIGHTS || flight < 0.4 * lead {
            return;
        }
        // The mortar and the gun fire what the globe has let down to them.
        if voice < 2 && !self.balls.load(voice) {
            #[cfg(test)]
            {
                self.empty[voice] += 1;
            }
            return;
        }
        let span = flight as f32 * self.period;
        let seed = due.slot as u64 * 4 + voice as u64;
        let r = BALL_R[voice];
        let up = [0.0, 1.0, 0.0];
        // Where it flies from and to, what it strikes there (and that
        // thing's face), and the angle round the axis it is to bounce on
        // into the funnel from (with the turns off it to try, in the way
        // the funnel's balls go round).
        let (from, to, target, face, toward): (V3, V3, usize, Face, f32) = match voice {
            0 => {
                // Somewhere on the drum's head, not quite at its middle.
                let a = hash(seed) * TAU;
                let d = (0.12 + 0.28 * hash(seed ^ 77).sqrt()) * KICK_R;
                let to = add(KICK_HEAD, [d * a.sin(), r, d * a.cos()]);
                // Aim the mortar along the flight, from where its muzzle
                // will be when so aimed.
                let mut elevation = self.elevation;
                let mut from = Self::muzzle(elevation);
                for _ in 0..2 {
                    let v = sub(to, from);
                    let up = v[1] / span + 0.5 * GRAVITY * span;
                    let level = (v[0] * v[0] + v[2] * v[2]).sqrt() / span;
                    elevation = up.atan2(level).clamp(0.3, 1.35);
                    from = Self::muzzle(elevation);
                }
                self.elevation_to = elevation;
                self.fired[0] = 0.0;
                let face = Face {
                    n: up,
                    give: 0.55,
                    grip: 0.5,
                };
                (from, to, 0, face, KICK_HEAD[0].atan2(KICK_HEAD[2]))
            }
            1 => {
                // On the head, toward the side the snare sits between the
                // speakers.
                let n = normalize(SNARE_FACING);
                let across = normalize(sub([1.0, 0.0, 0.0], mul(n, n[0])));
                let other = cross(n, across);
                let a = hash(seed) * TAU;
                let d = 0.25 * SNARE_R * hash(seed ^ 77).sqrt();
                let lean = 0.45 * SNARE_R * self.snare_pan;
                let on = add(
                    SNARE_HEAD,
                    add(mul(across, lean + d * a.cos()), mul(other, d * a.sin())),
                );
                self.fired[1] = 0.0;
                let face = Face {
                    n,
                    give: 0.6,
                    grip: 0.5,
                };
                let from = add(GUN, mul(self.gun_dir(), GUN_LEN));
                (from, add(on, mul(n, r)), 0, face, SNARE_HEAD[0].atan2(SNARE_HEAD[2]))
            }
            _ => {
                let i = self.cymbal_for(due.slot);
                let c = cymbal(i);
                let heading = CYMBAL_ANGLES[i].to_radians();
                self.heading_to = heading;
                self.fired[2] = 0.0;
                let n = cymbal_up(i);
                let inward = normalize(sub([0.0, c[1], 0.0], c));
                let toward = normalize(sub(inward, mul(n, dot(inward, n))));
                let to = add(add(c, mul(toward, 0.4 * CYMBAL_R)), mul(n, r));
                let face = Face {
                    n,
                    give: 0.5,
                    grip: 0.55,
                };
                (Self::turret_muzzle(heading), to, i, face, heading)
            }
        };
        self.throw(Shot {
            voice,
            from,
            to,
            target,
            face,
            toward,
            launch: self.beats,
            land: due.beat,
            sure: ((due.chance - SURE[voice]) / (1.0 - SURE[voice])).clamp(0.0, 1.0),
            hit: due.hit.clamp(0.0, 1.0),
            sounds_at,
        });
    }

    /// The carriage spits a ball from its mortar up onto `bar`, on the
    /// off-beat `launch`, to come down on it a beat later and ring it as
    /// hard as the note it answers (`hit`): whether it had a ball to spit.
    fn spit(&mut self, launch: f64, hit: f32, bar: usize) -> bool {
        if self.flying() >= MAX_FLIGHTS || !self.balls.load_carriage() {
            return false;
        }
        let i = bar;
        self.fired[3] = ((self.beats - launch) as f32 * self.period).max(0.0);
        // A beat in the air; or, if in a beat it could not rise to its bar
        // and be falling onto it (a high bar, a quick tempo), as many more
        // whole beats as it needs.
        let from = Self::carriage_muzzle(bar_angle(self.tune));
        let to = bar_landing(i, BALL);
        let rise = (to[1] - from[1]).max(0.0);
        let need = (TUNE_FALL + (TUNE_FALL * TUNE_FALL + 2.0 * GRAVITY * rise).sqrt()) / GRAVITY;
        let beats = (need / self.period).ceil().max(1.0) as f64;
        let k = self.throw(Shot {
            voice: 3,
            from,
            to,
            target: i,
            face: Face {
                n: [0.0, 1.0, 0.0],
                give: 0.45,
                grip: 0.55,
            },
            toward: bar_angle(i as f32),
            launch,
            land: launch + beats,
            sure: 1.0,
            hit: hit.clamp(0.0, 1.0),
            sounds_at: None,
        });
        // It plays the note it answers as it lands.
        self.balls.list[k].played = hit.max(0.05);
        true
    }

    /// Send a ball flying as `shot` says: its place in the list.
    fn throw(&mut self, shot: Shot) -> usize {
        let Shot {
            voice,
            from,
            to,
            target,
            face,
            toward,
            launch,
            land,
            sure,
            hit,
            sounds_at,
        } = shot;
        let span = ((land - launch) as f32 * self.period).max(1e-3);
        let r = BALL_R[voice];
        // Where in the funnel it is to come down after it strikes, and the
        // spin that sends it there.
        let (_, v, _) = balls::arc(from, to, launch, land, span, land, self.period);
        let (aim, spin) = balls::aim(to, v, r, face, toward, self.balls.carriage);
        let mut b = Ball::new(from, r);
        b.how = How::Flight {
            from,
            to,
            launch,
            land,
            span,
        };
        b.face = face;
        b.aim = aim;
        b.toward = toward;
        b.spin = spin;
        b.voice = voice;
        b.target = target;
        b.sure = sure;
        b.hit = hit;
        b.sounds_at = sounds_at;
        self.balls.add(b);
        self.shots += 1;
        self.balls.list.len() - 1
    }

    /// The instrument a ball of `voice` was sent to answers, struck at `at`.
    fn strike(&mut self, voice: usize, target: usize, hit: f32, at: V3, beater: bool) {
        match voice {
            0 => self.kick.strike(hit, at, beater),
            1 => self.snare.strike(hit, at, beater),
            2 => self.cymbals[target] = [0.0, hit],
            _ => self.bars[target] = [0.0, hit, 0.0],
        }
    }

    /// A hit heard: the ball that played it, or else the beater. A ball still
    /// on its way is matched by the beat it is due on; one that has landed
    /// by how long ago it did.
    fn hear(&mut self, h: Heard) {
        // A note of the tune: the hammer under its bar plays it, and the
        // carriage is to spit a ball onto the bar on the next off-beat.
        if h.voice == 3 {
            let bar = self.pitch_bar;
            self.bars[bar] = [0.0, h.hit, 1.0];
            let hit = self.pending.map_or(h.hit, |p| p.hit.max(h.hit));
            self.pending = Some(Pending {
                hit,
                bar,
                waited: false,
            });
            #[cfg(test)]
            {
                self.beaten[3] += 1;
            }
            return;
        }
        let period = self.period as f64;
        let slack = SLACK as f64 / period;
        let best = self
            .balls
            .list
            .iter()
            .enumerate()
            .filter(|(_, b)| b.voice == h.voice && (b.played == 0.0 || b.nearly))
            .filter_map(|(i, b)| match b.how {
                How::Flight { land, .. } => Some((i, (land - h.beat).abs())),
                How::Loose if b.landed => Some((i, (b.since - h.age).abs() as f64 / period)),
                How::Loose | How::Carried { .. } => None,
            })
            .filter(|&(_, off)| off <= slack)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = best {
            let b = &mut self.balls.list[i];
            b.played = h.hit.max(0.05);
            b.nearly = false;
            if b.struck {
                // It has struck already, for what the analyser nearly heard:
                // it shines as for the hit.
                b.flash = b.flash.max(1.0 + 5.0 * b.played);
            } else if b.landed {
                self.answer(i);
            }
            return;
        }
        // Not foreseen: the beater plays it.
        #[cfg(test)]
        {
            self.beaten[h.voice] += 1;
        }
        match h.voice {
            0 => {
                let at = add(KICK_HEAD, [KICK_BEATER[0], 0.0, KICK_BEATER[1]]);
                self.kick.strike(h.hit, at, true);
            }
            1 => self.snare.strike(h.hit, SNARE_HEAD, true),
            _ => {
                // The cymbal the beat's place gives it, as a pellet would have.
                let i = self.cymbal_for((h.beat * PER_BEAT).round() as i64);
                self.cymbals[i] = [0.0, h.hit];
            }
        }
    }

    /// The analyser came near hearing a hit of `voice` (as near as `near` of
    /// what makes one): a ball due on it then plays it, softly, as though it
    /// had been heard. (Nothing else does: a beater plays only what is
    /// heard.)
    fn nearly(&mut self, voice: usize, near: f32) {
        let period = self.period as f64;
        let within = NEARLY_WITHIN as f64 / period;
        let now = self.beats;
        let best = self
            .balls
            .list
            .iter()
            .enumerate()
            .filter(|(_, b)| b.voice == voice && b.played == 0.0)
            .filter_map(|(i, b)| match b.how {
                How::Flight { land, .. } => Some((i, (land - now).abs())),
                How::Loose if b.landed => Some((i, b.since as f64 / period)),
                How::Loose | How::Carried { .. } => None,
            })
            .filter(|&(_, off)| off <= within)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = best {
            let b = &mut self.balls.list[i];
            b.played = (0.4 * near.min(1.5)).max(0.05);
            b.nearly = true;
            #[cfg(test)]
            {
                self.nearly_played[voice] += 1;
            }
            if b.landed {
                self.answer(i);
            }
        }
    }

    /// Ball `i` has landed and its hit has come: the instrument answers,
    /// where the ball touched it.
    fn answer(&mut self, i: usize) {
        let b = &mut self.balls.list[i];
        if b.struck {
            return;
        }
        b.struck = true;
        b.flash = 1.0 + 5.0 * b.played;
        let (voice, target, hit, at) = (b.voice, b.target, b.played, b.at);
        self.strike(voice, target, hit, at, false);
        #[cfg(test)]
        {
            self.answered[voice] += 1;
        }
    }

    /// Ball `i` has come down on what it was sent to strike (and bounced off
    /// it): if its hit has come, the instrument answers.
    fn land(&mut self, i: usize) {
        #[cfg(test)]
        self.landings.push((self.clock, self.balls.list[i].voice));
        if self.balls.list[i].played > 0.0 {
            self.answer(i);
        }
    }

    /// The organ: the chord sounding lights its pipes (the root brightest)
    /// while it is plainly a chord of the tune, and puffs them as it comes;
    /// the key's tonic is crowned.
    fn play_organ(&mut self, a: &Analysis, dt: f32) {
        let h = &a.chords;
        let gate = smoothstep(0.2, 0.45, h.sure) * smoothstep(0.03, 0.12, a.melody) * (1.0 - a.idle);
        let c = h.chord;
        let tones = [
            c.root % 12,
            (c.root + if c.minor { 3 } else { 4 }) % 12,
            (c.root + 7) % 12,
        ];
        for pc in 0..12u8 {
            let role = if pc == tones[0] {
                1.0
            } else if tones[1..].contains(&pc) {
                0.65
            } else {
                0.0
            };
            let p = &mut self.pipes[pipe_of(pc)];
            let to = role * gate;
            p[0] = ease(p[0], to, dt, if to > p[0] { 0.12 } else { 0.5 });
            p[1] = (p[1] + dt).min(10.0);
        }
        if gate > 0.3 && self.chord != Some(c) {
            for t in tones {
                self.pipes[pipe_of(t)][1] = 0.0;
            }
            self.chord = Some(c);
        }
        if h.key_sure > 0.3 {
            self.crown = ease(self.crown, pipe_of(h.key.root) as f32, dt, 0.8);
        }
        let sure = smoothstep(0.25, 0.5, h.key_sure) * (1.0 - a.idle);
        self.crown_sure = ease(self.crown_sure, sure, dt, 1.0);
    }

    fn pack(&mut self) {
        // (The tune's pins pass its finger on the off-beats it spits on.)
        let leads = [self.lead(0) as f32, self.lead(1) as f32, self.lead(2) as f32, 0.0];
        let now = self.camera.pose();
        let t = &mut self.table;
        t.fill(0.0);
        // The balls, in their runs: in flight, the rest in the air, in the
        // funnel and in the globe.
        let mut order: Vec<(u8, usize)> = self.balls.list.iter().enumerate().map(|(i, b)| (group(b), i)).collect();
        order.sort_unstable();
        let mut groups = [0usize; 4];
        for (k, &(g, i)) in order.iter().take(MAX_BALLS).enumerate() {
            let b = &self.balls.list[i];
            let glow = glow(b, self.beats).clamp(0.0, 15.9);
            // The shader numbers the voices the kick, the snare, the hats,
            // the bass and the tune.
            let voice = [0.0, 1.0, 2.0, 4.0, 0.0][b.voice];
            let at = 3 * k * 4;
            t[at..at + 4].copy_from_slice(&[b.p[0], b.p[1], b.p[2], b.r]);
            t[at + 4..at + 8].copy_from_slice(&[b.v[0], b.v[1], b.v[2], voice * 16.0 + glow]);
            t[at + 8..at + 12].copy_from_slice(&b.turn);
            if let How::Flight {
                from,
                to,
                launch,
                land,
                span,
            } = b.how
            {
                let s = ((self.beats - launch) / (land - launch).max(1e-6)) as f32;
                let i = (ARC_AT + 2 * groups[0]) * 4;
                t[i..i + 8].copy_from_slice(&[
                    from[0],
                    from[1],
                    from[2],
                    0.5 * GRAVITY * span * span,
                    to[0],
                    to[1],
                    to[2],
                    s.clamp(0.0, 1.0),
                ]);
            }
            groups[g as usize] += 1;
        }
        self.groups = groups;
        for (strikes, at) in [(&self.kick, KICK_AT), (&self.snare, SNARE_AT)] {
            for (k, place) in strikes.at.iter().enumerate() {
                let i = (at + k) * 4;
                t[i..i + 3].copy_from_slice(place);
            }
        }
        for (k, c) in self.cymbals.iter().enumerate() {
            let i = (CYMBAL_AT + k) * 4;
            t[i..i + 2].copy_from_slice(c);
        }
        for (k, c) in self.bars.iter().enumerate() {
            let i = (BAR_AT + k) * 4;
            t[i..i + 3].copy_from_slice(c);
        }
        // The camera of the frame before; and the rays pass through a
        // different place in each pixel every frame, round a cycle of
        // sixteen that covers the pixel evenly.
        let was = self.before;
        let n = self.frames % 16 + 1;
        let i = CAMERA_AT * 4;
        t[i..i + 16].copy_from_slice(&[
            was.eye[0],
            was.eye[1],
            was.eye[2],
            was.tan,
            was.look[0],
            was.look[1],
            was.look[2],
            was.roll,
            halton(n, 2) - 0.5,
            halton(n, 3) - 0.5,
            0.0,
            self.carriage_was,
            now.focus,
            now.aperture,
            self.lift_speed / self.period,
            0.0,
        ]);
        // The pattern on the barrel: for each drum, each pin's chance of a
        // hit in the slot it stands for (when the music is known ahead, a
        // hit or none, as far as the score reaches); for the tune, a pin on
        // each off-beat the carriage has spat on lately or is to spit on
        // next.
        // The barrel holds two bars, and the patterns run to four, so a pin
        // stands for the slot it last brought under the voice's finger while
        // it is less than half a turn past it, and else for the next (and
        // changes on the far side).
        let next = self
            .pending
            .map(|_| (((self.beats - 0.5).floor() + 1.5) * PER_BEAT).round() as i64);
        for v in 0..4 {
            let under = ((self.beats + leads[v] as f64) * PER_BEAT).floor() as i64;
            let from = under - SLOTS as i64 / 2;
            for k in 0..SLOTS {
                let slot = from + (k as i64 - from).rem_euclid(SLOTS as i64);
                t[(PATTERN_AT + k) * 4 + v] = if v < 3 {
                    match self.known_span {
                        Some((first, last)) if (first..=last).contains(&slot) => {
                            if self.known[v].contains(&slot) {
                                1.0
                            } else {
                                0.0
                            }
                        }
                        _ => self.conductor.patterns[v].chance(slot),
                    }
                } else if self.spat.contains(&slot) || next == Some(slot) {
                    1.0
                } else {
                    0.0
                };
            }
        }
        for (k, p) in self.pipes.iter().enumerate() {
            let i = (ORGAN_AT + k) * 4;
            t[i..i + 2].copy_from_slice(p);
        }
        for (k, b) in self.balls.run.iter().take(RUN_MAX).enumerate() {
            let i = (RUN_AT + k) * 4;
            t[i..i + 4].copy_from_slice(&[b.s, b.r, b.v, 1.0]);
        }
        for (k, (rail, len)) in self.balls.rails.iter().zip(self.balls.rail_len).enumerate() {
            for (j, b) in rail.iter().take(RAIL_MAX).enumerate() {
                let i = (RAIL_AT + k * RAIL_MAX + j) * 4;
                t[i..i + 4].copy_from_slice(&[b.s / len, b.r, b.v / len, 1.0]);
            }
        }
        for (m, &has) in self.balls.lift.iter().enumerate() {
            t[LIFT_AT * 4 + m] = match (has, self.balls.through_gate[m]) {
                (false, _) => 0.0,
                (true, true) => 1.0,
                (true, false) => 2.0,
            };
        }
        let i = MISC_AT * 4;
        let s = &self.spots;
        t[i..i + 20].copy_from_slice(&[
            self.barrel,
            self.governor,
            self.governor_lift,
            bar_angle(self.tune),
            leads[0],
            leads[1],
            leads[2],
            leads[3],
            s[0],
            s[1],
            s[2],
            s[3],
            s[4],
            self.crown,
            self.crown_sure,
            self.beats.rem_euclid(1024.0) as f32,
            self.hats_pan,
            self.snare_pan,
            self.governor_speed,
            self.period,
        ]);
        // The ladle's arm, now and the frame before.
        let arm = balls::ladle_angle(self.balls.ladle);
        let i = (MISC_AT + 5) * 4;
        t[i..i + 2].copy_from_slice(&[arm, self.ladle_was]);
        self.ladle_was = arm;
        self.carriage_was = bar_angle(self.tune);
        self.fresh = true;
    }
}

impl Driver for Machine {
    fn update(&mut self, a: &Analysis, dt: f32) {
        let dt = dt.clamp(0.0, 0.25);
        self.clock += dt as f64;
        self.period = a.grid.period().max(0.1);
        let hearing = Hearing::of(a);
        self.conductor.update(&hearing, &mut self.heard);
        // What it is told, for a recording (see `trace`).
        if let Some(w) = &mut self.trace {
            use std::io::Write;
            let mut line = format!(
                "{dt} {} {} {} {} {} {} {} {} {}",
                hearing.beats,
                hearing.period,
                hearing.tempo,
                hearing.lock,
                a.pitch,
                a.melody,
                a.idle,
                a.chords.sure,
                a.grid.first()
            );
            for v in &hearing.voices {
                line += &format!(
                    " {} {} {} {} {} {} {} {} {} {}",
                    v.count,
                    v.ages[0],
                    v.ages[1],
                    v.ages[2],
                    v.ages[3],
                    v.hits[0],
                    v.hits[1],
                    v.hits[2],
                    v.hits[3],
                    v.near
                );
            }
            let _ = writeln!(w, "{line}");
        }
        let was = self.beats;
        self.beats = self.conductor.now();

        // When the music is known ahead, what was heard is what the score
        // says has sounded since the last frame. (The analyser's own hearing
        // of the same hits is set aside, so that each is had once, and at the
        // moment the score has it.)
        let ahead = a.ahead.as_ref();
        self.heard_pitch.clear();
        match ahead {
            Some(s) => {
                if self.score != Some(s.epoch) {
                    // The music begun again (or sought in): nothing of what
                    // was to come before is coming now.
                    self.score = Some(s.epoch);
                    self.asked = [s.now; 4];
                    self.told = [s.now; 4];
                }
                self.heard.clear();
                let period = self.period as f64;
                for h in &s.hits {
                    if h.at <= self.told[h.voice] || h.at > s.now {
                        continue;
                    }
                    self.told[h.voice] = h.at;
                    let ago = -s.secs(h.at);
                    if ago < 0.25 {
                        self.heard.push(Heard {
                            voice: h.voice,
                            beat: self.beats - ago / period,
                            age: ago as f32,
                            hit: h.hit,
                        });
                        self.heard_pitch.push(h.pitch);
                    }
                }
                // The slots of the drums' hits it holds, for the barrel.
                let slot = |at: u64| ((self.beats + s.secs(at) / period) * PER_BEAT).round() as i64;
                for k in &mut self.known {
                    k.clear();
                }
                for h in s.hits.iter().filter(|h| h.voice < 3) {
                    self.known[h.voice].push(slot(h.at));
                }
                self.known_span = Some((slot(s.since) + 1, slot(s.reach) - 1));
            }
            None => {
                self.score = None;
                self.known_span = None;
            }
        }

        // Everything ages, and the balls move on.
        self.kick.tick(dt);
        self.snare.tick(dt);
        for c in self.cymbals.iter_mut() {
            c[0] = (c[0] + dt).min(10.0);
        }
        for b in self.bars.iter_mut() {
            b[0] = (b[0] + dt).min(10.0);
        }
        for f in &mut self.fired {
            *f = (*f + dt).min(10.0);
        }
        self.plucked = (self.plucked + dt).min(10.0);
        for b in &mut self.balls.list {
            if b.landed {
                b.since = (b.since + dt).min(10.0);
            }
            if b.struck {
                b.flash *= (-dt / 0.28).exp();
            }
        }
        // The lift turns two places a beat while the music plays, faster as
        // balls queue in the trough for it, and stops while it does not.
        let queue = self.balls.queue().min(8) as f32;
        let speed = if a.idle < 0.5 { 0.5 + 0.05 * queue } else { 0.0 };
        self.lift_speed = ease(self.lift_speed, speed, dt, 1.0);
        let lift = (self.lift_speed * dt / self.period) as f64;
        self.balls.carriage = bar_angle(self.tune);
        let ends = self.breeches();
        // A ball sent for a hit the score holds comes down as that hit
        // sounds, however the grid's clock is nudged while it flies.
        if let Some(s) = ahead {
            let (beats, period) = (self.beats, self.period as f64);
            for b in &mut self.balls.list {
                if let (How::Flight { land, .. }, Some(at)) = (&mut b.how, b.sounds_at) {
                    *land = beats + s.secs(at) / period;
                }
            }
        }
        self.balls.advance(dt, was, self.beats, self.period, lift, ends);
        let landed = std::mem::take(&mut self.balls.landed);
        for &id in &landed {
            if let Some(i) = self.balls.list.iter().position(|b| b.id == id) {
                self.land(i);
            }
        }
        self.balls.landed = landed;

        // What was heard: matched with the balls sent to play it, or played
        // by the beaters; and where the snare and the hats sit between the
        // speakers.
        self.pitch_bar = bar_of(a.pitch);
        let heard = std::mem::take(&mut self.heard);
        for (k, &h) in heard.iter().enumerate() {
            match h.voice {
                1 => {
                    if let Some(p) = pan_of(a, SNARE_BAND) {
                        self.snare_pan = mix(self.snare_pan, p, 0.3);
                    }
                }
                2 => {
                    if let Some(p) = pan_of(a, HATS_BAND) {
                        self.hats_pan = mix(self.hats_pan, p, 0.3);
                    }
                }
                _ => {}
            }
            if let Some(&pitch) = self.heard_pitch.get(k) {
                // (A note known ahead is played where the score heard it.)
                self.pitch_bar = bar_of(pitch);
            }
            self.hear(h);
        }
        self.heard = heard;
        // (Of the drums, and only when they are guessed: the tune's balls
        // answer notes already heard, and the score's hits all come.)
        if ahead.is_none() {
            for (voice, v) in hearing.voices.iter().enumerate().take(3) {
                if v.near >= NEARLY {
                    self.nearly(voice, v.near);
                }
            }
        }
        if a.stereo < 0.5 {
            self.hats_pan = ease(self.hats_pan, 0.0, dt, 2.0);
            self.snare_pan = ease(self.snare_pan, 0.0, dt, 2.0);
        }

        // The carriage glides round the rim to the place under the bar the
        // tune is at, while there is a tune to follow; or, when the music is
        // known ahead, under the bar of the note it is to spit a ball for
        // next (the one waiting, or else the next to come), so as to be there
        // before it.
        let to = match ahead {
            Some(s) => self.pending.map(|p| p.bar as f32).or_else(|| {
                s.hits
                    .iter()
                    .find(|h| h.voice == 3 && h.at > s.now)
                    .map(|h| bar_of(h.pitch) as f32)
            }),
            None => (a.melody > 0.08).then(|| a.pitch.clamp(0.0, 1.0) * (BARS as f32 - 1.0)),
        };
        if let Some(to) = to {
            // A spring that settles in about half a second without
            // overshooting.
            let w = 7.0;
            let steps = (dt * 240.0).ceil().max(1.0);
            let h = dt / steps;
            for _ in 0..steps as usize {
                let acc = w * w * (to - self.tune) - 2.0 * w * self.tune_v;
                self.tune_v += acc * h;
                self.tune += self.tune_v * h;
            }
        } else {
            self.tune_v *= (-dt / 0.2).exp();
        }
        self.tune = self.tune.clamp(0.0, BARS as f32 - 1.0);

        // Fire what is due of the drums: when the music is known ahead, each
        // hit the score holds as it comes within its cannon's lead; else what
        // the conductor foresees.
        for voice in 0..3 {
            let lead = self.lead(voice);
            match ahead {
                Some(s) => {
                    let period = self.period as f64;
                    let asked = self.asked[voice];
                    for h in s.hits.iter().filter(|h| h.voice == voice && h.at > asked) {
                        let secs = s.secs(h.at);
                        if secs > lead * period {
                            break;
                        }
                        self.asked[voice] = h.at;
                        let beat = self.beats + secs / period;
                        let due = Due {
                            beat,
                            hit: h.hit,
                            chance: 1.0,
                            slot: (beat * PER_BEAT).round() as i64,
                        };
                        self.fire(voice, &due, Some(h.at));
                    }
                }
                None => {
                    let mut due = std::mem::take(&mut self.due);
                    due.clear();
                    self.conductor.due(&hearing, voice, lead, &mut due);
                    for d in &due {
                        self.fire(voice, d, None);
                    }
                    self.due = due;
                }
            }
        }
        // The tune: on the first off-beat after a note (half way between two
        // beats, where no drum's ball comes down), the carriage spits a ball
        // up onto the bar the note's hammer played, to come down on it a beat
        // later. A note it has no ball for waits one more off-beat.
        let off = (was - 0.5).floor() + 1.5;
        if was < off
            && self.beats >= off
            && self.beats - was < 1.0
            && let Some(p) = self.pending.take()
        {
            if self.spit(off, p.hit, p.bar) {
                self.spat.push_back((off * PER_BEAT).round() as i64);
            } else {
                self.pending = (!p.waited).then_some(Pending { waited: true, ..p });
                #[cfg(test)]
                {
                    self.dry[usize::from(p.waited)] += 1;
                }
            }
        }
        let passed = (self.beats * PER_BEAT).floor() as i64 - SLOTS as i64 / 2;
        while self.spat.front().is_some_and(|&s| s < passed) {
            self.spat.pop_front();
        }
        self.elevation = ease(self.elevation, self.elevation_to, dt, 0.12);
        self.heading += wrap(self.heading_to - self.heading) * (1.0 - (-dt / 0.05).exp());

        // The bass: the string and the place along it that sound the note,
        // and how hard it rings, which swells with the bass line.
        let note = a.chords.bass.filter(|_| a.bassline > 0.12);
        if note.is_some() && note != self.bass_note {
            self.plucked = 0.0;
        }
        if let Some(pc) = note {
            let (s, fret) = (0..STRINGS)
                .map(|s| (s, (pc as i32 - OPEN[s] as i32).rem_euclid(12)))
                .min_by_key(|&(s, fret)| (fret, s))
                .unwrap_or((0, 0));
            self.string = ease(self.string, s as f32, dt, 0.1);
            let along = 1.0 - 2f32.powf(-fret as f32 / 12.0);
            self.clamp = ease(self.clamp, along, dt, 0.1);
            self.bass_note = Some(pc);
        }
        let swell = a.bassline.clamp(0.0, 1.0);
        let tau = if swell > self.ring { 0.08 } else { 0.45 };
        self.ring = ease(self.ring, swell, dt, tau);

        self.play_organ(a, dt);

        // The barrel turns once every two bars, held to the beat so that its
        // pins pass the cannons as they fire (and catching up gently when
        // the grid jumps); the governor once every two beats, its balls
        // flying out as the music fills.
        let to = (self.beats / 8.0).rem_euclid(1.0) as f32 * TAU;
        let turned = TAU / 8.0 * dt / self.period;
        self.barrel_lag = wrap(self.barrel + turned - to) * (-dt / 0.3).exp();
        self.barrel = (to + self.barrel_lag).rem_euclid(TAU);
        let spin = (1.0 - a.idle) * smoothstep(0.1, 0.4, a.grid.lock.max(a.energy));
        self.governor_speed = PI / self.period * spin;
        self.governor = (self.governor + dt * self.governor_speed).rem_euclid(TAU);
        self.governor_lift = ease(self.governor_lift, a.energy.clamp(0.0, 1.0) * spin, dt, 1.5);

        // The follow spots: on an instrument while its voice plays, fading
        // slowly once it stops.
        let lately = |ages: &[f32; 4]| if ages[0] < 2.0 { 1.0 } else { 0.0 };
        let playing = [
            lately(&a.onsets[0].ages),
            lately(&a.onsets[1].ages),
            lately(&a.onsets[2].ages),
            smoothstep(0.1, 0.3, a.bassline),
            smoothstep(0.06, 0.2, a.melody),
        ];
        for (s, p) in self.spots.iter_mut().zip(playing) {
            let to = p * (1.0 - a.idle);
            *s = ease(*s, to, dt, if to > *s { 0.4 } else { 2.5 });
        }

        // The camera.
        self.before = self.camera.pose();
        self.camera.update(dt);
        self.frames += 1;
        self.pack();
    }

    fn listens(&self) -> bool {
        // It learns the pattern while off screen, so it plays from the
        // moment it is shown.
        true
    }

    fn params(&self) -> [[f32; 4]; PARAMS] {
        let c = self.camera.pose();
        let mut p = [[0.0; 4]; PARAMS];
        p[0] = [c.eye[0], c.eye[1], c.eye[2], c.tan];
        p[1] = [c.look[0], c.look[1], c.look[2], c.roll];
        p[2] = self.kick.ages;
        p[3] = self.kick.hits;
        p[4] = self.snare.ages;
        p[5] = self.snare.hits;
        p[6] = [self.fired[0], self.fired[1], self.fired[2], self.heading];
        p[7] = [
            self.elevation,
            self.fired[3],
            self.tune,
            // How far the lift has turned (modulo the turns its places are
            // counted over).
            self.balls.turns.rem_euclid((LIFT_SLOTS / RODS) as f64) as f32,
        ];
        p[8] = [self.string, mix(NUT_X, BRIDGE_X, self.clamp), self.ring, self.plucked];
        p[9] = self.groups.map(|n| n as f32);
        p
    }

    fn take_data(&mut self) -> Option<&[f32]> {
        std::mem::take(&mut self.fresh).then_some(&self.table[..])
    }

    fn resend(&mut self) {
        self.fresh = true;
        // Shown again: the camera is back at its view.
        self.camera.reset();
    }

    fn explore(&mut self, drag: [f32; 2], zoom: f32, at: [f32; 2]) {
        self.camera.explore(drag, zoom, at);
    }

    fn explorable(&self) -> bool {
        true
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::audio::analysis::tests::{demo, demo_ahead};

    /// The demo track through the machine: every landing, and every hit of
    /// each voice heard (in seconds).
    fn run(solo: Option<usize>, seconds: f32) -> (Machine, Vec<(f64, usize)>) {
        let mut m = Machine::new();
        let mut hits = Vec::new();
        let fps = 60.0;
        demo(solo, seconds, fps, |frame, a| {
            m.update(a, 1.0 / fps);
            let now = (frame + 1) as f64 / fps as f64;
            hits.extend(m.heard.iter().map(|h| (now - h.age as f64, h.voice)));
        });
        (m, hits)
    }

    /// Once the machine has learned the demo's groove, nearly every kick
    /// ball lands within a few hundredths of a second of a kick, and the
    /// kick drum answers nearly all of them.
    #[test]
    fn kick_balls_land_on_the_kicks() {
        let (m, hits) = run(None, 54.0);
        let kicks: Vec<f64> = hits.iter().filter(|h| h.1 == 0).map(|h| h.0).collect();
        let landed: Vec<f64> = m.landings.iter().filter(|l| l.1 == 0).map(|l| l.0).collect();
        let on = landed
            .iter()
            .filter(|l| kicks.iter().any(|k| (k - *l).abs() < 0.05))
            .count();
        let answered = m.answered[0];
        println!(
            "{} kick balls landed, {on} within 50 ms of a kick, {answered} answered; {} kicks heard",
            landed.len(),
            kicks.len()
        );
        assert!(landed.len() >= 50, "only {} kick balls", landed.len());
        assert!(on * 10 >= landed.len() * 9, "{on} of {} on a kick", landed.len());
        assert!(
            answered * 10 >= landed.len() * 9,
            "{answered} of {} answered",
            landed.len()
        );
    }

    /// The machine keeps time whatever the frame rate. (At 144 frames a
    /// second the analyser hears the hats early enough to put them on the
    /// line between two of the conductor's slots, and only two in five
    /// were foreseen; at 120, a ball wedged short of the globe's hole left
    /// the mortar with nothing to fire for fourteen seconds.)
    #[test]
    fn the_balls_keep_time_at_any_frame_rate() {
        for fps in [120.0f32, 144.0] {
            let mut m = Machine::new();
            let mut hits = Vec::new();
            demo(None, 54.0, fps, |frame, a| {
                m.update(a, 1.0 / fps);
                let now = (frame + 1) as f64 / fps as f64;
                hits.extend(m.heard.iter().map(|h| (now - h.age as f64, h.voice)));
            });
            let on_time = |voice: usize| {
                let heard: Vec<f64> = hits.iter().filter(|h| h.1 == voice).map(|h| h.0).collect();
                let landed: Vec<f64> = m.landings.iter().filter(|l| l.1 == voice).map(|l| l.0).collect();
                let on = landed
                    .iter()
                    .filter(|l| heard.iter().any(|k| (k - *l).abs() < 0.05))
                    .count();
                (on, landed.len())
            };
            let (kicks_on, kicks) = on_time(0);
            let (hats_on, hats) = on_time(2);
            println!("{fps} fps: {kicks_on} of {kicks} kick balls on a kick, {hats_on} of {hats} pellets on a hat");
            assert_eq!(m.empty, [0, 0], "at {fps} fps the cannons ran dry");
            assert!(
                kicks >= 60 && kicks_on * 10 >= kicks * 9,
                "at {fps} fps: {kicks_on} of {kicks}"
            );
            assert!(
                hats >= 40 && hats_on * 10 >= hats * 8,
                "at {fps} fps: {hats_on} of {hats}"
            );
        }
    }

    /// When the music is known ahead (a file or the demo, played here),
    /// every drum hit gets its ball, from the first hits on: nearly every hit
    /// the score holds is played by a ball (the beaters play next to none),
    /// every ball lands on its hit, and the cannons never run dry, at any
    /// frame rate.
    #[test]
    fn known_ahead_every_hit_gets_its_ball() {
        for fps in [60.0f32, 144.0] {
            let mut m = Machine::new();
            let mut hits = Vec::new();
            demo_ahead(None, 54.0, fps, |frame, a| {
                m.update(a, 1.0 / fps);
                let now = (frame + 1) as f64 / fps as f64;
                hits.extend(m.heard.iter().map(|h| (now - h.age as f64, h.voice)));
            });
            for (v, name) in ["kicks", "snares", "hats"].iter().enumerate() {
                let heard: Vec<f64> = hits.iter().filter(|h| h.1 == v).map(|h| h.0).collect();
                let landed: Vec<f64> = m.landings.iter().filter(|l| l.1 == v).map(|l| l.0).collect();
                let slack = 0.02 + 1.0 / fps as f64;
                let on = landed
                    .iter()
                    .filter(|l| heard.iter().any(|k| (k - *l).abs() < slack))
                    .count();
                println!(
                    "{fps} fps, {name}: {} heard, {} balls landed ({on} on one), {} answered, {} by the beater",
                    heard.len(),
                    landed.len(),
                    m.answered[v],
                    m.beaten[v]
                );
                assert!(heard.len() >= 20, "{fps} fps: only {} {name}", heard.len());
                assert!(
                    on * 50 >= landed.len() * 49,
                    "{fps} fps: {on} of {} {name} balls on one",
                    landed.len()
                );
                assert!(
                    m.answered[v] * 20 >= heard.len() * 19,
                    "{fps} fps: {} of {} {name} played by a ball",
                    m.answered[v],
                    heard.len()
                );
            }
            assert_eq!(m.empty, [0, 0], "at {fps} fps the cannons ran dry");
        }
    }

    /// Runs the machine on recordings of real music (see the conductor's
    /// `foresight_on_recordings`) and prints, for each voice, the hits
    /// heard, the balls that landed, those an instrument answered (and of
    /// them those that played a hit only nearly heard), the hits a beater
    /// played, and how often a cannon had nothing to fire.
    ///   BUTTERCANDY_TRACES=a.txt cargo test --release --locked machine_on_recordings -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement, on recordings that are not in the repository"]
    fn machine_on_recordings() {
        let Some(paths) = std::env::var_os("BUTTERCANDY_TRACES") else {
            return;
        };
        for path in std::env::split_paths(&paths) {
            let frames = crate::gfx::conductor::tests::recorded(&path);
            let mut a = Analysis::new();
            let mut m = Machine::new();
            let mut heard = [0usize; 4];
            let mut most_flying = 0;
            for f in &frames {
                let h = &f.hearing;
                a.grid.replay(h.beats, h.period, h.tempo, h.lock, f.first);
                for v in 0..4 {
                    let o = if v < 3 { &mut a.onsets[v] } else { &mut a.note };
                    o.count = h.voices[v].count;
                    o.ages = h.voices[v].ages;
                    o.hits = h.voices[v].hits;
                    o.set_nearness(h.voices[v].near);
                }
                a.pitch = f.pitch;
                a.melody = f.melody;
                a.idle = f.idle;
                a.chords.sure = f.sure;
                m.update(&a, f.dt);
                for x in &m.heard {
                    heard[x.voice] += 1;
                }
                most_flying = most_flying.max(m.balls.list.iter().filter(|b| !b.loose()).count());
            }
            println!(
                "{}: at most {most_flying} in flight, cannons dry {:?}",
                path.display(),
                m.empty
            );
            for (v, name) in ["kick", "snare", "hats", "tune"].iter().enumerate() {
                let landed = m.landings.iter().filter(|l| l.1 == v).count();
                println!(
                    "  {name:5} heard {:4}  landed {:4}  answered {:4} (nearly {:4})  by beater {:4}",
                    heard[v], landed, m.answered[v], m.nearly_played[v], m.beaten[v]
                );
            }
        }
    }

    /// With only the kick playing, nothing is fired at the snare, the
    /// cymbals or the marimba, their instruments are never struck, and no
    /// pipe of the organ lights.
    #[test]
    fn the_kick_alone_fires_only_kick_balls() {
        let (m, _) = run(Some(0), 50.0);
        assert!(m.landings.iter().all(|l| l.1 == 0), "a ball of another voice flew");
        assert!(!m.landings.is_empty(), "no kick balls flew");
        assert!(m.snare.hits.iter().all(|&h| h == 0.0));
        assert!(m.cymbals.iter().all(|c| c[1] == 0.0));
        assert!(m.pipes.iter().all(|p| p[0] < 0.05), "a pipe lit with only the kick");
    }

    /// The machine never holds more balls than the shader is told of, and
    /// no two balls sink into each other; the funnel fills, the globe keeps
    /// the mortar and the gun fed, and while the globe is full the run
    /// carries balls down round the column.
    #[test]
    fn the_balls_stay_within_bounds() {
        let mut m = Machine::new();
        let (mut funnel, mut run, mut deepest) = (0, 0, 0.0f32);
        demo(None, 60.0, 60.0, |_, a| {
            m.update(a, 1.0 / 60.0);
            funnel = funnel.max(m.groups[2]);
            run = run.max(m.balls.run.len());
            assert!(m.balls.list.len() <= MAX_BALLS, "{} balls", m.balls.list.len());
            assert!(m.groups[0] <= MAX_FLIGHTS);
            assert!(m.balls.run.len() <= RUN_MAX);
            let list = &m.balls.list;
            for (i, b) in list.iter().enumerate() {
                assert!(
                    b.p.iter().all(|x| x.is_finite() && x.abs() < 40.0),
                    "a ball flew off to {:?}",
                    b.p
                );
                if b.loose() {
                    for c in list[i + 1..].iter().filter(|c| c.loose()) {
                        deepest = deepest.max(b.r + c.r - length(sub(b.p, c.p)));
                    }
                }
            }
        });
        let shots = m.landings.iter().filter(|l| l.1 < 2).count();
        let empty = m.empty[0] + m.empty[1];
        println!(
            "{funnel} in the funnel at most, {run} on the run, {deepest} deepest overlap; \
             {empty} times empty, {shots} kick and snare balls landed"
        );
        assert!(funnel > 5, "the funnel never filled ({funnel} at most)");
        assert!(run > 0, "no ball went down the run");
        assert!(deepest < 0.02, "two balls sank {deepest} into each other");
        assert!(empty * 10 <= shots, "the cannons were empty {empty} times");
    }

    /// Nearly every ball that strikes what it was fired at bounces into the
    /// funnel, and stays in it.
    #[test]
    fn bounces_end_in_the_funnel() {
        let mut m = Machine::new();
        let mut struck = Vec::new();
        let mut home = std::collections::HashSet::new();
        let mut gone = std::collections::HashSet::new();
        demo(None, 50.0, 60.0, |_, a| {
            m.update(a, 1.0 / 60.0);
            for b in &m.balls.list {
                if b.landed && b.since == 0.0 {
                    struck.push((b.id, m.clock, b.voice));
                }
                let rho = b.p[0].hypot(b.p[2]);
                if b.landed && rho < FUNNEL_RIM && b.p[1] < FUNNEL_RIM_Y + RIM_UP + b.r {
                    home.insert(b.id);
                }
                if b.landed && home.contains(&b.id) && rho > FUNNEL_RIM + 0.1 {
                    gone.insert(b.id);
                }
            }
        });
        home.retain(|id| !gone.contains(id));
        let end = m.clock;
        for voice in 0..4 {
            let of: Vec<_> = struck.iter().filter(|s| s.2 == voice && s.1 < end - 3.0).collect();
            let made = of.iter().filter(|s| home.contains(&s.0)).count();
            println!("voice {voice}: {made} of {} into the funnel", of.len());
        }
        let done: Vec<_> = struck.iter().filter(|s| s.1 < end - 3.0).collect();
        let made = done.iter().filter(|s| home.contains(&s.0)).count();
        assert!(done.len() > 100, "only {} balls struck", done.len());
        assert!(
            made * 100 >= done.len() * 95,
            "{made} of {} into the funnel",
            done.len()
        );
    }

    /// Every ball is in the table where the shader looks for it, three
    /// texels to a ball, in its run; and each one in flight has its arc.
    #[test]
    fn the_table_holds_every_ball() {
        let (mut m, _) = run(None, 40.0);
        m.pack();
        let [flights, air, funnel, globe] = m.params()[9].map(|n| n as usize);
        println!("{flights} in flight, {air} in the air, {funnel} in the funnel, {globe} in the globe");
        assert!(flights >= 1 && funnel >= 3 && globe >= 5);
        let total = flights + air + funnel + globe;
        let t = &m.table;
        for k in 0..MAX_BALLS {
            assert_eq!(t[k * 12 + 3] > 0.0, k < total, "ball {k}");
        }
        for k in flights + air..total {
            let p = [t[k * 12], t[k * 12 + 1], t[k * 12 + 2]];
            if k < flights + air + funnel {
                assert!(p[0].hypot(p[2]) < FUNNEL_RIM + 0.15, "ball {k} is not in the funnel");
            } else {
                assert!(length(sub(p, GLOBE)) < GLOBE_R + 0.03, "ball {k} is not in the globe");
            }
        }
        for k in 0..flights {
            let i = (ARC_AT + 2 * k) * 4;
            assert!(
                t[i + 3] > 0.0 && (0.0..=1.0).contains(&t[i + 7]),
                "flight {k} has no arc"
            );
        }
    }

    /// A riff that comes round every two bars, each note at its own height,
    /// leaping about so that the carriage glides far round the rim from note
    /// to note: each note's hammer plays it as it is heard, and on the
    /// off-beat after it the carriage spits a ball (one its ladle took from
    /// the funnel), which comes down a beat or two later (as long as it needs
    /// to come down on it falling) on the bar the hammer played and rings it.
    #[test]
    fn tune_balls_answer_on_the_off_beats() {
        use crate::audio::analysis::AGE_CAP;
        use crate::audio::grid::SNARE_WAIT;
        // At 120 beats a minute: each note's sixteenth of the two bars, and
        // its height.
        const RIFF: [(f64, f32); 4] = [(0.0, 0.30), (10.0, 0.52), (16.0, 0.41), (26.0, 0.66)];
        let (fps, period) = (60.0f64, 0.5f64);
        let mut a = Analysis::new();
        let mut m = Machine::new();
        let (mut count, mut ages, mut hits) = (0.0f32, [AGE_CAP; 4], [0.0f32; 4]);
        let (mut pitch, mut toward) = (0.3f32, 0.3f32);
        // From ten seconds on: the beat each note was heard on and the bar
        // its hammer played; each tune ball spat (the beats it was fired on
        // and is to land on, and its bar) and each that came down (when, and
        // on which bar); and the balls the ladle took from the funnel.
        let mut notes: Vec<(f64, usize)> = Vec::new();
        let mut spat: Vec<(f64, f64, usize)> = Vec::new();
        let mut landed: Vec<(f64, usize)> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let (mut taken, mut in_cup) = (0, 0);
        let mut answered = 0;
        for frame in 0..(60.0 * fps) as usize {
            let t = frame as f64 / fps;
            let dt = 1.0 / fps;
            for x in &mut ages {
                *x += dt as f32;
            }
            // A note is told a moment after it sounds, as the analyser tells
            // one.
            let bars = (t / period / 8.0).floor();
            for &(at, height) in &RIFF {
                let sounded = (bars * 8.0 + at / 4.0) * period;
                let told = sounded + SNARE_WAIT as f64;
                if told > t - dt && told <= t {
                    count += 1.0;
                    ages.rotate_right(1);
                    ages[0] = (t - told) as f32;
                    hits.rotate_right(1);
                    hits[0] = 0.8;
                    toward = height;
                }
            }
            // How high the tune sits follows the note, as the analyser's does.
            pitch += (toward - pitch) * (1.0 - (-dt as f32 * 6.0).exp());
            a.grid.replay(t / period, period as f32, 120.0, 1.0, 0);
            a.note.count = count;
            a.note.ages = ages;
            a.note.hits = hits;
            a.pitch = pitch;
            a.melody = 0.5;
            a.idle = 0.0;
            m.update(&a, dt as f32);
            let cup = m.balls.carried().0;
            if t < 10.0 {
                in_cup = cup;
                answered = m.answered[3];
                continue;
            }
            if cup > in_cup {
                taken += 1;
            }
            in_cup = cup;
            for h in m.heard.iter().filter(|h| h.voice == 3) {
                let hammered = m.bars.iter().position(|b| b[0] == 0.0 && b[2] == 1.0);
                notes.push((m.beats, hammered.expect("no hammer played the note")));
                let _ = h;
            }
            for b in m.balls.list.iter().filter(|b| b.voice == 3) {
                assert_eq!(b.r, BALL, "a tune ball is not a big ball");
                if let How::Flight { launch, land, .. } = b.how
                    && seen.insert(b.id)
                {
                    spat.push((launch, land, b.target));
                }
                if b.landed && b.since == 0.0 {
                    landed.push((m.beats, b.target));
                }
            }
        }
        let answered = m.answered[3] - answered;
        let off_beat = |x: f64| ((x - 0.5) - (x - 0.5).round()).abs() < 1e-9;
        // Each note's ball, if it had one: the first spit after it was
        // heard, if that was on the first off-beat after it (or the second).
        let mut balled = 0;
        let mut on_its_bar = 0;
        for (k, &(heard, bar)) in notes.iter().enumerate() {
            let first = (heard - 0.5).floor() + 1.5;
            let next = notes.get(k + 1).map_or(f64::MAX, |n| n.0);
            if let Some(s) = spat
                .iter()
                .find(|s| s.0 >= heard && s.0 <= first + 1.0 && s.0 < next.max(first))
            {
                balled += 1;
                if s.2 == bar {
                    on_its_bar += 1;
                }
            }
        }
        let last = notes.last().map_or(0.0, |n| n.0);
        println!(
            "{} notes heard, {balled} with a ball ({on_its_bar} on the bar its hammer played); {} spat, {} landed, {answered} answered; the ladle took {taken}; dry {:?}",
            notes.len(),
            spat.len(),
            landed.len(),
            m.dry
        );
        assert!(spat.iter().all(|s| off_beat(s.0)), "a ball was spat off the off-beat");
        assert!(
            spat.iter().all(|s| s.1 - s.0 == 1.0 || s.1 - s.0 == 2.0),
            "a ball was not a beat or two in the air"
        );
        assert!(
            spat.windows(2).all(|w| w[1].0 > w[0].0),
            "two balls were spat on one off-beat"
        );
        let due = notes.iter().filter(|n| n.0 < last - 2.0).count();
        assert!(balled * 10 >= due * 9, "only {balled} of {due} notes had a ball");
        assert_eq!(on_its_bar, balled, "a ball came down on another bar than its note's");
        assert!(
            landed.len() + 3 >= spat.len() && answered * 10 >= landed.len() * 9,
            "{} landed of {} spat, {answered} answered",
            landed.len(),
            spat.len()
        );
        assert!(
            taken + 4 >= spat.len(),
            "the ladle took {taken} for {} spat",
            spat.len()
        );
    }

    /// The organ lights the chords of the demo's tune: some pipe is lit
    /// while it plays, and the brightest is the chord's root.
    #[test]
    fn the_organ_lights_the_chord() {
        let mut m = Machine::new();
        let mut lit = 0;
        let mut right = 0;
        demo(None, 60.0, 60.0, |frame, a| {
            m.update(a, 1.0 / 60.0);
            if frame % 30 != 0 {
                return;
            }
            let (k, best) = m
                .pipes
                .iter()
                .enumerate()
                .map(|(k, p)| (k, p[0]))
                .max_by(|x, y| x.1.total_cmp(&y.1))
                .unwrap();
            if best > 0.5 {
                lit += 1;
                right += (k == pipe_of(a.chords.chord.root)) as u32;
            }
        });
        assert!(lit >= 20, "the organ lit only {lit} times");
        assert!(right * 10 >= lit * 8, "the root was brightest {right} of {lit} times");
    }

    /// The run's foot is where its chute sets out, which ends over the
    /// funnel; the lift meets the port at the run's top, a ball fits through the funnel's throat, and
    /// the pipes run round the circle of fifths.
    #[test]
    fn the_run_and_the_organ_are_laid_out() {
        let foot = run_at(1.0);
        assert!((foot[0].hypot(foot[2]) - RUN_R).abs() < 1e-4);
        assert!((foot[0].atan2(foot[2]).to_degrees().rem_euclid(360.0) - RUN_END).abs() < 1e-3);
        let (end, _) = balls::run_place(balls::PORT_LEN + balls::helix_len());
        assert!(length(sub(end, foot)) < 1e-4);
        let (out, way) = balls::run_place(balls::run_len());
        let rho = out[0].hypot(out[2]);
        assert!((rho - CHUTE_REACH).abs() < 1e-3, "the chute ends at {out:?}");
        assert!(out[1] > funnel_y(rho) + BALL + 0.1, "the chute ends at {out:?}");
        let level = normalize([way[0], 0.0, way[2]]);
        let round = [-out[2] / rho, 0.0, out[0] / rho];
        assert!(dot(level, round) > 0.9999, "the chute ends going {way:?}");
        // Its bends join smoothly.
        let mut was = balls::run_place(balls::PORT_LEN + balls::helix_len() + 1e-3);
        for k in 1..=200 {
            let s = balls::PORT_LEN + balls::helix_len() + balls::chute_len() * k as f32 / 200.0;
            let now = balls::run_place(s);
            assert!(
                length(sub(now.0, was.0)) < 0.02 && dot(now.1, was.1) > 0.99,
                "a kink in the chute at {s}"
            );
            was = now;
        }
        let (port, _) = balls::run_place(0.0);
        let a = balls::lift_angle(balls::PORT_Y);
        assert!(length(sub(port, [LIFT_R * a.sin(), balls::PORT_Y, LIFT_R * a.cos()])) < 1e-4);
        let (top, _) = balls::run_place(balls::PORT_LEN + 1e-4);
        assert!(length(sub(top, run_at(0.0))) < 1e-3);
        const { assert!(FUNNEL_HOLE - COLUMN_R - 0.025 > 2.0 * BALL) };
        for k in 0..PIPES {
            assert_eq!(pipe_of(((3 + 7 * k) % 12) as u8), k);
        }
    }

    /// The shader keeps its own copy of the layout.
    #[test]
    fn the_shader_has_the_same_layout() {
        let source = include_str!("shaders/presets/orchestrion.wgsl");
        let find = |name: &str| -> Vec<f32> {
            let line = source
                .lines()
                .find(|l| l.starts_with(&format!("const {name}:")))
                .unwrap_or_else(|| panic!("orchestrion.wgsl has no const {name}"));
            let value = line.split('=').nth(1).unwrap();
            value
                .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                .filter(|s| !s.is_empty() && *s != "-" && *s != ".")
                .map(|s| s.parse::<f32>().unwrap())
                .collect::<Vec<f32>>()
        };
        let one = |name: &str| find(name).last().copied().unwrap();
        let two = |name: &str| {
            let v = find(name);
            [v[v.len() - 2], v[v.len() - 1]]
        };
        let three = |name: &str| {
            let v = find(name);
            [v[v.len() - 3], v[v.len() - 2], v[v.len() - 1]]
        };
        assert_eq!(one("GRAVITY"), GRAVITY);
        assert_eq!(three("KICK_HEAD"), KICK_HEAD);
        assert_eq!(one("KICK_R"), KICK_R);
        assert_eq!(two("KICK_BEATER"), KICK_BEATER);
        assert_eq!(three("MORTAR"), MORTAR);
        assert_eq!(one("MORTAR_LEN"), MORTAR_LEN);
        assert_eq!(three("SNARE_HEAD"), SNARE_HEAD);
        assert_eq!(three("SNARE_FACING"), SNARE_FACING);
        assert_eq!(one("SNARE_R"), SNARE_R);
        assert_eq!(three("GUN"), GUN);
        assert_eq!(one("GUN_LEN"), GUN_LEN);
        assert_eq!(three("TURRET"), TURRET);
        assert_eq!(one("TURRET_R"), TURRET_R);
        assert_eq!(one("CYMBAL_RING"), CYMBAL_RING);
        assert_eq!(one("CYMBAL_R"), CYMBAL_R);
        assert_eq!(find("CYMBAL_ANGLES"), CYMBAL_ANGLES);
        assert_eq!(find("CYMBAL_HEIGHTS"), CYMBAL_HEIGHTS);
        assert_eq!(one("CROWN_R"), CROWN_R);
        assert_eq!(one("CROWN_LOW"), CROWN_LOW);
        assert_eq!(one("CROWN_HIGH"), CROWN_HIGH);
        assert_eq!(one("COLUMN_R"), COLUMN_R);
        assert_eq!(one("BAR_FIRST"), BAR_FIRST);
        assert_eq!(one("BAR_STEP"), BAR_STEP);
        assert_eq!(one("BAR_LOW"), BAR_LOW);
        assert_eq!(one("BAR_RISE"), BAR_RISE);
        assert_eq!(one("BAR_INNER"), BAR_INNER);
        assert_eq!(one("BAR_LONGEST"), BAR_LONGEST);
        assert_eq!(one("BAR_SHORTEST"), BAR_SHORTEST);
        assert_eq!(one("FUNNEL_RIM"), FUNNEL_RIM);
        assert_eq!(one("FUNNEL_RIM_Y"), FUNNEL_RIM_Y);
        assert_eq!(one("FUNNEL_HOLE"), FUNNEL_HOLE);
        assert_eq!(one("FUNNEL_HOLE_Y"), FUNNEL_HOLE_Y);
        assert_eq!(one("CARRIAGE_OUT"), CARRIAGE_OUT);
        assert_eq!(one("CARRIAGE_UP"), CARRIAGE_UP);
        assert_eq!(one("LADLE_TURN"), LADLE_TURN);
        assert_eq!(two("LADLE_AXLE"), LADLE_AXLE);
        assert_eq!(one("LADLE_ARM"), LADLE_ARM);
        assert_eq!(one("LADLE_DOWN"), LADLE_DOWN);
        assert_eq!(one("LADLE_UP"), LADLE_UP);
        assert_eq!(three("TRAY_FOOT"), TRAY_FOOT);
        assert_eq!(one("RUN_R"), RUN_R);
        assert_eq!(one("RUN_TOP"), RUN_TOP);
        assert_eq!(one("RUN_LOW"), RUN_LOW);
        assert_eq!(one("RUN_TURNS"), RUN_TURNS);
        assert_eq!(one("RUN_END"), RUN_END);
        assert_eq!(one("RUN_MAX") as usize, RUN_MAX);
        assert_eq!(one("RAIL_GAP"), RAIL_GAP);
        assert_eq!(one("RAIL_UP"), RAIL_UP);
        assert_eq!(one("RAIL_R"), RAIL_R);
        assert_eq!(one("RUN_RISE"), RUN_RISE);
        assert_eq!(two("CHUTE_BENDS"), CHUTE_BENDS);
        assert_eq!(one("CHUTE_REACH"), CHUTE_REACH);
        assert_eq!(one("CHUTE_DROP"), CHUTE_DROP);
        assert_eq!(one("PORT_DROP"), balls::PORT_DROP);
        assert_eq!(one("BALL"), BALL);
        assert_eq!(one("DAIS_Y"), DAIS_Y);
        assert_eq!(one("DAIS_R"), DAIS_R);
        assert_eq!(three("GLOBE"), GLOBE);
        assert_eq!(one("GLOBE_R"), GLOBE_R);
        assert_eq!(one("GLOBE_FLOOR"), GLOBE_FLOOR);
        assert_eq!(one("RISER_R"), RISER_R);
        assert_eq!(one("RISER_TOP"), RISER_TOP);
        assert_eq!(one("FEED_IN"), FEED_IN);
        assert_eq!(one("FEED_RISE"), FEED_RISE);
        assert_eq!(one("RAIL_MAX") as usize, RAIL_MAX);
        assert_eq!(one("LIFT_LOW"), LIFT_LOW);
        assert_eq!(one("LIFT_R"), LIFT_R);
        assert_eq!(one("LIFT_PITCH"), LIFT_PITCH);
        assert_eq!(one("RODS") as usize, RODS);
        assert_eq!(one("LIFT_SLOTS") as usize, LIFT_SLOTS);
        assert_eq!(one("BAR_WIDTH"), BAR_WIDTH);
        assert_eq!(one("BAR_THICK"), BAR_THICK);
        assert_eq!(one("RIM_OUT"), RIM_OUT);
        assert_eq!(one("TROUGH_Y"), TROUGH_Y);
        assert_eq!(one("TROUGH_SLOPE"), TROUGH_SLOPE);
        assert_eq!(one("CYMBAL_TIP"), CYMBAL_TIP);
        assert_eq!(one("CYMBAL_CANT"), CYMBAL_CANT);
        assert_eq!(one("RIM_UP"), RIM_UP);
        assert_eq!(one("ORGAN_R"), ORGAN_R);
        assert_eq!(one("ORGAN_FIRST"), ORGAN_FIRST);
        assert_eq!(one("ORGAN_STEP"), ORGAN_STEP);
        assert_eq!(one("NUT_X"), NUT_X);
        assert_eq!(one("BRIDGE_X"), BRIDGE_X);
        assert_eq!(find("BALL_R"), BALL_R);
        assert_eq!(one("SLOTS") as usize, SLOTS);
        assert_eq!(one("ARC_AT") as usize, ARC_AT);
        assert_eq!(one("KICK_AT") as usize, KICK_AT);
        assert_eq!(one("SNARE_AT") as usize, SNARE_AT);
        assert_eq!(one("CYMBAL_AT") as usize, CYMBAL_AT);
        assert_eq!(one("BAR_AT") as usize, BAR_AT);
        assert_eq!(one("CAMERA_AT") as usize, CAMERA_AT);
        assert_eq!(one("PATTERN_AT") as usize, PATTERN_AT);
        assert_eq!(one("ORGAN_AT") as usize, ORGAN_AT);
        assert_eq!(one("RUN_AT") as usize, RUN_AT);
        assert_eq!(one("RAIL_AT") as usize, RAIL_AT);
        assert_eq!(one("LIFT_AT") as usize, LIFT_AT);
        assert_eq!(one("MISC_AT") as usize, MISC_AT);
        assert_eq!(one("MAX_BALLS") as usize, MAX_BALLS);
        assert_eq!(one("MAX_FLIGHTS") as usize, MAX_FLIGHTS);
    }
}
