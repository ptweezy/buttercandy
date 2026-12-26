//! Headless rendering: drive the whole pipeline offscreen with the demo synth
//! (or a sound file) as the audio source and save a PNG. No window, no audio
//! device.
//!
//! This is how the visuals and interface are checked without a human in the
//! loop, and it doubles as a way to render wallpapers.
//!
//! The music is heard as the app hears the demo track (but for when a song
//! is said to begin) unless `--hear` says otherwise: exactly as it hears the
//! demo, a file, system audio or a microphone (`Hear`). And `--trace`
//! writes down what the ear believed as it went.

use std::io::Write;
use std::ops::Range;

use crate::Opts;
use crate::audio::Source;
use crate::audio::ahead::{self, Ahead, Hit};
use crate::audio::analysis::{AGE_CAP, Analysis, BINS};
use crate::audio::demo::DemoSynth;
use crate::audio::ear::Ear;
use crate::audio::form::KINDS;
use crate::audio::mind::WHO;
use crate::audio::ring::Tap;
use crate::audio::sense::Sense;
use crate::audio::survey::{Known, Song, Surveyor};
use crate::gfx::Gpu;
use crate::gfx::presets::{self, PRESETS};
use crate::gfx::renderer::{FRAME_FORMAT, Renderer};
use crate::palette;
use crate::settings::Settings;
use crate::stage::{Kit, Stage};
use crate::support::Support;
use crate::ui::Input;
use crate::ui::panels::{Panel, Place, Places};
use crate::ui::view::{COLORS_SHOWN, Loudness, Model, Popover, TrackRow, UpdateCheck};

/// The rate of a take's music: the one a file is heard through at, for its
/// survey is handed the music as it is.
const RATE: u32 = crate::audio::survey::RATE;

fn mock_tracks() -> Vec<TrackRow> {
    [
        ("Butterscotch Skyline", "The Confectioners", 214.0),
        ("Taffy Pull", "Sugar Rush", 187.0),
        ("Midnight Gumdrops", "Neon Pantry", 251.0),
        ("Sprinkle Theory", "Sugar Rush", 199.0),
        ("真夜中のキャンディ", "Tokyo Sweets Club", 233.0),
        (
            "Caramel Sun (Extended Sunrise Mix)",
            "The Confectioners feat. Honeycomb",
            412.0,
        ),
        ("Wormhole Lollipop", "Neon Pantry", 176.0),
    ]
    .into_iter()
    .map(|(title, artist, d)| TrackRow {
        title: title.into(),
        artist: artist.into(),
        duration: Some(d),
    })
    .collect()
}

/// What `--sheet` asks for: several frames tiled into one image.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sheet {
    /// Successive moments, `--every` seconds apart, filling a grid.
    Times { cols: u32, rows: u32 },
    /// The same moment in each of the palettes.
    Palettes,
    /// The same moment in several of the sets of colors made from the
    /// palette.
    Sets,
    /// The same moment in each of the presets.
    Presets,
    /// One column per voice of the music (kick, snare, hats, bass, tune),
    /// each playing alone, with successive moments down the column: what the
    /// preset makes of each voice by itself.
    Voices,
}

/// The voices `--solo` knows, in the order the shaders number them.
pub const VOICES: [&str; 5] = ["kick", "snare", "hats", "bass", "tune"];

/// How many sets of colors a sheet of them shows, by their numbers.
const SETS: [&str; 12] = [
    "set-1", "set-2", "set-3", "set-4", "set-5", "set-6", "set-7", "set-8", "set-9", "set-10", "set-11", "set-12",
];

/// Space between and around the frames of a sheet, in pixels.
const GUTTER: u32 = 6;

/// How a shot hears the music (`--hear`): as the app hears it from one of
/// its sources, told each frame what the app would tell it (`app.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hear {
    /// What shots have always done: the music as the app plays the demo
    /// track, its hits known a moment ahead, except that no song is said to
    /// begin unless the readout is drawn (`--ui ear`). Without it no song is
    /// counted (`uSongN` stays 0 and `uSongAge` at its cap), and the first
    /// sound does not start the ear afresh as a song's beginning does.
    Ahead,
    /// The music exactly as the app plays the demo track: as `Ahead`, with
    /// a song said to begin as it starts, whatever is drawn.
    Demo,
    /// As the app plays a file: a song said to begin as it starts, its hits
    /// known ahead, and the file heard through beside it by the survey,
    /// `--survey-speed` times faster than it plays, which hands the picture
    /// what it has found so far (`player.rs`): the beat once it has found
    /// it, the kinds of part once it has heard all of the file. Nothing is
    /// known past the file's end, and silence is played after it (the app
    /// goes on to the next file, or to the same one again). The demo track
    /// is played as a file a whole number of passes of its sections long.
    File,
    /// As the app hears system audio: nothing known ahead, where a song
    /// begins told by ear, and nothing given at all where whatever plays the
    /// music would have stopped (loopback capture gives nothing while
    /// nothing plays): through an exact silence of `STOPPED` seconds or
    /// more, from its first frame.
    Live,
    /// As the app hears a microphone, which keeps giving sound through a
    /// silence: as `Live`, with every silence given as it comes.
    Mic,
}

impl Hear {
    /// What `--hear` takes.
    pub const NAMES: [&str; 5] = ["ahead", "demo", "file", "live", "mic"];

    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "ahead" => Self::Ahead,
            "demo" => Self::Demo,
            "file" => Self::File,
            "live" => Self::Live,
            "mic" => Self::Mic,
            _ => return None,
        })
    }

    /// Whether the music comes from elsewhere (system audio, a microphone)
    /// rather than being played by the app, which knows it ahead.
    fn elsewhere(self) -> bool {
        matches!(self, Self::Live | Self::Mic)
    }

    /// Where the app says the music comes from (`Analysis::heard_by`).
    fn source(self) -> Source {
        match self {
            Self::Ahead | Self::Demo => Source::Demo,
            Self::File => Source::Player,
            Self::Live => Source::System,
            Self::Mic => Source::Mic,
        }
    }
}

/// How long the music is exactly silent, in seconds, where whatever plays it
/// is taken to have stopped (`Hear::Live`). While it goes on it hands over
/// the silences in its music as it does the rest, and those are shorter: the
/// longest inside 220 songs measured was of 1.4 s.
const STOPPED: f64 = 1.5;

/// How many times faster than it plays the app's survey hears a file
/// through beside it: about its pace on a slow computer (`survey.rs`).
pub const SURVEY_SPEED: f32 = 20.0;

/// Set the analyzer `a` up for a take heard as `hear`, with the interface
/// `ui` drawn, as the app sets it up when the music starts: of music from
/// elsewhere, where a song begins is told by ear; of music the app plays, it
/// says that a song begins (for `--hear ahead`, only to the readout). And,
/// if `unknowing` (`--unknowing`), nothing is sensed beyond the beat, the
/// notes and the form.
fn begin(hear: Hear, ui: &str, unknowing: bool, a: &mut Analysis) {
    a.sense.unknowing = unknowing;
    a.songs_by_ear(hear.elsewhere());
    let says = match hear {
        Hear::Ahead => ui == "ear",
        Hear::Demo | Hear::File => true,
        Hear::Live | Hear::Mic => false,
    };
    if says {
        a.expect_song();
    }
}

/// Frames of music (at `RATE`) played by the end of the first `frames`
/// frames of the picture at `fps`: each frame gets its share, so that the
/// music keeps time with the picture at any frame rate.
fn played_by(frames: usize, fps: f32) -> u64 {
    (frames as f64 * RATE as f64 / fps as f64).round() as u64
}

/// How far ahead the app knows the music it plays, in frames of it.
fn reach() -> u64 {
    (ahead::REACH * RATE as f64) as u64
}

/// Where whatever plays `music` (interleaved stereo at `RATE`) would have
/// stopped, in frames of it: each stretch that is exactly silent for
/// `STOPPED` seconds or more.
fn stops(music: &[f32]) -> Vec<Range<u64>> {
    let least = (STOPPED * RATE as f64) as u64;
    let (mut stops, mut from) = (Vec::new(), 0);
    for silence in music.as_chunks::<2>().0.split(|frame| *frame != [0.0; 2]) {
        let to = from + silence.len() as u64;
        if to - from >= least {
            stops.push(from..to);
        }
        // (The next begins after the frame that ended this one.)
        from = to + 1;
    }
    stops
}

/// What a take plays, frame by frame, and how the analyzer is told of it:
/// as the app tells it each frame (`app.rs`), the music heard, then what is
/// known of it ahead, then what is known of it from its survey. Every frame
/// is given its music, never in a sound device's larger pieces (those are
/// left to the tests). No GPU: the tests play it alone.
struct Listen<'a> {
    hear: Hear,
    silent: bool,
    fps: f32,
    tap: Tap,
    /// The demo track, played as it goes; unless the music is `track`: a
    /// sound file's samples, or the demo played as a file, interleaved
    /// stereo at `RATE`, with silence after its end.
    synth: DemoSynth,
    track: Option<&'a [f32]>,
    /// This frame's music, interleaved stereo.
    audio: Vec<f32>,
    /// What is known of the music ahead, and the frame of it past which
    /// nothing is, however near: a file's end (`Hear::File`).
    hits: Option<Vec<Hit>>,
    end: u64,
    /// Where whatever plays the music would have stopped, and nothing comes
    /// (`Hear::Live`).
    stops: Vec<Range<u64>>,
    /// What the file's survey has handed the picture by each frame
    /// (`Hear::File`).
    known: Option<&'a [Option<Known>]>,
    /// What is sensed of the music, taken from a trace instead of gathered
    /// (`--sense`).
    sensed: Option<&'a Sensed>,
    /// Frames of the picture so far, and of the music (at `RATE`, silence
    /// included).
    frames: usize,
    played: u64,
}

