//! Headless rendering: drive the whole pipeline offscreen with the demo synth
//! (or a sound file) as the audio source and save a PNG. No window, no audio
//! device.
//!
//! This is how the visuals and interface are checked without a human in the
//! loop, and it doubles as a way to render wallpapers.
//!
//! The music is heard as the app hears the demo track unless `--hear` says
//! otherwise: as it hears system audio (`live`), or a file (`file`). And
//! `--trace` writes down what the ear believed as it went.

use std::io::Write;

use crate::Opts;
use crate::audio::Source;
use crate::audio::ahead::{self, Ahead, Hit};
use crate::audio::analysis::{Analysis, BINS};
use crate::audio::demo::DemoSynth;
use crate::audio::ear::Ear;
use crate::audio::mind::WHO;
use crate::audio::ring::Tap;
use crate::audio::survey::{Song, Surveyor};
use crate::gfx::Gpu;
use crate::gfx::presets::{self, PRESETS};
use crate::gfx::renderer::FRAME_FORMAT;
use crate::palette;
use crate::settings::Settings;
use crate::stage::Stage;
use crate::support::Support;
use crate::ui::Input;
use crate::ui::view::{Model, Popover, TrackRow, UpdateCheck};

const RATE: u32 = 48_000;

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
    /// The same moment in each of the presets.
    Presets,
    /// One column per voice of the music (kick, snare, hats, bass, tune),
    /// each playing alone, with successive moments down the column: what the
    /// preset makes of each voice by itself.
    Voices,
}

/// The voices `--solo` knows, in the order the shaders number them.
pub const VOICES: [&str; 5] = ["kick", "snare", "hats", "bass", "tune"];

/// Space between and around the frames of a sheet, in pixels.
const GUTTER: u32 = 6;

/// How a shot hears the music (`--hear`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hear {
    /// As the app plays its demo track: the hits known a moment ahead, from
    /// the music's score, and nothing else. What shots have always done.
    Ahead,
    /// As the app hears system audio or a microphone: nothing known ahead,
    /// and where a new song begins told by ear.
    Live,
    /// As the app plays a file: heard through first, so that its beats, its
    /// bars and its parts are known from its first second, and with its hits
    /// known ahead. The demo track is played as a file one pass of its
    /// sections long (`PASS`), or as long as the shot if that is longer.
    File,
}

impl Hear {
    /// What `--hear` takes.
    pub const NAMES: [&str; 3] = ["ahead", "live", "file"];

    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "ahead" => Self::Ahead,
            "live" => Self::Live,
            "file" => Self::File,
            _ => return None,
        })
    }
}

/// One pass through the demo track's sections, its intro and the six that
/// repeat, in seconds: how long it is as a file (`Hear::File`).
const PASS: f64 = 101.0;

/// Frames of music (at `RATE`) to each frame of the picture at `fps`.
fn per_frame(fps: f32) -> usize {
    (RATE as f32 / fps).round() as usize
}

/// How far ahead the app knows the music it plays, in frames of it.
fn reach() -> u64 {
    (ahead::REACH * RATE as f64) as u64
}

/// What a take plays, frame by frame, and how the analyzer is told of it:
/// as the app tells it each frame (`app.rs`), the music heard, then what is
/// known of it ahead, then what is known of it from having heard it
/// through. No GPU: the tests play it alone.
struct Listen<'a> {
    hear: Hear,
    silent: bool,
    tap: Tap,
    /// The demo track, played as it goes; unless the music is `track`: a
    /// sound file's samples, or the demo heard as a file, interleaved
    /// stereo at `RATE`, with silence after its end.
    synth: DemoSynth,
    track: Option<&'a [f32]>,
    /// One frame's music, interleaved stereo.
    audio: Vec<f32>,
    /// What is known of the music ahead, and how far ahead.
    hits: Option<Vec<Hit>>,
    reach: u64,
    /// The music heard through (`Hear::File`).
    song: Option<&'a Song>,
    /// Frames of music played so far, at `RATE` (silence included).
    played: u64,
}

