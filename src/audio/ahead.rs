//! Hearing the music before it sounds. When the music is a file or the
//! demo, played here, the decoder (player.rs) hands each piece of it to a
//! second analyser, the scorer, a few seconds before the speakers have it.
//! What the scorer hears (each drum's hits and the tune's notes: when each
//! sounds, how hard, and for a note the tune's height) it writes into the
//! score, which the render thread reads each frame against what its own
//! analyser has just heard (`Ahead`). So a preset can know that a hit is
//! coming before it comes, rather than guess.
//!
//! The scorer is the render thread's analyser over again, with the
//! listener's settings, but stepping through the music at a steady `STEP`
//! (where the render thread's steps with its frames), so the two hear the
//! same hits within a few milliseconds of each other.
//!
//! Music from elsewhere (what the system plays, the microphone) is heard
//! only as it sounds, and has no score.

use std::collections::VecDeque;

use super::analysis::{AGE_CAP, Analysis};
use super::grid::SNARE_WAIT;
use super::ring::Tap;

/// How far ahead of the speakers the decoder keeps the music decoded, and
/// so scored, in seconds.
pub const REACH: f64 = 3.0;
/// How often the scorer hears the music, in seconds.
pub const STEP: f64 = 1.0 / 120.0;
/// How long a hit stays in the score after it has sounded, in seconds.
pub const KEEP: f64 = 6.0;

/// A hit in the score.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// When it sounds, as a count of frames: of the stream since it began
    /// (in the `Score`), or of the tap (in `Ahead`).
    pub at: u64,
    /// Which voice: 0 the kick, 1 the snare, 2 the hats, 3 the tune.
    pub voice: usize,
    /// How hard it was, 0..1.
    pub hit: f32,
    /// The tune's height when it was heard, 0..1 (what a note is played at).
    pub pitch: f32,
}

/// The score as the decoder writes it, shared with the render thread (and
/// never touched by the audio callback).
pub struct Score {
    /// Counts the times the stream has begun again (a file loaded or sought
    /// in, the demo started), each of which empties the score.
    pub epoch: u64,
    /// The frame of the tap that the stream's first frame went into, once
    /// the audio callback has begun it; `None` while it is not known.
    pub origin: Option<u64>,
    /// The hits heard, oldest first; and how far the stream has been heard,
    /// in its frames.
    pub hits: VecDeque<Hit>,
    pub heard: u64,
    /// The listener's settings, which the scorer hears with.
    pub sensitivity: f32,
    pub reactivity: f32,
}

impl Default for Score {
    fn default() -> Self {
        let a = Analysis::new();
        Self {
            epoch: 0,
            origin: None,
            hits: VecDeque::new(),
            heard: 0,
            sensitivity: a.sensitivity,
            reactivity: a.reactivity,
        }
    }
}

impl Score {
    /// The stream begins again, from frame `origin` of the tap if that is
    /// known: everything heard of the last one is forgotten.
    pub fn begin(&mut self, origin: Option<u64>) {
        self.epoch += 1;
        self.origin = origin;
        self.hits.clear();
        self.heard = 0;
    }

    /// Forget the hits that sounded `KEEP` seconds or more before frame
    /// `played` of the stream.
    pub fn forget(&mut self, played: u64, rate: u32) {
        let before = played.saturating_sub((KEEP * rate as f64) as u64);
        while self.hits.front().is_some_and(|h| h.at < before) {
            self.hits.pop_front();
        }
    }

    /// What is known of the music about frame `now` of the tap (`rate`
    /// frames a second): its hits from `KEEP` seconds before it on, as far
    /// as the stream has been heard. `None` while the stream's place in the
    /// tap is not known.
    pub fn ahead(&self, now: u64, rate: u32) -> Option<Ahead> {
        let origin = self.origin?;
        // (A snare is told a moment later than a kick, so the hits come in
        // a little out of order.)
        let mut hits: Vec<Hit> = self
            .hits
            .iter()
            .map(|h| Hit {
                at: origin + h.at,
                ..*h
            })
            .collect();
        hits.sort_by_key(|h| h.at);
        let mut ahead = Ahead::of(&hits, self.epoch, now, origin + self.heard, rate);
        ahead.since = ahead.since.max(origin);
        Some(ahead)
    }
}

/// What is known of the music about the render thread's analyser, which
/// has heard to frame `now` of the tap: every hit from `since` (lately)
/// to `reach` (still to come), all as frames of the tap.
#[derive(Clone, Debug, Default)]
pub struct Ahead {
    /// The stream it is of (see `Score::epoch`).
    pub epoch: u64,
    pub now: u64,
    pub since: u64,
    pub reach: u64,
    /// Frames a second.
    pub rate: f32,
    /// Oldest first.
    pub hits: Vec<Hit>,
}

