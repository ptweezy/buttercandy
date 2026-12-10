// Orchestrion: a machine that plays the music by throwing balls at its
// instruments, each timed to land on its hit, on a stage at night.
//
// A brass tower stands on a stage of black mirror, in haze, under hard
// spotlights, with a lit curtain far behind whose color glides with the
// chords. Round the tower's middle winds a marimba, a brass tube under each
// bar and a felt hammer beneath it; at its foot is a funnel, a deep well with
// a spiral let into it; on its crown turns the pattern barrel, and above that
// sit a glass globe full of balls, the cannons it feeds and, on top of it
// all, a governor. In front on the left stands a copper kettledrum, on the
// right a snare on its stand; along the front of the stage lies a long
// fretted bass of four strings, and at the back stands an organ of twelve
// pipes.
//
// The machine has learned the drum pattern (see src/gfx/orchestrion.rs and
// conductor.rs), and it is pinned to the barrel: the crown turns once every
// two bars, and on its tracks for the drums (the kick's lowest, then the
// snare's and the hats') a pin stands wherever a hit is likely. As a pin
// passes its voice's finger the finger lifts and the voice's cannon fires,
// the ball timed to land on the hit the pin stands for; the instrument
// answers when the hit is heard. A hit it did not foresee, its own beater
// plays; a ball whose hit never comes lands dark. On the top track, the
// tune's, a pin is set as each note is heard, on the off-beat after it: as
// it passes the tune's finger, the carriage spits a ball.
//
// The balls go round, and every one of them is steel: it knocks into the
// others and into the machine as steel does (see balls.rs), so they clack,
// jostle and heap up. Spent ones roll round the funnel, faster as they sink,
// and drop through its throat into the trough round the column's foot,
// along which they roll down to the gate. The lift takes them in there, and
// four turning rods push them up a spiral of rails inside the glass column
// to the crown; they come up the riser in the middle of the globe and
// tumble out onto the heap in it, and from the globe they roll down rails to
// the mortar and the gun, which fire them again. While the globe is full the
// lift turns them out of a port in the column instead, round and round it
// down a spiral run and out along a chute that drops them into the funnel's
// edge, to roll round it past the carriage. The hats'
// pellets drop between the trough's rails, to the magazine that feeds the
// turret. The carriage feeds itself from the funnel: its ladle dips in for
// a ball rolling by, swings it up and tips it onto the tray that runs down
// to its mortar's breech.
//
// The five voices (see preset_header.wgsl and automata.wgsl):
//
//   voice  what it does                         where                color
//   -----  -----------------------------------  -------------------  ------
//   KICK   the mortar lobs a ball high onto     the kettledrum at    KICK
//          the kettledrum; its head sags under  the front on the
//          the hit and a ring of light runs     left, the biggest
//          out from where it fell; the drum     thing, and low
//          lights the stage and the air round
//          it
//   SNARE  the gun fires a ball down across to  the snare, at the    SNARE
//          the snare, swung toward the side     right, the throw
//          the snare sits between the           crossing the picture
//          speakers, and the head cracks with
//          a straight line of light
//   HATS   the turret round the globe hops      the ring of cymbals  HATS
//          pellets onto the cymbals on the      at the very top
//          side the hats sit between the
//          speakers, which sparkle and shiver
//   BASS   the strings ring as the bass line    the front edge of    BASS
//          swells: a glowing blur along the     the stage, the
//          string that sounds, stopped by a     lowest thing
//          finger that slides along the frets
//          to the note
//   TUNE   each note heard, the hammer under    under the marimba,   TUNE
//          its bar flicks up and plays it; the  higher round it as
//          carriage on the funnel's rim follows the pitch climbs;
//          the pitch round under the marimba,   and the organ at the
//          and on the off-beat after a note     back
//          spits a ball up onto its bar, to
//          ring it again a beat later; the bars
//          near it glow with the notes
//          sounding. The organ lights the
//          chord's three pipes, the root
//          brightest, and puffs them as it
//          comes; the key's tonic wears a crown
//
// Each instrument has a follow spot in its voice's color, which finds it
// while it plays and lets it go slowly once it stops.
//
// Scenery, in pal() colors or warm white, and dimmer than anything a voice
// lights: the curtain, the inlay of the stage and the chaser lamps round its
// rim (which step round with the beat), the funnel's enamel, the studio's
// spots and haze, the lantern in the globe, the glow in the glass column, and
// the spent balls once their light has gone. The clockwork keeps time: the
// barrel turns with the bars, and with it the pinion and flywheel it drives;
// the governor turns once every two beats, its balls flying out as the music
// fills.
//
// The camera (see camera.rs) holds one view of the whole machine, which the
// listener may turn and move. Its lens is focused on the middle of the
// machine, and what is nearer or farther blurs a little.
//
// Reactivity (uReact): the envelopes carry it; besides them the recoil of
// the cannons, the sag of the drum and the shiver of the cymbals are smaller
// below 1.
//
// It keeps state (see preset_header.wgsl) to smooth its edges. state()
// traces each pixel's ray through a slightly different place in the pixel
// every frame and blends what it finds into what it found before at the same
// point of the machine, followed as the camera (or the part) moves: in a few
// frames each pixel is the average over its whole area, so thin rods and far
// edges stand still instead of shimmering. The light the voices give is kept
// apart and blended faster, so that a hit still lands at once. show() blurs
// what is out of focus, and adds what must be sharp and up to the frame: the
// balls' trails and halos, and the light in the haze.

// ---- The layout (orchestrion.rs keeps a copy; a test compares them) --------
// Meters, y up; the tower on the axis x = z = 0, the front of the stage
// toward +z.

const GRAVITY: f32 = 16.0;
const KICK_HEAD: vec3f = vec3f(-2.55, 1.15, 2.0);
const KICK_R: f32 = 0.85;
const KICK_BEATER: vec2f = vec2f(-0.5, 0.0);
const MORTAR: vec3f = vec3f(-0.66, 4.82, 0.52);
const MORTAR_LEN: f32 = 0.62;
const SNARE_HEAD: vec3f = vec3f(2.75, 1.35, 1.3);
const SNARE_FACING: vec3f = vec3f(-0.38, 0.901, 0.21);
const SNARE_R: f32 = 0.36;
const GUN: vec3f = vec3f(0.74, 4.7, 0.34);
const GUN_LEN: f32 = 0.46;
const TURRET: vec3f = vec3f(0.0, 5.28, 0.0);
const TURRET_R: f32 = 0.62;
const CYMBAL_RING: f32 = 1.35;
const CYMBAL_R: f32 = 0.28;
const CYMBAL_ANGLES: array<f32, 6> = array(-150.0, -100.0, -10.0, 25.0, 115.0, 160.0);
const CYMBAL_HEIGHTS: array<f32, 6> = array(5.06, 5.16, 5.26, 5.26, 5.16, 5.06);
const CYMBAL_TIP: f32 = 0.12;
const CYMBAL_CANT: f32 = 0.36;
const CROWN_R: f32 = 0.72;
const CROWN_LOW: f32 = 4.1;
const CROWN_HIGH: f32 = 4.55;
const COLUMN_R: f32 = 0.42;
const BALL: f32 = 0.07;
const BAR_FIRST: f32 = -135.0;
const BAR_STEP: f32 = 7.5;
const BAR_LOW: f32 = 1.45;
const BAR_RISE: f32 = 0.0629;
const BAR_INNER: f32 = 0.75;
const BAR_LONGEST: f32 = 0.78;
const BAR_SHORTEST: f32 = 0.45;
const FUNNEL_RIM: f32 = 2.2;
const FUNNEL_RIM_Y: f32 = 1.2;
const FUNNEL_HOLE: f32 = 0.62;
const FUNNEL_HOLE_Y: f32 = 0.3;
const RIM_OUT: f32 = 0.035;
const RIM_UP: f32 = 0.07;
const TROUGH_Y: f32 = 0.18;
const TROUGH_SLOPE: f32 = 0.06;
const CARRIAGE_OUT: f32 = 2.1;
const CARRIAGE_UP: f32 = 0.3;
const LADLE_TURN: f32 = 0.22;
const LADLE_AXLE: vec2f = vec2f(2.09, 1.34);
const LADLE_ARM: f32 = 0.31;
const LADLE_DOWN: f32 = -2.662;
const LADLE_UP: f32 = -5.274;
const TRAY_FOOT: vec3f = vec3f(2.13, 1.41, 0.17);
const RUN_R: f32 = 0.6;
const RUN_TOP: f32 = 3.82;
const RUN_LOW: f32 = 1.6;
const RUN_TURNS: f32 = 2.25;
const RUN_END: f32 = 180.0;
const RUN_MAX: i32 = 16;
const RUN_RISE: f32 = 0.0737;
const PORT_DROP: f32 = 0.03;
const CHUTE_BENDS: vec2f = vec2f(0.3, 0.35);
const CHUTE_REACH: f32 = 1.93;
const CHUTE_DROP: f32 = 0.295;
const ORGAN_R: f32 = 4.1;
const ORGAN_FIRST: f32 = 210.0;
const ORGAN_STEP: f32 = -5.454545;
const NUT_X: f32 = -3.3;
const BRIDGE_X: f32 = 3.3;
const BALL_R: array<f32, 4> = array(0.07, 0.07, 0.045, 0.07);
const SLOTS: i32 = 96;
const MAX_BALLS: i32 = 192;
const MAX_FLIGHTS: i32 = 48;
const ARC_AT: i32 = 576;
const KICK_AT: i32 = 672;
const SNARE_AT: i32 = 676;
const CYMBAL_AT: i32 = 680;
const BAR_AT: i32 = 686;
const CAMERA_AT: i32 = 722;
const PATTERN_AT: i32 = 726;
const ORGAN_AT: i32 = 822;
const RUN_AT: i32 = 834;
const RAIL_AT: i32 = 850;
const LIFT_AT: i32 = 858;
const MISC_AT: i32 = 890;

// What only the shader needs.
const FUNNEL_K: f32 = (FUNNEL_RIM_Y - FUNNEL_HOLE_Y) / (1.0 / FUNNEL_HOLE - 1.0 / FUNNEL_RIM);
const BARS: i32 = 36;
const BAR_WIDTH: f32 = 0.085;
const BAR_THICK: f32 = 0.045;
// The felt hammer under each bar: how big, how far below the bar it rests,
// and how far to the side of the bar's middle line its stem runs (clear of
// the tube).
const HAMMER_R: f32 = 0.022;
const HAMMER_DROP: f32 = 0.05;
const HAMMER_SIDE: f32 = 0.048;
// The still flange under the barrel, which the marimba hangs from.
const FLANGE_R: f32 = 0.96;
const FLANGE_LOW: f32 = 4.03;
// The barrel's four tracks (the kick's lowest, then the snare's, the hats'
// and the tune's), the radius of its pins, and where round the tower each
// voice's finger reads its track (degrees).
const TRACKS: array<f32, 4> = array(4.21, 4.3, 4.39, 4.48);
const PIN_R: f32 = 0.02;
const FINGERS: array<f32, 4> = array(-52.0, 65.0, 155.0, -145.0);
// The ring of teeth round the barrel's foot, and the pinion it turns, with a
// flywheel under it: how many teeth each has, and where the pinion's axle
// stands (degrees round the tower, and how far out).
const RING_TEETH: f32 = 120.0;
const PINION_TEETH: f32 = 25.0;
const PINION_AT: f32 = 40.0;
const PINION_OUT: f32 = 0.908;
const ROOF_TOP: f32 = 4.72;
// The globe on the crown, and the riser the lift's balls come up through
// its middle; how far out from the axis the holes low in its side are that
// let its balls out onto the rails down to the mortar and the gun, how high
// above the rails a ball's middle rides, and the most balls a rail holds.
const GLOBE: vec3f = vec3f(0.0, 5.18, 0.0);
const GLOBE_R: f32 = 0.44;
const GLOBE_FLOOR: f32 = 4.845;
const RISER_R: f32 = 0.1;
const RISER_TOP: f32 = 5.24;
const FEED_IN: f32 = 0.21;
const FEED_RISE: f32 = 0.0709;
const RAIL_MAX: i32 = 4;
// The governor on top of the globe: the height its arms hang from, how long
// they are, and its balls' radius.
const GOV_TOP: f32 = 6.2;
const GOV_ARM: f32 = 0.42;
const GOV_BALL: f32 = 0.07;
// The organ: how many pipes, the height of each one's top, the top of the
// wind chest they stand on, and the height of their mouths, where each
// pipe's foot ends.
const PIPES: i32 = 12;
const PIPE_TOPS: array<f32, 12> = array(2.5, 2.1, 1.85, 2.2, 2.75, 3.4, 3.4, 2.75, 2.2, 1.85, 2.1, 2.5);
const CHEST_TOP: f32 = 0.55;
const PIPE_MOUTH: f32 = 0.9;
// The run's rails: how far either side of its middle line and how far
// above it they run, and how thick they are; they are made of straight
// pieces, 24 to a turn. The angle its foot is at, and how far it falls for
// each radian it winds.
const RAIL_GAP: f32 = 0.035;
const RAIL_UP: f32 = 0.004;
const RAIL_R: f32 = 0.008;
const RUN_PIECES: i32 = 54;
const RUN_STEP: f32 = TAU / 24.0;
const RUN_TH0: f32 = RUN_END * 0.017453292;
const RUN_DY: f32 = (RUN_TOP - RUN_LOW) / (RUN_TURNS * TAU);
// How far under a ball's middle the middle of the rails it rides on is (on
// the run, the chute and the lift alike).
const RAIL_DROP: f32 = RUN_RISE - RAIL_UP;
// The port the run leaves the lift by: the angle round the tower it is at,
// how long it is, and the height of a ball's middle where it meets the
// lift.
const PORT_ANGLE: f32 = RUN_TH0 + RUN_TURNS * TAU;
const PORT_LEN: f32 = RUN_R - LIFT_R;
const PORT_Y: f32 = RUN_TOP + RUN_RISE + PORT_DROP;
// The kettledrum's bowl: how far under the head it begins, and how deep.
const BOWL_TOP: f32 = 0.12;
const BOWL_DEEP: f32 = 0.72;
const DAIS_R: f32 = 5.6;
const DAIS_Y: f32 = 0.12;
// The bass strings: the lowest, at the front, at this height and depth;
// each next one a step up and back. The fretboard under them faces the same
// way, toward the front and up, and the body under it is a wedge back to a
// flat back.
const STRING_Y: f32 = 0.34;
const STRING_Z: f32 = 4.1;
const STRING_STEP: f32 = 0.122066;
const BOARD_N: vec3f = vec3f(0.0, 0.573462, 0.819232);
const BOARD_UP: vec3f = vec3f(0.0, 0.819232, -0.573462);
const BOARD_BACK: f32 = 3.74;
const FAR: f32 = 80.0;
// The lift: balls climb a spiral of rails up the glass column, each pushed
// round it by one of four rods that turn just behind them. The height it
// takes them up from (a ball's middle), how far out from the axis they
// ride, how far they rise in a turn, how many rods (so how many places for
// a ball a turn has), and how many places are counted before their numbers
// come round again; and how far behind its ball a rod is (radians),
// touching it.
const LIFT_LOW: f32 = 0.5;
const LIFT_R: f32 = 0.24;
const LIFT_PITCH: f32 = 0.3;
const RODS: i32 = 4;
const LIFT_SLOTS: i32 = 128;
const PUSH_LAG: f32 = 0.343;
// The gate low in the column's foot that the lift takes its balls in
// through, at the angle its spiral starts at; and the trough round the foot
// that they roll down to it along: how far out its middle is, how round its
// bottom is (radians), how far either side of its middle its two rails are,
// and how far above them a big ball's middle rides. The smaller balls drop
// between them.
const GATE_ANGLE: f32 = PORT_ANGLE + TAU * (LIFT_LOW - PORT_Y) / LIFT_PITCH;
const TROUGH_R: f32 = 0.5 * (COLUMN_R + 0.025 + FUNNEL_HOLE);
const TROUGH_ROUND: f32 = 0.15;
const TROUGH_GAP: f32 = 0.0675;
const TROUGH_RIDE: f32 = 0.0349;
// The brass bands round the column's foot and its head, which hide where
// the lift's balls come in and where they go on up into the crown; and the
// height (as if still on the spiral) from which a ball is drawn coming up
// the riser, twice as fast as the spiral climbs, so as to fit one above
// another in it, until it comes out of its top.
const FOOT_TOP: f32 = 0.62;
const HEAD_LOW: f32 = 3.8;
const RISER_FROM: f32 = RISER_TOP + BALL - 0.5 * (RISER_TOP - GLOBE_FLOOR + 2.0 * BALL);
// The ids the balls on the tracks are drawn with: those on the run, in the
// lift (by their place's number, plus 256) and on the rails down to the
// cannons.
const RUN_ID: i32 = 1000;
const LIFT_ID: i32 = 2000;
const FEED_ID: i32 = 3000;
// The way the pole of a ball's band points before it has rolled.
const BAND_POLE: vec3f = vec3f(0.57, 0.62, 0.54);
// The studio's lights: a warm key from high at the front right, a light
// straight down on the tower, and one from behind on the left in the
// curtain's color. Each is a spot on a point, its beam's edge between two
// cosines.
const KEY: vec3f = vec3f(4.5, 12.0, 9.0);
const KEY_AIM: vec3f = vec3f(-0.5, 1.5, 1.0);
const KEY_EDGE: vec2f = vec2f(0.86, 0.95);
const TOP_LIGHT: vec3f = vec3f(0.0, 14.0, 0.6);
const TOP_AIM: vec3f = vec3f(0.0, 0.0, 0.6);
const TOP_EDGE: vec2f = vec2f(0.972, 0.99);
const BACK_LIGHT: vec3f = vec3f(-4.5, 9.5, -8.0);
const BACK_AIM: vec3f = vec3f(0.0, 2.6, 0.0);
const BACK_EDGE: vec2f = vec2f(0.8, 0.93);
// The follow spots, one for each voice's instrument: where each hangs, and
// the edge of their beams.
const FOLLOW_KICK: vec3f = vec3f(-5.0, 9.0, 6.0);
const FOLLOW_SNARE: vec3f = vec3f(5.0, 9.0, 5.0);
const FOLLOW_HATS: vec3f = vec3f(0.0, 11.0, 3.0);
const FOLLOW_BASS: vec3f = vec3f(-2.0, 8.0, 9.0);
const FOLLOW_TUNE: vec3f = vec3f(3.0, 9.0, 7.0);
const FOLLOW_EDGE: vec2f = vec2f(0.988, 0.996);
// The curtain round the back of the stage, far off.
const CYC_R: f32 = 16.0;
// The parts that move are drawn with ids from here up, so that what was kept
// of the frame before is not smeared after them.
const MOVING: i32 = 48;

// Materials.
const M_SKY: i32 = 0;
const M_FLOOR: i32 = 1;
const M_DAIS: i32 = 2;
const M_BRASS: i32 = 3;
const M_CHROME: i32 = 4;
const M_STEEL: i32 = 5;
const M_COPPER: i32 = 6;
const M_KICK_HEAD: i32 = 7;
const M_SNARE_HEAD: i32 = 8;
const M_CYMBAL: i32 = 9;
const M_BAR: i32 = 10;
const M_FUNNEL: i32 = 11;
const M_BALL: i32 = 12;
const M_LIFT: i32 = 13;
const M_STRING: i32 = 14;
const M_WOOD: i32 = 15;
const M_FELT: i32 = 16;
const M_EBONY: i32 = 17;
const M_HOLE: i32 = 18;
const M_LAMP: i32 = 19;
const M_BONE: i32 = 20;
const M_PIPE: i32 = 21;
const M_PIN: i32 = 22;
const M_GOLD: i32 = 23;

// ---- What the driver sends, unpacked once a pixel ---------------------------

var<private> eyeAt: vec3f;
var<private> lookAt: vec3f;
var<private> tanHalf: f32;
var<private> rollAt: f32;
// The lens: how far off it is focused, and how wide it is open.
var<private> focusDist: f32;
var<private> apertureAt: f32;
var<private> mortarWay: vec2f;
var<private> mortarDir: vec3f;
var<private> mortarBase: vec3f;
var<private> gunDir: vec3f;
var<private> gunBase: vec3f;
var<private> snareN: vec3f;
var<private> snareU: vec3f;
var<private> snareV: vec3f;
var<private> turretDir: vec3f;
// The carriage: its angle round the funnel's rim and the way out to it
// there, and how far its mortar is kicked back; and the angle of its
// ladle's arm (see LADLE_DOWN), now and the frame before.
var<private> carAngle: f32;
var<private> carDir: vec3f;
var<private> carKick: f32;
var<private> ladleArm: f32;
var<private> ladleWas: f32;
// Where the tune is along the marimba, in bars, and the middle of its bar.
var<private> tunePos: f32;
var<private> tuneAim: vec3f;
var<private> kickBeater: f32;
var<private> snareBeater: f32;
// The barrel's turn, and each voice's lead: how many beats before its hit
// a pin passes the voice's finger.
var<private> barrelTurn: f32;
var<private> leads: vec4f;
// The governor's turn, how fast it turns (radians a second), and how far
// its balls have flown out, 0..1.
var<private> govTurn: f32;
var<private> govSpeed: f32;
var<private> govLift: f32;
// The follow spots on the kick, the snare, the hats and the bass, and the
// tune's; where the key's crown stands along the pipes, and how sure the
// key is.
var<private> spots: vec4f;
var<private> tuneSpot: f32;
var<private> crownAt: f32;
var<private> crownSure: f32;
// The grid's beats (modulo 1024), and how long a beat is, in seconds.
var<private> beatsNow: f32;
var<private> period: f32;
// How brightly each voice lights the stage this frame.
var<private> kickLight: f32;
var<private> snareLight: f32;
var<private> hatLight: f32;
var<private> tuneLight: f32;
var<private> bassLight: f32;
// How brightly the organ's pipes shine all told, and where their light
// comes from on the whole.
var<private> organLight: f32;
var<private> organAt: vec3f;
// How many balls the table holds in each of its runs: in flight, the rest
// in the air, in the funnel (and the trough under it), and in the globe.
var<private> nFlights: i32;
var<private> nAir: i32;
var<private> nFunnel: i32;
var<private> nGlobe: i32;
// How far the lift has turned (modulo the 32 turns its places are counted
// over), and how fast it turns (turns a second).
var<private> liftTurns: f32;
var<private> liftSpeed: f32;
// The angle a pixel spans.
var<private> pixelAngle: f32;

fn kickAge(k: i32) -> f32 {
  return uDrive[2][k];
}
fn kickHit(k: i32) -> f32 {
  return uDrive[3][k];
}
fn snareAge(k: i32) -> f32 {
  return uDrive[4][k];
}
fn snareHit(k: i32) -> f32 {
  return uDrive[5][k];
}

// A beater's swing: 1 when it touches the head (on a hit nobody foresaw),
// falling back as it rises; 0 at rest.
fn beaterSwing(ages: vec4f, hits: vec4f) -> f32 {
  var s = 0.0;
  for (var k = 0; k < 4; k++) {
    if (hits[k] < 0.0) {
      s = max(s, exp(-ages[k] / 0.11) * sstep(0.0, 0.012, ages[k] + 0.012));
    }
  }
  return s;
}

