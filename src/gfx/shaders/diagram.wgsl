// Shared by every preset of the Diagrams genre, on top of preset_header.wgsl.
//
// A diagram is a picture in which where a thing is says what it is. Each
// preset of the genre takes one thing a listener hears (the beat, the
// harmony, the partials that make up every sound, the stereo image, the form
// of the song) and draws it to scale, so that the picture can be read. What
// makes it a picture and not a chart is what it leaves out.
//
// The genre's rules, on top of those of every preset:
//
//   Position is data. Nothing is put anywhere because it looks good there: a
//   thing is where the music put it, and moves only when the music moves it.
//
//   The voices keep their colors, their motions and their order of size (the
//   kick the biggest, the hats the finest). Where they go, the diagram's
//   axes decide.
//
//   The paper: the axes, rules, ticks and labels that say how to read the
//   picture are scenery, drawn thin and quiet in pal() colors. Where the
//   music gives a diagram nothing to measure (no beat to find, no chord to
//   name) its paper fades, so that it never claims to know what it does not.
//
//   Labels are few and short, in the dot-matrix font below.

// The size of a pixel in aspect() units.
fn pixel() -> f32 {
  return 2.0 / uRes.y;
}

// Distance from p to the segment from a to b.
fn segment(p: vec2f, a: vec2f, b: vec2f) -> f32 {
  let ab = b - a;
  let t = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-12), 0.0, 1.0);
  return length(p - a - ab * t);
}

// How much of a pixel a line covers: the line `w` wide on either side of its
// middle, the pixel `d` from that middle, a pixel `px` across (all in the
// same units). A line finer than a pixel is drawn a pixel wide and fainter,
// so that it never breaks up into dashes.
fn ink(d: f32, w: f32, px: f32) -> f32 {
  let ww = max(w, 0.5 * px);
  return (1.0 - sstep(ww - 0.5 * px, ww + 0.5 * px, d)) * w / ww;
}

// The paper's ink: rules, ticks and labels, `t` along the palette. Mostly
// gray, so that nothing on the paper is taken for one of the voices.
fn paperInk(t: f32) -> vec3f {
  let c = pal(t);
  return mix(vec3f(dot(c, vec3f(0.2126, 0.7152, 0.0722))), c, 0.3) * 0.3 + vec3f(0.012);
}

// The ground under it all.
fn paperGround() -> vec3f {
  return pal(0.62) * 0.012 + vec3f(0.004);
}

// ---- Labels -----------------------------------------------------------------
//
// A dot-matrix font, five dots wide and seven high. Characters are ASCII
// codes: the digits, the capitals but Q, X and Z, the lowercase b, k, m, s
// and z, and # : . - / (anything else is a space).

fn glyphBits(c: i32) -> vec2u {
  switch c {
    case 48: { return vec2u(476789u, 26158u); } // 0
    case 49: { return vec2u(143492u, 4238u); } // 1
    case 50: { return vec2u(476194u, 4383u); } // 2
    case 51: { return vec2u(1017986u, 1582u); } // 3
    case 52: { return vec2u(72018u, 31810u); } // 4
    case 53: { return vec2u(1033153u, 1582u); } // 5
    case 54: { return vec2u(205342u, 17966u); } // 6
    case 55: { return vec2u(1016900u, 8456u); } // 7
    case 56: { return vec2u(476718u, 17966u); } // 8
    case 57: { return vec2u(476719u, 1100u); } // 9
    case 65: { return vec2u(476721u, 32305u); } // A
    case 66: { return vec2u(1001022u, 17982u); } // B
    case 67: { return vec2u(476688u, 16942u); } // C
    case 68: { return vec2u(936497u, 18012u); } // D
    case 69: { return vec2u(1032734u, 16927u); } // E
    case 70: { return vec2u(1032734u, 16912u); } // F
    case 71: { return vec2u(476695u, 17967u); } // G
    case 72: { return vec2u(575039u, 17969u); } // H
    case 73: { return vec2u(462980u, 4238u); } // I
    case 74: { return vec2u(231490u, 2636u); } // J
    case 75: { return vec2u(576152u, 21073u); } // K
    case 76: { return vec2u(541200u, 16927u); } // L
    case 77: { return vec2u(585397u, 17969u); } // M
    case 78: { return vec2u(575285u, 20017u); } // N
    case 79: { return vec2u(476721u, 17966u); } // O
    case 80: { return vec2u(1001022u, 16912u); } // P
    case 82: { return vec2u(1001022u, 21073u); } // R
    case 83: { return vec2u(508430u, 1086u); } // S
    case 84: { return vec2u(1020036u, 4228u); } // T
    case 85: { return vec2u(575025u, 17966u); } // U
    case 86: { return vec2u(575025u, 17732u); } // V
    case 87: { return vec2u(575029u, 22186u); } // W
    case 89: { return vec2u(574788u, 4228u); } // Y
    case 98: { return vec2u(541401u, 17982u); } // b
    case 107: { return vec2u(541268u, 25234u); } // k
    case 109: { return vec2u(853u, 22065u); } // m
    case 115: { return vec2u(496u, 14398u); } // s
    case 122: { return vec2u(994u, 4383u); } // z
    case 35: { return vec2u(338922u, 32074u); } // #
    case 58: { return vec2u(12672u, 12672u); } // :
    case 46: { return vec2u(0u, 396u); } // .
    case 45: { return vec2u(31u, 0u); } // -
    case 47: { return vec2u(33860u, 8720u); } // /
    default: { return vec2u(0u, 0u); }
  }
}

