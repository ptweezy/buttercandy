//! How well a change of song is told, on recordings: music as it follows
//! other music when a list of songs plays on, with no silence to speak of
//! between them.
//!
//!   BUTTERCANDY_CACHE=~/buttercandy-eval/_cache \
//!     cargo test --release --locked song_changes -- --ignored --nocapture
//!
//! The recordings are those of real.rs (the RWC popular songs, which are
//! whole songs with their own beginnings and endings, and the Ballroom
//! excerpts), and like there they only measure: nothing is taught on
//! them. Each is heard by the whole analyzer, as the app would hear it:
//!
//! - **alone**: a song from beginning to end. Nothing should be told but
//!   its beginning.
//! - **plays on**: a song's last minute, then the next song from its
//!   first sound, with a quarter of a second of silence between at most.
//! - **faded**: the same, the one fading out over six seconds as the
//!   other fades in.
//! - **skipped**: a minute from the middle of a song, cut off for the
//!   next song's beginning.
//! - **cut**: one excerpt straight after another (the Ballroom set has
//!   no beginnings or endings to go by); of the whole songs, a minute
//!   from the middle of one cut off for the middle of the next.
//! - **sought**: thirty seconds of a song, then thirty from much later in
//!   it. The same song: nothing should be told.
//! - **paused**: thirty seconds of a song, three of silence, and the song
//!   goes on from where it was. Nothing should be told either.
//!
//! For each: of how many changes a song was told (from a second before
//! the change to ten after it; for a fade, counted from its middle), how
//! long after the change (the middle one of those told), and how many
//! songs were told that were not there, a minute of music; and how well
//! the count shown follows the marked beats of the new song in its first
//! ten seconds (the F-measure, as in real.rs: from the change, or for a
//! song alone from its beginning). Every other piece is left out, as in
//! real.rs: `BUTTERCANDY_HELD` set hears those.
//!
//! Below a line `-- new --`, more of the same: how late the changes told
//! were (the middle one and nine in ten), how far from the change the song
//! was said to have begun, songs told where none is an hour, and of the
//! song that begins (after the change, or alone): how long until the count
//! shown is its beats, how many of its marked beats in its first ten
//! seconds the count has at their place in the bar, and how often the kind
//! of part shown is the one marked in its first thirty (the RWC songs).
//! Then the beats F over the ways one song follows another, and how late
//! their changes were told.
//!
//! - `BUTTERCANDY_KINDS=plays-on,cut` hears those ways alone.
//! - `BUTTERCANDY_TELL` has the test tell of the changes, where it knows
//!   them (see `Tell`): `truth+<s>`, `fresh+<s>`, `fresh`, `fresh-<s>` or
//!   `fresh@<file>`.
//! - `BUTTERCANDY_DUMP=<dir>` writes what each stream was heard by, for
//!   sums done outside the test (see `dumped`).
//! - `BUTTERCANDY_EACH` prints a line for each stream.
//! - `BUTTERCANDY_FPS=<rate>` hears as a display of that rate would, a
//!   frame at a time (unset, a hundredth of a second at a time).
//! - `BUTTERCANDY_REPLAY=1` hears a told song again from where it began
//!   (again.rs).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::again;
use super::analysis::Analysis;
use super::band::{RATE, Rng};
use super::capture;
use super::judge;
use super::looks::Look;
use super::player;
use super::real::{self, each};
use super::ring::Tap;
use super::scores;
use super::teach;

/// How loud counts as sound, where a song's first and last are looked for.
pub(super) const SOUND: f32 = 1e-3;
/// How long before a change and after it a song told counts as that one.
pub(super) const EARLY: f64 = 1.0;
pub(super) const WITHIN: f64 = 10.0;

pub(super) fn seconds(frames: usize) -> f64 {
    frames as f64 / RATE as f64
}

pub(super) fn frames(seconds: f64) -> usize {
    (seconds * RATE as f64) as usize
}

/// A recording (stereo), from one frame to another.
pub(super) fn cut(audio: &[f32], from: usize, to: usize) -> &[f32] {
    let last = audio.len() / 2;
    let from = from.min(last);
    &audio[2 * from..2 * to.clamp(from, last)]
}

/// Where a recording's first sound is, and where its last ends, in frames.
pub(super) fn sounds(audio: &[f32]) -> (usize, usize) {
    let loud = |frame: &[f32; 2]| frame[0].abs().max(frame[1].abs()) > SOUND;
    let frames = audio.as_chunks::<2>().0;
    let first = frames.iter().position(loud).unwrap_or(0);
    let last = frames.iter().rposition(loud).map_or(audio.len() / 2, |i| i + 1);
    (first, last)
}

/// What is heard, and where in it a song begins (seconds); or, for one
/// song sought through, where it was sought.
pub(super) struct Heard {
    pub audio: Vec<f32>,
    pub changes: Vec<f64>,
    pub sought: Vec<f64>,
    /// For each change, where the song after it is heard: a moment `t`
    /// seconds into that song (as its marks count) is heard at `t` and
    /// this.
    pub shift: Vec<f64>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum How {
    Alone,
    PlaysOn,
    Faded,
    Skipped,
    Cut,
    Sought,
    Paused,
}

pub(super) const FADE: f64 = 6.0;

impl How {
    /// Every way but a song alone: the ways one stretch of music follows
    /// another.
    pub const JOINED: [How; 6] = [
        How::PlaysOn,
        How::Faded,
        How::Skipped,
        How::Cut,
        How::Sought,
        How::Paused,
    ];

    pub fn name(self) -> &'static str {
        match self {
            How::Alone => "alone",
            How::PlaysOn => "plays on",
            How::Faded => "faded",
            How::Skipped => "skipped",
            How::Cut => "cut",
            How::Sought => "sought",
            How::Paused => "paused",
        }
    }
}

/// One song after another, as `how` has it.
pub(super) fn heard(how: How, a: &[f32], b: &[f32]) -> Heard {
    let (a_first, a_last) = sounds(a);
    let (b_first, _) = sounds(b);
    let quarter = frames(0.25);
    let mut out = Heard {
        audio: Vec::new(),
        changes: Vec::new(),
        sought: Vec::new(),
        shift: Vec::new(),
    };
    match how {
        How::Alone => out.audio.extend_from_slice(a),
        How::PlaysOn => {
            // The song's own last minute, with no more of the silence
            // after it than a quarter of a second, and none of the
            // silence before the next.
            let to = (a_last + quarter).min(a.len() / 2);
            out.audio
                .extend_from_slice(cut(a, a_last.saturating_sub(frames(60.0)), to));
            out.changes.push(seconds(out.audio.len() / 2));
            out.shift.push(seconds(out.audio.len() / 2) - seconds(b_first));
            out.audio.extend_from_slice(cut(b, b_first, b_first + frames(30.0)));
        }
        How::Faded => {
            let fade = frames(FADE);
            out.audio
                .extend_from_slice(cut(a, a_last.saturating_sub(frames(60.0)), a_last));
            let start = (out.audio.len() / 2).saturating_sub(fade);
            let next = cut(b, b_first, b_first + frames(30.0) + fade);
            for (i, frame) in next.as_chunks::<2>().0.iter().enumerate() {
                let turn = (i as f32 / fade as f32).min(1.0) * std::f32::consts::FRAC_PI_2;
                let at = 2 * (start + i);
                if at + 1 < out.audio.len() {
                    out.audio[at] = out.audio[at] * turn.cos() + frame[0] * turn.sin();
                    out.audio[at + 1] = out.audio[at + 1] * turn.cos() + frame[1] * turn.sin();
                } else {
                    out.audio.extend_from_slice(frame);
                }
            }
            out.changes.push(seconds(start) + FADE / 2.0);
            out.shift.push(seconds(start) - seconds(b_first));
        }
        How::Skipped => {
            // (From forty seconds in, or as near that as the song is long.)
            let from = frames(40.0).min((a.len() / 2).saturating_sub(frames(60.0)));
            out.audio.extend_from_slice(cut(a, from, from + frames(60.0)));
            out.changes.push(seconds(out.audio.len() / 2));
            out.shift.push(seconds(out.audio.len() / 2) - seconds(b_first));
            out.audio.extend_from_slice(cut(b, b_first, b_first + frames(30.0)));
        }
        // (An excerpt is heard whole; of a whole song, a minute from forty
        // seconds in, and then the other from its middle.)
        How::Cut if seconds(a.len() / 2) < 90.0 => {
            out.audio.extend_from_slice(a);
            out.changes.push(seconds(out.audio.len() / 2));
            out.shift.push(seconds(out.audio.len() / 2));
            out.audio.extend_from_slice(b);
        }
        How::Cut => {
            let from = frames(40.0).min((a.len() / 2).saturating_sub(frames(60.0)));
            out.audio.extend_from_slice(cut(a, from, from + frames(60.0)));
            out.changes.push(seconds(out.audio.len() / 2));
            let middle = b.len() / 4;
            out.shift.push(seconds(out.audio.len() / 2) - seconds(middle));
            out.audio.extend_from_slice(cut(b, middle, middle + frames(30.0)));
        }
        How::Paused => {
            let span = a_last.saturating_sub(a_first);
            let (one, two) = (a_first + span / 4, a_first + span / 4 + frames(30.0));
            out.audio.extend_from_slice(cut(a, one, two));
            out.audio.resize(out.audio.len() + 2 * frames(3.0), 0.0);
            out.sought.push(seconds(out.audio.len() / 2));
            out.audio
                .extend_from_slice(cut(a, two, (two + frames(30.0)).min(a_last)));
        }
        How::Sought => {
            // Thirty seconds from a quarter of the way in, then thirty
            // from three quarters.
            let span = a_last.saturating_sub(a_first);
            let (one, two) = (a_first + span / 4, a_first + 3 * span / 4);
            out.audio.extend_from_slice(cut(a, one, one + frames(30.0)));
            out.sought.push(seconds(out.audio.len() / 2));
            out.audio
                .extend_from_slice(cut(a, two, (two + frames(30.0)).min(a_last)));
        }
    }
    out
}

