//! A small radix-2 FFT, enough for one spectrum per frame.

use std::f32::consts::PI;

pub struct Fft {
    n: usize,
    /// The places that trade what they hold where the samples are put in
    /// bit-reversed order.
    swaps: Vec<(u32, u32)>,
    /// Each stage's turns: one for the first stage, then twice as many for
    /// each after it. (Kept side by side, a stage's loop runs straight down
    /// them, and so is worked out several pairs at a time.)
    cos: Vec<f32>,
    sin: Vec<f32>,
    window: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
}

impl Fft {
    /// `n` must be a power of two.
    pub fn new(n: usize) -> Self {
        assert!(n.is_power_of_two() && n >= 4);
        let bits = n.trailing_zeros();
        let mut swaps = Vec::with_capacity(n / 2);
        for i in 0..n as u32 {
            let j = i.reverse_bits() >> (32 - bits);
            if i < j {
                swaps.push((i, j));
            }
        }
        let angle = |k: usize| 2.0 * PI * k as f32 / n as f32;
        // (A stage's turns are every other one of the next stage's.)
        let turns = |of: fn(f32) -> f32| {
            let last: Vec<f32> = (0..n / 2).map(|k| of(angle(k))).collect();
            let mut all = Vec::with_capacity(n - 1);
            for stage in 0..bits {
                all.extend(last.iter().step_by((n / 2) >> stage));
            }
            all
        };
        // Hann window.
        let window = (0..n).map(|i| 0.5 - 0.5 * angle(i).cos()).collect();
        Self {
            n,
            swaps,
            cos: turns(f32::cos),
            sin: turns(f32::sin),
            window,
            re: vec![0.0; n],
            im: vec![0.0; n],
        }
    }

    pub fn len(&self) -> usize {
        self.n
    }

    /// Windowed magnitude spectrum of `samples` (length `n`) into `out`
    /// (length `n / 2`), scaled so a full-scale sine reads 1.0.
    pub fn magnitudes(&mut self, samples: &[f32], out: &mut [f32]) {
        self.transform(samples);
        // The Hann window has a coherent gain of 0.5, so a unit sine peaks at n/4.
        let norm = 4.0 / self.n as f32;
        for ((o, re), im) in out.iter_mut().zip(&self.re[..self.n / 2]).zip(&self.im) {
            *o = (re * re + im * im).sqrt() * norm;
        }
    }

    /// The same, and the complex spectrum too (each bin's real and imaginary
    /// parts, on the same scale), for comparing two channels bin by bin.
    pub fn spectrum(&mut self, samples: &[f32], mags: &mut [f32], re: &mut [f32], im: &mut [f32]) {
        self.magnitudes(samples, mags);
        let norm = 4.0 / self.n as f32;
        for (to, from) in [(re, &self.re), (im, &self.im)] {
            for (to, from) in to.iter_mut().zip(&from[..self.n / 2]) {
                *to = from * norm;
            }
        }
    }

    /// The transform of `samples`, windowed, up to half the sample rate: the
    /// first half of `re` and `im`. (The second is left unfinished.)
    fn transform(&mut self, samples: &[f32]) {
        let n = self.n;
        let (re, im) = (&mut self.re, &mut self.im);
        // Of nothing there is nothing to add up: in silence, and between the
        // channels of what has only one.
        if nothing(&samples[..n]) {
            re.fill(0.0);
            im.fill(0.0);
            return;
        }
        for ((re, sample), window) in re.iter_mut().zip(&samples[..n]).zip(&self.window) {
            *re = sample * window;
        }
        im.fill(0.0);
        // The earlier half of the stages, with the samples in the order they
        // came: there a turn is shared by a whole stretch of pairs, longest
        // where a stage has fewest. Then the later half in bit-reversed
        // order, where a stretch runs down all of a stage's turns. Either
        // way the loops are long, and the sums the same.
        let stages = n.trailing_zeros();
        let (early, late) = (0..stages / 2, stages / 2..stages - 1);
        for stage in early {
            let turns = 1usize << stage;
            let (re, im) = (re.chunks_exact_mut(n / turns), im.chunks_exact_mut(n / turns));
            for (i, (re, im)) in re.zip(im).enumerate() {
                // (The stretches come in the order of the turns' own bits
                // reversed. In two shifts, as the first stage's would be by
                // every bit there is.)
                let k = turns - 1 + (i.reverse_bits() >> 1 >> (usize::BITS - 1 - stage));
                let ((ra, rb), (ia, ib)) = (re.split_at_mut(n / turns / 2), im.split_at_mut(n / turns / 2));
                turn(ra, ia, rb, ib, self.cos[k], self.sin[k]);
            }
        }
        for &(i, j) in &self.swaps {
            re.swap(i as usize, j as usize);
            im.swap(i as usize, j as usize);
        }
        for stage in late {
            let half = 1usize << stage;
            let (cos, sin) = (&self.cos[half - 1..][..half], &self.sin[half - 1..][..half]);
            for (re, im) in re.chunks_exact_mut(2 * half).zip(im.chunks_exact_mut(2 * half)) {
                let ((ra, rb), (ia, ib)) = (re.split_at_mut(half), im.split_at_mut(half));
                turn_each(ra, ia, rb, ib, cos, sin);
            }
        }
        // The last stage, of which only the first half is asked for.
        let half = n / 2;
        let ((ra, rb), (ia, ib)) = (re.split_at_mut(half), im.split_at_mut(half));
        finish(
            ra,
            ia,
            rb,
            ib,
            &self.cos[half - 1..][..half],
            &self.sin[half - 1..][..half],
        );
    }
}

