//! The pull of the harmony, measured on recordings as the app hears music
//! from elsewhere (with the mind, a hundredth of a second at a time, from
//! the sound alone): the chords and the key it tells, against the chords
//! and the keys that were marked. Nothing here is taught on.
//!
//!   cargo test --release --locked real_pull -- --ignored --nocapture
//!   cargo test --release --locked real_keys -- --ignored --nocapture
//!   cargo test --release --locked keys_across_songs -- --ignored --nocapture
//!
//! - `rwc-p` (as in real.rs): the RWC Music Database, Popular Music (Goto,
//!   Hashiguchi, Nishimura and Oka, 2002), with the AIST Annotation (Goto,
//!   2006), and the chords Cho and Bello marked in its songs. No key is
//!   marked: a song's keys, one after another, are taken from its marked
//!   chords (`key_stretches`), the key of each stretch being the one whose
//!   scale best fits their notes, as teach/marks.py takes one from BTC's.
//! - `aam`: AAM, the Artificial Audio Multitracks (Ostermann and Vatolkin,
//!   CC BY 4.0), whose makers wrote down the key of every part of every
//!   song. Only the tenth kept back from teaching is heard (the songs
//!   numbered in tens); of those, the chosen half are those whose tens are
//!   even.
//!
//! `BUTTERCANDY_HELD` set hears the held half instead (RWC's odd songs,
//! AAM's odd tens), `BUTTERCANDY_SETS=rwc-p` or `aam` only that set,
//! `BUTTERCANDY_EACH` set prints every recording's own line,
//! `BUTTERCANDY_TELLINGS` names a folder `real_keys` writes every chord and
//! key told to (`Tellings`), and `BUTTERCANDY_AAM` names AAM's folder
//! (`~/buttercandy-teach/aam` if not given). `BUTTERCANDY_CHORDS_AFRESH=1` has the harmony net begin again
//! after a silence (pull.rs), and `BUTTERCANDY_KEYS_BY_SONG=1` shows the
//! key heard song by song (harmony.rs).

use std::path::PathBuf;

use crate::audio::analysis::Analysis;
use crate::audio::band::{RATE, Track};
use crate::audio::changes::{self, How};
use crate::audio::harmony::Chord;
use crate::audio::judge::Score;
use crate::audio::player;
use crate::audio::real::{self, each};
use crate::audio::ring::Tap;
use crate::audio::scores;

/// What is kept of a song of the band's as it is heard for the scoreboard,
/// and its score (trials/mod.rs).
#[derive(Default)]
pub struct Band {}

/// The analyzer after a frame of the song, `t` seconds in.
pub fn band_frame(_band: &mut Band, _t: f64, _a: &Analysis) {}

/// The song heard through, against what is known of it (`track.truth`).
pub fn band_song(_band: &mut Band, _track: &Track) {}

/// The lines for the band's songs heard at one frame rate (`set`), after
/// the scoreboard's own.
pub fn band_lines(_set: &str, _songs: &[(&Score, &Band)], _lines: &mut Vec<String>) {}

/// How near a marked change of chord a change told counts as that one
/// (seconds).
const NEAR: f64 = 0.35;
/// How sure of the key the app is once it can be said to have told one.
const KEY_TOLD: f32 = 0.3;
/// A whole song's key is judged from this far in (seconds).
const SETTLED: f64 = 30.0;
/// A told key is judged where one key stands at least this long (seconds),
/// from this far into it.
const KEY_LONG: f64 = 12.0;
const KEY_IN: f64 = 8.0;
/// A change of key counts as told if it is told within this long of it.
const KEY_WITHIN: f64 = 8.0;
/// What a change of key has to be worth where a song's keys are taken from
/// its marked chords: this many seconds of chords that fit the new key
/// perfectly and the old one not at all. (About what eight bars in a
/// distant key come to, there and back: chords fit their own key 0.6 to 0.8
/// better than one a semitone, a tone or a third away.)
const CHANGE: f64 = 5.0;
/// How long after a change of song the key is judged, in three spans.
const AFTER: [f64; 4] = [0.0, 10.0, 30.0, 60.0];

/// How strongly listeners hear each degree of a major and a minor scale
/// as belonging to its key (Krumhansl and Kessler, 1982), from the tonic
/// up: as harmony.rs and teach/truth.py have them.
const MAJOR: [f64; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
const MINOR: [f64; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];

fn held() -> usize {
    std::env::var("BUTTERCANDY_HELD").is_ok() as usize
}

fn half_name() -> &'static str {
    if held() == 1 { "held" } else { "chosen" }
}

fn wanted(set: &str) -> bool {
    std::env::var("BUTTERCANDY_SETS").map_or(true, |sets| sets.split(',').any(|s| s == set))
}

/// Hears `audio` (48 kHz stereo) as the app hears music from elsewhere, a
/// hundredth of a second at a time; after each, `each` is shown the
/// analyzer and how far into the music it is (seconds).
fn hear(audio: &[f32], mut each: impl FnMut(&Analysis, f64)) {
    let tap = Tap::new();
    let mut a = Analysis::new().mindful();
    for (n, chunk) in audio.chunks(2 * RATE as usize / 100).enumerate() {
        tap.push_interleaved(chunk, 2);
        a.update(Some(&tap), 0.01);
        each(&a, (n + 1) as f64 * 0.01);
    }
}

/// A chord as people mark one ("Ab:min", "G:7/3", "N"), read as real.rs
/// reads one: where it is a major or a minor chord (sevenths and the like
/// by their triad); `None` for no chord and for the rest (diminished,
/// augmented, suspended).
fn triad(label: &str) -> Option<Chord> {
    real::marked_chord(label).map(|(root, minor)| Chord { root, minor })
}

/// A note's name ("C", "Ab", "F#") as its pitch class.
fn pitch(name: &str) -> Option<u8> {
    let step = match name.chars().next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let (sharps, flats) = (name.matches('#').count() as i32, name.matches('b').count() as i32);
    Some((step + sharps - flats).rem_euclid(12) as u8)
}

/// A degree of a chord ("3", "b7", "#11", "bb7") as semitones above its
/// root.
fn degree(name: &str) -> Option<u8> {
    let number = name.trim_start_matches(['b', '#']);
    let (sharps, flats) = (name.matches('#').count() as i32, name.matches('b').count() as i32);
    let step = match number.parse::<usize>().ok()? {
        n @ 1..=13 => [0, 2, 4, 5, 7, 9, 11, 12, 14, 16, 17, 19, 21][n - 1],
        _ => return None,
    };
    Some((step + sharps - flats).rem_euclid(12) as u8)
}