impl Ahead {
    /// From the hits of a whole stream (as frames of the tap, oldest first),
    /// those from `KEEP` seconds before `now` up to `reach`.
    pub fn of(hits: &[Hit], epoch: u64, now: u64, reach: u64, rate: u32) -> Self {
        let from = now.saturating_sub((KEEP * rate as f64) as u64);
        let first = hits.partition_point(|h| h.at < from);
        let last = hits.partition_point(|h| h.at <= reach);
        Self {
            epoch,
            now,
            since: from,
            reach,
            rate: rate as f32,
            hits: hits[first..last.max(first)].to_vec(),
        }
    }

    /// Seconds from now to frame `at` of the tap (less than 0: since).
    pub fn secs(&self, at: u64) -> f64 {
        (at as f64 - self.now as f64) / self.rate.max(1.0) as f64
    }
}

/// The analyser that hears ahead.
pub struct Scorer {
    analysis: Analysis,
    tap: Tap,
    rate: u32,
    /// Frames to a step.
    step: u64,
    /// Frames of the stream heard since it began, and at which the next
    /// step is taken.
    fed: u64,
    next: u64,
    /// Each voice's count of hits when last seen.
    counts: [f32; 4],
}

impl Scorer {
    pub fn new(rate: u32) -> Self {
        let tap = Tap::new();
        tap.set_rate(rate);
        let step = (STEP * rate as f64).round().max(1.0) as u64;
        Self {
            analysis: Analysis::new(),
            tap,
            rate,
            step,
            fed: 0,
            next: step,
            counts: [0.0; 4],
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Hear with the listener's settings.
    pub fn tune(&mut self, sensitivity: f32, reactivity: f32) {
        self.analysis.sensitivity = sensitivity;
        self.analysis.reactivity = reactivity;
    }

    /// The stream begins again: its frames are counted from here. (What has
    /// been learned of the music is kept, as the render thread's analyser
    /// keeps it when a file is sought in.)
    pub fn begin(&mut self) {
        self.fed = 0;
        self.next = self.step;
    }

    /// How much of the stream has been heard, in frames.
    pub fn heard(&self) -> u64 {
        self.fed
    }

    /// Hear `frames` more of the stream (interleaved stereo), adding the
    /// hits heard in them to `out`.
    pub fn hear(&mut self, frames: &[f32], out: &mut Vec<Hit>) {
        let mut rest = &frames[..frames.len() & !1];
        while !rest.is_empty() {
            let n = (((self.next - self.fed) * 2) as usize).min(rest.len());
            self.tap.push_interleaved(&rest[..n], 2);
            self.fed += (n / 2) as u64;
            rest = &rest[n..];
            if self.fed >= self.next {
                self.analysis
                    .update(Some(&self.tap), self.step as f32 / self.rate as f32);
                self.collect(out);
                self.next += self.step;
            }
        }
    }

    /// The hits told since the last step, placed where they sounded.
    fn collect(&mut self, out: &mut Vec<Hit>) {
        let a = &self.analysis;
        let onsets = [&a.onsets[0], &a.onsets[1], &a.onsets[2], &a.note];
        for (v, o) in onsets.into_iter().enumerate() {
            let new = (o.count - self.counts[v]).clamp(0.0, 4.0) as usize;
            self.counts[v] = o.count;
            // A snare, a hat or a note is told a moment after it sounds (as
            // the conductor places them).
            let wait = if v == 0 { 0.0 } else { SNARE_WAIT };
            for k in (0..new).rev() {
                if o.ages[k] >= AGE_CAP {
                    continue;
                }
                let back = ((o.ages[k] + wait) as f64 * self.rate as f64).round() as u64;
                out.push(Hit {
                    at: self.fed.saturating_sub(back),
                    voice: v,
                    hit: o.hits[k],
                    pitch: a.pitch,
                });
            }
        }
    }
}

/// The hits of a whole stream (interleaved stereo at `rate`), heard at once,
/// oldest first: the score of music that is all to hand (the headless
/// renderer's demo, the tests').
pub fn score(frames: &[f32], rate: u32, sensitivity: f32, reactivity: f32) -> Vec<Hit> {
    let mut scorer = Scorer::new(rate);
    scorer.tune(sensitivity, reactivity);
    let mut hits = Vec::new();
    scorer.hear(frames, &mut hits);
    hits.sort_by_key(|h| h.at);
    hits
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::audio::analysis::tests::demo;
    use crate::audio::demo::DemoSynth;

    /// The demo (or one voice of it) for `seconds`, as 48 kHz stereo.
    pub fn demo_audio(solo: Option<usize>, seconds: f64) -> Vec<f32> {
        let mut synth = DemoSynth::new(48_000);
        match solo {
            Some(voice) if voice >= synth.voices.len() => synth.voices[3] = false,
            Some(voice) => synth.voices = std::array::from_fn(|i| i == voice),
            None => {}
        }
        let mut audio = vec![0.0f32; (seconds * 48_000.0).round() as usize * 2];
        synth.render(&mut audio);
        audio
    }

    /// The scorer, hearing the demo at its own steady pace and all at once,
    /// hears the hits the render thread's analyser hears frame by frame, and
    /// places them where that analyser does.
    #[test]
    fn the_scorer_hears_what_the_analyser_hears() {
        const SECONDS: f32 = 60.0;
        let fps = 60.0;
        let score = score(&demo_audio(None, SECONDS as f64 + 1.0), 48_000, 1.0, 0.5);
        // What the render thread's analyser hears, as the conductor places
        // it: each hit's voice and frame.
        let mut heard: Vec<(usize, f64)> = Vec::new();
        let mut counts = [0.0f32; 4];
        demo(None, SECONDS, fps, |frame, a| {
            let now = ((frame + 1) as f64 * 48_000.0 / fps as f64).round();
            let onsets = [&a.onsets[0], &a.onsets[1], &a.onsets[2], &a.note];
            for (v, o) in onsets.into_iter().enumerate() {
                let new = (o.count - counts[v]).clamp(0.0, 4.0) as usize;
                counts[v] = o.count;
                let wait = if v == 0 { 0.0 } else { SNARE_WAIT };
                for &age in o.ages.iter().take(new) {
                    if age < AGE_CAP {
                        heard.push((v, now - (age + wait) as f64 * 48_000.0));
                    }
                }
            }
        });
        let within = |v: usize, at: f64, ms: f64| {
            score
                .iter()
                .any(|h| h.voice == v && (h.at as f64 - at).abs() <= ms * 48.0)
        };
        for (v, name) in ["kicks", "snares", "hats", "notes"].iter().enumerate() {
            let ours: Vec<f64> = heard
                .iter()
                .filter(|h| h.0 == v && h.1 > 4.0 * 48_000.0)
                .map(|h| h.1)
                .collect();
            let found = ours.iter().filter(|&&at| within(v, at, 25.0)).count();
            let theirs = score
                .iter()
                .filter(|h| {
                    h.voice == v && h.at as f64 > 4.0 * 48_000.0 && h.at as f64 <= (SECONDS as f64 - 0.5) * 48_000.0
                })
                .count();
            println!(
                "{name}: the analyser heard {}, the scorer {theirs}; {found} of the analyser's within 25 ms of the scorer's",
                ours.len()
            );
            assert!(
                found as f64 >= 0.9 * ours.len() as f64,
                "{name}: only {found} of {} heard by the scorer",
                ours.len()
            );
            assert!(
                (theirs as f64 - ours.len() as f64).abs() <= 0.1 * ours.len() as f64 + 2.0,
                "{name}: the scorer heard {theirs}, the analyser {}",
                ours.len()
            );
        }
    }

    /// The score, read about a moment, holds what was heard lately and what
    /// is to come, as far as it reaches.
    #[test]
    fn the_score_is_read_about_now() {
        let mut s = Score::default();
        s.begin(Some(1000));
        for at in [0u64, 100, 48_000, 96_000, 300_000, 400_000] {
            s.hits.push_back(Hit {
                at,
                voice: 0,
                hit: 1.0,
                pitch: 0.0,
            });
        }
        s.heard = 350_000;
        let a = s.ahead(1000 + 300_000, 48_000).unwrap();
        let ats: Vec<u64> = a.hits.iter().map(|h| h.at - 1000).collect();
        // Six seconds back reaches to 12_000; the score has been heard to
        // 350_000, short of the last hit.
        assert_eq!(ats, vec![48_000, 96_000, 300_000]);
        assert_eq!((a.since, a.reach), (13_000, 351_000));
        assert!((a.secs(1000 + 348_000) - 1.0).abs() < 1e-9);
        s.forget(300_000, 48_000);
        assert_eq!(s.hits.front().map(|h| h.at), Some(48_000));
        s.begin(None);
        assert!(s.ahead(0, 48_000).is_none());
    }
}
