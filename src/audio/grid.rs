//! The grid the music is played on: how fast the beat goes, where it falls,
//! how many beats the bar has and which begins it.
//!
//! The drum detectors say that something was hit; the grid says where in the
//! music that was. A preset that knows the grid can put a hit at its place in
//! the bar, keep time with the music rather than with the clock, or tell a
//! fill from the groove it breaks.
//!
//! It listens to the same new sound the detectors do (how far each band has
//! risen above where it was a moment ago). From the last ten seconds of that
//! it works out the tempo: the lag at which the music best repeats itself
//! (by autocorrelation), with a preference for the tempos music is usually
//! played at and for a beat that also repeats in twos and fours, or in
//! threes; and then more finely, from exactly where it repeats at two,
//! three and four beats. Then where the beats fall: the offset at which a
//! comb of that period catches the most new sound. A clock runs at the
//! tempo and is nudged toward the beats it finds, never backward, so the
//! beat count only ever climbs; once it has hold it keeps to its beats
//! though the music play harder between them for a while, as music does.
//! The clock is shown as far on as the new sound is late (`LATE`), so the
//! grid's beat falls when the music's sounds, and not when it is heard.
//!
//! A song just begun is too little to find the beat in: the grid looks for
//! it once it has two seconds of the song, and has hold of it some seconds
//! after that. Until it has hold, the count shown is the pulse net's
//! (`LEADS`), which has heard a great many songs begin and needs less: a
//! second count, put where the net has the beat at every word it says,
//! that runs at the tempo the net names. The grid's own clock goes on all
//! the while as it would alone, and from when it has hold the count shown
//! is its own, from whichever of its beats is nearest where the net's
//! count was. So again after a silence (but a pause that whoever plays the
//! music has told of), from which the net hears afresh as the grid does.
//!
//! Music repeats at half and at twice its beat as well, and which of them
//! is the beat the preference for usual tempos only guesses. Where the
//! kick and the snare plainly take turns, the beat is the level they take
//! them at, however fast that is (up to 240 a minute): the grid goes over
//! to it at once the first time they say, keeps to it through a break
//! where they are silent, and lets it go at a silence or a new tempo, for
//! what comes next may go otherwise.
//!
//! Ten seconds is a long memory when the music changes. So the grid
//! begins again, with only the newest of what it has heard, at the first
//! sound after a silence, and where the last few seconds plainly go at a
//! tempo that is none of the clock's (and no simple multiple of it, which
//! would be the same music counted another way, or a figure played across
//! its beat). Either may be another song beginning. After a silence it is
//! taken for one; with no silence, only where the notes or the balance of
//! the sound changed with the tempo. Whoever asks is told how many songs
//! have begun (`songs`), and the form of the music begins again with each
//! (form.rs).
//!
//! The bars it learns over a few of them, from what falls on each beat: a
//! bar's first beat is where the bass most often comes in and where the
//! harmony most often changes. Folded in threes and in fours, the same
//! tallies say which of the two the music goes in.

/// Samples of onset strength a second: the grid's resolution in time.
const RATE: f64 = 100.0;
/// How many it keeps: the stretch of music the tempo is worked out from.
const SPAN: usize = 1024;
/// How many it needs before it looks for a tempo at all.
const LEAST: usize = 200;
/// The beat periods considered, in samples: from 200 down to 50 beats a
/// minute.
const SHORTEST: usize = 30;
const LONGEST: usize = 120;
/// How many places the comb of the beats is laid from, at the most: one
/// for each sample of a beat. (Where the music repeats after two beats and
/// more may say that a beat is a little longer than the longest looked
/// for.)
const OFFSETS: usize = LONGEST + 2;
/// Lags the autocorrelation is taken to: four beats of the slowest tempo.
const LAGS: usize = 4 * LONGEST + 2;
/// The beat period music is most often played at, in samples (120 beats a
/// minute), and how far from it, in octaves, a tempo is still likely. (So
/// very fast music, drum and bass at 170 and up, may be counted at half
/// speed, as many listeners feel it: a beat is then a kick and a snare.)
const LIKELY: f32 = 50.0;
const SPREAD: f32 = 1.0;
/// The shortest beat period considered once the drums have said the beat
/// is that fast, in samples: 240 beats a minute.
const FASTEST: usize = 25;
/// How plainly the kick and the snare must take turns at a level (see
/// `take_turns`), over the last seconds and smoothed over `TURN_TIME` of
/// them, for the beat to be counted at it; and how much more plainly than
/// at the level the clock counts at, for the clock to go over to it.
const TURNS: f32 = 0.2;
const TURN_TIME: f32 = 1.5;
const OVER: f32 = 0.1;
/// How many of the beats and of the places between them kept must have a
/// kick, and how many a snare, for the two to say anything.
const ENOUGH: usize = 4;
/// For how long they must have said so where they have settled a level
/// already, in seconds: a few bars played at half speed are not another
/// beat.
const AGAINST: f32 = 8.0;
/// How far from the level the drums settled a tempo is still likely, in
/// octaves; and how far from it a new tempo may be and the level still
/// hold (what they settled, they settled of the tempo there was).
const SETTLED: f32 = 0.5;
const NEAR: f32 = 0.15;
/// How many samples after a kick and after a snare is told the new sound
/// it brought stands highest (each is told `WAITS` after it sounds; see
/// `HEARD` in whole.rs), and how much a hit counts that many samples from
/// where it is looked for.
const TOLD_BEFORE: [f64; 2] = [1.0, 3.0];
const REACH: [f32; 6] = [1.0, 1.0, 1.0, 0.75, 0.5, 0.25];
/// How quiet counts as a silence (each band against its loudest lately),
/// and how long a silence must last, in seconds, for what comes after it
/// to be heard afresh: it may be another song.
const HUSH: f32 = 0.01;
const LET_GO: f32 = 1.0;
/// How long a silence, in seconds, makes whatever follows it another song
/// even where the telling of songs is left to the mind: the mind hears
/// through shorter ones only (`FORGET` in analysis.rs).
const FORGOTTEN: f32 = 20.0;
/// How many of the newest samples are asked whether the music still goes
/// at the clock's tempo, and the longest lag they are asked about.
const RECENT: usize = 400;
const FAR: usize = 300;
/// Another song has begun where, of those samples alone, a tempo stands
/// this far out from the rest, the clock's own is under this much of it,
/// and both have been so for this long, in seconds; and that tempo is no
/// simple multiple of the clock's (not within `SIMPLY` octaves of one of
/// `SIMPLE`: that would be the same music counted another way, or a
/// figure played across its beat).
const PLAINLY: f32 = 2.0;
const ABSENT: f32 = 0.5;
const OTHER: f32 = 1.0;
const SIMPLE: [f32; 9] = [1.0, 2.0, 0.5, 3.0, 1.0 / 3.0, 1.5, 2.0 / 3.0, 4.0 / 3.0, 0.75];
const SIMPLY: f32 = 0.045;
/// A break is where the low end has under this much of the new sound it
/// had at its most in the last `LOW_MEMORY` seconds or so. Through one,
/// and for as long after it as it is in the samples kept, the clock keeps
/// the tempo the drums settled against its simple multiples: what is
/// left plays around the beat, often across it, and the beat is still
/// the one the drums had.
const GATE: f32 = 0.35;
const LOW_MEMORY: f32 = 30.0;
/// What began again at another tempo is taken for another song where two
/// of three hold. The notes sounding are unlike those of the `BEFORE` samples
/// before the newest (by `CHANGED[0]`: one less the cosine between the
/// two); the balance of the bands has changed (by `CHANGED[1]`: how far
/// apart the bands' changes in loudness lie, in nepers); the clock had a
/// firm hold on the music before (`FIRM` at its best in the last
/// `FIRM_FOR` seconds or so).
const BEFORE: usize = 600;
const CHANGED: [f32; 2] = [0.3, 0.3];
const FIRM: f32 = 0.5;
const FIRM_FOR: f32 = 8.0;
/// And where no song was told in the last `LASTS` seconds (a song lasts
/// longer than that: what changes so soon after one began is its intro
/// giving way).
const LASTS: f64 = 20.0;
/// A song the mind tells of is one the grid has told of itself if that
/// was within this many seconds; and how much of the newest sound is the
/// new song's when the mind tells of it, in samples (the mind is sure a
/// second or two into a song).
const HEARD: f64 = 10.0;
const SINCE: usize = 150;
/// For how long the count before a song that was told runs on beside the
/// new one, in seconds; and how near to it the new one must come for the
/// song to be the same one after all (see `Stood`): in tempo, and in
/// seconds between their beats.
const SAME_FOR: f64 = 8.0;
const SAME_TEMPO: f64 = 0.02;
const SAME_BEAT: f64 = 0.04;
/// For how long a tempo gone over to just after beginning again is held
/// loosely, in seconds.
const LOOSE: f32 = 3.0;
/// How often the tempo and the beats are looked for again, in seconds.
const EVERY: f32 = 0.1;
/// How far back the beats are looked for, in samples.
const BACK: usize = 400;
/// The bands the new sound is weighed in, Hz, and the weight of each.
pub const BANDS: [(f32, f32); 5] = [
    (30.0, 150.0),
    (150.0, 400.0),
    (400.0, 1200.0),
    (1200.0, 3500.0),
    (3500.0, 14_000.0),
];
pub(super) const WEIGHTS: [f32; 5] = [1.0, 0.6, 0.8, 0.8, 0.6];
/// How long after it sounds each voice is told, in seconds (kick, snare,
/// hat, note), as measured on the test band (`real_beats` prints them):
/// a kick waits to be told from a bass note (`DOUBT` in analysis.rs), the
/// drum net is asked of a snare or a hat a moment after it sounds (`DELAY`
/// in drums.rs), and a note waits to be confirmed (`CONFIRM`). A hit is
/// placed that much before it was told: where it sounded. (The shaders
/// have the same numbers, as `TOLD` in preset_header.wgsl.)
pub const WAITS: [f32; 4] = [0.03, 0.021, 0.022, 0.06];
/// How long after a beat sounds the new sound it brought stands highest
/// in what the grid listens to, in seconds (the long look at the sound
/// has to take the beat in, and what it is new beside trails behind):
/// the clock is shown that much on from where the beats were found, so
/// the grid's beat falls where the music's does and not after it.
pub(super) const LATE: f32 = 0.05;

/// What the grid is told at one hop of the music (see [`Grid::update`]),
/// and whether the kick and the snare were told then (how hard; 0 if
/// not): kept of a file, for the song to be heard whole (whole.rs), and
/// of its beginning for a second grid to be told it backwards
/// (survey.rs).
#[derive(Clone, Copy)]
pub struct Hop {
    pub flux: [f32; 5],
    pub level: [f32; 5],
    pub classes: [f32; 12],
    pub hits: [f32; 2],
    pub live: bool,
    /// The pulse net's word on the beat then, and how long ago it was
    /// said (see `Grid::advise_beat`); nothing where there is no net.
    pub said: Said,
    pub said_for: f32,
}

/// What the grid is told at one hop of the music, and what else was heard
/// then that a grid might be told: kept by the tests that try a grid on
/// music heard once before.
#[cfg(test)]
#[derive(Clone, Copy)]
pub struct Told {
    pub flux: [f32; 5],
    pub level: [f32; 5],
    pub kick: Option<f32>,
    pub snare: Option<f32>,
    pub chord: Option<f32>,
    pub live: bool,
    pub hat: Option<f32>,
    pub note: Option<f32>,
    /// The sound in each pitch class, as measured; the pitch of the bass
    /// (0 for none) and how much bass line there is.
    pub classes: [f32; 12],
    pub bass: f32,
    pub bassline: f32,
    /// The pitch of the tune's newest note, as it is followed (0 for none).
    pub pitch: f32,
    /// How much the music looks like the first beat of a bar just now,
    /// 0..1, as the pulse net has it (see `Grid::advise`).
    pub first: f32,
    /// The pulse net's word on the beat, and how long ago it was said
    /// (see `Grid::advise_beat`).
    pub said: Said,
    pub said_for: f32,
    /// The form net's word, at the hop it is taken (see `Form::advise`).
    pub form: Option<super::form::Said>,
    /// Whether nobody heard it: it only keeps those after it in their
    /// places (`missed_after`).
    pub missed: bool,
}

#[cfg(test)]
impl Told {
    pub const NUMBERS: usize = 40 + super::form::Said::NUMBERS;

    /// What stands in a list of hops for one that was never heard, after
    /// `before`: the same sound going on, and nothing new in it. (A grid
    /// told it stands still, as the analyzer's own did.)
    pub fn missed_after(before: Option<&Self>) -> Self {
        let mut none = [0.0; Self::NUMBERS];
        // (Nothing is -1.)
        for i in [10, 11, 12, 14, 15, 40] {
            none[i] = -1.0;
        }
        let none = Self::of(&none);
        Self {
            flux: none.flux,
            kick: None,
            snare: None,
            chord: None,
            hat: None,
            note: None,
            form: None,
            missed: true,
            ..*before.unwrap_or(&none)
        }
    }

    /// As numbers (nothing is -1), and from them.
    pub fn numbers(&self) -> [f32; Self::NUMBERS] {
        let mut out = [0.0; Self::NUMBERS];
        out[..5].copy_from_slice(&self.flux);
        out[5..10].copy_from_slice(&self.level);
        out[10] = self.kick.unwrap_or(-1.0);
        out[11] = self.snare.unwrap_or(-1.0);
        out[12] = self.chord.unwrap_or(-1.0);
        out[13] = (self.live as u8 + 2 * self.missed as u8) as f32;
        out[14] = self.hat.unwrap_or(-1.0);
        out[15] = self.note.unwrap_or(-1.0);
        out[16..28].copy_from_slice(&self.classes);
        out[28] = self.bass;
        out[29] = self.bassline;
        out[30] = self.pitch;
        out[31] = self.first;
        let said = &self.said;
        out[32..39].copy_from_slice(&[
            said.tempo,
            said.tempo_sure,
            said.beat,
            said.beat_sure,
            said.bar,
            said.bar_place,
            said.bar_sure,
        ]);
        out[39] = self.said_for;
        match &self.form {
            Some(said) => out[40..].copy_from_slice(&said.numbers()),
            None => out[40] = -1.0,
        }
        out
    }

    /// What of it a song heard whole is told.
    pub fn hop(&self) -> Hop {
        Hop {
            flux: self.flux,
            level: self.level,
            classes: self.classes,
            hits: [self.kick, self.snare].map(|h| h.unwrap_or(0.0)),
            live: self.live,
            said: self.said,
            said_for: self.said_for,
        }
    }

    pub fn of(n: &[f32]) -> Self {
        let some = |x: f32| (x >= 0.0).then_some(x);
        Self {
            flux: std::array::from_fn(|i| n[i]),
            level: std::array::from_fn(|i| n[5 + i]),
            kick: some(n[10]),
            snare: some(n[11]),
            chord: some(n[12]),
            live: n[13] % 2.0 > 0.5,
            hat: some(n[14]),
            note: some(n[15]),
            classes: std::array::from_fn(|i| n[16 + i]),
            bass: n[28],
            bassline: n[29],
            pitch: n[30],
            first: n[31],
            said: Said {
                tempo: n[32],
                tempo_sure: n[33],
                beat: n[34],
                beat_sure: n[35],
                bar: n[36],
                bar_place: n[37],
                bar_sure: n[38],
            },
            said_for: n[39],
            form: (n[40] >= 0.0).then(|| super::form::Said::from(&n[40..])),
            missed: n[13] > 1.5,
        }
    }
}

/// Music a little slower than the slowest beat that is looked for
/// (`LONGEST`) is counted at its own pace: where it repeats at two beats
/// and more says how long one is, and that may be past the longest.
#[test]
fn a_beat_slower_than_fifty_a_minute_is_counted() {
    for beat in [1.2, 1.2075] {
        let mut grid = Grid::new();
        let mut counted = Vec::new();
        for hop in 0..12_000 {
            let since = (hop as f64 * 0.005) % beat;
            let new = (since < 0.005) as u8 as f32;
            let told = Hop {
                flux: [new; 5],
                level: [0.01 + 0.5 * (-8.0 * since as f32).exp(); 5],
                classes: [0.1; 12],
                hits: [new, 0.0],
                live: true,
                said: Said::default(),
                said_for: 0.0,
            };
            // (The pulse net has heard it too: else it may be counted in
            // three to two beats.)
            let said = Said {
                tempo: 60.0 / beat as f32,
                tempo_sure: 0.9,
                beat: (since / beat) as f32,
                beat_sure: 0.9,
                ..Said::default()
            };
            grid.advise_beat(said, 0.0);
            grid.hear(&told, 0.005);
            if hop % 2000 == 1999 {
                counted.push(grid.beats());
            }
        }
        // (Over the last twenty seconds of the minute.)
        let each = 20.0 / (counted[5] - counted[3]);
        assert!(
            (each / beat - 1.0).abs() < 0.015,
            "{beat} s a beat, counted at {each:.3} s"
        );
    }
}

