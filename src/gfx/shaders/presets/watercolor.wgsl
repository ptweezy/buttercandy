// Watercolor: a harmonograph with brushes for pens, painting on cold-pressed
// paper.
//
// Five brushes hang from pendulums over a sheet of cold-pressed watercolor
// paper, one brush for each voice, and the music keeps them swinging. Each
// brush's path is a sum of sinusoids, and every frame lays down the stretch
// of it the brush traveled since the frame before. The paint behaves as
// watercolor does, as the papers on it have found (see "the paint" below).
// Its wet edge stays where the brush left it, held by the dry paper. Deep
// paint runs down the board, which leans back a little, and gathers in a
// bead along the bottom of the stroke, and a bead too heavy to hold breaks
// away and runs down the paper as a drip. As the paint dries, water flows
// out to its edge, which dries to a dark rim, and the pigment settles into
// the hollows of the paper. A stroke laid into wet paint spreads softly into
// it, and one laid into damp paint pushes the loose pigment out into a
// frilled bloom. A brush swung fast runs dry and skips across the tooth. Wet
// paint is darker and glistens under the desk lamp, and dries lighter and
// matte, and paint laid thick keeps its color instead of going black. The
// pigment fades slowly, so the paper keeps a record of what was played and
// never fills up.
//
// Each of the five voices has one brush, one paint and one part of the paper:
//
//   voice  what it does                            where               paint
//   -----  --------------------------------------  ------------------  ---------------
//   KICK   the big pendulum, swinging out and      from the middle of  KICK
//          back once a beat, locked to the kicks   the paper, a little
//          so that each lands on the tip of a      below; the biggest
//          petal. The plane of its swing turns a   figure on the paper
//          petal's width a beat, so the petals
//          go round once in sixteen beats, four
//          bars, at the song's own tempo. Each
//          kick swings it harder, at the pace of
//          kickEnv (a heavy push, a slow
//          release), and the swing dies away
//          between kicks, so the flower shrinks
//          in a break. A kick after a long gap
//          swings it twice as hard.
//   SNARE  a crack: a loaded brush flicked         across the middle,  SNARE
//          straight across the paper, throwing     at the scale of a
//          drops off its end. The wet stroke       limb
//          flashes in the lamplight as it lands,
//          gone in an instant (snareEnv), and the
//          paint stays.
//   HATS   a tiny brush that spins fast. Each hat  along the top edge; HATS
//          drops it onto the paper for a tick and  the finest marks on
//          flicks off a spatter of droplets, which the paper
//          sparkle as they land (hatEnv).
//   BASS   the slow outer swing: once round the    round the rim; the  BASS
//          paper in eleven seconds, throwing out   outermost loops
//          a loop every second, as wide and as
//          heavy as the bass line (uBassLine).
//   TUNE   two pendulums tuned to the interval     the middle, at the  TUNE
//          between the two loudest notes (chroma)  height of the
//          in just intonation: a fifth swings 3:2  pitch (uPitch), to
//          and draws a clean closed figure, a      which it glides
//          major third 5:4, a semitone a dense
//          knot, one note alone a circle. When the
//          interval changes the ratio glides to
//          the new one, and once it has settled
//          the figure eases open. The table under
//          it turns slowly, so the figure lays a
//          rosette instead of retracing itself.
//          Its weight is how much tune there is
//          (uTune), and each note swings it wider.
//
// Each voice's paint is its color as a watercolor pigment: what the color
// does not reflect, the pigment soaks up. A pale color would hardly show on
// the paper, so it takes the rest of its depth from a neutral gray, as a
// painter would reach for a gray of that tint. A brush whose voice is not
// playing is lifted clear of the paper, and lays nothing.
//
//   scenery  the paper, warm white, in the pool of light from a desk lamp to
//            the upper left, which rakes across its tooth. A full mix
//            (uEnergy) fades the paint a little faster, so the paper never
//            clogs.
//   silence  nobody plays, so a hand gives the big pendulum a push now and
//            then and lets it die away, its petals shrinking, and lifts its
//            brush before they reach the middle, while the tune's pendulums
//            follow the idle harmony, both in the palette's own colors
//            (pal). The paint fades faster, so the paper stays light.
//   uReact   the envelopes already follow it (a smaller push that comes in
//            more slowly, a fainter crack); here it also sets how fast the
//            bass's and the tune's pendulums swing (the kick's keeps the
//            beat), and the paint fades at the same pace, so the paper
//            stays as full. At 1 nothing is scaled.
//
// The state is kept at a fixed 1080 rows (`state_rows`), so the paint flows
// alike at every resolution, as two sets of four numbers a pixel
// (`state_layers`): the water standing on the paper and the pigment it
// carries, then the pigment settled into the paper and the water the paper
// holds. The water moves in six short steps a sixtieth of a second
// (`state_steps`). The first 24 pixels of the top row are numbers, not
// paint: the pendulums' swings and phases, the kick's beat, the tune's
// ratio, height, swing, turn and pair of notes, the chroma smoothed further,
// and the last kick, snare and hat already counted. A brush cannot be drawn unbroken without knowing
// where it was a frame ago.

// ---- the pendulums ------------------------------------------------------------
// KICK: a pendulum that swings out from the middle to the tip of a petal and
// back once a beat, while the plane of its swing turns, so each swing lays
// the next petal round the flower. Its brush lifts as it swings in, so the
// middle stays open. The beat is the time between kicks, the median of the
// last three, and each kick near a tip pulls the swing's phase toward it.
const KICK_C = vec2f(0.0, -0.08); // where the pendulum hangs at rest
const KICK_PETALS: f32 = 16.0; // petals, and beats, a turn of the flower
const KICK_DRIFT: f32 = 0.33; // how far past the last each turn goes, in petals
const KICK_HOLLOW: f32 = 0.18; // how near the middle a swing comes back, of the whole
const KICK_BEAT: f32 = 0.75; // seconds a beat before any kick, and in silence
const KICK_BEAT_MIN: f32 = 0.3; // the shortest beat it keeps (200 a minute)
const KICK_BEAT_MAX: f32 = 1.5; // the longest (40 a minute)
const KICK_FOLLOW: f32 = 0.3; // how far each kick moves the beat toward its own
const KICK_LOCK: f32 = 0.6; // how much of a kick's distance from a tip is put right
const KICK_LOCK_TAU: f32 = 0.25; // seconds to put most of it right, smoothly
const KICK_MAX: f32 = 0.62; // the widest it swings
const KICK_PUSH: f32 = 0.36; // how much wider one full kick swings it
const KICK_TAU: f32 = 1.7; // seconds for the swing to die to a third
const IDLE_P: f32 = 7.0; // seconds between the hand's pushes, in silence
const IDLE_LIFT: f32 = 0.26; // the swing below which the hand lifts the brush, in silence

// BASS: a slow circle round the rim, and a small fast one turning the other
// way, which throws out a loop on every turn.
const BASS_F: f32 = 0.08; // turns a second round the rim
const BASS_LOOPS: f32 = 11.1; // loops a turn
const BASS_E: f32 = 0.12; // how big the loops are
const BASS_GLIDE: f32 = 1.4; // how fast the swing follows the bass line

// HATS: a small circle that spins fast, carried slowly along the top.
const HAT_F: f32 = 6.0; // turns a second
const HAT_Y: f32 = 0.76; // the height it runs at

// TUNE: two pendulums at right angles, at the ratio of the interval, over a
// table that turns slowly.
const TUNE_F: f32 = 0.6; // their mean frequency, a second
const TUNE_A: f32 = 0.36; // how wide they swing
const TUNE_GLIDE: f32 = 2.0; // how fast the ratio glides to a new interval
const TUNE_LOCK: f32 = 0.35; // how fast a settled figure eases open
const TUNE_HOLD: f32 = 1.35; // how much louder two notes must be to take over
const TUNE_PUSH: f32 = 0.45; // how much wider a note swings them
const TUNE_TAU: f32 = 2.2; // seconds for that to die to a third
const TUNE_ROT: f32 = 0.03; // turns a second of the table

// The shapes of the shared envelopes (see hitEnv in the header).
const KICK_IN: f32 = 0.06;
const KICK_OUT: f32 = 0.20;

