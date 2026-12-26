//! The mind: what the music is taken for, song by song. A small net that
//! is shown the looks of the music as it plays (looks.rs) and says what it
//! makes of the song: whether another one has just begun, whether this one
//! is ending, how far through it the music is, what it is about to do,
//! and which kinds of instrument are playing.
//!
//! These are things no rule tells well. One song gives way to another in
//! a hundred ways, and a song changes within itself in as many; an ending
//! may be a fade, a last chord or a drum fill. But they are easy to teach:
//! whether two stretches of music are of one song, and how long a song
//! still has to run, is known for certain of any music kept in files. So
//! the net is taught on songs laid one after another in every way they
//! follow each other (`teach/`: the scripts that teach it, and write
//! `mind.bin`), and here it is only run.
//!
//! Twice a second it looks at the last second of looks, a chunk. A stack
//! of small filters sums up the chunk's spectrum, another its notes and
//! its new sound; with them goes the rhythm of the last eight seconds
//! (how alike the new sound is to itself a beat or a bar later). What is
//! made of the chunk is then held against what was made of the last few
//! seconds and of the last half minute: a song sounds like itself, and
//! like no other, so that is what tells a leap within a song from a leap
//! into another. The same is done with the song's fingerprint: what a
//! second net (net.rs, `same.bin`), taught only to tell any two songs
//! apart, makes of the last three seconds. A memory (a gated recurrent
//! unit) carries what was made of every chunk so far, and the answers are
//! read from it. The whole of it is some three hundred thousand numbers,
//! and running it costs a few thousandths of a core.
//!
//! What is done here must be what `teach/mind.py` does, number for
//! number: `the_mind_answers_as_it_was_taught` holds the two together.

use std::sync::{Arc, LazyLock};

use super::looks::{A_SECOND, BANDS, CLASSES, FLUX, HITS, Look, WIDTH};
use super::net::{self, Follower};

/// How many looks a chunk is, and how many go by between chunks.
pub const CHUNK: usize = A_SECOND;
pub const EVERY: usize = A_SECOND / 2;
/// How far below a chunk's own level sound still counts (bels of power),
/// and how loud counts as sound at all.
const DEPTH: f32 = 5.0;
const SOUND: f32 = -8.0;
/// How fast the usual level follows the music up and down: its share of
/// the way there, a chunk (5 s and 20 s to get most of the way).
const UP: f32 = 0.095_162_58;
const DOWN: f32 = 0.024_690_09;
/// The rhythm: how alike the new sound of the last `SPAN` looks is to
/// itself a little later, for each of `LAGS` delays from `LAG` looks up
/// (0.15 s to 2.1 s: a beat, at any tempo, and a bar of most).
const SPAN: usize = 160;
const LAG: usize = 3;
const LAGS: usize = 40;
/// What has been made of the music lately, and for longer: how much of the
/// way each goes toward what is made of a chunk (4 s and 30 s to get most
/// of the way).
const LATELY: f32 = 0.117_503_1;
const LONGER: f32 = 0.016_528_55;

/// The kinds of instrument told apart, by what is heard of them in the
/// mix: taught on music whose every part is known (`teach/slakh.py`).
pub const WHO: [&str; 7] = ["Drums", "Bass", "Guitar", "Keys", "Strings", "Winds", "Synth"];
/// The answers: another song has just begun; this one ends within 5, 10
/// and 20 seconds; how far through it the music is; that within a few
/// seconds the music lifts (grows far louder, or its kick comes back),
/// falls away, goes over to another part; and that each of `WHO` is
/// playing.
pub const ANSWERS: usize = 8 + WHO.len();

/// Where each answer is among `Mind::answers`, as the mind was taught to
/// give them (`teach/mind.py` lists them). They are read by these names,
/// never by number, so that a mind taught more answers cannot shift what
/// any reader reads without a test saying so.
pub mod answer {
    /// Another song has just begun.
    pub const ANOTHER: usize = 0;
    /// The song ends within 5, 10 and 20 seconds.
    #[cfg_attr(not(test), allow(dead_code))] // (only the tests, so far)
    pub const ENDS_IN_5: usize = 1;
    pub const ENDS_IN_10: usize = 2;
    #[cfg_attr(not(test), allow(dead_code))] // (only the tests, so far)
    pub const ENDS_IN_20: usize = 3;
    /// How far through the song the music is.
    pub const THROUGH: usize = 4;
    /// Within a few seconds the music lifts, falls away, goes over to
    /// another part.
    pub const LIFTS: usize = 5;
    pub const FALLS: usize = 6;
    pub const GOES_OVER: usize = 7;
    /// Each of `WHO` is playing, from here on in its order.
    pub const PLAYING: usize = 8;
}
/// The sizes of the net: the filters' channels, what a chunk is summed up
/// as, the memory, and what is shown beside the spectrum.
const CHANNELS: [usize; 5] = [1, 16, 32, 48, 64];
const WIDE: usize = 96;
const MEMORY: usize = 128;
/// (The notes and the new sound. Not the hits or the measures, though a
/// look holds them: those are weighed against what the analyzer heard
/// before, so after a leap in the music they are not what they are in a
/// song heard from its start, which is how the net was taught.)
/// How many numbers the song's fingerprint is.
const PRINT: usize = 32;
const REST: usize = HITS - BANDS;
const REST_OUT: usize = 32;
const REST_LONG: usize = 5;
const RHYTHM_OUT: usize = 24;

