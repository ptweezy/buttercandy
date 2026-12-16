//! The grid's readers replayed on music whose beats are marked
//! (design-grid.md, 5.3): what lets go of the count in the middle of a
//! song, and whether the count was right when it did (`grid_holds`); and
//! how many beats and bars are right in a song's first ten seconds, by how
//! the song began (`starts_by_kind`).
//!
//! The count is right over a stretch where its beats against the marked
//! ones (within 70 ms, each of one only) give an F-measure of 0.9 or more,
//! at the best of as counted, twice as fast and half as fast: `F*`. The
//! beats are matched over the whole piece first, so that a stretch's edge
//! cuts no pair in two.

use crate::audio::analysis::{Analysis, PACE};
use crate::audio::band::{self, Track, Truth};
use crate::audio::changes::{self, How};
use crate::audio::grid::{Cause, Grid, Inside, Told, Weighed};
use crate::audio::judge::{Frame, Score};
use crate::audio::player;
use crate::audio::real::{self, Marked, SLICES, WARM};
use crate::audio::ring::Tap;

/// How far from a marked beat a counted one may fall and still be it.
const WITHIN: f64 = 0.07;
/// The lock under which the Duel starts its phrases over.
const DUEL: f32 = 0.6;
/// The seconds before and after a moment that say whether the count was
/// right then; and how often the shares of time are taken, a second.
const AROUND: f64 = 4.0;
const SAMPLES: f64 = 20.0;
/// The silence before a song heard to begin, and how much of a song is
/// heard afresh, in seconds.
const GAP: f64 = 2.0;
const FRESH: f64 = 20.0;
/// How much of the piece before is heard, for a piece heard after another
/// (as `after_another` in real.rs has it), in seconds.
const BEFORE: f64 = 40.0;
/// The analyzer's silence: no part of the spectrum this loud
/// (analysis.rs `QUIET`).
const QUIET: f32 = 3.87e-4;

/// Where the grid stood after one hop of a replay.
#[derive(Clone, Copy)]
struct At {
    frame: Frame,
    inside: Inside,
    live: bool,
}

/// A replay: where the grid stood after each hop, why it began again or
/// let go and when, and when it was told of a song.
struct Replayed {
    /// What each look said of the count shown.
    weighed: Vec<Weighed>,
    at: Vec<At>,
    causes: Vec<(f64, Cause)>,
    songs: Vec<f64>,
    /// When the grid said that the pulse net is to begin again.
    anew: Vec<f64>,
}

/// A fresh grid told `told` hop by hop (as `real::replay` tells one),
/// kept from hop `from` on, its times counted from there.
fn replay(told: &[Told], from: usize) -> Replayed {
    replay_by(Grid::new(), told, from)
}

/// The same, told to the grid it is given.
fn replay_by(mut grid: Grid, told: &[Told], from: usize) -> Replayed {
    let mut at = Vec::with_capacity(told.len().saturating_sub(from));
    let shift = from as f64 * PACE;
    let mut anew = Vec::new();
    for (i, hop) in told.iter().enumerate() {
        grid.tell(hop, PACE as f32);
        if grid.hear_anew() {
            anew.push((i + 1) as f64 * PACE - shift);
        }
        if i < from {
            continue;
        }
        at.push(At {
            frame: Frame {
                t: (i + 1 - from) as f64 * PACE,
                tempo: grid.tempo,
                lock: grid.lock,
                beats: grid.beats(),
                first: grid.first(),
                meter: grid.meter(),
                chord: (0, false),
                key: (0, false),
                part: 0,
                drops: 0.0,
                build: 0.0,
                kind: 0,
                kind_sure: 0.0,
                hold: grid.hold,
                bar_sure: 0.0,
                led: grid.led(),
            },
            inside: grid.inside(),
            live: hop.live,
        });
    }
    Replayed {
        weighed: std::mem::take(&mut grid.weighed),
        at,
        causes: grid.causes.iter().map(|&(t, c)| (t - shift, c)).collect(),
        songs: grid.song_log.iter().map(|&t| t - shift).collect(),
        anew,
    }
}

/// Hops of silence, as the grid is told them before a song heard to
/// begin: none of it is music to the analyzer.
fn quiet(hops: usize) -> Vec<Told> {
    let mut hop = Told::of(&[0.0; Told::NUMBERS]);
    (hop.kick, hop.snare, hop.hat, hop.note, hop.chord) = (None, None, None, None, None);
    hop.live = false;
    vec![hop; hops]
}

/// The grid told the music from its first sound: the hops the analyzer
/// heard before it called the sound music (its `idle` falling under a
/// half, about a ninth of a second) are told as music. How many hops that
/// was.
fn from_first_sound(hops: &mut [Told]) -> Option<usize> {
    let live = hops.iter().position(|h| h.live)?;
    let sound = |h: &Told| h.level.iter().any(|&l| l >= QUIET);
    let first = (live.saturating_sub(40)..live)
        .rev()
        .take_while(|&i| sound(&hops[i]))
        .last()?;
    for hop in &mut hops[first..live] {
        hop.live = true;
    }
    Some(live - first)
}

/// Where the count passes a whole number (as `judge::time` has it), over
/// the whole piece.
fn counted(at: &[At]) -> Vec<f64> {
    at.windows(2)
        .filter(|w| w[1].frame.beats.floor() > w[0].frame.beats.floor())
        .map(|w| {
            let (a, b) = (&w[0].frame, &w[1].frame);
            let f = (b.beats.floor() - a.beats) / (b.beats - a.beats).max(1e-9);
            a.t + (b.t - a.t) * f
        })
        .collect()
}

/// Which of the marked beats and which of the counted ones are matched,
/// one to one, as `judge::f_measure` matches them.
fn matched(truth: &[f64], heard: &[f64]) -> (Vec<bool>, Vec<bool>) {
    let mut taken = vec![false; heard.len()];
    let mut hit = vec![false; truth.len()];
    for (i, &t) in truth.iter().enumerate() {
        let from = heard.partition_point(|&h| h < t - WITHIN);
        if let Some(j) = (from..heard.len())
            .take_while(|&j| heard[j] <= t + WITHIN)
            .find(|&j| !taken[j])
        {
            taken[j] = true;
            hit[i] = true;
        }
    }
    (hit, taken)
}

/// How many of `flags` are set before each place.
fn sums(flags: &[bool]) -> Vec<u32> {
    let mut out = Vec::with_capacity(flags.len() + 1);
    out.push(0);
    for &f in flags {
        out.push(out[out.len() - 1] + f as u32);
    }
    out
}

/// The count against the marks at each level (as counted, twice as fast,
/// and half as fast in either phase), matched over the whole piece.
struct Right {
    truth: Vec<f64>,
    levels: Vec<(Vec<f64>, Vec<u32>, Vec<u32>)>,
}

impl Right {
    fn new(truth: &[f64], heard: &[f64]) -> Self {
        let mut doubled = Vec::with_capacity(2 * heard.len());
        for w in heard.windows(2) {
            doubled.extend([w[0], 0.5 * (w[0] + w[1])]);
        }
        doubled.extend(heard.last());
        let halves = [0, 1].map(|k| heard.iter().copied().skip(k).step_by(2).collect::<Vec<f64>>());
        let [even, odd] = halves;
        let levels = [heard.to_vec(), doubled, even, odd]
            .into_iter()
            .map(|level| {
                let (hit, taken) = matched(truth, &level);
                (level, sums(&hit), sums(&taken))
            })
            .collect();
        Self {
            truth: truth.to_vec(),
            levels,
        }
    }

    /// `F*` over `from..to` seconds (none where no beat is marked there).
    fn f(&self, from: f64, to: f64) -> Option<f64> {
        let at = |list: &[f64], t: f64| list.partition_point(|&x| x < t);
        let (t0, t1) = (at(&self.truth, from), at(&self.truth, to));
        if t1 == t0 {
            return None;
        }
        let best = self.levels.iter().map(|(heard, hit, taken)| {
            let (h0, h1) = (at(heard, from), at(heard, to));
            let r = (hit[t1] - hit[t0]) as f64 / (t1 - t0) as f64;
            let p = if h1 > h0 {
                (taken[h1] - taken[h0]) as f64 / (h1 - h0) as f64
            } else {
                0.0
            };
            if p + r > 0.0 { 2.0 * p * r / (p + r) } else { 0.0 }
        });
        Some(best.fold(0.0, f64::max))
    }

    /// Whether the count was right both over the seconds before `t` and
    /// over those after it.
    fn both_sides(&self, t: f64) -> bool {
        [(t - AROUND, t), (t, t + AROUND)]
            .iter()
            .all(|&(a, b)| self.f(a, b).is_some_and(|f| f >= 0.9))
    }
}

