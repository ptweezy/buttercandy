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
//! (`~/buttercandy-teach/aam` if not given). `BUTTERCANDY_CAPTURE` hears it
//! all through that capture condition (capture.rs). `BUTTERCANDY_CHORDS_AFRESH=1`
//! has the harmony net begin again after a silence (pull.rs), and
//! `BUTTERCANDY_KEYS_BY_SONG=1` shows the key heard song by song (harmony.rs).

use std::path::PathBuf;

use crate::audio::analysis::Analysis;
use crate::audio::band::{self, RATE, Track};
use crate::audio::capture;
use crate::audio::changes::{self, How};
use crate::audio::harmony::Chord;
use crate::audio::judge::{self, Score};
use crate::audio::player;
use crate::audio::pull::{self, Followed, Sounding, Tension};
use crate::audio::real::{self, each};
use crate::audio::ring::Tap;
use crate::audio::scores;

/// What is kept of a song of the band's as it is heard for the scoreboard
/// (the tension at each frame, when the harmony came home, and how long it
/// was heard in each key, as told song by song and as the net holds it),
/// and its score (trials/mod.rs): the mean tension while the key's dominant
/// sounds and while its tonic does, and how many moves home there are, were
/// told, and were told where one is.
#[derive(Default)]
pub struct Band {
    tension: Vec<(f64, f32)>,
    homes: Vec<f64>,
    keys: [f32; 24],
    held: [f32; 24],
    home_count: u32,
    dominant: Option<f64>,
    tonic: Option<f64>,
    marked: usize,
    found: usize,
}

/// The analyzer after a frame of the song, `t` seconds in.
pub fn band_frame(band: &mut Band, t: f64, a: &Analysis) {
    band.tension.push((t, a.pull.tension));
    band.keys[a.chords.song_key.index()] += 1.0;
    for (sum, likely) in band.held.iter_mut().zip(a.chords.keys_heard) {
        *sum += likely;
    }
    if a.pull.homes != band.home_count {
        band.homes.push(t - (a.time - a.pull.home_at));
        band.home_count = a.pull.homes;
    }
}

/// The song heard through, against what is known of it (`track.truth`).
pub fn band_song(band: &mut Band, track: &Track) {
    let truth = &track.truth;
    let key = Chord {
        root: truth.key.0,
        minor: truth.key.1,
    };
    let of = |root: u8, minor: bool| Chord { root, minor };
    let mean = |which: &dyn Fn(Chord) -> bool| {
        let over: Vec<f64> = band
            .tension
            .iter()
            .filter(|(t, _)| {
                let chord = truth.chords.iter().find(|c| *t >= c.0 && *t < c.1);
                chord.is_some_and(|c| which(of(c.2, c.3)))
            })
            .map(|f| f.1 as f64)
            .collect();
        (!over.is_empty()).then(|| over.iter().sum::<f64>() / over.len() as f64)
    };
    let fifth = of((key.root + 7) % 12, false);
    (band.dominant, band.tonic) = (mean(&|c| c == fifth), mean(&|c| c == key));
    let mut chords: Vec<(f64, Chord)> = Vec::new();
    for c in &truth.chords {
        if chords.last().is_none_or(|l| l.1 != of(c.2, c.3)) {
            chords.push((c.0, of(c.2, c.3)));
        }
    }
    let marked: Vec<f64> = homes(&chords, &[(0.0, f64::INFINITY, key)])
        .iter()
        .map(|h| h.0)
        .collect();
    band.homes.sort_by(f64::total_cmp);
    (band.marked, band.found) = (marked.len(), pairs(&band.homes, &marked).len());
}

