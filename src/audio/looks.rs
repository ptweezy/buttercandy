//! What the nets that weigh up a song are shown of it (mind.rs): the sound
//! summed up twenty times a second.
//!
//! The analyzer hears the music every five milliseconds, which is what a
//! drum hit needs and far more than a song does. What tells one song from
//! another, a verse from an ending, or a singer from a guitar, is in how
//! the sound is spread over the spectrum and how that moves over seconds.
//! So every ten hops are summed up as one look: how much sound there was
//! in each of 64 bands (spaced as the ear hears pitch), in each of the
//! twelve notes of the scale, how much of it was new in each of the
//! grid's five bands, how hard each drum and the tune were struck, and a
//! handful of what the analyzer made of it all. After those, for the nets
//! that tell chords and beats: how strongly each single note sounds over
//! six octaves (which the twelve folded together cannot say: a chord's
//! lowest note, or which octave a tune is in), and how much of the new
//! sound came in the look's first half.
//!
//! Everything in a look is on a plain scale (power, or amplitude) and of
//! that twentieth of a second alone, so that two songs' looks can be laid
//! end to end, or one faded into the other, as the songs themselves could
//! be: that is how the nets are taught what a change of song looks like.

/// How many hops of the analyzer go into one look, and so how many looks
/// there are to a second (the analyzer's pace is five milliseconds).
pub const EVERY: usize = 10;
pub const A_SECOND: usize = 20;

/// The bands the spectrum is summed in, and the range they cover, Hz.
pub const BANDS: usize = 64;
const SPAN_HZ: (f32, f32) = (30.0, 15_000.0);

/// The single notes a look tells apart: how many, and the lowest of
/// them (a MIDI number: the C two octaves below middle C).
pub const NOTES: usize = 72;
pub const LOWEST: i32 = 36;

/// What a look holds, in order: the bands' power, the twelve pitch
/// classes (amplitude), the new sound in the grid's five bands
/// (amplitude), the hardest hit of the kick, the snare, the hats and the
/// tune (0 for none), eight measures of the analyzer's (see `Heard`),
/// the single notes (amplitude), and the new sound in the five bands
/// during the first half of the look (amplitude).
pub const CLASSES: usize = BANDS;
pub const FLUX: usize = CLASSES + 12;
pub const HITS: usize = FLUX + 5;
pub const MEASURES: usize = HITS + 4;
pub const SEMIS: usize = MEASURES + 8;
pub const EARLY: usize = SEMIS + NOTES;
pub const WIDTH: usize = EARLY + 5;

pub type Look = [f32; WIDTH];

/// A look as it would be had nothing sounded: of what it holds, only the
/// analyzer's measures stay, which have come to rest by themselves.
/// (Looks are made and kept as the sound was heard. Where that was only the
/// room a microphone stands in (hearing.rs), whoever is to take it for a
/// silence is given this instead, as the nets are.)
pub fn silenced(look: &Look) -> Look {
    let mut silent = [0.0; WIDTH];
    silent[MEASURES..SEMIS].copy_from_slice(&look[MEASURES..SEMIS]);
    silent
}

/// What the analyzer says of one hop.
pub struct Heard<'a> {
    /// The spectrum (amplitudes), and how many Hz apart its bins are.
    pub mags: &'a [f32],
    pub bin_hz: f32,
    pub classes: &'a [f32; 12],
    /// How strongly each single note sounds, from `LOWEST` up.
    pub semis: &'a [f32; NOTES],
    pub flux: &'a [f32; 5],
    /// The kick, the snare, the hats and the tune: how hard, where one
    /// was told at this hop.
    pub hits: [f32; 4],
    /// The bass line, the tune and all that is pitched (each 0..1), how
    /// clearly there is a key, how wide the sound is and where between
    /// the speakers it sits, whether it is stereo at all, and the bass
    /// note's pitch (a MIDI number; 0 for none).
    pub measures: [f32; 8],
}

/// A pitch as the ear spaces them: equal steps are equal distances along
/// the inner ear (the mel scale).
fn mel(hz: f32) -> f32 {
    2595.0 * (1.0 + hz / 700.0).log10()
}

fn hz(mel: f32) -> f32 {
    700.0 * (10f32.powf(mel / 2595.0) - 1.0)
}

/// Whether a band of which a slow device's spectrum holds less than half is
/// silent. (A test may say otherwise, `BUTTERCANDY_TOP_BAND=0`: the few bins
/// there are then stand for all of it.)
const TOP_BAND_CUT: bool = true;

