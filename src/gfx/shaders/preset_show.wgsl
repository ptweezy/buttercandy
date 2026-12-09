
// The second pass of a preset that keeps hidden state: show() makes the
// picture from the state just written.
@fragment
fn fs_show(in: VsOut) -> @location(0) vec4f {
  loadGlobals();
  var c = show(in.uv);
  c = select(c, vec3f(0.0), c != c);
  return vec4f(clamp(c, vec3f(0.0), vec3f(32.0)), 1.0);
}
