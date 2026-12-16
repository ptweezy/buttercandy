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
    /// How likely each level of the tempo is: as heard, twice, half, a
    /// third more or less.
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
    fn gather_hearing(&mut self, _a: &Analysis) {}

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
    /// how long it has played and which it is (phrase.rs, form.rs).
    fn gather_phrase(&mut self, _a: &Analysis) {}

    /// The harmony's tension and pull home, and the key changing (pull.rs,
    /// harmony.rs).
    fn gather_pull(&mut self, _a: &Analysis) {}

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
/// name, never by row).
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
            "level_odds.x1\tlevel_odds.x2\tlevel_odds.half\tlevel_odds.third\tknows\tunknowing",
        ];
        rows.join("\t")
    }

    /// Every value, tab-separated, as `trace_header` names them.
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
        let mut out: Vec<String> = numbers.iter().map(|x| format!("{x:.4}")).collect();
        out.extend([
            self.peaks.to_string(),
            format!("{:.4}", self.song_length),
            self.home_n.to_string(),
            format!("{:.4}", self.chord_belief),
            format!("{:.4}", self.chords_per_bar),
            format!("{:.4}", self.key_drift),
            format!("{:.4}", self.song_for),
            self.came_in.to_string(),
            self.part_no.to_string(),
            format!("{:.4}", self.floor_db),
            format!("{:.4}", self.over_db),
            format!("{:.4}", self.delay_s),
            format!("{:.4}", self.clipping),
        ]);
        out.extend(self.level_odds.iter().map(|x| format!("{x:.4}")));
        out.extend([format!("{:#x}", self.knows), (self.unknowing as u8).to_string()]);
        out.join("\t")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// What is sensed of the demo track, played as a display of `fps`
    /// frames a second hears it (each frame's update, then `follow`, as
    /// the app does), at every twelfth of a second: the moments at which
    /// the frames of 60, 144 and 240 a second all end.
    fn sensed(fps: f32, seconds: f32) -> Vec<Sense> {
        let tap = crate::audio::ring::Tap::new();
        let mut a = Analysis::new();
        let mut synth = crate::audio::demo::DemoSynth::new(48_000);
        let (mut audio, mut played, mut out) = (Vec::new(), 0, Vec::new());
        let every = (fps / 12.0).round() as usize;
        for frame in 0..(seconds * fps) as usize {
            let until = ((frame + 1) as f64 * 48_000.0 / fps as f64).round() as usize;
            audio.resize((until - played) * 2, 0.0f32);
            played = until;
            synth.render(&mut audio);
            tap.push_interleaved(&audio, 2);
            a.update(Some(&tap), 1.0 / fps);
            a.follow(None);
            if (frame + 1) % every == 0 {
                out.push(a.sense);
            }
        }
        out
    }

    /// What is sensed is the same whether the picture is drawn 60, 144 or
    /// 240 times a second, at the moments all of them draw: what eases or
    /// counts down does so where it is heard, or by the frames' time. (A
    /// value counted down a frame at a time may be a frame apart; one eased
    /// frame by frame, a little more.)
    #[test]
    fn the_demo_is_sensed_alike_at_every_frame_rate() {
        let near = |a: f32, b: f32| (a - b).abs() <= 0.03 + 0.02 * a.abs().max(b.abs());
        let traces = [60.0, 144.0, 240.0].map(|fps| sensed(fps, 20.0));
        for (fps, trace) in [144, 240].into_iter().zip(&traces[1..]) {
            assert_eq!(trace.len(), traces[0].len());
            for (k, (s, at60)) in trace.iter().zip(&traces[0]).enumerate() {
                let when = format!("at {fps} fps, {:.3} s in", (k + 1) as f32 / 12.0);
                let numbers = |s: &Sense| -> Vec<f32> {
                    let rows = [
                        s.hear,
                        s.grid,
                        s.arc,
                        s.ahead,
                        s.moment,
                        s.phrase,
                        s.part,
                        s.pull,
                        s.key_change,
                        s.roles,
                        s.lead,
                        s.tune,
                        s.level_odds,
                    ];
                    let mut all: Vec<f32> = rows.concat();
                    all.extend(s.song_zw.iter().chain(&s.fall));
                    all.extend([
                        s.song_length,
                        s.chord_belief,
                        s.chords_per_bar,
                        s.key_drift,
                        s.song_for,
                        s.floor_db,
                        s.over_db,
                        s.delay_s,
                        s.clipping,
                    ]);
                    all
                };
                for (i, (x, y)) in numbers(s).into_iter().zip(numbers(at60)).enumerate() {
                    assert!(near(x, y), "value {i} is {x} {when}, {y} at 60");
                }
                let counts = |s: &Sense| (s.peaks, s.home_n, s.came_in, s.part_no, s.knows, s.unknowing);
                assert_eq!(counts(s), counts(at60), "{when}");
            }
        }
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