/// Some minutes of music as it comes when songs are played, skipped and
/// sought through: `long` seconds of it, the songs `song` gives (by
/// number, below `count`; `None` for one that cannot be read) following
/// each other in ways picked at random. Half the pieces run to their
/// song's end, and the next then plays on or fades in; the others are
/// broken off, and what follows is another song (skipped to, cut to, faded
/// to) or the same one (sought through, or paused and gone on with).
pub(super) fn mixed(long: f64, count: usize, rng: &mut Rng, mut song: impl FnMut(usize) -> Option<Vec<f32>>) -> Mixed {
    let total = frames(long);
    let mut out = Mixed::default();
    let between = |rng: &mut Rng, lo: f64, hi: f64| frames(lo + (hi - lo) * rng.unit() as f64);
    let mut another = |rng: &mut Rng, but: usize| {
        for _ in 0..50 {
            let which = rng.below(count);
            if which != but
                && let Some(audio) = song(which)
            {
                let (first, last) = sounds(&audio);
                if last > first + frames(20.0) {
                    return Some((which, audio, first, last));
                }
            }
        }
        None
    };
    // The song playing, where its sound begins and ends, and where in it
    // the music has got to; whether the last piece ran to its end; and
    // how the piece to come follows it (alone: it is the first).
    let (mut which, mut audio, mut first, mut last) = (usize::MAX, Vec::new(), 0, 0);
    let (mut at, mut ran_out) = (0, false);
    while out.audio.len() / 2 < total {
        let mut how = match (out.audio.is_empty(), ran_out, rng.unit()) {
            (true, ..) => How::Alone,
            (_, true, p) if p < 0.6 => How::PlaysOn,
            (_, true, _) => How::Faded,
            (_, false, p) if p < 0.3 => How::Skipped,
            (_, false, p) if p < 0.5 => How::Faded,
            (_, false, p) if p < 0.7 => How::Cut,
            (_, false, p) if p < 0.85 => How::Sought,
            (_, false, _) => How::Paused,
        };
        if how == How::Sought && last - first < frames(60.0) {
            how = How::Skipped;
        }
        let was = at;
        if !matches!(how, How::Sought | How::Paused) {
            let Some(next) = another(rng, which) else {
                break;
            };
            (which, audio, first, last) = next;
        }
        // From where in the song the piece is taken, and to where.
        let span = last - first;
        let anywhere = |rng: &mut Rng| first + rng.below(span.saturating_sub(frames(15.0)).max(1));
        at = match how {
            How::PlaysOn | How::Skipped => first,
            How::Faded if rng.unit() < 0.8 => first,
            How::Paused => was,
            How::Alone if rng.unit() < 0.3 => first,
            How::Sought => loop {
                let to = anywhere(rng);
                if to.abs_diff(was) > frames(20.0) {
                    break to;
                }
            },
            _ => anywhere(rng),
        };
        let runs_out = rng.unit() < 0.5;
        if runs_out && matches!(how, How::Alone | How::Cut | How::Sought) {
            at = at.max(last.saturating_sub(between(rng, 20.0, 150.0)));
        }
        // (A song that runs out is heard to the end of its sound, and a
        // quarter of a second of whatever silence follows it.)
        let end = if runs_out {
            (last + frames(0.25)).min(audio.len() / 2)
        } else {
            (at + between(rng, 15.0, 90.0)).min(last)
        };
        if end < at + frames(1.0) {
            // (Paused at its very end: what follows is another song.)
            ran_out = true;
            continue;
        }
        let piece = cut(&audio, at, end);
        (at, ran_out) = (end, end >= last);
        // How it follows what was playing.
        let silence = |out: &mut Mixed, gap: usize| out.audio.resize(out.audio.len() + 2 * gap, 0.0);
        let now = |out: &Mixed| seconds(out.audio.len() / 2);
        match how {
            How::Alone => {}
            How::PlaysOn => {
                if rng.unit() < 0.5 {
                    silence(&mut out, between(rng, 0.0, 1.5));
                }
                out.changes.push(now(&out));
            }
            How::Skipped | How::Cut => {
                if rng.unit() < 0.25 {
                    silence(&mut out, between(rng, 0.3, 4.0));
                }
                out.changes.push(now(&out));
            }
            How::Sought => out.sought.push(now(&out)),
            How::Paused => {
                silence(&mut out, between(rng, 0.5, 8.0));
                out.sought.push(now(&out));
            }
            How::Faded => {
                // (No longer than half of what has played since the last
                // change, nor than a quarter of the piece.)
                let since = [out.changes.last(), out.sought.last(), out.fades.last().map(|f| &f.1)]
                    .into_iter()
                    .flatten()
                    .fold(0.0, |a: f64, b| a.max(*b));
                let fade = between(rng, 1.0, 12.0)
                    .min(piece.len() / 8)
                    .min(frames(now(&out) - since) / 2);
                let start = out.audio.len() / 2 - fade;
                for (i, frame) in piece.as_chunks::<2>().0.iter().take(fade).enumerate() {
                    let turn = (i as f32 / fade.max(1) as f32) * std::f32::consts::FRAC_PI_2;
                    let to = 2 * (start + i);
                    out.audio[to] = out.audio[to] * turn.cos() + frame[0] * turn.sin();
                    out.audio[to + 1] = out.audio[to + 1] * turn.cos() + frame[1] * turn.sin();
                }
                out.fades.push((seconds(start), now(&out)));
                out.audio.extend_from_slice(&piece[2 * fade..]);
                continue;
            }
        }
        out.audio.extend_from_slice(piece);
    }
    out.audio.truncate(2 * total);
    let length = seconds(out.audio.len() / 2);
    out.changes.retain(|t| *t < length);
    out.sought.retain(|t| *t < length);
    out.fades.retain(|f| f.1 < length);
    out
}

/// What `mixed` lays out: the sound, and where in it (seconds) a song
/// takes over at once, where one fades in (from, to), and where the same
/// song goes on from another place or after a silence.
#[derive(Default)]
pub(super) struct Mixed {
    pub audio: Vec<f32>,
    pub changes: Vec<f64>,
    pub fades: Vec<(f64, f64)>,
    pub sought: Vec<f64>,
}