/// The notes of a chord as people mark one (in Harte's way: "G:7/3",
/// "C:maj(*3)", "D:sus4(b7)"): which of the twelve sound, and the bass
/// note's; `None` for no chord ("N"), one not known ("X") and a mark not
/// understood.
pub(super) fn marked_notes(label: &str) -> Option<([bool; 12], u8)> {
    let label = label.trim();
    let (head, bass) = match label.split_once('/') {
        Some((head, bass)) => (head, Some(bass)),
        None => (label, None),
    };
    let letters = head.find([':', '(']).unwrap_or(head.len());
    let root = pitch(&head[..letters])?;
    let rest = head[letters..].trim_start_matches(':');
    let (short, list) = match rest.split_once('(') {
        Some((short, list)) => (short, Some(list.strip_suffix(')')?)),
        None => (rest, None),
    };
    let base: &[&str] = match short {
        "" if list.is_some() => &[],
        "" | "maj" => &["1", "3", "5"],
        "min" => &["1", "b3", "5"],
        "dim" => &["1", "b3", "b5"],
        "aug" => &["1", "3", "#5"],
        "maj7" => &["1", "3", "5", "7"],
        "min7" => &["1", "b3", "5", "b7"],
        "7" => &["1", "3", "5", "b7"],
        "dim7" => &["1", "b3", "b5", "bb7"],
        "hdim7" => &["1", "b3", "b5", "b7"],
        "minmaj7" => &["1", "b3", "5", "7"],
        "maj6" => &["1", "3", "5", "6"],
        "min6" => &["1", "b3", "5", "6"],
        "9" => &["1", "3", "5", "b7", "9"],
        "maj9" => &["1", "3", "5", "7", "9"],
        "min9" => &["1", "b3", "5", "b7", "9"],
        "11" => &["1", "3", "5", "b7", "9", "11"],
        "maj11" => &["1", "3", "5", "7", "9", "11"],
        "min11" => &["1", "b3", "5", "b7", "9", "11"],
        "13" => &["1", "3", "5", "b7", "9", "11", "13"],
        "maj13" => &["1", "3", "5", "7", "9", "11", "13"],
        "min13" => &["1", "b3", "5", "b7", "9", "11", "13"],
        "sus2" => &["1", "2", "5"],
        "sus4" => &["1", "4", "5"],
        "5" => &["1", "5"],
        "1" => &["1"],
        _ => return None,
    };
    let mut notes = [false; 12];
    for d in base {
        notes[(root + degree(d)?) as usize % 12] = true;
    }
    for d in list
        .into_iter()
        .flat_map(|l| l.split(','))
        .map(str::trim)
        .filter(|d| !d.is_empty())
    {
        match d.strip_prefix('*') {
            Some(gone) => notes[(root + degree(gone)?) as usize % 12] = false,
            None => notes[(root + degree(d)?) as usize % 12] = true,
        }
    }
    let bass = (root + bass.map_or(Some(0), degree)?) % 12;
    notes[bass as usize] = true;
    Some((notes, bass))
}

/// A marked chord: from when to when (seconds), and its major or minor
/// triad (none where none is marked, or another kind of chord).
type Marked = (f64, f64, Option<Chord>);

/// A stretch of a piece of music in one key: from when to when (seconds),
/// and the key.
type InKey = (f64, f64, Chord);

/// An RWC popular song: its name, where it is, its marked chords, and the
/// keys they stand in.
struct Song {
    name: String,
    audio: PathBuf,
    chords: Vec<Marked>,
    keys: Vec<InKey>,
}

/// The RWC popular songs of the half heard, every other one as in real.rs.
fn rwc_songs() -> Vec<Song> {
    let marks = real::root().join("rwc-annotations/01_annotations_preprocessed/chords/RWC-P");
    real::rwc()
        .into_iter()
        .enumerate()
        .filter(|(i, _)| i % 2 == held())
        .map(|(_, (name, audio, _))| {
            let text = std::fs::read_to_string(marks.join(format!("{name}.csv"))).unwrap_or_default();
            let chords: Vec<Marked> = text
                .lines()
                .skip(1)
                .filter_map(|line| {
                    let mut cells = line.split(';');
                    let (from, to) = (cells.next()?.parse().ok()?, cells.next()?.parse().ok()?);
                    Some((from, to, triad(cells.next()?.trim())))
                })
                .collect();
            let keys = key_stretches(&chords);
            Song {
                name,
                audio,
                chords,
                keys,
            }
        })
        .collect()
}

/// The keys of a song, one after another, taken from its marked chords: of
/// all ways through them, the one whose chords fit the keys they stand in
/// best, each for as long as it lasts, less `CHANGE` for every change of
/// key. How well a chord fits a key is the correlation of its three notes
/// with the key's Krumhansl-Kessler profile; so over one stretch the key is
/// the one whose scale best fits the notes of its chords, as teach/marks.py
/// fits one to a whole song. The first key stands from the song's start,
/// the last for good. None where fewer than ten seconds of chords are
/// marked.
fn key_stretches(chords: &[Marked]) -> Vec<InKey> {
    let chords: Vec<(f64, f64, Chord)> = chords
        .iter()
        .filter_map(|&(from, to, c)| Some((from, to, c?)))
        .collect();
    if chords.iter().map(|c| c.1 - c.0).sum::<f64>() < 10.0 {
        return Vec::new();
    }
    let greatest = |v: &[f64; 24]| (0..24).fold(0, |b, k| if v[k] > v[b] { k } else { b });
    // How well the best way that stands in each key now has done; and, at
    // each chord, the key each such way stood in before it.
    let mut best = [0.0f64; 24];
    let mut came: Vec<[usize; 24]> = Vec::with_capacity(chords.len());
    for &(from, to, chord) in &chords {
        let mut notes = [0.0f64; 12];
        for n in chord.notes() {
            notes[n as usize] = 1.0;
        }
        let top = greatest(&best);
        let was: [usize; 24] = std::array::from_fn(|k| if best[k] >= best[top] - CHANGE { k } else { top });
        best = std::array::from_fn(|k| {
            let key = Chord::of(k);
            let profile = if key.minor { &MINOR } else { &MAJOR };
            let fit = pearson(&notes, |pc| profile[(pc + 12 - key.root as usize) % 12]);
            best[was[k]] - if was[k] == k { 0.0 } else { CHANGE } + (to - from) * fit
        });
        came.push(was);
    }
    // Back through the best of them all, and its stretches.
    let mut key = greatest(&best);
    let mut path = Vec::with_capacity(chords.len());
    for was in came.iter().rev() {
        path.push(key);
        key = was[key];
    }
    let mut out: Vec<InKey> = Vec::new();
    for (&(from, ..), key) in chords.iter().zip(path.into_iter().rev().map(Chord::of)) {
        match out.last_mut() {
            Some(last) if last.2 == key => {}
            Some(last) => {
                last.1 = from;
                out.push((from, f64::INFINITY, key));
            }
            None => out.push((0.0, f64::INFINITY, key)),
        }
    }
    out
}

/// The key standing at `t`, and since when.
fn standing(keys: &[InKey], t: f64) -> Option<(Chord, f64)> {
    let &(from, _, key) = keys.iter().find(|k| t >= k.0 && t < k.1)?;
    Some((key, from))
}

/// The key a told one is judged against at `t`: where one stands for
/// `KEY_LONG` or more, from `KEY_IN` into it.
fn judged(keys: &[InKey], t: f64) -> Option<Chord> {
    let &(from, to, key) = keys.iter().find(|k| t >= k.0 && t < k.1)?;
    (to - from >= KEY_LONG && t >= from + KEY_IN).then_some(key)
}

/// Pearson's correlation between `v` and `p` over the twelve pitch classes.
fn pearson(v: &[f64; 12], p: impl Fn(usize) -> f64) -> f64 {
    let mv = v.iter().sum::<f64>() / 12.0;
    let mp = (0..12).map(&p).sum::<f64>() / 12.0;
    let (mut num, mut dv, mut dp) = (0.0, 0.0, 0.0);
    for (i, &x) in v.iter().enumerate() {
        let (a, b) = (x - mv, p(i) - mp);
        num += a * b;
        dv += a * a;
        dp += b * b;
    }
    num / (dv * dp).sqrt().max(1e-12)
}

/// A key told against the right one, as judge.rs scores the band's: 1 for
/// it, 0.5 for its relative major or minor, 0 for another.
fn key_score(told: Chord, right: Chord) -> f64 {
    let relative = if right.minor {
        Chord {
            root: (right.root + 3) % 12,
            minor: false,
        }
    } else {
        Chord {
            root: (right.root + 9) % 12,
            minor: true,
        }
    };
    if told == right {
        1.0
    } else if told == relative {
        0.5
    } else {
        0.0
    }
}

