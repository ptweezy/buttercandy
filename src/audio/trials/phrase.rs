//! Phrases and parts, measured: where a line of the music begins and ends.

use std::path::{Path, PathBuf};

use super::super::analysis::{Analysis, PACE};
use super::super::band::{self, RATE, Track};
use super::super::ear::KIND_SURE;
use super::super::form::{Form, KIND, KINDS, SINCE, Said};
use super::super::grid::{Grid, Told};
use super::super::judge::Score;
use super::super::phrase::{At, HELD, Phrase, SURE};
use super::super::real::{self, each, keep};
use super::super::ring::Tap;
use super::super::{player, scores};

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

/// How many numbers a row of `phrases_kept` holds: where the grid and the
/// form stand (`AT`), and the form net's word (but for what it says is
/// alike).
const AT: usize = 19;
const ROW: usize = AT + Said::NUMBERS - super::super::form::LIKE;

/// What the follower of phrases can go by in a song as it plays, kept look
/// by look for its settings to be fitted on: heard from its first sound, by
/// an analyzer alone (with no mind), as real.rs hears what it keeps. For
/// each song that `BUTTERCANDY_PHRASE_SONGS` lists (a line each: a name, a
/// tab and where its sound is), a file in `BUTTERCANDY_PHRASE_OUT`: how many
/// numbers a row holds, and then the rows, as 32-bit floats. A row: seconds
/// heard; the grid's own count of beats (whole beats, then the rest), which
/// beat of it begins a bar and the beats to a bar; how firmly the beat is
/// held and how long it is; the count shown (the same four); the form's
/// changes of part, how late the last was told, its drops and its songs;
/// the part, its kind and how sure of that; whether music is heard; and what
/// the form net says (how long ago the last change was, how soon the next
/// comes, the kind of part). A song already kept is not heard again.
#[test]
#[ignore = "needs the songs that BUTTERCANDY_PHRASE_SONGS lists; writes a file for each"]
fn phrases_kept() {
    let named = |name: &str| PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} is not set")));
    let (list, out) = (named("BUTTERCANDY_PHRASE_SONGS"), named("BUTTERCANDY_PHRASE_OUT"));
    let list = std::fs::read_to_string(list).expect("the list of songs");
    let songs: Vec<(&str, &str)> = list.lines().filter_map(|line| line.split_once('\t')).collect();
    std::fs::create_dir_all(&out).expect("a folder to write to");
    // (A song that ends the analyzer ends itself alone.)
    let heard = each(&songs, |(name, sound)| {
        std::panic::catch_unwind(|| kept(name, sound.as_ref(), &out)).unwrap_or_else(|_| {
            println!("{name}: not heard to its end");
            0.0
        })
    });
    println!(
        "{} songs listed, {} heard now, {:.1} h",
        songs.len(),
        heard.iter().filter(|s| **s > 0.0).count(),
        heard.iter().sum::<f64>() / 3600.0
    );
}

/// Keeps in the folder `out` what the song in the file `sound` was heard as
/// (see `phrases_kept`), if that is not there yet: how many seconds were
/// heard.
fn kept(name: &str, sound: &Path, out: &Path) -> f64 {
    let path = out.join(name.replace('/', "_") + ".heard");
    if path.exists() {
        return 0.0;
    }
    let audio = match player::decode(sound, RATE) {
        Ok(audio) => audio,
        Err(e) => {
            println!("{name}: {e}");
            return 0.0;
        }
    };
    let (tap, mut a) = (Tap::new(), Analysis::new());
    a.told = Some(Vec::new());
    let (mut t, mut rows) = (0.0f64, vec![ROW as f32]);
    for chunk in audio.chunks(2 * RATE as usize / 100) {
        tap.push_interleaved(chunk, 2);
        a.update(Some(&tap), 0.01);
        t += 0.01;
        for hop in a.told.as_mut().expect("kept").drain(..) {
            let Some(said) = hop.form else { continue };
            let (grid, form) = (&a.grid, &a.form);
            let (first, meter) = grid.own_bars();
            let (own, shown) = (grid.heard(), grid.beats());
            rows.extend([
                t as f32,
                own.floor() as f32,
                (own - own.floor()) as f32,
                first as f32,
                meter as f32,
                grid.lock,
                grid.period(),
                shown.floor() as f32,
                (shown - shown.floor()) as f32,
                grid.first() as f32,
                grid.meter() as f32,
                form.changes,
                form.told_late,
                form.drops,
                form.songs,
                form.part as f32,
                form.kind as f32,
                form.kind_sure,
                hop.live as u8 as f32,
            ]);
            rows.extend(&said.numbers()[..ROW - AT]);
        }
    }
    keep(
        &path,
        &rows.iter().flat_map(|n: &f32| n.to_le_bytes()).collect::<Vec<u8>>(),
    );
    audio.len() as f64 / 2.0 / RATE as f64
}

// ---- the kinds of part, on fair terms --------------------------------------

/// The marked sections of one name (its first word, and a verse's letter),
/// as they are listed, and what each is right to be told as (`form::KIND`).
/// The marks have more names than the app: a pre-chorus is a verse to it,
/// and what they call a bridge is as often the instruments alone, or a
/// break. A post-chorus of a bar or two is not asked after.
const MARKED: [(&str, &[usize]); 8] = [
    ("intro", &[1]),
    ("verse A", &[2]),
    ("verse B", &[2]),
    ("verse C", &[2]),
    ("pre-chorus", &[2]),
    ("chorus", &[3]),
    ("bridge", &[4, 5, 6]),
    ("ending", &[7]),
];

