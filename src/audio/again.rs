//! A song heard again from where it began.
//!
//! Where one song runs straight into the next, the next is told some
//! seconds after it began (mind.rs), and by then the nets that follow the
//! music (net.rs) have heard the end of one song and the beginning of
//! another as one piece of music. They were taught on songs that each began
//! with nothing before them, and what they make of two run together is of
//! neither: measured, the pulse net goes on counting the old song for
//! seconds after the new one is told, as sure as ever, and the form net
//! names the new one's parts right about half as often as it does those of
//! a song heard alone.
//!
//! So the looks of the last seconds are kept, and once a song is told, each
//! of those nets begins again and hears them from where the song began, as
//! if it had begun with nothing before it: a few looks at every hop, so
//! that no frame of the picture waits for it, until the net has heard all
//! that has sounded. What the pulse net then says of those looks takes the
//! place of what it had said of them, wherever the grid still weighs that;
//! and the form has the form net's word on each, as it would have had it as
//! they sounded. The grid itself does at a told song what it always did
//! (`Grid::another_song`): measured, with all the analyzer begun again
//! where a song began, the beat of one that another had faded into was
//! found less well than with nothing begun again at all.
//!
//! A net that began with the song itself has heard it alone already (the
//! pulse net begins again after a silence, and all of them with the first
//! music there is), and goes on as it was.
//!
//! Only the songs the mind tells of are heard again, for it has evidence of
//! where each began (`Mind::began`). Of one the grid tells of by its tempo
//! it knows no more than the few seconds it tells that by. Heard again from
//! there, measured, the beat of a song skipped to was found better, and of
//! one that another had faded into less well: such songs are left as they
//! were.
//!
//! None of this is done for now: see `REPLAY`.

use std::collections::VecDeque;

use super::analysis::Analysis;
use super::form;
use super::grid::Said;
use super::looks::{A_SECOND, Look};
use super::net::Follower;

/// How far back a song may be heard again from, in looks: the looks of the
/// last twelve seconds (of the songs told in recordings run together, none
/// had begun longer ago). Two seconds more of them are kept, for those that
/// come while a net is behind, which is for longer where sound comes late.
const BACK: usize = 12 * A_SECOND;
const KEPT: usize = BACK + 2 * A_SECOND;
/// How many looks with sound in them a net may have heard before the song,
/// and still have begun with it.
const WITH_IT: usize = A_SECOND;
/// How many looks are heard again at a hop, by one net at a time: the pulse
/// net first, for the beat is what is seen first. (Not at a hop at which a
/// look has just been made, for all the nets hear that one.)
const CATCH_UP: usize = 4;

/// Whether a song told is heard again (a test may turn it on or off, to
/// measure it: `BUTTERCANDY_REPLAY`). Not for now. Measured on songs as they
/// follow one another in a day's listening, the beat in the ten seconds after
/// a song was told was found no better for it, and after one told in error,
/// of which there are nearly as many, it was found less well.
const REPLAY: bool = false;

/// Whether the bars of the count before stay where the song told turns out
/// to be the same one after all (`grid::Stood`; a test may turn it on or
/// off: `BUTTERCANDY_SAME_SONG`). Not yet: it has still to be measured.
const SAME_SONG: bool = false;

/// What it takes to hear a song again.
#[derive(Default)]
pub(super) struct Again {
    /// Whether a song told is heard again: where there is a mind to tell of
    /// it (`Analysis::mindful`); and whether the bars of the count before it
    /// may stay (`SAME_SONG`).
    pub on: bool,
    pub same: bool,
    /// The looks lately made, the newest last, each with whether music was
    /// playing; and how long ago the newest was made, in seconds.
    looks: VecDeque<(Look, bool)>,
    ago: f32,
    /// What the pulse net says of each look it hears again.
    words: Vec<Said>,
    /// How long ago the song just told began, in seconds, until the form
    /// and the parts have begun again with it, at the next hop.
    pub began: Option<f32>,
}

