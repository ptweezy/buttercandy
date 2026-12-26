// Marcus's Duel: two stick figures of light fight in a dark cube, and every
// blow lands on a drum hit.
//
// We look straight into the cube. Its walls, floor and ceiling are tiled
// with facets, and in an opening in its back wall floats a smaller cube,
// with a smaller one again in the back of that. What the music was a moment
// ago is written on the facets and flows out from the innermost cube toward
// us, low notes down the middle of each face and high ones at its corners,
// so the room is a tunnel of the last few seconds of sound; and its color is
// the chord's, the new color sweeping out through the facets when the chord
// changes. The fighters are drawn in two tints of the palette, one with a
// filled head and the other with a ring for one.
//
// The fight is choreographed ahead of the music (see src/gfx/duel.rs, and
// kata.rs for the moves): each blow's wind-up starts early enough for its
// fist, foot or blade to arrive as the drum sounds, and what arrives for a
// hit that never comes lands dark. With every phrase of eight bars, and on
// a drop, the whole room rolls a quarter turn while the fighters are in the
// air, the cubes within following one after another, and they come down on
// what was a wall. A fighter that leaps, dashes or is sent flying leaves a
// few fading pictures of itself behind it.
//
// The room bumps with the low end. Its sides lean outward from the plane the
// fighters are in to its back wall, which grows with them: pushed by each
// kick, and held out by the bass line for as long as it plays. Nothing
// moves where the fighters are, so their floor and the walls they spring
// from stay under their feet.
//
// The five voices (see preset_header.wgsl):
//
//   voice  what it does                         where                color
//   -----  -----------------------------------  -------------------  ------
//   KICK   the leader's blow lands on it: a     where the blow       KICK
//          ring of light pushes out from the    lands, and every rib
//          contact, and the ribs of the whole   of the room, from
//          room swell, the back ones first;     the back outward;
//          and the room bumps, its sides        the room behind the
//          pushed outward and then the cubes    fighters, and the
//          within, each a moment later          cubes within
//   SNARE  the other's answer lands on it, or   across the contact;  SNARE
//          the two strike at once and meet: a   and the four long
//          straight crack of light across the   edges of the room
//          blow, and the room's long edges
//          flash
//   HATS   a fighter flicks a hand, and a       the fists; and the   HATS
//          spark jumps from it; tiny facets     upper walls and the
//          glint                                ceiling
//   BASS   the floor fills with light, more     the floor, whichever BASS
//          of its facets the more bass there    face is lowest; and
//          is, and the room stays pushed out    the room behind the
//          for as long as the bass line holds   fighters
//   TUNE   a mote flies in to the cube at the   the cube in the      TUNE
//          back for each note, and it turns     middle at the back,
//          and its frame rings; it rides up     higher as the pitch
//          and down with the pitch              climbs

// The table (see duel.rs, where a test holds these to the driver's).
const FIGHTER: i32 = 128;
const AT_BODY: i32 = 14;
const AT_BLADE: i32 = 15;
const AT_LOOK: i32 = 16;
const AT_BOX: i32 = 17;
const AT_TRAIL: i32 = 18;
const AT_GHOSTS: i32 = 32;
const GHOST: i32 = 16;
const FX_AT: i32 = 256;
const ORB_AT: i32 = 320;
const MOTE_AT: i32 = 336;
const HEAD_R: f32 = 0.052;
const RING: f32 = 0.0;
const CRACK: f32 = 1.0;
const SPARKS: f32 = 2.0;
const BURST: f32 = 3.0;
const DUST: f32 = 4.0;
const SLAM: f32 = 5.0;
const IMPACT: f32 = 6.0;

// The room is 2 across, and the fighters are in the plane half way into it.
// SCALE: how big a unit of it is on the screen there (1 is half the screen's
// height). EYE: how far the eye is from that plane; EYE_Y: how high it is, a
// little under the middle of the room, so that the floor the fight is on is
// near the bottom of the picture.
const SCALE: f32 = 1.12;
const EYE: f32 = 1.12;
const EYE_Y: f32 = -0.19;
// The cubes within: half their size, and how far in their fronts are.
const R1: f32 = 0.36;
const Z1: f32 = 1.3;
const R2: f32 = 0.13;
const Z2: f32 = 2.12;
// The back of the innermost.
const ZMAX: f32 = 2.38;
// The opening in a back wall, as a share of the wall.
const OPEN: f32 = 0.66667;
// How fast what was heard flows out along the walls, in room units a
// second, and in rows of the history to a unit.
const FLOW: f32 = 1.5;
const ROWS: f32 = 40.0;
// How far the low end pushes the room out at its back wall, as a share of
// its size: a kick at its hardest, and the bass line at its fullest. And how
// long after the cube round it each cube within is pushed.
const BUMP: f32 = 0.10;
const SWELL: f32 = 0.05;
const BUMP_WAIT: f32 = 0.04;

