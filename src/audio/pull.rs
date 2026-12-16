//! The pull of the harmony: how tense it is, a chord about to change,
//! coming home and how strongly, and how unexpected a change was. Nothing
//! shows it yet: `Sense` reads it as unknown until each part of it has been
//! measured (trials/pull.rs).
//!
//! All of it is heard in the key, and in what the harmony net holds likely
//! (harmony.rs, `hear_net`) rather than in one answer. The tension is a sum
//! of four things: how far from home the chord is (`STRAIN`), the tritone a
//! dominant seventh holds, notes from outside the key, and how much rougher
//! the notes sound together than a plain triad. A change of chord counts
//! once the chord has settled, held for a beat, so that a passing chord
//! makes none; coming home alone is told with the change itself.
//!
//! What to expect is weighed by tables counted from other music
//! (pull_tables.rs), and by the song so far: songs repeat themselves.

use super::analysis::Analysis;
use super::harmony::{Chord, Harmony};
use super::pull_tables::{ALPHA, BIGRAM, HAZARD, HAZARD_ANY};
use super::survey::Known;

/// Whether the harmony net begins again after a silence, as the pulse net
/// does: it hears the last 25 seconds, and what sounded before a silence
/// says little of what sounds after it. Off until the grid's nets begin
/// again in the silence itself, which this is to follow.
const AFRESH: bool = false;

/// Whether the harmony is told to come home only once the chord it came to
/// has settled, a beat later, and not with the change itself.
const HOME_SETTLED: bool = false;

/// How long a beat lasts where the grid has no tempo (seconds).
const NO_TEMPO_BEAT: f32 = 0.5;

/// How sure of the key the app has to be for the harmony to come home to
/// it, and for what is to be expected to be weighed in it alone.
const KEY_KNOWN: f32 = 0.3;
/// How likely the harmony net has to hold a chord for it to be home.
const BELIEVED: f32 = 0.5;
/// How firmly the grid has to hold the beat for its bars to be gone by.
const HELD: f32 = 0.5;

/// How tense each chord is in a key, 0 at home: in a major key and in a
/// minor one, by the chord's root above the tonic, the major chords first
/// and then the minor. Set by what theory says of each degree: the tonic at
/// rest, its relatives near it, the subdominants a little way off, the
/// dominants farthest of the key's own; borrowed chords, dominants of other
/// degrees and chords from outside the key beyond them.
#[rustfmt::skip]
const STRAIN: [[f32; 24]; 2] = [
    [
        0.00, 0.85, 0.70, 0.60, 0.75, 0.35, 0.90, 0.80, 0.55, 0.65, 0.50, 0.80,
        0.50, 0.85, 0.45, 0.85, 0.25, 0.55, 0.85, 0.50, 0.85, 0.15, 0.70, 0.75,
    ],
    [
        0.50, 0.80, 0.70, 0.15, 0.75, 0.45, 0.90, 0.90, 0.30, 0.65, 0.55, 0.85,
        0.00, 0.85, 0.55, 0.75, 0.85, 0.40, 0.85, 0.50, 0.85, 0.75, 0.70, 0.85,
    ],
];
/// The notes outside a major key and a minor one, by how far above the
/// tonic (a minor key has its raised seventh too).
const OUTSIDE: [&[usize]; 2] = [&[1, 3, 6, 8, 10], &[1, 4, 6, 9]];
/// What each part of the tension weighs: the chord's place in the key, the
/// dominant's tritone, notes outside the key, and roughness (least to be
/// trusted where a room smears one chord into the next).
const WEIGHTS: [f32; 4] = [0.55, 0.15, 0.15, 0.15];
/// How much tenser a chord is over another bass note than its root; and
/// how tense the tonic chord is over the key's fifth, where it leans on
/// the dominant.
const TURNED: f32 = 0.15;
const PEDAL: f32 = 0.6;
/// How long the tension takes to rise and to fall, and roughness alone to
/// rise (seconds).
const RISE: f32 = 0.4;
const FALL: f32 = 0.8;
const ROUGH_RISE: f32 = 0.6;

/// How many beats back the changes are kept for.
const KEPT: usize = 64;
/// Over how many bars the changes are counted.
const BARS: i64 = 8;

/// A chord by where it stands in a key: its root above the tonic, 12 more
/// if it is minor.
fn within(chord: Chord, key: Chord) -> usize {
    (chord.root as usize + 12 - key.root as usize) % 12 + if chord.minor { 12 } else { 0 }
}

