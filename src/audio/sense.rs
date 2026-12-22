//! What the app senses of the music beyond its beat, its notes and its
//! form: whether it is music at all, where the song is going, its lines,
//! the pull of its harmony and who plays what. Each of these is heard by a
//! part of its own (hearing.rs, level.rs, arc.rs, phrase.rs, pull.rs,
//! roles.rs and tune.rs, and the grid, the form and the mind), and gathered
//! here once a frame, for the presets (the rows of `Globals` from `p.z` on:
//! `shaders/preset_header.wgsl` says what each holds), the presets'
//! drivers and the ear readout.
//!
//! Gathering is a plain copy: what eases or counts down does so where it is
//! heard. A value reads as unknown (`Sense::UNKNOWN`) until what it says
//! has been measured to be worth showing, and then each part's
//! `gather_<part>` copies it, and sets its bit in `knows`.
//!
//! What a part is told, and when. The analyzer hears the music a hop at a
//! time (`analysis::PACE`, 200 a second), and makes a look of it twenty
//! times a second (looks.rs):
//!
//! - `hear_level` is told of each look as it comes, `hear_arc` six hops
//!   later, after the nets (`Analysis::hear_look`), and so is `hear_roles`
//!   where there is a mind; `hear_phrase` and `hear_pull` of each hop,
//!   whether a net said something new in it or not; `hear_note` of each
//!   note, where there is a mind.
//! - Hops and looks go on through silences and pauses, as silence. Music
//!   is taken to have stopped a second and a half after its last sound
//!   (through a microphone, which goes on hearing the room, only where that
//!   is told, and up to half a second later: hearing.rs), but from the next
//!   hop on where it is paused or its source sends nothing at all; and to
//!   play again a tenth of a second after its first sound (`music`, as the
//!   grid and the chords are told).
//! - How long it has been silent as the mind hears it (`hushed`) is
//!   counted only where there is a mind. Without one it stays at `FORGET`,
//!   as in a long silence.
//! - `begin_song_<part>` is told of another song, after its first sounds,
//!   and how long ago it began (`Analysis::begin_song_parts`). Not of a
//!   first song that sounds within a second of the analyzer's own start, so
//!   a part is whole from its `Default`; nor of a pause, nor of the music
//!   taken up at another place in the song, which looks like one
//!   (`expect_same`, `expect_leap`), unless that begins in silence.
//! - A file is heard up to three times over: as it plays, seconds ahead of
//!   that (ahead.rs), and through from its start (survey.rs). The parts
//!   hear it each time, but for what is told only where there is a mind.
//! - `follow_<part>` is told of each frame of the picture, by the analyzer
//!   the picture is drawn to alone; its `dt` is a tenth of a second at
//!   most, however long the frame was. (What sounded in a long frame is
//!   heard all the same, over the next few where it is much.)

use super::analysis::Analysis;

/// What is sensed of the music at a frame. The rows (`hear` to `tune`) are
/// what the presets are given, as the shaders name them:
///
/// | row | .x | .y | .z | .w |
/// |---|---|---|---|---|
/// | `song_zw` | uSongNew | uSongMixed | | |
/// | `hear` | music | talk | only the room | (spare) |
/// | `grid` | uHold | uBarSure | uLevelSure | (spare) |
/// | `arc` | uArc | uArcTrend | uThrough | uLast |
/// | `ahead` | uLiftIn | uLiftSure | uEndIn | uEndSure |
/// | `moment` | build | peak | breakdown | outro |
/// | `phrase` | bar of eight | sure of four | sure of eight | to the next line |
/// | `part` | uKind | uKindSure | uPartFor | uPhrases |
/// | `pull` | uTension | uChordNext | uHomeAge | uHomeStrength |
/// | `key_change` | uKeyAge | the key before | uKeyStep | uSurprise |
/// | `roles` | uLead | uPad | uComp | uArp |
/// | `lead` | uSinging | uLeadPitch | uTuneHeight | uTuneSlope |
/// | `tune` | uTuneSpan | uTuneArch | uLeapAge | uLeadNoteAge |
///
/// The rest is for drivers, the readout and traces only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sense {
    pub song_zw: [f32; 2],
    pub hear: [f32; 4],
    pub grid: [f32; 4],
    pub arc: [f32; 4],
    pub ahead: [f32; 4],
    pub moment: [f32; 4],
    pub phrase: [f32; 4],
    pub part: [f32; 4],
    pub pull: [f32; 4],
    pub key_change: [f32; 4],
    pub roles: [f32; 4],
    pub lead: [f32; 4],
    pub tune: [f32; 4],
    /// Seconds until the music falls away, 0..10 (10: none foreseen), and
    /// how sure.
    pub fall: [f32; 2],
    /// How many peaks the song has had, and how long it is in seconds (0
    /// where that is not known).
    pub peaks: u32,
    pub song_length: f32,
    /// How many times the harmony has come home.
    pub home_n: u32,
    /// How much the chord heard is to be believed, 0..1; how many chords
    /// go by a bar; how far the key has drifted.
    pub chord_belief: f32,
    pub chords_per_bar: f32,
    pub key_drift: f32,
    /// Seconds since this song began, from the moment it is heard to have
    /// begun (it is told a little later); and how it came in (0 not known).
    pub song_for: f32,
    pub came_in: u8,
    /// Which part of the song is playing, counted from 0.
    pub part_no: usize,
    /// Through a microphone: the room's own level and the music's over it
    /// (dB), how much of the sound clips, 0..1; and the delay the sound
    /// comes with, in seconds, as the system reports it.
    pub floor_db: f32,
    pub over_db: f32,
    pub delay_s: f32,
    pub clipping: f32,
    /// How likely it is that the beat felt is at half the pulse heard, at
    /// it, at twice it, or at none of these.
    pub level_odds: [f32; 4],
    /// Which values are known (`Sense::HOLD` and the rest): set as each is
    /// measured to be worth showing.
    pub knows: u64,
    /// Whether to sense nothing beyond the beat, the notes and the form:
    /// every value then stays unknown (to see what a preset shows without).
    pub unknowing: bool,
}

