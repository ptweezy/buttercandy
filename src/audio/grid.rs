//! The grid the music is played on: how fast the beat goes, where it falls,
//! and which beat begins the bar.
//!
//! The drum detectors say that something was hit; the grid says where in the
//! music that was. A preset that knows the grid can put a hit at its place in
//! the bar, keep time with the music rather than with the clock, or tell a
//! fill from the groove it breaks.
//!
//! It listens to the same new sound the detectors do (how far each band has
//! risen above where it was a moment ago), so that a kick on the beat is
//! found on the grid's beat, and not some milliseconds to one side of it.
//! From the last ten seconds of that it works out the tempo: the lag at which
//! the music best repeats itself (by autocorrelation), with a preference for
//! the tempos music is usually played at and for a beat that also repeats
//! in twos and fours. Then where the beats fall: the offset at which a comb
//! of that period catches the most new sound. A clock runs at the tempo and
//! is nudged toward the beats it finds, never backward, so the beat count
//! only ever climbs. Which beat begins the bar it learns over a few bars: a
//! backbeat's snare or clap lands on the second and fourth, chords tend to
//! change on the first, and so does the heaviest kick.

/// Samples of onset strength a second: the grid's resolution in time.
const RATE: f64 = 100.0;
/// How many it keeps: the stretch of music the tempo is worked out from.
const SPAN: usize = 1024;
/// How many it needs before it looks for a tempo at all.
const LEAST: usize = 300;
/// The beat periods considered, in samples: from 200 down to 50 beats a
/// minute.
const SHORTEST: usize = 30;
const LONGEST: usize = 120;
/// Lags the autocorrelation is taken to: four beats of the slowest tempo.
const LAGS: usize = 4 * LONGEST + 2;
/// The beat period music is most often played at, in samples (120 beats a
/// minute), and how far from it, in octaves, a tempo is still likely. (So
/// very fast music, drum and bass at 170 and up, may be counted at half
/// speed, as many listeners feel it: a beat is then a kick and a snare.)
const LIKELY: f32 = 50.0;
const SPREAD: f32 = 1.0;
/// How often the tempo and the beats are looked for again, in seconds.
const EVERY: f32 = 0.1;
/// How far back the beats are looked for, in samples.
const BACK: usize = 400;
/// Beats in a bar. (The grid assumes four: most music is in four, and a
/// waltz drawn in four is still a waltz drawn steadily.)
pub const METER: i64 = 4;
/// The bands the new sound is weighed in, Hz, and the weight of each.
pub const BANDS: [(f32, f32); 5] = [
    (30.0, 150.0),
    (150.0, 400.0),
    (400.0, 1200.0),
    (1200.0, 3500.0),
    (3500.0, 14_000.0),
];
const WEIGHTS: [f32; 5] = [1.0, 0.6, 0.8, 0.8, 0.6];
/// How much longer than a kick a snare takes to be confirmed, in seconds
/// (the detectors' wait: see `CONFIRM` in analysis.rs). A snare is placed
/// that much earlier, where it was heard.
pub const SNARE_WAIT: f32 = 0.02;

pub struct Grid {
    /// Beats a minute.
    pub tempo: f32,
    /// How far through the beat the music is, 0..1: 0 on the beat.
    pub beat: f32,
    /// How far through the bar, 0..1: 0 on its first beat.
    pub bar: f32,
    /// Bars begun so far: a whole number.
    pub bars: f32,
    /// Which beat of the bar it is, 0 to 3.
    pub beat_of_bar: f32,
    /// How firmly the grid has hold of the music, 0..1: near 0 when there
    /// is no steady beat to find (silence, a rubato piano, a drone), and
    /// above about 0.5 once the beat is plain.
    pub lock: f32,