impl<'a> Listen<'a> {
    /// To play `frames` frames of the picture at `fps` (clamped as a shot
    /// clamps it): `track`, or the demo track (only voice `solo`, if given),
    /// heard as `hear` says, by `a`; `song` is the music heard through.
    fn new(
        hear: Hear,
        silent: bool,
        solo: Option<usize>,
        fps: f32,
        frames: usize,
        track: Option<&'a [f32]>,
        song: Option<&'a Song>,
        a: &Analysis,
    ) -> Self {
        let tap = Tap::new();
        tap.set_rate(RATE);
        let mut synth = DemoSynth::new(RATE);
        if let Some(voice) = solo {
            synth.voices = std::array::from_fn(|i| i == voice);
        }
        let audio = vec![0.0f32; per_frame(fps) * 2];
        // The music is played here, so it is known ahead, as in the app: its
        // score, heard all at once from a second synth playing the same (or
        // from the sound file, with silence after its end). Not so of what
        // is heard from elsewhere.
        let reach = reach();
        let hits = (!silent && hear != Hear::Live).then(|| {
            let mut all = vec![0.0f32; audio.len() * frames + reach as usize * 2];
            match track {
                Some(track) => {
                    let n = track.len().min(all.len());
                    all[..n].copy_from_slice(&track[..n]);
                }
                None => {
                    let mut twin = DemoSynth::new(RATE);
                    twin.voices = synth.voices;
                    twin.render(&mut all);
                }
            }
            ahead::score(&all, RATE, a.sensitivity, a.reactivity)
        });
        Self {
            hear,
            silent,
            tap,
            synth,
            track,
            audio,
            hits,
            reach,
            song,
            played: 0,
        }
    }

    /// Play the next frame of the picture, `dt` seconds, and tell `a`.
    fn frame(&mut self, a: &mut Analysis, dt: f32) {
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
            self.tap.push_interleaved(&self.audio, 2);
        }
        self.played += (self.audio.len() / 2) as u64;
        a.update((!self.silent).then_some(&self.tap), dt);
        if let Some(hits) = &self.hits {
            let now = self.tap.written();
            a.ahead = Some(Ahead::of(hits, 1, now, now + self.reach, RATE));
        }
        match self.hear {
            Hear::Ahead => {}
            Hear::Live => a.follow(None),
            // (The tap began with the file's first frame.)
            Hear::File => {
                let known = self.song.and_then(|song| song.at(a.heard_to() as f64 / RATE as f64));
                a.follow(known);
            }
        }
    }
}

/// Music heard through for `--hear file`, kept for the other takes of a
/// run: for each voice of the demo played alone (or none), the demo track
/// as a file (none for a sound file), and the song heard in it.
#[derive(Default)]
struct Surveys(Vec<Surveyed>);

struct Surveyed {
    solo: Option<usize>,
    demo: Option<Vec<f32>>,
    song: Song,
}

impl Surveys {
    /// `track` heard through, or the demo track (only voice `solo`, if
    /// given) as a file at least `len` samples long: heard the first time
    /// it is asked for.
    fn of(&mut self, track: Option<&[f32]>, solo: Option<usize>, len: usize) -> &Surveyed {
        // (A sound file is the same whichever voice of the demo is asked for.)
        let solo = solo.filter(|_| track.is_none());
        let at = match self.0.iter().position(|s| s.solo == solo) {
            Some(at) => at,
            None => {
                let demo = track.is_none().then(|| {
                    let mut synth = DemoSynth::new(RATE);
                    if let Some(voice) = solo {
                        synth.voices = std::array::from_fn(|i| i == voice);
                    }
                    let mut demo = vec![0.0f32; len.max((PASS * RATE as f64) as usize * 2)];
                    synth.render(&mut demo);
                    demo
                });
                let song = survey(demo.as_deref().or(track).unwrap_or_default());
                self.0.push(Surveyed { solo, demo, song });
                self.0.len() - 1
            }
        };
        &self.0[at]
    }
}

