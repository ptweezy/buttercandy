//! A net that follows the looks: for every look of the music as it plays,
//! a few answers about it, from that look and the dozen seconds before it.
//!
//! It is a stack of filters along time, each seeing only what has sounded
//! and each reaching twice as far back as the one before, so that the last
//! sees twelve seconds and three quarters. Here it is run one look at a
//! time: every filter keeps as much of what it was shown as it reaches
//! back over, and a look costs each filter three small sums, however far
//! back it reaches.
//!
//! A net may instead hear as far after each look as before it, to be run
//! over music heard ahead of its playing: each filter is centered on its
//! middle look rather than its newest. It is run the same way, one look at
//! a time, and its answers come as many looks late as it hears ahead.
//!
//! Several of the analyzer's nets are of this one make, each with its own
//! weights and its own answers: the fingerprint (run by mind.rs), the
//! pulse, the harmony and the form (run by analysis.rs), who is heard
//! (who.rs), and the parts of a song heard whole (parts.rs).
//! They are taught by the scripts in `teach/` (`net.py` is this file's
//! twin: what is changed here must be changed there), and each is held
//! against what the scripts' net answered whenever its weights are
//! written (`held`, below).

use std::sync::Arc;

use super::looks::{A_SECOND, BANDS, CLASSES, EARLY, HITS, Look, NOTES, SEMIS, WIDTH};

const MAGIC: &[u8] = b"bcnet001";
/// The same net written small: every row of weights as one scale for each
/// of its outputs, then its numbers in eight bits each, to be multiplied
/// by their scale. (Measured, it answers as well as the net written
/// whole, at a quarter the size.)
const SMALL: &[u8] = b"bcnet002";
/// A net that hears what comes after a look as well as what came before
/// it, written whole and small: each filter is centered on its middle
/// look and passes that one on, and so its answers come late (`delay`).
const CENTERED: &[u8] = b"bcnet003";
const CENTERED_SMALL: &[u8] = b"bcnet004";

/// What the net is shown of a look: the bands, the notes and the new
/// sound, each against how loud the music is just now, and two numbers of
/// how loud that is. (Not the hits or the measures: see mind.rs.) A net
/// may be shown more: the single notes, and the new sound of the look's
/// first half. Which it is shown is told by how many numbers its first
/// filter takes.
pub const SHOWN: usize = HITS + 2;
const HALVES: usize = WIDTH - EARLY;
const MOST: usize = SHOWN + NOTES + HALVES;
/// How far below the level of the moment sound still counts (log10 of
/// power), and how little power counts as silence.
const DEPTH: f32 = 5.0;
const SILENT: f32 = 1e-8;
/// How long the level of the moment and the usual level take to follow
/// the music, in seconds.
const NOW: f64 = 0.5;
const USUAL: f64 = 8.0;

/// What each input adds to every output.
enum Weights {
    /// A row for each input, with what it adds to each output.
    Whole(Vec<f32>),
    /// The eight-bit numbers of a net written small, and each output's scale:
    /// a row for each input with what it adds to the first `SIDE` outputs,
    /// then such rows for the next `SIDE`, and nothing past the last output.
    /// (The nets are too large for most processors' caches, and this is a
    /// quarter as much to fetch. But making the numbers whole costs more than
    /// that saves on a processor without AVX2: for one of those they are made
    /// so as the net is read.)
    Small(Vec<i8>, Vec<f32>),
}

/// How many sums a processor with AVX2 keeps in its registers while it adds
/// all the inputs to them, one after the other.
const SIDE: usize = 32;

/// Whether the processor has AVX2, and so works on eight numbers at once.
fn avx2() -> bool {
    #[cfg(target_arch = "x86_64")]
    return std::arch::is_x86_feature_detected!("avx2");
    #[cfg(not(target_arch = "x86_64"))]
    false
}