// ---- the memory --------------------------------------------------------------
// One number a pixel, 20 bits in two channels, each a whole number from 0 to
// 1023 stored as (1 + n / 1024) * MEM, which a 16-bit float holds exactly.
const MEM: f32 = 0.0078125;
const M_KICK_A: i32 = 0;
const M_KICK_P1: i32 = 1;
const M_KICK_P2: i32 = 2;
const M_BASS_A: i32 = 3;
const M_BASS_P1: i32 = 4;
const M_BASS_P2: i32 = 5;
const M_HAT_P: i32 = 6;
const M_TUNE_PX: i32 = 7;
const M_TUNE_PY: i32 = 8;
const M_TUNE_R: i32 = 9;
const M_TUNE_L: i32 = 10;
const M_TUNE_Y: i32 = 11;
const M_CHROMA: i32 = 12; // 12 to 15: the twelve pitch classes, three a pixel
const M_PAIR: i32 = 16; // the two pitch classes the figure is drawn for
const M_TUNE_S: i32 = 17; // how far the notes have swung the tune wider
const M_TUNE_T: i32 = 18; // how far the tune's table has turned
const M_SNARE_N: i32 = 19; // the last snare whose flick is on the paper
const M_HAT_N: i32 = 20; // the last hat whose droplets are on the paper
const M_KICK_BEAT: i32 = 21; // the length of the kick's beat, over 2 seconds
const M_KICK_LAG: i32 = 22; // how much of the beat's phase is still to put right, plus 0.5
const M_KICK_N: i32 = 23; // the last kick the beat has been set by
const M_COUNT: i32 = 24;

// The three channels of memory pixel i, as whole numbers.
fn memRaw(i: i32) -> vec3f {
  return round((textureLoad(tPrev, vec2i(i, 0), 0).rgb / MEM - 1.0) * 1024.0);
}

// The number in memory pixel i, 0..1, or -1 if there is none yet.
fn memGet(i: i32) -> f32 {
  let m = memRaw(i);
  if (min(m.r, m.g) < 0.0 || max(m.r, m.g) > 1023.0) {
    return -1.0;
  }
  return (m.r * 1024.0 + m.g) / 1048575.0;
}

fn memPut(v: f32) -> vec4f {
  let n = round(clamp(v, 0.0, 1.0) * 1048575.0);
  let hi = floor(n / 1024.0);
  return vec4f(MEM * (1.0 + vec3f(hi, n - hi * 1024.0, 0.0) / 1024.0), 0.0);
}

// Three whole numbers from 0 to 1023, one a channel.
fn memPut3(n: vec3f) -> vec4f {
  return vec4f(MEM * (1.0 + clamp(n, vec3f(0.0), vec3f(1023.0)) / 1024.0), 0.0);
}

// A count of hits, kept modulo 2^20.
fn memPutN(n: f32) -> vec4f {
  let m = n - floor(n / 1048576.0) * 1048576.0;
  let hi = floor(m / 1024.0);
  return memPut3(vec3f(hi, m - hi * 1024.0, 0.0));
}

// Whether hit number n is one of the few since the count kept in memory
// pixel i: each hit is laid on the paper once, whatever the frame rate.
fn isNew(n: f32, i: i32) -> bool {
  let m = memRaw(i);
  let d = fmod(n - (m.r * 1024.0 + m.g), 1048576.0);
  return memGet(0) >= 0.0 && d > 0.5 && d < 4.5;
}

fn isMemory(pix: vec2i) -> bool {
  return pix.y == 0 && pix.x < M_COUNT;
}

// ---- the pens ----------------------------------------------------------------
// The running total of one hit's push: hitEnv's shape (a rise, then an
// exponential fall), summed over time, 0 before the hit and 1 long after.
// The swing grows by its change over a frame, so it swells at the pace of
// kickEnv and never jumps.
fn pushed(age: f32, attack: f32, release: f32) -> f32 {
  let rise = attack * (1.0 + 2.5 * (1.0 - uReact));
  let t = max(age, 0.0);
  let x = min(t / rise, 1.0);
  let sum = rise * x * x * x * (1.0 - 0.5 * x) + release * (1.0 - exp(-max(t - rise, 0.0) / release));
  return sum / (0.5 * rise + release);
}

// The just ratio of each interval class, smaller number first: unison,
// semitone 15:8 (a major seventh, its inversion), whole tone 9:8, minor third
// 5:3 (as a major sixth), major third 5:4, fourth 3:2 (as a fifth), tritone
// 45:32.
fn ratioA(ic: i32) -> f32 {
  var t = array<f32, 7>(1.0, 8.0, 8.0, 3.0, 4.0, 2.0, 32.0);
  return t[ic];
}

fn ratioB(ic: i32) -> f32 {
  var t = array<f32, 7>(1.0, 15.0, 9.0, 5.0, 5.0, 3.0, 45.0);
  return t[ic];
}

// The kick's pen, a swing of `a` at beat phase ph.x (a petal's tip at each
// whole number) in a plane turned ph.y of a turn.
fn kickPen(a: f32, ph: vec2f) -> vec2f {
  let r = a * mix(KICK_HOLLOW, 1.0, 0.5 + 0.5 * cos(TAU * ph.x));
  let w = TAU * ph.y;
  return KICK_C + r * vec2f(cos(w), sin(w));
}

fn bassPen(a: f32, ph: vec2f, ar: f32) -> vec2f {
  let w = TAU * ph;
  let r = mix(0.62, 0.8, a);
  return vec2f(r * ar * 0.9 * cos(w.x), r * sin(w.x) - 0.03) + BASS_E * (0.5 + 0.5 * a) * vec2f(cos(w.y), sin(w.y));
}

fn tunePen(c: vec2f, a: f32, ph: vec2f, turn: f32) -> vec2f {
  let w = TAU * ph;
  return c + rot(TAU * turn) * (a * vec2f(sin(w.x), 0.92 * sin(w.y)));
}

// Where the hats' brush is carried along the top, at time t.
fn hatAt(t: f32, ar: f32) -> vec2f {
  return vec2f(0.82 * ar * sin(TAU * t * 0.034 + 0.4), HAT_Y + 0.05 * sin(TAU * t * 0.057));
}

// How far the hats have dropped their brush onto the paper, `late` seconds
// before now.
fn hatTick(late: f32) -> f32 {
  var tick = 0.0;
  for (var k = 0; k < 4; k++) {
    tick += hitEnv(uHatAges[k] - late, uHatHits[k], 0.008, 0.05);
  }
  return min(tick, 1.0);
}

fn hatPen(t: f32, ph: f32, tick: f32, ar: f32) -> vec2f {
  let w = TAU * ph;
  return hatAt(t, ar) + (0.014 + 0.04 * tick) * vec2f(cos(w), 0.8 * sin(w));
}

// A snare's flick: through the middle of the paper, steep enough to cut
// across the figures. (center, direction, half length)
struct Flick {
  c: vec2f,
  dir: vec2f,
  half: f32,
}

fn flickOf(n: f32, ar: f32) -> Flick {
  let c = (hash22(vec2f(n, 41.0)) - 0.5) * vec2f(ar * 0.9, 0.6);
  let th = PI * (0.15 + 0.7 * hash21(vec2f(n, 77.0)));
  return Flick(c, vec2f(cos(th), sin(th)), 0.55 + 0.3 * hash21(vec2f(n, 13.0)));
}

// How far a flick bows to one side, a fraction along it (-1..1), in half
// lengths: a wrist's flick is never quite straight.
fn flickBend(n: f32, along: f32) -> f32 {
  return (hash21(vec2f(n, 29.0)) - 0.5) * 0.12 * (1.0 - along * along);
}

// How wide a flick is, a fraction along it, for a full hit.
fn flickWidth(n: f32, along: f32) -> f32 {
  return sqrt(max(1.0 - along * along, 0.0)) * (1.2 - 0.5 * along) * (0.75 + 0.5 * vnoise(vec2f(along * 5.0 + n * 3.1, 0.5)));
}

