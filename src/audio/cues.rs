//! Cues for the mind: ten numbers made twice a second from the looks it is
//! shown, of what it does not see for itself when one song gives way to
//! another with no silence between (the plan's R-c3; not yet taught, so
//! for now only measured).
//!
//! - **Whether the beat carries on** (five). The new sound, two values a
//!   look (its halves), is an onset curve at forty a second. A period is
//!   fitted to it from eight seconds back to two and a half (the best peak
//!   of its likeness to itself from 0.3 to 1 s, between samples where it
//!   falls between), and a comb at that period finds its phase there and
//!   in the newest two and a half seconds. How far the newest phase is
//!   from the old one continued is given as a cosine and a sine, weighed
//!   by how plain both combs are; then how plain each comb is (its best
//!   phase against its mean), and the period of the newest three seconds
//!   against that of the six before them. A song that goes on, or two
//!   mixed beat to beat, keeps the phase; a cut lands anywhere.
//! - **Whether the key holds** (three). The twelve notes of the newest
//!   four seconds against those of the half minute before them: how alike
//!   as they are, how alike at the best of the eleven other shifts (a
//!   song that changes key scores high there; a new song often at
//!   neither), and how far the notes moved from the four seconds before.
//! - **Whether the sound holds, loudness set aside** (two). Each look's
//!   spectrum in bels about its own mean, so that turning the music up or
//!   down moves nothing: the newest three seconds against the half minute
//!   before them, as a cosine distance, and the change in its tilt.
//!
//! They are of the looks alone: never the hits or the measures, which are
//! weighed against what the analyzer heard before (`mind.rs` says why).
//! And they are of the looks as the mind is shown them, through the app's
//! hearing gate (`Gate` in analysis.rs), so that what it is taught on and
//! what it is shown are one thing (`cues_are_of_the_looks_alone`).
//! `teach/` will make the same numbers for the teaching.

use super::looks::{A_SECOND, BANDS, CLASSES, EARLY, FLUX, HITS, Look, WIDTH};

/// How many cues there are, and their names (as the sums outside name
/// them).
pub const CUES: usize = 10;
pub const NAMES: [&str; CUES] = [
    "beat_cos",
    "beat_sin",
    "comb_before",
    "comb_after",
    "period_ratio",
    "key_same",
    "key_shifted",
    "key_flux",
    "sound_cos",
    "sound_tilt",
];

/// How many of the last looks the cues are made from: the half minute
/// the key and the sound are held against, and the four seconds after.
const KEPT: usize = 34 * A_SECOND;
/// The onset curve: two values a look, forty a second.
const ONSETS: usize = 2 * A_SECOND;
/// The beat is fitted from eight seconds back to the newest two and a
/// half, and looked for in those.
const FITTED: usize = 8 * ONSETS;
const NEWEST: usize = 5 * ONSETS / 2;
/// The periods looked for, in onset samples (0.3 s to 1 s), and how few
/// samples are too few to fit one to (1.5 s).
const SHORTEST: usize = 12;
const LONGEST: usize = 40;
const TOO_FEW: usize = 60;
/// How far apart the comb's phases are tried (onset samples).
const STEP: f64 = 0.5;
/// The period now (the newest three seconds) against before (the six
/// before those).
const NOW: usize = 3 * ONSETS;
const BEFORE: usize = 6 * ONSETS;
/// How plain a comb can be told to be (its best phase against its mean),
/// and how far the period may be said to have moved (octaves).
const PLAINEST: f64 = 8.0;
const MOVED: f64 = 1.5;
/// The key: the newest four seconds, against the half minute before
/// them; made once there are twelve seconds to go by.
const KEY_NEW: usize = 4 * A_SECOND;
const KEY_FIRST: usize = 12 * A_SECOND;
/// The sound: the newest three seconds against the half minute before
/// them; made once there are ten seconds to go by.
const SOUND_NEW: usize = 3 * A_SECOND;
const SOUND_FIRST: usize = 10 * A_SECOND;
const HALF_MINUTE: usize = 30 * A_SECOND;

