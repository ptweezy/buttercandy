//! The conductor of the Automata: it learns where in the bar each voice hits,
//! and says when its next hits are due, so that a machine can set a ball
//! going in time to land on one. It also tells the machine what was heard,
//! placed on the grid where it sounded, so the machine can match each hit
//! with whatever it sent to play it.
//!
//! Time is counted in beats of the grid (src/audio/grid.rs), whose count only
//! climbs, whatever the grid decides about bars. A voice's hits are learned
//! in sixteenths: each goes to the nearest, and keeps how far off it fell, so
//! that a triplet or a swung note is a sixteenth played late or early, and a
//! hit the analyser hears a little early one bar and a little late the next
//! is still the same hit.
//!
//! A sixteenth's chance of a hit is guessed from five patterns at once, each
//! repeating at its own length: every beat, every half bar, every bar, every
//! two bars and every four. Each counts how often the sixteenths at its
//! place in the repeat have been hit lately, forgetting slowly, so that a
//! hit the analyser missed does not unlearn a groove; and each is trusted as
//! far as it has lately foretold what came. So hats on every off-beat are
//! learned from every beat, and a kick that changes every fourth bar from
//! the four-bar pattern. A hit the analyser nearly heard counts for a
//! little, where no other drum was heard (whose sound it was hearing). A
//! voice that stops (a break, a drop) is told by its hits no longer coming
//! where they were foreseen, and nothing more is foreseen of it until they
//! come back.

use crate::audio::analysis::{AGE_CAP, Analysis, Onset};
use crate::audio::grid::SNARE_WAIT;

/// Slots to a beat: the grid a hit's place is told in (fine enough for
/// sixteenths and triplets alike).
pub const PER_BEAT: f64 = 12.0;
/// Steps to a beat: the sixteenths a pattern is learned in.
const STEPS: f64 = 4.0;
/// The repeats each voice is looked at in, as their lengths in steps: a
/// beat, half a bar, a bar, two bars and four.
const REPEATS: [usize; 5] = [4, 8, 16, 32, 64];
/// How many times round each remembers, about: a count forgets this much of
/// itself each time its place comes round. The shorter repeats remember
/// more rounds, so that each looks back over a few bars.
const ROUNDS: [f32; 5] = [16.0, 8.0, 5.0, 3.5, 2.5];
/// A place in a repeat not yet heard is guessed at the voice's rate of hits,
/// and so is a little of every guess: as many rounds' worth of it.
const PRIOR: f32 = 1.0;
/// How long a repeat's record of how well it has foretold lasts, in steps.
const TRUST: f32 = 32.0;
/// The steps a voice's rate of hits is measured over.
const RATE: f32 = 64.0;
/// A voice has stopped when, of late, hits have come where it was likely
/// enough to foresee them (at least `LIKELY`) this much less often than was
/// expected; lately being about this many steps.
const LIKELY: f32 = 0.3;
const STOPPED: f32 = 0.35;
const LATELY: f32 = 16.0;
/// How near the analyser must come to hearing a hit (as a share of what
/// makes it one) for the step to count as nearly hit; how far from where
/// the voice's hits fall it may be, in steps; and how much it counts.
const NEAR: f32 = 0.8;
const NEAR_WITHIN: f32 = 0.2;
const NEAR_COUNTS: f32 = 0.5;
/// The chance at which each voice's hit is foreseen: the kick's a little
/// higher, as a ball sent for a kick that does not come shows the most, and
/// the tune's, whose notes repeat less than a drum's hits.
pub const SURE: [f32; VOICES] = [0.4, 0.35, 0.35, 0.4];
/// How firmly the grid must hold the music for a hit to be foreseen, or
/// learned from at all.
const LOCK_TO_FORESEE: f32 = 0.45;
const LOCK_TO_LEARN: f32 = 0.25;
/// How long after a step has passed a hit can still be told and written
/// into it, in seconds.
const LATE: f64 = 0.15;
/// A hit heard goes in the step within reach whose chance of a hit, less
/// this for every step it is from the hit, is greatest: the nearest, unless
/// a neighbor is much likelier.
const PULL: f32 = 0.6;

/// The voices a pattern is kept for, in the order the shaders number them:
/// the kick, the snare, the hats and the tune's notes. (The bass line is a
/// swell, not a run of hits.)
pub const VOICES: usize = 4;
/// Of them, the drums.
const DRUMS: usize = 3;

/// A place in a repeat.
#[derive(Clone, Copy, Default)]
struct Place {
    /// The hits counted here, and the times it has come round, both
    /// forgetting as they go.
    hits: f32,
    rounds: f32,
    /// Where its hits have fallen, as a share of a step early (less than 0)
    /// or late, and how hard they were, 0..1.
    offset: f32,
    hit: f32,
}