/// Which of `MARKED` a section of this name is (a verse past C is as C).
fn marked(name: &str) -> Option<usize> {
    let mut words = name.split_whitespace();
    let word = words.next()?;
    if word != "verse" {
        return MARKED.iter().position(|m| m.0 == word);
    }
    Some(match words.next().and_then(|letter| letter.chars().next()) {
        Some('A') | None => 1,
        Some('B') => 2,
        Some(_) => 3,
    })
}

/// What was told at a moment the marks name: which of `MARKED` it is, the
/// kind told and how sure of it.
type Asked = (usize, usize, f32);

/// `told` asked every half second, as `real::kinds_of` asks.
fn asked(sections: &[(f64, String)], seconds: f64, told: impl Fn(f64) -> (usize, f32)) -> Vec<Asked> {
    (0..(seconds * 2.0) as usize)
        .map(|i| i as f64 / 2.0)
        .filter_map(|at| {
            let under_way = sections[..sections.partition_point(|s| s.0 <= at)].last()?;
            let (kind, sure) = told(at);
            Some((marked(&under_way.1)?, kind, sure))
        })
        .collect()
}

/// How much of the time the kind is named, where it takes this much
/// sureness to name it, and how often it is then right.
fn named(all: &[Asked], sure: f32) -> (f64, f64) {
    let of: Vec<_> = all.iter().filter(|a| a.2 >= sure).collect();
    let right = of.iter().filter(|a| MARKED[a.0].1.contains(&a.1)).count();
    (
        100.0 * of.len() as f64 / all.len().max(1) as f64,
        100.0 * right as f64 / of.len().max(1) as f64,
    )
}

/// The kind of part on fair terms: right where the marks name a section and
/// the app a kind that it is (`MARKED`), bridges among them, which
/// `real_songs` does not ask after; as it plays, known ahead, and as
/// All-In-One has it (kept under `_yardstick`: see `yardstick_parts`). How
/// often a kind is named, and then right, by how sure it must be to be
/// named (`KIND_SURE`). On the RWC songs, every other one, as `real_songs`.
#[test]
#[ignore = "needs the recordings; prints a table"]
fn real_kinds() {
    let held = std::env::var("BUTTERCANDY_HELD").is_ok() as usize;
    let pieces = real::rwc();
    if pieces.is_empty() {
        println!("rwc-p: not there (looked in {})", real::root().display());
        return;
    }
    let decoded = |(name, audio, _): &(String, PathBuf, [PathBuf; 3])| {
        player::decode(audio, RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
    };
    let heard = real::all_told("rwc-p.told", &pieces, decoded);
    let looks = real::all_looks("rwc-p.looks", &pieces, decoded);
    let work: Vec<_> = pieces
        .iter()
        .zip(heard.iter().zip(&looks))
        .enumerate()
        .filter(|(i, _)| i % 2 == held)
        .map(|(_, w)| w)
        .collect();
    let outside = real::root().join("_yardstick/allin1/parts");
    let songs: Vec<[Vec<Asked>; 3]> = each(&work, |((name, _, marks), (told, looks))| {
        let sections = real::marked_sections(&std::fs::read_to_string(&marks[1]).unwrap_or_default());
        let seconds = told.len() as f64 * PACE;
        let (frames, _) = real::replay(told);
        let song = real::surveyed(told, looks);
        let live = asked(&sections, seconds, |at| {
            frames
                .get(((at / PACE).round() as usize).min(frames.len().saturating_sub(1)))
                .map_or((0, 0.0), |f| (f.kind, f.kind_sure))
        });
        let ahead = asked(&sections, seconds, |at| song.kind_at(at).unwrap_or((0, 0.0)));
        // (A line for each part: from, to and what it is called, as
        // teach/marks.py numbers the names.)
        let parts: Vec<(f64, usize)> = std::fs::read_to_string(outside.join(format!("{name}.parts")))
            .unwrap_or_default()
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                let (from, _to) = (words.next()?.parse().ok()?, words.next()?);
                let kind = match words.next()? {
                    "intro" => 1,
                    "verse" => 2,
                    "chorus" => 3,
                    "bridge" => 4,
                    "inst" | "solo" => 5,
                    "break" => 6,
                    "outro" => 7,
                    _ => 0,
                };
                Some((from, kind))
            })
            .collect();
        let theirs = if parts.is_empty() {
            Vec::new()
        } else {
            asked(&sections, seconds, |at| {
                let i = parts.partition_point(|p| p.0 <= at);
                (i.checked_sub(1).map_or(0, |i| parts[i].1), 1.0)
            })
        };
        [live, ahead, theirs]
    });
    println!(
        "the kind of part on fair terms (a bridge is right as a bridge, an instrumental or a break; a pre-chorus as a verse; a post-chorus is not asked), {} songs",
        songs.len()
    );
    for (way, (told_by, set)) in [
        ("as it plays", "rwc-p"),
        ("known ahead", "rwc-p, known ahead"),
        ("all-in-one", "rwc-p, all-in-one"),
    ]
    .iter()
    .enumerate()
    {
        let all: Vec<Asked> = songs.iter().flat_map(|s| s[way].iter().copied()).collect();
        if all.is_empty() {
            println!("{told_by}: nothing kept to score");
            continue;
        }
        let (_, right) = named(&all, 0.0);
        let (often, then) = named(&all, KIND_SURE);
        println!(
            "{told_by}: {} moments asked; right {right:.1}% of the time; at {KIND_SURE:.2} named {often:.1}%, then right {then:.1}% (named and right {:.1}%)",
            all.len(),
            often * then / 100.0
        );
        for (score, value) in [
            ("kind right, fair %", right),
            ("kind named, fair %", often),
            ("kind right where named, fair %", then),
            ("kind named and right, fair %", often * then / 100.0),
        ] {
            scores::row("real_kinds", set, score, value);
        }
        if way < 2 {
            let by: Vec<String> = (8..=18)
                .map(|i| i as f32 / 20.0)
                .map(|sure| {
                    let (often, then) = named(&all, sure);
                    format!("{sure:.2} {often:.1}/{then:.1}")
                })
                .collect();
            println!("    by how sure it must be, named / then right: {}", by.join(" | "));
        }
        println!(
            "    {:11} {:>6} | told as, % of the time: {}",
            "marked",
            "share",
            (1..KINDS).map(|k| format!("{:>12}", KIND[k])).collect::<String>() + "        none"
        );
        for (m, (name, _)) in MARKED.iter().enumerate() {
            let of: Vec<_> = all.iter().filter(|a| a.0 == m).collect();
            let share = |kind: usize| 100.0 * of.iter().filter(|a| a.1 == kind).count() as f64 / of.len().max(1) as f64;
            println!(
                "    {name:11} {:>5.1}% |                          {}",
                100.0 * of.len() as f64 / all.len() as f64,
                (1..=KINDS)
                    .map(|k| format!("{:>12.1}", share(k % KINDS)))
                    .collect::<String>()
            );
        }
    }
}