/// Where the marked chord changes from one major or minor chord to
/// another (or to the first of the song): where none is marked, or a
/// chord of another kind, the chord before stands, as the app's does.
fn marked_changes(chords: &[Marked]) -> Vec<f64> {
    let mut out = Vec::new();
    let mut was = None;
    for &(from, _, chord) in chords {
        if let Some(chord) = chord {
            if was != Some(chord) {
                out.push(from);
            }
            was = Some(chord);
        }
    }
    out
}

/// The triad marked at `t` and when it began, if a major or minor one is.
fn marked_at(chords: &[Marked], t: f64) -> Option<(Chord, f64)> {
    let i = chords.partition_point(|c| c.0 <= t);
    let &(from, to, chord) = chords.get(i.checked_sub(1)?)?;
    (t < to).then_some((chord?, from))
}

/// The middle value of `v` and the one nine tenths of the way up (sorted
/// here), or zeros for none.
fn median_and_90th(v: &mut [f64]) -> (f64, f64) {
    if v.is_empty() {
        return (0.0, 0.0);
    }
    v.sort_by(f64::total_cmp);
    (v[v.len() / 2], v[(v.len() * 9 / 10).min(v.len() - 1)])
}

/// How far a belief (0..1) is to be believed: in each of five equal spans
/// of it, how many moments it lay there, their belief summed, and how many
/// of them were right.
#[derive(Clone, Copy, Default)]
struct Believed([(usize, f64, usize); 5]);

impl Believed {
    fn add(&mut self, belief: f32, right: bool) {
        let belief = belief.clamp(0.0, 1.0);
        let fifths = self.0.len();
        let fifth = &mut self.0[((belief * fifths as f32) as usize).min(fifths - 1)];
        *fifth = (fifth.0 + 1, fifth.1 + belief as f64, fifth.2 + right as usize);
    }

    fn sum(all: impl Iterator<Item = Self>) -> Self {
        let mut out = Self::default();
        for one in all {
            for (sum, one) in out.0.iter_mut().zip(one.0) {
                *sum = (sum.0 + one.0, sum.1 + one.1, sum.2 + one.2);
            }
        }
        out
    }

    /// The expected calibration error: how far the share right lies from the
    /// belief in each fifth, weighed by how many moments it holds.
    fn error(&self) -> f64 {
        let all: usize = self.0.iter().map(|f| f.0).sum();
        self.0.iter().map(|f| (f.2 as f64 - f.1).abs()).sum::<f64>() / all.max(1) as f64
    }

    /// Whether the share right rises with each fifth that holds any moments.
    fn rises(&self) -> bool {
        let shares: Vec<f64> = self
            .0
            .iter()
            .filter(|f| f.0 > 0)
            .map(|f| f.2 as f64 / f.0 as f64)
            .collect();
        shares.windows(2).all(|w| w[1] > w[0])
    }

    fn line(&self) -> String {
        let all: usize = self.0.iter().map(|f| f.0).sum();
        let cells: Vec<String> = self
            .0
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let of = |n: f64| n / f.0.max(1) as f64;
                format!(
                    "{:.1}-{:.1}: {:.1}% of the time, right {:.1}% (belief {:.2})",
                    i as f64 / self.0.len() as f64,
                    (i + 1) as f64 / self.0.len() as f64,
                    100.0 * f.0 as f64 / all.max(1) as f64,
                    100.0 * of(f.2 as f64),
                    of(f.1)
                )
            })
            .collect();
        format!(
            "{}; expected calibration error {:.3}; the share right rises with each fifth: {}",
            cells.join("; "),
            self.error(),
            if self.rises() { "yes" } else { "no" }
        )
    }
}

/// What came of hearing one RWC song: the changes of chord told (when each
/// began, as dated back, and when it was told), and of the chord settled;
/// both as chords dated back (`date_back`); the marked ones; how often the
/// chord told and the chord settled were the marked triad (right, of how
/// many moments), and the moments counted with their marked triad; the
/// chord's belief over them, and the harmony net's own word on the chord
/// told; and how long the song is (minutes).
struct Told {
    changes: Vec<(f64, f64)>,
    settled: Vec<(f64, f64)>,
    told_line: Vec<(f64, Chord)>,
    settled_line: Vec<(f64, Chord)>,
    marked: Vec<f64>,
    right: usize,
    settled_right: usize,
    all: usize,
    moments: Vec<(f64, Chord)>,
    belief: Believed,
    word: Believed,
    minutes: f64,
}

/// A stream of chords as it would read dated back: `chord` from `began`
/// on, cutting short any told before it that it is dated back past.
fn date_back(line: &mut Vec<(f64, Chord)>, began: f64, chord: Chord) {
    while line.last().is_some_and(|l| l.0 >= began) {
        line.pop();
    }
    line.push((began, chord));
}

/// Of the `moments` counted (each with its marked triad, in order), how
/// many a stream dated back (`line`, from `date_back`) has right.
fn right_dated_back(line: &[(f64, Chord)], moments: &[(f64, Chord)]) -> usize {
    let mut i = 0;
    moments
        .iter()
        .filter(|&&(t, marked)| {
            while i + 1 < line.len() && line[i + 1].0 <= t {
                i += 1;
            }
            line.get(i).is_some_and(|l| l.0 <= t && l.1 == marked)
        })
        .count()
}

/// Each marked change (`marked`, in order) matched with the first change
/// told near it (`changes`: when each began and when it was told) that no
/// other has taken: how many were matched, and of each, how long after the
/// marked change it was told and when it was dated back to.
fn matched(changes: &mut [(f64, f64)], marked: &[f64]) -> (usize, Vec<f64>, Vec<f64>) {
    // (A change can be dated back past the one told before it.)
    changes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut taken = vec![false; changes.len()];
    let (mut hits, mut late, mut dated) = (0, Vec::new(), Vec::new());
    for &m in marked {
        let from = changes.partition_point(|c| c.0 < m - NEAR);
        if let Some(i) = (from..changes.len())
            .take_while(|&i| changes[i].0 <= m + NEAR)
            .find(|&i| !taken[i])
        {
            taken[i] = true;
            hits += 1;
            late.push(changes[i].1 - m);
            dated.push(changes[i].0 - m);
        }
    }
    (hits, late, dated)
}

/// F (%), and how many were found and right (%), of `found` changes
/// matched among `told` against `marked`.
fn f_found_right(found: usize, told: usize, marked: usize) -> (f64, f64, f64) {
    let (p, r) = (found as f64 / told.max(1) as f64, found as f64 / marked.max(1) as f64);
    (100.0 * 2.0 * p * r / (p + r).max(1e-9), 100.0 * r, 100.0 * p)
}

