//! How the analyzer fares with music as it really reaches it: streams of
//! songs as people live with them, talk, rooms and late sound cards
//! (capture.rs makes all of it). The measures of single songs hear through
//! a condition by `BUTTERCANDY_CAPTURE` alone; here are those that need
//! more than that:
//!
//!   BUTTERCANDY_CAPTURE=life@living cargo test --release --locked \
//!     audio::trials::capture::capture_life -- --exact --ignored --nocapture
//!
//! - `capture_life`, through `life` (system audio) or `life@<condition>`
//!   (a microphone): whether another song is told where one begins, and
//!   none where none does; how well the beat is kept after whatever came
//!   between; what is heard in talk and in silence; and how well the beat
//!   and the bars are kept after each song told, right or wrong (tells.rs).
//!   `BUTTERCANDY_ORDERS=7` hears whole songs as they are lived with and no
//!   other set, the songs in so many orders: for more songs told to go by.
//! - `capture_state`: whether music is heard as music, talk as talk, and a
//!   pause as nothing but the room, and how soon. Through a life, or for
//!   single songs through any other condition (or none).
//! - `capture_floor`, through a microphone: the room in a pause.
//! - `capture_gaps`: whether a song is told after a gap, and how soon its
//!   beat is had, by how long the gap lasts.
//! - `capture_heard`: the beat, the bars and the pauses in what a real
//!   microphone heard, where there is a recording of it to measure with and
//!   not for the repository to hold (`BUTTERCANDY_HEARD=<folder>`: `whole.wav`,
//!   all of it; `songs.tsv`, which of RWC's songs begins when in it and for
//!   how long it plays, in seconds; and `cut/<way>/<song>.wav`, each song by
//!   itself as it was `heard`, as it was played, `clean`, and through our
//!   conditions by their names).
//! - `capture_late`: how late the beat and the hits are shown against what
//!   the listener hears, for a sound card's delays.
//! - `real_singing`: whether singing is told where people sing.
//! - `write_captured`: what a condition makes of music, as a sound file.
//!
//! The music is real.rs's (the RWC Music Database's popular songs with the
//! AIST Annotation, the Ballroom set), songs of the Free Music Archive that
//! taught nothing, and people talking (`capture::real_talk`), where they
//! are on this machine: nothing is taught on any of it. Each set of streams
//! is named for whose voices talk in it: voices made in code, singers
//! saying their words, or interviews. `BUTTERCANDY_HELD` hears the other
//! half of each, as in real.rs, and the held voices.
//!
//! `BUTTERCANDY_SPEECH=<folder>` hears other recordings of talk between the
//! songs, and nothing else: what there is of it on one machine, and not for
//! the repository to list. Half of each recording is the held half's.
//!
//! `BUTTERCANDY_ROOM=1` has a pause through a microphone heard as one
//! (hearing.rs), which the app does not do for now.

use std::collections::HashSet;
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex};

use super::{Analysis, RATE, band, each, player, real, tells};
use crate::audio::analysis::PACE;
use crate::audio::band::{Rng, Truth};
use crate::audio::capture::{self, Captured, Change, Condition, Join, Kind, Life, Lived, Span, Stream, Suppress, Who};
use crate::audio::changes::{self, EARLY, WITHIN, early, frames, seconds};
use crate::audio::judge::{self, f_measure};
use crate::audio::{Source, ring::Tap, scores, teach};

/// The frames of the picture a second these hear at, but for
/// `capture_late`.
const FPS: f32 = 60.0;

// ---- what is heard ----------------------------------------------------------------------

/// What the analyzer says it hears.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Said {
    Music,
    Talk,
    /// Nothing but the room, or nothing at all.
    Nothing,
}

/// What `a` says it hears. (While it does not tell talk and the room from
/// music, what it does stands in for it: it hears nothing where it idles,
/// and music in everything else.)
fn said(a: &Analysis) -> Said {
    let [music, talk, room, _] = a.sense.hear;
    if music.max(talk).max(room) > 0.0 {
        if talk >= music.max(room) {
            Said::Talk
        } else if room >= music {
            Said::Nothing
        } else {
            Said::Music
        }
    } else if a.idle >= 0.5 {
        Said::Nothing
    } else {
        Said::Music
    }
}

/// What came of hearing something, all in seconds into it.
#[derive(Default)]
struct Seen {
    /// When a song was told.
    tells: Vec<f64>,
    /// When the count shown passed a whole number.
    beats: Vec<f64>,
    /// When each voice was told to have been hit (kick, snare, hat, note).
    hits: [Vec<f64>; 4],
    /// After each frame of the picture: how far into the sound it had been
    /// heard, what was said of it, and how sure that somebody sings.
    frames: Vec<(f64, Said, f32)>,
    /// And the count shown.
    counted: Vec<judge::Frame>,
}

/// Hears `audio` (stereo, at `RATE`) through `c` as the app would.
fn see(c: &Condition, audio: Vec<f32>, seed: u64) -> Seen {
    let heard = c.apply(&audio, RATE, seed);
    // (A stream takes hundreds of megabytes.)
    drop(audio);
    see_heard(c, &heard)
}

/// The same of what `c` has made of it already.
fn see_heard(c: &Condition, heard: &Captured) -> Seen {
    let mut a = Analysis::new().mindful();
    a.heard_by(c.source());
    // (As reactive as the app is set to begin with.)
    a.reactivity = 0.5;
    let mut seen = Seen::default();
    let (mut songs, mut count, mut before) = (a.form.songs, a.grid.beats(), 0.0);
    let mut counts = [0.0f32; 4];
    capture::feed(heard, &mut a, FPS, |a, t| {
        if a.form.songs > songs {
            songs = a.form.songs;
            seen.tells.push(t);
        }
        let now = a.grid.beats();
        if now.floor() > count.floor() {
            let f = (now.floor() - count) / (now - count).max(1e-9);
            seen.beats.push(before + (t - before) * f);
        }
        (count, before) = (now, t);
        for (v, (when, _)) in new_hits(a, &mut counts) {
            seen.hits[v].push(t - when);
        }
        seen.counted.push(changes::frame(t, a));
        a.follow(None);
        seen.frames.push((t, said(a), a.singing));
    });
    seen
}

/// The hits told since the last frame, given how many had been told of
/// each voice: of which voice, how long ago it says they sounded, and
/// which of its hits it was.
fn new_hits(a: &Analysis, counts: &mut [f32; 4]) -> Vec<(usize, (f64, usize))> {
    let mut found = Vec::new();
    for (v, onset) in [&a.onsets[0], &a.onsets[1], &a.onsets[2], &a.note]
        .into_iter()
        .enumerate()
    {
        let new = ((onset.count - counts[v]) as usize).min(4);
        counts[v] = onset.count;
        found.extend((0..new).rev().map(|k| (v, (onset.ages[k] as f64, k))));
    }
    found
}

/// The condition `BUTTERCANDY_CAPTURE` names, or none of it.
fn condition() -> Condition {
    capture::from_env().unwrap_or_else(capture::clean)
}

fn wanted() -> String {
    std::env::var("BUTTERCANDY_CAPTURE").unwrap_or_default().trim().into()
}

fn held() -> bool {
    std::env::var_os("BUTTERCANDY_HELD").is_some()
}

/// Whose code-made voices talk, and which people.
fn who() -> Who {
    if held() { Who::Held } else { Who::Chosen }
}

/// A piece of music: its name, where it is, and its marked beats.
type Piece = (String, PathBuf, Vec<f64>);

fn read(piece: &Piece) -> Vec<f32> {
    player::decode(&piece.1, RATE).unwrap_or_else(|e| panic!("{}: {e}", piece.0))
}

/// The value `share` of the way up `values` (the middle one at 0.5); none
/// if there are none.
fn at(values: &[f64], share: f64) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted
        .get(((sorted.len().max(1) - 1) as f64 * share).round() as usize)
        .copied()
}

fn percent(part: usize, whole: usize) -> Option<f64> {
    (whole > 0).then(|| 100.0 * part as f64 / whole as f64)
}

/// A number as a table shows it, and nothing where there is none.
fn shown(value: Option<f64>, digits: usize, unit: &str) -> String {
    match value {
        None => "-".into(),
        Some(v) if v.is_infinite() => "never".into(),
        Some(v) => format!("{v:.digits$}{unit}"),
    }
}

/// Keeps a score, if there is one (`scores::row`).
fn keep(test: &str, set: &str, name: &str, value: Option<f64>) {
    if let Some(v) = value.filter(|v| v.is_finite()) {
        scores::row(test, set, name, v);
    }
}

// ---- streams --------------------------------------------------------------------------------

/// A set of streams: what it is called, the music laid into it, how it is
/// lived, how many pieces to a stream, and how many times over the music
/// is heard, each time in another order (or only so many pieces of it).
struct Streams<'a> {
    name: &'static str,
    music: &'static str,
    life: Life<'a>,
    to_a_stream: usize,
    times: usize,
    most: usize,
}

/// The set of whole songs as they are lived with.
const LIVED: &str = "rwc-p as lived, made voices";

/// The sets heard, each named for whose voices talk in it: whole songs as
/// they are lived with; the same songs, and half-minutes, with far more
/// happening, so that each thing that can happen does often enough to
/// count; and half-minutes between real people talking (if there are any).
/// Where talk is given (`BUTTERCANDY_SPEECH`), only those between it.
fn sets(people: &[People]) -> Vec<Streams<'_>> {
    let who = who();
    let often = Life { who, ..Life::OFTEN };
    let mut sets = vec![
        Streams {
            name: LIVED,
            music: "rwc-p",
            life: Life { who, ..Life::LIVED },
            to_a_stream: 3,
            times: 3,
            most: usize::MAX,
        },
        Streams {
            name: "rwc-p often, made voices",
            music: "rwc-p",
            life: often,
            to_a_stream: 3,
            times: 1,
            most: usize::MAX,
        },
        Streams {
            name: "ballroom often, made voices",
            music: "ballroom",
            life: often,
            to_a_stream: 16,
            times: 1,
            most: usize::MAX,
        },
    ];
    if people.iter().any(|(name, ..)| *name == GIVEN) {
        sets.clear();
    }
    for (name, most, said) in people.iter().filter(|(_, _, said)| !said.is_empty()) {
        sets.push(Streams {
            name,
            music: "ballroom",
            life: Life {
                ways: [0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                people: said,
                ..often
            },
            to_a_stream: 16,
            times: 1,
            most: *most,
        });
    }
    if let Some(times) = std::env::var("BUTTERCANDY_ORDERS").ok().and_then(|n| n.parse().ok()) {
        sets.truncate(1);
        sets[0].times = times;
    }
    sets
}

