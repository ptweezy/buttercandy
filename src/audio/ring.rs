//! Lock-free buffers shared between the audio threads and everything else.
//!
//! Samples are stored as `AtomicU32` bit patterns, which keeps both buffers
//! entirely in safe Rust: the audio callback never blocks, never allocates and
//! never waits for a lock.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

fn atomic_buf(len: usize) -> Box<[AtomicU32]> {
    (0..len).map(|_| AtomicU32::new(0)).collect()
}

/// A wait-free "most recent N samples" window of the audio, as mid (the
/// mono mix) and side (half the difference between left and right, which is
/// zero for a mono source).
///
/// Whichever thread is producing sound (playback, loopback capture, microphone)
/// writes here; the render thread reads the newest window once per frame. A
/// reader can observe a partially updated window, which is harmless for a
/// visualizer and is the price of never stalling the audio thread.
pub struct Tap {
    buf: Box<[AtomicU32]>,
    side: Box<[AtomicU32]>,
    mask: usize,
    written: AtomicU64,
    rate: AtomicU32,
}

impl Tap {
    /// (Over a second of sound at any rate up to 192 kHz.)
    const LEN: usize = 1 << 18;
    /// How many of the newest frames may be read: not quite all, as the
    /// oldest are written over while they are.
    pub const HOLDS: u64 = (Self::LEN - Self::LEN / 16) as u64;

    pub fn new() -> Self {
        Self {
            buf: atomic_buf(Self::LEN),
            side: atomic_buf(Self::LEN),
            mask: Self::LEN - 1,
            written: AtomicU64::new(0),
            rate: AtomicU32::new(48_000),
        }
    }

    pub fn set_rate(&self, hz: u32) {
        self.rate.store(hz.max(1), Ordering::Relaxed);
    }

    pub fn rate(&self) -> u32 {
        self.rate.load(Ordering::Relaxed)
    }

    /// Push interleaved frames, as mid and side (the first two channels are
    /// left and right). Single writer at a time.
    ///
    /// A sample that is no number, as a broken file or another program may
    /// hold, is taken for silence, and one far past full scale (1) is cut
    /// off: the levels that the ear keeps would not come down from either
    /// again, and it would be deaf from there on.
    pub fn push_interleaved(&self, data: &[f32], channels: usize) {
        let sane = |x: f32| if x.is_finite() { x.clamp(-8.0, 8.0) } else { 0.0 };
        let channels = channels.max(1);
        let mut w = self.written.load(Ordering::Relaxed);
        for frame in data.chunks_exact(channels) {
            let (mid, side) = if channels == 1 {
                (sane(frame[0]), 0.0)
            } else {
                let (left, right) = (sane(frame[0]), sane(frame[1]));
                ((left + right) * 0.5, (left - right) * 0.5)
            };
            let at = w as usize & self.mask;
            self.buf[at].store(mid.to_bits(), Ordering::Relaxed);
            self.side[at].store(side.to_bits(), Ordering::Relaxed);
            w = w.wrapping_add(1);
        }
        self.written.store(w, Ordering::Release);
    }

    /// How many frames have been pushed so far, all told.
    pub fn written(&self) -> u64 {
        self.written.load(Ordering::Acquire)
    }

    /// Hand `each` the frames from `from` up to `to` (counts of frames
    /// pushed), oldest first, each as mid and side. They should be among
    /// the newest `LEN`: older ones have been written over.
    pub fn each(&self, from: u64, to: u64, mut each: impl FnMut(f32, f32)) {
        let mut at = from;
        while at != to {
            let i = at as usize & self.mask;
            let (mid, side) = (
                self.buf[i].load(Ordering::Relaxed),
                self.side[i].load(Ordering::Relaxed),
            );
            each(f32::from_bits(mid), f32::from_bits(side));
            at = at.wrapping_add(1);
        }
    }
}

/// Single-producer / single-consumer ring of `f32` samples.
pub struct SpscRing {
    buf: Box<[AtomicU32]>,
    mask: usize,
    head: AtomicUsize,
    tail: AtomicUsize,
}

