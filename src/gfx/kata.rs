//! The moves of the Duel: what a fighter can do, each written down as a few
//! poses and the moments they are reached.
//!
//! A move is timed from its contact: the instant its fist, foot or blade
//! arrives (or, for a guard, is arrived at; for what a blow does to the one
//! it lands on, the instant it lands). The poses before that are the
//! wind-up, which is what lets a blow be seen on its way, and can be squeezed
//! into less time when the music leaves less; the poses after it are the
//! follow-through and the way back to the guard. A fighter is always moved
//! from the pose it is in to the next pose of its move, so any move can
//! follow any other; and a move that winds up begins a moment before its
//! first pose (`enter`), so that the wind-up is gone into, not jumped into.
//!
//! A pose is not arrived at all at once. A blow is thrown from the ground
//! up: the hips and the back go first and the limb that strikes last and
//! fastest, all of them there together at the contact; a body that gathers
//! itself or settles sets off before its arms and its head, which follow
//! (`Ease::of`). And each pose says where the feet stand for it, so a lunge
//! is a step, and a blow lands with the foot that carries it.
//!
//! The poses are written for a fighter facing right, the side of its body
//! with the leading foot and the jabbing hand toward the viewer (`near`),
//! the other, with the hand and the leg that hit hardest, away (`far`).

use std::sync::LazyLock;

use super::figure::{
    ANKLE, ARMS, CURL, FEET, HAND, HIP_X, HIP_Y, JOINTS, KNEE, LEAN, LEG_REACH, LEGS, NOD, PROP, Pose, SPIN, STAND, V2,
    YAW, mix, place_leg,
};

/// How a pose is arrived at from the one before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ease {
    /// Gathering speed: arrives at full tilt (a blow).
    In,
    /// Losing speed: sets off at once and settles.
    Out,
    /// Both: sets off gently and settles.
    InOut,
    /// Held back, then all at once: the last of a blow.
    Snap,
}

impl Ease {
    pub fn at(self, u: f32) -> f32 {
        let u = u.clamp(0.0, 1.0);
        match self {
            Ease::In => u * u,
            Ease::Out => 1.0 - (1.0 - u) * (1.0 - u),
            Ease::InOut => u * u * (3.0 - 2.0 * u),
            Ease::Snap => u * u * u,
        }
    }

    /// How far along a part of the body is, `u` of the way through the time:
    /// the parts do not move as one.
    fn of(self, part: Part, u: f32) -> f32 {
        let u = u.clamp(0.0, 1.0);
        let smooth = |u: f32| Ease::InOut.at(u);
        match (self, part) {
            // A blow: the weight goes in first, the limb whips after it.
            (Ease::Snap, Part::Limb) => u.powi(4),
            (Ease::Snap, Part::Body | Part::Legs) => u * u,
            (Ease::Snap, _) => u * u * u.sqrt(),
            (Ease::In, _) => u * u,
            // Let go: the limb and the head are gone at once.
            (Ease::Out, Part::Limb | Part::Head) => 1.0 - (1.0 - u).powi(3),
            (Ease::Out, _) => 1.0 - (1.0 - u) * (1.0 - u),
            // Gathering or settling: the body first, the rest following.
            (Ease::InOut, Part::Body | Part::Legs) => smooth(u / 0.82),
            (Ease::InOut, Part::Head) => smooth((u - 0.22) / 0.78),
            (Ease::InOut, _) => smooth((u - 0.16) / 0.84),
        }
    }
}

/// The parts of a body that move each in their own time.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Body,
    Head,
    /// The limb the move strikes with.
    Limb,
    Arms,
    Legs,
}

/// Which part each of a pose's numbers belongs to, for a move that strikes
/// with `limb`.
fn part(limb: Limb, i: usize) -> Part {
    let own = match limb {
        Limb::Hand(k) => i == ARMS + 2 * k || i == ARMS + 2 * k + 1,
        Limb::Foot(k) | Limb::Knee(k) => i == LEGS + 2 * k || i == LEGS + 2 * k + 1 || i == FEET + k,
        Limb::Prop => i == ARMS + 2 || i == ARMS + 3 || i == PROP,
        Limb::None => false,
    };
    match i {
        _ if own => Part::Limb,
        HIP_X | HIP_Y | LEAN | CURL | SPIN | YAW => Part::Body,
        NOD => Part::Head,
        PROP => Part::Arms,
        i if (ARMS..LEGS).contains(&i) => Part::Arms,
        _ => Part::Legs,
    }
}

/// One pose of a move.
#[derive(Clone, Copy, Debug)]
pub struct Key {
    /// When it is reached, in seconds from the move's contact.
    pub at: f32,
    pub ease: Ease,
    pub pose: Pose,
    /// Whether the near and the far foot are on the ground on the way to it
    /// and at it. A foot that is not goes where the pose's leg puts it.
    pub plant: [bool; 2],
    /// Where the feet that are on the ground stand for it: how far in front
    /// of where the fighter stands. A foot that stands elsewhere steps there
    /// on the way to it.
    pub stance: [f32; 2],
}

impl Key {
    /// With the feet standing at `near` and `far`.
    fn wide(mut self, near: f32, far: f32) -> Self {
        self.stance = [near, far];
        self
    }
}

/// A fighter's pose from its move, and how it stands in it.
#[derive(Clone, Copy)]
pub struct Posed {
    pub pose: Pose,
    pub plant: [bool; 2],
    pub stance: [f32; 2],
    /// Seconds until the pose it is on its way to is reached.
    pub due: f32,
}

/// What a move strikes or guards with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limb {
    None,
    Hand(usize),
    Foot(usize),
    Knee(usize),
    /// The weapon in hand.
    Prop,
}

/// Where on the other fighter a blow is aimed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// The head.
    High,
    /// The chest.
    Mid,
    /// The belly.
    Low,
    /// The legs.
    Legs,
}

/// How much a blow has behind it: a flick, a solid blow, or everything.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    Light,
    Medium,
    Heavy,
}

/// A move made in the air: when the fighter leaves the ground and comes
/// down again, in seconds from contact, and how high its hips are above
/// where they stand at the contact.
#[derive(Clone, Copy, Debug)]
pub struct Air {
    pub off: f32,
    pub down: f32,
    pub high: f32,
}

/// How fast a fighter in the air falls faster, in the room's units a second
/// each second. (The cube is 2 across and a fighter 0.63 tall, so this is
/// about half again what the Earth's is: they come down a little sooner
/// than they would, as in the films.)
pub const GRAVITY: f32 = 5.0;

pub struct Move {
    #[cfg_attr(not(test), allow(dead_code))] // only the tests
    pub name: &'static str,
    pub keys: Vec<Key>,
    pub limb: Limb,
    pub zone: Zone,
    pub weight: Weight,
    pub air: Option<Air>,
    /// How far in front of where the fighter stands the limb's end is at
    /// the contact, and how high above the floor (for one standing on it).
    pub reach: f32,
    pub height: f32,
    /// How far its wind-up can be squeezed: the least share of its written
    /// length it can be done in.
    pub squeeze: f32,
    /// Seconds it takes to come into its first pose from whatever went
    /// before, ahead of that pose's time: a wind-up is gone into, not
    /// jumped into.
    pub enter: f32,
}

impl Move {
    /// Seconds from its beginning to its contact: the way into its first
    /// pose, and from that pose on.
    pub fn wind(&self) -> f32 {
        (-self.keys[0].at).max(0.0) + self.enter
    }

    /// Seconds from its contact to its last pose.
    pub fn rest(&self) -> f32 {
        self.keys.last().map_or(0.0, |k| k.at).max(0.0)
    }

    /// When the limb sets off for the contact: the pose before it.
    pub fn cocked(&self) -> f32 {
        self.keys.iter().rev().find(|k| k.at < -1e-4).map_or(-0.06, |k| k.at)
    }

    /// The pose `t` seconds from the contact, for a fighter that began the
    /// move `begun` seconds from it in the pose `from`, the wind-up taking
    /// `squeeze` of its written time; and how it stands.
    pub fn pose(&self, t: f32, begun: f32, from: &Pose, squeeze: f32) -> Posed {
        let when = |k: &Key| if k.at < 0.0 { k.at * squeeze } else { k.at };
        let next = self.keys.iter().position(|k| when(k) > t);
        match next {
            None => {
                let last = self.keys.last().unwrap();
                Posed {
                    pose: last.pose,
                    plant: last.plant,
                    stance: last.stance,
                    due: 0.0,
                }
            }
            Some(i) => {
                let k = &self.keys[i];
                let (t0, p0) = if i == 0 || when(&self.keys[i - 1]) < begun {
                    (begun, *from)
                } else {
                    (when(&self.keys[i - 1]), self.keys[i - 1].pose)
                };
                let u = if when(k) - t0 > 1e-5 {
                    (t - t0) / (when(k) - t0)
                } else {
                    1.0
                };
                let pose = Pose(std::array::from_fn(|n| {
                    mix(p0.0[n], k.pose.0[n], k.ease.of(part(self.limb, n), u))
                }));
                Posed {
                    pose,
                    plant: k.plant,
                    stance: k.stance,
                    due: when(k) - t,
                }
            }
        }
    }

    /// The pose at the contact, and how it stands in it.
    pub fn contact(&self) -> Option<&Key> {
        self.keys.iter().find(|k| k.at.abs() < 1e-4)
    }
}

