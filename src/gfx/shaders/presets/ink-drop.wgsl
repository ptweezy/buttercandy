// Ink Drop: ink dropped into a tall tank of still water, seen from the side
// through the glass, glowing like fluorescent dye under a black light.
//
// It works as Suminagashi does: each frame moves the one before ("where did
// the dye now at this pixel sit a frame ago") and adds fresh dye, so new dye
// shoves old dye aside, and what hangs in the tank is a record of what was
// played. The water is layered: it slides sideways far more easily than it
// rises or sinks, and whatever is left alone settles, slowly, into thin
// strata.
//
//   voice  what it does                               where               dye
//   -----  -----------------------------------------  ------------------  ---------------
//   KICK   a heavy drop bursts at the pace of         mid-tank, sinking   KICK
//          kickEnv and rolls up into a vortex ring,   toward the floor;
//          the jellyfish: a pair of counter-turning   the biggest thing
//          cores that sink, widen as they slow and    in the tank
//          spread out over the syrup. No ring is
//          even: one core is stronger and tighter,
//          so one arm rolls up most of the drop and
//          the other only its rim, the last of the
//          drop trails off as a stem, and the ring
//          veers. Four kicks drop at one spot and
//          their rings leapfrog: the one behind
//          narrows and speeds through the one
//          ahead, which widens and falls behind.
//   SNARE  a rod slashed through the water: a hot     one long steep      SNARE
//          straight sheet of dye, and the wake        stroke through the
//          behind it curls it at once into a row of   middle
//          hooks (a vortex street).
//   HATS   a fine spray: droplets of every size       just under the      HATS
//          strike the surface, which glints and       surface; the finest
//          ripples out along it, and they sink a      thing in the tank
//          little way as teardrops, the fattest as
//          tiny rings, and soon dissolve.
//   BASS   syrup pooling on the floor, as deep as     the floor; the      BASS
//          the bass line is strong, with slow waves   lowest mass
//          along its top. The water above rides on
//          it, and a ring that reaches it spreads.
//   TUNE   a pipette at the pitch's height, gliding.  the middle, at the  TUNE
//          Its thread spreads sideways along its      height of the pitch
//          layer, so a melody leaves a stair of
//          layers. Every note swells it.
//
// Dye lands hot, in its voice's color, cools in a moment to its body, and
// fades slowly to a stain. Nothing is dyed, and nothing moved, by a voice
// that is not playing.
//
//   chord    shows in the drop: it bursts in six bands, each standing for two
//            neighboring pitch classes and as bright as their notes
//            (chroma), and the ring rolls the bands up into its arms. With no
//            tune sounding the bands are all alike.
//   scenery  the still water never stops: its layers slide past one another,
//            slow internal waves run along them, and old dye is drawn into
//            strata. Rings and curls stir only the water near them, so what
//            is left alone settles into thin sheets. A full mix (uEnergy)
//            fades dye quickly so the tank never silts up, but a faint stain
//            lingers, and settles.
//   silence  the tank works on alone, slowly, on its own clock: drops,
//            strokes and sprays in the palette's own colors (pal), which
//            follow the idle harmony, and a thread that wanders with the idle
//            tune. No syrup.
//   uReact   how hard the dye is thrown. The envelopes already follow it;
//            here it also sets how big the drops are, how hot dye lands, and
//            the pace of the water and of the fade (as in Suminagashi).
//
// The first 49 pixels of the top row are memory, kept far too dim to see,
// above the surface where nothing is drawn: where the syrup and the pipette's
// tip stood a frame ago (as in Suminagashi), and then six pixels for each of
// eight rings. The rings move each other (that is how they leapfrog), and
// nothing that works out a ring from its age alone can know where the others
// have pushed it.

const SURF: f32 = 0.86; // the height of the water's surface
const IDLE_P: f32 = 3.1; // seconds between drops when nothing is playing
const IDLE_Q: f32 = 4.9; // and between strokes of the rod
const IDLE_H: f32 = 1.7; // and between sprays
const TIDE: f32 = 0.5; // how deep a full bass line pools the syrup
const TIDE_TOP: f32 = 0.3; // the height above which the syrup lifts nothing
const GLIDE: f32 = 5.0; // how fast the pipette follows the pitch, per second
const PLUNGE: f32 = 0.18; // how far an ordinary ring sinks under the kick's push
const DRIFT: f32 = 0.40; // and how much further it drifts down after it
const SINK: f32 = 2.0; // seconds over which that drift dies away
const LIFE: f32 = 3.4; // seconds a ring turns at all
const CORE: f32 = 0.5; // the radius of a ring's cores, as a share of its half-width
const RANGE: f32 = 5.0; // how far a ring stirs the water, in half-widths
const BURST: f32 = 2.0; // the radius of a burst drop, as a share of its ring's
const BANDS: f32 = 6.0; // bands of dye in a drop
const LAYER: f32 = 0.15; // the spacing of the strata
const STRAT: f32 = 0.25; // how fast dye is drawn into them, per second
const SPRAY: i32 = 12; // droplets in a spray
const SP: f32 = 0.19; // spacing of the curls behind the rod
const OFF: f32 = 0.03; // how far either side of the sheet they sit
const RC_S: f32 = 0.034; // and their cores
const REACH_S: f32 = 0.15; // and how far each stirs the water
const LEN: f32 = 0.85; // half the length of a stroke

// The shapes of the shared envelopes (see hitEnv, kickEnv and snareEnv in
// the header): seconds in at full reactivity, and seconds out.
const KICK_IN: f32 = 0.06;
const KICK_OUT: f32 = 0.20;
const SNARE_IN: f32 = 0.012;
const SNARE_OUT: f32 = 0.055;

// Reactivity (uReact). What is left of each thing at uReact = 0.
const BATH0: f32 = 0.45; // the pace of the water and of the fade
const BIG0: f32 = 0.40; // how much bigger a kick after a long gap drops
const HAT0: f32 = 0.60; // the size of the spray's droplets
const HOT0: f32 = 0.65; // how hot fresh dye lands
const TIDE0: f32 = 0.50; // how deep the syrup pools

// Memory holds whole numbers from 0 to 1023, each as a value between MEM and
// twice MEM: far too dim to see, and exactly what a 16-bit float can hold.
const MEM: f32 = 0.00048828125;
// The rings: how many are kept, and in how many pixels each.
const SLOTS: i32 = 8;
const SLOT_PX: i32 = 6;
// Kept positions lie within ±POS, velocities within ±VEL.
const POS: vec2f = vec2f(4.0, 2.0);
const VEL: f32 = 2.0;

// ---- helpers ------------------------------------------------------------

