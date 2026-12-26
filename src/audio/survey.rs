//! Hearing a whole file before it is played. When a file is loaded, a
//! second analyzer (the surveyor, on a thread of its own) hears it from
//! end to end as fast as it can, dozens of times faster than it plays,
//! and writes down where every beat falls, which beats begin bars, where
//! the song goes from one part to another, and where the beat comes back
//! (`Song`). The render thread reads that against where in the file the
//! sound it has just heard lies (`Song::at`), and so knows the music's
//! time from the file's first second and after every seek, rather than
//! five seconds on; knows a change of part when it happens, rather than
//! a bar later; and knows how long it is until the next.
//!
//! The song's beats and bars are found in the whole of it (whole.rs):
//! its tempo for all of it together, the level its beat is counted at by
//! how the kick and the snare take turns in it, its beats laid from its
//! first second to its last, and its bars begun where the low end comes
//! in and the harmony moves over the whole song. They are found anew as
//! more of the song is heard (after its first twenty seconds, and each
//! time it has been heard twice as far), and for good at its end.
//!
//! Until the first of those, and past where the last of them reaches,
//! the beats are the ones the surveyor's own grid counted as it went:
//! what the render thread's own analyzer would have found, hearing the
//! same sound much the same way; but with more of the song to go by, a bar
//! begins where it does for most of the bars around; and the song's
//! beginning, which a grid hears before it has hold of the music, is
//! counted backwards: a second grid is told the song's first minute from
//! where the first had hold back to the song's first second, and its
//! beats are the song's from where the two agree.
//!
//! Music from elsewhere (what the system plays, the microphone) and the
//! demo have no survey, and are heard only as they sound.

use super::analysis::{AGE_CAP, Analysis, For, PACE};
use super::form::Form;
use super::grid::{self, Grid, Hop, WAITS};
use super::looks::Look;
use super::parts::Parts;
use super::ring::Tap;
use super::whole::{self, Heard, Map};

/// The rate a file is heard through at, whatever rate it is played at. Its
/// beats, bars and parts, as found in the whole of it, are timed by counting
/// hops, each as `PACE` long, and at this rate a hop is just that: 240
/// samples. (At 44.1 kHz it is half a sample longer: four minutes into a
/// song they would be told half a second early.)
pub const RATE: u32 = 48_000;
/// How often the surveyor looks at what its analyzer has heard: every
/// hundredth of a second, in frames.
const STEP: u64 = RATE as u64 / 100;
/// How firmly the grid must hold the music, and for how many beats
/// running at one tempo (each as long as the middle one of them, to
/// within `STEADY`), before its beats are written down, and the song's
/// beginning with them.
const HELD: f32 = 0.3;
const RUN: usize = 16;
const STEADY: f64 = 0.06;
/// How many beats either side of a moment of a song heard through the
/// grid's having had hold of it says that the count is held there too.
const THROUGH: usize = 32;
/// How many beats later the song's beginning is written again, for good,
/// the grid having had hold of the music that much longer.
const AGAIN: i64 = 48;
/// For how long into a song what the grid is told is kept, for counting
/// its beginning back, in seconds: a song with no steady beat by then
/// has its beats from where one begins.
const KEEP: f64 = 120.0;
/// A grid told music backwards counts each beat this long after (in the
/// music's own time) a grid told it forwards does, in seconds: measured,
/// and the same to within a few milliseconds from song to song.
const BACK: f64 = 0.088;
/// How near a beat counted backwards must be to one counted forwards to
/// be the same beat, in beats; how many running must be, for the two
/// counts to be joined there; and how many beats the grid told the music
/// backwards is given to get hold of it before any of its are looked at.
const SAME: f64 = 0.1;
const JOIN: usize = 8;
const COLD: usize = 8;
/// How much longer or shorter than the beats after it a beat counted
/// backwards may be, as a share of them, and still be the music's.
const SLIP: f64 = 0.12;
/// How many beats before and after a beat say where its bar begins.
const AROUND: (usize, usize) = (24, 48);
/// How many beats before it is told a change of part happened (see
/// form.rs: the bar that was weighed, and the beat after it).
const TOLD_AFTER: usize = 5;
/// How far into a song its beats are first found in all of it heard so
/// far, in seconds; they are found anew each time it has been heard
/// twice as far, and at its end.
const MAP_FROM: f64 = 20.0;

