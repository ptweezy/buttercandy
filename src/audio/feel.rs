//! The feel: what kind of beat the music has, from where its drums fall
//! against the grid's beats.
//!
//! Two things are told of the last few bars. How many of the beats had a
//! kick on them: all of them is four on the floor (house, disco, techno).
//! And how much the snare keeps to every other beat: that is a backbeat
//! (rock, pop, funk, hip hop). With how much drumming there is at all,
//! those make the words the ear readout shows.
//!
//! All of it leans on the grid and on the drums as they are heard: with
//! no hold of the beat there is no feel to tell, and `kind` says nothing.
//!
//! (Whether the time is swung was tried too, from where the hats and the
//! notes fall between the beats: on the thirds of a beat, or halfway. On
//! dance recordings sorted by style it told a jive from a rumba, but not
//! from a tango, so it is not told.)

/// How many beats the kick and the snare are remembered for.
const KEPT: usize = 16;
/// How near a beat a hit must fall to be on it, as a share of a beat.
const ON: f64 = 0.17;

/// What is said of the beat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// Nothing is plain: no hold of the beat, or too little heard.
    #[default]
    Unsure,
    NoDrums,
    FourOnTheFloor,
    Backbeat,
    Broken,
}

pub struct Feel {
    /// Of the last beats, how many had a kick on them, 0..1.
    pub floor: f32,
    /// How much the snare keeps to every other beat, 0..1.
    pub back: f32,
    /// How many drum hits there are to a beat.
    pub drums: f32,
    /// The beat nearest now; whether a kick and a snare have fallen on
    /// it, and how many drum hits around it.
    beat: i64,
    now: (bool, bool, f32),
    /// The same of the last `KEPT` beats (the newest at `head - 1`).
    kept: [(bool, bool, f32); KEPT],
    head: usize,
    filled: usize,
    /// Where the grid's count stood when last told.
    beats: f64,
}

impl Default for Feel {
    fn default() -> Self {
        Self::new()
    }
}

impl Feel {
    pub fn new() -> Self {
        Self {
            floor: 0.0,
            back: 0.0,
            drums: 0.0,
            beat: i64::MIN,
            now: (false, false, 0.0),
            kept: [(false, false, 0.0); KEPT],
            head: 0,
            filled: 0,
            beats: 0.0,
        }
    }

    /// Another song has begun, or the music was sought through: nothing
    /// heard so far is of this beat.
    pub fn begin_again(&mut self) {
        *self = Self {
            beats: self.beats,
            ..Self::new()
        };
    }

    /// Hear on: where the grid's count of beats stands, which of the
    /// kick, the snare, the hats and the tune was just told, and whether
    /// there is music at all.
    pub fn update(&mut self, beats: f64, hits: [bool; 4], live: bool) {
        if beats < self.beats - 0.5 || beats > self.beats + 8.0 {
            self.begin_again();
        }
        self.beats = beats;
        let near = beats.round() as i64;
        if near != self.beat {
            if self.beat != i64::MIN {
                self.end_beat();
            }
            self.beat = near;
        }
        if !live {
            return;
        }
        let on = (beats - near as f64).abs() <= ON;
        self.now.0 |= hits[0] && on;
        self.now.1 |= hits[1] && on;
        self.now.2 += hits[..3].iter().filter(|h| **h).count() as f32;
    }

    fn end_beat(&mut self) {
        self.kept[self.head] = std::mem::take(&mut self.now);
        self.head = (self.head + 1) % KEPT;
        self.filled = (self.filled + 1).min(KEPT);
        if self.filled < KEPT / 2 {
            return;
        }
        let n = self.filled as f32;
        let last = (0..self.filled).map(|back| self.kept[(self.head + KEPT - 1 - back) % KEPT]);
        self.floor = last.clone().filter(|b| b.0).count() as f32 / n;
        self.drums = last.clone().map(|b| b.2).sum::<f32>() / n;
        // The snare on every other beat: how many more of the one kind of
        // beat have one than of the other.
        let (mut even, mut odd) = (0.0f32, 0.0f32);
        for (back, beat) in last.enumerate() {
            if beat.1 {
                *(if back % 2 == 0 { &mut even } else { &mut odd }) += 1.0;
            }
        }
        self.back = (even - odd).abs() / (n / 2.0);
    }

