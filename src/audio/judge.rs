//! Scores the analyzer against the test band (band.rs), whose every hit,
//! note, beat and chord is known: how many of each drum's hits it hears
//! and how many it makes up, how long after a hit it tells of it and how
//! steadily, whether it finds the tempo, the beats and the first of the
//! bar, and the chords and the key.
//!
//!   cargo test --release --locked scoreboard -- --ignored --nocapture
//!
//! `BUTTERCANDY_FPS=<rate>[,<rate>...]` hears the band as displays of those
//! frame rates do (60 if not given); `BUTTERCANDY_SONGS=<name>[,<name>...]`
//! hears only those songs; `BUTTERCANDY_RATE=<hertz>` hears them brought
//! to that sample rate first (44100, say), as a file is to the output's.

use super::analysis::Analysis;
use super::band::{self, FIRM, RATE, Track, Truth};
use super::ring::Tap;
use super::scores;

/// The analyzer's voices that hit: the kick, the snare, the hats, the tune.
pub const VOICES: [&str; 4] = ["kick", "snare", "hat", "note"];

/// What the analyzer made of a moment of a song.
#[derive(Clone, Copy, Default)]
pub struct Frame {
    pub t: f64,
    pub tempo: f32,
    pub lock: f32,
    /// The grid's count of beats, and which beat of four begins its bars.
    pub beats: f64,
    pub first: usize,
    pub meter: usize,
    pub chord: (u8, bool),
    pub key: (u8, bool),
    /// The form: which part of the song, how many drops so far, and how
    /// much it is building up.
    pub part: usize,
    pub drops: f32,
    pub build: f32,
    /// The kind of part shown (form.rs `KIND`), and how sure of it.
    pub kind: usize,
    pub kind_sure: f32,
    /// How sure the grid is that the count shown keeps step with the music
    /// (as yet its lock), and that the bar's first beat shown is the
    /// music's (as yet none); and whether the count shown is the pulse
    /// net's.
    pub hold: f32,
    pub bar_sure: f32,
    pub led: bool,
}

/// What the analyzer made of a song.
pub struct Heard {
    /// Each voice's hits: when each was told, in seconds into the song.
    pub hits: [Vec<f64>; 4],
    /// The pitch told with each of the tune's notes (MIDI, 0 if none was).
    pub pitches: Vec<f32>,
    pub frames: Vec<Frame>,
    /// What each piece of the understanding keeps of the hearing, in its
    /// own trials file (trials/).
    pub(super) trials: super::trials::Band,
}

/// Play a song through an analyzer as a display of `fps` frames a second
/// does: `each` sees the analyzer after every frame, updated and followed
/// as the app does it, with how far into the song that is, in seconds.
/// With `known`, the music is known ahead as it is when a file is played
/// here: after each frame the analyzer is told what the scorer (ahead.rs)
/// heard of the song about where it has heard to. (Presets' drivers are
/// tested with it too.)
pub fn play(track: &Track, fps: f32, known: bool, mut each: impl FnMut(f64, &Analysis)) {
    use super::ahead::{self, Ahead, REACH};
    let tap = Tap::new();
    // (With the mind, as the app hears a file it plays itself: the mind
    // is not asked where songs begin. `BUTTERCANDY_MIND=ear` hears as the
    // app hears music from elsewhere, where it is asked, and
    // `BUTTERCANDY_MIND=0` without a mind.)
    let mut a = match std::env::var("BUTTERCANDY_MIND").as_deref() {
        Ok("0") => Analysis::new(),
        _ => Analysis::new().mindful(),
    };
    a.songs_by_ear(std::env::var("BUTTERCANDY_MIND").as_deref() == Ok("ear"));
    // (As it is set to begin with, unless `BUTTERCANDY_REACT` says how
    // reactive: at 1 every hit counts.)
    a.reactivity = std::env::var("BUTTERCANDY_REACT")
        .ok()
        .and_then(|r| r.parse().ok())
        .unwrap_or(0.5);
    // (At the band's own sample rate, unless `BUTTERCANDY_RATE` names
    // another for it to be brought to first, as a file's is to the
    // output's.)
    let rate = std::env::var("BUTTERCANDY_RATE")
        .ok()
        .and_then(|r| r.parse().ok())
        .unwrap_or(RATE);
    let mut brought = Vec::new();
    if rate != RATE {
        super::resample::Resampler::new(RATE, rate).process(&track.audio, &mut brought);
    }
    let audio = if rate == RATE { &track.audio } else { &brought };
    // (Through the capture condition `BUTTERCANDY_CAPTURE` names, if it
    // names one: music from elsewhere, so not known ahead.)
    if let Some(c) = super::capture::from_env() {
        assert!(
            !known,
            "music the app plays itself is not heard through a capture condition"
        );
        super::capture::hand_over(&c, audio, rate, &mut a, fps, |a, t| {
            // (Followed each frame, as below.)
            a.follow(None);
            each(t, a);
        });
        return;
    }
    tap.set_rate(rate);
    let hits = known.then(|| ahead::score(audio, rate, a.sensitivity, a.reactivity));
    let total = audio.len() / 2;
    let mut played = 0;
    for frame in 0.. {
        // (Whole samples each frame, and none lost over the run.)
        let until = ((frame + 1) as f64 * rate as f64 / fps as f64).round() as usize;
        if until > total {
            break;
        }
        tap.push_interleaved(&audio[played * 2..until * 2], 2);
        played = until;
        a.update(Some(&tap), 1.0 / fps);
        if let Some(hits) = &hits {
            let now = tap.written();
            a.ahead = Some(Ahead::of(hits, 1, now, now + (REACH * rate as f64) as u64, rate));
        }
        // (Followed each frame, as the app does (app.rs): that is where
        // each part has its word on the frame, and where what is sensed is
        // gathered. With nothing known of the song from having heard it
        // through before, as of music from elsewhere.)
        a.follow(None);
        each(until as f64 / rate as f64, &a);
    }
}