/// What is known of a moment of a song that was heard through before.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Known {
    /// Its time: the beat, the tempo, the bar.
    pub time: grid::Known,
    /// Which part of the song it is in, how many changes of part there
    /// were before it, and how long ago the last one was, in seconds
    /// (capped at [`AGE_CAP`], as all these are).
    pub part: usize,
    pub changes: f32,
    pub age: f32,
    /// How long the part has been playing, in seconds, however long.
    pub part_for: f32,
    /// How long until the next change of part, in seconds (`AGE_CAP` if
    /// there is none, or none known yet).
    pub next_in: f32,
    /// Which kind of part it is (one of `form::KIND`), and how sure that
    /// is, 0..1: where the song's parts were told from all of it.
    pub kind: Option<(usize, f32)>,
    /// How many times the beat had come back, how long ago the last time
    /// was, and how long until the next.
    pub drops: f32,
    pub drop_age: f32,
    pub drop_in: f32,
}

/// A song as the surveyor heard it.
#[derive(Default)]
pub struct Song {
    /// Which file it is of (the player's id for it; 0 for none).
    pub id: u64,
    /// How far into the file it has been heard, in seconds, and whether
    /// to its end.
    pub heard: f64,
    pub done: bool,
    /// As the grid counted them while the song was heard: when each beat
    /// falls, in seconds into the file; how firmly the grid held it; and
    /// its bar as the grid had it then: beats to the bar, and which beat
    /// (counted from the first here) begins one.
    beats: Vec<f64>,
    held: Vec<f32>,
    bars: Vec<(u8, u8)>,
    /// Where the song goes over to another part (when, and which); and
    /// where the beat comes back.
    parts: Vec<(f64, usize)>,
    drops: Vec<f64>,
    /// Once they are told from the whole song (parts.rs): where each
    /// stretch between its changes of part begins, which kind of part it
    /// is, and how sure that is.
    kinds: Vec<(f64, usize, f32)>,
    /// How many times the parts were told again from the whole song.
    grouped: u32,
    /// How many times the beats were written anew from the first.
    revised: u32,
    /// The song's beats and bars as they were found in all of it that
    /// had been heard (whole.rs), which are the song's as far as they
    /// reach; and how many times they have been found.
    whole: Map,
    mapped: u32,
}

/// The music's time `seconds` into a song whose beats fall at `beats`,
/// each held as firmly as `held` has it, where `bar` says the bar of the
/// beat at a place among them (the beats to it, and which beat begins
/// one): `None` where the song has no beat.
fn time(beats: &[f64], held: &[f32], seconds: f64, bar: impl Fn(usize) -> (usize, usize)) -> Option<grid::Known> {
    let n = beats.len();
    if n < 4 {
        return None;
    }
    // (Before the first beat written down, the song has none.)
    if seconds < 2.0 * beats[0] - beats[1] {
        return None;
    }
    let i = beats.partition_point(|b| *b <= seconds).saturating_sub(1).min(n - 2);
    // The tempo about here: over the two beats either side.
    let (from, to) = (i.saturating_sub(2), (i + 3).min(n - 1));
    let period = (beats[to] - beats[from]) / (to - from) as f64;
    let count = i as f64 + (seconds - beats[i]) / (beats[i + 1] - beats[i]);
    // (Past the last beat written down: only while the surveyor may
    // yet come to it, or the song is ending.)
    if seconds > beats[n - 1] + 2.0 * period || !(0.2..=2.0).contains(&period) {
        return None;
    }
    let (meter, first) = bar(i);
    // (Heard through, the count is held wherever the grid had hold of it
    // within some bars of here: where the beat only grew less plain for a
    // while, it went on.)
    let about = &held[i.saturating_sub(THROUGH)..(i + THROUGH + 1).min(held.len())];
    let hold = if about.iter().any(|&h| h >= HELD) { 1.0 } else { held[i] };
    Some(grid::Known {
        beats: count,
        period: period as f32,
        lock: held[i],
        hold,
        meter,
        first,
    })
}

impl Song {
    pub fn new(id: u64) -> Self {
        Self { id, ..Self::default() }
    }