// Drop j thrown by snare n: where it lands, and how big it is at full force.
fn flickDrop(n: f32, j: i32, fl: Flick) -> vec3f {
  let h = hash22(vec2f(n * 7.0 + f32(j), 3.0));
  let at = fl.c + fl.dir * fl.half * (0.8 + 0.5 * h.x) + vec2f(-fl.dir.y, fl.dir.x) * (h.y - 0.5) * (0.03 + 0.12 * h.x);
  return vec3f(at, 0.0035 + 0.009 * hash21(vec2f(n, f32(j))) * (1.2 - 0.5 * h.x));
}

// Droplet j of the hat that landed at time t: where, and how big.
fn hatDrop(n: f32, j: i32, t: f32, ar: f32) -> vec3f {
  let h = hash22(vec2f(n * 5.0 + f32(j), 11.0));
  let at = hatAt(t, ar) + (h - 0.5) * vec2f(0.3, 0.15);
  return vec3f(at, 0.004 + 0.009 * hash21(vec2f(n, f32(j) + 0.5)));
}

// ---- the pendulums, a frame on -----------------------------------------------
// Every pixel works out the same, from the memory and the music: where each
// pen was at the start of this frame (the ...0 fields) and where it is now.
struct Pens {
  kickA0: f32,
  kickA: f32,
  kickP0: vec2f,
  kickP1: vec2f,
  bassA0: f32,
  bassA: f32,
  bassP0: vec2f,
  bassP1: vec2f,
  hatP0: f32,
  hatP1: f32,
  tuneA0: f32,
  tuneA: f32,
  tuneP0: vec2f,
  tuneP1: vec2f,
  ty0: f32,
  ty1: f32,
  tuneT0: f32,
  tuneT1: f32,
  mem: vec4f,
}

fn pens(pix: vec2i) -> Pens {
  let dt = uDt;
  let live = 1.0 - uIdle;
  let reach = mix(0.35, 1.0, uReact);
  let pace = mix(0.7, 1.0, uReact);
  let known = memGet(0) >= 0.0;
  var P: Pens;

  // KICK: each kick pushes the swing wider, at the pace of kickEnv; a kick
  // after a long gap pushes twice as hard. Between kicks it dies away. The
  // swing keeps the beat (below).
  let kickA0 = select(0.0, memGet(M_KICK_A) * KICK_MAX, known);
  var kickA = kickA0 * exp(-dt / (KICK_TAU * (1.0 + uIdle)));
  for (var k = 0; k < 4; k++) {
    let a = uKickAges[k];
    if (a - dt < 2.0) {
      let gap = select(0.0, uKickAges[min(k + 1, 3)] - a, k < 3);
      let drop = 1.0 + sstep(0.7, 3.0, gap);
      kickA += KICK_PUSH * drop * uKickHits[k] * reach * (pushed(a, KICK_IN, KICK_OUT) - pushed(a - dt, KICK_IN, KICK_OUT));
    }
  }
  // In silence, a hand gives it a push now and then.
  let idleAge = fract(uTime / IDLE_P) * IDLE_P;
  kickA += 0.75 * uIdle * reach * max(pushed(idleAge, KICK_IN, KICK_OUT) - pushed(idleAge - dt, KICK_IN, KICK_OUT), 0.0);
  kickA = min(kickA, KICK_MAX);
  // Its beat is the time between kicks, the median of the last three gaps.
  // A kick moves the swing's phase toward a tip: a kick near one by part of
  // the way, the first after a break all the way, and an offbeat not at all.
  // What is to be put right goes in over the next moments, never all at
  // once, and never so fast that the swing would turn back.
  var beat = select(KICK_BEAT, memGet(M_KICK_BEAT) * 2.0, known);
  var lag = select(0.0, memGet(M_KICK_LAG) - 0.5, known);
  let kickP0 = select(vec2f(0.0, 0.25), vec2f(memGet(M_KICK_P1), memGet(M_KICK_P2)), known);
  if (isNew(uKickN, M_KICK_N)) {
    let g1 = uKickAges[1] - uKickAges[0];
    let g2 = uKickAges[2] - uKickAges[1];
    let g3 = uKickAges[3] - uKickAges[2];
    let gap = max(min(g1, g2), min(max(g1, g2), g3));
    if (gap >= KICK_BEAT_MIN && gap <= KICK_BEAT_MAX) {
      beat += KICK_FOLLOW * (gap - beat);
    }
    let at = kickP0.x + lag + (dt - uKickAges[0]) / beat;
    let miss = at - round(at);
    if (g1 > 1.6 * beat) {
      lag -= miss;
    } else if (abs(miss) < 0.3) {
      lag -= KICK_LOCK * miss;
    }
    lag = clamp(lag, -0.5, 0.5);
  }
  // In silence the beat eases back to its resting pace.
  beat = clamp(mix(KICK_BEAT, beat, exp(-dt * uIdle / 5.0)), KICK_BEAT_MIN, KICK_BEAT_MAX);
  let kickDu = max(dt / beat + lag * (1.0 - exp(-dt / KICK_LOCK_TAU)), 0.3 * dt / beat);
  lag -= kickDu - dt / beat;
  let kickP1 = kickP0 + kickDu * vec2f(1.0, (1.0 + KICK_DRIFT / KICK_PETALS) / KICK_PETALS);

  // BASS: the swing follows the bass line.
  let bassGoal = uBassLine * live;
  let bassA0 = select(bassGoal, memGet(M_BASS_A), known);
  let bassA = mix(bassGoal, bassA0, exp(-dt * BASS_GLIDE));
  let bassP0 = select(vec2f(0.12, 0.0), vec2f(memGet(M_BASS_P1), memGet(M_BASS_P2)), known);
  let bassP1 = bassP0 + BASS_F * pace * dt * vec2f(1.0, -BASS_LOOPS);

  // HATS
  let hatP0 = select(0.0, memGet(M_HAT_P), known);
  let hatP1 = hatP0 + HAT_F * dt;

  // TUNE: the chroma, smoothed further so the pair of notes holds still
  // through a chord.
  var chroma12: array<f32, 12>;
  let cm = 1.0 - exp(-dt * 0.6);
  for (var i = 0; i < 4; i++) {
    let m = memRaw(M_CHROMA + i) / 1023.0;
    for (var j = 0; j < 3; j++) {
      let c = i * 3 + j;
      chroma12[c] = mix(select(chroma(c), m[j], known), chroma(c), cm);
    }
  }
  // The two loudest notes; the pair already drawn has to be beaten clearly.
  let held = memRaw(M_PAIR);
  let j1 = select(-1, i32(held.r), known);
  let j2 = select(-1, i32(held.g), known);
  var loud: array<f32, 12>;
  for (var i = 0; i < 12; i++) {
    loud[i] = chroma12[i] * select(1.0, TUNE_HOLD, i == j1 || i == j2);
  }
  var i1 = 0;
  for (var i = 1; i < 12; i++) {
    if (loud[i] > loud[i1]) {
      i1 = i;
    }
  }
  var i2 = (i1 + 1) % 12;
  for (var i = 0; i < 12; i++) {
    if (i != i1 && loud[i] > loud[i2]) {
      i2 = i;
    }
  }
  if (loud[i2] < 0.4 * loud[i1]) {
    i2 = i1;
  }
  let d = (i2 - i1 + 12) % 12;
  let ic = min(d, 12 - d);
  let ja = ratioA(ic);
  let jb = ratioB(ic);
  // The ratio glides to the interval's, in log terms, never slower than a
  // steady creep, so it arrives.
  let goal = log2(jb / ja);
  let lr0 = select(goal, memGet(M_TUNE_R), known);
  let gap = goal - lr0;
  let lr = lr0 + sign(gap) * min(abs(gap), max(abs(gap) * (1.0 - exp(-dt * TUNE_GLIDE)), 0.12 * dt));
  let ratio = exp2(lr);
  let tuneP0 = select(vec2f(0.0, 0.25), vec2f(memGet(M_TUNE_PX), memGet(M_TUNE_PY)), known);
  var tuneP1 = tuneP0 + TUNE_F * pace * dt * vec2f(1.0 / sqrt(ratio), sqrt(ratio));
  // Once the ratio has settled, the phases ease to the most open figure.
  {
    let off = (jb * tuneP1.x - ja * tuneP1.y - (jb - ja) * 0.25 - 0.25) * 2.0;
    let e = fract(off + 0.5) - 0.5;
    let settled = sstep(0.03, 0.0, abs(lr - goal));
    tuneP1.y += e * 0.5 / ja * (1.0 - exp(-dt * TUNE_LOCK)) * settled;
  }
  let tuneL0 = select(uTune, memGet(M_TUNE_L), known);
  let tuneL = mix(uTune, tuneL0, exp(-dt * 0.6));
  // Each note swings the pendulums a little wider, and that dies away.
  let tuneS0 = select(0.0, memGet(M_TUNE_S), known);
  var tuneS = tuneS0 * exp(-dt / TUNE_TAU);
  for (var k = 0; k < 4; k++) {
    let a = uNoteAges[k];
    if (a - dt < 2.0) {
      tuneS += TUNE_PUSH * uNoteHits[k] * reach * (pushed(a, 0.02, 0.3) - pushed(a - dt, 0.02, 0.3));
    }
  }
  tuneS = min(tuneS, 1.0);
  let tyGoal = -0.45 + uPitch;
  let ty0 = select(tyGoal, memGet(M_TUNE_Y) * 2.0 - 1.0, known);
  let ty1 = mix(tyGoal, ty0, exp(-dt * 1.2));
  let tuneT0 = select(0.0, memGet(M_TUNE_T), known);

  P.kickA0 = kickA0;
  P.kickA = kickA;
  P.kickP0 = kickP0;
  P.kickP1 = kickP1;
  P.bassA0 = bassA0;
  P.bassA = bassA;
  P.bassP0 = bassP0;
  P.bassP1 = bassP1;
  P.hatP0 = hatP0;
  P.hatP1 = hatP1;
  P.tuneA0 = TUNE_A * (0.75 + 0.4 * tuneS0) * (0.75 + 0.25 * tuneL0);
  P.tuneA = TUNE_A * (0.75 + 0.4 * tuneS) * (0.75 + 0.25 * tuneL);
  P.tuneP0 = tuneP0;
  P.tuneP1 = tuneP1;
  P.ty0 = ty0;
  P.ty1 = ty1;
  P.tuneT0 = tuneT0;
  P.tuneT1 = tuneT0 + TUNE_ROT * pace * dt;
  P.mem = vec4f(0.0);
  if (isMemory(pix)) {
    switch (pix.x) {
      case 0: { P.mem = memPut(kickA / KICK_MAX); }
      case 1: { P.mem = memPut(fract(kickP1.x)); }
      case 2: { P.mem = memPut(fract(kickP1.y)); }
      case 3: { P.mem = memPut(bassA); }
      case 4: { P.mem = memPut(fract(bassP1.x)); }
      case 5: { P.mem = memPut(fract(bassP1.y)); }
      case 6: { P.mem = memPut(fract(hatP1)); }
      case 7: { P.mem = memPut(fract(tuneP1.x)); }
      case 8: { P.mem = memPut(fract(tuneP1.y)); }
      case 9: { P.mem = memPut(lr); }
      case 10: { P.mem = memPut(tuneL); }
      case 11: { P.mem = memPut(ty1 * 0.5 + 0.5); }
      case 16: { P.mem = memPut3(vec3f(f32(i1), f32(i2), 0.0)); }
      case 17: { P.mem = memPut(tuneS); }
      case 18: { P.mem = memPut(fract(P.tuneT1)); }
      case 19: { P.mem = memPutN(uSnareN); }
      case 20: { P.mem = memPutN(uHatN); }
      case 21: { P.mem = memPut(beat * 0.5); }
      case 22: { P.mem = memPut(lag + 0.5); }
      case 23: { P.mem = memPutN(uKickN); }
      default: {
        let i = (pix.x - M_CHROMA) * 3;
        P.mem = memPut3(round(vec3f(chroma12[i], chroma12[i + 1], chroma12[i + 2]) * 1023.0));
      }
    }
  }
  return P;
}