/// Hear a song as a display of `fps` frames a second does.
pub fn listen(track: &Track, fps: f32) -> Heard {
    let mut heard = Heard {
        hits: Default::default(),
        pitches: Vec::new(),
        frames: Vec::new(),
        trials: Default::default(),
    };
    let mut counts = [0.0f32; 4];
    play(track, fps, false, |t, a| {
        for (v, onset) in [&a.onsets[0], &a.onsets[1], &a.onsets[2], &a.note]
            .into_iter()
            .enumerate()
        {
            let new = ((onset.count - counts[v]) as usize).min(4);
            counts[v] = onset.count;
            for k in (0..new).rev() {
                heard.hits[v].push(t - onset.ages[k] as f64);
                if v == 3 {
                    heard.pitches.push(a.note_pitch[k]);
                }
            }
        }
        // (A note's pitch goes on being followed for a moment after it is
        // told: what counts is where it settles.)
        let told = heard.pitches.len();
        for (k, &pitch) in a.note_pitch.iter().enumerate().take(told) {
            heard.pitches[told - 1 - k] = pitch;
        }
        heard.frames.push(Frame {
            t,
            tempo: a.grid.tempo,
            lock: a.grid.lock,
            beats: a.grid.beats(),
            first: a.grid.first(),
            meter: a.grid.meter(),
            chord: (a.chords.chord.root, a.chords.chord.minor),
            key: (a.chords.key.root, a.chords.key.minor),
            part: a.form.part,
            drops: a.form.drops,
            build: a.form.build,
            kind: a.form.kind,
            kind_sure: a.form.kind_sure,
            hold: a.grid.lock,
            bar_sure: 0.0,
            led: a.grid.led(),
        });
        super::trials::band_frame(&mut heard.trials, t, a);
    });
    heard
}

/// How well one voice's hits were heard.
#[derive(Clone, Copy, Default, Debug)]
pub struct Onsets {
    /// The hits that should be heard (the firm ones), and how many were.
    pub firm: usize,
    pub caught: usize,
    /// The hits heard that belong to one (firm or soft), and those that
    /// belong to none.
    pub matched: usize,
    pub stray: usize,
    /// How long after its hit one is told, in milliseconds (the middle
    /// one), and how far that varies (from the tenth to the ninetieth of a
    /// hundred).
    pub lag: f64,
    pub spread: f64,
}

impl Onsets {
    /// Of the firm hits, the share heard.
    pub fn recall(&self) -> f64 {
        self.caught as f64 / self.firm.max(1) as f64
    }

    /// Of the hits heard, the share that were hits.
    pub fn precision(&self) -> f64 {
        if self.matched + self.stray == 0 {
            return 1.0;
        }
        self.matched as f64 / (self.matched + self.stray) as f64
    }

    /// Both at once (their harmonic mean, the F-measure).
    pub fn f1(&self) -> f64 {
        let (p, r) = (self.precision(), self.recall());
        if p + r > 0.0 { 2.0 * p * r / (p + r) } else { 0.0 }
    }
}

/// How early (as less than 0) and how late a hit may be told and still be
/// that hit, while its usual lag is not yet known; and how far from the
/// usual lag once it is.
const WINDOW: (f64, f64) = (-0.02, 0.12);
const NEAR: f64 = 0.04;

/// Score the hits `heard` against the `truth` (when, how hard). What is
/// heard at one of the `forgiven` moments is no mistake.
pub fn onsets(truth: &[(f64, f32)], forgiven: &[f64], heard: &[f64]) -> Onsets {
    // The usual lag: the middle of how long after the nearest hit before
    // it each was told.
    let mut lags: Vec<f64> = heard
        .iter()
        .filter_map(|&h| {
            let i = truth.partition_point(|t| t.0 <= h - WINDOW.0);
            let near = truth[..i].iter().rev().map(|t| h - t.0).take_while(|d| *d <= WINDOW.1);
            near.min_by(|a, b| a.abs().total_cmp(&b.abs()))
        })
        .collect();
    lags.sort_by(f64::total_cmp);
    let usual = lags.get(lags.len() / 2).copied().unwrap_or(0.04);

    // Each hit takes the first not yet taken that was told near enough to
    // the usual lag after it.
    let mut taken = vec![false; heard.len()];
    let mut out = Onsets::default();
    let mut found = Vec::new();
    let mut from = 0;
    for &(at, vel) in truth {
        out.firm += (vel >= FIRM) as usize;
        while from < heard.len() && heard[from] < at + usual - NEAR {
            from += 1;
        }
        let hit = (from..heard.len())
            .take_while(|&i| heard[i] <= at + usual + NEAR)
            .find(|&i| !taken[i]);
        if let Some(i) = hit {
            taken[i] = true;
            out.matched += 1;
            out.caught += (vel >= FIRM) as usize;
            found.push((heard[i] - at) * 1000.0);
        }
    }
    let excused = |h: f64| forgiven.iter().any(|&f| h - f >= WINDOW.0 && h - f <= WINDOW.1 + 0.05);
    out.stray = (0..heard.len()).filter(|&i| !taken[i] && !excused(heard[i])).count();
    found.sort_by(f64::total_cmp);
    if !found.is_empty() {
        let at = |q: f64| found[((found.len() - 1) as f64 * q).round() as usize];
        out.lag = at(0.5);
        out.spread = at(0.9) - at(0.1);
    }
    out
}

