//! Groove's record of the rhythm: every hit of the drums and every note,
//! written down where it fell in the bar.
//!
//! The grid (src/audio/grid.rs) counts beats. This driver cuts the last
//! sixteen bars of them into slots, sixteen to a beat, and writes into each
//! slot what happened in it: the hits of the kick, the snare and the hats
//! and the notes of the tune that fell in it, each with how hard it was and
//! just where in the slot it fell, and how much bass and tune were sounding
//! then. The shader draws the slots round a spiral, one turn a bar.
//!
//! The slots are counted in beats, not bars, so that when the grid changes
//! its mind about which beat begins the bar, what has been written stays
//! where it is: only the bar is drawn from another beat. That beat, eased so
//! that the change shows as a turn and not a jump, goes to the shader with
//! the clock.

use super::driver::{DATA_LEN, Driver, PARAMS};
use crate::audio::analysis::{Analysis, Onset};
use crate::audio::grid::WAITS;

/// Slots to a beat, and in all: sixteen bars of four beats.
const PER_BEAT: f64 = 16.0;
const SLOTS: i64 = 1024;
/// Where each slot's three texels are in the table: the hits, where in the
/// slot they fell, and what was sounding.
const HITS: usize = 0;
const WHEN: usize = SLOTS as usize;
const SOUND: usize = 2 * SLOTS as usize;
/// The snare's place among the voices.
const SNARE: usize = 1;
/// The clock goes to the shader modulo this many beats, the length of the
/// ring, so that it keeps its precision as a 32-bit float.
const RING_BEATS: f64 = SLOTS as f64 / PER_BEAT;
/// How long the bar takes to turn to a new first beat, in seconds.
const TURN: f64 = 0.35;

pub struct Record {
    table: Vec<f32>,
    fresh: bool,
    /// The grid's beat count, and the newest slot written, when last seen.
    beats: f64,
    written: i64,
    /// The beat the bar is drawn from, eased.
    turn: f64,
    /// Hits so far of the kick, the snare, the hats and the tune's notes.
    counts: [f32; 4],
    /// The slots the last four snares fell in, the newest first.
    snares: [i64; 4],
    started: bool,
}

impl Default for Record {
    fn default() -> Self {
        Self::new()
    }
}

impl Record {
    pub fn new() -> Record {
        Record {
            table: vec![0.0; DATA_LEN],
            fresh: true,
            beats: 0.0,
            written: 0,
            turn: 0.0,
            counts: [0.0; 4],
            snares: [0; 4],
            started: false,
        }
    }

    fn texel(&mut self, at: usize, slot: i64) -> &mut [f32] {
        let i = (at + slot.rem_euclid(SLOTS) as usize) * 4;
        &mut self.table[i..i + 4]
    }

    /// Write down a hit of `voice` (0 kick, 1 snare, 2 hats, 3 a note) at
    /// `beat`, as hard as `hit`. Of two in one slot the harder stays.
    fn note(&mut self, voice: usize, beat: f64, hit: f32) {
        let at = beat * PER_BEAT;
        let slot = at.floor() as i64;
        if slot > self.written || slot <= self.written - SLOTS {
            return;
        }
        if hit > self.texel(HITS, slot)[voice] {
            self.texel(HITS, slot)[voice] = hit.max(0.05);
            self.texel(WHEN, slot)[voice] = (at - slot as f64) as f32;
        }
    }
}