/// What is held to sound at a moment, as the harmony net answers: how
/// likely each chord is and none (the 25th), each key and none, each pitch
/// class, and each bass note and none (the 13th).
pub(super) struct Sounding<'a> {
    pub chords: &'a [f32; 25],
    pub keys: &'a [f32; 25],
    pub notes: &'a [f32; 12],
    pub bass: &'a [f32; 13],
}

/// How tense what sounds is, in the three parts that are summed (0..1
/// together): the chord's, by where it stands in the key; the notes', by a
/// dominant's tritone and by what lies outside the key; and how rough they
/// sound together.
#[derive(Clone, Copy, Default)]
pub(super) struct Felt {
    pub chord: f32,
    pub notes: f32,
    pub rough: f32,
}

/// How tense what sounds is, over all the keys it may be in and all the
/// chords it may be, each as far as it is held likely.
pub(super) fn tension_of(now: &Sounding) -> Felt {
    let sum = |of: &[f32]| of.iter().sum::<f32>().max(1e-6);
    let (chords, keys, notes) = (sum(&now.chords[..24]), sum(&now.keys[..24]), sum(now.notes));
    let (mut strain, mut pedal, mut tritone, mut outside) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for k in 0..24 {
        let likely = now.keys[k] / keys;
        if likely < 1e-3 {
            continue;
        }
        let key = Chord::of(k);
        let note = |above: usize| (key.root as usize + above) % 12;
        let strains = &STRAIN[key.minor as usize];
        let all: f32 = (0..24)
            .map(|c| now.chords[c] * strains[within(Chord::of(c), key)])
            .sum();
        strain += likely * all / chords;
        // (The tonic chord of a key has the key's own number.)
        pedal += likely * now.chords[k] / chords * now.bass[note(7)];
        tritone += likely * (2.0 * (now.notes[note(5)] * now.notes[note(11)]).sqrt()).min(1.0);
        let out: f32 = OUTSIDE[key.minor as usize].iter().map(|&n| now.notes[note(n)]).sum();
        outside += likely * out / notes;
    }
    let turned: f32 = (0..24)
        .map(|c| now.chords[c] * (1.0 - now.bass[c % 12] - now.bass[12]).max(0.0))
        .sum();
    let strain = (strain + TURNED * turned / chords).max(PEDAL * pedal);
    // (The notes speak as far as there is any chord: under drums alone
    // there are none, only what is left of every one.)
    let sounds = now.chords[..24].iter().sum::<f32>().min(1.0);
    Felt {
        chord: WEIGHTS[0] * strain,
        notes: sounds * (WEIGHTS[1] * tritone + WEIGHTS[2] * outside),
        rough: sounds * WEIGHTS[3] * rough(now.notes),
    }
}

/// How much rougher these notes sound together than a plain triad, 0..1: by
/// how near together they lie in the Tonal Interval Space (Bernardes and
/// others, 2016), which the more consonant notes do.
fn rough(notes: &[f32; 12]) -> f32 {
    const SPACE: [f32; 6] = [2.0, 11.0, 17.0, 16.0, 19.0, 7.0];
    const TRIAD: f32 = 0.620;
    let all = notes.iter().sum::<f32>().max(1e-6);
    let (mut far, mut farthest) = (0.0f32, 0.0f32);
    for (k, weight) in SPACE.iter().enumerate() {
        let (mut x, mut y) = (0.0f32, 0.0f32);
        for (n, note) in notes.iter().enumerate() {
            // (Twelfths of a turn: counted whole, so that they are exact.)
            let turn = std::f32::consts::TAU * ((k + 1) * n % 12) as f32 / 12.0;
            (x, y) = (x + note * turn.cos(), y + note * turn.sin());
        }
        far += weight * weight * (x * x + y * y);
        farthest += weight * weight;
    }
    let together = (far / farthest).sqrt() / all;
    ((TRIAD - together) / TRIAD).clamp(0.0, 1.0)
}

/// `value` on its way to `to` for `dt` seconds more, rising and falling as
/// fast as it may (each the time to get most of the way).
fn ease(value: &mut f32, to: f32, rise: f32, fall: f32, dt: f32) {
    let time = if to > *value { rise } else { fall };
    *value += (to - *value) * (1.0 - (-dt / time).exp());
}

/// The tension as it is told: what `tension_of` finds, eased.
#[derive(Default)]
pub(super) struct Tension {
    pub told: f32,
    rough: f32,
}

impl Tension {
    /// `dt` seconds more of music as tense as this, the chord as much to be
    /// believed and the key as sure as this.
    pub fn hear(&mut self, felt: Felt, belief: f32, sure: f32, dt: f32) {
        ease(&mut self.rough, felt.rough, ROUGH_RISE, FALL, dt);
        let all = sure * (belief * felt.chord + felt.notes + self.rough);
        ease(&mut self.told, all.min(1.0), RISE, FALL, dt);
    }
}

