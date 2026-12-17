//! Teaches the drum net (drums.rs) on made-up drums (kit.rs), and writes
//! what it learned to `src/audio/drums.bin`:
//!
//!   cargo test --release --locked teach_the_drums -- --ignored --nocapture
//!
//! (The net that is kept was taught by `teach/teach_drums.py`, on these
//! made-up pieces and on recordings of kits as well, and hears the world's
//! snares better for it. This teaches one on the made-up pieces alone,
//! which needs nothing but this repository; `write_made_up_lessons`, below,
//! writes the pieces out for that script.)
//!
//! It then says how well the net hears made-up pieces it was not taught on
//! and, if they are there (see real.rs), the real recordings, at each of
//! several measures of how sure it has to be. `BUTTERCANDY_CLIPS` is how
//! many pieces to teach it on (2400 if not given), `BUTTERCANDY_ROUNDS` how
//! many times over (6), and `BUTTERCANDY_NET` the sizes of its hidden
//! layers (`128,64`): given none of them, it teaches a net as the one that
//! is kept was taught. `BUTTERCANDY_KEEP=0` leaves `drums.bin` as it is,
//! and `BUTTERCANDY_NET_OUT=<file>` writes the net there instead.
//!
//! The same pieces in the same order teach the same net: nothing here is
//! left to chance but by the seeds written down. (On one machine, that is:
//! the work is shared out among its cores, and with another number of them
//! the sums are taken in another order.)

use super::analysis::PACE;
use super::band::RATE;
use super::drums::{APART, DELAY, Ear, Frame, INPUTS, Layer, Net, gather};
use super::fft::Fft;
use super::judge::{self, Onsets};
use super::kit;
use super::real;
use super::resample::Resampler;

/// What a look at the sound should be taken for, drum by drum.
const NO: u8 = 0;
const YES: u8 = 1;
const EITHER: u8 = 2;

/// How much more a hit missed costs than one made up: hits are few.
const DEAR: f32 = 4.0;

/// The long spectrum's size at a sample rate, as the analyzer has it.
pub fn long_len(rate: u32) -> usize {
    match rate {
        0..=50_000 => 4096,
        50_001..=100_000 => 8192,
        _ => 16384,
    }
}

/// Every hop's look at a sound (one channel), as the analyzer would take
/// them.
pub fn looks(mono: &[f32], rate: u32) -> Vec<Frame> {
    let n = long_len(rate);
    let hop = ((rate as f64 * PACE).round() as usize).max(1);
    let mut ear = Ear::new(rate);
    let mut fft = Fft::new(n);
    let (mut window, mut mags) = (vec![0.0f32; n], vec![0.0f32; n / 2]);
    let short = ear.window();
    (1..=mono.len() / hop)
        .map(|f| {
            let end = f * hop;
            for (i, w) in window.iter_mut().enumerate() {
                *w = if end + i >= n { mono[end + i - n] } else { 0.0 };
            }
            fft.magnitudes(&window, &mut mags);
            ear.look(
                &window[n - short..],
                &mags,
                rate as f32 / n as f32,
                hop as f32 / rate as f32,
            )
        })
        .collect()
}

pub fn mono(stereo: &[f32]) -> Vec<f32> {
    stereo.as_chunks::<2>().0.iter().map(|f| (f[0] + f[1]) * 0.5).collect()
}

/// The look that should tell of a hit of drum `c` at `at` seconds: the
/// first that ends that drum's `DELAY` after it or later.
fn look_of(at: f64, c: usize, rate: u32) -> usize {
    let hop = (rate as f64 * PACE).round();
    (((at + DELAY[c]) * rate as f64 / hop).ceil() as usize).saturating_sub(1)
}

