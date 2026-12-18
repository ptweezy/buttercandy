//! What is heard, besides the music itself: whether it is music, talk or
//! only the room, and how the sound comes in (through a microphone, how far
//! the music stands over the room, whether it clips; the delay the system
//! reports).
//!
//! **The room.** A microphone never hears nothing. Where the music stops,
//! it goes on hearing the room it stands in (a fan, the street) and its own
//! hiss and hum; and many turn themselves up then, until that is nearly as
//! loud as the music was. None of it is music, and the analyzer can take it
//! for a silence (`Analysis::hear_room`; it does not for now, see `TOLD`):
//! the picture comes to rest, nothing is struck, and what comes after it is
//! heard afresh.
//!
//! The room is told by what it is not. No tone stands out of the sound, and
//! it stays as it is: no part of the spectrum comes or goes by itself,
//! however much all of it is turned up or down. Music that held to that
//! would have neither a note nor a beat in it. Half a second of it is
//! enough far under the music, two seconds where it comes nearer. (So
//! there is no telling it from steady noise in a song that is as faint: the
//! wind it ends in.)

use super::Source;
use super::analysis::Analysis;
use super::grid::BANDS;
use std::collections::VecDeque;

/// Whether the room is told at all. Not for now: the song after a pause is
/// still told less often through a microphone than was asked of this. (A
/// test may turn it on or off, `BUTTERCANDY_ROOM=1` or `=0`, or hear a room
/// whatever the sound comes through, `=all`.)
const TOLD: bool = false;
/// The sound is weighed a block at a time, so many hops long (a tenth of a
/// second); and so many blocks, a second, say how loud the music is.
const BLOCK: usize = 20;
const SECOND: usize = 10;
/// The room is told by so many of the last blocks, if the quietest of them
/// is so many decibels under the loudest second of music lately: the first
/// of these that all else holds for. (The quietest, as a microphone turns
/// itself up meanwhile: where the music has just stopped, the room is still
/// as far under it as it will be. What has faded away into the room is
/// heard turned up all the way.) Where there was no music yet, by the last.
const TOLD_BY: [(usize, f32); 3] = [(5, 18.0), (10, 18.0), (20, 15.0)];
const BLOCKS: usize = TOLD_BY[2].0;
/// Where a tone is looked for, Hz. (Not below: there the mains hum, and
/// most that turns or blows does too.)
const TONES: (f32, f32) = (350.0, 8000.0);
/// A bin is held against the middle one of itself and so many on either
/// side: the steady noise about it.
const BESIDE: usize = 12;
/// How far over that, in decibels, a tone stands out. (Of a second of steady
/// noise the highest of all the bins stands some three decibels over, or
/// six where the window is as long as a slow device makes it; of music, at
/// least eight.)
const TONE: f32 = 7.0;
/// Real rooms have tones of their own (a fan that whines, a charger), and
/// many stand out further than that: by 8 to 16 decibels in the first one
/// that was listened to. Where all of a second lies so far under the music
/// (`FAR`), they may stand out by so much and it is the room all the same,
/// for as long as nothing plainer sounds. Not for now (`WITH_LINES`; a test
/// may turn it on or off: `BUTTERCANDY_ROOM_LINES`): it has still to be
/// measured.
const LINES: f32 = 17.0;
const FAR: f32 = 22.0;
const WITH_LINES: bool = false;
/// How far from its mean over those blocks each of the grid's bands may be
/// in any block of a steady sound, in decibels, with what they all do
/// together taken out: about half as much again as steady noise ever is.
/// (The narrower the band, the more noise wavers in it.)
const STEADY: [f32; 5] = [6.0, 4.0, 3.0, 3.0, 2.5];
/// How fast all of them may climb together and fall, in decibels a block:
/// as fast as a microphone turns itself up in a pause (by 24 dB, most of it
/// within two seconds), and no faster than noise wavers.
const CLIMBS: f32 = 3.5;
const FALLS: f32 = 1.5;
/// For how many seconds a microphone may go on turning the room up, until
/// it is as loud as the music was. What swells by so many decibels after
/// that, and comes so near the music's level, is something else.
const SETTLES: f32 = 4.0;
const SWELLS: f32 = 8.0;
const NEAR: f32 = 3.0;
/// How many decibels of the loudest music lately are forgotten in each
/// second of music.
const FORGETS: f32 = 0.2;
/// How far over the room, as it was in the last few blocks (`LATELY`), any
/// band must come for something else to sound, in decibels, beyond what
/// they all do together; and how far they must all come together.
const OVER: [f32; 5] = [10.0, 7.0, 6.0, 6.0, 6.0];
const ALL_OVER: f32 = 9.0;
const LATELY: usize = 3;
/// For how many hops more than not something else must sound to count:
/// less, and it was a click.
const CLICK: usize = 20;
/// Power under which there is no sound at all, not even a room's, as from
/// a microphone that is muted (90 dB under full scale).
const NOTHING: f32 = 1e-9;
/// How far back the music's level over the room reaches, in seconds.
const LEVEL: f32 = 3.0;

