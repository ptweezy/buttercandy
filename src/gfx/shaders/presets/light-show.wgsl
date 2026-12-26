// Light Show: a 1960s liquid light show. Colored oil and water squeezed
// between two glass dishes on an overhead projector, pressed and flicked in
// time with the band, and thrown up on a dark wall.
//
// It keeps state: four numbers to a pixel of a dish of fixed size (540 rows,
// in the picture's shape), so that the oil behaves the same at every
// resolution. x is how much oil there is (0 water, 1 oil), y which body of
// oil it belongs to (its label: who made it, and which of their hits), z
// when that oil was made, and w how rich its dye is. Oil and water do not
// mix, and the edge of the oil stays sharp and round the way surface tension
// keeps it: each frame the oil is blurred a touch and sharpened again, which
// moves an edge by its curvature, so corners round off and small beads
// shrink away (threshold dynamics). Two bodies of oil never run together: a
// body is blurred only with itself, and gives way wherever another is near,
// so a film of water always parts them.
//
//   voice  what it does                                  where
//   -----  --------------------------------------------  ------------------
//   KICK   the press: the top dish comes down and        the press from the
//          everything squashes outward from the middle,  middle; the biggest
//          then springs back (heavy glass, so a little   cells
//          slower than the kick hits). And each kick
//          squeezes a cell of the kick's oil in, which
//          shoves the rest aside, area for area. Four
//          kicks share a spot and nest, cell in cell.
//   SNARE  a flick of solvent: the oil tears open along  one long steep cut
//          a straight line, cleanly, with a flash, and   through the middle
//          a band of the snare's dye is left in the cut,
//          which breaks into beads as it goes.
//   HATS   oil beads flicked along the top, glinting as  along the top
//          they land; surface tension eats them.
//   BASS   heavy dyed water pooled along the bottom, as  the bottom, in a
//          deep as the bass line, which floats the oil   low dome
//          up over it.
//   TUNE   a finger trailing a thread of the tune's dye  the middle, at the
//          at the height of the pitch; every note swells pitch
//          it.
//
// Each voice's oil keeps its own color and its own cells, so what is on the
// wall is a record of who played: the kick's cells are the biggest, and the
// cells after them push them on toward the rims; the snare's bands keep
// their color for six seconds, the hats' beads are soon eaten by surface
// tension, and the tune's threads last longest. Oil lands hot, cools to its
// body color, and when it is old it dissolves.
//
//   chord    each kick cell stands for one pitch class, and its dye is as
//            rich as that note sounds.
//   scenery  the projector: a hot lamp, a vignette, a color wheel turning
//            slowly in the light, and a second dish out of focus behind,
//            all in the palette's own colors. The dish swirls slowly.
//   silence  the operator plays on alone: cells, cuts, beads and a thread in
//            the palette's colors, on its own clock. No pool.
//   uReact   how hard the operator presses: the size of the press and of
//            each cell, how hot oil lands, how high the pool comes, and the
//            pace of the swirl.
//
// One pixel of the state, the top-left one, is memory: how deep the pool
// stands, and how high the finger is.

const IDLE_P: f32 = 1.6; // seconds between the operator's own cells, idle
const IDLE_Q: f32 = 4.7; // and between its flicks of solvent
const IDLE_H: f32 = 1.7; // and between its flicks of beads
const TIDE: f32 = 0.5; // how high a full bass line lifts the pool
const TIDE_TOP: f32 = 0.3; // the height above which the pool lifts nothing
const GLIDE: f32 = 5.0; // how fast the finger follows the pitch, per second
// How a kick's cell is squeezed in (the attack and release of its push, a
// slower swell than the kick's own envelope), and how a snare's cut opens.
const KICK_IN: f32 = 0.06;
const KICK_OUT: f32 = 0.38;
const SNARE_IN: f32 = 0.012;
const SNARE_OUT: f32 = 0.055;
// What is left of each thing at uReact = 0 (1 at uReact = 1).
const BATH0: f32 = 0.45; // the pace of the swirl
const BIG0: f32 = 0.40; // how much bigger a kick after a long gap lands
const HOT0: f32 = 0.65; // how hot fresh oil lands
const TIDE0: f32 = 0.50; // how high the pool comes
const HAT0: f32 = 0.60; // the size of the beads
// The oil's surface tension, in pixels of the dish: how far it is blurred
// (pixels squared a second) and how fast it is sharpened again (a second),
// which together set how wide its edge is (about 1.4 pixels), and how hard
// one body of oil pushes another away.
const DIFF: f32 = 14.0;
const SHARP: f32 = 7.0;
const PART: f32 = 30.0;
// The width of the edge, in pixels of the dish, as the two above make it.
const XI: f32 = 1.41;
// How long each voice's oil keeps its color before it starts to dissolve, in
// seconds (and the operator's own).
const KICK_LIFE: f32 = 14.0;
const SNARE_LIFE: f32 = 6.0;
const HAT_LIFE: f32 = 6.0;
const TUNE_LIFE: f32 = 20.0;
const OWN_LIFE: f32 = 16.0;
// How hard the press squashes the dish, and how wide; and how fast the top
// dish comes down and lifts again (the attack and release of hitEnv).
const PRESS: f32 = 0.20;
const PRESS_R: f32 = 1.05;
const PRESS_IN: f32 = 0.12;
const PRESS_OUT: f32 = 0.2;
// Which voice made a body of oil (the label's low digit): the five, and the
// operator's own.
const OWN: i32 = 5;
// The memory pixel's mark.
const MEMO: f32 = -7.0;