// A pixel, in room units at the fighters' plane.
var<private> px: f32;
// How far each cube is pushed out just now (see cubeBump).
var<private> bumped: vec3f;

// `v` turned counterclockwise by `a`.
fn turned(v: vec2f, a: f32) -> vec2f {
  let c = cos(a);
  let s = sin(a);
  return vec2f(v.x * c - v.y * s, v.x * s + v.y * c);
}

fn segDist(p: vec2f, a: vec2f, b: vec2f) -> f32 {
  let pa = p - a;
  let ba = b - a;
  let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-9), 0.0, 1.0);
  return length(pa - ba * h);
}

// A line of half-width w, a pixel soft.
fn stroke(d: f32, w: f32) -> f32 {
  return 1.0 - smoothstep(max(w - px, 0.0), w + px, d);
}

fn glow(d: f32, r: f32) -> f32 {
  return exp(-d * d / (r * r));
}

// ---- The room ---------------------------------------------------------------

fn cubeR(k: i32) -> f32 {
  if (k == 0) { return 1.0; }
  if (k == 1) { return R1; }
  return R2;
}
fn cubeZ(k: i32) -> f32 {
  if (k == 0) { return -1.0; }
  if (k == 1) { return Z1; }
  return Z2;
}
// How far each has rolled: the room, then the cubes within, each later than
// the last; and the middle one turns with the tune's notes.
fn cubeTurn(k: i32) -> f32 {
  if (k == 0) { return uDrive[0].x; }
  if (k == 1) { return uDrive[0].y + uDrive[1].y; }
  return uDrive[0].w - 0.5 * uDrive[1].y;
}
// Where each is, across the room: the two within ride the tune's pitch.
fn cubeAt(k: i32) -> vec2f {
  if (k == 0) { return vec2f(0.0); }
  return vec2f(0.0, uDrive[1].x);
}
// How far each is pushed out just now, as a share of its size. The KICK
// pushes all three: the room at once, and each cube within a moment after
// the one round it, and by a greater share, being smaller. And the room
// stays as far out as the BASS line is full.
fn cubeBump(k: i32) -> f32 {
  let wait = BUMP_WAIT * f32(k);
  var push = 0.0;
  for (var i = 0; i < 4; i++) {
    push += hitEnv(G.kick_ages[i] - wait, G.kick_hits[i], 0.06, 0.2);
  }
  push = min(push, 1.2) * BUMP * (1.0 + 0.25 * f32(k));
  if (k == 0) {
    push += SWELL * uBassLine * mix(0.5, 1.0, uReact);
  }
  return push;
}

// One facet of a tiled face, from a point's cell coordinates: its center
// (in cells), two numbers of its own, how far across it the point is, how
// much of an edge line the point is on, and how much of a rib (a line
// across the tunnel).
struct Facet {
  cen: vec2f,
  h: vec2f,
  shade: f32,
  line: f32,
  rib: f32,
  ribDist: f32,
}