/// Real people talking: what the set of streams is called that they talk
/// in, between how many half-minutes of music, and what each of their
/// recordings holds.
type People = (&'static str, usize, Vec<Vec<f32>>);

/// The set that hears the talk `BUTTERCANDY_SPEECH` names.
const GIVEN: &str = "ballroom, given talk";

/// The recordings of real people talking that are on this machine: singers
/// saying their words, and interviews; or the talk that is given.
fn people() -> Vec<People> {
    let of = |name, most, takes: Vec<capture::Take>| {
        let said = each(&takes, capture::said_in);
        if said.is_empty() {
            println!("{name}: not there (looked in {})", capture::teaching_sets().display());
        }
        for (take, said) in takes.iter().zip(&said) {
            println!("{}: {:.0} s of talk", take.name, said.len() as f64 / RATE as f64);
        }
        (name, most, said)
    };
    if let Some(takes) = capture::given_talk(who()) {
        return vec![of(GIVEN, 112, takes)];
    }
    let [singers, interviews] = capture::real_talk(who());
    vec![
        of("ballroom, singers talking", 48, singers),
        of("ballroom, interviews", 112, interviews),
    ]
}

/// The streams of a set laid from `n` pieces: the seed of each, and which
/// pieces it holds, in order. Every piece is heard as often as any other.
fn orders(set: &Streams, n: usize) -> Vec<(u64, Vec<usize>)> {
    let mut rng = Rng(0x5eed_0000 ^ n as u32 ^ ((held() as u32) << 16));
    let mut all = Vec::new();
    for _ in 0..set.times {
        let mut order: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            order.swap(i, rng.below(i + 1));
        }
        order.truncate(set.most);
        all.extend(order.chunks(set.to_a_stream).map(<[usize]>::to_vec));
    }
    // (Every other seed is heard at 44.1 kHz.)
    let first = if held() { 1_000_000 } else { 0 };
    all.into_iter()
        .enumerate()
        .map(|(i, order)| (first + i as u64, order))
        .collect()
}

/// How many streams are made at once, however many are heard: one takes
/// some two gigabytes while it is made, and a fifth of that from then on.
const MADE_AT_ONCE: usize = 3;

/// Lets in only so many at a time: how many more just now.
struct Gate(Mutex<usize>, Condvar);

/// One that was let in, until it is dropped.
struct LetIn<'a>(&'a Gate);

impl Gate {
    fn enter(&self) -> LetIn<'_> {
        let more = self.0.lock().unwrap();
        *self.1.wait_while(more, |more| *more == 0).unwrap() -= 1;
        LetIn(self)
    }
}

impl Drop for LetIn<'_> {
    fn drop(&mut self) {
        *self.0.0.lock().unwrap() += 1;
        self.0.1.notify_one();
    }
}

/// Lays and hears every stream of a set through the life
/// `BUTTERCANDY_CAPTURE` names, and what `work` makes of each.
fn live<R: Send>(set: &Streams, pieces: &[Piece], work: impl Fn(&Lived, &Seen) -> R + Sync) -> Vec<R> {
    let name = wanted();
    let making = Gate(Mutex::new(MADE_AT_ONCE), Condvar::new());
    each(&orders(set, pieces.len()), |(seed, order)| {
        let c = capture::lived_through(&name, *seed)
            .unwrap_or_else(|| panic!("BUTTERCANDY_CAPTURE={name}: streams are heard through life or life@living"));
        let one = making.enter();
        let mut lived = capture::life(order, |i| Some(read(&pieces[i])), &set.life, *seed);
        if c.mic.is_some() {
            lived.in_a_room();
        }
        let heard = c.apply(&std::mem::take(&mut lived.audio), RATE, *seed);
        drop(one);
        let seen = see_heard(&c, &heard);
        work(&lived, &seen)
    })
}

fn end(lived: &Lived) -> f64 {
    lived.spans.last().map_or(0.0, |s| s.to)
}

fn is_quiet(kind: Kind) -> bool {
    matches!(kind, Kind::Silence | Kind::Room)
}

// ---- songs told ---------------------------------------------------------------------------------

/// The ways one song gives way to another, as they are told apart here,
/// and how often each comes as it is lived (`Life::LIVED`).
const WAYS: [(&str, f64); 7] = [
    ("straight on", 45.0),
    ("after a gap", 25.0),
    ("in a crossfade", 15.0),
    ("after talk", 5.0),
    ("under talk", 5.0),
    ("after an ad", 5.0),
    ("after a long silence", 0.0),
];

fn way(c: &Change, spans: &[Span]) -> usize {
    match c.how {
        Join::Crossfade(_) => 2,
        Join::TalkBetween(_) => 3,
        Join::TalkOver(_) => 4,
        Join::Ad(_) => 5,
        _ => {
            let before = spans.iter().find(|s| is_quiet(s.kind) && s.to == c.from);
            match before.map_or(0.0, |s| s.to - s.from) {
                long if long >= 10.0 => 6,
                long if long > 0.251 => 1,
                _ => 0,
            }
        }
    }
}

/// What may be taken for another song and is none.
const CAUSES: [&str; 9] = [
    "a chime in a silence",
    "a pause under 5 s",
    "a pause of 5-20 s",
    "a pause of 20 s or more",
    "talk",
    "an ad",
    "a mute",
    "a chime",
    "the volume moved",
];

/// What was told of songs in a stream, against what is there.
#[derive(Default)]
struct Told {
    /// For each change of song, which way it came (`WAYS`) and how long
    /// after it a song was told, if one was.
    changes: Vec<(usize, Option<f64>)>,
    /// For each thing that is no change of song, which it is (`CAUSES`) and
    /// how many songs were told at it.
    events: Vec<(usize, usize)>,
    /// How many were told where nothing happens.
    elsewhere: usize,
    hours: f64,
}

/// Holds the songs told (`tells`) against the stream's. Another song is
/// told if one is from a second before it sounds to ten after it has taken
/// over (the middle of a crossfade, the end of the talk over it), as
/// `song_changes` counts. The rest are laid to what happens where they
/// fall: in a pause or a mute and up to ten seconds after it; in talk; in
/// an ad from ten seconds in (at its beginning, a tell is neither right nor
/// wrong); within five seconds of a notification or a move of the volume.
/// The first song of all begins with the stream, and telling it is no
/// mistake.
fn told(lived: &Lived, tells: &[f64]) -> Told {
    let mut out = Told {
        changes: lived.changes.iter().map(|c| (way(c, &lived.spans), None)).collect(),
        hours: end(lived) / 3600.0,
        ..Told::default()
    };
    let mut events: Vec<(usize, f64, f64)> = Vec::new();
    let quiet = |t: f64| lived.spans.iter().find(|s| is_quiet(s.kind) && s.from <= t && t < s.to);
    for o in lived.over.iter().filter(|o| o.kind == Kind::Ding) {
        events.extend(quiet(o.from).map(|s| (0, o.from, s.to)));
    }
    for p in &lived.pauses {
        let long = p.until - p.at;
        let which = if long < 5.0 {
            1
        } else if long < 20.0 {
            2
        } else {
            3
        };
        events.push((which, p.at, p.until + WITHIN));
    }
    for s in &lived.spans {
        match s.kind {
            Kind::Talk => events.push((4, s.from, s.to)),
            Kind::Ad => events.push((5, s.from + WITHIN, s.to)),
            Kind::Muted => events.push((6, s.from, s.to + WITHIN)),
            _ => {}
        }
    }
    for o in &lived.over {
        match o.kind {
            Kind::Ding if quiet(o.from).is_none() => events.push((7, o.from, o.from + 5.0)),
            Kind::Volume { .. } => events.push((8, o.from, o.to + 5.0)),
            _ => {}
        }
    }
    let mut at_event = vec![0; events.len()];
    let mut begun = false;
    for &t in tells {
        if let Some(i) = another_begins(lived, t) {
            out.changes[i].1 = out.changes[i].1.or(Some(t - lived.changes[i].at));
        } else if !begun && t < WITHIN {
            begun = true;
        } else if an_ad_begins(lived, t) {
        } else if let Some(i) = events.iter().position(|&(_, from, to)| t >= from && t < to) {
            at_event[i] += 1;
        } else {
            out.elsewhere += 1;
        }
    }
    out.events = events.iter().map(|e| e.0).zip(at_event).collect();
    out
}

/// The change of song that one told at `t` is told at, if it is.
fn another_begins(lived: &Lived, t: f64) -> Option<usize> {
    lived.changes.iter().position(|c| {
        let over = if matches!(c.how, Join::TalkOver(_)) {
            c.clear
        } else {
            c.at
        };
        t >= c.from - EARLY && t < over + WITHIN
    })
}

fn an_ad_begins(lived: &Lived, t: f64) -> bool {
    lived
        .spans
        .iter()
        .any(|s| s.kind == Kind::Ad && t >= s.from - EARLY && t < s.from + WITHIN)
}

/// Each song told, with whether one begins there: none for a stream's first
/// song and where an ad begins, which are neither right nor wrong (`told`).
fn right_or_wrong(lived: &Lived, tells: &[f64]) -> Vec<(f64, Option<bool>)> {
    let mut begun = false;
    let mut right = |t: f64| {
        if another_begins(lived, t).is_some() {
            return Some(true);
        }
        if !begun && t < WITHIN {
            begun = true;
            return None;
        }
        (!an_ad_begins(lived, t)).then_some(false)
    };
    tells.iter().map(|&t| (t, right(t))).collect()
}

// ---- the beat after what came between --------------------------------------------------------------

/// What the music may have been taken up after.
const AFTER: [&str; 11] = [
    "straight on",
    "after a gap",
    "in a crossfade",
    "after talk",
    "under talk",
    "after an ad",
    "after a long silence",
    "a pause under 20 s",
    "a pause of 20 s or more",
    "as the first song",
    "half a minute in",
];

/// How well the beats counted follow the marked ones in the first ten
/// seconds after whatever came before (the F-measure, as `song_changes` has
/// it), wherever ten seconds of the same song follow it: each with what
/// that was (`AFTER`). And half a minute into a song, where nothing has
/// happened since.
fn kept_up(lived: &Lived, beats: &[f64], marks: impl Fn(usize) -> Vec<f64>) -> Vec<(usize, f64)> {
    let mut out = Vec::new();
    for (i, p) in lived.placed.iter().enumerate() {
        let until = p.at + p.long;
        let change = lived.changes.iter().find(|c| c.from == p.at);
        let pause = lived.pauses.iter().find(|q| q.until == p.at);
        let (after, from) = match (change, pause) {
            (Some(c), _) => {
                let which = way(c, &lived.spans);
                (Some(which), if which == 4 { c.clear } else { c.at })
            }
            (_, Some(q)) => (Some(if q.until - q.at < 20.0 { 7 } else { 8 }), p.at),
            _ => ((i == 0).then_some(9), p.at),
        };
        let of = [
            after.map(|which| (which, from)),
            (p.long >= 45.0).then_some((10, p.at + 30.0)),
        ];
        for (which, from) in of.into_iter().flatten() {
            let marked = lived.marks(p.song, &marks(p.song));
            if from + WITHIN <= until && marked.iter().any(|&m| m >= from && m < from + WITHIN) {
                out.push((which, early(&marked, beats, from)));
            }
        }
    }
    out
}

