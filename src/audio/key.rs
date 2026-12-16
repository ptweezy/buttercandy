//! Which key the music is in, as a belief over all 24 of them: followed from
//! what the harmony net hears (harmony.rs, `hear_net`), the chords and the key
//! it names itself, and from where the form net (form.rs) hears a new part of
//! the song begin.
//!
//! What a chord from outside the key means depends on the song. In one that
//! keeps to its scale the key has changed; in one that borrows chords, as most
//! songs now and then do, it has not. And some songs take up a new key with
//! most of their parts, where others stay in one to the end. So the belief is
//! over three kinds of song side by side (`KINDS`), and which kind it is comes
//! out as the song goes on.
//!
//! In a song that stays in its key, more than one part in four still leans to
//! another by its own chords, mostly to a neighbor (key_tables.rs, `LEANS`),
//! and the next is back. So there the belief is over two keys at once: the one
//! the song stands in, which is the one told, and the one the part playing
//! leans to. What is heard speaks for the part's key first and only a little
//! for the song's, so a part in another key moves the song's only if it goes
//! on, or if it is one that parts hardly ever lean to.
//!
//! A key changes where a part begins more than anywhere else, and the form
//! net knows that one began better some seconds after it did. So the last
//! eight seconds are gone over again at each step, with what it holds of them
//! by then.
//!
//! A key is told once it is likelier than not, and the one told before no
//! longer is. How much each thing counts was fitted on music that may teach
//! (`KINDS`): on songs composed chord by chord, whose keys their makers wrote
//! down, and on songs as they are, whose keys fit their chords.
//!
//! What tells a minor key from the major one with the same notes is which of
//! the two tonics sounds more, and little else: in songs that end on one of
//! them, what the parts begin on adds next to nothing to it. Four chords that
//! go around for as long each (i VI III VII) are in either.

use std::collections::VecDeque;

use super::form::SINCE;
use super::key_tables::{BORROWS, KEEPS, LEANS, TURNS};

/// How many keys, in harmony.rs's order: the major ones and then the minor.
const KEYS: usize = 24;
/// How likely each key is, in each kind of song.
type Belief = [[f32; KEYS]; KINDS.len()];
/// How many kinds of song stay in their key: all but the first.
const STAY: usize = KINDS.len() - 1;

/// A step of the belief: so many looks of the nets, which is so long (seconds).
const LOOKS: usize = 5;
const STEP: f32 = 0.25;
/// How many steps are gone over again: as far back as the form net's word on
/// when the part began goes, half a second at a time.
const AGAIN: usize = 2 * SINCE;
/// How many steps are kept, for a song told some time after it began.
const KEPT: usize = 80;

/// A kind of song, and what it makes of what is heard.
struct Kind {
    /// How likely a song is to be of this kind, before any of it is heard.
    usual: f32,
    /// How much of the time each chord sounds in a key (key_tables.rs).
    shares: &'static [[f32; KEYS]; 2],
    /// How much a chord counts for each second it sounds, and the harmony
    /// net's word on the key; and what each second counts against the kind
    /// itself.
    chord: f32,
    word: f32,
    against: f32,
    /// How likely the song's key is to change where a part begins.
    at_part: f32,
    /// Another key is told when it is at least so likely, and the one told
    /// at most so.
    told: f32,
    left: f32,
}