#[test]
fn sections_are_asked_as_what_they_are() {
    assert_eq!(marked("verse A").map(|m| MARKED[m].0), Some("verse A"));
    assert_eq!(marked("verse D").map(|m| MARKED[m].0), Some("verse C"));
    assert_eq!(marked("chorus A\"\t(+1)").map(|m| MARKED[m].0), Some("chorus"));
    assert_eq!(marked("post-chorus"), None);
    assert_eq!(marked("nothing"), None);
    let sections = [
        (0.0, "intro".to_string()),
        (10.0, "post-chorus".to_string()),
        (12.0, "bridge A".to_string()),
    ];
    // An instrumental all through, the surer the later.
    let all = asked(&sections, 20.0, |at| (5, at as f32 / 20.0));
    assert_eq!(all.len(), 20 + 16);
    let (often, then) = named(&all, 0.0);
    assert_eq!((often, then), (100.0, 100.0 * 16.0 / 36.0));
    let (often, then) = named(&all, 0.5);
    assert_eq!((often, then), (100.0 * 16.0 / 36.0, 100.0));
}

/// What the follower as built makes of songs that `phrases_kept` kept, to
/// hold its settings' fit against: for each file `<name>.at` in the folder
/// `BUTTERCANDY_PHRASE_READS`, moments in seconds as 32-bit floats, the odds
/// of the eight places at the first look from each on, as `<name>.odds`
/// beside it. (A song is told of at its first sound.)
#[test]
#[ignore = "needs records of `phrases_kept` and moments to read them at; writes a file for each"]
fn phrases_placed() {
    let named = |name: &str| PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} is not set")));
    let (reads, records) = (named("BUTTERCANDY_PHRASE_READS"), named("BUTTERCANDY_PHRASE_OUT"));
    let numbers = |path: &Path| -> Vec<f32> {
        let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect()
    };
    let songs: Vec<PathBuf> = std::fs::read_dir(&reads)
        .expect("a folder of moments")
        .map(|entry| entry.expect("a file").path())
        .filter(|path| path.extension().is_some_and(|e| e == "at"))
        .collect();
    each(&songs, |at| {
        let name = at.file_stem().expect("a name").to_str().expect("a plain name");
        let (at, record) = (numbers(at), numbers(&records.join(format!("{name}.heard"))));
        let mut phrase = Phrase::default();
        let (mut t, mut next, mut quiet, mut begun, mut words) = (0.0f32, 0, 0.0, false, 0);
        let mut odds = Vec::with_capacity(at.len() * 8);
        for row in record[1..].chunks_exact(record[0] as usize) {
            let dt = row[0] - t;
            t = row[0];
            let live = row[AT - 1] > 0.0;
            quiet = if live { 0.0 } else { quiet + dt };
            words += live as u32;
            if live && !begun {
                begun = true;
                phrase.begin_song(FIRST_SOUND - dt);
            }
            phrase.hear(
                &At {
                    beats: row[1] as f64 + row[2] as f64,
                    first: row[3] as usize,
                    meter: row[4] as usize,
                    lock: row[5],
                    period: row[6],
                    silent: quiet >= 1.0,
                    words,
                    ago: std::array::from_fn(|i| row[AT + i]),
                    soon: row[AT + SINCE + 1],
                },
                dt,
            );
            while next < at.len() && at[next] <= t {
                odds.extend(phrase.odds().map(|o| o as f32));
                next += 1;
            }
        }
        keep(
            &reads.join(format!("{name}.odds")),
            &odds.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>(),
        );
    });
    println!("{} songs followed", songs.len());
}

// ---- the lines of four and eight bars --------------------------------------

/// The lines a bar's place is counted in.
const LINES: [usize; 2] = [4, 8];
/// A part begins and ends on a bar's first beat if it does within this share
/// of its own bar there; beats further apart than this (seconds) have lost
/// one between them; and a bar has this many beats, or is none (as
/// teach/phrases.py and teach/marks.py have it).
const NEAR: f64 = 0.25;
const LONGEST: f64 = 1.5;
const BEATS: std::ops::RangeInclusive<usize> = 2..=7;