/// Each marked beat's place in its bar (0 for the first beat), as
/// `real::early_bars` has it; none where the bars are not marked.
fn places(truth: &Truth) -> Vec<usize> {
    let meter = truth.meter;
    let Some(&first) = truth.downbeats.first() else {
        return Vec::new();
    };
    if meter < 2 {
        return Vec::new();
    }
    let at_first = truth.beats.partition_point(|&b| b < first - 1e-6);
    (0..truth.beats.len())
        .map(|i| {
            let t = truth.beats[i];
            let since = truth.downbeats.partition_point(|&d| d <= t + 1e-6);
            if since == 0 {
                (meter - (at_first - i) % meter) % meter
            } else {
                let bar = truth.downbeats[since - 1];
                truth.beats[..=i].iter().rev().take_while(|&&b| b > bar + 1e-6).count() % meter
            }
        })
        .collect()
}

/// Whether the count shown at `t` stands on a beat at `place` in a bar of
/// `meter` beats (the `real::early_bars` rule).
fn bar_right(frames: &[Frame], t: f64, place: usize, meter: usize) -> bool {
    let Some(f) = frames.get((t / PACE).round() as usize) else {
        return false;
    };
    let n = f.beats.round();
    (f.beats - n).abs() <= 0.25
        && f.meter == meter
        && (n as i64 - f.first as i64).rem_euclid(meter as i64) as usize == place
}

// ---- grid_holds ------------------------------------------------------------

/// Why a reader let go, as `why` tells it.
const WHY: [&str; 10] = [
    "silence",
    "song told",
    "begun again (tempo)",
    "unrelated jump",
    "octave",
    "count moved",
    "no new sound",
    "less plain: tempo",
    "less plain: comb",
    "less plain: steadiness",
];

/// The readers held against each other: the Duel's rule today (the lock at
/// 0.6 or more), and the count in step (`Grid::in_step`).
const READERS: [&str; 2] = ["the Duel's rule (lock 0.6)", "in step (the hold)"];
/// How the Duel may keep its phrases: as it does, by the lock and by
/// `first()`; by the count's being in step, and `first()` still; and by
/// that and whether the bars moved (`Grid::bars_moved`); and by those two
/// and whether the bars are known at all (`Grid::bars_known`).
const KEEPERS: [&str; 4] = [
    "as the Duel does (lock 0.6, first())",
    "in step, first()",
    "in step, the bars moved",
    "in step and the bars known, the bars moved",
];

/// Whether a reader goes by the count just then.
fn goes_by(a: &At, reader: usize) -> bool {
    if reader == 0 {
        a.frame.lock >= DUEL
    } else {
        a.inside.in_step
    }
}

/// Why the reader that let go at hop `i` (at `t`) did: the weightiest of
/// what the grid did in the two seconds before; where it did nothing,
/// which of the three the hold is made of fell furthest over them.
fn why(r: &Replayed, i: usize) -> usize {
    let t = r.at[i].frame.t;
    let from = r.causes.partition_point(|c| c.0 < t - 2.0);
    let rank = |&(when, cause): &(f64, Cause)| match cause {
        Cause::Silence => 0,
        Cause::Mind => 1,
        Cause::Tempo if r.songs.iter().any(|&s| (s - when).abs() < 1e-6) => 1,
        Cause::Tempo => 2,
        Cause::Jump => 3,
        Cause::Octave => 4,
        Cause::Moved => 5,
        Cause::Faint => 6,
    };
    let near = r.causes[from..].iter().take_while(|c| c.0 <= t + 1e-6);
    if let Some(most) = near.map(rank).min() {
        return most;
    }
    let before = i.saturating_sub((2.0 / PACE) as usize);
    let (now, then) = (r.at[i].inside.looked, r.at[before].inside.looked);
    let ln = |x: f32| (x.max(0.01) as f64).ln();
    let weight = [0.5, 0.5, 1.0];
    let fell: [f64; 3] = std::array::from_fn(|k| weight[k] * (ln(now[k]) - ln(then[k])));
    7 + (0..3).min_by(|&a, &b| fell[a].total_cmp(&fell[b])).unwrap_or(0)
}

/// Why the first beat of the bar moved, as `moved` tells it.
const MOVED: [&str; 6] = [
    "another meter",
    "the net led, or the count was handed over",
    "an octave jump in the 8 s before",
    "another tempo in the 8 s before",
    "the grid had claimed none",
    "another beat took the place",
];

/// Why the first beat of the bar shown moved at hop `i`.
fn moved(r: &Replayed, i: usize) -> usize {
    let (was, now) = (&r.at[i - 1], &r.at[i]);
    let t = now.frame.t;
    let lately = |which: &dyn Fn(Cause) -> bool| {
        let from = r.causes.partition_point(|c| c.0 < t - 8.0);
        r.causes[from..]
            .iter()
            .take_while(|c| c.0 <= t + 1e-6)
            .any(|c| which(c.1))
    };
    if was.frame.meter != now.frame.meter {
        0
    } else if now.frame.led || was.frame.led {
        1
    } else if lately(&|c| c == Cause::Octave) {
        2
    } else if lately(&|c| matches!(c, Cause::Jump | Cause::Tempo | Cause::Mind | Cause::Silence)) {
        3
    } else if !now.inside.claimed {
        4
    } else {
        5
    }
}

/// What the readers of one piece did in its middle (each first of `READERS`
/// that has two).
#[derive(Clone, Default)]
struct Holds {
    minutes: f64,
    /// Times each reader let go, and of those with the count right both
    /// sides; and the same of the grid's losing hold.
    lets: [[usize; 2]; 2],
    held: [usize; 2],
    /// The Duel's phrases started over by each reader (from the gate, from
    /// a move of the first beat): all; with the count right both sides;
    /// after a phrase line had been moved (16 beats or more running). And
    /// why the first beat moved, of those.
    restarts: [[[usize; 2]; 3]; KEEPERS.len()],
    moved: [[usize; MOVED.len()]; KEEPERS.len()],
    /// Moments taken: in all, the count right, the count wrong (`F*` under
    /// 0.5); and of the right ones how many each reader did not go by, and
    /// of the wrong ones how many it did.
    samples: [usize; 3],
    unsure: [usize; 2],
    sure: [usize; 2],
    /// Moments at which the count runs at the level marked, or twice or
    /// half of it, or none of these.
    level: [usize; 4],
    /// The Brier score of the lock and of the hold as forecasts of the
    /// count right (summed); and by tenths of each, how many moments, the
    /// forecast summed, how many right. And the same scores over a song's
    /// first seconds, up to `WARM`, with how many moments, how many of them
    /// right, in step, and in step with the count wrong.
    brier: [f64; 2],
    tenths: [[[f64; 3]; 10]; 2],
    first: [f64; 6],
    /// Count-wrong stretches of 4 s or more: how many; their moments after
    /// the first 2 s; and of those, how many each reader did not go by.
    wrong: [usize; 2],
    wrong_let: [usize; 2],
    /// Silences of a second or more: how many; let go by each within 1.5 s.
    silences: usize,
    silent_let: [usize; 2],
    /// Why each reader let go, and the grid's hold.
    why: [[usize; WHY.len()]; 3],
}