/// What each look of a made-up piece should be taken for, heard at
/// `rate` samples a second.
fn marks(clip: &kit::Clip, looks: usize, rate: u32) -> Vec<[u8; 3]> {
    let mut marks = vec![[NO; 3]; looks];
    for c in 0..3 {
        let mut either = |f: usize, before: usize, after: usize| {
            for m in marks.iter_mut().take(f + after + 1).skip(f.saturating_sub(before)) {
                m[c] = EITHER;
            }
        };
        for &at in &clip.unsure[c] {
            either(look_of(at, c, rate), 1, 2);
        }
        for &(at, vel) in &clip.hits[c] {
            let soft = vel < super::band::FIRM;
            either(look_of(at, c, rate), 1, if soft { 2 } else { 1 });
        }
        for &(at, vel) in &clip.hits[c] {
            let f = look_of(at, c, rate);
            if vel >= super::band::FIRM && f < looks {
                marks[f][c] = YES;
            }
        }
    }
    marks
}

/// A piece to learn from or be tried on.
struct Lesson {
    looks: Vec<Frame>,
    marks: Vec<[u8; 3]>,
}

/// The sample rate piece `seed` is heard at: one in three as a device
/// running at 44.1 kHz would have it.
fn rate_of(seed: u32) -> u32 {
    if seed.is_multiple_of(3) { 44_100 } else { RATE }
}

fn lesson(seed: u32) -> (Lesson, kit::Clip) {
    let clip = kit::clip(seed);
    let rate = rate_of(seed);
    let mut audio = Vec::new();
    Resampler::new(RATE, rate).process(&clip.audio, &mut audio);
    let looks = looks(&super::teach::one_channel(&audio, rate), rate);
    let marks = marks(&clip, looks.len(), rate);
    (Lesson { looks, marks }, clip)
}

fn show(lesson: &Lesson, f: usize, out: &mut [f32]) {
    gather(|lag| f.checked_sub(lag).map(|i| &lesson.looks[i]), out);
}

// ---- the net, learning ---------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / 16_777_216.0
    }
}

fn fresh(sizes: &[usize], rng: &mut Rng) -> Net {
    let layers = sizes.windows(2).map(|pair| {
        let (ins, outs) = (pair[0], pair[1]);
        let scale = (6.0 / ins as f32).sqrt();
        Layer {
            ins,
            outs,
            weights: (0..ins * outs).map(|_| (rng.unit() * 2.0 - 1.0) * scale).collect(),
            bias: vec![0.0; outs],
        }
    });
    Net(layers.collect())
}

/// A net's worth of numbers: what to change each weight by, and so on.
#[derive(Clone)]
struct Like(Vec<(Vec<f32>, Vec<f32>)>);

impl Like {
    fn of(net: &Net) -> Self {
        Self(
            net.0
                .iter()
                .map(|l| (vec![0.0; l.weights.len()], vec![0.0; l.bias.len()]))
                .collect(),
        )
    }

    fn clear(&mut self) {
        for (w, b) in &mut self.0 {
            w.fill(0.0);
            b.fill(0.0);
        }
    }
}

