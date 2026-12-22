//! Phrases: the bars as lines of four and eight, where the music is in its
//! line and how sure of the lines.
//!
//! Most music goes in lines of four and eight bars, and a part of a song
//! begins one. So the bar under way is followed as a place in a line of
//! eight (and so in a line of four), with the odds of each place. Each bar
//! goes on to the next place, unless a part begins there: likely where a
//! line has ended, less so half through a line of eight, and seldom anywhere
//! else. How likely it did is weighed up by what the form net has to say of
//! that moment, look after look, for the eight seconds it goes on speaking
//! of it (form.rs: "a part began two seconds ago"); and before that, by how
//! soon it said one would. That is told bar line by bar line, and where a
//! part is as likely to begin as not, a word too weak for the form to tell
//! of a change counts too. A song begins a line with its first bar, where it
//! is known when it began; and while the grid does not hold the beat, or
//! where it moves its bars, the odds fall toward even.
//!
//! All of that is worked out again at each bar from the song's first: from
//! when each beat the grid counted fell, laid in bars as the grid has the
//! bars now. So a song told late has its first bars counted; and where the
//! grid finds its bars elsewhere, or counts at twice the pace, the bars
//! before are laid anew, and what was heard at them goes on counting. A
//! count that slips by a beat costs the place nothing but what the odds lose
//! where a part began between two of the bars as laid now.
//!
//! How sure of the lines it says it is (`Phrase::best`) is how often the
//! place it tells is right, the grid's own bars counted in: where they are
//! not the music's, so is no line of them, and the looser the grid holds the
//! beat the likelier that is.
//!
//! How likely each thing is was fitted once, on songs none of the nets heard
//! here were taught on (`FITTED`).

use std::collections::VecDeque;

use super::analysis::Analysis;
use super::form::{Form, SINCE};
use super::grid::Grid;
use super::sense::Sense;
use super::survey::Known;

/// Which of what is heard here has been measured to be worth showing (bits
/// of `Sense::knows`): the lines, and how long the part has played. Not yet
/// the kind of part, which is right too seldom where a microphone hears.
const KNOWN: &[u64] = &[Sense::PHRASE, Sense::PART_FOR];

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

/// How much of the music the lines are worked out from, in seconds, and at
/// the most how many of them.
const KEPT: f64 = 600.0;
const LINES: usize = 1000;

/// A beat longer or shorter than the one before it by more than this many
/// times is counted at another level, and not at another tempo: each beat
/// before it stands for as many of those after as one of `LEVELS` within
/// `NEARLY` of that (in logs), or if none is, for as many as it lasted.
const LEVEL: f64 = 1.2;
const LEVELS: [f64; 8] = [0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 1.5, 2.0, 3.0, 4.0];
const NEARLY: f64 = 0.1;

/// How far before a bar line a song's first sound may be, in bars, for that
/// bar to be its first; and how many seconds late a song may be told for
/// that sound to be known to the bar. (One told after a silence is, one the
/// mind tells of in the middle of the music is not.)
const NEAR: f64 = 0.25;
const TOLD_AT_ONCE: f32 = 1.0;

/// How many of the first beats held the bars before them are laid by.
const PACED: usize = 16;

/// Seconds from one look to the next (looks.rs), how many looks back the
/// form net says of each how likely a part began there, and how many at a
/// time alike.
const LOOK: f64 = 0.05;
const SAID_OF: usize = SINCE * STEP;
const STEP: usize = 10;

/// What it says of a moment, look after look, is kept as a running mean: a
/// plain one at first, and then each new word counts for this much of it.
const NEW: f32 = 0.08;

/// How many seconds either side of a bar line count as on it; how many looks
/// before one it is taken from how likely a part was to begin there; and how
/// many seconds after one the net has nothing more to say of it.
const WIDE: f64 = 0.5;
const COMING: usize = 6;
const SAID: f64 = SAID_OF as f64 * LOOK + WIDE + LOOK;

/// How many seconds after a leap in the song a bar line has to be for what
/// the net says of it to count: to the net the leap itself is the beginning
/// of a part. (One that does begin so soon after it is missed for that.)
const LEAPT: f64 = 1.25;

