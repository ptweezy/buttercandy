//! Phrases: the bars as lines of four and eight, where the music is in its
//! line and how sure of the lines.
//!
//! Most music goes in lines of four and eight bars, and a part of a song
//! begins one. So the bar under way is followed as a place in a line of
//! eight (and so in a line of four), with the odds of each place. Each bar
//! goes on to the next place, but for the chance that a part begins there:
//! small where the line before is not done, larger half through a line of
//! eight, and largest where a line has ended. Where the form tells that the
//! song went over to another part, and dates it to a bar line, or the beat
//! comes back after a break, a part is the likelier to have begun there. A
//! song begins a line with its first bar, more often than not. While the
//! grid does not hold the beat, the odds fall toward even.
//!
//! All of that is worked out again at each bar, from the song's first: from
//! the beats the grid has counted, by when each fell, laid in bars as the
//! grid has the bars now. A change of part is told some seconds late, and
//! finds its bar line then; a song told late has its first bars counted;
//! and where the grid finds its bars elsewhere, or counts at twice the pace,
//! the bars before are laid anew, so that what was heard in them goes on
//! counting. How likely each thing is was fitted once, on songs none of the
//! nets heard here were taught on (`FITTED`).

use std::collections::VecDeque;

use super::analysis::Analysis;
use super::form::Form;
use super::grid::Grid;
#[cfg(test)]
use super::sense::Sense;
use super::survey::Known;

/// Which of what is heard here has been measured to be worth showing (bits
/// of `Sense::knows`: the lines, the kind of part, how long the part has
/// played). None yet.
const KNOWN: &[u64] = &[];

/// `KNOWN`; or, where a test is to see what they would show
/// (`BUTTERCANDY_PHRASE=1`), all of them.
pub fn known() -> &'static [u64] {
    #[cfg(test)]
    if std::env::var("BUTTERCANDY_PHRASE").is_ok_and(|on| on == "1") {
        return &[Sense::PHRASE, Sense::KIND, Sense::PART_FOR];
    }
    KNOWN
}

/// Places in a line of eight bars. The place in a line of four is the same
/// place counted in fours.
pub const PLACES: usize = 8;

/// How firmly the grid must hold the beat for its bars to be counted on
/// (grid.rs `HELD`).
pub const HELD: f32 = 0.3;

/// How much of the music the lines are worked out from, in seconds.
const KEPT: f64 = 300.0;

/// A beat longer or shorter than the one before it by more than this many
/// times is counted at another level, and not at another tempo: each beat
/// before it stands for as many of those after as one of `LEVELS` within
/// `NEARLY` of that (in logs), or if none is, for as many as it lasted.
const LEVEL: f64 = 1.2;
const LEVELS: [f64; 8] = [0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 1.5, 2.0, 3.0, 4.0];
const NEARLY: f64 = 0.1;

/// How far before a bar line a song's first sound may be, in bars, for that
/// bar to be its first.
const NEAR: f64 = 0.25;

/// How many of the first beats held the bars before them are laid by.
const PACED: usize = 16;

/// How sure of the lines they are shown at the most on bars other than the
/// grid's own (the count shown led by the pulse net, or a song known).
const OTHER: f32 = 0.5;

/// How sure of the lines it must be for them to be told: for a line of
/// eight to be counted (`phrases`), for the seconds to the next line of
/// four to be given.
pub const SURE: f32 = 0.6;

/// The seconds to the next line where that is not known.
pub const NOT_KNOWN: f32 = 10.0;

/// The follower's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// The chance that a part begins at a bar that would else be the first,
    /// the fifth, the third or the seventh, or any other of its line.
    pub begins: [f64; 4],
    /// The chance that a song's first bar is a line's first.
    pub lean: f64,
    /// How far the odds fall toward even at each bar, and at each that the
    /// grid does not hold the beat in.
    pub leak: f64,
    pub fade: f64,
    /// How many times likelier a change of part told makes it that a part
    /// began at a bar line it is dated to, and within how many seconds of
    /// the line that falls to a third; the same of the beat coming back
    /// after a break; and how likely it is left where, by the time a change
    /// there would have been told, none was.
    pub told: (f64, f64),
    pub back: (f64, f64),
    pub untold: f64,
}