/// In which sound a room is heard.
#[derive(Clone, Copy, PartialEq)]
enum Rooms {
    No,
    /// What comes through a microphone.
    Microphones,
    /// Any, whatever it comes through: for a test to try.
    #[cfg(test)]
    All,
}

/// Whether a room may have tones of its own.
fn with_lines() -> bool {
    #[cfg(test)]
    {
        std::env::var("BUTTERCANDY_ROOM_LINES").map_or(WITH_LINES, |v| v != "0")
    }
    #[cfg(not(test))]
    WITH_LINES
}

impl Rooms {
    fn usual() -> Self {
        #[cfg(test)]
        match std::env::var("BUTTERCANDY_ROOM").as_deref() {
            Ok("0") => return Rooms::No,
            Ok("1") => return Rooms::Microphones,
            Ok("all") => return Rooms::All,
            _ => {}
        }
        if TOLD { Rooms::Microphones } else { Rooms::No }
    }

    fn heard_in(self, source: Source) -> bool {
        match self {
            Rooms::No => false,
            Rooms::Microphones => source == Source::Mic,
            #[cfg(test)]
            Rooms::All => true,
        }
    }
}

/// A block of the sound: the mean power in each of the grid's bands, in all
/// of the spectrum, and in each bin where a tone is looked for (and the few
/// beside those).
#[derive(Default)]
struct Block {
    bands: [f32; 5],
    all: f32,
    bins: Vec<f32>,
}

/// What is heard besides the music (`Sense::hear` and the readout's
/// Hearing row).
pub struct Hearing {
    rooms: Rooms,
    lines: bool,
    /// How wide the bins are of the microphone a room is heard through, Hz
    /// (none where what sounds comes through none).
    through: Option<f32>,
    /// The block under way, as sums, how many hops of it have been heard,
    /// and whether it has a click in it; and the last blocks, oldest first
    /// (while the room alone is heard, no older than that).
    sum: Block,
    hops: usize,
    clicked: bool,
    blocks: VecDeque<Block>,
    /// The spectrum of some of them, and its bins about the one being
    /// weighed in order of loudness (kept for their room).
    spectrum: Vec<f32>,
    sorted: Vec<f32>,
    /// The loudest second of music lately, in decibels (minus infinity
    /// where there was none).
    music: f32,
    /// Whether the room alone is heard, and for how long it has been, from
    /// the beginning of the blocks it was told by; and in how many hops
    /// more than not something else has sounded (it may yet be a click).
    alone: bool,
    alone_for: f32,
    stirred: usize,
    /// How far a tone must stand out not to be the room's own.
    tone: f32,
    /// How loud it was, in decibels, once the microphone had turned it up.
    settled: f32,
    /// How loud the room was in each band in the last few blocks in which
    /// it was heard alone, in decibels; and as a whole, as power (0: it
    /// never was).
    room: [f32; 5],
    floor: f32,
    /// The power of what else has sounded, over the last few seconds.
    level: f32,
}

impl Default for Hearing {
    fn default() -> Self {
        Self {
            rooms: Rooms::usual(),
            lines: with_lines(),
            through: None,
            sum: Block::default(),
            hops: 0,
            clicked: false,
            blocks: VecDeque::new(),
            spectrum: Vec::new(),
            sorted: Vec::new(),
            music: f32::NEG_INFINITY,
            alone: false,
            alone_for: 0.0,
            stirred: 0,
            tone: TONE,
            settled: 0.0,
            room: [0.0; 5],
            floor: 0.0,
            level: 0.0,
        }
    }
}

fn db(power: f32) -> f32 {
    10.0 * power.max(NOTHING).log10()
}

/// The middle one of five: what all the bands do together, whatever one or
/// two of them do by themselves.
fn together(mut of: [f32; 5]) -> f32 {
    of.sort_unstable_by(f32::total_cmp);
    of[2]
}

