// Rock Candy: an endless fall between sugar crystals, every crystal with
// smaller crystals grown round it, and those with smaller ones again.
//
// The crystals come from one small rule applied over and over (a
// kaleidoscopic iterated function system): mirror space across two planes,
// turn it, enlarge it, and shift it. A crystal is drawn before each pass, so
// each pass adds four smaller copies of everything drawn so far, mirror
// images of one another in the frame of the crystal they grow round.
//
// One point, STAR, comes back to itself under the rule, and close to it a
// pass is nothing but "enlarge and turn about STAR". So what lies round STAR
// is the same at every scale, and the picture is drawn in a frame that falls
// towards it: after one unit of the fall everything is SC times the size and
// has turned THETA about AXIS, which is the picture the fall began with.
// Every point looked at is first brought, by whole steps of that enlarging
// and turning, into one shell round STAR (a factor of SC deep), and the rule
// is run from there. The numbers stay near 1 however long the fall lasts,
// and the fall has no seam because it is the same arithmetic one step on.
// What is drawn is that neighbourhood of STAR carried outward for ever as
// well as inward: there are always bigger crystals behind.
//
// SC sets how crowded the picture is. With four copies a pass, at 2 the
// small crystals would hide as much of the view at every size, and no ray
// would get through them; a little above 2 each size hides less than the
// last, there is open air to fall through, and a ray has less to step
// round, which is most of what the picture costs.
//
// The five voices (see preset_header.wgsl and fractal.wgsl). Depth is pitch,
// and here depth is the size of a crystal on screen, the biggest at depth 0:
//
//   voice  what it does                         where                colour
//   -----  -----------------------------------  -------------------  ------
//   KICK   a ring of light runs out from the    the biggest          KICK
//          centre through the big crystals      crystals, from the
//          (the kick's age is its radius), the  centre; the far end
//          light at the far end flares and      of the fall
//          shows through every facet turned to
//          it, and the fall is pushed on
//   SNARE  the edges crack with light           edges of the middle  SNARE
//          (snareEnv): where two facets meet,   sized crystals, in a
//          where one crystal grows out of       swath across the
//          another, and along the mirrors that  picture, a new one
//          twin them                            each hit
//   HATS   a tick (hatEnv): a scatter of the    the smallest         HATS
//          smallest crystals glints, a new      crystals, towards
//          scatter each tick                    the edge
//   BASS   the biggest crystals fill with       the biggest          BASS
//          light from their thickest part       crystals in the
//          outward, as far as uBassLine         lower part
//   TUNE   the crystals of one size light up    a band of sizes;     TUNE
//          inside, smaller ones as the pitch    smaller as the
//          rises (tuneBand), and a new note     pitch rises
//          plucks them brighter
//
// Scenery, in pal() colours and dimmer than anything a voice lights:
//
// - The sugar: clear crystals with cut corners. Each facet shows the light
//   that reaches the eye through the crystal (bent going in, tinted by how
//   much sugar it crossed, bent again coming out) and a little of what it
//   mirrors, so the facets turned towards the far end of the fall blaze and
//   the rest stay dim. A crystal's colour is its place in the order of
//   sizes, which the fall does not change.
// - Fullness (uEnergy): how far the eye reaches through the mist. A
//   breakdown closes in to the nearest crystals; a full mix shows the swarm.
// - Harmony (uHarmony): turns the palette.
// - Idle: no events and the voices' colours are put away; the fall goes on.
//
// Reactivity (uReact): the envelopes carry it. Besides them the fall, the
// camera's drift and the kick's ring are slower below 1, the kick's push is
// smaller, and the bass fills less of a crystal.
//
// The numbers below belong together: src/gfx/rock_candy.rs works the second
// group out again from the first and checks them, the camera's path with
// them.

