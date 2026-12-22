//! Marcus's Duel, made with Marcus (the first of the Collaboration presets):
//! two stick figures fight in a cube, and every blow lands on a drum hit.
//!
//! The fight is choreographed a moment ahead of the music. When the music
//! is a file or the demo, the score (audio/ahead.rs) says what each drum
//! will play up to three seconds on; when it comes from elsewhere, the
//! conductor (conductor.rs) guesses from the pattern so far, and until it
//! has one, a kick that has been coming steadily is taken to go on coming.
//! Either way each kick and snare to come is given a blow: a move from the
//! library (kata.rs) whose wind-up begins early enough that its fist, foot
//! or blade arrives as the drum sounds. So a blow is seen coming, and lands
//! on its hit.
//!
//! The KICK is the leader's blow: which of the two leads changes every two
//! bars. The SNARE is the other's answer, or, where the two drums sound
//! together, turns the blow into a clash, both striking at once. The HATS
//! are flicks of a hand between blows. What a blow does is settled when it
//! is planned (it is met by a guard, or lands, or sends the other sliding,
//! into the air or onto its back; one with a wall at its back hops up onto
//! it and springs off over the blow) and comes of the combination being
//! worked through, which comes of the style of the phrase: fists, feet,
//! both, in the air, with blades, with blasts of light. But whether it
//! lights is settled by the music alone: a contact lights in its drum's
//! color only if the drum is heard as it lands. A blow thrown for a hit that
//! never came lands dark; and a hit nothing was thrown for is, where a
//! fighter is free, answered with a blow at once.
//!
//! The TUNE plays the cube within the cube at the back of the room: a mote
//! flies in to each note, and the cube rides up and down with the pitch.
//!
//! The room rolls with the phrases: a quarter turn on the first kick of
//! every eight bars, counted from the kick the drums came in on. The two of
//! them gather themselves and leave the ground on the kick two beats before
//! it, turn over in the air while the room turns under them, and come down
//! on what was a wall as the kick lands, to fight the phrase that follows
//! in another style. Nobody is put on the floor or sent into the air in the
//! bars before a roll, so that both leave the ground from their feet. The
//! room goes the same way round each time until a drop turns it back: the
//! drums coming back in after a stretch without them, which is a run of
//! kicks and not one alone. It rolls on a drop too, and the phrase after
//! one is fought with blasts of light. Seen coming in the score, a drop is
//! landed on, on its first kick. Not seen coming, the two gather themselves
//! on that kick, the second knocks the room over, and they come down two
//! kicks later (one, where two would be long), the landing kept on the
//! kicks as they come and not by the grid, which is still finding the
//! music then. The bars go on through a
//! break, so where the drums come back in a beat after a line of the bars
//! the phrases were counted by before it, their first kick was lost under
//! what led up to it, and the phrases are counted from that line.
//!
//! Where the score shows the drums about to fall silent, the one
//! with the more room behind it presses and the other gives ground under
//! its guard, until the last kick: that is the blow of the one that gave
//! ground, and sends the other the length of the room, the two of them
//! moving slowly for a moment. And while no drum plays they bow and show
//! their forms, a move to each note of the tune.
//!
//! A song that begins is a new fight, and the two bow to each other before
//! it (`Salute`): they stop, come to stand a fair way apart, straighten up
//! out of their guards, bow from the hips, hold it, and take up their
//! guards again. A blow that has all but landed lands first, and any other
//! is off. The bow waits until both are on their feet: one in the air comes
//! down, one on its back gets up, and a roll they have left the ground for
//! is finished. While they bow nothing else moves them: no blow is planned
//! for a hit that falls in it, and the room does not roll; and the first
//! blow after it is begun out of their guards, a moment later, in its own
//! time. (Where the tune plays alone after it, they go on to their forms
//! without the bows those open with.) The bow is timed in seconds, a song
//! that has only just begun having no beat to go by yet. What was counted
//! from the song before is counted afresh, so that the room rolls with the
//! new song's phrases. And a song is told of only as its first sound is
//! heard, so nothing is thrown while the hearing waits for one to begin
//! (`Grid::expects`: a file has been loaded, or nothing has sounded for a
//! second): the bow comes before the first blow. (A pause is no silence:
//! while the music stands still the two hold as they are.)
//!
//! A fighter is moved in layers. Its move gives a pose for the moment
//! (figure.rs), eased from the pose it was in when the move began, with what
//! was left of its last motion carried over. Its feet are then put where
//! they stand: each pose says where they stand for it, a foot on the ground
//! stays where it was set down, steps when the body has moved too far from
//! it (and comes down as the blow lands), and comes onto the ground and off
//! it by degrees. And the limb a blow is struck with is put on what it
//! strikes as it lands, whatever the two bodies were doing: the head, the
//! guard, the other's fist; let go, it eases back to where its pose has it.
//!
//! A blow that lands is held. Its move waits in the pose it lands in until
//! the drum has come, and then for an instant the two of them all but stop
//! (`HOLD`), the one struck thrown first into the pose the blow leaves it in
//! (`POP`); only then does either go on, and the next blow begin.
//!
//! Everything is in the room's units: the cube is 2 across, the floor at
//! -1, and gravity always points down the screen: it is the room that
//! rolls. The shader (duel.wgsl) reads the joints from the table.

use std::f32::consts::{PI, TAU};

use super::conductor::{Conductor, Due, Heard, Hearing, TOLD_WITHIN};
use super::driver::{DATA_LEN, Driver, PARAMS};
use super::figure::{
    ANKLE, ARM, ARMS, CHEST, Carry, ELBOW, FOOT, HAND, HEAD, HEAD_R, HIP, HIP_X, HIP_Y, JOINTS, Joints, KNEE, LEAN,
    LEG, LEG_REACH, NECK_AT, PROP, Pose, SPIN, STAND, Spring, TOE, V2, YAW, add, dist, lerp, mix, mul, place_arm,
    reach, smoothstep, sub, unit,
};
use super::kata::{self, BLADE, GRAVITY, Limb, Mv, STANCE, Weight, Zone};
use crate::audio::ahead::Ahead;
use crate::audio::analysis::Analysis;

// ---- The table --------------------------------------------------------------
//
// Entries of four numbers, read by the shader with driveData(). (A test
// holds the shader's copies of these to them.)

/// Entries to a fighter: the second fighter's begin this far on.
pub const FIGHTER: usize = 128;
/// After a fighter's fourteen joints (x, y): its facing, how much of it
/// shows (0 while it is away), how long ago a blow lit it, its aura.
pub const AT_BODY: usize = 14;
/// Its blade: the hand that holds it and its point.
pub const AT_BLADE: usize = 15;
/// How much of its blade shows, and how many points its trail has and how
/// many after-images it has.
pub const AT_LOOK: usize = 16;
/// The box all of it is in.
pub const AT_BOX: usize = 17;
/// The path of the limb it last struck with: x, y, seconds ago, stroke.
pub const AT_TRAIL: usize = 18;
pub const TRAIL: usize = 12;
/// After-images: for each, fourteen joints, then its age, then its box.
pub const AT_GHOSTS: usize = 32;
pub const GHOSTS: usize = 4;
pub const GHOST: usize = 16;
/// The lights: two entries each. (Kind, x, y, seconds ago); (size, angle,
/// voice, seed).
pub const FX_AT: usize = 256;
pub const FXS: usize = 24;
/// Blasts in flight: (x, y, size, how far it has come 0..1); (the way it
/// goes x, y, seconds it has been, 0).
pub const ORB_AT: usize = 320;
pub const ORBS: usize = 6;
/// The motes sent for the tune's notes: x, y, how far it has come 0..1.
pub const MOTE_AT: usize = 336;
pub const MOTES: usize = 8;

/// The kinds of light.
pub const RING: f32 = 0.0;
pub const CRACK: f32 = 1.0;
pub const SPARKS: f32 = 2.0;
pub const BURST: f32 = 3.0;
pub const DUST: f32 = 4.0;
pub const SLAM: f32 = 5.0;
pub const IMPACT: f32 = 6.0;

/// The floor.
const FLOOR: f32 = -1.0;
/// How near a wall a fighter comes.
const LIMIT: f32 = 0.8;
/// How far from the middle one can lie on its back, head toward the wall;
/// and how near a wall anything of a fighter comes.
const LIE: f32 = 0.6;
const WALL: f32 = 0.985;
/// How near its mark a limb has to come for the blow to have landed.
const REACHED: f32 = 0.08;
/// How far apart they stand between blows.
const NEUTRAL: f32 = 0.58;
/// How near each other they come.
const APART: f32 = 0.3;
/// Seconds between a hit and a blow that are still one.
const SLACK: f32 = 0.075;
/// A blow that lands is held: for these seconds, by how much is behind it
/// (and a blow that is only met, for a share of them), the two of them all
/// but stop as they are, at this share of their speed; the one struck is
/// first thrown into the pose the blow puts it in, over `POP` seconds.
const HOLD: [f32; 3] = [0.07, 0.09, 0.12];
const MET: f32 = 0.8;
const HELD: f32 = 0.04;
const POP: f32 = 0.035;
/// Seconds a foot takes to leave the floor for where its leg has it.
const LIFT: f32 = 0.07;
/// How far above the floor a knee that is on it is drawn.
const KNEEL: f32 = 0.012;
/// How soon a limb that was put on what it struck is back where its pose
/// has it: the seconds in which what is left of the way falls to a third.
const LET_GO: f32 = 0.05;
/// How far ahead each voice's hits are planned for, in seconds (when the
/// music is known ahead) and in beats (when it is guessed).
const PLAN: [f64; 4] = [0.95, 1.02, 0.45, 0.5];
const GUESS: [f64; 4] = [1.5, 1.72, 0.75, 1.0];
/// How many beats the room rolls after: a phrase of eight bars.
const PHRASE: f64 = 32.0;
/// How long before they leave the ground for a roll the two gather
/// themselves to jump; and the seconds from one roll to the soonest a drop
/// can bring another (where the kicks are few and far between, every one of
/// them comes out of a silence).
const GATHER: f32 = 0.15;
const AGAIN: f64 = 10.0;
/// How long the two stay gathered on a kick out of a silence of kicks,
/// waiting for the next to say that the drums have come in.
const BRACE: f32 = 0.75;
/// How fast a fighter walks, at most, in the room's units a second.
const WALK: f32 = 2.6;
/// How far apart they stand to show their forms.
const FORMS: f32 = 0.86;
/// The bow at a song's beginning: the nearest and the farthest the two stand
/// from each other to make it (they step to within these first), and the
/// seconds it waits for both to be on their feet before it is given up.
const BOW: [f32; 2] = [NEUTRAL, FORMS];
const PATIENCE: f32 = 4.0;
/// How long after a bow it is before a blow lands, at the soonest: the first
/// is begun out of their guards and in its own time, not in a hurry out of
/// the bow.
const BREATH: f32 = 0.4;
/// How near its landing a blow is, in seconds, that lands all the same when
/// a song begins: any other is off.
const LANDING: f32 = 0.12;
/// The nearest a blow is landed from: one whose limb does not reach that
/// far is struck with the hips going in after it.
const CLOSE: f32 = 0.38;
/// The farthest a blow's striker slides in after it, when it would otherwise
/// come up short, and over how long before it lands.
const SLID: f32 = 0.16;
const SLIDE_IN: f32 = 0.12;
/// How high up the wall one who springs off it sets its feet (as high as
/// they would be off the floor if it stood), how long before the blow it
/// escapes it goes up, and how long before it it is there.
const PERCH: f32 = 0.72;
const HOP: f32 = 0.31;
const PERCHED: f32 = 0.1;
/// How many times harder than gravity one that has sprung off a wall is
/// pulled down, having pushed off upward as much harder.
const SPRUNG: f32 = 2.0;
/// A finishing blow: for how many seconds the two of them move slowly
/// (the last `QUICKEN` of them coming back up to the room's time), how
/// slowly, how long by their own time the one struck is in the air, and so
/// how long by the room's until it comes down.
const SLOW: f32 = 1.4;
const QUICKEN: f32 = 0.5;
const SLOWED: f32 = 0.25;
const FLOWN: f32 = 0.8;
const FINISH: f32 = 1.66;

fn wrap(a: f32) -> f32 {
    let a = (a + PI).rem_euclid(TAU) - PI;
    if a <= -PI + 1e-4 { PI } else { a }
}

fn sign(x: f32) -> f32 {
    if x < 0.0 { -1.0 } else { 1.0 }
}

/// Numbers by chance, but the same every time from the same seed.
#[derive(Clone)]
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// From 0 up to 1.
    fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }
}

// ---- The choreography -------------------------------------------------------

/// What comes of a blow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Out {
    /// It is met by a guard.
    Block,
    /// It is met by a blow: both strike, and the two meet.
    Clash,
    /// It lands.
    Hit,
    /// It lands, and sends the other sliding back.
    Heavy,
    /// It lands, and sends the other up into the air.
    Launch,
    /// It lands, and puts the other on its back.
    Down,
    /// It takes hold, and the other is thrown over to the far side.
    Throw,
    /// It lands on one in the air, who is driven down.
    Spike,
    /// The other is gone over the top of it, and it lands on the wall.
    Vault,
    /// The same, by way of the wall: the other hops up onto it, the blow
    /// lands under its feet, and it springs off over the top.
    Spring,
    /// The last blow before the drums fall silent: it sends the other the
    /// length of the room, and for a moment the two of them move slowly.
    Finish,
    /// Not a blow: one who was thrown comes down on the floor, or one who
    /// sprang off a wall.
    Fall,
    /// Not a blow: both come down from the leap they made as the room rolled.
    Slam,
    /// Not a blow: a move made at nobody, to a note of the tune, when
    /// there are no drums to fight to.
    Form,
    /// Nothing came of it: whoever was to strike could not.
    Void,
}

/// The style of a phrase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    Brawl,
    Blades,
    Feet,
    Powers,
    Fists,
    Air,
}

const STYLES: [Style; 6] = [
    Style::Brawl,
    Style::Blades,
    Style::Feet,
    Style::Powers,
    Style::Fists,
    Style::Air,
];

type Step = (Mv, Out);

/// The combinations of each style: the leader's blows, kick by kick, and
/// what comes of each. The last of each is what it was leading to.
fn combos(style: Style) -> &'static [&'static [Step]] {
    use Mv::*;
    use Out::*;
    match style {
        Style::Fists => &[
            &[(Jab, Block), (Jab, Block), (Cross, Hit)],
            &[(Jab, Block), (Body, Hit), (Uppercut, Launch)],
            &[(Backfist, Block), (Cross, Clash), (Hammer, Down)],
            &[(Body, Hit), (Overhand, Block), (Palm, Heavy)],
            &[(Jab, Hit), (Cross, Clash), (Uppercut, Heavy)],
            &[(Jab, Block), (Cross, Block), (Body, Hit), (Overhand, Heavy)],
            &[(Palm, Block), (Backfist, Hit), (Cross, Hit), (Hammer, Heavy)],
        ],
        Style::Feet => &[
            &[(Front, Block), (Round, Heavy)],
            &[(Knee, Hit), (Axe, Down)],
            &[(Front, Hit), (Side, Block), (Spin, Heavy)],
            &[(Round, Clash), (Sweep, Down)],
            &[(Side, Block), (Front, Block), (Flying, Heavy)],
            &[(Round, Block), (Round, Hit), (Side, Heavy)],
            &[(Front, Block), (Knee, Hit), (Axe, Heavy)],
        ],
        Style::Brawl => &[
            &[(Jab, Block), (Cross, Block), (Round, Heavy)],
            &[(Body, Hit), (Knee, Hit), (Uppercut, Launch)],
            &[(Front, Block), (Backfist, Hit), (Spin, Heavy)],
            &[(Overhand, Clash), (Sweep, Down)],
            &[(Jab, Block), (Cross, Hit), (Grab, Throw)],
            &[(Cross, Hit), (Side, Block), (Hammer, Down)],
            &[(Jab, Block), (Front, Block), (Cross, Clash), (Palm, Heavy)],
        ],
        Style::Air => &[
            &[(Front, Block), (Uppercut, Launch)],
            &[(Front, Block), (Flying, Heavy)],
            &[(Knee, Hit), (Uppercut, Launch)],
            &[(Jab, Block), (Round, Block), (Dive, Down)],
            &[(Round, Block), (Smash, Heavy)],
            &[(Side, Block), (Flying, Hit), (Smash, Heavy)],
        ],
        Style::Blades => &[
            &[(Thrust, Block), (Slash, Clash), (Slash, Block)],
            &[(Rising, Block), (Slash, Block), (Reap, Heavy)],
            &[(Slash, Clash), (Thrust, Hit)],
            &[(Thrust, Block), (Slash, Block), (Rising, Launch)],
            &[(Reap, Clash), (Slash, Down)],
            &[(Slash, Block), (Rising, Clash), (Thrust, Block), (Reap, Heavy)],
        ],
        Style::Powers => &[
            &[(Cast, Block), (Cast, Heavy)],
            &[(Cast, Clash), (Dash, Heavy)],
            &[(Palm, Block), (Cast, Down)],
            &[(Dash, Hit), (Uppercut, Launch)],
            &[(Cast, Block), (Cast, Clash), (Palm, Heavy)],
            &[(Front, Block), (Dash, Hit), (Cast, Heavy)],
        ],
    }
}

/// What the other answers a snare with, between the leader's blows.
fn answers(style: Style) -> &'static [Mv] {
    use Mv::*;
    match style {
        Style::Fists => &[Jab, Backfist, Body],
        Style::Feet => &[Front, Knee, Backfist],
        Style::Brawl | Style::Air => &[Jab, Front, Backfist, Body],
        Style::Blades => &[Thrust, Rising],
        Style::Powers => &[Backfist, Palm, Front],
    }
}

/// Something heard to come, to plan for.
#[derive(Clone, Copy, Debug)]
struct Cue {
    voice: usize,
    /// Seconds from now.
    until: f32,
    beat: f64,
    /// The frame of the tap it sounds at, when the score has it.
    sounds: Option<u64>,
    /// When it is due by the driver's own clock, for one told by the time
    /// between kicks and not by the grid.
    at: Option<f64>,
    hit: f32,
    chance: f32,
    pitch: f32,
    /// Whether the other drum is foreseen to sound with it (a kick's cue or
    /// a snare's, when the music is guessed).
    paired: bool,
}

/// A foot's toe: where it is, or flat against a wall it would go through.
fn toe_in_the_room(ankle: V2, toe: V2) -> V2 {
    if toe[0].abs() <= WALL {
        return toe;
    }
    let dx = WALL * sign(toe[0]) - ankle[0];
    let up = (FOOT.powi(2) - dx * dx).max(0.0).sqrt();
    [ankle[0] + dx, ankle[1] + up]
}

/// A blow, planned or landed.
#[derive(Clone, Copy, Debug)]
struct Blow {
    id: u32,
    by: usize,
    mv: Mv,
    out: Out,
    /// The drum it lands on (0 the kick, 1 the snare), and whether the
    /// other sounds with it.
    voice: usize,
    also: bool,
    hit: f32,
    beat: f64,
    sounds: Option<u64>,
    at: Option<f64>,
    /// Seconds until it lands; once it has, since (less than 0).
    until: f32,
    landed: bool,
    /// Which of the two drums was heard with it, and which has lit it.
    heard: [bool; 2],
    shown: [bool; 2],
    /// Where it landed, and the way it was going.
    point: V2,
    way: V2,
    /// How long the one it launches is to be in the air.
    flight: f32,
    /// For a blast: seconds from its being let go to its landing.
    travel: f32,
}

/// Where the limb a move strikes with is put as it lands.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Aim {
    None,
    /// On the other's body.
    Body(Zone),
    /// On the other's guard.
    Guard,
    /// On the other's limb, half way.
    Meet,
    /// On a place in the room.
    Point(V2),
}

/// What a fighter is doing.
#[derive(Clone, Copy)]
struct Act {
    mv: Mv,
    /// Seconds until the move's contact; less than 0, since.
    until: f32,
    /// Where in the move it began, in seconds from the contact.
    begun: f32,
    /// Seconds since it began.
    age: f32,
    squeeze: f32,
    from: Pose,
    /// The blow that times it, and how long before the blow lands the
    /// move's own contact is (a blast is let go before it arrives).
    blow: Option<u32>,
    lead: f32,
    /// It stays in the move's last pose until given another.
    hold: bool,
    aim: Aim,
    /// Whether it strikes with it, and how far from the other it is to
    /// stand as it lands.
    strikes: bool,
    sep: f32,
    /// Whether it has left the ground, for a move made in the air.
    flown: bool,
    /// A dash: whether it is to vanish and come back behind the other, and
    /// whether it has.
    blinks: bool,
    blinked: bool,
}

/// A move waiting for its moment.
#[derive(Clone, Copy)]
struct Queued {
    mv: Mv,
    blow: u32,
    lead: f32,
    aim: Aim,
    /// How far from the other to stand as it lands (the one striking), and
    /// how far the other gives way.
    sep: f32,
    push: f32,
    strikes: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum How {
    /// A leap, turning over `flips` times.
    Leap,
    /// In the air through a move of its own.
    Strike,
    /// Up onto the wall behind it, to stay there until it springs off.
    Wall,
    /// Sent flying: to come down on its back, or to turn over and land on
    /// its feet.
    Thrown { lie: bool },
}

#[derive(Clone, Copy)]
struct Flight {
    t: f32,
    dur: f32,
    x0: f32,
    y0: f32,
    vx: f32,
    vy: f32,
    flips: f32,
    how: How,
    /// Thrown: how many times it turns over backward as it goes.
    tumble: f32,
    /// A leap off a wall, over whoever stands under it.
    sprung: bool,
    /// How hard it is pulled down: gravity, but for one that springs off a
    /// wall, which pushes off upward and comes down the harder for it.
    g: f32,
}

/// A foot on the ground: where it stands, or the step it is taking.
#[derive(Clone, Copy)]
struct Foot {
    at: f32,
    from: f32,
    to: f32,
    /// How far through its step, 1 when standing.
    t: f32,
    dur: f32,
    /// How much of it is on the ground: at 0 it is where its leg's pose puts
    /// it, and it comes down, or lifts off, by way of what is between (so
    /// a leg that kicks leaves the floor, and comes back to it, without a
    /// jump). And over how many seconds it comes down.
    grip: f32,
    down: f32,
}

impl Foot {
    /// Standing at `at`.
    fn standing(at: f32) -> Self {
        Foot {
            at,
            from: at,
            to: at,
            t: 1.0,
            dur: 0.1,
            grip: 1.0,
            down: 0.08,
        }
    }

    fn x(&self) -> f32 {
        if self.t < 1.0 {
            mix(self.from, self.to, kata::Ease::InOut.at(self.t))
        } else {
            self.at
        }
    }

    /// How high it is lifted on its step: the higher the longer the step.
    fn lift(&self) -> f32 {
        if self.t < 1.0 {
            (0.026 + 0.22 * (self.to - self.from).abs()).min(0.075) * (PI * self.t).sin()
        } else {
            0.0
        }
    }
}

#[derive(Clone, Copy)]
struct Ghost {
    j: Joints,
    age: f32,
}

struct Fighter {
    /// Where it stands, how high its feet are off the floor, and how fast it
    /// is sliding from a blow.
    x: f32,
    y: f32,
    vx: f32,
    /// Where it is walking to.
    goal: f32,
    facing: f32,
    /// What is left of turning round to face the other way.
    turn: f32,
    act: Act,
    /// The moves it has yet to begin, each for a blow to come.
    next: Vec<Queued>,
    flight: Option<Flight>,
    /// Its pose from its move (with what was carried over), that the frame
    /// before, and the pose shown (with the small motions over it).
    base: Pose,
    was: Pose,
    pose: Pose,
    carry: Carry,
    plant: [bool; 2],
    /// Where its move has its feet stand, from where it stands, and seconds
    /// until the pose it is on its way to.
    stance: [f32; 2],
    due: f32,
    feet: [Foot; 2],
    j: Joints,
    /// The way its blade points.
    way: V2,
    /// How far the end of each limb (the hands, then the feet) is from where
    /// its pose has it, having been put on what it struck; and which of them
    /// were put somewhere this frame. One let go eases back to its pose.
    pull: [V2; 4],
    pulled: [bool; 4],
    /// And how far the elbow or the knee of each was from where its pose has
    /// it: which way the limb was bent.
    bend: [V2; 4],
    /// Rocked back by a blow it met.
    rock: Spring,
    /// Seconds until it can do anything, seconds it has yet to lie, and
    /// whether it is getting up.
    stun: f32,
    lying: f32,
    rising: bool,
    /// Seconds for which it holds its pose: the jolt of a blow landing. One
    /// struck is first thrown into the pose the blow puts it in, for `pop`
    /// seconds, and then holds that.
    jolt: f32,
    pop: f32,
    /// Planning: seconds from now before which it cannot land a blow, and
    /// before which it is not there to be struck; and the stretch through
    /// which it will be in the air from a blow not yet landed.
    strikes_from: f32,
    struck_from: f32,
    aloft: Option<(f32, f32)>,
    /// Planning: seconds from now to its coming down on its back, from a
    /// blow that puts it there; and seconds since it last did.
    floored: Option<f32>,
    touched: f32,
    /// Planning: seconds from now to its coming down on its feet, from a
    /// wall it sprang off.
    alights: Option<f32>,
    /// Seconds since a blow lit it.
    lit: f32,
    armed: bool,
    blade: f32,
    aura: f32,
    /// How much of it shows.
    shown: f32,
    trail: Vec<[f32; 4]>,
    stroke: f32,
    ghosts: Vec<Ghost>,
    ghosting: f32,
    ghost_in: f32,
    /// How fast it moved over the ground this frame.
    speed: f32,
    dt: f32,
    /// How far under the floor its pose would have put the lowest of it.
    sunk: f32,
    /// Put on its back, it is up again at once (and does not wait there to
    /// kick its way up).
    quick: bool,
    /// How far its hips go in after a blow struck from farther than its
    /// limb reaches.
    lunge: f32,
    /// How far it has slid in after a blow that would have come up short,
    /// the other having moved since it was planned.
    slid: f32,
}

impl Fighter {
    fn new(x: f32, facing: f32) -> Self {
        let pose = kata::GUARD;
        let foot = |i: usize| Foot::standing(x + STANCE[i] * facing);
        let mut f = Self {
            x,
            y: 0.0,
            vx: 0.0,
            goal: x,
            facing,
            turn: 0.0,
            act: Act {
                mv: Mv::Guard,
                until: 0.0,
                begun: 0.0,
                age: 10.0,
                squeeze: 1.0,
                from: pose,
                blow: None,
                lead: 0.0,
                hold: false,
                aim: Aim::None,
                strikes: false,
                sep: 0.0,
                flown: false,
                blinks: false,
                blinked: false,
            },
            next: Vec::new(),
            flight: None,
            base: pose,
            was: pose,
            pose,
            carry: Carry::default(),
            plant: [true; 2],
            stance: STANCE,
            due: 0.0,
            feet: [foot(0), foot(1)],
            j: [[0.0; 2]; JOINTS],
            way: [0.0, 1.0],
            pull: [[0.0; 2]; 4],
            pulled: [false; 4],
            bend: [[0.0; 2]; 4],
            rock: Spring::default(),
            stun: 0.0,
            lying: 0.0,
            rising: false,
            jolt: 0.0,
            pop: 0.0,
            strikes_from: 0.0,
            struck_from: 0.0,
            aloft: None,
            floored: None,
            touched: 10.0,
            alights: None,
            lit: 10.0,
            armed: false,
            blade: 0.0,
            aura: 0.0,
            shown: 1.0,
            trail: Vec::new(),
            stroke: 0.0,
            ghosts: Vec::new(),
            ghosting: 0.0,
            ghost_in: 0.0,
            speed: 0.0,
            dt: 1.0 / 60.0,
            sunk: 0.0,
            quick: false,
            lunge: 0.0,
            slid: 0.0,
        };
        f.solve();
        f
    }

    /// Begin a move whose contact is `until` seconds off.
    fn begin(&mut self, mv: Mv, until: f32) {
        let m = mv.get();
        let mut from = self.base;
        let was = self.was;
        // Turned all the way round is not turned.
        from.0[YAW] = wrap(from.0[YAW]);
        from.0[SPIN] = wrap(from.0[SPIN]);
        let mut v = [0.0; super::figure::N];
        if from.0[YAW] == self.base.0[YAW] && from.0[SPIN] == self.base.0[SPIN] {
            let dt = self.dt.max(1e-3);
            for (i, v) in v.iter_mut().enumerate() {
                *v = (self.base.0[i] - was.0[i]) / dt;
            }
        }
        self.carry.set(v);
        self.base = from;
        self.was = from;
        let wind = m.wind();
        let squeeze = if wind > 1e-3 {
            (until / wind).clamp(0.05, 1.0)
        } else {
            1.0
        };
        self.act = Act {
            mv,
            until,
            begun: -until,
            age: 0.0,
            squeeze,
            from,
            blow: None,
            lead: 0.0,
            hold: false,
            aim: Aim::None,
            strikes: false,
            sep: 0.0,
            flown: false,
            blinks: false,
            blinked: false,
        };
    }

    /// Back to its guard.
    fn rest(&mut self) {
        // One who ends a move turned round has turned round.
        self.turned_round();
        let mv = if self.armed { Mv::Ready } else { Mv::Guard };
        self.begin(mv, 0.2);
    }

    /// One whose front shows the other way from the way it faces faces that
    /// way from here on: nothing of it moves.
    fn turned_round(&mut self) {
        if self.base.0[YAW].cos() < 0.0 {
            let to = wrap(self.base.0[YAW] - PI);
            self.was.0[YAW] += to - self.base.0[YAW];
            self.base.0[YAW] = to;
            self.facing = -self.facing;
        }
    }

    fn idle(&self) -> bool {
        matches!(self.act.mv, Mv::Guard | Mv::Ready) && self.flight.is_none()
    }

    fn down(&self) -> bool {
        self.lying > 0.0 || self.rising || matches!(self.flight, Some(f) if matches!(f.how, How::Thrown { .. }))
    }

    /// Whether it stands in its guard, still, with nothing left of what
    /// went before: as it must to bow.
    fn composed(&self) -> bool {
        self.idle()
            && self.act.until <= 0.0
            && self.next.is_empty()
            && !self.down()
            && self.stun <= 0.0
            && self.jolt <= 0.0
            && self.vx == 0.0
            && self.turn.abs() < 0.05
            && self.rock.x.abs() < 0.03
            && self.feet.iter().all(|foot| foot.t >= 1.0 && foot.grip >= 1.0)
    }

    /// Leave the ground, to come down `dur` seconds on at `to`.
    fn leap(&mut self, dur: f32, to: f32, flips: f32, how: How) {
        let dur = dur.max(0.12);
        self.flight = Some(Flight {
            t: 0.0,
            dur,
            x0: self.x,
            y0: self.y,
            vx: (to - self.x) / dur,
            vy: 0.5 * GRAVITY * dur - self.y / dur,
            flips,
            how,
            tumble: 0.0,
            sprung: false,
            g: GRAVITY,
        });
        self.vx = 0.0;
        self.goal = to;
    }

    /// Sent flying by a blow, at this speed.
    fn thrown(&mut self, vx: f32, vy: f32, lie: bool) {
        let y0 = self.y.max(0.0);
        let dur = (vy + (vy * vy + 2.0 * GRAVITY * y0).sqrt()) / GRAVITY;
        self.flight = Some(Flight {
            t: 0.0,
            dur: dur.max(0.12),
            x0: self.x,
            y0,
            vx,
            vy,
            flips: 0.0,
            how: How::Thrown { lie },
            tumble: 0.0,
            sprung: false,
            g: GRAVITY,
        });
        self.vx = 0.0;
        // (What it will get up with, it will still get up with.)
        self.next.retain(|q| q.mv == Mv::Upkick);
        self.begin(Mv::Thrown, 0.0);
        self.act.hold = true;
        self.rising = false;
        self.lying = 0.0;
    }

    /// Shoved by a blow: it slides, and where it slides to is where it now
    /// means to stand.
    fn shove(&mut self, v: f32) {
        self.vx += v;
        self.goal = (self.goal + v / 5.5).clamp(-LIMIT, LIMIT);
    }

