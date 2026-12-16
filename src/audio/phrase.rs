//! Phrases: the bars as lines of four and eight, where the music is in its
//! line and how sure of the lines.
//!
//! Most music goes in lines of four and eight bars, and a part of a song
//! begins one. So the bar under way is followed, on the grid's own count
//! of bars, as a place in a line of eight (and so in a line of four), with
//! the odds of each place. Each bar goes on to the next place, but for a
//! small chance that a line begins anew there (a link of a bar or two, a
//! line of six). Where the form tells that the song went over to another
//! part, or that the beat came back after a break, a line is likelier to
//! have begun at the bar line that is dated to, and the bars since are
//! worked out again. At a song's start a line leans toward beginning at the
//! first bar the grid holds the beat in, and while it does not hold the
//! beat the odds fall toward even. How likely each of those is was fitted
//! once, on songs none of the nets heard here were taught on (`FITTED`).

use std::collections::VecDeque;

use super::analysis::Analysis;
use super::survey::Known;

/// Places in a line of eight bars. The place in a line of four is the same
/// place counted in fours.
pub const PLACES: usize = 8;

/// How firmly the grid must hold the beat for its bars to be counted on
/// (grid.rs `HELD`).
const HELD: f32 = 0.3;

/// The bars kept, so that a change of part told late can be dated back.
const BACK: usize = 16;

/// How near a bar line a change of part or a drop must be dated, in bars,
/// to begin a line there.
const NEAR: f64 = 0.25;

/// A beat that grows longer or shorter by more than this share at once is a
/// new tempo (grid.rs); for `SHAKEN.0` bars after it the lines are shown no
/// surer than `SHAKEN.1`, and so are lines on bars other than the grid's
/// own (the count shown led by the pulse net, or a song known).
const JUMP: f32 = 0.04;
const SHAKEN: (u32, f32) = (2, 0.5);

/// How sure of the lines it must be for them to be told: for a line of
/// eight to be counted (`phrases`), for the seconds to the next line of
/// four to be given.
pub const SURE: f32 = 0.6;

/// The seconds to the next line where that is not known.
pub const NOT_KNOWN: f32 = 10.0;

/// The follower's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// The chance at each bar that a line begins there, whatever came before
    /// (r).
    pub anew: f64,
    /// How likely a change of part, as the form tells and dates it, is to
    /// have begun a line at the bar line it is dated to (ρ); and the beat
    /// coming back after a break (ρ for drops).
    pub change: f64,
    pub drop: f64,
    /// How far the odds fall toward even in a bar the grid does not hold the
    /// beat in (λ).
    pub fade: f64,
    /// How far the lines lean toward one beginning at the first bar of a
    /// song that the grid holds the beat in.
    pub start: f64,
}

/// The settings, fitted on the songs that may teach (see trials/phrase.rs).
pub const FITTED: Settings = Settings {
    anew: 0.04,
    change: 0.5,
    drop: 0.5,
    fade: 0.1,
    start: 0.0,
};

/// What the grid and the form say at a hop, as the follower takes it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct At {
    /// The grid's own count of beats where the music has been heard to
    /// (`Grid::heard`); which beat of it begins a bar, and the beats to the
    /// bar (`Grid::own_bars`); how firmly the beat is held; and the seconds
    /// a beat takes, as shown.
    pub beats: f64,
    pub first: usize,
    pub meter: usize,
    pub lock: f32,
    pub period: f32,
    /// How many changes of part the form has told, how long after it
    /// happened the last was told (`Form::told_late`), and how many times
    /// the beat has come back after a break.
    pub changes: f32,
    pub told_late: f32,
    pub drops: f32,
}

/// What happens to the lines, as `Phrase::update` raises it from what the
/// grid and the form say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Another song has begun.
    Song,
    /// A bar has begun, `at` (seconds heard), on the grid's own count; and
    /// whether the grid held the beat then.
    Bar {
        at: f64,
        held: bool,
    },
    /// The grid's bars have moved: another beat begins them, or (`meter`)
    /// another number of beats makes one.
    Moved {
        meter: bool,
    },
    /// The tempo has jumped.
    Jump,
    /// A change of part, as dated back (`at`); the beat come back after a
    /// break, `at` when it was told.
    Change {
        at: f64,
    },
    Drop {
        at: f64,
    },
}