// ---- labels -------------------------------------------------------------
// A body of oil is labeled 1 + kind + 6 * seed: whole numbers up to 2046,
// which a 16-bit float holds exactly. 0 is water.
fn labelFor(kind: i32, n: f32) -> f32 {
  return 1.0 + f32(kind) + 6.0 * fmod(n, 341.0);
}

fn kindOf(label: f32) -> i32 {
  return i32(fmod(label - 1.0, 6.0) + 0.5);
}

fn seedOf(label: f32) -> f32 {
  return floor((label - 1.0) / 6.0 + 0.01);
}

// When oil made at time t was made, as kept: the clock modulo 64 seconds.
fn stamp(t: f32) -> f32 {
  return fmod(t, 64.0);
}

// How old oil with that stamp is.
fn ageOf(birth: f32) -> f32 {
  return fmod(uTime - birth, 64.0);
}

// ---- motion ---------------------------------------------------------------
// Value noise with its analytic gradient. Returns (value, d/dx, d/dy).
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

// One octave of divergence-free flow (the curl of a noise potential).
fn eddy(p: vec2f, m: mat2x2f, freq: f32, drift: vec2f) -> vec2f {
  let n = noised(m * p * freq + drift);
  let g = transpose(m) * n.yz;
  return vec2f(g.y * freq, -g.x * freq);
}

// The slow swirl of the dish: big lazy eddies, and finer ones.
fn flow(p: vec2f, pace: f32) -> vec2f {
  let t = uTime;
  var v = eddy(p, rot(0.0), 0.45, vec2f(t * 0.017, -t * 0.011)) * 0.3;
  v += eddy(p, rot(0.9), 1.1, vec2f(31.7 - t * 0.025, 11.3 + t * 0.02)) * 0.09;
  v += eddy(p, rot(2.1), 2.6, vec2f(7.1 + t * 0.04, 51.9 + t * 0.035)) * 0.012;
  v *= pace;
  // It runs along the bottom, never down into it: the pool is the bass's.
  v.y *= sstep(-1.0, -0.85, p.y);
  return v;
}

// How much of its push a hit has delivered by `age`, 0..1 (the running total
// of the header's hitEnv, as in suminagashi.wgsl).
fn pushed(age: f32, attack: f32, release: f32) -> f32 {
  let rise = attack * (1.0 + 2.5 * (1.0 - uReact));
  let t = max(age, 0.0);
  let x = min(t / rise, 1.0);
  let sum = rise * x * x * x * (1.0 - 0.5 * x) + release * (1.0 - exp(-max(t - rise, 0.0) / release));
  return sum / (0.5 * rise + release);
}

// The pool lifts the dish below TIDE_TOP: by `s` at the bottom rim, by
// nothing at TIDE_TOP (as in suminagashi.wgsl). tideDown is tideUp's inverse.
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

// The pool comes in as a low dome, highest in the middle.
fn dome(x: f32, ar: f32) -> f32 {
  let c = cos(clamp(x / (ar * 1.15), -1.0, 1.0) * PI * 0.5);
  return (0.55 + 0.45 * c * c) * (1.0 + 0.1 * sin(x * 2.3 + 0.7) + 0.05 * sin(x * 5.1 + 2.0));
}

// How far across the dish the finger is at time t.
fn penX(t: f32, ar: f32) -> f32 {
  return ar * 0.62 * sin(t * 0.33 + 1.0);
}

// Where a snare's cut lies: its middle, and its direction.
fn cutLine(n: f32, ar: f32) -> vec4f {
  let c = (hash22(vec2f(n, 41.0)) - 0.5) * vec2f(ar, 0.7);
  let th = PI * (0.2 + 0.6 * hash21(vec2f(n, 77.0)));
  return vec4f(c, cos(th), sin(th));
}

// Round to a 16-bit float's step, up or down at random in proportion, so
// that a value creeping toward a goal in steps finer than that still gets
// there (a 16-bit float would stop it short at a high frame rate).
fn dither16(v: f32, seed: f32) -> f32 {
  let e = exp2(floor(log2(max(abs(v), 1e-4))) - 10.0);
  return floor(v / e + hash21(vec2f(seed, fract(uTime) * 977.0))) * e;
}

// ---- the dish: what lands this frame ---------------------------------------
// Oil (or water) that lands on top of what was there: `cover` of the pixel,
// of label `label`, made at `birth`, with dye `dye`; `oil` is 1 for oil and
// 0 for a film of water. Composited front to back with what landed before.
struct Fresh {
  phi: f32,
  label: f32,
  birth: f32,
  dye: f32,
  best: f32,
  keep: f32,
}

fn land(f: ptr<function, Fresh>, cover: f32, oil: f32, label: f32, birth: f32, dye: f32) {
  let c = (*f).keep * cover;
  if (c <= 0.0) {
    return;
  }
  (*f).phi += c * oil;
  if (c * oil > (*f).best) {
    (*f).best = c * oil;
    (*f).label = label;
    (*f).birth = birth;
    (*f).dye = dye;
  }
  (*f).keep *= 1.0 - cover;
}

