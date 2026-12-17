//! Streams of songs as people live with them on a computer: songs one
//! after another, paused, talked over and broken into by ads, the volume
//! moved and muted, notification sounds; and where in the stream all of it
//! is. The measures that need more than one song hear these
//! (trials/capture.rs), and who teaches from songs back to back lays them
//! the same way.
//!
//! A `Stream` is laid piece by piece, each joined to what was playing as a
//! list of `Join`s says. `life` draws a whole one, as people live with
//! music (`Life`). Either way comes a `Lived`: the sound; what sounds when,
//! end to end, and the notification sounds and the volume's moves over it;
//! where another song takes over and where one was paused; and where each
//! stretch of each song lies, so that a song's marks can be put where they
//! fall (`Lived::marks`).
//!
//! Talk to measure with and talk to teach with are kept apart (`Who`):
//! code-made voices by their seeds, and real people by who they are
//! (`real_talk`). Recordings that are not listed here may be measured with
//! (`given_talk`), and never teach.

use std::path::{Path, PathBuf};
use std::str::FromStr;

use super::{
    Blocks, Codec, Condition, Ding, Kind, Move, Roll, Span, Squeeze, TEACH_SALT, Voice, clean, code, db, dice, ding,
    gain, level, moves, named, power, rung, scale, talk, to_unit, turned,
};
use crate::audio::band::{self, RATE, Rng};
use crate::audio::changes::{frames, seconds, sounds};
use crate::audio::player;
use crate::library;

/// How far the next song is held down while somebody talks over it, dB, and
/// how long it takes to come back up.
const DUCK: f32 = -12.0;
const BACK_UP: f64 = 0.5;

// ---- how one stretch of music follows another -------------------------------------------

/// What lies between one stretch of music and the next, or happens at that
/// place. `Stream::play` takes a list of them, laid one after another: a
/// pause with a notification sound in it is `[Pause(2.0), Chime,
/// Pause(3.0)]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Join {
    /// Straight on.
    Cut,
    /// So many seconds of silence.
    Gap(f32),
    /// What comes next fades in as what was there fades out, over so many
    /// seconds, at equal power (no longer than half of either).
    Crossfade(f32),
    /// So many seconds of somebody talking.
    TalkBetween(f32),
    /// The same, the last 2-10 s of it (at most half) over what comes next,
    /// which is held 12 dB down until the talk ends.
    TalkOver(f32),
    /// An ad of so many seconds: talk over a loop of music, a jingle at
    /// either end, 3-6 dB louder than the music before it.
    Ad(f32),
    /// The music stopped for so many seconds, to go on after it.
    Pause(f32),
    /// What comes next is taken from so many seconds earlier in its song,
    /// as a player goes back a little when it goes on.
    Resume(f32),
    /// A notification sound at this place.
    Chime,
    /// The player's volume moved at this place: by so many dB, over so many
    /// seconds. (The player's volume is at most full: a stream turned up
    /// begins that much lower.)
    Volume(f32, f32),
}

impl Join {
    /// Of several joins at one place, the one it is told by: what there is
    /// most of between the two songs.
    pub fn foremost(joins: &[Join]) -> Join {
        let weight = |join: &Join| match join {
            Join::Ad(_) => 6,
            Join::TalkOver(_) => 5,
            Join::TalkBetween(_) => 4,
            Join::Crossfade(_) => 3,
            Join::Gap(_) | Join::Pause(_) => 2,
            Join::Resume(_) | Join::Chime | Join::Volume(..) => 1,
            Join::Cut => 0,
        };
        // (The first of those that weigh alike.)
        joins
            .iter()
            .rev()
            .copied()
            .max_by_key(|join| weight(join))
            .unwrap_or(Join::Cut)
    }
}

/// A join as it is written: `cut`, `gap:2`, `fade:6`, `talk:12`,
/// `talkover:12`, `ad:20`, `pause:5`, `resume:7`, `chime` or `volume:-9:0`
/// (these numbers are taken where none are given).
impl FromStr for Join {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let mut words = text.trim().split(':');
        let name = words.next().unwrap_or("").trim();
        let mut number = |otherwise: f32| -> Result<f32, String> {
            match words.next() {
                None => Ok(otherwise),
                Some(word) => word.trim().parse().map_err(|_| format!("{text}: {word} is no number")),
            }
        };
        let join = match name {
            "cut" => Join::Cut,
            "gap" => Join::Gap(number(2.0)?),
            "fade" => Join::Crossfade(number(6.0)?),
            "talk" => Join::TalkBetween(number(12.0)?),
            "talkover" => Join::TalkOver(number(12.0)?),
            "ad" => Join::Ad(number(20.0)?),
            "pause" => Join::Pause(number(5.0)?),
            "resume" => Join::Resume(number(7.0)?),
            "chime" => Join::Chime,
            "volume" => Join::Volume(number(-9.0)?, number(0.0)?),
            _ => {
                return Err(format!(
                    "{name:?} is no join. These are: cut, gap, fade, talk, talkover, ad, pause, resume, chime, volume"
                ));
            }
        };
        match words.next() {
            None => Ok(join),
            Some(_) => Err(format!("{text}: too many numbers")),
        }
    }
}

/// Joins as they are written one after another: `pause:2+chime+pause:3`.
pub fn joins(text: &str) -> Result<Vec<Join>, String> {
    text.split('+').map(Join::from_str).collect()
}

// ---- where everything in a stream is ------------------------------------------------------

/// Where another song takes over, seconds into the stream.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    /// From when the other song sounds.
    pub from: f64,
    /// The moment the change is counted from: the middle of a crossfade,
    /// or else where the other song begins (under whoever talks over it).
    pub at: f64,
    /// From when it sounds alone: the crossfade, or the talk over it, ended.
    pub clear: f64,
    /// Which song it is, and what lay between.
    pub song: usize,
    pub how: Join,
}

/// Where a song stopped and went on, or went on from another place in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pause {
    pub song: usize,
    /// When it stopped, and when it went on, seconds into the stream.
    pub at: f64,
    pub until: f64,
    /// Where in the song it stopped, and from where it went on, seconds.
    pub left: f64,
    pub taken: f64,
}

/// Where a stretch of a song lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub song: usize,
    /// Seconds into the stream, into the song, and how many.
    pub at: f64,
    pub from: f64,
    pub long: f64,
}

/// A stream of songs, and where everything in it is.
#[derive(Clone, Debug)]
pub struct Lived {
    /// Stereo, at `RATE`.
    pub audio: Vec<f32>,
    /// What sounds when, end to end: music, talk, ads and silence.
    pub spans: Vec<Span>,
    /// What lies over that: notification sounds, and the volume's moves.
    pub over: Vec<Span>,
    pub changes: Vec<Change>,
    pub pauses: Vec<Pause>,
    pub placed: Vec<Placed>,
}

impl Lived {
    /// A song's marks (seconds into it) where they fall in the stream.
    /// What is heard twice, where a song went on from a little earlier, is
    /// marked twice.
    pub fn marks(&self, song: usize, marks: &[f64]) -> Vec<f64> {
        let mut out: Vec<f64> = self
            .placed
            .iter()
            .filter(|p| p.song == song)
            .flat_map(|p| {
                marks
                    .iter()
                    .filter(|&&m| m >= p.from && m < p.from + p.long)
                    .map(|m| p.at + (m - p.from))
            })
            .collect();
        out.sort_by(f64::total_cmp);
        out
    }