// Value noise with its analytic gradient (as in Suminagashi).
fn noised(p: vec2f) -> vec3f {
  let i = floor(p);
  let f = fract(p);
  let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  let du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
  let a = hash21(i);
  let b = hash21(i + vec2f(1.0, 0.0));
  let c = hash21(i + vec2f(0.0, 1.0));
  let d = hash21(i + vec2f(1.0, 1.0));
  let k1 = b - a;
  let k2 = c - a;
  let k4 = a - b - c + d;
  return vec3f(a + k1 * u.x + k2 * u.y + k4 * u.x * u.y, du.x * (k1 + k4 * u.y), du.y * (k2 + k4 * u.x));
}

// How much of its push a hit has delivered by `age`, 0..1: the running total
// of the header's envelope (as in Suminagashi).
fn pushed(age: f32, attack: f32, release: f32) -> f32 {
  let rise = attack * (1.0 + 2.5 * (1.0 - uReact));
  let t = max(age, 0.0);
  let x = min(t / rise, 1.0);
  let sum = rise * x * x * x * (1.0 - 0.5 * x) + release * (1.0 - exp(-max(t - rise, 0.0) / release));
  return sum / (0.5 * rise + release);
}

// Its rate, per second: the envelope itself, at full height.
fn pushRate(age: f32, attack: f32, release: f32) -> f32 {
  let rise = attack * (1.0 + 2.5 * (1.0 - uReact));
  let t = max(age, 0.0);
  return sstep(0.0, rise, t) * exp(-max(t - rise, 0.0) / release) / (0.5 * rise + release) * step(0.0, age);
}

// Where a vortex at the origin had the point now at offset d, over a step in
// which it carried circulation g (counter-clockwise for g > 0): turned back
// by the angle it was turned through. Exact for one vortex, so a fast core
// never tears the picture in a frame.
fn unswirl(d: vec2f, g: f32, rc: f32) -> vec2f {
  let r2 = dot(d, d) + 1e-10;
  return rot(g / (TAU * r2) * (1.0 - exp(-r2 / (rc * rc)))) * d;
}

// The velocity a vortex of circulation g and core rc gives a point at offset d.
fn induced(d: vec2f, g: f32, rc: f32) -> vec2f {
  let r2 = dot(d, d) + 1e-10;
  return g / (TAU * r2) * (1.0 - exp(-r2 / (rc * rc))) * vec2f(-d.y, d.x);
}

// The syrup lifts the water below TIDE_TOP (as Suminagashi's tide does):
// tideUp takes a height on the resting tank to where the syrup shows it, and
// tideDown is its exact inverse.
fn tideUp(y: f32, s: f32) -> f32 {
  if (y >= TIDE_TOP) {
    return y;
  }
  if (y <= -1.0) {
    return y + s;
  }
  let u = (TIDE_TOP - y) / (TIDE_TOP + 1.0);
  return y + s * u * u;
}

fn tideDown(y: f32, s: f32) -> f32 {
  if (y >= TIDE_TOP) {
    return y;
  }
  if (y <= s - 1.0) {
    return y - s;
  }
  let d = TIDE_TOP + 1.0;
  let g = TIDE_TOP - y;
  return TIDE_TOP - d * 2.0 * g / (d + sqrt(max(d * d - 4.0 * s * g, 0.0)));
}

// The syrup's top at x, as a share of its depth: slow waves running along it.
fn crest(x: f32, t: f32) -> f32 {
  return 1.0 + 0.10 * sin(x * 1.9 - t * 0.31) + 0.05 * sin(x * 4.3 + t * 0.47 + 1.1);
}

// Catmull-Rom sample of the previous frame, clamped (as in Suminagashi).
fn prevSharp(uv: vec2f) -> vec3f {
  let sp = uv * uRes;
  let tc = floor(sp - 0.5) + 0.5;
  let f = sp - tc;
  let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
  let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
  let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
  let w3 = f * f * (-0.5 + 0.5 * f);
  let w12 = w1 + w2;
  let t0 = (tc - 1.0) / uRes;
  let t3 = (tc + 2.0) / uRes;
  let t12 = (tc + w2 / w12) / uRes;
  var c = prev(vec2f(t0.x, t0.y)) * (w0.x * w0.y);
  c += prev(vec2f(t12.x, t0.y)) * (w12.x * w0.y);
  c += prev(vec2f(t3.x, t0.y)) * (w3.x * w0.y);
  c += prev(vec2f(t0.x, t12.y)) * (w0.x * w12.y);
  c += prev(vec2f(t12.x, t12.y)) * (w12.x * w12.y);
  c += prev(vec2f(t3.x, t12.y)) * (w3.x * w12.y);
  c += prev(vec2f(t0.x, t3.y)) * (w0.x * w3.y);
  c += prev(vec2f(t12.x, t3.y)) * (w12.x * w3.y);
  c += prev(vec2f(t3.x, t3.y)) * (w3.x * w3.y);
  let b = vec2i(tc);
  let top = vec2i(textureDimensions(tPrev)) - vec2i(1, 1);
  let a00 = textureLoad(tPrev, clamp(b, vec2i(0, 0), top), 0).rgb;
  let a10 = textureLoad(tPrev, clamp(b + vec2i(1, 0), vec2i(0, 0), top), 0).rgb;
  let a01 = textureLoad(tPrev, clamp(b + vec2i(0, 1), vec2i(0, 0), top), 0).rgb;
  let a11 = textureLoad(tPrev, clamp(b + vec2i(1, 1), vec2i(0, 0), top), 0).rgb;
  return clamp(c, min(min(a00, a10), min(a01, a11)), max(max(a00, a10), max(a01, a11)));
}

// How far across the tank the pipette's tip is at time t.
fn tipX(t: f32, ar: f32) -> f32 {
  return ar * 0.55 * sin(t * 0.21 + 0.6);
}

// ---- the still water ------------------------------------------------------

// The level coordinate of the strata: whole numbers are the levels dye is
// drawn to. They lie closer together low down, where the water is densest,
// and slow internal waves run along them.
fn strata(p: vec2f) -> vec2f {
  let t = uTime;
  let w = 0.035 * sin(p.x * 1.7 - t * 0.13 + p.y * 2.0) + 0.018 * sin(p.x * 3.9 + t * 0.09 - p.y * 3.0);
  let y = p.y + w;
  let l = y / LAYER - 1.2 * y * y + 0.3 * sin(y * 4.1 + 0.7);
  let dl = 1.0 / LAYER - 2.4 * y + 1.23 * cos(y * 4.1 + 0.7);
  return vec2f(l, dl);
}