/// The least chance the net's word leaves that a part began, or that none did.
const EVER: f64 = 0.003;

/// How sure of the lines they are shown at the most on bars other than the
/// grid's own (the count shown led by the pulse net, or a song known).
const OTHER: f32 = 0.5;

/// How sure of the lines it must be for them to be told: for a line of
/// eight to be counted (`phrases`), for the seconds to the next line of
/// four to be given.
pub const SURE: f32 = 0.6;

/// The seconds to the next line where that is not known.
pub const NOT_KNOWN: f32 = 10.0;

/// What is shown where nothing is known (`Phrase::shown`).
const NOTHING: [f32; 4] = [0.0, 0.0, 0.0, NOT_KNOWN];

/// The follower's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// The chance that a part begins at a bar that would else be the first,
    /// the fifth, the third or the seventh, or any other of its line.
    pub begins: [f64; 4],
    /// The chance that a song's first bar is a line's first.
    pub lean: f64,
    /// How far the odds fall toward even at each bar, and besides at each
    /// that the grid does not hold the beat in, and at each that it moved
    /// its bars in: it had them wrong, or the music's moved.
    pub leak: f64,
    pub fade: f64,
    pub jolt: f64,
    /// How many times likelier what the form net has had of a bar line makes
    /// it that a part began there: `exp(a + b x)` of the log odds `x` it
    /// gives that. The `a` and the `b` of its words since, and of its words
    /// before the line.
    pub word: (f64, f64),
    pub coming: (f64, f64),
    /// How often the grid's bars are the music's, `a + b lock`: where they
    /// are not, the place told is right no more often than by chance.
    pub trust: (f64, f64),
}

/// The settings, fitted on the songs that may teach (trials/phrase.rs).
pub const FITTED: Settings = Settings {
    begins: [0.994, 0.205, 0.0552, 0.0111],
    lean: 0.999,
    leak: 0.00154,
    fade: 0.0133,
    jolt: 0.104,
    word: (1.13, 0.758),
    coming: (1.34, 0.76),
    trust: (0.125, 0.675),
};

/// Which of `Settings::begins` is of each place.
const BEGINS: [usize; PLACES] = [0, 3, 2, 3, 1, 3, 2, 3];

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
    /// How many words the form net has had (`Form::words`), and its last:
    /// how likely a part began each half second ago (`Said::ago`), and that
    /// one begins within the second.
    pub words: u32,
    pub ago: [f32; SINCE + 1],
    pub soon: f32,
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
            words: form.words,
            ago: form.word.map_or([0.0; SINCE + 1], |said| said.ago),
            soon: form.word.map_or(0.0, |said| said.soon[0]),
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

/// A look of the song so far: when it was; what the form net's words since
/// have had of a part beginning there, on average, and how many there have
/// been; and how likely its word then had one to begin within the second.
#[derive(Clone, Copy, Debug)]
struct Looked {
    at: f64,
    began: f32,
    words: u8,
    soon: f32,
}

/// A bar line of the song so far, as the grid has its bars now: when it was,
/// whether the grid held the beat there, and the odds of each place for the
/// bar it begins.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Line {
    at: f64,
    held: bool,
    odds: [f64; PLACES],
}

/// Odds alike for every place.
const EVEN: [f64; PLACES] = [1.0 / PLACES as f64; PLACES];