    /// Seconds until it comes down, if it is in the air.
    fn lands_in(&self) -> Option<f32> {
        self.flight.map(|f| f.dur - f.t)
    }

    /// Where it will be when it is back on the ground.
    fn lands_at(&self) -> f32 {
        match self.flight {
            Some(f) => (f.x0 + f.vx * f.dur).clamp(-LIMIT, LIMIT),
            None => self.x,
        }
    }

    /// Where it will be `secs` from now, as far as it can tell.
    fn at_in(&self, secs: f32) -> f32 {
        let at = match self.flight {
            Some(f) => f.x0 + f.vx * (f.t + secs.max(0.0)).min(f.dur),
            None if self.down() => self.x,
            None => self.goal,
        };
        at.clamp(-LIMIT, LIMIT)
    }

    /// Come down `until` seconds from now instead, at the same place: the
    /// same flight, bent a little.
    fn retime(&mut self, until: f32) {
        if let Some(f) = &mut self.flight {
            let until = until.max(0.05);
            let (x, y) = (f.x0 + f.vx * f.t, (f.y0 + f.vy * f.t - 0.5 * f.g * f.t * f.t).max(0.0));
            let to = f.x0 + f.vx * f.dur;
            let u = f.t / f.dur;
            *f = Flight {
                t: 0.0,
                dur: until,
                x0: x,
                y0: y,
                vx: (to - x) / until,
                vy: 0.5 * f.g * until - y / until,
                // (So that its pose carries on from where it was.)
                flips: u,
                ..*f
            };
        }
    }

    /// The time of its move, its timers, and where it stands. `dt` is its
    /// own time, which a finishing blow slows; `real` the room's, which
    /// what is planned for it is counted in.
    fn tick(&mut self, dt: f32, real: f32, blows: &[Blow]) {
        self.dt = dt;
        // The move's clock: set by the blow it is for, until that lands;
        // and all but stopped while a blow that has landed is held.
        let held = self.jolt > 0.0;
        let rate = if held && self.pop <= 0.0 { HELD } else { 1.0 };
        if self.pop > 0.0 {
            self.pop -= dt;
        } else {
            self.jolt -= dt;
        }
        let tied = self
            .act
            .blow
            .and_then(|id| blows.iter().find(|b| b.id == id && !b.landed));
        match tied {
            // (Its blow has not landed until it has been seen to: the move
            // waits in the pose it lands in, and goes on from there.)
            Some(b) if self.act.lead == 0.0 => self.act.until = b.until.max(0.0),
            Some(b) => self.act.until = b.until - self.act.lead,
            None => self.act.until -= dt * rate,
        }
        self.act.age += dt;
        self.stun = (self.stun - dt).max(0.0);
        self.strikes_from -= real;
        self.struck_from -= real;
        if let Some((from, to)) = &mut self.aloft {
            *from -= real;
            *to -= real;
            if *to < -0.3 {
                self.aloft = None;
            }
        }
        if let Some(t) = &mut self.floored {
            *t -= real;
            if *t < -1.6 {
                self.floored = None;
            }
        }
        if let Some(t) = &mut self.alights {
            *t -= real;
            if *t < -0.3 {
                self.alights = None;
            }
        }
        self.touched = (self.touched + dt).min(10.0);
        self.lit = (self.lit + real).min(10.0);
        self.turn *= (-dt / 0.06).exp();
        self.rock.step(dt, 16.0, 0.6);
        let blade = if self.armed { 1.0 } else { 0.0 };
        self.blade += (blade - self.blade) * (1.0 - (-dt / 0.12).exp());

        // Lying, and getting up.
        if self.lying > 0.0 {
            self.lying -= dt;
            if self.lying <= 0.0 {
                self.begin(Mv::KipUp, 0.26);
                self.rising = true;
            }
        } else if self.rising && self.act.until < if self.act.mv == Mv::Upkick { -0.22 } else { 0.0 } {
            // (On its feet again.)
            self.rising = false;
            self.floored = None;
        }

        let m = self.act.mv.get();
        let t = -self.act.until;
        // A move made in the air leaves the ground when its time comes.
        if let Some(air) = m.air
            && !self.act.flown
            && self.flight.is_none()
            && t >= air.off * self.act.squeeze
            && t < 0.0
        {
            self.act.flown = true;
            let dur = air.down - t;
            // (Over the ground at one speed, so as to be where the blow
            // lands when it does.)
            let to = self.x + (self.goal - self.x) * dur / (-t).max(0.05);
            self.leap(dur, to.clamp(-LIMIT, LIMIT), 0.0, How::Strike);
        }

        // Where it is.
        let x0 = self.x;
        match &mut self.flight {
            Some(f) => {
                f.t += dt;
                let t = f.t.min(f.dur);
                self.x = (f.x0 + f.vx * t).clamp(-LIMIT, LIMIT);
                self.y = (f.y0 + f.vy * t - 0.5 * f.g * t * t).max(0.0);
            }
            // (Neither of them goes anywhere while a blow is held.)
            None if held => self.y = 0.0,
            None => {
                self.y = 0.0;
                if self.vx.abs() > 0.03 {
                    self.x += self.vx * dt;
                    self.vx *= (-dt * 5.5).exp();
                } else {
                    self.vx = 0.0;
                }
                // (One driven back hard does not walk until it has slowed.)
                if self.vx.abs() < 0.6
                    && !(m.air.is_some() && !self.act.flown && self.act.blow.is_some())
                    && !self.down()
                {
                    let until = self.act.until;
                    let rate = if self.act.blow.is_some() && until > 0.0 {
                        3.4 / until.max(0.07)
                    } else {
                        7.0
                    };
                    let step = (self.goal - self.x) * (1.0 - (-dt * rate).exp());
                    self.x += step.clamp(-WALK * dt, WALK * dt);
                }
                if self.x.abs() > LIMIT {
                    self.x = self.x.clamp(-LIMIT, LIMIT);
                    self.vx = 0.0;
                }
            }
        }
        self.speed = (self.x - x0).abs() / dt.max(1e-4);
    }

    /// The pose of the moment, from its move.
    fn posed(&mut self, dt: f32, bounce: f32, flick: [f32; 2]) {
        let m = self.act.mv.get();
        let t = -self.act.until;
        let (mut base, mut plant) = match (self.flight, self.act.mv) {
            (Some(f), Mv::Leap) => {
                let u = (f.t / f.dur).min(1.0);
                (
                    if f.sprung {
                        kata::spring(u, f.flips)
                    } else {
                        kata::leap(u, f.flips)
                    },
                    [false; 2],
                )
            }
            (Some(f), Mv::Thrown) => {
                let lie = matches!(f.how, How::Thrown { lie: true });
                let u = mix(f.flips, 1.0, (f.t / f.dur).min(1.0));
                let mut p = thrown(u, lie);
                // (Sent the length of the room, it turns over as it goes.)
                p.0[SPIN] -= f.tumble * TAU * smoothstep(0.04, 0.9, u);
                (p, [false; 2])
            }
            _ => {
                let p = m.pose(t, self.act.begun, &self.act.from, self.act.squeeze);
                self.stance = p.stance;
                self.due = p.due;
                (p.pose, p.plant)
            }
        };
        if matches!(self.act.mv, Mv::Leap | Mv::Thrown) && self.flight.is_some() {
            base = self.act.from.toward(&base, smoothstep(0.0, 0.14, self.act.age));
        }
        if self.flight.is_some() {
            plant = [false; 2];
        }
        self.was = self.base;
        self.base = base.plus(self.carry.step(dt), 1.0);

        // The small motions over it: the bounce of a fighter on its toes,
        // the flick of a hand, the rock of a blow met.
        let mut pose = self.base;
        // (One that begins to bow is let down off its toes by degrees.)
        if self.idle() || self.act.mv == Mv::Salute {
            pose.0[HIP_Y] -= 0.012 * bounce;
            pose.0[LEAN] += 0.02 * bounce;
        }
        for (hand, s) in flick.into_iter().enumerate() {
            if self.armed && hand == 1 {
                pose.0[PROP] += 0.5 * s;
                pose.0[ARMS + 2] += 0.2 * s;
            } else {
                pose.0[ARMS + 2 * hand] += 0.5 * s;
                pose.0[ARMS + 2 * hand + 1] -= 0.85 * s;
            }
        }
        pose.0[LEAN] += self.rock.x;
        pose.0[YAW] += self.turn;
        self.pose = pose;
        // A blow struck from farther than its limb reaches: the hips go in
        // after it, and come back.
        self.lunge = 0.0;
        if matches!(self.act.aim, Aim::Body(_)) && self.act.strikes && m.air.is_none() && self.flight.is_none() {
            let more = (self.act.sep - m.reach - 0.03).clamp(0.0, 0.1);
            let w = if t <= 0.0 {
                let s = smoothstep(m.cocked() * self.act.squeeze, 0.0, t);
                s * s
            } else {
                1.0 - smoothstep(0.08, 0.26, t)
            };
            self.lunge = more * w;
        }

        // A foot that comes back to the ground: one that is at the floor
        // stands where it comes down; one in the air (a leg that kicked) is
        // brought down to where its move has it stand, by the time the pose
        // it is on its way to is reached.
        for i in 0..2 {
            if plant[i] && !self.plant[i] {
                if self.j[ANKLE[i]][1] < FLOOR + 0.035 {
                    let reach = LEG_REACH * 0.9;
                    let at = self.j[ANKLE[i]][0].clamp(self.x - reach, self.x + reach);
                    self.feet[i] = Foot::standing(at);
                } else {
                    self.feet[i] = Foot {
                        grip: self.feet[i].grip,
                        down: self.due.clamp(0.07, 0.2),
                        ..Foot::standing(self.x + self.stance[i] * self.facing)
                    };
                }
            }
            let f = &mut self.feet[i];
            f.grip = if plant[i] {
                (f.grip + dt / f.down).min(1.0)
            } else {
                (f.grip - dt / LIFT).max(0.0)
            };
        }
        self.plant = plant;
    }

    /// Which way its body's own front shows: its facing, or the other way
    /// while it is turned round.
    fn front(&self) -> f32 {
        if self.pose.0[YAW].cos() < 0.0 {
            -self.facing
        } else {
            self.facing
        }
    }

    /// Step the feet that stand, as the body moves over them and as its
    /// move has them stand elsewhere.
    fn step(&mut self, dt: f32) {
        if self.flight.is_some() {
            return;
        }
        let (x, facing, stance) = (self.x + self.lunge * self.facing, self.facing, self.stance);
        let home = |i: usize| x + stance[i] * facing;
        let lead = (self.x - self.goal).clamp(-0.05, 0.05) * -0.6;
        for (i, f) in self.feet.iter_mut().enumerate() {
            let to = home(i) + lead;
            if f.t < 1.0 {
                f.t += dt / f.dur;
                f.to = to;
                if f.t >= 1.0 {
                    f.t = 1.0;
                    f.at = f.to;
                }
            }
        }
        if self.feet[0].t >= 1.0 && self.feet[1].t >= 1.0 {
            let off = [home(0) - self.feet[0].at, home(1) - self.feet[1].at];
            let i = usize::from(off[1].abs() > off[0].abs());
            let moving = self.speed > 0.25 || (self.goal - self.x).abs() > 0.03;
            let far = if moving { 0.055 } else { 0.022 };
            if off[i].abs() > far && self.plant[i] && self.feet[i].grip >= 1.0 {
                // (A step its move asks for comes down as the pose it is
                // for is reached: the foot lands with the blow.)
                let dur = if self.due > 0.0 {
                    self.due.clamp(0.05, 0.16)
                } else {
                    (0.15 - 0.04 * self.speed).clamp(0.06, 0.15)
                };
                let f = &mut self.feet[i];
                f.from = f.at;
                f.to = home(i) + lead;
                f.t = 0.0;
                f.dur = dur;
            }
        }
        // A foot left too far behind is dragged, before it pulls the hips
        // down.
        let hip = x + self.pose.0[HIP_X] * self.facing * self.pose.0[YAW].cos();
        let most = LEG_REACH * 0.78;
        for f in &mut self.feet {
            if f.t >= 1.0 {
                f.at = f.at.clamp(hip - most, hip + most);
            }
        }
    }

    /// The joints, from the pose, the feet that stand put where they stand.
    fn solve(&mut self) {
        self.pulled = [false; 4];
        let p = &self.pose;
        let at = self.x + self.lunge * self.facing;
        let mut root = [at, FLOOR + STAND + self.y];
        let front = self.front();
        // How much each foot is on the ground.
        let grip = [0, 1].map(|i| kata::Ease::InOut.at(self.feet[i].grip));
        if self.flight.is_none() {
            let hip = at + p.0[HIP_X] * self.facing * p.0[YAW].cos();
            for i in 0..2 {
                if self.plant[i] {
                    // (A foot the hips have gone too far from to stand over
                    // is dragged after them, and they do not sink to it.)
                    let behind = self.feet[i].x() - hip;
                    let drag = behind.abs() - LEG_REACH * 0.86;
                    if drag > 0.0 {
                        let by = -drag * sign(behind);
                        let f = &mut self.feet[i];
                        f.at += by;
                        f.from += by;
                        f.to += by;
                    }
                    let dx = (self.feet[i].x() - hip).abs();
                    let reach = LEG_REACH * 0.992;
                    let most = (reach * reach - dx * dx).max(0.0).sqrt();
                    let low = FLOOR + self.feet[i].lift() + most - p.0[HIP_Y];
                    root[1] = root[1].min(mix(root[1], low, grip[i]));
                }
            }
        }
        let mut j = p.joints(root, self.facing);
        // (A body that is turning round shows its knees and its toes
        // from the side they point to less and less, then from the other:
        // they swing across, and do not jump.)
        let turned = p.0[YAW].cos();
        for i in 0..2 {
            if grip[i] > 0.0 {
                let on = [self.feet[i].x(), FLOOR + self.feet[i].lift()];
                let to = lerp(j[ANKLE[i]], on, grip[i]);
                let (knee, ankle) = stood(j[HIP], to, self.facing);
                let (other, other_ankle) = stood(j[HIP], to, -self.facing);
                let w = 0.5 + 0.5 * turned;
                let ankle = lerp(other_ankle, ankle, w);
                let toe = lerp(sub(j[TOE[i]], j[ANKLE[i]]), [self.facing * turned * FOOT, 0.0], grip[i]);
                j[KNEE[i]] = lerp(other, knee, w);
                j[ANKLE[i]] = ankle;
                j[TOE[i]] = add(ankle, toe);
            }
        }
        self.way = p.prop_way(self.facing);
        // A foot its pose would put under the floor stands on it.
        for i in 0..2 {
            if j[ANKLE[i]][1] < FLOOR {
                let toe = sub(j[TOE[i]], j[ANKLE[i]]);
                let (knee, ankle) = stood(j[HIP], [j[ANKLE[i]][0], FLOOR], front);
                j[KNEE[i]] = knee;
                j[ANKLE[i]] = ankle;
                j[TOE[i]] = add(ankle, [toe[0], toe[1].max(0.0)]);
            }
        }
        // Nothing of it goes through a wall: it is moved over by as much as
        // would.
        let tip = add(j[HAND[1]], mul(self.way, BLADE * self.blade));
        let (mut least, mut most) = (tip[0], tip[0]);
        for (i, q) in j.iter().enumerate() {
            let r = if i == HEAD { HEAD_R } else { 0.0 };
            least = least.min(q[0] - r);
            most = most.max(q[0] + r);
        }
        let over = if most > WALL {
            WALL - most
        } else if least < -WALL {
            -WALL - least
        } else {
            0.0
        };
        if over != 0.0 {
            self.x += over;
            self.goal += over;
            for q in &mut j {
                q[0] += over;
            }
            for f in &mut self.feet {
                f.at += over;
                f.from += over;
                f.to += over;
            }
            if let Some(f) = &mut self.flight {
                f.x0 += over;
            }
        }
        // Nor through the floor.
        self.sunk = 0.0;
        for q in &mut j {
            self.sunk = self.sunk.max(FLOOR - q[1]);
            q[1] = q[1].max(FLOOR + 0.003);
        }
        self.j = j;
    }

    /// Put the limb its move strikes with `w` of the way to `target`.
    fn strike(&mut self, limb: Limb, target: V2, w: f32) {
        let front = self.front();
        let j = &mut self.j;
        match limb {
            Limb::Hand(i) => {
                let (was, elbow) = (j[HAND[i]], j[ELBOW[i]]);
                place_arm(j, i, lerp(was, target, w), front);
                self.pull[i] = sub(j[HAND[i]], was);
                self.bend[i] = sub(j[ELBOW[i]], elbow);
                self.pulled[i] = true;
            }
            Limb::Prop => {
                let (hand, elbow) = (j[HAND[1]], j[ELBOW[1]]);
                let edge = add(hand, mul(self.way, BLADE * kata::EDGE));
                let to = add(hand, mul(sub(target, edge), w));
                place_arm(j, 1, to, front);
                self.pull[1] = sub(j[HAND[1]], hand);
                self.bend[1] = sub(j[ELBOW[1]], elbow);
                self.pulled[1] = true;
            }
            Limb::Foot(i) => {
                let (was, knee) = (j[ANKLE[i]], j[KNEE[i]]);
                place_foot(j, i, lerp(was, target, w), self.facing, self.pose.0[YAW].cos());
                self.pull[2 + i] = sub(j[ANKLE[i]], was);
                self.bend[2 + i] = sub(j[KNEE[i]], knee);
                self.pulled[2 + i] = true;
                j[TOE[i]] = toe_in_the_room(j[ANKLE[i]], j[TOE[i]]);
            }
            Limb::Knee(_) | Limb::None => {}
        }
    }

    /// The limbs that were put on something and are no longer: each eases
    /// back to where its pose has it, and does not jump there. (Its joints
    /// are as far from where the pose has them as they were when it was let
    /// go, less with time, and no bone is drawn longer than it is.)
    fn let_go(&mut self, dt: f32) {
        let left = (-dt / LET_GO).exp();
        for k in 0..4 {
            if self.pulled[k] {
                continue;
            }
            let (by, bend) = (mul(self.pull[k], left), mul(self.bend[k], left));
            if by[0].hypot(by[1]) < 0.001 && bend[0].hypot(bend[1]) < 0.001 {
                self.pull[k] = [0.0; 2];
                self.bend[k] = [0.0; 2];
                continue;
            }
            self.pull[k] = by;
            self.bend[k] = bend;
            let j = &mut self.j;
            let (from, mid, end, bones) = if k < 2 {
                (NECK_AT, ELBOW[k], HAND[k], ARM)
            } else {
                (HIP, KNEE[k - 2], ANKLE[k - 2], LEG)
            };
            let within = |from: V2, to: V2, most: f32| {
                let d = dist(from, to);
                if d > most { lerp(from, to, most / d) } else { to }
            };
            let m = within(j[from], add(j[mid], bend), bones[0]);
            let e = within(m, add(j[end], by), bones[1]);
            // (Not through a wall: the figure was moved clear of them as
            // its pose has it, not as it is let go.)
            let (m, e) = ([m[0].clamp(-WALL, WALL), m[1]], [e[0].clamp(-WALL, WALL), e[1]]);
            let moved = sub(e, j[end]);
            j[mid] = m;
            j[end] = e;
            if k >= 2 {
                j[TOE[k - 2]] = toe_in_the_room(e, add(j[TOE[k - 2]], moved));
            }
        }
    }

    /// The end of the limb its move strikes with.
    fn end(&self) -> Option<V2> {
        kata::end_of(self.act.mv.get().limb, &self.j, self.way)
    }

    /// A place on its body, a little toward `toward` (1 or -1).
    fn body(&self, zone: Zone, toward: f32) -> V2 {
        let j = &self.j;
        match zone {
            Zone::High => add(j[HEAD], [toward * HEAD_R * 0.7, -0.01]),
            Zone::Mid => add(lerp(j[CHEST], j[NECK_AT], 0.45), [toward * 0.02, 0.0]),
            Zone::Low => add(lerp(j[HIP], j[CHEST], 0.55), [toward * 0.02, 0.0]),
            Zone::Legs => lerp(j[KNEE[0]], j[ANKLE[0]], 0.6),
        }
    }

    /// Its trail and its after-images.
    fn trimmings(&mut self, dt: f32) {
        for p in &mut self.trail {
            p[2] += dt;
        }
        self.trail.retain(|p| p[2] < 0.2);
        let m = self.act.mv.get();
        let t = -self.act.until;
        if m.limb != Limb::None && m.wind() > 0.05 && t > m.cocked() * self.act.squeeze - 0.03 && t < 0.07 {
            if let Some(end) = self.end() {
                if self.trail.first().is_none_or(|p| p[3] != self.stroke) || self.trail.len() < TRAIL {
                    self.trail.insert(0, [end[0], end[1], 0.0, self.stroke]);
                } else {
                    self.trail.rotate_right(1);
                    self.trail[0] = [end[0], end[1], 0.0, self.stroke];
                }
                self.trail.truncate(TRAIL);
            }
        } else if t >= 0.07 && self.trail.first().is_some_and(|p| p[3] == self.stroke) {
            self.stroke += 1.0;
        }
        for g in &mut self.ghosts {
            g.age += dt;
        }
        self.ghosts.retain(|g| g.age < 0.3);
        self.ghosting -= dt;
        self.ghost_in -= dt;
        if self.ghosting > 0.0 && self.ghost_in <= 0.0 {
            self.ghost_in = 0.075;
            if self.ghosts.len() >= GHOSTS {
                self.ghosts.remove(0);
            }
            self.ghosts.push(Ghost { j: self.j, age: 0.0 });
        }
    }
}

/// A leg from `hip` to a foot at `to` on the ground, its knee bent to
/// `front`: the knee and the ankle. Hips so low over a foot behind them that
/// the knee would be under the floor have it on the floor, the shin along
/// the ground behind it: a kneel, come into as the hips sink.
fn stood(hip: V2, to: V2, front: f32) -> (V2, V2) {
    let (knee, ankle) = reach(hip, to, LEG[0], LEG[1], front);
    let floor = FLOOR + KNEEL;
    if knee[1] >= floor {
        return (knee, ankle);
    }
    let out = (LEG[0].powi(2) - (hip[1] - floor).powi(2)).max(0.0).sqrt();
    let knee = [hip[0] + out * sign(knee[0] - hip[0]), floor];
    let shin = mul(unit(sub(to, knee), [-front, 0.0]), LEG[1]);
    let ankle = add(knee, shin);
    (knee, [ankle[0], ankle[1].max(FLOOR)])
}

/// Put the ankle of leg `i` at `to` (or as near as it reaches), its knee
/// bent forward (`turned` is how much of its front a body facing `facing`
/// shows: a knee seen from in front is on the line of its leg), its foot as
/// it was to its shin.
fn place_foot(j: &mut Joints, i: usize, to: V2, facing: f32, turned: f32) {
    let toe = sub(j[TOE[i]], j[ANKLE[i]]);
    let (knee, ankle) = reach(j[HIP], to, LEG[0], LEG[1], facing);
    let (other, _) = reach(j[HIP], to, LEG[0], LEG[1], -facing);
    j[KNEE[i]] = lerp(other, knee, 0.5 + 0.5 * turned);
    j[ANKLE[i]] = ankle;
    j[TOE[i]] = add(ankle, toe);
}

/// The pose of one sent flying, `u` of the way through its flight.
fn thrown(u: f32, lie: bool) -> Pose {
    let fly = Mv::Thrown.get().keys[0].pose;
    if lie {
        fly.toward(&Mv::Lie.get().keys[0].pose, smoothstep(0.5, 1.0, u))
    } else {
        // Over backward, and onto its feet.
        let mut p = fly.toward(&Mv::Fall.get().keys[0].pose, smoothstep(0.55, 1.0, u));
        p.0[SPIN] = mix(fly.0[SPIN], -TAU, smoothstep(0.08, 0.92, u));
        p
    }
}

/// A light: where a blow landed and was heard, and such.
#[derive(Clone, Copy)]
struct Fx {
    kind: f32,
    at: V2,
    age: f32,
    life: f32,
    size: f32,
    angle: f32,
    /// The voice whose color it is in: 0 the kick, 1 the snare, 2 the
    /// hats, 4 the tune; -1 for none of them (dust).
    voice: f32,
    seed: f32,
}

/// A blast of light on its way.
#[derive(Clone, Copy)]
struct Orb {
    blow: u32,
    by: usize,
    at: V2,
    from: V2,
    way: V2,
    loosed: bool,
    age: f32,
    size: f32,
    along: f32,
}

/// A flick of a hand, for a hat.
#[derive(Clone, Copy)]
struct Flick {
    who: usize,
    hand: usize,
    until: f32,
    beat: f64,
    sounds: Option<u64>,
    hit: f32,
    heard: bool,
    done: bool,
}

/// A mote on its way to the cube at the back, for a note.
#[derive(Clone, Copy)]
struct Mote {
    from: V2,
    until: f32,
    lead: f32,
    beat: f64,
    sounds: Option<u64>,
    hit: f32,
    heard: bool,
}

/// How far through its quarter turn the room is, `u` of the way through the
/// time it has for it: got up to speed over the first fifth and brought to
/// rest over the last, and steady between, so that it is never turning
/// faster than it has to.
fn glide(u: f32) -> f32 {
    let ramp = 0.22;
    let top = 1.0 / (1.0 - ramp);
    let u = u.clamp(0.0, 1.0);
    if u < ramp {
        0.5 * top * u * u / ramp
    } else if u < 1.0 - ramp {
        top * (u - 0.5 * ramp)
    } else {
        1.0 - 0.5 * top * (1.0 - u) * (1.0 - u) / ramp
    }
}

/// The room's roll, and the leap the fighters make through it.
#[derive(Clone, Copy)]
struct Drop {
    blow: u32,
    /// Seconds the fighters are in the air for.
    air: f32,
    from: f32,
    to: f32,
    /// Whether they have gathered themselves for it, and left the ground.
    crouched: bool,
    leapt: bool,
    /// On a drop, the drums coming back in: not as one phrase gives way to
    /// the next.
    peak: bool,
    /// How far through its turn the room is, 0 to 1.
    turned: f32,
}

/// The bow the two make to each other as a song begins.
#[derive(Clone, Copy)]
struct Salute {
    /// Seconds it has waited for both to be on their feet, in their guards
    /// and in their places.
    waited: f32,
    /// Once they have begun: seconds until they are back in their guards.
    left: Option<f32>,
}

/// A blow as it landed, for the tests.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub struct Landed {
    /// The drum it landed on, and whether the other sounded with it.
    pub voice: usize,
    pub also: bool,
    pub out: &'static str,
    /// When, by the driver's clock, who struck, and with what.
    pub at: f64,
    pub by: usize,
    pub mv: Mv,
}

pub struct Duel {
    conductor: Conductor,
    heard: Vec<Heard>,
    due: Vec<Due>,
    cues: Vec<Cue>,
    /// How far apart the blow to land next wants them.
    sep: f32,
    /// The snares known to be coming that are not yet planned for: one that
    /// a kick sounds with is that kick's blow.
    held: Vec<Cue>,
    /// The score being read: its stream, and the frames up to which each
    /// voice's hits have been planned for and heard.
    score: Option<u64>,
    asked: [u64; 4],
    told: [u64; 4],
    /// The frame the analyzer has heard to, and frames a second.
    now: Option<(u64, f32)>,
    /// What the score has of the kicks: the seconds until each to come; the
    /// longest gap between two, those of the last few seconds counted too;
    /// and how far ahead it has been heard, in seconds.
    coming: Vec<f32>,
    longest_gap: f32,
    seen: f32,
    beats: f64,
    period: f32,
    clock: f64,
    rng: Rng,
    f: [Fighter; 2],
    blows: Vec<Blow>,
    flicks: Vec<Flick>,
    motes: Vec<Mote>,
    orbs: Vec<Orb>,
    fx: Vec<Fx>,
    ids: u32,
    /// Which of the two leads, the style of the phrase, and the
    /// combination being worked through.
    lead: usize,
    style: Style,
    turn: usize,
    combo: &'static [Step],
    step: usize,
    /// The bars gone by the grid's count, and the bar and the phrase of
    /// eight they make it; and which beat the grid has the bars begin on,
    /// with the beats it has held to that for, its hold on the music firm.
    bars: f64,
    bar: i64,
    phrase: i64,
    first: usize,
    barred: f64,
    /// Whether the fight goes by the count for as long as it is in step
    /// with the music (`Grid::in_step`), and its phrases by the bars while
    /// they are known and stay where they are (`Grid::bars_known`,
    /// `Grid::bars_moved`); and not only while the beat is plain and the
    /// beat that begins a bar keeps its number. It does not, unless
    /// `BUTTERCANDY_DUEL_HOLD` is set (to anything but 0): for looking at
    /// the two side by side.
    by_hold: bool,
    /// Seconds since a kick sounded, and between the last two; how many in
    /// a row have come that long after the one before; when, by the clock,
    /// the last kick taken to be coming because they have is due; and when
    /// the conductor last foresaw one.
    since_kick: f32,
    kick_gap: f32,
    steady: u32,
    /// How many kicks have now come each soon after the one before (they
    /// run), and the seconds since a kick that was one of several so: one
    /// kick alone is not the drums.
    run: u32,
    since_run: f32,
    metro: f64,
    foreseen: f64,
    flicked: usize,
    formed: usize,
    since_form: f32,
    /// How many of the leader's blows it is since one put the other down.
    since_down: u32,
    answered: usize,
    /// How many hits have been answered at once, and the beat one of them
    /// last went up a wall.
    snapped: usize,
    sprang: f64,
    /// Seconds for which the two of them still move slowly, and the beat of
    /// the last finishing blow.
    slow: f32,
    finished: f64,
    /// The room's angle, the angles of the cubes within it (which follow,
    /// each later than the last), and the roll under way; when, by the
    /// driver's clock, the last roll was begun; the kick it was for, which
    /// is the first of a phrase, and from which the phrases to come are
    /// counted (when, and its frame if the score had it); and the way the
    /// room is rolling: on round, until a drop turns it back.
    roll: f32,
    lag: [f32; 3],
    drop: Option<Drop>,
    rolled: f64,
    lined: Option<(f64, Option<u64>)>,
    way: f32,
    /// Whether the phrases are counted from a kick the drums came in on,
    /// not from the grid's bars; the kick they were counted from before the
    /// drums last came back in, where that was so then too; for how many
    /// beats the grid has held the tempo; and whether the two have gathered
    /// themselves on a kick out of silence, and wait for another.
    rooted: bool,
    before: Option<(f64, Option<u64>)>,
    locked: f64,
    braced: bool,
    /// When, by the clock, the style is no longer kept as a roll set it;
    /// and how many kicks have been heard.
    styled: f64,
    kicks: u32,
    /// How many songs had begun when the music was last heard (nothing,
    /// before it has been), the bow for one that has begun since, and
    /// when, by the clock, the two were last back in their guards from one.
    songs: Option<f32>,
    salute: Option<Salute>,
    bowed: f64,
    /// Whether the hearing waits for a song to begin, so that what sounds
    /// next is one (`Grid::expects`): a song is told of only as its first
    /// sound is heard, and what is known ahead would have a blow land on
    /// that sound. And whether what there is to see is the stream paused,
    /// which is no silence.
    expected: bool,
    paused: bool,
    /// How much the two bounce on their toes: not at all while they bow.
    bounces: f32,
    /// The cube at the back: its height and how fast it is moving, how far
    /// it has turned and is turning to, and its last note.
    heart: Spring,
    heart_turn: f32,
    heart_to: f32,
    plucked: f32,
    pluck: f32,
    idle: f32,
    table: Vec<f32>,
    fresh: bool,
    #[cfg(test)]
    pub landed: Vec<Landed>,
    /// How many blows the kick and the snare have lit.
    #[cfg(test)]
    pub lights: [usize; 2],
}