/// How well the grid kept a song's time.
#[derive(Clone, Copy, Default, Debug)]
pub struct Time {
    /// The tempo heard (the middle one, once the song is under way) and the
    /// song's own.
    pub tempo: f32,
    pub true_tempo: f32,
    /// How well the beats heard are the song's (the F-measure, a beat being
    /// right within 70 ms): as heard, and at the best of as heard, twice as
    /// fast and half as fast, with which that was (1, 2 or 0.5).
    pub beats: f64,
    pub best: (f64, f32),
    /// Of the bars' first beats, the share heard as a first beat.
    pub downbeats: f64,
    /// When the grid first had firm hold (its lock above a half), if it
    /// ever did; and its hold over the whole song, on average.
    pub locked: Option<f64>,
    pub lock: f32,
    /// How long after the song's beats the grid's fall, in seconds (the
    /// middle one of each from the nearest of the song's), and as a share
    /// of a beat; and how well the beats heard are the song's with that
    /// taken out, where it is under a fifth of a beat (a grid that is
    /// steadily a little late has the beats; one that falls between them
    /// has not).
    pub late: f64,
    pub phase: f64,
    pub in_step: f64,
}

/// Seconds into a song before the grid is judged: it needs a few bars.
const WARM: f64 = 10.0;

pub fn f_measure(truth: &[f64], heard: &[f64], within: f64) -> f64 {
    if truth.is_empty() || heard.is_empty() {
        return 0.0;
    }
    let mut taken = vec![false; heard.len()];
    let mut hit = 0;
    for &t in truth {
        let from = heard.partition_point(|&h| h < t - within);
        if let Some(i) = (from..heard.len())
            .take_while(|&i| heard[i] <= t + within)
            .find(|&i| !taken[i])
        {
            taken[i] = true;
            hit += 1;
        }
    }
    let (p, r) = (hit as f64 / heard.len() as f64, hit as f64 / truth.len() as f64);
    if p + r > 0.0 { 2.0 * p * r / (p + r) } else { 0.0 }
}

pub fn time(truth: &Truth, frames: &[Frame]) -> Time {
    let mut out = Time {
        locked: frames.iter().find(|f| f.lock > 0.5).map(|f| f.t),
        lock: frames.iter().map(|f| f.lock).sum::<f32>() / frames.len().max(1) as f32,
        ..Time::default()
    };
    // The beats heard: each time the grid's count passes a whole number.
    // With each, whether the grid called it the first of a bar.
    let mut heard: Vec<(f64, bool)> = Vec::new();
    for pair in frames.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b.beats.floor() > a.beats.floor() && b.t >= WARM {
            let f = (b.beats.floor() - a.beats) / (b.beats - a.beats).max(1e-9);
            let first = (b.beats.floor() as i64 - b.first as i64).rem_euclid(b.meter.max(1) as i64) == 0;
            heard.push((a.t + (b.t - a.t) * f, first));
        }
    }
    let beats: Vec<f64> = truth.beats.iter().copied().filter(|&t| t >= WARM).collect();
    if beats.len() < 4 {
        return out;
    }
    let mut tempos: Vec<f32> = frames.iter().filter(|f| f.t >= WARM).map(|f| f.tempo).collect();
    tempos.sort_by(f32::total_cmp);
    out.tempo = tempos.get(tempos.len() / 2).copied().unwrap_or(0.0);
    let mut gaps: Vec<f64> = beats.windows(2).map(|w| w[1] - w[0]).collect();
    gaps.sort_by(f64::total_cmp);
    out.true_tempo = (60.0 / gaps[gaps.len() / 2]) as f32;

    let times: Vec<f64> = heard.iter().map(|h| h.0).collect();
    out.beats = f_measure(&beats, &times, 0.07);
    let mut lates: Vec<f64> = times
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
    out.late = lates.get(lates.len() / 2).copied().unwrap_or(0.0);
    out.phase = out.late * out.true_tempo as f64 / 60.0;
    out.in_step = match out.phase.abs() < 0.2 {
        true => f_measure(&beats, &times.iter().map(|t| t - out.late).collect::<Vec<_>>(), 0.07),
        false => out.beats,
    };
    out.best = (out.beats, 1.0);
    // Twice as fast: a beat between each two. Half as fast: every other
    // one, starting from either.
    let mut doubled = Vec::with_capacity(times.len() * 2);
    for w in times.windows(2) {
        doubled.extend([w[0], (w[0] + w[1]) * 0.5]);
    }
    let halves = [0, 1].map(|from| times.iter().copied().skip(from).step_by(2).collect::<Vec<f64>>());
    for (level, times) in [(2.0, &doubled), (0.5, &halves[0]), (0.5, &halves[1])] {
        let f = f_measure(&beats, times, 0.07);
        if f > out.best.0 + 0.05 {
            out.best = (f, level);
        }
    }
    // The first beats of the bars, once the grid has had a few to learn
    // them from.
    let downs: Vec<f64> = truth.downbeats.iter().copied().filter(|&t| t >= 2.0 * WARM).collect();
    let found = downs
        .iter()
        .filter(|&&d| heard.iter().any(|&(t, first)| first && (t - d).abs() <= 0.07))
        .count();
    out.downbeats = found as f64 / downs.len().max(1) as f64;
    out
}

