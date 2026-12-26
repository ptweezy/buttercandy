// Tonnetz: the harmony, as a walk across the lattice of tones.
//
// Every point of the lattice is a pitch class. A step to the right is a fifth
// up, a step up and to the right a major third up, a step up and to the
// left a minor third down; so each triangle is a triad, its corners its three
// notes, pointing up if it is major and down if it is minor:
//
//          A ------- E ------- B
//         / \   C   / \   G   /
//        /   \     /   \     /          a step right: up a fifth
//       / Am  \   / Em  \   /           up and right: up a major third
//      F ------- C ------- G            up and left:  down a minor third
//
// Two chords that share two notes share an edge: from C, A minor is one step
// away (the relative), E minor another (the leading-tone exchange) and C
// minor a third (the parallel). The music's chord lights its triangle, and
// each change steps to the nearest triangle of the new chord, so a
// progression walks a path across the lattice, and one that comes back to
// where it began draws a closed loop. The key's own six chords are shaded on
// the paper, its home chord a little more.
//
//   KICK   a wave out from the chord, lighting the lattice as it passes.
//   SNARE  a crack along one line of the lattice, running out both ways from
//          the chord.
//   HATS   glints on the rims of the notes, round the edge of the picture.
//   BASS   a ring swelling round the bass note.
//   TUNE   every note lit as strongly as it sounds, each of the twelve in
//          its own shade, the chord's triangle in its root's, and the walk.
//
// The driver (src/gfx/tonnetz.rs) keeps the walk. uDrive[0]: the view's
// middle on the plane, how many steps the walk has, and seconds since the
// last. uDrive[1] and uDrive[2]: the triangle the walk is on and the one
// before (its first corner, and 1 if it is minor; -1000 for none). The table
// holds the steps, newest first: each the middle of its triangle on the
// plane, seconds since, and how sure the chord was.

// The lattice's step on the screen, in aspect() units, and the height of a
// row of it, in steps.
const SIDE: f32 = 0.36;
const ROW: f32 = 0.8660254;

fn toPlane(ij: vec2f) -> vec2f {
  return vec2f(ij.x + 0.5 * ij.y, ij.y * ROW);
}

fn toLattice(w: vec2f) -> vec2f {
  let b = w.y / ROW;
  return vec2f(w.x - 0.5 * b, b);
}

fn pcOf(ij: vec2f) -> i32 {
  // (The octaves on top keep it from below zero, where OpenGL leaves open
  // what the remainder is.)
  return (7 * i32(ij.x) + 4 * i32(ij.y) + 1200000) % 12;
}

// Whether pitch class pc is in the key on `tonic`, major or (natural) minor.
fn inKey(pc: i32, tonic: i32, minor: bool) -> bool {
  let d = (pc - tonic + 12) % 12;
  // The scale's steps, as bits: 0 2 4 5 7 9 11, or 0 2 3 5 7 8 10.
  let bits = select(0xAB5u, 0x5ADu, minor);
  return ((bits >> u32(d)) & 1u) == 1u;
}

fn triadInKey(root: i32, minor: bool, tonic: i32, keyMinor: bool) -> bool {
  return inKey(root, tonic, keyMinor) && inKey(root + select(4, 3, minor), tonic, keyMinor)
    && inKey(root + 7, tonic, keyMinor);
}

// HATS: each tick picks a new scatter of notes to glint, about `share` of
// them. The light the note at lattice point `id` glints with.
fn glints(id: vec2f, share: f32) -> vec3f {
  var glint = vec3f(0.0);
  for (var k = 0; k < 4; k++) {
    let en = hatEnv(k);
    if (en > 0.003 && hash21(id + 7.3 * (uHatN - f32(k))) > 1.0 - share) {
      glint += hatCol(k) * en;
    }
  }
  return glint;
}

// The middle of the triangle with first corner ij, on the plane.
fn triangleMiddle(ij: vec2f, minor: bool) -> vec2f {
  return toPlane(ij + vec2f(select(1.0, 2.0, minor) / 3.0));
}