/// One of a voice's repeats.
struct Repeat {
    places: Vec<Place>,
    /// What a count keeps of itself each round.
    keep: f32,
    /// How well it has foretold lately: the log of the chance it gave what
    /// came, summed, forgetting as it goes.
    told: f32,
}

impl Repeat {
    fn new(len: usize, rounds: f32) -> Self {
        Self {
            places: vec![Place::default(); len],
            keep: 1.0 - 1.0 / rounds,
            told: 0.0,
        }
    }

    fn at(&self, step: i64) -> usize {
        step.rem_euclid(self.places.len() as i64) as usize
    }

    fn chance(&self, step: i64, rate: f32) -> f32 {
        let p = &self.places[self.at(step)];
        (p.hits + PRIOR * rate) / (p.rounds + PRIOR)
    }
}

/// A hit the pattern expects.
#[derive(Clone, Copy, Debug)]
pub struct Due {
    /// The beat it is due on.
    pub beat: f64,
    /// How hard it is expected to be, 0..1.
    pub hit: f32,
    /// How sure the pattern is of it, from its voice's `SURE` to 1.
    pub chance: f32,
    /// Its slot, counted from the grid's first beat: which sixteenth (or
    /// triplet) of which beat it is, for a machine that answers each with a
    /// different part of itself.
    pub slot: i64,
}

/// One voice's pattern.
pub struct Pattern {
    repeats: [Repeat; 5],
    /// The chance at which a hit is foreseen.
    sure: f32,
    /// Hits a step, on average, lately: what a place not yet heard is
    /// guessed at.
    rate: f32,
    /// Where the voice's hits fall, on average, as a share of a step early
    /// or late.
    lean: f32,
    /// Of late, the chances of the hits likely enough to foresee, summed,
    /// and how many of them came.
    expected: f32,
    came: f32,
    /// Hits heard in steps not yet written: the step, where in it, and how
    /// hard.
    heard: Vec<(i64, f32, f32)>,
    /// For steps not yet written, how near the analyser came to hearing a
    /// hit in each; and the last step written that was hit.
    nearest: Vec<(i64, f32)>,
    last_hit: i64,
    /// The steps before this one are written.
    closed: i64,
    /// The steps before this one have been looked at for what is due.
    planned: i64,
}

impl Pattern {
    fn new(now: f64, sure: f32) -> Self {
        let step = (now * STEPS).floor() as i64;
        Self {
            sure,
            repeats: std::array::from_fn(|i| Repeat::new(REPEATS[i], ROUNDS[i])),
            rate: 0.0,
            lean: 0.0,
            expected: 0.0,
            came: 0.0,
            heard: Vec::new(),
            nearest: Vec::new(),
            last_hit: i64::MIN,
            closed: step,
            planned: step + 1,
        }
    }

    /// How much each repeat is trusted, as weights summing to 1.
    fn trust(&self) -> [f32; 5] {
        let best = self.repeats.iter().map(|r| r.told).fold(f32::MIN, f32::max);
        let mut w = self.repeats.each_ref().map(|r| (r.told - best).exp());
        let sum: f32 = w.iter().sum();
        for x in &mut w {
            *x /= sum;
        }
        w
    }

    /// How likely a hit is in `step`: the repeats' guesses, each as far as
    /// it is trusted.
    fn likely(&self, step: i64) -> f32 {
        let w = self.trust();
        self.repeats
            .iter()
            .zip(w)
            .map(|(r, w)| w * r.chance(step, self.rate))
            .sum()
    }

    /// How likely a hit is in slot `slot` (twelve to a beat): its
    /// sixteenth's chance, on the sixteenth.
    pub fn chance(&self, slot: i64) -> f32 {
        let per = (PER_BEAT / STEPS) as i64;
        if slot.rem_euclid(per) == 0 {
            self.likely(slot.div_euclid(per))
        } else {
            0.0
        }
    }

    /// Whether the voice is still playing: whether its hits have lately
    /// come where they were likely.
    fn playing(&self) -> bool {
        (self.came + 1.0) / (self.expected + 1.0) > STOPPED
    }

    /// Where in `step` its hit is expected, and how hard: by the repeats
    /// that have heard hits there, each as far as it is trusted.
    fn expect(&self, step: i64) -> (f32, f32) {
        let w = self.trust();
        let (mut offset, mut hit, mut sum) = (0.0, 0.0, 0.0);
        for (r, w) in self.repeats.iter().zip(w) {
            let p = &r.places[r.at(step)];
            let k = w * p.hits;
            offset += k * p.offset;
            hit += k * p.hit;
            sum += k;
        }
        if sum > 0.0 {
            (offset / sum, hit / sum)
        } else {
            (self.lean, 0.5)
        }
    }