/// Who tells of a change of song as the music is heard
/// (`BUTTERCANDY_TELL`). The test's own word, given where it knows a song
/// begins, measures what is lost where one follows another: by telling of
/// it late, and by hearing the new song slowly once it is told.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Tell {
    /// The analyzer as the app has it (`BUTTERCANDY_TELL` unset).
    Ear,
    /// `truth+<s>`: neither the mind nor the grid's tempo rule tells of a
    /// song, and the analyzer is told of each change `s` seconds after it,
    /// as the mind's word is taken.
    Truth(f64),
    /// `fresh+<s>`: as `truth+<s>`, but from `s` seconds after the change
    /// on, the count shown is that of an analyzer that has heard the new
    /// song from the change, as if it had begun alone. Hearing a song again
    /// from its beginning once it is told can give no more, told that late.
    Fresh(f64),
    /// `fresh`: the analyzer as the app has it, and once it tells of the
    /// change, the count of one that has heard the new song from the change
    /// (`fresh-<s>`: from `s` seconds before the tell).
    FreshWhenHeard(Option<f64>),
    /// `fresh@<file>`: as `fresh`, but heard afresh from where the file
    /// says the song began, for each stream and tell (`STARTS`); none
    /// where it says `none`, or where the pulse net began again after a
    /// silence from a second before that on (it has heard the new song
    /// from its first sound).
    FreshFrom,
}

/// Where a song told is to be heard afresh from (`fresh@<file>`), by
/// stream: each tell, and the start or none. A line a tell: the stream's
/// name, the tell (seconds), and the start or `none`.
static STARTS: std::sync::OnceLock<Starts> = std::sync::OnceLock::new();
type Starts = HashMap<String, Vec<(f64, Option<f64>)>>;

fn starts(text: &str) -> Starts {
    let mut out = Starts::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let words: Vec<&str> = line.split('\t').collect();
        let number = |w: &str| w.parse::<f64>().unwrap_or_else(|_| panic!("a start: {line}"));
        assert!(words.len() == 3, "a start: {line}");
        let start = (words[2] != "none").then(|| number(words[2]));
        out.entry(words[0].to_string())
            .or_default()
            .push((number(words[1]), start));
    }
    out
}

impl Tell {
    fn asked(asked: &str) -> Tell {
        let seconds = |before: &str| {
            asked.strip_prefix(before).map(|s| {
                s.parse::<f64>()
                    .unwrap_or_else(|_| panic!("BUTTERCANDY_TELL={asked}: how many seconds?"))
            })
        };
        if let Some(path) = asked.strip_prefix("fresh@") {
            let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
            let _ = STARTS.set(starts(&text));
            return Tell::FreshFrom;
        }
        match asked {
            "" => Tell::Ear,
            "fresh" => Tell::FreshWhenHeard(None),
            _ => seconds("truth+")
                .map(Tell::Truth)
                .or_else(|| seconds("fresh+").map(Tell::Fresh))
                .or_else(|| seconds("fresh-").map(|s| Tell::FreshWhenHeard(Some(s))))
                .unwrap_or_else(|| {
                    panic!("BUTTERCANDY_TELL={asked}: truth+<s>, fresh+<s>, fresh, fresh-<s> or fresh@<file>")
                }),
        }
    }

    /// Whether the analyzer tells of songs itself, as the app's does.
    fn by_ear(self) -> bool {
        matches!(self, Tell::Ear | Tell::FreshWhenHeard(_) | Tell::FreshFrom)
    }
}

/// What came of hearing a stream.
#[derive(Default)]
struct Hearing {
    /// When a song was told (seconds), and when it was then said to have
    /// begun: the form's count of how long the song has played, back from
    /// the tell.
    tells: Vec<(f64, f64)>,
    /// Where the count shown passed a whole number (the crossing put
    /// between the two moments, as real.rs counts its beats).
    beats: Vec<f64>,
    /// What was shown, each hundredth of a second.
    frames: Vec<judge::Frame>,
    /// Each time the mind thought: when, and how sure it was that another
    /// song had begun.
    thoughts: Vec<(f64, f32)>,
    /// What it heard by, where that is kept.
    looks: Vec<Look>,
    /// Where the music sounded again after a silence that the grid hears
    /// afresh after (and the pulse net with it).
    restarts: Vec<f64>,
}

/// Hear `audio` as the app would, a hundredth of a second at a time (or a
/// display's frame at a time, `BUTTERCANDY_FPS`): by the analyzer as the
/// app has it (`by_ear`), or by one that tells of no song itself and is
/// told of one where `told` says (when, and when the song began).
fn hear(audio: &[f32], by_ear: bool, told: &[(f64, f64)], keep_looks: bool) -> Hearing {
    // (As the app hears: the mind tells of songs, and the grid where the
    // tempo and the sound change. `BUTTERCANDY_MIND=0` hears without the
    // mind, by the grid's own rules alone, `BUTTERCANDY_MIND=both` by the
    // mind and all of those rules together, and `BUTTERCANDY_MIND=alone`
    // by the mind alone.)
    let mut a = match (by_ear, std::env::var("BUTTERCANDY_MIND").as_deref()) {
        (false, _) => Analysis::new().told_by_the_test(),
        (_, Ok("0")) => Analysis::new(),
        (_, Ok("both")) => Analysis::new().mindful().telling_both(),
        (_, Ok("alone")) => Analysis::new().mindful().telling_alone(),
        _ => Analysis::new().mindful(),
    };
    if keep_looks {
        a.looks = Some(Vec::new());
    }
    let mut out = Hearing::default();
    let (mut songs, mut count, mut thoughts) = (a.form.songs, a.grid.beats(), 0);
    let mut silences = a.grid.silences();
    let mut to_tell = told.iter().peekable();
    let fps = std::env::var("BUTTERCANDY_FPS").ok().and_then(|r| r.parse().ok());
    // (After each update, `t` seconds into the music and `step` after the
    // one before.)
    let mut look = |a: &mut Analysis, t: f64, step: f64| {
        if a.grid.silences() != silences {
            silences = a.grid.silences();
            out.restarts.push(t);
        }
        if a.form.songs > songs {
            songs = a.form.songs;
            out.tells.push((t, t - a.form.song_for as f64));
        }
        let now = a.grid.beats();
        if now.floor() > count.floor() {
            let f = (now.floor() - count) / (now - count).max(1e-9);
            out.beats.push(t - step + step * f);
        }
        count = now;
        out.frames.push(frame(t, a));
        if let Some(mind) = a.mind()
            && mind.thoughts != thoughts
        {
            thoughts = mind.thoughts;
            out.thoughts.push((t, mind.answers[0]));
        }
        // (The test's word, once it is due, is taken with the next sound.)
        if let Some(&(_, began)) = to_tell.next_if(|told| t >= told.0) {
            a.tell_another_song((t - began) as f32);
        }
    };
    // (Through the capture condition `BUTTERCANDY_CAPTURE` names, if it
    // names one: `t` is then how far into the music the analyzer has been
    // given.)
    if let Some(c) = capture::from_env() {
        let mut before = 0.0;
        capture::hand_over(&c, audio, RATE, &mut a, fps.unwrap_or(100.0), |a, t| {
            look(a, t, t - before);
            before = t;
        });
    } else {
        let tap = Tap::new();
        let mut played = 0;
        for Paced { until, t, dt, step } in paced(audio.len() / 2, fps) {
            tap.push_interleaved(&audio[played * 2..until * 2], 2);
            played = until;
            a.update(Some(&tap), dt);
            look(&mut a, t, step);
        }
    }
    out.looks = a.looks.take().unwrap_or_default();
    out
}

/// A frame heard: the sample it ends at, its time, the time the analyzer
/// is told passed, and the time it covers.
#[derive(Clone, Copy, Debug)]
struct Paced {
    until: usize,
    t: f64,
    dt: f32,
    step: f64,
}