fn top_band_cut() -> bool {
    #[cfg(test)]
    {
        std::env::var("BUTTERCANDY_TOP_BAND").map_or(TOP_BAND_CUT, |v| v != "0")
    }
    #[cfg(not(test))]
    TOP_BAND_CUT
}

/// Sums hops into looks.
pub struct Looker {
    /// Each band: its first bin, and how much each bin from there on
    /// counts (a triangle, peaking at the band's middle).
    bands: Vec<(usize, Vec<f32>)>,
    /// The spectrum the bands were laid out for.
    laid: (usize, f32),
    sum: Look,
    hops: usize,
}

impl Looker {
    pub fn new() -> Self {
        Self {
            bands: Vec::new(),
            laid: (0, 0.0),
            sum: [0.0; WIDTH],
            hops: 0,
        }
    }

    fn lay_out(&mut self, bins: usize, bin_hz: f32) {
        self.laid = (bins, bin_hz);
        let (lo, hi) = (mel(SPAN_HZ.0), mel(SPAN_HZ.1));
        let edge = |i: usize| hz(lo + (hi - lo) * i as f32 / (BANDS + 1) as f32) / bin_hz;
        let cut = top_band_cut();
        self.bands = (0..BANDS)
            .map(|b| {
                let (from, peak, to) = (edge(b), edge(b + 1), edge(b + 2));
                // (A slow device's spectrum, such as a headset's microphone
                // at 16 kHz, ends below the top bands: those have no bins,
                // and read as silent.)
                let first = (from.ceil() as usize).clamp(1, bins);
                let weights: Vec<f32> = (first..bins)
                    .map(|k| k as f32)
                    .take_while(|&k| k < to)
                    .map(|k| {
                        if k <= peak {
                            (k - from) / (peak - from)
                        } else {
                            (to - k) / (to - peak)
                        }
                    })
                    .collect();
                // (Made to add up to what a triangle of that width holds,
                // however few bins it is laid over: steady noise then
                // reads the same at any sample rate.)
                let all: f32 = weights.iter().sum();
                let fair = 0.5 * (to - from);
                // (But not for a band the spectrum ends in the first half
                // of: a few bins would stand for all that is not there.)
                if cut && to > bins as f32 && all < 0.5 * fair {
                    return (first, Vec::new());
                }
                (first, weights.iter().map(|w| w * fair / all.max(1e-6)).collect())
            })
            .collect();
    }

    /// Take in one hop. Every `EVERY` of them, the look they add up to.
    pub fn hear(&mut self, heard: &Heard) -> Option<Look> {
        if self.laid != (heard.mags.len(), heard.bin_hz) {
            self.lay_out(heard.mags.len(), heard.bin_hz);
            (self.sum, self.hops) = ([0.0; WIDTH], 0);
        }
        for (sum, (first, weights)) in self.sum.iter_mut().zip(&self.bands) {
            *sum += weights
                .iter()
                .zip(&heard.mags[*first..])
                .map(|(w, m)| w * m * m)
                .sum::<f32>();
        }
        for (sum, class) in self.sum[CLASSES..].iter_mut().zip(heard.classes) {
            *sum += class;
        }
        // (New sound is told as an amplitude: summed as power, like the
        // bands, and given back as an amplitude.)
        for (sum, flux) in self.sum[FLUX..].iter_mut().zip(heard.flux) {
            *sum += flux * flux;
        }
        if self.hops < EVERY / 2 {
            for (sum, flux) in self.sum[EARLY..].iter_mut().zip(heard.flux) {
                *sum += flux * flux;
            }
        }
        for (sum, semi) in self.sum[SEMIS..].iter_mut().zip(heard.semis) {
            *sum += semi;
        }
        for (hardest, hit) in self.sum[HITS..].iter_mut().zip(heard.hits) {
            *hardest = hardest.max(hit);
        }
        for (sum, measure) in self.sum[MEASURES..].iter_mut().zip(heard.measures) {
            *sum += measure;
        }
        // (The bass note is the last one heard, not a mean of pitches.)
        self.sum[SEMIS - 1] = heard.measures[7];
        self.hops += 1;
        if self.hops < EVERY {
            return None;
        }
        let mut look = std::mem::replace(&mut self.sum, [0.0; WIDTH]);
        self.hops = 0;
        let each = 1.0 / EVERY as f32;
        for sum in &mut look[..FLUX] {
            *sum *= each;
        }
        for sum in &mut look[FLUX..HITS] {
            *sum = (*sum * each).sqrt();
        }
        for sum in &mut look[MEASURES..SEMIS - 1] {
            *sum *= each;
        }
        for sum in &mut look[SEMIS..EARLY] {
            *sum *= each;
        }
        // (Out of the whole look, as the new sound is: the two halves'
        // powers add up to the look's.)
        for sum in &mut look[EARLY..] {
            *sum = (*sum * each).sqrt();
        }
        Some(look)
    }
}