/// The settings, fitted on the songs that may teach (trials/phrase.rs).
pub const FITTED: Settings = Settings {
    begins: [0.4, 0.15, 0.04, 0.03],
    lean: 0.6,
    leak: 0.01,
    fade: 0.05,
    told: (20.0, 0.4),
    back: (2.0, 0.4),
    untold: 0.6,
};

/// How long after it happened a change of part is told, at the latest, by
/// the form net: `HEARD` and `WAIT` looks in form.rs.
const TOLD_BY: f64 = 3.6;

/// What the grid and the form say at a hop, as the follower takes it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct At {
    /// The grid's own count of beats where the music has been heard to
    /// (`Grid::heard`); which beat of it begins a bar, and the beats to the
    /// bar (`Grid::own_bars`); how firmly the beat is held; how long a beat
    /// of that count is, in seconds (`Grid::own_period`); and whether nothing
    /// has sounded for a while (`Grid::silent`).
    pub beats: f64,
    pub first: usize,
    pub meter: usize,
    pub lock: f32,
    pub period: f32,
    pub silent: bool,
    /// How many changes of part the form has told, how long after it
    /// happened the last was told (`Form::told_late`), and how many times
    /// the beat has come back after a break.
    pub changes: f32,
    pub told_late: f32,
    pub drops: f32,
}

impl At {
    pub fn of(grid: &Grid, form: &Form) -> Self {
        let (first, meter) = grid.own_bars();
        Self {
            beats: grid.heard(),
            first,
            meter,
            lock: grid.lock,
            period: grid.own_period(),
            silent: grid.silent(),
            changes: form.changes,
            told_late: form.told_late,
            drops: form.drops,
        }
    }
}

/// A beat of the grid's own count: when it fell (seconds heard), how long a
/// beat was then, and whether the grid held it.
#[derive(Clone, Copy, Debug)]
struct Beat {
    at: f64,
    long: f64,
    held: bool,
}

/// A bar line of the song so far, as the grid has its bars now: when it
/// was, and whether the grid held the beat there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Line {
    at: f64,
    held: bool,
}

/// What happened that a part may have begun by: when it was (a change of
/// part as dated back; the beat come back, when that was told), and whether
/// it is the form's word that a part changed.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sign {
    at: f64,
    changed: bool,
}

/// Odds alike for every place.
const EVEN: [f64; PLACES] = [1.0 / PLACES as f64; PLACES];

/// What is heard of the lines the bars make (`Sense::phrase`).
#[derive(Clone, Debug)]
pub struct Phrase {
    settings: Settings,
    /// Seconds heard, and whether nothing has sounded for a while.
    clock: f64,
    silent: bool,
    /// When the song began, where that has been told.
    began: Option<f64>,
    /// The grid's own beats since then, the one under way last, and its
    /// number; and how the grid has its bars (the beat that begins one, and
    /// the beats to one).
    beats: VecDeque<Beat>,
    count: i64,
    bars: (usize, usize),
    /// What a part may have begun by, in order as told; and the form's
    /// counts of changes and of drops as last seen.
    signs: VecDeque<Sign>,
    seen: (f32, f32),
    /// The bar lines, oldest first, and the odds of each place for the bar
    /// under way (the last line's).
    lines: Vec<Line>,
    odds: [f64; PLACES],
    /// The likeliest place of the bar under way, as last worked out.
    place: usize,
    /// What is shown at the frame: which bar of its line of eight the music
    /// is in, with the share of the bar gone; how sure of the lines of four,
    /// and of eight; seconds to the next line of four (`NOT_KNOWN` unless
    /// sure of it). And how many lines of eight have gone by surely since
    /// the song began.
    pub shown: [f32; 4],
    pub phrases: f32,
}