// Where pen v is, a fraction f of the way through this frame's stretch.
fn penAt(P: Pens, v: i32, f: f32, ar: f32) -> vec2f {
  switch (v) {
    case 0: {
      return kickPen(mix(P.kickA0, P.kickA, f), mix(P.kickP0, P.kickP1, f));
    }
    case 3: {
      return bassPen(mix(P.bassA0, P.bassA, f), mix(P.bassP0, P.bassP1, f), ar);
    }
    case 4: {
      return tunePen(vec2f(0.0, mix(P.ty0, P.ty1, f)), mix(P.tuneA0, P.tuneA, f), mix(P.tuneP0, P.tuneP1, f), mix(P.tuneT0, P.tuneT1, f));
    }
    default: {
      let late = uDt * (1.0 - f);
      return hatPen(uTime - late, mix(P.hatP0, P.hatP1, f), hatTick(late), ar);
    }
  }
}

// Where pen v was at the start of this frame, from the memory alone: a cheap
// way for a pixel to find out that no pen can reach it, before it works out
// the whole of pens().
fn penStart(v: i32, ar: f32) -> vec2f {
  switch (v) {
    case 0: {
      return kickPen(memGet(M_KICK_A) * KICK_MAX, vec2f(memGet(M_KICK_P1), memGet(M_KICK_P2)));
    }
    case 3: {
      return bassPen(memGet(M_BASS_A), vec2f(memGet(M_BASS_P1), memGet(M_BASS_P2)), ar);
    }
    case 4: {
      let a = TUNE_A * (0.75 + 0.4 * memGet(M_TUNE_S)) * (0.75 + 0.25 * memGet(M_TUNE_L));
      return tunePen(vec2f(0.0, memGet(M_TUNE_Y) * 2.0 - 1.0), a, vec2f(memGet(M_TUNE_PX), memGet(M_TUNE_PY)), memGet(M_TUNE_T));
    }
    default: {
      return hatPen(uTime - uDt, memGet(M_HAT_P), hatTick(uDt), ar);
    }
  }
}

// How firmly pen v presses on the paper, a fraction f through the stretch.
fn penPress(P: Pens, v: i32, f: f32) -> f32 {
  switch (v) {
    case 0: {
      let lo = mix(0.04, IDLE_LIFT, uIdle);
      // The brush lifts as the swing comes back in, so the middle stays open,
      // and sooner in silence, when the hand's swings die away in the middle.
      let swing = 0.5 + 0.5 * cos(TAU * mix(P.kickP0.x, P.kickP1.x, f));
      return sstep(lo, lo + 0.06, mix(P.kickA0, P.kickA, f)) * sstep(mix(0.04, 0.3, uIdle), mix(0.3, 0.65, uIdle), swing);
    }
    case 3: {
      return sstep(0.1, 0.3, mix(P.bassA0, P.bassA, f)) * (1.0 - uIdle);
    }
    case 4: {
      return sstep(0.1, 0.3, uTune) * (0.6 + 0.4 * uTune);
    }
    default: {
      return hatTick(uDt * (1.0 - f));
    }
  }
}

// Half the farthest pen v can travel in a frame.
fn penReach(v: i32, ar: f32) -> f32 {
  let dt = uDt;
  switch (v) {
    case 0: {
      let fastest = 1.0 / KICK_BEAT_MIN + 0.5 / KICK_LOCK_TAU; // beats a second
      return 0.5 * dt * (KICK_MAX * (PI * (1.0 - KICK_HOLLOW) + TAU / KICK_PETALS) * fastest + 5.0);
    }
    case 3: {
      return 0.5 * dt * (TAU * BASS_F * (0.8 * ar + BASS_LOOPS * BASS_E) + 0.4);
    }
    case 4: {
      return 0.5 * dt * (TAU * TUNE_F * 1.5 * TUNE_A + 1.0);
    }
    default: {
      return 0.06 + 0.5 * dt * (TAU * HAT_F * 0.054 + 0.5);
    }
  }
}

// Whether pen v could touch the paper at all this frame.
fn penLive(P: Pens, v: i32) -> bool {
  switch (v) {
    case 0: {
      return max(P.kickA0, P.kickA) > mix(0.04, IDLE_LIFT, uIdle);
    }
    case 3: {
      return max(P.bassA0, P.bassA) > 0.1 && uIdle < 1.0;
    }
    case 4: {
      return uTune > 0.1;
    }
    default: {
      return hatTick(0.0) + hatTick(uDt) > 0.0005;
    }
  }
}