// One cell of oil squeezed in at c: by now it has the area R2 * got, a frame
// ago R2 * gotWas. It shoves everything round it outward, area for area (but
// not the heavy water of the pool), and fills what opens in its middle.
fn cell(q: ptr<function, vec2f>, f: ptr<function, Fresh>, c: vec2f, R2: f32, got: f32, gotWas: f32,
        label: f32, birth: f32, dye: f32, tide: f32, ar: f32, sp: f32) {
  let A = R2 * got;
  let dA = A - R2 * gotWas;
  if (dA <= 0.0 || R2 <= 0.0) {
    return;
  }
  let d = *q - c;
  let r2 = dot(d, d);
  let rho = sqrt(r2);
  let m = clamp((sqrt(dA) - rho) / sp + 0.5, 0.0, 1.0);
  if (m > 0.0) {
    land(f, m, 1.0, label, birth, dye);
  }
  let top = tide * dome((*q).x, ar);
  let free = 1.0 - (1.0 - sstep(0.0, 0.15, (*q).y + 1.0 - top)) * sstep(0.0, 0.03, top);
  *q = mix(*q, c + d * sqrt(max(r2 - dA, 0.0) / max(r2, 1e-9)), free);
}

// The state pixel at `at`, clamped to the dish.
fn cellAt(at: vec2i, top: vec2i) -> vec4f {
  return textureLoad(tPrev, clamp(at, vec2i(0, 0), top), 0);
}

// Catmull-Rom weights for a fraction f, for the four texels at -1, 0, 1, 2.
fn crw(f: f32) -> vec4f {
  return vec4f(
    f * (-0.5 + f * (1.0 - 0.5 * f)),
    1.0 + f * f * (-2.5 + 1.5 * f),
    f * (0.5 + f * (2.0 - 1.5 * f)),
    f * f * (-0.5 + 0.5 * f),
  );
}

