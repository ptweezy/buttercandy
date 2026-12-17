//! The form of the music: which part of the song is playing, whether it
//! has been heard before, whether it is building up to something, and when
//! the beat comes back.
//!
//! Beat by beat the sound is summed up as a handful of numbers: how loud
//! each of five bands is, how much new sound each has, how many kicks,
//! snares, hats and notes there were, and which notes of the scale
//! sounded. A part of a song (a verse, a chorus, a breakdown) keeps much
//! the same numbers from bar to bar, and another part has others. So the
//! last bar is weighed against the two before it: when they are far more
//! unlike than bars lately have been, and the bar that followed was no
//! nearer, the music has gone over to another part. What tells best is
//! where the new sound falls (which is the drums' pattern, and how busy
//! each part of the band is); how loud each band is tells less.
//!
//! The new part is then held against every part heard so far, and is the
//! one it is most like, if it is like any. The parts are numbered as they
//! are first heard, so a chorus is the same number each time it comes
//! round, and a picture can come back to the look it had.
//!
//! A change is told a bar or so late: that long it takes to know that the
//! music has changed for good, and not for a drum fill. The one thing
//! told at once is the beat coming back: the first kick after two bars
//! with next to none (a drop, or the band coming in again).
//!
//! A song that begins is told as well (the grid says when: at the first
//! sound after a silence, or where the music plainly becomes other music),
//! and its parts are numbered from the first again.
//!
//! Where there is a form net (net.rs, `form.bin`), it tells changes of
//! part as well. It was taught on recordings whose parts another net
//! marked, one that hears a whole song at once (`teach/teach_form.py`).
//! A net that follows the music as it plays cannot know that a part has
//! ended before it has heard some of the next, so at each look (twenty a
//! second) it says how long ago the song last went over to another part;
//! what the looks since had of one moment is added up, and where that
//! crests, the change was, unless the music since sounds as the part did.
//! It also names the kind of part (a verse, a chorus...) and guesses how
//! soon the next change comes. A part heard before is then known again by
//! its sound: how loud each band is against the others and which notes of
//! the scale sound, each held against the song on the whole. Of a song
//! heard through before it plays (survey.rs), the parts are told again
//! from all of it at its end, by a net that hears it whole (parts.rs).
//!
//! None of this is sure. On the hundred songs of the RWC Music Database
//! (Popular Music), whose sections the AIST Annotation marks, none of them
//! taught on, the form with its net finds about three in four of the
//! changes from one section to another as the music plays, some three
//! seconds late, where without it it found four in ten; about two in three
//! of the changes it tells are a marked one (as many told at other moments
//! would be a little over one in three). Two moments told as the same part
//! are the same marked section about half the time as the music plays, and
//! two times in three once a whole file is known, where one in six would be
//! by chance. What is told is that the sound changed and stayed changed,
//! which is what a picture wants to know.

use super::analysis::AGE_CAP;
use super::net::Follower;

/// The form net's answers at a look (`teach/teach_form.py`): how likely
/// it is that the song last went over to another part each of `SINCE`
/// half-second steps ago, or longer ago than those; that it next will
/// within one, two, four, eight and sixteen seconds, or later; that this
/// is each kind of part; and `LIKE` numbers that are alike for moments
/// of one kind of part of a song.
pub const SINCE: usize = 16;
pub const SOONS: usize = 6;
pub const KINDS: usize = 8;
pub const LIKE: usize = 12;
/// What the kinds of part are called. (The first is none: before the
/// music and after it.)
pub const KIND: [&str; KINDS] = [
    "",
    "Intro",
    "Verse",
    "Chorus",
    "Bridge",
    "Instrumental",
    "Break",
    "Outro",
];
/// How many looks a step ago is, and how many looks back the net may say
/// a change was.
const STEP: usize = 10;
const SPAN: usize = SINCE * STEP;
/// A second, in looks.
const A_SECOND: f32 = 20.0;
/// How many looks of a song just told the net may have its say of again
/// (`Form::began`): as many as are kept, less those that come meanwhile.
pub const AGAIN: usize = SPAN - 20;
/// How many looks on a moment is weighed up: what each of them had of a
/// change of part there, on average. And how many looks either side it
/// must be the likeliest of, which is how many more it is told after.
const HEARD: usize = 60;
const WAIT: usize = 10;
/// The same of a song that is heard through before it is played
/// (survey.rs): there is no hurry, and the longer it is heard on, the
/// surer.
const HEARD_AHEAD: usize = 120;
/// How likely a change must have been held, on average.
const SURE: f32 = 0.12;
/// The fewest looks from one change to the next.
const LOOKS_APART: usize = 120;
/// What a part is known again by: how loud each of the five bands is
/// against the others (in bels, counted for `BANDS` of what the notes
/// are), which notes of the scale sound, and the net's own numbers
/// (counted for `OWN`). Each look's are held against what the song has
/// been like on the whole: a part is told by what sets it apart.
const SHAPE: usize = 5 + 12 + LIKE;
const BANDS: f32 = 0.5;
const OWN: f32 = 0.0;
/// How alike (the cosine, each against the song on the whole) a new
/// part's first looks must be to a part heard before, to be that part.
const ALIKE_SAID: f32 = 0.5;
/// The net counts bars too, and may tell a change where a part has
/// played as long as parts mostly do. Where the music then goes on this
/// like the part so far (the cosine again), there is none.
const STILL: f32 = 0.9;
/// How many looks of a part must have been heard for that to be known.
const STILL_KNOWN: f32 = 40.0;
/// How fast what is shown of the net's guesses follows them: the share
/// of the way it goes at each look.
const EASE: f32 = 0.2;
/// The kind of part shown is the one the net holds likeliest at the
/// latest look, once it has been that for so many looks running (a
/// quarter of a second, so that it does not flicker). (The net weighs
/// the seconds before each look itself: summed over the part so far, or
/// over a few seconds, its word was right less often, as a part missed
/// runs two together and an old word lags.)
const KIND_HOLD: usize = 5;
/// Between a verse and a chorus, the verse is held likelier than the net
/// holds it by so much (in logs) before one is named, as a song heard
/// whole leans (`LEAN` in parts.rs). On the RWC songs, of the time the
/// marks name an intro, a verse, a chorus or an ending, the kind shown as
/// the music plays is then right 69% of the time, where without it 66%
/// (on the songs it was not chosen on, 67% against 66%).
const KIND_LEAN: f32 = 0.75;