fn holds(truth: &Truth, r: &Replayed) -> Holds {
    let mut out = Holds::default();
    let at = &r.at;
    let (Some(&first), Some(&last)) = (truth.beats.first(), truth.beats.last()) else {
        return out;
    };
    let span = (first + AROUND).max(WARM)..last - AROUND;
    if span.is_empty() || at.len() < 2 {
        return out;
    }
    out.minutes = (span.end - span.start) / 60.0;
    let right = Right::new(&truth.beats, &counted(at));

    for (i, w) in at.windows(2).enumerate() {
        let (was, now) = (&w[0], &w[1]);
        let t = now.frame.t;
        if !span.contains(&t) {
            continue;
        }
        let fell = [0, 1].map(|k| goes_by(was, k) && !goes_by(now, k));
        let lost = was.inside.held && !now.inside.held;
        if fell[0] || fell[1] || lost {
            let ok = right.both_sides(t) as usize;
            let cause = why(r, i + 1);
            for k in [0, 1] {
                if fell[k] {
                    out.lets[k][0] += 1;
                    out.lets[k][1] += ok;
                    out.why[k][cause] += 1;
                }
            }
            if lost {
                out.held[0] += 1;
                out.held[1] += ok;
                out.why[2][cause] += 1;
            }
        }
    }

    // The Duel's phrases, as `advance` keeps them (duel.rs), by each way
    // of keeping them.
    for reader in 0..KEEPERS.len() {
        let begins = |a: &At| {
            if reader < 2 {
                a.frame.first
            } else {
                a.inside.moves as usize
            }
        };
        let (mut first, mut barred) = (begins(&at[0]), 0.0);
        for (i, a) in at.iter().enumerate() {
            let f = &a.frame;
            let goes = goes_by(a, reader.min(1)) && (reader < 3 || a.inside.bars_known);
            if begins(a) != first || !goes {
                if barred > 0.0 && span.contains(&f.t) {
                    let from = goes as usize;
                    out.restarts[reader][0][from] += 1;
                    out.restarts[reader][1][from] += right.both_sides(f.t) as usize;
                    out.restarts[reader][2][from] += (barred >= 16.0) as usize;
                    if goes {
                        out.moved[reader][moved(r, i)] += 1;
                    }
                }
                (first, barred) = (begins(a), 0.0);
            } else {
                barred += PACE * f.tempo.max(1.0) as f64 / 60.0;
            }
        }
    }

    // Moments, twenty a second.
    let mut run: Vec<[bool; 2]> = Vec::new();
    let close = |run: &mut Vec<[bool; 2]>, out: &mut Holds| {
        if run.len() as f64 >= AROUND * SAMPLES {
            let after = &run[(2.0 * SAMPLES) as usize..];
            out.wrong[0] += 1;
            out.wrong[1] += after.len();
            for k in [0, 1] {
                out.wrong_let[k] += after.iter().filter(|l| !l[k]).count();
            }
        }
        run.clear();
    };
    let hop = |t: f64| ((t / PACE).round() as usize).saturating_sub(1).min(at.len() - 1);
    let moments = ((span.end - span.start) * SAMPLES) as usize;
    for s in 0..moments {
        let t = span.start + s as f64 / SAMPLES;
        let a = &at[hop(t)];
        let says = [a.frame.lock, a.frame.hold];
        // (Where no beat is marked, there is nothing to be right about.)
        let Some(f) = right.f(t - AROUND, t + AROUND) else {
            close(&mut run, &mut out);
            continue;
        };
        let (good, bad) = (f >= 0.9, f < 0.5);
        let goes = [0, 1].map(|k| goes_by(a, k));
        out.samples[0] += 1;
        out.samples[1] += good as usize;
        out.samples[2] += bad as usize;
        let y = good as u8 as f64;
        for k in [0, 1] {
            out.unsure[k] += (good && !goes[k]) as usize;
            out.sure[k] += (bad && goes[k]) as usize;
            out.brier[k] += (says[k] as f64 - y).powi(2);
            let tenth = &mut out.tenths[k][((says[k] * 10.0) as usize).min(9)];
            tenth[0] += 1.0;
            tenth[1] += says[k] as f64;
            tenth[2] += y;
        }
        out.level[match level_at(&truth.beats, at, t) {
            Some(0) => 0,
            Some(-1) => 1,
            Some(_) => 2,
            None => 3,
        }] += 1;
        if bad {
            run.push(goes);
        } else {
            close(&mut run, &mut out);
        }
    }
    close(&mut run, &mut out);
    // (And in its first seconds, from a beat or two in.)
    for s in 0..((WARM - 1.0) * SAMPLES) as usize {
        let t = 1.0 + s as f64 / SAMPLES;
        let a = &at[hop(t)];
        if let Some(f) = right.f((t - AROUND).max(0.0), t + AROUND) {
            let y = (f >= 0.9) as u8 as f64;
            out.first[0] += 1.0;
            out.first[1] += y;
            out.first[2] += (a.frame.lock as f64 - y).powi(2);
            out.first[3] += (a.frame.hold as f64 - y).powi(2);
            out.first[4] += goes_by(a, 1) as u8 as f64;
            out.first[5] += (goes_by(a, 1) && f < 0.5) as u8 as f64;
        }
    }

    // Silences of a second or more begun in the span.
    let mut i = 0;
    while i < at.len() {
        if at[i].live {
            i += 1;
            continue;
        }
        let end = (i..at.len()).find(|&j| at[j].live).unwrap_or(at.len());
        if (end - i) as f64 * PACE >= 1.0 && span.contains(&at[i].frame.t) {
            out.silences += 1;
            let soon = (1.5 / PACE) as usize;
            for k in [0, 1] {
                out.silent_let[k] += at[i..(i + soon).min(at.len())].iter().any(|a| !goes_by(a, k)) as usize;
            }
        }
        i = end;
    }
    out
}

/// Today's readers and the hold's, replayed on the chosen half, Ballroom
/// and RWC as they are (clean): how often each lets go of a count that was
/// right, how often the Duel starts its phrases over by each, how well the
/// lock and the hold forecast a right count, and why each lets go.
#[test]
#[ignore]
fn grid_holds() {
    let pieces = real::chosen();
    let all = real::each(&pieces, |(_, beats, firsts, meter, told): &Marked| {
        let truth = Truth {
            seconds: told.len() as f64 * PACE,
            beats: beats.clone(),
            downbeats: firsts.clone(),
            meter: *meter,
            ..Truth::default()
        };
        holds(&truth, &replay(told, 0))
    });
    for set in ["rwc-p", "ballroom"] {
        let of: Vec<&Holds> = pieces
            .iter()
            .zip(&all)
            .filter(|(p, _)| (p.0 == "rwc-p") == (set == "rwc-p"))
            .map(|(_, h)| h)
            .collect();
        hold_lines(set, &of);
    }
}

/// The lines for the pieces of a set.
fn hold_lines(set: &str, of: &[&Holds]) {
    let minutes: f64 = of.iter().map(|h| h.minutes).sum();
    let sum = |f: &dyn Fn(&Holds) -> usize| of.iter().map(|&h| f(h)).sum::<usize>();
    let rate = |n: usize| n as f64 / minutes.max(1e-9);
    let pct = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
    println!(
        "\n{set}: {} pieces, {minutes:.1} minutes judged (from 10 s or 4 s after the first marked beat, to 4 s before the last)",
        of.len()
    );
    let s: [usize; 3] = std::array::from_fn(|k| sum(&|h: &Holds| h.samples[k]));
    println!(
        "  of the time judged: the count right {:.1}%, wrong {:.1}%; at the level marked {:.1}%, half {:.1}%, twice {:.1}%, other {:.1}%",
        pct(s[1], s[0]),
        pct(s[2], s[0]),
        pct(sum(&|h: &Holds| h.level[0]), s[0]),
        pct(sum(&|h: &Holds| h.level[1]), s[0]),
        pct(sum(&|h: &Holds| h.level[2]), s[0]),
        pct(sum(&|h: &Holds| h.level[3]), s[0]),
    );
    let w: [usize; 2] = std::array::from_fn(|k| sum(&|h: &Holds| h.wrong[k]));
    let quiet = sum(&|h: &Holds| h.silences);
    println!(
        "  count-wrong stretches of 4 s or more: {}; silences of 1 s or more: {quiet}",
        w[0]
    );
    for (k, reader) in READERS.iter().enumerate() {
        let lets = [0, 1].map(|j| sum(&|h: &Holds| h.lets[k][j]));
        println!(
            "  {reader}: let go {} ({:.2} a minute), with the count right both sides {} ({:.3} a minute)",
            lets[0],
            rate(lets[0]),
            lets[1],
            rate(lets[1])
        );
        println!(
            "    of the time judged: right but not gone by {:.1}% ({:.1}% of the right), wrong but gone by {:.2}% ({:.1}% of the wrong); of count-wrong stretches after 2 s, let go {:.1}%; silences let go within 1.5 s {} of {quiet}",
            pct(sum(&|h: &Holds| h.unsure[k]), s[0]),
            pct(sum(&|h: &Holds| h.unsure[k]), s[1]),
            pct(sum(&|h: &Holds| h.sure[k]), s[0]),
            pct(sum(&|h: &Holds| h.sure[k]), s[2]),
            pct(sum(&|h: &Holds| h.wrong_let[k]), w[1]),
            sum(&|h: &Holds| h.silent_let[k]),
        );
        let list = |names: &[&str], of: &dyn Fn(&Holds, usize) -> usize| -> String {
            let some: Vec<String> = names
                .iter()
                .enumerate()
                .map(|(c, name)| (name, sum(&|h: &Holds| of(h, c))))
                .filter(|(_, n)| *n > 0)
                .map(|(name, n)| format!("{name} {n}"))
                .collect();
            some.join(", ")
        };
        println!("    why it let go: {}", list(&WHY, &|h, c| h.why[k][c]));
        let what = ["lock", "hold"][k];
        let tenths: Vec<String> = (0..10)
            .map(|j| {
                let n: f64 = of.iter().map(|h| h.tenths[k][j][0]).sum();
                let right: f64 = of.iter().map(|h| h.tenths[k][j][2]).sum();
                format!(
                    "{:.1}: {:.0}% of {:.1}%",
                    j as f64 / 10.0,
                    100.0 * right / n.max(1.0),
                    100.0 * n / s[0].max(1) as f64
                )
            })
            .collect();
        println!(
            "    the {what} as a forecast of the count right: Brier {:.4}; by tenths (right, of the time): {}",
            of.iter().map(|h| h.brier[k]).sum::<f64>() / s[0].max(1) as f64,
            tenths.join("; ")
        );
    }
    println!("  the Duel's phrases started over:");
    for (k, keeper) in KEEPERS.iter().enumerate() {
        let restarts = |j: usize| [0, 1].map(|from| sum(&|h: &Holds| h.restarts[k][j][from]));
        let [all_r, right_r, phrase_r] = [restarts(0), restarts(1), restarts(2)];
        let why: Vec<String> = MOVED
            .iter()
            .enumerate()
            .map(|(c, name)| (name, sum(&|h: &Holds| h.moved[k][c])))
            .filter(|(_, n)| *n > 0)
            .map(|(name, n)| format!("{name} {n}"))
            .collect();
        println!(
            "    {keeper}: {} ({:.2} a minute; {} from the gate, {} from a move); with the count right both sides {} ({:.2}); after a phrase line was moved {} ({:.2}); why the bars moved: {}",
            all_r[0] + all_r[1],
            rate(all_r[0] + all_r[1]),
            all_r[0],
            all_r[1],
            right_r[0] + right_r[1],
            rate(right_r[0] + right_r[1]),
            phrase_r[0] + phrase_r[1],
            rate(phrase_r[0] + phrase_r[1]),
            why.join(", "),
        );
    }
    let held = [0, 1].map(|j| sum(&|h: &Holds| h.held[j]));
    println!(
        "  the grid's own hold lost: {} ({:.2} a minute), with the count right both sides {}",
        held[0],
        rate(held[0]),
        held[1]
    );
    let first: [f64; 6] = std::array::from_fn(|k| of.iter().map(|h| h.first[k]).sum());
    println!(
        "  in a song's first 10 s: the count right {:.1}% of the time; Brier of the lock {:.4}, of the hold {:.4}; in step {:.1}%, in step and wrong {:.2}%",
        100.0 * first[1] / first[0].max(1.0),
        first[2] / first[0].max(1.0),
        first[3] / first[0].max(1.0),
        100.0 * first[4] / first[0].max(1.0),
        100.0 * first[5] / first[0].max(1.0)
    );
}

