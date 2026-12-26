//! Hearing a song whole. The grid (grid.rs) keeps time with music as it
//! sounds: it has the last ten seconds to go by and must answer now. A file
//! can be heard through before it is played (survey.rs), and then every
//! question the grid answers on the spot can be asked of the whole song at
//! once: how fast it goes and at which level the beat is counted, where
//! every beat falls from the first second to the last, how many beats the
//! bar has and which begins it.
//!
//! What is kept of the song is what the grid is told, a hundred times a
//! second (`Moment`): how much new sound there was, in all and in the low
//! end, which notes were sounding, and each drum's hits, put where they
//! sounded. From that (`map`):
//!
//! - The tempo, stretch by stretch: the lag at which each sixteen seconds
//!   of the song best repeat themselves, as the grid finds it, but chosen
//!   for all the stretches together, so that the tempo runs through the
//!   song without leaping where one stretch is unclear.
//! - The level the beat is counted at. Music repeats at half and at twice
//!   its beat as well, and which of them is the beat cannot be told from
//!   how well it repeats. Two things tell. Where the low end comes round
//!   every three of a pulse and not every two or four, the bar has three
//!   beats, and they are that pulse. And where the kick and the snare
//!   plainly take turns, the beat is the level they take them at. Where
//!   neither shows, the beat is the level nearest 120 a minute.
//! - The beats: of all the ways to lay beats through the song at about
//!   that tempo, the one that catches the most new sound (after Ellis,
//!   2007). Beats laid so go by what sounds about them, and where the
//!   kick drops out they slip over to whatever falls between the beats;
//!   so where a run of the song keeps one tempo to the hundredth of a
//!   beat, as music made to a click does, its beats are a straight row
//!   instead, which runs on through an intro or a breakdown.
//! - The bars: a bar's first beat is where the low end most often comes
//!   in and the harmony most often moves, counted over the whole song.
//! - How plainly the music has each beat, told as the grid's hold is.

use std::sync::{Arc, LazyLock};

use super::grid::{Hop, LATE, Said, WAITS, WEIGHTS, alike, echo, take_turns};
use super::looks::{A_SECOND, Look, WIDTH};
use super::net::{Follower, Net};

/// How many moments of a song are kept a second.
pub const RATE: f64 = 100.0;

/// What was heard in a hundredth of a second of a song.
#[derive(Clone, Copy, Default)]
pub struct Moment {
    /// How much new sound there was, as the grid weighs it (each band's
    /// against its own loudness, and compressed): in all, and in the low
    /// end alone.
    pub new: f32,
    pub low: f32,
    /// The low end's loudness, as energy.
    pub loud: f32,
    /// The notes sounding: each pitch class, less what all twelve share;
    /// and how much of the sound in them that leaves, 0..1.
    pub tones: [f32; 12],
    pub tuned: f32,
    /// The kick and the snare: how hard each was struck here (0 if it
    /// was not), where it sounded and not where it was told.
    pub hits: [f32; 2],
    /// The pulse net's word, where the song was heard with one (see
    /// `grid::Said`): how near a beat it had the music, and how near the
    /// first beat of a bar.
    pub on_beat: f32,
    pub first: f32,
}

/// A song as it was heard, moment by moment.
#[derive(Default)]
pub struct Heard {
    pub moments: Vec<Moment>,
    /// How much of it has been heard, in seconds; and how many hops went
    /// into the moment under way.
    time: f64,
    hops: f32,
    /// Each band's level at its loudest lately (as the grid keeps it).
    peaks: [f32; 5],
}

impl Heard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Hear the song's next hop, `dt` seconds of it.
    pub fn hear(&mut self, hop: &Hop, dt: f32) {
        let at = (self.time * RATE) as usize;
        self.time += dt as f64;
        if self.moments.len() <= at {
            self.close();
            self.moments.resize(at + 1, Moment::default());
        }
        let m = &mut self.moments[at];
        let all = hop.classes.iter().sum::<f32>();
        let shared = all / 12.0;
        let mut notes = 0.0;
        for (b, (&flux, &level)) in hop.flux.iter().zip(&hop.level).enumerate() {
            self.peaks[b] = level.max(self.peaks[b] * (-dt * 0.5).exp());
            if !hop.live {
                continue;
            }
            let new = WEIGHTS[b] * (1.0 + 4.0 * flux / self.peaks[b].max(1e-4)).ln();
            m.new += new;
            if b == 0 {
                m.low += new;
                m.loud += level * level;
            }
        }
        if hop.live {
            for (tone, class) in m.tones.iter_mut().zip(&hop.classes) {
                let note = (class - shared).max(0.0);
                *tone += note;
                notes += note;
            }
            m.tuned += if all > 1e-9 { notes / all } else { 0.0 };
        }
        let said = &hop.said;
        m.on_beat += said.on_beat(hop.said_for, said.period());
        m.first += said.bar;
        self.hops += 1.0;
        // Each hit where it sounded: that long before it was told.
        for (v, &hit) in hop.hits.iter().enumerate() {
            if hit > 0.0 {
                let then = ((self.time - WAITS[v] as f64) * RATE).max(0.0) as usize;
                let m = &mut self.moments[then.min(at)];
                m.hits[v] = m.hits[v].max(hit);
            }
        }
    }

    /// The moment under way has had all its hops: what was summed over
    /// them is their average.
    fn close(&mut self) {
        let hops = std::mem::take(&mut self.hops);
        if let Some(m) = self.moments.last_mut().filter(|_| hops > 1.0) {
            m.new /= hops;
            m.low /= hops;
            m.loud /= hops;
            m.tuned /= hops;
            m.on_beat /= hops;
            m.first /= hops;
        }
    }

    /// The song's moments so far, but for the one under way (or with it,
    /// once the song is `done`).
    pub fn so_far(&self) -> &[Moment] {
        let under_way = (self.hops > 0.0) as usize;
        &self.moments[..self.moments.len().saturating_sub(under_way)]
    }

    /// The song has been heard to its end: its moments, the last of them
    /// closed.
    pub fn done(&mut self) -> &[Moment] {
        self.close();
        &self.moments
    }
}

/// What a pulse net that heard the whole song says of each of its looks
/// (`A_SECOND` a second, each of the music as it sounds at the look's
/// end): its word on the beat and the bar, as the net that follows the
/// music as it plays gives it (`grid::Said`), and how likely it holds
/// each of its tempos.
#[derive(Default)]
pub struct Words {
    pub said: Vec<Said>,
    pub tempos: Vec<[f32; TEMPOS]>,
}

/// A pulse net that hears a song whole. One taught to hear as far past
/// each look as before it (`teach/teach_pulse.py --centered`) says what it
/// says of a look once it has heard that far past it, and of the song's
/// last looks once it has heard the silence after it; the net that follows
/// the music as it plays hears up to each look, and says it at once.
pub struct Pulse {
    net: Follower,
    /// How many looks it has been told (of the song, and of the silence
    /// after it), and how many of them were the song's.
    told: usize,
    looks: usize,
    words: Words,
}

/// The net a song is heard whole with (`whole.bin`, written by
/// `teach/teach_pulse.py --centered`): a pulse net that hears the nineteen
/// seconds after each look as well as those before, and so says where the
/// beats and the bars fall and how fast the beat goes with the music still
/// to come in its ears. (A test may do without it, or name another to try.)
fn pulse_net() -> Option<Follower> {
    #[cfg(test)]
    match std::env::var("BUTTERCANDY_WHOLE_PULSE").ok().as_deref() {
        Some("0") => return None,
        Some(path) => {
            let bytes = std::fs::read(path).expect("BUTTERCANDY_WHOLE_PULSE names a file");
            return Some(Follower::read(&bytes).expect("a net"));
        }
        None => {}
    }
    static NET: LazyLock<Arc<Net>> =
        LazyLock::new(|| Net::read(include_bytes!("whole.bin")).expect("whole.bin is no net"));
    Some(Follower::of(&NET))
}

impl Pulse {
    pub fn new() -> Option<Self> {
        Some(Self {
            net: pulse_net()?,
            told: 0,
            looks: 0,
            words: Words::default(),
        })
    }

    /// The song's next look.
    pub fn hear(&mut self, look: &Look) {
        self.looks += 1;
        self.tell(look);
    }

    fn tell(&mut self, look: &Look) {
        let delay = self.net.delay();
        let out = self.net.hear(look);
        self.told += 1;
        if self.told > delay {
            let tempos = &out[4..4 + TEMPOS];
            let most = tempos.iter().copied().fold(f32::MIN, f32::max);
            let all: f32 = tempos.iter().map(|x| (x - most).exp()).sum();
            self.words.said.push(Said::of(out));
            self.words
                .tempos
                .push(std::array::from_fn(|i| (tempos[i] - most).exp() / all));
        }
    }

    /// The song has been heard to its end: have the net say its word on
    /// the song's last looks.
    pub fn finish(&mut self) {
        while self.words.said.len() < self.looks {
            self.tell(&[0.0; WIDTH]);
        }
    }