fn facetAt(g: vec2f, pxc: vec2f, seed: f32) -> Facet {
  var origin = floor(g);
  var f = g - origin;
  var size = 1.0;
  let grain = max(pxc.x, pxc.y);
  // Some cells are cut in four, and some of those again: none finer than
  // can be seen.
  for (var level = 0; level < 2; level++) {
    if (grain * 2.0 / size > 0.09) {
      break;
    }
    if (hash21(origin * 1.7 + seed * 13.1 + f32(level) * 5.3) < 0.48) {
      break;
    }
    let sub = floor(f * 2.0);
    size *= 0.5;
    origin += sub * size;
    f = f * 2.0 - sub;
  }
  let h = hash22(origin * 3.1 + seed * 7.7 + 0.3);
  // Each is cut corner to corner, one way or the other.
  let flip = h.x > 0.5;
  let dg = select(f.x + f.y - 1.0, f.x - f.y, flip);
  let side = step(0.0, dg);
  let off = select(vec2f(-0.17, -0.17), vec2f(-0.17, 0.17), flip) * (1.0 - 2.0 * side);
  var fc: Facet;
  fc.cen = origin + (vec2f(0.5) + off) * size;
  fc.h = fract(h + side * vec2f(0.37, 0.61));
  // (Lighter toward its corner or toward its long edge, as it happens.)
  fc.shade = mix(abs(dg), 1.0 - abs(dg), step(0.5, fract(fc.h.y * 7.3)));
  // Its edges, each as wide as a pixel is there.
  let ex = min(f.x, 1.0 - f.x) * size;
  let ey = min(f.y, 1.0 - f.y) * size;
  let ed = abs(dg) * 0.7071 * size;
  let wx = max(pxc.x * 1.2, 0.009);
  let wy = max(pxc.y * 1.2, 0.009);
  let lx = 1.0 - smoothstep(0.0, wx, ex);
  let ly = 1.0 - smoothstep(0.0, wy, ey);
  let ld = 1.0 - smoothstep(0.0, 0.7 * (wx + wy), ed);
  let fine = 1.0 - smoothstep(0.2, 0.55, grain);
  fc.line = max(max(lx, ly), ld * 0.7) * fine;
  let gx = g.x - floor(g.x);
  fc.ribDist = min(gx, 1.0 - gx);
  fc.rib = (1.0 - smoothstep(0.0, wx * 1.3, fc.ribDist)) * (1.0 - smoothstep(0.5, 1.2, pxc.x));
  return fc;
}

// The light of a facet whose center is `t` along the tunnel from the back
// of the innermost cube and `across` from the middle of its face (0) to a
// corner (1). `low`: how much it is the floor. `high`: how high on the
// screen. `g`: the point's cell coordinates, for the glints.
fn facetLight(fc: Facet, t: f32, across: f32, low: f32, high: f32, g: vec2f, pxc: vec2f) -> vec3f {
  // What sounded when this facet's part of the flow set out. Each facet
  // lights at a loudness of its own: the louder, the more of them.
  let heard = histRow(0.012 + 0.42 * across * across, uHistHead - t * ROWS);
  let bar = 0.3 + 0.55 * fc.h.x;
  let lit = sstep(bar, bar + 0.14, heard) * mix(0.5, 1.0, uReact);
  // The chord's color down the middle of each face, running on round the
  // palette toward its corners and toward us; the new chord's as far out
  // as it has come.
  let reached = uChordHeld * FLOW - t;
  let root = mix(uChordWasRoot, uChordRoot, step(0.0, reached));
  let sure = sstep(0.12, 0.45, uChordSure);
  let hue = mix(0.6 + 0.25 * uPitch, root / 12.0, sure) + 0.2 * across + 0.05 * t + 0.1 * (fc.h.y - 0.5);
  let base = palOf(hue, fc.h.y);
  // Dark, its edges faintly drawn; lit, a pane of dim light with bright
  // edges.
  var col = base * (0.003 + lit * (0.02 + 0.15 * heard * heard) * (0.4 + 0.6 * fc.shade));
  col += palOf(hue + 0.06, fc.h.y) * fc.line * (0.05 + 0.03 * uEnergy + 0.4 * lit * heard);
  // (The front of a new chord's color, as it sweeps out.)
  let front = exp(-pow(reached / 0.1, 2.0)) * (1.0 - smoothstep(1.6, 2.6, uChordHeld)) * sure;
  col += pal(uChordRoot / 12.0 + 0.2 * across) * front * (0.05 + 0.4 * fc.line);

  // KICK: the ribs swell, those at the back first.
  var kick = 0.0;
  var ribs = vec3f(0.0);
  let wait = max(t - 0.6, 0.0) / 9.0;
  for (var k = 0; k < 4; k++) {
    let e = hitEnv(G.kick_ages[k] - wait, G.kick_hits[k], 0.06, 0.2);
    kick += e;
    ribs += kickCol(k) * e;
  }
  ribs *= min(1.2 / max(kick, 1e-4), 1.0);
  kick = min(kick, 1.2);
  let swell = exp(-pow(fc.ribDist / (0.03 + 0.09 * kick), 2.0)) * (1.0 - smoothstep(0.5, 1.2, pxc.x));
  col += ribs * (fc.rib * 0.9 + swell * 0.22);

  // BASS: the floor fills, more of its facets the more bass there is.
  let bass = uBassLine * mix(0.5, 1.0, uReact);
  let fill = sstep(1.0 - 1.15 * bass - 0.12, 1.0 - 1.15 * bass + 0.12, fc.h.x);
  col += bassCol() * low * bass * fill * ((0.03 + 0.16 * fc.shade) + 0.3 * fc.line);

  // HATS: tiny glints, on the upper faces.
  if (high > 0.01) {
    let gg = g * 4.0;
    let id = floor(gg);
    let ff = abs(gg - id - 0.5);
    let wide = 0.1 + 2.0 * max(pxc.x, pxc.y);
    let spark = 1.0 - smoothstep(0.4 * wide, wide, ff.x + ff.y);
    var hats = vec3f(0.0);
    for (var k = 0; k < 4; k++) {
      let pick = hash21(id * 0.73 + (uHatN - f32(k)) * 3.17);
      if (pick >= 0.93) {
        hats += hatCol(k) * hatEnv(k);
      }
    }
    col += hats * spark * high * 3.0 * (1.0 - smoothstep(0.06, 0.2, max(pxc.x, pxc.y)));
  }
  return col;
}