/// How strongly going from one chord to another comes home in `key`, 0..1:
/// from the dominant, or more gently from the minor dominant, the
/// subdominant, or the major chord a whole step below or a third below the
/// tonic. 0 where it does not come home.
pub(super) fn homeward(from: Chord, to: Chord, key: Chord) -> f32 {
    if to != key {
        return 0.0;
    }
    match (within(from, key), key.minor) {
        (7, _) => 1.0,
        (19, true) | (5, false) | (17, true) | (10, _) | (8, _) => 0.7,
        _ => 0.0,
    }
}

/// A song's changes of chord so far: how often each has followed each.
pub(super) struct Followed([[u16; 24]; 24]);

impl Followed {
    pub fn new() -> Self {
        Self([[0; 24]; 24])
    }

    /// How unexpected it is for `to` to follow `from`, 0..1 (1 is a chance
    /// of one in 64 or less): by what has followed it in this song, and in
    /// other music in the keys this one may be in (how likely each is, by
    /// its number); and it is counted.
    pub fn follow(&mut self, from: Chord, to: Chord, keys: &[f32; 24]) -> f32 {
        let own = &mut self.0[from.index()];
        let all: f32 = own.iter().map(|&n| n as f32).sum();
        let others: f32 = (0..24)
            .filter(|&k| keys[k] > 0.0)
            .map(|k| {
                let key = Chord::of(k);
                keys[k] * BIGRAM[key.minor as usize][within(from, key)][within(to, key)]
            })
            .sum::<f32>()
            / keys.iter().sum::<f32>();
        let chance = (own[to.index()] as f32 + ALPHA * others) / (all + ALPHA);
        own[to.index()] = own[to.index()].saturating_add(1);
        (-chance.log2() / 6.0).clamp(0.0, 1.0)
    }
}

/// How likely the music is to be in each key: in the song's alone, once
/// that is known; until then, as likely as the harmony net holds each.
fn keys(harmony: &Harmony) -> [f32; 24] {
    let held = std::array::from_fn(|k| harmony.keys_heard[k]);
    if harmony.song_key_sure < KEY_KNOWN && held.iter().sum::<f32>() > 0.01 {
        held
    } else {
        one_key(harmony.song_key)
    }
}

/// One key alone, as `Followed::follow` takes them.
pub(super) fn one_key(key: Chord) -> [f32; 24] {
    std::array::from_fn(|k| (k == key.index()) as u8 as f32)
}

/// Where the music is in its beats and bars, as the grid shows it.
#[derive(Clone, Copy)]
struct Count {
    beats: f64,
    /// The seconds a beat takes.
    period: f32,
    first: usize,
    meter: usize,
    lock: f32,
}

/// The beats lately, and on which of them a chord that has settled began.
struct Beats {
    /// The first one counted, the one under way, and the last on which a
    /// chord is known to have begun.
    from: i64,
    now: i64,
    last: Option<i64>,
    changed: [bool; KEPT],
    period: f32,
}

impl Beats {
    fn new() -> Self {
        Self {
            from: i64::MIN,
            now: i64::MIN,
            last: None,
            changed: [false; KEPT],
            period: 0.0,
        }
    }

    /// Whether a beat has begun, by `count`. Where a beat has come to last
    /// another time altogether, or the count goes back, the count begins
    /// again: what was counted is at another pace.
    fn count(&mut self, count: &Count) -> bool {
        let beat = count.beats.floor() as i64;
        let pace = count.period / self.period.max(1e-3);
        if self.from == i64::MIN || beat < self.now - 1 || !(0.88..=1.14).contains(&pace) {
            *self = Self {
                from: beat,
                now: beat,
                period: count.period,
                ..Self::new()
            };
            return true;
        }
        if beat <= self.now {
            return false;
        }
        for b in (self.now + 1).max(beat - KEPT as i64 + 1)..=beat {
            self.changed[b.rem_euclid(KEPT as i64) as usize] = false;
        }
        (self.now, self.period) = (beat, count.period);
        true
    }

    /// A chord that has settled began `at`, in beats. It belongs to the beat
    /// it fell on: a little after it, or as much as 0.6 of a beat ahead.
    fn change(&mut self, at: f64) {
        let over = at - at.floor();
        let beat = if over <= 0.25 {
            at.floor() as i64
        } else if over >= 0.4 {
            at.floor() as i64 + 1
        } else {
            return;
        };
        if self.from == i64::MIN || beat < self.from || beat <= self.now - KEPT as i64 {
            return;
        }
        self.changed[beat.rem_euclid(KEPT as i64) as usize] = true;
        self.last = self.last.max(Some(beat));
    }