    /// Take what `other` (the same song, heard further) has more of.
    pub fn take(&mut self, other: &Song) {
        self.heard = other.heard;
        self.done = other.done;
        if self.revised != other.revised {
            self.revised = other.revised;
            self.beats.clear();
            self.held.clear();
            self.bars.clear();
        }
        self.beats.extend_from_slice(&other.beats[self.beats.len()..]);
        self.held.extend_from_slice(&other.held[self.held.len()..]);
        self.bars.extend_from_slice(&other.bars[self.bars.len()..]);
        if self.grouped != other.grouped {
            self.grouped = other.grouped;
            self.parts.clear();
            self.kinds.clear();
        }
        self.parts.extend_from_slice(&other.parts[self.parts.len()..]);
        self.kinds.extend_from_slice(&other.kinds[self.kinds.len()..]);
        self.drops.extend_from_slice(&other.drops[self.drops.len()..]);
        if self.mapped != other.mapped {
            self.mapped = other.mapped;
            self.whole = other.whole.clone();
        }
    }

    /// Which kind of part the moment `seconds` into the file is in (one of
    /// `form::KIND`), and how sure that is: where the song's parts were
    /// told from all of it.
    pub fn kind_at(&self, seconds: f64) -> Option<(usize, f32)> {
        let at = self.kinds.partition_point(|k| k.0 <= seconds);
        at.checked_sub(1).map(|k| (self.kinds[k].1, self.kinds[k].2))
    }

    /// What is known of the moment `seconds` into the file: `None` where
    /// the song has no beat, or has not been heard that far.
    pub fn at(&self, seconds: f64) -> Option<Known> {
        // The song's time as it was found in the whole of it; and past
        // where that reaches, as the grid counted it, with the bar as
        // most of the beats around have it.
        let whole = &self.whole;
        let found = time(&whole.beats, &whole.held, seconds, |i| {
            (whole.bars[i].0 as usize, whole.bars[i].1 as usize)
        });
        let counted = || {
            time(&self.beats, &self.held, seconds, |i| {
                let mut votes = [0u32; 8];
                let (from, to) = (i.saturating_sub(AROUND.0), (i + AROUND.1).min(self.beats.len() - 1));
                for &(meter, first) in &self.bars[from..=to] {
                    votes[(meter as usize - 3) * 4 + first as usize] += 1;
                }
                let most = (0..8).max_by_key(|&v| votes[v]).unwrap_or(4);
                (3 + most / 4, most % 4)
            })
        };
        let time = found.or_else(counted)?;
        let until = |t: f64| ((t - seconds) as f32).min(AGE_CAP);
        let since = |t: f64| ((seconds - t) as f32).min(AGE_CAP);
        let part = self.parts.partition_point(|p| p.0 <= seconds);
        let drop = self.drops.partition_point(|d| *d <= seconds);
        Some(Known {
            time,
            part: part.checked_sub(1).map_or(0, |p| self.parts[p].1),
            changes: part as f32,
            age: part.checked_sub(1).map_or(AGE_CAP, |p| since(self.parts[p].0)),
            part_for: (seconds - part.checked_sub(1).map_or(0.0, |p| self.parts[p].0)) as f32,
            next_in: self.parts.get(part).map_or(AGE_CAP, |p| until(p.0)),
            kind: self.kind_at(seconds),
            drops: drop as f32,
            drop_age: drop.checked_sub(1).map_or(AGE_CAP, |d| since(self.drops[d])),
            drop_in: self.drops.get(drop).map_or(AGE_CAP, |d| until(*d)),
        })
    }
}

#[cfg(test)]
impl Song {
    /// A song of which only what was found in the whole of it is known.
    pub fn of(map: Map) -> Self {
        Self {
            whole: map,
            mapped: 1,
            ..Self::default()
        }
    }

    /// This song with nothing found in the whole of it: as the grid
    /// counted it.
    pub fn counted(mut self) -> Self {
        self.whole = Map::default();
        self
    }
}

/// Writes a song down from what a grid and a form make of it as it is
/// heard.
pub struct Scribe {
    /// When the grid was last looked at, and its count then.
    last: (f64, f64),
    /// While the song's beginning may yet be written (again): what the
    /// grid was told at every hop since the song began.
    hops: Option<Vec<Hop>>,
    /// The beats the grid counted, when and which: all of them while the
    /// hops are kept, and after that the last `RUN` and one.
    counted: Vec<(f64, i64)>,
    /// The grid's count of the song's first beat, once its beats are
    /// written down; and the count at which the song's beginning is to
    /// be written again.
    first: Option<i64>,
    again: Option<i64>,
    /// The form's counts when last looked at.
    changes: f32,
    drops: f32,
    /// All of the song heard so far, as a song heard whole is kept; and
    /// how far into it its beats are next to be found in that, in
    /// seconds.
    whole: Heard,
    map_at: f64,
    /// What tells the song's parts from all of it (where there is a net
    /// to): every look of it.
    parts: Option<Parts>,
    /// The pulse net that hears the song whole: every look of it, for its
    /// word on the level the beat is counted at, the beats and the bars.
    pulse: Option<whole::Pulse>,
}

