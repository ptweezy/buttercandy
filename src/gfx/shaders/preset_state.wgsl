
// The state pass of a preset that keeps hidden state: state() writes four
// numbers a pixel, which are kept and never shown. (The show pass, which
// makes the picture from them, is in preset_show.wgsl.)
@fragment
fn fs_main(in: VsOut) -> @location(0) vec4f {
  loadGlobals();
  var s = state(in.uv);
  s = select(s, vec4f(0.0), s != s);
  return clamp(s, vec4f(-60000.0), vec4f(60000.0));
}