    /// Whether a chord began on a beat: 0 no, 1 yes, 2 it was not heard.
    fn at(&self, beat: i64) -> usize {
        if beat < self.from || beat <= self.now - KEPT as i64 {
            2
        } else {
            self.changed[beat.rem_euclid(KEPT as i64) as usize] as usize
        }
    }

    /// The chance that the chord changes on the coming beat.
    fn foresee(&self, count: &Count) -> f32 {
        let coming = self.now + 1;
        let since = self.last.map_or(8, |last| (self.now - 1 - last).clamp(0, 8)) as usize;
        let (four, eight) = (self.at(coming - 16), self.at(coming - 32));
        if count.meter == 4 && count.lock >= HELD {
            let place = (coming - count.first as i64).rem_euclid(4) as usize;
            HAZARD[place][since][four][eight]
        } else {
            HAZARD_ANY[since][four][eight]
        }
    }

    /// The changes of chord a bar over the last eight, or as many as have
    /// been heard (0 until two have). Up to the beat before the one under
    /// way: whether a chord settles on that one is not known yet.
    fn a_bar(&self, meter: usize) -> f32 {
        let meter = meter.max(1) as i64;
        let to = self.now - 1;
        let bars = ((to - self.from + 1) / meter).min(BARS);
        if bars < 2 {
            return 0.0;
        }
        let changes = (to - bars * meter + 1..=to).filter(|&b| self.at(b) == 1).count();
        changes as f32 / bars as f32
    }
}

/// What is heard of the harmony's pull (`Sense::pull`, `key_change`).
pub struct Pull {
    /// The chord settled (a chord told settles once it has held a beat, so a
    /// passing chord makes no change), the one settled before it, and when
    /// it began (by the analyzer's clock), dated back to when its notes took
    /// over.
    pub settled: Chord,
    pub settled_before: Chord,
    pub settled_since: f64,
    /// How much the harmony wants to move on, 0..1: 0 at home and where
    /// there is none.
    pub tension: f32,
    /// The chance that the chord changes on the coming beat, 0..1: told as
    /// each beat begins, and again when a chord settles in it.
    pub next: f32,
    /// The last time the harmony came home: when it arrived (by the
    /// analyzer's clock, dated back; before all time where it has not in
    /// this song), and how strongly, 0..1. And how often it has in all.
    pub home_at: f64,
    pub home_strength: f32,
    pub homes: u32,
    /// How unexpected the chord settled was when it came, 0..1.
    pub surprise: f32,
    /// Changes of chord a bar, over the last eight bars.
    pub per_bar: f32,

    /// Whether a chord has settled in this song.
    known: bool,
    /// When the chord the harmony last came home from had begun: from one
    /// chord it comes home once.
    home_from: f64,
    eased: Tension,
    felt: Felt,
    followed: Box<Followed>,
    beats: Beats,
    clock: f64,
    /// When the beats were last told for a song heard through before (by the
    /// analyzer's clock; none for music heard as it plays).
    told_at: Option<f64>,
}

impl Default for Pull {
    fn default() -> Self {
        Self {
            settled: Chord::default(),
            settled_before: Chord::default(),
            settled_since: 0.0,
            tension: 0.0,
            next: 0.0,
            home_at: f64::NEG_INFINITY,
            home_strength: 0.0,
            homes: 0,
            surprise: 0.0,
            per_bar: 0.0,
            known: false,
            home_from: f64::NEG_INFINITY,
            eased: Tension::default(),
            felt: Felt::default(),
            followed: Box::new(Followed::new()),
            beats: Beats::new(),
            clock: 0.0,
            told_at: None,
        }
    }
}

impl Pull {
    /// Another song began at `from` (by the analyzer's clock): nothing is
    /// expected of it yet, and it has not come home.
    fn begin_song(&mut self, from: f64) {
        // (The chord that has settled last is the song's first, which
        // follows none, if it began in the song.)
        self.known &= self.settled_since >= from;
        (self.next, self.surprise, self.per_bar) = (0.0, 0.0, 0.0);
        (self.home_at, self.home_strength) = (f64::NEG_INFINITY, 0.0);
        *self.followed = Followed::new();
        self.beats = Beats::new();
    }

    /// The chord told now has held `held` seconds, where a beat lasts
    /// `beat`; it is `now` by the analyzer's clock. Whether it settled.
    fn settle(&mut self, chord: Chord, held: f32, beat: f32, now: f64) -> bool {
        if chord == self.settled || held < beat {
            return false;
        }
        self.settled_before = self.settled;
        self.settled = chord;
        self.settled_since = now - held as f64;
        true
    }

