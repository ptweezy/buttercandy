//! The chord that is sounding, and the key the music is in.
//!
//! The analyzer already knows how strongly each of the twelve pitch classes
//! sounds (chroma) and which note the bass is playing. A chord is a few pitch
//! classes heard together: the one named here is the major or minor triad
//! whose notes best account for the chroma, with the bass note as the
//! deciding vote. (An A minor seventh holds every note of C major as well as
//! of A minor; it is the A in the bass that makes it A minor.) The key is the
//! one believed from what the harmony net has heard (key.rs). Until the net
//! has heard something, it is the scale that best accounts for the chroma of
//! the last half minute or so, by the Krumhansl-Kessler profiles: how
//! strongly listeners hear each note of a scale as belonging to it. Either
//! is followed song by song: it starts over when another song begins, and
//! stands still while no music plays.

use super::form::SINCE;
use super::key::KeyBelief;

/// A major or minor triad, or a key: its root (0 is C, 1 C#, up to 11, B)
/// and whether it is minor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Chord {
    pub root: u8,
    pub minor: bool,
}

impl Chord {
    pub(super) fn of(index: usize) -> Self {
        Self {
            root: (index % 12) as u8,
            minor: index >= 12,
        }
    }

    pub(super) fn index(self) -> usize {
        self.root as usize + if self.minor { 12 } else { 0 }
    }

    /// The pitch classes of the triad: root, third, fifth.
    pub fn notes(self) -> [u8; 3] {
        let third = if self.minor { 3 } else { 4 };
        [self.root, (self.root + third) % 12, (self.root + 7) % 12]
    }

    /// Its name, as a musician writes it: "C", "F#m".
    pub fn name(self) -> String {
        const NAMES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
        format!(
            "{}{}",
            NAMES[self.root as usize % 12],
            if self.minor { "m" } else { "" }
        )
    }
}

/// What the harmony net's word counts for (see `Harmony::advise`): a chord
/// it is sure of gains this much on its fit to the notes (which is 1 at
/// the most), and a key this much on its fit to the half minute's notes.
/// The net tells real chords far better than the fit does, so its word
/// on the chord counts for several times the fit.
const WORD: f32 = 3.0;
const KEY_WORD: f32 = 0.3;
/// How long each chord's fit takes to follow what is heard (in seconds),
/// by how much another chord has to fit better than the one told, and
/// for how long (in seconds), before it is told instead: with the net's
/// word, and on the fit alone. The net's word is steady from look to
/// look, so it is followed fast, and a chord gives way at once, but only
/// to one the net is plainly surer of; the fit alone flickers, and is
/// waited on. (Measured on real songs, the first tells more chords right
/// and changes chord less often than the second did. Waiting 0.05 s on
/// the net's word too told every change that much later; asked to be
/// surer instead, 1.1 for 0.9, it changes no more often and has the chord
/// right 81.0% of the time for 79.8, as a computer plays the songs and as
/// they sound in a living room.)
const ADVISED: [f32; 3] = [0.05, 1.1, 0.0];
const ALONE: [f32; 3] = [0.2, 0.02, 0.15];