    /// The same stream as a microphone hears it: its silence is the room's
    /// own noise.
    pub fn in_a_room(&mut self) {
        for span in &mut self.spans {
            if span.kind == Kind::Silence {
                span.kind = Kind::Room;
            }
        }
    }
}

// ---- who talks --------------------------------------------------------------------------------

/// Whose code-made voices talk: the half of them choices are made on, the
/// half held back (with formants outside the chosen half's range), or
/// voices to teach with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Who {
    Chosen,
    Held,
    ToTeach,
}

impl Who {
    /// One of their voices. (Those to teach with lie in the chosen half's
    /// range, from dice of their own: the held voices lie outside what is
    /// taught, too.)
    pub fn voice(self, seed: u64) -> Voice {
        Voice::of(match self {
            Who::Chosen => 2 * (seed >> 1),
            Who::Held => 2 * (seed >> 1) + 1,
            Who::ToTeach => 2 * ((seed ^ TEACH_SALT) >> 1),
        })
    }

    fn salt(self) -> u64 {
        if self == Who::ToTeach { TEACH_SALT } else { 0 }
    }
}

// ---- laying a stream -------------------------------------------------------------------------

/// Music laid piece by piece into a stream.
pub struct Stream<'a> {
    left: Vec<f32>,
    right: Vec<f32>,
    spans: Vec<Span>,
    over: Vec<Span>,
    changes: Vec<Change>,
    pauses: Vec<Pause>,
    placed: Vec<Placed>,
    /// The volume's moves: when, by how many dB, over how many seconds.
    moved: Vec<(f64, f32, f64)>,
    /// When notification sounds are asked for.
    rung: Vec<f64>,
    /// When the player is muted, and until when.
    muted: Vec<(f64, f64)>,
    who: Who,
    /// Recordings of people talking, who talk in place of code-made voices.
    people: &'a [Vec<f32>],
    codec: Option<Codec>,
    rng: Rng,
    /// How loud the last piece of music is, dB; and of all of it the sum of
    /// its power, and how much of it there is.
    loud: f32,
    all: (f64, usize),
}

impl<'a> Stream<'a> {
    /// An empty stream, its dice rolled for `seed`, in which one of `who`'s
    /// voices talks wherever somebody does.
    pub fn new(who: Who, seed: u64) -> Self {
        Self {
            left: Vec::new(),
            right: Vec::new(),
            spans: Vec::new(),
            over: Vec::new(),
            changes: Vec::new(),
            pauses: Vec::new(),
            placed: Vec::new(),
            moved: Vec::new(),
            rung: Vec::new(),
            muted: Vec::new(),
            who,
            people: &[],
            codec: None,
            rng: dice("stream", "", seed, who.salt()),
            loud: 0.0,
            all: (0.0, 0),
        }
    }

    /// With its talk and its ads streamed through `codec`. (The songs are
    /// laid as they are given.)
    pub fn coded(mut self, codec: Option<Codec>) -> Self {
        self.codec = codec;
        self
    }

    /// With these recordings of people (one channel, at `RATE`) talking in
    /// place of code-made voices, if there are any.
    pub fn said_by(mut self, people: &'a [Vec<f32>]) -> Self {
        assert!(
            people.iter().all(|one| !one.is_empty()),
            "a recording with nothing in it"
        );
        self.people = people;
        self
    }

    /// How long it is so far, seconds.
    pub fn now(&self) -> f64 {
        seconds(self.left.len())
    }

    /// Lays what sounds from `from` (seconds) to the end of the stream as
    /// `kind`, or as more of what was laid last if that is the same.
    fn name(&mut self, from: f64, kind: Kind) {
        let to = self.now();
        match self.spans.last_mut() {
            Some(last) if last.kind == kind && last.to == from => last.to = to,
            _ if to > from => self.spans.push(Span { from, to, kind }),
            _ => {}
        }
    }

    fn silence(&mut self, long: f32) {
        let from = self.now();
        let to = self.left.len() + frames(long.max(0.0) as f64);
        self.left.resize(to, 0.0);
        self.right.resize(to, 0.0);
        self.name(from, Kind::Silence);
    }

    fn lay(&mut self, sound: &[f32], kind: Kind) {
        let from = self.now();
        self.left.extend_from_slice(sound);
        self.right.extend_from_slice(sound);
        self.name(from, kind);
    }

    /// A sound brought to `to` dB as a broadcaster does, its peaks held
    /// under full scale, with no click at either end, and streamed.
    fn broadcast(&self, sound: &mut [f32], to: f32) {
        let limit = Squeeze {
            threshold: -4.0,
            ratio: 20.0,
            attack: 0.001,
            release: 0.05,
        };
        // (Twice: the limiter takes a little of the level.)
        for _ in 0..2 {
            let now = level(sound);
            if now < -200.0 {
                return;
            }
            scale(sound, gain(to - now));
            let mut one = [sound.to_vec()];
            limit.run(&mut one, RATE);
            sound.copy_from_slice(&one[0]);
        }
        let edge = frames(0.005).min(sound.len() / 2);
        let last = sound.len();
        for i in 0..edge {
            let g = i as f32 / edge as f32;
            sound[i] *= g;
            sound[last - 1 - i] *= g;
        }
        for v in sound.iter_mut() {
            *v = v.clamp(-1.0, 1.0);
        }
        if let Some(codec) = &self.codec {
            code(sound, RATE, codec);
        }
    }

    /// `long` seconds of somebody talking: one of the code-made voices, or
    /// the recordings, one after another, each from a place drawn in it.
    fn said(&mut self, long: f32) -> Vec<f32> {
        if self.people.is_empty() {
            let voice = self.who.voice(self.rng.next() as u64);
            return talk(long, &voice, RATE, self.rng.next() as u64).audio;
        }
        let n = frames(long as f64);
        let mut said = Vec::with_capacity(n);
        while said.len() < n {
            let one = &self.people[self.rng.below(self.people.len())];
            let more = (n - said.len()).min(one.len());
            let from = self.rng.below(one.len() - more + 1);
            said.extend_from_slice(&one[from..from + more]);
        }
        said
    }

    /// Somebody talking for `long` seconds, within 3 dB of as loud as the
    /// music beside it.
    fn talker(&mut self, long: f32, beside: f32) -> Vec<f32> {
        let mut said = self.said(long);
        let to = beside + self.rng.within(-3.0, 3.0);
        self.broadcast(&mut said, to);
        said
    }

    /// An ad (see `ad`) over one of the band's songs (band.rs), 3-6 dB
    /// louder than the music beside it.
    fn advert(&mut self, long: f32, beside: f32) -> Vec<f32> {
        let said = self.said((long - AD_TALK).max(0.5));
        let song = band::song(band::SONGS[self.rng.below(band::SONGS.len())]).audio;
        let middle: Vec<f32> = song.as_chunks::<2>().0.iter().map(|[l, r]| 0.5 * (l + r)).collect();
        let mut sound = ad(&said, &middle, long, &mut self.rng);
        let to = beside + self.rng.within(3.0, 6.0);
        self.broadcast(&mut sound, to);
        sound
    }