fn state(uv: vec2f) -> vec4f {
  let S = vec2f(textureDimensions(tPrev));
  let top = vec2i(textureDimensions(tPrev)) - vec2i(1, 1);
  let p = aspect(uv);
  let ar = uRes.x / uRes.y;
  let sp = 2.0 / S.y;
  let dt = uDt;
  let bath = mix(BATH0, 1.0, uReact);
  let reach = mix(0.35, 1.0, uReact);
  let now = stamp(uTime);

  // ---- memory -------------------------------------------------------------
  let mem = textureLoad(tPrev, vec2i(0, 0), 0);
  let known = mem.y == MEMO;
  // The pool follows the bass line, squared, a little slowly.
  let bassLine = uBassLine * uBassLine * (1.0 - uIdle);
  let goal = mix(TIDE0, 1.0, uReact) * bassLine;
  var was = goal;
  if (known) {
    was = mem.z;
  }
  let gap = goal - was;
  let tideF = clamp(dither16(was + gap * (1.0 - exp(-dt * select(3.0, 6.0, gap > 0.0))), 1.0), 0.0, 1.0);
  let tide = tideF * TIDE;
  let tideWas = was * TIDE;
  // The finger: across the dish on its own clock, as high as the tune.
  let penGoal = -0.45 + uPitch + 0.03 * sin(uTime * 1.3);
  var penWas = penGoal;
  if (known) {
    penWas = mem.w;
  }
  let penY = dither16(mix(penGoal, penWas, exp(-dt * GLIDE)), 2.0);
  let pen = vec2f(penX(uTime, ar), penY);
  let down = sstep(0.12, 0.3, uTune);
  if (uv.x * S.x < 1.0 && uv.y * S.y < 1.0) {
    return vec4f(0.0, MEMO, tideF, penY);
  }
  // The first frame: an empty dish.
  if (!known) {
    return vec4f(0.0);
  }

  // q walks back through this frame's moves to where what is now at p sat a
  // frame ago; `fresh` is what lands this frame, on top.
  var q = p;
  var fresh = Fresh(0.0, 0.0, 0.0, 0.0, 0.0, 1.0);

  // ---- KICK: the press squeezes a cell of oil in ---------------------------
  let kickLife = KICK_IN * (1.0 + 2.5 * (1.0 - uReact)) + 6.0 * KICK_OUT + 0.1;
  for (var k = 0; k < 5; k++) {
    var a = 10.0;
    var n = 0.0;
    var gain = 1.0;
    var size = 0.0;
    var kind = KICK;
    if (k < 4) {
      a = G.kick_ages[k];
      n = uKickN - f32(k);
      size = G.kick_hits[k] * reach;
      if (k < 3) {
        gain = 1.0 + 1.6 * mix(BIG0, 1.0, uReact) * sstep(0.7, 3.0, G.kick_ages[k + 1] - a);
      }
    } else {
      n = floor(uTime / IDLE_P);
      a = uTime - n * IDLE_P;
      n += 1000.0;
      size = 1.2 * uIdle * reach;
      kind = OWN;
    }
    let heavy = sqrt(gain);
    if (a - dt >= kickLife * heavy || size < 0.01) {
      continue;
    }
    // Four share a spot, anywhere across the dish but near its rims, and nest.
    let st = floor(n / 4.0);
    let j = n - st * 4.0;
    let h = fract(vec2f(0.31, 0.57) + st * vec2f(0.7549, 0.5698));
    var c = vec2f((h.x - 0.5) * ar * 1.5, -0.45 + 0.9 * h.y);
    c += 0.05 * vec2f(cos(j * 2.4 + st), sin(j * 2.4 + st));
    c.y = max(c.y, tide * dome(c.x, ar) - 0.7);
    let rr = 0.21 * (0.75 + 0.5 * hash21(vec2f(n, 3.0)));
    let R2 = rr * rr * gain * size;
    let label = labelFor(kind, n);
    let birth = stamp(uTime - a);
    // The chord sets how rich each cell's dye is: it stands for one pitch
    // class, as rich as that note sounds (with no tune, all alike).
    let lit = mix(0.85, 0.45 + 0.6 * chromaAt(hash21(vec2f(n, 31.0))), sstep(0.05, 0.4, uTune));
    let grain = 0.85 + 0.3 * vnoise(q * 11.0 + n * 3.1);
    // A few droplets squeezed out round it as the press comes down, a
    // moment after the cell itself.
    let ang = hash21(vec2f(n, 13.0)) * TAU;
    for (var s = 0; s < 4; s++) {
      let hs = hash22(vec2f(n, 20.0 + f32(s)));
      let sa = ang + TAU * (f32(s) / 4.0 + 0.25 * hs.x);
      let sc = c + vec2f(cos(sa), sin(sa)) * sqrt(R2) * (1.35 + 0.5 * hs.y);
      let late = a / heavy - 0.04 - 0.03 * hs.x;
      cell(&q, &fresh, sc, R2 * (0.02 + 0.05 * hs.y), pushed(late, KICK_IN, KICK_OUT),
        pushed(late - dt / heavy, KICK_IN, KICK_OUT), label, birth, lit * grain, tide, ar, sp);
    }
    // The cell comes in in rings: what is squeezed in first ends at its rim.
    let got = pushed(a / heavy, KICK_IN, KICK_OUT);
    let ring = 0.82 + 0.3 * sstep(0.25, 0.75, abs(fract(got * 3.0) - 0.5) * 2.0);
    cell(&q, &fresh, c, R2, got, pushed((a - dt) / heavy, KICK_IN, KICK_OUT), label, birth,
      lit * grain * ring, tide, ar, sp);
  }

  // ---- HATS: a flick of beads along the top --------------------------------
  for (var k = 0; k < 5; k++) {
    var n = 0.0;
    var land_ = false;
    var size = 1.0;
    var kind = HATS;
    var a = 0.0;
    if (k < 4) {
      a = G.hat_ages[k];
      n = uHatN - f32(k);
      land_ = a > 0.0 && a <= dt * 1.5;
      size = mix(0.6, 1.0, G.hat_hits[k]);
    } else if (uIdle > 0.5) {
      n = floor(uTime / IDLE_H);
      a = uTime - n * IDLE_H;
      land_ = a < dt;
      n += 250.0;
      kind = OWN;
    }
    if (!land_) {
      continue;
    }
    let h = hash22(vec2f(n, 91.0));
    let c0 = vec2f((h.x - 0.5) * ar * 1.6, 0.66 + 0.24 * h.y);
    let th = (hash21(vec2f(n, 5.0)) - 0.5) * 0.7;
    let dir = vec2f(cos(th), sin(th));
    let label = labelFor(kind, n);
    let birth = stamp(uTime - a);
    for (var i = 0; i < 8; i++) {
      let hi = hash22(vec2f(n, f32(i) + 0.5));
      let c = c0 + dir * (f32(i) - 3.5 + hi.x) * 0.07 + vec2f(-dir.y, dir.x) * (hi.y - 0.5) * 0.07;
      let rr = (0.022 + 0.03 * hi.y * hi.x) * mix(HAT0, 1.0, uReact) * size;
      let R2 = rr * rr;
      let d = q - c;
      let r2 = dot(d, d);
      let rho = sqrt(r2);
      let m = clamp((rr - rho) / sp + 0.5, 0.0, 1.0);
      if (m > 0.0) {
        land(&fresh, m, 1.0, label, birth, 1.0);
      }
      q = c + d * sqrt(max(r2 - R2, 0.0) / max(r2, 1e-9));
    }
  }

  // ---- SNARE: a flick of solvent tears the oil open ------------------------
  let snareLife = SNARE_IN * (1.0 + 2.5 * (1.0 - uReact)) + 6.0 * SNARE_OUT;
  for (var k = 0; k < 5; k++) {
    var a = 10.0;
    var n = 0.0;
    var size = 0.0;
    var kind = SNARE;
    if (k < 4) {
      a = G.snare_ages[k];
      n = uSnareN - f32(k);
      size = G.snare_hits[k] * reach;
    } else {
      n = floor(uTime / IDLE_Q);
      a = uTime - n * IDLE_Q;
      n += 500.0;
      size = uIdle * reach;
      kind = OWN;
    }
    if (a - dt >= snareLife || size < 0.01) {
      continue;
    }
    let cl = cutLine(n, ar);
    let dir = cl.zw;
    let nrm = vec2f(-dir.y, dir.x);
    let rel = q - cl.xy;
    let along = dot(rel, dir);
    let s = dot(rel, nrm);
    let as_ = abs(s);
    // The cut opens at the pace of snareEnv, widest in its middle, and a
    // little uneven, so that the band left in it breaks into beads.
    let taper = max(1.0 - along * along / 0.64, 0.0);
    let bead = 0.5 + 0.5 * cos(along * TAU / 0.07 + hash21(vec2f(n, 7.0)) * TAU + 1.3 * vnoise(vec2f(along * 6.0, n)));
    let W = (0.045 + 0.055 * size) * sqrt(taper) * (0.3 + 0.9 * bead * bead);
    let g1 = pushed(a, SNARE_IN, SNARE_OUT);
    let g0 = pushed(a - dt, SNARE_IN, SNARE_OUT);
    let half = 0.5 * W * (g1 - g0);
    if (half <= 0.0) {
      continue;
    }
    let m = clamp((half - as_) / sp + 0.5, 0.0, 1.0);
    if (m > 0.0) {
      // What opens first ends up at the walls of the cut: clear water. What
      // opens last ends up in its middle: the snare's dye.
      let oil = sstep(0.42, 0.5, g1);
      land(&fresh, m, oil, labelFor(kind, n), stamp(uTime - a), 1.0);
    }
    // And shoves the oil either side away from the cut.
    if (as_ >= half) {
      q -= nrm * sign(s) * half * exp(-(as_ - half) / 0.08);
    }
  }

  // ---- the swirl of the dish ----------------------------------------------
  q -= flow(q, 0.42 * bath) * dt;

  // ---- BASS: the heavy water lifts the lower dish --------------------------
  let lift = dome(q.x, ar);
  q.y = tideUp(tideDown(q.y, tide * lift), tideWas * lift);

  // ---- TUNE: the finger ----------------------------------------------------
  {
    let c0 = vec2f(penX(uTime - dt, ar), penWas);
    let seg = pen - (p - q) - c0;
    let rel = q - c0;
    let hgt = clamp(dot(rel, seg) / max(dot(seg, seg), 1e-9), 0.0, 1.0);
    let dist = length(rel - seg * hgt);
    let pluck = noteSum();
    let wid = (0.018 + 0.02 * uTune + 0.025 * pluck) * down;
    let m = clamp((wid - dist) / sp + 0.5, 0.0, 1.0) * sstep(0.0, 0.3, down);
    if (m > 0.0) {
      // One body of thread for every eight notes.
      let kind = select(TUNE, OWN, uIdle > 0.5);
      land(&fresh, m, 1.0, labelFor(kind, floor(uNoteN / 8.0) + select(0.0, 170.0, uIdle > 0.5)), now,
        1.0 + 0.6 * pluck);
    }
  }

  // ---- last frame, moved, and the oil kept in shape -------------------------
  let uq = unaspect(q);
  let t = uq * S - 0.5;
  let base = vec2i(floor(t));
  let fr = t - floor(t);
  // The sixteen pixels round the sample.
  var v: array<vec4f, 16>;
  for (var y = 0; y < 4; y++) {
    for (var x = 0; x < 4; x++) {
      v[y * 4 + x] = cellAt(base + vec2i(x - 1, y - 1), top);
    }
  }
  // Open water: only what landed this frame is here, and the oil has no
  // shape to keep.
  var most = 0.0;
  for (var i = 0; i < 16; i++) {
    most = max(most, v[i].x);
  }
  if (most == 0.0) {
    if (fresh.phi < 0.004) {
      return vec4f(0.0);
    }
    return vec4f(fresh.phi, fresh.label, fresh.birth, fresh.dye);
  }
  // Whose oil this is: the body most of the four nearest pixels belong to.
  let bw = vec4f((1.0 - fr.x) * (1.0 - fr.y), fr.x * (1.0 - fr.y), (1.0 - fr.x) * fr.y, fr.x * fr.y);
  var inner = array<i32, 4>(5, 6, 9, 10);
  var bestW = 0.0;
  var L = 0.0;
  var birth = 0.0;
  for (var i = 0; i < 4; i++) {
    let c = v[inner[i]];
    let w = c.x * bw[i];
    if (w > bestW) {
      bestW = w;
      L = c.y;
      birth = c.z;
    }
  }
  // Its dye, blended over the body's own pixels (so that it moves smoothly).
  var dye = 0.0;
  var dyeW = 0.0;
  for (var i = 0; i < 4; i++) {
    let c = v[inner[i]];
    let w = c.x * bw[i] * select(0.0, 1.0, c.y == L);
    dye += w * c.w;
    dyeW += w;
  }
  dye /= max(dyeW, 1e-6);
  // Its own oil, and everyone else's.
  var own: array<f32, 16>;
  var other = 0.0;
  var otherW = 0.0;
  for (var i = 0; i < 16; i++) {
    let c = v[i];
    let mine = select(0.0, 1.0, c.y == L && L > 0.5);
    own[i] = c.x * mine;
    let o = vec2f(f32(i % 4) - 1.0, f32(i / 4) - 1.0) - fr;
    let w = exp(-dot(o, o) / 1.6);
    other += w * c.x * (1.0 - mine);
    otherW += w;
  }
  other /= otherW;
  // Its own oil carried here (Catmull-Rom, kept within the four nearest so
  // that nothing overshoots and feeds on itself).
  let wx = crw(fr.x);
  let wy = crw(fr.y);
  var phi = 0.0;
  for (var y = 0; y < 4; y++) {
    for (var x = 0; x < 4; x++) {
      phi += own[y * 4 + x] * wx[x] * wy[y];
    }
  }
  let lo = min(min(own[5], own[6]), min(own[9], own[10]));
  let hi = max(max(own[5], own[6]), max(own[9], own[10]));
  phi = clamp(phi, lo, hi);
  // The blur: the curvature of its own oil, at the four nearest pixels.
  var lap = 0.0;
  for (var i = 0; i < 4; i++) {
    let c = inner[i];
    let l = (4.0 * (own[c - 4] + own[c + 4] + own[c - 1] + own[c + 1]) + own[c - 5] + own[c - 3] + own[c + 3]
      + own[c + 5] - 20.0 * own[c]) / 6.0;
    lap += l * bw[i];
  }
  // Old oil dissolves: the dye is spent and the edge eats in.
  let age = ageOf(birth);
  let kind = kindOf(L);
  var life = TUNE_LIFE;
  if (kind == KICK) {
    life = KICK_LIFE;
  } else if (kind == SNARE) {
    life = SNARE_LIFE;
  } else if (kind == HATS) {
    life = HAT_LIFE;
  } else if (kind == OWN) {
    life = OWN_LIFE;
  }
  let eat = 6.0 * sstep(life, life + 3.0, age) + 40.0 * step(life + 6.0, age);
  phi += min(DIFF * dt, 0.3) * lap - dt * (PART * other + eat * 4.0 * phi * (1.0 - phi));
  phi = clamp(phi, 0.0, 1.0);
  // And sharpened again: the exact flow of du/dt = SHARP (u - u^3), u = 2 phi - 1,
  // for this frame's time, so that it is the same at any frame rate.
  let u = 2.0 * phi - 1.0;
  let ue = u / sqrt(max(u * u + (1.0 - u * u) * exp(-2.0 * SHARP * dt), 1e-12));
  phi = 0.5 + 0.5 * ue;

  // Nothing comes in over the rims, and no oil stays down in the heavy water.
  let e = min(uq, 1.0 - uq) * S;
  var drain = pow(clamp(min(e.x, e.y) - 1.0, 0.0, 1.0), FR);
  let poolTop = tide * dome(p.x, ar);
  let under = (1.0 - sstep(-0.03, 0.02, p.y + 1.0 - poolTop)) * sstep(0.0, 0.03, poolTop);
  drain *= pow(1.0 - 0.2 * under, FR);
  phi *= drain;

  // What landed this frame goes on top.
  let total = fresh.phi + fresh.keep * phi;
  if (fresh.best > fresh.keep * phi) {
    L = fresh.label;
    birth = fresh.birth;
    dye = fresh.dye;
  }
  if (total < 0.004) {
    return vec4f(0.0);
  }
  return vec4f(total, L, birth, dye);
}