fn setup() {
  eyeAt = uDrive[0].xyz;
  tanHalf = uDrive[0].w;
  lookAt = uDrive[1].xyz;
  rollAt = uDrive[1].w;
  let lens = driveData(CAMERA_AT + 3);
  focusDist = max(lens.x, 0.3);
  apertureAt = lens.y;
  let misc0 = driveData(MISC_AT);
  let misc3 = driveData(MISC_AT + 3);
  let misc4 = driveData(MISC_AT + 4);
  let el = uDrive[7].x;
  mortarWay = normalize(KICK_HEAD.xz - MORTAR.xz);
  mortarDir = vec3f(mortarWay.x * cos(el), sin(el), mortarWay.y * cos(el));
  let shove = mix(0.4, 1.0, uReact);
  mortarBase = MORTAR - mortarDir * (0.08 * exp(-uDrive[6].x / 0.1) * shove);
  snareN = normalize(SNARE_FACING);
  // Across the head, square to the throw; and along it.
  snareV = normalize(cross(snareN, normalize(SNARE_HEAD - GUN)));
  snareU = cross(snareV, snareN);
  // The gun swings across the head toward the side the snare sits between
  // the speakers, as its balls do.
  let across = normalize(vec3f(1.0, 0.0, 0.0) - snareN * snareN.x);
  gunDir = normalize(SNARE_HEAD + across * (0.45 * SNARE_R * misc4.y) - GUN);
  gunBase = GUN - gunDir * (0.06 * exp(-uDrive[6].y / 0.08) * shove);
  let hd = uDrive[6].w;
  turretDir = vec3f(sin(hd), 0.0, cos(hd));
  carAngle = misc0.w;
  carDir = vec3f(sin(carAngle), 0.0, cos(carAngle));
  carKick = exp(-uDrive[7].y / 0.08) * sstep(0.0, 0.01, uDrive[7].y + 0.01) * shove;
  let misc5 = driveData(MISC_AT + 5);
  ladleArm = misc5.x;
  ladleWas = misc5.y;
  tunePos = uDrive[7].z;
  let ta = barAngle(tunePos);
  tuneAim = vec3f(sin(ta), 0.0, cos(ta)) * (BAR_INNER + barLength(tunePos) * 0.5) + vec3f(0.0, barTop(tunePos), 0.0);
  kickBeater = beaterSwing(uDrive[2], uDrive[3]);
  snareBeater = beaterSwing(uDrive[4], uDrive[5]);
  barrelTurn = misc0.x;
  govTurn = misc0.y;
  govLift = misc0.z;
  leads = driveData(MISC_AT + 1);
  spots = driveData(MISC_AT + 2);
  tuneSpot = misc3.x;
  crownAt = misc3.y;
  crownSure = misc3.z;
  beatsNow = misc3.w;
  govSpeed = misc4.z;
  period = max(misc4.w, 0.1);

  kickLight = 0.0;
  snareLight = 0.0;
  for (var k = 0; k < 4; k++) {
    kickLight += hitEnv(kickAge(k), abs(kickHit(k)), 0.06, 0.2);
    snareLight += hitEnv(snareAge(k), abs(snareHit(k)), 0.012, 0.055);
  }
  hatLight = 0.0;
  for (var i = 0; i < 6; i++) {
    let s = driveData(CYMBAL_AT + i);
    hatLight += hitEnv(s.x, s.y, 0.008, 0.09);
  }
  tuneLight = 0.0;
  let near = i32(round(tunePos));
  for (var i = max(near - 3, 0); i <= min(near + 3, BARS - 1); i++) {
    let s = driveData(BAR_AT + i);
    tuneLight += hitEnv(s.x, s.y, 0.02, 0.14);
  }
  tuneLight += uTune * 0.8;
  bassLight = uDrive[8].z;
  organLight = 0.0;
  var oc = vec3f(0.0);
  for (var k = 0; k < PIPES; k++) {
    let l = driveData(ORGAN_AT + k).x;
    let a = pipeAngle(f32(k));
    organLight += l;
    oc += vec3f(sin(a) * ORGAN_R, PIPE_MOUTH + 0.4, cos(a) * ORGAN_R) * l;
  }
  organAt = select(vec3f(0.0, PIPE_MOUTH + 0.4, -ORGAN_R), oc / max(organLight, 1e-4), organLight > 1e-3);
  nFlights = i32(uDrive[9].x);
  nAir = i32(uDrive[9].y);
  nFunnel = i32(uDrive[9].z);
  nGlobe = i32(uDrive[9].w);
  liftTurns = uDrive[7].w;
  liftSpeed = lens.z;
  pixelAngle = 2.0 * tanHalf / uRes.y;
}

// An angle brought into -PI..PI.
fn wrapAngle(a: f32) -> f32 {
  return a - TAU * round(a / TAU);
}

// p turned round the upright axis through c by the angle a (as the angles
// round the tower count: from +z toward +x).
fn turned(p: vec3f, c: vec2f, a: f32) -> vec3f {
  let q = p.xz - c;
  let cs = cos(a);
  let sn = sin(a);
  return vec3f(c.x + q.x * cs + q.y * sn, p.y, c.y - q.x * sn + q.y * cs);
}

// Follow spot k (on the kick, the snare, the hats, the bass, the tune):
// where it hangs, where it aims, and how brightly it shines.
fn followFrom(k: i32) -> vec3f {
  var at = array<vec3f, 5>(FOLLOW_KICK, FOLLOW_SNARE, FOLLOW_HATS, FOLLOW_BASS, FOLLOW_TUNE);
  return at[k];
}
fn followTo(k: i32) -> vec3f {
  var to = array<vec3f, 5>(KICK_HEAD, SNARE_HEAD, TURRET, vec3f(0.0, 0.4, 4.0), tuneAim);
  return to[k];
}
fn followOn(k: i32) -> f32 {
  return select(spots[min(k, 3)], tuneSpot, k == 4);
}

// How much of a pixel `px` across, `d` from the middle of a line `w` either
// side of it, the line covers.
fn lineCover(d: f32, w: f32, px: f32) -> f32 {
  let lo = max(abs(d) - px * 0.5, -w);
  let hi = min(abs(d) + px * 0.5, w);
  return max(hi - lo, 0.0) / px;
}

// A roughness widened by how fast the surface turns within a pixel.
fn widened(rough: f32, widen: f32) -> f32 {
  let a = rough * rough;
  return sqrt(sqrt(a * a + widen));
}

// Where bass string k runs: its height and its depth.
fn stringAt(k: f32) -> vec2f {
  return vec2f(STRING_Y + 0.1 * k, STRING_Z - 0.07 * k);
}
// A point on string k (k need not be whole), at x = 0.
fn boardAt(k: f32) -> vec3f {
  return vec3f(0.0, STRING_Y, STRING_Z) + BOARD_UP * (STRING_STEP * k);
}

// ---- The marimba -------------------------------------------------------------

fn barAngle(i: f32) -> f32 {
  return radians(BAR_FIRST + (i + 0.5) * BAR_STEP);
}
fn barTop(i: f32) -> f32 {
  return BAR_LOW + i * BAR_RISE;
}
fn barLength(i: f32) -> f32 {
  return mix(BAR_LONGEST, BAR_SHORTEST, i / f32(BARS - 1));
}
// The tube under bar i, shorter for a higher note (and kept clear of the
// balls rolling round the funnel under the lowest).
fn tubeLength(i: f32) -> f32 {
  return mix(0.18, 0.06, i / f32(BARS - 1));
}
// Where bar i rests on the inner rail (side 0) or the outer (side 1): a
// fifth of its length in from each end, where it does not ring.
fn barNode(i: f32, side: f32) -> vec3f {
  let a = barAngle(i);
  let r = BAR_INNER + barLength(i) * mix(0.22, 0.78, side);
  return vec3f(sin(a) * r, barTop(i) - BAR_THICK - 0.012, cos(a) * r);
}
// The ray in bar i's own frame: x across the bar, y up, z out from the axis.
fn toBar(p: vec3f, a: f32) -> vec3f {
  let c = cos(a);
  let s = sin(a);
  return vec3f(p.x * c - p.z * s, p.y, p.x * s + p.z * c);
}
fn fromBar(p: vec3f, a: f32) -> vec3f {
  let c = cos(a);
  let s = sin(a);
  return vec3f(p.x * c + p.z * s, p.y, -p.x * s + p.z * c);
}

// The pitch class of bar i: bar 0 is B3.
fn barClass(i: i32) -> i32 {
  return (i + 11) % 12;
}

// How far bar i's hammer is flicked up against it, 0..1: it plays a note as
// it is heard.
fn hammerLift(i: i32) -> f32 {
  let st = driveData(BAR_AT + i);
  return select(0.0, exp(-st.x / 0.09) * min(st.y * 3.0, 1.0) * sstep(0.0, 0.01, st.x + 0.01), st.z > 0.5);
}

// ---- The organ ----------------------------------------------------------------

// Pipe k: the angle it stands at round the tower, the height of its top,
// and its radius.
fn pipeAngle(k: f32) -> f32 {
  return radians(ORGAN_FIRST + k * ORGAN_STEP);
}
fn pipeTop(k: i32) -> f32 {
  var tops = PIPE_TOPS;
  return tops[clamp(k, 0, PIPES - 1)];
}
fn pipeR(k: i32) -> f32 {
  return 0.055 + 0.022 * pipeTop(k);
}

// ---- The run -------------------------------------------------------------------

// The height of the run's middle line at the angle th round the tower,
// counted on from its foot (radians, RUN_TH0 at the foot).
fn runY(th: f32) -> f32 {
  return RUN_LOW + (th - RUN_TH0) * RUN_DY;
}
// Where a ball's middle is, u (0..1) of the way down the winding part of
// the run.
fn runAt(u: f32) -> vec3f {
  let a = RUN_TH0 + RUN_TURNS * TAU * (1.0 - u);
  return vec3f(RUN_R * sin(a), mix(RUN_TOP, RUN_LOW, u) + RUN_RISE, RUN_R * cos(a));
}
// How long the winding part is, along the balls' way.
fn helixLen() -> f32 {
  return length(vec2f(RUN_TURNS * TAU * RUN_R, RUN_TOP - RUN_LOW));
}
// The chute at the run's foot (see orchestrion.rs, CHUTE_BENDS), seen from
// above: how far past a quarter turn its second bend turns, to end going
// round the axis; how long its straight part is; and how long it is. Then
// how long it is along its way, falling.
fn chuteSwing() -> f32 {
  return asin((CHUTE_BENDS.x + CHUTE_BENDS.y) / (CHUTE_REACH - CHUTE_BENDS.y));
}
fn chuteStraight() -> f32 {
  return (CHUTE_REACH - CHUTE_BENDS.y) * cos(chuteSwing()) - RUN_R - CHUTE_BENDS.x;
}
fn chutePlan() -> f32 {
  return CHUTE_BENDS.x * 0.5 * PI + chuteStraight() + CHUTE_BENDS.y * (0.5 * PI + chuteSwing());
}
fn chuteLen() -> f32 {
  return length(vec2f(chutePlan(), CHUTE_DROP));
}
// Where the middle of a ball on the chute is, q meters along it seen from
// above (xyz); and the way it goes seen from above, as the angle from the
// run's way at its foot toward the way out from the axis there (w).
fn chuteAt(q: f32) -> vec4f {
  let b = CHUTE_BENDS;
  let l0 = b.x * 0.5 * PI;
  let straight = chuteStraight();
  let l1 = l0 + straight;
  var ab: vec2f;
  var turn: f32;
  if (q < l0) {
    let f = q / b.x;
    ab = vec2f(b.x * sin(f), b.x * (1.0 - cos(f)));
    turn = f;
  } else if (q < l1) {
    ab = vec2f(b.x, b.x + q - l0);
    turn = 0.5 * PI;
  } else {
    let f = (q - l1) / b.y;
    ab = vec2f(b.x + b.y - b.y * cos(f), b.x + straight + b.y * sin(f));
    turn = 0.5 * PI - f;
  }
  let along = vec3f(-cos(RUN_TH0), 0.0, sin(RUN_TH0));
  let out = vec3f(sin(RUN_TH0), 0.0, cos(RUN_TH0));
  let p = runAt(1.0) + along * ab.x + out * ab.y - vec3f(0.0, CHUTE_DROP * q / chutePlan(), 0.0);
  return vec4f(p, turn);
}
// Where the middle of a ball s meters along the run from the lift is: out
// through the port, down round the column, and out along the chute.
fn runPlace(s: f32) -> vec3f {
  let out = vec3f(sin(PORT_ANGLE), 0.0, cos(PORT_ANGLE));
  if (s < PORT_LEN) {
    return out * (LIFT_R + s) + vec3f(0.0, PORT_Y - PORT_DROP * s / PORT_LEN, 0.0);
  }
  let len = helixLen();
  if (s > PORT_LEN + len) {
    return chuteAt(clamp(s - PORT_LEN - len, 0.0, chuteLen()) * chutePlan() / chuteLen()).xyz;
  }
  return runAt((s - PORT_LEN) / len);
}

// ---- The barrel ----------------------------------------------------------------

// The angle round the tower of slot k's pin on track v: the barrel brings it
// under the voice's finger leads[v] beats before the hit it stands for.
fn pinTurn(v: i32, k: f32) -> f32 {
  var fingers = FINGERS;
  return radians(fingers[v]) - TAU * (k / 12.0 - leads[v]) / 8.0 + barrelTurn;
}
// The slot (not yet whole) whose pin on track v is at the angle a.
fn slotAt(v: i32, a: f32) -> f32 {
  var fingers = FINGERS;
  return 12.0 * (leads[v] + wrapAngle(radians(fingers[v]) + barrelTurn - a) * 8.0 / TAU);
}
// How likely voice v is to hit in slot k, as the machine has learned.
fn pinChance(v: i32, k: f32) -> f32 {
  return driveData(PATTERN_AT + i32(fmod(k, f32(SLOTS))))[v];
}
// How far a pin stands out (0..1): only for a hit fairly likely.
fn pinHeight(chance: f32) -> f32 {
  return sstep(0.3, 0.6, chance);
}
// How far the finger on track v is lifted by the pin passing under it, 0..1.
fn fingerLift(v: i32) -> f32 {
  var fingers = FINGERS;
  let k = slotAt(v, radians(fingers[v]));
  var lift = 0.0;
  for (var j = -1; j <= 1; j++) {
    let kk = round(k) + f32(j);
    let off = (k - kk) * TAU / f32(SLOTS) * CROWN_R / PIN_R;
    lift = max(lift, pinHeight(pinChance(v, kk)) * sqrt(max(1.0 - off * off, 0.0)));
  }
  return lift;
}
// Which track a point at height y on the barrel is on.
fn trackAt(y: f32) -> i32 {
  var tracks = TRACKS;
  var v = 0;
  for (var j = 1; j < 4; j++) {
    if (abs(y - tracks[j]) < abs(y - tracks[v])) {
      v = j;
    }
  }
  return v;
}
// The height of the roof over the barrel at a distance r from the axis.
fn roofY(r: f32) -> f32 {
  return CROWN_HIGH + 0.04 + (ROOF_TOP - CROWN_HIGH - 0.04) * (CROWN_R + 0.02 - r) / (CROWN_R + 0.02 - 0.28);
}

// ---- The cymbals ---------------------------------------------------------------

fn cymbalAt(i: i32) -> vec3f {
  var angles = CYMBAL_ANGLES;
  var heights = CYMBAL_HEIGHTS;
  let a = radians(angles[i]);
  return vec3f(sin(a), 0.0, cos(a)) * CYMBAL_RING + vec3f(0.0, heights[i], 0.0);
}

// The way cymbal i faces: tipped toward the turret and canted round the way
// the funnel's balls go round (a pinwheel, which flicks the pellets round
// into the swirl), and shivering when struck.
fn cymbalUp(i: i32) -> vec3f {
  let c = cymbalAt(i);
  let out = normalize(vec3f(c.x, 0.0, c.z));
  let s = driveData(CYMBAL_AT + i);
  let shiver = 0.16 * s.y * exp(-s.x / 0.45) * sin(s.x * 23.0) * mix(0.35, 1.0, uReact);
  return normalize(vec3f(0.0, 1.0, 0.0) - out * (CYMBAL_TIP + shiver) + vec3f(-out.z, 0.0, out.x) * CYMBAL_CANT);
}

// ---- The funnel ----------------------------------------------------------------

fn funnelY(r: f32) -> f32 {
  return FUNNEL_RIM_Y - FUNNEL_K * (1.0 / r - 1.0 / FUNNEL_RIM);
}

// The funnel's dish, from above or below: met first as four cones that
// follow its curve, then settled onto the curve itself. Its normal is the
// one facing up.
fn iFunnel(ro: vec3f, rd: vec3f) -> vec4f {
  var rs = array<f32, 5>(FUNNEL_HOLE, 0.72, 0.95, 1.4, FUNNEL_RIM);
  var best = 1e9;
  for (var k = 0; k < 4; k++) {
    let r0 = rs[k];
    let r1 = rs[k + 1];
    let y0 = funnelY(r0);
    let y1 = funnelY(r1);
    // r = c + m y on this piece.
    let m = (r1 - r0) / (y1 - y0);
    let c = r0 - m * y0;
    let w = c + m * ro.y;
    let qa = rd.x * rd.x + rd.z * rd.z - m * m * rd.y * rd.y;
    let qb = 2.0 * (ro.x * rd.x + ro.z * rd.z - m * w * rd.y);
    let qc = ro.x * ro.x + ro.z * ro.z - w * w;
    let disc = qb * qb - 4.0 * qa * qc;
    if (disc < 0.0 || abs(qa) < 1e-9) {
      continue;
    }
    let sq = sqrt(disc);
    let ta = (-qb - sq) / (2.0 * qa);
    let tb = (-qb + sq) / (2.0 * qa);
    for (var j = 0; j < 2; j++) {
      let t = select(tb, ta, j == 0);
      let y = ro.y + rd.y * t;
      if (t > 1e-3 && t < best && y >= y0 - 1e-4 && y <= y1 + 1e-4) {
        best = t;
      }
    }
  }
  if (best > 1e8) {
    return vec4f(-1.0);
  }
  // Onto the true curve, by Newton's method.
  var t = best;
  for (var k = 0; k < 2; k++) {
    let p = ro + rd * t;
    let r = max(length(p.xz), FUNNEL_HOLE);
    let f = p.y - funnelY(r);
    let df = rd.y - FUNNEL_K / (r * r) * dot(p.xz, rd.xz) / r;
    t -= f / select(df, 1e-6, abs(df) < 1e-6);
  }
  let p = ro + rd * t;
  let r = length(p.xz);
  if (t < 2e-3 || r < FUNNEL_HOLE - 0.01 || r > FUNNEL_RIM + 0.01) {
    return vec4f(-1.0);
  }
  let slope = FUNNEL_K / (r * r);
  let n = normalize(vec3f(-slope * p.x / r, 1.0, -slope * p.z / r));
  return vec4f(t, n);
}

// ---- Solids of this machine's own ---------------------------------------------

// The kettledrum's bowl: the lower half of an ellipsoid round the drum's
// axis, as wide as the head and BOWL_DEEP deep, from BOWL_TOP under it.
fn iBowl(ro: vec3f, rd: vec3f) -> vec4f {
  let c = KICK_HEAD - vec3f(0.0, BOWL_TOP, 0.0);
  let s = vec3f(1.0 / KICK_R, 1.0 / BOWL_DEEP, 1.0 / KICK_R);
  let o = (ro - c) * s;
  let d = rd * s;
  let a = dot(d, d);
  let b = dot(o, d);
  let k = b * b - a * (dot(o, o) - 1.0);
  if (k < 0.0) {
    return vec4f(-1.0);
  }
  let t = (-b - sqrt(k)) / a;
  let p = ro + rd * t - c;
  if (p.y > 0.0) {
    return vec4f(-1.0);
  }
  return vec4f(t, normalize(p * s * s));
}

// A cup: the half of a sphere round c (radius r) away from the way n it
// opens, met from outside or from inside, its normal toward the ray.
fn iCup(ro: vec3f, rd: vec3f, c: vec3f, r: f32, n: vec3f) -> vec4f {
  let oc = ro - c;
  let b = dot(oc, rd);
  let k = b * b - (dot(oc, oc) - r * r);
  if (k < 0.0) {
    return vec4f(-1.0);
  }
  let s = sqrt(k);
  let p0 = oc + rd * (-b - s);
  if (-b - s > 0.0 && dot(p0, n) < 0.0) {
    return vec4f(-b - s, p0 / r);
  }
  let p1 = oc + rd * (-b + s);
  if (-b + s > 0.0 && dot(p1, n) < 0.0) {
    return vec4f(-b + s, -p1 / r);
  }
  return vec4f(-1.0);
}

// A thin cone round the axis `up` through c, as a cymbal is: the surface
// from radius r1 at height h1 above c in to radius r0 at h0 (r0 < r1 and
// h0 > h1: it rises inward), met from either side, its normal toward the
// ray.
fn iThinCone(ro: vec3f, rd: vec3f, c: vec3f, up: vec3f, r0: f32, h0: f32, r1: f32, h1: f32) -> vec4f {
  let tip = h1 + (h0 - h1) * r1 / (r1 - r0);
  let k = r1 / (tip - h1);
  let c2 = 1.0 / (1.0 + k * k);
  let q = ro - (c + up * tip);
  let v = -up;
  let dv = dot(rd, v);
  let qv = dot(q, v);
  let a = dv * dv - c2;
  let b = dv * qv - dot(rd, q) * c2;
  let cc = qv * qv - dot(q, q) * c2;
  let disc = b * b - a * cc;
  if (disc < 0.0 || abs(a) < 1e-9) {
    return vec4f(-1.0);
  }
  let s = sqrt(disc);
  let ta = (-b - s) / a;
  let tb = (-b + s) / a;
  for (var j = 0; j < 2; j++) {
    let t = select(max(ta, tb), min(ta, tb), j == 0);
    let p = q + rd * t;
    let along = dot(p, v);
    if (t > 1e-4 && along >= tip - h0 && along <= tip - h1) {
      let n = normalize(p * c2 - v * along);
      return vec4f(t, select(n, -n, dot(n, rd) > 0.0));
    }
  }
  return vec4f(-1.0);
}

// The body of the bass: a wedge lying along x, its sloping top the
// fretboard, from the dais up to a flat back.
fn iWedge(ro: vec3f, rd: vec3f) -> vec4f {
  var ns = array<vec3f, 5>(BOARD_N, vec3f(0.0, -1.0, 0.0), vec3f(0.0, 0.0, -1.0), vec3f(-1.0, 0.0, 0.0), vec3f(1.0, 0.0, 0.0));
  var ds = array<f32, 5>(dot(BOARD_N, boardAt(0.0)) - 0.04, -DAIS_Y, -BOARD_BACK, 0.38 - NUT_X, BRIDGE_X + 0.32);
  var tn = -1e9;
  var tf = 1e9;
  var nn = vec3f(0.0, 1.0, 0.0);
  for (var k = 0; k < 5; k++) {
    let n = ns[k];
    let dn = dot(n, rd);
    let gap = ds[k] - dot(n, ro);
    if (abs(dn) < 1e-8) {
      if (gap < 0.0) {
        return vec4f(-1.0);
      }
      continue;
    }
    let t = gap / dn;
    if (dn < 0.0) {
      if (t > tn) {
        tn = t;
        nn = n;
      }
    } else {
      tf = min(tf, t);
    }
  }
  if (tn > tf || tn < 1e-4) {
    return vec4f(-1.0);
  }
  return vec4f(tn, nn);
}

// A box set on the fretboard, centered on c: half its size along x, up the
// board and out of it.
fn iBoardBox(ro: vec3f, rd: vec3f, c: vec3f, half: vec3f) -> vec4f {
  let q = ro - c;
  let o = vec3f(q.x, dot(q, BOARD_UP), dot(q, BOARD_N));
  let d = vec3f(rd.x, dot(rd, BOARD_UP), dot(rd, BOARD_N));
  let b = iBox(o, d, half);
  return vec4f(b.x, vec3f(b.y, 0.0, 0.0) + BOARD_UP * b.z + BOARD_N * b.w);
}

// Whether the ray passes through the box from lo to hi ahead of its start.
fn hitsBox(ro: vec3f, rd: vec3f, lo: vec3f, hi: vec3f) -> bool {
  let inv = 1.0 / select(rd, vec3f(1e-9), abs(rd) < vec3f(1e-9));
  let t0 = (lo - ro) * inv;
  let t1 = (hi - ro) * inv;
  let a = min(t0, t1);
  let b = max(t0, t1);
  return min(min(b.x, b.y), b.z) >= max(max(max(a.x, a.y), a.z), 0.0);
}