/// How much one row of numbers is like another `lag` places further on:
/// 1 where they are the same but for their size.
pub(super) fn echo(a: &[f32], b: &[f32], lag: usize) -> f32 {
    let n = a.len().min(b.len());
    if n < lag + 8 {
        return 0.0;
    }
    let (mut sum, mut own_a, mut own_b) = (0.0f32, 0.0f32, 0.0f32);
    for j in 0..n - lag {
        sum += a[j] * b[j + lag];
        own_a += a[j] * a[j];
        own_b += b[j + lag] * b[j + lag];
    }
    let own = (own_a * own_b).sqrt();
    if own > 1e-12 { sum / own } else { 0.0 }
}

/// How plainly the kick's and the snare's hits take turns `m` places
/// apart, each row being what of the drum falls on a beat, halfway to the
/// next, on the next and so on: the snare comes round every two of them
/// and not every one, the kick every two or every four (it may sound once
/// a bar on the beat, with others between the beats), and each falls
/// between the other's.
pub(super) fn take_turns(kick: &[f32], snare: &[f32], m: usize) -> f32 {
    let (a, b) = (kick, snare);
    let cross = |lag: usize| 0.5 * (echo(a, b, lag) + echo(b, a, lag));
    (echo(a, a, 2 * m).max(echo(a, a, 4 * m)) - echo(a, a, m))
        .min(echo(b, b, 2 * m) - echo(b, b, m))
        .min(cross(m) - cross(2 * m))
}

/// How much of the sound must be notes for the harmony's changes to
/// count at all, and to count in full.
const TUNED: (f32, f32) = (0.12, 0.26);
/// How many beats are tallied, once the bars have been forgotten, before
/// one of them is given the first place for good: until then the place
/// is whichever's looks most like it.
const CLAIM: u32 = 16;
/// What the pulse net's word on the bar's first beat counts for, beside
/// the grid's own two tallies (each a share of 1 spread over the bar's
/// beats).
const ADVICE: f32 = 0.5;
/// What the pulse net's word on how fast the beat goes counts for where
/// the grid chooses among tempos: a tempo far from the net's stands that
/// much lower (times how sure the net is); and how far is far, in
/// doublings (a spread, as `SPREAD` is). Music repeats at half and at
/// twice its beat, and the net has heard which of them people count.
const TEMPO_WORD: f32 = 0.3;
const WORD_SPREAD: f32 = 0.15;
/// What its word on where the beats fall counts for where the comb
/// chooses among offsets: the comb's catch counts for that much more
/// where its teeth fall on the net's beats and nowhere else, and less
/// where they miss them (times how sure the net is). Music plays off the
/// beat as hard as on it, and the net has heard which is which.
const BEAT_WORD: f32 = 3.0;
/// Until the grid has hold of the music (its own `sure` at `HELD`), the
/// beat shown is the pulse net's: a count set to where the net has the
/// beat at every word it says, however unsure it is (`LEADS`: measured, a
/// count that ran on at the net's tempo while it was unsure counted fewer
/// of a song's first beats), and that runs at the tempo the net names. A
/// song just begun is too little for the grid to find the beat in, and the
/// net, which has heard a great many, finds it sooner. The grid's own
/// clock goes on all the while as it would alone, and is shown from when
/// it has hold. (Before the net has said anything, the count stands
/// still.) Measured on real recordings, of the beats in a song's first ten
/// seconds this counts 70 in a hundred where the grid alone counted 61
/// (ballroom dances), and 74 where it counted 64 (pop songs), and nothing
/// after them changes. Handing over later (`HELD`) added a point at most
/// to those, and showed fast dances at half their speed, and the bars
/// begun on the wrong beat, for longer.
const LEADS: f32 = 0.0;
const HELD: f32 = 0.3;
/// How sure of the bar the net must be for its word to set the bars
/// (`lead_bars`): measured on the marked recordings' first ten seconds,
/// the installed net has the bar right at 64 to 83 in a hundred of the
/// beats it is this sure of, against 40 to 49 of the rest.
const BAR_SURE: f32 = 0.5;
/// How near the grid's tempo the net's must be (in octaves) for its word
/// on the bar to count for the grid's own beats (as for its word on the
/// first beat: `PULSE_AGREES` in analysis.rs).
const BAR_AGREES: f64 = 0.14;
/// How firmly the count shown is held (`Grid::hold`): how likely it is to
/// be in step with the music, which is not how plain the beat is just now
/// (`Grid::lock`). It is weighed anew at every look. Between two looks a
/// count in step is `lost` now and then, and one that is not is `found`.
/// Then each thing the look says of it counts for or against it, in log
/// odds:
///
/// - the word on it of whoever's count it is (the first row is for the
///   net's, of the count it leads: how sure it is of the beat; the second
///   for the grid's: how much the comb catches about its beats), in fifths;
/// - the other one's word on the same beats (its word by how near it has
///   them, so against them where it has them between these), from well
///   against to well for, at `FOR`; or, where it goes at no simple
///   multiple of the tempo, whether it is half sure of itself;
/// - and what befell it: the comb catches a good deal more elsewhere; the
///   last few seconds go at another tempo; and, since the last look, the
///   grid went over to an unrelated tempo, moved its beats, or began again,
///   or the count went over from the net's to a grid's that is not at one
///   with it.
///
/// (What was fitted says: a beat need not be plain for its count to be
/// right, so long as the comb catches something about it. Where it catches
/// next to nothing, or the last seconds go at another tempo, the count is
/// out of step sooner than not; and where the grid has just moved its
/// beats, it is likelier right than before.)
#[derive(Clone, Copy)]
struct Belief {
    lost: f32,
    found: f32,
    own: [[f32; 5]; 2],
    other: [[f32; 7]; 2],
    against: [f32; 6],
}
const FOR: [f32; 4] = [-0.25, 0.25, 0.5, 0.75];
/// As `teach/hold.py` fitted it.
const BELIEF: Belief = Belief {
    lost: 0.016725,
    found: 0.017494,
    own: [
        [-0.835, -0.221, 0.191, 0.207, 0.299],
        [-0.889, -0.026, -0.003, 0.029, 0.050],
    ],
    other: [
        [-0.186, -0.291, -0.293, -0.076, 0.000, -0.336, -0.146],
        [-0.032, -0.065, -0.051, -0.089, 0.091, -0.148, -0.544],
    ],
    against: [-0.044, -0.800, -0.118, 0.922, -0.170, -0.083],
};
/// A count is in step from when it is held this firmly, until it is held
/// less than that (`Grid::in_step`).
const IN_STEP: f32 = 0.6;
const OUT_OF_STEP: f32 = 0.3;
/// Whether the presets are given the hold (`Sense::hold`). Not yet: where
/// the beat is plain all along it is less sure of the count than it should
/// be, less than the lock is; and it has not been measured through rooms
/// and speakers.
pub const HOLD_KNOWN: bool = false;
/// Music repeats at twice and at half its tempo too, and as it thickens
/// and thins one or the other stands out, so the grid goes over from one to
/// the other. Where it does so while the count is in step, it takes the
/// bars with it: the beats are the same music's, counted every other one
/// or with one more between each two, so where a bar began one still
/// begins. (Before, all that fell on which beat was forgotten there, and
/// for the next bars whichever beat looked most like the first began one.)
const CARRIES: bool = true;

/// The pulse net's word on the beat (pulse.bin): how many beats a minute
/// it takes the music at (0 for no word) and how sure it is of that,
/// 0..1; how far through the beat it has the music, 0..1 (0 on the beat,
/// as the music sounds and not as it is heard), and how sure of that;
/// how near the first beat of a bar it has the music, 0..1 (1 on it,
/// 0 a beat to either side); and how far through the bar, 0..1 (0 on its
/// first beat, as the music sounds), and how sure of that.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Said {
    pub tempo: f32,
    pub tempo_sure: f32,
    pub beat: f32,
    pub beat_sure: f32,
    pub bar: f32,
    pub bar_place: f32,
    pub bar_sure: f32,
}

impl Said {
    /// The pulse net's answers to a look (`teach/teach_pulse.py`): the
    /// first two are a point on a circle, once round for a beat, and the
    /// further out the point the surer the net; the next two the same for
    /// the bar (the first of them also how near its first beat the music
    /// is); and from the fifth on, how likely each of forty tempos is,
    /// sixteen to a doubling from 40 beats a minute up. How fast: the
    /// likeliest tempo and the ones beside it, weighed by how likely each
    /// is, and how much of all that is likely they hold.
    pub fn of(out: &[f32]) -> Self {
        let tempos = &out[4..];
        let likeliest = Self::likeliest(out);
        let most = tempos[likeliest];
        let all: f32 = tempos.iter().map(|x| (x - most).exp()).sum();
        let beside = likeliest.saturating_sub(1)..(likeliest + 2).min(tempos.len());
        let (mut held, mut step) = (0.0, 0.0);
        for i in beside {
            let likely = (tempos[i] - most).exp() / all;
            held += likely;
            step += likely * i as f32;
        }
        Self {
            tempo: 40.0 * 2f32.powf(step / held / 16.0),
            tempo_sure: held,
            beat: (out[1].atan2(out[0]) / std::f32::consts::TAU).rem_euclid(1.0),
            beat_sure: out[0].hypot(out[1]).min(1.0),
            bar: out[2].clamp(0.0, 1.0),
            bar_place: (out[3].atan2(out[2]) / std::f32::consts::TAU).rem_euclid(1.0),
            bar_sure: out[2].hypot(out[3]).min(1.0),
        }
    }

    /// Which of the forty tempos the net holds likeliest (see `of`).
    pub fn likeliest(out: &[f32]) -> usize {
        let tempos = &out[4..];
        (0..tempos.len())
            .max_by(|&a, &b| tempos[a].total_cmp(&tempos[b]))
            .unwrap_or(0)
    }

    /// How near a beat the net has the music, `ago` seconds after it
    /// said so, where a beat takes `period` seconds: 1 on its beat and 0
    /// from a quarter of a beat off it, times how sure it is. (Its word
    /// is of a look's end, and the music has gone on since.)
    pub fn on_beat(&self, ago: f32, period: f64) -> f32 {
        let on = self.beat as f64 + if period > 0.0 { ago as f64 / period } else { 0.0 };
        self.beat_sure * (std::f64::consts::TAU * on).cos().max(0.0) as f32
    }

    /// How long a beat takes at the tempo the net named, in seconds (0
    /// if it named none).
    pub fn period(&self) -> f64 {
        if self.tempo > 0.0 {
            60.0 / self.tempo as f64
        } else {
            0.0
        }
    }
}
/// How many beats running are kept count of, each by its place among
/// them: enough to fold into bars of three and of four alike.
const ROUND: usize = 12;

/// How many beats the count shown may go on by at once, and still be the
/// same count gone on (a picture that stood still a while), not another.
const LEAP: f64 = 8.0;

/// The music's time at a moment (the one the picture's clock stands at),
/// as known from having heard the song through before (survey.rs): the
/// count of its beats there with the fraction of the one under way, the
/// seconds a beat takes, how firmly the grid had hold there and how firmly
/// the count is held (`Grid::lock`, `Grid::hold`), the beats to the bar,
/// and which beat begins one (a bar begins wherever the count is `first`
/// plus a multiple of `meter`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Known {
    pub beats: f64,
    pub period: f32,
    pub lock: f32,
    pub hold: f32,
    pub meter: usize,
    pub first: usize,
}

pub struct Grid {
    /// Beats a minute.
    pub tempo: f32,
    /// How far through the beat the music is, 0..1: 0 on the beat.
    pub beat: f32,
    /// How far through the bar, 0..1: 0 on its first beat.
    pub bar: f32,
    /// Bars begun so far: a whole number.
    pub bars: f32,
    /// Which beat of the bar it is, counted from 0.
    pub beat_of_bar: f32,
    /// How firmly the grid has hold of the music, 0..1: near 0 when there
    /// is no steady beat to find (silence, a rubato piano, a drone), and
    /// above about 0.5 once the beat is plain.
    pub lock: f32,
    /// How firmly the count shown is held, 0..1: how likely it is to be in
    /// step with the music still, however plain the beat is just now (see
    /// `Belief`).
    pub hold: f32,

    /// How firmly the grid itself has hold (which is `lock`, unless the
    /// music's time is known from elsewhere).
    sure: f32,
    /// How firmly the count is held by what the grid hears (which is
    /// `hold`, unless the music's time is known from elsewhere), as
    /// `belief` weighs it; what has happened to the count since the last
    /// look (gone over to an unrelated tempo, moved, begun again), and
    /// whether it was the net's then; whether it is in step as shown
    /// (`in_step`); and for how long, in seconds, the grid has been told of
    /// the music with too little of it heard for a look.
    holding: f32,
    belief: Belief,
    shaken: [bool; 3],
    weighed_led: bool,
    stepping: bool,
    waiting: f32,
    /// How many times the bars shown have moved (`bars_moved`); the count
    /// and the place in the bar last shown, which say whether they have;
    /// and whether they were only carried to another level since.
    moves: u32,
    placed: (i64, i64, i64),
    carried: bool,
    /// Whether the bars are carried to twice and half the tempo (`CARRIES`;
    /// a test may turn it on or off).
    pub(super) carries: bool,
    /// The music's time as known from having heard the song before, if it
    /// is, and whether it was when last shown; how many beats what is
    /// shown counts ahead of that (or of the grid's own count); and what
    /// is shown: the seconds a beat takes, which beat begins the bar, and
    /// the beats to the bar.
    known: Option<Known>,
    was_known: bool,
    shift: i64,
    showing: (f64, usize, usize),

