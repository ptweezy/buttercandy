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
//! `BUTTERCANDY_PLACES=even` (or `odd`) only the drum recordings at such
//! places in their set's list (the first is at 0), so that something can be
//! chosen on one half and heard on the other,
//! `BUTTERCANDY_EACH=1` prints every recording's own line, and
//! `BUTTERCANDY_FPS` is the display's frame rate (60 if not given).
//! `BUTTERCANDY_CAPTURE=<condition>` hears every recording as it would
//! reach the analyzer through a microphone or system audio (capture.rs
//! names the conditions; what is kept of it, `Cache` says).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::analysis::{Analysis, PACE};
use super::band::{RATE, Track, Truth};
use super::capture;
use super::feel::{Feel, Kind};
use super::form::Form;
use super::grid::{Grid, Told};
use super::judge::{self, Onsets};
use super::looks::{Look, WIDTH};
use super::player;
use super::ring::Tap;
use super::scores;
use super::survey::{Scribe, Song};
use super::whole;

/// How hard a marked hit counts as struck: one that must be heard, and one
/// that may be (a ghost note, a pedaled hat).
pub(super) const HARD: f32 = 1.0;
pub(super) const SOFT: f32 = 0.2;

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

pub(super) fn files(dir: &Path, ending: &str) -> Vec<(String, PathBuf)> {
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

/// The recordings of a set of drums that are to be heard: those there are,
/// or with `BUTTERCANDY_PLACES` the half of them it names.
pub(super) fn wanted(set: &'static str) -> Vec<Piece> {
    let odd = match std::env::var("BUTTERCANDY_PLACES").as_deref() {
        Err(_) | Ok("") => None,
        Ok("even") => Some(0),
        Ok("odd") => Some(1),
        Ok(other) => panic!("BUTTERCANDY_PLACES={other}: even or odd"),
    };
    let half = |(i, piece)| odd.is_none_or(|odd| i % 2 == odd).then_some(piece);
    pieces(set).into_iter().enumerate().filter_map(half).collect()
}

/// The text between `<tag>` and `</tag>`.
pub(super) fn between<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let from = text.find(&format!("<{tag}>"))? + tag.len() + 2;
    let to = text[from..].find(&format!("</{tag}>"))?;
    Some(text[from..from + to].trim())
}

impl Piece {
    /// The hits marked in it.
    pub(super) fn truth(&self) -> Truth {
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
            notes: Vec::new(),
        })
    }
}

/// Do `work` on each of `items`, on every core at once (or on
/// `BUTTERCANDY_AT_ONCE` at most, where memory is short); the results in
/// the items' order.
pub fn each<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = Mutex::new(0usize);
    let done = Mutex::new(Vec::new());
    let most = std::env::var("BUTTERCANDY_AT_ONCE").ok().and_then(|n| n.parse().ok());
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(most.unwrap_or(usize::MAX))
        .max(1);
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

pub(super) fn cell(o: &Onsets) -> String {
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
    let fps: f32 = std::env::var("BUTTERCANDY_FPS")
        .ok()
        .and_then(|r| r.parse().ok())
        .unwrap_or(60.0);
    drums_scored("real_drums", "", |_, track| Some(judge::listen(track, fps)));
}

/// Each set's drums scored: the hits `hear` tells of each recording (none,
/// if it has nothing to tell of it) against the hits marked in it. A line
/// for each set, and with `BUTTERCANDY_EACH` one for each recording. Its
/// rows (scores.rs) are kept as `test`'s, and where that hears the same
/// recordings more than one `way`, each way's as a set's own: "idmt/given".
pub(super) fn drums_scored(test: &str, way: &str, hear: impl Fn(&Piece, &Track) -> Option<judge::Heard> + Sync) {
    let only = std::env::var("BUTTERCANDY_SETS").unwrap_or_default();
    let every = std::env::var("BUTTERCANDY_EACH").is_ok();
    println!(
        "for each drum, of its hits the share heard / of those heard the share that were hits (as %), F, then how long after a hit it is told and how far that varies (ms)"
    );
    for set in SETS {
        if !only.is_empty() && !only.split(',').any(|o| o == set) {
            continue;
        }
        let pieces = wanted(set);
        if pieces.is_empty() {
            println!("{set}: not there (looked in {})", root().display());
            continue;
        }
        let scores: Vec<judge::Score> = each(&pieces, |piece| {
            let track = piece.track().unwrap_or_else(|e| panic!("{}: {e}", piece.name));
            hear(piece, &track).map(|heard| judge::score(&track, &heard))
        })
        .into_iter()
        .flatten()
        .collect();
        if scores.len() < pieces.len() {
            println!(
                "{set}: hits told of {} of its {} recordings",
                scores.len(),
                pieces.len()
            );
        }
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
        for (score, value) in [
            ("recordings", scores.len() as f64),
            ("minutes", minutes),
            ("kick F", 100.0 * kick.f1()),
            ("snare F", 100.0 * snare.f1()),
            ("hat F", 100.0 * hat.f1()),
            ("mean F", 100.0 * (kick.f1() + snare.f1() + hat.f1()) / 3.0),
        ] {
            let of = if way.is_empty() {
                set.to_owned()
            } else {
                format!("{set}/{way}")
            };
            scores::row(test, &of, score, value);
        }
    }
}

