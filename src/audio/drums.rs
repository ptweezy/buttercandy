//! Hears the drums: the kick, the snare (or a clap) and the hi-hat, each
//! told a hundredth of a second or two after it is struck.
//!
//! A drum is known by its first instants: where in the spectrum the new
//! sound is, how fast it came, and what stood there before it. Those are
//! too many cases for rules, as the rules this replaces showed (they heard
//! the demo's clap and little else of the world's snares), so they are
//! learned. A small net looks at the last 50 ms of the sound, in bands, and
//! says how likely it is that each drum was struck `DELAY` ago.
//!
//! The net was taught on drums this project makes up itself (kit.rs: kits
//! of every kind drawn at random, alone and in made-up music) and on kits
//! as people play them, alone and under a whole band (the sets are named
//! in THIRD-PARTY.md), by `teach/teach_drums.py`, which wrote `drums.bin`;
//! and it is checked against real recordings that people marked by hand
//! (real.rs), none of which it was taught on.
//!
//! What a microphone hears goes to two nets of its own in its place, which
//! tell the kicks too. Both were taught on music without drums and on people
//! talking as well (`drums-mic.bin`), and one of them through loudspeakers
//! and rooms (`drums-rooms.bin`).

use super::fft::Fft;

/// The bands of the short look at the sound (their edges, in Hz), and of
/// the long one, which tells the low notes apart.
pub const SHORT: usize = 21;
pub const LONG: usize = 8;
// (Nothing over 12.7 kHz: much of the world's music has been through
// something that left nothing up there, and a net shown the very top
// learns to wait for it.)
const SHORT_HZ: [f32; SHORT + 1] = [
    35.0, 70.0, 110.0, 160.0, 220.0, 300.0, 400.0, 510.0, 640.0, 800.0, 1000.0, 1270.0, 1600.0, 2000.0, 2500.0, 3200.0,
    4000.0, 5000.0, 6400.0, 8000.0, 10_000.0, 12_700.0,
];
const LONG_HZ: [f32; LONG + 1] = [30.0, 42.0, 55.0, 70.0, 90.0, 115.0, 150.0, 190.0, 250.0];
/// How long the short look is, in seconds (to the power of two of samples
/// nearest above).
const LOOK: f32 = 0.02;
/// How many of the short looks the net sees at once, the newest first, and
/// which of the long ones (as how many hops ago).
pub const FRAMES: usize = 10;
const LONG_LAGS: [usize; 4] = [0, 1, 2, 4];
/// How many numbers that comes to.
pub const INPUTS: usize =
    SHORT * (FRAMES + 1) + LONG * LONG_LAGS.len() + NOISE * NOISE_LAGS.len() + LOW_NOISE * LOW_NOISE_LAGS.len();
/// The bands the new sound is weighed in for how like noise it is, Hz;
/// how many looks back the sound it is new beside is from; and which
/// looks' weighings the net is shown.
pub const NOISE: usize = 5;
const NOISE_HZ: [f32; NOISE + 1] = [300.0, 800.0, 2000.0, 4500.0, 8000.0, 12_700.0];
const NEW_SINCE: usize = 4;
const NOISE_LAGS: [usize; 3] = [0, 1, 2];
/// The same, weighed in the long spectrum, whose bins are fine enough to
/// stand between the overtones of a bass note: in the short one they run
/// together, and a buzzing bass looks like so much noise.
pub const LOW_NOISE: usize = 4;
const LOW_NOISE_HZ: [f32; LOW_NOISE + 1] = [150.0, 300.0, 800.0, 2000.0, 4500.0];
const LOW_NEW_SINCE: usize = 6;
const LOW_NOISE_LAGS: [usize; 2] = [0, 2];
/// How long after a hit the net is asked of it, in seconds, drum by drum
/// (kick, snare, hat): the hit has to be well inside the short look before
/// it can be told apart. By then the click of a kick has died away where
/// a hat goes on sounding, and the body of a snare has shown. (Asked of a
/// snare or a hat at 12 ms, the net was right less often, and took most
/// kicks with a click to them for a hat as well.)
#[cfg_attr(not(test), allow(dead_code))] // only the teaching
pub const DELAY: [f64; 3] = [0.022, 0.022, 0.022];

/// How loud a band reads against the loudest the whole sound has lately
/// been: at 60 dB under it, a band still reads 0.7.
const GAIN: f32 = 1000.0;
/// The loudest the sound has lately been is taken for no quieter than
/// this (66 dB under full scale): the hiss of a silence is not music.
const FLOOR: f32 = 5e-4;

/// Bands of a spectrum: each a run of bins, and how much of each is its.
struct Bands(Vec<(usize, Vec<f32>)>);

impl Bands {
    fn new(edges: &[f32], bin_hz: f32, bins: usize) -> Self {
        let runs = edges.windows(2).map(|edge| {
            // (Bin `k` holds the sound from half a bin under it to half over.)
            let (lo, hi) = (edge[0] / bin_hz + 0.5, edge[1] / bin_hz + 0.5);
            let first = (lo.floor() as usize).clamp(1, bins - 1);
            let last = (hi.ceil() as usize).clamp(first + 1, bins);
            let share = |k: usize| (hi.min(k as f32 + 1.0) - lo.max(k as f32)).clamp(0.0, 1.0);
            (first, (first..last).map(share).collect())
        });
        Self(runs.collect())
    }

    /// How loud each band of `mags` is.
    fn of(&self, mags: &[f32], out: &mut [f32]) {
        for ((first, shares), out) in self.0.iter().zip(out) {
            let power: f32 = shares.iter().zip(&mags[*first..]).map(|(s, m)| s * m * m).sum();
            *out = power.sqrt();
        }
    }
}

/// What one hop's look at the sound came to: each band of the short look
/// and of the long one, and the short one's bands as they have lately
/// been (all as the net is shown them: see `GAIN`); and how like noise
/// the new sound is in each of the `NOISE_HZ` bands, 0..1: the share of a
/// band's bins that have a part in it. A hat, a snare's wires or a clap
/// fill a band, where a note, however bright or sudden, stands in a few
/// bins of it; band by band the two look the same.
#[derive(Clone, Copy, Default)]
pub struct Frame {
    pub short: [f32; SHORT],
    pub slow: [f32; SHORT],
    pub long: [f32; LONG],
    pub noise: [f32; NOISE],
    pub low_noise: [f32; LOW_NOISE],
}

