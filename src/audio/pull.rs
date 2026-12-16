//! The pull of the harmony: its tension, a chord about to change, coming
//! home and how strongly, and how surprising a change was. So far only
//! what they will stand on is heard (the chord settled, the key song by
//! song in harmony.rs): `Sense` reads the pull as unknown.

use super::analysis::Analysis;
use super::harmony::Chord;
use super::survey::Known;

/// Whether the harmony net begins again after a silence, as the pulse net
/// does: it hears the last 25 seconds, and what sounded before a silence
/// says little of what sounds after it. Off until the grid's nets begin
/// again in the silence itself, which this is to follow.
const AFRESH: bool = false;

/// How long a beat lasts where the grid has no tempo (seconds).
const NO_TEMPO_BEAT: f32 = 0.5;

/// What is heard of the harmony's pull (`Sense::pull`, `key_change`).
#[derive(Default)]
pub struct Pull {
    /// The chord settled: a chord told settles once it has held a beat, so
    /// a passing chord makes no change. The one settled before it, and when
    /// it began (by the analyzer's clock), dated back to when its notes took
    /// over.
    pub settled: Chord,
    pub settled_before: Chord,
    pub settled_since: f64,
}

impl Pull {
    /// The chord told now has held `held` seconds, where a beat lasts
    /// `beat`; it is `now` by the analyzer's clock. Whether it settled.
    fn settle(&mut self, chord: Chord, held: f32, beat: f32, now: f64) -> bool {
        if chord == self.settled || held < beat {
            return false;
        }
        self.settled_before = self.settled;
        self.settled = chord;
        self.settled_since = now - held as f64;
        true
    }
}

/// Whether the harmony net begins again after a silence (a test may say).
fn afresh() -> bool {
    #[cfg(test)]
    {
        std::env::var("BUTTERCANDY_CHORDS_AFRESH").map_or(AFRESH, |v| v != "0")
    }
    #[cfg(not(test))]
    AFRESH
}

impl Analysis {
    /// A hop of the music, after the nets.
    pub(super) fn hear_pull(&mut self) {
        // The harmony net's whole answer to the last look.
        self.chords.hear_net(&self.chord_answer);
        // (After a silence it may hear afresh.)
        if self.grid.after_a_silence()
            && afresh()
            && let Some(net) = &mut self.chord_net
        {
            net.begin_again();
        }
        let beat = if self.grid.tempo > 0.0 {
            60.0 / self.grid.tempo
        } else {
            NO_TEMPO_BEAT
        };
        self.pull.settle(self.chords.chord, self.chords.held, beat, self.time);
    }

    /// Another song has begun: the key heard song by song starts over. The
    /// harmony net's word on it counts in full at once where a silence came
    /// before the song, and builds up otherwise: it still hears the song
    /// before.
    pub(super) fn begin_song_pull(&mut self) {
        let after_a_silence = self.grid.after_a_silence();
        self.chords.begin_song(!after_a_silence);
    }

    /// A frame of the picture, `dt` seconds long, with what is `known` of
    /// a file heard through before.
    pub(super) fn follow_pull(&mut self, _known: &Option<Known>, _dt: f32) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_passing_chord_never_settles() {
        let (c, f, g) = (
            Chord { root: 0, minor: false },
            Chord { root: 5, minor: false },
            Chord { root: 7, minor: false },
        );
        let mut pull = Pull::default();
        // C is where it starts; F for a beat and more settles, dated back.
        assert!(!pull.settle(c, 2.0, 0.5, 2.0));
        assert!(pull.settle(f, 0.6, 0.5, 10.0));
        assert_eq!((pull.settled, pull.settled_before), (f, c));
        assert!((pull.settled_since - 9.4).abs() < 1e-6);
        // G for less than a beat makes no change, nor F again after it.
        assert!(!pull.settle(g, 0.3, 0.5, 11.0));
        assert!(!pull.settle(f, 0.1, 0.5, 11.2));
        assert_eq!(pull.settled, f);
        // G held a beat does.
        assert!(pull.settle(g, 0.5, 0.5, 13.0));
        assert_eq!((pull.settled, pull.settled_before), (g, f));
    }
}