    /// Onset strength: a ring of SPAN samples, where the next one goes, and
    /// how many have been written (up to SPAN).
    strength: Vec<f32>,
    /// (The same of the low end alone: where the kick and the bass play,
    /// which keep to the beat when much else plays around it.)
    lows: Vec<f32>,
    /// The notes sounding at each sample (the sound in each pitch class,
    /// less what all twelve share), and what of them has been heard since
    /// the last one.
    tones: Vec<[f32; 12]>,
    tone: [f32; 12],
    /// How much of the sound is notes, lately, 0..1: with drums alone
    /// there is no harmony to change, only noise that seems to.
    tuned: f32,
    head: usize,
    filled: usize,
    /// Seconds heard, the time and strength of the last frame, the time the
    /// next sample is due, and the time since the last look for the beat.
    time: f64,
    last: (f64, f32, f32),
    due: f64,
    since: f32,
    /// Each band's level at its loudest lately.
    peaks: [f32; 5],
    /// Scratch for a look: the strength in order, oldest first, with its
    /// slow trend taken out; its autocorrelation; and the comb's catch at
    /// each offset.
    flat: Vec<f32>,
    acf: Vec<f32>,
    comb: Vec<f32>,
    /// How strongly each beat period has stood out lately: as it is
    /// heard, and with the lean toward the likely tempo.
    raw: Vec<f32>,
    salience: Vec<f32>,
    /// The kick's and the snare's hits at each sample (how hard; 0 for
    /// none), and the hardest of each since the last one.
    struck: [Vec<f32>; 2],
    hit: [f32; 2],
    /// How plainly the kick and the snare have taken turns lately half a
    /// beat apart, a beat apart and two; the beat period they have
    /// settled the level at, in samples (0 where they have settled none);
    /// for how long they have said another since, and for how long there
    /// has been no music, in seconds.
    taking: [f32; 3],
    settled: f32,
    against: f32,
    quiet: f32,
    after_silence: bool,
    /// Whether those that hear the music over time are to begin again at
    /// this look, and whether they have in the silence there is now.
    hear_anew: bool,
    begun_in_silence: bool,
    /// Scratch: the autocorrelation of the newest samples alone. For how
    /// long they have gone at another tempo than the clock's, in seconds.
    near: Vec<f32>,
    other_for: f32,
    /// How many times what was heard was taken for another song; and
    /// whether whoever plays the music has said that the sound next heard
    /// after a silence is the same song going on.
    songs: u32,
    same: bool,
    /// Whether whoever plays the music has said that what sounds next is
    /// another song (a file was loaded).
    awaited: bool,
    /// Whether music that goes on at another tempo, with another sound,
    /// is told of as a song (also where the rest is left to the mind).
    by_tempo: bool,
    /// Whether the grid tells of songs by its own rules (a silence, music
    /// at another tempo): it does unless that is left to the mind.
    own: bool,
    /// When the last song was told, by the grid's own time; and the count
    /// before it, for as long as that runs on beside the new one.
    told_at: f64,
    stood: Option<Stood>,
    /// How many times the grid has begun again, how many of those were
    /// after a silence that the pulse net hears afresh after too, and when
    /// each song was told.
    #[cfg(test)]
    begun: u32,
    #[cfg(test)]
    silences: u32,
    #[cfg(test)]
    pub song_log: Vec<f64>,
    /// Why the grid began again or lost its hold, and when (see `Cause`);
    /// and what the last look made of the beat (see `Inside::looked`).
    #[cfg(test)]
    pub causes: Vec<(f64, Cause)>,
    #[cfg(test)]
    looked: [f32; 3],
    /// What each look said of the count shown (see `Weighed`).
    #[cfg(test)]
    pub weighed: Vec<Weighed>,
    /// How loud each band was at each sample; and the firmest the clock's
    /// hold has been lately.
    levels: Vec<[f32; 5]>,
    level: [f32; 5],
    firm: f32,
    /// How much new sound the low end has had at its most lately (over
    /// the newest samples, falling slowly).
    usual: f32,
    /// Whether the low end sounds as it has lately; and for how much
    /// longer a break is in the samples kept, in seconds.
    sounding: bool,
    broken: f32,
    /// Whether the grid has begun again and not yet gone over to a tempo
    /// since; and for how much longer the tempo it then went over to is
    /// held loosely, in seconds.
    afresh: bool,
    loose: f32,
    /// The beat period, in seconds, and in samples the whole number of
    /// them it was last settled on (0 before it has been).
    period: f64,
    lag: usize,
    /// Beats counted so far, with the fraction of the one under way; and
    /// how far the clock still has to be nudged, in beats.
    clock: f64,
    nudge: f64,
    /// The count as the picture is shown it: a moment on from the last of
    /// the music that was listened to (see `show`). And how far the picture
    /// is ahead of the sound being heard, in seconds, where it was not
    /// heard as it came (`Analysis::update` says).
    shown: f64,
    pub ahead: f32,
    /// How far off the beats the clock has been found lately, in beats: a
    /// clock that has hold of the music is found where it should be, look
    /// after look.
    wander: f32,
    /// For how long the comb has caught a good deal more away from the
    /// clock's beats than at them, in seconds.
    elsewhere: f32,
    /// What has fallen on each of twelve beats running, lately: the low
    /// end's new sound, and the harmony's changes. Folded in threes or in
    /// fours, they say how many beats the bar has and which is its first:
    /// a bar's first beat is where the bass most often comes in and the
    /// harmony most often moves.
    heavy: [f32; ROUND],
    turns: [f32; ROUND],
    /// What the pulse net says of the music just now (see `advise`), and
    /// its word tallied on each beat as the others are.
    advice: f32,
    advised: [f32; ROUND],
    /// Its word on the beat, how long ago it was said, and what its two
    /// words count for (see `advise_beat`); and how near a beat it had
    /// the music at each step of the history (as `strength` is kept).
    said: Said,
    said_for: f32,
    words: (f32, f32),
    on_beat: [f32; SPAN],
    /// Whether the grid has hold of the music (see `HELD`); the count the
    /// net leads (see `LEADS`) and the seconds a beat takes by it (0 until
    /// the net has said where the beat is), and whether it was shown last;
    /// and how sure the net and the grid must be, and how unsure the grid
    /// may grow before the net leads again (0: never), as a test may try
    /// others.
    held: bool,
    led: f64,
    led_period: f64,
    led_first: usize,
    was_led: bool,
    lead: (f32, f32, bool),
    /// Whether the net leads again, too, where a song is told with no
    /// silence before it (see `lead_anew`).
    lead_song: bool,
    /// Whether the net's word on the bar sets the bars: of the count it
    /// leads, and of the grid's own until the grid has claimed bars of
    /// its own (see `bar_led` and `choose_bars`); and that word, as each
    /// of the two counts has it. Measured on real recordings, at the
    /// marked beats of a song's first ten seconds the count shown then
    /// stands on the beat, at its place in the bar, at 36 in a hundred
    /// where it stood at 32 without (ballroom dances), and 58 where it
    /// stood at 52 (pop songs); on those it was not chosen on, 38 against
    /// 34 and 63 against 55. The bars after that are as they were.
    lead_bars: bool,
    /// How sure of the bar the net must be for its word to count, and for
    /// how many beats running another first beat must be said before it
    /// takes over (`BAR_SURE` and 2; a test may try others).
    bar_sure: f32,
    bar_move: u32,
    /// How many beats are tallied before the grid claims bars of its own
    /// (`CLAIM`; a test may try others).
    claim: u32,
    led_bars: Steady,
    clock_bars: Steady,
    /// Beats to the bar (three or four), and for how many beats running
    /// the other has looked likelier.
    meter: usize,
    other: u32,
    /// Which beat begins the bar, and a rival for that place with the
    /// beats it has led for.
    first: usize,
    rival: (usize, u32),
    /// How many beats have been tallied since the bars were forgotten,
    /// and whether a beat has been given the first place on what they
    /// showed (until then it has no claim to it).
    tallied: u32,
    claimed: bool,
}

impl Grid {
    /// Advance by `dt` seconds on what was told at a hop. (One that nobody
    /// heard leaves the grid where it was.)
    #[cfg(test)]
    pub fn tell(&mut self, told: &Told, dt: f32) {
        if told.missed {
            return;
        }
        self.advise(told.first);
        self.advise_beat(told.said, told.said_for);
        self.hear(&told.hop(), dt);
    }

    /// Take the pulse net's word on where the bar is: how much the music
    /// looks like the first beat of a bar just now, 0..1 (pulse.bin: a net
    /// taught on pieces whose bars are known). It is tallied beat by beat
    /// beside what the grid itself weighs, and counts where the bars are
    /// of four: bars of three the net was not taught.
    pub fn advise(&mut self, first: f32) {
        self.advice = first.clamp(0.0, 1.0);
    }

    /// Take the pulse net's word on the beat itself, said `ago` seconds
    /// ago: how fast it goes and where it falls. The grid still finds
    /// both in the sound; the net's word weighs on which of the tempos
    /// the music repeats at is the beat, and which of the places the
    /// comb catches at.
    pub fn advise_beat(&mut self, said: Said, ago: f32) {
        (self.said, self.said_for) = (said, ago);
    }

    /// Take the pulse net's words on the music just heard as it says them
    /// on hearing that again, begun again where a song began (`words`, one
    /// every `apart` seconds, the last of them said `since` seconds ago):
    /// they take the place of what it had said, wherever that is still
    /// weighed. Of what came before the first of them it has said nothing.
    pub fn advise_again(&mut self, words: &[Said], apart: f64, since: f64) {
        for i in 0..self.filled {
            // (The word there was at the sample's moment: the last said by
            // then.)
            let ago = self.time - self.due + (i + 1) as f64 / RATE - since;
            let back = (ago / apart - 1e-6).ceil().max(0.0) as usize;
            let near = words.len().checked_sub(back + 1).map_or(0.0, |at| {
                words[at].on_beat((back as f64 * apart - ago).max(0.0) as f32, self.period)
            });
            self.on_beat[(self.head + SPAN - 1 - i) % SPAN] = near;
        }
    }

    /// What the net's two words count for (a test may try others).
    fn words() -> (f32, f32) {
        #[cfg(test)]
        {
            let tried = |name: &str, usual: f32| std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(usual);
            (
                tried("BUTTERCANDY_TEMPO_WORD", TEMPO_WORD),
                tried("BUTTERCANDY_BEAT_WORD", BEAT_WORD),
            )
        }
        #[cfg(not(test))]
        (TEMPO_WORD, BEAT_WORD)
    }

    /// How sure the net must be for the count it leads to follow it (see
    /// `LEADS`), how sure the grid for it to have hold, and whether the net
    /// leads again after a silence (a test may try others; a net that must
    /// be more than wholly sure never leads).
    fn lead() -> (f32, f32, bool) {
        #[cfg(test)]
        {
            let tried = |name: &str, usual: f32| std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(usual);
            (
                tried("BUTTERCANDY_LEAD_SURE", LEADS),
                tried("BUTTERCANDY_LEAD_UNTIL", HELD),
                tried("BUTTERCANDY_LEAD_AGAIN", 1.0) > 0.0,
            )
        }
        #[cfg(not(test))]
        (LEADS, HELD, true)
    }

    /// Whether the net leads again where a song is told with no silence
    /// before it, until the grid has hold of the new one (a test may turn
    /// it off). Measured on recordings run together, in the first ten
    /// seconds after each change the count has 1.5 to 4.7 more of the
    /// beats in a hundred, on both halves, and nothing else changes.
    fn lead_song() -> bool {
        #[cfg(test)]
        {
            !std::env::var("BUTTERCANDY_LEAD_SONG").is_ok_and(|s| s == "0")
        }
        #[cfg(not(test))]
        true
    }

    /// Whether the net's word on the bar sets the bars (a test may turn
    /// it off).
    fn lead_bars() -> bool {
        Self::tried::<u8>("BUTTERCANDY_LEAD_BARS").is_none_or(|v| v > 0)
    }

    /// Whether the bars are carried to twice and half the tempo (a test may
    /// say).
    fn carries() -> bool {
        Self::tried::<u8>("BUTTERCANDY_CARRY_BARS").map_or(CARRIES, |v| v > 0)
    }

    /// What the count is weighed by (a test may try other numbers, from a
    /// file as `teach/hold.py` writes them).
    fn belief() -> Belief {
        #[cfg(test)]
        if let Some(path) = std::env::var_os("BUTTERCANDY_BELIEF") {
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
            let mut numbers = text.split_whitespace().map(|n| n.parse().expect("a number"));
            let mut next = || numbers.next().expect("as many numbers as a Belief has");
            return Belief {
                lost: next(),
                found: next(),
                own: std::array::from_fn(|_| std::array::from_fn(|_| next())),
                other: std::array::from_fn(|_| std::array::from_fn(|_| next())),
                against: std::array::from_fn(|_| next()),
            };
        }
        BELIEF
    }

    /// A value a test is trying in place of a setting (none outside tests).
    fn tried<T: std::str::FromStr>(_name: &str) -> Option<T> {
        #[cfg(test)]
        {
            std::env::var(_name).ok().and_then(|s| s.parse().ok())
        }
        #[cfg(not(test))]
        None
    }

    /// Advance by `dt` seconds on a hop that was kept.
    pub fn hear(&mut self, hop: &Hop, dt: f32) {
        self.update(&hop.flux, &hop.level, &hop.classes, hop.hits, hop.live, dt);
    }

    pub fn new() -> Self {
        Self {
            tempo: 120.0,
            beat: 0.0,
            bar: 0.0,
            bars: 0.0,
            beat_of_bar: 0.0,
            lock: 0.0,
            hold: 0.0,
            sure: 0.0,
            holding: 0.0,
            belief: Self::belief(),
            shaken: [false; 3],
            weighed_led: true,
            stepping: false,
            waiting: 0.0,
            moves: 0,
            placed: (0, 0, 4),
            carried: false,
            carries: Self::carries(),
            known: None,
            was_known: false,
            shift: 0,
            showing: (0.5, 0, 4),
            strength: vec![0.0; SPAN],
            lows: vec![0.0; SPAN],
            tones: vec![[0.0; 12]; SPAN],
            tone: [0.0; 12],
            tuned: 0.0,
            head: 0,
            filled: 0,
            time: 0.0,
            last: (0.0, 0.0, 0.0),
            due: 0.0,
            since: 0.0,
            peaks: [0.0; 5],
            flat: vec![0.0; SPAN],
            acf: vec![0.0; LAGS + 1],
            comb: vec![0.0; OFFSETS],
            raw: vec![0.0; LONGEST + 1],
            salience: vec![0.0; LONGEST + 1],
            struck: [vec![0.0; SPAN], vec![0.0; SPAN]],
            hit: [0.0; 2],
            taking: [0.0; 3],
            settled: 0.0,
            against: 0.0,
            quiet: 0.0,
            after_silence: false,
            hear_anew: false,
            begun_in_silence: false,
            near: vec![0.0; FAR + 1],
            other_for: 0.0,
            songs: 0,
            same: false,
            awaited: false,
            by_tempo: true,
            own: true,
            told_at: f64::NEG_INFINITY,
            stood: None,
            #[cfg(test)]
            begun: 0,
            #[cfg(test)]
            silences: 0,
            #[cfg(test)]
            song_log: Vec::new(),
            #[cfg(test)]
            causes: Vec::new(),
            #[cfg(test)]
            looked: [0.0; 3],
            #[cfg(test)]
            weighed: Vec::new(),
            levels: vec![[0.0; 5]; SPAN],
            level: [0.0; 5],
            firm: 0.0,
            usual: 0.0,
            sounding: true,
            broken: 0.0,
            afresh: false,
            loose: 0.0,
            period: 0.5,
            lag: 0,
            clock: 0.0,
            nudge: 0.0,
            shown: 0.0,
            ahead: 0.0,
            wander: 0.25,
            elsewhere: 0.0,
            heavy: [0.0; ROUND],
            turns: [0.0; ROUND],
            advice: 0.0,
            advised: [0.0; ROUND],
            said: Said::default(),
            said_for: 0.0,
            words: Self::words(),
            on_beat: [0.0; SPAN],
            held: false,
            led: 0.0,
            led_period: 0.0,
            led_first: 0,
            was_led: false,
            lead: Self::lead(),
            lead_song: Self::lead_song(),
            lead_bars: Self::lead_bars(),
            bar_sure: Self::tried("BUTTERCANDY_BAR_SURE").unwrap_or(BAR_SURE),
            bar_move: Self::tried("BUTTERCANDY_BAR_MOVE").unwrap_or(2),
            claim: Self::tried("BUTTERCANDY_CLAIM").unwrap_or(CLAIM),
            led_bars: Steady::default(),
            clock_bars: Steady::default(),
            meter: 4,
            other: 0,
            first: 0,
            rival: (0, 0),
            tallied: 0,
            claimed: false,
        }
    }

    /// The beat period in seconds.
    pub fn period(&self) -> f32 {
        self.showing.0 as f32
    }

    /// The grid's own count of beats where the music has been heard to,
    /// whatever is known of the song besides.
    pub fn heard(&self) -> f64 {
        self.clock + LATE as f64 / self.period
    }

    /// From here on show the music's time as it is `known` (in a song
    /// heard through before, at the moment the picture's clock stands
    /// at), or as the grid itself hears it (`None`). The grid goes on
    /// hearing either way.
    pub fn know(&mut self, known: Option<Known>) {
        self.known = known;
    }

    /// Beats counted so far, with the fraction of the one under way: a clock
    /// that only ever runs forward, whatever the grid decides about bars.
    pub fn beats(&self) -> f64 {
        self.shown
    }

    /// Which beat begins the bar: a bar begins wherever `beats()` is this
    /// plus a multiple of `meter()`.
    pub fn first(&self) -> usize {
        self.showing.1
    }

    /// The bars of the count the grid hears by (`heard()`): which beat of
    /// it begins one, and the beats to the bar. The count shown may run
    /// apart from that one (where the net led it, or a song known is
    /// shown), and `first()` is of the count shown.
    pub fn own_bars(&self) -> (usize, usize) {
        let meter = self.meter.max(1);
        (self.first % meter, meter)
    }

    /// And how long a beat of that count is, in seconds.
    pub fn own_period(&self) -> f32 {
        self.period as f32
    }

    #[cfg(test)]
    pub fn tuned(&self) -> f32 {
        self.tuned
    }

    /// (What has fallen on each beat of the bar, from its first: the low
    /// end's new sound and the harmony's changes, each as a share.)
    #[cfg(test)]
    pub fn fallen(&self) -> [[f32; 4]; 2] {
        [&self.heavy, &self.turns].map(|tally| {
            let total = tally.iter().sum::<f32>().max(1e-6);
            let mut out = [0.0f32; 4];
            for (j, v) in tally.iter().enumerate() {
                out[(j + self.meter - self.first % self.meter) % self.meter] += v / total;
            }
            out
        })
    }