/// The frames `total` samples are heard in: a hundredth of a second each
/// (the last as long as is left), or with `fps` a display's frame each,
/// whole samples each and none lost over the run, as judge.rs plays.
fn paced(total: usize, fps: Option<f32>) -> impl Iterator<Item = Paced> {
    let mut played = 0;
    (0usize..).map_while(move |i| {
        let frame = match fps {
            None => Paced {
                until: (played + RATE as usize / 100).min(total),
                t: (i + 1) as f64 * 0.01,
                dt: 0.01,
                step: 0.01,
            },
            Some(fps) => {
                let until = ((i + 1) as f64 * RATE as f64 / fps as f64).round() as usize;
                Paced {
                    until,
                    t: until as f64 / RATE as f64,
                    dt: 1.0 / fps,
                    step: until.saturating_sub(played) as f64 / RATE as f64,
                }
            }
        };
        if played >= total || frame.until > total {
            return None;
        }
        played = frame.until;
        Some(frame)
    })
}

/// What `a` shows at `t`, as judge.rs keeps it: as much of it as is scored
/// here.
pub(super) fn frame(t: f64, a: &Analysis) -> judge::Frame {
    judge::Frame {
        t,
        beats: a.grid.beats(),
        first: a.grid.first(),
        meter: a.grid.meter(),
        kind: a.form.kind,
        kind_sure: a.form.kind_sure,
        ..Default::default()
    }
}

/// How near after the last beat counted one counted by another hearing
/// is taken for the same.
const SAME_BEAT: f64 = 0.1;

/// `one`, with what is shown from `at` on taken from `other`, which
/// began to hear `from` seconds into the stream.
fn spliced(mut one: Hearing, other: Hearing, from: f64, at: f64) -> Hearing {
    one.frames.retain(|f| f.t < at);
    one.frames.extend(
        other
            .frames
            .into_iter()
            .map(|f| judge::Frame { t: f.t + from, ..f })
            .filter(|f| f.t >= at),
    );
    one.beats.retain(|&t| t < at);
    let last = one.beats.last().copied().unwrap_or(f64::MIN);
    one.beats.extend(
        other
            .beats
            .into_iter()
            .map(|t| t + from)
            .filter(|&t| t >= at && t > last + SAME_BEAT),
    );
    one
}

/// What was shown at `t` (the first moment kept from then on).
pub(super) fn shown(frames: &[judge::Frame], t: f64) -> Option<&judge::Frame> {
    frames.get(frames.partition_point(|f| f.t < t - 0.005))
}

/// The F-measure of the beats counted against the marked ones, from
/// `from` for ten seconds.
pub(super) fn early(marked: &[f64], counted: &[f64], from: f64) -> f64 {
    let within = |list: &[f64]| -> Vec<f64> {
        list.iter()
            .copied()
            .filter(|&t| t >= from && t < from + WITHIN)
            .collect()
    };
    super::judge::f_measure(&within(marked), &within(counted), 0.07)
}

/// What came of one hearing: for each change, how long after it a song
/// was told (if one was); how many songs were told that were not there
/// (the first sound of all is a song beginning: the first song told
/// within `WITHIN` of it is that one, and is not counted);
/// how many were told where a song was only sought through; minutes.
pub(super) struct Came {
    pub(super) told: Vec<Option<f64>>,
    pub(super) wrong: usize,
    pub(super) at_seek: usize,
    pub(super) minutes: f64,
    /// How well the count shown follows the new song's first ten seconds
    /// (see `early`): after the change, or a song heard alone from its
    /// beginning; none where the same song goes on.
    beats: Option<f64>,
    /// For each change told, how far from it the song was said to have
    /// begun (seconds, later the more).
    dated: Vec<Option<f64>>,
    /// More of the new song, where `beats` is.
    new: Option<New>,
}

/// Of the song that begins in a stream, after the change or heard alone.
struct New {
    /// How long after it begins the beats counted are its own (`caught`):
    /// none, not while it is heard.
    caught: Option<f64>,
    /// Its marked beats in its first ten seconds, and of those how many
    /// the count shown had at their place in the bar (`bars`).
    bars: [usize; 2],
    /// The kind of part shown in its first thirty seconds against the
    /// marks (`real::kinds_of`: moments marked, right, named, named right).
    kinds: [usize; 4],
}

/// What came of hearing a stream, the song `pieces[0]` heard first and
/// `pieces[1]` after it, with songs told as `tell` says; and what it was
/// heard by written to `dump` (the folder, and the stream's name).
fn came(heard: &Heard, how: How, pieces: [&Piece; 2], tell: Tell, stream: &str, dump: Option<&Path>) -> Came {
    let audio = &heard.audio;
    let told: Vec<(f64, f64)> = match tell {
        Tell::Truth(s) => heard.changes.iter().map(|&at| (at + s, at)).collect(),
        _ => Vec::new(),
    };
    let mut hearing = hear(audio, tell.by_ear(), &told, dump.is_some());
    // (The new song heard afresh: from where, and shown from when.)
    let afresh = heard.changes.first().and_then(|&change| match tell {
        Tell::Fresh(s) => {
            hearing.tells.push((change + s, change));
            hearing.tells.sort_by(|a, b| a.0.total_cmp(&b.0));
            Some((change, change + s))
        }
        Tell::FreshWhenHeard(back) => hearing
            .tells
            .iter_mut()
            .find(|tell| tell.0 >= change - EARLY && tell.0 < change + WITHIN)
            .map(|tell| {
                tell.1 = back.map_or(change.min(tell.0), |back| (tell.0 - back).max(0.0));
                (tell.1, tell.0)
            }),
        Tell::FreshFrom => {
            let tell = hearing
                .tells
                .iter_mut()
                .find(|tell| tell.0 >= change - EARLY && tell.0 < change + WITHIN)?;
            let start = STARTS
                .get()?
                .get(stream)?
                .iter()
                .find(|(at, _)| (at - tell.0).abs() < 0.02)?
                .1?;
            if hearing.restarts.iter().any(|&r| r >= start - 1.0 && r <= tell.0) {
                return None;
            }
            tell.1 = start;
            Some((start, tell.0))
        }
        _ => None,
    });
    if let Some((from, at)) = afresh {
        let start = frames(from);
        let other = hear(cut(audio, start, audio.len() / 2), false, &[], false);
        hearing = spliced(hearing, other, seconds(start), at);
    }
    if let Some(dir) = dump {
        dumped(dir, stream, heard, how, &hearing);
    }
    let counted = &hearing.beats;
    let beats = match (heard.changes.first(), heard.shift.first()) {
        (Some(&at), Some(&shift)) => {
            let after: Vec<f64> = pieces[1].beats.iter().map(|t| t + shift).collect();
            Some(early(&after, counted, at))
        }
        _ if heard.sought.is_empty() => Some(early(&pieces[0].beats, counted, 0.0)),
        _ => None,
    };
    let first = seconds(sounds(audio).0);
    let mut told = vec![None; heard.changes.len()];
    let mut dated = vec![None; heard.changes.len()];
    let (mut wrong, mut at_seek, mut begun) = (0, 0, false);
    for &(at, began) in &hearing.tells {
        let near = |to: &f64| at >= to - EARLY && at < to + WITHIN;
        if let Some(i) = heard.changes.iter().position(near) {
            if told[i].is_none() {
                told[i] = Some(at - heard.changes[i]);
                dated[i] = Some(began - heard.changes[i]);
            }
        } else if heard.sought.iter().any(near) {
            at_seek += 1;
        } else if !begun && at < first + WITHIN {
            begun = true;
        } else {
            wrong += 1;
        }
    }
    // The song that begins, where its marks fall in the stream, and from
    // when it is followed.
    let song = match (heard.changes.first(), heard.shift.first()) {
        (Some(&from), Some(&shift)) => Some((pieces[1], shift, from)),
        _ if heard.sought.is_empty() => Some((pieces[0], 0.0, 0.0)),
        _ => None,
    };
    let length = seconds(audio.len() / 2);
    let new = song.map(|(piece, shift, from)| {
        let marked: Vec<f64> = piece
            .beats
            .iter()
            .map(|t| t + shift)
            .filter(|&t| t >= from && t < length)
            .collect();
        let sections: Vec<(f64, String)> = piece
            .sections
            .iter()
            .map(|(at, what)| (at + shift - from, what.clone()))
            .collect();
        New {
            caught: caught(&marked, counted, from),
            bars: bars(piece, shift, from, &hearing.frames),
            kinds: real::kinds_of(&sections, KINDS_FOR.min(length - from), |at| {
                shown(&hearing.frames, from + at).map_or((0, 0.0), |f| (f.kind, f.kind_sure))
            }),
        }
    });
    Came {
        told,
        wrong,
        at_seek,
        minutes: length / 60.0,
        beats,
        dated,
        new,
    }
}