// The still water: layers sliding past one another, slow eddies squashed
// flat, the pull into strata, and the dye settling onto the syrup.
fn still(p: vec2f, pace: f32, floorY: f32) -> vec2f {
  let t = uTime;
  var v = vec2f(0.009 * (sin(p.y * 2.3 + 0.3 + t * 0.05) + 0.6 * sin(p.y * 5.1 + 2.0 - t * 0.07) + 0.3 * sin(p.y * 9.7 - 1.0 + t * 0.03)), 0.0);
  // The curl of a noise potential stretched across: layered water turns
  // sideways far more easily than up or down.
  let n = noised(vec2f(p.x * 0.7 + t * 0.013, p.y * 2.0 - t * 0.009) + vec2f(13.1, 7.7));
  v += 0.008 * vec2f(2.0 * n.z, -0.7 * n.y);
  // Toward the nearest level of the strata, and each layer sliding a little
  // against the next, so what settles is drawn out into thin sheets.
  let s = strata(p);
  v.y -= STRAT * sin(TAU * s.x) / (TAU * max(s.y, 1.0));
  v.x += 0.006 * sin(PI * s.x + 0.4 * sin(t * 0.07 + s.x));
  // The dye settles, slowly.
  v.y -= 0.007 * sstep(floorY, floorY + 0.2, p.y);
  // Nothing crosses the surface.
  v.y *= 1.0 - sstep(SURF - 0.1, SURF, p.y);
  return v * pace;
}

// ---- the rings --------------------------------------------------------------

// A kick's vortex ring: two cores, the right-hand one (looking the way it
// travels) turning counter-clockwise, so that the water between them, and the
// pair, runs forward.
struct Ring {
  id: f32, // the kick's number, modulo 1024
  s: f32, // its size: the square root of how hard and how heavy; 0 for none
  heavy: f32, // how much longer its push takes than an ordinary kick's
  fit: f32, // how much of its sink fits above the syrup
  age: f32, // seconds since the kick, at the start of this frame
  p1: vec2f, // the counter-clockwise core, and its velocity
  v1: vec2f,
  p2: vec2f, // the clockwise core
  v2: vec2f,
}

// A ring's state at an age: its half-width as it would be alone, how fast
// that grows (the slow part; the burst pushes its cores apart itself), and
// the circulation that carries it at its pace.
struct Turn {
  a: f32,
  da: f32,
  g: f32,
}

// A ring's half-width as it starts.
fn ringA0(s: f32) -> f32 {
  return 0.03 + 0.045 * s;
}

fn turn(r: Ring, age: f32) -> Turn {
  let a0 = ringA0(r.s);
  let P = pushed(age / r.heavy, KICK_IN, KICK_OUT);
  let dP = pushRate(age / r.heavy, KICK_IN, KICK_OUT) / r.heavy;
  // It starts to turn once its burst has reached its cores, so that they
  // roll up dye and not the clear water they stood in.
  let w = clamp((P - 0.3) / 0.5, 0.0, 1.0);
  let W = w * w * (3.0 - 2.0 * w);
  let dW = 6.0 * w * (1.0 - w) / 0.5 * dP;
  let e = exp(-max(age, 0.0) / SINK);
  let a = a0 * (1.0 + 0.6 * W + 0.5 * (1.0 - e));
  let da = a0 * (0.6 * dW + 0.5 / SINK * e);
  // A sink at the push of kickEnv, and a slower one after it that dies away.
  let speed = r.fit * r.s * (PLUNGE * dW + DRIFT / SINK * e * W);
  let fade = (1.0 - sstep(LIFE - 1.0, LIFE, age)) * step(0.0, age) * step(0.001, r.s);
  return Turn(a, da, 4.0 * PI * a * speed * fade);
}

// How much stronger the counter-clockwise core is than the other (and the
// other weaker): no ring is quite even, so it veers, and no two arms match.
fn lopOf(id: f32) -> f32 {
  return (0.12 + 0.1 * hash21(vec2f(id, 17.0))) * select(-1.0, 1.0, hash21(vec2f(id, 19.0)) > 0.5);
}

// The way a ring starts to sink: no drop falls quite straight. An uneven
// ring veers toward its stronger core, so it sets off leaning the other way.
fn wayOf(id: f32) -> vec2f {
  let tilt = (hash21(vec2f(id, 13.0)) - 0.5) * 0.4 - 1.5 * lopOf(id);
  return vec2f(sin(tilt), -cos(tilt));
}

// The radius of each core, as a share of CORE times the ring's half-width:
// the stronger is tighter, so one arm winds up tight and the other loose.
fn coreSizes(lop: f32) -> vec2f {
  let k = 0.35 * sign(lop);
  return vec2f(1.0 - k, 1.0 + k);
}

// Where kick n bursts. Four burst at one spot, so their rings make a train.
fn dropAt(n: f32, ar: f32) -> vec2f {
  let st = floor(n / 4.0);
  let hh = fract(vec2f(0.31, 0.57) + st * vec2f(0.7549, 0.5698));
  return vec2f((hh.x - 0.5) * ar * 1.2 + 0.03 * (hash21(vec2f(n, 7.0)) - 0.5), 0.05 + 0.3 * hh.y);
}

// The middle of a ring's burst, `tau` seconds into the frame: behind its
// cores and off to the side of the stronger, so that one arm rolls up most of
// the drop, the other only its rim, and the last of it trails off as a stem.
fn burstOf(r: Ring, tau: f32) -> vec2f {
  let c1 = r.p1 + r.v1 * tau;
  let c2 = r.p2 + r.v2 * tau;
  let mid = 0.5 * (c1 + c2);
  // Half the line between the cores, and the way the ring travels, as long.
  let side = c1 - mid;
  let way = vec2f(side.y, -side.x);
  return mid + side * 0.45 * sign(lopOf(r.id)) - way;
}

// How much of its drop a ring's burst lays in the frame that ends at `age`.
fn burstArea(r: Ring, age: f32, dt: f32) -> f32 {
  let a0 = ringA0(r.s);
  let R2 = BURST * BURST * a0 * a0;
  return R2 * (pushed(age / r.heavy, KICK_IN, KICK_OUT) - pushed((age - dt) / r.heavy, KICK_IN, KICK_OUT));
}

// How much a ring at `h` above the syrup feels it (as a wall that spreads
// it), for a ring of half-width a.
fn wallW(h: f32, a: f32) -> f32 {
  return 1.0 - sstep(3.0 * a, 7.0 * a, h);
}

fn memLoad(x: i32) -> vec3f {
  return round((textureLoad(tPrev, vec2i(x, 0), 0).rgb / MEM - 1.0) * 1024.0);
}

fn memOk(m: vec3f) -> bool {
  return min(m.r, min(m.g, m.b)) >= 0.0 && max(m.r, max(m.g, m.b)) <= 1023.0;
}