    /// A hop of the music, `now` by the analyzer's clock: what the harmony
    /// is, whether the net has just `looked`, and where the beat is.
    fn hear(&mut self, harmony: &Harmony, looked: bool, count: &Count, now: f64) {
        let dt = (now - self.clock).clamp(0.0, 0.1) as f32;
        self.clock = now;
        let (key, sure) = (harmony.song_key, harmony.song_key_sure);
        let beat_began = self.beats.count(count);
        let in_beats = |at: f64| count.beats - (now - at) / count.period.max(1e-3) as f64;

        // A chord settling is a change that counts.
        let (known, from, since) = (self.known, self.settled, self.settled_since);
        let settled = self.settle(harmony.chord, harmony.held, count.period, now);

        // A change of chord: from the one that had settled, does it come
        // home?
        let arrives = if home_settled() {
            settled
        } else {
            harmony.changed.is_some()
        };
        if arrives && known && sure >= KEY_KNOWN && self.home_from != since {
            let belief = harmony.chords_heard[harmony.chord.index()];
            let weight = homeward(from, harmony.chord, key);
            if weight > 0.0 && belief >= BELIEVED {
                self.home_at = now - harmony.held as f64;
                // (More strongly on the first beat of a bar.)
                let bar = count.meter.max(1) as f64;
                let place = (in_beats(self.home_at) - count.first as f64).rem_euclid(bar);
                let on_first = count.lock >= HELD && place.min(bar - place) <= 0.25;
                self.home_strength = weight * belief * if on_first { 1.0 } else { 0.6 };
                self.home_from = since;
                self.homes += 1;
            }
        }

        if settled {
            // (A song's first chord follows none.)
            self.surprise = if self.known {
                harmony.belief * self.followed.follow(self.settled_before, self.settled, &keys(harmony))
            } else {
                0.0
            };
            self.known = true;
            self.beats.change(in_beats(self.settled_since));
        }
        if beat_began {
            self.per_bar = self.beats.a_bar(count.meter);
        }
        if !harmony.music {
            self.next = 0.0;
        } else if beat_began || settled {
            self.next = self.beats.foresee(count);
        }

        // The tension, in the key as far as it is known.
        if looked {
            self.felt = tension_of(&Sounding {
                chords: &harmony.chords_heard,
                keys: &harmony.keys_heard,
                notes: &harmony.notes_heard,
                bass: &harmony.bass_heard,
            });
        }
        let sure = if harmony.music { sure } else { 0.0 };
        self.eased.hear(self.felt, harmony.belief, sure, dt);
        self.tension = self.eased.told;
    }
}

/// Whether the harmony net begins again after a silence (a test may say).
fn afresh() -> bool {
    #[cfg(test)]
    {
        std::env::var("BUTTERCANDY_CHORDS_AFRESH").map_or(AFRESH, |v| v != "0")
    }
    #[cfg(not(test))]
    AFRESH
}

/// Whether the harmony comes home once settled (a test may say).
fn home_settled() -> bool {
    #[cfg(test)]
    {
        static SAID: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *SAID.get_or_init(|| std::env::var("BUTTERCANDY_HOME_SETTLED").map_or(HOME_SETTLED, |v| v != "0"))
    }
    #[cfg(not(test))]
    HOME_SETTLED
}

impl Analysis {
    /// A hop of the music, after the nets.
    pub(super) fn hear_pull(&mut self) {
        // The harmony net's whole answer to the last look.
        let looked = self.chords.hear_net(&self.chord_answer);
        if looked {
            self.chords.hear_key(self.form_said.as_ref().map(|said| &said.ago));
        }
        // (After a silence it may hear afresh.)
        if self.grid.after_a_silence()
            && afresh()
            && let Some(net) = &mut self.chord_net
        {
            net.begin_again();
        }
        let period = if self.grid.tempo > 0.0 {
            60.0 / self.grid.tempo
        } else {
            NO_TEMPO_BEAT
        };
        // (Of a song heard through before, the beats are told once a frame of
        // the picture: the hops until the next count on from there, so that
        // each beat begins in the same hop at any frame rate.)
        let since = self.pull.told_at.map_or(0.0, |at| self.time - at);
        let count = Count {
            beats: self.grid.beats() + since / period as f64,
            period,
            first: self.grid.first(),
            meter: self.grid.meter(),
            lock: self.grid.lock,
        };
        self.pull.hear(&self.chords, looked, &count, self.time);
    }