    /// Its word on each look of the song it has heard far enough past.
    pub fn words(&self) -> &Words {
        &self.words
    }

    #[cfg(test)]
    pub fn into_words(self) -> Words {
        self.words
    }
}

/// The word of a net that heard the song whole (`Words`) on each moment
/// of it: how near a beat it had the music, and how near the first beat
/// of a bar. Past its last word, the word of the net that followed the
/// music as it played (`Moment`), weighed as that is beside this one
/// (`word`, what this one's counts for).
fn said_through(whole: &Words, moments: &[Moment], word: [f32; 2]) -> (Vec<f32>, Vec<f32>) {
    let own = words();
    let ratio = [0, 1].map(|i| if word[i] > 0.0 { own[i] / word[i] } else { 0.0 });
    moments
        .iter()
        .enumerate()
        .map(|(k, m)| {
            // (A moment is heard `SETTLE` of the way into it; a look's
            // word is of the music as it sounds at the look's end, the
            // first look's a look into the song.)
            let t = (k as f64 + SETTLE) / RATE;
            match ((t * A_SECOND as f64) as usize).checked_sub(1) {
                None => (0.0, 0.0),
                Some(i) => match whole.said.get(i) {
                    Some(said) => {
                        let ago = (t - (i + 1) as f64 / A_SECOND as f64) as f32;
                        (said.on_beat(ago, said.period()), said.bar)
                    }
                    None => (m.on_beat * ratio[0], m.first * ratio[1]),
                },
            }
        })
        .unzip()
}

/// What a net that heard the song whole says of a run of it (moments
/// `from` to `to`, of a pulse `period` moments long; see `said_of_run`).
#[derive(Clone, Copy, Debug)]
struct RunSaid {
    /// How much of its word holds the tempo of the beat at each level
    /// (`LEVELS`: half the pulse, the pulse, twice it), as a share of its
    /// looks over the run; none where that beat is out of reach.
    held: [Option<f32>; 3],
    /// How many of its beats go to its bar, by how far round its word on
    /// the beat and its word on the bar went over the run (each step
    /// weighed by how sure it was of both); none where it is unsure of
    /// the bar.
    beats_to_bar: Option<f32>,
}

/// The levels a run's beat may be counted at: how many times its pulse's
/// period the beat's is.
const LEVELS: [f32; 3] = [0.5, 1.0, 2.0];

/// What a net that heard the song whole says of a run (`RunSaid`); none
/// where it said nothing of it.
fn said_of_run(whole: &Words, period: f32, from: usize, to: usize) -> Option<RunSaid> {
    let look = |k: usize| (((k as f64 + SETTLE) / RATE * A_SECOND as f64) as usize).saturating_sub(1);
    let (a, b) = (look(from), look(to).min(whole.said.len()));
    if b < a + 2 {
        return None;
    }
    let held = LEVELS.map(|times| {
        if !(SHORTEST as f32..=LONGEST as f32).contains(&(period * times)) {
            return None;
        }
        let step = A_DOUBLING * (60.0 * RATE as f32 / (period * times) / SLOWEST).log2();
        let all: f32 = whole.tempos[a..b]
            .iter()
            .map(|likely| {
                likely
                    .iter()
                    .enumerate()
                    .map(|(c, p)| p * (1.0 - (c as f32 - step).abs() / NEAR_STEPS).max(0.0))
                    .sum::<f32>()
            })
            .sum();
        Some(all / (b - a) as f32)
    });
    let wrap = |d: f32| (d + 0.5).rem_euclid(1.0) - 0.5;
    let (mut beats, mut bars) = (0.0, 0.0);
    for w in whole.said[a..b].windows(2) {
        let sure = w[0].beat_sure.min(w[1].beat_sure) * w[0].bar_sure.min(w[1].bar_sure);
        beats += sure * wrap(w[1].beat - w[0].beat);
        bars += sure * wrap(w[1].bar_place - w[0].bar_place);
    }
    Some(RunSaid {
        held,
        beats_to_bar: (bars >= 1.0).then_some(beats / bars),
    })
}

impl RunSaid {
    /// How many times as likely as the next likeliest level's the net holds
    /// the likeliest level's tempo (`f32::MAX` where only one level fits).
    fn surer(&self) -> f32 {
        let mut held: Vec<f32> = self.held.iter().flatten().copied().collect();
        held.sort_by(|a, b| b.total_cmp(a));
        match held[..] {
            [best, next, ..] => best / next.max(1e-6),
            _ => f32::MAX,
        }
    }
}

/// The level a run of the song is counted at, as a net that heard the
/// song whole has it: the one whose tempo its word holds the most, the
/// faster of two held likelier by `NET_LEAN`; and the
/// beats to the bar, as many of its beats as its word on the bar goes once
/// round in (three or four; none where it is unsure). None where it said
/// nothing of the run.
fn level_said(said: &RunSaid) -> Option<(f32, Option<usize>)> {
    let lean = net_lean();
    let (times, _) = (0..LEVELS.len())
        .filter_map(|l| said.held[l].map(|h| (LEVELS[l], h * (-lean * LEVELS[l].log2()).exp())))
        .max_by(|x, y| x.1.total_cmp(&y.1))?;
    let meter = said.beats_to_bar.and_then(|r| match r {
        r if r < 2.5 => None,
        r if r < 3.5 => Some(3),
        _ => Some(4),
    });
    Some((times, meter))
}

/// A curve less its slow trend (what it is on average over a third of a
/// second either side), and nothing under zero: what is left of the new
/// sound is the onsets, standing up out of whatever goes on between them.
pub fn stand_out(curve: &[f32]) -> Vec<f32> {
    let half = (RATE / 6.0) as usize;
    let n = curve.len();
    let mut sums = Vec::with_capacity(n + 1);
    sums.push(0.0f64);
    for v in curve {
        sums.push(sums[sums.len() - 1] + *v as f64);
    }
    (0..n)
        .map(|i| {
            let (from, to) = (i.saturating_sub(half), (i + half + 1).min(n));
            let mean = (sums[to] - sums[from]) / (to - from) as f64;
            (curve[i] - mean as f32).max(0.0)
        })
        .collect()
}

/// A voice's hits as a curve: each a small bump where it sounded, as high
/// as it was hard, and three hundredths of a second wide either side (two
/// hearings of one hit are seldom nearer than that).
pub fn bumps(moments: &[Moment], voice: usize) -> Vec<f32> {
    const SHAPE: [f32; 7] = [0.25, 0.5, 0.75, 1.0, 0.75, 0.5, 0.25];
    let mut out = vec![0.0f32; moments.len()];
    for (i, m) in moments.iter().enumerate() {
        let hit = m.hits[voice];
        if hit <= 0.0 {
            continue;
        }
        for (k, shape) in SHAPE.iter().enumerate() {
            if let Some(o) = (i + k).checked_sub(3).and_then(|j| out.get_mut(j)) {
                *o = o.max(hit * shape);
            }
        }
    }
    out
}

/// How much the notes sounding change at each moment: of the notes in the
/// `span` moments from it on, the share that were not in the `span` before
/// it. (A chord changing, or a bass note: where a bar most often begins.)
pub fn turns(moments: &[Moment], span: usize) -> Vec<f32> {
    let n = moments.len();
    // (Running sums of each class, so each stretch is two lookups.)
    let mut sums = vec![[0.0f64; 12]; n + 1];
    for (i, m) in moments.iter().enumerate() {
        for k in 0..12 {
            sums[i + 1][k] = sums[i][k] + m.tones[k] as f64;
        }
    }
    (0..n)
        .map(|i| {
            if i < span || i + span > n {
                return 0.0;
            }
            let (mut new, mut all) = (0.0f64, 0.0f64);
            for k in 0..12 {
                let after = sums[i + span][k] - sums[i][k];
                let before = sums[i][k] - sums[i - span][k];
                new += (after - before).max(0.0);
                all += after + before;
            }
            if all > 1e-9 { (new / all) as f32 } else { 0.0 }
        })
        .collect()
}