/// The share of a song (once it is under way) in which the chord heard is
/// the chord played; and whether the key heard at its end is the song's (1),
/// its relative major or minor (0.5), or another (0).
pub fn harmony(truth: &Truth, frames: &[Frame]) -> (f64, f64) {
    let (mut right, mut all) = (0, 0);
    for f in frames.iter().filter(|f| f.t >= 5.0) {
        let i = truth.chords.partition_point(|c| c.0 <= f.t);
        let Some(&(_, to, root, minor)) = i.checked_sub(1).and_then(|i| truth.chords.get(i)) else {
            continue;
        };
        // (Not in the first moments of a chord, before it can be told.)
        if f.t < to && f.t - truth.chords[i - 1].0 > 0.3 {
            all += 1;
            right += (f.chord == (root, minor)) as usize;
        }
    }
    let key = frames.last().map_or(0.0, |f| {
        let (root, minor) = truth.key;
        let relative = if minor {
            ((root + 3) % 12, false)
        } else {
            ((root + 9) % 12, true)
        };
        if f.key == truth.key {
            1.0
        } else if f.key == relative {
            0.5
        } else {
            0.0
        }
    });
    (right as f64 / all.max(1) as f64, key)
}

/// How well the pitches of the tune's notes were told: of the notes heard
/// that were notes of the tune, how many were told at the pitch of one
/// struck then, how many an octave or more off it (the right note of the
/// scale), how many at some other pitch, and how many at none.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pitches {
    pub right: usize,
    pub octave: usize,
    pub wrong: usize,
    pub untold: usize,
}

impl Pitches {
    pub fn all(&self) -> usize {
        self.right + self.octave + self.wrong + self.untold
    }
}

/// Score the pitches told with the notes heard (`heard`: when each was
/// told, `pitches`: as what) against the notes `struck`, a note being told
/// `lag` seconds after it sounds.
pub fn pitches(struck: &[(f64, f32)], heard: &[f64], pitches: &[f32], lag: f64) -> Pitches {
    let mut out = Pitches::default();
    for (&h, &pitch) in heard.iter().zip(pitches) {
        let from = struck.partition_point(|s| s.0 < h - lag - NEAR);
        let then = struck[from..].iter().take_while(|s| s.0 <= h - lag + NEAR);
        let off: Vec<f32> = then.map(|s| pitch - s.1).collect();
        if off.is_empty() {
            continue;
        }
        let class = |d: f32| (d - 12.0 * (d / 12.0).round()).abs() <= 0.5;
        if pitch <= 0.0 {
            out.untold += 1;
        } else if off.iter().any(|d| d.abs() <= 0.5) {
            out.right += 1;
        } else if off.iter().any(|&d| class(d)) {
            out.octave += 1;
        } else {
            out.wrong += 1;
        }
    }
    out
}

/// How well the parts of a song were told apart.
#[derive(Clone, Copy, Default, Debug)]
pub struct Parts {
    /// The changes from one part to another that are in the song, how
    /// many were told, and how many were told that are not in it.
    pub changes: usize,
    pub found: usize,
    pub stray: usize,
    /// How long after a change it is told, in seconds (the middle one).
    pub late: f64,
    /// Of every two moments told as the same part, the share that are; of
    /// every two that are, the share told as the same.
    pub same: (f64, f64),
    /// How many parts were told apart, and how many there are.
    pub told: usize,
    pub there: usize,
    /// What telling as many changes at other moments would have found (the
    /// same ones, told 17, 23 and 31 s later, on average); and the share
    /// of every two moments that are of one part.
    pub by_chance: f64,
    pub one_part: f64,
}

impl Parts {
    /// Of the changes, the share told; of those told, the share that are
    /// changes; and both at once.
    pub fn changes_f(&self) -> (f64, f64, f64) {
        let r = self.found as f64 / self.changes.max(1) as f64;
        let p = self.found as f64 / (self.found + self.stray).max(1) as f64;
        (r, p, if p + r > 0.0 { 2.0 * p * r / (p + r) } else { 0.0 })
    }

    pub fn same_f(&self) -> f64 {
        let (p, r) = self.same;
        if p + r > 0.0 { 2.0 * p * r / (p + r) } else { 0.0 }
    }
}

/// How long after a change of part it may be told and still be that
/// change, in seconds (and how long before).
const TOLD_BY: (f64, f64) = (-1.0, 5.0);

/// Score the parts told (`frames`) against a song's `sections`: when each
/// begins and what it is called, sections of one name being the same part.
pub fn parts<S: AsRef<str>>(sections: &[(f64, S)], seconds: f64, frames: &[Frame]) -> Parts {
    parts_told_by(sections, seconds, frames, TOLD_BY)
}