impl<'a> Listen<'a> {
    /// To play `frames` frames of the picture at `fps` (clamped as a shot
    /// clamps it): `track`, or the demo track (only voice `solo`, if given),
    /// heard as `hear` says, by `a`; `known` is what the file's survey has
    /// handed over by each frame.
    fn new(
        hear: Hear,
        silent: bool,
        solo: Option<usize>,
        fps: f32,
        frames: usize,
        track: Option<&'a [f32]>,
        known: Option<&'a [Option<Known>]>,
        a: &Analysis,
    ) -> Self {
        let tap = Tap::new();
        tap.set_rate(RATE);
        let mut synth = DemoSynth::new(RATE);
        if let Some(voice) = solo {
            synth.voices = std::array::from_fn(|i| i == voice);
        }
        // All the music of the take, and as far on as the app knows it ahead
        // (of a file, no further than its end): the sound file, with silence
        // after it, or a second synth playing the same.
        let end = match track {
            Some(track) if hear == Hear::File => (track.len() / 2) as u64,
            _ => u64::MAX,
        };
        let music = || {
            let len = (played_by(frames, fps) + reach()).min(end) as usize * 2;
            let mut music = vec![0.0f32; len];
            match track {
                Some(track) => {
                    let n = track.len().min(len);
                    music[..n].copy_from_slice(&track[..n]);
                }
                None => {
                    let mut twin = DemoSynth::new(RATE);
                    twin.voices = synth.voices;
                    twin.render(&mut music);
                }
            }
            music
        };
        // It is played here, so it is known ahead, as in the app: its score,
        // heard all at once. Not so of music from elsewhere, which stops
        // coming where its player would have stopped.
        let hits = (!silent && !hear.elsewhere()).then(|| ahead::score(&music(), RATE, a.sensitivity, a.reactivity));
        let stops = match hear {
            Hear::Live if !silent => stops(&music()),
            _ => Vec::new(),
        };
        Self {
            hear,
            silent,
            fps,
            tap,
            synth,
            track,
            audio: Vec::new(),
            hits,
            end,
            stops,
            known,
            sensed: None,
            frames: 0,
            played: 0,
        }
    }

    /// Play the next frame of the picture, `dt` seconds, and tell `a`.
    fn frame(&mut self, a: &mut Analysis, dt: f32) {
        let n = played_by(self.frames + 1, self.fps) - self.played;
        self.audio.resize(n as usize * 2, 0.0);
        if !self.silent {
            match self.track {
                Some(track) => {
                    let at = self.played as usize * 2;
                    for (k, s) in self.audio.iter_mut().enumerate() {
                        *s = track.get(at + k).copied().unwrap_or(0.0);
                    }
                }
                None => self.synth.render(&mut self.audio),
            }
            // (System audio stops coming with the first frame wholly past
            // where its player stopped; a microphone, and the music the app
            // plays, keep coming.)
            let (from, to) = (self.played, self.played + n);
            if !self.stops.iter().any(|stop| stop.start <= from && to <= stop.end) {
                self.tap.push_interleaved(&self.audio, 2);
            }
        }
        self.frames += 1;
        self.played += n;
        a.heard_by(if self.silent { Source::None } else { self.hear.source() });
        a.update((!self.silent).then_some(&self.tap), dt);
        if let Some(hits) = &self.hits {
            let now = self.tap.written();
            let to = (now + reach()).min(self.end).max(now);
            a.ahead = Some(Ahead::of(hits, 1, now, to, RATE));
        }
        // And what is known of it from its survey, which the app tells the
        // analyzer every frame (nothing, but of a file), and with which what
        // is sensed of the music is gathered.
        match self.hear {
            Hear::Ahead | Hear::Demo | Hear::Live | Hear::Mic => a.follow(None),
            Hear::File => {
                // (Handed over for the music played by this frame, which is
                // as far as the analyzer has heard: it is given all of it.)
                debug_assert!(self.silent || a.heard_to() == self.played);
                a.follow(self.known.and_then(|known| known[self.frames - 1]));
            }
        }
        if let Some(sensed) = self.sensed {
            a.sense = Sense {
                unknowing: a.sense.unknowing,
                ..sensed.at(self.played)
            };
        }
    }
}

/// What `--hear file` plays, and what its survey hands the picture by each
/// frame, kept for the other takes of a run, which play the same music for
/// as long: for each voice of the demo played alone (or none), the demo
/// track as a file (none for a sound file), and what is known by each frame.
#[derive(Default)]
struct Surveys(Vec<Surveyed>);

struct Surveyed {
    solo: Option<usize>,
    frames: usize,
    demo: Option<Vec<f32>>,
    known: Vec<Option<Known>>,
}

impl Surveys {
    /// `track`, or the demo track as a file (only voice `solo`, if given),
    /// played for `frames` frames at `fps`, with the survey `speed` times
    /// faster than it plays: worked out the first time it is asked for.
    fn of(&mut self, track: Option<&[f32]>, solo: Option<usize>, fps: f32, frames: usize, speed: f32) -> &Surveyed {
        // (A sound file is the same whichever voice of the demo is asked for.)
        let solo = solo.filter(|_| track.is_none());
        let at = match self.0.iter().position(|s| s.solo == solo && s.frames == frames) {
            Some(at) => at,
            None => {
                let demo = track.is_none().then(|| demo_file(solo, played_by(frames, fps)));
                let music = demo.as_deref().or(track).unwrap_or_default();
                let known = survey(music, speed, fps, frames);
                self.0.push(Surveyed {
                    solo,
                    frames,
                    demo,
                    known,
                });
                self.0.len() - 1
            }
        };
        &self.0[at]
    }
}

/// The demo track (only voice `solo`, if given) as a file: as few whole
/// passes of its sections as play at least `played` frames of music.
fn demo_file(solo: Option<usize>, played: u64) -> Vec<f32> {
    let passes = |n: f64| (n * DemoSynth::pass() * RATE as f64).round() as u64;
    let mut n = 1.0;
    while passes(n) < played {
        n += 1.0;
    }
    let mut synth = DemoSynth::new(RATE);
    if let Some(voice) = solo {
        synth.voices = std::array::from_fn(|i| i == voice);
    }
    let mut demo = vec![0.0f32; passes(n) as usize * 2];
    synth.render(&mut demo);
    demo
}

/// What a file's survey hands the picture by the end of each of `frames`
/// frames at `fps`, as the app's does as the file plays (`player.rs`): it
/// hears the file through `speed` times faster than it plays (all of it
/// before it plays, if that is infinite), handing over what it has found as
/// it goes, and what it finds in the whole of the file once at its end.
fn survey(music: &[f32], speed: f32, fps: f32, frames: usize) -> Vec<Option<Known>> {
    let mut surveyor = Surveyor::new();
    // (Written by the survey, and taken by the picture's copy.)
    let mut heard = Song::new(1);
    let mut song = Song::new(1);
    let len = (music.len() / 2) as u64;
    let mut fed = 0;
    (1..=frames)
        .map(|frame| {
            let played = played_by(frame, fps);
            let to = (played as f64 * speed as f64).min(len as f64) as u64;
            if to > fed {
                surveyor.hear(&music[fed as usize * 2..to as usize * 2], &mut heard);
                fed = to;
            }
            if fed == len && !heard.done {
                surveyor.finish(&mut heard);
            }
            song.take(&heard);
            song.at(played as f64 / RATE as f64)
        })
        .collect()
}

/// The drivers of a take's presets, as its frames use them besides drawing
/// them: the renderer's, or the tests' stand-in.
trait Drivers {
    /// Hear a frame that is not drawn (`Renderer::hear`).
    fn hear(&mut self, a: &Analysis, dt: f32);
    /// The shown preset's driver's numbers (`Driver::trace`).
    fn trace(&self) -> Vec<(&'static str, f32)>;
}

impl Drivers for Renderer {
    fn hear(&mut self, a: &Analysis, dt: f32) {
        Renderer::hear(self, a, dt);
    }

    fn trace(&self) -> Vec<(&'static str, f32)> {
        Renderer::trace(self)
    }
}

/// What a take does with each frame besides drawing it: plays its music to
/// the analyzer, lets the drivers hear it when it is not drawn and `warm`
/// asks for that (`--warm`), and writes down what was heard (`--trace`).
struct Frames<'a, W: Write> {
    listen: Listen<'a>,
    warm: bool,
    trace: Option<Trace<W>>,
}

impl<W: Write> Frames<'_, W> {
    /// A frame that is not drawn (one of those skipped before the capture):
    /// its music heard, by the drivers too if warm, and written down.
    fn unseen(&mut self, a: &mut Analysis, dt: f32, drivers: &mut impl Drivers) -> std::io::Result<()> {
        self.listen.frame(a, dt);
        if self.warm {
            drivers.hear(a, dt);
        }
        self.note(a, drivers)
    }

    /// A frame to be drawn: its music heard, before it is drawn.
    fn heard(&mut self, a: &mut Analysis, dt: f32) {
        self.listen.frame(a, dt);
    }

    /// A row of the trace, if one is due: of what was heard by this frame,
    /// and of what the drivers made of it.
    fn note(&mut self, a: &Analysis, drivers: &impl Drivers) -> std::io::Result<()> {
        match &mut self.trace {
            Some(trace) => trace.frame(self.listen.played, a, &drivers.trace()),
            None => Ok(()),
        }
    }
}

/// `--trace`: what the ear believes as a take plays, one row of
/// tab-separated values for every `every` seconds of the music, from its
/// start (the frames skipped before the capture included). Each row has the
/// music's time (`t`, the seconds of it played by the frame), the readout's
/// values (`Ear`, as `ear.tempo`), what is sensed beyond the beat, the notes
/// and the form (`Sense::trace_row`, as the shaders name it), and the numbers
/// of the preset's own driver, if it has one (as `refrain.dip`). No two
/// columns share a name, for `--sense` finds them by it.
struct Trace<W: Write> {
    out: W,
    /// Frames of music (at `RATE`) from one row to the next; 0 for a row
    /// every frame.
    every: u64,
    /// The last row's count of `every`.
    last: Option<u64>,
    /// The preset whose driver's numbers these are, and their names, once
    /// the names of the columns have been written.
    preset: &'static str,
    names: Option<Vec<&'static str>>,
}

impl<W: Write> Trace<W> {
    fn new(out: W, every: f32, preset: &'static str) -> Self {
        Self {
            out,
            every: (every.max(0.0) as f64 * RATE as f64).round() as u64,
            last: None,
            preset,
            names: None,
        }
    }