/// The beats of a song's beginning as a grid counts them that is told
/// `hops`, its beginning, from last to first: when each falls, in seconds
/// into the song, the earliest first.
fn back(hops: &[Hop]) -> Vec<f64> {
    let mut grid = Grid::new();
    let (mut last, mut beats) = (0.0f64, Vec::new());
    for (i, hop) in hops.iter().rev().enumerate() {
        grid.hear(hop, PACE as f32);
        let now = grid.heard();
        if now.floor() > last.floor() {
            let part = (now.floor() - last) / (now - last).max(1e-9);
            beats.push((hops.len() as f64 - (i as f64 + part)) * PACE - BACK);
        }
        last = now;
    }
    beats.reverse();
    beats
}

/// The analyzer that hears a file through.
pub struct Surveyor {
    analysis: Analysis,
    tap: Tap,
    /// Frames heard, and at which the next step is.
    fed: u64,
    next: u64,
    scribe: Scribe,
}

impl Surveyor {
    pub fn new() -> Self {
        let tap = Tap::new();
        tap.set_rate(RATE);
        let mut analysis = Analysis::made_for(For::Song);
        analysis.hops = Some(Vec::new());
        analysis.looks = Some(Vec::new());
        analysis.form = Form::ahead();
        Self {
            analysis,
            tap,
            fed: 0,
            next: STEP,
            scribe: Scribe::new(),
        }
    }

    /// Hear `frames` more of the file (interleaved stereo at `RATE`),
    /// writing what is found in them into `song`.
    pub fn hear(&mut self, frames: &[f32], song: &mut Song) {
        let mut rest = &frames[..frames.len() & !1];
        while !rest.is_empty() {
            let n = (((self.next - self.fed) * 2) as usize).min(rest.len());
            self.tap.push_interleaved(&rest[..n], 2);
            self.fed += (n / 2) as u64;
            rest = &rest[n..];
            if self.fed >= self.next {
                self.analysis.update(Some(&self.tap), STEP as f32 / RATE as f32);
                let seconds = self.fed as f64 / RATE as f64;
                if let Some(hops) = &mut self.analysis.hops {
                    hops.drain(..).for_each(|hop| self.scribe.keep(hop));
                }
                if let Some(looks) = &mut self.analysis.looks {
                    looks.drain(..).for_each(|look| self.scribe.keep_look(&look));
                }
                self.scribe
                    .look(seconds, &self.analysis.grid, &self.analysis.form, song);
                self.next += STEP;
            }
        }
        song.heard = self.fed as f64 / RATE as f64;
    }

    /// The file has been heard to its end: write what is found in the
    /// whole of it into `song`.
    pub fn finish(&mut self, song: &mut Song) {
        self.scribe.finish(song);
        song.done = true;
    }
}

impl Scribe {
    pub fn new() -> Self {
        Self {
            last: (0.0, 0.0),
            hops: Some(Vec::new()),
            counted: Vec::new(),
            first: None,
            again: None,
            changes: 0.0,
            drops: 0.0,
            whole: Heard::new(),
            map_at: MAP_FROM,
            parts: Parts::new(),
            pulse: whole::Pulse::new(),
        }
    }

    /// What the grid was told at the song's next hop.
    pub fn keep(&mut self, hop: Hop) {
        self.whole.hear(&hop, PACE as f32);
        if let Some(hops) = &mut self.hops {
            hops.push(hop);
        }
    }

    /// The song's next look (looks.rs).
    pub fn keep_look(&mut self, look: &Look) {
        if let Some(parts) = &mut self.parts {
            parts.hear(look);
        }
        if let Some(pulse) = &mut self.pulse {
            pulse.hear(look);
        }
    }