/// Show the net one look and what it should have made of it; add to `grad`
/// how each weight should change. Returns how wrong it was.
fn learn(
    net: &Net,
    input: &[f32],
    marks: [u8; 3],
    acts: &mut [Vec<f32>],
    deltas: &mut [Vec<f32>; 2],
    grad: &mut Like,
) -> f32 {
    acts[0].clear();
    acts[0].extend_from_slice(input);
    for (i, layer) in net.0.iter().enumerate() {
        let last = i + 1 == net.0.len();
        let (before, after) = acts.split_at_mut(i + 1);
        let (from, to) = (&before[i], &mut after[0]);
        to.clear();
        for (row, bias) in layer.weights.chunks_exact(layer.ins).zip(&layer.bias) {
            let sum: f32 = row.iter().zip(from.iter()).map(|(w, x)| w * x).sum::<f32>() + bias;
            to.push(if last { sum } else { sum.max(0.0) });
        }
    }
    let mut loss = 0.0;
    let (delta, spare) = deltas.split_at_mut(1);
    let (mut delta, mut spare) = (&mut delta[0], &mut spare[0]);
    delta.clear();
    for (c, &z) in acts[net.0.len()].iter().enumerate() {
        let p = 1.0 / (1.0 + (-z).exp());
        let (want, weight) = match marks[c] {
            YES => (1.0, DEAR),
            NO => (0.0, 1.0),
            _ => (0.0, 0.0),
        };
        let off = if want > 0.5 {
            -(p.max(1e-7)).ln()
        } else {
            -((1.0 - p).max(1e-7)).ln()
        };
        loss += off * weight;
        delta.push((p - want) * weight);
    }
    for (i, layer) in net.0.iter().enumerate().rev() {
        let from = &acts[i];
        let (gw, gb) = &mut grad.0[i];
        for ((o, d), row) in delta.iter().enumerate().zip(gw.chunks_exact_mut(layer.ins)) {
            if *d == 0.0 {
                continue;
            }
            gb[o] += d;
            for (g, x) in row.iter_mut().zip(from.iter()) {
                *g += d * x;
            }
        }
        if i > 0 {
            spare.clear();
            spare.resize(layer.ins, 0.0);
            for (d, row) in delta.iter().zip(layer.weights.chunks_exact(layer.ins)) {
                if *d == 0.0 {
                    continue;
                }
                for (s, w) in spare.iter_mut().zip(row) {
                    *s += d * w;
                }
            }
            for (s, x) in spare.iter_mut().zip(from.iter()) {
                if *x <= 0.0 {
                    *s = 0.0;
                }
            }
            (delta, spare) = (spare, delta);
        }
    }
    loss
}

