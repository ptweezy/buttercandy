//! What becomes of the count where the analyzer tells of a song: how well
//! the beat and the bars are kept after it, wherever it is told, whether
//! one begins there or not. For `capture_life` (capture.rs), whose streams
//! say what sounds when: a song told finds the beat anew, which helps where
//! another song has begun and costs something where none has, and only the
//! two together, as often as each comes, say whether it is worth it.
//!
//! `BUTTERCANDY_TELLS=<file>` keeps a line for each song told, and one for
//! each stream, to draw streams again from and see how far chance goes.

use std::fmt::Write as _;
use std::io::Write as _;

use crate::audio::capture::{Join, Kind, Lived};
use crate::audio::changes::{Piece, WITHIN, in_place, shown};
use crate::audio::judge::{Frame, f_measure};
use crate::audio::scores;

/// How long after a song is told the bars are held to the marks, in
/// seconds (the beats, `WITHIN`): a bar lasts some two.
const BARS_FOR: f64 = 20.0;
/// How many marked beats there must be after it for that to say anything.
const ENOUGH: usize = 4;

// ---- what is marked in a stream -----------------------------------------------------------

/// The marked beats of the songs in a stream, as they sound in it.
#[derive(Default)]
pub struct Marks {
    /// When each falls, which beat of its bar it is (from 1; 0 where that
    /// is not marked), and how many a bar has.
    beats: Vec<(f64, usize, usize)>,
    /// Where they say all there is to say: from half a beat before the
    /// first to half a beat after the last of each stretch of music.
    over: Vec<(f64, f64)>,
}

impl Marks {
    /// Of two songs, one fading into the other, the marks are the first
    /// one's up to the middle and the second one's from there; of one that
    /// somebody talks over, they count from where the talk ends; and none
    /// do where the player is muted.
    pub fn of(lived: &Lived, pieces: &[Piece]) -> Self {
        let mut out = Self::default();
        for p in &lived.placed {
            let piece = &pieces[p.song];
            let (mut from, mut to) = (p.at, p.at + p.long);
            for c in &lived.changes {
                if c.from == p.at {
                    from = if matches!(c.how, Join::TalkOver(_)) {
                        c.clear
                    } else {
                        c.at
                    };
                } else if c.from > p.at && c.from < to {
                    to = c.at;
                }
            }
            let sounds = |m: f64| p.at + (m - p.from);
            let ([first, next, ..], [.., last, end]) = (&piece.beats[..], &piece.beats[..]) else {
                continue;
            };
            from = from.max(sounds(first - 0.5 * (next - first)));
            to = to.min(sounds(end + 0.5 * (end - last)));
            let mut over = vec![(from, to)];
            for muted in lived.spans.iter().filter(|s| s.kind == Kind::Muted) {
                over = over
                    .iter()
                    .flat_map(|&(a, b)| [(a, b.min(muted.from)), (a.max(muted.to), b)])
                    .collect();
            }
            over.retain(|(a, b)| b > a);
            let marked = piece.beats.iter().zip(&piece.counts);
            let marked = marked.map(|(&m, &count)| (sounds(m), count, piece.meter));
            let sounding = |t: f64| over.iter().any(|&(a, b)| t >= a && t < b);
            out.beats.extend(marked.filter(|m| sounding(m.0)));
            out.over.extend(over);
        }
        out.beats.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    /// Those from `from` to `to`.
    fn within(&self, from: f64, to: f64) -> &[(f64, usize, usize)] {
        let at = |t: f64| self.beats.partition_point(|m| m.0 < t);
        &self.beats[at(from)..at(to).max(at(from))]
    }

    /// Of the beats counted from `from` to `to`, those that fall where
    /// there are marks to hold them to.
    fn held_to(&self, counted: &[f64], from: f64, to: f64) -> Vec<f64> {
        let here = |t: f64| t >= from && t < to && self.over.iter().any(|&(a, b)| t >= a && t < b);
        counted.iter().copied().filter(|&t| here(t)).collect()
    }
}

// ---- what is kept after a song told ----------------------------------------------------------

/// A song told: when; whether one began there (none where that is neither
/// right nor wrong: a stream's first song, and where an ad begins); the
/// F-measure of the beats counted in the `WITHIN` seconds after it; and of
/// the marked beats in the `BARS_FOR` after it, how many there are and at
/// how many the count shown was at their place in the bar.
#[derive(Clone, Copy, Debug)]
pub struct Told {
    at: f64,
    right: Option<bool>,
    beats: Option<f64>,
    bars: Option<[usize; 2]>,
}

/// What was kept of the beat in a stream: after each song told; and over
/// all of its music, how many beats were caught, marked and counted.
pub struct Kept {
    told: Vec<Told>,
    all: [usize; 3],
}

/// Holds the beats counted, and the count shown at each frame, to the marks
/// after each song told (when, and whether one began there).
pub fn kept(marks: &Marks, told: &[(f64, Option<bool>)], counted: &[f64], frames: &[Frame]) -> Kept {
    let times = |from: f64, to: f64| -> Vec<f64> { marks.within(from, to).iter().map(|m| m.0).collect() };
    let (marked, all) = (times(0.0, f64::INFINITY), marks.held_to(counted, 0.0, f64::INFINITY));
    // (The F-measure is twice those caught over all there are of both.)
    let caught = 0.5 * f_measure(&marked, &all, 0.07) * (marked.len() + all.len()) as f64;
    let after = |&(at, right): &(f64, Option<bool>)| {
        let marked = times(at, at + WITHIN);
        let beats =
            (marked.len() >= ENOUGH).then(|| f_measure(&marked, &marks.held_to(counted, at, at + WITHIN), 0.07));
        let mut bars = [0; 2];
        for &(t, count, meter) in marks.within(at, at + BARS_FOR) {
            if count == 0 || meter < 2 {
                continue;
            }
            let Some(frame) = shown(frames, t) else { continue };
            bars[0] += 1;
            bars[1] += in_place(frame, count, meter) as usize;
        }
        Told {
            at,
            right,
            beats,
            bars: (bars[0] >= ENOUGH).then_some(bars),
        }
    };
    Kept {
        told: told.iter().map(after).collect(),
        all: [caught.round() as usize, marked.len(), all.len()],
    }
}

/// Prints what was kept in each of a set's streams, and keeps its scores.
pub fn lines(test: &str, set: &str, streams: &[Kept]) {
    println!("  after a song is told      |   of  beats F, 10 s  bars right, 20 s");
    let told = || streams.iter().flat_map(|s| &s.told).filter(|t| t.right.is_some());
    let mean =
        |values: Vec<f64>| (!values.is_empty()).then(|| 100.0 * values.iter().sum::<f64>() / values.len() as f64);
    for (what, right) in [("right", Some(true)), ("wrong", Some(false)), ("any", None)] {
        let of = || told().filter(move |t| right.is_none() || t.right == right);
        let n = of().count();
        let beats = mean(of().filter_map(|t| t.beats).collect());
        let bars = mean(of().filter_map(|t| t.bars).map(|b| b[1] as f64 / b[0] as f64).collect());
        let shown = |v: Option<f64>| v.map_or("-".into(), |v| format!("{v:.1}"));
        let what = format!("{what} tell");
        println!("    {what:23} | {n:4}  {:>13}  {:>16}", shown(beats), shown(bars));
        scores::row(test, set, &format!("{what}s"), n as f64);
        for (name, value) in [("beats after", beats), ("bars after", bars)] {
            let unit = if name == "bars after" { "%" } else { "F" };
            if let Some(value) = value {
                scores::row(test, set, &format!("{name} {what} {unit}"), value);
            }
        }
    }
    let [caught, marked, counted] = [0, 1, 2].map(|k| streams.iter().map(|s| s.all[k]).sum::<usize>());
    if marked + counted > 0 {
        let f = 200.0 * caught as f64 / (marked + counted) as f64;
        println!("  beats over all the music: F {f:.2} ({marked} marked)");
        scores::row(test, set, "beats over all the music F", f);
    }
    if let Some(path) = std::env::var_os("BUTTERCANDY_TELLS") {
        let text = written(set, streams);
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut file| file.write_all(text.as_bytes()))
            .unwrap_or_else(|e| panic!("{}: {e}", std::path::Path::new(&path).display()));
    }
}