/// What is kept of a look: its onset halves, its twelve notes, and its
/// spectrum in bels (natural log) about its own mean.
#[derive(Clone, Copy)]
struct Kept {
    onsets: [f64; 2],
    notes: [f64; 12],
    sound: [f64; BANDS],
}

impl Kept {
    fn of(look: &Look) -> Self {
        // (Out of the whole look's new sound, the first half's: the two
        // halves' powers add up to the look's, looks.rs.)
        let early: f64 = look[EARLY..WIDTH].iter().map(|&x| x as f64).sum();
        let late: f64 = look[FLUX..HITS]
            .iter()
            .zip(&look[EARLY..WIDTH])
            .map(|(&all, &first)| (all as f64 * all as f64 - first as f64 * first as f64).max(0.0).sqrt())
            .sum();
        let mut sound: [f64; BANDS] = std::array::from_fn(|b| (look[b] as f64 + 1e-10).ln());
        let mean = sound.iter().sum::<f64>() / BANDS as f64;
        for x in &mut sound {
            *x -= mean;
        }
        Self {
            onsets: [early.max(0.0).sqrt(), late.sqrt()],
            notes: std::array::from_fn(|c| look[CLASSES + c] as f64),
            sound,
        }
    }
}

/// The cues, made from the looks shown so far (a ring of the last
/// `KEPT`).
pub struct Cues {
    kept: Vec<Kept>,
    seen: usize,
}

impl Cues {
    pub fn new() -> Self {
        Self {
            kept: Vec::with_capacity(KEPT),
            seen: 0,
        }
    }

    /// Begin again from nothing, as the mind does.
    pub fn begin_again(&mut self) {
        self.kept.clear();
        self.seen = 0;
    }

    /// Take in a look shown to the mind.
    pub fn see(&mut self, look: &Look) {
        let kept = Kept::of(look);
        if self.kept.len() < KEPT {
            self.kept.push(kept);
        } else {
            self.kept[self.seen % KEPT] = kept;
        }
        self.seen += 1;
    }

    /// The cues now.
    pub fn now(&self) -> [f32; CUES] {
        let n = self.kept.len();
        let first = if n < KEPT { 0 } else { self.seen % KEPT };
        let ordered: Vec<Kept> = (0..n).map(|i| self.kept[(first + i) % n]).collect();
        made(&ordered)
    }
}

impl Default for Cues {
    fn default() -> Self {
        Self::new()
    }
}

/// The cues of these looks (oldest first), as `Cues` makes them having
/// been shown just these.
pub fn of(looks: &[Look]) -> [f32; CUES] {
    let from = looks.len().saturating_sub(KEPT);
    let kept: Vec<Kept> = looks[from..].iter().map(Kept::of).collect();
    made(&kept)
}