// ---- the paper -------------------------------------------------------------------
// Cold-pressed paper: soft mounds about a millimeter across, pressed into it
// by the felt it was made between, over a gentler swell. Its height, 0 in the
// hollows and about 1 on the mounds, and its slope (per aspect unit).
const PAPER_S: f32 = 75.0; // mounds per aspect unit, about

fn vnoiseD(p: vec2f) -> vec3f {
  let i = floor(p);
  let f = fract(p);
  let u = f * f * (3.0 - 2.0 * f);
  let du = 6.0 * f * (1.0 - f);
  let a = hash21(i);
  let b = hash21(i + vec2f(1.0, 0.0));
  let c = hash21(i + vec2f(0.0, 1.0));
  let d = hash21(i + vec2f(1.0, 1.0));
  let k = a - b - c + d;
  return vec3f(a + (b - a) * u.x + (c - a) * u.y + k * u.x * u.y, du * vec2f(b - a + k * u.y, c - a + k * u.x));
}

fn paperAt(p: vec2f) -> vec3f {
  // Three octaves of noise, each turned from the last so no grid shows.
  var h = 0.0;
  var g = vec2f(0.0);
  var amp = 0.55;
  var sc = PAPER_S;
  var m = mat2x2f(1.0, 0.0, 0.0, 1.0);
  for (var i = 0; i < 3; i++) {
    let n = vnoiseD(m * p * sc + vec2f(f32(i) * 7.3, f32(i) * 3.1));
    h += amp * n.x;
    g += amp * sc * (transpose(m) * n.yz);
    amp *= 0.52;
    sc *= 2.1;
    m = m * mat2x2f(0.8, -0.6, 0.6, 0.8);
  }
  return vec3f((h - 0.5) * 1.6 + 0.5, g * 1.6);
}

// How easily water crosses between two pixels at e: the fibers lie every
// which way, so wet paint creeps out along some and not others.
fn fiberAt(e: vec2f) -> f32 {
  let f = vnoise(rot(0.5) * e * vec2f(700.0, 90.0)) * vnoise(rot(-1.1) * e * vec2f(520.0, 70.0) + 5.0);
  return 0.35 + 2.0 * f;
}

// ---- the paint -------------------------------------------------------------------
// The state is two sets of four numbers a pixel (`state_layers`): the water
// standing on the paper and the pigment carried in it, then the pigment that
// has settled into the paper and the water the paper holds. Rates are in
// state pixels (at 1080 rows, a pixel is a 540th of half the height of the
// paper) and seconds, and water is in units of what a brush lays in one pass,
// about. The water moves in short steps (`state_steps`), each uStepDt
// seconds long; what moves more slowly moves once a frame, in the first. When
// frames come slower than sixty a second the film flows slower than the clock;
// everything else keeps time.
//
// The standing water is a thin film (Herson, Paris and Michel 2026). It flows
// faster the deeper it is, as the cube of its depth: its weight levels it,
// its surface tension pulls its surface smooth and rounds a bead at the head
// of a drip, and the board, which leans back a little, draws it down. The
// film runs only onto paper that is already wet, so the wet edge of a wash
// stays where the brush left it (Curtis et al. 1997), unless the film is deep
// enough to break over the dry paper: a drip. The paper drinks the film, and
// the water it holds creeps along its fibers (Chu and Tai 2005), wetting the
// paper ahead of the film, farther along some fibers than others. The air
// takes the film fastest at its edge, which stays where it is, so water flows
// out to the edge to make up the loss and carries its pigment there: the dark
// rim of a dried wash (Deegan et al. 1997). The pigment settles out of the
// water onto the paper, fastest where the water is thin and in the hollows of
// the paper: granulation. What is still in the water when the film has gone
// stays loose in the damp paper, and fresh water running in carries it out
// to its own new edge, which dries dark and frilled: a bloom. Once the paper
// dries, the rest settles too, and fresh water lifts little of it again.

// The film. At six steps a sixtieth of a second, the finest ripple it can
// hold changes by at most M_MAX * (64 S_T + 8 G_N) / 360 = 1.4 of itself in a
// step, below the 2 at which the steps would come apart.
const S_T: f32 = 1.5; // its surface tension: how hard its surface pulls itself smooth
const G_N: f32 = 4.0; // its weight, which levels it
const G_T: f32 = 8.0; // the lean of the board: how hard it is drawn down
const M_MAX: f32 = 4.0; // the most its depth speeds it (as the cube of the depth)
const H_LINK: f32 = 0.02; // film this deep on both sides of an edge is one body of water
const H_BREAK: f32 = 1.8; // film this deep breaks over dry paper, along one of its runs (see runAt)
const RUN_GAP: f32 = 120.0; // pixels between the runs, about
const RUN_W: f32 = 6.0; // how wide a run is (half pixels)
const E_H: f32 = 0.2; // water a second the air takes from the film
const E_EDGE: f32 = 3.0; // and how many times as much again at its edge

// The paper's water.
const S_CAP: f32 = 0.5; // how much water the paper holds
const S_OPEN: f32 = 0.4; // paper this wet lets the film onto it
const DRINK: f32 = 5.0; // how fast the paper drinks the film (a second, in proportion to its room)
const SEEP: f32 = 0.25; // how fast its water creeps along the fibers (pixels^2 a second)
const E_S: f32 = 0.2; // and how fast the paper dries (water a second)

// The pigment.
const SETTLE: f32 = 0.25; // how fast it settles out of a unit of water (a second)
const SETTLE_DAMP: f32 = 0.3; // and out of damp paper with no film on it (a second)
const GRAN: f32 = 0.7; // how much faster in the hollows of the paper, and slower on the mounds
const LIFT: f32 = 0.02; // how fast fresh water lifts settled paint again (a second)
const MIX: f32 = 2.0; // how fast it spreads through the water (pixels^2 a second)
const WATER: f32 = 1.0; // water a brush lays in one pass
const FADE: f32 = 0.999; // what is left of the pigment after a frame at 60 a second
const INK: f32 = 0.65; // what a unit of any paint soaks up, in each of red, green and blue on average
const SIGMA: f32 = 0.15; // and how much it scatters (see show)

// The pace each pen swings at, about (aspect units a second): slower than
// this its brush lays more paint and spreads wider, faster it runs dry.
fn paceOf(v: i32) -> f32 {
  switch (v) {
    case 0: { return 1.8; }
    case 4: { return 1.2; }
    default: { return 1.0; }
  }
}

// Each brush: (radius at an even pace, pigment, water).
fn brushOf(v: i32) -> vec3f {
  switch (v) {
    case 0: { return vec3f(0.032, 0.75, 1.0); }
    case 3: { return vec3f(0.028, 0.8, 1.0); }
    case 4: { return vec3f(0.022, 0.75, 0.9); }
    default: { return vec3f(0.011, 1.2, 0.8); }
  }
}

// The paint a brush that is never lifted has on it: another with each hit or
// note, and with the chord for the bass.
fn paintOn(v: i32) -> vec3f {
  switch (v) {
    case 0: { return kickCol(0); }
    case 3: { return bassCol(); }
    case 4: { return noteCol(0); }
    default: { return hatCol(0); }
  }
}

// What one voice's paint, of the color `own`, soaks up, per unit of it. Every
// paint soaks up the same in all (3 INK), so that how much paint there is can
// be told from what it soaks up, and how much it scatters with it.
fn inkOf(v: i32, own: vec3f) -> vec3f {
  var c = own;
  if (uIdle > 0.0 && (v == KICK || v == TUNE)) {
    c = mix(c, pal(uHarmony * 3.0 + select(0.1, 0.3, v == TUNE)), uIdle);
  }
  // What the color does not reflect; a pale color takes the rest of its
  // depth from a neutral gray.
  let a = -log(clamp(c / max(max(c.r, max(c.g, c.b)), 1e-3), vec3f(0.03), vec3f(1.0)));
  let am = max(a.r, max(a.g, a.b));
  let sat = sstep(0.0, 1.4, am);
  let k = a / max(am, 1e-3) * 1.15 * sat + vec3f(0.75 * (1.0 - sat) + 0.1);
  return k * (3.0 * INK / (k.r + k.g + k.b));
}

