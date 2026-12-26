// Shared by every preset. A preset is a WGSL fragment that defines
//
//     fn scene(uv: vec2f) -> vec3f
//
// returning linear HDR color (values above 1 bloom). `uv` is (0,0) top-left.
//
// A preset that has to remember more than its own picture (marked `stateful`
// in src/gfx/presets.rs) defines these two instead:
//
//     fn state(uv: vec2f) -> vec4f   four numbers a pixel, kept from frame to
//                                    frame and never shown
//     fn show(uv: vec2f) -> vec3f    the picture, made from them
//
// state() runs first and reads the state of the frame before with kept();
// show() runs second, and there kept() reads the state just written. So what
// is slow to work out can be kept and reused, while what must answer the
// music at once is drawn afresh every frame. When the preset is first shown
// all four numbers are 0 everywhere.
//
// The state has one set of four numbers to each pixel of the picture, unless
// the preset asks for a fixed number of rows of it (`state_rows`), so that a
// simulation runs the same at every resolution. Then state() is drawn at that
// size, in the picture's shape, and both passes can find it with
// textureDimensions(tPrev). uRes is the size of the picture either way.
//
// A preset that needs more than four numbers a pixel can keep up to four
// sets of them (`state_layers`). Then state() returns all of them at once,
//
//     fn state(uv: vec2f) -> Layers      Layers(l0, l1, ...), one vec4f a set
//
// and the frame before's sets are in tPrev, tPrev1, tPrev2 and tPrev3, read
// blended with kept(), kept1(), kept2() and kept3().
//
// A simulation too stiff to step once a frame can ask for state() to run
// several times in a sixtieth of a second (`state_steps`). A shorter frame
// runs its share of them, at least one, and a longer frame runs them all:
// uSteps says how many this frame has and uStep which this is, counting
// from 0. A step covers uStepDt seconds: uDt / uSteps, but never more than a
// sixtieth of a second divided by `state_steps`, so that when frames are
// long the simulation stays stable and falls behind the clock instead (what
// is stable at any step can keep time with uDt / uSteps). Work meant to
// happen once a frame (laying down what the music did, moving what is kept
// in memory pixels) goes in the step where uStep is 0, and moves by uDt.
// show() runs once, after the last.
//
// Everything named u* below is set before scene() runs and can be read from
// any function. The textures (spectrum, waveform, chroma, pan, history) are 8-bit:
// good for color and brightness, too coarse to drive geometry or anything
// that gets differentiated. Use the u* floats for shape.

struct Globals {
  a: vec4f, // resolution.xy, time, dt
  b: vec4f, // bass, mid, treble, level
  c: vec4f, // beat pulse, audio phase, beat count, history head row
  d: vec4f, // frame-rate factor (dt * 60), centroid, idle, energy
  e: vec4f, // onset pulses: low, mid, high; harmony
  f: vec4f, // onset counts: low, mid, high; tonal
  beat_ages: vec4f,
  kick_ages: vec4f,
  snare_ages: vec4f,
  hat_ages: vec4f,
  g: vec4f, // reactivity, bass line, tune, pitch
  note_ages: vec4f,
  kick_hits: vec4f,
  snare_hits: vec4f,
  hat_hits: vec4f,
  note_hits: vec4f,
  note_pitches: vec4f,
  h: vec4f, // note pulse, note count, steps this frame, this step
  i: vec4f, // grid: tempo, beat phase, bar phase, lock
  j: vec4f, // bars, beat of the bar, beats to the bar, seconds since the last drop
  k: vec4f, // chord: root, minor, sure, seconds held
  l: vec4f, // the chord before: root, minor; the bass note; seconds to the next part
  m: vec4f, // key: tonic, minor, sure; seconds to the next drop
  n: vec4f, // stereo: width, balance, stereo; drops so far
  o: vec4f, // the form: part, changes of part, seconds since the last, build
  p: vec4f, // the song: how many have begun, seconds since this one did, another coming, mixed in
  hear: vec4f, // what is heard: music, talk, only the room; spare
  grid: vec4f, // the count holding, the bar's first beat sure, the tempo's level sure; spare
  arc: vec4f, // how big now for this song, rising or falling, how far through, the last big part
  ahead: vec4f, // seconds to a lift, how sure; seconds to the end, how sure
  moment: vec4f, // build, peak, breakdown, outro
  phrase: vec4f, // bar of eight, sure of four, sure of eight, seconds to the next line of four
  part: vec4f, // kind of part, how sure, seconds it has played, lines of eight so far
  pull: vec4f, // tension, a chord change on the coming beat, seconds since home, how strongly
  key_change: vec4f, // seconds since the key changed, the key before, the step, surprise
  roles: vec4f, // lead, pad, comp, arp
  lead: vec4f, // singing, the lead's pitch, how high in its range, rising or falling
  tune: vec4f, // the phrase's span, where its top fell, seconds since a leap, since a lead note
  drive: array<vec4f, 10>,
}