/// A song that keeps to its scale and takes up a new key with most of its
/// parts; and those that stay in their key, but for once in a while: one that
/// keeps to its scale, and one that borrows.
const KINDS: [Kind; 3] = [
    Kind {
        usual: 0.4,
        shares: &KEEPS,
        chord: 0.35,
        word: 0.25,
        against: 0.0,
        at_part: 0.8,
        told: 0.6,
        left: 0.3,
    },
    Kind {
        usual: 0.2,
        shares: &KEEPS,
        chord: 0.35,
        word: 0.35,
        against: 0.0,
        ..STAYS
    },
    Kind {
        usual: 0.4,
        shares: &BORROWS,
        chord: 0.25,
        word: 0.25,
        against: 0.15,
        ..STAYS
    },
];
/// What the songs that stay in their key have in common. (Their key changes at
/// one change of part in thirty, as counted: key_tables.rs.)
const STAYS: Kind = Kind {
    usual: 0.0,
    shares: &BORROWS,
    chord: 0.0,
    word: 0.0,
    against: 0.0,
    at_part: 0.035,
    told: 0.9,
    left: 0.01,
};
/// In those, how much of what is heard speaks for the key the part leans to,
/// and no further. (The rest speaks for the song's own key.)
const OF_THE_PART: f32 = 0.9;
/// Where a song that takes up new keys goes: to its relative, to its parallel,
/// and to a key far off; see `moves` for the others. (The songs that stay go
/// where they were counted to go: `TURNS`.)
const RELATIVE: f32 = 0.02;
const PARALLEL: f32 = 0.3;
const FAR: f32 = 0.4;
/// The most a chord counts, in any of them.
const FULL: f32 = KINDS[0].chord;
/// How much a chord counts for having come at all: as much as so many seconds
/// of its sound.
const ARRIVAL: f32 = 1.15;
/// The net's word on a key is never less than this; and it builds up over the
/// first seconds of a part: the net still hears the part before.
const LEAST: f32 = 0.01;
const RAMP: f32 = 20.0;
/// How likely a key is to change in a step where no part begins (the song's,
/// and the one a part leans to), and a song to turn out to be of another kind
/// after all.
const ANYWHERE: f32 = STEP / 10000.0;
const OTHER_KIND: f32 = STEP / 2400.0;
/// Until a key has been told for sure, the likeliest is the one told, as soon
/// as it is so much likelier than the last.
const LEAD: f32 = 0.3;

/// The key a belief is told as, and the belief itself.
pub(super) struct KeyBelief {
    /// The key told (harmony.rs's order).
    pub key: usize,
    /// Whether one has been told for sure since the song began.
    pub known: bool,
    /// Whether there has been anything to believe.
    pub heard: bool,
    /// How likely the song is to be in each key, in each kind of song.
    belief: Belief,
    /// What was believed before the steps that are gone over again.
    base: Believed,
    steps: VecDeque<Step>,
    /// The step under way: the looks heard of it, summed up.
    looks: usize,
    chords: [f32; KEYS],
    keys: [f32; KEYS],
    /// The form net's last word on how long ago the part began, in half
    /// seconds (and longer ago than it tells); how long that is on average;
    /// and how long the song has gone on (seconds).
    ago: [f32; SINCE + 1],
    age: f32,
    song: f32,
    weighed: Box<Weighed>,
}

/// A step of what is heard.
struct Step {
    /// How likely each chord was, and each key to the net; and how much of
    /// another chord it was than the step before, 0..1.
    chords: [f32; KEYS],
    keys: [f32; KEYS],
    moved: f32,
    fits: Fits,
    /// How likely a part was to have begun in it, as last told.
    begins: f32,
}

/// How well a step goes with each key in each kind of song (1 for what it goes
/// with best); and that parted, in the kinds that stay in their key, between
/// the key the part leans to and the song's own.
struct Fits {
    all: Belief,
    part: [[f32; KEYS]; STAY],
    song: [[f32; KEYS]; STAY],
}

/// What is believed: how likely each key is in a song whose parts take up keys
/// of their own; and in each kind that stays in its key, how likely the song
/// is to stand in each key while the part playing leans to each.
#[derive(Clone)]
struct Believed {
    moves: [f32; KEYS],
    stays: [[[f32; KEYS]; KEYS]; STAY],
}

/// A change of key told: the key before it, how many seconds ago the new one
/// began, and whether it is the song's first.
pub(super) struct Change {
    pub before: usize,
    pub ago: f32,
    pub first: bool,
}