/// How sure the mind must be that another song has begun to say so, and
/// for how many chunks running (one chunk's sureness comes and goes
/// within a song; a change of song stays); not again until it has been
/// half as sure, and this many seconds have gone. (How sure goes with
/// the net, and was chosen by what the app told of marked recordings
/// joined as sound (changes.rs). Of the songs that follow another, this
/// one tells of 55% across a living room where the net before it told of
/// 38%, and of as many played clean, 82%; through the computer's own
/// sound of 77% for 82%, as it takes a song skipped to for the same one
/// more often, but of a third fewer where none begins, 2.2 an hour for
/// 3.4. Asked to be less sure of what the computer plays, it told of
/// songs where none begins in made-up music. On the recordings kept back
/// from choosing it: across a living room 44% for 33%, with 0.9 an hour
/// told where none begins for 0.4; through the computer's own sound 73%
/// for 79%, with 1.6 an hour for 3.5.)
pub const SURE: f32 = 0.94;
const HOLD: u32 = 2;
const APART: f32 = 8.0;
/// How little power in a look counts as silence.
const SILENT: f32 = 1e-8;

/// A layer: so many weights for each of its outputs, and one more.
struct Layer {
    weights: Vec<f32>,
    bias: Vec<f32>,
}

impl Layer {
    /// Every input weighed for every output (and nothing under 0, with
    /// `floor`).
    fn weigh(&self, input: &[f32], out: &mut Vec<f32>, floor: bool) {
        out.clear();
        for (row, bias) in self.weights.chunks_exact(input.len()).zip(&self.bias) {
            let sum = row.iter().zip(input).map(|(w, x)| w * x).sum::<f32>() + bias;
            out.push(if floor { sum.max(0.0) } else { sum });
        }
    }

    /// As 3 by 3 filters over planes `h` by `w` (nothing beyond their
    /// edges), nothing under 0. (`framed` is room to work in.)
    fn filter(&self, input: &[f32], h: usize, w: usize, framed: &mut Vec<f32>, out: &mut Vec<f32>) {
        // Each plane in a frame of nothing, so that every place has all nine
        // about it, and a row is added up in one go.
        let (ins, wide) = (input.len() / (h * w), w + 2);
        framed.clear();
        framed.resize(ins * (h + 2) * wide, 0.0);
        for (plane, framed) in input.chunks_exact(h * w).zip(framed.chunks_exact_mut((h + 2) * wide)) {
            for (row, framed) in plane.chunks_exact(w).zip(framed.chunks_exact_mut(wide).skip(1)) {
                framed[1..=w].copy_from_slice(row);
            }
        }
        out.clear();
        for (weights, &bias) in self.weights.chunks_exact(9 * ins).zip(&self.bias) {
            let from = out.len();
            out.resize(from + h * w, bias);
            let plane = &mut out[from..];
            let weights = weights.as_chunks::<3>().0.as_chunks::<3>().0;
            for (framed, weights) in framed.chunks_exact((h + 2) * wide).zip(weights) {
                for (y, row) in plane.chunks_exact_mut(w).enumerate() {
                    let [over, level, under] =
                        std::array::from_fn(|i| framed[(y + i) * wide..][..wide].array_windows::<3>());
                    for (((sum, over), level), under) in row.iter_mut().zip(over).zip(level).zip(under) {
                        for (by, x) in weights.iter().zip([over, level, under]) {
                            *sum = *sum + by[0] * x[0] + by[1] * x[1] + by[2] * x[2];
                        }
                    }
                }
            }
            for v in plane {
                *v = v.max(0.0);
            }
        }
    }

    /// As filters `long` looks long over rows of `n` looks, nothing under 0.
    fn along(&self, input: &[f32], n: usize, long: usize, out: &mut Vec<f32>) {
        let (ins, outs) = (input.len() / n, self.bias.len());
        out.clear();
        out.resize(outs * n, 0.0);
        for (o, row) in out.chunks_exact_mut(n).enumerate() {
            row.fill(self.bias[o]);
            for (i, from) in input.chunks_exact(n).enumerate() {
                for k in 0..long {
                    let weight = self.weights[(o * ins + i) * long + k];
                    // (Look t takes from look t + k - long / 2.)
                    let (t0, t1) = ((long / 2).saturating_sub(k), (n + long / 2 - k).min(n));
                    let at = k - (long / 2).min(k);
                    for (to, of) in row[t0..t1].iter_mut().zip(&from[at..]) {
                        *to += weight * of;
                    }
                }
            }
            for v in row.iter_mut() {
                *v = v.max(0.0);
            }
        }
    }
}