    /// The song has been heard to its end: find its beats in the whole
    /// of it, and tell its parts again from all of it.
    pub fn finish(&mut self, song: &mut Song) {
        self.whole.done();
        if let Some(pulse) = &mut self.pulse {
            pulse.finish();
        }
        self.map_at = f64::MAX;
        self.map(song);
        let stretches = self.parts.as_mut().map(Parts::finish).unwrap_or_default();
        if let Some((first, rest)) = stretches.split_first() {
            song.parts = rest.iter().map(|s| (s.from, s.part)).collect();
            song.kinds = [first]
                .into_iter()
                .chain(rest)
                .map(|s| (s.from, s.kind, s.sure))
                .collect();
            song.grouped += 1;
        }
    }

    /// Find the song's beats in all of it heard so far.
    fn map(&mut self, song: &mut Song) {
        let map = whole::map_with(self.whole.so_far(), self.pulse.as_ref().map(whole::Pulse::words));
        // (A song with nothing to lay beats by keeps what it has.)
        if map.beats.len() >= 4 {
            song.whole = map;
            song.mapped += 1;
        }
    }

    /// Write down what the grid and the form have found since they were
    /// last looked at, `seconds` into the song now.
    pub fn look(&mut self, seconds: f64, grid: &Grid, form: &Form, song: &mut Song) {
        let now = (seconds, grid.heard());
        let last = std::mem::replace(&mut self.last, now);
        // Each beat begun since: when the count passed a whole number.
        for count in last.1.floor() as i64 + 1..=now.1.floor() as i64 {
            let at = last.0 + (count as f64 - last.1) / (now.1 - last.1) * (now.0 - last.0);
            // (The grid may count a beat over again, having jumped.)
            if self.counted.last().is_some_and(|b| at <= b.0 || count <= b.1) {
                continue;
            }
            if self.hops.is_none() && self.counted.len() > RUN {
                self.counted.remove(0);
            }
            self.counted.push((at, count));
            if let Some(first) = self.first {
                song.beats.push(at);
                song.held.push(grid.lock);
                song.bars.push(bar(grid, first));
            }
            // Whether the song's beats are to be written down from its
            // beginning: the first time the grid has kept one tempo for
            // `RUN` beats, and once more a while later.
            let due = match self.first {
                None => true,
                Some(_) => self.hops.is_some() && self.again.is_some_and(|again| count >= again),
            };
            if due && grid.lock >= HELD && self.steady() {
                self.write(grid, song);
            }
        }
        if self.hops.is_some() && seconds > KEEP {
            self.hops = None;
        }
        // A change of part is told a bar and a beat after it happened; or,
        // where the form net told it, as long after as the form says.
        if form.changes > self.changes {
            self.changes = form.changes;
            let began = if form.told_late > 0.0 {
                Some((now.0 - (form.age + form.told_late) as f64).max(0.0))
            } else {
                song.beats.len().checked_sub(1 + TOLD_AFTER).map(|i| song.beats[i])
            };
            song.parts
                .push((began.unwrap_or((now.0 - form.age as f64).max(0.0)), form.part));
        }
        // And the beat coming back, with the kick it comes back on.
        if form.drops > self.drops {
            self.drops = form.drops;
            song.drops.push(now.0 - (form.drop_age + WAITS[0]) as f64);
        }
        // The song's beats as they are found in all of it heard so far.
        if seconds >= self.map_at {
            self.map_at *= 2.0;
            self.map(song);
        }
    }
}

impl Scribe {
    /// Whether the grid has kept one tempo for its last `RUN` beats.
    fn steady(&self) -> bool {
        let Some(from) = self.counted.len().checked_sub(RUN + 1) else {
            return false;
        };
        let mut took: Vec<f64> = self.counted[from..].windows(2).map(|w| w[1].0 - w[0].0).collect();
        took.sort_by(f64::total_cmp);
        took[RUN - 1] - took[0] <= 2.0 * STEADY * took[RUN / 2]
    }