    /// The frame by which `played` frames of the music have been played:
    /// a row, if one is due, of `a` and of the `driver`'s numbers, which
    /// must have the names they had in the first row.
    fn frame(&mut self, played: u64, a: &Analysis, driver: &[(&'static str, f32)]) -> std::io::Result<()> {
        let due = played.checked_div(self.every).unwrap_or(played);
        if self.last == Some(due) {
            return Ok(());
        }
        self.last = Some(due);
        let ear = Ear::of(a);
        let names: Vec<&'static str> = driver.iter().map(|(name, _)| *name).collect();
        match &self.names {
            Some(before) if *before != names => {
                let error = format!("{}'s driver traced {names:?} after {before:?}", self.preset);
                return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, error));
            }
            Some(_) => {}
            None => {
                let mut columns = vec!["t".to_string()];
                ear_fields(&ear, |name, _| columns.push(format!("ear.{name}")));
                columns.push(Sense::trace_header());
                columns.extend(names.iter().map(|name| format!("{}.{name}", self.preset)));
                let columns = columns.join("\t");
                if let Some(name) = twice(columns.split('\t')) {
                    let error = format!("a trace would have two columns named {name}");
                    return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, error));
                }
                writeln!(self.out, "{columns}")?;
                self.names = Some(names);
            }
        }
        let mut row = vec![(played as f64 / RATE as f64).to_string()];
        ear_fields(&ear, |_, value| row.push(value));
        row.push(a.sense.trace_row());
        row.extend(driver.iter().map(|(_, v)| v.to_string()));
        writeln!(self.out, "{}", row.join("\t"))
    }

    fn finish(mut self) -> std::io::Result<W> {
        self.out.flush()?;
        Ok(self.out)
    }
}

/// The first of `names` that came before, if any did.
fn twice<'a>(mut names: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let mut before = std::collections::HashSet::new();
    names.find(|name| !before.insert(*name))
}

/// The readout's values (`Ear`), by name, as `--trace` writes them: every
/// number as it is, yes and no as 1 and 0, and empty where the ear has no
/// word. Keys and chords are a root (0 for C, up to 11) and whether minor;
/// the feel is 0 unsure, 1 no drums, 2 four on the floor, 3 a backbeat, 4
/// broken; `playing_*` are the mind's instruments (`mind::WHO`).
fn ear_fields(e: &Ear, mut put: impl FnMut(&str, String)) {
    let or_none = |v: Option<f32>| v.map_or(String::new(), |v| v.to_string());
    put("live", u8::from(e.live).to_string());
    put("song", e.song.to_string());
    put("song_for", e.song_for.to_string());
    put("through", or_none(e.through));
    put("ending", e.ending.to_string());
    put("same", or_none(e.same));
    put("next_lift", e.next[0].to_string());
    put("next_part", e.next[1].to_string());
    put("part", e.part.to_string());
    put("part_for", e.part_for.to_string());
    put("build", e.build.to_string());
    put("kind", e.kind.to_string());
    put("kind_sure", e.kind_sure.to_string());
    put("tempo", e.tempo.to_string());
    put("meter", e.meter.to_string());
    put("beat", e.beat.to_string());
    put("lock", e.lock.to_string());
    put("key", e.key.root.to_string());
    put("key_minor", u8::from(e.key.minor).to_string());
    put("key_sure", e.key_sure.to_string());
    put("chord", e.chord.root.to_string());
    put("chord_minor", u8::from(e.chord.minor).to_string());
    put("feel", (e.feel as u8).to_string());
    put("energy", e.energy.to_string());
    for (who, sure) in WHO.iter().zip(e.playing) {
        put(&format!("playing_{}", who.to_lowercase()), sure.to_string());
    }
    put("singing", e.singing.to_string());
}

/// Where `--trace` writes the take `label` of a run of several: before the
/// path's extension, so `ear.tsv` becomes `ear.groove.tsv`.
fn trace_path(path: &str, label: Option<&str>) -> String {
    let Some(label) = label else {
        return path.to_string();
    };
    let file = std::path::Path::new(path);
    match file.extension().and_then(|e| e.to_str()) {
        Some(ext) => file.with_extension(format!("{label}.{ext}")),
        None => file.with_extension(label),
    }
    .to_string_lossy()
    .into_owned()
}

/// What the values that are sensed can be, from the least to the most, but
/// for those that go from 0 to 1 (how sure, how much, how far): as the ear
/// gives them (sense.rs, and `shaders/preset_header.wgsl` for what each is),
/// and with them the time of a row.
const RANGES: [(&str, f32, f32); 29] = [
    ("t", 0.0, f32::INFINITY),
    // Rising or falling.
    ("uArcTrend", -1.0, 1.0),
    ("uTuneSlope", -1.0, 1.0),
    // Seconds since, or to come: no more than ten.
    ("uLiftIn", 0.0, AGE_CAP),
    ("uEndIn", 0.0, AGE_CAP),
    ("uPhrase.line_in", 0.0, AGE_CAP),
    ("uHomeAge", 0.0, AGE_CAP),
    ("uKeyAge", 0.0, AGE_CAP),
    ("uLeapAge", 0.0, AGE_CAP),
    ("uLeadNoteAge", 0.0, AGE_CAP),
    ("fall_in", 0.0, AGE_CAP),
    // The bar of eight, up to 8 and never there.
    ("uPhrase.bar", 0.0, 8.0f32.next_down()),
    ("uKind", 0.0, (KINDS - 1) as f32),
    ("uPartFor", 0.0, 600.0),
    ("uPhrases", 0.0, f32::INFINITY),
    // The key before, as `Sense::key_before` unpacks it; and the step.
    ("uKeyWas", -1.0, 23.0),
    ("uKeyStep", -5.0, 6.0),
    ("uLeadPitch", 0.0, 127.0),
    // For drivers and the readout only.
    ("peaks", 0.0, f32::INFINITY),
    ("song_length", 0.0, f32::INFINITY),
    ("home_n", 0.0, f32::INFINITY),
    ("chords_per_bar", 0.0, f32::INFINITY),
    ("key_drift", f32::NEG_INFINITY, f32::INFINITY),
    ("song_for", 0.0, f32::INFINITY),
    ("came_in", 0.0, f32::INFINITY),
    ("part_no", 0.0, f32::INFINITY),
    ("floor_db", f32::NEG_INFINITY, f32::INFINITY),
    ("over_db", f32::NEG_INFINITY, f32::INFINITY),
    ("delay_s", 0.0, f32::INFINITY),
];

/// What the value `name` can be, from the least to the most (`RANGES`).
fn range(name: &str) -> (f32, f32) {
    let given = RANGES.iter().find(|(of, ..)| *of == name);
    given.map_or((0.0, 1.0), |&(_, least, most)| (least, most))
}

/// What `--sense` takes from a trace written before (`--trace`), or from a
/// table made up like one.
pub struct Sensed {
    /// What was sensed of the music in each row, by the music's time then.
    rows: Vec<(u64, Sense)>,
    /// The values it has a column for, where it has not one for each: the
    /// rest stay unknown.
    only: Option<Vec<String>>,
}

impl Sensed {
    /// The rows of the trace `text`, by the names of its columns: its time
    /// (`t`, in seconds, each row's no earlier than the one before), and
    /// what was sensed (`Sense::trace_header`). The readout's columns and a
    /// driver's are passed over; any other name is refused, for what was
    /// meant by it would stay unknown. So is a number the ear would never
    /// give (`RANGES`), which no preset is made for.
    fn read(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        let names: Vec<&str> = lines.next().unwrap_or_default().split('\t').collect();
        if let Some(name) = twice(names.iter().copied()) {
            return Err(format!("two columns are named {name}"));
        }
        let column = |name: &str| names.iter().position(|n| *n == name);
        let t = column("t").ok_or("no column t, for the music's time")?;
        let header = Sense::trace_header();
        let sensed: Vec<&str> = header.split('\t').collect();
        // (Those say whose they are, as `ear.tempo` and `refrain.dip` do.)
        let passed = |name: &str| {
            let whose = name.split_once('.').map(|(whose, _)| whose);
            whose.is_some_and(|whose| whose == "ear" || PRESETS.iter().any(|p| p.id == whose))
        };
        if let Some(name) = names.iter().find(|n| **n != "t" && !sensed.contains(n) && !passed(n)) {
            return Err(format!("nothing that is sensed is named {name}"));
        }
        let columns: Vec<Option<usize>> = sensed.iter().map(|name| column(name)).collect();
        let given: Vec<String> = columns.iter().flatten().map(|&k| names[k].to_string()).collect();
        if given.is_empty() {
            return Err("no column of what is sensed".into());
        }
        let unknown = Sense::UNKNOWN.trace_row();
        let unknown: Vec<&str> = unknown.split('\t').collect();
        let mut rows: Vec<(u64, Sense)> = Vec::new();
        for (n, line) in lines.enumerate() {
            let values: Vec<&str> = line.split('\t').collect();
            for (name, value) in names.iter().zip(&values).filter(|(name, _)| !passed(name)) {
                let (least, most) = range(name);
                let fits = |x: f32| x.is_finite() && least <= x && x <= most;
                if *name == "knows" {
                    if bits(value).is_none() {
                        return Err(format!("row {}: knows is {value}, not bits, as 0x880", n + 2));
                    }
                } else if !value.parse().is_ok_and(fits) {
                    let meant = format!("not a number from {least} to {most}");
                    return Err(format!("row {}: {name} is {value}, {meant}", n + 2));
                }
            }
            let fields: Option<Vec<&str>> = (columns.iter().zip(&unknown))
                .map(|(column, unknown)| match column {
                    Some(k) => values.get(*k).copied(),
                    None => Some(*unknown),
                })
                .collect();
            let seconds = values.get(t).and_then(|v| v.parse::<f64>().ok());
            let (Some(seconds), Some(sense)) = (seconds, fields.as_deref().and_then(sense_of)) else {
                return Err(format!("row {}: not a row of what was sensed", n + 2));
            };
            let at = (seconds * RATE as f64).round() as u64;
            if rows.last().is_some_and(|(before, _)| at < *before) {
                return Err(format!("row {}: earlier than the row before", n + 2));
            }
            rows.push((at, sense));
        }
        if rows.is_empty() {
            return Err("no rows".into());
        }
        let only = (given.len() < columns.len()).then_some(given);
        Ok(Self { rows, only })
    }

    /// Where its rows end, in frames of the music, if a take that has
    /// played `played` goes on past that: past when another row would have
    /// been due, going by the last two.
    fn ended(&self, played: u64) -> Option<u64> {
        let mut back = self.rows.iter().rev().map(|(at, _)| *at);
        let last = back.next()?;
        let before = back.next().unwrap_or(last);
        (played > last + (last - before)).then_some(last)
    }