/// The cues of what was kept of the last looks, oldest first. Where
/// there is too little to go by, each is what it is where nothing
/// changes.
fn made(kept: &[Kept]) -> [f32; CUES] {
    let mut out = [0.0f64; CUES];
    out[5] = 1.0;
    let n = kept.len();
    // Whether the beat carries on.
    let onsets: Vec<f64> = kept.iter().flat_map(|k| k.onsets).collect();
    let m = onsets.len();
    if m >= FITTED {
        let old = &onsets[m - FITTED..m - NEWEST];
        let new = &onsets[m - NEWEST..];
        if let Some(p) = period(old) {
            let before = comb(old, p);
            let after = comb(new, p);
            if let (Some((then, plain_then)), Some((now, plain_now))) = (before, after) {
                // (The phases from where each stretch begins.)
                let then = (m - FITTED) as f64 + then;
                let now = (m - NEWEST) as f64 + now;
                let off = ((now - then) / p).rem_euclid(1.0);
                let off = if off >= 0.5 { off - 1.0 } else { off };
                let weight = (plain_then.min(plain_now) - 1.0).clamp(0.0, 1.0);
                let turn = std::f64::consts::TAU * off;
                out[0] = turn.cos() * weight;
                out[1] = turn.sin() * weight;
            }
            let plain = |c: Option<(f64, f64)>| c.map_or(0.0, |(_, s)| s.clamp(1.0, PLAINEST).log2());
            out[2] = plain(before);
            out[3] = plain(after);
        }
        if let (Some(now), Some(before)) = (
            period(&onsets[m - NOW..]),
            period(&onsets[m.saturating_sub(NOW + BEFORE)..m - NOW]),
        ) {
            out[4] = (now / before).log2().clamp(-MOVED, MOVED);
        }
    }
    // Whether the key holds.
    if n >= KEY_FIRST {
        let mean = |from: usize, to: usize| -> [f64; 12] {
            let mut sum = [0.0; 12];
            for k in &kept[from..to] {
                for (s, x) in sum.iter_mut().zip(&k.notes) {
                    *s += x;
                }
            }
            sum.map(|s| s / (to - from) as f64)
        };
        let newest = mean(n - KEY_NEW, n);
        let held = mean(n.saturating_sub(KEY_NEW + HALF_MINUTE), n - KEY_NEW);
        let last = mean(n - 2 * KEY_NEW, n - KEY_NEW);
        out[5] = alike(&newest, &held, 0);
        out[6] = (1..12)
            .map(|shift| alike(&newest, &held, shift))
            .fold(f64::MIN, f64::max);
        let share = |v: &[f64; 12]| {
            let all = v.iter().sum::<f64>() + 1e-12;
            v.map(|x| x / all)
        };
        let (a, b) = (share(&newest), share(&last));
        out[7] = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).sum();
    }
    // Whether the sound holds, loudness set aside.
    if n >= SOUND_FIRST {
        let mean = |from: usize, to: usize| -> [f64; BANDS] {
            let mut sum = [0.0; BANDS];
            for k in &kept[from..to] {
                for (s, x) in sum.iter_mut().zip(&k.sound) {
                    *s += x;
                }
            }
            sum.map(|s| s / (to - from) as f64)
        };
        let newest = mean(n - SOUND_NEW, n);
        let held = mean(n.saturating_sub(SOUND_NEW + HALF_MINUTE), n - SOUND_NEW);
        let dot = |a: &[f64; BANDS], b: &[f64; BANDS]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        out[8] = 1.0 - dot(&newest, &held) / ((dot(&newest, &newest) * dot(&held, &held)).sqrt() + 1e-12);
        let tilt = |v: &[f64; BANDS]| {
            let x = |b: usize| b as f64 - (BANDS - 1) as f64 / 2.0;
            (0..BANDS).map(|b| x(b) * v[b]).sum::<f64>() / (0..BANDS).map(|b| x(b) * x(b)).sum::<f64>()
        };
        out[9] = tilt(&newest) - tilt(&held);
    }
    out.map(|x| x as f32)
}

/// How alike two profiles of the twelve notes are (their correlation),
/// the first turned `shift` notes up.
fn alike(a: &[f64; 12], b: &[f64; 12], shift: usize) -> f64 {
    let even = |v: &[f64; 12]| {
        let mean = v.iter().sum::<f64>() / 12.0;
        let spread = (v.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / 12.0).sqrt();
        v.map(|x| (x - mean) / (spread + 1e-12))
    };
    let (a, b) = (even(a), even(b));
    (0..12).map(|i| a[(i + 12 - shift) % 12] * b[i]).sum::<f64>() / 12.0
}