    /// Plays `music` (stereo, at `RATE`), a recording of song `song`, from
    /// one frame of it to another: next, after what `joins` lay between.
    pub fn play(&mut self, song: usize, music: &[f32], from: usize, to: usize, joins: &[Join]) {
        let to = to.min(music.len() / 2);
        let mut from = from.min(to);
        let loud = level(&music[2 * from..2 * to]);
        // (Talk is as loud as the music before it, or as what comes next
        // where it is the first.)
        let beside = if self.placed.is_empty() { loud } else { self.loud }.max(-40.0);
        let stopped = self.now();
        let left = self.placed.last().map(|p| (p.song, p.from + p.long));
        let (mut fade, mut said) = (0, Vec::new());
        for &join in joins {
            match join {
                Join::Cut => {}
                Join::Gap(long) | Join::Pause(long) => self.silence(long),
                Join::Crossfade(long) => fade = frames(long as f64),
                Join::TalkBetween(long) => {
                    let talk = self.talker(long, beside);
                    self.lay(&talk, Kind::Talk);
                }
                Join::TalkOver(long) => {
                    let mut talk = self.talker(long, beside);
                    let over = frames(self.rng.within(2.0, 10.0).min(0.5 * long) as f64);
                    said = talk.split_off(talk.len() - over.min(talk.len()).min(to - from));
                    self.lay(&talk, Kind::Talk);
                }
                Join::Ad(long) => {
                    let ad = self.advert(long, beside);
                    self.lay(&ad, Kind::Ad);
                }
                Join::Resume(back) => from = from.saturating_sub(frames(back as f64)),
                Join::Chime => self.rung.push(self.now()),
                Join::Volume(by, ramp) => self.moved.push((self.now(), by, ramp as f64)),
            }
        }
        let piece = music[2 * from..2 * to].as_chunks::<2>().0;
        if piece.is_empty() {
            return;
        }
        // Into what was laid last, if it fades in.
        let under = self.spans.last().map_or(0.0, |s| s.to - s.from);
        let fade = fade.min(frames(under / 2.0)).min(piece.len() / 2);
        let start = self.left.len() - fade;
        for (i, [l, r]) in piece.iter().take(fade).enumerate() {
            let turn = i as f32 / fade as f32 * std::f32::consts::FRAC_PI_2;
            let (out, into) = (turn.cos(), turn.sin());
            self.left[start + i] = self.left[start + i] * out + l * into;
            self.right[start + i] = self.right[start + i] * out + r * into;
        }
        self.left.extend(piece[fade..].iter().map(|[l, _]| *l));
        self.right.extend(piece[fade..].iter().map(|[_, r]| *r));
        // Held down under whoever still talks, and up again after.
        let talked = said.len();
        if talked > 0 {
            let up = frames(BACK_UP).max(1);
            for (i, (l, r)) in self.left[start..].iter_mut().zip(&mut self.right[start..]).enumerate() {
                let down = match i.checked_sub(talked) {
                    None => gain(DUCK),
                    Some(since) if since < up => gain(DUCK * (1.0 - since as f32 / up as f32)),
                    Some(_) => break,
                };
                let talk = if i < talked { said[i] } else { 0.0 };
                (*l, *r) = (*l * down + talk, *r * down + talk);
            }
        }
        // What sounds when, the two songs of a crossfade parted at its
        // middle.
        let at = seconds(start);
        let (middle, clear) = (seconds(start + fade / 2), seconds(start + fade.max(talked)));
        if fade > 0
            && let Some(last) = self.spans.last_mut()
        {
            last.to = middle;
        }
        if talked > 0 {
            let end = self.now();
            self.spans.push(Span {
                from: at,
                to: clear,
                kind: Kind::TalkOver(song),
            });
            if end > clear {
                self.spans.push(Span {
                    from: clear,
                    to: end,
                    kind: Kind::Music(song),
                });
            }
        } else {
            self.name(middle, Kind::Music(song));
        }
        let taken = seconds(from);
        match left {
            None => {}
            Some((before, left)) if before == song => {
                // (Nothing but a notification sound or a move of the volume
                // between: the music has gone straight on.)
                if at != stopped || (taken - left).abs() > 0.5 / RATE as f64 {
                    self.pauses.push(Pause {
                        song,
                        at: stopped,
                        until: at,
                        left,
                        taken,
                    });
                }
            }
            Some(_) => self.changes.push(Change {
                from: at,
                at: middle,
                clear,
                song,
                how: Join::foremost(joins),
            }),
        }
        self.placed.push(Placed {
            song,
            at,
            from: taken,
            long: seconds(piece.len()),
        });
        self.loud = loud;
        self.all.0 += power(&music[2 * from..2 * to]) * piece.len() as f64;
        self.all.1 += piece.len();
    }

    /// What happens on the computer all through the stream as it is now, as
    /// `life` has it: the volume moved, the player muted, notification
    /// sounds (in music and between it).
    pub fn live_through(&mut self, life: &Life) {
        let long = self.now();
        let after = |mean: f32, rng: &mut Rng| rng.within(0.5 * mean, 1.5 * mean) as f64;
        if life.volume > 0.0 {
            let (first, every) = ((0.1 * life.volume, life.volume), (0.5 * life.volume, 1.5 * life.volume));
            let moves = moves(long, first, every, &mut self.rng);
            self.moved.extend(moves.iter().map(|m| (m.at, m.to - m.from, m.ramp)));
        }
        if life.mutes > 0.0 {
            let mut t = self.rng.within(0.1 * life.mutes, life.mutes) as f64;
            while t < long {
                let lasts = self.rng.within(1.0, 5.0) as f64;
                // (Muted while music plays: if none does just then, at the
                // next that does for long enough.)
                let free = self.spans.iter().find_map(|s| {
                    let at = t.max(s.from + 1.0);
                    (matches!(s.kind, Kind::Music(_)) && at + lasts + 1.0 < s.to).then_some(at)
                });
                let Some(at) = free else { break };
                let at = frames(at);
                self.muted.push((seconds(at), seconds(at + frames(lasts))));
                t = seconds(at) + lasts + after(life.mutes, &mut self.rng);
            }
        }
        if life.dings > 0.0 {
            let mut t = self.rng.within(0.1 * life.dings, life.dings) as f64;
            while t < long {
                self.rung.push(t);
                t += after(life.dings, &mut self.rng);
            }
        }
    }