impl Default for Phrase {
    fn default() -> Self {
        Self::new(FITTED)
    }
}

impl Phrase {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            clock: 0.0,
            silent: false,
            began: None,
            beats: VecDeque::new(),
            count: i64::MIN,
            bars: (0, 1),
            signs: VecDeque::new(),
            seen: (0.0, 0.0),
            lines: Vec::new(),
            odds: EVEN,
            place: 0,
            shown: [0.0, 0.0, 0.0, NOT_KNOWN],
            phrases: 0.0,
        }
    }

    /// Another song began `ago` seconds back: what was heard since is its
    /// own, and its first bar line is the nearest to then.
    pub fn begin_song(&mut self, ago: f32) {
        let began = self.clock - ago as f64;
        self.forget(began);
        self.began = Some(began);
        self.phrases = 0.0;
        self.work_out();
    }

    /// Let go of what was heard before `then` (seconds heard).
    fn forget(&mut self, then: f64) {
        while self.beats.front().is_some_and(|b| b.at < then) {
            self.beats.pop_front();
        }
        self.signs.retain(|s| s.at >= then);
        if self.began.is_some_and(|b| b < then) {
            self.began = None;
        }
    }

    /// A hop of `dt` seconds has been heard, and the grid and the form say
    /// `at` of it.
    pub fn hear(&mut self, at: &At, dt: f32) {
        self.clock += dt as f64;
        let mut anew = false;

        // (Nothing is counted through a silence, and after it the music may
        // go on anywhere.)
        if at.silent && !self.silent {
            self.forget(f64::INFINITY);
            anew = true;
        }
        self.silent = at.silent;

        // The beats begun since the last hop.
        let count = at.beats.floor() as i64;
        if self.count == i64::MIN {
            self.count = count;
        }
        let begun = count > self.count;
        if begun && !at.silent {
            let long = at.period.max(1e-3) as f64;
            for beat in (self.count + 1).max(count - PLACES as i64)..=count {
                self.beats.push_back(Beat {
                    at: self.clock - (at.beats - beat as f64) * long,
                    long,
                    held: at.lock >= HELD,
                });
            }
        }
        self.count = self.count.max(count);

        // What a part may have begun by.
        let meter = at.meter.max(1);
        let (changes, drops) = std::mem::replace(&mut self.seen, (at.changes, at.drops));
        if at.changes > changes {
            // (Told by the form's own rule, not its net, a change is a bar
            // and a beat back.)
            let late = if at.told_late > 0.0 {
                at.told_late
            } else {
                (meter + 1) as f32 * at.period
            };
            self.signs.push_back(Sign {
                at: self.clock - late as f64,
                changed: true,
            });
            anew = true;
        }
        if at.drops > drops {
            self.signs.push_back(Sign {
                at: self.clock,
                changed: false,
            });
            anew = true;
        }

        // The lines, worked out again where a bar begins or the bars move.
        let bars = (at.first % meter, meter);
        let moved = bars != self.bars;
        self.bars = bars;
        let bar = begun && (self.count - bars.0 as i64).rem_euclid(meter as i64) == 0;
        if anew || moved || bar {
            let old = self.clock - KEPT;
            if self.beats.front().is_some_and(|b| b.at < old) {
                self.forget(old);
            }
            self.work_out();
            let (place, _, sure) = self.best();
            if bar && self.place == PLACES - 1 && place == 0 && sure >= SURE {
                self.phrases += 1.0;
            }
            self.place = place;
        }
    }

    /// The bar lines of the song so far, laid as the grid has its bars now,
    /// from the bar under way back to the song's first.
    fn lay(&mut self) {
        self.lines.clear();
        let beats = &self.beats;
        let n = beats.len();
        // (From the first beat held on: what the grid counted before that
        // is no count of the music's.)
        let Some(first) = beats.iter().position(|b| b.held) else {
            return;
        };
        // How many beats of now each beat lasts, and so how many before the
        // newest one each lies.
        let mut back = vec![0.0f64; n];
        let mut level = 1.0;
        for b in (first..n - 1).rev() {
            let jump = beats[b].long / beats[b + 1].long;
            if !(1.0 / LEVEL..=LEVEL).contains(&jump) {
                let near = |l: &f64| (l / jump).ln().abs() < NEARLY;
                level *= LEVELS.iter().copied().find(near).unwrap_or(jump);
            }
            back[b] = back[b + 1] + level;
        }
        let (offset, meter) = (self.bars.0 as i64, self.bars.1 as i64);
        let mut line = (self.count - offset).rem_euclid(meter) as f64;
        let mut b = n - 1;
        while line <= back[first] + 1e-9 {
            while b > first && back[b] < line - 1e-9 {
                b -= 1;
            }
            // (Between this beat and the next, where the beats of then were
            // longer than those of now.)
            let gone = back[b] - line;
            let at = if gone > 1e-9 && b + 1 < n {
                beats[b].at + (beats[b + 1].at - beats[b].at) * gone / (back[b] - back[b + 1])
            } else {
                beats[b].at
            };
            self.lines.push(Line {
                at,
                held: beats[b].held,
            });
            line += meter as f64;
        }
        // Before the first beat held, at the pace the first held went at, as
        // far back as the song goes.
        if let Some(began) = self.began {
            let last = (first + PACED).min(n - 1);
            let pace = if last > first + 1 {
                (beats[last].at - beats[first].at) / (back[first] - back[last])
            } else {
                beats[first].long / level
            };
            loop {
                let at = beats[first].at - (line - back[first]) * pace;
                if at < began - NEAR * meter as f64 * pace || self.lines.len() >= 1000 {
                    break;
                }
                self.lines.push(Line { at, held: false });
                line += meter as f64;
            }
        }
        self.lines.reverse();
    }

    /// How many times likelier than before what was told makes it that a
    /// part began at a bar line `at`.
    fn told_of(&self, at: f64) -> f64 {
        let set = &self.settings;
        let near = |changed: bool, (times, within): (f64, f64)| {
            let off = self
                .signs
                .iter()
                .filter(|s| s.changed == changed)
                .map(|s| (s.at - at).abs());
            times * (-off.fold(f64::INFINITY, f64::min) / within).exp()
        };
        let due = self.clock - at >= TOLD_BY;
        let left = if due { set.untold } else { 1.0 };
        (left + near(true, set.told)) * (1.0 + near(false, set.back))
    }

    /// The odds of each place for the bar under way, from the song's first
    /// bar line to its last.
    fn work_out(&mut self) {
        self.lay();
        let set = self.settings;
        let mut odds = EVEN;
        if self.began.is_some() && !self.lines.is_empty() {
            odds = [(1.0 - set.lean) / (PLACES - 1) as f64; PLACES];
            odds[0] = set.lean;
        }
        for line in self.lines.iter().skip(1) {
            let told = self.told_of(line.at);
            // (The place each bar goes on to, and whether a part begins
            // there instead.)
            let mut next = [0.0; PLACES];
            for (place, next) in next.iter_mut().enumerate() {
                *next = odds[(place + PLACES - 1) % PLACES];
            }
            let mut begun = 0.0;
            for (place, next) in next.iter_mut().enumerate() {
                let chance = set.begins[BEGINS[place]];
                begun += *next * chance;
                *next *= 1.0 - chance;
            }
            next[0] += begun * told;
            let all: f64 = next.iter().sum();
            let even = set.leak + if line.held { 0.0 } else { set.fade };
            odds = next.map(|o| (1.0 - even) * o / all + even / PLACES as f64);
        }
        self.odds = odds;
    }

    /// The odds of each place of the bar under way.
    #[cfg(test)]
    pub fn odds(&self) -> &[f64; PLACES] {
        &self.odds
    }

    /// The likeliest place of the bar under way in its line of eight (of the
    /// two in the likeliest place in a line of four), how sure of its place
    /// in a line of four, and in a line of eight.
    pub fn best(&self) -> (usize, f32, f32) {
        let fours: [f64; 4] = std::array::from_fn(|m| self.odds[m] + self.odds[m + 4]);
        let m = (1..4).fold(0, |best, m| if fours[m] > fours[best] { m } else { best });
        let place = if self.odds[m + 4] > self.odds[m] { m + 4 } else { m };
        (place, fours[m] as f32, self.odds[place] as f32)
    }

    /// What is shown at a frame (`shown`): the bar under way with `gone` of
    /// it gone, `ahead` bars on from the one the lines were last worked out
    /// for (the picture's count may have gone over a line the grid's own has
    /// yet to); less sure where the picture's bars are `other` than the
    /// grid's own; a bar `seconds` long.
    pub fn show(&mut self, gone: f32, ahead: i64, other: bool, seconds: f32) {
        let (place, mut sure4, mut sure8) = self.best();
        if other {
            (sure4, sure8) = (sure4.min(OTHER), sure8.min(OTHER));
        }
        let place = (place as i64 + ahead).rem_euclid(PLACES as i64) as usize;
        let line_in = if sure4 >= SURE {
            ((4 - place % 4) as f32 - gone) * seconds
        } else {
            NOT_KNOWN
        };
        self.shown = [place as f32 + gone, sure4, sure8, line_in.clamp(0.0, NOT_KNOWN)];
    }
}

