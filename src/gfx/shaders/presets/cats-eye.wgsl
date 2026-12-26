// Cat's Eye: a glass marble ruled with fine lines, that the drums light.
//
// The light is a flat picture, mirrored about two axes, and the marble is a
// lens over it: a point p of the ball (its rim at |p| = 1) shows the flat
// picture at q = p (1 - |p|^2). So the picture is seen whole inside 58% of
// the radius, and a second time inside out between there and the rim, where
// it has shrunk to its own centre: what is at the middle of the flat
// picture is seen at the middle of the marble and again all round its rim,
// and at 58% of the radius the picture is folded over. Past the rim the
// same lens would show it a third time, upside down and running off to its
// far parts: that is where the beams of light that leave the marble come
// from. Red, green and blue bend a little differently, which fringes every
// edge near the rim; out there red is turned aside from the other two and
// blue gets out best, so that a beam leaves as two, a blue one and a
// fainter warm one. The marble turns slowly, and grows with the fullness
// of the mix.
//
// The flat picture is ruled with fine lines that run out from its centre,
// 48 of them between the cross axis and the main one, evenly spaced in the
// cosine of their angle from the main axis, so that they crowd toward the
// cross axis. The three colors are ruled a little differently, so the lines
// are white near the cross axis and fringed toward the main one. (Lens,
// ruling and the figures below were measured off the clip this preset is
// modeled on, its picture set against its own sound.)
//
// Each drum has a figure of its own in the flat picture.
//
// A snare is a sweep. It starts as a sliver on the line that runs between
// the two axes (nearer the main one, since the picture is stretched along
// it): a wedge with its tip on that line, which opens both ways while the
// tip runs in to the centre. Toward the main axis its edge is a white-hot
// crest. Behind the crest the wedge is lit and ruled, with lines that run
// out from the wedge's own tip, so that they bend while the tip is on its
// way. Then it goes dark from the tip outward, and what is left is its
// outline: the crest, a ridge where the crest was a moment before, and on
// the far side a line that curls round to meet the ridge. As the crest
// reaches the main axis the last of the wedge blazes up along that axis and
// is gone. A hard hit with a lot of sound above the bass opens wider from
// the first, and is carried on to the cross axis.
//
// A kick is a cross: a narrow band along each axis, which the lens flares
// out toward the rim, so that the rim lights with it. It narrows to nothing
// in a moment and leaves a line along the main axis, and on the cross axis,
// where the lens folds the picture over, an ember each side that cools and
// shrinks.
//
// A hat is a sliver on the starting line, there and gone.
//
// And the sound itself is in all of it. What fills a sweep is as bright as
// the sound is loud just then, the treble at the marble's centre and the
// bass at its rim, and each line of the ruling burns as the sound is loud
// at that line's own place in the spectrum: so the light flickers as the
// hit rings, and is gone when the hit is. The waveform is laid along the
// marble's radius and turns each ring of the picture a little one way or
// the other, so that every line in the marble sways and shivers with the
// sound. (The two curves along the radius come from a driver,
// src/gfx/cats_eye.rs, which smooths them once a frame: see sounding.)
//
// The five voices (see preset_header.wgsl):
//
//   voice  what it does                         where                color
//   -----  -----------------------------------  -------------------  ------
//   KICK   a cross that flares at the rim and   along both axes and  KICK
//          narrows to nothing; then a line,     round the rim, and
//          and two embers that cool; and it     out past it as
//          pushes the marble a little bigger    beams; the embers
//          (kickSum)                            on the cross axis
//   SNARE  a sweep from each hit: a wedge that  from the starting    SNARE
//          opens from a sliver, goes hollow,    lines to the axes,
//          leaves its outline and blazes up as  and out past the
//          it arrives                           rim as beams
//   HATS   a tick (hatEnv): a sliver            on the starting      HATS
//                                               lines, half way out
//   BASS   swells with uBassLine: a haze that   along the main       BASS
//          widens and brightens                 axis, fullest at
//                                               the rim
//   TUNE   a bent ray for each note (noteEnv),  between the main     TUNE
//          that shoots out and draws back, and  axis and the
//          a fainter one that the tune holds:   starting line
//          they swing from the main axis to
//          the starting line as the pitch
//          rises (uNotePitches, uPitch)
//
// The kick's light and the snare's are drawn as a heat (see glow): the
// voice's color where it is warm, white-hot where it is hottest, and a deep
// shade of the same color at its edges and as it cools. Nothing else is
// drawn that way. (A sweep starts where a hat's sliver is, as a sliver too:
// in the snare's color, and it opens at once.) Red sees every figure a
// moment sooner than green does, and blue sees what comes a little later
// and what goes a little sooner: so what is arriving is edged with red, and
// what is leaving with green.
//
// Scenery, in pal() colors, dim: the marble's rim and a small star at the
// centre. With nothing playing the voices' colors are put away and the
// spectrum of the idle animation is drawn round the main axis, as a fine
// line with a glow inside it, swaying.
//
// Reactivity (uReact): the envelopes carry it. Besides them, a sweep takes
// 0.14 s at 1 and nearly twice that at 0 (less when the hits come thick:
// half the time since the hit before, down to 0.1 s); a kick's cross takes
// 0.11 s at 1 and twice that at 0, and its embers a third of a second and
// half a second. Edges are sharp from the middle up and soft toward 0, and
// the drums' light is dimmer (half as bright at 0) and comes on more
// slowly. The lines of the ruling flicker with the sound more closely
// toward 1; the waveform turns the picture less toward 0; and the bass's
// swell is lighter. The turning and the marble's size are not scaled.
//
// Nothing is kept from frame to frame, here or in the driver: every figure
// is placed by the age of its hit and the curves are what the sound is now,
// so the picture is the same at any frame rate.