/// Looks at the sound for the net.
pub struct Ear {
    fft: Fft,
    mags: Vec<f32>,
    bands: Bands,
    /// The long spectrum's bands, and the width of bin they were made for.
    long: Bands,
    long_bin: f32,
    /// The loudest the whole sound has lately been.
    loud: f32,
    slow: [f32; SHORT],
    /// The short spectra of the last `NEW_SINCE` looks, and how many
    /// looks there have been.
    old: [Vec<f32>; NEW_SINCE],
    looks: usize,
    /// The bins of each `NOISE_HZ` band, from and up to.
    noise: [(usize, usize); NOISE],
    /// The same of the long spectrum: its last `LOW_NEW_SINCE` looks (as
    /// far up as `LOW_NOISE_HZ` goes), and the bins of each band.
    low_old: [Vec<f32>; LOW_NEW_SINCE],
    low_noise: [(usize, usize); LOW_NOISE],
}

impl Ear {
    pub fn new(rate: u32) -> Self {
        let n = ((rate as f32 * LOOK) as usize).next_power_of_two();
        Self {
            fft: Fft::new(n),
            mags: vec![0.0; n / 2],
            bands: Bands::new(&SHORT_HZ, rate as f32 / n as f32, n / 2),
            long: Bands(Vec::new()),
            long_bin: 0.0,
            loud: 0.0,
            slow: [0.0; SHORT],
            old: std::array::from_fn(|_| vec![0.0; n / 2]),
            looks: 0,
            noise: std::array::from_fn(|b| {
                let bin = |hz: f32| ((hz * n as f32 / rate as f32).round() as usize).min(n / 2);
                (bin(NOISE_HZ[b]), bin(NOISE_HZ[b + 1]))
            }),
            low_old: std::array::from_fn(|_| Vec::new()),
            low_noise: [(0, 0); LOW_NOISE],
        }
    }

    /// How many samples the short look takes.
    pub fn window(&self) -> usize {
        self.fft.len()
    }

    /// Look at the sound up to now: `newest` is its last `window()` samples,
    /// `long` the long spectrum (its bins `long_bin` Hz apart) of the same
    /// moment, and `dt` how long it has been since the last look.
    pub fn look(&mut self, newest: &[f32], long: &[f32], long_bin: f32, dt: f32) -> Frame {
        if self.long_bin != long_bin {
            self.long = Bands::new(&LONG_HZ, long_bin, long.len());
            self.long_bin = long_bin;
            let bin = |hz: f32| ((hz / long_bin).round() as usize).min(long.len());
            self.low_noise = std::array::from_fn(|b| (bin(LOW_NOISE_HZ[b]), bin(LOW_NOISE_HZ[b + 1])));
            self.low_old = std::array::from_fn(|_| vec![0.0; bin(LOW_NOISE_HZ[LOW_NOISE])]);
        }
        self.fft.magnitudes(newest, &mut self.mags);
        let mut frame = Frame::default();
        self.bands.of(&self.mags, &mut frame.short);
        self.long.of(long, &mut frame.long);
        let whole = frame.short.iter().map(|a| a * a).sum::<f32>().sqrt();
        self.loud = whole.max(self.loud * (-dt / 3.0).exp());
        let gain = GAIN / self.loud.max(FLOOR);
        for a in frame.short.iter_mut().chain(&mut frame.long) {
            *a = (1.0 + gain * *a).ln();
        }
        // What is new: what stands above the look `NEW_SINCE` hops ago,
        // which this one is about to take the place of.
        let least = 0.003 * self.loud.max(FLOOR);
        let weigh = |now: &[f32], old: &[f32], bands: &[(usize, usize)], out: &mut [f32]| {
            for (noise, &(from, to)) in out.iter_mut().zip(bands) {
                let new = now[from..to].iter().zip(&old[from..to]).map(|(m, o)| (m - o).max(0.0));
                let (sum, squares) = new.fold((0.0f32, 0.0f32), |(s, q), r| (s + r, q + r * r));
                // (Nothing to speak of is no noise.)
                if squares.sqrt() > least {
                    *noise = sum * sum / ((to - from) as f32 * squares);
                }
            }
        };
        let old = &mut self.old[self.looks % NEW_SINCE];
        weigh(&self.mags, old, &self.noise, &mut frame.noise);
        old.copy_from_slice(&self.mags);
        let old = &mut self.low_old[self.looks % LOW_NEW_SINCE];
        weigh(long, old, &self.low_noise, &mut frame.low_noise);
        let reach = old.len();
        old.copy_from_slice(&long[..reach]);
        self.looks += 1;
        let follow = 1.0 - (-dt / 0.4).exp();
        for (slow, a) in self.slow.iter_mut().zip(frame.short) {
            *slow += (a - *slow) * follow;
        }
        frame.slow = self.slow;
        frame
    }
}

/// Lay out what the net is shown: `ago(lag)` is the look `lag` hops ago
/// (0 the newest), or nothing if that was before the sound began.
pub fn gather<'a>(ago: impl Fn(usize) -> Option<&'a Frame>, out: &mut [f32]) {
    out.fill(0.0);
    for lag in 0..FRAMES {
        if let Some(frame) = ago(lag) {
            out[lag * SHORT..(lag + 1) * SHORT].copy_from_slice(&frame.short);
        }
    }
    let mut at = FRAMES * SHORT;
    if let Some(frame) = ago(0) {
        out[at..at + SHORT].copy_from_slice(&frame.slow);
    }
    at += SHORT;
    for lag in LONG_LAGS {
        if let Some(frame) = ago(lag) {
            out[at..at + LONG].copy_from_slice(&frame.long);
        }
        at += LONG;
    }
    for lag in NOISE_LAGS {
        if let Some(frame) = ago(lag) {
            out[at..at + NOISE].copy_from_slice(&frame.noise);
        }
        at += NOISE;
    }
    for lag in LOW_NOISE_LAGS {
        if let Some(frame) = ago(lag) {
            out[at..at + LOW_NOISE].copy_from_slice(&frame.low_noise);
        }
        at += LOW_NOISE;
    }
}

/// One layer of the net: each of its `outs` is a weighted sum of its
/// `ins` and a bias (`weights` row by row).
#[derive(Clone)]
pub struct Layer {
    pub ins: usize,
    pub outs: usize,
    pub weights: Vec<f32>,
    pub bias: Vec<f32>,
}

/// The net: layers one after the other, with nothing under zero passed
/// on between them, and the last one's sums squeezed to 0..1.
#[derive(Clone)]
pub struct Net(pub Vec<Layer>);

const MAGIC: &[u8; 8] = b"bcdrums1";

impl Net {
    /// The net as taught (see train.rs).
    pub fn taught() -> Self {
        // (A net to try out in this one's place, where a test names one.)
        #[cfg(test)]
        if let Some(net) = std::env::var_os("BUTTERCANDY_NET_FILE").and_then(|path| std::fs::read(path).ok()) {
            return Self::read(&net).expect("a net");
        }
        Self::read(include_bytes!("drums.bin")).expect("drums.bin is a net")
    }

