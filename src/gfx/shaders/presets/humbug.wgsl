// Humbug: five striped sweets drawn out to a single point, and a fall into
// that point for ever.
//
// The picture is Newton's method for a function with five roots, each
// raised to a power of its own (its weight):
//
//   N(z) = z - 1 / sum_k w_k / (z - r_k)
//
// Every pixel is a starting point, and it is colored by the root it ends
// at (its basin) and striped by how many steps it took to get there. The
// basins all meet at one point, infinity, and round it the picture repeats
// itself exactly at every scale, so the view looks straight at it (the
// screen shows 1/z) and falls in. The companion in src/gfx/humbug.rs keeps
// the weights and the fall and says how the fall wraps.
//
// The five voices (see preset_header.wgsl and fractal.wgsl). Each root is
// one voice's, and its basin is that voice's sweet: the weights follow how
// much of each voice there has been over the last few seconds, so whoever
// is playing owns more of the picture. A sweet is pale until its voice
// sounds, and then its colored stripes take the voice's color. Depth is
// pitch, and here depth is how fine the stripes are: 0 where a pair of them
// is a quarter of the picture high, 1 where it is a fortieth. Along a sweet
// that runs from its broad end at the edge of the picture in to the center.
//
//   voice  what it does                         where                color
//   -----  -----------------------------------  -------------------  ------
//   KICK   a ring of light runs out from the    the broad stripes    KICK
//          center along its sweet (uKickAges),  of its sweet, left
//          the far end flares (kickSum), and    and low, from the
//          the fall is pushed on a little       center
//          (divePush)
//   SNARE  light in the seams (snareSwath):     the seams where the  SNARE
//          for an instant the lines where the   sweets meet, in a
//          sweets are pressed together show,    swath across the
//          and its own sweet glows beside them  picture, a new one
//                                               each hit
//   HATS   a tick (hatPick): the light catches  the ribs of its      HATS
//          the ridges of its ribs, a scatter    sweet, upper right,
//          of hairs of light, a new scatter     out to the edge;
//          each tick                            its hair-fine
//                                               stripes light whole
//   BASS   swells with the bass line (bassOn):  the body of its      BASS
//          its sweet lights from the middle     sweet, at the
//          out to its seams                     bottom
//   TUNE   the stripes of one fineness light,   a band of stripes    TUNE
//          finer ones as the pitch rises        of its sweet, on
//          (tuneBand); a new note plucks them   the right
//          brighter
//
// Scenery, in pal() colors and dimmer than anything a voice lights:
//
// - The sweets: each basin striped in a tint of its own and cream, no two
//   of its stripes quite alike, every stripe a rib of pulled sugar with a
//   soft sheen, and the seams between them dark.
// - Harmony (uHarmony): turns the palette.
// - Idle: no events and the voices' colors are put away; the fall goes on
//   and the weights wander.
//
// Reactivity (uReact): the envelopes carry it. Besides them the fall and
// the kick's ring are slower below 1, the kick's ring and push are smaller,
// and the weights swing less.

// Steps tried before a pixel is given up as lying on a seam.
const STEPS: i32 = 72;
// A point this near a root (squared) has arrived.
const CATCH: f32 = 0.09;
// What a screen unit is in the straightened coordinate, just after a wrap.
const REACH: f32 = 0.14;

fn csq(a: vec2f) -> vec2f {
  return vec2f(a.x * a.x - a.y * a.y, 2.0 * a.x * a.y);
}

fn cinv(a: vec2f) -> vec2f {
  return vec2f(a.x, -a.y) / max(dot(a, a), 1e-30);
}

struct Sweet {
  // The basin, or -1 on a seam.
  k: i32,
  // Steps taken to arrive, as a smooth number, and its slope across the
  // screen.
  nu: f32,
  slope: vec2f,
  // How far the nearest seam is, in screen units.
  room: f32,
}