/// The tables, as they are weighed by: what each chord says of each key
/// (nats) in each kind of song; how surprising such a song's chords are as a
/// rule, in a major key and a minor one; where a key goes when it changes, in
/// the songs that take up new ones and in those that stay; and which keys the
/// parts of those lean to.
struct Weighed {
    says: [[[f32; KEYS]; KEYS]; KINDS.len()],
    surprise: [[f32; 2]; KINDS.len()],
    moves: [[f32; KEYS]; KEYS],
    turns: [[f32; KEYS]; KEYS],
    leans: [[f32; KEYS]; KEYS],
}

/// How `other`, a chord or a key, stands to `key`: by its root above the tonic,
/// the major ones first.
fn above(key: usize, other: usize) -> usize {
    (other % 12 + 12 - key % 12) % 12 + other / 12 * 12
}

impl Weighed {
    fn new() -> Self {
        // (What a table says of each key as seen from each.)
        let seen = |table: &[[f32; KEYS]; 2]| -> [[f32; KEYS]; KEYS] {
            std::array::from_fn(|key| std::array::from_fn(|other| table[key / 12][above(key, other)]))
        };
        Self {
            says: KINDS.map(|kind| seen(kind.shares).map(|of| of.map(f32::ln))),
            surprise: KINDS.map(|kind| kind.shares.map(|of| -of.iter().map(|p| p * p.ln()).sum::<f32>())),
            moves: std::array::from_fn(moves),
            turns: seen(&TURNS),
            leans: seen(&LEANS),
        }
    }
}

/// How likely each key is to follow `key` where the song takes up another: in
/// the same mode, up a step or a half likeliest, the neighbors by a fifth next,
/// and down a step or a half now and then.
fn moves(key: usize) -> [f32; KEYS] {
    let relative = if key < 12 { (key + 9) % 12 + 12 } else { (key + 3) % 12 };
    let weights: [f32; KEYS] = std::array::from_fn(|to| {
        let up = (to % 12 + 12 - key % 12) % 12;
        match (to / 12 == key / 12, up) {
            (true, 0) => 0.0,
            (true, 1 | 2) => 0.15,
            (true, 5 | 7) => 0.1,
            (true, 10 | 11) => 0.05,
            (false, 0) => PARALLEL,
            _ if to == relative => RELATIVE,
            _ => FAR / 16.0,
        }
    });
    let all: f32 = weights.iter().sum();
    weights.map(|w| w / all)
}

impl Believed {
    /// Nothing known: every key as likely, and the parts leaning as they do.
    fn open(weighed: &Weighed) -> Self {
        let each = KINDS.map(|kind| kind.usual / KEYS as f32);
        Self {
            moves: [each[0]; KEYS],
            stays: std::array::from_fn(|kind| weighed.leans.map(|parts| parts.map(|p| p * each[kind + 1]))),
        }
    }

    /// How likely the song is to be in each key, in each kind of song.
    fn songs_key(&self) -> Belief {
        std::array::from_fn(|kind| match kind {
            0 => self.moves,
            _ => self.stays[kind - 1].map(|parts| parts.iter().sum()),
        })
    }
}

impl KeyBelief {
    pub fn new() -> Self {
        let mut ago = [0.0; SINCE + 1];
        ago[SINCE] = 1.0;
        let weighed = Box::new(Weighed::new());
        let open = Believed::open(&weighed);
        Self {
            key: 0,
            known: false,
            heard: false,
            belief: open.songs_key(),
            base: open,
            steps: VecDeque::with_capacity(KEPT + 1),
            looks: 0,
            chords: [0.0; KEYS],
            keys: [0.0; KEYS],
            ago,
            age: 0.0,
            song: 0.0,
            weighed,
        }
    }

    /// How likely the key told is, 0..1.
    pub fn sure(&self) -> f32 {
        self.likely(self.key)
    }

    fn likely(&self, key: usize) -> f32 {
        self.belief.iter().map(|of| of[key]).sum()
    }