/// A song's bars as marked, and the place of each in the lines of four and
/// eight bars that its marked parts make: counted from where its part
/// begins, where the part can be counted (as teach/phrases.py counts it).
struct Marks {
    /// Where each bar begins, and where the last one ends.
    lines: Vec<f64>,
    /// The beats of each bar.
    beats: Vec<usize>,
    /// The place of each bar in its line of four, and in its line of eight.
    places: Vec<[Option<usize>; 2]>,
    /// Which bars are the first of a part that can be counted in fours.
    begins: Vec<usize>,
}

impl Marks {
    /// From the beats, each with whether it begins a bar, and the parts,
    /// each from and to.
    fn of(beats: &[(f64, bool)], parts: &[(f64, f64)]) -> Self {
        let firsts: Vec<usize> = (0..beats.len()).filter(|&i| beats[i].1).collect();
        let mut marks = Self {
            lines: firsts.iter().map(|&i| beats[i].0).collect(),
            beats: firsts.windows(2).map(|w| w[1] - w[0]).collect(),
            places: Vec::new(),
            begins: Vec::new(),
        };
        if firsts.len() < 2 {
            marks.lines.clear();
            return marks;
        }
        let lost = |from: usize, to: usize| beats[from..=to].windows(2).any(|w| w[1].0 - w[0].0 > LONGEST);
        let mut kept: Vec<bool> = firsts.windows(2).map(|w| !lost(w[0], w[1])).collect();
        // (One bar more, as long as the one before, where the beats go on
        // through it.)
        let (last, per) = (firsts[firsts.len() - 1], marks.beats[marks.beats.len() - 1]);
        if per >= *BEATS.start() && beats.len() - last >= per {
            let n = marks.lines.len();
            marks.lines.push(2.0 * marks.lines[n - 1] - marks.lines[n - 2]);
            marks.beats.push(per);
            kept.push(!lost(last, last + per - 1));
        }
        for (kept, beats) in kept.iter_mut().zip(&marks.beats) {
            *kept &= BEATS.contains(beats);
        }
        marks.places = vec![[None; 2]; marks.beats.len()];
        for &(from, to) in parts {
            let (Some(a), Some(b)) = (marks.line(from, true), marks.line(to, false)) else {
                continue;
            };
            if b <= a || !kept[a..b].iter().all(|k| *k) || !steady(&marks.beats[a..b]) {
                continue;
            }
            for (j, line) in LINES.iter().enumerate() {
                if (b - a).is_multiple_of(*line) {
                    for (i, place) in marks.places[a..b].iter_mut().enumerate() {
                        place[j] = Some(i % line);
                    }
                    if j == 0 {
                        marks.begins.push(a);
                    }
                }
            }
        }
        marks
    }

    /// The bar line that a part's edge at `x` is on, if any: the one it
    /// begins at (`after`), or the one it ends at.
    fn line(&self, x: f64, after: bool) -> Option<usize> {
        let i =
            (0..self.lines.len()).min_by(|&a, &b| (self.lines[a] - x).abs().total_cmp(&(self.lines[b] - x).abs()))?;
        let bar = if after { i } else { i.checked_sub(1)? };
        let long = self.lines.get(bar + 1)? - self.lines[bar];
        ((self.lines[i] - x).abs() <= NEAR * long).then_some(i)
    }
}

/// Whether bars of these many beats can be counted as the grid counts them:
/// at least half have three beats, or four, and no other count is as common;
/// none has more than one more or less, and all together have within one as
/// many as that many bars of it would.
fn steady(beats: &[usize]) -> bool {
    let of = |n: usize| beats.iter().filter(|b| **b == n).count();
    let most = beats.iter().map(|b| of(*b)).max().unwrap_or(0);
    let mut usual: Vec<usize> = beats.iter().copied().filter(|b| of(*b) == most).collect();
    usual.sort_unstable();
    usual.dedup();
    let [usual] = usual[..] else { return false };
    (3..=4).contains(&usual)
        && 2 * most >= beats.len()
        && beats.iter().all(|b| b.abs_diff(usual) <= 1)
        && beats.iter().sum::<usize>().abs_diff(usual * beats.len()) <= 1
}