// (The u* variables further down are copies of these, to be read by name.
// Where a loop picks from one by number, some graphics cards are quicker with
// the block itself, `G.kick_ages[k]` for `uKickAges[k]`: they put the whole
// copy in memory, at every pixel, to pick from it. Loops that gained nothing
// by that read the copies, and a preset that changes a copy, as sprinkles
// does, has to.)
@group(0) @binding(0) var<uniform> G: Globals;
@group(0) @binding(1) var tAudio: texture_2d<f32>;
@group(0) @binding(2) var tHist: texture_2d<f32>;
@group(0) @binding(3) var tPal: texture_2d<f32>;
@group(0) @binding(4) var sClamp: sampler;
@group(0) @binding(5) var sHist: sampler;
@group(0) @binding(6) var sPal: sampler;
@group(0) @binding(7) var tData: texture_2d<f32>;
@group(1) @binding(0) var tPrev: texture_2d<f32>;

// Render-target size in pixels.
var<private> uRes: vec2f;
// Seconds since launch, and seconds since the last frame.
var<private> uTime: f32;
var<private> uDt: f32;
// Smoothed band energies, 0..1.
var<private> uBass: f32;
var<private> uMid: f32;
var<private> uTreb: f32;
var<private> uLevel: f32;
// 1 on a beat (an onset below 200 Hz: the kick), decaying to 0 over about
// half a second; and how many beats there have been.
var<private> uBeat: f32;
var<private> uBeats: f32;
// Seconds since each of the last four beats, newest first (10 = long ago or
// never). An event launched on a beat knows how far it has traveled, and
// the three before it are still there to fade out instead of popping:
//   for (var k = 0; k < 4; k++) { ripple(uBeatAges[k], uBeats - f32(k)); }
// The second argument is that beat's number: hash it for a per-event seed.
var<private> uBeatAges: vec4f;
// uBeatAges.x: seconds since the last beat.
var<private> uBeatAge: f32;
// Older names for the drum voices (see "The five voices" below, and prefer
// those): Low is the kick, Mid the snare, High the hats.
var<private> uOnsetLow: f32;
var<private> uOnsetMid: f32;
var<private> uOnsetHigh: f32;
var<private> uOnsetLowN: f32;
var<private> uOnsetMidN: f32;
var<private> uOnsetHighN: f32;
var<private> uOnsetLowAges: vec4f;
var<private> uOnsetMidAges: vec4f;
var<private> uOnsetHighAges: vec4f;
// Spectral centroid, 0..1 along the same log-frequency axis as spec(): how
// bright the sound is right now. Smooth. About 0.25 for a bass-heavy mix,
// 0.35-0.45 for a bright one, 0.6 and up for a riser or hats on their own.
var<private> uCentroid: f32;
// How full the mix has been over the last couple of seconds, 0..1: low in a
// breakdown, high in a drop. Compare with uLevel to catch the change.
var<private> uEnergy: f32;
// Where the harmony sits on the circle of fifths, 0..1 and CYCLIC: use it as
// a palette offset or an angle, e.g. pal(uHarmony + ...). It glides to a new
// value when the chord changes, and related chords are close together: the
// chords of one key span only about 0.15. Multiply it by a whole number
// (which keeps it cyclic) for a bigger swing.
var<private> uHarmony: f32;
// How clearly the sound has a tonal center: 0 noise or silence, toward 1 a
// single clear note. A major triad is about 0.6.
var<private> uTonal: f32;
// 1 while nothing is playing and the ambient idle animation is feeding the
// spectrum, waveform and chroma; 0 with music. There are no beats or onsets
// while idle, so give the picture a life of its own (from uTime) then.
var<private> uIdle: f32;
// How hard the user wants the picture to react, 0..1 (a setting; 0.5 by
// default). The signals above already follow it: pulses peak at uReact, the
// band energies swing less, the spectrum moves more smoothly and fewer claps
// and hats count. The rest is the preset's job. Scale by it the size of
// anything an event sets in motion (a shove, a punch, a squash, a camera
// kick, a flash), and let it slow whatever moves all the time, for example
// speed * mix(0.5, 1.0, uReact). At 0 the picture should still drift and
// still show the music, only gently.
var<private> uReact: f32;
// A clock that runs faster when the music is louder.
var<private> uPhase: f32;
// Fractional row of "now" in the spectrogram history.
var<private> uHistHead: f32;
// dt * 60: scale per-frame feedback amounts by this to stay rate independent.
var<private> FR: f32;
// For a preset that keeps state: how many times state() runs this frame,
// which of them this is, from 0, and the seconds each covers (see
// `state_steps` above).
var<private> uSteps: f32;
var<private> uStep: f32;
var<private> uStepDt: f32;

