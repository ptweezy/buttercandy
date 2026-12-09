//! Refrain's form: which stretches of the music come back, and when.
//!
//! Four times a second this driver sums up what it has heard: which pitch
//! classes sounded (the chroma) and the shape of the spectrum (the timbre),
//! as one direction, so that two moments can be compared by the angle
//! between them. It keeps six minutes of these, with how much of each voice
//! there was.
//!
//! Every moment is compared with every one before it, and the comparison is
//! carried along each lag: how much the last few seconds resemble the few
//! seconds that ended that long before (the diagonals of a self-similarity
//! matrix, as in Foote, 1999). A lag at which that stands out from the rest
//! is a stretch of the music coming back. While it holds, it is a run; once
//! it has held long enough, it is drawn as an arch from the stretch then to
//! the stretch now, as wide at each foot as the stretch is long (as in
//! Wattenberg's "The Shape of Song", 2002). A run that grows as long as its
//! lag is a stretch repeating back to back: it is closed as one arch and
//! goes on as the next, so that a loop is drawn as a chain of equal arches.
//!
//! The chroma counts only as far as the moment is tonal (a bass line or a
//! tune is playing): the chroma of drums alone is noise, and so drums alone
//! are never heard as coming back, however alike their timbre.

use std::collections::VecDeque;

use super::driver::{DATA_LEN, Driver, PARAMS};
use crate::audio::analysis::Analysis;

/// Moments a second, and how many are kept: six minutes.
pub const RATE: f32 = 4.0;
const KEEP: usize = 1440;
/// How many moments a comparison along a lag looks back over (three
/// seconds), and so how quickly it forgets.
const SMOOTH: f32 = 12.0;
/// The shortest lag that counts as the music coming back: eight seconds,
/// since a bar or two repeating is not yet a refrain.
const SHORTEST: usize = 32;
/// How alike the last few seconds must be to the few seconds a lag before,
/// at least, and how far above the other lags, in standard deviations, for
/// a run to begin there (a song that is one loop throughout is alike at
/// every lag, and then no lag stands out); and for one to go on, which is
/// less (so that it does not break up wherever it wavers).
const ALIKE: f32 = 0.7;
const STANDS: f32 = 2.0;
const KEEPS: f32 = 1.0;
/// How far below that a single moment may fall and still be part of the
/// stretch, when finding where a run began and ended.
const SLACK: f32 = 0.2;
/// How many moments a run must hold to be drawn (three seconds), how far
/// its lag may move from moment to moment and still be the same run, how
/// far apart two runs' lags must be (a beat or two either way is alike in
/// most music, and is the same run), and how many runs are followed at
/// once.
const HOLD: u64 = 12;
const DRIFT: usize = 2;
const APART: usize = 6;
const RUNS: usize = 4;
/// Arches kept.
const ARCS: usize = 200;
/// Where the arches start in the table: each moment has two texels before
/// it, each arch one after.
pub const ARC_TABLE: usize = 4096;
/// Bands of the timbre, from 40 Hz to 12 kHz.
const BANDS: usize = 12;

struct Moment {
    /// Chroma and timbre, each centered and of unit length, weighted so
    /// that the dot product of two is 0.6 of their chroma's correlation and
    /// 0.4 of their timbre's.
    feature: [f32; 24],
    /// Kick, snare and hats (the hardest hit), the bass line and the tune.
    voices: [f32; 5],
    level: f32,
}

#[derive(Clone, Copy, Debug)]
struct Run {
    lag: usize,
    /// The first and last moments of the later stretch.
    from: u64,
    to: u64,
    /// How alike the lag had to be when the run was found.
    bar: f32,
}

impl Run {
    fn long(&self) -> u64 {
        self.to + 1 - self.from
    }
}

pub struct Form {
    moments: VecDeque<Moment>,
    /// The number the next moment will have, counting from the first.
    next: u64,
    /// How alike the recent past is to the past `lag` moments before it,
    /// for every lag.
    lags: Vec<f32>,
    runs: Vec<Run>,
    arcs: VecDeque<Run>,
    // What is being summed up for the moment under way.
    chroma: [f32; 12],
    bands: [f32; BANDS],
    voices: [f32; 5],
    level: f32,
    frames: u32,
    due: f32,
    counts: [f32; 3],
    started: bool,
    written: usize,
    table: Vec<f32>,
    fresh: bool,
}