// The room and the cubes within it, at a point of the screen.
fn duelRoom(q: vec2f) -> vec3f {
  var col = vec3f(0.0);
  let eye = vec2f(0.0, EYE_Y);
  let high = sstep(-0.15, 0.75, q.y);
  for (var k = 0; k < 3; k++) {
    // Half its size as it was built, and as it is just now. A cube within
    // is pushed out all over. The room is pushed out behind the fighters
    // only, its sides leaning outward from their plane to the back wall, by
    // `lean` for each unit of depth: so what they stand on, and the walls
    // where they spring from them, are never moved.
    let R0 = cubeR(k);
    let Rh = select(R0 * (1.0 + bumped[k]), R0, k == 0);
    let lean = select(0.0, bumped.x * EYE, k == 0);
    let zf = cubeZ(k);
    let ang = cubeTurn(k);
    // The ray's place across the cube at a depth d (1 at the fighters'
    // plane) is a * d - b, in the cube's own frame.
    let a = turned(q - eye, -ang);
    let b = turned(cubeAt(k) - eye, -ang);
    var dx = 1e9;
    var dy = 1e9;
    if (abs(a.x) > 1e-6) { dx = (b.x + Rh * sign(a.x)) / a.x; }
    if (abs(a.y) > 1e-6) { dy = (b.y + Rh * sign(a.y)) / a.y; }
    var dw = min(dx, dy);
    // (Half its size where the ray meets a side.)
    var R = Rh;
    if (lean > 0.0 && dw > 1.0) {
      dx = 1e9;
      dy = 1e9;
      if (abs(a.x) > lean + 1e-6) { dx = (b.x * sign(a.x) + Rh - lean) / (abs(a.x) - lean); }
      if (abs(a.y) > lean + 1e-6) { dy = (b.y * sign(a.y) + Rh - lean) / (abs(a.y) - lean); }
      dw = min(dx, dy);
      R = Rh + lean * (dw - 1.0);
    }
    let db = (EYE + zf + 2.0 * R0) / EYE;
    let n = select(3.0, select(4.0, 6.0, k == 0), k < 2);
    let seed = f32(k) * 5.0;
    if (dw < db) {
      // A side of it.
      let l = (a * dw - b) / R;
      let onX = dx < dy;
      let lat = select(l.x, l.y, onX);
      let z = EYE * (dw - 1.0);
      let along = clamp((z - zf) / (2.0 * R0), 0.0, 1.0);
      // Which side, and where that is on the screen.
      let nl = select(vec2f(0.0, sign(l.y)), vec2f(sign(l.x), 0.0), onX);
      let ns = turned(nl, ang);
      let low = sstep(0.55, 0.92, -ns.y) * select(0.0, 1.0, k == 0);
      let face = select(select(1.0, 3.0, nl.y > 0.0), select(0.0, 2.0, nl.x > 0.0), onX);
      let g = vec2f(along * n, (lat * 0.5 + 0.5) * n);
      let pxc = vec2f(px * EYE * dw * dw * n / (2.0 * R * R0), px * dw * n / (2.0 * R));
      let fc = facetAt(g, pxc, seed + face);
      let t = ZMAX - (zf + 2.0 * R0 * fc.cen.x / n) + 0.5 * R0;
      let across = abs(fc.cen.y / n * 2.0 - 1.0);
      col = facetLight(fc, t, across, low, high, g, pxc);
      // The long edges, where two sides meet: scenery, and the SNARE's.
      let edge = (1.0 - abs(lat)) * R / dw;
      let line = stroke(edge, 0.004);
      col += pal(0.3 + 0.1 * f32(k)) * line * 0.2;
      if (k == 0) {
        col += snareLit() * (line * 2.4 + glow(edge, 0.03) * 0.5);
      } else if (k == 1) {
        col += noteLit() * (line * 1.6 + glow(edge, 0.012) * 0.5);
      }
      // (Dimmer toward the eye, so the fighters stand out of it.)
      col *= mix(0.55, 1.0, sstep(-0.9, 0.6, z));
      break;
    }
    // Its back wall.
    let Rb = Rh + lean * (db - 1.0);
    let l = (a * db - b) / Rb;
    let r = max(abs(l.x), abs(l.y));
    if (k < 2 && r < OPEN) {
      // Through the opening: the next cube, or the dark round it.
      let Rn = cubeR(k + 1) * (1.0 + bumped[k + 1]);
      let df = (EYE + cubeZ(k + 1)) / EYE;
      let ln = turned((q - eye) * df + eye - cubeAt(k + 1), -cubeTurn(k + 1)) / Rn;
      let rn = max(abs(ln.x), abs(ln.y));
      if (rn < 1.0) {
        continue;
      }
      let off = (rn - 1.0) * Rn / df;
      col = pal(0.35) * 0.02 * glow(off, 0.05);
      // Its frame: scenery; and, for the middle cube, the TUNE's.
      let frame = stroke(off, 0.004);
      col += pal(0.3 + 0.1 * f32(k + 1)) * frame * 0.25;
      if (k == 0) {
        var ring = vec3f(0.0);
        for (var i = 0; i < 4; i++) {
          let age = G.note_ages[i];
          let outward = 0.5 * (1.0 - exp(-age * 5.0)) * Rn / df;
          ring += noteCol(i) * (exp(-pow((off - outward) / 0.012, 2.0)) * exp(-age / 0.3) * G.note_hits[i] * step(age, 2.0));
        }
        col += noteLit() * (frame * 1.8) + ring * mix(0.4, 1.0, uReact);
      }
      break;
    }
    let g = (l * 0.5 + 0.5) * 6.0;
    let pxc = vec2f(px * db * 6.0 / (2.0 * Rb));
    let fc = facetAt(g, pxc, seed + 4.0);
    let c = fc.cen / 6.0 * 2.0 - 1.0;
    let rc = max(abs(c.x), abs(c.y));
    let t = ZMAX - (zf + 2.0 * R0) + 0.5 * R0 * rc;
    col = facetLight(fc, t, min(abs(c.x), abs(c.y)) / max(rc, 1e-3), 0.0, high, g, pxc);
    // The rim of the wall and of its opening.
    let rim = min(1.0 - r, select(9.0, abs(r - OPEN), k < 2)) * Rb / db;
    col += pal(0.3 + 0.1 * f32(k)) * stroke(rim, 0.004) * 0.22;
    if (k == 2) {
      // The heart of it all glows with the music.
      col += pal(0.1 + 0.25 * uPitch) * (0.05 + 0.5 * uLevel) * (1.0 - 0.6 * rc);
    }
    break;
  }
  return col;
}

