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

/// One filter along time: `k` looks, `apart` looks apart, the newest last.
struct Filter {
    /// For each of its looks (the oldest first), for each input, one
    /// weight for each output: what that input adds to every output,
    /// side by side, so that a look is summed a whole row at a time.
    weights: Vec<f32>,
    bias: Vec<f32>,
    ins: usize,
    k: usize,
    apart: usize,
    /// How many looks before its newest it is centered on, and passes on:
    /// none, but in a net that hears both ways.
    back: usize,
    /// What it was last shown, as far back as it reaches: a ring of
    /// inputs, with the next to be written at `at`.
    past: Vec<f32>,
    at: usize,
}

impl Filter {
    /// From the weights as they are written: for each output, for each
    /// input, one weight for each of its looks.
    fn new(weights: &[f32], bias: Vec<f32>, shape: [usize; 3], apart: usize, centered: bool) -> Self {
        let [outs, ins, k] = shape;
        let mut by_look = vec![0.0; weights.len()];
        for o in 0..outs {
            for i in 0..ins {
                for j in 0..k {
                    by_look[(j * ins + i) * outs + o] = weights[(o * ins + i) * k + j];
                }
            }
        }
        let reach = (k - 1) * apart + 1;
        Self {
            weights: by_look,
            bias,
            ins,
            k,
            apart,
            back: if centered { (k - 1) / 2 * apart } else { 0 },
            past: vec![0.0; reach * ins],
            at: 0,
        }
    }

    /// What it makes of `input` and what it was shown before, to `out`:
    /// nothing under 0, and where it gives as many numbers as it is
    /// given, the input it is centered on passed on beside them.
    fn hear(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let (ins, outs) = (self.ins, self.bias.len());
        let reach = self.past.len() / ins;
        self.past[self.at * ins..(self.at + 1) * ins].copy_from_slice(input);
        let passed = (self.at + reach - self.back) % reach;
        out.clear();
        out.extend_from_slice(&self.bias);
        for j in 0..self.k {
            let back = (self.k - 1 - j) * self.apart;
            let slot = (self.at + reach - back) % reach;
            let shown = &self.past[slot * ins..(slot + 1) * ins];
            let rows = self.weights[j * outs * ins..(j + 1) * outs * ins].chunks_exact(outs);
            for (&x, row) in shown.iter().zip(rows) {
                // (Much of what a filter is shown is nothing at all.)
                if x != 0.0 {
                    for (sum, w) in out.iter_mut().zip(row) {
                        *sum += x * w;
                    }
                }
            }
        }
        self.at = (self.at + 1) % reach;
        for v in out.iter_mut() {
            *v = v.max(0.0);
        }
        if ins == outs {
            for (v, x) in out.iter_mut().zip(&self.past[passed * ins..(passed + 1) * ins]) {
                *v += x;
            }
        }
    }
}

pub struct Follower {
    filters: Vec<Filter>,
    /// The answers: for each, one weight for each number the last filter
    /// gives, and one more.
    weights: Vec<f32>,
    bias: Vec<f32>,
    /// Whether it is shown the single notes, and the looks' first halves.
    semis: bool,
    early: bool,
    /// The power of the music just now and as it usually is (none before
    /// the first look).
    levels: Option<(f64, f64)>,
    /// How many looks with sound in them it has heard since it began.
    #[cfg(test)]
    heard: usize,
    /// What the filters hand each other, and the answers at the last look.
    hand: [Vec<f32>; 2],
    answers: Vec<f32>,
}

/// What a net has heard, kept to be put back (`Follower::kept`): its
/// filters' pasts and where each writes next, the power it has heard, and
/// its answers; not its weights. (Only the tests put a net back, until
/// the analyzer hears a told song again from where it began.)
#[cfg(test)]
#[derive(Clone)]
pub struct Kept {
    pasts: Vec<(Vec<f32>, usize)>,
    levels: Option<(f64, f64)>,
    heard: usize,
    answers: Vec<f32>,
}

/// The next four bytes as a number.
fn word(at: &mut &[u8]) -> Option<usize> {
    let (word, rest) = at.split_first_chunk::<4>()?;
    *at = rest;
    Some(u32::from_le_bytes(*word) as usize)
}

/// The next row of numbers: its shape, and the numbers. (In a net
/// written `small`, a row of weights is scales and eight-bit numbers.)
fn row(at: &mut &[u8], small: bool) -> Option<(Vec<usize>, Vec<f32>)> {
    let dims = word(at)?;
    let shape: Vec<usize> = (0..dims).map(|_| word(at)).collect::<Option<_>>()?;
    let count = shape.iter().try_fold(1usize, |all, &n| all.checked_mul(n))?;
    let floats = |at: &mut &[u8], count: usize| -> Option<Vec<f32>> {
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
    };
    if !small || dims < 2 {
        return Some((shape, floats(at, count)?));
    }
    let scales = floats(at, shape[0])?;
    let (bytes, rest) = at.split_at_checked(count)?;
    *at = rest;
    let each = (count / shape[0].max(1)).max(1);
    let numbers = bytes
        .chunks(each)
        .zip(&scales)
        .flat_map(|(row, scale)| row.iter().map(move |&b| b as i8 as f32 * scale))
        .collect();
    Some((shape, numbers))
}

