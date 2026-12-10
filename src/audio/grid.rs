//! The grid the music is played on: how fast the beat goes, where it falls,
//! how many beats the bar has and which begins it.
//!
//! The drum detectors say that something was hit; the grid says where in the
//! music that was. A preset that knows the grid can put a hit at its place in
//! the bar, keep time with the music rather than with the clock, or tell a
//! fill from the groove it breaks.
//!
//! It listens to the same new sound the detectors do (how far each band has
//! risen above where it was a moment ago). From the last ten seconds of that
//! it works out the tempo: the lag at which the music best repeats itself
//! (by autocorrelation), with a preference for the tempos music is usually
//! played at and for a beat that also repeats in twos and fours, or in
//! threes; and then more finely, from exactly where it repeats at two,
//! three and four beats. Then where the beats fall: the offset at which a
//! comb of that period catches the most new sound. A clock runs at the
//! tempo and is nudged toward the beats it finds, never backward, so the
//! beat count only ever climbs; once it has hold it keeps to its beats
//! though the music play harder between them for a while, as music does.
//! The clock is shown as far on as the new sound is late (`LATE`), so the
//! grid's beat falls when the music's sounds, and not when it is heard.
//!
//! The bars it learns over a few of them, from what falls on each beat: a
//! bar's first beat is where the bass most often comes in and where the
//! harmony most often changes. Folded in threes and in fours, the same
//! tallies say which of the two the music goes in.

/// Samples of onset strength a second: the grid's resolution in time.
const RATE: f64 = 100.0;
/// How many it keeps: the stretch of music the tempo is worked out from.
const SPAN: usize = 1024;
/// How many it needs before it looks for a tempo at all.
const LEAST: usize = 200;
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
/// The bands the new sound is weighed in, Hz, and the weight of each.
pub const BANDS: [(f32, f32); 5] = [
    (30.0, 150.0),
    (150.0, 400.0),
    (400.0, 1200.0),
    (1200.0, 3500.0),
    (3500.0, 14_000.0),
];
const WEIGHTS: [f32; 5] = [1.0, 0.6, 0.8, 0.8, 0.6];
/// How long after it sounds each voice is told, in seconds (kick, snare,
/// hat, note), as measured on the test band (`real_beats` prints them):
/// a kick waits to be told from a bass note (`DOUBT` in analysis.rs), the
/// drum net is asked of a snare or a hat a moment after it sounds (`DELAY`
/// in drums.rs), and a note waits to be confirmed (`CONFIRM`). A hit is
/// placed that much before it was told: where it sounded. (The shaders
/// have the same numbers, as `TOLD` in preset_header.wgsl.)
pub const WAITS: [f32; 4] = [0.03, 0.021, 0.022, 0.06];
/// How long after a beat sounds the new sound it brought stands highest
/// in what the grid listens to, in seconds (the long look at the sound
/// has to take the beat in, and what it is new beside trails behind):
/// the clock is shown that much on from where the beats were found, so
/// the grid's beat falls where the music's does and not after it.
const LATE: f32 = 0.05;

/// What the grid is told at one hop of the music (see [`Grid::update`]):
/// kept of a file's beginning, for a second grid to be told it backwards
/// (survey.rs).
#[derive(Clone, Copy)]
pub struct Hop {
    pub flux: [f32; 5],
    pub level: [f32; 5],
    pub classes: [f32; 12],
    pub live: bool,
}

/// What the grid is told at one hop of the music, and what else was heard
/// then that a grid might be told: kept by the tests that try a grid on
/// music heard once before.
#[cfg(test)]
#[derive(Clone, Copy)]
pub struct Told {
    pub flux: [f32; 5],
    pub level: [f32; 5],
    pub kick: Option<f32>,
    pub snare: Option<f32>,
    pub chord: Option<f32>,
    pub live: bool,
    pub hat: Option<f32>,
    pub note: Option<f32>,
    /// The sound in each pitch class, as measured; the pitch of the bass
    /// (0 for none) and how much bass line there is.
    pub classes: [f32; 12],
    pub bass: f32,
    pub bassline: f32,
    /// The pitch of the tune's newest note, as it is followed (0 for none).
    pub pitch: f32,
}