    /// The nets for what a microphone hears: two, the last of them taught
    /// through loudspeakers and rooms (teach/README.md). A test may name one
    /// or two others, or none (`BUTTERCANDY_ROOM_NET=[<file>[,<file>]]`).
    pub fn for_rooms() -> Vec<Self> {
        #[cfg(test)]
        if let Ok(paths) = std::env::var("BUTTERCANDY_ROOM_NET") {
            let read = |path: &str| {
                let net = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
                Self::read(&net).expect("a net")
            };
            return paths.split(',').filter(|path| !path.is_empty()).map(read).collect();
        }
        let nets = [&include_bytes!("drums-mic.bin")[..], include_bytes!("drums-rooms.bin")];
        nets.map(|net| Self::read(net).expect("a net")).into()
    }

    /// Read a net: `MAGIC`, how many layers, then each layer's `ins`,
    /// `outs`, weights and biases (little-endian, 32 bits each).
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut words = bytes.strip_prefix(MAGIC)?.as_chunks::<4>().0.iter();
        let mut word = || words.next().copied();
        let count = u32::from_le_bytes(word()?) as usize;
        let mut layers = Vec::new();
        for _ in 0..count.min(8) {
            let (ins, outs) = (
                u32::from_le_bytes(word()?) as usize,
                u32::from_le_bytes(word()?) as usize,
            );
            if ins * outs > 1 << 24 {
                return None;
            }
            let mut floats = |n: usize| {
                (0..n)
                    .map(|_| word().map(f32::from_le_bytes))
                    .collect::<Option<Vec<f32>>>()
            };
            let weights = floats(ins * outs)?;
            let bias = floats(outs)?;
            layers.push(Layer {
                ins,
                outs,
                weights,
                bias,
            });
        }
        let fits = layers.windows(2).all(|pair| pair[0].outs == pair[1].ins);
        (layers.len() == count && fits && layers.first()?.ins == INPUTS && layers.last()?.outs == 3)
            .then_some(Self(layers))
    }

    #[cfg(test)]
    pub fn write(&self) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend((self.0.len() as u32).to_le_bytes());
        for layer in &self.0 {
            bytes.extend((layer.ins as u32).to_le_bytes());
            bytes.extend((layer.outs as u32).to_le_bytes());
            for x in layer.weights.iter().chain(&layer.bias) {
                bytes.extend(x.to_le_bytes());
            }
        }
        bytes
    }

    /// What the net makes of `input`: how likely each drum is, 0..1.
    /// (`work` is two lists to work in, kept between calls. The app runs it
    /// as it is [`Laid`].)
    #[cfg(test)]
    pub fn run(&self, input: &[f32], work: &mut [Vec<f32>; 2]) -> [f32; 3] {
        let (from, to) = work.split_at_mut(1);
        let (mut from, mut to) = (&mut from[0], &mut to[0]);
        from.clear();
        from.extend_from_slice(input);
        for (i, layer) in self.0.iter().enumerate() {
            let last = i + 1 == self.0.len();
            to.clear();
            for (row, bias) in layer.weights.chunks_exact(layer.ins).zip(&layer.bias) {
                let sum: f32 = row.iter().zip(from.iter()).map(|(w, x)| w * x).sum::<f32>() + bias;
                to.push(if last { sum } else { sum.max(0.0) });
            }
            (from, to) = (to, from);
        }
        std::array::from_fn(|c| 1.0 / (1.0 + (-from[c]).exp()))
    }
}

/// A net laid out to be run many times a second: for each layer, what each
/// thing that goes in adds to every sum, and the sums' biases. All the sums
/// of a layer are then made side by side, each in the order in which
/// [`Net::run`] makes it, so the two come to the same to the last bit.
struct Laid(Vec<(Vec<f32>, Vec<f32>)>);

impl Laid {
    fn out(net: &Net) -> Self {
        let columns = |layer: &Layer| {
            let of = |i: usize| (0..layer.outs).map(move |o| layer.weights[o * layer.ins + i]);
            (0..layer.ins).flat_map(of).collect()
        };
        Self(net.0.iter().map(|layer| (columns(layer), layer.bias.clone())).collect())
    }

    /// What the net makes of `input`, as [`Net::run`] has it.
    fn run(&self, input: &[f32], work: &mut [Vec<f32>; 2]) -> [f32; 3] {
        let (from, to) = work.split_at_mut(1);
        let (mut from, mut to) = (&mut from[0], &mut to[0]);
        from.clear();
        from.extend_from_slice(input);
        for (i, (columns, bias)) in self.0.iter().enumerate() {
            to.clear();
            to.resize(bias.len(), 0.0);
            for (x, column) in from.iter().zip(columns.chunks_exact(bias.len())) {
                for (sum, weight) in to.iter_mut().zip(column) {
                    *sum += weight * x;
                }
            }
            let least = if i + 1 == self.0.len() { f32::NEG_INFINITY } else { 0.0 };
            for (sum, bias) in to.iter_mut().zip(bias) {
                *sum = (*sum + bias).max(least);
            }
            (from, to) = (to, from);
        }
        std::array::from_fn(|c| 1.0 / (1.0 + (-from[c]).exp()))
    }
}

/// How sure the net has to be of each drum (kick, snare, hat) before it
/// counts as struck.
pub const SURE: [f32; 3] = [0.5, 0.4, 0.5];

/// And how soon after one another two hits of the same drum may be, in
/// seconds, where the net is tried out by itself (train.rs).
#[cfg(test)]
pub const APART: [f32; 3] = [0.06, 0.06, 0.04];

/// Where each drum's weight lies (as bands of the short look, from and up
/// to), and how many looks back the sound is from before a hit that is
/// told now.
const WEIGHT: [(usize, usize); 3] = [(0, 4), (2, 18), (16, SHORT)];
const BEFORE: usize = 6;

/// Which hits count, drum by drum: how sure of one the net has to be,
/// how long after the last it has to come (in seconds), and how hard it
/// has to be beside the hardest of late (0..1).
pub struct Heed {
    pub sure: [f32; 3],
    pub apart: [f32; 3],
    pub least: [f32; 3],
    /// Where the kick's own detector (analysis.rs) has just told of one:
    /// the share of all that is new that lies in the very bottom (0..1).
    pub thump: Option<f32>,
}

/// How the net's word is taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Word {
    /// Look by look: a snare or a hat was struck where a single look makes
    /// the net sure enough of it. The kicks are told by a detector of their
    /// own (analysis.rs).
    ByLook,
    /// All that it says of a few looks together (see [`Tally`]), and of the
    /// kicks too: so the net for rooms is heard.
    Gathered,
}