// A round brush of radius rad dragged from a to b: how much paint it lays at
// q, across its width (the pigment, even right up to the edge and streaked
// by the bristles, and the water, which stands level and falls away at the
// edge). Stretches laid end to end add up to one unbroken stroke. h is the
// height of the paper at q: the wet edge reaches a little farther onto the
// mounds.
fn brushCover(q: vec2f, a: vec2f, b: vec2f, rad: f32, h: f32, seed: f32) -> vec2f {
  let d = b - a;
  let len = max(length(d), 1e-6);
  let dir = d / len;
  let r = q - a;
  let u = dot(r, dir);
  let R = rad * (0.9 + 0.2 * h);
  let x = (r.x * dir.y - r.y * dir.x) / R;
  let ends = sstep(-R * 0.5, R * 0.5, u) - sstep(len - R * 0.5, len + R * 0.5, u);
  let level = sstep(1.0, 0.55, abs(x)) * ends;
  let even = sstep(1.0, 0.9, abs(x)) * ends;
  let streak = 0.84 + 0.32 * vnoise(vec2f(x * 6.5 + seed * 17.0, seed));
  return vec2f(even * streak, level);
}

// A bead of paint of radius rr at c: how deep it is at q.
fn drop(q: vec2f, c: vec2f, rr: f32) -> f32 {
  let x = length(q - c) / rr;
  return sqrt(max(1.0 - x * x, 0.0));
}

// The state is kept at half precision, which would round away a change as
// small as a step's drying; and some graphics cards round toward zero, which
// would wear the paint away a little at every step. So each number is
// rounded here, to one of the half-precision numbers either side of it, at
// random and in proportion, the nearer more often: the average comes out
// right, and nothing is left for the card to round.
fn dither16(v: vec4f, pix: vec2i, salt: f32) -> vec4f {
  let x = max(v, vec4f(0.0));
  let ulp = exp2(floor(log2(max(x, vec4f(6.2e-5)))) - 10.0);
  let lo = floor(x / ulp) * ulp;
  let s = vec2f(pix) + fract(uTime * 7.31 + uStep * 0.1373 + salt * 0.291) * 517.0;
  let r = vec4f(hash21(s), hash21(s + 19.1), hash21(s + 37.7), hash21(s + 53.3));
  return lo + ulp * select(vec4f(0.0), vec4f(1.0), r < (x - lo) / ulp);
}

// The film and its pigment at q, kept to the paper: the rows below the top
// one, which holds the memory.
fn filmAt(q: vec2i, size: vec2i) -> vec4f {
  return max(textureLoad(tPrev, clamp(q, vec2i(0, 1), size - 1), 0), vec4f(0.0));
}

// The water the paper holds at q.
fn soakAt(q: vec2i, size: vec2i) -> f32 {
  return max(textureLoad(tPrev1, clamp(q, vec2i(0, 1), size - 1), 0).a, 0.0);
}

// How far the film's surface curves at the middle of five depths: the
// middle, then its neighbors to the right, left, below and above.
fn curve(c: f32, e: f32, w: f32, s: f32, n: f32) -> f32 {
  return (e + w) + (s + n) - 4.0 * c;
}

// The pressure in a film of depth h whose surface curves by k: its weight,
// and its surface tension, which pushes out of a bulge and into a hollow.
fn pressure(h: f32, k: f32) -> f32 {
  return G_N * h - S_T * k;
}

// How far two depths of film are one body of water, 0..1.
fn linked(ha: f32, hb: f32) -> f32 {
  return sstep(H_LINK, 2.0 * H_LINK, min(ha, hb));
}


// How far the edge at `at` (in half pixels) lies along one of the runs down
// the paper where a heavy bead can break away, 0..1: narrow and nearly
// straight, as the fibers happen to lie, a few to the width of the paper.
// Elsewhere dry paper holds the film back, however deep. So a bead breaks
// away in one place and runs down as a single drip, rather than fraying all
// along its edge, as a film running down glass does.
fn runAt(at: vec2f) -> f32 {
  let gap = 2.0 * RUN_GAP;
  let col = floor(at.x / gap);
  let k = hash22(vec2f(col, 7.0));
  let x = (col + 0.2 + 0.6 * k.x) * gap + 6.0 * sin(at.y * 0.013 + k.y * TAU);
  return sstep(RUN_W, 0.4 * RUN_W, abs(at.x - x)) * step(0.3, k.y);
}

// The water that crosses an edge in a step of dt, from a to b: a to the left
// of b, or above it, and then down is 1 and the lean of the board draws the
// film across. For each side its depth, the curve of its surface and the
// water in its paper; at is where the edge is, in half pixels. Both sides of
// the edge work it out alike, so what one loses the other gains.
fn crossing(ha: f32, ka: f32, sa: f32, hb: f32, kb: f32, sb: f32, down: f32, at: vec2f, dt: f32) -> f32 {
  let m = min(0.5 * (ha * ha * ha + hb * hb * hb), M_MAX);
  let f = m * (pressure(ha, ka) - pressure(hb, kb) + down * G_T) * dt;
  // The film runs onto wet paper only, unless it is deep enough to break
  // over the dry along a run.
  let ahead = select(sa, sb, f > 0.0);
  let source = select(hb, ha, f > 0.0);
  var open = max(sstep(0.5 * S_OPEN, S_OPEN, ahead), linked(ha, hb));
  if (open < 1.0 && source > 0.8 * H_BREAK) {
    open = max(open, runAt(at) * sstep(0.85 * H_BREAK, 1.15 * H_BREAK, source));
  }
  // And no edge takes more than a quarter of what one side has.
  return clamp(f * open, -0.24 * hb, 0.24 * ha);
}

// The pigment that crosses with that water, and spreads through it.
fn carried(f: f32, pa: vec3f, ha: f32, pb: vec3f, hb: f32, dt: f32) -> vec3f {
  let ca = pa / max(ha, 1e-3);
  let cb = pb / max(hb, 1e-3);
  var fp = f * select(cb, ca, f > 0.0);
  fp += min(MIX * dt, 0.1) * linked(ha, hb) * min(ha, hb) * (ca - cb);
  return clamp(fp, -0.24 * pb, 0.24 * pa);
}

