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
//!   marked: a song's key is taken as the one whose scale best fits the
//!   notes of its marked chords, as teach/marks.py takes one from BTC's.
//! - `aam`: AAM, the Artificial Audio Multitracks (Ostermann and Vatolkin,
//!   CC BY 4.0), whose makers wrote down the key of every part of every
//!   song. Only the tenth kept back from teaching is heard (the songs
//!   numbered in tens); of those, the chosen half are those whose tens are
//!   even.
//!
//! `BUTTERCANDY_HELD` set hears the held half instead (RWC's odd songs,
//! AAM's odd tens), `BUTTERCANDY_SETS=rwc-p` or `aam` only that set,
//! `BUTTERCANDY_EACH` set prints every recording's own line, and
//! `BUTTERCANDY_AAM` names AAM's folder (`~/buttercandy-teach/aam` if not
//! given). `BUTTERCANDY_CHORDS_AFRESH=1` has the harmony net begin again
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
/// Of AAM's parts, those at least this long are judged (seconds), from
/// this far into each.
const PART_LONG: f64 = 12.0;
const PART_IN: f64 = 8.0;
/// A change of key counts as told if it is told within this long of it.
const KEY_WITHIN: f64 = 8.0;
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

/// An RWC popular song: its name, where it is, its marked chords, and the
/// key they fit.
struct Song {
    name: String,
    audio: PathBuf,
    chords: Vec<Marked>,
    key: Option<Chord>,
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
            let key = fitted_key(&chords);
            Song {
                name,
                audio,
                chords,
                key,
            }
        })
        .collect()
}