    /// A look of the nets: how likely each chord is and each key (the first
    /// 24 of each), and the form net's word on how long ago the part began,
    /// if there is one. A change of key told is returned.
    pub fn hear(&mut self, chords: &[f32], keys: &[f32], ago: Option<&[f32; SINCE + 1]>) -> Option<Change> {
        for (sum, p) in self.chords.iter_mut().zip(chords) {
            *sum += p / LOOKS as f32;
        }
        for (sum, p) in self.keys.iter_mut().zip(keys) {
            *sum += p / LOOKS as f32;
        }
        if let Some(ago) = ago {
            self.ago = *ago;
        }
        self.looks += 1;
        if self.looks < LOOKS {
            return None;
        }
        self.looks = 0;
        let (chords, keys) = (std::mem::take(&mut self.chords), std::mem::take(&mut self.keys));
        // How long the part has gone on. (Not for longer than the song.)
        self.song += STEP;
        let within: f32 = (0..SINCE).map(|b| self.ago[b] * (b as f32 + 0.5) * 0.5).sum();
        let longer = (self.age + STEP).max(AGAIN as f32 * STEP);
        self.age = (within + self.ago[SINCE] * longer).min(self.song);
        let moved = self.steps.back().map_or(0.0, |last| {
            0.5 * last.chords.iter().zip(&chords).map(|(a, b)| (a - b).abs()).sum::<f32>()
        });
        // The step that is gone over no more: what is believed of it stands.
        if self.steps.len() >= AGAIN {
            let leaves = self.steps.len() - AGAIN;
            self.weighed.turn(&mut self.base, &self.steps[leaves]);
        }
        if self.steps.len() == KEPT {
            self.steps.pop_front();
        }
        self.steps.push_back(Step {
            chords,
            keys,
            moved,
            fits: self.weighed.fits(&chords, &keys, moved, self.age),
            begins: 0.0,
        });
        self.heard = true;
        self.go_over();
        self.tell()
    }

    /// Another song began `ago` seconds back: nothing is believed but what
    /// has been heard since.
    pub fn begin_song(&mut self, ago: f32) {
        let of_it = ((ago / STEP).round() as usize).min(self.steps.len());
        self.steps.drain(..self.steps.len() - of_it);
        // (The net's word builds up from where the song began.)
        for (i, step) in self.steps.iter_mut().enumerate() {
            let age = (i + 1) as f32 * STEP;
            step.moved *= (i > 0) as u32 as f32;
            step.fits = self.weighed.fits(&step.chords, &step.keys, step.moved, age);
        }
        self.song = of_it as f32 * STEP;
        self.age = self.song;
        self.base = Believed::open(&self.weighed);
        for i in 0..of_it.saturating_sub(AGAIN) {
            self.weighed.turn(&mut self.base, &self.steps[i]);
        }
        self.known = false;
        self.go_over();
        if of_it > 0 {
            self.key = self.likeliest();
        }
    }

    /// The last `AGAIN` steps once more, with the form net's word on where
    /// among them a part began.
    fn go_over(&mut self) {
        let mut believed = self.base.clone();
        let newest = self.steps.len();
        for i in newest.saturating_sub(AGAIN)..newest {
            // (It tells half seconds, two steps each.)
            self.steps[i].begins = 0.5 * self.ago[(newest - 1 - i) / 2];
            self.weighed.turn(&mut believed, &self.steps[i]);
        }
        self.belief = believed.songs_key();
    }

    fn likeliest(&self) -> usize {
        (0..KEYS)
            .max_by(|&a, &b| self.likely(a).total_cmp(&self.likely(b)))
            .unwrap_or(self.key)
    }

