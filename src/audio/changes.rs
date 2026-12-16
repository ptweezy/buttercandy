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

use std::path::PathBuf;

use super::analysis::Analysis;
use super::band::{RATE, Rng};
use super::capture;
use super::player;
use super::real::{self, each};
use super::ring::Tap;
use super::scores;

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

/// When the analyzer tells of a song, hearing `audio` as the app would.
pub(super) fn tells(audio: &[f32]) -> (Vec<f64>, Vec<f64>) {
    // (As the app hears: the mind tells of songs, and the grid where the
    // tempo and the sound change. `BUTTERCANDY_MIND=0` hears without the
    // mind, by the grid's own rules alone, `BUTTERCANDY_MIND=both` by the
    // mind and all of those rules together, and `BUTTERCANDY_MIND=alone`
    // by the mind alone.)
    let mut a = match std::env::var("BUTTERCANDY_MIND").as_deref() {
        Ok("0") => Analysis::new(),
        Ok("both") => Analysis::new().mindful().telling_both(),
        Ok("alone") => Analysis::new().mindful().telling_alone(),
        _ => Analysis::new().mindful(),
    };
    let mut songs = a.form.songs;
    let (mut out, mut beats) = (Vec::new(), Vec::new());
    let mut count = a.grid.beats();
    // (After each update, `t` seconds into the music and `step` after the
    // one before.)
    let mut look = |a: &mut Analysis, t: f64, step: f64| {
        if a.form.songs > songs {
            songs = a.form.songs;
            out.push(t);
        }
        // (And where the count shown passes a whole number, the crossing
        // put between the two moments, as real.rs counts its beats.)
        let now = a.grid.beats();
        if now.floor() > count.floor() {
            let f = (now.floor() - count) / (now - count).max(1e-9);
            beats.push(t - step + step * f);
        }
        count = now;
    };
    // (Through the capture condition `BUTTERCANDY_CAPTURE` names, if it
    // names one: `t` is then how far into the music the analyzer has been
    // given.)
    if let Some(c) = capture::from_env() {
        let mut before = 0.0;
        capture::hand_over(&c, audio, RATE, &mut a, 100.0, |a, t| {
            look(a, t, t - before);
            before = t;
        });
    } else {
        let tap = Tap::new();
        for (i, chunk) in audio.chunks(2 * RATE as usize / 100).enumerate() {
            tap.push_interleaved(chunk, 2);
            a.update(Some(&tap), 0.01);
            look(&mut a, (i + 1) as f64 * 0.01, 0.01);
        }
    }
    (out, beats)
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
    pub(super) beats: Option<f64>,
}

/// `marks` are the beats marked in the song heard first and in the one
/// after it.
pub(super) fn came(heard: &Heard, marks: [&[f64]; 2]) -> Came {
    let (tells, counted) = tells(&heard.audio);
    let beats = match (heard.changes.first(), heard.shift.first()) {
        (Some(&at), Some(&shift)) => {
            let after: Vec<f64> = marks[1].iter().map(|t| t + shift).collect();
            Some(early(&after, &counted, at))
        }
        _ if heard.sought.is_empty() => Some(early(marks[0], &counted, 0.0)),
        _ => None,
    };
    let first = seconds(sounds(&heard.audio).0);
    let mut told = vec![None; heard.changes.len()];
    let (mut wrong, mut at_seek, mut begun) = (0, 0, false);
    for at in tells {
        let near = |to: &f64| at >= to - EARLY && at < to + WITHIN;
        if let Some(i) = heard.changes.iter().position(near) {
            told[i] = told[i].or(Some(at - heard.changes[i]));
        } else if heard.sought.iter().any(near) {
            at_seek += 1;
        } else if !begun && at < first + WITHIN {
            begun = true;
        } else {
            wrong += 1;
        }
    }
    Came {
        told,
        wrong,
        at_seek,
        minutes: seconds(heard.audio.len() / 2) / 60.0,
        beats,
    }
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

#[test]
#[ignore = "needs the recordings; prints a table"]
fn song_changes() {
    let held = std::env::var("BUTTERCANDY_HELD").is_ok() as usize;
    let only = std::env::var("BUTTERCANDY_SETS").unwrap_or_default();
    println!("set       heard      streams | another song told   | told where none is  | beats F    | told at a");
    println!("                             | of      after       | a minute of music   | first 10 s | seek or pause");
    let (mut all_wrong, mut all_minutes) = (0usize, 0.0f64);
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
        let pieces = set(name, held);
        let n = pieces.len();
        if n < 4 {
            continue;
        }
        let jobs: Vec<(How, usize)> = hows.iter().flat_map(|&how| (0..n).map(move |i| (how, i))).collect();
        let results = each(&jobs, |&(how, i)| {
            let read = |i: usize| {
                let (name, path, _) = &pieces[i];
                player::decode(path, RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
            };
            let a = read(i);
            let next = (i + n / 2 + 3) % n;
            let b = match how {
                How::Alone | How::Sought | How::Paused => Vec::new(),
                _ => read(next),
            };
            came(&heard(how, &a, &b), [&pieces[i].2, &pieces[next].2])
        });
        for &how in hows {
            let of: Vec<&Came> = jobs
                .iter()
                .zip(&results)
                .filter(|(job, _)| job.0 == how)
                .map(|(_, came)| came)
                .collect();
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