    /// A hit heard at `beat`, as hard as `hit`; returns the step it went in.
    /// It goes in the nearest step, unless a neighbor that is likelier to be
    /// hit is nearly as near.
    fn hear(&mut self, beat: f64, hit: f32) -> Option<i64> {
        let at = beat * STEPS;
        let near = at.round() as i64;
        let score = |s: i64| self.likely(s) - PULL * (at - s as f64).abs() as f32;
        let step = [near - 1, near, near + 1]
            .into_iter()
            .filter(|&s| (at - s as f64).abs() <= 0.75 && s >= self.closed)
            .max_by(|&a, &b| score(a).total_cmp(&score(b)))?;
        let offset = ((at - step as f64) as f32).clamp(-0.75, 0.75);
        self.lean += (offset - self.lean) * 0.1;
        // Of two hits in one step, the harder counts.
        match self.heard.iter_mut().find(|h| h.0 == step) {
            Some(h) if h.2 >= hit => {}
            Some(h) => *h = (step, offset, hit),
            None => self.heard.push((step, offset, hit)),
        }
        Some(step)
    }

    /// How near the analyser came to hearing a hit at `beat`. Only what is
    /// near where the voice's hits fall counts.
    fn feel(&mut self, beat: f64, near: f32) {
        let at = beat * STEPS - self.lean as f64;
        let step = at.round() as i64;
        if step < self.closed || near <= 0.0 || (at - step as f64).abs() > NEAR_WITHIN as f64 {
            return;
        }
        match self.nearest.iter_mut().find(|n| n.0 == step) {
            Some(n) => n.1 = n.1.max(near),
            None => self.nearest.push((step, near)),
        }
    }

    /// Step `step` has passed: it was hit (at `offset` in it, as hard as
    /// `hit`), or not, or nearly (`y` between 0 and 1).
    fn learn(&mut self, step: i64, heard: Option<(f32, f32)>, y: f32) {
        let chance = self.likely(step);
        if chance >= LIKELY {
            self.expected += chance;
            self.came += y;
        }
        let lately = 1.0 - 1.0 / LATELY;
        self.expected *= lately;
        self.came *= lately;
        let trust = 1.0 - 1.0 / TRUST;
        for r in &mut self.repeats {
            let q = r.chance(step, self.rate).clamp(0.02, 0.98);
            r.told = r.told * trust + y * q.ln() + (1.0 - y) * (1.0 - q).ln();
            let i = r.at(step);
            let keep = r.keep;
            let p = &mut r.places[i];
            if let Some((offset, hit)) = heard {
                // Where a place's hits fall moves slowly once it has some; a
                // new one takes its first hit's place.
                let k = if p.hits < 0.5 { 0.0 } else { 0.65 };
                p.offset = p.offset * k + offset * (1.0 - k);
                p.hit = p.hit * k + hit * (1.0 - k);
            }
            p.hits = p.hits * keep + y;
            p.rounds = p.rounds * keep + 1.0;
        }
        self.rate += (y - self.rate) / RATE;
    }

    /// Write every step that has passed long enough ago that nothing more
    /// can be heard in it (learning from it only if `learn`). `drummed`
    /// says whether a drum whose sound reaches this voice's band was heard
    /// in a step.
    fn close(&mut self, now: f64, late: f64, learn: bool, drummed: &dyn Fn(i64) -> bool) {
        while (self.closed as f64 + 0.75) / STEPS + late <= now {
            let step = self.closed;
            let heard = self
                .heard
                .iter()
                .position(|h| h.0 == step)
                .map(|i| self.heard.swap_remove(i))
                .map(|h| (h.1, h.2));
            let near = self
                .nearest
                .iter()
                .position(|n| n.0 == step)
                .map_or(0.0, |i| self.nearest.swap_remove(i).1);
            // A step the analyser nearly heard a hit in counts for a little,
            // unless a hit was heard beside it or another drum in it, which
            // it was hearing.
            let beside = self.last_hit == step - 1 || self.heard.iter().any(|h| h.0 == step + 1);
            let y = if heard.is_some() {
                1.0
            } else if near >= NEAR && !beside && !drummed(step) {
                NEAR_COUNTS
            } else {
                0.0
            };
            if heard.is_some() {
                self.last_hit = step;
            }
            if learn {
                self.learn(step, heard, y);
            }
            self.closed += 1;
        }
        self.heard.retain(|h| h.0 >= self.closed);
        self.nearest.retain(|n| n.0 >= self.closed);
    }

