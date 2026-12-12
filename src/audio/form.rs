//! The form of the music: which part of the song is playing, whether it
//! has been heard before, whether it is building up to something, and when
//! the beat comes back.
//!
//! Beat by beat the sound is summed up as a handful of numbers: how loud
//! each of five bands is, how much new sound each has, how many kicks,
//! snares, hats and notes there were, and which notes of the scale
//! sounded. A part of a song (a verse, a chorus, a breakdown) keeps much
//! the same numbers from bar to bar, and another part has others. So the
//! last bar is weighed against the two before it: when they are far more
//! unlike than bars lately have been, and the bar that followed was no
//! nearer, the music has gone over to another part. What tells best is
//! where the new sound falls (which is the drums' pattern, and how busy
//! each part of the band is); how loud each band is tells less.
//!
//! The new part is then held against every part heard so far, and is the
//! one it is most like, if it is like any. The parts are numbered as they
//! are first heard, so a chorus is the same number each time it comes
//! round, and a picture can come back to the look it had.
//!
//! A change is told a bar or so late: that long it takes to know that the
//! music has changed for good, and not for a drum fill. The one thing
//! told at once is the beat coming back: the first kick after two bars
//! with next to none (a drop, or the band coming in again).
//!
//! A song that begins is told as well (the grid says when: at the first
//! sound after a silence, or where the music plainly becomes other music),
//! and its parts are numbered from the first again.
//!
//! None of this is sure. On a hundred pop songs whose sections people
//! marked, about six in ten of the changes told are a marked section's
//! beginning (four in ten would be by chance), and two moments told as
//! the same part are the same marked section twice as often as chance
//! would have it. What is told is that the sound changed and stayed
//! changed, which is what a picture wants to know.

use super::analysis::AGE_CAP;

/// The numbers a beat is summed up as: five bands' loudness, five bands'
/// new sound, four voices' hits, twelve notes of the scale.
const SUMS: usize = 26;
/// How many beats make up the last bar, which may be of a new part, and
/// how many before it what it is weighed against.
const AFTER: usize = 4;
const BEFORE: usize = 8;
/// How many beats are remembered.
const KEPT: usize = 16;
/// What each kind of sum counts for when the last bar is weighed against
/// those before it (loudness, new sound, hits, notes): only where the new
/// sound falls. (With the loudness or the hits counted too, fewer of the
/// changes told were a marked section's beginning.) And when a new part
/// is held against the parts heard.
const WEIGH: [f32; 4] = [0.0, 1.0, 0.0, 0.0];
const HOLD: [f32; 4] = [1.0, 1.0, 1.0, 0.5];
/// How many times more unlike than bars lately have been the last bar
/// must be; and how unlike at the least.
const STANDS: f32 = 1.6;
const LEAST: f32 = 0.35;
/// The fewest beats from one change to the next.
const APART: u32 = 8;
/// How unlike a part's own sums a new part's may be, and be that part.
const ALIKE: f32 = 1.0;
/// The most parts told apart. (One more than that is the nearest of them.)
const PARTS: usize = 12;
/// How far below the loudest a band has been it still counts, in bels
/// (tens of decibels): quieter than that, it is not there.
const DEPTH: f32 = 3.5;

pub struct Form {
    /// Which part of the song is playing, numbered as the parts were first
    /// heard (0, 1, 2...): the same number when a part comes round again.
    pub part: usize,
    /// How many times the music has gone from one part to another.
    pub changes: f32,
    /// Seconds since it last did, capped at [`AGE_CAP`].
    pub age: f32,
    /// How much the music is building up, 0..1: getting brighter and
    /// busier from beat to beat, as before a drop.
    pub build: f32,
    /// Seconds since the beat last came back after two bars without it,
    /// capped at [`AGE_CAP`]; and how many times it has.
    pub drop_age: f32,
    pub drops: f32,
    /// Where the song was heard through before it was played (a file):
    /// seconds until the next change of part, and until the beat next
    /// comes back. [`AGE_CAP`] where that is not known, or is far off.
    pub next_in: f32,
    pub drop_in: f32,
    /// How many songs have begun since the app started listening, and
    /// seconds since this one did, capped at [`AGE_CAP`]. (The grid says
    /// when one does: grid.rs.)
    pub songs: f32,
    pub song_age: f32,
    /// For how long this song has been playing, and this part of it, in
    /// seconds (as far as it goes: for whoever puts it in words).
    pub song_for: f32,
    pub part_for: f32,
    /// The beat under way: which it is, its sums so far, and over how
    /// many hops of sound.
    beat: i64,
    sum: [f32; SUMS],
    hops: f32,
    /// The last `KEPT` beats' sums, the newest at `head - 1`; and how many
    /// there are.
    kept: [[f32; SUMS]; KEPT],
    head: usize,
    filled: usize,
    /// The loudest any band has been, as energy (it falls away slowly).
    loudest: f32,
    /// How unlike the bars before it the last bar was, a beat ago and two;
    /// and how unlike bars have been lately.
    unlike: [f32; 2],
    usual: f32,
    /// Each part's own sums, and how many beats of it went into them.
    parts: Vec<([f32; SUMS], f32)>,
    /// Beats since the last change, and since the last drop.
    since: u32,
    since_drop: u32,
    /// How usual a kick on the beat is (0..1), and the most it has been
    /// (which falls away over a few minutes); and a kick that may be the
    /// beat coming in for the first time: where the clock stood.
    kicking: f32,
    kicked: f32,
    entry: Option<f64>,
    clock: f64,
}