// ---- The scene -----------------------------------------------------------------

fn traceStage(ro: vec3f, rd: vec3f, h: ptr<function, Hit>) {
  if (rd.y < 0.0) {
    keep(h, vec4f(-ro.y / rd.y, 0.0, 1.0, 0.0), M_FLOOR, 0);
  }
  let d = iCylinder(ro, rd, vec3f(0.0), vec3f(0.0, DAIS_Y, 0.0), DAIS_R);
  let top = d.z > 0.5;
  keep(h, d, select(M_BRASS, M_DAIS, top), select(4, 0, top));
}

fn traceKick(ro: vec3f, rd: vec3f, h: ptr<function, Hit>, fine: bool) {
  let c = KICK_HEAD;
  if (!nearSphere(ro, rd, vec3f(c.x - 0.25, 0.72, c.z), 1.5)) {
    return;
  }
  // The copper bowl, and the collar it rises to under the head.
  keep(h, iBowl(ro, rd), M_COPPER, 0);
  keep(h, iCylinder(ro, rd, c - vec3f(0.0, BOWL_TOP + 0.003, 0.0), c - vec3f(0.0, 0.03, 0.0), KICK_R + 0.004), M_COPPER, 0);
  // The hoop that holds the head down, standing a little proud of it.
  let hoop = iCylinder(ro, rd, c - vec3f(0.0, 0.06, 0.0), c + vec3f(0.0, 0.03, 0.0), KICK_R + 0.04);
  let q = ro + rd * hoop.x - c;
  if (hoop.z < 0.5 || length(q.xz) > KICK_R - 0.012) {
    keep(h, hoop, M_CHROME, 0);
  }
  keep(h, iDisc(ro, rd, c, vec3f(0.0, 1.0, 0.0), KICK_R - 0.004), M_KICK_HEAD, 0);
  // Eight tension rods with T-handles, pulling the hoop down to a band
  // round the bowl.
  let band = c.y - 0.42;
  keep(h, iCylinder(ro, rd, vec3f(c.x, band - 0.025, c.z), vec3f(c.x, band + 0.025, c.z), 0.792), M_CHROME, 0);
  for (var k = 0; k < 8; k++) {
    let a = (f32(k) + 0.5) * TAU / 8.0;
    let out = vec3f(sin(a), 0.0, cos(a));
    let top = c + vec3f(0.0, 0.02, 0.0) + out * (KICK_R + 0.065);
    keep(h, iCylinder(ro, rd, vec3f(c.x, band, c.z) + out * 0.8, top, 0.011), M_CHROME, 0);
    if (fine) {
      let stem = top + vec3f(0.0, 0.07, 0.0);
      let side = vec3f(out.z, 0.0, -out.x) * 0.065;
      keep(h, iCylinder(ro, rd, top, stem, 0.008), M_CHROME, 0);
      keep(h, iCylinder(ro, rd, stem - side, stem + side, 0.009), M_CHROME, 0);
    }
  }
  // Three legs on casters.
  for (var k = 0; k < 3; k++) {
    let a = f32(k) * TAU / 3.0 + 0.4;
    let out = vec3f(sin(a), 0.0, cos(a));
    let foot = vec3f(c.x, DAIS_Y + 0.07, c.z) + out * 0.68;
    keep(h, iCylinder(ro, rd, vec3f(c.x, 0.5, c.z) + out * 0.5, foot, 0.022), M_STEEL, 0);
    if (fine) {
      keep(h, iSphere(ro, rd, foot - vec3f(0.0, 0.025, 0.0), 0.045), M_STEEL, 0);
    }
  }
  // The beater, on a post to the left of the drum: raised, or down on the
  // head.
  let pivot = vec3f(c.x - KICK_R - 0.22, c.y + 0.3, c.z);
  keep(h, iCylinder(ro, rd, vec3f(pivot.x, DAIS_Y, pivot.z), pivot, 0.026), M_STEEL, 0);
  keep(h, iCylinder(ro, rd, vec3f(pivot.x, DAIS_Y, pivot.z), vec3f(pivot.x, DAIS_Y + 0.03, pivot.z), 0.13), M_STEEL, 0);
  let strike = vec3f(c.x + KICK_BEATER.x, c.y + 0.075, c.z + KICK_BEATER.y);
  let down = atan2(strike.y - pivot.y, strike.x - pivot.x);
  let a = mix(1.1, down, kickBeater);
  let tip = pivot + vec3f(cos(a), sin(a), 0.0) * length(strike.xy - pivot.xy);
  keep(h, iSphere(ro, rd, pivot, 0.04), M_CHROME, MOVING + 2);
  keep(h, iCylinder(ro, rd, pivot, tip, 0.013), M_WOOD, MOVING + 2);
  keep(h, iSphere(ro, rd, tip, 0.075), M_FELT, MOVING + 2);
}

fn traceSnare(ro: vec3f, rd: vec3f, h: ptr<function, Hit>, fine: bool) {
  let c = SNARE_HEAD;
  if (!nearSphere(ro, rd, vec3f(c.x - 0.05, 0.8, c.z + 0.05), 1.1)) {
    return;
  }
  let n = snareN;
  let f = frameOf(n);
  // The shell between its two hoops, and the head.
  keep(h, iCylinder(ro, rd, c - n * 0.2, c - n * 0.015, SNARE_R), M_CHROME, 1);
  let top = iCylinder(ro, rd, c - n * 0.03, c + n * 0.018, SNARE_R + 0.02);
  let q = ro + rd * top.x - c;
  if (abs(dot(top.yzw, n)) < 0.5 || length(q - n * dot(q, n)) > SNARE_R - 0.012) {
    keep(h, top, M_CHROME, 0);
  }
  keep(h, iCylinder(ro, rd, c - n * 0.215, c - n * 0.17, SNARE_R + 0.02), M_CHROME, 0);
  keep(h, iDisc(ro, rd, c, n, SNARE_R - 0.004), M_SNARE_HEAD, 0);
  // Ten lugs round the shell, and the rods from the top hoop down to them.
  for (var k = 0; k < 10; k++) {
    let a = (f32(k) + 0.5) * TAU / 10.0;
    let out = f[0] * cos(a) + f[1] * sin(a);
    keep(h, iCylinder(ro, rd, c - n * 0.075 + out * (SNARE_R + 0.022), c - n * 0.14 + out * (SNARE_R + 0.022), 0.016), M_CHROME, 0);
    if (fine) {
      keep(h, iCylinder(ro, rd, c + n * 0.012 + out * (SNARE_R + 0.03), c - n * 0.075 + out * (SNARE_R + 0.03), 0.006), M_CHROME, 0);
    }
  }
  // The stand: a basket of three arms holding the drum, on a post with
  // three legs.
  let hub = c - n * 0.3;
  let foot = vec3f(hub.x + 0.05, DAIS_Y, hub.z);
  let collar = mix(foot, hub, 0.3);
  keep(h, iCylinder(ro, rd, foot, hub, 0.022), M_CHROME, 0);
  keep(h, iCylinder(ro, rd, collar - vec3f(0.0, 0.03, 0.0), collar + vec3f(0.0, 0.03, 0.0), 0.034), M_CHROME, 0);
  for (var k = 0; k < 3; k++) {
    let a = f32(k) * TAU / 3.0 + 0.5;
    let out = f[0] * cos(a) + f[1] * sin(a);
    let grip = c - n * 0.2 + out * (SNARE_R + 0.025);
    keep(h, iCylinder(ro, rd, hub, grip - n * 0.03, 0.012), M_CHROME, 0);
    keep(h, iCylinder(ro, rd, grip - n * 0.03, grip + n * 0.012, 0.012), M_CHROME, 0);
    let b = f32(k) * TAU / 3.0 + 0.2;
    let toe = vec3f(foot.x + sin(b) * 0.48, DAIS_Y + 0.012, foot.z + cos(b) * 0.48);
    keep(h, iCylinder(ro, rd, collar, toe, 0.013), M_CHROME, 0);
  }
  // The stick, on a hinge beside the drum: raised, or down on the head.
  let pivot = c - snareU * 0.6 + n * 0.1 - snareV * 0.2;
  keep(h, iCylinder(ro, rd, mix(foot, hub, 0.85), pivot, 0.012), M_CHROME, 0);
  keep(h, iSphere(ro, rd, pivot, 0.03), M_STEEL, MOVING + 3);
  let rest = normalize(snareU * 0.3 + n * 0.95);
  let onto = normalize(c - snareU * 0.08 - snareV * 0.05 - pivot);
  let dir = normalize(mix(rest, onto, snareBeater));
  let shoulder = pivot + dir * 0.44;
  let tip = pivot + dir * 0.55;
  keep(h, iCylinder(ro, rd, pivot, shoulder, 0.014), M_WOOD, MOVING + 3);
  keep(h, iCone(ro, rd, shoulder, tip, 0.014, 0.006), M_WOOD, MOVING + 3);
  keep(h, iSphere(ro, rd, tip, 0.011), M_WOOD, MOVING + 3);
}

// The inside of an upright tube (no ends) round the y axis through c, from
// height y0 to y1: its far wall, met from inside it, facing in.
fn iTubeIn(ro: vec3f, rd: vec3f, c: vec2f, r: f32, y0: f32, y1: f32) -> vec4f {
  let o = ro.xz - c;
  let a = dot(rd.xz, rd.xz);
  let b = dot(o, rd.xz);
  let h = b * b - a * (dot(o, o) - r * r);
  if (h < 0.0 || a < 1e-9) {
    return vec4f(-1.0);
  }
  let t = (-b + sqrt(h)) / a;
  let y = ro.y + rd.y * t;
  if (y < y0 || y > y1) {
    return vec4f(-1.0);
  }
  let q = (o + rd.xz * t) / r;
  return vec4f(t, -q.x, 0.0, -q.y);
}

fn traceFunnel(ro: vec3f, rd: vec3f, h: ptr<function, Hit>) {
  let span = inTube(ro, rd, vec2f(0.0), FUNNEL_RIM + RIM_OUT + 0.01);
  if (span.y < max(span.x, 0.0)) {
    return;
  }
  // The dish: enamel above, brass beneath.
  let d = iFunnel(ro, rd);
  if (d.x > 0.0) {
    let under = dot(d.yzw, rd) > 0.0;
    keep(h, vec4f(d.x, select(d.yzw, -d.yzw, under)), select(M_FUNNEL, M_BRASS, under), 0);
  }
  // The brass wall round its rim, which the balls roll against.
  let rim = FUNNEL_RIM + RIM_OUT;
  keep(h, iTube(ro, rd, vec2f(0.0), rim + 0.006, FUNNEL_RIM_Y - RIM_OUT, FUNNEL_RIM_Y + RIM_UP), M_BRASS, 0);
  keep(h, iTubeIn(ro, rd, vec2f(0.0), rim - 0.006, FUNNEL_RIM_Y - 0.01, FUNNEL_RIM_Y + RIM_UP), M_BRASS, 0);
  keep(h, iAnnulus(ro, rd, vec2f(0.0), FUNNEL_RIM_Y + RIM_UP, rim - 0.006, rim + 0.006), M_BRASS, 0);
  keep(h, iAnnulus(ro, rd, vec2f(0.0), FUNNEL_RIM_Y, FUNNEL_RIM, rim - 0.006), M_BRASS, 0);
  // The stem it stands on, and the throat in its middle that the balls drop
  // down into the trough; under the trough, the dark.
  keep(h, iTube(ro, rd, vec2f(0.0), FUNNEL_HOLE + 0.04, DAIS_Y, FUNNEL_HOLE_Y + 0.1), M_BRASS, 0);
  keep(h, iTubeIn(ro, rd, vec2f(0.0), FUNNEL_HOLE, TROUGH_Y - 0.15, FUNNEL_HOLE_Y), M_BRASS, 0);
  keep(h, iAnnulus(ro, rd, vec2f(0.0), TROUGH_Y - 0.15, COLUMN_R, FUNNEL_HOLE), M_HOLE, 0);
}

// The height of the middle of the trough's rails at the angle a round the
// tower: lowest at the gate, and rising round either way from it.
fn troughRail(a: f32) -> f32 {
  let off = wrapAngle(a - GATE_ANGLE);
  let soft = sqrt(off * off + TROUGH_ROUND * TROUGH_ROUND);
  return TROUGH_Y + TROUGH_SLOPE * TROUGH_R * (soft - TROUGH_ROUND) + BALL - TROUGH_RIDE;
}

// The trough round the column's foot, under the throat: its two rails, in
// 48 straight pieces round, and a bracket under them every eighth of a turn.
// Only the pieces where the ray crosses the ring they run round in, at the
// heights they run at.
fn traceTrough(ro: vec3f, rd: vec3f, h: ptr<function, Hit>) {
  let outer = inTube(ro, rd, vec2f(0.0), FUNNEL_HOLE);
  let lo = TROUGH_Y + BALL - TROUGH_RIDE - 0.03;
  let hi = lo + TROUGH_SLOPE * TROUGH_R * PI + 0.05;
  var ty = vec2f(-1e9, 1e9);
  if (abs(rd.y) > 1e-6) {
    let ta = (lo - ro.y) / rd.y;
    let tb = (hi - ro.y) / rd.y;
    ty = vec2f(min(ta, tb), max(ta, tb));
  } else if (ro.y < lo || ro.y > hi) {
    return;
  }
  let t0 = max(max(outer.x, ty.x), 0.0);
  let t1 = min(outer.y, ty.y);
  if (t1 <= t0) {
    return;
  }
  let inner = inTube(ro, rd, vec2f(0.0), COLUMN_R + 0.025);
  var spans = array<vec2f, 2>(vec2f(t0, t1), vec2f(1.0, 0.0));
  if (inner.y > inner.x) {
    spans[0] = vec2f(t0, min(t1, inner.x));
    spans[1] = vec2f(max(t0, inner.y), t1);
  }
  let piece = TAU / 48.0;
  for (var s = 0; s < 2; s++) {
    let sp = spans[s];
    if (sp.y <= sp.x) {
      continue;
    }
    let pa = ro + rd * sp.x;
    let pb = ro + rd * sp.y;
    let fa = atan2(pa.x, pa.z);
    let fb = fa + wrapAngle(atan2(pb.x, pb.z) - fa);
    let j0 = i32(floor((min(fa, fb) - 0.02) / piece));
    let j1 = min(i32(floor((max(fa, fb) + 0.02) / piece)), j0 + 12);
    for (var j = j0; j <= j1; j++) {
      let a0 = f32(j) * piece;
      let a1 = a0 + piece;
      let w0 = vec3f(sin(a0), 0.0, cos(a0));
      let w1 = vec3f(sin(a1), 0.0, cos(a1));
      let y0 = vec3f(0.0, troughRail(a0), 0.0);
      let y1 = vec3f(0.0, troughRail(a1), 0.0);
      for (var k = 0; k < 2; k++) {
        let r = TROUGH_R + select(-TROUGH_GAP, TROUGH_GAP, k == 1);
        keep(h, iCylinder(ro, rd, w0 * r + y0, w1 * r + y1, 0.006), M_BRASS, 0);
      }
      if (((j % 6) + 6) % 6 == 0) {
        let under = y0 - vec3f(0.0, 0.014, 0.0);
        keep(h, iCylinder(ro, rd, w0 * (COLUMN_R + 0.025) + under, w0 * FUNNEL_HOLE + under, 0.007), M_BRASS, 0);
      }
    }
  }
}

fn traceMarimba(ro: vec3f, rd: vec3f, h: ptr<function, Hit>, fine: bool) {
  let span = inTube(ro, rd, vec2f(0.0), BAR_INNER + BAR_LONGEST + 0.05);
  if (span.y < max(span.x, 0.0)) {
    return;
  }
  // Only where the ray is between the lowest tube and the highest bar.
  let ya = ro.y + rd.y * span.x;
  let yb = ro.y + rd.y * span.y;
  if (max(ya, yb) < BAR_LOW - 0.3 || min(ya, yb) > barTop(f32(BARS - 1)) + 0.02) {
    return;
  }
  for (var i = 0; i < BARS; i++) {
    let fi = f32(i);
    let a = barAngle(fi);
    let len = barLength(fi);
    let mid = BAR_INNER + len * 0.5;
    let out = vec3f(sin(a), 0.0, cos(a));
    let top = barTop(fi);
    let deep = tubeLength(fi) + 0.09;
    if (!nearSphere(ro, rd, out * mid + vec3f(0.0, top - deep * 0.5, 0.0), len * 0.5 + deep * 0.5 + 0.1)) {
      continue;
    }
    let o = toBar(ro, a) - vec3f(0.0, top - BAR_THICK * 0.5, mid);
    let d = toBar(rd, a);
    let b = iBox(o, d, vec3f(BAR_WIDTH * 0.5, BAR_THICK * 0.5, len * 0.5));
    if (b.x > 0.0 && b.x < (*h).t) {
      keep(h, vec4f(b.x, fromBar(b.yzw, a)), M_BAR, i);
    }
    // The brass tube under it that makes it sing.
    let tube = out * mid + vec3f(0.0, top - BAR_THICK - 0.035, 0.0);
    keep(h, iCylinder(ro, rd, tube - vec3f(0.0, tubeLength(fi), 0.0), tube, 0.03), M_BRASS, 3);
    if (fine) {
      // The two rails the bars rest on.
      if (i < BARS - 1) {
        keep(h, iCylinder(ro, rd, barNode(fi, 0.0), barNode(fi + 1.0, 0.0), 0.011), M_BRASS, 0);
        keep(h, iCylinder(ro, rd, barNode(fi, 1.0), barNode(fi + 1.0, 1.0), 0.011), M_BRASS, 0);
      }
      // The hammer, on a stem from a pin in the inner rail, beside the
      // tube: resting a little below the bar, or flicked up against it.
      let side = vec3f(cos(a), 0.0, -sin(a)) * HAMMER_SIDE;
      let pivot = barNode(fi, 0.0) + side;
      let head = out * (BAR_INNER + len * 0.65) + side + vec3f(0.0, top - BAR_THICK - HAMMER_R - HAMMER_DROP * (1.0 - hammerLift(i)), 0.0);
      keep(h, iCylinder(ro, rd, pivot - side * 1.1, pivot + side * 0.15, 0.006), M_STEEL, 0);
      keep(h, iCylinder(ro, rd, pivot, head, 0.005), M_STEEL, MOVING + 1);
      keep(h, iSphere(ro, rd, head, HAMMER_R), M_FELT, MOVING + 1);
    }
  }
}

// The lamp on the carriage, which shows the tune and lights the bars above
// it.
fn lampAt() -> vec3f {
  return carDir * (FUNNEL_RIM + 0.1) + vec3f(0.0, FUNNEL_RIM_Y + 0.27, 0.0);
}

fn traceColumn(ro: vec3f, rd: vec3f, h: ptr<function, Hit>, fine: bool) {
  if (!fine) {
    return;
  }
  let col = inTube(ro, rd, vec2f(0.0), COLUMN_R + 0.03);
  if (col.y > max(col.x, 0.0)) {
    // Brass bands round the glass at its foot and its head. Low in the foot,
    // facing the trough's lowest point, is the arch of the gate.
    let foot = iCylinder(ro, rd, vec3f(0.0, TROUGH_Y - 0.15, 0.0), vec3f(0.0, FOOT_TOP, 0.0), COLUMN_R + 0.025);
    if (foot.x > 0.0 && foot.x < (*h).t) {
      let q = ro + rd * foot.x;
      let x = wrapAngle(atan2(q.x, q.z) - GATE_ANGLE) * (COLUMN_R + 0.025);
      let y = q.y - (TROUGH_Y + BALL + 0.04);
      let arch = abs(x) < 0.085 && y > -0.15 && (y < 0.0 || x * x + y * y < 0.085 * 0.085);
      let gate = arch && length(q.xz) > COLUMN_R + 0.02;
      keep(h, foot, select(M_BRASS, M_HOLE, gate), select(2, 0, gate));
    }
    keep(h, iCylinder(ro, rd, vec3f(0.0, HEAD_LOW, 0.0), vec3f(0.0, FLANGE_LOW, 0.0), COLUMN_R + 0.025), M_BRASS, 2);
    // Inside it: the lift's shaft, the four rods that push its balls round
    // and up the spiral, and the spiral's rails, held from the shaft and
    // from the glass clear of the rods.
    keep(h, iCylinder(ro, rd, vec3f(0.0, TROUGH_Y - 0.15, 0.0), vec3f(0.0, CROWN_LOW, 0.0), 0.05), M_STEEL, MOVING + 8);
    for (var k = 0; k < RODS; k++) {
      let a = GATE_ANGLE + TAU * liftTurns + f32(k) * TAU / f32(RODS) - PUSH_LAG;
      let f = vec3f(sin(a), 0.0, cos(a)) * LIFT_R;
      keep(h, iCylinder(ro, rd, f + vec3f(0.0, LIFT_LOW - 0.12, 0.0), f + vec3f(0.0, HEAD_LOW + 0.1, 0.0), 0.012), M_CHROME, MOVING + 8);
    }
    let top = GATE_ANGLE + TAU * (HEAD_LOW + 0.08 - LIFT_LOW) / LIFT_PITCH;
    let struts = vec4f(0.05, LIFT_R - RAIL_GAP, LIFT_R + RAIL_GAP, COLUMN_R);
    spiralRails(ro, rd, h, LIFT_R, GATE_ANGLE, top, LIFT_LOW - RAIL_DROP, LIFT_PITCH / TAU, struts);
  }
  // The rods the marimba hangs from, down from the flange under the barrel
  // to its inner rail.
  let hang = inTube(ro, rd, vec2f(0.0), 0.94);
  if (hang.y > max(hang.x, 0.0)) {
    for (var j = 0; j < 6; j++) {
      let node = barNode(f32(2 + 6 * j), 0.0);
      keep(h, iCylinder(ro, rd, node, vec3f(node.x, FLANGE_LOW, node.z), 0.009), M_BRASS, 0);
    }
  }
}