// ---- The grid, the chord and the stereo image --------------------------------
//
// Where the music is, not only what it is doing (src/audio/grid.rs and
// harmony.rs). The grid assumes bars of four beats.

// Beats a minute.
var<private> uTempo: f32;
// How far through the beat, 0..1 (0 on the beat), and through the bar (0 on
// its first beat). The beat glides and never jumps back; the bar jumps by a
// beat when the grid changes its mind about which beat comes first.
var<private> uBeatPhase: f32;
var<private> uBarPhase: f32;
// Bars so far (a whole number), which beat of the bar this is (from 0), and
// how many beats the bar has: four, or three once the music has shown
// itself to go in threes.
var<private> uBars: f32;
var<private> uBeatOfBar: f32;
var<private> uMeter: f32;
// How firmly the grid has hold of the music, 0..1: near 0 when there is no
// steady beat to find (silence, idle, a rubato piano, a drone), and above
// about 0.5 once the beat is plain. Fade whatever stands on the grid by it.
var<private> uLock: f32;
// The chord: its root (0 is C, up to 11, B), 1 if it is minor (0 major), how
// sure (0..1; it falls under drums alone, when the last chord stands) and
// seconds since it changed. And the chord before it.
var<private> uChordRoot: f32;
var<private> uChordMinor: f32;
var<private> uChordSure: f32;
var<private> uChordHeld: f32;
var<private> uChordWasRoot: f32;
var<private> uChordWasMinor: f32;
// The pitch class of the bass note sounding, or -1 if there is none.
var<private> uBassNote: f32;
// The key, as for the chord: tonic, minor, how sure.
var<private> uKeyTonic: f32;
var<private> uKeyMinor: f32;
var<private> uKeySure: f32;
// The stereo image: how wide, 0..1 (0 for a mono source or a mix with
// everything in the middle, toward 0.5 when much is panned hard or spread);
// where the weight of the mix sits, -1 (left) to 1 (right); and 1 while the
// source is stereo at all (0 for a mono one, like most microphones).
var<private> uWidth: f32;
var<private> uBalance: f32;
var<private> uStereo: f32;
// The form of the music. Which part of the song is playing, a whole number:
// the parts are numbered as they are first heard (0, 1, 2...), and a part
// that comes round again (a chorus) has the number it had. Hash it for a
// look the picture comes back to with the music. How many times the music
// has gone from one part to another (hash it for a look it never comes
// back to), and seconds since it last did (10 = long ago or never). A
// change is told a bar or so after it happens, and only when the sound
// has plainly changed and stayed changed: every twenty seconds or so in a
// pop song, and not at every section a listener would name.
var<private> uPart: f32;
var<private> uPartN: f32;
var<private> uPartAge: f32;
// How much the music is building up, 0..1: getting brighter and busier
// from beat to beat, as before a drop. Smooth, and 0 again once it drops.
var<private> uBuild: f32;
// The beat coming back: seconds since the first kick after two bars with
// next to none (a drop, or the band coming in again; 10 = long ago or
// never), and how many times it has. Told with that kick, like uKick.
var<private> uDropAge: f32;
var<private> uDropN: f32;
// Another song: how many songs have begun since the app started listening
// (hash it for a look that lasts a song), and seconds since this one did
// (10 = long ago or never). A song begins with a file as it is loaded; and
// in music from elsewhere with the first sound after a long silence (of 20
// seconds), or where what plays is taken for another song than before: that
// last is told a few seconds in, and not every time.
var<private> uSongN: f32;
var<private> uSongAge: f32;
// What is coming, when the music is a file (which is heard through when it
// is loaded): seconds until the next change of part, and until the beat
// next comes back. 10 when that is ten seconds off or more, when there is
// none, and for any other music, which is heard only as it sounds. A file
// also has its beat and bars from its first second, and its changes of
// part when they happen rather than a bar after.
var<private> uPartIn: f32;
var<private> uDropIn: f32;