/// The changes of chord, the chord itself, and how soon a change is told,
/// on the RWC popular songs: what the pull of the harmony stands on. And
/// after `-- new --`: how far the chord's belief is to be believed (B1),
/// and the chord settled, a chord once it has held a beat (B2).
#[test]
#[ignore = "needs the recordings; prints a table"]
fn real_pull() {
    let songs = rwc_songs();
    if songs.is_empty() {
        println!("rwc-p: not there (looked in {})", real::root().display());
        return;
    }
    let mut told: Vec<Told> = each(&songs, |song| {
        let audio = player::decode(&song.audio, RATE).unwrap_or_else(|e| panic!("{}: {e}", song.name));
        let mut out = Told {
            changes: Vec::new(),
            settled: Vec::new(),
            told_line: Vec::new(),
            settled_line: Vec::new(),
            marked: marked_changes(&song.chords),
            right: 0,
            settled_right: 0,
            all: 0,
            moments: Vec::new(),
            belief: Believed::default(),
            word: Believed::default(),
            minutes: audio.len() as f64 / (2.0 * RATE as f64 * 60.0),
        };
        let (mut last, mut last_settled) = (None, None);
        hear(&audio, |a, t| {
            let (chord, settled) = (a.chords.chord, a.pull.settled);
            match last {
                None => date_back(&mut out.told_line, f64::NEG_INFINITY, chord),
                Some(l) if l != chord => {
                    let began = t - a.chords.held as f64;
                    out.changes.push((began, t));
                    date_back(&mut out.told_line, began, chord);
                }
                _ => {}
            }
            match last_settled {
                None => date_back(&mut out.settled_line, f64::NEG_INFINITY, settled),
                Some(l) if l != settled => {
                    let began = t - (a.time - a.pull.settled_since);
                    out.settled.push((began, t));
                    date_back(&mut out.settled_line, began, settled);
                }
                _ => {}
            }
            (last, last_settled) = (Some(chord), Some(settled));
            // (As real_chords counts: not in a marked chord's first 0.3 s.)
            if let Some((marked, from)) = marked_at(&song.chords, t)
                && t - from > 0.3
            {
                out.all += 1;
                out.right += (chord == marked) as usize;
                out.settled_right += (settled == marked) as usize;
                out.moments.push((t, marked));
                out.belief.add(a.chords.belief, chord == marked);
                out.word.add(a.chords.chords_heard[chord.index()], chord == marked);
            }
        });
        out
    });
    // Each marked change of chord matched with the first change told near
    // it that no other has taken, in order; and so for the chord settled.
    let (mut found, mut late, mut dated) = (0usize, Vec::new(), Vec::new());
    let (mut settled_found, mut settled_late) = (0usize, Vec::new());
    for (song, t) in songs.iter().zip(&mut told) {
        let (hits, l, d) = matched(&mut t.changes, &t.marked);
        found += hits;
        late.extend(l);
        dated.extend(d);
        let (settled_hits, l, _) = matched(&mut t.settled, &t.marked);
        settled_found += settled_hits;
        settled_late.extend(l);
        if std::env::var("BUTTERCANDY_EACH").is_ok() {
            println!(
                "{:12} chord right {:5.1}%; changes told {:4} marked {:4} matched {:4}",
                song.name,
                100.0 * t.right as f64 / t.all.max(1) as f64,
                t.changes.len(),
                t.marked.len(),
                hits
            );
        }
    }
    let minutes: f64 = told.iter().map(|t| t.minutes).sum();
    let all_told: usize = told.iter().map(|t| t.changes.len()).sum();
    let all_marked: usize = told.iter().map(|t| t.marked.len()).sum();
    let (change_f, found_share, right_share) = f_found_right(found, all_told, all_marked);
    let right = told.iter().map(|t| t.right as f64 / t.all.max(1) as f64).sum::<f64>() / told.len() as f64;
    let (late, late90) = median_and_90th(&mut late);
    let (dated, _) = median_and_90th(&mut dated);
    println!(
        "rwc-p, {} songs ({}), {minutes:.0} minutes: the chord right {:.1}% of the time (as real_chords counts, heard with the mind)",
        songs.len(),
        half_name(),
        100.0 * right
    );
    println!(
        "changes of chord: {:.1} told a minute; {:.1} marked (to another major or minor chord, the chord before standing through others)",
        all_told as f64 / minutes,
        all_marked as f64 / minutes
    );
    println!(
        "the changes told, dated back to when they began, against the marked, within {NEAR} s: F {change_f:.1}% (found {found_share:.1}%, right {right_share:.1}%)"
    );
    println!(
        "a change told, after the marked one: median {late:.2} s, 90th percentile {late90:.2} s; dated back to {dated:+.2} s of it (median)"
    );
    println!("-- new --");
    // B1: the belief of the chord told; and, to see what it is made of, the
    // net's own word on that chord, before it is eased.
    let (belief, word) = (
        Believed::sum(told.iter().map(|t| t.belief)),
        Believed::sum(told.iter().map(|t| t.word)),
    );
    println!("B1, the chord's belief over the same moments: {}", belief.line());
    println!("(the net's own word on the chord told, not eased: {})", word.line());
    // B2: the chord settled, against the chord told.
    let all_settled: usize = told.iter().map(|t| t.settled.len()).sum();
    let (f, found_share, right_share) = f_found_right(settled_found, all_settled, all_marked);
    let settled_right = told
        .iter()
        .map(|t| t.settled_right as f64 / t.all.max(1) as f64)
        .sum::<f64>()
        / told.len() as f64;
    let (settled_late, settled_late90) = median_and_90th(&mut settled_late);
    // (Each song counts alike, as above.)
    let dated_back = |line: fn(&Told) -> &[(f64, Chord)]| {
        told.iter()
            .map(|t| right_dated_back(line(t), &t.moments) as f64 / t.all.max(1) as f64)
            .sum::<f64>()
            / told.len() as f64
    };
    let (told_back, settled_back) = (dated_back(|t| &t.told_line), dated_back(|t| &t.settled_line));
    println!(
        "B2, the chord settled (a chord told, once it has held a beat): {:.1} changes a minute (told {:.1}, marked {:.1}); against the marked within {NEAR} s, dated back: F {f:.1}% (found {found_share:.1}%, right {right_share:.1}%); a settled change known a median {settled_late:.2} s after the marked one (90th percentile {settled_late90:.2} s)",
        all_settled as f64 / minutes,
        all_told as f64 / minutes,
        all_marked as f64 / minutes,
    );
    println!(
        "B2, the chord right over the same moments: settled {:.1}% as it stands at each (told {:.1}%); dated back, settled {:.1}% (told {:.1}%)",
        100.0 * settled_right,
        100.0 * right,
        100.0 * settled_back,
        100.0 * told_back
    );
    for (name, value) in [
        ("chord right", 100.0 * right),
        ("change F", change_f),
        ("changes a minute", all_told as f64 / minutes),
        ("belief error", belief.error()),
        ("settled changes a minute", all_settled as f64 / minutes),
        ("settled change F", f),
        ("settled right dated back", 100.0 * settled_back),
        ("told right dated back", 100.0 * told_back),
    ] {
        scores::row("real_pull", "rwc-p", name, value);
    }
}

/// An AAM song of the half heard: its number, its mix, and its parts (when
/// each begins and its key, the last where the song ends).
struct AamSong {
    number: usize,
    audio: PathBuf,
    parts: Vec<(f64, Option<Chord>)>,
}

/// AAM's folder.
fn aam_root() -> PathBuf {
    match std::env::var_os("BUTTERCANDY_AAM") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("buttercandy-teach/aam"),
    }
}

/// A key as AAM writes one ("C#maj", "Bmin"); `None` for none ("N.C.")
/// and for anything else.
fn aam_key(name: &str) -> Option<Chord> {
    let (root, mode) = name.split_at(name.len().checked_sub(3)?);
    let minor = match mode {
        "maj" => false,
        "min" => true,
        _ => return None,
    };
    Some(Chord {
        root: pitch(root)?,
        minor,
    })
}

/// The parts in an AAM song's `_segments.arff`: when each begins, and its
/// key. (The last row is where the song ends.)
fn aam_parts(text: &str) -> Vec<(f64, Option<Chord>)> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(['@', '%']))
        .filter_map(|line| {
            let cells: Vec<&str> = line.splitn(5, ',').collect();
            let at = cells.first()?.trim().parse().ok()?;
            Some((at, aam_key(cells.get(3)?.trim().trim_matches('\''))))
        })
        .collect()
}

