// Lollipop: a swirl of boiled sugar with no bottom, its ropes of candy wound
// in for ever round a point that every key of the music moves.
//
// The picture is a Julia set: the points that z -> z^2 + c never throws out,
// which for a c just outside the Mandelbrot set are a lace of dust. It is
// seen from one of its own points, z*, which the map leaves where it is and
// pushes everything near away from, by a small zoom and a turn: the
// multiplier L. Measured the right way (lollipop.rs has the mathematics)
// that is all the map does anywhere, so the whole picture is unchanged by
// u -> L * u: two arms winding in without end, and a fall into them that is
// exact. The driver keeps the fall and sends the measure as a short series.
// Each pixel is turned by a whole power of L into one ring of the plane,
// started there and followed until it leaves, so no pixel is ever deeper
// than one ring and the picture is as sharp after an hour as at the start.
//
// The harmony picks c (uHarmony, followed slowly by the driver). Round the
// circle of fifths the arms go from a few broad coils to many fine ones, and
// the lace on them from open rosettes to a close braid; a change of chord
// winds the spiral tighter or looser and never jumps.
//
// The five voices (see preset_header.wgsl and fractal.wgsl). Depth is pitch,
// and here depth is how fine a rope is: the broad ropes along the floor of
// each channel at depth 0, the fine ones against the lace at depth 1.
//
//   voice  what it does                         where                color
//   -----  -----------------------------------  -------------------  ------
//   KICK   a ring of light runs out from the    the broadest ropes,  KICK
//          center across the ropes (the kick's  and the far end of
//          age is its radius), a light fires    the fall at the
//          at the far end, and the fall is      center
//          pushed on a little
//   SNARE  the joints crack (snareEnv): for an  the hearts of the    SNARE
//          instant a spark shows where the      middle-sized swirls,
//          arms of each small swirl meet,       in a swath across
//          which is a copy of the point the     the picture, a new
//          whole picture winds into             one each hit
//   HATS   a tick (hatEnv): the icing glints,   the lace, toward     HATS
//          a new scatter each tick              the edge
//   BASS   the sweets set along the floor of    the beads between    BASS
//          each channel fill with light from    the arms
//          their hearts, as far as uBassLine
//   TUNE   one rope sings all the way round,    a band of ropes,     TUNE
//          a finer one as the pitch rises       finer as the pitch
//          (tuneBand), and a new note plucks    rises
//          it brighter
//
// Scenery, in pal() colors and dimmer than anything a voice lights:
//
// - The ropes: bands of how long a point takes to leave, counted from the
//   floor of the channel between the arms. Each is pulled sugar pressed
//   against its neighbors, flat on top and rounded at the shoulders, every
//   other one pale, under a lamp up and to the left. A rope's color, and its
//   shade of it, is its number's, which the fall does not change, so the
//   colors fall with them.
// - The icing: where the ropes would be thinner than a couple of pixels the
//   lace itself is piped in pale threads on a dark ground.
// - Fullness (uEnergy): how round and how polished the ropes are. A
//   breakdown leaves them flatter and matt; a full mix shines them.
// - Harmony (uHarmony): chooses the Julia set, and turns the palette.
// - Idle: no events and the voices' colors are put away; the fall goes on
//   and the key goes slowly round by itself.
//
// Reactivity (uReact): the envelopes carry it. Besides them the fall is
// slower below 1, the kick's push is smaller, and the bass fills the beads
// less far.
//
// A point is given up as soon as its slope shows the set is a small part of
// a pixel away, so the lace costs no more than the ropes do.

// Terms of the series the driver sends (TERMS in lollipop.rs).
const TERMS: i32 = 13;
const MAXIT: i32 = 200;
// |z|^2 beyond which a point has left (BAIL in lollipop.rs).
const BAIL: f32 = 1e4;
const LN2: f32 = 0.69314718;
// How many ropes: this many to each step a point takes to leave, times the
// log of the multiplier's size, which keeps the number of ropes across a
// channel much the same in every key.
const ROPES: f32 = 26.0;
// How far round the palette one rope is from the next.
const HUE: f32 = 0.075;