/// The joints of a fighter standing at `x` on a floor at height 0 in `pose`,
/// its planted feet where `stance` puts them: its hips come down until both
/// are within reach.
pub fn standing(pose: &Pose, plant: [bool; 2], stance: [f32; 2], x: f32, facing: f32) -> [V2; JOINTS] {
    let mut root = [x, STAND];
    let hip_x = x + pose.0[HIP_X] * facing;
    for (i, planted) in plant.iter().enumerate() {
        if *planted {
            let dx = x + stance[i] * facing - hip_x;
            let most = (LEG_REACH * LEG_REACH * 0.985 - dx * dx).max(0.0).sqrt();
            root[1] = root[1].min(most - pose.0[HIP_Y]);
        }
    }
    let mut j = pose.joints(root, facing);
    for (i, planted) in plant.iter().enumerate() {
        if *planted {
            place_leg(&mut j, i, [x + stance[i] * facing, 0.0], facing, [facing, 0.0]);
        }
    }
    j
}

/// The moves, by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mv {
    Guard,
    // Hands.
    Jab,
    Cross,
    Overhand,
    Uppercut,
    Body,
    Backfist,
    Palm,
    Hammer,
    // Feet.
    Front,
    Round,
    Side,
    Spin,
    Axe,
    Sweep,
    Knee,
    Flying,
    // Guards.
    BlockHigh,
    BlockMid,
    BlockLow,
    Parry,
    // What a blow does.
    HitHigh,
    HitMid,
    HitLow,
    Stagger,
    Thrown,
    Lie,
    KipUp,
    /// Up off its back feet first, into whoever stands over it.
    Upkick,
    // In the air.
    Crouch,
    Rise,
    Tuck,
    Fall,
    Land,
    /// A leap: `Rise`, `Tuck` and `Fall` in turn, by how far through its
    /// flight the fighter is (see `leap`).
    Leap,
    /// Crouched against a wall, feet on it, about to spring off.
    Cling,
    /// A blow from above, come down with: the fist, and the foot.
    Smash,
    Dive,
    // Out of the way.
    Duck,
    Sway,
    // With a blade in the far hand.
    Ready,
    Slash,
    Rising,
    Thrust,
    Reap,
    WardHigh,
    WardLow,
    // Powers.
    Gather,
    Cast,
    /// Through the other fighter and out the far side, cutting on the way.
    Dash,
    // Holds.
    Grab,
    Bow,
    /// The bow the two make to each other before a fight: to attention, down
    /// from the hips, held, and up again. Timed in seconds, from the moment
    /// it is deepest.
    Salute,
}

const ALL: [Mv; 53] = [
    Mv::Guard,
    Mv::Jab,
    Mv::Cross,
    Mv::Overhand,
    Mv::Uppercut,
    Mv::Body,
    Mv::Backfist,
    Mv::Palm,
    Mv::Hammer,
    Mv::Front,
    Mv::Round,
    Mv::Side,
    Mv::Spin,
    Mv::Axe,
    Mv::Sweep,
    Mv::Knee,
    Mv::Flying,
    Mv::BlockHigh,
    Mv::BlockMid,
    Mv::BlockLow,
    Mv::Parry,
    Mv::HitHigh,
    Mv::HitMid,
    Mv::HitLow,
    Mv::Stagger,
    Mv::Thrown,
    Mv::Lie,
    Mv::KipUp,
    Mv::Upkick,
    Mv::Crouch,
    Mv::Rise,
    Mv::Tuck,
    Mv::Fall,
    Mv::Land,
    Mv::Leap,
    Mv::Cling,
    Mv::Smash,
    Mv::Dive,
    Mv::Duck,
    Mv::Sway,
    Mv::Ready,
    Mv::Slash,
    Mv::Rising,
    Mv::Thrust,
    Mv::Reap,
    Mv::WardHigh,
    Mv::WardLow,
    Mv::Gather,
    Mv::Cast,
    Mv::Dash,
    Mv::Grab,
    Mv::Bow,
    Mv::Salute,
];

impl Mv {
    pub fn get(self) -> &'static Move {
        &LIBRARY[ALL.iter().position(|m| *m == self).unwrap()]
    }
}

/// How far in front of where a fighter stands its leading foot is, and how
/// far behind its other foot.
pub const STANCE: [f32; 2] = [0.13, -0.14];

/// The guard every move sets out from and comes back to: low on bent knees,
/// weight a little forward, the leading fist out at the height of the chin,
/// the other by the cheek.
pub const GUARD: Pose = Pose::ZERO
    .hips(0.0, -0.1)
    .spine(9.0, 6.0, -7.0)
    .near(56.0, 110.0)
    .far(28.0, 146.0);

/// The guard with a blade: it stands up and forward from the far hand, held
/// out before the chest.
pub const READY: Pose = Pose::ZERO
    .hips(0.0, -0.12)
    .spine(6.0, 5.0, -4.0)
    .near(40.0, 96.0)
    .far(58.0, 62.0)
    .prop(38.0);

/// How long a blade is, from the hand that holds it to its point; and how
/// far along it a cut lands.
pub const BLADE: f32 = 0.34;
pub const EDGE: f32 = 0.78;

/// The pose of a leap `u` of the way through its flight (0 as it leaves
/// the ground, 1 as it comes down), turning head over heels `flips` times.
pub fn leap(u: f32, flips: f32) -> Pose {
    let pose = |mv: Mv| mv.get().keys[0].pose;
    let (rise, tuck, fall) = (pose(Mv::Rise), pose(Mv::Tuck), pose(Mv::Fall));
    // A leap that turns over stays tucked for longer, as one does.
    let tucked = if flips.abs() > 0.2 { 1.0 } else { 0.45 };
    let a = Ease::InOut.at(u / 0.3) * tucked;
    let b = Ease::InOut.at((u - 0.66) / 0.3);
    let mut p = rise.toward(&tuck, a).toward(&fall, b);
    let turned = Ease::InOut.at((u - 0.08) / 0.84);
    p.0[super::figure::SPIN] += flips * std::f32::consts::TAU * turned;
    p
}

/// The pose of a leap off a wall, over whoever stands under it: tucked from
/// the first, and turning over only once it is past.
pub fn spring(u: f32, flips: f32) -> Pose {
    let pose = |mv: Mv| mv.get().keys[0].pose;
    let mut p = pose(Mv::Tuck).toward(&pose(Mv::Fall), Ease::InOut.at((u - 0.7) / 0.28));
    p.0[super::figure::SPIN] += flips * std::f32::consts::TAU * Ease::InOut.at((u - 0.3) / 0.64);
    p
}

const BOTH: [bool; 2] = [true, true];
/// Standing on the leading foot alone, and on the other alone.
const ON_NEAR: [bool; 2] = [true, false];
const ON_FAR: [bool; 2] = [false, true];
const NEITHER: [bool; 2] = [false, false];

fn key(at: f32, ease: Ease, pose: Pose) -> Key {
    on(BOTH, at, ease, pose)
}

fn on(plant: [bool; 2], at: f32, ease: Ease, pose: Pose) -> Key {
    Key {
        at,
        ease,
        pose,
        plant,
        stance: STANCE,
    }
}

fn strike(name: &'static str, limb: Limb, zone: Zone, weight: Weight, keys: Vec<Key>) -> Move {
    // (Only what has a wind-up has a way into it: a guard or a stagger is
    // written from the instant it is called for.)
    let winds = keys[0].at < -0.01;
    Move {
        name,
        limb,
        zone,
        weight,
        air: None,
        reach: 0.0,
        height: 0.0,
        squeeze: match weight {
            Weight::Light => 0.45,
            Weight::Medium => 0.55,
            Weight::Heavy => 0.65,
        },
        enter: match (winds, weight) {
            (false, _) => 0.0,
            (true, Weight::Light) => 0.09,
            (true, Weight::Medium) => 0.11,
            (true, Weight::Heavy) => 0.13,
        },
        keys,
    }
}

fn pose_only(name: &'static str, keys: Vec<Key>) -> Move {
    strike(name, Limb::None, Zone::Mid, Weight::Light, keys)
}