// Follow the pixel at `zeta` (straightened coordinate) to its root. `turn`
// is d(zeta)/d(screen position), as a complex number.
fn sweet(zeta: vec2f, turn: vec2f) -> Sweet {
  let w = array<f32, 5>(uDrive[0].x, uDrive[0].y, uDrive[0].z, uDrive[0].w, uDrive[1].x);
  let r = array<vec2f, 5>(uDrive[6].xy, uDrive[6].zw, uDrive[7].xy, uDrive[7].zw, uDrive[8].xy);

  // u = zeta + b2 zeta^2 + ... + b8 zeta^8, and its slope.
  let b = array<vec2f, 7>(
    uDrive[2].xy, uDrive[2].zw, uDrive[3].xy, uDrive[3].zw, uDrive[4].xy, uDrive[4].zw, uDrive[5].xy,
  );
  var u = vec2f(0.0);
  var du = vec2f(0.0);
  for (var j = 6; j >= 0; j--) {
    du = cmul(du, zeta) + f32(j + 2) * b[j];
    u = cmul(u + b[j], zeta);
  }
  du = cmul(du, zeta) + vec2f(1.0, 0.0);
  u = cmul(u + vec2f(1.0, 0.0), zeta);

  var z = cinv(u);
  // dz / d(screen position).
  var D = -cmul(cmul(du, csq(z)), turn);
  var zb = z;
  var Db = D;
  var k = -1;
  var n = 0.0;
  var dk = vec2f(1.0, 0.0);
  var near = 1e30;
  for (var i = 0; i < STEPS; i++) {
    var S = vec2f(0.0);
    var S2 = vec2f(0.0);
    near = 1e30;
    var kn = 0;
    for (var j = 0; j < 5; j++) {
      let d = z - r[j];
      let d2 = max(dot(d, d), 1e-30);
      if (d2 < near) {
        near = d2;
        kn = j;
        dk = d;
      }
      let q = vec2f(d.x, -d.y) / d2;
      S += w[j] * q;
      S2 += w[j] * csq(q);
    }
    if (near < CATCH) {
      k = kn;
      break;
    }
    zb = z;
    Db = D;
    let step = cinv(S);
    z -= step;
    D = cmul(D, vec2f(1.0, 0.0) - cmul(S2, csq(step)));
    n += 1.0;
  }
  if (k < 0) {
    return Sweet(-1, 0.0, vec2f(0.0), 0.0);
  }
  // The step before was outside the catch and this one is inside: how far
  // between the two the edge of the catch lies, in logs of distance, makes
  // the count smooth.
  let db = zb - r[k];
  let an = 0.5 * log(near);
  let ab = 0.5 * log(max(dot(db, db), CATCH));
  let span = max(ab - an, 1e-6);
  let f = clamp((0.5 * log(CATCH) - an) / span, 0.0, 1.0);
  let g = cmul(D, cinv(dk));
  let gb = cmul(Db, cinv(db));
  let slope = ((1.0 - f) * vec2f(g.x, -g.y) + f * vec2f(gb.x, -gb.y)) / span;
  let stretch = exp(mix(0.5 * log(max(dot(D, D), 1e-30)), 0.5 * log(max(dot(Db, Db), 1e-30)), f));
  return Sweet(k, n - f, slope, sqrt(CATCH) / stretch);
}