impl Duel {
    pub fn new() -> Self {
        let mut d = Self {
            conductor: Conductor::new(),
            heard: Vec::new(),
            due: Vec::new(),
            cues: Vec::new(),
            sep: 1.0,
            held: Vec::new(),
            score: None,
            asked: [0; 4],
            told: [0; 4],
            now: None,
            coming: Vec::new(),
            longest_gap: 0.0,
            seen: 0.0,
            beats: 0.0,
            period: 0.5,
            clock: 0.0,
            rng: Rng(0x5eed),
            f: [Fighter::new(-0.23, 1.0), Fighter::new(0.23, -1.0)],
            blows: Vec::new(),
            flicks: Vec::new(),
            motes: Vec::new(),
            orbs: Vec::new(),
            fx: Vec::new(),
            ids: 1,
            lead: 0,
            style: STYLES[0],
            turn: 0,
            combo: combos(STYLES[0])[0],
            step: 0,
            bars: 0.0,
            bar: 0,
            phrase: 0,
            first: 0,
            barred: 0.0,
            by_hold: std::env::var("BUTTERCANDY_DUEL_HOLD").is_ok_and(|v| v != "0"),
            since_kick: 10.0,
            kick_gap: 0.5,
            steady: 0,
            run: 0,
            since_run: 10.0,
            metro: -1000.0,
            foreseen: -1000.0,
            flicked: 0,
            formed: 0,
            since_form: 10.0,
            since_down: 9,
            answered: 0,
            snapped: 0,
            sprang: -1000.0,
            slow: 0.0,
            finished: -1000.0,
            roll: 0.0,
            lag: [0.0; 3],
            drop: None,
            rolled: -1000.0,
            rooted: false,
            before: None,
            locked: 0.0,
            braced: false,
            lined: None,
            way: 1.0,
            styled: -1000.0,
            kicks: 0,
            songs: None,
            salute: None,
            bowed: -1000.0,
            expected: false,
            paused: false,
            bounces: 1.0,
            heart: Spring::default(),
            heart_turn: 0.0,
            heart_to: 0.0,
            plucked: 10.0,
            pluck: 0.0,
            idle: 0.0,
            table: vec![0.0; DATA_LEN],
            fresh: true,
            #[cfg(test)]
            landed: Vec::new(),
            #[cfg(test)]
            lights: [0; 2],
        };
        d.pack();
        d
    }

    /// Seconds from now to a hit: by the score if it is in it, else by the
    /// grid's clock.
    fn aim(&self, beat: f64, sounds: Option<u64>) -> f32 {
        match (self.now, sounds) {
            (Some((now, rate)), Some(at)) => ((at as f64 - now as f64) / rate.max(1.0) as f64) as f32,
            _ => ((beat - self.beats) * self.period as f64) as f32,
        }
    }

    /// The music has begun again: nothing planned for is coming.
    fn forget(&mut self) {
        self.blows.retain(|b| b.landed);
        self.held.clear();
        self.flicks.clear();
        self.motes.clear();
        self.orbs.clear();
        self.drop = None;
        self.lined = None;
        self.before = None;
        self.rooted = false;
        self.slow = self.slow.min(QUICKEN);
        for f in &mut self.f {
            f.next.clear();
            f.act.blow = None;
            f.aloft = None;
            f.floored = None;
            f.alights = None;
            // (One that is bowing is not free until its bow is made.)
            if f.act.mv != Mv::Salute {
                f.strikes_from = f.strikes_from.min(0.3);
                f.struck_from = f.struck_from.min(0.3);
            }
        }
    }

    /// The two stop: the music has, or another song has begun. A blow that
    /// has all but landed lands, one of them in the air for a blow or
    /// getting up with one finishes it, one thrown comes down, and a roll
    /// they have left the ground for is finished. Everything else is off,
    /// begun or not: whoever was in the middle of it goes back to its guard.
    fn stop(&mut self) {
        let Self { f, blows, drop, .. } = self;
        if drop.is_some_and(|d| !d.leapt) {
            *drop = None;
        }
        blows.retain(|b| {
            let committed =
                |f: &Fighter| f.act.blow == Some(b.id) && (b.until < LANDING || f.flight.is_some() || f.down());
            // (A form strikes nobody: it is off wherever its maker is in
            // it, shown or not.)
            drop.is_some_and(|d| d.blow == b.id)
                || (b.out == Out::Fall && f[1 - b.by].flight.is_some())
                || (b.out != Out::Form && (b.landed || f.iter().any(committed)))
        });
        for f in f.iter_mut() {
            f.next.retain(|q| blows.iter().any(|b| b.id == q.blow));
            if f.act.blow.is_some_and(|id| !blows.iter().any(|b| b.id == id)) {
                f.act.blow = None;
                if f.flight.is_none() && !f.down() && !f.idle() {
                    f.rest();
                }
            }
            // (One gathered to jump stands up again.)
            if f.act.mv == Mv::Crouch {
                f.act.hold = false;
            }
            f.aloft = None;
            f.floored = None;
            f.alights = None;
            // (One that is bowing is not free until its bow is made.)
            if f.act.mv != Mv::Salute {
                f.strikes_from = f.strikes_from.min(0.3);
                f.struck_from = f.struck_from.min(0.3);
            }
        }
        self.held.clear();
        // (A hand that is flicking finishes.)
        self.flicks.retain(|k| k.until < 0.09);
        self.slow = self.slow.min(QUICKEN);
        self.braced = false;
    }

    /// Another song has begun, and with it another fight: the two stop,
    /// and are to bow to each other first. And what was counted from the
    /// last song is counted afresh: its kicks, the kick its phrases were
    /// counted from, and when the room last rolled. So the drums' coming in
    /// is this song's first, and the room rolls with its phrases.
    fn begin_song(&mut self) {
        self.stop();
        self.lined = None;
        self.before = None;
        self.rooted = false;
        self.rolled = -1000.0;
        self.styled = -1000.0;
        // (A kick heard this instant is the song's first.)
        (self.kicks, self.run) = if self.since_kick < 0.25 { (1, 1) } else { (0, 0) };
        if self.run == 0 {
            self.since_kick = 10.0;
        }
        self.since_run = 10.0;
        self.step = usize::MAX;
        // (One song hard on another: the bow they are making is for both.)
        if self.salute.is_none_or(|s| s.left.is_none()) {
            self.salute = Some(Salute {
                waited: 0.0,
                left: None,
            });
        }
    }

    /// The bow at a song's beginning. It waits until both are on their feet
    /// with nothing landing and the room at rest; has them step to where
    /// they stand a fair way apart; begins when both stand there in their
    /// guards; and is over when both are back in them.
    fn salute(&mut self, dt: f32) {
        let Some(s) = self.salute else { return };
        if let Some(left) = s.left {
            // (They began as one, and are done as one.)
            if self.f.iter().any(|f| f.act.mv == Mv::Salute) {
                self.salute = Some(Salute {
                    left: Some(left - dt),
                    ..s
                });
            } else {
                self.salute = None;
                self.bowed = self.clock;
                // (The forms of a quiet passage open with bows of their
                // own: not after this one. See `note`.)
                self.formed = 2;
                self.since_form = 0.0;
            }
            return;
        }
        let waited = s.waited + dt;
        if waited >= PATIENCE {
            // (Given up: the fight goes on without it.)
            self.salute = None;
            return;
        }
        self.salute = Some(Salute { waited, ..s });
        let up = |f: &Fighter| f.flight.is_none() && !f.down();
        let landing = self.blows.iter().any(|b| !b.landed && b.out != Out::Void);
        let square = (self.roll / (PI / 2.0)).round() * (PI / 2.0);
        let rests = self.drop.is_none() && (self.roll - square).abs() < 0.01 && self.slow <= 0.0;
        if !up(&self.f[0]) || !up(&self.f[1]) || landing || !rests {
            return;
        }
        // Where they are to stand: as they are, if that is neither too near
        // nor too far, and else as much nearer or farther as makes it so.
        let gap = self.f[1].x - self.f[0].x;
        let apart = gap.abs().clamp(BOW[0], BOW[1]);
        let mid = (0.5 * (self.f[0].x + self.f[1].x)).clamp(-LIMIT + apart / 2.0, LIMIT - apart / 2.0);
        let side = if gap >= 0.0 { 1.0 } else { -1.0 };
        let places = [mid - side * apart / 2.0, mid + side * apart / 2.0];
        let ready = (0..2).all(|i| {
            let f = &self.f[i];
            f.composed() && (f.x - places[i]).abs() < 0.012 && f.facing == if i == 0 { side } else { -side }
        });
        if !ready {
            for (f, x) in self.f.iter_mut().zip(places) {
                f.goal = x;
            }
            return;
        }
        let m = Mv::Salute.get();
        let (wind, whole) = (m.wind(), m.wind() + m.rest());
        for f in &mut self.f {
            f.goal = f.x;
            f.begin(Mv::Salute, wind);
            // (Neither is free to strike, or there to be struck, until it
            // is over.)
            f.strikes_from = f.strikes_from.max(whole + 0.1);
            f.struck_from = f.struck_from.max(whole + 0.1);
        }
        self.salute = Some(Salute { left: Some(whole), ..s });
    }

    /// Whether a hit to come gets nothing from the two. It sounds while
    /// they bow to each other or wait to, or less than `BREATH` after they
    /// are back in their guards; or the hearing waits for a song to begin,
    /// whose first sounds they will bow to.
    fn bows_over(&self, c: &Cue) -> bool {
        self.salute
            .is_some_and(|s| s.left.is_none_or(|left| c.until < left + BREATH))
            || (self.clock - self.bowed) as f32 + c.until < BREATH
            || self.expected
    }

    fn light(&mut self, kind: f32, at: V2, size: f32, angle: f32, voice: f32) {
        let life = match kind {
            k if k == RING => 0.55,
            k if k == CRACK => 0.2,
            k if k == SPARKS => 0.26,
            k if k == BURST => 0.6,
            k if k == DUST => 0.5,
            k if k == IMPACT => 0.4,
            _ => 0.8,
        };
        if self.fx.len() >= FXS {
            // The oldest goes.
            let oldest = (0..self.fx.len())
                .max_by(|&a, &b| (self.fx[a].age / self.fx[a].life).total_cmp(&(self.fx[b].age / self.fx[b].life)))
                .unwrap_or(0);
            self.fx.remove(oldest);
        }
        let seed = self.rng.f();
        self.fx.push(Fx {
            kind,
            at,
            age: 0.0,
            life,
            size,
            angle,
            voice,
            seed,
        });
    }

    /// What the score has of the kicks now.
    fn read_kicks(&mut self, s: &Ahead) {
        self.now = Some((s.now, s.rate));
        self.seen = s.secs(s.reach) as f32;
        let kicks = s.hits.iter().filter(|h| h.voice == 0).map(|h| s.secs(h.at) as f32);
        self.coming.clear();
        self.coming.extend(kicks.clone().filter(|&t| t > 0.0));
        // (Of one kick alone there is no saying when the next would come.)
        let gaps = kicks.clone().zip(kicks.skip(1)).map(|(one, next)| next - one);
        self.longest_gap = gaps.reduce(f32::max).unwrap_or(f32::INFINITY);
    }

    /// The seconds until the first kick to come later than `after` seconds
    /// from now, as far as is known or can be guessed.
    fn next_kick(&self, after: f32) -> Option<f32> {
        if self.now.is_some() {
            return self.coming.iter().copied().find(|&t| t > after);
        }
        // Guessed: the kicks come as they have been coming.
        let gap = self.kick_gap;
        if !(0.2..=1.5).contains(&gap) || self.since_kick > 2.0 * gap {
            return None;
        }
        let mut t = gap - self.since_kick;
        while t <= after {
            t += gap;
        }
        Some(t)
    }

    fn blow(&self, id: u32) -> Option<&Blow> {
        self.blows.iter().find(|b| b.id == id)
    }

    /// Whether there are no kicks to fight to: none for a while, and none
    /// about to come.
    fn quiet(&self) -> bool {
        self.since_kick > 2.5 * self.period && self.next_kick(0.0).is_none_or(|t| t > 1.5 * self.period)
    }

    /// A blow not yet landed within `SLACK` of `until`.
    fn near(&mut self, until: f32) -> Option<&mut Blow> {
        self.blows
            .iter_mut()
            .find(|b| !b.landed && !matches!(b.out, Out::Void | Out::Form) && (b.until - until).abs() < SLACK)
    }

    // ---- Planning -----------------------------------------------------------

    fn plan(&mut self, c: Cue) {
        if c.until < 0.035 {
            // Too late to do anything about: it is answered when heard.
            return;
        }
        match c.voice {
            0 => self.kick(c),
            1 => self.held.push(c),
            2 => self.hat(c),
            _ => self.note(c),
        }
    }

    /// Whether fighter `i` can land a blow `until` seconds from now.
    fn can_strike(&self, i: usize, until: f32) -> bool {
        let f = &self.f[i];
        f.strikes_from <= until - 0.1 && f.aloft.is_none_or(|(_, to)| to < until - 0.3)
    }

    /// Whether fighter `i` is there, on its feet, to be struck then.
    fn can_take(&self, i: usize, until: f32) -> bool {
        let f = &self.f[i];
        f.struck_from <= until && f.aloft.is_none_or(|(_, to)| to < until - 0.25)
    }

    /// A blow for a kick, and for the snare that sounds with it if one does.
    fn kick(&mut self, c: Cue) {
        let with = self
            .held
            .iter()
            .position(|h| (h.until - c.until).abs() < SLACK)
            .map(|k| self.held.remove(k));
        let before = self.ids;
        let both = with.is_some() || c.paired;
        self.kick_alone(c, both);
        match (self.blows.iter_mut().find(|b| b.id >= before), with) {
            (Some(b), with) => {
                b.also |= both;
                b.hit = b.hit.max(with.map_or(0.0, |s| s.hit));
            }
            (None, Some(s)) => self.snare(s),
            (None, None) => {}
        }
    }

    fn kick_alone(&mut self, c: Cue, snare: bool) {
        // One landing with a snare's blow makes it both.
        if let Some(b) = self.near(c.until) {
            if b.voice != 0 {
                b.also = true;
            }
            b.hit = b.hit.max(c.hit);
            return;
        }
        // The roll's landing is the kick's; and the kick they leave the
        // ground on for it, and one that sounds while they are in the air,
        // have no blow.
        if let Some(d) = self.drop
            && let Some(b) = self.blow(d.blow)
            && c.until < b.until + 0.3
        {
            return;
        }
        if self.rolls_over(c.until) || self.bows_over(&c) {
            return;
        }
        for i in 0..2 {
            // One who sprang off a wall comes down on it, on its feet;
            if let Some(t) = self.f[i].alights
                && (t - c.until).abs() < 0.12
                && c.until > 0.06
            {
                self.push(1 - i, Mv::Guard, Out::Fall, &c, 0.0);
                let f = &mut self.f[i];
                f.alights = Some(c.until);
                f.struck_from = f.struck_from.max(c.until + 0.2);
                f.strikes_from = f.strikes_from.max(c.until + 0.16);
                return;
            }
            let Some(t) = self.f[i].floored else { continue };
            // one who was thrown comes down on it;
            if (t - c.until).abs() < 0.12 && c.until > 0.06 {
                self.push(1 - i, Mv::Guard, Out::Fall, &c, 0.0);
                let f = &mut self.f[i];
                f.floored = Some(c.until);
                let (struck, strikes) = if f.quick { (0.42, 0.3) } else { (0.7, 0.9) };
                f.struck_from = f.struck_from.max(c.until + struck);
                f.strikes_from = f.strikes_from.max(c.until + strikes);
                return;
            }
            // and one on its back gets up with it, feet first, into
            // whoever put it there: from here on the fight is its to lead.
            let lain = c.until - t;
            let other = &self.f[1 - i];
            if (0.3..1.3).contains(&lain)
                && !self.f[i].quick
                && !self.f[i].rising
                && !self.f[i].next.iter().any(|q| q.mv == Mv::Upkick)
                && other.aloft.is_none()
                && other.floored.is_none()
                && other.struck_from <= c.until
            {
                self.send(i, Mv::Upkick, Out::Heavy, &c);
                let f = &mut self.f[i];
                f.floored = None;
                f.strikes_from = c.until + 0.34;
                f.struck_from = c.until + 0.3;
                if f.lying > 0.0 {
                    f.lying = 5.0;
                }
                self.lead = i;
                self.step = usize::MAX;
                return;
            }
        }
        // One in the air from a blow can be struck there.
        for d in 0..2 {
            let a = 1 - d;
            if let Some((from, to)) = self.f[d].aloft
                && c.until > from + 0.22
                && c.until < to - 0.04
                && self.f[a].strikes_from <= c.until - 0.3
            {
                let mv = if c.until >= 0.36 { Mv::Flying } else { Mv::Smash };
                if c.until >= -mv.get().air.map_or(0.0, |a| a.off) * 0.8 {
                    self.send(a, mv, Out::Spike, &c);
                    return;
                }
            }
        }
        let (mut a, mut d) = (self.lead, 1 - self.lead);
        if !self.can_strike(a, c.until) || !self.can_take(d, c.until) {
            // The other's turn, if it can take it.
            if self.can_strike(d, c.until) && self.can_take(a, c.until) {
                (a, d) = (d, a);
            } else {
                #[cfg(test)]
                if std::env::var("BUTTERCANDY_WHY").is_ok() {
                    eprintln!(
                        "{:.2} kick in {:.2} skipped: lead {} strikes_from {:.2} {:.2} struck_from {:.2} {:.2} aloft {:?} {:?} floored {:?} {:?}",
                        self.clock,
                        c.until,
                        self.lead,
                        self.f[0].strikes_from,
                        self.f[1].strikes_from,
                        self.f[0].struck_from,
                        self.f[1].struck_from,
                        self.f[0].aloft,
                        self.f[1].aloft,
                        self.f[0].floored,
                        self.f[1].floored
                    );
                }
                return;
            }
        }
        // One backed up against a wall takes the lead as a combination
        // ends, and fights its way out.
        let backed = sign(self.f[d].x - self.f[a].x) * self.f[d].x > LIMIT - 0.28;
        if self.step >= self.combo.len() && backed && self.can_strike(d, c.until) && self.can_take(a, c.until) {
            (a, d) = (d, a);
            self.lead = a;
        }
        // As the drums are about to fall silent, the one with the more room
        // behind it presses, and the other gives ground under its guard:
        // until the last kick, when the one that gave it turns the fight
        // with a blow that has the length of the room to send the other.
        let mut by = a;
        if self.ending(&c) {
            // (How far a blow of `by` has to send the other.)
            let room = |by: usize| {
                let at = self.f[1 - by].x;
                LIE - sign(at - self.f[by].x) * at
            };
            if self.last_kick(&c) > c.until {
                if room(a) > room(d) + 0.1 && self.can_strike(d, c.until) && self.can_take(a, c.until) {
                    a = d;
                    self.lead = a;
                }
            } else if room(d) > room(a) {
                by = d;
            }
        }
        // The last kick before the drums fall silent ends the exchange.
        if let Some((by, mv)) = self.finisher(by, &c) {
            self.step = usize::MAX;
            self.since_down = 0;
            self.finished = self.beats;
            self.send(by, mv, Out::Finish, &c);
            return;
        }
        let (mv, out) = self.next_step(a, &c, snare);
        self.send(a, mv, out, &c);
    }

    /// The last of the kicks the score has, after `c`: `c`'s own time if
    /// none comes after it.
    fn last_kick(&self, c: &Cue) -> f32 {
        self.coming
            .iter()
            .copied()
            .filter(|&t| t > c.until + 0.06)
            .fold(c.until, f32::max)
    }

    /// Whether the drums look to be falling silent within a few kicks of
    /// `c`, as far as the score can tell: then the fight is brought round
    /// to its last blow, with nobody put on the floor or sent into the air
    /// before it, so that the last kick finds both on their feet.
    fn ending(&self, c: &Cue) -> bool {
        self.may_end(c) && self.seen - self.last_kick(c) >= (1.6 * self.kick_gap).max(0.8)
    }

    /// Whether the drums may be about to fall silent: the kick after the
    /// score's last is longer in coming than any was lately (drums that are
    /// only slow, or uneven, go on), though too little of the quiet has been
    /// heard yet to be sure (`ending`).
    fn may_end(&self, c: &Cue) -> bool {
        let last = self.last_kick(c);
        self.now.is_some()
            && self.kicks >= 8
            && last - c.until < 1.6
            && self.seen - last > 1.1 * self.longest_gap
            && self.beats - self.finished > 16.0
    }

    /// The blow to end on, and whose it is (`a`'s if it can be), if the
    /// kick `c` is the last before the drums fall silent, as far as the
    /// score can tell, and one of them has the time to throw one at the
    /// other.
    fn finisher(&self, a: usize, c: &Cue) -> Option<(usize, Mv)> {
        use Mv::*;
        let last = self.now.is_some()
            && self.kicks >= 8
            && self.seen >= c.until + (3.0 * self.kick_gap).max(1.9)
            && self.last_kick(c) <= c.until
            && self.beats - self.finished > 16.0
            && self.drop.is_none();
        if !last {
            return None;
        }
        let of: &[Mv] = match self.style {
            Style::Fists => &[Uppercut, Overhand, Backfist],
            Style::Feet => &[Spin, Round, Front],
            Style::Brawl => &[Hammer, Overhand, Front],
            Style::Air => &[Round, Side, Front],
            Style::Blades => &[Slash, Rising, Thrust],
            Style::Powers => &[Palm, Front, Backfist],
        };
        let up = |f: &Fighter| !f.down() && f.flight.is_none() && f.aloft.is_none() && f.floored.is_none();
        let found = [a, 1 - a].into_iter().find_map(|by| {
            let time = c.until.min(c.until - self.f[by].strikes_from + 0.1);
            of.iter().find_map(|&mv| {
                let m = mv.get();
                (up(&self.f[by]) && up(&self.f[1 - by]) && m.wind() * m.squeeze <= time).then_some((by, mv))
            })
        });
        #[cfg(test)]
        if found.is_none() && std::env::var("BUTTERCANDY_WHY").is_ok() {
            eprintln!(
                "{:.2} no finishing blow: up {} {} strikes_from {:.2} {:.2} in {:.2}",
                self.clock,
                up(&self.f[0]),
                up(&self.f[1]),
                self.f[0].strikes_from,
                self.f[1].strikes_from,
                c.until
            );
        }
        found
    }

    /// The leader's next blow, and what comes of it.
    fn next_step(&mut self, a: usize, c: &Cue, snare: bool) -> Step {
        if self.step >= self.combo.len() {
            // (Not one knockdown hard on another.)
            let all = combos(self.style);
            let calm = |c: &&&[Step]| !matches!(c.last(), Some((_, Out::Down | Out::Launch | Out::Throw)));
            let calms = all.iter().filter(calm).count();
            self.combo = if self.since_down < 9 && calms > 0 {
                let n = self.rng.below(calms);
                all.iter().filter(calm).nth(n).copied().unwrap_or(all[0])
            } else {
                self.rng.pick(all)
            };
            self.step = 0;
        }
        let (mut mv, mut out) = self.combo[self.step];
        self.step += 1;
        let d = 1 - a;
        let m = mv.get();
        // (A blast has to fly as well.)
        let wind = m.wind() * m.squeeze + if mv == Mv::Cast { 0.12 } else { 0.0 };
        // With no time for it, something quicker.
        let time = c.until.min(c.until - self.f[a].strikes_from + 0.1);
        if wind > time || (m.air.is_some() && time < m.wind() * 0.9) {
            mv = match (self.style, m.limb) {
                (Style::Blades, _) => Mv::Thrust,
                (_, Limb::Foot(_)) => Mv::Front,
                _ => {
                    if self.step.is_multiple_of(2) {
                        Mv::Jab
                    } else {
                        Mv::Backfist
                    }
                }
            };
            if matches!(out, Out::Launch | Out::Down | Out::Throw) {
                out = Out::Hit;
            }
        }
        // A blow less than sure of its hit is better met than landed.
        if c.chance < 0.6 && !matches!(out, Out::Block | Out::Clash) {
            out = Out::Block;
        }
        // With the snare, a blow that would be met by a guard is met by a
        // blow.
        if snare && out == Out::Block {
            out = Out::Clash;
        }
        // One is sent up only to be struck there on the next kick; and one
        // with its back near a wall has no room to fall, or to be thrown.
        let dir = if (self.f[d].x - self.f[a].x).abs() > 1e-3 {
            sign(self.f[d].x - self.f[a].x)
        } else {
            self.f[a].facing
        };
        let follows = self.next_kick(c.until + 0.3).is_some_and(|t| t - c.until < 1.0);
        if out == Out::Launch && !follows {
            out = Out::Heavy;
        }
        if matches!(out, Out::Down | Out::Launch) && dir * self.f[d].x > LIE - 0.12 {
            out = Out::Heavy;
        }
        if out == Out::Throw && -dir * self.f[a].x > LIE - 0.2 {
            out = Out::Hit;
            mv = Mv::Cross;
        }
        // With the room about to roll nobody is put on the floor, thrown or
        // sent into the air, or goes up a wall: the two are to leave the
        // ground together, from their feet. Nor is anybody put down when the
        // drums may be about to fall silent: one put on the floor then could
        // still be getting up as the last kick comes, with no last blow.
        let rolling = self.rolls_after(c.until, 4.2);
        if self.rolls_after(c.until, 6.2) || self.may_end(c) {
            match out {
                Out::Launch | Out::Down => out = Out::Heavy,
                Out::Throw => {
                    out = Out::Hit;
                    mv = Mv::Cross;
                }
                _ => {}
            }
        }
        // (With the drums about to stop every blow is met by a guard, which
        // is held up for the next if that comes hard on it, and nobody is
        // struck from across the room or from behind: the last kick is to
        // find them both standing, in each other's reach, and the one that
        // has been giving ground free to strike.)
        let ending = self.ending(c);
        if ending {
            out = Out::Block;
            mv = match mv {
                Mv::Grab => Mv::Cross,
                Mv::Cast => Mv::Palm,
                Mv::Dash => Mv::Front,
                other => other,
            };
        }
        // One who cannot guard is hit; one cornered goes over the top.
        let soon = if ending { 0.1 } else { 0.16 };
        let free = self.f[d].strikes_from <= c.until - soon && self.f[d].stun < c.until - 0.1;
        if matches!(out, Out::Block | Out::Clash) && !free {
            out = Out::Hit;
        }
        let backed = sign(self.f[d].x) == sign(self.f[d].x - self.f[a].x);
        let cornered = self.f[d].x.abs() > LIMIT - 0.12 && backed;
        let m = mv.get();
        let over = free
            && !ending
            && !rolling
            && c.until > 0.3
            && m.air.is_none()
            && m.zone != Zone::Legs
            && matches!(out, Out::Block | Out::Hit | Out::Heavy)
            && mv != Mv::Cast
            && mv != Mv::Grab;
        // By way of the wall, from as far off it as a step and a hop: if
        // there is the time to get up onto it, the blow is one that comes
        // in from far enough off to leave room over it, and it is a while
        // since the last time.
        let time = c.until.min(c.until - self.f[d].strikes_from + 0.1);
        let walled = self.f[d].x.abs() > LIMIT - 0.3 && backed;
        let far = m.reach >= 0.3 && !matches!(m.limb, Limb::Knee(_));
        if over && walled && far && time > HOP + 0.06 && self.beats - self.sprang > 24.0 {
            self.sprang = self.beats;
            out = Out::Spring;
        } else if over && cornered {
            out = Out::Vault;
        } else if cornered && free && c.until > 0.3 && m.air.is_none() && m.zone != Zone::Legs {
            // (Whatever else was to become of one in a corner does.)
        } else if matches!(out, Out::Throw) && (c.until < 0.3 || cornered) {
            out = Out::Hit;
            mv = Mv::Cross;
        }
        self.since_down = if matches!(out, Out::Down | Out::Launch | Out::Throw) {
            0
        } else {
            self.since_down + 1
        };
        (mv, out)
    }

    /// A blow for a snare: the other's answer.
    fn snare(&mut self, c: Cue) {
        if let Some(b) = self.near(c.until) {
            if b.voice != 1 {
                b.also = true;
            }
            b.hit = b.hit.max(c.hit);
            return;
        }
        if let Some(d) = self.drop
            && let Some(b) = self.blow(d.blow)
            && c.until < b.until + 0.3
        {
            return;
        }
        if self.rolls_over(c.until) || self.bows_over(&c) {
            return;
        }
        let (mut a, mut d) = (1 - self.lead, self.lead);
        if !self.can_strike(a, c.until) || !self.can_take(d, c.until) {
            if self.can_strike(d, c.until) && self.can_take(a, c.until) {
                (a, d) = (d, a);
            } else {
                return;
            }
        }
        self.answered += 1;
        let quick = answers(self.style);
        let mut mv = quick[self.answered % quick.len()];
        let m = mv.get();
        if m.wind() * m.squeeze > c.until.min(c.until - self.f[a].strikes_from + 0.1) {
            mv = if self.style == Style::Blades {
                Mv::Thrust
            } else {
                Mv::Jab
            };
        }
        let free = self.f[d].strikes_from <= c.until - 0.16;
        let out = if self.answered.is_multiple_of(3) && free {
            Out::Block
        } else {
            Out::Hit
        };
        self.send_as(a, mv, out, 1, &c);
    }

    fn send(&mut self, a: usize, mv: Mv, out: Out, c: &Cue) {
        self.send_as(a, mv, out, 0, c);
    }

    /// Record a blow, and return its id.
    fn push(&mut self, by: usize, mv: Mv, out: Out, c: &Cue, travel: f32) -> u32 {
        let id = self.ids;
        self.ids += 1;
        self.blows.push(Blow {
            id,
            by,
            mv,
            out,
            voice: c.voice.min(1),
            also: false,
            hit: c.hit,
            beat: c.beat,
            sounds: c.sounds,
            at: c.at,
            until: c.until,
            landed: false,
            heard: [false; 2],
            shown: [false; 2],
            point: [0.0, 0.0],
            way: [1.0, 0.0],
            flight: 0.0,
            travel,
        });
        id
    }