// The song's shape: where it is going, its lines, its pull, who plays.
// Each is shown only once it has been measured to say what it says here;
// until then it holds what it would where nothing is known, never jumping.
// Ages are capped at 10 (long ago, or never), and so are the seconds to
// what is foreseen (10: nothing foreseen). Each "sure" goes with the value
// before it and is how likely that is; for a file, heard through before, it
// is mostly near 1.
//
// Not heard yet: always 0.
// How sure it is that another song is coming in.
var<private> uSongNew: f32;
// Not heard yet: always 0.
// How sure it is that this song was mixed into the one before.
var<private> uSongMixed: f32;
// Not heard yet: always (0, 0, 0, 0).
// What is heard, each how sure, 0..1: music, talk, or only the room.
var<private> uHear: vec4f;
// Not heard yet: always 0.
// How firmly the count holds, 0..1, so that what stands on the grid can
// keep in step through a fill. Where it is not heard there is only uLock to
// go by: take the greater of the two.
var<private> uHold: f32;
// Not heard yet: always 0.
// How sure it is which beat begins the bar, 0..1.
var<private> uBarSure: f32;
// Not heard yet: always 1.
// How sure it is that the beat counted is the one felt, not twice or half
// as fast, 0..1.
var<private> uLevelSure: f32;
// Not heard yet: always 0.5.
// How big the music is now, for this song, 0..1.
var<private> uArc: f32;
// Not heard yet: always 0.
// Whether the song is rising (toward 1) or falling away (toward -1).
var<private> uArcTrend: f32;
// Not heard yet: always 0.
// How far through the song the music is, 0..1.
var<private> uThrough: f32;
// Not heard yet: always 0.
// How sure it is that this is the song's last big part, 0..1.
var<private> uLast: f32;
// Not heard yet: always 10.
// Seconds until the music lifts, and how sure.
var<private> uLiftIn: f32;
// Not heard yet: always 0.
var<private> uLiftSure: f32;
// Not heard yet: always 10.
// Seconds until the song ends, and how sure.
var<private> uEndIn: f32;
// Not heard yet: always 0.
var<private> uEndSure: f32;
// Not heard yet: always (0, 0, 0, 0).
// What the moment is, each how much, 0..1: a build, a peak, a breakdown,
// the outro.
var<private> uMoment: vec4f;
// The bars as lines: which bar of a line of eight, with the fraction of it
// gone (0 up to 8); how sure the lines of four are, and of eight (0 where
// nothing is known of them); seconds to the next line of four (10 unless
// that is sure, by 0.6 or more).
var<private> uPhrase: vec4f;
// Not heard yet: always 0.
// The kind of part playing (an intro, a verse, a chorus...: 0 for none
// named) and how sure.
var<private> uKind: f32;
// Not heard yet: always 0.
var<private> uKindSure: f32;
// Seconds this part has been playing, from where it began (600 where that
// is not known).
var<private> uPartFor: f32;
// Lines of eight gone by for sure since the song began (hash it for a look
// per line).
var<private> uPhrases: f32;
// The harmony's tension, 0..1: 0 at home and where no chord sounds, high far
// from home. It eases up in under half a second and down in under a second.
var<private> uTension: f32;
// How likely the chord is to change on the coming beat, 0..1, told as each
// beat begins. (One beat in four brings a change.)
var<private> uChordNext: f32;
// Not heard yet: always 10.
// Seconds since the harmony came home, and how strongly, 0..1.
var<private> uHomeAge: f32;
// Not heard yet: always 0.
var<private> uHomeStrength: f32;
// Seconds since the key (uKeyTonic, uKeyMinor) last changed, up to 10: within
// the song, or with another one.
var<private> uKeyAge: f32;
// The last key known before it changed: its tonic (0 is C, up to 11), or -1
// for none.
var<private> uKeyWasTonic: f32;
// 1 if the key before was minor.
var<private> uKeyWasMinor: f32;
// How far the key stepped, in semitones (-5 to 6; 0 with another song).
var<private> uKeyStep: f32;
// How surprising the last change of chord was, 0..1. It stays until the
// next, and is 0 for a song's first chord.
var<private> uSurprise: f32;
// Not heard yet: always 0.
// How sure it is that something plays a lead, a pad, chords between the
// beats (comp), an arpeggio, each 0..1.
var<private> uLead: f32;
// Not heard yet: always 0.
var<private> uPad: f32;
// Not heard yet: always 0.
var<private> uComp: f32;
// Not heard yet: always 0.
var<private> uArp: f32;
// Not heard yet: always 0.
// How sure it is that somebody sings, 0..1.
var<private> uSinging: f32;
// Not heard yet: always 0.
// The lead's pitch, as a MIDI note (0 for none).
var<private> uLeadPitch: f32;
// Not heard yet: always 0.5.
// How high the tune is in its range, 0..1.
var<private> uTuneHeight: f32;
// Not heard yet: always 0.
// Whether the tune is rising (toward 1) or falling (toward -1).
var<private> uTuneSlope: f32;
// Not heard yet: always 0.
// How wide the tune's line spans, 0..1 (of two octaves).
var<private> uTuneSpan: f32;
// Not heard yet: always 0.
// Where in its line the tune's top fell, 0..1.
var<private> uTuneArch: f32;
// Not heard yet: always 10.
// Seconds since the tune leapt.
var<private> uLeapAge: f32;
// Not heard yet: always 10.
// Seconds since the lead's last note began.
var<private> uLeadNoteAge: f32;

