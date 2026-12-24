// Soundstage: where each sound is, between the speakers.
//
// The listener sits at the bottom of the picture, facing up, and every
// direction a sound can come from fans out above: straight ahead is the
// middle, the left speaker's side the left edge of the fan, the right's the
// right. Out from the listener is pitch, from 30 Hz close by to 16 kHz at
// the far edge, with an arc at every second C.
//
//          L  .        |        .  R
//              \   ~~~~|~~~~   /         a wide pad: haze, side to side
//               \      |  *   /          a guitar panned right: a point
//                \     |     /
//                 \    #    /            the kick and the bass: dead center
//                       o                the listener
//
// Each pitch is drawn where its sound is: a sound put in one place, however
// far to one side, is a sharp point of light; a sound that comes from
// everywhere at once (reverb, a chorus, a pad spread wide) is a haze across
// the fan. A mono source has everything in the middle, and says so.
//
//   KICK   the low pitches lit in its color, and the fan pushed out a little.
//   SNARE  its pitches lit, and a ray straight out from the listener toward
//          where it is.
//   HATS   its pitches lit, with glints at the far edge.
//   BASS   the low pitches lit, swelling with it.
//   TUNE   the middle pitches lit, each note in its own shade.
//
// Two marks on the rim: the mix's weight, a pointer (left or right of the
// middle as more of the sound is), and its width, a bracket.

const LISTENER: vec2f = vec2f(0.0, -0.93);
// Where the pitch axis begins and ends, out from the listener.
const NEAR: f32 = 0.24;
const FAR: f32 = 1.8;
// The angle of a sound panned hard to one side, from straight ahead.
const WIDE: f32 = 1.05;