    /// What was sensed when `played` frames of the music had played: the
    /// last row's at or before then; nothing before the first.
    fn at(&self, played: u64) -> Sense {
        let rows = self.rows.partition_point(|(at, _)| *at <= played);
        rows.checked_sub(1).map_or(Sense::UNKNOWN, |row| self.rows[row].1)
    }
}

/// What a trace writes as `knows`: bits in hexadecimal, as `0x880`.
fn bits(value: &str) -> Option<u64> {
    u64::from_str_radix(value.strip_prefix("0x")?, 16).ok()
}

/// What was sensed, from the values of a row of a trace in the order
/// `Sense::trace_row` writes them; `None` if they are not such values.
fn sense_of(v: &[&str]) -> Option<Sense> {
    let f = |i: usize| v.get(i)?.parse::<f32>().ok();
    let four = |i: usize| Some([f(i)?, f(i + 1)?, f(i + 2)?, f(i + 3)?]);
    let whole = |i: usize| v.get(i)?.parse::<u64>().ok();
    Some(Sense {
        song_zw: [f(0)?, f(1)?],
        hear: four(2)?,
        grid: four(6)?,
        arc: four(10)?,
        ahead: four(14)?,
        moment: four(18)?,
        phrase: four(22)?,
        part: four(26)?,
        pull: four(30)?,
        key_change: four(34)?,
        roles: four(38)?,
        lead: four(42)?,
        tune: four(46)?,
        fall: [f(50)?, f(51)?],
        peaks: whole(52)?.try_into().ok()?,
        song_length: f(53)?,
        home_n: whole(54)?.try_into().ok()?,
        chord_belief: f(55)?,
        chords_per_bar: f(56)?,
        key_drift: f(57)?,
        song_for: f(58)?,
        came_in: whole(59)?.try_into().ok()?,
        part_no: whole(60)?.try_into().ok()?,
        floor_db: f(61)?,
        over_db: f(62)?,
        delay_s: f(63)?,
        clipping: f(64)?,
        level_odds: four(65)?,
        knows: bits(v.get(69)?)?,
        unknowing: match *v.get(70)? {
            "0" => false,
            "1" => true,
            _ => return None,
        },
    })
}

/// What a run's takes share: what `--hear file` plays and its survey hands
/// over, and what `--sense` takes from a trace.
#[derive(Default)]
struct Shared {
    surveys: Surveys,
    sensed: Option<Sensed>,
}

/// What the take that is the `index`th of a run of several is named by in
/// the name of its trace's file (`trace_path`): its palette, voice or
/// preset. None where a run has one take.
fn take_label(sheet: Option<Sheet>, index: usize) -> Option<&'static str> {
    match sheet? {
        Sheet::Palettes => Some(palette::PALETTES[index].id),
        Sheet::Sets => Some(SETS[index]),
        Sheet::Voices => Some(VOICES[index]),
        Sheet::Presets => Some(PRESETS[index].id),
        Sheet::Times { .. } => None,
    }
}

/// The result of playing the demo track through one preset and palette.
struct Take {
    /// The captured frames, as tightly packed RGBA.
    frames: Vec<Vec<u8>>,
    /// Milliseconds of GPU time per frame, and how many frames that is the
    /// average of. `None` when too few were rendered to say.
    timing: Option<(f32, usize)>,
    /// With `--motion`: how much the picture changed from each frame to the
    /// next, as mean absolute difference on a 0-255 scale.
    motion: Vec<f32>,
    /// Frames of the music it played (at `RATE`), the skipped ones too.
    played: u64,
    summary: String,
}

/// Mean absolute difference between two frames of tightly packed RGBA.
fn difference(a: &[u8], b: &[u8]) -> f32 {
    let sum: u64 = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y) as u64).sum();
    sum as f32 / a.len().max(1) as f32
}

/// Render the demo track and capture `shots` frames, `every` frames apart.
/// `body`, if given, replaces the preset's built-in shader, and `track` the
/// demo track: a sound file's samples, interleaved stereo at `RATE`. What a
/// file is heard to be is kept in `shared` for the run's other takes, with
/// what `--sense` takes from a trace; and with `--trace`, a run of several
/// takes names each one's by its `label`.
fn take(
    gpu: &Gpu,
    o: &Opts,
    preset: usize,
    pal: usize,
    body: Option<&str>,
    track: Option<&[f32]>,
    solo: Option<usize>,
    shots: usize,
    every: usize,
    shared: &mut Shared,
    label: Option<&str>,
) -> Result<Take, String> {
    let Shared { surveys, sensed } = shared;
    let (w, h) = o.size;
    let mut stage = Stage::new(gpu, Kit::begin(), FRAME_FORMAT, (w, h), preset, pal);
    stage.analysis.reactivity = o.reactivity.unwrap_or(Settings::default().reactivity);
    let extend = o.extend.unwrap_or(Settings::default().extend);
    stage.renderer.colors.set_reach(extend);
    stage.renderer.colors.shuffle(o.set);
    // The panels opened at a place of their own, whatever else is drawn.
    let placed = |panel: Panel| o.places.iter().any(|(p, _)| *p == panel);
    let ui = if placed(Panel::Ear) { "ear" } else { &o.ui };
    begin(o.hear, ui, o.unknowing, &mut stage.analysis);
    if let Some(body) = body {
        stage.renderer.load_preset(gpu, preset, body)?;
    }
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shot"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FRAME_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target_view = target.create_view(&Default::default());

    // Which interface state to pose.
    let state = o.ui.as_str();
    let with_ui = state != "none" || !o.places.is_empty();
    let silent = o.silent || state == "hero";
    let source = match state {
        "hero" => Source::None,
        "player" | "queue" | "palette" | "settings" | "genres" | "help" | "drop" => Source::Player,
        "system" => Source::System,
        _ => Source::Demo,
    };
    let tracks = if source == Source::Player {
        mock_tracks()
    } else {
        Vec::new()
    };
    let mut places = Places::default();
    for &(panel, (x, y)) in &o.places {
        let window = (w as f32 / o.scale, h as f32 / o.scale);
        let size = (0.0, 0.0);
        places.set(panel, Some(Place { x, y, size, window }));
        stage.view.panels.raise(panel);
    }
    let settings = Settings {
        extend,
        show_fps: state == "settings",
        show_key: state == "key" || state == "ear" || placed(Panel::Key),
        show_ear: state == "ear" || placed(Panel::Ear),
        places,
        ..Default::default()
    };
    stage.view.pin = true;
    // (The queue is not drawn without the controls.)
    stage.view.hidden = state == "none" && !placed(Panel::Queue);
    stage.view.queue_open = state == "queue" || placed(Panel::Queue);
    stage.view.about_open = state == "about" || placed(Panel::About);
    stage.view.popover = match state {
        "palette" => Popover::Palette,
        "settings" => Popover::Settings,
        "genres" => Popover::Genre,
        _ if state == "help" || placed(Panel::Help) => Popover::Help,
        _ => Popover::None,
    };
    if !o.toast.is_empty() {
        stage.view.toast(o.toast.clone());
    }

    // The frame rate being simulated: how much music and time each frame gets.
    let fps = o.fps.clamp(1.0, 1000.0);
    let dt = 1.0 / fps;
    let skip = (o.skip * fps) as usize;
    // The first frame captured, and the last.
    let first = skip + (o.seconds * fps).max(1.0) as usize - 1;
    let last = first + (shots - 1) * every;
    // A file is heard through by the survey as it plays: the sound file, or
    // the demo track as one.
    let surveyed = (o.hear == Hear::File && !silent).then(|| surveys.of(track, solo, fps, last + 1, o.survey_speed));
    let track = surveyed.and_then(|s| s.demo.as_deref()).or(track);
    let known = surveyed.map(|s| &s.known[..]);
    let mut listen = Listen::new(o.hear, silent, solo, fps, last + 1, track, known, &stage.analysis);
    listen.sensed = sensed.as_ref();
    let path = o
        .trace
        .as_deref()
        .map(|path| trace_path(path, label))
        .unwrap_or_default();
    let failed = |e: std::io::Error| format!("{path}: {e}");
    let trace = match &o.trace {
        Some(_) => {
            let file = std::fs::File::create(&path).map_err(failed)?;
            let out = std::io::BufWriter::new(file);
            Some(Trace::new(out, o.trace_every, PRESETS[preset].id))
        }
        None => None,
    };
    let mut each = Frames {
        listen,
        warm: o.warm,
        trace,
    };
    // Time the frames leading up to the first capture, less a few to let
    // the driver finish compiling the pipelines.
    let warm = skip + ((first - skip) / 8).min(10);
    let wait = || gpu.device.poll(wgpu::PollType::wait_indefinitely()).map(|_| ());
    let mut started = None;
    let mut timing = None;
    let input = Input {
        mouse: o.mouse.unwrap_or((-1.0, -1.0)),
        inside: o.mouse.is_some(),
        ..Default::default()
    };

    let mut frames = Vec::with_capacity(shots);
    let mut motion = Vec::new();
    let mut before: Option<Vec<u8>> = None;
    for i in 0..=last {
        if i < skip {
            // (Not drawn: heard by the drivers only if asked.)
            each.unseen(&mut stage.analysis, dt, &mut stage.renderer)
                .map_err(failed)?;
            continue;
        }
        each.heard(&mut stage.analysis, dt);
        if i == warm && first - warm >= 8 && !o.motion {
            wait().map_err(|e| e.to_string())?;
            started = Some(std::time::Instant::now());
        }
        if with_ui {
            // Popovers set from the command line should not be dismissed.
            stage.ui.begin((w, h), o.scale, dt, input);
            let (title, subtitle) = match source {
                Source::Player => ("Butterscotch Skyline", "The Confectioners"),
                Source::Demo => ("Demo track", "Generative synth · 124 BPM"),
                Source::System => ("System audio", "Speakers (Realtek Audio)"),
                _ => ("Nothing playing", "Open a file or pick a source"),
            };
            let version_note = format!("Version {}", env!("CARGO_PKG_VERSION"));
            let colors = stage.renderer.colors.string(COLORS_SHOWN);
            let model = Model {
                source,
                playing: source != Source::None,
                position: 83.0,
                duration: if source == Source::Player { 214.0 } else { 0.0 },
                title,
                subtitle,
                has_art: false,
                tracks: &tracks,
                current: (source == Source::Player).then_some(0),
                preset,
                palette: pal,
                colors: &colors,
                settings: &settings,
                fullscreen: false,
                fps: 60.0,
                display_hz: Some(60),
                spectrum: &stage.analysis.tex[..BINS],
                beat: stage.analysis.beat.pulse,
                voices: {
                    let a = &stage.analysis;
                    [
                        a.onsets[0].pulse,
                        a.onsets[1].pulse,
                        a.onsets[2].pulse,
                        a.bassline,
                        a.melody,
                    ]
                },
                ear: Ear::of(&stage.analysis),
                dropping: state == "drop",
                // As a release build shows them.
                updates: true,
                version_note: &version_note,
                update_check: UpdateCheck::Ready,
                support: if o.oldest { Support::oldest() } else { Support::detect() },
                // The system's volume is not asked for a picture: it stands
                // where the saved one does.
                volume: Loudness {
                    level: settings.volume,
                    muted: settings.muted,
                    system: matches!(source, Source::System | Source::Mic),
                    locked: None,
                },
            };
            stage.view.build(&mut stage.ui, &model);
        }
        stage.render(gpu, &target_view, (w, h), dt, with_ui);
        if i == first
            && let Some(started) = started
        {
            wait().map_err(|e| e.to_string())?;
            let frames = first - warm;
            timing = Some((started.elapsed().as_secs_f32() * 1000.0 / frames as f32, frames));
        }
        if o.motion && i >= warm && i <= first {
            // Reading every frame back is slow, which is why this is opt-in.
            let now = gpu.read_texture(&target)?;
            if let Some(before) = &before {
                motion.push(difference(before, &now));
            }
            before = Some(now);
        }
        if i >= first && (i - first).is_multiple_of(every) {
            frames.push(gpu.read_texture(&target)?);
        } else {
            let _ = gpu.device.poll(wgpu::PollType::Poll);
        }
        each.note(&stage.analysis, &stage.renderer).map_err(failed)?;
    }
    let played = each.listen.played;
    if let Some(trace) = each.trace {
        trace.finish().map_err(failed)?;
    }

    let a = &stage.analysis;
    let [kick, snare, hat] = &a.onsets;
    let summary = format!(
        "bass {:.2} mid {:.2} treb {:.2} level {:.2} beats {} quads {}\n  \
         voices: kick {} snare {} hats {} notes {}, bass line {:.2}, tune {:.2} at pitch {:.2}\n  \
         centroid {:.2}, energy {:.2}, harmony {:.2}, tonal {:.2}",
        a.bass,
        a.mid,
        a.treb,
        a.level,
        a.beat.count,
        stage.ui.quads.len(),
        kick.count,
        snare.count,
        hat.count,
        a.note.count,
        a.bassline,
        a.melody,
        a.pitch,
        a.centroid,
        a.energy,
        a.harmony,
        a.tonal,
    );
    Ok(Take {
        frames,
        timing,
        motion,
        played,
        summary,
    })
}