/// The same, a change counting as told from `by.0` seconds after it (if
/// negative, before) to `by.1` after.
pub fn parts_told_by<S: AsRef<str>>(sections: &[(f64, S)], seconds: f64, frames: &[Frame], by: (f64, f64)) -> Parts {
    let mut out = Parts::default();
    // The changes: where a section of another name begins.
    let changes: Vec<f64> = sections
        .windows(2)
        .filter(|w| w[0].1.as_ref() != w[1].1.as_ref())
        .map(|w| w[1].0)
        .collect();
    let told: Vec<f64> = frames
        .windows(2)
        .filter(|w| w[0].part != w[1].part)
        .map(|w| w[1].t)
        .collect();
    // How long after its change each one found was told.
    let found = |told: &[f64]| {
        let mut taken = vec![false; told.len()];
        let mut late = Vec::new();
        for &at in &changes {
            let hit = (0..told.len()).find(|&i| !taken[i] && told[i] - at >= by.0 && told[i] - at <= by.1);
            if let Some(i) = hit {
                taken[i] = true;
                late.push(told[i] - at);
            }
        }
        late
    };
    let mut late = found(&told);
    for later in [17.0, 23.0, 31.0] {
        let mut moved: Vec<f64> = told.iter().map(|t| (t + later) % seconds.max(1.0)).collect();
        moved.sort_by(f64::total_cmp);
        out.by_chance += found(&moved).len() as f64 / 3.0;
    }
    out.changes = changes.len();
    out.found = late.len();
    out.stray = told.len() - late.len();
    late.sort_by(f64::total_cmp);
    out.late = late.get(late.len() / 2).copied().unwrap_or(0.0);

    // Every half second: the section it is in, and the part told.
    let name = |t: f64| {
        let i = sections.partition_point(|s| s.0 <= t);
        sections.get(i.saturating_sub(1)).map(|s| s.1.as_ref())
    };
    let mut moments = Vec::new();
    let mut t = sections.first().map_or(0.0, |s| s.0);
    while t < seconds {
        let frame = frames.partition_point(|f| f.t < t);
        if let (Some(name), Some(f)) = (name(t), frames.get(frame)) {
            moments.push((name, f.part));
        }
        t += 0.5;
    }
    let (mut both, mut told_same, mut are_same) = (0u64, 0u64, 0u64);
    for (i, a) in moments.iter().enumerate() {
        for b in &moments[i + 1..] {
            let (is, said) = (a.0 == b.0, a.1 == b.1);
            both += (is && said) as u64;
            told_same += said as u64;
            are_same += is as u64;
        }
    }
    out.same = (
        both as f64 / told_same.max(1) as f64,
        both as f64 / are_same.max(1) as f64,
    );
    out.one_part = are_same as f64 / (moments.len() * moments.len().saturating_sub(1) / 2).max(1) as f64;
    let mut names: Vec<&str> = moments.iter().map(|m| m.0).collect();
    names.sort_unstable();
    names.dedup();
    let mut ids: Vec<usize> = moments.iter().map(|m| m.1).collect();
    ids.sort_unstable();
    ids.dedup();
    out.told = ids.len();
    out.there = names.len();
    out
}

/// A song's whole score.
pub struct Score {
    pub name: &'static str,
    pub seconds: f64,
    pub voices: [Onsets; 4],
    pub pitches: Pitches,
    pub time: Time,
    pub chords: f64,
    pub key: f64,
    pub parts: Parts,
    /// The drops there are, how many were told (within a fifth of a
    /// second), and how many were told in all.
    pub drops: (usize, usize, usize),
    /// How much it was heard to build up, on average: in the build-ups
    /// there are, and everywhere else.
    pub builds: (f64, f64),
    /// Each piece's score of the song, in its own trials file (trials/),
    /// where the song was heard for the scoreboard (`hear_all`).
    pub(super) trials: super::trials::Band,
}

pub fn score(track: &Track, heard: &Heard) -> Score {
    let t = &track.truth;
    let tune: Vec<(f64, f32)> = t.tune.iter().map(|n| (n.0, n.2)).collect();
    // A tom or a crash may be heard as any drum; and a snare's ghost notes
    // and a build-up's roll may be heard as hats.
    let (chords, key) = harmony(t, &heard.frames);
    let notes = onsets(&tune, &[], &heard.hits[3]);
    Score {
        name: track.name,
        seconds: t.seconds,
        voices: [
            onsets(&t.kicks, &t.other, &heard.hits[0]),
            onsets(&t.snares, &t.other, &heard.hits[1]),
            onsets(&t.hats, &t.other, &heard.hits[2]),
            notes,
        ],
        pitches: pitches(&t.struck, &heard.hits[3], &heard.pitches, notes.lag / 1000.0),
        time: time(t, &heard.frames),
        chords,
        key,
        parts: parts(&t.sections, t.seconds, &heard.frames),
        drops: drops(&t.drops, &heard.frames),
        builds: builds(&t.builds, &heard.frames),
        trials: Default::default(),
    }
}

