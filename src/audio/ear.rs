//! What the ear believes of the music at this moment, gathered up to be
//! shown: the ear readout (ui/view.rs) lists it, so that whoever is
//! listening can hold what the app has understood against what they hear.
//!
//! Nothing here is heard anew. It is what the grid, the form, the harmony
//! and the mind have already made of the music, in one place and in words.

use super::analysis::Analysis;
use super::feel::Kind;
use super::harmony::Chord;
use super::mind::WHO;

/// What may come next: the music lifts, or goes over to another part.
/// The first is the mind's word. The second is the form net's, which says
/// it more surely than the mind does (measured against the changes people
/// marked in songs neither was taught on), and the mind's where there is
/// no form net. (The mind is also asked whether the music is about to
/// fall away, and cannot tell: measured, it says so before next to none
/// of the falls, so that is not shown.)
pub const NEXT: [&str; 2] = ["Lift", "New part"];

/// The kinds of instrument the readout names, of `mind::WHO`: those the
/// mind tells with some skill. Measured on music kept back from its
/// teaching, it tells drums, bass and strings where they play far more
/// than where they do not, and a synth seldom but rightly; guitar and
/// keys it says of nearly everything, and winds it mostly misses.
pub const SHOWN: [usize; 4] = [0, 1, 4, 6];

/// How sure the form must be of the kind of part to name it.
pub const KIND_SURE: f32 = 0.6;

/// How many bars the song so far is drawn as, and how many of the lead's
/// notes are drawn.
pub const ARC_BARS: usize = 48;
pub const LEAD_NOTES: usize = 32;

// (The rows not drawn yet read their fields once they are: see the
// `SHOWN_*` switches.)
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ear {
    /// Whether there is music to make anything of.
    pub live: bool,
    /// How many songs have begun since the app started listening, and for
    /// how many seconds this one has been playing.
    pub song: u32,
    pub song_for: f32,
    /// How far through the song the music is, 0..1, where the mind has an
    /// opinion; and how sure it is that the song ends within ten seconds.
    pub through: Option<f32>,
    pub ending: f32,
    /// How like the song so far the music is just now, 0..1, by the
    /// song's fingerprint (it falls when other music takes over).
    pub same: Option<f32>,
    /// How sure the mind is that within a few seconds the music lifts,
    /// and how sure the form net is (or, without one, the mind) that it
    /// goes over to another part.
    pub next: [f32; 2],
    /// Which part of the song is playing, counted from 0 as the parts were
    /// first heard, and for how many seconds it has been playing; how much
    /// the music is building up, 0..1.
    pub part: usize,
    pub part_for: f32,
    pub build: f32,
    /// Which kind of part it is, as the form net has it (one of
    /// `form::KIND`, 0 for none), and how sure of that, 0..1.
    pub kind: usize,
    pub kind_sure: f32,
    /// Beats a minute, beats to the bar, which beat of the bar it is, and
    /// how firmly the grid has hold of the music, 0..1.
    pub tempo: f32,
    pub meter: usize,
    pub beat: usize,
    pub lock: f32,
    /// The key and how sure of it, 0..1; and the chord sounding.
    pub key: Chord,
    pub key_sure: f32,
    pub chord: Chord,
    /// What kind of beat it is (feel.rs).
    pub feel: Kind,
    /// How full the sound has been lately, 0..1.
    pub energy: f32,
    /// How sure the mind is that each kind of instrument is playing
    /// (`mind::WHO`), 0..1, evened out over a few seconds; and how sure
    /// the who net is that somebody sings (who.rs).
    pub playing: [f32; WHO.len()],
    pub singing: f32,

    // What the rows still to be shown say (`Ear::SHOWN_*`), each filled by
    // the part that hears it (`Ear::of_<part>`).
    /// What is heard, each how sure, 0..1: music, talk, only the room
    /// (and a spare). Through a microphone, the room's own level and the
    /// music's over it (dB), and how much of the sound clips, 0..1; and the
    /// delay the sound comes with, as the system reports it, in seconds.
    pub hear: [f32; 4],
    pub floor_db: f32,
    pub over_db: f32,
    pub clipping: f32,
    pub delay_s: f32,
    /// How sure it is that another song is coming in, and that this one
    /// was mixed into the one before; seconds since this one began, from
    /// where it began (it is told a little later); and how it came in (0
    /// not known).
    pub song_new: f32,
    pub song_mixed: f32,
    pub song_began: f32,
    pub came_in: u8,
    /// How big the music is now, for this song, 0..1; rising or falling,
    /// -1..1; and the song so far, in `ARC_BARS` bars.
    pub arc: f32,
    pub arc_trend: f32,
    pub arc_bars: ArcBars,
    /// Seconds until the song ends (10: not foreseen), and how sure.
    pub end_in: f32,
    pub end_sure: f32,
    /// The bars as lines: which bar of a line of eight (with the fraction
    /// of it gone), how sure the lines of four are and of eight, seconds
    /// to the next line of four; and lines of eight so far in this part.
    pub phrase: [f32; 4],
    pub phrases: f32,
    /// Seconds until the music lifts (10: not foreseen), and how sure.
    pub lift_in: f32,
    pub lift_sure: f32,
    /// What the moment is, each how much: a build, a peak, a breakdown, the
    /// outro; and how sure it is that this is the last big part.
    pub moment: [f32; 4],
    pub last: f32,
    /// How sure it is that the beat counted is the one felt, and how likely
    /// each level is: as counted, twice, half, a third more or less.
    pub level_sure: f32,
    pub level_odds: [f32; 4],
    /// How firmly the count holds, 0..1, and how sure it is which beat
    /// begins the bar.
    pub hold: f32,
    pub bar_sure: f32,
    /// Seconds since the key changed (10: long ago), the key before (none
    /// where it has not changed) and how far it stepped, in semitones.
    pub key_age: f32,
    pub key_before: Option<Chord>,
    pub key_step: f32,
    /// How much the chord named is to be believed, 0..1.
    pub chord_belief: f32,
    /// The harmony's tension, 0..1; seconds since it came home (10: long
    /// ago) and how strongly; how many chords go by a bar.
    pub tension: f32,
    pub home_age: f32,
    pub home_strength: f32,
    pub chords_per_bar: f32,
    /// How sure it is that something plays a lead, a pad, chords between
    /// the beats (comp), an arpeggio, each 0..1; what plays the lead (0 not
    /// known); and its last `LEAD_NOTES` pitches (MIDI, 0 for none).
    pub roles: [f32; 4],
    pub lead_by: usize,
    pub lead_pitches: [f32; LEAD_NOTES],
}

