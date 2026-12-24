// Pearl: strings of pearls, each strung with smaller strings, winding down a
// spiral that has no end.
//
// The picture is the limit set of a Kleinian group: all the places that two
// Möbius maps, a(z) = mu + 1/z and b(z) = z + 2, and everything that can be
// made of them, pile up at. For the mu used here that set is the rims of
// endlessly many round discs, each touching others in chains, and each disc
// is drawn as a pearl. One chain is special: `a` carries each of its pearls
// onto the next, a little smaller and a little further round, down to the
// point `a` leaves fixed. Seen from that point `a` is multiplication by one
// complex number, lambda, so the picture is drawn in that coordinate with
// the fixed point at the center: it falls into the center for ever, and one
// step of lambda later it is the same picture.
//
// Which pearl a point is on is found by folding: the point is taken by maps
// of the group to the one place it has in a region that holds one of every
// point (the group's Ford domain), and there the answer can be read off. If
// it lands below the real line or above the line through mu, it is on a
// pearl, and the maps that took it there say which circle on the screen
// that pearl is. If it lands between, it is on the dark between the strings.
// The fold takes it in turn by a power of `b` (a whole step sideways) and
// by a power of `a`, each chosen to stretch the plane most where the point
// is; all the powers of `a` are tried at once by rounding in a lattice. The
// driver (src/gfx/pearl.rs) works out the numbers for this in 64 bits, moves
// mu slowly with the harmony, and keeps the fall.
//
// The group and its slice are from D. Mumford, C. Series and D. Wright,
// "Indra's Pearls" (2002). That a point of such a group can be settled by
// folding it with the two generators until it leaves the strip between the
// two lines is from J. Leys, "A fast algorithm for limit sets of Kleinian
// groups with the Maskit parametrisation" (2017); the fold here is another
// one, which takes a whole power of a generator at a step.
//
// The five voices (see preset_header.wgsl and fractal.wgsl). Depth is pitch,
// and here depth is the size of a pearl on screen, the biggest at depth 0:
//
//   voice  what it does                         where                color
//   -----  -----------------------------------  -------------------  ------
//   KICK   a wave of light runs out along the   the necklace, one    KICK
//          necklace from the center: each of    pearl after another
//          its pearls glows whole as it passes  from the center,
//          (the kick's age is how far it has    and the far end of
//          come), the far end flares, and the   the fall at the
//          fall is pushed on a little           center
//   SNARE  the strings show (snareEnv): for an  the pearls of        SNARE
//          instant the thread each pearl is     middle size, in a
//          strung on is lit, from the point     swath across the
//          where it touches one neighbor to     picture, a new one
//          the point where it touches the next  each hit
//   HATS   a tick (hatEnv): a scatter of the    the smallest         HATS
//          smallest pearls glints, a new        pearls, toward the
//          scatter each tick                    edge
//   BASS   a light swells in the heart of the   the biggest pearls   BASS
//          biggest pearls, as wide as
//          uBassLine
//   TUNE   the pearls of one size sing, smaller a band of sizes;     TUNE
//          ones as the pitch rises (tuneBand),  toward the middle
//          and a new note plucks them brighter
//
// The necklace is the one string that winds into the center: its pearls are
// the biggest there are for how far out they lie, at every scale, so the
// kick's wave has pearls to light all the way from the center.
//
// The snare's threads are the group's own. A pearl touches its neighbors at
// the points some copy of `b` leaves fixed, and inside the pearl (which has
// a geometry of its own, the hyperbolic plane's) the straight line from one
// such point to another is carried onto itself by the group: where the fold
// lands, it is the line straight up from the middle of the region. Every
// pearl is on endlessly many strings and has such a line for each. The one
// that is lit is the one that goes nearly straight across the pearl, from
// the neighbor on one side to the neighbor on the other: the string the
// eye sees the pearl as strung on.
//
// Scenery, in pal() colors and dimmer than anything a voice lights:
//
// - Nacre: a soft lamp, a wide dull highlight with a small bright one in it,
//   a second color that comes up toward the rim, and a shadow where two
//   pearls touch. A string has a color of its own (the size of its pearls
//   against their distance from the center, which the fall does not change),
//   and waves of color run down every string and fall with the pearls: a
//   pearl keeps its color from the center to the edge of the picture.
// - A faint glow in the dark close along the strings, and a dust of pearls
//   too small to draw.
// - Fullness (uEnergy): how bright the smallest pearls and the dust are. A
//   breakdown leaves the big strings on the dark; a full mix shows the lace
//   between them.
// - Harmony (uHarmony): turns the palette, and (in the driver, slowly)
//   moves mu, which winds the strings a little tighter or looser.
// - Idle: no events and the voices' colors are put away; the fall goes on.
//
// Reactivity (uReact): the envelopes carry it. Besides them the fall and the
// kick's wave are slower below 1, the kick's push is smaller, and the bass's
// light is narrower.
//
// A point is given up as dust once a pixel there is wider than what is left
// to find, so the cost is bounded however fine the set is.