    /// Onset strength: a ring of SPAN samples, where the next one goes, and
    /// how many have been written (up to SPAN).
    strength: Vec<f32>,
    head: usize,
    filled: usize,
    /// Seconds heard, the time and strength of the last frame, the time the
    /// next sample is due, and the time since the last look for the beat.
    time: f64,
    last: (f64, f32),
    due: f64,
    since: f32,
    /// Each band's level at its loudest lately.
    peaks: [f32; 5],
    /// Scratch for a look: the strength in order, oldest first, with its
    /// slow trend taken out; its autocorrelation; and the comb's catch at
    /// each offset.
    flat: Vec<f32>,
    acf: Vec<f32>,
    comb: Vec<f32>,
    /// How strongly each beat period has stood out lately.
    salience: Vec<f32>,
    /// The beat period, in seconds, and in samples the whole number of
    /// them it was last settled on (0 before it has been).
    period: f64,
    lag: usize,
    /// Beats counted so far, with the fraction of the one under way; and
    /// how far the clock still has to be nudged, in beats.
    beats: f64,
    nudge: f64,
    /// How far off the beats the clock has been found lately, in beats: a
    /// clock that has hold of the music is found where it should be, look
    /// after look.
    wander: f32,
    /// How much each of the four beats of a bar has looked like its first,
    /// beat by beat of the music: kicks on it, snares on it, and chords
    /// changing on it.
    kicks: [f32; 4],
    snares: [f32; 4],
    changes: [f32; 4],
    /// Which of the four begins the bar, and a rival for that place with
    /// the beats it has led for.
    first: usize,
    rival: (usize, u32),
}

impl Grid {
    /// Sets the grid to what a recording says it was, for replaying one.
    #[cfg(test)]
    pub fn replay(&mut self, beats: f64, period: f32, tempo: f32, lock: f32, first: usize) {
        self.beats = beats;
        self.period = period as f64;
        self.tempo = tempo;
        self.lock = lock;
        self.first = first;
    }

    pub fn new() -> Self {
        Self {
            tempo: 120.0,
            beat: 0.0,
            bar: 0.0,
            bars: 0.0,
            beat_of_bar: 0.0,
            lock: 0.0,
            strength: vec![0.0; SPAN],
            head: 0,
            filled: 0,
            time: 0.0,
            last: (0.0, 0.0),
            due: 0.0,
            since: 0.0,
            peaks: [0.0; 5],
            flat: vec![0.0; SPAN],
            acf: vec![0.0; LAGS + 1],
            comb: vec![0.0; LONGEST + 2],
            salience: vec![0.0; LONGEST + 1],
            period: 0.5,
            lag: 0,
            beats: 0.0,
            nudge: 0.0,
            wander: 0.25,
            kicks: [0.0; 4],
            snares: [0.0; 4],
            changes: [0.0; 4],
            first: 0,
            rival: (0, 0),
        }
    }

    /// The beat period in seconds.
    pub fn period(&self) -> f32 {
        self.period as f32
    }

    /// Beats counted so far, with the fraction of the one under way: a clock
    /// that only ever runs forward, whatever the grid decides about bars.
    pub fn beats(&self) -> f64 {
        self.beats
    }

    /// Which beat of four begins the bar: a bar begins wherever `beats()` is
    /// this plus a multiple of four.
    pub fn first(&self) -> usize {
        self.first
    }