#[cfg(test)]
impl Told {
    pub const NUMBERS: usize = 31;
    /// (What was kept before the pitch was.)
    pub const FEWER: usize = 30;

    /// As numbers (nothing is -1), and from them.
    pub fn numbers(&self) -> [f32; Self::NUMBERS] {
        let mut out = [0.0; Self::NUMBERS];
        out[..5].copy_from_slice(&self.flux);
        out[5..10].copy_from_slice(&self.level);
        out[10] = self.kick.unwrap_or(-1.0);
        out[11] = self.snare.unwrap_or(-1.0);
        out[12] = self.chord.unwrap_or(-1.0);
        out[13] = self.live as u8 as f32;
        out[14] = self.hat.unwrap_or(-1.0);
        out[15] = self.note.unwrap_or(-1.0);
        out[16..28].copy_from_slice(&self.classes);
        out[28] = self.bass;
        out[29] = self.bassline;
        out[30] = self.pitch;
        out
    }

    pub fn of(n: &[f32]) -> Self {
        let some = |x: f32| (x >= 0.0).then_some(x);
        Self {
            flux: std::array::from_fn(|i| n[i]),
            level: std::array::from_fn(|i| n[5 + i]),
            kick: some(n[10]),
            snare: some(n[11]),
            chord: some(n[12]),
            live: n[13] > 0.5,
            hat: some(n[14]),
            note: some(n[15]),
            classes: std::array::from_fn(|i| n[16 + i]),
            bass: n[28],
            bassline: n[29],
            pitch: n.get(30).copied().unwrap_or(0.0),
        }
    }
}

/// How much of the sound must be notes for the harmony's changes to
/// count at all, and to count in full.
const TUNED: (f32, f32) = (0.12, 0.26);
/// How many beats running are kept count of, each by its place among
/// them: enough to fold into bars of three and of four alike.
const ROUND: usize = 12;

/// How many beats the count shown may go on by at once, and still be the
/// same count gone on (a picture that stood still a while), not another.
const LEAP: f64 = 8.0;

/// The music's time at a moment (the one the picture's clock stands at),
/// as known from having heard the song through before (survey.rs): the
/// count of its beats there with the fraction of the one under way, the
/// seconds a beat takes, how firmly the grid held it, the beats to the
/// bar, and which beat begins one (a bar begins wherever the count is
/// `first` plus a multiple of `meter`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Known {
    pub beats: f64,
    pub period: f32,
    pub lock: f32,
    pub meter: usize,
    pub first: usize,
}

pub struct Grid {
    /// Beats a minute.
    pub tempo: f32,
    /// How far through the beat the music is, 0..1: 0 on the beat.
    pub beat: f32,
    /// How far through the bar, 0..1: 0 on its first beat.
    pub bar: f32,
    /// Bars begun so far: a whole number.
    pub bars: f32,
    /// Which beat of the bar it is, counted from 0.
    pub beat_of_bar: f32,
    /// How firmly the grid has hold of the music, 0..1: near 0 when there
    /// is no steady beat to find (silence, a rubato piano, a drone), and
    /// above about 0.5 once the beat is plain.
    pub lock: f32,

    /// How firmly the grid itself has hold (which is `lock`, unless the
    /// music's time is known from elsewhere).
    sure: f32,
    /// The music's time as known from having heard the song before, if it
    /// is, and whether it was when last shown; how many beats what is
    /// shown counts ahead of that (or of the grid's own count); and what
    /// is shown: the seconds a beat takes, which beat begins the bar, and
    /// the beats to the bar.
    known: Option<Known>,
    was_known: bool,
    shift: i64,
    showing: (f64, usize, usize),

