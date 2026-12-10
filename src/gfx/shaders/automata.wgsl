// Shared by every preset of the Automata genre, on top of preset_header.wgsl.
//
// An automaton is a machine that plays the music: every hit has a part of
// the machine that makes it, and the picture shows the machine doing so. The
// machines are ray traced: a scene of a few hundred plain solids (spheres,
// cylinders, cones, boxes), each met exactly by the ray, lit by a studio and
// standing on a polished stage that reflects it all.
//
// The genre's rules, on top of those of every preset:
//
//   Cause before effect. What plays a hit is seen on its way before the hit
//   (a ball in flight, a hammer raised) and lands on it. The machine learns
//   the music's patterns to do so (src/gfx/conductor.rs); what it could not
//   foresee, a beater plays at once.
//
//   An honest machine. Whatever was sent for a hit that never comes lands
//   dark: only a hit that is heard lights an instrument in its voice's color.
//
//   The machine is scenery and the light is the voices'. Metal, lacquer and
//   glass take their tints from pal(), dimly; a voice's color is seen only
//   where that voice is played.

// ---- Rays and solids --------------------------------------------------------

// The nearest hit of a ray so far: how far along it, the normal there, and
// what was hit (a material, and which one of its kind).
struct Hit {
  t: f32,
  n: vec3f,
  mat: i32,
  id: i32,
}

fn noHit(far: f32) -> Hit {
  return Hit(far, vec3f(0.0, 1.0, 0.0), 0, 0);
}

// Keep the hit `s` (t, normal) in h if it is nearer than what h holds.
fn keep(h: ptr<function, Hit>, s: vec4f, mat: i32, id: i32) {
  if (s.x > 1e-4 && s.x < (*h).t) {
    (*h).t = s.x;
    (*h).n = s.yzw;
    (*h).mat = mat;
    (*h).id = id;
  }
}

// Each of these meets the ray from ro along rd (of unit length) with a solid
// and returns (t, normal) for the nearer hit, or t < 0 for none.

fn iSphere(ro: vec3f, rd: vec3f, c: vec3f, r: f32) -> vec4f {
  let oc = ro - c;
  let b = dot(oc, rd);
  let h = b * b - dot(oc, oc) + r * r;
  if (h < 0.0) {
    return vec4f(-1.0);
  }
  let t = -b - sqrt(h);
  return vec4f(t, (oc + rd * t) / r);
}

// Whether the ray passes within r of c ahead of its start: a cheap test of
// whether to look closer.
fn nearSphere(ro: vec3f, rd: vec3f, c: vec3f, r: f32) -> bool {
  let oc = ro - c;
  let b = dot(oc, rd);
  let c2 = dot(oc, oc) - r * r;
  return b * b - c2 > 0.0 && (b < 0.0 || c2 < 0.0);
}

// A cylinder from a to b, closed at both ends (after I. Quilez).
fn iCylinder(ro: vec3f, rd: vec3f, a: vec3f, b: vec3f, r: f32) -> vec4f {
  let ba = b - a;
  let oc = ro - a;
  let baba = dot(ba, ba);
  let bard = dot(ba, rd);
  let baoc = dot(ba, oc);
  let k2 = baba - bard * bard;
  let k1 = baba * dot(oc, rd) - baoc * bard;
  let k0 = baba * dot(oc, oc) - baoc * baoc - r * r * baba;
  var h = k1 * k1 - k2 * k0;
  if (h < 0.0) {
    return vec4f(-1.0);
  }
  h = sqrt(h);
  var t = (-k1 - h) / max(k2, 1e-12);
  let y = baoc + t * bard;
  if (y > 0.0 && y < baba) {
    return vec4f(t, (oc + t * rd - ba * y / baba) / r);
  }
  t = (select(baba, 0.0, y < 0.0) - baoc) / bard;
  if (abs(k1 + k2 * t) < h) {
    return vec4f(t, ba * sign(y) / sqrt(baba));
  }
  return vec4f(-1.0);
}