impl Default for Form {
    fn default() -> Self {
        Self::new()
    }
}

impl Form {
    pub fn new() -> Self {
        Self {
            part: 0,
            changes: 0.0,
            age: AGE_CAP,
            build: 0.0,
            drop_age: AGE_CAP,
            drops: 0.0,
            next_in: AGE_CAP,
            drop_in: AGE_CAP,
            songs: 0.0,
            song_age: AGE_CAP,
            song_for: 0.0,
            part_for: 0.0,
            beat: i64::MIN,
            sum: [0.0; SUMS],
            hops: 0.0,
            kept: [[0.0; SUMS]; KEPT],
            head: 0,
            filled: 0,
            loudest: 0.0,
            unlike: [0.0; 2],
            usual: 0.0,
            parts: Vec::with_capacity(PARTS),
            since: 0,
            since_drop: 0,
            kicking: 0.0,
            kicked: 0.0,
            entry: None,
            clock: 0.0,
        }
    }

    /// Go on in part `part`, as told from elsewhere. A file heard through
    /// before numbers its parts as that hearing found them, which may be
    /// further on than the parts heard here: each part's sums are kept as
    /// far as that number. (A part not heard here begins as the last bar.)
    pub fn tell_part(&mut self, part: usize) {
        self.part = part;
        // (The first part's sums begin with its first bar: `build`.)
        if part > 0 && self.parts.len() <= part {
            let bar = if self.filled >= AFTER {
                self.mean(1, AFTER)
            } else {
                [0.0; SUMS]
            };
            while self.parts.len() <= part {
                self.parts.push((bar, AFTER as f32));
            }
        }
    }