// How much wider the flat picture is along its main axis than across it.
// The line the sweeps start from is atan(1 / STRETCH) from the main axis.
const STRETCH: f32 = 1.9;
// A sweep, in the picture folded about the starting line (see vanes): where
// on that line its tip begins, and the share of a sweep in which the tip
// gets e times nearer the centre; the slope of the front as it starts (1
// would be shut) and of the far edge while it waits; how far through the
// sweep the far edge starts to open and what is behind the front to go
// dark; how far behind the front the ridge follows, in sweeps; and how fast
// the dark spreads out from the tip, in the folded picture's units a sweep.
const TIP: f32 = 0.135;
const TIP_T: f32 = 0.24;
const OPEN: f32 = 0.82;
const SHUT: f32 = 0.75;
const WAIT: f32 = 0.42;
const LAG: f32 = 0.55;
const HOLLOW: f32 = 0.6;
// How hot a sweep's crest is, what fills it, its outline and its last blaze
// (see glow: 1 is the voice's color, well past that is white).
const CREST: f32 = 2.6;
const PLATEAU: f32 = 1.05;
const RIDGE: f32 = 1.9;
const BLAZE: f32 = 2.4;
// Half the width of the lines of a sweep's outline, in the flat picture's
// units.
const THIN: f32 = 0.0045;
// How much sooner red sees everything than green does, in sweeps. (Blue
// sees what comes half as much later, and what goes a little sooner.)
const LEAD: f32 = 0.02;
// A kick's cross: half the width of its arms in the flat picture, for the
// softest kick in the barest mix, and how much a hard kick in a full mix
// adds to that.
const ARM: f32 = 0.018;
const ARM_MORE: f32 = 0.035;
// How far out in the flat picture the lens folds it over (as far as the
// flat picture is seen at all: 2 / sqrt(27)), and how big a kick's embers
// there are as they start.
const FOLD: f32 = 0.385;
const EMBER: f32 = 0.032;
// A hat's sliver: where on the starting line its tip is.
const SLIVER: f32 = 0.115;
// How differently red and blue bend from green. Past the rim: how far red
// is turned from the other two, in radians, and how bright the light is.
const SPLIT: f32 = 0.03;
const TWIST: f32 = 0.05;
const SPILL: f32 = 0.8;
// Out there a crest is a beam, with what is behind it beside it (GLARE of
// what that is in the marble), and the ruled light is faint rays (as hot as
// RAYS, where a crest is 2.6): how far the beam and the rays get, in the
// marble's radii, before they have cooled to a third, and how far all of
// it gets before it has dimmed to a third.
const BEAM: f32 = 0.7;
const GLARE: f32 = 0.9;
const RAYS: f32 = 0.5;
const THROW: f32 = 0.2;
const REACH: f32 = 1.5;
// The marble's ruling: fine lines that run out from its centre, LINES of
// them between the cross axis and the main one, evenly spaced in the cosine
// of their angle from the main axis, so that they crowd toward the cross
// axis (48, measured off the clip). The drums' light is drawn on them: on a
// line it is LINE_HEAT times as hot as it would be unruled; midway between
// two lines COOLER times, and BETWEEN times as bright. Red is ruled a
// little finer than green and blue a little coarser, by FRINGE of the
// count, so the lines are white by the cross axis, where the three agree,
// and fringed toward the main one.
const LINES: f32 = 48.0;
const LINE_HEAT: f32 = 1.2;
const COOLER: f32 = 0.72;
const BETWEEN: f32 = 0.35;
const FRINGE: f32 = 0.005;
// The shortest a sweep takes, in seconds, however thick the hits come, and
// how close on the heels of another a hit burns cooler.
const FASTEST: f32 = 0.10;
const CROWDED: f32 = 0.25;
// How far a tune's ray bends away from straight, in radians for each unit
// of the flat picture: through the lens that makes it a leaf.
const LEAF: f32 = 1.1;
// How far the waveform turns the picture, in radians at full level: by its
// slow swing, and by its fine shiver on top of that.
const SWAY: f32 = 0.06;
const SHIVER: f32 = 0.012;
// The driver's table (see sounding): its entries, and how far out the last
// of them is, in the marble's radii.
const STEPS: f32 = 512.0;
const SPAN: f32 = 1.6;

