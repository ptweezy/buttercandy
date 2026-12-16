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
}

impl Ear {
    pub fn of(a: &Analysis) -> Self {
        let mind = a.mind();
        Self {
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
        }
    }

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