/// The most of each `by.0` by `by.1` patch of planes `h` by `w`.
fn pool(input: &[f32], h: usize, w: usize, by: (usize, usize), out: &mut Vec<f32>) {
    out.clear();
    for plane in input.chunks_exact(h * w) {
        for y in 0..h / by.0 {
            for x in 0..w / by.1 {
                let mut most = f32::MIN;
                for dy in 0..by.0 {
                    for dx in 0..by.1 {
                        most = most.max(plane[(y * by.0 + dy) * w + x * by.1 + dx]);
                    }
                }
                out.push(most);
            }
        }
    }
}

fn squash(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

/// The net's weights, as `teach/mind.py` writes them.
pub struct Net {
    /// The filters over a chunk's spectrum, and what sums them up.
    spec: [Layer; 4],
    spec_out: Layer,
    /// The filters over the rest of a chunk, and what sums them up.
    rest: Layer,
    rest_out: Layer,
    /// What sums up the rhythm, and what makes one thing of all three.
    rhythm: Layer,
    chunk: Layer,
    /// What that is weighed against: itself, lately and for longer (and
    /// the song's fingerprint against the same).
    against: Layer,
    /// The memory: what is weighed of the chunk, and of the memory itself,
    /// for each of its three gates.
    seen: Layer,
    kept: Layer,
    answer: Layer,
}

const MAGIC: &[u8; 8] = b"bcmind02";

fn word(at: &mut &[u8]) -> Option<usize> {
    let (word, rest) = at.split_first_chunk::<4>()?;
    *at = rest;
    Some(u32::from_le_bytes(*word) as usize)
}

impl Net {
    /// The net as it was taught (`mind.bin`, written by `teach/teach_mind.py`).
    pub fn taught() -> Self {
        // (A test may name another to try.)
        #[cfg(test)]
        if let Some(net) = std::env::var_os("BUTTERCANDY_MIND_FILE").and_then(|path| std::fs::read(path).ok()) {
            return Self::read(&net).expect("BUTTERCANDY_MIND_FILE names no net");
        }
        Self::read(include_bytes!("mind.bin")).expect("mind.bin is no net")
    }

    /// From bytes: the magic, how many rows of numbers, then each row's
    /// shape and its numbers. `None` if they are not this net's.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut at = bytes.strip_prefix(MAGIC)?;
        if word(&mut at)? != 26 {
            return None;
        }
        let mut row = |shape: &[usize]| -> Option<Vec<f32>> {
            if word(&mut at)? != shape.len() {
                return None;
            }
            for &d in shape {
                if word(&mut at)? != d {
                    return None;
                }
            }
            let (numbers, rest) = at.split_at_checked(4 * shape.iter().product::<usize>())?;
            at = rest;
            Some(
                numbers
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|w| f32::from_le_bytes(*w))
                    .collect(),
            )
        };
        let mut layer = |shape: &[usize]| -> Option<Layer> {
            Some(Layer {
                weights: row(shape)?,
                bias: row(&shape[..1])?,
            })
        };
        let c = CHANNELS;
        let net = Self {
            spec: [
                layer(&[c[1], c[0], 3, 3])?,
                layer(&[c[2], c[1], 3, 3])?,
                layer(&[c[3], c[2], 3, 3])?,
                layer(&[c[4], c[3], 3, 3])?,
            ],
            spec_out: layer(&[WIDE, c[4] * (BANDS / 8)])?,
            rest: layer(&[REST_OUT, REST, REST_LONG])?,
            rest_out: layer(&[REST_OUT, 2 * REST_OUT])?,
            rhythm: layer(&[RHYTHM_OUT, LAGS])?,
            chunk: layer(&[WIDE, WIDE + REST_OUT + 3 + RHYTHM_OUT])?,
            against: layer(&[WIDE, 3 * WIDE + 3 * PRINT + 3])?,
            seen: layer(&[3 * MEMORY, WIDE])?,
            kept: layer(&[3 * MEMORY, MEMORY])?,
            answer: layer(&[ANSWERS, MEMORY])?,
        };
        // (PyTorch writes the memory's four rows as weights, bias, weights,
        // bias: as two layers do.)
        at.is_empty().then_some(net)
    }
}

/// The fingerprint net as it was taught (`same.bin`, written by
/// `teach/teach_same.py`): what it makes of the last three seconds of a
/// song is like what it makes of the rest of it, and unlike what it makes
/// of another. The mind was taught with it beside it.
fn fingerprint() -> Follower {
    // (A test may name another to try, with the mind taught beside it.)
    #[cfg(test)]
    if let Some(net) = std::env::var_os("BUTTERCANDY_SAME_FILE").and_then(|path| std::fs::read(path).ok()) {
        return Follower::read(&net).expect("BUTTERCANDY_SAME_FILE names no net");
    }
    static NET: LazyLock<Arc<net::Net>> =
        LazyLock::new(|| net::Net::read(include_bytes!("same.bin")).expect("same.bin is no net"));
    Follower::of(&NET)
}

