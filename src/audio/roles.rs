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

    /// A note of the tune is confirmed: its pitch (Hz, 0 where it could not
    /// be told; `note_pitch`) and when, in seconds of music heard.
    pub(super) fn hear_note(&mut self, _pitch: f32, _at: f64) {}
}
