//! The tempo's level: whether the beat felt is the one counted, or twice or
//! half as fast (or a third more or less), and how sure of that. Not heard
//! yet: `Sense` reads it as unknown, and the grid counts as it always has.

use super::analysis::Analysis;
use super::looks::Look;
use super::survey::Known;

/// What is heard of the tempo's level (`Sense::level_sure` and the odds).
#[derive(Default)]
pub struct Level {}

impl Analysis {
    /// A look at the music, after the pulse net's.
    pub(super) fn hear_level(&mut self, _look: &Look) {}

    /// Another song has begun.
    pub(super) fn begin_song_level(&mut self) {}

    /// A frame of the picture, `dt` seconds long, with what is `known` of
    /// a file heard through before.
    pub(super) fn follow_level(&mut self, _known: &Option<Known>, _dt: f32) {}
}