// ---- what is heard where there is no music -------------------------------------------------------------

/// What was heard where there is no music: how long that was, and the hits
/// told there.
#[derive(Clone, Copy, Default)]
struct Besides {
    seconds: f64,
    hits: [usize; 4],
}

/// How long after the music ends it may still ring, seconds.
const RINGS: f64 = 1.5;

/// The hits told in talk, and in silence (or the room's noise), from a
/// moment after the music has ended.
fn besides(lived: &Lived, hits: &[Vec<f64>; 4]) -> [Besides; 2] {
    let mut out = [Besides::default(); 2];
    for s in &lived.spans {
        let which = match s.kind {
            Kind::Talk => 0,
            kind if is_quiet(kind) => 1,
            _ => continue,
        };
        // (Nor is a notification sound nothing.)
        let mut parts = vec![(s.from + RINGS, s.to)];
        for d in lived.over.iter().filter(|o| o.kind == Kind::Ding) {
            parts = parts
                .iter()
                .flat_map(|&(a, b)| [(a, b.min(d.from)), (a.max(d.to + RINGS), b)])
                .filter(|(a, b)| b > a)
                .collect();
        }
        for (a, b) in parts {
            out[which].seconds += b - a;
            for (count, voice) in out[which].hits.iter_mut().zip(hits) {
                *count += voice.iter().filter(|&&t| t >= a && t < b).count();
            }
        }
    }
    out
}

/// Of the frames at which somebody talks (from two seconds in), how many
/// there are, and at how many singing is told (more sure than not).
fn sung_in_talk(lived: &Lived, frames: &[(f64, Said, f32)]) -> (usize, usize) {
    let mut out = (0, 0);
    for s in lived.spans.iter().filter(|s| s.kind == Kind::Talk) {
        for (_, _, singing) in within(frames, s.from + 2.0, s.to) {
            out.0 += 1;
            out.1 += (*singing > 0.5) as usize;
        }
    }
    out
}

fn within(frames: &[(f64, Said, f32)], from: f64, to: f64) -> &[(f64, Said, f32)] {
    let a = frames.partition_point(|f| f.0 < from);
    let b = frames.partition_point(|f| f.0 < to);
    &frames[a..b.max(a)]
}

// ---- the measures ------------------------------------------------------------------------------------------

/// How the analyzer fares with songs as people live with them (see the top
/// of this file).
#[test]
#[ignore = "needs the recordings; prints a table"]
fn capture_life() {
    let people = people();
    for set in sets(&people) {
        let pieces = changes::set(set.music, held() as usize);
        if pieces.is_empty() {
            println!("{}: not there (looked in {})", set.music, real::root().display());
            continue;
        }
        let marked = changes::pieces(set.music, held() as usize);
        let (results, kept): (Vec<_>, Vec<_>) = live(&set, &pieces, |lived, seen| {
            let marks = tells::Marks::of(lived, &marked);
            let right = right_or_wrong(lived, &seen.tells);
            (
                (
                    told(lived, &seen.tells),
                    kept_up(lived, &seen.beats, |song| pieces[song].2.clone()),
                    besides(lived, &seen.hits),
                    sung_in_talk(lived, &seen.frames),
                ),
                tells::kept(&marks, &right, &seen.beats, &seen.counted),
            )
        })
        .into_iter()
        .unzip();
        let (test, name) = ("capture_life", set.name);
        let hours: f64 = results.iter().map(|r| r.0.hours).sum();
        println!(
            "\n{name}: {} streams through {}, {:.0} minutes",
            results.len(),
            wanted(),
            60.0 * hours
        );
        scores::row(test, name, "minutes", 60.0 * hours);

        println!("  another song begins       |   of   told   after");
        let changes: Vec<(usize, Option<f64>)> = results.iter().flat_map(|r| r.0.changes.clone()).collect();
        let mut as_lived = (0.0, 0.0);
        for (w, &(way, share)) in WAYS.iter().enumerate() {
            let of: Vec<Option<f64>> = changes.iter().filter(|c| c.0 == w).map(|c| c.1).collect();
            let after: Vec<f64> = of.iter().flatten().copied().collect();
            let Some(told) = percent(after.len(), of.len()) else {
                continue;
            };
            as_lived = (as_lived.0 + share * told, as_lived.1 + share);
            println!(
                "    {way:23} | {:4}  {told:4.0}%  {:>6}",
                of.len(),
                shown(at(&after, 0.5), 1, " s")
            );
            scores::row(test, name, &format!("told {way} %"), told);
            keep(test, name, &format!("told {way}, after s"), at(&after, 0.5));
        }
        let all: Vec<f64> = changes.iter().filter_map(|c| c.1).collect();
        let weighed = (as_lived.1 > 0.0).then(|| as_lived.0 / as_lived.1);
        println!(
            "    all                     | {:4}  {:>5}  {:>6}   (as often as each is lived: {})",
            changes.len(),
            shown(percent(all.len(), changes.len()), 0, "%"),
            shown(at(&all, 0.5), 1, " s"),
            shown(weighed, 0, "%"),
        );
        keep(test, name, "told %", percent(all.len(), changes.len()));
        keep(test, name, "told %, weighed as lived", weighed);

        println!("  told where none begins    |   of   at   songs told an hour");
        let events: Vec<(usize, usize)> = results.iter().flat_map(|r| r.0.events.clone()).collect();
        let elsewhere: usize = results.iter().map(|r| r.0.elsewhere).sum();
        for (c, cause) in CAUSES.iter().enumerate() {
            let of: Vec<usize> = events.iter().filter(|e| e.0 == c).map(|e| e.1).collect();
            let Some(at) = percent(of.iter().filter(|&&n| n > 0).count(), of.len()) else {
                continue;
            };
            let rate = of.iter().sum::<usize>() as f64 / hours;
            println!("    {cause:23} | {:4}  {at:3.0}%  {rate:5.2}", of.len());
            scores::row(test, name, &format!("wrong at {cause} %"), at);
            scores::row(test, name, &format!("wrong at {cause}, an hour"), rate);
        }
        let wrong = events.iter().map(|e| e.1).sum::<usize>() + elsewhere;
        println!(
            "    elsewhere               |             {:5.2}\n    all                     |             {:5.2}",
            elsewhere as f64 / hours,
            wrong as f64 / hours
        );
        scores::row(test, name, "wrong elsewhere, an hour", elsewhere as f64 / hours);
        scores::row(test, name, "wrong an hour", wrong as f64 / hours);

        println!("  beats F, the 10 s after   |   of      F");
        for (k, after) in AFTER.iter().enumerate() {
            let of: Vec<f64> = results
                .iter()
                .flat_map(|r| r.1.iter().filter(|b| b.0 == k).map(|b| b.1))
                .collect();
            if of.is_empty() {
                continue;
            }
            let f = 100.0 * of.iter().sum::<f64>() / of.len() as f64;
            println!("    {after:23} | {:4}  {f:5.1}", of.len());
            scores::row(test, name, &format!("beats {after} F"), f);
        }

        println!("  hits told a minute in     | minutes  kick  snare  hats  notes");
        for (k, what) in ["talk", "silence"].into_iter().enumerate() {
            let minutes = results.iter().map(|r| r.2[k].seconds).sum::<f64>() / 60.0;
            if minutes < 0.05 {
                continue;
            }
            let rate = [0, 1, 2, 3].map(|v| results.iter().map(|r| r.2[k].hits[v]).sum::<usize>() as f64 / minutes);
            println!(
                "    {what:23} | {minutes:7.1} {:5.1} {:6.1} {:5.1} {:6.1}",
                rate[0], rate[1], rate[2], rate[3]
            );
            for (voice, rate) in ["kicks", "snares", "hats", "notes"].into_iter().zip(rate) {
                scores::row(test, name, &format!("{voice} in {what}, a minute"), rate);
            }
        }
        let (of, sung) = results.iter().fold((0, 0), |sum, r| (sum.0 + r.3.0, sum.1 + r.3.1));
        let sung = percent(sung, of);
        println!("  singing told in talk: {} of the time", shown(sung, 0, "%"));
        keep(test, name, "singing in talk %", sung);
        tells::lines(test, name, &kept);
    }
}

/// The kinds of sound the hearing is held to, what it should say of each,
/// and from how long after each begins (a pause: the analyzer waits a
/// second of silence out before it idles).
const HEARD: [(&str, Option<Said>, f64); 6] = [
    ("music", Some(Said::Music), 2.0),
    ("talk", Some(Said::Talk), 2.0),
    ("talk over music", None, 2.0),
    ("an ad", None, 2.0),
    ("a pause", Some(Said::Nothing), 1.5),
    ("a mute", Some(Said::Nothing), 1.5),
];

fn which_heard(kind: Kind) -> Option<usize> {
    match kind {
        Kind::Music(_) => Some(0),
        Kind::Talk => Some(1),
        Kind::TalkOver(_) => Some(2),
        Kind::Ad => Some(3),
        Kind::Silence | Kind::Room => Some(4),
        Kind::Muted => Some(5),
        Kind::Ding | Kind::Volume { .. } => None,
    }
}

/// How what is said of a stream holds against what sounds in it.
#[derive(Default)]
struct State {
    /// For each kind of sound (`HEARD`), the frames at which it was said to
    /// be music, talk and nothing.
    said: [[usize; 3]; 6],
    /// How long each of `TIMES` took, seconds (infinite where it was not
    /// said while what it is of lasted).
    times: [Vec<f64>; 4],
}

/// What is asked how soon it is said.
const TIMES: [&str; 4] = [
    "talk, after it begins",
    "music, after talk or an ad",
    "nothing, in a pause",
    "music, after a pause",
];

fn state(lived: &Lived, frames: &[(f64, Said, f32)]) -> State {
    let mut out = State::default();
    let soon = |what: Said, from: f64, to: f64| {
        within(frames, from, to)
            .iter()
            .find(|f| f.1 == what)
            .map_or(f64::INFINITY, |f| f.0 - from)
    };
    for s in &lived.spans {
        let Some(k) = which_heard(s.kind) else { continue };
        for f in within(frames, s.from + HEARD[k].2, s.to) {
            out.said[k][f.1 as usize] += 1;
        }
        // (Nothing is asked of what lasts too short to tell.)
        if s.to - s.from < 4.0 {
            continue;
        }
        match s.kind {
            Kind::Talk => out.times[0].push(soon(Said::Talk, s.from, s.to)),
            kind if is_quiet(kind) => out.times[2].push(soon(Said::Nothing, s.from, s.to)),
            _ => {}
        }
    }
    for c in &lived.changes {
        let until = lived.spans.iter().find(|s| s.from >= c.clear - 1e-9 || s.to > c.clear);
        let Some(until) = until.map(|s| s.to) else { continue };
        if matches!(c.how, Join::TalkBetween(_) | Join::TalkOver(_) | Join::Ad(_)) {
            out.times[1].push(soon(Said::Music, c.clear, until));
        }
    }
    for p in lived.pauses.iter().filter(|p| p.until - p.at >= 4.0) {
        out.times[3].push(soon(Said::Music, p.until, p.until + WITHIN));
    }
    out
}