/// Save tightly packed RGBA as a PNG, or as a JPEG if the name says so.
fn save(path: &str, rgba: &[u8], w: u32, h: u32) -> Result<(), String> {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        let rgb: Vec<u8> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|px| [px[0], px[1], px[2]])
            .collect();
        let file = std::fs::File::create(path).map_err(|e| format!("{path}: {e}"))?;
        let mut out = std::io::BufWriter::new(file);
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90)
            .encode(&rgb, w, h, image::ExtendedColorType::Rgb8)
            .map_err(|e| format!("{path}: {e}"))
    } else {
        image::save_buffer(path, rgba, w, h, image::ExtendedColorType::Rgba8).map_err(|e| format!("{path}: {e}"))
    }
}

pub fn run(o: &Opts, path: &str) -> Result<(), String> {
    let gpu = Gpu::headless()?;
    let (w, h) = o.size;
    let mut preset = presets::index_of(&o.preset);
    let pal = palette::index_of(&o.palette);

    // A preset file stands in for the built-in preset it is named after, or
    // failing that for the one chosen with --preset.
    let body = match &o.preset_file {
        Some(file) => {
            let named = std::path::Path::new(file).file_stem().and_then(|s| s.to_str());
            if o.preset_arg.is_none()
                && let Some(i) = PRESETS.iter().position(|p| Some(p.id) == named)
            {
                preset = i;
            }
            Some(std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?)
        }
        None => None,
    };
    let body = body.as_deref();
    let track = match &o.track {
        Some(file) => {
            Some(crate::audio::player::decode(std::path::Path::new(file), RATE).map_err(|e| format!("{file}: {e}"))?)
        }
        None => None,
    };
    let track = track.as_deref();

    // Each cell of the sheet: its frame, from one take or from several.
    let every = ((o.every * o.fps).round() as usize).max(1);
    let solo = o.solo;
    let mut shared = Shared::default();
    if let Some(path) = &o.sense {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        shared.sensed = Some(Sensed::read(&text).map_err(|e| format!("{path}: {e}"))?);
    }
    let s = &mut shared;
    // Down each column of a voices sheet: four moments across a beat.
    const VOICE_ROWS: u32 = 4;
    let (cols, takes) = match o.sheet {
        None => (
            1,
            vec![take(
                &gpu,
                o,
                preset,
                pal,
                body,
                track,
                solo,
                1,
                1,
                s,
                take_label(o.sheet, 0),
            )?],
        ),
        Some(Sheet::Times { cols, rows }) => (
            cols,
            vec![take(
                &gpu,
                o,
                preset,
                pal,
                body,
                track,
                solo,
                (cols * rows).max(1) as usize,
                every,
                s,
                take_label(o.sheet, 0),
            )?],
        ),
        Some(Sheet::Palettes) => (
            4,
            (0..palette::PALETTES.len())
                .map(|pal| {
                    let label = take_label(o.sheet, pal);
                    take(&gpu, o, preset, pal, body, track, solo, 1, 1, s, label)
                })
                .collect::<Result<_, _>>()?,
        ),
        Some(Sheet::Sets) => (
            4,
            (0..SETS.len())
                .map(|i| {
                    let o = Opts {
                        set: i as u64 + 1,
                        ..o.clone()
                    };
                    let label = take_label(o.sheet, i);
                    take(&gpu, &o, preset, pal, body, track, solo, 1, 1, s, label)
                })
                .collect::<Result<_, _>>()?,
        ),
        Some(Sheet::Voices) => (
            VOICES.len() as u32,
            (0..VOICES.len())
                .map(|voice| {
                    take(
                        &gpu,
                        o,
                        preset,
                        pal,
                        body,
                        track,
                        Some(voice),
                        VOICE_ROWS as usize,
                        every,
                        s,
                        take_label(o.sheet, voice),
                    )
                })
                .collect::<Result<_, _>>()?,
        ),
        Some(Sheet::Presets) => (
            // The chosen preset's genre, up to five to a row.
            presets::in_genre(PRESETS[preset].genre).count().min(5) as u32,
            presets::in_genre(PRESETS[preset].genre)
                .map(|i| {
                    let pal = match o.palette_arg {
                        Some(_) => pal,
                        None => palette::index_of(PRESETS[i].showcase),
                    };
                    let body = body.filter(|_| i == preset);
                    take(&gpu, o, i, pal, body, track, solo, 1, 1, s, take_label(o.sheet, i))
                })
                .collect::<Result<_, _>>()?,
        ),
    };

    let cells: Vec<&Vec<u8>> = takes.iter().flat_map(|t| &t.frames).collect();
    if o.sheet.is_none() {
        save(path, cells[0], w, h)?;
    } else {
        let cols = cols.max(1);
        let rows = (cells.len() as u32).div_ceil(cols);
        let (sw, sh) = (cols * (w + GUTTER) + GUTTER, rows * (h + GUTTER) + GUTTER);
        let mut sheet: Vec<u8> = [16, 12, 22, 255].repeat((sw * sh) as usize);
        // A voices sheet runs down its columns; the others along their rows.
        let down = o.sheet == Some(Sheet::Voices);
        for (i, cell) in cells.iter().enumerate() {
            let i = i as u32;
            let (col, row) = if down {
                (i / rows, i % rows)
            } else {
                (i % cols, i / cols)
            };
            let x0 = GUTTER + col * (w + GUTTER);
            let y0 = GUTTER + row * (h + GUTTER);
            for (y, row) in cell.chunks_exact((w * 4) as usize).enumerate() {
                let at = (((y0 + y as u32) * sw + x0) * 4) as usize;
                sheet[at..at + row.len()].copy_from_slice(row);
            }
        }
        save(path, &sheet, sw, sh)?;
    }

    println!("{path}: {}", takes.last().map_or("", |t| t.summary.as_str()));
    // With several takes, the slowest is the one worth knowing about.
    let slowest = takes.iter().filter_map(|t| t.timing).max_by(|a, b| a.0.total_cmp(&b.0));
    match slowest {
        Some((ms, frames)) => println!("  {ms:.2} ms/frame at {w}x{h} (GPU time, mean of {frames} frames)"),
        None if o.motion => {}
        None => println!("  too few frames to time: raise --seconds"),
    }
    if let Some(sensed) = &shared.sensed {
        if let Some(only) = &sensed.only {
            println!("  sensed only {}; the rest unknown", only.join(", "));
        }
        // (All of a run's takes play as long.)
        let played = takes.last().map_or(0, |t| t.played);
        if let Some(last) = sensed.ended(played) {
            let seconds = |frames: u64| frames as f64 / RATE as f64;
            println!(
                "  warning: what was sensed ends at {:.2} s, and the music at {:.2} s: its last row was held till then",
                seconds(last),
                seconds(played)
            );
        }
    }
    // How restless the picture is: its typical frame-to-frame change, and
    // how far the biggest jumps (the hits) stand above that.
    let mut motion: Vec<f32> = takes.iter().flat_map(|t| t.motion.iter().copied()).collect();
    if !motion.is_empty() {
        motion.sort_by(f32::total_cmp);
        let at = |q: f32| motion[((motion.len() - 1) as f32 * q) as usize];
        println!(
            "  motion per frame (0-255): median {:.2}, 95th percentile {:.2}, peak {:.2}",
            at(0.5),
            at(0.95),
            at(1.0)
        );
    }
    Ok(())
}