impl Weights {
    /// Add to the `sums` (a whole number of `SIDE`s of them) what the inputs
    /// give them, `ins` in all: those of each of the `looks`, one look after
    /// the other. (`some` is room to work in.)
    #[inline(always)]
    fn add<'a>(
        &self,
        ins: usize,
        looks: impl Iterator<Item = &'a [f32]>,
        some: &mut Vec<(u32, f32)>,
        sums: &mut [f32],
    ) {
        match self {
            Self::Whole(rows) => {
                let outs = rows.len() / ins;
                for (j, look) in looks.enumerate() {
                    add_rows(&rows[j * look.len() * outs..], look, &mut sums[..outs]);
                }
            }
            Self::Small(rows, scales) => {
                some.clear();
                for (j, look) in looks.enumerate() {
                    sift(j * look.len(), look, some);
                }
                let (rows, scales) = (rows.as_chunks::<SIDE>().0, scales.as_chunks::<SIDE>().0);
                let sums = sums.as_chunks_mut::<SIDE>().0;
                for ((sums, rows), scales) in sums.iter_mut().zip(rows.chunks_exact(ins)).zip(scales) {
                    // (In a list of its own. Were it `sums` itself, every sum
                    // would go to memory and back for every input.)
                    let mut sum = *sums;
                    for &(input, x) in some.iter() {
                        let row = &rows[input as usize];
                        for o in 0..SIDE {
                            sum[o] += x * (row[o] as f32 * scales[o]);
                        }
                    }
                    *sums = sum;
                }
            }
        }
    }
}

/// Add to the `sums` what each of the `inputs` gives them by its row of
/// weights. (Never made part of another function: in one of its own the
/// compiler knows the lists to be apart, and the loop is the shorter for it.)
#[inline(never)]
fn add_rows(rows: &[f32], inputs: &[f32], sums: &mut [f32]) {
    for (&x, row) in inputs.iter().zip(rows.chunks_exact(sums.len())) {
        // (Much of what a filter is shown is nothing at all.)
        if x != 0.0 {
            for (sum, w) in sums.iter_mut().zip(row) {
                *sum += x * w;
            }
        }
    }
}

/// Add to `some` those of the `inputs` that are something at all, numbered
/// from `first` on. (For small weights, which go through the inputs once for
/// every `SIDE` outputs. Which of them are nothing is no pattern that a
/// processor could guess: so each is put there, and only counted where it is
/// something.)
#[inline(always)]
fn sift(first: usize, inputs: &[f32], some: &mut Vec<(u32, f32)>) {
    let mut count = some.len();
    some.resize(count + inputs.len(), (0, 0.0));
    for (input, &x) in (first as u32..).zip(inputs) {
        some[count] = (input, x);
        count += (x != 0.0) as usize;
    }
    some.truncate(count);
}

/// `numbers`, written by output, then by input, then by look, in the rows
/// that `Weights` has, for so many outputs `abreast`. (An input at each look
/// is an input of its own.)
fn laid<T: Copy + Default>(numbers: &[T], abreast: usize, ins: usize, k: usize) -> Vec<T> {
    let each = ins * k;
    let mut rows = Vec::with_capacity(numbers.len().next_multiple_of(abreast * each));
    for outs in numbers.chunks(abreast * each) {
        for j in 0..k {
            for i in 0..ins {
                rows.extend(outs[i * k + j..].iter().step_by(each));
                rows.resize(rows.len().next_multiple_of(abreast), T::default());
            }
        }
    }
    rows
}

/// One filter along time: `k` looks, `apart` looks apart, the newest last.
struct Filter {
    /// (By look, the oldest first, then by input.)
    weights: Weights,
    bias: Vec<f32>,
    outs: usize,
    ins: usize,
    k: usize,
    apart: usize,
    /// How many looks before its newest it is centered on, and passes on:
    /// none, but in a net that hears both ways.
    back: usize,
}

/// What a filter was last shown, as far back as it reaches: a ring of
/// inputs, with the next to be written at `at`.
#[derive(Clone)]
struct Past {
    shown: Vec<f32>,
    at: usize,
}

impl Filter {
    /// How many looks it reaches back over, its newest included.
    fn reach(&self) -> usize {
        (self.k - 1) * self.apart + 1
    }