impl Driver for Record {
    fn update(&mut self, analysis: &Analysis, dt: f32) {
        let grid = &analysis.grid;
        let beats = grid.beats();
        let voices: [&Onset; 4] = [
            &analysis.onsets[0],
            &analysis.onsets[1],
            &analysis.onsets[2],
            &analysis.note,
        ];
        let now = (beats * PER_BEAT).floor() as i64;
        let period = grid.period().max(0.1) as f64;
        // When a hit that is `age` seconds old was heard. (No voice is told
        // quite as long after it sounds as another.)
        let heard = |voice: usize, age: f32| beats - (age + WAITS[voice]) as f64 / period;
        // The slots of the snares that are new. (Those from before the record
        // began may still show.)
        let snare = voices[SNARE];
        let new = if self.started {
            snare.count - self.counts[SNARE]
        } else {
            4.0
        };
        for k in (0..new.clamp(0.0, 4.0) as usize).rev() {
            self.snares.rotate_right(1);
            self.snares[0] = (heard(SNARE, snare.ages[k]) * PER_BEAT).floor() as i64;
        }
        // A grid that has started again from nothing starts the record again.
        if !self.started || beats < self.beats {
            self.table.fill(0.0);
            self.written = now - 1;
            self.counts = voices.map(|v| v.count);
            self.turn = grid.first() as f64;
            self.started = true;
        }
        self.beats = beats;

        // Every slot entered since the last frame is cleared of what it held
        // sixteen bars ago. What is sounding is written into each of them,
        // and into the one under way for as long as it is.
        let sound = [analysis.bassline, analysis.pitch, analysis.melody, grid.lock];
        for slot in (self.written + 1).max(now - SLOTS + 1)..=now {
            self.texel(HITS, slot).fill(0.0);
            self.texel(WHEN, slot).fill(0.0);
            self.texel(SOUND, slot).copy_from_slice(&sound);
        }
        self.written = self.written.max(now);
        let here = self.texel(SOUND, now);
        here[0] = here[0].max(sound[0]);
        here[1] = sound[1];
        here[2] = here[2].max(sound[2]);
        here[3] = sound[3];

        // New hits, placed where they were heard.
        for (v, onset) in voices.iter().enumerate() {
            let new = (onset.count - self.counts[v]).clamp(0.0, 4.0) as usize;
            self.counts[v] = onset.count;
            for k in 0..new {
                self.note(v, heard(v, onset.ages[k]), onset.hits[k]);
            }
        }

        // The bar turns, the short way round, to begin on the grid's first.
        let gap = (grid.first() as f64 - self.turn + 2.0).rem_euclid(4.0) - 2.0;
        self.turn = (self.turn + gap * (1.0 - (-dt as f64 / TURN).exp())).rem_euclid(4.0);
        self.fresh = true;
    }

    fn params(&self) -> [[f32; 4]; PARAMS] {
        let mut p = [[0.0; 4]; PARAMS];
        p[0] = [self.beats.rem_euclid(RING_BEATS) as f32, self.turn as f32, 0.0, 0.0];
        p[1] = self.snares.map(|slot| slot.rem_euclid(SLOTS) as f32);
        p
    }

    fn take_data(&mut self) -> Option<&[f32]> {
        std::mem::take(&mut self.fresh).then_some(&self.table[..])
    }

    fn resend(&mut self) {
        self.fresh = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::analysis::tests::demo;

    /// A snare's crack is drawn in the shade of its slot, so that slot is the
    /// one its mark is in and stays so while the crack shows, however the
    /// grid moves its clock.
    #[test]
    fn a_crack_keeps_the_slot_of_its_mark() {
        for fps in [60.0, 144.0, 240.0] {
            let mut record = Record::new();
            let mut was = (0.0, [0; 4]);
            let mut seen = 0;
            demo(None, 40.0, fps, |_, a| {
                record.update(a, 1.0 / fps);
                let snare = &a.onsets[SNARE];
                let new = (snare.count - was.0) as usize;
                for k in 0..4 {
                    if snare.count <= k as f32 || snare.ages[k] > 0.5 {
                        continue;
                    }
                    let slot = record.snares[k];
                    assert!(record.texel(HITS, slot)[SNARE] > 0.0, "no mark in slot {slot}");
                    if k >= new {
                        assert_eq!(slot, was.1[k - new], "snare {} moved", snare.count);
                    }
                    seen += 1;
                }
                was = (snare.count, record.snares);
            });
            assert!(seen > 200, "{seen} times a crack showed at {fps} fps");
        }
    }

    /// After the demo track has played a while, the kicks are written down
    /// on the beats: the slots that hold one are (nearly all) at the start
    /// of a beat, and there are some in most beats.
    #[test]
    fn the_demo_kicks_land_on_the_beats() {
        let mut record = Record::new();
        demo(None, 45.0, 60.0, |_, a| record.update(a, 1.0 / 60.0));
        let mut on = 0;
        let mut off = 0;
        let newest = record.written;
        for slot in newest - 8 * 4 * PER_BEAT as i64..newest {
            let hit = record.texel(HITS, slot)[0];
            if hit > 0.0 {
                let at = slot as f64 + record.texel(WHEN, slot)[0] as f64;
                let off_beat = (at / PER_BEAT + 0.5).rem_euclid(1.0) - 0.5;
                if off_beat.abs() < 0.08 {
                    on += 1;
                } else {
                    off += 1;
                }
            }
        }
        assert!(on >= 24, "{on} kicks on the beat in eight bars");
        assert!(off * 10 <= on, "{off} kicks off it against {on} on it");
    }
}