    /// The hits due in steps up to `until` beats that have not been looked
    /// at yet, if the grid holds the music firmly enough to say.
    fn plan(&mut self, now: f64, until: f64, lock: f32, out: &mut Vec<Due>) {
        // Nothing is foreseen in the past.
        self.planned = self.planned.max((now * STEPS).ceil() as i64);
        while (self.planned as f64 + 0.5) / STEPS <= until {
            let step = self.planned;
            self.planned += 1;
            if lock < LOCK_TO_FORESEE || !self.playing() {
                continue;
            }
            let chance = self.likely(step);
            if chance < self.sure {
                continue;
            }
            let (offset, hit) = self.expect(step);
            out.push(Due {
                beat: (step as f64 + offset as f64) / STEPS,
                hit,
                chance,
                slot: step * (PER_BEAT / STEPS) as i64,
            });
        }
    }
}

/// What the conductor goes by each frame: the grid (its beats, the beat's
/// length in seconds, the tempo and how firmly it holds the music) and each
/// voice's hits.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hearing {
    pub beats: f64,
    pub period: f32,
    pub tempo: f32,
    pub lock: f32,
    pub voices: [Hits; VOICES],
}

/// A voice's hits so far, as the analyser keeps them: how many, the ages
/// and strengths of the last four (newest first), and how near this frame
/// came to another.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hits {
    pub count: f32,
    pub ages: [f32; 4],
    pub hits: [f32; 4],
    pub near: f32,
}

impl Hearing {
    pub fn of(a: &Analysis) -> Self {
        let hits = |o: &Onset| Hits {
            count: o.count,
            ages: o.ages,
            hits: o.hits,
            near: o.nearness(),
        };
        Self {
            beats: a.grid.beats(),
            period: a.grid.period(),
            tempo: a.grid.tempo,
            lock: a.grid.lock,
            voices: [
                hits(&a.onsets[0]),
                hits(&a.onsets[1]),
                hits(&a.onsets[2]),
                hits(&a.note),
            ],
        }
    }
}

/// A hit heard this frame, placed where it sounded.
#[derive(Clone, Copy, Debug)]
pub struct Heard {
    /// Which voice: 0 the kick, 1 the snare, 2 the hats, 3 the tune.
    pub voice: usize,
    /// The beat it sounded on.
    pub beat: f64,
    /// Seconds since it sounded.
    pub age: f32,
    /// How hard it was, 0..1.
    pub hit: f32,
}

pub struct Conductor {
    pub patterns: [Pattern; VOICES],
    /// Hits so far of each voice, when last seen.
    counts: [f32; VOICES],
    /// The steps each drum was lately heard in, for telling a near hit of
    /// one drum from the sound of another.
    drummed: Vec<(usize, i64)>,
    /// The grid's count of beats when last seen, and its tempo, slowly.
    beats: f64,
    tempo: f32,
    started: bool,
}

impl Default for Conductor {
    fn default() -> Self {
        Self::new()
    }
}

impl Conductor {
    pub fn new() -> Self {
        Self {
            patterns: std::array::from_fn(|v| Pattern::new(0.0, SURE[v])),
            counts: [0.0; VOICES],
            drummed: Vec::new(),
            beats: 0.0,
            tempo: 0.0,
            started: false,
        }
    }

    /// The grid's beats: the clock everything is timed by.
    pub fn now(&self) -> f64 {
        self.beats
    }

