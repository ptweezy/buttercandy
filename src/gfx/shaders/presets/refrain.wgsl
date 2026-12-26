// Refrain: the shape of the music so far, as the stretches of it that come
// back.
//
// Along the line runs the music as it was heard, oldest at the left and now
// at the right. The line grows to fit what has been heard, up to six
// minutes, and then moves on. Each stretch that came back is joined to its
// return by an arch, as wide at each foot as the stretch is long (after
// Martin Wattenberg's "The Shape of Song"). A chorus heard three times is
// joined three ways, and a loop is a chain of arches, each joined to the
// next. The farther apart the two stretches, the bigger the arch; its color
// says how far, so arches of the same span share a color. An arch still
// growing, because the music is coming back right now, is drawn brighter.
//
// What comes back is told by which pitch classes sound and the shape of the
// spectrum: a tune or a bass line coming back counts, and drums alone never
// do.
//
// Under the line, a lane for each voice shows what it did, moment by moment,
// in its color: hits as ticks, each a shade of its own, the bass and the tune
// as bands as wide as they were strong. At the right end, now, the lanes
// light as the voices play.
//
//   KICK   its ticks; the growing arches swell.
//   SNARE  its ticks; a flash up the line of now.
//   HATS   its ticks.
//   BASS   its band; the line glows under now.
//   TUNE   its band.
//
// uDrive[0]: moments kept, how far the moment under way has come (0..1),
// arches in the table, and the number of the oldest moment kept.
// uDrive[1]: moments a second, and where in the table the arches start. The
// table has two texels a moment (kick, snare, hats, bass; tune, level), and
// a texel an arch (where its earlier stretch begins, where its later one
// begins, how long they are, in moments from the oldest kept, and 1 while
// it is still growing).

// The line, the highest an arch may reach, and the lanes under the line.
const BASE: f32 = -0.4;
const TOP: f32 = 0.93;
const LANES: f32 = -0.47;
const LANE: f32 = 0.056;
const MARGIN: f32 = 0.16;
// The line holds thirty seconds at least.
const LEAST: f32 = 120.0;

// The voice in each lane, top to bottom: high to low.
fn laneVoice(lane: i32) -> i32 {
  switch lane {
    case 0: { return HATS; }
    case 1: { return TUNE; }
    case 2: { return SNARE; }
    case 3: { return BASS; }
    default: { return KICK; }
  }
}

// The light of voice v as it plays now.
fn voiceLit(v: i32) -> vec3f {
  switch v {
    case 0: { return kickLit(); }
    case 1: { return snareLit(); }
    case 2: { return hatLit(); }
    case 3: { return bassCol() * uBassLine; }
    default: { return tuneCol() * uTune; }
  }
}

// Voice v in moment i, or as it is now if i is the moment under way.
fn voiceIn(i: i32, count: i32, v: i32) -> f32 {
  if (i >= count) {
    switch v {
      case 0: { return min(kickSum(), 1.0); }
      case 1: { return min(snareSum(), 1.0); }
      case 2: { return min(hatSum(), 1.0); }
      case 3: { return uBassLine; }
      default: { return uTune; }
    }
  }
  if (v == 4) {
    return driveData(2 * i + 1).x;
  }
  let a = driveData(2 * i);
  return select(select(select(a.w, a.z, v == 2), a.y, v == 1), a.x, v == 0);
}