/// The net with what it remembers, shown the music look by look.
pub struct Mind {
    net: Net,
    /// The last `CHUNK` looks (a ring), and how many have been seen.
    looks: Vec<Look>,
    seen: usize,
    /// The new sound of each of the last `SPAN` looks (a ring; nothing,
    /// before the first).
    new: Vec<f32>,
    /// What has been made of the music lately, and for longer.
    lately: Vec<f32>,
    longer: Vec<f32>,
    /// The fingerprint net, what it made of each of the last `CHUNK`
    /// looks (a ring, each brought to a length of one), and what the
    /// fingerprint has been lately and for longer.
    same: Follower,
    prints: Vec<[f32; PRINT]>,
    late: Vec<f32>,
    long: Vec<f32>,
    /// How like the fingerprint of the last half minute that of the last
    /// second is (1: the same).
    alike: f32,
    /// The usual level of the music, and the level of the chunk before
    /// this one (bels of power).
    usual: Option<f32>,
    before: Option<f32>,
    memory: Vec<f32>,
    /// The answers after the last chunk, each 0..1.
    pub answers: [f32; ANSWERS],
    /// Whether another song may be told, how long ago one was, and for
    /// how many chunks running the mind has been sure of one.
    armed: bool,
    told: f32,
    sure_for: u32,
    /// (Rows of numbers to work in.)
    work: [Vec<f32>; 8],
    /// (For a test that tells of songs itself, where it knows they begin:
    /// the mind then tells of none. And how many times it has thought, for
    /// a test to see when it has.)
    #[cfg(test)]
    pub deaf: bool,
    #[cfg(test)]
    pub thoughts: usize,
    /// (For a test: the looks it was shown, where asked for, and how many
    /// times it has begun again.)
    #[cfg(test)]
    pub shown: Option<Vec<Look>>,
    #[cfg(test)]
    pub begun_again: usize,
}

impl Mind {
    pub fn new() -> Self {
        Self::with(Net::taught())
    }

    pub fn with(net: Net) -> Self {
        Self {
            net,
            looks: vec![[0.0; WIDTH]; CHUNK],
            seen: 0,
            new: vec![0.0; SPAN],
            lately: Vec::new(),
            longer: Vec::new(),
            same: fingerprint(),
            prints: vec![[0.0; PRINT]; CHUNK],
            late: Vec::new(),
            long: Vec::new(),
            alike: 0.0,
            usual: None,
            before: None,
            memory: vec![0.0; MEMORY],
            answers: [0.0; ANSWERS],
            armed: true,
            told: f32::MAX,
            sure_for: 0,
            work: Default::default(),
            #[cfg(test)]
            deaf: false,
            #[cfg(test)]
            thoughts: 0,
            #[cfg(test)]
            shown: None,
            #[cfg(test)]
            begun_again: 0,
        }
    }

    /// Begin again from nothing, as when the app is started: what has
    /// been heard is forgotten, and the next look shown is the first.
    pub fn begin_again(&mut self) {
        self.looks.fill([0.0; WIDTH]);
        self.new.fill(0.0);
        self.seen = 0;
        self.lately.clear();
        self.longer.clear();
        self.same.begin_again();
        self.prints.fill([0.0; PRINT]);
        self.late.clear();
        self.long.clear();
        self.alike = 0.0;
        (self.usual, self.before) = (None, None);
        self.memory.fill(0.0);
        self.answers = [0.0; ANSWERS];
        (self.armed, self.told, self.sure_for) = (true, f32::MAX, 0);
        #[cfg(test)]
        {
            self.begun_again += 1;
        }
    }

    /// A song has been told of by other means (the grid's: the first
    /// sound after a silence, a new tempo with a new sound). The mind
    /// does not tell of the same one again: not until it has been unsure
    /// of a new song and become sure again.
    pub fn told_already(&mut self) {
        (self.armed, self.told, self.sure_for) = (false, 0.0, 0);
    }

    /// For a test that says when another song begins: a mind that is as
    /// good as certain that one has, or that none has, whatever it hears.
    #[cfg(test)]
    pub fn certain(&mut self, another: bool) {
        self.net.answer.bias[answer::ANOTHER] = if another { 1e3 } else { -1e3 };
    }

    /// Whether it has been unsure of a new song since it last told of one
    /// (or was told of one, `told_already`): half as sure as it must be to
    /// tell of one, or less.
    pub fn unsure_since(&self) -> bool {
        self.armed
    }