// Where something heard `age` seconds ago is on the grid, in bars since the
// grid began counting: the whole part is which bar, the fraction where in it.
fn barAt(age: f32) -> f32 {
  return uBars + uBarPhase - age * uTempo / (60.0 * uMeter);
}
// The same for hit k of each voice. A hit is told a moment after it sounds
// (it waits to be sure what it is: a snare `TOLD` seconds, and each of the
// others its own time), so it is placed that much earlier, where it sounded.
// (The grid's `WAITS`.)
const TOLD: f32 = 0.021;
const TOLD_KICK: f32 = 0.03;
const TOLD_HAT: f32 = 0.022;
const TOLD_NOTE: f32 = 0.06;
fn kickBar(k: i32) -> f32 { return barAt(uKickAges[k] + TOLD_KICK); }
fn snareBar(k: i32) -> f32 { return barAt(uSnareAges[k] + TOLD); }
fn hatBar(k: i32) -> f32 { return barAt(uHatAges[k] + TOLD_HAT); }
fn noteBar(k: i32) -> f32 { return barAt(uNoteAges[k] + TOLD_NOTE); }

// A preset may have a companion in Rust (src/gfx/driver.rs) that runs once a
// frame and works out what a shader cannot: these are the forty numbers
// it sends, and driveData() reads the table it keeps. All zero for a preset
// with no driver.
var<private> uDrive: array<vec4f, 10>;

const PI: f32 = 3.14159265359;
const TAU: f32 = 6.28318530718;
const HIST_ROWS: f32 = 256.0;

// ---- Colors -----------------------------------------------------------------
//
// The palette the viewer picked, and any number of colors that go with it
// (src/family.rs makes them). How far those may be from the palette's own is
// a setting, down to not at all: then every function below gives the
// palette's own colors.
//
// Its texture's rows: the loop, the voices' own colors, a ring of shades
// round each of them, and the loop once more for each of the crowd, with the
// first again after the last.
const PAL_ROWS: f32 = 40.0;
const PAL_SHADES: f32 = 2.0;
const PAL_CROWD: f32 = 7.0;
const PAL_WEARERS: f32 = 32.0;

// The active color palette, cyclic in t. It is made over for each part of a
// song: the loop is turned, some colors get more room, and each is moved a
// little. So ask for a color by its t, and not for "the pink".
fn pal(t: f32) -> vec3f {
  return textureSampleLevel(tPal, sPal, vec2f(t, 0.5 / PAL_ROWS), 0.0).rgb;
}
// The same color as one of a crowd wears it: lighter or deeper, richer or
// paler, or a little round the hues. For many things side by side (balls,
// petals, tiles, bars), so that no two are quite alike. `who` is 0..1 and
// cyclic, and near values give near colors: nth(number) for things that are
// counted, a hash for things that are not, a place for a slow change across
// the picture.
fn palOf(t: f32, who: f32) -> vec3f {
  let row = PAL_CROWD + 0.5 + fract(who) * PAL_WEARERS;
  return textureSampleLevel(tPal, sPal, vec2f(t, row / PAL_ROWS), 0.0).rgb;
}
// 0..1 for the i-th of any number of things (a whole number), each far from
// those just before and after it. No two of 4096 are the same; then they
// begin again, since a hit's number after hours of listening is too big for
// the product's fraction to be kept.
fn nth(i: f32) -> f32 {
  return fract((i - 4096.0 * floor(i / 4096.0)) * 0.61803399);
}

// ---- The five voices --------------------------------------------------------
//
// buttercandy hears five voices in the music and tells them apart by their
// sound, not just their pitch: the KICK (a hit in the low end), the SNARE
// (or clap: a burst of noise through the mids), the HATS (a burst of noise
// up high with nothing under it), the BASS line (the low end that stays when
// the kicks are taken out) and the TUNE (melody and chords: the pitched part
// of the mids).
//
// Every preset answers each voice in the same recognizable way, so that a
// viewer can tell what the picture is reacting to, and learns it once for all
// of them. Three cues, always together:
//
//   color    each voice owns one color of the palette, voiceCol(VOICE).
//            Whatever a voice sets off is drawn in its color, and nothing
//            else is drawn in a way that could be mistaken for it. Each hit
//            has a shade of it to itself (kickCol and the rest, below).
//            pal() is for the scenery: whatever is there regardless of who
//            is playing.
//   motion   KICK   a slow, heavy push outward, then a slow release.
//            SNARE  a crack: sudden, bright, straight, gone in an instant.
//            HATS   tiny quick sparkles.
//            BASS   a swell: the size or weight of something, breathing.
//            TUNE   a glide: height follows the pitch, never a jolt.
//            The envelopes below are these motions; use them rather than
//            inventing others.
//   place    KICK   the biggest thing in the picture, from the center or
//                   from below.
//            SNARE  cuts across the picture, at the scale of a limb.
//            HATS   the finest detail, in the upper part or round the edge.
//            BASS   the lowest or outermost mass.
//            TUNE   the middle, moving up and down with the pitch.
//
// A voice that is not playing leaves no trace: with only a kick drum
// sounding, nothing in the snare's color moves.
const KICK: i32 = 0;
const SNARE: i32 = 1;
const HATS: i32 = 2;
const BASS: i32 = 3;
const TUNE: i32 = 4;