    /// What it makes of `input` and what it was shown before, to `out`:
    /// nothing under 0, and where it gives as many numbers as it is
    /// given, the input it is centered on passed on beside them.
    /// (`some` is room to work in.)
    #[inline(always)]
    fn hear(&self, past: &mut Past, input: &[f32], some: &mut Vec<(u32, f32)>, out: &mut Vec<f32>) {
        let (ins, reach) = (self.ins, self.reach());
        past.shown[past.at * ins..(past.at + 1) * ins].copy_from_slice(input);
        let passed = (past.at + reach - self.back) % reach;
        let looks = (0..self.k).map(|j| {
            let back = (self.k - 1 - j) * self.apart;
            let slot = (past.at + reach - back) % reach;
            &past.shown[slot * ins..(slot + 1) * ins]
        });
        out.clear();
        out.extend_from_slice(&self.bias);
        self.weights.add(self.k * ins, looks, some, out);
        out.truncate(self.outs);
        past.at = (past.at + 1) % reach;
        for v in out.iter_mut() {
            *v = v.max(0.0);
        }
        if ins == self.outs {
            for (v, x) in out.iter_mut().zip(&past.shown[passed * ins..(passed + 1) * ins]) {
                *v += x;
            }
        }
    }
}

/// A net as it was taught.
pub struct Net {
    filters: Vec<Filter>,
    /// The answers, of the numbers the last filter gives.
    weights: Weights,
    bias: Vec<f32>,
    /// Whether it is shown the single notes, and the looks' first halves.
    semis: bool,
    early: bool,
}

#[derive(Clone)]
pub struct Follower {
    /// (Shared by all who follow music with the same net.)
    net: Arc<Net>,
    /// What each of its filters was last shown.
    pasts: Vec<Past>,
    /// The power of the music just now and as it usually is (none before
    /// the first look).
    levels: Option<(f64, f64)>,
    /// What it was last shown, and how many times in a row before that.
    last: Vec<f32>,
    same: usize,
    /// What the filters hand each other, room for what of it is something
    /// at all (`sift`), and the answers at the last look.
    hand: [Vec<f32>; 2],
    some: Vec<(u32, f32)>,
    answers: Vec<f32>,
}

/// The next four bytes as a number.
fn word(at: &mut &[u8]) -> Option<usize> {
    let (word, rest) = at.split_first_chunk::<4>()?;
    *at = rest;
    Some(u32::from_le_bytes(*word) as usize)
}

/// The next row of numbers: its shape, and the numbers.
fn row(at: &mut &[u8]) -> Option<(Vec<usize>, Vec<f32>)> {
    let shape = shape(at)?;
    let count = count(&shape)?;
    Some((shape, floats(at, count)?))
}

/// The next row of weights: its shape, and the weights. (In a net written
/// `small`, a scale for each output and then numbers of eight bits.)
fn weights(at: &mut &[u8], small: bool) -> Option<(Vec<usize>, Weights)> {
    let shape = shape(at)?;
    let count = count(&shape)?;
    let (outs, ins, k) = (*shape.first()?, *shape.get(1)?, shape.get(2).copied().unwrap_or(1));
    if count == 0 || outs * ins * k != count {
        return None;
    }
    let weights = if small {
        let mut scales = floats(at, outs)?;
        let (bytes, rest) = at.split_at_checked(count)?;
        *at = rest;
        let numbers: Vec<i8> = bytes.iter().map(|&b| b as i8).collect();
        if avx2() {
            scales.resize(outs.next_multiple_of(SIDE), 0.0);
            Weights::Small(laid(&numbers, SIDE, ins, k), scales)
        } else {
            let mut whole = Vec::with_capacity(count);
            for row in laid(&numbers, outs, ins, k).chunks_exact(outs) {
                whole.extend(row.iter().zip(&scales).map(|(&w, scale)| w as f32 * scale));
            }
            Weights::Whole(whole)
        }
    } else {
        Weights::Whole(laid(&floats(at, count)?, outs, ins, k))
    };
    Some((shape, weights))
}

fn shape(at: &mut &[u8]) -> Option<Vec<usize>> {
    let dims = word(at)?;
    (0..dims).map(|_| word(at)).collect()
}