/// The drops there are, how many were told within a fifth of a second
/// after, and how many were told in all.
fn drops(truth: &[f64], frames: &[Frame]) -> (usize, usize, usize) {
    let told: Vec<f64> = frames
        .windows(2)
        .filter(|w| w[1].drops > w[0].drops)
        .map(|w| w[1].t)
        .collect();
    let found = truth
        .iter()
        .filter(|&&at| told.iter().any(|&t| t - at > -0.05 && t - at < 0.2));
    (truth.len(), found.count(), told.len())
}

/// How much the music was heard to build up, on average: in the second
/// half of each build-up there is, and outside them all.
fn builds(truth: &[(f64, f64)], frames: &[Frame]) -> (f64, f64) {
    let (mut inside, mut outside) = ((0.0, 0usize), (0.0, 0usize));
    for f in frames {
        if truth.iter().any(|&(from, to)| f.t >= (from + to) / 2.0 && f.t <= to) {
            inside = (inside.0 + f.build as f64, inside.1 + 1);
        } else if !truth.iter().any(|&(from, to)| f.t >= from && f.t <= to + 1.0) {
            outside = (outside.0 + f.build as f64, outside.1 + 1);
        }
    }
    (inside.0 / inside.1.max(1) as f64, outside.0 / outside.1.max(1) as f64)
}

/// Of the hits `a` heard, the share `b` heard too, within `within` seconds;
/// voice by voice. (How alike two hearings of the same song are.)
pub fn agreement(a: &Heard, b: &Heard, within: f64) -> [f64; 4] {
    std::array::from_fn(|v| {
        let (ours, theirs) = (&a.hits[v], &b.hits[v]);
        if ours.is_empty() && theirs.is_empty() {
            return 1.0;
        }
        let both = |from: &[f64], to: &[f64]| {
            from.iter()
                .filter(|&&h| {
                    let i = to.partition_point(|&t| t < h - within);
                    to.get(i).is_some_and(|&t| t <= h + within)
                })
                .count()
        };
        (both(ours, theirs) + both(theirs, ours)) as f64 / (ours.len() + theirs.len()) as f64
    })
}

/// The songs asked for (`BUTTERCANDY_SONGS`), or all of them.
fn songs() -> Vec<&'static str> {
    let only = std::env::var("BUTTERCANDY_SONGS").unwrap_or_default();
    let all = band::SONGS.iter().copied();
    all.filter(|name| only.is_empty() || only.split(',').any(|o| o == *name))
        .collect()
}

/// The band heard at `fps`, as its scores are kept (scores.rs): with
/// the sample rate it is brought to first, how the mind is asked, how
/// reactive the analyzer is and which songs, where those are set, after
/// commas (a song's own scores add `/` and its name). What is named here,
/// the rows' condition does not name again (`scores::BY_THE_BAND`).
fn band_set(fps: f32) -> String {
    let mut set = format!("band@{fps}");
    for (name, says) in [
        ("BUTTERCANDY_RATE", "rate"),
        ("BUTTERCANDY_MIND", "mind"),
        ("BUTTERCANDY_REACT", "react"),
        ("BUTTERCANDY_SONGS", "songs"),
    ] {
        if let Ok(value) = std::env::var(name) {
            set += &format!(",{says}={value}");
        }
    }
    set
}

/// The frame rates asked for (`BUTTERCANDY_FPS`), or 60.
fn rates() -> Vec<f32> {
    let asked = std::env::var("BUTTERCANDY_FPS").unwrap_or_default();
    let rates: Vec<f32> = asked.split(',').filter_map(|r| r.parse().ok()).collect();
    if rates.is_empty() { vec![60.0] } else { rates }
}