/// How long of a new song the kind of part shown is scored.
const KINDS_FOR: f64 = 30.0;

/// How long after `from` the beats counted are the marked ones: the first
/// five seconds (from a half second on from `from`) in which eight in ten
/// are, at the level counted or at twice or half it, as in real.rs
/// (`after_another`). None, if not before the marks end.
fn caught(marked: &[f64], counted: &[f64], from: f64) -> Option<f64> {
    let within =
        |list: &[f64], at: f64| -> Vec<f64> { list.iter().copied().filter(|&t| t >= at && t < at + 5.0).collect() };
    let end = marked.last().copied().unwrap_or(0.0);
    (0..)
        .map(|k| from + k as f64 * 0.5)
        .take_while(|&at| at + 5.0 <= end)
        .find(|&at| {
            let (truth, heard) = (within(marked, at), within(counted, at));
            let mut doubled = Vec::new();
            for w in heard.windows(2) {
                doubled.extend([w[0], 0.5 * (w[0] + w[1])]);
            }
            let halves = [0, 1].map(|k| heard.iter().copied().skip(k).step_by(2).collect::<Vec<f64>>());
            [&heard, &doubled, &halves[0], &halves[1]]
                .into_iter()
                .any(|h| judge::f_measure(&truth, h, 0.07) >= 0.8)
        })
        .map(|at| at - from)
}

/// Whether the count shown is on a beat (within a quarter of one), and that
/// the beat `count` (from 1) of a bar of `meter` (as `early_bars` in real.rs
/// counts).
pub(super) fn in_place(shown: &judge::Frame, count: usize, meter: usize) -> bool {
    let n = shown.beats.round();
    (shown.beats - n).abs() <= 0.25
        && shown.meter == meter
        && (n as i64 - shown.first as i64).rem_euclid(meter as i64) as usize == count - 1
}

/// Of a song's marked beats in its first ten seconds (from `from`, its
/// marks falling `shift` later in the stream), how many, and at how many
/// the count shown was at their place in the bar.
fn bars(piece: &Piece, shift: f64, from: f64, frames: &[judge::Frame]) -> [usize; 2] {
    let mut out = [0; 2];
    let meter = piece.meter;
    if meter < 2 {
        return out;
    }
    for (&t, &count) in piece.beats.iter().zip(&piece.counts) {
        let t = t + shift;
        if t < from || t >= from + WITHIN || count == 0 {
            continue;
        }
        let Some(f) = shown(frames, t) else {
            continue;
        };
        out[0] += 1;
        out[1] += in_place(f, count, meter) as usize;
    }
    out
}

/// Write what a stream was heard by, for sums done outside the test: its
/// looks (`<name>.looks`, as teach.rs writes them), and a line each
/// (`<name>.tsv`, words parted by tabs) for how it was laid (`kind`; its
/// first `sound` and its `end`; each `change`, and how much later than in
/// its own recording the song after it is heard; each `seek` or `pause`),
/// each `tell` (when, and from when the song was said to have begun) and
/// each time the mind thought (`think`: when, and how sure it was that
/// another song had begun). Seconds into the stream.
fn dumped(dir: &Path, name: &str, heard: &Heard, how: How, hearing: &Hearing) {
    use std::fmt::Write;
    std::fs::create_dir_all(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let looks = dir.join(format!("{name}.looks"));
    std::fs::write(&looks, teach::written(&hearing.looks, RATE)).unwrap_or_else(|e| panic!("{}: {e}", looks.display()));
    let mut text = String::new();
    writeln!(text, "kind\t{}", how.name()).unwrap();
    writeln!(text, "sound\t{:.3}", seconds(sounds(&heard.audio).0)).unwrap();
    writeln!(text, "end\t{:.3}", seconds(heard.audio.len() / 2)).unwrap();
    for (at, shift) in heard.changes.iter().zip(&heard.shift) {
        writeln!(text, "change\t{at:.3}\t{shift:.3}").unwrap();
    }
    for at in &heard.sought {
        writeln!(text, "{}\t{at:.3}", if how == How::Paused { "pause" } else { "seek" }).unwrap();
    }
    for (at, began) in &hearing.tells {
        writeln!(text, "tell\t{at:.2}\t{began:.3}").unwrap();
    }
    for (at, sure) in &hearing.thoughts {
        writeln!(text, "think\t{at:.2}\t{sure:.6}").unwrap();
    }
    let lines = dir.join(format!("{name}.tsv"));
    std::fs::write(&lines, text).unwrap_or_else(|e| panic!("{}: {e}", lines.display()));
}

/// A recording heard here.
pub(super) struct Piece {
    pub(super) name: String,
    pub(super) path: PathBuf,
    /// Its marked beats, and which beat of its bar each is (1 its first; 0
    /// where the marks do not say).
    pub(super) beats: Vec<f64>,
    pub(super) counts: Vec<usize>,
    /// Beats to its bar: the most the marks count to.
    pub(super) meter: usize,
    /// Its marked sections, from when and what (of the RWC songs).
    pub(super) sections: Vec<(f64, String)>,
}

/// The recordings of a set that are heard here (every other one, as in
/// real.rs): each one's name, where it is, and its marked beats.
pub(super) fn set(name: &str, held: usize) -> Vec<(String, PathBuf, Vec<f64>)> {
    // (A beat to a line, its time the first number on it.)
    let beats = |marks: &PathBuf| -> Vec<f64> {
        std::fs::read_to_string(marks)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.split([';', ',', ' ', '\t']).find(|w| !w.is_empty())?.parse().ok())
            .collect()
    };
    let all: Vec<(String, PathBuf, Vec<f64>)> = match name {
        "rwc-p" => real::rwc()
            .into_iter()
            .map(|(name, audio, marks)| (name, audio, beats(&marks[0])))
            .collect(),
        _ => real::ballroom()
            .into_iter()
            .map(|(_, name, audio, marks)| (name, audio, beats(&marks)))
            .collect(),
    };
    all.into_iter()
        .enumerate()
        .filter(|(i, _)| i % 2 == held)
        .map(|(_, piece)| piece)
        .collect()
}

/// The same recordings, with all that is marked of each.
pub(super) fn pieces(name: &str, held: usize) -> Vec<Piece> {
    let read = |path: &PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    // (Where the beats of each are marked, and its sections.)
    let marks: Vec<(PathBuf, Option<PathBuf>)> = match name {
        "rwc-p" => real::rwc()
            .into_iter()
            .map(|(_, _, [beats, sections, _])| (beats, Some(sections)))
            .collect(),
        _ => real::ballroom()
            .into_iter()
            .map(|(_, _, _, beats)| (beats, None))
            .collect(),
    };
    set(name, held)
        .into_iter()
        .zip(marks.into_iter().skip(held).step_by(2))
        .map(|((name, path, beats), (marks, sections))| {
            // (Which beat of its bar each is comes after its time.)
            let counts: Vec<usize> = read(&marks)
                .lines()
                .filter_map(|line| {
                    let mut words = line.split([';', ',', ' ', '\t']).filter(|w| !w.is_empty());
                    words.next()?.parse::<f64>().ok()?;
                    Some(words.next().and_then(|w| w.parse().ok()).unwrap_or(0))
                })
                .collect();
            assert_eq!(counts.len(), beats.len(), "{name}");
            Piece {
                name,
                path,
                beats,
                meter: counts.iter().copied().max().unwrap_or(0),
                counts,
                sections: sections.map_or(Vec::new(), |path| real::marked_sections(&read(&path))),
            }
        })
        .collect()
}