/// The song so far, a bar of `ARC_BARS` each: how big the music was, 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcBars(pub [f32; ARC_BARS]);

impl Default for ArcBars {
    fn default() -> Self {
        Self([0.0; ARC_BARS])
    }
}

/// Which of the readout's newer rows are shown: each is switched on by the
/// part that fills it (`Ear::of_<part>`), once what it says has been
/// measured to be worth showing.
#[allow(dead_code)] // (read as the readout draws the rows)
impl Ear {
    /// Music, Talk, Room or Silence; a microphone's level and clipping.
    pub const SHOWN_HEARING: bool = false;
    /// The song's clock from where it began, and how it came in.
    pub const SHOWN_SONG_HOW: bool = false;
    /// The song so far, its size now and where it is heading.
    pub const SHOWN_ARC: bool = false;
    /// The ending lamp, beside how far through.
    pub const SHOWN_ENDING: bool = false;
    /// The bar's place in its line of eight.
    pub const SHOWN_PHRASE: bool = false;
    /// A lift foreseen by the song's arc rather than the mind.
    pub const SHOWN_LIFT_NET: bool = false;
    /// Intro, Build, Peak, Breakdown or Outro.
    pub const SHOWN_MOMENT: bool = false;
    /// The tempo's other level, while the level is unsure.
    pub const SHOWN_LEVEL: bool = false;
    /// The tempo dimmed by how firmly the count holds.
    pub const SHOWN_HOLD: bool = false;
    /// The bar's first beat, accented by how sure it is.
    pub const SHOWN_BAR_SURE: bool = false;
    /// A change of key, for ten seconds after it.
    pub const SHOWN_KEY_CHANGE: bool = false;
    /// The chord dimmed by how much it is to be believed.
    pub const SHOWN_BELIEF: bool = false;
    /// The harmony's tension and its coming home.
    pub const SHOWN_PULL: bool = false;
    /// What plays the lead, and its last notes.
    pub const SHOWN_LEAD: bool = false;
    /// Pad, comp and arpeggio.
    pub const SHOWN_ROLES: bool = false;
}

