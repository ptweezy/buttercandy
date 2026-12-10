//! Scores the analyzer on real recordings whose drum hits people marked by
//! hand. The recordings are not this project's to give out and are not in
//! the repository: `BUTTERCANDY_EVAL` names the folder they were fetched
//! to (`~/buttercandy-eval` if not given), and a set that is not there is
//! skipped.
//!
//!   cargo test --release --locked real_drums -- --ignored --nocapture
//!
//! - `idmt`: IDMT-SMT-Drums (Dittmar and Gärtner, 2014). Drums alone: real
//!   kits, sampled ones and drum machines; kick, snare and hi-hat.
//! - `mdb-drums`, `mdb-mix`: MDB Drums (Southall, Wu, Lerch and Hockman,
//!   2017). 23 pieces of MedleyDB in as many styles, the drums alone and
//!   in the full mix.
//!
//! And the grid, on recordings whose beats and bars people marked:
//!
//!   cargo test --release --locked real_beats -- --ignored --nocapture
//!
//! - `ballroom`: the Ballroom set (Gouyon and others, 2006; beats and bars
//!   marked by Krebs, Böck and Widmer, 2013). 698 half-minutes of dance
//!   music in eight styles, two of them waltzes.
//!
//! And the grid, the form and the tune's pitches, on whole songs:
//!
//!   cargo test --release --locked real_songs -- --ignored --nocapture
//!
//! - `rwc-p`: the RWC Music Database, Popular Music (Goto, Hashiguchi,
//!   Nishimura and Oka, 2002), with the AIST Annotation (Goto, 2006): a
//!   hundred songs, their beats, their sections (verse, chorus, bridge)
//!   and the sung melody's pitch marked.
//!
//! `BUTTERCANDY_SETS=<set>[,<set>...]` hears only those sets,
//! `BUTTERCANDY_EACH=1` prints every recording's own line, and
//! `BUTTERCANDY_FPS` is the display's frame rate (60 if not given).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::analysis::{Analysis, PACE};
use super::band::{RATE, Track, Truth};
use super::form::Form;
use super::grid::{Grid, Hop, Told};
use super::judge::{self, Onsets};
use super::player;
use super::ring::Tap;
use super::survey::{Scribe, Song};

/// How hard a marked hit counts as struck: one that must be heard, and one
/// that may be (a ghost note, a pedaled hat).
const HARD: f32 = 1.0;
const SOFT: f32 = 0.2;

/// A recording and where its marked hits are.
pub struct Piece {
    pub set: &'static str,
    pub name: String,
    pub audio: PathBuf,
    marks: PathBuf,
}

pub fn root() -> PathBuf {
    match std::env::var_os("BUTTERCANDY_EVAL") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("buttercandy-eval"),
    }
}

fn files(dir: &Path, ending: &str) -> Vec<(String, PathBuf)> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<(String, PathBuf)> = read
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let name = path.file_name()?.to_str()?.strip_suffix(ending)?.to_string();
            Some((name, path))
        })
        .collect();
    found.sort();
    found
}

/// The recordings of a set that are there to hear.
pub fn pieces(set: &'static str) -> Vec<Piece> {
    let root = root();
    let (audio, ending, marks, marked): (PathBuf, &str, PathBuf, &str) = match set {
        "idmt" => {
            let dir = root.join("idmt-smt-drums");
            (dir.join("audio"), "#MIX.wav", dir.join("annotation_xml"), "#MIX.xml")
        }
        "mdb-drums" | "mdb-mix" => {
            let dir = root.join("mdb-drums/MDB Drums");
            let (kind, ending) = if set == "mdb-mix" {
                ("full_mix", "_MIX.wav")
            } else {
                ("drum_only", "_Drum.wav")
            };
            (
                dir.join("audio").join(kind),
                ending,
                dir.join("annotations/subclass"),
                "_subclass.txt",
            )
        }
        _ => return Vec::new(),
    };
    files(&audio, ending)
        .into_iter()
        .map(|(name, audio)| Piece {
            set,
            marks: marks.join(format!("{name}{marked}")),
            name,
            audio,
        })
        .filter(|piece| piece.marks.exists())
        .collect()
}

pub const SETS: [&str; 3] = ["idmt", "mdb-drums", "mdb-mix"];

/// The text between `<tag>` and `</tag>`.
fn between<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let from = text.find(&format!("<{tag}>"))? + tag.len() + 2;
    let to = text[from..].find(&format!("</{tag}>"))?;
    Some(text[from..from + to].trim())
}