    /// Beats to the bar: four, or three once the music has shown itself
    /// to go in threes.
    pub fn meter(&self) -> usize {
        self.showing.2
    }

    /// Advance by `dt` seconds. `flux` is how far each of `BANDS` has risen
    /// above where it was a moment ago and `level` how loud it is (both as
    /// the norm of the FFT bins in it); `classes` the sound in each pitch
    /// class (C, C#, ... B); `live` whether music is playing.
    pub fn update(
        &mut self,
        flux: &[f32; 5],
        level: &[f32; 5],
        classes: &[f32; 12],
        hits: [f32; 2],
        live: bool,
        dt: f32,
    ) {
        let dt = dt.max(1e-4);
        self.time += dt as f64;
        for (hit, now) in self.hit.iter_mut().zip(hits) {
            *hit = hit.max(now);
        }
        // (What all twelve classes share is noise and drums, and no note.)
        let all = classes.iter().sum::<f32>();
        let shared = all / 12.0;
        let mut notes = 0.0;
        for (tone, class) in self.tone.iter_mut().zip(classes) {
            let note = if live { (class - shared).max(0.0) } else { 0.0 };
            *tone += note;
            notes += note;
        }
        if live && all > 1e-9 {
            self.tuned += (notes / all - self.tuned) * (1.0 - (-dt / 2.0).exp());
        }

        // ---- onset strength, at RATE samples a second -----------------------
        // Each band's new sound against its own loudness, so that a quiet
        // hat counts beside a loud pad; and compressed, so that one huge kick
        // does not stand for the whole pattern.
        let (mut strength, mut low) = (0.0, 0.0);
        for (b, (&flux, &level)) in flux.iter().zip(level).enumerate() {
            self.peaks[b] = level.max(self.peaks[b] * (-dt * 0.5).exp());
            let rise = flux / self.peaks[b].max(1e-4);
            let new = WEIGHTS[b] * (1.0 + 4.0 * rise).ln();
            strength += new;
            if b == 0 {
                low = new;
            }
        }
        if !live {
            (strength, low) = (0.0, 0.0);
        }
        self.level = *level;
        // After a silence, what sounds is heard afresh.
        self.after_silence = false;
        self.hear_anew = false;
        let hush = !live || level.iter().zip(&self.peaks).all(|(level, peak)| *level <= HUSH * peak);
        if hush {
            self.quiet += dt;
            // (Those that hear the music over time begin again as soon as
            // the silence has lasted long enough to let go, while it is
            // still silent, so that they hear the music come back from its
            // first sound. Not where whoever plays it has already said
            // that the same song goes on.)
            if self.quiet >= LET_GO && !self.begun_in_silence && !self.same {
                (self.hear_anew, self.begun_in_silence) = (true, true);
            }
            // (The count has run on through it, and the music may come back
            // anywhere in a beat.)
            if self.quiet >= LET_GO {
                self.holding = 0.0;
            }
        } else {
            if self.quiet >= LET_GO {
                // It is taken for another song, unless whoever plays the
                // music has said that the same one goes on. (Where songs
                // are left to the mind, only on the player's word, at the
                // first sound of all, and after a silence too long to be
                // heard through: a shorter one may be a pause, and the
                // mind hears which.)
                if !self.same && (self.own || self.awaited || self.songs == 0 || self.quiet >= FORGOTTEN) {
                    self.told_song();
                }
                // (For the time it may still be the same song: its tempo and its bars
                // are kept until what sounds now says otherwise. But what
                // the drums settled they must say again, the clock's hold
                // is in doubt, and what fell on which beat counts for
                // little beside what is to come.)
                self.begin_again(0);
                #[cfg(test)]
                self.causes.push((self.time, Cause::Silence));
                self.sure *= 0.5;
                // (Unless it was a pause whoever plays the music has told
                // of, the net hears afresh too, and its beat is shown until
                // the grid has hold again.)
                self.after_silence = !self.same;
                // (Where they had no silence to begin again in, a song
                // being awaited: now.)
                self.hear_anew = self.after_silence && !self.begun_in_silence;
                #[cfg(test)]
                {
                    self.silences += self.after_silence as u32;
                }
                if self.lead.2 && !self.same {
                    self.let_go();
                }
                for tally in [&mut self.heavy, &mut self.turns] {
                    for v in tally.iter_mut() {
                        *v *= 0.25;
                    }
                }
            }
            self.same = false;
            self.awaited = false;
            self.quiet = 0.0;
            self.begun_in_silence = false;
        }
        let (t0, v0, l0) = self.last;
        while self.due <= self.time {
            let f = ((self.due - t0) / (self.time - t0).max(1e-9)).clamp(0.0, 1.0) as f32;
            self.strength[self.head] = v0 + (strength - v0) * f;
            self.lows[self.head] = l0 + (low - l0) * f;
            // (How near a beat the pulse net has the music.)
            self.on_beat[self.head] = self.said.on_beat(self.said_for, self.period);
            self.tones[self.head] = std::mem::take(&mut self.tone);
            self.levels[self.head] = self.level;
            for (struck, hit) in self.struck.iter_mut().zip(&mut self.hit) {
                struck[self.head] = std::mem::take(hit);
            }
            self.head = (self.head + 1) % SPAN;
            self.filled = (self.filled + 1).min(SPAN);
            self.due += 1.0 / RATE;
        }
        self.last = (self.time, strength, low);

        // ---- the clock ------------------------------------------------------
        // Running at the tempo, and nudged toward the beats as they are found,
        // a quarter of a second at a time; but never backward, and never at
        // less than a quarter of its pace, so the count only climbs.
        let step = dt as f64 / self.period;
        let take = self.nudge * (dt as f64 / 0.25).min(1.0);
        self.nudge -= take;
        let before = self.clock;
        self.clock += (step + take).max(step * 0.25);
        if self.clock.floor() > before.floor() {
            self.on_beat();
        }

        // ---- the net's count ------------------------------------------------
        // Until the grid has hold: at every moment where the net has the
        // beat, as near as the count can be put there without going back
        // (its word is of the music as it sounds, and the count is kept as
        // the clock is, `LATE` behind that); between its words, and while it
        // is unsure, running at the tempo it named. From when the grid has
        // hold, the grid's own.
        let said = self.said;
        if self.held {
            (self.led, self.led_period) = (self.clock, self.period);
        } else if said.tempo > 0.0 && said.beat_sure >= self.lead.0 {
            self.led_period = said.period().clamp(FASTEST as f64 / RATE, LONGEST as f64 / RATE);
            let step = dt as f64 / self.led_period;
            let at = said.beat as f64 + (self.said_for - LATE) as f64 / self.led_period;
            let off = (at - self.led.fract() + 0.5).rem_euclid(1.0) - 0.5;
            let was = self.led;
            self.led += (step + off).max(step * 0.25);
            if self.lead_bars && self.led.floor() > was.floor() {
                self.bar_led(said);
            }
        } else if self.led_period > 0.0 {
            self.led += dt as f64 / self.led_period;
        }

        // ---- looking for the beat ---------------------------------------------
        self.since += dt;
        if live && self.since >= EVERY && self.filled >= LEAST {
            self.since = 0.0;
            self.look();
        } else if live && self.filled < LEAST {
            // (With too little heard to look for the beat, there is only
            // the net's word on the count.)
            self.waiting += dt;
            if self.waiting >= EVERY {
                self.waiting = 0.0;
                self.weigh(None, false, false);
            }
        }
        if !live {
            // Nothing to hold on to: the clock runs on at the last tempo.
            self.sure *= (-dt / 1.2).exp();
        }

        self.same_after_all();
        self.show(self.ahead);
    }

    /// Tell the picture where in the music it is: `lead` seconds on from
    /// the last of the music that was listened to, the clock having run on
    /// at the tempo meanwhile.
    pub fn show(&mut self, lead: f32) {
        let led = !self.held && self.lead.0 <= 1.0;
        let (count, period, first, meter) = match self.known {
            // (Known where the picture's clock stands, not `lead` behind it.)
            Some(k) => {
                (self.lock, self.hold) = (k.lock, k.hold);
                (k.beats, k.period as f64, k.first, k.meter.max(1))
            }
            None => {
                (self.lock, self.hold) = (self.sure, self.holding);
                // (Until the grid has hold, the net's count; and its bars
                // from where it began, for which beat begins one the grid
                // has found of its own count.)
                let (count, period) = if !led {
                    (self.clock + (lead + LATE) as f64 / self.period, self.period)
                } else if self.led_period > 0.0 {
                    (self.led + (lead + LATE) as f64 / self.led_period, self.led_period)
                } else {
                    (self.led, self.period)
                };
                (count, period, if led { self.led_first } else { self.first }, self.meter)
            }
        };
        // (Where it goes over from the net's count to the grid's, it goes
        // on from where it was: to whichever of the grid's beats is nearest
        // the one it was at.)
        if self.known.is_none() && led != self.was_led {
            self.shift -= (count + self.shift as f64 - self.shown).round() as i64;
        }
        // (Taken up at once.)
        let first = if self.known.is_none() && !led {
            self.first
        } else {
            first
        };
        self.was_led = led;
        // The count shown only ever runs forward (but for the small steps
        // back that put it right), and without a leap. Where what is known
        // counts from somewhere else (another song, another place in this
        // one, the grid's own count again), it goes on from where it was,
        // and the bars with it.
        // (The grid's own count may step back a little, a known one
        // hardly at all: it is taken up a beat on instead.)
        let on = count + self.shift as f64 - self.shown;
        let back = if self.known.is_some() || self.was_known {
            0.05
        } else {
            0.5
        };
        if !(-back..=LEAP).contains(&on) {
            self.shift += (-on).ceil() as i64;
        }
        self.was_known = self.known.is_some();
        self.shown = count + self.shift as f64;
        let first = (first as i64 + self.shift).rem_euclid(meter as i64) as usize;
        self.showing = (period, first, meter);
        let whole = self.shown.floor();
        let counted = whole as i64 - first as i64;
        let meter = meter as i64;
        let of_bar = counted.rem_euclid(meter);
        // (They have not where the count was only renumbered, and the beat
        // that begins a bar with it: the bars go on from where they were.)
        let (was, place, beats) = self.placed;
        let went_on = beats == meter && (place + whole as i64 - was - of_bar).rem_euclid(meter) == 0;
        if !std::mem::take(&mut self.carried) && !went_on {
            self.moves += 1;
        }
        self.placed = (whole as i64, of_bar, meter);
        self.beat = (self.shown - whole) as f32;
        self.beat_of_bar = of_bar as f32;
        self.bar = (of_bar as f32 + self.beat) / meter as f32;
        self.bars = counted.div_euclid(meter) as f32;
        self.tempo = (60.0 / period) as f32;
        self.stepping = self.hold >= if self.stepping { OUT_OF_STEP } else { IN_STEP };
    }

    /// Whether the count shown is in step with the music: from when it is
    /// held firmly (`IN_STEP`) until it is hardly held at all
    /// (`OUT_OF_STEP`). For what counts beats or bars through a song, and
    /// would begin again where the count was lost.
    pub fn in_step(&self) -> bool {
        self.stepping
    }

    /// How many times the bars have moved: which beat of the music begins
    /// one, or how many beats they have. (`first()` is told of the count
    /// shown, so it changes where that is only renumbered too.)
    pub fn bars_moved(&self) -> u32 {
        self.moves
    }

    /// Whether the bars of the count shown are known: the net has set them,
    /// or enough beats have been told apart. Until then the beat that
    /// begins one is whichever looks most like it so far, and may be
    /// another at the next beat.
    pub fn bars_known(&self) -> bool {
        if self.known.is_some() {
            true
        } else if !self.held && self.lead.0 <= 1.0 {
            self.led_bars.set
        } else {
            self.claimed || (self.lead_bars && self.clock_bars.set)
        }
    }

    /// Some of the music went by unheard (a hitch of the picture's): the
    /// count did not run on through it, and may be anywhere in a beat.
    pub fn missed_some(&mut self) {
        self.holding *= 0.5;
    }

    /// A beat has just begun.
    fn on_beat(&mut self) {
        // What a few bars of music ago looked like counts for less.
        let keep = 0.97;
        for tally in [&mut self.heavy, &mut self.turns, &mut self.advised] {
            for v in tally.iter_mut() {
                *v *= keep;
            }
        }
        // (The net speaks of the music as it is now: of the beat that has
        // just begun.)
        self.advised[(self.clock.floor() as i64).rem_euclid(ROUND as i64) as usize] += self.advice;
        // (And its word on where in the bar this beat falls, where it goes
        // at the grid's tempo: for the bars until the grid has claimed its
        // own.)
        if self.lead_bars {
            let meter = self.meter.max(1) as i64;
            let said = self.said;
            let agrees = said.tempo > 0.0 && (said.period() / self.period).log2().abs() < BAR_AGREES;
            let place = if agrees {
                self.place(said, self.period, meter)
            } else {
                None
            };
            self.clock_bars
                .hear(self.clock.floor() as i64, place, meter, self.bar_move);
        }
        // What fell on the beat that has just ended: the most of the low
        // end's new sound within a few samples of where it began; and how
        // much of its notes were not among the notes of the beat before
        // it (a chord may swell in well behind its beat, so the whole of
        // each beat is weighed).
        let beat = self.clock.floor() as i64 - 1;
        let long = self.period * RATE;
        let back = ((self.clock - beat as f64) * long).round() as usize;
        if 2 * back + 8 < self.filled.min(SPAN - 8) {
            let at = |ago: usize| (self.head + 2 * SPAN - 1 - ago) % SPAN;
            let slot = beat.rem_euclid(ROUND as i64) as usize;
            self.heavy[slot] += (back - 3..=back + 3).map(|ago| self.lows[at(ago)]).fold(0.0, f32::max);
            let notes = |from: usize, to: usize| {
                let mut sum = [0.0f32; 12];
                for ago in from..to {
                    for (sum, tone) in sum.iter_mut().zip(&self.tones[at(ago)]) {
                        *sum += tone;
                    }
                }
                let all = sum.iter().sum::<f32>().max(1e-9);
                sum.map(|v| v / all)
            };
            let (this, last) = (notes(0, back), notes(back, 2 * back));
            self.turns[slot] += this.iter().zip(&last).map(|(a, b)| (a - b).max(0.0)).sum::<f32>();
            self.tallied += 1;
        }
        self.choose_bars();
    }

    /// Count at a new tempo, which has to earn its hold; and the bars
    /// counted at the old one say nothing about it.
    fn start_over(&mut self) {
        self.sure *= 0.5;
        self.wander = 0.25;
        self.forget_bars();
    }

    /// Forget what fell on which beat: at a new tempo, the beats it was
    /// learned from are not this music's.
    fn forget_bars(&mut self) {
        self.heavy = [0.0; ROUND];
        self.turns = [0.0; ROUND];
        self.advised = [0.0; ROUND];
        self.clock_bars = Steady::default();
        self.rival = (self.first, 0);
        self.other = 0;
        self.tallied = 0;
        self.claimed = false;
    }

    /// The bars go on at another level of the same beat: the count's beat
    /// `first` begins one, where the one the clock had as the first of its
    /// bar stood. They are kept until what sounds now says otherwise: what
    /// fell on each beat of the bar is told of the beats from there, and
    /// counts for little beside what is to come (as after a silence).
    fn carry_bars(&mut self, first: i64) {
        let meter = self.meter.max(1);
        let by = (first - self.first as i64).rem_euclid(meter as i64) as usize;
        for tally in [&mut self.heavy, &mut self.turns, &mut self.advised] {
            tally.rotate_right(by);
            for v in tally.iter_mut() {
                *v *= 0.25;
            }
        }
        let on = |beat: usize| (beat + by) % meter;
        self.first = on(self.first);
        self.rival.0 = on(self.rival.0);
        self.clock_bars = Steady {
            said: None,
            first: on(self.clock_bars.first),
            set: self.clock_bars.set,
            rival: (0, 0),
        };
        self.carried = true;
    }

    /// How much each beat of a bar of `meter` beats looks like its first.
    fn firstness(&self, meter: usize) -> [f32; 4] {
        let fold = |tally: &[f32; ROUND]| {
            let total = tally.iter().sum::<f32>().max(1e-6);
            let mut out = [0.0f32; 4];
            for (j, v) in tally.iter().enumerate() {
                out[j % meter] += v / total;
            }
            out
        };
        let (heavy, turns) = (fold(&self.heavy), fold(&self.turns));
        let tuned = ((self.tuned - TUNED.0) / (TUNED.1 - TUNED.0)).clamp(0.0, 1.0);
        std::array::from_fn(|k| heavy[k] + tuned * turns[k])
    }