// A number 0..1 kept in two of memory's digits, and back.
fn wideIn(hi: f32, lo: f32) -> f32 {
  return (hi * 1024.0 + lo) / 1048575.0;
}

fn wideOut(x: f32) -> vec2f {
  let n = round(clamp(x, 0.0, 1.0) * 1048575.0);
  let hi = floor(n / 1024.0);
  return vec2f(hi, n - hi * 1024.0);
}

fn velIn(n: f32) -> f32 {
  return (n - 511.0) / 511.0 * VEL;
}

fn velOut(v: f32) -> f32 {
  return clamp(round(v / VEL * 511.0), -511.0, 511.0) + 511.0;
}

fn loadRing(s: i32) -> Ring {
  var f: array<f32, 18>;
  var ok = true;
  for (var i = 0; i < SLOT_PX; i++) {
    let m = memLoad(1 + s * SLOT_PX + i);
    ok = ok && memOk(m);
    f[i * 3] = m.r;
    f[i * 3 + 1] = m.g;
    f[i * 3 + 2] = m.b;
  }
  var r: Ring;
  if (!ok) {
    // Nothing kept here (the first frame, or a new size): no ring.
    r.id = -1.0;
    r.s = 0.0;
    r.heavy = 1.0;
    r.fit = 0.0;
    r.age = 16.0;
    return r;
  }
  r.id = f[0];
  r.s = f[1] / 1023.0 * 2.0;
  r.age = wideIn(f[2], f[3]) * 16.0;
  r.p1 = (vec2f(wideIn(f[4], f[5]), wideIn(f[6], f[7])) * 2.0 - 1.0) * POS;
  r.v1 = vec2f(velIn(f[8]), velIn(f[9]));
  r.p2 = (vec2f(wideIn(f[10], f[11]), wideIn(f[12], f[13])) * 2.0 - 1.0) * POS;
  r.v2 = vec2f(velIn(f[14]), velIn(f[15]));
  r.heavy = 1.0 + f[16] / 1023.0;
  r.fit = f[17] / 1023.0;
  return r;
}

// Whether a slot holds no ring, or one that has turned its last, as far as the
// first of its pixels tells.
fn spent(head: vec3f) -> bool {
  return !memOk(head) || head.g <= 0.0 || wideIn(head.b, 0.0) * 16.0 > LIFE + 0.01;
}

// Pixel i of slot s's memory.
fn ringPixel(r: Ring, i: i32) -> vec3f {
  var f: array<f32, 18>;
  let age = wideOut(r.age / 16.0);
  let p1 = r.p1 / POS * 0.5 + 0.5;
  let p2 = r.p2 / POS * 0.5 + 0.5;
  let x1 = wideOut(p1.x);
  let y1 = wideOut(p1.y);
  let x2 = wideOut(p2.x);
  let y2 = wideOut(p2.y);
  f[0] = r.id;
  f[1] = round(clamp(r.s / 2.0, 0.0, 1.0) * 1023.0);
  f[2] = age.x;
  f[3] = age.y;
  f[4] = x1.x;
  f[5] = x1.y;
  f[6] = y1.x;
  f[7] = y1.y;
  f[8] = velOut(r.v1.x);
  f[9] = velOut(r.v1.y);
  f[10] = x2.x;
  f[11] = x2.y;
  f[12] = y2.x;
  f[13] = y2.y;
  f[14] = velOut(r.v2.x);
  f[15] = velOut(r.v2.y);
  f[16] = round(clamp(r.heavy - 1.0, 0.0, 1.0) * 1023.0);
  f[17] = round(clamp(r.fit, 0.0, 1.0) * 1023.0);
  return MEM * (1.0 + vec3f(f[i * 3], f[i * 3 + 1], f[i * 3 + 2]) / 1024.0);
}

// A kick's ring as it starts, `age` seconds after the kick (which may be
// less than nothing: a kick heard during this frame).
fn birth(n: f32, age: f32, size: f32, gain: f32, floorY: f32, ar: f32) -> Ring {
  var r: Ring;
  r.id = fmod(n, 1024.0);
  r.s = sqrt(gain * size);
  r.heavy = sqrt(gain);
  r.age = age;
  let c0 = dropAt(n, ar);
  // It sinks no deeper than a little above the syrup.
  let room = max(c0.y - (floorY + 0.25), 0.04);
  r.fit = min(room / ((PLUNGE + DRIFT) * r.s), 1.0);
  let way = wayOf(r.id);
  let side = vec2f(-way.y, way.x);
  let a0 = ringA0(r.s);
  r.p1 = c0 + side * a0;
  r.p2 = c0 - side * a0;
  r.v1 = vec2f(0.0);
  r.v2 = vec2f(0.0);
  return r;
}

// A kick, or the tank's own drop while nothing is playing: seconds since it,
// its number, how hard it was and how heavy (a kick after a long gap drops
// much bigger, and slower).
struct Kick {
  a: f32,
  n: f32,
  size: f32,
  gain: f32,
}

var<private> kicks: array<Kick, 5>;
// Whether any of them may start a ring this frame.
var<private> born: bool;

fn starts(e: Kick, dt: f32) -> bool {
  return !(e.a - dt > 0.1 || e.size < 0.01 || e.n < 0.0);
}

fn kickAt(k: i32, reach: f32) -> Kick {
  var e = Kick(10.0, 0.0, 0.0, 1.0);
  if (k < 4) {
    e.a = G.kick_ages[k];
    e.n = uKickN - f32(k);
    e.size = G.kick_hits[k] * reach;
    if (k < 3) {
      e.gain = 1.0 + 2.2 * mix(BIG0, 1.0, uReact) * sstep(0.7, 3.0, G.kick_ages[k + 1] - e.a);
    }
  } else {
    e.n = floor(uTime / IDLE_P);
    e.a = uTime - e.n * IDLE_P;
    e.n += 1000.0;
    e.size = 1.2 * uIdle * reach;
  }
  return e;
}

// The ring in slot s at the start of this frame: as the memory kept it, or,
// for a kick just heard that has no ring yet, a new one in the slot its
// number names. (A kick heard long before the memory was kept, as when the
// preset starts, gets none: half a burst would roll up into a stunted ring.)
fn slotRing(s: i32, floorY: f32, ar: f32, dt: f32) -> Ring {
  var r = loadRing(s);
  if (!born) {
    return r;
  }
  for (var k = 0; k < 5; k++) {
    let e = kicks[k];
    if (!starts(e, dt) || i32(fmod(e.n, f32(SLOTS))) != s) {
      continue;
    }
    if (r.s > 0.0 && r.id == fmod(e.n, 1024.0)) {
      continue;
    }
    r = birth(e.n, e.a - dt, e.size, e.gain, floorY, ar);
  }
  return r;
}