    /// Write the song's beats down from its beginning to now, the grid
    /// having kept one tempo for its last `RUN` beats.
    fn write(&mut self, grid: &Grid, song: &mut Song) {
        let n = self.counted.len();
        let run = n - 1 - RUN;
        let period = (self.counted[n - 1].0 - self.counted[run].0) / RUN as f64;
        // The song's beginning as a grid counts it that is told it from
        // here backwards; and where that count and the grid's own are
        // joined: at the last beats running that both have, leaving out
        // those the second grid counted before it had hold itself.
        let back = self.hops.as_deref().map(back).unwrap_or_default();
        let same = |at: f64| {
            let i = back.partition_point(|b| *b < at);
            [i.checked_sub(1), Some(i)]
                .into_iter()
                .flatten()
                .filter_map(|i| back.get(i))
                .any(|b| (b - at).abs() < SAME * period)
        };
        let (mut join, mut running) = (None, 0);
        for i in (0..n.saturating_sub(COLD)).rev() {
            running = if same(self.counted[i].0) { running + 1 } else { 0 };
            if running == JOIN {
                join = Some(i);
                break;
            }
        }
        let again = self.first.is_some();
        let (early, from): (Vec<f64>, usize) = match join {
            // The beats counted backwards, from the join back for as
            // long as each comes as long before the next as those after
            // it did (where one does not, the second grid has lost the
            // beat, or gone over to another); and before those, down to
            // the song's first second, a few counted back at their tempo.
            Some(i) => {
                let (mut next, mut took) = (self.counted[i].0, self.counted[i + 1].0 - self.counted[i].0);
                let mut early = Vec::new();
                let before = next - 0.5 * period;
                for &at in back.iter().rev().filter(|at| **at < before) {
                    let gap = next - at;
                    if at < 0.0 || (gap / took - 1.0).abs() > SLIP {
                        break;
                    }
                    took += (gap - took) * 0.25;
                    early.push(at);
                    next = at;
                }
                for _ in 0..RUN {
                    next -= took;
                    if next < 0.0 {
                        break;
                    }
                    early.push(next);
                }
                early.reverse();
                (early, i)
            }
            // The two do not agree. A second writing leaves the first as
            // it is.
            None if again => {
                self.hops = None;
                self.again = None;
                self.counted.drain(..run);
                return;
            }
            // A first is of the grid's own steady beats, and (where the
            // song has only just begun) the few before them, counted back
            // at their tempo.
            None => {
                let at = self.counted[run].0;
                let before = if self.hops.is_some() {
                    ((at / period) as usize).min(RUN)
                } else {
                    0
                };
                ((1..=before).rev().map(|k| at - k as f64 * period).collect(), run)
            }
        };
        let first = self.counted[from].1 - early.len() as i64;
        song.revised += 1;
        song.beats.clear();
        song.held.clear();
        song.bars.clear();
        for at in early.into_iter().chain(self.counted[from..].iter().map(|b| b.0)) {
            song.beats.push(at);
            song.held.push(grid.lock);
            song.bars.push(bar(grid, first));
        }
        // Once more, a while on; and after that (or where nothing is
        // kept to write it from) never again.
        self.first = Some(first);
        self.again = (!again && self.hops.is_some()).then(|| self.counted[n - 1].1 + AGAIN);
        if self.again.is_none() {
            self.hops = None;
            self.counted.drain(..run);
        }
    }
}