// What the driver sends (Swirl::pack in lollipop.rs).
struct Chart {
  // What multiplies a place on screen to give its u.
  m: vec2f,
  // The multiplier L, the log of its size, and its turn less a half turn.
  lam: vec2f,
  lrho: f32,
  turn: f32,
  // The ring: |u| from r0 / |L| up to r0, and the log of r0.
  r0: f32,
  lr0: f32,
  // The least the ropes' count is anywhere: the floor of the channel.
  low: f32,
}

fn chart() -> Chart {
  return Chart(uDrive[0].xy, uDrive[0].zw, uDrive[1].x, uDrive[1].y, uDrive[1].z, uDrive[1].w, uDrive[2].x);
}

// Term n of the series the driver sends (0 is b2 r0, 1 is b3 r0^2, ...).
fn term(n: i32) -> vec2f {
  let q = G.drive[4 + n / 2];
  return select(q.xy, q.zw, (n & 1) == 1);
}

// What is at a pixel.
struct Place {
  // Its distance from the set, in screen units (0 if it never left).
  d: f32,
  // Which rope it is on (the whole part) and where across it.
  band: f32,
  // The slope of that across the screen, and the way up it.
  steep: f32,
  up: vec2f,
  // The nearest joint: how close the orbit came to z*, where the joint is
  // on screen and how big its swirl is there.
  jv: f32,
  jat: vec2f,
  jsize: f32,
}

// Follow the pixel `ps` (`px` is the size of a pixel) until it leaves. The
// joints are only looked for when asked, which is while a snare sounds.
fn place(c: Chart, ps0: vec2f, px: f32, joints: bool) -> Place {
  let ps = select(ps0, vec2f(1e-6, 0.0), dot(ps0, ps0) < 1e-12);
  let w = cmul(ps, c.m);
  let lw = 0.5 * log(dot(w, w));
  // Turn it by a whole power of the multiplier into the ring: u / r0 there
  // is t. (The multiplier turns by a half and a little: the half is `flip`.)
  let k = ceil((lw - c.lr0) / c.lrho);
  let lu = lw - k * c.lrho;
  let au = atan2(w.y, w.x) - k * c.turn;
  let flip = 1.0 - 2.0 * fmod(k, 2.0);
  let t = flip * exp(lu - c.lr0) * vec2f(cos(au), sin(au));
  // The series, and its slope: v is where the point is, measured from z*,
  // and D how fast that moves as the pixel does.
  var s = term(TERMS - 2);
  var ds = f32(TERMS) * s;
  for (var n = TERMS - 3; n >= 0; n--) {
    let a = term(n);
    s = cmul(s, t) + a;
    ds = cmul(ds, t) + f32(n + 2) * a;
  }
  s = cmul(s, t) + vec2f(1.0, 0.0);
  ds = cmul(ds, t) + vec2f(1.0, 0.0);
  var v = c.r0 * cmul(t, s);
  var D = cmul(ds, cdiv(c.r0 * t, ps));
  let zs = 0.5 * c.lam;
  var z = zs + v;
  let stop = 64.0 / (px * px);
  let big = 1.0 / (0.3 * 0.3);
  var jv = 1e9;
  var jvv = vec2f(0.0);
  var jD = vec2f(1.0, 0.0);
  var out = false;
  var i = 0;
  for (; i < MAXIT; i++) {
    let zz = dot(z, z);
    if (zz > BAIL) {
      out = true;
      break;
    }
    // A slope this steep, on a point still close in, means the set is a
    // small part of a pixel away: no need to go on.
    let dd = dot(D, D);
    if (dd > stop && zz < 16.0) { break; }
    // A joint: the orbit comes back close to z* once it has grown, so this
    // pixel is close to a point that lands on z*, and sees what the center
    // of the picture sees, smaller.
    if (joints && i > 0) {
      let vv = dot(v, v);
      if (vv < jv && dd > big) {
        jv = vv;
        jvv = v;
        jD = D;
      }
    }
    D = 2.0 * cmul(z, D);
    v = cmul(v, v + c.lam);
    z = zs + v;
  }
  var p: Place;
  p.jv = sqrt(jv);
  p.jat = ps - cdiv(jvv, jD);
  p.jsize = 1.0 / length(jD);
  if (out) {
    let m2 = dot(z, z);
    let lz = 0.5 * log(m2);
    p.d = sqrt(m2) * lz / length(D);
    // The smooth count of steps it took, plus what the multiplier would
    // have added between here and the center: unchanged by u -> L * u, so
    // the ropes wrap exactly. The half puts the floor of the channel in the
    // middle of a rope.
    let nu = f32(i) + 1.0 - log2(lz / (0.5 * log(BAIL)));
    let ropes = ROPES * c.lrho;
    p.band = (nu + lu / c.lrho - c.low) * ropes + 0.5;
    // Its slope across the screen: the count falls away from the set, and
    // the other part rises away from the center.
    let away = normalize(cdiv(z, D));
    let g = (-away / (p.d * LN2) + ps / (dot(ps, ps) * c.lrho)) * ropes;
    p.steep = length(g);
    p.up = g / max(p.steep, 1e-9);
  } else {
    p.d = 0.0;
    p.band = 1e3;
    p.steep = 1e6;
    p.up = vec2f(1.0, 0.0);
  }
  return p;
}