// The velocities of the two cores of the ring in slot s, standing at a and
// b, `tau` seconds into the frame: each core carries the other round, and so
// do the other rings' cores (where they are heading this frame), the syrup
// turns them aside as a wall would, they drift apart as the ring slows, and
// the still water carries them as it carries the dye. A ring stirs only the
// water near it (within RANGE of its half-width): layered water damps the
// rest, and what is left alone settles.
struct Pair {
  a: vec2f,
  b: vec2f,
}

fn pairVel(rings: ptr<function, array<Ring, SLOTS>>, s: i32, a: vec2f, b: vec2f, tau: f32, floorY: f32, pace: f32) -> Pair {
  var ua = vec2f(0.0);
  var ub = vec2f(0.0);
  var da = 0.0;
  for (var o = 0; o < SLOTS; o++) {
    let r = (*rings)[o];
    let T = turn(r, r.age + tau);
    if (abs(T.g) < 1e-9) {
      continue;
    }
    let lop = lopOf(r.id);
    let g1 = T.g * (1.0 + lop);
    let g2 = -T.g * (1.0 - lop);
    let rc = CORE * T.a * coreSizes(lop);
    var c1 = r.p1 + r.v1 * tau;
    var c2 = r.p2 + r.v2 * tau;
    if (o == s) {
      c1 = a;
      c2 = b;
      da = T.da;
    }
    let k = 1.0 / (RANGE * RANGE * T.a * T.a);
    let mid = 0.5 * (c1 + c2);
    let wa = exp(-dot(a - mid, a - mid) * k);
    let wb = exp(-dot(b - mid, b - mid) * k);
    if (o == s) {
      ua += induced(a - c2, g2, rc.y) * wa;
      ub += induced(b - c1, g1, rc.x) * wb;
    } else {
      ua += (induced(a - c1, g1, rc.x) + induced(a - c2, g2, rc.y)) * wa;
      ub += (induced(b - c1, g1, rc.x) + induced(b - c2, g2, rc.y)) * wb;
    }
    let w = wallW(mid.y - floorY, T.a);
    if (w > 0.0) {
      let i1 = vec2f(c1.x, 2.0 * floorY - c1.y);
      let i2 = vec2f(c2.x, 2.0 * floorY - c2.y);
      let im = 0.5 * (i1 + i2);
      let wia = w * exp(-dot(a - im, a - im) * k);
      let wib = w * exp(-dot(b - im, b - im) * k);
      ua += (induced(a - i1, -g1, rc.x) + induced(a - i2, -g2, rc.y)) * wia;
      ub += (induced(b - i1, -g1, rc.x) + induced(b - i2, -g2, rc.y)) * wib;
    }
  }
  let out = normalize(a - b + vec2f(1e-7, 0.0));
  ua += out * da + still(a, pace, floorY);
  ub -= out * da;
  ub += still(b, pace, floorY);
  return Pair(ua, ub);
}

// ---- the spray ----------------------------------------------------------------

// A hat's spray: the middle of where it strikes, and how far either side.
fn sprayAt(n: f32, ar: f32) -> vec2f {
  let hc = hash22(vec2f(n, 91.0));
  return vec2f((hc.x - 0.5) * ar * 1.7, 0.25 + 0.2 * hc.y);
}

// Where droplet i of spray n strikes the surface, how big it is (as a share
// of the biggest), and how deep it lands.
fn dropletAt(n: f32, i: i32, sp: vec2f) -> vec3f {
  let hi = hash22(vec2f(n, f32(i) + 0.5));
  let hj = hash22(vec2f(n, f32(i) + 40.5));
  return vec3f(sp.x + (hi.x * 2.0 - 1.0) * sp.y, hj.x * hj.x, hi.y * hi.y);
}

// ---- the picture ------------------------------------------------------------

// The syrup: a dense glow, brightest along its top where the light catches
// the interface.
fn syrup(p: vec2f, top: f32, body: f32, hot: f32) -> vec3f {
  let depth = max(top - p.y, 0.0);
  let col = bassCol();
  let sch = vnoise(vec2f(p.x * 1.6 - uTime * 0.03, depth * 14.0 + 0.6 * sin(p.x * 2.0 + uTime * 0.2)));
  let layers = 0.5 + 0.5 * sin(depth * 70.0 + 5.0 * sch);
  var c = col * body * (0.7 + 0.5 * sch + 0.2 * layers) * mix(1.0, 0.55, sstep(0.0, 0.45, depth));
  c += col * hot * (1.4 * exp(-depth / 0.006) + 0.45 * exp(-depth / 0.06));
  return c;
}

// Memory pixel mx (from 1): its share of its slot's ring, a frame on. (The
// rings are kept in here and not for the whole shader, where every pixel
// of the picture would have to make room for them.)
fn ringMemory(mx: i32, floorNow: f32, ar: f32, dt: f32, tide: f32, tideWas: f32, bath: f32) -> vec3f {
  // Each works its own ring on through this frame. The syrup lifts it as
  // it lifts the water, then its cores turn (in steps short enough for the
  // fastest pair), then the drops that burst this frame push it aside.
  var rings: array<Ring, SLOTS>;
  for (var o = 0; o < SLOTS; o++) {
    rings[o] = slotRing(o, floorNow, ar, dt);
  }
  let s = (mx - 1) / SLOT_PX;
  var r = rings[s];
  if (r.s > 0.0 && r.age < LIFE) {
    var a = r.p1;
    var b = r.p2;
    a.y = tideUp(tideDown(a.y, tideWas * crest(a.x, uTime - dt)), tide * crest(a.x, uTime));
    b.y = tideUp(tideDown(b.y, tideWas * crest(b.x, uTime - dt)), tide * crest(b.x, uTime));
    let subs = clamp(ceil(dt * 120.0 - 0.01), 1.0, 8.0);
    let h = dt / subs;
    for (var i = 0.0; i < subs; i += 1.0) {
      let k1 = pairVel(&rings, s, a, b, i * h, floorNow, bath);
      let k2 = pairVel(&rings, s, a + k1.a * 0.5 * h, b + k1.b * 0.5 * h, (i + 0.5) * h, floorNow, bath);
      a += k2.a * h;
      b += k2.b * h;
    }
    for (var o = 0; o < SLOTS; o++) {
      // (Not by its own: its cores stay inside the drop, to roll it up.)
      let other = rings[o];
      if (o == s || other.s <= 0.0 || other.age + dt > 2.0 * other.heavy) {
        continue;
      }
      let dA = burstArea(other, other.age + dt, dt);
      if (dA <= 0.0) {
        continue;
      }
      let c = burstOf(other, dt);
      let d1 = a - c;
      let d2 = b - c;
      a = c + d1 * sqrt((dot(d1, d1) + dA) / (dot(d1, d1) + 1e-10));
      b = c + d2 * sqrt((dot(d2, d2) + dA) / (dot(d2, d2) + 1e-10));
    }
    let v = pairVel(&rings, s, a, b, dt, floorNow, bath);
    r.age = max(r.age + dt, 0.0);
    r.p1 = clamp(a, -POS, POS);
    r.p2 = clamp(b, -POS, POS);
    r.v1 = v.a;
    r.v2 = v.b;
  }
  return ringPixel(r, (mx - 1) - s * SLOT_PX);
}