/// The stretches of one key in an AAM song: its parts, those that follow
/// one another in the same key taken together. (A part with no key is in
/// none, and ends one.)
fn runs(parts: &[(f64, Option<Chord>)]) -> Vec<InKey> {
    let mut out: Vec<InKey> = Vec::new();
    for w in parts.windows(2) {
        let (from, to) = (w[0].0, w[1].0);
        let Some(key) = w[0].1 else { continue };
        match out.last_mut() {
            Some(last) if last.1 == from && last.2 == key => last.1 = to,
            _ => out.push((from, to, key)),
        }
    }
    out
}

/// The songs kept back of AAM (numbered in tens), of the half heard.
fn aam_songs() -> Vec<AamSong> {
    let root = aam_root();
    (10..=3000)
        .step_by(10)
        .filter(|n| (n / 10) % 2 == held())
        .filter_map(|number| {
            let range = match number {
                1..=1000 => "0001-1000",
                1001..=2000 => "1001-2000",
                _ => "2001-3000",
            };
            let audio = root.join(format!("mixes/{range}/{number:04}_mix.flac"));
            let marks = root.join(format!("annotations/{range}/{number:04}_segments.arff"));
            let parts = aam_parts(&std::fs::read_to_string(marks).ok()?);
            (audio.exists() && parts.len() >= 2).then_some(AamSong { number, audio, parts })
        })
        .collect()
}

/// The key as the app tells it, on the RWC popular songs (whose keys are
/// taken from their marked chords) and on AAM's songs (whose every part's
/// key is known): how often it is right, how often it changes to a key that
/// does not stand, how soon it is first told, and how soon a change of key
/// is.
#[test]
#[ignore = "needs the recordings; prints a table"]
fn real_keys() {
    if wanted("rwc-p") {
        rwc_keys();
    }
    if wanted("aam") {
        aam_keys();
    }
}

/// Which key a measure reads: the key shown (followed through all the
/// music, as the presets are given it), or the key heard song by song.
#[derive(Clone, Copy)]
enum Which {
    Shown,
    BySong,
}

const WHICH: [Which; 2] = [Which::Shown, Which::BySong];

impl Which {
    /// That key, and how sure of it.
    fn of(self, a: &Analysis) -> (Chord, f32) {
        match self {
            Which::Shown => (a.chords.key, a.chords.key_sure),
            Which::BySong => (a.chords.song_key, a.chords.song_key_sure),
        }
    }
}

/// A change of key marked in a song: when, until when the new key stands,
/// which it is, and how long after the change it was told, if it was
/// before the next one (or within `KEY_WITHIN`).
#[derive(Clone)]
struct KeyTurn {
    at: f64,
    to: f64,
    key: Chord,
    told: Option<f64>,
}

/// What came of following a key through one song: over the moments it is
/// judged at (`judged`), their number, its score summed (`key_score`), how
/// often it was exactly right, and how often it changed there to a key that
/// was not the one standing; how often it changed in all; the song's own
/// changes of key; and when a key was first told, and how it scored then.
#[derive(Clone, Default)]
struct KeyHeard {
    all: usize,
    score: f64,
    exact: usize,
    wrong: usize,
    switches: usize,
    turns: Vec<KeyTurn>,
    first: Option<(f64, f64)>,
    last: Option<Chord>,
}

impl KeyHeard {
    /// Of a song in `keys`, nothing heard yet.
    fn new(keys: &[InKey]) -> Self {
        let turns = keys
            .windows(2)
            .filter(|w| w[0].1 == w[1].0)
            .map(|w| KeyTurn {
                at: w[1].0,
                to: w[1].1,
                key: w[1].2,
                told: None,
            })
            .collect();
        Self {
            turns,
            ..Self::default()
        }
    }

    /// The key told `t` seconds into a song in `keys`, and how sure, judged
    /// from `from` on.
    fn hear(&mut self, keys: &[InKey], from: f64, t: f64, (key, sure): (Chord, f32)) {
        if self.first.is_none() && sure >= KEY_TOLD {
            let score = standing(keys, t).map_or(0.0, |(right, _)| key_score(key, right));
            self.first = Some((t, score));
        }
        let switched = self.last.is_some_and(|l| l != key);
        self.last = Some(key);
        self.switches += (switched && t >= from) as usize;
        if t >= from
            && let Some(right) = judged(keys, t)
        {
            self.all += 1;
            self.score += key_score(key, right);
            self.exact += (key == right) as usize;
            self.wrong += (switched && key != right) as usize;
        }
        if switched {
            for turn in self.turns.iter_mut().filter(|turn| turn.told.is_none()) {
                if key == turn.key && t > turn.at && t <= turn.to.max(turn.at + KEY_WITHIN) {
                    turn.told = Some(t - turn.at);
                }
            }
        }
    }

    /// How long it was judged (minutes).
    fn minutes(&self) -> f64 {
        self.all as f64 / 6000.0
    }
}

/// The line for how soon the changes of key marked in the songs are told.
fn key_turns_line(heard: &[&KeyHeard]) -> (String, f64) {
    let all: usize = heard.iter().map(|h| h.turns.len()).sum();
    let told: Vec<f64> = heard
        .iter()
        .flat_map(|h| h.turns.iter().filter_map(|t| t.told))
        .collect();
    let (mut soon, mut late): (Vec<f64>, Vec<f64>) = told.into_iter().partition(|&t| t <= KEY_WITHIN);
    let share = |n: usize| 100.0 * n as f64 / all.max(1) as f64;
    let (soon_share, late_share) = (share(soon.len()), share(late.len()));
    let line = format!(
        "{all} changes of key: {soon_share:.1}% told within {KEY_WITHIN:.0} s (median {:.1} s after), {late_share:.1}% later, before the next (median {:.1} s after)",
        median_and_90th(&mut soon).0,
        median_and_90th(&mut late).0
    );
    (line, soon_share)
}

/// Everything told of the chord and the key through a song, line by line,
/// to be looked into and scored again elsewhere: `C`, a change of the chord
/// told (when it began, as dated back, when it was told, its root, and
/// whether it is minor); `K` and `k`, the key shown and the key heard song
/// by song where they change (when, the root, whether minor); `S` and `s`,
/// when each was first told; `E`, where the song ends.
#[derive(Default)]
struct Tellings {
    text: String,
    chord: Option<Chord>,
    keys: [Option<Chord>; 2],
    told: [bool; 2],
}

impl Tellings {
    fn hear(&mut self, a: &Analysis, t: f64) {
        use std::fmt::Write as _;
        let chord = a.chords.chord;
        if self.chord.is_some_and(|l| l != chord) {
            let began = t - a.chords.held as f64;
            let _ = writeln!(
                self.text,
                "C\t{began:.4}\t{t:.2}\t{}\t{}",
                chord.root, chord.minor as u8
            );
        }
        self.chord = Some(chord);
        for (which, [change, first]) in WHICH.into_iter().zip([["K", "S"], ["k", "s"]]) {
            let (key, sure) = which.of(a);
            if self.keys[which as usize] != Some(key) {
                let _ = writeln!(self.text, "{change}\t{t:.2}\t{}\t{}", key.root, key.minor as u8);
            }
            self.keys[which as usize] = Some(key);
            if !self.told[which as usize] && sure >= KEY_TOLD {
                self.told[which as usize] = true;
                let _ = writeln!(self.text, "{first}\t{t:.2}");
            }
        }
    }