impl Sense {
    /// What every value reads while it is not known: where nothing is
    /// heard, before what it says has been measured to be worth showing,
    /// and with `unknowing`. Ages and times to come are 10 (long ago, or
    /// none foreseen); the song's size is middling and the tune middle high.
    pub const UNKNOWN: Sense = Sense {
        song_zw: [0.0, 0.0],
        hear: [0.0; 4],
        grid: [0.0, 0.0, 1.0, 0.0],
        arc: [0.5, 0.0, 0.0, 0.0],
        ahead: [10.0, 0.0, 10.0, 0.0],
        moment: [0.0; 4],
        phrase: [0.0, 0.0, 0.0, 10.0],
        part: [0.0, 0.0, 600.0, 0.0],
        pull: [0.0, 0.0, 10.0, 0.0],
        key_change: [10.0, -1.0, 0.0, 0.0],
        roles: [0.0; 4],
        lead: [0.0, 0.0, 0.5, 0.0],
        tune: [0.0, 0.0, 10.0, 10.0],
        fall: [10.0, 0.0],
        peaks: 0,
        song_length: 0.0,
        home_n: 0,
        chord_belief: 0.0,
        chords_per_bar: 0.0,
        key_drift: 0.0,
        song_for: 0.0,
        came_in: 0,
        part_no: 0,
        floor_db: 0.0,
        over_db: 0.0,
        delay_s: 0.0,
        clipping: 0.0,
        level_odds: [0.0; 4],
        knows: 0,
        unknowing: false,
    };

    /// Gathers what each part senses of the music `a` has heard: a copy,
    /// each part's own (`gather_<part>`), and nothing at all where
    /// `unknowing`.
    pub fn gather(&mut self, a: &Analysis) {
        *self = Sense {
            unknowing: self.unknowing,
            ..Sense::UNKNOWN
        };
        if self.unknowing {
            return;
        }
        self.gather_hearing(a);
        self.gather_grid(a);
        self.gather_level(a);
        self.gather_changes(a);
        self.gather_arc(a);
        self.gather_phrase(a);
        self.gather_pull(a);
        self.gather_roles(a);
        self.gather_singing(a);
    }

    /// Music, talk or only the room; and through a microphone, its level
    /// over the room, clipping and the delay (hearing.rs).
    fn gather_hearing(&mut self, a: &Analysis) {
        (self.floor_db, self.over_db) = a.hearing.over_the_room().unwrap_or_default();
    }

    /// Whether the count is holding, and how sure the bar's first beat is
    /// (grid.rs).
    fn gather_grid(&mut self, a: &Analysis) {
        if super::grid::HOLD_KNOWN {
            self.grid[0] = a.grid.hold;
            self.knows |= Self::HOLD;
        }
    }

    /// How sure the tempo's level is, and the odds of each (level.rs).
    fn gather_level(&mut self, _a: &Analysis) {}

    /// Another song coming, and mixed in; when this one began and how it
    /// came in (form.rs, mind.rs).
    fn gather_changes(&mut self, _a: &Analysis) {}

    /// How big the song is now, rising or falling, how far through, the
    /// last big part, what lifts or ends ahead, and the moment (arc.rs).
    fn gather_arc(&mut self, _a: &Analysis) {}

    /// The bar's place in its line of four and eight, the kind of part,
    /// how long it has played and which it is (phrase.rs, form.rs): each
    /// once it has been measured to be worth showing (`phrase::known`), and
    /// there is something to say of it.
    fn gather_phrase(&mut self, a: &Analysis) {
        for &bit in super::phrase::known() {
            match bit {
                Sense::PHRASE if a.phrase.counts() => (self.phrase, self.part[3]) = (a.phrase.shown, a.phrase.phrases),
                Sense::KIND if a.form.kind_sure > 0.0 => {
                    (self.part[0], self.part[1]) = (a.form.kind as f32, a.form.kind_sure)
                }
                Sense::PART_FOR if a.form.part_for > 0.0 => {
                    (self.part[2], self.part_no) = (a.form.part_for, a.form.part)
                }
                _ => continue,
            }
            self.knows |= bit;
        }
    }

    /// The harmony's tension, a chord about to change and how unexpected the
    /// last one was (pull.rs), how much the chord is to be believed, and the
    /// key changing (harmony.rs). Nothing before the harmony net has heard
    /// anything.
    fn gather_pull(&mut self, a: &Analysis) {
        let (chords, pull) = (&a.chords, &a.pull);
        if !chords.answered() {
            return;
        }
        self.chord_belief = chords.belief;
        (self.pull[0], self.pull[1]) = (pull.tension, pull.next);
        self.chords_per_bar = pull.per_bar;
        self.key_change[3] = pull.surprise;
        // (Long ago, where it has not changed.)
        self.key_change[0] = chords.key_age.clamp(0.0, 10.0);
        self.key_change[1] = chords
            .key_before
            .map_or(-1.0, |key| key.root as f32 + key.minor as u8 as f32 * 12.0);
        self.key_change[2] = chords.key_step as f32;
        self.knows |= Self::BELIEF | Self::TENSION | Self::CHORD_NEXT | Self::SURPRISE | Self::KEY_CHANGE;
    }