/// The beat periods considered, in moments: from 240 down to 50 beats a
/// minute.
const SHORTEST: usize = 25;
const LONGEST: usize = 120;
/// The lags a stretch of the song is held against itself at: four beats
/// of the slowest tempo.
const LAGS: usize = 4 * LONGEST + 2;
/// The beat period music is most often played at (120 beats a minute),
/// and how far from it, in octaves, a tempo is still likely: the lean.
const LIKELY: f32 = 50.0;
const SPREAD: f32 = 1.0;
/// How long a stretch of the song a tempo is found in, and how far on the
/// next stretch begins, in moments.
const STRETCH: usize = 1600;
const EVERY: usize = 200;
/// What it costs the tempo to go from one stretch to the next at another
/// period, for each octave of the change squared; and at the most (a new
/// tempo altogether), beside a stretch's best period counting for 1.
const DRIFT: f32 = 50.0;
const LEAP: f32 = 1.5;
/// How far apart two stretches' periods may be, as a share, and the
/// stretches still be of one tempo.
const SAME: f32 = 0.08;
/// How plainly the kick and the snare must take turns at a level for it
/// to be the beat's; and how much more the low end must come round every
/// three of a pulse than every two or four for the bar to have three.
const TURNS: f32 = 0.05;
const THREES: f32 = 0.0;
/// How dearly a beat is paid for that comes sooner or later than the
/// tempo has it (for each natural log of the ratio, squared), beside the
/// new sound a beat catches (which is 1 on average where there is any).
const TIGHT: f32 = 100.0;
/// What breaking off a bar and beginning another costs, in bars' worth
/// of what a first beat usually has over the others.
const BREAK: f32 = 6.0;
/// What the pulse net's word counts for, where a song was heard with one
/// (see `grid::Said`). Where the beats are laid: how near a beat the net
/// had each moment counts as that much new sound there (the new sound
/// is 1 as it usually is). Which beat begins the bar: how near a bar's
/// first beat the net had each beat counts for this much beside the low
/// end's new sound and the notes changing (each 1). (The tempo it names
/// is left out: counted at the level nearest it, fewer songs were
/// counted at their own.)
const BEAT_WORD: f32 = 2.0;
const FIRST_WORD: f32 = 1.0;
/// The share of a run's beats that must have a kick on them, of those
/// with a kick within two beats, for the kick to be on every beat (four
/// on the floor, as `feel.rs` has it).
const FLOOR: f32 = 0.8;

/// What the net's two words count for (a test may try others).
fn words() -> [f32; 2] {
    #[cfg(test)]
    {
        let tried = |name: &str, usual: f32| std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(usual);
        [
            tried("BUTTERCANDY_WHOLE_BEAT", BEAT_WORD),
            tried("BUTTERCANDY_WHOLE_FIRST", FIRST_WORD),
        ]
    }
    #[cfg(not(test))]
    [BEAT_WORD, FIRST_WORD]
}
/// Where a pulse net heard the song whole (see `Pulse`): what its word counts
/// for, as `BEAT_WORD` and `FIRST_WORD` for the net that follows the music as
/// it plays; whether the tempo it holds likeliest chooses the level each run
/// of the song is counted at (1), and its bar the beats to the bar as well
/// (2), or chooses the level only where the song shows none plainly
/// (`plain_level`) and the net holds that level's tempo `NET_SURER` times as
/// likely as any other's (3), and then its bar the beats to the bar as well
/// (4); and whether its word on the bar goes unheard where the kick falls on
/// nearly every beat, as that net's does. Measured on real recordings (the
/// chosen half and the held one) with the net before this one, not leaned
/// (`NET_LEAN`): the net that hears the song whole, its word counting four
/// times what the other net's does and its tempo choosing the level
/// everywhere (1), lays the beats of the Ballroom pieces F 92.0 and 90.8,
/// with the tempo of 91 and 90% of them right and the first beat of 88 and
/// 84% of their bars, where the net that follows the music as it plays did so
/// heard through the whole file, its word counting as it does there and
/// choosing the level only where the song shows none plainly (3): 89.7 and
/// 89.8, 87 and 89%, 84 and 83%. Its word counted for less, it lays fewer
/// beats right on every level; choosing the level only so (3), it counts the
/// test band's pop song at twice its tempo; and the beats to the bar taken
/// from its bar (2, 4) are right less often. (A test may try others.)
const NET_BEAT: f32 = 8.0;
const NET_FIRST: f32 = 4.0;
const NET_LEVEL: u8 = 1;
const NET_FLOOR: bool = true;
const NET_SURER: f32 = 2.0;
/// How much likelier the faster of two levels is held than the net holds
/// it, in logs a doubling: left to itself the net takes fast dances at half
/// their speed, 71 in a hundred quicksteps. Measured as above, on the
/// chosen half, it lays the beats of the Ballroom pieces F 92.8 for 89.4
/// and those of the songs 95.8 for 94.6, and has the first beat of 89 and
/// 95% of their bars for 84 and 94. Leaned further, sambas and waltzes are
/// counted at twice their speed. (A test may try others.)
const NET_LEAN: f32 = 1.5;
fn net_lean() -> f32 {
    #[cfg(test)]
    {
        std::env::var("BUTTERCANDY_WHOLE_NET_LEAN")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(NET_LEAN)
    }
    #[cfg(not(test))]
    NET_LEAN
}
fn net_words() -> ([f32; 2], u8, bool) {
    #[cfg(test)]
    {
        let tried = |name: &str, usual: f32| std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(usual);
        (
            [
                tried("BUTTERCANDY_WHOLE_NET_BEAT", NET_BEAT),
                tried("BUTTERCANDY_WHOLE_NET_FIRST", NET_FIRST),
            ],
            tried("BUTTERCANDY_WHOLE_NET_LEVEL", NET_LEVEL as f32) as u8,
            tried("BUTTERCANDY_WHOLE_NET_FLOOR", NET_FLOOR as u8 as f32) > 0.0,
        )
    }
    #[cfg(not(test))]
    ([NET_BEAT, NET_FIRST], NET_LEVEL, NET_FLOOR)
}
/// The pulse net's tempos: how many, how many to a doubling, and the
/// slowest, in beats a minute (see `grid::Said::of`); and how many of
/// them either side of a tempo count toward it, the nearer the more.
const TEMPOS: usize = 40;
const A_DOUBLING: f32 = 16.0;
const SLOWEST: f32 = 40.0;
const NEAR_STEPS: f32 = 2.0;
/// Over how many beats either side of a beat the notes sounding are held
/// against each other, for how much they change at it: two, so that a
/// chord that swells in behind its beat still changes most at that beat.
const CHANGE: i64 = 2;
/// How nearly a run's beats must lie on one straight row (those that
/// fall halfway between its places counting as on it) for the run to be
/// music made to a click, 0..1; and how far either side of the tempo
/// found the row's own is looked for, as a share.
const STRAIGHT: f32 = 0.8;
const ABOUT: f64 = 0.015;
/// How much more new sound must fall a third and two thirds of the way
/// along a pulse than halfway, beside what falls on the pulses, for the
/// pulse to be three of something.
const INSIDE: f32 = 0.15;
/// Where the net that heard the song whole has two thirds of a pulse, or
/// twice that, over this many times as likely as the pulse at the level it
/// has likeliest, its word alone makes the pulse three of something. (From
/// 2.5 times on, that lost no right tempo in 1,400 songs, made up and real.
/// It does lose made-up ones whose slow beat goes in half time under hats
/// in triplets, where the net itself is wrong. The net is not asked about
/// half of two thirds: a slow beat with triplets in it is no less the beat
/// where the net counts the triplets. Nor about three halves: in a fast
/// waltz whose pulse is two beats they are the bar, and it may well count
/// the bars.)
const NET_THREES: f32 = 5.0;
/// What makes a beat plain (see `map`), each from where it counts for
/// nothing to where it counts in full (or, of the third, from where it
/// takes nothing away to where it leaves nothing): how many times the
/// usual a tempo stands out in its stretch, how many times the usual new
/// sound falls on the beats, and how far from the tempo's the beats are
/// apart.
const PLAIN: (f32, f32) = (1.3, 2.8);
const CATCH: (f32, f32) = (1.5, 4.0);
const STEADY: (f32, f32) = (0.03, 0.12);
/// How much new sound the beats must catch, as it is and not beside
/// what is usual about them, to be beats at all: pads, a drone or a
/// voice alone come round as well, and catch next to none.
const FAINT: (f32, f32) = (0.3, 0.6);

/// A song as it was found to go, having been heard whole.
#[derive(Clone, Default)]
pub struct Map {
    /// When each beat falls, in seconds into the song.
    pub beats: Vec<f64>,
    /// How plainly the music has each, 0..1, as the grid's hold is told:
    /// near 0 where there is no steady beat to find.
    pub held: Vec<f32>,
    /// Each beat's bar: how many beats it has, and which beats begin one
    /// (those whose place in `beats` is this plus a multiple of that).
    pub bars: Vec<(u8, u8)>,
}

/// The stretches of a song of `n` moments, each from and up to.
fn stretches(n: usize) -> Vec<(usize, usize)> {
    if n <= STRETCH {
        return vec![(0, n)];
    }
    let count = (n - STRETCH).div_ceil(EVERY) + 1;
    (0..count)
        .map(|w| {
            let from = (w * EVERY).min(n - STRETCH);
            (from, from + STRETCH)
        })
        .collect()
}

/// Where between three values, the middle one the highest, the crest of
/// the curve through them lies: from half a step before the middle to
/// half a step after.
fn crest(below: f32, at: f32, above: f32) -> f32 {
    let curve = below - 2.0 * at + above;
    if curve < -1e-12 {
        (0.5 * (below - above) / curve).clamp(-0.5, 0.5)
    } else {
        0.0
    }
}