// How much of character `c` covers the point q, measured in dots from the
// bottom left of the character. A pixel is `blur` dots across.
fn glyph(q: vec2f, c: i32, blur: f32) -> f32 {
  if (q.x < 0.0 || q.x >= 5.0 || q.y < 0.0 || q.y >= 7.0) {
    return 0.0;
  }
  let col = u32(q.x);
  let row = 6u - u32(q.y); // counted from the top
  let bits = glyphBits(c);
  var on = 0u;
  if (row < 4u) {
    on = (bits.x >> ((3u - row) * 5u + 4u - col)) & 1u;
  } else {
    on = (bits.y >> ((6u - row) * 5u + 4u - col)) & 1u;
  }
  if (on == 0u) {
    return 0.0;
  }
  // A round dot; a pixel too coarse to show its roundness gets a square one
  // of the same ink, which reads better at that size.
  let d = mix(length(fract(q) - 0.5), max(abs(fract(q.x) - 0.5), abs(fract(q.y) - 0.5)), sstep(0.3, 0.6, blur));
  let r = 0.4;
  return (1.0 - sstep(r - 0.5 * blur, r + 0.5 * blur, d)) * min(1.0, 0.8 / blur);
}

// A line of `n` characters (up to 8) of `s`: `at` is on the bottom of the
// line, and `align` says where along it, 0 the left end, 0.5 the middle and 1
// the right end. `dot` is how far apart the dots are and `px` how big a pixel
// is, in the units of p. How much of the point the text covers, 0..1.
fn label(p: vec2f, at: vec2f, dot: f32, px: f32, s: array<i32, 8>, n: i32, align: f32) -> f32 {
  let wide = f32(n) * 6.0 - 1.0;
  let q = (p - at) / dot + vec2f(align * wide, 0.0);
  if (q.y < 0.0 || q.y >= 7.0 || q.x < 0.0 || q.x >= wide) {
    return 0.0;
  }
  let i = i32(q.x / 6.0);
  var chars = s;
  return glyph(vec2f(q.x - f32(i) * 6.0, q.y), chars[min(i, 7)], px / dot);
}

// A text of eight spaces, to fill in.
fn blank() -> array<i32, 8> {
  return array<i32, 8>(32, 32, 32, 32, 32, 32, 32, 32);
}

// The name of pitch class pc (0 is C), as buttercandy names chords: C C# D Eb
// E F F# G Ab A Bb B. Two characters; the second may be a space.
fn noteName(pc: i32) -> array<i32, 8> {
  let i = ((pc % 12) + 12) % 12;
  var letters = array<i32, 12>(67, 67, 68, 69, 69, 70, 70, 71, 65, 65, 66, 66);
  var marks = array<i32, 12>(32, 35, 32, 98, 32, 32, 35, 32, 98, 32, 98, 32);
  var s = blank();
  s[0] = letters[i];
  s[1] = marks[i];
  return s;
}

// How many characters noteName(pc) really has: 1 or 2.
fn noteNameLength(pc: i32) -> i32 {
  let i = ((pc % 12) + 12) % 12;
  return select(1, 2, i == 1 || i == 3 || i == 6 || i == 8 || i == 10);
}

// A whole number, 0 to 99999999, in decimal: its digits, and how many.
fn numberText(v: i32) -> array<i32, 8> {
  var s = blank();
  var n = max(v, 0);
  var digits = 1;
  for (var k = n; k >= 10; k /= 10) {
    digits++;
  }
  for (var i = digits - 1; i >= 0; i--) {
    s[i] = 48 + n % 10;
    n /= 10;
  }
  return s;
}

fn numberLength(v: i32) -> i32 {
  var digits = 1;
  for (var k = max(v, 0); k >= 10; k /= 10) {
    digits++;
  }
  return digits;
}