    /// The same with the pulse net's word weighed in: for choosing which
    /// beat begins a bar of four, not for choosing between threes and
    /// fours.
    fn firstness_advised(&self, meter: usize) -> [f32; 4] {
        let mut out = self.firstness(meter);
        #[cfg(test)]
        let weight = std::env::var("BUTTERCANDY_ADVICE")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(ADVICE);
        #[cfg(not(test))]
        let weight = ADVICE;
        let total = self.advised.iter().sum::<f32>();
        if meter == 4 && total > 1e-3 {
            for (j, v) in self.advised.iter().enumerate() {
                out[j % 4] += weight * v / total;
            }
        }
        out
    }

    /// Begin again, with only the newest `keep` samples: what was heard
    /// before them was other music (another song, or this one before a
    /// silence) and says nothing of what plays now. The count runs on,
    /// and the tempo is kept until what plays now shows another; what the
    /// drums settled, they must say again.
    fn begin_again(&mut self, keep: usize) {
        self.filled = self.filled.min(keep);
        self.raw.fill(0.0);
        self.salience.fill(0.0);
        self.unsettle();
        self.elsewhere = 0.0;
        self.other_for = 0.0;
        self.afresh = true;
        self.shaken[2] = true;
        #[cfg(test)]
        {
            self.begun += 1;
        }
    }

    /// How many times the grid has begun again: at a silence, or where
    /// the music plainly went on at another tempo.
    #[cfg(test)]
    pub fn begun(&self) -> u32 {
        self.begun
    }

    /// What the grid still weighs of the pulse net's word on the beat: how
    /// near one it had the music at each sample the grid goes by, with how
    /// many seconds ago that was taken; and the seconds a beat of the
    /// grid's own count takes, by which the words are aged.
    #[cfg(test)]
    pub fn words_weighed(&self) -> (Vec<(f64, f32)>, f64) {
        let words = (0..self.filled).map(|i| {
            let ago = self.time - self.due + (i + 1) as f64 / RATE;
            (ago, self.on_beat[(self.head + SPAN - 1 - i) % SPAN])
        });
        (words.collect(), self.period)
    }

    /// How many times the music has sounded again after a silence that
    /// what follows is heard afresh after (`after_a_silence`).
    #[cfg(test)]
    pub fn silences(&self) -> u32 {
        self.silences
    }

    /// How many songs have begun in the grid's hearing: the first sound
    /// after a silence is one beginning, and so is music that plainly
    /// becomes other music with no silence between.
    pub fn songs(&self) -> u32 {
        self.songs
    }

    /// How much of the newest of what it has heard the grid goes by, in
    /// seconds: ten at most, and once it has begun again, what it kept then
    /// and what it has heard since. (When a song has just been told, that
    /// is what it takes to be the new song's.)
    pub fn goes_by(&self) -> f32 {
        self.filled as f32 / RATE as f32
    }

    /// Whoever plays the music says that what sounds next is another song
    /// (a file has been loaded): it is one from its first sound, silence
    /// before it or none.
    pub fn expect_another(&mut self) {
        self.quiet = self.quiet.max(LET_GO);
        self.same = false;
        self.awaited = true;
    }

    /// It has been quiet for `ago` seconds already, as it turns out: what
    /// sounded since was only the room that a microphone stands in
    /// (hearing.rs).
    pub fn was_quiet(&mut self, ago: f32) {
        self.quiet = self.quiet.max(ago);
    }

    /// Leave to the mind (mind.rs), which hears a change of song in the
    /// sound itself, whether what follows a silence is another song: a
    /// silence may be a pause. The grid then tells of a song on the word
    /// of whoever plays the music, at the first sound of all, after a
    /// silence too long to be heard through, and, as before, where the
    /// music goes on at another tempo with another sound: measured, the
    /// mind and that rule together tell of far more of the songs skipped
    /// and cut to than either alone. (It still hears afresh after any
    /// silence.)
    pub fn leave_songs_to_the_mind(&mut self, leave: bool) {
        self.own = !leave;
    }

    /// Tell of songs by the grid's own rules as well as on the mind's word.
    #[cfg(test)]
    pub fn tell_songs_too(&mut self) {
        self.own = true;
    }

    /// Tell of no song where the music goes on at another tempo (to
    /// measure the mind alone).
    #[cfg(test)]
    pub fn tell_by_tempo(&mut self, tell: bool) {
        self.by_tempo = tell;
    }

    /// Or that what sounds next, after the silence there is now, is the
    /// same song going on (it was paused).
    pub fn expect_same(&mut self) {
        self.same = true;
    }

    /// Whether a song is awaited: a file has been loaded, or nothing has
    /// sounded for `LET_GO` seconds, and whatever sounds next will be told
    /// of as a song beginning. For those that plan ahead of the music, and
    /// would not have what they planned land on a song's first sound.
    pub fn expects(&self) -> bool {
        self.quiet >= LET_GO && !self.same
    }

    /// Whether nothing has sounded for `LET_GO` seconds, whatever is to sound
    /// next.
    pub fn silent(&self) -> bool {
        self.quiet >= LET_GO
    }

    /// Whether the music has just sounded again after a silence of
    /// `LET_GO` or more that whoever plays it has not said was a pause.
    pub fn after_a_silence(&self) -> bool {
        self.after_silence
    }

    /// Whether those that hear the music over time (the pulse net) are to
    /// begin again at this look: as soon as a silence has lasted `LET_GO`,
    /// while it is still silent, so that they hear what comes after it
    /// from its first sound; or, where a song was awaited with no such
    /// silence before it, when it sounds. Not where whoever plays the
    /// music has said, by then, that the same song goes on. (The app's
    /// own pause is told only once the music is back.)
    pub fn hear_anew(&self) -> bool {
        self.hear_anew
    }

    /// Another song has begun a moment ago, with no silence before it:
    /// so says the mind (mind.rs), which hears a change of song in the
    /// sound itself; or so it said, `waited` seconds ago. It is counted,
    /// unless a song was told in the `HEARD` seconds before it said so (the
    /// same one, told here by the silence before it or by its tempo), and
    /// the music is heard afresh from about where the song began, as after
    /// a change of tempo.
    pub fn another_song(&mut self, waited: f32) {
        if self.time - (waited as f64) - self.told_at < HEARD {
            return;
        }
        self.told_song();
        self.begin_again(SINCE + (waited * RATE as f32).round() as usize);
        #[cfg(test)]
        self.causes.push((self.time, Cause::Mind));
        self.lead_anew();
    }

    /// Whether the period `at` is twice or half the clock's.
    fn octave(&self, at: usize) -> bool {
        self.lag > 0 && ((at as f32 / self.lag as f32).log2().abs() - 1.0).abs() < SIMPLY
    }

    /// Whether the period `at` is a simple multiple of the clock's.
    fn related(&self, at: usize) -> bool {
        let ratio = at as f32 / self.lag.max(1) as f32;
        SIMPLE.iter().any(|simple| (ratio / simple).log2().abs() < SIMPLY)
    }

    /// The count as it stands just now, where the bars of it are known.
    pub fn stands(&self) -> Option<Stood> {
        if self.known.is_some() || !self.bars_known() {
            return None;
        }
        let own = self.held || self.lead.0 > 1.0;
        let (count, period, first) = if own {
            (self.clock, self.period, self.first)
        } else {
            (self.led, self.led_period, self.led_first)
        };
        // (Of the count the net leads, the grid has told no beats apart.)
        let kept = if own {
            ([self.heavy, self.turns, self.advised], self.tallied, self.claimed)
        } else {
            Default::default()
        };
        (period > 0.0).then_some(Stood {
            at: self.time,
            count,
            period,
            first: first % self.meter,
            meter: self.meter,
            tallies: kept.0,
            tallied: kept.1,
            claimed: kept.2,
        })
    }

    /// Have the count as it stood where a song has just been told (if it
    /// did) run on beside the new one, to take its bars up again should it
    /// be the same song after all.
    pub fn run_on(&mut self, stood: Option<Stood>) {
        self.stood = stood;
    }

    /// Whether the count before the song told last runs on beside this one.
    #[cfg(test)]
    pub fn runs_on(&self) -> bool {
        self.stood.is_some()
    }

    /// Take up the bars of the count before the song told last, where the
    /// count since has hold and comes to the same beats (see `Stood`).
    fn same_after_all(&mut self) {
        let Some(stood) = self.stood else { return };
        if self.quiet >= LET_GO || self.time - stood.at > SAME_FOR {
            self.stood = None;
            return;
        }
        let own = self.held || self.lead.0 > 1.0;
        let (count, period) = if own {
            (self.clock, self.period)
        } else {
            (self.led, self.led_period)
        };
        let by = count - stood.count - (self.time - stood.at) / stood.period;
        let same =
            (period / stood.period - 1.0).abs() <= SAME_TEMPO && (by - by.round()).abs() * stood.period <= SAME_BEAT;
        if self.holding < IN_STEP || !same {
            return;
        }
        // (The same beats, but for how they are numbered.)
        let by = (by.round() as i64).rem_euclid(ROUND as i64) as usize;
        self.meter = stood.meter;
        let first = (stood.first + by) % stood.meter;
        let bars = Steady {
            said: None,
            first,
            set: true,
            rival: (first, 0),
        };
        // (The net has heard a few seconds of the song, and the grid may yet
        // go to another tempo and back, and forget the bars there: for as
        // long as the count before runs on, neither moves them.)
        if !own {
            (self.led_first, self.led_bars) = (first, bars);
            return;
        }
        (self.first, self.clock_bars) = (first, bars);
        (self.rival, self.other) = ((first, 0), 0);
        (self.tallied, self.claimed) = (stood.tallied, stood.claimed);
        for (tally, mut was) in [&mut self.heavy, &mut self.turns, &mut self.advised]
            .into_iter()
            .zip(stood.tallies)
        {
            was.rotate_right(by);
            *tally = was;
        }
    }

    fn told_song(&mut self) {
        self.songs += 1;
        self.stood = None;
        self.told_at = self.time;
        self.holding = 0.0;
        #[cfg(test)]
        self.song_log.push(self.time);
    }

    /// Whether the newest samples, which go at a tempo that is none of
    /// the clock's, are of another song than what came before them (see
    /// `CHANGED`).
    fn another(&self, n: usize) -> bool {
        // (With next to nothing before the newest samples, there is
        // nothing for them to be unlike.)
        if n < RECENT + LEAST {
            return false;
        }
        let ring = |i: usize| (self.head + SPAN - n + i) % SPAN;
        let (then, now) = (n.saturating_sub(RECENT + BEFORE)..n - RECENT, n - RECENT..n);
        // The bands' balance: how much louder each is now than then, and
        // how far apart those lie (what all the bands share is only the
        // music being louder or quieter).
        let loud = |span: std::ops::Range<usize>| -> [f32; 5] {
            let count = span.len().max(1) as f32;
            let mut sum = [0.0f32; 5];
            for i in span {
                for (sum, level) in sum.iter_mut().zip(&self.levels[ring(i)]) {
                    *sum += level;
                }
            }
            sum.map(|sum| (sum / count + 1e-9).ln())
        };
        let (was, is) = (loud(then.clone()), loud(now.clone()));
        let louder: [f32; 5] = std::array::from_fn(|b| is[b] - was[b]);
        let shared = louder.iter().sum::<f32>() / 5.0;
        let balance = (louder.iter().map(|l| (l - shared) * (l - shared)).sum::<f32>() / 5.0).sqrt();
        // The notes sounding, then and now.
        let notes = |span: std::ops::Range<usize>| -> [f32; 12] {
            let mut sum = [0.0f32; 12];
            for i in span {
                for (sum, tone) in sum.iter_mut().zip(&self.tones[ring(i)]) {
                    *sum += tone;
                }
            }
            sum
        };
        let (was, is) = (notes(then), notes(now));
        let dot = |a: &[f32; 12], b: &[f32; 12]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
        let unlike = 1.0 - dot(&was, &is) / (dot(&was, &was) * dot(&is, &is)).sqrt().max(1e-12);
        (unlike >= CHANGED[0]) as u8 + (balance >= CHANGED[1]) as u8 + (self.firm >= FIRM) as u8 >= 2
    }

    /// Let go of the level the drums settled: the next music may be
    /// counted otherwise.
    fn unsettle(&mut self) {
        self.settled = 0.0;
        self.taking = [0.0; 3];
        self.against = 0.0;
    }

    /// Settle how many beats the bar has and which begins it.
    fn choose_bars(&mut self) {
        // In threes or in fours: whichever fold piles more onto one beat
        // than onto the rest. The other takes over only after it has
        // looked likelier for two bars running, and plainly.
        let stand_out = |meter: usize| {
            let f = self.firstness(meter);
            let most = f[..meter].iter().cloned().fold(0.0, f32::max);
            most - f[..meter].iter().sum::<f32>() / meter as f32
        };
        let other = 7 - self.meter;
        if stand_out(other) > 1.5 * stand_out(self.meter) + 0.05 {
            self.other += 1;
            if self.other >= 8 {
                self.meter = other;
                self.other = 0;
                self.rival = (0, 0);
                self.clock_bars = Steady::default();
                let f = self.firstness_advised(other);
                self.first = (0..other).max_by(|&a, &b| f[a].total_cmp(&f[b])).unwrap_or(0);
            }
        } else {
            self.other = 0;
        }
        // Which beat begins the bar: another takes the place only after
        // it has looked more like it for four beats running.
        let meter = self.meter;
        let f = self.firstness_advised(meter);
        let best = (0..meter).max_by(|&a, &b| f[a].total_cmp(&f[b])).unwrap_or(0);
        self.first %= meter;
        // (After the bars were forgotten the beat that had the place has
        // no claim to it: for the first bars, it is whichever looks most
        // like the first.)
        if !self.claimed {
            self.first = if self.lead_bars && self.clock_bars.set {
                self.clock_bars.first % meter
            } else {
                best
            };
            self.rival = (self.first, 0);
            self.claimed = self.tallied >= self.claim;
            return;
        }
        if best != self.first && f[best] > f[self.first] + 0.1 {
            // (In four, a beat and the one half a bar from it can look
            // much alike, and lead by turns: that is one run, not two.)
            if self.rival.0 == best || (meter == 4 && self.rival.0 == (best + 2) % 4) {
                self.rival = (best, self.rival.1 + 1);
            } else {
                self.rival = (best, 1);
            }
            if self.rival.1 >= 4 {
                self.first = best;
                self.rival = (best, 0);
            }
        } else {
            self.rival.1 = 0;
        }
    }

