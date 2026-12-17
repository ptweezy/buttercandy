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

/// What the sound is (`Ear::hearing`): music, talk, only the room's own
/// noise, or nothing at all.
pub const HEARING: [&str; 4] = ["Music", "Talk", "Room", "Silence"];

/// How a song came in (`Ear::came_in`; 0 where that is not known).
pub const CAME_IN: [&str; 6] = ["", "after a silence", "cut in", "faded in", "mixed in", "played on"];

/// What plays the lead (`Ear::lead_by`; 0 where that is not known).
pub const LEAD_BY: [&str; 4] = ["", "Voice", "Guitar", "Synth"];

/// The moments of a song the readout names: the intro (`Ear::intro`) and
/// the four of `Ear::moment`.
pub const MOMENTS: [&str; 5] = ["Intro", "Build", "Peak", "Breakdown", "Outro"];

/// How sure the readout must be to say that the song is ending, that a
/// lift is coming, that this is the song's last peak, and where the bar is
/// in its lines of four or eight.
pub const END_SURE: f32 = 0.5;
pub const LIFT_SURE: f32 = 0.5;
pub const LAST_SURE: f32 = 0.5;
pub const PHRASE_SURE: f32 = 0.6;

/// How near the song's end or a lift must be to be foreseen, in seconds:
/// `Ear::end_in` and `Ear::lift_in` read so much where none is.
pub const FORESEEN: f32 = 10.0;

/// How firmly the grid must hold the bar for the readout to count bars.
pub const BARS_HELD: f32 = 0.5;

/// Below how sure of the tempo's level the readout names the other tempo
/// the beat may be counted at.
pub const LEVEL_UNSURE: f32 = 0.5;

/// How much of the sound must clip, through a microphone, for the readout
/// to say it is too loud.
pub const CLIPS: f32 = 0.01;

/// How far the song's size must be heading up or down for the readout to
/// show which; and for how long after a song begins its arc is dimmed.
pub const TREND: f32 = 0.3;
pub const ARC_EARLY: f32 = 15.0;

/// For how long after the key changes the readout says from where.
pub const KEY_CHANGED: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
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
    // the part that hears it (`Ear::of_<part>`). Until it is, each reads as
    // unknown (`Ear::default()`, as `Sense::UNKNOWN` has it).
    /// What the sound is (one of `HEARING`, or none where that is not
    /// known), and how sure it is of each: music, talk, only the room (and
    /// a spare), 0..1. Through a
    /// microphone, the room's own level and the music's over it (dB), and
    /// how much of the sound clips, 0..1; and the delay the sound comes
    /// with, as the system reports it, in seconds (less than 0: early).
    pub hearing: Option<usize>,
    pub hear: [f32; 4],
    pub floor_db: f32,
    pub over_db: f32,
    pub clipping: f32,
    pub delay_s: f32,
    /// How sure it is that another song is coming in, and that this one
    /// was mixed into the one before; seconds since this one began, from
    /// where it began (it is told a little later; 0 where that is not
    /// known); and how it came in (one of `CAME_IN`).
    pub song_new: f32,
    pub song_mixed: f32,
    pub song_began: f32,
    pub came_in: u8,
    /// How big the music is now, for this song, 0..1; rising or falling,
    /// -1..1; and the song so far, in `ARC_BARS` bars.
    pub arc: f32,
    pub arc_trend: f32,
    pub arc_bars: ArcBars,
    /// Seconds until the song ends (10: not foreseen), and how sure of
    /// that, whichever it is (so see `song_ends`).
    pub end_in: f32,
    pub end_sure: f32,
    /// The bars as lines: which bar of a line of eight (with the fraction
    /// of it gone), how sure the lines of four are and of eight, seconds
    /// to the next line of four; and lines of eight so far in this part.
    pub phrase: [f32; 4],
    pub phrases: f32,
    /// Seconds until the music lifts (10: not foreseen), and how sure of
    /// that, whichever it is (so see `lifts`).
    pub lift_in: f32,
    pub lift_sure: f32,
    /// What the moment is, each how much: the intro; a build, a peak, a
    /// breakdown, the outro; and how sure it is that this is the last big
    /// part.
    pub intro: f32,
    pub moment: [f32; 4],
    pub last: f32,
    /// How sure it is that the beat counted is the one felt; how likely it
    /// is that the beat felt is at half the pulse heard, at it, at twice
    /// it, or at none of these; and the other tempo it may be counted at
    /// (0 where there is none).
    pub level_sure: f32,
    pub level_odds: [f32; 4],
    pub tempo_or: f32,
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