/// The Ballroom recordings, style by style: each one's name, where it is
/// and where its beats are marked.
pub fn ballroom() -> Vec<(&'static str, String, PathBuf, PathBuf)> {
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
pub(super) fn marked_beats(text: &str) -> (Vec<f64>, Vec<f64>, usize) {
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

/// What the grid is told of a piece of music (48 kHz stereo), hop by hop:
/// as it would reach the analyzer through the capture condition
/// `BUTTERCANDY_CAPTURE` names (capture.rs), if it names one.
pub(super) fn told(audio: &[f32]) -> Vec<Told> {
    if let Some(c) = capture::from_env() {
        let mut a = Analysis::new();
        a.told = Some(Vec::new());
        capture::hand_over(&c, audio, RATE, &mut a, 100.0, |_, _| {});
        return a.told.take().unwrap_or_default();
    }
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
pub(super) fn replay(told: &[Told]) -> (Vec<judge::Frame>, Grid) {
    let mut grid = Grid::new();
    let mut form = Form::new();
    let frames = told
        .iter()
        .enumerate()
        .map(|(i, hop)| {
            // (Where nobody heard one, all stands as it did.)
            if !hop.missed {
                grid.tell(hop, PACE as f32);
                let hits = [hop.kick, hop.snare, hop.hat, hop.note].map(|h| h.is_some());
                if let Some(said) = &hop.form {
                    form.advise(said, hop.live);
                }
                form.update(
                    &hop.level,
                    &hop.flux,
                    &hop.classes,
                    hits,
                    hop.live,
                    grid.beats(),
                    PACE as f32,
                );
            }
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
                kind: form.kind,
                kind_sure: form.kind_sure,
                hold: grid.lock,
                bar_sure: 0.0,
                led: grid.led(),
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
/// was then: remove it when the hearing changes. Heard through a capture
/// condition, it is kept as `Cache` says.)
pub(super) fn all_told<T: Sync>(name: &str, pieces: &[T], audio: impl Fn(&T) -> Vec<f32> + Sync) -> Vec<Vec<Told>> {
    let kept = Cache::named(name);
    if let Some(bytes) = kept.as_ref().and_then(Cache::read) {
        let mut words = bytes.as_chunks::<4>().0.iter().map(|w| f32::from_le_bytes(*w));
        // (Kept with other numbers to a hop, it is of another analyzer.)
        let each = words.next().unwrap_or(0.0) as usize;
        let mut all = Vec::new();
        while let Some(hops) = words.next().filter(|_| each == Told::NUMBERS) {
            let numbers: Vec<f32> = words.by_ref().take(each * hops as usize).collect();
            all.push(numbers.chunks_exact(each).map(Told::of).collect());
        }
        if each == Told::NUMBERS && all.len() == pieces.len() {
            return all;
        }
    }
    let all = each(pieces, |piece| told(&audio(piece)));
    if let Some(kept) = kept {
        let mut bytes = (Told::NUMBERS as f32).to_le_bytes().to_vec();
        for told in &all {
            bytes.extend((told.len() as f32).to_le_bytes());
            for hop in told {
                bytes.extend(hop.numbers().iter().flat_map(|n| n.to_le_bytes()));
            }
        }
        kept.write(&bytes);
    }
    all
}

/// Where what a measure heard is kept, in the folder `BUTTERCANDY_CACHE`
/// names. Heard through a capture condition (`BUTTERCANDY_CAPTURE`), it is
/// kept as `<name>@<condition>`, stamped with the condition's definition
/// and the simulator's version; it is read only under the same stamp (one
/// kept under another is refused, not heard again over), and written only
/// with `BUTTERCANDY_CAPTURE_CACHE=1`.
pub(super) struct Cache {
    path: PathBuf,
    /// The condition it was heard through (none: as it is).
    condition: Option<String>,
    stamp: Vec<u8>,
    writes: bool,
}

impl Cache {
    pub(super) fn named(name: &str) -> Option<Self> {
        let dir = PathBuf::from(std::env::var_os("BUTTERCANDY_CACHE")?);
        let writes = std::env::var("BUTTERCANDY_CAPTURE_CACHE").is_ok_and(|v| v == "1");
        Some(Self::at(&dir, name, capture::kept_as(), writes))
    }

    /// `name` in `dir`, heard as `kept_as` (`capture::kept_as`) says.
    fn at(dir: &Path, name: &str, kept_as: Option<(String, Vec<u8>)>, writes: bool) -> Self {
        match kept_as {
            None => Self {
                path: dir.join(name),
                condition: None,
                stamp: Vec::new(),
                writes: true,
            },
            Some((condition, stamp)) => Self {
                path: dir.join(format!("{name}@{condition}")),
                condition: Some(condition),
                stamp,
                writes,
            },
        }
    }

    /// What is kept, past its stamp, if anything is.
    pub(super) fn read(&self) -> Option<Vec<u8>> {
        let mut bytes = std::fs::read(&self.path).ok()?;
        assert!(
            bytes.starts_with(&self.stamp),
            "{} was kept through another make of its capture condition: remove it",
            self.path.display()
        );
        bytes.drain(..self.stamp.len());
        if let Some(condition) = &self.condition {
            capture::heard_through(condition);
        }
        Some(bytes)
    }

    pub(super) fn write(&self, bytes: &[u8]) {
        if !self.writes {
            return;
        }
        if self.stamp.is_empty() {
            keep(&self.path, bytes);
        } else {
            keep(&self.path, &[self.stamp.as_slice(), bytes].concat());
        }
    }
}

/// Keeps `bytes` as the file at `path`: written whole under another name
/// first, and then put in its place. So a reader never finds half a file,
/// and a file linked from another folder (`cp -al`) is replaced, never
/// written into.
pub(super) fn keep(path: &Path, bytes: &[u8]) {
    let mut unfinished = path.as_os_str().to_owned();
    unfinished.push(format!(".{}.tmp", std::process::id()));
    std::fs::write(&unfinished, bytes)
        .and_then(|()| std::fs::rename(&unfinished, path))
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

#[test]
fn a_capture_cache_is_read_only_under_its_own_stamp() {
    let dir = std::env::temp_dir().join(format!("buttercandy-cache-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let living = capture::stamp_for(Some("living"));
    let kept = Cache::at(&dir, "songs.told", living.clone(), true);
    assert_eq!(kept.path, dir.join("songs.told@living"));
    assert_eq!(kept.read(), None);
    kept.write(b"what was heard");
    assert_eq!(kept.read().as_deref(), Some(&b"what was heard"[..]));
    // Not written unless asked for.
    let unasked = Cache::at(&dir, "more.told", living, false);
    unasked.write(b"more");
    assert_eq!(unasked.read(), None);
    // Heard with no condition, kept as it always was.
    let clean = Cache::at(&dir, "songs.told", None, false);
    clean.write(b"clean");
    assert_eq!(std::fs::read(dir.join("songs.told")).unwrap(), b"clean");
    assert_eq!(clean.read().as_deref(), Some(&b"clean"[..]));
    // Kept through another make of the condition: refused.
    let other = (
        "living".to_string(),
        b"buttercandy capture living 0000000000000000\n".to_vec(),
    );
    let refused = Cache::at(&dir, "songs.told", Some(other), true);
    let read = std::panic::catch_unwind(|| refused.read());
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(read.is_err());
}

/// Every look of each piece (looks.rs), as `all_told` has what the grid
/// is told: kept where `BUTTERCANDY_CACHE` says, as `name`.
pub(super) fn all_looks<T: Sync>(name: &str, pieces: &[T], audio: impl Fn(&T) -> Vec<f32> + Sync) -> Vec<Vec<Look>> {
    let kept = Cache::named(name);
    if let Some(bytes) = kept.as_ref().and_then(Cache::read) {
        let mut words = bytes.as_chunks::<4>().0.iter().map(|w| f32::from_le_bytes(*w));
        // (Kept with other numbers to a look, it is of another looker.)
        let wide = words.next().unwrap_or(0.0) as usize;
        let mut all = Vec::new();
        while let Some(looks) = words.next().filter(|_| wide == WIDTH) {
            let numbers: Vec<f32> = words.by_ref().take(WIDTH * looks as usize).collect();
            all.push(numbers.as_chunks::<WIDTH>().0.to_vec());
        }
        if wide == WIDTH && all.len() == pieces.len() {
            return all;
        }
    }
    let all = each(pieces, |piece| super::teach::looks_of(&audio(piece), RATE));
    if let Some(kept) = kept {
        let mut bytes = (WIDTH as f32).to_le_bytes().to_vec();
        for looks in &all {
            bytes.extend((looks.len() as f32).to_le_bytes());
            for look in looks {
                bytes.extend(look.iter().flat_map(|n| n.to_le_bytes()));
            }
        }
        kept.write(&bytes);
    }
    all
}

/// How a grid kept time with one piece of music.
pub(super) struct Kept {
    pub(super) time: judge::Time,
    /// Beats to the bar, in truth and as the grid had it at the end.
    pub(super) meter: usize,
    pub(super) heard_meter: usize,
    /// For each bar of the music after the first twenty seconds, which
    /// beat of its own bars the grid had on that bar's first (0 where it
    /// had the first), or `.` where it had no beat there.
    pub(super) bars: String,
    /// For each beat of the music after the first ten seconds, how far
    /// through its own beat the grid was, in tenths (0 and 9 are on it).
    pub(super) beats: String,
}

pub(super) fn kept(truth: &Truth, told: &[Told]) -> Kept {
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

/// A song written down from what was told of it hop by hop, and its
/// looks (none, where its parts are not asked after), as a file is when
/// it is loaded (survey.rs).
pub(super) fn surveyed(told: &[Told], looks: &[Look]) -> Song {
    let (mut grid, mut form, mut scribe) = (Grid::new(), Form::ahead(), Scribe::new());
    let mut song = Song::new(1);
    for (i, hop) in told.iter().enumerate() {
        grid.tell(hop, PACE as f32);
        let hits = [hop.kick, hop.snare, hop.hat, hop.note].map(|h| h.is_some());
        if let Some(said) = &hop.form {
            form.advise(said, hop.live);
        }
        form.update(
            &hop.level,
            &hop.flux,
            &hop.classes,
            hits,
            hop.live,
            grid.heard(),
            PACE as f32,
        );
        scribe.keep(hop.hop());
        scribe.look((i + 1) as f64 * PACE, &grid, &form, &mut song);
    }
    for look in looks {
        scribe.keep_look(look);
    }
    scribe.finish(&mut song);
    song
}

/// Where a picture that has the song ahead of it stands after every hop:
/// where the song is known, and elsewhere where the grid hearing it as
/// it plays (`live`) has it.
pub(super) fn known(song: &Song, live: &[judge::Frame]) -> Vec<judge::Frame> {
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
/// leaves out) are counted: the F-measure. A beat is heard, as `time` has
/// it, where the count passes a whole number. (A step back within a beat,
/// as the count makes where the tempo it runs at changes, is none.)
pub(super) fn early(truth: &Truth, frames: &[judge::Frame]) -> f64 {
    let beats: Vec<f64> = truth.beats.iter().copied().filter(|&t| t < WARM).collect();
    judge::f_measure(&beats, &counted(frames), 0.07)
}

pub(super) const WARM: f64 = 10.0;

/// Where the count passes a whole number in the first `WARM` seconds.
pub(super) fn counted(frames: &[judge::Frame]) -> Vec<f64> {
    frames
        .windows(2)
        .filter(|w| w[1].beats.floor() > w[0].beats.floor())
        .map(|w| {
            let f = (w[1].beats.floor() - w[0].beats) / (w[1].beats - w[0].beats).max(1e-9);
            w[0].t + (w[1].t - w[0].t) * f
        })
        .filter(|&t| t < WARM)
        .collect()
}

/// As `early`, two seconds at a time: in each two seconds of a song's
/// first `WARM`, how many beats there are and how many of them are
/// counted (to within 70 ms, each count of one beat only, as
/// `judge::f_measure` takes them); and how many counts there are, and how
/// many of those are of a beat.
pub(super) fn early_by(truth: &Truth, frames: &[judge::Frame]) -> [[usize; 4]; SLICES] {
    let heard = counted(frames);
    let mut taken = vec![false; heard.len()];
    let mut out = [[0; 4]; SLICES];
    let slice = |t: f64| ((t / 2.0).max(0.0) as usize).min(SLICES - 1);
    for &t in truth.beats.iter().filter(|&&t| t < WARM) {
        let from = heard.partition_point(|&h| h < t - 0.07);
        let found = (from..heard.len())
            .take_while(|&i| heard[i] <= t + 0.07)
            .find(|&i| !taken[i]);
        if let Some(i) = found {
            taken[i] = true;
        }
        out[slice(t)][0] += 1;
        out[slice(t)][1] += found.is_some() as usize;
    }
    for (&t, &right) in heard.iter().zip(&taken) {
        out[slice(t)][2] += 1;
        out[slice(t)][3] += right as usize;
    }
    out
}

pub(super) const SLICES: usize = 5;

/// As `early_by`, of the bars: in each two seconds of a song's first
/// `WARM`, how many marked beats there are, and at how many of them the
/// count shown stands on a beat (within a quarter of one) that it has at
/// the same place in its bar as the marks have it, in a bar of as many
/// beats.
pub(super) fn early_bars(truth: &Truth, frames: &[judge::Frame]) -> [[usize; 2]; SLICES] {
    let mut out = [[0; 2]; SLICES];
    let meter = truth.meter;
    let Some(&first) = truth.downbeats.first() else {
        return out;
    };
    if meter < 2 {
        return out;
    }
    let slice = |t: f64| ((t / 2.0).max(0.0) as usize).min(SLICES - 1);
    // (Each beat's place in its bar: the beats since the bar's first, or
    // before the first bar marked, those still to come before it, counted
    // back.)
    let at_first = truth.beats.partition_point(|&b| b < first - 1e-6);
    for (i, &t) in truth.beats.iter().enumerate().take_while(|&(_, &t)| t < WARM) {
        let since = truth.downbeats.partition_point(|&d| d <= t + 1e-6);
        let place = if since == 0 {
            (meter - (at_first - i) % meter) % meter
        } else {
            let bar = truth.downbeats[since - 1];
            truth.beats[..=i].iter().rev().take_while(|&&b| b > bar + 1e-6).count() % meter
        };
        let Some(f) = frames.get((t / PACE).round() as usize) else {
            continue;
        };
        let n = f.beats.round();
        let right = (f.beats - n).abs() <= 0.25
            && f.meter == meter
            && (n as i64 - f.first as i64).rem_euclid(meter as i64) as usize == place;
        out[slice(t)][0] += 1;
        out[slice(t)][1] += right as usize;
    }
    out
}

/// A count that has every beat at its place in the bar is right at every
/// marked beat of the first seconds, the marks starting a beat before the
/// first bar, and a count one beat behind is right at none.
#[test]
fn early_bars_of_a_right_count() {
    let beats: Vec<f64> = (0..24).map(|i| 0.25 + 0.5 * i as f64).collect();
    let truth = Truth {
        seconds: 12.0,
        downbeats: beats.iter().skip(1).step_by(4).copied().collect(),
        beats,
        meter: 4,
        ..Truth::default()
    };
    let right = |behind: f64| {
        let frames: Vec<judge::Frame> = (0..(12.0 / PACE) as usize)
            .map(|k| {
                let t = k as f64 * PACE;
                judge::Frame {
                    t,
                    tempo: 120.0,
                    lock: 1.0,
                    beats: (t - 0.25) / 0.5 - behind,
                    first: 1,
                    meter: 4,
                    chord: (0, false),
                    key: (0, false),
                    part: 0,
                    drops: 0.0,
                    build: 0.0,
                    kind: 0,
                    kind_sure: 0.0,
                    hold: 1.0,
                    bar_sure: 0.0,
                    led: false,
                }
            })
            .collect();
        early_bars(&truth, &frames)
            .iter()
            .fold([0, 0], |a, s| [a[0] + s[0], a[1] + s[1]])
    };
    assert_eq!(right(0.0), [20, 20]);
    assert_eq!(right(1.0), [20, 0]);
}

pub(super) fn kept_of(truth: &Truth, frames: &[judge::Frame]) -> Kept {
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
pub(super) fn beats_row(test: &str, set: &str, name: &str, of: &[&Kept]) {
    let n = of.len().max(1) as f64;
    let mean = |f: &dyn Fn(&judge::Time) -> f64| of.iter().map(|k| f(&k.time)).sum::<f64>() / n;
    let share = |f: &dyn Fn(&Kept) -> bool| 100.0 * of.iter().filter(|k| f(k)).count() as f64 / n;
    let at = |k: &Kept, by: f32| (k.time.tempo / (k.time.true_tempo * by) - 1.0).abs() < 0.04;
    let mut holds: Vec<f64> = of.iter().filter_map(|k| k.time.locked).collect();
    holds.sort_by(f64::total_cmp);
    let mut lates: Vec<f64> = of.iter().map(|k| k.time.late).collect();
    lates.sort_by(f64::total_cmp);
    let measured = [
        ("pieces", of.len() as f64),
        ("F", 100.0 * mean(&|t| t.beats)),
        ("best F", 100.0 * mean(&|t| t.best.0)),
        ("tempo x1 %", share(&|k| at(k, 1.0))),
        ("tempo x2 %", share(&|k| at(k, 2.0))),
        ("tempo x.5 %", share(&|k| at(k, 0.5))),
        ("tempo 3:2,3:4 %", share(&|k| at(k, 1.5) || at(k, 0.75))),
        ("tempo 2:3,4:3 %", share(&|k| at(k, 2.0 / 3.0) || at(k, 4.0 / 3.0))),
        ("meter %", share(&|k| k.heard_meter == k.meter)),
        ("bar 1 %", 100.0 * mean(&|t| t.downbeats)),
        ("hold after s", holds.get(holds.len() / 2).copied().unwrap_or(0.0)),
        ("never held %", 100.0 - share(&|k| k.time.locked.is_some())),
        ("late ms", 1000.0 * lates.get(lates.len() / 2).copied().unwrap_or(0.0)),
    ];
    let v = measured.map(|(_, value)| value);
    println!(
        "{name:19} {:4} | {:5.1} {:5.1} | {:4.0} {:4.0} {:4.0} {:4.0} {:4.0} | {:4.0}% {:4.0}% | {:4.1} s {:3.0}% | {:+4.0} ms",
        of.len(),
        v[1],
        v[2],
        v[3],
        v[4],
        v[5],
        v[6],
        v[7],
        v[8],
        v[9],
        v[10],
        v[11],
        v[12],
    );
    for (score, value) in measured {
        scores::row(test, set, score, value);
    }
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
pub fn rwc() -> Vec<(String, PathBuf, [PathBuf; 3])> {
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
pub(super) fn table(text: &str, by: char) -> impl Iterator<Item = Vec<f64>> + '_ {
    text.lines().filter_map(move |line| {
        let numbers: Vec<f64> = line.split(by).map_while(|w| w.trim().parse().ok()).collect();
        (numbers.len() >= 2).then_some(numbers)
    })
}

/// Marked sections: a line each, from and to in hundredths of a second
/// and its name in quotes.
/// How the kind of part was told of a song heard whole, every half second
/// where the marks name an intro, a verse, a chorus or an ending: how many
/// such moments, how many told right; and how many named (`KIND_SURE`), and
/// of those how many right.
pub(super) fn kinds_told(song: &Song, sections: &[(f64, String)], seconds: f64) -> [usize; 4] {
    kinds_of(sections, seconds, |at| song.kind_at(at).unwrap_or((0, 0.0)))
}

/// The same of the kind of part shown as the music plays (the form's).
pub(super) fn kinds_live(frames: &[judge::Frame], sections: &[(f64, String)], seconds: f64) -> [usize; 4] {
    kinds_of(sections, seconds, |at| {
        frames
            .get(((at / PACE).round() as usize).min(frames.len().saturating_sub(1)))
            .map_or((0, 0.0), |f| (f.kind, f.kind_sure))
    })
}

/// How sure the form must be of the kind of part for it to count as named.
/// (On songs the form nets were never taught on it is then right about three
/// times in four as the music plays, and is that sure two times in three; of
/// a file heard through ahead, four times in five, and that sure three times
/// in four.)
pub(super) const KIND_SURE: f32 = 0.6;

/// Of every half second where the marks name an intro, a verse, a
/// chorus or an ending, what `told` says (the kind, how sure) scored.
pub(super) fn kinds_of(sections: &[(f64, String)], seconds: f64, told: impl Fn(f64) -> (usize, f32)) -> [usize; 4] {
    let mut out = [0; 4];
    for at in (0..(seconds * 2.0) as usize).map(|i| i as f64 / 2.0) {
        let marked = sections[..sections.partition_point(|s| s.0 <= at)]
            .last()
            .and_then(|s| s.1.split_whitespace().next());
        let kind = match marked {
            Some("intro") => 1,
            Some("verse") => 2,
            Some("chorus") => 3,
            Some("ending") => 7,
            _ => continue,
        };
        let (told, sure) = told(at);
        let named = sure >= KIND_SURE;
        out[0] += 1;
        out[1] += (told == kind) as usize;
        out[2] += named as usize;
        out[3] += (named && told == kind) as usize;
    }
    out
}

pub(super) fn marked_sections(text: &str) -> Vec<(f64, String)> {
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
pub(super) fn sung(told: &[Told], melody: &[f64]) -> judge::Pitches {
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
    let decoded = |(name, audio, _): &(String, PathBuf, [PathBuf; 3])| {
        player::decode(audio, RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
    };
    let heard = all_told("rwc-p.told", &pieces, decoded);
    let looks = all_looks("rwc-p.looks", &pieces, decoded);
    let work: Vec<_> = pieces
        .iter()
        .zip(heard.iter().zip(&looks))
        .enumerate()
        .filter(|(i, _)| i % 2 == held)
        .map(|(_, w)| w)
        .collect();
    let read = |path: &PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    let scores = each(&work, |((_, _, marks), (told, looks))| {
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
        let song = surveyed(told, looks);
        let ahead = known(&song, &frames);
        (
            kept(&truth, told),
            judge::parts(&sections, truth.seconds, &frames),
            sung(told, &melody),
            (
                kept_of(&truth, &ahead),
                judge::parts_told_by(&sections, truth.seconds, &ahead, (-3.0, 3.0)),
                early(&truth, &frames),
                early(&truth, &ahead),
                kinds_told(&song, &sections, truth.seconds),
            ),
            kinds_live(&frames, &sections, truth.seconds),
        )
    });
    println!(
        "                         | beats F     | tempo, % of pieces at       | right, %    | hold         | late"
    );
    println!("                  pieces |  as is best |   x1   x2  x.5 3:2,3:4 2:3,4:3 | meter bar 1 | after never |");
    beats_row(
        "real_songs",
        "rwc-p",
        "rwc-p",
        &scores.iter().map(|s| &s.0).collect::<Vec<_>>(),
    );
    beats_row(
        "real_songs",
        "rwc-p, known ahead",
        "rwc-p, known ahead",
        &scores.iter().map(|s| &s.3.0).collect::<Vec<_>>(),
    );
    let n = scores.len().max(1) as f64;
    let ahead = |f: &dyn Fn(&judge::Parts) -> f64| scores.iter().map(|s| f(&s.3.1)).sum::<f64>() / n;
    let measured = [
        (
            "first 10 s known ahead %",
            100.0 * scores.iter().map(|s| s.3.3).sum::<f64>() / n,
        ),
        (
            "first 10 s as it plays %",
            100.0 * scores.iter().map(|s| s.3.2).sum::<f64>() / n,
        ),
        ("changes told known ahead %", 100.0 * ahead(&|p| p.changes_f().0)),
        ("changes right known ahead %", 100.0 * ahead(&|p| p.changes_f().1)),
        ("changes F known ahead", 100.0 * ahead(&|p| p.changes_f().2)),
        ("changes late known ahead s", ahead(&|p| p.late)),
        ("pairs told known ahead %", 100.0 * ahead(&|p| p.same.1)),
        ("pairs right known ahead %", 100.0 * ahead(&|p| p.same.0)),
        ("pairs F known ahead", 100.0 * ahead(&|p| p.same_f())),
        ("parts told known ahead", ahead(&|p| p.told as f64)),
    ];
    let v = measured.map(|(_, value)| value);
    println!(
        "known ahead (a file, heard through when it is loaded): of the beats in a song's first ten seconds {:.0}% are counted (F), where hearing it as it plays counts {:.0}%; \
         of its changes of part {:.0}% are told within 3 s either side, of those told {:.0}% are changes (F {:.1}), told {:+.1} s after; \
         every two moments of one part told as one {:.0}%, of those told as one {:.0}% are (F {:.1}); {:.1} parts told",
        v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[8], v[9],
    );
    for (score, value) in measured {
        scores::row("real_songs", "rwc-p", score, value);
    }
    let live = scores
        .iter()
        .fold([0; 4], |all, s| std::array::from_fn(|i| all[i] + s.4[i]));
    let measured = [
        (
            "kind right as it plays %",
            100.0 * live[1] as f64 / live[0].max(1) as f64,
        ),
        (
            "kind named as it plays %",
            100.0 * live[2] as f64 / live[0].max(1) as f64,
        ),
        (
            "kind right where named as it plays %",
            100.0 * live[3] as f64 / live[2].max(1) as f64,
        ),
    ];
    let v = measured.map(|(_, value)| value);
    println!(
        "as it plays, the kind of part, where the marks name an intro, a verse, a chorus or an ending: right {:.0}% of the time; named {:.0}% of the time, and then right {:.0}%",
        v[0], v[1], v[2],
    );
    for (score, value) in measured {
        scores::row("real_songs", "rwc-p", score, value);
    }
    let kinds = scores
        .iter()
        .fold([0; 4], |all, s| std::array::from_fn(|i| all[i] + s.3.4[i]));
    let measured = [
        (
            "kind right known ahead %",
            100.0 * kinds[1] as f64 / kinds[0].max(1) as f64,
        ),
        (
            "kind named known ahead %",
            100.0 * kinds[2] as f64 / kinds[0].max(1) as f64,
        ),
        (
            "kind right where named known ahead %",
            100.0 * kinds[3] as f64 / kinds[2].max(1) as f64,
        ),
    ];
    let v = measured.map(|(_, value)| value);
    println!(
        "known ahead, the kind of part, where the marks name an intro, a verse, a chorus or an ending: right {:.0}% of the time; named {:.0}% of the time, and then right {:.0}%",
        v[0], v[1], v[2],
    );
    for (score, value) in measured {
        scores::row("real_songs", "rwc-p", score, value);
    }
    let mean = |f: &dyn Fn(&judge::Parts) -> f64| scores.iter().map(|s| f(&s.1)).sum::<f64>() / n;
    let measured = [
        ("changes told %", 100.0 * mean(&|p| p.changes_f().0)),
        ("changes right %", 100.0 * mean(&|p| p.changes_f().1)),
        ("changes F", 100.0 * mean(&|p| p.changes_f().2)),
        ("changes late s", mean(&|p| p.late)),
        ("pairs told %", 100.0 * mean(&|p| p.same.1)),
        ("pairs right %", 100.0 * mean(&|p| p.same.0)),
        ("pairs F", 100.0 * mean(&|p| p.same_f())),
        ("parts told", mean(&|p| p.told as f64)),
        ("parts marked", mean(&|p| p.there as f64)),
        ("changes told count", mean(&|p| (p.found + p.stray) as f64)),
        ("changes marked", mean(&|p| p.changes as f64)),
        ("changes found by chance", mean(&|p| p.by_chance)),
        ("changes found", mean(&|p| p.found as f64)),
        ("pairs by chance %", 100.0 * mean(&|p| p.one_part)),
    ];
    let v = measured.map(|(_, value)| value);
    println!(
        "the form, a song on average: of its changes of part {:.0}% told, of those told {:.0}% are changes (F {:.1}), told {:+.1} s after; \
         every two moments of one part told as one {:.0}%, of those told as one {:.0}% are (F {:.1}); {:.1} parts told where {:.1} are marked, {:.1} changes told where {:.1} are; by chance {:.1} changes found not {:.1}, and {:.0}% of two moments of one part",
        v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[8], v[9], v[10], v[11], v[12], v[13],
    );
    for (score, value) in measured {
        scores::row("real_songs", "rwc-p", score, value);
    }
    let mut tune = judge::Pitches::default();
    for (_, _, s, _, _) in &scores {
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
    for (score, value) in [
        ("sung notes", tune.all() as f64),
        ("sung pitch right %", of(tune.right)),
        ("sung pitch an octave off %", of(tune.octave)),
        ("sung pitch wrong %", of(tune.wrong)),
        ("sung pitch not told %", of(tune.untold)),
    ] {
        scores::row("real_songs", "rwc-p", score, value);
    }
    if every {
        for (w, (k, p, s, a, _)) in work.iter().zip(&scores) {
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
/// A chord as people mark one ("Ab:min", "G:7/3", "N"): its root and
/// whether it is minor, where it is a major or a minor chord (sevenths
/// and the like by their triad); `None` for no chord and for the rest
/// (diminished, augmented, suspended).
pub(super) fn marked_chord(label: &str) -> Option<(u8, bool)> {
    let (root, kind) = label.split_once(':').unwrap_or((label, ""));
    let root = root.split('/').next()?;
    let step = match root.chars().next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let (sharps, flats) = (root.matches('#').count() as i32, root.matches('b').count() as i32);
    let pitch = (step + sharps - flats).rem_euclid(12) as u8;
    let kind = kind.split('/').next()?;
    if kind.starts_with("min") {
        Some((pitch, true))
    } else if kind.is_empty() || kind.starts_with("maj") || kind.starts_with(|c: char| c.is_ascii_digit()) {
        Some((pitch, false))
    } else {
        None
    }
}

/// A marked chord: from when to when, and its root and whether it is
/// minor (nothing where no chord is marked).
pub(super) type MarkedChord = (f64, f64, Option<(u8, bool)>);

/// The chords of the RWC popular songs, as the app hears them playing:
/// the share of the time in which the chord shown is the one people
/// marked (the RWC Music Database's chord annotations, after Cho and
/// Bello), and in which its root is. Counted where the marked chord is a
/// major or a minor one, and not in its first 0.3 s, before it can be
/// told.
#[test]
#[ignore = "needs the recordings; prints a table"]
fn real_chords() {
    let held = std::env::var("BUTTERCANDY_HELD").is_ok() as usize;
    let pieces = rwc();
    if pieces.is_empty() {
        println!("rwc-p: not there (looked in {})", root().display());
        return;
    }
    let marks = root().join("rwc-annotations/01_annotations_preprocessed/chords/RWC-P");
    let work: Vec<_> = pieces
        .iter()
        .enumerate()
        .filter(|(i, _)| i % 2 == held)
        .map(|(_, w)| w)
        .collect();
    let scores = each(&work, |(name, audio, _)| {
        let text = std::fs::read_to_string(marks.join(format!("{name}.csv"))).unwrap_or_default();
        let chords: Vec<MarkedChord> = text
            .lines()
            .skip(1)
            .filter_map(|line| {
                let mut cells = line.split(';');
                let (from, to) = (cells.next()?.parse().ok()?, cells.next()?.parse().ok()?);
                Some((from, to, marked_chord(cells.next()?.trim())))
            })
            .collect();
        let audio = player::decode(audio, RATE).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut a = Analysis::new();
        let (mut right, mut root_right, mut all) = (0usize, 0usize, 0usize);
        // (How often the chord told changes, against how often the
        // marked one does: a chord that flickers is no use to a picture.)
        let (mut told, mut last) = (0usize, a.chords.chord);
        let marked = chords.windows(2).filter(|w| w[0].2 != w[1].2).count();
        let minutes = audio.len() as f64 / (2.0 * RATE as f64 * 60.0);
        // (After each update, `t` seconds into the music.)
        let mut look = |a: &mut Analysis, t: f64| {
            told += (a.chords.chord != last) as usize;
            last = a.chords.chord;
            let i = chords.partition_point(|c| c.0 <= t);
            let Some(&(from, to, Some((pitch, minor)))) = i.checked_sub(1).and_then(|i| chords.get(i)) else {
                return;
            };
            if t < to && t - from > 0.3 {
                all += 1;
                right += (a.chords.chord.root == pitch && a.chords.chord.minor == minor) as usize;
                root_right += (a.chords.chord.root == pitch) as usize;
            }
        };
        // (Through the capture condition `BUTTERCANDY_CAPTURE` names, if it
        // names one: `t` is then how far into the music the analyzer has
        // been given.)
        if let Some(c) = capture::from_env() {
            capture::hand_over(&c, &audio, RATE, &mut a, 100.0, &mut look);
        } else {
            let tap = Tap::new();
            for (n, chunk) in audio.chunks(2 * RATE as usize / 100).enumerate() {
                tap.push_interleaved(chunk, 2);
                a.update(Some(&tap), 0.01);
                look(&mut a, (n + 1) as f64 * 0.01);
            }
        }
        (
            right as f64 / all.max(1) as f64,
            root_right as f64 / all.max(1) as f64,
            told as f64 / minutes,
            marked as f64 / minutes,
        )
    });
    let n = scores.len() as f64;
    println!(
        "rwc-p, {} songs ({}): the chord right {:.1}% of the time, its root {:.1}%; {:.0} changes of chord told a minute where {:.0} are marked",
        scores.len(),
        if held == 1 { "held" } else { "chosen" },
        100.0 * scores.iter().map(|s| s.0).sum::<f64>() / n,
        100.0 * scores.iter().map(|s| s.1).sum::<f64>() / n,
        scores.iter().map(|s| s.2).sum::<f64>() / n,
        scores.iter().map(|s| s.3).sum::<f64>() / n
    );
    for (score, value) in [
        ("songs", scores.len() as f64),
        ("chord right %", 100.0 * scores.iter().map(|s| s.0).sum::<f64>() / n),
        ("root right %", 100.0 * scores.iter().map(|s| s.1).sum::<f64>() / n),
        ("changes told a minute", scores.iter().map(|s| s.2).sum::<f64>() / n),
        ("changes marked a minute", scores.iter().map(|s| s.3).sum::<f64>() / n),
    ] {
        scores::row("real_chords", "rwc-p", score, value);
    }
}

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
pub(super) fn beat_sums(told: &[Told]) -> Vec<(f64, [f32; 26])> {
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

/// What kind of beat each of the Ballroom recordings is said to have,
/// style by style: at the end of each excerpt, how many are told as four
/// on the floor, as a backbeat, as a broken beat, as no drums, and of
/// none. (Dance-band recordings, most of them with light drums: a samba
/// has the most kicks on the beat, a waltz the least drumming.)
#[test]
#[ignore = "needs the recordings; prints a table"]
fn real_feels() {
    let held = std::env::var("BUTTERCANDY_HELD").is_ok() as usize;
    let pieces = ballroom();
    if pieces.is_empty() {
        println!("ballroom: not there (looked in {})", root().display());
        return;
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
    let found = each(&work, |(_, told)| {
        let mut grid = Grid::new();
        let mut feel = Feel::new();
        for hop in told.iter() {
            grid.tell(hop, PACE as f32);
            let hits = [hop.kick, hop.snare, hop.hat, hop.note].map(|h| h.is_some());
            feel.update(grid.heard(), hits, hop.live);
        }
        feel.kind(grid.lock)
    });
    println!("style             pieces | four on the floor  backbeat  broken  no drums  unsure");
    let mut styles: Vec<&str> = work.iter().map(|w| w.0.0).collect();
    styles.dedup();
    for style in styles {
        let of: Vec<_> = work
            .iter()
            .zip(&found)
            .filter(|(w, _)| w.0.0 == style)
            .map(|(_, f)| f)
            .collect();
        let n = of.len().max(1) as f64;
        let share = |kind: Kind| 100.0 * of.iter().filter(|f| ***f == kind).count() as f64 / n;
        println!(
            "{style:18} {:5} | {:16.0}% {:8.0}% {:6.0}% {:8.0}% {:6.0}%",
            of.len(),
            share(Kind::FourOnTheFloor),
            share(Kind::Backbeat),
            share(Kind::Broken),
            share(Kind::NoDrums),
            share(Kind::Unsure),
        );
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
        let set = if style == "all" {
            "ballroom".to_string()
        } else {
            format!("ballroom/{style}")
        };
        beats_row(
            "real_beats",
            &set,
            style,
            &of.iter().map(|(_, k)| *k).collect::<Vec<_>>(),
        );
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

/// A piece with its marks: its style, its beats, the first of each bar,
/// the beats to its bar, and what the grid is told of it.
pub(super) type Marked = (&'static str, Vec<f64>, Vec<f64>, usize, Vec<Told>);

/// The pieces a grid's numbers are chosen by (or, with `BUTTERCANDY_HELD`
/// set, those left out): each as its style, its marked beats, the beats
/// to its bar, and what the grid is told of it. The Ballroom set, then
/// the RWC popular songs (as the style `rwc-p`).
pub(super) fn chosen() -> Vec<Marked> {
    let held = std::env::var("BUTTERCANDY_HELD").is_ok() as usize;
    let read = |path: &PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    let mut out = Vec::new();
    let pieces = ballroom();
    let heard = all_told("ballroom.told", &pieces, |(_, name, audio, _)| {
        player::decode(audio, RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
    });
    for (i, ((style, _, _, marks), told)) in pieces.iter().zip(heard).enumerate() {
        if i % 2 == held {
            let (beats, firsts, meter) = marked_beats(&read(marks));
            out.push((*style, beats, firsts, meter, told));
        }
    }
    let pieces = rwc();
    let heard = all_told("rwc-p.told", &pieces, |(name, audio, _)| {
        player::decode(audio, RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
    });
    for (i, ((_, _, marks), told)) in pieces.iter().zip(heard).enumerate() {
        if i % 2 == held {
            let beats: Vec<Vec<f64>> = table(&read(&marks[0]), ';').collect();
            out.push((
                "rwc-p",
                beats.iter().map(|b| b[0]).collect(),
                beats.iter().filter(|b| b[1] == 1.0).map(|b| b[0]).collect(),
                beats.iter().map(|b| b[1] as usize).max().unwrap_or(4),
                told,
            ));
        }
    }
    out
}

/// Every look of each piece `chosen` gives, in the same order, for the net
/// that hears a song whole (`BUTTERCANDY_WHOLE_PULSE` may name another);
/// and none where a test does without it (`BUTTERCANDY_WHOLE_PULSE=0`).
pub(super) fn chosen_looks() -> Vec<Vec<Look>> {
    if std::env::var("BUTTERCANDY_WHOLE_PULSE").is_ok_and(|v| v == "0") {
        return Vec::new();
    }
    let held = std::env::var("BUTTERCANDY_HELD").is_ok() as usize;
    let halved = |all: Vec<Vec<Look>>| {
        all.into_iter()
            .enumerate()
            .filter(|(i, _)| i % 2 == held)
            .map(|(_, l)| l)
    };
    let mut out: Vec<Vec<Look>> = halved(all_looks("ballroom.looks", &ballroom(), |(_, name, audio, _)| {
        player::decode(audio, RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
    }))
    .collect();
    out.extend(halved(all_looks("rwc-p.looks", &rwc(), |(name, audio, _)| {
        player::decode(audio, RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
    })));
    out
}

/// Every look of each of the band's songs, where a net that hears a song
/// whole is to be tried (as `chosen_looks`).
pub(super) fn band_looks(songs: &[Track]) -> Vec<Vec<Look>> {
    if std::env::var("BUTTERCANDY_WHOLE_PULSE").is_ok_and(|v| v == "0") {
        return Vec::new();
    }
    all_looks("band.looks", songs, |song| song.audio.clone())
}

/// What the net that hears a song whole says of a piece's looks (none
/// where a test does without it).
pub(super) fn heard_whole(looks: &[Look]) -> Option<whole::Words> {
    if looks.is_empty() {
        return None;
    }
    let mut pulse = whole::Pulse::new()?;
    for look in looks {
        pulse.hear(look);
    }
    pulse.finish();
    Some(pulse.into_words())
}

/// A piece as a song heard whole keeps it (whole.rs).
pub(super) fn moments(told: &[Told]) -> Vec<whole::Moment> {
    let mut heard = whole::Heard::new();
    for hop in told {
        heard.hear(&hop.hop(), PACE as f32);
    }
    heard.done().to_vec()
}

/// How a song heard whole (whole.rs) was found to go, against how it is
/// marked.
pub(super) struct Whole {
    /// The F-measure of its beats: all of them, those after the first ten
    /// seconds (as the grid is judged), and those at the best of as found,
    /// twice and half as fast; and at which.
    pub(super) all: f64,
    pub(super) late_on: f64,
    pub(super) best: (f64, f32),
    /// The F-measure of the beats as found, moved half a beat on: high
    /// where they fall between the music's.
    pub(super) off: f64,
    /// The tempo found and the music's, in beats a minute.
    pub(super) tempo: f64,
    pub(super) true_tempo: f64,
    /// Beats to the bar, found (the most common) and marked.
    pub(super) meter: usize,
    pub(super) true_meter: usize,
    /// The share of the marked first beats that are found as first beats.
    pub(super) firsts: f64,
    /// How late the beats found are, at the middle, in seconds.
    pub(super) late: f64,
    /// For each marked bar, which beat of its own bars the map had on its
    /// first, or `.` where it had no beat.
    pub(super) bars: String,
}

pub(super) fn whole_of(beats: &[f64], firsts: &[f64], meter: usize, map: &whole::Map) -> Whole {
    let found = &map.beats;
    let median = |times: &[f64]| {
        let mut gaps: Vec<f64> = times.windows(2).map(|w| w[1] - w[0]).collect();
        gaps.sort_by(f64::total_cmp);
        gaps.get(gaps.len() / 2).copied().unwrap_or(1.0)
    };
    let after = |times: &[f64]| times.iter().copied().filter(|&t| t >= 10.0).collect::<Vec<f64>>();
    let all = judge::f_measure(beats, found, 0.07);
    let mut best = (all, 1.0);
    let mut doubled = Vec::with_capacity(found.len() * 2);
    for w in found.windows(2) {
        doubled.extend([w[0], (w[0] + w[1]) * 0.5]);
    }
    let halves = [0, 1].map(|from| found.iter().copied().skip(from).step_by(2).collect::<Vec<f64>>());
    for (level, times) in [(2.0, &doubled), (0.5, &halves[0]), (0.5, &halves[1])] {
        let f = judge::f_measure(beats, times, 0.07);
        if f > best.0 + 0.05 {
            best = (f, level);
        }
    }
    let mut lates: Vec<f64> = found
        .iter()
        .filter_map(|&t| {
            let i = beats.partition_point(|&b| b < t);
            let near = [i.checked_sub(1), Some(i)]
                .into_iter()
                .flatten()
                .filter_map(|i| beats.get(i));
            near.map(|b| t - b).min_by(|a, b| a.abs().total_cmp(&b.abs()))
        })
        .collect();
    lates.sort_by(f64::total_cmp);
    let mut counts = [0usize; 8];
    for &(m, _) in &map.bars {
        counts[(m as usize).min(7)] += 1;
    }
    let first_at = |d: f64| {
        let i = found.partition_point(|&t| t < d - 0.07);
        found
            .get(i)
            .filter(|&&t| t <= d + 0.07)
            .and_then(|_| map.bars.get(i))
            .map(|&(m, first)| (i + m as usize - first as usize % m as usize) % m as usize)
    };
    Whole {
        all,
        late_on: judge::f_measure(&after(beats), &after(found), 0.07),
        best,
        off: judge::f_measure(
            beats,
            &doubled.iter().copied().skip(1).step_by(2).collect::<Vec<f64>>(),
            0.07,
        ),
        tempo: 60.0 / median(found),
        true_tempo: 60.0 / median(beats),
        meter: (0..8).max_by_key(|&m| counts[m]).unwrap_or(4),
        true_meter: meter,
        firsts: firsts.iter().filter(|&&d| first_at(d) == Some(0)).count() as f64 / firsts.len().max(1) as f64,
        late: lates.get(lates.len() / 2).copied().unwrap_or(0.0),
        bars: firsts
            .iter()
            .map(|&d| first_at(d).map_or('.', |b| char::from_digit(b as u32, 10).unwrap_or('?')))
            .collect(),
    }
}

/// How well a song heard whole is found to go (whole.rs): for each style
/// of the Ballroom set and for the RWC popular songs, how many of the
/// beats found are the music's (the F-measure: over the whole piece,
/// after its first ten seconds, and at the best of as found, twice and
/// half as fast), how often the tempo is the music's or a plain mistake
/// for it, how often the beats to the bar are, and how many first beats
/// of bars are found. `BUTTERCANDY_HELD`, `BUTTERCANDY_EACH` and
/// `BUTTERCANDY_SETS` as for `real_beats`.
#[test]
#[ignore = "needs the recordings; prints a table"]
fn whole_beats() {
    let every = std::env::var("BUTTERCANDY_EACH").is_ok();
    let only = std::env::var("BUTTERCANDY_SETS").unwrap_or_default();
    let pieces = chosen();
    let looks = chosen_looks();
    let work: Vec<_> = (0..pieces.len())
        .map(|i| (&pieces[i], looks.get(i).map_or(&[][..], Vec::as_slice)))
        .collect();
    // (`BUTTERCANDY_DUMP`, a folder: each piece's marked beats and first
    // beats and the beats found with their bars, one file a piece, for
    // looking into how the worst go.)
    let dump = std::env::var("BUTTERCANDY_DUMP").ok();
    let scores = each(&work, |&((_, beats, firsts, meter, told), looks)| {
        let m = moments(told);
        let words = heard_whole(looks);
        let map = whole::map_with(&m, words.as_ref());
        let why = if every {
            whole::explain(&m, words.as_ref())
        } else {
            String::new()
        };
        let kept = dump.as_ref().map(|_| {
            let curves = whole::kept(&m, words.as_ref());
            let mut raw = Vec::with_capacity(8 + 4 * curves.iter().map(Vec::len).sum::<usize>());
            raw.extend((curves.len() as u32).to_le_bytes());
            raw.extend((curves.first().map_or(0, Vec::len) as u32).to_le_bytes());
            for v in curves.iter().flatten() {
                raw.extend(v.to_le_bytes());
            }
            let mut out = format!("meter {meter}\n");
            out.extend(beats.iter().map(|t| format!("beat {t:.4}\n")));
            out.extend(firsts.iter().map(|t| format!("first {t:.4}\n")));
            out.extend(
                map.beats
                    .iter()
                    .zip(&map.bars)
                    .map(|(t, (of, first))| format!("found {t:.4} {of} {first}\n")),
            );
            (out, raw)
        });
        (whole_of(beats, firsts, *meter, &map), why, kept)
    });
    if let Some(dir) = &dump {
        std::fs::create_dir_all(dir).expect("the dump folder");
        let mut counted = std::collections::HashMap::new();
        for (piece, score) in pieces.iter().zip(&scores) {
            let i = counted.entry(piece.0).or_insert(0usize);
            if let Some((kept, raw)) = &score.2 {
                std::fs::write(format!("{dir}/{}-{:03}.txt", piece.0, i), kept).expect("a dump file");
                std::fs::write(format!("{dir}/{}-{:03}.curves", piece.0, i), raw).expect("a dump file");
            }
            *i += 1;
        }
    }
    println!(
        "                         | beats F           | tempo, % of pieces at       | right, %    | late    | bar 1 where beats"
    );
    println!(
        "style             pieces |   all  10 s  best |   x1   x2  x.5 3:2,3:4 2:3,4:3 | meter bar 1 |         | and meter are right"
    );
    let mut styles: Vec<&str> = pieces.iter().map(|p| p.0).collect();
    styles.dedup();
    styles.insert(styles.len().saturating_sub(1), "ballroom");
    for style in styles {
        if !only.is_empty() && !only.split(',').any(|o| o == style) {
            continue;
        }
        let of: Vec<&Whole> = pieces
            .iter()
            .zip(&scores)
            .filter(|(p, _)| p.0 == style || (style == "ballroom" && p.0 != "rwc-p"))
            .map(|(_, s)| &s.0)
            .collect();
        let why: Vec<&String> = pieces
            .iter()
            .zip(&scores)
            .filter(|(p, _)| p.0 == style)
            .map(|(_, s)| &s.1)
            .collect();
        let n = of.len().max(1) as f64;
        let mean = |f: &dyn Fn(&Whole) -> f64| of.iter().map(|w| f(w)).sum::<f64>() / n;
        let share = |f: &dyn Fn(&Whole) -> bool| 100.0 * of.iter().filter(|w| f(w)).count() as f64 / n;
        let at = |w: &Whole, by: f64| (w.tempo / (w.true_tempo * by) - 1.0).abs() < 0.04;
        let mut lates: Vec<f64> = of.iter().map(|w| w.late).collect();
        lates.sort_by(f64::total_cmp);
        let right: Vec<&&Whole> = of.iter().filter(|w| w.all >= 0.8 && w.meter == w.true_meter).collect();
        let measured = [
            ("pieces", of.len() as f64),
            ("F", 100.0 * mean(&|w| w.all)),
            ("F 10 s", 100.0 * mean(&|w| w.late_on)),
            ("best F", 100.0 * mean(&|w| w.best.0)),
            ("tempo x1 %", share(&|w| at(w, 1.0))),
            ("tempo x2 %", share(&|w| at(w, 2.0))),
            ("tempo x.5 %", share(&|w| at(w, 0.5))),
            ("tempo 3:2,3:4 %", share(&|w| at(w, 1.5) || at(w, 0.75))),
            ("tempo 2:3,4:3 %", share(&|w| at(w, 2.0 / 3.0) || at(w, 4.0 / 3.0))),
            ("meter %", share(&|w| w.meter == w.true_meter)),
            ("bar 1 %", 100.0 * mean(&|w| w.firsts)),
            ("late ms", 1000.0 * lates.get(lates.len() / 2).copied().unwrap_or(0.0)),
            (
                "bar 1 where right %",
                100.0 * right.iter().map(|w| w.firsts).sum::<f64>() / right.len().max(1) as f64,
            ),
            ("right pieces", right.len() as f64),
        ];
        let v = measured.map(|(_, value)| value);
        println!(
            "{style:19} {:4} | {:5.1} {:5.1} {:5.1} | {:4.0} {:4.0} {:4.0} {:4.0} {:4.0} | {:4.0}% {:4.0}% | {:+4.0} ms | {:4.0}% of {:3}",
            of.len(),
            v[1],
            v[2],
            v[3],
            v[4],
            v[5],
            v[6],
            v[7],
            v[8],
            v[9],
            v[10],
            v[11],
            v[12],
            right.len(),
        );
        let set = if style == "ballroom" || style == "rwc-p" {
            style.to_string()
        } else {
            format!("ballroom/{style}")
        };
        for (score, value) in measured {
            scores::row("whole_beats", &set, score, value);
        }
        if every && style != "ballroom" {
            for (w, why) in of.iter().zip(&why) {
                println!(
                    "    in {}, found in {}: F {:5.1} (best {:5.1} at x{}), tempo {:6.1} of {:6.1}, bar 1 {:3.0}%, off the beat {:5.1}, bars {}\n        {why}",
                    w.true_meter,
                    w.meter,
                    100.0 * w.all,
                    100.0 * w.best.0,
                    w.best.1,
                    w.tempo,
                    w.true_tempo,
                    100.0 * w.firsts,
                    100.0 * w.off,
                    &w.bars[..w.bars.len().min(70)]
                );
            }
        }
    }
    // The band's songs, heard whole the same way.
    let songs: Vec<Track> = super::band::SONGS.iter().map(|name| super::band::song(name)).collect();
    let heard = all_told("band.told", &songs, |song| song.audio.clone());
    let looks = band_looks(&songs);
    println!("song      | beats F  at best | tempo found / true | meter | bar 1 | bars");
    for (i, (song, told)) in songs.iter().zip(&heard).enumerate() {
        let truth = &song.truth;
        if truth.beats.is_empty() {
            continue;
        }
        let m = moments(told);
        let words = heard_whole(looks.get(i).map_or(&[], Vec::as_slice));
        let w = whole_of(
            &truth.beats,
            &truth.downbeats,
            truth.meter,
            &whole::map_with(&m, words.as_ref()),
        );
        println!(
            "{:9} | {:6.1}   {:6.1}  | {:8.1} / {:5.1}   | {} / {} | {:4.0}% | {}",
            song.name,
            100.0 * w.all,
            100.0 * w.best.0,
            w.tempo,
            w.true_tempo,
            w.meter,
            w.true_meter,
            100.0 * w.firsts,
            &w.bars[..w.bars.len().min(60)]
        );
        if every {
            println!("        {}", whole::explain(&m, words.as_ref()));
            // What falls on each beat of the bar as it is marked: the low
            // end's new sound and the harmony's changes, each as a share.
            let mut fallen = [[0.0f32; 4]; 2];
            for (t, heavy, turn) in whole::firsts(&m) {
                let i = truth.beats.partition_point(|&b| b < t - 0.07);
                let Some(&beat) = truth.beats.get(i).filter(|&&b| b <= t + 0.07) else {
                    continue;
                };
                let bar = truth.downbeats.partition_point(|&d| d <= beat + 0.01);
                let Some(&first) = bar.checked_sub(1).and_then(|b| truth.downbeats.get(b)) else {
                    continue;
                };
                let of_bar = truth.beats[..=i]
                    .iter()
                    .rev()
                    .take_while(|&&b| b > first + 0.01)
                    .count();
                fallen[0][of_bar.min(3)] += heavy;
                fallen[1][of_bar.min(3)] += turn;
            }
            let share = |row: [f32; 4]| row.map(|v| v / row.iter().sum::<f32>().max(1e-9));
            println!(
                "        on each beat of the bar: low {:.2?}, harmony {:.2?}",
                share(fallen[0]),
                share(fallen[1])
            );
        }
    }
}

/// How the music's time is told of a file, which is heard through when
/// it is loaded (survey.rs): the table `real_beats` prints of the grid
/// hearing the music as it plays, of the same pieces known ahead; then,
/// of each group, how many of the beats in a piece's first ten seconds
/// are counted (the F-measure) known ahead, as the grid counted them
/// while the file was heard through, and hearing it as it plays. Then
/// the band's songs. `BUTTERCANDY_HELD` and `BUTTERCANDY_SETS` as for
/// `real_beats`.
#[test]
#[ignore = "needs the recordings; prints a table"]
fn known_beats() {
    let only = std::env::var("BUTTERCANDY_SETS").unwrap_or_default();
    let of = |truth: &Truth, told: &[Told], looks: &[Look]| {
        let (frames, _) = replay(told);
        let song = surveyed(told, looks);
        let ahead = known(&song, &frames);
        let first = early(truth, &ahead);
        let counted = known(&song.counted(), &frames);
        (
            kept_of(truth, &ahead),
            [first, early(truth, &counted), early(truth, &frames)],
            kept_of(truth, &counted),
            early_by(truth, &frames),
            early_bars(truth, &frames),
        )
    };
    let pieces = chosen();
    let looks = chosen_looks();
    let work: Vec<_> = (0..pieces.len())
        .map(|i| (&pieces[i], looks.get(i).map_or(&[][..], Vec::as_slice)))
        .collect();
    let scores = each(&work, |&((_, beats, firsts, meter, told), looks)| {
        let truth = Truth {
            seconds: told.len() as f64 * PACE,
            beats: beats.clone(),
            downbeats: firsts.clone(),
            meter: *meter,
            ..Truth::default()
        };
        of(&truth, told, looks)
    });
    println!(
        "                         | beats F     | tempo, % of pieces at       | right, %    | hold         | late"
    );
    println!("style             pieces |  as is best |   x1   x2  x.5 3:2,3:4 2:3,4:3 | meter bar 1 | after never |");
    let mut styles: Vec<&str> = pieces.iter().map(|p| p.0).collect();
    styles.dedup();
    styles.insert(styles.len().saturating_sub(1), "ballroom");
    let mut firsts = Vec::new();
    for style in styles {
        if !only.is_empty() && !only.split(',').any(|o| o == style) {
            continue;
        }
        let of: Vec<_> = pieces
            .iter()
            .zip(&scores)
            .filter(|(p, _)| p.0 == style || (style == "ballroom" && p.0 != "rwc-p"))
            .map(|(_, s)| s)
            .collect();
        let set = if style == "ballroom" || style == "rwc-p" {
            style.to_string()
        } else {
            format!("ballroom/{style}")
        };
        beats_row("known_beats", &set, style, &of.iter().map(|s| &s.0).collect::<Vec<_>>());
        if style == "ballroom" || style == "rwc-p" {
            beats_row(
                "known_beats",
                &format!("{style}, counted"),
                &format!("{style}, counted"),
                &of.iter().map(|s| &s.2).collect::<Vec<_>>(),
            );
            let n = of.len().max(1) as f64;
            let mean = |k: usize| 100.0 * of.iter().map(|s| s.1[k]).sum::<f64>() / n;
            for (k, score) in [
                "first 10 s known ahead",
                "first 10 s counted through",
                "first 10 s as it plays",
            ]
            .into_iter()
            .enumerate()
            {
                scores::row("known_beats", style, score, mean(k));
            }
            firsts.push(format!(
                "{style}: of the beats in a piece's first ten seconds {:.1}% are counted (F) known ahead, {:.1}% as the grid counted them while the file was heard through, {:.1}% hearing it as it plays",
                mean(0),
                mean(1),
                mean(2)
            ));
            let by = of.iter().fold([[0; 4]; SLICES], |all, s| {
                std::array::from_fn(|i| std::array::from_fn(|j| all[i][j] + s.3[i][j]))
            });
            let share = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
            firsts.push(format!(
                "{style}: hearing it as it plays, two seconds at a time (of the beats there, counted; of the counts there, of a beat): {}",
                by.iter()
                    .enumerate()
                    .map(|(i, n)| format!(
                        "{}-{} s {:.0}%, {:.0}%",
                        2 * i,
                        2 * i + 2,
                        share(n[1], n[0]),
                        share(n[3], n[2])
                    ))
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
            let bars = of.iter().fold([[0; 2]; SLICES], |all, s| {
                std::array::from_fn(|i| std::array::from_fn(|j| all[i][j] + s.4[i][j]))
            });
            let (n, right) = bars.iter().fold((0, 0), |(n, r), b| (n + b[0], r + b[1]));
            scores::row("known_beats", style, "first 10 s bar 1 as it plays", share(right, n));
            firsts.push(format!(
                "{style}: the bars as it plays, at the marked beats of a piece's first ten seconds the count on one at its place in the bar {:.1}%, two seconds at a time: {}",
                share(right, n),
                bars.iter()
                    .enumerate()
                    .map(|(i, b)| format!("{}-{} s {:.0}%", 2 * i, 2 * i + 2, share(b[1], b[0])))
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }
    }
    for line in firsts {
        println!("{line}");
    }
    let songs: Vec<Track> = super::band::SONGS.iter().map(|name| super::band::song(name)).collect();
    let heard = all_told("band.told", &songs, |song| song.audio.clone());
    let looks = band_looks(&songs);
    println!(
        "song      | beats F  at best | tempo heard / true | meter | bar 1 | hold | first 10 s | as it plays: F, bar 1, hold"
    );
    for (i, (song, told)) in songs.iter().zip(&heard).enumerate() {
        let (k, first, _, _, _) = of(&song.truth, told, looks.get(i).map_or(&[], Vec::as_slice));
        let live = kept(&song.truth, told);
        let t = &k.time;
        if song.truth.beats.is_empty() {
            println!(
                "{:9} | no beat: hold {:.2} on average (as it plays {:.2})",
                song.name, t.lock, live.time.lock
            );
            continue;
        }
        println!(
            "{:9} | {:6.1}   {:6.1}  | {:8.1} / {:5.1}   | {} / {} | {:4.0}% | {:4.2} | {:9.1}  | {:5.1} {:4.0}% {:4.2}",
            song.name,
            100.0 * t.beats,
            100.0 * t.best.0,
            t.tempo,
            t.true_tempo,
            k.heard_meter,
            k.meter,
            100.0 * t.downbeats,
            t.lock,
            100.0 * first[0],
            100.0 * live.time.beats,
            100.0 * live.time.downbeats,
            live.time.lock,
        );
    }
}

/// How soon a song's beats settle as a file is heard through
/// (survey.rs): its beats are found in all of it heard so far after its
/// first twenty seconds, and again each time it has been heard twice as
/// far. For each of those, of the pieces long enough: in how many the
/// beats found then are the ones found in the whole piece (the tempo to
/// within 4%, the beat to within 0.15 of one, at nine places in ten over
/// the first quarter of what had been heard), and in how many the bars
/// are too. And the same of the beats the grid counted as the file was
/// heard through, which are what there is to go by until the first.
#[test]
#[ignore = "needs the recordings; prints a table"]
fn map_settles() {
    /// Whether the beats are the same, and the bars: found in what was
    /// heard, and as the grid counted them.
    type Settled = ((bool, bool), (bool, bool));
    const UP_TO: [usize; 4] = [20, 40, 80, 160];
    // Whether two songs' time is the same over the first `seconds`: the
    // beats, and the bars with them.
    let same = |a: &Song, b: &Song, seconds: f64| {
        let (mut beats, mut bars, mut all) = (0, 0, 0);
        for step in 2..(seconds * 2.0) as usize {
            let at = step as f64 * 0.5;
            all += 1;
            let (Some(a), Some(b)) = (a.at(at), b.at(at)) else {
                continue;
            };
            let (a, b) = (a.time, b.time);
            let apart = (a.beats.fract() - b.beats.fract() + 0.5).rem_euclid(1.0) - 0.5;
            if (a.period / b.period - 1.0).abs() < 0.04 && apart.abs() < 0.15 {
                beats += 1;
                // (The beat each is on: the nearer whole count.)
                let of_bar =
                    |k: &super::grid::Known| (k.beats.round() as i64 - k.first as i64).rem_euclid(k.meter as i64);
                bars += (a.meter == b.meter && of_bar(&a) == of_bar(&b)) as usize;
            }
        }
        (beats * 10 >= all * 9, bars * 10 >= all * 9)
    };
    let pieces = chosen();
    let scores = each(&pieces, |(_, _, _, _, told)| {
        let m = moments(told);
        let whole = Song::of(whole::map(&m));
        let counted = surveyed(told, &[]).counted();
        let mut out = Vec::new();
        for seconds in UP_TO {
            if m.len() < seconds * 110 {
                break;
            }
            let then = Song::of(whole::map(&m[..seconds * 100]));
            let quarter = seconds as f64 / 4.0;
            out.push((same(&then, &whole, quarter), same(&counted, &whole, quarter)));
        }
        out
    });
    println!("                         | found in what was heard | as the grid counted them");
    println!("       heard to   pieces |  beats    bars          |  beats    bars");
    for (set, name) in [(false, "ballroom"), (true, "rwc-p")] {
        for (k, seconds) in UP_TO.iter().enumerate() {
            let of: Vec<_> = pieces
                .iter()
                .zip(&scores)
                .filter(|(p, s)| (p.0 == "rwc-p") == set && s.len() > k)
                .map(|(_, s)| s[k])
                .collect();
            if of.is_empty() {
                continue;
            }
            let share =
                |f: &dyn Fn(&Settled) -> bool| 100.0 * of.iter().filter(|s| f(s)).count() as f64 / of.len() as f64;
            println!(
                "{name:9} {seconds:4} s   {:5} |  {:4.0}%   {:4.0}%          |  {:4.0}%   {:4.0}%",
                of.len(),
                share(&|s| s.0.0),
                share(&|s| s.0.1),
                share(&|s| s.1.0),
                share(&|s| s.1.1),
            );
        }
    }
}

/// How soon the grid has a piece's beats when the piece comes after
/// another, as the next song does when music plays on: each piece heard
/// alone, heard straight after another (of some other style), and heard
/// after it and two seconds of silence. For each: how many of its beats
/// in its first ten seconds are counted and how many after that (F, as
/// heard), how often the tempo is the music's, and how long it is until
/// the beats counted are the piece's (the first five seconds in which
/// eight in ten are, at the level heard or at twice or half it).
#[test]
#[ignore = "needs the recordings; prints a table"]
fn after_another() {
    let pieces = chosen();
    // (How long of the piece before is played: all of a ballroom excerpt,
    // forty seconds of a song.)
    const BEFORE: usize = (40.0 / PACE) as usize;
    const GAP: f64 = 2.0;
    // The beats counted in frames, and when they are first a piece's.
    let counted = |frames: &[judge::Frame]| -> Vec<f64> {
        frames
            .windows(2)
            .filter(|w| w[1].beats.floor() > w[0].beats.floor())
            .map(|w| w[1].t)
            .collect()
    };
    let caught = |beats: &[f64], heard: &[f64]| -> Option<f64> {
        let within = |list: &[f64], from: f64| -> Vec<f64> {
            list.iter().copied().filter(|&t| t >= from && t < from + 5.0).collect()
        };
        let end = beats.last().copied().unwrap_or(0.0);
        (0..)
            .map(|k| k as f64 * 0.5)
            .take_while(|&from| from + 5.0 <= end)
            .find(|&from| {
                let (truth, heard) = (within(beats, from), within(heard, from));
                let mut doubled = Vec::new();
                for w in heard.windows(2) {
                    doubled.extend([w[0], 0.5 * (w[0] + w[1])]);
                }
                let halves = [0, 1].map(|k| heard.iter().copied().skip(k).step_by(2).collect::<Vec<f64>>());
                [&heard, &doubled, &halves[0], &halves[1]]
                    .into_iter()
                    .any(|h| judge::f_measure(&truth, h, 0.07) >= 0.8)
            })
    };
    let quiet = |seconds: f64| -> Vec<Told> {
        (0..(seconds / PACE) as usize)
            .map(|i| {
                let mut hop = Told::of(&[0.0; Told::NUMBERS]);
                (hop.kick, hop.snare, hop.hat, hop.note, hop.chord) = (None, None, None, None, None);
                // (The analyzer says the music is gone a little under a
                // second and a half into a silence.)
                hop.live = (i as f64 * PACE) < 1.43;
                hop
            })
            .collect()
    };
    println!("                            | beats F          | tempo  | the piece's beats | begun again");
    println!("set       heard      pieces | first 10 s after | right  | after  never      | times a piece");
    for set in ["ballroom", "rwc-p"] {
        let of: Vec<&Marked> = pieces.iter().filter(|p| (p.0 == "rwc-p") == (set == "rwc-p")).collect();
        let n = of.len();
        if n < 4 {
            continue;
        }
        let jobs: Vec<(usize, usize)> = (0..3).flat_map(|how| (0..n).map(move |i| (how, i))).collect();
        let scores = each(&jobs, |&(how, i)| {
            let (_, beats, firsts, meter, told) = of[i];
            let before = &of[(i + n / 2 + 3) % n].4;
            let before = &before[..before.len().min(BEFORE)];
            let mut all: Vec<Told> = Vec::new();
            match how {
                0 => {}
                1 => all.extend_from_slice(before),
                _ => {
                    all.extend_from_slice(before);
                    all.extend(quiet(GAP));
                }
            }
            let from = all.len();
            all.extend_from_slice(told);
            if how == 2 {
                // (And that it is back, a tenth of a second into it.)
                for hop in all[from..].iter_mut().take((0.1 / PACE) as usize) {
                    hop.live = false;
                }
            }
            let (frames, grid) = replay(&all);
            let frames: Vec<judge::Frame> = frames[from..]
                .iter()
                .map(|f| judge::Frame {
                    t: f.t - from as f64 * PACE,
                    ..*f
                })
                .collect();
            let truth = Truth {
                seconds: told.len() as f64 * PACE,
                beats: beats.clone(),
                downbeats: firsts.clone(),
                meter: *meter,
                ..Truth::default()
            };
            let time = judge::time(&truth, &frames);
            (
                early(&truth, &frames),
                time.beats,
                (time.tempo / time.true_tempo - 1.0).abs() < 0.04,
                caught(beats, &counted(&frames)),
                grid.begun(),
                grid.song_log.clone(),
                from as f64 * PACE,
                all.len() as f64 * PACE,
            )
        });
        for (how, name) in ["alone", "after one", "after a gap"].into_iter().enumerate() {
            let of: Vec<_> = jobs
                .iter()
                .zip(&scores)
                .filter(|(j, _)| j.0 == how)
                .map(|(_, s)| s)
                .collect();
            let m = of.len() as f64;
            let mut found: Vec<f64> = of.iter().filter_map(|s| s.3).collect();
            found.sort_by(f64::total_cmp);
            println!(
                "{set:9} {name:11} {:5} |      {:5.1} {:5.1} |  {:3.0}%  | {:4.1} s  {:3.0}%      | {:4.2}",
                of.len(),
                100.0 * of.iter().map(|s| s.0).sum::<f64>() / m,
                100.0 * of.iter().map(|s| s.1).sum::<f64>() / m,
                100.0 * of.iter().filter(|s| s.2).count() as f64 / m,
                found.get(found.len() / 2).copied().unwrap_or(0.0),
                100.0 - 100.0 * found.len() as f64 / m,
                of.iter().map(|s| s.4 as f64).sum::<f64>() / m,
            );
            for (score, value) in [
                ("pieces", of.len() as f64),
                ("first 10 s F", 100.0 * of.iter().map(|s| s.0).sum::<f64>() / m),
                ("after F", 100.0 * of.iter().map(|s| s.1).sum::<f64>() / m),
                ("tempo right %", 100.0 * of.iter().filter(|s| s.2).count() as f64 / m),
                (
                    "beats caught after s",
                    found.get(found.len() / 2).copied().unwrap_or(0.0),
                ),
                ("beats never caught %", 100.0 - 100.0 * found.len() as f64 / m),
                ("begun again a piece", of.iter().map(|s| s.4 as f64).sum::<f64>() / m),
            ] {
                scores::row("after_another", &format!("{set}/{name}"), score, value);
            }
        }
        // Another song, as the grid tells one: how often the piece's
        // beginning is told (within its first ten seconds), how long into
        // it, and how many times a minute one is told that is not there.
        println!("set       heard       | another song told  | wrongly, a minute");
        for (how, name) in ["alone", "after one", "after a gap"].into_iter().enumerate() {
            let (mut told, mut wrong, mut minutes, mut pieces) = (Vec::new(), 0usize, 0.0, 0usize);
            for (_, s) in jobs.iter().zip(&scores).filter(|(j, _)| j.0 == how) {
                let (log, from, length) = (&s.5, s.6, s.7);
                (minutes, pieces) = (minutes + length / 60.0, pieces + 1);
                let mut first = None;
                for &at in log {
                    if how > 0 && at >= from - 0.5 && at < from + 10.0 {
                        first = first.or(Some(at - from));
                    } else {
                        wrong += 1;
                    }
                }
                told.extend(first);
            }
            told.sort_by(f64::total_cmp);
            println!(
                "{set:9} {name:11} |  {:3.0}%  after {:3.1} s |  {:5.3}",
                100.0 * told.len() as f64 / pieces.max(1) as f64,
                told.get(told.len() / 2).copied().unwrap_or(0.0),
                wrong as f64 / minutes,
            );
            for (score, value) in [
                ("another song told %", 100.0 * told.len() as f64 / pieces.max(1) as f64),
                (
                    "another song told after s",
                    told.get(told.len() / 2).copied().unwrap_or(0.0),
                ),
                ("wrong tells a minute", wrong as f64 / minutes),
            ] {
                scores::row("after_another", &format!("{set}/{name}"), score, value);
            }
        }
    }
}

/// How evenly a count ran between two times (seconds), from where it
/// stood after every hop. Of the frames of a picture drawn 240 times a
/// second to sound that comes ten milliseconds at a time, as most sound
/// cards hand it over: how many, and at how many of them the count went
/// back, which a picture waits out (`Grid::show`; between one arrival and
/// the next the picture runs the count on at its tempo, as the analyzer
/// has it do, and each arrival puts it where the count is). Of the
/// twentieths of a second: how many, and in how many the count ran more
/// than a quarter off its own pace, the middle one of the second about
/// them. And of the hops: how many, and at how many the count shown was
/// the pulse net's.
fn evenness(frames: &[judge::Frame], from: f64, to: f64) -> [usize; 6] {
    const FPS: f64 = 240.0;
    const ARRIVES: f64 = 2.0 * PACE;
    const SPAN: usize = 10;
    let to = to.min(frames.len() as f64 * PACE);
    let mut out = [0; 6];
    // The picture.
    let mut last = None;
    for i in (from * FPS).ceil() as usize.. {
        let t = i as f64 / FPS;
        if t >= to {
            break;
        }
        let arrival = (t / ARRIVES).floor();
        let Some(f) = frames.get((2 * arrival as usize).wrapping_sub(1)) else {
            continue;
        };
        let shown = f.beats + 0.98 * (t - arrival * ARRIVES) * f.tempo as f64 / 60.0;
        if let Some(last) = last {
            out[0] += 1;
            out[1] += (shown < last - 1e-9) as usize;
        }
        last = Some(shown);
    }
    // The count's own pace.
    let at = |span: usize| frames[span * SPAN].beats;
    let spans = ((from / PACE).ceil() as usize).div_ceil(SPAN)..((to / PACE) as usize).saturating_sub(1) / SPAN;
    let steps: Vec<f64> = spans.map(|j| at(j + 1) - at(j)).collect();
    for (j, step) in steps.iter().enumerate() {
        let mut about = steps[j.saturating_sub(10)..(j + 11).min(steps.len())].to_vec();
        about.sort_by(f64::total_cmp);
        let pace = about[about.len() / 2];
        out[2] += 1;
        out[3] += ((step - pace).abs() > 0.25 * pace) as usize;
    }
    // Whose count.
    for f in frames.iter().filter(|f| f.t >= from && f.t < to) {
        out[4] += 1;
        out[5] += f.led as usize;
    }
    out
}

/// How evenly the count shown runs where there is no music to count:
/// where people talk, each recording heard by itself (the singers saying
/// their words and the interviews of `capture::real_talk`, or the talk
/// `BUTTERCANDY_SPEECH` names); where nothing plays at all, which through
/// a microphone is the room; and where the talk comes straight after
/// music, a minute of it after forty seconds of a piece. There is no beat
/// in any of it, so a count can do no better than run on; one that follows
/// what is no beat creeps and leaps, and a picture drawn by it stutters.
/// `evenness` says what is counted. Beside it, the same of the recordings
/// with marked beats, where they are there: their first ten seconds, in
/// which the count finds the beat, and the rest.
///
/// And what the talk costs the music that comes after it: each piece heard
/// straight after a minute of talk, how many of its beats are counted in
/// its first ten seconds and how many after that (F, as `after_another`
/// has them for a piece that comes after another), and how evenly the
/// count runs in those ten seconds.
///
/// `BUTTERCANDY_HELD` hears the other people and the other pieces.
#[test]
#[ignore = "needs the recordings; prints a table"]
fn count_in_talk() {
    /// No more of one recording than this is heard, and nothing for so
    /// long (seconds); and the count is watched from so far in, where it
    /// is not a piece of music.
    const LONG: f64 = 300.0;
    const NOTHING: f64 = 60.0;
    const FROM: f64 = 2.0;
    /// How much of a piece is played before talk, and how much talk
    /// before a piece or after one (seconds).
    const BEFORE: f64 = 40.0;
    const TALKED: f64 = 60.0;
    let held = std::env::var_os("BUTTERCANDY_HELD").is_some();
    let who = if held { capture::Who::Held } else { capture::Who::Chosen };
    let half = if held { "-held" } else { "" };
    let mut sets: Vec<(String, String, Vec<capture::Take>)> = match capture::given_talk(who) {
        Some(takes) => {
            let dir = PathBuf::from(std::env::var_os("BUTTERCANDY_SPEECH").unwrap_or_default());
            let named = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
            vec![("given talk".into(), format!("talk-given-{named}{half}.told"), takes)]
        }
        None => {
            let [singers, interviews] = capture::real_talk(who);
            vec![
                ("singers talking".into(), format!("talk-singers{half}.told"), singers),
                ("interviews".into(), format!("talk-interviews{half}.told"), interviews),
            ]
        }
    };
    sets.retain(|(name, _, takes)| {
        if takes.is_empty() {
            println!("{name}: not there (looked in {})", capture::teaching_sets().display());
        }
        !takes.is_empty()
    });
    let mut rows: Vec<(String, usize, f64, [usize; 6])> = Vec::new();
    let mut add = |name: &str, heard: &[Vec<Told>], from: f64, to: f64| {
        let all = each(heard, |told| {
            let (frames, _) = replay(told);
            (evenness(&frames, from, to), (frames.len() as f64 * PACE).min(to) - from)
        });
        let mut sum = [0; 6];
        let mut seconds = 0.0;
        for (one, long) in &all {
            for (sum, one) in sum.iter_mut().zip(one) {
                *sum += one;
            }
            seconds += long.max(0.0);
        }
        rows.push((name.to_owned(), heard.len(), seconds / 60.0, sum));
    };
    let mut talks: Vec<Vec<Told>> = Vec::new();
    for (name, kept, takes) in &sets {
        let heard = all_told(kept, takes, |take| {
            let said = capture::said_in(take);
            let most = (LONG * RATE as f64) as usize;
            said.iter().take(most).flat_map(|&m| [m, m]).collect()
        });
        if std::env::var_os("BUTTERCANDY_EACH").is_some() {
            for (take, told) in takes.iter().zip(&heard) {
                let (frames, _) = replay(told);
                let e = evenness(&frames, FROM, f64::INFINITY);
                println!(
                    "  {:24} {:5.0} s | back {:5.1}% | off {:5.1}%",
                    take.name,
                    told.len() as f64 * PACE,
                    100.0 * e[1] as f64 / e[0].max(1) as f64,
                    100.0 * e[3] as f64 / e[2].max(1) as f64,
                );
            }
        }
        add(name, &heard, FROM, f64::INFINITY);
        talks.extend(heard);
    }
    let nothing = all_told("talk-nothing.told", &[()], |_| {
        vec![0.0; 2 * (NOTHING * RATE as f64) as usize]
    });
    add("nothing playing", &nothing, FROM, f64::INFINITY);
    let pieces = chosen();
    for (rwc, set) in [(false, "ballroom"), (true, "rwc-p")] {
        let heard: Vec<Vec<Told>> = pieces
            .iter()
            .filter(|p| (p.0 == "rwc-p") == rwc)
            .map(|p| p.4.clone())
            .collect();
        if !heard.is_empty() {
            add(&format!("{set}, first ten seconds"), &heard, 0.0, 10.0);
            add(&format!("{set}, after them"), &heard, 10.0, f64::INFINITY);
        }
    }
    // Talk after music, and music after talk: of the longer recordings,
    // a minute from here and a minute from there.
    let long: Vec<&Vec<Told>> = talks.iter().filter(|t| t.len() as f64 * PACE >= 1.5 * TALKED).collect();
    let mut after_talk: Vec<(String, usize, f64, f64)> = Vec::new();
    if !long.is_empty() && !pieces.is_empty() {
        let most = (TALKED / PACE) as usize;
        let part = |i: usize| -> &[Told] {
            let talk = long[i % long.len()];
            let at = (i / long.len() * (20.0 / PACE) as usize) % (talk.len() - most);
            &talk[at..at + most]
        };
        let jobs: Vec<usize> = (0..(8 * long.len()).min(pieces.len())).collect();
        let all = each(&jobs, |&k| {
            let before = &pieces[(k * 37 + 5) % pieces.len()].4;
            let before = &before[..before.len().min((BEFORE / PACE) as usize)];
            let told: Vec<Told> = before.iter().chain(part(k)).copied().collect();
            let (frames, _) = replay(&told);
            let from = before.len() as f64 * PACE + FROM;
            (
                evenness(&frames, from, f64::INFINITY),
                frames.len() as f64 * PACE - from,
            )
        });
        let mut sum = [0; 6];
        let mut seconds = 0.0;
        for (one, long) in &all {
            for (sum, one) in sum.iter_mut().zip(one) {
                *sum += one;
            }
            seconds += long.max(0.0);
        }
        rows.push(("talk after a piece".to_owned(), all.len(), seconds / 60.0, sum));
        let jobs: Vec<usize> = (0..pieces.len()).collect();
        let scores = each(&jobs, |&i| {
            let (_, beats, firsts, meter, told) = &pieces[i];
            let mut all: Vec<Told> = part(i).to_vec();
            let from = all.len();
            all.extend_from_slice(told);
            let (frames, _) = replay(&all);
            let frames: Vec<judge::Frame> = frames[from..]
                .iter()
                .map(|f| judge::Frame {
                    t: f.t - from as f64 * PACE,
                    ..*f
                })
                .collect();
            let truth = Truth {
                seconds: told.len() as f64 * PACE,
                beats: beats.clone(),
                downbeats: firsts.clone(),
                meter: *meter,
                ..Truth::default()
            };
            (
                early(&truth, &frames),
                judge::time(&truth, &frames).beats,
                evenness(&frames, 0.0, 10.0),
            )
        });
        for (rwc, set) in [(false, "ballroom"), (true, "rwc-p")] {
            let of: Vec<_> = pieces
                .iter()
                .zip(&scores)
                .filter(|(p, _)| (p.0 == "rwc-p") == rwc)
                .map(|(_, s)| s)
                .collect();
            if of.is_empty() {
                continue;
            }
            let m = of.len() as f64;
            after_talk.push((
                format!("{set} after talk"),
                of.len(),
                100.0 * of.iter().map(|s| s.0).sum::<f64>() / m,
                100.0 * of.iter().map(|s| s.1).sum::<f64>() / m,
            ));
            let mut sum = [0; 6];
            for s in &of {
                for (sum, one) in sum.iter_mut().zip(s.2) {
                    *sum += one;
                }
            }
            rows.push((format!("{set} after talk, first ten"), of.len(), m * 10.0 / 60.0, sum));
        }
    }
    println!("heard after a minute of talk  pieces | beats F: first 10 s  after");
    for (name, n, first, after) in &after_talk {
        println!("{name:29} {n:6} |          {first:5.1}      {after:5.1}");
        scores::row("count_in_talk", name, "first 10 s F", *first);
        scores::row("count_in_talk", name, "after F", *after);
    }
    println!("what is heard                 pieces minutes | goes back | off its pace | the net's count");
    for (name, pieces, minutes, e) in &rows {
        let share = |k: usize| 100.0 * e[k + 1] as f64 / e[k].max(1) as f64;
        println!(
            "{name:29} {pieces:6} {minutes:7.1} | {:7.2}%  | {:9.2}%   | {:8.1}%",
            share(0),
            share(2),
            share(4)
        );
        for (score, k) in [
            ("picture goes back %", 0),
            ("off its pace %", 2),
            ("the net's count %", 4),
        ] {
            scores::row("count_in_talk", name, score, share(k));
        }
    }
}

/// How long finding a song's beats in the whole of it takes (whole.rs),
/// on one thread: for the longest of the RWC popular songs, and for an
/// hour made of it over and over, as a long mix would be.
#[test]
#[ignore = "needs the recordings; prints a table"]
fn map_takes() {
    let pieces = chosen();
    let Some((_, _, _, _, told)) = pieces.iter().max_by_key(|p| p.4.len()) else {
        return;
    };
    let song = moments(told);
    let hour: Vec<whole::Moment> = song.iter().cycle().take(360_000).copied().collect();
    for (name, m) in [("a song", &song), ("an hour", &hour)] {
        let start = std::time::Instant::now();
        let map = whole::map(m);
        println!(
            "{name}: {:.0} s of music, {} beats, found in {:.0} ms",
            m.len() as f64 / whole::RATE,
            map.beats.len(),
            start.elapsed().as_secs_f64() * 1000.0
        );
    }
}

/// How plainly a song heard whole has its beats (`Map::held`), beside
/// how firmly the grid holds the same music as it hears it: for each of
/// the band's songs and each style of the recordings, both on average
/// after the first ten seconds; what the map's is made of (how far the
/// tempo stands out, how much the beats catch, how far off the tempo
/// they are apart); and the share of the pieces that each has under 0.3,
/// which is where a picture stops going by the beat.
#[test]
#[ignore = "needs the recordings; prints a table"]
fn plain_beats() {
    /// The grid's hold, the map's, and what the map's is of.
    type Plain = (f32, f32, [f32; 5]);
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
    let of = |told: &Vec<Told>| {
        let (frames, _) = replay(told);
        let live: Vec<f32> = frames.iter().filter(|f| f.t >= 10.0).map(|f| f.lock).collect();
        let m = moments(told);
        let map = whole::map(&m);
        let held: Vec<f32> = map
            .beats
            .iter()
            .zip(&map.held)
            .filter(|(t, _)| **t >= 10.0)
            .map(|(_, h)| *h)
            .collect();
        let plain: Vec<[f32; 5]> = whole::plain(&m)
            .into_iter()
            .filter(|(t, _)| *t >= 10.0)
            .map(|(_, p)| p)
            .collect();
        let made = [0, 1, 2, 3, 4].map(|k| mean(&plain.iter().map(|p| p[k]).collect::<Vec<f32>>()));
        (mean(&live), mean(&held), made)
    };
    println!("                    | hold, on average | under 0.3, %  | the map's is of                       | least");
    println!("             pieces | grid   map       | grid   map    | stands catches   off   again  loud   | loud");
    let row = |name: &str, scores: &[&Plain]| {
        let n = scores.len().max(1) as f32;
        let under = |f: &dyn Fn(&Plain) -> f32| 100.0 * scores.iter().filter(|s| f(s) < 0.3).count() as f32 / n;
        println!(
            "{name:15} {:4} | {:4.2}   {:4.2}      | {:4.0}   {:4.0}    | {:5.2}  {:5.2}   {:5.3}  {:5.2}  {:5.2}  | {:5.2}",
            scores.len(),
            scores.iter().map(|s| s.0).sum::<f32>() / n,
            scores.iter().map(|s| s.1).sum::<f32>() / n,
            under(&|s| s.0),
            under(&|s| s.1),
            scores.iter().map(|s| s.2[0]).sum::<f32>() / n,
            scores.iter().map(|s| s.2[1]).sum::<f32>() / n,
            scores.iter().map(|s| s.2[2]).sum::<f32>() / n,
            scores.iter().map(|s| s.2[3]).sum::<f32>() / n,
            scores.iter().map(|s| s.2[4]).sum::<f32>() / n,
            scores.iter().map(|s| s.2[4]).fold(f32::MAX, f32::min),
        );
    };
    let songs: Vec<Track> = super::band::SONGS.iter().map(|name| super::band::song(name)).collect();
    let heard = all_told("band.told", &songs, |song| song.audio.clone());
    let scores = each(&heard, of);
    for (song, score) in songs.iter().zip(&scores) {
        row(song.name, &[score]);
    }
    let pieces = chosen();
    let scores = each(&pieces, |(_, _, _, _, told)| of(told));
    let mut styles: Vec<&str> = pieces.iter().map(|p| p.0).collect();
    styles.dedup();
    for style in styles {
        let of: Vec<_> = pieces
            .iter()
            .zip(&scores)
            .filter(|(p, _)| p.0 == style)
            .map(|(_, s)| s)
            .collect();
        row(style, &of);
    }
}

/// How many moments after a kick or a snare sounds (where its hit is
/// kept) the new sound it brought stands highest: for each lag, how much
/// of the hits' curve falls on the new sound's that much later.
#[test]
#[ignore = "needs the recordings; prints a table"]
fn hit_lag() {
    let pieces = chosen();
    let sums = each(&pieces, |(_, _, _, _, told)| {
        let m = moments(told);
        let new = whole::stand_out(&m.iter().map(|m| m.new).collect::<Vec<f32>>());
        let mut out = [[0.0f64; 15]; 2];
        for (v, out) in out.iter_mut().enumerate() {
            let hits: Vec<usize> = m
                .iter()
                .enumerate()
                .filter(|(_, m)| m.hits[v] > 0.0)
                .map(|(i, _)| i)
                .collect();
            for (lag, o) in out.iter_mut().enumerate() {
                let sum: f32 = hits
                    .iter()
                    .filter_map(|&i| (i + lag).checked_sub(3).and_then(|j| new.get(j)))
                    .sum();
                *o = sum as f64 / hits.len().max(1) as f64;
            }
        }
        out
    });
    for (v, name) in ["kick", "snare"].iter().enumerate() {
        let row: Vec<String> = (0..15)
            .map(|lag| {
                format!(
                    "{:+}:{:.2}",
                    lag as i32 - 3,
                    sums.iter().map(|s| s[v][lag]).sum::<f64>() / sums.len() as f64
                )
            })
            .collect();
        println!("{name}: {}", row.join(" "));
    }
}

/// A yardstick: the beats and bars the Beat This! tracker found in the
/// same recordings (kept beside them, under `_yardstick`, and no part of
/// this program), scored as `whole_beats` scores this program's. Twice:
/// by the tracker as it is given out (`final0`, which was taught on these
/// very recordings, so it is the most there is to be had), and by the
/// ones each taught without the piece it is asked of (`folds`, the fair
/// one). `BUTTERCANDY_YARDSTICK` names other runs kept there instead
/// (`live`, the same makers' tracker that hears as the music plays).
#[test]
#[ignore = "needs the recordings and the yardstick's beats; prints a table"]
fn yardstick() {
    let held = std::env::var("BUTTERCANDY_HELD").is_ok() as usize;
    let read = |path: &PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    let dir = root().join("_yardstick/beat-this");
    // Each piece of the half: its style, its name, and its marks.
    let mut pieces = Vec::new();
    for (i, (style, name, _, marks)) in ballroom().iter().enumerate() {
        if i % 2 == held {
            pieces.push((*style, format!("ballroom/{name}"), marked_beats(&read(marks))));
        }
    }
    for (i, (name, _, marks)) in rwc().iter().enumerate() {
        if i % 2 == held {
            let beats: Vec<Vec<f64>> = table(&read(&marks[0]), ';').collect();
            pieces.push((
                "rwc-p",
                format!("rwc-p/{name}"),
                (
                    beats.iter().map(|b| b[0]).collect(),
                    beats.iter().filter(|b| b[1] == 1.0).map(|b| b[0]).collect(),
                    beats.iter().map(|b| b[1] as usize).max().unwrap_or(4),
                ),
            ));
        }
    }
    let ways = std::env::var("BUTTERCANDY_YARDSTICK").unwrap_or_else(|_| "final0,folds".to_owned());
    for way in ways.split(',') {
        let scores: Vec<Option<Whole>> = pieces
            .iter()
            .map(|(_, name, (beats, firsts, meter))| {
                let text = std::fs::read_to_string(dir.join(way).join(format!("{name}.beats"))).ok()?;
                // Each beat found and which of its bar it is (0 before
                // the first bar found: counted back from that bar).
                let found: Vec<(f64, usize)> = text
                    .lines()
                    .filter_map(|line| {
                        let mut words = line.split_whitespace();
                        Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
                    })
                    .collect();
                let m = found.iter().map(|f| f.1).max().unwrap_or(4).clamp(2, 7);
                let first = found.iter().position(|f| f.1 == 1).unwrap_or(0);
                // (`bars` holds, for each beat, a beat that begins its
                // bar, as a place among the beats.)
                let map = whole::Map {
                    beats: found.iter().map(|f| f.0).collect(),
                    held: Vec::new(),
                    bars: found
                        .iter()
                        .enumerate()
                        .map(|(i, &(_, n))| {
                            let begins = if n == 0 { first % m } else { (i + m - (n - 1) % m) % m };
                            (m as u8, begins as u8)
                        })
                        .collect(),
                };
                Some(whole_of(beats, firsts, *meter, &map))
            })
            .collect();
        println!(
            "{way}: {} of {} pieces have beats",
            scores.iter().flatten().count(),
            pieces.len()
        );
        println!(
            "style             pieces |   all  10 s  best |   x1 | meter bar 1 | bar 1 where beats and meter are right"
        );
        let mut styles: Vec<&str> = pieces.iter().map(|p| p.0).collect();
        styles.dedup();
        styles.insert(styles.len().saturating_sub(1), "ballroom");
        for style in styles {
            let of: Vec<&Whole> = pieces
                .iter()
                .zip(&scores)
                .filter(|(p, _)| p.0 == style || (style == "ballroom" && p.0 != "rwc-p"))
                .filter_map(|(_, s)| s.as_ref())
                .collect();
            let n = of.len().max(1) as f64;
            let mean = |f: &dyn Fn(&Whole) -> f64| of.iter().map(|w| f(w)).sum::<f64>() / n;
            let right: Vec<&&Whole> = of.iter().filter(|w| w.all >= 0.8 && w.meter == w.true_meter).collect();
            println!(
                "{style:19} {:4} | {:5.1} {:5.1} {:5.1} | {:4.0} | {:4.0}% {:4.0}% | {:4.0}% of {:3}",
                of.len(),
                100.0 * mean(&|w| w.all),
                100.0 * mean(&|w| w.late_on),
                100.0 * mean(&|w| w.best.0),
                100.0
                    * of.iter()
                        .filter(|w| (w.tempo / w.true_tempo - 1.0).abs() < 0.04)
                        .count() as f64
                    / n,
                100.0 * of.iter().filter(|w| w.meter == w.true_meter).count() as f64 / n,
                100.0 * mean(&|w| w.firsts),
                100.0 * right.iter().map(|w| w.firsts).sum::<f64>() / right.len().max(1) as f64,
                right.len(),
            );
        }
    }
}

/// A yardstick for the form: the parts the All-In-One analyzer found in
/// the RWC songs (kept under `_yardstick`, and no part of this program:
/// a line for each, from and to in seconds and what it called it), scored
/// as `real_songs` scores the parts this program tells of a file it has
/// heard through. Its changes are every boundary it marks: it names parts
/// more coarsely than the markings do, a verse where they have verse A and
/// verse B, and marks the boundary between the two all the same. Two
/// moments are of one part where it gives them one name, so they are less
/// often one as marked.
#[test]
#[ignore = "needs the recordings and the yardstick's parts; prints a line"]
fn yardstick_parts() {
    let held = std::env::var("BUTTERCANDY_HELD").is_ok() as usize;
    let dir = root().join("_yardstick/allin1/parts");
    let mut scores = Vec::new();
    for (_, (name, _, marks)) in rwc().iter().enumerate().filter(|(i, _)| i % 2 == held) {
        let Ok(text) = std::fs::read_to_string(dir.join(format!("{name}.parts"))) else {
            continue;
        };
        let found: Vec<(f64, f64, &str)> = text
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?, words.next()?))
            })
            .collect();
        let seconds = found.last().map_or(0.0, |f| f.1);
        // (Where the music begins and ends is no part, and no change.)
        let found: Vec<(f64, f64, &str)> = found.into_iter().filter(|f| !matches!(f.2, "start" | "end")).collect();
        let mut names: Vec<&str> = found.iter().map(|f| f.2).collect();
        names.sort_unstable();
        names.dedup();
        // The part at every tenth of a second, as frames tell it: by its
        // name, or (`each`) every stretch it marks a part of its own.
        let frames = |each: bool| -> Vec<judge::Frame> {
            (0..(seconds * 10.0) as usize)
                .map(|i| {
                    let t = i as f64 / 10.0;
                    let at = found.partition_point(|f| f.0 <= t).saturating_sub(1);
                    judge::Frame {
                        t,
                        tempo: 0.0,
                        lock: 0.0,
                        beats: 0.0,
                        first: 0,
                        meter: 4,
                        chord: (0, false),
                        key: (0, false),
                        part: if each {
                            at
                        } else {
                            names.iter().position(|n| *n == found[at].2).unwrap_or(0)
                        },
                        drops: 0.0,
                        build: 0.0,
                        kind: 0,
                        kind_sure: 0.0,
                        hold: 0.0,
                        bar_sure: 0.0,
                        led: false,
                    }
                })
                .collect()
        };
        let sections = marked_sections(&std::fs::read_to_string(&marks[1]).unwrap_or_default());
        let changes = judge::parts_told_by(&sections, seconds, &frames(true), (-3.0, 3.0));
        let named = judge::parts_told_by(&sections, seconds, &frames(false), (-3.0, 3.0));
        scores.push(judge::Parts {
            same: named.same,
            told: named.told,
            ..changes
        });
    }
    let n = scores.len().max(1) as f64;
    let mean = |f: &dyn Fn(&judge::Parts) -> f64| scores.iter().map(f).sum::<f64>() / n;
    println!(
        "all-in-one, {} songs, a song on average: of its changes of part {:.0}% told within 3 s either side, of those told {:.0}% are changes (F {:.1}), told {:+.1} s after; \
         every two moments of one part told as one {:.0}%, of those told as one {:.0}% are (F {:.1}); {:.1} parts told where {:.1} are marked, {:.1} changes told where {:.1} are; by chance {:.1} changes found, not {:.1}",
        scores.len(),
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
    );
}

/// A yardstick for the drums: the hits the ADT_STR transcriber (Melucci,
/// Merialdo and Akama, 2026; taught only on drums made up from MIDI files
/// and one-shot samples, none of these recordings) found in the same
/// recordings, kept under `_yardstick/drums-adt-str/answers` (no part of
/// this program: for each recording a line for each hit, when in seconds
/// and which drum), scored as `real_drums` scores this program's. Its kinds
/// of hit are made our three as the marks' are (a ride or a tambourine is a
/// hat, a side stick a snare, toms and crashes none of them), and a hand
/// clap is a snare. Twice: by the transcriber as it is given out (`given`),
/// and with each 2.56 s window it hears brought to full scale first, as its
/// makers measure it (`leveled`). `BUTTERCANDY_YARDSTICK` names other
/// answers kept there instead.
#[test]
#[ignore = "needs the recordings and the yardstick's hits; prints a table"]
fn yardstick_drums() {
    let dir = root().join("_yardstick/drums-adt-str/answers");
    let ways = std::env::var("BUTTERCANDY_YARDSTICK").unwrap_or_else(|_| "given,leveled".to_owned());
    for way in ways.split(',') {
        println!("{way}:");
        drums_scored("yardstick_drums", way, |piece, _| {
            let path = dir.join(way).join(piece.set).join(format!("{}.hits", piece.name));
            Some(kept_hits(&std::fs::read_to_string(path).ok()?))
        });
    }
}

/// Hits kept as text, a line for each: when (in seconds), and which of the
/// voices (`judge::VOICES`) it is.
pub(super) fn kept_hits(text: &str) -> judge::Heard {
    let mut hits: [Vec<f64>; 4] = Default::default();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        if let (Some(Ok(at)), Some(voice)) = (words.next().map(str::parse::<f64>), words.next())
            && let Some(v) = judge::VOICES.iter().position(|name| *name == voice)
        {
            hits[v].push(at);
        }
    }
    for h in &mut hits {
        h.sort_by(f64::total_cmp);
    }
    judge::Heard {
        hits,
        pitches: Vec::new(),
        frames: Vec::new(),
        trials: Default::default(),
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
    let kept = kept_hits("0.560 kick\n0.560 snare\n0.010 kick\n0.3 tom\nhere 1.0 hat\n1.2 hat\n");
    assert_eq!(kept.hits[0], [0.01, 0.56]);
    assert_eq!(
        (kept.hits[1].len(), kept.hits[2].as_slice(), kept.hits[3].len()),
        (1, &[1.2][..], 0)
    );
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