    /// Advance by `dt` seconds. `flux` is how far each of `BANDS` has risen
    /// above where it was a moment ago and `level` how loud it is (both as
    /// the norm of the FFT bins in it); `kick` and `snare` the strength of a
    /// hit of each recorded this frame, if one was; `chord` how many
    /// seconds ago the chord changed, if the change was told this frame;
    /// `live` whether music is playing.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        flux: &[f32; 5],
        level: &[f32; 5],
        kick: Option<f32>,
        snare: Option<f32>,
        chord: Option<f32>,
        live: bool,
        dt: f32,
    ) {
        let dt = dt.max(1e-4);
        self.time += dt as f64;

        // ---- onset strength, at RATE samples a second -----------------------
        // Each band's new sound against its own loudness, so that a quiet
        // hat counts beside a loud pad; and compressed, so that one huge kick
        // does not stand for the whole pattern.
        let mut strength = 0.0;
        for (b, (&flux, &level)) in flux.iter().zip(level).enumerate() {
            self.peaks[b] = level.max(self.peaks[b] * (-dt * 0.5).exp());
            let rise = flux / self.peaks[b].max(1e-4);
            strength += WEIGHTS[b] * (1.0 + 4.0 * rise).ln();
        }
        if !live {
            strength = 0.0;
        }
        let (t0, v0) = self.last;
        while self.due <= self.time {
            let f = ((self.due - t0) / (self.time - t0).max(1e-9)).clamp(0.0, 1.0) as f32;
            self.strength[self.head] = v0 + (strength - v0) * f;
            self.head = (self.head + 1) % SPAN;
            self.filled = (self.filled + 1).min(SPAN);
            self.due += 1.0 / RATE;
        }
        self.last = (self.time, strength);

        // ---- the clock ------------------------------------------------------
        // Running at the tempo, and nudged toward the beats as they are found,
        // a quarter of a second at a time; but never backward, and never at
        // less than a quarter of its pace, so the count only climbs.
        let step = dt as f64 / self.period;
        let take = self.nudge * (dt as f64 / 0.25).min(1.0);
        self.nudge -= take;
        let before = self.beats;
        self.beats += (step + take).max(step * 0.25);
        if self.beats.floor() > before.floor() {
            self.on_beat();
        }

        // ---- the first beat of the bar ---------------------------------------
        if let Some(strength) = kick {
            Self::place(&mut self.kicks, self.beats, strength);
        }
        if let Some(strength) = snare {
            let heard = self.beats - SNARE_WAIT as f64 / self.period;
            Self::place(&mut self.snares, heard, strength);
        }
        if let Some(ago) = chord
            && live
        {
            Self::place(&mut self.changes, self.beats - ago as f64 / self.period, 1.0);
        }

        // ---- looking for the beat ---------------------------------------------
        self.since += dt;
        if live && self.since >= EVERY && self.filled >= LEAST {
            self.since = 0.0;
            self.look();
        }
        if !live {
            // Nothing to hold on to: the clock runs on at the last tempo.
            self.lock *= (-dt / 1.2).exp();
        }

        let whole = self.beats.floor();
        let counted = whole as i64 - self.first as i64;
        let of_bar = counted.rem_euclid(METER);
        self.beat = (self.beats - whole) as f32;
        self.beat_of_bar = of_bar as f32;
        self.bar = (of_bar as f32 + self.beat) / METER as f32;
        self.bars = counted.div_euclid(METER) as f32;
        self.tempo = (60.0 / self.period) as f32;
    }

    /// Count a hit at `beats` toward the beat of four it lands on, if it
    /// lands near enough to one.
    fn place(tally: &mut [f32; 4], beats: f64, strength: f32) {
        let nearest = beats.round();
        let off = (beats - nearest).abs() as f32;
        if off < 0.2 {
            tally[(nearest as i64).rem_euclid(4) as usize] += strength * (1.0 - off / 0.2);
        }
    }

    /// A beat has just begun.
    fn on_beat(&mut self) {
        // What a bar of music ago looked like counts for less: about six
        // bars' worth is remembered.
        for tally in [&mut self.kicks, &mut self.snares, &mut self.changes] {
            for v in tally.iter_mut() {
                *v *= 0.95;
            }
        }
        self.choose_first();
    }

    /// Forget which beat looked like the first: at a new tempo, the beats
    /// it was learned from are not this music's.
    fn forget_bars(&mut self) {
        self.kicks = [0.0; 4];
        self.snares = [0.0; 4];
        self.changes = [0.0; 4];
        self.rival = (self.first, 0);
    }

    /// How much beat `d` of four looks like the first of the bar.
    fn firstness(&self, d: usize) -> f32 {
        let at = |tally: &[f32; 4], i: usize| tally[(d + i) % 4];
        let total = |tally: &[f32; 4]| tally.iter().sum::<f32>();
        let most = |tally: &[f32; 4]| tally.iter().cloned().fold(0.0, f32::max);
        // A backbeat: snares on the second and fourth, not the first and third.
        let backbeat = (at(&self.snares, 1) + at(&self.snares, 3) - at(&self.snares, 0) - at(&self.snares, 2))
            / (total(&self.snares) + 1e-3);
        // The harmony changes on it, and the kick is heaviest on it.
        let change = (self.changes[d] - total(&self.changes) / 4.0) / (most(&self.changes) + 1e-3);
        let kick = (self.kicks[d] - total(&self.kicks) / 4.0) / (most(&self.kicks) + 1e-3);
        backbeat + 1.2 * change + 0.5 * kick
    }

    /// Settle which beat begins the bar: another takes the place only after
    /// it has looked more like it for four beats running.
    fn choose_first(&mut self) {
        let best = (0..4)
            .max_by(|&a, &b| self.firstness(a).total_cmp(&self.firstness(b)))
            .unwrap_or(0);
        if best != self.first && self.firstness(best) > self.firstness(self.first) + 0.15 {
            // (A beat and the one half a bar from it can look much alike,
            // and lead by turns: that is one run, not two.)
            if self.rival.0 == best || self.rival.0 == (best + 2) % 4 {
                self.rival = (best, self.rival.1 + 1);
            } else {
                self.rival = (best, 1);
            }
            if self.rival.1 >= 4 {
                self.first = best;
                self.rival = (best, 0);
            }
        } else {
            self.rival.1 = 0;
        }
    }

    /// Look for the tempo and the beats in what has been heard.
    fn look(&mut self) {
        let n = self.filled;
        // In order, oldest first, less its trend over a third of a second
        // (what is left is the onsets, standing up out of the noise).
        for i in 0..n {
            self.flat[i] = self.strength[(self.head + SPAN - n + i) % SPAN];
        }
        let half = 16;
        let mut sum: f32 = self.flat[..half.min(n)].iter().sum();
        let mut count = half.min(n) as f32;
        let mut detrended = [0.0f32; SPAN];
        for i in 0..n {
            if i + half < n {
                sum += self.flat[i + half];
                count += 1.0;
            }
            if i > half {
                sum -= self.flat[i - half - 1];
                count -= 1.0;
            }
            detrended[i] = (self.flat[i] - sum / count).max(0.0);
        }
        let o = &detrended[..n];
        let energy = o.iter().sum::<f32>() / n as f32;
        if energy < 1e-4 {
            self.lock *= 0.9;
            return;
        }

        // ---- the tempo --------------------------------------------------------
        let lags = LAGS.min(n - 1);
        for lag in 1..=lags {
            let s: f32 = o[lag..].iter().zip(o).map(|(a, b)| a * b).sum();
            self.acf[lag] = s / (n - lag) as f32;
        }
        self.acf[lags + 1..=LAGS].fill(0.0);
        let acf = |lag: usize| self.acf.get(lag).copied().unwrap_or(0.0);
        let keep = 1.0 - (-EVERY / 2.0).exp();
        for (lag, salience) in self.salience.iter_mut().enumerate().take(LONGEST + 1).skip(SHORTEST) {
            let octaves = (lag as f32 / LIKELY).log2() / SPREAD;
            let prior = (-0.5 * octaves * octaves).exp();
            // A beat repeats at twice and four times its period as well.
            let s = prior * (acf(lag) + 0.5 * acf(2 * lag) + 0.25 * acf(4 * lag));
            *salience += (s - *salience) * keep;
        }
        let range = SHORTEST..=LONGEST;
        let best = range
            .clone()
            .max_by(|&a, &b| self.salience[a].total_cmp(&self.salience[b]))
            .unwrap_or(LIKELY as usize);
        let jumped = self.lag == 0 || self.salience[best] > 1.1 * self.salience[self.lag];
        if jumped {
            // A tempo more than a few percent from the last is a new one: it
            // has to earn its hold, and the bars counted at the old one say
            // nothing about it.
            if self.lag.abs_diff(best) * 25 > self.lag {
                self.lock *= 0.5;
                self.wander = 0.25;
                self.forget_bars();
            }
            self.lag = best;
        } else {
            // Follow a tempo that drifts: the best within a couple of samples.
            let near = self.lag.saturating_sub(2).max(SHORTEST)..=(self.lag + 2).min(LONGEST);
            self.lag = near
                .max_by(|&a, &b| self.salience[a].total_cmp(&self.salience[b]))
                .unwrap_or(self.lag);
        }
        // Between samples, where the peak's crest is.
        let lag = self.lag;
        let (a, b, c) = (
            self.salience[(lag - 1).max(SHORTEST)],
            self.salience[lag],
            self.salience[(lag + 1).min(LONGEST)],
        );
        let curve = a - 2.0 * b + c;
        let crest = if curve < -1e-9 {
            (0.5 * (a - c) / curve).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        let period = (lag as f64 + crest as f64) / RATE;
        if jumped {
            self.period = period;
        } else {
            self.period += (period - self.period) * (1.0 - (-EVERY as f64 / 1.0).exp());
        }
        let mean_salience = range.clone().map(|l| self.salience[l]).sum::<f32>() / range.count() as f32;

        // ---- the beats ---------------------------------------------------------
        // A comb of the period laid back over the last few seconds from each
        // offset in turn: where it catches the most is where the beats fell.
        let p = self.period * RATE;
        let smooth = |x: f64| {
            let i = x.floor();
            let f = (x - i) as f32;
            let at = |j: i64| {
                let j = j.clamp(0, n as i64 - 1) as usize;
                let (l, r) = (j.saturating_sub(1), (j + 1).min(n - 1));
                0.25 * o[l] + 0.5 * o[j] + 0.25 * o[r]
            };
            at(i as i64) * (1.0 - f) + at(i as i64 + 1) * f
        };
        let teeth = ((BACK.min(n) as f64 / p).floor() as usize).max(1);
        let offsets = (p.ceil() as usize).min(self.comb.len());
        let newest = (n - 1) as f64;
        for (phi, catch) in self.comb.iter_mut().enumerate().take(offsets) {
            let mut s = 0.0;
            let mut w = 1.0;
            for k in 0..teeth {
                s += w * smooth(newest - phi as f64 - k as f64 * p);
                w *= 0.85;
            }
            *catch = s;
        }
        let comb = &self.comb[..offsets];
        let (phi, &caught) = comb
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap_or((0, &0.0));
        let at = |i: i64| comb[i.rem_euclid(offsets as i64) as usize];
        let (a, c) = (at(phi as i64 - 1), at(phi as i64 + 1));
        let curve = a - 2.0 * caught + c;
        let crest = if curve < -1e-9 {
            (0.5 * (a - c) / curve).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        let mean_catch = comb.iter().sum::<f32>() / offsets as f32;
        // How far into the beat the music is, by the comb; and how far the
        // clock is off that.
        let measured = ((phi as f64 + crest as f64) / p).rem_euclid(1.0);
        let off = (measured - self.beats.fract() + 0.5).rem_euclid(1.0) - 0.5;

        // ---- how sure ------------------------------------------------------------
        // A tempo that stands out from the others, a comb that catches far
        // more at one offset than at the rest, and beats found where the
        // clock expected them, look after look. (An arpeggio's lilt can make
        // a tempo stand out and a comb catch well; but not where the clock
        // goes on expecting it.)
        let standout =
            |peak: f32, mean: f32, from: f32, to: f32| ((peak / mean.max(1e-9) - from) / (to - from)).clamp(0.0, 1.0);
        self.wander += (off.abs() as f32 - self.wander) * (1.0 - (-EVERY / 1.5).exp());
        let steady = 1.0 - ((self.wander - 0.03) / 0.09).clamp(0.0, 1.0);
        let sure = (standout(self.salience[lag], mean_salience, 1.3, 2.8) * standout(caught, mean_catch, 1.2, 2.2))
            .sqrt()
            * steady;
        self.lock += (sure - self.lock) * (1.0 - (-EVERY / 0.8).exp());
        // A clock that has no hold yet is moved most of the way at once; one
        // that has, a little at a time, so one odd beat does not throw it.
        let gain = if self.lock < 0.3 || jumped { 0.7 } else { 0.25 };
        self.nudge = off * gain;
    }
}

impl Default for Grid {
    fn default() -> Self {
        Self::new()
    }
}
