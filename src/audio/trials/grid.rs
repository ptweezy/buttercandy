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
use crate::audio::grid::{Cause, Grid, Inside, Told};
use crate::audio::judge::{Frame, Score};
use crate::audio::player;
use crate::audio::real::{self, Marked, SLICES, WARM};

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
    at: Vec<At>,
    causes: Vec<(f64, Cause)>,
    songs: Vec<f64>,
    /// When the grid said that the pulse net is to begin again.
    anew: Vec<f64>,
}

/// A fresh grid told `told` hop by hop (as `real::replay` tells one),
/// kept from hop `from` on, its times counted from there.
fn replay(told: &[Told], from: usize) -> Replayed {
    let mut grid = Grid::new();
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
                hold: grid.lock,
                bar_sure: 0.0,
                led: grid.led(),
            },
            inside: grid.inside(),
            live: hop.live,
        });
    }
    Replayed {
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

/// What the readers of one piece did in its middle.
#[derive(Clone, Default)]
struct Holds {
    minutes: f64,
    /// Falls of the lock through the Duel's 0.6, and of those with the
    /// count right both sides; the same of the grid's losing hold.
    lets: [usize; 2],
    held: [usize; 2],
    /// The Duel's phrases started over (from the gate, from a move of the
    /// first beat): all; with the count right both sides; after a phrase
    /// line had been moved (16 beats or more running).
    restarts: [[usize; 2]; 3],
    /// Moments taken: in all; the count right, and of those the lock
    /// under 0.6; the count wrong (`F*` under 0.5), and of those the lock
    /// at 0.6 or more.
    samples: [usize; 5],
    /// The Brier score of the lock and of the hold as forecasts of the
    /// count right (summed); and by tenths of the lock, how many, the lock
    /// summed, how many right.
    brier: [f64; 2],
    tenths: [[f64; 3]; 10],
    /// Count-wrong stretches of 4 s or more: how many; their moments after
    /// the first 2 s; of those, under 0.6.
    wrong: [usize; 3],
    /// Silences of a second or more: how many; let go within 1.5 s.
    silences: [usize; 2],
    /// Why each reader let go: the Duel's rule, the grid's hold.
    why: [[usize; WHY.len()]; 2],
    /// Stretches of 8 marked beats or more where the comb gave the count
    /// under half its support: how far the count ran from the marks, a
    /// beat (and over how many beats).
    drift: Vec<(f64, usize)>,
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
        let fell = was.frame.lock >= DUEL && now.frame.lock < DUEL;
        let lost = was.inside.held && !now.inside.held;
        if fell || lost {
            let ok = right.both_sides(t) as usize;
            let cause = why(r, i + 1);
            if fell {
                out.lets[0] += 1;
                out.lets[1] += ok;
                out.why[0][cause] += 1;
            }
            if lost {
                out.held[0] += 1;
                out.held[1] += ok;
                out.why[1][cause] += 1;
            }
        }
    }

    // The Duel's phrases, as `advance` keeps them (duel.rs).
    let (mut first, mut barred) = (at[0].frame.first, 0.0);
    for a in at {
        let f = &a.frame;
        if f.first != first || f.lock < DUEL {
            if barred > 0.0 && span.contains(&f.t) {
                let from = (f.lock >= DUEL) as usize;
                out.restarts[0][from] += 1;
                out.restarts[1][from] += right.both_sides(f.t) as usize;
                out.restarts[2][from] += (barred >= 16.0) as usize;
            }
            (first, barred) = (f.first, 0.0);
        } else {
            barred += PACE * f.tempo.max(1.0) as f64 / 60.0;
        }
    }

    // Moments, twenty a second.
    let mut run: Vec<bool> = Vec::new();
    let close = |run: &mut Vec<bool>, wrong: &mut [usize; 3]| {
        if run.len() as f64 >= AROUND * SAMPLES {
            let after = &run[(2.0 * SAMPLES) as usize..];
            wrong[0] += 1;
            wrong[1] += after.len();
            wrong[2] += after.iter().filter(|&&l| l).count();
        }
        run.clear();
    };
    let moments = ((span.end - span.start) * SAMPLES) as usize;
    for s in 0..moments {
        let t = span.start + s as f64 / SAMPLES;
        let i = ((t / PACE).round() as usize).saturating_sub(1).min(at.len() - 1);
        let (lock, hold) = (at[i].frame.lock, at[i].frame.hold);
        // (Where no beat is marked, there is nothing to be right about.)
        let Some(f) = right.f(t - AROUND, t + AROUND) else {
            close(&mut run, &mut out.wrong);
            continue;
        };
        let (good, bad, sure) = (f >= 0.9, f < 0.5, lock >= DUEL);
        out.samples[0] += 1;
        out.samples[1] += good as usize;
        out.samples[2] += (good && !sure) as usize;
        out.samples[3] += bad as usize;
        out.samples[4] += (bad && sure) as usize;
        let y = good as u8 as f64;
        out.brier[0] += (lock as f64 - y).powi(2);
        out.brier[1] += (hold as f64 - y).powi(2);
        let tenth = &mut out.tenths[((lock * 10.0) as usize).min(9)];
        tenth[0] += 1.0;
        tenth[1] += lock as f64;
        tenth[2] += y;
        if bad {
            run.push(!sure);
        } else {
            close(&mut run, &mut out.wrong);
        }
    }
    close(&mut run, &mut out.wrong);

    // Silences of a second or more begun in the span.
    let mut i = 0;
    while i < at.len() {
        if at[i].live {
            i += 1;
            continue;
        }
        let end = (i..at.len()).find(|&j| at[j].live).unwrap_or(at.len());
        if (end - i) as f64 * PACE >= 1.0 && span.contains(&at[i].frame.t) {
            out.silences[0] += 1;
            let soon = (1.5 / PACE) as usize;
            out.silences[1] += at[i..(i + soon).min(at.len())].iter().any(|a| a.frame.lock < DUEL) as usize;
        }
        i = end;
    }

    // How far the count runs from the marks where the comb hardly holds
    // it: at successive marked beats, the count shown and the comb's aim
    // for the lock.
    let marks: Vec<(f64, f32)> = truth
        .beats
        .iter()
        .filter(|&&t| span.contains(&t))
        .filter_map(|&t| {
            let a = at.get((t / PACE).round() as usize)?;
            let [stands, catches, steady] = a.inside.looked;
            Some((a.frame.beats, (stands * catches).sqrt() * steady))
        })
        .collect();
    let mut stretch: Vec<f64> = Vec::new();
    let mut end = |stretch: &mut Vec<f64>| {
        if stretch.len() > 8 {
            let n = stretch.len() - 1;
            let ran = stretch[n] - stretch[0];
            out.drift.push(((ran - n as f64).abs() / n as f64, n));
        }
        stretch.clear();
    };
    for &(count, aim) in &marks {
        let steps = stretch.last().is_none_or(|&was| (0.75..=1.25).contains(&(count - was)));
        if aim >= 0.5 || !steps {
            end(&mut stretch);
        }
        if aim < 0.5 {
            stretch.push(count);
        }
    }
    end(&mut stretch);
    out
}