    /// Who plays the lead, a pad, chords or an arpeggio, and the shape of
    /// the tune (roles.rs, tune.rs).
    fn gather_roles(&mut self, _a: &Analysis) {}

    /// Whether somebody sings (the who net, as `Analysis::singing`).
    fn gather_singing(&mut self, _a: &Analysis) {}
}

impl Default for Sense {
    fn default() -> Self {
        Sense::UNKNOWN
    }
}

/// The bits of `Sense::knows`, one for each value or group of values that
/// is measured together, and the readers drivers and the readout use (by
/// name, never by row). Where a group is more than its name says: `PHRASE`
/// is the line's four numbers and the count of lines (`phrases`),
/// `LEAD_PITCH` the pitch and how long ago the lead note began
/// (`lead_note_age`), `TUNE_HEIGHT` the height and the tune's span
/// (`tune_span`), `MOMENT` the four and the count of peaks, `HOME` the age,
/// the strength and the count, `SONG_HOW` since when the song has played
/// and how it came in. (`tests::NUMBERS` and `REST` have each number's.)
#[allow(dead_code)] // (read as each value comes to be shown)
impl Sense {
    pub const SONG_NEW: u64 = 1 << 0;
    pub const SONG_MIXED: u64 = 1 << 1;
    pub const SONG_HOW: u64 = 1 << 2;
    pub const HEAR: u64 = 1 << 3;
    pub const HOLD: u64 = 1 << 4;
    pub const BAR_SURE: u64 = 1 << 5;
    pub const LEVEL: u64 = 1 << 6;
    pub const ARC: u64 = 1 << 7;
    pub const ARC_TREND: u64 = 1 << 8;
    pub const THROUGH: u64 = 1 << 9;
    pub const LAST: u64 = 1 << 10;
    pub const LIFT: u64 = 1 << 11;
    pub const END: u64 = 1 << 12;
    pub const FALL: u64 = 1 << 13;
    pub const MOMENT: u64 = 1 << 14;
    pub const PHRASE: u64 = 1 << 15;
    pub const KIND: u64 = 1 << 16;
    pub const PART_FOR: u64 = 1 << 17;
    pub const TENSION: u64 = 1 << 18;
    pub const CHORD_NEXT: u64 = 1 << 19;
    pub const HOME: u64 = 1 << 20;
    pub const KEY_CHANGE: u64 = 1 << 21;
    pub const SURPRISE: u64 = 1 << 22;
    pub const BELIEF: u64 = 1 << 23;
    pub const LEAD: u64 = 1 << 24;
    pub const PAD: u64 = 1 << 25;
    pub const COMP: u64 = 1 << 26;
    pub const ARP: u64 = 1 << 27;
    pub const SINGING: u64 = 1 << 28;
    pub const LEAD_PITCH: u64 = 1 << 29;
    pub const TUNE_HEIGHT: u64 = 1 << 30;
    pub const TUNE_SLOPE: u64 = 1 << 31;
    pub const TUNE_ARCH: u64 = 1 << 32;
    pub const LEAPS: u64 = 1 << 33;

    /// Whether every value of `bits` is known.
    pub fn knows(&self, bits: u64) -> bool {
        self.knows & bits == bits
    }

    /// How sure it is that another song is coming in, and that it is being
    /// mixed in, 0..1.
    pub fn song_new(&self) -> f32 {
        self.song_zw[0]
    }
    pub fn song_mixed(&self) -> f32 {
        self.song_zw[1]
    }

    /// How sure it is that what is heard is music, talk, or only the room.
    pub fn music(&self) -> f32 {
        self.hear[0]
    }
    pub fn talk(&self) -> f32 {
        self.hear[1]
    }
    pub fn room(&self) -> f32 {
        self.hear[2]
    }

    /// How firmly the count holds, 0..1; how sure the bar's first beat is;
    /// how sure the tempo's level is.
    pub fn hold(&self) -> f32 {
        self.grid[0]
    }
    pub fn bar_sure(&self) -> f32 {
        self.grid[1]
    }
    pub fn level_sure(&self) -> f32 {
        self.grid[2]
    }

    /// How big the song is now, for this song, 0..1; rising or falling,
    /// −1..1; how far through it is, 0..1; how sure this is its last big
    /// part.
    pub fn arc_now(&self) -> f32 {
        self.arc[0]
    }
    pub fn arc_trend(&self) -> f32 {
        self.arc[1]
    }
    pub fn through(&self) -> f32 {
        self.arc[2]
    }
    pub fn last(&self) -> f32 {
        self.arc[3]
    }

    /// Seconds to a lift (10: none foreseen), and how sure; the same for
    /// the end of the song.
    pub fn lift_in(&self) -> f32 {
        self.ahead[0]
    }
    pub fn lift_sure(&self) -> f32 {
        self.ahead[1]
    }
    pub fn end_in(&self) -> f32 {
        self.ahead[2]
    }
    pub fn end_sure(&self) -> f32 {
        self.ahead[3]
    }

    /// Seconds until the music falls away (10: none foreseen), and how sure.
    pub fn fall_in(&self) -> f32 {
        self.fall[0]
    }
    pub fn fall_sure(&self) -> f32 {
        self.fall[1]
    }

    /// How much the moment is a build, a peak, a breakdown or an outro.
    pub fn build(&self) -> f32 {
        self.moment[0]
    }
    pub fn peak(&self) -> f32 {
        self.moment[1]
    }
    pub fn breakdown(&self) -> f32 {
        self.moment[2]
    }
    pub fn outro(&self) -> f32 {
        self.moment[3]
    }