/// The period of an onset curve, in samples: where it is most like itself
/// from `SHORTEST` to `LONGEST` samples later, between samples where the
/// best falls between. None where there is too little, or nothing moves.
fn period(curve: &[f64]) -> Option<f64> {
    let n = curve.len();
    if n < TOO_FEW {
        return None;
    }
    let mean = curve.iter().sum::<f64>() / n as f64;
    let about: Vec<f64> = curve.iter().map(|x| x - mean).collect();
    if (about.iter().map(|x| x * x).sum::<f64>() / n as f64).sqrt() < 1e-9 {
        return None;
    }
    let like = |lag: usize| about[lag..].iter().zip(&about).map(|(x, y)| x * y).sum::<f64>();
    let all = like(0) + 1e-12;
    let r = |lag: usize| like(lag) / all;
    let mut best = SHORTEST;
    for lag in SHORTEST + 1..=LONGEST {
        if r(lag) > r(best) {
            best = lag;
        }
    }
    let mut at = best as f64;
    if best > SHORTEST && best < LONGEST {
        let (a, b, c) = (r(best - 1), r(best), r(best + 1));
        let bend = a - 2.0 * b + c;
        if bend.abs() > 1e-12 {
            at += 0.5 * (a - c) / bend;
        }
    }
    Some(at)
}