fn state(uv: vec2f) -> Layers {
  let size = vec2i(textureDimensions(tPrev));
  let pix = vec2i(uv * vec2f(size));
  let first = uStep < 0.5;
  // The top row holds the memory, which moves on in the first step of each
  // frame.
  if (pix.y == 0) {
    var m = vec4f(0.0);
    if (isMemory(pix)) {
      if (first) {
        m = pens(pix).mem;
      } else {
        m = textureLoad(tPrev, pix, 0);
      }
    }
    return Layers(m, vec4f(0.0));
  }
  let p = aspect(uv);
  let ar = uRes.x / uRes.y;
  let pxs = 2.0 / f32(size.y);
  let dt = uStepDt; // the film's step, which falls behind when frames are long
  let sdt = uDt / uSteps; // the step's share of the frame, for what only drains
  let pace = mix(0.7, 1.0, uReact);
  let raw0 = textureLoad(tPrev, pix, 0);
  let raw1 = textureLoad(tPrev1, pix, 0);
  let c0 = max(raw0, vec4f(0.0));
  let c1 = max(raw1, vec4f(0.0));
  var pig = c0.rgb; // the pigment in the film
  var h = c0.a; // the film
  var dep = c1.rgb; // the pigment in the paper
  var s = c1.a; // the water in the paper

  // ---- the film flows ---------------------------------------------------------
  let E = filmAt(pix + vec2i(1, 0), size);
  let W = filmAt(pix - vec2i(1, 0), size);
  let S = filmAt(pix + vec2i(0, 1), size);
  let N = filmAt(pix - vec2i(0, 1), size);
  let wet = max(max(h, E.a), max(W.a, max(S.a, N.a))) > 0.0;
  // Most of the paper has no water on it or beside it, and nothing changes
  // there between one frame's first step and the next.
  if (!wet && !first) {
    return Layers(raw0, raw1);
  }
  if (wet) {
    // The curve of the surface here and at each neighbor.
    let hNE = filmAt(pix + vec2i(1, -1), size).a;
    let hSE = filmAt(pix + vec2i(1, 1), size).a;
    let hNW = filmAt(pix + vec2i(-1, -1), size).a;
    let hSW = filmAt(pix + vec2i(-1, 1), size).a;
    let kc = curve(h, E.a, W.a, S.a, N.a);
    let kE = curve(E.a, filmAt(pix + vec2i(2, 0), size).a, h, hSE, hNE);
    let kW = curve(W.a, h, filmAt(pix - vec2i(2, 0), size).a, hSW, hNW);
    let kS = curve(S.a, hSE, hSW, filmAt(pix + vec2i(0, 2), size).a, h);
    let kN = curve(N.a, hNE, hNW, h, filmAt(pix - vec2i(0, 2), size).a);
    let at = 2.0 * vec2f(pix);
    var fE = crossing(h, kc, s, E.a, kE, soakAt(pix + vec2i(1, 0), size), 0.0, at + vec2f(1.0, 0.0), dt);
    var fW = crossing(W.a, kW, soakAt(pix - vec2i(1, 0), size), h, kc, s, 0.0, at - vec2f(1.0, 0.0), dt);
    var fS = crossing(h, kc, s, S.a, kS, soakAt(pix + vec2i(0, 1), size), 1.0, at + vec2f(0.0, 1.0), dt);
    var fN = crossing(N.a, kN, soakAt(pix - vec2i(0, 1), size), h, kc, s, 1.0, at - vec2f(0.0, 1.0), dt);
    // Nothing crosses the edges of the paper.
    fE = select(fE, 0.0, pix.x + 1 >= size.x);
    fW = select(fW, 0.0, pix.x == 0);
    fS = select(fS, 0.0, pix.y + 1 >= size.y);
    fN = select(fN, 0.0, pix.y == 1);
    let pE = carried(fE, pig, h, E.rgb, E.a, dt);
    let pW = carried(fW, W.rgb, W.a, pig, h, dt);
    let pS = carried(fS, pig, h, S.rgb, S.a, dt);
    let pN = carried(fN, N.rgb, N.a, pig, h, dt);
    // The air takes the film fastest at its edge, beside dry paper.
    let edge = 0.25 * (sstep(H_LINK, 0.0, E.a) + sstep(H_LINK, 0.0, W.a) + sstep(H_LINK, 0.0, S.a) + sstep(H_LINK, 0.0, N.a));
    h = max(h + fW + fN - fE - fS - E_H * (1.0 + E_EDGE * edge) * sdt, 0.0);
    pig = max(pig + pW + pN - pE - pS, vec3f(0.0));
  }
  // The paper drinks the film.
  let drink = min(h, DRINK * max(S_CAP - s, 0.0) * sdt);
  h -= drink;
  s += drink;

  // ---- once a frame -------------------------------------------------------------
  if (first) {
    let fdt = uDt;
    // The paper dries once no film stands on it.
    s = max(s - E_S * fdt * sstep(H_LINK, 0.0, h), 0.0);
    // The paper's water creeps along its fibers, where there is more on one
    // side than the other.
    let sE = soakAt(pix + vec2i(1, 0), size);
    let sW = soakAt(pix - vec2i(1, 0), size);
    let sS = soakAt(pix + vec2i(0, 1), size);
    let sN = soakAt(pix - vec2i(0, 1), size);
    if (max(max(sE, sW), max(sS, sN)) - min(min(min(sE, sW), min(sS, sN)), c1.a) > 0.002) {
      let at = vec2f(pix) + 0.5;
      let kE = select(min(SEEP * fdt * fiberAt((at + vec2f(0.5, 0.0)) * pxs), 0.12), 0.0, pix.x + 1 >= size.x);
      let kW = select(min(SEEP * fdt * fiberAt((at - vec2f(0.5, 0.0)) * pxs), 0.12), 0.0, pix.x == 0);
      let kS = select(min(SEEP * fdt * fiberAt((at + vec2f(0.0, 0.5)) * pxs), 0.12), 0.0, pix.y + 1 >= size.y);
      let kN = select(min(SEEP * fdt * fiberAt((at - vec2f(0.0, 0.5)) * pxs), 0.12), 0.0, pix.y == 1);
      s = max(s + kE * (sE - c1.a) + kW * (sW - c1.a) + kS * (sS - c1.a) + kN * (sN - c1.a), 0.0);
    }
    // Whether a pen could reach here this frame.
    var vs = array<i32, 4>(BASS, KICK, TUNE, HATS);
    var near = false;
    for (var vi = 0; vi < 4; vi++) {
      let v = vs[vi];
      near = near || length(p - penStart(v, ar)) < 2.0 * penReach(v, ar) + brushOf(v).x * 1.8 + 4.0 * pxs;
    }
    let inked = max(pig.r, max(pig.g, pig.b)) > 0.0;
    let hp = select(0.0, paperAt(p).x, inked || near);
    // The pigment settles out of the water onto the paper, fastest where the
    // water is thin and in the hollows. Once the film has gone, what is left
    // stays loose in the damp paper, settling slowly, and all of it settles
    // once the paper is dry. Fresh water lifts a little of it again.
    if (inked) {
      let hill = clamp(hp, 0.0, 1.0);
      let rate = select(SETTLE_DAMP, SETTLE / (h + 0.1), h > H_LINK) * (1.0 + GRAN * (1.0 - 2.0 * hill));
      let down = select(pig * (1.0 - exp(-rate * fdt)), pig, h <= H_LINK && s < 0.1 * S_CAP);
      pig -= down;
      dep += down;
    }
    if (h > H_LINK && max(dep.r, max(dep.g, dep.b)) > 0.0) {
      let up = dep * (1.0 - exp(-LIFT * fdt)) * sstep(H_LINK, 0.3, h);
      pig += up;
      dep -= up;
    }
    // The pigment fades slowly, a little faster in a full mix.
    let fade = pow(mix(FADE, FADE - 0.0007, max(sstep(0.3, 0.9, uEnergy), uIdle)), FR * pace);
    pig *= fade;
    dep *= fade;

    // ---- the pens lay their paint -------------------------------------------------
    if (near) {
      let P = pens(pix);
      for (var vi = 0; vi < 4; vi++) {
        let v = vs[vi];
        if (!penLive(P, v)) {
          continue;
        }
        let br = brushOf(v);
        let n = i32(ceil(fdt * select(240.0, 400.0, v == HATS)));
        var a = penAt(P, v, 0.0, ar);
        var lay = vec2f(0.0);
        for (var i = 1; i <= n; i++) {
          let f = f32(i) / f32(n);
          let b = penAt(P, v, f, ar);
          let speed = length(b - a) / (fdt / f32(n));
          // A brush leaves more paint where it moves slowly, at the turns of
          // a swing, and spreads wider there.
          let dwell = clamp(pow(paceOf(v) / max(speed, 1e-4), 0.6), 0.45, 2.6);
          let cov = brushCover(p, a, b, br.x * (0.6 + 0.4 * dwell), hp, f32(v) + 1.0);
          // Swung fast it runs dry, and skips across the tooth of the paper.
          let thr = mix(-0.2, 0.62, sstep(0.8, 0.45, dwell));
          let gate = sstep(thr - 0.07, thr + 0.07, hp);
          lay += cov * dwell * penPress(P, v, f) * gate;
          a = b;
        }
        if (lay.y > 0.0) {
          h += lay.y * br.z * WATER;
          pig += inkOf(v, paintOn(v)) * lay.x * br.y;
        }
      }
    }

    // ---- SNARE: a flick of the brush straight across, throwing drops ----------
    for (var kk = 0; kk < 4; kk++) {
      let nn = uSnareN - f32(kk);
      if (uSnareAges[kk] < 0.5 && isNew(nn, M_SNARE_N)) {
        let hit = uSnareHits[kk] * mix(0.35, 1.0, uReact);
        let fl = flickOf(nn, ar);
        let rel = p - fl.c;
        let along = dot(rel, fl.dir) / fl.half;
        let across = abs(rel.x * fl.dir.y - rel.y * fl.dir.x - flickBend(nn, along) * fl.half);
        // Heavy where the brush came down, tapering to a point as it lifts,
        // and never quite even.
        let w = max(flickWidth(nn, along) * (0.005 + 0.007 * hit), 1e-5);
        var lay = sqrt(max(1.0 - (across / w) * (across / w), 0.0));
        // Toward its end the brush runs dry and skips across the tooth.
        let thr = mix(-0.2, 0.5, sstep(0.0, 0.85, along));
        lay *= sstep(thr - 0.08, thr + 0.08, paperAt(p).x);
        for (var j = 0; j < 10; j++) {
          let dr = flickDrop(nn, j, fl);
          lay = max(lay, drop(p, dr.xy, dr.z * (0.5 + 0.5 * hit)));
        }
        if (lay > 0.0) {
          h += lay * (1.1 + 0.8 * hit);
          pig += inkOf(SNARE, snareCol(kk)) * lay * (0.8 + 0.8 * hit);
        }
      }
    }

    // ---- HATS: each hat flicks a spatter of droplets along the top ------------
    for (var kk = 0; kk < 4; kk++) {
      let nn = uHatN - f32(kk);
      if (uHatAges[kk] < 0.5 && isNew(nn, M_HAT_N)) {
        let hit = uHatHits[kk] * mix(0.35, 1.0, uReact);
        let t = uTime - uHatAges[kk];
        if (length(p - hatAt(t, ar)) < 0.2) {
          var lay = 0.0;
          for (var j = 0; j < 12; j++) {
            let dr = hatDrop(nn, j, t, ar);
            lay = max(lay, drop(p, dr.xy, dr.z * (0.45 + 0.55 * hit)));
          }
          if (lay > 0.0) {
            h += lay * 1.3;
            pig += inkOf(HATS, hatCol(kk)) * lay * (1.3 + 0.9 * hit);
          }
        }
      }
    }
  }
  return Layers(
    dither16(vec4f(min(pig, vec3f(40.0)), min(h, 8.0)), pix, 0.0),
    dither16(vec4f(min(dep, vec3f(40.0)), min(s, 1.0)), pix, 1.0),
  );
}