/// Teach a net of `sizes` on `lessons`, `rounds` times over.
fn teach(lessons: &[Lesson], sizes: &[usize], rounds: usize) -> Net {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    // Every look of every lesson, to be gone through in a new order each
    // round.
    let mut order: Vec<(u32, u32)> = lessons
        .iter()
        .enumerate()
        .flat_map(|(l, lesson)| (0..lesson.looks.len()).map(move |f| (l as u32, f as u32)))
        .collect();

    // What each input usually reads and how far it strays, so the net is
    // shown them all on one scale (folded into its first layer at the end).
    let (mut mean, mut dev) = (vec![0.0f64; INPUTS], vec![0.0f64; INPUTS]);
    let mut input = vec![0.0f32; INPUTS];
    let sample: Vec<(u32, u32)> = (0..20_000)
        .map(|_| order[(rng.next() % order.len() as u64) as usize])
        .collect();
    for &(l, f) in &sample {
        show(&lessons[l as usize], f as usize, &mut input);
        for (i, x) in input.iter().enumerate() {
            mean[i] += *x as f64;
            dev[i] += (*x as f64).powi(2);
        }
    }
    let count = sample.len() as f64;
    let mean: Vec<f32> = mean.iter().map(|m| (m / count) as f32).collect();
    let dev: Vec<f32> = dev
        .iter()
        .zip(&mean)
        .map(|(d, m)| ((d / count - (*m as f64).powi(2)).max(1e-4).sqrt()) as f32)
        .collect();

    let mut net = fresh(sizes, &mut rng);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut grads = vec![Like::of(&net); threads];
    let (mut first, mut second) = (Like::of(&net), Like::of(&net));
    const BATCH: usize = 1024;
    let steps = rounds * order.len().div_ceil(BATCH);
    let mut step = 0usize;
    for round in 0..rounds {
        for i in (1..order.len()).rev() {
            order.swap(i, (rng.next() % (i as u64 + 1)) as usize);
        }
        let mut wrong = 0.0f64;
        for batch in order.chunks(BATCH) {
            let share = batch.len().div_ceil(threads);
            let (net_now, mean, dev) = (&net, &mean, &dev);
            let loss: f32 = std::thread::scope(|scope| {
                let workers: Vec<_> = batch
                    .chunks(share)
                    .zip(grads.iter_mut())
                    .map(|(part, grad)| {
                        scope.spawn(move || {
                            grad.clear();
                            let mut input = vec![0.0f32; INPUTS];
                            let mut acts = vec![Vec::new(); net_now.0.len() + 1];
                            let mut deltas = [Vec::new(), Vec::new()];
                            let mut loss = 0.0;
                            for &(l, f) in part {
                                let lesson = &lessons[l as usize];
                                show(lesson, f as usize, &mut input);
                                for ((x, m), d) in input.iter_mut().zip(mean).zip(dev) {
                                    *x = (*x - m) / d;
                                }
                                loss += learn(net_now, &input, lesson.marks[f as usize], &mut acts, &mut deltas, grad);
                            }
                            loss
                        })
                    })
                    .collect();
                workers.into_iter().map(|w| w.join().expect("a worker")).sum()
            });
            wrong += loss as f64;
            // Adam: each weight moves by how it should change, as that has
            // lately gone, over how much that has lately varied; faster at
            // first, slower toward the end.
            step += 1;
            let through = step as f32 / steps as f32;
            let rate = 2e-3 * (0.02 + 0.98 * 0.5 * (1.0 + (std::f32::consts::PI * through).cos()));
            let (b1, b2) = (0.9f32, 0.999f32);
            let fix = (1.0 - b2.powi(step as i32)).sqrt() / (1.0 - b1.powi(step as i32));
            let used = batch.chunks(share).count();
            for (l, layer) in net.0.iter_mut().enumerate() {
                for part in 0..2 {
                    let weights = if part == 0 { &mut layer.weights } else { &mut layer.bias };
                    let (m, v) = if part == 0 {
                        (&mut first.0[l].0, &mut second.0[l].0)
                    } else {
                        (&mut first.0[l].1, &mut second.0[l].1)
                    };
                    for (i, w) in weights.iter_mut().enumerate() {
                        let g: f32 = grads[..used]
                            .iter()
                            .map(|grad| if part == 0 { grad.0[l].0[i] } else { grad.0[l].1[i] })
                            .sum::<f32>()
                            / batch.len() as f32;
                        m[i] = b1 * m[i] + (1.0 - b1) * g;
                        v[i] = b2 * v[i] + (1.0 - b2) * g * g;
                        *w -= rate * fix * m[i] / (v[i].sqrt() + 1e-8);
                    }
                }
            }
        }
        println!(
            "round {:2}: wrong by {:.4} a look",
            round + 1,
            wrong / order.len() as f64
        );
    }

    // Fold the scale of the inputs into the first layer.
    let layer = &mut net.0[0];
    for (row, bias) in layer.weights.chunks_exact_mut(layer.ins).zip(&mut layer.bias) {
        for ((w, m), d) in row.iter_mut().zip(&mean).zip(&dev) {
            *w /= d;
            *bias -= *w * m;
        }
    }
    net
}

// ---- how well it learned ----------------------------------------------------------

/// What the net makes of every look.
fn tell(net: &Net, looks: &[Frame]) -> Vec<[f32; 3]> {
    let mut input = vec![0.0f32; INPUTS];
    let mut work = [Vec::new(), Vec::new()];
    (0..looks.len())
        .map(|f| {
            gather(|lag| f.checked_sub(lag).map(|i| &looks[i]), &mut input);
            net.run(&input, &mut work)
        })
        .collect()
}

/// When drum `c` was struck, going by what the net made of each look and
/// how `sure` it has to be: as [`super::drums::Drums::hear`] tells it.
fn struck(likely: &[[f32; 3]], c: usize, sure: f32, rate: u32) -> Vec<f64> {
    let hop = (rate as f64 * PACE).round();
    let dt = (hop / rate as f64) as f32;
    let mut since = f32::MAX;
    let mut hits = Vec::new();
    for (f, l) in likely.iter().enumerate() {
        since += dt;
        if l[c] >= sure && since >= APART[c] {
            since = 0.0;
            hits.push((f + 1) as f64 * hop / rate as f64);
        }
    }
    hits
}

const SURE: [f32; 7] = [0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8];