/// The form net's word at a look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Said {
    pub ago: [f32; SINCE + 1],
    pub soon: [f32; SOONS],
    pub kind: [f32; KINDS],
    pub like: [f32; LIKE],
}

impl Said {
    /// How many numbers it is.
    pub const NUMBERS: usize = SINCE + 1 + SOONS + KINDS + LIKE;

    /// From the net's answers: each group as how likely each of its
    /// answers is, and the last numbers at unit length.
    pub fn of(answers: &[f32]) -> Self {
        fn likely<const N: usize>(of: &[f32]) -> [f32; N] {
            let most = of.iter().cloned().fold(f32::MIN, f32::max);
            let all: f32 = of.iter().map(|x| (x - most).exp()).sum();
            std::array::from_fn(|i| (of[i] - most).exp() / all)
        }
        debug_assert_eq!(answers.len(), Self::NUMBERS);
        let (ago, rest) = answers.split_at(SINCE + 1);
        let (soon, rest) = rest.split_at(SOONS);
        let (kind, like) = rest.split_at(KINDS);
        let long = like.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
        Self {
            ago: likely(ago),
            soon: likely(soon),
            kind: likely(kind),
            like: std::array::from_fn(|i| like[i] / long),
        }
    }

    /// As numbers, and from them.
    #[cfg(test)]
    pub fn numbers(&self) -> [f32; Self::NUMBERS] {
        let mut out = [0.0; Self::NUMBERS];
        let all = self.ago.iter().chain(&self.soon).chain(&self.kind).chain(&self.like);
        for (o, n) in out.iter_mut().zip(all) {
            *o = *n;
        }
        out
    }

    #[cfg(test)]
    pub fn from(n: &[f32]) -> Self {
        let (ago, rest) = n.split_at(SINCE + 1);
        let (soon, rest) = rest.split_at(SOONS);
        let (kind, like) = rest.split_at(KINDS);
        Self {
            ago: std::array::from_fn(|i| ago[i]),
            soon: std::array::from_fn(|i| soon[i]),
            kind: std::array::from_fn(|i| kind[i]),
            like: std::array::from_fn(|i| like[i]),
        }
    }
}

/// The form net as it was taught (`form.bin`, written by
/// `teach/teach_form.py`).
pub fn net() -> Option<Follower> {
    // (A test may do without it, or name another to try.)
    #[cfg(test)]
    match std::env::var("BUTTERCANDY_FORM").ok().as_deref() {
        Some("0") => return None,
        Some(path) => {
            return Some(Follower::read(&std::fs::read(path).expect("BUTTERCANDY_FORM names a file")).expect("a net"));
        }
        None => {}
    }
    Some(Follower::read(include_bytes!("form.bin")).expect("form.bin is no net"))
}

/// A number a test may set by name, to try another.
fn set(_name: &str, as_built: f32) -> f32 {
    #[cfg(test)]
    if let Some(tried) = std::env::var(_name).ok().and_then(|v| v.parse().ok()) {
        return tried;
    }
    as_built
}

/// The numbers a beat is summed up as: five bands' loudness, five bands'
/// new sound, four voices' hits, twelve notes of the scale.
const SUMS: usize = 26;
/// How many beats make up the last bar, which may be of a new part, and
/// how many before it what it is weighed against.
const AFTER: usize = 4;
const BEFORE: usize = 8;
/// How many beats are remembered.
const KEPT: usize = 16;
/// What each kind of sum counts for when the last bar is weighed against
/// those before it (loudness, new sound, hits, notes): only where the new
/// sound falls. (With the loudness or the hits counted too, fewer of the
/// changes told were a marked section's beginning.) And when a new part
/// is held against the parts heard.
const WEIGH: [f32; 4] = [0.0, 1.0, 0.0, 0.0];
const HOLD: [f32; 4] = [1.0, 1.0, 1.0, 0.5];
/// How many times more unlike than bars lately have been the last bar
/// must be; and how unlike at the least.
const STANDS: f32 = 1.6;
const LEAST: f32 = 0.35;
/// The fewest beats from one change to the next.
const APART: u32 = 8;
/// How unlike a part's own sums a new part's may be, and be that part.
const ALIKE: f32 = 1.0;
/// The most parts told apart. (One more than that is the nearest of them.)
const PARTS: usize = 12;
/// How far below the loudest a band has been it still counts, in bels
/// (tens of decibels): quieter than that, it is not there.
const DEPTH: f32 = 3.5;