    /// The stream, all laid.
    pub fn done(mut self) -> Lived {
        // The volume, at most full: where it was turned up, it was down.
        self.moved.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut now, mut top) = (0.0f32, 0.0f32);
        for &(_, by, _) in &self.moved {
            now += by;
            top = top.max(now);
        }
        now = -top;
        let mut turns = Vec::with_capacity(self.moved.len());
        for &(at, by, ramp) in &self.moved {
            turns.push(Move {
                at,
                ramp,
                from: now,
                to: now + by,
            });
            now += by;
        }
        turned(&mut self.left, RATE, &turns);
        turned(&mut self.right, RATE, &turns);
        self.over.extend(turns.iter().map(Move::span));
        for &(from, to) in &self.muted {
            let (a, b, edge) = (
                (from * RATE as f64).round() as usize,
                (to * RATE as f64).round() as usize,
                frames(0.005),
            );
            for x in [&mut self.left, &mut self.right] {
                for i in 0..edge {
                    let g = i as f32 / edge as f32;
                    x[a - 1 - i] *= g;
                    x[b + i] *= g;
                }
                x[a..b].fill(0.0);
            }
            // (The music goes on under it: what sounds is parted there.)
            if let Some(i) = self.spans.iter().position(|s| s.from < from && to < s.to) {
                let whole = self.spans[i];
                let kind = Kind::Muted;
                self.spans.splice(
                    i..=i,
                    [
                        Span { to: from, ..whole },
                        Span { from, to, kind },
                        Span { from: to, ..whole },
                    ],
                );
            }
        }
        // (The computer's own sounds do not pass through the player.)
        self.rung.sort_by(f64::total_cmp);
        let loud = db(self.all.0 / self.all.1.max(1) as f64);
        for &t in &self.rung {
            let kind = [Ding::Chime2, Ding::Chime3, Ding::Click, Ding::Whoosh][self.rng.below(4)];
            let rang = rung(&mut self.left, &mut self.right, RATE, t, kind, loud, &mut self.rng);
            self.over.push(rang);
        }
        self.over.sort_by(|a, b| a.from.total_cmp(&b.from));
        let right = std::mem::take(&mut self.right);
        let mut audio = Vec::with_capacity(2 * right.len());
        audio.extend(self.left.iter().zip(&right).flat_map(|(l, r)| [*l, *r]));
        Lived {
            audio,
            spans: self.spans,
            over: self.over,
            changes: self.changes,
            pauses: self.pauses,
            placed: self.placed,
        }
    }
}

/// How much of an ad is its jingles, seconds: the talk lasts the rest.
pub const AD_TALK: f32 = 1.8;

/// An ad of `long` seconds (one channel, at `RATE`, its level for who plays
/// it to set): `said` over a loop of `bed` 12 dB under it, from 8 s into
/// the bed (4-8 s of it), with a jingle at either end.
pub(in crate::audio) fn ad(said: &[f32], bed: &[f32], long: f32, rng: &mut Rng) -> Vec<f32> {
    let n = frames(long as f64);
    let (start, end) = (frames(0.8), frames(1.0));
    let mut sound = said.to_vec();
    to_unit(&mut sound);
    sound.splice(0..0, std::iter::repeat_n(0.0, start));
    sound.resize(n, 0.0);
    let each = frames(rng.within(4.0, 8.0) as f64).min(bed.len());
    let intro = frames(8.0).min(bed.len() - each);
    let first = intro + rng.below(bed.len() - each - intro + 1);
    let mut bed = bed[first..first + each].to_vec();
    to_unit(&mut bed);
    for (v, b) in sound.iter_mut().zip(bed.iter().cycle()) {
        *v += gain(-12.0) * b;
    }
    for at in [0, start / 2, n.saturating_sub(end)] {
        let mut jingle = ding(Ding::Chime3, RATE, rng.next() as u64);
        to_unit(&mut jingle);
        for (v, j) in sound[at.min(n)..].iter_mut().zip(&jingle) {
            *v += gain(-2.0) * j;
        }
    }
    sound
}

// ---- life -------------------------------------------------------------------------------------

/// How people live with music on a computer: how one song gives way to the
/// next, and how often things happen while it plays.
#[derive(Clone, Copy, Debug)]
pub struct Life<'a> {
    /// Of the ways one song gives way to the next, how often each comes
    /// against the others: straight on or nearly (a gap of at most a
    /// quarter of a second), a gap of 0.3-4 s, a crossfade of 1-12 s, talk
    /// of 5-60 s (half of it running over the next song), an ad of 15-30 s,
    /// a silence of 20-60 s.
    pub ways: [f32; 6],
    /// Seconds of music between pauses, on average (0: none). Half of them
    /// last 0.5-5 s, three in ten 5-30 s, two in ten 30-120 s; one in ten
    /// goes on 5-10 s before where it stopped.
    pub pauses: f32,
    /// Of the pauses and the silences of 2 s or more, the share with a
    /// notification sound in them.
    pub chimed: f32,
    /// Seconds between the player's being muted for 1-5 s, between moves of
    /// its volume, and between notification sounds, on average (0: none).
    pub mutes: f32,
    pub volume: f32,
    pub dings: f32,
    /// What the songs and the talk are streamed through.
    pub codec: Option<Codec>,
    /// Whose voices talk, or the recordings of people who do (if there are
    /// any).
    pub who: Who,
    pub people: &'a [Vec<f32>],
}

impl Life<'static> {
    /// As it is lived (an estimate, not a survey): a pause every quarter of
    /// an hour, a mute every half hour, the volume moved and a notification
    /// sound every three minutes.
    pub const LIVED: Self = Self {
        ways: [45.0, 25.0, 15.0, 10.0, 5.0, 0.0],
        pauses: 900.0,
        chimed: 0.0,
        mutes: 1800.0,
        volume: 180.0,
        dings: 180.0,
        codec: Some(Codec::STREAMED),
        who: Who::Chosen,
        people: &[],
    };

    /// The same things far more often, each as often as the others: to
    /// measure what comes of each on more than a few of them.
    pub const OFTEN: Self = Self {
        ways: [1.0; 6],
        pauses: 75.0,
        chimed: 0.3,
        mutes: 150.0,
        volume: 60.0,
        dings: 60.0,
        ..Self::LIVED
    };
}

impl Life<'_> {
    /// How one song gives way to the next.
    fn way(&self, rng: &mut Rng) -> Vec<Join> {
        let mut left = rng.unit() * self.ways.iter().sum::<f32>();
        let way = self
            .ways
            .iter()
            .position(|share| {
                left -= share;
                left < 0.0
            })
            .unwrap_or(0);
        match way {
            0 => vec![Join::Gap(rng.within(0.0, 0.25))],
            1 => self.quiet(Join::Gap, rng.within(0.3, 4.0), rng),
            2 => vec![Join::Crossfade(rng.within(1.0, 12.0))],
            3 if rng.chance(0.5) => vec![Join::TalkOver(rng.within(5.0, 60.0))],
            3 => vec![Join::TalkBetween(rng.within(5.0, 60.0))],
            4 => vec![Join::Ad(rng.within(15.0, 30.0))],
            _ => self.quiet(Join::Gap, rng.within(20.0, 60.0), rng),
        }
    }

    /// How long a song is paused, and from where it goes on.
    fn pause(&self, rng: &mut Rng) -> Vec<Join> {
        let u = rng.unit();
        let long = if u < 0.5 {
            rng.within(0.5, 5.0)
        } else if u < 0.8 {
            rng.within(5.0, 30.0)
        } else {
            rng.within(30.0, 120.0)
        };
        let mut joins = self.quiet(Join::Pause, long, rng);
        if rng.chance(0.1) {
            joins.push(Join::Resume(rng.within(5.0, 10.0)));
        }
        joins
    }

    /// A silence of `long` seconds, now and then with a notification sound
    /// somewhere in its middle.
    fn quiet(&self, kind: fn(f32) -> Join, long: f32, rng: &mut Rng) -> Vec<Join> {
        if long < 2.0 || !rng.chance(self.chimed) {
            return vec![kind(long)];
        }
        let first = rng.within(0.3, 0.6) * long;
        vec![kind(first), Join::Chime, kind(long - first)]
    }
}