/// How well a stretch of new sound repeats at each lag up to `LAGS`; and
/// from that how much each beat period stands out in it, as the grid
/// weighs it: a beat repeats at twice and four times its period as well,
/// or in a waltz at three times, and tempos near `LIKELY` are likelier.
fn repeats(o: &[f32], acf: &mut [f32], salience: &mut [f32]) {
    let n = o.len();
    acf.fill(0.0);
    alike(o, 0, &mut acf[..=LAGS.min(n.saturating_sub(1))]);
    let at = |lag: usize| acf.get(lag).copied().unwrap_or(0.0);
    salience.fill(0.0);
    for (lag, salience) in salience.iter_mut().enumerate().take(LONGEST + 1).skip(SHORTEST) {
        let octaves = (lag as f32 / LIKELY).log2() / SPREAD;
        let prior = (-0.5 * octaves * octaves).exp();
        let twos = 0.5 * at(2 * lag) + 0.25 * at(4 * lag);
        let threes = 0.6 * at(3 * lag);
        *salience = prior * (at(lag) + twos.max(threes));
    }
}

/// A beat period finer than a whole number of moments: the crest of the
/// salience about `lag`, and then where exactly the stretch repeats at
/// two, three and four beats, which says how long one is two, three and
/// four times as finely.
fn fine(acf: &[f32], salience: &[f32], lag: usize) -> f32 {
    let coarse = lag as f32
        + crest(
            salience[(lag - 1).max(SHORTEST)],
            salience[lag],
            salience[(lag + 1).min(LONGEST)],
        );
    let (mut sum, mut weight) = (0.0, 0.0);
    for k in 1..=4usize {
        let center = (k as f32 * coarse).round() as usize;
        let Some(j) =
            (center.saturating_sub(k).max(2)..=(center + k).min(LAGS - 1)).max_by(|&a, &b| acf[a].total_cmp(&acf[b]))
        else {
            continue;
        };
        let (a, b, c) = (acf[j - 1], acf[j], acf[j + 1]);
        if b <= 0.0 || b < a || b < c {
            continue;
        }
        sum += b * (j as f32 + crest(a, b, c));
        weight += b * k as f32;
    }
    if weight > 0.0 { sum / weight } else { coarse }
}

/// The tempo of each stretch of the song, as a beat period in moments:
/// for each the period that stands out most, but chosen for all of them
/// together, a change from one stretch to the next costing more the
/// further it goes. (A stretch that is unclear by itself takes its tempo
/// from those around it.) The level it is counted at is the lean's. With
/// each, how far it stands out in its stretch: as many times what a
/// period does on average.
fn tempos(new: &[f32], stretches: &[(usize, usize)]) -> (Vec<f32>, Vec<[f32; 2]>) {
    let states = LONGEST - SHORTEST + 1;
    let (mut acf, mut salience) = (vec![0.0f32; LAGS + 2], vec![0.0f32; LONGEST + 2]);
    // Each stretch's saliences, as shares of its best; and what was found
    // of it, to look closer at the period chosen.
    let mut kept: Vec<(Vec<f32>, Vec<f32>)> = Vec::with_capacity(stretches.len());
    let mut shares: Vec<Vec<f32>> = Vec::with_capacity(stretches.len());
    for &(from, to) in stretches {
        repeats(&new[from..to], &mut acf, &mut salience);
        let top = salience[SHORTEST..=LONGEST].iter().cloned().fold(0.0, f32::max);
        shares.push(
            salience[SHORTEST..=LONGEST]
                .iter()
                .map(|s| if top > 1e-9 { s / top } else { 0.0 })
                .collect(),
        );
        kept.push((acf.clone(), salience.clone()));
    }
    let cost: Vec<f32> = (0..states * states)
        .map(|i| {
            let (a, b) = ((SHORTEST + i / states) as f32, (SHORTEST + i % states) as f32);
            let octaves = (b / a).log2();
            (DRIFT * octaves * octaves).min(LEAP)
        })
        .collect();
    let mut best = shares[0].clone();
    let mut came: Vec<Vec<u8>> = vec![Vec::new()];
    for share in &shares[1..] {
        let mut next = vec![0.0f32; states];
        let mut from = vec![0u8; states];
        for b in 0..states {
            let (a, score) = (0..states)
                .map(|a| (a, best[a] - cost[a * states + b]))
                .max_by(|x, y| x.1.total_cmp(&y.1))
                .unwrap_or((b, 0.0));
            next[b] = score + share[b];
            from[b] = a as u8;
        }
        best = next;
        came.push(from);
    }
    let mut state = (0..states).max_by(|&a, &b| best[a].total_cmp(&best[b])).unwrap_or(0);
    let mut lags = vec![0usize; stretches.len()];
    for w in (0..stretches.len()).rev() {
        lags[w] = SHORTEST + state;
        if w > 0 {
            state = came[w][state] as usize;
        }
    }
    lags.iter()
        .zip(&kept)
        .map(|(&lag, (acf, salience))| {
            let usual = salience[SHORTEST..=LONGEST].iter().sum::<f32>() / states as f32;
            let again = acf[lag - 1].max(acf[lag]).max(acf[lag + 1]) / acf[0].max(1e-12);
            (fine(acf, salience, lag), [salience[lag] / usual.max(1e-9), again])
        })
        .unzip()
}

/// How many moments after a kick and after a snare sounds (which is where
/// its hit is kept) the new sound it brought stands highest, as measured
/// on recordings (`hit_lag` in real.rs): the hits' curves are moved that
/// much later, to lie where the beats are laid.
const HEARD: [usize; 2] = [4, 5];

/// How many moments after a beat sounds the new sound it brings stands
/// highest, which is where the beats are laid (the grid's `LATE`).
const SOUNDED: usize = (LATE as f64 * RATE) as usize;

/// A curve moved `by` moments later.
fn later(mut curve: Vec<f32>, by: usize) -> Vec<f32> {
    let by = by.min(curve.len());
    curve.rotate_right(by);
    curve[..by].fill(0.0);
    curve
}

/// The curves a song's level, beats and bars are found in.
struct Curves {
    /// The new sound and the low end's, each less its slow trend.
    new: Vec<f32>,
    low: Vec<f32>,
    /// The kick's and the snare's hits, as bumps.
    kick: Vec<f32>,
    snare: Vec<f32>,
    /// How much the notes sounding change (over two fifths of a second
    /// either side), and how much louder the low end is than just before.
    turn: Vec<f32>,
    rise: Vec<f32>,
}

impl Curves {
    fn new(moments: &[Moment]) -> Self {
        let loud: Vec<f32> = moments.iter().map(|m| m.loud.sqrt()).collect();
        Self {
            new: stand_out(&moments.iter().map(|m| m.new).collect::<Vec<f32>>()),
            low: stand_out(&moments.iter().map(|m| m.low).collect::<Vec<f32>>()),
            kick: later(bumps(moments, 0), HEARD[0]),
            snare: later(bumps(moments, 1), HEARD[1]),
            turn: turns(moments, 40),
            rise: (0..loud.len())
                .map(|i| {
                    let later: f32 = loud[i..(i + 15).min(loud.len())].iter().sum();
                    let earlier: f32 = loud[i.saturating_sub(15)..i].iter().sum();
                    (later - earlier).max(0.0) / (later + earlier).max(1e-6)
                })
                .collect(),
        }
    }
}

/// A curve at its highest within `reach` moments of a place in it.
fn near_to(curve: &[f32], at: f32, reach: usize) -> f32 {
    let center = at.round().max(0.0) as usize;
    let (from, to) = (center.saturating_sub(reach), (center + reach + 1).min(curve.len()));
    if from >= to {
        return 0.0;
    }
    curve[from..to].iter().cloned().fold(0.0, f32::max)
}

/// What tells the level a song's beat is counted at, once a pulse has
/// been laid through a run of it: all of it read off the pulses and the
/// places halfway between them, so that it holds however the tempo
/// wanders.
#[derive(Clone, Copy, Default)]
struct Signs {
    /// How plainly the kick and the snare take turns half a pulse apart,
    /// a pulse apart and two.
    turns: [f32; 3],
    /// How plainly the song comes round in threes of half a pulse, of a
    /// pulse and of two: after three and after six, and not after two,
    /// four or eight. (The low end's new sound, counted twice, all the
    /// new sound, the notes changing and the low end growing louder.)
    threes: [f32; 3],
    /// How much more new sound falls a third and two thirds of the way
    /// from one pulse to the next than halfway, beside what falls on the
    /// pulses: a pulse that is three of something.
    inside: f32,
}