    /// Tells another key, if it is time to.
    fn tell(&mut self) -> Option<Change> {
        let kinds = self.belief.map(|of| of.iter().sum::<f32>());
        let told: f32 = kinds.iter().zip(&KINDS).map(|(p, kind)| p * kind.told).sum();
        let left: f32 = kinds.iter().zip(&KINDS).map(|(p, kind)| p * kind.left).sum();
        let (before, best) = (self.key, self.likeliest());
        if self.known {
            if best == before || self.likely(best) <= told || self.likely(before) >= left {
                return None;
            }
            self.key = best;
        } else {
            if self.likely(best) > self.likely(before) + LEAD {
                self.key = best;
            }
            if self.sure() <= told {
                return None;
            }
            self.known = true;
            return Some(Change {
                before,
                ago: self.song,
                first: true,
            });
        }
        // When it began: where what has been heard since speaks for it most.
        let (mut lead, mut most, mut began) = (0.0f32, 0.0f32, 1);
        for (i, step) in self.steps.iter().rev().enumerate() {
            let better = |fits: &[f32; KEYS]| (fits[best].max(1e-9) / fits[before].max(1e-9)).ln();
            lead += kinds
                .iter()
                .zip(&step.fits.all)
                .map(|(p, fits)| p * better(fits))
                .sum::<f32>();
            if lead > most {
                (most, began) = (lead, i + 1);
            }
        }
        Some(Change {
            before,
            ago: began as f32 * STEP,
            first: false,
        })
    }
}

impl Weighed {
    /// How well a step's `chords` and the net's word on the `keys` go with
    /// each key in each kind of song, where the part has gone on for `age`
    /// seconds: 1 for what they go with best.
    fn fits(&self, chords: &[f32; KEYS], keys: &[f32; KEYS], moved: f32, age: f32) -> Fits {
        let word = keys.map(|p| (p + LEAST).ln());
        let most = word.iter().cloned().fold(f32::MIN, f32::max);
        let ramp = (age / RAMP).min(1.0);
        let sounding: f32 = chords.iter().sum();
        let seconds = STEP + ARRIVAL * moved;
        let nats: Belief = std::array::from_fn(|kind| {
            let Kind {
                chord,
                word: w,
                against,
                ..
            } = KINDS[kind];
            // (Where a chord counts less, it is by as much as it would
            // usually count for: the kind itself is no likelier for it.)
            let (says, surprise) = (&self.says[kind], &self.surprise[kind]);
            std::array::from_fn(|key| {
                let says: f32 = chords.iter().zip(&says[key]).map(|(p, s)| p * s).sum();
                seconds * (chord * says - (FULL - chord) * surprise[key / 12] * sounding)
                    + STEP * (w * ramp * (word[key] - most) - against)
            })
        });
        let best = nats.iter().flatten().cloned().fold(f32::MIN, f32::max);
        let parted = |share: f32| std::array::from_fn(|kind| nats[kind + 1].map(|n| (share * (n - best)).exp()));
        Fits {
            all: nats.map(|of| of.map(|n| (n - best).exp())),
            part: parted(OF_THE_PART),
            song: parted(1.0 - OF_THE_PART),
        }
    }