/// Whether music is heard as music, talk as talk, and a pause as nothing
/// but the room (see the top of this file).
#[test]
#[ignore = "needs the recordings; prints a table"]
fn capture_state() {
    if wanted().starts_with("life") {
        state_of_streams();
    } else {
        state_of_songs();
    }
}

fn state_of_streams() {
    let test = "capture_state";
    let people = people();
    // (As it is lived, little happens that this asks about.)
    for set in sets(&people).iter().filter(|set| set.name != LIVED) {
        let pieces = changes::set(set.music, held() as usize);
        if pieces.is_empty() {
            println!("{}: not there (looked in {})", set.music, real::root().display());
            continue;
        }
        let results = live(set, &pieces, |lived, seen| state(lived, &seen.frames));
        println!(
            "\n{}: {} streams through {}\n  heard                | minutes  as music   talk  nothing | right",
            set.name,
            results.len(),
            wanted()
        );
        for (k, (what, right, _)) in HEARD.iter().enumerate() {
            let said = [0, 1, 2].map(|w| results.iter().map(|r| r.said[k][w]).sum::<usize>());
            let of: usize = said.iter().sum();
            if of == 0 {
                continue;
            }
            let share = said.map(|n| 100.0 * n as f64 / of as f64);
            let right = right.map(|r| share[r as usize]);
            println!(
                "    {what:18} | {:7.1} {:8.1}% {:5.1}%  {:6.1}% | {}",
                of as f64 / FPS as f64 / 60.0,
                share[0],
                share[1],
                share[2],
                shown(right, 1, "%")
            );
            keep(test, set.name, &format!("{what} right %"), right);
            for (w, name) in ["music", "talk", "nothing"].into_iter().enumerate() {
                scores::row(test, set.name, &format!("{what} as {name} %"), share[w]);
            }
        }
        println!("  until it is said           |   of   middle  nine in ten");
        for (k, what) in TIMES.into_iter().enumerate() {
            let all: Vec<f64> = results.iter().flat_map(|r| r.times[k].clone()).collect();
            if all.is_empty() {
                continue;
            }
            println!(
                "    {what:24} | {:4}  {:>7} {:>8}",
                all.len(),
                shown(at(&all, 0.5), 2, " s"),
                shown(at(&all, 0.9), 2, " s"),
            );
            // (Never, as a number that can be held against another.)
            let kept = |v: Option<f64>| v.map(|v| v.min(99.0));
            keep(test, set.name, &format!("{what}, middle s"), kept(at(&all, 0.5)));
            keep(test, set.name, &format!("{what}, nine in ten s"), kept(at(&all, 0.9)));
        }
    }
}

/// How long music lasted (seconds), and for how long of it, from two
/// seconds after its first sound to its last, it was said to be talk, and
/// to be nothing; and for how long to be nothing where it could be heard.
fn misheard(c: &Condition, audio: Vec<f32>) -> [f64; 4] {
    let (first, last) = changes::sounds(&audio);
    let seed = capture::seed_of(&audio);
    let seen = see(c, audio.clone(), seed);
    let of = within(&seen.frames, seconds(first) + 2.0, seconds(last));
    let long = |what: &dyn Fn(&(f64, Said, f32)) -> bool| of.iter().filter(|f| what(f)).count() as f64 / FPS as f64;
    let nothing = long(&|f| f.1 == Said::Nothing);
    let heard = if nothing > 0.0 {
        let stands = stands_out(c, &audio, seed);
        long(&|f| f.1 == Said::Nothing && stands(f.0))
    } else {
        0.0
    };
    [long(&|_| true), long(&|f| f.1 == Said::Talk), nothing, heard]
}

/// Whether at a moment, or within half a second of it, the music can be
/// heard over what else the microphone of `c` hears: over the room's noise
/// and its own, it makes the sound a decibel louder or more (A-weighted).
/// What has faded to less is not there to be heard. (Through no microphone
/// all of it is.)
fn stands_out(c: &Condition, audio: &[f32], seed: u64) -> impl Fn(f64) -> bool + use<> {
    const PIECE: usize = 4096;
    let mut plain = c.clone();
    let mut out = Vec::new();
    if let Some(mic) = &mut plain.mic {
        // (As it is picked up, before the device turns it up or down.)
        (mic.agc, mic.suppress, mic.clip) = (None, Suppress::Off, 0.0);
        let hiss = std::mem::replace(&mut mic.hiss, -200.0);
        let noise = std::mem::take(&mut plain.noise);
        let one = |heard: Captured| -> Vec<f32> { heard.audio.iter().step_by(heard.channels).copied().collect() };
        let music = one(plain.apply(audio, RATE, seed));
        plain.noise = noise;
        if let Some(mic) = &mut plain.mic {
            mic.hiss = hiss;
        }
        let mut rest = one(plain.apply(audio, RATE, seed));
        for (all, music) in rest.iter_mut().zip(&music) {
            *all -= music;
        }
        let rate = plain.deliver.rate;
        let least = capture::weighted(&rest, rate) - 6.0;
        out.extend(music.chunks(PIECE).map(|piece| capture::weighted(piece, rate) >= least));
    }
    let a_second = plain.deliver.rate as f64 / PIECE as f64;
    move |t| {
        let at = |t: f64| ((t * a_second).max(0.0) as usize).min(out.len().saturating_sub(1));
        out.is_empty() || out[at(t - 0.5)..=at(t + 0.5)].contains(&true)
    }
}