/// Songs one after another as people live with them: those of `order`, each
/// as `song` gives it (stereo, at `RATE`; `None` for one that cannot be
/// read), from its first sound to its last.
pub fn life(order: &[usize], mut song: impl FnMut(usize) -> Option<Vec<f32>>, life: &Life, seed: u64) -> Lived {
    let mut stream = Stream::new(life.who, seed).coded(life.codec).said_by(life.people);
    let mut rng = dice("life", "joins", seed, life.who.salt());
    // (A pause falls no nearer than this to a song's beginning or end.)
    const CLEAR: f64 = 5.0;
    let after = |rng: &mut Rng, first: bool| -> f64 {
        let mean = life.pauses;
        if mean <= 0.0 {
            f64::INFINITY
        } else {
            rng.within(if first { 0.0 } else { 0.5 * mean }, 1.5 * mean) as f64
        }
    };
    let mut due = after(&mut rng, true);
    for &which in order {
        let Some(mut music) = song(which) else { continue };
        let (first, last) = sounds(&music);
        if last < first + frames(2.0 * CLEAR) {
            continue;
        }
        if let Some(codec) = &life.codec {
            streamed(&mut music, codec);
        }
        let mut joins = if stream.placed.is_empty() {
            Vec::new()
        } else {
            life.way(&mut rng)
        };
        let mut at = first;
        loop {
            let rest = seconds(last - at);
            let stops = due.max(CLEAR);
            if stops + CLEAR > rest {
                stream.play(which, &music, at, last, &joins);
                due = (due - rest).max(0.0);
                break;
            }
            let to = at + frames(stops);
            stream.play(which, &music, at, to, &joins);
            (joins, at) = (life.pause(&mut rng), to);
            due = after(&mut rng, false);
        }
    }
    stream.live_through(life);
    stream.done()
}

/// Music (stereo, at `RATE`) as it comes out of `codec`.
pub fn streamed(music: &mut [f32], codec: &Codec) {
    let (mut left, mut right): (Vec<f32>, Vec<f32>) = music.as_chunks::<2>().0.iter().map(|&[l, r]| (l, r)).unzip();
    code(&mut left, RATE, codec);
    code(&mut right, RATE, codec);
    for (frame, (l, r)) in music.as_chunks_mut::<2>().0.iter_mut().zip(left.iter().zip(&right)) {
        *frame = [*l, *r];
    }
}

/// What a life stream is heard through, by name, for the stream seeded
/// `seed`: `life` is system audio, handed over as `system` is (half the
/// streams at 44.1 kHz, half at 48; what happens on the computer, and the
/// codec, are the stream's own); `life@<condition>` is the same stream
/// through a microphone, as a named condition has it.
pub fn lived_through(name: &str, seed: u64) -> Option<Condition> {
    match name.split_once('@') {
        None if name == "life" => {
            let mut c = Condition {
                name: name.into(),
                deliver: named("system")?.deliver,
                ..clean()
            };
            debug_assert!(c.deliver.stall && c.deliver.blocks == Blocks::Drawn);
            c.deliver.rate = if seed.is_multiple_of(2) { 48_000 } else { 44_100 };
            Some(c)
        }
        Some(("life", through)) => named(through).filter(|c| c.mic.is_some()),
        _ => None,
    }
}

// ---- people talking -----------------------------------------------------------------------------

/// A recording of people talking: what it is called, where it is, how far
/// into it they talk, seconds (the music of the show comes after), and
/// which half of that is meant, where not all of it is.
pub struct Take {
    pub name: String,
    pub path: PathBuf,
    pub until: f64,
    pub half: Option<Who>,
}

/// Where the sets that may teach are (`BUTTERCANDY_TEACH`, or
/// `~/buttercandy-teach`).
pub fn teaching_sets() -> PathBuf {
    match std::env::var_os("BUTTERCANDY_TEACH") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("buttercandy-teach"),
    }
}

/// VocalSet's singers saying their words instead of singing them (Wilkins,
/// Seetharaman, Wahl and Pardo, 2018), and interviews from the Free Music
/// Archive (by their numbers there), apart: those of them that are on this
/// machine.
fn takes(singers: &[&str], interviews: &[(u32, f64)]) -> [Vec<Take>; 2] {
    let root = teaching_sets();
    let [mut found, mut talks] = [const { Vec::new() }; 2];
    for singer in singers {
        let dir = root.join("vocalset/audio/FULL").join(singer).join("excerpts/spoken");
        let mut said: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| path.extension().is_some_and(|e| e == "wav"))
            .collect();
        said.sort();
        found.extend(said.into_iter().map(|path| Take {
            name: format!("VocalSet {singer}"),
            path,
            until: f64::INFINITY,
            half: None,
        }));
    }
    for &(id, until) in interviews {
        let path = root.join(format!("fma/audio/{:03}/{id:06}.mp3", id / 1000));
        if path.exists() {
            talks.push(Take {
                name: format!("FMA {id}"),
                path,
                until,
                half: None,
            });
        }
    }
    [found, talks]
}

/// Who of them is heard where: VocalSet's five test singers and the six
/// interviews measure and never teach, and some of each are held back; its
/// fifteen other singers may teach. No interview may: the recordings name a
/// stricter licence than the archive lists them under. (The nets there were
/// before that was seen, by 2026-12-15, were taught on the interviews all
/// the same, among thousands of songs: what one of those makes of them may
/// flatter it.) With each interview, how far into it people talk.
type People = (&'static [&'static str], &'static [(u32, f64)]);
const ALL: f64 = f64::INFINITY;
const CHOSEN_PEOPLE: People = (
    &["female2", "male3", "male10"],
    &[(3350, ALL), (3940, ALL), (4154, ALL)],
);
const HELD_PEOPLE: People = (&["female8", "male5"], &[(3865, ALL), (3960, ALL), (3990, 690.0)]);
const PEOPLE_TO_TEACH: People = (
    &[
        "female1", "female3", "female4", "female5", "female6", "female7", "female9", "male1", "male2", "male4",
        "male6", "male7", "male8", "male9", "male11",
    ],
    &[],
);

/// Real people talking, to measure with (or to teach on), as many of their
/// recordings as are on this machine: singers, and interviews.
pub fn real_talk(who: Who) -> [Vec<Take>; 2] {
    let (singers, interviews) = match who {
        Who::Chosen => CHOSEN_PEOPLE,
        Who::Held => HELD_PEOPLE,
        Who::ToTeach => PEOPLE_TO_TEACH,
    };
    takes(singers, interviews)
}

/// Talk from outside the lists above, to measure with: every recording in
/// the folder `BUTTERCANDY_SPEECH` names, if it names one. Of each, the first
/// half is the chosen half's and the rest the held one's, so both hear the
/// same people. None of it may teach, whatever it is.
pub fn given_talk(who: Who) -> Option<Vec<Take>> {
    let dir = std::env::var_os("BUTTERCANDY_SPEECH").filter(|dir| !dir.is_empty())?;
    Some(talk_in(Path::new(&dir), who))
}