/// The key whose scale best fits the notes of the marked chords, each for
/// as long as it lasts (by the Krumhansl-Kessler profiles, as
/// teach/marks.py fits a key to a song's chords); `None` where fewer than
/// ten seconds of chords are marked.
fn fitted_key(chords: &[Marked]) -> Option<Chord> {
    let mut whole = [0.0f64; 12];
    for &(from, to, chord) in chords {
        if let Some(chord) = chord {
            for n in chord.notes() {
                whole[n as usize] += to - from;
            }
        }
    }
    // (Each chord counts its three notes: thirty seconds of notes.)
    if whole.iter().sum::<f64>() < 30.0 {
        return None;
    }
    let mut best = (f64::MIN, None);
    for minor in [false, true] {
        let profile = if minor { &MINOR } else { &MAJOR };
        for root in 0..12 {
            let fit = pearson(&whole, |pc| profile[(pc + 12 - root) % 12]);
            if fit > best.0 {
                best = (
                    fit,
                    Some(Chord {
                        root: root as u8,
                        minor,
                    }),
                );
            }
        }
    }
    best.1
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

/// How many equal spans of belief (0..1) its calibration is counted in.
const FIFTHS: usize = 5;

/// What came of hearing one RWC song: the changes of chord told (when each
/// began, as dated back, and when it was told), and of the chord settled;
/// the marked ones; how often the chord told and the chord settled were the
/// marked triad (right, of how many moments); in each fifth of the chord's
/// belief, how many moments, their belief summed and how many were right;
/// and how long the song is (minutes).
struct Told {
    changes: Vec<(f64, f64)>,
    settled: Vec<(f64, f64)>,
    marked: Vec<f64>,
    right: usize,
    settled_right: usize,
    all: usize,
    belief: [(usize, f64, usize); FIFTHS],
    minutes: f64,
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
            marked: marked_changes(&song.chords),
            right: 0,
            settled_right: 0,
            all: 0,
            belief: [(0, 0.0, 0); FIFTHS],
            minutes: audio.len() as f64 / (2.0 * RATE as f64 * 60.0),
        };
        let (mut last, mut last_settled) = (None, None);
        hear(&audio, |a, t| {
            let (chord, settled) = (a.chords.chord, a.pull.settled);
            if last.is_some_and(|l| l != chord) {
                out.changes.push((t - a.chords.held as f64, t));
            }
            if last_settled.is_some_and(|l| l != settled) {
                out.settled.push((t - (a.time - a.pull.settled_since), t));
            }
            (last, last_settled) = (Some(chord), Some(settled));
            // (As real_chords counts: not in a marked chord's first 0.3 s.)
            if let Some((marked, from)) = marked_at(&song.chords, t)
                && t - from > 0.3
            {
                out.all += 1;
                out.right += (chord == marked) as usize;
                out.settled_right += (settled == marked) as usize;
                let belief = a.chords.belief.clamp(0.0, 1.0);
                let fifth = &mut out.belief[((belief * FIFTHS as f32) as usize).min(FIFTHS - 1)];
                *fifth = (
                    fifth.0 + 1,
                    fifth.1 + belief as f64,
                    fifth.2 + (chord == marked) as usize,
                );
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
    let (f, found_share, right_share) = f_found_right(found, all_told, all_marked);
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
        "the changes told, dated back to when they began, against the marked, within {NEAR} s: F {f:.1}% (found {found_share:.1}%, right {right_share:.1}%)"
    );
    println!(
        "a change told, after the marked one: median {late:.2} s, 90th percentile {late90:.2} s; dated back to {dated:+.2} s of it (median)"
    );
    println!("-- new --");
    // B1: in each fifth of belief, the share of moments the chord was right,
    // against the belief itself; the expected calibration error over all.
    let mut fifths = [(0usize, 0.0f64, 0usize); FIFTHS];
    for t in &told {
        for (sum, one) in fifths.iter_mut().zip(&t.belief) {
            *sum = (sum.0 + one.0, sum.1 + one.1, sum.2 + one.2);
        }
    }
    let moments: usize = fifths.iter().map(|f| f.0).sum();
    let ece: f64 = fifths
        .iter()
        .filter(|f| f.0 > 0)
        .map(|f| f.0 as f64 / moments.max(1) as f64 * (f.2 as f64 / f.0 as f64 - f.1 / f.0 as f64).abs())
        .sum();
    let shares: Vec<Option<f64>> = fifths
        .iter()
        .map(|f| (f.0 > 0).then(|| f.2 as f64 / f.0 as f64))
        .collect();
    let rises = shares.windows(2).all(|w| match (w[0], w[1]) {
        (Some(a), Some(b)) => b > a,
        _ => true,
    });
    let cells: Vec<String> = fifths
        .iter()
        .enumerate()
        .map(|(i, f)| {
            format!(
                "{:.1}-{:.1}: {:4.1}% of the time, right {}",
                i as f64 / FIFTHS as f64,
                (i + 1) as f64 / FIFTHS as f64,
                100.0 * f.0 as f64 / moments.max(1) as f64,
                if f.0 > 0 {
                    format!(
                        "{:5.1}% (belief {:.2})",
                        100.0 * f.2 as f64 / f.0 as f64,
                        f.1 / f.0 as f64
                    )
                } else {
                    "-".to_string()
                }
            )
        })
        .collect();
    println!(
        "B1, the chord's belief over the same moments: {}; expected calibration error {ece:.3}; the share right rises with each fifth: {}",
        cells.join("; "),
        if rises { "yes" } else { "no" }
    );
    // B2: the chord settled, against the chord told.
    let all_settled: usize = told.iter().map(|t| t.settled.len()).sum();
    let (f, found_share, right_share) = f_found_right(settled_found, all_settled, all_marked);
    let settled_right = told
        .iter()
        .map(|t| t.settled_right as f64 / t.all.max(1) as f64)
        .sum::<f64>()
        / told.len() as f64;
    let (settled_late, settled_late90) = median_and_90th(&mut settled_late);
    println!(
        "B2, the chord settled (a chord told, once it has held a beat): {:.1} changes a minute (told {:.1}, marked {:.1}); against the marked within {NEAR} s, dated back: F {f:.1}% (found {found_share:.1}%, right {right_share:.1}%); right {:.1}% of the time (told {:.1}%); a settled change known a median {settled_late:.2} s after the marked one (90th percentile {settled_late90:.2} s)",
        all_settled as f64 / minutes,
        all_told as f64 / minutes,
        all_marked as f64 / minutes,
        100.0 * settled_right,
        100.0 * right
    );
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

/// The key as the app tells it, on the RWC popular songs (whose key is
/// taken from their marked chords) and on AAM's songs (whose every part's
/// key is known): how often it is right, how often it changes where it
/// should not, how soon it is first told, and how soon a change of key is.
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

/// What came of hearing one RWC song's key: after its first 30 s, the
/// key's score summed, of how many moments, and how many of those exactly
/// right, and how many times it changed then; when it was first told, and
/// how it scored then.
#[derive(Default)]
struct KeyHeard {
    score: f64,
    all: usize,
    exact: usize,
    switches: usize,
    first: Option<(f64, f64)>,
    last: Option<Chord>,
}

fn rwc_keys() {
    let songs: Vec<Song> = rwc_songs().into_iter().filter(|s| s.key.is_some()).collect();
    if songs.is_empty() {
        println!("rwc-p: not there (looked in {})", real::root().display());
        return;
    }
    let heard: Vec<[KeyHeard; 2]> = each(&songs, |song| {
        let audio = player::decode(&song.audio, RATE).unwrap_or_else(|e| panic!("{}: {e}", song.name));
        let right = song.key.unwrap_or_default();
        let mut out: [KeyHeard; 2] = Default::default();
        hear(&audio, |a, t| {
            for (h, which) in out.iter_mut().zip(WHICH) {
                let (key, sure) = which.of(a);
                if h.first.is_none() && sure >= KEY_TOLD {
                    h.first = Some((t, key_score(key, right)));
                }
                if t >= SETTLED {
                    h.score += key_score(key, right);
                    h.all += 1;
                    h.exact += (key == right) as usize;
                    h.switches += h.last.is_some_and(|l| l != key) as usize;
                }
                h.last = Some(key);
            }
        });
        out
    });
    for which in WHICH {
        if let Which::BySong = which {
            println!("-- new --");
            println!("the key heard song by song:");
        }
        let heard: Vec<&KeyHeard> = heard.iter().map(|h| &h[which as usize]).collect();
        rwc_key_lines(&songs, &heard);
    }
}

/// The lines for the key heard in the RWC songs.
fn rwc_key_lines(songs: &[Song], heard: &[&KeyHeard]) {
    let n = songs.len() as f64;
    let score = heard.iter().map(|h| h.score / h.all.max(1) as f64).sum::<f64>() / n;
    let exact = heard.iter().map(|h| h.exact as f64 / h.all.max(1) as f64).sum::<f64>() / n;
    let switches = heard.iter().map(|h| h.switches as f64).sum::<f64>() / n;
    let steady = heard.iter().filter(|h| h.switches == 0).count();
    let mut firsts: Vec<f64> = heard.iter().filter_map(|h| h.first.map(|f| f.0)).collect();
    let first_right = heard.iter().filter(|h| h.first.is_some_and(|f| f.1 == 1.0)).count();
    let first_relative = heard.iter().filter(|h| h.first.is_some_and(|f| f.1 == 0.5)).count();
    let (first, first90) = median_and_90th(&mut firsts);
    let minor = songs.iter().filter(|s| s.key.is_some_and(|k| k.minor)).count();
    if std::env::var("BUTTERCANDY_EACH").is_ok() {
        for (song, h) in songs.iter().zip(heard) {
            println!(
                "{:12} key {:9} after 30 s {:5.1}% (exactly {:5.1}%), {:3} switches, first told {}",
                song.name,
                song.key.map_or("-".into(), |k| format!(
                    "{}{}",
                    k.name(),
                    if k.minor { "" } else { " maj" }
                )),
                100.0 * h.score / h.all.max(1) as f64,
                100.0 * h.exact as f64 / h.all.max(1) as f64,
                h.switches,
                h.first.map_or("never".into(), |f| format!("at {:.1} s", f.0))
            );
        }
    }
    println!(
        "rwc-p, {} songs ({}; keys fitted to the marked chords: {} major, {minor} minor)",
        songs.len(),
        half_name(),
        songs.len() - minor
    );
    println!(
        "the key after a song's first {SETTLED:.0} s: right {:.1}% (1 for the key, 0.5 for its relative), exactly {:.1}%",
        100.0 * score,
        100.0 * exact
    );
    println!(
        "switches of key told after {SETTLED:.0} s: {switches:.2} a song ({steady} of {} songs with none)",
        songs.len()
    );
    println!(
        "the first key told (sure {KEY_TOLD} or more): median {first:.1} s in, 90th percentile {first90:.1} s; right then in {first_right} songs, its relative in {first_relative}, never told in {}",
        heard.iter().filter(|h| h.first.is_none()).count()
    );
}

/// What came of hearing one AAM song: in its long parts, from a few
/// seconds in, the moments the key was exactly right, of how many, and the
/// changes of key told there (none should be); its changes of key, and for
/// each how long until the new key was told, if it was soon enough; and
/// when the key was first told.
#[derive(Clone)]
struct AamHeard {
    right: usize,
    all: usize,
    false_changes: usize,
    steady_minutes: f64,
    changes: Vec<Option<f64>>,
    first: Option<f64>,
    minutes: f64,
    last: Option<Chord>,
}

fn aam_keys() {
    let songs = aam_songs();
    if songs.is_empty() {
        println!("aam: not there (looked in {})", aam_root().display());
        return;
    }
    let heard: Vec<[AamHeard; 2]> = each(&songs, |song| {
        let audio = player::decode(&song.audio, RATE).unwrap_or_else(|e| panic!("{}: {e}", song.number));
        let parts = &song.parts;
        // Each span judged: from a few seconds into a long part to its end,
        // and its key.
        let judged: Vec<(f64, f64, Chord)> = parts
            .windows(2)
            .filter_map(|w| {
                let (from, to) = (w[0].0, w[1].0);
                (to - from >= PART_LONG).then_some((from + PART_IN, to, w[0].1?))
            })
            .collect();
        // Each change of key: when, and to which.
        let changes: Vec<(f64, Chord)> = parts
            .windows(2)
            .filter_map(|w| match (w[0].1, w[1].1) {
                (Some(a), Some(b)) if a != b && w[1].0 < parts[parts.len() - 1].0 => Some((w[1].0, b)),
                _ => None,
            })
            .collect();
        let one = AamHeard {
            right: 0,
            all: 0,
            false_changes: 0,
            steady_minutes: judged.iter().map(|j| j.1 - j.0).sum::<f64>() / 60.0,
            changes: vec![None; changes.len()],
            first: None,
            minutes: audio.len() as f64 / (2.0 * RATE as f64 * 60.0),
            last: None,
        };
        let mut out = [one.clone(), one];
        hear(&audio, |a, t| {
            for (out, which) in out.iter_mut().zip(WHICH) {
                let (key, sure) = which.of(a);
                if out.first.is_none() && sure >= KEY_TOLD {
                    out.first = Some(t);
                }
                let switched = out.last.is_some_and(|l| l != key);
                out.last = Some(key);
                if let Some(&(_, _, right)) = judged.iter().find(|j| t >= j.0 && t < j.1) {
                    out.all += 1;
                    out.right += (key == right) as usize;
                    out.false_changes += switched as usize;
                }
                if switched {
                    for (told, &(at, to)) in out.changes.iter_mut().zip(&changes) {
                        if told.is_none() && key == to && t > at && t <= at + KEY_WITHIN {
                            *told = Some(t - at);
                        }
                    }
                }
            }
        });
        out
    });
    for which in WHICH {
        if let Which::BySong = which {
            println!("-- new --");
            println!("the key heard song by song:");
        }
        let heard: Vec<&AamHeard> = heard.iter().map(|h| &h[which as usize]).collect();
        aam_key_lines(&songs, &heard);
    }
}

/// The lines for the key heard in AAM's songs.
fn aam_key_lines(songs: &[AamSong], heard: &[&AamHeard]) {
    let minutes: f64 = heard.iter().map(|h| h.minutes).sum();
    let (right, all) = (
        heard.iter().map(|h| h.right).sum::<usize>(),
        heard.iter().map(|h| h.all).sum::<usize>(),
    );
    let changes: usize = heard.iter().map(|h| h.changes.len()).sum();
    let mut told: Vec<f64> = heard.iter().flat_map(|h| h.changes.iter().flatten().copied()).collect();
    let steady: f64 = heard.iter().map(|h| h.steady_minutes).sum();
    let false_changes: usize = heard.iter().map(|h| h.false_changes).sum();
    let mut firsts: Vec<f64> = heard.iter().filter_map(|h| h.first).collect();
    let (first, first90) = median_and_90th(&mut firsts);
    let found = told.len();
    let (soon, _) = median_and_90th(&mut told);
    if std::env::var("BUTTERCANDY_EACH").is_ok() {
        for (song, h) in songs.iter().zip(heard) {
            println!(
                "{:04} key right {:5.1}% of {:5.1} min in long parts; {:2} of {:2} changes told; {:2} told where none is",
                song.number,
                100.0 * h.right as f64 / h.all.max(1) as f64,
                h.steady_minutes,
                h.changes.iter().flatten().count(),
                h.changes.len(),
                h.false_changes
            );
        }
    }
    println!(
        "aam, {} songs kept back ({}), {minutes:.0} minutes, {steady:.0} of them in parts of {PART_LONG:.0} s or more from {PART_IN:.0} s in:",
        songs.len(),
        half_name()
    );
    println!(
        "the part's key exactly right {:.1}% of that time; {:.2} changes of key told a minute in it (none are there)",
        100.0 * right as f64 / all.max(1) as f64,
        false_changes as f64 / steady.max(1e-9)
    );
    println!(
        "{changes} changes of key: {:.1}% told within {KEY_WITHIN:.0} s (median {soon:.1} s after)",
        100.0 * found as f64 / changes.max(1) as f64
    );
    println!("the first key told (sure {KEY_TOLD} or more): median {first:.1} s in, 90th percentile {first90:.1} s");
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

/// The key as one song follows another: how often the key told is the new
/// song's (1 for it, 0.5 for its relative) in the first ten seconds after
/// the change, from ten to thirty, and from thirty to sixty; and the
/// chord right in the first thirty. The songs and the ways they follow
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
        let right = after.key?;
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
            if let Some(span) = (0..3).find(|&s| since >= AFTER[s] && since < AFTER[s + 1]) {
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
        println!(
            "{name:11} {:7} | {:6.1}%  {:6.1}%  {:6.1}%                  | {:5.1}%",
            of.len(),
            share(0),
            share(1),
            share(2),
            100.0 * chords.iter().sum::<f64>() / chords.len().max(1) as f64
        );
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

#[test]
fn a_key_is_fitted_to_the_marked_chords() {
    let chord = |root, minor| Some(Chord { root, minor });
    // I IV V I vi in C, two seconds each, over and over.
    let c: Vec<Marked> = (0..10)
        .flat_map(|k| {
            [(0, false), (5, false), (7, false), (0, false), (9, true)]
                .into_iter()
                .enumerate()
                .map(move |(i, (root, minor))| {
                    let at = 10.0 * k as f64 + 2.0 * i as f64;
                    (at, at + 2.0, chord(root, minor))
                })
        })
        .collect();
    assert_eq!(fitted_key(&c), chord(0, false));
    // i iv i VI V in E minor.
    let e: Vec<Marked> = (0..10)
        .flat_map(|k| {
            [(4, true), (9, true), (4, true), (0, false), (11, false)]
                .into_iter()
                .enumerate()
                .map(move |(i, (root, minor))| {
                    let at = 10.0 * k as f64 + 2.0 * i as f64;
                    (at, at + 2.0, chord(root, minor))
                })
        })
        .collect();
    assert_eq!(fitted_key(&e), chord(4, true));
    // Too few chords: no key.
    assert_eq!(fitted_key(&c[..2]), None);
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
}