    /// Fighter `a` is to land `mv` on the other as `c` sounds.
    fn send_as(&mut self, a: usize, mv: Mv, mut out: Out, voice: usize, c: &Cue) {
        let d = 1 - a;
        let m = mv.get();
        let cast = mv == Mv::Cast;
        // A blast is let go a while before it lands: as long as there is
        // time for, once it has been thrown.
        let time = |f: &Fighter| c.until.min(c.until - f.strikes_from + 0.1);
        let travel = if cast {
            (time(&self.f[a]) - m.wind() * 0.75).clamp(0.12, 0.3)
        } else {
            0.0
        };
        // What the other does about it.
        let (answer, aim) = match out {
            Out::Block => {
                let guard = match (self.f[d].armed, m.zone) {
                    (true, _) if m.height > 0.42 => Mv::WardHigh,
                    (true, _) => Mv::WardLow,
                    (false, Zone::High) => Mv::BlockHigh,
                    (false, Zone::Legs) => Mv::BlockLow,
                    (false, _) => {
                        if m.weight == Weight::Light && m.zone == Zone::Mid {
                            Mv::Parry
                        } else {
                            Mv::BlockMid
                        }
                    }
                };
                (Some(guard), Aim::Guard)
            }
            Out::Clash => {
                // The same blow back, if there is time for it.
                let back = if cast {
                    Mv::Cast
                } else if m.air.is_some() || mv == Mv::Sweep || mv == Mv::Grab {
                    Mv::Round
                } else {
                    mv
                };
                let b = back.get();
                let fly = if back == Mv::Cast { travel } else { 0.0 };
                if b.wind() * b.squeeze + fly <= time(&self.f[d]) - 0.02 {
                    (Some(back), Aim::Meet)
                } else {
                    out = Out::Block;
                    (
                        Some(if self.f[d].armed { Mv::WardHigh } else { Mv::BlockHigh }),
                        Aim::Guard,
                    )
                }
            }
            Out::Vault => (None, Aim::Point([sign(self.f[d].x) * 0.995, FLOOR + m.height.max(0.2)])),
            // (Under the feet of the one up on the wall.)
            Out::Spring => (
                None,
                Aim::Point([sign(self.f[d].x) * 0.995, FLOOR + m.height.clamp(0.2, 0.36)]),
            ),
            _ => (None, Aim::Body(m.zone)),
        };
        let id = self.push(a, mv, out, c, travel);
        let n = self.blows.len() - 1;
        self.blows[n].voice = voice;

        // How far apart they are to be as it lands.
        let sep = if cast {
            0.78
        } else {
            match out {
                // (As far in front of the other as its guard is held.)
                Out::Block => m.reach + 0.01 + (0.6 * answer.map_or(0.1, |g| g.get().reach)).clamp(0.02, 0.12),
                Out::Clash => 0.86 * (m.reach + answer.map_or(0.1, |b| b.get().reach)),
                Out::Vault | Out::Spring => 0.0,
                _ if m.air.is_none() && mv != Mv::Upkick => (m.reach + 0.03).max(CLOSE),
                _ => m.reach + 0.03,
            }
        };
        let aim = if cast { Aim::None } else { aim };
        self.f[a].next.push(Queued {
            mv,
            blow: id,
            lead: travel,
            aim,
            sep,
            push: if matches!(out, Out::Block) { 0.04 } else { 0.0 },
            strikes: true,
        });
        // (One that strikes in the air is not free again until it is back
        // on the ground.)
        self.f[a].strikes_from = c.until + 0.14 + m.air.map_or(0.0, |air| air.down);
        if let Some(mv) = answer {
            self.f[d].next.push(Queued {
                mv,
                blow: id,
                lead: if mv == Mv::Cast { travel } else { 0.0 },
                aim: if out == Out::Clash && mv != Mv::Cast {
                    Aim::Meet
                } else {
                    Aim::None
                },
                sep: 0.0,
                push: 0.0,
                strikes: false,
            });
            self.f[d].strikes_from = c.until + 0.14;
        }
        // What it will do to the other, for the planning of what follows.
        let f = &mut self.f[d];
        match out {
            Out::Hit => f.strikes_from = f.strikes_from.max(c.until + 0.3),
            Out::Heavy => f.strikes_from = f.strikes_from.max(c.until + 0.55),
            Out::Launch => {
                // Up for long enough to be struck there on the next kick,
                // if one is coming.
                let next = self.next_kick(c.until + 0.3).map(|t| t - c.until);
                let flight = match next {
                    Some(t) if t < 1.0 => t + 2.0 * 0.22 / (GRAVITY * t),
                    _ => 0.72,
                };
                self.blows[n].flight = flight;
                let f = &mut self.f[d];
                f.aloft = Some((c.until, c.until + flight));
                f.strikes_from = f.strikes_from.max(c.until + flight + 0.25);
                f.struck_from = f.struck_from.max(c.until + flight + 0.1);
            }
            Out::Down | Out::Spike | Out::Throw => {
                // Down for long enough to land on the next kick, if one is
                // coming. It is up again at once, or stays down to kick its
                // way up: by chance.
                let next = self.next_kick(c.until + 0.28).map(|t| t - c.until);
                let flight = match next {
                    Some(t) if t < 0.75 => t,
                    _ => 0.4,
                };
                self.blows[n].flight = flight;
                let quick = self.rng.f() < 0.5;
                let f = &mut self.f[d];
                f.aloft = None;
                f.floored = Some(c.until + flight);
                f.quick = quick;
                let (struck, strikes) = if quick { (0.42, 0.3) } else { (0.75, 0.95) };
                f.struck_from = f.struck_from.max(c.until + flight + struck);
                f.strikes_from = f.strikes_from.max(c.until + flight + strikes);
            }
            Out::Vault => {
                f.strikes_from = f.strikes_from.max(c.until + 0.5);
                f.struck_from = f.struck_from.max(c.until + 0.45);
            }
            Out::Spring => {
                // Off the wall as the blow lands, and down on the kick after
                // it, if one is coming in time.
                let next = self.next_kick(c.until + 0.3).map(|t| t - c.until);
                let (flight, lands) = match next {
                    Some(t) if (0.4..=0.75).contains(&t) => (t, true),
                    _ => (0.5, false),
                };
                self.blows[n].flight = flight;
                let f = &mut self.f[d];
                f.alights = lands.then_some(c.until + flight);
                f.strikes_from = f.strikes_from.max(c.until + flight + 0.16);
                f.struck_from = f.struck_from.max(c.until + flight + 0.2);
            }
            Out::Finish => {
                // Down for as long as its slow flight takes.
                f.aloft = None;
                f.quick = false;
                f.floored = Some(c.until + FINISH);
                f.struck_from = f.struck_from.max(c.until + FINISH + 0.75);
                f.strikes_from = f.strikes_from.max(c.until + FINISH + 0.95);
                let f = &mut self.f[a];
                f.strikes_from = f.strikes_from.max(c.until + SLOW);
            }
            _ => {}
        }
    }

    /// A flick of a hand for a hat.
    fn hat(&mut self, c: Cue) {
        self.flicked += 1;
        let who = (self.lead + self.flicked) % 2;
        let f = &self.f[who];
        if !f.idle()
            || !f.next.is_empty()
            || f.stun > 0.0
            || self.drop.is_some()
            || self.slow > 0.0
            || self.bows_over(&c)
        {
            return;
        }
        if self
            .flicks
            .iter()
            .any(|k| k.who == who && (k.until - c.until).abs() < 0.11)
        {
            return;
        }
        self.flicks.push(Flick {
            who,
            hand: if f.armed { 1 } else { self.flicked / 2 % 2 },
            until: c.until,
            beat: c.beat,
            sounds: c.sounds,
            hit: c.hit,
            heard: false,
            done: false,
        });
    }

    /// A mote for a note of the tune.
    fn note(&mut self, c: Cue) {
        if self.motes.len() >= MOTES || c.until < 0.12 {
            return;
        }
        // From the rim of the back wall: the higher the note, the higher.
        let side = if self.motes.len().is_multiple_of(2) { 1.0 } else { -1.0 };
        let from = [
            side * (0.75 + 0.2 * self.rng.f()),
            mix(-0.6, 0.8, c.pitch.clamp(0.0, 1.0)),
        ];
        self.motes.push(Mote {
            from,
            until: c.until,
            lead: c.until,
            beat: c.beat,
            sounds: c.sounds,
            hit: c.hit,
            heard: false,
        });
        // With no drums to fight to they show their forms: a move to a
        // note, in turn, out of each other's reach.
        if !self.quiet() || self.drop.is_some() || self.slow > 0.0 || self.bows_over(&c) {
            return;
        }
        // (Nor while one of them is down, or in the air.)
        if self.f.iter().any(|f| f.down() || f.flight.is_some()) {
            return;
        }
        if self.formed > 0 && self.since_form > 3.0 {
            // (Another quiet passage: they begin again. With their bows,
            // unless they have bowed to each other since a kick last
            // sounded.)
            let bowed = self.since_kick > (self.clock - self.bowed) as f32;
            self.formed = if bowed { 2 } else { 0 };
        }
        self.since_form = 0.0;
        self.formed += 1;
        let i = self.formed % 2;
        let f = &self.f[i];
        let forms: &[Mv] = if self.formed <= 2 {
            // First they bow.
            &[Mv::Bow]
        } else if f.armed {
            &[Mv::Slash, Mv::Thrust, Mv::Rising, Mv::Reap]
        } else {
            &[
                Mv::Palm,
                Mv::Front,
                Mv::Sway,
                Mv::Spin,
                Mv::Backfist,
                Mv::Axe,
                Mv::Duck,
                Mv::Side,
                Mv::Uppercut,
                Mv::Round,
            ]
        };
        let mv = forms[(self.formed / 2) % forms.len()];
        let m = mv.get();
        let wind = if m.wind() > 0.0 { m.wind() } else { 0.17 };
        let least = wind * if mv == Mv::Bow { 0.6 } else { 1.0 };
        if !f.idle() || !f.next.is_empty() || f.stun > 0.0 || f.strikes_from > c.until - least || least > c.until {
            return;
        }
        let id = self.push(i, mv, Out::Form, &c, 0.0);
        if let Some(b) = self.blows.last_mut() {
            // (No drum's.)
            b.voice = 9;
        }
        let f = &mut self.f[i];
        f.next.push(Queued {
            mv,
            blow: id,
            lead: 0.0,
            aim: Aim::None,
            sep: FORMS,
            push: 0.0,
            strikes: true,
        });
        f.strikes_from = c.until + m.rest() * 0.6;
    }

    // ---- The roll -----------------------------------------------------------

    /// Another style, for another phrase.
    fn restyle(&mut self) {
        self.turn += 1;
        if STYLES[self.turn % STYLES.len()] == self.style {
            self.turn += 1;
        }
        self.style = STYLES[self.turn % STYLES.len()];
        self.step = usize::MAX;
    }

    /// How long the fighters are in the air for while the room rolls: two
    /// beats, or one where two would be long.
    fn air(&self) -> f32 {
        if 2.0 * self.period <= 1.2 {
            2.0 * self.period
        } else {
            self.period.min(1.1)
        }
    }

    /// Seconds from one kick to a later one, each given by when it sounded
    /// by the driver's clock and by its frame if the score had it: by the
    /// frames where both have one.
    fn between(&self, from: (f64, Option<u64>), to: (f64, Option<u64>)) -> f64 {
        match (self.now, from.1, to.1) {
            (Some((_, rate)), Some(a), Some(b)) => (b as f64 - a as f64) / rate.max(1.0) as f64,
            _ => to.0 - from.0,
        }
    }

    /// Seconds since the kick the phrases are counted from, where there is
    /// one and it is not too long ago to count from.
    fn gone(&self) -> Option<f64> {
        let (at, sounds) = self.lined?;
        let gone = match (self.now, sounds) {
            (Some((now, rate)), Some(then)) => (now as f64 - then as f64) / rate.max(1.0) as f64,
            _ => self.clock - at,
        };
        (gone < 2.5 * PHRASE * self.period as f64).then_some(gone)
    }

    /// Seconds to the kick the room is next to roll on, the drums going on
    /// as they are, and that kick's frame where the score has it: the first
    /// kick of the phrase to come. The phrases are of eight bars, counted
    /// from the kick the room last rolled on (the drums' first, or a drop),
    /// or by the grid's bars where it has not rolled yet, or not for long.
    /// They are counted in time, at the tempo as it is now: the count of
    /// beats runs wrong while the grid is still finding the tempo, which is
    /// just when the drums come in. None where the score has no kick there.
    fn line(&self) -> Option<(f32, Option<u64>)> {
        let period = self.period;
        if self.drop.is_some() || self.idle > 0.5 || self.since_kick > 2.5 * period {
            return None;
        }
        let phrase = PHRASE * period as f64;
        let gone = self.gone().unwrap_or(self.bars * 4.0 * period as f64);
        // (The line to come is the first more than a quarter of a beat off:
        // one nearer has been rolled for, or will not be.)
        let slack = 0.25 * period as f64;
        let mut to = (phrase - (gone + slack).rem_euclid(phrase) + slack) as f32;
        // The kick the phrases are counted from may not be the first of its
        // bar: the drums came in with their first kick lost under what led
        // up to it, or on a kick before the bar. Then the line is the
        // bar's, a beat from there. The bars go on through a break: so
        // where the drums came back in a beat after a line of the bars the
        // phrases were counted by before, their first kick was lost, and
        // where they came back in on one, nothing was. Failing that, the
        // grid's bars say, where it has had hold of them for a while and
        // has this line on the second beat of one, or the fourth.
        let across = match (self.before, self.lined) {
            (Some(old), Some(new)) if self.locked >= 4.0 && self.gone().is_some() => {
                let beats = self.between(old, new) / period as f64;
                let whole = beats.round();
                ((beats - whole).abs() < 0.3 && beats < 3.5 * PHRASE).then_some(whole.rem_euclid(4.0) as i64)
            }
            _ => None,
        };
        match across {
            Some(0) => {}
            Some(1) => to -= period,
            _ if self.barred >= 16.0 => {
                let at = (self.bars * 4.0 + (to / period) as f64).rem_euclid(4.0);
                if (at - 1.0).abs() < 0.3 {
                    to -= period;
                } else if (at - 3.0).abs() < 0.3 {
                    to += period;
                }
            }
            _ => {}
        }
        let near = |t: f32| (t - to).abs() < 0.35 * period;
        let Some((now, rate)) = self.now else {
            // Guessed: the kick nearest it, the kicks coming as they have
            // been; and where they have been coming steadily, however far
            // from it that is, since it is on a kick that the two are to
            // come down.
            let gap = self.kick_gap;
            if (0.2..=1.5).contains(&gap) {
                let first = gap - self.since_kick;
                let t = first + ((to - first) / gap).round() * gap;
                if near(t) || self.steady >= 3 {
                    return Some((t, None));
                }
            }
            return Some((to, None));
        };
        if to > self.seen - 0.1 {
            // (Farther off than the score reaches.)
            return Some((to, None));
        }
        let t = self
            .coming
            .iter()
            .copied()
            .filter(|&t| near(t))
            .min_by(|p, q| (p - to).abs().total_cmp(&(q - to).abs()))?;
        Some((t, Some(now + (t as f64 * rate as f64).round() as u64)))
    }

    /// The same, if the room is to roll on it: none where the score shows
    /// the drums falling silent after it, which is the last blow's moment
    /// and not the room's.
    fn rolls_on(&self) -> Option<(f32, Option<u64>)> {
        self.line().filter(|&(t, sounds)| {
            let last = self.coming.iter().copied().fold(t, f32::max);
            sounds.is_none() || self.kicks < 8 || self.seen - last < (1.6 * self.kick_gap).max(0.8)
        })
    }

    /// Whether the two leave the ground for a roll within `beats` beats of
    /// a blow `until` seconds off, if the drums go on: it should leave them
    /// both on their feet. (Drums that look to be falling silent may only
    /// be slow, or uneven.)
    fn rolls_after(&self, until: f32, beats: f32) -> bool {
        self.line()
            .is_some_and(|(t, _)| until > t - self.air() - beats * self.period)
    }

    /// Whether a hit `until` seconds off sounds while the two are leaving
    /// the ground for a roll, or in the air over it: it gets no blow.
    fn rolls_over(&self, until: f32) -> bool {
        self.rolls_on()
            .is_some_and(|(t, _)| until > t - self.air() - 0.1 && until < t + 0.3)
    }

    /// See whether the room is to roll: on a drop, and with every phrase.
    fn consider_roll(&mut self) {
        if self.drop.is_some() || self.idle > 0.5 || self.salute.is_some() {
            return;
        }
        let period = self.period;
        let air = self.air();
        // The kick the drums come back in on, if the score has it: the
        // first of a run of kicks that a stretch without them ends on. (One
        // kick alone is not the drums, and does not end the stretch.)
        let quiet = 5.5 * period;
        let mut land: Option<(f32, Option<u64>)> = None;
        let mut peak = false;
        if let Some((now, rate)) = self.now
            && self.clock - self.rolled >= AGAIN
        {
            let (mut last, mut before) = (-self.since_run, -self.since_kick);
            for (i, &t) in self.coming.iter().enumerate() {
                let running = t - before < 1.5;
                // (Another follows it, as far as the score shows.)
                let follows = match self.coming.get(i + 1) {
                    Some(&next) => next - t < 1.5,
                    None => self.seen < t + 1.0,
                };
                if !running && follows && t - last >= quiet && t >= air + 0.1 && t <= air + 0.6 {
                    let at = now + (t as f64 * rate as f64).round() as u64;
                    land = Some((t, Some(at)));
                    peak = true;
                    break;
                }
                if running || follows {
                    last = t;
                }
                before = t;
            }
        }
        // Or the first kick of a phrase: as they leave the ground for it on
        // the kick two beats before.
        if land.is_none()
            && let Some((t, sounds)) = self.rolls_on()
            && t >= air + 0.02
            && t <= air + 0.3
            && (sounds.is_some() || self.now.is_none())
        {
            land = Some((t, sounds));
        }
        let Some((until, sounds)) = land else { return };
        // (The frame of the tap is the kick's own, which planning it would
        // have asked for: so that it is not planned for twice.)
        let sounds = sounds.inspect(|&at| {
            self.asked[0] = self.asked[0].max(at + 1);
        });
        self.start_roll(until, sounds, air.min(until), peak);
    }

    /// Begin a roll whose landing is `until` seconds off, the fighters to
    /// leave the ground `air` seconds before it. `peak`: it is a drop, the
    /// drums coming back in.
    fn start_roll(&mut self, until: f32, sounds: Option<u64>, air: f32, peak: bool) {
        let line = self.beats + (until / self.period) as f64;
        // (Guessed, the landing is kept by the clock, and by the kicks as
        // they come: the grid may not hold the music, least of all as the
        // drums come in.)
        let c = Cue {
            voice: 0,
            until,
            beat: line,
            sounds,
            at: (sounds.is_none() && self.now.is_none()).then_some(self.clock + until as f64),
            hit: 1.0,
            chance: 1.0,
            pitch: 0.0,
            paired: false,
        };
        // Whatever was planned for then is off.
        for b in &mut self.blows {
            if !b.landed && b.until > until - air - 0.1 {
                b.out = Out::Void;
            }
        }
        let also = self.held.iter().any(|h| (h.until - until).abs() < SLACK);
        self.held.retain(|h| h.until < until - air - 0.1);
        let id = self.push(self.lead, Mv::Leap, Out::Slam, &c, 0.0);
        if let Some(b) = self.blows.last_mut() {
            b.also = also;
        }
        // The room goes on round the way it was going, until a drop turns
        // it back.
        if peak && self.lined.is_some() {
            self.way = -self.way;
        }
        self.drop = Some(Drop {
            blow: id,
            air,
            from: self.roll,
            to: self.roll + self.way * PI / 2.0,
            crouched: false,
            leapt: false,
            peak,
            turned: 0.0,
        });
        self.rolled = self.clock;
        self.braced = false;
        // (What the phrases were counted from until now is kept through the
        // drums' coming back in, to tell which beat of its bar they do it
        // on: where that was itself a kick they came in on, a phrase or so
        // ago.)
        let counted = self.rooted && self.gone().is_some();
        self.before = if peak && counted { self.lined } else { None };
        self.rooted = peak || counted;
        self.lined = Some((self.clock + until as f64, sounds));
        // What follows a drop is fought with blasts of light, for a phrase
        // (not the drums' first entry: a fight begins with fists); and what
        // follows any other roll in the style that is next, from when they
        // leave the ground. Either way the style is kept until the room has
        // had the time to roll again.
        if peak && self.kicks >= 8 {
            self.style = Style::Powers;
            self.step = usize::MAX;
        }
        self.styled = self.clock + until as f64 + (PHRASE + 1.0) * self.period as f64;
        for f in &mut self.f {
            f.strikes_from = f.strikes_from.max(until + 0.3);
            f.struck_from = f.struck_from.max(until + 0.25);
            f.aloft = None;
            f.floored = None;
            f.alights = None;
        }
    }

    /// One on its feet with nothing in hand gathers itself to jump, and is
    /// down in `lead` seconds.
    fn gather(&mut self, lead: f32) {
        for f in &mut self.f {
            let free = f.idle() || (f.act.until < -0.1 && f.act.mv.get().air.is_none());
            if free && f.flight.is_none() && !f.down() && f.jolt <= 0.0 {
                f.next.clear();
                f.begin(Mv::Crouch, lead);
                f.act.hold = true;
            }
        }
    }

    fn roll(&mut self, dt: f32) {
        if let Some(d) = self.drop {
            let until = self.blow(d.blow).map_or(-1.0, |b| b.until);
            if !d.crouched && until <= d.air + GATHER {
                self.gather((until - d.air).max(0.06));
                if let Some(d) = &mut self.drop {
                    d.crouched = true;
                }
            }
            if !d.leapt && until <= d.air {
                // Up they go, and over, each on its own side of the other
                // and both turning the way the room does; and what follows
                // is fought in another style.
                if !d.peak {
                    self.restyle();
                }
                let order = if self.f[0].x <= self.f[1].x { 1.0 } else { -1.0 };
                let way = sign(d.to - d.from);
                let mut left = [None; 2];
                for (i, f) in self.f.iter_mut().enumerate() {
                    let side = if i == 0 { -order } else { order };
                    let to = side * 0.3 + 0.12 * f.x;
                    if f.flight.is_none() && !f.down() {
                        left[i] = Some(f.x);
                    }
                    f.next.clear();
                    f.lying = 0.0;
                    f.rising = false;
                    f.stun = 0.0;
                    f.begin(Mv::Leap, 0.0);
                    f.act.hold = true;
                    f.leap(until.max(0.2), to, side * way, How::Leap);
                    f.ghosting = until;
                }
                for x in left.into_iter().flatten() {
                    self.light(DUST, [x, FLOOR], 0.6, 0.0, -1.0);
                }
                if let Some(d) = &mut self.drop {
                    d.leapt = true;
                }
            }
            // (Guessed, the landing's moment is moved a little as the kicks
            // come. The room does not jump for that: it hurries, or waits.)
            let air = d.air.max(0.1);
            let u = (1.0 - (until / air).clamp(0.0, 1.0)).clamp(d.turned, d.turned + 2.5 * dt / air);
            if let Some(d) = &mut self.drop {
                d.turned = u;
            }
            self.roll = mix(d.from, d.to, glide(u));
            if until <= 0.0 {
                self.roll = d.to;
                self.drop = None;
            }
        } else {
            // (One kick alone was not the drums coming in: the two, who
            // gathered themselves on it, stand up again.)
            if self.braced && self.since_kick > BRACE {
                self.braced = false;
                for f in &mut self.f {
                    if f.act.mv == Mv::Crouch {
                        f.act.hold = false;
                    }
                }
            }
            // (A roll cut short, the music having begun again, is finished:
            // the room comes to rest square. And a whole turn is no turn:
            // the angles are kept small.)
            let rest = (self.roll / (PI / 2.0)).round() * (PI / 2.0);
            self.roll += (rest - self.roll) * (1.0 - (-dt * 6.0).exp());
            if self.roll.abs() > 2.0 * TAU {
                let whole = (self.roll / TAU).round() * TAU;
                self.roll -= whole;
                for lag in &mut self.lag {
                    *lag -= whole;
                }
            }
        }
        // The cubes within follow, each later than the last.
        let mut to = self.roll;
        for (i, lag) in self.lag.iter_mut().enumerate() {
            *lag += (to - *lag) * (1.0 - (-dt * (4.2 - 1.1 * i as f32)).exp());
            to = *lag;
        }
    }

    // ---- The frame ----------------------------------------------------------

    /// Begin the moves whose moment has come.
    fn begin_queued(&mut self) {
        for i in 0..2 {
            // What is no longer coming is forgotten; of the rest, the one
            // for the soonest blow is next.
            let mut soonest: Option<(usize, f32)> = None;
            let mut k = 0;
            while k < self.f[i].next.len() {
                let q = self.f[i].next[k];
                let until = self
                    .blow(q.blow)
                    .filter(|b| !b.landed && b.out != Out::Void)
                    .map(|b| b.until - q.lead);
                match until {
                    Some(until) if until >= -0.02 => {
                        if soonest.is_none_or(|(_, t)| until < t) {
                            soonest = Some((k, until));
                        }
                        k += 1;
                    }
                    _ => {
                        self.f[i].next.remove(k);
                    }
                }
            }
            // (One on its back with nothing left to get up into gets up.)
            if self.f[i].lying > 0.5 && !self.f[i].next.iter().any(|q| q.mv == Mv::Upkick) {
                self.f[i].lying = 0.12;
            }
            let Some((k, until)) = soonest else { continue };
            let q = self.f[i].next[k];
            if self.blow(q.blow).is_none() {
                continue;
            }
            let m = q.mv.get();
            let wind = if m.wind() > 0.0 { m.wind() } else { 0.17 };
            if until > wind + 0.012 {
                continue;
            }
            // (A bow is made to its end.)
            if self.f[i].act.mv == Mv::Salute {
                continue;
            }
            let f = &self.f[i];
            let able = if q.mv == Mv::Upkick {
                // (From its back, and only that way up: its feet toward
                // the other.)
                f.flight.is_none() && f.act.mv == Mv::Lie
            } else {
                // (And a blow that has landed is held before the next.)
                f.stun <= 0.0 && !f.down() && f.flight.is_none() && f.jolt <= 0.0
            };
            if !able {
                continue;
            }
            // The blow it is in the middle of comes first.
            if let Some(id) = f.act.blow
                && id != q.blow
                && self.blow(id).is_some_and(|b| !b.landed && b.out != Out::Void)
            {
                continue;
            }
            self.f[i].next.remove(k);
            let (x, other) = (self.f[i].x, self.f[1 - i].x);
            let dir = if (other - x).abs() > 1e-3 {
                sign(other - x)
            } else {
                self.f[i].facing
            };
            if q.mv == Mv::Upkick && dir != self.f[i].facing {
                // The other has gone round behind its head: no kick.
                if let Some(b) = self.blows.iter_mut().find(|b| b.id == q.blow) {
                    b.out = Out::Void;
                }
                self.f[i].lying = 0.05;
                continue;
            }
            let f = &mut self.f[i];
            // (One whose back is to the other but whose front, turned
            // round, shows that way, strikes that way.)
            if q.strikes && q.mv != Mv::Upkick && dir != f.facing {
                f.turned_round();
            }
            f.begin(q.mv, until);
            f.act.blow = Some(q.blow);
            f.act.lead = q.lead;
            f.act.aim = q.aim;
            f.act.strikes = q.strikes;
            f.act.sep = q.sep;
            if q.strikes && q.mv == Mv::Upkick {
                f.lying = 0.0;
                f.rising = true;
                f.stun = 0.0;
                f.goal = x;
            } else if q.strikes {
                // It turns to the other, if the other has got behind it.
                if dir != f.facing && f.base.0[YAW].cos() > 0.0 {
                    f.facing = dir;
                    f.turn += PI;
                }
                // The other gives way a little to a blow it meets.
                let other = &mut self.f[1 - i];
                if q.push != 0.0 && !other.down() && other.flight.is_none() {
                    other.goal = (other.goal + dir * q.push).clamp(-LIMIT, LIMIT);
                }
                if q.mv == Mv::Cast {
                    let at = self.f[i].j[HAND[0]];
                    if self.orbs.len() < ORBS {
                        self.orbs.push(Orb {
                            blow: q.blow,
                            by: i,
                            at,
                            from: at,
                            way: [dir, 0.0],
                            loosed: false,
                            age: 0.0,
                            size: 0.0,
                            along: 0.0,
                        });
                    }
                }
                if q.mv == Mv::Dash {
                    self.f[i].ghosting = until + 0.12;
                    // Through the other and out behind it, if it is to
                    // land there and there is room.
                    let lands = self
                        .blow(q.blow)
                        .is_some_and(|b| matches!(b.out, Out::Hit | Out::Heavy));
                    let behind = self.f[1 - i].at_in(until) + dir * q.sep;
                    self.f[i].act.blinks = lands && until >= 0.2 && behind.abs() <= LIMIT - 0.02;
                }
            } else if q.mv == Mv::Cast && self.orbs.len() < ORBS {
                let at = self.f[i].j[HAND[0]];
                self.orbs.push(Orb {
                    blow: q.blow,
                    by: i,
                    at,
                    from: at,
                    way: [self.f[i].facing, 0.0],
                    loosed: false,
                    age: 0.0,
                    size: 0.0,
                    along: 0.0,
                });
            }
        }
        // One about to be vaulted over: the other goes up before the blow
        // arrives. By way of the wall, it hops up onto the wall behind it
        // first, and springs off as the blow lands under its feet.
        for k in 0..self.blows.len() {
            let b = self.blows[k];
            if !matches!(b.out, Out::Vault | Out::Spring) || b.landed {
                continue;
            }
            let d = 1 - b.by;
            // (Nor does one that is bowing go anywhere.)
            if self.f[d].act.mv == Mv::Salute {
                continue;
            }
            let on_wall = matches!(self.f[d].flight, Some(fl) if fl.how == How::Wall);
            // (Out from the wall it is backed against.)
            let dir = if self.f[d].x.abs() > 0.45 {
                -sign(self.f[d].x)
            } else {
                sign(self.f[b.by].x - self.f[d].x)
            };
            // (Off the wall already: nothing more to do.)
            if b.out == Out::Spring && matches!(self.f[d].flight, Some(fl) if fl.how == How::Leap) {
                continue;
            }
            if b.out == Out::Spring && !on_wall {
                let f = &mut self.f[d];
                let busy = f
                    .act
                    .blow
                    .is_some_and(|id| id != b.id && self.blows.iter().any(|o| o.id == id && !o.landed));
                let able = f.flight.is_none() && !f.down() && f.stun <= 0.0 && !busy && f.act.mv != Mv::Leap;
                if b.until <= HOP && b.until > PERCHED + 0.1 && able {
                    let hop = b.until - PERCHED;
                    let wall = -dir * LIMIT;
                    f.next.clear();
                    f.begin(Mv::Cling, hop);
                    f.act.hold = true;
                    f.flight = Some(Flight {
                        t: 0.0,
                        dur: hop,
                        x0: f.x,
                        y0: 0.0,
                        vx: (wall - f.x) / hop,
                        vy: PERCH / hop + 0.5 * GRAVITY * hop,
                        flips: 0.0,
                        how: How::Wall,
                        tumble: 0.0,
                        sprung: false,
                        g: GRAVITY,
                    });
                    f.vx = 0.0;
                    f.goal = wall;
                    if f.facing != dir {
                        f.facing = dir;
                        f.turn += PI;
                    }
                    continue;
                }
                if b.until <= 0.2 {
                    // (No time to get up there: over the top from the floor.)
                    self.blows[k].out = Out::Vault;
                } else {
                    continue;
                }
            }
            let (at, mut dur) = if on_wall {
                (0.012, if b.flight > 0.0 { b.flight } else { 0.5 })
            } else {
                (0.2, (0.2 + self.period * 0.75).clamp(0.45, 0.72))
            };
            if b.until > at {
                continue;
            }
            // (Down on the kick it is to come down on.)
            if let Some(t) = self.f[d].alights
                && (0.3..0.8).contains(&t)
            {
                dur = t;
            }
            if (self.f[d].flight.is_none() || on_wall) && !self.f[d].down() && self.f[d].act.mv != Mv::Leap {
                // (Off a wall it has the height to come down well clear.)
                let beyond = if on_wall { 0.46 } else { 0.34 };
                let to = (self.f[b.by].goal + dir * beyond).clamp(-LIMIT, LIMIT);
                let f = &mut self.f[d];
                f.next.clear();
                f.begin(Mv::Leap, 0.0);
                f.act.hold = true;
                f.leap(dur, to, dir * f.facing, How::Leap);
                if let Some(fl) = &mut f.flight
                    && on_wall
                {
                    fl.sprung = true;
                    fl.g = SPRUNG * GRAVITY;
                    fl.vy = 0.5 * fl.g * fl.dur - fl.y0 / fl.dur;
                }
                f.ghosting = dur * 0.8;
            }
        }
    }