impl Hearing {
    /// Take in a hop of the sound, `pace` seconds long: its spectrum
    /// (amplitudes, of the middle and of the sides). Whether nothing but
    /// the room sounds in it.
    fn hear(&mut self, mags: &[f32], side: &[f32], bin_hz: f32, pace: f32) -> bool {
        let last = mags.len() - 1;
        let power = |k: usize| mags[k] * mags[k] + side[k] * side[k];
        // (A full-scale sine is 1: its three bins add up to one and a half.)
        let all = (1..=last).map(power).sum::<f32>() / 1.5;
        if self.alone {
            self.alone_for += pace;
        }
        // Nothing at all says nothing of the room: what is known stands.
        if all < NOTHING {
            self.start_block();
            self.blocks.clear();
            self.stirred = 0;
            return self.alone;
        }
        let bands = BANDS.map(|(lo, hi)| {
            let from = ((lo / bin_hz).round() as usize).max(1);
            let to = ((hi / bin_hz).round() as usize).min(last);
            (from..=to).map(power).sum::<f32>()
        });
        let stirs = self.alone && self.stirs(&bands);
        if stirs {
            self.stirred += 1;
            self.clicked = true;
            self.alone = self.stirred <= CLICK;
        } else {
            self.stirred = self.stirred.saturating_sub(1);
        }
        if !self.alone {
            self.level += (all - self.level) * (1.0 - (-pace / LEVEL).exp());
        }

        let first = ((TONES.0 / bin_hz) as usize).clamp(BESIDE + 1, last - BESIDE);
        let end = ((TONES.1 / bin_hz) as usize).clamp(first, last - BESIDE);
        let bins = first - BESIDE..=end + BESIDE;
        self.sum.bins.resize(bins.clone().count(), 0.0);
        for (sum, k) in self.sum.bins.iter_mut().zip(bins) {
            *sum += power(k);
        }
        for (sum, band) in self.sum.bands.iter_mut().zip(bands) {
            *sum += band;
        }
        self.sum.all += all;
        self.hops += 1;
        if self.hops == BLOCK {
            self.weigh(pace);
        }
        self.alone && !stirs
    }

    /// Whether something sounds that is not the room as it has been.
    fn stirs(&self, bands: &[f32; 5]) -> bool {
        let over: [f32; 5] = std::array::from_fn(|b| db(bands[b]) - self.room[b]);
        let all = together(over).max(0.0);
        all > ALL_OVER || over.iter().zip(OVER).any(|(over, most)| over - all > most)
    }

    fn start_block(&mut self) {
        self.sum.bins.fill(0.0);
        (self.sum.bands, self.sum.all) = ([0.0; 5], 0.0);
        (self.hops, self.clicked) = (0, false);
    }

    /// A block has ended: what the last of them were.
    fn weigh(&mut self, pace: f32) {
        // (A click says nothing of the room it came in.)
        if self.alone && self.clicked {
            self.start_block();
            return;
        }
        let mut block = if self.blocks.len() == BLOCKS {
            self.blocks.pop_front().unwrap_or_default()
        } else {
            Block::default()
        };
        std::mem::swap(&mut block, &mut self.sum);
        self.start_block();
        for sum in block.bins.iter_mut().chain(&mut block.bands).chain([&mut block.all]) {
            *sum /= BLOCK as f32;
        }
        self.blocks.push_back(block);
        // (Of the room, there may be less than a second yet.)
        let second = self.blocks.len().min(SECOND);
        if self.alone || second == SECOND {
            // (A tone is looked for in as much of it as the room is told by,
            // half a second: in less, as just after a microphone was muted,
            // the noise alone stands out as far by chance.)
            let plain = second >= TOLD_BY[0].0 && self.plainest(second) >= if self.alone { self.tone } else { TONE };
            let level = db(self.lately(second, |block| block.all));
            if plain && second == SECOND {
                self.music = level.max(self.music - FORGETS * BLOCK as f32 * pace);
            }
            if self.alone && self.alone_for < SETTLES {
                self.settled = level;
            }
            let swollen = level > self.settled + SWELLS && level > self.music_less(NEAR);
            if self.alone && (plain || swollen) {
                self.alone = false;
                return;
            }
        }
        if !self.alone {
            self.tell(pace);
        }
        if self.alone {
            self.room = std::array::from_fn(|b| db(self.lately(LATELY, |block| block.bands[b])));
            self.floor = self.lately(LATELY, |block| block.all);
        }
    }