#[test]
fn bars_are_counted_from_where_their_part_begins() {
    // Bars of 2 s from 1 s on, four beats each.
    let beats =
        |bars: usize| -> Vec<(f64, bool)> { (0..4 * bars).map(|i| (1.0 + i as f64 * 0.5, i % 4 == 0)).collect() };
    let at = |bar: usize| 1.0 + 2.0 * bar as f64;
    // Eight bars, one, four, six, and eight that begin a third of a bar
    // early; the last bar is closed by the beats that go on through it.
    let parts = [
        (at(0), at(8)),
        (at(8), at(9)),
        (at(9), at(13)),
        (at(13), at(19)),
        (at(19) - 0.7, at(27)),
    ];
    let marks = Marks::of(&beats(27), &parts);
    assert_eq!((marks.lines.len(), marks.beats.len()), (28, 27));
    assert_eq!(marks.begins, [0, 9]);
    let fours: Vec<Option<usize>> = marks.places.iter().map(|p| p[0]).collect();
    let eights: Vec<Option<usize>> = marks.places.iter().map(|p| p[1]).collect();
    assert_eq!(fours[..8], [0, 1, 2, 3, 0, 1, 2, 3].map(Some));
    assert_eq!(eights[..8], [0, 1, 2, 3, 4, 5, 6, 7].map(Some));
    assert_eq!(fours[8..13], [None, Some(0), Some(1), Some(2), Some(3)]);
    assert!(eights[8..].iter().all(|p| p.is_none()) && fours[13..].iter().all(|p| p.is_none()));
    // A fifth of a bar late is on the line; a beat lost for longer than
    // `LONGEST` leaves the part it is in uncounted.
    let late = Marks::of(&beats(8), &[(at(0) + 0.4, at(8))]);
    assert_eq!(late.begins, [0]);
    let mut gap = beats(8);
    gap.remove(10);
    for beat in &mut gap[10..] {
        beat.0 += 1.0;
    }
    assert!(Marks::of(&gap, &[(at(0), at(8) + 1.0)]).begins.is_empty());
    // Bars that add up, and bars that do not.
    for (beats, counted) in [
        (vec![4, 4, 5, 3], true),
        (vec![4, 5, 4, 4], true),
        (vec![4, 5, 5, 4], false),
        (vec![5, 4, 4, 5], false),
        (vec![3, 2, 2, 3], false),
        (vec![2, 2, 2, 2], false),
        (vec![3, 3, 3, 3], true),
    ] {
        assert_eq!(steady(&beats), counted, "{beats:?}");
    }
}

/// How long after a song's first sound it is told that there is any, in
/// seconds (see `Analysis::song_ago`).
const FIRST_SOUND: f32 = 0.1;

/// Where the follower stood a quarter of a beat into a marked bar.
#[derive(Clone, Copy)]
struct Read {
    /// When, in seconds; and the bar's place as marked, in its line of four
    /// and in its line of eight.
    t: f64,
    marked: [Option<usize>; 2],
    /// The place told, in a line of eight, and how sure of the line of four
    /// and of the line of eight.
    place: usize,
    sure: [f32; 2],
    /// The grid's own count of beats, how far through its own bar the music
    /// is by it (0 to 1), and whether it held the beat.
    beats: f64,
    gone: f64,
    held: bool,
}

/// A song as followed: read at each marked bar, with the beats of each and
/// the first bars of the parts counted.
struct Song {
    reads: Vec<Read>,
    beats: Vec<usize>,
    begins: Vec<usize>,
}

impl Read {
    /// Whether the place told is the marked one, of four (0) or of eight
    /// (1), where that is known.
    fn right(&self, line: usize) -> Option<bool> {
        self.marked[line].map(|m| self.place % LINES[line] == m)
    }
}

/// The follower heard through a song as the app hears it as it plays, on what
/// the grid and the form were told of it, and read at each marked bar. The
/// song is told of at its first sound (`begins`), as one is that follows
/// another or a silence; or not at all, as where the app is started in the
/// middle of one.
fn followed(told: &[Told], marks: &Marks, begins: bool) -> Vec<Read> {
    let (mut grid, mut form, mut phrase) = (Grid::new(), Form::new(), Phrase::default());
    // (With a mind, as the app has, the grid tells of no song itself.)
    grid.leave_songs_to_the_mind(true);
    let mut songs = grid.songs();
    let mut begun = !begins;
    let mut reads = Vec::with_capacity(marks.beats.len());
    let at = |bar: usize| marks.lines[bar] + (marks.lines[bar + 1] - marks.lines[bar]) / marks.beats[bar] as f64 / 4.0;
    for (i, hop) in told.iter().enumerate() {
        grid.tell(hop, PACE as f32);
        if grid.songs() != songs {
            songs = grid.songs();
            form.begin_song();
            phrase.begin_song(grid.goes_by());
        }
        if hop.live && !begun {
            begun = true;
            phrase.begin_song(FIRST_SOUND);
        }
        if let Some(said) = &hop.form {
            form.advise(said, hop.live);
        }
        let hits = [hop.kick, hop.snare, hop.hat, hop.note].map(|h| h.is_some());
        form.update(
            &hop.level,
            &hop.flux,
            &hop.classes,
            hits,
            hop.live,
            grid.heard(),
            PACE as f32,
        );
        phrase.hear(&At::of(&grid, &form), PACE as f32);
        let t = (i + 1) as f64 * PACE;
        while reads.len() < marks.beats.len() && at(reads.len()) <= t {
            let (first, meter) = grid.own_bars();
            let (place, four, eight) = phrase.best();
            reads.push(Read {
                t,
                marked: marks.places[reads.len()],
                place,
                sure: [four, eight],
                beats: grid.heard(),
                gone: ((grid.heard() - first as f64) / meter as f64).rem_euclid(1.0),
                held: grid.lock >= HELD,
            });
        }
    }
    reads
}

/// The share of these that are right, in a hundred, and how many there are.
fn share(of: impl Iterator<Item = bool>) -> (f64, usize) {
    let (mut right, mut all) = (0, 0);
    for yes in of {
        right += yes as usize;
        all += 1;
    }
    (100.0 * right as f64 / all.max(1) as f64, all)
}

/// Of the marked bars from `from` on whose place of four is known, how many
/// there are before one told right with the next told right too (none where
/// that never comes again).
fn found_again(reads: &[Read], from: usize) -> Option<usize> {
    let right: Vec<bool> = reads[from..].iter().filter_map(|r| r.right(0)).collect();
    (0..right.len()).find(|&i| right[i] && right.get(i + 1).is_none_or(|r| *r))
}