    /// Which bar of its line of eight the music is in, with the fraction
    /// of it gone (0 up to 8); how sure the lines of four are, and of
    /// eight; seconds to the next line of four (10: not known).
    pub fn bar_of_eight(&self) -> f32 {
        self.phrase[0]
    }
    pub fn sure4(&self) -> f32 {
        self.phrase[1]
    }
    pub fn sure8(&self) -> f32 {
        self.phrase[2]
    }
    pub fn line_in(&self) -> f32 {
        self.phrase[3]
    }

    /// The kind of part (of `form::KIND`, 0 none) and how sure; seconds it
    /// has played, from its start; lines of eight it has gone by.
    pub fn kind(&self) -> usize {
        self.part[0] as usize
    }
    pub fn kind_sure(&self) -> f32 {
        self.part[1]
    }
    pub fn part_for(&self) -> f32 {
        self.part[2]
    }
    pub fn phrases(&self) -> f32 {
        self.part[3]
    }

    /// The harmony's tension, 0..1; how sure a chord changes on the coming
    /// beat; seconds since it came home (10: long ago), and how strongly.
    pub fn tension(&self) -> f32 {
        self.pull[0]
    }
    pub fn chord_next(&self) -> f32 {
        self.pull[1]
    }
    pub fn home_age(&self) -> f32 {
        self.pull[2]
    }
    pub fn home_strength(&self) -> f32 {
        self.pull[3]
    }

    /// Seconds since the key changed (10: long ago); the key before, its
    /// tonic and whether minor (none, where it has not changed); the step,
    /// in semitones (−5..6); how surprising the last change of chord was.
    pub fn key_age(&self) -> f32 {
        self.key_change[0]
    }
    pub fn key_before(&self) -> Option<(u8, bool)> {
        let packed = self.key_change[1];
        (packed >= 0.0).then_some(((packed as u32 % 12) as u8, packed >= 12.0))
    }
    pub fn key_step(&self) -> f32 {
        self.key_change[2]
    }
    pub fn surprise(&self) -> f32 {
        self.key_change[3]
    }

    /// How sure it is that something plays a lead, a pad, chords (comp) or
    /// an arpeggio.
    pub fn lead_role(&self) -> f32 {
        self.roles[0]
    }
    pub fn pad(&self) -> f32 {
        self.roles[1]
    }
    pub fn comp(&self) -> f32 {
        self.roles[2]
    }
    pub fn arp(&self) -> f32 {
        self.roles[3]
    }

    /// How sure it is that somebody sings; the lead's pitch (MIDI, 0 for
    /// none); how high in its range, 0..1; rising or falling, −1..1.
    pub fn singing(&self) -> f32 {
        self.lead[0]
    }
    pub fn lead_pitch(&self) -> f32 {
        self.lead[1]
    }
    pub fn tune_height(&self) -> f32 {
        self.lead[2]
    }
    pub fn tune_slope(&self) -> f32 {
        self.lead[3]
    }

    /// The tune's span over its line, 0..1 (of two octaves); where its top
    /// fell, 0..1; seconds since a leap and since a lead note (10: long
    /// ago).
    pub fn tune_span(&self) -> f32 {
        self.tune[0]
    }
    pub fn tune_arch(&self) -> f32 {
        self.tune[1]
    }
    pub fn leap_age(&self) -> f32 {
        self.tune[2]
    }
    pub fn lead_note_age(&self) -> f32 {
        self.tune[3]
    }

    /// The names of every value, tab-separated, for a trace (`trace_row`).
    pub fn trace_header() -> String {
        let rows = [
            "uSongNew\tuSongMixed",
            "uHear.music\tuHear.talk\tuHear.room\tuHear.w",
            "uHold\tuBarSure\tuLevelSure\tgrid.w",
            "uArc\tuArcTrend\tuThrough\tuLast",
            "uLiftIn\tuLiftSure\tuEndIn\tuEndSure",
            "uMoment.build\tuMoment.peak\tuMoment.breakdown\tuMoment.outro",
            "uPhrase.bar\tuPhrase.sure4\tuPhrase.sure8\tuPhrase.line_in",
            "uKind\tuKindSure\tuPartFor\tuPhrases",
            "uTension\tuChordNext\tuHomeAge\tuHomeStrength",
            "uKeyAge\tuKeyWas\tuKeyStep\tuSurprise",
            "uLead\tuPad\tuComp\tuArp",
            "uSinging\tuLeadPitch\tuTuneHeight\tuTuneSlope",
            "uTuneSpan\tuTuneArch\tuLeapAge\tuLeadNoteAge",
            "fall_in\tfall_sure\tpeaks\tsong_length\thome_n\tchord_belief\tchords_per_bar\tkey_drift",
            "song_for\tcame_in\tpart_no\tfloor_db\tover_db\tdelay_s\tclipping",
            "level_odds.half\tlevel_odds.x1\tlevel_odds.x2\tlevel_odds.none\tknows\tunknowing",
        ];
        rows.join("\t")
    }