fn signs(curves: &Curves, pulses: &[usize]) -> Signs {
    if pulses.len() < 12 {
        return Signs::default();
    }
    let mut places = Vec::with_capacity(2 * pulses.len());
    for w in pulses.windows(2) {
        places.extend([w[0] as f32, 0.5 * (w[0] + w[1]) as f32]);
    }
    let row = |curve: &[f32], reach: usize| -> Vec<f32> { places.iter().map(|&x| near_to(curve, x, reach)).collect() };
    // (Less what is usual in it, so that only what comes and goes counts.)
    let level = |curve: &[f32]| -> Vec<f32> {
        let row = row(curve, 3);
        let mean = row.iter().sum::<f32>() / row.len().max(1) as f32;
        row.iter().map(|v| v - mean).collect()
    };
    let (kick, snare) = (row(&curves.kick, 2), row(&curves.snare, 2));
    let rows = [
        (2.0, level(&curves.low)),
        (1.0, level(&curves.new)),
        (1.0, level(&curves.turn)),
        (1.0, level(&curves.rise)),
    ];
    let three = |m: usize, others: &[usize]| {
        rows.iter()
            .map(|(weight, row)| {
                let own = |lag: usize| echo(row, row, lag);
                weight * (own(m).min(own(2 * m)) - others.iter().map(|&l| own(l)).fold(f32::MIN, f32::max))
            })
            .sum::<f32>()
    };
    let part = |f: f32| {
        pulses
            .windows(2)
            .map(|w| near_to(&curves.new, w[0] as f32 + f * (w[1] - w[0]) as f32, 2))
            .sum::<f32>()
            / (pulses.len() - 1) as f32
    };
    Signs {
        turns: [1, 2, 4].map(|m| take_turns(&kick, &snare, m)),
        threes: [
            three(3, &[2, 4, 8]),
            three(6, &[3, 4, 8, 16]),
            three(12, &[6, 8, 16, 32]),
        ],
        inside: (part(1.0 / 3.0).min(part(2.0 / 3.0)) - part(0.5)) / part(0.0).max(1e-9),
    }
}

/// The level a run of the song is counted at: how many times its pulse's
/// period (`period`, in moments) the beat's is, and the beats to the bar.
/// (See the head of this file.)
fn level(signs: &Signs, period: f32) -> (f32, usize) {
    plain_level(signs, period).unwrap_or((1.0, 4))
}

/// The level, where the song shows it plainly: where the kick and the
/// snare take turns plainly, or the song comes round in threes (none
/// where neither shows, and the level nearest 120 a minute is taken).
fn plain_level(signs: &Signs, period: f32) -> Option<(f32, usize)> {
    let fits = |times: f32| (SHORTEST as f32..=LONGEST as f32).contains(&(period * times));
    let most = |of: &[f32; 3]| {
        (0..3)
            .filter(|&l| fits(LEVELS[l]))
            .max_by(|&a, &b| of[a].total_cmp(&of[b]))
            .map(|l| (LEVELS[l], of[l]))
    };
    // The kick and the snare, where they take turns plainly.
    if let Some((times, _)) = most(&signs.turns).filter(|m| m.1 >= TURNS) {
        return Some((times, 4));
    }
    most(&signs.threes)
        .filter(|m| m.1 >= THREES)
        .map(|(times, _)| (times, 3))
}

/// A run of the song at one tempo: the stretches and the moments it is
/// from and up to.
fn runs(stretches: &[(usize, usize)], periods: &[f32], n: usize) -> Vec<(usize, usize, usize, usize)> {
    let mut out = Vec::new();
    let mut a = 0;
    for b in 1..=stretches.len() {
        if b < stretches.len() && (periods[b] / periods[b - 1] - 1.0).abs() <= SAME {
            continue;
        }
        let from = if a == 0 { 0 } else { stretches[a].0 + STRETCH / 2 };
        let to = if b == stretches.len() {
            n
        } else {
            stretches[b].0 + STRETCH / 2
        };
        out.push((a, b, from, to));
        a = b;
    }
    out
}

/// Lay the beats through the song: of all the ways to, at about the
/// period the song has at each moment (`period`, in moments), the one
/// that catches the most of the new sound `o`. Returns the moment of
/// each beat.
fn lay(o: &[f32], period: &[f32]) -> Vec<usize> {
    let n = o.len();
    if n == 0 {
        return Vec::new();
    }
    let logs: Vec<f32> = (0..=2 * LONGEST + 2).map(|d| (d.max(1) as f32).ln()).collect();
    let mut score = vec![0.0f32; n];
    let mut came = vec![usize::MAX; n];
    for t in 0..n {
        let p = period[t].clamp(SHORTEST as f32, LONGEST as f32);
        let (near, far) = ((0.5 * p).round() as usize, (2.0 * p).round() as usize);
        let log_p = p.ln();
        let mut best = (f32::MIN, usize::MAX);
        for d in near.max(1)..=far.min(t) {
            let off = logs[d] - log_p;
            let s = score[t - d] - TIGHT * off * off;
            if s > best.0 {
                best = (s, t - d);
            }
        }
        // (The first beats of the song have none before them.)
        if best.1 != usize::MAX {
            score[t] = o[t] + best.0;
            came[t] = best.1;
        } else {
            score[t] = o[t];
        }
    }
    // The last beat: the best in the song's last period; and back from it.
    let tail = n - (period[n - 1].round() as usize).clamp(1, n);
    let mut at = (tail..n)
        .max_by(|&a, &b| score[a].total_cmp(&score[b]))
        .unwrap_or(n - 1);
    let mut beats = vec![at];
    while came[at] != usize::MAX {
        at = came[at];
        beats.push(at);
    }
    beats.reverse();
    beats
}

/// Where the beats laid through a run of the song (`beats`, the moment of
/// each; the run is the moments `from` up to `to`) keep one tempo to the
/// hundredth of a beat, as music made to a click does: the straight row
/// they lie on, as the exact place of each of its beats, in moments. The
/// beats laid go by what sounds about them, so where the kick drops out
/// and only what falls between the beats is left they slip over to it;
/// a straight row runs on through. Its tempo is the one at which the
/// beats laid lie nearest to one row, those that slipped halfway counting
/// as on it; and of the two rows that leaves, half a beat apart, it is
/// the one that catches more of what the beats were laid by (`o`: the
/// new sound, and the pulse net's word on where the beats fall) over the
/// whole run.
fn straight(o: &[f32], beats: &[usize], from: usize, to: usize) -> Option<Vec<f64>> {
    let m = beats.len();
    if m < 16 {
        return None;
    }
    let usual = (beats[m - 1] - beats[0]) as f64 / (m - 1) as f64;
    // How near one row beats lie at a tempo, 0..1, and where on it: the
    // length and the angle of the sum of them as turns about a circle
    // that goes round twice a beat.
    let lie = |beats: &mut dyn Iterator<Item = usize>, period: f64| {
        let (mut re, mut im, mut count) = (0.0f64, 0.0f64, 0usize);
        for b in beats {
            let angle = 2.0 * std::f64::consts::TAU * (b - from) as f64 / period;
            re += angle.cos();
            im += angle.sin();
            count += 1;
        }
        (re.hypot(im) / count.max(1) as f64, im.atan2(re))
    };
    // (In steps so small that from one to the next the row's last place
    // moves a fiftieth of a beat; and of a very long run by every few
    // beats, which tell the tempo as finely.)
    let steps = (ABOUT * m as f64 * 50.0).ceil() as i64;
    let every = m.div_ceil(1024);
    let mut best = (0.0, usual);
    for step in -steps..=steps {
        let period = usual * (1.0 + ABOUT * step as f64 / steps as f64);
        let near = lie(&mut beats.iter().copied().step_by(every), period).0;
        if near > best.0 {
            best = (near, period);
        }
    }
    let period = best.1;
    let (near, angle) = lie(&mut beats.iter().copied(), period);
    if near < STRAIGHT as f64 {
        return None;
    }
    let half = 0.5 * period;
    let place = from as f64 + (angle / (2.0 * std::f64::consts::TAU) * period).rem_euclid(half);
    let row = |place: f64| -> Vec<f64> {
        let first = ((from as f64 - place) / period).ceil() as i64;
        (first..)
            .map(|k| place + k as f64 * period)
            .take_while(|&t| t < to as f64)
            .collect()
    };
    let caught = |row: &[f64]| row.iter().map(|&t| near_to(o, t as f32, 2)).sum::<f32>();
    let (a, b) = (row(place), row(place + half));
    Some(if caught(&a) >= caught(&b) { a } else { b })
}

/// A song's bars: for each beat (the moment each falls at), which beats
/// begin its bar, as the place among the beats of one that does, counted
/// in bars of `meter`. A bar's first beat is where the low end comes in
/// and where the notes sounding change; a bar is as long as the last
/// unless a good deal says otherwise.
/// A pulse net's word on where bars begin, moment by moment (how near a
/// bar's first beat it had the music); what it counts for; and whether it
/// goes unheard where the kick falls on nearly every beat.
struct FirstSaid<'a> {
    near: &'a [f32],
    word: f32,
    floor: bool,
}