pub struct Form {
    /// Which part of the song is playing, numbered as the parts were first
    /// heard (0, 1, 2...): the same number when a part comes round again.
    pub part: usize,
    /// How many times the music has gone from one part to another.
    pub changes: f32,
    /// Seconds since it last did, capped at [`AGE_CAP`].
    pub age: f32,
    /// How much the music is building up, 0..1: getting brighter and
    /// busier from beat to beat, as before a drop.
    pub build: f32,
    /// Seconds since the beat last came back after two bars without it,
    /// capped at [`AGE_CAP`]; and how many times it has.
    pub drop_age: f32,
    pub drops: f32,
    /// Where the song was heard through before it was played (a file):
    /// seconds until the next change of part, and until the beat next
    /// comes back. [`AGE_CAP`] where that is not known, or is far off.
    pub next_in: f32,
    pub drop_in: f32,
    /// How many songs have begun since the app started listening, and
    /// seconds since this one did, capped at [`AGE_CAP`]. (The grid says
    /// when one does: grid.rs.)
    pub songs: f32,
    pub song_age: f32,
    /// For how long this song has been playing, and this part of it, in
    /// seconds (as far as it goes: for whoever puts it in words).
    pub song_for: f32,
    pub part_for: f32,
    /// Which kind of part this is, as the form net has it lately (one of
    /// `KIND`; 0 where it is not known, or there is no net), and how sure
    /// it is of that just now, 0..1.
    pub kind: usize,
    pub kind_sure: f32,
    /// How likely the song is to go over to another part within the next
    /// four seconds, 0..1: the net's guess (nothing with no net, see
    /// `advised`).
    pub coming: f32,
    /// How long after it happened the last change of part was told, in
    /// seconds (0 where the net did not tell it: then it was a bar and a
    /// beat).
    pub told_late: f32,
    /// The beat under way: which it is, its sums so far, and over how
    /// many hops of sound.
    beat: i64,
    sum: [f32; SUMS],
    hops: f32,
    /// The last `KEPT` beats' sums, the newest at `head - 1`; and how many
    /// there are.
    kept: [[f32; SUMS]; KEPT],
    head: usize,
    filled: usize,
    /// The loudest any band has been, as energy (it falls away slowly).
    loudest: f32,
    /// How unlike the bars before it the last bar was, a beat ago and two;
    /// and how unlike bars have been lately.
    unlike: [f32; 2],
    usual: f32,
    /// Each part's own sums, and how many beats of it went into them.
    parts: Vec<([f32; SUMS], f32)>,
    /// Beats since the last change, and since the last drop.
    since: u32,
    since_drop: u32,
    /// How usual a kick on the beat is (0..1), and the most it has been
    /// (which falls away over a few minutes); and a kick that may be the
    /// beat coming in for the first time: where the clock stood.
    kicking: f32,
    kicked: f32,
    entry: Option<f64>,
    clock: f64,
    /// Whether the form net has had its say (the changes are then its to
    /// tell), whether it is not to be listened to (a test may say so), and
    /// the numbers that weigh its word.
    advised: bool,
    /// The net's last word, and how many it has had.
    pub word: Option<Said>,
    pub words: u32,
    deaf: bool,
    both: bool,
    stands: f32,
    heard: usize,
    sure: f32,
    alike: f32,
    /// Of each of the last `SPAN` looks, the newest at `at`: what the
    /// looks since have had of a change of part there, summed; and what
    /// the music sounded like then.
    turned: [f32; SPAN],
    shown: [[f32; SHAPE]; SPAN],
    at: usize,
    /// How many looks after that one are summed up already, which the net
    /// is yet to have its say of (see `began`).
    unsaid: usize,
    /// The sound since the net last had its say: each band's energy and
    /// each note of the scale, summed over so many hops.
    sound: ([f32; 5], [f32; 12], f32),
    /// What every look of the song so far was like, summed, and how many.
    whole: ([f32; SHAPE], f32),
    /// How many looks of this song the net has had its say of, and how
    /// many since the last change of part happened; how many of those
    /// went into the part's numbers when it was told; and how many looks
    /// there had been when each of the last `KEPT` beats ended.
    looks: usize,
    looks_since: usize,
    summed: usize,
    beat_looks: [usize; KEPT],
    /// What the `heard` looks after them had of the moments around the
    /// one weighed now (which is in the middle).
    crest: [f32; 2 * WAIT + 1],
    /// What each part's looks were like, summed, and how many.
    shapes: Vec<([f32; SHAPE], f32)>,
    /// The kind the net held likeliest at the latest look, and at how
    /// many looks running.
    led: (usize, usize),
    own: f32,
    bands: f32,
    still: f32,
    /// How far a verse is held likelier than a chorus (`KIND_LEAN`).
    lean: f32,
}

impl Default for Form {
    fn default() -> Self {
        Self::new()
    }
}

impl Form {
    pub fn new() -> Self {
        Self {
            part: 0,
            changes: 0.0,
            age: AGE_CAP,
            build: 0.0,
            drop_age: AGE_CAP,
            drops: 0.0,
            next_in: AGE_CAP,
            drop_in: AGE_CAP,
            songs: 0.0,
            song_age: AGE_CAP,
            song_for: 0.0,
            part_for: 0.0,
            kind: 0,
            kind_sure: 0.0,
            coming: 0.0,
            told_late: 0.0,
            beat: i64::MIN,
            sum: [0.0; SUMS],
            hops: 0.0,
            kept: [[0.0; SUMS]; KEPT],
            head: 0,
            filled: 0,
            loudest: 0.0,
            unlike: [0.0; 2],
            usual: 0.0,
            parts: Vec::with_capacity(PARTS),
            since: 0,
            since_drop: 0,
            kicking: 0.0,
            kicked: 0.0,
            entry: None,
            clock: 0.0,
            advised: false,
            word: None,
            words: 0,
            deaf: set("BUTTERCANDY_FORM_DEAF", 0.0) > 0.0,
            both: set("BUTTERCANDY_FORM_BOTH", 1.0) > 0.0,
            stands: set("BUTTERCANDY_FORM_STANDS", STANDS),
            heard: (set("BUTTERCANDY_FORM_HEARD", HEARD as f32) as usize).clamp(1, SPAN - 2 * WAIT - 1),
            sure: set("BUTTERCANDY_FORM_SURE", SURE),
            alike: set("BUTTERCANDY_FORM_ALIKE", ALIKE_SAID),
            turned: [0.0; SPAN],
            shown: [[0.0; SHAPE]; SPAN],
            sound: ([0.0; 5], [0.0; 12], 0.0),
            whole: ([0.0; SHAPE], 0.0),
            at: 0,
            unsaid: 0,
            looks: 0,
            looks_since: 0,
            summed: 0,
            beat_looks: [0; KEPT],
            crest: [0.0; 2 * WAIT + 1],
            shapes: vec![([0.0; SHAPE], 0.0)],
            led: (0, 0),
            own: set("BUTTERCANDY_FORM_OWN", OWN),
            bands: set("BUTTERCANDY_FORM_BANDS", BANDS),
            still: set("BUTTERCANDY_FORM_STILL", STILL),
            lean: set("BUTTERCANDY_FORM_LEAN", KIND_LEAN),
        }
    }