fn count(shape: &[usize]) -> Option<usize> {
    shape.iter().try_fold(1usize, |all, &n| all.checked_mul(n))
}

fn floats(at: &mut &[u8], count: usize) -> Option<Vec<f32>> {
    let (bytes, rest) = at.split_at_checked(count.checked_mul(4)?)?;
    *at = rest;
    Some(
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| f32::from_le_bytes(*w))
            .collect(),
    )
}

impl Net {
    /// From bytes as `teach/net.py` writes them: the magic, how many
    /// filters and how far apart each one's looks lie, how many rows of
    /// numbers, then each row's shape and its numbers (each filter's
    /// weights and its bias, then the answers').
    pub fn read(bytes: &[u8]) -> Option<Arc<Self>> {
        let (magic, mut at) = bytes.split_at_checked(MAGIC.len())?;
        let (small, centered) = [MAGIC, SMALL, CENTERED, CENTERED_SMALL]
            .iter()
            .position(|m| *m == magic)
            .map(|i| (i % 2 == 1, i >= 2))?;
        let count = word(&mut at)?;
        let apart: Vec<usize> = (0..count).map(|_| word(&mut at)).collect::<Option<_>>()?;
        if word(&mut at)? != 2 * count + 2 {
            return None;
        }
        let mut filters = Vec::new();
        let (mut wide, mut semis, mut early) = (0, false, false);
        for apart in apart {
            let (shape, weights) = weights(&mut at, small)?;
            let (_, mut bias) = row(&mut at)?;
            let shape: [usize; 3] = shape.try_into().ok()?;
            if filters.is_empty() {
                wide = shape[1];
                (semis, early) = match wide.checked_sub(SHOWN)? {
                    0 => (false, false),
                    NOTES => (true, false),
                    HALVES => (false, true),
                    more if more == NOTES + HALVES => (true, true),
                    _ => return None,
                };
            }
            if shape[1] != wide || bias.len() != shape[0] || shape[2] == 0 || apart == 0 {
                return None;
            }
            let [outs, ins, k] = shape;
            wide = outs;
            bias.resize(outs.next_multiple_of(SIDE), 0.0);
            let back = if centered { (k - 1) / 2 * apart } else { 0 };
            filters.push(Filter {
                weights,
                bias,
                outs,
                ins,
                k,
                apart,
                back,
            });
        }
        let (shape, weights) = weights(&mut at, small)?;
        let (_, bias) = row(&mut at)?;
        if shape != [bias.len(), wide] || !at.is_empty() {
            return None;
        }
        Some(Arc::new(Self {
            filters,
            weights,
            bias,
            semis,
            early,
        }))
    }
}

impl Follower {
    /// To follow music with `net`, having heard none of it yet.
    pub fn of(net: &Arc<Net>) -> Self {
        let pasts = net.filters.iter().map(|f| Past {
            shown: vec![0.0; f.reach() * f.ins],
            at: 0,
        });
        Self {
            pasts: pasts.collect(),
            some: Vec::new(),
            answers: vec![0.0; net.bias.len()],
            net: net.clone(),
            levels: None,
            last: Vec::new(),
            same: 0,
            hand: [Vec::new(), Vec::new()],
        }
    }

    /// The same with a net of these bytes.
    #[cfg(test)]
    pub fn read(bytes: &[u8]) -> Option<Self> {
        Net::read(bytes).as_ref().map(Self::of)
    }

    /// How many looks late its answers come: none, but in a net that hears
    /// both ways, whose answer at a look is of the look that many before.
    pub fn delay(&self) -> usize {
        self.net.filters.iter().map(|f| f.back).sum()
    }

    /// As if nothing had sounded yet.
    pub fn begin_again(&mut self) {
        self.levels = None;
        self.last.clear();
        for past in &mut self.pasts {
            past.shown.fill(0.0);
            past.at = 0;
        }
        self.answers.fill(0.0);
    }