// A pixel wider than this share of what is round the folded point is dust.
const LOD: f32 = 0.35;
// Turns of the fold before a point is given up.
const STEPS: i32 = 24;

// The group, from the driver: mu, the two fixed points of `a` (the one at
// the center of the picture, and the other), and a short basis of the
// lattice of log(lambda) and 2 pi i, with its inverse.
var<private> gMu: vec2f;
var<private> gSink: vec2f;
var<private> gSource: vec2f;
var<private> gU: vec2f;
var<private> gV: vec2f;
var<private> gInv: vec4f;

// How far the point whose logarithm is v, seen from the fixed points of `a`,
// is from the place every power of `a` has for its own (the far point of the
// plane `a` lives on): the less, the more `a`'s powers have stretched the
// plane there. cosh x - cos y.
fn spread(v: vec2f) -> f32 {
  let e = exp(v.x);
  return 0.5 * (e + 1.0 / e) - cos(v.y);
}

// The copy of v, among all its copies by powers of `a` (and by whole turns),
// with the least spread: v less the nearest point of the lattice.
fn settle(v: vec2f) -> vec2f {
  let t = vec2f(dot(gInv.xy, v), dot(gInv.zw, v));
  let c = floor(t + 0.5);
  let f = t - c;
  let r = v - c.x * gU - c.y * gV;
  // Rounding finds the nearest but for the corners, where it is one of the
  // three points round.
  let du = select(-1.0, 1.0, f.x >= 0.0) * gU;
  let dv = select(-1.0, 1.0, f.y >= 0.0) * gV;
  var best = r;
  var least = spread(r);
  let ra = r - du;
  let ea = spread(ra);
  if (ea < least) { least = ea; best = ra; }
  let rb = r - dv;
  let eb = spread(rb);
  if (eb < least) { least = eb; best = rb; }
  let rc = ra - dv;
  let ec = spread(rc);
  if (ec < least) { best = rc; }
  return best;
}

struct Spot {
  // Where the point came to rest.
  w: vec2f,
  // The Möbius map that took it there from the screen, (p z + q) / (r z + s).
  p: vec2f,
  q: vec2f,
  r: vec2f,
  s: vec2f,
  // How much that map stretches the screen at the point.
  grow: f32,
  // It was folded all the way, not given up as dust.
  settled: bool,
}