    /// Go on in part `part`, as told from elsewhere. A file heard through
    /// before numbers its parts as that hearing found them, which may be
    /// further on than the parts heard here: each part's sums, and what its
    /// looks were like, are kept as far as that number. (A part not heard
    /// here begins as the last bar, with no looks.)
    pub fn tell_part(&mut self, part: usize) {
        self.part = part;
        while self.shapes.len() <= part {
            self.shapes.push(([0.0; SHAPE], 0.0));
        }
        // (The first part's sums begin with its first bar: `build`.)
        if part > 0 && self.parts.len() <= part {
            let bar = if self.filled >= AFTER {
                self.mean(1, AFTER)
            } else {
                [0.0; SUMS]
            };
            while self.parts.len() <= part {
                self.parts.push((bar, AFTER as f32));
            }
        }
    }

    /// The form of a song that is heard through before it is played: its
    /// changes of part may be told later after they happen, having been
    /// heard on for longer.
    pub fn ahead() -> Self {
        let heard = set("BUTTERCANDY_FORM_AHEAD", HEARD_AHEAD as f32) as usize;
        let form = Self::new();
        Self {
            heard: heard.clamp(1, SPAN - 2 * WAIT - 1),
            both: set("BUTTERCANDY_FORM_AHEAD_BOTH", form.both as u8 as f32) > 0.0,
            ..form
        }
    }

    /// Take the form net's word at a look; `live`, whether there is music
    /// at all (of silence it says nothing worth hearing).
    pub fn advise(&mut self, said: &Said, live: bool) {
        if self.deaf || !live {
            return;
        }
        self.advised = true;
        (self.word, self.words) = (Some(*said), self.words + 1);
        // What this look has of each of the last `SPAN`, itself among
        // them: how likely the song went over to another part there.
        self.at = (self.at + 1) % SPAN;
        self.turned[self.at] = 0.0;
        if self.unsaid > 0 {
            self.unsaid -= 1;
        } else {
            self.shown[self.at] = self.shape();
        }
        for (s, l) in self.shown[self.at][SHAPE - LIKE..].iter_mut().zip(&said.like) {
            *s = self.own * l;
        }
        for (w, s) in self.whole.0.iter_mut().zip(&self.shown[self.at]) {
            *w += s;
        }
        self.whole.1 += 1.0;
        for back in 0..SPAN {
            self.turned[(self.at + SPAN - back) % SPAN] += said.ago[back / STEP];
        }
        self.looks += 1;
        self.looks_since += 1;
        self.coming += EASE * (said.soon[..3].iter().sum::<f32>() - self.coming);
        self.name(&said.kind);

        // The moment `heard` looks old: what the looks since had of it,
        // on average. The one in the middle of those weighed lately is a
        // change of part if none of them was likelier.
        let on = self.turned[(self.at + SPAN + 1 - self.heard) % SPAN] / self.heard as f32;
        self.crest.rotate_left(1);
        self.crest[2 * WAIT] = on;
        let (ago, mid) = (self.heard - 1 + WAIT, self.crest[WAIT]);
        let crest = self.looks > self.heard + 2 * WAIT && mid >= self.sure && self.crest.iter().all(|&c| c <= mid);
        if !(crest && self.looks_since >= ago + LOOKS_APART) || self.goes_on(ago) {
            // The part playing goes on. A look is its own once nothing
            // can be told of the moments before it any more (and the
            // looks a change was told by are the new part's already).
            let old = self.heard + 2 * WAIT;
            if self.looks_since > old + self.summed {
                let was = self.shown[(self.at + SPAN - old) % SPAN];
                let (sum, looks) = &mut self.shapes[self.part];
                for (s, l) in sum.iter_mut().zip(&was) {
                    *s += l;
                }
                *looks += 1.0;
            }
            return;
        }
        self.another(ago);
    }

    /// What the last `ago` looks were like, summed.
    fn lately(&self, ago: usize) -> [f32; SHAPE] {
        let mut shape = [0.0f32; SHAPE];
        for back in 0..ago {
            for (s, l) in shape.iter_mut().zip(&self.shown[(self.at + SPAN - back) % SPAN]) {
                *s += l;
            }
        }
        shape
    }

    /// How alike `looks` looks of the song, summed as `sum`, are to the
    /// part `part` as it has been heard (the cosine), each held against
    /// what the song has been like on the whole.
    fn like(&self, sum: &[f32; SHAPE], looks: f32, part: usize) -> f32 {
        self.alike_as((sum, looks), (&self.shapes[part].0, self.shapes[part].1))
    }

    /// How alike two stretches of the song are, each summed over so many
    /// looks (the cosine, each held against what the song has been like
    /// on the whole).
    fn alike_as(&self, one: (&[f32; SHAPE], f32), other: (&[f32; SHAPE], f32)) -> f32 {
        let usual = self.whole.0.map(|w| w / self.whole.1.max(1.0));
        let (mut both, mut new, mut old) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..SHAPE {
            let (a, b) = (
                one.0[i] / one.1.max(1.0) - usual[i],
                other.0[i] / other.1.max(1.0) - usual[i],
            );
            both += a * b;
            new += a * a;
            old += b * b;
        }
        both / (new * old).sqrt().max(1e-9)
    }

    /// Whether the music of the last `ago` looks is the part playing,
    /// gone on as it was.
    fn goes_on(&self, ago: usize) -> bool {
        self.shapes[self.part].1 >= STILL_KNOWN && self.like(&self.lately(ago), ago as f32, self.part) >= self.still
    }