/// Where the grid's own count slipped: the marked bars (by number) into which
/// it went by more or fewer beats than the marks have, or with its bars at
/// another place than in the bar before; each such run of bars once, after
/// the first two bars running that it kept.
fn slips(reads: &[Read], beats: &[usize]) -> Vec<usize> {
    let kept = |i: usize| {
        let gone = reads[i].gone - reads[i - 1].gone;
        (reads[i].beats - reads[i - 1].beats - beats[i - 1] as f64).abs() < 0.5 && (gone - gone.round()).abs() < 0.15
    };
    let (mut slips, mut run) = (Vec::new(), 0);
    let mut settled = false;
    for i in 1..reads.len() {
        if kept(i) {
            run += 1;
            settled |= run >= 2;
        } else {
            if settled && run > 0 {
                slips.push(i);
            }
            run = 0;
        }
    }
    slips
}

/// Where the marked line of four moves: the bars (by number) whose place is
/// known and is not what it would be were the line before gone on.
fn moves(reads: &[Read]) -> Vec<usize> {
    let mut line = None;
    let mut moves = Vec::new();
    for (i, read) in reads.iter().enumerate() {
        let Some(place) = read.marked[0] else { continue };
        let now = (place + 4 - i % 4) % 4;
        if line.is_some_and(|line| line != now) {
            moves.push(i);
        }
        line = Some(now);
    }
    moves
}

/// What the place told last went wrong by, at a bar where it is wrong.
#[derive(Clone, Copy, PartialEq)]
enum Cause {
    /// It has not been right in this song yet.
    Unfound,
    /// The grid's own count slipped since it was right.
    Slipped,
    /// The marked line moved since, and what is told goes on as before.
    Unmoved,
    /// The line told moved, and the marked one did not.
    Led,
    /// Both moved, and not to the same place.
    Astray,
}

/// The causes of the wrong bars, in the order of `Cause`: how many each.
fn causes(reads: &[Read], slips: &[usize]) -> [usize; 5] {
    let mut out = [0; 5];
    // (The last bar told right, and where the lines were there.)
    let mut last: Option<(usize, usize)> = None;
    for (i, read) in reads.iter().enumerate() {
        let Some(marked) = read.marked[0] else { continue };
        let line = |place: usize| (place + 4 - i % 4) % 4;
        if marked == read.place % 4 {
            last = Some((i, line(marked)));
            continue;
        }
        let cause = match last {
            None => Cause::Unfound,
            Some((at, _)) if slips.iter().any(|s| (at + 1..=i).contains(s)) => Cause::Slipped,
            Some((_, was)) => match (line(marked) == was, line(read.place % 4) == was) {
                (false, true) => Cause::Unmoved,
                (true, _) => Cause::Led,
                (false, false) => Cause::Astray,
            },
        };
        out[cause as usize] += 1;
    }
    out
}

/// Where the music is in its lines of four and eight bars, told as it plays
/// (phrase.rs), held against the lines that the marked sections of the RWC
/// songs make: at each marked bar whose place can be counted (`Marks`), read
/// a quarter of a beat into it. Beside it, what counting does without
/// hearing any of it: the marked bars counted from the song's first, the
/// best single line there is for each whole song (nobody knows which as it
/// plays), and the grid's own bars from the first it held the beat in. How
/// often it is sure, and right then; what becomes of the line where the
/// grid's own count slips, and where the marked line moves. Every other
/// song, as `real_songs`.
#[test]
#[ignore = "needs the recordings; prints a table"]
fn real_phrases() {
    let every = std::env::var("BUTTERCANDY_EACH").is_ok();
    let held = std::env::var("BUTTERCANDY_HELD").is_ok() as usize;
    let pieces = real::rwc();
    if pieces.is_empty() {
        println!("rwc-p: not there (looked in {})", real::root().display());
        return;
    }
    let heard = real::all_told("rwc-p.told", &pieces, |(name, audio, _)| {
        player::decode(audio, RATE).unwrap_or_else(|e| panic!("{name}: {e}"))
    });
    let work: Vec<_> = pieces
        .iter()
        .zip(&heard)
        .enumerate()
        .filter(|(i, _)| i % 2 == held)
        .map(|(_, w)| w)
        .collect();
    let read = |path: &PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    let heard = |begins: bool| -> Vec<Song> {
        each(&work, |((_, _, marks), told)| {
            let beats: Vec<(f64, bool)> = real::table(&read(&marks[0]), ';')
                .map(|b| (b[0], b[1] == 1.0))
                .collect();
            let parts: Vec<(f64, f64)> = real::table(&read(&marks[1]), '\t')
                .map(|p| (p[0] / 100.0, p[1] / 100.0))
                .collect();
            let marks = Marks::of(&beats, &parts);
            Song {
                reads: followed(told, &marks, begins),
                beats: marks.beats,
                begins: marks.begins,
            }
        })
    };
    let songs = heard(true);
    report("real_phrases", "rwc-p", &songs);
    println!("and where the app is started as a song plays, its beginning not told of:");
    report("real_phrases", "rwc-p, joined", &heard(false));
    if every {
        for ((name, ..), song) in work.iter().map(|w| w.0).zip(&songs) {
            let reads = &song.reads;
            let right = |line: usize| share(reads.iter().filter_map(|r| r.right(line)));
            let (four, all) = right(0);
            let sure = share(
                reads
                    .iter()
                    .filter(|r| r.marked[0].is_some())
                    .map(|r| r.sure[0] >= SURE),
            );
            println!(
                "    {name:9} {all:>3} of {:>3} bars counted; right {four:>5.1} / {:>5.1}; from the first {:>5.1}, best line {:>5.1}; sure {:>5.1}; slips {}, moves {}",
                reads.len(),
                right(1).0,
                share(counted(reads, 0, 0)).0,
                (0..4).map(|o| share(counted(reads, 0, o)).0).fold(0.0, f64::max),
                sure.0,
                slips(reads, &song.beats).len(),
                moves(reads).len(),
            );
        }
    }
}