/// Whether songs are heard again (see `REPLAY`).
pub(super) fn wanted() -> bool {
    #[cfg(test)]
    {
        std::env::var("BUTTERCANDY_REPLAY").map_or(REPLAY, |v| v != "0")
    }
    #[cfg(not(test))]
    REPLAY
}

/// Whether the bars may stay (see `SAME_SONG`).
pub(super) fn same_song() -> bool {
    #[cfg(test)]
    {
        std::env::var("BUTTERCANDY_SAME_SONG").map_or(SAME_SONG, |v| v != "0")
    }
    #[cfg(not(test))]
    SAME_SONG
}

impl Analysis {
    /// Another song began `ago` seconds back, with no silence before it, and
    /// its tell has waited `waited` of them (`tell_allowed`). The grid is
    /// told, and where it counts the song (not one told already), the song
    /// is heard again from there. The count before it runs on beside the new
    /// one, in case it is the same song after all; not where a silence lay
    /// between the two, for there no beat goes on.
    pub(super) fn tell_song(&mut self, ago: f32, waited: f32) {
        let songs = self.grid.songs();
        let stood = self.grid.stands();
        self.grid.another_song(waited);
        if self.grid.songs() != songs && self.hear_again(ago) && self.again.same {
            self.grid.run_on(stood);
        }
    }

    /// A song has just been told that began `ago` seconds back (or, where
    /// nothing sounded then, with the first sound since): the pulse net and
    /// the form net begin again, and are to hear the looks made since
    /// (`catch_up`), as many as are kept; and the form and the parts are to
    /// begin that long ago. Whether the pulse net had to begin again: it has
    /// heard the song alone already if a silence came before it.
    pub(super) fn hear_again(&mut self, ago: f32) -> bool {
        if !self.again.on {
            return false;
        }
        let ago = self.since_silence(ago);
        // (Those it sounded in; less a hair, so that a song that began as a
        // look did has not sounded in the one before.)
        let looks = (ago * A_SECOND as f32 - 0.01).ceil() as usize;
        let looks = looks.min(BACK).min(self.again.looks.len());
        let carries_on = |net: &&mut Follower| looks > 0 && net.heard() > looks + WITH_IT;
        let mut again = false;
        if let Some(net) = self.pulse.as_mut().filter(carries_on) {
            again = true;
            net.begin_again();
            net.behind = looks;
            self.again.words.clear();
            // (Of this song it has said nothing yet.)
            (self.said, self.first) = (Said::default(), 0.0);
        }
        if let Some(net) = self.form_net.as_mut().filter(carries_on) {
            // (Its word on the newest look, which the form has yet to take,
            // was of the two songs; what the look was like is kept.)
            let live = self.again.looks.back().is_some_and(|look| look.1);
            if self.form_said.take().is_some() && live {
                self.form.keep_look();
            }
            net.begin_after_silence();
            net.behind = looks.min(form::AGAIN);
        }
        self.again.began = Some(ago);
        again
    }

    /// The form has begun again with a song (`Form::begin_song`): where that
    /// has just been told of by `hear_again`, as long ago as the song began,
    /// to have its net's word again on the looks since.
    pub(super) fn begin_form_again(&mut self) {
        let Some(ago) = self.again.began else {
            // (Told by other means: what the form net has yet to hear again
            // of the song before is not of this one.)
            if let Some(net) = &mut self.form_net {
                net.behind = 0;
            }
            return;
        };
        // (The form takes a word only where there is music.)
        let behind = self.form_net.as_ref().map_or(0, |net| net.behind);
        let looks = self.again.looks.iter().rev().take(behind);
        self.form.began(ago, looks.filter(|look| look.1).count());
    }