// ---- The fighters -----------------------------------------------------------

fn joint(base: i32, i: i32) -> vec2f {
  return driveData(base + i).xy;
}

// How far p is from a figure whose joints begin at entry `base`: from its
// nearer lines, its farther ones (the arm and leg on the far side of it),
// and the middle of its head.
fn figureDist(p: vec2f, base: i32) -> vec3f {
  let hip = joint(base, 0);
  let chest = joint(base, 1);
  let neck = joint(base, 2);
  let head = joint(base, 3);
  let up = head - neck;
  let chin = head - up * (HEAD_R / max(length(up), 1e-4));
  var near = segDist(p, hip, chest);
  near = min(near, segDist(p, chest, neck));
  near = min(near, segDist(p, neck, chin));
  let e0 = joint(base, 4);
  near = min(near, segDist(p, neck, e0));
  near = min(near, segDist(p, e0, joint(base, 5)));
  let k0 = joint(base, 8);
  let a0 = joint(base, 9);
  near = min(near, segDist(p, hip, k0));
  near = min(near, segDist(p, k0, a0));
  near = min(near, segDist(p, a0, joint(base, 10)));
  let e1 = joint(base, 6);
  var far = segDist(p, neck, e1);
  far = min(far, segDist(p, e1, joint(base, 7)));
  let k1 = joint(base, 11);
  let a1 = joint(base, 12);
  far = min(far, segDist(p, hip, k1));
  far = min(far, segDist(p, k1, a1));
  far = min(far, segDist(p, a1, joint(base, 13)));
  return vec3f(near, far, length(p - head));
}