impl Word {
    /// How the net is heard where the sound is clean, and by which rule.
    /// (Look by look; a test may ask for the other way, to measure it:
    /// `BUTTERCANDY_DRUMS=gathered` for the net in `drums.bin`, and
    /// `gathered-anew` for one that was taught on music without drums too.)
    fn wanted() -> (Self, Rule) {
        #[cfg(test)]
        match std::env::var("BUTTERCANDY_DRUMS").as_deref() {
            Ok("gathered") => return (Self::Gathered, TODAYS),
            Ok("gathered-anew") => return (Self::Gathered, CLEAN),
            _ => {}
        }
        (Self::ByLook, CLEAN)
    }
}

/// What the net says of the last few looks, put together.
///
/// Through a loudspeaker, a room and a microphone it still hears that a drum
/// was struck, but no longer to the look when: it says a little of several
/// looks, and never as much as it says of a clean sound. So each look counts
/// for as much of a hit as the net takes it for, and a drum was struck once
/// those of the last [`LOOKS`] come to enough.
///
/// What is enough goes by what it has lately said. Where it hears the drums
/// well its faint guesses go for nothing: enough is a share of the most the
/// drum has come to. And where it tells of next to nothing there are no
/// drums, but a guitar's strings or somebody talking: then it has to be
/// sure.
///
/// The kick has another witness: its own detector, which listens to the
/// bottom of the sound alone. It takes many a bass note for a kick, so what
/// it tells counts as a part of a word, and as all of it only where there is
/// nothing but bottom ([`BARE`]). But where it has lately told nearly all
/// the kicks that the net was sure of ([`Witness`]), it hears them better
/// than the net does, and is left to it.
#[derive(Clone, Copy)]
struct Tally {
    rule: Rule,
    said: [[f32; 3]; LOOKS],
    at: usize,
    witness: Witness,
    /// The most the looks have lately come to, drum by drum.
    most: [f32; 3],
    /// How many hits a second, of all the drums, it has lately told of; and
    /// how much of that while has been heard yet (0..1).
    pace: f32,
    heard: f32,
}

/// How many looks count together.
const LOOKS: usize = 8;

/// How long what it said counts, in seconds: as the most, and for the pace.
const LATELY: [f32; 2] = [6.0, 4.0];

/// At the start, the pace is that of this long at the least, in seconds.
const FIRST: f32 = 1.0;

/// What the looks have to come to, drum by drum (a hit the net has no doubt
/// of comes to 1 and more).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rule {
    /// This much at least.
    enough: [f32; 3],
    /// This share of the most they have lately come to.
    of_most: [f32; 3],
    /// And this much where the net tells of one hit a second, a quarter of
    /// it where it tells of two, and so on, but never more than 1.
    alone: [f32; 3],
    /// And how hard a kick has to be beside the last, so soon after it (in
    /// seconds): what is ducked under a kick swells back behind it.
    soon: (f32, f32),
}

/// What is asked of the net in `drums.bin`. It is sure of the drums of a
/// clean sound, but takes many a plucked string and many a word for a snare
/// or a hat: those have to be among others.
#[cfg_attr(not(test), allow(dead_code))] // only where a test asks for it
const TODAYS: Rule = Rule {
    enough: [0.21, 0.1, 0.1],
    of_most: [0.7, 0.45, 0.2],
    alone: [0.3, 2.6, 15.0],
    ..CLEAN
};
/// And of one that was taught on music without drums and on people talking
/// as well, and hardly ever takes them for drums (teach/README.md).
const CLEAN: Rule = Rule {
    enough: [0.21, 0.1, 0.08],
    of_most: [0.7, 0.4, 0.07],
    alone: [0.3, 0.3, 0.25],
    soon: (0.0, 0.0),
};
/// Through a room it is heard together with the net for rooms, and the two
/// have to go by fainter words.
const ROOMS: Rule = Rule {
    enough: [0.1, 0.17, 0.1],
    of_most: [0.4, 0.4, 0.1],
    alone: [0.3, 0.6, 0.9],
    soon: (0.2, 0.8),
};

/// From these shares of the new sound in the very bottom on, a thump is
/// nearly bare, and bare: a drum machine's boom without a click, which the
/// net hardly knows. Hardly any bass that is played lies so low.
const BARE: [f32; 2] = [0.93, 0.98];

/// How many times as much a look with a hit counts in the net's lessons as
/// one without (teach/teach_drums.py): it has learned to say too much by as
/// much.
const DEAR: f32 = 4.0;

/// What the kick's own detector tells, looked at beside what the net does.
#[derive(Clone, Copy)]
struct Witness {
    /// How many looks ago it last told of a kick, and the net was last sure
    /// of one (none yet: nothing).
    told: Option<usize>,
    sure: Option<usize>,
    /// How [`BARE`] the one it last told of was: not, nearly, quite.
    bare: usize,
    /// Of the kicks the net was sure of, how many it told as well, and how
    /// many there were: the last counts for one, and each before it for a
    /// tenth less. (To begin with there was one that it did not tell.)
    both: f32,
    all: f32,
}

impl Default for Witness {
    fn default() -> Self {
        Self {
            told: None,
            sure: None,
            bare: 0,
            both: 0.0,
            all: 1.0,
        }
    }
}

impl Witness {
    /// For how many looks its word on a kick counts; and for how much, by
    /// how [`BARE`] that was: a part of a word, as much as is ever asked of
    /// a kick among others, and all that is ever asked.
    const COUNTS: usize = 4;
    const WORDS: [f32; 3] = [0.2, 0.7, 1.0];
    /// How sure the net has to be for its own word to be the measure: so
    /// much, and this share of the most of late. And how many looks apart
    /// two such kicks are.
    const SURELY: (f32, f32) = (0.4, 0.7);
    const APART: usize = 16;
    /// How many looks the two may be from each other.
    const WITHIN: usize = 12;
    /// And how large a share of them it has to have told, to be left to
    /// itself.
    const TRUSTED: f32 = 0.75;

    /// A look more: what it has just told of, if it has (see [`Heed`]), and
    /// what the net's looks come to there, beside the most of late.
    fn hear(&mut self, told: Option<f32>, sum: f32, most: f32) {
        let next = |ago: Option<usize>| ago.map(|looks| looks + 1);
        self.told = told.map(|_| 0).or_else(|| next(self.told));
        self.bare = told.map_or(self.bare, |low| BARE.iter().filter(|&&bare| low >= bare).count());
        self.sure = next(self.sure);
        let (surely, of_most) = Self::SURELY;
        if sum >= surely.max(of_most * most.min(1.0)) && self.sure.is_none_or(|ago| ago >= Self::APART) {
            self.sure = Some(0);
        }
        if self.sure == Some(Self::WITHIN) {
            let both = self.told.is_some_and(|ago| ago <= 2 * Self::WITHIN);
            self.both = self.both * 0.9 + f32::from(both);
            self.all = self.all * 0.9 + 1.0;
        }
    }