fn bars(moments: &[Moment], curves: &Curves, said: &FirstSaid, beats: &[usize], meter: usize) -> Vec<(u8, u8)> {
    let n = beats.len();
    if n < 2 {
        return vec![(meter as u8, 0); n];
    }
    let (heavy, turn) = firstness(moments, curves, beats);
    // (And the pulse net's word on each beat, where it had one: the most
    // it said about where the beat sounded, which is a little before
    // where the beat was laid.)
    let told: Vec<f32> = beats
        .iter()
        .map(|&beat| {
            let at = beat.saturating_sub(SOUNDED);
            (at.saturating_sub(3)..(at + 4).min(said.near.len()))
                .map(|j| said.near[j])
                .fold(0.0, f32::max)
        })
        .collect();
    let mean = |v: &[f32]| (v.iter().sum::<f32>() / v.len() as f32).max(1e-9);
    let (heavy_mean, turn_mean, told_mean) = (mean(&heavy), mean(&turn), mean(&told));
    // (Not where the kick falls on nearly every beat, wherever there is
    // a kick about at all: of such music the net is as often wrong as
    // right, as the grid has found.)
    let kick: Vec<bool> = beats
        .iter()
        .map(|&beat| near_to(&curves.kick, beat as f32, 2) > 0.0)
        .collect();
    let about = (0..n)
        .filter(|&i| kick[i.saturating_sub(2)..(i + 3).min(n)].contains(&true))
        .count();
    let kicked = kick.iter().filter(|&&k| k).count();
    let floor = said.floor && kicked > 0 && kicked as f32 >= FLOOR * about as f32;
    let word = if told_mean > 0.02 && !floor {
        said.word / told_mean
    } else {
        0.0
    };
    let first: Vec<f32> = (0..n)
        .map(|i| heavy[i] / heavy_mean + turn[i] / turn_mean + word * told[i])
        .collect();
    // Which beats begin bars: every `meter`th, from wherever most of what
    // a first beat has falls; a bar cut short or run long costs `BREAK`.
    let slip = BREAK * 2.0;
    let mut score = vec![0.0f32; meter];
    let mut came: Vec<[u8; 4]> = Vec::with_capacity(n);
    for (i, f) in first.iter().enumerate() {
        let mut next = [0.0f32; 4];
        let mut from = [0u8; 4];
        let (other, best) = (0..meter)
            .map(|s| (s, score[s]))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((0, 0.0));
        for s in 0..meter {
            let before = (s + meter - 1) % meter;
            let (prev, value) = if i > 0 && best - slip > score[before] {
                (other, best - slip)
            } else {
                (before, score[before])
            };
            next[s] = value + if s == 0 { *f } else { 0.0 };
            from[s] = prev as u8;
        }
        score.copy_from_slice(&next[..meter]);
        came.push(from);
    }
    let mut state = (0..meter).max_by(|&a, &b| score[a].total_cmp(&score[b])).unwrap_or(0);
    let mut out = vec![(meter as u8, 0u8); n];
    for i in (0..n).rev() {
        out[i] = (meter as u8, ((i + meter - state % meter) % meter) as u8);
        state = came[i][state] as usize;
    }
    out
}

/// What each beat (the moment each falls at; two at the least) has of
/// what a bar's first beat has: the most of the low end's new sound
/// about it; and how much of the notes of the `CHANGE` beats from it on
/// were not among the notes of as many before it, where the sound is
/// notes at all.
fn firstness(moments: &[Moment], curves: &Curves, beats: &[usize]) -> (Vec<f32>, Vec<f32>) {
    let n = beats.len();
    let tones = |from: usize, to: usize| {
        let mut sum = [0.0f32; 12];
        let mut tuned = 0.0;
        for m in &moments[from.min(moments.len())..to.min(moments.len())] {
            for (s, t) in sum.iter_mut().zip(&m.tones) {
                *s += t;
            }
            tuned += m.tuned;
        }
        let all = sum.iter().sum::<f32>().max(1e-9);
        (sum.map(|v| v / all), tuned / (to.max(from + 1) - from) as f32)
    };
    let mut heavy = vec![0.0f32; n];
    let mut turn = vec![0.0f32; n];

    // (A beat past either end of them falls where the tempo there has it.)
    let at = |i: i64| -> usize {
        let at = if i < 0 {
            let took = (beats[1] - beats[0]) as i64;
            beats[0] as i64 + i * took
        } else if i as usize >= n {
            let took = (beats[n - 1] - beats[n - 2]) as i64;
            beats[n - 1] as i64 + (i - (n as i64 - 1)) * took
        } else {
            beats[i as usize] as i64
        };
        at.max(0) as usize
    };
    for i in 0..n {
        heavy[i] = (beats[i].saturating_sub(3)..(beats[i] + 4).min(curves.low.len()))
            .map(|j| curves.low[j])
            .fold(0.0, f32::max);
        let i = i as i64;
        let (this, tuned) = tones(at(i), at(i + CHANGE));
        let (last, _) = tones(at(i - CHANGE), at(i));
        let weight = ((tuned - 0.12) / (0.26 - 0.12)).clamp(0.0, 1.0);
        turn[i as usize] = weight * this.iter().zip(&last).map(|(a, b)| (a - b).max(0.0)).sum::<f32>();
    }
    (heavy, turn)
}

/// What was found of a song on the way to its beats.
struct Found {
    /// The moment of each beat, and each beat's bar.
    laid: Vec<usize>,
    bars: Vec<(u8, u8)>,
    /// Where a beat is one of a straight row's, its exact place, in
    /// moments.
    exact: Vec<Option<f64>>,
    /// The new sound the beats were laid by, and the beat's period at
    /// every moment; and the new sound as it was, less its slow trend.
    o: Vec<f32>,
    period: Vec<f32>,
    new: Vec<f32>,
    /// How far each stretch's tempo stands out in it, and where each
    /// stretch's middle is.
    plain: Vec<[f32; 2]>,
    middles: Vec<f32>,
    /// (Each run: its pulse, what told its level, and the level.)
    #[cfg(test)]
    told: Vec<(f32, Signs, f32, usize, Option<RunSaid>)>,
    /// (The curves the beats and the bars were found by: see `kept`.)
    #[cfg(test)]
    kept: Vec<Vec<f32>>,
}