    /// Onset strength: a ring of SPAN samples, where the next one goes, and
    /// how many have been written (up to SPAN).
    strength: Vec<f32>,
    /// (The same of the low end alone: where the kick and the bass play,
    /// which keep to the beat when much else plays around it.)
    lows: Vec<f32>,
    /// The notes sounding at each sample (the sound in each pitch class,
    /// less what all twelve share), and what of them has been heard since
    /// the last one.
    tones: Vec<[f32; 12]>,
    tone: [f32; 12],
    /// How much of the sound is notes, lately, 0..1: with drums alone
    /// there is no harmony to change, only noise that seems to.
    tuned: f32,
    head: usize,
    filled: usize,
    /// Seconds heard, the time and strength of the last frame, the time the
    /// next sample is due, and the time since the last look for the beat.
    time: f64,
    last: (f64, f32, f32),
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
    clock: f64,
    nudge: f64,
    /// The count as the picture is shown it: a moment on from the last of
    /// the music that was listened to (see `show`).
    shown: f64,
    /// How far off the beats the clock has been found lately, in beats: a
    /// clock that has hold of the music is found where it should be, look
    /// after look.
    wander: f32,
    /// For how long the comb has caught a good deal more away from the
    /// clock's beats than at them, in seconds.
    elsewhere: f32,
    /// What has fallen on each of twelve beats running, lately: the low
    /// end's new sound, and the harmony's changes. Folded in threes or in
    /// fours, they say how many beats the bar has and which is its first:
    /// a bar's first beat is where the bass most often comes in and the
    /// harmony most often moves.
    heavy: [f32; ROUND],
    turns: [f32; ROUND],
    /// Beats to the bar (three or four), and for how many beats running
    /// the other has looked likelier.
    meter: usize,
    other: u32,
    /// Which beat begins the bar, and a rival for that place with the
    /// beats it has led for.
    first: usize,
    rival: (usize, u32),
}

impl Grid {
    /// Advance by `dt` seconds on what was told at a hop.
    #[cfg(test)]
    pub fn tell(&mut self, told: &Told, dt: f32) {
        self.update(&told.flux, &told.level, &told.classes, told.live, dt);
    }

    /// Advance by `dt` seconds on a hop that was kept.
    pub fn hear(&mut self, hop: &Hop, dt: f32) {
        self.update(&hop.flux, &hop.level, &hop.classes, hop.live, dt);
    }

    pub fn new() -> Self {
        Self {
            tempo: 120.0,
            beat: 0.0,
            bar: 0.0,
            bars: 0.0,
            beat_of_bar: 0.0,
            lock: 0.0,
            sure: 0.0,
            known: None,
            was_known: false,
            shift: 0,
            showing: (0.5, 0, 4),
            strength: vec![0.0; SPAN],
            lows: vec![0.0; SPAN],
            tones: vec![[0.0; 12]; SPAN],
            tone: [0.0; 12],
            tuned: 0.0,
            head: 0,
            filled: 0,
            time: 0.0,
            last: (0.0, 0.0, 0.0),
            due: 0.0,
            since: 0.0,
            peaks: [0.0; 5],
            flat: vec![0.0; SPAN],
            acf: vec![0.0; LAGS + 1],
            comb: vec![0.0; LONGEST + 2],
            salience: vec![0.0; LONGEST + 1],
            period: 0.5,
            lag: 0,
            clock: 0.0,
            nudge: 0.0,
            shown: 0.0,
            wander: 0.25,
            elsewhere: 0.0,
            heavy: [0.0; ROUND],
            turns: [0.0; ROUND],
            meter: 4,
            other: 0,
            first: 0,
            rival: (0, 0),
        }
    }

    /// The beat period in seconds.
    pub fn period(&self) -> f32 {
        self.showing.0 as f32
    }

    /// The grid's own count of beats where the music has been heard to,
    /// whatever is known of the song besides.
    pub fn heard(&self) -> f64 {
        self.clock + LATE as f64 / self.period
    }