/// How strongly listeners hear each degree of a major and a minor scale as
/// belonging to its key (Krumhansl and Kessler, 1982), from the tonic up.
const MAJOR: [f32; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
const MINOR: [f32; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];

/// Whether the key shown (`key`, `key_sure`: what the presets and the
/// readout are given) is the key heard song by song (`song_key`), rather than
/// the key followed through all the music.
const KEYS_BY_SONG: bool = true;
/// Whether the key told is the one believed (key.rs), as soon as the harmony
/// net has said what sounds, rather than the one the notes of the last while
/// fit best.
const BY_BELIEF: bool = true;
/// How sure of a song's key the app has to be for it to be known, where it is
/// told by its notes.
const KNOWN: f32 = 0.3;
/// How far back the notes a key is found in are remembered (seconds), and
/// how much better than the key told another has to fit them to lead it.
const MEMORY: f32 = 20.0;
const LEAD: f32 = 0.03;
/// After a song that began with no silence before it, how long the harmony
/// net's word on the key takes to count in full (seconds): it hears the
/// last 25 seconds, so for a while it still hears the song before.
const RAMP: f32 = 20.0;
/// How long what a key is found in is kept, moment by moment, and how long
/// a moment is (seconds): another song is told some time after it began, and
/// its key is found in all that was heard of it.
const KEPT: f64 = 20.0;
const MOMENT: f32 = 0.05;
/// How far the harmony net's teaching softens the chord and the key marked
/// (teach/teach_chords.py): it is taught to be this much less than certain,
/// with that much shared out among all it can answer. So it says less than
/// it holds, by as much, and `hear_net` takes that out again.
const SOFTENED: f32 = 0.05;

pub struct Harmony {
    /// The chord sounding: the last one heard, while nothing is.
    pub chord: Chord,
    /// The chord before it.
    pub before: Chord,
    /// How sure, 0..1: high while a clear triad sounds, falling away to 0
    /// under drums alone.
    pub sure: f32,
    /// How much the chord named is to be believed, 0..1: how likely the
    /// harmony net holds it to be, of all 24 chords and none, while a tune
    /// sounds. With no net, `sure`.
    pub belief: f32,
    /// Seconds since the chord last changed: since its notes took over from
    /// the last one's, which is a moment before that could be told.
    pub held: f32,
    /// On the frame a change is told, how many seconds ago it happened.
    pub changed: Option<f32>,
    /// The key shown, as a chord on its tonic, and how sure, 0..1: the
    /// song's (see `KEYS_BY_SONG`).
    pub key: Chord,
    pub key_sure: f32,
    /// The key heard song by song, and how sure, 0..1: it starts over when
    /// another song begins, and stands still while no music plays.
    pub song_key: Chord,
    pub song_key_sure: f32,
    /// How far the notes of the song's last while keep to one key, 0..1,
    /// whichever it is: how much of a home there is for the harmony to pull
    /// toward.
    pub in_key: f32,
    /// Seconds since the key shown last changed (infinite before a first
    /// change), which it does a while after the music has; the last key known
    /// before it, if one was; and the step from that in semitones, -5..6 (0
    /// where it was another song's).
    pub key_age: f32,
    pub key_before: Option<Chord>,
    pub key_step: i8,
    /// The pitch class of the bass note sounding, if one is.
    pub bass: Option<u8>,
    /// Whether music was arriving when last told (`update`).
    pub music: bool,
    /// The harmony net's whole answer to the last look (`hear_net`): how
    /// likely each chord is and none (the 25th), each key and none, each
    /// pitch class sounding, and each bass note and none (the 13th).
    pub chords_heard: [f32; 25],
    pub keys_heard: [f32; 25],
    pub notes_heard: [f32; 12],
    pub bass_heard: [f32; 13],

    /// Each chord's fit lately, and a rival chord with how long it has fit
    /// better than the one sounding.
    fit: [f32; 24],
    rival: (usize, f32),
    /// What the harmony net makes of the music just now (see `advise`):
    /// how likely each chord is, and each key.
    told: [f32; 24],
    told_keys: [f32; 24],
    advised: bool,
    /// The net's answer last heard whole (`hear_net`), as it gave it.
    answer: Vec<f32>,
    /// The bass note last made out, and how long ago.
    bass_was: (u8, f32),
    /// The last two seconds: when (by `clock`), the chroma, and the bass
    /// note with how much it counted. To find when a change began.
    clock: f64,
    past: std::collections::VecDeque<(f64, [f32; 12], Option<u8>, f32)>,
    /// The key followed through all the music (only where it is shown), and
    /// the key heard song by song.
    through: KeyTrack,
    by_song: KeyTrack,
    /// Whether the key shown is the one heard song by song.
    keys_by_song: bool,
    /// The key as a belief (key.rs), through all the music and song by song,
    /// and whether the key told is the one believed.
    believed: KeyBelief,
    believed_by_song: KeyBelief,
    by_belief: bool,
    /// The last key shown that was known, and whether in this song.
    known: Option<(Chord, bool)>,
    /// Of the key heard song by song: how long ago the song began (seconds);
    /// and whether the net's word on the key builds up from its start.
    since_song: f32,
    ramp: bool,
    /// What its key was found in lately (`KEPT` seconds of music), and the
    /// moment under way.
    lately: std::collections::VecDeque<Moment>,
    moment: Moment,
}

/// What a key is found in, summed up over a moment of music: when it ended
/// (by the harmony's clock) and how long it lasted, the chroma, how much of
/// a tune there was (0..1), and the net's word on each key.
#[derive(Clone, Default)]
struct Moment {
    at: f64,
    dt: f32,
    chroma: [f32; 12],
    tuned: f32,
    keys: [f32; 24],
}

/// A key followed through the music: the chroma over the last half minute
/// or so, each key's fit to it, a rival key with how long it has fit better
/// than the one told, the key told with how sure, and whether one has been
/// known since the track began. Where one was known when the track began
/// again, it `stands` until one is known again; `heard` is how long there has
/// been a tune since (seconds).
struct KeyTrack {
    key: Chord,
    sure: f32,
    known: bool,
    stands: bool,
    heard: f32,
    long: [f32; 12],
    keys: [f32; 24],
    rival: (usize, f32),
}

impl Harmony {
    pub fn new() -> Self {
        // (A test may show the key heard song by song.)
        #[cfg(test)]
        let keys_by_song = std::env::var("BUTTERCANDY_KEYS_BY_SONG").map_or(KEYS_BY_SONG, |v| v != "0");
        #[cfg(test)]
        let by_belief = std::env::var("BUTTERCANDY_KEY_BELIEF").map_or(BY_BELIEF, |v| v != "0");
        #[cfg(not(test))]
        let (keys_by_song, by_belief) = (KEYS_BY_SONG, BY_BELIEF);
        Self {
            chord: Chord::default(),
            before: Chord::default(),
            sure: 0.0,
            belief: 0.0,
            held: 0.0,
            changed: None,
            key: Chord::default(),
            key_sure: 0.0,
            song_key: Chord::default(),
            song_key_sure: 0.0,
            in_key: 0.0,
            key_age: f32::INFINITY,
            key_before: None,
            key_step: 0,
            bass: None,
            music: false,
            chords_heard: [0.0; 25],
            keys_heard: [0.0; 25],
            notes_heard: [0.0; 12],
            bass_heard: [0.0; 13],
            fit: [0.0; 24],
            rival: (0, 0.0),
            told: [0.0; 24],
            told_keys: [0.0; 24],
            advised: false,
            answer: Vec::new(),
            bass_was: (0, 10.0),
            clock: 0.0,
            past: std::collections::VecDeque::with_capacity(512),
            through: KeyTrack::new(),
            by_song: KeyTrack::new(),
            keys_by_song,
            believed: KeyBelief::new(),
            believed_by_song: KeyBelief::new(),
            by_belief,
            known: None,
            since_song: 0.0,
            ramp: false,
            lately: std::collections::VecDeque::with_capacity((KEPT / MOMENT as f64) as usize + 1),
            moment: Moment::default(),
        }
    }

    /// The harmony net's whole answer to a look (`chords.bin`, as
    /// `Analysis::chord_answer` keeps it): the 12 pitch classes sounding,
    /// the bass note of 12 or none, the chord of 24 or none, and the key of
    /// 24 or none. Only kept: the chords and keys it weighs come by
    /// `advise`, as they always did. Whether it is another answer than the
    /// last.
    pub fn hear_net(&mut self, out: &[f32]) -> bool {
        if out.len() < 75 || out == self.answer.as_slice() {
            return false;
        }
        self.answer.clear();
        self.answer.extend_from_slice(out);
        let likely = |of: &[f32], softened: f32, into: &mut [f32]| {
            let most = of.iter().cloned().fold(f32::MIN, f32::max);
            let all: f32 = of.iter().map(|x| (x - most).exp()).sum();
            let shared = softened / of.len() as f32;
            for (p, x) in into.iter_mut().zip(of) {
                *p = (((x - most).exp() / all - shared) / (1.0 - softened)).clamp(0.0, 1.0);
            }
        };
        likely(&out[25..50], SOFTENED, &mut self.chords_heard);
        likely(&out[50..75], SOFTENED, &mut self.keys_heard);
        likely(&out[12..25], 0.0, &mut self.bass_heard);
        for (p, x) in self.notes_heard.iter_mut().zip(&out[..12]) {
            *p = 1.0 / (1.0 + (-x).exp());
        }
        true
    }

    /// Whether the harmony net has answered anything yet.
    pub fn answered(&self) -> bool {
        !self.answer.is_empty()
    }

    /// Another song began `ago` seconds back: the key heard song by song
    /// starts over, with what has been heard since. Where the song began
    /// with no silence before it, the harmony net's word on the key builds up
    /// over its first `RAMP` seconds (`ramp`).
    pub fn begin_song(&mut self, ago: f32, ramp: bool) {
        if let Some((_, in_this_song)) = &mut self.known {
            *in_this_song = false;
        }
        self.by_song.begin_again();
        self.believed_by_song.begin_song(ago);
        (self.since_song, self.ramp) = (0.0, ramp);
        let from = self.clock - ago as f64;
        let lately = std::mem::take(&mut self.lately);
        for moment in lately.iter().filter(|m| m.at - m.dt as f64 >= from) {
            self.since_song = (moment.at - from) as f32;
            self.hear_song(moment, KEY_WORD);
        }
        self.lately = lately;
        self.since_song = ago;
    }

    /// Take the harmony net's word (chords.bin: a net taught on pieces
    /// whose notes are known): how likely each chord is just now, and each
    /// key, each 0..1 and in this file's order of chords. It is weighed in
    /// with how well each chord fits the notes heard; with nothing told,
    /// the fit alone decides.
    pub fn advise(&mut self, chords: &[f32; 24], keys: &[f32; 24]) {
        (self.told, self.told_keys, self.advised) = (*chords, *keys, true);
    }

    /// Advance by `dt` seconds. `chroma` is the pitch classes now (with what
    /// all twelve share taken out), `voiced` how much pitched sound there is
    /// (0..1), `bass_hz` the pitch of the bass note sounding (0 if none),
    /// `bassline` how much held bass there is (0..1), and `music` whether
    /// music is arriving (not nothing, nor a silence): the key heard song
    /// by song stands still without it.
    pub fn update(&mut self, chroma: &[f32; 12], voiced: f32, bass_hz: f32, bassline: f32, dt: f32, music: bool) {
        self.music = music;
        let [settle, margin, hold] = if self.advised { ADVISED } else { ALONE };
        // (A test may try other weights and paces.)
        #[cfg(test)]
        let (word, key_word, settle, margin, hold) = {
            let tried = |name: &str, usual: f32| std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(usual);
            (
                tried("BUTTERCANDY_CHORD_WORD", WORD),
                tried("BUTTERCANDY_KEY_WORD", KEY_WORD),
                tried("BUTTERCANDY_CHORD_SETTLE", settle),
                tried("BUTTERCANDY_CHORD_MARGIN", margin),
                tried("BUTTERCANDY_CHORD_HOLD", hold),
            )
        };
        #[cfg(not(test))]
        let (word, key_word) = (WORD, KEY_WORD);
        self.held += dt;
        self.clock += dt as f64;
        self.changed = None;

        // ---- the bass note -------------------------------------------------------
        // Made out from its overtones, which a frame now and then misses: the
        // last one counts for a quarter of a second.
        if bass_hz > 0.0 && bassline > 0.15 {
            let midi = 69.0 + 12.0 * (bass_hz / 440.0).log2();
            self.bass_was = ((midi.round() as i32).rem_euclid(12) as u8, 0.0);
        } else {
            self.bass_was.1 += dt;
        }
        self.bass = (self.bass_was.1 < 0.25).then_some(self.bass_was.0);
        let bass_weight = smoothstep(0.15, 0.6, bassline);
        while self.past.front().is_some_and(|p| self.clock - p.0 > 2.0) || self.past.len() >= 512 {
            self.past.pop_front();
        }
        self.past.push_back((self.clock, *chroma, self.bass, bass_weight));

        // ---- the chord -----------------------------------------------------------
        let norm = chroma.iter().map(|c| c * c).sum::<f32>().sqrt();
        // With no tune to speak of (drums alone) there is no chord to hear:
        // the last one stands, less and less surely.
        let tuned = smoothstep(0.05, 0.3, voiced) * smoothstep(0.05, 0.25, norm);
        if tuned > 0.0 {
            let pull = 1.0 - (-dt * tuned / settle).exp();
            for (i, fit) in self.fit.iter_mut().enumerate() {
                let f = fitness(Chord::of(i), chroma, self.bass, bass_weight) + word * self.told[i];
                *fit += (f - *fit) * pull;
            }
            let now = self.chord.index();
            let best = (0..24)
                .max_by(|&a, &b| self.fit[a].total_cmp(&self.fit[b]))
                .unwrap_or(now);
            if best != now && self.fit[best] > self.fit[now] + margin {
                if self.rival.0 != best {
                    self.rival = (best, 0.0);
                }
                self.rival.1 += dt * tuned;
                if self.rival.1 > hold {
                    let (old, new) = (self.chord, Chord::of(best));
                    // When it began: as far back as the new chord has fitted
                    // what was heard better than the old one did.
                    let mut began = self.clock;
                    for &(at, c, bass, weight) in self.past.iter().rev() {
                        if fitness(new, &c, bass, weight) < fitness(old, &c, bass, weight) {
                            break;
                        }
                        began = at;
                    }
                    self.before = old;
                    self.chord = new;
                    self.held = (self.clock - began) as f32;
                    self.changed = Some(self.held);
                    self.rival.1 = 0.0;
                }
            } else {
                self.rival.1 = 0.0;
            }
        }
        let clear = smoothstep(0.55, 0.85, self.fit[self.chord.index()]) * tuned;
        let rate = if clear > self.sure { 6.0 } else { 1.5 };
        self.sure += (clear - self.sure) * (1.0 - (-dt * rate).exp());
        // (The belief follows as `sure` does: what the net holds of the
        // chord named, while a tune sounds.)
        if self.answer.is_empty() {
            self.belief = self.sure;
        } else {
            let likely = self.chords_heard[self.chord.index()] * tuned;
            let rate = if likely > self.belief { 6.0 } else { 1.5 };
            self.belief += (likely - self.belief) * (1.0 - (-dt * rate).exp());
        }

        // ---- the key -------------------------------------------------------------
        // Through all the music, as it always was.
        if !self.keys_by_song {
            self.through.follow(chroma, tuned, key_word, &self.told_keys, dt);
        }
        // And song by song, while music plays: after a song that began with
        // no silence before it, the net's word builds up over its first
        // `RAMP` seconds.
        self.since_song += dt;
        self.key_age += dt;
        if music {
            let heard = Moment {
                at: self.clock,
                dt,
                chroma: *chroma,
                tuned,
                keys: self.told_keys,
            };
            self.hear_song(&heard, key_word);
            self.keep(&heard);
        }
        self.tell_key();
    }

    /// Follows the key as it is believed, by a look the harmony net has just
    /// answered (`hear_net`), with the form net's word on how long ago the
    /// part playing began (`form::Said::ago`), if there is one.
    pub fn hear_key(&mut self, ago: Option<&[f32; SINCE + 1]>) {
        if !self.music {
            return;
        }
        let (chords, keys) = (&self.chords_heard[..24], &self.keys_heard[..24]);
        if !self.keys_by_song {
            self.believed.hear(chords, keys, ago);
        }
        self.believed_by_song.hear(chords, keys, ago);
        self.tell_key();
    }

    /// Tells the key, of the ways it is followed, and whether it has changed.
    fn tell_key(&mut self) {
        let [by_song, through] = if self.by_belief && self.believed_by_song.heard {
            [&self.believed_by_song, &self.believed].map(|b| (Chord::of(b.key), b.sure(), b.known))
        } else {
            [&self.by_song, &self.through].map(|t| (t.key, t.sure, t.known))
        };
        (self.song_key, self.song_key_sure, _) = by_song;
        self.in_key = self.by_song.sure;
        let (key, sure, known) = if self.keys_by_song { by_song } else { through };
        if key != self.key {
            self.key_age = 0.0;
            (self.key_before, self.key_step) = match self.known {
                Some((before, true)) => (Some(before), step(before, key)),
                Some((before, false)) => (Some(before), 0),
                None => (None, 0),
            };
        }
        (self.key, self.key_sure) = (key, sure);
        if known {
            self.known = Some((key, true));
        }
    }

    /// Finds the song's key in a moment more of it, the net's word on each
    /// key weighing `key_word` at the most: after a song that began with no
    /// silence before it, it builds up over its first `RAMP` seconds.
    fn hear_song(&mut self, heard: &Moment, key_word: f32) {
        let ramp = if self.ramp {
            (self.since_song / RAMP).min(1.0)
        } else {
            1.0
        };
        self.by_song
            .follow(&heard.chroma, heard.tuned, key_word * ramp, &heard.keys, heard.dt);
    }

    /// Keeps what a key is found in, a moment at a time, for a song that is
    /// told some time after it began.
    fn keep(&mut self, heard: &Moment) {
        let m = &mut self.moment;
        let (before, now) = (m.tuned * m.dt, heard.tuned * heard.dt);
        let tune = (before + now).max(1e-9);
        for (c, h) in m.chroma.iter_mut().zip(&heard.chroma) {
            *c = (*c * before + h * now) / tune;
        }
        (m.at, m.dt, m.keys) = (heard.at, m.dt + heard.dt, heard.keys);
        m.tuned = (before + now) / m.dt.max(1e-9);
        if m.dt < MOMENT - 1e-4 {
            return;
        }
        while self.lately.front().is_some_and(|m| self.clock - m.at > KEPT)
            || self.lately.len() == self.lately.capacity()
        {
            self.lately.pop_front();
        }
        self.lately.push_back(std::mem::take(&mut self.moment));
    }
}

impl KeyTrack {
    fn new() -> Self {
        Self {
            key: Chord::default(),
            sure: 0.0,
            known: false,
            stands: false,
            heard: 0.0,
            long: [0.0; 12],
            keys: [0.0; 24],
            rival: (0, 0.0),
        }
    }

    /// As if no music had been heard: the key told stays, unsure, until
    /// another is.
    fn begin_again(&mut self) {
        self.stands |= self.known;
        (self.sure, self.known, self.heard) = (0.0, false, 0.0);
        self.long = [0.0; 12];
        self.keys = [0.0; 24];
        self.rival = (0, 0.0);
    }

    /// Follow the key by `dt` seconds more of `chroma` (`tuned`: how much
    /// of a tune there is, 0..1), with the net's word on each key
    /// (`told_keys`) weighing `key_word`.
    fn follow(&mut self, chroma: &[f32; 12], tuned: f32, key_word: f32, told_keys: &[f32; 24], dt: f32) {
        let pull = 1.0 - (-dt * tuned / MEMORY).exp();
        for (l, &c) in self.long.iter_mut().zip(chroma) {
            *l += (c - *l) * pull;
        }
        let mean = self.long.iter().sum::<f32>() / 12.0;
        if mean > 1e-3 {
            for (i, fit) in self.keys.iter_mut().enumerate() {
                let key = Chord::of(i);
                let profile = if key.minor { &MINOR } else { &MAJOR };
                *fit =
                    correlation(&self.long, |pc| profile[(pc + 12 - key.root as usize) % 12]) + key_word * told_keys[i];
            }
            let now = self.key.index();
            let best = (0..24)
                .max_by(|&a, &b| self.keys[a].total_cmp(&self.keys[b]))
                .unwrap_or(now);
            // How far a key has to lead. While one known before stands, a
            // lead counts only as far as there has been music to hear it
            // in: the first chords of a song fit several keys near to each
            // other about as well, and only a far one clearly better.
            self.heard += dt * tuned;
            let lead = if self.stands {
                LEAD / (1.0 - (-self.heard / MEMORY).exp())
            } else {
                LEAD
            };
            if best != now && self.keys[best] > self.keys[now] + lead {
                if self.rival.0 != best {
                    self.rival = (best, 0.0);
                }
                self.rival.1 += dt * tuned;
                // A new key has to hold for a while: a passing chord is not a
                // modulation. (Straight away, the first time, and where the
                // music has left the key told so far behind that nothing is
                // sure of it.)
                if self.rival.1 > 3.0 || self.sure < 0.05 {
                    self.key = Chord::of(best);
                    self.rival.1 = 0.0;
                }
            } else {
                self.rival.1 = 0.0;
            }
            let clear = smoothstep(0.5, 0.85, self.keys[self.key.index()]) * smoothstep(0.02, 0.1, mean);
            self.sure += (clear - self.sure) * (1.0 - (-dt / 2.0).exp());
            if self.sure >= KNOWN {
                (self.known, self.stands) = (true, false);
            }
        }
    }
}

/// How far a key steps from `from` to `to`, in semitones: -5..6.
fn step(from: Chord, to: Chord) -> i8 {
    let up = (to.root as i8 - from.root as i8).rem_euclid(12);
    if up > 6 { up - 12 } else { up }
}

impl Default for Harmony {
    fn default() -> Self {
        Self::new()
    }
}

/// How well `chord` accounts for `chroma`: the cosine between them, and a
/// little more when the bass plays its root (a little less when the bass
/// plays a note outside it), as far as the bass counts (`weight`, 0..1).
fn fitness(chord: Chord, chroma: &[f32; 12], bass: Option<u8>, weight: f32) -> f32 {
    let norm = chroma.iter().map(|c| c * c).sum::<f32>().sqrt().max(1e-6);
    let on: f32 = chord.notes().iter().map(|&n| chroma[n as usize]).sum();
    let mut f = on / (norm * 3f32.sqrt());
    if let Some(bass) = bass {
        f += weight
            * if bass == chord.root {
                0.12
            } else if chord.notes().contains(&bass) {
                0.03
            } else {
                -0.05
            };
    }
    f
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Pearson correlation between `v` and the profile `p` over the twelve
/// pitch classes.
fn correlation(v: &[f32; 12], p: impl Fn(usize) -> f32) -> f32 {
    let mv = v.iter().sum::<f32>() / 12.0;
    let mp = (0..12).map(&p).sum::<f32>() / 12.0;
    let (mut num, mut dv, mut dp) = (0.0, 0.0, 0.0);
    for (i, &x) in v.iter().enumerate() {
        let (a, b) = (x - mv, p(i) - mp);
        num += a * b;
        dv += a * a;
        dp += b * b;
    }
    num / (dv * dp).sqrt().max(1e-9)
}

#[cfg(test)]
mod tests {
    use super::super::analysis::Analysis;
    use super::super::ring::Tap;
    use super::*;

    /// Chroma holding these pitch classes, at these strengths.
    fn chroma(notes: &[(u8, f32)]) -> [f32; 12] {
        let mut c = [0.0; 12];
        for &(n, v) in notes {
            c[n as usize] = v;
        }
        c
    }

    fn hear(h: &mut Harmony, c: &[f32; 12], bass_hz: f32, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            h.update(c, 0.8, bass_hz, if bass_hz > 0.0 { 0.8 } else { 0.0 }, 1.0 / 60.0, true);
        }
    }

    #[test]
    fn a_triad_names_itself() {
        let mut h = Harmony::new();
        // E minor: E G B.
        hear(&mut h, &chroma(&[(4, 1.0), (7, 0.8), (11, 0.9)]), 0.0, 1.0);
        assert_eq!(h.chord, Chord { root: 4, minor: true }, "{}", h.chord.name());
        assert!(h.sure > 0.5, "sure {}", h.sure);
        // D major: D F# A.
        hear(&mut h, &chroma(&[(2, 1.0), (6, 0.8), (9, 0.9)]), 0.0, 1.0);
        assert_eq!(h.chord, Chord { root: 2, minor: false }, "{}", h.chord.name());
        assert_eq!(h.before, Chord { root: 4, minor: true });
    }

    #[test]
    fn the_bass_decides_between_chords_that_share_notes() {
        // A C E G: A minor seventh, or C major sixth.
        let am7 = chroma(&[(9, 1.0), (0, 1.0), (4, 1.0), (7, 1.0)]);
        let mut h = Harmony::new();
        hear(&mut h, &am7, 110.0, 1.0);
        assert_eq!(h.chord, Chord { root: 9, minor: true }, "{}", h.chord.name());
        hear(&mut h, &am7, 130.81, 1.0);
        assert_eq!(h.chord, Chord { root: 0, minor: false }, "{}", h.chord.name());
    }

    #[test]
    fn drums_alone_leave_the_chord_standing() {
        let mut h = Harmony::new();
        hear(&mut h, &chroma(&[(7, 1.0), (11, 0.8), (2, 0.9)]), 0.0, 1.0);
        let chord = h.chord;
        for _ in 0..120 {
            h.update(&chroma(&[(3, 0.1)]), 0.0, 0.0, 0.0, 1.0 / 60.0, true);
        }
        assert_eq!(h.chord, chord);
        assert!(h.sure < 0.3, "sure {}", h.sure);
    }

    #[test]
    fn a_progression_finds_its_key() {
        // I vi IV V in G: G, Em, C, D, round and round.
        let chords = [
            [(7, 1.0), (11, 0.8), (2, 0.9)],
            [(4, 1.0), (7, 0.8), (11, 0.9)],
            [(0, 1.0), (4, 0.8), (7, 0.9)],
            [(2, 1.0), (6, 0.8), (9, 0.9)],
        ];
        let mut h = Harmony::new();
        for _ in 0..8 {
            for c in &chords {
                hear(&mut h, &chroma(c), 0.0, 2.0);
            }
        }
        assert_eq!(h.key, Chord { root: 7, minor: false }, "{}", h.key.name());
        assert!(h.key_sure > 0.5, "sure {}", h.key_sure);
    }

    /// I vi IV V on `tonic` (major): two seconds a chord, `rounds` times.
    fn progression(h: &mut Harmony, tonic: u8, rounds: usize) {
        let triad = |root: u8, minor: bool| {
            let third = if minor { 3 } else { 4 };
            chroma(&[(root % 12, 1.0), ((root + third) % 12, 0.8), ((root + 7) % 12, 0.9)])
        };
        let chords = [
            triad(tonic, false),
            triad(tonic + 9, true),
            triad(tonic + 5, false),
            triad(tonic + 7, false),
        ];
        for _ in 0..rounds {
            for c in &chords {
                hear(h, c, 0.0, 2.0);
            }
        }
    }

    /// A harmony that shows the key heard song by song.
    fn song_by_song() -> Harmony {
        Harmony {
            keys_by_song: true,
            ..Harmony::new()
        }
    }

    #[test]
    fn a_lift_is_told_as_a_key_change() {
        let (c, d) = (Chord { root: 0, minor: false }, Chord { root: 2, minor: false });
        let mut h = song_by_song();
        progression(&mut h, 0, 8);
        assert_eq!(h.song_key, c, "{}", h.song_key.name());
        assert_eq!(h.key_step, 0);
        // The same, a whole step up.
        progression(&mut h, 2, 8);
        assert_eq!(h.song_key, d, "{}", h.song_key.name());
        assert_eq!(h.key_before, Some(c));
        assert_eq!(h.key_step, 2);
        // (It took the new key a while to win, in the 64 seconds of it.)
        assert!(h.key_age > 3.0 && h.key_age < 61.0, "age {}", h.key_age);
    }

    #[test]
    fn a_new_song_starts_the_key_again() {
        let (c, e_flat) = (Chord { root: 0, minor: false }, Chord { root: 3, minor: false });
        let mut h = song_by_song();
        progression(&mut h, 0, 8);
        assert!(h.song_key_sure > KNOWN, "sure {}", h.song_key_sure);
        h.begin_song(0.0, false);
        // I IV V I in E flat, a second a chord.
        for root in [3, 8, 10, 3] {
            hear(
                &mut h,
                &chroma(&[(root, 1.0), ((root + 4) % 12, 0.8), ((root + 7) % 12, 0.9)]),
                0.0,
                1.0,
            );
        }
        assert_eq!(h.song_key, e_flat, "{}", h.song_key.name());
        assert_eq!((h.key_before, h.key_step), (Some(c), 0));
        assert!(h.key == e_flat && h.key_age < 4.0, "{} {}", h.key.name(), h.key_age);
    }

    #[test]
    fn a_song_told_late_is_heard_from_its_start() {
        let (c, e_flat) = (Chord { root: 0, minor: false }, Chord { root: 3, minor: false });
        let mut h = song_by_song();
        progression(&mut h, 0, 8);
        // I IV V I in E flat, a second a chord, before the song is told.
        for root in [3, 8, 10, 3] {
            hear(
                &mut h,
                &chroma(&[(root, 1.0), ((root + 4) % 12, 0.8), ((root + 7) % 12, 0.9)]),
                0.0,
                1.0,
            );
        }
        assert_eq!(h.song_key, c, "{}", h.song_key.name());
        h.begin_song(4.0, false);
        hear(&mut h, &chroma(&[(3, 1.0), (7, 0.8), (10, 0.9)]), 0.0, 0.02);
        assert_eq!(h.song_key, e_flat, "{}", h.song_key.name());
        assert_eq!((h.key_before, h.key_step), (Some(c), 0));
        // The key shown has changed just now.
        assert!(h.key == e_flat && h.key_age < 0.1, "age {}", h.key_age);
    }

    #[test]
    fn a_few_chords_do_not_unseat_a_known_key() {
        let mut h = Harmony::new();
        progression(&mut h, 0, 8);
        let key = h.song_key;
        // A break is taken for a new song, and the same one goes on from
        // another chord: F, G, A minor and E minor, two seconds each.
        h.begin_song(0.0, false);
        for notes in [[5, 9, 0], [7, 11, 2], [9, 0, 4], [4, 7, 11]] {
            let chord = chroma(&[(notes[0], 1.0), (notes[1], 0.8), (notes[2], 0.9)]);
            for _ in 0..120 {
                h.update(&chord, 0.8, 0.0, 0.0, 1.0 / 60.0, true);
                assert_eq!(h.song_key, key, "{}", h.song_key.name());
            }
        }
        // And it is known again after a while, with no change of key told.
        progression(&mut h, 0, 2);
        assert!(h.song_key == key && h.song_key_sure > KNOWN && h.key_before.is_none());
    }

    #[test]
    fn the_key_stands_still_without_music() {
        let g = Chord { root: 7, minor: false };
        let mut h = Harmony::new();
        progression(&mut h, 7, 8);
        let sure = h.song_key_sure;
        for _ in 0..30 * 60 {
            h.update(
                &chroma(&[(1, 0.6), (5, 0.5), (8, 0.6)]),
                0.8,
                0.0,
                0.0,
                1.0 / 60.0,
                false,
            );
        }
        assert_eq!((h.song_key, h.song_key_sure), (g, sure));
    }

    #[test]
    fn a_change_of_the_key_believed_is_told_from_the_one_before() {
        // The harmony net is sure of every chord and names no key: I IV V I
        // ii V I vi on a tonic, two seconds each, in a part that began with
        // the first.
        let play = |h: &mut Harmony, tonic: usize| {
            for look in 0..8 * 40 {
                let chord = [0, 5, 7, 0, 14, 7, 0, 21][look / 40];
                let mut answer = [0.0; 75];
                answer[25 + (chord + tonic) % 12 + chord / 12 * 12] = 6.0;
                h.hear_net(&answer);
                h.update(&[0.1; 12], 0.8, 0.0, 0.0, 0.05, true);
                let ago: [f32; SINCE + 1] = std::array::from_fn(|i| (i == (look / 10).min(SINCE)) as u8 as f32);
                h.hear_key(Some(&ago));
            }
        };
        let major = |root: u8| Chord { root, minor: false };
        let mut h = song_by_song();
        h.by_belief = true;
        play(&mut h, 5);
        // A first key has none before it.
        assert_eq!((h.key, h.key_before, h.key_step), (major(5), None, 0));
        // Another song, in B flat: from F major, and no step.
        h.begin_song(0.0, true);
        play(&mut h, 10);
        assert_eq!((h.key, h.key_before, h.key_step), (major(10), Some(major(5)), 0));
        assert!(h.key_age < 16.0, "age {}", h.key_age);
        // Which goes up to C.
        play(&mut h, 0);
        play(&mut h, 0);
        assert_eq!((h.key, h.key_before, h.key_step), (major(0), Some(major(10)), 2));
        assert!(h.key_age < 32.0, "age {}", h.key_age);
    }

    #[test]
    fn the_belief_is_the_nets_word_on_the_chord() {
        let e_minor = chroma(&[(4, 1.0), (7, 0.8), (11, 0.9)]);
        // With no net, it is how sure the fit is.
        let mut h = Harmony::new();
        hear(&mut h, &e_minor, 0.0, 1.0);
        assert_eq!(h.belief, h.sure);
        // With one, how likely it holds the chord to be, of all and none.
        // (It says a twentieth less than that, with a share of it on each.)
        let mut answer = vec![0.0; 75];
        answer[25 + 16] = 4.0;
        let unsoftened = |said: f32| (said - 0.05 / 25.0) / 0.95;
        let likely = unsoftened(4f32.exp() / (4f32.exp() + 24.0));
        let mut h = Harmony::new();
        for _ in 0..60 {
            h.hear_net(&answer);
            let chords: [f32; 24] = std::array::from_fn(|i| h.chords_heard[i]);
            let keys: [f32; 24] = std::array::from_fn(|i| h.keys_heard[i]);
            h.advise(&chords, &keys);
            h.update(&e_minor, 0.8, 0.0, 0.0, 1.0 / 60.0, true);
        }
        assert_eq!(h.chord, Chord { root: 4, minor: true }, "{}", h.chord.name());
        assert!((h.belief - likely).abs() < 0.01, "belief {} for {likely}", h.belief);
        assert!((h.chords_heard[24] - unsoftened(1.0 / (4f32.exp() + 24.0))).abs() < 1e-6);
        // As sure as it was taught to be is certain; knowing nothing, every
        // chord and none are as likely.
        let most = (0.952f32 / 0.002).ln();
        answer[25 + 16] = most;
        h.hear_net(&answer);
        assert!(h.chords_heard[16] > 0.9999 && h.chords_heard[0] < 1e-4);
        assert!(h.keys_heard.iter().all(|p| (p - 0.04).abs() < 1e-6));
    }

    #[test]
    fn the_key_is_told_where_a_part_begins() {
        // At every look, by the form net's word on that same look.
        let tap = Tap::new();
        let mut a = Analysis::new();
        let mut told = 0;
        for hop in 0..400 {
            let sound = |t: f32| [262.0, 330.0, 392.0].map(|hz| 0.1 * (std::f32::consts::TAU * hz * t).sin());
            let piece: Vec<f32> = (0..240)
                .map(|i| sound((hop * 240 + i) as f32 / 48_000.0).iter().sum())
                .collect();
            tap.push_interleaved(&piece, 1);
            a.update(Some(&tap), 0.005);
            // (Once there has been music for a while.)
            if let Some(said) = a.form_said.filter(|_| hop >= 100) {
                assert_eq!(a.chords.believed_by_song.ago, said.ago, "at hop {hop}");
                told += 1;
            }
        }
        assert_eq!(told, 30);
    }
}
