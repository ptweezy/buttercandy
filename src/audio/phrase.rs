//! Phrases: the bars as lines of four and eight, where the music is in its
//! line and how sure of the lines. Not heard yet: `Sense` reads it as
//! unknown.

use super::analysis::Analysis;
use super::survey::Known;

/// What is heard of the lines the bars make (`Sense::phrase`).
#[derive(Default)]
pub struct Phrase {}

impl Analysis {
    /// A hop of the music, after the nets.
    pub(super) fn hear_phrase(&mut self) {}

    /// Another song has begun.
    pub(super) fn begin_song_phrase(&mut self) {}

    /// A frame of the picture, `dt` seconds long, with what is `known` of
    /// a file heard through before.
    pub(super) fn follow_phrase(&mut self, _known: &Option<Known>, _dt: f32) {}
}