fn state_of_songs() {
    let (test, c) = ("capture_state", condition());
    println!("music                  songs  minutes | said to be talk, a minute | nothing | where it can be heard");
    let line = |name: &str, of: &[[f64; 4]]| {
        if of.is_empty() {
            return;
        }
        let sum = [0, 1, 2, 3].map(|k| of.iter().map(|r| r[k]).sum::<f64>());
        let share = |k: usize| 100.0 * sum[k] / sum[0].max(1e-9);
        let (talk, nothing) = (0.6 * share(1), share(2));
        println!(
            "{name:22} {:5} {:8.1} | {talk:21.2} s | {nothing:6.2}% | {:6.2}%",
            of.len(),
            sum[0] / 60.0,
            share(3)
        );
        scores::row(test, name, "minutes", sum[0] / 60.0);
        scores::row(test, name, "music as talk, s a minute", talk);
        scores::row(test, name, "music as nothing %", nothing);
        scores::row(test, name, "music as nothing where it can be heard %", share(3));
    };
    for music in ["rwc-p", "ballroom"] {
        let pieces = changes::set(music, held() as usize);
        line(music, &each(&pieces, |piece| misheard(&c, read(piece))));
    }
    let songs = kept_out();
    if songs.is_empty() {
        println!(
            "songs of the Free Music Archive: not there (looked in {})",
            capture::teaching_sets().display()
        );
        return;
    }
    // (These are the most songs of any measure: one that the analyzer falls
    // over on is named, and does not take the others with it.)
    let fell = std::sync::atomic::AtomicUsize::new(0);
    let of = each(&songs, |(_, path)| {
        let audio = player::decode(path, RATE).ok()?;
        let heard = std::panic::catch_unwind(AssertUnwindSafe(|| misheard(&c, audio)));
        if heard.is_err() {
            println!("the analyzer fell over on {}", path.display());
            fell.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        heard.ok()
    });
    let read = |kind: usize| -> Vec<[f64; 4]> {
        songs
            .iter()
            .zip(&of)
            .filter(|(song, _)| song.0[kind])
            .filter_map(|(_, result)| *result)
            .collect()
    };
    line("fma kept out, no rap", &read(0));
    line("fma hip-hop and rap", &read(1));
    line("fma ambient, minimal", &read(2));
    // (Which those are that were said to be nothing for longest.)
    let mut least: Vec<(f64, &PathBuf)> = songs
        .iter()
        .zip(&of)
        .filter_map(|((_, path), result)| result.map(|[all, _, nothing, _]| (100.0 * nothing / all.max(1e-9), path)))
        .filter(|(share, _)| *share > 1.0)
        .collect();
    least.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (share, path) in least.iter().take(12) {
        println!("  {share:5.1}% nothing: {}", path.display());
    }
    let fell = fell.into_inner();
    assert!(fell == 0, "the analyzer fell over on {fell} songs");
}

/// What the archive calls the music that comes closest to a room in which
/// nothing plays: held sounds, with no beat and hardly a change.
const STILL: [&str; 5] = [
    "Ambient",
    "Ambient Electronic",
    "Minimalism",
    "New Age",
    "Electroacoustic",
];

/// The songs of the Free Music Archive that taught nothing (those fetched,
/// `fma/chosen.tsv`, less those in `taught-fma.txt`), every other one: which
/// of three kinds each counts among, and where it is. All the hip-hop and
/// rap (the second), which comes closest to talk; all the `STILL` music (the
/// third), which comes closest to nothing; and one in four of whatever is no
/// rap (the first), which is some forty hours of music (`BUTTERCANDY_ALL`
/// hears all of it).
fn kept_out() -> Vec<([bool; 3], PathBuf)> {
    let root = capture::teaching_sets();
    let table = |name: &str| std::fs::read_to_string(root.join(name)).unwrap_or_default();
    let number = |text: &str| text.parse::<u32>().ok();
    let taught: HashSet<u32> = table("taught-fma.txt")
        .lines()
        .filter_map(|line| number(line.rsplit('/').next()?.split('.').next()?))
        .collect();
    // (With nothing known to have taught, nothing is known to be kept out.)
    if taught.is_empty() {
        return Vec::new();
    }
    let mut songs: Vec<(u32, bool, bool)> = table("fma/chosen.tsv")
        .lines()
        .filter_map(|line| {
            let of: Vec<&str> = line.split('\t').collect();
            let genres = of.last()?;
            let rap = genres.contains("Hip-Hop") || genres.contains("Rap");
            let still = genres.split("; ").any(|genre| STILL.contains(&genre));
            Some((number(of[0])?, rap, still))
        })
        .filter(|(id, ..)| !taught.contains(id))
        .collect();
    songs.sort_unstable();
    let all = std::env::var_os("BUTTERCANDY_ALL").is_some();
    songs
        .into_iter()
        .enumerate()
        .filter(|(i, _)| i % 2 == held() as usize)
        .map(|(i, (id, rap, still))| {
            let kinds = [!rap && (all || i / 2 % 4 == 0), rap, still];
            (kinds, root.join(format!("fma/audio/{:03}/{id:06}.mp3", id / 1000)))
        })
        .filter(|(kinds, path)| kinds.contains(&true) && path.exists())
        .collect()
}

/// What a room sounds like to the analyzer in a pause, and what it makes of
/// it (see the top of this file): each song of the RWC set paused twice for
/// twelve seconds, through the microphone `BUTTERCANDY_CAPTURE` names.
#[test]
#[ignore = "needs the recordings; prints a table"]
fn capture_floor() {
    const PAUSED: f64 = 12.0;
    /// From when after the music has stopped the room alone is heard, the
    /// microphone's gain settled.
    const ALONE: f64 = 5.0;
    let (test, c) = ("capture_floor", condition());
    assert!(
        c.mic.is_some(),
        "capture_floor hears a room: BUTTERCANDY_CAPTURE names a condition with a microphone"
    );
    let pieces = changes::set("rwc-p", held() as usize);
    // Of each pause: how loud the room is and the music before it; the
    // frames from 1.5 s in, and those that said nothing is playing; the
    // hits told; and how far from the room's level it was told to be.
    let results = each(&pieces, |piece| {
        let audio = read(piece);
        let middle = audio.len() / 4;
        let (a, b) = (middle.saturating_sub(frames(20.0)), middle + frames(20.0));
        let (d, e) = (b + frames(20.0), b + frames(30.0));
        let mut stream = Stream::new(who(), 0);
        stream.play(0, &audio, a, b, &[]);
        stream.play(0, &audio, b, d, &[Join::Pause(PAUSED as f32)]);
        stream.play(0, &audio, d, e, &[Join::Pause(PAUSED as f32)]);
        let mut lived = stream.done();
        lived.in_a_room();
        let heard = c.apply(&lived.audio, RATE, capture::seed_of(&audio));
        let level = |from: f64, to: f64| {
            let at = |t: f64| ((t * heard.rate as f64) as usize * heard.channels).min(heard.audio.len());
            let of = &heard.audio[at(from)..at(to)];
            let power = of.iter().map(|&v| v as f64 * v as f64).sum::<f64>() / of.len().max(1) as f64;
            10.0 * (2.0 * power).max(1e-30).log10()
        };
        let mut a = Analysis::new().mindful();
        a.heard_by(c.source());
        a.reactivity = 0.5;
        let (mut counts, mut hits) = ([0.0f32; 4], Vec::new());
        let mut floors = Vec::new();
        capture::feed(&heard, &mut a, FPS, |a, t| {
            hits.extend(new_hits(a, &mut counts).into_iter().map(|(v, (age, _))| (v, t - age)));
            a.follow(None);
            floors.push((t, said(a), a.sense.floor_db as f64));
        });
        lived
            .pauses
            .iter()
            .map(|p| {
                let room = level(p.at + ALONE, p.until);
                let of = |from: f64| floors.iter().filter(move |f| f.0 >= from && f.0 < p.until);
                let quiet = of(p.at + RINGS).filter(|f| f.1 == Said::Nothing).count();
                let told = [0, 1, 2, 3].map(|v| {
                    hits.iter()
                        .filter(|h| h.0 == v && h.1 >= p.at + RINGS && h.1 < p.until)
                        .count()
                });
                let off: Vec<f64> = of(p.at + ALONE)
                    .filter(|f| f.2 != 0.0)
                    .map(|f| (f.2 - room).abs())
                    .collect();
                (
                    room,
                    level(p.at - 10.0, p.at),
                    [of(p.at + RINGS).count(), quiet],
                    told,
                    off,
                )
            })
            .collect::<Vec<_>>()
    });
    let all: Vec<_> = results.into_iter().flatten().collect();
    if all.is_empty() {
        println!("rwc-p: not there (looked in {})", real::root().display());
        return;
    }
    let rooms: Vec<f64> = all.iter().map(|p| p.0).collect();
    let over: Vec<f64> = all.iter().map(|p| p.1 - p.0).collect();
    let quiet = percent(all.iter().map(|p| p.2[1]).sum(), all.iter().map(|p| p.2[0]).sum());
    let minutes = all.iter().map(|p| p.2[0]).sum::<usize>() as f64 / FPS as f64 / 60.0;
    let off: Vec<f64> = all.iter().flat_map(|p| p.4.iter().copied()).collect();
    println!(
        "{} pauses of rwc-p's songs through {}: the room alone {} dB under full scale (the middle one; from {} to {}), the music before it {} dB over it",
        all.len(),
        c.name,
        shown(at(&rooms, 0.5).map(|v| -v), 1, ""),
        shown(at(&rooms, 0.05).map(|v| -v), 1, ""),
        shown(at(&rooms, 0.95).map(|v| -v), 1, ""),
        shown(at(&over, 0.5), 1, ""),
    );
    println!(
        "  heard as nothing: {} of the time from {RINGS} s in; the room's level told: {}",
        shown(quiet, 1, "%"),
        if off.is_empty() {
            "not yet".to_string()
        } else {
            format!(
                "{} off (the middle one), {} (nine in ten)",
                shown(at(&off, 0.5), 1, " dB"),
                shown(at(&off, 0.9), 1, " dB")
            )
        }
    );
    keep(test, "rwc-p", "the room dB", at(&rooms, 0.5));
    keep(test, "rwc-p", "the music over it dB", at(&over, 0.5));
    keep(test, "rwc-p", "as nothing %", quiet);
    keep(test, "rwc-p", "its level off, middle dB", at(&off, 0.5));
    keep(test, "rwc-p", "its level off, nine in ten dB", at(&off, 0.9));
    let rate = [0, 1, 2, 3].map(|v| all.iter().map(|p| p.3[v]).sum::<usize>() as f64 / minutes);
    println!(
        "  hits told a minute: kick {:.1}, snare {:.1}, hats {:.1}, notes {:.1}",
        rate[0], rate[1], rate[2], rate[3]
    );
    for (voice, rate) in ["kicks", "snares", "hats", "notes"].into_iter().zip(rate) {
        scores::row(test, "rwc-p", &format!("{voice}, a minute"), rate);
    }
}

/// How a song fares that comes after a gap, by how long that lasts: whether
/// it is told, and how well its beats are counted in its first ten seconds,
/// beside those of the same song where it is the first to be heard. It
/// comes after forty seconds of another, and in the gap a microphone hears
/// the room. (`after_another` in real.rs asks this of a gap that the grid
/// is told of; here it has to be heard.) Of the ballroom's, one in four.
///
/// With `BUTTERCANDY_GAP=silent` the microphone gives nothing at all from
/// half a second into the gap: the most that telling the room can do for
/// the song after it.
#[test]
#[ignore = "needs the recordings; prints a table"]
fn capture_gaps() {
    const BEFORE: f64 = 40.0;
    const LASTS: f64 = 12.0;
    const GAPS: [f32; 4] = [0.6, 1.2, 2.0, 3.5];
    let (test, c) = ("capture_gaps", condition());
    let silent = std::env::var("BUTTERCANDY_GAP").is_ok_and(|v| v == "silent");
    println!("music      comes                | songs   told   after | beats F   beside the first of all");
    for music in ["rwc-p", "ballroom"] {
        let pieces = changes::set(music, held() as usize);
        let n = pieces.len();
        if n < 4 {
            println!("{music}: not there (looked in {})", real::root().display());
            continue;
        }
        let songs = (0..n).step_by(if music == "rwc-p" { 1 } else { 4 });
        let many = songs.len();
        let jobs: Vec<(Option<f32>, usize)> = std::iter::once(None)
            .chain(GAPS.map(Some))
            .flat_map(|gap| songs.clone().map(move |i| (gap, i)))
            .collect();
        // When each was told, and its beats' F.
        let heard = each(&jobs, |&(gap, i)| {
            let (song, other) = (read(&pieces[i]), read(&pieces[(i + n / 2 + 3) % n]));
            let mut stream = Stream::new(who(), 0);
            match gap {
                Some(gap) => {
                    stream.play(0, &other, 0, frames(BEFORE), &[]);
                    stream.play(1, &song, 0, frames(LASTS), &[Join::Gap(gap)]);
                }
                // (The other song follows, for this one to be as loud in
                // the room as it is after it.)
                None => {
                    stream.play(1, &song, 0, frames(LASTS), &[]);
                    stream.play(0, &other, 0, frames(BEFORE), &[]);
                }
            }
            let mut lived = stream.done();
            if c.mic.is_some() {
                lived.in_a_room();
            }
            let from = lived.placed.iter().find(|p| p.song == 1).map_or(0.0, |p| p.at);
            let audio = std::mem::take(&mut lived.audio);
            let mut heard = c.apply(&audio, RATE, capture::seed_of(&song));
            drop(audio);
            if let Some(gap) = gap.filter(|_| silent) {
                let at = |t: f64| (t * heard.rate as f64) as usize * heard.channels;
                let quiet = at(from - gap as f64 + 0.5)..at(from);
                heard.audio[quiet].fill(0.0);
            }
            let seen = see_heard(&c, &heard);
            let change = told(&lived, &seen.tells).changes.first().and_then(|change| change.1);
            (
                gap.and(change),
                100.0 * early(&lived.marks(1, &pieces[i].2), &seen.beats, from),
            )
        });
        let (first, after) = heard.split_at(many);
        let mean = |of: &mut dyn Iterator<Item = f64>| of.sum::<f64>() / many as f64;
        let f = mean(&mut first.iter().map(|h| h.1));
        println!("{music:9}  first of all         | {many:5}                | {f:7.1}");
        scores::row(test, music, "beats F, first of all", f);
        for (gap, of) in GAPS.iter().zip(after.chunks(many)) {
            let when: Vec<f64> = of.iter().filter_map(|h| h.0).collect();
            let told = percent(when.len(), many);
            let f = mean(&mut of.iter().map(|h| h.1));
            // (And how far chance goes: the standard error.)
            let off = || of.iter().zip(first).map(|(after, first)| after.1 - first.1);
            let less = mean(&mut off());
            let chance = (mean(&mut off().map(|d| (d - less).powi(2))) / many as f64).sqrt();
            println!(
                "{music:9}  after a gap of {gap:.1} s | {many:5}  {:>5} {:>7} | {f:7.1}   {less:+.1} (+-{chance:.1})",
                shown(told, 0, "%"),
                shown(at(&when, 0.5), 1, " s"),
            );
            keep(test, music, &format!("told after {gap:.1} s %"), told);
            scores::row(test, music, &format!("beats F after {gap:.1} s"), f);
        }
    }
}

/// What a real microphone heard of songs played aloud to it, beside the
/// songs themselves and what we make of them: how well the beat and the bars
/// are counted in each by itself, each way; and in the recording as a whole,
/// how soon each stretch of quiet is heard as one and for how much of it,
/// for how much of the songs nothing is heard, and how each song fares
/// after the quiet.
#[test]
#[ignore = "needs a recording; prints a table"]
fn capture_heard() {
    let test = "capture_heard";
    let Some(folder) = std::env::var_os("BUTTERCANDY_HEARD").map(PathBuf::from) else {
        println!("BUTTERCANDY_HEARD names no folder");
        return;
    };
    let songs = std::fs::read_to_string(folder.join("songs.tsv")).expect("songs.tsv");
    let songs: Vec<(&str, f64, f64)> = songs
        .lines()
        .filter_map(|line| {
            let mut of = line.split('\t');
            Some((of.next()?, of.next()?.parse().ok()?, of.next()?.parse().ok()?))
        })
        .collect();
    let marked = real::rwc();
    // What is marked in a song, for as long as it plays.
    let truth = |song: &str, lasts: f64| {
        let (_, _, marks) = marked.iter().find(|of| of.0 == song).expect("one of RWC's songs");
        let text = std::fs::read_to_string(&marks[0]).expect("its beats");
        let beats: Vec<Vec<f64>> = real::table(&text, ';').filter(|beat| beat[0] < lasts).collect();
        Truth {
            seconds: lasts,
            beats: beats.iter().map(|beat| beat[0]).collect(),
            downbeats: beats.iter().filter(|beat| beat[1] == 1.0).map(|beat| beat[0]).collect(),
            meter: beats.iter().map(|beat| beat[1] as usize).max().unwrap_or(4),
            ..Truth::default()
        }
    };
    let recorded = |path: PathBuf| {
        player::decode(&path, RATE).ok().map(|audio| Captured {
            audio,
            channels: 2,
            rate: RATE,
            blocks: Vec::new(),
            spans: Vec::new(),
            slow: Vec::new(),
            clipped: 0.0,
        })
    };

    println!("each by itself      pieces |  as is best |   x1   x2  x.5 3:2,3:4 2:3,4:3 | meter bar 1 | after never |");
    for way in ["clean", "heard", "living", "room", "phone", "desk"] {
        let kept: Vec<real::Kept> = each(&songs, |&(song, _, lasts)| {
            let audio = recorded(folder.join("cut").join(way).join(format!("{song}.wav")))?;
            let mut a = Analysis::new();
            a.told = Some(Vec::new());
            a.heard_by(if way == "clean" { Source::System } else { Source::Mic });
            capture::feed(&audio, &mut a, 100.0, |_, _| {});
            // (The quiet after it is not the song's.)
            let mut told = a.told.take()?;
            told.truncate((lasts / PACE) as usize);
            Some(real::kept(&truth(song, lasts), &told))
        })
        .into_iter()
        .flatten()
        .collect();
        if !kept.is_empty() {
            real::beats_row(test, way, way, &kept.iter().collect::<Vec<_>>());
            let apart = kept.iter().map(|k| format!(" {:.0}", 100.0 * k.time.beats));
            println!("    F of each:{}", apart.collect::<String>());
        }
    }

    let whole = recorded(folder.join("whole.wav")).expect("whole.wav");
    let end = whole.audio.len() as f64 / 2.0 / RATE as f64;
    // (Any condition with a microphone, for its sound to be taken as one's.)
    let seen = see_heard(&capture::named("living").expect("a condition"), &whole);
    let nothing = |from: f64, to: f64| {
        let of = within(&seen.frames, from, to);
        percent(of.iter().filter(|f| f.1 == Said::Nothing).count(), of.len()).unwrap_or(0.0)
    };
    println!("\nthe whole: quiet    lasts | heard as nothing after | from 1.5 s in");
    let ends = songs.iter().map(|&(_, at, lasts)| at + lasts);
    let begins = songs.iter().map(|&(_, at, _)| at).chain([end]);
    let mut heard = 0;
    for (i, (from, to)) in std::iter::once(0.0).chain(ends).zip(begins).enumerate() {
        let of = within(&seen.frames, from, to);
        let after = of.iter().find(|f| f.1 == Said::Nothing).map(|f| f.0 - from);
        let share = nothing(from + 1.5, to);
        heard += (share >= 50.0) as usize;
        println!(
            "quiet {:<2}          {:7.1} s | {:>22} | {share:5.1}%",
            i + 1,
            to - from,
            after.map_or_else(|| "never".into(), |s| format!("{s:.1} s"))
        );
        scores::row(test, &format!("quiet/{}", i + 1), "as nothing from 1.5 s in %", share);
    }
    scores::row(test, "quiet", "stretches heard as nothing", heard as f64);
    println!("\nthe whole: song     told after | beats F, first 10 s    all | heard as nothing");
    let mut sums = [0.0; 3];
    for &(song, at, lasts) in &songs {
        let marks: Vec<f64> = truth(song, lasts).beats.iter().map(|t| at + t).collect();
        let counted: Vec<f64> = seen
            .beats
            .iter()
            .copied()
            .filter(|&t| t >= at && t < at + lasts)
            .collect();
        let told = seen
            .tells
            .iter()
            .find(|&&t| t >= at - 1.0 && t < at + 10.0)
            .map(|t| t - at);
        let of = [
            100.0 * early(&marks, &seen.beats, at),
            100.0 * f_measure(&marks, &counted, 0.07),
            nothing(at + 2.0, at + lasts),
        ];
        println!(
            "{song:19} {:>10} | {:18.1} {:6.1} | {:5.2}%",
            told.map_or_else(|| "not told".into(), |s| format!("{s:.1} s")),
            of[0],
            of[1],
            of[2]
        );
        for (sum, of) in sums.iter_mut().zip(of) {
            *sum += of / songs.len() as f64;
        }
    }
    println!(
        "{:19} {:>10} | {:18.1} {:6.1} | {:5.2}%",
        "all", "", sums[0], sums[1], sums[2]
    );
    for (name, value) in ["beats F, first 10 s", "beats F", "music as nothing %"]
        .into_iter()
        .zip(sums)
    {
        scores::row(test, "whole", name, value);
    }
}

/// The delays tried, in milliseconds: from a sound's being captured to its
/// being handed over, beyond a block's own length; and from its being
/// played to its being heard (Bluetooth headphones).
const CAPTURED: [f32; 3] = [0.0, 20.0, 50.0];
const PLAYED: [f32; 3] = [0.0, 150.0, 250.0];

/// How late the beat and the hits are shown against what the listener
/// hears (see the top of this file): the band's songs, handed over in
/// uneven blocks with frames of the picture missed (the condition
/// `blocks`; `blocks-smooth` misses none), at three frame rates.
#[test]
#[ignore = "prints a table"]
fn capture_late() {
    let test = "capture_late";
    let through = condition();
    assert!(
        through.deliver.blocks != capture::Blocks::Ideal && through.mic.is_none(),
        "capture_late hears a sound card: BUTTERCANDY_CAPTURE=blocks, or blocks-smooth"
    );
    let songs = each(&band::SONGS, |name| band::song(name));
    println!(
        "the band, through {:14} | beats shown late |   F | hits placed late | shown after",
        through.name
    );
    for fps in [60.0f32, 144.0, 240.0] {
        for captured in CAPTURED {
            for played in PLAYED {
                let mut c = through.clone();
                c.deliver.delay = (captured / 1000.0, captured / 1000.0);
                let results = each(&songs, |track| late(&c, track, fps, played as f64 / 1000.0));
                let of = |k: usize| -> Vec<f64> { results.iter().filter_map(|r| r[k]).collect() };
                let mean = |k: usize| of(k).iter().sum::<f64>() / of(k).len().max(1) as f64;
                let set = format!("{fps} fps, captured +{captured} ms, played +{played} ms");
                println!(
                    "{fps:3} fps, captured +{captured:2} ms, played +{played:3} ms | {:+13.0} ms | {:3.0} | {:+13.0} ms | {:+5.0} ms",
                    mean(0),
                    mean(1),
                    mean(2),
                    mean(3)
                );
                for (k, name) in ["beats late ms", "beats F", "hits late ms", "hits shown after ms"]
                    .into_iter()
                    .enumerate()
                {
                    scores::row(test, &set, name, mean(k));
                }
            }
        }
    }
}

/// One of the band's songs heard through `c`, which the listener hears
/// `played` seconds after it is played: how late the beats are shown (the
/// middle one, ms) and how well they are the listener's (the F-measure, a
/// hundred at best); how late the hits are placed, and how late they are
/// first shown (ms).
fn late(c: &Condition, track: &band::Track, fps: f32, played: f64) -> [Option<f64>; 4] {
    let heard = c.apply(&track.audio, RATE, capture::seed_of(&track.audio));
    let mut a = Analysis::new().mindful();
    a.heard_by(c.source());
    a.reactivity = 0.5;
    let tap = Tap::new();
    tap.set_rate(heard.rate);
    let (mut now, mut count, mut counts) = (0.0f64, a.grid.beats(), [0.0f32; 4]);
    let (mut beats, mut hits) = (Vec::new(), [const { Vec::new() }; 4]);
    for turn in capture::turns(&heard, fps) {
        for r in &turn.push {
            tap.push_interleaved(
                &heard.audio[r.start * heard.channels..r.end * heard.channels],
                heard.channels,
            );
        }
        // (The picture is drawn at `now`: the clock on the wall, from when
        // the music began to play.)
        a.update(Some(&tap), turn.dt);
        a.follow(None);
        let before = now;
        now += turn.dt as f64;
        let counted = a.grid.beats();
        if counted.floor() > count.floor() {
            let f = (counted.floor() - count) / (counted - count).max(1e-9);
            beats.push(before + (now - before) * f);
        }
        count = counted;
        for (v, (age, _)) in new_hits(&a, &mut counts) {
            hits[v].push((now - age, now));
        }
    }
    let truth = &track.truth;
    let hit: [Vec<f64>; 4] = [
        truth.kicks.iter().map(|h| h.0 + played).collect(),
        truth.snares.iter().map(|h| h.0 + played).collect(),
        truth.hats.iter().map(|h| h.0 + played).collect(),
        truth.tune.iter().map(|h| h.0 + played).collect(),
    ];
    let placed = [0, 1, 2, 3].map(|v| hits[v].iter().map(|h| h.0).collect::<Vec<f64>>());
    let lag = behind(&hit, &placed);
    let near = |list: &[f64], t: f64| -> Option<f64> {
        let i = list.partition_point(|&x| x < t);
        let around = [i.checked_sub(1), Some(i)];
        around
            .into_iter()
            .flatten()
            .filter_map(|i| list.get(i))
            .map(|x| t - x)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
    };
    let (mut late, mut after) = (Vec::new(), Vec::new());
    for (truth, told) in hit.iter().zip(&hits) {
        for &(placed, shown) in told {
            if let Some(d) = near(truth, placed - lag).filter(|d| d.abs() < 0.04) {
                late.push(1000.0 * (lag + d));
                after.push(1000.0 * (shown - placed + lag + d));
            }
        }
    }
    // (From ten seconds in, as the scoreboard judges the grid.)
    let marked: Vec<f64> = truth.beats.iter().map(|t| t + played).collect();
    let shown: Vec<f64> = beats.into_iter().filter(|&t| t >= WITHIN).collect();
    let off: Vec<f64> = shown
        .iter()
        .filter_map(|&t| near(&marked, t - lag).filter(|d| d.abs() < 0.1))
        .map(|d| 1000.0 * (lag + d))
        .collect();
    let from = marked.partition_point(|&t| t < WITHIN);
    let f = (!marked.is_empty()).then(|| 100.0 * f_measure(&marked[from..], &shown, 0.07));
    [at(&off, 0.5), f, at(&late, 0.5), at(&after, 0.5)]
}

/// How far `told` lies behind `truth`, seconds (less than 0: ahead of it),
/// at most 0.45 either way: where most hits of every voice fall on its
/// own. (A beat early or late, the kicks may still fall on kicks, but the
/// snares do not on snares.)
fn behind(truth: &[Vec<f64>; 4], told: &[Vec<f64>; 4]) -> f64 {
    let near = |list: &[f64], t: f64| {
        let i = list.partition_point(|&x| x < t - 0.02);
        list.get(i).is_some_and(|&x| x <= t + 0.02)
    };
    let score = |lag: f64| -> f64 {
        truth
            .iter()
            .zip(told)
            .filter(|(_, told)| !told.is_empty())
            .map(|(truth, told)| told.iter().filter(|&&t| near(truth, t - lag)).count() as f64 / told.len() as f64)
            .sum()
    };
    (-90..=90)
        .map(|k| k as f64 * 0.005)
        .map(|lag| (score(lag), lag))
        .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.abs().total_cmp(&a.1.abs())))
        .map_or(0.0, |best| best.1)
}