// The rule: mirror x and y, turn THETA about AXIS, scale by SC.
const SC: f32 = 2.2;
const THETA: f32 = 2.2;
const AXIS: vec3f = vec3f(-0.6359987, 0.7419985, 0.2119996);
// The point the rule brings back to itself.
const STAR: vec3f = vec3f(0.70, 0.58, 0.75);
// One crystal: half its size along each of its axes, and two cuts across
// its corners (a normal in the mirrored octant, a distance from the centre).
const HB: vec3f = vec3f(0.46, 0.40, 0.74);
const NA: vec3f = vec3f(0.7071068, 0.7071068, 0.0);
const DA: f32 = 0.50;
const NB: vec3f = vec3f(0.5547002, 0.0, 0.8320503);
const DB: f32 = 0.76;
// Where the eye sits, in the falling frame (STAR is the origin there).
const CAM: vec3f = vec3f(-0.647, 0.741, -0.177);
// How far it drifts from there, along each axis.
const SWAY: f32 = 0.1;

// What follows from those. log(SC); the turn, and the turn times SC; the
// shift that brings STAR back to itself; the radius of the shell (inside it
// no mirror is crossed and the first crystal is not met); and the box that
// holds every crystal, in the first crystal's frame.
const LOGSC: f32 = 0.7884574;
const TURN: mat3x3f = mat3x3f(
  vec3f(0.0540387, -0.5782288, -0.8140831),
  vec3f(-0.9210306, 0.2860669, -0.2643261),
  vec3f(0.3857232, 0.7640793, -0.5171078),
);
const STEP: mat3x3f = mat3x3f(
  vec3f(0.1188851, -1.2721035, -1.7909827),
  vec3f(-2.0262674, 0.6293472, -0.5815174),
  vec3f(0.8485911, 1.6809744, -1.1376372),
);
const OFF: vec3f = vec3f(-1.1555723, 0.1552797, -3.1941959);
const R0: f32 = 0.3240773;
const KC: vec3f = vec3f(0.0000000, 0.0000000, 0.3019736);
const KE: vec3f = vec3f(1.5594289, 1.6948451, 1.0543338);

// Passes of the rule at most, steps along a ray at most, and how far the
// eye reaches (in the falling frame, where the eye is 1 from STAR).
const ITER: i32 = 16;
const MARCH: i32 = 80;
const FAR: f32 = 12.0;
// How much further than the room found a step along a ray goes.
const OVER: f32 = 1.3;
// A crystal smaller than this many pixels is not drawn. Above 1080 lines
// that is pixels of a picture 1080 high: a bigger picture shows the same
// crystals sharper, not smaller ones.
const CUT: f32 = 2.5;
// Nothing comes this near the eye, so a ray starts this far out
// (rock_candy.rs checks the eye's whole path).
const NEAR: f32 = 0.2;
// How wide the heart of the far end's light is.
const HALO: f32 = 0.13;

// How far the fall has come, less the whole steps.
var<private> gTau: f32;
// The light at the far end of the fall; the lamp behind the eye, where it
// is and its colour; and the way the bands of soft light run.
var<private> gEnd: vec3f;
var<private> gLamp: vec3f;
var<private> gKey: vec3f;
var<private> gBands: vec3f;

// How far outside one crystal the point a is (a mirrored into the first
// octant), the crystal grown to `g` of its full size. Never negative.
fn gem(a: vec3f, g: f32) -> f32 {
  let o = max(a - HB * g, vec3f(0.0));
  return max(length(o), max(dot(a, NA) - DA * g, dot(a, NB) - DB * g));
}

// How far x is from the crystals, at least. x is in the falling frame.
// `fine` says how small a crystal may be and still be drawn at x; one near
// that size is drawn part grown, so that crystals swell into the picture
// instead of appearing in it.
fn dist(x: vec3f, fine: f32) -> f32 {
  // Into the shell: e whole steps deeper than the frame.
  let l = -0.5 * log(max(dot(x, x), 1e-16)) / LOGSC;
  let e = floor(gTau + l) - gTau;
  let sc = exp(e * LOGSC);
  let ang = THETA * e;
  let ca = cos(ang);
  let sa = sin(ang);
  var p = STAR + (R0 * sc) * (x * ca + cross(AXIS, x) * sa + AXIS * (dot(AXIS, x) * (1.0 - ca)));
  let lim = fine / sc;
  // One over the size of this pass's frame beside the first's.
  var ik = 1.0;
  // No crystal of the shell's own is further than this; anything further
  // belongs to the next shell out, which the next step will find.
  var d = (SC - 1.0) * R0;
  for (var j = 0; j < ITER; j++) {
    let a = abs(p);
    d = min(d, gem(a, clamp(1.25 * lim * ik - 1.25, 0.0, 1.0)) * ik);
    p = STEP * vec3f(a.xy, p.z) - OFF;
    ik *= 1.0 / SC;
    if (ik * lim < 1.0) { break; }
    // Every finer crystal lies in the box KC +- KE of this pass's frame:
    // far enough outside it, none of them can be nearer.
    let out = max(abs(p - KC) - KE, vec3f(0.0));
    if (dot(out, out) * ik * ik > d * d) { break; }
  }
  return d / (R0 * sc);
}

