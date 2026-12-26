//! Cat's Eye's reading of the sound along the marble's radius.
//!
//! The shader draws two things along that radius: the spectrum, as how
//! bright what fills a snare's sweep is at each place (and as the idle
//! picture's curve), and the waveform, as a turn of each ring of the
//! picture. Both have to be smooth to draw with. What the shader can read
//! of them is one of 256 steps at a point, and the spectrum is a comb of
//! lines besides, so it would have to read scores of points at every pixel
//! and average them. This driver does that once a frame instead, and hands
//! the shader the two curves as a table.
//!
//! Each curve is every reading under a triangle, weighed by how near the
//! middle it is. (A few readings spread over the same stretch would catch
//! one line of the spectrum and miss the next as the place moves, and the
//! curve would come out toothed.)
//!
//! Nothing is kept from frame to frame: the table is what the sound is now.

use std::sync::LazyLock;

use super::driver::{DATA_LEN, Driver, PARAMS};
use crate::audio::analysis::{Analysis, BINS, HIST_H, HIST_W};

/// Entries in the table, and how far out the last of them is, in the
/// marble's radii: the sway dies away a little past the rim. (The shader's
/// `STEPS` and `SPAN`.)
const STEPS: usize = 512;
const SPAN: f32 = 1.6;
/// Where along the spectrum (0 at 30 Hz, 1 at 16 kHz) the marble's centre
/// and its rim are: the treble in the middle, the kick's part of the low end
/// at the edge.
const CENTRE: f32 = 0.97;
const RIM: f32 = 0.06;
/// How much of the spectrum is taken together to each side, in lines of the
/// fast spectrum and in columns of the history (which is four lines to a
/// column): about half a dozen bands across the whole of it.
const BAND: f32 = 38.0;
const BAND_SLOW: f32 = 10.5;
/// The stretch of the waveform laid along the radius, from the centre out,
/// as fractions of the scope's width.
const WAVE_FROM: f32 = 0.04;
const WAVE_TO: f32 = 0.42;
/// How much of the waveform is taken together to each side, in readings: for
/// its slow swing (a millisecond and more), and for what its shiver is told
/// from.
const SWING: f32 = 17.0;
const SHIVER: f32 = 4.0;

pub struct Trace {
    table: Vec<f32>,
    fresh: bool,
}

impl Default for Trace {
    fn default() -> Self {
        Self::new()
    }
}

impl Trace {
    pub fn new() -> Trace {
        Trace {
            table: vec![0.0; DATA_LEN],
            fresh: true,
        }
    }

    /// What the table holds at radius `r`: how loud the sound is there, the
    /// waveform's swing, and its shiver.
    #[cfg(test)]
    fn at(&self, r: f32) -> [f32; 3] {
        let i = ((r / SPAN).clamp(0.0, 1.0) * (STEPS - 1) as f32).round() as usize * 4;
        [self.table[i], self.table[i + 1], self.table[i + 2]]
    }
}

/// How far out entry `i` of the table is, in the marble's radii.
fn radius(i: usize) -> f32 {
    SPAN * i as f32 / (STEPS - 1) as f32
}

/// The triangles under which one of the curves is read: for each entry of the
/// table one about a place in a row of readings (in readings, with its
/// fraction; a reading is at its own number), reaching `half` to each side.
/// What of them stays the same from frame to frame is worked out once.
struct Triangles {
    at: Vec<f32>,
    half: f32,
    /// The first reading any of them reaches, and which of them reach it and
    /// each one after it (from and up to: they lie in order).
    first: i64,
    reached: Vec<(usize, usize)>,
    /// What the weights of each come to.
    weight: Vec<f32>,
}

impl Triangles {
    /// For every entry, by how far out it is.
    fn about(at: impl Fn(f32) -> f32, half: f32) -> Triangles {
        let at: Vec<f32> = (0..STEPS).map(|i| at(radius(i))).collect();
        let ends = |f: fn(f32, f32) -> f32, from: f32| at.iter().copied().fold(from, f);
        let first = (ends(f32::min, f32::INFINITY) - half).floor() as i64;
        let last = (ends(f32::max, f32::NEG_INFINITY) + half).ceil() as i64;
        let mut reached = vec![(0, 0); (last - first + 1) as usize];
        let mut weight = vec![0.0; STEPS];
        for (i, (at, weight)) in at.iter().zip(&mut weight).enumerate() {
            for j in (at - half).floor() as i64..=(at + half).ceil() as i64 {
                let w = 1.0 - (j as f32 - at).abs() / half;
                if w > 0.0 {
                    *weight += w;
                    let (from, to) = &mut reached[(j - first) as usize];
                    (*from, *to) = (if *to == 0 { i } else { *from }, i + 1);
                }
            }
        }
        Triangles {
            at,
            half,
            first,
            reached,
            weight,
        }
    }