/// Which of `Settings::begins` is of each place.
const BEGINS: [usize; PLACES] = [0, 3, 2, 3, 1, 3, 2, 3];

impl Analysis {
    /// A hop of the music, after the nets (which have something new to say
    /// only where a look came in it): the lines go on with the grid's own
    /// bars, and with the form's changes.
    pub(super) fn hear_phrase(&mut self) {
        let at = At::of(&self.grid, &self.form);
        self.phrase.hear(&at, self.pace);
    }

    /// Another song began `ago` seconds back: what was heard since is the
    /// new song's, to keep (see `begin_song_parts` in analysis.rs).
    pub(super) fn begin_song_phrase(&mut self, ago: f32) {
        self.phrase.begin_song(ago);
    }

    /// A frame of the picture, `dt` seconds long, with what is `known` of
    /// a file heard through before. The bar is shown where the picture's
    /// count has it while that count's bars are the grid's own (the grid
    /// has hold, no song is known), and where they are not, on the grid's
    /// own and less surely.
    pub(super) fn follow_phrase(&mut self, _known: &Option<Known>, _dt: f32) {
        let grid = &self.grid;
        let (first, meter) = grid.own_bars();
        let own = (grid.heard() - first as f64).rem_euclid(meter as f64) / meter as f64;
        let shown = grid.bar as f64;
        let apart = shown - own;
        let same = grid.meter() == meter && (apart - apart.round()).abs() < 0.5 / meter as f64;
        let (gone, ahead) = if !same {
            (own, 0)
        } else if apart < -0.5 {
            (shown, 1)
        } else if apart > 0.5 {
            (shown, -1)
        } else {
            (shown, 0)
        };
        let seconds = meter as f32 * grid.period();
        self.phrase.show(gone as f32, ahead, !same, seconds);
        // (Of a song known, the frame has just been told the form's count
        // of changes and of drops where the picture is. What the form
        // itself tells is told of from there.)
        self.phrase.seen = (self.form.changes, self.form.drops);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SET: Settings = Settings {
        begins: [0.5, 0.1, 0.02, 0.02],
        lean: 0.6,
        leak: 0.01,
        fade: 0.2,
        told: (50.0, 0.4),
        back: (5.0, 0.4),
        untold: 0.7,
    };

    /// A grid that counts beats of `long` seconds from the first hop, in
    /// bars of four from beat `first`, holding the beat from `held` on; and
    /// a form that tells each of `changes` (when it was, in seconds, and how
    /// many seconds later it is told).
    struct Music<'a> {
        long: f64,
        first: usize,
        held: f64,
        changes: &'a [(f64, f64)],
    }