    /// Whether the last blocks are the room alone.
    fn tell(&mut self, pace: f32) {
        for (blocks, under) in TOLD_BY {
            let too_few = self.music.is_infinite() && blocks < BLOCKS;
            if too_few || self.blocks.len() < blocks {
                continue;
            }
            let levels = self.last(blocks).map(|block| db(block.all));
            let (least, most) = levels.fold((f32::INFINITY, f32::NEG_INFINITY), |(least, most), level| {
                (least.min(level), most.max(level))
            });
            let far = self.lines && self.music.is_finite() && most <= self.music_less(FAR);
            let tone = if far && blocks >= SECOND { LINES } else { TONE };
            if least <= self.music_less(under) && self.steady(blocks) && self.plainest(blocks) < tone {
                (self.alone, self.stirred) = (true, 0);
                self.tone = if far { LINES } else { TONE };
                self.alone_for = (blocks * BLOCK) as f32 * pace;
                // (What sounded before them says nothing of the room.)
                self.blocks.drain(..self.blocks.len() - blocks);
                return;
            }
        }
    }

    /// The last `n` blocks.
    fn last(&self, n: usize) -> impl Iterator<Item = &Block> {
        self.blocks.iter().skip(self.blocks.len().saturating_sub(n))
    }

    /// The mean of something over the last `n` blocks (over as many as
    /// there are, where there are fewer, as just after a microphone was
    /// muted).
    fn lately(&self, n: usize, of: impl Fn(&Block) -> f32) -> f32 {
        let n = n.min(self.blocks.len()).max(1);
        self.last(n).map(of).sum::<f32>() / n as f32
    }

    /// So many decibels under the loudest music lately (where there was
    /// none, nothing is too loud).
    fn music_less(&self, by: f32) -> f32 {
        if self.music.is_finite() {
            self.music - by
        } else {
            f32::INFINITY
        }
    }

    /// How far the plainest tone of the last `n` blocks stands over the
    /// sound about it, in decibels.
    fn plainest(&mut self, n: usize) -> f32 {
        self.spectrum.clear();
        self.spectrum.resize(self.blocks[0].bins.len(), 0.0);
        for block in self.blocks.iter().skip(self.blocks.len().saturating_sub(n)) {
            for (sum, bin) in self.spectrum.iter_mut().zip(&block.bins) {
                *sum += bin;
            }
        }
        let (bins, sorted) = (&self.spectrum, &mut self.sorted);
        sorted.clear();
        sorted.extend_from_slice(&bins[..=2 * BESIDE]);
        sorted.sort_unstable_by(f32::total_cmp);
        let mut most = 0.0f32;
        for k in BESIDE..bins.len() - BESIDE {
            most = most.max(bins[k] / sorted[BESIDE].max(1e-20));
            // (One comes in at the top and one goes out at the bottom.)
            if let Some(next) = bins.get(k + BESIDE + 1) {
                let at = |sorted: &[f32], v: &f32| sorted.partition_point(|s| s.total_cmp(v).is_lt());
                sorted.remove(at(sorted, &bins[k - BESIDE]));
                sorted.insert(at(sorted, next), *next);
            }
        }
        10.0 * most.max(1e-20).log10()
    }

    /// Whether the last `n` blocks were one steady sound, turned up or down
    /// at most.
    fn steady(&self, n: usize) -> bool {
        let levels: Vec<[f32; 5]> = self.last(n).map(|block| block.bands.map(db)).collect();
        let mean: [f32; 5] = std::array::from_fn(|b| levels.iter().map(|l| l[b]).sum::<f32>() / n as f32);
        let mut was = None;
        levels.iter().all(|level| {
            let off: [f32; 5] = std::array::from_fn(|b| level[b] - mean[b]);
            let all = together(off);
            let moved = was.map_or(0.0, |was| all - was);
            was = Some(all);
            (-FALLS..=CLIMBS).contains(&moved) && off.iter().zip(STEADY).all(|(off, most)| (off - all).abs() <= most)
        })
    }

    /// How loud the room is, as it was last heard alone, in decibels under
    /// full scale (less than 0; a full-scale sine is 0), and how far what
    /// else sounds stands over it (none where it was never heard alone).
    pub fn over_the_room(&self) -> Option<(f32, f32)> {
        (self.floor > 0.0).then(|| {
            let floor = db(self.floor);
            let over = if self.alone { 0.0 } else { db(self.level) - floor };
            (floor, over.max(0.0))
        })
    }
}