/// A bar heard lately: when it began, whether the grid held the beat, how
/// much of the odds were kept through the lines begun at it (1 where none
/// was), and the odds of its places before those lines and after them.
#[derive(Clone, Copy, Debug)]
struct Kept {
    at: f64,
    held: bool,
    keep: f64,
    before: [f64; PLACES],
    odds: [f64; PLACES],
}

/// Odds alike for every place.
const EVEN: [f64; PLACES] = [1.0 / PLACES as f64; PLACES];

/// What is heard of the lines the bars make (`Sense::phrase`).
#[derive(Clone, Debug)]
pub struct Phrase {
    settings: Settings,
    /// The odds of each place for the bar under way.
    odds: [f64; PLACES],
    /// The bars heard lately, the bar under way last.
    kept: VecDeque<Kept>,
    /// The bar under way on the grid's own count (none before the first
    /// hop), and the bars it was counted in (the beat that begins one, and
    /// the beats to one).
    bar: Option<i64>,
    bars: (usize, usize),
    /// Seconds heard; the form's counts of changes and of drops and the
    /// seconds a beat takes, as last seen.
    clock: f64,
    seen: (f32, f32, f32),
    /// Whether the song's first held bar is still to come; how many bars
    /// are still shaken by a jump of the tempo; how much of the odds the
    /// next bar keeps (a change dated just before its line).
    starting: bool,
    shaken: u32,
    next: f64,
    /// The likeliest place of the bar under way, as last worked out.
    place: usize,
    /// What is shown at the frame: which bar of its line of eight the music
    /// is in, with the share of the bar gone; how sure of the lines of four,
    /// and of eight; seconds to the next line of four (`NOT_KNOWN` unless
    /// sure of it). And how many lines of eight have gone by surely since
    /// the song began.
    pub shown: [f32; 4],
    pub phrases: f32,
    /// Changes and drops dated near a bar line, and not (for the measures).
    pub taken: u32,
    pub missed: u32,
    /// Each event as raised, with the seconds heard then (for the measures).
    #[cfg(test)]
    pub log: Option<Vec<(f64, Event)>>,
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
            odds: EVEN,
            kept: VecDeque::with_capacity(BACK),
            bar: None,
            bars: (0, 0),
            clock: 0.0,
            seen: (0.0, 0.0, 0.0),
            starting: true,
            shaken: 0,
            next: 1.0,
            place: 0,
            shown: [0.0, 0.0, 0.0, NOT_KNOWN],
            phrases: 0.0,
            taken: 0,
            missed: 0,
            #[cfg(test)]
            log: None,
        }
    }

    /// Another song has begun: nothing is known of its lines.
    pub fn begin_song(&mut self) {
        self.raise(Event::Song);
    }

    /// A hop of `dt` seconds has been heard, and the grid and the form say
    /// `at` of it.
    pub fn update(&mut self, at: &At, dt: f32) {
        self.clock += dt as f64;
        let meter = at.meter.max(1);
        let bar = ((at.beats - at.first as f64) / meter as f64).floor() as i64;
        let (changes, drops, period) = self.seen;
        match self.bar {
            // (A line does not begin again because the grid found its bars
            // elsewhere: the place goes on, from the new bar line.)
            Some(_) if (at.first, meter) != self.bars => {
                self.raise(Event::Moved {
                    meter: meter != self.bars.1,
                });
                self.bar = Some(bar);
            }
            Some(was) if bar > was => {
                for _ in 0..(bar - was).min(BACK as i64) {
                    self.raise(Event::Bar {
                        at: self.clock,
                        held: at.lock >= HELD,
                    });
                }
                self.bar = Some(bar);
            }
            Some(_) => {}
            None => self.bar = Some(bar),
        }
        self.bars = (at.first, meter);
        if period > 0.0 && at.period > 0.0 && (at.period / period - 1.0).abs() > JUMP {
            self.raise(Event::Jump);
        }
        if at.changes > changes {
            // (Told by the form's own rule, not its net, a change is a bar
            // and a beat back.)
            let late = if at.told_late > 0.0 {
                at.told_late
            } else {
                (meter + 1) as f32 * at.period
            };
            self.raise(Event::Change {
                at: self.clock - late as f64,
            });
        }
        if at.drops > drops {
            self.raise(Event::Drop { at: self.clock });
        }
        self.seen = (at.changes, at.drops, at.period);
    }

    fn raise(&mut self, event: Event) {
        #[cfg(test)]
        if let Some(log) = &mut self.log {
            log.push((self.clock, event));
        }
        self.event(event);
    }

    /// What `event` does to the lines.
    pub fn event(&mut self, event: Event) {
        match event {
            Event::Song => {
                self.odds = EVEN;
                self.kept.clear();
                (self.starting, self.shaken, self.next) = (true, 0, 1.0);
                self.phrases = 0.0;
                self.place = self.best().0;
            }
            Event::Bar { at, held } => self.bar_begun(at, held),
            Event::Moved { meter } => {
                if meter {
                    self.odds = EVEN;
                }
                self.kept.clear();
                self.next = 1.0;
                self.place = self.best().0;
            }
            Event::Jump => self.shaken = SHAKEN.0,
            Event::Change { at } => self.begun_at(at, self.settings.change),
            Event::Drop { at } => self.begun_at(at, self.settings.drop),
        }
    }

    /// A bar has begun `at`.
    fn bar_begun(&mut self, at: f64, held: bool) {
        let mut keep = std::mem::replace(&mut self.next, 1.0);
        if held && self.starting {
            keep *= 1.0 - self.settings.start;
            self.starting = false;
        }
        let before = on(&self.settings, &self.odds, held);
        let odds = begun(&before, keep);
        if self.kept.len() == BACK {
            self.kept.pop_front();
        }
        self.kept.push_back(Kept {
            at,
            held,
            keep,
            before,
            odds,
        });
        self.odds = odds;
        self.shaken = self.shaken.saturating_sub(1);
        let (place, _, sure8) = self.best();
        if self.place == PLACES - 1 && place == 0 && sure8 >= SURE {
            self.phrases += 1.0;
        }
        self.place = place;
    }

    /// A line likelier to have begun at the bar line nearest `at` (seconds
    /// heard), by `weight`: if that is one of the bars kept, and `at` is
    /// within `NEAR` of a bar of its line. The odds of each bar since are
    /// worked out again.
    fn begun_at(&mut self, at: f64, weight: f64) {
        let n = self.kept.len();
        // (Dated just before the line of the bar still to come.)
        if n >= 2 {
            let (last, bar) = (self.kept[n - 1].at, self.kept[n - 1].at - self.kept[n - 2].at);
            if bar > 0.0 && at > last + (1.0 - NEAR) * bar {
                self.next *= 1.0 - weight;
                self.taken += 1;
                return;
            }
        }
        let nearest = (0..n).min_by(|&a, &b| (self.kept[a].at - at).abs().total_cmp(&(self.kept[b].at - at).abs()));
        let Some(i) = nearest else {
            self.missed += 1;
            return;
        };
        let bar = if i + 1 < n {
            self.kept[i + 1].at - self.kept[i].at
        } else if i > 0 {
            self.kept[i].at - self.kept[i - 1].at
        } else {
            0.0
        };
        if bar <= 0.0 || (self.kept[i].at - at).abs() > NEAR * bar {
            self.missed += 1;
            return;
        }
        self.taken += 1;
        let settings = self.settings;
        let line = &mut self.kept[i];
        line.keep *= 1.0 - weight;
        line.odds = begun(&line.before, line.keep);
        let mut odds = line.odds;
        for kept in self.kept.iter_mut().skip(i + 1) {
            kept.before = on(&settings, &odds, kept.held);
            kept.odds = begun(&kept.before, kept.keep);
            odds = kept.odds;
        }
        self.odds = odds;
        self.place = self.best().0;
    }

    /// The odds of each place of the bar under way.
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
        let most = if self.shaken > 0 { SHAKEN.1 } else { 1.0 };
        (place, (fours[m] as f32).min(most), (self.odds[place] as f32).min(most))
    }

    /// What is shown at a frame (`shown`): the bar under way with `gone` of
    /// it gone, `ahead` bars on from the one the lines were last worked out
    /// for (the picture's count may have gone over a line the grid's own has
    /// yet to); less sure where the picture's bars are `other` than the
    /// grid's own; a bar `seconds` long.
    pub fn show(&mut self, gone: f32, ahead: i64, other: bool, seconds: f32) {
        let (place, mut sure4, mut sure8) = self.best();
        if other {
            (sure4, sure8) = (sure4.min(SHAKEN.1), sure8.min(SHAKEN.1));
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

/// The odds of each place of the next bar, from `odds` of this one: each
/// place goes on to the next, but for the chance that a line begins anew
/// there; and in a bar the beat is not `held` in, all fall toward even.
fn on(settings: &Settings, odds: &[f64; PLACES], held: bool) -> [f64; PLACES] {
    let Settings { anew, fade, .. } = *settings;
    let mut out: [f64; PLACES] = std::array::from_fn(|b| (1.0 - anew) * odds[(b + PLACES - 1) % PLACES]);
    out[0] += anew;
    if !held {
        for o in &mut out {
            *o += fade * (1.0 / PLACES as f64 - *o);
        }
    }
    out
}

/// `odds`, with a line begun at the bar for all but `keep` of them.
fn begun(odds: &[f64; PLACES], keep: f64) -> [f64; PLACES] {
    let total: f64 = odds.iter().sum();
    let mut out = odds.map(|o| keep * o / total);
    out[0] += 1.0 - keep;
    out
}

impl Analysis {
    /// A hop of the music, after the nets (which have something new to say
    /// only where a look came in it): the lines go on with the grid's own
    /// bars, and with the form's changes.
    pub(super) fn hear_phrase(&mut self) {
        let (first, meter) = self.grid.own_bars();
        let at = At {
            beats: self.grid.heard(),
            first,
            meter,
            lock: self.grid.lock,
            period: self.grid.period(),
            changes: self.form.changes,
            told_late: self.form.told_late,
            drops: self.form.drops,
        };
        self.phrase.update(&at, self.pace);
    }

    /// Another song began `ago` seconds back: what was heard since is the
    /// new song's, to keep (see `begin_song_parts` in analysis.rs).
    pub(super) fn begin_song_phrase(&mut self, _ago: f32) {
        self.phrase.begin_song();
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SET: Settings = Settings {
        anew: 0.05,
        change: 0.6,
        drop: 0.4,
        fade: 0.2,
        start: 0.3,
    };

    /// The follower heard on to `to` seconds, 5 ms a hop, as a grid counts
    /// bars of four at 120 beats a minute from the first hop (bar lines
    /// every 2 s), holding the beat; with a change of part at each of
    /// `changes` (seconds), told so many seconds after.
    fn hear(phrase: &mut Phrase, to: f64, changes: &[(f64, f32)]) {
        let dt = 0.005f32;
        while phrase.clock + dt as f64 <= to {
            let t = phrase.clock + dt as f64;
            let told: Vec<_> = changes.iter().filter(|(at, late)| at + *late as f64 <= t).collect();
            let at = At {
                beats: t / 0.5,
                first: 0,
                meter: 4,
                lock: 0.8,
                period: 0.5,
                changes: told.len() as f32,
                told_late: told.last().map_or(0.0, |c| c.1),
                drops: 0.0,
            };
            phrase.update(&at, dt);
        }
    }

    #[test]
    fn a_line_goes_on_bar_by_bar() {
        let mut phrase = Phrase::new(SET);
        phrase.begin_song();
        // (The first bar held in leans toward a line's beginning.)
        hear(&mut phrase, 2.01, &[]);
        let (place, sure4, _) = phrase.best();
        assert_eq!(place, 0);
        assert!(sure4 > 0.25, "{sure4}");
        hear(&mut phrase, 8.01, &[]);
        assert_eq!(phrase.best().0, 3);
        let odds: f64 = phrase.odds().iter().sum();
        assert!((odds - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_change_told_late_begins_a_line_where_it_was() {
        let mut phrase = Phrase::new(Settings { start: 0.0, ..SET });
        phrase.begin_song();
        // (A change at the bar line of 10 s, told 3 s after it.)
        hear(&mut phrase, 13.5, &[(10.0, 3.0)]);
        assert_eq!(phrase.taken, 1);
        // The bar from 12 s is the second of its line.
        assert_eq!(phrase.best().0, 1);
        // One dated far from any bar line moves nothing.
        let before = *phrase.odds();
        let mut off = phrase.clone();
        off.event(Event::Change { at: 11.0 });
        assert_eq!(off.missed, 1);
        assert_eq!(*off.odds(), before);
    }

    #[test]
    fn a_change_on_a_line_of_four_makes_that_line_surer() {
        let mut phrase = Phrase::new(SET);
        phrase.begin_song();
        hear(&mut phrase, 16.1, &[(2.0, 2.5)]);
        let (place, sure4, _) = phrase.best();
        // (The bar from 16 s is the eighth from the line at 2 s.)
        assert_eq!(place, 7);
        let mut again = phrase.clone();
        again.event(Event::Change { at: 10.0 });
        let (place_again, sure4_again, _) = again.best();
        assert_eq!(place_again, 3);
        assert!(sure4_again > sure4, "{sure4} {sure4_again}");
    }

    #[test]
    fn the_bars_moving_keeps_the_place_and_another_meter_forgets_it() {
        let mut phrase = Phrase::new(SET);
        phrase.begin_song();
        hear(&mut phrase, 8.1, &[]);
        let before = *phrase.odds();
        let mut at = At {
            beats: 8.1 / 0.5,
            first: 1,
            meter: 4,
            lock: 0.8,
            period: 0.5,
            ..At::default()
        };
        phrase.update(&at, 0.005);
        assert_eq!(*phrase.odds(), before);
        at.meter = 3;
        phrase.update(&at, 0.005);
        assert_eq!(*phrase.odds(), EVEN);
    }

    #[test]
    fn unheld_bars_fall_toward_even_and_a_jump_shakes_the_lines() {
        let mut phrase = Phrase::new(SET);
        phrase.begin_song();
        hear(&mut phrase, 8.1, &[(2.0, 2.5)]);
        let sure = phrase.best().1;
        let mut at = At {
            first: 0,
            meter: 4,
            lock: 0.1,
            period: 0.5,
            changes: 1.0,
            ..At::default()
        };
        for i in 0..800 {
            at.beats = (8.1 + i as f64 * 0.005) / 0.5;
            phrase.update(&at, 0.005);
        }
        assert!(phrase.best().1 < sure);
        at.period = 0.45;
        phrase.update(&at, 0.005);
        assert!(phrase.best().1 <= SHAKEN.1);
    }

    #[test]
    fn the_events_alone_give_the_same_lines() {
        let mut phrase = Phrase::new(SET);
        phrase.log = Some(Vec::new());
        phrase.begin_song();
        hear(&mut phrase, 30.0, &[(4.0, 2.9), (13.0, 3.1), (22.0, 0.4)]);
        assert_eq!((phrase.taken, phrase.missed), (2, 1));
        let mut again = Phrase::new(SET);
        for &(_, event) in phrase.log.as_ref().unwrap() {
            again.event(event);
        }
        assert_eq!(again.odds(), phrase.odds());
        assert_eq!((again.taken, again.missed), (phrase.taken, phrase.missed));
    }

    #[test]
    fn what_is_shown() {
        let mut phrase = Phrase::new(SET);
        phrase.begin_song();
        hear(&mut phrase, 12.1, &[(2.0, 2.5), (10.0, 0.5)]);
        let (place, sure4, _) = phrase.best();
        assert_eq!(place, 1);
        assert!(sure4 >= SURE, "{sure4}");
        phrase.show(0.5, 0, false, 2.0);
        assert_eq!(phrase.shown[0], 1.5);
        assert_eq!(phrase.shown[3], 5.0);
        phrase.show(0.5, 0, true, 2.0);
        assert!(phrase.shown[1] <= SHAKEN.1);
        assert_eq!(phrase.shown[3], NOT_KNOWN);
    }
}