    /// From here on show the music's time as it is `known` (in a song
    /// heard through before, at the moment the picture's clock stands
    /// at), or as the grid itself hears it (`None`). The grid goes on
    /// hearing either way.
    pub fn know(&mut self, known: Option<Known>) {
        self.known = known;
    }

    /// Beats counted so far, with the fraction of the one under way: a clock
    /// that only ever runs forward, whatever the grid decides about bars.
    pub fn beats(&self) -> f64 {
        self.shown
    }

    /// Which beat begins the bar: a bar begins wherever `beats()` is this
    /// plus a multiple of `meter()`.
    pub fn first(&self) -> usize {
        self.showing.1
    }

    #[cfg(test)]
    pub fn tuned(&self) -> f32 {
        self.tuned
    }

    /// (What has fallen on each beat of the bar, from its first: the low
    /// end's new sound and the harmony's changes, each as a share.)
    #[cfg(test)]
    pub fn fallen(&self) -> [[f32; 4]; 2] {
        [&self.heavy, &self.turns].map(|tally| {
            let total = tally.iter().sum::<f32>().max(1e-6);
            let mut out = [0.0f32; 4];
            for (j, v) in tally.iter().enumerate() {
                out[(j + self.meter - self.first % self.meter) % self.meter] += v / total;
            }
            out
        })
    }

    /// Beats to the bar: four, or three once the music has shown itself
    /// to go in threes.
    pub fn meter(&self) -> usize {
        self.showing.2
    }

    /// Advance by `dt` seconds. `flux` is how far each of `BANDS` has risen
    /// above where it was a moment ago and `level` how loud it is (both as
    /// the norm of the FFT bins in it); `classes` the sound in each pitch
    /// class (C, C#, ... B); `live` whether music is playing.
    pub fn update(&mut self, flux: &[f32; 5], level: &[f32; 5], classes: &[f32; 12], live: bool, dt: f32) {
        let dt = dt.max(1e-4);
        self.time += dt as f64;
        // (What all twelve classes share is noise and drums, and no note.)
        let all = classes.iter().sum::<f32>();
        let shared = all / 12.0;
        let mut notes = 0.0;
        for (tone, class) in self.tone.iter_mut().zip(classes) {
            let note = if live { (class - shared).max(0.0) } else { 0.0 };
            *tone += note;
            notes += note;
        }
        if live && all > 1e-9 {
            self.tuned += (notes / all - self.tuned) * (1.0 - (-dt / 2.0).exp());
        }

        // ---- onset strength, at RATE samples a second -----------------------
        // Each band's new sound against its own loudness, so that a quiet
        // hat counts beside a loud pad; and compressed, so that one huge kick
        // does not stand for the whole pattern.
        let (mut strength, mut low) = (0.0, 0.0);
        for (b, (&flux, &level)) in flux.iter().zip(level).enumerate() {
            self.peaks[b] = level.max(self.peaks[b] * (-dt * 0.5).exp());
            let rise = flux / self.peaks[b].max(1e-4);
            let new = WEIGHTS[b] * (1.0 + 4.0 * rise).ln();
            strength += new;
            if b == 0 {
                low = new;
            }
        }
        if !live {
            (strength, low) = (0.0, 0.0);
        }
        let (t0, v0, l0) = self.last;
        while self.due <= self.time {
            let f = ((self.due - t0) / (self.time - t0).max(1e-9)).clamp(0.0, 1.0) as f32;
            self.strength[self.head] = v0 + (strength - v0) * f;
            self.lows[self.head] = l0 + (low - l0) * f;
            self.tones[self.head] = std::mem::take(&mut self.tone);
            self.head = (self.head + 1) % SPAN;
            self.filled = (self.filled + 1).min(SPAN);
            self.due += 1.0 / RATE;
        }
        self.last = (self.time, strength, low);

        // ---- the clock ------------------------------------------------------
        // Running at the tempo, and nudged toward the beats as they are found,
        // a quarter of a second at a time; but never backward, and never at
        // less than a quarter of its pace, so the count only climbs.
        let step = dt as f64 / self.period;
        let take = self.nudge * (dt as f64 / 0.25).min(1.0);
        self.nudge -= take;
        let before = self.clock;
        self.clock += (step + take).max(step * 0.25);
        if self.clock.floor() > before.floor() {
            self.on_beat();
        }

        // ---- looking for the beat ---------------------------------------------
        self.since += dt;
        if live && self.since >= EVERY && self.filled >= LEAST {
            self.since = 0.0;
            self.look();
        }
        if !live {
            // Nothing to hold on to: the clock runs on at the last tempo.
            self.sure *= (-dt / 1.2).exp();
        }

        self.show(0.0);
    }