fn scene(uv: vec2f) -> vec3f {
  let px = pixel();
  let react = mix(0.35, 1.0, uReact);
  // The kick pushes the fan out a little, and lets it back.
  let push = 1.0 + 0.03 * kickSum() * react;
  let p = aspect(uv);
  let q = (p - LISTENER) / push;
  let r = length(q);
  // Straight ahead is 0, a hard pan to the right 1, to the left -1.
  let side = atan2(q.x, q.y) / WIDE;
  let x = (r - NEAR) / (FAR - NEAR);
  let inFan = x >= 0.0 && x <= 1.0 && abs(side) <= 1.0;

  var col = paperGround();

  // ---- Paper -------------------------------------------------------------------
  let span = sstep(-0.01, 0.0, x) * sstep(1.01, 1.0, x);
  // Rules out from the listener: the hard pans, half way, and the middle.
  for (var k = -2; k <= 2; k++) {
    let a = f32(k) * 0.5 * WIDE;
    let dir = vec2f(sin(a), cos(a));
    let off = abs(q.x * dir.y - q.y * dir.x);
    let strength = select(0.45, 1.0, abs(k) == 2) * select(1.0, 0.7, k == 0);
    col += paperInk(0.3) * ink(off, select(0.35, 0.55, abs(k) == 2) * px, px) * strength * span
      * select(0.0, 1.0, dot(q, dir) > 0.0);
  }
  // An arc at every second C, with its name at the left edge.
  let octaves = log2(16000.0 / 30.0);
  let pitchOct = x * octaves - log2(16.3516 / 30.0);
  let c = round(pitchOct / 2.0) * 2.0;
  let arcX = (c + log2(16.3516 / 30.0)) / octaves;
  let arcR = NEAR + arcX * (FAR - NEAR);
  let onArc = ink(abs(r - arcR), 0.4 * px, px) * select(0.0, 1.0, abs(side) <= 1.0 && arcX > 0.0 && arcX < 1.0);
  col += paperInk(0.62) * onArc * 0.7;
  if (c >= 2.0 && c <= 8.0) {
    var name = blank();
    name[0] = 67;
    name[1] = 48 + i32(c);
    let a = -WIDE - 0.05;
    let at = LISTENER + vec2f(sin(a), cos(a)) * arcR * push;
    col += paperInk(0.62) * 2.0 * label(p, at - vec2f(0.0, 0.035), 0.0095, px, name, 2, 1.0);
  }
  // L and R, beyond the ends of the fan.
  for (var k = 0; k < 2; k++) {
    let a = select(-WIDE, WIDE, k == 1);
    let at = LISTENER + vec2f(sin(a), cos(a)) * (FAR + 0.07) * push;
    var s = blank();
    s[0] = select(76, 82, k == 1);
    col += paperInk(0.62) * 2.6 * label(p, at - vec2f(0.0, 0.037), 0.0105, px, s, 1, 0.5);
  }
  // The listener.
  col += paperInk(0.4) * 2.0 * (1.0 - sstep(0.016, 0.016 + px, length(p - LISTENER)));

  // ---- The sound -----------------------------------------------------------------
  if (inFan) {
    let level = spec(x);
    let pan = panAt(x);
    let focus = focusAt(x);
    // A point for a sound in one place, a haze for one from everywhere.
    let diffuse = pow(1.0 - focus, 1.3);
    let spread = mix(0.03, 0.85, diffuse);
    let d = (side - pan) / spread;
    let light = exp(-d * d) * pow(level, 1.5) * mix(1.5, 0.3, sqrt(diffuse));

    // Whose it is.
    let low = sstep(0.4, 0.3, x);
    let kick = low * kickSum();
    let bass = low * sstep(0.08, 0.6, uBassLine) * (0.6 + 0.5 * uBassLine);
    let mid = sstep(0.25, 0.32, x) * sstep(0.93, 0.85, x);
    let snare = mid * snareSum();
    let high = sstep(0.76, 0.84, x);
    let hats = high * hatSum();
    let tune = sstep(0.28, 0.36, x) * sstep(0.92, 0.8, x) * sstep(0.03, 0.2, uTune);
    let total = kick + bass + snare + hats + tune;
    var mixed = bassCol() * bass + shadeOf(TUNE, pitchClassAt(x)) * tune;
    if (low > 0.0) { mixed += kickLit() * low; }
    if (mid > 0.0) { mixed += snareLit() * mid; }
    if (high > 0.0) { mixed += hatLit() * high; }
    mixed /= max(total, 1e-4);
    let tint = mix(paperInk(0.62) * 2.2, mixed, sstep(0.0, 0.2, total));
    col += tint * light * (1.0 - uIdle * 0.4);

    // HATS: glints far out, where they are.
    if (hats > 0.002) {
      let cell = floor(vec2f(side * 40.0, x * 60.0));
      let g = hatPickStage(cell) * exp(-d * d);
      let f = fract(vec2f(side * 40.0, x * 60.0)) - 0.5;
      col += g * 3.0 * (1.0 - sstep(0.05, 0.3, length(f))) * sstep(0.74, 0.86, x);
    }
  }

  // SNARE: a ray straight out from the listener toward where it is.
  for (var k = 0; k < 4; k++) {
    let en = snareEnv(k);
    if (en < 0.003) {
      continue;
    }
    let a = panAt(0.62) * WIDE;
    let dir = vec2f(sin(a), cos(a));
    let off = abs(q.x * dir.y - q.y * dir.x);
    let along = dot(q, dir);
    col += snareCol(k) * en * (2.0 * ink(off, 0.003 + 0.003 * en, px) + 0.4 * exp(-off / 0.02))
      * sstep(NEAR * 0.6, NEAR, along) * sstep(FAR * 1.02, FAR * 0.9, along);
  }

  // ---- The mix as a whole --------------------------------------------------------
  let rim = FAR + 0.03;
  let stereo = sstep(0.2, 0.8, uStereo) * (1.0 - uIdle);
  // Its width: a bracket along the rim, as wide as the mix is, its ends
  // turned in toward the listener.
  let half = clamp(uWidth * 2.0, 0.04, 1.0);
  var bracket = ink(abs(r - rim), 0.6 * px, px) * (1.0 - sstep(half, half + 0.004, abs(side)));
  for (var k = 0; k < 2; k++) {
    let ea = select(-half, half, k == 1) * WIDE;
    let ed = vec2f(sin(ea), cos(ea));
    let along = dot(q, ed);
    bracket += ink(abs(q.x * ed.y - q.y * ed.x), 0.6 * px, px) * sstep(rim - 0.036, rim - 0.03, along)
      * sstep(rim + px, rim, along);
  }
  col += paperInk(0.4) * 1.8 * bracket * stereo;
  // Its weight: a pointer outside the rim, toward the side more of the sound
  // is on.
  let na = uBalance * WIDE;
  let nd = vec2f(sin(na), cos(na));
  let out = dot(q, nd) - rim;
  let across = abs(q.x * nd.y - q.y * nd.x);
  let pointer = sstep(0.012 - px, 0.012, out) * sstep(0.05, 0.05 - px, out)
    * sstep(px, 0.0, across - (out - 0.012) * 0.45);
  col += paperInk(0.4) * 2.4 * pointer * stereo;
  // A mono source has no stage to show.
  let mono = (1.0 - sstep(0.2, 0.8, uStereo)) * (1.0 - uIdle);
  let words = array<i32, 8>(77, 79, 78, 79, 32, 32, 32, 32);
  col += paperInk(0.15) * 2.0 * mono * label(p, vec2f(uRes.x / uRes.y - 0.08, -0.92), 0.012, px, words, 4, 1.0);
  return col;
}

// HATS: each tick picks a new scatter of cells to glint, a fifth of them.
fn hatPickStage(cell: vec2f) -> vec3f {
  var glint = vec3f(0.0);
  for (var k = 0; k < 4; k++) {
    let en = hatEnv(k);
    if (en > 0.003 && hash21(cell + 7.3 * (uHatN - f32(k))) > 0.8) {
      glint += hatCol(k) * en;
    }
  }
  return glint;
}