    /// Where whoever strikes next is to stand, so as to be in reach as the
    /// blow lands: it comes to the other, who holds its ground.
    fn stand(&mut self) {
        let next = self
            .blows
            .iter()
            .filter(|b| !b.landed && !matches!(b.out, Out::Void | Out::Fall | Out::Slam))
            .min_by(|p, q| p.until.total_cmp(&q.until))
            .copied();
        self.sep = 1.0;
        // (Neither goes anywhere while they bow.)
        if self.f.iter().any(|f| f.act.mv == Mv::Salute) {
            return;
        }
        // (While one of them is coming down off a wall, the other stays
        // where it is: where the one in the air is coming down was chosen
        // by where the other stood.)
        if self
            .f
            .iter()
            .any(|f| f.alights.is_some_and(|t| t > 0.0) && f.flight.is_some())
        {
            return;
        }
        let Some(b) = next else { return };
        let (i, o) = (b.by, 1 - b.by);
        // Its move, begun or yet to begin.
        let (mv, sep) = if self.f[i].act.blow == Some(b.id) && self.f[i].act.strikes {
            (self.f[i].act.mv, self.f[i].act.sep)
        } else if let Some(q) = self.f[i].next.iter().find(|q| q.blow == b.id && q.strikes) {
            (q.mv, q.sep)
        } else {
            return;
        };
        self.sep = sep;
        let walks = |f: &Fighter| f.flight.is_none() && !f.down();
        if mv == Mv::Upkick {
            // The one over it comes to where its feet will be.
            if walks(&self.f[o]) {
                self.f[o].goal = (self.f[i].lands_at() + self.f[i].facing * sep).clamp(-LIMIT, LIMIT);
            }
            return;
        }
        if !walks(&self.f[i]) {
            return;
        }
        let mut there = self.f[o].at_in(b.until);
        let x = self.f[i].x;
        let dir = if (there - x).abs() > 1e-3 {
            sign(there - x)
        } else {
            self.f[i].facing
        };
        if matches!(b.out, Out::Vault | Out::Spring) {
            self.f[i].goal = (dir * (1.0 - mv.get().reach - 0.02)).clamp(-LIMIT, LIMIT);
            return;
        }
        // One to be knocked down needs room behind it to fall into, and one
        // who throws needs it behind itself.
        let free = walks(&self.f[o]) && self.f[o].vx.abs() <= 0.03;
        let room = if b.out == Out::Finish { 0.55 } else { 0.3 };
        if free && matches!(b.out, Out::Down | Out::Launch | Out::Finish) && dir * there > LIE - room {
            there = dir * (LIE - room);
            self.f[o].goal = there;
        }
        let mut here = there - dir * sep;
        if b.out == Out::Throw && -dir * here > LIE - 0.36 {
            here = -dir * (LIE - 0.36);
            if free {
                self.f[o].goal = here + dir * sep;
            }
        }
        if here.abs() > LIMIT {
            here = here.clamp(-LIMIT, LIMIT);
            if free {
                self.f[o].goal = (here + dir * sep).clamp(-LIMIT, LIMIT);
            }
        }
        self.f[i].goal = here;
    }

    /// One that dashes is gone from where it stood and, in the same moment,
    /// behind the other: it fades as its moment nears, and is back to strike.
    fn blink(&mut self, dt: f32) {
        for i in 0..2 {
            let o = 1 - i;
            let u = self.f[i].act.until;
            if !(self.f[i].act.blinks && self.f[i].act.blow.is_some() && u > 0.0) {
                let f = &mut self.f[i];
                f.shown = (f.shown + dt / 0.06).min(1.0);
                continue;
            }
            self.f[i].shown = 1.0 - smoothstep(0.06, 0.13, u) * (1.0 - smoothstep(0.18, 0.25, u));
            if self.f[i].act.blinked || u > 0.155 {
                continue;
            }
            let there = self.f[o].at_in(u);
            let x = self.f[i].x;
            let dir = if (there - x).abs() > 1e-3 {
                sign(there - x)
            } else {
                self.f[i].facing
            };
            let behind = there + dir * self.f[i].act.sep;
            let stands = self.f[o].flight.is_none() && !self.f[o].down();
            let f = &mut self.f[i];
            f.act.blinked = true;
            if !stands || behind.abs() > LIMIT - 0.02 {
                continue;
            }
            // (What is left where it was fades there.)
            if f.ghosts.len() >= GHOSTS {
                f.ghosts.remove(0);
            }
            f.ghosts.push(Ghost { j: f.j, age: 0.0 });
            f.x = behind;
            f.goal = behind;
            f.vx = 0.0;
            f.facing = -dir;
            f.turn = 0.0;
            for (k, foot) in f.feet.iter_mut().enumerate() {
                *foot = Foot::standing(f.x + f.stance[k] * f.facing);
            }
            f.trail.clear();
        }
    }

    /// Where the limb fighter `i` strikes with is to be, and how far it is
    /// to be put there.
    fn target(&self, i: usize, ends: &[Option<V2>; 2]) -> Option<(Limb, V2, f32)> {
        let f = &self.f[i];
        let act = &f.act;
        let b = self.blow(act.blow?)?;
        let m = act.mv.get();
        if m.limb == Limb::None || act.aim == Aim::None || b.out == Out::Void {
            return None;
        }
        let t = -act.until;
        let cocked = m.cocked() * act.squeeze;
        let w = if t <= 0.0 {
            let s = smoothstep(cocked, 0.0, t);
            s * s
        } else {
            1.0 - smoothstep(0.05, 0.17, t)
        };
        if w <= 0.001 {
            return None;
        }
        let other = &self.f[1 - i];
        let toward = sign(f.x - other.x);
        let target = if b.landed {
            b.point
        } else {
            match act.aim {
                Aim::Body(zone) => other.body(zone, toward),
                Aim::Guard => {
                    let guarding = other.act.blow == act.blow;
                    match (guarding, ends[1 - i]) {
                        (true, Some(end)) => {
                            // (A blade meets a blow anywhere along itself:
                            // where the blow comes nearest it.)
                            let at = match (other.act.mv.get().limb, ends[i]) {
                                (Limb::Prop, Some(mine)) => {
                                    let hand = other.j[HAND[1]];
                                    let by = sub(mine, hand);
                                    let along = by[0] * other.way[0] + by[1] * other.way[1];
                                    add(hand, mul(other.way, along.clamp(0.2 * BLADE, 0.92 * BLADE)))
                                }
                                _ => end,
                            };
                            add(at, [toward * 0.022, 0.0])
                        }
                        _ => add(other.body(m.zone, toward), [toward * 0.07, 0.0]),
                    }
                }
                Aim::Meet => match (ends[i], ends[1 - i]) {
                    (Some(mine), Some(theirs)) if other.act.blow == act.blow => lerp(mine, theirs, 0.5),
                    _ => add(other.body(m.zone, toward), [toward * 0.09, 0.0]),
                },
                Aim::Point(p) => p,
                Aim::None => return None,
            }
        };
        Some((m.limb, target, w))
    }

    /// A blow lands.
    fn land(&mut self, k: usize) {
        let b = self.blows[k];
        let (a, d) = (b.by, 1 - b.by);
        let m = b.mv.get();
        let dir = if (self.f[d].x - self.f[a].x).abs() > 1e-3 {
            sign(self.f[d].x - self.f[a].x)
        } else {
            self.f[a].facing
        };
        let mut out = b.out;
        // Whoever was to strike has to have struck, and to have reached
        // what it struck at.
        let struck = self.f[a].act.blow == Some(b.id);
        if !struck && !matches!(out, Out::Fall | Out::Slam | Out::Void) {
            #[cfg(test)]
            if std::env::var("BUTTERCANDY_WHY").is_ok() {
                let f = &self.f[a];
                eprintln!(
                    "{:.2} {:?} {:?} by {a} was not struck: it was in {:?} at {:.2}, stun {:.2}, down {}, flight {}, queued {}",
                    self.clock,
                    b.mv,
                    b.out,
                    f.act.mv,
                    -f.act.until,
                    f.stun,
                    f.down(),
                    f.flight.is_some(),
                    f.next.len()
                );
            }
            out = Out::Void;
        }
        let blast = self.orbs.iter().any(|o| o.blow == b.id);
        if struck
            && !blast
            && !matches!(
                out,
                Out::Fall | Out::Slam | Out::Void | Out::Vault | Out::Spring | Out::Form
            )
        {
            let ends = [self.f[0].end(), self.f[1].end()];
            // (A knee is not put on its mark, and a guard is a wide one.)
            let slack = if matches!(m.limb, Limb::Knee(_)) {
                1.6
            } else if out == Out::Block {
                1.25
            } else {
                1.0
            };
            if let (Some(end), Some((_, target, _))) = (ends[a], self.target(a, &ends))
                && dist(end, target) > REACHED * slack
            {
                #[cfg(test)]
                if std::env::var("BUTTERCANDY_WHY").is_ok() {
                    eprintln!(
                        "{:.2} {:?} {:?} by {a} fell {:.3} short (end {:.2} {:.2}, mark {:.2} {:.2}, slid {:.2}, hip {:.2} {:.2}, until {:.3}, squeeze {:.2}, facing {}, jolt {:.2}): x {:.2} {:.2}, goal {:.2} {:.2}, sep {:.2}, vx {:.2} {:.2}, the other in {:?} for it {}",
                        self.clock,
                        b.mv,
                        b.out,
                        dist(end, target),
                        end[0],
                        end[1],
                        target[0],
                        target[1],
                        self.f[a].slid,
                        self.f[a].j[HIP][0],
                        self.f[a].j[HIP][1],
                        self.f[a].act.until,
                        self.f[a].act.squeeze,
                        self.f[a].facing,
                        self.f[a].jolt,
                        self.f[0].x,
                        self.f[1].x,
                        self.f[0].goal,
                        self.f[1].goal,
                        self.f[a].act.sep,
                        self.f[0].vx,
                        self.f[1].vx,
                        self.f[d].act.mv,
                        self.f[d].act.blow == Some(b.id)
                    );
                }
                out = Out::Void;
            }
        }
        // One comes down on the floor only if it does.
        if out == Out::Fall {
            let f = &self.f[d];
            let coming =
                matches!(f.flight, Some(fl) if matches!(fl.how, How::Thrown { lie: true }) && fl.dur - fl.t < 0.07);
            // (Or down on its feet.)
            let alit = matches!(f.flight, Some(fl) if fl.how == How::Leap && fl.dur - fl.t < 0.07)
                || (f.act.mv == Mv::Land && f.act.age < 0.09);
            if !coming && !alit && f.touched > 0.09 {
                out = Out::Void;
            }
        }
        // What does not happen leaves the other as it was.
        if out == Out::Void && matches!(b.out, Out::Launch | Out::Down | Out::Spike | Out::Throw | Out::Finish) {
            let f = &mut self.f[d];
            if f.flight.is_none() {
                f.floored = None;
                f.aloft = None;
                f.strikes_from = f.strikes_from.min(0.25);
                f.struck_from = f.struck_from.min(0.1);
            }
        }
        let orb = self.orbs.iter().position(|o| o.blow == b.id && o.by == a);
        let mut point = match out {
            Out::Fall => [self.f[d].x, FLOOR],
            Out::Slam => [0.5 * (self.f[0].x + self.f[1].x), FLOOR],
            _ => match orb {
                Some(o) => self.orbs[o].at,
                None => self.f[a].end().unwrap_or(self.f[a].j[HAND[0]]),
            },
        };
        // What it does. (And for how long it is held: see `HOLD`.)
        let heavy = m.weight == Weight::Heavy;
        let hold = HOLD[m.weight as usize];
        match out {
            Out::Block => {
                let f = &mut self.f[d];
                f.shove(dir * if heavy { 0.75 } else { 0.4 });
                f.rock.v -= if heavy { 2.6 } else { 1.4 };
                f.jolt = hold * MET;
                self.f[a].jolt = hold * MET;
            }
            Out::Clash => {
                for (i, s) in [(a, -1.0), (d, 1.0)] {
                    let f = &mut self.f[i];
                    f.shove(dir * s * 0.55);
                    f.rock.v -= 1.6;
                    f.jolt = hold.max(HOLD[1]);
                }
                // Two blasts that meet are both spent.
                if let Some(o) = self.orbs.iter().position(|o| o.blow == b.id && o.by == d) {
                    point = lerp(point, self.orbs[o].at, 0.5);
                }
            }
            Out::Hit | Out::Heavy => {
                let lands = out == Out::Heavy;
                let Self { f, blows, .. } = self;
                let f = &mut f[d];
                if !f.down() && f.flight.is_none() {
                    let mv = match (lands, m.zone) {
                        (true, _) => Mv::Stagger,
                        (false, Zone::High) => Mv::HitHigh,
                        (false, Zone::Mid) => Mv::HitMid,
                        (false, _) => Mv::HitLow,
                    };
                    // (Struck from behind, it is spun round.)
                    if f.facing == dir {
                        f.facing = -dir;
                        f.turn += PI;
                    }
                    // (It still does what it has time left to do.)
                    let keep = if lands { 0.5 } else { 0.24 };
                    f.next
                        .retain(|q| blows.iter().any(|b| b.id == q.blow && b.until > keep));
                    f.begin(mv, 0.0);
                    f.goal = f.x;
                    f.shove(dir * if lands { 2.2 } else { 0.85 });
                    f.stun = if lands { 0.42 } else { 0.2 };
                    f.pop = POP;
                    f.jolt = if lands { HOLD[2] } else { hold } - POP;
                    f.lit = 0.0;
                }
                self.f[a].jolt = if lands { HOLD[2] } else { hold };
            }
            Out::Launch => {
                let flight = if b.flight > 0.0 { b.flight } else { 0.72 };
                let f = &mut self.f[d];
                // (Back a little, if there is room behind it.)
                let drift = (LIE - 0.1 - dir * f.x).clamp(0.0, 0.16);
                f.thrown(dir * drift / flight, 0.5 * GRAVITY * flight, false);
                f.stun = flight + 0.12;
                f.lit = 0.0;
                f.ghosting = flight * 0.6;
                self.f[a].jolt = hold;
            }
            Out::Down | Out::Spike => {
                let flight = if b.flight > 0.0 { b.flight } else { 0.4 };
                let f = &mut self.f[d];
                let y = f.y;
                // As far back as there is room to lie.
                let back = (LIE - dir * f.x).clamp(0.0, 0.3);
                f.thrown(dir * back / flight, 0.0, true);
                if let Some(fl) = &mut f.flight {
                    fl.dur = flight;
                    fl.vy = 0.5 * GRAVITY * flight - y / flight;
                }
                f.stun = flight + if f.quick { 0.28 } else { 0.7 };
                f.lit = 0.0;
                self.f[a].jolt = hold;
            }
            Out::Throw => {
                let flight = if b.flight > 0.0 { b.flight } else { 0.5 };
                let to = (self.f[a].x - dir * 0.36).clamp(-LIE, LIE);
                let f = &mut self.f[d];
                let vx = (to - f.x) / flight;
                f.thrown(vx, 0.5 * GRAVITY * flight, true);
                // (It turns over as it goes, to come down with its feet
                // toward the one who threw it.)
                f.facing = -f.facing;
                f.turn += PI;
                f.stun = flight + if f.quick { 0.28 } else { 0.7 };
                f.ghosting = flight;
            }
            Out::Fall => {
                let f = &mut self.f[d];
                f.lit = 0.0;
            }
            Out::Finish => {
                let f = &mut self.f[d];
                // (Struck from behind, it is spun round.)
                if f.facing == dir {
                    f.facing = -dir;
                    f.turn += PI;
                }
                // The length of the room, if there is that much behind it.
                let back = (LIE - dir * f.x).clamp(0.2, 1.0);
                f.thrown(dir * back / FLOWN, 0.5 * GRAVITY * FLOWN, true);
                if let Some(fl) = &mut f.flight {
                    fl.tumble = 1.0;
                }
                f.stun = FLOWN + 0.7;
                f.lit = 0.0;
                f.ghosting = FLOWN;
                self.slow = SLOW;
            }
            // (A form is held too, for as long as a light blow.)
            Out::Form => self.f[a].jolt = HOLD[0],
            Out::Slam | Out::Vault | Out::Spring | Out::Void => {}
        }
        if let Some(o) = orb {
            self.orbs.remove(o);
            if out == Out::Clash
                && let Some(o) = self.orbs.iter().position(|o| o.blow == b.id)
            {
                self.orbs.remove(o);
            }
        }
        let b = &mut self.blows[k];
        b.out = out;
        b.landed = true;
        b.point = point;
        b.way = [dir, 0.0];
    }

    /// Light a blow that has landed and been heard, in the color of the
    /// drum it landed on.
    fn show(&mut self, k: usize, voice: usize) {
        let b = self.blows[k];
        if b.shown[voice] || b.out == Out::Void {
            return;
        }
        self.blows[k].shown[voice] = true;
        #[cfg(test)]
        {
            self.lights[voice] += 1;
        }
        let big = matches!(
            b.out,
            Out::Heavy | Out::Launch | Out::Down | Out::Spike | Out::Slam | Out::Fall | Out::Finish
        );
        let hit = b.hit.clamp(0.3, 1.0);
        if voice == 0 {
            match b.out {
                Out::Slam => {
                    for x in [self.f[0].x, self.f[1].x] {
                        self.light(SLAM, [x, FLOOR], 1.0, 0.0, 0.0);
                    }
                    self.light(RING, b.point, 0.9, 0.0, 0.0);
                }
                Out::Fall => {
                    self.light(SLAM, b.point, 0.7 * hit, 0.0, 0.0);
                    self.light(RING, add(b.point, [0.0, 0.03]), 0.4 * hit, 0.0, 0.0);
                }
                Out::Finish => {
                    self.light(BURST, b.point, 0.9 * hit, 0.0, 0.0);
                    self.light(RING, b.point, 0.62 * hit, 0.0, 0.0);
                }
                _ => {
                    let cast = b.mv == Mv::Cast;
                    let size = hit * if big { 0.62 } else { 0.36 } * if cast { 1.25 } else { 1.0 };
                    let way = b.way[1].atan2(b.way[0]);
                    self.light(if cast { BURST } else { IMPACT }, b.point, size, way, 0.0);
                }
            }
        } else {
            // A crack across the blow.
            let tilt = (self.rng.f() - 0.5) * 0.9;
            let angle = PI / 2.0 + tilt * b.way[0];
            self.light(CRACK, b.point, hit * if big { 0.7 } else { 0.5 }, angle, 1.0);
        }
    }

    /// A hit that nothing was thrown for: a blow at once, if one of them is
    /// free to throw it and the other there to take it.
    fn at_once(&mut self, voice: usize, hit: f32) {
        // (Nor is anything answered out of a bow, or straight after one.)
        let bows = self.salute.is_some() || self.clock - self.bowed < BREATH as f64;
        if self.drop.is_some() || bows || self.expected {
            return;
        }
        // (Two from one of them, then two from the other.)
        self.snapped += 1;
        let turn = (self.snapped / 2) % 2;
        let (mut a, mut d) = if voice == 0 {
            (self.lead, 1 - self.lead)
        } else {
            (1 - self.lead, self.lead)
        };
        if turn == 1 {
            (a, d) = (d, a);
        }
        let ready = |f: &Fighter| f.idle() && f.stun <= 0.0 && f.next.is_empty() && f.strikes_from <= 0.12;
        if !ready(&self.f[a]) {
            (a, d) = (d, a);
        }
        let near = (self.f[a].x - self.f[d].x).abs() < 0.62;
        if !ready(&self.f[a]) || self.f[d].down() || self.f[d].flight.is_some() || !near {
            return;
        }
        let c = Cue {
            voice,
            until: 0.04,
            beat: self.beats + (0.04 / self.period) as f64,
            sounds: None,
            at: None,
            hit,
            chance: 1.0,
            pitch: 0.0,
            paired: false,
        };
        let mv = match (self.f[a].armed, (self.snapped + voice) % 2) {
            (true, _) => Mv::Thrust,
            (false, 0) => Mv::Jab,
            _ => Mv::Backfist,
        };
        // Met by a guard, two times in three.
        let free = ready(&self.f[d]) && !self.snapped.is_multiple_of(3);
        self.send_as(a, mv, if free { Out::Block } else { Out::Hit }, voice, &c);
        let n = self.blows.len() - 1;
        self.blows[n].heard[voice] = true;
    }

    /// What was heard this frame: the blows it lights, and what answers
    /// the rest.
    fn hear(&mut self, h: Heard) {
        match h.voice {
            0 | 1 => {
                let v = h.voice;
                if v == 0 {
                    let gap = self.since_kick - h.age;
                    if (0.2..1.5).contains(&gap) {
                        if (gap - self.kick_gap).abs() < 0.1 * self.kick_gap {
                            self.kick_gap = mix(self.kick_gap, gap, 0.3);
                            self.steady += 1;
                        } else {
                            self.kick_gap = gap;
                            self.steady = 0;
                        }
                    } else if gap >= 1.5 {
                        self.steady = 0;
                    }
                    let apart = gap;
                    // (What was thrown for the kicks to come, counting from
                    // the one before, now counts from this one.)
                    // (A roll's landing from farther off than a blow: it is
                    // on a kick that the two are to come down, and nothing
                    // of theirs is aimed by it.)
                    let (last, gap) = (self.clock - h.age as f64, self.kick_gap as f64);
                    for b in self.blows.iter_mut().filter(|b| !b.landed) {
                        if let Some(at) = b.at {
                            let nearest = last + ((at - last) / gap).round().max(1.0) * gap;
                            let reach = if b.out == Out::Slam { 0.3 * gap } else { 0.06 };
                            if (nearest - at).abs() < reach {
                                b.at = Some(nearest);
                                if self.metro == at {
                                    self.metro = nearest;
                                }
                            }
                        }
                    }
                    // Kicks that come each soon after the one before run, and
                    // a run that begins out of a silence of them is the
                    // drums coming in: one kick alone is not. Where that was
                    // not seen coming, the two gather themselves on the
                    // first kick, as for a jump; the second knocks the room
                    // over, and they come down on the kick that is to come
                    // as long again after it, or on the one after.
                    self.since_kick = h.age;
                    self.kicks += 1;
                    self.run = if (0.2..1.5).contains(&apart) { self.run + 1 } else { 1 };
                    let began = if self.run == 1 { h.age } else { apart + h.age };
                    let quiet = self.since_run - began;
                    if self.run >= 2 {
                        self.since_run = h.age;
                    }
                    // (Not what is heard as the music itself begins, which
                    // the analyzer has nothing yet to tell a kick from.)
                    let entry = quiet > 5.5 * self.period
                        && quiet < 60.0
                        && self.idle < 0.5
                        && self.drop.is_none()
                        && self.clock - self.rolled >= AGAIN;
                    // (While the two bow, the room stays as it is and they
                    // as they are. The phrases to come are counted from the
                    // kick the drums came in on all the same, and the style
                    // is kept for the first of them.)
                    if entry && self.run == 2 && self.salute.is_some() {
                        let at = self.clock - (h.age + apart) as f64;
                        self.lined = Some((at, None));
                        self.rooted = true;
                        self.styled = at + (PHRASE + 1.0) * self.period as f64;
                    }
                    let unseen = entry && self.now.is_none() && self.salute.is_none();
                    // (Unless they are at blows over another drum.)
                    let fighting = self
                        .blows
                        .iter()
                        .any(|b| !b.landed && !matches!(b.out, Out::Void | Out::Form));
                    if unseen && self.run == 1 && !fighting {
                        self.gather(0.07);
                        self.braced = true;
                    }
                    if unseen && self.run == 2 {
                        let until = if 2.0 * apart <= 1.2 { 2.0 * apart } else { apart } - h.age;
                        for x in [self.f[0].x, self.f[1].x] {
                            self.light(RING, [x, FLOOR + 0.02], 0.5 * h.hit, 0.0, 0.0);
                        }
                        self.start_roll(until, None, until.min(1.1), true);
                        // (The phrases to come are counted from the kick the
                        // drums came in on, not from where they come down.)
                        self.lined = Some((self.clock - (h.age + apart) as f64, None));
                        return;
                    }
                }
                // The blow nearest it in time, of those for this drum.
                let best = (0..self.blows.len())
                    .filter(|&k| {
                        let b = &self.blows[k];
                        (b.voice == v || b.also)
                            && !b.heard[v]
                            && b.out != Out::Void
                            && (-b.until - h.age).abs() < SLACK
                    })
                    .min_by(|&p, &q| {
                        (-self.blows[p].until - h.age)
                            .abs()
                            .total_cmp(&(-self.blows[q].until - h.age).abs())
                    });
                match best {
                    Some(k) => {
                        self.blows[k].heard[v] = true;
                        self.blows[k].hit = self.blows[k].hit.max(h.hit);
                        if self.blows[k].landed {
                            self.show(k, v);
                        }
                    }
                    None => self.at_once(v, h.hit),
                }
            }
            2 => {
                if let Some(k) = self
                    .flicks
                    .iter_mut()
                    .filter(|k| !k.heard && (-k.until - h.age).abs() < SLACK)
                    .min_by(|p, q| (-p.until - h.age).abs().total_cmp(&(-q.until - h.age).abs()))
                {
                    k.heard = true;
                    k.hit = k.hit.max(h.hit);
                }
            }
            _ => {
                let near = self
                    .motes
                    .iter_mut()
                    .filter(|m| !m.heard && (-m.until - h.age).abs() < SLACK)
                    .min_by(|p, q| (-p.until - h.age).abs().total_cmp(&(-q.until - h.age).abs()));
                match near {
                    Some(m) => {
                        m.heard = true;
                        m.hit = m.hit.max(h.hit);
                    }
                    None => self.ring(h.hit),
                }
            }
        }
    }

    /// The cube at the back sounds a note.
    fn ring(&mut self, hit: f32) {
        self.plucked = 0.0;
        self.pluck = hit.clamp(0.25, 1.0);
        self.heart_to += PI / 4.0;
    }

