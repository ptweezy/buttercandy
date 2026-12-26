// Loom: every sound taken apart into its threads.
//
// A sound with a pitch is a stack of sine waves, its partials: the
// fundamental and its harmonics. Each one is drawn as a thread. Time runs
// from right to left: now is the reed at the right, and the cloth woven in
// the last six seconds comes off it to the left. Up is pitch, from 30 Hz at
// the bottom to 16 kHz at the top as everywhere in buttercandy, with a rule
// at every C.
//
//     C6 -----------------------------------|
//        ~~~~~~~~~~~~~~~ harmonics ~~~~~~~~~|=  the reed: now
//     C5 -------------------------------|---|
//        ~~~~~~~~~~~~~~~ a note ~~~~~~~~|~~~|=
//     C4 -------------------------------|---|
//        ====== the bass ===============|===|=
//                                    a kick
//
// The warp, the threads that run along the cloth, are the partials. A note
// is a bundle of them, closer together the higher they go; vibrato makes the
// bundle wave together; a chord is several bundles at once. Noise has no
// partials to follow and leaves only lint, short fibers going nowhere. The
// weft, woven straight across, is the drums: each hit is a thread across the
// cloth at the moment it struck, through the part of the range its drum
// sounds in, over one warp thread and under the next.
//
//   KICK   a weft thread across the bottom, and the kick drum's own low
//          partial sweeping down; and the reed beats the weft in.
//   SNARE  a weft thread across the middle, bright for an instant.
//   HATS   a weft thread across the top, sparkling.
//   BASS   the warp threads in the bass's register.
//   TUNE   the warp threads above it.
//
// The driver (src/gfx/loom.rs) finds the partials and follows them, sixty
// moments a second. uDrive[0]: the newest moment (of 384, round), how far
// into the next one time is, moments a second, and how many are kept. The
// table: 42 texels a moment. Up to 40 peaks (height on the pitch axis 0..1,
// how loud 0..1, the height it came from a moment before or -1, and what it
// is: 0 tune, 1 bass, 2 kick, 3 noise, plus 4 if its thread is odd); then
// the drums and notes that struck (kick, snare, hats, note); then the bass
// line, the tune, the level and how many peaks there are.

// Where the reed is across the picture, and the seconds of cloth shown.
const REED: f32 = 0.9;
const SHOWN: f32 = 6.0;
// Moments kept, texels a moment, and where in its texels a moment keeps its
// hits and what was sounding.
const MOMENTS: f32 = 384.0;
const STRIDE: i32 = 42;
const HITS: i32 = 40;
const INFO: i32 = 41;
// What each drum's weft spans, on the pitch axis: up to 250 Hz, 180 Hz to
// 6 kHz, and 5 kHz up.
const KICK_TOP: f32 = 0.335;
const SNARE_LO: f32 = 0.285;
const SNARE_HI: f32 = 0.843;
const HATS_LO: f32 = 0.814;

// The height on the pitch axis of the C `octave` octaves above C0.
fn heightOfC(octave: f32) -> f32 {
  return (log2(16.3516 / 30.0) + octave) / log2(16000.0 / 30.0);
}

// A thread's color. A partial is the tune's, or below the tune's register
// the bass's, but only while that voice is playing: a reverb rings at steady
// pitches too, and a bass note has harmonics up in the tune's register. What
// no voice accounts for is drawn as plain thread. Its shade is its note's, as
// noteCol's is, so a thread and the one an octave up match. `y` is how high
// it is on the pitch axis, and `info` what was sounding in its moment.
fn threadCol(kind: i32, y: f32, info: vec4f) -> vec3f {
  let plain = paperInk(0.62) * 1.6;
  let bass = sstep(0.08, 0.35, info.x);
  let note = pitchClassAt(y);
  let tune = mix(plain, shadeOf(TUNE, note), sstep(0.03, 0.15, info.y));
  switch kind {
    case 0: { return tune; }
    case 1: { return mix(tune, shadeOf(BASS, note), bass); }
    case 2: { return voiceCol(KICK); }
    default: { return plain; }
  }
}