/// A beat's bar as the grid has it now: the beats to the bar, and which
/// beat of the song's begins one, where the song's first beat is the
/// grid's count `first` (of the count it hears by, not the one shown).
fn bar(grid: &Grid, first: i64) -> (u8, u8) {
    let (own, meter) = grid.own_bars();
    (meter as u8, (own as i64 - first).rem_euclid(meter as i64) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{band, scores};

    /// A song of the band's, surveyed whole.
    fn surveyed(name: &str) -> (band::Track, Song) {
        let track = band::song(name);
        let mut surveyor = Surveyor::new();
        let mut song = Song::new(1);
        for piece in track.audio.chunks(4096) {
            surveyor.hear(piece, &mut song);
        }
        surveyor.finish(&mut song);
        (track, song)
    }

    /// How many times faster than it plays each of the band's songs is
    /// surveyed (`BUTTERCANDY_WHOLE_PULSE=0` times it without the net that
    /// hears a song whole).
    #[test]
    #[ignore = "times the survey; prints a table"]
    fn survey_speed() {
        let (mut all_took, mut all_seconds, mut slowest) = (0.0, 0.0, f64::MAX);
        for name in band::SONGS {
            let track = band::song(name);
            let start = std::time::Instant::now();
            let mut surveyor = Surveyor::new();
            let mut song = Song::new(1);
            for piece in track.audio.chunks(4096) {
                surveyor.hear(piece, &mut song);
            }
            surveyor.finish(&mut song);
            let took = start.elapsed().as_secs_f64();
            println!(
                "{name:10} {:6.1} s surveyed in {took:5.2} s: {:5.1} times as fast as it plays",
                track.truth.seconds,
                track.truth.seconds / took
            );
            scores::row(
                "survey_speed",
                &format!("band/{name}"),
                "times as fast",
                track.truth.seconds / took,
            );
            (all_took, all_seconds) = (all_took + took, all_seconds + track.truth.seconds);
            slowest = slowest.min(track.truth.seconds / took);
        }
        scores::row(
            "survey_speed",
            "band",
            "times as fast",
            all_seconds / all_took.max(1e-9),
        );
        scores::row("survey_speed", "band", "times as fast, the slowest song", slowest);
    }

    #[test]
    fn a_songs_beats_are_known_from_its_first_second() {
        let (track, song) = surveyed("house");
        let truth = &track.truth;
        // Half a second in, where a grid hearing it for the first time
        // has nothing yet: the beat, the tempo and the bar.
        for seconds in [0.5, 1.0, 2.5, 20.0, 40.0] {
            let known = song
                .at(seconds)
                .unwrap_or_else(|| panic!("nothing known at {seconds} s"));
            let time = known.time;
            assert!(
                (60.0 / time.period - 124.0).abs() < 1.5,
                "tempo {} at {seconds} s",
                60.0 / time.period
            );
            assert_eq!(time.meter, 4);
            // How far the count is from a whole number, where a beat falls.
            let beat = truth.beats.iter().copied().find(|b| *b >= seconds).unwrap();
            let on = song.at(beat).unwrap().time.beats;
            assert!((on - on.round()).abs() < 0.12, "the beat at {beat:.2} s is at {on:.2}");
            // And a bar's first beat is one.
            let first = truth.downbeats.iter().copied().find(|b| *b >= seconds).unwrap();
            let k = song.at(first + 0.01).unwrap().time;
            let of_bar = (k.beats.round() as i64 - k.first as i64).rem_euclid(k.meter as i64);
            assert_eq!(
                of_bar, 0,
                "the bar at {first:.2} s begins on beat {of_bar} of the grid's"
            );
        }
        // Past its end, nothing.
        assert_eq!(song.at(truth.seconds + 5.0), None);
    }

    /// The beats of a song in 12/8 are three eighths each: it is not counted
    /// at one and a half times its tempo. But three eighths of a riff are no
    /// beat where the drums go in fours: that song is not counted at two
    /// thirds of its own. Nor are three sixteenths, from one stab to the next,
    /// where the kick is on every beat: that one is not counted at four thirds.
    #[test]
    fn a_song_with_threes_in_it_is_counted_at_its_beat() {
        for (name, bpm) in [("ballad", 84.0), ("riff", 146.0), ("stabs", 128.0)] {
            let (track, song) = surveyed(name);
            for &beat in &track.truth.beats {
                let known = song
                    .at(beat)
                    .unwrap_or_else(|| panic!("{name}: nothing known at {beat:.2} s"));
                let (tempo, on) = (60.0 / known.time.period, known.time.beats);
                assert!((tempo - bpm).abs() < 1.5, "{name}: tempo {tempo:.1} at {beat:.2} s");
                assert!(
                    (on - on.round()).abs() < 0.12,
                    "{name}: the beat at {beat:.2} s is at {on:.2}"
                );
            }
        }
    }

    /// Where the whole of it is not known yet, a song's bars are the
    /// grid's as it counted them: its own, as the beats are, though the
    /// count shown runs apart from that one once the net has led it.
    #[test]
    fn a_songs_bars_as_the_grid_counted_them_are_its_own() {
        for name in ["house", "funk", "pop"] {
            let (track, song) = surveyed(name);
            let song = song.counted();
            let bars: Vec<f64> = track.truth.downbeats.iter().copied().filter(|&t| t >= 20.0).collect();
            let right = bars
                .iter()
                .filter(|&&t| {
                    song.at(t + 0.01).is_some_and(|k| {
                        let k = k.time;
                        let on = k.beats.round();
                        (k.beats - on).abs() < 0.2 && (on as i64 - k.first as i64).rem_euclid(k.meter as i64) == 0
                    })
                })
                .count();
            assert!(
                right * 10 >= bars.len() * 9,
                "{name}: {right} of {} bars begin on a first beat",
                bars.len()
            );
        }
    }

    /// How long a part has been playing is counted from where it began,
    /// the first from the song's beginning, wherever in the song one is.
    #[test]
    fn a_part_is_as_old_as_it_is_in_the_song() {
        let (track, song) = surveyed("pop");
        assert!(song.parts.len() > 2, "{} changes", song.parts.len());
        for t in (1..track.truth.seconds as usize).map(|t| t as f64) {
            let Some(known) = song.at(t) else { continue };
            let began = song.parts.iter().rfind(|p| p.0 <= t).map_or(0.0, |p| p.0);
            assert!((known.part_for as f64 - (t - began)).abs() < 1e-3, "at {t} s");
            if began > 0.0 {
                assert_eq!(known.age, known.part_for.min(AGE_CAP));
            }
        }
    }

    #[test]
    fn a_songs_beats_are_found_again_as_more_of_it_is_heard() {
        let track = band::song("house");
        let mut surveyor = Surveyor::new();
        let mut song = Song::new(1);
        // Half a minute in: found once, in the first twenty seconds, and
        // known from the first second, where the grid that heard them
        // had no hold yet.
        let frames = 30 * band::RATE as usize * 2;
        for piece in track.audio[..frames].chunks(4096) {
            surveyor.hear(piece, &mut song);
        }
        assert_eq!(song.mapped, 1);
        let early = song.at(1.0).expect("known a second in").time;
        assert!(
            (60.0 / early.period - 124.0).abs() < 1.5,
            "tempo {}",
            60.0 / early.period
        );
        // To its end: again at forty seconds, and for good at the end.
        for piece in track.audio[frames..].chunks(4096) {
            surveyor.hear(piece, &mut song);
        }
        surveyor.finish(&mut song);
        assert!(song.done);
        assert_eq!(song.mapped, 3);
        // What the render thread has of it is the same.
        let mut shown = Song::new(1);
        shown.take(&song);
        assert_eq!(shown.at(30.0), song.at(30.0));
        assert!(shown.at(30.0).is_some());
    }

    /// Where the beat only grows less plain for some bars, the count of a
    /// song heard through is held; and not where the grid never had it.
    #[test]
    fn the_count_is_held_through_a_songs_quieter_bars() {
        let beats: Vec<f64> = (0..200).map(|i| 0.5 * i as f64).collect();
        let held: Vec<f32> = (0..200)
            .map(|i| match i {
                60..100 => 0.1,
                0..160 => 0.8,
                _ => 0.05,
            })
            .collect();
        let at = |beat: f64| {
            let known = time(&beats, &held, 0.5 * beat, |_| (4, 0)).unwrap();
            (known.lock, known.hold)
        };
        assert_eq!(at(30.5), (0.8, 1.0));
        assert_eq!(at(80.5), (0.1, 1.0));
        assert_eq!(at(195.5), (0.05, 0.05));
    }

    #[test]
    fn a_drop_is_known_before_it_comes() {
        let (track, song) = surveyed("edm");
        for &drop in &track.truth.drops {
            let before = song.at(drop - 2.0).expect("known before the drop");
            assert!(
                (before.drop_in - 2.0).abs() < 0.1,
                "{} s before the drop at {drop:.1}",
                before.drop_in
            );
            let after = song.at(drop + 1.0).expect("known after the drop");
            assert!(
                (after.drop_age - 1.0).abs() < 0.1,
                "{} s after the drop at {drop:.1}",
                after.drop_age
            );
            assert_eq!(after.drops, before.drops + 1.0);
        }
        // And most changes of part, near when they happen: within a bar
        // (told from the whole song by a net taught on real ones), where
        // hearing them as they play tells them a bar or more late. (The net
        // tells one in the middle of each drop as well, where sixteen bars
        // go on as they were; and none besides.)
        let changes: Vec<f64> = track.truth.sections.iter().skip(1).map(|s| s.0).collect();
        let bar = 4.0 * 60.0 / 128.0;
        let told: Vec<f64> = song.parts.iter().map(|p| p.0).collect();
        let near = |a: f64, b: f64| (a - b).abs() < bar;
        let found = changes.iter().filter(|&&c| told.iter().any(|&t| near(t, c))).count();
        assert!(found >= 5, "{found} of {changes:?} are among {told:?}");
        for &t in &told {
            let marked = changes.iter().any(|&c| near(t, c));
            let halfway = track.truth.drops.iter().any(|&drop| near(t, drop + 8.0 * bar));
            assert!(marked || halfway, "{t:.1} s of {told:?} is none of {changes:?}");
        }
    }
}