fn inBox(p: vec2f, box: vec4f, pad: f32) -> bool {
  return p.x > box.x - pad && p.y > box.y - pad && p.x < box.z + pad && p.y < box.w + pad;
}

// The light of the lights (rings, cracks, sparks and the rest) at p.
fn duelLights(p: vec2f) -> vec3f {
  var col = vec3f(0.0);
  let count = i32(uDrive[2].x);
  let react = mix(0.6, 1.0, uReact);
  for (var i = 0; i < count; i++) {
    let a = driveData(FX_AT + 2 * i);
    let b = driveData(FX_AT + 2 * i + 1);
    let kind = a.x;
    let d = p - a.yz;
    let r = length(d);
    let age = a.w;
    let size = b.x * react;
    if (r > 1.6 * size + 0.5 && kind != SLAM) {
      continue;
    }
    // (b.w is the light's own number, for a shade of its own.)
    var c = palOf(0.12 + b.w, b.w) * 0.5;
    if (b.z >= 0.0) {
      c = shadeOf(i32(b.z + 0.5), b.w);
    }
    if (kind == RING || kind == BURST) {
      // A heavy push outward: out fast, then slowly, thinning as it goes.
      let u = age / select(0.55, 0.6, kind == BURST);
      let rad = size * (0.1 + 0.9 * (1.0 - exp(-age * 8.0)));
      let w = 0.008 + 0.035 * size * (1.0 - u);
      let ring = exp(-pow((r - rad) / w, 2.0)) * (1.0 - u) * (1.0 - u);
      let core = exp(-r * r / (0.0035 * size + 0.0005)) * exp(-age / 0.08);
      col += c * (ring * 2.4 + core * 3.2);
      if (kind == BURST) {
        col += c * exp(-r * r / max(rad * rad * 0.45, 1e-4)) * exp(-age / 0.13) * 1.6;
      }
    } else if (kind == IMPACT) {
      // A blow that lands: a flash where it lands, gone at once; a ring out
      // from it, quick and short; and splinters of light thrown on the way
      // the blow was going.
      let u = age / 0.4;
      let rad = 0.02 + 0.55 * size * (1.0 - exp(-age * 14.0));
      let w = 0.006 + 0.03 * size * (1.0 - u);
      let ring = exp(-pow((r - rad) / w, 2.0)) * (1.0 - u) * (1.0 - u);
      let core = exp(-r * r / (0.012 * size + 0.0008)) * exp(-age / 0.05);
      col += c * (ring * 2.2 + core * 4.5);
      let fade = exp(-age / 0.09);
      for (var s = 0; s < 7; s++) {
        let h = hash22(vec2f(b.w * 91.7 + f32(s) * 3.3, f32(s) * 1.9 + b.w * 17.0));
        let ang = b.y + (h.x - 0.5) * 2.4;
        let dir = vec2f(cos(ang), sin(ang));
        let reach = size * (0.35 + 0.75 * h.y) * (1.0 - exp(-age * 18.0));
        col += c * stroke(segDist(d, dir * reach * 0.45, dir * reach), 0.004) * fade * 2.4;
      }
    } else if (kind == CRACK) {
      // A crack: straight, at once, and gone.
      let dir = vec2f(cos(b.y), sin(b.y));
      let along = dot(d, dir);
      let across = dot(d, vec2f(-dir.y, dir.x));
      let fade = exp(-age / 0.06);
      let half_ = size * (0.45 + 0.55 * min(age / 0.025, 1.0));
      let taper = 1.0 - smoothstep(0.0, half_, abs(along));
      let line = exp(-pow(across / (0.003 + 0.012 * fade * taper), 2.0)) * taper;
      // (And a shorter one across it.)
      let line2 = exp(-pow(along / (0.003 + 0.008 * fade), 2.0)) * (1.0 - smoothstep(0.0, half_ * 0.35, abs(across)));
      col += c * (line * 3.4 + line2 * 2.0) * fade;
    } else if (kind == SPARKS) {
      if (r > 0.3) {
        continue;
      }
      let fade = exp(-age / 0.1);
      col += c * exp(-r * r / 0.0005) * exp(-age / 0.04) * 2.5;
      for (var s = 0; s < 6; s++) {
        let h = hash22(vec2f(b.w * 91.7 + f32(s) * 3.3, f32(s) * 1.9 + b.w * 17.0));
        let ang = TAU * h.x;
        let dir = vec2f(cos(ang), sin(ang) * 0.8 + 0.25);
        let reach = size * (0.05 + 0.16 * h.y) * (1.0 - exp(-age * 14.0));
        let head = dir * reach;
        let tail = dir * reach * 0.55;
        col += c * stroke(segDist(d, tail, head), 0.0035) * fade * 2.2;
      }
    } else if (kind == DUST) {
      let u = age / 0.5;
      for (var s = 0; s < 4; s++) {
        let h = hash22(vec2f(b.w * 51.3 + f32(s) * 2.1, f32(s) * 4.7));
        var at = vec2f((h.x - 0.5) * 0.22 * (0.4 + u), 0.02 + u * (0.05 + 0.08 * h.y));
        // (Off a wall, it comes out into the room.)
        if (abs(a.y) > 0.9) {
          at.x = -sign(a.y) * abs(at.x) * 1.6;
        }
        let rad = 0.012 + 0.03 * u;
        col += c * glow(length(d - at), rad) * (1.0 - u) * 0.5 * size;
      }
    } else if (kind == SLAM) {
      // Along the floor both ways from where it came down.
      let u = age / 0.8;
      let outward = 0.08 + size * 1.5 * (1.0 - exp(-age * 3.5));
      let dxf = abs(abs(d.x) - outward);
      let up = max(d.y, 0.0);
      let flare = exp(-pow(dxf / (0.012 + 0.03 * (1.0 - u)), 2.0)) * exp(-up / (0.03 + 0.22 * size * (1.0 - u))) * step(-0.01, d.y);
      let floor_ = exp(-pow(d.y / 0.006, 2.0)) * step(abs(d.x), outward) * (0.35 + 0.65 * abs(d.x) / outward);
      col += c * (flare * 2.6 + floor_ * 1.6) * (1.0 - u) * (1.0 - u);
    }
  }
  return col;
}