fn scene(uv: vec2f) -> vec3f {
  let ps = aspect(uv);
  let px = 2.0 / uRes.y;
  let rad = length(ps);

  // The fall, with the kick a push into it, and the slow rocking.
  let fall = uDrive[1].y + 0.012 * fracAmp() * divePush();
  let sway = uDrive[1].w;
  // However wide the picture, its corners are no further out than the
  // corners of a 16:9 one, where the series is still good to a
  // hundred-thousandth.
  let reach = REACH * min(1.0, 2.04 / length(vec2f(uRes.x / uRes.y, 1.0)));
  let turn = reach * exp(-fall) * vec2f(cos(sway), sin(sway));
  let zeta = cmul(ps, turn);
  let s = sweet(zeta, turn);

  let cream = vec3f(1.0, 0.91, 0.74);
  var col = cream * 0.16;
  if (s.k >= 0) {
    let k = s.k;
    let steep = max(length(s.slope), 1e-9);
    // How wide a pair of stripes is on screen.
    let pair = 1.0 / steep;
    let dir = s.slope / steep;

    // The stripes: color about each whole step, cream between, with edges
    // a pixel soft, fading to their mean where they are too fine to draw.
    let c = cos(TAU * s.nu);
    let soft = clamp(TAU * 0.7 * px / pair, 0.001, 1.0);
    let seen = sstep(1.6, 4.0, pair / px);
    let stripe = mix(0.72, sstep(-soft, soft, c), seen);

    // Each stripe is a rib of pulled sugar: round across, lit from the
    // upper left, with a broad soft shine.
    let across = (fract(2.0 * s.nu + 0.5) - 0.5) * 2.0;
    let tilt = 0.62 * across * seen;
    let nrm = vec3f(dir * tilt, sqrt(1.0 - tilt * tilt));
    let L = normalize(vec3f(-0.45, 0.62, 0.64));
    let wrap = 0.5 + 0.5 * dot(nrm, L);
    let H = normalize(L + vec3f(0.0, 0.0, 1.0));
    let sheen = pow(max(dot(nrm, H), 0.0), 14.0);

    // Each sweet is round across as well: darker toward its seams.
    let body = clamp(s.room / max(rad, 1e-6), 0.0, 1.0);
    let dome = sstep(0.0, 0.5, body);

    // Depth is pitch: 0 where a pair of stripes is a quarter of the picture
    // high, 1 where it is a fortieth. `deep` is the same thing carried on
    // to the finest stripes there are, and `coarse` picks out the stripes
    // that are broad for where they are, which is the sweets themselves
    // and not the small copies of them in the seams.
    let fineness = log(0.5 / pair);
    let depth = clamp(fineness / log(10.0), 0.0, 1.0);
    let deep = clamp(fineness / log(60.0), 0.0, 1.0);
    let coarse = sstep(0.04, 0.12, pair / max(rad, 1e-6));

    // At rest a sweet is pale, its color only a tint in the sugar; the
    // small ones in the seams are stronger.
    // A stripe's shade is its number's, which falls with it; where the
    // stripes are too fine to draw, the sweet's own.
    let at0 = (f32(k) + 0.5) / 5.0 + uHarmony;
    let base = mix(pal(at0), palOf(at0, nth(floor(s.nu + 0.5) + uDrive[1].z)), seen);
    let tint = mix(vec3f(dot(base, vec3f(0.3, 0.55, 0.15))), base, mix(0.6, 0.95, deep));
    let shade = (0.50 + 0.62 * wrap * wrap) * (0.66 + 0.34 * dome);
    var candy = mix(cream * 0.36, tint * mix(0.20, 0.30, deep), stripe) * shade;
    candy += cream * sheen * 0.12 * (0.4 + 0.6 * dome);

    // How strongly the basin's own voice lights this part of it, and the
    // shade of its color it does that in.
    var light = 0.0;
    var own = voiceCol(k);
    // KICK: a ring of light runs out from the center along its sweet.
    if (k == KICK) {
      var ring = vec4f(0.0);
      for (var h = 0; h < 4; h++) {
        let a = uKickAges[h];
        let x = (rad - 0.04 - 1.3 * fracPace() * a) / 0.24;
        let lit = exp(-x * x) * exp(-a * 1.1) * uKickHits[h];
        if (lit > 1e-5) { ring += vec4f(kickCol(h), 1.0) * lit; }
      }
      ring *= min(fracAmp(), 1.0 / max(ring.w, 1e-6));
      ring = ring * 1.5 + 0.25 * vec4f(kickLit(), kickSum());
      light = ring.w * coarse;
      own = colorOf(ring);
    }
    // BASS: its sweet glows from the middle outward.
    if (k == BASS) {
      let on = min(bassOn() * fracHeft(), 1.0);
      let edge = mix(0.6, 0.06, on);
      light = sstep(edge, edge + 0.2, body) * sstep(0.0, 0.12, on) * (0.4 + 0.6 * on);
      own = bassCol();
    }
    // TUNE: the stripes of one fineness light, finer as the pitch rises.
    if (k == TUNE) {
      let sing = tuneBand(depth, 0.12);
      light = sing.w * 1.5;
      own = colorOf(sing);
    }
    // A voice lights the colored stripes of its sweet in its own color,
    // and the cream ones only a little.
    let lit = (cream * 0.36 * (1.0 - stripe) + own * (0.10 + 0.95 * stripe)) * shade;
    candy = mix(candy, lit, min(light, 1.0)) + own * (max(light - 1.0, 0.0) * stripe * shade + 0.4 * light * sheen);

    // HATS: the light catches the ridges of its ribs, a scatter of short
    // lengths of them each tick. On a broad stripe that is a hair of light
    // along the rib; a stripe as fine as a hair lights whole.
    if (k == HATS) {
      // A rib is named by its count, carried across the wraps, and cut
      // into lengths by angle in the straightened coordinate, so that a
      // length is the same piece of sugar from frame to frame.
      let along = atan2(zeta.y, zeta.x) * 9.0;
      let id = vec2f(floor(2.0 * s.nu + 0.5) + 2.0 * uDrive[1].z, floor(along));
      // Where on the rib the light would catch, and how wide a hair is.
      let at = clamp(dot(dir, H.xy) / (0.62 * H.z), -0.8, 0.8);
      let hair = max(0.09, 6.0 * px / pair);
      let off = (across - at) / hair;
      let ends = sin(PI * fract(along));
      let glint = exp(-off * off) * ends * seen * sstep(0.15, 0.7, rad);
      candy += hatPick(id, 0.25).rgb * glint * 2.4;
    }

    // The seams: a dark line of treacle where the sweets are pressed
    // together.
    let line = sstep(0.0, 2.5, s.room / px);
    col = mix(col, candy, line);

    // SNARE: light in the seams.
    let swath = snareSwath(ps, 0.3);
    if (swath.w > 0.002) {
      let x = s.room / (2.0 * px + 0.004);
      var seam = exp(-x * x);
      if (k == SNARE) {
        seam += 0.5 * exp(-s.room / (0.03 + 0.05 * rad));
      }
      col += swath.rgb * seam * 2.2;
    }
  } else if (snareSum() > 0.002) {
    col += snareSwath(ps, 0.3).rgb * 2.2;
  }

  // The far end, where the sweets come to a point; the kick fires it.
  col += pal(uHarmony + 0.1) * 0.45 * exp(-rad / 0.04) + kickLit() * 1.1 * exp(-rad / 0.08);
  return col;
}