    /// Take in a look. Twice a second the answers are made anew, and then
    /// this is whether another song has begun: the mind is sure of one,
    /// and has not said so of this one already. (It says so once.)
    pub fn see(&mut self, look: &Look) -> bool {
        #[cfg(test)]
        if let Some(shown) = &mut self.shown {
            shown.push(*look);
        }
        self.looks[self.seen % CHUNK] = *look;
        let made = self.same.hear(look);
        let length = made.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
        for (to, x) in self.prints[self.seen % CHUNK].iter_mut().zip(made) {
            *to = x / length;
        }
        // (All five bands' new sound together, and its root, so that the
        // loudest hits are not all there is to the rhythm.)
        self.new[self.seen % SPAN] = look[FLUX..HITS].iter().sum::<f32>().max(0.0).sqrt();
        self.seen += 1;
        if self.seen < CHUNK || !(self.seen - CHUNK).is_multiple_of(EVERY) {
            return false;
        }
        self.think();
        self.told += EVERY as f32 / A_SECOND as f32;
        // (A test may ask for another bar, to find where it is best set.)
        #[cfg(test)]
        let needed = std::env::var("BUTTERCANDY_SURE")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(SURE);
        #[cfg(not(test))]
        let needed = SURE;
        #[cfg(test)]
        let hold = std::env::var("BUTTERCANDY_HOLD")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(HOLD);
        #[cfg(not(test))]
        let hold = HOLD;
        // (Not while nothing sounds: a song that ends is not the next
        // one beginning, however likely one is to follow.)
        let sure = self.answers[answer::ANOTHER];
        let sounds = look[..BANDS].iter().sum::<f32>() > SILENT;
        self.sure_for = if sure >= needed && sounds { self.sure_for + 1 } else { 0 };
        #[cfg(test)]
        if self.deaf {
            return false;
        }
        if self.armed && self.sure_for >= hold && self.told >= APART {
            (self.armed, self.told) = (false, 0.0);
            return true;
        }
        if sure < 0.5 * needed {
            self.armed = true;
        }
        false
    }

    /// How like the song so far the music is just now, 0..1: the
    /// fingerprint of the last second against that of the last half
    /// minute.
    pub fn alike(&self) -> f32 {
        self.alike.clamp(0.0, 1.0)
    }

    /// How sure it is that the song ends within ten seconds, 0..1.
    pub fn ending(&self) -> f32 {
        self.answers[answer::ENDS_IN_10]
    }

    /// How far through the song the music is, 0..1.
    pub fn through(&self) -> f32 {
        self.answers[answer::THROUGH]
    }

    /// How sure it is that within a few seconds the music lifts (grows
    /// far louder, or its kick comes back), falls away, and goes over to
    /// another part: each 0..1.
    pub fn next(&self) -> [f32; 3] {
        [
            self.answers[answer::LIFTS],
            self.answers[answer::FALLS],
            self.answers[answer::GOES_OVER],
        ]
    }

    /// How sure it is that each of `WHO` is playing, 0..1.
    pub fn playing(&self) -> [f32; WHO.len()] {
        std::array::from_fn(|k| self.answers[answer::PLAYING + k])
    }