// ---- the wall ----------------------------------------------------------------

// The color of a body of oil: a shade of its voice's, or the operator's own
// from the palette. No two bodies are dyed quite alike.
fn oilColor(label: f32) -> vec3f {
  let kind = kindOf(label);
  let own = nth(seedOf(label));
  if (kind == OWN) {
    return palOf(uHarmony * 3.0 + 0.27 * fract(seedOf(label) * 0.618), own) * 0.9;
  }
  return shadeOf(kind, own);
}

// A blot of light: a disc of the second dish, far out of focus.
fn blot(p: vec2f, c: vec2f, r: f32) -> f32 {
  let d = length(p - c) / r;
  let e = clamp(1.0 - d, 0.0, 1.0);
  return e * e * (3.0 - 2.0 * e);
}

// How much of a pixel `w` wide, at `d`, falls between a and b.
fn cover1(d: f32, a: f32, b: f32, w: f32) -> f32 {
  return clamp((min(b, d + 0.5 * w) - max(a, d - 0.5 * w)) / w, 0.0, 1.0);
}

// How much oil there is at uq, smoothly between the dish's pixels
// (Catmull-Rom, nine blended taps).
fn oilAt(uq: vec2f, S: vec2f) -> f32 {
  let o = 1.0 / S;
  let tq = uq * S - 0.5;
  let tc = floor(tq) + 0.5;
  let f = tq - floor(tq);
  let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
  let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
  let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
  let w3 = f * f * (-0.5 + 0.5 * f);
  let w12 = w1 + w2;
  let t0 = (tc - 1.0) * o;
  let t3 = (tc + 2.0) * o;
  let t12 = (tc + w2 / w12) * o;
  var phi = kept(vec2f(t0.x, t0.y)).x * (w0.x * w0.y);
  phi += kept(vec2f(t12.x, t0.y)).x * (w12.x * w0.y);
  phi += kept(vec2f(t3.x, t0.y)).x * (w3.x * w0.y);
  phi += kept(vec2f(t0.x, t12.y)).x * (w0.x * w12.y);
  phi += kept(vec2f(t12.x, t12.y)).x * (w12.x * w12.y);
  phi += kept(vec2f(t3.x, t12.y)).x * (w3.x * w12.y);
  phi += kept(vec2f(t0.x, t3.y)).x * (w0.x * w3.y);
  phi += kept(vec2f(t12.x, t3.y)).x * (w12.x * w3.y);
  phi += kept(vec2f(t3.x, t3.y)).x * (w3.x * w3.y);
  return clamp(phi, 0.0, 1.0);
}