// The carriage that runs round the funnel's rim after the tune: the cart
// with the little mortar that spits the tune's balls up onto the bars and,
// coupled to it round the rim toward where the funnel's balls come from,
// the cart with the ladle that dips into the funnel for them, and the tray
// they roll down to the mortar's breech. (The balls in the ladle and on the
// tray are drawn with the others.)
fn traceCarriage(ro: vec3f, rd: vec3f, h: ptr<function, Hit>, fine: bool) {
  let base = carDir * FUNNEL_RIM + vec3f(0.0, FUNNEL_RIM_Y, 0.0);
  let la = carAngle + LADLE_TURN;
  let ladleDir = vec3f(sin(la), 0.0, cos(la));
  let ladleBase = ladleDir * FUNNEL_RIM + vec3f(0.0, FUNNEL_RIM_Y, 0.0);
  if (!nearSphere(ro, rd, (base + ladleBase) * 0.5 - (carDir + ladleDir) * 0.1 + vec3f(0.0, 0.2, 0.0), 0.62)) {
    return;
  }
  let along = vec3f(carDir.z, 0.0, -carDir.x);
  // The mortar's cart, on two wheels on the rim.
  let c = base + vec3f(0.0, 0.105, 0.0);
  let b = iBox(toBar(ro - c, carAngle), toBar(rd, carAngle), vec3f(0.12, 0.03, 0.075));
  keep(h, vec4f(b.x, fromBar(b.yzw, carAngle)), M_BRASS, MOVING);
  for (var k = 0; k < 2; k++) {
    let w = base + along * select(-0.08, 0.08, k == 1) + vec3f(0.0, 0.063, 0.0);
    keep(h, iCylinder(ro, rd, w - carDir * 0.014, w + carDir * 0.014, 0.028), M_STEEL, MOVING);
  }
  // The mortar, tipped up and in toward the bars, on its trunnions.
  let muzzle = carDir * CARRIAGE_OUT + vec3f(0.0, FUNNEL_RIM_Y + CARRIAGE_UP, 0.0);
  let bore = normalize(vec3f(0.0, 0.98, 0.0) - carDir * 0.21);
  let m = muzzle - bore * (0.035 * carKick);
  let breech = m - bore * 0.16;
  keep(h, iCylinder(ro, rd, breech - along * 0.095, breech + along * 0.095, 0.026), M_STEEL, MOVING);
  keep(h, iSphere(ro, rd, breech, 0.085), M_STEEL, MOVING);
  keep(h, iCylinder(ro, rd, breech, m - bore * 0.028, 0.085), M_STEEL, MOVING);
  keep(h, iCylinder(ro, rd, m - bore * 0.028, m, 0.097), M_BRASS, MOVING);
  keep(h, iDisc(ro, rd, m + bore * 0.002, bore, 0.077), M_HOLE, MOVING);
  // The lamp on its post at the back.
  let lamp = lampAt();
  if (fine) {
    keep(h, iCylinder(ro, rd, c + carDir * 0.06 + vec3f(0.0, 0.03, 0.0), lamp - vec3f(0.0, 0.025, 0.0), 0.008), M_CHROME, MOVING);
  }
  keep(h, iSphere(ro, rd, lamp, 0.03), M_LAMP, MOVING);

  // The ladle's cart, coupled to the mortar's.
  let lAlong = vec3f(ladleDir.z, 0.0, -ladleDir.x);
  let lc = ladleBase + vec3f(0.0, 0.105, 0.0);
  let lb = iBox(toBar(ro - lc, la), toBar(rd, la), vec3f(0.1, 0.03, 0.075));
  keep(h, vec4f(lb.x, fromBar(lb.yzw, la)), M_BRASS, MOVING);
  for (var k = 0; k < 2; k++) {
    let w = ladleBase + lAlong * select(-0.065, 0.065, k == 1) + vec3f(0.0, 0.063, 0.0);
    keep(h, iCylinder(ro, rd, w - ladleDir * 0.014, w + ladleDir * 0.014, 0.028), M_STEEL, MOVING);
  }
  keep(h, iCylinder(ro, rd, c + along * 0.12, lc - lAlong * 0.1, 0.012), M_STEEL, MOVING);
  // The tray: two rods under the balls' way, from the head (where the
  // ladle tips its balls) down to the mortar's breech, held up near the
  // head by a post from the ladle's cart.
  let head = ladleDir * (LADLE_AXLE.x + LADLE_ARM * cos(LADLE_UP)) + vec3f(0.0, LADLE_AXLE.y + LADLE_ARM * sin(LADLE_UP), 0.0);
  let foot = carDir * TRAY_FOOT.x + vec3f(0.0, TRAY_FOOT.y, 0.0) + along * TRAY_FOOT.z;
  let way = normalize(foot - head);
  let side = normalize(cross(way, vec3f(0.0, 1.0, 0.0)));
  let up = cross(side, way);
  for (var j = 0; j < 2; j++) {
    let o = side * select(-0.03, 0.03, j == 1) - up * FEED_RISE;
    keep(h, iCylinder(ro, rd, head + o - way * 0.04, foot + o + way * 0.03, 0.007), M_CHROME, MOVING);
  }
  let post = head + way * 0.1 - up * (FEED_RISE + 0.005);
  keep(h, iCylinder(ro, rd, vec3f(post.x, FUNNEL_RIM_Y + 0.135, post.z), post, 0.01), M_BRASS, MOVING);
  // The ladle: its axle, in a block on the cart's inner edge; its arm; and
  // the cup at the arm's end, which opens square to the arm (up, as it
  // lies in the funnel; out over the tray as it tips).
  let axle = ladleDir * LADLE_AXLE.x + vec3f(0.0, LADLE_AXLE.y, 0.0);
  keep(h, iCylinder(ro, rd, axle - lAlong * 0.045, axle + lAlong * 0.045, 0.022), M_STEEL, MOVING);
  let hold = lc - ladleDir * 0.075 + vec3f(0.0, 0.01, 0.0);
  keep(h, iCylinder(ro, rd, hold, axle - ladleDir * 0.01, 0.026), M_BRASS, MOVING);
  let d = vec2f(cos(ladleArm), sin(ladleArm));
  let armDir = ladleDir * d.x + vec3f(0.0, d.y, 0.0);
  let opening = ladleDir * d.y - vec3f(0.0, d.x, 0.0);
  let cup = axle + armDir * LADLE_ARM;
  keep(h, iCylinder(ro, rd, axle, cup - armDir * 0.085, 0.012), M_BRASS, MOVING + 7);
  keep(h, iCup(ro, rd, cup + opening * 0.018, 0.088, opening), M_STEEL, MOVING + 7);
}

// The rail down from the globe to cannon k (the mortar, then the gun): where
// a ball's middle is at its top, in the hole low in the globe's side, and at
// its foot, waiting at the breech.
fn feedStart(k: i32) -> vec3f {
  let way = select(normalize(vec3f(GUN.x, 0.0, GUN.z)), vec3f(mortarWay.x, 0.0, mortarWay.y), k == 0);
  return way * FEED_IN + vec3f(0.0, GLOBE_FLOOR + BALL, 0.0);
}
fn feedEnd(k: i32) -> vec3f {
  return select(GUN - gunDir * 0.14, MORTAR - mortarDir * 0.2, k == 0) + vec3f(0.0, FEED_RISE, 0.0);
}

// The rail down to cannon k, two rods under the balls' way, and the balls
// that wait on it, the first at the breech.
fn feedRail(ro: vec3f, rd: vec3f, h: ptr<function, Hit>, k: i32) {
  let start = feedStart(k);
  let end = feedEnd(k);
  let along = end - start;
  let len = length(along);
  if (!nearSphere(ro, rd, (start + end) * 0.5, len * 0.5 + 0.12)) {
    return;
  }
  let way = along / len;
  let side = normalize(cross(way, vec3f(0.0, 1.0, 0.0)));
  let up = cross(side, way);
  for (var j = 0; j < 2; j++) {
    let o = side * select(-0.03, 0.03, j == 1) - up * FEED_RISE;
    keep(h, iCylinder(ro, rd, start + o - way * 0.04, end + o + way * 0.03, 0.007), M_CHROME, 0);
  }
  for (var j = 0; j < RAIL_MAX; j++) {
    let e = driveData(RAIL_AT + k * RAIL_MAX + j);
    if (e.w > 0.5) {
      keep(h, iSphere(ro, rd, mix(start, end, e.x), e.y), M_LIFT, FEED_ID + k * RAIL_MAX + j);
    }
  }
}

// A gear on an upright axle through c, from y0 to y1: its teeth reach out to
// rTip and its gaps in to rRoot, and it is turned by `turn`. Met first on the
// cylinder round its tips; in a gap, on the one round its roots, or on the
// side of the tooth between.
fn iGear(ro: vec3f, rd: vec3f, c: vec2f, y0: f32, y1: f32, rTip: f32, rRoot: f32, teeth: f32, turn: f32) -> vec4f {
  let a = vec3f(c.x, y0, c.y);
  let b = vec3f(c.x, y1, c.y);
  let tip = iCylinder(ro, rd, a, b, rTip);
  if (tip.x <= 0.0) {
    return vec4f(-1.0);
  }
  let q = (ro + rd * tip.x).xz - c;
  let ang = atan2(q.x, q.y);
  let f = fract((ang - turn) * teeth / TAU);
  if (f < 0.5 || (abs(tip.z) > 0.5 && dot(q, q) < rRoot * rRoot)) {
    return tip;
  }
  let root = iCylinder(ro, rd, a, b, rRoot);
  if (root.x <= 0.0) {
    return vec4f(-1.0);
  }
  let qr = (ro + rd * root.x).xz - c;
  if (fract((atan2(qr.x, qr.y) - turn) * teeth / TAU) >= 0.5) {
    return root;
  }
  let way = vec3f(cos(ang), 0.0, -sin(ang));
  return vec4f(tip.x, select(way, -way, f > 0.75));
}

// The pins on the barrel the ray passes: only those in the thin shell they
// stand out into, where it crosses it, on the tracks at the height it
// crosses at.
fn tracePins(ro: vec3f, rd: vec3f, h: ptr<function, Hit>) {
  let shell = inTube(ro, rd, vec2f(0.0), CROWN_R + PIN_R);
  if (shell.y < max(shell.x, 0.0)) {
    return;
  }
  let ta = max(shell.x, 0.0);
  var tb = shell.y;
  let inner = inTube(ro, rd, vec2f(0.0), CROWN_R);
  if (inner.y > inner.x && inner.x > ta) {
    tb = inner.x;
  }
  let pa = ro + rd * ta;
  let pb = ro + rd * tb;
  let aa = atan2(pa.x, pa.z);
  let ab = aa + wrapAngle(atan2(pb.x, pb.z) - aa);
  var tracks = TRACKS;
  for (var v = 0; v < 4; v++) {
    let y = tracks[v];
    if (min(pa.y, pb.y) > y + PIN_R || max(pa.y, pb.y) < y - PIN_R) {
      continue;
    }
    let ka = slotAt(v, aa);
    let kb = ka + (aa - ab) * 8.0 / TAU * 12.0;
    let k0 = ceil(min(ka, kb) - 0.45);
    let k1 = min(floor(max(ka, kb) + 0.45), k0 + 5.0);
    for (var k = k0; k <= k1; k += 1.0) {
      let s = pinHeight(pinChance(v, k));
      if (s <= 0.0) {
        continue;
      }
      let a = pinTurn(v, k);
      keep(h, iSphere(ro, rd, vec3f(sin(a) * CROWN_R, y, cos(a) * CROWN_R), PIN_R * s), M_PIN, MOVING + 11);
    }
  }
}

// The governor on top of the globe: two balls on arms from a spindle, which
// fly out as it turns faster, pulling a sleeve up the spindle.
fn traceGovernor(ro: vec3f, rd: vec3f, h: ptr<function, Hit>) {
  if (!nearSphere(ro, rd, vec3f(0.0, 5.96, 0.0), 0.62)) {
    return;
  }
  let cap = GLOBE.y + GLOBE_R;
  keep(h, iCylinder(ro, rd, vec3f(0.0, cap - 0.035, 0.0), vec3f(0.0, cap + 0.03, 0.0), 0.075), M_BRASS, 2);
  keep(h, iCylinder(ro, rd, vec3f(0.0, cap, 0.0), vec3f(0.0, GOV_TOP + 0.08, 0.0), 0.016), M_CHROME, 0);
  keep(h, iCylinder(ro, rd, vec3f(0.0, GOV_TOP - 0.03, 0.0), vec3f(0.0, GOV_TOP + 0.03, 0.0), 0.034), M_BRASS, 2);
  keep(h, iSphere(ro, rd, vec3f(0.0, GOV_TOP + 0.1, 0.0), 0.032), M_BRASS, 2);
  let th = radians(mix(18.0, 62.0, govLift));
  let half = 0.5 * GOV_ARM;
  let reach = 0.005 + half * sin(th);
  let ys = GOV_TOP - half * cos(th) - sqrt(max(half * half - reach * reach, 0.0));
  keep(h, iCylinder(ro, rd, vec3f(0.0, ys - 0.03, 0.0), vec3f(0.0, ys + 0.03, 0.0), 0.034), M_BRASS, MOVING + 13);
  for (var k = 0; k < 2; k++) {
    let a = govTurn + f32(k) * PI;
    let out = vec3f(sin(a), 0.0, cos(a));
    let pivot = out * 0.035 + vec3f(0.0, GOV_TOP, 0.0);
    let arm = out * sin(th) - vec3f(0.0, cos(th), 0.0);
    let ball = pivot + arm * GOV_ARM;
    keep(h, iCylinder(ro, rd, pivot, ball, 0.009), M_CHROME, MOVING + 13);
    keep(h, iSphere(ro, rd, ball, GOV_BALL), M_BRASS, MOVING + 13);
    keep(h, iCylinder(ro, rd, pivot + arm * half, out * 0.03 + vec3f(0.0, ys, 0.0), 0.006), M_CHROME, MOVING + 13);
  }
}

fn traceCrown(ro: vec3f, rd: vec3f, h: ptr<function, Hit>, fine: bool) {
  traceGovernor(ro, rd, h);
  if (!nearSphere(ro, rd, vec3f(0.0, 4.72, 0.0), 1.85)) {
    return;
  }
  // The still flange under the barrel, which the marimba hangs from.
  keep(h, iCylinder(ro, rd, vec3f(0.0, FLANGE_LOW, 0.0), vec3f(0.0, CROWN_LOW - 0.008, 0.0), FLANGE_R), M_BRASS, 2);
  // The barrel, and the ring of teeth round its foot.
  keep(h, iCylinder(ro, rd, vec3f(0.0, CROWN_LOW + 0.045, 0.0), vec3f(0.0, CROWN_HIGH, 0.0), CROWN_R), M_BRASS, MOVING + 11);
  keep(h, iGear(ro, rd, vec2f(0.0), CROWN_LOW, CROWN_LOW + 0.045, CROWN_R + 0.045, CROWN_R + 0.018, RING_TEETH, barrelTurn), M_STEEL, MOVING + 11);
  // The still roof over it: its lip, and the cone up to the globe's collar.
  keep(h, iCylinder(ro, rd, vec3f(0.0, CROWN_HIGH + 0.005, 0.0), vec3f(0.0, CROWN_HIGH + 0.04, 0.0), CROWN_R + 0.03), M_CHROME, 0);
  keep(h, iCone(ro, rd, vec3f(0.0, CROWN_HIGH + 0.04, 0.0), vec3f(0.0, ROOF_TOP, 0.0), CROWN_R + 0.02, 0.28), M_BRASS, 2);
  // The collar the globe sits in; its top is the globe's floor.
  keep(h, iCylinder(ro, rd, vec3f(0.0, ROOF_TOP - 0.02, 0.0), vec3f(0.0, GLOBE_FLOOR - 0.025, 0.0), 0.27), M_BRASS, 2);
  keep(h, iCylinder(ro, rd, vec3f(0.0, GLOBE_FLOOR - 0.025, 0.0), vec3f(0.0, GLOBE_FLOOR, 0.0), 0.29), M_CHROME, 0);
  if (fine) {
    tracePins(ro, rd, h);
    // The fingers that read the pins, each hung from the roof's lip.
    var fingers = FINGERS;
    var tracks = TRACKS;
    for (var v = 0; v < 4; v++) {
      let a = radians(fingers[v]);
      let out = vec3f(sin(a), 0.0, cos(a));
      let y = tracks[v];
      let pivot = out * 0.81 + vec3f(0.0, y + 0.075, 0.0);
      let hook = out * 0.81 + vec3f(0.0, CROWN_HIGH + 0.022, 0.0);
      let tip = out * (CROWN_R + 0.008 + PIN_R * fingerLift(v)) + vec3f(0.0, y, 0.0);
      keep(h, iCylinder(ro, rd, out * (CROWN_R + 0.02) + vec3f(0.0, CROWN_HIGH + 0.022, 0.0), hook, 0.008), M_STEEL, 0);
      keep(h, iCylinder(ro, rd, hook, pivot, 0.007), M_STEEL, 0);
      keep(h, iSphere(ro, rd, pivot, 0.014), M_STEEL, 0);
      keep(h, iCylinder(ro, rd, pivot, tip, 0.006), M_STEEL, MOVING + 12);
      keep(h, iSphere(ro, rd, tip, 0.01), M_PIN, MOVING + 12);
    }
    // The pinion the ring of teeth turns, and the flywheel under it, on an
    // axle held from the roof and from the head of the column.
    let pw = radians(PINION_AT);
    let pc = vec2f(sin(pw), cos(pw)) * PINION_OUT;
    let axle = vec3f(pc.x, 0.0, pc.y);
    let spin = 0.1536 - barrelTurn * RING_TEETH / PINION_TEETH;
    if (nearSphere(ro, rd, axle + vec3f(0.0, 4.2, 0.0), 0.5)) {
      keep(h, iGear(ro, rd, pc, CROWN_LOW, CROWN_LOW + 0.045, 0.17, 0.143, PINION_TEETH, spin), M_BRASS, MOVING + 15);
      keep(h, iCylinder(ro, rd, axle + vec3f(0.0, 3.78, 0.0), axle + vec3f(0.0, CROWN_HIGH + 0.03, 0.0), 0.016), M_CHROME, 0);
      keep(h, iCylinder(ro, rd, axle * 0.8 + vec3f(0.0, CROWN_HIGH + 0.022, 0.0), axle + vec3f(0.0, CROWN_HIGH + 0.022, 0.0), 0.016), M_BRASS, 0);
      keep(h, iCylinder(ro, rd, axle * (COLUMN_R / PINION_OUT) + vec3f(0.0, 3.8, 0.0), axle + vec3f(0.0, 3.8, 0.0), 0.014), M_BRASS, 0);
      keep(h, iTube(ro, rd, pc, 0.2, 3.86, 3.9), M_BRASS, 2);
      keep(h, iAnnulus(ro, rd, pc, 3.9, 0.17, 0.2), M_BRASS, 2);
      keep(h, iAnnulus(ro, rd, pc, 3.86, 0.17, 0.2), M_BRASS, 2);
      keep(h, iCylinder(ro, rd, axle + vec3f(0.0, 3.85, 0.0), axle + vec3f(0.0, 3.91, 0.0), 0.04), M_BRASS, 2);
      for (var j = 0; j < 6; j++) {
        let s = spin + f32(j) * TAU / 6.0;
        let w = vec3f(sin(s), 0.0, cos(s));
        keep(h, iCylinder(ro, rd, axle + w * 0.035 + vec3f(0.0, 3.88, 0.0), axle + w * 0.175 + vec3f(0.0, 3.88, 0.0), 0.011), M_BRASS, MOVING + 15);
      }
    }
  }
  // The turret: a ring round the globe, turned toward the cymbal it fires
  // at, on three posts.
  let ty = TURRET.y;
  keep(h, iTube(ro, rd, vec2f(0.0), 0.49, ty - 0.03, ty + 0.03), M_BRASS, MOVING + 6);
  keep(h, iAnnulus(ro, rd, vec2f(0.0), ty + 0.03, 0.44, 0.49), M_BRASS, MOVING + 6);
  keep(h, iAnnulus(ro, rd, vec2f(0.0), ty - 0.03, 0.44, 0.49), M_BRASS, MOVING + 6);
  let muzzle = TURRET + turretDir * TURRET_R + vec3f(0.0, 0.04, 0.0);
  let breech = TURRET + turretDir * 0.47;
  let bore = normalize(muzzle - breech);
  keep(h, iCylinder(ro, rd, breech, muzzle, 0.024), M_STEEL, MOVING + 6);
  keep(h, iCylinder(ro, rd, muzzle - bore * 0.03, muzzle, 0.031), M_BRASS, MOVING + 6);
  if (fine) {
    keep(h, iDisc(ro, rd, muzzle + bore * 0.002, bore, 0.017), M_HOLE, MOVING + 6);
    for (var k = 0; k < 3; k++) {
      let a = f32(k) * TAU / 3.0;
      let out = vec3f(sin(a), 0.0, cos(a)) * 0.465;
      keep(h, iCylinder(ro, rd, out + vec3f(0.0, roofY(0.465) - 0.01, 0.0), out + vec3f(0.0, ty - 0.03, 0.0), 0.009), M_BRASS, 0);
    }
  }
  // The mortar on its bracket from the roof, turned toward the kettledrum.
  let way = vec3f(mortarWay.x, 0.0, mortarWay.y);
  let side = vec3f(mortarWay.y, 0.0, -mortarWay.x);
  let foot = vec3f(MORTAR.x, roofY(0.66), MORTAR.z);
  keep(h, iCylinder(ro, rd, way * 0.6 + vec3f(0.0, foot.y, 0.0), foot, 0.04), M_BRASS, 0);
  keep(h, iCylinder(ro, rd, foot, MORTAR - vec3f(0.0, 0.05, 0.0), 0.035), M_BRASS, 0);
  keep(h, iCylinder(ro, rd, MORTAR - side * 0.14, MORTAR + side * 0.14, 0.045), M_STEEL, 0);
  let mm = mortarBase + mortarDir * MORTAR_LEN;
  keep(h, iSphere(ro, rd, mortarBase - mortarDir * 0.12, 0.1), M_STEEL, MOVING + 4);
  keep(h, iCylinder(ro, rd, mortarBase - mortarDir * 0.12, mm - mortarDir * 0.07, 0.1), M_STEEL, MOVING + 4);
  keep(h, iCylinder(ro, rd, mm - mortarDir * 0.07, mm, 0.125), M_BRASS, MOVING + 4);
  keep(h, iDisc(ro, rd, mm + mortarDir * 0.002, mortarDir, 0.075), M_HOLE, MOVING + 4);
  // The gun on the right, on a ball joint on its bracket, its barrel
  // toward the snare.
  let gw = normalize(vec3f(GUN.x, 0.0, GUN.z));
  let gf = vec3f(GUN.x, roofY(0.66), GUN.z);
  keep(h, iCylinder(ro, rd, gw * 0.6 + vec3f(0.0, gf.y, 0.0), gf, 0.04), M_BRASS, 0);
  keep(h, iCylinder(ro, rd, gf, GUN, 0.035), M_BRASS, 0);
  let gm = gunBase + gunDir * GUN_LEN;
  keep(h, iSphere(ro, rd, gunBase, 0.085), M_BRASS, MOVING + 5);
  keep(h, iCylinder(ro, rd, gunBase - gunDir * 0.1, gm - gunDir * 0.06, 0.062), M_STEEL, MOVING + 5);
  keep(h, iCylinder(ro, rd, gm - gunDir * 0.06, gm, 0.078), M_BRASS, MOVING + 5);
  keep(h, iDisc(ro, rd, gm + gunDir * 0.002, gunDir, 0.048), M_HOLE, MOVING + 5);
  // The rails down to them from the globe.
  if (fine) {
    feedRail(ro, rd, h, 0);
    feedRail(ro, rd, h, 1);
  }
  // The cymbals, each on a boom up from the roof and a rod through its
  // middle, under a felt and a wing nut.
  var angles = CYMBAL_ANGLES;
  for (var i = 0; i < 6; i++) {
    let a = radians(angles[i]);
    let out = vec3f(sin(a), 0.0, cos(a));
    let c = cymbalAt(i);
    let up = cymbalUp(i);
    let elbow = c - up * 0.2;
    keep(h, iCylinder(ro, rd, out * 0.6 + vec3f(0.0, roofY(0.6) - 0.01, 0.0), elbow, 0.016), M_CHROME, 0);
    keep(h, iSphere(ro, rd, elbow, 0.024), M_CHROME, 0);
    if (!nearSphere(ro, rd, c, CYMBAL_R + 0.2)) {
      continue;
    }
    keep(h, iCylinder(ro, rd, elbow, c + up * 0.11, 0.008), M_STEEL, 0);
    keep(h, iThinCone(ro, rd, c, up, 0.075, 0.026, CYMBAL_R, 0.0), M_CYMBAL, i);
    keep(h, iThinCone(ro, rd, c, up, 0.012, 0.07, 0.075, 0.026), M_CYMBAL, i);
    if (fine) {
      keep(h, iCylinder(ro, rd, c + up * 0.068, c + up * 0.09, 0.028), M_FELT, 0);
      keep(h, iSphere(ro, rd, c + up * 0.105, 0.017), M_CHROME, 0);
    }
  }
}