    /// Look for the tempo and the beats in what has been heard.
    fn look(&mut self) {
        let n = self.filled;
        // In order, oldest first, less its trend over a third of a second
        // (what is left is the onsets, standing up out of the noise).
        for i in 0..n {
            self.flat[i] = self.strength[(self.head + SPAN - n + i) % SPAN];
        }
        let half = 16;
        let mut sum: f32 = self.flat[..half.min(n)].iter().sum();
        let mut count = half.min(n) as f32;
        let mut detrended = [0.0f32; SPAN];
        for i in 0..n {
            if i + half < n {
                sum += self.flat[i + half];
                count += 1.0;
            }
            if i > half {
                sum -= self.flat[i - half - 1];
                count -= 1.0;
            }
            detrended[i] = (self.flat[i] - sum / count).max(0.0);
        }
        let o = &detrended[..n];
        let energy = o.iter().sum::<f32>() / n as f32;
        if energy < 1e-4 {
            self.sure *= 0.9;
            self.weigh(Some(0.0), false, false);
            #[cfg(test)]
            self.causes.push((self.time, Cause::Faint));
            return;
        }

        // ---- the tempo --------------------------------------------------------
        let lags = LAGS.min(n - 1);
        for lag in 1..=lags {
            let s: f32 = o[lag..].iter().zip(o).map(|(a, b)| a * b).sum();
            self.acf[lag] = s / (n - lag) as f32;
        }
        self.acf[lags + 1..=LAGS].fill(0.0);
        let acf = |lag: usize| self.acf.get(lag).copied().unwrap_or(0.0);
        let keep = 1.0 - (-EVERY / 2.0).exp();
        for (lag, kept) in self.raw.iter_mut().enumerate().take(LONGEST + 1).skip(FASTEST) {
            // A beat repeats at twice and four times its period as well;
            // or, in a waltz, at three times.
            let twos = 0.5 * acf(2 * lag) + 0.25 * acf(4 * lag);
            let threes = 0.6 * acf(3 * lag);
            let raw = acf(lag) + twos.max(threes);
            *kept += (raw - *kept) * keep;
        }
        // The lean: toward the tempo music is most often played at; or,
        // where the kick and the snare have settled the level the beat is
        // counted at, toward that and more narrowly.
        let lean = |lag: usize, likely: f32, spread: f32| {
            let octaves = (lag as f32 / likely).log2() / spread;
            (-0.5 * octaves * octaves).exp()
        };
        // And the pulse net's word on it: tempos far from the one it
        // takes the music at stand lower, the surer it is.
        let said = self.said;
        let against = self.words.0 * said.tempo_sure;
        let word = |lag: usize| {
            if said.tempo <= 0.0 {
                return 1.0;
            }
            let octaves = (60.0 * RATE as f32 / lag as f32 / said.tempo).log2() / WORD_SPREAD;
            1.0 - against * (1.0 - (-0.5 * octaves * octaves).exp())
        };

        self.firm = self.sure.max(self.firm * (-EVERY / FIRM_FOR).exp());
        // Whether the low end sounds as it has lately: where it has fallen
        // silent, this is a break.
        if n >= RECENT {
            let low = (n - RECENT..n)
                .map(|i| self.lows[(self.head + SPAN - n + i) % SPAN])
                .sum::<f32>()
                / RECENT as f32;
            self.usual = low.max(self.usual * (-EVERY / LOW_MEMORY).exp());
            self.sounding = low >= GATE * self.usual;
        } else {
            self.sounding = true;
        }
        // (And a break is in what the tempo is found from for as long
        // after it as the samples kept reach back.)
        self.broken = if self.sounding {
            (self.broken - EVERY).max(0.0)
        } else {
            SPAN as f32 / RATE as f32
        };
        // ---- another song -------------------------------------------------------
        // Where the last few seconds alone plainly go at one tempo, and at
        // the clock's do not go at all, this is no longer the music the
        // clock was set by: all that was heard before them is let go, and
        // the tempo is looked for in them alone.
        let mut another = false;
        if n > RECENT && self.lag > 0 {
            let recent = &o[n - RECENT..];
            for lag in 1..=FAR {
                let s: f32 = recent[lag..].iter().zip(recent).map(|(a, b)| a * b).sum();
                self.near[lag] = s / (RECENT - lag) as f32;
            }
            let near = |lag: usize| self.near.get(lag).copied().unwrap_or(0.0);
            let fresh = |lag: usize| {
                let twos = 0.5 * near(2 * lag) + 0.25 * near(4 * lag);
                let threes = 0.6 * near(3 * lag);
                lean(lag, LIKELY, SPREAD) * (near(lag) + twos.max(threes))
            };
            let all: Vec<f32> = (SHORTEST..=LONGEST).map(fresh).collect();
            let mean = all.iter().sum::<f32>() / all.len() as f32;
            // (The tempo they go at, and how far it stands out.)
            let (at, most) = all
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map_or((0, 0.0), |(i, &most)| (SHORTEST + i, most));
            let own = (self.lag.saturating_sub(2).max(FASTEST)..=(self.lag + 2).min(LONGEST))
                .map(fresh)
                .fold(0.0, f32::max);
            // (Not where the tempo they go at is a simple multiple of the
            // clock's: that is the same music counted another way, or a
            // figure played across its beat.)
            if !self.related(at) && most > PLAINLY * mean && own < ABSENT * most {
                another = true;
                self.other_for += EVERY;
                if self.other_for >= OTHER {
                    if self.by_tempo && self.time - self.told_at >= LASTS && self.another(n) {
                        self.told_song();
                        self.lead_anew();
                    }
                    self.begin_again(RECENT);
                    #[cfg(test)]
                    self.causes.push((self.time, Cause::Tempo));
                    return;
                }
            } else {
                self.other_for = (self.other_for - EVERY).max(0.0);
            }
        }

        // ---- the tempo, chosen --------------------------------------------------
        let (best, jumped, shortest) = loop {
            let (likely, spread, shortest) = if self.settled > 0.0 {
                (self.settled, SETTLED, FASTEST)
            } else {
                (LIKELY, SPREAD, SHORTEST)
            };
            for lag in FASTEST..=LONGEST {
                self.salience[lag] = lean(lag, likely, spread) * word(lag) * self.raw[lag];
            }
            let best = (shortest..=LONGEST)
                .max_by(|&a, &b| self.salience[a].total_cmp(&self.salience[b]))
                .unwrap_or(LIKELY as usize);
            // (A tempo gone over to just after beginning again was chosen
            // from little: while more is heard, whichever stands out most
            // is gone over to.)
            let edge = if self.loose > 0.0 { 1.0 } else { 1.1 };
            let jumped = self.lag < shortest || self.salience[best] > edge * self.salience[self.lag];
            // (What the drums settled, they settled of the tempo there
            // was: at another, they have yet to say.)
            let new = jumped && self.lag.abs_diff(best) * 25 > self.lag;
            // (And through a break, what they settled is kept against its
            // simple multiples, which a figure played across the beat
            // goes at.)
            if new
                && self.broken > 0.0
                && self.settled > 0.0
                && self.lag >= shortest
                && (self.lag as f32 / self.settled).log2().abs() <= NEAR
                && self.related(best)
            {
                break (best, false, shortest);
            }
            if new && self.settled > 0.0 && (best as f32 / self.settled).log2().abs() > NEAR {
                self.unsettle();
                continue;
            }
            break (best, jumped, shortest);
        };
        // (Over to twice or half of it, the bars are taken along, if the
        // beats it finds there are the ones it had: see `CARRIES`.)
        let octave = jumped && self.octave(best);
        let faster = best < self.lag;
        let mut takes = octave && self.carries && self.held && self.stepping;
        if jumped {
            // A tempo more than a few percent from the last is a new one.
            if self.lag.abs_diff(best) * 25 > self.lag {
                // (Twice or half the tempo is the same music counted
                // another way; the first tempo of all is no jump.)
                #[cfg(test)]
                if self.lag > 0 {
                    let why = if octave { Cause::Octave } else { Cause::Jump };
                    self.causes.push((self.time, why));
                }
                self.shaken[0] |= !octave;
                if !takes {
                    self.start_over();
                }
                if std::mem::take(&mut self.afresh) {
                    self.loose = LOOSE;
                }
            }
            self.lag = best;
        } else {
            // Follow a tempo that drifts: the best within a couple of samples.
            let near = self.lag.saturating_sub(2).max(shortest)..=(self.lag + 2).min(LONGEST);
            self.lag = near
                .max_by(|&a, &b| self.salience[a].total_cmp(&self.salience[b]))
                .unwrap_or(self.lag);
        }
        self.loose = (self.loose - EVERY).max(0.0);
        if n == SPAN {
            self.afresh = false;
        }
        // Between samples, where the peak's crest is.
        let lag = self.lag;
        let (a, b, c) = (
            self.salience[(lag - 1).max(shortest)],
            self.salience[lag],
            self.salience[(lag + 1).min(LONGEST)],
        );
        let curve = a - 2.0 * b + c;
        let crest = if curve < -1e-9 {
            (0.5 * (a - c) / curve).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        // And finer than that: the music repeats at two, three and four
        // beats as well, and exactly where it does says how long a beat is
        // two, three and four times as finely.
        let coarse = lag as f32 + crest;
        let acf = |lag: usize| self.acf.get(lag).copied().unwrap_or(0.0);
        let (mut sum, mut weight) = (0.0, 0.0);
        for k in 1..=4usize {
            let center = (k as f32 * coarse).round() as usize;
            let reach = k;
            let Some(j) = (center.saturating_sub(reach).max(2)..=(center + reach).min(lags.saturating_sub(1)))
                .max_by(|&a, &b| acf(a).total_cmp(&acf(b)))
            else {
                continue;
            };
            let (a, b, c) = (acf(j - 1), acf(j), acf(j + 1));
            if b <= 0.0 || b < a || b < c {
                continue;
            }
            let curve = a - 2.0 * b + c;
            let crest = if curve < -1e-12 {
                (0.5 * (a - c) / curve).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            sum += b * k as f32 * (j as f32 + crest) / k as f32;
            weight += b * k as f32;
        }
        let fine = if weight > 0.0 { sum / weight } else { coarse };
        let period = fine as f64 / RATE;
        if jumped {
            self.period = period;
        } else {
            self.period += (period - self.period) * (1.0 - (-EVERY as f64 / 1.0).exp());
        }
        // (How far the tempo stands out is told with the usual lean,
        // whatever the drums have settled: the same of the same music.)
        let stands = |l: usize| lean(l, LIKELY, SPREAD) * self.raw[l];
        let stood = stands(lag);
        let mean_salience = (SHORTEST..=LONGEST).map(stands).sum::<f32>() / (LONGEST - SHORTEST + 1) as f32;

        // ---- the beats ---------------------------------------------------------
        // A comb of the period laid back over the last few seconds from each
        // offset in turn: where it catches the most is where the beats fell.
        let p = self.period * RATE;
        let smooth = |x: f64| {
            let i = x.floor();
            let f = (x - i) as f32;
            let at = |j: i64| {
                let j = j.clamp(0, n as i64 - 1) as usize;
                let (l, r) = (j.saturating_sub(1), (j + 1).min(n - 1));
                0.25 * o[l] + 0.5 * o[j] + 0.25 * o[r]
            };
            at(i as i64) * (1.0 - f) + at(i as i64 + 1) * f
        };
        let teeth = ((BACK.min(n) as f64 / p).floor() as usize).max(1);
        let offsets = (p.ceil() as usize).min(self.comb.len());
        let newest = (n - 1) as f64;
        for (phi, catch) in self.comb.iter_mut().enumerate().take(offsets) {
            let mut s = 0.0;
            let mut w = 1.0;
            for k in 0..teeth {
                s += w * smooth(newest - phi as f64 - k as f64 * p);
                w *= 0.85;
            }
            *catch = s;
        }
        // The pulse net's word on where the beats fell: the same comb laid
        // over how near a beat the net had the music at each moment (as
        // the new sound shows it, `LATE` after it sounded). Where the
        // comb's teeth fall on the net's beats more than they would
        // anywhere, the catch counts for more, and where less, for less.
        // (Laid over what the net said as the music went, it needs no
        // tempo of the net's: a net that counts every other beat still
        // tells the beat from the off-beat.)
        if self.words.1 > 0.0 {
            for i in 0..n {
                self.flat[i] = self.on_beat[(self.head + SPAN - n + i) % SPAN];
            }
            let near = &self.flat[..n];
            let at = |x: f64| {
                let i = x.floor();
                let f = (x - i) as f32;
                let of = |j: i64| near[j.clamp(0, n as i64 - 1) as usize];
                of(i as i64) * (1.0 - f) + of(i as i64 + 1) * f
            };
            // (One for each place the comb is laid from.)
            let mut agreed = [0.0f32; OFFSETS];
            let late = (LATE as f64) * RATE;
            for (phi, agreed) in agreed.iter_mut().enumerate().take(offsets) {
                let (mut s, mut all, mut w) = (0.0, 0.0, 1.0);
                for k in 0..teeth {
                    s += w * at(newest - late - phi as f64 - k as f64 * p);
                    all += w;
                    w *= 0.85;
                }
                *agreed = s / all;
            }
            let usual = agreed[..offsets].iter().sum::<f32>() / offsets as f32;
            for (catch, agreed) in self.comb.iter_mut().zip(agreed).take(offsets) {
                *catch *= (1.0 + self.words.1 * (agreed - usual)).max(0.0);
            }
        }
        let (mut phi, mut caught) = self.comb[..offsets]
            .iter()
            .copied()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((0, 0.0));
        if takes {
            // The count goes on from the beat it is in, as far into it as
            // the new tempo has the music there; and its bars from where
            // the last one began.
            let beat = self.clock.floor();
            let place = (beat as i64 - self.first as i64).rem_euclid(self.meter.max(1) as i64) as f64;
            let into = (place + self.clock.fract()) * if faster { 2.0 } else { 0.5 };
            let off = (phi as f64 / p - into + 0.5).rem_euclid(1.0) - 0.5;
            // (Unless the comb has the beats elsewhere, as where every
            // other beat is counted and the old bars began between them.)
            takes = off.abs() <= 0.2;
            if takes {
                self.clock = beat + into.fract();
                self.carry_bars((self.clock - into).round() as i64);
            } else {
                self.start_over();
            }
        }
        let comb = &self.comb[..offsets];
        // A clock that has hold of the music keeps to the beats it has:
        // where the comb catches the most within a fifth of a beat of
        // them. Music plays off the beat as well as on it, and now and
        // then harder; the beats are elsewhere only when the comb has
        // caught a good deal more there for some seconds.
        let here = self.clock.fract() * p;
        let apart = |i: usize| {
            let d = (i as f64 - here).rem_euclid(offsets as f64);
            d.min(offsets as f64 - d)
        };
        // (What it catches about the clock's beats, for how firmly the
        // count is held.)
        let about = (0..offsets)
            .filter(|&i| apart(i) <= 0.2 * p)
            .map(|i| comb[i])
            .fold(0.0, f32::max);
        let elsewhere = caught > 1.3 * about;
        if self.sure >= 0.3 && !jumped && apart(phi) > 0.2 * p {
            let near = (0..offsets)
                .filter(|&i| apart(i) <= 0.2 * p)
                .max_by(|&a, &b| comb[a].total_cmp(&comb[b]))
                .unwrap_or(phi);
            if caught > 1.3 * comb[near] {
                self.elsewhere += EVERY;
            } else {
                self.elsewhere = (self.elsewhere - EVERY).max(0.0);
            }
            if self.elsewhere < 2.0 {
                (phi, caught) = (near, comb[near]);
            } else {
                self.elsewhere = 0.0;
                self.shaken[1] = true;
                #[cfg(test)]
                self.causes.push((self.time, Cause::Moved));
            }
        } else {
            self.elsewhere = (self.elsewhere - EVERY).max(0.0);
        }
        let mean_catch = comb.iter().sum::<f32>() / offsets as f32;
        let at = |i: i64| comb[i.rem_euclid(offsets as i64) as usize];
        let (a, c) = (at(phi as i64 - 1), at(phi as i64 + 1));
        let curve = a - 2.0 * caught + c;
        let crest = if curve < -1e-9 {
            (0.5 * (a - c) / curve).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        // How far into the beat the music is, by the comb; and how far the
        // clock is off that.
        let measured = ((phi as f64 + crest as f64) / p).rem_euclid(1.0);
        let off = (measured - self.clock.fract() + 0.5).rem_euclid(1.0) - 0.5;

        // ---- the level -----------------------------------------------------------
        // Music repeats at half and at twice its beat as well, and how well
        // it repeats cannot say which of them is the beat. Where the kick
        // and the snare plainly take turns, the beat is the level they take
        // them at: read off the beats just found and the places halfway
        // between them, as far back as is kept.
        let ring = |i: f64| (self.head + SPAN - n + (i.round().max(0.0) as usize).min(n - 1)) % SPAN;
        let mut places = Vec::with_capacity(2 * (n as f64 / p) as usize + 2);
        let mut at = newest - (phi as f64 + crest as f64);
        while at >= 0.0 {
            places.extend([at, at - 0.5 * p]);
            at -= p;
        }
        places.reverse();
        let rows = [0, 1].map(|v| {
            places
                .iter()
                .map(|&x| {
                    (-5i64..=5)
                        .map(|d| REACH[d.unsigned_abs() as usize] * self.struck[v][ring(x - TOLD_BEFORE[v] + d as f64)])
                        .fold(0.0, f32::max)
                })
                .collect::<Vec<f32>>()
        });
        let enough = rows
            .iter()
            .all(|row| row.iter().filter(|&&v| v > 0.0).count() >= ENOUGH);
        let keep = 1.0 - (-EVERY / TURN_TIME).exp();
        for (l, m) in [1, 2, 4].into_iter().enumerate() {
            let now = if enough { take_turns(&rows[0], &rows[1], m) } else { 0.0 };
            self.taking[l] += (now - self.taking[l]) * keep;
        }
        const LEVELS: [f32; 3] = [0.5, 1.0, 2.0];
        let fits = |l: usize| (FASTEST as f32..=LONGEST as f32).contains(&(p as f32 * LEVELS[l]));
        let most = (0..3)
            .filter(|&l| fits(l))
            .max_by(|&a, &b| self.taking[a].total_cmp(&self.taking[b]))
            .filter(|&l| self.taking[l] >= TURNS);
        match most {
            // The level the clock counts at: kept to, as the tempo drifts.
            Some(1) => {
                self.settled = p as f32;
                self.against = (self.against - EVERY).max(0.0);
            }
            // Another: gone over to at once where none is settled yet, and
            // where one is, once they have said so for a good while. (What
            // was taken turns at is of the old level's places.)
            Some(l) if self.taking[l] > self.taking[1] + OVER => {
                self.against += EVERY;
                if self.settled == 0.0 || self.against >= AGAINST {
                    self.settled = p as f32 * LEVELS[l];
                    self.taking = [0.0; 3];
                    self.against = 0.0;
                }
            }
            _ => self.against = (self.against - EVERY).max(0.0),
        }

        // ---- how sure ------------------------------------------------------------
        // A tempo that stands out from the others, a comb that catches far
        // more at one offset than at the rest, and beats found where the
        // clock expected them, look after look. (An arpeggio's lilt can make
        // a tempo stand out and a comb catch well; but not where the clock
        // goes on expecting it.)
        let standout =
            |peak: f32, mean: f32, from: f32, to: f32| ((peak / mean.max(1e-9) - from) / (to - from)).clamp(0.0, 1.0);
        self.wander += (off.abs() as f32 - self.wander) * (1.0 - (-EVERY / 1.0).exp());
        let steady = 1.0 - ((self.wander - 0.03) / 0.09).clamp(0.0, 1.0);
        let (stands, catches) = (
            standout(stood, mean_salience, 1.3, 2.8),
            standout(caught, mean_catch, 1.2, 2.2),
        );
        #[cfg(test)]
        {
            self.looked = [stands, catches, steady];
        }
        let sure = (stands * catches).sqrt() * steady;
        self.sure += (sure - self.sure) * (1.0 - (-EVERY / 0.8).exp());
        // A clock that has no hold yet is moved most of the way at once; one
        // that has, a little at a time, so one odd beat does not throw it.
        let gain = if self.sure < 0.3 || jumped { 0.7 } else { 0.25 };
        self.nudge = off * gain;
        // It has hold from when it is sure enough of the beat.
        if self.sure >= self.lead.1 {
            self.held = true;
        }
        let comb = (stands * standout(about, mean_catch, 1.2, 2.2)).sqrt() * steady;
        self.weigh(Some(comb), elsewhere, another);
    }

    /// Weigh the count shown by what a look says of it (see `Belief`): the
    /// comb's word on the grid's own beats, 0..1 (none where too little has
    /// been heard to say); and whether it catches more elsewhere, and the
    /// last few seconds go at another tempo.
    fn weigh(&mut self, comb: Option<f32>, elsewhere: bool, another: bool) {
        let led = !self.held && self.lead.0 <= 1.0;
        let (nets, own) = ((self.led, self.led_period), (self.clock, self.period));
        let at_one = || ahead(nets, own).is_some_and(|(off, _)| off.abs() <= 0.2);
        let handed = std::mem::replace(&mut self.weighed_led, led) && !led && !at_one();
        let [jump, moved, begun] = std::mem::take(&mut self.shaken);
        // (Its word on the beat is `LATE` behind the music, as the clock
        // is.)
        let said = self.said;
        let beat = said.beat as f64 + (self.said_for - LATE) as f64 / said.period();
        let (word, other, off) = if led {
            (Some(said.beat_sure), comb, ahead(own, nets))
        } else {
            (comb, Some(said.beat_sure), ahead((beat, said.period()), own))
        };
        let word = word.map(|word| ((word * 5.0) as usize).min(4));
        let other = other.map(|word| match off {
            Some((off, _)) => {
                let there = word * (std::f64::consts::TAU * off).cos() as f32;
                FOR.iter().filter(|&&at| there >= at).count()
            }
            None => 5 + (word >= 0.5) as usize,
        });
        let (belief, whose, was) = (&self.belief, !led as usize, self.holding);
        // (What befell the grid's own beats says nothing of the net's; and
        // what befell the count, nothing where none was held.)
        let held = was > 0.0;
        let against = if led {
            [false, false, false, false, begun && held, false]
        } else {
            [
                elsewhere,
                another,
                jump && held,
                moved && held,
                begun && held,
                handed && held,
            ]
        };
        let says = word.map_or(0.0, |k| belief.own[whose][k])
            + other.map_or(0.0, |k| belief.other[whose][k])
            + belief
                .against
                .iter()
                .zip(against)
                .filter(|(_, is)| *is)
                .map(|(w, _)| w)
                .sum::<f32>();
        let before = was + belief.found * (1.0 - was) - belief.lost * was;
        let odds = before / (1.0 - before) * says.exp();
        self.holding = odds / (1.0 + odds);
        #[cfg(test)]
        self.weighed.push(Weighed {
            time: self.time,
            led,
            word,
            other,
            against,
            none: !held,
            hold: self.holding,
        });
    }

    /// A song told with no silence before it (by the mind, or by its tempo
    /// and its sound): where the net is to lead there too (`lead_song`),
    /// the grid lets go of the song before and must be sure of the new
    /// one before it has hold again.
    fn lead_anew(&mut self) {
        if self.lead_song && self.lead.2 {
            self.sure = 0.0;
            self.let_go();
        }
    }

    /// The grid no longer has hold: the net leads again, from the grid's
    /// count and bars as they stand.
    fn let_go(&mut self) {
        if self.held {
            self.held = false;
            self.led_first = self.first;
        }
        self.led_bars = Steady::default();
    }

    /// A beat of the count the net leads has just begun: where the net
    /// has it in its bar sets the bars, once the net is `BAR_SURE` of that
    /// and has said so of two beats running; and another place takes over
    /// only where it has said that of two beats running more.
    fn bar_led(&mut self, said: Said) {
        let n = self.led.floor() as i64;
        let meter = self.meter.max(1) as i64;
        let place = self.place(said, self.led_period, meter);
        self.led_bars.hear(n, place, meter, self.bar_move);
        if self.led_bars.set {
            self.led_first = self.led_bars.first;
        }
    }

    /// Where in a bar of `meter` beats the net has the beat that a count
    /// running at `period` seconds a beat has just begun: none where it is
    /// less than `bar_sure` of it.
    fn place(&self, said: Said, period: f64, meter: i64) -> Option<i64> {
        if said.bar_sure < self.bar_sure || period <= 0.0 {
            return None;
        }
        // (Its word is of a look's end, and the count is kept `LATE`
        // behind the music.)
        let bar = said.bar_place as f64 + (self.said_for - LATE) as f64 / (period * meter as f64);
        Some(((bar * meter as f64).round() as i64).rem_euclid(meter))
    }
}

/// How far one count is ahead of another, within half a beat either way
/// of the faster of the two, each told by where it is and the seconds a
/// beat of it takes; and whether they go at one tempo. (None where one
/// goes neither at the other's tempo nor at twice or half of it, or does
/// not go at all.)
fn ahead(one: (f64, f64), other: (f64, f64)) -> Option<(f64, bool)> {
    if one.1 <= 0.0 || other.1 <= 0.0 || !one.1.is_finite() || !other.1.is_finite() {
        return None;
    }
    let slower = (one.1 / other.1).log2();
    let at = |octaves: f64| (slower - octaves).abs() < NEAR as f64;
    let by = if at(0.0) {
        one.0 - other.0
    } else if at(1.0) {
        2.0 * one.0 - other.0
    } else if at(-1.0) {
        one.0 - 2.0 * other.0
    } else {
        return None;
    };
    Some(((by + 0.5).rem_euclid(1.0) - 0.5, at(0.0)))
}

impl Default for Grid {
    fn default() -> Self {
        Self::new()
    }
}

/// The net's word on the bar, beat by beat, as one count has it: its
/// place for the last beat counted (the beat, the place); the first beat
/// of a bar it set, and whether it has set one; and another first beat
/// it has said since, for how many beats running.
#[derive(Clone, Copy, Default)]
struct Steady {
    said: Option<(i64, usize)>,
    first: usize,
    set: bool,
    rival: (usize, u32),
}

impl Steady {
    /// Beat `n` of the count has just begun, and the net has it at
    /// `place` in a bar of `meter` beats (none where it is not sure of
    /// that). The bars are set once it has said so of two beats running,
    /// and another first beat takes over only where that has been said
    /// of two beats running `moves` times more.
    fn hear(&mut self, n: i64, place: Option<i64>, meter: i64, moves: u32) {
        let Some(place) = place else {
            self.said = None;
            return;
        };
        let agreed = self
            .said
            .is_some_and(|(m, p)| m + 1 == n && (p as i64 + 1).rem_euclid(meter) == place);
        self.said = Some((n, place as usize));
        if !agreed {
            return;
        }
        let first = (n - place).rem_euclid(meter) as usize;
        if !self.set {
            (self.first, self.set, self.rival) = (first, true, (first, 0));
        } else if first != self.first % meter as usize {
            self.rival = if self.rival.0 == first {
                (first, self.rival.1 + 1)
            } else {
                (first, 1)
            };
            if self.rival.1 >= moves {
                (self.first, self.rival) = (first, (first, 0));
            }
        } else {
            self.rival.1 = 0;
        }
    }
}

/// The count as it stood where another song was told (`Grid::stands`). The
/// mind now and then takes a turn in a song for another song: then the
/// count found afresh comes to the same beats at the same tempo, but would
/// have the bars to find again, from a few seconds of music. So the count
/// before runs on beside it for a while (`Grid::run_on`), and where the two
/// come to the same, it was the same song after all, and its bars stay.
#[derive(Clone, Copy)]
pub struct Stood {
    /// When that was, by the grid's own time.
    at: f64,
    /// The count there, the seconds a beat took by it, which beat began its
    /// bars, and the beats to one.
    count: f64,
    period: f64,
    first: usize,
    meter: usize,
    /// What the grid had made of its beats, if the count was its own: what
    /// fell on each (as `heavy`, `turns` and `advised` have it), how many
    /// there were, and whether one had a claim to the first place.
    tallies: [[f32; ROUND]; 3],
    tallied: u32,
    claimed: bool,
}

impl super::analysis::Analysis {
    /// The grid's word on a frame of the picture, `dt` seconds long, once
    /// it has been shown (`Analysis::follow`), with what is `known` of a
    /// file heard through before.
    pub(super) fn follow_grid(&mut self, _known: &Option<super::survey::Known>, _dt: f32) {}
}

/// Why the grid began again, or its hold fell at once (kept in
/// `Grid::causes` with when, for the tests that ask why a reader let go).
/// Where none of these comes shortly before a fall, the beat merely grew
/// less plain.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The first sound after a silence of `LET_GO` or more.
    Silence,
    /// Another song, on the mind's word (`another_song`).
    Mind,
    /// The newest few seconds went at another tempo (whether or not a
    /// song was told of: see `song_log`).
    Tempo,
    /// A jump to a tempo more than a few percent away, and not twice or
    /// half the last.
    Jump,
    /// A jump to twice or half the last tempo.
    Octave,
    /// The beats were found elsewhere for long enough that the clock went
    /// there.
    Moved,
    /// A look found no new sound to speak of.
    Faint,
}

/// What a look said of the count shown: what the belief that it is in step
/// is fitted on (`teach/hold.py`).
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub struct Weighed {
    pub time: f64,
    /// Whose count it is: the one the net leads, or the grid's own.
    pub led: bool,
    /// Which of `Belief`'s numbers each word counts for (none where there
    /// is no word), and which of those against it.
    pub word: Option<usize>,
    pub other: Option<usize>,
    pub against: [bool; 6],
    /// Whether it was not held at all before (the music begins, or comes
    /// back, or another song was told of); and how firmly it is held now.
    pub none: bool,
    pub hold: f32,
}

/// What a test may read of how the grid stands within.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Inside {
    /// Whether the grid has hold (its own count is shown); whether the net
    /// has set the bars of the count it leads; whether the grid has claimed
    /// bars of its own; and whether the count shown has begun at all.
    pub held: bool,
    pub led_set: bool,
    pub claimed: bool,
    pub counting: bool,
    /// The seconds a beat takes by the net's count (0 before it has said).
    pub led_period: f64,
    /// What the last look made of the beat, each 0..1: how far the tempo
    /// stood out, how much more the comb caught at the beats than
    /// elsewhere, and how steadily the beats fell where the clock had them.
    /// The lock it aims at is `sqrt(stands * catches) * steady`.
    pub looked: [f32; 3],
    /// Whether the count is in step (`Grid::in_step`), and whether its bars
    /// are known (`Grid::bars_known`).
    pub in_step: bool,
    pub bars_known: bool,
    /// How many times the bars shown have moved (`Grid::bars_moved`).
    pub moves: u32,
    /// The beat period the drums have settled the level at, in seconds (0
    /// for none).
    pub settled: f64,
}

#[cfg(test)]
impl Grid {
    /// Whether the count shown is the pulse net's (it leads until the grid
    /// has hold of the music).
    pub fn led(&self) -> bool {
        !self.held && self.lead.0 <= 1.0
    }