// The color a voice owns in the active palette. It is the same for as long
// as the palette is worn.
fn voiceCol(v: i32) -> vec3f {
  return textureSampleLevel(tPal, sPal, vec2f((f32(v) + 0.5) / 5.0, 1.5 / PAL_ROWS), 0.0).rgb;
}
// A shade of it: a ring of colors round the voice's own, each far nearer to
// that than to any other voice's. `s` is 0..1 and cyclic, and near values
// give near shades. Use nth(number) for the hits of a drum, and what the
// music is doing for what goes on sounding (see below).
fn shadeOf(v: i32, s: f32) -> vec3f {
  return textureSampleLevel(tPal, sPal, vec2f(s, (PAL_SHADES + 0.5 + f32(v)) / PAL_ROWS), 0.0).rgb;
}

// The drums. For each: a pulse (1 on a hit, decaying; peaks at uReact), how
// many hits there have been (hash it for a per-hit seed), seconds since each
// of the last four hits, newest first (10 = long ago or never), and how hard
// each of those four was, 0..1 (a ghost note is small, an accent is 1).
var<private> uKick: f32;
var<private> uKickN: f32;
var<private> uKickAges: vec4f;
var<private> uKickHits: vec4f;
var<private> uSnare: f32;
var<private> uSnareN: f32;
var<private> uSnareAges: vec4f;
var<private> uSnareHits: vec4f;
var<private> uHat: f32;
var<private> uHatN: f32;
var<private> uHatAges: vec4f;
var<private> uHatHits: vec4f;
// Notes starting in the tune (a pluck, a piano key, a sung syllable): the
// same four things.
var<private> uNote: f32;
var<private> uNoteN: f32;
var<private> uNoteAges: vec4f;
var<private> uNoteHits: vec4f;
// And which note each of those four was: its pitch as a MIDI note number
// with its fraction (60 is middle C, 69 the A above it, 12 to the octave),
// or 0 where the pitch could not be told. It may move by a semitone or so
// in the note's first eighth of a second, as a voice slides up to its
// note. Of notes struck together it is one of them, usually the highest;
// about one in ten is told an octave off. See noteHeight and noteClass.
var<private> uNotePitches: vec4f;
// The bass line, 0..1: how much held bass there is, with the kicks taken out.
var<private> uBassLine: f32;
// The tune, 0..1: how much melody and harmony there is.
var<private> uTune: f32;
// How high the tune sits, 0..1: rises as a melody rises. Smooth.
var<private> uPitch: f32;

// The motions. Each returns 0..1 for hit k (0 is the newest, 3 the oldest)
// of its voice: how far into its gesture that hit is, already scaled by how
// hard it was and by uReact, with an attack that lengthens as uReact falls.
// Sum the four (see kickSum) and nothing pops when a new hit arrives.
// (suminagashi.wgsl and sprinkles.wgsl need the running total of these, and so
// repeat their shape and constants: change them together.)
fn hitEnv(age: f32, hit: f32, attack: f32, release: f32) -> f32 {
  let rise = attack * (1.0 + 2.5 * (1.0 - uReact));
  return sstep(0.0, rise, age) * exp(-max(age - rise, 0.0) / release) * hit * mix(0.35, 1.0, uReact);
}
// KICK: a slow, heavy push. In by about 60 ms, out over half a second.
fn kickEnv(k: i32) -> f32 {
  return hitEnv(uKickAges[k], uKickHits[k], 0.06, 0.20);
}
// SNARE: a crack. In at once, gone in a seventh of a second.
fn snareEnv(k: i32) -> f32 {
  return hitEnv(uSnareAges[k], uSnareHits[k], 0.012, 0.055);
}
// HATS: a tick. Shorter still.
fn hatEnv(k: i32) -> f32 {
  return hitEnv(uHatAges[k], uHatHits[k], 0.008, 0.03);
}
// A note of the TUNE: a pluck, ringing for a third of a second.
fn noteEnv(k: i32) -> f32 {
  return hitEnv(uNoteAges[k], uNoteHits[k], 0.02, 0.14);
}
// Where note k of the tune sits, 0..1 from the A two octaves below the A
// above middle C to the A two octaves above it: a tune that climbs,
// climbs. And 0.5 where its pitch could not be told.
fn noteHeight(k: i32) -> f32 {
  let p = uNotePitches[k];
  return select(0.5, clamp((p - 45.0) / 48.0, 0.0, 1.0), p > 0.0);
}
// Which of the twelve notes of the scale it is, 0..1 and CYCLIC, a fifth at
// a time as uHarmony goes round: the same note in any octave is the same
// value, and notes that sound well together are close. For a hue. (And
// uHarmony where its pitch could not be told.)
fn noteClass(k: i32) -> f32 {
  let p = uNotePitches[k];
  return select(uHarmony, fract(round(p) * 7.0 / 12.0), p > 0.0);
}
// All four hits of a voice at once, for when the hits need not be told
// apart: a smooth 0..1 that never jumps down when a new hit arrives.
fn kickSum() -> f32 {
  return min(kickEnv(0) + kickEnv(1) + kickEnv(2) + kickEnv(3), 1.0);
}
fn snareSum() -> f32 {
  return min(snareEnv(0) + snareEnv(1) + snareEnv(2) + snareEnv(3), 1.0);
}
fn hatSum() -> f32 {
  return min(hatEnv(0) + hatEnv(1) + hatEnv(2) + hatEnv(3), 1.0);
}
fn noteSum() -> f32 {
  return min(noteEnv(0) + noteEnv(1) + noteEnv(2) + noteEnv(3), 1.0);
}