fn scene(uv: vec2f) -> vec3f {
  let px = pixel();
  let react = mix(0.35, 1.0, uReact);
  let rate = max(uDrive[0].z, 1.0);
  let head = uDrive[0].x;
  let frac = uDrive[0].y;
  let kept = uDrive[0].w;
  // The kick beats the weft in: the reed swings toward the cloth, and back.
  let reed = REED - 0.012 * kickSum() * react;
  // A moment's width, and the picture's height, in pixels.
  let step = REED / (SHOWN * rate) * uRes.x;
  let h = 1.0 - uv.y;

  var col = paperGround();

  // ---- Paper -------------------------------------------------------------------
  // A rule at every C, with its name at the left.
  let octaves = log2(16000.0 / 30.0);
  let octave = round(h * octaves - log2(16.3516 / 30.0));
  let ruleH = heightOfC(octave);
  col += paperInk(0.62) * ink(abs(h - ruleH) * 2.0, 0.4 * px, px) * 0.8;
  var name = blank();
  name[0] = 67;
  name[1] = 48 + i32(octave);
  let size = 0.0105;
  let at = vec2f(-uRes.x / uRes.y + 0.03, (ruleH * 2.0 - 1.0) + 0.012);
  col += paperInk(0.62) * 2.2 * label(aspect(uv), at, size, px, name, 2, 0.0) * select(1.0, 0.0, octave < 1.0 || octave > 9.0);
  // The beats, back through the cloth, and stronger at each bar.
  let secAgo = (reed - uv.x) / REED * SHOWN + frac / rate;
  let beatLen = 60.0 / max(uTempo, 30.0);
  let beatsAgo = secAgo / beatLen - uBeatPhase;
  let nearBeat = round(beatsAgo);
  let isBar = fmod(uBeatOfBar - nearBeat, uMeter) < 0.5;
  let beatRule = ink(abs(beatsAgo - nearBeat) * beatLen / SHOWN * REED * 2.0 * uRes.x / uRes.y, select(0.35, 0.6, isBar) * px, px);
  let sure = sstep(0.1, 0.6, uLock);
  col += paperInk(0.15) * beatRule * select(0.35, 0.8, isBar) * sure * select(0.0, 1.0, uv.x < reed);

  // ---- The cloth ---------------------------------------------------------------
  // Moments ago at this pixel, from the newest; it lies between moment `a`
  // and the one before it, `u` of the way.
  let ago = max((reed - uv.x) / REED * SHOWN * rate - frac, 0.0);
  let a = floor(ago);
  let u = ago - a;
  let woven = uv.x < reed && a + 1.0 < kept;
  // Fading into the past.
  let fade = exp(-ago / rate / 5.0) * sstep(0.0, 0.08, uv.x);
  // A thread is drawn in the moment it was seen and the one after (its link
  // back), so two moments' threads can reach a pixel; the newest moment's
  // also runs out to the right of the reed, the warp still to be woven.
  var warp = 0.0;
  var odd = 0.0;
  if (uv.x >= reed || woven) {
    let m = i32(fmod(head - select(a, 0.0, uv.x >= reed), MOMENTS));
    let base = m * STRIDE;
    let info = driveData(base + INFO);
    let n = i32(info.w);
    // Quietest first, so the loudest lie on top.
    for (var k = n - 1; k >= 0; k--) {
      let pk = driveData(base + k);
      var y = pk.x;
      var reach = 1.0;
      var slope = 0.0;
      if (uv.x >= reed) {
        reach = sstep(1.0, reed, uv.x) * 0.55;
      } else if (pk.z >= 0.0) {
        y = mix(pk.x, pk.z, u);
        slope = (pk.z - pk.x) * uRes.y / step;
      } else {
        // A thread begins here: a short end, not linked back.
        reach = sstep(0.7, 0.2, u);
      }
      // (None is seen further off than 2.35 pixels: at most 1.85 to either
      // side, see `w`, and half a pixel of soft edge.)
      let off = abs(h - y) * uRes.y;
      if (off > 2.4 * (1.0 + abs(slope))) { continue; }
      let d = off / sqrt(1.0 + slope * slope);
      let loud = pk.y;
      let kind = i32(pk.w) % 4;
      let w = select(0.35 + 1.5 * loud, 0.35 + 0.4 * loud, kind == 3);
      let cover = (1.0 - sstep(w - 0.5, w + 0.5, d)) * reach;
      if (cover <= 0.0) {
        continue;
      }
      let bright = select(0.22 + 1.15 * loud, 0.4 * loud, kind == 3);
      col = mix(col, threadCol(kind, pk.x, info) * bright * fade, cover);
      if (kind != 3 && cover > warp) {
        warp = cover;
        odd = f32(i32(pk.w) / 4);
      }
    }
  }

  // ---- The weft ----------------------------------------------------------------
  if (woven) {
    for (var j = 0; j < 2; j++) {
      let mj = a + f32(j);
      let moment = fmod(head - mj, MOMENTS);
      let base = i32(moment) * STRIDE;
      let hits = driveData(base + HITS);
      if (dot(hits.xyz, vec3f(1.0)) <= 0.0) {
        continue;
      }
      let dx = abs(u - f32(j)) * step;
      let ageS = (mj + frac) / rate;
      // Over one warp thread and under the next.
      let over = fmod(odd + mj, 2.0) < 0.5;
      var spans = array<vec2f, 3>(vec2f(-0.1, KICK_TOP), vec2f(SNARE_LO, SNARE_HI), vec2f(HATS_LO, 1.1));
      var envs = array<f32, 3>(
        hitEnv(ageS, hits.x, 0.06, 0.2),
        hitEnv(ageS, hits.y, 0.012, 0.055),
        hitEnv(ageS, hits.z, 0.008, 0.03)
      );
      var strikes = array<f32, 3>(hits.x, hits.y, hits.z);
      for (var v = 0; v < 3; v++) {
        let hit = strikes[v];
        if (hit <= 0.0) {
          continue;
        }
        let span = spans[v];
        let inside = sstep(span.x, span.x + 0.025, h) * sstep(span.y, span.y - 0.025, h);
        let w = 0.5 + 0.9 * hit + 1.2 * envs[v];
        let cover = (1.0 - sstep(w - 0.5, w + 0.5, dx)) * inside * select(1.0 - warp, 1.0, over);
        // Each hit is a shade of its own.
        let own = shadeOf(v, hash21(vec2f(moment, 5.3)));
        col = mix(col, own * (0.35 + 0.8 * hit + 2.5 * envs[v]) * fade, cover);
      }
    }
  }

  // ---- The reed ----------------------------------------------------------------
  let rx = (uv.x - reed) * uRes.x;
  let dents = sstep(0.25, 0.4, abs(fract(uv.y * uRes.y / 7.0) - 0.5));
  col = mix(col, paperInk(0.4) * 1.4, (1.0 - sstep(1.0, 2.0, abs(rx))) * mix(0.55, 1.0, dents));
  return col;
}