    /// Make the answers anew from the last `CHUNK` looks.
    fn think(&mut self) {
        #[cfg(test)]
        {
            self.thoughts += 1;
        }
        let [spec, rest, a, b, gates, kept, new, framed] = &mut self.work;
        // The chunk as the net is shown it: oldest look first.
        let looks = (0..CHUNK).map(|i| &self.looks[(self.seen + i) % CHUNK]);
        let power = looks.clone().map(|l| l[..BANDS].iter().sum::<f32>()).sum::<f32>() / CHUNK as f32;
        let level = (power + 1e-10).log10();
        let floor = 10f32.powf(level - DEPTH);
        let at = |x: f32| (((x + floor).log10() - level).clamp(-DEPTH, 1.5) + 2.5) / 1.5;
        spec.clear();
        rest.clear();
        rest.resize(REST * CHUNK, 0.0);
        for (t, look) in looks.enumerate() {
            spec.extend(look[..BANDS].iter().map(|&p| at(p)));
            for (c, &x) in look[CLASSES..HITS].iter().enumerate() {
                rest[c * CHUNK + t] = at(x * x);
            }
        }
        // How loud it is: beside the usual, beside the chunk before, at all.
        if level > SOUND {
            self.usual = Some(match self.usual {
                None => level,
                Some(usual) => usual + if level > usual { UP } else { DOWN } * (level - usual),
            });
        }
        let loud = [
            (level - self.usual.unwrap_or(level)).clamp(-6.0, 2.0) / 2.0,
            (level - self.before.unwrap_or(level)).clamp(-3.0, 3.0),
            (level > SOUND) as u8 as f32,
        ];
        self.before = Some(level);

        // The spectrum, through its filters: 20 looks by 64 bands, down to
        // 5 by 8, and across the looks what is left is averaged.
        let net = &self.net;
        let (mut h, mut w) = (CHUNK, BANDS);
        net.spec[0].filter(spec, h, w, framed, a);
        for (layer, by) in net.spec[1..].iter().zip([(1, 2), (2, 2), (2, 2)]) {
            pool(a, h, w, by, b);
            (h, w) = (h / by.0, w / by.1);
            layer.filter(b, h, w, framed, a);
        }
        b.clear();
        for plane in a.chunks_exact(h * w) {
            for x in 0..w {
                b.push((0..h).map(|y| plane[y * w + x]).sum::<f32>() / h as f32);
            }
        }
        net.spec_out.weigh(b, spec, true);
        // The rest: its filters' outputs averaged across the looks, and
        // the most of each.
        net.rest.along(rest, CHUNK, REST_LONG, a);
        b.clear();
        let rows = a.as_chunks::<CHUNK>().0;
        b.extend(rows.iter().map(|row| row.iter().sum::<f32>() / CHUNK as f32));
        b.extend(rows.iter().map(|row| row.iter().cloned().fold(f32::MIN, f32::max)));
        net.rest_out.weigh(b, rest, true);
        spec.extend_from_slice(rest);
        spec.extend(loud);
        // The rhythm: the new sound of the last `SPAN` looks, about its
        // own average, against itself each delay later.
        new.clear();
        new.extend((0..SPAN).map(|i| self.new[(self.seen + i) % SPAN]));
        let mean = new.iter().sum::<f32>() / SPAN as f32;
        for x in new.iter_mut() {
            *x -= mean;
        }
        let all = new.iter().map(|x| x * x).sum::<f32>() + 1e-9;
        b.clear();
        b.extend((LAG..LAG + LAGS).map(|lag| new[lag..].iter().zip(new.iter()).map(|(x, y)| x * y).sum::<f32>() / all));
        net.rhythm.weigh(b, rest, true);
        spec.extend_from_slice(rest);
        // (Kept within -1..1: it is averaged over half a minute, and what
        // is averaged must not be able to run away.)
        net.chunk.weigh(spec, a, false);
        for x in a.iter_mut() {
            *x = x.tanh();
        }

        // What was made of the chunk, against what has been made of the
        // music lately and for longer (of which it is now a part).
        if self.lately.is_empty() {
            self.lately.clone_from(a);
            self.longer.clone_from(a);
        }
        for ((lately, longer), x) in self.lately.iter_mut().zip(&mut self.longer).zip(a.iter()) {
            *lately += LATELY * (x - *lately);
            *longer += LONGER * (x - *longer);
        }
        b.clear();
        b.extend_from_slice(a);
        b.extend(a.iter().zip(&self.longer).map(|(x, longer)| x - longer));
        b.extend(
            self.lately
                .iter()
                .zip(&self.longer)
                .map(|(lately, longer)| lately - longer),
        );
        // And the same of the song's fingerprint over the chunk: itself,
        // against what it has been lately and for longer, and how alike
        // each two of the three are.
        let mut print = [0.0f32; PRINT];
        for made in &self.prints {
            for (sum, x) in print.iter_mut().zip(made) {
                *sum += x / CHUNK as f32;
            }
        }
        if self.late.is_empty() {
            self.late.extend_from_slice(&print);
            self.long.extend_from_slice(&print);
        }
        for ((late, long), x) in self.late.iter_mut().zip(&mut self.long).zip(&print) {
            *late += LATELY * (x - *late);
            *long += LONGER * (x - *long);
        }
        let alike = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
        b.extend_from_slice(&print);
        b.extend(print.iter().zip(&self.long).map(|(x, long)| x - long));
        b.extend(self.late.iter().zip(&self.long).map(|(late, long)| late - long));
        b.extend([
            alike(&print, &self.long),
            alike(&print, &self.late),
            alike(&self.late, &self.long),
        ]);
        self.alike =
            alike(&print, &self.long) / (alike(&print, &print) * alike(&self.long, &self.long)).sqrt().max(1e-6);
        net.against.weigh(b, a, true);

        // The memory: how much of it to make anew, how much to keep, and
        // what the new is.
        net.seen.weigh(a, gates, false);
        net.kept.weigh(&self.memory, kept, false);
        for (m, held) in self.memory.iter_mut().enumerate() {
            let anew = squash(gates[m] + kept[m]);
            let keep = squash(gates[MEMORY + m] + kept[MEMORY + m]);
            let new = (gates[2 * MEMORY + m] + anew * kept[2 * MEMORY + m]).tanh();
            *held = (1.0 - keep) * new + keep * *held;
        }
        net.answer.weigh(&self.memory, a, false);
        for (answer, x) in self.answers.iter_mut().zip(a.iter()) {
            *answer = squash(*x);
        }
    }
}

impl Default for Mind {
    fn default() -> Self {
        Self::new()
    }
}