    /// Whether there is a form net, and it has had its say.
    pub fn advised(&self) -> bool {
        self.advised
    }

    /// Another part, since `ago` looks: the one heard before that the
    /// looks since are most like, if they are like any.
    fn another(&mut self, ago: usize) {
        let ago = ago.clamp(1, SPAN - 1);
        let shape = self.lately(ago);
        let nearest = (0..self.shapes.len())
            .filter(|&i| i != self.part && self.shapes[i].1 > 0.0)
            .map(|i| (i, self.like(&shape, ago as f32, i)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        self.part = match nearest {
            Some((part, alike)) if alike >= self.alike || self.shapes.len() >= PARTS => part,
            _ => {
                self.shapes.push(([0.0; SHAPE], 0.0));
                self.shapes.len() - 1
            }
        };
        // (The parts' sums keep step with their numbers.)
        let bar = if self.filled >= AFTER {
            self.mean(1, AFTER)
        } else {
            [0.0; SUMS]
        };
        while self.parts.len() < self.shapes.len() {
            self.parts.push((bar, AFTER as f32));
        }
        let (sum, looks) = &mut self.shapes[self.part];
        for (s, l) in sum.iter_mut().zip(&shape) {
            *s += l;
        }
        *looks += ago as f32;
        self.changes += 1.0;
        self.age = 0.0;
        self.told_late = ago as f32 / A_SECOND;
        self.part_for = self.told_late;
        self.since = 0;
        (self.looks_since, self.summed) = (ago, ago);
    }

    /// What the music was like since the net last had its say: see
    /// `SHAPE` (the net's own numbers for it are yet to be put in).
    fn shape(&mut self) -> [f32; SHAPE] {
        let (bands, notes, hops) = std::mem::replace(&mut self.sound, ([0.0; 5], [0.0; 12], 0.0));
        let mut shape = [0.0f32; SHAPE];
        if hops > 0.0 {
            // (A band far below the loudest of them is as good as silent.)
            let most = bands.iter().cloned().fold(0.0f32, f32::max);
            let bels = bands.map(|e| (e + 1e-6 * most + 1e-20).log10());
            let mean = bels.iter().sum::<f32>() / 5.0;
            for (s, b) in shape.iter_mut().zip(&bels) {
                *s = self.bands * (b - mean);
            }
            let size = notes.iter().map(|n| n * n).sum::<f32>().sqrt();
            if size > 1e-12 {
                for (s, n) in shape[5..].iter_mut().zip(&notes) {
                    *s = n / size;
                }
            }
        }
        shape
    }

    /// A look has ended that the net is to have its say of only later:
    /// what the music was like in it is kept until then.
    pub fn keep_look(&mut self) {
        if self.unsaid + 1 < SPAN {
            self.unsaid += 1;
            self.shown[(self.at + self.unsaid) % SPAN] = self.shape();
        }
    }

    /// The kind of part this is, from how likely the net holds each at
    /// this look (`likely`): the likeliest, once it has been that for
    /// `KIND_HOLD` looks running (at once, where none was shown), and how
    /// likely the net holds the one shown.
    fn name(&mut self, likely: &[f32; KINDS]) {
        let mut best = (0..KINDS).max_by(|&a, &b| likely[a].total_cmp(&likely[b])).unwrap_or(0);
        // (Between a verse and a chorus, the verse held likelier by `lean`.)
        if best == 2 || best == 3 {
            best = if likely[3] >= likely[2] * self.lean.exp() { 3 } else { 2 };
        }
        self.led = (best, if self.led.0 == best { self.led.1 + 1 } else { 1 });
        if self.kind == 0 || self.led.1 >= KIND_HOLD {
            self.kind = best;
        }
        self.kind_sure = likely[self.kind];
    }

    /// Hear `dt` seconds more: how loud each band is and how much new
    /// sound it has (`level` and `flux`, as the grid is told them), how
    /// much of each note of the scale sounds (`classes`), which of the
    /// kick, the snare, the hats and the tune was just told (`hits`),
    /// whether there is music at all (`live`), and where the grid's clock
    /// stands (`beats`).
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        level: &[f32; 5],
        flux: &[f32; 5],
        classes: &[f32; 12],
        hits: [bool; 4],
        live: bool,
        beats: f64,
        dt: f32,
    ) {
        self.age = (self.age + dt).min(AGE_CAP);
        self.drop_age = (self.drop_age + dt).min(AGE_CAP);
        self.song_age = (self.song_age + dt).min(AGE_CAP);
        if live {
            self.song_for += dt;
            self.part_for += dt;
        }
        self.clock = beats;
        let beat = beats.floor() as i64;
        if beat != self.beat {
            if self.beat != i64::MIN {
                self.on_beat();
            }
            self.beat = beat;
        }
        if !live {
            return;
        }
        if hits[0] {
            self.kick();
        }
        for b in 0..5 {
            self.sum[b] += level[b] * level[b];
            self.sum[5 + b] += flux[b];
            self.sound.0[b] += level[b] * level[b];
        }
        for (sum, hit) in self.sum[10..14].iter_mut().zip(hits) {
            *sum += hit as u8 as f32;
        }
        let shared = classes.iter().sum::<f32>() / 12.0;
        for (c, class) in classes.iter().enumerate() {
            let above = (class - shared).max(0.0);
            self.sum[14 + c] += above;
            self.sound.1[c] += above;
        }
        self.sound.2 += 1.0;
        self.hops += 1.0;
    }

    /// Another song has begun. Its parts are numbered from the first
    /// again, and nothing heard of the last song is held against it: not
    /// its parts, nor how loud it was, nor that it had a beat.
    pub fn begin_song(&mut self) {
        self.songs += 1.0;
        self.song_age = 0.0;
        (self.song_for, self.part_for) = (0.0, 0.0);
        self.part = 0;
        self.parts.clear();
        self.filled = 0;
        self.unlike = [0.0; 2];
        self.usual = 0.0;
        self.since = 0;
        self.build = 0.0;
        self.loudest = 0.0;
        (self.kicking, self.kicked, self.entry) = (0.0, 0.0, None);
        (self.kind, self.kind_sure, self.coming, self.told_late) = (0, 0.0, 0.0, 0.0);
        self.turned = [0.0; SPAN];
        self.crest = [0.0; 2 * WAIT + 1];
        (self.looks, self.looks_since, self.summed) = (0, 0, 0);
        self.shapes.clear();
        self.shapes.push(([0.0; SHAPE], 0.0));
        self.sound = ([0.0; 5], [0.0; 12], 0.0);
        self.whole = ([0.0; SHAPE], 0.0);
        self.led = (0, 0);
        self.at = (self.at + self.unsaid) % SPAN;
        self.unsaid = 0;
    }

    /// The song that has just begun (`begin_song`) did so `ago` seconds
    /// back, and the net, which had taken it for more of the last one, is
    /// to have its say again of each of the last `looks` looks (`AGAIN` at
    /// the most), the oldest first. What the music was like in them is
    /// kept from when they sounded.
    pub fn began(&mut self, ago: f32, looks: usize) {
        (self.song_for, self.part_for) = (ago, ago);
        self.unsaid = looks.min(AGAIN);
        self.at = (self.at + SPAN - self.unsaid) % SPAN;
    }

    /// A kick. It is the beat coming back if the last two bars had one
    /// kick at the most: at once, where the song has had a beat before;
    /// and where it has not, once a second kick follows within a beat and
    /// a half (one kick alone may be anything).
    fn kick(&mut self) {
        let entered = self.entry.take().is_some_and(|at| self.clock - at <= 1.5);
        if self.filled < BEFORE || self.since_drop < BEFORE as u32 {
            return;
        }
        let lately: f32 = (1..=BEFORE).map(|back| self.at(back)[10].powi(2)).sum::<f32>() + self.sum[10];
        if lately >= 1.5 + entered as u8 as f32 {
            return;
        }
        if self.kicked >= 0.5 || entered {
            self.drop_age = 0.0;
            self.drops += 1.0;
            self.since_drop = 0;
            self.build = 0.0;
        } else {
            self.entry = Some(self.clock);
        }
    }

    /// The sums of the beat `back` beats ago (1 for the last one).
    fn at(&self, back: usize) -> &[f32; SUMS] {
        &self.kept[(self.head + KEPT - back) % KEPT]
    }

    /// The sums of `count` beats on average, the newest of them `back`
    /// beats ago.
    fn mean(&self, back: usize, count: usize) -> [f32; SUMS] {
        let mut mean = [0.0f32; SUMS];
        for back in back..back + count {
            for (m, k) in mean.iter_mut().zip(self.at(back)) {
                *m += k / count as f32;
            }
        }
        mean
    }

    /// How unlike two beats' (or bars') sums are, each kind of sum
    /// counting for as much as `weigh` has it. (A band quieter than
    /// `DEPTH` below the loudest any has been is as good as silent, and
    /// no quieter for being more so.)
    fn unlike(&self, a: &[f32; SUMS], b: &[f32; SUMS], weigh: [f32; 4]) -> f32 {
        let floor = self.floor();
        let mut sum = 0.0;
        for i in 0..SUMS {
            let (kind, off) = match i {
                0..=4 => (0, a[i].max(floor) - b[i].max(floor)),
                5..=9 => (1, a[i] - b[i]),
                10..=13 => (2, a[i] - b[i]),
                _ => (3, a[i] - b[i]),
            };
            sum += weigh[kind] * off * off;
        }
        sum.sqrt()
    }

    /// The least a band's loudness counts as, in bels.
    fn floor(&self) -> f32 {
        self.loudest.max(1e-12).log10() - DEPTH
    }

    /// A beat has ended: sum it up, and see whether the music has gone
    /// over to another part.
    fn on_beat(&mut self) {
        let (sum, hops) = (
            std::mem::replace(&mut self.sum, [0.0; SUMS]),
            std::mem::take(&mut self.hops),
        );
        self.since = self.since.saturating_add(1);
        self.since_drop = self.since_drop.saturating_add(1);
        // (A beat of silence, or of next to none, says nothing.)
        if hops < 4.0 {
            return;
        }
        let mut now = [0.0f32; SUMS];
        let loud = sum[..5].iter().map(|e| e / hops).fold(0.0, f32::max);
        self.loudest = loud.max(self.loudest * 0.999);
        for b in 0..5 {
            now[b] = (sum[b] / hops).max(1e-20).log10();
            now[5 + b] = (1.0 + 20.0 * sum[5 + b] / hops).ln();
        }
        for (n, count) in now[10..14].iter_mut().zip(&sum[10..14]) {
            *n = count.sqrt();
        }
        let size = sum[14..].iter().map(|c| c * c).sum::<f32>().sqrt();
        if size > 1e-12 {
            for (n, c) in now[14..].iter_mut().zip(&sum[14..]) {
                *n = c / size;
            }
        }
        self.kept[self.head] = now;
        self.beat_looks[self.head] = self.looks;
        self.kicking += ((sum[10] > 0.0) as u8 as f32 - self.kicking) / 8.0;
        self.kicked = self.kicking.max(self.kicked * 0.995);
        self.head = (self.head + 1) % KEPT;
        self.filled = (self.filled + 1).min(KEPT);
        self.build();
        if self.filled < AFTER {
            return;
        }
        let bar = self.mean(1, AFTER);
        if self.parts.is_empty() {
            self.parts.push((bar, AFTER as f32));
        }
        if self.filled < AFTER + BEFORE {
            return;
        }

        // The last bar against the two before it; and whether, a beat
        // ago, that was at its most.
        let unlike = self.unlike(&bar, &self.mean(1 + AFTER, BEFORE), WEIGH);
        let [was, before] = self.unlike;
        self.unlike = [unlike, was];
        // (Where the form net has its say, the changes are its to tell.)
        let crest = was >= before
            && was > unlike
            && was > (self.stands * self.usual).max(LEAST)
            && (!self.advised || self.both);
        self.usual += (unlike - self.usual) / 24.0;
        if !(crest && self.since > APART) {
            // The part playing goes on, and is what it has been all along.
            // (Its sums follow it a bar and two beats behind: a change is
            // told that long after, and the beats since are the new
            // part's.)
            let was = *self.at(AFTER + 2);
            let (sums, beats) = &mut self.parts[self.part];
            *beats = (*beats + 1.0).min(64.0);
            for (s, b) in sums.iter_mut().zip(&was) {
                *s += (b - *s) / *beats;
            }
            return;
        }
        // Another part, since a bar and a beat ago. (Where the net has its
        // say, the part is known again by the net's numbers: so many
        // looks of them as there have been since.)
        if self.advised {
            let then = self.beat_looks[(self.head + KEPT - (AFTER + 2)) % KEPT];
            self.another(self.looks.saturating_sub(then));
            return;
        }
        // The one heard before that it is most like, if it is like any.
        let nearest = (0..self.parts.len())
            .filter(|&i| i != self.part)
            .map(|i| (i, self.unlike(&bar, &self.parts[i].0, HOLD)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        self.part = match nearest {
            Some((part, unlike)) if unlike < ALIKE || self.parts.len() >= PARTS => part,
            _ => {
                self.parts.push((bar, AFTER as f32));
                self.shapes.push(([0.0; SHAPE], 0.0));
                self.parts.len() - 1
            }
        };
        self.changes += 1.0;
        self.age = 0.0;
        self.told_late = 0.0;
        self.part_for = 0.0;
        self.since = 0;
    }

    /// How much the music has been building up over the last two bars:
    /// how steadily the top of the spectrum and the count of snares, hats
    /// and notes have climbed from beat to beat.
    fn build(&mut self) {
        const OVER: usize = 8;
        if self.filled < OVER {
            self.build *= 0.8;
            return;
        }
        // The slope of each through the beats, oldest first (by least
        // squares): bels a beat, and hits a beat a beat.
        let mid = (OVER as f32 - 1.0) / 2.0;
        let floor = self.floor();
        let (mut bright, mut busy, mut den) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..OVER {
            let beat = self.at(OVER - i);
            let x = i as f32 - mid;
            bright += x * (beat[3].max(floor) + beat[4].max(floor)) * 0.5;
            busy += x * (beat[11] * beat[11] + beat[12] * beat[12] + beat[13] * beat[13]);
            den += x * x;
        }
        let rising = (bright / den / 0.06).max(busy / den / 0.5).clamp(0.0, 1.0);
        self.build += (rising - self.build) * if rising > self.build { 0.35 } else { 0.5 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A beat of a part: `loud` in every band, a kick if `kick`, and the
    /// note `class` of the scale.
    fn beat(form: &mut Form, at: i64, loud: f32, kick: bool, class: usize) {
        let mut classes = [0.0f32; 12];
        classes[class] = 1.0;
        for hop in 0..100 {
            let beats = at as f64 + hop as f64 / 100.0;
            let flux = [if kick && hop < 4 { loud } else { 0.0 }; 5];
            form.update(
                &[loud; 5],
                &flux,
                &classes,
                [kick && hop == 0, false, false, false],
                true,
                beats,
                0.005,
            );
        }
    }

    #[test]
    fn a_form_told_late_ends_as_one_told_at_once() {
        // The net's words, made up: of one song, and of another that goes
        // over to its second part 130 looks in; and what the music is like,
        // look by look.
        let word = |look: usize, song: usize| {
            let ago = if song > 0 && look >= 330 { look - 330 } else { SPAN };
            let mut said = Said::from(&[0.01; Said::NUMBERS]);
            said.ago[(ago / STEP).min(SINCE)] = 0.9;
            said.kind[1 + song + (look / 40) % 3] = 0.8;
            said.soon[look % SOONS] = 0.7;
            said
        };
        let hear = |form: &mut Form, look: usize| {
            for hop in 0..10 {
                let level = std::array::from_fn(|b| 0.1 + 0.1 * ((look / 25 + b + hop) % 7) as f32);
                let classes = std::array::from_fn(|c| ((look / 25 + 3 * c) % 12) as f32);
                form.update(&level, &[0.1; 5], &classes, [false; 4], true, 0.0, 0.005);
            }
        };
        // One told of the second song as it begins, and one told 60 looks
        // late, which then has the net's word on 8 of them at each new look,
        // until it has had it on all.
        let (mut then, mut late) = (Form::new(), Form::new());
        let (mut said, mut told) = (200, false);
        for look in 0..500 {
            if look == 200 {
                then.begin_song();
            }
            hear(&mut then, look);
            then.advise(&word(look, (look >= 200) as usize), true);
            hear(&mut late, look);
            if !told && look < 259 {
                late.advise(&word(look, 0), true);
            } else if said < look {
                late.keep_look();
                if !told {
                    late.begin_song();
                    late.began(3.0, 60);
                    told = true;
                }
                for _ in 0..8.min(look + 1 - said) {
                    late.advise(&word(said, 1), true);
                    said += 1;
                }
            } else {
                late.advise(&word(look, 1), true);
                said += 1;
            }
        }
        assert_eq!((said, late.unsaid), (500, 0));
        assert_eq!((late.looks, late.looks_since), (then.looks, then.looks_since));
        assert_eq!((late.part, late.changes), (1, 1.0));
        assert_eq!((then.part, then.changes), (1, 1.0));
        assert_eq!(
            (late.kind, late.kind_sure, late.coming),
            (then.kind, then.kind_sure, then.coming)
        );
        assert_eq!((&late.whole, &late.shapes), (&then.whole, &then.shapes));
        for back in 0..SPAN {
            let at = |form: &Form| (form.at + SPAN - back) % SPAN;
            assert_eq!(late.turned[at(&late)], then.turned[at(&then)]);
            assert_eq!(late.shown[at(&late)], then.shown[at(&then)]);
        }
        assert!((late.song_for - then.song_for).abs() < 0.01);
    }

    #[test]
    fn a_part_that_comes_round_again_is_the_same_part() {
        let mut form = Form::new();
        let mut parts = Vec::new();
        // Verse, chorus, verse, chorus: sixteen beats each.
        for at in 0..64 {
            let chorus = (at / 16) % 2 == 1;
            beat(
                &mut form,
                at,
                if chorus { 1.0 } else { 0.1 },
                true,
                if chorus { 7 } else { 0 },
            );
            if at % 16 == 15 {
                parts.push(form.part);
            }
        }
        assert_eq!(parts, [0, 1, 0, 1]);
        assert_eq!(form.changes, 3.0);
    }

    /// The net's word at a look: that the song went over to another part
    /// `since` looks ago (never, if none), and that this is the kind
    /// `kind`.
    fn word(since: Option<usize>, kind: usize) -> Said {
        let mut said = Said {
            ago: [0.0; SINCE + 1],
            soon: [0.0; SOONS],
            kind: [0.0; KINDS],
            like: [0.0; LIKE],
        };
        said.ago[since.map_or(SINCE, |looks| (looks / STEP).min(SINCE))] = 1.0;
        said.kind[kind] = 1.0;
        said
    }

    /// A look of music, and the net's word of it: ten hops that are
    /// loudest in the band `band` and sound the note `class`.
    fn look(form: &mut Form, said: &Said, band: usize, class: usize) {
        let mut classes = [0.0f32; 12];
        classes[class] = 1.0;
        let level: [f32; 5] = std::array::from_fn(|b| 0.5f32.powi(b.abs_diff(band) as i32));
        for _ in 0..10 {
            form.update(&level, &[0.0; 5], &classes, [false; 4], true, 0.0, 0.005);
        }
        form.advise(said, true);
    }

    #[test]
    fn the_net_tells_a_change_of_part_where_it_was() {
        let mut form = Form::new();
        // The song goes over to its chorus at the 200th look.
        for at in 0..400usize {
            match at.checked_sub(200) {
                Some(since) => look(&mut form, &word(Some(since), 3), 4, 7),
                None => look(&mut form, &word(None, 2), 0, 0),
            }
            // It is told once the looks after it have been weighed, and
            // those around it: that long after it happened.
            let told = at >= 200 + HEARD - 1 + WAIT;
            assert_eq!(form.changes, told as u8 as f32, "at look {at}");
            assert_eq!(form.part, told as usize);
            if told {
                assert_eq!(form.told_late, (HEARD - 1 + WAIT) as f32 / A_SECOND);
                assert_eq!((KIND[form.kind], form.kind_sure), ("Chorus", 1.0));
            } else if at < 200 {
                assert_eq!(KIND[form.kind], "Verse");
            }
        }
    }

    #[test]
    fn a_part_the_net_knows_again_is_the_same_part() {
        let mut form = Form::new();
        let mut parts = Vec::new();
        // Verse, chorus, verse, chorus, then a bridge: fifteen seconds
        // each. The verse is low and on one note, the chorus high and on
        // another, the bridge between them and on a third.
        for at in 0..1500usize {
            let (part, since) = (at / 300, at % 300);
            let which = if part == 4 { 2 } else { part % 2 };
            let said = word((part > 0).then_some(since), 2 + which);
            look(&mut form, &said, [0, 4, 2][which], [0, 7, 4][which]);
            if since == 299 {
                parts.push(form.part);
            }
        }
        assert_eq!(parts, [0, 1, 0, 1, 2]);
        assert_eq!(form.changes, 4.0);
        // Another song: its parts are counted from the first again, and
        // nothing said of the last one is held against it.
        form.begin_song();
        for at in 0..300 {
            look(&mut form, &word(None, 1), 2, 4);
            assert_eq!((form.part, form.changes), (0, 4.0), "at look {at}");
        }
        assert_eq!(KIND[form.kind], "Intro");
    }

    #[test]
    fn the_net_s_answers_are_read_as_how_likely_each_is() {
        let mut answers = [0.0f32; Said::NUMBERS];
        answers[3] = 9.0;
        answers[SINCE + 1 + SOONS + 2] = 9.0;
        answers[Said::NUMBERS - 1] = 5.0;
        let said = Said::of(&answers);
        for likely in [&said.ago[..], &said.soon, &said.kind] {
            assert!((likely.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        }
        assert!(said.ago[3] > 0.99 && said.kind[2] > 0.99);
        assert!((said.soon[0] - 1.0 / SOONS as f32).abs() < 1e-6);
        assert_eq!(said.like[LIKE - 1], 1.0);
        assert_eq!(Said::from(&said.numbers()), said);
    }

    #[test]
    fn the_beat_coming_back_is_a_drop() {
        let mut form = Form::new();
        for at in 0..16 {
            beat(&mut form, at, 0.5, true, 0);
        }
        assert_eq!(form.drops, 0.0);
        for at in 16..26 {
            beat(&mut form, at, 0.2, false, 0);
        }
        assert_eq!(form.drops, 0.0);
        beat(&mut form, 26, 0.5, true, 0);
        assert_eq!(form.drops, 1.0);
        assert!(form.drop_age < 0.6, "{}", form.drop_age);
        // And it goes on without being another.
        for at in 27..40 {
            beat(&mut form, at, 0.5, true, 0);
        }
        assert_eq!(form.drops, 1.0);
    }
}
