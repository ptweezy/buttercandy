//! The pull of the harmony: its tension, a chord about to change, coming
//! home and how strongly, and how surprising a change was. Not heard yet:
//! `Sense` reads it as unknown.

use super::analysis::Analysis;
use super::survey::Known;

/// What is heard of the harmony's pull (`Sense::pull`, `key_change`).
#[derive(Default)]
pub struct Pull {}

impl Analysis {
    /// A hop of the music, after the nets (which have something new to say
    /// only where a look came in it: `chord_answer` is the last look's).
    pub(super) fn hear_pull(&mut self) {}

    /// Another song began `ago` seconds back: what was heard since is the
    /// new song's, to keep (see `begin_song_parts` in analysis.rs).
    pub(super) fn begin_song_pull(&mut self, _ago: f32) {}

    /// A frame of the picture, `dt` seconds long, with what is `known` of
    /// a file heard through before.
    pub(super) fn follow_pull(&mut self, _known: &Option<Known>, _dt: f32) {}
}