#[test]
#[ignore = "needs the recordings; prints a table"]
fn song_changes() {
    let held = std::env::var("BUTTERCANDY_HELD").is_ok() as usize;
    let only = std::env::var("BUTTERCANDY_SETS").unwrap_or_default();
    let kinds = std::env::var("BUTTERCANDY_KINDS").unwrap_or_default();
    let tell = Tell::asked(&std::env::var("BUTTERCANDY_TELL").unwrap_or_default());
    let dump = std::env::var_os("BUTTERCANDY_DUMP").map(PathBuf::from);
    assert!(
        dump.is_none() || tell == Tell::Ear,
        "BUTTERCANDY_DUMP writes what the app's own hearing heard by"
    );
    println!("set       heard      streams | another song told   | told where none is  | beats F    | told at a");
    println!("                             | of      after       | a minute of music   | first 10 s | seek or pause");
    let (mut all_wrong, mut all_minutes) = (0usize, 0.0f64);
    // (Each set's streams, by the way they were heard, for the tables below
    // the line.)
    let mut rows: Vec<Row> = Vec::new();
    for (name, hows) in [
        (
            "rwc-p",
            &[
                How::Alone,
                How::PlaysOn,
                How::Faded,
                How::Skipped,
                How::Cut,
                How::Sought,
                How::Paused,
            ][..],
        ),
        ("ballroom", &[How::Alone, How::Cut][..]),
    ] {
        if !only.is_empty() && !only.split(',').any(|s| s == name) {
            continue;
        }
        let hows: Vec<How> = hows
            .iter()
            .copied()
            .filter(|how| kinds.is_empty() || kinds.split(',').any(|k| k == how.name().replace(' ', "-")))
            .collect();
        let pieces = pieces(name, held);
        let n = pieces.len();
        if n < 4 {
            continue;
        }
        let jobs: Vec<(How, usize)> = hows.iter().flat_map(|&how| (0..n).map(move |i| (how, i))).collect();
        let results = each(&jobs, |&(how, i)| {
            let read = |i: usize| {
                let piece = &pieces[i];
                player::decode(&piece.path, RATE).unwrap_or_else(|e| panic!("{}: {e}", piece.name))
            };
            let a = read(i);
            let next = (i + n / 2 + 3) % n;
            let b = match how {
                How::Alone | How::Sought | How::Paused => Vec::new(),
                _ => read(next),
            };
            let stream = format!("{name}-{}-{i:03}", how.name().replace(' ', "-"));
            came(
                &heard(how, &a, &b),
                how,
                [&pieces[i], &pieces[next]],
                tell,
                &stream,
                dump.as_deref(),
            )
        });
        let mut results: Vec<Option<Came>> = results.into_iter().map(Some).collect();
        for &how in &hows {
            let mut taken = Vec::new();
            for (k, job) in jobs.iter().enumerate() {
                if job.0 == how
                    && let Some(came) = results[k].take()
                {
                    taken.push((job.1, came));
                }
            }
            let of: Vec<&Came> = taken.iter().map(|(_, came)| came).collect();
            let changes: usize = of.iter().map(|c| c.told.len()).sum();
            let mut after: Vec<f64> = of.iter().flat_map(|c| c.told.iter().flatten().copied()).collect();
            after.sort_by(f64::total_cmp);
            let wrong: usize = of.iter().map(|c| c.wrong).sum();
            let minutes: f64 = of.iter().map(|c| c.minutes).sum();
            let at_seek: usize = of.iter().map(|c| c.at_seek).sum();
            let early: Vec<f64> = of.iter().filter_map(|c| c.beats).collect();
            let early = if early.is_empty() {
                "          ".to_string()
            } else {
                format!("{:5.1}     ", 100.0 * early.iter().sum::<f64>() / early.len() as f64)
            };
            (all_wrong, all_minutes) = (all_wrong + wrong, all_minutes + minutes);
            let told = if changes > 0 {
                format!(
                    "{:3.0}%   {:4.1} s",
                    100.0 * after.len() as f64 / changes as f64,
                    after.get(after.len() / 2).copied().unwrap_or(0.0)
                )
            } else {
                "              ".to_string()
            };
            let sought = if matches!(how, How::Sought | How::Paused) {
                format!("{:3.0}%", 100.0 * at_seek as f64 / of.len().max(1) as f64)
            } else {
                String::new()
            };
            println!(
                "{name:9} {:10} {:7} | {told:19} | {:5.3} ({wrong:3} in {minutes:4.0}) | {early} | {sought}",
                how.name(),
                of.len(),
                wrong as f64 / minutes.max(1e-9),
            );
            let set = format!("{name}/{}", how.name());
            scores::row("song_changes", &set, "streams", of.len() as f64);
            if changes > 0 {
                scores::row(
                    "song_changes",
                    &set,
                    "told %",
                    100.0 * after.len() as f64 / changes as f64,
                );
                scores::row(
                    "song_changes",
                    &set,
                    "told after s",
                    after.get(after.len() / 2).copied().unwrap_or(0.0),
                );
            }
            scores::row("song_changes", &set, "wrong tells", wrong as f64);
            scores::row("song_changes", &set, "minutes", minutes);
            let firsts: Vec<f64> = of.iter().filter_map(|c| c.beats).collect();
            if !firsts.is_empty() {
                scores::row(
                    "song_changes",
                    &set,
                    "first 10 s F",
                    100.0 * firsts.iter().sum::<f64>() / firsts.len() as f64,
                );
            }
            if matches!(how, How::Sought | How::Paused) {
                scores::row(
                    "song_changes",
                    &set,
                    "told at a seek or pause %",
                    100.0 * at_seek as f64 / of.len().max(1) as f64,
                );
            }
            rows.push(Row {
                set: name,
                how,
                streams: taken,
            });
        }
    }
    println!(
        "in all: {all_wrong} songs told where none is in {all_minutes:.0} minutes, {:.3} a minute (one every {:.0} minutes)",
        all_wrong as f64 / all_minutes.max(1e-9),
        all_minutes / (all_wrong as f64).max(1.0),
    );
    scores::row("song_changes", "all", "wrong tells", all_wrong as f64);
    scores::row("song_changes", "all", "minutes", all_minutes);
    scores::row(
        "song_changes",
        "all",
        "wrong tells an hour",
        60.0 * all_wrong as f64 / all_minutes.max(1e-9),
    );
    more_on_song_changes(&rows, tell);
}

/// A set's streams heard one way: of which piece each is, and what came of
/// it.
struct Row<'a> {
    set: &'a str,
    how: How,
    streams: Vec<(usize, Came)>,
}