// ---- holds_at_joins ----------------------------------------------------------

/// What the readers did as one song followed another, or the same one was
/// paused.
#[derive(Clone, Default)]
struct Joined {
    /// For the change: whether the count stayed right over the ten seconds
    /// after it; when each reader first did not go by it, in seconds after
    /// (within those ten).
    stayed: bool,
    let_go: [Option<f64>; 2],
    /// Of the moments from 2 s after the change to 20 s: how many, at how
    /// many the count was wrong, and at how many of those each reader went
    /// by it.
    after: [usize; 2],
    sure: [usize; 2],
    /// For a pause: whether each let go within a second and a half.
    silent: [bool; 2],
}

/// Whether the readers let go where they should: at a change of song (one
/// song running on into the next, fading into it, skipped to from the
/// middle, cut to its middle), and at a silence of 3 s in the middle of
/// one. Heard as the app hears, with the mind telling of songs. (The joins
/// and their pairs are `song_changes`'; of Ballroom's cuts every fourth.)
#[test]
#[ignore]
fn holds_at_joins() {
    let held = std::env::var("BUTTERCANDY_HELD").is_ok() as usize;
    println!(
        "joins | the count stayed right over the 10 s after | kept (let go within 10 s, or stayed right): {} | {} | median s to let go | of 2 to 20 s after: count wrong, and gone by | silences let go within 1.5 s",
        READERS[0], READERS[1]
    );
    for (set, every, hows) in [
        (
            "rwc-p",
            1,
            &[How::PlaysOn, How::Faded, How::Skipped, How::Cut, How::Paused][..],
        ),
        ("ballroom", 4, &[How::Cut][..]),
    ] {
        let pieces = changes::set(set, held);
        let n = pieces.len();
        if n < 4 {
            println!("{set}: not there");
            continue;
        }
        let jobs: Vec<(How, usize)> = hows
            .iter()
            .flat_map(|&how| (0..n).step_by(every).map(move |i| (how, i)))
            .collect();
        let all = real::each(&jobs, |&(how, i)| {
            let read = |i: usize| {
                let (name, path, _) = &pieces[i];
                player::decode(path, band::RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
            };
            let next = (i + n / 2 + 3) % n;
            let b = if how == How::Paused { Vec::new() } else { read(next) };
            joined(&changes::heard(how, &read(i), &b), &pieces[next].2)
        });
        for &how in hows {
            let of: Vec<&Joined> = jobs
                .iter()
                .zip(&all)
                .filter(|(j, _)| j.0 == how)
                .map(|(_, r)| r)
                .collect();
            let share =
                |f: &dyn Fn(&Joined) -> bool| 100.0 * of.iter().filter(|r| f(r)).count() as f64 / of.len() as f64;
            if how == How::Paused {
                println!(
                    "{set} {} {} |  |  |  |  |  | {:.0}% {:.0}%",
                    how.name(),
                    of.len(),
                    share(&|r| r.silent[0]),
                    share(&|r| r.silent[1])
                );
                continue;
            }
            let median = |k: usize| {
                let mut all: Vec<f64> = of.iter().filter_map(|r| r.let_go[k]).collect();
                all.sort_by(f64::total_cmp);
                all.get(all.len() / 2).copied().unwrap_or(f64::NAN)
            };
            let sum = |f: &dyn Fn(&Joined) -> usize| of.iter().map(|r| f(r)).sum::<usize>();
            let moments = sum(&|r| r.after[0]).max(1) as f64;
            println!(
                "{set} {} {} | {:.0}% | {:.0}% | {:.0}% | {:.1} {:.1} | {:.1}%, {:.1}% {:.1}% |",
                how.name(),
                of.len(),
                share(&|r| r.stayed),
                share(&|r| r.stayed || r.let_go[0].is_some()),
                share(&|r| r.stayed || r.let_go[1].is_some()),
                median(0),
                median(1),
                100.0 * sum(&|r| r.after[1]) as f64 / moments,
                100.0 * sum(&|r| r.sure[0]) as f64 / moments,
                100.0 * sum(&|r| r.sure[1]) as f64 / moments,
            );
        }
    }
}

fn joined(heard: &changes::Heard, marks: &[f64]) -> Joined {
    let tap = Tap::new();
    let mut a = Analysis::new().mindful();
    // (Each hundredth of a second: the time, the count, and whether each
    // reader goes by it.)
    let mut at: Vec<(f64, f64, [bool; 2])> = Vec::new();
    for (i, chunk) in heard.audio.chunks(2 * band::RATE as usize / 100).enumerate() {
        tap.push_interleaved(chunk, 2);
        a.update(Some(&tap), 0.01);
        let goes = [a.grid.lock >= DUEL, a.grid.in_step()];
        at.push(((i + 1) as f64 * 0.01, a.grid.beats(), goes));
    }
    let mut out = Joined::default();
    let between = |from: f64, to: f64| at.iter().filter(move |x| x.0 >= from && x.0 < to);
    if let Some(&back) = heard.sought.first() {
        let silence = back - 3.0;
        for k in [0, 1] {
            out.silent[k] = between(silence, silence + 1.5).any(|x| !x.2[k]);
        }
        return out;
    }
    let (Some(&change), Some(&shift)) = (heard.changes.first(), heard.shift.first()) else {
        return out;
    };
    let beats: Vec<f64> = marks.iter().map(|t| t + shift).filter(|&t| t >= change).collect();
    let counted: Vec<f64> = at
        .windows(2)
        .filter(|w| w[1].1.floor() > w[0].1.floor())
        .map(|w| w[0].0 + 0.01 * (w[1].1.floor() - w[0].1) / (w[1].1 - w[0].1).max(1e-9))
        .filter(|&t| t >= change)
        .collect();
    let right = Right::new(&beats, &counted);
    out.stayed = right.f(change, change + 10.0).is_some_and(|f| f >= 0.9);
    for k in [0, 1] {
        out.let_go[k] = between(change, change + 10.0).find(|x| !x.2[k]).map(|x| x.0 - change);
    }
    for x in between(change + 2.0, change + 20.0).step_by(5) {
        let Some(f) = right.f((x.0 - AROUND).max(change), x.0 + AROUND) else {
            continue;
        };
        out.after[0] += 1;
        out.after[1] += (f < 0.5) as usize;
        for k in [0, 1] {
            out.sure[k] += (f < 0.5 && x.2[k]) as usize;
        }
    }
    out
}

// ---- hold_lessons ------------------------------------------------------------

/// The pieces of each song the belief is fitted on: from where, and for how
/// long, in seconds. The song from its beginning; and come upon in its
/// middle, twice, with nothing heard before.
const LESSONS: [(usize, usize); 3] = [(0, 180), (60, 30), (120, 30)];

/// Writes what each look said of the count shown, and whether the count was
/// right there (`F*` of 0.9 or more over 4 s either side), over the songs of
/// `$BUTTERCANDY_LESSONS/songs.tsv` (a line each: the set, the sound file,
/// the file of its marked beats), into `looks.tsv` beside it, for
/// `teach/hold.py` to fit what each of those is worth; with twice and half
/// the tempo taken as they are, and with the bars carried to them.
#[test]
#[ignore]
fn hold_lessons() {
    let Some(dir) = std::env::var_os("BUTTERCANDY_LESSONS").map(std::path::PathBuf::from) else {
        println!("BUTTERCANDY_LESSONS names no folder");
        return;
    };
    let list = std::fs::read_to_string(dir.join("songs.tsv")).expect("songs.tsv");
    let songs: Vec<Vec<&str>> = list.lines().map(|line| line.split('\t').collect()).collect();
    let all = real::each(&songs, |song| {
        let marks = std::fs::read_to_string(song[2]).unwrap_or_else(|e| panic!("{}: {e}", song[2]));
        let beats: Vec<f64> = marks
            .lines()
            .filter_map(|line| line.split([' ', '\t', ',']).next()?.trim().parse().ok())
            .collect();
        let audio = player::decode(std::path::Path::new(song[1]), band::RATE).ok()?;
        let mut out = Vec::new();
        for (piece, &(from, long)) in LESSONS.iter().enumerate() {
            let at = |s: usize| (2 * s * band::RATE as usize).min(audio.len());
            let heard = &audio[at(from)..at(from + long)];
            if heard.len() < at(20) {
                continue;
            }
            let told = real::told(heard);
            let beats: Vec<f64> = beats.iter().map(|b| b - from as f64).filter(|&b| b >= 0.0).collect();
            for carries in [false, true] {
                let mut grid = Grid::new();
                grid.carries = carries;
                for line in lesson(&beats, &replay_by(grid, &told, 0)) {
                    out.push(format!("{piece}\t{}\t{line}", carries as u8));
                }
            }
        }
        Some(out)
    });
    let mut out = String::from(
        "song\tset\tpiece\tcarry\tt\tright\tled\tword\tother\telsewhere\tanother\tjump\tmoved\tbegun\thanded\tnone\thold\tlock\n",
    );
    let mut heard = 0;
    for (k, lines) in all.iter().enumerate() {
        let Some(lines) = lines else {
            println!("not decoded: {}", songs[k][1]);
            continue;
        };
        heard += 1;
        for line in lines {
            out.push_str(&format!("{k}\t{}\t{line}\n", songs[k][0]));
        }
    }
    std::fs::write(dir.join("looks.tsv"), out).expect("looks.tsv");
    println!(
        "{heard} of {} songs, into {}",
        songs.len(),
        dir.join("looks.tsv").display()
    );
}

/// A song's lines: each look's time; whether the count was right there (-1
/// where no beat is marked about it); whose count it was; which of the
/// numbers it is weighed by each word counts for (-1 where there is none),
/// and which against it; whether nothing was held before; and how firmly
/// the count was held then, and the lock.
fn lesson(beats: &[f64], r: &Replayed) -> Vec<String> {
    let right = Right::new(beats, &counted(&r.at));
    let place = |of: Option<usize>| of.map_or(-1, |k| k as i32);
    r.weighed
        .iter()
        .map(|w| {
            let y = match right.f((w.time - AROUND).max(0.0), w.time + AROUND) {
                None => -1,
                Some(f) => (f >= 0.9) as i32,
            };
            let hop = ((w.time / PACE).round() as usize).saturating_sub(1).min(r.at.len() - 1);
            let against = w.against.map(|is| if is { "1" } else { "0" }).join("\t");
            format!(
                "{:.2}\t{y}\t{}\t{}\t{}\t{against}\t{}\t{:.6}\t{:.4}",
                w.time,
                w.led as u8,
                place(w.word),
                place(w.other),
                w.none as u8,
                w.hold,
                r.at[hop].frame.lock
            )
        })
        .collect()
}

// ---- octave_jumps ------------------------------------------------------------

/// How fast the count shown at `t` runs against the marks about there: half
/// as fast (-1), as marked (0), twice (1), or none of these.
fn level_at(truth: &[f64], at: &[At], t: f64) -> Option<i32> {
    let last = truth.len().checked_sub(1)?;
    let k = truth.partition_point(|&b| b < t).clamp(1, last.max(1));
    let (from, to) = (k.saturating_sub(3), (k + 3).min(last));
    let beat = (truth[to] - truth[from]) / (to - from).max(1) as f64;
    let tempo = at.get((t / PACE).round() as usize)?.frame.tempo as f64;
    let octaves = (beat * tempo / 60.0).max(1e-6).log2();
    [-1, 0, 1].into_iter().find(|&o| (octaves - o as f64).abs() < 0.15)
}

/// Every jump of the grid's tempo to twice or half of what it was: when,
/// how firmly the grid had hold, for how long the tempo had stood, what the
/// count's level was against the marks before it and after, what the pulse
/// net said of the tempo, and how soon the next such jump came. For the
/// rule that says when a count that is holding lets its level change.
#[test]
#[ignore]
fn octave_jumps() {
    let pieces = real::chosen();
    let names = ["half", "as marked", "twice"];
    let name = |l: Option<i32>| l.map_or("other", |l| names[(l + 1) as usize]);
    println!(
        "set piece | at s | lock, hold before | stood s | level before > after | net: tempo against the new, sure | drums settled | next jump in s"
    );
    let rows = real::each(&pieces, |(set, beats, _, _, told): &Marked| {
        let r = replay(told, 0);
        let mut rows = Vec::new();
        let jumps: Vec<(f64, Cause)> = r
            .causes
            .iter()
            .copied()
            .filter(|(_, c)| {
                matches!(
                    c,
                    Cause::Octave | Cause::Jump | Cause::Tempo | Cause::Silence | Cause::Mind
                )
            })
            .collect();
        for (i, &(t, cause)) in jumps.iter().enumerate() {
            if cause != Cause::Octave || beats.len() < 8 || t < beats[0] || t > beats[beats.len() - 1] {
                continue;
            }
            let hop = (t / PACE).round() as usize;
            let lock = r.at[hop.saturating_sub(30).min(r.at.len() - 1)].frame.lock;
            let stood = t - i.checked_sub(1).map_or(0.0, |j| jumps[j].0);
            let (before, after) = (
                level_at(beats, &r.at, (t - 0.15).max(0.0)),
                level_at(beats, &r.at, t + 0.15),
            );
            let said = told[hop.min(told.len() - 1)].said;
            let now = r.at[(hop + 30).min(r.at.len() - 1)].frame.tempo;
            let next = jumps.get(i + 1).map_or(f64::INFINITY, |n| n.0 - t);
            let hold = r.at[hop.saturating_sub(30).min(r.at.len() - 1)].frame.hold;
            let settled = r.at[hop.min(r.at.len() - 1)].inside.settled;
            let drums = match (settled * now as f64 / 60.0).log2() {
                o if o.abs() < 0.15 => "the new",
                o if (o.abs() - 1.0).abs() < 0.15 => "the old",
                _ => "none",
            };
            let to = if said.tempo > 0.0 {
                (said.tempo / now).log2()
            } else {
                f32::NAN
            };
            rows.push((
                *set,
                t,
                lock,
                hold,
                stood,
                before,
                after,
                to,
                said.tempo_sure,
                drums,
                next,
            ));
        }
        rows
    });
    for (k, piece) in rows.iter().enumerate() {
        for (set, t, lock, hold, stood, before, after, to, sure, drums, next) in piece {
            println!(
                "{set:15} {k:3} | {t:6.1} | {lock:.2} {hold:.2} | {stood:6.1} | {:9} > {:9} | {to:+.2} {sure:.2} | {drums} | {next:6.1}",
                name(*before),
                name(*after),
            );
        }
    }
}

// ---- starts_by_kind ----------------------------------------------------------

/// What one piece's first seconds came to.
#[derive(Clone, Default)]
struct Start {
    /// The F-measure of its first ten seconds' beats (`real::early`); both
    /// two seconds at a time (`real::early_by`, `real::early_bars`); and the
    /// bars again with the shown bars carried over the hand-over until the
    /// grid claims its own.
    f: f64,
    by: [[usize; 4]; SLICES],
    bars: [[usize; 2]; SLICES],
    carried: [[usize; 2]; SLICES],
    /// When the beats and the bars settled, if they did.
    settled: [Option<f64>; 2],
    /// At each marked beat of the first ten seconds: no count yet; the net
    /// leads and the beat is wrong, the beat right and the bar wrong, or
    /// both right; the grid holds, and the same three.
    parts: [usize; 7],
    /// At the same beats, where there is a count, how fast it runs against
    /// the marks (half, as marked, twice, other), the net leading and the
    /// grid holding.
    levels: [[usize; 4]; 2],
    /// At each hand-over from the net's count to the grid's, the bar at
    /// the last marked beat before it and at the first after (kept right,
    /// lost, gained, kept wrong): at all of them, and at those where the
    /// net had set its bars. When the first hand-over was.
    turns: [[usize; 4]; 2],
    over: Option<f64>,
    /// At every marked beat, by fifths of how sure the grid was of the
    /// bars: how many, and at how many the bar was right.
    fifths: [[usize; 2]; 5],
    /// When the first hop the analyzer called music was, and how many hops
    /// it heard before that (where the grid was told from the first sound).
    live: Option<f64>,
    snap: Option<usize>,
    /// When, in the piece, the grid said that the pulse net is to begin
    /// again.
    anew: Vec<f64>,
}

fn start(truth: &Truth, r: &Replayed, snap: Option<usize>) -> Start {
    let at = &r.at;
    let frames: Vec<Frame> = at.iter().map(|a| a.frame).collect();
    let mut out = Start {
        f: real::early(truth, &frames),
        by: real::early_by(truth, &frames),
        bars: real::early_bars(truth, &frames),
        live: at.iter().position(|a| a.live).map(|i| i as f64 * PACE),
        snap,
        anew: r.anew.iter().copied().filter(|&t| t >= 0.0).collect(),
        ..Start::default()
    };
    let places = places(truth);
    let meter = truth.meter;

    // The bars carried over the hand-over, while the grid has none of its
    // own and the meter stands.
    let mut carried = frames.clone();
    let mut carry: Option<(usize, usize)> = None;
    for (i, w) in at.windows(2).enumerate() {
        let (was, now) = (&w[0], &w[1]);
        if was.frame.led && !now.frame.led {
            carry = Some((was.frame.first, was.frame.meter));
        }
        if now.frame.led || now.inside.claimed || carry.is_some_and(|c| c.1 != now.frame.meter) {
            carry = None;
        }
        if let Some((first, _)) = carry {
            carried[i + 1].first = first;
        }
    }
    out.carried = real::early_bars(truth, &carried);

    // When the beats settled: the first marked beat from which eight
    // running are counted.
    let heard = counted(at);
    let (hit, _) = matched(&truth.beats, &heard);
    out.settled[0] = (0..truth.beats.len().saturating_sub(7))
        .find(|&k| hit[k..k + 8].iter().all(|&h| h))
        .map(|k| truth.beats[k]);
    // And the bars: the first marked first beat from which two bars
    // running have the count on one there.
    if !places.is_empty() {
        out.settled[1] = truth
            .downbeats
            .windows(2)
            .find(|w| w.iter().all(|&d| bar_right(&frames, d, 0, meter)))
            .map(|w| w[0]);
    }

    // Each marked beat of the first ten seconds, by who counts and what is
    // right.
    let early: Vec<f64> = truth.beats.iter().copied().filter(|&t| t < WARM).collect();
    let heard_early: Vec<f64> = heard.iter().copied().filter(|&t| t < WARM).collect();
    let (hit_early, _) = matched(&early, &heard_early);
    for (k, &t) in early.iter().enumerate() {
        let Some(a) = at.get((t / PACE).round() as usize) else {
            continue;
        };
        let bar = places.get(k).is_some_and(|&p| bar_right(&frames, t, p, meter));
        let who = if a.frame.led { 1 } else { 4 };
        let part = match (a.inside.counting, hit_early[k], bar) {
            (false, _, _) => 0,
            (true, false, _) => who,
            (true, true, false) => who + 1,
            (true, true, true) => who + 2,
        };
        out.parts[part] += 1;
        // (Against the marked beat's own length, to within a ninth of a
        // doubling.)
        let next = truth
            .beats
            .get(k + 1)
            .or(k.checked_sub(1).and_then(|j| truth.beats.get(j)));
        if let (true, Some(&other)) = (a.inside.counting, next) {
            let ratio = (other - t).abs() * a.frame.tempo as f64 / 60.0;
            let octaves = ratio.max(1e-6).log2();
            let level = [-1.0, 0.0, 1.0]
                .iter()
                .position(|&o: &f64| (octaves - o).abs() < 0.15)
                .unwrap_or(3);
            out.levels[if a.frame.led { 0 } else { 1 }][level] += 1;
        }
    }

    // How often the bar is right, by how sure the grid was of it.
    for (k, &t) in truth.beats.iter().enumerate() {
        let (Some(f), Some(&place)) = (frames.get((t / PACE).round() as usize), places.get(k)) else {
            continue;
        };
        let fifth = &mut out.fifths[((f.bar_sure * 5.0) as usize).min(4)];
        fifth[0] += 1;
        fifth[1] += bar_right(&frames, t, place, meter) as usize;
    }

    // The bars at each hand-over.
    for (i, w) in at.windows(2).enumerate() {
        if !(w[0].frame.led && !w[1].frame.led) {
            continue;
        }
        let t = w[1].frame.t;
        out.over.get_or_insert(t);
        let k = truth.beats.partition_point(|&b| b < t);
        if k == 0 || k >= truth.beats.len() || places.is_empty() {
            continue;
        }
        let (before, after) = (truth.beats[k - 1], truth.beats[k]);
        if t - before > 2.0 || after - t > 2.0 {
            continue;
        }
        let turn = match (
            bar_right(&frames, before, places[k - 1], meter),
            bar_right(&frames, after, places[k], meter),
        ) {
            (true, true) => 0,
            (true, false) => 1,
            (false, true) => 2,
            (false, false) => 3,
        };
        out.turns[0][turn] += 1;
        if at[i].inside.led_set {
            out.turns[1][turn] += 1;
        }
    }
    out
}

/// One piece to replay: which kind of start it stands for; its marks;
/// what the grid is told of it; how many hops of silence go before it, and
/// how many hops of what it is told come before the song itself; and
/// whether the grid is told the song from its first sound.
struct Job<'a> {
    kind: usize,
    truth: Truth,
    told: &'a [Told],
    silence: usize,
    from: usize,
    first_sound: bool,
}