impl Follower {
    /// From bytes as `teach/net.py` writes them: the magic, how many
    /// filters and how far apart each one's looks lie, how many rows of
    /// numbers, then each row's shape and its numbers (each filter's
    /// weights and its bias, then the answers').
    pub fn read(bytes: &[u8]) -> Option<Self> {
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
            let (shape, weights) = row(&mut at, small)?;
            let (_, bias) = row(&mut at, small)?;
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
            wide = shape[0];
            filters.push(Filter::new(&weights, bias, shape, apart, centered));
        }
        let (shape, weights) = row(&mut at, small)?;
        let (_, bias) = row(&mut at, small)?;
        if shape != [bias.len(), wide] || !at.is_empty() {
            return None;
        }
        Some(Self {
            filters,
            answers: vec![0.0; bias.len()],
            weights,
            bias,
            semis,
            early,
            levels: None,
            #[cfg(test)]
            heard: 0,
            hand: [Vec::new(), Vec::new()],
        })
    }

    /// How many looks late its answers come: none, but in a net that hears
    /// both ways, whose answer at a look is of the look that many before.
    pub fn delay(&self) -> usize {
        self.filters.iter().map(|f| f.back).sum()
    }

    /// What it has heard so far, to be put back later (`restore`).
    #[cfg(test)]
    pub fn kept(&self) -> Kept {
        Kept {
            pasts: self.filters.iter().map(|f| (f.past.clone(), f.at)).collect(),
            levels: self.levels,
            heard: self.heard,
            answers: self.answers.clone(),
        }
    }

    /// As it was when `kept` was taken: it answers from then on as it did
    /// from there. (`kept` is of this net.)
    #[cfg(test)]
    pub fn restore(&mut self, kept: &Kept) {
        for (filter, (past, at)) in self.filters.iter_mut().zip(&kept.pasts) {
            filter.past.copy_from_slice(past);
            filter.at = *at;
        }
        self.levels = kept.levels;
        self.heard = kept.heard;
        self.answers.copy_from_slice(&kept.answers);
    }

    /// How many looks with sound in them it has heard since it began (or
    /// began again).
    #[cfg(test)]
    pub fn heard(&self) -> usize {
        self.heard
    }

    /// As if nothing had sounded yet.
    pub fn begin_again(&mut self) {
        self.levels = None;
        #[cfg(test)]
        {
            self.heard = 0;
        }
        for filter in &mut self.filters {
            filter.past.fill(0.0);
            filter.at = 0;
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
        #[cfg(test)]
        {
            self.heard += (power > SILENT) as usize;
        }
        let mut count = SHOWN;
        if self.semis {
            for (to, v) in shown[count..].iter_mut().zip(&look[SEMIS..EARLY]) {
                *to = at(v * v);
            }
            count += NOTES;
        }
        if self.early {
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
        let (shown, count) = self.shown(look);
        let [a, b] = &mut self.hand;
        a.clear();
        a.extend_from_slice(&shown[..count]);
        for filter in &mut self.filters {
            filter.hear(a, b);
            std::mem::swap(a, b);
        }
        for ((answer, row), bias) in self
            .answers
            .iter_mut()
            .zip(self.weights.chunks_exact(a.len()))
            .zip(&self.bias)
        {
            *answer = row.iter().zip(a.iter()).map(|(w, x)| w * x).sum::<f32>() + bias;
        }
        &self.answers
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

    #[test]
    fn a_net_put_back_answers_as_it_did() {
        let mut net = Follower::read(include_bytes!("pulse.bin")).expect("the pulse net");
        let mut rng = super::super::band::Rng(11);
        let looks: Vec<Look> = (0..300).map(|_| std::array::from_fn(|_| 0.02 * rng.unit())).collect();
        for look in &looks[..120] {
            net.hear(look);
        }
        let kept = net.kept();
        let then: Vec<Vec<f32>> = looks[120..].iter().map(|look| net.hear(look).to_vec()).collect();
        // Begun again, and then put back: it answers as it did, number for
        // number.
        net.begin_again();
        net.hear(&looks[7]);
        net.restore(&kept);
        let again: Vec<Vec<f32>> = looks[120..].iter().map(|look| net.hear(look).to_vec()).collect();
        assert!(then == again, "put back, the net answers otherwise");
        // (And what it heard does matter: begun again, it answers otherwise.)
        net.begin_again();
        assert!(net.hear(&looks[120]) != then[0].as_slice());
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
        let look = [0.01; WIDTH];
        let begun = std::time::Instant::now();
        for _ in 0..2000 {
            std::hint::black_box(net.hear(std::hint::black_box(&look)));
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
        assert!(Follower::read(b"bcnet000").is_none());
    }
}