// How loud the sound is at the place along the marble's radius that is
// being drawn (set in scene: it is the same for all three colors).
var<private> cSound: f32;

// Coverage of a line of half-width w at distance d, where one pixel is px. A
// line thinner than a pixel is drawn a pixel wide and dimmed instead.
fn stroke(d: f32, w: f32, px: f32) -> f32 {
  let ww = max(w, 0.5 * px);
  return clamp((ww - d) / px + 0.5, 0.0, 1.0) * min(1.0, w / (0.5 * px));
}

// How much of a pixel is inside an edge that is d inside it (negative:
// outside), where one pixel is px.
fn cover(d: f32, px: f32) -> f32 {
  return clamp(d / px + 0.5, 0.0, 1.0);
}

// In the picture folded about the starting line, s is the larger and w the
// smaller of a point's two distances to the axes (the one along the main
// axis divided by STRETCH), so the starting line is w = s. This is how far
// the point is inside the line that runs out from (c, c) on the starting
// line with slope k, w = c + k (s - c), in the flat picture's own units
// (negative: outside it). `onmain` is 1 on the main axis's side of the
// starting line and 0 on the other.
fn within(s: f32, w: f32, c: f32, k: f32, onmain: f32) -> f32 {
  let f = (w - c) - k * (s - c);
  let gm = sqrt(1.0 + k * k / (STRETCH * STRETCH));
  let gc = sqrt(1.0 / (STRETCH * STRETCH) + k * k);
  return f / mix(gc, gm, onmain);
}

// Where a sweep's tip is on the starting line, t sweeps after its hit.
fn tipAt(t: f32) -> f32 {
  return TIP * exp(-max(t, 0.0) / TIP_T);
}

// What light as hot as h and as bright as l adds, the way a filament glows:
// x of a deep shade of the voice's color (while it is cool), y of the color
// itself (all of it at 1), and z of white (well past that, white-hot).
fn glow(h: f32, l: f32) -> vec3f {
  let k = sstep(0.2, 0.6, h);
  let b = min(h, 1.4) * l / max(h, 1e-4);
  return vec3f((1.0 - k) * b, 1.15 * k * b, max(h - 1.2, 0.0) * l / max(h, 1e-4));
}

// A voice's color lit as glow() says.
fn lamp(c: vec3f, lit: vec3f) -> vec3f {
  let m = max(max(c.r, c.g), max(c.b, 1e-3));
  return pow(c / m, vec3f(14.0)) * m * lit.x + c * lit.y + vec3f(lit.z);
}

// The sound at r radii from the marble's centre, from the table the driver
// (src/gfx/cats_eye.rs) writes once a frame: how loud it is there (0..1: the
// treble at the centre, the bass at the rim and beyond; in the broad, half
// a dozen bands of the spectrum, so that it draws a curve and not a comb),
// and the waveform's slow swing there and its shiver (-1..1: about a
// hundredth of a second of it is laid from the centre to the rim). The
// driver smooths them, which here would take scores of readings at every
// pixel, and they come as floats, fine enough to draw with.
fn sounding(r: f32) -> vec3f {
  let at = clamp(r / SPAN, 0.0, 1.0) * (STEPS - 1.0);
  let i = i32(floor(at));
  return mix(driveData(i).xyz, driveData(min(i + 1, i32(STEPS) - 1)).xyz, at - floor(at));
}