    /// Hear `dt` seconds more: how loud each band is and how much new
    /// sound it has (`level` and `flux`, as the grid is told them), how
    /// much of each note of the scale sounds (`classes`), which of the
    /// kick, the snare, the hats and the tune was just told (`hits`),
    /// whether there is music at all (`live`), and where the grid's clock
    /// stands (`beats`).
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        level: &[f32; 5],
        flux: &[f32; 5],
        classes: &[f32; 12],
        hits: [bool; 4],
        live: bool,
        beats: f64,
        dt: f32,
    ) {
        self.age = (self.age + dt).min(AGE_CAP);
        self.drop_age = (self.drop_age + dt).min(AGE_CAP);
        self.song_age = (self.song_age + dt).min(AGE_CAP);
        if live {
            self.song_for += dt;
            self.part_for += dt;
        }
        self.clock = beats;
        let beat = beats.floor() as i64;
        if beat != self.beat {
            if self.beat != i64::MIN {
                self.on_beat();
            }
            self.beat = beat;
        }
        if !live {
            return;
        }
        if hits[0] {
            self.kick();
        }
        for b in 0..5 {
            self.sum[b] += level[b] * level[b];
            self.sum[5 + b] += flux[b];
        }
        for (sum, hit) in self.sum[10..14].iter_mut().zip(hits) {
            *sum += hit as u8 as f32;
        }
        let shared = classes.iter().sum::<f32>() / 12.0;
        for (sum, class) in self.sum[14..].iter_mut().zip(classes) {
            *sum += (class - shared).max(0.0);
        }
        self.hops += 1.0;
    }

    /// Another song has begun. Its parts are numbered from the first
    /// again, and nothing heard of the last song is held against it: not
    /// its parts, nor how loud it was, nor that it had a beat.
    pub fn begin_song(&mut self) {
        self.songs += 1.0;
        self.song_age = 0.0;
        (self.song_for, self.part_for) = (0.0, 0.0);
        self.part = 0;
        self.parts.clear();
        self.filled = 0;
        self.unlike = [0.0; 2];
        self.usual = 0.0;
        self.since = 0;
        self.build = 0.0;
        self.loudest = 0.0;
        (self.kicking, self.kicked, self.entry) = (0.0, 0.0, None);
    }

    /// A kick. It is the beat coming back if the last two bars had one
    /// kick at the most: at once, where the song has had a beat before;
    /// and where it has not, once a second kick follows within a beat and
    /// a half (one kick alone may be anything).
    fn kick(&mut self) {
        let entered = self.entry.take().is_some_and(|at| self.clock - at <= 1.5);
        if self.filled < BEFORE || self.since_drop < BEFORE as u32 {
            return;
        }
        let lately: f32 = (1..=BEFORE).map(|back| self.at(back)[10].powi(2)).sum::<f32>() + self.sum[10];
        if lately >= 1.5 + entered as u8 as f32 {
            return;
        }
        if self.kicked >= 0.5 || entered {
            self.drop_age = 0.0;
            self.drops += 1.0;
            self.since_drop = 0;
            self.build = 0.0;
        } else {
            self.entry = Some(self.clock);
        }
    }

    /// The sums of the beat `back` beats ago (1 for the last one).
    fn at(&self, back: usize) -> &[f32; SUMS] {
        &self.kept[(self.head + KEPT - back) % KEPT]
    }

    /// The sums of `count` beats on average, the newest of them `back`
    /// beats ago.
    fn mean(&self, back: usize, count: usize) -> [f32; SUMS] {
        let mut mean = [0.0f32; SUMS];
        for back in back..back + count {
            for (m, k) in mean.iter_mut().zip(self.at(back)) {
                *m += k / count as f32;
            }
        }
        mean
    }

    /// How unlike two beats' (or bars') sums are, each kind of sum
    /// counting for as much as `weigh` has it. (A band quieter than
    /// `DEPTH` below the loudest any has been is as good as silent, and
    /// no quieter for being more so.)
    fn unlike(&self, a: &[f32; SUMS], b: &[f32; SUMS], weigh: [f32; 4]) -> f32 {
        let floor = self.floor();
        let mut sum = 0.0;
        for i in 0..SUMS {
            let (kind, off) = match i {
                0..=4 => (0, a[i].max(floor) - b[i].max(floor)),
                5..=9 => (1, a[i] - b[i]),
                10..=13 => (2, a[i] - b[i]),
                _ => (3, a[i] - b[i]),
            };
            sum += weigh[kind] * off * off;
        }
        sum.sqrt()
    }

    /// The least a band's loudness counts as, in bels.
    fn floor(&self) -> f32 {
        self.loudest.max(1e-12).log10() - DEPTH
    }

    /// A beat has ended: sum it up, and see whether the music has gone
    /// over to another part.
    fn on_beat(&mut self) {
        let (sum, hops) = (
            std::mem::replace(&mut self.sum, [0.0; SUMS]),
            std::mem::take(&mut self.hops),
        );
        self.since = self.since.saturating_add(1);
        self.since_drop = self.since_drop.saturating_add(1);
        // (A beat of silence, or of next to none, says nothing.)
        if hops < 4.0 {
            return;
        }
        let mut now = [0.0f32; SUMS];
        let loud = sum[..5].iter().map(|e| e / hops).fold(0.0, f32::max);
        self.loudest = loud.max(self.loudest * 0.999);
        for b in 0..5 {
            now[b] = (sum[b] / hops).max(1e-20).log10();
            now[5 + b] = (1.0 + 20.0 * sum[5 + b] / hops).ln();
        }
        for (n, count) in now[10..14].iter_mut().zip(&sum[10..14]) {
            *n = count.sqrt();
        }
        let size = sum[14..].iter().map(|c| c * c).sum::<f32>().sqrt();
        if size > 1e-12 {
            for (n, c) in now[14..].iter_mut().zip(&sum[14..]) {
                *n = c / size;
            }
        }
        self.kept[self.head] = now;
        self.kicking += ((sum[10] > 0.0) as u8 as f32 - self.kicking) / 8.0;
        self.kicked = self.kicking.max(self.kicked * 0.995);
        self.head = (self.head + 1) % KEPT;
        self.filled = (self.filled + 1).min(KEPT);
        self.build();
        if self.filled < AFTER {
            return;
        }
        let bar = self.mean(1, AFTER);
        if self.parts.is_empty() {
            self.parts.push((bar, AFTER as f32));
        }
        if self.filled < AFTER + BEFORE {
            return;
        }

        // The last bar against the two before it; and whether, a beat
        // ago, that was at its most.
        let unlike = self.unlike(&bar, &self.mean(1 + AFTER, BEFORE), WEIGH);
        let [was, before] = self.unlike;
        self.unlike = [unlike, was];
        let crest = was >= before && was > unlike && was > (STANDS * self.usual).max(LEAST);
        self.usual += (unlike - self.usual) / 24.0;
        if !(crest && self.since > APART) {
            // The part playing goes on, and is what it has been all along.
            // (Its sums follow it a bar and two beats behind: a change is
            // told that long after, and the beats since are the new
            // part's.)
            let was = *self.at(AFTER + 2);
            let (sums, beats) = &mut self.parts[self.part];
            *beats = (*beats + 1.0).min(64.0);
            for (s, b) in sums.iter_mut().zip(&was) {
                *s += (b - *s) / *beats;
            }
            return;
        }
        // Another part, since a bar and a beat ago: the one heard before
        // that it is most like, if it is like any.
        let nearest = (0..self.parts.len())
            .filter(|&i| i != self.part)
            .map(|i| (i, self.unlike(&bar, &self.parts[i].0, HOLD)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        self.part = match nearest {
            Some((part, unlike)) if unlike < ALIKE || self.parts.len() >= PARTS => part,
            _ => {
                self.parts.push((bar, AFTER as f32));
                self.parts.len() - 1
            }
        };
        self.changes += 1.0;
        self.age = 0.0;
        self.part_for = 0.0;
        self.since = 0;
    }

    /// How much the music has been building up over the last two bars:
    /// how steadily the top of the spectrum and the count of snares, hats
    /// and notes have climbed from beat to beat.
    fn build(&mut self) {
        const OVER: usize = 8;
        if self.filled < OVER {
            self.build *= 0.8;
            return;
        }
        // The slope of each through the beats, oldest first (by least
        // squares): bels a beat, and hits a beat a beat.
        let mid = (OVER as f32 - 1.0) / 2.0;
        let floor = self.floor();
        let (mut bright, mut busy, mut den) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..OVER {
            let beat = self.at(OVER - i);
            let x = i as f32 - mid;
            bright += x * (beat[3].max(floor) + beat[4].max(floor)) * 0.5;
            busy += x * (beat[11] * beat[11] + beat[12] * beat[12] + beat[13] * beat[13]);
            den += x * x;
        }
        let rising = (bright / den / 0.06).max(busy / den / 0.5).clamp(0.0, 1.0);
        self.build += (rising - self.build) * if rising > self.build { 0.35 } else { 0.5 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A beat of a part: `loud` in every band, a kick if `kick`, and the
    /// note `class` of the scale.
    fn beat(form: &mut Form, at: i64, loud: f32, kick: bool, class: usize) {
        let mut classes = [0.0f32; 12];
        classes[class] = 1.0;
        for hop in 0..100 {
            let beats = at as f64 + hop as f64 / 100.0;
            let flux = [if kick && hop < 4 { loud } else { 0.0 }; 5];
            form.update(
                &[loud; 5],
                &flux,
                &classes,
                [kick && hop == 0, false, false, false],
                true,
                beats,
                0.005,
            );
        }
    }

    #[test]
    fn a_part_that_comes_round_again_is_the_same_part() {
        let mut form = Form::new();
        let mut parts = Vec::new();
        // Verse, chorus, verse, chorus: sixteen beats each.
        for at in 0..64 {
            let chorus = (at / 16) % 2 == 1;
            beat(
                &mut form,
                at,
                if chorus { 1.0 } else { 0.1 },
                true,
                if chorus { 7 } else { 0 },
            );
            if at % 16 == 15 {
                parts.push(form.part);
            }
        }
        assert_eq!(parts, [0, 1, 0, 1]);
        assert_eq!(form.changes, 3.0);
    }

    #[test]
    fn the_beat_coming_back_is_a_drop() {
        let mut form = Form::new();
        for at in 0..16 {
            beat(&mut form, at, 0.5, true, 0);
        }
        assert_eq!(form.drops, 0.0);
        for at in 16..26 {
            beat(&mut form, at, 0.2, false, 0);
        }
        assert_eq!(form.drops, 0.0);
        beat(&mut form, 26, 0.5, true, 0);
        assert_eq!(form.drops, 1.0);
        assert!(form.drop_age < 0.6, "{}", form.drop_age);
        // And it goes on without being another.
        for at in 27..40 {
            beat(&mut form, at, 0.5, true, 0);
        }
        assert_eq!(form.drops, 1.0);
    }
}