/// Whether each bar whose place is marked would be right were the marked bars
/// simply counted, the song's first taken to be `from` bars into its line.
fn counted(reads: &[Read], line: usize, from: usize) -> impl Iterator<Item = bool> + '_ {
    reads
        .iter()
        .enumerate()
        .filter_map(move |(i, r)| r.marked[line].map(|m| (i + from) % LINES[line] == m))
}

/// Prints what `real_phrases` says it does of these songs, and keeps its
/// scores.
fn report(test: &str, set: &str, songs: &[Song]) {
    let reads = || songs.iter().flat_map(|s| s.reads.iter());
    let n = songs.len().max(1) as f64;
    let known = |line: usize| reads().filter(move |r| r.marked[line].is_some()).count();
    let all = reads().count();
    println!(
        "{} songs, {all} marked bars; the place of {} in a line of four is known, and of {} in a line of eight",
        songs.len(),
        known(0),
        known(1)
    );
    // (Bars counted alike, whichever song they are in; and the best line
    // song by song.)
    let mut rows: Vec<(String, f64)> = vec![
        ("songs".into(), songs.len() as f64),
        ("bars known".into(), known(0) as f64),
    ];
    for (line, of) in [(0, "of four"), (1, "of eight")] {
        let right = share(reads().filter_map(|r| r.right(line))).0;
        let first = share(songs.iter().flat_map(|s| counted(&s.reads, line, 0))).0;
        let best: usize = songs
            .iter()
            .map(|s| {
                (0..LINES[line])
                    .map(|o| counted(&s.reads, line, o).filter(|y| *y).count())
                    .max()
                    .unwrap_or(0)
            })
            .sum();
        let best = 100.0 * best as f64 / known(line).max(1) as f64;
        let own = share(songs.iter().flat_map(|Song { reads, .. }| {
            let from = reads.iter().find(|r| r.held).map_or(0.0, |r| r.beats - 4.0 * r.gone);
            reads.iter().filter_map(move |r| {
                let bar = ((r.beats - 4.0 * r.gone - from) / 4.0).round() as i64;
                r.marked[line].map(|m| bar.rem_euclid(LINES[line] as i64) == m as i64)
            })
        }))
        .0;
        println!(
            "the place {of:8} right {right:5.1}% | by counting from the first marked bar {first:5.1}%, by the best line for each song {best:5.1}%, by the grid's bars from the first held {own:5.1}% | in the first 30 s {:5.1}%, after {:5.1}% | held {:5.1}%, not held {:5.1}%",
            share(reads().filter(|r| r.t < 30.0).filter_map(|r| r.right(line))).0,
            share(reads().filter(|r| r.t >= 30.0).filter_map(|r| r.right(line))).0,
            share(reads().filter(|r| r.held).filter_map(|r| r.right(line))).0,
            share(reads().filter(|r| !r.held).filter_map(|r| r.right(line))).0,
        );
        let often = share(
            reads()
                .filter(|r| r.marked[line].is_some())
                .map(|r| r.sure[line] >= SURE),
        )
        .0;
        let then = share(reads().filter(|r| r.sure[line] >= SURE).filter_map(|r| r.right(line))).0;
        let anywhere = share(reads().map(|r| r.sure[line] >= SURE)).0;
        let by: Vec<String> = (3..=9)
            .map(|i| i as f32 / 10.0)
            .map(|sure| {
                let of = || reads().filter(move |r| r.sure[line] >= sure && r.sure[line] < sure + 0.1);
                let (right, n) = share(of().filter_map(|r| r.right(line)));
                format!("{sure:.1} {right:.0}% of {n}")
            })
            .collect();
        println!(
            "    sure ({SURE:.1} or more) {often:5.1}% of the time ({anywhere:.1}% of all bars), then right {then:5.1}% | right by how sure: {}",
            by.join(", ")
        );
        rows.extend([
            (format!("place {of} right %"), right),
            (format!("place {of} from the first bar %"), first),
            (format!("place {of} by the best line %"), best),
            (format!("sure {of} %"), often),
            (format!("right where sure {of} %"), then),
        ]);
    }
    let begins = share(
        songs
            .iter()
            .flat_map(|s| s.begins.iter().filter_map(|&b| s.reads.get(b)?.right(0))),
    )
    .0;
    println!("the first bar of a part told as a line's first {begins:.1}%");
    // What becomes of the line where the count slips, and where it moves.
    for (what, of) in [
        (
            "slips",
            songs.iter().map(|s| slips(&s.reads, &s.beats)).collect::<Vec<_>>(),
        ),
        ("moves", songs.iter().map(|s| moves(&s.reads)).collect()),
    ] {
        let (mut was, mut lost, mut never, mut bars) = (0, 0, 0, Vec::new());
        for (Song { reads, .. }, at) in songs.iter().zip(&of) {
            for &i in at {
                let before = reads[..i].iter().rev().find_map(|r| r.right(0));
                let after = reads[i..].iter().find_map(|r| r.right(0));
                if before != Some(true) || after.is_none() {
                    continue;
                }
                was += 1;
                match found_again(reads, i) {
                    Some(0) => {}
                    Some(n) => {
                        lost += 1;
                        bars.push(n);
                    }
                    None => {
                        lost += 1;
                        never += 1;
                    }
                }
            }
        }
        bars.sort_unstable();
        let count = of.iter().map(|s| s.len()).sum::<usize>();
        let lost_share = 100.0 * lost as f64 / was.max(1) as f64;
        let median = bars.get(bars.len() / 2).copied().unwrap_or(0);
        println!(
            "{}: {:.2} a song ({count}); where the line was right before ({was}), it was wrong after in {lost_share:.0}%, and right again after {median} bars at the median ({:.0}% within 4, {:.0}% within 8), never in {never}",
            if what == "slips" {
                "the grid's own count slips"
            } else {
                "the marked line moves"
            },
            count as f64 / n,
            100.0 * bars.iter().filter(|b| **b <= 4).count() as f64 / lost.max(1) as f64,
            100.0 * bars.iter().filter(|b| **b <= 8).count() as f64 / lost.max(1) as f64,
        );
        rows.extend([
            (format!("{what} a song"), count as f64 / n),
            (format!("{what} that lose the line %"), lost_share),
            (format!("{what}, bars until found again"), median as f64),
        ]);
    }
    let why = songs.iter().fold([0; 5], |all, s| {
        let of = causes(&s.reads, &slips(&s.reads, &s.beats));
        std::array::from_fn(|i| all[i] + of[i])
    });
    let of = |c: Cause| 100.0 * why[c as usize] as f64 / known(0).max(1) as f64;
    println!(
        "of the bars known, wrong in four since: not yet found {:.1}%, the count slipped {:.1}%, the line moved and was not followed {:.1}%, led off a line that went on {:.1}%, moved to the wrong place {:.1}%",
        of(Cause::Unfound),
        of(Cause::Slipped),
        of(Cause::Unmoved),
        of(Cause::Led),
        of(Cause::Astray)
    );
    for (score, value) in rows {
        scores::row(test, set, &score, value);
    }
}

