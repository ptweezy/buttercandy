//! The chord that is sounding, and the key the music is in.
//!
//! The analyzer already knows how strongly each of the twelve pitch classes
//! sounds (chroma) and which note the bass is playing. A chord is a few pitch
//! classes heard together: the one named here is the major or minor triad
//! whose notes best account for the chroma, with the bass note as the
//! deciding vote. (An A minor seventh holds every note of C major as well as
//! of A minor; it is the A in the bass that makes it A minor.) The key is the
//! scale that best accounts for the chroma of the last half minute or so, by
//! the Krumhansl-Kessler profiles: how strongly listeners hear each note of
//! a scale as belonging to it.

/// A major or minor triad, or a key: its root (0 is C, 1 C#, up to 11, B)
/// and whether it is minor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Chord {
    pub root: u8,
    pub minor: bool,
}

impl Chord {
    fn of(index: usize) -> Self {
        Self {
            root: (index % 12) as u8,
            minor: index >= 12,
        }
    }

    fn index(self) -> usize {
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
/// look, so it is followed fast, and a chord gives way only to one the
/// net is plainly surer of; the fit alone flickers, and is waited on.
/// (Measured on real songs, the first tells more chords right and
/// changes chord less often than the second did.)
const ADVISED: [f32; 3] = [0.05, 0.9, 0.05];
const ALONE: [f32; 3] = [0.2, 0.02, 0.15];

/// How strongly listeners hear each degree of a major and a minor scale as
/// belonging to its key (Krumhansl and Kessler, 1982), from the tonic up.
const MAJOR: [f32; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
const MINOR: [f32; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];

pub struct Harmony {
    /// The chord sounding: the last one heard, while nothing is.
    pub chord: Chord,
    /// The chord before it.
    pub before: Chord,
    /// How sure, 0..1: high while a clear triad sounds, falling away to 0
    /// under drums alone.
    pub sure: f32,
    /// Seconds since the chord last changed: since its notes took over from
    /// the last one's, which is a moment before that could be told.
    pub held: f32,
    /// On the frame a change is told, how many seconds ago it happened.
    pub changed: Option<f32>,
    /// The key, as a chord on its tonic, and how sure, 0..1.
    pub key: Chord,
    pub key_sure: f32,
    /// The pitch class of the bass note sounding, if one is.
    pub bass: Option<u8>,

    /// Each chord's fit lately, and a rival chord with how long it has fit
    /// better than the one sounding.
    fit: [f32; 24],
    rival: (usize, f32),
    /// What the harmony net makes of the music just now (see `advise`):
    /// how likely each chord is, and each key.
    told: [f32; 24],
    told_keys: [f32; 24],
    advised: bool,
    /// The bass note last made out, and how long ago.
    bass_was: (u8, f32),
    /// The last two seconds: when (by `clock`), the chroma, and the bass
    /// note with how much it counted. To find when a change began.
    clock: f32,
    past: std::collections::VecDeque<(f32, [f32; 12], Option<u8>, f32)>,
    /// The chroma over the last half minute, each key's fit to it, and a
    /// rival key.
    long: [f32; 12],
    keys: [f32; 24],
    key_rival: (usize, f32),
}

impl Harmony {
    pub fn new() -> Self {
        Self {
            chord: Chord::default(),
            before: Chord::default(),
            sure: 0.0,
            held: 0.0,
            changed: None,
            key: Chord::default(),
            key_sure: 0.0,
            bass: None,
            fit: [0.0; 24],
            rival: (0, 0.0),
            told: [0.0; 24],
            told_keys: [0.0; 24],
            advised: false,
            bass_was: (0, 10.0),
            clock: 0.0,
            past: std::collections::VecDeque::with_capacity(512),
            long: [0.0; 12],
            keys: [0.0; 24],
            key_rival: (0, 0.0),
        }
    }

    /// Advance by `dt` seconds. `chroma` is the pitch classes now (with what
    /// all twelve share taken out), `voiced` how much pitched sound there is
    /// (0..1), `bass_hz` the pitch of the bass note sounding (0 if none) and
    /// `bassline` how much held bass there is (0..1).
    /// Take the harmony net's word (chords.bin: a net taught on pieces
    /// whose notes are known): how likely each chord is just now, and each
    /// key, each 0..1 and in this file's order of chords. It is weighed in
    /// with how well each chord fits the notes heard; with nothing told,
    /// the fit alone decides.
    pub fn advise(&mut self, chords: &[f32; 24], keys: &[f32; 24]) {
        (self.told, self.told_keys, self.advised) = (*chords, *keys, true);
    }

    pub fn update(&mut self, chroma: &[f32; 12], voiced: f32, bass_hz: f32, bassline: f32, dt: f32) {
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
        self.clock += dt;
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
                    self.held = self.clock - began;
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

        // ---- the key -------------------------------------------------------------
        let pull = 1.0 - (-dt * tuned / 20.0).exp();
        for (l, &c) in self.long.iter_mut().zip(chroma) {
            *l += (c - *l) * pull;
        }
        let mean = self.long.iter().sum::<f32>() / 12.0;
        if mean > 1e-3 {
            for (i, fit) in self.keys.iter_mut().enumerate() {
                let key = Chord::of(i);
                let profile = if key.minor { &MINOR } else { &MAJOR };
                *fit = correlation(&self.long, |pc| profile[(pc + 12 - key.root as usize) % 12])
                    + key_word * self.told_keys[i];
            }
            let now = self.key.index();
            let best = (0..24)
                .max_by(|&a, &b| self.keys[a].total_cmp(&self.keys[b]))
                .unwrap_or(now);
            if best != now && self.keys[best] > self.keys[now] + 0.03 {
                if self.key_rival.0 != best {
                    self.key_rival = (best, 0.0);
                }
                self.key_rival.1 += dt * tuned;
                // A new key has to hold for a while: a passing chord is not a
                // modulation. (Straight away, the first time.)
                if self.key_rival.1 > 3.0 || self.key_sure < 0.05 {
                    self.key = Chord::of(best);
                    self.key_rival.1 = 0.0;
                }
            } else {
                self.key_rival.1 = 0.0;
            }
            let clear = smoothstep(0.5, 0.85, self.keys[self.key.index()]) * smoothstep(0.02, 0.1, mean);
            self.key_sure += (clear - self.key_sure) * (1.0 - (-dt / 2.0).exp());
        }
    }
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
            h.update(c, 0.8, bass_hz, if bass_hz > 0.0 { 0.8 } else { 0.0 }, 1.0 / 60.0);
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
            h.update(&chroma(&[(3, 0.1)]), 0.0, 0.0, 0.0, 1.0 / 60.0);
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
}