/// Where people sing in a song, as it is marked (the AIST Annotation of the
/// RWC Music Database's popular songs), and where the marks leave it open:
/// from when to when, seconds. A line each, when something begins and what:
/// a man's voice (`m`), a woman's (`f`), several (`g`), with whatever else
/// is marked after a colon; an instrument leading (`s`), drums alone (`p`),
/// other music (`b`), no sound (`n`), the end (`e`). `r` and `unknown`
/// leave it open.
fn sung(text: &str) -> [Vec<(f64, f64)>; 2] {
    let marks: Vec<(f64, &str)> = text
        .lines()
        .filter_map(|line| {
            let (at, what) = line.split_once('\t')?;
            Some((at.trim().parse().ok()?, what.trim()))
        })
        .collect();
    [["m", "f", "g"].as_slice(), &["r", "unknown"]].map(|kinds| {
        marks
            .windows(2)
            .filter(|pair| {
                pair[0]
                    .1
                    .split([':', ';'])
                    .next()
                    .is_some_and(|what| kinds.contains(&what))
            })
            .map(|pair| (pair[0].0, pair[1].0))
            .collect()
    })
}

/// Whether singing is told where people sing (see the top of this file):
/// `Analysis::singing` as the RWC songs play, twenty times a second. Sung
/// is a moment within half a second of a marked voice, and not sung one
/// more than two seconds from any (and from where the marks leave it open).
#[test]
#[ignore = "needs the recordings; prints a table"]
fn real_singing() {
    let (test, c) = ("real_singing", condition());
    let songs: Vec<_> = real::rwc()
        .into_iter()
        .enumerate()
        .filter(|(i, _)| i % 2 == held() as usize)
        .filter_map(|(_, (name, audio, _))| {
            let marks = real::root().join(format!(
                "rwc-annotations-archive/AIST_RWC-MDB-P-2001_VOCA_INST/RM-P{}.VOCA_INST.TXT",
                name.trim_start_matches("RWC_P")
            ));
            let marked = sung(&std::fs::read_to_string(marks).ok()?);
            Some((name, audio, marked))
        })
        .collect();
    let told = each(&songs, |(name, path, [marked, open])| {
        let audio = player::decode(path, RATE).unwrap_or_else(|e| panic!("{name}: {e}"));
        let seed = capture::seed_of(&audio);
        let seen = see(&c, audio, seed);
        let (mut yes, mut no) = (Vec::new(), Vec::new());
        let end = seen.frames.last().map_or(0.0, |f| f.0);
        for t in (1..(20.0 * end) as usize).map(|i| i as f64 / 20.0) {
            let Some(i) = seen.frames.partition_point(|f| f.0 <= t).checked_sub(1) else {
                continue;
            };
            let off = |from: &[(f64, f64)]| {
                from.iter()
                    .map(|&(a, b)| (a - t).max(t - b).max(0.0))
                    .fold(f64::INFINITY, f64::min)
            };
            if off(marked) <= 0.5 {
                yes.push(seen.frames[i].2);
            } else if off(marked) > 2.0 && off(open) > 2.0 {
                no.push(seen.frames[i].2);
            }
        }
        (yes, no)
    });
    let yes: Vec<f32> = told.iter().flat_map(|t| t.0.iter().copied()).collect();
    let no: Vec<f32> = told.iter().flat_map(|t| t.1.iter().copied()).collect();
    if yes.is_empty() || no.is_empty() {
        println!("rwc-p's singing: not there (looked in {})", real::root().display());
        return;
    }
    let over = |of: &[f32]| percent(of.iter().filter(|&&s| s > 0.5).count(), of.len());
    let (told, wrong) = (over(&yes), over(&no));
    let apart = 100.0 * apart(&yes, &no);
    println!(
        "{} songs of rwc-p through {}, sung {} of the time: singing told apart from none {apart:.1}%; told where sung {}, where not {}",
        songs.len(),
        c.name,
        shown(percent(yes.len(), yes.len() + no.len()), 0, "%"),
        shown(told, 1, "%"),
        shown(wrong, 1, "%"),
    );
    scores::row(test, "rwc-p", "apart %", apart);
    keep(test, "rwc-p", "told where sung %", told);
    keep(test, "rwc-p", "told where not %", wrong);
}