/// A song of the band's as the app hears music from elsewhere, after a
/// silence and drawn `fps` times a second: whether the place told is the one
/// the song is at, a quarter of a beat into each bar from its second part on
/// (its place in a line of eight counted from where its part begins).
fn band_counted(name: &str, fps: f32) -> Vec<bool> {
    const SILENCE: f64 = 1.5;
    let track = band::song(name);
    let truth = &track.truth;
    let line = |x: f64| truth.downbeats.iter().filter(|d| **d < x - 0.01).count();
    let parts: Vec<usize> = truth.sections.iter().map(|(at, _)| line(*at)).collect();
    let quarter = (truth.downbeats[1] - truth.downbeats[0]) / truth.meter as f64 / 4.0;
    let mut bars = (parts[1]..truth.downbeats.len()).map(|bar| {
        let part = parts.iter().rev().find(|p| **p <= bar).expect("a part");
        (SILENCE + truth.downbeats[bar] + quarter, (bar - part) % 8)
    });
    let mut audio = vec![0.0f32; 2 * (SILENCE * RATE as f64) as usize];
    audio.extend(&track.audio);
    let (tap, mut a) = (Tap::new(), Analysis::new().mindful());
    a.songs_by_ear(true);
    let (mut played, mut next, mut right) = (0, bars.next(), Vec::new());
    for frame in 1.. {
        let until = (frame as f64 * RATE as f64 / fps as f64).round() as usize;
        if 2 * until > audio.len() {
            break;
        }
        tap.push_interleaved(&audio[2 * played..2 * until], 2);
        played = until;
        a.update(Some(&tap), 1.0 / fps);
        a.follow(None);
        if let Some((at, place)) = next
            && until as f64 / RATE as f64 >= at
        {
            right.push(a.phrase.shown[0].floor() as usize == place);
            next = bars.next();
        }
    }
    right
}

/// The band's songs whose parts are whole lines of eight bars are counted in
/// those lines: from the second part on, at nine bar lines in ten the place
/// told is the one the song is at, however often the picture is drawn.
#[test]
fn the_band_s_phrases_are_counted() {
    let plays: Vec<(&str, f32)> = ["rock", "pop"]
        .iter()
        .flat_map(|&name| [60.0, 144.0, 240.0].map(|fps| (name, fps)))
        .collect();
    let told = each(&plays, |&(name, fps)| share(band_counted(name, fps).into_iter()));
    for ((name, fps), (right, bars)) in plays.iter().zip(told) {
        println!("{name} at {fps}: {right:.0}% of {bars} bars");
        assert!(
            bars >= 16 && right >= 90.0,
            "{name} at {fps} fps: {right:.0}% of {bars} bars"
        );
    }
}

/// The same of all its songs of more than one part, the waltz among them.
#[test]
#[ignore = "prints a table"]
fn band_phrases() {
    let songs: Vec<&str> = band::SONGS
        .into_iter()
        .filter(|name| band::song(name).truth.sections.len() > 1)
        .collect();
    let told = each(&songs, |name| share(band_counted(name, 60.0).into_iter()));
    for (name, (right, bars)) in songs.iter().zip(told) {
        println!("{name:8} {right:.0}% of {bars} bars");
        scores::row("band_phrases", &format!("band/{name}"), "place of eight right %", right);
    }
}