    /// Catch up with the music: put this frame's hits where they sounded
    /// (returned in `heard`), and write the steps that have passed.
    pub fn update(&mut self, h: &Hearing, heard: &mut Vec<Heard>) {
        heard.clear();
        let now = h.beats;
        let period = h.period.max(0.1) as f64;
        let voices = &h.voices;
        // A grid that has started again, or music at another tempo: the old
        // patterns mean nothing now.
        let tempo = h.tempo.max(1.0);
        let new_tempo = self.tempo > 0.0 && h.lock > LOCK_TO_LEARN && (tempo / self.tempo - 1.0).abs() > 0.08;
        if !self.started || now < self.beats - 1e-6 || new_tempo {
            self.patterns = std::array::from_fn(|v| Pattern::new(now, SURE[v]));
            self.counts = voices.map(|v| v.count);
            self.drummed.clear();
            self.tempo = tempo;
            self.started = true;
        }
        self.beats = now;
        if h.lock > LOCK_TO_LEARN {
            self.tempo += (tempo - self.tempo) * 0.02;
        }

        for (v, onset) in voices.iter().enumerate() {
            let new = (onset.count - self.counts[v]).clamp(0.0, 4.0) as usize;
            self.counts[v] = onset.count;
            // A snare, a hat or a note is told a moment after it sounds.
            let wait = if v == 0 { 0.0 } else { SNARE_WAIT };
            for k in (0..new).rev() {
                if onset.ages[k] >= AGE_CAP {
                    continue;
                }
                let age = onset.ages[k] + wait;
                let beat = now - age as f64 / period;
                heard.push(Heard {
                    voice: v,
                    beat,
                    age,
                    hit: onset.hits[k],
                });
                if h.lock > LOCK_TO_LEARN
                    && let Some(step) = self.patterns[v].hear(beat, onset.hits[k])
                    && v < DRUMS
                {
                    self.drummed.push((v, step));
                }
            }
        }
        for (p, v) in self.patterns.iter_mut().zip(voices) {
            p.feel(now, v.near);
        }
        let late = LATE / period;
        let learn = h.lock > LOCK_TO_LEARN;
        let drummed = &self.drummed;
        for (v, p) in self.patterns.iter_mut().enumerate() {
            let by_another = |step: i64| drummed.iter().any(|&(w, s)| w != v && s == step);
            p.close(now, late, learn, &by_another);
        }
        let oldest = self.patterns.iter().map(|p| p.closed).min().unwrap_or(0);
        self.drummed.retain(|d| d.1 >= oldest - 1);
    }