// One rope, lit: its color, and how much it faces the lamp and catches it.
struct Rope {
  col: vec3f,
  lambert: f32,
  gloss: f32,
}

// Rope `idx`, at x across it (-1 the side down the slope, 1 the side up
// it); `up` is the way up the slope on screen, `round` how round it is drawn.
// A rope is flat on top and rounded at the shoulders, like pulled sugar
// pressed against its neighbors.
fn rope(idx: f32, x: f32, up: vec2f, round: f32, dome: vec2f) -> Rope {
  let tilt = sign(x) * sstep(0.35, 1.0, abs(x)) * 0.93 * round;
  let nrm = vec3f(up * tilt, sqrt(1.0 - tilt * tilt));
  let L = normalize(vec3f(-0.5, 0.62, 0.6));
  let lambert = max(dot(nrm, L), 0.0);
  // The whole sweet is a little domed, so its shine gathers on the side
  // toward the lamp.
  let h = max(dot(normalize(nrm + vec3f(dome, 0.0)), normalize(L + vec3f(0.0, 0.0, 1.0))), 0.0);
  let gloss = pow(h, 120.0) + 0.16 * pow(h, 14.0);
  // Every other rope is a pale one.
  let pale = fmod(idx, 2.0);
  let hue = palOf(idx * HUE + uHarmony + 0.05, nth(idx));
  let body = mix(hue, mix(hue, vec3f(1.0), 0.7), pale) * mix(0.28, 0.40, pale);
  let col = body * (0.30 + 1.0 * lambert);
  return Rope(col, lambert, gloss);
}