/// Whether every one of the samples is 0 (and none a zero from below, which
/// adds up otherwise).
fn nothing(samples: &[f32]) -> bool {
    // (A few at a time: a loop that might end at every one is a slow one.)
    let zeros = |some: &[f32]| some.iter().fold(0, |any, x| any | x.to_bits()) == 0;
    samples.chunks(64).all(zeros)
}

/// The sum and the difference of `a` and `b` turned by (`c`, `s`), in their
/// places.
#[inline(always)]
fn pair(ra: &mut f32, ia: &mut f32, rb: &mut f32, ib: &mut f32, c: f32, s: f32) {
    let tr = *rb * c + *ib * s;
    let ti = *ib * c - *rb * s;
    *rb = *ra - tr;
    *ib = *ia - ti;
    *ra += tr;
    *ia += ti;
}

// (These three are functions of their own so that the compiler knows their
// slices to be apart, and so can take several pairs at a time.)

/// Pairs that share one turn.
#[inline(never)]
fn turn(ra: &mut [f32], ia: &mut [f32], rb: &mut [f32], ib: &mut [f32], c: f32, s: f32) {
    for (((ra, ia), rb), ib) in ra.iter_mut().zip(ia).zip(rb).zip(ib) {
        pair(ra, ia, rb, ib, c, s);
    }
}

/// Pairs with a turn each.
#[inline(never)]
fn turn_each(ra: &mut [f32], ia: &mut [f32], rb: &mut [f32], ib: &mut [f32], c: &[f32], s: &[f32]) {
    for (((((ra, ia), rb), ib), c), s) in ra.iter_mut().zip(ia).zip(rb).zip(ib).zip(c).zip(s) {
        pair(ra, ia, rb, ib, *c, *s);
    }
}

/// The same, but only their sums.
#[inline(never)]
fn finish(ra: &mut [f32], ia: &mut [f32], rb: &[f32], ib: &[f32], c: &[f32], s: &[f32]) {
    for (((((ra, ia), rb), ib), c), s) in ra.iter_mut().zip(ia).zip(rb).zip(ib).zip(c).zip(s) {
        *ra += rb * c + ib * s;
        *ia += ib * c - rb * s;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_lands_in_its_bin_at_unit_magnitude() {
        let n = 1024;
        let mut fft = Fft::new(n);
        let bin = 37;
        let samples: Vec<f32> = (0..n)
            .map(|i| (2.0 * PI * bin as f32 * i as f32 / n as f32).sin())
            .collect();
        let mut out = vec![0.0; n / 2];
        fft.magnitudes(&samples, &mut out);
        let peak = out.iter().cloned().fold(0.0, f32::max);
        assert!((out[bin] - 1.0).abs() < 1e-3, "bin magnitude {}", out[bin]);
        assert_eq!(peak, out[bin]);
        assert!(out[bin + 5] < 1e-3);
    }

    /// The transform as a textbook has it, a pair at a time.
    fn plain(samples: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let n = samples.len();
        let angle = |k: usize| 2.0 * PI * k as f32 / n as f32;
        // (Apart, as they are in `new`: a system may round the two otherwise
        // when it is asked for both at once.)
        let cos: Vec<f32> = (0..n / 2).map(|k| angle(k).cos()).collect();
        let sin: Vec<f32> = (0..n / 2).map(|k| angle(k).sin()).collect();
        let (mut re, mut im) = (vec![0.0f32; n], vec![0.0f32; n]);
        for (i, sample) in samples.iter().enumerate() {
            re[i.reverse_bits() >> (usize::BITS - n.trailing_zeros())] = sample * (0.5 - 0.5 * angle(i).cos());
        }
        let mut half = 1;
        while half < n {
            for start in (0..n).step_by(2 * half) {
                for k in 0..half {
                    let (c, s) = (cos[k * (n / 2 / half)], sin[k * (n / 2 / half)]);
                    let (a, b) = (start + k, start + k + half);
                    let tr = re[b] * c + im[b] * s;
                    let ti = im[b] * c - re[b] * s;
                    (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                    re[a] += tr;
                    im[a] += ti;
                }
            }
            half *= 2;
        }
        (re, im)
    }

    /// Several pairs at a time and in another order, the sums are still the
    /// textbook's, to the last bit.
    #[test]
    fn the_sums_are_the_textbooks() {
        let mut seed = 1u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 23) as f32 - 1.0
        };
        let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        for n in (2..=14).map(|bits| 1usize << bits) {
            let mut fft = Fft::new(n);
            let (mut mags, mut re, mut im) = (vec![0.0; n / 2], vec![0.0; n / 2], vec![0.0; n / 2]);
            // Noise, a hush close to nothing at all, a click in silence, and
            // silence (the last of it from below).
            let loud: Vec<f32> = (0..n).map(|_| noise()).collect();
            let hush = loud.iter().map(|x| x * 1e-38).collect();
            let mut click = vec![-0.0; n];
            click[n / 3] = 1.0;
            let (silence, mut below) = (vec![0.0; n], vec![0.0; n]);
            below[n - 1] = -0.0;
            for samples in [loud, hush, click, silence, below] {
                fft.spectrum(&samples, &mut mags, &mut re, &mut im);
                let (want_re, want_im) = plain(&samples);
                let norm = 4.0 / n as f32;
                let scaled = |v: &[f32]| v[..n / 2].iter().map(|x| x * norm).collect::<Vec<_>>();
                let want: Vec<f32> = (0..n / 2)
                    .map(|k| (want_re[k] * want_re[k] + want_im[k] * want_im[k]).sqrt() * norm)
                    .collect();
                assert_eq!(bits(&mags), bits(&want), "{n}");
                assert_eq!(bits(&re), bits(&scaled(&want_re)), "{n}");
                assert_eq!(bits(&im), bits(&scaled(&want_im)), "{n}");
            }
        }
    }
}