    /// Written as `<BUTTERCANDY_TELLINGS>/<set>/<name>.tsv`, if that names a
    /// folder.
    fn keep(self, set: &str, name: &str, seconds: f64) {
        let Some(dir) = std::env::var_os("BUTTERCANDY_TELLINGS") else {
            return;
        };
        let dir = PathBuf::from(dir).join(set);
        std::fs::create_dir_all(&dir).expect("the tellings' folder");
        let text = format!("{}E\t{seconds:.4}\n", self.text);
        std::fs::write(dir.join(format!("{name}.tsv")), text).expect("the tellings");
    }
}

/// Hears `audio`, a song in `keys`, and follows both keys told (`WHICH`)
/// through it, judged from `from` on. Everything told is kept where
/// `BUTTERCANDY_TELLINGS` says, as `name` of `set`.
fn follow_keys(audio: &[f32], keys: &[InKey], from: f64, set: &str, name: &str) -> [KeyHeard; 2] {
    let mut out = [KeyHeard::new(keys), KeyHeard::new(keys)];
    let mut tellings = Tellings::default();
    hear(audio, |a, t| {
        for (out, which) in out.iter_mut().zip(WHICH) {
            out.hear(keys, from, t, which.of(a));
        }
        tellings.hear(a, t);
    });
    tellings.keep(set, name, audio.len() as f64 / (2.0 * RATE as f64));
    out
}

/// What a row of the scores is called for a key of `WHICH`.
fn key_row(set: &str, which: Which, name: &str, value: f64) {
    let name = match which {
        Which::Shown => name.to_string(),
        Which::BySong => format!("{name}, song by song"),
    };
    scores::row("real_keys", set, &name, value);
}

fn rwc_keys() {
    let songs: Vec<Song> = rwc_songs().into_iter().filter(|s| !s.keys.is_empty()).collect();
    if songs.is_empty() {
        println!("rwc-p: not there (looked in {})", real::root().display());
        return;
    }
    let heard: Vec<[KeyHeard; 2]> = each(&songs, |song| {
        let audio = player::decode(&song.audio, RATE).unwrap_or_else(|e| panic!("{}: {e}", song.name));
        follow_keys(&audio, &song.keys, SETTLED, "rwc", &song.name)
    });
    for which in WHICH {
        if let Which::BySong = which {
            println!("-- new --");
            println!("the key heard song by song:");
        }
        let heard: Vec<&KeyHeard> = heard.iter().map(|h| &h[which as usize]).collect();
        rwc_key_lines(&songs, &heard, which);
    }
}

/// The lines for the key heard in the RWC songs.
fn rwc_key_lines(songs: &[Song], heard: &[&KeyHeard], which: Which) {
    let n = songs.len() as f64;
    let score = heard.iter().map(|h| h.score / h.all.max(1) as f64).sum::<f64>() / n;
    let exact = heard.iter().map(|h| h.exact as f64 / h.all.max(1) as f64).sum::<f64>() / n;
    let switches = heard.iter().map(|h| h.switches as f64).sum::<f64>() / n;
    let wrong = heard.iter().map(|h| h.wrong as f64).sum::<f64>() / n;
    let steady = heard.iter().filter(|h| h.wrong == 0).count();
    let mut firsts: Vec<f64> = heard.iter().filter_map(|h| h.first.map(|f| f.0)).collect();
    let first_right = heard.iter().filter(|h| h.first.is_some_and(|f| f.1 == 1.0)).count();
    let first_relative = heard.iter().filter(|h| h.first.is_some_and(|f| f.1 == 0.5)).count();
    let (first, first90) = median_and_90th(&mut firsts);
    if std::env::var("BUTTERCANDY_EACH").is_ok() {
        for (song, h) in songs.iter().zip(heard) {
            let keys: Vec<String> = song
                .keys
                .iter()
                .map(|(from, _, key)| format!("{} from {from:.0}", key.name()))
                .collect();
            println!(
                "{:12} after 30 s {:5.1}% (exactly {:5.1}%), {:3} switches, {:3} false, first told {}; in {}",
                song.name,
                100.0 * h.score / h.all.max(1) as f64,
                100.0 * h.exact as f64 / h.all.max(1) as f64,
                h.switches,
                h.wrong,
                h.first.map_or("never".into(), |f| format!("at {:.1} s", f.0)),
                keys.join(", ")
            );
        }
    }
    println!(
        "rwc-p, {} songs ({}; their keys taken from the marked chords: {} stay in one)",
        songs.len(),
        half_name(),
        songs.iter().filter(|s| s.keys.len() == 1).count()
    );
    println!(
        "the key after a song's first {SETTLED:.0} s, from {KEY_IN:.0} s into each stretch of {KEY_LONG:.0} s or more in one key: right {:.1}% (1 for the key, 0.5 for its relative), exactly {:.1}%",
        100.0 * score,
        100.0 * exact
    );
    println!(
        "false changes of key told there (to a key that does not stand): {wrong:.2} a song ({steady} of {} songs with none); all told after {SETTLED:.0} s: {switches:.2} a song",
        songs.len()
    );
    let (turns, soon) = key_turns_line(heard);
    println!("{turns}");
    println!(
        "the first key told (sure {KEY_TOLD} or more): median {first:.1} s in, 90th percentile {first90:.1} s; right then in {first_right} songs, its relative in {first_relative}, never told in {}",
        heard.iter().filter(|h| h.first.is_none()).count()
    );
    key_row("rwc-p", which, "key right after 30 s", 100.0 * score);
    key_row("rwc-p", which, "key exactly right after 30 s", 100.0 * exact);
    key_row("rwc-p", which, "false key changes a song", wrong);
    key_row("rwc-p", which, "key changes told within 8 s", soon);
}

fn aam_keys() {
    let songs = aam_songs();
    if songs.is_empty() {
        println!("aam: not there (looked in {})", aam_root().display());
        return;
    }
    let heard: Vec<(f64, [KeyHeard; 2])> = each(&songs, |song| {
        let audio = player::decode(&song.audio, RATE).unwrap_or_else(|e| panic!("{}: {e}", song.number));
        let minutes = audio.len() as f64 / (2.0 * RATE as f64 * 60.0);
        let keys = runs(&song.parts);
        (
            minutes,
            follow_keys(&audio, &keys, 0.0, "aam", &format!("{:04}", song.number)),
        )
    });
    let minutes: f64 = heard.iter().map(|h| h.0).sum();
    for which in WHICH {
        if let Which::BySong = which {
            println!("-- new --");
            println!("the key heard song by song:");
        }
        let heard: Vec<&KeyHeard> = heard.iter().map(|h| &h.1[which as usize]).collect();
        aam_key_lines(&songs, minutes, &heard, which);
    }
}

/// The lines for the key heard in AAM's songs.
fn aam_key_lines(songs: &[AamSong], minutes: f64, heard: &[&KeyHeard], which: Which) {
    let all: usize = heard.iter().map(|h| h.all).sum();
    let exact = 100.0 * heard.iter().map(|h| h.exact).sum::<usize>() as f64 / all.max(1) as f64;
    let steady: f64 = heard.iter().map(|h| h.minutes()).sum();
    let wrong = heard.iter().map(|h| h.wrong).sum::<usize>() as f64 / steady.max(1e-9);
    let mut firsts: Vec<f64> = heard.iter().filter_map(|h| h.first.map(|f| f.0)).collect();
    let (first, first90) = median_and_90th(&mut firsts);
    if std::env::var("BUTTERCANDY_EACH").is_ok() {
        for (song, h) in songs.iter().zip(heard) {
            println!(
                "{:04} key right {:5.1}% of {:4.1} min judged; {:2} of {:2} changes told within {KEY_WITHIN:.0} s; {:2} false",
                song.number,
                100.0 * h.exact as f64 / h.all.max(1) as f64,
                h.minutes(),
                h.turns
                    .iter()
                    .filter(|t| t.told.is_some_and(|t| t <= KEY_WITHIN))
                    .count(),
                h.turns.len(),
                h.wrong
            );
        }
    }
    println!(
        "aam, {} songs kept back ({}), {minutes:.0} minutes, {steady:.0} of them judged: from {KEY_IN:.0} s into each stretch of {KEY_LONG:.0} s or more in one key (parts that follow in the same key taken together)",
        songs.len(),
        half_name()
    );
    println!(
        "the key exactly right {exact:.1}% of that time; {wrong:.2} false changes of key told a minute in it (to a key that does not stand)"
    );
    let (turns, soon) = key_turns_line(heard);
    println!("{turns}");
    println!("the first key told (sure {KEY_TOLD} or more): median {first:.1} s in, 90th percentile {first90:.1} s");
    key_row("aam", which, "key exactly right", exact);
    key_row("aam", which, "false key changes a minute", wrong);
    key_row("aam", which, "key changes told within 8 s", soon);
}