impl super::analysis::Analysis {
    /// Whether the mind's word that another song has begun is told to the
    /// grid just now (where the mind is asked where songs begin at all).
    /// Asked at each look while such a word waits. One held back here is
    /// not lost: it is told once this allows it, as having begun that much
    /// longer ago (`Grid::another_song`), unless the mind has been unsure of
    /// it by then, or the grid has told of a song by itself.
    pub(super) fn tell_allowed(&self) -> bool {
        // (A test may hold every one back.)
        #[cfg(test)]
        let held = self.tells_held;
        #[cfg(not(test))]
        let held = false;
        !held
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The answers are read by name, each where the mind was taught to give
    /// it: as `teach/mind.py` lists them, by a mind of the make that list
    /// was taught for. (A mind taught more answers, or in another order,
    /// must name them anew here, so that nothing that reads one, such as
    /// how soon the song ends, silently reads another.)
    #[test]
    fn the_answers_are_read_by_name() {
        assert_eq!(
            (MAGIC, ANSWERS),
            (b"bcmind02", 15),
            "a mind of another make: name its answers anew (mind::answer)"
        );
        let taught = include_str!("../../teach/mind.py");
        let listed = |n: usize| {
            let line = taught
                .lines()
                .find(|l| l.trim_start().starts_with(&format!("{n}  ")))
                .unwrap_or("");
            line.to_string()
        };
        for (n, words) in [
            (answer::ANOTHER, "another song"),
            (answer::ENDS_IN_5, "within 5 seconds"),
            (answer::ENDS_IN_10, "within 10 seconds"),
            (answer::ENDS_IN_20, "within 20 seconds"),
            (answer::THROUGH, "how far through"),
            (answer::LIFTS, "lifts"),
            (answer::FALLS, "falls away"),
            (answer::GOES_OVER, "another part"),
            (answer::PLAYING, "drums"),
        ] {
            assert!(
                listed(n).contains(words),
                "answer {n} is not \"{words}\" in teach/mind.py"
            );
        }
        assert_eq!(answer::PLAYING + WHO.len(), ANSWERS);
        // Each reader reads its own.
        let mut mind = Mind::new();
        let at = |n: usize| n as f32 / 100.0;
        for (n, answer) in mind.answers.iter_mut().enumerate() {
            *answer = at(n);
        }
        assert_eq!(mind.ending(), at(answer::ENDS_IN_10));
        assert_eq!(mind.through(), at(answer::THROUGH));
        assert_eq!(mind.next(), [answer::LIFTS, answer::FALLS, answer::GOES_OVER].map(at));
        assert_eq!(mind.playing(), std::array::from_fn(|k| at(answer::PLAYING + k)));
    }

    #[test]
    fn a_filter_sums_what_is_around_each_place() {
        // One filter of all ones over a 2 by 3 plane of ones: each place
        // counts itself and its neighbors (nothing beyond the edges).
        let layer = Layer {
            weights: vec![1.0; 9],
            bias: vec![0.5],
        };
        let (mut framed, mut out) = (Vec::new(), Vec::new());
        layer.filter(&[1.0; 6], 2, 3, &mut framed, &mut out);
        assert_eq!(out, [4.5, 6.5, 4.5, 4.5, 6.5, 4.5]);
        // A filter that takes only what is to the upper left.
        let mut weights = vec![0.0; 9];
        weights[0] = 1.0;
        let layer = Layer {
            weights,
            bias: vec![0.0],
        };
        layer.filter(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], 2, 3, &mut framed, &mut out);
        assert_eq!(out, [0.0, 0.0, 0.0, 0.0, 1.0, 2.0]);
        // Two planes in, two filters out; and nothing under 0.
        let layer = Layer {
            weights: [[0.0; 9], [1.0; 9], [-1.0; 9], [0.0; 9]].concat(),
            bias: vec![0.0, 0.0],
        };
        layer.filter(&[1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0], 2, 2, &mut framed, &mut out);
        assert_eq!(out, [8.0, 8.0, 8.0, 8.0, 0.0, 0.0, 0.0, 0.0]);
    }

    /// A row at a time comes to what place by place comes to, to the last
    /// bit: the same numbers are added up in the same order.
    #[test]
    fn a_filter_adds_up_as_place_by_place_would() {
        let mut seed = 1u32;
        let mut some = |n: usize| -> Vec<f32> {
            let mut next = || {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                seed as f32 / u32::MAX as f32 - 0.5
            };
            (0..n).map(|_| next()).collect()
        };
        let (ins, outs, h, w) = (3, 4, 5, 8);
        let layer = Layer {
            weights: some(outs * ins * 9),
            bias: some(outs),
        };
        let input = some(ins * h * w);
        let (mut framed, mut out) = (Vec::new(), Vec::new());
        layer.filter(&input, h, w, &mut framed, &mut out);
        let mut slowly = Vec::new();
        for o in 0..outs {
            for (y, x) in (0..h).flat_map(|y| (0..w).map(move |x| (y, x))) {
                let mut sum = layer.bias[o];
                for (i, k) in (0..ins).flat_map(|i| (0..9).map(move |k| (i, k))) {
                    let (y, x) = (y + k / 3, x + k % 3);
                    if (1..=h).contains(&y) && (1..=w).contains(&x) {
                        sum += layer.weights[(o * ins + i) * 9 + k] * input[(i * h + y - 1) * w + x - 1];
                    }
                }
                slowly.push(sum.max(0.0));
            }
        }
        assert_eq!(out, slowly);
    }