impl Ear {
    pub fn of(a: &Analysis) -> Self {
        let mind = a.mind();
        let mut ear = Self {
            live: a.idle < 0.5,
            song: a.form.songs as u32,
            song_for: a.form.song_for,
            through: mind.map(|m| m.through()),
            ending: mind.map_or(0.0, |m| m.ending()),
            same: mind.map(|m| m.alike()),
            next: [
                mind.map_or(0.0, |m| m.next()[0]),
                if a.form.advised() {
                    a.form.coming
                } else {
                    mind.map_or(0.0, |m| m.next()[2])
                },
            ],
            part: a.form.part,
            part_for: a.form.part_for,
            build: a.form.build,
            kind: a.form.kind,
            kind_sure: a.form.kind_sure,
            tempo: a.grid.tempo,
            meter: a.grid.meter(),
            beat: a.grid.beat_of_bar as usize,
            lock: a.grid.lock,
            key: a.chords.key,
            key_sure: a.chords.key_sure,
            chord: a.chords.chord,
            feel: a.feel.kind(a.grid.lock),
            energy: a.energy,
            playing: a.playing,
            singing: a.singing,
            ..Self::default()
        };
        ear.of_hearing(a);
        ear.of_grid(a);
        ear.of_level(a);
        ear.of_changes(a);
        ear.of_arc(a);
        ear.of_phrase(a);
        ear.of_pull(a);
        ear.of_roles(a);
        ear
    }

    /// The Hearing row (hearing.rs).
    fn of_hearing(&mut self, _a: &Analysis) {}

    /// The count's hold and the bar's first beat (grid.rs).
    fn of_grid(&mut self, a: &Analysis) {
        self.hold = a.grid.hold;
    }

    /// The tempo's level (level.rs).
    fn of_level(&mut self, _a: &Analysis) {}

    /// Another song coming, how this one came in and its clock (form.rs,
    /// mind.rs).
    fn of_changes(&mut self, _a: &Analysis) {}

    /// The song's arc, the ending lamp, a lift and the moment (arc.rs).
    fn of_arc(&mut self, _a: &Analysis) {}

    /// The bar's place in its line, and the kind of part (phrase.rs).
    fn of_phrase(&mut self, _a: &Analysis) {}

    /// The key's change, the chord's belief and the harmony's pull
    /// (pull.rs, harmony.rs).
    fn of_pull(&mut self, _a: &Analysis) {}

    /// The lead and the roles (roles.rs, tune.rs).
    fn of_roles(&mut self, _a: &Analysis) {}

    /// The part by its letter: A for the first heard, B for the next.
    /// And the kind of part it is, where the form is fairly sure of it
    /// (measured on songs the form nets were never taught on, it is then
    /// right about three times in four as the music plays, and sure that
    /// much two times in three; of a file heard through ahead, four times
    /// in five, and sure that much three times in four).
    pub fn part_name(&self) -> String {
        let letter = (b'A' + (self.part % 26) as u8) as char;
        match super::form::KIND.get(self.kind) {
            Some(kind) if self.kind > 0 && self.kind_sure >= KIND_SURE => format!("{letter}  ·  {kind}"),
            _ => letter.to_string(),
        }
    }

    /// The key in words: "A minor".
    pub fn key_name(&self) -> String {
        let chord = Chord {
            minor: false,
            ..self.key
        };
        format!("{} {}", chord.name(), if self.key.minor { "minor" } else { "major" })
    }

    /// The beats to the bar, as a musician writes them: "4/4".
    pub fn meter_name(&self) -> String {
        format!("{}/4", self.meter.max(1))
    }
}

/// Minutes and seconds: "1:42".
pub fn clock(seconds: f32) -> String {
    let s = seconds.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_readout_names_things_as_a_musician_would() {
        let ear = Ear {
            part: 2,
            key: Chord { root: 9, minor: true },
            meter: 3,
            ..Default::default()
        };
        assert_eq!(ear.part_name(), "C");
        // The kind of part, where the form is fairly sure of it.
        let chorus = |sure| {
            Ear {
                kind: 3,
                kind_sure: sure,
                ..ear
            }
            .part_name()
        };
        assert_eq!((chorus(0.8).as_str(), chorus(0.5).as_str()), ("C  ·  Chorus", "C"));
        assert_eq!(ear.key_name(), "A minor");
        assert_eq!(ear.meter_name(), "3/4");
        assert_eq!(clock(102.7), "1:42");
        assert_eq!(clock(-1.0), "0:00");
    }

    #[test]
    fn nothing_heard_is_nothing_believed() {
        let ear = Ear::of(&Analysis::new());
        assert_eq!(ear.song, 0);
        assert_eq!(ear.song_for, 0.0);
        assert_eq!(ear.through, None);
        assert_eq!(ear.next, [0.0; 2]);
        assert_eq!(ear.playing, [0.0; WHO.len()]);
        assert_eq!(ear.singing, 0.0);
    }
}