impl Analysis {
    /// Another song began `ago` seconds back: what was heard since is the
    /// new song's, to keep (see `begin_song_parts` in analysis.rs). (It
    /// plays in the same room.)
    pub(super) fn begin_song_hearing(&mut self, _ago: f32) {}

    /// Whether nothing sounds in this hop but the room a microphone stands
    /// in. That is as good as a silence, and one that began when the music
    /// stopped, half a second or more before it can be told.
    pub(super) fn hear_room(&mut self, bin_hz: f32) -> bool {
        let hearing = &mut self.hearing;
        let through = hearing.rooms.heard_in(self.source).then_some(bin_hz);
        // (What was heard through another microphone says nothing of this one.)
        if hearing.through != through {
            *hearing = Hearing {
                rooms: hearing.rooms,
                lines: hearing.lines,
                through,
                ..Default::default()
            };
        }
        if through.is_none() {
            return false;
        }
        let was = hearing.alone;
        let alone = hearing.hear(&self.mags, &self.side_mags, bin_hz, self.pace);
        if alone {
            self.silent_for = self.silent_for.max(hearing.alone_for - self.pace);
            if !was {
                self.grid.was_quiet(hearing.alone_for);
            }
        }
        alone
    }
}

#[cfg(test)]
mod tests {
    use super::super::capture::{self, Agc, Captured};
    use super::super::{analysis::Analysis, band, ring::Tap};
    use super::*;

    const RATE: usize = band::RATE as usize;

    /// So many seconds of a song of the band's, from `from` seconds in.
    fn song(name: &str, from: usize, seconds: usize) -> Vec<f32> {
        band::song(name).audio[2 * RATE * from..2 * RATE * (from + seconds)].to_vec()
    }

    fn nothing(seconds: usize) -> Vec<f32> {
        vec![0.0; 2 * RATE * seconds]
    }

    /// `audio` as it comes through the microphone of `condition`.
    fn caught(condition: &str, audio: &[f32]) -> Captured {
        let c = capture::named(condition).expect("a condition");
        c.apply(audio, band::RATE, capture::seed_of(audio))
    }

    /// An analyzer that tells the room where it hears through a microphone.
    fn teller() -> Analysis {
        let mut a = Analysis::new();
        a.hearing.rooms = Rooms::Microphones;
        a
    }

    /// What comes through a microphone, heard at 60 frames a second.
    fn hear(caught: &Captured, mut each: impl FnMut(&Analysis, f64)) -> Analysis {
        let mut a = teller();
        a.heard_by(Source::Mic);
        capture::feed(caught, &mut a, 60.0, |a, t| each(a, t));
        a
    }

    fn struck(a: &Analysis) -> f32 {
        a.onsets.iter().chain([&a.note, &a.beat]).map(|o| o.count).sum()
    }

    /// A pause heard from across a living room, whose noise goes on: a
    /// silence, as it would be through a cable. (The room is told half a
    /// second after the music's echo has died away in it, and a quieter room
    /// hears the echo for longer: within a second and a quarter.)
    #[test]
    fn a_pause_through_a_microphone_is_a_silence() {
        let stream = [song("pop", 8, 10), nothing(7), song("pop", 18, 5)].concat();
        let caught = caught("living", &stream);
        let (mut most, mut least, mut hits) = (0.0f32, 1.0f32, [0.0f32; 2]);
        let (mut begun, mut told) = ([0; 2], None);
        let a = hear(&caught, |a, t| {
            if t >= 10.0 && told.is_none() && a.hearing.alone {
                told = Some(t - 10.0);
            }
            match t {
                2.0..10.0 => (most, begun[0]) = (most.max(a.idle), a.grid.begun()),
                11.8..12.2 => hits[0] = struck(a),
                12.2..16.9 => (least, hits[1]) = (least.min(a.idle), struck(a)),
                18.0.. => (most, begun[1]) = (most.max(a.idle), a.grid.begun()),
                _ => {}
            }
        });
        assert!(most < 0.05, "the music was {most} idled through");
        assert!(
            told.is_some_and(|after| after < 1.25),
            "the room was told {told:?} seconds after the music, not within a second and a quarter"
        );
        assert!(least > 0.5, "the pause was heard as something ({least} idle)");
        assert_eq!(hits[0], hits[1], "something was struck in the room");
        assert_eq!(begun[1], begun[0] + 1, "the count did not begin again once");
        assert!(!a.hearing.alone);
        // The room's level, as it is told when nothing else was heard, and
        // the music's over it.
        let quiet = &caught.audio[caught.channels * (15.0 * caught.rate as f64) as usize..]
            [..caught.channels * (1.5 * caught.rate as f64) as usize];
        let power = quiet.iter().map(|v| v * v).sum::<f32>() / quiet.len() as f32;
        let room = 10.0 * (2.0 * power).log10();
        let (floor, over) = a.hearing.over_the_room().expect("a room");
        assert!(
            (floor - room).abs() < 2.0,
            "the room is at {room} dB, said to be at {floor}"
        );
        assert!(over > 6.0, "the music is {over} dB over the room");
    }