    fn advance(&mut self, a: &Analysis, dt: f32) {
        let period = self.period as f64;
        let first = a.grid.first() as f64;
        let bars = (self.beats - first) / 4.0;
        self.bars = bars;
        let (lost, barless, begins) = if self.by_hold {
            let lost = !a.grid.in_step();
            (lost, lost || !a.grid.bars_known(), a.grid.bars_moved() as usize)
        } else {
            let lost = a.grid.lock < 0.6;
            (lost, lost, a.grid.first())
        };
        if begins != self.first || barless {
            self.first = begins;
            self.barred = 0.0;
        } else {
            self.barred += dt as f64 / period;
        }
        self.locked = if lost { 0.0 } else { self.locked + dt as f64 / period };

        // A new bar: the lead changes hands every other one. A new phrase
        // of eight, where the room has not rolled for one: another style.
        let bar = bars.floor() as i64;
        if bar != self.bar {
            self.bar = bar;
            let able = |f: &Fighter| !f.down() && f.flight.is_none();
            if bar.rem_euclid(2) == 0 && able(&self.f[0]) && able(&self.f[1]) && self.drop.is_none() {
                self.lead = 1 - self.lead;
                self.step = usize::MAX;
            }
            let phrase = bar.div_euclid(8);
            if phrase != self.phrase {
                self.phrase = phrase;
                if self.clock >= self.styled {
                    self.restyle();
                }
            }
        }
        // (A blade is taken up by one who stands ready, or is coming down
        // from over a roll, to land with it.)
        let armed = self.style == Style::Blades && self.idle < 0.5;
        // (And is put away to bow, by one with no blow in hand, and not
        // taken up again until the bow is made.)
        let bows = self.salute.is_some();
        for f in &mut self.f {
            let armed = armed && !(bows && (f.idle() || !f.armed));
            let over = f.act.mv == Mv::Leap && matches!(f.flight, Some(fl) if fl.t > 0.66 * fl.dur);
            if f.armed != armed && (f.idle() || !armed || over) {
                f.armed = armed;
                if f.idle() {
                    f.rest();
                }
            }
        }

        self.consider_roll();

        // Plan for what is newly known to be coming. A snare waits a moment
        // for the kick that may sound with it, and has a blow of its own if
        // none does. A guessed one that a kick is foreseen with waits for as
        // long as that kick can still be told of.
        for k in 0..self.held.len() {
            let h = self.held[k];
            self.held[k].until = self.aim(h.beat, h.sounds);
        }
        let mut cues = std::mem::take(&mut self.cues);
        cues.sort_by(|p, q| p.until.total_cmp(&q.until));
        for c in cues.drain(..) {
            self.plan(c);
        }
        self.cues = cues;
        let wait = if self.now.is_some() { 0.9 } else { 1.38 * self.period };
        let last = (GUESS[0] - TOLD_WITHIN) as f32 * self.period - SLACK - dt;
        let mut k = 0;
        while k < self.held.len() {
            let h = self.held[k];
            if h.until <= if h.paired { last.min(wait) } else { wait } {
                let c = self.held.remove(k);
                if c.until >= 0.035 {
                    self.snare(c);
                }
            } else {
                k += 1;
            }
        }

        // Everything planned is aimed again: the grid's clock is nudged as
        // it goes, and the score's hits are when they are.
        for k in 0..self.blows.len() {
            let b = self.blows[k];
            self.blows[k].until = match b.at {
                _ if b.landed => b.until - dt,
                Some(at) => (at - self.clock) as f32,
                None => self.aim(b.beat, b.sounds),
            };
        }
        for k in 0..self.flicks.len() {
            let f = self.flicks[k];
            self.flicks[k].until = if f.until <= 0.0 {
                f.until - dt
            } else {
                self.aim(f.beat, f.sounds)
            };
        }
        for k in 0..self.motes.len() {
            let m = self.motes[k];
            self.motes[k].until = if m.until <= 0.0 {
                m.until - dt
            } else {
                self.aim(m.beat, m.sounds)
            };
        }

        // One on its way to the floor comes down as its kick sounds.
        for k in 0..self.blows.len() {
            let b = self.blows[k];
            if b.out == Out::Fall && !b.landed && b.until > 0.03 {
                let f = &mut self.f[1 - b.by];
                if matches!(f.flight, Some(fl) if matches!(fl.how, How::Thrown { lie: true }))
                    && f.lands_in().is_some_and(|t| (t - b.until).abs() > 0.004)
                {
                    f.retime(b.until);
                }
            }
        }

        self.roll(dt);
        self.salute(dt);
        self.begin_queued();
        self.stand();
        self.blink(dt);

        // After a finishing blow the two of them move slowly for a moment,
        // and come back up to the room's time; sooner, if there is a blow
        // to be thrown.
        let due = |b: &Blow| !b.landed && !matches!(b.out, Out::Form | Out::Void) && b.until < 0.7;
        if self.slow > QUICKEN && (self.drop.is_some() || self.blows.iter().any(due)) {
            self.slow = QUICKEN;
        }
        let own = dt * mix(1.0, SLOWED, smoothstep(0.0, QUICKEN, self.slow));
        self.slow = (self.slow - dt).max(0.0);

        // The fighters: their moves' clocks, where they stand, their poses.
        let phase = (self.beats.rem_euclid(1.0)) as f32;
        let live = 1.0 - smoothstep(0.3, 0.8, self.idle);
        // (Nobody bounces through a bow: the two let go of it as they begin
        // one, and it comes back by degrees once they are in their guards
        // again. So neither the bow nor the guard after it begins with a
        // start.)
        self.bounces = if self.salute.is_some_and(|s| s.left.is_some()) {
            (self.bounces - dt / 0.15).max(0.0)
        } else {
            (self.bounces + dt / 0.3).min(1.0)
        };
        let bounce =
            (0.5 - 0.5 * (TAU * phase).cos()) * live * (1.0 - smoothstep(0.0, QUICKEN, self.slow)) * self.bounces;
        // (Where feet and backs meet the floor and the walls, a little dust:
        // scenery, in no voice's color.)
        let mut dust: Vec<(V2, f32)> = Vec::new();
        for i in 0..2 {
            let Self { f, blows, flicks, .. } = self;
            let f = &mut f[i];
            f.tick(own, dt, blows);
            // One up on a wall stays there until it springs off; if what
            // it went up there for never comes, it drops.
            if let Some(fl) = f.flight
                && fl.how == How::Wall
            {
                if fl.t >= fl.dur && fl.t - own < fl.dur {
                    dust.push(([sign(f.x) * WALL, FLOOR + STAND + f.y - 0.1], 0.8));
                }
                if fl.t >= fl.dur + 0.4 {
                    let x = f.x;
                    f.begin(Mv::Leap, 0.0);
                    f.act.hold = true;
                    f.leap(0.3, x, 0.0, How::Leap);
                }
            } else if let Some(fl) = f.flight
                && fl.t >= fl.dur
            {
                f.flight = None;
                f.y = 0.0;
                // (Its feet come down where its pose has them, and go
                // from there to where it stands.)
                for (k, foot) in f.feet.iter_mut().enumerate() {
                    let reach = LEG_REACH * 0.9;
                    *foot = Foot::standing(f.j[ANKLE[k]][0].clamp(f.x - reach, f.x + reach));
                }
                f.goal = f.x.clamp(-LIMIT, LIMIT);
                dust.push((
                    [f.x, FLOOR],
                    if matches!(fl.how, How::Thrown { lie: true }) {
                        1.0
                    } else {
                        0.6
                    },
                ));
                match fl.how {
                    How::Leap => {
                        f.begin(Mv::Land, 0.03);
                    }
                    How::Strike | How::Wall => {}
                    How::Thrown { lie: true } => {
                        f.begin(Mv::Lie, 0.0);
                        f.act.hold = true;
                        // (As long as it takes, if it has a kick to get
                        // up with.)
                        f.lying = if f.next.iter().any(|q| q.mv == Mv::Upkick) {
                            5.0
                        } else if f.quick {
                            0.05
                        } else {
                            0.34
                        };
                        f.touched = 0.0;
                    }
                    How::Thrown { lie: false } => {
                        f.begin(Mv::Land, 0.03);
                        f.stun = f.stun.min(0.12);
                    }
                }
            }
            // A move ends.
            let m = f.act.mv.get();
            if !f.act.hold && -f.act.until > m.rest() + 0.012 && !f.idle() && f.flight.is_none() {
                f.rest();
            }
            let mut flick = [0.0; 2];
            for k in flicks.iter().filter(|k| k.who == i) {
                let t = -k.until;
                let s = smoothstep(-0.09, 0.0, t) * (1.0 - smoothstep(0.01, 0.13, t));
                flick[k.hand] += s * s;
            }
            f.posed(own, bounce, flick);
        }
        for (at, size) in dust {
            self.light(DUST, at, size, 0.0, -1.0);
        }
        // They face each other, and do not stand in each other.
        let gap = self.f[1].x - self.f[0].x;
        for i in 0..2 {
            let other = self.f[1 - i].x;
            let f = &mut self.f[i];
            let want = if (other - f.x).abs() > 0.02 {
                sign(other - f.x)
            } else {
                f.facing
            };
            // (Whatever it is doing on its feet, but for a blow that is all
            // but landed, or a turn of its move's own.)
            let lands = f.act.blow.is_some() && f.act.until < 0.12 && f.act.until > -0.2;
            let stands =
                f.flight.is_none() && !f.down() && !lands && f.act.mv.get().air.is_none() && f.pose.0[YAW].cos() > 0.3;
            let free = f.idle() || (f.flight.is_some() && f.act.mv == Mv::Leap) || f.act.mv == Mv::Land || stands;
            if want != f.facing && free {
                f.facing = want;
                f.turn += PI;
            }
        }
        let grounded = self.f[0].flight.is_none() && self.f[1].flight.is_none();
        let apart = APART.min(self.sep - 0.01);
        if grounded && gap.abs() < apart && !self.f[0].down() && !self.f[1].down() {
            let push = 0.5 * (apart - gap.abs()) * if gap >= 0.0 { 1.0 } else { -1.0 };
            let (mut a, mut b) = (self.f[0].x - push, self.f[1].x + push);
            // (One against a wall stays, and the other gives all of it.)
            let over = a - a.clamp(-LIMIT, LIMIT) + b - b.clamp(-LIMIT, LIMIT);
            a = (a - over).clamp(-LIMIT, LIMIT);
            b = (b - over).clamp(-LIMIT, LIMIT);
            for (f, x) in self.f.iter_mut().zip([a, b]) {
                f.goal += x - f.x;
                f.x = x;
            }
        }
        // Between blows they keep their distance. (To bow, they are put in
        // their places by the bow.)
        if grounded
            && self.f[0].idle()
            && self.f[1].idle()
            && self.f[0].next.is_empty()
            && self.f[1].next.is_empty()
            && self.salute.is_none()
        {
            // (With blades, at their points' length.)
            let neutral = if self.quiet() {
                FORMS
            } else if self.f[0].armed && self.f[1].armed {
                NEUTRAL + 0.14
            } else {
                NEUTRAL
            };
            let mid = (0.5 * (self.f[0].x + self.f[1].x)).clamp(-LIMIT + neutral / 2.0, LIMIT - neutral / 2.0);
            let s = if gap >= 0.0 { 1.0 } else { -1.0 };
            self.f[0].goal = mid - s * neutral / 2.0;
            self.f[1].goal = mid + s * neutral / 2.0;
        }
        for f in &mut self.f {
            f.step(own);
            f.solve();
        }
        // The limbs that strike are put on what they strike. One that would
        // come up short of the other (who has been knocked back since, or
        // is leaning away) slides in after its blow over its last moments,
        // as far as it lacks.
        let ends = [self.f[0].end(), self.f[1].end()];
        for i in 0..2 {
            let Some((limb, target, w)) = self.target(i, &ends) else {
                self.f[i].slid = 0.0;
                continue;
            };
            let landed = self.f[i].act.blow.and_then(|id| self.blow(id)).is_none_or(|b| b.landed);
            let f = &mut self.f[i];
            let slides = f.act.strikes
                && !matches!(f.act.aim, Aim::Point(_) | Aim::None)
                && f.act.mv != Mv::Upkick
                && f.act.mv.get().air.is_none()
                && f.flight.is_none()
                && !f.down();
            let until = f.act.until.max(0.0);
            if slides && !landed && until < SLIDE_IN {
                // (How much farther off its mark is than its move reaches
                // with the hips gone in as planned.)
                let m = f.act.mv.get();
                let more = (f.act.sep - m.reach - 0.03).clamp(0.0, 0.1);
                let short = (target[0] - f.x) * f.facing - m.reach - more;
                let by = short.clamp(0.0, SLID - f.slid) * (own / (until + own).max(1e-4)).min(1.0);
                // (No nearer a wall than it may stand.)
                let by = (f.x + by * f.facing).clamp(-LIMIT, LIMIT) - f.x;
                if by.abs() > 5e-4 {
                    f.x += by;
                    f.goal = (f.goal + by).clamp(-LIMIT, LIMIT);
                    for foot in &mut f.feet {
                        foot.at += by;
                        foot.from += by;
                        foot.to += by;
                    }
                    f.slid += by.abs();
                    f.solve();
                }
            }
            f.strike(limb, target, w);
        }
        for f in &mut self.f {
            f.let_go(own);
        }

        // The blasts: gathered at the hands, then on their way.
        for k in 0..self.orbs.len() {
            let o = self.orbs[k];
            let Some(b) = self.blow(o.blow).copied() else {
                self.orbs[k].age = -1.0;
                continue;
            };
            let f = &self.f[o.by];
            let hands = lerp(f.j[HAND[0]], f.j[HAND[1]], 0.5);
            let other = &self.f[1 - o.by];
            let toward = sign(f.x - other.x);
            let o = &mut self.orbs[k];
            o.age += dt;
            if b.until > b.travel && !o.loosed {
                o.at = add(hands, [-toward * 0.03, 0.0]);
                o.from = o.at;
                o.size = smoothstep(0.0, 0.3, o.age) * 0.05;
                o.along = 0.0;
            } else {
                o.loosed = true;
                let to = match b.out {
                    Out::Clash => [0.5 * (f.x + other.x), o.from[1]],
                    Out::Block => add(other.body(Zone::Mid, toward), [toward * 0.09, 0.0]),
                    _ => other.body(Zone::Mid, toward),
                };
                let u = 1.0 - (b.until / b.travel.max(0.05)).clamp(0.0, 1.0);
                o.at = lerp(o.from, to, u);
                o.way = [-toward, 0.0];
                o.along = u;
                o.size = 0.05;
            }
        }
        self.orbs.retain(|o| o.age >= 0.0);
        for f in &mut self.f {
            let charging = f.act.mv == Mv::Cast && f.act.until > 0.0 || f.act.mv == Mv::Gather;
            let to = if charging { 1.0 } else { 0.0 };
            f.aura += (to - f.aura) * (1.0 - (-dt / if charging { 0.12 } else { 0.2 }).exp());
        }

        // The blows that land this frame; then what was heard.
        for k in 0..self.blows.len() {
            if !self.blows[k].landed && self.blows[k].until <= 0.0 {
                self.land(k);
                #[cfg(test)]
                {
                    let b = self.blows[k];
                    self.landed.push(Landed {
                        at: self.clock,
                        by: b.by,
                        mv: b.mv,
                        voice: b.voice,
                        also: b.also,
                        out: match b.out {
                            Out::Block => "block",
                            Out::Clash => "clash",
                            Out::Hit => "hit",
                            Out::Heavy => "heavy",
                            Out::Launch => "launch",
                            Out::Down => "down",
                            Out::Throw => "throw",
                            Out::Spike => "spike",
                            Out::Vault => "vault",
                            Out::Spring => "spring",
                            Out::Finish => "finish",
                            Out::Fall => "fall",
                            Out::Slam => "slam",
                            Out::Form => "form",
                            Out::Void => "void",
                        },
                    });
                }
                #[cfg(test)]
                if std::env::var("BUTTERCANDY_WHY").is_ok() {
                    let b = self.blows[k];
                    eprintln!(
                        "{:.2} landed {:?} {:?} by {} voice {} also {} heard {:?} x {:.2} {:.2} {:?}",
                        self.clock, b.mv, b.out, b.by, b.voice, b.also, b.heard, self.f[0].x, self.f[1].x, self.style
                    );
                }
                for v in 0..2 {
                    if self.blows[k].heard[v] {
                        self.show(k, v);
                    }
                }
            }
        }
        let heard = std::mem::take(&mut self.heard);
        for &h in &heard {
            self.hear(h);
        }
        self.heard = heard;
        self.since_kick = (self.since_kick + dt).min(100.0);
        self.since_run = (self.since_run + dt).min(100.0);
        self.since_form = (self.since_form + dt).min(100.0);
        self.blows.retain(|b| b.until > -1.5);

        // The flicks: a spark at the hand of one that was heard.
        for k in 0..self.flicks.len() {
            let fl = self.flicks[k];
            if fl.until <= 0.0 && !fl.done && fl.heard {
                self.flicks[k].done = true;
                let f = &self.f[fl.who];
                let at = if f.armed && fl.hand == 1 {
                    add(f.j[HAND[1]], mul(f.way, BLADE))
                } else {
                    f.j[HAND[fl.hand]]
                };
                self.light(SPARKS, at, 0.5 + 0.5 * fl.hit, 0.0, 2.0);
            }
        }
        self.flicks.retain(|k| k.until > -0.2);
        // The motes: a note from the cube at the back for one that was heard.
        let mut rang = None;
        for m in &mut self.motes {
            if m.until <= 0.0 && m.heard && m.lead > 0.0 {
                m.lead = 0.0;
                rang = Some(m.hit);
            }
        }
        if let Some(hit) = rang {
            self.ring(hit);
            // The form made to that note shows it: a small ring of the
            // tune's color where the limb stopped.
            if let Some(k) = self
                .blows
                .iter()
                .position(|b| b.out == Out::Form && b.landed && !b.shown[0] && b.until > -0.15)
            {
                self.blows[k].shown[0] = true;
                let at = self.blows[k].point;
                self.light(RING, at, 0.16 + 0.1 * hit.clamp(0.0, 1.0), 0.0, 4.0);
            }
        }
        self.motes.retain(|m| m.until > -SLACK - 0.02 && m.lead > 0.0);

        // The cube at the back rides the tune.
        let to = if a.melody > 0.08 {
            Some(mix(-0.34, 0.4, a.pitch.clamp(0.0, 1.0)))
        } else {
            None
        };
        match to {
            Some(to) => {
                // A spring that settles in about half a second and does not
                // overshoot.
                let w = 7.0;
                let steps = (dt * 240.0).ceil().max(1.0);
                let h = dt / steps;
                for _ in 0..steps as usize {
                    let acc = w * w * (to - self.heart.x) - 2.0 * w * self.heart.v;
                    self.heart.v += acc * h;
                    self.heart.x += self.heart.v * h;
                }
            }
            None => self.heart.v *= (-dt / 0.2).exp(),
        }
        self.heart_turn += (self.heart_to - self.heart_turn) * (1.0 - (-dt / 0.16).exp());
        self.plucked = (self.plucked + dt).min(10.0);

        for f in &mut self.fx {
            f.age += dt;
        }
        self.fx.retain(|f| f.age < f.life);
        for f in &mut self.f {
            f.trimmings(own);
        }
        let _ = period;
    }

    fn pack(&mut self) {
        fn put(t: &mut [f32], i: usize, v: [f32; 4]) {
            t[i * 4..i * 4 + 4].copy_from_slice(&v);
        }
        fn grow(b: &mut [f32; 4], p: V2, by: f32) {
            b[0] = b[0].min(p[0] - by);
            b[1] = b[1].min(p[1] - by);
            b[2] = b[2].max(p[0] + by);
            b[3] = b[3].max(p[1] + by);
        }
        let t = &mut self.table;
        for (k, f) in self.f.iter().enumerate() {
            let base = k * FIGHTER;
            let mut bounds = [9.0, 9.0, -9.0, -9.0];
            for (i, j) in f.j.iter().enumerate() {
                put(t, base + i, [j[0], j[1], 0.0, 0.0]);
                grow(&mut bounds, *j, if i == HEAD { HEAD_R } else { 0.0 });
            }
            put(t, base + AT_BODY, [f.facing, f.shown, f.lit, f.aura]);
            let hand = f.j[HAND[1]];
            let mut long = BLADE * f.blade;
            if f.way[1] < -1e-3 {
                long = long.min(((hand[1] - FLOOR - 0.004) / -f.way[1]).max(0.0));
            }
            let tip = add(hand, mul(f.way, long));
            put(t, base + AT_BLADE, [hand[0], hand[1], tip[0], tip[1]]);
            grow(&mut bounds, tip, 0.0);
            let trail = f.trail.len().min(TRAIL);
            let ghosts = f.ghosts.len().min(GHOSTS);
            put(t, base + AT_LOOK, [f.blade, trail as f32, ghosts as f32, 0.0]);
            for (i, p) in f.trail.iter().take(TRAIL).enumerate() {
                put(t, base + AT_TRAIL + i, *p);
                grow(&mut bounds, [p[0], p[1]], 0.0);
            }
            put(t, base + AT_BOX, bounds);
            for (g, ghost) in f.ghosts.iter().take(GHOSTS).enumerate() {
                let at = base + AT_GHOSTS + g * GHOST;
                let mut bounds = [9.0, 9.0, -9.0, -9.0];
                for (i, j) in ghost.j.iter().enumerate() {
                    put(t, at + i, [j[0], j[1], 0.0, 0.0]);
                    grow(&mut bounds, *j, if i == HEAD { HEAD_R } else { 0.0 });
                }
                put(t, at + 14, [ghost.age, 0.0, 0.0, 0.0]);
                put(t, at + 15, bounds);
            }
        }
        for (k, f) in self.fx.iter().take(FXS).enumerate() {
            put(t, FX_AT + 2 * k, [f.kind, f.at[0], f.at[1], f.age]);
            put(t, FX_AT + 2 * k + 1, [f.size, f.angle, f.voice, f.seed]);
        }
        for (k, o) in self.orbs.iter().take(ORBS).enumerate() {
            put(t, ORB_AT + 2 * k, [o.at[0], o.at[1], o.size, o.along]);
            put(t, ORB_AT + 2 * k + 1, [o.way[0], o.way[1], o.age, 0.0]);
        }
        for (k, m) in self.motes.iter().take(MOTES).enumerate() {
            let u = 1.0 - (m.until / m.lead.max(0.05)).clamp(0.0, 1.0);
            let s = u * u * (3.0 - 2.0 * u);
            let at = lerp(m.from, [0.0, self.heart.x], s);
            put(t, MOTE_AT + k, [at[0], at[1], u, m.hit]);
        }
        self.fresh = true;
    }
}

impl Driver for Duel {
    fn update(&mut self, a: &Analysis, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        if dt <= 0.0 {
            return;
        }
        self.clock += dt as f64;
        self.period = a.grid.period().clamp(0.2, 2.0);
        // The hearing waits for a song to begin: a file has been loaded,
        // or nothing has sounded for a second, and what sounds next will be
        // told of as a song. Then nothing is fought on into the silence,
        // and nothing is thrown for what is to come: the two will bow to it
        // first.
        // (But a stream that stands still is paused, and goes on as the
        // same song: the two hold as they are, as ever. And what the
        // analyzer makes of the pause is no silence either, not until it
        // has heard that stream go on: its `idle` under a half, and not
        // rising.)
        let stream = a.ahead.as_ref().filter(|s| self.score == Some(s.epoch));
        let still = stream.is_some_and(|s| self.now.is_some_and(|(now, _)| s.now <= now));
        let heard = a.idle < 0.5 && a.idle <= self.idle;
        self.paused = stream.is_some() && (still || (self.paused && !heard));
        let expected = a.grid.expects() && !self.paused;
        if expected && !self.expected {
            self.stop();
        }
        self.expected = expected;
        self.idle = a.idle;
        let hearing = Hearing::of(a);
        self.heard.clear();
        self.conductor.update(&hearing, &mut self.heard);
        self.beats = self.conductor.now();
        let period = self.period as f64;
        self.cues.clear();
        match a.ahead.as_ref() {
            // The music is known ahead: what was heard is what the score
            // says has sounded since the last frame, and what is coming is
            // what it holds.
            Some(s) => {
                if self.score != Some(s.epoch) {
                    self.score = Some(s.epoch);
                    self.asked = [s.now; 4];
                    self.told = [s.now; 4];
                    self.forget();
                }
                self.read_kicks(s);
                self.heard.clear();
                for h in &s.hits {
                    let secs = s.secs(h.at);
                    if h.at > s.now {
                        if h.at > self.asked[h.voice] && secs <= PLAN[h.voice] {
                            self.asked[h.voice] = h.at;
                            self.cues.push(Cue {
                                voice: h.voice,
                                until: secs as f32,
                                beat: self.beats + secs / period,
                                sounds: Some(h.at),
                                at: None,
                                hit: h.hit,
                                chance: 1.0,
                                pitch: h.pitch,
                                paired: false,
                            });
                        }
                    } else if h.at > self.told[h.voice] {
                        self.told[h.voice] = h.at;
                        if -secs < 0.25 {
                            self.heard.push(Heard {
                                voice: h.voice,
                                age: -secs as f32,
                                hit: h.hit,
                            });
                        }
                    }
                }
            }
            None => {
                if self.score.take().is_some() {
                    self.forget();
                }
                self.now = None;
                self.seen = 0.0;
                self.coming.clear();
                for (voice, ahead) in GUESS.into_iter().enumerate() {
                    let mut due = std::mem::take(&mut self.due);
                    due.clear();
                    self.conductor.due(&hearing, voice, ahead, &mut due);
                    if voice == 0 && !due.is_empty() {
                        self.foreseen = self.clock;
                    }
                    for d in &due {
                        // A kick and a snare are one blow where both sound.
                        let paired = voice < 2
                            && self
                                .conductor
                                .expects(&hearing, 1 - voice, d.beat, SLACK as f64 / period);
                        self.cues.push(Cue {
                            voice,
                            until: ((d.beat - self.beats) * period) as f32,
                            beat: d.beat,
                            sounds: None,
                            at: None,
                            hit: d.hit,
                            chance: d.chance,
                            pitch: a.pitch,
                            paired,
                        });
                    }
                    self.due = due;
                }
                // Until the conductor has the kick's pattern (which takes it
                // some bars), a kick that has been coming steadily is taken
                // to go on coming: a blow is thrown for each of the next
                // two, kept by the clock (the grid may not hold the music
                // yet), and lands dark if its kick does not come.
                let gap = self.kick_gap as f64;
                let since = self.since_kick as f64;
                let last = self.clock - since;
                if self.steady >= 3 && self.clock - self.foreseen > 2.0 * gap && since < gap + 0.15 {
                    for nth in [1.0, 2.0] {
                        let at = last + nth * gap;
                        let until = at - self.clock;
                        if until > 0.3 && until <= 1.5 * gap && at > self.metro + 0.5 * gap {
                            self.metro = at;
                            self.cues.push(Cue {
                                voice: 0,
                                until: until as f32,
                                beat: self.beats + until / period,
                                sounds: None,
                                at: Some(at),
                                hit: 0.7,
                                chance: if self.steady >= 6 { 0.7 } else { 0.5 },
                                pitch: a.pitch,
                                paired: false,
                            });
                        }
                    }
                }
            }
        }
        // Another song: another fight, begun with a bow. (One that begins
        // in this one's hearing: not the song it first hears the middle
        // of.)
        let songs = a.form.songs;
        if self.songs.is_some_and(|were| songs > were) {
            self.begin_song();
        }
        self.songs = Some(songs);
        self.advance(a, dt);
        self.pack();
    }

    fn listens(&self) -> bool {
        // It learns the pattern while off screen, so the fight is on the
        // music from the moment it is shown.
        true
    }

    fn params(&self) -> [[f32; 4]; PARAMS] {
        let mut p = [[0.0; 4]; PARAMS];
        p[0] = [self.roll, self.lag[0], self.lag[1], self.lag[2]];
        p[1] = [self.heart.x, self.heart_turn, self.plucked, self.pluck];
        p[2] = [
            self.fx.len().min(FXS) as f32,
            self.orbs.len().min(ORBS) as f32,
            self.motes.len().min(MOTES) as f32,
            0.0,
        ];
        p
    }

    fn take_data(&mut self) -> Option<&[f32]> {
        std::mem::take(&mut self.fresh).then_some(&self.table[..])
    }

    fn resend(&mut self) {
        self.fresh = true;
    }

    fn shuffle(&mut self, seed: u64) {
        self.rng = Rng(seed ^ 0x5eed);
        self.turn = (seed % STYLES.len() as u64) as usize;
        self.style = STYLES[self.turn];
        self.step = usize::MAX;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::analysis::tests::{demo, demo_ahead};
    use crate::gfx::figure::tests::{Sheet, sheets};

    /// The shader's copies of the table's layout are the driver's.
    #[test]
    fn the_shader_reads_the_table_as_it_is_written() {
        let src = include_str!("shaders/presets/duel.wgsl");
        let shader = |name: &str| -> f32 {
            let at = src
                .find(&format!("const {name}:"))
                .unwrap_or_else(|| panic!("the shader has no {name}"));
            let line = src[at..].lines().next().unwrap();
            let value = line.split('=').nth(1).unwrap().trim().trim_end_matches(';');
            value.parse().unwrap_or_else(|_| panic!("{name} is {value}"))
        };
        for (name, value) in [
            ("FIGHTER", FIGHTER),
            ("AT_BODY", AT_BODY),
            ("AT_BLADE", AT_BLADE),
            ("AT_LOOK", AT_LOOK),
            ("AT_BOX", AT_BOX),
            ("AT_TRAIL", AT_TRAIL),
            ("AT_GHOSTS", AT_GHOSTS),
            ("GHOST", GHOST),
            ("FX_AT", FX_AT),
            ("ORB_AT", ORB_AT),
            ("MOTE_AT", MOTE_AT),
        ] {
            assert_eq!(shader(name), value as f32, "{name}");
        }
        for (name, value) in [("HEAD_R", HEAD_R), ("RING", RING), ("CRACK", CRACK), ("SPARKS", SPARKS)] {
            assert_eq!(shader(name), value, "{name}");
        }
        for (name, value) in [("BURST", BURST), ("DUST", DUST), ("SLAM", SLAM), ("IMPACT", IMPACT)] {
            assert_eq!(shader(name), value, "{name}");
        }
        const { assert!(AT_GHOSTS + GHOSTS * GHOST <= FIGHTER) };
        const { assert!(2 * FIGHTER <= FX_AT && FX_AT + 2 * FXS <= ORB_AT && ORB_AT + 2 * ORBS <= MOTE_AT) };
        const { assert!((MOTE_AT + MOTES) * 4 <= DATA_LEN) };
    }

    /// Run the fight over the demo, the music known ahead or not.
    fn fight(ahead: bool, seconds: f32, fps: f32, mut each: impl FnMut(usize, &Duel, &Analysis)) -> Duel {
        let mut d = Duel::new();
        // (BUTTERCANDY_SEED: begin with another style, to look at it.)
        if let Some(seed) = std::env::var("BUTTERCANDY_SEED").ok().and_then(|s| s.parse().ok()) {
            d.shuffle(seed);
        }
        // (BUTTERCANDY_SOLO: one voice of the demo alone, 0 to 4.)
        let solo = std::env::var("BUTTERCANDY_SOLO").ok().and_then(|s| s.parse().ok());
        // (BUTTERCANDY_SKIP: the fight begins this many seconds into the
        // demo, as the headless renderer's --skip has it begin.)
        let skip: f32 = std::env::var("BUTTERCANDY_SKIP")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0);
        let run = |frame: usize, a: &Analysis| {
            if frame >= (skip * fps) as usize {
                d.update(a, 1.0 / fps);
            }
            each(frame, &d, a);
        };
        if ahead {
            demo_ahead(solo, seconds, fps, run);
        } else {
            demo(solo, seconds, fps, run);
        }
        d
    }