    /// The beat in a word or two, given how firmly the grid has hold of
    /// the music (its `lock`).
    pub fn kind(&self, lock: f32) -> Kind {
        if lock < 0.3 || self.filled < KEPT / 2 {
            Kind::Unsure
        } else if self.drums < 0.4 {
            Kind::NoDrums
        } else if self.floor >= 0.8 {
            Kind::FourOnTheFloor
        } else if self.back >= 0.5 {
            Kind::Backbeat
        } else {
            Kind::Broken
        }
    }
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Unsure => "–",
            Kind::NoDrums => "No drums",
            Kind::FourOnTheFloor => "Four on the floor",
            Kind::Backbeat => "Backbeat",
            Kind::Broken => "Broken beat",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{band, judge};
    use super::*;

    /// Play `beats` beats, a hop every fortieth of one: `hits` says which
    /// voices sound at each hop, given the beat and the hop within it.
    fn play(feel: &mut Feel, beats: usize, hits: impl Fn(usize, usize) -> [bool; 4]) {
        for hop in 0..beats * 40 {
            feel.update(hop as f64 / 40.0, hits(hop / 40, hop % 40), true);
        }
    }

    #[test]
    fn a_kick_on_every_beat_is_four_on_the_floor() {
        let mut feel = Feel::new();
        play(&mut feel, 24, |beat, hop| {
            [hop == 0, hop == 0 && beat % 2 == 1, hop == 20, false]
        });
        assert!(feel.floor > 0.95);
        assert_eq!(feel.kind(0.9), Kind::FourOnTheFloor);
    }

    #[test]
    fn a_snare_on_every_other_beat_is_a_backbeat() {
        let mut feel = Feel::new();
        play(&mut feel, 24, |beat, hop| {
            [
                hop == 0 && beat % 4 == 0,
                hop == 0 && beat % 2 == 1,
                hop % 20 == 0,
                false,
            ]
        });
        assert!(feel.back > 0.9, "{}", feel.back);
        assert_eq!(feel.kind(0.9), Kind::Backbeat);
    }

    #[test]
    fn with_no_hold_of_the_beat_nothing_is_said() {
        let mut feel = Feel::new();
        play(&mut feel, 24, |_, hop| [hop == 0, false, false, false]);
        assert_eq!(feel.kind(0.1), Kind::Unsure);
        assert_eq!(Feel::new().kind(0.9), Kind::Unsure);
    }

    /// What the made-up band's songs are told as, heard by the analyzer:
    /// for how much of each song's second half each thing is said (four
    /// on the floor, a backbeat, either of the two).
    fn told(song: &str) -> (f32, f32) {
        let (mut floor, mut back, mut all) = (0.0f32, 0.0f32, 0.0f32);
        let track = band::song(song);
        let half = track.truth.seconds / 2.0;
        judge::play(&track, 60.0, false, |t, a| {
            if t >= half {
                let kind = a.feel.kind(a.grid.lock);
                floor += (kind == Kind::FourOnTheFloor) as u8 as f32;
                back += (kind == Kind::Backbeat) as u8 as f32;
                all += 1.0;
            }
        });
        (floor / all, back / all)
    }

    #[test]
    fn the_band_is_told_as_it_plays() {
        // House: a kick on every beat, but for its breakdown.
        let (floor, back) = told("house");
        assert!(floor > 0.3 && floor > back, "house: {floor} {back}");
        // Rock: a snare on two and four, and no kick on every beat.
        let (floor, back) = told("rock");
        assert!(back > 0.3 && floor == 0.0, "rock: {floor} {back}");
        // A piano alone: neither.
        assert_eq!(told("piano"), (0.0, 0.0));
    }

    #[test]
    fn music_with_no_drums_has_none() {
        let mut feel = Feel::new();
        play(&mut feel, 24, |_, hop| [false, false, false, hop == 0]);
        assert_eq!(feel.kind(0.9), Kind::NoDrums);
    }
}