    /// A Bluetooth headset in its older mode gives nothing over 4 kHz, at 8
    /// kHz or, as Linux hands it over, at 48. The kicks are told through its
    /// microphone all the same.
    #[test]
    fn the_kicks_are_told_through_a_narrow_headset() {
        let seconds = 30;
        let audio = song("funk", 0, seconds);
        let mut headset = capture::named("headset").expect("a condition");
        headset.deliver.rate = 8_000;
        let narrow = headset.apply(&audio, band::RATE, capture::seed_of(&audio));
        assert_eq!((narrow.rate, narrow.channels), (8_000, 1));
        let both: Vec<f32> = narrow.audio.iter().flat_map(|&v| [v, v]).collect();
        let mut wide = Vec::new();
        super::super::resample::Resampler::new(8_000, band::RATE).process(&both, &mut wide);
        // From where it has been heard for long enough to know it by.
        let from = 8.0;
        let kicks = &band::song("funk").truth.kicks;
        let struck = kicks.iter().filter(|k| (from..seconds as f64).contains(&k.0)).count() as f32;
        for (rate, channels, audio) in [(8_000, 1, &narrow.audio), (band::RATE, 2, &wide)] {
            let (tap, mut a, mut before) = (Tap::new(), Analysis::new(), 0.0);
            tap.set_rate(rate);
            a.heard_by(Source::Mic);
            for (n, frame) in audio.chunks(channels * rate as usize / 100).enumerate() {
                if n == (from * 100.0) as usize {
                    before = a.onsets[0].count;
                }
                tap.push_interleaved(frame, channels);
                a.update(Some(&tap), 0.01);
            }
            let told = a.onsets[0].count - before;
            assert!(
                (0.75..1.1).contains(&(told / struck)),
                "at {rate} Hz {told} kicks are told of {struck}"
            );
        }
    }

    /// Whoever hears a pause through a microphone as it comes is told of a
    /// silence, but the looks that are kept are of the sound as it was: they
    /// do not depend on what is taken for the room.
    #[test]
    fn the_looks_are_kept_as_the_sound_was() {
        use super::super::looks::{HITS, SEMIS};
        let caught = caught("living", &[song("pop", 8, 6), nothing(6), song("pop", 14, 3)].concat());
        let kept = |rooms: Rooms| {
            let mut a = Analysis::new().mindful();
            a.hearing.rooms = rooms;
            a.looks = Some(Vec::new());
            a.heard_by(Source::Mic);
            let mut hushed = 0.0f32;
            capture::feed(&caught, &mut a, 60.0, |a, t| {
                if (6.0..12.0).contains(&t) {
                    hushed = hushed.max(a.hushed);
                }
            });
            (a.looks.take().expect("looks"), hushed)
        };
        let ((told, silence), (not, sound)) = (kept(Rooms::Microphones), kept(Rooms::No));
        assert!(silence > 4.0, "the mind heard {silence} s of silence");
        assert!(sound < 0.1, "the mind heard {sound} s of silence with no room told");
        assert_eq!(told.len(), not.len());
        for (i, (a, b)) in told.iter().zip(&not).enumerate() {
            // (But for what the analyzer makes of it: nothing is struck in
            // the room, and nothing played.)
            assert!(a[..HITS] == b[..HITS] && a[SEMIS..] == b[SEMIS..], "look {i}");
        }
    }

    /// What a song has faded away into is the room too, though the
    /// microphone has turned it up by then.
    #[test]
    fn a_song_fades_away_into_the_room() {
        let mut fading = song("pop", 8, 12);
        let (from, to) = (2 * RATE * 6, fading.len());
        for (i, v) in fading[from..].iter_mut().enumerate() {
            *v *= 10f32.powf(-3.0 * i as f32 / (to - from) as f32);
        }
        let caught = caught("living", &[fading, nothing(5), song("pop", 20, 3)].concat());
        let (mut most, mut least) = (0.0f32, 1.0f32);
        hear(&caught, |a, t| match t {
            2.0..7.0 | 18.0.. => most = most.max(a.idle),
            15.0..16.9 => least = least.min(a.idle),
            _ => {}
        });
        assert!(most < 0.05, "the music was {most} idled through");
        assert!(least > 0.5, "the room was heard as something ({least} idle)");
    }