impl Default for Form {
    fn default() -> Self {
        Self::new()
    }
}

/// Center `v` (take out its mean) and scale it to length `weight`.
fn center(v: &mut [f32], weight: f32) {
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    for x in v.iter_mut() {
        *x -= mean;
    }
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    let k = if norm > 1e-6 { weight / norm } else { 0.0 };
    for x in v {
        *x *= k;
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Form {
    pub fn new() -> Form {
        Form {
            moments: VecDeque::with_capacity(KEEP + 1),
            next: 0,
            lags: vec![0.0; KEEP + 1],
            runs: Vec::new(),
            arcs: VecDeque::with_capacity(ARCS + 1),
            chroma: [0.0; 12],
            bands: [0.0; BANDS],
            voices: [0.0; 5],
            level: 0.0,
            frames: 0,
            due: 0.0,
            counts: [0.0; 3],
            started: false,
            written: 0,
            table: vec![0.0; DATA_LEN],
            fresh: true,
        }
    }

    /// The number of the oldest moment kept.
    fn first(&self) -> u64 {
        self.next - self.moments.len() as u64
    }

    fn at(&self, n: u64) -> Option<&Moment> {
        let first = self.first();
        (n >= first && n < self.next).then(|| &self.moments[(n - first) as usize])
    }

    /// How alike moment `n` is to the one `lag` before it, if both are kept.
    fn alike(&self, n: u64, lag: usize) -> Option<f32> {
        let now = self.at(n)?;
        let then = self.at(n.checked_sub(lag as u64)?)?;
        Some(now.feature.iter().zip(&then.feature).map(|(a, b)| a * b).sum())
    }

    /// Whether moment `n` is near enough to the one `lag` before it to be
    /// part of a run found at `bar`: it, or one of its neighbors (a moment
    /// may straddle a change that its return does not).
    fn holds(&self, n: u64, lag: usize, bar: f32) -> bool {
        [n.wrapping_sub(1), n, n + 1]
            .iter()
            .any(|&m| self.alike(m, lag).is_some_and(|a| a >= bar - SLACK))
    }

    /// Close the moment under way: sum it up, compare it with the past, and
    /// follow the runs.
    fn close(&mut self) {
        let frames = self.frames.max(1) as f32;
        let mut feature = [0.0; 24];
        feature[..12].copy_from_slice(&self.chroma);
        // The timbre: the log of each band's energy.
        for (f, e) in feature[12..].iter_mut().zip(self.bands) {
            *f = (e / frames + 1e-12).log10();
        }
        let mut voices = self.voices;
        voices[3] /= frames;
        voices[4] /= frames;
        let tonal = smoothstep(0.03, 0.2, voices[3].max(voices[4]));
        center(&mut feature[..12], 0.6f32.sqrt() * tonal);
        center(&mut feature[12..], 0.4f32.sqrt());
        let n = self.next;

        // Along every lag, how alike now is to then.
        let keep = 1.0 - (-1.0 / SMOOTH).exp();
        let len = self.moments.len();
        for lag in 1..=len {
            let then = &self.moments[len - lag].feature;
            let alike: f32 = feature.iter().zip(then).map(|(a, b)| a * b).sum();
            self.lags[lag] += (alike - self.lags[lag]) * keep;
        }
        if len == KEEP {
            self.moments.pop_front();
        }
        self.moments.push_back(Moment {
            feature,
            voices,
            level: self.level / frames,
        });
        self.next += 1;
        self.chroma = [0.0; 12];
        self.bands = [0.0; BANDS];
        self.voices = [0.0; 5];
        self.level = 0.0;
        self.frames = 0;

        // The lags at which the last few seconds stand out as having been
        // heard before: alike enough, more alike than most lags are, and
        // the most alike of the lags near them. (Only lags that have been
        // compared for long enough to say.)
        let reach = len.saturating_sub(SMOOTH as usize * 2).min(KEEP - 1);
        if reach < SHORTEST + APART {
            return self.write();
        }
        let lags = &self.lags[SHORTEST..=reach];
        let mean = lags.iter().sum::<f32>() / lags.len() as f32;
        let spread = (lags.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / lags.len() as f32).sqrt();
        let (bar, keeps) = (
            ALIKE.max(mean + STANDS * spread),
            (ALIKE - 0.1).max(mean + KEEPS * spread),
        );
        let best = |lags: &[f32], lo: usize, hi: usize| {
            (lo.max(SHORTEST)..=hi.min(reach)).max_by(|&a, &b| lags[a].total_cmp(&lags[b]))
        };
        let mut found: Vec<usize> = (SHORTEST..=reach)
            .filter(|&lag| {
                self.lags[lag] > bar && best(&self.lags, lag.saturating_sub(APART), lag + APART) == Some(lag)
            })
            .collect();
        found.sort_by(|&a, &b| self.lags[b].total_cmp(&self.lags[a]));

        // Each run follows the most alike lag near its own, while that is
        // alike enough to keep it. One that has grown as long as its lag
        // is a stretch repeating back to back: it is closed there, and the
        // next stretch goes on as a run of its own.
        let mut runs = Vec::new();
        for mut run in std::mem::take(&mut self.runs) {
            match best(&self.lags, run.lag.saturating_sub(DRIFT), run.lag + DRIFT) {
                Some(lag) if self.lags[lag] >= keeps => {
                    found.retain(|f| f.abs_diff(lag) > APART);
                    run.lag = lag;
                    run.to = n;
                    if run.long() >= lag as u64 {
                        let whole = Run {
                            to: run.from + lag as u64 - 1,
                            ..run
                        };
                        self.keep_arc(whole);
                        run.from = whole.to + 1;
                    }
                    runs.push(run);
                }
                _ => {
                    // It ended at the last moment that is still alike.
                    while run.to > run.from && !self.holds(run.to, run.lag, run.bar) {
                        run.to -= 1;
                    }
                    if run.long() >= HOLD {
                        self.keep_arc(run);
                    }
                }
            }
        }
        // A new run began where the stretch began to come back: the
        // comparison along its lag takes a while to rise, so look back,
        // though not into an arch already drawn at that lag.
        for lag in found.into_iter().take(RUNS.saturating_sub(runs.len())) {
            let since = self
                .arcs
                .iter()
                .filter(|a| a.lag.abs_diff(lag) <= APART)
                .map(|a| a.to + 1)
                .max()
                .unwrap_or(0);
            let mut from = n;
            let mut misses = 0;
            let mut m = n;
            while m > since.max(n.saturating_sub(4 * SMOOTH as u64)) && misses < 3 {
                m -= 1;
                if self.alike(m, lag).is_some_and(|a| a >= bar - SLACK) {
                    from = m;
                    misses = 0;
                } else {
                    misses += 1;
                }
            }
            runs.push(Run { lag, from, to: n, bar });
        }
        self.runs = runs;
        self.write();
    }

    fn keep_arc(&mut self, run: Run) {
        self.arcs.push_back(run);
        if self.arcs.len() > ARCS {
            self.arcs.pop_front();
        }
    }

    /// The table: two texels a moment, oldest first (kick, snare, hats and
    /// bass; tune and level), then from ARC_TABLE a texel an arch (where its
    /// earlier stretch begins and where its later one does, in moments from
    /// the oldest kept, how long they are, and 1 while the run is still
    /// going on).
    fn write(&mut self) {
        let first = self.first();
        for (i, m) in self.moments.iter().enumerate() {
            let v = m.voices;
            self.table[i * 8..i * 8 + 8].copy_from_slice(&[v[0], v[1], v[2], v[3], v[4], m.level, 0.0, 0.0]);
        }
        let live = self.runs.iter().filter(|r| r.long() >= HOLD);
        let all = self.arcs.iter().map(|r| (r, 0.0)).chain(live.map(|r| (r, 1.0)));
        let mut k = 0;
        for (run, live) in all {
            let later = run.from as f32 - first as f32;
            if later + (run.long() as f32) < 0.0 {
                continue;
            }
            let i = (ARC_TABLE + k) * 4;
            self.table[i..i + 4].copy_from_slice(&[later - run.lag as f32, later, run.long() as f32, live]);
            k += 1;
        }
        self.written = k;
        self.fresh = true;
    }
}

impl Driver for Form {
    fn update(&mut self, analysis: &Analysis, dt: f32) {
        let drums = [&analysis.onsets[0], &analysis.onsets[1], &analysis.onsets[2]];
        if !self.started {
            self.counts = drums.map(|d| d.count);
            self.started = true;
        }
        // Time stands still in silence: no moments are kept of it.
        if analysis.idle < 0.5 {
            for (c, a) in self.chroma.iter_mut().zip(&analysis.chroma) {
                *c += a;
            }
            let (mags, bin_hz) = (analysis.mags(), analysis.bin_hz());
            for (b, band) in self.bands.iter_mut().enumerate() {
                let edge = |b: usize| 40.0 * 300f32.powf(b as f32 / BANDS as f32) / bin_hz;
                let hi = (edge(b + 1) as usize).min(mags.len());
                let lo = (edge(b) as usize).min(hi);
                *band += mags[lo..hi].iter().map(|m| m * m).sum::<f32>();
            }
            for (v, drum) in drums.iter().enumerate() {
                let new = (drum.count - self.counts[v]).clamp(0.0, 4.0) as usize;
                for &hit in &drum.hits[..new] {
                    self.voices[v] = self.voices[v].max(hit);
                }
            }
            self.voices[3] += analysis.bassline;
            self.voices[4] += analysis.melody;
            self.level += analysis.level;
            self.frames += 1;
            self.due += dt * RATE;
        }
        self.counts = drums.map(|d| d.count);
        if self.due >= 1.0 {
            self.due = (self.due - 1.0).min(1.0);
            self.close();
        }
    }

    fn params(&self) -> [[f32; 4]; PARAMS] {
        let mut p = [[0.0; 4]; PARAMS];
        p[0] = [
            self.moments.len() as f32,
            self.due,
            self.written as f32,
            self.first() as f32,
        ];
        p[1] = [RATE, ARC_TABLE as f32, 0.0, 0.0];
        p
    }

    fn take_data(&mut self) -> Option<&[f32]> {
        std::mem::take(&mut self.fresh).then_some(&self.table[..])
    }

    fn resend(&mut self) {
        self.fresh = true;
    }

    fn listens(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::analysis::tests::demo;

    /// The demo's sections loop every 48 bars (about 93 seconds at 124
    /// beats a minute) after a 4-bar intro: once the loop comes round
    /// again, the arches join each section to its return.
    #[test]
    fn the_demo_loop_is_heard_coming_back() {
        let mut form = Form::new();
        demo(None, 170.0, 30.0, |_, a| form.update(a, 1.0 / 30.0));
        let lap = (48.0 * 4.0 * 60.0 / 124.0 * RATE) as usize;
        let back: u64 = form
            .arcs
            .iter()
            .chain(&form.runs)
            .filter(|r| r.lag.abs_diff(lap) <= 4)
            .map(|r| r.long())
            .sum();
        let arcs: Vec<_> = form
            .arcs
            .iter()
            .chain(&form.runs)
            .map(|r| (r.lag, r.from, r.long()))
            .collect();
        assert!(back > 160, "{back} moments heard coming back a lap later, of {arcs:?}");
    }

    /// The hats alone, the same hit after hit, are alike at every lag, so
    /// no lag stands out.
    #[test]
    fn a_loop_without_form_has_no_arches() {
        let mut form = Form::new();
        demo(Some(2), 60.0, 30.0, |_, a| form.update(a, 1.0 / 30.0));
        let arcs: Vec<_> = form
            .arcs
            .iter()
            .chain(&form.runs)
            .map(|r| (r.lag, r.from, r.long()))
            .collect();
        let long: u64 = form.arcs.iter().chain(&form.runs).map(|r| r.long()).sum();
        assert!(long < 40, "{arcs:?}");
    }
}