/// The lines for the band's songs heard at one frame rate (`set`), after
/// the scoreboard's own.
pub fn band_lines(set: &str, songs: &[(&Score, &Band)], lines: &mut Vec<String>) {
    let mut cells = Vec::new();
    for (score, band) in songs {
        if let (Some(dominant), Some(tonic)) = (band.dominant, band.tonic) {
            cells.push(format!("{} {dominant:.3}/{tonic:.3}", score.name));
            let of = format!("{set}/{}", score.name);
            scores::row("scoreboard", &of, "tension on the dominant", dominant);
            scores::row("scoreboard", &of, "tension on the tonic", tonic);
        }
    }
    lines.push(format!(
        "the harmony's tension on the dominant and on the tonic: {}",
        cells.join(", ")
    ));
    let sum = |of: &dyn Fn(&Band) -> usize| songs.iter().map(|(_, band)| of(band)).sum::<usize>();
    let (marked, told, found) = (sum(&|b| b.marked), sum(&|b| b.homes.len()), sum(&|b| b.found));
    let (f, found_share, right_share) = f_found_right(found, told, marked);
    let each: Vec<String> = songs
        .iter()
        .filter(|(_, b)| b.marked + b.homes.len() > 0)
        .map(|(s, b)| format!("{} {}/{}/{}", s.name, b.found, b.homes.len(), b.marked))
        .collect();
    lines.push(format!(
        "coming home: F {f:.1}% (found {found_share:.1}%, right {right_share:.1}%); found, told and there: {}",
        each.join(", ")
    ));
    let most = |of: &[f32; 24]| {
        let most = (0..24).max_by(|&a, &b| of[a].total_cmp(&of[b])).unwrap_or(0);
        Chord::of(most).name()
    };
    let each: Vec<String> = songs
        .iter()
        .map(|(s, b)| format!("{} {}/{}", s.name, most(&b.keys), most(&b.held)))
        .collect();
    lines.push(format!(
        "the key most of the time, as told song by song and as the net holds it: {}",
        each.join(", ")
    ));
}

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
/// analyzer and how far into the music it is (seconds). Through the capture
/// condition `BUTTERCANDY_CAPTURE` names, if it names one: then as far as the
/// analyzer has been given the music.
fn hear(audio: &[f32], mut each: impl FnMut(&Analysis, f64)) {
    let mut a = Analysis::new().mindful();
    if let Some(c) = capture::from_env() {
        capture::hand_over(&c, audio, RATE, &mut a, 100.0, |a, t| each(a, t));
        return;
    }
    let tap = Tap::new();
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

/// An RWC popular song: its name, where it is, its marked chords, the keys
/// they stand in, and its marked beats.
struct Song {
    name: String,
    audio: PathBuf,
    chords: Vec<Marked>,
    /// The notes of each marked chord, and its bass, where they are known.
    notes: Vec<Option<([bool; 12], u8)>>,
    keys: Vec<InKey>,
    beats: Beats,
}

/// The RWC popular songs of the half heard, every other one as in real.rs.
fn rwc_songs() -> Vec<Song> {
    let marks = real::root().join("rwc-annotations/01_annotations_preprocessed/chords/RWC-P");
    real::rwc()
        .into_iter()
        .enumerate()
        .filter(|(i, _)| i % 2 == held())
        .map(|(_, (name, audio, [beats, ..]))| {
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
            let notes: Vec<_> = text
                .lines()
                .skip(1)
                .filter_map(|line| line.split(';').nth(2).map(marked_notes))
                .collect();
            assert_eq!(notes.len(), chords.len(), "{name}: the notes of every chord");
            let beats = std::fs::read_to_string(beats).unwrap_or_default();
            Song {
                name,
                audio,
                keys: key_stretches(&chords),
                chords,
                notes,
                beats: Beats(real::table(&beats, ';').map(|b| (b[0], b[1] as usize)).collect()),
            }
        })
        .collect()
}

/// The beats marked in a song: when, and which of its bar (from 1).
struct Beats(Vec<(f64, usize)>);

impl Beats {
    /// How long a beat lasts at `t`: the one under way, or where the beat
    /// was lost for a while, the song's middle one.
    fn period(&self, t: f64) -> f64 {
        let gaps = || self.0.windows(2).map(|w| w[1].0 - w[0].0);
        let at = self.0.partition_point(|b| b.0 <= t).max(1) - 1;
        match gaps().nth(at.min(self.0.len().saturating_sub(2))) {
            Some(gap) if gap > 0.0 && gap <= 1.5 => gap,
            _ => {
                let mut gaps: Vec<f64> = gaps().collect();
                if gaps.is_empty() {
                    0.5
                } else {
                    median_and_90th(&mut gaps).0
                }
            }
        }
    }

    /// How many bars begin from `from` up to `to`.
    fn bars(&self, from: f64, to: f64) -> usize {
        self.0.iter().filter(|b| b.1 == 1 && b.0 >= from && b.0 < to).count()
    }
}

/// The marked chords as the app settles its own: when each began that held
/// for a beat and was not the one before it (a chord standing through what
/// is no major or minor chord).
fn settled_marks(chords: &[Marked], beats: &Beats) -> Vec<(f64, Chord)> {
    let mut runs: Vec<Marked> = Vec::new();
    for &(from, to, chord) in chords {
        match runs.last_mut() {
            Some(last) if chord.is_none() || chord == last.2 => last.1 = to,
            _ if chord.is_some() => runs.push((from, to, chord)),
            _ => {}
        }
    }
    let mut out: Vec<(f64, Chord)> = Vec::new();
    for (from, to, chord) in runs {
        if let Some(chord) = chord
            && to - from >= beats.period(from)
            && out.last().is_none_or(|l| l.1 != chord)
        {
            out.push((from, chord));
        }
    }
    out
}

/// The moves home among chords one after another, in the key standing at
/// each: when, and how strong a move it is (`pull::homeward`).
fn homes(chords: &[(f64, Chord)], keys: &[InKey]) -> Vec<(f64, f32)> {
    chords
        .windows(2)
        .filter_map(|w| {
            let weight = pull::homeward(w[0].1, w[1].1, standing(keys, w[1].0)?.0);
            (weight > 0.0).then_some((w[1].0, weight))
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
    pulled: Pulled,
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
            pulled: Pulled::default(),
        };
        let (mut last, mut last_settled) = (None, None);
        hear(&audio, |a, t| {
            out.pulled.hear(a, t);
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
        ("songs", songs.len() as f64),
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
    let pulled: Vec<&Pulled> = told.iter().map(|t| &t.pulled).collect();
    pulled_lines(&songs, &pulled, minutes);
}

/// What is told of the harmony's pull through a song (seconds): the tension
/// every hundredth of a second (when, and how much), and the analyzer's clock
/// at each; each time it came home (dated back, and
/// when it was told); each chord settled (dated back) and how unexpected it
/// was; and each beat of the app's (when, the forecast a quarter into it,
/// its changes a bar, and how many beats make eight bars).
#[derive(Default)]
struct Pulled {
    tension: Vec<(f64, f32)>,
    clock: Vec<f64>,
    homes: Vec<(f64, f64)>,
    settled: Vec<(f64, f32)>,
    beats: Vec<(f64, f32, f32, usize)>,
    home_count: u32,
    settled_since: f64,
    beat: f64,
    /// All of it line by line, to be looked into elsewhere (`told_lines`).
    text: String,
}

impl Pulled {
    fn hear(&mut self, a: &Analysis, t: f64) {
        use std::fmt::Write as _;
        let (pull, harmony) = (&a.pull, &a.chords);
        // (The analyzer's clock runs beside the music's.)
        let dated = |at: f64| t - (a.time - at);
        self.tension.push((t, pull.tension));
        self.clock.push(a.time);
        if pull.homes != self.home_count {
            let at = dated(pull.home_at);
            self.homes.push((at, t));
            let _ = writeln!(self.text, "H\t{at:.2}\t{t:.2}\t{:.3}", pull.home_strength);
        }
        if pull.settled_since != self.settled_since {
            let at = dated(pull.settled_since);
            self.settled.push((at, pull.surprise));
            let _ = writeln!(
                self.text,
                "T\t{at:.2}\t{t:.2}\t{}\t{:.4}\t{:.3}\t{}\t{:.3}\t{}",
                pull.settled.index(),
                pull.surprise,
                harmony.belief,
                harmony.song_key.index(),
                harmony.song_key_sure,
                a.form.songs
            );
        }
        (self.home_count, self.settled_since) = (pull.homes, pull.settled_since);
        let beats = a.grid.beats();
        if beats.floor() > self.beat {
            self.beats.push((t, f32::NAN, f32::NAN, 8 * a.grid.meter()));
        }
        self.beat = self.beat.max(beats.floor());
        if let Some(beat) = self.beats.last_mut()
            && beat.1.is_nan()
            && beats - self.beat >= 0.25
        {
            (beat.1, beat.2) = (pull.next, pull.per_bar);
            let (next, per_bar, grid) = (pull.next, pull.per_bar, &a.grid);
            let _ = writeln!(
                self.text,
                "B\t{:.2}\t{next:.4}\t{per_bar:.3}\t{}\t{}\t{:.3}",
                beat.0,
                (self.beat - grid.first() as f64).rem_euclid(grid.meter().max(1) as f64),
                grid.meter(),
                grid.lock
            );
        }
    }
}

/// Writes `text`, what was told through the song `name` of `set`, where
/// `BUTTERCANDY_TELLINGS` says (`<that>/<set>/<name>.tsv`), if it does.
fn keep_tellings(set: &str, name: &str, text: &str) {
    let Some(dir) = std::env::var_os("BUTTERCANDY_TELLINGS") else {
        return;
    };
    let dir = PathBuf::from(dir).join(set);
    std::fs::create_dir_all(&dir).expect("the tellings' folder");
    std::fs::write(dir.join(format!("{name}.tsv")), text).expect("the tellings");
}

/// Everything told of the pull through a song beside what is marked, kept as
/// `keep_tellings` does, line by line: `T`, a chord settled (when it began,
/// when it was told, which, how unexpected it was told to be, the belief in
/// it, the key, how sure, and how many songs had been told); `H`, coming
/// home (when, when told, how strongly); `B`, a beat (when, the forecast,
/// changes a bar, its place in the bar, the bar's beats, the grid's hold);
/// `M`, a chord settled in the marks (when, which, the key it stands in, how
/// unexpected it is, and whether it is new to the song); `h`, a marked move
/// home (when, how strong); `X`, ten times a second, the tension, and that
/// of the marks where a chord is marked. Chords and keys by their number
/// (`index`).
fn told_lines(song: &Song, told: &Pulled, marks: &[(f64, Chord)], expected: &[(f64, bool)]) {
    use std::fmt::Write as _;
    let mut text = told.text.clone();
    for ((at, chord), (unexpected, fresh)) in marks.iter().zip(expected) {
        let key = standing(&song.keys, *at).map_or(Chord::default(), |k| k.0);
        let _ = writeln!(
            text,
            "M\t{at:.2}\t{}\t{}\t{unexpected:.4}\t{}",
            chord.index(),
            key.index(),
            *fresh as u8
        );
    }
    for (at, weight) in homes(marks, &song.keys) {
        let _ = writeln!(text, "h\t{at:.2}\t{weight:.1}");
    }
    let truth = marked_tension(song, &told.tension);
    for ((t, tension), marked) in told.tension.iter().zip(truth).skip(9).step_by(10) {
        let marked = marked.map_or("-".to_string(), |m| format!("{m:.4}"));
        let _ = writeln!(text, "X\t{t:.2}\t{tension:.4}\t{marked}");
    }
    keep_tellings("pull", &song.name, &text);
}

/// The tension of a song's marked chords through the app's own formula, as
/// the app eases it, worked out every hundredth of a second: what it is at
/// each of the moments something was `told` at (in order), or nothing where
/// no major or minor chord is marked.
fn marked_tension(song: &Song, told: &[(f64, f32)]) -> Vec<Option<f32>> {
    let place = |t: f64| ((t * 100.0).round() as usize).max(1) - 1;
    let mut tension = Tension::default();
    let mut i = 0;
    let marked: Vec<Option<f32>> = (0..told.last().map_or(0, |m| place(m.0) + 1))
        .map(|n| {
            let t = (n + 1) as f64 * 0.01;
            while i + 1 < song.chords.len() && song.chords[i + 1].0 <= t {
                i += 1;
            }
            let here = song.chords.get(i).filter(|c| c.0 <= t && t < c.1).and_then(|c| c.2);
            let heard = here.zip(song.notes[i]).zip(standing(&song.keys, t));
            let Some(((chord, (notes, bass)), (key, _))) = heard else {
                tension.hear(pull::Felt::default(), 0.0, 0.0, 0.01);
                return None;
            };
            let (mut chords, mut keys, mut low) = ([0.0; 25], [0.0; 25], [0.0; 13]);
            (chords[chord.index()], keys[key.index()], low[bass as usize]) = (1.0, 1.0, 1.0);
            let felt = pull::tension_of(&Sounding {
                chords: &chords,
                keys: &keys,
                notes: &notes.map(|n| n as u8 as f32),
                bass: &low,
            });
            tension.hear(felt, 1.0, 1.0, 0.01);
            Some(tension.told)
        })
        .collect();
    told.iter().map(|m| marked[place(m.0)]).collect()
}

/// Pearson's correlation of pairs of numbers.
fn together(pairs: &[(f64, f64)]) -> f64 {
    let n = pairs.len().max(1) as f64;
    let (mx, my) = (
        pairs.iter().map(|p| p.0).sum::<f64>() / n,
        pairs.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
    for (x, y) in pairs {
        (xy, xx, yy) = (xy + (x - mx) * (y - my), xx + (x - mx).powi(2), yy + (y - my).powi(2));
    }
    xy / (xx * yy).sqrt().max(1e-12)
}

/// Where each number stands among all of them in order, from 1; equal ones
/// share the middle of their places.
fn ranks(v: &[f64]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..v.len()).collect();
    order.sort_by(|&a, &b| v[a].total_cmp(&v[b]));
    let mut out = vec![0.0; v.len()];
    let mut i = 0;
    while i < order.len() {
        let same = order[i..].iter().take_while(|&&k| v[k] == v[order[i]]).count();
        for &k in &order[i..i + same] {
            out[k] = i as f64 + (same + 1) as f64 / 2.0;
        }
        i += same;
    }
    out
}

/// How often one of those that are so is given more than one that is not
/// (half for as much): the area under the ROC curve.
fn told_apart(given: &[(f64, bool)]) -> f64 {
    let ranks = ranks(&given.iter().map(|g| g.0).collect::<Vec<_>>());
    let so = given.iter().filter(|g| g.1).count() as f64;
    let not = given.len() as f64 - so;
    let sum: f64 = ranks.iter().zip(given).filter(|(_, g)| g.1).map(|(r, _)| r).sum();
    (sum - so * (so + 1.0) / 2.0) / (so * not).max(1.0)
}

/// Matches each of `told` with the first of `marked` within `NEAR` of it
/// that no other has taken, both in order: pairs of their places.
fn pairs(told: &[f64], marked: &[f64]) -> Vec<(usize, usize)> {
    let mut taken = vec![false; told.len()];
    let mut out = Vec::new();
    for (m, &at) in marked.iter().enumerate() {
        if let Some(i) = (0..told.len()).find(|&i| !taken[i] && (told[i] - at).abs() <= NEAR) {
            taken[i] = true;
            out.push((i, m));
        }
    }
    out
}

/// The lines for the harmony's pull (B3 to B7), each against the marked
/// chords, keys and beats.
fn pulled_lines(songs: &[Song], pulled: &[&Pulled], minutes: f64) {
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let row = |name: &str, value: f64| scores::row("real_pull", "rwc-p", name, value);
    let marks: Vec<Vec<(f64, Chord)>> = songs.iter().map(|s| settled_marks(&s.chords, &s.beats)).collect();

    // B3: the tension against the formula on the marks; and falling where
    // the dominant goes home.
    let mut alike = Vec::new();
    let mut falls = Vec::new();
    let mut jolts = Vec::new();
    for ((song, told), marks) in songs.iter().zip(pulled).zip(&marks) {
        let truth = marked_tension(song, &told.tension);
        let both: Vec<(f64, f64)> = told
            .tension
            .iter()
            .zip(&truth)
            .filter_map(|(a, b)| Some((a.1 as f64, (*b)? as f64)))
            .collect();
        alike.push(together(&both));
        let over = |from: f64, to: f64| {
            let place = |t: f64| {
                let t = (t * 100.0).round() / 100.0 + 0.005;
                told.tension.partition_point(|m| m.0 < t)
            };
            let span = &told.tension[place(from)..place(to)];
            span.iter().map(|x| x.1 as f64).sum::<f64>() / span.len().max(1) as f64
        };
        let drops: Vec<f64> = homes(marks, &song.keys)
            .iter()
            .filter(|h| h.1 == 1.0)
            .map(|&(at, _)| {
                let beat = song.beats.period(at);
                over(at - beat, at) - over(at, at + beat)
            })
            .collect();
        if !drops.is_empty() {
            falls.push(mean(&drops));
        }
        // (How much it changes in a hundredth of a second of what the
        // analyzer heard: a microphone's sound comes in uneven steps.)
        let moves = told.tension.windows(2).zip(told.clock.windows(2));
        jolts.extend(
            moves
                .filter(|(_, c)| c[1] - c[0] > 1e-6)
                .map(|(w, c)| (w[1].1 - w[0].1).abs() as f64 * 0.01 / (c[1] - c[0])),
        );
    }
    // (The songs drawn again and again, always the same way.)
    let mut random = crate::audio::band::Rng(0x2545_f491);
    let mut drawn: Vec<f64> = (0..10_000)
        .map(|_| {
            let draw: Vec<f64> = falls
                .iter()
                .map(|_| falls[random.next() as usize % falls.len()])
                .collect();
            mean(&draw)
        })
        .collect();
    drawn.sort_by(f64::total_cmp);
    let (low, high) = (drawn[drawn.len() / 40], drawn[drawn.len() - 1 - drawn.len() / 40]);
    jolts.sort_by(f64::total_cmp);
    let jolt = jolts[jolts.len() * 95 / 100];
    let mut in_order = alike.clone();
    in_order.sort_by(f64::total_cmp);
    println!(
        "B3, the tension against the formula on the chords as marked: r {:.3} a song (middle {:.3}, least {:.3}); where the dominant goes home, {:.3} higher in the beat before than after (95% of draws {low:.3} to {high:.3}, {} songs); 95 in 100 hundredths of a second change it by {jolt:.4} or less",
        mean(&alike),
        in_order[in_order.len() / 2],
        in_order[0],
        mean(&falls),
        falls.len()
    );
    row("tension r", mean(&alike));
    row("tension falls home", mean(&falls));
    row("tension falls home, low", low);
    row("tension jolt", jolt);

    // B4: coming home.
    let (mut told_homes, mut marked_homes, mut found, mut by_kind) = (0, 0, 0, [[0usize; 2]; 2]);
    let mut late = Vec::new();
    for ((song, told), marks) in songs.iter().zip(pulled).zip(&marks) {
        let homes = homes(marks, &song.keys);
        let mut order = told.homes.clone();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        let at: Vec<f64> = order.iter().map(|h| h.0).collect();
        let matched = pairs(&at, &homes.iter().map(|h| h.0).collect::<Vec<_>>());
        (told_homes, marked_homes) = (told_homes + at.len(), marked_homes + homes.len());
        found += matched.len();
        for &(_, weight) in &homes {
            by_kind[(weight < 1.0) as usize][0] += 1;
        }
        for (i, m) in matched {
            by_kind[(homes[m].1 < 1.0) as usize][1] += 1;
            late.push(order[i].1 - homes[m].0);
        }
    }
    let (f, found_share, right_share) = f_found_right(found, told_homes, marked_homes);
    let false_homes = (told_homes - found) as f64 / minutes;
    let (late, late90) = median_and_90th(&mut late);
    println!(
        "B4, coming home: F {f:.1}% (found {found_share:.1}%, right {right_share:.1}%); {false_homes:.2} false a minute ({:.2} told, {:.2} marked); from the dominant {:.1}% found, the gentler ways {:.1}%; told a median {late:.2} s after (90th percentile {late90:.2} s)",
        told_homes as f64 / minutes,
        marked_homes as f64 / minutes,
        100.0 * by_kind[0][1] as f64 / by_kind[0][0].max(1) as f64,
        100.0 * by_kind[1][1] as f64 / by_kind[1][0].max(1) as f64
    );
    row("home F", f);
    row("false homes a minute", false_homes);

    // B5: how unexpected a change was, against the same model on the marks.
    let mut surprise = Vec::new();
    for ((song, told), marks) in songs.iter().zip(pulled).zip(&marks) {
        let mut followed = Followed::new();
        let mut heard = Vec::new();
        let expected: Vec<(f64, bool)> = (0..marks.len())
            .map(|i| {
                let (at, chord) = marks[i];
                let fresh = !heard.contains(&chord);
                heard.push(chord);
                let key = standing(&song.keys, at).map_or(Chord::default(), |k| k.0);
                let unexpected = if i == 0 {
                    0.0
                } else {
                    followed.follow(marks[i - 1].1, chord, &pull::one_key(key))
                };
                (unexpected as f64, fresh)
            })
            .collect();
        told_lines(song, told, marks, &expected);
        let at: Vec<f64> = told.settled.iter().map(|s| s.0).collect();
        for (i, m) in pairs(&at, &marks.iter().map(|m| m.0).collect::<Vec<_>>()) {
            if m > 0 {
                surprise.push((told.settled[i].1 as f64, expected[m].0, expected[m].1));
            }
        }
    }
    let (told_ranks, marked_ranks) = (
        ranks(&surprise.iter().map(|s| s.0).collect::<Vec<_>>()),
        ranks(&surprise.iter().map(|s| s.1).collect::<Vec<_>>()),
    );
    let order = together(&told_ranks.into_iter().zip(marked_ranks).collect::<Vec<_>>());
    let fresh = told_apart(&surprise.iter().map(|s| (s.0, s.2)).collect::<Vec<_>>());
    println!(
        "B5, how unexpected a change is, over {} changes matched: Spearman {order:.3} with the same on the marks; a chord new to the song told from one heard before: AUC {fresh:.3}",
        surprise.len()
    );
    row("surprise spearman", order);
    row("surprise new chord auc", fresh);

    // B6: the change of chord foreseen on the coming beat.
    let mut foreseen: Vec<(f64, bool)> = Vec::new();
    for (song, told) in songs.iter().zip(pulled) {
        let changes = marked_changes(&song.chords);
        let end = song
            .chords
            .iter()
            .filter(|c| c.2.is_some())
            .map(|c| c.1)
            .fold(0.0, f64::max);
        for w in told.beats.windows(2) {
            let (next, beat) = (w[1].0, w[1].0 - w[0].0);
            if w[0].1.is_nan() || next < changes.first().copied().unwrap_or(f64::MAX) || next > end {
                continue;
            }
            let from = changes.partition_point(|&c| c < next - 0.6 * beat);
            let comes = changes.get(from).is_some_and(|&c| c <= next + 0.25 * beat);
            foreseen.push((w[0].1 as f64, comes));
        }
    }
    let rate = foreseen.iter().filter(|f| f.1).count() as f64 / foreseen.len().max(1) as f64;
    let wrong = |guess: &dyn Fn(f64) -> f64| {
        mean(
            &foreseen
                .iter()
                .map(|&(p, comes)| (guess(p) - comes as u8 as f64).powi(2))
                .collect::<Vec<_>>(),
        )
    };
    let (apart, skill) = (told_apart(&foreseen), 1.0 - wrong(&|p| p) / wrong(&|_| rate).max(1e-12));
    println!(
        "B6, a change foreseen on the coming beat, over {} beats ({:.1}% with one): AUC {apart:.3}, Brier skill {skill:.3}",
        foreseen.len(),
        100.0 * rate
    );
    row("forecast auc", apart);
    row("forecast brier skill", skill);

    // B7: changes of chord a bar, over the last eight.
    let (mut off, mut means) = (Vec::new(), Vec::new());
    for ((song, told), marks) in songs.iter().zip(pulled).zip(&marks) {
        let mut both = Vec::new();
        for (i, &(at, _, per_bar, eight)) in told.beats.iter().enumerate() {
            let Some(from) = i.checked_sub(eight).map(|k| told.beats[k].0) else {
                continue;
            };
            let beat = (at - from) / eight as f64;
            let bars = song.beats.bars(from - 0.5 * beat, at - 0.5 * beat);
            if bars == 0 || per_bar.is_nan() {
                continue;
            }
            let (from, to) = (from - 0.6 * beat, at - 0.6 * beat);
            let changes = marks.iter().filter(|m| m.0 >= from && m.0 < to).count();
            both.push((per_bar as f64, changes as f64 / bars as f64));
        }
        if !both.is_empty() {
            off.push(mean(&both.iter().map(|b| (b.0 - b.1).abs()).collect::<Vec<_>>()));
            means.push((
                mean(&both.iter().map(|b| b.0).collect::<Vec<_>>()),
                mean(&both.iter().map(|b| b.1).collect::<Vec<_>>()),
            ));
        }
    }
    println!(
        "B7, changes of chord a bar over eight bars: off by {:.2} a song (told {:.2}, marked {:.2}); r over {} songs {:.3}",
        mean(&off),
        mean(&means.iter().map(|m| m.0).collect::<Vec<_>>()),
        mean(&means.iter().map(|m| m.1).collect::<Vec<_>>()),
        means.len(),
        together(&means)
    );
    row("changes a bar, off by", mean(&off));
    row("changes a bar, r over songs", together(&means));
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
        keep_tellings(set, name, &format!("{}E\t{seconds:.4}\n", self.text));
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
    scores::row("real_keys", "rwc-p", "songs", heard.len() as f64);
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
    scores::row("real_keys", "aam", "songs", heard.len() as f64);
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
        if let Which::Shown = which {
            let streams = format!("{name}: streams");
            scores::row("keys_across_songs", "rwc-p", &streams, of.len() as f64);
        }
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

#[test]
fn marked_chords_settle_and_come_home() {
    let chord = |root, minor| Some(Chord { root, minor });
    // Two beats a second; C, G, a passing F between G and G, none, and C.
    let beats = Beats((0..40).map(|i| (0.5 * i as f64, i % 4 + 1)).collect());
    let marked = [
        (0.0, 2.0, chord(0, false)),
        (2.0, 3.0, chord(7, false)),
        (3.0, 3.3, chord(5, false)),
        (3.3, 4.0, chord(7, false)),
        (4.0, 6.0, None),
        (6.0, 8.0, chord(0, false)),
        (8.0, 8.5, chord(9, true)),
    ];
    let settled = settled_marks(&marked, &beats);
    let at: Vec<f64> = settled.iter().map(|s| s.0).collect();
    assert_eq!(at, vec![0.0, 2.0, 6.0, 8.0]);
    let key = Chord { root: 0, minor: false };
    let home = homes(&settled, &[(0.0, f64::INFINITY, key)]);
    assert_eq!(home, vec![(6.0, 1.0)]);
    // Four bars begin in eight seconds, and a beat lasts half a second,
    // also after the last.
    assert_eq!(beats.bars(0.0, 8.0), 4);
    assert!((beats.period(7.1) - 0.5).abs() < 1e-9 && (beats.period(90.0) - 0.5).abs() < 1e-9);
}

#[test]
fn numbers_are_set_in_order_and_told_apart() {
    assert_eq!(ranks(&[3.0, 1.0, 3.0, 2.0]), vec![3.5, 1.0, 3.5, 2.0]);
    assert!((together(&[(1.0, 2.0), (2.0, 4.0), (3.0, 6.0)]) - 1.0).abs() < 1e-9);
    // Of the two that are so, one above both others, one level with one.
    let given = [(0.9, true), (0.5, true), (0.5, false), (0.1, false)];
    assert!((told_apart(&given) - 3.5 / 4.0).abs() < 1e-9);
    assert_eq!(pairs(&[1.0, 1.2, 5.0], &[1.1, 1.3, 9.0]), vec![(0, 0), (1, 1)]);
}

/// The pull is the same however often the picture is drawn: the band's pop
/// song, its first half minute, comes home as often (give or take once) and
/// is as tense at 60, 144 and 240 frames a second.
#[test]
fn the_pull_is_the_same_at_any_frame_rate() {
    let mut track = band::song("pop");
    track.audio.truncate(2 * 32 * RATE as usize);
    let heard = std::thread::scope(|scope| {
        let track = &track;
        let runs = [60.0, 144.0, 240.0].map(|fps| {
            scope.spawn(move || {
                let (mut homes, mut tension) = (0, 0.0);
                judge::play(track, fps, false, |_, a| {
                    homes = a.pull.homes;
                    tension += a.pull.tension / (32.0 * fps);
                });
                (homes as i32, tension)
            })
        });
        runs.map(|run| run.join().expect("the song heard"))
    });
    let (homes, tension) = heard[0];
    assert!(homes > 0 && tension > 0.05, "{heard:?}");
    for (h, t) in &heard[1..] {
        assert!((h - homes).abs() <= 1 && (t - tension).abs() <= 0.02, "{heard:?}");
    }
}