fn find(moments: &[Moment], whole: Option<&Words>) -> Option<Found> {
    let n = moments.len();
    if n < 4 * LONGEST {
        return None;
    }
    let curves = Curves::new(moments);
    if curves.new.iter().sum::<f32>() / (n as f32) < 1e-4 {
        return None;
    }
    // The tempo, stretch by stretch; and the pulse's period at every
    // moment: each stretch's at its middle, and between two middles of
    // one run a share of each.
    let stretches = stretches(n);
    let (mut periods, plain) = tempos(&curves.new, &stretches);
    let runs = runs(&stretches, &periods, n);
    let mut period = vec![0.0f32; n];
    let middle = |w: usize| (stretches[w].0 + stretches[w].1) as f32 / 2.0;
    for &(a, b, from, to) in &runs {
        // (The last stretch whose middle has been passed.)
        let mut w = a;
        for (t, p) in period.iter_mut().enumerate().take(to).skip(from) {
            while w + 1 < b && middle(w + 1) <= t as f32 {
                w += 1;
            }
            let share = if w + 1 < b {
                ((t as f32 - middle(w)) / (middle(w + 1) - middle(w))).clamp(0.0, 1.0)
            } else {
                0.0
            };
            *p = periods[w] + (periods[(w + 1).min(b - 1)] - periods[w]) * share;
        }
    }
    // The new sound against what is usual about it, over five seconds
    // either side, so that a quiet passage's beats count as a loud one's.
    let half = (5.0 * RATE) as usize;
    let mut squares = Vec::with_capacity(n + 1);
    squares.push(0.0f64);
    for v in &curves.new {
        squares.push(squares[squares.len() - 1] + (*v as f64) * (*v as f64));
    }
    let o: Vec<f32> = (0..n)
        .map(|i| {
            let (from, to) = (i.saturating_sub(half), (i + half + 1).min(n));
            let usual = ((squares[to] - squares[from]) / (to - from) as f64).sqrt() as f32;
            if usual > 1e-6 { curves.new[i] / usual } else { 0.0 }
        })
        .collect();
    // The beats are laid by the new sound and by the pulse net's word on
    // where the beats fall, where the song was heard with one: how near
    // a beat it had each moment, moved to where a beat's new sound
    // stands highest. (Where a net heard the song whole, its word: see
    // `Pulse`.)
    let net = net_words();
    let (near, first, [word, first_word], floor) = match whole {
        Some(whole) => {
            let (near, first) = said_through(whole, moments, net.0);
            (near, first, net.0, net.2)
        }
        None => (
            moments.iter().map(|m| m.on_beat).collect(),
            moments.iter().map(|m| m.first).collect(),
            words(),
            true,
        ),
    };
    let said = later(near, SOUNDED);
    let by: Vec<f32> = o.iter().zip(&said).map(|(o, said)| o + word * said).collect();
    let mut pulses = lay(&by, &period);
    // A pulse that is three of something (the music's notes fall a third
    // and two thirds of the way along it, and none halfway) is most often
    // no level of the music's, and is laid again at two of them. But the
    // beats of a song in 12/8 are three of something too: a net that heard
    // the song whole says which it is, unless the kick and the snare
    // plainly take turns at two of them. Then the threes are a riff's,
    // played across the beat, and may have led the net astray. And where
    // that net is far surer of two of them than of the pulse, its word is
    // taken alone: the notes may be too soft to show the threes, or fall
    // halfway as well (six sixteenths, with a stab on every third).
    let within = |pulses: &[usize], from: usize, to: usize| -> Vec<usize> {
        pulses.iter().copied().filter(|&t| t >= from && t < to).collect()
    };
    let mut dotted = false;
    for &(a, b, from, to) in &runs {
        let pulse = periods[a..b].iter().sum::<f32>() / (b - a) as f32;
        let two_thirds = pulse * 2.0 / 3.0;
        let is_three = two_thirds >= SHORTEST as f32 && signs(&curves, &within(&pulses, from, to)).inside >= INSIDE;
        let shorter: Vec<f32> = period[from..to].iter().map(|p| p * 2.0 / 3.0).collect();
        // How likely the net has a tempo at each level, and at the likeliest
        // of some. (None where no net heard it: the notes alone decide.)
        let levels = |period: f32| {
            let said = whole.and_then(|w| said_of_run(w, period, from, to));
            said.map_or([None; LEVELS.len()], |said| said.held)
        };
        let likeliest = |held: &[Option<f32>]| held.iter().flatten().copied().reduce(f32::max);
        // Whether the drums plainly go in fours at two of the three. (Laid by
        // the new sound alone, for it is the net's word that is in doubt.)
        let drummed = || {
            let laid: Vec<usize> = lay(&o[from..to], &shorter).iter().map(|t| t + from).collect();
            matches!(plain_level(&signs(&curves, &laid), two_thirds), Some((_, 4)))
        };
        // (Two of the three may be shorter than any beat: the level told below
        // is then twice that.)
        let (own, other) = (likeliest(&levels(pulse)), levels(two_thirds));
        let sure = own
            .zip(likeliest(&other[1..]))
            .is_some_and(|(own, other)| other > NET_THREES * own);
        if sure || is_three && (own <= likeliest(&other) || drummed()) {
            period[from..to].copy_from_slice(&shorter);
            periods[a..b].iter_mut().for_each(|p| *p *= 2.0 / 3.0);
            dotted = true;
        }
    }
    if dotted {
        pulses = lay(&by, &period);
    }
    // From the pulses of each run, the level its beat is counted at.
    let mut meters = vec![4usize; n];
    let mut moved = false;
    #[cfg(test)]
    let mut told = Vec::new();
    for &(a, b, from, to) in &runs {
        let pulse = periods[a..b].iter().sum::<f32>() / (b - a) as f32;
        let signs = signs(&curves, &within(&pulses, from, to));
        let (mut times, mut meter) = level(&signs, pulse);
        let said = whole.and_then(|w| said_of_run(w, pulse, from, to));
        let heeded = said.as_ref().filter(|said| match net.1 {
            1 | 2 => true,
            3 | 4 => plain_level(&signs, pulse).is_none() && said.surer() >= NET_SURER,
            _ => false,
        });
        if let Some((by, beats)) = heeded.and_then(level_said) {
            times = by;
            meter = beats.filter(|_| matches!(net.1, 2 | 4)).unwrap_or(meter);
        }
        #[cfg(test)]
        told.push((pulse, signs, times, meter, said));
        moved |= times != 1.0;
        for (p, m) in period[from..to].iter_mut().zip(&mut meters[from..to]) {
            *p *= times;
            *m = meter;
        }
    }
    let laid = if moved { lay(&by, &period) } else { pulses };
    // Where a run was made to a click, its beats are a straight row.
    let (mut all, mut exact) = (Vec::with_capacity(laid.len()), Vec::with_capacity(laid.len()));
    for &(_, _, from, to) in &runs {
        let own = within(&laid, from, to);
        match straight(&by, &own, from, to) {
            Some(row) => {
                all.extend(row.iter().map(|&t| (t.round() as usize).min(n - 1)));
                exact.extend(row.into_iter().map(Some));
            }
            None => {
                exact.extend(own.iter().map(|_| None));
                all.extend(own);
            }
        }
    }
    let laid = all;
    #[cfg(test)]
    let kept = vec![
        by.clone(),
        period.clone(),
        curves.low.clone(),
        curves.turn.clone(),
        later(first.clone(), SOUNDED),
        meters.iter().map(|&m| m as f32).collect(),
        o.clone(),
        (0..n)
            .map(|k| ((k as f64 + SETTLE) / RATE - LATE as f64) as f32)
            .collect(),
    ];
    // The bars, run by run.
    let mut bars_of = Vec::with_capacity(laid.len());
    let mut from = 0;
    while from < laid.len() {
        let meter = meters[laid[from]];
        let to = (from..laid.len())
            .find(|&i| meters[laid[i]] != meter)
            .unwrap_or(laid.len());
        let said = FirstSaid {
            near: &first,
            word: first_word,
            floor,
        };
        for (meter, first) in bars(moments, &curves, &said, &laid[from..to], meter) {
            // (As a place among all the song's beats.)
            bars_of.push((meter, ((from + first as usize) % meter as usize) as u8));
        }
        from = to;
    }
    Some(Found {
        laid,
        bars: bars_of,
        exact,
        o,
        period,
        new: curves.new,
        plain,
        middles: (0..stretches.len()).map(middle).collect(),
        #[cfg(test)]
        told,
        #[cfg(test)]
        kept,
    })
}

/// The curves a song's beats and bars are found by, moment by moment, for
/// trying other ways of finding them: what the beats are laid by, the
/// beat's period, the low end's new sound, how much the notes change, the
/// pulse net's word on bars' first beats (moved as its word on the beats
/// is), the beats to the bar, the new sound against what is usual about
/// it, and the time each moment stands for in the song, in seconds.
#[cfg(test)]
pub fn kept(moments: &[Moment], whole: Option<&Words>) -> Vec<Vec<f32>> {
    find(moments, whole).map(|found| found.kept).unwrap_or_default()
}

/// What says how plainly the music has each beat that was laid (see
/// `map`): how far the tempo of the stretch it is in stands out from the
/// others; how much more new sound falls on the beats about it than
/// anywhere, on average; how far from the tempo's the beats about it are
/// apart, as a share; how much of the stretch's new sound comes round
/// again a beat later (which a table shows, and nothing goes by); and
/// how much new sound the beats about it catch, as it is.
fn plainness(found: &Found) -> Vec<[f32; 5]> {
    let Found {
        laid,
        o,
        period,
        plain,
        middles,
        new,
        ..
    } = found;
    let n = o.len();
    (0..laid.len())
        .map(|i| {
            let stretch = middles.partition_point(|&m| m < laid[i] as f32);
            let stretch = match (stretch.checked_sub(1), middles.get(stretch)) {
                (Some(a), Some(&b)) if laid[i] as f32 - middles[a] < b - laid[i] as f32 => a,
                (Some(a), None) => a,
                _ => stretch,
            };
            let (a, b) = (i.saturating_sub(4), (i + 5).min(laid.len()));
            let on = laid[a..b].iter().map(|&t| o[t]).sum::<f32>() / (b - a) as f32;
            let (from, to) = (laid[a], (laid[b - 1] + 1).min(n));
            let all = o[from..to].iter().sum::<f32>() / (to - from) as f32;
            let off = laid[a..b]
                .windows(2)
                .map(|w| ((w[1] - w[0]) as f32 / period[w[0]].max(1.0)).ln().abs())
                .sum::<f32>()
                / (b - a - 1).max(1) as f32;
            let [stands, again] = plain.get(stretch).copied().unwrap_or_default();
            let loud = laid[a..b].iter().map(|&t| near_to(new, t as f32, 2)).sum::<f32>() / (b - a) as f32;
            [stands, if all > 1e-6 { on / all } else { 0.0 }, off, again, loud]
        })
        .collect()
}

/// Find how a song goes, from what was heard of it moment by moment.
#[cfg(test)]
pub fn map(moments: &[Moment]) -> Map {
    map_with(moments, None)
}

/// The same, where a net heard the song whole (`Pulse`) and said `whole`.
pub fn map_with(moments: &[Moment], whole: Option<&Words>) -> Map {
    let Some(found) = find(moments, whole) else {
        return Map::default();
    };
    let (laid, o) = (&found.laid, &found.o);
    let n = o.len();
    // Each beat between two moments, where the crest of its new sound is;
    // and as much sooner as the new sound a beat brings stands highest
    // after the beat sounds.
    let beats: Vec<f64> = laid
        .iter()
        .zip(&found.exact)
        .map(|(&t, exact)| {
            let at = exact.unwrap_or_else(|| {
                let between = t > 0 && t + 1 < n && o[t] >= o[t - 1] && o[t] >= o[t + 1];
                t as f64
                    + if between {
                        crest(o[t - 1], o[t], o[t + 1]) as f64
                    } else {
                        0.0
                    }
            });
            ((at + SETTLE) / RATE - LATE as f64).max(0.0)
        })
        .collect();
    // How plainly the music has each beat, as the grid's hold is told: a
    // tempo that stands out, beats that catch far more than falls
    // elsewhere, and that come as far apart as the tempo has them.
    let within = |v: f32, from: f32, to: f32| ((v - from) / (to - from)).clamp(0.0, 1.0);
    let held: Vec<f32> = plainness(&found)
        .iter()
        .map(|&[stands, catches, off, _, loud]| {
            (within(stands, PLAIN.0, PLAIN.1) * within(catches, CATCH.0, CATCH.1)).sqrt()
                * (1.0 - within(off, STEADY.0, STEADY.1))
                * within(loud, FAINT.0, FAINT.1)
        })
        .collect();
    Map {
        beats,
        held,
        bars: found.bars,
    }
}