/// A comb at period `p` laid over an onset curve: the phase (samples from
/// its start) where its teeth meet the most onset, and how plain that is
/// (the onset met there against the curve's mean). None where the curve
/// holds fewer than two periods.
fn comb(curve: &[f64], p: f64) -> Option<(f64, f64)> {
    let n = curve.len();
    if (n as f64) < 2.0 * p || !p.is_finite() {
        return None;
    }
    let mean = curve.iter().sum::<f64>() / n as f64 + 1e-9;
    let at = |x: f64| {
        let i = x.floor() as usize;
        let f = x - i as f64;
        curve[i] * (1.0 - f) + curve[(i + 1).min(n - 1)] * f
    };
    let (mut best, mut phase) = (-1.0, 0.0);
    for k in 0.. {
        let phi = k as f64 * STEP;
        if phi >= p {
            break;
        }
        let (mut sum, mut teeth) = (0.0, 0);
        for t in 0.. {
            let x = phi + t as f64 * p;
            if x >= (n - 1) as f64 {
                break;
            }
            sum += at(x);
            teeth += 1;
        }
        let met = sum / teeth.max(1) as f64;
        if met > best {
            (best, phase) = (met, phi);
        }
    }
    Some((phase, best / mean))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::analysis::Gate;
    use crate::audio::band::Rng;
    use crate::audio::mind::{CHUNK, EVERY};
    use std::fmt::Write as _;
    use std::path::{Path, PathBuf};

    /// The looks of a `.looks` file (teach.rs says how it is laid out).
    fn read_looks(path: &Path) -> Vec<Look> {
        let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        assert!(
            &bytes[..8] == b"bclooks1" && word(8) == WIDTH,
            "{}: not looks",
            path.display()
        );
        bytes[24..24 + 4 * WIDTH * word(12)]
            .as_chunks::<{ 4 * WIDTH }>()
            .0
            .iter()
            .map(|look| std::array::from_fn(|i| f32::from_le_bytes(look[4 * i..4 * i + 4].try_into().unwrap())))
            .collect()
    }

    /// The cues at each of a stream's thoughts: through the gate, made as
    /// the mind would make them, at the looks where it thinks. Each with
    /// the look it was made at.
    fn thought(looks: &[Look]) -> Vec<(usize, [f32; CUES])> {
        let (mut gate, mut cues, mut seen, mut out) = (Gate::new(), Cues::new(), 0, Vec::new());
        for (i, look) in looks.iter().enumerate() {
            let (again, shown) = gate.pass(look);
            if again {
                (cues, seen) = (Cues::new(), 0);
            }
            if !shown {
                continue;
            }
            cues.see(look);
            seen += 1;
            if seen >= CHUNK && (seen - CHUNK).is_multiple_of(EVERY) {
                out.push((i, cues.now()));
            }
        }
        out
    }

    /// The cues at every thought of every stream song_changes dumped
    /// (`BUTTERCANDY_DUMPED=<dir>`, its `BUTTERCANDY_DUMP`), written to
    /// `BUTTERCANDY_CUES=<file>` a line a thought: the stream, which
    /// thought, the look, and the cues. A thought the dump has and the
    /// cues not (or the other way) means the gate is not the mind's: it
    /// is counted, and fails the measure.
    #[test]
    #[ignore = "a measurement; needs song_changes' dumps"]
    fn cues_at_each_thought() {
        let dir = PathBuf::from(std::env::var_os("BUTTERCANDY_DUMPED").expect("BUTTERCANDY_DUMPED names a folder"));
        let to = PathBuf::from(std::env::var_os("BUTTERCANDY_CUES").expect("BUTTERCANDY_CUES names a file"));
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .expect("the dumps")
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter_map(|n| n.strip_suffix(".looks").map(str::to_string))
            .filter(|n| !n.starts_with("._"))
            .collect();
        names.sort();
        let made = crate::audio::real::each(&names, |name| {
            let looks = read_looks(&dir.join(format!("{name}.looks")));
            let lines = std::fs::read_to_string(dir.join(format!("{name}.tsv"))).expect("its lines");
            let thinks = lines.lines().filter(|l| l.starts_with("think\t")).count();
            let mut cues = thought(&looks);
            // (A stream may end before the mind has had its turn at the last
            // look: `Analysis::hear_look`.)
            if cues.len() == thinks + 1 {
                cues.pop_if(|(at, _)| *at + 1 == looks.len());
            }
            let mut text = String::new();
            for (k, (at, c)) in cues.iter().enumerate() {
                write!(text, "{name}\t{k}\t{at}").unwrap();
                for x in c {
                    write!(text, "\t{x:.6}").unwrap();
                }
                text.push('\n');
            }
            (text, thinks, cues.len())
        });
        let mut all = format!("stream\tthought\tlook\t{}\n", NAMES.join("\t"));
        let (mut thoughts, mut unlike) = (0, 0);
        for (name, (text, thinks, cues)) in names.iter().zip(&made) {
            all.push_str(text);
            thoughts += cues;
            if thinks != cues {
                unlike += 1;
                println!("{name}: {thinks} thoughts dumped, {cues} made here");
            }
        }
        std::fs::write(&to, all).expect("written");
        println!(
            "{} streams, {thoughts} thoughts, {unlike} unlike the dump's",
            names.len()
        );
        assert_eq!(unlike, 0, "the gate is not what the mind was shown");
    }

    /// A look with these onset halves in every one of the five bands, a
    /// spectrum `level` times `shape`, and these notes.
    fn look(early: f32, late: f32, level: f32, shape: &[f32; BANDS], notes: &[f32; 12]) -> Look {
        let mut look = [0.0; WIDTH];
        for (x, s) in look[..BANDS].iter_mut().zip(shape) {
            *x = level * s;
        }
        look[CLASSES..CLASSES + 12].copy_from_slice(notes);
        look[EARLY..WIDTH].fill(early);
        look[FLUX..HITS].fill((early * early + late * late).sqrt());
        look
    }

    #[test]
    fn cues_are_of_the_looks_alone() {
        // Whatever the looks, the cues the ring makes are those made
        // afresh from the same looks: they hold nothing else.
        let mut rng = Rng(7);
        let mut r = || rng.unit();
        let looks: Vec<Look> = (0..50 * A_SECOND)
            .map(|_| {
                let mut look = [0.0; WIDTH];
                for x in look.iter_mut() {
                    *x = r() * r();
                }
                look
            })
            .collect();
        let mut cues = Cues::new();
        for (i, look) in looks.iter().enumerate() {
            cues.see(look);
            if i % 37 == 0 || i + 1 == looks.len() {
                assert_eq!(cues.now(), of(&looks[..=i]), "after {} looks", i + 1);
            }
        }
        // And begun again, they are as new.
        cues.begin_again();
        for (i, look) in looks[..300].iter().enumerate() {
            cues.see(look);
            assert_eq!(cues.now(), of(&looks[..=i]));
        }
    }

    #[test]
    fn a_beat_that_carries_on_is_heard_so() {
        // A click every half second (a beat at 120: twenty onset samples,
        // two to a look), and at 10 s either a join where it goes on in
        // step, or a cut into the same beat a quarter of a beat late (five
        // samples). Asked 2 s after the join.
        let shape = [1.0; BANDS];
        let notes = [0.5; 12];
        let clicks = |late_by: usize| -> Vec<Look> {
            let clicked = |j: usize| {
                if j < 400 {
                    j.is_multiple_of(20)
                } else {
                    j >= 400 + late_by && (j - 400 - late_by).is_multiple_of(20)
                }
            };
            (0..12 * A_SECOND)
                .map(|i| {
                    let half = |j: usize| clicked(j) as u32 as f32;
                    look(half(2 * i), half(2 * i + 1), 1.0, &shape, &notes)
                })
                .collect()
        };
        let on = of(&clicks(0));
        let cut = of(&clicks(5));
        // In step: the phase is where it was, and both combs are plain.
        assert!(on[0] > 0.9 && on[1].abs() < 0.1, "in step: {on:?}");
        assert!(on[2] > 1.0 && on[3] > 1.0, "in step: {on:?}");
        assert!(on[4].abs() < 0.05, "in step: {on:?}");
        // Cut a quarter beat late: a quarter turn off.
        assert!(cut[0].abs() < 0.2 && cut[1].abs() > 0.8, "cut: {cut:?}");
    }

    #[test]
    fn loudness_alone_moves_no_cue_of_the_sound() {
        // A minute of one sound, turned down 20 dB for the last five
        // seconds: the sound's cues stay where they were.
        let mut rng = Rng(3);
        let shape: [f32; BANDS] = std::array::from_fn(|_| 0.2 + rng.unit());
        let notes: [f32; 12] = std::array::from_fn(|c| [1.0, 0.0, 0.5][c % 3]);
        let looks: Vec<Look> = (0..60 * A_SECOND)
            .map(|i| look(0.0, 0.0, if i >= 55 * A_SECOND { 0.01 } else { 1.0 }, &shape, &notes))
            .collect();
        let c = of(&looks);
        assert!(c[8].abs() < 1e-6 && c[9].abs() < 1e-6, "{c:?}");
        // Nor the key: the notes are the same.
        assert!((c[5] - 1.0).abs() < 1e-6 && c[7].abs() < 1e-6, "{c:?}");
    }

    #[test]
    fn another_key_and_another_sound_are_heard_so() {
        // Half a minute of one chord and one sound, then four seconds of
        // another chord, half an octave up, and a brighter sound.
        let dark: [f32; BANDS] = std::array::from_fn(|b| 1.0 / (1.0 + b as f32));
        let bright: [f32; BANDS] = std::array::from_fn(|b| 1.0 + b as f32 / 8.0);
        let mut c_major = [0.05; 12];
        for note in [0, 4, 7] {
            c_major[note] = 1.0;
        }
        let mut f_sharp_major = [0.05; 12];
        for note in [6, 10, 1] {
            f_sharp_major[note] = 1.0;
        }
        let looks: Vec<Look> = (0..34 * A_SECOND)
            .map(|i| {
                if i < 30 * A_SECOND {
                    look(0.0, 0.0, 1.0, &dark, &c_major)
                } else {
                    look(0.0, 0.0, 1.0, &bright, &f_sharp_major)
                }
            })
            .collect();
        let c = of(&looks);
        // The key: unlike as it was, alike six notes up; the notes moved.
        assert!(c[5] < 0.0 && c[6] > 0.99 && c[7] > 1.0, "{c:?}");
        // The sound: far from what it was, and tilted up.
        assert!(c[8] > 0.3 && c[9] > 0.0, "{c:?}");
    }

    #[test]
    fn too_little_heard_tells_of_no_change() {
        let looks = vec![[0.0; WIDTH]; 5];
        assert_eq!(of(&looks), [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(Cues::new().now(), of(&[]));
    }
}