const KINDS: [&str; 15] = [
    "excerpt (Ballroom)",
    "from 0 (RWC)",
    "heard to begin (RWC)",
    "heard to begin, afresh (RWC)",
    "band from 0",
    "band heard to begin",
    "idea: heard to begin, grid from the first sound",
    "idea: afresh, grid from the first sound",
    "demo from 0, afresh",
    "demo heard to begin, afresh",
    "band heard to begin, afresh",
    "after another, 2 s between, afresh (RWC)",
    "after another, straight on, afresh (RWC)",
    "band after another, 2 s between, afresh",
    "band after another, straight on, afresh",
];

/// The demo's tempo (demo.rs `BPM`): its beats fall from its first sample,
/// in bars of four.
const DEMO_BPM: f64 = 124.0;

/// Beats and bars in the first ten seconds of a song, by how the song
/// began: an excerpt (Ballroom: no start at all, cut from a song), a song
/// from its first sample (RWC), a song heard to begin (2 s of silence
/// before it: the hops kept of it, and heard afresh, the pulse net then
/// beginning again after the silence as it does in the app), and the
/// band's songs; and the grid told each song heard to begin from its first
/// sound, the analyzer's ninth of a second before it calls the sound music
/// included; the app's demo and the band's songs heard afresh; and each
/// heard afresh after the first 40 s of another (the one `after_another`
/// pairs it with), with 2 s of silence between and with none. The excerpt
/// and from-0 rows are `known_beats`' as it plays. (With
/// `BUTTERCANDY_NET_AFRESH=0` the rows heard afresh after a silence are
/// heard by a pulse net that does not begin again after it, and with
/// `BUTTERCANDY_SILENCE_RESTART=0` by one that begins again only once the
/// music is back.)
#[test]
#[ignore]
fn starts_by_kind() {
    let pieces = real::chosen();
    let held = std::env::var("BUTTERCANDY_HELD").is_ok() as usize;
    let files: Vec<_> = real::rwc()
        .into_iter()
        .enumerate()
        .filter(|(i, _)| i % 2 == held)
        .map(|(_, f)| f)
        .collect();
    let songs: Vec<&Marked> = pieces.iter().filter(|p| p.0 == "rwc-p").collect();
    assert_eq!(files.len(), songs.len(), "the RWC songs and their files");
    let gap = (GAP / PACE) as usize;
    let afresh: Vec<Vec<Told>> = real::each(&files, |(name, audio, _)| {
        let sound = player::decode(audio, band::RATE).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut heard = vec![0.0; 2 * (GAP * band::RATE as f64) as usize];
        heard.extend_from_slice(&sound[..sound.len().min(2 * (FRESH * band::RATE as f64) as usize)]);
        real::told(&heard)
    });
    let tracks: Vec<Track> = band::SONGS.iter().map(|name| band::song(name)).collect();
    let band_told = real::all_told("band.told", &tracks, |song| song.audio.clone());
    // Heard afresh after a silence: the first seconds of each, behind 2 s
    // of nothing.
    let silence = vec![0.0; 2 * (GAP * band::RATE as f64) as usize];
    let behind = |audio: &[f32]| -> Vec<f32> {
        let mut all = silence.clone();
        all.extend_from_slice(&audio[..audio.len().min(2 * (FRESH * band::RATE as f64) as usize)]);
        all
    };
    let band_afresh: Vec<Vec<Told>> = real::each(&tracks, |track| real::told(&behind(&track.audio)));
    // Heard afresh after another: the first `BEFORE` seconds of the piece
    // `after_another` pairs each with, then 2 s of nothing or none, then
    // the piece's first seconds; and the hop at which the piece begins.
    let after = |before: &[f32], piece: &[f32], between: bool| -> (Vec<Told>, usize) {
        let mut heard = before[..before.len().min(2 * (BEFORE * band::RATE as f64) as usize)].to_vec();
        if between {
            heard.extend_from_slice(&silence);
        }
        let from = (heard.len() / 2) as f64 / (PACE * band::RATE as f64);
        heard.extend_from_slice(&piece[..piece.len().min(2 * (FRESH * band::RATE as f64) as usize)]);
        (real::told(&heard), from.round() as usize)
    };
    let paired = |i: usize, n: usize| (i + n / 2 + 3) % n;
    let pairs: Vec<(usize, bool)> = (0..files.len()).flat_map(|i| [(i, true), (i, false)]).collect();
    let after_rwc: Vec<(Vec<Told>, usize)> = real::each(&pairs, |&(i, between)| {
        let decode = |(name, audio, _): &(String, std::path::PathBuf, [std::path::PathBuf; 3])| {
            player::decode(audio, band::RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
        };
        after(&decode(&files[paired(i, files.len())]), &decode(&files[i]), between)
    });
    let band_pairs: Vec<(usize, bool)> = (0..tracks.len()).flat_map(|i| [(i, true), (i, false)]).collect();
    let after_band: Vec<(Vec<Told>, usize)> = real::each(&band_pairs, |&(i, between)| {
        after(&tracks[paired(i, tracks.len())].audio, &tracks[i].audio, between)
    });
    let demo = crate::audio::ahead::tests::demo_audio(None, FRESH);
    let demo_told = [real::told(&demo), real::told(&behind(&demo))];
    let demo_truth = demo_marks(FRESH);

    let truth_of = |(_, beats, firsts, meter, told): &Marked| Truth {
        seconds: told.len() as f64 * PACE,
        beats: beats.clone(),
        downbeats: firsts.clone(),
        meter: *meter,
        ..Truth::default()
    };
    let mut jobs: Vec<Job> = Vec::new();
    for p in pieces.iter().filter(|p| p.0 != "rwc-p") {
        jobs.push(Job {
            kind: 0,
            truth: truth_of(p),
            told: &p.4,
            silence: 0,
            from: 0,
            first_sound: false,
        });
    }
    for (p, fresh) in songs.iter().copied().zip(&afresh) {
        for (kind, silence, first_sound) in [(1, 0, false), (2, gap, false), (6, gap, true)] {
            jobs.push(Job {
                kind,
                truth: truth_of(p),
                told: &p.4,
                silence,
                from: silence,
                first_sound,
            });
        }
        for (kind, first_sound) in [(3, false), (7, true)] {
            jobs.push(Job {
                kind,
                truth: truth_of(p),
                told: fresh,
                silence: 0,
                from: gap,
                first_sound,
            });
        }
    }
    for ((i, between), (told, from)) in pairs.iter().zip(&after_rwc) {
        jobs.push(Job {
            kind: if *between { 11 } else { 12 },
            truth: truth_of(songs[*i]),
            told,
            silence: 0,
            from: *from,
            first_sound: false,
        });
    }
    for ((i, between), (told, from)) in band_pairs.iter().zip(&after_band) {
        if tracks[*i].truth.beats.is_empty() {
            continue;
        }
        jobs.push(Job {
            kind: if *between { 13 } else { 14 },
            truth: tracks[*i].truth.clone(),
            told,
            silence: 0,
            from: *from,
            first_sound: false,
        });
    }
    for (kind, told) in [8, 9].into_iter().zip(&demo_told) {
        jobs.push(Job {
            kind,
            truth: demo_truth.clone(),
            told,
            silence: 0,
            from: if kind == 9 { gap } else { 0 },
            first_sound: false,
        });
    }
    for ((track, told), fresh) in tracks.iter().zip(&band_told).zip(&band_afresh) {
        if track.truth.beats.is_empty() {
            continue;
        }
        jobs.push(Job {
            kind: 10,
            truth: track.truth.clone(),
            told: fresh,
            silence: 0,
            from: gap,
            first_sound: false,
        });
        for (kind, silence) in [(4, 0), (5, gap)] {
            jobs.push(Job {
                kind,
                truth: track.truth.clone(),
                told,
                silence,
                from: silence,
                first_sound: false,
            });
        }
    }
    let scores = real::each(&jobs, |job| {
        let mut told = quiet(job.silence);
        told.extend_from_slice(job.told);
        let snap = if job.first_sound {
            from_first_sound(&mut told[job.from..])
        } else {
            None
        };
        start(&job.truth, &replay(&told, job.from), snap)
    });

    let pct = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
    println!(
        "kind                                           pieces | beats F | of the beats counted, 0-2 2-4 4-6 6-8 8-10 s | bars right | 0-2 2-4 4-6 6-8 8-10 s | carried"
    );
    let mut turns_pooled = [[0; 4]; 2];
    for (kind, name) in KINDS.iter().enumerate() {
        let of: Vec<&Start> = jobs
            .iter()
            .zip(&scores)
            .filter(|(j, _)| j.kind == kind)
            .map(|(_, s)| s)
            .collect();
        if of.is_empty() {
            continue;
        }
        let n = of.len();
        let f = 100.0 * of.iter().map(|s| s.f).sum::<f64>() / n as f64;
        let add = |pick: &dyn Fn(&Start) -> usize| of.iter().map(|&s| pick(s)).sum::<usize>();
        let slices: Vec<String> = (0..SLICES)
            .map(|i| {
                format!(
                    "{:3.0}",
                    pct(add(&|s: &Start| s.by[i][1]), add(&|s: &Start| s.by[i][0]))
                )
            })
            .collect();
        let bars = |carried: bool| {
            let pick = |s: &Start, i: usize, j: usize| if carried { s.carried[i][j] } else { s.bars[i][j] };
            let all: Vec<[usize; 2]> = (0..SLICES)
                .map(|i| [add(&|s: &Start| pick(s, i, 0)), add(&|s: &Start| pick(s, i, 1))])
                .collect();
            let (marked, right) = all.iter().fold((0, 0), |(m, r), b| (m + b[0], r + b[1]));
            (
                pct(right, marked),
                all.iter()
                    .map(|b| format!("{:3.0}", pct(b[1], b[0])))
                    .collect::<Vec<_>>(),
            )
        };
        let ((shown, by), (carried, _)) = (bars(false), bars(true));
        println!(
            "{name:46} {n:6} | {f:7.1} | {}               | {shown:9.1}% | {}       | {carried:6.1}%",
            slices.join(" "),
            by.join(" ")
        );
    }
    println!(
        "\nkind                                           | beats settle: median, not in 10 s | bars settle: median, not in 10 s | first hand-over: median, none"
    );
    for (kind, name) in KINDS.iter().enumerate() {
        let of: Vec<&Start> = jobs
            .iter()
            .zip(&scores)
            .filter(|(j, _)| j.kind == kind)
            .map(|(_, s)| s)
            .collect();
        if of.is_empty() {
            continue;
        }
        let median = |pick: &dyn Fn(&Start) -> Option<f64>| {
            let mut all: Vec<f64> = of.iter().map(|&s| pick(s).unwrap_or(f64::INFINITY)).collect();
            all.sort_by(f64::total_cmp);
            let late = all.iter().filter(|&&t| t >= WARM).count();
            (all[all.len() / 2], 100.0 * late as f64 / all.len() as f64)
        };
        let (b, bl) = median(&|s: &Start| s.settled[0]);
        let (r, rl) = median(&|s: &Start| s.settled[1]);
        let mut over: Vec<f64> = of.iter().filter_map(|s| s.over).collect();
        over.sort_by(f64::total_cmp);
        println!(
            "{name:46} | {b:6.2} s {bl:5.1}%                    | {r:6.2} s {rl:5.1}%                   | {:5.2} s {}",
            over.get(over.len() / 2).copied().unwrap_or(f64::NAN),
            of.len() - over.len()
        );
    }
    println!(
        "\nkind                                           | at the marked beats of the first 10 s, %: no count | net leads: beat wrong, bar wrong, right | grid holds: beat wrong, bar wrong, right"
    );
    for (kind, name) in KINDS.iter().enumerate() {
        let of: Vec<&Start> = jobs
            .iter()
            .zip(&scores)
            .filter(|(j, _)| j.kind == kind)
            .map(|(_, s)| s)
            .collect();
        if of.is_empty() {
            continue;
        }
        let parts: [usize; 7] = std::array::from_fn(|k| of.iter().map(|s| s.parts[k]).sum());
        let all: usize = parts.iter().sum();
        let p: Vec<String> = parts.iter().map(|&x| format!("{:4.1}", pct(x, all))).collect();
        println!(
            "{name:46} | {}                                         | {} {} {}                          | {} {} {}",
            p[0], p[1], p[2], p[3], p[4], p[5], p[6]
        );
    }
    println!(
        "\nkind                                           | at the same beats, % of those with a count: the net leads at half, as marked, twice, other | the grid holds at the same"
    );
    for (kind, name) in KINDS.iter().enumerate() {
        let of: Vec<&Start> = jobs
            .iter()
            .zip(&scores)
            .filter(|(j, _)| j.kind == kind)
            .map(|(_, s)| s)
            .collect();
        if of.is_empty() {
            continue;
        }
        let levels: [[usize; 4]; 2] =
            std::array::from_fn(|w| std::array::from_fn(|k| of.iter().map(|s| s.levels[w][k]).sum()));
        let all: usize = levels.iter().flatten().sum();
        let row = |w: usize| {
            levels[w]
                .iter()
                .map(|&n| format!("{:4.1}", pct(n, all)))
                .collect::<Vec<_>>()
                .join(" ")
        };
        println!(
            "{name:46} | {}                                            | {}",
            row(0),
            row(1)
        );
    }
    println!(
        "\nkind                                           | hand-overs: kept right, lost, gained, kept wrong | where the net had set its bars"
    );
    for (kind, name) in KINDS.iter().enumerate() {
        let of: Vec<&Start> = jobs
            .iter()
            .zip(&scores)
            .filter(|(j, _)| j.kind == kind)
            .map(|(_, s)| s)
            .collect();
        if of.is_empty() {
            continue;
        }
        let turns: [[usize; 4]; 2] =
            std::array::from_fn(|w| std::array::from_fn(|k| of.iter().map(|s| s.turns[w][k]).sum()));
        if kind <= 1 {
            for (pooled, own) in turns_pooled.iter_mut().zip(&turns) {
                for (p, o) in pooled.iter_mut().zip(own) {
                    *p += o;
                }
            }
        }
        println!(
            "{name:46} | {:4} {:4} {:4} {:4}                              | {:4} {:4} {:4} {:4}",
            turns[0][0], turns[0][1], turns[0][2], turns[0][3], turns[1][0], turns[1][1], turns[1][2], turns[1][3]
        );
    }
    println!(
        "\nkind                                           | the bar right at marked beats, by fifths of bar_sure (right, of the beats)"
    );
    for (kind, name) in KINDS.iter().enumerate() {
        let of: Vec<&Start> = jobs
            .iter()
            .zip(&scores)
            .filter(|(j, _)| j.kind == kind)
            .map(|(_, s)| s)
            .collect();
        if of.is_empty() {
            continue;
        }
        let fifths: [[usize; 2]; 5] =
            std::array::from_fn(|q| std::array::from_fn(|k| of.iter().map(|s| s.fifths[q][k]).sum()));
        let all: usize = fifths.iter().map(|q| q[0]).sum();
        let row: Vec<String> = fifths
            .iter()
            .enumerate()
            .map(|(q, n)| {
                format!(
                    "{:.1}-{:.1}: {:.0}% of {:.0}%",
                    q as f64 / 5.0,
                    (q + 1) as f64 / 5.0,
                    pct(n[1], n[0]),
                    pct(n[0], all)
                )
            })
            .collect();
        println!("{name:46} | {}", row.join("; "));
    }
    println!(
        "Ballroom and RWC pooled: the hand-over loses {} bars and gains {} (where the net had set its bars: loses {}, gains {}); stage A's rule for C1 (lost more than gained): {}",
        turns_pooled[0][1],
        turns_pooled[0][2],
        turns_pooled[1][1],
        turns_pooled[1][2],
        if turns_pooled[0][1] > turns_pooled[0][2] {
            "go"
        } else {
            "stop"
        }
    );

    // What the analyzer did at each song's start.
    let of = |kind: usize| -> Vec<&Start> {
        jobs.iter()
            .zip(&scores)
            .filter(|(j, _)| j.kind == kind)
            .map(|(_, s)| s)
            .collect()
    };
    let from0 = of(1);
    let short = from0.iter().filter(|s| s.live.is_some_and(|t| t < 1.0)).count();
    println!(
        "\nRWC from 0: the first hop called music is under 1 s in for {short} of {} songs (there the kept hops' pulse net heard the song from its first sample, not begun again a ninth of a second after its first sound as it is after a silence)",
        from0.len()
    );
    for kind in [6, 7] {
        let mut snaps: Vec<usize> = of(kind).iter().filter_map(|s| s.snap).collect();
        snaps.sort_unstable();
        println!(
            "{}: hops from the first sound to the first called music, median {}, least {}, most {} ({} songs)",
            KINDS[kind],
            snaps.get(snaps.len() / 2).copied().unwrap_or(0),
            snaps.first().copied().unwrap_or(0),
            snaps.last().copied().unwrap_or(0),
            snaps.len()
        );
    }
    // Where the grid's hush lasts `LET_GO` inside a piece, the pulse net
    // begins again there (with the silence restart, while it is still
    // silent): the hops kept of such pieces are of the hearing before.
    for kind in [0, 1, 4] {
        let all = of(kind);
        let mut first: Vec<f64> = all.iter().filter_map(|s| s.anew.first().copied()).collect();
        first.sort_by(f64::total_cmp);
        println!(
            "{}: the grid's hush lasts LET_GO in {} of {} pieces (first at {})",
            KINDS[kind],
            first.len(),
            all.len(),
            first.iter().map(|t| format!("{t:.1}")).collect::<Vec<_>>().join(" ")
        );
    }
    println!(
        "checks against known_beats as it plays (chosen half): excerpt 72.5 F, 40.3% bars; from 0 77.5 F, 59.1% bars"
    );
}

/// The demo's marks: its beats fall from its first sample, in bars of four.
fn demo_marks(seconds: f64) -> Truth {
    let beat = 60.0 / DEMO_BPM;
    let every = |step: f64| (0..).map(|k| k as f64 * step).take_while(|&t| t < seconds).collect();
    Truth {
        seconds,
        beats: every(beat),
        downbeats: every(4.0 * beat),
        meter: 4,
        ..Truth::default()
    }
}

/// The silences the demo is heard behind (`demo_starts`), in seconds: none,
/// and from a little over the second that begins everything again.
const SILENCES: [f64; 7] = [0.0, 1.2, 1.5, 2.0, 3.0, 5.0, 10.0];

/// The demo's first 20 s, heard afresh from its first sample and behind
/// silences of several lengths. It begins without drums, the grid takes
/// hold of it at half its tempo or so, and the drums put it right once
/// they come in (7.7 s): whatever steadies the count must not make that
/// later. For each: the beats and bars of the first ten seconds, when the
/// grid took hold, when its beats and bars settled, and beat by beat what
/// was right and at what level the count ran.
#[test]
#[ignore]
fn demo_starts() {
    let demo = crate::audio::ahead::tests::demo_audio(None, FRESH);
    let truth = demo_marks(FRESH);
    println!("silence | beats F, bars right in 10 s | hold from | beats settle | bars settle | at 124 for good from");
    let rows = real::each(&SILENCES, |&gap| {
        let mut heard = vec![0.0; 2 * (gap * band::RATE as f64) as usize];
        heard.extend_from_slice(&demo);
        let from = (gap / PACE).round() as usize;
        let told = real::told(&heard);
        let r = replay(&told, from);
        let s = start(&truth, &r, None);
        let (marked, right) = s.bars.iter().fold((0, 0), |(m, r), b| (m + b[0], r + b[1]));
        let near = |a: &At| (a.frame.tempo as f64 / DEMO_BPM).log2().abs() < 0.06;
        let good =
            r.at.iter()
                .rposition(|a| !near(a))
                .map_or(0.0, |i| (i + 1) as f64 * PACE);
        let secs = |t: Option<f64>| t.map_or("-".to_string(), |t| format!("{t:.2} s"));
        let heard = counted(&r.at);
        let (hit, _) = matched(&truth.beats, &heard);
        let frames: Vec<Frame> = r.at.iter().map(|a| a.frame).collect();
        let (mut beats, mut levels, mut net, mut holds) = (String::new(), String::new(), String::new(), String::new());
        let level = |tempo: f64| match (tempo / DEMO_BPM).log2() {
            o if o.abs() < 0.1 => '1',
            o if (o + 1.0).abs() < 0.1 => 'h',
            o if (o - 1.0).abs() < 0.1 => '2',
            _ => '?',
        };
        for (k, &t) in truth.beats.iter().enumerate() {
            let bar = bar_right(&frames, t, k % 4, 4);
            beats.push(match (hit[k], bar) {
                (false, _) => '.',
                (true, false) => 'b',
                (true, true) => 'B',
            });
            let hop = (t / PACE).round() as usize;
            levels.push(frames.get(hop).map_or(' ', |f| level(f.tempo as f64)));
            net.push(told.get(from + hop).map_or(' ', |h| level(h.said.tempo as f64)));
            let tenth = |f: &Frame| char::from_digit((10.0 * f.hold).min(9.0) as u32, 10);
            holds.push(frames.get(hop).and_then(tenth).unwrap_or(' '));
        }
        let why: Vec<String> = r.causes.iter().map(|(t, c)| format!("{c:?} {t:.1}")).collect();
        format!(
            "{gap:5.1} s | {:5.1}  {right} of {marked} | {} | {} | {} | {good:.2} s\n        beats {beats}\n        level {levels}\n        net   {net}\n        hold  {holds}\n        {}",
            100.0 * s.f,
            secs(s.over),
            secs(s.settled[0]),
            secs(s.settled[1]),
            why.join(", ")
        )
    });
    println!("{}", rows.join("\n"));
}

/// What is kept of a song of the band's as it is heard for the scoreboard,
/// and its score (trials/mod.rs).
#[derive(Default)]
pub struct Band {}

/// The analyzer after a frame of the song, `t` seconds in.
pub fn band_frame(_band: &mut Band, _t: f64, _a: &Analysis) {}

/// The song heard through, against what is known of it (`track.truth`).
pub fn band_song(_band: &mut Band, _track: &Track) {}

/// The lines for the band's songs heard at one frame rate (`set`), after
/// the scoreboard's own.
pub fn band_lines(_set: &str, _songs: &[(&Score, &Band)], _lines: &mut Vec<String>) {}