/// What a song's level was chosen by, run by run: for a table.
#[cfg(test)]
pub fn explain(moments: &[Moment], whole: Option<&Words>) -> String {
    let Some(found) = find(moments, whole) else {
        return String::new();
    };
    found
        .told
        .iter()
        .map(|(pulse, s, times, meter, said)| {
            let net = said.map_or(String::new(), |said| {
                let held = said.held.map(|h| h.map_or("-".to_string(), |h| format!("{h:.2}")));
                format!(
                    " net x2 {} x1 {} x.5 {} beats to the bar {}",
                    held[0],
                    held[1],
                    held[2],
                    said.beats_to_bar.map_or("-".to_string(), |r| format!("{r:.2}"))
                )
            });
            format!(
                "[pulse {:.1} turns {:+.2?} threes {:+.2?} inside {:+.2}{net} -> x{} in {}]",
                6000.0 / pulse,
                s.turns,
                s.threes,
                s.inside,
                1.0 / times,
                meter
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// What each beat has of what a bar's first beat has (see `firstness`),
/// with when the beat falls: for a table.
#[cfg(test)]
pub fn firsts(moments: &[Moment]) -> Vec<(f64, f32, f32)> {
    let Some(found) = find(moments, None) else {
        return Vec::new();
    };
    let (heavy, turn) = firstness(moments, &Curves::new(moments), &found.laid);
    let at = found.laid.iter().map(|&t| (t as f64 + SETTLE) / RATE - LATE as f64);
    at.zip(heavy.into_iter().zip(turn))
        .map(|(t, (h, u))| (t, h, u))
        .collect()
}

/// What each beat's plainness is of (see `plainness`), with when the beat
/// falls: for a table.
#[cfg(test)]
pub fn plain(moments: &[Moment]) -> Vec<(f64, [f32; 5])> {
    let Some(found) = find(moments, None) else {
        return Vec::new();
    };
    let at = found.laid.iter().map(|&t| t as f64 / RATE);
    at.zip(plainness(&found)).collect()
}

/// How far into a moment what was summed over it lies, on average, in
/// moments: a moment is the hops that began in it, and each is heard at
/// its end.
const SETTLE: f64 = 0.75;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steady_click_is_counted() {
        // Half a minute of a click twice a second, low and all.
        let moments: Vec<Moment> = (0..3000)
            .map(|i| Moment {
                new: if i % 50 == 0 { 5.0 } else { 0.0 },
                low: if i % 50 == 0 { 1.0 } else { 0.0 },
                ..Moment::default()
            })
            .collect();
        let map = map(&moments);
        assert!((55..=62).contains(&map.beats.len()), "{} beats", map.beats.len());
        let mut gaps: Vec<f64> = map.beats.windows(2).map(|w| w[1] - w[0]).collect();
        gaps.sort_by(f64::total_cmp);
        assert!(
            (gaps[gaps.len() / 2] - 0.5).abs() < 0.011,
            "{} s apart",
            gaps[gaps.len() / 2]
        );
        assert!(map.held.iter().filter(|&&h| h > 0.5).count() * 2 > map.held.len());
        assert_eq!(map.bars.len(), map.beats.len());
    }

    /// A minute of a click every `every` moments, but for the moments
    /// `from` up to `to`, where it falls halfway between instead.
    fn clicks(every: usize, from: usize, to: usize) -> Vec<Moment> {
        (0..6000)
            .map(|i| {
                let between = (from..to).contains(&i);
                let on = if between {
                    i % every == every / 2
                } else {
                    i % every == 0
                };
                Moment {
                    new: if on { 5.0 } else { 0.0 },
                    low: if on && !between { 1.0 } else { 0.0 },
                    ..Moment::default()
                }
            })
            .collect()
    }

    #[test]
    fn a_row_runs_on_where_the_kick_drops_out() {
        // For ten seconds in the middle only what falls between the beats
        // sounds: the beats stay where they were, to the hundredth.
        let map = map(&clicks(50, 2500, 3500));
        assert!((115..=122).contains(&map.beats.len()), "{} beats", map.beats.len());
        let first = map.beats[4];
        for (i, at) in map.beats.iter().enumerate().skip(4) {
            let off = (at - first) / 0.5 - (i - 4) as f64;
            assert!(
                off.abs() < 0.03,
                "beat {i} at {at:.3} s is {off:+.2} of a beat off the row"
            );
        }
        // And on the click, where it is on the beat.
        let on = (map.beats[10] * RATE - SETTLE + LATE as f64 * RATE).rem_euclid(50.0);
        assert!(on.min(50.0 - on) < 1.5, "{on:.1} moments off the click");
    }

    #[test]
    fn a_click_in_threes_is_counted_at_the_beat_the_net_is_sure_of() {
        for (every, sure_of, beat) in [
            // Three sixteenths at 122 to the minute, two thirds of which are
            // too short for a beat; and six.
            (37, 49.3, 49.3),
            (74, 49.3, 49.3),
            // Two beats of a waltz at 182, where the net counts the bars.
            (66, 99.0, 33.0),
            // A slow beat at 54, counted twice as fast, where the net counts
            // the triplets in it.
            (111, 37.0, 55.5),
        ] {
            let step = A_DOUBLING * (60.0 * RATE as f32 / sure_of / SLOWEST).log2();
            let mut tempos = [0.005; TEMPOS];
            tempos[step.round() as usize] = 0.8;
            let words = Words {
                said: vec![Said::default(); 1200],
                tempos: vec![tempos; 1200],
            };
            let beats = map_with(&clicks(every, 0, 0), Some(&words)).beats;
            let apart = (beats[beats.len() - 1] - beats[0]) / (beats.len() - 1) as f64 * RATE;
            assert!(
                (apart - beat).abs() < 0.5,
                "a click every {every}: beats {apart:.1} apart"
            );
        }
    }

    #[test]
    fn faint_music_has_no_beats_held() {
        // The same click, a twentieth as hard: it comes round as well,
        // and is no beat to go by.
        let mut moments = clicks(50, 0, 0);
        for m in &mut moments {
            m.new *= 0.05;
            m.low *= 0.05;
        }
        let map = map(&moments);
        assert!(!map.beats.is_empty());
        assert!(map.held.iter().all(|&h| h < 0.1), "{:?}", &map.held[..8]);
    }

    #[test]
    fn the_beat_is_where_the_kick_and_the_snare_take_turns() {
        // A kick once every four places with a snare two after it and two
        // before the next: turns two places apart, and not one or four.
        let kick: Vec<f32> = (0..64).map(|i| if i % 4 == 0 { 1.0 } else { 0.0 }).collect();
        let snare: Vec<f32> = (0..64).map(|i| if i % 4 == 2 { 0.8 } else { 0.0 }).collect();
        assert!(take_turns(&kick, &snare, 2) > 0.8);
        assert!(take_turns(&kick, &snare, 1) < TURNS && take_turns(&kick, &snare, 4) < TURNS);
        // A kick once every eight with the snare on every fourth between
        // (as drum and bass has them): the same, the kick coming round
        // every four of them.
        let kick: Vec<f32> = (0..64).map(|i| if i % 8 == 0 { 1.0 } else { 0.0 }).collect();
        assert!(take_turns(&kick, &snare, 2) > 0.5);
        // And a snare on every place the kick is on takes no turns.
        assert!(take_turns(&kick, &kick, 2) < TURNS);
    }

    #[test]
    fn hits_are_kept_where_they_sounded() {
        let mut heard = Heard::new();
        let quiet = Hop {
            flux: [0.0; 5],
            level: [0.1; 5],
            classes: [0.0; 12],
            hits: [0.0; 2],
            live: true,
            said: Default::default(),
            said_for: 0.0,
        };
        // A snare told 0.5 s in: it sounded `WAITS[1]` before that.
        for hop in 0..200 {
            let mut now = quiet;
            if hop == 100 {
                now.hits[1] = 0.8;
            }
            heard.hear(&now, 0.005);
        }
        let moments = heard.done();
        assert_eq!(moments.len(), 100);
        let at = moments.iter().position(|m| m.hits[1] > 0.0).expect("a snare");
        assert_eq!(at, ((0.505 - WAITS[1] as f64) * RATE) as usize);
        assert!(bumps(moments, 1)[at] == 0.8 && bumps(moments, 1)[at + 3] > 0.0);
    }
}