// Fold the screen point ps into the group's Ford domain. `fall` and `turn`
// are the view: how many e-folds deep, and turned how far.
fn fold(ps: vec2f, fall: f32, turn: f32, px: f32) -> Spot {
  let one = vec2f(1.0, 0.0);
  let gap = gSink - gSource;
  // The screen is the plane seen from the fixed points of `a`, where `a` is
  // multiplication by lambda: settle the point among its copies there, then
  // go over to the plane the group is written in.
  let v0 = settle(vec2f(log(max(length(ps), 1e-30)) - fall, atan2(ps.y, ps.x) + turn));
  var xi = exp(v0.x) * vec2f(cos(v0.y), sin(v0.y));
  let c = cdiv(xi, ps);
  var p = cmul(gSource, c);
  var q = -gSink;
  var r = c;
  var s = -one;
  var w = cdiv(cmul(gSource, xi) - gSink, xi - one);
  var grow = length(c) * length(gap) / dot(xi - one, xi - one);
  var settled = false;
  for (var i = 0; i < STEPS; i++) {
    // A whole number of steps of b: into the strip two wide, which stands
    // over 0 in its lower half and under mu in its upper.
    let mid = select(gMu.x, 0.0, w.y < 0.5 * gMu.y);
    let m = 2.0 * floor((w.x - mid) * 0.5 + 0.5);
    w.x -= m;
    p -= m * r;
    q -= m * s;
    // Nothing round here is smaller than this.
    let room = max(1.0, max(-w.y, w.y - gMu.y));
    if (grow * px > LOD * room) { break; }
    // The best power of a.
    let x0 = cdiv(w - gSink, w - gSource);
    let v = vec2f(0.5 * log(max(dot(x0, x0), 1e-30)), atan2(x0.y, x0.x));
    let v1 = settle(v);
    if (spread(v1) > spread(v) * 0.99999 - 1e-7) {
      settled = true;
      break;
    }
    xi = exp(v1.x) * vec2f(cos(v1.y), sin(v1.y));
    // That power, as a matrix: multiplication by L between the fixed points.
    let L = cdiv(xi, x0);
    let A = cmul(gSource, L) - gSink;
    let B = L - one;
    let D = gSource - cmul(gSink, L);
    let k = inverseSqrt(dot(A, A) + 2.0 * dot(B, B) + dot(D, D));
    let p1 = (cmul(A, p) + cmul(B, r)) * k;
    let q1 = (cmul(A, q) + cmul(B, s)) * k;
    r = (cmul(B, p) + cmul(D, r)) * k;
    s = (cmul(B, q) + cmul(D, s)) * k;
    p = p1;
    q = q1;
    let w1 = cdiv(cmul(gSource, xi) - gSink, xi - one);
    grow *= length(L) * dot(w1 - gSource, w1 - gSource) / dot(w - gSource, w - gSource);
    w = w1;
  }
  return Spot(w, p, q, r, s, grow, settled);
}

// The dark between the strings, `d` from the nearest of them on screen:
// nearly black, with a glow close along the strings.
fn between(d: f32, px: f32, full: f32) -> vec3f {
  let haze = pal(uHarmony + 0.55) * 0.008;
  let near = exp(-d / (2.0 * px)) * 0.10 + exp(-d / 0.03) * 0.035;
  return haze + pal(uHarmony + 0.30) * near * mix(0.6, 1.0, full);
}