    /// The curve through a `row` of readings, 0..1: for each entry all under
    /// its triangle taken together, each weighed by how near the middle it
    /// is. Past either end the row goes on as its last reading.
    /// (Reading by reading, not entry by entry: what one reading gives to
    /// every entry it reaches is worked out side by side.)
    fn through(&self, row: &[f32]) -> [f32; STEPS] {
        let mut curve = [0.0; STEPS];
        for (j, &(from, to)) in (self.first..).zip(&self.reached) {
            let reading = row[j.clamp(0, row.len() as i64 - 1) as usize];
            for (sum, at) in curve[from..to].iter_mut().zip(&self.at[from..to]) {
                *sum += (1.0 - (j as f32 - at).abs() / self.half) * reading;
            }
        }
        for (sum, weight) in curve.iter_mut().zip(&self.weight) {
            *sum /= weight;
        }
        curve
    }
}

/// The four of them: the spectrum lately and now, the waveform's swing, and
/// what its shiver is told from.
static CURVES: LazyLock<[Triangles; 4]> = LazyLock::new(|| {
    // (A reading is at the middle of its texel.)
    let sound = |r: f32| CENTRE + (RIM - CENTRE) * r.min(1.0);
    let scope = |r: f32| (WAVE_FROM + WAVE_TO * r) * BINS as f32 - 0.5;
    [
        Triangles::about(|r| sound(r) * HIST_W as f32 - 0.5, BAND_SLOW),
        Triangles::about(|r| sound(r) * BINS as f32 - 0.5, BAND),
        Triangles::about(scope, SWING),
        Triangles::about(scope, SHIVER),
    ]
});

impl Driver for Trace {
    fn update(&mut self, analysis: &Analysis, _dt: f32) {
        // The audio texture's rows (`analysis::ROWS`): the waveform is the
        // second and the fast spectrum the fourth.
        let wave = &analysis.tex[BINS..BINS * 2];
        let fast = &analysis.tex[BINS * 3..BINS * 4];
        // "Now" in the history is between its two newest rows.
        let head = analysis.hist_head;
        let row = head.floor();
        let (mix, row) = (head - row, row as i64);
        let older = row.rem_euclid(HIST_H as i64) as usize * HIST_W;
        let newer = (row + 1).rem_euclid(HIST_H as i64) as usize * HIST_W;
        let slow: [f32; HIST_W] = std::array::from_fn(|j| {
            let (a, b) = (analysis.hist[older + j] as f32, analysis.hist[newer + j] as f32);
            (a + (b - a) * mix) / 255.0
        });
        let [fast, wave]: [[f32; BINS]; 2] = [fast, wave].map(|row| std::array::from_fn(|j| row[j] as f32 / 255.0));
        // The light follows the sound more closely the harder the picture
        // is asked to react, and what it has lately been the less.
        let quick = 0.3 + 0.7 * analysis.reactivity.clamp(0.0, 1.0);

        let [lately, now, swing, shiver] = &*CURVES;
        let (lately, now) = (lately.through(&slow), now.through(&fast));
        let (swing, shiver) = (swing.through(&wave), shiver.through(&wave));
        for (i, out) in self.table.as_chunks_mut::<4>().0.iter_mut().take(STEPS).enumerate() {
            out[0] = lately[i] + (now[i] - lately[i]) * quick;
            out[1] = swing[i] * 2.0 - 1.0;
            out[2] = shiver[i] * 2.0 - 1.0 - out[1];
        }
        self.fresh = true;
    }