    pub fn inside(&self) -> Inside {
        Inside {
            held: self.held,
            led_set: self.led_bars.set,
            claimed: self.claimed,
            counting: !self.led() || self.led_period > 0.0,
            led_period: self.led_period,
            looked: self.looked,
            in_step: self.stepping,
            bars_known: self.bars_known(),
            moves: self.moves,
            settled: self.settled as f64 / RATE,
        }
    }
}

#[cfg(test)]
mod counts {
    use super::*;

    /// How far one count is ahead of another, at the faster's beats.
    #[test]
    fn are_held_against_each_other_at_the_faster_ones_tempo() {
        let near = |a: Option<(f64, bool)>, off: f64, same: bool| {
            a.is_some_and(|(is, at_one)| (is - off).abs() < 1e-9 && at_one == same)
        };
        // At one tempo: by the beat, whichever beat it is.
        assert!(near(ahead((7.1, 0.5), (3.0, 0.5)), 0.1, true));
        assert!(near(ahead((2.9, 0.5), (3.0, 0.5)), -0.1, true));
        // One at half the other's tempo: its beats are every other one.
        assert!(near(ahead((4.0, 1.0), (8.1, 0.5)), -0.1, false));
        assert!(near(ahead((4.5, 1.0), (9.0, 0.5)), 0.0, false));
        assert!(near(ahead((9.1, 0.5), (4.5, 1.0)), 0.1, false));
        // Tempos that are neither, and a count that does not go.
        assert_eq!(ahead((1.0, 0.5), (1.0, 0.75)), None);
        assert_eq!(ahead((1.0, 0.5), (1.0, 0.0)), None);
    }
}

/// Music made up for the grid alone, in the tests below.
#[cfg(test)]
mod made_up {
    use super::*;

    pub const SECOND: usize = 200;

    /// How much new sound there is at a hop, where `starts` says how hard
    /// something is struck at each: it sounds for four.
    pub fn struck(hop: usize, starts: impl Fn(usize) -> f32) -> f32 {
        [1.0, 0.8, 0.5, 0.2]
            .iter()
            .enumerate()
            .filter(|&(ago, _)| hop >= ago)
            .map(|(ago, left)| left * starts(hop - ago))
            .fold(0.0, f32::max)
    }

    /// A hop of it, with the pulse net's word: the tempo and how sure of
    /// it, and the hop it has its beats from and how sure of those.
    pub fn play(grid: &mut Grid, hop: usize, starts: impl Fn(usize) -> f32, tempo: (f32, f32), beats: (usize, f32)) {
        let beat = SECOND as f32 * 60.0 / tempo.0;
        let said = Said {
            tempo: tempo.0,
            tempo_sure: tempo.1,
            beat: ((hop - beats.0) as f32 / beat).fract(),
            beat_sure: beats.1,
            ..Said::default()
        };
        grid.advise_beat(said, 0.0);
        let new = [struck(hop, starts); 5];
        grid.update(&new, &[0.5; 5], &[0.0; 12], [0.0; 2], true, 1.0 / SECOND as f32);
    }
}

#[cfg(test)]
mod levels {
    use super::made_up::{SECOND, play};
    use super::*;

