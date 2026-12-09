//! Loom's threads: the partials of the sound, followed through time.
//!
//! A sound with a pitch is a stack of sine waves, its partials: the
//! fundamental and the harmonics above it, at whole multiples of it. In the
//! spectrum each partial is a peak, and from one moment to the next it moves
//! a little or not at all; a noise (a snare, a hat, a breath) makes peaks
//! too, but they come and go at random. So peaks that can be followed from
//! one moment to the next are partials, and those that cannot are noise.
//! (This is how sinusoidal modeling, after McAulay and Quatieri, 1986, takes
//! a sound apart.)
//!
//! Sixty times a second this driver finds the peaks of the spectrum, places
//! each between the bins it falls between, and links it to the peak of the
//! moment before that is nearest in pitch, if one is near enough. A peak
//! that has been followed for eight moments running, moving evenly, is a
//! partial; one that has not, noise. Partials below the tune's register are the bass's, and
//! a low one that starts with a kick is the kick's own pitch, sweeping down.
//!
//! It keeps the last 384 moments, 42 texels each: up to 40 peaks, each with
//! its height on the log-frequency axis of `spec()`, how loud it is (0..1),
//! the height it was linked from a moment before (or -1), and what it is
//! (0 tune, 1 bass, 2 kick, 3 noise; plus 4 if its track's number is odd);
//! then the drums and notes that struck in that moment; then the bass line,
//! the tune, the level and how many peaks there are.

use super::driver::{DATA_LEN, Driver, PARAMS};
use crate::audio::analysis::Analysis;
use crate::audio::grid::SNARE_WAIT;

/// Moments a second, and how many are kept.
pub const RATE: f32 = 60.0;
const MOMENTS: usize = 384;
/// Texels a moment, and how many of them are peaks; and how many peaks are
/// looked at to choose them.
const STRIDE: usize = 42;
const PEAKS: usize = 40;
const CANDIDATES: usize = 64;
/// The frequency axis, as `spec()` has it.
const LO_HZ: f32 = 30.0;
const HI_HZ: f32 = 16_000.0;
/// A peak counts if it is this loud (in dB, full scale 0), this close to the
/// loudest, and rises this far above the dips on either side of it.
const FLOOR_DB: f32 = -80.0;
const RANGE_DB: f32 = 62.0;
const STANDS_DB: f32 = 10.0;
/// The quietest a thread is drawn, and the loudest, in dB.
const QUIET_DB: f32 = -75.0;
const LOUD_DB: f32 = -12.0;
/// Moments a track must last to be a partial, and how evenly it must move
/// (in bins a moment, how far each move differs from the one before): a
/// partial holds its pitch or glides, while a peak in noise, followed from
/// moment to moment, jumps about at random.
const MATURE: u32 = 8;
const EVEN: f32 = 0.45;
/// Partials below this are the bass's.
const BASS_HZ: f32 = 220.0;
/// A low partial that starts within this many seconds of a kick, below this
/// pitch, is the kick's.
const KICK_WINDOW: f32 = 0.09;
const KICK_HZ: f32 = 170.0;

#[derive(Clone, Copy)]
struct Track {
    hz: f32,
    id: u32,
    age: u32,
    kind: u8,
    /// How far it moved in the last moment, in bins, and how unevenly it
    /// has been moving lately: a partial glides, a peak in noise jumps about.
    slope: f32,
    jitter: f32,
    /// Where its last few peaks were written: moment and slot.
    written: [(usize, usize); MATURE as usize],
}

pub struct Threads {
    table: Vec<f32>,
    fresh: bool,
    tracks: Vec<Track>,
    next_id: u32,
    /// The newest moment written, and how far into the next one time is.
    head: usize,
    due: f32,
    counts: [f32; 4],
    started: bool,
    db: Vec<f32>,
}

impl Default for Threads {
    fn default() -> Self {
        Self::new()
    }
}

/// Height on the log-frequency axis of `spec()`, 0..1.
fn height(hz: f32) -> f32 {
    (hz / LO_HZ).ln() / (HI_HZ / LO_HZ).ln()
}

impl Threads {
    pub fn new() -> Threads {
        Threads {
            table: vec![0.0; DATA_LEN],
            fresh: true,
            tracks: Vec::new(),
            next_id: 0,
            head: 0,
            due: 0.0,
            counts: [0.0; 4],
            started: false,
            db: Vec::new(),
        }
    }

    fn texel(&mut self, moment: usize, slot: usize) -> &mut [f32] {
        let i = ((moment % MOMENTS) * STRIDE + slot) * 4;
        &mut self.table[i..i + 4]
    }