impl SpscRing {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.next_power_of_two();
        Self {
            buf: atomic_buf(cap),
            mask: cap - 1,
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    /// How many samples it holds when full.
    pub fn capacity(&self) -> usize {
        self.buf.len()
    }

    pub fn len(&self) -> usize {
        self.head
            .load(Ordering::Acquire)
            .wrapping_sub(self.tail.load(Ordering::Acquire))
    }

    /// Producer side. Returns how many samples were accepted.
    pub fn push(&self, data: &[f32]) -> usize {
        let head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);
        let n = data.len().min(self.buf.len() - head.wrapping_sub(tail));
        for (i, s) in data[..n].iter().enumerate() {
            self.buf[head.wrapping_add(i) & self.mask].store(s.to_bits(), Ordering::Relaxed);
        }
        self.head.store(head.wrapping_add(n), Ordering::Release);
        n
    }

    /// Consumer side. Returns how many samples were written to `out`.
    pub fn pop(&self, out: &mut [f32]) -> usize {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);
        let n = out.len().min(head.wrapping_sub(tail));
        for (i, o) in out[..n].iter_mut().enumerate() {
            *o = f32::from_bits(self.buf[tail.wrapping_add(i) & self.mask].load(Ordering::Relaxed));
        }
        self.tail.store(tail.wrapping_add(n), Ordering::Release);
        n
    }

    /// Consumer side: drop everything currently queued.
    pub fn clear(&self) {
        self.tail.store(self.head.load(Ordering::Acquire), Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_round_trips_across_the_wrap() {
        let ring = SpscRing::new(8);
        let mut out = [0.0; 8];
        for round in 0..10 {
            let data: Vec<f32> = (0..5).map(|i| (round * 5 + i) as f32).collect();
            assert_eq!(ring.push(&data), 5);
            assert_eq!(ring.pop(&mut out), 5);
            assert_eq!(&out[..5], &data[..]);
        }
        assert_eq!(ring.push(&[1.0; 12]), 8);
        assert_eq!(ring.len(), 8);
        ring.clear();
        assert_eq!(ring.len(), 0);
    }

    /// Nothing that is no number gets in, nor anything so loud that the ear
    /// would be deaf after it.
    #[test]
    fn what_is_no_sound_is_kept_out() {
        let tap = Tap::new();
        let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, -1e30, 0.5];
        tap.push_interleaved(&bad, 1);
        tap.push_interleaved(&[f32::NAN, 1.0, 0.25, f32::INFINITY], 2);
        let mut kept = Vec::new();
        tap.each(0, tap.written(), |mid, side| kept.push((mid, side)));
        let mids: Vec<f32> = kept.iter().map(|k| k.0).collect();
        assert_eq!(mids, [0.0, 0.0, 0.0, 8.0, -8.0, 0.5, 0.5, 0.125]);
        assert_eq!((kept[6].1, kept[7].1), (-0.5, 0.125));
    }

    #[test]
    fn tap_returns_newest_window() {
        let tap = Tap::new();
        let data: Vec<f32> = (0..100).map(|i| i as f32 / 64.0).collect();
        tap.push_interleaved(&data, 1);
        let newest = |tap: &Tap| {
            let (mut mids, mut sides) = (Vec::new(), Vec::new());
            tap.each(tap.written() - 4, tap.written(), |mid, side| {
                mids.push(mid);
                sides.push(side);
            });
            (mids, sides)
        };
        assert_eq!(tap.written(), 100);
        assert_eq!(newest(&tap).0, [96.0, 97.0, 98.0, 99.0].map(|i| i / 64.0));
        tap.push_interleaved(&[1.0, 3.0, 5.0, 7.0], 2);
        // Mono frames have no side; stereo ones half their difference.
        let mids = vec![98.0 / 64.0, 99.0 / 64.0, 2.0, 6.0];
        assert_eq!(newest(&tap), (mids, vec![0.0, 0.0, -1.0, -1.0]));
    }
}