    /// The look as the net is shown it, and how many numbers that is.
    fn shown(&mut self, look: &Look) -> ([f32; MOST], usize) {
        let power: f32 = look[..BANDS].iter().sum();
        let toward = |seconds: f64| 1.0 - (-1.0 / (seconds * A_SECOND as f64)).exp();
        let (now, usual) = match self.levels {
            None => (power as f64, power as f64),
            Some((now, usual)) => (
                now + toward(NOW) * (power as f64 - now),
                usual + toward(USUAL) * (power as f64 - usual),
            ),
        };
        self.levels = Some((now, usual));
        let (now, usual) = ((now as f32 + 1e-10).log10(), (usual as f32 + 1e-10).log10());
        let floor = 10f32.powf(now - DEPTH);
        let at = |x: f32| (((x + floor).log10() - now).clamp(-DEPTH, 1.5) + 2.5) / 1.5;
        let mut shown = [0.0; MOST];
        for (to, band) in shown.iter_mut().zip(&look[..BANDS]) {
            *to = at(*band);
        }
        for (to, v) in shown[CLASSES..].iter_mut().zip(&look[CLASSES..HITS]) {
            *to = at(v * v);
        }
        shown[HITS] = (now - usual).clamp(-3.0, 3.0) / 3.0;
        shown[HITS + 1] = (power > SILENT) as u32 as f32;
        let mut count = SHOWN;
        if self.net.semis {
            for (to, v) in shown[count..].iter_mut().zip(&look[SEMIS..EARLY]) {
                *to = at(v * v);
            }
            count += NOTES;
        }
        if self.net.early {
            for (to, v) in shown[count..].iter_mut().zip(&look[EARLY..]) {
                *to = at(v * v);
            }
            count += HALVES;
        }
        (shown, count)
    }

    /// Take in one look. What the net answers at it (before any
    /// squashing): good until the next look.
    pub fn hear(&mut self, look: &Look) -> &[f32] {
        #[cfg(target_arch = "x86_64")]
        if avx2() {
            // The same sums, eight at once rather than four.
            #[target_feature(enable = "avx2")]
            fn run(follower: &mut Follower, look: &Look) {
                follower.run(look);
            }
            // SAFETY: the processor has just been found to have AVX2.
            unsafe { run(self, look) };
            return &self.answers;
        }
        self.run(look);
        &self.answers
    }

    /// (Always inlined, as `Filter::hear`, `Weights::add` and `sift` are: only
    /// so are they made for AVX2 too, in `hear`. The tests can't tell.)
    #[inline(always)]
    fn run(&mut self, look: &Look) {
        let (shown, count) = self.shown(look);
        let shown = &shown[..count];
        // (Shown the same for longer than it reaches back, as it is from a
        // few minutes into a silence on, it can only say the same again.)
        self.same = if self.last == shown { self.same + 1 } else { 0 };
        if self.same > self.net.filters.iter().map(|f| f.reach() - 1).sum() {
            return;
        }
        self.last.clear();
        self.last.extend_from_slice(shown);
        let [a, b] = &mut self.hand;
        a.clear();
        a.extend_from_slice(shown);
        for (filter, past) in self.net.filters.iter().zip(&mut self.pasts) {
            filter.hear(past, a, &mut self.some, b);
            std::mem::swap(a, b);
        }
        b.clear();
        // (From -0.0, as `Iterator::sum` begins.)
        b.resize(self.answers.len().next_multiple_of(SIDE), -0.0);
        let last = std::iter::once(&a[..]);
        self.net.weights.add(a.len(), last, &mut self.some, b);
        for ((answer, sum), bias) in self.answers.iter_mut().zip(b).zip(&self.net.bias) {
            *answer = *sum + bias;
        }
    }
}