    /// What its word counts for just now, if it has one.
    fn counts(&self) -> f32 {
        let one = self.told.is_some_and(|ago| ago < Self::COUNTS);
        if one { Self::WORDS[self.bare] } else { 0.0 }
    }

    /// Whether it has lately told nearly all that the net was sure of.
    fn trusted(&self) -> bool {
        self.both >= Self::TRUSTED * self.all
    }
}

impl Tally {
    fn by(rule: Rule) -> Self {
        Self {
            rule,
            said: [[0.0; 3]; LOOKS],
            at: 0,
            witness: Witness::default(),
            most: [0.0; 3],
            pace: 0.0,
            heard: 0.0,
        }
    }

    /// Hear what the net says of a look more, and what the kick's own
    /// detector has just told of (see [`Heed`]). Returns what there is of
    /// each drum, as a share of what it takes to be a hit.
    fn hear(&mut self, likely: &[f32; 3], thump: Option<f32>, dt: f32) -> [f32; 3] {
        let said = likely.map(|p| p / (p + DEAR * (1.0 - p)));
        self.said[self.at % LOOKS] = said;
        self.at += 1;
        let sums: [f32; 3] = std::array::from_fn(|c| self.said.iter().map(|said| said[c]).sum());
        let [most, stays] = LATELY.map(|long| (-dt / long).exp());
        for (most_of, sum) in self.most.iter_mut().zip(sums) {
            *most_of = (*most_of * most).max(sum);
        }
        // (A boom is a hit in it, whatever the net makes of it.)
        let boom = f32::from(thump.is_some_and(|low| low >= BARE[0]));
        self.pace = self.pace * stays + (said.iter().sum::<f32>() + boom) / LATELY[1];
        self.heard = self.heard * stays + 1.0 - stays;
        let pace = self.pace / self.heard.max(FIRST / LATELY[1]);
        self.witness.hear(thump, sums[0], self.most[0]);
        let rule = &self.rule;
        let counts = [self.witness.counts(), 0.0, 0.0];
        let mut near = std::array::from_fn(|c| {
            let share = rule.of_most[c] * self.most[c].min(1.0);
            let alone = rule.alone[c] / (pace * pace).max(1e-9);
            (sums[c] + counts[c]) / rule.enough[c].max(share).max(alone).min(1.0)
        });
        if self.witness.trusted() {
            near[0] = if thump.is_some() { 1.0 } else { near[0].min(0.99) };
        }
        near
    }
}

/// How much of the new sound lies in the very bottom (30 to 150 Hz), where
/// a kick has its weight, as it has lately been. A small speaker or a
/// laptop's microphone leaves next to nothing there, and then what is to
/// pulse with the low end needs something else to go by.
#[derive(Clone, Copy, Default)]
pub struct LowEnd {
    low: f32,
    all: f32,
}

impl LowEnd {
    /// How long what was heard counts, in seconds; and how small a share of
    /// the power is next to nothing.
    const LATELY: f32 = 4.0;
    const LEFT: f32 = 0.15;

    /// Hear a hop more: how much new sound there is down there, and above.
    pub fn hear(&mut self, low: f32, above: f32, dt: f32) {
        let stays = (-dt / Self::LATELY).exp();
        self.low = self.low * stays + low * low;
        self.all = self.all * stays + low * low + above * above;
    }

    /// Whether there is next to nothing left of it.
    pub fn gone(&self) -> bool {
        self.low < Self::LEFT * self.all
    }
}

/// What there was to tell the drums by at one hop of the music, and what
/// was told: kept where a measure asks for it (trials/drums.rs), to try
/// another net, or another way to take its word, on music heard once.
#[cfg(test)]
#[derive(Clone, Copy)]
pub struct Noted {
    /// How far into the music the hop ends, in seconds.
    pub at: f64,
    /// Which drums were told at it: the kick, the snare, the hat.
    pub told: [bool; 3],
    pub likely: [f32; 3],
    /// How near the kick's own detector came to a hit.
    pub near: f32,
    /// The new sound and all the sound between the edges of `LOWS`.
    pub new: [f32; LOWS.len() - 1],
    pub all: [f32; LOWS.len() - 1],
    /// What the net is shown of this hop.
    pub frame: Frame,
}

/// Where the low end is looked at closely for `Noted`, Hz.
#[cfg(test)]
pub const LOWS: [f32; 8] = [30.0, 60.0, 90.0, 150.0, 250.0, 500.0, 2000.0, 14_000.0];

#[cfg(test)]
thread_local! {
    /// What was noted on this thread since somebody asked (`Some`).
    pub static NOTED: std::cell::RefCell<Option<Vec<Noted>>> = const { std::cell::RefCell::new(None) };
}

/// Whether the sound ends at some 4 kHz, as a Bluetooth headset's does in its
/// older mode, at whatever rate it is handed over. The nets for what a
/// microphone hears tell 1 kick in 20 of such a sound, where the net for
/// clean sound tells nearly all.
struct Narrow {
    /// The most there has lately been over 5 kHz, as a net is shown it.
    top: f32,
    so: bool,
}

impl Narrow {
    /// How many bands of the short look lie under 4 kHz, and the first of
    /// those over 5.
    const UNDER: usize = 16;
    const OVER: usize = 17;
    /// With less than this under 4 kHz there is nothing to judge by.
    const SOUNDS: f32 = 3.0;
    /// From under the first of these it is taken for narrow, and from over
    /// the second no longer. (Through such a headset the top never came to
    /// 0.4; through any other microphone tried it never fell to 1.2.)
    const TOP: [f32; 2] = [1.0, 1.3];

    fn new(rate: u32) -> Self {
        let so = rate < 11_000;
        let top = if so { 0.0 } else { Self::SOUNDS };
        Self { top, so }
    }

    /// Take in a look, `dt` seconds after the last.
    fn hear(&mut self, frame: &Frame, dt: f32) {
        let most = |bands: &[f32]| bands.iter().copied().fold(0.0, f32::max);
        if most(&frame.short[..Self::UNDER]) > Self::SOUNDS {
            self.top = most(&frame.short[Self::OVER..]).max(self.top * (-dt / 4.0).exp());
            self.so = self.top < Self::TOP[self.so as usize];
        }
    }
}