    /// What `voice` is due to play from now up to `ahead` beats from now
    /// that has not been asked for before.
    pub fn due(&mut self, h: &Hearing, voice: usize, ahead: f64, out: &mut Vec<Due>) {
        let now = self.beats;
        self.patterns[voice].plan(now, now + ahead, h.lock, out);
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::audio::analysis::tests::demo;

    /// Plays the demo track (or one voice of it) and, from `from` seconds on,
    /// counts for `voice` the hits that were foreseen `ahead` beats before
    /// they came, the hits that were not, and the hits foreseen that never
    /// came. A hit is foreseen if one was due within `slack` seconds of it.
    fn foresight(solo: Option<usize>, voice: usize, ahead: f64, from: f32, to: f32) -> (usize, usize, usize) {
        const SLACK: f64 = 0.07;
        let mut c = Conductor::new();
        let mut heard = Vec::new();
        let mut due = Vec::new();
        // Every hit heard and every one foreseen, in beats, with the period
        // then.
        let mut hits: Vec<(f64, f64)> = Vec::new();
        let mut foreseen: Vec<(f64, f64)> = Vec::new();
        let fps = 60.0;
        demo(solo, to, fps, |frame, a| {
            let h = Hearing::of(a);
            c.update(&h, &mut heard);
            due.clear();
            c.due(&h, voice, ahead, &mut due);
            let t = frame as f32 / fps;
            if t < from {
                return;
            }
            let period = a.grid.period() as f64;
            hits.extend(heard.iter().filter(|h| h.voice == voice).map(|h| (h.beat, period)));
            foreseen.extend(due.iter().map(|d| (d.beat, period)));
        });
        // Only what was foreseen early enough to have been heard by the end,
        // and only hits that came after the first foreseeing could reach them.
        let last_heard = hits.last().map_or(0.0, |h| h.0);
        foreseen.retain(|f| f.0 <= last_heard);
        let first_due = foreseen.first().map_or(f64::MAX, |f| f.0);
        hits.retain(|h| h.0 >= first_due - 0.5);
        let near = |a: &(f64, f64), b: &(f64, f64)| ((a.0 - b.0) * a.1).abs() <= SLACK;
        let caught = hits.iter().filter(|h| foreseen.iter().any(|f| near(h, f))).count();
        let empty = foreseen.iter().filter(|f| !hits.iter().any(|h| near(h, f))).count();
        (caught, hits.len() - caught, empty)
    }

    /// In the stretch of the demo where the kicks play four to the bar, the
    /// conductor foresees nearly every kick two beats ahead, and nearly
    /// everything it foresees comes.
    #[test]
    fn the_demo_kicks_are_foreseen() {
        let (caught, missed, empty) = foresight(None, 0, 2.0, 12.0, 54.0);
        println!("kicks: {caught} foreseen, {missed} not, {empty} foreseen that never came");
        assert!(caught >= 60, "only {caught} kicks foreseen");
        assert!(
            missed * 10 <= caught,
            "{missed} kicks not foreseen against {caught} that were"
        );
        assert!(
            empty * 10 <= caught,
            "{empty} kicks foreseen that never came, against {caught}"
        );
    }

    /// The claps come on the second and fourth beats; foreseen a beat ahead.
    #[test]
    fn the_demo_claps_are_foreseen() {
        let (caught, missed, empty) = foresight(None, 1, 1.0, 30.0, 54.0);
        println!("claps: {caught} foreseen, {missed} not, {empty} foreseen that never came");
        assert!(caught >= 20, "only {caught} claps foreseen");
        assert!(missed * 5 <= caught, "{missed} claps not foreseen against {caught}");
        assert!(
            empty * 5 <= caught,
            "{empty} claps foreseen that never came, against {caught}"
        );
    }

    /// Plays the demo (or its kick alone) with `unheard` in ten of its kicks
    /// kept from the conductor (at random), the analyser coming as near as `near` to
    /// hearing each of those, and the rest heard up to 15 ms early or late,
    /// as an analyser hears a busy mix. Returns, from twelve seconds in, the
    /// kicks foreseen two beats ahead (all of them, heard or not), the
    /// kicks, and the kicks foreseen that never came.
    fn patchy_kicks(solo: Option<usize>, unheard: u64, near: f32) -> (usize, usize, usize) {
        const SLACK: f64 = 0.07;
        let mut truth = Conductor::new();
        let mut c = Conductor::new();
        let (mut heard, mut patchy_heard, mut due) = (Vec::new(), Vec::new(), Vec::new());
        let (mut kicks, mut foreseen) = (Vec::new(), Vec::new());
        // The kicks so far, and of them those heard; a count for the dice.
        let (mut seen, mut kept, mut n) = (0.0f32, 0.0f32, 0u64);
        let fps = 60.0;
        demo(solo, 54.0, fps, |frame, a| {
            let h = Hearing::of(a);
            truth.update(&h, &mut heard);
            let v = &h.voices[0];
            let new = (v.count - seen).clamp(0.0, 4.0) as usize;
            seen = v.count;
            let mut ages = [AGE_CAP; 4];
            let mut hits = [0.0; 4];
            let mut nearly = 0.0f32;
            for k in (0..new).rev() {
                n += 1;
                // (splitmix64: a hit's fate owes nothing to its place.)
                let mut r = n.wrapping_add(0x9e37_79b9_7f4a_7c15);
                r = (r ^ (r >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                r = (r ^ (r >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                r ^= r >> 31;
                if r % 10 < unheard {
                    nearly = near;
                    continue;
                }
                let jitter = ((r / 10) % 31) as f32 * 0.001 - 0.015;
                ages.copy_within(0..3, 1);
                hits.copy_within(0..3, 1);
                ages[0] = (v.ages[k] + jitter).max(0.0);
                hits[0] = v.hits[k];
                kept += 1.0;
            }
            let mut p = h;
            p.voices[0] = Hits {
                count: kept,
                ages,
                hits,
                near: nearly,
            };
            c.update(&p, &mut patchy_heard);
            due.clear();
            c.due(&p, 0, 2.0, &mut due);
            if (frame as f32) < 12.0 * fps {
                return;
            }
            let period = a.grid.period() as f64;
            kicks.extend(heard.iter().filter(|h| h.voice == 0).map(|h| (h.beat, period)));
            foreseen.extend(due.iter().map(|d| (d.beat, period)));
        });
        let last = kicks.last().map_or(0.0, |k| k.0);
        foreseen.retain(|f| f.0 <= last);
        let near = |a: &(f64, f64), b: &(f64, f64)| ((a.0 - b.0) * a.1).abs() <= SLACK;
        let caught = kicks.iter().filter(|k| foreseen.iter().any(|f| near(k, f))).count();
        let empty = foreseen.iter().filter(|f| !kicks.iter().any(|k| near(k, f))).count();
        (caught, kicks.len(), empty)
    }

    /// In the stretch where the demo's kicks play four to the bar, with
    /// three in ten of them unheard, they are still foreseen (the unheard
    /// ones too), and little is foreseen that does not come: a groove is not
    /// unlearned for a hit the analyser misses.
    #[test]
    fn kicks_the_analyser_misses_are_still_foreseen() {
        let (caught, kicks, empty) = patchy_kicks(None, 3, 0.0);
        println!("{caught} of {kicks} kicks foreseen, {empty} foreseen that never came");
        assert!(caught * 10 >= kicks * 7, "only {caught} of {kicks} kicks foreseen");
        assert!(
            empty * 10 <= caught,
            "{empty} foreseen that never came, against {caught}"
        );
    }

    /// And with half of them unheard, but each nearly heard (as a busy mix
    /// hides a kick from the analyser), nearly all are foreseen. (The kick
    /// alone: where another drum is heard, what the analyser nearly heard is
    /// taken for that drum's sound.)
    #[test]
    fn kicks_the_analyser_nearly_hears_are_foreseen() {
        let (caught, kicks, empty) = patchy_kicks(Some(0), 5, 0.9);
        println!("{caught} of {kicks} kicks foreseen, {empty} foreseen that never came");
        assert!(caught * 10 >= kicks * 9, "only {caught} of {kicks} kicks foreseen");
        assert!(
            empty * 10 <= caught,
            "{empty} foreseen that never came, against {caught}"
        );
    }

    /// With the kick alone there is nothing for the snare to foresee.
    #[test]
    fn a_voice_that_is_silent_is_not_foreseen() {
        let (caught, _, empty) = foresight(Some(0), 1, 1.0, 12.0, 54.0);
        assert_eq!(caught + empty, 0, "the snare was foreseen with only the kick playing");
    }

    /// Prints how well each voice is foreseen over the demo track, at a few
    /// distances ahead: run it when tuning the pattern.
    ///   cargo test --locked foresight_on_the_demo -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement, not a check"]
    fn foresight_on_the_demo() {
        for (voice, name) in ["kick", "snare", "hats", "tune"].iter().enumerate() {
            for ahead in [0.5, 1.0, 2.0] {
                let (caught, missed, empty) = foresight(None, voice, ahead, 12.0, 101.0);
                println!("{name:5} {ahead} beats ahead: {caught} foreseen, {missed} not, {empty} that never came");
            }
        }
    }

    /// A frame of recorded music, as the machine's recorder wrote it
    /// (`BUTTERCANDY_HITS`, in orchestrion.rs): what the conductor hears,
    /// and the rest of what the machine is told.
    pub struct Recorded {
        pub dt: f32,
        pub hearing: Hearing,
        pub pitch: f32,
        pub melody: f32,
        pub idle: f32,
        pub sure: f32,
        pub first: usize,
    }

    pub fn recorded(path: &std::path::Path) -> Vec<Recorded> {
        let text = std::fs::read_to_string(path).unwrap();
        text.lines()
            .filter_map(|line| {
                let f: Vec<f64> = line.split_whitespace().map(|x| x.parse().unwrap_or(0.0)).collect();
                if f.len() < 50 {
                    return None;
                }
                let mut voices = [Hits::default(); VOICES];
                for (v, h) in voices.iter_mut().enumerate() {
                    let o = 10 + v * 10;
                    h.count = f[o] as f32;
                    for k in 0..4 {
                        h.ages[k] = f[o + 1 + k] as f32;
                        h.hits[k] = f[o + 5 + k] as f32;
                    }
                    h.near = f[o + 9] as f32;
                }
                Some(Recorded {
                    dt: f[0] as f32,
                    hearing: Hearing {
                        beats: f[1],
                        period: f[2] as f32,
                        tempo: f[3] as f32,
                        lock: f[4] as f32,
                        voices,
                    },
                    pitch: f[5] as f32,
                    melody: f[6] as f32,
                    idle: f[7] as f32,
                    sure: f[8] as f32,
                    first: f[9] as usize,
                })
            })
            .collect()
    }

    /// How far ahead the machine asks for each drum, in beats (as
    /// `Machine::lead`); and how far it would ask for the tune's notes,
    /// were it to foresee them (it answers them once heard).
    pub fn lead(voice: usize, period: f64) -> f64 {
        let (best, steps): (f64, &[f64]) = match voice {
            0 => (0.95, &[1.0, 1.5, 2.0, 2.5, 3.0]),
            1 => (0.45, &[0.5, 0.75, 1.0, 1.5]),
            2 => (0.4, &[0.5, 0.75, 1.0]),
            _ => (1.0, &[0.5, 1.0, 1.5, 2.0, 2.5, 3.0]),
        };
        let lead = steps
            .iter()
            .copied()
            .min_by(|a, b| ((a * period - best).abs()).total_cmp(&(b * period - best).abs()))
            .unwrap_or(1.0);
        if voice == 3 { lead + 0.5 / period } else { lead }
    }

    #[derive(Default, Debug, Clone, Copy)]
    pub struct Score {
        /// Hits heard, and of them those a ball was due for.
        pub heard: usize,
        pub caught: usize,
        /// Balls due, and of them those a hit met; of the rest, those where
        /// the analyser came near a hit (`near` at least `NEAR`).
        pub due: usize,
        pub met: usize,
        pub close: usize,
        /// Seconds of music, and of them those the grid held firmly.
        pub seconds: f32,
        pub locked: f32,
    }

    impl std::ops::AddAssign for Score {
        fn add_assign(&mut self, o: Self) {
            self.heard += o.heard;
            self.caught += o.caught;
            self.due += o.due;
            self.met += o.met;
            self.close += o.close;
            self.seconds += o.seconds;
            self.locked += o.locked;
        }
    }

    impl std::fmt::Display for Score {
        fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            let pc = |a: usize, b: usize| 100.0 * a as f32 / b.max(1) as f32;
            write!(
                f,
                "heard {:5}  caught {:5} ({:5.1}%)  due {:5}  met {:5} ({:5.1}%)  near {:4} ({:5.1}%)",
                self.heard,
                self.caught,
                pc(self.caught, self.heard),
                self.due,
                self.met,
                pc(self.met, self.due),
                self.close,
                pc(self.met + self.close, self.due),
            )
        }
    }

    /// Replays recorded frames through a fresh conductor, asking for each
    /// voice as far ahead as the machine does, and scores what it foresaw
    /// against what was heard.
    pub fn score(frames: &[Recorded], near_at: f32) -> [Score; VOICES] {
        const SLACK: f64 = 0.07;
        let mut c = Conductor::new();
        let mut heard = Vec::new();
        let mut due = Vec::new();
        let mut hits: [Vec<(f64, f64)>; VOICES] = Default::default();
        let mut dues: [Vec<(f64, f64)>; VOICES] = Default::default();
        let mut nears: [Vec<(f64, f32)>; VOICES] = Default::default();
        let mut out = [Score::default(); VOICES];
        for f in frames {
            let h = &f.hearing;
            c.update(h, &mut heard);
            let period = h.period.max(0.1) as f64;
            for x in &heard {
                hits[x.voice].push((x.beat, period));
            }
            for (v, o) in out.iter_mut().enumerate() {
                due.clear();
                c.due(h, v, lead(v, period), &mut due);
                dues[v].extend(due.iter().map(|d| (d.beat, period)));
                nears[v].push((h.beats, h.voices[v].near));
                o.seconds += f.dt;
                if h.lock > 0.45 {
                    o.locked += f.dt;
                }
            }
        }
        let last = frames.last().map_or(0.0, |f| f.hearing.beats);
        for v in 0..VOICES {
            let hits = &mut hits[v];
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            let dues: Vec<_> = dues[v].iter().copied().filter(|d| d.0 <= last - 0.2).collect();
            let near_beats = |list: &[(f64, f64)], at: f64, slack: f64| {
                let i = list.partition_point(|x| x.0 < at - slack);
                list[i..].iter().take_while(|x| x.0 <= at + slack).count() > 0
            };
            let mut sorted_dues = dues.clone();
            sorted_dues.sort_by(|a, b| a.0.total_cmp(&b.0));
            let o = &mut out[v];
            o.heard = hits.len();
            o.caught = hits
                .iter()
                .filter(|h| near_beats(&sorted_dues, h.0, SLACK / h.1))
                .count();
            o.due = dues.len();
            o.met = dues.iter().filter(|d| near_beats(hits, d.0, SLACK / d.1)).count();
            let nears = &nears[v];
            o.close = dues
                .iter()
                .filter(|d| !near_beats(hits, d.0, SLACK / d.1))
                .filter(|d| {
                    let s = 1.0 / PER_BEAT;
                    let i = nears.partition_point(|x| x.0 < d.0 - s);
                    nears[i..].iter().take_while(|x| x.0 <= d.0 + s).any(|x| x.1 >= near_at)
                })
                .count();
        }
        out
    }

    /// Scores the conductor on recordings of real music made with the
    /// machine's recorder (BUTTERCANDY_HITS=<file>): name them, separated
    /// by colons, in BUTTERCANDY_TRACES.
    ///   BUTTERCANDY_TRACES=a.txt:b.txt cargo test --release --locked foresight_on_recordings -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement, on recordings that are not in the repository"]
    fn foresight_on_recordings() {
        let Some(paths) = std::env::var_os("BUTTERCANDY_TRACES") else {
            return;
        };
        let near_at = std::env::var("BUTTERCANDY_NEAR")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.8);
        let mut total = [Score::default(); VOICES];
        for path in std::env::split_paths(&paths) {
            let frames = recorded(&path);
            let s = score(&frames, near_at);
            println!(
                "{}: {:.0} s, {:.0}% locked",
                path.display(),
                s[0].seconds,
                100.0 * s[0].locked / s[0].seconds.max(1.0)
            );
            for (v, name) in ["kick", "snare", "hats", "tune"].iter().enumerate() {
                println!("  {name:5} {}", s[v]);
                total[v] += s[v];
            }
        }
        println!("all:");
        for (v, name) in ["kick", "snare", "hats", "tune"].iter().enumerate() {
            println!("  {name:5} {}", total[v]);
        }
    }
}