impl Default for Ear {
    /// Nothing believed: no music, no song, nothing heard of it; and of
    /// what the newer rows say, nothing known, as `Sense::UNKNOWN` has it
    /// (ages and times to come 10: long ago, or none foreseen; the song's
    /// size middling; the tempo's level taken as heard).
    fn default() -> Self {
        Self {
            live: false,
            song: 0,
            song_for: 0.0,
            through: None,
            ending: 0.0,
            same: None,
            next: [0.0; 2],
            part: 0,
            part_for: 0.0,
            build: 0.0,
            kind: 0,
            kind_sure: 0.0,
            tempo: 0.0,
            meter: 0,
            beat: 0,
            lock: 0.0,
            key: Chord::default(),
            key_sure: 0.0,
            chord: Chord::default(),
            feel: Kind::default(),
            energy: 0.0,
            playing: [0.0; WHO.len()],
            singing: 0.0,
            hearing: None,
            hear: [0.0; 4],
            floor_db: 0.0,
            over_db: 0.0,
            clipping: 0.0,
            delay_s: 0.0,
            song_new: 0.0,
            song_mixed: 0.0,
            song_began: 0.0,
            came_in: 0,
            arc: 0.5,
            arc_trend: 0.0,
            arc_bars: ArcBars::default(),
            end_in: 10.0,
            end_sure: 0.0,
            phrase: [0.0, 0.0, 0.0, 10.0],
            phrases: 0.0,
            lift_in: 10.0,
            lift_sure: 0.0,
            intro: 0.0,
            moment: [0.0; 4],
            last: 0.0,
            level_sure: 1.0,
            level_odds: [0.0; 4],
            tempo_or: 0.0,
            hold: 0.0,
            bar_sure: 0.0,
            key_age: 10.0,
            key_before: None,
            key_step: 0.0,
            chord_belief: 0.0,
            tension: 0.0,
            home_age: 10.0,
            home_strength: 0.0,
            chords_per_bar: 0.0,
            roles: [0.0; 4],
            lead_by: 0,
            lead_pitches: [0.0; LEAD_NOTES],
        }
    }
}

/// Which of the readout's newer rows, and newer words in today's rows, are
/// shown: each is switched on by the part that fills it (`Ear::of_<part>`),
/// once what it says has been measured to be worth showing.
impl Ear {
    /// In the Hearing row, each by itself: whether it is music, talk, only
    /// the room or silence; through a microphone, how far the music stands
    /// over the room, or that it is too loud; and the delay the sound comes
    /// with.
    pub const SHOWN_HEARING: bool = false;
    pub const SHOWN_OVER_ROOM: bool = false;
    pub const SHOWN_DELAY: bool = false;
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
    pub const SHOWN_KEY_CHANGE: bool = true;
    /// The chord dimmed by how much it is to be believed.
    pub const SHOWN_BELIEF: bool = true;
    /// How often the chord changes, beside it.
    pub const SHOWN_CHORDS_A_BAR: bool = true;
    /// In the Pull row, each by itself: how far the harmony is from home,
    /// and a lamp as it comes home.
    pub const SHOWN_TENSION: bool = true;
    pub const SHOWN_HOME: bool = false;
    /// What plays the lead, and its last notes.
    pub const SHOWN_LEAD: bool = false;
    /// A pad, chords between the beats (comp) and an arpeggio, each a lamp
    /// of its own.
    pub const SHOWN_PAD: bool = false;
    pub const SHOWN_COMP: bool = false;
    pub const SHOWN_ARP: bool = false;