// The flat picture at q (main axis along x), where one pixel covers px of
// it. r is how far from the marble's centre this is being seen, in its
// radii, and `out` how far past the rim, for the color being drawn (each
// has its own rim, and its own ruling: tint is 1 for red, 0 for green and
// -1 for blue).
fn vanes(q: vec2f, px: f32, r: f32, out: f32, tint: f32) -> vec3f {
  let live = 1.0 - uIdle;
  let u = abs(q.x);
  let v = abs(q.y);
  let rho = max(length(q), 1e-5);
  // Fold about the starting line.
  let x = u / STRETCH;
  let s = max(x, v);
  let w = min(x, v);
  let g = w / max(s, 1e-5);
  let d = length(vec2f(x, v));
  let spill = step(1e-5, out);
  let inside = 1.0 - spill;
  // 1 on the main axis's side of the starting line, 0 on the other: with a
  // ramp between (`main`, `side`), and without (`onmain`).
  let near = clamp((x - v) / (x + v + 1e-5), 0.0, 1.0);
  let side = sstep(0.0, 0.35, near);
  let main = sstep(0.0, 0.1, near);
  let onmain = step(v, x);

  let pace = mix(0.26, 0.14, uReact);
  let amp = mix(0.5, 1.0, uReact);
  // Edges are sharp from the middle up and soft toward 0.
  let pxs = px + 0.012 * (1.0 - sstep(0.0, 0.6, uReact));
  let rise = 0.018 * (1.0 + 2.5 * (1.0 - uReact));

  let loud = cSound;
  // How much sound there is above the bass.
  let above = clamp(0.6 * (uMid + uTreb), 0.0, 1.0) * live;

  var col = vec3f(0.0);

  // Scenery: a small star at the centre; and with nothing playing, the
  // spectrum round the main axis, as a fine line and a glow inside it.
  let hue = uHarmony + 0.3 * g;
  col += pal(hue + 0.5) * exp(-min(u, v) / 0.004 - rho / 0.05) * (0.06 + 0.2 * uLevel) * inside;
  let curve = 0.05 + 0.85 * loud;
  let off = abs(w - curve * s);
  col += pal(hue) * (stroke(off, 0.0012, px) + 0.3 * exp(-off / 0.006)) * 0.45 * uIdle * inside * side;
  col += pal(hue + 0.25) * (1.0 - sstep(0.6 * curve, curve, g)) * 0.2 * uIdle * inside * side;

  // BASS: a haze along the main axis that widens with the bass line, and
  // is at its fullest at the rim.
  let low = sstep(0.15, 0.9, uBassLine) * live * mix(0.67, 1.33, uReact);
  let gw = 0.12 + 0.40 * low * low;
  let haze = exp(-g * g / (gw * gw)) * (0.22 + 0.78 * sstep(0.0, 1.0, r));
  col += bassCol() * low * haze * 0.3 * inside * side;

  // TUNE: a bent ray for each note, between the main axis and the starting
  // line as the note is low or high (30 Hz on the one, 16 kHz on the
  // other), that shoots out and draws back.
  let phi = atan2(w, s);
  var sing = vec3f(0.0);
  // (All of it is multiplied by this in the end.)
  if (inside * main > 0.0) {
    for (var k = 0; k < 4; k++) {
      let e = noteEnv(k);
      if (e < 0.003) {
        continue;
      }
      let p = G.note_pitches[k];
      let gk = select(mix(0.25, 0.7, uPitch), clamp(log2(440.0 * exp2((p - 69.0) / 12.0) / 30.0) / 9.06, 0.05, 0.95), p > 0.0);
      let th = atan(gk) + LEAF * d * (1.0 - gk);
      let by = d * abs(sin(phi - th));
      let far = 0.3 + 0.9 * e;
      sing += noteCol(k) * (e * (stroke(by, 0.0025, px) + 0.45 * exp(-by / 0.008)) * (1.0 - sstep(0.5 * far, far, r)) * 1.8);
    }
  }
  // And a fainter one that the tune holds, where it sits.
  let th0 = atan(mix(0.25, 0.7, uPitch)) + LEAF * d * 0.5;
  sing += tuneCol() * (0.22 * sstep(0.05, 0.5, uTune) * live * exp(-d * abs(sin(phi - th0)) / 0.006) * (1.0 - sstep(0.3, 0.7, r)));
  col += sing * inside * main;

  // The ruling here: 1 on a line and 0 midway between two, and whether the
  // lines are far enough apart to draw (toward the centre they are not).
  let count = LINES * (1.0 + FRINGE * tint);
  let ph = count * u / rho;
  let on = 0.5 + 0.5 * cos(TAU * ph);
  let ruling = on * on * sqrt(on);
  let drawn = 1.0 - sstep(0.22, 0.55, fwidth(ph));
  // Each line burns as the sound is loud at its own place in the spectrum,
  // the bass along the axes and the treble by the starting lines: so the
  // ruling flickers line by line, in the marble and out past its rim.
  let cl = clamp(floor(ph + 0.5) / count, 0.0, 1.0);
  let xl = cl / STRETCH;
  let vl = sqrt(1.0 - cl * cl);
  let line = mix(0.015, 0.985, min(xl, vl) / max(max(xl, vl), 1e-5));
  let streak = clamp(0.25 + 1.6 * mix(spec(line), fastSpec(line), 0.3 + 0.7 * uReact), 0.0, 1.25);
  // Ruled light is dimmer between two lines.
  let hatch = mix(1.0, BETWEEN + (1.0 - BETWEEN) * ruling, drawn);
  // Red sees everything a little sooner than green; blue sees what comes a
  // little later and what goes a little sooner. So what is arriving is
  // edged with red, and what is leaving with green.
  let sooner = LEAD * (max(tint, 0.0) - 0.5 * max(-tint, 0.0));
  let gone = LEAD * (max(tint, 0.0) + 1.3 * max(-tint, 0.0));

  // SNARE: the sweeps, each as a heat (see glow) in its own shade.
  var sweeps = vec3f(0.0);
  for (var k = 0; k < 4; k++) {
    let age = G.snare_ages[k];
    // The time since the hit before this one: a sweep takes half of it at
    // most, and a hit hard on another's heels burns cooler.
    let gap = G.snare_ages[min(k + 1, 3)] - G.snare_ages[min(k, 2)];
    let t0 = age / min(pace, max(0.5 * gap, FASTEST));
    if (t0 > 1.9) {
      continue;
    }
    var lit = vec3f(0.0);
    let hard = mix(0.45, 1.0, G.snare_hits[k]) * mix(0.5, 1.0, sstep(FASTEST, CROWDED, gap));
    // How big this hit's light is: big for a hard hit with a lot of sound
    // above the bass, and small otherwise.
    let full = sstep(0.5, 1.0, hard) * sstep(0.6, 1.0, above);
    let e = sstep(0.0, rise, age) * hard;
    let hot = mix(0.8, 1.0, hard);
    let tin = t0 + sooner;
    let tout = t0 + gone;

    // The tip, the front on the main axis's side of the starting line and
    // the far edge on the other: the far edge waits, for a small hit, and
    // opens from the first for a big one. (Past the rim the tip is at the
    // centre from the first, so what leaves the marble leaves as straight
    // beams.)
    let c = tipAt(tin) * inside;
    let m = OPEN * clamp(1.0 - tin, 0.0, 1.0);
    let n = SHUT * clamp(min(1.0 - full * tin / 0.9, 1.0 - (tin - WAIT) / 0.62), 0.0, 1.0);
    let df = within(s, w, c, m, 1.0);
    let de = within(s, w, c, n, 0.0);
    let reached = mix(cover(de, pxs), cover(df, pxs), onmain);
    // How far behind the front this is, in sweeps, and how far behind the
    // far edge (counted on through the starting line).
    let slope = (w - c) / max(s - c, 1e-4);
    let xs = max(slope - m, 0.0) / OPEN;
    let xc = mix(max(slope - n, 0.0) / SHUT, (1.0 - n) / SHUT + max(1.0 - slope, 0.0) / OPEN, onmain);

    // The ruling as this sweep lights it: the lines run out from its tip,
    // so they are bent while the tip is on its way, and straight after.
    // On a line the light is hotter, and between two cooler and dimmer.
    let tu = u - STRETCH * c;
    let tv = v - c;
    let td = max(length(vec2f(tu, tv)), 1e-5);
    let on2 = 0.5 + 0.5 * cos(TAU * count * tu / td);
    let ruling2 = on2 * on2 * sqrt(on2);
    let drawn2 = 1.0 - sstep(0.22, 0.55, count * abs(tv) * px / (td * td));
    let rule = mix(1.0, COOLER + (LINE_HEAT * (0.6 + 0.32 * streak) - COOLER) * ruling2, drawn2);
    let shade = mix(1.0, BETWEEN + (1.0 - BETWEEN) * ruling2, drawn2);

    // The front as it was LAG ago, carried on through the starting line to
    // the cross axis: the ridge. What is between the front and it is the
    // band; what is behind it, as far as the far edge, the splash.
    let t2 = tout - LAG;
    let c2 = tipAt(t2) * inside;
    let m2 = OPEN * clamp(1.0 - t2, 0.0, 1.0);
    let dr = ((v - c2) - m2 * (x - c2)) / sqrt(1.0 + m2 * m2 / (STRETCH * STRETCH));
    let past = cover(dr, pxs);
    let late = sstep(0.0, 0.12, t2);

    // The crest: white-hot, broad at first (broader for a big hit) and a
    // fine line by the end.
    let wide = (0.04 + 0.22 * exp(-tin / 0.3)) * (1.0 + 0.8 * full);
    let crest = CREST * exp(-xs / wide) * main * hot;
    // The band is full at first, and then goes dark from the tip outward
    // (a big hit's stays).
    let dark = HOLLOW * max(tout - WAIT, 0.0) * (1.0 - full);
    let band = (1.0 - past) * sstep(dark - 0.035, dark + 0.005, s - c);
    // The splash is warmer and dimmer toward the far edge. A small hit's
    // goes out; a big one's goes hollow from the ridge outward, and what is
    // left travels with the far edge to the cross axis, and narrows there.
    let stay = mix(0.5, 1.5, full);
    let wave = mix(3.0, 0.4, sstep(0.3, 0.8, tout)) * (1.0 - sstep(0.95, 1.5, tout));
    let splash = past * (1.0 - sstep(wave - 0.05, wave + 0.05, xc)) * (1.0 - sstep(stay, stay + 0.14, tout));
    let warm = mix(0.3 + 0.7 * sstep(0.0, 0.14, xc), 1.0, onmain);
    // What a small hit's splash leaves: the ridge, and on the far side of
    // the starting line a line that runs out along the far edge, turns as
    // far out as the ridge's own tip and comes round to the starting line.
    let far = c2 * sqrt(STRETCH * STRETCH + 1.0);
    let ridge = stroke(abs(dr), THIN * (1.0 - 0.4 * max(-tint, 0.0)), px) * step(c2, s) * onmain * (1.0 - sstep(0.95, 1.25, t2));
    let bend = 0.45 * far + 1e-4;
    let turn = clamp(0.5 + 0.5 * (far - rho - de) / bend, 0.0, 1.0);
    let curl = mix(far - rho, de, turn) - bend * turn * (1.0 - turn);
    let hook = stroke(abs(curl), THIN, px) * (1.0 - onmain) * (1.0 - sstep(0.5, 0.8, t2)) * (1.0 - full);
    // And as the front gets to the main axis, the band blazes up: white-hot
    // along the axis, and gone as the ridge gets there too.
    let last = sstep(0.86, 1.0, tin) * (1.0 - sstep(1.25, 1.5, tin));
    let blaze = (0.5 * exp(-g / 0.22) + BLAZE * exp(-g / 0.07)) * hot;

    // What fills the band and the splash is as bright as the sound is loud
    // just now, at this place along the marble's radius: so it flickers as
    // the hit rings, and is gone when the hit is, before its outline.
    let ring = mix(0.4, 1.0, sstep(0.05, 0.45, loud));
    let hp = PLATEAU * hot * rule;
    lit += (glow(crest, crest * reached * e)
      + glow(hp, hp * shade * band * ring * reached * e)
      + glow(hp * warm, hp * warm * shade * splash * ring * reached * e)
      + glow(RIDGE * hot, RIDGE * hot * max(ridge, hook) * late * e)
      + glow(blaze, blaze * last * (1.0 - past) * reached * e)) * inside;

    // Past the rim: the crest as a beam, with the light behind it beside
    // it while that lasts, and the ruled lines carried on as faint rays.
    let glare = GLARE * 1.9 * (1.0 - sstep(WAIT, WAIT + 0.3, tout)) * exp(-xs / 0.2);
    let rays = RAYS * above * streak * (0.2 + 0.8 * mix(0.34, ruling, drawn)) * (1.0 - sstep(stay, stay + 0.22, tout));
    let hs = (crest * exp(-out / BEAM) + mix(rays * exp(-out / THROW), glare * exp(-out / BEAM), main)) * (1.0 - sstep(1.0, 1.7, tin));
    lit += glow(hs, hs * reached * e * exp(-out / REACH)) * spill;
    sweeps += lamp(snareCol(k), lit);
  }
  // (What leaves the marble is blue above all, with less of green and
  // least of red.)
  let dye = mix(1.0, mix(mix(0.22, 0.08, max(tint, 0.0)), 1.0, max(-tint, 0.0)), spill);
  col += sweeps * amp * mix(1.0, SPILL, spill) * dye;

  // KICK: a cross each, as a heat. Its arms are narrow bands along the two axes
  // of the flat picture, ruled along their length, which the lens flares
  // out toward the rim (and so the rim lights with them). They narrow to
  // nothing, the one along the cross axis first; what is left is a line
  // along the main axis, and an ember on the cross axis each side, where
  // the lens folds the picture over, that cools and shrinks. (kpace is how
  // long the cross takes, and klast the embers, in seconds.)
  var crosses = vec3f(0.0);
  let kpace = mix(0.24, 0.11, uReact);
  let klast = mix(0.55, 0.36, uReact);
  for (var k = 0; k < 4; k++) {
    let age = G.kick_ages[k];
    if (age > klast + 0.05) {
      continue;
    }
    var lit = vec3f(0.0);
    let gap = G.kick_ages[min(k + 1, 3)] - G.kick_ages[min(k, 2)];
    let t = age / min(kpace, max(0.5 * gap, 0.07)) + sooner;
    let hard = mix(0.5, 1.0, G.kick_hits[k]) * mix(0.6, 1.0, sstep(FASTEST, CROWDED, gap));
    let e = sstep(0.0, rise * (1.0 + 2.0 * (1.0 - uReact)), age) * hard;
    let hot = mix(0.8, 1.0, hard);
    // Half the width of the arms as they start, and as they are now.
    let b0 = ARM + ARM_MORE * hard * (0.35 + 0.65 * above);
    let bm = b0 * pow(max(1.0 - t, 0.0), 1.5) + 1e-4;
    let bc = 0.8 * b0 * pow(max(1.0 - t / 0.6, 0.0), 1.5) + 1e-4;
    // The arm along the cross axis shortens as it narrows.
    let long = 0.75 * max(1.0 - t / 0.6, 0.0);
    // (Their edges are soft, by a third of their width: at the rim, where
    // the lens shows them large, a hard edge would end the lit rim short.)
    let am = sstep(-0.5 * pxs, 0.35 * bm + 0.5 * pxs, bm - v);
    let ac = sstep(-0.5 * pxs, 0.35 * bc + 0.5 * pxs, bc - u) * (1.0 - sstep(long - 0.2, long + 0.02, v));
    // Each is ruled along its length: a few lines in the one along the main
    // axis, many fine ones in the other. On a line it is the color; midway
    // between two a deep shade of it; and white-hot along the middle.
    let pm = 2.5 * v / b0;
    let pc = 5.0 * u / b0;
    let lm = 0.5 + 0.5 * cos(TAU * pm);
    let lc = 0.5 + 0.5 * cos(TAU * pc);
    let rm = mix(1.0, lm * lm, 1.0 - sstep(0.22, 0.55, 2.5 * px / b0));
    let rc = mix(0.6, lc * lc, 1.0 - sstep(0.22, 0.55, 5.0 * px / b0));
    let hm = (0.45 + 1.75 * sstep(0.0, 0.75, (bm - v) / bm)) * mix(0.75, 1.0, rm) * hot;
    let hc = (0.4 + 1.2 * sstep(0.0, 0.75, (bc - u) / bc)) * mix(0.55, 1.0, rc) * hot;
    // What they leave: a white-hot line along the main axis, with a glow
    // of the deep shade about it.
    let after = sstep(0.5, 0.9, t) * (1.0 - sstep(1.0, 1.5, t));
    let hl = 2.2 * hot;
    lit += (glow(hm, hm * am * e) + glow(hc, hc * ac * (1.0 - am) * e)
      + glow(hl, hl * stroke(v, 0.0022, px) * after * e) + glow(0.4, 0.4 * exp(-v / 0.02) * after * e))
      * mix(1.0, 0.5 * exp(-out / (0.5 * BEAM)), spill);
    // And the embers: hottest in the middle, and as they start. (Each is
    // twice as long along the fold as across it.)
    let cool = (age + sooner * kpace) / klast;
    let size = EMBER * (0.6 + 0.4 * hard) * (1.0 - 0.6 * cool);
    let dk = length(vec2f(0.5 * u, v - FOLD)) / size;
    let he = 1.7 * hot * exp(-dk * dk) * pow(max(1.0 - cool, 0.0), 1.5);
    lit += glow(he, he * sstep(0.25, 0.6, t) * e) * inside;
    crosses += lamp(kickCol(k), lit);
  }
  col += crosses * amp * mix(1.0, SPILL, spill) * dye;

  // HATS: a sliver on each starting line, there and gone.
  var tick = vec3f(0.0);
  for (var k = 0; k < 4; k++) {
    let e = hatEnv(k);
    if (e < 0.003) {
      continue;
    }
    let dh = within(s, w, SLIVER * (1.0 - 0.3 * e), mix(0.86, 0.68, G.hat_hits[k]), onmain);
    tick += hatCol(k) * (e * cover(dh, pxs));
  }
  col += tick * hatch * (0.5 + 1.2 * uTreb) * 1.6 * inside;

  return col;
}