    /// What is believed a step later.
    fn turn(&self, believed: &mut Believed, step: &Step) {
        let mut next = Believed {
            moves: [0.0; KEYS],
            stays: [[[0.0; KEYS]; KEYS]; STAY],
        };
        // Where the song takes up a new key with a part.
        let changes = ANYWHERE + KINDS[0].at_part * step.begins;
        for (&p, to) in believed.moves.iter().zip(&self.moves) {
            for (n, m) in next.moves.iter_mut().zip(to) {
                *n += p * changes * m;
            }
        }
        for (n, p) in next.moves.iter_mut().zip(&believed.moves) {
            *n += p * (1.0 - changes);
        }
        // Where it stays in its own, each part leans to one of its own choice.
        // (And where the song's key does change, the part is in the new one.)
        let leans_anew = (ANYWHERE + step.begins).min(1.0);
        for (kind, (song, next)) in believed.stays.iter().zip(&mut next.stays).enumerate() {
            let changes = ANYWHERE + KINDS[kind + 1].at_part * step.begins;
            let (goes_on, anew) = ((1.0 - changes) * (1.0 - leans_anew), (1.0 - changes) * leans_anew);
            for (key, parts) in song.iter().enumerate() {
                let p: f32 = parts.iter().sum();
                for (to, turns) in self.turns[key].iter().enumerate() {
                    next[to][to] += p * changes * turns;
                }
                for ((n, was), leans) in next[key].iter_mut().zip(parts).zip(&self.leans[key]) {
                    *n += was * goes_on + p * anew * leans;
                }
            }
        }
        // The song may be of another kind after all: in the same key, and where
        // it takes up new ones, in the part's.
        let another = OTHER_KIND / STAY as f32;
        let mut all = 0.0;
        believed.moves = next.moves.map(|p| p * (1.0 - OTHER_KIND));
        for key in 0..KEYS {
            for part in 0..KEYS {
                let any: f32 = next.stays.iter().map(|song| song[key][part]).sum();
                believed.moves[part] += any * another;
                let moves = if key == part { next.moves[key] } else { 0.0 };
                for (kind, next) in next.stays.iter().enumerate() {
                    let own = next[key][part];
                    let p = own * (1.0 - OTHER_KIND) + (any - own + moves) * another;
                    let p = p * step.fits.part[kind][part] * step.fits.song[kind][key];
                    believed.stays[kind][key][part] = p;
                    all += p;
                }
            }
        }
        for (p, fits) in believed.moves.iter_mut().zip(&step.fits.all[0]) {
            *p *= fits;
            all += *p;
        }
        let all = all.max(1e-30);
        believed.moves.iter_mut().for_each(|p| *p /= all);
        believed.stays.iter_mut().flatten().flatten().for_each(|p| *p /= all);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The form net's word that the part began `seconds` ago, or long ago.
    fn part(seconds: f32) -> [f32; SINCE + 1] {
        let mut ago = [0.0; SINCE + 1];
        ago[((seconds * 2.0) as usize).min(SINCE)] = 1.0;
        ago
    }

    /// Plays chords of two seconds each, the net naming no key, in parts that
    /// began when `part_from` says (seconds before the first of them).
    /// Returns when each change was told (seconds from the first chord).
    fn play(belief: &mut KeyBelief, chords: &[usize], part_from: f32) -> Vec<(f32, usize, Change)> {
        let mut told = Vec::new();
        for look in 0..chords.len() * 40 {
            let mut heard = [0.0; KEYS];
            heard[chords[look / 40]] = 0.97;
            let at = (look + 1) as f32 / 20.0;
            if let Some(change) = belief.hear(&heard, &[0.04; KEYS], Some(&part(part_from + at))) {
                told.push((at, belief.key, change));
            }
        }
        told
    }

    /// I IV V I ii V I vi, in the key of `tonic`.
    fn plain(tonic: usize) -> Vec<usize> {
        [0, 5, 7, 0, 14, 7, 0, 21]
            .iter()
            .map(|c| (c + tonic) % 12 + c / 12 * 12)
            .collect()
    }

    #[test]
    fn a_belief_is_whole() {
        for table in [&BORROWS, &KEEPS] {
            for shares in table {
                assert!((shares.iter().sum::<f32>() - 1.0).abs() < 1e-3);
                assert!(shares.iter().all(|&p| p > 0.0));
            }
        }
        let weighed = Weighed::new();
        for goes in [&weighed.moves, &weighed.turns, &weighed.leans] {
            for (key, from) in goes.iter().enumerate() {
                assert!((from.iter().sum::<f32>() - 1.0).abs() < 1e-3, "from {key}: {from:?}");
            }
        }
        // (Another key is another one; and a part leans to the song's own
        // more than to all others.)
        assert!((0..KEYS).all(|key| weighed.moves[key][key] == 0.0 && weighed.turns[key][key] == 0.0));
        assert!((0..KEYS).all(|key| weighed.leans[key][key] > 0.5));
        let mut belief = KeyBelief::new();
        play(&mut belief, &plain(0), 0.0);
        let all: f32 = belief.belief.iter().flatten().sum();
        assert!((all - 1.0).abs() < 1e-4, "{all}");
    }

    #[test]
    fn a_song_that_keeps_to_its_scale_changes_key_at_once() {
        let mut belief = KeyBelief::new();
        for i in 0..3 {
            play(&mut belief, &plain(0), i as f32 * 16.0);
        }
        assert_eq!((belief.key, belief.known), (0, true));
        // A new part, in E flat: told within eight seconds, and dated back
        // to where it began.
        let told = play(&mut belief, &plain(3), 0.0);
        assert_eq!(told.len(), 1, "told once");
        let (at, key, change) = &told[0];
        assert_eq!((*key, change.before, change.first), (3, 0, false));
        assert!(*at <= 8.0, "told at {at} s");
        assert!((at - change.ago).abs() < 1.0, "began {} s before {at}", change.ago);
    }

    #[test]
    fn a_part_that_leans_elsewhere_is_no_change_of_key() {
        // Verses in C, and between them parts that are in F by their own
        // chords: the song stays in C.
        let mut belief = KeyBelief::new();
        play(&mut belief, &plain(0), 0.0);
        for (i, tonic) in [0, 0, 5, 0, 5, 0].into_iter().enumerate() {
            let told = play(&mut belief, &plain(tonic), 0.0);
            assert!(told.is_empty(), "another key told in part {i}");
        }
        assert_eq!((belief.key, belief.known), (0, true));
        assert!(belief.sure() > 0.8, "sure {}", belief.sure());
        // Then it goes up to D, and stays: the song's key has changed, and is
        // told once, dated back to where it did.
        let mut told = Vec::new();
        for i in 0..4 {
            let part = play(&mut belief, &plain(2), 0.0);
            told.extend(
                part.into_iter()
                    .map(|(at, key, change)| (at + i as f32 * 16.0, key, change)),
            );
        }
        assert_eq!(told.len(), 1, "told once");
        let (at, key, change) = &told[0];
        assert_eq!((*key, change.before, change.first), (2, 0, false));
        assert!((at - change.ago).abs() < 1.0, "began {} s before {at}", change.ago);
    }

    #[test]
    fn a_borrowed_chord_is_no_change_of_key() {
        // I bVII IV I, and I III IV iv: chords from outside the scale, again
        // and again.
        let mut belief = KeyBelief::new();
        play(&mut belief, &plain(0), 0.0);
        for i in 1..7 {
            let told = play(&mut belief, &[0, 10, 5, 0, 0, 4, 5, 17], i as f32 * 16.0);
            assert!(told.is_empty(), "another key told in round {i}");
        }
        assert_eq!(belief.key, 0);
        assert!(belief.sure() > 0.8, "sure {}", belief.sure());
        let borrows: f32 = belief.belief[2].iter().sum();
        assert!(borrows > 0.9, "a song that borrows, and no other kind: {borrows}");
    }

    #[test]
    fn a_song_told_late_is_believed_from_its_start() {
        // One hears a song after another and is told six seconds in; the
        // other hears that song alone.
        let (mut one, mut other) = (KeyBelief::new(), KeyBelief::new());
        for i in 0..3 {
            play(&mut one, &plain(7), i as f32 * 16.0);
        }
        let song = plain(2);
        play(&mut one, &song[..3], 0.0);
        one.begin_song(6.0);
        play(&mut other, &song[..3], 0.0);
        assert_eq!(one.key, other.key);
        for (a, b) in one.belief.iter().flatten().zip(other.belief.iter().flatten()) {
            assert!((a - b).abs() < 0.02, "{a} and {b}");
        }
        // And from there on they go the same way.
        play(&mut one, &song[3..], 6.0);
        play(&mut other, &song[3..], 6.0);
        assert_eq!((one.key, one.known), (2, true));
        assert!((one.sure() - other.sure()).abs() < 0.02);
    }

    #[test]
    fn with_nothing_played_the_belief_stands() {
        let mut belief = KeyBelief::new();
        for i in 0..3 {
            play(&mut belief, &plain(5), i as f32 * 16.0);
        }
        let sure = belief.sure();
        // Drums alone for a minute: no chord, and no word on the key.
        for _ in 0..1200 {
            assert!(belief.hear(&[0.0; KEYS], &[0.0; KEYS], Some(&part(60.0))).is_none());
        }
        assert_eq!(belief.key, 5);
        assert!(belief.sure() > sure - 0.1, "{} after {sure}", belief.sure());
    }
}