/// How often one of `yes` is above one of `no` (a half where they are
/// equal): 1 where the two are wholly apart, 0.5 where nothing tells them
/// apart.
fn apart(yes: &[f32], no: &[f32]) -> f64 {
    let mut sorted = no.to_vec();
    sorted.sort_by(f32::total_cmp);
    let below: f64 = yes
        .iter()
        .map(|y| {
            let under = sorted.partition_point(|n| n < y);
            let upto = sorted.partition_point(|n| n <= y);
            0.5 * (under + upto) as f64
        })
        .sum();
    below / (yes.len() as f64 * no.len() as f64)
}

// ---- for the headless renderer -------------------------------------------------------------------------------

/// Writes what the analyzer would be given as a sound file, for the
/// headless renderer to hear (`--track <out>.wav --hear live`), and beside
/// it what sounds when:
///
///   BUTTERCANDY_CAPTURE=living BUTTERCANDY_CAPTURE_IN=song.flac \
///   BUTTERCANDY_CAPTURE_OUT=/tmp/heard \
///     cargo test --release --locked \
///     audio::trials::capture::write_captured -- --exact --ignored --nocapture
///
/// - `BUTTERCANDY_CAPTURE`: any named condition; `life` or
///   `life@<condition>` for a stream as it is lived; or none.
/// - `BUTTERCANDY_CAPTURE_IN`, `BUTTERCANDY_CAPTURE_IN2`: sound files, or
///   songs of the band's by name (`house`). A life with neither is of the
///   RWC songs.
/// - `BUTTERCANDY_JOIN`: how the second is joined to the first, or with
///   only one, how it is joined to itself at its middle (`capture::joins`:
///   `fade:6`, `talkover:20`, `pause:8+chime+pause:4+resume:6`).
/// - `BUTTERCANDY_CAPTURE_LONG`: at most so many seconds of music kept
///   before the join and after it (all, if not given).
/// - `BUTTERCANDY_CAPTURE_OUT`: `<out>.wav` (sixteen-bit stereo, at the
///   condition's own rate) and `<out>.spans.tsv` (from and to in seconds,
///   what it is, and which piece of music or what volume). The uneven
///   blocks and late frames a condition is handed over in are not in it.
#[test]
#[ignore = "writes a sound file; needs BUTTERCANDY_CAPTURE_IN and BUTTERCANDY_CAPTURE_OUT"]
fn write_captured() {
    let given = |name: &str| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
    let out = given("BUTTERCANDY_CAPTURE_OUT").expect("BUTTERCANDY_CAPTURE_OUT names what to write");
    let hear = |name: String| -> Vec<f32> {
        if band::SONGS.contains(&name.as_str()) {
            return band::song(&name).audio;
        }
        player::decode(std::path::Path::new(&name), RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
    };
    let songs: Vec<Vec<f32>> = ["BUTTERCANDY_CAPTURE_IN", "BUTTERCANDY_CAPTURE_IN2"]
        .into_iter()
        .filter_map(given)
        .map(hear)
        .collect();
    let joins =
        given("BUTTERCANDY_JOIN").map(|j| capture::joins(&j).unwrap_or_else(|e| panic!("BUTTERCANDY_JOIN: {e}")));
    let long = given("BUTTERCANDY_CAPTURE_LONG").map_or(f64::INFINITY, |v| v.parse().expect("a number of seconds"));
    let life = wanted().starts_with("life");
    let c = match life {
        true => capture::lived_through(&wanted(), 0).expect("life, or life@ and a condition with a microphone"),
        false => condition(),
    };
    let mut lived = written(&songs, joins.as_deref(), long, life);
    if c.mic.is_some() {
        lived.in_a_room();
    }
    let heard = c.apply(&lived.audio, RATE, capture::seed_of(&lived.audio));
    // (What the condition itself does comes over what the stream holds.)
    let mut spans = lived.spans.clone();
    spans.extend(lived.over.iter().chain(&heard.spans[1..]));
    spans.sort_by(|a, b| a.from.total_cmp(&b.from));
    let stereo: Vec<f32> = heard
        .audio
        .chunks_exact(heard.channels)
        .flat_map(|f| [f[0], f[1 % f.len()]])
        .collect();
    std::fs::write(format!("{out}.wav"), teach::wav_written(&stereo, heard.rate)).expect("written");
    std::fs::write(format!("{out}.spans.tsv"), table(&spans)).expect("written");
    println!(
        "{out}.wav: {:.1} s at {} Hz through {}; {} spans in {out}.spans.tsv",
        stereo.len() as f64 / 2.0 / heard.rate as f64,
        heard.rate,
        c.name,
        spans.len()
    );
}

/// What `write_captured` lays: a life of the songs (of the RWC songs, if
/// there are none), two songs joined, one joined to itself at its middle,
/// or one as it is.
fn written(songs: &[Vec<f32>], joins: Option<&[Join]>, long: f64, life: bool) -> Lived {
    if life && joins.is_none() {
        if songs.is_empty() {
            let pieces = changes::set("rwc-p", held() as usize);
            return capture::life(&[0, 1, 2], |i| Some(read(&pieces[i])), &Life::LIVED, 0);
        }
        let order: Vec<usize> = (0..songs.len()).collect();
        return capture::life(&order, |i| Some(songs[i].clone()), &Life::LIVED, 0);
    }
    let first = songs.first().expect("BUTTERCANDY_CAPTURE_IN names the music");
    let mut stream = Stream::new(who(), capture::seed_of(first));
    let kept = if long.is_finite() { frames(long) } else { usize::MAX / 4 };
    let all = |song: &[f32]| song.len() / 2;
    match (songs.get(1), joins) {
        (Some(second), joins) => {
            stream.play(0, first, all(first).saturating_sub(kept), all(first), &[]);
            stream.play(1, second, 0, all(second).min(kept), joins.unwrap_or(&[]));
        }
        (None, Some(joins)) => {
            let middle = all(first) / 2;
            stream.play(0, first, middle.saturating_sub(kept), middle, &[]);
            stream.play(0, first, middle, all(first).min(middle + kept), joins);
        }
        (None, None) => stream.play(0, first, 0, all(first).min(kept), &[]),
    }
    stream.done()
}

/// Spans as a table: from, to, what, and which music or what volume.
fn table(spans: &[Span]) -> String {
    let mut text = "from\tto\twhat\tof\n".to_string();
    for s in spans {
        let (what, of) = match s.kind {
            Kind::Music(song) => ("music", song.to_string()),
            Kind::Talk => ("talk", String::new()),
            Kind::TalkOver(song) => ("talk over", song.to_string()),
            Kind::Ad => ("ad", String::new()),
            Kind::Room => ("room", String::new()),
            Kind::Silence => ("silence", String::new()),
            Kind::Muted => ("muted", String::new()),
            Kind::Ding => ("chime", String::new()),
            Kind::Volume { from, to } => ("volume", format!("{from:.1} to {to:.1} dB")),
        };
        text += &format!("{:.3}\t{:.3}\t{what}\t{of}\n", s.from, s.to);
    }
    text
}

// ---- the scoring, on made-up hearings ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn lived(spans: &[(f64, f64, Kind)], changes: &[(f64, f64, f64, usize, Join)], pauses: &[(f64, f64)]) -> Lived {
        let span = |&(from, to, kind): &(f64, f64, Kind)| Span { from, to, kind };
        let over = |s: &Span| matches!(s.kind, Kind::Ding | Kind::Volume { .. });
        let (over, spans): (Vec<Span>, Vec<Span>) = spans.iter().map(span).partition(over);
        Lived {
            audio: Vec::new(),
            spans,
            over,
            changes: changes
                .iter()
                .map(|&(from, at, clear, song, how)| Change {
                    from,
                    at,
                    clear,
                    song,
                    how,
                })
                .collect(),
            pauses: pauses
                .iter()
                .map(|&(at, until)| capture::Pause {
                    song: 0,
                    at,
                    until,
                    left: 0.0,
                    taken: 0.0,
                })
                .collect(),
            placed: Vec::new(),
        }
    }

    #[test]
    fn songs_told_are_laid_to_what_they_were_told_at() {
        use Kind::*;
        let stream = lived(
            &[
                (0.0, 100.0, Music(0)),
                (100.0, 103.0, Silence),
                (103.0, 200.0, Music(1)),
                (200.0, 230.0, Talk),
                (230.0, 236.0, TalkOver(2)),
                (236.0, 300.0, Music(2)),
                (300.0, 330.0, Silence),
                (330.0, 400.0, Music(2)),
                (400.0, 425.0, Ad),
                (425.0, 500.0, Music(3)),
                (315.0, 316.0, Ding),
                (470.0, 471.0, Ding),
                (480.0, 481.5, Volume { from: 0.0, to: -6.0 }),
            ],
            &[
                (103.0, 103.0, 103.0, 1, Join::Gap(3.0)),
                (230.0, 230.0, 236.0, 2, Join::TalkOver(36.0)),
                (425.0, 425.0, 425.0, 3, Join::Ad(25.0)),
            ],
            &[(300.0, 330.0)],
        );
        // The stream's beginning; the second song, a little early and then
        // again; in the talk; the third song, ten seconds after the talk
        // over it ended and not a moment later; at the chime in the pause
        // and after the pause; as the ad begins and well into it; the
        // fourth; at a chime, at the volume; and for nothing.
        let tells = [
            1.0, 102.5, 111.0, 210.0, 245.9, 246.1, 318.0, 333.0, 405.0, 415.0, 430.0, 472.0, 486.0, 490.0,
        ];
        let told = told(&stream, &tells);
        assert_eq!(
            told.changes,
            [(1, Some(-0.5)), (4, Some(245.9 - 230.0)), (5, Some(5.0))]
        );
        let at = |cause: &str| -> Vec<usize> {
            told.events
                .iter()
                .filter(|e| CAUSES[e.0] == cause)
                .map(|e| e.1)
                .collect()
        };
        assert_eq!(at("a chime in a silence"), [1]);
        assert_eq!(at("a pause of 20 s or more"), [1]);
        assert_eq!(at("talk"), [1]);
        assert_eq!(at("an ad"), [1]);
        assert_eq!(at("a chime"), [1]);
        assert_eq!(at("the volume moved"), [1]);
        assert_eq!((told.elsewhere, told.events.len()), (2, 6));
        assert!((told.hours - 500.0 / 3600.0).abs() < 1e-9);
        // The same, each for itself: the stream's first song and the ad's
        // beginning are neither right nor wrong.
        let (y, n) = (Some(true), Some(false));
        let each: Vec<Option<bool>> = right_or_wrong(&stream, &tells).iter().map(|t| t.1).collect();
        assert_eq!(each, [None, y, y, n, y, n, n, n, None, n, y, n, n, n]);
    }

    #[test]
    fn a_hearing_is_held_to_what_sounds() {
        use Kind::*;
        let stream = lived(
            &[
                (0.0, 20.0, Music(0)),
                (20.0, 40.0, Talk),
                (40.0, 60.0, Music(1)),
                (60.0, 70.0, Room),
                (70.0, 90.0, Music(1)),
            ],
            &[(40.0, 40.0, 40.0, 1, Join::TalkBetween(20.0))],
            &[(60.0, 70.0)],
        );
        // Talk said three seconds after it begins, music one after it ends;
        // the pause found after two, and the music after it at once.
        let frames: Vec<(f64, Said, f32)> = (0..900)
            .map(|i| i as f64 / 10.0)
            .map(|t| {
                let what = match t {
                    t if (23.0..41.0).contains(&t) => Said::Talk,
                    t if (62.0..70.0).contains(&t) => Said::Nothing,
                    _ => Said::Music,
                };
                (t, what, if (30.0..39.0).contains(&t) { 0.9 } else { 0.2 })
            })
            .collect();
        let state = state(&stream, &frames);
        assert_eq!(state.said[0], [180 + 180 + 180, 0, 0]);
        assert_eq!(state.said[1], [10, 170, 0]);
        assert_eq!(state.said[4], [5, 0, 80]);
        for (k, after) in [3.0, 1.0, 2.0, 0.0].into_iter().enumerate() {
            let [took] = state.times[k][..] else {
                panic!("{:?}", state.times)
            };
            assert!((took - after).abs() < 1e-6, "{}: {took} s", TIMES[k]);
        }
        assert_eq!(sung_in_talk(&stream, &frames), (180, 90));
        // Never said is never.
        let deaf: Vec<(f64, Said, f32)> = frames.iter().map(|f| (f.0, Said::Music, 0.0)).collect();
        assert!(super::state(&stream, &deaf).times[0][0].is_infinite());
        // Hits where there is no music: not as it rings, nor at a chime.
        let mut stream = stream;
        stream.over.push(Span {
            from: 65.0,
            to: 66.0,
            kind: Ding,
        });
        let hits = [vec![10.0, 20.5, 25.0, 30.0], vec![65.5, 69.0], vec![], vec![61.0, 62.0]];
        let [talk, quiet] = besides(&stream, &hits);
        assert!((talk.seconds - 18.5).abs() < 1e-9 && (quiet.seconds - (3.5 + 2.5)).abs() < 1e-9);
        assert_eq!((talk.hits, quiet.hits), ([2, 0, 0, 0], [0, 1, 0, 1]));
    }

    #[test]
    fn a_lag_is_found_past_half_a_beat() {
        // Kicks on every beat at 174 a minute, snares on every other one:
        // 250 ms early is 95 ms late by the kicks alone.
        let beat = 60.0 / 174.0;
        let truth = [
            (0..200).map(|i| i as f64 * beat).collect(),
            (0..100).map(|i| (2 * i + 1) as f64 * beat).collect(),
            Vec::new(),
            Vec::new(),
        ];
        for lag in [-0.25, -0.1, 0.0, 0.04, 0.3] {
            let told = [0, 1, 2, 3].map(|v: usize| truth[v].iter().map(|t: &f64| t + lag).collect::<Vec<f64>>());
            assert!(
                (behind(&truth, &told) - lag).abs() < 0.021,
                "{lag}: {}",
                behind(&truth, &told)
            );
        }
    }

    #[test]
    fn voices_are_read_from_their_marks() {
        let text =
            "0.0\tb\n9.5\tg\n13.0\ts:guitar\n15.0\tm:with_ohayashi \r\n16.5\tf\n20.0\tr\n21.0\tunknown\n22.0\te\n";
        let [sung, open] = sung(text);
        assert_eq!(sung, [(9.5, 13.0), (15.0, 16.5), (16.5, 20.0)]);
        assert_eq!(open, [(20.0, 21.0), (21.0, 22.0)]);
        assert_eq!(apart(&[0.9, 0.8], &[0.1, 0.8]), (2.0 + 1.5) / 4.0);
        assert_eq!(at(&[3.0, 1.0, 2.0], 0.5), Some(2.0));
        assert_eq!(at(&[], 0.5), None);
    }

    #[test]
    fn every_piece_is_heard_as_often_and_in_a_stream() {
        let set = &sets(&[])[0];
        let all = orders(set, 50);
        let mut count = [0; 50];
        for (_, order) in &all {
            assert!(order.len() <= set.to_a_stream);
            order.iter().for_each(|&i| count[i] += 1);
        }
        assert!(count.iter().all(|&n| n == set.times), "{count:?}");
        let mut seeds: Vec<u64> = all.iter().map(|o| o.0).collect();
        seeds.dedup();
        assert_eq!(seeds.len(), all.len());
    }
}