fn traceStrings(ro: vec3f, rd: vec3f, h: ptr<function, Hit>, fine: bool) {
  if (!hitsBox(ro, rd, vec3f(NUT_X - 0.42, DAIS_Y - 0.01, BOARD_BACK - 0.02), vec3f(BRIDGE_X + 0.34, 0.86, 4.26))) {
    return;
  }
  // The body, its top the fretboard.
  let w = iWedge(ro, rd);
  keep(h, w, select(M_WOOD, M_EBONY, dot(w.yzw, BOARD_N) > 0.99), 1);
  // The nut and the bridge the strings run between, and the tailpiece they
  // are tied to.
  let mid = boardAt(1.5);
  keep(h, iBoardBox(ro, rd, mid + vec3f(NUT_X - 0.012, 0.0, 0.0) - BOARD_N * 0.034, vec3f(0.012, 0.26, 0.026)), M_BONE, 0);
  keep(h, iBoardBox(ro, rd, mid + vec3f(BRIDGE_X + 0.022, 0.0, 0.0) - BOARD_N * 0.034, vec3f(0.022, 0.25, 0.026)), M_BRASS, 0);
  keep(h, iBoardBox(ro, rd, mid + vec3f(BRIDGE_X + 0.2, 0.0, 0.0) - BOARD_N * 0.03, vec3f(0.08, 0.22, 0.012)), M_BRASS, 0);
  // The strings, each from its peg on the headstock to the tailpiece. The
  // one that sounds is a blur as it rings (see airGlow): past the finger
  // only a string at rest is solid.
  let s = uDrive[8].x;
  let clampX = uDrive[8].y;
  let ring = uDrive[8].z;
  for (var k = 0; k < 4; k++) {
    let fk = f32(k);
    let at = boardAt(fk);
    let r = 0.024 - 0.004 * fk;
    let peg = vec3f(NUT_X - 0.1 - 0.08 * fk, at.y, at.z);
    keep(h, iCylinder(ro, rd, peg, vec3f(clampX, at.y, at.z), r), M_STRING, k);
    let sounding = max(1.0 - abs(s - fk), 0.0);
    if (sounding * sstep(0.05, 0.3, ring) < 0.5) {
      keep(h, iCylinder(ro, rd, vec3f(clampX, at.y, at.z), vec3f(BRIDGE_X, at.y, at.z), r), M_STRING, k);
    }
    keep(h, iCylinder(ro, rd, vec3f(BRIDGE_X, at.y, at.z), vec3f(BRIDGE_X + 0.16, at.y, at.z), r), M_STRING, k);
    keep(h, iCylinder(ro, rd, peg - BOARD_N * 0.045, peg + BOARD_N * 0.03, 0.022), M_CHROME, 0);
  }
  // The finger that stops the sounding string, on a block that rides a rail
  // along the top of the board.
  let rail = boardAt(3.0) + BOARD_UP * 0.12 + BOARD_N * 0.05;
  keep(h, iCylinder(ro, rd, rail + vec3f(NUT_X, 0.0, 0.0), rail + vec3f(BRIDGE_X, 0.0, 0.0), 0.014), M_CHROME, 0);
  if (fine) {
    for (var k = 0; k < 2; k++) {
      let x = select(NUT_X + 0.02, BRIDGE_X - 0.02, k == 1);
      keep(h, iCylinder(ro, rd, rail + vec3f(x, 0.0, 0.0) - BOARD_N * 0.09, rail + vec3f(x, 0.0, 0.0), 0.012), M_CHROME, 0);
    }
  }
  let block = rail + vec3f(clampX, 0.0, 0.0);
  keep(h, iBoardBox(ro, rd, block, vec3f(0.045, 0.04, 0.035)), M_BRASS, MOVING + 10);
  let pad = boardAt(s) + vec3f(clampX, 0.0, 0.0) + BOARD_N * 0.032;
  keep(h, iCylinder(ro, rd, block, pad + BOARD_N * 0.01, 0.01), M_CHROME, MOVING + 10);
  keep(h, iBoardBox(ro, rd, pad, vec3f(0.018, 0.022, 0.012)), M_FELT, MOVING + 10);
}

fn traceOrgan(ro: vec3f, rd: vec3f, h: ptr<function, Hit>, fine: bool) {
  if (!hitsBox(ro, rd, vec3f(-2.55, DAIS_Y, -4.45), vec3f(2.55, 3.8, -3.1))) {
    return;
  }
  // The wind chest the pipes stand on: six cases along the arc, with a
  // brass moulding round the top of each.
  for (var j = 0; j < 6; j++) {
    let a = radians(ORGAN_FIRST + 4.0 - (f32(j) + 0.5) * 68.0 / 6.0);
    let w = vec3f(sin(a), 0.0, cos(a)) * ORGAN_R;
    let c = w + vec3f(0.0, (DAIS_Y + CHEST_TOP) * 0.5, 0.0);
    let b = iBox(toBar(ro - c, a), toBar(rd, a), vec3f(0.415, (CHEST_TOP - DAIS_Y) * 0.5, 0.24));
    keep(h, vec4f(b.x, fromBar(b.yzw, a)), M_WOOD, 2);
    if (fine) {
      let m = w + vec3f(0.0, CHEST_TOP - 0.015, 0.0);
      let bm = iBox(toBar(ro - m, a), toBar(rd, a), vec3f(0.42, 0.022, 0.255));
      keep(h, vec4f(bm.x, fromBar(bm.yzw, a)), M_BRASS, 0);
    }
  }
  // The pipes: each a cone of a foot up from the chest to its mouth, and
  // above it the body, open at the top.
  for (var k = 0; k < PIPES; k++) {
    let a = pipeAngle(f32(k));
    let w = vec3f(sin(a), 0.0, cos(a)) * ORGAN_R;
    let top = pipeTop(k);
    let r = pipeR(k);
    if (!nearSphere(ro, rd, w + vec3f(0.0, (CHEST_TOP + top) * 0.5, 0.0), (top - CHEST_TOP) * 0.5 + r + 0.02)) {
      continue;
    }
    keep(h, iCone(ro, rd, w + vec3f(0.0, CHEST_TOP, 0.0), w + vec3f(0.0, PIPE_MOUTH, 0.0), r * 0.42, r), M_PIPE, k);
    keep(h, iCylinder(ro, rd, w + vec3f(0.0, PIPE_MOUTH, 0.0), w + vec3f(0.0, top, 0.0), r), M_PIPE, k);
    if (fine) {
      keep(h, iCylinder(ro, rd, w + vec3f(0.0, PIPE_MOUTH - 0.012, 0.0), w + vec3f(0.0, PIPE_MOUTH + 0.008, 0.0), r + 0.006), M_BRASS, 0);
    }
  }
  // The crown on the pipe of the key's tonic, risen out of it as sure as
  // the key is until it sits on its rim, and turning slowly with the
  // barrel.
  if (crownSure > 0.02) {
    let a = pipeAngle(crownAt);
    let k0 = i32(floor(crownAt));
    let y = mix(pipeTop(k0), pipeTop(k0 + 1), fract(crownAt)) + mix(-0.2, 0.02, crownSure);
    let c = vec3f(sin(a), 0.0, cos(a)) * ORGAN_R;
    if (nearSphere(ro, rd, c + vec3f(0.0, y + 0.04, 0.0), 0.2)) {
      keep(h, iTube(ro, rd, c.xz, 0.105, y - 0.025, y + 0.025), M_GOLD, 0);
      for (var j = 0; j < 5; j++) {
        let b = f32(j) * TAU / 5.0 + barrelTurn * 0.5;
        let o = vec3f(sin(b), 0.0, cos(b)) * 0.092;
        let point = c + o * 1.06 + vec3f(0.0, y + 0.11, 0.0);
        keep(h, iCone(ro, rd, c + o + vec3f(0.0, y + 0.02, 0.0), point, 0.024, 0.003), M_GOLD, 0);
        if (fine) {
          keep(h, iSphere(ro, rd, point, 0.01), M_GOLD, 0);
        }
      }
    }
  }
}

// The two rails of a spiral track round the tower, RAIL_GAP either side of
// its middle line `r` out from the axis: their middles at the height
// y0 + (th - th0) dy at the angle th round the tower, from th0 up to th1, in
// straight pieces 24 to a turn; and every quarter turn a strut under them,
// from struts.x out to struts.y, and from struts.z out to struts.w if that
// is further. Only the pieces where the ray crosses the shell they wind
// round in, at the heights it crosses at.
fn spiralRails(ro: vec3f, rd: vec3f, h: ptr<function, Hit>, r: f32, th0: f32, th1: f32, y0: f32, dy: f32, struts: vec4f) {
  let outer = inTube(ro, rd, vec2f(0.0), r + RAIL_GAP + 0.02);
  let t0 = max(outer.x, 0.0);
  if (outer.y <= t0) {
    return;
  }
  let inner = inTube(ro, rd, vec2f(0.0), r - RAIL_GAP - 0.02);
  var spans = array<vec2f, 2>(vec2f(t0, outer.y), vec2f(1.0, 0.0));
  if (inner.y > inner.x) {
    spans[0] = vec2f(t0, min(outer.y, inner.x));
    spans[1] = vec2f(max(t0, inner.y), outer.y);
  }
  let pieces = i32(ceil((th1 - th0) / RUN_STEP));
  for (var s = 0; s < 2; s++) {
    let sp = spans[s];
    if (sp.y <= sp.x) {
      continue;
    }
    let pa = ro + rd * sp.x;
    let pb = ro + rd * sp.y;
    let fa = atan2(pa.x, pa.z);
    let fb = fa + wrapAngle(atan2(pb.x, pb.z) - fa);
    let flo = min(fa, fb) - 0.03;
    let fhi = max(fa, fb) + 0.03;
    let lo = max(th0 + (min(pa.y, pb.y) - 0.02 - y0) / dy, th0);
    let hi = min(th0 + (max(pa.y, pb.y) + 0.02 - y0) / dy, th1);
    if (hi < lo) {
      continue;
    }
    let m0 = ceil((lo - fhi) / TAU);
    let m1 = floor((hi - flo) / TAU);
    for (var m = m0; m <= min(m1, m0 + 3.0); m += 1.0) {
      let a0 = max(flo + TAU * m, lo);
      let a1 = min(fhi + TAU * m, hi);
      if (a1 < a0) {
        continue;
      }
      let j0 = max(i32(floor((a0 - th0) / RUN_STEP)), 0);
      let j1 = min(min(i32(floor((a1 - th0) / RUN_STEP)), j0 + 8), pieces - 1);
      for (var j = j0; j <= j1; j++) {
        let ta = th0 + f32(j) * RUN_STEP;
        let tb = min(ta + RUN_STEP, th1);
        let wa = vec3f(sin(ta), 0.0, cos(ta));
        let wb = vec3f(sin(tb), 0.0, cos(tb));
        let ya = vec3f(0.0, y0 + (ta - th0) * dy, 0.0);
        let yb = vec3f(0.0, y0 + (tb - th0) * dy, 0.0);
        keep(h, iCylinder(ro, rd, wa * (r - RAIL_GAP) + ya, wb * (r - RAIL_GAP) + yb, RAIL_R), M_BRASS, 0);
        keep(h, iCylinder(ro, rd, wa * (r + RAIL_GAP) + ya, wb * (r + RAIL_GAP) + yb, RAIL_R), M_BRASS, 0);
        if (j % 6 == 3) {
          let under = ya - vec3f(0.0, 0.012, 0.0);
          keep(h, iCylinder(ro, rd, wa * struts.x + under, wa * struts.y + under, 0.007), M_BRASS, 0);
          if (struts.w > struts.z) {
            keep(h, iCylinder(ro, rd, wa * struts.z + under, wa * struts.w + under, 0.007), M_BRASS, 0);
          }
        }
      }
    }
  }
}

// The run winding down round the column, the port it leaves the lift by and
// the chute at its foot, and the balls on it.
fn traceRun(ro: vec3f, rd: vec3f, h: ptr<function, Hit>, fine: bool) {
  let foot = runAt(1.0);
  let plan = chutePlan();
  let tip = chuteAt(plan).xyz;
  let chute = nearSphere(ro, rd, (foot + tip) * 0.5 - vec3f(0.0, 0.05, 0.0), 0.5 * length(tip - foot) + 0.35);
  var near = false;
  let outer = inTube(ro, rd, vec2f(0.0), RUN_R + RAIL_GAP + 0.08);
  if (outer.y > max(outer.x, 0.0)) {
    let ya = ro.y + rd.y * max(outer.x, 0.0);
    let yb = ro.y + rd.y * outer.y;
    near = max(ya, yb) > RUN_LOW - 0.05 && min(ya, yb) < PORT_Y + 0.15;
  }
  if (!near && !chute) {
    return;
  }
  for (var k = 0; k < RUN_MAX; k++) {
    let e = driveData(RUN_AT + k);
    if (e.w > 0.5) {
      keep(h, iSphere(ro, rd, runPlace(e.x), e.y), M_LIFT, RUN_ID + k);
    }
  }
  if (!fine) {
    return;
  }
  if (chute) {
    // The chute's rails, on from the run's (a short piece joins them), in
    // straight pieces round its bends: four round the first, five round the
    // second. Nothing stands under it in the funnel, where the balls go
    // round, nor reaches over to the rim past them: braces from the column
    // hold it, at the end of its first bend and part way round its second.
    let along = vec3f(-cos(RUN_TH0), 0.0, sin(RUN_TH0));
    let out = vec3f(sin(RUN_TH0), 0.0, cos(RUN_TH0));
    let l0 = CHUTE_BENDS.x * 0.5 * PI;
    let l1 = l0 + chuteStraight();
    var was = array<vec3f, 2>(vec3f(0.0), vec3f(0.0));
    for (var j = 0; j <= 10; j++) {
      let q = select(l1 + (plan - l1) * f32(j - 5) / 5.0, l0 * f32(j) / 4.0, j <= 4);
      let c = chuteAt(q);
      let way = normalize((along * cos(c.w) + out * sin(c.w)) * plan - vec3f(0.0, CHUTE_DROP, 0.0));
      let side = normalize(cross(way, vec3f(0.0, 1.0, 0.0)));
      let up = cross(side, way);
      for (var r = 0; r < 2; r++) {
        let g = select(-RAIL_GAP, RAIL_GAP, r == 1);
        let at = c.xyz + side * g - up * RAIL_DROP;
        var start = was[r];
        if (j == 0) {
          start = out * (RUN_R + dot(side, out) * g) + vec3f(0.0, RUN_LOW + RAIL_UP, 0.0);
        }
        keep(h, iCylinder(ro, rd, start, at, RAIL_R), M_BRASS, 0);
        was[r] = at;
      }
      if (j == 4 || j == 8) {
        let under = c.xyz - up * (RAIL_DROP + 0.012);
        let w = normalize(vec3f(under.x, 0.0, under.z));
        keep(h, iCylinder(ro, rd, w * COLUMN_R + vec3f(0.0, under.y, 0.0), under, 0.009), M_BRASS, 0);
      }
    }
  }
  if (!near) {
    return;
  }
  // The port in the column the balls come out of onto it.
  let pw = vec3f(sin(PORT_ANGLE), 0.0, cos(PORT_ANGLE));
  let pa = pw * (COLUMN_R - 0.02) + vec3f(0.0, PORT_Y - PORT_DROP * (COLUMN_R - 0.02 - LIFT_R) / PORT_LEN, 0.0);
  let pb = pw * (RUN_R - 0.035) + vec3f(0.0, PORT_Y - PORT_DROP * (RUN_R - 0.035 - LIFT_R) / PORT_LEN, 0.0);
  let bore = normalize(pb - pa);
  keep(h, iCylinder(ro, rd, pa, pb, 0.085), M_BRASS, 0);
  keep(h, iDisc(ro, rd, pb + bore * 0.002, bore, 0.075), M_HOLE, 0);
  // The rails, held from the column.
  spiralRails(ro, rd, h, RUN_R, RUN_TH0, PORT_ANGLE, RUN_LOW + RAIL_UP, RUN_DY, vec4f(COLUMN_R, RUN_R + RAIL_GAP, 0.0, 0.0));
}

// Ball i of the table: where it is and its radius; its velocity, and its
// voice and light; and how far it has turned (a quaternion). The first
// nFlights are in flight; then come the rest in the air, those in the funnel
// and those in the globe.
fn ballAt(i: i32) -> vec4f {
  return driveData(3 * i);
}
fn ballMove(i: i32) -> vec4f {
  return driveData(3 * i + 1);
}
fn ballTurn(i: i32) -> vec4f {
  return driveData(3 * i + 2);
}
// The arc ball i, in flight, flies along: where it set out and how high the
// arc rises above the straight way, and where it is going and how far along
// it is.
fn ballFrom(i: i32) -> vec4f {
  return driveData(ARC_AT + 2 * i);
}
fn ballTo(i: i32) -> vec4f {
  return driveData(ARC_AT + 2 * i + 1);
}

// Whether p is where the funnel's balls are (in its bowl, or in the trough
// under its throat), or where the globe's are.
fn inFunnel(p: vec3f) -> bool {
  return length(p.xz) < FUNNEL_RIM + 0.2 && p.y < FUNNEL_RIM_Y + 0.4 && p.y > TROUGH_Y - 0.2;
}
fn inGlobe(p: vec3f) -> bool {
  return distance(p, GLOBE) < GLOBE_R + 0.1;
}

fn traceBalls(ro: vec3f, rd: vec3f, h: ptr<function, Hit>) {
  let air = nFlights + nAir;
  for (var i = 0; i < air; i++) {
    let b = ballAt(i);
    keep(h, iSphere(ro, rd, b.xyz, b.w), M_BALL, i);
  }
  if (nFunnel > 0) {
    let span = inTube(ro, rd, vec2f(0.0), FUNNEL_RIM + 0.17);
    if (span.y > max(span.x, 0.0)) {
      let ya = ro.y + rd.y * max(span.x, 0.0);
      let yb = ro.y + rd.y * span.y;
      if (min(ya, yb) < FUNNEL_RIM_Y + 0.4 && max(ya, yb) > -0.05) {
        for (var i = air; i < air + nFunnel; i++) {
          let b = ballAt(i);
          keep(h, iSphere(ro, rd, b.xyz, b.w), M_BALL, i);
        }
      }
    }
  }
  if (nGlobe > 0 && nearSphere(ro, rd, GLOBE, GLOBE_R + 0.1)) {
    let lo = air + nFunnel;
    for (var i = lo; i < lo + nGlobe; i++) {
      let b = ballAt(i);
      keep(h, iSphere(ro, rd, b.xyz, b.w), M_BALL, i);
    }
  }
}

// The lift's place m: 0 if it holds no ball, 1 if its ball came in through
// the gate, 2 if up from the store under the column; and how high its ball
// is (its middle, as if it were on the spiral).
fn liftFlag(m: f32) -> f32 {
  let k = i32(m) & (LIFT_SLOTS - 1);
  return driveData(LIFT_AT + k / 4)[k % 4];
}
fn liftHeight(m: f32) -> f32 {
  return LIFT_LOW + LIFT_PITCH * (liftTurns - m / f32(RODS));
}
// Where the ball of the lift's place at height y (as if on the spiral) is
// drawn: rolling in from the gate as it is taken up, if it came that way,
// then on the spiral, and in the riser climbing twice as fast.
fn liftDraw(y: f32, gate: bool) -> vec3f {
  let a = GATE_ANGLE + TAU * (y - LIFT_LOW) / LIFT_PITCH;
  let on = vec3f(sin(a) * LIFT_R, y, cos(a) * LIFT_R);
  if (gate && y < LIFT_LOW + 0.25 * LIFT_PITCH) {
    let gate = vec3f(sin(GATE_ANGLE) * TROUGH_R, TROUGH_Y + BALL, cos(GATE_ANGLE) * TROUGH_R);
    return mix(gate, on, sstep(LIFT_LOW, LIFT_LOW + 0.25 * LIFT_PITCH, y));
  }
  if (y > RISER_FROM) {
    return vec3f(0.0, RISER_TOP + BALL - 2.0 * (RISER_TOP + BALL - y), 0.0);
  }
  return on;
}
// The ball in the lift's place m, if it has one where it shows: not yet
// taken up, nor hidden in the crown, nor out of the riser's top (where it
// comes loose).
fn liftBall(ro: vec3f, rd: vec3f, h: ptr<function, Hit>, m: f32) {
  let y = liftHeight(m);
  if (y < LIFT_LOW || y >= RISER_TOP + BALL || (y > HEAD_LOW + 0.12 && y < RISER_FROM)) {
    return;
  }
  let f = liftFlag(m);
  if (f > 0.5) {
    keep(h, iSphere(ro, rd, liftDraw(y, f < 1.5), BALL), M_LIFT, LIFT_ID + 256 + i32(m));
  }
}

fn traceLift(ro: vec3f, rd: vec3f, h: ptr<function, Hit>, fine: bool) {
  let n = f32(RODS);
  // The one coming in through the gate.
  liftBall(ro, rd, h, floor(n * liftTurns));
  // Up the spiral, where the ray crosses the column.
  let span = inTube(ro, rd, vec2f(0.0), COLUMN_R);
  if (span.y > max(span.x, 0.0)) {
    let ya = ro.y + rd.y * max(span.x, 0.0);
    let yb = ro.y + rd.y * span.y;
    let lo = clamp(min(ya, yb), FOOT_TOP, HEAD_LOW) - BALL;
    let hi = clamp(max(ya, yb), FOOT_TOP, HEAD_LOW) + BALL;
    // Place m's ball is at height LIFT_LOW + LIFT_PITCH (turns - m/RODS).
    let m0 = floor(n * (liftTurns - (hi - LIFT_LOW) / LIFT_PITCH));
    let m1 = ceil(n * (liftTurns - (lo - LIFT_LOW) / LIFT_PITCH));
    for (var m = m0; m <= min(m1, m0 + 24.0); m += 1.0) {
      liftBall(ro, rd, h, m);
    }
  }
  // Up the riser in the globe.
  if (fine && nearSphere(ro, rd, GLOBE, GLOBE_R + 0.06)) {
    let m0 = floor(n * (liftTurns - (RISER_TOP + BALL - LIFT_LOW) / LIFT_PITCH));
    let m1 = ceil(n * (liftTurns - (RISER_FROM - LIFT_LOW) / LIFT_PITCH));
    for (var m = m0; m <= min(m1, m0 + 6.0); m += 1.0) {
      liftBall(ro, rd, h, m);
    }
  }
}

// What the ray meets first. `fine` adds the small parts, which reflections
// do without.
fn trace(ro: vec3f, rd: vec3f, far: f32, fine: bool) -> Hit {
  var h = noHit(far);
  traceStage(ro, rd, &h);
  traceKick(ro, rd, &h, fine);
  traceSnare(ro, rd, &h, fine);
  traceFunnel(ro, rd, &h);
  traceTrough(ro, rd, &h);
  traceCarriage(ro, rd, &h, fine);
  traceMarimba(ro, rd, &h, fine);
  traceColumn(ro, rd, &h, fine);
  traceRun(ro, rd, &h, fine);
  traceCrown(ro, rd, &h, fine);
  traceOrgan(ro, rd, &h, fine);
  traceStrings(ro, rd, &h, fine);
  traceBalls(ro, rd, &h);
  traceLift(ro, rd, &h, fine);
  return h;
}

// How much of a light reaches p from l, `far` away: the big things cast hard
// shadows, the flying balls soft ones.
fn shadow(p: vec3f, l: vec3f, far: f32) -> f32 {
  var h = noHit(far);
  let c = KICK_HEAD;
  keep(&h, iCylinder(p, l, vec3f(c.x, c.y - BOWL_TOP - BOWL_DEEP * 0.75, c.z), c + vec3f(0.0, 0.03, 0.0), KICK_R + 0.02), 1, 0);
  keep(&h, iCylinder(p, l, SNARE_HEAD - snareN * 0.215, SNARE_HEAD + snareN * 0.018, SNARE_R + 0.02), 1, 0);
  keep(&h, iCylinder(p, l, vec3f(0.0, CROWN_LOW, 0.0), vec3f(0.0, ROOF_TOP, 0.0), CROWN_R + 0.045), 1, 0);
  keep(&h, iCylinder(p, l, vec3f(0.0, FLANGE_LOW, 0.0), vec3f(0.0, CROWN_LOW, 0.0), FLANGE_R), 1, 0);
  keep(&h, iFunnel(p, l), 1, 0);
  keep(&h, iWedge(p, l), 1, 0);
  traceMarimba(p, l, &h, false);
  for (var i = 0; i < 6; i++) {
    keep(&h, iDisc(p, l, cymbalAt(i), cymbalUp(i), CYMBAL_R), 1, 0);
  }
  if (h.t < far) {
    return 0.0;
  }
  var s = 1.0;
  let air = nFlights + nAir;
  for (var i = 0; i < air; i++) {
    let b = ballAt(i);
    s *= sphereShadow(p, l, b.xyz, b.w, 6.0);
  }
  // The balls in the funnel shade it and one another, and so do those in the
  // globe, more sharply as they lie closer.
  if (inFunnel(p)) {
    for (var i = air; i < air + nFunnel; i++) {
      let b = ballAt(i);
      s *= sphereShadow(p, l, b.xyz, b.w, 12.0);
    }
  }
  if (inGlobe(p)) {
    let lo = air + nFunnel;
    for (var i = lo; i < lo + nGlobe; i++) {
      let b = ballAt(i);
      s *= sphereShadow(p, l, b.xyz, b.w, 12.0);
    }
  }
  return s;
}