impl Default for Looker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::super::analysis::Analysis;
    use super::super::band;
    use super::super::resample::Resampler;
    use super::super::ring::Tap;
    use super::*;

    fn heard<'a>(mags: &'a [f32], classes: &'a [f32; 12], flux: &'a [f32; 5]) -> Heard<'a> {
        Heard {
            mags,
            bin_hz: 48_000.0 / 4096.0,
            classes,
            semis: &[0.0; NOTES],
            flux,
            hits: [0.0; 4],
            measures: [0.0; 8],
        }
    }

    #[test]
    fn a_look_is_ten_hops_and_a_tone_stands_in_its_band() {
        let mut looker = Looker::new();
        let mut mags = vec![0.0f32; 2048];
        // A tone at 1 kHz, as the spectrum has one: three bins.
        let k = (1000.0 / (48_000.0 / 4096.0)) as usize;
        (mags[k - 1], mags[k], mags[k + 1]) = (0.5, 1.0, 0.5);
        let (classes, flux) = ([0.0; 12], [0.0; 5]);
        for _ in 0..EVERY - 1 {
            assert!(looker.hear(&heard(&mags, &classes, &flux)).is_none());
        }
        let look = looker.hear(&heard(&mags, &classes, &flux)).expect("a look");
        let loudest = (0..BANDS).max_by(|&a, &b| look[a].total_cmp(&look[b])).unwrap();
        let middle = hz(mel(SPAN_HZ.0) + (mel(SPAN_HZ.1) - mel(SPAN_HZ.0)) * (loudest + 1) as f32 / (BANDS + 1) as f32);
        assert!(
            (middle / 1000.0).log2().abs() < 0.1,
            "the loudest band is at {middle} Hz"
        );
        // All of its power is in the bands, and next to none far from it.
        let all: f32 = look[..BANDS].iter().sum();
        assert!((all / 1.5 - 1.0).abs() < 0.25, "the bands hold {all} of 1.5");
        assert!(look[0] < 1e-6 && look[BANDS - 1] < 1e-6);
    }

    #[test]
    fn steady_noise_reads_alike_in_every_band_at_any_rate() {
        // The same noise heard at 48 kHz and at 44.1 kHz (bins of another
        // width): each band holds the power of its own width in Hz.
        let level = |rate: f32| -> Look {
            let mut looker = Looker::new();
            let bin_hz = rate / 4096.0;
            // (A flat spectrum of the same density: power per Hz.)
            let mags = vec![(bin_hz / 10.0).sqrt(); 2048];
            let (classes, flux) = ([0.0; 12], [0.0; 5]);
            let mut look = None;
            for _ in 0..EVERY {
                look = looker.hear(&Heard {
                    bin_hz,
                    ..heard(&mags, &classes, &flux)
                });
            }
            look.expect("a look")
        };
        // (Of a slow device's, those its spectrum holds half of at least;
        // the rest are silent.)
        let whole = level(48_000.0);
        for (rate, heard) in [
            (44_100.0, BANDS),
            (32_000.0, BANDS),
            (24_000.0, 60),
            (16_000.0, 52),
            (8_000.0, 39),
        ] {
            let look = level(rate);
            for band in 0..BANDS {
                let (a, b) = (whole[band], look[band]);
                if band < heard {
                    assert!((a / b).ln().abs() < 0.15, "{rate} Hz, band {band}: {a} against {b}");
                } else {
                    assert_eq!(b, 0.0, "{rate} Hz, band {band}");
                }
            }
        }
    }

    #[test]
    fn a_slow_device_is_heard() {
        // A song as devices of every low rate would hand it over: a
        // Bluetooth headset's microphone runs at 8, 16 or 24 kHz.
        let mut song = band::song("house").audio;
        song.truncate(2 * 3 * band::RATE as usize);
        for rate in [8_000, 11_025, 12_000, 16_000, 22_050, 24_000, 32_000] {
            let mut music = Vec::new();
            Resampler::new(band::RATE, rate).process(&song, &mut music);
            let tap = Tap::new();
            tap.set_rate(rate);
            let mut a = Analysis::new();
            a.looks = Some(Vec::new());
            for piece in music.chunks(2 * rate as usize / 100) {
                tap.push_interleaved(piece, 2);
                a.update(Some(&tap), 0.01);
            }
            let looks = a.looks.take().unwrap();
            assert!(looks.len() > 2 * A_SECOND, "{rate} Hz: {} looks", looks.len());
            assert!(looks.iter().flatten().all(|v| v.is_finite()), "{rate} Hz");
            // A band wholly above the device's spectrum reads as silent;
            // one wholly inside it is heard.
            let half = rate as f32 / 2.0;
            let edge = |i: usize| {
                let (lo, hi) = (mel(SPAN_HZ.0), mel(SPAN_HZ.1));
                hz(lo + (hi - lo) * i as f32 / (BANDS + 1) as f32)
            };
            for band in 0..BANDS {
                let loudest = looks.iter().map(|look| look[band]).fold(0.0, f32::max);
                if edge(band) >= half {
                    assert_eq!(loudest, 0.0, "{rate} Hz, band {band}");
                } else if edge(band + 2) < 0.9 * half {
                    assert!(loudest > 0.0, "{rate} Hz, band {band}");
                }
            }
        }
    }

    #[test]
    fn at_the_usual_rates_the_bands_lie_as_they_did() {
        // As they were laid out when no spectrum was thought to end below
        // them: at 44.1 and 48 kHz, to the bit.
        for rate in [44_100.0f32, 48_000.0] {
            let (bins, bin_hz) = (2048usize, rate / 4096.0);
            let (lo, hi) = (mel(SPAN_HZ.0), mel(SPAN_HZ.1));
            let edge = |i: usize| hz(lo + (hi - lo) * i as f32 / (BANDS + 1) as f32) / bin_hz;
            let before = |b: usize| -> (usize, Vec<f32>) {
                let (from, peak, to) = (edge(b), edge(b + 1), edge(b + 2));
                let first = (from.ceil() as usize).clamp(1, bins);
                let weights: Vec<f32> = (first..bins)
                    .map(|k| k as f32)
                    .take_while(|&k| k < to)
                    .map(|k| {
                        if k <= peak {
                            (k - from) / (peak - from)
                        } else {
                            (to - k) / (to - peak)
                        }
                    })
                    .collect();
                let all: f32 = weights.iter().sum();
                (
                    first,
                    weights
                        .iter()
                        .map(|w| w * (0.5 * (to - from)) / all.max(1e-6))
                        .collect(),
                )
            };
            let mut looker = Looker::new();
            looker.lay_out(bins, bin_hz);
            assert_eq!(looker.bands.len(), BANDS);
            for (band, now) in looker.bands.iter().enumerate() {
                let then = before(band);
                let bits = |w: &[f32]| w.iter().map(|w| w.to_bits()).collect::<Vec<_>>();
                assert!(!now.1.is_empty(), "{rate} Hz, band {band}");
                assert_eq!((now.0, bits(&now.1)), (then.0, bits(&then.1)), "{rate} Hz, band {band}");
            }
        }
    }

    #[test]
    fn hits_are_the_hardest_and_new_sound_adds_as_power() {
        let mut looker = Looker::new();
        let mags = vec![0.0f32; 2048];
        let classes = [0.0; 12];
        let mut semis = [0.0; NOTES];
        semis[9] = 0.5;
        let mut look = None;
        for hop in 0..EVERY {
            // New sound in the first two hops, and in the band above it
            // in the last two.
            let flux = [(hop < 2) as u32 as f32, (hop >= EVERY - 2) as u32 as f32, 0.0, 0.0, 0.0];
            let mut h = heard(&mags, &classes, &flux);
            h.semis = &semis;
            h.hits[1] = [0.0, 0.4, 0.9, 0.0][hop % 4];
            h.measures[7] = 40.0 + hop as f32;
            look = looker.hear(&h);
        }
        let look = look.expect("a look");
        assert_eq!(look[HITS + 1], 0.9);
        let two = (2.0f32 / EVERY as f32).sqrt();
        assert!((look[FLUX] - two).abs() < 1e-6 && (look[FLUX + 1] - two).abs() < 1e-6);
        assert_eq!(look[SEMIS - 1], 49.0);
        // The single notes are a mean; and of the new sound, what came in
        // the look's first half is told apart.
        assert!((look[SEMIS + 9] - 0.5).abs() < 1e-6 && look[SEMIS + 8] == 0.0);
        assert!((look[EARLY] - two).abs() < 1e-6 && look[EARLY + 1] == 0.0);
    }
}