    fn params(&self) -> [[f32; 4]; PARAMS] {
        [[0.0; 4]; PARAMS]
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

    /// The table after `seconds` of the demo, all of it or one voice alone.
    fn heard(solo: Option<usize>, seconds: f32, fps: f32) -> Trace {
        let mut trace = Trace::new();
        demo(solo, seconds, fps, |_, a| trace.update(a, 1.0 / fps));
        trace
    }

    /// The loudness along a stretch of the radius, on average.
    fn loud(trace: &Trace, from: f32, to: f32) -> f32 {
        let steps = 20;
        (0..steps)
            .map(|i| trace.at(from + (to - from) * i as f32 / (steps - 1) as f32)[0])
            .sum::<f32>()
            / steps as f32
    }

    /// Read reading by reading, a curve comes to what it does entry by
    /// entry, to the last bit.
    #[test]
    fn the_curves_are_the_triangles() {
        let through = |row: &[f32], at: f32, half: f32| {
            let (mut sum, mut weight) = (0.0, 0.0);
            for j in (at - half).floor() as i64..=(at + half).ceil() as i64 {
                let w = 1.0 - (j as f32 - at).abs() / half;
                if w > 0.0 {
                    sum += w * row[j.clamp(0, row.len() as i64 - 1) as usize];
                    weight += w;
                }
            }
            sum / weight
        };
        for (curve, len) in CURVES.iter().zip([HIST_W, BINS, BINS, BINS]) {
            assert!(curve.weight.iter().all(|w| *w > 0.0));
            let row: Vec<f32> = (0..len).map(|j| ((j * j * 31 + 7 * j) % 256) as f32 / 255.0).collect();
            for (got, &at) in curve.through(&row).iter().zip(&curve.at) {
                assert_eq!(got.to_bits(), through(&row, at, curve.half).to_bits(), "at {at}");
            }
        }
    }

    /// The bass is at the rim and the treble at the centre: while the bass
    /// line plays alone the rim is loud and the middle a fraction of it, and
    /// with the hats alone it is the other way about. (Each comes in some
    /// way into the demo, and until then the idle animation is what there
    /// is to hear.)
    #[test]
    fn the_bass_is_at_the_rim_and_the_treble_at_the_centre() {
        let mut means = [[0.0f32; 2]; 2];
        for (v, solo) in [3, 2].into_iter().enumerate() {
            let mut trace = Trace::new();
            let mut frames = 0.0;
            demo(Some(solo), 40.0, 60.0, |_, a| {
                trace.update(a, 1.0 / 60.0);
                if a.idle < 0.01 {
                    means[v][0] += loud(&trace, 0.0, 0.3);
                    means[v][1] += loud(&trace, 0.7, 1.0);
                    frames += 1.0;
                }
            });
            assert!(frames > 600.0, "voice {solo} played for {frames} frames");
            means[v] = means[v].map(|sum| sum / frames);
        }
        let [bass, hats] = means;
        assert!(
            bass[1] > 0.2 && bass[0] < 0.25 * bass[1],
            "the bass: centre {}, rim {}",
            bass[0],
            bass[1]
        );
        assert!(
            hats[0] > 0.05 && hats[1] < 0.25 * hats[0],
            "the hats: centre {}, rim {}",
            hats[0],
            hats[1]
        );
    }

    /// The curves are smooth enough to draw with: from one entry to the
    /// next (a few pixels of the marble's radius) none moves more than a
    /// little, however spiky the spectrum and however fine the waveform.
    #[test]
    fn the_curves_have_no_teeth() {
        let mut worst = [0.0f32; 3];
        let mut trace = Trace::new();
        demo(None, 30.0, 60.0, |_, a| {
            trace.update(a, 1.0 / 60.0);
            for pair in trace.table[..STEPS * 4].as_chunks::<4>().0.windows(2) {
                for (c, w) in worst.iter_mut().enumerate() {
                    *w = w.max((pair[1][c] - pair[0][c]).abs());
                }
            }
        });
        assert!(worst[0] < 0.03, "the loudness steps by {}", worst[0]);
        assert!(worst[1] < 0.06, "the swing steps by {}", worst[1]);
        assert!(worst[2] < 0.2, "the shiver steps by {}", worst[2]);
    }

    /// Nothing is kept from frame to frame, so the table is the same at any
    /// frame rate: it is what the sound is at that moment. (At 144 frames a
    /// second the demo's frames fall on other samples than at 60 or 240, and
    /// the scope starts on another wave, so only the loudness is compared.)
    #[test]
    fn the_table_does_not_depend_on_the_frame_rate() {
        let slow = heard(None, 20.0, 60.0);
        let quick = heard(None, 20.0, 240.0);
        for i in 0..=16 {
            let r = i as f32 / 16.0;
            let (a, b) = (slow.at(r)[0], quick.at(r)[0]);
            assert!((a - b).abs() < 0.08, "at {r}: {a} at 60 frames a second, {b} at 240");
        }
    }

    /// With nothing playing the idle animation still gives it something
    /// to draw.
    #[test]
    fn idle_still_has_a_shape() {
        let mut trace = Trace::new();
        let mut a = Analysis::new();
        for _ in 0..600 {
            a.update(None, 1.0 / 60.0);
            trace.update(&a, 1.0 / 60.0);
        }
        assert!(a.idle > 0.9, "idle {}", a.idle);
        let loudest = (0..STEPS).map(|i| trace.table[i * 4]).fold(0.0, f32::max);
        let swing = (0..STEPS).map(|i| trace.table[i * 4 + 1].abs()).fold(0.0, f32::max);
        assert!(loudest > 0.1, "the idle spectrum reaches {loudest}");
        assert!(swing > 0.05, "the idle waveform swings {swing}");
    }
}
