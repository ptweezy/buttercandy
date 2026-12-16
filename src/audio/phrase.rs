//! Phrases: the bars as lines of four and eight, where the music is in its
//! line and how sure of the lines. Not heard yet: `Sense` reads it as
//! unknown.

use super::analysis::Analysis;
use super::survey::Known;

/// What is heard of the lines the bars make (`Sense::phrase`).
#[derive(Default)]
pub struct Phrase {}

impl Analysis {
    /// A hop of the music, after the nets (which have something new to say
    /// only where a look came in it).
    pub(super) fn hear_phrase(&mut self) {}

    /// Another song began `ago` seconds back: what was heard since is the
    /// new song's, to keep (see `begin_song_parts` in analysis.rs).
    pub(super) fn begin_song_phrase(&mut self, _ago: f32) {}

    /// A frame of the picture, `dt` seconds long, with what is `known` of
    /// a file heard through before.
    pub(super) fn follow_phrase(&mut self, _known: &Option<Known>, _dt: f32) {}
}