/// The drums as they are heard, hop by hop.
pub struct Drums {
    ear: Ear,
    net: Laid,
    /// The nets for what a microphone hears, whether one does, and whether
    /// they are the ones asked: not where the sound is narrow.
    for_rooms: Vec<Laid>,
    microphone: bool,
    narrow: Narrow,
    in_room: bool,
    recent: [Frame; FRAMES],
    looks: usize,
    input: Vec<f32>,
    work: [Vec<f32>; 2],
    /// How likely each drum is to have been struck its `DELAY` ago; how its
    /// word is taken; and how near that comes to a hit (1 and more: there).
    pub likely: [f32; 3],
    pub word: Word,
    tally: Tally,
    pub near: [f32; 3],
    since: [f32; 3],
    /// The hardest each has lately been struck, and how hard the last time.
    hardest: [f32; 3],
    last: [f32; 3],
}

impl Drums {
    pub fn new(rate: u32) -> Self {
        Self::with(Net::taught(), rate)
    }

    pub fn with(net: Net, rate: u32) -> Self {
        let (word, rule) = Word::wanted();
        Self {
            ear: Ear::new(rate),
            net: Laid::out(&net),
            for_rooms: Net::for_rooms().iter().map(Laid::out).collect(),
            microphone: false,
            narrow: Narrow::new(rate),
            in_room: false,
            recent: [Frame::default(); FRAMES],
            looks: 0,
            input: vec![0.0; INPUTS],
            work: [Vec::new(), Vec::new()],
            likely: [0.0; 3],
            word,
            tally: Tally::by(rule),
            near: [0.0; 3],
            since: [f32::MAX; 3],
            hardest: [0.0; 3],
            last: [0.0; 3],
        }
    }

    /// Say whether the music comes through a microphone. If so, the nets for
    /// rooms hear it from here on, where there are any.
    pub fn by_microphone(&mut self, so: bool) {
        self.microphone = so;
        self.choose();
    }

    /// Which nets are asked, and how their word is taken.
    fn choose(&mut self) {
        let so = self.microphone && !self.narrow.so;
        if so == self.in_room {
            return;
        }
        self.in_room = so;
        let (word, rule) = if so && !self.for_rooms.is_empty() {
            (Word::Gathered, ROOMS)
        } else {
            Word::wanted()
        };
        (self.word, self.tally) = (word, Tally::by(rule));
    }

    /// Whether the kick's own detector has told of one in the last few looks
    /// (where its word is heard beside the net's).
    pub fn thumped(&self) -> bool {
        self.tally.witness.counts() > 0.0
    }

    /// How many of the newest samples a hop's look takes.
    pub fn window(&self) -> usize {
        self.ear.window()
    }

    /// Notes down a hop, if a test has asked for it: `told` says which
    /// drums were, `band` how much of some spectrum lies between two
    /// frequencies.
    #[cfg(test)]
    pub fn note(
        &self,
        at: f64,
        told: [bool; 3],
        near: f32,
        new: impl Fn(f32, f32) -> f32,
        all: impl Fn(f32, f32) -> f32,
    ) {
        NOTED.with_borrow_mut(|noted| {
            let Some(noted) = noted else { return };
            noted.push(Noted {
                at,
                told,
                likely: self.likely,
                near,
                new: std::array::from_fn(|i| new(LOWS[i], LOWS[i + 1])),
                all: std::array::from_fn(|i| all(LOWS[i], LOWS[i + 1])),
                frame: self.recent[(self.looks - 1) % FRAMES],
            });
        });
    }

