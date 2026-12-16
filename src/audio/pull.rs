//! The pull of the harmony: its tension, a chord about to change, coming
//! home and how strongly, and how surprising a change was. Not heard yet:
//! `Sense` reads it as unknown.

use super::analysis::Analysis;
use super::survey::Known;

/// What is heard of the harmony's pull (`Sense::pull`, `key_change`).
#[derive(Default)]
pub struct Pull {}

impl Analysis {
    /// A hop of the music, after the nets.
    pub(super) fn hear_pull(&mut self) {}

    /// Another song has begun.
    pub(super) fn begin_song_pull(&mut self) {}

    /// A frame of the picture, `dt` seconds long, with what is `known` of
    /// a file heard through before.
    pub(super) fn follow_pull(&mut self, _known: &Option<Known>, _dt: f32) {}
}