fn scene(uv: vec2f) -> vec3f {
  gMu = uDrive[0].xy;
  gSink = uDrive[1].xy;
  gSource = uDrive[1].zw;
  gU = uDrive[2].xy;
  gV = uDrive[2].zw;
  gInv = uDrive[3];
  // lambda's shrink (as e-folds) and its turn.
  let shrink = uDrive[4].x;
  let twist = uDrive[4].y;

  let ps = aspect(uv);
  let px = 2.0 / uRes.y;

  // The fall is the driver's; the kick is a push into it.
  let push = 0.012 * fracAmp() * divePush();
  let fall = uDrive[0].z + push;
  let turn = uDrive[0].w;
  let sp = fold(ps, fall, turn, px);

  // Fullness: how much of the fine lace shows.
  let full = mix(sstep(0.35, 0.9, uEnergy), 0.6, uIdle);

  let top = gMu.y;
  let below = sp.w.y < 0.0;
  let above = sp.w.y > top;
  var col = vec3f(0.0);
  if (below || above) {
    // On a pearl: the half plane the point landed in, seen from the screen,
    // is a round disc. Its center comes from the map, its radius from how
    // far the point is from the line and how much the map stretches there.
    var p = sp.p;
    var q = sp.q;
    // The same place on the pearl whichever half plane it is: the point as
    // it would lie under the real line.
    var wt = sp.w;
    if (above) {
      p -= cmul(gMu, sp.r);
      q -= cmul(gMu, sp.s);
      wt = vec2f(sp.w.x - gMu.x, top - sp.w.y);
    }
    var lean = p.y * sp.r.x - p.x * sp.r.y;
    lean = select(-1.0, 1.0, lean >= 0.0) * max(abs(lean), 1e-30);
    let k = vec2f(
      p.x * sp.s.x + p.y * sp.s.y - q.x * sp.r.x - q.y * sp.r.y,
      p.x * sp.s.y - p.y * sp.s.x - q.y * sp.r.x + q.x * sp.r.y,
    );
    let zs = vec2f(k.y, -k.x) / (2.0 * lean);
    let h = -wt.y / sp.grow;
    let off = length(ps - zs);
    let rs = h + sqrt(h * h + off * off);
    // How far inside the rim, and how high the pearl stands here.
    let edge = 2.0 * rs * h / (rs + off);
    let cover = clamp(edge / px, 0.0, 1.0);
    let up = sqrt(clamp(2.0 * h / rs, 0.0, 1.0));
    let d = (ps - zs) / rs;
    let n = vec3f(d, up);

    // What the fall does not change about a pearl: its size against its
    // distance from the center, where it is round the spiral, and how far
    // down the fall it is, counted in waves of color (the driver says how
    // far through a wave the view is).
    let far = max(length(zs), 1e-20);
    let girth = log(rs / far);
    let round = fract((atan2(zs.y, zs.x) + turn + twist / shrink * (log(rs) - fall)) / TAU);
    let along = (log(rs) - push) / (uDrive[4].w * shrink) - uDrive[4].z;
    let id = vec2f(
      floor(girth * 9.0) + 31.0 * floor(fract(along) * uDrive[4].w),
      floor(round * 42.0),
    );

    // Nacre: a soft lamp, a wide dull highlight with a small bright one in
    // it, and a second color that comes up toward the rim and turns as it
    // goes round.
    let lamp = normalize(vec3f(-0.45, 0.62, 0.64));
    let wrap = 0.5 + 0.5 * dot(n, lamp);
    let shine = max(dot(n, normalize(lamp + vec3f(0.0, 0.0, 1.0))), 0.0);
    let gloss = pow(shine, 12.0);
    let glint = pow(shine, 70.0);
    let limb = 1.0 - up;
    let side = dot(d, normalize(lamp.xy));
    let under = max(-side, 0.0) * max(-side, 0.0) * limb * sstep(1.0, 0.8, limb);
    let detail = sstep(3.0 * px, 14.0 * px, rs);
    // Where it touches a neighbor, deep in the corner of its region.
    let touch = select(0.0, sstep(2.4, 8.0, -wt.y), sp.settled) * detail;

    // Neighbors on a string are three sevenths of the way round from one
    // another in shade.
    let hue = uHarmony + 0.10 * girth + 0.06 * sin(TAU * along);
    let who = 3.0 * along + 2.7 * girth + 2.0 * round;
    let body = palOf(hue, who);
    let orient = palOf(hue + 0.24 + 0.22 * limb + 0.05 * side, who);
    let small = mix(mix(0.55, 1.0, full), 1.0, sstep(0.02, 0.07, rs));
    var ball = body * (0.03 + 0.29 * wrap * wrap * (1.0 - 0.75 * limb * limb))
      + orient * (0.30 * limb * limb * (0.3 + 0.7 * wrap) + 0.26 * under)
      + mix(body, vec3f(1.0), 0.65) * (0.24 * gloss + 0.40 * glint * detail);
    ball *= (1.0 - 0.3 * touch) * small;

    // What a voice lights: the whole pearl glows, most where the lamp and
    // the rim already show.
    let glow = (0.16 + 0.40 * wrap * wrap + 0.9 * under + 0.5 * limb * wrap + 0.8 * gloss) * (1.0 - 0.4 * touch);

    // Depth is pitch: 0 for a pearl a third of the screen across, 1 for one
    // a few pixels across.
    let depth = log(0.336 / rs) * 0.2934;

    // BASS: a light swells in the heart of the biggest pearls.
    let huge = sstep(0.13, 0.30, rs);
    let heart = (0.20 + 0.42 * bassOn() * fracHeft()) * (1.0 + 0.03 * sin(uTime * 1.3 + TAU * along));
    let rr = length(d) / heart;
    let swell = exp(-rr * rr * 2.2) * huge * sstep(0.0, 0.12, bassOn());
    // As bright in a palette whose bass is dark as in one where it is pale.
    let low = bassCol();
    let lit = low * 0.42 / clamp(dot(low, vec3f(0.21, 0.72, 0.07)), 0.25, 1.0);
    ball = ball * (1.0 - 0.3 * swell) + lit * swell * (0.55 + 0.95 * up);

    // KICK: a wave of light out along the necklace from the center; each of
    // its pearls glows whole as the wave passes. The necklace is the string
    // whose pearls are biggest for how far out they are.
    let chain = sstep(-2.5, -1.9, girth) * sstep(1.5 * px, 5.0 * px, rs);
    ball += kickRing(far).rgb * chain * (0.22 + 1.3 * glow);

    // TUNE: the pearls of one size sing, smaller ones as the pitch rises.
    let sing = tuneBand(depth, 0.08).rgb * sstep(1.7, 0.9, far);
    ball += sing * (0.45 + 2.6 * glow);

    // SNARE: the thread the pearl is strung on shows, from one neighbor to
    // the next. Every pearl is on many strings, and the fold finds a thread
    // for each; the one drawn runs nearly straight across the pearl, between
    // the two neighbors on opposite sides of it. `strung` is how far apart
    // the thread's two ends are, as a share of the width of the pearl.
    let swath = snareSwath(ps, 0.3);
    if (swath.w > 0.002 && sp.settled) {
      let ends = length(cmul(p, sp.s) - cmul(q, sp.r)) / max(length(p) * length(sp.r), 1e-30);
      let strung = sstep(0.55, 0.8, ends / (2.0 * rs));
      let middling = sstep(max(0.008, 6.0 * px), max(0.022, 14.0 * px), rs) * sstep(0.6, 0.3, rs);
      let wide = clamp(0.035 * rs, 1.3 * px, 0.008);
      let t = min(abs(wt.x) / (sp.grow * wide), 10.0);
      let thread = (exp(-t * t) + 0.28 * exp(-t * 0.5)) * sstep(1.5 * px, 5.0 * px, h);
      ball += swath.rgb * thread * strung * middling * 4.5;
    }

    // HATS: a scatter of the smallest pearls glints.
    let tiny = sstep(1.2 * px, 3.0 * px, rs) * sstep(0.045, 0.02, rs) * sstep(0.35, 0.8, far);
    ball += hatPick(id, 0.2).rgb * tiny * (1.5 + 3.0 * glow);

    col = mix(between(0.0, px, full), ball, cover);
  } else {
    // Between the strings. The lines the pearls hang from are the nearest
    // of the set there is any knowing of.
    let d = min(sp.w.y, top - sp.w.y) / sp.grow;
    col = between(d, px, full);
    if (!sp.settled) {
      // Dust: pearls too small to draw.
      col += pal(uHarmony + 0.05) * 0.05 * mix(0.5, 1.0, full);
    }
  }

  // The light at the far end, where the string winds out of sight; the kick
  // fires it.
  let r = length(ps);
  col += pal(uHarmony + 0.1) * 0.2 * exp(-r / 0.04) + kickLit() * 1.0 * exp(-r / 0.08);
  return col;
}