fn build(mv: Mv) -> Move {
    use Ease::*;
    let g = GUARD;
    match mv {
        Mv::Guard => pose_only("guard", vec![key(0.0, InOut, g)]),

        // ---- Hands -------------------------------------------------------------
        Mv::Jab => strike(
            "jab",
            Limb::Hand(0),
            Zone::High,
            Weight::Light,
            vec![
                key(
                    -0.1,
                    InOut,
                    g.hips(-0.06, -0.14).spine(5.0, 6.0, -3.0).near(40.0, 138.0),
                ),
                key(
                    0.0,
                    Snap,
                    g.hips(0.24, -0.2)
                        .spine(22.0, 8.0, -15.0)
                        .near(136.0, 3.0)
                        .far(16.0, 150.0),
                )
                .wide(0.25, -0.14),
                key(0.09, Out, g.hips(0.14, -0.16).spine(15.0, 7.0, -9.0).near(74.0, 96.0)).wide(0.22, -0.14),
                key(0.24, InOut, g),
            ],
        ),
        Mv::Cross => strike(
            "cross",
            Limb::Hand(1),
            Zone::High,
            Weight::Heavy,
            vec![
                key(
                    -0.26,
                    InOut,
                    g.hips(-0.12, -0.18)
                        .spine(2.0, 2.0, 2.0)
                        .near(62.0, 100.0)
                        .far(-30.0, 140.0),
                ),
                key(
                    -0.08,
                    InOut,
                    g.hips(-0.16, -0.22)
                        .spine(-3.0, 2.0, 4.0)
                        .near(66.0, 96.0)
                        .far(-46.0, 148.0),
                ),
                key(
                    0.0,
                    Snap,
                    g.hips(0.36, -0.3)
                        .spine(30.0, 8.0, -20.0)
                        .near(-36.0, 60.0)
                        .far(148.0, 2.0),
                )
                .wide(0.28, -0.15),
                key(
                    0.17,
                    Out,
                    g.hips(0.24, -0.22)
                        .spine(20.0, 8.0, -10.0)
                        .near(10.0, 116.0)
                        .far(84.0, 76.0),
                )
                .wide(0.25, -0.15),
                key(0.36, InOut, g),
            ],
        ),
        Mv::Overhand => strike(
            "overhand",
            Limb::Hand(0),
            Zone::High,
            Weight::Medium,
            vec![
                key(
                    -0.2,
                    InOut,
                    g.hips(-0.1, -0.12)
                        .spine(-9.0, -2.0, 6.0)
                        .near(204.0, 58.0)
                        .far(30.0, 124.0),
                ),
                key(
                    0.0,
                    Snap,
                    g.hips(0.28, -0.26)
                        .spine(30.0, 10.0, -14.0)
                        .near(134.0, 18.0)
                        .far(-24.0, 84.0),
                )
                .wide(0.26, -0.15),
                key(
                    0.12,
                    Out,
                    g.hips(0.22, -0.26)
                        .spine(32.0, 10.0, -12.0)
                        .near(76.0, 24.0)
                        .far(-10.0, 100.0),
                )
                .wide(0.24, -0.15),
                key(0.3, InOut, g),
            ],
        ),
        Mv::Uppercut => strike(
            "uppercut",
            Limb::Hand(1),
            Zone::High,
            Weight::Heavy,
            vec![
                key(
                    -0.25,
                    InOut,
                    g.hips(0.02, -0.36)
                        .spine(28.0, 12.0, -8.0)
                        .near(52.0, 112.0)
                        .far(-24.0, 76.0),
                ),
                key(
                    -0.07,
                    InOut,
                    g.hips(0.1, -0.42)
                        .spine(32.0, 12.0, -8.0)
                        .near(50.0, 114.0)
                        .far(-10.0, 64.0),
                )
                .wide(0.18, -0.12),
                key(
                    0.0,
                    Snap,
                    g.hips(0.52, 0.02)
                        .spine(8.0, -4.0, 4.0)
                        .near(-24.0, 92.0)
                        .far(74.0, 82.0),
                )
                .wide(0.27, -0.02),
                key(
                    0.14,
                    Out,
                    g.hips(0.5, 0.04)
                        .spine(0.0, -6.0, 10.0)
                        .near(-28.0, 86.0)
                        .far(146.0, 46.0),
                )
                .wide(0.27, -0.02),
                key(0.4, InOut, g),
            ],
        ),
        Mv::Body => strike(
            "body",
            Limb::Hand(1),
            Zone::Low,
            Weight::Medium,
            vec![
                key(
                    -0.18,
                    InOut,
                    g.hips(-0.08, -0.28)
                        .spine(14.0, 8.0, -4.0)
                        .near(62.0, 100.0)
                        .far(-34.0, 122.0),
                ),
                key(
                    0.0,
                    Snap,
                    g.hips(0.38, -0.38)
                        .spine(36.0, 8.0, -24.0)
                        .near(-40.0, 56.0)
                        .far(134.0, 3.0),
                )
                .wide(0.28, -0.15),
                key(0.12, Out, g.hips(0.26, -0.3).spine(26.0, 8.0, -14.0).far(72.0, 84.0)).wide(0.25, -0.15),
                key(0.3, InOut, g),
            ],
        ),
        Mv::Backfist => strike(
            "backfist",
            Limb::Hand(0),
            Zone::High,
            Weight::Light,
            vec![
                key(
                    -0.09,
                    InOut,
                    g.hips(-0.04, -0.12).spine(6.0, 9.0, -4.0).near(88.0, 152.0),
                ),
                key(
                    0.0,
                    Snap,
                    g.hips(0.2, -0.17)
                        .spine(16.0, 6.0, -11.0)
                        .near(120.0, 4.0)
                        .far(6.0, 138.0),
                )
                .wide(0.23, -0.14),
                key(0.1, Out, g.hips(0.1, -0.13).near(80.0, 76.0)).wide(0.2, -0.14),
                key(0.22, InOut, g),
            ],
        ),
        Mv::Palm => strike(
            "palm",
            Limb::Hand(0),
            Zone::Mid,
            Weight::Heavy,
            vec![
                key(
                    -0.28,
                    InOut,
                    g.hips(-0.14, -0.26)
                        .spine(4.0, 4.0, 0.0)
                        .near(-22.0, 112.0)
                        .far(-32.0, 120.0),
                ),
                key(
                    -0.08,
                    InOut,
                    g.hips(-0.18, -0.3)
                        .spine(0.0, 4.0, 2.0)
                        .near(-28.0, 116.0)
                        .far(-38.0, 124.0),
                ),
                key(
                    0.0,
                    Snap,
                    g.hips(0.36, -0.32)
                        .spine(28.0, 8.0, -14.0)
                        .near(126.0, 4.0)
                        .far(118.0, 10.0),
                )
                .wide(0.28, -0.15),
                key(
                    0.16,
                    Out,
                    g.hips(0.28, -0.28)
                        .spine(22.0, 8.0, -10.0)
                        .near(106.0, 30.0)
                        .far(96.0, 40.0),
                )
                .wide(0.26, -0.15),
                key(0.36, InOut, g),
            ],
        ),
        Mv::Hammer => strike(
            "hammer",
            Limb::Hand(1),
            Zone::High,
            Weight::Heavy,
            vec![
                key(
                    -0.27,
                    InOut,
                    g.hips(-0.04, 0.0)
                        .spine(-12.0, -6.0, 6.0)
                        .near(46.0, 96.0)
                        .far(186.0, 30.0),
                ),
                key(
                    -0.08,
                    InOut,
                    g.hips(-0.04, 0.03)
                        .spine(-17.0, -6.0, 8.0)
                        .near(44.0, 96.0)
                        .far(198.0, 36.0),
                ),
                key(
                    0.0,
                    Snap,
                    g.hips(0.32, -0.3)
                        .spine(34.0, 12.0, -18.0)
                        .near(-30.0, 70.0)
                        .far(150.0, 10.0),
                )
                .wide(0.27, -0.15),
                key(
                    0.15,
                    Out,
                    g.hips(0.3, -0.36)
                        .spine(40.0, 12.0, -16.0)
                        .near(-20.0, 80.0)
                        .far(84.0, 10.0),
                )
                .wide(0.27, -0.15),
                key(0.36, InOut, g),
            ],
        ),

        // ---- Feet --------------------------------------------------------------
        Mv::Front => strike(
            "front kick",
            Limb::Foot(1),
            Zone::Low,
            Weight::Medium,
            vec![
                on(
                    ON_NEAR,
                    -0.2,
                    InOut,
                    g.hips(0.1, -0.04)
                        .spine(-2.0, 6.0, 0.0)
                        .near(48.0, 104.0)
                        .far(44.0, 112.0)
                        .far_leg(96.0, 126.0),
                ),
                on(
                    ON_NEAR,
                    0.0,
                    Snap,
                    g.hips(0.3, 0.0)
                        .spine(-24.0, 4.0, 10.0)
                        .near(60.0, 70.0)
                        .far(-40.0, 40.0)
                        .far_leg(93.0, 3.0)
                        .feet(0.0, -22.0),
                ),
                on(
                    ON_NEAR,
                    0.11,
                    Out,
                    g.hips(0.16, -0.02).spine(-8.0, 4.0, 2.0).far_leg(88.0, 110.0),
                ),
                key(0.3, InOut, g),
            ],
        ),
        Mv::Round => strike(
            "roundhouse",
            Limb::Foot(1),
            Zone::High,
            Weight::Heavy,
            vec![
                key(-0.3, InOut, g.hips(-0.08, -0.2).spine(12.0, 6.0, -2.0).yaw(-18.0)),
                on(
                    ON_NEAR,
                    -0.12,
                    InOut,
                    g.hips(0.1, -0.02)
                        .spine(-12.0, 2.0, 2.0)
                        .near(74.0, 70.0)
                        .far(0.0, 100.0)
                        .far_leg(80.0, 128.0)
                        .yaw(8.0),
                ),
                on(
                    ON_NEAR,
                    0.0,
                    Snap,
                    g.hips(0.3, 0.02)
                        .spine(-42.0, -2.0, 18.0)
                        .near(86.0, 24.0)
                        .far(-56.0, 16.0)
                        .far_leg(121.0, 3.0)
                        .feet(0.0, -34.0)
                        .yaw(20.0),
                ),
                on(
                    ON_NEAR,
                    0.13,
                    Out,
                    g.hips(0.14, -0.02)
                        .spine(-18.0, 2.0, 6.0)
                        .far_leg(92.0, 116.0)
                        .yaw(12.0),
                ),
                key(0.34, InOut, g),
            ],
        ),
        Mv::Side => strike(
            "side kick",
            Limb::Foot(0),
            Zone::Mid,
            Weight::Heavy,
            vec![
                // (The back foot is brought up behind the leading one, to
                // stand on.)
                key(-0.3, InOut, g.hips(0.0, -0.14).spine(6.0, 6.0, -2.0)).wide(0.13, 0.0),
                on(
                    ON_FAR,
                    -0.11,
                    InOut,
                    g.hips(0.04, -0.02)
                        .spine(-12.0, 4.0, 4.0)
                        .near(52.0, 112.0)
                        .far(42.0, 114.0)
                        .near_leg(104.0, 132.0),
                )
                .wide(0.13, 0.0),
                on(
                    ON_FAR,
                    0.0,
                    Snap,
                    g.hips(0.24, 0.0)
                        .spine(-50.0, -4.0, 30.0)
                        .near(76.0, 20.0)
                        .far(-16.0, 96.0)
                        .near_leg(97.0, 3.0)
                        .feet(-30.0, 0.0),
                )
                .wide(0.13, 0.0),
                on(
                    ON_FAR,
                    0.12,
                    Out,
                    g.hips(0.1, -0.02).spine(-20.0, 0.0, 10.0).near_leg(96.0, 118.0),
                )
                .wide(0.13, 0.0),
                key(0.32, InOut, g),
            ],
        ),
        Mv::Spin => strike(
            "spinning kick",
            Limb::Foot(1),
            Zone::Mid,
            Weight::Heavy,
            vec![
                key(-0.34, InOut, g.hips(-0.04, -0.18).spine(12.0, 6.0, -2.0).yaw(-24.0)),
                on(
                    ON_NEAR,
                    -0.13,
                    In,
                    g.hips(0.0, -0.06)
                        .spine(20.0, 6.0, -10.0)
                        .near(40.0, 80.0)
                        .far(40.0, 90.0)
                        .far_leg(-30.0, 110.0)
                        .yaw(110.0),
                ),
                on(
                    ON_NEAR,
                    0.0,
                    Snap,
                    g.hips(-0.24, 0.0)
                        .spine(44.0, 4.0, -30.0)
                        .near(20.0, 50.0)
                        .far(70.0, 40.0)
                        .far_leg(-97.0, 3.0)
                        .feet(0.0, 30.0)
                        .yaw(180.0),
                ),
                on(
                    ON_NEAR,
                    0.14,
                    Out,
                    g.hips(-0.06, -0.02)
                        .spine(16.0, 4.0, -8.0)
                        .far_leg(-40.0, 108.0)
                        .yaw(90.0),
                ),
                key(0.34, InOut, g),
            ],
        ),
        Mv::Axe => strike(
            "axe kick",
            Limb::Foot(1),
            Zone::High,
            Weight::Heavy,
            vec![
                on(
                    ON_NEAR,
                    -0.3,
                    InOut,
                    g.hips(0.04, -0.02).spine(-4.0, 2.0, 0.0).far_leg(64.0, 64.0),
                ),
                on(
                    ON_NEAR,
                    -0.1,
                    Out,
                    g.hips(0.12, 0.04)
                        .spine(-28.0, -2.0, 10.0)
                        .near(70.0, 34.0)
                        .far(-40.0, 34.0)
                        .far_leg(166.0, 2.0)
                        .feet(0.0, -10.0),
                ),
                on(
                    ON_NEAR,
                    0.0,
                    Snap,
                    g.hips(0.22, 0.0)
                        .spine(-10.0, 2.0, 2.0)
                        .near(40.0, 70.0)
                        .far(10.0, 60.0)
                        .far_leg(124.0, 2.0)
                        .feet(0.0, 20.0),
                ),
                on(
                    ON_NEAR,
                    0.12,
                    Out,
                    g.hips(0.2, -0.1).spine(12.0, 6.0, -4.0).far_leg(60.0, 16.0),
                ),
                key(0.32, InOut, g),
            ],
        ),
        Mv::Sweep => strike(
            "sweep",
            Limb::Foot(1),
            Zone::Legs,
            Weight::Heavy,
            vec![
                key(-0.3, InOut, g.hips(0.0, -0.4).spine(28.0, 12.0, -16.0).yaw(-30.0)),
                on(
                    ON_NEAR,
                    -0.13,
                    InOut,
                    g.hips(0.0, -0.5)
                        .spine(36.0, 14.0, -24.0)
                        .near(60.0, 30.0)
                        .far(-20.0, 40.0)
                        .far_leg(66.0, 0.0)
                        .feet(0.0, -24.0)
                        .yaw(-180.0),
                ),
                on(
                    ON_NEAR,
                    0.0,
                    In,
                    g.hips(0.08, -0.5)
                        .spine(34.0, 12.0, -24.0)
                        .near(50.0, 40.0)
                        .far(-60.0, 16.0)
                        .far_leg(66.0, 0.0)
                        .feet(0.0, -24.0)
                        .yaw(0.0),
                ),
                on(
                    ON_NEAR,
                    0.13,
                    Out,
                    g.hips(0.08, -0.48)
                        .spine(28.0, 12.0, -16.0)
                        .far_leg(66.0, 6.0)
                        .feet(0.0, -24.0)
                        .yaw(50.0),
                ),
                key(0.38, InOut, g),
            ],
        ),
        Mv::Knee => strike(
            "knee",
            Limb::Knee(1),
            Zone::Low,
            Weight::Medium,
            vec![
                key(
                    -0.18,
                    InOut,
                    g.hips(0.04, -0.16)
                        .spine(12.0, 8.0, -4.0)
                        .near(104.0, 40.0)
                        .far(96.0, 50.0),
                ),
                on(
                    ON_NEAR,
                    0.0,
                    Snap,
                    g.hips(0.5, 0.05)
                        .spine(-14.0, 8.0, 4.0)
                        .near(60.0, 96.0)
                        .far(52.0, 104.0)
                        .far_leg(104.0, 130.0),
                )
                .wide(0.22, -0.14),
                on(ON_NEAR, 0.1, Out, g.hips(0.3, 0.0).far_leg(72.0, 104.0)).wide(0.22, -0.14),
                key(0.27, InOut, g),
            ],
        ),
        Mv::Flying => Move {
            air: Some(Air {
                off: -0.32,
                down: 0.25,
                high: 0.2,
            }),
            ..strike(
                "flying kick",
                Limb::Foot(0),
                Zone::High,
                Weight::Heavy,
                vec![
                    key(
                        -0.35,
                        InOut,
                        g.hips(0.0, -0.42)
                            .spine(28.0, 10.0, -14.0)
                            .near(-30.0, 40.0)
                            .far(-44.0, 50.0),
                    ),
                    on(
                        NEITHER,
                        -0.15,
                        Out,
                        g.hips(0.0, 0.0)
                            .spine(8.0, 6.0, -2.0)
                            .near(120.0, 30.0)
                            .far(100.0, 40.0)
                            .near_leg(96.0, 126.0)
                            .far_leg(70.0, 132.0),
                    ),
                    on(
                        NEITHER,
                        0.0,
                        Snap,
                        g.hips(0.0, 0.0)
                            .spine(-30.0, -2.0, 16.0)
                            .near(60.0, 30.0)
                            .far(-50.0, 30.0)
                            .near_leg(104.0, 3.0)
                            .far_leg(64.0, 136.0)
                            .feet(-30.0, 0.0),
                    ),
                    on(
                        NEITHER,
                        0.13,
                        Out,
                        g.hips(0.0, 0.0)
                            .spine(4.0, 4.0, 0.0)
                            .near_leg(40.0, 50.0)
                            .far_leg(10.0, 60.0),
                    ),
                    on(
                        NEITHER,
                        0.24,
                        InOut,
                        g.hips(0.0, 0.0)
                            .spine(10.0, 6.0, -4.0)
                            .near_leg(24.0, 30.0)
                            .far_leg(-6.0, 34.0),
                    ),
                    key(0.31, Out, g.hips(0.0, -0.38).spine(26.0, 10.0, -16.0).near(40.0, 50.0)),
                    key(0.5, InOut, g),
                ],
            )
        },

        // ---- Guards ------------------------------------------------------------
        Mv::BlockHigh => strike(
            "high block",
            Limb::Hand(0),
            Zone::High,
            Weight::Light,
            vec![
                key(
                    0.0,
                    Out,
                    g.hips(-0.12, -0.22)
                        .spine(2.0, 12.0, 10.0)
                        .near(120.0, 136.0)
                        .far(102.0, 142.0),
                )
                .wide(0.09, -0.19),
                key(
                    0.07,
                    Out,
                    g.hips(-0.24, -0.26)
                        .spine(-8.0, 10.0, 10.0)
                        .near(114.0, 140.0)
                        .far(96.0, 146.0),
                )
                .wide(0.08, -0.21),
                key(0.28, InOut, g),
            ],
        ),
        Mv::BlockMid => strike(
            "body block",
            Limb::Hand(0),
            Zone::Low,
            Weight::Light,
            vec![
                key(
                    0.0,
                    Out,
                    g.hips(-0.1, -0.3)
                        .spine(22.0, 20.0, -6.0)
                        .near(30.0, 146.0)
                        .far(14.0, 150.0),
                )
                .wide(0.09, -0.19),
                key(
                    0.07,
                    Out,
                    g.hips(-0.2, -0.34)
                        .spine(20.0, 22.0, -6.0)
                        .near(26.0, 148.0)
                        .far(10.0, 152.0),
                )
                .wide(0.08, -0.21),
                key(0.28, InOut, g),
            ],
        ),
        Mv::BlockLow => strike(
            "shin check",
            Limb::Foot(0),
            Zone::Legs,
            Weight::Light,
            vec![
                on(
                    ON_FAR,
                    0.0,
                    Out,
                    g.hips(-0.1, -0.04)
                        .spine(6.0, 10.0, -2.0)
                        .near(40.0, 60.0)
                        .near_leg(70.0, 104.0)
                        .feet(-20.0, 0.0),
                ),
                on(
                    ON_FAR,
                    0.08,
                    Out,
                    g.hips(-0.16, -0.06).spine(2.0, 10.0, -2.0).near_leg(62.0, 98.0),
                ),
                key(0.28, InOut, g),
            ],
        ),
        Mv::Parry => strike(
            "parry",
            Limb::Hand(0),
            Zone::Mid,
            Weight::Light,
            vec![
                key(
                    -0.1,
                    InOut,
                    g.hips(-0.06, -0.14).spine(4.0, 6.0, -2.0).near(44.0, 130.0),
                ),
                key(
                    0.0,
                    Snap,
                    g.hips(0.1, -0.18)
                        .spine(16.0, 8.0, -8.0)
                        .near(108.0, 20.0)
                        .far(10.0, 140.0),
                )
                .wide(0.18, -0.14),
                key(0.1, Out, g.near(78.0, 70.0)),
                key(0.24, InOut, g),
            ],
        ),

        // ---- What a blow does ---------------------------------------------------
        Mv::HitHigh => pose_only(
            "hit high",
            vec![
                // The head is thrown back and the chest after it;
                key(
                    0.03,
                    Out,
                    g.hips(-0.1, -0.06)
                        .spine(-20.0, -16.0, -40.0)
                        .near(6.0, 36.0)
                        .far(-26.0, 44.0),
                )
                .wide(0.1, -0.2),
                // it reels, on its heels;
                key(
                    0.13,
                    InOut,
                    g.hips(-0.22, -0.14)
                        .spine(-16.0, -8.0, -14.0)
                        .near(30.0, 64.0)
                        .far(-6.0, 84.0),
                )
                .wide(0.07, -0.23),
                key(0.32, InOut, g),
            ],
        ),
        Mv::HitMid => pose_only(
            "hit mid",
            vec![
                // The chest caves round the blow, the head and the arms
                // thrown forward of it;
                key(
                    0.03,
                    Out,
                    g.hips(-0.22, -0.16)
                        .spine(18.0, 34.0, 28.0)
                        .near(78.0, 30.0)
                        .far(62.0, 40.0),
                )
                .wide(0.1, -0.2),
                key(
                    0.13,
                    InOut,
                    g.hips(-0.2, -0.2)
                        .spine(20.0, 22.0, 8.0)
                        .near(62.0, 80.0)
                        .far(42.0, 100.0),
                )
                .wide(0.08, -0.22),
                key(0.32, InOut, g),
            ],
        ),
        Mv::HitLow => pose_only(
            "hit low",
            vec![
                // Folded over it, the hips driven back;
                key(
                    0.03,
                    Out,
                    g.hips(-0.34, -0.22)
                        .spine(46.0, 32.0, 28.0)
                        .near(56.0, 30.0)
                        .far(44.0, 40.0),
                )
                .wide(0.1, -0.2),
                key(
                    0.14,
                    InOut,
                    g.hips(-0.26, -0.26)
                        .spine(36.0, 24.0, 10.0)
                        .near(40.0, 92.0)
                        .far(30.0, 102.0),
                )
                .wide(0.08, -0.22),
                key(0.34, InOut, g),
            ],
        ),
        Mv::Stagger => pose_only(
            "stagger",
            vec![
                // Blown back: the back arched, the arms flung behind;
                key(
                    0.035,
                    Out,
                    g.hips(-0.14, -0.04)
                        .spine(-30.0, -18.0, -34.0)
                        .near(-44.0, 26.0)
                        .far(-84.0, 16.0),
                )
                .wide(0.12, -0.17),
                // then low over its feet to stop the slide, a hand out
                // before it;
                key(
                    0.17,
                    InOut,
                    g.hips(-0.1, -0.44)
                        .spine(38.0, 14.0, -26.0)
                        .near(84.0, 20.0)
                        .far(-36.0, 30.0),
                )
                .wide(0.16, -0.24),
                key(
                    0.3,
                    InOut,
                    g.hips(-0.04, -0.3)
                        .spine(26.0, 12.0, -14.0)
                        .near(56.0, 70.0)
                        .far(20.0, 96.0),
                )
                .wide(0.14, -0.2),
                key(0.42, InOut, g),
            ],
        ),
        Mv::Thrown => pose_only(
            "thrown",
            vec![on(
                NEITHER,
                0.07,
                Out,
                Pose::ZERO
                    .spine(-16.0, -12.0, -14.0)
                    .near(-50.0, 26.0)
                    .far(-96.0, 16.0)
                    .near_leg(52.0, 34.0)
                    .far_leg(74.0, 48.0)
                    .spin(-62.0),
            )],
        ),
        Mv::Lie => pose_only(
            "lie",
            vec![on(
                NEITHER,
                0.1,
                Out,
                Pose::ZERO
                    .hips(0.0, -0.89)
                    .spine(-2.0, -4.0, -6.0)
                    .near(-14.0, 0.0)
                    .far(-10.0, 30.0)
                    .near_leg(6.0, 8.0)
                    .far_leg(26.0, 40.0)
                    .spin(-90.0),
            )],
        ),
        Mv::KipUp => pose_only(
            "kip-up",
            vec![
                // Legs swung back over the head, hands planted by the ears;
                on(
                    NEITHER,
                    -0.22,
                    InOut,
                    Pose::ZERO
                        .hips(0.0, -0.73)
                        .spine(30.0, 26.0, 20.0)
                        .near(170.0, 100.0)
                        .far(160.0, 104.0)
                        .near_leg(128.0, 20.0)
                        .far_leg(120.0, 30.0)
                        .spin(-96.0),
                ),
                // thrown forward and up, the back arched;
                on(
                    NEITHER,
                    -0.07,
                    In,
                    Pose::ZERO
                        .hips(0.0, -0.27)
                        .spine(-24.0, -14.0, -10.0)
                        .near(40.0, 20.0)
                        .far(20.0, 30.0)
                        .near_leg(30.0, 70.0)
                        .far_leg(16.0, 84.0)
                        .spin(-50.0),
                ),
                // and onto the feet, in a deep crouch.
                key(
                    0.0,
                    Out,
                    g.hips(0.0, -0.46)
                        .spine(30.0, 12.0, -18.0)
                        .near(70.0, 40.0)
                        .far(50.0, 50.0),
                ),
                key(0.2, InOut, g),
            ],
        ),
        Mv::Upkick => strike(
            "kip-up kick",
            Limb::Foot(0),
            Zone::Low,
            Weight::Medium,
            vec![
                // On its back, the knees drawn up to the chest, hands by
                // the ears;
                on(
                    NEITHER,
                    -0.24,
                    InOut,
                    Pose::ZERO
                        .hips(0.0, -0.69)
                        .spine(10.0, 12.0, 16.0)
                        .near(17.0, 0.0)
                        .far(22.0, 6.0)
                        .near_leg(116.0, 76.0)
                        .far_leg(108.0, 84.0)
                        .spin(-100.0),
                ),
                // both feet driven up and out, the hips thrown after them;
                on(
                    NEITHER,
                    0.0,
                    Snap,
                    Pose::ZERO
                        .hips(0.08, -0.57)
                        .spine(-6.0, -4.0, 6.0)
                        .near(-21.0, 0.0)
                        .far(-16.0, 4.0)
                        .near_leg(36.0, 0.0)
                        .far_leg(27.0, 9.0)
                        .feet(-28.0, -28.0)
                        .spin(-106.0),
                ),
                // which carries it up and over, the back arched;
                on(
                    NEITHER,
                    0.12,
                    In,
                    Pose::ZERO
                        .hips(0.08, -0.27)
                        .spine(-24.0, -14.0, -10.0)
                        .near(40.0, 20.0)
                        .far(20.0, 30.0)
                        .near_leg(30.0, 70.0)
                        .far_leg(16.0, 84.0)
                        .spin(-50.0),
                ),
                // and onto its feet, in a deep crouch.
                key(
                    0.24,
                    Out,
                    g.hips(0.0, -0.46)
                        .spine(30.0, 12.0, -18.0)
                        .near(70.0, 40.0)
                        .far(50.0, 50.0),
                ),
                key(0.44, InOut, g),
            ],
        ),

        // ---- In the air ---------------------------------------------------------
        Mv::Crouch => pose_only(
            "crouch",
            vec![key(
                0.0,
                InOut,
                g.hips(0.0, -0.42)
                    .spine(27.0, 10.0, -14.0)
                    .near(-30.0, 40.0)
                    .far(-42.0, 50.0),
            )],
        ),
        Mv::Rise => pose_only(
            "rise",
            vec![on(
                NEITHER,
                0.0,
                Out,
                Pose::ZERO
                    .spine(-4.0, -2.0, 4.0)
                    .near(150.0, 20.0)
                    .far(136.0, 26.0)
                    .near_leg(8.0, 14.0)
                    .far_leg(-16.0, 30.0)
                    .feet(-40.0, -40.0),
            )],
        ),
        Mv::Tuck => pose_only(
            "tuck",
            vec![on(
                NEITHER,
                0.0,
                InOut,
                Pose::ZERO
                    .spine(34.0, 30.0, 22.0)
                    .near(64.0, 118.0)
                    .far(58.0, 124.0)
                    .near_leg(112.0, 138.0)
                    .far_leg(104.0, 132.0),
            )],
        ),
        Mv::Fall => pose_only(
            "fall",
            vec![on(
                NEITHER,
                0.0,
                InOut,
                Pose::ZERO
                    .spine(6.0, 4.0, -4.0)
                    .near(100.0, 40.0)
                    .far(-60.0, 40.0)
                    .near_leg(34.0, 50.0)
                    .far_leg(-6.0, 44.0),
            )],
        ),
        Mv::Leap => pose_only("leap", vec![on(NEITHER, 0.0, InOut, Pose::ZERO)]),
        // Up on the wall behind it: its feet against the wall, its legs
        // folded under it to spring, a hand back on the wall, its body out
        // over the room.
        Mv::Cling => pose_only(
            "cling",
            vec![on(
                NEITHER,
                0.0,
                Out,
                Pose::ZERO
                    .hips(-0.34, -0.11)
                    .spine(25.0, 20.0, -30.0)
                    .near(150.0, 20.0)
                    .far(-40.0, 30.0)
                    .near_leg(40.0, 135.0)
                    .far_leg(20.0, 120.0),
            )],
        ),
        Mv::Smash => Move {
            air: Some(Air {
                off: -0.34,
                down: 0.12,
                high: 0.1,
            }),
            ..strike(
                "smash",
                Limb::Hand(1),
                Zone::High,
                Weight::Heavy,
                vec![
                    key(
                        -0.4,
                        InOut,
                        g.hips(0.0, -0.42)
                            .spine(28.0, 10.0, -14.0)
                            .near(-30.0, 40.0)
                            .far(-44.0, 50.0),
                    ),
                    on(
                        NEITHER,
                        -0.12,
                        Out,
                        Pose::ZERO
                            .spine(-14.0, -6.0, 8.0)
                            .near(60.0, 70.0)
                            .far(190.0, 46.0)
                            .near_leg(50.0, 96.0)
                            .far_leg(8.0, 104.0),
                    ),
                    on(
                        NEITHER,
                        0.0,
                        Snap,
                        Pose::ZERO
                            .spine(30.0, 14.0, -14.0)
                            .near(20.0, 100.0)
                            .far(96.0, 6.0)
                            .near_leg(64.0, 70.0)
                            .far_leg(20.0, 80.0),
                    ),
                    key(0.14, Out, g.hips(0.0, -0.46).spine(34.0, 12.0, -20.0).far(60.0, 20.0)),
                    key(0.36, InOut, g),
                ],
            )
        },
        Mv::Dive => Move {
            air: Some(Air {
                off: -0.72,
                down: 0.18,
                high: 0.0,
            }),
            ..strike(
                "dive kick",
                Limb::Foot(0),
                Zone::Mid,
                Weight::Heavy,
                vec![
                    key(
                        -0.8,
                        InOut,
                        g.hips(0.0, -0.42)
                            .spine(28.0, 10.0, -14.0)
                            .near(-30.0, 40.0)
                            .far(-44.0, 50.0),
                    ),
                    on(
                        NEITHER,
                        -0.5,
                        Out,
                        Pose::ZERO
                            .spine(-4.0, -2.0, 4.0)
                            .near(150.0, 20.0)
                            .far(136.0, 26.0)
                            .near_leg(8.0, 14.0)
                            .far_leg(-16.0, 30.0)
                            .feet(-40.0, -40.0),
                    ),
                    on(
                        NEITHER,
                        -0.17,
                        InOut,
                        Pose::ZERO
                            .spine(20.0, 14.0, -6.0)
                            .near(60.0, 100.0)
                            .far(50.0, 110.0)
                            .near_leg(104.0, 130.0)
                            .far_leg(90.0, 126.0),
                    ),
                    on(
                        NEITHER,
                        0.0,
                        Snap,
                        Pose::ZERO
                            .spine(-28.0, -4.0, 14.0)
                            .near(-30.0, 30.0)
                            .far(-70.0, 20.0)
                            .near_leg(58.0, 3.0)
                            .far_leg(70.0, 128.0)
                            .feet(-34.0, 0.0),
                    ),
                    on(
                        NEITHER,
                        0.15,
                        Out,
                        Pose::ZERO
                            .spine(8.0, 6.0, -2.0)
                            .near(30.0, 50.0)
                            .far(10.0, 60.0)
                            .near_leg(30.0, 40.0)
                            .far_leg(0.0, 44.0),
                    ),
                    key(0.22, Out, g.hips(0.0, -0.42).spine(26.0, 10.0, -16.0).near(40.0, 50.0)),
                    key(0.44, InOut, g),
                ],
            )
        },

        // ---- Out of the way -----------------------------------------------------
        Mv::Duck => pose_only(
            "duck",
            vec![
                key(
                    0.0,
                    Out,
                    g.hips(-0.04, -0.57)
                        .spine(40.0, 18.0, -34.0)
                        .near(76.0, 118.0)
                        .far(60.0, 126.0),
                ),
                key(
                    0.1,
                    InOut,
                    g.hips(-0.04, -0.53)
                        .spine(36.0, 16.0, -30.0)
                        .near(76.0, 118.0)
                        .far(60.0, 126.0),
                ),
                key(0.3, InOut, g),
            ],
        ),
        Mv::Sway => pose_only(
            "sway",
            vec![
                key(
                    0.0,
                    Out,
                    g.hips(-0.21, -0.11)
                        .spine(-34.0, -10.0, 18.0)
                        .near(18.0, 56.0)
                        .far(-6.0, 70.0),
                ),
                key(
                    0.1,
                    InOut,
                    g.hips(-0.19, -0.11)
                        .spine(-28.0, -8.0, 14.0)
                        .near(22.0, 60.0)
                        .far(0.0, 76.0),
                ),
                key(0.3, InOut, g),
            ],
        ),

        // ---- With a blade -------------------------------------------------------
        Mv::Ready => pose_only("ready", vec![key(0.0, InOut, READY)]),
        Mv::Slash => strike(
            "slash",
            Limb::Prop,
            Zone::High,
            Weight::Heavy,
            vec![
                key(
                    -0.3,
                    InOut,
                    READY
                        .hips(-0.1, -0.1)
                        .spine(-10.0, -2.0, 4.0)
                        .far(188.0, 48.0)
                        .prop(-56.0),
                ),
                key(
                    -0.09,
                    InOut,
                    READY
                        .hips(-0.12, -0.08)
                        .spine(-14.0, -3.0, 5.0)
                        .far(198.0, 58.0)
                        .prop(-74.0),
                ),
                key(
                    0.0,
                    Snap,
                    READY
                        .hips(0.34, -0.28)
                        .spine(28.0, 8.0, -14.0)
                        .near(-30.0, 80.0)
                        .far(128.0, 8.0)
                        .prop(74.0),
                )
                .wide(0.27, -0.15),
                key(
                    0.13,
                    Out,
                    READY
                        .hips(0.3, -0.34)
                        .spine(34.0, 10.0, -14.0)
                        .near(-20.0, 90.0)
                        .far(56.0, 8.0)
                        .prop(150.0),
                )
                .wide(0.27, -0.15),
                key(0.38, InOut, READY),
            ],
        ),
        Mv::Rising => strike(
            "rising cut",
            Limb::Prop,
            Zone::Mid,
            Weight::Medium,
            vec![
                key(
                    -0.22,
                    InOut,
                    READY
                        .hips(-0.04, -0.32)
                        .spine(22.0, 8.0, -6.0)
                        .far(-40.0, 24.0)
                        .prop(216.0),
                ),
                key(
                    0.0,
                    Snap,
                    READY
                        .hips(0.3, -0.12)
                        .spine(4.0, -2.0, 4.0)
                        .near(-10.0, 80.0)
                        .far(74.0, 8.0)
                        .prop(78.0),
                )
                .wide(0.25, -0.14),
                key(
                    0.13,
                    Out,
                    READY
                        .hips(0.28, -0.04)
                        .spine(-8.0, -4.0, 8.0)
                        .near(-20.0, 70.0)
                        .far(156.0, 14.0)
                        .prop(10.0),
                )
                .wide(0.25, -0.14),
                key(0.35, InOut, READY),
            ],
        ),
        Mv::Thrust => strike(
            "thrust",
            Limb::Prop,
            Zone::Mid,
            Weight::Medium,
            vec![
                key(
                    -0.17,
                    InOut,
                    READY
                        .hips(-0.16, -0.2)
                        .spine(2.0, 4.0, 0.0)
                        .far(-22.0, 132.0)
                        .prop(92.0),
                ),
                key(
                    0.0,
                    Snap,
                    READY
                        .hips(0.42, -0.36)
                        .spine(26.0, 6.0, -14.0)
                        .near(-60.0, 20.0)
                        .far(122.0, 2.0)
                        .prop(90.0),
                )
                .wide(0.3, -0.16),
                key(
                    0.1,
                    Out,
                    READY.hips(0.3, -0.28).spine(16.0, 6.0, -8.0).far(76.0, 50.0).prop(76.0),
                )
                .wide(0.28, -0.16),
                key(0.29, InOut, READY),
            ],
        ),
        Mv::Reap => strike(
            "reaping cut",
            Limb::Prop,
            Zone::Mid,
            Weight::Heavy,
            vec![
                key(-0.34, InOut, READY.hips(-0.04, -0.18).spine(10.0, 6.0, -2.0).yaw(-40.0)),
                key(
                    -0.14,
                    In,
                    READY
                        .hips(0.0, -0.22)
                        .spine(12.0, 6.0, -4.0)
                        .far(84.0, 14.0)
                        .prop(88.0)
                        .yaw(-180.0),
                ),
                key(
                    0.0,
                    In,
                    READY
                        .hips(0.3, -0.26)
                        .spine(20.0, 6.0, -10.0)
                        .near(-30.0, 60.0)
                        .far(104.0, 4.0)
                        .prop(92.0)
                        .yaw(0.0),
                )
                .wide(0.26, -0.15),
                key(
                    0.13,
                    Out,
                    READY
                        .hips(0.24, -0.2)
                        .spine(14.0, 6.0, -6.0)
                        .far(116.0, 30.0)
                        .prop(70.0)
                        .yaw(56.0),
                )
                .wide(0.26, -0.15),
                key(0.38, InOut, READY),
            ],
        ),
        Mv::WardHigh => strike(
            "high ward",
            Limb::Prop,
            Zone::High,
            Weight::Light,
            vec![
                key(
                    0.0,
                    Out,
                    READY
                        .hips(-0.1, -0.2)
                        .spine(2.0, 6.0, 2.0)
                        .near(120.0, 80.0)
                        .far(142.0, 66.0)
                        .prop(96.0),
                )
                .wide(0.09, -0.19),
                key(
                    0.08,
                    Out,
                    READY
                        .hips(-0.2, -0.26)
                        .spine(-4.0, 6.0, 2.0)
                        .near(116.0, 84.0)
                        .far(138.0, 72.0)
                        .prop(100.0),
                )
                .wide(0.08, -0.21),
                key(0.3, InOut, READY),
            ],
        ),
        Mv::WardLow => strike(
            "low ward",
            Limb::Prop,
            Zone::Low,
            Weight::Light,
            vec![
                key(
                    0.0,
                    Out,
                    READY
                        .hips(-0.1, -0.26)
                        .spine(14.0, 10.0, -4.0)
                        .far(96.0, 30.0)
                        .prop(168.0),
                )
                .wide(0.09, -0.19),
                key(
                    0.08,
                    Out,
                    READY
                        .hips(-0.2, -0.3)
                        .spine(12.0, 12.0, -4.0)
                        .far(92.0, 36.0)
                        .prop(172.0),
                )
                .wide(0.08, -0.21),
                key(0.3, InOut, READY),
            ],
        ),

        // ---- Powers -------------------------------------------------------------
        Mv::Gather => pose_only(
            "gather",
            vec![key(
                0.0,
                InOut,
                g.hips(-0.04, -0.29)
                    .spine(4.0, 6.0, 0.0)
                    .near(-8.0, 104.0)
                    .far(-20.0, 112.0),
            )],
        ),
        Mv::Cast => strike(
            "cast",
            Limb::Hand(0),
            Zone::Mid,
            Weight::Heavy,
            vec![
                key(
                    -0.34,
                    InOut,
                    g.hips(-0.14, -0.3)
                        .spine(0.0, 4.0, 2.0)
                        .near(-18.0, 108.0)
                        .far(-30.0, 116.0),
                ),
                key(
                    -0.08,
                    InOut,
                    g.hips(-0.2, -0.34)
                        .spine(-4.0, 4.0, 3.0)
                        .near(-24.0, 112.0)
                        .far(-36.0, 120.0),
                ),
                key(
                    0.0,
                    Snap,
                    g.hips(0.3, -0.3)
                        .spine(24.0, 8.0, -10.0)
                        .near(116.0, 5.0)
                        .far(108.0, 9.0),
                )
                .wide(0.27, -0.16),
                key(
                    0.2,
                    Out,
                    g.hips(0.24, -0.28)
                        .spine(20.0, 8.0, -8.0)
                        .near(110.0, 14.0)
                        .far(100.0, 20.0),
                )
                .wide(0.26, -0.16),
                key(0.44, InOut, g),
            ],
        ),
        Mv::Dash => strike(
            "dash",
            Limb::Hand(1),
            Zone::Mid,
            Weight::Heavy,
            vec![
                key(
                    -0.26,
                    InOut,
                    g.hips(-0.14, -0.36)
                        .spine(28.0, 10.0, -10.0)
                        .near(64.0, 60.0)
                        .far(-44.0, 60.0),
                ),
                key(
                    -0.07,
                    InOut,
                    g.hips(-0.2, -0.44)
                        .spine(34.0, 12.0, -14.0)
                        .near(68.0, 56.0)
                        .far(-56.0, 50.0),
                )
                .wide(0.16, -0.2),
                key(
                    0.0,
                    Snap,
                    g.hips(0.4, -0.34)
                        .spine(32.0, 6.0, -16.0)
                        .near(-50.0, 16.0)
                        .far(124.0, 4.0),
                )
                .wide(0.3, -0.16),
                key(
                    0.22,
                    Out,
                    g.hips(0.3, -0.3)
                        .spine(30.0, 8.0, -14.0)
                        .near(-36.0, 30.0)
                        .far(134.0, 10.0),
                )
                .wide(0.28, -0.16),
                key(0.46, InOut, g),
            ],
        ),

        // ---- Holds --------------------------------------------------------------
        Mv::Grab => strike(
            "grab",
            Limb::Hand(0),
            Zone::Mid,
            Weight::Heavy,
            vec![
                key(
                    -0.2,
                    InOut,
                    g.hips(-0.04, -0.18)
                        .spine(12.0, 6.0, -4.0)
                        .near(34.0, 70.0)
                        .far(24.0, 80.0),
                ),
                key(
                    0.0,
                    Snap,
                    g.hips(0.3, -0.24)
                        .spine(24.0, 8.0, -8.0)
                        .near(112.0, 12.0)
                        .far(104.0, 18.0),
                )
                .wide(0.25, -0.14),
                // Turned under, and the heave over the shoulder.
                key(
                    0.14,
                    InOut,
                    g.hips(0.14, -0.42)
                        .spine(36.0, 14.0, -10.0)
                        .near(156.0, 40.0)
                        .far(146.0, 50.0)
                        .yaw(120.0),
                ),
                key(
                    0.3,
                    Out,
                    g.hips(0.0, -0.26)
                        .spine(28.0, 10.0, -12.0)
                        .near(60.0, 20.0)
                        .far(50.0, 30.0)
                        .yaw(180.0),
                ),
                key(0.5, InOut, g.yaw(180.0)),
            ],
        ),
        Mv::Bow => pose_only(
            "bow",
            vec![
                key(
                    -0.5,
                    InOut,
                    Pose::ZERO.spine(2.0, 2.0, 0.0).near(6.0, 10.0).far(-4.0, 14.0),
                ),
                key(
                    0.0,
                    InOut,
                    Pose::ZERO.spine(38.0, 10.0, 14.0).near(12.0, 14.0).far(4.0, 18.0),
                ),
                key(
                    0.45,
                    InOut,
                    Pose::ZERO.spine(2.0, 2.0, 0.0).near(6.0, 10.0).far(-4.0, 14.0),
                ),
                key(0.9, InOut, g),
            ],
        ),
        // The bow before a fight. Up out of the guard to attention: upright,
        // the feet under the hips, the arms at the sides. Down from the
        // hips, the back straight and the head with it, the hands on the
        // thighs and the legs straight (the hips go back a little, as they
        // must to stay over the feet); held; up again; and back into the
        // guard. Each pose is held for a moment, the guard too, before the
        // fight goes on; and the feet stand still from the first attention
        // to the last. It is written in seconds, and never squeezed: a song
        // that has only just begun has no beat to go by yet.
        Mv::Salute => {
            let feet = |k: Key| k.wide(0.035, -0.035);
            let stood = Pose::ZERO.hips(0.0, 0.05).near(5.0, 4.0).far(-6.0, 4.0);
            let bowed = Pose::ZERO
                .hips(-0.1, 0.03)
                .spine(40.0, 3.0, 8.0)
                .near(21.0, 8.0)
                .far(16.0, 10.0);
            Move {
                // (The way up out of the guard is part of it.)
                enter: 0.3,
                ..pose_only(
                    "salute",
                    vec![
                        feet(key(-0.45, InOut, stood)),
                        feet(key(-0.35, InOut, stood)),
                        feet(key(0.0, InOut, bowed)),
                        feet(key(0.6, InOut, bowed)),
                        feet(key(0.95, InOut, stood)),
                        feet(key(1.05, InOut, stood)),
                        key(1.3, InOut, g),
                        key(1.42, InOut, g),
                    ],
                )
            }
        }
        Mv::Land => pose_only(
            "land",
            vec![
                key(
                    0.0,
                    Out,
                    g.hips(0.0, -0.23)
                        .spine(18.0, 8.0, -10.0)
                        .near(60.0, 50.0)
                        .far(30.0, 60.0),
                ),
                key(
                    0.07,
                    Out,
                    g.hips(0.0, -0.48)
                        .spine(32.0, 12.0, -22.0)
                        .near(50.0, 40.0)
                        .far(24.0, 50.0),
                ),
                key(0.3, InOut, g),
            ],
        ),
    }
}