/// A set of pieces: what the net made of each, and what was struck in it
/// (each drum's hits, and what is forgiven).
/// A piece the net was tried on: the kind it is, what the net made of it,
/// its hits, and what is forgiven.
type TriedPiece = (String, Vec<[f32; 3]>, [Vec<(f64, f32)>; 3], [Vec<f64>; 3]);

struct Tried {
    name: &'static str,
    pieces: Vec<TriedPiece>,
    /// The sample rate each was heard at.
    rates: Vec<u32>,
}

impl Tried {
    /// The score of the pieces of one `kind`, or of all.
    fn score_of(&self, kind: Option<&str>, c: usize, sure: f32) -> Onsets {
        let each: Vec<Onsets> = self
            .pieces
            .iter()
            .zip(&self.rates)
            .filter(|(piece, _)| kind.is_none_or(|k| k == piece.0))
            .map(|((_, likely, hits, forgiven), &rate)| {
                judge::onsets(&hits[c], &forgiven[c], &struck(likely, c, sure, rate))
            })
            .collect();
        real::together(&each)
    }

    fn score(&self, c: usize, sure: f32) -> Onsets {
        self.score_of(None, c, sure)
    }

    /// Kind by kind, at one measure of sureness.
    fn print_kinds(&self, sure: f32) {
        let mut kinds: Vec<&str> = self.pieces.iter().map(|p| p.0.as_str()).collect();
        kinds.sort();
        kinds.dedup();
        for kind in kinds {
            let cells: Vec<String> = (0..3)
                .map(|c| {
                    let o = self.score_of(Some(kind), c, sure);
                    if o.firm == 0 {
                        format!("{:>20}", format!("none, {} heard", o.matched + o.stray))
                    } else {
                        format!(
                            "{:4.1} ({:3.0}/{:3.0}) {:4}",
                            100.0 * o.f1(),
                            100.0 * o.recall(),
                            100.0 * o.precision(),
                            o.firm
                        )
                    }
                })
                .collect();
            println!("    {kind:32} {}", cells.join(" | "));
        }
    }

    fn print(&self) {
        println!(
            "{} ({} pieces): F, and (heard/right as %), by how sure the net has to be",
            self.name,
            self.pieces.len()
        );
        for (c, drum) in ["kick", "snare", "hat"].iter().enumerate() {
            let mut row = format!("  {drum:5}");
            let mut lag = (0.0, 0.0);
            for sure in SURE {
                let o = self.score(c, sure);
                row += &format!(
                    "  {sure:.1}: {:4.1} ({:2.0}/{:2.0})",
                    100.0 * o.f1(),
                    100.0 * o.recall(),
                    100.0 * o.precision()
                );
                if sure == 0.5 {
                    lag = (o.lag, o.spread);
                }
            }
            println!("{row}  told {:+.0}~{:.0} ms after", lag.0, lag.1);
        }
        if std::env::var("BUTTERCANDY_EACH").is_ok() {
            self.print_kinds(0.5);
        }
    }
}

fn number<T: std::str::FromStr>(name: &str, or: T) -> T {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}

/// Try a net on made-up pieces it was not taught on, and on the real
/// recordings that are there.
fn try_out(net: &Net) {
    let seeds: Vec<u32> = (0..48).map(|i| 1_000_000 + i).collect();
    let made = Tried {
        name: "made up",
        pieces: real::each(&seeds, |&seed| {
            let (lesson, clip) = lesson(seed);
            (clip.kind.to_string(), tell(net, &lesson.looks), clip.hits, clip.unsure)
        }),
        rates: seeds.iter().map(|&seed| rate_of(seed)).collect(),
    };
    made.print();
    for set in real::SETS {
        let pieces = real::pieces(set);
        if pieces.is_empty() {
            continue;
        }
        let tried = Tried {
            name: set,
            pieces: real::each(&pieces, |piece| {
                let track = piece.track().unwrap_or_else(|e| panic!("{}: {e}", piece.name));
                let t = track.truth;
                let other = [t.other.clone(), t.other.clone(), t.other];
                // (IDMT's recordings are of three kinds of kit; MDB's are
                // each their own.)
                let whole = set != "idmt" || std::env::var("BUTTERCANDY_EACH").is_ok_and(|each| each == "2");
                let kind = if whole {
                    &piece.name
                } else {
                    piece.name.split('_').next().unwrap_or_default()
                };
                (
                    kind.to_string(),
                    tell(net, &looks(&mono(&track.audio), RATE)),
                    [t.kicks, t.snares, t.hats],
                    other,
                )
            }),
            rates: vec![RATE; pieces.len()],
        };
        tried.print();
    }
}

