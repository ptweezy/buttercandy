//! Who does what: whether something plays a lead, a pad, chords (comp) or
//! an arpeggio. Not heard yet: `Sense` reads it as unknown.

use super::analysis::Analysis;
use super::looks::Look;

/// What is heard of the parts the instruments play (`Sense::roles`).
#[derive(Default)]
pub struct Roles {}

impl Analysis {
    /// A look at the music, where the analyzer has a mind (after it).
    pub(super) fn hear_roles(&mut self, _look: &Look) {}

    /// Another song began `ago` seconds back: what was heard since is the
    /// new song's, to keep (see `begin_song_parts` in analysis.rs).
    pub(super) fn begin_song_roles(&mut self, _ago: f32) {}

    /// A note is confirmed, where the analyzer has a mind (so not in a
    /// survey or the scorer ahead, where none of this is heard). `pitch` is
    /// a MIDI note number with its fraction (60 is middle C, 69 the A
    /// above it; an octave is 12), or 0 where it could not be told; `hard`
    /// is how hard it was struck, 0..1 against the hardest lately; `at` is
    /// when it was confirmed, in seconds of music heard (`Analysis::time`),
    /// a few hundredths after it sounded. (Two confirmed in one hop have
    /// the same `at`, the first struck handed on first.)
    ///
    /// The pitch is the first guess. A voice slides up to its note, and so
    /// `note_pitch` follows it for `FOLLOW` longer: where it settled stands
    /// there by then, the newest note's first, until four more have come.
    ///
    /// Called before another song that is told in the same hop: that song's
    /// `begin_song_roles` follows. (And before `hear_roles` is told of a
    /// look up to six hops older than the note.)
    pub(super) fn hear_note(&mut self, _pitch: f32, _hard: f32, _at: f64) {}
}