    /// Another song began `ago` seconds back: the key heard song by song
    /// starts over, and so does what is expected of the harmony, both with
    /// what has been heard since (see `begin_song_parts` in analysis.rs).
    /// The harmony net's word on the key counts in full at once where a
    /// silence came before the song, and builds up otherwise: it still hears
    /// the song before.
    pub(super) fn begin_song_pull(&mut self, ago: f32) {
        let after_a_silence = self.grid.after_a_silence();
        self.chords.begin_song(ago, !after_a_silence);
        self.pull.begin_song(self.time - ago as f64);
    }

    /// A frame of the picture, `dt` seconds long, with what is `known` of
    /// a file heard through before.
    pub(super) fn follow_pull(&mut self, known: &Option<Known>, _dt: f32) {
        self.pull.told_at = known.is_some().then(|| self.time + self.lead as f64);
    }
}

#[cfg(test)]
mod tests {
    use super::super::sense::Sense;
    use super::*;

    const C: Chord = Chord { root: 0, minor: false };
    const F: Chord = Chord { root: 5, minor: false };
    const G: Chord = Chord { root: 7, minor: false };
    const A_MINOR: Chord = Chord { root: 9, minor: true };

    /// A harmony and its pull, played to at two beats a second, four to the
    /// bar from the start.
    struct Player {
        harmony: Harmony,
        pull: Pull,
        time: f64,
    }

    impl Player {
        fn new() -> Self {
            Self {
                harmony: Harmony::new(),
                pull: Pull::default(),
                time: 0.0,
            }
        }

        /// `beats` of a chord in root position, in C, as the harmony net
        /// would hear it; or of drums alone. `music` as the analyzer tells it.
        fn play(&mut self, chord: Option<Chord>, beats: f64, music: bool) {
            let mut answer = vec![0.0f32; 75];
            let mut chroma = [0.0f32; 12];
            answer[..12].fill(-5.0);
            if let Some(chord) = chord {
                for (n, loud) in chord.notes().into_iter().zip([1.0, 0.8, 0.9]) {
                    answer[n as usize] = 5.0;
                    chroma[n as usize] = loud / 1.57;
                }
            }
            answer[12 + chord.map_or(12, |c| c.root as usize)] = 8.0;
            answer[25 + chord.map_or(24, Chord::index)] = 8.0;
            answer[50 + C.index()] = 8.0;
            let till = self.time + beats * 0.5;
            while self.time < till - 1e-6 {
                self.time += 0.01;
                let looked = self.harmony.hear_net(&answer);
                let heard = |from: usize| std::array::from_fn(|i| self.harmony_heard(from)[i]);
                let (chords, keys) = (heard(0), heard(1));
                self.harmony.advise(&chords, &keys);
                let voiced = if chord.is_some() { 0.8 } else { 0.0 };
                self.harmony.update(&chroma, voiced, 0.0, 0.0, 0.01, music);
                let count = Count {
                    beats: self.time * 2.0,
                    period: 0.5,
                    first: 0,
                    meter: 4,
                    lock: 0.9,
                };
                self.pull.hear(&self.harmony, looked, &count, self.time);
            }
        }

        fn harmony_heard(&self, which: usize) -> &[f32; 25] {
            [&self.harmony.chords_heard, &self.harmony.keys_heard][which]
        }
    }

    #[test]
    fn a_passing_chord_never_settles() {
        let mut pull = Pull::default();
        // C is where it starts; F for a beat and more settles, dated back.
        assert!(!pull.settle(C, 2.0, 0.5, 2.0));
        assert!(pull.settle(F, 0.6, 0.5, 10.0));
        assert_eq!((pull.settled, pull.settled_before), (F, C));
        assert!((pull.settled_since - 9.4).abs() < 1e-6);
        // G for less than a beat makes no change, nor F again after it.
        assert!(!pull.settle(G, 0.3, 0.5, 11.0));
        assert!(!pull.settle(F, 0.1, 0.5, 11.2));
        assert_eq!(pull.settled, F);
        // G held a beat does.
        assert!(pull.settle(G, 0.5, 0.5, 13.0));
        assert_eq!((pull.settled, pull.settled_before), (G, F));
    }