/// What came of one song following another: of each key (`WHICH`), its
/// score summed and of how many moments, in each span after the change;
/// the chord right, of how many moments, in the first thirty seconds.
struct Across {
    spans: [[(f64, usize); 3]; 2],
    chord: (usize, usize),
}

/// How long a silence the songs are parted by in the way of following
/// that has one (seconds).
const GAP: f64 = 2.0;

/// The key as one song follows another: how often the key told is the one
/// the new song stands in just then (1 for it, 0.5 for its relative) in the
/// first ten seconds after the change, from ten to thirty, and from thirty
/// to sixty; and the chord right in the first thirty. The songs and the ways they follow
/// are song_changes' (changes.rs), heard on for a minute after the change.
/// After `-- new --`: the key heard song by song, and the songs parted by a
/// silence of `GAP` seconds (as an album may play), the one way of following
/// in which the harmony net may begin again (`BUTTERCANDY_CHORDS_AFRESH`).
#[test]
#[ignore = "needs the recordings; prints a table"]
fn keys_across_songs() {
    let songs = rwc_songs();
    let n = songs.len();
    if n < 4 {
        println!("rwc-p: not there (looked in {})", real::root().display());
        return;
    }
    // (`None`: the song plays on into the next after a silence.)
    let ways = [
        Some(How::PlaysOn),
        Some(How::Faded),
        Some(How::Skipped),
        Some(How::Cut),
        None,
    ];
    let jobs: Vec<(Option<How>, usize)> = ways.iter().flat_map(|&how| (0..n).map(move |i| (how, i))).collect();
    let results: Vec<Option<Across>> = each(&jobs, |&(how, i)| {
        let next = (i + n / 2 + 3) % n;
        let (song, after) = (&songs[i], &songs[next]);
        let keys = &after.keys;
        (!keys.is_empty()).then_some(())?;
        let read = |s: &Song| player::decode(&s.audio, RATE).unwrap_or_else(|e| panic!("{}: {e}", s.name));
        let (a, b) = (read(song), read(after));
        let mut heard = changes::heard(how.unwrap_or(How::PlaysOn), &a, &b);
        let (&at, &shift) = (heard.changes.first()?, heard.shift.first()?);
        let (at, shift) = match how {
            Some(_) => (at, shift),
            None => {
                let from = 2 * (at * RATE as f64).round() as usize;
                let silence = 2 * (GAP * RATE as f64).round() as usize;
                heard.audio.splice(from..from, std::iter::repeat_n(0.0, silence));
                (at + GAP, shift + GAP)
            }
        };
        // (Heard on for a minute after the change: more of the next song,
        // from where the stream leaves it.)
        let to = heard.audio.len() / 2;
        let from = ((to as f64 / RATE as f64 - shift) * RATE as f64).round() as usize;
        let till = (at + AFTER[3] - shift) * RATE as f64;
        let till = (till.ceil() as usize).min(b.len() / 2);
        if from < till {
            heard.audio.extend_from_slice(&b[2 * from..2 * till]);
        }
        let mut spans = [[(0.0, 0usize); 3]; 2];
        let mut chord = (0, 0);
        hear(&heard.audio, |a, t| {
            let since = t - at;
            // (Judged against the key standing in the next song just then,
            // but for the first moments of a change of key of its own.)
            if let Some(span) = (0..3).find(|&s| since >= AFTER[s] && since < AFTER[s + 1])
                && let Some((right, from)) = standing(keys, t - shift)
                && (from == 0.0 || t - shift >= from + KEY_IN)
            {
                for (spans, which) in spans.iter_mut().zip(WHICH) {
                    spans[span].0 += key_score(which.of(a).0, right);
                    spans[span].1 += 1;
                }
            }
            if (0.0..AFTER[2]).contains(&since)
                && let Some((marked, began)) = marked_at(&after.chords, t - shift)
                && t - shift - began > 0.3
            {
                chord.1 += 1;
                chord.0 += (a.chords.chord == marked) as usize;
            }
        });
        Some(Across { spans, chord })
    });
    println!(
        "rwc-p, {} songs ({}), one after another as song_changes has them: the key right (1 for the next song's, 0.5 for its relative)",
        n,
        half_name()
    );
    let header = "way         streams |  0-10 s  10-30 s  30-60 s after the change | chord right, first 30 s";
    println!("{header}");
    let row = |name: &str, which: Which, of: &[&Across]| {
        // (Each stream counts alike: its own share in each span.)
        let share = |s: usize| {
            let had: Vec<f64> = of
                .iter()
                .map(|r| r.spans[which as usize][s])
                .filter(|span| span.1 > 0)
                .map(|span| span.0 / span.1 as f64)
                .collect();
            100.0 * had.iter().sum::<f64>() / had.len().max(1) as f64
        };
        let chords: Vec<f64> = of
            .iter()
            .filter(|r| r.chord.1 > 0)
            .map(|r| r.chord.0 as f64 / r.chord.1 as f64)
            .collect();
        let chord = 100.0 * chords.iter().sum::<f64>() / chords.len().max(1) as f64;
        println!(
            "{name:11} {:7} | {:6.1}%  {:6.1}%  {:6.1}%                  | {chord:5.1}%",
            of.len(),
            share(0),
            share(1),
            share(2)
        );
        let after = match which {
            Which::Shown => format!("{name}: "),
            Which::BySong => format!("{name}, song by song: "),
        };
        for (s, span) in ["0-10 s", "10-30 s", "30-60 s"].into_iter().enumerate() {
            scores::row(
                "keys_across_songs",
                "rwc-p",
                &format!("{after}key right {span}"),
                share(s),
            );
        }
        scores::row("keys_across_songs", "rwc-p", &format!("{after}chord right 30 s"), chord);
    };
    let of = |way: Option<How>| -> Vec<&Across> {
        jobs.iter()
            .zip(&results)
            .filter(|(job, _)| job.0 == way)
            .filter_map(|(_, r)| r.as_ref())
            .collect()
    };
    let gap = format!("gap {GAP:.0} s");
    for which in WHICH {
        if let Which::BySong = which {
            println!("-- new --");
            println!("the key heard song by song:");
            println!("{header}");
        }
        // (The base's ways, and all of them; then the songs parted by a
        // silence.)
        let mut all = Vec::new();
        for way in ways.iter().flatten() {
            let of = of(Some(*way));
            row(way.name(), which, &of);
            all.extend(of);
        }
        row("all", which, &all);
        if let Which::BySong = which {
            row(&gap, Which::Shown, &of(None));
            println!("(above, the key shown; below, the key heard song by song)");
            row(&gap, Which::BySong, &of(None));
        }
    }
}