    /// Every value, tab-separated, as `trace_header` names them: each number
    /// in the fewest digits that say it exactly.
    pub fn trace_row(&self) -> String {
        let mut numbers: Vec<f32> = self.song_zw.to_vec();
        for row in [
            self.hear,
            self.grid,
            self.arc,
            self.ahead,
            self.moment,
            self.phrase,
            self.part,
            self.pull,
            self.key_change,
            self.roles,
            self.lead,
            self.tune,
        ] {
            numbers.extend(row);
        }
        numbers.extend(self.fall);
        let mut out: Vec<String> = numbers.iter().map(f32::to_string).collect();
        out.extend([
            self.peaks.to_string(),
            self.song_length.to_string(),
            self.home_n.to_string(),
            self.chord_belief.to_string(),
            self.chords_per_bar.to_string(),
            self.key_drift.to_string(),
            self.song_for.to_string(),
            self.came_in.to_string(),
            self.part_no.to_string(),
            self.floor_db.to_string(),
            self.over_db.to_string(),
            self.delay_s.to_string(),
            self.clipping.to_string(),
        ]);
        out.extend(self.level_odds.iter().map(f32::to_string));
        out.extend([format!("{:#x}", self.knows), (self.unknowing as u8).to_string()]);
        out.join("\t")
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::audio::ring::Tap;
    use crate::audio::survey::{Song, Surveyor};
    use crate::audio::{band, real};

    /// One of the numbers the presets are given of what is sensed, by every
    /// name it goes by.
    pub(crate) struct Number {
        /// What a preset has it as once `loadGlobals` has run
        /// (`shaders/preset_footer.wgsl`).
        pub preset: &'static str,
        /// Where it stands in `Globals`: in which row, and where in that.
        pub row: &'static str,
        pub at: usize,
        /// What a trace calls it (`Sense::trace_header`).
        pub trace: &'static str,
        /// The bit that says it is known (`Sense::knows`).
        pub bit: u64,
        /// How far apart it may be at one moment where the picture is drawn
        /// at one frame rate and at another.
        within: f32,
        /// What drivers and the readout read it by.
        pub read: fn(&Sense) -> f32,
    }

    /// (What each kind of number may be apart by: a share, one eased toward
    /// what it is in under half a second, by a frame of 60 a second; an age or
    /// a time to come, by two; a pitch, by a twentieth of a semitone; and a
    /// count or a name not at all.)
    const SHARE: f32 = 0.04;
    const SECONDS: f32 = 0.035;
    const PITCH: f32 = 0.05;
    const SAME: f32 = 0.0;

    const fn number(
        (preset, row, at): (&'static str, &'static str, usize),
        trace: &'static str,
        bit: u64,
        within: f32,
        read: fn(&Sense) -> f32,
    ) -> Number {
        Number {
            preset,
            row,
            at,
            trace,
            bit,
            within,
            read,
        }
    }

    /// The one table of them, which everything that names one, reads one or
    /// puts one anywhere is held to: here, and in the tests of the renderer,
    /// which packs them, and of the shaders, which unpack them.
    #[rustfmt::skip]
    pub(crate) const NUMBERS: [Number; 48] = [
        number(("uSongNew", "p", 2),                "uSongNew",          Sense::SONG_NEW,    SHARE,   Sense::song_new),
        number(("uSongMixed", "p", 3),              "uSongMixed",        Sense::SONG_MIXED,  SHARE,   Sense::song_mixed),
        number(("uHear.x", "hear", 0),              "uHear.music",       Sense::HEAR,        SHARE,   Sense::music),
        number(("uHear.y", "hear", 1),              "uHear.talk",        Sense::HEAR,        SHARE,   Sense::talk),
        number(("uHear.z", "hear", 2),              "uHear.room",        Sense::HEAR,        SHARE,   Sense::room),
        number(("uHold", "grid", 0),                "uHold",             Sense::HOLD,        SHARE,   Sense::hold),
        number(("uBarSure", "grid", 1),             "uBarSure",          Sense::BAR_SURE,    SHARE,   Sense::bar_sure),
        number(("uLevelSure", "grid", 2),           "uLevelSure",        Sense::LEVEL,       SHARE,   Sense::level_sure),
        number(("uArc", "arc", 0),                  "uArc",              Sense::ARC,         SHARE,   Sense::arc_now),
        number(("uArcTrend", "arc", 1),             "uArcTrend",         Sense::ARC_TREND,   SHARE,   Sense::arc_trend),
        number(("uThrough", "arc", 2),              "uThrough",          Sense::THROUGH,     SHARE,   Sense::through),
        number(("uLast", "arc", 3),                 "uLast",             Sense::LAST,        SHARE,   Sense::last),
        number(("uLiftIn", "ahead", 0),             "uLiftIn",           Sense::LIFT,        SECONDS, Sense::lift_in),
        number(("uLiftSure", "ahead", 1),           "uLiftSure",         Sense::LIFT,        SHARE,   Sense::lift_sure),
        number(("uEndIn", "ahead", 2),              "uEndIn",            Sense::END,         SECONDS, Sense::end_in),
        number(("uEndSure", "ahead", 3),            "uEndSure",          Sense::END,         SHARE,   Sense::end_sure),
        number(("uMoment.x", "moment", 0),          "uMoment.build",     Sense::MOMENT,      SHARE,   Sense::build),
        number(("uMoment.y", "moment", 1),          "uMoment.peak",      Sense::MOMENT,      SHARE,   Sense::peak),
        number(("uMoment.z", "moment", 2),          "uMoment.breakdown", Sense::MOMENT,      SHARE,   Sense::breakdown),
        number(("uMoment.w", "moment", 3),          "uMoment.outro",     Sense::MOMENT,      SHARE,   Sense::outro),
        number(("uPhrase.x", "phrase", 0),          "uPhrase.bar",       Sense::PHRASE,      SHARE,   Sense::bar_of_eight),
        number(("uPhrase.y", "phrase", 1),          "uPhrase.sure4",     Sense::PHRASE,      SHARE,   Sense::sure4),
        number(("uPhrase.z", "phrase", 2),          "uPhrase.sure8",     Sense::PHRASE,      SHARE,   Sense::sure8),
        number(("uPhrase.w", "phrase", 3),          "uPhrase.line_in",   Sense::PHRASE,      SECONDS, Sense::line_in),
        number(("uKind", "part", 0),                "uKind",             Sense::KIND,        SAME,    |s| s.kind() as f32),
        number(("uKindSure", "part", 1),            "uKindSure",         Sense::KIND,        SHARE,   Sense::kind_sure),
        number(("uPartFor", "part", 2),             "uPartFor",          Sense::PART_FOR,    SECONDS, Sense::part_for),
        number(("uPhrases", "part", 3),             "uPhrases",          Sense::PHRASE,      SAME,    Sense::phrases),
        number(("uTension", "pull", 0),             "uTension",          Sense::TENSION,     SHARE,   Sense::tension),
        number(("uChordNext", "pull", 1),           "uChordNext",        Sense::CHORD_NEXT,  SHARE,   Sense::chord_next),
        number(("uHomeAge", "pull", 2),             "uHomeAge",          Sense::HOME,        SECONDS, Sense::home_age),
        number(("uHomeStrength", "pull", 3),        "uHomeStrength",     Sense::HOME,        SHARE,   Sense::home_strength),
        number(("uKeyAge", "key_change", 0),        "uKeyAge",           Sense::KEY_CHANGE,  SECONDS, Sense::key_age),
        // (A preset has the two of it apart: uKeyWasTonic, uKeyWasMinor.)
        number(("uKeyWas", "key_change", 1),        "uKeyWas",           Sense::KEY_CHANGE,  SAME,    key_was),
        number(("uKeyStep", "key_change", 2),       "uKeyStep",          Sense::KEY_CHANGE,  SAME,    Sense::key_step),
        number(("uSurprise", "key_change", 3),      "uSurprise",         Sense::SURPRISE,    SHARE,   Sense::surprise),
        number(("uLead", "roles", 0),               "uLead",             Sense::LEAD,        SHARE,   Sense::lead_role),
        number(("uPad", "roles", 1),                "uPad",              Sense::PAD,         SHARE,   Sense::pad),
        number(("uComp", "roles", 2),               "uComp",             Sense::COMP,        SHARE,   Sense::comp),
        number(("uArp", "roles", 3),                "uArp",              Sense::ARP,         SHARE,   Sense::arp),
        number(("uSinging", "lead", 0),             "uSinging",          Sense::SINGING,     SHARE,   Sense::singing),
        number(("uLeadPitch", "lead", 1),           "uLeadPitch",        Sense::LEAD_PITCH,  PITCH,   Sense::lead_pitch),
        number(("uTuneHeight", "lead", 2),          "uTuneHeight",       Sense::TUNE_HEIGHT, SHARE,   Sense::tune_height),
        number(("uTuneSlope", "lead", 3),           "uTuneSlope",        Sense::TUNE_SLOPE,  SHARE,   Sense::tune_slope),
        number(("uTuneSpan", "tune", 0),            "uTuneSpan",         Sense::TUNE_HEIGHT, SHARE,   Sense::tune_span),
        number(("uTuneArch", "tune", 1),            "uTuneArch",         Sense::TUNE_ARCH,   SHARE,   Sense::tune_arch),
        number(("uLeapAge", "tune", 2),             "uLeapAge",          Sense::LEAPS,       SECONDS, Sense::leap_age),
        number(("uLeadNoteAge", "tune", 3),         "uLeadNoteAge",      Sense::LEAD_PITCH,  SECONDS, Sense::lead_note_age),
    ];

    /// The key before, packed as the row holds it, by what reads it.
    fn key_was(s: &Sense) -> f32 {
        s.key_before()
            .map_or(-1.0, |(tonic, minor)| tonic as f32 + if minor { 12.0 } else { 0.0 })
    }

    /// The rest of what a trace holds, which no preset is given.
    struct Rest {
        /// What the trace calls it, and the bit that says it is known (none
        /// where the number says by itself that it is not, or is a plain
        /// measure of how the sound comes in).
        trace: &'static str,
        bit: u64,
        /// How far apart it may be, as a number the presets are given.
        within: f32,
        /// Says something there that is not what it says unknown.
        say: fn(&mut Sense),
    }

    const fn rest(trace: &'static str, bit: u64, within: f32, say: fn(&mut Sense)) -> Rest {
        Rest {
            trace,
            bit,
            within,
            say,
        }
    }

    #[rustfmt::skip]
    const REST: [Rest; 23] = [
        rest("uHear.w",         0,               SAME,    |s| s.hear[3] = 20.0),
        rest("grid.w",          0,               SAME,    |s| s.grid[3] = 20.0),
        rest("fall_in",         Sense::FALL,     SECONDS, |s| s.fall[0] = 20.0),
        rest("fall_sure",       Sense::FALL,     SHARE,   |s| s.fall[1] = 20.0),
        rest("peaks",           Sense::MOMENT,   SAME,    |s| s.peaks = 20),
        rest("song_length",     0,               SECONDS, |s| s.song_length = 20.0),
        rest("home_n",          Sense::HOME,     SAME,    |s| s.home_n = 20),
        rest("chord_belief",    Sense::BELIEF,   SHARE,   |s| s.chord_belief = 20.0),
        rest("chords_per_bar",  0,               SHARE,   |s| s.chords_per_bar = 20.0),
        rest("key_drift",       0,               SHARE,   |s| s.key_drift = 20.0),
        rest("song_for",        Sense::SONG_HOW, SECONDS, |s| s.song_for = 20.0),
        rest("came_in",         Sense::SONG_HOW, SAME,    |s| s.came_in = 20),
        rest("part_no",         Sense::PART_FOR, SAME,    |s| s.part_no = 20),
        rest("floor_db",        0,               0.1,     |s| s.floor_db = 20.0),
        rest("over_db",         0,               0.1,     |s| s.over_db = 20.0),
        rest("delay_s",         0,               0.001,   |s| s.delay_s = 20.0),
        rest("clipping",        0,               0.01,    |s| s.clipping = 20.0),
        // (The beat felt is at half the pulse heard, at it, at twice it, or
        // at none of these: in this order, as the net's answers are.)
        rest("level_odds.half", Sense::LEVEL,    SHARE,   |s| s.level_odds[0] = 20.0),
        rest("level_odds.x1",   Sense::LEVEL,    SHARE,   |s| s.level_odds[1] = 20.0),
        rest("level_odds.x2",   Sense::LEVEL,    SHARE,   |s| s.level_odds[2] = 20.0),
        rest("level_odds.none", Sense::LEVEL,    SHARE,   |s| s.level_odds[3] = 20.0),
        rest("knows",           0,               SAME,    |s| s.knows = 20),
        rest("unknowing",       0,               SAME,    |s| s.unknowing = true),
    ];

    /// Every value of a trace in the order it has them: its name, the bit
    /// that says it is known and how far apart it may be.
    fn traced() -> Vec<(String, u64, f32)> {
        let given = NUMBERS.iter().map(|n| (n.trace, n.bit, n.within));
        let rest = REST.iter().map(|r| (r.trace, r.bit, r.within));
        let all: Vec<(&str, u64, f32)> = given.chain(rest).collect();
        let named: Vec<(String, u64, f32)> = Sense::trace_header()
            .split('\t')
            .map(|name| {
                let of: Vec<_> = all.iter().filter(|value| value.0 == name).collect();
                assert_eq!(of.len(), 1, "{name} is in the tables {} times", of.len());
                (name.to_owned(), of[0].1, of[0].2)
            })
            .collect();
        assert_eq!(named.len(), all.len(), "the tables name what no trace does");
        named
    }

    /// The values of a trace row.
    pub(crate) fn values(s: &Sense) -> Vec<String> {
        s.trace_row().split('\t').map(str::to_owned).collect()
    }

    /// What `s` says that is not what it would say unknown, with no bit set
    /// to say it is known: a part gathered it and forgot the bit, and whoever
    /// asks first takes it for unknown.
    fn unbacked(s: &Sense) -> Vec<String> {
        let (now, unknown) = (values(s), values(&Sense::UNKNOWN));
        traced()
            .into_iter()
            .zip(now.into_iter().zip(unknown))
            .filter(|((_, bit, _), (now, unknown))| *bit != 0 && now != unknown && !s.knows(*bit))
            .map(|((name, ..), _)| name)
            .collect()
    }

    /// Puts `x` where `s` holds the number `n`.
    pub(crate) fn put(s: &mut Sense, n: &Number, x: f32) {
        let row: &mut [f32] = match n.row {
            // (The first two of that row are the songs told, the form's.)
            "p" => return s.song_zw[n.at - 2] = x,
            "hear" => &mut s.hear,
            "grid" => &mut s.grid,
            "arc" => &mut s.arc,
            "ahead" => &mut s.ahead,
            "moment" => &mut s.moment,
            "phrase" => &mut s.phrase,
            "part" => &mut s.part,
            "pull" => &mut s.pull,
            "key_change" => &mut s.key_change,
            "roles" => &mut s.roles,
            "lead" => &mut s.lead,
            "tune" => &mut s.tune,
            row => panic!("{row} is no row of what is sensed"),
        };
        row[n.at] = x;
    }

    /// Each number stands in a place of its own, and is read there by the
    /// reader that has its name and traced there by its name; and one that
    /// says something has the bit that says it is known, or it is found out.
    #[test]
    fn each_number_is_read_and_traced_by_its_name() {
        let names: Vec<String> = traced().into_iter().map(|value| value.0).collect();
        // What a trace of `s` says otherwise than where nothing is known.
        let said = |s: &Sense| -> Vec<&String> {
            names
                .iter()
                .zip(values(s).into_iter().zip(values(&Sense::UNKNOWN)))
                .filter(|(_, (now, unknown))| now != unknown)
                .map(|(name, _)| name)
                .collect()
        };
        for n in &NUMBERS {
            // (A number no other has; the key before is packed, and 20 is
            // A flat minor.)
            let x = 20.0;
            let mut s = Sense::UNKNOWN;
            put(&mut s, n, x);
            assert_eq!((n.read)(&s), x, "{} is read elsewhere", n.trace);
            assert_eq!(said(&s), [n.trace]);
            assert_eq!(unbacked(&s), [n.trace]);
            s.knows = n.bit;
            assert_eq!(unbacked(&s), [""; 0]);
            assert_eq!(n.bit.count_ones(), 1, "{} has one bit", n.trace);
        }
        for r in &REST {
            let mut s = Sense::UNKNOWN;
            (r.say)(&mut s);
            assert_eq!(said(&s), [r.trace]);
        }
        assert_eq!(unbacked(&Sense::UNKNOWN), [""; 0]);
    }

    /// Nothing is known before anything has been heard, and what is not
    /// known reads as `UNKNOWN` says; `unknowing` keeps it so.
    #[test]
    fn nothing_is_sensed_before_it_is_heard() {
        let mut a = Analysis::new();
        assert_eq!(a.sense, Sense::UNKNOWN);
        a.gather_sense();
        assert_eq!(a.sense, Sense::UNKNOWN);
        a.sense.unknowing = true;
        a.sense.hear = [1.0; 4];
        a.gather_sense();
        assert_eq!(
            a.sense,
            Sense {
                unknowing: true,
                ..Sense::UNKNOWN
            }
        );
        assert_eq!(Sense::default(), Sense::UNKNOWN);
        assert_eq!(Sense::UNKNOWN.key_before(), None);
    }

    /// What is sensed of `audio` (48 kHz, stereo) by the analyzer the app
    /// listens with, played as a display of `fps` frames a second hears it:
    /// each frame's update, then `follow`, with what is known of it where it
    /// is a file heard through before (`file`). At every twelfth of a second:
    /// the moments at which the frames of 60, 144 and 240 a second all end.
    fn sensed(audio: &[f32], file: Option<&Song>, fps: f32) -> Vec<Sense> {
        let tap = Tap::new();
        let mut a = Analysis::new().mindful();
        a.songs_by_ear(file.is_none());
        if file.is_some() {
            a.expect_song();
        }
        let (mut played, mut out) = (0, Vec::new());
        let every = (fps / 12.0).round() as usize;
        let rate = band::RATE as f64;
        for frame in 0..((audio.len() / 2) as f64 / rate * fps as f64) as usize {
            let until = ((frame + 1) as f64 * rate / fps as f64).round() as usize;
            tap.push_interleaved(&audio[2 * played..2 * until], 2);
            played = until;
            a.update(Some(&tap), 1.0 / fps);
            a.follow(file.and_then(|song| song.at(a.heard_to() as f64 / rate)));
            let unbacked = unbacked(&a.sense);
            assert!(unbacked.is_empty(), "{unbacked:?} said, and not said to be known");
            if (frame + 1) % every == 0 {
                out.push(a.sense);
            }
        }
        out
    }

    /// What is sensed of `audio` is the same at 60, 144 and 240 frames a
    /// second, at the moments all of them draw (twelve a second), each value
    /// as near as the tables say it must be at all but `but_for` of them.
    fn sensed_alike(audio: &[f32], file: Option<&Song>, but_for: usize) {
        const FPS: [f32; 3] = [60.0, 144.0, 240.0];
        let traces = real::each(&FPS, |&fps| sensed(audio, file, fps));
        let traced = traced();
        for (fps, trace) in FPS.iter().zip(&traces).skip(1) {
            assert_eq!(trace.len(), traces[0].len());
            let mut unlike = vec![0; traced.len()];
            for (k, (s, at60)) in trace.iter().zip(&traces[0]).enumerate() {
                let pairs = values(s).into_iter().zip(values(at60));
                for (((name, _, within), (x, y)), unlike) in traced.iter().zip(pairs).zip(&mut unlike) {
                    let number = |x: &str| x.parse::<f32>().unwrap_or(f32::NAN);
                    let mut apart = (number(&x) - number(&y)).abs();
                    // (The line of eight goes round: its last bar's end is
                    // its first's beginning.)
                    if name == "uPhrase.bar" {
                        apart = apart.min(8.0 - apart);
                    }
                    let alike = x == y || apart <= *within;
                    *unlike += usize::from(!alike);
                    assert!(
                        *unlike <= but_for,
                        "{name} is {x} at {fps} fps, {:.3} s in, and {y} at 60",
                        (k + 1) as f32 / 12.0
                    );
                }
            }
        }
    }

    /// What is sensed is the same whether the picture is drawn 60, 144 or
    /// 240 times a second: what eases or counts down does so where it is
    /// heard, or by the frames' time. The demo track, after a silence, and
    /// then one of the band's songs cut in, which goes over from its verse
    /// to its chorus after nine seconds.
    #[test]
    fn the_demo_is_sensed_alike_at_every_frame_rate() {
        let at = |seconds: f32| 2 * (seconds * band::RATE as f32) as usize;
        let mut audio = vec![0.0f32; at(1.5) + at(12.0)];
        crate::audio::demo::DemoSynth::new(band::RATE).render(&mut audio[at(1.5)..]);
        audio.extend(&band::song("pop").audio[at(7.5)..at(27.5)]);
        sensed_alike(&audio, None, 0);
    }

    /// And so it is where the music is a file heard through before, whose
    /// parts to come are known; but for a beat of it. (What is told as a
    /// beat begins goes by the count as the last frame had it, how firmly
    /// it is held included: of the beat before at one rate, and at another,
    /// whose frame fell just after, of the new one.)
    #[test]
    fn a_file_is_sensed_alike_at_every_frame_rate() {
        let audio = &band::song("pop").audio[..2 * 24 * band::RATE as usize];
        let (mut song, mut surveyor) = (Song::new(1), Surveyor::new());
        surveyor.hear(audio, &mut song);
        surveyor.finish(&mut song);
        // (A beat, at 116 a minute, is seen at seven moments at most.)
        sensed_alike(audio, Some(&song), 7);
    }

    /// A trace names every value it prints.
    #[test]
    fn a_trace_names_every_value() {
        let names = Sense::trace_header().split('\t').count();
        let values = Sense::UNKNOWN.trace_row().split('\t').count();
        assert_eq!(names, values);
    }

    /// The key before is packed as the shaders unpack it: −1 for none,
    /// else the tonic, 12 more if it was minor.
    #[test]
    fn the_key_before_unpacks_as_the_shaders_unpack_it() {
        let packed = |p: f32| {
            Sense {
                key_change: [0.0, p, 0.0, 0.0],
                ..Sense::UNKNOWN
            }
            .key_before()
        };
        assert_eq!(packed(-1.0), None);
        assert_eq!(packed(9.0), Some((9, false)));
        assert_eq!(packed(21.0), Some((9, true)));
        assert_eq!(packed(0.0), Some((0, false)));
    }
}
