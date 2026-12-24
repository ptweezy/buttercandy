// Groove: the rhythm, written down where it fell in the bar.
//
// Time winds round a spiral, one turn a bar, like the groove of a record
// played from the inside out. Round the turn is where in the bar a thing
// fell: the first beat at the top, then clockwise the second, the third and
// the fourth. Out along the spiral is when: now is the outer end, and every
// bar before it is a turn further in, smaller by a fixed ratio, so the last
// sixteen bars wind down into the middle and every bar keeps the same shape.
//
//            1                        the hand: now, sweeping round once a bar
//         .-----.                     ahead of it, faintly, the bar before
//      4 (  (@)  ) 2                  inside it, the bars that have been
//         '-----'
//            3
//
// The hits are drawn where they fell: a groove that repeats lines up into
// spokes, a kick on every beat into four of them, the snare on two and four
// into two more, swing shows as the off-beats leaning late, and a fill as a
// turn that breaks the pattern. When the grid loses the beat, the marks stop
// lining up, which is the truth of it.
//
//   KICK   a round mark on the groove, swelling as it lands.
//   SNARE  a stroke across the groove, and for an instant a crack along the
//          radius right across the picture.
//   HATS   a fine point on the outer edge of the groove.
//   BASS   the groove itself: as wide as the bass was loud.
//   TUNE   a thread along the groove, further out the higher the pitch, with
//          a mark where each note began.
//
// The driver (src/gfx/groove.rs) keeps the record: sixteen bars, sixteen
// slots to a beat. uDrive[0]: x is the beat now, counted round the record's
// 64 beats; y is the beat the bar begins on (eased: when the grid changes its
// mind, the picture turns to the new first beat). uDrive[1] is the slots the
// last four snares fell in, the newest first. In the table, slot i (of
// 1024, by beats) has three texels: at i how hard the kick, snare, hat and
// note in it were (0 for none); at 1024 + i where in the slot each fell
// (0..1); and at 2048 + i the bass line, the tune's pitch, the tune and the
// grid's lock while it lasted.

// The radius of now, and how much smaller each bar before it is drawn.
const NOW_R: f32 = 0.74;
const SHRINK: f32 = 0.86;
// Slots to a beat, and in the record.
const PER_BEAT: f32 = 16.0;
const SLOTS: f32 = 1024.0;
const RING_BEATS: f32 = 64.0;
// How many groove widths one turn is long: ln(1/SHRINK) is the groove's width
// as a share of its radius, and a turn is TAU radii long.
const TURN_WIDTHS: f32 = 41.6;

struct Slot {
  hits: vec4f,
  when: vec4f,
  sound: vec4f,
}

// The shade a mark in slot n is drawn in, whichever turn of the record it is
// counted on: far from those of the marks an eighth, a beat, two or a bar
// away.
fn shadeAt(n: f32) -> f32 {
  return n * 349.0 / SLOTS;
}

fn slotAt(n: f32) -> Slot {
  let i = i32(fmod(n, SLOTS));
  var s: Slot;
  s.hits = driveData(i);
  s.when = driveData(1024 + i);
  s.sound = driveData(2048 + i);
  return s;
}

// What is drawn of a mark that was set down `ago` seconds ago, as hard as
// `hit` was: a mark is drawn at the weight of its hit, from the moment it
// lands, and the voice's own motion on top (`env`, from hitEnv) while it is
// new.
fn markLife(ago: f32, hit: f32, env: f32) -> f32 {
  return select(0.0, hit * (0.55 + 1.6 * env), ago >= 0.0);
}