// The outside of an upright tube (no ends) round the y axis through c, from
// height y0 to y1: the nearer wall the ray meets from outside it.
fn iTube(ro: vec3f, rd: vec3f, c: vec2f, r: f32, y0: f32, y1: f32) -> vec4f {
  let o = ro.xz - c;
  let a = dot(rd.xz, rd.xz);
  let b = dot(o, rd.xz);
  let h = b * b - a * (dot(o, o) - r * r);
  if (h < 0.0 || a < 1e-9) {
    return vec4f(-1.0);
  }
  let t = (-b - sqrt(h)) / a;
  let y = ro.y + rd.y * t;
  if (y < y0 || y > y1) {
    return vec4f(-1.0);
  }
  let q = (o + rd.xz * t) / r;
  return vec4f(t, q.x, 0.0, q.y);
}

// Where the ray is inside an upright cylinder round the y axis through c:
// (t in, t out), with t out < t in if it never is.
fn inTube(ro: vec3f, rd: vec3f, c: vec2f, r: f32) -> vec2f {
  let o = ro.xz - c;
  let a = dot(rd.xz, rd.xz);
  let b = dot(o, rd.xz);
  let h = b * b - a * (dot(o, o) - r * r);
  if (h < 0.0 || a < 1e-9) {
    return vec2f(1.0, -1.0);
  }
  let s = sqrt(h);
  return vec2f((-b - s) / a, (-b + s) / a);
}

// A cone from a (radius ra) to b (radius rb), closed at both ends (after
// I. Quilez).
fn iCone(ro: vec3f, rd: vec3f, pa: vec3f, pb: vec3f, ra: f32, rb: f32) -> vec4f {
  let ba = pb - pa;
  let oa = ro - pa;
  let ob = ro - pb;
  let m0 = dot(ba, ba);
  let m1 = dot(oa, ba);
  let m2 = dot(rd, ba);
  let m3 = dot(rd, oa);
  let m5 = dot(oa, oa);
  let m9 = dot(ob, ba);
  if (m1 < 0.0) {
    let q = oa * m2 - rd * m1;
    if (dot(q, q) < ra * ra * m2 * m2) {
      return vec4f(-m1 / m2, -ba * inverseSqrt(m0));
    }
  } else if (m9 > 0.0) {
    let t = -m9 / m2;
    let q = ob + rd * t;
    if (dot(q, q) < rb * rb) {
      return vec4f(t, ba * inverseSqrt(m0));
    }
  }
  let rr = ra - rb;
  let hy = m0 + rr * rr;
  let k2 = m0 * m0 - m2 * m2 * hy;
  let k1 = m0 * m0 * m3 - m1 * m2 * hy + m0 * ra * (rr * m2);
  let k0 = m0 * m0 * m5 - m1 * m1 * hy + m0 * ra * (rr * m1 * 2.0 - m0 * ra);
  let h = k1 * k1 - k2 * k0;
  if (h < 0.0) {
    return vec4f(-1.0);
  }
  let t = (-k1 - sqrt(h)) / k2;
  let y = m1 + t * m2;
  if (y < 0.0 || y > m0) {
    return vec4f(-1.0);
  }
  return vec4f(t, normalize(m0 * (m0 * (oa + t * rd) + rr * ba * ra) - ba * hy * y));
}

// A box centered on the origin, `half` its half size, in its own frame.
fn iBox(ro: vec3f, rd: vec3f, half: vec3f) -> vec4f {
  let s = select(vec3f(1.0), vec3f(-1.0), rd < vec3f(0.0));
  let m = s / max(abs(rd), vec3f(1e-8));
  let n = m * ro;
  let k = abs(m) * half;
  let t1 = -n - k;
  let t2 = -n + k;
  let tn = max(max(t1.x, t1.y), t1.z);
  let tf = min(min(t2.x, t2.y), t2.z);
  if (tn > tf || tf < 0.0) {
    return vec4f(-1.0);
  }
  let nor = -s * step(t1.yzx, t1.xyz) * step(t1.zxy, t1.xyz);
  return vec4f(tn, nor);
}

// A disc at c facing n, of radius r: its front, or its back.
fn iDisc(ro: vec3f, rd: vec3f, c: vec3f, n: vec3f, r: f32) -> vec4f {
  let d = dot(rd, n);
  if (abs(d) < 1e-6) {
    return vec4f(-1.0);
  }
  let t = dot(c - ro, n) / d;
  let q = ro + rd * t - c;
  if (dot(q, q) > r * r) {
    return vec4f(-1.0);
  }
  return vec4f(t, n * -sign(d));
}