fn show(uv: vec2f) -> vec3f {
  let S = vec2f(textureDimensions(tPrev));
  let top = vec2i(textureDimensions(tPrev)) - vec2i(1, 1);
  let p0 = aspect(uv);
  let ar = uRes.x / uRes.y;
  let px = 2.0 / uRes.y;
  let sp = 2.0 / S.y;
  let hue = uHarmony * 3.0;
  let hot = mix(HOT0, 1.0, uReact);
  let mem = textureLoad(tPrev, vec2i(0, 0), 0);
  var tide = 0.0;
  if (mem.y == MEMO) {
    tide = mem.z * TIDE;
  }
  // Where the lamp is.
  let lc = vec2f(-0.15, 0.12);

  // The press: the top dish comes down, and everything squashes outward from
  // the middle, then springs back as the kick lets go.
  let pc = vec2f(0.0, -0.1);
  let dp = p0 - pc;
  // It is heavy glass: it comes down more slowly than the kick hits, and
  // lifts again before the next.
  var down = 0.0;
  for (var k = 0; k < 4; k++) {
    down += hitEnv(G.kick_ages[k], G.kick_hits[k], PRESS_IN, PRESS_OUT);
  }
  let press = PRESS * min(down, 1.0);
  let squash = press * exp(-dot(dp, dp) / (PRESS_R * PRESS_R));
  let p = pc + dp / (1.0 + squash);
  let uq = unaspect(p);
  let o = 1.0 / S;

  // The oil, and how far this is inside its edge: the edge is a tanh of
  // known width, so invert it (in units of the picture, positive inside).
  let phi = oilAt(uq, S);
  let mag = 1.0 + squash;
  let d = 1.41421 * XI * sp * atanh(clamp(2.0 * phi - 1.0, -0.995, 0.995)) * mag;
  // Its slope, for the side that faces the lamp.
  let gx = kept(uq + vec2f(o.x, 0.0)).x - kept(uq - vec2f(o.x, 0.0)).x;
  let gy = kept(uq - vec2f(0.0, o.y)).x - kept(uq + vec2f(0.0, o.y)).x;
  let grad = vec2f(gx, gy);
  // Whether this is a real edge: a body too small to have one (a bead all
  // but eaten) has oil that rises too gently for its amount, and should
  // fade, not leave a dark spot.
  let edge = sstep(0.3, 0.7, 0.5 * length(grad) * XI / max(1.41421 * phi * (1.0 - phi), 1e-4));

  // Whose oil: of the four nearest pixels, the one with the most oil.
  let tq = uq * S - 0.5;
  let f = tq - floor(tq);
  let b = vec2i(floor(tq));
  let bw = vec4f((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
  var cs: array<vec4f, 4>;
  cs[0] = cellAt(b, top);
  cs[1] = cellAt(b + vec2i(1, 0), top);
  cs[2] = cellAt(b + vec2i(0, 1), top);
  cs[3] = cellAt(b + vec2i(1, 1), top);
  var label = 0.0;
  var most = 0.0;
  for (var i = 0; i < 4; i++) {
    let w = cs[i].x * bw[i];
    if (w > most) {
      most = w;
      label = cs[i].y;
    }
  }

  // ---- the water: the dark wall, the color wheel, the dish behind ----------
  let wheel = pal(hue + 0.012 * uTime + 0.06 * p0.x);
  var c = vec3f(0.009, 0.008, 0.011) + wheel * 0.02 * exp(-dot(p0 - lc, p0 - lc) * 0.3);
  // The second dish, far out of focus: soft blots of the palette's colors,
  // drifting slowly (scenery: the same whoever plays).
  for (var i = 0; i < 5; i++) {
    let hi = hash22(vec2f(f32(i), 3.7));
    let drift = vec2f(sin(uTime * 0.019 * (1.0 + hi.x) + hi.y * TAU), cos(uTime * 0.015 * (1.0 + hi.y) + hi.x * TAU));
    let bc = vec2f((hi.x - 0.5) * ar * 1.5, (hi.y - 0.5) * 1.2) + 0.3 * drift;
    let br = 0.45 + 0.4 * hash21(vec2f(f32(i), 9.1));
    let bl = blot(p0, bc, br);
    if (bl > 0.0) {
      c += palOf(hue + 0.21 * f32(i) + 0.05, nth(f32(i))) * bl * 0.018;
    }
  }

  // ---- BASS: the heavy dyed water, pooled along the bottom -----------------
  {
    let wob = 0.012 * sin(p.x * 3.1 + uTime * 0.9) + 0.008 * sin(p.x * 7.3 - uTime * 1.3);
    let level = tide * dome(p.x, ar) - 1.0 + wob * sstep(0.0, 0.05, tide);
    let dd = level - p.y; // how far below its surface
    let inPool = cover1(dd, 0.0, 1e3, px) * sstep(0.0, 0.02, tide);
    if (inPool > 0.0) {
      let depth = clamp(dd / max(tide, 0.05), 0.0, 1.0);
      // Dye in the heavy water, swirling slowly in denser and thinner veins.
      let sw2 = vec2f(p.x * 1.4 + uTime * 0.025, dd * 3.0 - uTime * 0.01);
      let vein = fbm(sw2 + 0.8 * vec2f(fbm(sw2 * 1.3 + 4.1), fbm(sw2 * 1.3 - 2.7)));
      // Light from the rippling surface, thrown down in soft wavering bands.
      let wav = dd * 26.0 + 1.6 * sin(p.x * 2.1 + uTime * 0.5) + 0.8 * sin(p.x * 5.3 - uTime * 0.7);
      let rip = pow(0.5 + 0.5 * sin(wav - uTime * 1.2), 6.0) * exp(-dd * 5.0) * (0.6 + 0.8 * vein);
      let dyed = bassCol();
      let body = dyed * (mix(1.0, 0.35, depth) * (0.35 + 1.3 * vein * vein) + 0.8 * rip);
      // Its surface is a meniscus too: dark on the line, bright just under it.
      let lip = cover1(dd, 0.004, 0.011, px);
      c = mix(c, body + dyed * 0.9 * lip + vec3f(0.06) * lip, inPool);
    }
    c *= 1.0 - 0.8 * cover1(dd, -0.0035, 0.004, px) * sstep(0.0, 0.02, tide);
  }

  // ---- the oil ---------------------------------------------------------------
  // A dark fringe on the water just outside every body, where the meniscus
  // bends the light away.
  c *= 1.0 - 0.6 * sstep(-0.018, 0.0, d) * step(d, 0.0) * edge;
  if (label > 0.5) {
    // Its age and dye, blended over that body's pixels.
    var age = 0.0;
    var dye = 0.0;
    var sw = 0.0;
    for (var i = 0; i < 4; i++) {
      let w = (cs[i].x * bw[i] + 1e-6) * select(0.0, 1.0, cs[i].y == label);
      age += w * ageOf(cs[i].z);
      dye += w * cs[i].w;
      sw += w;
    }
    age /= max(sw, 1e-6);
    dye /= max(sw, 1e-6);

    // How deep inside its body this is, from the oil further round: under a
    // lens of oil the light gathers in the middle.
    var deep = 0.0;
    for (var i = 0; i < 12; i++) {
      let an = f32(i) * 2.39996 + 0.3;
      let r = 0.02 + 0.007 * f32(i);
      let at = vec2i((uq + vec2f(cos(an) / ar, -sin(an)) * 0.5 * r) * S);
      let t = cellAt(at, top);
      deep += t.x * select(0.0, 1.0, t.y == label);
    }
    deep /= 12.0;
    let col = oilColor(label) * dye;
    // Fresh oil lands hot and cools in a moment to its body color.
    let heat = 1.0 + 1.1 * hot * exp(-age / 0.22);
    // A pressed dish spreads the oil thin, and thin oil lets more light by.
    let thin = 1.0 + 1.5 * squash;
    // The lens: dim at the edge, gathering to a glow in the middle of a body.
    let lens = sstep(0.2, 1.0, deep);
    let body = col * (0.38 + 1.0 * lens) * heat * thin + col * col * 0.3 * lens * lens * lens;
    let inside = cover1(d, 0.0, 1e3, px);
    c = mix(c, body, inside);
    // The meniscus gathers light into a bright line just inside the edge,
    let rim = cover1(d, 0.0035, 0.0075, px) + 0.35 * cover1(d, 0.0075, 0.013, px);
    c += (col * 1.3 + vec3f(0.12)) * heat * rim * inside;
    // and throws it away on the edge itself: a dark line round every body.
    c *= 1.0 - 0.9 * cover1(d, -0.0035, 0.0035, px) * edge;
    // A glint where the edge faces the lamp.
    let gl = length(grad);
    let tl = normalize(lc - p + vec2f(1e-4));
    let toward = clamp(dot(-grad / max(gl, 1e-5), tl), 0.0, 1.0);
    let glint = pow(toward, 12.0) * cover1(d, 0.004, 0.009, px) * sstep(0.05, 0.25, gl);
    c += mix(vec3f(1.0, 0.97, 0.9), col, 0.3) * glint * 1.6 * heat;
  }

  // ---- HATS: a glint off each bead as it lands ------------------------------
  for (var k = 0; k < 4; k++) {
    let e = hatEnv(k);
    if (e < 0.01) {
      continue;
    }
    let n = uHatN - f32(k);
    let h = hash22(vec2f(n, 91.0));
    let c0 = vec2f((h.x - 0.5) * ar * 1.6, 0.66 + 0.24 * h.y);
    let th = (hash21(vec2f(n, 5.0)) - 0.5) * 0.7;
    let dir = vec2f(cos(th), sin(th));
    let bead = oilColor(labelFor(HATS, n));
    for (var i = 0; i < 8; i++) {
      let hi = hash22(vec2f(n, f32(i) + 0.5));
      let bc = c0 + dir * (f32(i) - 3.5 + hi.x) * 0.07 + vec2f(-dir.y, dir.x) * (hi.y - 0.5) * 0.07;
      let rel = (p - bc) / max(0.012, 2.0 * px);
      // A point of light with a four-way sparkle.
      let star = exp(-dot(rel, rel) * 2.0)
        + 0.35 * (exp(-abs(rel.y) * 5.0 - rel.x * rel.x * 0.08) + exp(-abs(rel.x) * 5.0 - rel.y * rel.y * 0.08));
      c += bead * star * e * 1.4;
    }
  }

  // ---- SNARE: the flash of the cut, gone at once ----------------------------
  for (var k = 0; k < 4; k++) {
    let a = G.snare_ages[k];
    if (a > 0.2) {
      continue;
    }
    let cl = cutLine(uSnareN - f32(k), ar);
    let rel = p - cl.xy;
    let along = dot(rel, cl.zw);
    let s = dot(rel, vec2f(-cl.w, cl.z));
    let taper = max(1.0 - along * along / 0.64, 0.0);
    let wid = max(0.005, px);
    c += oilColor(labelFor(SNARE, uSnareN - f32(k))) * 3.5 * hot * snareEnv(k) * taper * (exp(-abs(s) / wid) + 0.25 * exp(-abs(s) / (6.0 * wid)));
  }

  // ---- the projector -------------------------------------------------------
  let lamp = 0.5 + 0.9 * exp(-dot(p0 - lc, p0 - lc) * 0.42);
  let vig = sstep(2.1, 1.05, length(p0 * vec2f(0.8, 1.0)));
  return c * vec3f(1.0, 0.96, 0.9) * lamp * vig;
}