struct Crystal {
  // Distance to it, and to the next nearest crystal.
  d: f32,
  d2: f32,
  // Its place in the order of sizes, counted from the falling frame: add
  // the fall for a number that stays with the crystal.
  lvl: f32,
  // Units of its own frame to one of the falling frame.
  k: f32,
  // The point in its own frame, and how far the crystal has grown.
  q: vec3f,
  g: f32,
  // Falling frame to its own: turns and mirrors.
  m: mat3x3f,
  // Distance to the nearest mirror it was copied across.
  seam: f32,
  // Which copy it is.
  id: f32,
}

// The same as dist(), keeping what the shading wants to know about the
// nearest crystal. Run once a pixel.
fn nearest(x: vec3f, fine: f32) -> Crystal {
  let l = -0.5 * log(max(dot(x, x), 1e-16)) / LOGSC;
  let e = floor(gTau + l) - gTau;
  let sc = exp(e * LOGSC);
  let ang = THETA * e;
  let ca = cos(ang);
  let sa = sin(ang);
  let t = 1.0 - ca;
  let u = AXIS;
  var m = mat3x3f(
    vec3f(t * u.x * u.x + ca, t * u.x * u.y + sa * u.z, t * u.x * u.z - sa * u.y),
    vec3f(t * u.x * u.y - sa * u.z, t * u.y * u.y + ca, t * u.y * u.z + sa * u.x),
    vec3f(t * u.x * u.z + sa * u.y, t * u.y * u.z - sa * u.x, t * u.z * u.z + ca),
  );
  let unit = R0 * sc;
  var p = STAR + unit * (m * x);
  let lim = fine / sc;
  var k = 1.0;
  var c: Crystal;
  c.d = 1e9;
  c.d2 = 1e9;
  var seam = 1e9;
  var id = 0.0;
  for (var j = 0; j < ITER; j++) {
    let a = abs(p);
    let g = clamp(1.25 * lim / k - 1.25, 0.0, 1.0);
    let b = gem(a, g) / k;
    if (b < c.d) {
      c.d2 = c.d;
      c.d = b;
      c.lvl = f32(j) + e;
      c.k = k * unit;
      c.q = p;
      c.g = g;
      c.m = m;
      c.seam = seam;
      c.id = id;
    } else {
      c.d2 = min(c.d2, b);
    }
    let s = vec3f(select(vec2f(-1.0), vec2f(1.0), p.xy >= vec2f(0.0)), 1.0);
    seam = min(seam, min(a.x, a.y) / k);
    // Nothing for the copy on the near side of both mirrors, so that the
    // name does not change when the shell does.
    id = id * 1.7 + dot(step(p.xy, vec2f(0.0)), vec2f(1.0, 2.0));
    m = TURN * mat3x3f(m[0] * s, m[1] * s, m[2] * s);
    p = STEP * vec3f(a.xy, p.z) - OFF;
    k *= SC;
    if (k > lim) { break; }
    let out = max(abs(p - KC) - KE, vec3f(0.0));
    if (dot(out, out) > c.d2 * c.d2 * k * k) { break; }
  }
  c.d /= unit;
  c.d2 /= unit;
  c.seam /= unit;
  return c;
}