    /// Whether today's rows may change for the newer ones. (Until these are
    /// switched on they stay as they are, whatever else is shown.) Whether
    /// those that a newer one says better give way to it, once it is shown:
    /// Ending to the ending lamp beside how far through, and Build to the
    /// moment.
    pub const ROWS_GIVE_WAY: bool = false;
    /// And whether all the rows grow shorter where they would not fit
    /// between the top bar and the dock.
    pub const ROWS_SHRINK: bool = false;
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
    fn of_hearing(&mut self, a: &Analysis) {
        (self.floor_db, self.over_db) = (a.sense.floor_db, a.sense.over_db);
    }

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
    fn of_phrase(&mut self, a: &Analysis) {
        (self.phrase, self.phrases) = (a.sense.phrase, a.sense.phrases());
    }

    /// The key's change, the chord's belief and the harmony's pull
    /// (pull.rs, harmony.rs).
    fn of_pull(&mut self, a: &Analysis) {
        let sense = &a.sense;
        (self.chord_belief, self.tension) = (sense.chord_belief, sense.tension());
        self.chords_per_bar = sense.chords_per_bar;
        (self.key_age, self.key_step) = (sense.key_age(), sense.key_step());
        self.key_before = sense.key_before().map(|(root, minor)| Chord { root, minor });
    }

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
        key_words(self.key)
    }

    /// The beats to the bar, as a musician writes them: "4/4".
    pub fn meter_name(&self) -> String {
        format!("{}/4", self.meter.max(1))
    }

    // What the newer rows say, in words.

    /// The song, and how long it has been playing: "2  ·  1:14". With
    /// `how`, the clock runs from where the song was heard to begin, if
    /// that is known (which is before it was told), and it says how the
    /// song came in where that is known: "2  ·  1:16  ·  mixed in".
    pub fn song_name(&self, how: bool) -> String {
        if self.song == 0 {
            return "–".to_owned();
        }
        let mut words = vec![
            self.song.to_string(),
            clock(if how {
                self.song_began.max(self.song_for)
            } else {
                self.song_for
            }),
        ];
        match CAME_IN.get(self.came_in as usize) {
            Some(came) if how && !came.is_empty() => words.push(came.to_string()),
            _ => {}
        }
        words.join("  ·  ")
    }

    /// What the sound is, and how sure of it: ("Music", 0.9). (None where
    /// that is not known.)
    pub fn hearing_name(&self) -> Option<(&'static str, f32)> {
        let k = self.hearing?.min(HEARING.len() - 1);
        // (Silence is as quiet as the room alone.)
        Some((HEARING[k], self.hear[k.min(2)]))
    }

    /// Through a microphone, how far the music stands over the room's own
    /// noise, "34 dB over the room" (or in `short` "34 dB over"), or that
    /// it is too loud.
    pub fn over_room(&self, short: bool) -> Option<String> {
        if self.clipping >= CLIPS {
            Some("too loud".to_owned())
        } else if self.over_db >= 0.5 {
            let room = if short { "" } else { " the room" };
            Some(format!("{:.0} dB over{room}", self.over_db))
        } else {
            None
        }
    }

    /// The delay the sound comes with, where the system reports one: "40 ms
    /// late, as reported" (or in `short` "40 ms late").
    pub fn delay_name(&self, short: bool) -> Option<String> {
        let ms = (self.delay_s * 1000.0).round();
        if ms == 0.0 {
            return None;
        }
        let way = if ms > 0.0 { "late" } else { "early" };
        let whose = if short { "" } else { ", as reported" };
        Some(format!("{:.0} ms {way}{whose}", ms.abs()))
    }

    /// How sure it is that the song is ending: only where its end is
    /// foreseen. (Of a file heard through before it is sure all along: till
    /// the last ten seconds, that no end is near.)
    pub fn song_ends(&self) -> f32 {
        if self.end_in < FORESEEN { self.end_sure } else { 0.0 }
    }

    /// And how sure that the music lifts, the same way.
    pub fn lifts(&self) -> f32 {
        if self.lift_in < FORESEEN { self.lift_sure } else { 0.0 }
    }

    /// The moment of the song, the most of the intro and the four of
    /// `moment`, and how much it is that (none where nothing is). A build
    /// says when the lift is due, in bars, where one is foreseen and the
    /// grid holds the bar: "Build  ·  lift in ~3 bars"; the song's last
    /// peak says so: "Peak  ·  last".
    pub fn moment_name(&self) -> Option<(String, f32)> {
        let [build, peak, breakdown, outro] = self.moment;
        let weights = [self.intro, build, peak, breakdown, outro];
        let mut k = 0;
        for (i, &weight) in weights.iter().enumerate() {
            if weight > weights[k] {
                k = i;
            }
        }
        if weights[k] <= 0.0 {
            return None;
        }
        let mut words = vec![MOMENTS[k].to_owned()];
        if k == 1 && self.lifts() >= LIFT_SURE && self.lock >= BARS_HELD && self.tempo > 0.0 {
            let bars = (self.lift_in * self.tempo / 60.0 / self.meter.max(1) as f32)
                .round()
                .max(1.0);
            words.push(format!("lift in ~{bars:.0} bar{}", if bars > 1.0 { "s" } else { "" }));
        }
        if k == 2 && self.last >= LAST_SURE {
            words.push("last".to_owned());
        }
        Some((words.join("  ·  "), weights[k]))
    }

    /// The other tempo the beat may be counted at, while the level it is
    /// counted at is unsure.
    pub fn other_tempo(&self) -> Option<f32> {
        (self.level_sure < LEVEL_UNSURE && self.tempo_or > 0.0).then_some(self.tempo_or)
    }

    /// The tempo and the beats to the bar, "124  ·  4/4"; with the `other`
    /// tempo the beat may be counted at, "208  ·  or 104  ·  4/4".
    pub fn tempo_name(&self, other: Option<f32>) -> String {
        match other {
            Some(other) => format!("{:.0}  ·  or {other:.0}  ·  {}", self.tempo, self.meter_name()),
            None => format!("{:.0}  ·  {}", self.tempo, self.meter_name()),
        }
    }

    /// Where the key has lately changed, how: "up 2" or "down 3" where the
    /// same kind of key has moved within a song, and else "from C major".
    pub fn key_change(&self) -> Option<String> {
        if self.key_age >= KEY_CHANGED {
            return None;
        }
        let step = self.key_step.round() as i32;
        match self.key_before {
            Some(before) if step == 0 || before.minor != self.key.minor => {
                (before != self.key).then(|| format!("from {}", key_words(before)))
            }
            _ if step > 0 => Some(format!("up {step}")),
            _ if step < 0 => Some(format!("down {}", -step)),
            _ => None,
        }
    }

    /// How often the chord changes: "2 a bar", or "1 in 4 bars".
    pub fn chords_a_bar(&self) -> Option<String> {
        let n = self.chords_per_bar;
        if n < 0.05 {
            return None;
        }
        let bars = (1.0 / n).round();
        Some(if bars > 1.0 {
            format!("1 in {bars:.0} bars")
        } else {
            format!("{:.0} a bar", n.max(1.0))
        })
    }

    /// How lit the home lamp is: by how lately the harmony came home, and
    /// how strongly.
    pub fn home(&self) -> f32 {
        (-2.0 * self.home_age).exp() * self.home_strength
    }

    /// What plays the lead: "Voice", or nothing where that is not known.
    pub fn lead_name(&self) -> &'static str {
        LEAD_BY.get(self.lead_by).copied().unwrap_or_default()
    }
}