fn scene(uv: vec2f) -> vec3f {
  let px = pixel();
  let react = mix(0.35, 1.0, uReact);
  // The kick pushes the lattice toward the viewer, and lets it back.
  let push = 1.0 + 0.045 * kickSum() * react;
  let zoom = SIDE * push;
  let p = aspect(uv);
  let w = p / zoom + uDrive[0].xy;
  let pxw = px / zoom;

  // The triangle this pixel is in, and its chord.
  let ab = toLattice(w);
  let ij = floor(ab);
  let f = ab - ij;
  let minor = f.x + f.y > 1.0;
  let pc0 = pcOf(ij);
  let root = select(pc0, (pc0 + 4) % 12, minor);
  // How far in from each of its edges the pixel is (barycentric), and so
  // how far from the nearest edge, in steps.
  let bary = select(vec3f(1.0 - f.x - f.y, f.x, f.y), vec3f(f.x + f.y - 1.0, 1.0 - f.x, 1.0 - f.y), minor);
  let edge = min(bary.x, min(bary.y, bary.z)) * ROW;

  var col = paperGround();
  // Harmony is the tune's: with no tune playing (drums alone, or the bass)
  // there is none to show.
  let tuneOn = sstep(0.03, 0.2, uTune) * (1.0 - uIdle);

  // ---- The key ---------------------------------------------------------------
  let tonic = i32(round(uKeyTonic));
  let keyMinor = uKeyMinor > 0.5;
  let keySure = sstep(0.05, 0.4, uKeySure) * tuneOn;
  if (triadInKey(root, minor, tonic, keyMinor)) {
    let home = root == tonic && minor == keyMinor;
    col += pal(0.62) * select(0.022, 0.05, home) * keySure;
  }

  // ---- The lattice -------------------------------------------------------------
  // The paper fades away from the middle, where the music is.
  let far = mix(1.0, 0.4, sstep(0.5, 1.9, length(p)));
  col += paperInk(0.3) * ink(edge * zoom, 0.45 * px, px) * far;

  // ---- The chord ---------------------------------------------------------------
  let since = uDrive[0].w;
  let now = uDrive[1];
  let was = uDrive[2];
  let sure = sstep(0.2, 0.7, uChordSure) * tuneOn;
  let isNow = all(ij == now.xy) && minor == (now.z > 0.5);
  let isWas = all(ij == was.xy) && minor == (was.z > 0.5);
  let same = now.x > -999.0 && root == i32(round(uChordRoot)) && minor == (uChordMinor > 0.5);
  var lit = 0.0;
  if (isNow) {
    lit = sure * sstep(0.0, 0.2, since);
  } else if (isWas) {
    lit = sure * sstep(0.5, 0.0, since);
  } else if (same) {
    // The same chord, elsewhere in the lattice: the lattice repeats.
    lit = 0.18 * sure;
  }
  // A pane of light, brightest just inside its rim.
  col += shadeOf(TUNE, f32(root) / 12.0) * lit * (0.16 + 0.55 * exp(-edge / 0.05) * sstep(0.0, 1.5 * pxw, edge));

  // ---- The walk ----------------------------------------------------------------
  let steps = i32(uDrive[0].z);
  var walk = 0.0;
  var stops = 0.0;
  // How far off a step's dot still shows, and a little more. (Its line shows
  // less far.)
  let shows = 1.01 * (0.035 + pxw);
  var b = driveData(0);
  for (var k = 0; k < steps; k++) {
    let a = b;
    let last = k + 1 == steps;
    if (!last) { b = driveData(k + 1); }
    // (Most steps are nowhere near.)
    if (any(abs(2.0 * w - a.xy - b.xy) > abs(a.xy - b.xy) + 2.0 * shows)) { continue; }
    let fade = exp(-a.z / 45.0) * mix(0.45, 1.0, sstep(0.3, 0.8, a.w));
    stops = max(stops, (1.0 - sstep(0.035 - pxw, 0.035 + pxw, length(w - a.xy))) * fade);
    if (!last) {
      // The newest step is drawn as it is taken.
      let head = select(a.xy, mix(b.xy, a.xy, sstep(0.0, 0.4, since)), k == 0);
      walk = max(walk, ink(segment(w, b.xy, head) * zoom, 0.0032, px) * fade);
    }
  }
  col += tuneCol() * (0.75 * walk + 0.9 * stops) * tuneOn;

  // ---- The notes ---------------------------------------------------------------
  // The corner of this triangle nearest the pixel.
  let c1 = ij + vec2f(1.0, 0.0);
  let c2 = ij + vec2f(0.0, 1.0);
  var node = select(ij, ij + vec2f(1.0, 1.0), minor);
  var nd = length(w - toPlane(node));
  if (length(w - toPlane(c1)) < nd) {
    node = c1;
    nd = length(w - toPlane(c1));
  }
  if (length(w - toPlane(c2)) < nd) {
    node = c2;
    nd = length(w - toPlane(c2));
  }
  let pc = pcOf(node);
  let center = toPlane(node);
  let level = chroma(pc) * (1.0 + 1.2 * noteSum()) * max(tuneOn, 0.5 * uIdle);
  let lit2 = sstep(0.12, 1.0, level);
  // A note is as big and as bright as it sounds.
  let R = 0.12 + 0.05 * lit2;
  let disc = 1.0 - sstep(R - pxw, R + pxw, nd);
  col = mix(col, paperGround() + shadeOf(TUNE, f32(pc) / 12.0) * lit2 * 0.75, disc);
  let kin = inKey(pc, tonic, keyMinor);
  col += paperInk(0.62) * ink((nd - R) * zoom, 0.55 * px, px) * select(1.0, mix(1.0, 2.4, keySure), kin) * far;
  // The key's home note, ringed twice.
  if (pc == tonic) {
    col += paperInk(0.62) * ink((nd - R * 1.3) * zoom, 0.45 * px, px) * 2.0 * keySure;
  }
  // Its name.
  let size = 0.021 * zoom;
  let name = label(w * zoom, (center - vec2f(0.0, 3.5 * 0.021)) * zoom, size, px, noteName(pc), noteNameLength(pc), 0.5);
  col = mix(col, mix(paperInk(0.62) * 3.2 * far, paperGround(), sstep(0.3, 0.7, lit2)), name);

  // ---- The voices --------------------------------------------------------------
  let here = select(uDrive[0].xy, triangleMiddle(now.xy, now.z > 0.5), now.x > -999.0);
  let fromHere = length(w - here);

  // BASS: a ring round the bass note nearest the chord.
  let bassOn = sstep(0.08, 0.7, uBassLine) * (1.0 - uIdle);
  if (uBassNote >= 0.0 && bassOn > 0.0) {
    let bassPc = i32(round(uBassNote));
    var best = vec2f(0.0);
    var bestD = 1e9;
    let near = floor(toLattice(here));
    let off = bassPc - pcOf(near);
    for (var j = -2; j <= 2; j++) {
      // (Where along this row it is, from two to the left. A step along is
      // seven semitones, and seven times seven is one more than whole
      // octaves: so seven times the gap is how many steps it takes. The
      // twelve octaves on top are for the remainder, as in pcOf.)
      let i = (7 * (off - 4 * j) + 146) % 12 - 2;
      if (i <= 2) {
        let q = near + vec2f(f32(i), f32(j));
        let d = length(toPlane(q) - here);
        if (d < bestD) {
          bestD = d;
          best = q;
        }
      }
    }
    let bd = length(w - toPlane(best));
    let ringR = R * (1.5 + 0.7 * uBassLine);
    col += shadeOf(BASS, f32(bassPc) / 12.0) * bassOn * (ink((bd - ringR) * zoom, (0.004 + 0.005 * uBassLine), px) * 1.2
      + 0.25 * exp(-max(bd - R, 0.0) / 0.08) * (1.0 - disc));
  }

  // KICK: a wave out from the chord, lighting the lattice where it passes.
  var wave = vec4f(0.0);
  for (var k = 0; k < 4; k++) {
    let a = uKickAges[k];
    let x = (fromHere - (0.3 + 3.2 * a)) / 0.35;
    let lit = exp(-x * x) * exp(-a * 2.6) * uKickHits[k];
    if (lit > 1e-5) { wave += vec4f(kickCol(k), 1.0) * lit; }
  }
  wave *= min(react, 1.0 / max(wave.w, 1e-6));
  col += wave.rgb * (1.6 * ink(edge * zoom, 1.2 * px, px) + 0.06);

  // SNARE: a crack straight along one of the lattice's three lines through
  // the chord: its fifths, its major thirds or its minor thirds.
  for (var k = 0; k < 4; k++) {
    let en = snareEnv(k);
    if (en < 0.003) {
      continue;
    }
    let pick = i32(floor(hash21(vec2f(uSnareN - f32(k), 4.1)) * 3.0));
    var dir = vec2f(1.0, 0.0);
    if (pick == 1) {
      dir = vec2f(0.5, ROW);
    } else if (pick == 2) {
      dir = vec2f(-0.5, ROW);
    }
    let through = toPlane(round(toLattice(here)));
    let off = abs(dot(w - through, vec2f(-dir.y, dir.x))) * zoom;
    // It runs out as the hit dies away.
    let along = abs(dot(w - through, dir));
    let reach = 0.5 + 7.0 * (1.0 - en);
    let run = sstep(reach, reach - 0.8, along);
    col += snareCol(k) * en * run * (2.6 * ink(off, 0.003 + 0.004 * en, px) + 0.7 * exp(-off / 0.035));
  }

  // HATS: glints on the rims of the notes, out toward the edge.
  let out = sstep(0.6, 1.6, length(p));
  if (out > 0.0) {
    let g = w - center - vec2f(0.7071 * R);
    let star = max(0.0, 1.0 - (abs(g.x) * abs(g.y) * 900.0 + length(g) * 9.0));
    col += glints(node, 0.2) * out * 2.5 * star;
  }

  // ---- Labels ------------------------------------------------------------------
  // The chord's name, in its triangle.
  if (isNow || isWas) {
    let r = i32(round(select(uChordWasRoot, uChordRoot, isNow)));
    var s = noteName(r);
    let n0 = noteNameLength(r);
    s[n0] = select(32, 109, minor);
    let n = n0 + select(0, 1, minor);
    let dotSize = 0.027;
    let mid = triangleMiddle(ij, minor);
    let text = label(w, mid - vec2f(0.0, 3.5 * dotSize), dotSize, pxw, s, n, 0.5);
    col = mix(col, shadeOf(TUNE, f32(r) / 12.0) * 2.2, text * lit);
  }
  // The key, in the corner.
  let corner = vec2f(uRes.x / uRes.y - 0.08, -0.92);
  var key = noteName(tonic);
  let kn = noteNameLength(tonic);
  key[kn] = 32;
  // MAJOR or MINOR.
  key[kn + 1] = 77;
  key[kn + 2] = select(65, 73, keyMinor);
  key[kn + 3] = select(74, 78, keyMinor);
  key[kn + 4] = 79;
  key[kn + 5] = 82;
  col += paperInk(0.15) * 2.0 * keySure * label(p, corner, 0.012, px, key, kn + 6, 1.0);
  return col;
}