    /// Hear a hop more (see [`Ear::look`]). Returns each drum struck, and
    /// how hard beside the hardest it has lately been (0.2..1): one that
    /// `heed` lets count.
    pub fn hear(&mut self, newest: &[f32], long: &[f32], long_bin: f32, dt: f32, heed: &Heed) -> [Option<f32>; 3] {
        let frame = self.ear.look(newest, long, long_bin, dt);
        self.recent[self.looks % FRAMES] = frame;
        self.looks += 1;
        self.narrow.hear(&frame, dt);
        self.choose();
        let (recent, looks) = (&self.recent, self.looks);
        let ago = |lag: usize| (lag < looks).then(|| &recent[(looks - 1 - lag) % FRAMES]);
        gather(ago, &mut self.input);
        // (Through a microphone two are asked, and count alike: the one taught
        // in rooms hears more there, and the other takes less for a drum that
        // is none. That is the net for clean sound, or one that only
        // microphones have.)
        let rooms = if self.in_room { &self.for_rooms[..] } else { &[] };
        let (first, second) = match rooms {
            [] => (&self.net, None),
            [one] => (&self.net, Some(one)),
            [first, second, ..] => (first, Some(second)),
        };
        self.likely = first.run(&self.input, &mut self.work);
        if let Some(net) = second {
            let there = net.run(&self.input, &mut self.work);
            self.likely = std::array::from_fn(|c| 0.5 * (self.likely[c] + there[c]));
        }
        self.near = match self.word {
            Word::ByLook => std::array::from_fn(|c| self.likely[c] / heed.sure[c]),
            Word::Gathered => {
                let word = self.tally.hear(&self.likely, heed.thump, dt);
                std::array::from_fn(|c| word[c] * SURE[c] / heed.sure[c])
            }
        };
        let (soon, beside) = match self.word {
            Word::Gathered if !self.tally.witness.trusted() => self.tally.rule.soon,
            _ => (0.0, 0.0),
        };
        std::array::from_fn(|c| {
            self.since[c] += dt;
            self.hardest[c] *= (-dt * 0.25).exp();
            // (Struck when the net first grows sure: it stays sure for a
            // hop or two, and that is still the one hit.)
            if self.near[c] < 1.0 || self.since[c] < heed.apart[c] {
                return None;
            }
            // How hard: how far the drum's own bands have risen (as
            // loudness, not as the net is shown it: see `GAIN`).
            let (from, to) = WEIGHT[c];
            let before = ago(BEFORE).copied().unwrap_or_default();
            let rise: f32 = (from..to)
                .map(|b| (frame.short[b].exp_m1() - before.short[b].exp_m1()).max(0.0))
                .sum();
            self.hardest[c] = self.hardest[c].max(rise);
            let strength = rise / self.hardest[c].max(1e-6);
            // (A hit too soft to count keeps none after it from counting.)
            let follows = c == 0 && self.since[c] < soon;
            if strength < heed.least[c] || (follows && rise < beside * self.last[c]) {
                return None;
            }
            (self.since[c], self.last[c]) = (0.0, rise);
            // (What a small speaker and a room leave of a kick's own bands
            // says little of how hard it was: the root of it is taken, so
            // that none looks as if it had been missed.)
            let strength = if c == 0 { strength.sqrt() } else { strength };
            Some(strength.clamp(0.2, 1.0))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    #[test]
    fn bands_share_out_the_bins() {
        // Two bands over a spectrum whose bins are 10 Hz apart: the first
        // takes bins 1 and 2 and half of 3, the second the rest of 3 and 4.
        let bands = Bands::new(&[5.0, 30.0, 45.0], 10.0, 8);
        let mags = [9.0, 1.0, 1.0, 2.0, 2.0, 9.0, 9.0, 9.0];
        let mut out = [0.0; 2];
        bands.of(&mags, &mut out);
        assert!((out[0] - (1.0f32 + 1.0 + 2.0).sqrt()).abs() < 1e-5, "{out:?}");
        assert!((out[1] - (2.0f32 + 4.0).sqrt()).abs() < 1e-5, "{out:?}");
    }

    /// What a look counts for (a hit is taught as four looks without).
    #[test]
    fn a_look_counts_for_as_much_as_it_was_taught_to() {
        let mut tally = Tally::by(CLEAN);
        tally.hear(&[0.8, 0.0, 1.0], None, 0.005);
        assert!((tally.said[0][0] - 0.5).abs() < 1e-6);
        assert_eq!((tally.said[0][1], tally.said[0][2]), (0.0, 1.0));
    }

    /// A thump with a click to it (see [`Heed`]), one with next to none, and
    /// one with none.
    const THUMP: Option<f32> = Some(0.7);
    const BOOM: Option<f32> = Some(0.95);
    const BARE_BOOM: Option<f32> = Some(0.99);

    /// Plays a tally hits a fifth of a second apart: the net says so much at
    /// each of four looks, of all three drums, and the kick's detector may
    /// tell of one at the third. Returns how many of each drum were told.
    fn told(tally: &mut Tally, hits: usize, said: f32, thump: Option<f32>) -> [usize; 3] {
        let mut told = [0; 3];
        for _ in 0..hits {
            let mut near = [0.0f32; 3];
            for i in 0..40 {
                let now = tally.hear(&[if i < 4 { said } else { 0.0 }; 3], thump.filter(|_| i == 2), 0.005);
                (0..3).for_each(|c| near[c] = near[c].max(now[c]));
            }
            (0..3).for_each(|c| told[c] += usize::from(near[c] >= 1.0));
        }
        told
    }

    /// A word spread thin over several looks is taken for a hit among others
    /// of its kind, but neither alone nor beside surer ones.
    #[test]
    fn what_is_said_over_a_few_looks_counts_together() {
        let rule = Rule {
            enough: [0.1; 3],
            of_most: [0.4; 3],
            alone: [0.5; 3],
            ..ROOMS
        };
        let mut tally = Tally::by(rule);
        assert_eq!(told(&mut tally, 1, 0.25, None), [0; 3], "one alone");
        told(&mut tally, 50, 0.25, None);
        assert_eq!(told(&mut tally, 10, 0.25, None), [10; 3], "one of many");
        assert_eq!(
            told(&mut tally, 10, 0.05, THUMP),
            [10, 0, 0],
            "a thump among faint ones"
        );
        // Sure ones first, and the same is a guess beside them.
        told(&mut tally, 10, 0.95, None);
        assert_eq!(told(&mut tally, 5, 0.1, None), [0; 3], "beside surer ones");
        // And twenty seconds of nothing on, it is one alone again.
        told(&mut tally, 100, 0.0, None);
        assert_eq!(told(&mut tally, 1, 0.25, None), [0; 3], "after a silence");
        // In a clean sound the net and the detector have to agree on a kick,
        // and there has to be a beat for it; but for a boom.
        let rule = Rule {
            enough: [0.21, 0.2, 0.2],
            ..CLEAN
        };
        let alone = |said, thump| {
            let mut tally = Tally::by(rule);
            told(&mut tally, 25, 0.0, None);
            told(&mut tally, 1, said, thump)
        };
        assert_eq!(alone(0.1, THUMP), [0; 3], "both, but alone");
        assert_eq!(alone(0.0, BOOM), [0; 3], "a boom alone");
        assert_eq!(alone(0.0, BARE_BOOM), [1, 0, 0], "a bare one alone");
        let mut tally = Tally::by(rule);
        assert_eq!(told(&mut tally, 5, 0.1, None), [0; 3], "a guess");
        assert_eq!(told(&mut tally, 5, 0.0, THUMP), [0; 3], "a bass note");
        assert_eq!(told(&mut tally, 5, 0.0, BOOM), [5, 0, 0], "booms");
        assert_eq!(told(&mut tally, 5, 0.1, THUMP), [5, 0, 0], "both, among them");
        assert_eq!(told(&mut tally, 5, 0.0, THUMP), [0; 3], "a bass note among them");
        // Beside kicks it is sure of, a faint one is a guess, and a boom a
        // boom.
        told(&mut tally, 5, 0.9, None);
        assert_eq!(told(&mut tally, 5, 0.1, THUMP), [0; 3], "both, beside surer ones");
        assert_eq!(told(&mut tally, 5, 0.0, BOOM), [5, 0, 0], "booms beside surer ones");
    }

    /// The kicks are left to their own detector once it has told those the
    /// net was sure of, and taken from it when it fails.
    #[test]
    fn the_kicks_detector_is_trusted_for_as_long_as_it_hears_them() {
        for rule in [CLEAN, ROOMS] {
            let mut tally = Tally::by(rule);
            assert_eq!(told(&mut tally, 2, 0.9, None), [2; 3]);
            assert!(!tally.witness.trusted(), "it has told of none");
            told(&mut tally, 20, 0.9, THUMP);
            assert!(tally.witness.trusted(), "it has told of every one");
            // Now its word is the one that counts, for the kick alone.
            assert_eq!(told(&mut tally, 1, 0.0, THUMP), [1, 0, 0]);
            assert_eq!(told(&mut tally, 1, 0.9, None), [0, 1, 1]);
            told(&mut tally, 5, 0.9, None);
            assert!(!tally.witness.trusted(), "it has missed six");
            assert_eq!(told(&mut tally, 5, 0.9, None), [5; 3]);
        }
    }

    /// What a microphone hears goes to the net for rooms as well, where
    /// there is one, or to the two that only microphones have; and everything
    /// else to today's alone.
    #[test]
    fn a_microphone_is_heard_by_the_nets_for_rooms() {
        // A net that says the same whatever it is shown.
        let says = |much: f32| {
            Net(vec![Layer {
                ins: INPUTS,
                outs: 3,
                weights: vec![0.0; 3 * INPUTS],
                bias: vec![much; 3],
            }])
        };
        let heed = Heed {
            sure: SURE,
            apart: APART,
            least: [0.0; 3],
            thump: None,
        };
        let mut drums = Drums::with(says(-2.0), 48_000);
        let mut heard = |mic: bool, rooms: &[f32]| {
            drums.for_rooms = rooms.iter().map(|&much| Laid::out(&says(much))).collect();
            drums.by_microphone(!mic);
            drums.by_microphone(mic);
            let (newest, long) = (vec![0.0; drums.window()], vec![0.0; 2049]);
            drums.hear(&newest, &long, 48_000.0 / 4096.0, 0.005, &heed);
            (drums.likely[0], drums.word)
        };
        let (today, one) = (Word::wanted().0, |much: f32| 1.0 / (1.0 + (-much).exp()));
        assert_eq!(heard(false, &[]), (one(-2.0), today));
        assert_eq!(heard(true, &[]), (one(-2.0), today), "there is none for rooms");
        assert_eq!(heard(true, &[3.0]), (0.5 * (one(-2.0) + one(3.0)), Word::Gathered));
        let two = (0.5 * (one(1.0) + one(3.0)), Word::Gathered);
        assert_eq!(heard(true, &[1.0, 3.0]), two, "two that only microphones have");
        assert_eq!(heard(false, &[1.0, 3.0]), (one(-2.0), today), "no microphone");
    }

    /// Through a narrow headset's microphone the net for clean sound is
    /// asked, whether its device runs at 8 kHz or is handed over at 48: from a
    /// few seconds in, and until there is a top to the sound again.
    #[test]
    fn a_narrow_headset_is_heard_by_the_net_for_clean_sound() {
        let heed = Heed {
            sure: SURE,
            apart: APART,
            least: [0.0; 3],
            thump: None,
        };
        // Which nets are asked, after `seconds` of tones this high.
        let asked = |drums: &mut Drums, rate: u32, tones: &[f32], seconds: f32| {
            let newest: Vec<f32> = (0..drums.window())
                .map(|i| {
                    tones
                        .iter()
                        .map(|hz| (TAU * hz * i as f32 / rate as f32).sin() * 0.2)
                        .sum()
                })
                .collect();
            let long = vec![0.0; 2049];
            for _ in 0..(seconds / 0.005) as usize {
                drums.hear(&newest, &long, rate as f32 / 4096.0, 0.005, &heed);
            }
            drums.in_room
        };
        let mut at_8 = Drums::new(8_000);
        at_8.by_microphone(true);
        assert!(!asked(&mut at_8, 8_000, &[200.0, 1500.0], 0.1), "at 8 kHz, at once");
        let mut at_48 = Drums::new(48_000);
        at_48.by_microphone(true);
        assert!(asked(&mut at_48, 48_000, &[200.0, 1500.0, 7000.0], 10.0), "a wide one");
        assert!(!asked(&mut at_48, 48_000, &[200.0, 1500.0], 10.0), "handed over at 48");
        assert!(!asked(&mut at_48, 48_000, &[], 60.0), "a pause says nothing");
        assert!(asked(&mut at_48, 48_000, &[200.0, 1500.0, 7000.0], 0.1), "wide again");
        at_48.by_microphone(false);
        assert!(
            !asked(&mut at_48, 48_000, &[200.0, 1500.0, 7000.0], 1.0),
            "no microphone"
        );
    }

    #[test]
    fn a_net_is_read_as_it_was_written() {
        let layer = |ins: usize, outs: usize| Layer {
            ins,
            outs,
            weights: (0..ins * outs).map(|i| (i % 7) as f32 * 0.01 - 0.03).collect(),
            bias: (0..outs).map(|i| i as f32 * 0.1).collect(),
        };
        let net = Net(vec![layer(INPUTS, 4), layer(4, 3)]);
        let read = Net::read(&net.write()).expect("a net");
        let input: Vec<f32> = (0..INPUTS).map(|i| (i % 5) as f32).collect();
        let mut work = [Vec::new(), Vec::new()];
        assert_eq!(net.run(&input, &mut work), read.run(&input, &mut work));
        assert!(Net::read(&net.write()[..40]).is_none());
        assert!(Net::read(b"not a net").is_none());
        // And those that ship are nets.
        assert_eq!(Net::taught().0[0].ins, INPUTS);
        assert!(Net::for_rooms().iter().all(|net| net.0[0].ins == INPUTS));
    }

    /// The app's way to run a net comes to the same as the plain one, to the
    /// last bit: the hits it tells hang on it.
    #[test]
    fn a_net_laid_out_says_the_same() {
        let net = Net::taught();
        let (laid, mut work) = (Laid::out(&net), [Vec::new(), Vec::new()]);
        let mut x = 1u32;
        for _ in 0..50 {
            let input: Vec<f32> = (0..INPUTS)
                .map(|_| {
                    x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (x >> 8) as f32 / (1u32 << 24) as f32 * 7.0
                })
                .collect();
            let (one, other) = (net.run(&input, &mut work), laid.run(&input, &mut work));
            assert_eq!(one.map(f32::to_bits), other.map(f32::to_bits));
        }
    }

    #[test]
    fn the_net_is_shown_the_newest_look_first() {
        let frames: Vec<Frame> = (0..3)
            .map(|i| Frame {
                short: [i as f32 + 1.0; SHORT],
                slow: [10.0 * (i as f32 + 1.0); SHORT],
                long: [100.0 * (i as f32 + 1.0); LONG],
                noise: [1000.0 * (i as f32 + 1.0); NOISE],
                low_noise: [10_000.0 * (i as f32 + 1.0); LOW_NOISE],
            })
            .collect();
        let mut input = vec![9.0; INPUTS];
        gather(|lag| frames.len().checked_sub(1 + lag).map(|i| &frames[i]), &mut input);
        assert_eq!(input[0], 3.0);
        assert_eq!(input[SHORT], 2.0);
        assert_eq!(input[2 * SHORT], 1.0);
        // (Nothing was heard before those three.)
        assert_eq!(input[3 * SHORT], 0.0);
        assert_eq!(input[FRAMES * SHORT], 30.0);
        assert_eq!(input[(FRAMES + 1) * SHORT], 300.0);
        assert_eq!(input[(FRAMES + 1) * SHORT + 2 * LONG], 100.0);
        assert_eq!(input[(FRAMES + 1) * SHORT + 4 * LONG - 1], 0.0);
        assert_eq!(input[INPUTS - 2 * LOW_NOISE - 1], 1000.0);
        assert_eq!(input[INPUTS - 1], 10_000.0);
    }
}