#[test]
#[ignore = "teaches the drum net anew: minutes of every core"]
fn teach_the_drums() {
    let clips: u32 = number("BUTTERCANDY_CLIPS", 2400);
    let rounds: usize = number("BUTTERCANDY_ROUNDS", 6);
    let hidden = std::env::var("BUTTERCANDY_NET").unwrap_or_else(|_| "128,64".into());
    let mut sizes = vec![INPUTS];
    sizes.extend(hidden.split(',').filter_map(|n| n.parse::<usize>().ok()));
    sizes.push(3);

    let first: u32 = number("BUTTERCANDY_FIRST", 0);
    let seeds: Vec<u32> = (first..first + clips).collect();
    let lessons: Vec<Lesson> = real::each(&seeds, |&seed| lesson(seed).0);
    let looks: usize = lessons.iter().map(|l| l.looks.len()).sum();
    let yes: [usize; 3] =
        std::array::from_fn(|c| lessons.iter().flat_map(|l| &l.marks).filter(|m| m[c] == YES).count());
    println!(
        "{clips} pieces, {:.0} minutes, {looks} looks; kicks {}, snares {}, hats {}; a net of {sizes:?}",
        looks as f64 * PACE / 60.0,
        yes[0],
        yes[1],
        yes[2]
    );
    let net = teach(&lessons, &sizes, rounds);
    try_out(&net);
    if number("BUTTERCANDY_KEEP", 1) != 0 {
        // (Or to wherever `BUTTERCANDY_NET_OUT` says, to try one out.)
        let path = std::env::var("BUTTERCANDY_NET_OUT")
            .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/src/audio/drums.bin").into());
        std::fs::write(&path, net.write()).expect("drums.bin written");
        println!("wrote {path}");
    }
}

/// Writes the made-up pieces out for `teach/teach_drums.py`, which
/// teaches the net on them together with recordings whose hits are known:
/// each piece's looks (a `.frames` file, see teach.rs) and beside it what
/// each look should be taken for (`.marks`: three bytes a look, one for
/// each drum; 0 no, 1 yes, 2 either). `BUTTERCANDY_TO` names the folder,
/// `BUTTERCANDY_CLIPS` and `BUTTERCANDY_FIRST` the pieces, as above, and
/// `BUTTERCANDY_CAPTURE` what they are heard through (teach.rs).
#[test]
#[ignore = "writes what the nets are taught on; needs BUTTERCANDY_TO"]
fn write_made_up_lessons() {
    let to = std::path::PathBuf::from(std::env::var("BUTTERCANDY_TO").expect("BUTTERCANDY_TO names a folder"));
    super::teach::stamped(&to);
    std::fs::create_dir_all(&to).expect("a folder to write to");
    let first: u32 = number("BUTTERCANDY_FIRST", 0);
    let seeds: Vec<u32> = (first..first + number("BUTTERCANDY_CLIPS", 2400)).collect();
    real::each(&seeds, |&seed| {
        let (lesson, _) = lesson(seed);
        let frames = super::teach::frames_written(&lesson.looks, rate_of(seed));
        std::fs::write(to.join(format!("{seed:05}.frames")), frames).expect("written");
        std::fs::write(to.join(format!("{seed:05}.marks")), lesson.marks.concat()).expect("written");
    });
    println!("{} pieces written to {}", seeds.len(), to.display());
}

#[test]
#[ignore = "a measurement, not a check"]
fn try_the_drum_net() {
    try_out(&Net::taught());
}