impl Piece {
    /// The hits marked in it.
    fn truth(&self) -> Truth {
        let text = std::fs::read_to_string(&self.marks).unwrap_or_default();
        let mut truth = Truth::default();
        let mut mark = |at: f64, what: &str| match what {
            // IDMT's three, and MDB's kinds of each.
            "KD" => truth.kicks.push((at, HARD)),
            // A snare struck, with a flam, a drag, or with its snares off; then
            // a ghost note, a brush, a side stick.
            "SD" | "SDF" | "SDD" | "SDNS" => truth.snares.push((at, HARD)),
            "SDG" | "SDB" | "SST" => truth.snares.push((at, SOFT)),
            // A hi-hat closed or open; then pedaled, and what keeps time in
            // its place: a ride, its bell, a tambourine.
            "HH" | "CHH" | "OHH" => truth.hats.push((at, HARD)),
            "PHH" | "RDC" | "RDB" | "TMB" => truth.hats.push((at, SOFT)),
            // Toms and crashes.
            _ => truth.other.push(at),
        };
        if self.set == "idmt" {
            for event in text.split("<event>").skip(1) {
                if let (Some(at), Some(what)) = (between(event, "onsetSec"), between(event, "instrument"))
                    && let Ok(at) = at.parse()
                {
                    mark(at, what);
                }
            }
        } else {
            for line in text.lines() {
                let mut parts = line.split_whitespace();
                if let (Some(at), Some(what)) = (parts.next(), parts.next())
                    && let Ok(at) = at.parse()
                {
                    mark(at, what);
                }
            }
        }
        for hits in [&mut truth.kicks, &mut truth.snares, &mut truth.hats] {
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        truth.other.sort_by(f64::total_cmp);
        truth
    }

    /// The recording as the band's songs are: 48 kHz stereo, and what is
    /// known of it.
    pub fn track(&self) -> Result<Track, String> {
        let audio = player::decode(&self.audio, RATE)?;
        let mut truth = self.truth();
        truth.seconds = (audio.len() / 2) as f64 / RATE as f64;
        Ok(Track {
            name: Box::leak(self.name.clone().into_boxed_str()),
            audio,
            truth,
        })
    }
}

/// Do `work` on each of `items`, on every core at once; the results in the
/// items' order.
pub fn each<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = Mutex::new(0usize);
    let done = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..threads.min(items.len()) {
            scope.spawn(|| {
                loop {
                    let i = {
                        let mut next = next.lock().unwrap();
                        *next += 1;
                        *next - 1
                    };
                    let Some(item) = items.get(i) else { break };
                    let result = work(item);
                    done.lock().unwrap().push((i, result));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, result)| result).collect()
}

/// Several recordings' scores for a voice as one: every hit counted alike.
pub fn together(all: &[Onsets]) -> Onsets {
    let mut sum = Onsets::default();
    let mut weight = 0.0;
    for o in all {
        sum.firm += o.firm;
        sum.caught += o.caught;
        sum.matched += o.matched;
        sum.stray += o.stray;
        sum.lag += o.lag * o.matched as f64;
        sum.spread += o.spread * o.matched as f64;
        weight += o.matched as f64;
    }
    sum.lag /= weight.max(1.0);
    sum.spread /= weight.max(1.0);
    sum
}

fn cell(o: &Onsets) -> String {
    if o.firm == 0 {
        return format!("{:>26}", format!("none, {} heard", o.matched + o.stray));
    }
    format!(
        "{:3.0}/{:3.0} F {:4.1} {:+4.0}~{:<3.0}",
        100.0 * o.recall(),
        100.0 * o.precision(),
        100.0 * o.f1(),
        o.lag,
        o.spread
    )
}

#[test]
#[ignore = "a measurement, not a check; needs the recordings"]
fn real_drums() {
    let only = std::env::var("BUTTERCANDY_SETS").unwrap_or_default();
    let every = std::env::var("BUTTERCANDY_EACH").is_ok();
    let fps: f32 = std::env::var("BUTTERCANDY_FPS")
        .ok()
        .and_then(|r| r.parse().ok())
        .unwrap_or(60.0);
    println!(
        "for each drum, of its hits the share heard / of those heard the share that were hits (as %), F, then how long after a hit it is told and how far that varies (ms)"
    );
    for set in SETS {
        if !only.is_empty() && !only.split(',').any(|o| o == set) {
            continue;
        }
        let pieces = pieces(set);
        if pieces.is_empty() {
            println!("{set}: not there (looked in {})", root().display());
            continue;
        }
        let scores = each(&pieces, |piece| {
            let track = piece.track().unwrap_or_else(|e| panic!("{}: {e}", piece.name));
            let heard = judge::listen(&track, fps);
            judge::score(&track, &heard)
        });
        if every {
            for s in &scores {
                println!(
                    "  {:38} {} | {} | {}",
                    s.name,
                    cell(&s.voices[0]),
                    cell(&s.voices[1]),
                    cell(&s.voices[2])
                );
            }
        }
        let voice = |v: usize| together(&scores.iter().map(|s| s.voices[v]).collect::<Vec<_>>());
        let (kick, snare, hat) = (voice(0), voice(1), voice(2));
        let minutes: f64 = scores.iter().map(|s| s.seconds).sum::<f64>() / 60.0;
        println!(
            "{set:10} {:3} recordings, {minutes:5.1} min | kick {} | snare {} | hat {} | mean F {:4.1}",
            scores.len(),
            cell(&kick),
            cell(&snare),
            cell(&hat),
            100.0 * (kick.f1() + snare.f1() + hat.f1()) / 3.0
        );
    }
}

/// The Ballroom recordings, style by style: each one's name, where it is
/// and where its beats are marked.
fn ballroom() -> Vec<(&'static str, String, PathBuf, PathBuf)> {
    let root = root();
    let Ok(styles) = std::fs::read_dir(root.join("ballroom/unpacked/BallroomData")) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for style in styles.filter_map(|s| Some(s.ok()?.path())).filter(|s| s.is_dir()) {
        let Some(name) = style.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let name: &'static str = Box::leak(name.to_string().into_boxed_str());
        for (piece, audio) in files(&style, ".wav") {
            let marks = root.join("ballroom-annotations").join(format!("{piece}.beats"));
            if marks.exists() {
                found.push((name, piece, audio, marks));
            }
        }
    }
    found.sort();
    found
}

/// Marked beats: a line each, when it falls and which beat of its bar it
/// is. Returns the beats, the first of each bar, and beats to the bar.
fn marked_beats(text: &str) -> (Vec<f64>, Vec<f64>, usize) {
    let (mut beats, mut firsts, mut meter) = (Vec::new(), Vec::new(), 0);
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let (Some(at), Some(count)) = (
            words.next().and_then(|w| w.parse::<f64>().ok()),
            words.next().and_then(|w| w.parse::<usize>().ok()),
        ) else {
            continue;
        };
        beats.push(at);
        if count == 1 {
            firsts.push(at);
        }
        meter = meter.max(count);
    }
    (beats, firsts, meter)
}

/// What the grid is told of a piece of music (48 kHz stereo), hop by hop.
fn told(audio: &[f32]) -> Vec<Told> {
    let tap = Tap::new();
    let mut a = Analysis::new();
    a.told = Some(Vec::new());
    for chunk in audio.chunks(2 * RATE as usize / 100) {
        tap.push_interleaved(chunk, 2);
        a.update(Some(&tap), 0.01);
    }
    a.told.take().unwrap_or_default()
}

/// A fresh grid told that, and where it stood after every hop; and the
/// grid as it was left.
fn replay(told: &[Told]) -> (Vec<judge::Frame>, Grid) {
    let mut grid = Grid::new();
    let mut form = Form::new();
    let frames = told
        .iter()
        .enumerate()
        .map(|(i, hop)| {
            grid.tell(hop, PACE as f32);
            let hits = [hop.kick, hop.snare, hop.hat, hop.note].map(|h| h.is_some());
            form.update(
                &hop.level,
                &hop.flux,
                &hop.classes,
                hits,
                hop.live,
                grid.beats(),
                PACE as f32,
            );
            judge::Frame {
                t: (i + 1) as f64 * PACE,
                tempo: grid.tempo,
                lock: grid.lock,
                beats: grid.beats(),
                first: grid.first(),
                meter: grid.meter(),
                chord: (0, false),
                key: (0, false),
                part: form.part,
                drops: form.drops,
                build: form.build,
            }
        })
        .collect();
    (frames, grid)
}

/// What the grid is told of each of `pieces`, heard now or (if
/// `BUTTERCANDY_CACHE` names a folder) as it was kept there in `name`
/// the last time. Hearing all of the Ballroom set takes minutes and a
/// grid told it again a second or two, so a grid can be tried over and
/// over on what was heard once. (What was kept is of the analyzer as it
/// was then: remove it when the hearing changes.)
fn all_told<T: Sync>(name: &str, pieces: &[T], audio: impl Fn(&T) -> Vec<f32> + Sync) -> Vec<Vec<Told>> {
    let kept = std::env::var_os("BUTTERCANDY_CACHE").map(|dir| PathBuf::from(dir).join(name));
    if let Some(bytes) = kept.as_ref().and_then(|path| std::fs::read(path).ok()) {
        let mut words = bytes.as_chunks::<4>().0.iter().map(|w| f32::from_le_bytes(*w));
        // (Kept with other numbers to a hop, it is of another analyzer.)
        let each = words.next().unwrap_or(0.0) as usize;
        let mut all = Vec::new();
        while let Some(hops) = words.next().filter(|_| each > 0) {
            let numbers: Vec<f32> = words.by_ref().take(each * hops as usize).collect();
            all.push(numbers.chunks_exact(each).map(Told::of).collect());
        }
        if [Told::NUMBERS, Told::FEWER].contains(&each) && all.len() == pieces.len() {
            return all;
        }
    }
    let all = each(pieces, |piece| told(&audio(piece)));
    if let Some(path) = kept {
        let mut bytes = (Told::NUMBERS as f32).to_le_bytes().to_vec();
        for told in &all {
            bytes.extend((told.len() as f32).to_le_bytes());
            for hop in told {
                bytes.extend(hop.numbers().iter().flat_map(|n| n.to_le_bytes()));
            }
        }
        std::fs::write(&path, bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }
    all
}

/// How a grid kept time with one piece of music.
struct Kept {
    time: judge::Time,
    /// Beats to the bar, in truth and as the grid had it at the end.
    meter: usize,
    heard_meter: usize,
    /// For each bar of the music after the first twenty seconds, which
    /// beat of its own bars the grid had on that bar's first (0 where it
    /// had the first), or `.` where it had no beat there.
    bars: String,
    /// For each beat of the music after the first ten seconds, how far
    /// through its own beat the grid was, in tenths (0 and 9 are on it).
    beats: String,
}

fn kept(truth: &Truth, told: &[Told]) -> Kept {
    let (frames, grid) = replay(told);
    if std::env::var("BUTTERCANDY_TUNED").is_ok() {
        println!(
            "tuned {:.2}, on each beat of the bar: low {:.2?}, harmony {:.2?}",
            grid.tuned(),
            grid.fallen()[0],
            grid.fallen()[1]
        );
    }
    kept_of(truth, &frames)
}

/// A song written down from what was told of it hop by hop, as a file is
/// when it is loaded (survey.rs).
fn surveyed(told: &[Told]) -> Song {
    let (mut grid, mut form, mut scribe) = (Grid::new(), Form::new(), Scribe::new());
    let mut song = Song::new(1);
    for (i, hop) in told.iter().enumerate() {
        grid.tell(hop, PACE as f32);
        let hits = [hop.kick, hop.snare, hop.hat, hop.note].map(|h| h.is_some());
        form.update(
            &hop.level,
            &hop.flux,
            &hop.classes,
            hits,
            hop.live,
            grid.heard(),
            PACE as f32,
        );
        scribe.keep(Hop {
            flux: hop.flux,
            level: hop.level,
            classes: hop.classes,
            live: hop.live,
        });
        scribe.look((i + 1) as f64 * PACE, &grid, &form, &mut song);
    }
    song
}

/// Where a picture that has the song ahead of it stands after every hop:
/// where the song is known, and elsewhere where the grid hearing it as
/// it plays (`live`) has it.
fn known(song: &Song, live: &[judge::Frame]) -> Vec<judge::Frame> {
    live.iter()
        .map(|&(mut frame)| {
            if let Some(k) = song.at(frame.t) {
                frame.tempo = 60.0 / k.time.period;
                frame.lock = k.time.lock;
                frame.beats = k.time.beats;
                (frame.first, frame.meter) = (k.time.first, k.time.meter);
                (frame.part, frame.drops) = (k.part, k.drops);
            }
            frame
        })
        .collect()
}

/// How many of a song's beats in its first `WARM` seconds (which `time`
/// leaves out) are counted: the F-measure.
fn early(truth: &Truth, frames: &[judge::Frame]) -> f64 {
    const WARM: f64 = 10.0;
    let heard: Vec<f64> = frames
        .windows(2)
        .filter(|w| w[1].beats.fract() < w[0].beats.fract() && w[1].beats > w[0].beats - 0.5 && w[1].t < WARM)
        .map(|w| w[1].t)
        .collect();
    let beats: Vec<f64> = truth.beats.iter().copied().filter(|&t| t < WARM).collect();
    judge::f_measure(&beats, &heard, 0.07)
}

fn kept_of(truth: &Truth, frames: &[judge::Frame]) -> Kept {
    let bars = truth
        .downbeats
        .iter()
        .filter(|&&t| t >= 20.0)
        .map(|&t| {
            let Some(f) = frames.get((t / PACE).round() as usize) else {
                return ' ';
            };
            match (f.beats - f.beats.round()).abs() < 0.2 {
                true => char::from_digit(
                    (f.beats.round() as i64 - f.first as i64).rem_euclid(f.meter as i64) as u32,
                    10,
                )
                .unwrap_or('?'),
                false => '.',
            }
        })
        .collect();
    let beats = truth
        .beats
        .iter()
        .filter(|&&t| t >= 10.0)
        .filter_map(|&t| frames.get((t / PACE).round() as usize))
        .map(|f| char::from_digit((f.beats.fract() * 10.0) as u32, 10).unwrap_or('?'))
        .collect();
    Kept {
        beats,
        time: judge::time(truth, frames),
        meter: truth.meter,
        heard_meter: frames.last().map_or(4, |f| f.meter),
        bars,
    }
}

/// A line of the table: how the grid kept time with `of`, on average.
fn beats_row(name: &str, of: &[&Kept]) {
    let n = of.len().max(1) as f64;
    let mean = |f: &dyn Fn(&judge::Time) -> f64| of.iter().map(|k| f(&k.time)).sum::<f64>() / n;
    let share = |f: &dyn Fn(&Kept) -> bool| 100.0 * of.iter().filter(|k| f(k)).count() as f64 / n;
    let at = |k: &Kept, by: f32| (k.time.tempo / (k.time.true_tempo * by) - 1.0).abs() < 0.04;
    let mut holds: Vec<f64> = of.iter().filter_map(|k| k.time.locked).collect();
    holds.sort_by(f64::total_cmp);
    let mut lates: Vec<f64> = of.iter().map(|k| k.time.late).collect();
    lates.sort_by(f64::total_cmp);
    println!(
        "{name:19} {:4} | {:5.1} {:5.1} | {:4.0} {:4.0} {:4.0} {:4.0} {:4.0} | {:4.0}% {:4.0}% | {:4.1} s {:3.0}% | {:+4.0} ms",
        of.len(),
        100.0 * mean(&|t| t.beats),
        100.0 * mean(&|t| t.best.0),
        share(&|k| at(k, 1.0)),
        share(&|k| at(k, 2.0)),
        share(&|k| at(k, 0.5)),
        share(&|k| at(k, 1.5) || at(k, 0.75)),
        share(&|k| at(k, 2.0 / 3.0) || at(k, 4.0 / 3.0)),
        share(&|k| k.heard_meter == k.meter),
        100.0 * mean(&|t| t.downbeats),
        holds.get(holds.len() / 2).copied().unwrap_or(0.0),
        100.0 - share(&|k| k.time.locked.is_some()),
        1000.0 * lates.get(lates.len() / 2).copied().unwrap_or(0.0),
    );
}

/// How the grid keeps time with real music: for each style of the Ballroom
/// set, how many of its beats are the music's (the F-measure, as heard and
/// at the best of as heard, twice and half as fast), how often the tempo
/// is the music's or a plain mistake for it, how often the beats to the
/// bar are, how many first beats of bars are found, and how long the grid
/// takes to get hold. Then the same of the band's songs.
///
/// Every other piece is left out, for a grid's numbers to be chosen by
/// the rest: `BUTTERCANDY_HELD` set shows those left out instead.
/// `BUTTERCANDY_EACH` set lists the pieces, `BUTTERCANDY_SETS` names the
/// styles wanted.
/// The RWC popular songs: each one's name, where it is, and where its
/// beats, its sections and its melody are marked.
fn rwc() -> Vec<(String, PathBuf, [PathBuf; 3])> {
    let root = root();
    let marks = root.join("rwc-annotations/01_annotations_preprocessed");
    let mut found = Vec::new();
    for (name, audio) in files(&root.join("rwc-p/RWC-P"), ".wav") {
        let number = name.trim_start_matches("RWC_P");
        let of = [
            marks.join(format!("beats/RWC-P/{name}.csv")),
            root.join(format!(
                "rwc-annotations-archive/AIST_RWC-MDB-P-2001_CHORUS/RM-P{number}.CHORUS.TXT"
            )),
            marks.join(format!("melody/RWC-P/{name}.csv")),
        ];
        if of.iter().all(|m| m.exists()) {
            found.push((name, audio, of));
        }
    }
    found.sort();
    found
}

/// The numbers on each line of a table whose columns `by` parts.
fn table(text: &str, by: char) -> impl Iterator<Item = Vec<f64>> + '_ {
    text.lines().filter_map(move |line| {
        let numbers: Vec<f64> = line.split(by).map_while(|w| w.trim().parse().ok()).collect();
        (numbers.len() >= 2).then_some(numbers)
    })
}

/// Marked sections: a line each, from and to in hundredths of a second
/// and its name in quotes.
fn marked_sections(text: &str) -> Vec<(f64, String)> {
    let line = |line: &str| {
        let mut words = line.splitn(3, char::is_whitespace);
        let from = words.next()?.parse::<f64>().ok()?;
        let _to = words.next()?.parse::<f64>().ok()?;
        Some((from / 100.0, words.next()?.trim().trim_matches('"').to_string()))
    };
    text.lines().filter_map(line).collect()
}

/// How the pitches told with the tune's notes sit against the melody as
/// marked (its pitch every hundredth of a second, 0 where there is none):
/// of the notes told as the melody began one, how many were told at its
/// pitch, an octave or more off it, at another, and at none.
fn sung(told: &[Told], melody: &[f64]) -> judge::Pitches {
    let midi = |hz: f64| 69.0 + 12.0 * (hz / 440.0).log2();
    let at = |t: f64| {
        melody
            .get((t * 100.0).round().max(0.0) as usize)
            .copied()
            .unwrap_or(0.0)
    };
    let mut out = judge::Pitches::default();
    for (i, hop) in told.iter().enumerate() {
        if hop.note.is_none() {
            continue;
        }
        // Where it sounded; the melody a tenth of a second on, and whether
        // it began that note there.
        let t = (i + 1) as f64 * PACE - 0.06;
        let (was, is) = (at(t - 0.08), at(t + 0.1));
        if is <= 0.0 || (was > 0.0 && (midi(was) - midi(is)).abs() < 0.7) {
            continue;
        }
        // (As followed until the next note, or for an eighth of a second.)
        let next = told[i + 1..]
            .iter()
            .take(25)
            .position(|h| h.note.is_some())
            .unwrap_or(25);
        let pitch = told[(i + next).min(told.len() - 1)].pitch as f64;
        let off = pitch - midi(is);
        if pitch <= 0.0 {
            out.untold += 1;
        } else if off.abs() <= 0.7 {
            out.right += 1;
        } else if (off - 12.0 * (off / 12.0).round()).abs() <= 0.7 {
            out.octave += 1;
        } else {
            out.wrong += 1;
        }
    }
    out
}

#[test]
#[ignore = "needs the recordings; prints a table"]
fn real_songs() {
    let every = std::env::var("BUTTERCANDY_EACH").is_ok();
    let held = std::env::var("BUTTERCANDY_HELD").is_ok() as usize;
    let pieces = rwc();
    if pieces.is_empty() {
        println!("rwc-p: not there (looked in {})", root().display());
        return;
    }
    let heard = all_told("rwc-p.told", &pieces, |(name, audio, _)| {
        player::decode(audio, RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
    });
    let work: Vec<_> = pieces
        .iter()
        .zip(&heard)
        .enumerate()
        .filter(|(i, _)| i % 2 == held)
        .map(|(_, w)| w)
        .collect();
    let read = |path: &PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    let scores = each(&work, |((_, _, marks), told)| {
        let beats: Vec<Vec<f64>> = table(&read(&marks[0]), ';').collect();
        let truth = Truth {
            seconds: told.len() as f64 * PACE,
            beats: beats.iter().map(|b| b[0]).collect(),
            downbeats: beats.iter().filter(|b| b[1] == 1.0).map(|b| b[0]).collect(),
            meter: beats.iter().map(|b| b[1] as usize).max().unwrap_or(4),
            ..Truth::default()
        };
        let sections = marked_sections(&read(&marks[1]));
        let melody: Vec<f64> = table(&read(&marks[2]), ';').map(|m| m[1]).collect();
        let (frames, _) = replay(told);
        let ahead = known(&surveyed(told), &frames);
        (
            kept(&truth, told),
            judge::parts(&sections, truth.seconds, &frames),
            sung(told, &melody),
            (
                kept_of(&truth, &ahead),
                judge::parts_told_by(&sections, truth.seconds, &ahead, (-3.0, 3.0)),
                early(&truth, &frames),
                early(&truth, &ahead),
            ),
        )
    });
    println!(
        "                         | beats F     | tempo, % of pieces at       | right, %    | hold         | late"
    );
    println!("                  pieces |  as is best |   x1   x2  x.5 3:2,3:4 2:3,4:3 | meter bar 1 | after never |");
    beats_row("rwc-p", &scores.iter().map(|s| &s.0).collect::<Vec<_>>());
    beats_row("rwc-p, known ahead", &scores.iter().map(|s| &s.3.0).collect::<Vec<_>>());
    let n = scores.len().max(1) as f64;
    let ahead = |f: &dyn Fn(&judge::Parts) -> f64| scores.iter().map(|s| f(&s.3.1)).sum::<f64>() / n;
    println!(
        "known ahead (a file, heard through when it is loaded): of the beats in a song's first ten seconds {:.0}% are counted (F), where hearing it as it plays counts {:.0}%; \
         of its changes of part {:.0}% are told within 3 s either side, of those told {:.0}% are changes, told {:+.1} s after",
        100.0 * scores.iter().map(|s| s.3.3).sum::<f64>() / n,
        100.0 * scores.iter().map(|s| s.3.2).sum::<f64>() / n,
        100.0 * ahead(&|p| p.changes_f().0),
        100.0 * ahead(&|p| p.changes_f().1),
        ahead(&|p| p.late),
    );
    let mean = |f: &dyn Fn(&judge::Parts) -> f64| scores.iter().map(|s| f(&s.1)).sum::<f64>() / n;
    println!(
        "the form, a song on average: of its changes of part {:.0}% told, of those told {:.0}% are changes (F {:.1}), told {:+.1} s after; \
         every two moments of one part told as one {:.0}%, of those told as one {:.0}% are (F {:.1}); {:.1} parts told where {:.1} are marked, {:.1} changes told where {:.1} are; by chance {:.1} changes found not {:.1}, and {:.0}% of two moments of one part",
        100.0 * mean(&|p| p.changes_f().0),
        100.0 * mean(&|p| p.changes_f().1),
        100.0 * mean(&|p| p.changes_f().2),
        mean(&|p| p.late),
        100.0 * mean(&|p| p.same.1),
        100.0 * mean(&|p| p.same.0),
        100.0 * mean(&|p| p.same_f()),
        mean(&|p| p.told as f64),
        mean(&|p| p.there as f64),
        mean(&|p| (p.found + p.stray) as f64),
        mean(&|p| p.changes as f64),
        mean(&|p| p.by_chance),
        mean(&|p| p.found as f64),
        100.0 * mean(&|p| p.one_part),
    );
    let mut tune = judge::Pitches::default();
    for (_, _, s, _) in &scores {
        tune.right += s.right;
        tune.octave += s.octave;
        tune.wrong += s.wrong;
        tune.untold += s.untold;
    }
    let of = |n: usize| 100.0 * n as f64 / tune.all().max(1) as f64;
    println!(
        "the pitch of a note told as the singer begins one, of {}: the singer's {:.0}%, an octave off it {:.0}%, another {:.0}%, none {:.0}%",
        tune.all(),
        of(tune.right),
        of(tune.octave),
        of(tune.wrong),
        of(tune.untold)
    );
    if every {
        for (w, (k, p, s, a)) in work.iter().zip(&scores) {
            println!(
                "    {:9} F {:5.1} (best {:5.1} at x{}), tempo {:6.1} of {:6.1}, bar 1 {:3.0}% | changes {:2} of {:2}, {:2} more, {:+5.1} s; same {:3.0}/{:3.0}; parts {:2} of {:2} | sung {:3} of {:3} | ahead: F {:5.1}, bar 1 {:3.0}%, first 10 s {:3.0} (live {:3.0})",
                w.0.0,
                100.0 * k.time.beats,
                100.0 * k.time.best.0,
                k.time.best.1,
                k.time.tempo,
                k.time.true_tempo,
                100.0 * k.time.downbeats,
                p.found,
                p.changes,
                p.stray,
                p.late,
                100.0 * p.same.1,
                100.0 * p.same.0,
                p.told,
                p.there,
                s.right,
                s.all(),
                100.0 * a.0.time.beats,
                100.0 * a.0.time.downbeats,
                100.0 * a.3,
                100.0 * a.2,
            );
        }
    }
}

/// Whether a grid told a song's first minute backwards counts the beats
/// a grid told it forwards does: how far apart the two have each beat of
/// the song's 20th to 45th second.
#[test]
#[ignore = "a measurement, on recordings that are not in the repository"]
fn back_evidence() {
    let pieces = rwc();
    let heard = all_told("rwc-p.told", &pieces, |(name, audio, _)| {
        player::decode(audio, RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
    });
    let crossings = |hops: &mut dyn Iterator<Item = &Told>| {
        let mut grid = Grid::new();
        let (mut last, mut out) = (0.0f64, Vec::new());
        for (i, hop) in hops.enumerate() {
            grid.tell(hop, PACE as f32);
            let now = grid.heard();
            if now.floor() > last.floor() {
                let f = (now.floor() - last) / (now - last).max(1e-9);
                out.push((i as f64 + f) * PACE);
            }
            last = now;
        }
        out
    };
    let mut all = Vec::new();
    for (i, told) in heard.iter().enumerate().filter(|(i, _)| i % 2 == 0) {
        let n = told.len().min((60.0 / PACE) as usize);
        let forth = crossings(&mut told[..n].iter());
        let back: Vec<f64> = crossings(&mut told[..n].iter().rev())
            .iter()
            .map(|r| n as f64 * PACE - r)
            .collect();
        let mut off: Vec<f64> = Vec::new();
        let mut beats = 0;
        for w in forth.windows(2).filter(|w| (20.0..45.0).contains(&w[0])) {
            beats += 1;
            let near = back.iter().map(|b| b - w[0]).min_by(|a, b| a.abs().total_cmp(&b.abs()));
            off.extend(near.filter(|d| d.abs() < 0.25 * (w[1] - w[0])));
        }
        off.sort_by(f64::total_cmp);
        let mid = off.get(off.len() / 2).copied().unwrap_or(f64::NAN);
        let spread = off.get(off.len() * 9 / 10).copied().unwrap_or(f64::NAN)
            - off.get(off.len() / 10).copied().unwrap_or(f64::NAN);
        println!(
            "{:9} {:3} of {:3} beats near one counted backwards, {:+4.0} ms off (the middle 80% within {:3.0} ms)",
            pieces[i].0,
            off.len(),
            beats,
            1000.0 * mid,
            1000.0 * spread
        );
        if off.len() * 2 > beats {
            all.push(mid);
        }
    }
    all.sort_by(f64::total_cmp);
    println!(
        "of {} songs: {:+.0} ms in the middle, {:+.0} to {:+.0} ms for the middle 80%",
        all.len(),
        1000.0 * all[all.len() / 2],
        1000.0 * all[all.len() / 10],
        1000.0 * all[all.len() * 9 / 10]
    );
}

/// Each beat of a piece as the grid counted it: when it began, and what
/// was heard in it: how loud each band was (bels), how much new sound
/// each had, how many kicks, snares, hats and notes, and how much of each
/// note of the scale.
fn beat_sums(told: &[Told]) -> Vec<(f64, [f32; 26])> {
    let mut grid = Grid::new();
    let mut out: Vec<(f64, [f32; 26])> = Vec::new();
    let (mut sum, mut hops, mut beat, mut from) = ([0.0f32; 26], 0.0f32, i64::MIN, 0.0);
    let mut loudest = 0.0f32;
    for (i, hop) in told.iter().enumerate() {
        grid.tell(hop, PACE as f32);
        let now = grid.beats().floor() as i64;
        if now != beat {
            if hops >= 4.0 {
                let mut f = [0.0f32; 26];
                loudest = sum[..5].iter().map(|e| e / hops).fold(loudest, f32::max);
                let floor = loudest.max(1e-12).log10() - 3.5;
                for b in 0..5 {
                    f[b] = (sum[b] / hops).max(1e-20).log10().max(floor) - floor;
                    f[5 + b] = (1.0 + 20.0 * sum[5 + b] / hops).ln();
                }
                for v in 0..4 {
                    f[10 + v] = sum[10 + v].sqrt();
                }
                let size = sum[14..].iter().map(|c| c * c).sum::<f32>().sqrt().max(1e-12);
                for c in 0..12 {
                    f[14 + c] = sum[14 + c] / size;
                }
                out.push((from, f));
            }
            (sum, hops, beat, from) = ([0.0; 26], 0.0, now, (i + 1) as f64 * PACE);
        }
        if !hop.live {
            continue;
        }
        let shared = hop.classes.iter().sum::<f32>() / 12.0;
        for b in 0..5 {
            sum[b] += hop.level[b] * hop.level[b];
            sum[5 + b] += hop.flux[b];
        }
        for (v, hit) in [hop.kick, hop.snare, hop.hat, hop.note].iter().enumerate() {
            sum[10 + v] += hit.is_some() as u8 as f32;
        }
        for c in 0..12 {
            sum[14 + c] += (hop.classes[c] - shared).max(0.0);
        }
        hops += 1.0;
    }
    out
}

/// What tells where a song goes from one part to another: for several
/// ways of weighing the beats before a moment against those after it, how
/// many of the marked changes are among the moments it weighs as most
/// unlike (as many as there are changes, eight beats apart at the least,
/// within three seconds), and how many would be by chance.
#[test]
#[ignore = "needs the recordings; prints a table"]
fn form_evidence() {
    let pieces = rwc();
    let heard = all_told("rwc-p.told", &pieces, |(name, audio, _)| {
        player::decode(audio, RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
    });
    let held = std::env::var("BUTTERCANDY_HELD").is_ok() as usize;
    let work: Vec<_> = pieces
        .iter()
        .zip(&heard)
        .enumerate()
        .filter(|(i, _)| i % 2 == held)
        .map(|(_, w)| w)
        .collect();
    let songs = each(&work, |((_, _, marks), told)| {
        let sections = marked_sections(&std::fs::read_to_string(&marks[1]).unwrap_or_default());
        let changes: Vec<f64> = sections
            .windows(2)
            .filter(|w| w[0].1 != w[1].1)
            .map(|w| w[1].0)
            .collect();
        (beat_sums(told), changes, told.len() as f64 * PACE)
    });
    // Which of the sums count, and how much: levels, new sound, hits, notes.
    let weights: [(&str, [f32; 4]); 9] = [
        ("levels", [1.0, 0.0, 0.0, 0.0]),
        ("new sound", [0.0, 1.0, 0.0, 0.0]),
        ("hits", [0.0, 0.0, 1.0, 0.0]),
        ("notes", [0.0, 0.0, 0.0, 1.0]),
        ("levels+new", [1.0, 1.0, 0.0, 0.0]),
        ("levels+new+hits", [1.0, 1.0, 1.0, 0.0]),
        ("levels+notes", [1.0, 0.0, 0.0, 1.0]),
        ("all", [1.0, 1.0, 1.0, 1.0]),
        ("all, notes x2", [1.0, 1.0, 1.0, 2.0]),
    ];
    // How many beats before and after the moment are weighed.
    let spans = [(8usize, 4usize), (8, 8), (16, 4), (16, 8), (12, 6), (8, 2), (16, 2)];
    // How many of the most unlike moments are taken: as many as there are
    // changes (0), or this many.
    let take: usize = std::env::var("BUTTERCANDY_TAKE")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(0);
    println!(
        "{:18} {}",
        "",
        spans.map(|(b, a)| format!("{b:>2} before, {a:>2} after")).join(" | ")
    );
    for (name, w) in weights {
        let mut row = format!("{name:18}");
        for (before, after) in spans {
            let (mut found, mut chance, mut all) = (0.0, 0.0, 0.0);
            for (beats, changes, seconds) in &songs {
                let weight =
                    |i: usize| w[[0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 2, 2][i.min(13)].max((i >= 14) as usize * 3)];
                let mean = |from: usize, to: usize| {
                    let mut m = [0.0f32; 26];
                    for (_, f) in &beats[from..to] {
                        for (m, f) in m.iter_mut().zip(f) {
                            *m += f / (to - from) as f32;
                        }
                    }
                    m
                };
                let mut unlike: Vec<(f32, f64)> = (before..beats.len().saturating_sub(after))
                    .map(|b| {
                        let (a, z) = (mean(b - before, b), mean(b, b + after));
                        let d: f32 = (0..26).map(|i| weight(i) * (a[i] - z[i]) * (a[i] - z[i])).sum();
                        (d, beats[b].0)
                    })
                    .collect();
                // The most unlike first; each taken unless one within
                // eight beats of it was.
                let times: Vec<f64> = unlike.iter().map(|u| u.1).collect();
                unlike.sort_by(|a, b| b.0.total_cmp(&a.0));
                let mut picked: Vec<f64> = Vec::new();
                for (_, t) in unlike {
                    let near = |p: &f64| {
                        let (i, j) = (times.partition_point(|x| x < p), times.partition_point(|x| *x < t));
                        i.abs_diff(j) < 8
                    };
                    let most = if take > 0 { take } else { changes.len() };
                    if picked.len() < most && !picked.iter().any(near) {
                        picked.push(t);
                    }
                }
                // (Of those picked, how many are changes.)
                let hits = |picked: &[f64]| {
                    picked
                        .iter()
                        .filter(|p| changes.iter().any(|c| (**p - c).abs() <= 3.0))
                        .count()
                };
                found += hits(&picked) as f64;
                for later in [17.0, 23.0, 31.0] {
                    let moved: Vec<f64> = picked.iter().map(|t| (t + later) % seconds).collect();
                    chance += hits(&moved) as f64 / 3.0;
                }
                all += picked.len() as f64;
            }
            row += &format!(" {:5.1}% ({:4.1}%)    |", 100.0 * found / all, 100.0 * chance / all);
        }
        println!("{row}");
    }
}

#[test]
#[ignore = "needs the recordings; prints a table"]
fn real_beats() {
    let every = std::env::var("BUTTERCANDY_EACH").is_ok();
    let held = std::env::var("BUTTERCANDY_HELD").is_ok() as usize;
    let only = std::env::var("BUTTERCANDY_SETS").unwrap_or_default();
    let pieces = ballroom();
    if pieces.is_empty() {
        println!("ballroom: not there (looked in {})", root().display());
    }
    let heard = all_told("ballroom.told", &pieces, |(_, name, audio, _)| {
        player::decode(audio, RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
    });
    let work: Vec<_> = pieces
        .iter()
        .zip(&heard)
        .enumerate()
        .filter(|(i, _)| i % 2 == held)
        .map(|(_, w)| w)
        .collect();
    let scores = each(&work, |((_, _, _, marks), told)| {
        let (beats, downbeats, meter) = marked_beats(&std::fs::read_to_string(marks).unwrap_or_default());
        let truth = Truth {
            seconds: told.len() as f64 * PACE,
            beats,
            downbeats,
            meter,
            ..Truth::default()
        };
        kept(&truth, told)
    });
    println!(
        "                         | beats F     | tempo, % of pieces at       | right, %    | hold         | late"
    );
    println!("style             pieces |  as is best |   x1   x2  x.5 3:2,3:4 2:3,4:3 | meter bar 1 | after never |");
    let mut styles: Vec<&str> = work.iter().map(|w| w.0.0).collect();
    styles.dedup();
    styles.push("all");
    for style in styles {
        if !only.is_empty() && !only.split(',').any(|o| o == style) {
            continue;
        }
        let of: Vec<_> = work
            .iter()
            .zip(&scores)
            .filter(|(w, _)| style == "all" || w.0.0 == style)
            .collect();
        beats_row(style, &of.iter().map(|(_, k)| *k).collect::<Vec<_>>());
        if every && style != "all" {
            for (w, k) in &of {
                let t = &k.time;
                println!(
                    "    {:38} in {}, heard in {}: F {:5.1} (best {:5.1} at x{}), tempo {:6.1} of {:6.1}, bars {}\n        {}",
                    w.0.1,
                    k.meter,
                    k.heard_meter,
                    100.0 * t.beats,
                    100.0 * t.best.0,
                    t.best.1,
                    t.tempo,
                    t.true_tempo,
                    k.bars,
                    k.beats
                );
            }
        }
    }
    // The band's songs, by the same grid.
    let songs: Vec<Track> = super::band::SONGS.iter().map(|name| super::band::song(name)).collect();
    let heard = all_told("band.told", &songs, |song| song.audio.clone());
    println!("song      | beats F  at best | tempo heard / true | meter | bar 1 | hold after | late by | bars");
    let (mut beats, mut firsts, mut counted) = (0.0, 0.0, 0);
    for (song, told) in songs.iter().zip(&heard) {
        let k = kept(&song.truth, told);
        let t = &k.time;
        if song.truth.beats.is_empty() {
            println!("{:9} | no beat: hold {:.2} on average", song.name, t.lock);
            continue;
        }
        println!(
            "{:9} | {:6.1}   {:6.1}  | {:8.1} / {:5.1}   | {} / {} | {:4.0}% | {:>10} | {:+4.0} ms | {}",
            song.name,
            100.0 * t.beats,
            100.0 * t.best.0,
            t.tempo,
            t.true_tempo,
            k.heard_meter,
            k.meter,
            100.0 * t.downbeats,
            t.locked.map_or("never".into(), |s| format!("{s:.1} s")),
            1000.0 * t.late,
            &k.bars[..k.bars.len().min(60)]
        );
        if every {
            println!("        {}", k.beats);
        }
        beats += t.beats;
        firsts += t.downbeats;
        counted += 1;
    }
    println!(
        "mean      | {:6.1}            |                    |       | {:4.0}%",
        100.0 * beats / counted as f64,
        100.0 * firsts / counted as f64
    );
    // How long after it sounds each voice is told (what `WAITS` should
    // say), to the hop: over all the songs, the middle one and the
    // quarters either side.
    for (v, name) in judge::VOICES.iter().enumerate() {
        let mut lates = Vec::new();
        for (song, told) in songs.iter().zip(&heard) {
            let t = &song.truth;
            let truth: Vec<f64> = match v {
                0 => t.kicks.iter().map(|h| h.0).collect(),
                1 => t.snares.iter().map(|h| h.0).collect(),
                2 => t.hats.iter().map(|h| h.0).collect(),
                _ => t.tune.iter().map(|h| h.0).collect(),
            };
            for (i, hop) in told.iter().enumerate() {
                if [hop.kick, hop.snare, hop.hat, hop.note][v].is_none() {
                    continue;
                }
                let at = (i + 1) as f64 * PACE;
                let j = truth.partition_point(|&x| x < at);
                let late = j
                    .checked_sub(1)
                    .and_then(|j| truth.get(j))
                    .map(|x| at - x)
                    .filter(|&late| late < 0.09);
                lates.extend(late);
            }
        }
        lates.sort_by(f64::total_cmp);
        let q = |f: f64| {
            1000.0
                * lates
                    .get((f * lates.len().saturating_sub(1) as f64) as usize)
                    .copied()
                    .unwrap_or(0.0)
        };
        println!(
            "{name:5} told {:3.0} ms after it sounds ({:.0} to {:.0}), of {} hits",
            q(0.5),
            q(0.25),
            q(0.75),
            lates.len()
        );
    }
}

/// What tells a beat from the place halfway between two: for each thing
/// heard that might, in how many of the Ballroom pieces there is more of
/// it on the music's beats than between them; and the same in only the
/// pieces where all the new sound together says the wrong one.
#[test]
#[ignore = "needs the recordings; prints a table"]
fn beat_evidence() {
    let pieces = ballroom();
    let heard = all_told("ballroom.told", &pieces, |(_, name, audio, _)| {
        player::decode(audio, RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
    });
    const NAMES: [&str; 20] = [
        "all new sound",
        "new 30-150",
        "new 150-400",
        "new 400-1200",
        "new 1200-3500",
        "new 3500-14k",
        "loud 30-150",
        "kick",
        "snare",
        "hat",
        "note",
        "chord told",
        "tones 100 ms",
        "tones 200 ms",
        "tones 300 ms",
        "bass moves",
        "kick+snare",
        "loud 150-400",
        "low rise wide",
        "tones 200 flat",
    ];
    let work: Vec<_> = pieces.iter().zip(&heard).collect();
    let votes = each(&work, |((_, _, _, marks), told)| {
        let (beats, firsts, meter) = marked_beats(&std::fs::read_to_string(marks).unwrap_or_default());
        let n = told.len();
        let at = |t: f64| ((t / PACE).round() as usize).min(n.saturating_sub(1));
        // Each thing, hop by hop.
        let mut curves = vec![vec![0.0f32; n]; NAMES.len()];
        let mut peaks = [0.0f32; 5];
        let mut bass = (0.0f32, 0.0f32);
        let tone = |i: usize| {
            let c = told[i].classes;
            let mean = c.iter().sum::<f32>() / 12.0;
            c.map(|x| (x - mean).max(0.0))
        };
        let flat = |i: usize| told[i].classes;
        for i in 0..n {
            let h = &told[i];
            for b in 0..5 {
                peaks[b] = h.level[b].max(peaks[b] * (-(PACE as f32) * 0.5).exp());
                let rise = (1.0 + 4.0 * h.flux[b] / peaks[b].max(1e-4)).ln();
                curves[1 + b][i] = rise;
                curves[0][i] += [1.0, 0.6, 0.8, 0.8, 0.6][b] * rise;
            }
            curves[6][i] = h.level[0] / peaks[0].max(1e-4);
            curves[17][i] = h.level[1] / peaks[1].max(1e-4);
            curves[7][i] = h.kick.unwrap_or(0.0);
            curves[8][i] = h.snare.unwrap_or(0.0);
            curves[9][i] = h.hat.unwrap_or(0.0);
            curves[10][i] = h.note.unwrap_or(0.0);
            curves[16][i] = h.kick.unwrap_or(0.0) + h.snare.unwrap_or(0.0);
            if let Some(ago) = h.chord {
                let j = i.saturating_sub((ago as f64 / PACE) as usize);
                curves[11][j] += 1.0;
            }
            // The bass moving to another note.
            if h.bass > 0.0 {
                if bass.0 > 0.0 && (h.bass / bass.0).log2().abs() > 0.07 {
                    bass.1 = h.bass;
                }
                if bass.1 > 0.0 && (h.bass / bass.1).log2().abs() < 0.03 && (h.bass / bass.0).log2().abs() > 0.07 {
                    curves[15][i] = 1.0;
                    bass.0 = h.bass;
                }
                if bass.0 == 0.0 {
                    bass.0 = h.bass;
                }
            }
        }
        for (c, stretch, which) in [(12, 20usize, 0), (13, 40, 0), (14, 60, 0), (19, 40, 1)] {
            for (i, curve) in curves[c]
                .iter_mut()
                .enumerate()
                .take(n.saturating_sub(stretch))
                .skip(stretch)
            {
                let (mut new, mut all) = (0.0, 0.0);
                let mut sums = [[0.0f32; 12]; 2];
                for j in 0..stretch {
                    let (a, b) = if which == 0 {
                        (tone(i + j), tone(i - 1 - j))
                    } else {
                        (flat(i + j), flat(i - 1 - j))
                    };
                    for k in 0..12 {
                        sums[0][k] += a[k];
                        sums[1][k] += b[k];
                    }
                }
                for k in 0..12 {
                    new += (sums[0][k] - sums[1][k]).max(0.0);
                    all += sums[0][k] + sums[1][k];
                }
                *curve = if all > 1e-9 { new / all } else { 0.0 };
            }
        }
        // (The low end's loudness, later against earlier: a slow rise.)
        for i in 20..n.saturating_sub(20) {
            let later: f32 = (0..20).map(|j| told[i + j].level[0]).sum();
            let earlier: f32 = (0..20).map(|j| told[i - 1 - j].level[0]).sum();
            curves[18][i] = (later - earlier).max(0.0) / (later + earlier).max(1e-6);
        }
        // How much of each on the beats, and between them; and on each
        // beat of the bar.
        let mut out = [(0.0f32, 0.0f32); 20];
        let mut bar = [[0.0f32; 4]; 20];
        for w in beats.windows(2).filter(|w| w[0] >= 5.0) {
            let first = firsts.partition_point(|&f| f <= w[0] + 0.01);
            let place = first.checked_sub(1).map(|f| {
                beats
                    .iter()
                    .filter(|&&b| b > firsts[f] + 0.01 && b <= w[0] + 0.01)
                    .count()
            });
            for (which, t) in [(0, w[0]), (1, 0.5 * (w[0] + w[1]))] {
                for (c, curve) in curves.iter().enumerate() {
                    // (Each as late as it is told, and a little either side.)
                    let (from, to) = match c {
                        0..=5 => (t + 0.02, t + 0.08),
                        6 | 17 => (t + 0.06, t + 0.16),
                        7..=10 | 16 => (t - 0.02, t + 0.10),
                        11 | 15 => (t - 0.08, t + 0.12),
                        _ => (t, t + 0.09),
                    };
                    let most = curve[at(from)..=at(to)].iter().cloned().fold(0.0, f32::max);
                    if which == 0 {
                        out[c].0 += most
                    } else {
                        out[c].1 += most
                    }
                    if let Some(place) = place.filter(|&p| which == 0 && p < 4) {
                        bar[c][place] += most;
                    }
                }
            }
        }
        (out, bar, meter)
    });
    let bars: Vec<([[f32; 4]; 20], usize)> = votes.iter().map(|v| (v.1, v.2)).collect();
    let votes: Vec<[(f32, f32); 20]> = votes.iter().map(|v| v.0).collect();
    let wrong: Vec<bool> = votes.iter().map(|v| v[0].0 <= v[0].1).collect();
    println!(
        "{:16} | on the beat in, % of pieces | of the {} where all new sound is wrong | on : between",
        "",
        wrong.iter().filter(|w| **w).count()
    );
    for (c, name) in NAMES.iter().enumerate() {
        let share = |of: &dyn Fn(usize) -> bool| {
            let (mut right, mut all, mut none) = (0, 0, 0);
            for (_, v) in votes.iter().enumerate().filter(|(i, _)| of(*i)) {
                all += 1;
                if v[c].0 + v[c].1 <= 0.0 {
                    none += 1;
                } else if v[c].0 > v[c].1 {
                    right += 1;
                }
            }
            (
                100.0 * right as f64 / (all - none).max(1) as f64,
                100.0 * none as f64 / all.max(1) as f64,
            )
        };
        let (every, quiet) = share(&|_| true);
        let (hard, _) = share(&|i| wrong[i]);
        let mut ratios: Vec<f32> = votes.iter().filter(|v| v[c].1 > 0.0).map(|v| v[c].0 / v[c].1).collect();
        ratios.sort_by(f32::total_cmp);
        println!(
            "{name:16} | {every:5.0}% (none of it in {quiet:2.0}%)  | {hard:5.0}%                               | {:.2}",
            ratios.get(ratios.len() / 2).copied().unwrap_or(0.0)
        );
    }
    // Which beat of the bar has the most of each: in how many pieces it
    // is the first (or the second, third, fourth), and how much of it
    // each has on average, beside the first.
    for meter in [4usize, 3] {
        let of: Vec<&[[f32; 4]; 20]> = bars.iter().filter(|b| b.1 == meter).map(|b| &b.0).collect();
        println!(
            "in {meter} ({} pieces)   | most on beat 1, 2, 3{} (% of pieces) | as much on each, beside the first",
            of.len(),
            if meter == 4 { ", 4" } else { "" }
        );
        for (c, name) in NAMES.iter().enumerate() {
            let mut most = [0usize; 4];
            let mut share = [0.0f32; 4];
            let mut counted = 0;
            for b in &of {
                let b = &b[c][..meter];
                let total: f32 = b.iter().sum();
                if total <= 0.0 {
                    continue;
                }
                counted += 1;
                let best = (0..meter).max_by(|&x, &y| b[x].total_cmp(&b[y])).unwrap_or(0);
                most[best] += 1;
                for (s, v) in share.iter_mut().zip(b) {
                    *s += v / total;
                }
            }
            let n = counted.max(1) as f32;
            let pct: Vec<String> = most[..meter]
                .iter()
                .map(|&m| format!("{:3.0}", 100.0 * m as f32 / n))
                .collect();
            let rel: Vec<String> = share[..meter]
                .iter()
                .map(|&s| format!("{:.2}", s / share[0].max(1e-9)))
                .collect();
            println!("{name:16} | {:19} | {}", pct.join(" "), rel.join(" "));
        }
        // Some of them together: each as its share on each beat, times a
        // weight (and the snare's as a backbeat: on the second and
        // fourth, not the first and third).
        let mixes: [(&str, &[(usize, f32)]); 8] = [
            ("low + tones", &[(1, 1.0), (14, 1.0)]),
            ("low + 2 tones", &[(1, 1.0), (14, 2.0)]),
            ("low+tones+kick", &[(1, 1.0), (14, 1.0), (7, 0.5)]),
            ("... + backbeat", &[(1, 1.0), (14, 1.0), (7, 0.5), (8, -0.5)]),
            ("... + chord", &[(1, 1.0), (14, 1.0), (7, 0.5), (8, -0.5), (11, 0.3)]),
            ("... + all", &[(1, 1.0), (14, 1.0), (7, 0.5), (8, -0.5), (0, 1.0)]),
            ("low,tones,loud", &[(1, 1.0), (14, 1.5), (6, 1.0), (8, -0.5)]),
            ("wide,tones,kick", &[(18, 1.0), (14, 1.5), (7, 0.5), (8, -0.5)]),
        ];
        for (name, mix) in mixes {
            let mut most = [0usize; 4];
            for b in &of {
                let mut score = [0.0f32; 4];
                for &(c, weight) in mix {
                    let total: f32 = b[c][..meter].iter().sum::<f32>().max(1e-9);
                    for k in 0..meter {
                        score[k] += match (c, weight < 0.0, meter) {
                            (8, true, 4) => {
                                -weight * (b[c][(k + 1) % 4] + b[c][(k + 3) % 4] - b[c][k] - b[c][(k + 2) % 4]) / total
                            }
                            (_, true, _) => 0.0,
                            _ => weight * b[c][k] / total,
                        };
                    }
                }
                most[(0..meter).max_by(|&x, &y| score[x].total_cmp(&score[y])).unwrap_or(0)] += 1;
            }
            let pct: Vec<String> = most[..meter]
                .iter()
                .map(|&m| format!("{:3.0}", 100.0 * m as f32 / of.len().max(1) as f32))
                .collect();
            println!("{name:16} | {}", pct.join(" "));
        }
    }
}

#[test]
fn marked_hits_are_read() {
    let (beats, firsts, meter) = marked_beats("0.19 3\n0.85 1\n1.47 2\n\n2.08 3\n2.68 1\n");
    assert_eq!((beats.len(), firsts, meter), (5, vec![0.85, 2.68], 3));
    let event = "<pitch>0</pitch>\n<onsetSec>0.08585</onsetSec>\n<instrument>HH</instrument>";
    assert_eq!(between(event, "onsetSec"), Some("0.08585"));
    assert_eq!(between(event, "instrument"), Some("HH"));
    assert_eq!(between(event, "offsetSec"), None);
    let all = each(&[1, 2, 3, 4, 5], |n| n * n);
    assert_eq!(all, [1, 4, 9, 16, 25]);
    let one = Onsets {
        firm: 4,
        caught: 2,
        matched: 2,
        stray: 2,
        lag: 30.0,
        spread: 4.0,
    };
    let two = Onsets {
        firm: 4,
        caught: 4,
        matched: 6,
        stray: 0,
        lag: 50.0,
        spread: 8.0,
    };
    let both = together(&[one, two]);
    assert_eq!((both.firm, both.caught, both.matched, both.stray), (8, 6, 8, 2));
    assert!((both.lag - 45.0).abs() < 1e-9 && (both.spread - 7.0).abs() < 1e-9);
}