fn scene(uv: vec2f) -> vec3f {
  px = 2.0 / (uRes.y * SCALE);
  bumped = vec3f(cubeBump(0), cubeBump(1), cubeBump(2));
  let p = aspect(uv) / SCALE + vec2f(0.0, EYE_Y);
  var col = duelRoom(p);

  // The motes on their way to the cube at the back, for the tune's notes:
  // scenery until they arrive.
  let motes = i32(uDrive[2].z);
  let far = (EYE + Z1) / EYE;
  for (var i = 0; i < motes; i++) {
    let m = driveData(MOTE_AT + i);
    let at = (m.xy - vec2f(0.0, EYE_Y)) / far + vec2f(0.0, EYE_Y);
    let d = length(p - at);
    col += palOf(0.5, 7.0 * m.w) * (glow(d, 0.007) * 1.1 + glow(d, 0.03) * 0.12) * sstep(0.0, 0.15, m.z);
  }

  // What the lights throw on the room, then the fighters over it.
  let level = 1.0 - smoothstep(0.02, 0.2, abs(sin(uDrive[0].x * 2.0)));
  for (var k = 0; k < 2; k++) {
    let base = k * FIGHTER;
    let body = driveData(base + AT_BODY);
    let look = driveData(base + AT_LOOK);
    let box = driveData(base + AT_BOX);
    let tint = pal(select(0.06, 0.55, k == 1));
    let shown = body.y;
    // After-images.
    let ghosts = i32(look.z);
    for (var g = 0; g < ghosts; g++) {
      let gb = base + AT_GHOSTS + g * GHOST;
      if (inBox(p, driveData(gb + 15), 0.02)) {
        let d = figureDist(p, gb);
        let age = driveData(gb + 14).x;
        let a = 1.0 - age / 0.3;
        let line = max(stroke(d.x, 0.006), stroke(abs(d.z - HEAD_R), 0.006));
        col += tint * line * a * a * 0.4;
      }
    }
    // Its reflection in the floor, toward us.
    if (p.y < -1.0 && level > 0.0) {
      let m = vec2f(p.x, -2.0 - p.y);
      if (inBox(m, box, 0.02)) {
        let d = figureDist(m, base);
        let line = max(stroke(min(d.x, d.y), 0.012), stroke(abs(d.z - HEAD_R), 0.011));
        col += tint * line * 0.3 * level * shown * exp(-(-1.0 - p.y) / 0.12);
      }
    }
    if (!inBox(p, box, 0.12)) {
      continue;
    }
    // The path of the limb it struck with.
    let trail = i32(look.y);
    var swish = 0.0;
    for (var i = 0; i + 1 < trail; i++) {
      let a = driveData(base + AT_TRAIL + i);
      let b = driveData(base + AT_TRAIL + i + 1);
      if (a.w != b.w) {
        continue;
      }
      let fresh = 1.0 - min(b.z / 0.2, 1.0);
      let w = 0.002 + 0.012 * fresh * fresh;
      swish = max(swish, stroke(segDist(p, a.xy, b.xy), w) * fresh * fresh);
    }
    col += tint * swish * 0.9 * shown;

    let d = figureDist(p, base);
    let ring = abs(d.z - HEAD_R);
    let all = min(min(d.x, d.y), ring);
    // It stands out dark from what is behind it.
    col *= 1.0 - 0.8 * glow(all, 0.045) * shown;
    // Lines of light: a white-hot middle, the tint round it.
    let flash = exp(-body.z / 0.07);
    let near = max(stroke(d.x, 0.0105), stroke(ring, 0.0095));
    let hot = max(stroke(d.x, 0.004), stroke(ring, 0.0035));
    let farLine = stroke(d.y, 0.009) * (1.0 - near);
    var light = tint * (near * 1.5 + farLine * 0.7 + glow(all, 0.035) * 0.3);
    light += vec3f(1.0) * (hot * (0.9 + 2.0 * flash) + stroke(d.y, 0.003) * 0.25 + near * flash * 0.8);
    // One of the two has a filled head, the other a ring for one.
    if (k == 0) {
      light += tint * stroke(d.z, HEAD_R) * 0.55;
    }
    // Its blade.
    if (look.x > 0.02) {
      let blade = driveData(base + AT_BLADE);
      let db = segDist(p, blade.xy, blade.zw);
      light += (vec3f(1.0) * stroke(db, 0.0035) * 1.6 + tint * (stroke(db, 0.009) * 1.4 + glow(db, 0.03) * 0.4)) * look.x;
    }
    // What it gathers to throw.
    if (body.w > 0.01) {
      let hands = 0.5 * (joint(base, 5) + joint(base, 7));
      light += tint * glow(length(p - hands), 0.07) * body.w * 0.9;
    }
    // Its feet light the floor a little.
    for (var i = 0; i < 2; i++) {
      let foot = joint(base, 9 + 3 * i);
      let on = 1.0 - smoothstep(0.02, 0.07, foot.y + 1.0);
      light += tint * 0.1 * on * glow(p.x - foot.x, 0.07) * exp(-abs(p.y + 1.0) / 0.012);
    }
    col += light * shown;
  }

  // The blasts in flight: scenery until they land.
  let orbs = i32(uDrive[2].y);
  for (var i = 0; i < orbs; i++) {
    let o = driveData(ORB_AT + 2 * i);
    let w = driveData(ORB_AT + 2 * i + 1);
    let d = p - o.xy;
    let r = length(d);
    let size = max(o.z, 0.002);
    let tail = segDist(p, o.xy, o.xy - w.xy * 0.22 * o.w);
    col += vec3f(1.0) * glow(r, size * 0.55) * 1.8 + pal(0.45) * (glow(r, size * 1.6) * 0.9 + glow(tail, size * 0.5) * 0.5 * o.w);
  }

  col += duelLights(p);
  return col;
}