    /// The peaks of the spectrum: frequency and level in dB, loudest first.
    fn peaks(&mut self, mags: &[f32], bin_hz: f32) -> Vec<(f32, f32)> {
        let n = mags.len();
        self.db.clear();
        self.db.extend(mags.iter().map(|m| 20.0 * m.max(1e-9).log10()));
        let db = &self.db;
        // How far a peak rises above the dips to either side of it: the
        // lowest bin on each side, looking a twelfth of an octave out (three
        // bins at least) or until a higher bin; and of the two, the higher.
        // A partial stands clear of what is round it; a bump in noise does
        // not.
        let rises = |k: usize| {
            let reach = ((k as f32 * 0.06) as usize).max(3);
            let side = |range: &mut dyn Iterator<Item = usize>| {
                let mut low = db[k];
                for i in range {
                    if db[i] > db[k] {
                        break;
                    }
                    low = low.min(db[i]);
                }
                low
            };
            let left = side(&mut (k.saturating_sub(reach)..k).rev());
            let right = side(&mut (k + 1..(k + reach + 1).min(n)));
            db[k] - left.max(right)
        };
        let lo = ((LO_HZ / bin_hz).ceil() as usize).max(2);
        let hi = ((HI_HZ / bin_hz) as usize).min(n - 2);
        let loudest = db[lo..hi].iter().copied().fold(f32::MIN, f32::max);
        let mut found = Vec::new();
        for k in lo..hi {
            let (a, b, c) = (db[k - 1], db[k], db[k + 1]);
            if b > a && b >= c && b > FLOOR_DB && b > loudest - RANGE_DB && rises(k) > STANDS_DB {
                // Where the peak really is, between the bins: the top of the
                // parabola through the three.
                let curve = a - 2.0 * b + c;
                let shift = if curve < 0.0 {
                    (0.5 * (a - c) / curve).clamp(-0.5, 0.5)
                } else {
                    0.0
                };
                found.push(((k as f32 + shift) * bin_hz, b - 0.25 * (a - c) * shift));
            }
        }
        found.sort_by(|x, y| y.1.total_cmp(&x.1));
        found.truncate(CANDIDATES);
        found
    }

    /// Write the next moment: its peaks, linked to the tracks of the one
    /// before. `kick_age` is the seconds since the last kick.
    fn moment(&mut self, analysis: &Analysis, kick_age: f32) {
        let bin_hz = analysis.bin_hz();
        let found = self.peaks(analysis.mags(), bin_hz);
        self.head += 1;
        let moment = self.head;
        for slot in 0..STRIDE {
            self.texel(moment, slot).fill(0.0);
        }
        let mut before = std::mem::take(&mut self.tracks);
        // Each peak, loudest first, takes the nearest track of a moment ago
        // if one is near enough: a quarter of a semitone (vibrato moves no
        // faster), but no less than a bin and no more than three.
        let mut linked: Vec<(Track, f32, f32)> = Vec::with_capacity(found.len());
        for &(hz, db) in &found {
            let reach = (hz * (2f32.powf(0.25 / 12.0) - 1.0)).clamp(bin_hz, 3.0 * bin_hz);
            let near = before
                .iter()
                .enumerate()
                .filter(|(_, t)| (t.hz - hz).abs() < reach)
                .min_by(|(_, a), (_, b)| (a.hz - hz).abs().total_cmp(&(b.hz - hz).abs()))
                .map(|(i, _)| i);
            linked.push(match near {
                Some(i) => {
                    let t = before.swap_remove(i);
                    let from = height(t.hz);
                    let slope = (hz - t.hz) / bin_hz;
                    (
                        Track {
                            hz,
                            age: t.age + 1,
                            slope,
                            jitter: 0.7 * t.jitter + 0.3 * (slope - t.slope).abs(),
                            ..t
                        },
                        from,
                        db,
                    )
                }
                None => {
                    self.next_id += 1;
                    let kick = kick_age < KICK_WINDOW && hz < KICK_HZ;
                    let track = Track {
                        hz,
                        id: self.next_id,
                        age: 0,
                        kind: if kick { 2 } else { 3 },
                        slope: 0.0,
                        jitter: 1.0,
                        written: [(usize::MAX, 0); MATURE as usize],
                    };
                    (track, -1.0, db)
                }
            });
        }
        // The ones kept: the loudest, but a thread that goes on counts for
        // more than a peak that has just appeared, so that a quiet partial
        // holds its place against the passing noise of louder sounds.
        let score = |(t, _, db): &(Track, f32, f32)| {
            db + match (t.age, t.kind) {
                (0, _) => 0.0,
                (_, 3) => 4.0,
                _ => 12.0,
            }
        };
        linked.sort_by(|a, b| score(b).total_cmp(&score(a)));
        linked.truncate(PEAKS);
        let mut tracks = Vec::with_capacity(linked.len());
        for (slot, (mut track, from, db)) in linked.into_iter().enumerate() {
            // A track that has lasted long enough is a partial: of the kick,
            // if it began as one, else of the bass or the tune. What it wrote
            // while it was young is put right.
            if track.age >= MATURE && track.jitter < EVEN && track.kind == 3 {
                track.kind = if track.hz < BASS_HZ { 1 } else { 0 };
                for (m, s) in track.written {
                    if m != usize::MAX && moment - m < MOMENTS {
                        let t = self.texel(m, s);
                        t[3] = track.kind as f32 + (t[3] - t[3] % 4.0);
                    }
                }
            }
            track.written.rotate_left(1);
            track.written[MATURE as usize - 1] = (moment, slot);
            let loud = ((db - QUIET_DB) / (LOUD_DB - QUIET_DB)).clamp(0.0, 1.0);
            let odd = (track.id % 2) as f32 * 4.0;
            self.texel(moment, slot)
                .copy_from_slice(&[height(track.hz), loud, from, track.kind as f32 + odd]);
            tracks.push(track);
        }
        let count = tracks.len() as f32;
        self.tracks = tracks;
        self.texel(moment, PEAKS + 1)
            .copy_from_slice(&[analysis.bassline, analysis.melody, analysis.level, count]);
    }
}