// Where a ray from q along t, inside a crystal, leaves it: the facet's
// outward normal, and how far on.
fn leave(q: vec3f, t: vec3f, g: f32) -> vec4f {
  let ts = select(t, vec3f(1e-5), abs(t) < vec3f(1e-5));
  let reach = (sign(ts) * HB * g - q) / ts;
  var run = reach.z;
  var n = vec3f(0.0, 0.0, sign(ts.z));
  if (reach.x < run) {
    run = reach.x;
    n = vec3f(sign(ts.x), 0.0, 0.0);
  }
  if (reach.y < run) {
    run = reach.y;
    n = vec3f(0.0, sign(ts.y), 0.0);
  }
  // The cuts, in each octant they face.
  for (var i = 0; i < 4; i++) {
    let s = vec2f(f32(i & 1), f32(i >> 1)) * 2.0 - 1.0;
    let na = NA * vec3f(s, 1.0);
    let ua = dot(na, t);
    if (ua > 1e-5) {
      let r = (DA * g - dot(na, q)) / ua;
      if (r < run) {
        run = r;
        n = na;
      }
    }
    let nb = NB * vec3f(s.x, 1.0, s.y);
    let ub = dot(nb, t);
    if (ub > 1e-5) {
      let r = (DB * g - dot(nb, q)) / ub;
      if (r < run) {
        run = r;
        n = nb;
      }
    }
  }
  return vec4f(n, max(run, 0.0));
}

// The light that reaches x along d from the open air, for a facet to bend or
// mirror: windows of soft light all round with dark between them (it is the
// dark that makes a facet read as glass), the light at the far end of the
// fall, and the lamp.
fn sky(d: vec3f, x: vec3f) -> vec3f {
  let aim = max(dot(d, normalize(-x)), 0.0);
  let lit = max(dot(d, gLamp), 0.0);
  let u = dot(d, gBands);
  let win = sstep(0.1, 0.55, sin(u * 5.0 + 0.8) * sin(dot(d, gLamp) * 4.0 + 2.1));
  return pal(uHarmony + 0.5 + 0.2 * u) * (0.01 + 0.24 * win)
    + gEnd * (0.12 * pow(aim, 3.0) + 1.8 * pow(aim, 30.0))
    + gKey * (0.08 * pow(lit, 4.0) + 1.5 * pow(lit, 40.0));
}

// How much of the far end's light the mist throws at the eye along the
// first t of a ray: the light is at the origin, and the mist is lit by it
// as 1 / (HALO^2 + distance^2).
fn halo(ro: vec3f, rd: vec3f, t: f32) -> f32 {
  let m = dot(ro, rd);
  let c = sqrt(max(dot(ro, ro) - m * m, 0.0) + HALO * HALO);
  return (atan((t + m) / c) - atan(m / c)) / c;
}