// How much of the room's light the ball b (its middle and radius) keeps from
// p, facing n: all of it right under a ball resting on what p is on.
fn ballOcc(p: vec3f, n: vec3f, b: vec4f) -> f32 {
  let d = b.xyz - p;
  let l2 = dot(d, d);
  if (l2 < b.w * b.w * 1.02) {
    return 0.0;
  }
  return b.w * b.w / l2 * max(dot(n, d), 0.0) * inverseSqrt(l2);
}
// How much of the room's light reaches p, facing n, past the balls round it
// in the funnel or the globe.
fn ballShade(p: vec3f, n: vec3f) -> f32 {
  var occ = 0.0;
  let air = nFlights + nAir;
  if (inFunnel(p)) {
    for (var i = air; i < air + nFunnel; i++) {
      occ += ballOcc(p, n, ballAt(i));
    }
  }
  if (inGlobe(p)) {
    let lo = air + nFunnel;
    for (var i = lo; i < lo + nGlobe; i++) {
      occ += ballOcc(p, n, ballAt(i));
    }
  }
  return clamp(1.0 - occ, 0.0, 1.0);
}

// ---- Light -------------------------------------------------------------------------

// The color the curtain is lit: it glides round the palette as the chords
// change, the chords of a key near each other.
fn cycColor() -> vec3f {
  return pal(fract(uHarmony * 3.0 + 0.05));
}

// The hall round the stage, seen in a direction, as by a surface of
// roughness `rough`: dark, with the heads of the lights high in the rig, a
// dim warm wash from above so that metal still reads as metal, and the
// curtain glowing low behind.
fn studio(d: vec3f, rough: f32) -> vec3f {
  let w = 0.03 + rough * rough * 0.9;
  let dim = 1.0 / (1.0 + 10.0 * rough * rough);
  var c = vec3f(0.005, 0.0048, 0.0056) * (0.5 + 0.5 * sstep(-0.2, 0.6, d.y));
  if (d.y >= 0.0) {
    return c + studioLights(d, w, dim);
  }
  // Below, the black mirror of the stage, which shows the lights again, and
  // the more the lower it is seen.
  let f = 0.04 + 0.96 * pow(1.0 - min(-d.y, 1.0), 5.0);
  return c + studioLights(vec3f(d.x, -d.y, d.z), w + 0.03, dim) * f * 0.8;
}

// The hall's lights, seen in a direction d above the level of the stage,
// soft by `w` and dimmed by `dim`.
fn studioLights(d: vec3f, w: f32, dim: f32) -> vec3f {
  var c = vec3f(0.0);
  if (d.y > 0.05) {
    let q = d.xz / d.y;
    let box = sstep(0.55 + w, 0.55 - w, abs(q.x)) * sstep(0.3 + w, 0.3 - w, abs(q.y - 0.05));
    c += vec3f(1.0, 0.9, 0.78) * 0.55 * box * dim;
  }
  // The heads of the lights: a ring of small bright lamps high in the rig
  // all round, each a soft blot on rough metal.
  let az = atan2(d.x, d.z);
  let el = asin(clamp(d.y, -1.0, 1.0));
  let cell = (fract(az / TAU * 14.0 + 0.5) - 0.5) * TAU / 14.0 * cos(el);
  let head = length(vec2f(cell, el - 0.78));
  let size = 0.03;
  c += vec3f(1.0, 0.94, 0.84) * sstep(size + w, size * 0.4, head) * 4.0 * size * size / ((size + w) * (size + w));
  // The curtain behind, glowing low.
  let behind = sstep(1.0, 2.6, abs(az));
  c += cycColor() * 0.35 * behind * sstep(0.45 + w, 0.0, d.y) * sstep(-0.1 - w, 0.06, d.y);
  // Two big dim cards at the front, left and right, so that round metal
  // facing the camera has a soft light along it.
  for (var k = 0; k < 2; k++) {
    let at = select(-0.75, 0.6, k == 1);
    let da = abs(fmod(az - at + PI, TAU) - PI);
    let card = sstep(0.42 + w, 0.3 - w, da) * sstep(-0.05 - w, 0.1, d.y) * sstep(0.7 + w, 0.45 - w, d.y);
    c += vec3f(1.0, 0.95, 0.88) * card * select(0.07, 0.045, k == 1) * dim;
  }
  return c;
}

fn backTint() -> vec3f {
  return mix(vec3f(0.8, 0.82, 0.9), cycColor(), 0.6);
}

// What a surface is made of at a point.
struct Surface {
  base: vec3f,
  metal: f32,
  rough: f32,
  // Light it gives off for a voice, and steady light of its own.
  glow: vec3f,
  shine: vec3f,
  n: vec3f,
  // A clear coat over it, how strong.
  coat: f32,
  // For metal turned or brushed: the way its grooves run, and how much
  // wider its highlights spread across them (0 for none).
  t: vec3f,
  aniso: f32,
}

fn brass() -> vec3f {
  return mix(vec3f(0.95, 0.73, 0.4), pal(0.3) * 1.1 + vec3f(0.15, 0.1, 0.05), 0.15);
}

// The nearest of a scatter of points to x, one in each unit cell: the way to
// it (in cells), and a number of its own, 0..1.
fn dimple(x: vec2f) -> vec3f {
  let i = floor(x);
  let f = x - i;
  var best = 9.0;
  var out = vec3f(0.0);
  for (var y = -1; y <= 1; y++) {
    for (var xx = -1; xx <= 1; xx++) {
      let g = vec2f(f32(xx), f32(y));
      let o = hash22(i + g);
      let d = g + 0.15 + o * 0.7 - f;
      let dd = dot(d, d);
      if (dd < best) {
        best = dd;
        out = vec3f(d, o.x);
      }
    }
  }
  return out;
}

// The kettledrum's head: light running out in rings from where it was
// struck, and the head sagging under the hit.
fn kickHead(p: vec3f, s: ptr<function, Surface>) {
  var glow = 0.0;
  var tilt = vec2f(0.0);
  for (var k = 0; k < 4; k++) {
    let age = kickAge(k);
    let hit = abs(kickHit(k));
    if (age >= 9.0 || hit <= 0.0) {
      continue;
    }
    let at = driveData(KICK_AT + k).xyz;
    let off = p.xz - at.xz;
    let r = length(off);
    let env = hitEnv(age, hit, 0.06, 0.2);
    let front = age * 2.4;
    let width = 0.05 + 0.1 * age;
    let fade = exp(-age * 2.6) * hit * mix(0.35, 1.0, uReact);
    glow += exp(-pow((r - front) / width, 2.0)) * fade * 2.2;
    glow += env * exp(-r * r / 0.12) * 2.0;
    // The sag: a dent round where it fell, as deep as the push.
    let sag = 0.05 * env * exp(-r * r / 0.3);
    tilt += off * sag * 2.0 / 0.3;
  }
  glow += kickLight * 0.12;
  (*s).n = normalize(vec3f(-tilt.x, 1.0, -tilt.y));
  (*s).glow = voiceCol(KICK) * glow;
}

// The snare's head: a straight crack of light across it where it was hit.
fn snareHead(p: vec3f, s: ptr<function, Surface>) {
  var glow = 0.0;
  let edge = sstep(SNARE_R, SNARE_R - 0.04, length(p - SNARE_HEAD));
  for (var k = 0; k < 4; k++) {
    let age = snareAge(k);
    let hit = abs(snareHit(k));
    if (age >= 9.0 || hit <= 0.0) {
      continue;
    }
    let at = driveData(SNARE_AT + k).xyz;
    let env = hitEnv(age, hit, 0.012, 0.055);
    let d = dot(p - at, snareU);
    glow += env * (exp(-pow(d / 0.012, 2.0)) * 4.0 + exp(-pow(d / 0.07, 2.0)) * 0.7) * edge;
  }
  (*s).glow = voiceCol(SNARE) * glow;
}

// v turned by the unit quaternion q (its real part in w).
fn turnBy(q: vec4f, v: vec3f) -> vec3f {
  return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}
// v turned by the angle a round the axis k (of unit length).
fn turnRound(v: vec3f, k: vec3f, a: f32) -> vec3f {
  let c = cos(a);
  return v * c + cross(k, v) * sin(a) + k * (dot(k, v) * (1.0 - c));
}

// A steel ball: polished, but for a satin band round its middle (its pole
// pointing along `pole`) that shows it turn, and fades as it turns too fast
// to follow (`whirl`, radians a frame). `px` is how big a pixel is on it,
// for its radius. Returns how much of the band the point is on.
fn steelBall(s: ptr<function, Surface>, pole: vec3f, whirl: f32, px: f32) -> f32 {
  let d = abs(dot((*s).n, pole));
  let w = max(px, 0.02);
  let band = sstep(0.17 + w, 0.17 - w, d) * (1.0 - sstep(0.3, 1.2, whirl));
  (*s).base = mix(vec3f(0.9), vec3f(0.6, 0.61, 0.64), band);
  (*s).metal = 1.0;
  (*s).rough = mix(0.05, 0.3, band);
  return band;
}

// Ball `id` on a track (the run, the lift or a rail down to a cannon), as it
// has rolled along it: the way the pole of its band points (xyz), and how
// fast it turns (radians a second).
fn trackRoll(id: i32) -> vec4f {
  var s = 0.0;
  var v = 0.0;
  var way = vec3f(1.0, 0.0, 0.0);
  if (id >= FEED_ID) {
    let k = (id - FEED_ID) / RAIL_MAX;
    let e = driveData(RAIL_AT + id - FEED_ID);
    let along = feedEnd(k) - feedStart(k);
    let len = length(along);
    s = e.x * len;
    v = e.z * len;
    way = along / len;
  } else if (id >= LIFT_ID) {
    let y = liftHeight(f32(id - LIFT_ID - 256));
    let a = GATE_ANGLE + TAU * (y - LIFT_LOW) / LIFT_PITCH;
    let climb = length(vec2f(TAU * LIFT_R, LIFT_PITCH)) / LIFT_PITCH;
    s = (y - LIFT_LOW) * climb;
    v = liftSpeed * LIFT_PITCH * climb;
    way = normalize(vec3f(cos(a) * TAU * LIFT_R, LIFT_PITCH, -sin(a) * TAU * LIFT_R));
  } else {
    let e = driveData(RUN_AT + id - RUN_ID);
    s = e.x;
    v = e.z;
    way = normalize(runPlace(s + 0.01) - runPlace(s) + vec3f(0.0, 0.0, 1e-6));
  }
  let k = cross(vec3f(0.0, 1.0, 0.0), way);
  let axis = select(vec3f(1.0, 0.0, 0.0), normalize(k), dot(k, k) > 1e-6);
  return vec4f(turnRound(normalize(BAND_POLE), axis, s / BALL), v / BALL);
}

// How far ball `id` on a track has moved since the frame before.
fn trackMoved(id: i32) -> vec3f {
  if (id >= FEED_ID) {
    let k = (id - FEED_ID) / RAIL_MAX;
    let e = driveData(RAIL_AT + id - FEED_ID);
    return (feedEnd(k) - feedStart(k)) * (e.z * uDt);
  }
  if (id >= LIFT_ID) {
    let m = f32(id - LIFT_ID - 256);
    let y = liftHeight(m);
    let gate = liftFlag(m) < 1.5;
    return liftDraw(y, gate) - liftDraw(y - LIFT_PITCH * liftSpeed * uDt, gate);
  }
  let e = driveData(RUN_AT + id - RUN_ID);
  return runPlace(e.x) - runPlace(e.x - e.z * uDt);
}

fn surface(p: vec3f, rd: vec3f, h: Hit) -> Surface {
  var s = Surface(vec3f(0.5), 0.0, 0.5, vec3f(0.0), vec3f(0.0), h.n, 0.0, vec3f(1.0, 0.0, 0.0), 0.0);
  // How big a pixel is here, on the surface.
  let px = max(h.t * pixelAngle / max(abs(dot(h.n, rd)), 0.25), 1e-4);
  switch h.mat {
    case M_FLOOR: {
      s.base = vec3f(0.006);
      s.rough = 0.7;
      s.coat = 0.4;
    }
    case M_DAIS: {
      // Black lacquer, inlaid with three rings of brass and spokes between
      // the outer two.
      let r = length(p.xz);
      let a = atan2(p.x, p.z);
      let rings = max(max(lineCover(r - 2.45, 0.012, px), lineCover(r - 4.1, 0.01, px)),
        lineCover(r - (DAIS_R - 0.18), 0.016, px));
      let spoke = (abs(fract(a / (TAU / 24.0) + 0.5) - 0.5)) * (TAU / 24.0) * r;
      let spokes = lineCover(spoke, 0.006, px) * sstep(4.1, 4.15, r) * sstep(DAIS_R - 0.18, DAIS_R - 0.23, r);
      let k = clamp(rings + spokes, 0.0, 1.0);
      s.base = mix(pal(0.62) * 0.006 + vec3f(0.003), brass(), k);
      s.metal = k;
      s.rough = mix(0.08, 0.3, k);
      s.coat = 1.0 - k;
    }
    case M_BRASS: {
      s.base = brass();
      s.metal = 1.0;
      s.rough = 0.3;
      if (h.id == 2) {
        // Turned on a lathe: fine rings round the tower's axis, which
        // stretch its highlights up and down.
        s.t = normalize(vec3f(-p.z, 0.0, p.x) + vec3f(1e-5, 0.0, 0.0));
        s.aniso = 0.7;
        s.rough = 0.24;
      }
      if (h.id == 3) {
        // The marimba's tubes, a little darker with age.
        s.base *= 0.85;
        s.rough = 0.33;
      }
      if (h.id == 4) {
        // The stage's rim, with lamps let into it: dim, but they chase
        // round with the beat, a group of four in every eight lit and
        // stepping on to the next group on each beat, and all of them swell
        // on the bar.
        let a = atan2(p.x, p.z);
        let n = a / TAU * 96.0;
        let along = (fract(n) - 0.5) * TAU * DAIS_R / 96.0;
        let d = length(vec2f(along, p.y - DAIS_Y * 0.5));
        let lamp = 1.0 - sstep(0.016 - px * 0.5, 0.016 + px * 0.5, d);
        let group = floor(fmod(n, 96.0) / 4.0);
        let beatStep = floor(beatsNow) + sstep(0.0, 0.25, fract(beatsNow));
        let off = group - beatStep;
        let chase = max(1.0 - abs(off - 8.0 * round(off / 8.0)), 0.0);
        let on = (chase + exp(-uBarPhase * 16.0) * 0.5) * uLock * (1.0 - uIdle);
        s.base = mix(s.base, vec3f(0.95, 0.9, 0.8), lamp);
        s.metal = 1.0 - lamp;
        s.shine = (pal(fract(a / TAU * 2.0 + uHarmony * 0.1)) * 0.3 + vec3f(0.1, 0.08, 0.06)) * lamp * 0.25;
        s.glow = vec3f(1.0, 0.82, 0.55) * on * lamp * 3.0;
      }
      if (h.id == MOVING + 11) {
        // The barrel: turned brass, with a dark groove round it for each
        // track (the pins stand in them), and a line at every beat.
        s.t = normalize(vec3f(-p.z, 0.0, p.x) + vec3f(1e-5, 0.0, 0.0));
        s.aniso = 0.7;
        s.rough = 0.24;
        var tracks = TRACKS;
        var groove = 0.0;
        for (var v = 0; v < 4; v++) {
          groove = max(groove, lineCover(p.y - tracks[v], 0.026, px));
        }
        let a = atan2(p.x, p.z) - barrelTurn;
        let tick = lineCover((fract(a / TAU * 8.0 + 0.5) - 0.5) * TAU / 8.0 * CROWN_R, 0.003, px) * (1.0 - groove);
        s.base = mix(s.base, vec3f(0.06, 0.05, 0.045), groove * 0.85);
        s.rough = mix(s.rough, 0.4, groove);
        s.aniso *= 1.0 - groove;
        s.base = mix(s.base, vec3f(0.1, 0.07, 0.04), tick);
      }
    }
    case M_CHROME: {
      s.base = vec3f(0.92);
      s.metal = 1.0;
      s.rough = 0.06;
    }
    case M_STEEL: {
      s.base = vec3f(0.42, 0.43, 0.45);
      s.metal = 1.0;
      s.rough = 0.32;
    }
    case M_COPPER: {
      // Hammered copper under lacquer: a dimple at every blow, which tilts
      // the surface toward its middle; finer than a pixel they fade.
      let q = p - KICK_HEAD;
      let cell = dimple(vec2f(atan2(q.x, q.z) * KICK_R, q.y) / 0.06);
      let fade = max(1.0 - px / 0.02, 0.0);
      let around = normalize(vec3f(q.z, 0.0, -q.x) + vec3f(1e-5, 0.0, 0.0));
      let rise = normalize(cross(h.n, around));
      s.n = normalize(h.n + (around * cell.x + rise * cell.y) * 0.22 * fade);
      s.base = vec3f(0.94, 0.53, 0.37) * (0.88 + 0.12 * cell.z);
      s.metal = 1.0;
      s.rough = 0.2;
      s.coat = 0.6;
    }
    case M_KICK_HEAD: {
      // Calfskin: warm and mottled, darker where it rolls over the rim.
      let q = p.xz - KICK_HEAD.xz;
      let mottle = fbm(q * 4.0 + 3.1) * 0.65 + fbm(q * 15.0 + 7.7) * 0.35;
      s.base = mix(vec3f(0.17, 0.12, 0.075), vec3f(0.3, 0.23, 0.15), mottle);
      s.base *= mix(1.0, 0.5, sstep(KICK_R - 0.08, KICK_R - 0.01, length(q)));
      s.rough = 0.55;
      kickHead(p, &s);
    }
    case M_SNARE_HEAD: {
      // A coated head, its coat a little uneven, darker at the rim.
      let q = p - SNARE_HEAD;
      let grain = fbm(vec2f(dot(q, snareU), dot(q, snareV)) * 30.0);
      let mottle = fbm(vec2f(dot(q, snareU), dot(q, snareV)) * 6.0 + 2.3);
      s.base = mix(vec3f(0.24, 0.2, 0.15), vec3f(0.34, 0.29, 0.22), mottle) * (0.85 + 0.15 * grain);
      s.base *= mix(1.0, 0.6, sstep(SNARE_R - 0.05, SNARE_R - 0.005, length(q)));
      s.rough = 0.6;
      snareHead(p, &s);
    }
    case M_CYMBAL: {
      let st = driveData(CYMBAL_AT + h.id);
      let c = cymbalAt(h.id);
      let up = cymbalUp(h.id);
      let q = p - c;
      let r = length(q - up * dot(q, up));
      // Turned on a lathe: rings round its middle, which stretch its
      // highlights out along its radius.
      let lathe = 0.9 + 0.1 * sin(r * 420.0) * max(1.0 - px * 420.0 / PI, 0.0);
      s.base = vec3f(0.84, 0.6, 0.3) * lathe;
      s.metal = 1.0;
      s.rough = 0.28;
      s.t = normalize(cross(up, q) + up * 1e-5);
      s.aniso = 0.8;
      // Sparkles in the grooves on a hit: fine, quick and scattered.
      let fr = frameOf(up);
      let cell = floor(vec2f(atan2(dot(q, fr[0]), dot(q, fr[1])) * 9.0, r * 60.0));
      let spark = sstep(0.82, 1.0, hash21(cell + floor(st.x * 40.0) * 3.1 + f32(h.id) * 17.0));
      s.glow = voiceCol(HATS) * (spark * 6.0 * hitEnv(st.x, st.y, 0.008, 0.04) + 1.2 * hitEnv(st.x, st.y, 0.008, 0.12));
    }
    case M_BAR: {
      // Rosewood, its grain along the bar.
      let i = f32(h.id);
      let q = toBar(p, barAngle(i));
      let grain = fbm(vec2f(q.z * 3.0, q.x * 24.0 + q.y * 16.0 + i * 3.7));
      s.base = mix(vec3f(0.1, 0.035, 0.02), vec3f(0.25, 0.1, 0.05), grain);
      s.rough = 0.36;
      s.coat = 0.5;
      // A struck bar rings; the bars near the tune glow with the notes
      // sounding.
      let st = driveData(BAR_AT + h.id);
      let ring = hitEnv(st.x, st.y, 0.02, 0.14) * 3.0 + st.y * exp(-st.x / 0.6) * 0.5 * sstep(0.0, 0.02, st.x);
      let near = exp(-pow((i - tunePos) / 4.0, 2.0));
      let sounding = uTune * near * (0.3 + 0.7 * chroma(barClass(h.id))) * 1.6;
      s.glow = voiceCol(TUNE) * (ring + sounding);
    }
    case M_FUNNEL: {
      // Deep enamel, darker toward the hole, with six arms of brass let
      // into it in a spiral that tightens as it sinks; a faint glow down in
      // its throat.
      let r = length(p.xz);
      let a = atan2(p.x, p.z);
      let u = log(r / FUNNEL_HOLE) * 2.2 + a / TAU * 6.0;
      let g = (fract(u + 0.5) - 0.5) * r / 2.4;
      let k = lineCover(g, 0.006, px);
      let deep = mix(0.35, 1.0, sstep(FUNNEL_HOLE, 1.6, r));
      s.base = mix((pal(0.55) * 0.05 + vec3f(0.008)) * deep, brass(), k);
      s.metal = k;
      s.rough = mix(0.1, 0.3, k);
      s.coat = 1.0 - k;
      s.shine = (pal(0.5 + uHarmony * 0.1) * 0.6 + vec3f(0.05)) * 0.03 * exp(-(r - FUNNEL_HOLE) * 5.0) * (1.0 - k);
    }
    case M_BALL: {
      let b = ballAt(h.id);
      let m = ballMove(h.id);
      let voice = i32(m.w / 16.0);
      let glow = m.w - f32(voice) * 16.0;
      let pole = turnBy(ballTurn(h.id), vec3f(0.0, 1.0, 0.0));
      let band = steelBall(&s, pole, length(m.xyz) / b.w * uDt, px / b.w);
      // It glows in its voice's color, its band the brightest.
      s.glow = voiceCol(voice) * glow * (0.7 + 0.8 * band);
    }
    case M_LAMP: {
      s.base = vec3f(0.9);
      s.rough = 0.2;
      s.glow = voiceCol(TUNE) * (uTune * 2.5 + tuneLight * 0.5);
    }
    case M_LIFT: {
      let roll = trackRoll(h.id);
      steelBall(&s, roll.xyz, roll.w * uDt, px / BALL);
    }
    case M_STRING: {
      // Wound with wire, bronze on the low strings: the turns show where a
      // pixel is fine enough, and stretch the highlight along the string.
      let k = f32(h.id);
      let wind = 0.85 + 0.15 * sin(p.x * 900.0) * max(1.0 - px * 900.0 / PI, 0.0);
      s.base = mix(vec3f(0.78, 0.58, 0.36), vec3f(0.82, 0.82, 0.84), k / 3.0) * wind;
      s.metal = 1.0;
      s.rough = 0.3;
      s.t = cross(vec3f(1.0, 0.0, 0.0), h.n);
      s.aniso = 0.6;
      let ring = uDrive[8].z;
      let sounding = max(1.0 - abs(uDrive[8].x - k), 0.0);
      let clampX = uDrive[8].y;
      s.glow = voiceCol(BASS) * ring * sounding * sstep(clampX, clampX + 0.05, p.x) * sstep(BRIDGE_X + 0.01, BRIDGE_X - 0.02, p.x) * 0.5;
    }
    case M_WOOD: {
      let grain = fbm(vec2f(p.x * 2.0 + p.z * 0.5, p.y * 30.0 + p.z * 20.0));
      s.base = mix(vec3f(0.06, 0.034, 0.02), vec3f(0.14, 0.08, 0.045), grain);
      s.rough = 0.32;
      s.coat = 0.6;
    }
    case M_EBONY: {
      // The fretboard: ebony, with brass frets where each semitone stops
      // the string, and pearl dots between some of them. Past the nut and
      // the bridge, the body's wood.
      let across = dot(vec3f(0.0, p.y - STRING_Y, p.z - STRING_Z), BOARD_UP);
      if (p.x > NUT_X && p.x < BRIDGE_X) {
        let grain = fbm(vec2f(p.x * 2.5, across * 45.0));
        s.base = mix(vec3f(0.012, 0.01, 0.009), vec3f(0.04, 0.03, 0.024), grain);
        s.rough = 0.35;
        s.coat = 0.35;
        let span = BRIDGE_X - NUT_X;
        let f = round(-12.0 * log2(max(1.0 - (p.x - NUT_X) / span, 1e-3)));
        let fret = lineCover(p.x - NUT_X - span * (1.0 - exp2(-f / 12.0)), 0.007, px) * step(0.5, f) * step(f, 12.5);
        var pearl = 0.0;
        var marks = array<f32, 5>(3.0, 5.0, 7.0, 9.0, 12.0);
        for (var j = 0; j < 5; j++) {
          let fm = marks[j];
          let xm = NUT_X + span * (1.0 - 0.5 * (exp2(-(fm - 1.0) / 12.0) + exp2(-fm / 12.0)));
          let ys = select(vec2f(1.5, 1.5), vec2f(0.5, 2.5), j == 4) * STRING_STEP;
          let d = min(length(vec2f(p.x - xm, across - ys.x)), length(vec2f(p.x - xm, across - ys.y)));
          pearl = max(pearl, 1.0 - sstep(0.02 - px * 0.5, 0.02 + px * 0.5, d));
        }
        s.base = mix(s.base, vec3f(0.62, 0.66, 0.7) + pal(0.4) * 0.06, pearl);
        s.rough = mix(s.rough, 0.2, pearl);
        s.base = mix(s.base, brass(), fret);
        s.metal = fret;
        s.rough = mix(s.rough, 0.22, fret);
      } else {
        let grain = fbm(vec2f(p.x * 2.0 + p.z * 0.5, p.y * 30.0 + p.z * 20.0));
        s.base = mix(vec3f(0.06, 0.034, 0.02), vec3f(0.14, 0.08, 0.045), grain);
        s.rough = 0.32;
        s.coat = 0.6;
      }
    }
    case M_FELT: {
      s.base = vec3f(0.58, 0.52, 0.44);
      s.rough = 0.95;
    }
    case M_BONE: {
      s.base = vec3f(0.76, 0.72, 0.64);
      s.rough = 0.45;
      s.coat = 0.3;
    }
    case M_HOLE: {
      s.base = vec3f(0.0);
      s.rough = 1.0;
    }
    case M_PIPE: {
      // Polished tin, brushed up and down; the top open, and a mouth near
      // the foot facing the tower. A pipe the chord sounds glows from its
      // mouth up its face, the root brightest, and flashes as it puffs.
      let k = h.id;
      let a = pipeAngle(f32(k));
      let c = vec3f(sin(a), 0.0, cos(a)) * ORGAN_R;
      let q = p - c;
      let r = pipeR(k);
      let st = driveData(ORGAN_AT + k);
      let puff = exp(-st.y / 0.25);
      s.base = vec3f(0.86, 0.87, 0.9);
      s.metal = 1.0;
      s.rough = 0.16;
      s.t = vec3f(0.0, 1.0, 0.0);
      s.aniso = 0.5;
      if (h.n.y > 0.5 && length(q.xz) < r - 0.006) {
        s.base = vec3f(0.0);
        s.metal = 0.0;
        s.rough = 1.0;
        s.aniso = 0.0;
        s.glow = voiceCol(TUNE) * st.x * 0.4;
      } else {
        let facing = dot(normalize(q.xz + vec2f(1e-5, 0.0)), -normalize(c.xz));
        let mouthTop = PIPE_MOUTH + r * 0.6;
        let mouth = sstep(0.8, 0.86, facing) * sstep(PIPE_MOUTH, PIPE_MOUTH + px + 0.004, p.y) * sstep(mouthTop + px + 0.004, mouthTop, p.y);
        // Over the mouth its upper lip, beaten flat and gilded, in a
        // pointed arch.
        let phi = acos(clamp(facing, -1.0, 1.0));
        let lipTop = mouthTop + r * 1.6 * max(1.0 - phi / 0.75, 0.0);
        let lip = sstep(0.0, px + 0.003, lipTop - p.y) * sstep(mouthTop - 0.002, mouthTop + 0.002, p.y) * (1.0 - mouth);
        s.base = mix(s.base, vec3f(1.0, 0.8, 0.46), lip);
        s.rough = mix(s.rough, 0.3, lip);
        s.aniso *= 1.0 - lip;
        s.base = mix(s.base, vec3f(0.015), mouth);
        s.rough = mix(s.rough, 0.7, mouth);
        s.metal = 1.0 - mouth;
        let up = max(p.y - mouthTop, 0.0);
        let face = sstep(0.0, 0.9, facing) * exp(-up / 0.7) * sstep(PIPE_MOUTH - 0.01, PIPE_MOUTH + 0.02, p.y);
        s.glow = voiceCol(TUNE) * st.x * (mouth * 4.0 + face * 0.5 + 0.06) * (1.0 + 2.0 * puff);
      }
    }
    case M_PIN: {
      // A pin on the barrel, or the tip of a finger reading them: steel,
      // faintly in its voice's color, flashing as the pin passes the
      // finger (and its cannon fires), or as the finger lifts.
      s.base = vec3f(0.9);
      s.metal = 1.0;
      s.rough = 0.12;
      let v = trackAt(p.y);
      let col = voiceCol(select(v, TUNE, v == 3));
      if (h.id == MOVING + 12) {
        s.glow = col * fingerLift(v) * 2.0;
      } else {
        let k = round(slotAt(v, atan2(p.x, p.z)));
        var fingers = FINGERS;
        let past = wrapAngle(pinTurn(v, k) - radians(fingers[v]));
        let sure = sstep(0.45, 0.65, pinChance(v, k));
        s.glow = col * sure * (select(0.0, exp(-past / 0.3) * 3.0, past > 0.0) + 0.15);
      }
    }
    case M_GOLD: {
      s.base = vec3f(1.0, 0.78, 0.36);
      s.metal = 1.0;
      s.rough = 0.18;
      s.glow = voiceCol(TUNE) * crownSure * 0.35;
    }
    default: {}
  }
  return s;
}