fn scene(uv: vec2f) -> vec3f {
  let px = pixel();
  let react = mix(0.35, 1.0, uReact);
  // The kick pushes the whole record out a little, and lets it back.
  let push = 1.0 + 0.035 * kickSum() * react;
  let p = aspect(uv) / push;
  let r = max(length(p), 1e-4);
  // Clockwise from the top: how far through the bar this direction is.
  let f = fract(atan2(p.x, p.y) / TAU + 1.0);

  let now = uDrive[0].x;
  let first = uDrive[0].y;
  let beatLen = 60.0 / max(uTempo, 30.0);
  // The bar now, counted round the record: its whole part is which bar, its
  // fraction how far through it.
  let nowBar = (now - first) / 4.0;
  // How many bars ago this radius is, along the spiral (below 0: not yet).
  let lnShrink = log(SHRINK);
  let agoRaw = log(r / NOW_R) / lnShrink;
  // The turn of the groove through this pixel: the bars ago of the point on
  // the groove's middle line in this direction, and where across the groove
  // the pixel is, -0.5 its outer edge to 0.5 its inner edge.
  let lead = fract(nowBar - f);
  let k = round(agoRaw - lead);
  let ago = lead + k;
  let across = agoRaw - ago;
  // One groove width, in screen units here.
  let width = r * -lnShrink;
  let pxw = px / push / width;

  var col = paperGround();
  // The paper fades with the grid's hold on the beat, and the past with age.
  let sure = sstep(0.1, 0.6, uLock);
  let fade = exp(-max(ago, 0.0) / 6.0) * sstep(15.5, 13.0, ago);

  // ---- Paper ---------------------------------------------------------------
  // The groove's walls, the spiral between one turn and the next (and not
  // round the bar to come, but for the wall it shares with now).
  let wall = ink(abs(abs(across) - 0.5) * width, 0.4 * px, px);
  col += paperInk(0.62) * wall * 0.5 * select(fade, 0.0, ago < -1.0 || (ago < 0.0 && across < 0.0));
  // The beats, and the sixteenths between them, as rules out from the middle.
  let inBeat = fract(f * 4.0 + 0.5) - 0.5;
  let inSixteenth = fract(f * 16.0 + 0.5) - 0.5;
  let reach = sstep(0.0, 0.08, r) * sstep(NOW_R / SHRINK * 1.03, NOW_R / SHRINK * 0.97, r);
  col += paperInk(0.15) * ink(abs(inBeat) / 4.0 * TAU * r, 0.5 * px, px) * reach * mix(0.25, 0.9, sure);
  col += paperInk(0.15) * ink(abs(inSixteenth) / 16.0 * TAU * r, 0.35 * px, px) * reach * 0.3 * sure
    * sstep(0.12, 0.3, r);
  // The beat numbers, outside it all.
  for (var b = 0; b < 4; b++) {
    let a = f32(b) * TAU / 4.0;
    let at = vec2f(sin(a), cos(a)) * NOW_R / SHRINK * 1.07;
    var s = blank();
    s[0] = 49 + b;
    let size = 0.0105;
    col += paperInk(0.15) * 2.2 * label(p, at - vec2f(0.0, 3.5 * size), size, px, s, 1, 0.5) * mix(0.35, 1.0, sure);
  }

  // ---- The record ------------------------------------------------------------
  // The beat at the middle of the groove here, on the record's count.
  let here = now - ago * 4.0;
  // The slots near it. A mark is no wider than a slot, so the one the pixel
  // is in and its two neighbors hold all that can reach it.
  let slot = floor(here * PER_BEAT);
  // A slot's length along the groove, in groove widths.
  let slotLen = TURN_WIDTHS / (4.0 * PER_BEAT);
  // Where the pixel is along the groove, in groove widths from the start of
  // its slot.
  let along = (here * PER_BEAT - slot) * slotLen;

  let past = ago >= 0.0 && ago < 16.0;
  let ahead = ago < 0.0 && ago >= -1.0;
  if (past) {
    // What was sounding, from one slot's start to the next.
    let sound = mix(slotAt(slot).sound, slotAt(slot + 1.0).sound, along / slotLen);
    // BASS: down the middle of the groove, a band as wide as the bass was
    // loud, filled faintly and edged.
    let bass = sstep(0.1, 0.9, sound.x);
    let bassEdge = abs(across) - 0.27 * bass;
    let inside = 1.0 - sstep(-pxw, pxw, bassEdge);
    // (Its shade goes round once in eight bars.)
    col += shadeOf(BASS, here / 32.0) * bass * (0.07 * inside + 0.45 * ink(abs(bassEdge) * width, 0.6 * px, px)) * fade;
    // TUNE: a thread across the groove at the pitch, and shaded by it.
    let tune = sstep(0.04, 0.5, sound.z);
    let height = mix(0.34, -0.34, sound.y);
    col += shadeOf(TUNE, 2.0 * sound.y) * 1.1 * tune * ink(abs(across - height) * width, 0.035 * width, px) * fade;
  }

  // The marks, in their slots.
  for (var j = -1; j <= 1; j++) {
    var n = slot + f32(j);
    var ghost = 0.0;
    if (ahead) {
      // Ahead of the hand: the bar before, faintly, where its hits would
      // fall again.
      n -= 4.0 * PER_BEAT;
      ghost = 1.0;
    } else if (!past) {
      break;
    }
    let s = slotAt(n);
    if (dot(s.hits, vec4f(1.0)) <= 0.0) {
      continue;
    }
    // How long ago, in seconds, each mark in this slot landed.
    let slotBeat = (slot + f32(j)) / PER_BEAT;
    let agoS = (vec4f(now - slotBeat) - s.when / PER_BEAT) * beatLen;
    // Where each is along the groove from the pixel, in groove widths.
    let dx = vec4f(along) - (f32(j) + s.when) * slotLen;
    let life = fade * mix(0.35, 1.0, sstep(0.1, 0.6, s.sound.w)) * select(1.0, 0.0, ghost > 0.5);
    let shade = select(life, 0.22 * sstep(-1.0, -0.6, ago) * mix(0.4, 1.0, sure), ghost > 0.5);
    let own = shadeAt(n);

    // KICK: a round mark on the middle of the groove, swelling as it lands.
    if (s.hits.x > 0.0) {
      let a = agoS.x;
      let env = hitEnv(a, s.hits.x, 0.06, 0.2);
      let rad = (0.17 + 0.15 * sqrt(s.hits.x)) * (1.0 + 0.6 * env);
      let d = length(vec2f(dx.x, across)) - rad;
      let mark = select(1.0 - sstep(-pxw, pxw, d), ink(abs(d), 0.03, pxw), ghost > 0.5);
      col += shadeOf(KICK, own) * mark * shade * select(markLife(a, s.hits.x, env), 1.0, ghost > 0.5);
    }
    // SNARE: a stroke across the groove.
    if (s.hits.y > 0.0) {
      let a = agoS.y;
      let env = hitEnv(a, s.hits.y, 0.012, 0.055);
      let d = max(abs(dx.y) - 0.035 - 0.05 * env, abs(across) - 0.42);
      let mark = select(1.0 - sstep(-pxw, pxw, d), ink(abs(d), 0.025, pxw), ghost > 0.5);
      col += shadeOf(SNARE, own) * mark * shade * select(markLife(a, s.hits.y, env), 1.0, ghost > 0.5);
    }
    // HATS: a fine point on the groove's outer edge.
    if (s.hits.z > 0.0) {
      let a = agoS.z;
      let env = hitEnv(a, s.hits.z, 0.008, 0.03);
      let d = length(vec2f(dx.z, across + 0.38)) - 0.075 * (1.0 + env);
      let mark = 1.0 - sstep(-pxw, pxw, d);
      col += shadeOf(HATS, own) * 1.6 * mark * shade * select(markLife(a, s.hits.z, 2.0 * env), 0.7, ghost > 0.5);
    }
    // TUNE: where a note began, a diamond on its thread.
    if (s.hits.w > 0.0) {
      let a = agoS.w;
      let env = hitEnv(a, s.hits.w, 0.02, 0.14);
      let height = mix(0.34, -0.34, s.sound.y);
      let q = vec2f(dx.w, across - height);
      let d = (abs(q.x) + abs(q.y)) - 0.09 * (1.0 + 0.5 * env);
      let mark = select(1.0 - sstep(-pxw, pxw, d), ink(abs(d), 0.02, pxw), ghost > 0.5);
      col += shadeOf(TUNE, own) * mark * shade * select(markLife(a, s.hits.w, env), 1.0, ghost > 0.5);
    }
  }

  // SNARE, while it is new: a crack along the radius, right across, in the
  // shade of the mark it leaves.
  for (var k2 = 0; k2 < 4; k2++) {
    let en = snareEnv(k2);
    if (en < 0.003) {
      continue;
    }
    let beats = (uSnareAges[k2] + TOLD) / beatLen;
    let at = fract(nowBar - beats / 4.0);
    let dir = vec2f(sin(at * TAU), cos(at * TAU));
    let off = abs(p.x * dir.y - p.y * dir.x);
    let along2 = dot(p, dir);
    let own = shadeOf(SNARE, shadeAt(uDrive[1][k2]));
    col += own * en * 1.4 * ink(off, 0.0025 + 0.003 * en, px) * sstep(0.0, 0.2, along2)
      * sstep(NOW_R * 1.25, NOW_R * 0.9, along2);
  }

  // ---- Now -----------------------------------------------------------------
  // The hand: a rule from the middle out through the groove now.
  let handAt = fract(nowBar);
  let hand = vec2f(sin(handAt * TAU), cos(handAt * TAU));
  let handOff = abs(p.x * hand.y - p.y * hand.x);
  let handAlong = dot(p, hand);
  let handReach = sstep(0.02, 0.1, handAlong) * sstep(NOW_R / SHRINK, NOW_R, handAlong);
  col += paperInk(0.4) * ink(handOff, 0.7 * px, px) * handReach * 1.3;
  // The live end of the groove, under the hand.
  let tip = length(p - hand * NOW_R);
  col += mix(paperInk(0.4), shadeOf(BASS, now / 32.0) * 0.6, sstep(0.05, 0.5, uBassLine)) * exp(-tip * tip / (0.0004 + 0.002 * uBassLine));

  // ---- The tempo -----------------------------------------------------------
  let corner = vec2f(uRes.x / uRes.y - 0.08, -0.92);
  let bpm = i32(round(uTempo));
  let size = 0.012;
  let words = array<i32, 8>(66, 80, 77, 32, 32, 32, 32, 32);
  col += paperInk(0.15) * 2.0 * sure * label(p * push, corner, size, px, words, 3, 1.0);
  col += paperInk(0.15) * 2.0 * sure
    * label(p * push, corner - vec2f(21.0 * size, 0.0), size, px, numberText(bpm), numberLength(bpm), 1.0);
  return col;
}