/// Save both logos at the sizes they are used, on dark and light backgrounds:
/// the label, the B as in the top bar (at 1x, 1.5x and 2x), and the app icon,
/// bare and on the macOS tile. CPU only: handy for reviewing the logo or
/// exporting it.
pub fn logo_sheet(path: &str) -> Result<(), String> {
    use crate::ui::logo::{self, Logo};
    let (w, h) = (1500u32, 1080u32);
    let mut img = vec![0u8; (w * h * 4) as usize];
    for (i, px) in img.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        // Dark like the app on the left, paper on the right of the bottom rows.
        let (x, y) = (i as u32 % w, i as u32 / w);
        let light = y > 400 && x > 900;
        px.copy_from_slice(if light {
            &[244, 241, 234, 255]
        } else {
            &[16, 12, 22, 255]
        });
    }
    let mut place = |src: &[u8], x: u32, y: u32, lw: u32, lh: u32| {
        for sy in 0..lh.min(h.saturating_sub(y)) {
            for sx in 0..lw.min(w.saturating_sub(x)) {
                let s = &src[((sy * lw + sx) * 4) as usize..][..4];
                let d = &mut img[(((y + sy) * w + x + sx) * 4) as usize..][..4];
                let a = s[3] as f32 / 255.0;
                for c in 0..3 {
                    d[c] = (s[c] as f32 * a + d[c] as f32 * (1.0 - a) + 0.5) as u8;
                }
            }
        }
    };
    let tall = |logo: Logo, lh: u32| {
        let lw = (lh as f32 * logo::aspect(logo)).round() as u32;
        (logo::rasterize(logo, lw, lh), lw, lh)
    };

    let (src, lw, lh) = tall(Logo::Full, 300);
    place(&src, (w - lw) / 2, 50, lw, lh);
    let mut x = 40;
    for lh in [100, 75, 50] {
        let (src, lw, lh) = tall(Logo::Mark, lh);
        place(&src, x, 430 + (120 - lh) / 2, lw, lh);
        x += lw + 28;
    }
    let (src, lw, lh) = tall(Logo::Mark, 100);
    place(&src, 940, 440, lw, lh);
    // The app icon, bare and then on the tile: at the sizes the systems ask
    // for on the dark ground, and three of them again on the paper.
    for (tile, top, row, sizes) in [
        (false, 590, 256, &[256, 128, 64, 48, 32, 16][..]),
        (true, 880, 160, &[160, 128, 64, 32, 16][..]),
    ] {
        let mut x = 40;
        for &size in sizes {
            place(&logo::icon(size, tile), x, top + (row - size) / 2, size, size);
            x += size + 28;
        }
        let mut x = 960;
        for size in [row.min(200), 64, 32] {
            place(&logo::icon(size, tile), x, top + (row - size) / 2, size, size);
            x += size + 36;
        }
    }
    image::save_buffer(path, &img, w, h, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The drivers as the tests stand in for them: they count the frames
    /// they heard undrawn, and the frames drawn, as they are told of them.
    #[derive(Default)]
    struct Counted {
        unseen: u32,
        drawn: u32,
        /// Whether to name a column differently after the first frame.
        fickle: bool,
    }

    impl Drivers for Counted {
        fn hear(&mut self, _: &Analysis, _: f32) {
            self.unseen += 1;
        }

        fn trace(&self) -> Vec<(&'static str, f32)> {
            let drawn = if self.fickle && self.unseen + self.drawn > 1 {
                "later"
            } else {
                "drawn"
            };
            vec![("unseen", self.unseen as f32), (drawn, self.drawn as f32)]
        }
    }

    /// `frames` frames at `fps` of `track` (or the demo track; or the demo
    /// played as a file, for `Hear::File`), heard as `hear` says by an
    /// analyzer set up as a take's is; `each` sees it after every frame, with
    /// the seconds of music played.
    fn play(
        hear: Hear,
        fps: f32,
        frames: usize,
        track: Option<&[f32]>,
        surveys: &mut Surveys,
        mut each: impl FnMut(f64, &Analysis, &Listen),
    ) {
        let mut a = Analysis::new().mindful();
        a.reactivity = Settings::default().reactivity;
        begin(hear, "none", false, &mut a);
        let surveyed = (hear == Hear::File).then(|| surveys.of(track, None, fps, frames, SURVEY_SPEED));
        let track = surveyed.and_then(|s| s.demo.as_deref()).or(track);
        let known = surveyed.map(|s| &s.known[..]);
        let mut listen = Listen::new(hear, false, None, fps, frames, track, known, &a);
        for _ in 0..frames {
            listen.frame(&mut a, 1.0 / fps);
            each(listen.played as f64 / RATE as f64, &a, &listen);
        }
    }

    #[test]
    fn each_hearing_is_told_what_the_app_is_told() {
        // Four seconds of the demo as a sound file, its drums playing, in a
        // take of five.
        let from = RATE as usize * 2 * 16;
        let mut demo = vec![0.0f32; from + RATE as usize * 2 * 4];
        DemoSynth::new(RATE).render(&mut demo);
        let music = &demo[from..];
        let (end, three) = (4 * RATE as u64, 3 * RATE as u64);
        // Where it comes from, whether its songs are told by ear, and
        // whether one is said to begin with it.
        for (hear, source, by_ear, said) in [
            (Hear::Ahead, Source::Demo, false, false),
            (Hear::Demo, Source::Demo, false, true),
            (Hear::File, Source::Player, false, true),
            (Hear::Live, Source::System, true, false),
            (Hear::Mic, Source::Mic, true, false),
        ] {
            let mut a = Analysis::new().mindful();
            begin(hear, "none", false, &mut a);
            assert_eq!(a.grid.expects(), said, "{hear:?}");
            let (mut told, mut coming) = (None, 0);
            play(
                hear,
                60.0,
                5 * 60,
                Some(music),
                &mut Surveys::default(),
                |t, a, listen| {
                    assert_eq!(a.said(), (source, by_ear), "{hear:?}");
                    // How far the music is known ahead: not at all from
                    // elsewhere, three seconds played here, and of a file no
                    // further than its end.
                    let now = listen.played;
                    let to = match hear {
                        Hear::Live | Hear::Mic => None,
                        Hear::Ahead | Hear::Demo => Some(now + three),
                        Hear::File => Some((now + three).min(end).max(now)),
                    };
                    let known = a.ahead.as_ref();
                    assert_eq!(
                        known.map(|s| (s.now, s.reach)),
                        to.map(|to| (now, to)),
                        "{hear:?} at {t:.3} s"
                    );
                    if t < 1.0 {
                        coming += known.map_or(0, |s| s.hits.iter().filter(|hit| hit.at > now).count());
                    }
                    if a.form.songs > 0.0 {
                        told.get_or_insert(t);
                    }
                },
            );
            assert_eq!(coming > 0, !by_ear, "{hear:?}: {coming} hits known ahead");
            // A song said to begin is told with its first sound, one told by
            // ear a second or two in, and no other is.
            let when = told.map(|t| if t < 0.5 { "at once" } else { "by ear" });
            let meant = (said || by_ear).then_some(if said { "at once" } else { "by ear" });
            assert_eq!(when, meant, "{hear:?}: {told:?}");
        }
        // (With the readout drawn, shots have always said that one begins.)
        let mut a = Analysis::new().mindful();
        begin(Hear::Ahead, "ear", false, &mut a);
        assert!(a.grid.expects());
    }

    #[test]
    fn a_file_is_known_as_far_as_its_survey_has_heard() {
        // The demo's beat: 124 a minute, from its first moment, where the
        // intro's arpeggio and pad play without drums for four bars.
        let beat = 60.0 / 124.0;
        let fps = 60.0;
        let mut surveys = Surveys::default();
        let mut seen = 0;
        play(Hear::File, fps, 6 * 60, None, &mut surveys, |t, a, _| {
            if t < BEAT_FROM {
                return;
            }
            seen += 1;
            let grid = &a.grid;
            assert!(
                (grid.tempo - 124.0).abs() < 1.0,
                "{t:.3} s: {} beats a minute",
                grid.tempo
            );
            // Where in the beat the picture is, against where the demo is.
            let off = (grid.beat as f64 - (t / beat).fract() + 0.5).rem_euclid(1.0) - 0.5;
            assert!(off.abs() < 0.1, "{t:.3} s: the count is {off:+.3} of a beat off");
        });
        assert!(seen > 200);
        let surveyed = &surveys.0[0];
        let file = surveyed.demo.as_ref().unwrap();
        // The kinds of part are told once the survey has heard it all: by
        // the frame by which twenty times what has played reaches its end.
        let end = (0..surveyed.known.len())
            .find(|&frame| played_by(frame + 1, fps) as f64 * SURVEY_SPEED as f64 >= (file.len() / 2) as f64)
            .unwrap();
        let kind = |known: &Option<Known>| known.and_then(|k| k.kind).is_some();
        assert!(!surveyed.known[..end].iter().any(kind));
        assert!(surveyed.known[end..].iter().all(kind));
        // And with the file heard through before it plays, from the first.
        assert!(survey(file, f32::INFINITY, fps, 2).iter().all(kind));
    }

    /// From when a file's beat is known, played at the survey's pace: once
    /// the survey has heard twenty seconds of it, and found its beats in
    /// them (`survey.rs`).
    const BEAT_FROM: f64 = 1.0;

    /// One second of the demo at 60 frames a second, the first half of it
    /// skipped before the capture as a take skips it, written down every
    /// `every` seconds: the trace, and the drivers' count of what they
    /// heard and were drawn by its end.
    fn traced(every: f32, warm: bool) -> (Vec<Vec<String>>, Counted, Ear) {
        let (fps, frames, skip) = (60.0, 60, 30);
        let mut a = Analysis::new().mindful();
        begin(Hear::Ahead, "none", false, &mut a);
        let listen = Listen::new(Hear::Ahead, false, None, fps, frames, None, None, &a);
        let mut each = Frames {
            listen,
            warm,
            trace: Some(Trace::new(Vec::new(), every, "refrain")),
        };
        let mut drivers = Counted::default();
        for i in 0..frames {
            if i < skip {
                each.unseen(&mut a, 1.0 / fps, &mut drivers).unwrap();
                continue;
            }
            each.heard(&mut a, 1.0 / fps);
            // (Drawn, as the renderer would.)
            drivers.drawn += 1;
            each.note(&a, &drivers).unwrap();
        }
        let text = String::from_utf8(each.trace.unwrap().finish().unwrap()).unwrap();
        let lines = text
            .lines()
            .map(|line| line.split('\t').map(str::to_string).collect())
            .collect();
        (lines, drivers, Ear::of(&a))
    }

    #[test]
    fn a_trace_has_a_row_for_each_stretch_of_music_drawn_or_not() {
        let (lines, drivers, last) = traced(0.05, true);
        let names = &lines[0];
        assert_eq!(names[0], "t");
        assert!(
            names.ends_with(&["refrain.unseen".into(), "refrain.drawn".into()]),
            "{names:?}"
        );
        assert!(names.contains(&"ear.playing_drums".into()) && names.contains(&"ear.singing".into()));
        // A row at the first frame, and one each time another twentieth of
        // a second has played, skipped or drawn: 21 in a second.
        let rows = &lines[1..];
        assert_eq!(rows.len(), 21);
        assert!(rows.iter().all(|row| row.len() == names.len()));
        let column = |name: &str| names.iter().position(|n| n == name).unwrap();
        let number = |row: &Vec<String>, name: &str| row[column(name)].parse::<f64>().unwrap();
        assert_eq!(number(&rows[0], "t"), 1.0 / 60.0);
        for (k, row) in rows.iter().enumerate().skip(1) {
            let t = number(row, "t");
            assert!((t - 0.05 * k as f64).abs() < 1e-9, "row {k} at {t} s");
            // The drivers heard the skipped half (warm), then were drawn.
            let frame = (t * 60.0).round();
            assert_eq!(number(row, "refrain.unseen"), frame.min(30.0), "row {k}");
            assert_eq!(number(row, "refrain.drawn"), (frame - 30.0).max(0.0), "row {k}");
        }
        assert_eq!((drivers.unseen, drivers.drawn), (30, 30));
        // The values are the readout's as they were.
        let end = rows.last().unwrap();
        assert_eq!(number(end, "ear.tempo") as f32, last.tempo);
        assert_eq!(number(end, "ear.lock") as f32, last.lock);
        assert_eq!(end[column("ear.live")], "1");
        assert_eq!(end[column("ear.through")].is_empty(), last.through.is_none());
        // Not warm: the drivers hear none of the skipped half.
        let (_, cold, _) = traced(0.05, false);
        assert_eq!((cold.unseen, cold.drawn), (0, 30));
        // And with no time between them, a row every frame.
        assert_eq!(traced(0.0, true).0.len(), 1 + 60);
    }

    #[test]
    fn a_driver_keeps_the_names_it_traced_first() {
        let a = Analysis::new();
        let mut trace = Trace::new(Vec::new(), 0.0, "refrain");
        let mut drivers = Counted {
            fickle: true,
            ..Counted::default()
        };
        trace.frame(800, &a, &drivers.trace()).unwrap();
        drivers.drawn = 2;
        let error = trace.frame(1600, &a, &drivers.trace()).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("later"), "{error}");
    }

    #[test]
    fn no_two_columns_of_a_trace_share_a_name() {
        // (The readout and what is sensed both say for how long a song has
        // played, each in its own way.)
        let names = &traced(0.05, true).0[0];
        assert_eq!(twice(names.iter().map(String::as_str)), None);
        for name in ["ear.song_for", "song_for"] {
            assert!(names.contains(&name.to_string()), "{name}");
        }
        // A driver that gives two numbers one name is refused.
        let mut trace = Trace::new(Vec::new(), 0.0, "refrain");
        let error = trace
            .frame(800, &Analysis::new(), &[("dip", 1.0), ("dip", 2.0)])
            .unwrap_err();
        assert!(error.to_string().contains("refrain.dip"), "{error}");
    }

    #[test]
    fn takes_are_traced_to_files_of_their_own() {
        assert_eq!(trace_path("out/ear.tsv", None), "out/ear.tsv");
        assert_eq!(trace_path("out/ear.tsv", Some("groove")), "out/ear.groove.tsv");
        assert_eq!(trace_path("ear", Some("kick")), "ear.kick");
        // Each take of a run of several by a name of its own; one alone, or
        // the moments of a sheet taken together, by none.
        let named = |sheet: Sheet, n: usize| {
            let names: Vec<_> = (0..n).map(|i| take_label(Some(sheet), i).unwrap()).collect();
            let mut different = names.clone();
            different.sort();
            different.dedup();
            assert_eq!(different.len(), n, "{names:?}");
        };
        named(Sheet::Palettes, palette::PALETTES.len());
        named(Sheet::Sets, SETS.len());
        named(Sheet::Voices, VOICES.len());
        named(Sheet::Presets, PRESETS.len());
        assert_eq!(take_label(None, 0), None);
        assert_eq!(take_label(Some(Sheet::Times { cols: 2, rows: 2 }), 3), None);
        assert_eq!(
            Hear::NAMES.map(Hear::named),
            [Hear::Ahead, Hear::Demo, Hear::File, Hear::Live, Hear::Mic].map(Some)
        );
        assert_eq!(Hear::named("later"), None);
    }

    #[test]
    fn system_audio_stops_coming_where_its_player_would_have_stopped() {
        // Eight seconds of the demo as a sound file, with two silences made
        // in it: one no longer than a song's own, and one that is.
        let at = |seconds: f64| (seconds * RATE as f64) as usize * 2;
        let mut music = vec![0.0f32; at(8.0)];
        DemoSynth::new(RATE).render(&mut music);
        music[at(2.0)..at(3.4)].fill(0.0);
        music[at(5.005)..at(6.605)].fill(0.0);
        // The first comes as the music does. Of the second nothing comes,
        // from the first frame wholly in it (the 302nd) to the last (the
        // 396th), nor of the silence after the file's end (from the 481st
        // on), though the take ends half a second into that. Through a
        // microphone all of it comes.
        let stopped = |frame: u64| frame.clamp(301, 396) - 301 + frame.max(480) - 480;
        for hear in [Hear::Live, Hear::Mic] {
            play(
                hear,
                60.0,
                8 * 60 + 30,
                Some(&music),
                &mut Surveys::default(),
                |t, _, listen| {
                    let frame = listen.frames as u64;
                    let came = if hear == Hear::Live {
                        frame - stopped(frame)
                    } else {
                        frame
                    };
                    assert_eq!(listen.tap.written(), came * 800, "{hear:?} at {t:.3} s");
                },
            );
        }
        // Nor does a voice of the demo stop between its notes: the bass alone
        // comes all the while, once it has begun.
        let bass = Listen::new(Hear::Live, false, Some(3), 60.0, 30 * 60, None, None, &Analysis::new());
        let [before] = &bass.stops[..] else {
            panic!("{:?}", bass.stops)
        };
        assert_eq!(before.start, 0);
    }

    #[test]
    fn music_keeps_time_with_the_picture_at_any_frame_rate() {
        for fps in [30.0, 60.0, 120.0, 144.0, 240.0] {
            // Sixteen seconds of frames play sixteen seconds of music, each
            // frame its share.
            let frames = (16.0 * fps) as usize;
            assert_eq!(played_by(frames, fps), 16 * RATE as u64, "{fps}");
            let share = (RATE as f32 / fps).floor() as u64;
            for frame in 0..frames {
                let n = played_by(frame + 1, fps) - played_by(frame, fps);
                assert!(n == share || n == share + 1, "{fps}: frame {frame} has {n}");
            }
        }
        // (As shots have always had it where a frame's share is whole.)
        assert!((0..960).all(|frame| played_by(frame + 1, 60.0) - played_by(frame, 60.0) == 800));
        let a = Analysis::new();
        let mut listen = Listen::new(Hear::Ahead, true, None, 144.0, 2304, None, None, &a);
        let mut b = Analysis::new();
        for _ in 0..2304 {
            listen.frame(&mut b, 1.0 / 144.0);
        }
        assert_eq!(listen.played, 16 * RATE as u64);
    }

    #[test]
    fn the_demo_is_played_as_a_file_of_whole_passes() {
        // (Fifty-two bars of four beats at 124 a minute.)
        assert!((DemoSynth::pass() - 52.0 * 4.0 * 60.0 / 124.0).abs() < 1e-9);
        let one = (DemoSynth::pass() * RATE as f64).round() as usize;
        let two = (DemoSynth::pass() * 2.0 * RATE as f64).round() as usize;
        assert_eq!(demo_file(Some(0), 10).len(), one * 2);
        assert_eq!(demo_file(Some(0), one as u64).len(), one * 2);
        assert_eq!(demo_file(Some(0), one as u64 + 1).len(), two * 2);
    }

    /// Something sensed of the music at frame `frame`, made up: every value
    /// one that the ear could give, unlike the others (in the order a trace
    /// writes them) and unlike the frame before's.
    fn made_up(frame: usize) -> Sense {
        let header = Sense::trace_header();
        let names: Vec<&str> = header.split('\t').collect();
        let n = |k: usize| {
            let (least, most) = range(names[k]);
            let (least, most) = (least.max(-100.0), most.min(100.0));
            least + (most - least) * (k as f32 + (frame % 16) as f32 / 16.0) / names.len() as f32
        };
        let four = |k: usize| [n(k), n(k + 1), n(k + 2), n(k + 3)];
        Sense {
            song_zw: [n(0), n(1)],
            hear: four(2),
            grid: four(6),
            arc: four(10),
            ahead: four(14),
            moment: four(18),
            phrase: four(22),
            part: four(26),
            pull: four(30),
            key_change: four(34),
            roles: four(38),
            lead: four(42),
            tune: four(46),
            fall: [n(50), n(51)],
            peaks: 52 + frame as u32,
            song_length: n(53),
            home_n: 54 + frame as u32,
            chord_belief: n(55),
            chords_per_bar: n(56),
            key_drift: n(57),
            song_for: n(58),
            came_in: 59 + frame as u8,
            part_no: 60 + frame,
            floor_db: n(61),
            over_db: n(62),
            delay_s: n(63),
            clipping: n(64),
            level_odds: four(65),
            knows: 69 + frame as u64,
            unknowing: false,
        }
    }

    /// The columns of a trace that hold what was sensed, row by row.
    fn sensed_columns(text: &str) -> Vec<Vec<String>> {
        let mut lines = text.lines().map(|line| line.split('\t').collect::<Vec<_>>());
        let names = lines.next().unwrap();
        let columns: Vec<usize> = Sense::trace_header()
            .split('\t')
            .map(|name| names.iter().position(|n| *n == name).unwrap())
            .collect();
        lines
            .map(|row| columns.iter().map(|&k| row[k].to_string()).collect())
            .collect()
    }

    #[test]
    fn what_was_sensed_reads_back_as_it_was_written() {
        for unknowing in [false, true] {
            // (And exactly so, a bar all but over as no bar more.)
            let sense = Sense {
                phrase: [7.99996, 1.0 / 3.0, 1.0e-7, 9.999_99],
                unknowing,
                ..made_up(5)
            };
            let row = sense.trace_row();
            let values: Vec<&str> = row.split('\t').collect();
            assert_eq!(values.len(), Sense::trace_header().split('\t').count());
            assert_eq!(twice(values.iter().copied()), None);
            assert_eq!(sense_of(&values), Some(sense));
            assert_eq!(sense_of(&values[1..]), None);
        }
    }

    #[test]
    fn a_table_made_up_by_hand_is_sensed_as_it_says() {
        // Two rows of three values: the rest stay unknown, and so does all
        // of it before the first row.
        let table = "t\tuArc\tuLiftIn\tuLiftSure\n0.5\t0.25\t4\t0.75\n1\t1\t10\t0\n";
        let sensed = Sensed::read(table).unwrap();
        assert_eq!(sensed.only.as_deref().unwrap(), ["uArc", "uLiftIn", "uLiftSure"]);
        let at = |seconds: f64| sensed.at((seconds * RATE as f64) as u64);
        assert_eq!(at(0.49), Sense::UNKNOWN);
        let first = Sense {
            arc: [0.25, 0.0, 0.0, 0.0],
            ahead: [4.0, 0.75, 10.0, 0.0],
            ..Sense::UNKNOWN
        };
        assert_eq!((at(0.5), at(0.99)), (first, first));
        let second = Sense {
            arc: [1.0, 0.0, 0.0, 0.0],
            ..Sense::UNKNOWN
        };
        assert_eq!((at(1.0), at(600.0)), (second, second));
        // What cannot be played back as it was meant is refused, and why.
        for (text, why) in [
            ("uArc\n0.5\n", "no column t"),
            ("t\tear.tempo\n0.1\t120\n", "no column of what is sensed"),
            ("t\tuArc\tuArc\n0\t0\t1\n", "two columns are named uArc"),
            ("t\tuArc\tuarc\n0\t0\t1\n", "is named uarc"),
            ("t\tuHear.musik\n0\t1\n", "is named uHear.musik"),
            // (With a point in it as a driver's has, but no preset's.)
            ("t\tuArc\tuPhase.bar\n0\t0\t1\n", "is named uPhase.bar"),
            ("t\tuArc\tgrove.wear\n0\t0\t1\n", "is named grove.wear"),
            // (The readout's columns before they were named for it.)
            ("t\ttempo\tsong_for\n0.1\t120\t3\n", "is named tempo"),
            ("t\tuArc\n", "no rows"),
            ("t\tuArc\n0\t0.5\n1\thigh\n", "row 3: uArc is high, not a number"),
            ("t\tknows\n0\t880\n", "row 2: knows is 880, not bits"),
            ("t\tpeaks\n0\t1.5\n", "row 2: not a row"),
            ("t\tuArc\n0\t0.5\n1\n", "row 3: not a row"),
            ("t\tuArc\n1\t0.5\n0.5\t1\n", "row 3: earlier"),
            (
                "t\tuArc\n0\t0.5\n1\t37\n",
                "row 3: uArc is 37, not a number from 0 to 1",
            ),
            ("t\tuArc\n-1\t0.5\n", "row 2: t is -1, not"),
            ("t\tuArc\nNaN\t0.5\n", "row 2: t is NaN, not"),
        ] {
            let error = Sensed::read(text).err().unwrap_or_default();
            assert!(error.contains(why), "{text:?}: {error:?}");
        }
        // (The readout's and the presets' own are passed over, whatever
        // they say.)
        let passed = "t\tear.tempo\tuArc\trefrain.dip\n0\t124\t1\t-7\n";
        assert_eq!(Sensed::read(passed).unwrap().only.unwrap(), ["uArc"]);
    }

    #[test]
    fn what_the_ear_would_never_give_is_refused() {
        let header = Sense::trace_header();
        let names: Vec<&str> = header.split('\t').collect();
        for (name, ..) in RANGES {
            assert!(name == "t" || names.contains(&name), "nothing is named {name}");
        }
        for name in names.iter().filter(|name| !["knows", "unknowing"].contains(name)) {
            let takes = |x: f32| Sensed::read(&format!("t\t{name}\n0\t{x}\n")).is_ok();
            let (least, most) = range(name);
            assert!(takes(least.max(-200.0)) && takes(most.min(200.0)), "{name}");
            assert!(least.is_infinite() || !takes(least.next_down()), "{name}");
            assert!(most.is_infinite() || !takes(most.next_up()), "{name}");
            for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                assert!(!takes(x), "{name}: {x}");
            }
        }
        // What is not known can be played back as that.
        let unknown = format!("t\t{header}\n0\t{}\n", Sense::UNKNOWN.trace_row());
        assert_eq!(Sensed::read(&unknown).unwrap().at(0), Sense::UNKNOWN);
    }

    #[test]
    fn a_trace_that_ends_before_the_take_is_told_of() {
        let ended = |rows: &str, seconds: f64| {
            let sensed = Sensed::read(&format!("t\tuArc\n{rows}")).unwrap();
            let last = sensed.ended((seconds * RATE as f64) as u64);
            last.map(|frames| frames as f64 / RATE as f64)
        };
        // With a row every twentieth of a second, until another is due.
        let rows = "3.9\t0.5\n3.95\t0.5\n";
        assert_eq!(ended(rows, 3.0), None);
        assert_eq!(ended(rows, 3.98), None);
        assert_eq!(ended(rows, 4.01), Some(3.95));
        // One row alone is held from its own moment on.
        assert_eq!(ended("2\t0.5\n", 2.0), None);
        assert_eq!(ended("2\t0.5\n", 2.1), Some(2.0));
    }

    #[test]
    fn a_trace_played_back_senses_what_it_wrote() {
        let (fps, frames) = (60.0, 90);
        // A take that senses what `made_up` says, written down every frame.
        let mut a = Analysis::new().mindful();
        begin(Hear::Demo, "none", false, &mut a);
        let mut listen = Listen::new(Hear::Demo, false, None, fps, frames, None, None, &a);
        let mut trace = Trace::new(Vec::new(), 0.0, "groove");
        for frame in 0..frames {
            listen.frame(&mut a, 1.0 / fps);
            a.sense = made_up(frame);
            trace.frame(listen.played, &a, &[("wear", 0.5)]).unwrap();
        }
        let first = String::from_utf8(trace.finish().unwrap()).unwrap();
        let sensed = Sensed::read(&first).unwrap();
        assert_eq!(sensed.only, None);
        // Played back to a take that hears otherwise and senses nothing of
        // its own (`--sense`, with `--unknowing`), at the same frame rate:
        // what was sensed is written down again as it was.
        fn replay(sensed: &Sensed, fps: f32, frames: usize, mut each: impl FnMut(u64, &Analysis)) -> String {
            let mut a = Analysis::new().mindful();
            begin(Hear::Live, "none", true, &mut a);
            let mut listen = Listen::new(Hear::Live, false, None, fps, frames, None, None, &a);
            listen.sensed = Some(sensed);
            let mut trace = Trace::new(Vec::new(), 0.0, "groove");
            for _ in 0..frames {
                listen.frame(&mut a, 1.0 / fps);
                assert!(a.sense.unknowing);
                each(listen.played, &a);
                trace.frame(listen.played, &a, &[]).unwrap();
            }
            String::from_utf8(trace.finish().unwrap()).unwrap()
        }
        let again = replay(&sensed, fps, frames, |_, _| {});
        let (was, is) = (sensed_columns(&first), sensed_columns(&again));
        assert_eq!((was.len(), is.len()), (frames, frames));
        for (frame, (was, is)) in was.iter().zip(&is).enumerate() {
            assert_eq!(was.join("\t"), made_up(frame).trace_row(), "frame {frame}");
            // (All but whether the take sensed nothing of its own.)
            assert_eq!(was[..was.len() - 1], is[..is.len() - 1], "frame {frame}");
        }
        // At another frame rate, each frame takes the last row at or before
        // its time, and nothing before the first.
        let rows: Vec<String> = first.lines().skip(1).map(str::to_string).collect();
        replay(&sensed, 144.0, 200, |played, a| {
            let row = (played / 800) as usize;
            let unknown = Sense {
                unknowing: true,
                ..Sense::UNKNOWN
            };
            match row.checked_sub(1) {
                None => assert_eq!(a.sense, unknown, "at {played}"),
                Some(row) => {
                    let written = sensed_columns(&format!("{}\n{}", first.lines().next().unwrap(), rows[row]));
                    let now: Vec<String> = a.sense.trace_row().split('\t').map(str::to_string).collect();
                    assert_eq!(written[0][..70], now[..70], "at {played}");
                }
            }
        });
    }

    #[test]
    fn shots_gather_what_is_sensed_every_frame() {
        for (hear, unknowing) in [(Hear::Ahead, false), (Hear::Live, false), (Hear::Demo, true)] {
            let mut a = Analysis::new().mindful();
            begin(hear, "none", unknowing, &mut a);
            let mut listen = Listen::new(hear, false, None, 60.0, 120, None, None, &a);
            for frame in 0..120 {
                // (Whatever was sensed before is gathered anew.)
                a.sense = Sense {
                    unknowing,
                    ..made_up(frame)
                };
                listen.frame(&mut a, 1.0 / 60.0);
                let mut gathered = Sense {
                    unknowing,
                    ..Sense::UNKNOWN
                };
                gathered.gather(&a);
                assert_eq!(a.sense, gathered, "{hear:?} at frame {frame}");
            }
        }
    }
}