impl Driver for Threads {
    fn update(&mut self, analysis: &Analysis, dt: f32) {
        let voices = [
            &analysis.onsets[0],
            &analysis.onsets[1],
            &analysis.onsets[2],
            &analysis.note,
        ];
        if !self.started {
            self.counts = voices.map(|v| v.count);
            self.started = true;
        }
        // A moment every sixtieth of a second, whatever the frame rate (and
        // no more than a few at once).
        self.due += dt * RATE;
        let steps = (self.due.floor() as usize).min(8);
        self.due -= self.due.floor();
        for _ in 0..steps {
            self.moment(analysis, analysis.onsets[0].ages[0]);
        }
        // The hits, in the moments they were heard in.
        for (v, onset) in voices.iter().enumerate() {
            let new = (onset.count - self.counts[v]).clamp(0.0, 4.0) as usize;
            self.counts[v] = onset.count;
            let wait = if v == 0 { 0.0 } else { SNARE_WAIT };
            for k in 0..new {
                let ago = ((onset.ages[k] + wait) * RATE).round() as usize;
                if ago + 1 < MOMENTS && ago < self.head {
                    let at = self.head - ago;
                    let t = self.texel(at, PEAKS);
                    t[v] = t[v].max(onset.hits[k].max(0.05));
                }
            }
        }
        self.fresh |= steps > 0;
    }

    fn params(&self) -> [[f32; 4]; PARAMS] {
        let mut p = [[0.0; 4]; PARAMS];
        p[0] = [
            (self.head % MOMENTS) as f32,
            self.due,
            RATE,
            self.head.min(MOMENTS - 1) as f32,
        ];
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

    /// How much of what is drawn over the last few seconds (leaving out the
    /// newest moments, which may yet turn out to be partials) is partials,
    /// and how much noise, as the sum of their loudness.
    fn drawn(threads: &mut Threads) -> (f32, f32) {
        let (mut partials, mut noise) = (0.0, 0.0);
        for ago in MATURE as usize..300 {
            let moment = threads.head - ago;
            let count = threads.texel(moment, PEAKS + 1)[3] as usize;
            for slot in 0..count {
                let t = threads.texel(moment, slot);
                if t[3] as i32 % 4 == 3 {
                    noise += t[1];
                } else {
                    partials += t[1];
                }
            }
        }
        (partials, noise)
    }

    /// The demo's tune alone is drawn as partials, and the longest of them
    /// (the pad's) last for seconds.
    #[test]
    fn the_tune_is_heard_as_partials() {
        let mut threads = Threads::new();
        let mut longest = 0;
        demo(Some(4), 20.0, 60.0, |_, a| {
            threads.update(a, 1.0 / 60.0);
            longest = longest.max(threads.tracks.iter().map(|t| t.age).max().unwrap_or(0));
        });
        let (partials, noise) = drawn(&mut threads);
        assert!(partials > 3.0 * noise, "{partials} partials, {noise} noise");
        assert!(longest > 60, "the longest partial lasted {longest} moments");
    }

    /// The hats alone (a burst of noise, high-passed) are drawn as noise.
    #[test]
    fn the_hats_are_noise() {
        let mut threads = Threads::new();
        demo(Some(2), 12.0, 60.0, |_, a| threads.update(a, 1.0 / 60.0));
        let (partials, noise) = drawn(&mut threads);
        assert!(noise > 3.0 * partials, "{partials} partials, {noise} noise");
    }
}