    /// What the grid made of a beat a second for half a minute, hardest on
    /// every fourth, and then two a second, all alike: when it went over to
    /// twice the tempo (seconds after the music did), how many times its
    /// bars have moved since the music had gone on for 20 s, and how far
    /// into a bar it has the music at the end, where one that begins where
    /// the old ones did begins.
    fn doubled(carries: bool) -> (f64, u32, f32) {
        let mut grid = Grid::new();
        grid.carries = carries;
        let starts = |hop: usize| match hop {
            _ if hop < 30 * SECOND && hop.is_multiple_of(4 * SECOND) => 1.0,
            _ if hop.is_multiple_of(SECOND) => 0.5,
            _ if hop >= 30 * SECOND && hop.is_multiple_of(SECOND / 2) => 0.5,
            _ => 0.0,
        };
        let mut moved = 0;
        for hop in 0..64 * SECOND + 1 {
            let tempo = if hop >= 30 * SECOND { 120.0 } else { 60.0 };
            play(&mut grid, hop, starts, (tempo, 0.2), (0, 0.9));
            if hop == 20 * SECOND {
                moved = grid.bars_moved();
            }
        }
        let octave = |c: &&(f64, Cause)| c.1 == Cause::Octave && c.0 > 30.0;
        let went = grid.causes.iter().find(octave);
        (
            went.map_or(f64::INFINITY, |c| c.0 - 30.0),
            grid.bars_moved() - moved,
            grid.bar,
        )
    }

    #[test]
    fn the_bars_are_carried_to_twice_the_tempo() {
        let (went, moved, at) = doubled(true);
        assert!(went < 8.0, "after {went} s");
        assert_eq!(moved, 0, "the bars moved");
        assert!(at.min(1.0 - at) < 0.06, "a bar begins elsewhere: {at}");
        // Where they are not, nothing says which beat begins one.
        let (_, moved, _) = doubled(false);
        assert!(moved > 0, "the bars stood though they were not carried");
    }
}

#[cfg(test)]
mod holds {
    use super::made_up::{SECOND, play};
    use super::*;

    /// Where the Duel takes the beat for lost today (duel.rs).
    const DUELS: f32 = 0.6;

    /// Beats at 120 a minute for 20 s, a harder one every fourth; then, for
    /// 20 s more, what `then` strikes at each hop, with the beats `late`
    /// hops later than the old ones were. The pulse net has them where they
    /// are all the while. The least the lock and the hold were in those
    /// last 20 s, and how long the count was out of step, in seconds.
    fn after_a_plain_beat(then: impl Fn(usize) -> f32, late: usize) -> (Grid, f32, f32, f32) {
        let mut grid = Grid::new();
        let starts = |hop: usize| match hop {
            _ if hop >= 20 * SECOND => then(hop),
            _ if hop.is_multiple_of(2 * SECOND) => 1.0,
            _ if hop.is_multiple_of(SECOND / 2) => 0.6,
            _ => 0.0,
        };
        let (mut lock, mut hold, mut out) = (1.0f32, 1.0f32, 0);
        for hop in 0..40 * SECOND {
            let from = if hop < 20 * SECOND { 0 } else { late };
            play(&mut grid, hop, starts, (120.0, 0.8), (from, 0.9));
            if hop == 20 * SECOND {
                assert!(grid.in_step() && grid.lock > 0.9, "{} {}", grid.hold, grid.lock);
            } else if hop > 20 * SECOND {
                (lock, hold) = (lock.min(grid.lock), hold.min(grid.hold));
                out += !grid.in_step() as usize;
            }
        }
        (grid, lock, hold, out as f32 / SECOND as f32)
    }

    /// Anything from 0 to 1, for a hop.
    fn noise(hop: usize) -> f32 {
        let x = (hop as u32).wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        let x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277_803_737);
        ((x >> 22) ^ x) as f32 / u32::MAX as f32
    }

    #[test]
    fn a_count_whose_beat_is_no_longer_plain() {
        // The beats go on, under a wash of sound nearly as loud.
        let washed = |hop: usize| match hop {
            _ if hop.is_multiple_of(SECOND / 2) => 0.6,
            _ if hop.is_multiple_of(2) => 0.5 * noise(hop),
            _ => 0.0,
        };
        let (mut grid, lock, hold, out) = after_a_plain_beat(washed, 0);
        assert!(lock < DUELS, "the beat was plain all along: {lock}");
        assert!(out == 0.0 && hold > IN_STEP, "let go of for {out} s, held at {hold}");
        // Some of the music missed: half as likely to be in step.
        let held = grid.holding;
        grid.missed_some();
        assert!((grid.holding - 0.5 * held).abs() < 1e-6);
        // A silence, and nothing is held.
        for _ in 0..2 * SECOND {
            grid.update(&[0.0; 5], &[0.0; 5], &[0.0; 12], [0.0; 2], false, 1.0 / SECOND as f32);
        }
        assert!(grid.hold == 0.0 && !grid.in_step(), "{}", grid.hold);
    }

    #[test]
    fn no_count_that_the_beats_have_moved_from() {
        // The same beats, but a quarter of one later.
        let late = SECOND / 8;
        let later = |hop: usize| if hop % (SECOND / 2) == late { 0.6 } else { 0.0 };
        let (grid, _, hold, out) = after_a_plain_beat(later, late);
        assert!(hold < OUT_OF_STEP && out > 0.0, "held at {hold}");
        // And held again, once it has moved to them.
        assert!(grid.in_step() && out < 8.0, "not found again in {out} s: {}", grid.hold);
    }
}

#[cfg(test)]
mod same_song {
    use super::made_up::{SECOND, struck};
    use super::*;

    const TOLD: usize = 20 * SECOND;

    /// How the music goes on from where a song was told: how many hops a
    /// beat takes, and how many later they fall than the old ones would;
    /// whether the grid comes to have hold of it; and whether it goes to
    /// another tempo and back, as it may when it looks for the beat anew,
    /// and forgets the bars there.
    #[derive(Clone, Copy)]
    struct On {
        beat: usize,
        late: usize,
        holds: bool,
        forgets: bool,
    }

    /// How many beats of the music there have been at a hop.
    fn beats(on: On, hop: usize) -> f64 {
        let old = (SECOND / 2) as f64;
        if hop < TOLD {
            hop as f64 / old
        } else {
            TOLD as f64 / old + (hop as f64 - (TOLD + on.late) as f64) / on.beat as f64
        }
    }

    /// A hop of it: up to the tell, the first of every four beats is struck
    /// hardest, and from there all alike. The net is sure of the bars, and
    /// from the tell on has them begin a beat later than they did.
    fn play(grid: &mut Grid, on: On, hop: usize) {
        let starts = |hop: usize| {
            let at = beats(on, hop);
            if at.fract() != 0.0 {
                0.0
            } else if hop < TOLD && at % 4.0 == 0.0 {
                1.0
            } else {
                0.6
            }
        };
        let (at, off) = (beats(on, hop), if hop < TOLD { 0.0 } else { 3.0 });
        let said = Said {
            tempo: if hop < TOLD {
                120.0
            } else {
                (60 * SECOND) as f32 / on.beat as f32
            },
            tempo_sure: 0.8,
            beat: at.fract() as f32,
            beat_sure: 0.9,
            bar: 0.0,
            bar_place: ((at + off) / 4.0).fract() as f32,
            bar_sure: 0.9,
        };
        grid.advise_beat(said, 0.0);
        let new = [struck(hop, starts); 5];
        grid.update(&new, &[0.5; 5], &[0.0; 12], [0.0; 2], true, 1.0 / SECOND as f32);
    }

    /// Of the beats from where the count is held firmly again to eight
    /// seconds after the tell, how many are shown at the place in the bar
    /// that the old count has for them, how many at the net's, and how many
    /// there are.
    fn places(on: On, runs_on: bool) -> [usize; 3] {
        let mut grid = Grid::new();
        for hop in 0..TOLD {
            play(&mut grid, on, hop);
        }
        assert!(grid.held && grid.claimed && grid.bars_known());
        let stood = grid.stands();
        grid.another_song(0.0);
        grid.run_on(stood.filter(|_| runs_on));
        if !on.holds {
            grid.lead.1 = 2.0;
        }
        let (mut out, mut holds) = ([0; 3], false);
        for hop in TOLD..TOLD + 8 * SECOND {
            // (Once as it first looks for the beat, and once when it has
            // found it.)
            if on.forgets && (hop == TOLD + SECOND || hop == TOLD + 4 * SECOND) {
                grid.start_over();
            }
            play(&mut grid, on, hop);
            let at = beats(on, hop);
            holds |= grid.holding >= IN_STEP;
            if holds && at.fract() == 0.5 {
                let (place, old) = (grid.beat_of_bar as usize, at as usize % 4);
                out[0] += (place == old) as usize;
                out[1] += (place == (old + 3) % 4) as usize;
                out[2] += 1;
            }
        }
        assert_eq!(grid.held, on.holds);
        out
    }

    #[test]
    fn its_bars_stay() {
        // While the net leads, and where the grid has hold again but had
        // forgotten what it knew of the bars.
        for (holds, forgets) in [(false, false), (true, true)] {
            let on = On {
                beat: SECOND / 2,
                late: 0,
                holds,
                forgets,
            };
            let [old, _, all] = places(on, true);
            assert!(old == all && all >= 8, "{old} of {all}, the grid has hold: {holds}");
            // (Without the count before, they are where the net has them.)
            let [old, nets, all] = places(on, false);
            assert!(
                old <= 2 && nets >= 8,
                "{old} and {nets} of {all}, the grid has hold: {holds}"
            );
        }
    }

    #[test]
    fn another_songs_bars_are_its_own() {
        // A little faster; or at the same tempo, but a tenth of a beat late.
        for (beat, late) in [(96, 0), (100, 12)] {
            let on = On {
                beat,
                late,
                holds: false,
                forgets: false,
            };
            for runs_on in [true, false] {
                let [_, nets, all] = places(on, runs_on);
                assert!(
                    nets == all && all > 8,
                    "{nets} of {all}, {beat} hops a beat, {late} late"
                );
            }
        }
    }

    #[test]
    fn the_count_before_runs_on_for_a_while() {
        let on = On {
            beat: 96,
            late: 0,
            holds: true,
            forgets: false,
        };
        let mut grid = Grid::new();
        assert!(grid.stands().is_none(), "there are no bars yet");
        for hop in 0..TOLD {
            play(&mut grid, on, hop);
        }
        let stood = grid.stands();
        let silence = |grid: &mut Grid, hops: usize| {
            for _ in 0..hops {
                grid.update(&[0.0; 5], &[0.0; 5], &[0.0; 12], [0.0; 2], false, 1.0 / SECOND as f32);
            }
        };
        // To the first second of silence, or for eight seconds; or to the
        // next song told.
        grid.another_song(0.0);
        grid.run_on(stood);
        silence(&mut grid, SECOND - 2);
        assert!(grid.runs_on());
        silence(&mut grid, 4);
        assert!(!grid.runs_on());
        grid.run_on(stood);
        grid.told_song();
        assert!(!grid.runs_on());
        let mut grid = Grid::new();
        for hop in 0..TOLD {
            play(&mut grid, on, hop);
        }
        let stood = grid.stands();
        grid.another_song(0.0);
        grid.run_on(stood);
        for hop in TOLD..TOLD + 8 * SECOND - 2 {
            play(&mut grid, on, hop);
        }
        assert!(grid.runs_on());
        for hop in TOLD + 8 * SECOND - 2..TOLD + 8 * SECOND + 4 {
            play(&mut grid, on, hop);
        }
        assert!(!grid.runs_on());
    }
}

#[cfg(test)]
mod afresh {
    use super::*;

    /// What the grid is played, in turn.
    enum Step {
        Sound(f64),
        Silence(f64),
        Another,
        Same,
    }

    /// The moments (seconds in) at which the grid says to begin again.
    fn begun(steps: &[Step]) -> Vec<f64> {
        const DT: f64 = 0.005;
        let mut grid = Grid::new();
        let (mut t, mut at) = (0.0, Vec::new());
        for step in steps {
            let (sound, seconds) = match *step {
                Step::Sound(s) => (true, s),
                Step::Silence(s) => (false, s),
                Step::Another => {
                    grid.expect_another();
                    continue;
                }
                Step::Same => {
                    grid.expect_same();
                    continue;
                }
            };
            let mut hop = Told::of(&[0.0; Told::NUMBERS]);
            (hop.kick, hop.snare, hop.hat, hop.note, hop.chord) = (None, None, None, None, None);
            hop.live = sound;
            hop.level = [if sound { 0.1 } else { 0.0 }; 5];
            for _ in 0..(seconds / DT).round() as usize {
                grid.tell(&hop, DT as f32);
                t += DT;
                if grid.hear_anew() {
                    at.push(t);
                }
            }
        }
        at
    }

    #[test]
    fn while_it_is_still_silent() {
        use Step::*;
        let near = |at: &[f64], t: f64| at.len() == 1 && (at[0] - t).abs() < 0.011;
        // Once a silence has lasted `LET_GO`, and not again when the music
        // is back.
        let at = begun(&[Sound(3.0), Silence(3.0), Sound(2.0)]);
        assert!(near(&at, 3.0 + LET_GO as f64), "{at:?}");
        // As the music begins, after the silence the app starts in.
        let at = begun(&[Silence(2.0), Sound(2.0)]);
        assert!(near(&at, LET_GO as f64), "{at:?}");
        // A song awaited with no silence before it: when it sounds.
        let at = begun(&[Sound(3.0), Another, Sound(2.0)]);
        assert!(near(&at, 3.005), "{at:?}");
        // The same song going on, said before the silence was long: never.
        assert_eq!(
            begun(&[Sound(3.0), Silence(0.5), Same, Silence(2.0), Sound(1.0)]),
            Vec::<f64>::new()
        );
        // A pause told only when the music is back: in the silence, as for
        // any other.
        let at = begun(&[Sound(3.0), Silence(2.0), Same, Sound(1.0)]);
        assert!(near(&at, 3.0 + LET_GO as f64), "{at:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the net says as the music plays, and what it says of the same
    /// music on hearing it again, stand in the same places: a grid told the
    /// second holds what one told it at the time would.
    #[test]
    fn what_the_net_says_on_hearing_again_takes_its_words_places() {
        const HOP: f64 = 0.005;
        const APART: f64 = 0.05;
        // (Two words on the same music: of the song before, at 100 beats a
        // minute, and of the one that began two thirds of a second ago, at
        // 141 and off the other's beat.)
        let word = |t: f64, bpm: f64, off: f64, sure: f32| Said {
            tempo: bpm as f32,
            tempo_sure: 0.5,
            beat: (t * bpm / 60.0 + off).rem_euclid(1.0) as f32,
            beat_sure: sure,
            ..Said::default()
        };
        let began = 11.35;
        let play = |hops: usize, said_at: &dyn Fn(f64) -> Said| {
            let (mut grid, mut said, mut said_for) = (Grid::new(), Said::default(), 0.0f32);
            for hop in 1..=hops {
                grid.advise_beat(said, said_for);
                said_for += HOP as f32;
                grid.update(&[0.0; 5], &[0.1; 5], &[0.0; 12], [0.0; 2], true, HOP as f32);
                if hop % 10 == 0 {
                    (said, said_for) = (said_at(hop as f64 * HOP), 0.0);
                }
            }
            grid
        };
        let old = |t: f64| word(t, 100.0, 0.3, 0.8);
        let new = |t: f64| word(t, 141.0, 0.0, 0.9);
        let words: Vec<Said> = (1..=240)
            .map(|look| look as f64 * APART)
            .filter(|&t| t > began)
            .map(new)
            .collect();
        // (Told them as the last is said, and seven hops after.)
        for late in [0, 7] {
            let hops = (12.0 / HOP).round() as usize + late;
            let then = play(hops, &|t| if t > began { new(t) } else { Said::default() });
            let mut now = play(hops, &old);
            now.another_song(0.0);
            assert_eq!(now.filled, SINCE);
            now.advise_again(&words, APART, late as f64 * HOP);
            let held = |grid: &Grid, back: usize| grid.on_beat[(grid.head + SPAN - 1 - back) % SPAN];
            let mut on = 0;
            for back in 0..SINCE {
                // (At the time, a word is taken a hop after it is said: so
                // much later does it stand there.)
                let (want, got) = (held(&then, back), held(&now, back));
                assert!(
                    (want - got).abs() < 0.1,
                    "{late} hops late, {back} samples back: {got}, not {want}"
                );
                on += (got > 0.5) as usize;
            }
            // (The beats since the song began are there, and nothing
            // before it.)
            assert!((10..40).contains(&on), "{on} samples near a beat");
            assert!((70 + late / 2..SINCE).all(|back| held(&now, back) == 0.0));
        }
    }
}