fn scene(uv: vec2f) -> vec3f {
  let ps = aspect(uv);
  let px = 2.0 / uRes.y;

  // The fall: one unit is one pass of the rule. The kick is a push into it.
  let fall = (uTime * 0.033 + uPhase * 0.02) * fracPace() + 0.013 * fracAmp() * divePush();
  gTau = fract(fall);

  // The eye keeps its place in the falling frame, drifting a little, and
  // looks at the far end.
  let drift = uTime * fracPace();
  let ro = normalize(CAM + SWAY * vec3f(sin(drift * 0.113), sin(drift * 0.085 + 1.3), sin(drift * 0.069 + 2.1)));
  let fw0 = normalize(-ro);
  let rt0 = normalize(cross(fw0, vec3f(0.0, 0.0, 1.0)));
  let up0 = cross(rt0, fw0);
  let fw = normalize(fw0 + 0.12 * (rt0 * sin(drift * 0.075) + up0 * sin(drift * 0.097 + 0.7)));
  let rt = normalize(cross(fw, up0));
  let up = cross(rt, fw);
  let rd = normalize(fw * 1.35 + rt * ps.x + up * ps.y);
  gLamp = normalize(-fw * 0.45 + up * 0.75 - rt * 0.5);
  gKey = mix(vec3f(1.0), pal(uHarmony + 0.3), 0.25);
  gBands = normalize(up * 0.8 + rt * 0.6);

  // Fullness: how far the eye reaches through the mist.
  let full = mix(sstep(0.35, 0.9, uEnergy), 0.6, uIdle);
  let thick = mix(0.26, 0.13, full);
  // The light at the far end, which the kick flares.
  gEnd = pal(uHarmony + 0.1) * (0.75 + 0.35 * full) + voiceCol(KICK) * kickSum() * 1.6;

  // The march. A step goes OVER times as far as the room found allows,
  // which is safe while the room found where it lands reaches back to the
  // room it left. When it does not, something may have been stepped over:
  // back to where the plain step would have ended, and one plain step.
  let fine0 = length(HB) / (R0 * CUT * max(1.0, uRes.y / 1080.0) * px);
  var t = NEAR;
  var hit = false;
  var steps = 0.0;
  var fine = fine0;
  var over = OVER;
  var room = 0.0;
  var went = 0.0;
  for (var i = 0; i < MARCH; i++) {
    // What is further off, and dimmed by the mist, is drawn coarser.
    fine = fine0 / (t * (1.0 + 0.25 * t));
    let d = dist(ro + rd * t, fine);
    if (over > 1.0 && d + room < went) {
      t -= went - room;
      went = room;
      over = 1.0;
      continue;
    }
    // Within two pixels of a crystal is on it.
    if (d < t * px * 2.0) {
      hit = true;
      break;
    }
    over = OVER;
    room = d;
    went = d * over;
    t += went;
    steps += 1.0;
    if (t > FAR) { break; }
  }

  // At the very heart of the fall the room runs out with no crystal
  // there: that is not a hit.
  let x = ro + rd * t;
  var c: Crystal;
  if (hit) {
    c = nearest(x, fine);
    hit = c.d < 3.0 * t * px;
  }

  let mist = pal(uHarmony + 0.55) * 0.018;
  var col = mist;
  if (hit) {
    // A number that stays with the crystal as it falls past: whole.
    let order = round(c.lvl + fall);
    let size = length(HB) * c.g;

    // The facet under the eye. Its edges are bevelled a little, so that
    // they catch the light.
    let a = abs(c.q);
    let fb = a - HB * c.g;
    let fc = vec2f(dot(a, NA) - DA * c.g, dot(a, NB) - DB * c.g);
    let top = max(max(fb.x, max(fb.y, fb.z)), max(fc.x, fc.y));
    let bev = max(0.035 * size, 1.2 * t * px * c.k);
    let wb = max(fb - (top - bev), vec3f(0.0));
    let wc = max(fc - (top - bev), vec2f(0.0));
    let nl = normalize(sign(c.q) * (wb + NA * wc.x + NB * wc.y));
    let n = transpose(c.m) * nl;
    // 1 on an edge of the crystal, 0 a bevel's width in from it.
    let edge = sstep(0.0, 1.0, (wb.x + wb.y + wb.z + wc.x + wc.y - bev) / bev);

    // Through the crystal: bent going in, straight to the far side, bent
    // again coming out (or thrown back inside, where it would not get out).
    let rl = c.m * rd;
    let tl = refract(rl, nl, 1.0 / 1.5);
    let far = leave(c.q - nl * (0.002 * size), tl, c.g);
    var ol = refract(tl, -far.xyz, 1.5);
    if (dot(ol, ol) < 0.5) {
      ol = reflect(tl, far.xyz);
    }
    let od = transpose(c.m) * ol;
    let xe = x + (transpose(c.m) * (tl * far.w)) / c.k;
    // How much sugar the light crossed, in crystal sizes.
    let thick_in = far.w / max(size, 1e-6);
    // The far side's own edges show through.
    let qe = abs(c.q + tl * far.w);
    let eb = qe - HB * c.g;
    let ec = vec2f(dot(qe, NA) - DA * c.g, dot(qe, NB) - DB * c.g);
    let etop = max(max(eb.x, max(eb.y, eb.z)), max(ec.x, ec.y));
    let ew = max(eb - (etop - bev), vec3f(0.0));
    let ev = max(ec - (etop - bev), vec2f(0.0));
    let back = sstep(0.0, 1.0, (ew.x + ew.y + ew.z + ev.x + ev.y - bev) / bev);

    // Depth is pitch: 0 for a crystal half the picture high, 1 for one a
    // few pixels across.
    let rs = 0.6 * size / c.k / t * 1.35;
    let depth = clamp(log(0.5 / max(rs, 1e-5)) * 0.27, 0.0, 1.0);

    let base = pal(order * 0.21 + 0.09 * fract(c.id * 0.618) + uHarmony);
    let tint = mix(vec3f(1.0), base, 0.8);
    let facing = max(dot(n, -rd), 0.0);
    let fres = 0.04 + 0.96 * pow(1.0 - facing, 5.0);
    // Less light where the march was hard and where another crystal is
    // close by.
    let ao = (1.0 - 0.8 * steps / f32(MARCH)) * clamp(0.3 + 0.7 * c.d2 * c.k / (0.25 * size + 1e-6), 0.3, 1.0);

    let seen = sky(od, xe);
    let through = seen * pow(tint, vec3f(0.5 + 2.2 * thick_in));
    let diff = max(dot(n, gLamp), 0.0);
    // The light inside: more of it in the thick of a crystal, and near the
    // far end's light.
    let near = 1.0 / (1.0 + 0.7 * dot(x, x));
    let milk = base * (0.008 + 0.03 * diff + thick_in * (0.02 + 0.2 * near));
    // A facet turned to mirror the lamp flashes.
    let flash = gKey * pow(max(dot(reflect(rd, n), gLamp), 0.0), 90.0) * (0.25 + 0.75 * fres) * 0.9;
    var surf = (through * (1.0 - fres) + milk) * ao + sky(reflect(rd, n), x) * fres + flash;
    surf += (tint * 0.07 * back + mix(base, vec3f(1.0), 0.5) * 0.10 * edge) * ao;
    // The smallest crystals are kept dim: they are the hats' to light.
    surf *= mix(1.0, 0.75, sstep(0.6, 0.9, depth));

    // What a voice lights. The light is inside the crystal, as in a sheet
    // of glass lit from its rim: the facets stay clear, showing what they
    // showed before in the voice's colour, and the edges, near and far, are
    // where the light gets out.
    let inside = 0.05 + 1.6 * dot(seen, vec3f(0.333)) + 0.16 * thick_in * thick_in;
    let glow = (inside + 0.8 * edge + 0.6 * back + 0.5 * fres) * (0.35 + 0.65 * ao);

    // BASS: the biggest low crystals fill with light from their thickest
    // part outward.
    let weight = bassOn() * fracHeft();
    let low = sstep(0.75, -0.35, ps.y);
    let fill = sstep(1.5 - 1.3 * weight, 1.9 - 1.3 * weight, thick_in + 0.5 * facing) * sstep(0.0, 0.12, bassOn());
    let body = fill * sstep(0.42, 0.16, depth) * low;
    surf = mix(surf, surf * 0.55 + voiceCol(BASS) * (0.10 + 0.75 * glow), 0.8 * body);

    // KICK: a ring of light out from the centre, through the big crystals.
    surf += voiceCol(KICK) * kickRing(length(ps)) * sstep(0.6, 0.3, depth) * (0.12 + 2.2 * glow);

    // TUNE: the crystals of one size light up inside.
    surf += voiceCol(TUNE) * tuneBand(depth, 0.075) * (0.10 + 1.7 * glow);

    // HATS: a scatter of the smallest crystals glints.
    let name = vec2f(c.id * 3.7, order * 11.3);
    let small = sstep(0.7, 0.88, depth) * sstep(0.3, 0.8, length(ps));
    surf += voiceCol(HATS) * hatPick(name, 0.28) * small * (0.3 + 2.0 * edge + 2.5 * fres + 1.5 * diff);

    // SNARE: the edges crack with light. An edge is where two facets of a
    // crystal meet, where another crystal grows out of it, or where the
    // mirror that twinned it runs.
    let swath = snareSwath(ps, 0.3);
    if (swath > 0.002) {
      let wide = max(0.05 * size / c.k, 2.0 * t * px);
      let joint = sstep(wide, 0.0, c.d2 - c.d);
      let twin = sstep(wide, 0.0, c.seam);
      let mid = sstep(0.08, 0.3, depth) * sstep(0.98, 0.75, depth);
      surf += voiceCol(SNARE) * swath * max(edge, max(joint, twin)) * mid * 3.0;
    }

    col = mix(mist, surf, exp(-t * thick) * sstep(FAR, 0.65 * FAR, t));
  }
  return col + gEnd * (0.02 * halo(ro, rd, select(FAR, t, hit)));
}