/// The tables below the line in `song_changes`.
fn more_on_song_changes(rows: &[Row], tell: Tell) {
    // (The middle one of a sorted list, as above, and the one nine in ten
    // are at or under.)
    let half = |list: &[f64]| list.get(list.len() / 2).copied();
    let most = |list: &[f64]| {
        list.get((list.len() * 9 / 10).min(list.len().saturating_sub(1)))
            .copied()
    };
    let sorted = |mut list: Vec<f64>| {
        list.sort_by(f64::total_cmp);
        list
    };
    let s = |at: Option<f64>| at.map_or("     ".to_string(), |at| format!("{at:5.2}"));
    let share = |of: usize, all: usize| {
        if all == 0 {
            "      ".to_string()
        } else {
            format!("{:5.1}%", 100.0 * of as f64 / all as f64)
        }
    };
    println!("-- new --");
    println!("told by: {tell:?}");
    println!(
        "set       heard      streams | told   after: half  9 in 10 | began off by: half  9 in 10 | wrong   | beats F | its beats after:  | bars right | kind right"
    );
    println!(
        "                             |                             | (how far from the change)   | an hour | 10 s    | half      never   | first 10 s | first 30 s"
    );
    let mut joined = Vec::new();
    let mut delays = Vec::new();
    for Row {
        set: name,
        how,
        streams,
    } in rows
    {
        let of: Vec<&Came> = streams.iter().map(|(_, came)| came).collect();
        let changes: usize = of.iter().map(|c| c.told.len()).sum();
        let after = sorted(of.iter().flat_map(|c| c.told.iter().flatten().copied()).collect());
        let off = sorted(
            of.iter()
                .flat_map(|c| c.dated.iter().flatten().map(|d| d.abs()))
                .collect(),
        );
        let hours: f64 = of.iter().map(|c| c.minutes).sum::<f64>() / 60.0;
        let wrong: usize = of.iter().map(|c| c.wrong).sum();
        let early: Vec<f64> = of.iter().filter_map(|c| c.beats).collect();
        let new: Vec<&New> = of.iter().filter_map(|c| c.new.as_ref()).collect();
        let caught = sorted(new.iter().filter_map(|n| n.caught).collect());
        let never = new.iter().filter(|n| n.caught.is_none()).count();
        let bars = new
            .iter()
            .fold([0, 0], |sum, n| [sum[0] + n.bars[0], sum[1] + n.bars[1]]);
        let kinds = new
            .iter()
            .fold([0, 0], |sum, n| [sum[0] + n.kinds[0], sum[1] + n.kinds[1]]);
        let f = (!early.is_empty()).then(|| 100.0 * early.iter().sum::<f64>() / early.len() as f64);
        if matches!(how, How::PlaysOn | How::Faded | How::Skipped | How::Cut) {
            joined.extend(f);
            delays.extend(after.iter().copied());
        }
        let told = if changes > 0 {
            format!(
                "{}  {}   {}",
                share(after.len(), changes),
                s(half(&after)),
                s(most(&after))
            )
        } else {
            " ".repeat(25)
        };
        let off = if changes > 0 {
            format!("{}   {}", s(half(&off)), s(most(&off)))
        } else {
            " ".repeat(13)
        };
        let beats = if new.is_empty() {
            " ".repeat(17)
        } else {
            format!("{} s   {}", s(half(&caught)), share(never, new.len()))
        };
        println!(
            "{name:9} {:10} {:7} | {told:27} | {off:27} | {:7.2} | {}   | {beats:17} | {:10} | {:10}",
            how.name(),
            of.len(),
            wrong as f64 / hours.max(1e-9),
            f.map_or("     ".to_string(), |f| format!("{f:5.2}")),
            share(bars[1], bars[0]),
            share(kinds[1], kinds[0]),
        );
    }
    let delays = sorted(delays);
    let at = |q: f64| {
        delays
            .get(((delays.len() as f64 - 1.0) * q).round().max(0.0) as usize)
            .copied()
    };
    println!(
        "one song after another ({} ways): beats F in the new song's first 10 s {}",
        joined.len(),
        s((!joined.is_empty()).then(|| joined.iter().sum::<f64>() / joined.len() as f64)),
    );
    println!(
        "their changes told after: 10% {} s, 25% {} s, half {} s, 75% {} s, 90% {} s ({} told)",
        s(at(0.1)),
        s(at(0.25)),
        s(at(0.5)),
        s(at(0.75)),
        s(at(0.9)),
        delays.len(),
    );
    if std::env::var_os("BUTTERCANDY_EACH").is_some() {
        println!("each: set, heard, piece, told after, began off by, wrong, beats F, its beats after, bars, kinds");
        for Row {
            set: name,
            how,
            streams,
        } in rows
        {
            for (i, came) in streams {
                let dash = |at: Option<f64>| at.map_or("-".to_string(), |at| format!("{at:.2}"));
                let new = came.new.as_ref();
                println!(
                    "each\t{name}\t{}\t{i}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    how.name().replace(' ', "-"),
                    dash(came.told.first().copied().flatten()),
                    dash(came.dated.first().copied().flatten()),
                    came.wrong,
                    dash(came.beats.map(|f| 100.0 * f)),
                    dash(new.and_then(|n| n.caught)),
                    new.map_or("-".to_string(), |n| format!("{}/{}", n.bars[1], n.bars[0])),
                    new.map_or("-".to_string(), |n| format!("{}/{}", n.kinds[1], n.kinds[0])),
                );
            }
        }
    }
}