// The color of hit k of each voice: a shade that is that hit's own for as
// long as it shows. Every kick, clap and tick has another. A note has that
// of its pitch, a semitone at a time round the ring: the same note is the
// same shade in any octave, and a voice that slides hardly changes it.
// (Each looks its color up, so in a loop over the hits ask only where the
// hit's light is more than nothing.)
fn kickCol(k: i32) -> vec3f { return shadeOf(KICK, nth(uKickN - f32(k))); }
fn snareCol(k: i32) -> vec3f { return shadeOf(SNARE, nth(uSnareN - f32(k))); }
fn hatCol(k: i32) -> vec3f { return shadeOf(HATS, nth(uHatN - f32(k))); }
fn noteCol(k: i32) -> vec3f {
  let p = uNotePitches[k];
  return shadeOf(TUNE, select(uHarmony * 3.0, p / 12.0, p > 0.0));
}
// Which of the twelve notes a place on the axis of spec() is, 0..1 and
// cyclic, counted as noteCol counts them (0 is a C): so that what stands for
// a frequency has the shade of the notes that sound there,
// shadeOf(TUNE, pitchClassAt(x)).
fn pitchClassAt(x: f32) -> f32 {
  return fract(x * 9.0588937 + 0.8755);
}
// And of what goes on sounding, the bass line and the tune: a shade that
// glides to another as the chord changes.
fn bassCol() -> vec3f { return shadeOf(BASS, uHarmony * 3.0); }
fn tuneCol() -> vec3f { return shadeOf(TUNE, uHarmony * 3.0); }
// All four hits of a voice at once as light, each in its own color: what
// `voiceCol(KICK) * kickSum()` is where the hits share one.
fn hitsLit(e: vec4f, a: vec3f, b: vec3f, c: vec3f, d: vec3f) -> vec3f {
  return (a * e.x + b * e.y + c * e.z + d * e.w) / max(e.x + e.y + e.z + e.w, 1.0);
}
fn kickLit() -> vec3f {
  let e = vec4f(kickEnv(0), kickEnv(1), kickEnv(2), kickEnv(3));
  return hitsLit(e, kickCol(0), kickCol(1), kickCol(2), kickCol(3));
}
fn snareLit() -> vec3f {
  let e = vec4f(snareEnv(0), snareEnv(1), snareEnv(2), snareEnv(3));
  return hitsLit(e, snareCol(0), snareCol(1), snareCol(2), snareCol(3));
}
fn hatLit() -> vec3f {
  let e = vec4f(hatEnv(0), hatEnv(1), hatEnv(2), hatEnv(3));
  return hitsLit(e, hatCol(0), hatCol(1), hatCol(2), hatCol(3));
}
fn noteLit() -> vec3f {
  let e = vec4f(noteEnv(0), noteEnv(1), noteEnv(2), noteEnv(3));
  return hitsLit(e, noteCol(0), noteCol(1), noteCol(2), noteCol(3));
}

// The audio texture's rows: spectrum, waveform, peak-hold, fast spectrum,
// chroma, pan and focus. (audio::analysis::ROWS.)
const AUDIO_ROWS: f32 = 7.0;
fn audioRow(x: f32, row: f32) -> f32 {
  return textureSampleLevel(tAudio, sClamp, vec2f(x, (row + 0.5) / AUDIO_ROWS), 0.0).r;
}

// Log-frequency spectrum, x in 0..1 from 30 Hz to 16 kHz.
fn spec(x: f32) -> f32 {
  return audioRow(x, 0.0);
}

// Oscilloscope waveform, -1..1.
fn wave(x: f32) -> f32 {
  return audioRow(x, 1.0) * 2.0 - 1.0;
}

// Peak-hold spectrum: rises with spec(), then falls under gravity.
fn peak(x: f32) -> f32 {
  return audioRow(x, 2.0);
}