    #[test]
    fn a_filter_along_the_looks_takes_from_either_side() {
        // Five looks long, over a row of six: each takes two from either
        // side of it.
        let layer = Layer {
            weights: vec![1.0, 10.0, 100.0, 1000.0, 10000.0],
            bias: vec![0.0],
        };
        let mut out = Vec::new();
        layer.along(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], 6, 5, &mut out);
        assert_eq!(out, [32100.0, 43210.0, 54321.0, 65432.0, 6543.0, 654.0]);
    }

    #[test]
    fn pooling_keeps_the_most_of_each_patch() {
        let mut out = Vec::new();
        pool(&[1.0, 5.0, 2.0, 0.0, 3.0, 4.0, 9.0, 1.0], 2, 4, (2, 2), &mut out);
        assert_eq!(out, [5.0, 9.0]);
        pool(&[1.0, 5.0, 2.0, 0.0, 3.0, 4.0, 9.0, 1.0], 2, 4, (1, 2), &mut out);
        assert_eq!(out, [5.0, 2.0, 4.0, 9.0]);
    }

    /// How long the mind takes over a chunk (it is given one twice a
    /// second): printed, not checked.
    /// A mind that begins again answers as one that has heard nothing.
    #[test]
    fn begun_again_it_is_as_new() {
        let looks: Vec<Look> = (0..3 * CHUNK)
            .map(|t| std::array::from_fn(|i| 0.01 * (1.0 + ((t * 7 + i * 3) % 11) as f32)))
            .collect();
        let hear = |mind: &mut Mind| -> Vec<[f32; ANSWERS]> {
            looks
                .iter()
                .map(|look| {
                    mind.see(look);
                    mind.answers
                })
                .collect()
        };
        let mut mind = Mind::new();
        let first = hear(&mut mind);
        // (Something else in between, so that there is something to forget.)
        for _ in 0..2 * CHUNK {
            mind.see(&[0.3; WIDTH]);
        }
        mind.begin_again();
        assert_eq!(hear(&mut mind), first);
    }

    #[test]
    #[ignore = "a measurement, not a check"]
    fn how_long_a_thought_takes() {
        let mut mind = Mind::new();
        let look: Look = std::array::from_fn(|i| 0.01 + 0.001 * (i % 7) as f32);
        for _ in 0..CHUNK {
            mind.see(&look);
        }
        let began = std::time::Instant::now();
        for _ in 0..200 * EVERY {
            mind.see(&look);
        }
        let each = began.elapsed().as_secs_f64() / 200.0;
        println!(
            "{:.2} ms a chunk, {:.2}% of one core at two chunks a second",
            each * 1e3,
            each * 2.0 * 100.0
        );
    }

    /// The net and the scripts that teach it are two tellings of one
    /// thing. `mind.check` is some looks of a made-up song and what the
    /// scripts' net answered after each chunk of them (written by
    /// `teach/check_mind.py`, whenever `mind.bin` is): the net here must
    /// answer the same.
    #[test]
    fn the_mind_answers_as_it_was_taught() {
        let bytes = include_bytes!("mind.check");
        let mut at = bytes.strip_prefix(b"bcmindck").expect("mind.check");
        let (looks, chunks) = (word(&mut at).unwrap(), word(&mut at).unwrap());
        let numbers: Vec<f32> = at.as_chunks::<4>().0.iter().map(|w| f32::from_le_bytes(*w)).collect();
        assert_eq!(numbers.len(), looks * WIDTH + chunks * ANSWERS);
        let (shown, wanted) = numbers.split_at(looks * WIDTH);
        let mut mind = Mind::with(Net::read(include_bytes!("mind.bin")).expect("mind.bin"));
        let mut answered = 0;
        for look in shown.as_chunks::<WIDTH>().0 {
            mind.see(look);
            if mind.seen >= CHUNK && (mind.seen - CHUNK).is_multiple_of(EVERY) {
                let want = &wanted[answered * ANSWERS..][..ANSWERS];
                for (a, (got, want)) in mind.answers.iter().zip(want).enumerate() {
                    assert!(
                        (got - want).abs() < 2e-3,
                        "chunk {answered}, answer {a}: {got} here, {want} as taught"
                    );
                }
                answered += 1;
            }
        }
        assert_eq!(answered, chunks);
    }
}
