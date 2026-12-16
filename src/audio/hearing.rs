//! What is heard, besides the music itself: whether it is music, talk or
//! only the room, and how the sound comes in (through a microphone, how far
//! the music stands over the room, whether it clips; the delay the system
//! reports). Not heard yet: `Sense` reads it as unknown.

use super::analysis::Analysis;

/// What is heard besides the music (`Sense::hear` and the readout's
/// Hearing row).
#[derive(Default)]
pub struct Hearing {}

impl Analysis {
    /// Another song has begun.
    pub(super) fn begin_song_hearing(&mut self) {}
}