    /// Keep a look just made, with whether music is playing (`live`), before
    /// the nets hear it: one that is behind is to hear it in its turn.
    pub(super) fn keep_look(&mut self, look: &Look, live: bool) {
        if !self.again.on {
            return;
        }
        if self.again.looks.len() == KEPT {
            self.again.looks.pop_front();
        }
        self.again.looks.push_back((*look, live));
        self.again.ago = 0.0;
        for net in [&mut self.pulse, &mut self.form_net].into_iter().flatten() {
            if net.behind > 0 {
                net.behind = (net.behind + 1).min(self.again.looks.len());
            }
        }
        if live && self.form_net.as_ref().is_some_and(|net| net.behind > 0) {
            self.form.keep_look();
        }
    }

    /// A hop at which no look was made: the nets that are behind hear
    /// `CATCH_UP` more of the looks kept.
    pub(super) fn catch_up(&mut self) {
        if !self.again.on {
            return;
        }
        self.again.ago += self.pace;
        // (What sounded while the picture stood still is heard first, much
        // of it in a frame: with more than that to hear, such a frame would
        // take too long.)
        if self.grid.ahead > 0.0 {
            return;
        }
        for _ in 0..CATCH_UP {
            let kept = self.again.looks.len();
            if let Some(net) = self.pulse.as_mut().filter(|net| net.behind > 0) {
                let (look, _) = self.again.looks[kept - net.behind];
                net.behind -= 1;
                if net.behind > 0 {
                    self.again.words.push(Said::of(net.hear(&look)));
                    continue;
                }
                // The newest: what the net says of it is its word on the
                // music now.
                self.hear_pulse(&look);
                self.said_for = self.again.ago;
                self.again.words.push(self.said);
                self.grid
                    .advise_again(&self.again.words, 1.0 / A_SECOND as f64, self.again.ago as f64);
            } else if let Some(net) = self.form_net.as_mut().filter(|net| net.behind > 0) {
                let (look, live) = self.again.looks[kept - net.behind];
                net.behind -= 1;
                let said = form::Said::of(net.hear(&look));
                self.form.advise(&said, live);
            } else {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::analysis::tests::{feed_at, song};
    use super::super::form::Form;
    use super::super::grid::Cause;
    use super::super::looks::WIDTH;
    use super::super::ring::Tap;
    use super::*;

    /// An analyzer played one song and another, a hop at a time (or so many
    /// seconds of it).
    struct Played {
        tap: Tap,
        a: Analysis,
    }

    impl Played {
        /// One that is told of songs by the test alone.
        fn new() -> Self {
            Self::heard_by(Analysis::new().told_by_the_test())
        }

        /// One whose mind tells of them, and is as good as certain, for now,
        /// that none has begun.
        fn by_the_mind() -> Self {
            let mut a = Analysis::new().mindful().telling_alone();
            a.mind.as_mut().unwrap().certain(false);
            Self::heard_by(a)
        }

        fn heard_by(mut a: Analysis) -> Self {
            a.again.on = true;
            a.looks = Some(Vec::new());
            // (The first sound after a silence is a song begun.)
            let tap = Tap::new();
            feed_at(&tap, &mut a, 1.5, 200.0, |_| 0.0);
            Self { tap, a }
        }

        fn one(&mut self, from: f32, seconds: f32) {
            feed_at(&self.tap, &mut self.a, seconds, 200.0, |t| {
                song(t + from, 100.0, 220.0, 0.0)
            });
        }

        fn other(&mut self, from: f32, seconds: f32) {
            feed_at(&self.tap, &mut self.a, seconds, 200.0, |t| {
                song(t + from, 141.0, 311.0, 1.0)
            });
        }

        fn looks(&self) -> &[Look] {
            self.a.looks.as_ref().unwrap()
        }

        /// How many looks the pulse net and the form net are behind.
        fn behind(&self) -> [usize; 2] {
            [&self.a.pulse, &self.a.form_net].map(|net| net.as_ref().unwrap().behind)
        }

        /// Play the other song on, `from` seconds into it, until no net is
        /// behind: so many hops. No hop has the nets hear more than
        /// `CATCH_UP` looks again, nor any beside a new one; and the pulse
        /// net has caught up before the form net begins to.
        fn caught_up(&mut self, from: f32) -> usize {
            for hop in 0.. {
                let (was, looks) = (self.behind(), self.looks().len());
                if was == [0, 0] {
                    return hop;
                }
                self.other(from + hop as f32 * 0.005, 0.006);
                let (is, new) = (self.behind(), self.looks().len() - looks);
                let heard: [usize; 2] = std::array::from_fn(|i| if was[i] > 0 { was[i] + new - is[i] } else { 0 });
                assert!(heard[0] + heard[1] <= if new > 0 { 0 } else { CATCH_UP }, "{heard:?}");
                assert!(heard[1] == 0 || is[0] == 0);
                assert!(hop < 400, "still behind by {is:?}");
            }
            unreachable!()
        }
    }

    /// What nets say that have heard the `heard` looks alone: the pulse
    /// net's word on the last of them, and what a form that takes the form
    /// net's word on each is shown; and then both nets' answers to one look
    /// more.
    fn alone(heard: &[Look]) -> (Said, [f32; 3], Vec<f32>) {
        let mut pulse = Analysis::new().pulse.unwrap();
        let mut net = form::net().unwrap();
        net.begin_after_silence();
        let (mut said, mut form) = (Said::default(), Form::new());
        for look in heard {
            said = Said::of(pulse.hear(look));
            form.advise(&form::Said::of(net.hear(look)), true);
        }
        let answers = [pulse.hear(&[0.01; WIDTH]), net.hear(&[0.01; WIDTH])].concat();
        (said, [form.kind as f32, form.kind_sure, form.coming], answers)
    }

    /// The same of the analyzer (which then has heard that look).
    fn says(a: &mut Analysis) -> (Said, [f32; 3], Vec<f32>) {
        let shown = [a.form.kind as f32, a.form.kind_sure, a.form.coming];
        let nets = [a.pulse.as_mut().unwrap(), a.form_net.as_mut().unwrap()];
        let answers = nets.map(|net| net.hear(&[0.01; WIDTH]).to_vec()).concat();
        (a.said, shown, answers)
    }

    #[test]
    fn a_song_told_is_heard_again_from_where_it_began() {
        // Told three seconds after it began, of which nothing has been said
        // yet.
        let mut played = Played::new();
        played.one(0.0, 14.0);
        played.other(0.0, 3.0);
        let from = played.looks().len() - 60;
        played.a.tell_another_song(2.96);
        assert_eq!(played.a.grid.songs(), 2);
        assert_eq!(played.behind(), [60, 60]);
        assert_eq!(played.a.said, Said::default());
        // Two nets, 60 looks and those that come meanwhile, four at a hop:
        // a sixth of a second.
        let hops = played.caught_up(3.0);
        assert!((30..40).contains(&hops), "{hops} hops");
        let began = 2.96 + hops as f32 * 0.005;
        assert!((played.a.form.song_for - began).abs() < 0.006);
        assert!((played.a.said_for - (hops % 10) as f32 * 0.005).abs() < 1e-4);
        // And from then on they say what they would had they heard nothing
        // but that song. (Until a hop after a look is made, when the form
        // has the word on it.)
        played.other(3.0 + hops as f32 * 0.005, 1.008 - (hops % 10) as f32 * 0.005);
        assert!(played.a.form_said.is_none());
        let heard = played.looks()[from..].to_vec();
        assert!(heard.len() >= 80);
        assert_eq!(says(&mut played.a), alone(&heard));
    }

    #[test]
    fn a_net_that_began_with_the_song_goes_on_as_it_was() {
        // The first music there is.
        let mut played = Played::new();
        played.one(0.0, 1.5);
        let said = played.a.said;
        played.a.hear_again(0.71);
        assert_eq!((played.behind(), played.a.said), ([0, 0], said));
        // After a silence the pulse net has begun again, and the form net
        // has not.
        played.one(1.5, 12.0);
        feed_at(&played.tap, &mut played.a, 1.5, 200.0, |_| 0.0);
        played.other(0.0, 3.0);
        let said = played.a.said;
        played.a.tell_another_song(2.96);
        assert_eq!((played.behind(), played.a.said), ([0, 60], said));
        // Nor does either hear anything again where that is not wanted.
        let mut played = Played::new();
        played.a.again.on = false;
        played.one(0.0, 14.0);
        played.other(0.0, 3.0);
        let said = played.a.said;
        played.a.tell_another_song(2.96);
        assert_eq!((played.behind(), played.a.said), ([0, 0], said));
        played.other(3.0, 0.1);
        assert!(played.a.form.song_for < 0.11);
    }

    /// Once a song has been heard again, all that the grid weighs of the
    /// pulse net's word on the beat is what a net that heard nothing but
    /// that song says, each word where it was said; and of the music before
    /// the song it has been told nothing. So no word on the song before is
    /// left, nor any said while the last song was heard again.
    #[test]
    fn no_word_on_the_song_before_is_left_in_the_grid() {
        let mut played = Played::new();
        played.one(0.0, 14.0);
        // (The second is told so soon that the grid goes by more of the
        // music than that song has lasted.)
        for (lasted, ago) in [(3.0, 2.96), (1.0, 0.96)] {
            let second = lasted < 2.0;
            let play = |played: &mut Played, from: f32, seconds: f32| {
                if second {
                    played.one(from, seconds);
                } else {
                    played.other(from, seconds);
                }
            };
            play(&mut played, 0.0, lasted);
            let first = played.looks().len() - (lasted * 20.0) as usize;
            played.a.tell_another_song(ago);
            let mut hops = 0;
            while played.behind()[0] > 0 {
                play(&mut played, lasted + hops as f32 * 0.005, 0.006);
                hops += 1;
                assert!(hops < 100, "still behind");
            }
            let mut net = Analysis::new().pulse.unwrap();
            let heard = played.looks()[first..].iter();
            let words: Vec<Said> = heard.map(|look| Said::of(net.hear(look))).collect();
            let (weighed, period) = played.a.grid.words_weighed();
            let (mut all, mut before) = (0.0, 0);
            for &(ago, had) in &weighed {
                // (A look ends every twentieth of a second, and its word
                // stands until the next.)
                let at = played.a.time - ago;
                let ended = (at * 20.0 + 1e-4) as usize;
                let since = (at - ended as f64 * 0.05).max(0.0) as f32;
                let said = ended.checked_sub(first + 1).map(|look| &words[look]);
                let should = said.map_or(0.0, |word| word.on_beat(since, period));
                assert!(
                    (had - should).abs() < 1e-3,
                    "{ago:.3} s ago the grid had {had}, and the song alone says {should}"
                );
                all += should;
                before += said.is_none() as usize;
            }
            // (There is something to weigh in it.)
            assert!(all > 0.02 * weighed.len() as f32, "{all} in {}", weighed.len());
            assert_eq!(before > 30, second, "{before} samples from before the song");
            play(
                &mut played,
                lasted + hops as f32 * 0.005,
                if second { 0.0 } else { 12.0 },
            );
        }
    }

    /// The count before a song runs on beside the new one where its bars may
    /// stay and the pulse net had to begin again, which it had not where a
    /// silence came before the song.
    #[test]
    fn the_count_before_runs_on_but_not_past_a_silence() {
        for (same, silence) in [(true, 0.0), (false, 0.0), (true, 1.5)] {
            let mut played = Played::new();
            played.a.again.same = same;
            played.one(0.0, 14.0);
            assert!(played.a.grid.bars_known() && !played.a.grid.runs_on());
            feed_at(&played.tap, &mut played.a, silence, 200.0, |_| 0.0);
            played.one(0.0, 3.0);
            assert!(played.a.grid.bars_known());
            played.a.tell_another_song(2.96);
            assert_eq!(played.a.grid.songs(), 2);
            assert_eq!(played.behind()[0] > 0, silence == 0.0);
            assert_eq!(played.a.grid.runs_on(), same && silence == 0.0);
        }
    }

    /// A song that may not be told yet (`tell_allowed`) goes on growing
    /// older. Told at last, it is heard again from where it began by the
    /// mind's evidence, as far back as the looks are kept; and the form and
    /// the parts are told how long ago that was.
    #[test]
    fn a_song_that_waited_to_be_told_is_heard_again_from_where_it_began() {
        for wait in [2.45, 14.0] {
            // (A mind that is as good as certain of the other song from its
            // first sound on, and is held back: sure at its second thought
            // of it, it has the song begin a moment before the first.)
            let mut played = Played::by_the_mind();
            played.one(0.0, 14.0);
            played.a.mind.as_mut().unwrap().certain(true);
            played.a.tells_held = true;
            let (began, mut at) = (played.a.time, 0.0);
            while played.a.mind().unwrap().unsure_since() {
                played.other(at, 0.006);
                at += 0.005;
                assert!(at < 2.0, "the mind tells of no song");
            }
            let dated = played.a.time - played.a.mind().unwrap().began() as f64;
            assert!((dated - began).abs() < 0.3, "dated {dated}, began {began}");
            played.other(at, wait);
            at += wait;
            assert_eq!((played.a.grid.songs(), played.behind()), (1, [0, 0]));
            // Let through, it is told at the next look.
            played.a.tells_held = false;
            while played.a.grid.songs() == 1 {
                played.other(at, 0.006);
                at += 0.005;
                assert!(at < wait + 2.0, "the song is never told");
            }
            assert!(played.a.time - dated > wait as f64 + 0.7);
            // (On the mind's word, though after such a wait the first time
            // the grid keeps as much as where the music goes on at another
            // tempo.)
            assert_eq!(played.a.grid.causes.last().map(|c| c.1), Some(Cause::Mind));
            // (A look ends every twentieth of a second.)
            let (first, looks) = ((dated / 0.05 + 0.01) as usize, played.looks().len());
            let from = [BACK, form::AGAIN].map(|most| first.max(looks - most));
            assert_eq!(played.behind(), from.map(|from| looks - from));
            assert_eq!(from == [first; 2], wait < 4.0);
            assert_eq!(played.a.said, Said::default());
            let hops = played.caught_up(at);
            let age = (played.a.time - dated) as f32;
            assert!((played.a.form.song_for - age).abs() < 0.006);
            let &(told, ago) = played.a.songs_told.last().unwrap();
            assert!((told - ago as f64 - dated).abs() < 0.001, "told {ago} s at {told}");
            // And from then on the nets say what they would had they heard
            // nothing but the looks since.
            played.other(at + hops as f32 * 0.005, 1.008 - (hops % 10) as f32 * 0.005);
            let heard = from.map(|from| alone(&played.looks()[from..]));
            let (said, shown, _) = says(&mut played.a);
            assert_eq!((said, shown), (heard[0].0, heard[1].1));
        }
    }

    /// A file put on just after a song was told, while that is still heard
    /// again: the form net's words on that song are not taken for the file's.
    #[test]
    fn a_file_put_on_while_a_song_is_heard_again_begins_with_nothing() {
        let mut played = Played::new();
        played.one(0.0, 14.0);
        played.other(0.0, 3.0);
        played.a.tell_another_song(2.96);
        played.other(3.0, 0.05);
        assert!(played.behind()[1] > 0);
        played.a.expect_song();
        let mut at = 0.0;
        while played.a.grid.songs() == 2 {
            played.one(at, 0.006);
            at += 0.005;
            assert!(at < 0.2, "the file is not told");
        }
        assert_eq!(played.behind()[1], 0);
        assert!(played.a.form.song_for < 0.02);
    }

    /// Where the evidence of a song rose before the silence it came after
    /// (as the last one faded), it began with the first sound since.
    #[test]
    fn a_song_after_a_silence_began_with_its_first_sound() {
        let mut played = Played::new();
        played.one(0.0, 14.0);
        feed_at(&played.tap, &mut played.a, 1.5, 200.0, |_| 0.0);
        played.other(0.0, 3.0);
        played.a.tell_another_song(6.0);
        // (The pulse net began again in the silence.)
        assert_eq!(played.behind(), [0, 60]);
        played.other(3.0, 0.006);
        assert!((played.a.form.song_for - 3.005).abs() < 0.02);
        let &(_, ago) = played.a.songs_told.last().unwrap();
        assert!((ago - 3.005).abs() < 0.02, "began {ago} s ago");
    }

    #[test]
    fn a_song_is_heard_again_no_further_back_than_the_looks_are_kept() {
        let mut played = Played::new();
        played.one(0.0, 16.0);
        played.a.tell_another_song(60.0);
        assert_eq!(played.behind(), [BACK, form::AGAIN]);
        let hops = played.caught_up(0.0);
        let heard = played.looks()[played.looks().len() - BACK - hops / 10..].to_vec();
        assert_eq!(says(&mut played.a).0, alone(&heard).0);
    }

    /// While the sound of a long frame is caught up with, no look is heard
    /// again: the two at once would hold up the next frames for long. After
    /// it the song is heard again as ever, from where it began.
    #[test]
    fn late_sound_is_heard_before_a_song_is_heard_again() {
        // (As much as one frame hears of it, and the most that may wait.)
        for (long, frames) in [(0.4, 1), (1.5, 4)] {
            let mut played = Played::new();
            played.one(0.0, 14.0);
            played.other(0.0, 12.0);
            let from = played.looks().len() - BACK;
            played.a.tell_another_song(60.0);
            played.other(12.0, 0.05);
            let (was, looks) = (played.behind(), played.looks().len());
            assert!(was[0] > BACK / 2 && was[0] < BACK, "behind by {was:?}");
            let late = (0..(long * 48_000.0) as usize).map(|i| song(12.05 + i as f32 / 48_000.0, 141.0, 311.0, 1.0));
            played.tap.push_interleaved(&late.collect::<Vec<f32>>(), 1);
            for left in (0..frames).rev() {
                played.a.update(Some(&played.tap), 0.005);
                let new = played.looks().len() - looks;
                assert_eq!(played.behind(), was.map(|behind| behind + new));
                assert_eq!(played.a.read_to == played.tap.written(), left == 0);
            }
            let hops = played.caught_up(12.05 + long);
            assert!(hops > 40, "caught up in {hops} hops");
            played.other(12.05 + long + hops as f32 * 0.005, 1.0);
            let heard = played.looks()[from..].to_vec();
            assert_eq!(says(&mut played.a).0, alone(&heard).0);
        }
    }

    #[test]
    fn a_silence_begins_the_pulse_net_again_whatever_it_was_hearing() {
        let mut played = Played::new();
        played.one(0.0, 14.0);
        played.other(0.0, 5.0);
        played.a.tell_another_song(4.98);
        played.other(5.0, 0.05);
        assert!(played.behind()[0] > 0);
        // (As after a silence: `Analysis::step`.)
        played.a.pulse.as_mut().unwrap().begin_again();
        played.a.said = Said::default();
        let from = played.looks().len();
        let hops = played.caught_up(5.05);
        assert!(hops > 10);
        played.other(5.05 + hops as f32 * 0.005, 1.0);
        let heard = played.looks()[from..].to_vec();
        assert_eq!(played.a.said, alone(&heard).0);
    }
}