#[test]
fn a_net_learns() {
    // Three inputs; the drum is "struck" when the first is larger than
    // the second. A small net learns that from a few thousand looks.
    let mut rng = Rng(77);
    let mut net = fresh(&[3, 8, 3], &mut rng);
    let mut grad = Like::of(&net);
    let mut acts = vec![Vec::new(); 3];
    let mut deltas = [Vec::new(), Vec::new()];
    let case = |rng: &mut Rng| {
        let x = [rng.unit(), rng.unit(), rng.unit()];
        let mark = if x[0] > x[1] { YES } else { NO };
        (x, [mark, NO, EITHER])
    };
    for _ in 0..4000 {
        grad.clear();
        for _ in 0..16 {
            let (x, marks) = case(&mut rng);
            learn(&net, &x, marks, &mut acts, &mut deltas, &mut grad);
        }
        for (layer, (gw, gb)) in net.0.iter_mut().zip(&grad.0) {
            for (w, g) in layer.weights.iter_mut().zip(gw) {
                *w -= 0.05 * g / 16.0;
            }
            for (b, g) in layer.bias.iter_mut().zip(gb) {
                *b -= 0.05 * g / 16.0;
            }
        }
    }
    let mut work = [Vec::new(), Vec::new()];
    let mut right = 0;
    for _ in 0..500 {
        let (x, marks) = case(&mut rng);
        let said = net.run(&x, &mut work);
        right += ((said[0] > 0.5) == (marks[0] == YES)) as usize;
        assert!(said[1] < 0.5);
    }
    assert!(right > 450, "{right} of 500");
}

#[test]
fn looks_are_marked_a_moment_after_their_hits() {
    // A snare at 1 s is told by the look that ends 22 ms after it or
    // later: at 5 ms a look, the 205th (counting from none).
    assert_eq!(look_of(1.0, 1, RATE), 204);
    assert_eq!(look_of(0.0, 1, RATE), 4);
    assert_eq!(look_of(1.0, 0, RATE), 204);
    let clip = kit::Clip {
        kind: "drums alone",
        audio: Vec::new(),
        hits: [vec![], vec![(1.0, 1.0), (2.0, 0.2)], vec![]],
        unsure: [vec![], vec![], vec![1.5]],
    };
    let marks = marks(&clip, 600, RATE);
    assert_eq!(
        [marks[203][1], marks[204][1], marks[205][1], marks[206][1]],
        [EITHER, YES, EITHER, NO]
    );
    // (A soft hit, and what may be taken for the drum or not, are neither
    // right nor wrong.)
    assert!(marks[403..=406].iter().all(|m| m[1] == EITHER) && marks[407][1] == NO);
    assert!(marks[303..=306].iter().all(|m| m[2] == EITHER) && marks[302][2] == NO);
}