// Spectrum with a faster release, for twitchier motion.
fn fastSpec(x: f32) -> f32 {
  return audioRow(x, 3.0);
}

// Where the sound at frequency x (as in spec()) sits between the speakers:
// -1 hard left, 0 in the middle, 1 hard right. Weigh it by spec(x): where
// there is next to nothing, it means next to nothing.
fn panAt(x: f32) -> f32 {
  return audioRow(x, 5.0) * 2.0 - 1.0;
}

// How focused the sound at frequency x is where it sits, 0..1: 1 for a sound
// put in one place (however far to one side), low for reverb, a chorus, a
// wide pad, whatever comes from everywhere at once.
fn focusAt(x: f32) -> f32 {
  return audioRow(x, 6.0);
}

// Chroma: how strongly pitch class i is sounding, 0..1. 0 is C, then C#, D
// and so on up to 11, B; i wraps. Octaves are folded together, and what all
// twelve share (drums, noise) is taken out, so a chord lights its notes and
// a hi-hat lights none.
fn chroma(i: i32) -> f32 {
  let pc = f32(((i % 12) + 12) % 12);
  return audioRow((pc * 42.0 + 21.0) / 512.0, 4.0);
}

// Chroma at a continuous position around the pitch-class circle, blending
// smoothly between neighboring notes. x is cyclic in 0..1 and pitch class i
// is centered on (i + 0.5) / 12.
fn chromaAt(x: f32) -> f32 {
  let p = fract(x) * 12.0 - 0.5;
  let i = i32(floor(p));
  let f = p - floor(p);
  return mix(chroma(i), chroma(i + 1), f * f * (3.0 - 2.0 * f));
}

// Spectrogram history: spectrum at frequency x, at an absolute row. Rows
// wrap; `uHistHead - n` is n rows (sixtieths of a second) ago.
fn histRow(x: f32, row: f32) -> f32 {
  return textureSampleLevel(tHist, sHist, vec2f(x, (row + 0.5) / HIST_ROWS), 0.0).r;
}

// Entry i of the driver's table: 32-bit floats, unfiltered, 16384 entries.
fn driveData(i: i32) -> vec4f {
  return textureLoad(tData, vec2i(i & 1023, i >> 10), 0);
}

// This preset's previous frame, for feedback effects.
fn prev(uv: vec2f) -> vec3f {
  return textureSampleLevel(tPrev, sClamp, uv, 0.0).rgb;
}

// A stateful preset's kept numbers, blended between pixels. (For one pixel's
// own, unblended: textureLoad(tPrev, vec2i(uv * vec2f(textureDimensions(tPrev))), 0).)
fn kept(uv: vec2f) -> vec4f {
  return textureSampleLevel(tPrev, sClamp, uv, 0.0);
}

// Floored modulo (the WGSL % operator truncates).
fn fmod(x: f32, y: f32) -> f32 {
  return x - y * floor(x / y);
}

fn rot(a: f32) -> mat2x2f {
  let c = cos(a);
  let s = sin(a);
  return mat2x2f(c, -s, s, c);
}

// Rotate a color's hue by `a` radians.
fn hueRot(c: vec3f, a: f32) -> vec3f {
  let k = vec3f(0.57735);
  let ca = cos(a);
  return c * ca + cross(k, c) * sin(a) + k * dot(k, c) * (1.0 - ca);
}

fn hash21(p: vec2f) -> f32 {
  var p3 = fract(vec3f(p.x, p.y, p.x) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}

fn hash22(p: vec2f) -> vec2f {
  var p3 = fract(vec3f(p.x, p.y, p.x) * vec3f(0.1031, 0.1030, 0.0973));
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.xx + p3.yz) * p3.zy);
}

fn vnoise(p: vec2f) -> f32 {
  let i = floor(p);
  let f = fract(p);
  let u = f * f * (3.0 - 2.0 * f);
  return mix(
    mix(hash21(i), hash21(i + vec2f(1.0, 0.0)), u.x),
    mix(hash21(i + vec2f(0.0, 1.0)), hash21(i + vec2f(1.0, 1.0)), u.x),
    u.y,
  );
}

fn fbm(p0: vec2f) -> f32 {
  var p = p0;
  var amp = 0.5;
  var sum = 0.0;
  for (var i = 0; i < 5; i++) {
    sum += amp * vnoise(p);
    p = p * 2.02 + vec2f(17.1, 9.3);
    amp *= 0.5;
  }
  return sum;
}

// uv -> aspect-correct coordinates: y up, -1..1 vertically, origin centered.
fn aspect(uv: vec2f) -> vec2f {
  return vec2f((uv.x - 0.5) * 2.0 * uRes.x / uRes.y, (0.5 - uv.y) * 2.0);
}

// The inverse of aspect().
fn unaspect(p: vec2f) -> vec2f {
  return vec2f(p.x * uRes.y / uRes.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
}