/// A file heard through, end to end, as the player's survey hears it
/// before (and as) it plays (`player.rs`).
fn survey(music: &[f32]) -> Song {
    let mut surveyor = Surveyor::new(RATE);
    let mut song = Song::new(1);
    surveyor.hear(music, &mut song);
    surveyor.finish(&mut song);
    song
}

/// `--trace`: what the ear believes as a take plays, one row of
/// tab-separated values for every `every` seconds of the music, from its
/// start (the frames skipped before the capture included). Each row has the music's
/// time (`t`, the seconds of it played by the frame), the readout's values
/// (`Ear`), and the numbers of the preset's own driver, if it has one,
/// named after the preset.
struct Trace<W: Write> {
    out: W,
    /// Frames of music (at `RATE`) from one row to the next; 0 for a row
    /// every frame.
    every: u64,
    /// The last row's count of `every`.
    last: Option<u64>,
    /// The preset whose driver's numbers these are.
    preset: &'static str,
    /// Whether the names of the columns have been written.
    named: bool,
}

impl<W: Write> Trace<W> {
    fn new(out: W, every: f32, preset: &'static str) -> Self {
        Self {
            out,
            every: (every.max(0.0) as f64 * RATE as f64).round() as u64,
            last: None,
            preset,
            named: false,
        }
    }