fn scene(uv: vec2f) -> vec3f {
  let px = pixel();
  let react = mix(0.35, 1.0, uReact);
  let p = aspect(uv);
  let wide = uRes.x / uRes.y;
  let left = -wide + MARGIN;
  let w = 2.0 * (wide - MARGIN);
  let count = uDrive[0].x;
  let arcs = i32(uDrive[0].z);
  let first = uDrive[0].w;
  let rate = max(uDrive[1].x, 1.0);
  let table = i32(uDrive[1].y);
  let now = count + uDrive[0].y;
  let unit = w / max(now, LEAST);
  // Where this pixel is along the line, in moments from the oldest kept.
  let t = (p.x - left) / unit;
  let nowX = left + now * unit;
  let along = sstep(left - px, left, p.x) * sstep(nowX + px, nowX, p.x);
  let shown = 1.0 - 0.6 * uIdle;

  var col = paperGround();

  // ---- Paper -----------------------------------------------------------------
  col += paperInk(0.62) * 1.6 * ink(abs(p.y - BASE), 0.5 * px, px) * along * shown;
  // Marks of time, every so many seconds, as few as fit: a tick on the line
  // and the time under the lanes.
  var every = 15.0;
  for (var k = 0; k < 4; k++) {
    if (every * rate * unit < 0.42) {
      every *= 2.0;
    }
  }
  let mark = round((first + t) / rate / every) * every;
  let markX = left + (mark * rate - first) * unit;
  if (markX >= left - px && markX <= nowX + px) {
    let tick = ink(abs(p.x - markX), 0.5 * px, px) * sstep(BASE - 0.028, BASE - 0.026, p.y) * sstep(BASE + px, BASE, p.y);
    col += paperInk(0.62) * 1.4 * tick * shown;
    let lanesEnd = LANES - 5.0 * LANE;
    let foot = lanesEnd - 0.085;
    let size = 0.0085;
    // (Only as high as a label is, and a little more, is there one to write.)
    let row = (p.y - foot) / size;
    if (row > -0.01 && row < 7.01) {
      let whole = i32(mark);
      var s = numberText(whole / 60);
      let n = numberLength(whole / 60);
      s[n] = 58;
      s[n + 1] = 48 + (whole % 60) / 10;
      s[n + 2] = 48 + whole % 10;
      col += paperInk(0.62) * 1.8 * label(p, vec2f(markX, foot), size, px, s, n + 3, 0.5) * shown;
    }
  }
  // Now: a hairline down through the lanes.
  let nowLine = ink(abs(p.x - nowX), 0.5 * px, px) * sstep(LANES - 5.0 * LANE - 0.01, LANES - 5.0 * LANE, p.y)
    * sstep(BASE + 0.04, BASE + 0.03, p.y);
  col += paperInk(0.4) * 1.6 * nowLine * shown;

  // ---- Lanes -----------------------------------------------------------------
  let lane = i32(floor((LANES - p.y) / LANE));
  if (lane >= 0 && lane < 5) {
    let v = laneVoice(lane);
    let mid = LANES - (f32(lane) + 0.5) * LANE;
    let dy = abs(p.y - mid);
    col += paperInk(0.3) * 0.6 * ink(dy, 0.3 * px, px) * along * shown;
    let n = i32(count);
    let i = i32(floor(t));
    if (t >= 0.0 && t <= now) {
      var amount = 0.0;
      var cover = 0.0;
      // A shade for each moment with a hit in it; a band's goes slowly round.
      var own = nth(first + f32(i));
      if (v == BASS || v == TUNE) {
        own = (first + t) / 96.0;
        // A band as wide as the voice was strong, from moment to moment.
        amount = mix(voiceIn(i, n, v), voiceIn(min(i + 1, n), n, v), fract(t));
        let half = 0.42 * LANE * min(amount, 1.0);
        cover = 1.0 - sstep(half - 0.5 * px, half + 0.5 * px, dy);
        amount = sstep(0.02, 0.25, amount) * (0.45 + 0.55 * amount);
      } else {
        // A tick for each moment with a hit in it, as tall as the hardest.
        amount = voiceIn(i, n, v);
        let half = 0.42 * LANE * (0.3 + 0.7 * amount);
        let inCell = (t - f32(i)) * unit;
        let gap = select(0.0, 0.5 * px, unit > 3.0 * px);
        cover = (1.0 - sstep(half - 0.5 * px, half + 0.5 * px, dy)) * step(gap, inCell) * step(inCell, unit - gap);
        amount = sstep(0.01, 0.1, amount) * (0.35 + 0.65 * amount);
      }
      col += shadeOf(v, own) * cover * amount * 1.3;
    }
    // Now, each voice lights the head of its lane as it plays.
    let glow = exp(-length(vec2f((p.x - nowX) * 1.2, dy)) / 0.02);
    col += voiceLit(v) * glow * 0.8;
  }

  // ---- Arches ----------------------------------------------------------------
  // Squashed, if need be, so that the widest arch the line can hold fits.
  let squash = min(1.0, (TOP - BASE) / (0.5 * w));
  if (p.y >= BASE - px) {
    var light = vec3f(0.0);
    let dy = (p.y - BASE) / squash;
    let push = kickSum();
    for (var k = 0; k < arcs; k++) {
      let a = driveData(table + k);
      let outer = (a.y - a.x + a.z) * 0.5 * unit;
      let dx = (t - (a.x + a.y + a.z) * 0.5) * unit;
      if (abs(dx) > outer + px || dy > outer + px) {
        continue;
      }
      let rho = length(vec2f(dx, dy));
      if (rho > outer + px) {
        continue;
      }
      let inner = max(a.y - a.x - a.z, 0.0) * 0.5 * unit;
      let band = sstep(inner - 0.5 * px, inner + 0.5 * px, rho) * (1.0 - sstep(outer - 0.5 * px, outer + 0.5 * px, rho));
      var edge = ink(abs(rho - outer), 0.45 * px, px);
      if (inner > px) {
        edge += ink(abs(rho - inner), 0.45 * px, px);
      }
      // Its color: how far apart the stretches are, from eight seconds to
      // six minutes.
      let span = clamp(log2((a.y - a.x) / 32.0) / log2(1440.0 / 32.0), 0.0, 1.0);
      let c = pal(0.08 + 0.84 * span);
      // A wide arch is filled more thinly, so that it does not hide the rest.
      let thin = clamp(0.35 / outer, 0.25, 1.0);
      let live = a.w;
      light += c * (band * thin * (0.026 + live * (0.035 + 0.12 * push * react)) + edge * (0.45 + 0.7 * live));
    }
    col += light * sstep(left - 0.04, left, p.x) * shown;
  }

  // BASS: the line glows under now, back along what was just heard.
  let back = max(nowX - p.x, 0.0);
  col += bassCol() * uBassLine * ink(abs(p.y - BASE), 0.0035, px) * exp(-back / 0.3) * along * 1.2;
  // SNARE: a flash up the line of now.
  let flash = ink(abs(p.x - nowX), 0.002 + 0.002 * snareSum(), px) + 0.35 * exp(-abs(p.x - nowX) / 0.015);
  col += snareLit() * flash * sstep(TOP, BASE, p.y) * sstep(LANES - 5.0 * LANE, BASE, p.y) * react;
  return col;
}