fn scene(uv: vec2f) -> vec3f {
  let ps = aspect(uv);
  let px = 2.0 / uRes.y;
  let r = length(ps);
  let c = chart();
  let clack = snareSum() > 0.002;
  let p = place(c, ps, px, clack);

  let full = mix(sstep(0.35, 0.9, uEnergy), 0.6, uIdle);
  let de = p.d / px;

  // The ropes. Thinner than a couple of pixels they melt together.
  let per = p.steep * px;
  let fine = sstep(0.55, 0.16, per);
  let round = fine * mix(0.75, 1.0, full);
  let idx = floor(p.band);
  let b = p.band - idx;
  let dome = 0.36 * ps;
  let here = rope(idx, 2.0 * b - 1.0, p.up, round, dome);
  var next = rope(idx + 1.0, -1.0, p.up, round, dome);
  var cover = clamp(0.5 + (1.0 - b) / max(per, 1e-6), 0.0, 1.0);
  if (b < 0.5) {
    next = rope(idx - 1.0, 1.0, p.up, round, dome);
    cover = clamp(0.5 + b / max(per, 1e-6), 0.0, 1.0);
  }
  var col = mix(next.col, here.col, cover);
  let lambert = mix(next.lambert, here.lambert, cover);
  let gloss = mix(next.gloss, here.gloss, cover) * fine;
  col += vec3f(1.0) * gloss * 0.7 * mix(0.5, 1.0, full);

  // The lace itself, where the ropes are finer than can be drawn: icing,
  // piped in pale threads on a ground of the color the ropes were coming to.
  let wire = exp(-de / 1.5);
  let ground = pal(p.band * HUE + uHarmony + 0.05) * 0.12;
  let thread = mix(pal(uHarmony + 0.3), vec3f(1.0), 0.7) * 0.40;
  col = mix(mix(ground, thread, wire), col, fine);

  // What a voice lights: the tops of the ropes, their lit shoulders and
  // their shine more; in the lace, the threads.
  let glow = 0.35 + 1.1 * lambert * lambert * fine + 2.2 * gloss + 0.9 * wire * (1.0 - fine);

  // BASS: the sweets set down the middle of each channel fill with light
  // from their hearts, further the more bass is held.
  let bass = bassOn();
  let level = 0.5 + 0.62 * bass * min(fracHeft(), 1.15);
  let fill = sstep(level + 0.06, level - 0.06, p.band) * sstep(0.0, 0.1, bass) * sstep(0.08, 0.45, r) * fine;
  col = mix(col, bassCol() * (0.5 + 1.2 * glow), 0.92 * fill);

  // KICK: the ring, across the broadest ropes.
  let ring = kickRing(r);
  let broad = sstep(0.95, 1.05, p.band) * sstep(4.4, 2.4, p.band) * fine;
  col = mix(col, colorOf(ring) * 2.6 * glow, min(1.8 * ring.w, 1.0) * broad);

  // TUNE: one rope sings, a finer one as the pitch rises.
  let depth = (idx - 0.5) / 5.5;
  let sing = tuneBand(depth, 0.11);
  col = mix(col, colorOf(sing) * 2.6 * glow, min(1.3 * sing.w * fine * sstep(0.5, 1.0, idx), 1.0));

  // SNARE: the joints, where the arms of each small swirl meet.
  if (clack) {
    let mid = sstep(0.012, 0.03, p.jsize) * sstep(0.5, 0.2, p.jsize);
    let spark = exp(-pow(p.jv / 0.06, 2.0)) * 3.0 + exp(-pow(p.jv / 0.3, 2.0)) * (0.2 + 1.6 * wire) * (1.0 - fine);
    // (The hit is brought up as it dies away, so the sparks are seen out.)
    let swath = snareSwath(p.jat, 0.3);
    let hit = 1.0 - exp(-2.2 * swath.w);
    col += colorOf(swath) * spark * hit * mid * 3.9;
  }

  // HATS: the finest threads glint, toward the edge.
  let gp = ps * 11.0;
  let cell = floor(gp);
  var glint = vec3f(0.0);
  for (var k = 0; k < 4; k++) {
    let en = hatEnv(k);
    if (en < 0.003) { continue; }
    let h = hash22(cell + 3.7 * (uHatN - f32(k)));
    if (h.x > 0.6) {
      let o = fract(gp) - 0.25 - 0.5 * vec2f(h.y, fract(h.x * 57.0));
      glint += hatCol(k) * (en * exp(-dot(o, o) * 50.0));
    }
  }
  col += glint * (1.0 - fine) * (0.3 + wire) * sstep(0.3, 0.8, r) * 9.0;

  // The far end.
  col += pal(uHarmony + 0.1) * 0.5 * exp(-r / 0.05) + kickLit() * 1.2 * exp(-r / 0.09);
  return col;
}