    #[test]
    fn a_dominant_pulls_and_the_tonic_lets_go() {
        let mut p = Player::new();
        // (The key becomes sure first.)
        for _ in 0..4 {
            p.play(Some(C), 8.0, true);
            p.play(Some(A_MINOR), 4.0, true);
        }
        assert!(p.harmony.song_key == C && p.harmony.song_key_sure > KEY_KNOWN);
        let homes = p.pull.homes;
        let mut told = [C, F, G, C].map(|chord| {
            p.play(Some(chord), 4.0, true);
            p.pull.tension
        });
        assert!(told[2] > told[1] + 0.1 && told[1] > told[3] + 0.1, "{told:?}");
        // Home once, at the last C, on the first beat of a bar.
        assert_eq!(p.pull.homes, homes + 1);
        assert!(p.pull.home_strength > 0.8, "{}", p.pull.home_strength);
        let since = p.time - p.pull.home_at;
        assert!((1.7..2.1).contains(&since), "home {since} s ago");
        // A seventh on the dominant pulls harder; the tonic over the fifth
        // leans on it.
        let one = |of: usize, n: usize| {
            let mut v = [0.0f32; 25];
            v[of] = 1.0;
            v[n] = 1.0;
            v
        };
        let sounding = |chord: Chord, notes: &[usize], bass: usize| {
            let chords = one(chord.index(), chord.index());
            let keys = one(C.index(), C.index());
            let (mut n, mut b) = ([0.0f32; 12], [0.0f32; 13]);
            notes.iter().for_each(|&i| n[i] = 1.0);
            b[bass] = 1.0;
            let felt = tension_of(&Sounding {
                chords: &chords,
                keys: &keys,
                notes: &n,
                bass: &b,
            });
            felt.chord + felt.notes + felt.rough
        };
        let (home, dominant, seventh, leaning) = (
            sounding(C, &[0, 4, 7], 0),
            sounding(G, &[7, 11, 2], 7),
            sounding(G, &[7, 11, 2, 5], 7),
            sounding(C, &[0, 4, 7], 7),
        );
        assert!(home < 0.01 && seventh > dominant + 0.1, "{home} {dominant} {seventh}");
        assert!((leaning - WEIGHTS[0] * PEDAL).abs() < 0.01, "{leaning}");
        told.sort_by(f32::total_cmp);
        assert!(told[3] <= 1.0);
    }

    #[test]
    fn the_tension_rests_without_harmony() {
        let mut p = Player::new();
        for _ in 0..6 {
            p.play(Some(C), 4.0, true);
            p.play(Some(G), 4.0, true);
        }
        assert!(p.pull.tension > 0.2, "{}", p.pull.tension);
        let homes = p.pull.homes;
        // Drums alone, and then nothing at all.
        p.play(None, 12.0, true);
        assert!(p.pull.tension < 0.03, "{}", p.pull.tension);
        p.play(Some(G), 8.0, true);
        p.play(None, 12.0, false);
        assert!(p.pull.tension < 0.001, "{}", p.pull.tension);
        assert_eq!((p.pull.homes, p.pull.next), (homes, 0.0));
    }

    #[test]
    fn the_next_change_is_foreseen_in_a_loop() {
        let mut p = Player::new();
        for _ in 0..3 {
            for chord in [C, A_MINOR, F, G] {
                p.play(Some(chord), 4.0, true);
            }
        }
        // A bar more, beat by beat: what is foreseen a quarter into each.
        let mut foreseen = [0.0f32; 4];
        p.play(Some(C), 0.25, true);
        for next in &mut foreseen {
            *next = p.pull.next;
            p.play(Some(C), 1.0, true);
        }
        let [first, second, third, last] = foreseen;
        assert!(last > 0.6 && first < 0.2 && second < 0.2 && third < 0.2, "{foreseen:?}");
        assert!((p.pull.per_bar - 1.0).abs() < 0.13, "{} a bar", p.pull.per_bar);
        // What has come round before is expected; a chord that has not is not.
        p.play(Some(A_MINOR), 3.75, true);
        let usual = p.pull.surprise;
        p.play(Some(Chord { root: 1, minor: false }), 4.0, true);
        assert!(p.pull.surprise > usual + 0.4, "{usual} {}", p.pull.surprise);
    }

    #[test]
    fn a_change_surprises_before_the_key_is_known() {
        let mut p = Player::new();
        p.play(Some(A_MINOR), 2.0, true);
        assert_eq!(p.pull.surprise, 0.0);
        // F after A minor is usual in any key they share; F sharp is in none.
        p.play(Some(F), 2.0, true);
        let usual = p.pull.surprise;
        p.play(Some(Chord { root: 6, minor: false }), 2.0, true);
        assert!(p.harmony.song_key_sure < KEY_KNOWN, "sure {}", p.harmony.song_key_sure);
        assert!(
            usual > 0.15 && p.pull.surprise > usual + 0.2,
            "{usual} {}",
            p.pull.surprise
        );
    }