// The GGX highlight of metal turned or brushed along t: sharp along the
// grooves, spread wider across them by `aniso`.
fn highlightAcross(n: vec3f, t0: vec3f, v: vec3f, l: vec3f, rough: f32, aniso: f32) -> f32 {
  let t = normalize(t0 - n * dot(t0, n) + vec3f(1e-6));
  let b = cross(n, t);
  let hv = normalize(v + l);
  let nl = max(dot(n, l), 0.0);
  let nv = max(dot(n, v), 1e-3);
  let a = max(rough * rough, 2e-3);
  let at = max(a / (1.0 + aniso), 2e-3);
  let ab = min(a * (1.0 + 3.0 * aniso), 1.0);
  let ht = dot(hv, t) / at;
  let hb = dot(hv, b) / ab;
  let hn = dot(hv, n);
  let d = ht * ht + hb * hb + hn * hn;
  let k = sqrt(at * ab) * 0.5;
  let g = (nl / (nl * (1.0 - k) + k)) * (nv / (nv * (1.0 - k) + k));
  return g / (PI * at * ab * d * d * 4.0 * nv);
}

// Light from l, of color col, on surface s seen from v: its diffuse part,
// its highlight, and its clear coat's.
fn lightOn(s: Surface, v: vec3f, l: vec3f, col: vec3f, stage: bool, widen: f32) -> vec3f {
  let nl = dot(s.n, l);
  if (nl <= 0.0 || max(col.x, max(col.y, col.z)) <= 0.0) {
    return vec3f(0.0);
  }
  let f0 = mix(vec3f(0.04), s.base, s.metal);
  let hv = normalize(l + v);
  // In the polished stage a lamp would show as a blot: its highlight there
  // is broad and faint.
  let rough = select(s.rough, max(s.rough, 0.45), stage);
  var spec = highlight(s.n, v, l, rough);
  if (s.aniso > 0.0) {
    spec = highlightAcross(s.n, s.t, v, l, rough, s.aniso);
  }
  var c = s.base * (1.0 - s.metal) / PI * nl + fresnel(f0, dot(hv, v)) * spec * select(1.0, 0.3, stage);
  if (!stage) {
    c += s.coat * fresnel(vec3f(0.04), dot(hv, v)) * highlight(s.n, v, l, widened(0.05, widen));
  }
  return col * c;
}

// A voice's light: from `at`, of color `col`, on a surface; `near` keeps it
// to what is close by.
fn point(s: Surface, p: vec3f, v: vec3f, at: vec3f, col: vec3f, near: f32) -> vec3f {
  if (max(col.x, max(col.y, col.z)) <= 1e-4) {
    return vec3f(0.0);
  }
  let lv = at - p;
  let d2 = max(dot(lv, lv), 1e-3);
  let l = lv * inverseSqrt(d2);
  let nl = max(dot(s.n, l), 0.0);
  let f0 = mix(vec3f(0.04), s.base, s.metal);
  let diff = s.base * (1.0 - s.metal) / PI * nl;
  // The voices' lights are big soft glows: their highlights are broad.
  let spec = fresnel(f0, dot(normalize(l + v), v)) * highlight(s.n, v, l, max(s.rough, 0.4));
  return col * (diff + spec) / (1.0 + near * d2);
}

// How much of the room's light reaches the stage at p past what stands on
// it: less under the funnel and round the drums and the bass.
fn sphereOcc(p: vec3f, c: vec3f, r: f32) -> f32 {
  let d = c - p;
  let l2 = max(dot(d, d), 1e-4);
  return r * r / l2 * max(d.y, 0.0) * inverseSqrt(l2);
}
fn stageShade(p: vec3f) -> f32 {
  var occ = sphereOcc(p, vec3f(KICK_HEAD.x, 0.55, KICK_HEAD.z), 0.7);
  occ += sphereOcc(p, vec3f(0.0, 0.3, 0.0), 0.62);
  occ += sphereOcc(p, vec3f(SNARE_HEAD.x, 0.35, SNARE_HEAD.z), 0.22);
  occ += sphereOcc(p, vec3f(clamp(p.x, NUT_X - 0.4, BRIDGE_X + 0.2), 0.3, 3.98), 0.3);
  occ += 0.55 * sstep(2.6, 1.8, length(p.xz));
  return clamp(1.0 - occ, 0.2, 1.0);
}

// The light a surface sends back toward the eye: `slow`, from the studio's
// lights, and `fast`, from the voices'. `deep` adds the shadows, which a
// reflection does without.
struct Lit {
  slow: vec3f,
  fast: vec3f,
}

fn shade(p: vec3f, rd: vec3f, h: Hit, deep: bool, widen: f32) -> Lit {
  var s = surface(p, rd, h);
  s.rough = widened(s.rough, widen);
  let v = -rd;
  let n = s.n;
  let nv = max(dot(n, v), 0.0);
  let f0 = mix(vec3f(0.04), s.base, s.metal);
  let stage = h.mat == M_DAIS || h.mat == M_FLOOR;
  let off = p + n * 2e-3;
  var slow = vec3f(0.0);

  // The key, warm, from high at the front right.
  let lk = normalize(KEY - p);
  var key = sstep(KEY_EDGE.x, KEY_EDGE.y, dot(-lk, normalize(KEY_AIM - KEY)));
  if (deep && key > 0.0 && dot(n, lk) > 0.0) {
    key *= shadow(off, lk, length(KEY - p));
  }
  slow += lightOn(s, v, lk, vec3f(1.0, 0.91, 0.78) * 2.6 * key, stage, widen);
  // The light straight down on the tower.
  let lt = normalize(TOP_LIGHT - p);
  var top = sstep(TOP_EDGE.x, TOP_EDGE.y, dot(-lt, normalize(TOP_AIM - TOP_LIGHT)));
  if (deep && top > 0.0 && dot(n, lt) > 0.0) {
    top *= shadow(off, lt, length(TOP_LIGHT - p));
  }
  slow += lightOn(s, v, lt, vec3f(0.92, 0.95, 1.0) * 1.6 * top, stage, widen);
  // The light from behind on the left, in the curtain's color, which picks
  // out edges.
  let lb = normalize(BACK_LIGHT - p);
  let back = sstep(BACK_EDGE.x, BACK_EDGE.y, dot(-lb, normalize(BACK_AIM - BACK_LIGHT)));
  slow += lightOn(s, v, lb, backTint() * 2.0 * back, stage, widen);
  // A faint fill from the front on the left, and the hall all round.
  var ao = select(1.0, stageShade(p), stage);
  if (deep) {
    ao *= ballShade(p, n);
  }
  slow += lightOn(s, v, normalize(vec3f(-0.6, 0.35, 0.7)), vec3f(0.5, 0.55, 0.62) * 0.12 * ao, stage, widen);
  slow += s.base * (1.0 - s.metal) * mix(0.002, 0.018, n.y * 0.5 + 0.5) * ao;
  // The lantern in the globe: warm and steady.
  slow += point(s, p, v, GLOBE, vec3f(1.0, 0.72, 0.42) * 0.45, 0.8);
  // The organ is lit from below in the curtain's color, by a lamp on the
  // chest in front of each pipe.
  if (h.mat == M_PIPE) {
    let a = pipeAngle(f32(h.id));
    let lamp = vec3f(sin(a), 0.0, cos(a)) * (ORGAN_R - 0.4) + vec3f(0.0, CHEST_TOP + 0.02, 0.0);
    slow += point(s, p, v, lamp, cycColor() * 0.3, 2.0);
  }
  // The stage's lacquer shows what is really round it, traced in state();
  // only its brass catches the hall's lights.
  let r = reflect(rd, n);
  let room = select(1.0, s.metal, stage);
  slow += fresnel(f0, nv) * studio(r, s.rough) * (1.0 - s.rough * 0.5) * room * ao;
  slow += s.coat * fresnel(vec3f(0.04), nv) * studio(r, 0.05) * room * ao;
  slow += s.shine;

  // The voices light what is near them.
  var fast = s.glow;
  if (h.mat != M_KICK_HEAD) {
    fast += point(s, p, v, KICK_HEAD + vec3f(0.0, 0.6, 0.0), voiceCol(KICK) * kickLight * 3.0, 1.0);
  }
  if (h.mat != M_SNARE_HEAD) {
    fast += point(s, p, v, SNARE_HEAD + snareN * 0.25, voiceCol(SNARE) * snareLight * 2.0, 1.0);
  }
  fast += point(s, p, v, TURRET + vec3f(0.0, 0.35, 0.0), voiceCol(HATS) * hatLight * 1.5, 1.0);
  fast += point(s, p, v, lampAt(), voiceCol(TUNE) * tuneLight * 1.5, 2.0);
  fast += point(s, p, v, organAt, voiceCol(TUNE) * organLight * 0.35, 0.6);
  let sa = stringAt(uDrive[8].x);
  fast += point(s, p, v, vec3f(clamp(p.x, uDrive[8].y, BRIDGE_X), sa.x, sa.y), voiceCol(BASS) * bassLight * 0.6, 6.0);
  // And each instrument that plays has its follow spot on it.
  for (var k = 0; k < 5; k++) {
    let on = followOn(k);
    if (on < 0.01) {
      continue;
    }
    let src = followFrom(k);
    let lf = normalize(src - p);
    let cone = sstep(FOLLOW_EDGE.x, FOLLOW_EDGE.y, dot(-lf, normalize(followTo(k) - src)));
    if (cone > 0.0) {
      fast += lightOn(s, v, lf, voiceCol(k) * on * cone * 2.2, stage, widen);
    }
  }
  return Lit(slow, fast);
}

// What the polished stage reflects at p: the black lacquer is a mirror, the
// brass let into it and its rim mirrors of their own color.
fn stageReflection(p: vec3f, rd: vec3f, h: Hit) -> Lit {
  let s = surface(p, rd, h);
  let rr = reflect(rd, s.n);
  let start = p + s.n * 2e-3;
  let h2 = trace(start, rr, 30.0, false);
  var refl = Lit(backdrop(start, rr), vec3f(0.0));
  var far = 30.0;
  if (h2.mat != M_SKY) {
    refl = shade(start + rr * h2.t, rr, h2, false, 0.05);
    let fog = exp(-h2.t * 0.06);
    refl.slow *= fog;
    refl.fast *= fog;
    far = h2.t;
  }
  refl.fast += airGlow(start, rr, far);
  let rough = select(0.3, 0.0, h.mat == M_DAIS) * (1.0 - s.metal);
  let f = min(fresnel(mix(vec3f(0.08), s.base, s.metal), dot(s.n, -rd)) * (1.0 - rough) * (s.coat + s.metal) * 2.0, vec3f(0.95));
  return Lit(refl.slow * f, refl.fast * f);
}

// ---- Glass, and the light in the air ---------------------------------------------

// One face of glass: what it reflects of the studio.
fn pane(rd: vec3f, n0: vec3f) -> vec3f {
  let n = select(n0, -n0, dot(n0, rd) > 0.0);
  return fresnel(vec3f(0.04), dot(n, -rd)) * (studio(reflect(rd, n), 0.03) * 1.3 + vec3f(0.006));
}

// The glass of the column, the globe and the riser, nearer than `far`: what
// its faces reflect, and (in w) how much of what is behind them they let
// through.
fn glass(ro: vec3f, rd: vec3f, far: f32) -> vec4f {
  var c = vec3f(0.0);
  var through = 1.0;
  let col = inTube(ro, rd, vec2f(0.0), COLUMN_R);
  if (col.y > col.x) {
    for (var j = 0; j < 2; j++) {
      let t = select(col.y, col.x, j == 0);
      let q = ro + rd * t;
      if (t > 0.0 && t < far && q.y > FUNNEL_HOLE_Y - 0.05 && q.y < CROWN_LOW) {
        c += pane(rd, vec3f(q.x, 0.0, q.z) / COLUMN_R) * through;
        through *= 0.93;
      }
    }
  }
  let oc = ro - GLOBE;
  let b = dot(oc, rd);
  let k = b * b - dot(oc, oc) + GLOBE_R * GLOBE_R;
  if (k > 0.0) {
    for (var j = 0; j < 2; j++) {
      let t = -b + select(1.0, -1.0, j == 0) * sqrt(k);
      let q = ro + rd * t;
      if (t > 0.0 && t < far && q.y > GLOBE_FLOOR) {
        c += pane(rd, (q - GLOBE) / GLOBE_R) * through;
        through *= 0.93;
      }
    }
  }
  let ris = inTube(ro, rd, vec2f(0.0), RISER_R);
  if (ris.y > ris.x) {
    for (var j = 0; j < 2; j++) {
      let t = select(ris.y, ris.x, j == 0);
      let q = ro + rd * t;
      if (t > 0.0 && t < far && q.y > GLOBE_FLOOR && q.y < RISER_TOP) {
        c += pane(rd, vec3f(q.x, 0.0, q.z) / RISER_R) * through * 0.7;
        through *= 0.96;
      }
    }
  }
  return vec4f(c, through);
}