// A flat ring at height y round the y axis through c, from r0 out to r1,
// facing up.
fn iAnnulus(ro: vec3f, rd: vec3f, c: vec2f, y: f32, r0: f32, r1: f32) -> vec4f {
  if (abs(rd.y) < 1e-6) {
    return vec4f(-1.0);
  }
  let t = (y - ro.y) / rd.y;
  let q = ro.xz + rd.xz * t - c;
  let d = dot(q, q);
  if (d < r0 * r0 || d > r1 * r1) {
    return vec4f(-1.0);
  }
  return vec4f(t, 0.0, -sign(rd.y), 0.0);
}

// The ray's nearest approach to the segment from a to b: the squared
// distance between them there, how far along the ray, and how far along the
// segment (0 at a, 1 at b).
fn raySegment(ro: vec3f, rd: vec3f, a: vec3f, b: vec3f) -> vec3f {
  let ba = b - a;
  let oa = ro - a;
  let bb = max(dot(ba, ba), 1e-12);
  let rb = dot(rd, ba);
  let ro_a = dot(rd, oa);
  let ba_oa = dot(ba, oa);
  let den = max(bb - rb * rb, 1e-12);
  var s = clamp((ba_oa - rb * ro_a) / den, 0.0, 1.0);
  let t = max(dot(a + ba * s - ro, rd), 0.0);
  s = clamp(dot(ro + rd * t - a, ba) / bb, 0.0, 1.0);
  let q = ro + rd * t - a - ba * s;
  return vec3f(dot(q, q), t, s);
}

// How much of the light from far along rd a sphere leaves, softly (after
// I. Quilez): 1 where it casts no shadow, k the sharpness.
fn sphereShadow(ro: vec3f, rd: vec3f, c: vec3f, r: f32, k: f32) -> f32 {
  let oc = ro - c;
  let b = dot(oc, rd);
  let c2 = dot(oc, oc) - r * r;
  let h = b * b - c2;
  let d = sqrt(max(0.0, r * r - h)) - r;
  let t = -b - sqrt(max(h, 0.0));
  return select(sstep(0.0, 1.0, 2.5 * k * d / t), 1.0, t < 0.0);
}

// ---- Light --------------------------------------------------------------------

// The light a surface turned at cos_t to the eye reflects, of its color f0
// (Schlick).
fn fresnel(f0: vec3f, cos_t: f32) -> vec3f {
  let k = 1.0 - clamp(cos_t, 0.0, 1.0);
  let k2 = k * k;
  return f0 + (1.0 - f0) * k2 * k2 * k;
}

// How much of a light from l a surface of roughness `rough` (0 a mirror, 1
// chalk) sends toward v, times the cosine of the light's angle: the GGX
// highlight, with Smith's shadowing, before the Fresnel term.
fn highlight(n: vec3f, v: vec3f, l: vec3f, rough: f32) -> f32 {
  let h = normalize(v + l);
  let nh = max(dot(n, h), 0.0);
  let nl = max(dot(n, l), 0.0);
  let nv = max(dot(n, v), 1e-3);
  let a = max(rough * rough, 2e-3);
  let a2 = a * a;
  let d = nh * nh * (a2 - 1.0) + 1.0;
  let k = a * 0.5;
  let g = (nl / (nl * (1.0 - k) + k)) * (nv / (nv * (1.0 - k) + k));
  return a2 / (PI * d * d) * g / (4.0 * nv);
}

// The camera's ray through uv: from `eye` toward `look`, with `tan_half` the
// tangent of half the field of view, top to bottom.
fn cameraRay(uv: vec2f, eye: vec3f, look: vec3f, tan_half: f32) -> vec3f {
  let f = normalize(look - eye);
  let r = normalize(cross(f, vec3f(0.0, 1.0, 0.0)));
  let u = cross(r, f);
  let p = aspect(uv);
  return normalize(f + (p.x * r + p.y * u) * tan_half);
}

// A frame round a direction n: two directions at right angles to it and to
// each other.
fn frameOf(n: vec3f) -> mat2x3f {
  let a = select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(n.y) > 0.9);
  let t = normalize(cross(a, n));
  return mat2x3f(t, cross(n, t));
}