    /// Tell the picture where in the music it is: `lead` seconds on from
    /// the last of the music that was listened to, the clock having run on
    /// at the tempo meanwhile.
    pub fn show(&mut self, lead: f32) {
        let (count, period, first, meter) = match self.known {
            // (Known where the picture's clock stands, not `lead` behind it.)
            Some(k) => {
                self.lock = k.lock;
                (k.beats, k.period as f64, k.first, k.meter.max(1))
            }
            None => {
                self.lock = self.sure;
                let count = self.clock + (lead + LATE) as f64 / self.period;
                (count, self.period, self.first, self.meter)
            }
        };
        // The count shown only ever runs forward (but for the small steps
        // back that put it right), and without a leap. Where what is known
        // counts from somewhere else (another song, another place in this
        // one, the grid's own count again), it goes on from where it was,
        // and the bars with it.
        // (The grid's own count may step back a little, a known one
        // hardly at all: it is taken up a beat on instead.)
        let on = count + self.shift as f64 - self.shown;
        let back = if self.known.is_some() || self.was_known {
            0.05
        } else {
            0.5
        };
        if !(-back..=LEAP).contains(&on) {
            self.shift += (-on).ceil() as i64;
        }
        self.was_known = self.known.is_some();
        self.shown = count + self.shift as f64;
        let first = (first as i64 + self.shift).rem_euclid(meter as i64) as usize;
        self.showing = (period, first, meter);
        let whole = self.shown.floor();
        let counted = whole as i64 - first as i64;
        let meter = meter as i64;
        let of_bar = counted.rem_euclid(meter);
        self.beat = (self.shown - whole) as f32;
        self.beat_of_bar = of_bar as f32;
        self.bar = (of_bar as f32 + self.beat) / meter as f32;
        self.bars = counted.div_euclid(meter) as f32;
        self.tempo = (60.0 / period) as f32;
    }

    /// A beat has just begun.
    fn on_beat(&mut self) {
        // What a few bars of music ago looked like counts for less.
        let keep = 0.97;
        for tally in [&mut self.heavy, &mut self.turns] {
            for v in tally.iter_mut() {
                *v *= keep;
            }
        }
        // What fell on the beat that has just ended: the most of the low
        // end's new sound within a few samples of where it began; and how
        // much of its notes were not among the notes of the beat before
        // it (a chord may swell in well behind its beat, so the whole of
        // each beat is weighed).
        let beat = self.clock.floor() as i64 - 1;
        let long = self.period * RATE;
        let back = ((self.clock - beat as f64) * long).round() as usize;
        if 2 * back + 8 < self.filled.min(SPAN - 8) {
            let at = |ago: usize| (self.head + 2 * SPAN - 1 - ago) % SPAN;
            let slot = beat.rem_euclid(ROUND as i64) as usize;
            self.heavy[slot] += (back - 3..=back + 3).map(|ago| self.lows[at(ago)]).fold(0.0, f32::max);
            let notes = |from: usize, to: usize| {
                let mut sum = [0.0f32; 12];
                for ago in from..to {
                    for (sum, tone) in sum.iter_mut().zip(&self.tones[at(ago)]) {
                        *sum += tone;
                    }
                }
                let all = sum.iter().sum::<f32>().max(1e-9);
                sum.map(|v| v / all)
            };
            let (this, last) = (notes(0, back), notes(back, 2 * back));
            self.turns[slot] += this.iter().zip(&last).map(|(a, b)| (a - b).max(0.0)).sum::<f32>();
        }
        self.choose_bars();
    }