/// Where the end of the limb a move strikes with is, for a fighter whose
/// joints are `j` and whose blade points along `way`: a fist, an ankle, a
/// knee, or the part of the blade that cuts.
pub fn end_of(limb: Limb, j: &super::figure::Joints, way: V2) -> Option<V2> {
    match limb {
        Limb::Hand(i) => Some(j[HAND[i]]),
        Limb::Foot(i) => Some(j[ANKLE[i]]),
        Limb::Knee(i) => Some(j[KNEE[i]]),
        Limb::Prop => Some([
            j[HAND[1]][0] + way[0] * BLADE * EDGE,
            j[HAND[1]][1] + way[1] * BLADE * EDGE,
        ]),
        Limb::None => None,
    }
}

static LIBRARY: LazyLock<Vec<Move>> = LazyLock::new(|| {
    ALL.iter()
        .map(|&mv| {
            let mut m = build(mv);
            // How high a fighter is at the contact of a blow struck in the
            // air: what its time off the ground makes it.
            if let Some(a) = &mut m.air {
                a.high = 0.5 * GRAVITY * -a.off * a.down;
            }
            // How far the limb reaches at the contact, for one standing on
            // the floor at 0.
            if let Some(k) = m.contact() {
                let j = standing(&k.pose, k.plant, k.stance, 0.0, 1.0);
                if let Some(end) = end_of(m.limb, &j, k.pose.prop_way(1.0)) {
                    m.reach = end[0];
                    m.height = end[1] + m.air.map_or(0.0, |a| a.high);
                }
            }
            m
        })
        .collect()
});

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::gfx::figure::tests::{Sheet, sheets};

    /// Every move's poses come in order, one of them at the contact if it
    /// strikes, and it begins and ends where a fighter can stand.
    #[test]
    fn the_moves_are_well_formed() {
        assert_eq!(ALL.len(), LIBRARY.len());
        for (i, mv) in ALL.iter().enumerate() {
            assert_eq!(ALL.iter().position(|m| m == mv), Some(i), "{mv:?} is listed twice");
            let m = mv.get();
            assert!(!m.keys.is_empty(), "{}", m.name);
            for pair in m.keys.windows(2) {
                assert!(pair[0].at < pair[1].at, "{}: poses out of order", m.name);
            }
            if m.limb != Limb::None {
                assert!(
                    m.keys.iter().any(|k| k.at.abs() < 1e-4),
                    "{} strikes but has no pose at its contact",
                    m.name
                );
            }
            for k in &m.keys {
                for x in k.pose.0 {
                    assert!(x.is_finite() && x.abs() < 8.0, "{}: a pose holds {x}", m.name);
                }
            }
        }
    }

    /// A blow reaches out in front of the fighter, at a height where there
    /// is something to hit.
    #[test]
    fn the_blows_reach_their_zones() {
        let mut wrong = Vec::new();
        for mv in ALL {
            let m = mv.get();
            if m.enter == 0.0 || m.limb == Limb::None {
                continue;
            }
            if m.reach < 0.12 {
                wrong.push(format!("{} reaches {}", m.name, m.reach));
            }
            let (low, high) = match m.zone {
                Zone::High => (0.38, 0.7),
                Zone::Mid => (0.26, 0.5),
                Zone::Low => (0.18, 0.42),
                Zone::Legs => (0.0, 0.2),
            };
            if m.height < low || m.height > high {
                wrong.push(format!(
                    "{} lands at height {}, its zone is {low} to {high}",
                    m.name, m.height
                ));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Saves every move as a strip of frames to the folder named by
    /// BUTTERCANDY_SHEETS: what to look at when a pose is changed. The frame
    /// at the contact is drawn in gold, with one who stands in its guard
    /// where the blow would land on it; the ticks on the floor are where the
    /// fighter stands, and a tenth of the room to either side.
    ///   BUTTERCANDY_SHEETS=/tmp/sheets cargo test --locked move_sheets -- --ignored
    /// (BUTTERCANDY_MOVES: only those whose names hold one of these words.)
    #[test]
    #[ignore = "draws pictures to look at"]
    fn move_sheets() {
        let Some(dir) = sheets() else { return };
        std::fs::create_dir_all(&dir).unwrap();
        const SCALE: f32 = 300.0;
        const CELL: usize = 250;
        const ROW: usize = 250;
        const FRAMES: usize = 10;
        let only = std::env::var("BUTTERCANDY_MOVES").unwrap_or_default();
        let only: Vec<&str> = only.split_whitespace().collect();
        let moves: Vec<Mv> = ALL
            .iter()
            .copied()
            .filter(|mv| only.is_empty() || only.iter().any(|w| mv.get().name.contains(w)))
            .collect();
        for (page, moves) in moves.chunks(5).enumerate() {
            let mut sheet = Sheet::new(CELL * FRAMES, ROW * moves.len());
            for (row, mv) in moves.iter().enumerate() {
                let m = mv.get();
                let (t0, t1) = (-m.wind().max(-m.keys[0].at + 0.08), m.keys.last().unwrap().at + 0.02);
                let floor = (row * ROW + ROW - 24) as f32;
                sheet.line([0.0, floor], [(CELL * FRAMES) as f32, floor], 0.5, [60, 60, 80]);
                // (One of the frames is the contact itself.)
                let mut times: Vec<f32> = (0..FRAMES)
                    .map(|f| t0 + (t1 - t0) * f as f32 / (FRAMES - 1) as f32)
                    .collect();
                let nearest = (0..FRAMES)
                    .min_by(|a, b| times[*a].abs().total_cmp(&times[*b].abs()))
                    .unwrap();
                let hits = m.contact().is_some() && t0 < 0.0;
                if hits {
                    times[nearest] = 0.0;
                }
                for (f, &t) in times.iter().enumerate() {
                    let Posed { pose, plant, .. } = m.pose(t, t0, &GUARD, 1.0);
                    // (Its feet are part way through the step to where the
                    // pose it is on its way to has them.)
                    let next = m.keys.iter().position(|k| k.at > t);
                    let stance = match next {
                        None => m.keys.last().unwrap().stance,
                        Some(i) => {
                            let (at, was) = if i == 0 {
                                (t0, STANCE)
                            } else {
                                (m.keys[i - 1].at, m.keys[i - 1].stance)
                            };
                            let u = Ease::InOut.at((t - at) / (m.keys[i].at - at).max(1e-4));
                            [0, 1].map(|n| mix(was[n], m.keys[i].stance[n], u))
                        }
                    };
                    let lift = m
                        .air
                        .map_or(0.0, |a| (0.5 * GRAVITY * (t - a.off) * (a.down - t)).max(0.0));
                    let mut j = standing(&pose, plant, stance, 0.0, 1.0);
                    if lift > 0.0 {
                        j = pose.joints([0.0, STAND + lift], 1.0);
                    }
                    let origin = [(f * CELL) as f32 + 86.0, floor];
                    let at = |q: V2| [origin[0] + q[0] * SCALE, origin[1] - q[1] * SCALE];
                    for x in [-0.1, 0.0, 0.1] {
                        sheet.line(at([x, 0.0]), at([x, -0.012]), 0.5, [90, 90, 110]);
                    }
                    let at_contact = hits && f == nearest;
                    if at_contact && m.limb != Limb::None && m.wind() >= 0.05 {
                        let other = standing(&GUARD, BOTH, STANCE, m.reach + 0.03, -1.0);
                        sheet.figure(&other, origin, SCALE, [120, 70, 70]);
                    }
                    let color = if at_contact { [255, 220, 120] } else { [235, 235, 245] };
                    sheet.figure(&j, origin, SCALE, color);
                    if m.limb == Limb::Prop {
                        let way = pose.prop_way(1.0);
                        let hand = j[HAND[1]];
                        let tip = [hand[0] + way[0] * BLADE, hand[1] + way[1] * BLADE];
                        sheet.line(at(hand), at(tip), 1.2, [120, 220, 255]);
                    }
                }
            }
            sheet.save(&dir.join(format!("moves-{page}.png")));
        }
    }

    /// Prints how far each blow reaches and how high it lands.
    #[test]
    #[ignore = "prints numbers to look at"]
    fn move_reaches() {
        for mv in ALL {
            let m = mv.get();
            if m.limb != Limb::None {
                eprintln!(
                    "{:14} reach {:.2} height {:.2} wind {:.2} rest {:.2}",
                    m.name,
                    m.reach,
                    m.height,
                    m.wind(),
                    m.rest()
                );
            }
        }
    }
}