/// What each drum's hits look like to the net, band by band, in made-up
/// pieces and in real ones: where the made-up kits are unlike real ones,
/// it shows here.
#[test]
#[ignore = "a measurement, not a check"]
fn what_hits_look_like() {
    use super::drums::{LONG, SHORT};
    type Hits = [Vec<(f64, f32)>; 3];
    let profile = |name: &str, pieces: &[(Vec<Frame>, Hits)]| {
        println!(
            "{name}: the short look's bands at a hit's look, less what they were 20 ms before it (x10); then the long look's the same way; then the short look itself"
        );
        for (c, drum) in ["kick", "snare", "hat"].iter().enumerate() {
            let (mut rise, mut long, mut level) = ([0.0f64; SHORT], [0.0f64; LONG], [0.0f64; SHORT]);
            let mut count = 0.0f64;
            for (looks, hits) in pieces {
                for (i, &(at, vel)) in hits[c].iter().enumerate() {
                    // Hits with nothing else struck within 60 ms: of this
                    // drum (before it) or of another.
                    let alone = hits.iter().enumerate().all(|(o, other)| {
                        other
                            .iter()
                            .enumerate()
                            .all(|(j, h)| (o == c && j == i) || (h.0 - at).abs() > 0.06)
                    });
                    let f = look_of(at, c, RATE);
                    if !alone || vel < super::band::FIRM || f < 4 || f >= looks.len() {
                        continue;
                    }
                    for b in 0..SHORT {
                        rise[b] += (looks[f].short[b] - looks[f - 4].short[b]) as f64;
                        level[b] += looks[f].short[b] as f64;
                    }
                    for b in 0..LONG {
                        long[b] += (looks[f].long[b] - looks[f - 4].long[b]) as f64;
                    }
                    count += 1.0;
                }
            }
            let row = |v: &[f64]| {
                v.iter()
                    .map(|x| format!("{:3.0}", 10.0 * x / count.max(1.0)))
                    .collect::<Vec<_>>()
                    .join("")
            };
            println!(
                "  {drum:5} {count:5.0} alone | {} | {} | {}",
                row(&rise),
                row(&long),
                row(&level)
            );
        }
    };
    let seeds: Vec<u32> = (0..400).collect();
    let made: Vec<(Vec<Frame>, Hits)> = real::each(&seeds, |&seed| {
        let (lesson, clip) = lesson(seed);
        (clip.kind == "drums alone" && rate_of(seed) == RATE).then_some((lesson.looks, clip.hits))
    })
    .into_iter()
    .flatten()
    .collect();
    profile("made up, drums alone", &made);
    for set in real::SETS {
        let pieces = real::pieces(set);
        let real = real::each(&pieces, |piece| {
            let track = piece.track().unwrap_or_else(|e| panic!("{}: {e}", piece.name));
            let t = track.truth;
            (looks(&mono(&track.audio), RATE), [t.kicks, t.snares, t.hats])
        });
        profile(set, &real);
    }
}

/// What the net makes of one real recording (`BUTTERCANDY_PIECE`, of
/// `BUTTERCANDY_SETS`), hit by hit: the most it says for each drum within
/// 40 ms after each marked hit, and what that hit looks like.
#[test]
#[ignore = "a measurement, not a check"]
fn what_the_net_makes_of() {
    let set = std::env::var("BUTTERCANDY_SETS").unwrap_or_else(|_| "mdb-drums".into());
    let name = std::env::var("BUTTERCANDY_PIECE").unwrap_or_default();
    let set: &'static str = real::SETS.iter().find(|s| **s == set).expect("a set");
    let pieces = real::pieces(set);
    let piece = pieces.iter().find(|p| p.name == name).expect("a piece of that name");
    let track = piece.track().expect("its sound");
    let looks = looks(&mono(&track.audio), RATE);
    let likely = tell(&Net::taught(), &looks);
    let t = &track.truth;
    let peak = track.audio.iter().fold(0.0f32, |p, x| p.max(x.abs()));
    println!("{name}: {:.1} s, peaks at {peak:.3}", t.seconds);
    for (c, (drum, hits)) in [("kick", &t.kicks), ("snare", &t.snares), ("hat", &t.hats)]
        .iter()
        .enumerate()
    {
        for &(at, vel) in hits.iter().take(number("BUTTERCANDY_HITS", 8)) {
            let f = look_of(at, c, RATE).min(looks.len() - 1);
            let most: Vec<String> = (0..3)
                .map(|k| {
                    let from = look_of(at, k, RATE).saturating_sub(3);
                    let m = likely[from.min(likely.len() - 1)..(from + 9).min(likely.len())]
                        .iter()
                        .map(|l| l[k])
                        .fold(0.0, f32::max);
                    format!("{m:.2}")
                })
                .collect();
            let row = |v: &[f32]| v.iter().map(|x| format!("{:3.0}", 10.0 * x)).collect::<String>();
            println!(
                "{drum:5} at {at:7.3} ({vel:.1}): says {} | now {} | 30 ms before {} | long {}",
                most.join(" "),
                row(&looks[f].short),
                row(&looks[f.saturating_sub(6)].short),
                row(&looks[f].long)
            );
        }
    }
}