/// What is heard of the lines the bars make (`Sense::phrase`).
#[derive(Clone, Debug)]
pub struct Phrase {
    settings: Settings,
    /// Seconds heard, whether nothing has sounded for a while, and how
    /// firmly the grid holds the beat.
    clock: f64,
    silent: bool,
    lock: f64,
    /// When the song began, where that is known to the bar, and when it was
    /// last taken up at another place.
    began: Option<f64>,
    leapt: f64,
    /// The grid's own beats since then, the one under way last, and its
    /// number; and how the grid has its bars (the beat that begins one, and
    /// the beats to one).
    beats: VecDeque<Beat>,
    count: i64,
    bars: (usize, usize),
    /// When the grid moved its bars, since it first held the beat.
    moves: VecDeque<f64>,
    /// The looks since then, and how many words of the form net's there have
    /// been.
    looks: VecDeque<Looked>,
    words: u32,
    /// The bar lines, oldest first: the last is that of the bar under way.
    lines: Vec<Line>,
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
            lock: 0.0,
            began: None,
            leapt: f64::NEG_INFINITY,
            beats: VecDeque::new(),
            count: i64::MIN,
            bars: (0, 1),
            moves: VecDeque::new(),
            looks: VecDeque::new(),
            words: 0,
            lines: Vec::new(),
            place: 0,
            shown: NOTHING,
            phrases: 0.0,
        }
    }

    /// Another song began `ago` seconds back: what was heard since is its
    /// own, and where it is told at once, its first bar line is the nearest
    /// to its first sound.
    pub fn begin_song(&mut self, ago: f32) {
        let began = self.clock - ago as f64;
        self.forget(began);
        self.began = (ago <= TOLD_AT_ONCE).then_some(began);
        self.phrases = 0.0;
        self.lay();
        self.work_out(0);
        self.place = self.best().0;
    }

    /// The music goes on from another place in the song, so its lines are to
    /// be found again. (Those gone by are the song's still.)
    pub fn leap(&mut self) {
        self.leapt = self.clock;
        self.forget(f64::INFINITY);
        self.lay();
        self.place = self.best().0;
    }

    /// Let go of what was heard before `then` (seconds heard).
    fn forget(&mut self, then: f64) {
        while self.beats.front().is_some_and(|b| b.at < then) {
            self.beats.pop_front();
        }
        while self.looks.front().is_some_and(|l| l.at < then) {
            self.looks.pop_front();
        }
        while self.moves.front().is_some_and(|at| *at < then) {
            self.moves.pop_front();
        }
        self.began = self.began.filter(|began| *began >= then);
    }

    /// A hop of `dt` seconds has been heard, and the grid and the form say
    /// `at` of it.
    pub fn hear(&mut self, at: &At, dt: f32) {
        self.clock += dt as f64;
        self.lock = at.lock as f64;

        // (Nothing is counted through a silence, and after it the music may
        // go on anywhere.)
        let hushed = at.silent && !self.silent;
        self.silent = at.silent;
        if hushed {
            self.forget(f64::INFINITY);
        }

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

        // The form net's word, if it has had another.
        let said = at.words != self.words;
        self.words = at.words;
        if said {
            self.looks.push_back(Looked {
                at: self.clock,
                began: 0.0,
                words: 0,
                soon: at.soon,
            });
            for look in self.looks.iter_mut().rev() {
                let back = ((self.clock - look.at) / LOOK).round() as usize;
                if back >= SAID_OF {
                    break;
                }
                look.words = look.words.saturating_add(1);
                let share = NEW.max(1.0 / look.words as f32);
                look.began += (at.ago[back / STEP] / STEP as f32 - look.began) * share;
            }
        }

        // The lines: laid again where a bar begins or the grid's bars move,
        // and worked out again from there, or from the first of them that
        // the net still has something to say of.
        let bars = (at.first % at.meter.max(1), at.meter.max(1));
        let moved = bars != self.bars;
        self.bars = bars;
        let bar = begun && (self.count - bars.0 as i64).rem_euclid(bars.1 as i64) == 0;
        if moved && self.beats.iter().any(|b| b.held) {
            self.moves.push_back(self.clock);
        }
        if hushed || moved || bar {
            let old = self.clock - KEPT;
            if self.beats.front().is_some_and(|b| b.at < old) {
                self.forget(old);
            }
            self.lay();
            self.work_out(0);
        } else if said {
            let open = self.clock - SAID;
            self.work_out(self.lines.partition_point(|l| l.at < open));
        } else {
            return;
        }
        let (place, _, sure) = self.best();
        if bar && self.place == PLACES - 1 && place == 0 && sure >= SURE {
            self.phrases += 1.0;
        }
        self.place = place;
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
        // How many beats of now each beat lasted, and so how many before the
        // newest one each lies.
        let mut back = vec![0.0f64; n];
        let mut level = 1.0;
        for b in (first..n - 1).rev() {
            let (this, next) = (beats[b], beats[b + 1]);
            let jump = this.long / next.long;
            let mut lasted = level;
            if !(1.0 / LEVEL..=LEVEL).contains(&jump) {
                let near = |l: &f64| (l / jump).ln().abs() < NEARLY;
                let times = LEVELS.iter().copied().find(near).unwrap_or(jump);
                // (The beat that was under way then lasted as long as it
                // did: so many beats of one of the two, if about that.)
                let took = ((next.at - this.at) / next.long).max(NEARLY);
                let unit = times.min(1.0);
                let whole = (took / unit).round().max(1.0) * unit;
                lasted *= if (took - whole).abs() < 0.25 * unit {
                    whole
                } else {
                    took
                };
                level *= times;
            }
            back[b] = back[b + 1] + lasted;
        }
        let line_at = |at: f64, held: bool| Line { at, held, odds: EVEN };
        let (offset, meter) = (self.bars.0 as i64, self.bars.1 as i64);
        let mut line = (self.count - offset).rem_euclid(meter) as f64;
        let mut b = n - 1;
        while line <= back[first] + 1e-9 && self.lines.len() < LINES {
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
            self.lines.push(line_at(at, beats[b].held));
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
            while self.lines.len() < LINES {
                let at = beats[first].at - (line - back[first]) * pace;
                if at < began - NEAR * meter as f64 * pace {
                    break;
                }
                self.lines.push(line_at(at, false));
                line += meter as f64;
            }
        }
        self.lines.reverse();
    }

    /// How many times likelier what the form net has had of a bar line makes
    /// it that a part began there. `under_way`: it is the last line there is.
    fn told_of(&self, at: f64, under_way: bool) -> f64 {
        if at < self.leapt + LEAPT {
            return 1.0;
        }
        let after = self.looks.partition_point(|l| l.at < at);
        let ((a, b), x) = if under_way {
            let before = self.looks.range(after.saturating_sub(COMING)..after);
            let n = before.len().max(1) as f64;
            (self.settings.coming, before.map(|l| l.soon as f64).sum::<f64>() / n)
        } else {
            let near = self.looks.range(self.looks.partition_point(|l| l.at < at - WIDE)..);
            let on = near.take_while(|l| l.at <= at + WIDE);
            (self.settings.word, on.map(|l| l.began as f64).sum())
        };
        (a + b * ((x + EVER) / ((1.0 - x).max(0.0) + EVER)).ln()).exp()
    }

    /// The odds of each place for each bar, from the line `from` to the last.
    fn work_out(&mut self, from: usize) {
        let set = self.settings;
        for i in from..self.lines.len() {
            let line = self.lines[i];
            let before = i.checked_sub(1).map(|i| self.lines[i]);
            if before.is_none() && self.began.is_some() {
                self.lines[i].odds = [(1.0 - set.lean) / (PLACES - 1) as f64; PLACES];
                self.lines[i].odds[0] = set.lean;
                continue;
            }
            // (The place each bar goes on to, and whether a part begins
            // there instead.)
            let was = before.map_or(EVEN, |line| line.odds);
            let chance = |place: usize| set.begins[BEGINS[place]];
            let on = |place: usize| was[(place + PLACES - 1) % PLACES];
            let mut odds: [f64; PLACES] = std::array::from_fn(|p| on(p) * (1.0 - chance(p)));
            let begun: f64 = (0..PLACES).map(|p| on(p) * chance(p)).sum();
            odds[0] += begun * self.told_of(line.at, i + 1 == self.lines.len());
            let all: f64 = odds.iter().sum();
            let mut even = set.leak;
            if !line.held {
                even += set.fade;
            }
            let moves_by = |at: f64| self.moves.partition_point(|moved| *moved <= at);
            if before.is_some_and(|before| moves_by(before.at) < moves_by(line.at)) {
                even += set.jolt;
            }
            self.lines[i].odds = odds.map(|o| (1.0 - even) * o / all + even / PLACES as f64);
        }
    }

    /// The odds of each place for the bar under way.
    pub fn odds(&self) -> [f64; PLACES] {
        self.lines.last().map_or(EVEN, |line| line.odds)
    }

    /// The likeliest place of the bar under way in its line of eight (of the
    /// two in the likeliest place in a line of four), and how sure of its
    /// place in a line of four, and in a line of eight: how often it is right
    /// where the follower is as sure and the beat held as firmly.
    pub fn best(&self) -> (usize, f32, f32) {
        let odds = self.odds();
        let fours: [f64; 4] = std::array::from_fn(|m| odds[m] + odds[m + 4]);
        let m = (1..4).fold(0, |best, m| if fours[m] > fours[best] { m } else { best });
        let place = if odds[m + 4] > odds[m] { m + 4 } else { m };
        let (least, more) = self.settings.trust;
        let trust = (least + more * self.lock).clamp(0.0, 1.0);
        let sure = |odds: f64, chance: f64| (chance + trust * (odds - chance)) as f32;
        (place, sure(fours[m], 0.25), sure(odds[place], 0.125))
    }

    /// Whether it has anything to say: bars to count, or lines counted.
    pub fn counts(&self) -> bool {
        !self.lines.is_empty() || self.phrases > 0.0
    }

    /// What is shown at a frame (`shown`): the bar under way with `gone` of
    /// it gone, `ahead` bars on from the one the lines were last worked out
    /// for (the picture's count may have gone over a line the grid's own has
    /// yet to); less sure where the picture's bars are `other` than the
    /// grid's own; a bar `seconds` long. Nothing, where there are no bars to
    /// count.
    pub fn show(&mut self, gone: f32, ahead: i64, other: bool, seconds: f32) {
        if self.lines.is_empty() {
            self.shown = NOTHING;
            return;
        }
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

impl Analysis {
    /// A hop of the music, after the nets: the lines go on with the grid's
    /// own bars, and with the form net's word.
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SET: Settings = Settings {
        begins: [0.8, 0.3, 0.1, 0.02],
        lean: 0.9,
        leak: 0.002,
        fade: 0.1,
        jolt: 0.0,
        word: (2.0, 2.0),
        coming: (0.0, 0.0),
        trust: (1.0, 0.0),
    };

    /// A grid that counts beats of `long` seconds from the first hop, in
    /// bars of four from beat `first`, holding the beat from `held` on; and
    /// a form net that has it from half a second after each of `changes`
    /// (seconds) on that a part began then, `sure` of it.
    #[derive(Clone, Copy)]
    struct Music<'a> {
        long: f64,
        first: usize,
        held: f64,
        changes: &'a [f64],
        sure: f32,
    }

    const PLAIN: Music = Music {
        long: 0.5,
        first: 0,
        held: 4.0,
        changes: &[],
        sure: 0.9,
    };

    impl Music<'_> {
        fn at(&self, t: f64) -> At {
            let mut ago = [0.002; SINCE + 1];
            if let Some(change) = self.changes.iter().rev().find(|c| **c + 0.5 <= t) {
                ago[(((t - change) / LOOK).round() as usize / STEP).min(SINCE)] = self.sure;
            }
            At {
                beats: t / self.long,
                first: self.first,
                meter: 4,
                lock: if t >= self.held { 0.8 } else { 0.1 },
                period: self.long as f32,
                silent: false,
                words: (t / LOOK + 1e-6) as u32,
                ago,
                soon: 0.01,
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
        assert_eq!(phrase.odds(), EVEN);
        PLAIN.heard(&mut phrase, 6.1);
        assert_eq!(phrase.lines.len(), 4);
        assert_eq!(phrase.best().0, 3);
        PLAIN.heard(&mut phrase, 8.1);
        assert_eq!(phrase.best().0, 4);
        assert!((phrase.odds().iter().sum::<f64>() - 1.0).abs() < 1e-9);
        // Where the song is not known to have begun, nothing is made of
        // where the beat was first held.
        let mut joined = Phrase::new(SET);
        PLAIN.heard(&mut joined, 6.1);
        assert!(joined.best().1 < 0.5, "{:?}", joined.best());
    }

    #[test]
    fn a_part_begins_a_line_where_it_began() {
        let mut phrase = begun();
        // (At the bar line of 10 s: until it is heard, the bar from 10 s is
        // the sixth of the first line.)
        let music = Music {
            changes: &[10.0],
            ..PLAIN
        };
        music.heard(&mut phrase, 10.4);
        assert_eq!(phrase.best().0, 5);
        music.heard(&mut phrase, 13.9);
        assert_eq!(phrase.best().0, 1);
        music.heard(&mut phrase, 16.1);
        assert_eq!(phrase.best().0, 3);
    }

    #[test]
    fn a_word_too_weak_to_move_a_line_bears_one_out() {
        let heard = |changes: &[f64]| {
            let mut phrase = begun();
            Music {
                changes,
                sure: 0.3,
                ..PLAIN
            }
            .heard(&mut phrase, 20.1);
            phrase.best()
        };
        let (none, on, off) = (heard(&[]), heard(&[16.0]), heard(&[14.0]));
        assert_eq!((none.0, on.0, off.0), (2, 2, 2));
        assert!(on.1 > none.1 && on.2 > none.2, "{none:?} {on:?}");
        assert!(off.1 < none.1 && off.2 < none.2, "{none:?} {off:?}");
    }

    #[test]
    fn the_bars_found_elsewhere_are_laid_anew() {
        // The grid has its bars a beat late until 12 s; a part that begins
        // at 8 s is heard by then.
        let late = Music {
            first: 1,
            changes: &[8.0],
            ..PLAIN
        };
        let right = Music { first: 0, ..late };
        let (mut phrase, mut other) = (begun(), begun());
        late.heard(&mut phrase, 12.2);
        right.heard(&mut phrase, 14.1);
        right.heard(&mut other, 14.1);
        assert_eq!(phrase.lines, other.lines);
        assert_eq!(phrase.best().0, 3);
        // (The move itself makes the lines less sure, where it is to.)
        phrase.settings.jolt = 0.1;
        let sure = phrase.best().1;
        phrase.work_out(0);
        assert!(phrase.best().0 == 3 && phrase.best().1 < sure);
    }

    #[test]
    fn the_beat_counted_twice_as_fast_goes_on_from_the_same_lines() {
        // Beats of a second until 16 s, bars of 4 s; then of half a second.
        let slow = Music {
            long: 1.0,
            changes: &[8.0],
            ..PLAIN
        };
        let mut phrase = begun();
        slow.heard(&mut phrase, 16.1);
        assert_eq!(phrase.lines.len(), 5);
        assert_eq!(phrase.best().0, 2);
        while phrase.clock < 20.1 {
            let t = phrase.clock + 0.005;
            let at = At {
                beats: 16.0 + (t - 16.0) / 0.5,
                ..Music { long: 0.5, ..slow }.at(t)
            };
            phrase.hear(&at, 0.005);
        }
        // The bar from 20 s is the seventh of two seconds from 8 s.
        assert_eq!(phrase.lines.len(), 11);
        assert!((phrase.lines[4].at - 8.0).abs() < 1e-6, "{:?}", phrase.lines[4]);
        assert_eq!(phrase.best().0, 6);
    }

    #[test]
    fn a_song_told_late_is_counted_from_where_it_began() {
        // (It is told at 34 s that another song began at 28.1, and a part of
        // it begins at 30.)
        let music = Music {
            changes: &[30.0],
            ..PLAIN
        };
        let mut phrase = begun();
        music.heard(&mut phrase, 33.9);
        phrase.begin_song(5.8);
        assert_eq!(phrase.lines.len(), 2);
        music.heard(&mut phrase, 34.1);
        assert_eq!((phrase.lines.len(), phrase.best().0), (3, 2));
        // Told at its first sound, it is counted from its first bar line.
        phrase.begin_song(0.15);
        PLAIN.heard(&mut phrase, 38.1);
        assert_eq!((phrase.lines.len(), phrase.best().0), (3, 2));
    }

    #[test]
    fn a_silence_forgets_the_lines() {
        let hushed = |phrase: &mut Phrase| {
            let from = phrase.clock;
            for i in 0..100 {
                let silent = At {
                    silent: true,
                    ..PLAIN.at(from + i as f64 * 0.005)
                };
                phrase.hear(&silent, 0.005);
            }
            assert_eq!(phrase.odds(), EVEN);
            phrase.show(0.5, 0, false, 2.0);
            assert_eq!(phrase.shown, NOTHING);
        };
        // (Three bars in, no line of eight has gone by: nothing to say.)
        let mut phrase = begun();
        PLAIN.heard(&mut phrase, 8.1);
        assert!(phrase.counts());
        hushed(&mut phrase);
        assert!(!phrase.counts());
        // Those gone by before it are still the song's.
        let mut phrase = begun();
        PLAIN.heard(&mut phrase, 24.1);
        assert!(phrase.best().1 > 0.5);
        hushed(&mut phrase);
        assert!(phrase.counts() && phrase.phrases == 1.0);
        PLAIN.heard(&mut phrase, 30.1);
        assert!(phrase.best().1 < 0.5 && phrase.lines.len() == 3);
    }

    #[test]
    fn a_leap_forgets_the_lines() {
        let mut a = Analysis::new();
        a.phrase = begun();
        PLAIN.heard(&mut a.phrase, 24.1);
        assert!(a.phrase.best().1 > 0.5);
        a.expect_leap();
        let phrase = &mut a.phrase;
        phrase.show(0.5, 0, false, 2.0);
        assert_eq!((phrase.odds(), phrase.shown), (EVEN, NOTHING));
        // The line gone by before it is still the song's. Where the bars
        // after it lie is not said surely until a part begins.
        assert!(phrase.counts() && phrase.phrases == 1.0);
        PLAIN.heard(phrase, 30.1);
        assert!(phrase.best().1 < 0.5 && phrase.lines.len() == 3);
    }

    #[test]
    fn a_leap_is_not_taken_for_the_beginning_of_a_part() {
        // (The form net has it that one began a second after the leap, and
        // then of another where one did.)
        for (part, found) in [(26.0, false), (28.0, true)] {
            let mut phrase = begun();
            PLAIN.heard(&mut phrase, 25.0);
            phrase.leap();
            let changes = &[part];
            Music { changes, ..PLAIN }.heard(&mut phrase, 31.9);
            assert_eq!(phrase.best().1 > 0.5, found, "{part}: {:?}", phrase.best());
        }
    }

    #[test]
    fn bars_not_held_fall_toward_even() {
        let music = Music {
            changes: &[8.0, 16.0],
            ..PLAIN
        };
        let mut phrase = begun();
        music.heard(&mut phrase, 24.1);
        let sure = phrase.best().1;
        Music { held: 99.0, ..music }.heard(&mut phrase, 32.1);
        assert!(phrase.best().1 < sure - 0.1, "{sure} {:?}", phrase.best());
    }

    #[test]
    fn it_is_no_surer_than_the_beat_is_held() {
        let music = Music {
            changes: &[8.0, 16.0],
            ..PLAIN
        };
        let mut phrase = begun();
        music.heard(&mut phrase, 20.1);
        let (place, four, eight) = phrase.best();
        // (The beat is held at 0.8.)
        phrase.settings.trust = (0.1, 0.5);
        let held = phrase.best();
        assert_eq!(held.0, place);
        assert!((held.1 - (0.25 + 0.5 * (four - 0.25))).abs() < 1e-6);
        assert!((held.2 - (0.125 + 0.5 * (eight - 0.125))).abs() < 1e-6);
        phrase.lock = 0.0;
        assert!(phrase.best().1 < 0.35);
    }

    /// Worked out look by look from the last lines alone, the odds are what
    /// they are worked out from the song's first.
    #[test]
    fn the_lines_behind_the_net_s_word_stand() {
        let music = Music {
            changes: &[10.0, 26.0, 40.0],
            sure: 0.5,
            ..PLAIN
        };
        let mut phrase = begun();
        for to in [9.97, 21.0, 33.3, 47.9] {
            music.heard(&mut phrase, to);
            let mut whole = phrase.clone();
            whole.work_out(0);
            assert_eq!(phrase.lines, whole.lines, "{to}");
        }
    }

    #[test]
    fn what_is_shown() {
        let mut phrase = begun();
        Music {
            changes: &[8.0, 16.0],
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
            changes: &[16.0, 32.0],
            ..PLAIN
        }
        .heard(&mut phrase, 49.0);
        assert_eq!(phrase.phrases, 3.0);
        phrase.begin_song(0.1);
        assert_eq!(phrase.phrases, 0.0);
    }
}