fn scene(uv: vec2f) -> vec3f {
  let p = aspect(uv);
  let ar = uRes.x / uRes.y;
  let px = 2.0 / uRes.y;
  let dt = uDt;
  let hue = uHarmony * 3.0;
  // Reactivity. At full reactivity these are all 1.
  let bath = mix(BATH0, 1.0, uReact);
  let hot = mix(HOT0, 1.0, uReact);
  // The height of a full hit's envelope (as in the header's hitEnv).
  let reach = mix(0.35, 1.0, uReact);

  // ---- memory -----------------------------------------------------------
  // Last frame's syrup, and the height of the pipette's tip (two digits).
  let mem = memLoad(0);
  let known = memOk(mem);

  // The pipette's tip: across the tank on its own slow clock, as high as the
  // tune, gliding there.
  let penGoal = clamp(-0.38 + uPitch + 0.02 * sin(uTime * 1.1), -0.6, 0.72);
  var penWas = penGoal;
  if (known) {
    penWas = (mem.g * 1024.0 + mem.b) / 1048575.0 * 2.0 - 1.0;
  }
  let penN = round(clamp(mix(penGoal, penWas, exp(-dt * GLIDE)) * 0.5 + 0.5, 0.0, 1.0) * 1048575.0);
  let pen = vec2f(tipX(uTime, ar), penN / 1048575.0 * 2.0 - 1.0);
  let down = sstep(0.12, 0.3, uTune);

  // The syrup follows the bass line, slowly (it is thick).
  let bassLine = uBassLine * uBassLine * (1.0 - uIdle);
  let goalN = mix(TIDE0, 1.0, uReact) * bassLine * 1023.0;
  var wasN = goalN;
  if (known) {
    wasN = mem.r;
  }
  let gapN = goalN - wasN;
  let stepN = max(abs(gapN) * (1.0 - exp(-dt * select(1.2, 2.5, gapN > 0.0))), min(abs(gapN), 1.0));
  let tideN = round(clamp(wasN + sign(gapN) * stepN, 0.0, 1023.0));
  let tide = tideN / 1023.0 * TIDE;
  let tideWas = wasN / 1023.0 * TIDE;
  let floorNow = -1.0 + tide * 1.15;

  // ---- the kicks --------------------------------------------------------
  born = false;
  for (var k = 0; k < 5; k++) {
    kicks[k] = kickAt(k, reach);
    born = born || starts(kicks[k], dt);
  }

  // ---- the memory pixels --------------------------------------------------
  let mx = i32(floor(uv.x * uRes.x));
  if (uv.y * uRes.y < 1.0 && mx < 1 + SLOTS * SLOT_PX) {
    if (mx == 0) {
      let hi = floor(penN / 1024.0);
      return MEM * (1.0 + vec3f(tideN, hi, penN - hi * 1024.0) / 1024.0);
    }
    return ringMemory(mx, floorNow, ar, dt, tide, tideWas, bath);
  }

  // ---- above the surface: its underside, a mirror -----------------------
  if (p.y >= SURF) {
    let up = p.y - SURF;
    let ripple = 0.006 * sin(p.x * 21.0 + uTime * 1.7) + 0.004 * sin(p.x * 47.0 - uTime * 2.3);
    var c = prev(unaspect(vec2f(p.x + ripple, SURF - up * 1.6 - 2.0 * px))) * 0.12 * exp(-up / 0.025);
    c += pal(hue + 0.55) * 0.06 * exp(-up / (1.5 * px));
    // Where a droplet strikes, the surface glints, and the glint runs out
    // both ways along it as a ripple.
    let line = exp(-up / (1.5 * px));
    for (var k = 0; k < 4; k++) {
      let a = G.hat_ages[k];
      if (a > 0.4 || line < 0.01) {
        continue;
      }
      let n = uHatN - f32(k);
      let sp = sprayAt(n, ar);
      if (abs(p.x - sp.x) > sp.y + 0.12) {
        continue;
      }
      let glow = hatCol(k) * 2.2 * exp(-a / 0.12) * sstep(0.0, 0.02, a) * mix(0.55, 1.0, G.hat_hits[k]);
      for (var i = 0; i < 4; i++) {
        let d = dropletAt(n, i, sp);
        let gx = (abs(p.x - d.x) - 0.3 * a) / (0.003 + 0.004 * d.y);
        c += glow * exp(-gx * gx) * line;
      }
    }
    return c;
  }

  // ---- the syrup ----------------------------------------------------------
  let topNow = -1.0 + tide * crest(p.x, uTime);
  let inSyrup = clamp((topNow - p.y) / px + 0.5, 0.0, 1.0) * step(1e-4, tide);
  var syr = vec3f(0.0);
  if (inSyrup > 0.0) {
    syr = syrup(p, topNow, 0.32 + 0.3 * bassLine, hot);
  }
  if (inSyrup >= 1.0) {
    return syr;
  }

  // ---- the dye ------------------------------------------------------------
  // q walks backward through this frame to where the dye now at p sat a
  // frame ago; `fresh` and `keep` composite the dye born this frame.
  var q = p;
  var fresh = vec3f(0.0);
  var keep = 1.0;

  // ---- KICK: the drops burst and the rings turn ---------------------------
  // Ring by ring. A drop bursts area for area, at the pace of kickEnv: the
  // newest dye is in the middle, and all the tank had there is shoved
  // outward (as Suminagashi's drops are). Its burst rides with its ring, which
  // rolls it up, turning in steps through the frame: a core turns fast.
  {
    let subs = clamp(ceil(dt * 120.0 - 0.01), 1.0, 8.0);
    let h = dt / subs;
    for (var s = 0; s < SLOTS; s++) {
      // (Most slots are empty or spent, which the first of a ring's pixels
      // tells without the rest.)
      if (!born && spent(memLoad(1 + s * SLOT_PX))) {
        continue;
      }
      let r = slotRing(s, floorNow, ar, dt);
      if (r.s <= 0.0 || r.age >= LIFE) {
        continue;
      }
      let dA = select(0.0, burstArea(r, r.age + dt, dt), r.age + dt < 2.0 * r.heavy);
      if (dA > 0.0) {
        let a0 = ringA0(r.s);
        let R2 = BURST * BURST * a0 * a0;
        let A = R2 * pushed((r.age + dt) / r.heavy, KICK_IN, KICK_OUT);
        let c = burstOf(r, dt);
        let d = q - c;
        let r2 = dot(d, d);
        let rho = sqrt(r2);
        let m = clamp((sqrt(dA) - rho) / px + 0.5, 0.0, 1.0);
        if (m > 0.0) {
          // The drop's own coordinate: 0 for the first dye out (the rim), 1
          // for the last (the middle), linear in the final radius.
          let u = clamp((A - r2) / R2, 0.0, 1.0);
          let sq = sqrt(1.0 - u);
          let x = 1.0 - sq;
          let wx = px * (rho + px) / (R2 * max(sq, 0.05));
          let t = x * BANDS;
          let i = floor(t);
          // Bands with a dark seam between them, so the arms they roll into
          // stay apart.
          let line = clamp(0.5 - (abs(fract(t) - 0.45) - 0.4) / (wx * BANDS), 0.0, 1.0);
          // The kick's dye; the tank's own drops are in the palette's.
          // Each of either has a shade of its own.
          let own = nth(r.id);
          let tone = mix(shadeOf(KICK, own), palOf(hue + 0.05 * fmod(r.id, 4.0) + 0.15 * i / BANDS, own), uIdle);
          // The chord: the bands stand for the twelve pitch classes in turn,
          // each as bright as its notes are loud. With no tune they are all
          // alike.
          let lit = mix(0.85, 0.25 + 0.85 * chromaAt((i + 0.5) / BANDS), sstep(0.05, 0.4, uTune));
          // Each band is brightest at its leading edge.
          let shade = mix(1.25 * hot, 0.55, clamp((fract(t) - 0.05) / 0.8, 0.0, 1.0));
          fresh += keep * m * tone * lit * shade * line;
          keep *= 1.0 - m;
        }
        q = c + d * sqrt(max(r2 - dA, 0.0) / max(r2, 1e-9));
      }
      let T = turn(r, r.age + 0.5 * dt);
      if (abs(T.g) < 1e-6) {
        continue;
      }
      let lop = lopOf(r.id);
      let rc = CORE * T.a * coreSizes(lop);
      let g1 = T.g * (1.0 + lop) * h;
      let g2 = -T.g * (1.0 - lop) * h;
      // The syrup turns a ring aside, as a wall would.
      let w = wallW(0.5 * (r.p1.y + r.p2.y) - floorNow, T.a);
      let k = 1.0 / (RANGE * RANGE * T.a * T.a);
      for (var i = 0.0; i < subs; i += 1.0) {
        let tau = dt - (i + 0.5) * h;
        let c1 = r.p1 + r.v1 * tau;
        let c2 = r.p2 + r.v2 * tau;
        let dm = q - 0.5 * (c1 + c2);
        let win = exp(-dot(dm, dm) * k);
        q = c1 + unswirl(q - c1, g1 * win, rc.x);
        q = c2 + unswirl(q - c2, g2 * win, rc.y);
        if (w > 0.0) {
          let i1 = vec2f(c1.x, 2.0 * floorNow - c1.y);
          let i2 = vec2f(c2.x, 2.0 * floorNow - c2.y);
          let di = q - 0.5 * (i1 + i2);
          let wi = w * exp(-dot(di, di) * k);
          q = i1 + unswirl(q - i1, -g1 * wi, rc.x);
          q = i2 + unswirl(q - i2, -g2 * wi, rc.y);
        }
      }
    }
  }

  // ---- HATS: a fine spray --------------------------------------------------
  // Droplets of every size scattered along under the surface, landed whole in
  // the frame after the hit (a tick). Each sinks a little way as a teardrop,
  // slowing; the fattest roll up as tiny rings. The layer under the surface
  // soon clears.
  for (var k = 0; k < 5; k++) {
    var a = 10.0;
    var n = 0.0;
    var size = 1.0;
    if (k < 4) {
      a = G.hat_ages[k];
      n = uHatN - f32(k);
      size = mix(0.55, 1.0, G.hat_hits[k]);
    } else if (uIdle > 0.5) {
      n = floor(uTime / IDLE_H);
      a = uTime - n * IDLE_H;
      n += 250.0;
    }
    if (a - dt >= 1.2) {
      continue;
    }
    let sp = sprayAt(n, ar);
    // Nothing here for a pixel far from the spray.
    if (abs(q.x - sp.x) > sp.y + 0.12 || q.y < SURF - 0.4) {
      continue;
    }
    var tone = hatCol(k) * 2.4;
    if (k == 4) {
      tone = palOf(hue + 0.5, hash21(vec2f(n, 3.0))) * 1.6;
    }
    let land = a > 0.0 && a <= dt * 1.5;
    let fall0 = exp(-max(a - dt, 0.0) / 0.3);
    let fall1 = exp(-max(a, 0.0) / 0.3);
    for (var i = 0; i < SPRAY; i++) {
      // A soft hat throws fewer.
      if (hash21(vec2f(n, f32(i) + 60.5)) > size + 0.15) {
        continue;
      }
      let d = dropletAt(n, i, sp);
      // Most fine, a few fat; most just under the surface, a few deeper.
      let ah = (0.005 + 0.012 * d.y) * mix(HAT0, 1.0, uReact) * size;
      let c0 = vec2f(d.x, SURF - 0.014 - 0.15 * d.z - 2.0 * ah);
      if (land) {
        let rr = length(p - c0) / (1.25 * ah);
        let m = clamp((1.0 - rr) * 1.25 * ah / px + 0.5, 0.0, 1.0);
        fresh += keep * m * tone * hot * (1.3 - 0.6 * rr * rr);
        keep *= 1.0 - m;
      }
      if (a <= 0.0) {
        continue;
      }
      // How far it sinks, and how far in this frame.
      let dh = (0.03 + 0.07 * d.y) * size;
      let c = c0 - vec2f(0.0, dh * (1.0 - fall1));
      if (d.y < 0.55) {
        // A teardrop: the droplet sinks, and the water round it less.
        let dd = q - c;
        q.y += dh * (fall0 - fall1) * exp(-dot(dd, dd) / (4.0 * ah * ah));
      } else {
        // A tiny ring, as big as the droplet, whose turn carries it down. It
        // stirs only the water close round it.
        let dc = q - c;
        let g = 4.0 * PI * ah * dh * (fall0 - fall1) * exp(-dot(dc, dc) / (9.0 * ah * ah));
        let rc = 0.55 * ah;
        let cr = c + vec2f(ah, 0.0);
        let cl = c - vec2f(ah, 0.0);
        q = cr + unswirl(q - cr, g, rc);
        q = cl + unswirl(q - cl, -g, rc);
      }
    }
  }

  // ---- SNARE: a rod slashed through ---------------------------------------
  let snareLife = SNARE_IN * (1.0 + 2.5 * (1.0 - uReact)) + 6.0 * SNARE_OUT;
  for (var k = 0; k < 5; k++) {
    var a = 10.0;
    var n = 0.0;
    var size = 0.0;
    if (k < 4) {
      a = G.snare_ages[k];
      n = uSnareN - f32(k);
      size = G.snare_hits[k] * reach;
    } else {
      n = floor(uTime / IDLE_Q);
      a = uTime - n * IDLE_Q;
      n += 500.0;
      size = uIdle * reach;
    }
    if (a - dt >= snareLife || size < 0.01) {
      continue;
    }
    let c = (hash22(vec2f(n, 41.0)) - 0.5) * vec2f(ar * 1.1, 0.5) + vec2f(0.0, 0.12);
    let th = PI * (0.28 + 0.44 * hash21(vec2f(n, 77.0)));
    let dir = vec2f(cos(th), sin(th));
    let nrm = vec2f(-dir.y, dir.x);
    // A hot sheet of dye where the rod went, on the frame it lands.
    if (a > 0.0 && a <= dt * 1.5) {
      let rel = p - c;
      let along = dot(rel, dir);
      let across = abs(dot(rel, nrm));
      let wid = (0.0025 + 0.004 * size) * max(1.0 - along * along / (LEN * LEN), 0.0);
      let m = clamp((wid - across) / px + 0.5, 0.0, 1.0) * clamp(2.0 * wid / px, 0.0, 1.0);
      var tone = snareCol(k) * 3.0;
      if (k == 4) {
        tone = palOf(hue + 0.3, nth(n)) * 1.8;
      }
      fresh += keep * m * tone * hot;
      keep *= 1.0 - m;
    }
    let push = pushed(a, SNARE_IN, SNARE_OUT) - pushed(a - dt, SNARE_IN, SNARE_OUT);
    if (push <= 0.0) {
      continue;
    }
    // The wake: a row of curls either side of the sheet, turning in turn.
    // Each stirs only the water near it, so the five nearest are all there is.
    let circ = 0.11 * size * push;
    let j0 = round(dot(q - c, dir) / SP);
    for (var j = -2; j <= 2; j++) {
      let jj = j0 + f32(j);
      if (abs(jj * SP) > LEN) {
        continue;
      }
      let side = select(-1.0, 1.0, fmod(jj, 2.0) < 0.5);
      let vc = c + dir * (jj * SP + 0.03 * (hash21(vec2f(n, jj + 30.0)) - 0.5)) + nrm * side * OFF;
      let dv = q - vc;
      q = vc + unswirl(dv, side * circ * exp(-dot(dv, dv) / (REACH_S * REACH_S)), RC_S);
    }
    // And the rod drags the water along its path.
    let rel = q - c;
    let along = dot(rel, dir);
    let a2 = along * along;
    q -= dir * 0.06 * size * push * exp(-abs(dot(rel, nrm)) / 0.05) / (1.0 + a2 * a2);
  }

  // ---- TUNE: the pipette's thread spreads along its layer ----------------
  {
    let dd = q - pen;
    let gx = dd.x * dd.x / 0.3;
    let gy = dd.y * dd.y / 0.008;
    let bell = exp(-(gx + gy));
    let sig = 3.0 * uTune * down * bath;
    q -= sig * vec2f(dd.x * bell * (1.0 - 2.0 * gy), -dd.y * bell * (1.0 - 2.0 * gx)) * dt;
  }

  // ---- the still water ----------------------------------------------------
  q -= still(q, bath, floorNow) * dt;

  // ---- BASS: the syrup lifts the water above it --------------------------
  q.y = tideUp(tideDown(q.y, tide * crest(q.x, uTime)), tideWas * crest(q.x, uTime - dt));

  // ---- TUNE: the thread itself ---------------------------------------------
  {
    let c0 = vec2f(tipX(uTime - dt, ar), penWas);
    let seg = pen - (p - q) - c0;
    let rel = q - c0;
    let hgt = clamp(dot(rel, seg) / max(dot(seg, seg), 1e-9), 0.0, 1.0);
    let dist = length(rel - seg * hgt);
    let pluck = noteSum();
    let wid = (0.008 + 0.012 * uTune + 0.012 * pluck) * down + 0.5 * px;
    let m = (1.0 - sstep(0.4 * wid, 1.2 * wid, dist)) * sstep(0.0, 0.3, down) * 0.9;
    if (m > 0.0) {
      let tone = mix(noteCol(0), pal(hue + 0.3), uIdle);
      fresh += keep * m * tone * hot * (1.5 + 1.4 * pluck);
      keep *= 1.0 - m;
    }
  }

  // ---- last frame, moved ----------------------------------------------------
  let uq = unaspect(q);
  let e = min(uq, 1.0 - uq) * uRes;
  var old = prevSharp(uq);
  // Only dye: nothing from above the surface or out of the syrup.
  let topWas = -1.0 + tideWas * crest(q.x, uTime - dt);
  old *= sstep(topWas + px, topWas + 3.0 * px, q.y) * (1.0 - sstep(SURF - 3.0 * px, SURF - px, q.y));
  old *= pow(clamp(min(e.x, e.y), 0.0, 1.0), FR);
  // Fresh dye is hot; the hottest is gone in a few frames, the rest cools to
  // its body color, then fades slowly to a stain that lingers.
  let lum = max(old.r, max(old.g, old.b));
  old *= 1.0 - (1.0 - pow(0.80, FR)) * sstep(1.3, 2.6, lum);
  old *= 1.0 - (1.0 - pow(0.94, FR)) * sstep(0.6, 1.5, lum);
  let fade = mix(0.9990, 0.9950, sstep(0.3, 0.9, uEnergy));
  old *= pow(mix(0.9994, fade, sstep(0.05, 0.16, lum)), FR * bath);
  // The layer under the surface is stirred and clears faster, and the spray
  // in it soon dissolves: it never silts up.
  old *= pow(0.993, FR * bath * sstep(SURF - 0.4, SURF - 0.12, q.y));
  old *= pow(0.975, FR * bath * sstep(SURF - 0.3, SURF - 0.12, q.y));

  return mix(fresh + keep * old, syr, inSyrup);
}
