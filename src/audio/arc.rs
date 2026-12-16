//! The song's arc: how big it is now for this song, rising or falling, how
//! far through, its last big part, what lifts or ends ahead, and the moment
//! (a build, a peak, a breakdown, the outro). Not heard yet: `Sense` reads
//! it as unknown.

use super::analysis::Analysis;
use super::looks::Look;
use super::survey::Known;

/// What is heard of the song's arc (`Sense::arc`, `ahead`, `moment`).
#[derive(Default)]
pub struct Arc {}

impl Analysis {
    /// A look at the music, after the other nets'.
    pub(super) fn hear_arc(&mut self, _look: &Look) {}

    /// Another song began `ago` seconds back: what was heard since is the
    /// new song's, to keep (see `begin_song_parts` in analysis.rs).
    pub(super) fn begin_song_arc(&mut self, _ago: f32) {}

    /// A frame of the picture, `dt` seconds long, with what is `known` of
    /// a file heard through before.
    pub(super) fn follow_arc(&mut self, _known: &Option<Known>, _dt: f32) {}
}