fn scene(uv: vec2f) -> vec3f {
  let ps = aspect(uv);
  let live = 1.0 - uIdle;

  // The marble: bigger in a full mix, a little bigger with the bass line,
  // and pushed out by each kick.
  let full = sstep(0.2, 0.9, uEnergy) * live;
  let low = sstep(0.15, 0.9, uBassLine) * live;
  let R = (0.78 + 0.30 * full + 0.04 * low + 0.06 * uIdle) * (1.0 + 0.05 * kickSum());

  // It turns slowly, a little faster when the music is louder.
  let p0 = rot(0.13 * uTime + 0.05 * uPhase) * (ps / R);
  let r2 = dot(p0, p0);
  let r = sqrt(r2);
  let sound = sounding(r);
  cSound = sound.x;

  // And the waveform turns each ring of it a little one way or the other:
  // by its slow swing the most, and by its shiver a little.
  let turn = (uLevel * live * mix(0.45, 1.0, uReact) + 0.3 * uIdle) * (SWAY * sound.y + SHIVER * sound.z)
    * (1.0 - sstep(0.95, 1.15, r));
  let p = rot(turn) * p0;
  // A pixel, in the marble's units.
  let pxb = 2.0 / (uRes.y * R);

  // Each color through its own lens. A pixel covers more of the flat
  // picture where the lens squeezes it.
  let kr = 1.0 - SPLIT;
  let kb = 1.0 + SPLIT;
  let fr = 1.0 - kr * r2;
  let fg = 1.0 - r2;
  let fb = 1.0 - kb * r2;
  // Past the rim red is turned aside from the other two, so a beam that
  // gets out leaves as two: a blue one, and a fainter warm one beside it.
  let tw = TWIST * sstep(1.0, 1.08, r);
  var col = vec3f(
    vanes(rot(tw) * p * fr, pxb * max(abs(fr), abs(1.0 - 3.0 * kr * r2)), r, max(r - 1.0 / sqrt(kr), 0.0), 1.0).r,
    vanes(p * fg, pxb * max(abs(fg), abs(1.0 - 3.0 * r2)), r, max(r - 1.0, 0.0), 0.0).g,
    vanes(p * fb, pxb * max(abs(fb), abs(1.0 - 3.0 * kb * r2)), r, max(r - 1.0 / sqrt(kb), 0.0), -1.0).b,
  );

  // Scenery: the rim of the glass.
  let ring = stroke(abs(r - 1.0) * R, 0.0022, 2.0 / uRes.y);
  col += pal(uHarmony + 0.4) * ring * (0.10 + 0.25 * uLevel + 0.10 * uIdle);

  return col;
}