fn talk_in(dir: &Path, who: Who) -> Vec<Take> {
    assert!(who != Who::ToTeach, "what BUTTERCANDY_SPEECH names only measures");
    let found = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("BUTTERCANDY_SPEECH={}: {e}", dir.display()));
    let mut found: Vec<PathBuf> = found.filter_map(|entry| Some(entry.ok()?.path())).collect();
    found.retain(|path| library::is_audio(path));
    found.sort();
    assert!(
        !found.is_empty(),
        "BUTTERCANDY_SPEECH={}: nobody talks there",
        dir.display()
    );
    let takes = found.into_iter().enumerate().map(|(i, path)| Take {
        name: format!("given talk {}", i + 1),
        path,
        until: f64::INFINITY,
        half: Some(who),
    });
    takes.collect()
}

/// What is said in a recording: one channel, at `RATE`, from its first
/// sound to its last (or the half of that which is meant).
pub fn said_in(take: &Take) -> Vec<f32> {
    let mut audio = player::decode(&take.path, RATE).unwrap_or_else(|e| panic!("{}: {e}", take.path.display()));
    if take.until < seconds(audio.len() / 2) {
        audio.truncate(2 * frames(take.until));
    }
    let (mut first, mut last) = sounds(&audio);
    let middle = first + (last - first) / 2;
    match take.half {
        None => {}
        Some(Who::Held) => first = middle,
        Some(_) => last = middle,
    }
    audio.as_chunks::<2>().0[first..last]
        .iter()
        .map(|[l, r]| 0.5 * (l + r))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::teach;

    /// A song no other is like anywhere: noise, about 16 dB under full
    /// scale.
    fn noise(long: f64, seed: u32) -> Vec<f32> {
        let mut rng = Rng(0x1234_5678 ^ (seed + 1).wrapping_mul(0x9e37_79b9));
        (0..2 * frames(long)).map(|_| rng.within(-0.2, 0.2)).collect()
    }

    /// The stream from one time to another (seconds).
    fn between(lived: &Lived, from: f64, to: f64) -> &[f32] {
        let at = |t: f64| 2 * (t * RATE as f64).round() as usize;
        &lived.audio[at(from)..at(to).min(lived.audio.len())]
    }

    fn kinds(lived: &Lived) -> Vec<Kind> {
        lived.spans.iter().map(|s| s.kind).collect()
    }

    /// Everything that can be wrong with where a stream says things are.
    fn check(lived: &Lived) {
        let long = seconds(lived.audio.len() / 2);
        assert_eq!(lived.spans[0].from, 0.0);
        assert_eq!(lived.spans.last().unwrap().to, long);
        for pair in lived.spans.windows(2) {
            assert_eq!(pair[0].to, pair[1].from, "{pair:?}");
            assert_ne!(pair[0].kind, pair[1].kind, "{pair:?}");
        }
        assert!(lived.spans.iter().all(|s| s.to > s.from));
        let opens = |t: f64, song: usize| {
            lived
                .spans
                .iter()
                .any(|s| s.from == t && (s.kind == Kind::Music(song) || s.kind == Kind::TalkOver(song)))
        };
        for c in &lived.changes {
            assert!(opens(c.at, c.song), "{c:?}");
            assert!(c.from <= c.at && c.from < long && c.clear >= c.from, "{c:?}");
        }
        for p in &lived.pauses {
            assert!(p.until >= p.at && p.taken <= p.left + 1e-9, "{p:?}");
            assert!(p.until == p.at || opens(p.until, p.song), "{p:?}");
        }
        for o in &lived.over {
            assert!(
                matches!(o.kind, Kind::Ding | Kind::Volume { .. }) && o.from < long,
                "{o:?}"
            );
        }
        // Nothing sounds in a silence but a notification.
        for s in lived
            .spans
            .iter()
            .filter(|s| matches!(s.kind, Kind::Silence | Kind::Muted))
        {
            let rung = |t: f64| {
                lived
                    .over
                    .iter()
                    .any(|o| o.kind == Kind::Ding && t >= o.from - 0.001 && t <= o.to + 0.001)
            };
            for (i, v) in between(lived, s.from, s.to).iter().enumerate() {
                assert!(
                    *v == 0.0 || rung(s.from + seconds(i / 2)),
                    "{s:?}: {v} at {}",
                    seconds(i / 2)
                );
            }
        }
    }

    #[test]
    fn songs_lie_where_the_stream_says() {
        let songs = [noise(14.0, 0), noise(16.0, 1), noise(15.0, 2)];
        let mut stream = Stream::new(Who::Chosen, 3);
        let all = |song: &Vec<f32>| song.len() / 2;
        stream.play(0, &songs[0], 480, frames(8.0), &[]);
        // Paused, with a notification sound, and gone on with from where it
        // stopped; and again, from two seconds earlier.
        stream.play(
            0,
            &songs[0],
            frames(8.0),
            frames(11.0),
            &joins("pause:1.5+chime+pause:2").unwrap(),
        );
        stream.play(
            0,
            &songs[0],
            frames(11.0),
            all(&songs[0]),
            &[Join::Pause(0.7), Join::Resume(2.0)],
        );
        stream.play(1, &songs[1], 0, all(&songs[1]), &[Join::Gap(1.25)]);
        stream.play(2, &songs[2], 96, all(&songs[2]), &[Join::TalkBetween(4.0)]);
        stream.play(0, &songs[0], 0, all(&songs[0]), &[Join::Ad(9.0)]);
        stream.play(1, &songs[1], 0, all(&songs[1]), &[Join::Cut]);
        let lived = stream.done();
        check(&lived);
        for p in &lived.placed {
            let song = &songs[p.song];
            let (from, n) = ((p.from * RATE as f64).round() as usize, frames(p.long + 1e-6));
            assert!(
                between(&lived, p.at, p.at + p.long) == &song[2 * from..2 * (from + n)],
                "{p:?}"
            );
        }
        let (music, quiet) = (Kind::Music, Kind::Silence);
        assert_eq!(
            kinds(&lived),
            [
                music(0),
                quiet,
                music(0),
                quiet,
                music(0),
                quiet,
                music(1),
                Kind::Talk,
                music(2),
                Kind::Ad,
                music(0),
                music(1)
            ]
        );
        let near = |a: f64, b: f64| (a - b).abs() < 1.5 / RATE as f64;
        assert_eq!(lived.pauses.len(), 2);
        let [first, second] = [lived.pauses[0], lived.pauses[1]];
        assert!(near(first.until - first.at, 3.5) && near(first.left, 8.0) && near(first.taken, 8.0));
        assert!(near(second.until - second.at, 0.7) && near(second.left, 11.0) && near(second.taken, 9.0));
        let how: Vec<(usize, Join)> = lived.changes.iter().map(|c| (c.song, c.how)).collect();
        assert_eq!(
            how,
            [
                (1, Join::Gap(1.25)),
                (2, Join::TalkBetween(4.0)),
                (0, Join::Ad(9.0)),
                (1, Join::Cut)
            ]
        );
        // The notification is rung in the first pause.
        let [ding] = lived.over[..] else {
            panic!("{:?}", lived.over)
        };
        assert!(ding.kind == Kind::Ding && near(ding.from, first.at + 1.5), "{ding:?}");
        // What was heard twice is marked twice, and nothing else.
        let marks = lived.marks(0, &[5.0, 10.0, 12.0]);
        let first = 5.0 - 0.01;
        let second = lived.pauses[1].until;
        assert_eq!(marks.len(), 2 + 2 + 3 - 1 + 1, "{marks:?}");
        assert!(near(marks[0], first), "{marks:?}");
        assert!(marks.iter().any(|&m| near(m, second + 1.0)), "{marks:?}");
        assert!(marks.iter().any(|&m| near(m, second + 3.0)), "{marks:?}");
    }

    #[test]
    fn one_song_fades_into_another_or_is_talked_over() {
        let songs = [noise(20.0, 7), noise(20.0, 8)];
        let all = frames(20.0);
        let loud = level(&songs[0]);
        // A fade keeps the music as loud as it was.
        let mut stream = Stream::new(Who::Chosen, 1);
        stream.play(0, &songs[0], 0, all, &[]);
        stream.play(1, &songs[1], 0, all, &[Join::Crossfade(6.0)]);
        let lived = stream.done();
        check(&lived);
        let [c] = lived.changes[..] else {
            panic!("{:?}", lived.changes)
        };
        assert_eq!((c.from, c.at, c.clear), (14.0, 17.0, 20.0));
        assert_eq!(lived.audio.len(), 2 * frames(34.0));
        for t in [14.0, 15.5, 17.0, 18.5] {
            let there = level(between(&lived, t, t + 1.5));
            assert!((there - loud).abs() < 0.3, "{there} dB at {t} s, {loud} dB before");
        }
        // Nobody fades for longer than half of either song.
        let mut stream = Stream::new(Who::Chosen, 1);
        stream.play(0, &songs[0], 0, all, &[]);
        stream.play(1, &songs[1], 0, frames(8.0), &[Join::Crossfade(12.0)]);
        let lived = stream.done();
        check(&lived);
        assert_eq!((lived.changes[0].from, lived.changes[0].clear), (16.0, 20.0));
        // Who talks over the next song holds it down, and lets it up after.
        let mut stream = Stream::new(Who::Held, 2);
        stream.play(0, &songs[0], 0, all, &[]);
        stream.play(1, &songs[1], 0, all, &[Join::TalkOver(12.0)]);
        let lived = stream.done();
        check(&lived);
        let [c] = lived.changes[..] else {
            panic!("{:?}", lived.changes)
        };
        assert_eq!(
            kinds(&lived),
            [Kind::Music(0), Kind::Talk, Kind::TalkOver(1), Kind::Music(1)]
        );
        assert!((2.0..=6.0).contains(&(c.clear - c.from)), "{c:?}");
        let there = frames(c.clear + BACK_UP + 0.01);
        let after = there - (c.from * RATE as f64).round() as usize;
        assert!(lived.audio[2 * there..] == songs[1][2 * after..]);
    }

    #[test]
    fn talk_is_as_loud_as_the_music_and_an_ad_louder() {
        let music = noise(6.0, 4);
        let loud = level(&music);
        for seed in 0..4 {
            let mut stream = Stream::new(Who::Chosen, seed).coded(Some(Codec::STREAMED));
            stream.play(0, &music, 0, frames(6.0), &[]);
            stream.play(1, &music, 0, frames(6.0), &[Join::TalkBetween(8.0)]);
            stream.play(0, &music, 0, frames(6.0), &[Join::Ad(15.0)]);
            let lived = stream.done();
            check(&lived);
            let of = |kind: Kind| {
                let s = lived.spans.iter().find(|s| s.kind == kind).unwrap();
                level(between(&lived, s.from, s.to))
            };
            let (talk, ad) = (of(Kind::Talk) - loud, of(Kind::Ad) - loud);
            assert!((-3.7..=3.7).contains(&talk), "talk {talk} dB over the music");
            assert!((2.0..=6.7).contains(&ad), "an ad {ad} dB over the music");
            let peak = lived.audio.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            // (A codec goes a little past what it was given.)
            assert!(peak <= 1.2, "{peak}");
        }
    }

    #[test]
    fn a_volume_moved_never_passes_full() {
        let music = noise(12.0, 5);
        let mut stream = Stream::new(Who::Chosen, 0);
        stream.play(0, &music, 0, frames(4.0), &[]);
        stream.play(0, &music, frames(4.0), frames(8.0), &[Join::Volume(9.0, 1.0)]);
        stream.play(0, &music, frames(8.0), frames(12.0), &[Join::Volume(-6.0, 0.0)]);
        let lived = stream.done();
        check(&lived);
        // (It goes straight on: no pause, one span.)
        assert_eq!((kinds(&lived), lived.pauses.len()), (vec![Kind::Music(0)], 0));
        for (t, by) in [(0.0, -9.0), (5.0, 0.0), (9.0, -6.0)] {
            let there = level(between(&lived, t, t + 3.0)) - level(&music[2 * frames(t)..2 * frames(t + 3.0)]);
            assert!((there - by).abs() < 0.01, "{there} dB at {t} s, not {by}");
        }
        let told: Vec<(f64, f64, Kind)> = lived.over.iter().map(|s| (s.from, s.to, s.kind)).collect();
        assert_eq!(
            told,
            [
                (4.0, 5.0, Kind::Volume { from: -9.0, to: 0.0 }),
                (8.0, 8.0, Kind::Volume { from: 0.0, to: -6.0 })
            ]
        );
    }

    #[test]
    fn life_is_lived_the_same_for_the_same_seed() {
        // (As often as it is measured, and oftener: short songs.)
        let often = Life {
            pauses: 12.0,
            mutes: 20.0,
            volume: 15.0,
            dings: 15.0,
            ..Life::OFTEN
        };
        let songs: Vec<Vec<f32>> = (0..4).map(|i| noise(24.0 + i as f64, i)).collect();
        let order = [2, 0, 3, 1, 2];
        let of = |life: &Life, seed: u64| super::life(&order, |i| Some(songs[i].clone()), life, seed);
        let lived = of(&often, 5);
        assert!(lived.audio == of(&often, 5).audio);
        assert_ne!(lived.audio.len(), of(&often, 6).audio.len());
        let (mut pauses, mut muted, mut ways) = (0, 0, Vec::new());
        for seed in 0..6 {
            let lived = of(&Life { codec: None, ..often }, seed);
            check(&lived);
            assert_eq!(
                lived.changes.iter().map(|c| c.song).collect::<Vec<_>>(),
                order[1..],
                "every song begins once"
            );
            pauses += lived.pauses.len();
            muted += lived.spans.iter().filter(|s| s.kind == Kind::Muted).count();
            ways.extend(lived.changes.iter().map(|c| std::mem::discriminant(&c.how)));
            // Each song is heard from its first sound to its last.
            for (i, song) in songs.iter().enumerate() {
                let heard: f64 = lived.placed.iter().filter(|p| p.song == i).map(|p| p.long).sum();
                let times = order.iter().filter(|&&o| o == i).count() as f64;
                assert!(heard >= times * (seconds(song.len() / 2) - 0.01), "{i}: {heard} s");
            }
        }
        ways.sort_by_key(|d| format!("{d:?}"));
        ways.dedup();
        assert!(pauses >= 20 && muted >= 5, "{pauses} pauses, {muted} mutes");
        assert!(ways.len() >= 5, "{ways:?}");
    }

    #[test]
    fn marks_fall_on_what_they_mark() {
        // A click every 1.5 s in quiet noise, one channel's, and every
        // mark of the stream finds its own.
        let often = Life {
            ways: [1.0, 1.0, 0.0, 0.0, 0.0, 0.0],
            pauses: 9.0,
            mutes: 0.0,
            dings: 0.0,
            codec: None,
            ..Life::OFTEN
        };
        let at: Vec<f64> = (0..12).map(|i| 1.0 + 1.5 * i as f64).collect();
        let song = |i: usize| {
            let mut music = noise(20.0, 40 + i as u32);
            music.iter_mut().for_each(|v| *v *= 0.1);
            for (k, t) in at.iter().enumerate() {
                music[2 * (t * RATE as f64).round() as usize + i % 2] = 0.5 + 0.02 * k as f32;
            }
            music
        };
        for seed in 0..4 {
            let lived = life(&[0, 1, 2], |i| Some(song(i)), &often, seed);
            for i in 0..3 {
                let marks = lived.marks(i, &at);
                assert!(marks.len() >= at.len(), "{} marks", marks.len());
                for t in marks {
                    let frame = (t * RATE as f64).round() as usize;
                    let click = lived.audio[2 * frame + i % 2].abs();
                    let beside = lived.audio[2 * (frame - 40)..2 * (frame - 2)]
                        .iter()
                        .fold(0.0f32, |m, v| m.max(v.abs()));
                    assert!(click > 10.0 * beside, "song {i}, {t} s: {click} in {beside}");
                }
            }
        }
    }

    #[test]
    fn joins_are_read_as_they_are_written() {
        assert_eq!(
            joins("gap+fade:3 + talkover:8+pause:2.5+resume+chime+volume:-6:1.5").unwrap(),
            [
                Join::Gap(2.0),
                Join::Crossfade(3.0),
                Join::TalkOver(8.0),
                Join::Pause(2.5),
                Join::Resume(7.0),
                Join::Chime,
                Join::Volume(-6.0, 1.5)
            ]
        );
        for wrong in ["", "jump", "gap:x", "gap:1:2", "pause:1+"] {
            assert!(joins(wrong).is_err(), "{wrong}");
        }
        use Join::*;
        assert_eq!(Join::foremost(&[Pause(1.0), Chime, Pause(3.0)]), Pause(1.0));
        assert_eq!(
            Join::foremost(&[Gap(1.0), TalkBetween(5.0), Gap(1.0)]),
            TalkBetween(5.0)
        );
        assert_eq!(Join::foremost(&[]), Cut);
    }

    #[test]
    fn who_measures_never_teaches() {
        for seed in 0..200 {
            let [chosen, held, taught] = [Who::Chosen, Who::Held, Who::ToTeach].map(|who| who.voice(seed));
            assert!((0.92..=1.08).contains(&chosen.tract), "{chosen:?}");
            assert!(!(0.92..=1.08).contains(&held.tract), "{held:?}");
            assert!((0.92..=1.08).contains(&taught.tract), "{taught:?}");
            assert_ne!(chosen, taught);
        }
        // No person is in two of the lists.
        let all = [CHOSEN_PEOPLE, HELD_PEOPLE, PEOPLE_TO_TEACH];
        let mut singers: Vec<&str> = all.iter().flat_map(|(s, _)| s.iter().copied()).collect();
        let mut interviews: Vec<u32> = all.iter().flat_map(|(_, i)| i.iter().map(|i| i.0)).collect();
        let counts = (singers.len(), interviews.len());
        assert_eq!(counts, (20, 6));
        assert!(PEOPLE_TO_TEACH.1.is_empty(), "no interview may teach");
        singers.sort_unstable();
        singers.dedup();
        interviews.sort_unstable();
        interviews.dedup();
        assert_eq!((singers.len(), interviews.len()), counts);
    }

    #[test]
    fn given_talk_is_halved_and_never_teaches() {
        let dir = std::env::temp_dir().join(format!("buttercandy-talk-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, long) in [("b.wav", 3.0), ("a.wav", 2.0)] {
            std::fs::write(dir.join(name), teach::wav_written(&noise(long, long as u32), RATE)).unwrap();
        }
        std::fs::write(dir.join("cover.jpg"), "no sound").unwrap();
        let said = |who| -> Vec<Vec<f32>> { talk_in(&dir, who).iter().map(said_in).collect() };
        let (chosen, held) = (said(Who::Chosen), said(Who::Held));
        let whole: Vec<Vec<f32>> = talk_in(&dir, Who::Chosen)
            .into_iter()
            .map(|take| said_in(&Take { half: None, ..take }))
            .collect();
        let taught = std::panic::catch_unwind(|| talk_in(&dir, Who::ToTeach).len());
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(taught.is_err());
        assert_eq!(whole.len(), 2);
        for ((chosen, held), whole) in chosen.iter().zip(&held).zip(&whole) {
            assert!(chosen.len().abs_diff(held.len()) <= 1);
            assert_eq!([chosen.as_slice(), held.as_slice()].concat(), *whole);
        }
        // (In the order of their names: the short one first.)
        assert!(whole[0].len() < whole[1].len());
    }

    #[test]
    fn a_life_is_heard_as_system_audio_or_through_a_room() {
        let [even, odd] = [0, 1].map(|seed| lived_through("life", seed).unwrap());
        assert_eq!((even.deliver.rate, odd.deliver.rate), (48_000, 44_100));
        assert!(even.mic.is_none() && even.deliver.stall && even.codec.is_none() && !even.events.volume);
        assert_eq!(lived_through("life@living", 1), named("living"));
        for wrong in ["life@system", "life@clean", "life@", "living", "lived"] {
            assert_eq!(lived_through(wrong, 0), None, "{wrong}");
        }
        // Its silences are not handed over as system audio, and hiss in a
        // room.
        let music = noise(6.0, 9);
        let mut stream = Stream::new(Who::Chosen, 0);
        stream.play(0, &music, 0, frames(6.0), &[]);
        stream.play(0, &music, 0, frames(6.0), &[Join::Pause(6.0)]);
        let mut lived = stream.done();
        let heard = even.apply(&lived.audio, RATE, 0);
        let unsent: usize = heard.blocks.iter().filter(|b| !b.sent).map(|b| b.frames).sum();
        assert!((5.8..=6.0).contains(&(unsent as f64 / heard.rate as f64)), "{unsent}");
        let heard = lived_through("life@living", 0).unwrap().apply(&lived.audio, RATE, 0);
        let there = |from: f64, to: f64| {
            let at = |t: f64| (t * heard.rate as f64) as usize * heard.channels;
            level(&heard.audio[at(from)..at(to)])
        };
        assert!((-75.0..-30.0).contains(&there(9.0, 11.5)), "{} dB", there(9.0, 11.5));
        lived.in_a_room();
        assert_eq!(kinds(&lived), [Kind::Music(0), Kind::Room, Kind::Music(0)]);
    }
}