    /// Steady noise that comes near the music is part of it, such as the
    /// wind that a song ends in.
    #[test]
    fn noise_near_the_music_is_no_room() {
        let music = song("pop", 8, 8);
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let mut rng = band::Rng(5);
        let mut wind: Vec<f32> = (0..music.len() / 2).flat_map(|_| [rng.noise(); 2]).collect();
        let under = 0.5 * rms(&music) / rms(&wind);
        wind.iter_mut().for_each(|v| *v *= under);
        hear(&caught("living", &[music, wind].concat()), |a, t| {
            assert!(t < 2.0 || a.idle < 0.1, "{} idle at {t} s", a.idle);
        });
    }

    /// A room whose fan whines is the room too, where it lies far enough
    /// under the music.
    #[test]
    fn a_room_may_have_tones_of_its_own() {
        let stream = [song("pop", 8, 8), nothing(6), song("pop", 16, 3)].concat();
        let mut caught = caught("clean", &stream);
        // Noise, 50 dB under full scale; and two tones, 9 and 12 dB over
        // what it has in a bin of the spectrum.
        let loud = 10f32.powf(-50.0 / 20.0);
        let mut rng = band::Rng(7);
        for (i, frame) in caught.audio.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let tone = |hz: f64, over: f32| {
                let wave = (std::f64::consts::TAU * hz * i as f64 / RATE as f64).sin() as f32;
                wave * loud * (6.0f32 / 4096.0).sqrt() * 10f32.powf(over / 20.0)
            };
            let room = 3f32.sqrt() * loud * rng.noise() + tone(1500.0, 9.0) + tone(6050.0, 12.0);
            frame.iter_mut().for_each(|v| *v += room);
        }
        for lines in [false, true] {
            let mut a = teller();
            a.hearing.lines = lines;
            a.heard_by(Source::Mic);
            let (mut most, mut pause) = (0.0f32, [1.0f32, 0.0]);
            capture::feed(&caught, &mut a, 60.0, |a, t| match t {
                2.0..8.0 | 15.0.. => most = most.max(a.idle),
                10.0..13.9 => pause = [pause[0].min(a.idle), pause[1].max(a.idle)],
                _ => {}
            });
            assert!(most < 0.05, "the music was {most} idled through");
            match lines {
                true => assert!(pause[0] > 0.5, "the pause was heard as something ({} idle)", pause[0]),
                false => assert!(pause[1] < 0.5, "the room was told with tones in it"),
            }
        }
    }

    /// Where the microphone turns the room up until it is as loud as the
    /// music was, it is still the room.
    #[test]
    fn the_room_may_be_turned_up_as_loud_as_the_music() {
        let mut c = capture::named("living").expect("a condition");
        c.mic.as_mut().expect("a microphone").agc = Some(Agc {
            most: 44.0,
            ..Agc::NAMED
        });
        let stream = [song("pop", 8, 10), nothing(10), song("pop", 18, 3)].concat();
        let caught = c.apply(&stream, band::RATE, capture::seed_of(&stream));
        let (mut least, mut after, mut under) = (1.0f32, 1.0f32, 99.0f32);
        hear(&caught, |a, t| match t {
            13.0..19.9 => {
                least = least.min(a.idle);
                under = under.min(a.hearing.music - db(a.hearing.floor));
            }
            20.5.. => after = after.min(a.idle),
            _ => {}
        });
        assert!(under < NEAR, "the room stayed {under} dB under the music");
        assert!(least > 0.5, "the room was heard as something ({least} idle)");
        assert!(after < 0.1, "the music after it was not ({after} idle)");
    }

    /// A microphone that is muted gives nothing at all: a silence like any
    /// other, in the middle of a song and in that of a pause, and it says
    /// nothing of the room, which is the same after it.
    #[test]
    fn a_muted_microphone_is_silent_too() {
        let stream = [song("pop", 8, 9), nothing(10), song("pop", 17, 3)].concat();
        let mut caught = caught("living", &stream);
        for (from, to) in [(4.0, 7.0), (12.5, 15.5)] {
            let at = |t: f64| (t * caught.rate as f64) as usize * caught.channels;
            let muted = at(from)..at(to);
            caught.audio[muted].fill(0.0);
        }
        let mut least = [1.0f32; 2];
        let mut most = [0.0f32; 2];
        let a = hear(&caught, |a, t| match t {
            3.0..4.0 => most[0] = most[0].max(a.idle),
            6.0..7.0 => least[0] = least[0].min(a.idle),
            7.5..9.0 => most[1] = most[1].max(a.idle),
            11.5..18.9 => least[1] = least[1].min(a.idle),
            _ => {}
        });
        assert!(most.iter().all(|&idle| idle < 0.1), "idle in music: {most:?}");
        assert!(least.iter().all(|&idle| idle > 0.5), "idle in silence: {least:?}");
        assert!(a.idle < 0.1 && a.hearing.over_the_room().is_some());
    }

    /// Music that holds still is music: a pad with no beat, a piano ringing
    /// out between its notes, and a drone that neither comes nor goes for
    /// half a minute, with the pause after it heard as one.
    #[test]
    fn nothing_played_is_taken_for_the_room() {
        for name in ["ambient", "piano", "drone"] {
            let stream = match name {
                "drone" => [drone(30), nothing(5)].concat(),
                name => [song(name, 10, 20), nothing(5)].concat(),
            };
            let ends = stream.len() as f64 / 2.0 / RATE as f64 - 5.0;
            let (mut alone, mut idle) = (0, 0.0);
            hear(&caught("living", &stream), |a, t| {
                alone += (t < ends && a.hearing.alone) as usize;
                idle = a.idle;
            });
            assert_eq!(alone, 0, "{name}: for so many frames it was taken for the room");
            assert!(idle > 0.5, "{name}: the pause after it was not heard");
        }
    }

    /// A fifth held on two voices each, a little out of tune with one
    /// another, with many overtones.
    fn drone(seconds: usize) -> Vec<f32> {
        (0..RATE * seconds)
            .flat_map(|i| {
                let t = i as f64 / RATE as f64;
                let voice = |hz: f64| {
                    let wave = |k: usize| (std::f64::consts::TAU * hz * k as f64 * t).sin() / k as f64;
                    (1..20).map(wave).sum::<f64>()
                };
                let sound = 0.08 * (voice(110.0) + voice(110.4) + voice(164.8) + voice(165.3));
                [sound as f32; 2]
            })
            .collect()
    }

    /// A click in an empty room (a switch, a key) does not wake the
    /// picture; music does, at once.
    #[test]
    fn a_click_in_the_room_is_no_music() {
        let mut caught = caught("living", &[nothing(7), song("house", 8, 3)].concat());
        let (rate, channels) = (caught.rate as usize, caught.channels);
        for at in [4.0, 4.7, 5.5] {
            let from = (at * rate as f64) as usize * channels;
            for (i, v) in caught.audio[from..from + rate / 300 * channels].iter_mut().enumerate() {
                *v += if i / channels % 2 == 0 { 0.2 } else { -0.2 };
            }
        }
        let (mut least, mut woken) = (1.0f32, f64::MAX);
        hear(&caught, |a, t| {
            if (3.0..6.9).contains(&t) {
                least = least.min(a.idle);
            } else if t >= 7.0 && a.idle < 0.5 {
                woken = woken.min(t);
            }
        });
        assert!(least > 0.5, "a click woke the picture ({least} idle)");
        assert!(woken < 7.3, "the music was heard from {woken} s on, from 7");
    }

    /// What comes through a cable has no room in it: noise is a sound like
    /// any other there.
    #[test]
    fn through_a_cable_there_is_no_room() {
        // (A room is as loud as the music in it asks for: there is some.)
        let caught = caught("living", &[song("pop", 8, 3), nothing(6)].concat());
        let mut a = teller();
        a.heard_by(Source::System);
        capture::feed(&caught, &mut a, 60.0, |a, t| {
            assert!(t < 1.0 || a.idle < 0.1, "{} idle at {t} s", a.idle)
        });
        assert!(a.hearing.over_the_room().is_none());
        // (And a room that was heard is forgotten with its microphone.)
        a.heard_by(Source::Mic);
        capture::feed(&caught, &mut a, 60.0, |_, _| {});
        assert!(a.idle > 0.5 && a.hearing.over_the_room().is_some());
        a.heard_by(Source::System);
        capture::feed(&caught, &mut a, 60.0, |_, _| {});
        assert!(a.idle < 0.5 && a.hearing.over_the_room().is_none());
    }
}