#[test]
fn songs_are_laid_one_after_another() {
    // Two made-up recordings: a second of silence, three of a tone, a
    // second of silence.
    let tone = |hz: f32| -> Vec<f32> {
        (0..5 * RATE as usize)
            .flat_map(|i| {
                let on = (RATE as usize..4 * RATE as usize).contains(&i);
                let s = if on {
                    0.3 * (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin()
                } else {
                    0.0
                };
                [s, s]
            })
            .collect()
    };
    let (a, b) = (tone(220.0), tone(330.0));
    assert_eq!(
        sounds(&a),
        (RATE as usize + 1, 4 * RATE as usize),
        "the tone is the sound"
    );
    // Playing on: the first (all of it, being under a minute long) to
    // the end of its sound, a quarter of a second, then the second's.
    let on = heard(How::PlaysOn, &a, &b);
    assert!((on.changes[0] - 4.25).abs() < 0.01, "changes at {}", on.changes[0]);
    // Faded: the middle of the six seconds they share (here, all three
    // of the first).
    let faded = heard(How::Faded, &a, &b);
    assert!((faded.changes[0] - 3.0).abs() < 0.01, "changes at {}", faded.changes[0]);
    let peak = faded.audio.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(peak < 0.45, "a fade is no louder than its songs: {peak}");
    // Sought, and paused: one song, and no change.
    for how in [How::Sought, How::Paused] {
        let same = heard(how, &a, &b);
        assert!(same.changes.is_empty() && same.sought.len() == 1);
    }
}

#[test]
fn mixed_streams_say_where_each_song_takes_over() {
    // Three made-up recordings, each one steady level all through, with a
    // second of silence at either end: which of them is sounding can be
    // read off the stream.
    let song = |which: usize| -> Option<Vec<f32>> {
        let level = 0.1 + 0.05 * which as f32;
        let sounding = RATE as usize..61 * RATE as usize;
        Some(
            (0..62 * RATE as usize)
                .flat_map(|i| [if sounding.contains(&i) { level } else { 0.0 }; 2])
                .collect(),
        )
    };
    let mut rng = Rng(7);
    let heard = mixed(900.0, 3, &mut rng, song);
    assert_eq!(heard.audio.len(), 2 * frames(900.0));
    let left = |frame: usize| heard.audio[2 * frame];
    let before = |t: f64| (0..frames(t)).rev().map(left).find(|s| *s != 0.0).unwrap();
    let after = |t: f64| (frames(t) + 10..).map(left).find(|s| *s != 0.0).unwrap();
    let whole = |level: f32| (0..3).any(|k| (level - (0.1 + 0.05 * k as f32)).abs() < 1e-6);
    assert!(
        heard.changes.len() >= 4 && heard.fades.len() >= 2 && heard.sought.len() >= 2,
        "{} changes, {} fades, {} leaps within a song",
        heard.changes.len(),
        heard.fades.len(),
        heard.sought.len()
    );
    for &t in &heard.changes {
        assert!(
            whole(before(t)) && whole(after(t)) && before(t) != after(t),
            "at {t}: the same song"
        );
    }
    for &(from, to) in &heard.fades {
        assert!(from < to && to - from <= 12.0, "a fade from {from} to {to}");
        assert!(
            whole(before(from)) && whole(after(to)) && before(from) != after(to),
            "{from} to {to}: the same song"
        );
        // (Between the two, both sound at once.)
        assert!(!whole(left(frames((from + to) / 2.0))), "{from} to {to}: no fade");
    }
    for &t in &heard.sought {
        assert!(before(t) == after(t), "at {t}: another song");
    }
}

#[test]
fn the_test_tells_of_songs_as_asked() {
    assert_eq!(Tell::asked(""), Tell::Ear);
    assert_eq!(Tell::asked("truth+1.5"), Tell::Truth(1.5));
    assert_eq!(Tell::asked("fresh+0"), Tell::Fresh(0.0));
    assert_eq!(Tell::asked("fresh"), Tell::FreshWhenHeard(None));
    assert_eq!(Tell::asked("fresh-0.75"), Tell::FreshWhenHeard(Some(0.75)));
    assert!(Tell::Ear.by_ear() && Tell::FreshWhenHeard(None).by_ear() && Tell::FreshFrom.by_ear());
    assert!(!Tell::Truth(0.0).by_ear() && !Tell::Fresh(0.0).by_ear());
    let given = starts("rwc-p-cut-001\t63.5\t61.25\nrwc-p-cut-001\t90\tnone\n\nballroom-cut-002\t31.0\t29.5\n");
    assert_eq!(given["rwc-p-cut-001"], vec![(63.5, Some(61.25)), (90.0, None)]);
    assert_eq!(given["ballroom-cut-002"], vec![(31.0, Some(29.5))]);
}

fn still(t: f64, beats: f64) -> judge::Frame {
    judge::Frame {
        t,
        beats,
        meter: 4,
        ..Default::default()
    }
}

#[test]
fn every_sample_is_heard_at_any_frame_rate() {
    let second = RATE as usize;
    // A hundredth of a second at a time, the last frame as long as is left.
    let hundredths: Vec<Paced> = paced(3 * second + 100, None).collect();
    assert_eq!(hundredths.len(), 301);
    for (i, p) in hundredths.iter().enumerate() {
        assert_eq!(p.t, (i + 1) as f64 * 0.01);
        assert_eq!((p.dt, p.step), (0.01, 0.01));
    }
    assert_eq!(hundredths[299].until, 3 * second);
    assert_eq!(hundredths[300].until, 3 * second + 100);
    // A display's frames: whole samples each, none lost, ending on time.
    for fps in [60.0, 144.0, 240.0] {
        let frames: Vec<Paced> = paced(3 * second, Some(fps)).collect();
        assert_eq!(frames.len(), (3.0 * fps) as usize, "at {fps}");
        let mut played = 0;
        for p in &frames {
            let samples = p.until - played;
            assert!(samples.abs_diff(second / fps as usize) <= 1, "at {fps}: {samples}");
            assert!((p.step - samples as f64 / RATE as f64).abs() < 1e-12);
            assert_eq!(p.dt, 1.0 / fps);
            played = p.until;
        }
        assert_eq!(played, 3 * second, "at {fps}");
        assert!((frames.last().unwrap().t - 3.0).abs() < 1e-12, "at {fps}");
    }
    // Nothing to hear, nothing heard; and a frame never runs past the end.
    assert_eq!(paced(0, None).count(), 0);
    assert_eq!(paced(0, Some(60.0)).count(), 0);
    assert_eq!(paced(second + 10, Some(60.0)).count(), 60);
}

#[test]
fn another_hearing_is_shown_from_its_moment_on() {
    // One hearing counting a beat each half second from half a second in,
    // another that began to hear a second in and counts from 1.04 s.
    let one = || Hearing {
        beats: vec![0.5, 1.0, 1.5, 2.0, 2.5],
        frames: (1..=300).map(|i| still(i as f64 * 0.01, 0.0)).collect(),
        ..Hearing::default()
    };
    let other = || Hearing {
        beats: vec![0.04, 0.54, 1.04],
        frames: (1..=200).map(|i| still(i as f64 * 0.01, 1.0)).collect(),
        ..Hearing::default()
    };
    let both = spliced(one(), other(), 1.0, 1.5);
    assert_eq!(both.beats, vec![0.5, 1.0, 1.54, 2.04]);
    assert!(both.frames.windows(2).all(|w| w[0].t < w[1].t), "in order");
    assert_eq!(shown(&both.frames, 1.49).map(|f| f.beats), Some(0.0));
    assert_eq!(shown(&both.frames, 1.5).map(|f| f.beats), Some(1.0));
    assert!((both.frames.last().unwrap().t - 3.0).abs() < 1e-9);
    // A beat the other counts just after the last one shown is that one.
    let soon = spliced(one(), other(), 1.0, 1.02);
    assert_eq!(soon.beats, vec![0.5, 1.0, 1.54, 2.04]);
}

#[test]
fn a_songs_beats_are_caught_where_most_are_counted() {
    let marked: Vec<f64> = (0..40).map(|i| i as f64 * 0.5).collect();
    // From 4.5 s on, all of them: the first five seconds with eight in
    // ten are those from 3 s (7 of 10, and none wrong).
    let late: Vec<f64> = marked.iter().copied().filter(|&t| t >= 4.5).collect();
    assert_eq!(caught(&marked, &late, 0.0), Some(3.0));
    assert_eq!(caught(&marked, &late, 1.0), Some(2.0));
    // Every other one, or one between each two, is the beat at another
    // level: caught at once.
    let halved: Vec<f64> = marked.iter().copied().step_by(2).collect();
    assert_eq!(caught(&marked, &halved, 0.0), Some(0.0));
    let doubled: Vec<f64> = marked.iter().flat_map(|&t| [t, t + 0.25]).collect();
    assert_eq!(caught(&marked, &doubled, 0.0), Some(0.0));
    // And beats a third of a beat off never are.
    let off: Vec<f64> = marked.iter().map(|t| t + 0.17).collect();
    assert_eq!(caught(&marked, &off, 0.0), None);
}

#[test]
fn bars_are_right_where_the_count_is_at_each_beats_place() {
    // Beats each half second from a quarter of a second, the first of a
    // bar of four every fourth from the second.
    let beats: Vec<f64> = (0..30).map(|i| 0.25 + 0.5 * i as f64).collect();
    let piece = Piece {
        name: String::new(),
        path: PathBuf::new(),
        counts: (0..30).map(|i| (i + 3) % 4 + 1).collect(),
        beats,
        meter: 4,
        sections: Vec::new(),
    };
    let frames = |behind: f64| -> Vec<judge::Frame> {
        (1..=1500)
            .map(|i| {
                let t = i as f64 * 0.01;
                still(t, (t - 0.25) / 0.5 - behind)
            })
            .collect()
    };
    // (Beat 1 of the count is the first of a bar: `first` 1.)
    let with = |first: usize, behind: f64| -> Vec<judge::Frame> {
        frames(behind)
            .into_iter()
            .map(|f| judge::Frame { first, ..f })
            .collect()
    };
    assert_eq!(bars(&piece, 0.0, 0.0, &with(1, 0.0)), [20, 20]);
    assert_eq!(bars(&piece, 0.0, 0.0, &with(1, 1.0)), [20, 0]);
    assert_eq!(bars(&piece, 0.0, 0.0, &with(0, 0.0)), [20, 0]);
    // A song heard later in the stream: its marks moved with it.
    let later: Vec<judge::Frame> = with(1, 0.0)
        .into_iter()
        .map(|f| judge::Frame { t: f.t + 2.0, ..f })
        .collect();
    assert_eq!(bars(&piece, 2.0, 2.0, &later), [20, 20]);
}

#[test]
fn the_analyzer_is_told_of_a_song_where_the_test_says() {
    // A second and a half of silence, then a click each half second over a
    // low tone for fourteen seconds; and the analyzer told at 12.5 s of a
    // song that began at 11.5.
    let audio: Vec<f32> = (0..(15.5 * RATE as f64) as usize)
        .flat_map(|i| {
            let t = i as f32 / RATE as f32 - 1.5;
            let click = if t >= 0.0 && t % 0.5 < 0.01 {
                0.6 * (1.0 - (t % 0.5) / 0.01)
            } else {
                0.0
            };
            let tone = if t >= 0.0 {
                0.2 * (std::f32::consts::TAU * 110.0 * t).sin()
            } else {
                0.0
            };
            let s = click * (std::f32::consts::TAU * 1800.0 * t).sin() + tone;
            [s, s]
        })
        .collect();
    let heard = hear(&audio, false, &[(12.5, 11.5)], true);
    // The first sound is a song beginning; then the test's word, taken in
    // the next hundredth of a second.
    assert_eq!(heard.tells.len(), 2, "{:?}", heard.tells);
    assert!((1.5..2.0).contains(&heard.tells[0].0), "{:?}", heard.tells);
    let (at, began) = heard.tells[1];
    assert!((12.5..12.55).contains(&at), "told at {at}");
    // (Only a song heard again is counted from where it began; any other
    // from where it was told.)
    let from = if again::wanted() { 11.5 } else { at };
    assert!((began - from).abs() < 0.02, "said to have begun at {began}");
    // The mind thinks twice a second once there is sound, and tells of
    // nothing.
    assert!(heard.thoughts.len() >= 24, "{} thoughts", heard.thoughts.len());
    assert!(heard.thoughts.windows(2).all(|w| w[1].0 > w[0].0));
    assert!(heard.looks.len().abs_diff(310) <= 2, "{} looks", heard.looks.len());
    assert_eq!(heard.frames.len(), 1550);
    assert!(heard.beats.len() > 10, "{} beats counted", heard.beats.len());
}