/// A line for each song told (the set, the stream, when, whether it was
/// right, the beats F, and of so many marked beats how many in their place
/// in the bar), and one for each stream (the beats caught, marked and
/// counted over all its music), parted by tabs.
fn written(set: &str, streams: &[Kept]) -> String {
    let mut text = String::new();
    for (i, stream) in streams.iter().enumerate() {
        for t in &stream.told {
            let right = t.right.map_or("neither", |right| if right { "right" } else { "wrong" });
            let beats = t.beats.map_or("-".into(), |f| format!("{f:.6}"));
            let [of, placed] = t.bars.map_or(["-".into(), "-".into()], |b| b.map(|n| n.to_string()));
            writeln!(text, "{set}\t{i}\t{:.3}\t{right}\t{beats}\t{of}\t{placed}", t.at).unwrap();
        }
        let [caught, marked, counted] = stream.all;
        writeln!(text, "{set}\t{i}\tall\tmusic\t{caught}\t{marked}\t{counted}").unwrap();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::capture::{Change, Placed, Span};

    /// A song of two minutes in four, two beats a second, the first at half
    /// a second.
    fn piece() -> Piece {
        Piece {
            name: String::new(),
            path: Default::default(),
            beats: (0..240).map(|i| 0.5 + 0.5 * i as f64).collect(),
            counts: (0..240).map(|i| i % 4 + 1).collect(),
            meter: 4,
            sections: Vec::new(),
        }
    }

    /// The first fades into the second from 60 to 64; the second is muted
    /// from 80 to 82, and paused from 100 to 110; the third begins under
    /// somebody's talk at 150, which ends at 155.
    fn stream() -> Lived {
        let span = |from: f64, to: f64, kind: Kind| Span { from, to, kind };
        let placed = |song: usize, at: f64, from: f64, long: f64| Placed { song, at, from, long };
        let change = |from: f64, at: f64, clear: f64, song: usize, how: Join| Change {
            from,
            at,
            clear,
            song,
            how,
        };
        Lived {
            audio: Vec::new(),
            spans: vec![
                span(0.0, 80.0, Kind::Music(0)),
                span(80.0, 82.0, Kind::Muted),
                span(82.0, 100.0, Kind::Music(1)),
                span(100.0, 110.0, Kind::Silence),
                span(110.0, 130.0, Kind::Music(1)),
                span(130.0, 150.0, Kind::Talk),
                span(150.0, 155.0, Kind::TalkOver(2)),
                span(155.0, 190.0, Kind::Music(2)),
            ],
            over: Vec::new(),
            changes: vec![
                change(60.0, 62.0, 64.0, 1, Join::Crossfade(4.0)),
                change(150.0, 150.0, 155.0, 2, Join::TalkOver(25.0)),
            ],
            pauses: Vec::new(),
            placed: vec![
                placed(0, 0.0, 0.0, 64.0),
                placed(1, 60.0, 0.0, 40.0),
                placed(1, 110.0, 40.0, 20.0),
                placed(2, 150.0, 0.0, 40.0),
            ],
        }
    }

    #[test]
    fn the_marks_are_those_of_what_sounds() {
        let marks = Marks::of(&stream(), &[piece(), piece(), piece()]);
        let over = [
            (0.25, 62.0),
            (62.0, 80.0),
            (82.0, 100.0),
            (110.0, 130.0),
            (155.0, 190.0),
        ];
        assert_eq!(marks.over, over);
        // Two a second in each; the second's own from the fade's middle on
        // (its third beat is at 61.5, and its fourth at 62).
        let n: Vec<usize> = over.iter().map(|&(a, b)| marks.within(a, b).len()).collect();
        assert_eq!(n, [123, 36, 36, 40, 70]);
        assert_eq!(marks.beats.len(), n.iter().sum::<usize>());
        assert_eq!(marks.within(61.9, 62.1), [(62.0, 4, 4)]);
        // (It goes on after the pause from where it stopped.)
        assert_eq!(marks.within(109.0, 110.1), [(110.0, 4, 4)]);
        assert!(marks.within(130.0, 155.0).is_empty());
        assert_eq!(
            marks.held_to(&[61.0, 81.0, 83.0, 105.0, 140.0], 60.0, 139.0),
            [61.0, 83.0]
        );
    }

    #[test]
    fn songs_told_are_held_to_the_marks_after_them() {
        let marks = Marks::of(&stream(), &[piece(), piece(), piece()]);
        // A count that has every beat of the first song, at its place; of
        // what follows, only every other beat from 70 on, and the bars a
        // beat off.
        let counted: Vec<f64> = (0..400)
            .map(|i| 0.5 * i as f64)
            .filter(|&t| t < 70.0 || t.fract() == 0.0)
            .collect();
        let frames: Vec<Frame> = (0..19_000)
            .map(|i| i as f64 / 100.0)
            .map(|t| Frame {
                t,
                beats: 2.0 * t,
                first: if t < 62.0 { 1 } else { 2 },
                meter: 4,
                ..Frame::default()
            })
            .collect();
        let told = [
            (20.0, Some(false)),
            (63.0, Some(true)),
            (70.0, Some(true)),
            (97.0, None),
            (131.0, Some(false)),
        ];
        let kept = kept(&marks, &told, &counted, &frames);
        let of = |k: usize| (kept.told[k].beats, kept.told[k].bars);
        assert_eq!(of(0), (Some(1.0), Some([40, 40])));
        // (Seven seconds of every beat, and three of every other.)
        let f = |caught: f64, marked: f64, counted: f64| 2.0 * caught / (marked + counted);
        assert!((of(1).0.unwrap() - f(17.0, 20.0, 17.0)).abs() < 1e-9);
        assert_eq!(of(1).1.unwrap()[1], 0, "the bars are a beat off");
        assert!((of(2).0.unwrap() - f(10.0, 20.0, 10.0)).abs() < 1e-9);
        // Three seconds of music, and then a pause: what is counted in it is
        // held to nothing.
        assert!((of(3).0.unwrap() - f(3.0, 6.0, 3.0)).abs() < 1e-9);
        assert_eq!(of(3).1.unwrap()[0], 6 + 14);
        // Nothing but talk in the ten seconds after the last.
        assert_eq!(of(4), (None, None));
        let [caught, marked, all] = kept.all;
        assert_eq!((caught, marked), (all, marks.beats.len()));
        let text = written("a set", &[kept]);
        let lines: Vec<Vec<&str>> = text.lines().map(|l| l.split('\t').collect()).collect();
        assert_eq!(lines[0], ["a set", "0", "20.000", "wrong", "1.000000", "40", "40"]);
        assert_eq!(lines[3][3], "neither");
        assert_eq!(lines[4], ["a set", "0", "131.000", "wrong", "-", "-", "-"]);
        assert_eq!(lines[5][..4], ["a set", "0", "all", "music"]);
        assert!(lines.iter().all(|l| l.len() == 7) && lines.len() == 6);
    }
}