/// Every song asked for, heard at every rate asked for, each song on a
/// thread of its own: its score at each rate, and how alike the hearings at
/// the first rate and each other are.
#[allow(clippy::type_complexity)]
fn hear_all(songs: &[&'static str], rates: &[f32]) -> Vec<(Vec<Score>, Vec<[f64; 4]>)> {
    std::thread::scope(|scope| {
        let threads: Vec<_> = songs
            .iter()
            .map(|name| {
                scope.spawn(move || {
                    let track = band::song(name);
                    let mut heard: Vec<Heard> = rates.iter().map(|&fps| listen(&track, fps)).collect();
                    let scores = heard
                        .iter_mut()
                        .map(|h| {
                            let mut s = score(&track, h);
                            s.trials = std::mem::take(&mut h.trials);
                            super::trials::band_song(&mut s.trials, &track);
                            s
                        })
                        .collect();
                    let alike = heard[1..].iter().map(|h| agreement(&heard[0], h, 0.015)).collect();
                    (scores, alike)
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().expect("a song")).collect()
    })
}

/// How long the analyzer takes over a second of music, on one core: the
/// band's songs, heard as a display of 60 frames a second does.
#[test]
#[ignore = "a measurement, not a check"]
fn the_cost_of_hearing() {
    let (mut all_took, mut all_seconds) = (0.0, 0.0);
    for name in songs() {
        let track = band::song(name);
        let start = std::time::Instant::now();
        listen(&track, 60.0);
        let took = start.elapsed().as_secs_f64();
        println!(
            "{name:8} {:5.1} s of music heard in {took:5.2} s: {:4.1} ms a second, {:.0} microseconds a step",
            track.truth.seconds,
            1000.0 * took / track.truth.seconds,
            1e6 * took / (track.truth.seconds / crate::audio::analysis::PACE)
        );
        scores::row(
            "the_cost_of_hearing",
            &format!("band/{name}"),
            "ms a second",
            1000.0 * took / track.truth.seconds,
        );
        (all_took, all_seconds) = (all_took + took, all_seconds + track.truth.seconds);
    }
    scores::row(
        "the_cost_of_hearing",
        "band",
        "ms a second",
        1000.0 * all_took / all_seconds.max(1e-9),
    );
}

#[test]
#[ignore = "a measurement, not a check"]
fn scoreboard() {
    let (songs, rates) = (songs(), rates());
    let all = hear_all(&songs, &rates);
    for (r, fps) in rates.iter().enumerate() {
        let set = band_set(*fps);
        println!(
            "\n---- at {fps} fps: for each voice, of its hits the share heard / of those heard the share that were hits (as %), then how long after a hit it is told and how far that varies (ms)"
        );
        println!(
            "{:8} {:>18} {:>18} {:>18} {:>18} | {:>13} {:>10} {:>5} {:>6} | {:>5} {:>4}",
            "song", "kick", "snare", "hat", "note", "tempo", "beats", "bar 1", "locked", "chord", "key"
        );
        let mut sums = [(0.0f64, 0usize); 4];
        let mut strays = [(0usize, 0.0f64); 4];
        let (mut beats, mut bars, mut chords, mut keys, mut timed) = (0.0, 0.0, 0.0, 0.0, 0usize);
        for (scores, _) in &all {
            let s = &scores[r];
            let mut row = format!("{:8}", s.name);
            for (v, o) in s.voices.iter().enumerate() {
                if o.firm == 0 {
                    // Nothing to hear: every hit heard is made up.
                    row += &format!(" {:>18}", format!("none, {} heard", o.matched + o.stray));
                    strays[v] = (strays[v].0 + o.stray, strays[v].1 + s.seconds);
                } else {
                    let cell = format!(
                        "{:3.0}/{:3.0} {:+4.0}~{:<3.0}",
                        100.0 * o.recall(),
                        100.0 * o.precision(),
                        o.lag,
                        o.spread
                    );
                    row += &format!(" {cell:>18}");
                    sums[v] = (sums[v].0 + o.f1(), sums[v].1 + 1);
                    scores::row(
                        "scoreboard",
                        &format!("{set}/{}", s.name),
                        &format!("{} F", VOICES[v]),
                        100.0 * o.f1(),
                    );
                }
            }
            let t = &s.time;
            if t.true_tempo > 0.0 {
                let level = if t.best.1 == 1.0 {
                    String::new()
                } else {
                    format!(" ({:.0}% at x{})", 100.0 * t.best.0, t.best.1)
                };
                row += &format!(
                    " | {:>13} {:>10} {:>5} {:>6}",
                    format!("{:.1}/{:.1}", t.tempo, t.true_tempo),
                    format!("{:.0}%{level}", 100.0 * t.beats),
                    format!("{:.0}%", 100.0 * t.downbeats),
                    t.locked.map_or("never".into(), |at| format!("{at:.1}s")),
                );
                beats += t.beats;
                bars += t.downbeats;
                timed += 1;
                for (score, value) in [
                    ("beats F", 100.0 * t.beats),
                    ("bar 1 %", 100.0 * t.downbeats),
                    ("tempo", t.tempo as f64),
                    ("true tempo", t.true_tempo as f64),
                ] {
                    scores::row("scoreboard", &format!("{set}/{}", s.name), score, value);
                }
            } else {
                row += &format!(
                    " | {:>13} {:>10} {:>5} {:>6}",
                    "no beat",
                    format!("lock {:.2}", t.lock),
                    "",
                    ""
                );
            }
            row += &format!(" | {:>4.0}% {:>4.1}", 100.0 * s.chords, s.key);
            chords += s.chords;
            keys += s.key;
            scores::row("scoreboard", &format!("{set}/{}", s.name), "chord %", 100.0 * s.chords);
            scores::row("scoreboard", &format!("{set}/{}", s.name), "key", s.key);
            println!("{row}");
        }
        let n = all.len().max(1) as f64;
        let mut row = format!("{:8}", "mean F");
        for (sum, count) in sums {
            row += &format!(" {:>18}", format!("{:.1}%", 100.0 * sum / count.max(1) as f64));
        }
        println!(
            "{row} | {:>13} {:>10} {:>5} {:>6} | {:>4.0}% {:>4.2}",
            "",
            format!("{:.0}%", 100.0 * beats / timed.max(1) as f64),
            format!("{:.0}%", 100.0 * bars / timed.max(1) as f64),
            "",
            100.0 * chords / n,
            keys / n
        );
        let made_up: Vec<String> = strays
            .iter()
            .zip(VOICES)
            .map(|((count, secs), voice)| format!("{voice} {:.1}", *count as f64 * 60.0 / secs.max(1.0)))
            .collect();
        println!(
            "made up, a minute, where a song has none of a voice: {}",
            made_up.join(", ")
        );
        for (&(sum, count), voice) in sums.iter().zip(VOICES) {
            scores::row(
                "scoreboard",
                &set,
                &format!("{voice} F"),
                100.0 * sum / count.max(1) as f64,
            );
        }
        for (&(count, secs), voice) in strays.iter().zip(VOICES) {
            scores::row(
                "scoreboard",
                &set,
                &format!("{voice} made up a minute"),
                count as f64 * 60.0 / secs.max(1.0),
            );
        }
        for (score, value) in [
            ("beats F", 100.0 * beats / timed.max(1) as f64),
            ("bar 1 %", 100.0 * bars / timed.max(1) as f64),
            ("chord %", 100.0 * chords / n),
            ("key", keys / n),
        ] {
            scores::row("scoreboard", &set, score, value);
        }
        println!(
            "the form: changes of part told / of those told, the share that are (%), how late (s); every two moments of one part, told so / of those told so, the share that are (%); parts told of parts there are; drops told of drops (and all told); building up, in a build-up and elsewhere"
        );
        for (scores, _) in &all {
            let s = &scores[r];
            let (p, (found, precise, _)) = (&s.parts, s.parts.changes_f());
            println!(
                "{:8} changes {:3.0}/{:3.0} {:+5.1}s ({:2} of {:2}, {:2} more)   same {:3.0}/{:3.0}   parts {:2} of {:2}   drops {} of {} ({} told)   build {:.2} in, {:.2} out",
                s.name,
                100.0 * found,
                100.0 * precise,
                p.late,
                p.found,
                p.changes,
                p.stray,
                100.0 * p.same.1,
                100.0 * p.same.0,
                p.told,
                p.there,
                s.drops.1,
                s.drops.0,
                s.drops.2,
                s.builds.0,
                s.builds.1
            );
        }
        let mut whole = Pitches::default();
        let mut row = String::new();
        for (scores, _) in &all {
            let p = scores[r].pitches;
            if p.all() > 0 {
                row += &format!("  {} {:.0}%", scores[r].name, 100.0 * p.right as f64 / p.all() as f64);
            }
            whole.right += p.right;
            whole.octave += p.octave;
            whole.wrong += p.wrong;
            whole.untold += p.untold;
        }
        let of = |n: usize| 100.0 * n as f64 / whole.all().max(1) as f64;
        for (score, value) in [
            ("notes", whole.all() as f64),
            ("pitch right %", of(whole.right)),
            ("pitch an octave off %", of(whole.octave)),
            ("pitch wrong %", of(whole.wrong)),
            ("pitch not told %", of(whole.untold)),
        ] {
            scores::row("scoreboard", &set, score, value);
        }
        println!(
            "the pitch of a note of the tune, of {} heard: right {:.0}%, an octave off {:.0}%, wrong {:.0}%, not told {:.0}%\n {row}",
            whole.all(),
            of(whole.right),
            of(whole.octave),
            of(whole.wrong),
            of(whole.untold)
        );
    }
    for (r, fps) in rates.iter().enumerate().skip(1) {
        println!(
            "\n---- the same hits at {} and at {fps} fps (within 15 ms), as % of all heard",
            rates[0]
        );
        let mut means = [0.0f64; 4];
        for (scores, alike) in &all {
            let a = alike[r - 1];
            println!(
                "{:8} kick {:5.1}  snare {:5.1}  hat {:5.1}  note {:5.1}",
                scores[0].name,
                100.0 * a[0],
                100.0 * a[1],
                100.0 * a[2],
                100.0 * a[3]
            );
            for (m, a) in means.iter_mut().zip(a) {
                *m += a / all.len() as f64;
            }
        }
        println!(
            "{:8} kick {:5.1}  snare {:5.1}  hat {:5.1}  note {:5.1}",
            "mean",
            100.0 * means[0],
            100.0 * means[1],
            100.0 * means[2],
            100.0 * means[3]
        );
    }
    // Each piece's own lines, at each rate (trials/), after all of the
    // above.
    let mut lines = Vec::new();
    for (r, fps) in rates.iter().enumerate() {
        let songs: Vec<&Score> = all.iter().map(|(scores, _)| &scores[r]).collect();
        super::trials::band_lines(&band_set(*fps), &songs, &mut lines);
    }
    if !lines.is_empty() {
        println!("-- new --");
        for line in lines {
            println!("{line}");
        }
    }
}

#[test]
fn hits_are_scored_by_what_was_heard_of_them() {
    // Four hits, one of them soft; heard 40 ms late, but for the third,
    // and with one made up.
    let truth = [(1.0, 1.0), (2.0, 0.2), (3.0, 1.0), (4.0, 0.8)];
    let heard = [1.04, 2.04, 2.5, 4.05];
    let s = onsets(&truth, &[], &heard);
    assert_eq!((s.firm, s.caught, s.matched, s.stray), (3, 2, 3, 1));
    assert!((s.lag - 40.0).abs() < 1.0, "{s:?}");
    assert!((s.recall() - 2.0 / 3.0).abs() < 1e-9 && (s.precision() - 0.75).abs() < 1e-9);
    // What is heard at a forgiven moment is no mistake.
    assert_eq!(onsets(&truth, &[2.48], &heard).stray, 0);
    // Beats a little off are still the beats; beats half a beat off are not.
    let beats: Vec<f64> = (0..20).map(|i| i as f64 * 0.5).collect();
    let near: Vec<f64> = beats.iter().map(|b| b + 0.03).collect();
    let off: Vec<f64> = beats.iter().map(|b| b + 0.25).collect();
    assert!(f_measure(&beats, &near, 0.07) > 0.99);
    assert!(f_measure(&beats, &off, 0.07) < 0.01);
}