    /// The frame by which `played` frames of the music have been played:
    /// a row, if one is due, of `a` and of the `driver`'s numbers.
    fn frame(&mut self, played: u64, a: &Analysis, driver: &[(&'static str, f32)]) -> std::io::Result<()> {
        let due = played.checked_div(self.every).unwrap_or(played);
        if self.last == Some(due) {
            return Ok(());
        }
        self.last = Some(due);
        let ear = Ear::of(a);
        if !self.named {
            self.named = true;
            let mut names = vec!["t".to_string()];
            ear_fields(&ear, |name, _| names.push(name.to_string()));
            names.extend(driver.iter().map(|(name, _)| format!("{}.{name}", self.preset)));
            writeln!(self.out, "{}", names.join("\t"))?;
        }
        let mut row = vec![(played as f64 / RATE as f64).to_string()];
        ear_fields(&ear, |_, value| row.push(value));
        row.extend(driver.iter().map(|(_, v)| v.to_string()));
        writeln!(self.out, "{}", row.join("\t"))
    }

    fn finish(mut self) -> std::io::Result<W> {
        self.out.flush()?;
        Ok(self.out)
    }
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
/// file is heard to be is kept in `surveys` for the run's other takes; and
/// with `--trace`, a run of several takes names each one's by its `label`.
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
    surveys: &mut Surveys,
    label: Option<&str>,
) -> Result<Take, String> {
    let (w, h) = o.size;
    let mut stage = Stage::new(gpu, FRAME_FORMAT, (w, h), preset, pal);
    stage.analysis.reactivity = o.reactivity.unwrap_or(Settings::default().reactivity);
    match o.hear {
        // (What is drawn to here is a file or the demo, as when the app
        // plays one itself.)
        Hear::Ahead => {
            stage.analysis.songs_by_ear(false);
            // (And the app says so when it starts one: for the readout,
            // which counts the songs. Other pictures are drawn as they
            // always were.)
            if o.ui == "ear" {
                stage.analysis.expect_song();
            }
        }
        Hear::File => {
            stage.analysis.songs_by_ear(false);
            stage.analysis.expect_song();
        }
        // (Nothing says when a song begins: it is heard.)
        Hear::Live => stage.analysis.songs_by_ear(true),
    }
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
    let with_ui = state != "none";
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
    let settings = Settings {
        show_fps: state == "settings",
        show_key: state == "key" || state == "ear",
        show_ear: state == "ear",
        ..Default::default()
    };
    stage.view.pin = true;
    stage.view.queue_open = state == "queue";
    stage.view.about_open = state == "about";
    stage.view.popover = match state {
        "palette" => Popover::Palette,
        "settings" => Popover::Settings,
        "genres" => Popover::Genre,
        "help" => Popover::Help,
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
    // A file is heard through before it plays: the sound file, or the demo
    // track as one (at least as long as what the take plays, and the music
    // known ahead of its last frame).
    let surveyed = (o.hear == Hear::File && !silent).then(|| {
        let len = per_frame(fps) * 2 * (last + 1) + reach() as usize * 2;
        surveys.of(track, solo, len)
    });
    let track = surveyed.and_then(|s| s.demo.as_deref()).or(track);
    let song = surveyed.map(|s| &s.song);
    let mut listen = Listen::new(o.hear, silent, solo, fps, last + 1, track, song, &stage.analysis);
    let mut trace = match &o.trace {
        Some(path) => {
            let path = trace_path(path, label);
            let file = std::fs::File::create(&path).map_err(|e| format!("{path}: {e}"))?;
            let out = std::io::BufWriter::new(file);
            Some((Trace::new(out, o.trace_every, PRESETS[preset].id), path))
        }
        None => None,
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
    // A row of the trace, if one is due: of what was heard, and of what the
    // preset's driver made of it, by this frame.
    let mut note = |stage: &Stage, played: u64| match &mut trace {
        Some((trace, path)) => trace
            .frame(played, &stage.analysis, &stage.renderer.trace())
            .map_err(|e| format!("{path}: {e}")),
        None => Ok(()),
    };
    for i in 0..=last {
        listen.frame(&mut stage.analysis, dt);
        if i < skip {
            // (Not drawn: heard by the drivers only if asked.)
            if o.warm {
                stage.renderer.hear(&stage.analysis, dt);
            }
            note(&stage, listen.played)?;
            continue;
        }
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
        note(&stage, listen.played)?;
    }
    if let Some((trace, path)) = trace {
        trace.finish().map_err(|e| format!("{path}: {e}"))?;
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
    let mut surveys = Surveys::default();
    let s = &mut surveys;
    // Down each column of a voices sheet: four moments across a beat.
    const VOICE_ROWS: u32 = 4;
    let (cols, takes) = match o.sheet {
        None => (1, vec![take(&gpu, o, preset, pal, body, track, solo, 1, 1, s, None)?]),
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
                None,
            )?],
        ),
        Some(Sheet::Palettes) => (
            4,
            (0..palette::PALETTES.len())
                .map(|pal| {
                    let label = Some(palette::PALETTES[pal].id);
                    take(&gpu, o, preset, pal, body, track, solo, 1, 1, s, label)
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
                        Some(VOICES[voice]),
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
                    take(&gpu, o, i, pal, body, track, solo, 1, 1, s, Some(PRESETS[i].id))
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

    /// The demo track at 60 frames a second, heard as `hear` says, by an
    /// analyzer like the one shots draw from; `each` sees it after every
    /// frame, with the seconds of music played.
    fn play(hear: Hear, seconds: f64, surveys: &mut Surveys, mut each: impl FnMut(f64, &Analysis)) {
        let fps = 60.0;
        let frames = (seconds * fps as f64) as usize;
        let mut a = Analysis::new().mindful();
        a.reactivity = Settings::default().reactivity;
        let surveyed = (hear == Hear::File).then(|| {
            let len = per_frame(fps) * 2 * frames + reach() as usize * 2;
            surveys.of(None, None, len)
        });
        let track = surveyed.and_then(|s| s.demo.as_deref());
        let song = surveyed.map(|s| &s.song);
        a.songs_by_ear(hear == Hear::Live);
        if hear == Hear::File {
            a.expect_song();
        }
        let mut listen = Listen::new(hear, false, None, fps, frames, track, song, &a);
        for _ in 0..frames {
            listen.frame(&mut a, 1.0 / fps);
            each(listen.played as f64 / RATE as f64, &a);
        }
    }

    #[test]
    fn a_file_has_its_beat_from_its_first_second() {
        // The demo's beat: 124 a minute, from its first moment, where the
        // intro's arpeggio and pad play without drums for four bars.
        let beat = 60.0 / 124.0;
        let mut surveys = Surveys::default();
        let mut seen = 0;
        play(Hear::File, 2.0, &mut surveys, |t, a| {
            if t < 1.0 {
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
        assert!(seen > 50);
        // The file heard through: one pass of the demo's sections.
        let demo = surveys.0[0].demo.as_ref().unwrap();
        assert_eq!(demo.len(), (PASS * RATE as f64) as usize * 2);
    }

    #[test]
    fn a_trace_has_a_row_for_each_stretch_of_music() {
        let fps = 60.0;
        let frames = 60;
        let mut a = Analysis::new().mindful();
        let mut listen = Listen::new(Hear::Live, false, None, fps, frames, None, None, &a);
        let mut trace = Trace::new(Vec::new(), 0.05, "refrain");
        let mut every = Trace::new(Vec::new(), 0.0, "refrain");
        let driver = [("line", 1.5f32), ("parts", 2.0)];
        let mut last = Ear::default();
        for _ in 0..frames {
            listen.frame(&mut a, 1.0 / fps);
            trace.frame(listen.played, &a, &driver).unwrap();
            every.frame(listen.played, &a, &driver).unwrap();
            last = Ear::of(&a);
        }
        let text = String::from_utf8(trace.finish().unwrap()).unwrap();
        let lines: Vec<Vec<&str>> = text.lines().map(|line| line.split('\t').collect()).collect();
        let names = &lines[0];
        assert_eq!(names[0], "t");
        assert!(names.ends_with(&["refrain.line", "refrain.parts"]), "{names:?}");
        assert!(names.contains(&"playing_drums") && names.contains(&"singing"));
        // A row at the first frame, and one each time another twentieth of
        // a second has played: 21 in a second.
        let rows = &lines[1..];
        assert_eq!(rows.len(), 21);
        assert!(rows.iter().all(|row| row.len() == names.len()));
        let t: Vec<f64> = rows.iter().map(|row| row[0].parse().unwrap()).collect();
        assert_eq!(t[0], 1.0 / 60.0);
        for (k, t) in t.iter().enumerate().skip(1) {
            assert!((t - 0.05 * k as f64).abs() < 1e-9, "row {k} at {t} s");
        }
        // The values are the readout's, and the driver's, as they were.
        let column = |name: &str| names.iter().position(|n| *n == name).unwrap();
        let end = rows.last().unwrap();
        assert_eq!(end[column("tempo")].parse::<f32>().unwrap(), last.tempo);
        assert_eq!(end[column("lock")].parse::<f32>().unwrap(), last.lock);
        assert_eq!(end[column("live")], "1");
        assert_eq!(end[column("through")].is_empty(), last.through.is_none());
        assert_eq!((end[names.len() - 2], end[names.len() - 1]), ("1.5", "2"));
        // And with no time between them, a row every frame.
        let text = String::from_utf8(every.finish().unwrap()).unwrap();
        assert_eq!(text.lines().count(), 1 + frames);
    }

    #[test]
    fn traces_of_several_takes_are_named_by_take() {
        assert_eq!(trace_path("out/ear.tsv", None), "out/ear.tsv");
        assert_eq!(trace_path("out/ear.tsv", Some("groove")), "out/ear.groove.tsv");
        assert_eq!(trace_path("ear", Some("kick")), "ear.kick");
        assert_eq!(
            Hear::NAMES.map(Hear::named),
            [Hear::Ahead, Hear::Live, Hear::File].map(Some)
        );
        assert_eq!(Hear::named("later"), None);
    }
}