/// A key in words: "A minor".
fn key_words(key: Chord) -> String {
    let chord = Chord { minor: false, ..key };
    format!("{} {}", chord.name(), if key.minor { "minor" } else { "major" })
}

/// Minutes and seconds: "1:42".
pub fn clock(seconds: f32) -> String {
    let s = seconds.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::super::sense::Sense;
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

        // And what the newer rows say. The song, from where it began, and
        // how it came in:
        let song = Ear {
            song: 2,
            song_for: 74.0,
            song_began: 76.5,
            came_in: 4,
            ..ear
        };
        assert_eq!(song.song_name(false), "2  ·  1:14");
        assert_eq!(song.song_name(true), "2  ·  1:16  ·  mixed in");
        assert_eq!(Ear { came_in: 0, ..song }.song_name(true), "2  ·  1:16");
        // (Where it began is not known: from when it was told.)
        let told = Ear {
            song_began: 0.0,
            came_in: 0,
            ..song
        };
        assert_eq!(told.song_name(true), "2  ·  1:14");
        // What is heard, and through a microphone how loud:
        let heard = Ear {
            hearing: Some(1),
            hear: [0.2, 0.7, 0.1, 0.0],
            ..ear
        };
        assert_eq!(heard.hearing_name(), Some(("Talk", 0.7)));
        let silent = Ear {
            hearing: Some(3),
            ..heard
        };
        assert_eq!(silent.hearing_name(), Some(("Silence", 0.1)));
        let mic = Ear { over_db: 34.2, ..ear };
        assert_eq!(mic.over_room(false).as_deref(), Some("34 dB over the room"));
        assert_eq!(mic.over_room(true).as_deref(), Some("34 dB over"));
        let loud = Ear { clipping: 0.02, ..mic };
        assert_eq!(loud.over_room(false).as_deref(), Some("too loud"));
        let late = |delay_s, short| Ear { delay_s, ..ear }.delay_name(short);
        assert_eq!(late(0.04, false).as_deref(), Some("40 ms late, as reported"));
        assert_eq!(late(-0.012, true).as_deref(), Some("12 ms early"));
        // The moment, and the lift to come counted in bars where the grid
        // holds them:
        let grid = Ear {
            tempo: 124.0,
            meter: 4,
            lock: 0.8,
            ..ear
        };
        let build = Ear {
            moment: [0.7, 0.1, 0.0, 0.0],
            lift_in: 6.0,
            lift_sure: 0.8,
            ..grid
        };
        let moment = |ear: Ear| ear.moment_name().map(|(words, _)| words);
        assert_eq!(build.moment_name(), Some(("Build  ·  lift in ~3 bars".to_owned(), 0.7)));
        assert_eq!(
            moment(Ear { lift_in: 1.5, ..build }).as_deref(),
            Some("Build  ·  lift in ~1 bar")
        );
        assert_eq!(moment(Ear { lock: 0.3, ..build }).as_deref(), Some("Build"));
        // (A lift, or the song's end, only where one is foreseen: of a file
        // known through it is as sure that there is none.)
        let known = Ear {
            lift_in: 10.0,
            lift_sure: 1.0,
            end_in: 10.0,
            end_sure: 1.0,
            ..build
        };
        assert_eq!((known.lifts(), known.song_ends()), (0.0, 0.0));
        assert_eq!(moment(known).as_deref(), Some("Build"));
        let near = Ear {
            lift_in: 9.9,
            end_in: 3.0,
            ..known
        };
        assert_eq!((near.lifts(), near.song_ends()), (1.0, 1.0));
        let peak = Ear {
            moment: [0.0, 0.8, 0.0, 0.0],
            last: 0.6,
            ..grid
        };
        assert_eq!(moment(peak).as_deref(), Some("Peak  ·  last"));
        assert_eq!(moment(Ear { intro: 0.9, ..build }).as_deref(), Some("Intro"));
        // The other tempo, while the level is unsure:
        let level = Ear {
            tempo: 208.0,
            tempo_or: 104.0,
            level_sure: 0.3,
            ..grid
        };
        assert_eq!(level.tempo_name(level.other_tempo()), "208  ·  or 104  ·  4/4");
        assert_eq!(
            Ear {
                level_sure: 0.7,
                ..level
            }
            .other_tempo(),
            None
        );
        assert_eq!(grid.tempo_name(None), "124  ·  4/4");
        // A change of key, for a while after it:
        let key = Ear {
            key: Chord { root: 2, minor: false },
            key_before: Some(Chord { root: 0, minor: false }),
            key_age: 3.0,
            key_step: 2.0,
            ..ear
        };
        let change = |ear: Ear| ear.key_change();
        assert_eq!(change(key).as_deref(), Some("up 2"));
        assert_eq!(change(Ear { key_step: -3.0, ..key }).as_deref(), Some("down 3"));
        // (To the other kind of key, or with another song: from which.)
        let minor = Chord { root: 2, minor: true };
        assert_eq!(change(Ear { key: minor, ..key }).as_deref(), Some("from C major"));
        assert_eq!(change(Ear { key_step: 0.0, ..key }).as_deref(), Some("from C major"));
        assert_eq!(change(Ear { key_age: 12.0, ..key }), None);
        // How often the chord changes, and what plays the lead:
        let chords = |chords_per_bar| Ear { chords_per_bar, ..ear }.chords_a_bar();
        assert_eq!(chords(2.1).as_deref(), Some("2 a bar"));
        assert_eq!(chords(0.8).as_deref(), Some("1 a bar"));
        assert_eq!(chords(0.26).as_deref(), Some("1 in 4 bars"));
        assert_eq!(Ear { lead_by: 1, ..ear }.lead_name(), "Voice");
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
        // Nor anything the newer rows say: until the part that hears it has
        // heard something, each reads as unknown, as the presets have it.
        let un = Sense::UNKNOWN;
        assert_eq!(
            (ear.hear, ear.floor_db, ear.over_db, ear.clipping, ear.delay_s),
            (un.hear, un.floor_db, un.over_db, un.clipping, un.delay_s)
        );
        assert_eq!([ear.song_new, ear.song_mixed], un.song_zw);
        assert_eq!((ear.song_began, ear.came_in), (un.song_for, un.came_in));
        assert_eq!([ear.arc, ear.arc_trend, ear.last], [un.arc[0], un.arc[1], un.arc[3]]);
        assert_eq!([ear.lift_in, ear.lift_sure, ear.end_in, ear.end_sure], un.ahead);
        assert_eq!(
            (ear.moment, ear.phrase, ear.phrases),
            (un.moment, un.phrase, un.part[3])
        );
        assert_eq!([ear.hold, ear.bar_sure, ear.level_sure], un.grid[..3]);
        assert_eq!(ear.level_odds, un.level_odds);
        assert_eq!([ear.key_age, ear.key_step], [un.key_change[0], un.key_change[2]]);
        assert_eq!((ear.key_before, un.key_before()), (None, None));
        assert_eq!(
            [ear.tension, ear.home_age, ear.home_strength],
            [un.pull[0], un.pull[2], un.pull[3]]
        );
        assert_eq!(
            (ear.chord_belief, ear.chords_per_bar),
            (un.chord_belief, un.chords_per_bar)
        );
        assert_eq!(ear.roles, un.roles);
        // And says nothing.
        assert_eq!(ear.hearing_name(), None);
        assert_eq!((ear.song_name(true), ear.lead_name()), ("–".to_owned(), ""));
        let said = [
            ear.over_room(false),
            ear.delay_name(false),
            ear.moment_name().map(|(words, _)| words),
            ear.key_change(),
            ear.chords_a_bar(),
        ];
        assert_eq!(said, [const { None }; 5]);
        assert_eq!((ear.other_tempo(), ear.home()), (None, 0.0));
        assert_eq!((ear.song_ends(), ear.lifts()), (0.0, 0.0));
        assert_eq!(
            (ear.arc_bars, ear.lead_pitches),
            (ArcBars::default(), [0.0; LEAD_NOTES])
        );
    }
}