// Each flying ball's trail along its arc, and a halo round it; a struck
// cymbal's shimmer; the carriage's lamp; the sounding bass string's blur.
// Only what is nearer than `far`.
fn airGlow(ro: vec3f, rd: vec3f, far: f32) -> vec3f {
  var c = vec3f(0.0);
  for (var i = 0; i < nFlights + nAir; i++) {
    let b = ballAt(i);
    let m = ballMove(i);
    let voice = i32(m.w / 16.0);
    let glow = m.w - f32(voice) * 16.0;
    if (glow < 0.03) {
      continue;
    }
    let col = voiceCol(voice) * glow;
    // The way ahead of a ball in flight: a string of beads of light along
    // the arc to what it was sent to strike, which it gathers up as it goes.
    let fr = ballFrom(i);
    let to = ballTo(i);
    if (i < nFlights && to.w < 0.995) {
      let mid = (b.xyz + to.xyz) * 0.5 + vec3f(0.0, fr.w * 0.125, 0.0);
      let reach = length(b.xyz - to.xyz) * 0.5 + fr.w * 0.25 + 0.05;
      if (nearSphere(ro, rd, mid, reach)) {
        let beads = clamp(round(length(to.xyz - fr.xyz) / 0.14), 3.0, 30.0);
        let tint = voiceCol(voice) * mix(0.35, 1.0, uReact);
        var prev = b.xyz;
        for (var k = 1; k <= 8; k++) {
          let s = mix(to.w, 1.0, f32(k) / 8.0);
          let q = mix(fr.xyz, to.xyz, s) + vec3f(0.0, fr.w * s * (1.0 - s), 0.0);
          let seg = raySegment(ro, rd, prev, q);
          if (seg.y > 0.0 && seg.y < far) {
            let along = mix(to.w, 1.0, (f32(k - 1) + seg.z) / 8.0);
            let bead = pow(0.5 + 0.5 * cos(TAU * along * beads), 12.0);
            // Never finer than a pixel, nor than its blur out of focus, but
            // no brighter for being wider.
            let w = b.w * 0.3;
            let wide = max(max(w, seg.y * pixelAngle), apertureAt * abs(seg.y / focusDist - 1.0));
            let line = exp(-seg.x / (wide * wide)) * (w / wide);
            // Brighter toward the end, as the hit draws near.
            c += tint * line * (0.03 + 0.5 * bead) * (0.4 + 0.6 * along * along);
          }
          prev = q;
        }
      }
    }
    let v = m.xyz;
    let span = 0.2;
    let tail = b.xyz - v * span - vec3f(0.0, 0.5 * GRAVITY * span * span, 0.0);
    if (!nearSphere(ro, rd, (b.xyz + tail) * 0.5, length(b.xyz - tail) * 0.5 + b.w * 4.0)) {
      continue;
    }
    var prev = b.xyz;
    let blur = apertureAt * abs(max(dot(b.xyz - ro, rd), 0.0) / focusDist - 1.0);
    let sharp = b.w * b.w * 0.35;
    let w2 = sharp + blur * blur;
    for (var k = 1; k <= 3; k++) {
      let dt = span * f32(k) / 3.0;
      let to2 = b.xyz - v * dt - vec3f(0.0, 0.5 * GRAVITY * dt * dt, 0.0);
      let q = raySegment(ro, rd, prev, to2);
      if (q.y < far) {
        let along = 1.0 - (f32(k - 1) + q.z) / 3.0;
        c += col * along * along * exp(-q.x / w2) * 0.3 * sharp / w2;
      }
      prev = to2;
    }
    // The halo.
    let oc = b.xyz - ro;
    let t = dot(oc, rd);
    if (t > 0.0 && t < far + b.w) {
      let d2 = dot(oc, oc) - t * t;
      let halo = b.w * b.w * 9.0;
      c += col * exp(-d2 / (halo + blur * blur)) * 0.12 * halo / (halo + blur * blur);
    }
  }

  // A struck cymbal's shimmer.
  for (var i = 0; i < 6; i++) {
    let st = driveData(CYMBAL_AT + i);
    let e = hitEnv(st.x, st.y, 0.008, 0.12);
    if (e < 0.01) {
      continue;
    }
    let oc = cymbalAt(i) - ro;
    let t = dot(oc, rd);
    if (t > 0.0 && t < far + CYMBAL_R) {
      let d2 = dot(oc, oc) - t * t;
      c += voiceCol(HATS) * e * exp(-d2 / (CYMBAL_R * CYMBAL_R * 2.5)) * 0.35;
    }
  }
  // The carriage's lamp.
  if (uTune > 0.01) {
    let oc = lampAt() - ro;
    let t = dot(oc, rd);
    if (t > 0.0 && t < far + 0.1) {
      let d2 = dot(oc, oc) - t * t;
      c += voiceCol(TUNE) * uTune * exp(-d2 / 0.02) * 0.3;
    }
  }

  // The bass string that sounds: a blur between the finger and the bridge,
  // swinging across the board, brightest at the edges of its swing, where a
  // vibrating string spends its time.
  let ring = uDrive[8].z;
  let dn = dot(rd, BOARD_N);
  if (ring > 0.01 && abs(dn) > 1e-4) {
    let clampX = uDrive[8].y;
    // Each new note plucks it afresh.
    let pluck = exp(-uDrive[8].w / 0.35);
    for (var k = 0; k < 4; k++) {
      let fk = f32(k);
      let sounding = max(1.0 - abs(uDrive[8].x - fk), 0.0);
      if (sounding <= 0.0) {
        continue;
      }
      let at = boardAt(fk);
      let t = dot(at - ro, BOARD_N) / dn;
      if (t <= 0.0 || t > far + 0.05) {
        continue;
      }
      let q = ro + rd * t;
      let u = (q.x - clampX) / (BRIDGE_X - clampX);
      if (u <= 0.0 || u >= 1.0) {
        continue;
      }
      // The first mode and a little of the second, beating slowly.
      let shape = sin(PI * u) + 0.25 * sin(TAU * u) * sin(uTime * 1.7);
      let amp = abs(shape) * (0.018 + 0.032 * pluck) * ring * mix(0.6, 1.0, uReact) + 0.003;
      let dy = abs(dot(q - at, BOARD_UP));
      let px = t * pixelAngle;
      let wide = max(amp, px);
      let x = dy / wide;
      let core = select(0.0, min(1.0 / sqrt(max(1.0 - x * x, 1e-3)), 3.0), x < 1.0);
      let soft = exp(-pow(max(x - 1.0, 0.0) * 6.0, 2.0));
      let thick = 0.02 / (wide + 0.02);
      c += voiceCol(BASS) * sounding * ring * (0.5 + 0.5 * pluck)
        * (core * soft * thick * 0.35 + exp(-dy * dy / (wide * wide * 4.0)) * 0.12);
    }
  }
  // The puffs of light rising from the pipes the chord has just sounded:
  // each a ring, widening and fading as it rises.
  if (nearSphere(ro, rd, vec3f(0.0, 3.0, -ORGAN_R + 0.3), 3.2)) {
    for (var k = 0; k < PIPES; k++) {
      let st = driveData(ORGAN_AT + k);
      if (st.y > 1.2 || st.x < 0.05) {
        continue;
      }
      let age = st.y;
      let a = pipeAngle(f32(k));
      let at = vec3f(sin(a), 0.0, cos(a)) * ORGAN_R + vec3f(0.0, pipeTop(k) + 0.05 + age * 0.9, 0.0);
      let ring = pipeR(k) * (1.0 + 1.6 * age);
      let t = dot(at - ro, rd);
      if (t <= 0.0 || t > far + ring) {
        continue;
      }
      let o = ro + rd * t - at;
      let d = length(vec2f(length(o.xz) - ring, o.y));
      let w = 0.03 + 0.05 * age;
      let fade = (1.0 - age / 1.2) * exp(-age / 0.5) * st.x;
      c += voiceCol(TUNE) * fade * (exp(-d * d / (w * w)) * 0.5 + exp(-dot(o, o) / (ring * ring * 4.0)) * 0.08);
    }
  }
  return c;
}


// Where along the ray (from, to) it is inside a spot's cone of light, from
// `at` along `axis`, `c2` the squared cosine of its edge; out to `end`.
fn coneSpan(ro: vec3f, rd: vec3f, at: vec3f, axis: vec3f, c2: f32, end: f32) -> vec2f {
  let q = ro - at;
  let dv = dot(rd, axis);
  let qv = dot(q, axis);
  // Only the half in front of the light.
  var lo = 0.0;
  var hi = end;
  if (abs(dv) > 1e-6) {
    let th = -qv / dv;
    if (dv > 0.0) {
      lo = max(lo, th);
    } else {
      hi = min(hi, th);
    }
  } else if (qv < 0.0) {
    return vec2f(1.0, 0.0);
  }
  let a = dv * dv - c2;
  let b = dv * qv - dot(rd, q) * c2;
  let c = qv * qv - dot(q, q) * c2;
  let disc = b * b - a * c;
  if (disc < 0.0) {
    if (a > 0.0) {
      return vec2f(lo, hi);
    }
    return vec2f(1.0, 0.0);
  }
  let s = sqrt(disc);
  let r0 = min((-b - s) / a, (-b + s) / a);
  let r1 = max((-b - s) / a, (-b + s) / a);
  if (a < 0.0) {
    return vec2f(max(lo, r0), min(hi, r1));
  }
  if (dv > 0.0) {
    return vec2f(max(lo, r1), hi);
  }
  return vec2f(lo, min(hi, r0));
}

// The light a point light at `at` scatters off the haze toward the eye
// along the ray between t = span.x and span.y: the inverse square summed
// exactly along it, times how much more haze sends on forward than aside
// (Henyey and Greenstein), taken where the ray passes nearest.
fn inScatter(ro: vec3f, rd: vec3f, at: vec3f, span: vec2f, g: f32) -> f32 {
  let w = at - ro;
  let tc = dot(w, rd);
  let hh = sqrt(max(dot(w, w) - tc * tc, 1e-4));
  let along = (atan((span.y - tc) / hh) - atan((span.x - tc) / hh)) / hh;
  let cosT = dot(normalize(ro + rd * clamp(tc, span.x, span.y) - at), -rd);
  return along * (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * cosT, 1.5);
}

// A spot's beam in the haze, its edge soft: three cones from its outer edge
// to its inner, averaged.
fn beam(ro: vec3f, rd: vec3f, end: f32, at: vec3f, aim: vec3f, edge: vec2f) -> f32 {
  let axis = normalize(aim - at);
  var sum = 0.0;
  for (var k = 0; k < 3; k++) {
    let cs = mix(edge.x, edge.y, (f32(k) + 0.5) / 3.0);
    let span = coneSpan(ro, rd, at, axis, cs * cs, end);
    // Each next cone lies inside this one.
    if (span.y <= span.x) {
      break;
    }
    sum += inScatter(ro, rd, at, span, 0.35);
  }
  return sum / 3.0;
}

// The glow of a light of size `size` at `at` in the haze, along the ray out
// to `end`.
fn airLight(ro: vec3f, rd: vec3f, end: f32, at: vec3f, size: f32) -> f32 {
  let w = at - ro;
  let tc = dot(w, rd);
  let hh = sqrt(max(dot(w, w) - tc * tc, 0.0) + size * size);
  return (atan((end - tc) / hh) + atan(tc / hh)) / hh;
}

// The light the haze in the studio sends toward the eye out to `far`: the
// beams of the three spots (wider as the mix is wider) and of the follow
// spots on what plays, a glow round each voice that is playing and round the
// lantern, and the light inside the glass column.
fn haze(ro: vec3f, rd: vec3f, far: f32) -> vec3f {
  let end = min(far, 40.0);
  let spread = vec2f(-0.03, -0.012) * uWidth;
  var c = vec3f(1.0, 0.91, 0.78) * beam(ro, rd, end, KEY, KEY_AIM, KEY_EDGE + spread) * 0.1;
  c += vec3f(0.92, 0.95, 1.0) * beam(ro, rd, end, TOP_LIGHT, TOP_AIM, TOP_EDGE + spread * 0.3) * 0.22;
  c += backTint() * beam(ro, rd, end, BACK_LIGHT, BACK_AIM, BACK_EDGE + spread) * 0.12;
  for (var k = 0; k < 5; k++) {
    let on = followOn(k);
    if (on > 0.01) {
      c += voiceCol(k) * on * beam(ro, rd, end, followFrom(k), followTo(k), FOLLOW_EDGE) * 0.08;
    }
  }
  c += voiceCol(KICK) * kickLight * airLight(ro, rd, end, KICK_HEAD + vec3f(0.0, 0.4, 0.0), 0.5) * 0.0045;
  c += voiceCol(SNARE) * snareLight * airLight(ro, rd, end, SNARE_HEAD + snareN * 0.25, 0.3) * 0.0035;
  c += voiceCol(HATS) * hatLight * airLight(ro, rd, end, TURRET + vec3f(0.0, 0.2, 0.0), 0.6) * 0.003;
  c += vec3f(1.0, 0.72, 0.42) * airLight(ro, rd, end, GLOBE, 0.45) * 0.0025;
  // The column glows softly inside, brightest at its foot.
  let col = inTube(ro, rd, vec2f(0.0), COLUMN_R - 0.01);
  var ta = max(col.x, 0.0);
  var tb = min(col.y, far);
  if (abs(rd.y) > 1e-5) {
    let t0 = (FUNNEL_HOLE_Y - ro.y) / rd.y;
    let t1 = (CROWN_LOW - ro.y) / rd.y;
    ta = max(ta, min(t0, t1));
    tb = min(tb, max(t0, t1));
  }
  if (tb > ta) {
    let y = ro.y + rd.y * (ta + tb) * 0.5;
    c += (pal(0.5 + uHarmony * 0.1) * 0.5 + vec3f(0.07, 0.05, 0.03)) * (tb - ta) * 0.05 * (0.4 + 0.6 * exp(-(y - 0.5) * 0.6));
  }
  return c;
}

// The dark beyond the stage, and the curtain round the back of it far off:
// lit from its foot in the curtain's color, the light fading up it, and
// brightest on the side the mix leans toward.
fn backdrop(ro: vec3f, d: vec3f) -> vec3f {
  var c = vec3f(0.0008, 0.0008, 0.001);
  let a = dot(d.xz, d.xz);
  if (a < 1e-6) {
    return c;
  }
  let b = dot(ro.xz, d.xz);
  let k = b * b - a * (dot(ro.xz, ro.xz) - CYC_R * CYC_R);
  let t = (-b + sqrt(max(k, 0.0))) / a;
  let q = ro + d * t;
  let az = atan2(q.x, -q.z);
  let side = sstep(2.3, 1.2, abs(az));
  let up = exp(-max(q.y, 0.0) / 2.6) * sstep(-0.3, 0.4, q.y);
  let lean = 0.45 + 0.55 * exp(-pow((az - 0.9 * uBalance) / 1.0, 2.0));
  // A band of light higher up, fainter, and the folds of the cloth.
  let band = exp(-pow((q.y - 7.5) / 1.2, 2.0)) * 0.12;
  let folds = 0.85 + 0.15 * sin(az * 60.0 + sin(az * 13.0) * 2.0);
  return c + cycColor() * (up + band) * side * lean * folds * 0.22;
}

// ---- The two passes ---------------------------------------------------------------

// The camera's frame: the way it looks, and its right and its up, turned by
// its roll (the picture turns the other way).
fn cameraFrame(eye: vec3f, look: vec3f, roll: f32) -> mat3x3f {
  let f = normalize(look - eye);
  let r0 = normalize(cross(f, vec3f(0.0, 1.0, 0.0)));
  let u0 = cross(r0, f);
  let c = cos(roll);
  let s = sin(roll);
  return mat3x3f(f, r0 * c + u0 * s, u0 * c - r0 * s);
}

// The ray through uv of a camera at `eye` looking at `look`.
fn rayOf(uv: vec2f, eye: vec3f, look: vec3f, tan_half: f32, roll: f32) -> vec3f {
  let m = cameraFrame(eye, look, roll);
  let p = aspect(uv);
  return normalize(m[0] + (p.x * m[1] + p.y * m[2]) * tan_half);
}

// Where p falls on the screen of a camera at `eye` looking at `look`: its uv,
// and (in z) how far in front of the camera it is.
fn toScreen(p: vec3f, eye: vec3f, look: vec3f, tan_half: f32, roll: f32) -> vec3f {
  let m = cameraFrame(eye, look, roll);
  let q = p - eye;
  let z = dot(q, m[0]);
  return vec3f(unaspect(vec2f(dot(q, m[1]), dot(q, m[2])) / (max(z, 1e-4) * tan_half)), z);
}

fn luma(c: vec3f) -> f32 {
  return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

// Whether what was kept at a pixel was of a part that moves.
fn movingCode(code: f32) -> bool {
  let c = i32(round(code)) - 2;
  return c >= 0 && (c / 64 == M_BALL || c / 64 == M_LIFT || c % 64 >= MOVING);
}

// Round to a 16-bit float's step, up or down at random in proportion, so
// that what is kept creeps all the way to where it is going (the GPU may
// round what it keeps toward zero).
fn round16(v: vec3f, seed: vec2f) -> vec3f {
  let e = exp2(floor(log2(max(abs(v), vec3f(1e-5)))) - 10.0);
  let r = hash22(seed * 917.0 + fract(uTime * 13.7) * 311.0);
  return floor(v / e + vec3f(r, fract(r.x + r.y))) * e;
}

// Where the point p of a part that moves was the frame before.
fn wasAt(p: vec3f, h: Hit, carWas: f32) -> vec3f {
  let barrelSpeed = TAU / (8.0 * period);
  if (h.mat == M_BALL) {
    return p - ballMove(h.id).xyz * uDt;
  }
  if (h.mat == M_LIFT) {
    return p - trackMoved(h.id);
  }
  if (h.id == MOVING + 8) {
    return turned(p, vec2f(0.0), -TAU * liftSpeed * uDt);
  }
  if (h.id == MOVING) {
    return turned(p, vec2f(0.0), wrapAngle(carWas - carAngle));
  }
  if (h.id == MOVING + 7) {
    // The ladle's arm and cup: swung back about the axle to where the arm
    // was, then turned with the carriage.
    let la = carAngle + LADLE_TURN;
    let out = vec3f(sin(la), 0.0, cos(la));
    let q = p - (out * LADLE_AXLE.x + vec3f(0.0, LADLE_AXLE.y, 0.0));
    let u = dot(q, out);
    let rest = q - out * u - vec3f(0.0, q.y, 0.0);
    let a = ladleWas - ladleArm;
    let back = out * (LADLE_AXLE.x + u * cos(a) - q.y * sin(a)) + rest
      + vec3f(0.0, LADLE_AXLE.y + u * sin(a) + q.y * cos(a), 0.0);
    return turned(back, vec2f(0.0), wrapAngle(carWas - carAngle));
  }
  if (h.id == MOVING + 11) {
    return turned(p, vec2f(0.0), -barrelSpeed * uDt);
  }
  if (h.id == MOVING + 13) {
    return turned(p, vec2f(0.0), -govSpeed * uDt);
  }
  if (h.id == MOVING + 15) {
    let a = radians(PINION_AT);
    return turned(p, vec2f(sin(a), cos(a)) * PINION_OUT, barrelSpeed * uDt * RING_TEETH / PINION_TEETH);
  }
  return p;
}

// Kept for each pixel: the studio's light on what it sees, averaged over the
// pixel, and how far away that is; and the voices' light on it, and what it
// is (as a number: its material and its id).
fn state(uv: vec2f) -> Layers {
  setup();
  let cam = driveData(CAMERA_AT + 2);
  let uvj = uv + cam.xy / uRes;
  let ro = eyeAt;
  let rd = rayOf(uvj, ro, lookAt, tanHalf, rollAt);
  let h = trace(ro, rd, FAR, true);
  // How fast the surface turns from pixel to pixel: highlights widen with
  // it, so thin rods and far edges do not sparkle.
  let fw = fwidth(h.n);
  let widen = min(dot(fw, fw) * 0.5, 0.3);
  var slow = backdrop(ro, rd);
  var fast = vec3f(0.0);
  var depth = FAR;
  var code = 1.0;
  var moving = false;
  var was = ro + rd * FAR;
  if (h.mat != M_SKY) {
    let p = ro + rd * h.t;
    var lit = shade(p, rd, h, true, widen);
    // The stage is a black mirror: it reflects the machine.
    if (h.mat == M_DAIS || h.mat == M_FLOOR) {
      let r = stageReflection(p, rd, h);
      lit.slow += r.slow;
      lit.fast += r.fast;
    }
    // Off the stage, the floor fades into the dark.
    let fade = select(1.0, exp(-max(length(p.xz) - DAIS_R, 0.0) * 0.35), h.mat == M_FLOOR);
    slow = mix(slow, lit.slow, fade);
    fast = lit.fast * fade;
    depth = h.t;
    let ball = h.mat == M_BALL || h.mat == M_LIFT;
    code = f32(2 + h.mat * 64 + select(clamp(h.id, 0, 63), 0, ball));
    moving = ball || h.id >= MOVING;
    if (h.mat == M_CYMBAL) {
      moving = driveData(CYMBAL_AT + h.id).x < 1.2;
    }
    was = wasAt(p, h, cam.w);
  }
  let g = glass(ro, rd, depth);
  slow = slow * g.w + g.rgb;
  fast *= g.w;

  // Where that point was on the screen the frame before, and whether what
  // was kept there was the same thing. Where nothing has moved, an edge
  // passes from pixel to pixel as the ray does, and the pixel next to it
  // will do to say so. Where it has, only the pixel it was at: and if the
  // four kept round that place are not all of it, the nearest alone, so
  // that nothing is smeared across an edge.
  let pc = driveData(CAMERA_AT);
  let pl = driveData(CAMERA_AT + 1);
  let before = toScreen(was, pc.xyz, pl.xyz, pc.w, pl.w);
  let puv = uv + before.xy - uvj;
  let size = vec2i(textureDimensions(tPrev));
  let fsize = vec2f(size);
  let shift = length((puv - uv) * fsize);
  let still = shift < 0.25;
  let at = clamp(vec2i(floor(puv * fsize)), vec2i(0), size - vec2i(1));
  var same = before.z > 0.0 && all(puv >= vec2f(0.0)) && all(puv <= vec2f(1.0));
  var nearest = false;
  if (same) {
    let mid = textureLoad(tPrev1, at, 0).a;
    if (abs(mid - code) >= 0.5) {
      same = false;
      if (still && !moving && !movingCode(mid)) {
        for (var dy = -1; dy <= 1; dy++) {
          for (var dx = -1; dx <= 1; dx++) {
            let near = textureLoad(tPrev1, clamp(at + vec2i(dx, dy), vec2i(0), size - vec2i(1)), 0).a;
            same = same || abs(near - code) < 0.5;
          }
        }
      }
    } else if (!still) {
      let corner = vec2i(floor(puv * fsize - 0.5));
      for (var k = 0; k < 4; k++) {
        let q = clamp(corner + vec2i(k & 1, k >> 1), vec2i(0), size - vec2i(1));
        nearest = nearest || abs(textureLoad(tPrev1, q, 0).a - code) >= 0.5;
      }
    }
  }
  var h0 = vec3f(0.0);
  var h1 = vec3f(0.0);
  var a0 = 1.0;
  var a1 = 1.0;
  if (same) {
    if (nearest) {
      h0 = textureLoad(tPrev, at, 0).rgb;
      h1 = textureLoad(tPrev1, at, 0).rgb;
    } else {
      h0 = kept(puv).rgb;
      h1 = kept1(puv).rgb;
    }
    // Kept a little less long while the camera moves, so that what is
    // carried from pixel to pixel does not blur.
    a0 = select(mix(0.08, 0.25, sstep(0.25, 2.0, shift)), 0.5, moving);
    a1 = 0.4;
  }
  // Each blended with weights that fall as its light rises, so that a glint
  // one ray in many catches on a thin rod does not flicker (as Karis has
  // it); the voices' light less so, so that a hit still lands at once.
  let w0 = vec2f(a0 / (1.0 + luma(slow)), (1.0 - a0) / (1.0 + luma(h0)));
  let w1 = vec2f(a1 / (1.0 + 0.25 * luma(fast)), (1.0 - a1) / (1.0 + 0.25 * luma(h1)));
  let l0 = round16((slow * w0.x + h0 * w0.y) / (w0.x + w0.y), uv);
  let l1 = round16((fast * w1.x + h1 * w1.y) / (w1.x + w1.y), uv + 0.37);
  return Layers(vec4f(l0, depth), vec4f(l1, code));
}

// How blurred a thing `d` away is: the radius of its blur, in pixels `px`
// radians across, no more than `cap`.
fn blurOf(d: f32, px: f32, cap: f32) -> f32 {
  return min(apertureAt * abs(1.0 / focusDist - 1.0 / max(d, 0.05)) / px, cap);
}

// What is out of focus, blurred. Each pixel gathers from round it what lies
// behind it within its own blur, and over that what lies in front whose
// blur reaches it, as much of it as covers it; each weighed by how thinly
// its light is spread (scattering, done as gathering).
fn defocus(uv: vec2f, fsize: vec2f, depth: f32, col: vec3f) -> vec3f {
  let px = 2.0 * tanHalf / fsize.y;
  let cap = 12.0 * fsize.y / 1080.0;
  let cc = blurOf(depth, px, cap);
  let spin = TAU * fract(52.9829189 * fract(dot(floor(uv * fsize), vec2f(0.06711056, 0.00583715))));
  // How far the blur of anything nearer could reach here.
  var reach = cc;
  for (var k = 0; k < 8; k++) {
    let a = spin + f32(k) * TAU / 8.0;
    let q = uv + vec2f(cos(a), sin(a)) * cap * select(0.55, 1.0, (k & 1) == 1) / fsize;
    let d = kept(q).a;
    if (d < depth * 0.95) {
      reach = max(reach, blurOf(d, px, cap));
    }
  }
  if (reach < 0.5) {
    return col;
  }
  let n = 24;
  let w0 = 1.0 / (cc * cc + 1.0);
  var back = col * w0;
  var backW = w0;
  var front = vec3f(0.0);
  var frontW = 0.0;
  var cover = 0.0;
  for (var i = 0; i < n; i++) {
    let r = reach * sqrt((f32(i) + 0.5) / f32(n));
    let a = spin + f32(i) * 2.39996323;
    let q = uv + vec2f(cos(a), sin(a)) * r / fsize;
    let s0 = kept(q);
    let c = blurOf(s0.a, px, cap);
    let rgb = s0.rgb + kept1(q).rgb;
    if (s0.a < depth * 0.95) {
      let w = sstep(r - 0.75, r + 0.75, c);
      front += rgb * w / (c * c + 1.0);
      frontW += w / (c * c + 1.0);
      cover += w * reach * reach / (f32(n) * max(c * c, 1.0));
    } else {
      let w = sstep(r - 0.75, r + 0.75, min(c, cc)) / (c * c + 1.0);
      back += rgb * w;
      backW += w;
    }
  }
  let behind = back / backW;
  if (frontW <= 0.0) {
    return behind;
  }
  return mix(behind, front / frontW, clamp(cover, 0.0, 1.0));
}

fn show(uv: vec2f) -> vec3f {
  setup();
  let size = vec2i(textureDimensions(tPrev));
  let fsize = vec2f(size);
  let at = clamp(vec2i(uv * fsize), vec2i(0), size - vec2i(1));
  let s0 = textureLoad(tPrev, at, 0);
  let s1 = textureLoad(tPrev1, at, 0);
  var col = s0.rgb + s1.rgb;
  if (apertureAt > 0.002) {
    col = defocus(uv, fsize, s0.a, col);
  }
  let ro = eyeAt;
  let rd = rayOf(uv, ro, lookAt, tanHalf, rollAt);
  return col + haze(ro, rd, s0.a) + airGlow(ro, rd, s0.a);
}