    /// Forget what fell on which beat: at a new tempo, the beats it was
    /// learned from are not this music's.
    fn forget_bars(&mut self) {
        self.heavy = [0.0; ROUND];
        self.turns = [0.0; ROUND];
        self.rival = (self.first, 0);
        self.other = 0;
    }

    /// How much each beat of a bar of `meter` beats looks like its first.
    fn firstness(&self, meter: usize) -> [f32; 4] {
        let fold = |tally: &[f32; ROUND]| {
            let total = tally.iter().sum::<f32>().max(1e-6);
            let mut out = [0.0f32; 4];
            for (j, v) in tally.iter().enumerate() {
                out[j % meter] += v / total;
            }
            out
        };
        let (heavy, turns) = (fold(&self.heavy), fold(&self.turns));
        let tuned = ((self.tuned - TUNED.0) / (TUNED.1 - TUNED.0)).clamp(0.0, 1.0);
        std::array::from_fn(|k| heavy[k] + tuned * turns[k])
    }

    /// Settle how many beats the bar has and which begins it.
    fn choose_bars(&mut self) {
        // In threes or in fours: whichever fold piles more onto one beat
        // than onto the rest. The other takes over only after it has
        // looked likelier for two bars running, and plainly.
        let stand_out = |meter: usize| {
            let f = self.firstness(meter);
            let most = f[..meter].iter().cloned().fold(0.0, f32::max);
            most - f[..meter].iter().sum::<f32>() / meter as f32
        };
        let other = 7 - self.meter;
        if stand_out(other) > 1.5 * stand_out(self.meter) + 0.05 {
            self.other += 1;
            if self.other >= 8 {
                self.meter = other;
                self.other = 0;
                self.rival = (0, 0);
                let f = self.firstness(other);
                self.first = (0..other).max_by(|&a, &b| f[a].total_cmp(&f[b])).unwrap_or(0);
            }
        } else {
            self.other = 0;
        }
        // Which beat begins the bar: another takes the place only after
        // it has looked more like it for four beats running.
        let meter = self.meter;
        let f = self.firstness(meter);
        let best = (0..meter).max_by(|&a, &b| f[a].total_cmp(&f[b])).unwrap_or(0);
        self.first %= meter;
        if best != self.first && f[best] > f[self.first] + 0.1 {
            // (In four, a beat and the one half a bar from it can look
            // much alike, and lead by turns: that is one run, not two.)
            if self.rival.0 == best || (meter == 4 && self.rival.0 == (best + 2) % 4) {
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
            self.sure *= 0.9;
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
            // A beat repeats at twice and four times its period as well;
            // or, in a waltz, at three times.
            let twos = 0.5 * acf(2 * lag) + 0.25 * acf(4 * lag);
            let threes = 0.6 * acf(3 * lag);
            let s = prior * (acf(lag) + twos.max(threes));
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
                self.sure *= 0.5;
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
        // And finer than that: the music repeats at two, three and four
        // beats as well, and exactly where it does says how long a beat is
        // two, three and four times as finely.
        let coarse = lag as f32 + crest;
        let acf = |lag: usize| self.acf.get(lag).copied().unwrap_or(0.0);
        let (mut sum, mut weight) = (0.0, 0.0);
        for k in 1..=4usize {
            let center = (k as f32 * coarse).round() as usize;
            let reach = k;
            let Some(j) = (center.saturating_sub(reach).max(2)..=(center + reach).min(lags.saturating_sub(1)))
                .max_by(|&a, &b| acf(a).total_cmp(&acf(b)))
            else {
                continue;
            };
            let (a, b, c) = (acf(j - 1), acf(j), acf(j + 1));
            if b <= 0.0 || b < a || b < c {
                continue;
            }
            let curve = a - 2.0 * b + c;
            let crest = if curve < -1e-12 {
                (0.5 * (a - c) / curve).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            sum += b * k as f32 * (j as f32 + crest) / k as f32;
            weight += b * k as f32;
        }
        let fine = if weight > 0.0 { sum / weight } else { coarse };
        let period = fine as f64 / RATE;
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
        let (mut phi, mut caught) = comb
            .iter()
            .copied()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((0, 0.0));
        // A clock that has hold of the music keeps to the beats it has:
        // where the comb catches the most within a fifth of a beat of
        // them. Music plays off the beat as well as on it, and now and
        // then harder; the beats are elsewhere only when the comb has
        // caught a good deal more there for some seconds.
        let here = self.clock.fract() * p;
        let apart = |i: usize| {
            let d = (i as f64 - here).rem_euclid(offsets as f64);
            d.min(offsets as f64 - d)
        };
        if self.sure >= 0.3 && !jumped && apart(phi) > 0.2 * p {
            let near = (0..offsets)
                .filter(|&i| apart(i) <= 0.2 * p)
                .max_by(|&a, &b| comb[a].total_cmp(&comb[b]))
                .unwrap_or(phi);
            if caught > 1.3 * comb[near] {
                self.elsewhere += EVERY;
            } else {
                self.elsewhere = (self.elsewhere - EVERY).max(0.0);
            }
            if self.elsewhere < 2.0 {
                (phi, caught) = (near, comb[near]);
            } else {
                self.elsewhere = 0.0;
            }
        } else {
            self.elsewhere = (self.elsewhere - EVERY).max(0.0);
        }
        let mean_catch = comb.iter().sum::<f32>() / offsets as f32;
        let at = |i: i64| comb[i.rem_euclid(offsets as i64) as usize];
        let (a, c) = (at(phi as i64 - 1), at(phi as i64 + 1));
        let curve = a - 2.0 * caught + c;
        let crest = if curve < -1e-9 {
            (0.5 * (a - c) / curve).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        // How far into the beat the music is, by the comb; and how far the
        // clock is off that.
        let measured = ((phi as f64 + crest as f64) / p).rem_euclid(1.0);
        let off = (measured - self.clock.fract() + 0.5).rem_euclid(1.0) - 0.5;

        // ---- how sure ------------------------------------------------------------
        // A tempo that stands out from the others, a comb that catches far
        // more at one offset than at the rest, and beats found where the
        // clock expected them, look after look. (An arpeggio's lilt can make
        // a tempo stand out and a comb catch well; but not where the clock
        // goes on expecting it.)
        let standout =
            |peak: f32, mean: f32, from: f32, to: f32| ((peak / mean.max(1e-9) - from) / (to - from)).clamp(0.0, 1.0);
        self.wander += (off.abs() as f32 - self.wander) * (1.0 - (-EVERY / 1.0).exp());
        let steady = 1.0 - ((self.wander - 0.03) / 0.09).clamp(0.0, 1.0);
        let sure = (standout(self.salience[lag], mean_salience, 1.3, 2.8) * standout(caught, mean_catch, 1.2, 2.2))
            .sqrt()
            * steady;
        self.sure += (sure - self.sure) * (1.0 - (-EVERY / 0.8).exp());
        // A clock that has no hold yet is moved most of the way at once; one
        // that has, a little at a time, so one odd beat does not throw it.
        let gain = if self.sure < 0.3 || jumped { 0.7 } else { 0.25 };
        self.nudge = off * gain;
    }
}

impl Default for Grid {
    fn default() -> Self {
        Self::new()
    }
}