#[test]
fn marked_chords_are_read_note_by_note() {
    let notes = |label: &str| {
        marked_notes(label).map(|(notes, bass)| {
            let names: Vec<u8> = (0..12).filter(|&n| notes[n as usize]).collect();
            (names, bass)
        })
    };
    // A dominant seventh over its third: G B D F, B in the bass.
    assert_eq!(notes("G:7/3"), Some((vec![2, 5, 7, 11], 11)));
    assert_eq!(notes("A:min7"), Some((vec![0, 4, 7, 9], 9)));
    assert_eq!(notes("Eb:maj/5"), Some((vec![3, 7, 10], 10)));
    assert_eq!(notes("C:maj(*3)"), Some((vec![0, 7], 0)));
    assert_eq!(notes("D:sus4(b7)"), Some((vec![0, 2, 7, 9], 2)));
    assert_eq!(notes("Bb:hdim7"), Some((vec![1, 4, 8, 10], 10)));
    assert_eq!(notes("F#"), Some((vec![1, 6, 10], 6)));
    assert_eq!(notes("C:(1,b3)"), Some((vec![0, 3], 0)));
    assert_eq!(notes("N"), None);
    assert_eq!(notes("X"), None);
    // The triads, as real.rs reads them.
    assert_eq!(triad("Ab:min"), Some(Chord { root: 8, minor: true }));
    assert_eq!(triad("G:7/3"), Some(Chord { root: 7, minor: false }));
    assert_eq!(triad("B:dim"), None);
    assert_eq!(triad("N"), None);
}

/// `chords` (root, whether minor) two seconds each, `rounds` times over,
/// from `at` on, as marked.
fn marked_round(at: f64, rounds: usize, chords: &[(u8, bool)]) -> Vec<Marked> {
    (0..rounds * chords.len())
        .map(|i| {
            let (root, minor) = chords[i % chords.len()];
            let from = at + 2.0 * i as f64;
            (from, from + 2.0, Some(Chord { root: root % 12, minor }))
        })
        .collect()
}

#[test]
fn the_keys_of_a_song_are_found_in_its_marked_chords() {
    let key = |root, minor| Chord { root, minor };
    let chord = |root, minor| Some(Chord { root, minor });
    // I IV V I vi in C.
    let c = marked_round(0.0, 10, &[(0, false), (5, false), (7, false), (0, false), (9, true)]);
    assert_eq!(key_stretches(&c), vec![(0.0, f64::INFINITY, key(0, false))]);
    // i iv i VI V in E minor.
    let e = marked_round(0.0, 10, &[(4, true), (9, true), (4, true), (0, false), (11, false)]);
    assert_eq!(key_stretches(&e), vec![(0.0, f64::INFINITY, key(4, true))]);
    // Too few chords: no key.
    assert_eq!(key_stretches(&c[..4]), vec![]);
    // The last eight bars of C a semitone up are a change of key, dated to
    // the first chord there; and eight bars in the middle, there and back.
    let round = |up: u8| [(up, false), (up + 5, false), (up + 7, false), (up + 9, true)];
    let mut lifted = marked_round(0.0, 10, &round(0));
    lifted.extend(marked_round(80.0, 2, &round(1)));
    assert_eq!(
        key_stretches(&lifted),
        vec![(0.0, 80.0, key(0, false)), (80.0, f64::INFINITY, key(1, false))]
    );
    lifted.extend(marked_round(96.0, 10, &round(0)));
    assert_eq!(
        key_stretches(&lifted),
        vec![
            (0.0, 80.0, key(0, false)),
            (80.0, 96.0, key(1, false)),
            (96.0, f64::INFINITY, key(0, false))
        ]
    );
    // Two bars of other chords are none.
    let mut passing = marked_round(0.0, 10, &round(0));
    passing.extend(marked_round(80.0, 1, &[(1, false), (6, false)]));
    passing.extend(marked_round(84.0, 10, &round(0)));
    assert_eq!(key_stretches(&passing), vec![(0.0, f64::INFINITY, key(0, false))]);
    // A key scores as the band's does.
    let (a_minor, c_major) = (Chord { root: 9, minor: true }, Chord { root: 0, minor: false });
    assert_eq!(key_score(a_minor, a_minor), 1.0);
    assert_eq!(key_score(c_major, a_minor), 0.5);
    assert_eq!(key_score(a_minor, c_major), 0.5);
    assert_eq!(key_score(Chord { root: 7, minor: false }, c_major), 0.0);
    // The marked changes: the chord before stands through none.
    let marked = [
        (0.0, 1.0, chord(0, false)),
        (1.0, 2.0, None),
        (2.0, 3.0, chord(0, false)),
        (3.0, 4.0, chord(7, false)),
    ];
    assert_eq!(marked_changes(&marked), vec![0.0, 3.0]);
}

#[test]
fn aam_parts_are_read_with_their_keys() {
    let text = "@RELATION 'Segment information of 0010'\n\n@ATTRIBUTE 'Key' STRING\n\n@DATA\n\
                0.0,'A',141,'Bmaj','[AltoSax,BrightPiano]','[MelodyBow,ChordPadsRanged]'\n\
                10.212766,'C',141,'D#min','[AltoSax,Sitar]','[MelodyBow,BassLine]'\n\
                17.021276,'B',141,'N.C.','[Drums]','[RhythmSimpleGrooves]'\n\
                177.02129,'end',0,'','[]','[]'\n";
    let parts = aam_parts(text);
    assert_eq!(
        parts,
        vec![
            (0.0, Some(Chord { root: 11, minor: false })),
            (10.212766, Some(Chord { root: 3, minor: true })),
            (17.021276, None),
            (177.02129, None),
        ]
    );
    // Parts that follow in one key are one stretch; a part with none ends it.
    let (b, e) = (Chord { root: 11, minor: false }, Chord { root: 4, minor: true });
    let parts = [
        (0.0, Some(b)),
        (10.0, Some(b)),
        (20.0, Some(e)),
        (30.0, None),
        (35.0, Some(e)),
        (45.0, None),
    ];
    assert_eq!(runs(&parts), vec![(0.0, 20.0, b), (20.0, 30.0, e), (35.0, 45.0, e)]);
}

#[test]
fn a_key_told_late_is_not_a_false_one() {
    let (c, d, f) = (
        Chord { root: 0, minor: false },
        Chord { root: 2, minor: false },
        Chord { root: 5, minor: false },
    );
    // A song in C for 40 s, then in D for 40 s.
    let keys = [(0.0, 40.0, c), (40.0, 80.0, d)];
    let follow = |told: &dyn Fn(f64) -> Chord| {
        let mut out = KeyHeard::new(&keys);
        for n in 1..8000 {
            let t = n as f64 * 0.01;
            out.hear(&keys, 0.0, t, (told(t), 1.0));
        }
        out
    };
    // Told ten seconds late: late, not false, and wrong for two seconds (of
    // the 64 judged, from 8 s into each key).
    let late = follow(&|t| if t < 50.0 { c } else { d });
    assert_eq!((late.wrong, late.switches), (0, 1));
    assert!((late.turns[0].told.unwrap() - 10.0).abs() < 0.02);
    assert!((late.all - late.exact).abs_diff(200) <= 1, "{}", late.all - late.exact);
    assert!((late.minutes() - 64.0 / 60.0).abs() < 0.001);
    // A key that does not stand, for a moment: one false change there, and
    // none back.
    let astray = follow(&|t| {
        if (20.0..25.0).contains(&t) {
            f
        } else if t < 43.0 {
            c
        } else {
            d
        }
    });
    assert_eq!((astray.wrong, astray.switches), (1, 3));
    assert!((astray.turns[0].told.unwrap() - 3.0).abs() < 0.02);
}