/// How far `net` is from what the scripts' net answered: the largest
/// difference in any answer, over the looks of a check file (some looks
/// of a song and the answers at each, written by `teach/net.py` whenever
/// the weights are). The two are one net, told twice.
#[cfg(test)]
pub fn held(net: &mut Follower, check: &[u8]) -> f32 {
    let mut at = check.strip_prefix(b"bcnetchk").expect("a check file");
    let (looks, outs) = (word(&mut at).unwrap(), word(&mut at).unwrap());
    let numbers: Vec<f32> = at.as_chunks::<4>().0.iter().map(|w| f32::from_le_bytes(*w)).collect();
    assert_eq!(numbers.len(), looks * (WIDTH + outs));
    assert_eq!(outs, net.answers.len());
    let (shown, answers) = numbers.split_at(looks * WIDTH);
    net.begin_again();
    let mut worst = 0.0f32;
    for (look, want) in shown.as_chunks::<WIDTH>().0.iter().zip(answers.chunks_exact(outs)) {
        for (got, want) in net.hear(look).iter().zip(want) {
            worst = worst.max((got - want).abs());
        }
    }
    worst
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A net of one filter, written as the scripts write one.
    fn written(k: usize, apart: usize, weights: &[f32], bias: &[f32], answer: &[f32]) -> Vec<u8> {
        let outs = bias.len();
        let mut bytes = MAGIC.to_vec();
        let words = |ws: &[usize]| ws.iter().flat_map(|w| (*w as u32).to_le_bytes()).collect::<Vec<u8>>();
        bytes.extend(words(&[1, apart, 4, 3, outs, SHOWN, k]));
        bytes.extend(weights.iter().flat_map(|w| w.to_le_bytes()));
        bytes.extend(words(&[1, outs]));
        bytes.extend(bias.iter().flat_map(|w| w.to_le_bytes()));
        bytes.extend(words(&[2, 1, outs]));
        bytes.extend(answer.iter().flat_map(|w| w.to_le_bytes()));
        bytes.extend(words(&[1, 1]));
        bytes.extend(0.5f32.to_le_bytes());
        bytes
    }

    #[test]
    fn a_filter_weighs_looks_as_far_apart_as_it_is_told() {
        // One output: the "is there sound" number of this look, twice that
        // of three looks ago and four times that of six looks ago.
        let mut weights = vec![0.0; SHOWN * 3];
        weights[(HITS + 1) * 3..(HITS + 2) * 3].copy_from_slice(&[4.0, 2.0, 1.0]);
        let bytes = written(3, 3, &weights, &[0.0], &[1.0]);
        let mut net = Follower::read(&bytes).expect("a net");
        let (sound, quiet): (Look, Look) = ([0.01; WIDTH], [0.0; WIDTH]);
        // Sound at looks 0 and 3, silence between and after.
        let heard: Vec<f32> = [true, false, false, true, false, false, false, false]
            .iter()
            .map(|on| net.hear(if *on { &sound } else { &quiet })[0])
            .collect();
        assert_eq!(heard, [1.5, 0.5, 0.5, 3.5, 0.5, 0.5, 6.5, 0.5]);
        // Begun again, it has heard nothing.
        net.begin_again();
        assert_eq!(net.hear(&quiet)[0], 0.5);
    }

    /// What has been the same for longer than a net reaches back is passed
    /// over, and it answers as if it had not been.
    #[test]
    fn a_long_silence_is_passed_over() {
        let weights: Vec<f32> = (0..SHOWN * 3).map(|i| (i as f32 * 0.7).sin()).collect();
        let bytes = written(3, 3, &weights, &[0.1], &[1.0]);
        let (mut net, mut never) = (Follower::read(&bytes).unwrap(), Follower::read(&bytes).unwrap());
        let mut over = 0;
        for i in 0..20_000 {
            // A little music, and then none for some minutes.
            let look = [if i % 9_000 < 50 { (i % 7) as f32 * 1e-3 } else { 0.0 }; WIDTH];
            never.last.clear();
            assert_eq!(net.hear(&look), never.hear(&look), "at look {i}");
            over += (net.same > 6) as usize;
        }
        assert!(over > 5_000, "{over}");
    }

    /// Any net's weights against the check file beside them, before they
    /// are built into the app: `BUTTERCANDY_NET=<file>.bin`. And what a
    /// look costs that net: the app runs each of its nets twenty times a
    /// second, on the thread that hears the music.
    #[test]
    #[ignore = "needs BUTTERCANDY_NET, the weights of a net and its check file beside them"]
    fn a_net_file_answers_as_the_scripts_net_did() {
        let path = std::env::var("BUTTERCANDY_NET").expect("BUTTERCANDY_NET names a net");
        let mut net = Follower::read(&std::fs::read(&path).expect("the weights")).expect("a net");
        let check = std::fs::read(path.replace(".bin", ".check")).expect("the check file");
        let worst = held(&mut net, &check);
        // (Two in turn: the same one over and over is soon passed over.)
        let looks = [[0.01; WIDTH], [0.02; WIDTH]];
        let begun = std::time::Instant::now();
        for i in 0..2000 {
            std::hint::black_box(net.hear(std::hint::black_box(&looks[i % 2])));
        }
        let each = begun.elapsed().as_secs_f64() / 2000.0;
        println!(
            "{path}: at most {worst:.2e} from the scripts' net; a look costs it {:.0} us",
            each * 1e6
        );
        assert!(worst < 2e-3, "{worst}");
    }

    /// The nets built into the app are the nets the scripts taught: each
    /// answers, at every look of its check file, what the scripts' net
    /// answered there.
    #[test]
    fn the_nets_answer_as_they_were_taught() {
        let nets: [(&str, &[u8], &[u8]); 7] = [
            ("same", include_bytes!("same.bin"), include_bytes!("same.check")),
            ("pulse", include_bytes!("pulse.bin"), include_bytes!("pulse.check")),
            ("whole", include_bytes!("whole.bin"), include_bytes!("whole.check")),
            ("chords", include_bytes!("chords.bin"), include_bytes!("chords.check")),
            ("who", include_bytes!("who.bin"), include_bytes!("who.check")),
            ("form", include_bytes!("form.bin"), include_bytes!("form.check")),
            ("parts", include_bytes!("parts.bin"), include_bytes!("parts.check")),
        ];
        for (name, weights, check) in nets {
            let mut net = Follower::read(weights).unwrap_or_else(|| panic!("{name}.bin is no net"));
            let worst = held(&mut net, check);
            assert!(worst < 2e-3, "{name}: {worst} from the scripts' net");
        }
    }

    /// Sums made `SIDE` at a time come to what they come to one after the
    /// other, to the last bit, whether the weights are whole or small.
    #[test]
    fn sums_side_by_side_come_to_the_same() {
        let mut seed = 7u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed >> 8
        };
        for [outs, ins, k] in [[1, 1, 1], [5, 3, 2], [32, 7, 3], [75, 64, 3]] {
            let numbers: Vec<i8> = (0..outs * ins * k).map(|_| next() as i8).collect();
            let scales: Vec<f32> = (0..outs).map(|_| 1e-3 * (1 + next() % 1000) as f32).collect();
            let whole: Vec<f32> = (0..numbers.len())
                .map(|at| numbers[at] as f32 * scales[at / (ins * k)])
                .collect();
            // (By look, then by input. A third of them are nothing at all.)
            let inputs: Vec<f32> = (0..k * ins)
                .map(|_| [0.0, 1.0, -1.0][next() as usize % 3] * (next() % 997) as f32 / 301.0)
                .collect();
            let begun: Vec<f32> = (0..outs.next_multiple_of(SIDE))
                .map(|o| o as f32 * 0.37 - 1.0)
                .collect();
            let mut want = begun.clone();
            for (o, sum) in want[..outs].iter_mut().enumerate() {
                for (at, x) in inputs.iter().enumerate().filter(|(_, x)| **x != 0.0) {
                    *sum += x * whole[(o * ins + at % ins) * k + at / ins];
                }
            }
            for weights in [
                Weights::Whole(laid(&whole, outs, ins, k)),
                Weights::Small(laid(&numbers, SIDE, ins, k), laid(&scales, SIDE, 1, 1)),
            ] {
                let mut sums = begun.clone();
                weights.add(k * ins, inputs.chunks(ins), &mut Vec::new(), &mut sums);
                assert!(
                    sums.iter().zip(&want).all(|(a, b)| a.to_bits() == b.to_bits()),
                    "{outs} of {ins} at {k}"
                );
            }
        }
    }

    /// A look like no other nearby, in the music `by`.
    fn some_look(at: usize, by: usize) -> Look {
        std::array::from_fn(|i| ((at * by + i * 17) % 101) as f32 * 1e-3)
    }

    /// Those who follow music with the same net hear only their own, and
    /// one who begins again is as one who has heard nothing.
    #[test]
    fn a_net_is_shared_and_what_is_heard_is_not() {
        let net = Net::read(include_bytes!("parts.bin")).expect("a net");
        let follow = |f: &mut Follower, by| {
            (0..30)
                .map(|at| f.hear(&some_look(at, by)).to_vec())
                .collect::<Vec<_>>()
        };
        let (mut a, mut b) = (Follower::of(&net), Follower::of(&net));
        let (one, other) = (follow(&mut a, 31), follow(&mut b, 7));
        assert_ne!(one, other);
        a.begin_again();
        b.begin_again();
        for at in 0..30 {
            assert_eq!(a.hear(&some_look(at, 7)), other[at]);
            assert_eq!(b.hear(&some_look(at, 31)), one[at]);
        }
    }

    /// `hear`, which sums eight at once where it can, answers as `run` does by
    /// itself, to the last bit. (Without AVX2 the two are the same.)
    #[test]
    fn wider_sums_come_to_the_same() {
        for bytes in [&include_bytes!("pulse.bin")[..], include_bytes!("parts.bin")] {
            let mut wide = Follower::read(bytes).expect("a net");
            let mut plain = Follower::of(&wide.net);
            for at in 0..40 {
                let heard = wide.hear(&some_look(at, 31)).to_vec();
                plain.run(&some_look(at, 31));
                assert!(
                    heard
                        .iter()
                        .zip(&plain.answers)
                        .all(|(a, b)| a.to_bits() == b.to_bits())
                );
            }
        }
    }

    /// A net that hears both ways is run as any other, and answers late:
    /// of each look, as many looks on as its filters are centered back.
    #[test]
    fn a_net_that_hears_both_ways_answers_late() {
        // Two filters: the first gives the "is there sound" number of a
        // look; the second makes nothing of its three looks, two apart,
        // and so gives only what it passes on.
        let words = |ws: &[usize]| ws.iter().flat_map(|w| (*w as u32).to_le_bytes()).collect::<Vec<u8>>();
        let floats = |fs: &[f32]| fs.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>();
        let net = |magic: &[u8]| {
            let mut bytes = magic.to_vec();
            bytes.extend(words(&[2, 1, 2, 6, 3, 1, SHOWN, 1]));
            let mut first = vec![0.0; SHOWN];
            first[HITS + 1] = 1.0;
            bytes.extend(floats(&first));
            bytes.extend(words(&[1, 1]));
            bytes.extend(floats(&[0.0]));
            bytes.extend(words(&[3, 1, 1, 3]));
            bytes.extend(floats(&[0.0; 3]));
            bytes.extend(words(&[1, 1]));
            bytes.extend(floats(&[0.0]));
            bytes.extend(words(&[2, 1, 1]));
            bytes.extend(floats(&[1.0]));
            bytes.extend(words(&[1, 1]));
            bytes.extend(floats(&[0.0]));
            Follower::read(&bytes).expect("a net")
        };
        let (sound, quiet): (Look, Look) = ([0.01; WIDTH], [0.0; WIDTH]);
        for (magic, delay, want) in [(MAGIC, 0, [1.0, 0.0, 0.0, 0.0]), (CENTERED, 2, [0.0, 0.0, 1.0, 0.0])] {
            let mut net = net(magic);
            assert_eq!(net.delay(), delay);
            let heard: Vec<f32> = [&sound, &quiet, &quiet, &quiet]
                .iter()
                .map(|l| net.hear(l)[0])
                .collect();
            assert_eq!(heard, want);
        }
    }

    #[test]
    fn a_net_that_is_not_one_is_not_read() {
        let good = written(3, 1, &vec![0.0; SHOWN * 3], &[0.0], &[1.0]);
        assert!(Follower::read(&good).is_some());
        assert!(Follower::read(&good[..good.len() - 1]).is_none());
        let small = include_bytes!("parts.bin");
        assert!(Follower::read(small).is_some());
        assert!(Follower::read(&small[..small.len() - 1]).is_none());
        assert!(Follower::read(b"bcnet000").is_none());
    }
}