// ---- the picture -----------------------------------------------------------------
const LAMP = vec3f(-0.6, 0.65, 3.0); // the desk lamp, above the paper to the upper left
const LAMP_COL = vec3f(1.0, 0.91, 0.79);
const CAM = vec3f(0.0, 0.0, 5.0);
const PAPER_COL = vec3f(0.96, 0.93, 0.87);
const BUMP: f32 = 0.0014; // how deep the tooth of the paper looks
const FILM: f32 = 0.0006; // how high a unit of water stands

// The light a layer of paint sends back from a ground that reflects rg, where
// the paint soaks up k and scatters s (Kubelka and Munk 1931). Thin paint
// only soaks up the light, on its way in and out again; thick paint sends
// back its own color, however thick it is laid, instead of going black.
fn kubelkaMunk(k: vec3f, s: f32, rg: vec3f) -> vec3f {
  let ss = max(s, 1e-4);
  let a = 1.0 + k / ss;
  let b = max(sqrt(a * a - 1.0), vec3f(1e-4));
  let t = tanh(b * ss);
  return (t * (1.0 - rg * a) + rg * b) / (t * (a - rg) + b);
}

fn show(uv: vec2f) -> vec3f {
  let p = aspect(uv);
  let ar = uRes.x / uRes.y;
  let size = vec2f(textureDimensions(tPrev));
  let e = 1.0 / size;
  let pxs = 2.0 / size.y;
  var top = kept(uv);
  var paperL = kept1(uv);
  let pix = vec2i(uv * size);
  if (pix.y <= 1 && pix.x <= M_COUNT) {
    top = vec4f(0.0);
    paperL = vec4f(0.0);
  }
  let film = max(top.a, 0.0);
  let soak = max(paperL.a, 0.0);
  let pp = paperAt(p);

  // The lamp: a pool of warm light, raking across the tooth of the paper.
  let P3 = vec3f(p, 0.0);
  let Lv = LAMP - P3;
  let L = normalize(Lv);
  let V = normalize(CAM - P3);
  let Hv = normalize(L + V);
  let nP = normalize(vec3f(-pp.yz * BUMP, 1.0));
  let light = LAMP_COL * (max(dot(nP, L), 0.0) * LAMP.z * LAMP.z / dot(Lv, Lv) * 0.8 + 0.05);

  // The paper: warm white, a little uneven, with a fiber here and there, and
  // darker where it is wet.
  let mottle = 0.965 + 0.05 * vnoise(p * 2.7 + 3.0) + 0.025 * vnoise(p * 19.0 + 8.0);
  let fib = vnoise(rot(0.7) * p * vec2f(260.0, 21.0)) * vnoise(rot(-0.9) * p * vec2f(230.0, 19.0) + 4.0);
  let damp = max(sstep(0.0, S_CAP, soak), sstep(0.0, 0.1, film));
  let paper = PAPER_COL * mottle * (0.99 + 0.035 * fib) * (1.0 - 0.12 * damp);

  // The paint: what is in the water and what has settled into the paper,
  // the settled pigment a little grainier. Water fills the gaps between
  // the grains, so wet paint scatters less, and looks deeper.
  let grain = vnoise(p * 340.0) * 0.6 + vnoise(p * 150.0 + 7.0) * 0.4;
  let settled = max(paperL.rgb, vec3f(0.0));
  let amountS = max(settled.r, max(settled.g, settled.b));
  let gran = 1.0 + (0.12 * (0.5 - pp.x) + 0.08 * (grain - 0.5)) * sstep(0.0, 0.25, amountS);
  let pig = max(top.rgb, vec3f(0.0)) + settled * gran;
  let scatter = SIGMA * (pig.r + pig.g + pig.b) / (3.0 * INK) * (1.0 - 0.45 * damp);
  var col = kubelkaMunk(0.5 * pig, scatter, paper) * light;

  // Standing water glistens: the lamp in its surface, which follows the
  // paper where the water is thin and lies flat where it pools, and catches
  // the light along the meniscus at its edge and on the beads of drips.
  if (film > 0.02) {
    let wx = kept(uv + vec2f(e.x, 0.0)).a - kept(uv - vec2f(e.x, 0.0)).a;
    let wy = kept(uv - vec2f(0.0, e.y)).a - kept(uv + vec2f(0.0, e.y)).a;
    let slope = FILM * vec2f(wx, wy) / (2.0 * pxs) + BUMP * 0.35 * pp.yz * exp(-film * 1.5);
    let nW = normalize(vec3f(-slope, 1.0));
    let nh = max(dot(nW, Hv), 0.0);
    let spec = exp((nh - 1.0) * 1500.0) * 1.2 + exp((nh - 1.0) * 120.0) * 0.06;
    col += LAMP_COL * spec * sstep(0.02, 0.4, film) * LAMP.z * LAMP.z / dot(Lv, Lv);
  }

  // SNARE: the fresh flick flashes in the lamplight as it lands.
  for (var k = 0; k < 4; k++) {
    let env = snareEnv(k);
    if (env > 0.003) {
      let nn = uSnareN - f32(k);
      let fl = flickOf(nn, ar);
      let rel = p - fl.c;
      let along = dot(rel, fl.dir) / fl.half;
      let across = abs(rel.x * fl.dir.y - rel.y * fl.dir.x - flickBend(nn, along) * fl.half);
      let w = 0.008 * flickWidth(nn, along) + 1e-4;
      var g = exp(-across * across / (w * w));
      for (var j = 0; j < 10; j++) {
        let dr = flickDrop(nn, j, fl);
        let x = length(p - dr.xy) / (dr.z + 0.002);
        g = max(g, exp(-x * x));
      }
      col += LAMP_COL * 2.2 * env * g;
    }
  }
  // HATS: the droplets sparkle as they land.
  for (var k = 0; k < 4; k++) {
    let env = hatEnv(k);
    let t = uTime - uHatAges[k];
    if (env > 0.003 && length(p - hatAt(t, ar)) < 0.2) {
      let nn = uHatN - f32(k);
      var g = 0.0;
      for (var j = 0; j < 12; j++) {
        let dr = hatDrop(nn, j, t, ar);
        let x = length(p - dr.xy) / (dr.z * 0.7 + 0.0015);
        g = max(g, exp(-x * x));
      }
      col += LAMP_COL * 3.0 * env * g;
    }
  }
  return col;
}