    const PLAIN: Music = Music {
        long: 0.5,
        first: 0,
        held: 4.0,
        changes: &[],
    };

    impl Music<'_> {
        fn at(&self, t: f64) -> At {
            let told = self.changes.iter().filter(|(at, late)| at + late <= t);
            At {
                beats: t / self.long,
                first: self.first,
                meter: 4,
                lock: if t >= self.held { 0.8 } else { 0.1 },
                period: self.long as f32,
                silent: false,
                changes: told.clone().count() as f32,
                told_late: told.last().map_or(0.0, |c| c.1 as f32),
                drops: 0.0,
            }
        }

        /// The follower heard on to `to` seconds, 5 ms a hop.
        fn heard(&self, phrase: &mut Phrase, to: f64) {
            while phrase.clock + 0.005 <= to {
                phrase.hear(&self.at(phrase.clock + 0.005), 0.005);
            }
        }
    }

    fn begun() -> Phrase {
        let mut phrase = Phrase::new(SET);
        phrase.begin_song(0.0);
        phrase
    }

    #[test]
    fn a_song_is_counted_from_its_first_bar() {
        let mut phrase = begun();
        // (Bars of 2 s from the song's first sound, held from the third on.)
        PLAIN.heard(&mut phrase, 3.9);
        assert_eq!(phrase.odds, EVEN);
        PLAIN.heard(&mut phrase, 6.1);
        assert_eq!(phrase.lines.len(), 4);
        assert_eq!(phrase.best().0, 3);
        PLAIN.heard(&mut phrase, 8.1);
        assert_eq!(phrase.best().0, 4);
        assert!((phrase.odds.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        // Where the song is not known to have begun, nothing is made of
        // where the beat was first held.
        let mut joined = Phrase::new(SET);
        PLAIN.heard(&mut joined, 6.1);
        assert!(joined.best().1 < 0.5, "{:?}", joined.best());
    }

    #[test]
    fn a_change_told_late_begins_a_line_where_it_was() {
        let mut phrase = begun();
        // (At the bar line of 10 s, told 3.5 s after it: so far the bar from
        // 12 s was the seventh of the first line.)
        let music = Music {
            changes: &[(10.1, 3.4)],
            ..PLAIN
        };
        music.heard(&mut phrase, 13.4);
        assert_eq!(phrase.best().0, 6);
        music.heard(&mut phrase, 13.6);
        assert_eq!(phrase.best().0, 1);
        music.heard(&mut phrase, 16.1);
        assert_eq!(phrase.best().0, 3);
    }

    #[test]
    fn a_change_on_a_line_makes_that_line_surer() {
        let (mut phrase, mut again) = (begun(), begun());
        PLAIN.heard(&mut phrase, 20.1);
        let music = Music {
            changes: &[(16.0, 3.5)],
            ..PLAIN
        };
        music.heard(&mut again, 20.1);
        assert_eq!((phrase.best().0, again.best().0), (2, 2));
        assert!(again.best().1 > phrase.best().1 + 0.1 && again.best().2 > phrase.best().2 + 0.1);
    }

    #[test]
    fn the_bars_found_elsewhere_are_laid_anew() {
        // The grid has its bars a beat late until 12 s; a part that begins
        // at 8 s is told by then.
        let late = Music {
            first: 1,
            changes: &[(8.0, 3.5)],
            ..PLAIN
        };
        let right = Music { first: 0, ..late };
        let (mut phrase, mut other) = (begun(), begun());
        late.heard(&mut phrase, 12.2);
        right.heard(&mut phrase, 14.1);
        right.heard(&mut other, 14.1);
        assert_eq!(phrase.lines.len(), other.lines.len());
        assert_eq!(phrase.odds, other.odds);
        assert_eq!(phrase.best().0, 3);
    }

    #[test]
    fn the_beat_counted_twice_as_fast_goes_on_from_the_same_lines() {
        // Beats of a second until 16 s, bars of 4 s; then of half a second.
        let slow = Music {
            long: 1.0,
            changes: &[(8.0, 3.5)],
            ..PLAIN
        };
        let mut phrase = begun();
        slow.heard(&mut phrase, 16.1);
        assert_eq!(phrase.lines.len(), 5);
        assert_eq!(phrase.best().0, 2);
        let count = phrase.count as f64;
        while phrase.clock < 20.1 {
            let t = phrase.clock + 0.005;
            let at = At {
                beats: count + (t - 16.0) / 0.5,
                ..Music { long: 0.5, ..slow }.at(t)
            };
            phrase.hear(&at, 0.005);
        }
        // The bar from 20 s is the seventh of two seconds from 8 s.
        assert_eq!(phrase.lines.len(), 11);
        assert_eq!(phrase.lines[4].at, 8.0);
        assert_eq!(phrase.best().0, 6);
    }

    #[test]
    fn a_song_told_late_is_counted_from_where_it_began() {
        let mut phrase = begun();
        PLAIN.heard(&mut phrase, 33.9);
        // (It is told at 34 s that another song began at 28.1.)
        phrase.begin_song(5.8);
        PLAIN.heard(&mut phrase, 34.1);
        assert_eq!(phrase.lines.len(), 4);
        assert_eq!(phrase.best().0, 3);
    }

    #[test]
    fn a_silence_forgets_the_lines() {
        let mut phrase = begun();
        PLAIN.heard(&mut phrase, 24.1);
        assert!(phrase.best().1 > 0.5);
        for i in 0..100 {
            let silent = At {
                silent: true,
                ..PLAIN.at(24.1 + i as f64 * 0.005)
            };
            phrase.hear(&silent, 0.005);
        }
        assert_eq!(phrase.odds, EVEN);
        PLAIN.heard(&mut phrase, 30.1);
        assert!(phrase.best().1 < 0.5 && phrase.lines.len() == 3);
    }

    #[test]
    fn bars_not_held_fall_toward_even() {
        let mut phrase = begun();
        PLAIN.heard(&mut phrase, 20.1);
        let sure = phrase.best().1;
        Music { held: 99.0, ..PLAIN }.heard(&mut phrase, 32.1);
        assert!(phrase.best().1 < sure - 0.1);
    }

    #[test]
    fn what_is_shown() {
        let mut phrase = begun();
        Music {
            changes: &[(8.0, 3.4), (16.0, 3.4)],
            ..PLAIN
        }
        .heard(&mut phrase, 20.1);
        let (place, four, eight) = phrase.best();
        assert_eq!(place, 2);
        assert!(four >= SURE && eight >= SURE, "{four} {eight}");
        phrase.show(0.5, 0, false, 2.0);
        assert_eq!(phrase.shown, [2.5, four, eight, 3.0]);
        // (The picture's count a moment ahead, over the next line.)
        phrase.show(0.0, 1, false, 2.0);
        assert_eq!(phrase.shown[0], 3.0);
        // On bars that are not the grid's own, not so sure.
        phrase.show(0.5, 0, true, 2.0);
        assert_eq!(phrase.shown, [2.5, OTHER, OTHER, NOT_KNOWN]);
    }

    #[test]
    fn lines_gone_by_are_counted() {
        let mut phrase = begun();
        Music {
            changes: &[(16.0, 3.4), (32.0, 3.4)],
            ..PLAIN
        }
        .heard(&mut phrase, 49.0);
        assert_eq!(phrase.phrases, 2.0);
        phrase.begin_song(0.1);
        assert_eq!(phrase.phrases, 0.0);
    }
}