    #[test]
    fn a_new_song_expects_nothing_yet() {
        let mut p = Player::new();
        for _ in 0..4 {
            p.play(Some(G), 4.0, true);
            p.play(Some(C), 4.0, true);
        }
        assert!(p.pull.homes > 0 && p.pull.home_at.is_finite());
        p.harmony.begin_song(0.0, false);
        p.pull.begin_song(p.time);
        assert_eq!(p.pull.home_at, f64::NEG_INFINITY);
        // (The chord of the song before is no chord to come home from.)
        let homes = p.pull.homes;
        p.play(Some(F), 0.5, true);
        p.play(Some(C), 4.0, true);
        assert_eq!(p.pull.homes, homes);
        assert_eq!(p.pull.surprise, 0.0);
    }

    #[test]
    fn a_song_told_late_keeps_its_first_chord() {
        for told_at_once in [true, false] {
            let mut p = Player::new();
            for _ in 0..4 {
                p.play(Some(G), 4.0, true);
                p.play(Some(C), 4.0, true);
            }
            // Another song begins on F, two seconds before it is told; or
            // it is told at once, and F was the last chord of the one before.
            p.play(Some(F), 4.0, true);
            let ago = if told_at_once { 0.0 } else { 2.1 };
            p.harmony.begin_song(ago, true);
            p.pull.begin_song(p.time - ago as f64);
            // Its next chord follows F, or follows none.
            p.play(Some(A_MINOR), 2.0, true);
            assert_eq!(p.pull.surprise == 0.0, told_at_once, "{}", p.pull.surprise);
        }
    }

    #[test]
    fn changes_fall_on_their_beats() {
        let count = |beats: f64, period: f32| Count {
            beats,
            period,
            first: 0,
            meter: 4,
            lock: 0.9,
        };
        let mut beats = Beats::new();
        assert!(beats.count(&count(0.0, 0.5)));
        assert!(!beats.count(&count(0.9, 0.5)));
        assert!(beats.count(&count(40.0, 0.5)));
        // A little late, ahead of the beat, and between the two.
        beats.change(30.2);
        beats.change(33.5);
        beats.change(36.3);
        let on: Vec<i64> = (0..=40).filter(|&b| beats.at(b) == 1).collect();
        assert_eq!(on, vec![30, 34]);
        assert_eq!((beats.last, beats.at(-1), beats.at(41 - 16)), (Some(34), 2, 0));
        // At another pace the count begins again.
        assert!(beats.count(&count(41.0, 0.25)));
        assert_eq!((beats.from, beats.last, beats.at(34)), (41, None, 2));
    }

    /// What is heard here is sensed from the harmony net's first answer on;
    /// and what was long ago, or has not been, reads as ten seconds.
    #[test]
    fn the_pull_is_sensed_once_there_is_a_harmony() {
        let mut a = Analysis::new();
        a.gather_sense();
        assert_eq!(a.sense, Sense::UNKNOWN);
        assert!(a.chords.hear_net(&[0.0; 75]));
        a.gather_sense();
        let all =
            Sense::BELIEF | Sense::TENSION | Sense::CHORD_NEXT | Sense::HOME | Sense::SURPRISE | Sense::KEY_CHANGE;
        assert!(a.sense.knows(all));
        assert_eq!(
            a.sense,
            Sense {
                knows: all,
                ..Sense::UNKNOWN
            }
        );
        // Home three seconds ago, and four ago from A minor up to B minor.
        a.time = 20.0;
        (a.pull.home_at, a.pull.home_strength, a.pull.homes) = (17.0, 0.7, 2);
        (a.chords.key_age, a.chords.key_before, a.chords.key_step) = (4.0, Some(A_MINOR), 2);
        a.gather_sense();
        let s = &a.sense;
        assert_eq!((s.home_age(), s.home_strength(), s.home_n), (3.0, 0.7, 2));
        assert_eq!((s.key_age(), s.key_before(), s.key_step()), (4.0, Some((9, true)), 2.0));
    }

    #[test]
    fn the_pull_tables_are_whole() {
        for mode in &BIGRAM {
            for (before, row) in mode.iter().enumerate() {
                assert!((row.iter().sum::<f32>() - 1.0).abs() < 1e-4);
                assert_eq!((row[24], before == 24 || row[before] == 0.0), (0.0, true));
            }
        }
        let chances = HAZARD.iter().flatten().chain(&HAZARD_ANY).flatten().flatten();
        assert!(chances.into_iter().all(|&p| p > 0.0 && p < 1.0));
        // Home itself is at rest, and nothing is tenser than can be.
        assert_eq!((STRAIN[0][0], STRAIN[1][12]), (0.0, 0.0));
        assert!(STRAIN.iter().flatten().all(|&s| (0.0..=0.9).contains(&s)));
    }
}