    /// (BUTTERCANDY_FPS: the frames a second the fight is run at, to see
    /// that it does not hang on them.)
    fn rate() -> f32 {
        std::env::var("BUTTERCANDY_FPS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(60.0)
    }

    /// With the music known ahead, nearly every kick and snare of the demo
    /// has a blow land as it sounds, and the blows are of many kinds.
    #[test]
    fn the_blows_land_on_the_drums() {
        let fps = rate();
        let mut drums = [0usize; 2];
        let mut was = [0.0f32; 2];
        // (How far across the room the blow that ends it sends the other.)
        let mut sent = 0.0f32;
        let d = fight(true, 76.0, fps, |_, d, a| {
            for v in 0..2 {
                if a.onsets[v].count > was[v] {
                    drums[v] += (a.onsets[v].count - was[v]) as usize;
                }
                was[v] = a.onsets[v].count;
            }
            for f in &d.f {
                if let Some(fl) = f.flight
                    && fl.tumble > 0.0
                {
                    sent = sent.max((f.x - fl.x0).abs());
                }
            }
        });
        let landed = |voice: usize| d.landed.iter().filter(|l| l.voice == voice && l.out != "void").count();
        let kinds: std::collections::BTreeSet<_> = d.landed.iter().map(|l| l.out).collect();
        eprintln!(
            "kicks {} blows {} lit {}; snares {} blows {} lit {}; sent {sent:.2}; kinds {kinds:?}",
            drums[0],
            landed(0),
            d.lights[0],
            drums[1],
            landed(1),
            d.lights[1]
        );
        assert!(
            landed(0) * 10 >= drums[0] * 6,
            "{} blows for {} kicks",
            landed(0),
            drums[0]
        );
        assert!(kinds.len() >= 7, "{kinds:?}");
        // (The last kick before the demo's breakdown: and the one it lands
        // on has been brought to where there is room to send it.)
        assert!(kinds.contains("finish"), "{kinds:?}");
        assert!(sent > 0.4, "the last blow sent the other {sent:.2} of the room");

        // Guessed, fewer: but what lands still lands on a drum.
        let mut drums = [0usize; 2];
        let mut was = [0.0f32; 2];
        let d = fight(false, 60.0, fps, |_, _, a| {
            for v in 0..2 {
                if a.onsets[v].count > was[v] {
                    drums[v] += (a.onsets[v].count - was[v]) as usize;
                }
                was[v] = a.onsets[v].count;
            }
        });
        let landed = |voice: usize| d.landed.iter().filter(|l| l.voice == voice && l.out != "void").count();
        let voids = d.landed.iter().filter(|l| l.out == "void").count();
        eprintln!(
            "guessed: kicks {} blows {} lit {}; snares {} blows {} lit {}; void {voids}",
            drums[0],
            landed(0),
            d.lights[0],
            drums[1],
            landed(1),
            d.lights[1]
        );
        assert!(
            d.lights[0] * 10 >= drums[0] * 4,
            "{} lit for {} kicks",
            d.lights[0],
            drums[0]
        );
        // (The demo's claps all sound with a kick: the blow is the kick's,
        // for both, and not the answer a snare alone has.)
        let both = d.landed.iter().filter(|l| l.voice == 0 && l.also).count();
        assert!(
            both >= 15 && landed(1) * 3 <= both,
            "{both} blows for a kick and a snare, {} for the snare alone",
            landed(1)
        );
    }

    /// `fights` fights over a kick and a snare known ahead, as a file's are,
    /// for `seconds` and then four seconds of nothing: the kick on the steps
    /// marked in `kicks`, sixteen to the bar, and the snare on two and four.
    fn drummed(kicks: &str, bpm: f64, seconds: f64, fights: u64) -> Vec<Duel> {
        use crate::audio::ahead::{Hit, REACH};
        use crate::audio::{grid, survey};
        const RATE: f64 = 48_000.0;
        const FPS: f64 = 60.0;
        let step = 15.0 / bpm;
        let mut hits = Vec::new();
        for k in 0..(seconds / step) as usize {
            for (voice, steps) in [kicks, "....x.......x..."].into_iter().enumerate() {
                if steps.as_bytes()[k % 16] == b'x' {
                    hits.push(Hit {
                        at: (k as f64 * step * RATE) as u64,
                        voice,
                        hit: 0.9,
                        pitch: 0.5,
                    });
                }
            }
        }
        let mut a = Analysis::new();
        a.idle = 0.0;
        let mut fights: Vec<Duel> = (0..fights)
            .map(|seed| {
                let mut d = Duel::new();
                d.shuffle(seed);
                d
            })
            .collect();
        for frame in 1..=((seconds + 4.0) * FPS) as usize {
            let t = frame as f64 / FPS;
            let now = (t * RATE) as u64;
            a.ahead = Some(Ahead::of(&hits, 1, now, now + (REACH * RATE) as u64, RATE as u32));
            let time = grid::Known {
                beats: t * bpm / 60.0,
                period: (60.0 / bpm) as f32,
                lock: 1.0,
                hold: 1.0,
                meter: 4,
                first: 0,
            };
            a.follow(Some(survey::Known {
                time,
                part: 0,
                changes: 0.0,
                age: t as f32,
                part_for: t as f32,
                next_in: 60.0,
                kind: None,
                drops: 0.0,
                drop_age: 60.0,
                drop_in: 60.0,
            }));
            fights.iter_mut().for_each(|d| d.update(&a, 1.0 / FPS as f32));
        }
        fights
    }

    /// Before the drums stop nobody is put down, so that the last blow finds
    /// the two on their feet; but while they go on, slow or uneven as they
    /// may be, the fight has its falls, though none as the room is about to
    /// roll.
    #[test]
    fn only_drums_that_stop_keep_the_two_on_their_feet() {
        let down = |l: &&Landed| matches!(l.out, "launch" | "down" | "throw");
        for (kicks, bpm) in [
            ("x.......x.......", 90.0),
            ("x.....x.x.......", 110.0),
            ("x......x..x.....", 110.0),
        ] {
            // (How long it is from each to the next roll.)
            let mut falls = Vec::new();
            for d in drummed(kicks, bpm, 90.0, 12) {
                for l in d.landed.iter().filter(down) {
                    let roll = d.landed.iter().find(|r| r.out == "slam" && r.at > l.at);
                    falls.push(roll.map_or(f64::MAX, |r| r.at - l.at));
                }
            }
            let last = falls.iter().copied().fold(f64::MAX, f64::min);
            assert!(
                falls.len() >= 10 && last > 3.0,
                "{} falls in 18 minutes of {kicks} at {bpm}, one of them {last:.1} s before a roll",
                falls.len()
            );
        }
        // (Stopping on each beat of the bar in turn.)
        let ended: usize = (0..4)
            .map(|beat| {
                let stop = 14.0 + beat as f64 * 60.0 / 140.0;
                let last = |l: &Landed| l.out == "finish" && l.at > stop - 1.0;
                let fights = drummed("x...x...x...x...", 140.0, stop, 15);
                fights.iter().filter(|d| d.landed.iter().any(last)).count()
            })
            .sum();
        assert!(ended >= 54, "{ended} of 60 fights ended on a last blow");
        // (And where no roll is near that would keep them on their feet too.)
        let fell: usize = (0..3)
            .map(|beat| {
                let stop = 14.0 + beat as f64 * 60.0 / 100.0;
                let fights = drummed("x...x...x...x...", 100.0, stop, 100);
                let late = |l: &&Landed| l.at > stop - 1.7;
                fights.iter().flat_map(|d| &d.landed).filter(down).filter(late).count()
            })
            .sum();
        assert_eq!(fell, 0, "falls in 300 fights as the drums were about to stop");
    }

    /// The room rolls with every phrase: on the first kick of each eight
    /// bars, counted from the kick the drums came in on, the two of them
    /// leaving the ground from their feet; and not as the drums fall
    /// silent, when the music is known ahead.
    #[test]
    fn the_room_rolls_with_every_phrase() {
        // (The demo's phrases are of 15.5 seconds: its drums come in at
        // 7.75, stop for the eight bars from 54.25, and its sections go
        // round after 100.75.)
        let phrase = 15.5;
        // (BUTTERCANDY_FPS: both at that many frames a second instead.)
        let cases = match std::env::var("BUTTERCANDY_FPS") {
            Ok(_) => vec![(true, rate()), (false, rate())],
            Err(_) => vec![(true, 60.0), (false, 60.0), (false, 144.0)],
        };
        for (ahead, fps) in cases {
            let mut kicks: Vec<f64> = Vec::new();
            let mut was = 0.0f32;
            let (mut leapt, mut up, mut unready) = (false, [true; 2], 0);
            let mut turned: Vec<f32> = Vec::new();
            let d = fight(ahead, 104.0, fps, |_, d, a| {
                if a.onsets[0].count > was {
                    kicks.push(d.clock - a.onsets[0].ages[0] as f64);
                }
                was = a.onsets[0].count;
                // (Where they were a frame before they left the ground.)
                let now = d.drop.is_some_and(|r| r.leapt);
                if now && !leapt {
                    if d.drop.is_some_and(|r| !r.peak) && !(up[0] && up[1]) {
                        unready += 1;
                    }
                    turned.push(d.drop.map_or(0.0, |r| r.to - r.from));
                }
                leapt = now;
                up = [0, 1].map(|i| d.f[i].flight.is_none() && !d.f[i].down());
            });
            let rolls: Vec<f64> = d
                .landed
                .iter()
                .filter(|l| l.mv == Mv::Leap && l.out == "slam")
                .map(|l| l.at)
                .collect();
            eprintln!(
                "ahead {ahead} at {fps}: the room rolls at {rolls:.2?}, turning {turned:.2?}; {unready} not from their feet"
            );
            assert!(rolls.len() >= 5, "{rolls:.2?}");
            assert_eq!(unready, 0, "a roll found one of them off its feet");
            for pair in rolls.windows(2) {
                assert!(
                    pair[1] - pair[0] > 0.8 * phrase,
                    "two rolls {:.2} apart",
                    pair[1] - pair[0]
                );
            }
            // Every one a quarter turn, and from one drop to the next the
            // same way round.
            assert!(turned.iter().all(|t| (t.abs() - PI / 2.0).abs() < 1e-4), "{turned:?}");
            let off = |at: f64| kicks.iter().map(|k| (k - at).abs()).fold(f64::MAX, f64::min);
            if !ahead {
                // Guessed, it is the drums coming in that roll the room, not
                // a kick alone (the analyzer hears one as it begins to
                // listen, at the higher frame rates): the phrases are
                // counted from where they came in, and every roll lands on
                // a kick but the one the drums fall silent under.
                assert!(rolls[0] > 7.75, "{rolls:.2?}");
                assert!(rolls.iter().filter(|&&at| off(at) > 0.08).count() <= 1, "{rolls:.2?}");
                for line in [23.25, 38.75] {
                    assert!(
                        rolls.iter().any(|&at| (at - line).abs() < 0.15),
                        "no roll at {line}: {rolls:.2?}"
                    );
                }
                continue;
            }
            // Known ahead, each lands on a kick, a whole number of phrases
            // after the one before (give or take the beat by which a kick
            // the drums came in on was not the first of its bar): the first
            // three a phrase apart, none while the drums are silent, and
            // one a phrase after they come back.
            for &at in &rolls {
                assert!(off(at) < 0.08, "the roll at {at:.2} lands {:.2} from a kick", off(at));
            }
            for pair in rolls.windows(2) {
                let phrases = (pair[1] - pair[0]) / phrase;
                assert!(
                    (phrases - phrases.round()).abs() * phrase < 0.75,
                    "rolls at {:.2} and {:.2}",
                    pair[0],
                    pair[1]
                );
            }
            assert!((rolls[1] - rolls[0] - phrase).abs() < 0.1 && (rolls[2] - rolls[1] - phrase).abs() < 0.1);
            assert!(!rolls.iter().any(|&at| (54.5..69.0).contains(&at)), "{rolls:.2?}");
            assert!((rolls[4] - rolls[3] - phrase).abs() < 0.75, "{rolls:.2?}");
            let way: Vec<f32> = turned.iter().map(|&t| sign(t)).collect();
            assert!(
                way[1] == way[0] && way[2] == way[0] && way[3] == -way[0] && way[4] == way[3],
                "{turned:?}"
            );
        }
    }

    /// One kick alone is not the drums coming in. Where it was not seen
    /// coming, the two gather themselves on it and stand up again, and the
    /// room stays as it is; a second kick soon after it knocks the room
    /// over.
    #[test]
    fn a_kick_alone_does_not_roll_the_room() {
        use crate::audio::ring::Tap;
        let fps = 60.0;
        // (A decaying thump at 60 Hz, as the analyzer's own tests have a
        // kick, `since` seconds after it began.)
        let thump = |since: f32| {
            if since < 0.0 {
                0.0
            } else {
                0.8 * (TAU * 60.0 * since).sin() * (-since * 14.0).exp() * smoothstep(0.0, 0.008, since)
            }
        };
        // A tone, a thump three seconds into it, and the second time
        // another half a second after that.
        for second in [None, Some(3.5)] {
            let tap = Tap::new();
            let mut a = Analysis::new();
            let mut d = Duel::new();
            let (mut played, mut before) = (0usize, 0.0f32);
            let (mut down, mut rolled) = (0usize, false);
            for frame in 0..(7.0 * fps) as usize {
                let until = ((frame + 1) as f64 * 48_000.0 / fps as f64).round() as usize;
                let chunk: Vec<f32> = (played..until)
                    .map(|i| {
                        let t = i as f32 / 48_000.0;
                        0.2 * (TAU * 330.0 * t).sin() + thump(t - 3.0) + second.map_or(0.0, |at| thump(t - at))
                    })
                    .collect();
                played = until;
                tap.push_interleaved(&chunk, 1);
                a.update(Some(&tap), 1.0 / fps);
                a.follow(None);
                d.update(&a, 1.0 / fps);
                if frame == (2.5 * fps) as usize {
                    before = a.onsets[0].count;
                }
                if d.drop.is_none() && d.f.iter().all(|f| f.act.mv == Mv::Crouch) {
                    down += 1;
                }
                rolled |= d.drop.is_some();
            }
            let (heard, down) = (a.onsets[0].count - before, down as f32 / fps);
            match second {
                None => {
                    assert_eq!(heard, 1.0, "kicks heard");
                    assert!(!rolled && d.roll == 0.0, "one kick rolled the room");
                    assert!((0.5..1.2).contains(&down), "gathered for {down:.2} s");
                    assert!(d.f.iter().all(|f| f.idle()), "they did not stand up again");
                }
                Some(_) => {
                    assert_eq!(heard, 2.0, "kicks heard");
                    assert!(
                        rolled && (d.roll.abs() - PI / 2.0).abs() < 1e-3,
                        "the room at {}",
                        d.roll
                    );
                    assert!((0.3..0.7).contains(&down), "gathered for {down:.2} s");
                }
            }
        }
    }

    /// The fighters stay in the room and in one piece, whatever the frame
    /// rate, and whether the music is known ahead or guessed.
    #[test]
    fn the_fighters_stay_whole_and_in_the_room() {
        for (ahead, fps) in [(true, 60.0), (true, 30.0), (false, 144.0)] {
            let mut worst = 0.0f32;
            let mut under = String::new();
            fight(ahead, 50.0, fps, |frame, d, _| {
                for f in &d.f {
                    for (i, j) in f.j.iter().enumerate() {
                        let doing = format!(
                            "frame {frame} ({ahead}, {fps}): {:?} at {:.2}, {:.2}, flight {}, lying {:.2}",
                            f.act.mv,
                            -f.act.until,
                            f.x,
                            f.flight.is_some(),
                            f.lying
                        );
                        assert!(j[0].is_finite() && j[1].is_finite(), "{doing}: joint {i} is {j:?}");
                        assert!(
                            j[0].abs() < 1.0 && j[1] > -1.1 && j[1] < 1.0,
                            "{doing}: joint {i} at {j:?}"
                        );
                        if f.sunk > worst {
                            worst = f.sunk;
                            under = format!("{doing}: joint {i} at {j:?}");
                        }
                    }
                    // A limb is no longer than its bones.
                    for i in 0..2 {
                        let arm = dist(f.j[NECK_AT], f.j[ELBOW[i]]) + dist(f.j[ELBOW[i]], f.j[HAND[i]]);
                        assert!(arm < ARM[0] + ARM[1] + 0.01, "frame {frame}: an arm of {arm}");
                        let leg = dist(f.j[HIP], f.j[KNEE[i]]) + dist(f.j[KNEE[i]], f.j[ANKLE[i]]);
                        assert!(leg < LEG[0] + LEG[1] + 0.01, "frame {frame}: a leg of {leg}");
                    }
                    assert!(f.x.abs() <= LIMIT + 0.07, "frame {frame}: a fighter at {}", f.x);
                }
            });
            assert!(worst < 0.05, "a joint {worst} under the floor: {under}");
        }
    }

    /// A stretch of what the two are played (see `concert`).
    #[derive(Clone, Copy)]
    enum Played {
        /// Nothing, for these seconds.
        Nothing(f32),
        /// The demo for these seconds, from where it was left.
        Demo(f32),
        /// A stream begins here, as when a file is sought in.
        Stream,
        /// A file is loaded here: a stream begins, and the app says that
        /// what sounds next is another song.
        Load,
        /// The music is paused here for these seconds: the stream stands
        /// still, the analyzer is handed nothing, and as it goes on the app
        /// says that it is the same song.
        Pause(f32),
    }

    /// The fight as `fight` has it, over more than the demo played through
    /// once: over silences and pauses, and over streams that begin. With
    /// `ahead`, each stream is known ahead from where it begins, as a file
    /// is. (Music not known ahead comes from elsewhere, and nobody says
    /// when a file is loaded.) `each` sees every frame, and may say that a
    /// song begins (`Analysis::expect_song`), or do to the two what a blow
    /// or a pause in the tune would. The Duel hears nothing of the first
    /// `deaf` seconds.
    fn concert(
        ahead: bool,
        played: &[Played],
        fps: f32,
        deaf: f32,
        mut each: impl FnMut(usize, &mut Duel, &mut Analysis),
    ) -> Duel {
        use crate::audio::ahead::{self, Ahead, REACH};
        use crate::audio::ring::Tap;
        // All of it, as 48 kHz stereo; and the frame each stream begins at,
        // and whether a file is loaded there; and the frame each pause
        // comes at, and how many frames of the picture it lasts.
        let mut synth = crate::audio::demo::DemoSynth::new(48_000);
        let mut audio: Vec<f32> = Vec::new();
        let mut streams: Vec<(usize, bool)> = Vec::new();
        let mut pauses: Vec<(usize, usize)> = Vec::new();
        for piece in played {
            match *piece {
                Played::Nothing(secs) | Played::Demo(secs) => {
                    let from = audio.len();
                    audio.resize(from + (secs as f64 * 48_000.0).round() as usize * 2, 0.0);
                    if matches!(piece, Played::Demo(_)) {
                        synth.render(&mut audio[from..]);
                    }
                }
                Played::Stream => streams.push((audio.len() / 2, false)),
                Played::Load => streams.push((audio.len() / 2, true)),
                Played::Pause(secs) => pauses.push((audio.len() / 2, (secs * fps).round() as usize)),
            }
        }
        if !ahead {
            streams.clear();
        }
        let frames = audio.len() / 2;
        let tap = Tap::new();
        let mut a = Analysis::new();
        a.reactivity = 0.5;
        // Each stream's score, as frames of the tap: where it begins and
        // ends, and its hits.
        let scores: Vec<_> = (0..streams.len())
            .map(|k| {
                let from = streams[k].0;
                let to = streams.get(k + 1).map_or(frames, |next| next.0);
                let mut hits = ahead::score(&audio[from * 2..to * 2], 48_000, a.sensitivity, a.reactivity);
                for h in &mut hits {
                    h.at += from as u64;
                }
                (from as u64, to as u64, hits)
            })
            .collect();
        let mut d = Duel::new();
        if let Some(seed) = std::env::var("BUTTERCANDY_SEED").ok().and_then(|s| s.parse().ok()) {
            d.shuffle(seed);
        }
        // (How much has gone into the tap, in how many frames of the
        // picture; and which pause is next, and how long it has lasted.)
        let (mut sent, mut run) = (0, 0);
        let (mut pause, mut paused) = (0, 0);
        let long = (frames as f64 * fps as f64 / 48_000.0) as usize + pauses.iter().map(|p| p.1).sum::<usize>();
        for frame in 0..long {
            if pauses.get(pause).is_some_and(|&(at, _)| sent >= at) {
                a.update(None, 1.0 / fps);
                paused += 1;
                if paused >= pauses[pause].1 {
                    (pause, paused) = (pause + 1, 0);
                    a.expect_same();
                }
            } else {
                run += 1;
                let until = ((run as f64 * 48_000.0 / fps as f64).round() as usize).min(frames);
                if streams.iter().any(|&(at, load)| load && (sent..until).contains(&at)) {
                    a.expect_song();
                }
                tap.push_interleaved(&audio[sent * 2..until * 2], 2);
                sent = until;
                a.update(Some(&tap), 1.0 / fps);
            }
            let now = tap.written();
            let stream = scores.iter().rposition(|(from, ..)| *from <= now);
            a.ahead = stream.map(|k| {
                let (from, to, hits) = &scores[k];
                let reach = (now + (REACH * 48_000.0) as u64).min(*to);
                let mut known = Ahead::of(hits, k as u64 + 1, now, reach, 48_000);
                known.since = known.since.max(*from);
                known
            });
            a.follow(None);
            if frame >= (deaf * fps) as usize {
                d.update(&a, 1.0 / fps);
            }
            each(frame, &mut d, &mut a);
        }
        d
    }

    /// What is seen of a song's bow as the fight goes by, frame by frame.
    #[derive(Default)]
    struct Bows {
        fps: f32,
        songs: Option<f32>,
        /// By the driver's clock: when the song began; when both were first
        /// on their feet after that with nothing landing; when they began
        /// to bow, and when they were back in their guards. And how many
        /// kicks the Duel had heard by then.
        told: Option<f64>,
        stood: Option<f64>,
        began: Option<f64>,
        ended: Option<f64>,
        kicks: u32,
        /// Where each stood as it began, and its ankles as it first stood
        /// at attention; and the farthest any of them was from there before
        /// it last did.
        places: [f32; 2],
        feet: [Option<[f32; 2]>; 2],
        slid: f32,
        /// Each one's head at attention, and its least and greatest with
        /// the bow held: how far in front of where it stands, and how high.
        upright: [Option<V2>; 2],
        deep: [Option<(V2, V2)>; 2],
        /// The joints a frame ago and how fast each was going; and for
        /// every frame since the song began, the most any joint's speed
        /// changed in it, a second.
        was: Option<[Joints; 2]>,
        fast: [[f32; JOINTS]; 2],
        jolts: Vec<(f64, f32)>,
    }

    impl Bows {
        fn at(fps: f32) -> Self {
            Self { fps, ..Self::default() }
        }

        fn see(&mut self, d: &Duel, a: &Analysis) {
            let songs = a.form.songs;
            if self.songs.is_some_and(|were| songs > were) && self.told.is_none() {
                self.told = Some(d.clock);
            }
            self.songs = Some(songs);
            // They stay whole and in the room, whatever they are doing.
            for f in &d.f {
                let doing = format!(
                    "{:.2}: {:?} at {:.2}, {:.2}, flight {}, lying {:.2}",
                    d.clock,
                    f.act.mv,
                    -f.act.until,
                    f.x,
                    f.flight.is_some(),
                    f.lying
                );
                for (i, j) in f.j.iter().enumerate() {
                    assert!(j[0].is_finite() && j[1].is_finite(), "{doing}: joint {i} is {j:?}");
                    assert!(
                        j[0].abs() < 1.0 && j[1] > -1.1 && j[1] < 1.0,
                        "{doing}: joint {i} at {j:?}"
                    );
                }
                for i in 0..2 {
                    let arm = dist(f.j[NECK_AT], f.j[ELBOW[i]]) + dist(f.j[ELBOW[i]], f.j[HAND[i]]);
                    assert!(arm < ARM[0] + ARM[1] + 0.01, "{doing}: an arm of {arm}");
                    let leg = dist(f.j[HIP], f.j[KNEE[i]]) + dist(f.j[KNEE[i]], f.j[ANKLE[i]]);
                    assert!(leg < LEG[0] + LEG[1] + 0.01, "{doing}: a leg of {leg}");
                }
                assert!(f.x.abs() <= LIMIT + 0.07 && f.sunk < 0.05, "{doing}: sunk {}", f.sunk);
            }
            // How suddenly anything of them moves (as `motion_report` has it).
            if let Some(was) = &self.was {
                let mut most = 0.0f32;
                for (k, f) in d.f.iter().enumerate() {
                    for (i, q) in f.j.iter().enumerate() {
                        let v = dist(*q, was[k][i]) * self.fps;
                        if f.turn.abs() < 0.3 {
                            most = most.max((v - self.fast[k][i]).abs() * self.fps);
                        }
                        self.fast[k][i] = v;
                    }
                }
                if self.told.is_some() {
                    self.jolts.push((d.clock, most));
                }
            }
            self.was = Some([d.f[0].j, d.f[1].j]);
            // Having bowed to each other, they do not bow again, each in its
            // turn, to open their forms: not before a kick has sounded.
            if self.ended.is_some() && d.kicks == self.kicks {
                assert!(
                    d.f.iter().all(|f| f.act.mv != Mv::Bow),
                    "{:.2}: one bows again",
                    d.clock
                );
            }
            if self.told.is_none() || self.ended.is_some() {
                return;
            }
            let bowing = [0, 1].map(|i| d.f[i].act.mv == Mv::Salute);
            if self.began.is_none() {
                let up = d.f.iter().all(|f| f.flight.is_none() && !f.down());
                let landing = d.blows.iter().any(|b| !b.landed && b.out != Out::Void);
                if self.stood.is_none() && up && !landing && d.drop.is_none() {
                    self.stood = Some(d.clock);
                }
                if !bowing[0] && !bowing[1] {
                    return;
                }
                // They begin as one, facing each other, a fair way apart.
                self.began = Some(d.clock);
                self.places = [d.f[0].x, d.f[1].x];
                let gap = d.f[1].x - d.f[0].x;
                assert!(bowing[0] && bowing[1], "{:.2}: one bows alone", d.clock);
                assert!(
                    d.f[0].facing == sign(gap) && d.f[1].facing == -sign(gap),
                    "{:.2}: they bow facing {} and {}, at {:.2} and {:.2}",
                    d.clock,
                    d.f[0].facing,
                    d.f[1].facing,
                    d.f[0].x,
                    d.f[1].x
                );
                // (Each to within a hair of its place.)
                assert!(
                    (BOW[0] - 0.03..=BOW[1] + 0.03).contains(&gap.abs()),
                    "{:.2}: they bow {:.2} apart",
                    d.clock,
                    gap.abs()
                );
            }
            if !bowing[0] && !bowing[1] {
                self.ended = Some(d.clock);
                self.kicks = d.kicks;
                assert!(d.f.iter().all(|f| f.idle()), "{:.2}: not back in their guards", d.clock);
                return;
            }
            // While they bow nothing else moves them, or the room.
            assert!(bowing[0] && bowing[1], "{:.2}: one bows alone", d.clock);
            assert!(d.drop.is_none(), "{:.2}: the room rolls under a bow", d.clock);
            assert!(
                (d.f[0].act.until - d.f[1].act.until).abs() < 1e-3,
                "{:.2}: they do not bow as one",
                d.clock
            );
            for (i, f) in d.f.iter().enumerate() {
                let t = -f.act.until;
                assert!(
                    (f.x - self.places[i]).abs() < 1e-4 && f.flight.is_none() && f.pose.0[YAW].abs() < 0.02,
                    "{:.2}: one that bows is moved, from {:.3} to {:.3}",
                    d.clock,
                    self.places[i],
                    f.x
                );
                let head = [(f.j[HEAD][0] - f.x) * f.facing, f.j[HEAD][1] - FLOOR];
                if (-0.44..-0.36).contains(&t) {
                    self.upright[i] = Some(head);
                }
                if (0.02..0.58).contains(&t) {
                    let (least, most) = self.deep[i].unwrap_or((head, head));
                    self.deep[i] = Some((
                        [least[0].min(head[0]), least[1].min(head[1])],
                        [most[0].max(head[0]), most[1].max(head[1])],
                    ));
                }
                if (-0.44..=1.04).contains(&t) {
                    let at = [f.j[ANKLE[0]][0], f.j[ANKLE[1]][0]];
                    let stand = *self.feet[i].get_or_insert(at);
                    for k in 0..2 {
                        self.slid = self.slid.max((at[k] - stand[k]).abs());
                    }
                }
            }
        }

        /// The most any joint's speed changed in a frame between `from` and
        /// `to` by the driver's clock, a second.
        fn jolt(&self, from: f64, to: f64) -> f32 {
            self.jolts
                .iter()
                .filter(|(at, _)| (from..to).contains(at))
                .fold(0.0, |most, (_, jolt)| most.max(*jolt))
        }

        /// The bow was made, and well, and nothing in it or about it moved
        /// more suddenly than the fight does; no blow landed in it, or
        /// straight after it; and the fight was taken up again: a blow
        /// landed on a kick within four seconds of it, or of `drums`, when
        /// the kicks come in, if that is later (None: no kicks come). Where
        /// the song began with a sound out of nothing, at `sound`, the bow
        /// was the first thing made to it.
        fn judge(&self, d: &Duel, what: &str, sound: Option<f64>, drums: Option<f64>) {
            let (Some(told), Some(stood), Some(began), Some(ended)) = (self.told, self.stood, self.began, self.ended)
            else {
                panic!(
                    "{what}: the song began at {:?}, they stood at {:?}, bowed from {:?} to {:?}",
                    self.told, self.stood, self.began, self.ended
                );
            };
            // How suddenly anything of them moves, as `motion_report` has
            // it: into the bow (out of the guard to attention, and down),
            // with it held, and out of it (up, and back into the guard).
            let jolts = [
                self.jolt(began - 0.05, began + 0.75),
                self.jolt(began + 0.75, began + 1.35),
                self.jolt(began + 1.35, ended + 0.02),
            ];
            let next = d
                .landed
                .iter()
                .find(|l| l.at > began)
                .map_or(f64::NAN, |l| l.at - ended);
            // (How far each head goes from attention to the bow held:
            // forward, and down.)
            let heads = [0, 1].map(|i| {
                self.upright[i]
                    .zip(self.deep[i])
                    .map(|(up, (least, most))| [least[0] - up[0], up[1] - most[1]])
            });
            eprintln!(
                "{what}: the song began at {told:.2}, both stood {:.2} later, bowed {:.2} after that, for {:.2}, \
                 and the next blow landed {next:.2} after it; a joint's speed changes {:.0} a second at most \
                 going into it, {:.0} held, {:.0} coming out of it; their heads go {heads:.2?} forward and down",
                stood - told,
                began - stood,
                ended - began,
                jolts[0],
                jolts[1],
                jolts[2]
            );
            assert!(
                began - stood < 1.0,
                "{what}: they bowed {:.2} s after both stood",
                began - stood
            );
            assert!(
                (1.9..2.4).contains(&(ended - began)),
                "{what}: the bow took {:.2} s",
                ended - began
            );
            // No joint starts or stops more suddenly than the fight has
            // them do. (Where the fight is quick, one joint in a hundred
            // changes its speed by 5 from one frame to the next: the 630 a
            // second of `motion_report`, at its 120 frames a second.)
            let by = jolts.map(|j| j / self.fps);
            assert!(
                by[0] < 5.0 && by[1] < 0.5 && by[2] < 5.0,
                "{what}: a joint of one that bows changes its speed by {by:.2?} in a frame"
            );
            for i in 0..2 {
                let (Some(up), Some((least, most))) = (self.upright[i], self.deep[i]) else {
                    panic!("{what}: {i} was not seen to bow");
                };
                // Deepest, its head is clearly lower and farther forward
                // than when it stood; and it is held there, still.
                assert!(
                    up[1] - most[1] > 0.06 && least[0] - up[0] > 0.1,
                    "{what}: the head of {i} from {up:?} to {least:?}"
                );
                assert!(
                    most[0] - least[0] < 2e-3 && most[1] - least[1] < 2e-3,
                    "{what}: the head of {i} moves while the bow is held, {least:?} to {most:?}"
                );
            }
            assert!(self.slid < 1e-3, "{what}: a foot slides {} under a bow", self.slid);
            // Nothing lands in the bow, or for a moment after it.
            let after = ended + BREATH as f64 - 0.03;
            let during: Vec<_> = d.landed.iter().filter(|l| l.at >= began && l.at <= after).collect();
            assert!(during.is_empty(), "{what}: blows land in the bow: {during:?}");
            if let Some(sound) = sound {
                assert!(
                    began - sound < 1.0,
                    "{what}: they bowed {:.2} s into the song",
                    began - sound
                );
                let before: Vec<_> = d.landed.iter().filter(|l| l.at > sound - 0.1 && l.at < began).collect();
                assert!(
                    before.is_empty(),
                    "{what}: blows land on the song's first sounds: {before:?}"
                );
            }
            if let Some(drums) = drums {
                let blow = |l: &&Landed| l.voice == 0 && !matches!(l.out, "void" | "form" | "fall" | "slam");
                let next = d.landed.iter().filter(blow).find(|l| l.at > ended);
                assert!(
                    next.is_some_and(|l| l.at < ended.max(drums) + 4.0),
                    "{what}: after the bow, which ended at {ended:.2}, the first blow on a kick is {next:?}"
                );
            }
        }
    }

    /// When a song begins the two bow to each other, and then fight: where
    /// it is the first music heard, or comes after a silence, or is another
    /// file loaded. Where it begins with a sound out of nothing, the bow
    /// comes before any blow. And it is the only bow they make before the
    /// drums play.
    #[test]
    fn they_bow_as_a_song_begins() {
        use Played::*;
        let fps = rate();
        for ahead in [true, false] {
            // What is played, when its song's first sound is (where it
            // comes out of nothing), and when the kicks are in from.
            let songs: [(&str, &[Played], Option<f64>, f64); 4] = [
                // The first music heard: the fight opens with the bow. (The
                // demo's kicks come in 7.75 seconds into it.)
                (
                    "the first song",
                    &[Nothing(1.5), Load, Nothing(0.2), Demo(11.5)],
                    Some(1.7),
                    9.45,
                ),
                // A silence in the music, and it goes on: that is a song
                // beginning too. (Known ahead, the last kick before it
                // sends one of them across the room.)
                (
                    "after a silence",
                    &[Stream, Demo(14.0), Nothing(2.5), Demo(7.5)],
                    Some(16.5),
                    0.0,
                ),
                // A file loaded when the last has only just ended.
                (
                    "the next file",
                    &[Stream, Demo(10.5), Nothing(0.5), Load, Nothing(0.2), Demo(7.0)],
                    Some(11.2),
                    0.0,
                ),
                // And one loaded over the last, in the middle of the fight.
                ("a file over another", &[Stream, Demo(10.5), Load, Demo(7.5)], None, 0.0),
            ];
            for (what, played, sound, drums) in songs {
                // (Music that is not known ahead comes from elsewhere:
                // nobody says that a file is loaded, and it is the silence
                // that tells of a song.)
                if !ahead && what.contains("file") {
                    continue;
                }
                let mut bows = Bows::at(fps);
                let d = concert(ahead, played, fps, 0.0, |_, d, a| bows.see(d, a));
                bows.judge(&d, &format!("ahead {ahead} at {fps}, {what}"), sound, Some(drums));
            }
        }

        // Having bowed to each other they go on to their forms, where the
        // tune plays alone, and not to the bows a quiet passage's forms
        // open with: not even after a pause in the tune. (One is made of it
        // here: as if the last form were five seconds ago.)
        let mut bows = Bows::at(fps);
        let mut paused = None;
        let played = [Nothing(1.5), Load, Nothing(0.2), Demo(7.0)];
        let d = concert(true, &played, fps, 0.0, |_, d, a| {
            if paused.is_none() && bows.ended.is_some_and(|ended| d.clock > ended + 0.3) {
                d.since_form = 5.0;
                paused = Some(d.clock);
            }
            bows.see(d, a);
        });
        let paused = paused.unwrap_or(f64::MAX);
        let forms: Vec<Mv> = d
            .landed
            .iter()
            .filter(|l| l.out == "form" && l.at > paused)
            .map(|l| l.mv)
            .collect();
        assert!(
            forms.len() >= 2 && !forms.contains(&Mv::Bow),
            "at {fps}, after the bow they show {forms:?}"
        );
    }

    /// A song told of in the middle of a fight stops it, whatever the two
    /// were doing, and they bow as soon as both are on their feet: at a
    /// moment like any other, with one of them in the air, with the room
    /// rolling, with a blow on its way (which is off) or all but landed
    /// (which lands), and with one of them knocked down.
    #[test]
    fn they_stop_the_fight_to_bow() {
        use Played::*;
        let fps = rate();
        for ahead in [true, false] {
            type When = fn(&Duel) -> bool;
            // (A blow of one of them, both on their feet, from so long
            // before it lands to so long before.)
            fn blow(d: &Duel, from: f32, to: f32) -> bool {
                d.f.iter().all(|f| f.flight.is_none() && !f.down())
                    && d.f
                        .iter()
                        .any(|f| f.act.strikes && f.act.blow.is_some() && (from..to).contains(&f.act.until))
            }
            // What the two are doing as the song is told of: looked for
            // from so many seconds in, for so many. (One of them in the air
            // is a rarer thing where the music is guessed.)
            let moments: [(&str, f64, f64, When); 5] = [
                ("in the fight", 10.5, 4.0, |_| true),
                ("with one in the air", 9.9, 8.0, |d| {
                    d.drop.is_none() && d.f.iter().any(|f| f.flight.is_some() && !f.down())
                }),
                // (The roll the drums come in with.)
                ("with the room rolling", 6.0, 4.0, |d| d.drop.is_some_and(|r| r.leapt)),
                ("with a blow on its way", 11.0, 4.0, |d| blow(d, 0.15, 0.3)),
                ("with a blow landing", 11.0, 4.0, |d| blow(d, 0.02, 0.1)),
            ];
            for (what, after, within, when) in moments {
                let mut bows = Bows::at(fps);
                let mut said = None;
                let played = [Stream, Demo((after + within) as f32 + 9.5)];
                let d = concert(ahead, &played, fps, 0.0, |_, d, a| {
                    if said.is_none() && d.clock >= after && when(d) {
                        a.expect_song();
                        said = Some(d.clock);
                    }
                    bows.see(d, a);
                });
                let what = format!("ahead {ahead} at {fps}, {what}");
                let said = said.unwrap_or_else(|| panic!("{what}: never so"));
                assert!(said < after + within, "{what}: only at {said:.2}");
                bows.judge(&d, &what, None, Some(0.0));
                // (The blow that was on its way never landed, and the one
                // that had all but landed did.)
                let began = bows.began.unwrap_or(f64::MAX);
                let lands = d.landed.iter().filter(|l| l.at > said && l.at < began).count();
                if what.ends_with("on its way") {
                    assert_eq!(lands, 0, "{what}: it landed");
                } else if what.ends_with("landing") {
                    assert_eq!(lands, 1, "{what}: {lands} landed");
                }
            }

            // With one of them knocked down (as a blow that puts it on its
            // back does it, whatever the fight happens to hold at this
            // frame rate): thrown, and lying where it fell.
            for lying in [false, true] {
                let mut bows = Bows::at(fps);
                let (mut down, mut said) = (None, false);
                let d = concert(ahead, &[Stream, Demo(21.0)], fps, 0.0, |_, d, a| {
                    let up = |f: &Fighter| f.flight.is_none() && !f.down();
                    let clear = d.drop.is_none() && d.blows.iter().all(|b| b.landed || b.until > 0.3);
                    if down.is_none() && d.clock >= 10.5 && clear && d.f.iter().all(up) {
                        // (The one with the more room behind it.)
                        let behind = |k: usize| LIE - sign(d.f[k].x - d.f[1 - k].x) * d.f[k].x;
                        let k = usize::from(behind(1) > behind(0));
                        let dir = sign(d.f[k].x - d.f[1 - k].x);
                        let f = &mut d.f[k];
                        let back = (LIE - dir * f.x).clamp(0.0, 0.3);
                        f.thrown(dir * back / 0.4, 0.5 * GRAVITY * 0.4, true);
                        f.stun = 0.4 + 0.7;
                        down = Some(k);
                    }
                    if !said && down.is_some_and(|k| !lying || d.f[k].lying > 0.0) {
                        a.expect_song();
                        said = true;
                    }
                    bows.see(d, a);
                });
                let what = format!(
                    "ahead {ahead} at {fps}, with one {}",
                    if lying { "on its back" } else { "thrown" }
                );
                assert!(said, "{what}: never so");
                bows.judge(&d, &what, None, Some(0.0));
            }
        }

        // And with one of them sent across the room by the last blow before
        // the drums fall silent, the two moving slowly: they bow in the
        // silence.
        let mut bows = Bows::at(fps);
        let mut said = false;
        let d = concert(true, &[Stream, Demo(14.0), Nothing(6.0)], fps, 0.0, |_, d, a| {
            if !said && d.clock >= 13.0 && d.slow > 0.0 && d.f.iter().any(|f| f.down()) {
                a.expect_song();
                said = true;
            }
            bows.see(d, a);
        });
        let what = format!("at {fps}, with one sent flying");
        assert!(said, "{what}: never so");
        bows.judge(&d, &what, None, None);
    }

    /// A new song is a new fight: the room rolls with its phrases, counted
    /// from the kick its drums come in on, and not with those of the song
    /// before.
    #[test]
    fn the_room_rolls_with_the_new_songs_phrases() {
        use Played::*;
        let fps = rate();
        // (The demo's phrases are of 15.5 seconds, and its drums come in
        // 7.75 seconds into it.)
        let phrase = 15.5;
        let rolls = |d: &Duel| -> Vec<f64> {
            d.landed
                .iter()
                .filter(|l| l.mv == Mv::Leap && l.out == "slam")
                .map(|l| l.at)
                .collect()
        };
        for ahead in [true, false] {
            // The first song, after a silence: the fight that follows the
            // bow is the one there is without it (see
            // `the_room_rolls_with_every_phrase`), that much later. The
            // drums' coming in rolls the room, and so does every phrase
            // counted from there.
            let began = 1.7;
            let d = concert(
                ahead,
                &[Nothing(1.5), Load, Nothing(0.2), Demo(41.3)],
                fps,
                0.0,
                |_, _, _| {},
            );
            let rolls_first = rolls(&d);
            eprintln!("ahead {ahead} at {fps}, the first song: the room rolls at {rolls_first:.2?}");
            assert_eq!(rolls_first.len(), 3, "{rolls_first:.2?}");
            // (Guessed, the two come down a kick or two after the drums
            // have come in.)
            let entry = rolls_first[0] - (began + 7.75);
            assert!(
                if ahead {
                    entry.abs() < 0.15
                } else {
                    entry > 0.0 && entry < 2.0
                },
                "{rolls_first:.2?}"
            );
            for (at, line) in rolls_first[1..].iter().zip([23.25, 38.75]) {
                assert!(
                    (at - (began + line)).abs() < 0.15,
                    "no roll at {line}: {rolls_first:.2?}"
                );
            }

            // And a song told of in the middle of another, whose drums go
            // on through it: the room does not roll on the line of the song
            // before (23.25), but a phrase after the bar that the new
            // song's first kick was in, and a phrase after that.
            let (mut kicks, mut was): (Vec<f64>, f32) = (Vec::new(), 0.0);
            let mut told = None;
            let d = concert(ahead, &[Stream, Demo(54.0)], fps, 0.0, |_, d, a| {
                if a.onsets[0].count > was {
                    kicks.push(d.clock - a.onsets[0].ages[0] as f64);
                }
                was = a.onsets[0].count;
                if told.is_none() && d.clock >= 20.0 {
                    a.expect_song();
                    told = Some(d.clock);
                }
            });
            let rolls_next = rolls(&d);
            // (A kick as the song is told of is its first.)
            let first = kicks.iter().copied().find(|&k| k > 20.0 - 0.25).unwrap_or(f64::MAX);
            eprintln!(
                "ahead {ahead} at {fps}, a song in the middle of another: the room rolls at {rolls_next:.2?}, \
                 the song's first kick at {first:.2}"
            );
            let after: Vec<f64> = rolls_next.iter().copied().filter(|&at| at > 20.0).collect();
            assert_eq!(rolls_next.len() - after.len(), 1, "{rolls_next:.2?}");
            assert_eq!(after.len(), 2, "{rolls_next:.2?}");
            // (The line is the bar's: up to a beat from the kick's own.)
            assert!((after[0] - (first + phrase)).abs() < 0.65, "{rolls_next:.2?}");
            assert!((after[1] - after[0] - phrase).abs() < 0.15, "{rolls_next:.2?}");
        }
    }

    /// One bow is made to a song, or none. Another song told of while the
    /// two bow changes nothing of the bow they are making, and brings no
    /// second; nor does a file sought in while they bow. And a bow that
    /// cannot be made is given up: with one of them kept out of its guard
    /// for longer than the bow waits (here stunned, as by blow after blow),
    /// the fight goes on without it.
    #[test]
    fn they_bow_once_or_not_at_all() {
        use Played::*;
        let fps = rate();
        let blow = |l: &&Landed| l.voice == 0 && !matches!(l.out, "void" | "form" | "fall" | "slam");
        for ahead in [true, false] {
            let what = format!("ahead {ahead} at {fps}, with another song hard on the first");
            let mut bows = Bows::at(fps);
            let (mut said, mut again) = (false, None);
            let d = concert(ahead, &[Stream, Demo(20.0)], fps, 0.0, |_, d, a| {
                let bowing = d.salute.is_some() || d.f.iter().any(|f| f.act.mv == Mv::Salute);
                if !said && d.clock >= 10.5 {
                    a.expect_song();
                    said = true;
                } else if again.is_none() && bows.began.is_some_and(|began| d.clock > began + 1.0) {
                    a.expect_song();
                    again = Some(a.form.songs);
                } else if bows.ended.is_some() {
                    // (Both were told of.)
                    assert!(again.is_some_and(|songs| a.form.songs > songs), "{what}: {again:?}");
                    assert!(!bowing, "{what}: they bow again at {:.2}", d.clock);
                }
                bows.see(d, a);
            });
            bows.judge(&d, &what, None, Some(0.0));

            let what = format!("ahead {ahead} at {fps}, with one kept out of its guard");
            let (mut said, mut waits, mut over) = (None, None, None);
            let d = concert(ahead, &[Stream, Demo(21.0)], fps, 0.0, |_, d, a| {
                if said.is_none() && d.clock >= 10.5 {
                    a.expect_song();
                    said = Some(d.clock);
                }
                let Some(said) = said else { return };
                if d.clock < said + PATIENCE as f64 + 0.5 {
                    d.f[0].stun = d.f[0].stun.max(0.2);
                }
                assert!(
                    d.f.iter().all(|f| f.act.mv != Mv::Salute),
                    "{what}: they bow at {:.2}",
                    d.clock
                );
                if d.salute.is_some() {
                    waits.get_or_insert(d.clock);
                } else if waits.is_some() {
                    over.get_or_insert(d.clock);
                }
            });
            let (Some(waits), Some(over)) = (waits, over) else {
                panic!("{what}: the bow waited from {waits:?} to {over:?}");
            };
            assert!(
                (over - waits - PATIENCE as f64).abs() < 0.1,
                "{what}: given up after {:.2} s",
                over - waits
            );
            // (No blow while it waited, once what was landing had landed;
            // and the fight is taken up after.)
            let during = d.landed.iter().filter(|l| l.at > waits + 1.0 && l.at <= over).count();
            assert_eq!(during, 0, "{what}: blows land while the bow waits");
            let next = d.landed.iter().filter(blow).find(|l| l.at > over);
            assert!(
                next.is_some_and(|l| l.at < over + 4.5),
                "{what}: after the bow was given up at {over:.2}, the first blow on a kick is {next:?}"
            );
        }

        // And a file sought in while the two bow: what was planned is off,
        // and the bow is made to its end all the same.
        let what = format!("at {fps}, with the file sought in as they bow");
        let mut bows = Bows::at(fps);
        let mut said = false;
        let sought = 12.2;
        let d = concert(true, &[Stream, Demo(sought), Stream, Demo(8.0)], fps, 0.0, |_, d, a| {
            if !said && d.clock >= 10.5 {
                a.expect_song();
                said = true;
            }
            bows.see(d, a);
        });
        let then = sought as f64;
        assert!(
            bows.began.is_some_and(|began| began < then) && bows.ended.is_some_and(|ended| ended > then),
            "{what}: they bowed from {:?} to {:?}",
            bows.began,
            bows.ended
        );
        bows.judge(&d, &what, None, Some(0.0));
    }

    /// Nobody bows while the song goes on: not through the demo played
    /// from its first sound, which is no song beginning; not where a file
    /// is sought in; and not for a song that began before the Duel was
    /// listening.
    #[test]
    fn nobody_bows_while_the_song_goes_on() {
        use Played::*;
        let fps = rate();
        for ahead in [true, false] {
            let mut songs = 0.0f32;
            let bows = |d: &Duel| d.salute.is_some() || d.f.iter().any(|f| f.act.mv == Mv::Salute);
            fight(ahead, 30.0, fps, |frame, d, a| {
                songs = songs.max(a.form.songs);
                assert!(!bows(d), "frame {frame}: a bow, ahead {ahead}");
            });
            assert_eq!(songs, 0.0, "a song began in the demo");
            let sought = [Stream, Demo(12.0), Stream, Demo(8.0)];
            concert(ahead, &sought, fps, 0.0, |frame, d, a| {
                songs = songs.max(a.form.songs);
                assert!(
                    !bows(d),
                    "frame {frame}: a bow where the file is sought in, ahead {ahead}"
                );
            });
            assert_eq!(songs, 0.0, "a song began where the file was sought in");
            let late = [Nothing(1.5), Load, Demo(18.0)];
            concert(ahead, &late, fps, 4.0, |frame, d, a| {
                songs = songs.max(a.form.songs);
                assert!(
                    !bows(d),
                    "frame {frame}: a bow for a song begun before it listened, ahead {ahead}"
                );
            });
            assert_eq!(songs, 1.0, "songs begun");
        }
    }

    /// A pause is no silence, and what sounds after it no song: while the
    /// stream stands still the two hold as they are, and what they had
    /// planned lands as it goes on, as it would have with no pause. However
    /// long the pause is: short, or long, or just so long that the analyzer
    /// calls it a silence as the music goes on.
    #[test]
    fn the_fight_holds_through_a_pause() {
        use Played::*;
        let fps = rate();
        // The fight to `at` and on, with the music paused there for so many
        // frames of the picture. With it: what was planned a moment before
        // (who is to strike, with what, and when by the driver's clock);
        // how many frames into the pause the analyzer called it a silence,
        // if it did; and whether it only did so once the music went on.
        let play = |at: f32, pause: usize| {
            let what = format!("at {fps}, paused at {at} for {pause} frames");
            let mark = (at * fps) as usize - 2;
            let (mut planned, mut called, mut late) = (Vec::new(), None, false);
            let (mut last, mut stood, mut idle) = (0, 0, 0.0);
            let mut played = vec![Stream, Demo(at), Demo(1.5)];
            if pause > 0 {
                played.insert(2, Pause(pause as f32 / fps));
            }
            let d = concert(true, &played, fps, 0.0, |frame, d, a| {
                if frame == mark {
                    let coming = d.blows.iter().filter(|b| !b.landed && b.at.is_none() && b.until > 0.02);
                    planned.extend(coming.map(|b| (b.by, b.mv, d.clock + b.until as f64)));
                }
                let now = a.ahead.as_ref().map_or(0, |s| s.now);
                let still = frame > mark && now <= last;
                stood += still as usize;
                if frame > mark && idle < 0.5 && a.idle >= 0.5 {
                    called.get_or_insert(stood);
                    late |= !still;
                }
                (last, idle) = (now, a.idle);
                assert_eq!(a.form.songs, 0.0, "{what}: a song began");
                assert!(
                    d.salute.is_none() && d.f.iter().all(|f| f.act.mv != Mv::Salute),
                    "{what}: a bow at {:.2}",
                    d.clock
                );
            });
            (d, planned, called, late)
        };
        let lands = |d: &Duel, by: usize, mv: Mv, at: f64| {
            d.landed
                .iter()
                .any(|l| l.by == by && l.mv == mv && (l.at - at).abs() < 0.025)
        };
        let (mut held, mut lately) = (0, 0);
        for (at, short, long) in [(8.9f32, 0.5f32, 3.0f32), (10.5, 1.0, 5.0)] {
            let (plain, planned, ..) = play(at, 0);
            // (The long one tells how long the analyzer takes.)
            let long = (long * fps) as usize;
            let first = play(at, long);
            let called = first.2.expect("the analyzer called a long pause no silence");
            let rest = [(short * fps) as usize, called - 1, called - 2].map(|pause| (pause, play(at, pause)));
            for (pause, (d, again, own, late)) in std::iter::once((long, first)).chain(rest) {
                let what = format!("at {fps}, paused at {at} for {pause} frames");
                lately += late as usize;
                assert_eq!(planned, again, "{what}: what was planned");
                let (at, long) = (at as f64, pause as f64 / fps as f64);
                eprintln!(
                    "{what}: {} blows planned; the analyzer calls it a silence {}",
                    planned.len(),
                    match own {
                        Some(_) if late => "as the music goes on".to_string(),
                        Some(frames) => format!("{frames} frames into it"),
                        None => "never".to_string(),
                    }
                );
                for &(by, mv, when) in &planned {
                    if lands(&plain, by, mv, when) {
                        held += 1;
                        assert!(
                            lands(&d, by, mv, when + long),
                            "{what}: the {mv:?} of {by} that was to land at {when:.2} did not, after the pause: {:.2?}",
                            d.landed
                                .iter()
                                .filter(|l| l.at > at)
                                .map(|l| (l.by, l.mv, l.at))
                                .collect::<Vec<_>>()
                        );
                    }
                }
                // Nothing lands while it is paused, once what was landing
                // has.
                let during: Vec<_> = d
                    .landed
                    .iter()
                    .filter(|l| l.at > at + 0.5 && l.at <= at + long)
                    .collect();
                assert!(during.is_empty(), "{what}: blows land in the pause: {during:?}");
            }
        }
        assert!(held >= 8, "only {held} blows were planned where the music paused");
        // (At the displays' rates a frame of the picture brings the analyzer
        // too little of the music to hear that it has gone on: there it
        // calls a pause of just that length a silence in the frame after.)
        if fps >= 144.0 {
            assert!(
                lately >= 1,
                "the analyzer called no pause a silence as the music went on"
            );
        }
    }

    /// Prints how the fight over the demo moves: how near each other the two
    /// stand, how they hold themselves, how much a foot on the ground slides,
    /// how suddenly anything of them moves, and how a blow arrives and is
    /// held. What to compare when the motion is changed.
    ///   cargo test --locked motion_report -- --ignored --nocapture
    #[test]
    #[ignore = "prints numbers to compare"]
    fn motion_report() {
        let fps = 120.0f32;
        let var = |name: &str, or: f32| -> f32 { std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(or) };
        let (from, to) = (var("BUTTERCANDY_FROM", 8.0), var("BUTTERCANDY_TO", 54.0));
        let (trace, who) = (var("BUTTERCANDY_TRACE", -1.0), var("BUTTERCANDY_WHO", 0.0) as usize);
        let pct = |v: &mut Vec<f32>, p: f32| -> f32 {
            if v.is_empty() {
                return 0.0;
            }
            v.sort_by(|a, b| a.total_cmp(b));
            v[((v.len() - 1) as f32 * p) as usize]
        };
        let mut gaps = Vec::new();
        let (mut frames, mut overlap, mut still) = (0usize, 0usize, 0usize);
        let (mut leans, mut stances, mut spans) = (Vec::new(), Vec::new(), Vec::new());
        let mut slide = 0.0f32;
        let (mut speeds, mut jerks) = (Vec::new(), Vec::new());
        let mut was: Option<[Joints; 2]> = None;
        let mut pops: Vec<(f32, String)> = Vec::new();
        let (mut squeezes, mut rushed): (Vec<f32>, Vec<String>) = (Vec::new(), Vec::new());
        let mut fast = [[0.0f32; JOINTS]; 2];
        let mut stood = [[None::<f32>; 2]; 2];
        // Every frame: when, the end of each one's striking limb, its head and
        // where it stands.
        type Seen = (f64, [Option<V2>; 2], [V2; 2], [f32; 2]);
        let mut seen: Vec<Seen> = Vec::new();
        let d = fight(true, to, fps, |frame, d, _| {
            if (frame as f32) < from * fps {
                return;
            }
            frames += 1;
            let f = &d.f;
            // (BUTTERCANDY_TRACE: one of them, frame by frame, for a tenth
            // of a second from this time on.)
            if (d.clock as f32) >= trace && (d.clock as f32) < trace + var("BUTTERCANDY_FOR", 0.1) {
                let f = &f[who];
                let leg = var("BUTTERCANDY_LEG", 1.0) as usize;
                eprintln!(
                    "{:.3} {:?} t {:.3} age {:.3} jolt {:.3} pop {:.3} stun {:.2} next {} sq {:.2} x {:.3} facing {} turn {:.2} yaw {:.2} hip {:.3} {:.3} head {:.3} {:.3} knee {:.3} {:.3} ankle {:.3} {:.3} plant {} grip {:.2} foot {:.3} t {:.2} leg {:.2} {:.2} hipy {:.3}",
                    d.clock,
                    f.act.mv,
                    -f.act.until,
                    f.act.age,
                    f.jolt,
                    f.pop,
                    f.stun,
                    f.next.len(),
                    f.act.squeeze,
                    f.x,
                    f.facing,
                    f.turn,
                    f.pose.0[YAW],
                    f.j[HIP][0],
                    f.j[HIP][1],
                    f.j[HEAD][0],
                    f.j[HEAD][1],
                    f.j[KNEE[leg]][0],
                    f.j[KNEE[leg]][1],
                    f.j[ANKLE[leg]][0],
                    f.j[ANKLE[leg]][1],
                    f.plant[leg],
                    f.feet[leg].grip,
                    f.feet[leg].x(),
                    f.feet[leg].t,
                    f.pose.0[crate::gfx::figure::LEGS + 2 * leg],
                    f.pose.0[crate::gfx::figure::LEGS + 2 * leg + 1],
                    f.pose.0[HIP_Y],
                );
            }
            seen.push((
                d.clock,
                [f[0].end(), f[1].end()],
                [f[0].j[HEAD], f[1].j[HEAD]],
                [f[0].x, f[1].x],
            ));
            let up = |f: &Fighter| f.flight.is_none() && !f.down();
            if up(&f[0]) && up(&f[1]) {
                gaps.push((f[0].x - f[1].x).abs());
                let wide = |f: &Fighter| {
                    let xs = [
                        f.j[HIP][0],
                        f.j[CHEST][0],
                        f.j[NECK_AT][0],
                        f.j[HEAD][0] - HEAD_R,
                        f.j[HEAD][0] + HEAD_R,
                    ];
                    (
                        xs.iter().copied().fold(9.0, f32::min),
                        xs.iter().copied().fold(-9.0, f32::max),
                    )
                };
                let (a, b) = (wide(&f[0]), wide(&f[1]));
                if a.0 < b.1 && b.0 < a.1 {
                    overlap += 1;
                }
            }
            let mut quiet = true;
            for (k, f) in f.iter().enumerate() {
                if f.act.strikes && f.act.age <= 1.5 / fps {
                    let m = f.act.mv.get();
                    squeezes.push(f.act.squeeze);
                    if f.act.squeeze < 0.9 * m.squeeze {
                        rushed.push(format!(
                            "{:.2} {:?} by {k} in {:.0}% of its time",
                            d.clock,
                            f.act.mv,
                            f.act.squeeze * 100.0
                        ));
                    }
                }
                if up(f) {
                    let spine = sub(f.j[NECK_AT], f.j[HIP]);
                    leans.push(spine[0].atan2(spine[1]).abs().to_degrees());
                    stances.push((f.j[ANKLE[0]][0] - f.j[ANKLE[1]][0]).abs());
                    let xs = f.j.iter().map(|q| q[0]);
                    spans.push(xs.clone().fold(-9.0, f32::max) - xs.fold(9.0, f32::min));
                }
                for i in 0..2 {
                    let on =
                        f.plant[i] && f.flight.is_none() && f.feet[i].t >= 1.0 && f.feet[i].grip >= 1.0 && !f.down();
                    let x = f.j[ANKLE[i]][0];
                    if let (true, Some(x0)) = (on, stood[k][i]) {
                        slide += (x - x0).abs();
                    }
                    stood[k][i] = on.then_some(x);
                }
                if let Some(was) = &was {
                    let mut most = 0.0f32;
                    let mut which = 0;
                    for (i, q) in f.j.iter().enumerate() {
                        let v = dist(*q, was[k][i]) * fps;
                        // (Turned round, it is another way round in a frame.)
                        if f.turn.abs() < 0.3 {
                            jerks.push((v - fast[k][i]).abs() * fps);
                            speeds.push(v);
                            if v > most {
                                which = i;
                            }
                        }
                        fast[k][i] = v;
                        most = most.max(v);
                    }
                    if most > 0.08 {
                        quiet = false;
                    }
                    if f.turn.abs() < 0.3 && most > 14.0 {
                        pops.push((
                            most,
                            format!(
                                "{:.2}: joint {which} of {k} at {most:.0} a second, in {:?} at {:.3} (age {:.3}), flight {}, plant {:?}, grip {:.2} {:.2}, held {}",
                                d.clock,
                                f.act.mv,
                                -f.act.until,
                                f.act.age,
                                f.flight.is_some(),
                                f.plant,
                                f.feet[0].grip,
                                f.feet[1].grip,
                                f.jolt > 0.0
                            ),
                        ));
                    }
                }
            }
            if quiet {
                still += 1;
            }
            was = Some([f[0].j, f[1].j]);
        });
        let n = frames.max(1) as f32;
        let secs = n / fps;
        eprintln!("over {secs:.0} s at {fps} frames a second:");
        eprintln!(
            "  apart: median {:.2}, a tenth of the time under {:.2}; under 0.30 for {:.0}% of it; bodies over each other {:.0}%",
            pct(&mut gaps, 0.5),
            pct(&mut gaps, 0.1),
            100.0 * gaps.iter().filter(|g| **g < 0.3).count() as f32 / gaps.len().max(1) as f32,
            100.0 * overlap as f32 / gaps.len().max(1) as f32
        );
        eprintln!(
            "  held: spine {:.0} degrees off upright at the median, {:.0} at the 90th; feet {:.2} apart; {:.2} wide",
            pct(&mut leans, 0.5),
            pct(&mut leans, 0.9),
            pct(&mut stances, 0.5),
            pct(&mut spans, 0.5)
        );
        eprintln!(
            "  feet on the ground slide {:.2} a second; nothing moves for {:.0}% of the time",
            slide / secs,
            100.0 * still as f32 / n
        );
        eprintln!(
            "  joints: speed median {:.2}, 99th {:.1}, most {:.1}; change of speed 99th {:.0}, 99.9th {:.0}, most {:.0} a second",
            pct(&mut speeds, 0.5),
            pct(&mut speeds, 0.99),
            pct(&mut speeds, 1.0),
            pct(&mut jerks, 0.99),
            pct(&mut jerks, 0.999),
            pct(&mut jerks, 1.0)
        );
        // The blows begun with less time than they take.
        eprintln!(
            "  {} blows begun: in {:.0}% of their time at the median, {:.0}% at the 10th; {} in less than they can be: {}",
            squeezes.len(),
            pct(&mut squeezes, 0.5) * 100.0,
            pct(&mut squeezes, 0.1) * 100.0,
            rushed.len(),
            rushed.join("; ")
        );
        // The most sudden moves, and what was being done.
        pops.sort_by(|a, b| b.0.total_cmp(&a.0));
        if std::env::var("BUTTERCANDY_POPS").is_ok() {
            eprintln!("  {} frames with a joint faster than 14 a second:", pops.len());
            for (_, what) in pops.iter().take(24) {
                eprintln!("    {what}");
            }
        } else {
            eprintln!("  {} frames with a joint faster than 14 a second", pops.len());
        }
        // The blows: how far the limb came in the twentieth of a second
        // before it landed, how far it went in the twelfth after, and how
        // far the head of the one it landed on went in the tenth after.
        let at = |t: f64| seen.iter().position(|s| s.0 >= t);
        let (mut came, mut went, mut head) = (Vec::new(), Vec::new(), Vec::new());
        for l in &d.landed {
            if !matches!(l.out, "block" | "clash" | "hit" | "heavy") {
                continue;
            }
            let (Some(i0), Some(i), Some(i1), Some(i2)) = (at(l.at - 0.05), at(l.at), at(l.at + 0.083), at(l.at + 0.1))
            else {
                continue;
            };
            if let (Some(a), Some(b), Some(c)) = (seen[i0].1[l.by], seen[i].1[l.by], seen[i1].1[l.by]) {
                // (Less how far the one who struck was carried meanwhile.)
                came.push(dist(a, b));
                went.push(dist(b, c));
                if std::env::var("BUTTERCANDY_POPS").is_ok() && dist(b, c) > 0.06 {
                    eprintln!(
                        "    {:.2}: {:?} ({}) by {} goes {:.2} after it lands",
                        l.at,
                        l.mv,
                        l.out,
                        l.by,
                        dist(b, c)
                    );
                }
            }
            if matches!(l.out, "hit" | "heavy") {
                let o = 1 - l.by;
                head.push(dist(seen[i].2[o], seen[i2].2[o]));
            }
        }
        eprintln!(
            "  {} blows: the limb comes {:.2} in the 50 ms before (least {:.2}), goes {:.2} in the 83 ms after (most {:.2}); a head struck goes {:.2} in 100 ms",
            came.len(),
            pct(&mut came, 0.5),
            pct(&mut came, 0.1),
            pct(&mut went, 0.5),
            pct(&mut went, 0.9),
            pct(&mut head, 0.5)
        );
        // How often a blow is the same as one of the two before it.
        let moves: Vec<Mv> = d
            .landed
            .iter()
            .filter(|l| l.voice == 0 && l.out != "void")
            .map(|l| l.mv)
            .collect();
        let again = moves.windows(3).filter(|w| w[2] == w[1] || w[2] == w[0]).count();
        let kinds: std::collections::HashSet<_> = moves.iter().collect();
        eprintln!(
            "  the kick's blows: {} of {} kinds; {:.0}% the same as one of the two before",
            moves.len(),
            kinds.len(),
            100.0 * again as f32 / moves.len().saturating_sub(2).max(1) as f32
        );
    }

    /// Saves the fight over the demo as strips of frames, a twelfth of a
    /// second apart, to the folder named by BUTTERCANDY_SHEETS; with
    /// BUTTERCANDY_GUESSED, as it is fought when the music is not known
    /// ahead. With BUTTERCANDY_SONG, a song begins that many seconds in (as
    /// when a file is loaded), and with BUTTERCANDY_SILENCE the demo comes
    /// after that many seconds of nothing, which makes a song of it: to
    /// look at the bow.
    #[test]
    #[ignore = "draws pictures to look at"]
    fn fight_sheets() {
        let Some(dir) = sheets() else { return };
        std::fs::create_dir_all(&dir).unwrap();
        let var = |name: &str, or: f32| -> f32 { std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(or) };
        let fps = 60.0;
        let from = var("BUTTERCANDY_FROM", 8.0);
        let every = var("BUTTERCANDY_EVERY", 5.0) as usize;
        let cols = var("BUTTERCANDY_COLS", 12.0) as usize;
        let zoom = var("BUTTERCANDY_ZOOM", 1.0);
        let rows = var("BUTTERCANDY_ROWS", if cols > 8 { 6.0 } else { 4.0 }) as usize;
        let w = 3600 / cols;
        let h = w * 19 / 30;
        let mut sheet = Sheet::new(cols * w, rows * h);
        let first = (from * fps) as usize;
        let mut draw = |frame: usize, d: &Duel| {
            if frame < first || !(frame - first).is_multiple_of(every) {
                return;
            }
            let n = (frame - first) / every;
            if n >= cols * rows {
                return;
            }
            let (col, row) = (n % cols, n / cols);
            // (BUTTERCANDY_ZOOM: this many times nearer, about the two
            // of them.)
            let scale = w as f32 * 0.466 * zoom;
            let seen = 1.0 / zoom;
            let mid = (0.5 * (d.f[0].x + d.f[1].x)).clamp(seen - 1.0, 1.0 - seen);
            let origin = [
                (col * w) as f32 + w as f32 / 2.0 - mid * scale,
                (row * h) as f32 + 0.43 * scale / zoom,
            ];
            let at = |p: V2| [origin[0] + p[0] * scale, origin[1] - (p[1] + 1.0 - 0.65 / zoom) * scale];
            // The floor and the walls.
            sheet.line(at([-1.0, FLOOR]), at([1.0, FLOOR]), 0.5, [70, 70, 90]);
            for x in [-1.0, 1.0] {
                sheet.line(at([x, FLOOR]), at([x, FLOOR + 0.8]), 0.5, [70, 70, 90]);
            }
            for (k, f) in d.f.iter().enumerate() {
                let color = if k == 0 { [240, 240, 250] } else { [250, 190, 120] };
                let o = at([0.0, 0.0]);
                // (Held by a blow, it is drawn brighter.)
                let color = if f.jolt > 0.0 {
                    color
                } else {
                    color.map(|c| (c as f32 * 0.86) as u8)
                };
                sheet.figure(&f.j, o, scale, color);
                if f.blade > 0.1 {
                    let hand = f.j[HAND[1]];
                    sheet.line(
                        at(hand),
                        at(add(hand, mul(f.way, BLADE * f.blade))),
                        1.0,
                        [120, 220, 255],
                    );
                }
            }
            for o in &d.orbs {
                sheet.ring(at(o.at), 4.0, 1.0, [255, 255, 160]);
            }
            for x in &d.fx {
                if x.age < 0.09 {
                    let color = match x.voice as i32 {
                        0 => [255, 80, 80],
                        1 => [80, 255, 120],
                        2 => [90, 160, 255],
                        _ => [150, 150, 150],
                    };
                    sheet.ring(at(x.at), 6.0 + 30.0 * x.size, 1.2, color);
                }
            }
        };
        let ahead = std::env::var("BUTTERCANDY_GUESSED").is_err();
        let seconds = from + (cols * rows * every) as f32 / fps + 0.2;
        let (song, silence) = (var("BUTTERCANDY_SONG", -1.0), var("BUTTERCANDY_SILENCE", 0.0));
        let songs = song >= 0.0 || silence > 0.0;
        if songs {
            use Played::*;
            let mut said = false;
            let played: &[Played] = if silence > 0.0 {
                &[Nothing(silence), Load, Demo(seconds - silence)]
            } else {
                &[Stream, Demo(seconds)]
            };
            concert(ahead, played, fps, 0.0, |frame, d, a| {
                if song >= 0.0 && !said && frame as f32 >= song * fps {
                    a.expect_song();
                    said = true;
                }
                draw(frame, d);
            });
        } else {
            fight(ahead, seconds, fps, |frame, d, _| draw(frame, d));
        }
        sheet.save(&dir.join(format!("{}-{from}.png", if songs { "song" } else { "fight" })));
    }
}