/// Today's readers replayed on the chosen half, Ballroom and RWC as they
/// are (clean): how often each lets go of a count that was right, how
/// often the Duel starts its phrases over, how well the lock forecasts a
/// right count, and why it falls.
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
        let minutes: f64 = of.iter().map(|h| h.minutes).sum();
        let sum = |f: &dyn Fn(&Holds) -> usize| of.iter().map(|&h| f(h)).sum::<usize>();
        let rate = |n: usize| n as f64 / minutes.max(1e-9);
        let pct = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
        println!(
            "\n{set}: {} pieces, {minutes:.1} minutes judged (from 10 s or 4 s after the first marked beat, to 4 s before the last)",
            of.len()
        );
        let (lets, false_lets) = (sum(&|h: &Holds| h.lets[0]), sum(&|h: &Holds| h.lets[1]));
        let (held, held_false) = (sum(&|h: &Holds| h.held[0]), sum(&|h: &Holds| h.held[1]));
        println!(
            "  let go, the Duel's rule (lock falls through 0.6): {lets} ({:.2} a minute), with the count right both sides {false_lets} ({:.3} a minute)",
            rate(lets),
            rate(false_lets)
        );
        println!(
            "  let go, the grid's own hold: {held} ({:.2} a minute), with the count right both sides {held_false} ({:.3} a minute)",
            rate(held),
            rate(held_false)
        );
        let restarts = |k: usize| [0, 1].map(|from| sum(&|h: &Holds| h.restarts[k][from]));
        let [all_r, right_r, phrase_r] = [restarts(0), restarts(1), restarts(2)];
        println!(
            "  the Duel's phrases started over: {} ({:.2} a minute; {} from the gate, {} from a move of the first beat); with the count right both sides {} ({:.2} a minute); after a phrase line was moved {} ({:.2} a minute)",
            all_r[0] + all_r[1],
            rate(all_r[0] + all_r[1]),
            all_r[0],
            all_r[1],
            right_r[0] + right_r[1],
            rate(right_r[0] + right_r[1]),
            phrase_r[0] + phrase_r[1],
            rate(phrase_r[0] + phrase_r[1]),
        );
        let s: [usize; 5] = std::array::from_fn(|k| sum(&|h: &Holds| h.samples[k]));
        println!(
            "  of the time judged: count right {:.1}%, right but under 0.6 {:.1}% ({:.1}% of the right time); count wrong {:.1}%, wrong but 0.6 or more {:.1}% ({:.1}% of the wrong time)",
            pct(s[1], s[0]),
            pct(s[2], s[0]),
            pct(s[2], s[1]),
            pct(s[3], s[0]),
            pct(s[4], s[0]),
            pct(s[4], s[3]),
        );
        let brier = [0, 1].map(|k| of.iter().map(|h| h.brier[k]).sum::<f64>() / s[0].max(1) as f64);
        let tenths: Vec<String> = (0..10)
            .map(|k| {
                let n: f64 = of.iter().map(|h| h.tenths[k][0]).sum();
                let right: f64 = of.iter().map(|h| h.tenths[k][2]).sum();
                format!(
                    "{:.1}: {:.0}% of {:.1}%",
                    k as f64 / 10.0,
                    100.0 * right / n.max(1.0),
                    100.0 * n / s[0].max(1) as f64
                )
            })
            .collect();
        println!(
            "  as a forecast of the count right: Brier of the lock {:.3}, of the hold {:.3}; the lock by tenths (right, of the time): {}",
            brier[0],
            brier[1],
            tenths.join("; ")
        );
        let w: [usize; 3] = std::array::from_fn(|k| sum(&|h: &Holds| h.wrong[k]));
        let quiet: [usize; 2] = std::array::from_fn(|k| sum(&|h: &Holds| h.silences[k]));
        println!(
            "  count-wrong stretches of 4 s or more: {}, after their first 2 s under 0.6 {:.1}% of the time; silences of 1 s or more: {}, let go within 1.5 s {}",
            w[0],
            pct(w[2], w[1]),
            quiet[0],
            quiet[1]
        );
        for (k, reader) in ["the Duel's rule", "the grid's hold"].iter().enumerate() {
            let why: Vec<String> = WHY
                .iter()
                .enumerate()
                .map(|(c, name)| (name, sum(&|h: &Holds| h.why[k][c])))
                .filter(|(_, n)| *n > 0)
                .map(|(name, n)| format!("{name} {n}"))
                .collect();
            println!("  why {reader} let go: {}", why.join(", "));
        }
        let mut drift: Vec<(f64, usize)> = of.iter().flat_map(|h| h.drift.iter().copied()).collect();
        drift.sort_by(|a, b| a.0.total_cmp(&b.0));
        let beats: usize = drift.iter().map(|d| d.1).sum();
        let at = |q: f64| drift.get((q * drift.len() as f64) as usize).map_or(f64::NAN, |d| d.0);
        println!(
            "  the count where the comb holds it under half: {} stretches of 8 marked beats or more ({beats} beats), off the marks by {:.4} of a beat a beat at the median, {:.4} at the 90th percentile",
            drift.len(),
            at(0.5),
            at(0.9)
        );
        if set == "rwc-p" {
            let go = rate(false_lets) >= 0.1 || rate(all_r[0] + all_r[1]) >= 0.2;
            println!(
                "  stage A's rule for the hold (false let-gos at least 0.1 a minute, or restarts at least 0.2): {}",
                if go { "go" } else { "stop" }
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
        let r = replay(&real::told(&heard), (gap / PACE).round() as usize);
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
        let (mut beats, mut levels) = (String::new(), String::new());
        for (k, &t) in truth.beats.iter().enumerate() {
            let bar = bar_right(&frames, t, k % 4, 4);
            beats.push(match (hit[k], bar) {
                (false, _) => '.',
                (true, false) => 'b',
                (true, true) => 'B',
            });
            let octaves = frames
                .get((t / PACE).round() as usize)
                .map_or(9.0, |f| (f.tempo as f64 / DEMO_BPM).log2());
            levels.push(match octaves {
                o if o.abs() < 0.1 => '1',
                o if (o + 1.0).abs() < 0.1 => 'h',
                o if (o - 1.0).abs() < 0.1 => '2',
                _ => '?',
            });
        }
        let why: Vec<String> = r.causes.iter().map(|(t, c)| format!("{c:?} {t:.1}")).collect();
        format!(
            "{gap:5.1} s | {:5.1}  {right} of {marked} | {} | {} | {} | {good:.2} s\n        beats {beats}\n        level {levels}\n        {}",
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
