//! Turns raw samples into the signals the shaders consume: a log-frequency
//! spectrum, a stabilized waveform, band energies, a beat pulse and per-band
//! onsets, brightness, the harmony (chroma, and the chord and key), the grid
//! the music is played on (tempo, beat and bar), the stereo image, and a
//! scrolling spectrogram.

use std::f32::consts::{FRAC_PI_4, TAU};
use std::sync::{Arc, LazyLock};

use super::ahead::Ahead;
use super::drums::{self, Drums, Heed, LowEnd, Word};
use super::feel::Feel;
use super::fft::Fft;
use super::form::Form;
use super::grid::{self, Grid};
use super::harmony::Harmony;
use super::looks::Look;
use super::looks::{self, Heard, LOWEST, Looker, NOTES};
use super::mind::{self, Mind};
use super::net::{Follower, Net};
use super::ring::Tap;
use super::sense::Sense;
use super::survey::Known;
use super::{arc, hearing, level, phrase, pull, roles, tune};

/// Width of the audio texture: log-spaced spectrum bins / waveform samples.
pub const BINS: usize = 512;
/// Rows in the audio texture: spectrum, waveform, peak-hold, fast spectrum,
/// chroma, pan and focus.
pub const ROWS: usize = 7;
/// Texels each pitch class fills in the chroma row. Wide blocks, so a
/// linearly filtered lookup at a block's center never blends its neighbors.
pub const CHROMA_TEXELS: usize = BINS / 12;
/// The age reported for an onset that has not happened (yet, or for a while).
pub const AGE_CAP: f32 = 10.0;
/// Spectrogram history texture size (frequency x time).
pub const HIST_W: usize = 128;
pub const HIST_H: usize = 256;

const HIST_RATE: f32 = 60.0;
/// For how long after whoever plays the music has said that the same song
/// goes on the mind is not asked whether another has begun, in seconds.
const SAME_FOR: f32 = 8.0;
/// How long a silence the mind hears through, in seconds, and how much
/// power in a look counts as sound. After a longer one the mind begins
/// again from nothing, as when the app is started, and is shown nothing
/// until there is sound: it was taught on music from its first sound, and
/// through silences of up to 18 seconds (`LONGEST` in teach/streams.py).
const FORGET: f32 = 20.0;
const SOUND: f32 = 1e-8;
/// How much of the way toward what the mind says of who is playing the
/// shown value goes, a look (a second and a half to get most of the way).
const PLAYING: f32 = 0.033;
/// How often the music is listened to, in seconds: its own pace, whatever
/// the picture's frame rate. (A whole number of samples, so near this.)
pub const PACE: f64 = 0.005;
/// The most music listened to in one frame of the picture, in seconds.
/// Where the picture stood still and more has arrived, the rest waits for
/// the next frames: a second of it is caught up with in three, and none of
/// them is held up for long (hearing a second of music takes a laptop some
/// 30 ms).
const CATCH_UP: f64 = 0.4;
/// How much may wait, in seconds: where the picture stood still for longer
/// (a window that was hidden), it goes on from the newest of it.
const BEHIND: f64 = 1.5;
/// The loudest any part of the spectrum may be for the sound to count as
/// silence: 68 dB under full scale, about where the picture's spectrum
/// begins to show anything.
const QUIET: f32 = 3.87e-4;
/// After a silence, how long the music may have sounded before the grid is
/// told that there is any, in seconds: until `idle` has fallen from 1 to one
/// half (ln 2 / 6 of a second), and the hops on either side of that.
const HELD_BACK: f32 = 0.13;
const F_MIN: f32 = 30.0;
const F_MAX: f32 = 16_000.0;
const DB_FLOOR: f32 = -70.0;
const DB_CEIL: f32 = -12.0;
/// Of so small a share of the ambient motion (see `idle`), not one texel of
/// the waveform's row or the stereo rows shows a trace.
const UNSEEN: f32 = 1e-16;
/// And where `idle` is less than this much of what a bar of the spectrum
/// shows, the motion no longer changes that bar, not even in its last bit.
/// (None of the three is ever over 1.)
const LOST: f32 = 1e-8;
/// How long a note waits before it counts, in seconds.
const CONFIRM: f32 = 0.02;
/// How soon after one another two snares or two hats may be, in seconds,
/// when every hit counts (at full reactivity: at none, two and a half
/// times as long).
const SNARES_APART: f32 = 0.12;
const HATS_APART: f32 = 0.07;
/// How soon after one another two kicks may be, in seconds: 0.08, and a
/// hair over. (The sound is looked at every [`PACE`], and at most sample
/// rates 16 looks come to 0.08 s on the nose: the hair is so that those
/// 16 are still too soon whichever way the sum of them is rounded.)
const KICKS_APART: f32 = 0.0801;
/// How long after a kick the low end is still taken for the kick's swell,
/// and no reading of the bass line is taken, in seconds: 0.1, and a hair
/// over, as `KICKS_APART` is over 0.08 (here it is 20 looks).
const KICK_SWELL: f32 = 0.1001;
/// How much surer of a snare or a hat the drum net has to be with no
/// reactivity than with all of it; and how hard one has to be with none,
/// beside the hardest of late, to count at all (with all of it, every
/// one does).
const WARY: f32 = 0.3;
const ACCENT: f32 = 0.9;
/// How long a hit in the low end may stay in doubt, kick or bass note, in
/// seconds. See [`Onset::settle`].
const DOUBT: f32 = 0.03;
/// How many times the weight its overtones account for a bass note may
/// bring to the low end. With more than that, a kick landed with it.
const HEFT: f32 = 2.2;
/// How long the weight of the kicks is remembered after the last of them,
/// in seconds.
const KICK_MEMORY: f32 = 30.0;
/// How long the tune has to keep a level for it to count, in seconds.
const HOLD: f32 = 0.055;
/// The range a note's partials are listened for in, Hz: above the low notes
/// of the bass and of chords, and below where the hats' sizzle begins.
const NOTE_HZ: (f32, f32) = (290.0, 4000.0);
/// The knee of the scale a partial's rise is measured on, as a share of the
/// whole mix's amplitude: a partial much louder than this counts by how
/// many times over it grew, and one much quieter hardly counts.
const NOTE_KNEE: f32 = 0.001;
/// How many times what is usual around it (the middle of the bins from 3 to
/// `AROUND` either side) a peak of the spectrum must stand to count as a
/// partial at all, rather than a crest of noise; and to count in full.
const PROMINENCE: (f32, f32) = (3.0, 6.0);
const AROUND: usize = 20;
/// How far a partial may wander and still be the one that was sounding, as
/// a share of its frequency: a vibrato's reach, half a semitone either way.
const WANDER: f32 = 0.03;
/// How much a partial must rise on its own to count at all (on the log
/// scale): many partials each rising a little are a swell, not a note.
const NOTE_DEAD: f32 = 0.1;
/// How much new tonal sound it takes at the least for a note (the sum of
/// the partials' rises), on top of what is usual lately.
const NOTE_LEAST: f32 = 0.6;
/// The shortest time between two notes, in seconds.
const NOTE_GAP: f32 = 0.05;
/// How long ago the sound a note's partials are measured against stood, in
/// seconds: as long as the trail the drums are measured against lags.
const NOTE_LAG: f32 = 0.03;
/// How fast the most that stood where a partial is falls away, in seconds.
const NOTE_HOLD: f32 = 0.4;

/// How many samples the spectrum is taken of at a time: 85 ms of them at
/// 48 kHz, and near that at other rates. (With as many on the slowest
/// devices too, a headset's microphone, which hands over 16,000 a second,
/// was heard a quarter of a second at a time, and the beat told a tenth of a
/// second late.)
pub(super) fn window(rate: u32) -> usize {
    match rate {
        0..=9_000 => 512,
        9_001..=17_000 => 1024,
        17_001..=30_000 => 2048,
        30_001..=50_000 => 4096,
        50_001..=100_000 => 8192,
        _ => 16384,
    }
}

/// How many samples are at hand at the least, however few the window takes:
/// the scope looks for a place in them to begin (`show`), and the drum nets
/// were taught on spectra of as many (`long`).
pub(super) const AT_HAND: usize = 4096;

fn bin_of(freq: f32) -> usize {
    let x = (freq / F_MIN).ln() / (F_MAX / F_MIN).ln();
    (x.clamp(0.0, 1.0) * BINS as f32) as usize
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// One percussive voice of the music, and the detector behind it: it fires
/// when more new sound arrives in its band than has been arriving lately
/// (spectral flux).
///
/// The detector works on linear amplitude, relative to the band's own recent
/// peak. The spectrum the shaders see is compressed for display, and on that
/// scale a kick landing on top of a bass note barely registers; here it
/// towers over it, while a quiet hi-hat still counts in a band that holds
/// nothing else.
pub struct Onset {
    /// 1.0 on a hit, decaying toward 0.
    pub pulse: f32,
    /// Number of hits so far.
    pub count: f32,
    /// Seconds since each of the last four hits, newest first, capped at
    /// [`AGE_CAP`]. Four, so a ripple can outlive the hits that follow it.
    /// (By the picture's clock: see [`Onset::show`].)
    pub ages: [f32; 4],
    /// How hard each of those four hits was, 0..1, against the hardest
    /// lately: a ghost note is small, an accent is 1.
    pub hits: [f32; 4],
    /// The same by the music's own time: how much of it has been listened
    /// to since each hit.
    heard: [f32; 4],
    hz: (f32, f32),
    /// The shortest time between two hits, in seconds.
    gap: f32,
    /// How fast the pulse decays, per second.
    decay: f32,
    /// The band's amplitude at its loudest lately.
    peak: f32,
    /// Running statistics of the flux, for the adaptive threshold.
    mean: f32,
    var: f32,
    /// Seconds since the detector last triggered, whoever took the hit.
    since: f32,
    /// The flux of the hardest hit lately, which strengths are measured by.
    hardest: f32,
    /// The flux as a fraction of what it takes to trigger, at its most
    /// over all that was listened to for the picture's last frame (`fresh`
    /// until the first of it has been).
    near: f32,
    fresh: bool,
    /// The last frame's flux (kept for notes, which fire as it climbs).
    was: f32,
    /// Whether the new sound of the last note still stands out: the next
    /// fires only once it has fallen back. (Kept for notes.)
    sounding: bool,
    /// A low hit not yet told apart, kick or bass note.
    doubt: Option<Doubt>,
    /// The last hit that turned out to be a bass note: how much new sound
    /// came with it, and how long ago that was.
    passed: (f32, f32),
}

/// A hit in the low end that may be a kick or a bass note.
#[derive(Clone, Copy)]
struct Doubt {
    /// How hard the detector was hit.
    strength: f32,
    /// How much new sound the low end has held since, at most.
    weight: f32,
    /// How much a bass note's overtones have accounted for, at most.
    overtones: f32,
    /// How much longer it may stay in doubt, in seconds, and how much new
    /// sound the low end held when that wait began.
    wait: f32,
    from: f32,
    /// Whether it has been recorded as a kick meanwhile.
    struck: bool,
}

/// What a hit in the low end turned out to be.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Low {
    /// A kick and nothing else.
    Kick,
    /// A kick that landed together with a bass note.
    Both,
    /// A bass note.
    Note,
}

impl Onset {
    /// How near this frame came to a hit: its flux as a fraction of what it
    /// takes to trigger, at its most over what was listened to for it.
    pub fn nearness(&self) -> f32 {
        self.near
    }

    /// Note how near to a hit the flux now came.
    fn near(&mut self, nearness: f32) {
        self.near = if std::mem::take(&mut self.fresh) {
            nearness
        } else {
            self.near.max(nearness)
        };
    }

    /// Tell the picture how old the hits are: `lead` seconds have passed,
    /// by its clock, since the last of the music that was listened to. The
    /// pulse is 1 as a hit sounds and dies away from there.
    fn show(&mut self, lead: f32) {
        for (age, heard) in self.ages.iter_mut().zip(self.heard) {
            *age = if heard < AGE_CAP {
                (heard + lead).min(AGE_CAP)
            } else {
                AGE_CAP
            };
        }
        self.pulse = if self.ages[0] < AGE_CAP {
            (-self.ages[0] * self.decay).exp()
        } else {
            0.0
        };
    }

    fn new(lo_hz: f32, hi_hz: f32, gap: f32, decay: f32) -> Self {
        Self {
            pulse: 0.0,
            count: 0.0,
            ages: [AGE_CAP; 4],
            hits: [0.0; 4],
            heard: [AGE_CAP; 4],
            hz: (lo_hz, hi_hz),
            gap,
            decay,
            peak: 0.0,
            mean: 0.0,
            var: 0.0,
            since: AGE_CAP,
            hardest: 0.0,
            near: 0.0,
            fresh: true,
            was: 0.0,
            sounding: false,
            doubt: None,
            passed: (0.0, AGE_CAP),
        }
    }

    /// Let `dt` of the music pass: the hits grow older.
    fn tick(&mut self, dt: f32) {
        for age in &mut self.heard {
            *age = (*age + dt).min(AGE_CAP);
        }
        self.since = (self.since + dt).min(AGE_CAP);
        self.passed.1 = (self.passed.1 + dt).min(AGE_CAP);
    }

    /// Run the detector for this frame. Returns how hard the band was hit
    /// (0..1), if it was; whether that counts as this voice's hit is for the
    /// caller to decide and to record with [`Onset::strike`].
    ///
    /// `mags` is the FFT magnitude spectrum, `bin_hz` wide per bin, and `rise`
    /// how far each bin stands above where it was a moment ago. `floor` is
    /// the quietest peak worth measuring against, so a band with next to
    /// nothing in it does not fire on its own noise. `keen` (0..1) is how
    /// readily to fire: at 1 every onset counts; lower, only the more
    /// prominent ones do, and no faster than a longer gap apart, so a busy
    /// hi-hat line thins out to its accents.
    fn probe(&mut self, mags: &[f32], rise: &[f32], bin_hz: f32, floor: f32, keen: f32, dt: f32) -> Option<f32> {
        self.tick(dt);
        let k0 = ((self.hz.0 / bin_hz).round() as usize).clamp(1, mags.len() - 1);
        let k1 = ((self.hz.1 / bin_hz).round() as usize).clamp(k0, mags.len() - 1);
        let norm = |v: &[f32]| v[k0..=k1].iter().map(|x| x * x).sum::<f32>().sqrt();
        self.peak = norm(mags).max(self.peak * (-dt * 0.5).exp());
        // Bin by bin, so a clap still counts while the pad under it ducks.
        let flux = norm(rise) / self.peak.max(floor);
        let a = 1.0 - (-dt / 0.9).exp();
        self.mean += (flux - self.mean) * a;
        self.var += ((flux - self.mean).powi(2) - self.var) * a;

        let reluctance = 1.0 - keen.clamp(0.0, 1.0);
        let threshold = self.mean + self.var.sqrt() + 0.15 + 0.08 * reluctance;
        self.near(flux / threshold);
        self.hardest *= (-dt * 0.15).exp();
        if flux > threshold && self.since > self.gap * (1.0 + 1.5 * reluctance) {
            self.since = 0.0;
            self.hardest = self.hardest.max(flux);
            Some((flux / self.hardest).clamp(0.2, 1.0))
        } else {
            None
        }
    }

    /// Judge a frame's new tonal sound (see [`tonal_flux`]) for a note,
    /// against what has been usual lately. Returns how hard the note was
    /// struck (0..1), if one was: on the frame the new sound first stands
    /// out, as it climbs, and no sooner than `NOTE_GAP` after the last.
    /// `keen` is as for [`Onset::probe`]. (The hits grow older by `tick`,
    /// called each frame whether or not there was new sound.)
    fn judge(&mut self, flux: f32, keen: f32, dt: f32) -> Option<f32> {
        let a = 1.0 - (-dt / 0.9).exp();
        self.mean += (flux - self.mean) * a;
        self.var += ((flux - self.mean).powi(2) - self.var) * a;
        let reluctance = 1.0 - keen.clamp(0.0, 1.0);
        let threshold = self.mean + 0.5 * self.var.sqrt() + NOTE_LEAST * (1.0 + 0.5 * reluctance);
        self.near(flux / threshold);
        self.hardest *= (-dt * 0.15).exp();
        let climbing = flux >= self.was;
        self.was = flux;
        // (A note whose sound comes in slowly stands out for a while, and
        // may climb more than once as it does: it is still one note.)
        let stands = flux > threshold;
        let fire = stands && climbing && !self.sounding && self.since > NOTE_GAP;
        self.sounding = stands && (self.sounding || fire);
        if fire {
            self.since = 0.0;
            self.hardest = self.hardest.max(flux);
            Some((flux / self.hardest).clamp(0.2, 1.0))
        } else {
            None
        }
    }

    /// Tell a hit in the low end apart, kick or bass note, and record it if
    /// it is a kick. `fired` is what [`Onset::probe`] made of this frame
    /// and `before` what the detector remembered going into it; `weight` is
    /// how much new sound there is in the low end, `heavy` whether that is
    /// as much as the kicks have brought lately, and `born` the ladder in
    /// the new sound, if there is one. Returns what was found out, once it
    /// is: the weight of the hit and what it was (a bass note only if it
    /// had been recorded as a kick all the same).
    ///
    /// A bass note is a low hit too, and a plucked one lands as suddenly
    /// as a kick. What tells them apart is that a note brings its overtones
    /// with it, a whole ladder of them, and a drum does not. So a low hit
    /// with a ladder born alongside is a bass note, unless there is more
    /// weight in it than the note accounts for: then a kick landed with
    /// the note. In its first instant not even a note has a ladder (there
    /// has not been time for one wave of it), so a hit waits a moment for
    /// one to show. But not if it is as heavy as the kicks have been: then
    /// it is recorded at once, as every kick after the first is, and the
    /// moment after only shows whether that was right.
    fn settle(
        &mut self,
        fired: Option<f32>,
        before: (f32, f32),
        weight: f32,
        heavy: bool,
        born: &Ladder,
        dt: f32,
    ) -> Option<(f32, Low)> {
        let mut hit = match (self.doubt.take(), fired) {
            (Some(hit), _) => hit,
            // The bass note that was let pass, still arriving.
            (None, Some(_)) if self.passed.1 < self.gap && weight < 1.5 * self.passed.0 => {
                (self.since, self.hardest) = before;
                return None;
            }
            (None, Some(strength)) => Doubt {
                strength,
                weight: 0.0,
                overtones: 0.0,
                wait: DOUBT + dt,
                from: 0.0,
                struck: false,
            },
            (None, None) => return None,
        };
        // (A hit that is still landing has not begun its wait: it begins
        // again each time the hit has grown to three times what it was.)
        if weight > 3.0 * hit.from {
            (hit.wait, hit.from) = (DOUBT + dt, weight);
        }
        hit.weight = hit.weight.max(weight);
        hit.overtones = hit.overtones.max(born.note().unwrap_or(0.0));
        hit.wait -= dt;
        if heavy && !hit.struck {
            self.strike(hit.strength);
            hit.struck = true;
        }
        if hit.weight <= HEFT * hit.overtones {
            if hit.struck {
                return Some((hit.weight, Low::Note));
            }
            // Not this detector's hit: a kick may follow at once, if it
            // is plainly more than the note was.
            self.passed = (hit.weight, 0.0);
            self.since = AGE_CAP;
            return None;
        }
        if hit.wait > 0.0 {
            self.doubt = Some(hit);
            return None;
        }
        if !hit.struck {
            self.strike(hit.strength);
        }
        Some((hit.weight, if hit.overtones > 0.0 { Low::Both } else { Low::Kick }))
    }

    /// Record a hit of the given strength.
    fn strike(&mut self, strength: f32) {
        self.count += 1.0;
        self.heard.rotate_right(1);
        self.heard[0] = 0.0;
        self.hits.rotate_right(1);
        self.hits[0] = strength;
    }
}

/// How much new tonal sound arrived: for each partial between `NOTE_HZ` (a
/// peak of the spectrum `mags` that stands out from what is usual around
/// it), how far the sound within a vibrato's reach of it (`now`) has risen
/// above the most that stood there lately (`held`), on a log scale whose
/// knee is `knee`; less `NOTE_DEAD`, and summed. A note brings partials
/// where there were none, and counts for as many as it brings. A burst of
/// noise brings none; a note that wavers keeps its sound within reach; a
/// sound that swells back to where it was (the pump of a sidechain, a
/// tremolo) brings nothing it did not hold lately; and the overtones of the
/// bass note on the ladder `bass` are no note of the tune's. (After Böck and
/// Widmer's SuperFlux, 2013, measured on partials rather than bands.) Each
/// partial that brought any is put in `new`, as where it stands (Hz) and
/// how much it brought.
fn tonal_flux(
    mags: &[f32],
    now: &[f32],
    held: &[f32],
    bin_hz: f32,
    knee: f32,
    bass: &Ladder,
    new: &mut Vec<(f32, f32)>,
) -> f32 {
    new.clear();
    let k0 = ((NOTE_HZ.0 / bin_hz).round() as usize).max(AROUND + 1);
    let k1 = ((NOTE_HZ.1 / bin_hz).round() as usize)
        .min(mags.len().saturating_sub(AROUND + 1))
        .min(now.len().min(held.len()).saturating_sub(1));
    let log = |m: f32| (1.0 + m / knee).ln();
    let mut around = [0.0f32; 2 * (AROUND - 2)];
    let mut flux = 0.0;
    for k in k0..=k1 {
        let m = mags[k];
        if m <= mags[k - 1] || m < mags[k + 1] {
            continue;
        }
        // (It stands so many times above the middle value of the bins around
        // it if it stands so many times above more than half of them. Most
        // crests don't, and it is quicker to count than to find that value.)
        let stands = |usual: f32| m / usual.max(1e-12);
        let (below, above) = (&mags[k - AROUND..=k - 3], &mags[k + 3..=k + AROUND]);
        let half = around.len() / 2;
        let stands_by = |times: f32| {
            let short = |side: &[f32]| side.iter().filter(|&&v| stands(v) < times).count();
            short(below) + short(above) < half
        };
        if !stands_by(PROMINENCE.0) {
            continue;
        }
        // (A crest that barely stands out may be one of noise, and counts
        // for less the less it does.)
        let sure = if stands_by(PROMINENCE.1) {
            1.0
        } else {
            let (left, right) = around.split_at_mut(below.len());
            left.copy_from_slice(below);
            right.copy_from_slice(above);
            let usual = *around.select_nth_unstable_by(half, f32::total_cmp).1;
            (stands(usual) - PROMINENCE.0) / (PROMINENCE.1 - PROMINENCE.0)
        };
        let hz = (k as f32 + crest(mags[k - 1], m, mags[k + 1])) * bin_hz;
        let claim = bass.claim(hz, m, bin_hz);
        let sound = (now[k] * now[k] - claim * claim).max(0.0).sqrt();
        let rise = ((log(sound) - log(held[k])) * sure - NOTE_DEAD).max(0.0);
        if rise > 0.0 {
            new.push((hz, rise));
        }
        flux += rise;
    }
    flux
}

/// Whether a partial stands in the spectrum `mags` at `hz` or within a
/// quarter tone of it (a bin, where those are wider): a crest that stands
/// out from the quiet around it, by more than the `bass` has of it. (The
/// quiet: the bins it stands above three in four of. In a chord half the
/// bins around a partial may be other partials.)
fn stands_at(mags: &[f32], bin_hz: f32, bass: &Ladder, hz: f32) -> bool {
    let at = (hz / bin_hz).round() as usize;
    let reach = ((hz * 0.015 / bin_hz).round() as usize).max(1);
    if at < reach + 2 || at + reach + AROUND + 1 >= mags.len() {
        return false;
    }
    let mut k = at - reach;
    for i in at - reach..=at + reach {
        if mags[i] > mags[k] {
            k = i;
        }
    }
    let m = mags[k];
    if m <= mags[k - 1] || m < mags[k + 1] {
        return false;
    }
    let mut around = [0.0f32; 2 * (AROUND - 2)];
    let mut count = 0;
    for d in 3..=AROUND {
        if k >= d {
            around[count] = mags[k - d];
            count += 1;
        }
        around[count] = mags[k + d];
        count += 1;
    }
    let usual = *around[..count].select_nth_unstable_by(count / 4, f32::total_cmp).1;
    let claim = bass.claim((k as f32 + crest(mags[k - 1], m, mags[k + 1])) * bin_hz, m, bin_hz);
    (m * m - claim * claim).max(0.0).sqrt() >= PROMINENCE.0 * usual.max(1e-12)
}

/// How long a note's pitch goes on being followed once it is told, in
/// seconds: a voice slides up to its note, and a string is sharp while it
/// is struck.
const FOLLOW: f32 = 0.12;

/// The pitch of a note told as `midi`, as the spectrum `mags` has it now:
/// by the crests standing within a third of a semitone or so of where its
/// first eight partials should be, the stronger counting for more. (The
/// same if fewer than two are found.)
fn followed(midi: f32, mags: &[f32], bin_hz: f32) -> f32 {
    let f0 = 440.0 * 2f32.powf((midi - 69.0) / 12.0);
    let (mut num, mut den, mut found) = (0.0f32, 0.0f32, 0);
    for n in 1..=8 {
        let want = n as f32 * f0;
        let (from, to) = (
            (want * 0.975 / bin_hz).ceil() as usize,
            (want * 1.025 / bin_hz) as usize,
        );
        if from < 2 || to + 2 >= mags.len() || want > NOTE_HZ.1 {
            continue;
        }
        let crests = (from..=to).filter(|&k| mags[k] > mags[k - 1] && mags[k] >= mags[k + 1]);
        if let Some(k) = crests.max_by(|&a, &b| mags[a].total_cmp(&mags[b])) {
            let hz = (k as f32 + crest(mags[k - 1], mags[k], mags[k + 1])) * bin_hz;
            num += n as f32 * hz * mags[k];
            den += (n * n) as f32 * mags[k];
            found += 1;
        }
    }
    if found >= 2 {
        69.0 + 12.0 * (num / den / 440.0).log2()
    } else {
        midi
    }
}

/// The pitches a note of the tune may have, in Hz: from the A an octave
/// and a third below middle C to the C three octaves above it.
const TUNE_HZ: (f32, f32) = (110.0, 2100.0);
/// How long a partial that came in goes on counting as new, in seconds: a
/// note's partials do not all come in at once.
const FRESH: f32 = 0.06;

/// The pitch of the note whose partials have just come in (`fresh`: where
/// each stands in Hz and how much it brought), as a MIDI note number with
/// its fraction (69 is the A above middle C), or 0 if they make no note.
///
/// A note's partials stand at whole multiples of its pitch. So each pitch
/// that one of the new partials could be an overtone of is asked how much
/// of all that came in it accounts for. The right pitch accounts for
/// nearly all of it; but so does the pitch an octave below it, and any
/// other it is an overtone of. The note is the highest pitch that
/// accounts for nearly as much as any does: an octave too high, and the
/// note's odd partials are left over. (A note struck again brings only its
/// upper partials anew, the lower ones still ringing from the last time,
/// and its pitch is found from those just the same.) And a note sounds at
/// its own pitch: one that no partial of the spectrum `mags` stands at, or
/// only one of the `bass`, is not the note but what several struck
/// together happen to be overtones of. Of those, one of the highest is
/// told.
fn pitch_of(fresh: &[(f32, f32, f32)], mags: &[f32], bin_hz: f32, bass: &Ladder) -> f32 {
    // (No partial counts for more than a note's worth, however it rose.)
    let much = |p: &(f32, f32, f32)| p.1.min(1.5);
    // What a note at `f0` accounts for, and its pitch by those partials.
    let accounts = |f0: f32| {
        let (mut sum, mut num, mut den) = (0.0f32, 0.0f32, 0.0f32);
        for p in fresh {
            let n = (p.0 / f0).round();
            if (1.0..=30.0).contains(&n) && (p.0 - n * f0).abs() <= (p.0 * 0.015).max(8.0) {
                sum += much(p);
                num += n * p.0 * much(p);
                den += n * n * much(p);
            }
        }
        (sum, if den > 0.0 { num / den } else { f0 })
    };
    let (mut most, mut note) = (0.0f32, (0.0f32, 0.0f32));
    for pass in 0..2 {
        for p in fresh {
            for of in 1..=12 {
                let f0 = p.0 / of as f32;
                if !(TUNE_HZ.0..=TUNE_HZ.1).contains(&f0) {
                    continue;
                }
                let (sum, f0) = accounts(f0);
                if pass == 0 {
                    if sum > most && stands_at(mags, bin_hz, bass, f0) {
                        most = sum;
                    }
                } else if sum >= 0.8 * most && f0 > note.0 && stands_at(mags, bin_hz, bass, f0) {
                    note = (f0, sum);
                }
            }
        }
    }
    if note.0 > 0.0 {
        69.0 + 12.0 * (note.0 / 440.0).log2()
    } else {
        0.0
    }
}

/// Where between its neighbors the crest of a spectral peak lies, in bins
/// from the middle one (-0.5..0.5), given the three magnitudes across it.
fn crest(below: f32, at: f32, above: f32) -> f32 {
    let (a, b, c) = (below.max(1e-9).ln(), at.max(1e-9).ln(), above.max(1e-9).ln());
    let curve = a - 2.0 * b + c;
    if curve < -1e-6 {
        (0.5 * (a - c) / curve).clamp(-0.5, 0.5)
    } else {
        0.0
    }
}

/// The pitches a bass note may have, in Hz: from the B below a bass
/// guitar's lowest string to the E above its highest open one.
const BASS_HZ: (f32, f32) = (30.0, 170.0);
/// Below this a rung of a ladder is the bass outright; above it, the bass
/// has no more of it than the rungs around it make likely.
const BASS_TOP: f32 = 150.0;
/// How far up a ladder is climbed, in Hz.
const LADDER_TOP: f32 = 2500.0;
/// How many rungs it takes to call it a ladder.
const RUNGS: usize = 5;
/// How long a ladder still counts after it was last made out, in seconds:
/// about as long as one note takes to run into the next in the spectrum.
const LINGER: f32 = 0.07;

/// The tallest of the peaks (Hz, height; lowest first) within `reach` of
/// `hz`, if there is one.
fn peak_near(peaks: &[(f32, f32)], hz: f32, reach: f32) -> Option<(f32, f32)> {
    let from = peaks.partition_point(|p| p.0 < hz - reach);
    let near = peaks[from..].iter().take_while(|p| p.0 <= hz + reach);
    near.copied().max_by(|a, b| a.1.total_cmp(&b.1))
}

/// The ladder of a bass note: its overtones, standing at whole multiples of
/// its pitch. This is what makes a low sound a note. A kick drum has no
/// ladder (its pitch falls as it sounds, and whatever rides on it falls
/// too), and neither has noise; a tune has one, but its rungs are further
/// apart than any bass note's.
pub(super) struct Ladder {
    /// The note's pitch in Hz, or 0 if no ladder was found.
    pub(super) f0: f32,
    /// How many rungs were found.
    pub(super) found: usize,
    /// The rungs, from the first: how high the spectrum stands there, and
    /// how much of that belongs to the bass.
    pub(super) rungs: Vec<(f32, f32)>,
    /// The ladder made out before this one: its pitch, what it claimed rung
    /// by rung, and how long ago that was.
    pub(super) was_f0: f32,
    pub(super) was: Vec<(f32, f32)>,
    pub(super) was_for: f32,
    /// Scratch: the peaks of the spectrum being searched, as (Hz, height),
    /// and the pitches tried with the rungs each found.
    pub(super) peaks: Vec<(f32, f32)>,
    pub(super) tried: Vec<(f32, usize)>,
    /// Scratch: n times the height of the nth rung, from the first.
    pub(super) scaled: [f32; 96],
}

impl Ladder {
    fn new() -> Self {
        Self {
            f0: 0.0,
            found: 0,
            rungs: Vec::with_capacity(64),
            was_f0: 0.0,
            was: Vec::with_capacity(64),
            was_for: AGE_CAP,
            peaks: Vec::with_capacity(128),
            tried: Vec::with_capacity(64),
            scaled: [0.0; 96],
        }
    }

    /// How far from where it should be a rung may stand and be counted, in
    /// Hz: a third of an FFT bin, or a sixteenth of the way to the next.
    fn reach(f0: f32, bin_hz: f32) -> f32 {
        (f0 * 0.06).max(bin_hz * 0.35)
    }

    /// And how far it may stand and be claimed. Wider: where one note runs
    /// into the next, a rung shows as two peaks either side of its place.
    fn grasp(f0: f32, bin_hz: f32) -> f32 {
        (f0 * 0.12).max(bin_hz * 0.75)
    }

    /// Climb the ladder of a note at `f0`: up from where its rungs can be
    /// told apart, as far as they are there (one may be missing, not two
    /// in a row) and correcting the pitch by each one found, then down
    /// from there to the first. Returns the pitch as corrected and how
    /// many rungs were found, or `None` if they do not make a ladder.
    fn climb(&self, f0: f32, bin_hz: f32) -> Option<(f32, usize)> {
        let mut f = f0;
        let start = ((180.0 / f0).ceil() as usize).max(1);
        let (mut num, mut den) = (0.0f32, 0.0f32);
        // How high each rung stands (0 if it is not there), from the first.
        let mut heights = [0.0f32; 96];
        let (mut missed, mut above, mut top) = (0, 0, start);
        for (n, rung) in heights.iter_mut().enumerate().skip(start) {
            let want = n as f32 * f;
            if want > LADDER_TOP {
                break;
            }
            if let Some((hz, height)) = peak_near(&self.peaks, want, Self::reach(f, bin_hz)) {
                *rung = height;
                missed = 0;
                (above, top) = (above + 1, n);
                // The least-squares pitch through the rungs so far.
                num += n as f32 * hz;
                den += (n * n) as f32;
                f = num / den;
            } else {
                missed += 1;
                if missed == 2 {
                    break;
                }
            }
        }
        // (Too few, even with every one below?)
        if above + start - 1 < RUNGS {
            return None;
        }
        for (n, rung) in heights.iter_mut().enumerate().take(start).skip(1) {
            let peak = peak_near(&self.peaks, n as f32 * f, Self::reach(f, bin_hz));
            *rung = peak.map_or(0.0, |p| p.1);
        }
        // A rung that is next to nothing beside its neighbors is no rung:
        // a note an octave up leaves such crumbs between its own.
        let stands = |n: usize| heights[n] > 0.1 * heights[n - 1].max(heights[(n + 1).min(95)]);
        let rungs = (1..=top).filter(|&n| stands(n));
        let (found, first, last) = rungs.fold((0, 0, 0), |(found, first, _), n| {
            (found + 1, if found == 0 { n } else { first }, n)
        });
        let whole = found >= RUNGS && found * 10 >= (last + 1 - first) * 7;
        (whole && (BASS_HZ.0..=BASS_HZ.1).contains(&f)).then_some((f, found))
    }

    /// Look for a bass note's ladder in a spectrum (the sound itself, or the
    /// new sound), among its peaks that reach `least`. `dt` is the time
    /// since the last look, for a ladder looked for every frame.
    fn find(&mut self, spec: &[f32], bin_hz: f32, least: f32, dt: f32) {
        if self.f0 > 0.0 {
            self.was_f0 = self.f0;
            std::mem::swap(&mut self.was, &mut self.rungs);
            self.was_for = 0.0;
        }
        self.was_for = (self.was_for + dt).min(AGE_CAP);
        self.f0 = 0.0;
        self.found = 0;
        self.rungs.clear();
        self.peaks.clear();
        self.tried.clear();
        let k0 = ((BASS_HZ.0 * 0.8 / bin_hz) as usize).max(1);
        let k1 = ((LADDER_TOP / bin_hz) as usize + 1).min(spec.len() - 2);
        for k in k0..=k1 {
            let m = spec[k];
            if m >= least && m > spec[k - 1] && m >= spec[k + 1] {
                let hz = (k as f32 + crest(spec[k - 1], m, spec[k + 1])) * bin_hz;
                self.peaks.push((hz, m));
            }
        }
        if self.peaks.len() < RUNGS {
            return;
        }

        // The pitches worth trying: the one made out a moment ago, each
        // low peak (as the note itself), and the distance between each two
        // neighboring peaks that could be neighboring rungs.
        let bass = |hz: f32| (BASS_HZ.0..=BASS_HZ.1).contains(&hz);
        let mut pitches = [0.0f32; 64];
        let mut count = 0;
        let mut offer = |f0: f32| {
            if count < pitches.len() && bass(f0) {
                pitches[count] = f0;
                count += 1;
            }
        };
        if self.was_for < LINGER {
            offer(self.was_f0);
        }
        for (i, &(p, _)) in self.peaks.iter().enumerate() {
            offer(p);
            for &(q, _) in self.peaks[i + 1..].iter().take(2) {
                let gap = q - p;
                let n = (p / gap).round();
                if bass(gap) && n >= 1.0 {
                    let f0 = q / (n + 1.0);
                    if (p - n * f0).abs() <= Self::reach(f0, bin_hz) {
                        offer(f0);
                    }
                }
            }
        }
        for &f0 in &pitches[..count] {
            // (Much the same pitch has usually been tried already.)
            if self.tried.iter().any(|t| (t.0 - f0).abs() < f0 * 0.004) {
                continue;
            }
            if let Some(ladder) = self.climb(f0, bin_hz) {
                self.tried.push(ladder);
            }
        }
        // The one with the most rungs; but if one an octave below it stands
        // as well, with rungs in between that the higher one has no place
        // for, that is the note.
        let Some(&(mut f0, mut found)) = self.tried.iter().max_by_key(|t| t.1) else {
            return;
        };
        while let Some(&(f, n)) = self.tried.iter().find(|t| (t.0 * 2.0 - f0).abs() < f0 * 0.03) {
            (f0, found) = (f, n);
        }
        self.f0 = f0;
        self.found = found;

        // What the bass may claim of each rung. Down in the bass's own
        // register, all of it. Higher up, no more than its neighbors make
        // likely: the overtones of a note fall away smoothly as they climb,
        // about as a sawtooth's do (the richest of the usual waves, whose
        // nth overtone is 1/n as strong) under whatever a filter makes of
        // them. So n times the height of the nth rung changes little from
        // one rung to the next, and the middle value of five neighbors
        // says what a rung should hold. A melody note that happens to sit
        // on a rung stands well above that, and keeps the difference.
        let grasp = Self::grasp(f0, bin_hz);
        let top = ((LADDER_TOP / f0) as usize).min(self.scaled.len());
        for n in 1..=top {
            let height = peak_near(&self.peaks, n as f32 * f0, grasp).map_or(0.0, |p| p.1);
            self.scaled[n - 1] = n as f32 * height;
        }
        // The weight of the note: n times the height of the nth rung, at
        // its largest in the bass's own register. No rung may claim more
        // than a note of that weight could put there, whatever stands on
        // its neighbors (a chord can make a ladder of its own).
        let mut weight = 0.0f32;
        for n in 1..=top {
            let nf = n as f32;
            let height = self.scaled[n - 1] / nf;
            let claim = if n == 1 || nf * f0 < BASS_TOP {
                weight = weight.max(self.scaled[n - 1]);
                height
            } else {
                let mut near = [0.0f32; 5];
                let from = n.saturating_sub(3);
                let window = &self.scaled[from..(n + 2).min(top)];
                near[..window.len()].copy_from_slice(window);
                let near = &mut near[..window.len()];
                near.sort_by(f32::total_cmp);
                let likely = near[(near.len() - 1) / 2] / nf;
                height.min(1.4 * likely).min(2.2 * weight / nf)
            };
            self.rungs.push((height, claim));
        }
    }

    /// How much of a peak at `hz`, `height` tall, belongs to the bass: to
    /// the note sounding, or to the one it has only just taken over from.
    fn claim(&self, hz: f32, height: f32, bin_hz: f32) -> f32 {
        let of = |f0: f32, rungs: &[(f32, f32)]| {
            if f0 <= 0.0 {
                return 0.0;
            }
            let n = (hz / f0).round();
            let near = (hz - n * f0).abs() <= Self::grasp(f0, bin_hz);
            match rungs.get((n as usize).wrapping_sub(1)) {
                Some(&(_, claim)) if near => claim,
                _ => 0.0,
            }
        };
        let was = if self.was_for < LINGER {
            of(self.was_f0, &self.was)
        } else {
            0.0
        };
        of(self.f0, &self.rungs).max(was).min(height)
    }

    /// How much sound stands on the rungs between `lo` and `hi` Hz.
    fn weight(&self, lo: f32, hi: f32) -> f32 {
        let rungs = self.rungs.iter().enumerate();
        let on = rungs.filter(|(i, _)| (lo..=hi).contains(&((i + 1) as f32 * self.f0)));
        on.map(|(_, r)| r.0 * r.0).sum::<f32>().sqrt()
    }

    /// The weight of the bass note this is the ladder of, going by its
    /// overtones alone, if it is one: n times the height of the nth rung,
    /// which is much the same on each of the first six above the bass's
    /// own register. (Not so on a ladder made of whatever stood near the
    /// right places: the partials of a chord, the sweep of a kick.) Or on
    /// every other one: a note of that kind of wave, or one that took over
    /// from the note an octave above, whose overtones were sounding
    /// already. The weight is taken where it is largest over the first
    /// dozen rungs, since a filter may bring out the higher ones.
    fn note(&self) -> Option<f32> {
        if self.f0 <= 0.0 {
            return None;
        }
        let from = (BASS_TOP / self.f0).ceil() as usize;
        let rung = |n: usize| if n <= self.rungs.len() { self.scaled[n - 1] } else { 0.0 };
        // What six rungs hold, counting from `first` by `step`, if they
        // hold much the same.
        let alike = |first: usize, step: usize| {
            let rungs: [f32; 6] = std::array::from_fn(|i| rung(first + step * i));
            let mut sorted = rungs;
            sorted.sort_by(f32::total_cmp);
            let weight = sorted[3];
            let alike = rungs
                .iter()
                .filter(|&&s| s * 2.5 >= weight && s <= weight * 2.5)
                .count();
            (weight > 0.0 && alike >= 5).then_some(weight)
        };
        let lowest = alike(from, 1).or_else(|| alike(from | 1, 2))?;
        Some((1..=6).filter_map(|up| alike(from + up, 1)).fold(lowest, f32::max))
    }
}

pub struct Analysis {
    /// `BINS x ROWS` single-channel texels, uploaded every frame.
    pub tex: Vec<u8>,
    /// `HIST_W x HIST_H` scrolling spectrogram (a ring of rows).
    pub hist: Vec<u8>,
    pub hist_dirty: bool,
    /// Fractional row index of "now" in the history ring.
    pub hist_head: f32,

    pub bass: f32,
    pub mid: f32,
    pub treb: f32,
    pub level: f32,
    /// The beat: onsets of the low end (below 200 Hz).
    pub beat: Onset,
    /// The drums, told apart by their sound: the kick (a hit in the low
    /// end), the snare or clap (a burst of noise through the mids) and the
    /// hats (a burst of noise up high with nothing under it).
    pub onsets: [Onset; 3],
    /// Notes starting: something tonal arriving in the mids, which is a
    /// melody or a chord rather than a drum.
    pub note: Onset,
    /// The pitch of each of the last four notes, newest first, as `note`
    /// has their ages and strengths: a MIDI note number with its fraction
    /// (60 is middle C, 69 the A above it), or 0 for a note whose pitch
    /// could not be told. Of notes struck together, the strongest.
    pub note_pitch: [f32; 4],
    /// The bass line, 0..1: the low end that stays when the kicks are taken
    /// out of it.
    pub bassline: f32,
    /// How much melody and harmony there is, 0..1: the pitched part of the
    /// mids.
    pub melody: f32,
    /// How high the tune sits, 0..1 (a log scale from 250 Hz to 2 kHz):
    /// rises as a melody rises. Holds its place when there is no tune.
    pub pitch: f32,
    /// Spectral centroid on the log-frequency axis, 0..1: how bright the
    /// sound is right now.
    pub centroid: f32,
    /// How full the spectrum has been over the last couple of seconds, 0..1:
    /// low in a breakdown, high in a drop.
    pub energy: f32,
    /// How sure the mind is that each kind of instrument is playing
    /// (`mind::WHO`), 0..1, evened out over a couple of seconds. (Nothing,
    /// in an analyzer with no mind.)
    pub playing: [f32; mind::WHO.len()],
    /// How sure the who net (who.rs) is that somebody sings, 0..1, evened
    /// out the same.
    pub singing: f32,
    /// How sure the who net is that each kind of instrument plays
    /// (`mind::WHO`'s order), 0..1, as of the last look it heard: not
    /// evened out, and not hushed in a silence (for who plays what,
    /// roles.rs).
    #[allow(dead_code)]
    pub(super) who_kinds: [f32; mind::WHO.len()],
    /// Energy per pitch class (C, C#, ... B), 0..1, with the level that all
    /// twelve share (noise, drums) taken out.
    pub chroma: [f32; 12],
    /// Where the harmony sits on the circle of fifths, 0..1 and cyclic.
    /// Related chords are neighbors, so it glides rather than jumps.
    pub harmony: f32,
    /// How clearly the sound has a tonal center, 0 (noise, silence) to 1.
    pub tonal: f32,
    /// Time that runs faster when the music is louder, as the picture is
    /// given it, and as it is counted: after some hours of music an `f32`
    /// has no room for so small a step.
    pub phase: f32,
    phase_count: f64,
    /// How much of the output is the ambient idle animation (0..1).
    pub idle: f32,
    /// User gain applied on top of automatic gain control.
    pub sensitivity: f32,
    /// How hard the picture is asked to react, 0..1. At 1 every signal is
    /// passed on as measured. Lower, the band energies swing less around
    /// their recent average, the spectrum moves more smoothly, and fewer
    /// claps and hats count as events. Presets also see it as `uReact` and
    /// scale their own motion by it.
    pub reactivity: f32,
    /// The grid the music is played on: its tempo, where the beat falls and
    /// which beat begins the bar.
    pub grid: Grid,
    /// The form of the music: which part of the song this is, whether it
    /// is building up, and when another song begins.
    pub form: Form,
    /// What kind of beat the music has (feel.rs).
    pub feel: Feel,
    /// How many songs the grid had told of when the form last began one.
    pub(super) songs: u32,
    /// The chord sounding and the key.
    pub chords: Harmony,
    /// How wide the stereo image is, 0..1: 0 for a mono source, or a mix with
    /// everything in the middle; toward 0.5 as more of it is panned hard or
    /// spread wide.
    pub width: f32,
    /// Where the weight of the mix sits between the speakers, -1 (left) to 1
    /// (right).
    pub balance: f32,
    /// 1 while the source is stereo (its two channels differ at all), 0 for
    /// a mono one, like most microphones.
    pub stereo: f32,
    /// What is known of the music about what has just been heard: the hits
    /// lately and those still to come (ahead.rs). Set after each update, by
    /// whoever plays the music, when it is a file or the demo played here;
    /// `None` for music from elsewhere, heard only as it sounds.
    pub ahead: Option<Ahead>,
    /// What is sensed of the music beyond its beat, its notes and its form,
    /// for the presets' newer rows, their drivers and the readout
    /// (sense.rs): gathered once a frame, at the end of `follow`.
    pub sense: Sense,
    /// What hears that, a part each (with the grid, the form and the mind).
    /// (What a part has heard is read as it comes to be gathered.)
    #[allow(dead_code)]
    pub hearing: hearing::Hearing,
    #[allow(dead_code)]
    pub tempo_level: level::Level,
    #[allow(dead_code)]
    pub arc: arc::Arc,
    #[allow(dead_code)]
    pub phrase: phrase::Phrase,
    #[allow(dead_code)]
    pub pull: pull::Pull,
    #[allow(dead_code)]
    pub roles: roles::Roles,
    #[allow(dead_code)]
    pub tune: tune::Tune,
    /// How far on from the last of the music listened to the picture's
    /// clock stood at the last update, in seconds.
    pub(super) lead: f32,
    /// How long the last frame was (the last update's `dt`, and so never
    /// more than a tenth of a second), for what follows the picture's
    /// frames (`follow`).
    pub(super) frame_dt: f32,
    /// Where the music comes from, as whoever plays it says (`heard_by`):
    /// a file, the demo, the system's sound or a microphone (`None` until
    /// it is said). (For the parts that hear differently through a
    /// microphone.)
    #[allow(dead_code)]
    pub(super) source: super::Source,

    /// What all this is heard for.
    purpose: For,
    pub(super) fft: Fft,
    /// On a device slower than usual, the transform of all that is at hand
    /// and what it last came to: the spectrum that the drum nets are shown.
    /// (Elsewhere they are shown the one that all else goes by.)
    long: Option<(Fft, Vec<f32>)>,
    pub(super) rate: u32,
    /// The music as it has arrived: the last few tenths of a second of it
    /// (mid and side, each a ring), how many samples have gone into them,
    /// and how many of those have been listened to. It is listened to a
    /// `hop` of samples at a time, which is `pace` seconds.
    pub(super) past: Vec<f32>,
    pub(super) past_side: Vec<f32>,
    pub(super) fed: u64,
    pub(super) heard: u64,
    pub(super) hop: usize,
    pub(super) pace: f32,
    /// The most samples taken from the tap at once: as many as the rings
    /// have room for beside a window.
    pub(super) reach: usize,
    /// How far into the tap its frames have been read, or passed over.
    /// (Up to `last_written`, but for what waits to be caught up with.)
    pub(super) read_to: u64,
    /// Whether the last update had a tap: what has arrived in it since is
    /// what sounded since.
    pub(super) tapped: bool,
    /// Whether all that arrives is heard, however long the picture stood
    /// still (a test may say otherwise).
    pub(super) all_heard: bool,
    /// Where the picture's clock stands, in samples fed: it runs on between
    /// one arrival of sound and the next.
    pub(super) est: f64,
    /// Silence still owed to the rings, in samples (less than one).
    pub(super) owed: f64,
    /// Whether sound is arriving, rather than silence standing in for it.
    pub(super) flowing: bool,
    /// How much music has been listened to, in seconds.
    pub(super) time: f64,
    pub(super) samples: Vec<f32>,
    pub(super) mags: Vec<f32>,
    /// The side channel (half of left less right), its magnitudes, and the
    /// complex spectra of both channels, to tell left from right bin by bin.
    pub(super) side: Vec<f32>,
    pub(super) side_mags: Vec<f32>,
    pub(super) mid_re: Vec<f32>,
    pub(super) mid_im: Vec<f32>,
    pub(super) side_re: Vec<f32>,
    pub(super) side_im: Vec<f32>,
    /// Per bin of the texture, smoothed: the energy on the left and on the
    /// right, and the cross-spectrum between them (left times the conjugate
    /// of right), whose size against theirs says how alike they are.
    pub(super) left: Vec<f32>,
    pub(super) right: Vec<f32>,
    pub(super) cross: Vec<(f32, f32)>,
    /// Whether there is any of these three to fade.
    fading: bool,
    /// Each FFT bin's magnitude about 30 ms ago, and how far it has risen
    /// above that. Measured against a trailing level rather than the last
    /// frame, the rise does not depend on the frame rate.
    pub(super) trail: Vec<f32>,
    pub(super) rise: Vec<f32>,
    /// The sound within a vibrato's reach of each bin, as far up as notes
    /// are listened for, in each of the last few frames; and how long ago
    /// each was.
    pub(super) recent: std::collections::VecDeque<(f32, Vec<f32>)>,
    /// (Those that have served, to be used again.)
    pub(super) spare: Vec<Vec<f32>>,
    /// (A running sum of the spectrum's squares.)
    pub(super) squares: Vec<f64>,
    /// What the partials of a note are measured against: the most of that
    /// sound that stood at each bin a moment ago, or has since, falling
    /// away slowly.
    pub(super) held: Vec<f32>,
    pub(super) edges: Vec<f32>,
    /// What depends on the sample rate alone: which bins make up each part
    /// of the spectrum for the stereo picture, and which are within a
    /// vibrato's reach of each bin, as far up as notes are listened for (both
    /// from and up to).
    pub(super) spans: Vec<(usize, usize)>,
    pub(super) reaches: Vec<(usize, usize)>,
    /// The spectrum of the newest hop as the picture has it, before gain and
    /// contrast, and how high it stands at the most.
    pub(super) tilted: Vec<f32>,
    pub(super) tallest: f32,
    pub(super) shaped: Vec<f32>,
    pub(super) smooth: Vec<f32>,
    pub(super) fast: Vec<f32>,
    pub(super) peaks: Vec<f32>,
    pub(super) peak_vel: Vec<f32>,
    pub(super) peak_hold: Vec<f32>,

    /// The band energies as measured, and their averages over the last
    /// second or two, between which `reactivity` picks.
    pub(super) bands: [f32; 4],
    pub(super) bands_calm: [f32; 4],
    pub(super) agc: f32,
    pub(super) wave_agc: f32,
    /// The amplitude of the whole spectrum at its loudest lately, which the
    /// onset detectors treat as the level of the mix.
    pub(super) loud: f32,
    /// The smoothed harmony vector whose angle is `harmony`.
    pub(super) key: (f32, f32),
    /// The low end's level when it last held steady, and its level about
    /// 40 ms ago, to tell whether it is holding.
    pub(super) low_held: f32,
    pub(super) low_trail: f32,
    /// The low end's level over the last fifth of a second, with the time of
    /// each reading.
    pub(super) lows: std::collections::VecDeque<(f64, f32)>,
    /// The bass line and the tune at their loudest lately.
    pub(super) bass_peak: f32,
    pub(super) tune_peak: f32,
    /// Everything pitched above the bass's own register, the bass's
    /// overtones included, 0..1, and that at its loudest lately: whether
    /// there is a key to listen for.
    pub(super) voiced: f32,
    pub(super) voiced_peak: f32,
    /// How much tune there was at each reading of the last [`HOLD`]
    /// seconds: when it was taken, and the level.
    pub(super) tunes: std::collections::VecDeque<(f64, f32)>,
    /// The ladder of the bass note that is sounding, and of a note that is
    /// only now arriving.
    pub(super) ladder: Ladder,
    /// How much of the pitched sound has been the bass's overtones lately,
    /// 0..1.
    pub(super) taken: f32,
    /// The ladder in the new sound of this frame, when one was looked for.
    pub(super) born: Ladder,
    /// How much new sound the kicks have been bringing to the low end (0
    /// if that is not known), and how long ago the last one did.
    pub(super) thump: (f32, f32),
    /// Notes waiting to be confirmed: seconds left to wait, and how hard.
    pub(super) pending: Vec<(f32, f32)>,
    /// The partials that have just come in: where each stands (Hz), how
    /// much it brought, and how long ago. (And this hop's, as found.)
    pub(super) fresh: Vec<(f32, f32, f32)>,
    pub(super) partials: Vec<(f32, f32)>,
    /// The kick, the snare and the hats are heard by a net of their own.
    pub(super) drums: Drums,
    /// Where the net tells the kicks too: the low end as it has lately
    /// been, and their own detector, which then keeps its hits to itself
    /// (how heavy they are is still learned from them).
    low_end: LowEnd,
    deep: Onset,
    /// What the grid was told at each hop since this was last emptied,
    /// where whoever hears a file through asks for it kept (survey.rs).
    pub hops: Option<Vec<grid::Hop>>,
    /// What the grid was told, hop by hop, where a test asks for it kept.
    #[cfg(test)]
    pub told: Option<Vec<grid::Told>>,
    /// The sound summed up twenty times a second (looks.rs), for the nets
    /// that weigh up the song; and every look since this was last
    /// emptied, where whoever hears a file through (survey.rs) or a test
    /// asks for them kept.
    pub(super) looker: Looker,
    pub looks: Option<Vec<Look>>,
    /// The newest look, until each net has been asked about it, and how
    /// many hops ago it came (`hear_look`).
    look: Option<(Look, usize)>,
    /// The net that weighs up the song from those looks (mind.rs), where
    /// this analyzer has one: see `mindful`.
    pub(super) mind: Option<Mind>,
    /// The pulse net (net.rs, `pulse.bin`: taught where the beats and the
    /// bars of a piece are), and its last word on how near the first beat
    /// of a bar the music is, which the grid is told.
    pub(super) pulse: Option<Follower>,
    pub(super) first: f32,
    /// Its last word on the beat itself (how fast, and where it falls),
    /// and how long ago that was said, in seconds.
    pub(super) said: grid::Said,
    pub(super) said_for: f32,
    /// The harmony net (net.rs, `chords.bin`: taught the notes, the chord
    /// and the key of pieces whose notes are known); the chords are told
    /// what it makes of each look.
    pub(super) chord_net: Option<Follower>,
    /// The harmony net's whole answer to the last look, as it gave it: the
    /// chords are told only how likely each of the 24 chords and keys is,
    /// and here is the rest too, "none" of each included (for the pull of
    /// the harmony, pull.rs). Empty until it has heard a look.
    #[allow(dead_code)]
    pub(super) chord_answer: Vec<f32>,
    /// The who net (who.rs, `who.bin`: taught which instruments are heard
    /// in real recordings, and where in them somebody sings).
    pub(super) who: Option<Follower>,
    /// The form net (form.rs, `form.bin`: taught where the parts of real
    /// songs begin and which kind each is), and its word at the last
    /// look, which the form takes at the next hop.
    pub(super) form_net: Option<Follower>,
    pub(super) form_said: Option<super::form::Said>,
    /// For how many seconds more whatever the mind takes for another song
    /// is known to be the same one (see `expect_same`).
    pub(super) same_for: f32,
    /// For how many seconds the mind has been shown no sound (see `FORGET`).
    pub(super) hushed: f32,
    /// Whether the mind is asked where songs begin (see `songs_by_ear`).
    pub(super) by_ear: bool,
    /// A song the mind has told of that the grid may not be told of yet
    /// (`tell_allowed`): for how many seconds it has waited.
    untold: Option<f32>,
    /// For the tests: none may be told just now.
    #[cfg(test)]
    pub(super) tells_held: bool,
    /// How much new sound the low end has taken lately: the size of a kick,
    /// to measure its click against.
    pub(super) kick_weight: f32,
    /// How long there has been sound to listen to, in seconds.
    pub(super) heard_for: f32,
    pub(super) clock: f64,
    pub(super) silent_for: f32,
    /// When what sounds now began to: the first sound after the last
    /// silence of a second or more, as `time` has it.
    sounds_from: f64,
    /// For the tests: every song the parts were told of (when, and how long
    /// ago it was said to have begun).
    #[cfg(test)]
    pub(super) songs_told: Vec<(f64, f32)>,
    /// And every note they were handed: its pitch, how hard, and when.
    #[cfg(test)]
    notes_handed: Vec<(f32, f32, f64)>,
    pub(super) stale_for: f32,
    pub(super) last_written: u64,
    pub(super) hist_acc: f32,
    pub(super) hist_row: usize,
}

/// How an analyzer hears until it is told of the listener's settings.
pub const SENSITIVITY: f32 = 1.0;
pub const REACTIVITY: f32 = 1.0;

/// What an analyzer hears the music for. What it hears of that is the same
/// whichever it is; the rest is not worked out, and stays as it began (see
/// `step`, which goes no further for the hits, and `show`).
#[derive(Clone, Copy, PartialEq)]
pub enum For {
    /// The picture: all there is to hear.
    Picture,
    /// The hits, the notes and the tune's height, and nothing else
    /// (ahead.rs).
    Hits,
    /// The song: the beat, the form, and what both of them go by
    /// (survey.rs).
    Song,
}

/// Whether all that arrives is heard, however long the picture stood still
/// (a test may do without: after a frame that took longer than a fifth of a
/// second, what came before the newest fifth is then lost).
fn all_heard() -> bool {
    #[cfg(test)]
    {
        std::env::var("BUTTERCANDY_BACKLOG").ok().is_none_or(|v| v != "0")
    }
    #[cfg(not(test))]
    true
}

/// How far the pulse net's tempo may be from the grid's for its word on
/// the bar to count: in doublings (this is one part in ten).
const PULSE_AGREES: f32 = 0.14;

/// Whether the pulse net begins again after a silence, as the grid does
/// (a test may say otherwise: measured, a net that remembers the song
/// before the silence names the tempo of the one after it seconds later).
fn net_afresh() -> bool {
    #[cfg(test)]
    {
        std::env::var("BUTTERCANDY_NET_AFRESH").ok().is_none_or(|v| v != "0")
    }
    #[cfg(not(test))]
    true
}

/// Whether the pulse net begins again as soon as a silence has lasted long
/// enough to let go, while it is still silent (`Grid::hear_anew`), and not
/// when the music is back (a test may say otherwise, to measure it:
/// `BUTTERCANDY_SILENCE_RESTART=0`).
fn silence_restart() -> bool {
    #[cfg(test)]
    {
        std::env::var("BUTTERCANDY_SILENCE_RESTART")
            .ok()
            .is_none_or(|v| v != "0")
    }
    #[cfg(not(test))]
    true
}

/// The pulse net as it was taught (`pulse.bin`, written by
/// `teach/teach_pulse.py`).
fn pulse_net() -> Option<Follower> {
    // (A test may do without it, or name another to try.)
    #[cfg(test)]
    match std::env::var("BUTTERCANDY_PULSE").ok().as_deref() {
        Some("0") => return None,
        Some(path) => {
            return Some(Follower::read(&std::fs::read(path).expect("BUTTERCANDY_PULSE names a file")).expect("a net"));
        }
        None => {}
    }
    static NET: LazyLock<Arc<Net>> =
        LazyLock::new(|| Net::read(include_bytes!("pulse.bin")).expect("pulse.bin is no net"));
    Some(Follower::of(&NET))
}

/// The harmony net as it was taught (`chords.bin`, written by
/// `teach/teach_chords.py`).
fn harmony_net() -> Option<Follower> {
    // (A test may do without it, or name another to try.)
    #[cfg(test)]
    match std::env::var("BUTTERCANDY_CHORDS").ok().as_deref() {
        Some("0") => return None,
        Some(path) => {
            return Some(
                Follower::read(&std::fs::read(path).expect("BUTTERCANDY_CHORDS names a file")).expect("a net"),
            );
        }
        None => {}
    }
    static NET: LazyLock<Arc<Net>> =
        LazyLock::new(|| Net::read(include_bytes!("chords.bin")).expect("chords.bin is no net"));
    Some(Follower::of(&NET))
}

impl Analysis {
    pub fn new() -> Self {
        Self::made_for(For::Picture)
    }

    /// One that hears what is asked for alone.
    pub fn made_for(purpose: For) -> Self {
        let (picture, hits) = (purpose == For::Picture, purpose == For::Hits);
        let mut a = Self {
            tex: vec![0; BINS * ROWS],
            hist: vec![0; HIST_W * HIST_H],
            hist_dirty: true,
            hist_head: 0.0,
            bass: 0.0,
            mid: 0.0,
            treb: 0.0,
            level: 0.0,
            beat: Onset::new(30.0, 200.0, 0.23, 4.5),
            onsets: [
                Onset::new(30.0, 150.0, KICKS_APART, 5.0),
                Onset::new(300.0, 2500.0, 0.12, 7.0),
                Onset::new(4000.0, 14_000.0, 0.07, 11.0),
            ],
            note: Onset::new(0.0, 0.0, 0.0, 6.0),
            bassline: 0.0,
            melody: 0.0,
            pitch: 0.5,
            centroid: 0.4,
            energy: 0.0,
            chroma: [0.0; 12],
            harmony: 0.0,
            tonal: 0.0,
            phase: 0.0,
            phase_count: 0.0,
            idle: 1.0,
            playing: [0.0; mind::WHO.len()],
            singing: 0.0,
            who_kinds: [0.0; mind::WHO.len()],
            sensitivity: SENSITIVITY,
            reactivity: REACTIVITY,
            hops: None,
            lead: 0.0,
            frame_dt: 0.0,
            source: super::Source::None,
            grid: Grid::new(),
            form: Form::new(),
            feel: Feel::new(),
            songs: 0,
            chords: Harmony::new(),
            width: 0.0,
            balance: 0.0,
            stereo: 0.0,
            ahead: None,
            sense: Sense::UNKNOWN,
            hearing: Default::default(),
            tempo_level: Default::default(),
            arc: Default::default(),
            phrase: Default::default(),
            pull: Default::default(),
            roles: Default::default(),
            tune: Default::default(),
            purpose,
            fft: Fft::new(4096),
            long: None,
            rate: 0,
            past: Vec::new(),
            past_side: Vec::new(),
            fed: 0,
            heard: 0,
            hop: 1,
            pace: PACE as f32,
            reach: 0,
            read_to: 0,
            tapped: false,
            all_heard: all_heard(),
            est: 0.0,
            owed: 0.0,
            flowing: false,
            time: 0.0,
            samples: Vec::new(),
            mags: Vec::new(),
            side: Vec::new(),
            side_mags: Vec::new(),
            mid_re: Vec::new(),
            mid_im: Vec::new(),
            side_re: Vec::new(),
            side_im: Vec::new(),
            left: vec![0.0; BINS],
            right: vec![0.0; BINS],
            cross: vec![(0.0, 0.0); BINS],
            fading: false,
            trail: Vec::new(),
            rise: Vec::new(),
            recent: std::collections::VecDeque::new(),
            spare: Vec::new(),
            squares: Vec::new(),
            held: Vec::new(),
            edges: vec![0.0; BINS + 1],
            spans: Vec::new(),
            reaches: Vec::new(),
            tilted: vec![0.0; BINS],
            tallest: 0.0,
            shaped: vec![0.0; BINS],
            smooth: vec![0.0; BINS],
            fast: vec![0.0; BINS],
            peaks: vec![0.0; BINS],
            peak_vel: vec![0.0; BINS],
            peak_hold: vec![0.0; BINS],
            bands: [0.0; 4],
            bands_calm: [0.0; 4],
            agc: 0.6,
            wave_agc: 0.3,
            loud: 0.0,
            key: (0.0, 0.0),
            low_held: 0.0,
            low_trail: 0.0,
            lows: std::collections::VecDeque::with_capacity(256),
            bass_peak: 0.0,
            tune_peak: 0.0,
            voiced: 0.0,
            voiced_peak: 0.0,
            tunes: std::collections::VecDeque::with_capacity(64),
            ladder: Ladder::new(),
            taken: 0.0,
            born: Ladder::new(),
            thump: (0.0, AGE_CAP),
            pending: Vec::with_capacity(16),
            fresh: Vec::with_capacity(64),
            partials: Vec::with_capacity(64),
            note_pitch: [0.0; 4],
            drums: Drums::new(48_000),
            low_end: LowEnd::default(),
            deep: Onset::new(30.0, 150.0, KICKS_APART, 5.0),
            #[cfg(test)]
            told: None,
            looker: Looker::new(),
            looks: None,
            look: None,
            mind: None,
            pulse: (!hits).then(pulse_net).flatten(),
            first: 0.0,
            said: grid::Said::default(),
            said_for: 0.0,
            chord_net: picture.then(harmony_net).flatten(),
            chord_answer: Vec::new(),
            who: picture.then(super::who::net).flatten(),
            form_net: (!hits).then(super::form::net).flatten(),
            form_said: None,
            same_for: 0.0,
            hushed: FORGET,
            by_ear: true,
            untold: None,
            #[cfg(test)]
            tells_held: false,
            kick_weight: 0.0,
            heard_for: 0.0,
            clock: 0.0,
            silent_for: 10.0,
            sounds_from: 0.0,
            #[cfg(test)]
            songs_told: Vec::new(),
            #[cfg(test)]
            notes_handed: Vec::new(),
            stale_for: 10.0,
            last_written: 0,
            hist_acc: 0.0,
            hist_row: 0,
        };
        a.configure(48_000);
        a
    }

    /// With a mind (mind.rs): the net that tells when another song has
    /// begun, whether this one is ending and how far through it is (the
    /// grid still tells of a song where the tempo and the sound change:
    /// see `Grid::leave_songs_to_the_mind`). For
    /// the analyzer that hears what the picture is drawn to; those that
    /// hear a file ahead of its playing have no use for one.
    pub fn mindful(mut self) -> Self {
        self.mind = Some(Mind::new());
        self.grid.leave_songs_to_the_mind(true);
        self
    }

    /// Where the music is from. From elsewhere (`true`: the system's
    /// sound, a microphone), nothing says when a song begins, and the mind
    /// is asked. Played here (`false`: a file, the demo), whoever plays it
    /// says when a song begins and the grid's own rules tell the rest, as
    /// they did before there was a mind: a file is mostly one song, and
    /// the fewest songs are told where none is by not asking. (The mind
    /// goes on listening, and what else it says holds either way.)
    pub fn songs_by_ear(&mut self, by_ear: bool) {
        if self.mind.is_some() && self.by_ear != by_ear {
            self.by_ear = by_ear;
            self.untold = None;
            self.grid.leave_songs_to_the_mind(by_ear);
        }
    }

    /// Where the music comes from: a file or the demo played here, the
    /// system's sound, or a microphone. For whoever plays the music to say
    /// with each update; what is heard is the same whatever it says, but
    /// for what is heard differently through a microphone.
    pub fn heard_by(&mut self, source: super::Source) {
        self.source = source;
        self.drums.by_microphone(source == super::Source::Mic);
    }

    /// What whoever plays the music has said of it: where it comes from,
    /// and whether its songs are told by ear.
    #[cfg(test)]
    pub fn said(&self) -> (super::Source, bool) {
        (self.source, self.by_ear)
    }

    /// With the grid telling of songs by its own rules as well as the mind
    /// (to measure the two together).
    #[cfg(test)]
    pub fn telling_both(mut self) -> Self {
        self.grid.tell_songs_too();
        self
    }

    /// With the mind alone telling of songs, and not the grid at a
    /// change of tempo and sound (to measure what each adds).
    #[cfg(test)]
    pub fn telling_alone(mut self) -> Self {
        self.grid.tell_by_tempo(false);
        self
    }

    /// With a mind that tells of no song, nor the grid where the tempo and
    /// the sound change: for a test that tells of songs itself, where it
    /// knows they begin (`tell_another_song`; changes.rs).
    #[cfg(test)]
    pub fn told_by_the_test(self) -> Self {
        let mut a = self.mindful().telling_alone();
        if let Some(mind) = &mut a.mind {
            mind.deaf = true;
        }
        a
    }

    /// Another song has begun: the word taken as the mind's is.
    #[cfg(test)]
    pub fn tell_another_song(&mut self) {
        if self.by_ear && self.same_for <= 0.0 {
            self.grid.another_song(0.0);
        }
    }

    /// What the mind makes of the song, where this analyzer has one.
    pub fn mind(&self) -> Option<&Mind> {
        self.mind.as_ref()
    }

    fn configure(&mut self, rate: u32) {
        self.rate = rate;
        let n = window(rate);
        let held = n.max(AT_HAND);
        if self.fft.len() != n {
            self.fft = Fft::new(n);
        }
        self.drums = Drums::new(rate);
        self.drums.by_microphone(self.source == super::Source::Mic);
        // Heard at its own pace: a whole number of samples at a time. The
        // rings hold what is at hand, and all that may arrive at once on top.
        self.hop = ((rate as f64 * PACE).round() as usize).max(1);
        self.pace = self.hop as f32 / rate as f32;
        self.reach = rate as usize / 5;
        self.long = (held > n).then(|| (Fft::new(held), vec![0.0; held / 2]));
        let ring = (held + self.reach + 2 * self.hop).next_power_of_two();
        self.past = vec![0.0; ring];
        self.past_side = vec![0.0; ring];
        (self.fed, self.heard, self.est, self.owed) = (0, 0, 0.0, 0.0);
        self.samples = vec![0.0; held];
        self.mags = vec![0.0; n / 2];
        self.tilted.fill(0.0);
        self.tallest = 0.0;
        self.side = vec![0.0; held];
        for v in [
            &mut self.side_mags,
            &mut self.mid_re,
            &mut self.mid_im,
            &mut self.side_re,
            &mut self.side_im,
        ] {
            *v = vec![0.0; n / 2];
        }
        self.trail = vec![0.0; n / 2];
        self.rise = vec![0.0; n / 2];
        self.recent.clear();
        self.held.clear();
        let bin_hz = rate as f32 / n as f32;
        for (i, e) in self.edges.iter_mut().enumerate() {
            let f = F_MIN * (F_MAX / F_MIN).powf(i as f32 / BINS as f32);
            *e = (f / bin_hz).min((n / 2 - 1) as f32);
        }
        let last = n / 2 - 1;
        let span = |&[b0, b1]: &[f32; 2]| {
            if b1 - b0 < 1.0 {
                let k = (((b0 + b1) * 0.5).round() as usize).min(last);
                (k, k)
            } else {
                let k0 = (b0.ceil() as usize).min(last);
                (k0, (b1.floor() as usize).clamp(k0, last))
            }
        };
        self.spans = self.edges.array_windows().map(span).collect();
        let top = ((NOTE_HZ.1 * 1.1 * n as f32 / rate as f32) as usize).min(last - 1);
        let reach = |k: usize| {
            let far = ((k as f32 * WANDER).round() as usize).max(2);
            (k.saturating_sub(far), (k + far).min(last))
        };
        self.reaches = (0..=top).map(reach).collect();
    }

    /// How far into the tap the picture's clock stands: the count of
    /// frames the tap had been given when sound last arrived, and as many
    /// more as the clock has run on since.
    pub fn heard_to(&self) -> u64 {
        self.read_to + (self.est - self.fed as f64).max(0.0) as u64
    }

    /// Advance by `dt` seconds of the picture's time. Pass `None` when
    /// nothing is playing.
    ///
    /// The music is not listened to a frame of the picture at a time. Every
    /// sample that has arrived since the last frame is taken in, and the
    /// music is heard at a pace of its own, a `hop` of samples at a time,
    /// each exactly once (`step`): so what is heard, and when, is the same
    /// whether the picture is drawn 30 times a second or 240, and whether
    /// the sound arrives a few samples at a time or in bursts. What the
    /// picture is then shown (`show`) is what has been heard, as old as it
    /// is by the picture's own clock. And where the picture stood still for
    /// a while, all that sounded meanwhile is heard in its next few frames
    /// (`CATCH_UP`).
    pub fn update(&mut self, tap: Option<&Tap>, dt: f32) {
        let dt = dt.clamp(0.0005, 0.1);
        self.clock += dt as f64;
        self.frame_dt = dt;

        // ---- acquire --------------------------------------------------------
        let mut flowing = false;
        // How many of the frames that have arrived are heard now, and by
        // how many the picture is ahead of them.
        let (mut take, mut ahead) = (0u64, 0u64);
        if let Some(tap) = tap {
            let mut followed = self.tapped && self.all_heard;
            if tap.rate() != self.rate {
                self.configure(tap.rate());
                followed = false;
            }
            let written = tap.written();
            // Loopback capture delivers nothing at all while the system is
            // silent, so a stalled counter means silence, not a frozen frame.
            if written == self.last_written {
                self.stale_for += dt;
            } else {
                self.stale_for = 0.0;
                self.last_written = written;
            }
            let behind = written.wrapping_sub(self.read_to);
            if followed && written >= self.read_to {
                // All that has arrived, but for what is too long ago.
                let lost = behind.saturating_sub(Tap::HOLDS.min((BEHIND * self.rate as f64) as u64));
                if lost > 0 {
                    log::info!(
                        "the picture stood still for long: {:.1} s of sound went unheard",
                        lost as f64 / self.rate as f64
                    );
                    self.read_to += lost;
                    self.grid.missed_some();
                }
                take = (behind - lost).min((CATCH_UP * self.rate as f64) as u64);
            } else {
                // (From a tap not heard before, only the newest fifth of a
                // second.)
                take = behind.min(self.reach as u64);
                self.read_to = written.wrapping_sub(take);
                if behind > take {
                    self.grid.missed_some();
                }
            }
            ahead = written.wrapping_sub(self.read_to);
            flowing = self.stale_for < 0.12 || take > 0;
        } else {
            // (Nothing plays: what was still to be heard is heard no more.)
            self.read_to = self.last_written;
        }
        self.tapped = tap.is_some();
        if !flowing {
            // Silence, at the clock's pace.
            self.owed += dt as f64 * self.rate as f64;
            let mask = self.past.len() - 1;
            while self.owed >= 1.0 {
                self.owed -= 1.0;
                let at = self.fed as usize & mask;
                (self.past[at], self.past_side[at]) = (0.0, 0.0);
                self.fed += 1;
            }
        }
        self.flowing = flowing;

        // ---- hear -----------------------------------------------------------
        let hop = self.hop as u64;
        let before = self.heard;
        // (What sounded a while ago does not put back the count shown.)
        let now = (ahead > self.reach as u64).then_some(self.fed + ahead);
        if self.fed + take - self.heard >= hop {
            for onset in self.onsets.iter_mut().chain([&mut self.beat, &mut self.note]) {
                onset.fresh = true;
            }
        }
        loop {
            // (No more at once than the rings have room for, each piece heard
            // before the next is taken in.)
            let piece = take.min(self.reach as u64);
            if let Some(tap) = tap.filter(|_| piece > 0) {
                let mask = self.past.len() - 1;
                let (past, side, fed) = (&mut self.past, &mut self.past_side, &mut self.fed);
                tap.each(self.read_to, self.read_to.wrapping_add(piece), |m, s| {
                    let at = *fed as usize & mask;
                    (past[at], side[at]) = (m, s);
                    *fed += 1;
                });
                self.read_to = self.read_to.wrapping_add(piece);
                take -= piece;
            }
            while self.fed - self.heard >= hop {
                self.heard += hop;
                self.grid.ahead = now.map_or(0.0, |now| (now - self.heard) as f32 / self.rate as f32);
                self.step();
            }
            if take == 0 {
                break;
            }
        }
        if self.heard != before && self.purpose == For::Picture {
            self.show_heard();
        }

        // ---- show -----------------------------------------------------------
        // The picture's clock runs on between one arrival of sound and the
        // next (a little slow, so that it never runs away from the sound),
        // and is put right by each arrival. What has been heard is as old
        // as that clock makes it. (What has arrived and waits to be heard
        // has sounded too.)
        let rate = self.rate as f64;
        let now = (self.fed + self.last_written.wrapping_sub(self.read_to)) as f64;
        self.est = (self.est + dt as f64 * rate * 0.98).clamp(now, now + 0.5 * rate);
        let lead = ((self.est - self.heard as f64) / rate) as f32;
        self.lead = lead;
        self.show(dt, lead);
    }

    /// What sounds next is another song: for whoever plays the music to
    /// say when a file is loaded, or begun again. (Music from elsewhere is
    /// heard to be another song: after a silence, or where it plainly
    /// becomes other music.)
    pub fn expect_song(&mut self) {
        self.grid.expect_another();
    }

    /// What sounds next is the same song going on, after a pause. (Whatever
    /// the mind makes of the gap, for the next few seconds it is no other
    /// song.)
    pub fn expect_same(&mut self) {
        self.grid.expect_same();
        self.same_for = SAME_FOR;
    }

    /// What sounds next is the same song from another place in it: at what
    /// bar of its lines it goes on is not known.
    pub fn expect_leap(&mut self) {
        self.expect_same();
        self.phrase.leap();
    }

    /// Show the music's time and form as they are `known` from having
    /// heard the song through before (survey.rs), at the moment the
    /// picture's clock stands at (`heard_to`); or as the analyzer hears
    /// them itself (`None`). For whoever plays the music to call after
    /// each update.
    pub fn follow(&mut self, known: Option<Known>) {
        self.grid.know(known.map(|k| k.time));
        self.grid.show(self.lead);
        let form = &mut self.form;
        (form.next_in, form.drop_in) = (AGE_CAP, AGE_CAP);
        if let Some(k) = known {
            form.tell_part(k.part);
            (form.changes, form.age, form.next_in) = (k.changes, k.age, k.next_in);
            form.part_for = k.part_for;
            (form.drops, form.drop_age, form.drop_in) = (k.drops, k.drop_age, k.drop_in);
            if let Some((kind, sure)) = k.kind {
                (form.kind, form.kind_sure) = (kind, sure);
            }
        }
        self.follow_parts(&known);
        self.gather_sense();
    }

    /// Each part's word on the frame, after the grid's and the form's: the
    /// grid's own (grid.rs), the tempo's level, the song's arc, its
    /// phrases and the harmony's pull.
    fn follow_parts(&mut self, known: &Option<Known>) {
        let dt = self.frame_dt;
        self.follow_grid(known, dt);
        self.follow_level(known, dt);
        self.follow_arc(known, dt);
        self.follow_phrase(known, dt);
        self.follow_pull(known, dt);
    }

    /// Gathers what is sensed of the music (`sense`) from the parts that
    /// sense it, as a copy: at the end of `follow`, so once a frame of the
    /// picture. Where the music is heard and never followed (a survey, the
    /// scorer ahead, a measure of what is heard alone), `sense` stays
    /// unknown.
    pub fn gather_sense(&mut self) {
        let mut sense = self.sense;
        sense.gather(self);
        self.sense = sense;
    }

    /// Another song has begun: each part begins again with it, after the
    /// form and the feel.
    ///
    /// It is told late, and the parts have heard its first sounds by then,
    /// as they heard the song before: what they heard in the last `ago`
    /// seconds is the new song's, and is theirs to keep. (What came to a
    /// part at `time - ago` or later.) How late it is depends on how the
    /// song was told (`song_ago`):
    ///
    /// - by the silence before it, or on the word of whoever plays the
    ///   music: about a tenth of a second after its first sound;
    /// - by the mind, some seconds in: at the hop after the one the mind says
    ///   so in, whose notes the parts heard as before, or later where it was
    ///   held back (`tell_allowed`). The grid takes the last second and a
    ///   half for the new song's (and as much more as it was held back for);
    /// - by the grid, where the music goes on at another tempo with another
    ///   sound: the last four seconds are the new song's.
    ///
    /// (The mind's own forgetting in a long silence, `FORGET`, begins no
    /// song: where whoever plays the music has said that the same one goes
    /// on, none has begun. A part that hears with the mind sees it in
    /// `hushed`.)
    fn begin_song_parts(&mut self, ago: f32) {
        #[cfg(test)]
        self.songs_told.push((self.time, ago));
        self.begin_song_hearing(ago);
        self.begin_song_level(ago);
        self.begin_song_arc(ago);
        self.begin_song_phrase(ago);
        self.begin_song_pull(ago);
        self.begin_song_roles(ago);
    }

    /// How long ago the song just told began, in seconds, as the grid
    /// reckons it: as much of what it heard as it goes on by, which it takes
    /// to be the new song's. Where that is all there has been since a
    /// silence, it began with the first sound after it, which came a moment
    /// before the grid was told that there was any.
    fn song_ago(&self) -> f32 {
        let ago = self.grid.goes_by();
        // (From the beginning of the hop that first sound came in.)
        let sounded = (self.time - self.sounds_from) as f32 + self.pace;
        if sounded < ago + HELD_BACK { sounded } else { ago }
    }

    /// Hear the next `hop` of the music: the window of it that ends at
    /// `heard`. Everything that is found out about the music is found out
    /// here, `pace` seconds at a time.
    fn step(&mut self) {
        let dt = self.pace;
        self.time += dt as f64;
        let (n, held) = (self.fft.len(), self.samples.len());
        // (The rings' newest, in two pieces where they go round.)
        let from = self.heard.wrapping_sub(held as u64) as usize & (self.past.len() - 1);
        let first = held.min(self.past.len() - from);
        for (to, ring) in [(&mut self.samples, &self.past), (&mut self.side, &self.past_side)] {
            to[..first].copy_from_slice(&ring[from..from + first]);
            to[first..].copy_from_slice(&ring[..held - first]);
        }

        // ---- spectrum -------------------------------------------------------
        let picture = self.purpose == For::Picture;
        if picture {
            self.fft.spectrum(
                &self.samples[held - n..],
                &mut self.mags,
                &mut self.mid_re,
                &mut self.mid_im,
            );
            self.fft.spectrum(
                &self.side[held - n..],
                &mut self.side_mags,
                &mut self.side_re,
                &mut self.side_im,
            );
        } else {
            self.fft.magnitudes(&self.samples[held - n..], &mut self.mags);
        }
        let bin_hz = self.rate as f32 / n as f32;

        // ---- silence --------------------------------------------------------
        // With nothing anywhere that the picture would show (see `show`),
        // there is nothing to listen to. (The spectrum's second bin is left
        // out, where `F_MIN` lies at 8 and 16 kHz: a device's trace of a
        // constant offset shows in it.)
        let (k0, k1) = (
            ((F_MIN / bin_hz) as usize).max(2),
            ((F_MAX / bin_hz) as usize).min(n / 2 - 1),
        );
        let silent = !self.mags[k0..=k1].iter().any(|&m| m >= QUIET);
        // (Nor where a microphone hears nothing but the room it stands in.)
        let room = self.hear_room(bin_hz);
        if silent || room {
            self.silent_for += dt;
        } else {
            if self.silent_for > 1.0 {
                self.sounds_from = self.time;
            }
            self.silent_for = 0.0;
        }
        let idle_target = if self.silent_for > 1.0 { 1.0 } else { 0.0 };
        // Drift into the ambient animation slowly, but snap out of it for music.
        let idle_rate = if idle_target < self.idle { 6.0 } else { 1.6 };
        self.idle += (idle_target - self.idle) * (1.0 - (-dt * idle_rate).exp());
        let idle = self.idle;
        let t = self.time as f32;

        // ---- beat and onset detection ----------------------------------------
        let whole = self.mags.iter().map(|m| m * m).sum::<f32>().sqrt();
        self.loud = whole.max(self.loud * (-dt * 0.3).exp());
        // A band more than 26 dB under the whole mix, or 70 dB under full
        // scale, is measured against that floor instead of its own peak.
        let floor = (self.loud * 0.05).max(3e-4);
        // In the first instant after silence nothing is known about the mix
        // yet, and a band holding only the faint edge of what is arriving
        // elsewhere would count it as a hit. Until there is something to go
        // by, a band has to hold a real share of the sound to fire.
        if whole > 1e-3 && !room {
            self.heard_for += dt;
        } else if self.silent_for > 1.0 {
            self.heard_for = 0.0;
        }
        let floor = if room {
            // (Nothing in the room is ever struck or played.)
            floor.max(whole * 20.0)
        } else if self.heard_for < 0.15 {
            floor.max(whole * 0.3)
        } else {
            floor
        };
        // The trail lags the spectrum by 30 ms whatever the frame rate: a
        // level that climbs steadily stands the same height above it at 30
        // frames a second as at 240. (An exponential follower would lag by
        // more the slower the frames come, and find more onsets.)
        let follow = (dt / 0.03).min(1.0);
        for ((rise, trail), &m) in self.rise.iter_mut().zip(&mut self.trail).zip(&self.mags) {
            *rise = (m - *trail).max(0.0);
            *trail += (m - *trail) * follow;
        }
        // What a note's partials are measured against (see `tonal_flux`):
        // the sound within a vibrato's reach of each bin as it stood a moment
        // ago (`NOTE_LAG`), and the most that has stood there since, falling
        // away slowly. The moment ago is the sound as it was then, between
        // the frames either side, and not a level that follows it: a
        // follower smooths a waver more the faster the frames come, and would
        // find more in it.
        let last = self.mags.len() - 1;
        let top = self.reaches.len() - 1;
        self.squares.clear();
        self.squares.push(0.0);
        let mut sum = 0.0f64;
        for &m in &self.mags[..=self.reaches[top].1] {
            sum += (m * m) as f64;
            self.squares.push(sum);
        }
        let mut widened = self.spare.pop().unwrap_or_default();
        widened.clear();
        let squares = &self.squares;
        let within = |&(lo, hi): &(usize, usize)| ((squares[hi + 1] - squares[lo]).max(0.0) as f32).sqrt();
        widened.extend(self.reaches.iter().map(within));
        for (age, _) in &mut self.recent {
            *age += dt;
        }
        // (All but the youngest that is old enough have served.)
        while self.recent.len() >= 2 && self.recent[1].0 >= NOTE_LAG {
            let (_, old) = self.recent.pop_front().expect("two at least");
            self.spare.push(old);
        }
        let fall = (-dt / NOTE_HOLD).exp();
        self.held.resize(top + 1, 0.0);
        match (self.recent.front(), self.recent.get(1)) {
            (Some((older, a)), Some((younger, b))) if *older >= NOTE_LAG => {
                let w = (older - NOTE_LAG) / (older - younger).max(1e-6);
                for (k, h) in self.held.iter_mut().enumerate() {
                    *h = (a[k] + (b[k] - a[k]) * w).max(*h * fall);
                }
            }
            (Some((_, a)), _) => {
                for (h, &s) in self.held.iter_mut().zip(a) {
                    *h = s.max(*h * fall);
                }
            }
            _ => self.held.iter_mut().for_each(|h| *h *= fall),
        }
        self.recent.push_back((0.0, widened));
        // The beat and the kick are the pulse of the music and always
        // count; reactivity only decides how many claps and hats do.
        let keen = self.reactivity;
        let band = |lo: f32, hi: f32| {
            let k0 = ((lo / bin_hz).round() as usize).clamp(1, last);
            let k1 = ((hi / bin_hz).round() as usize).clamp(k0, last);
            self.rise[k0..=k1].iter().map(|r| r * r).sum::<f32>().sqrt()
        };
        // How much new sound there is in the low end, above it and in the mids.
        let (lows, highs, mids) = (band(30.0, 150.0), band(150.0, 14_000.0), band(300.0, 3500.0));

        // Something arrived in the low end. It is a beat (or a kick, below)
        // if a good share of the new sound is down there (the bottom of a
        // snare, or of any burst of noise, comes with far more above it)
        // and it is not a bass note: see [`Onset::settle`].
        let passes = || band(30.0, 200.0) >= 0.5 * band(200.0, 14_000.0);
        self.kick_weight = lows.max(self.kick_weight * (-dt * 12.0).exp());
        self.thump.1 += dt;
        if self.thump.1 > KICK_MEMORY {
            self.thump.0 = 0.0;
        }
        let heavy = self.thump.0 > 0.0 && lows >= 0.5 * self.thump.0;
        // The same new sound, band by band, for the grid; and how loud each
        // band is, to weigh it against. (And how many kicks and snares there
        // had been, to tell which are new.)
        let grid_flux = grid::BANDS.map(|(lo, hi)| band(lo, hi));
        let grid_level = grid::BANDS.map(|(lo, hi)| {
            let k0 = ((lo / bin_hz).round() as usize).clamp(1, last);
            let k1 = ((hi / bin_hz).round() as usize).clamp(k0, last);
            self.mags[k0..=k1].iter().map(|m| m * m).sum::<f32>().sqrt()
        });
        let counted = [
            self.onsets[0].count,
            self.onsets[1].count,
            self.onsets[2].count,
            self.note.count,
        ];
        let mut looked = false;
        let before = (self.beat.since, self.beat.hardest);
        let fired = self
            .beat
            .probe(&self.mags, &self.rise, bin_hz, floor, 1.0, dt)
            .filter(|_| passes());
        if fired.is_some() || self.beat.doubt.is_some() {
            self.born.find(&self.rise, bin_hz, floor * 0.05, dt);
            looked = true;
            self.beat.settle(fired, before, lows, heavy, &self.born, dt);
        }

        // The kick: something arrived in the very bottom, a good share of
        // all that is new is down there, and it is no bass note. (The drum
        // net below hears kicks too, but this is the better ear for them:
        // on recordings of real bands it is right more often.)
        let gathered = self.drums.word == Word::Gathered;
        let kick = if gathered { &mut self.deep } else { &mut self.onsets[0] };
        let (before, told) = ((kick.since, kick.hardest), kick.count);
        let fired = kick
            .probe(&self.mags, &self.rise, bin_hz, floor, 1.0, dt)
            .filter(|_| lows >= 0.5 * highs);
        if fired.is_some() || kick.doubt.is_some() {
            if !looked {
                self.born.find(&self.rise, bin_hz, floor * 0.05, dt);
                looked = true;
            }
            // How heavy the kicks are is learned from each one; and
            // unlearnt, if what was taken for one on the strength of it
            // was a bass note.
            match kick.settle(fired, before, lows, heavy, &self.born, dt) {
                Some((_, Low::Note)) => self.thump.0 = 0.0,
                Some((weight, _)) if self.thump.0 > 0.0 => {
                    self.thump = (self.thump.0 + (weight - self.thump.0) * 0.3, 0.0);
                }
                Some((weight, _)) => self.thump = (weight, 0.0),
                None => {}
            }
        }

        // The snare (or clap) and the hats: what the net makes of the sound
        // up to now (drums.rs). Reactivity decides how many of them count:
        // the less of it, the surer the net has to be of one, the longer
        // since the last and the harder it has to be beside the others,
        // so a busy hi-hat line thins out to its accents.
        let reluctance = 1.0 - keen.clamp(0.0, 1.0);
        let wary = WARY * (reluctance - 0.5);
        let all = lows * lows + highs.powi(2);
        let heed = Heed {
            sure: [drums::SURE[0], drums::SURE[1] + wary, drums::SURE[2] + wary],
            apart: [
                KICKS_APART,
                SNARES_APART * (1.0 + 1.5 * reluctance),
                HATS_APART * (1.0 + 1.5 * reluctance),
            ],
            least: [0.0, ACCENT * reluctance, ACCENT * reluctance],
            thump: (gathered && self.deep.count > told).then(|| lows * lows / all.max(1e-12)),
        };
        let newest = &self.samples[held - self.drums.window()..];
        let (long, long_hz) = match &mut self.long {
            Some((fft, mags)) => {
                fft.magnitudes(&self.samples, mags);
                (&mags[..], self.rate as f32 / held as f32)
            }
            None => (&self.mags[..], bin_hz),
        };
        let mut struck = self.drums.hear(newest, long, long_hz, dt, &heed);
        // (A kick that its own detector told of too is as hard as that says.)
        if self.drums.thumped() {
            struck[0] = struck[0].map(|_| self.deep.hits[0]);
        }
        // (Nothing is struck in a silence, whatever its hiss does. A soft hat
        // between two kicks counts as one itself, as no part of its spectrum
        // stands out: gathered, the net is heard until the music has
        // stopped.)
        let sounding = self.silent_for == 0.0 || gathered && self.silent_for <= 1.0;
        let nets = if gathered { 0 } else { 1 };
        for (c, onset) in self.onsets.iter_mut().enumerate().skip(nets) {
            onset.tick(dt);
            onset.near(self.drums.near[c]);
            if let Some(strength) = struck[c].filter(|_| sounding) {
                onset.strike(strength);
            }
        }
        // What pulses with the low end goes by the kicks where a small
        // speaker or a microphone has left nothing of it.
        if gathered {
            self.low_end.hear(lows, highs, dt);
            let kick = struck[0].filter(|_| sounding && self.low_end.gone());
            if let Some(strength) = kick.filter(|_| self.beat.heard[0] > self.beat.gap) {
                self.beat.since = 0.0;
                self.beat.strike(strength);
            }
        }
        #[cfg(test)]
        {
            let within = |v: &[f32], lo: f32, hi: f32| {
                let k0 = ((lo / bin_hz).round() as usize).clamp(1, last);
                let k1 = ((hi / bin_hz).round() as usize).clamp(k0 + 1, last);
                v[k0..k1].iter().map(|m| m * m).sum::<f32>().sqrt()
            };
            self.drums.note(
                self.heard as f64 / self.rate as f64,
                std::array::from_fn(|v| self.onsets[v].count > counted[v]),
                self.onsets[0].nearness(),
                |lo, hi| within(&self.rise, lo, hi),
                |lo, hi| within(&self.mags, lo, hi),
            );
        }

        // A note: partials arriving in the mids, more than lately. (The
        // bass note's ladder is found first: its overtones are no note.)
        self.note.tick(dt);
        self.ladder.find(&self.mags, bin_hz, floor * 0.05, dt);
        let knee = (self.loud * NOTE_KNEE).max(1e-6);
        let now = &self.recent.back().expect("this frame's").1;
        let flux = tonal_flux(
            &self.mags,
            now,
            &self.held,
            bin_hz,
            knee,
            &self.ladder,
            &mut self.partials,
        );
        // The partials that came in lately, each at its most.
        self.fresh.retain_mut(|p| {
            p.2 += dt;
            p.2 <= FRESH
        });
        for &(hz, rise) in &self.partials {
            match self.fresh.iter_mut().find(|p| (p.0 - hz).abs() < hz * 0.012) {
                Some(p) if rise >= p.1 => *p = (hz, rise, 0.0),
                Some(_) => {}
                None => self.fresh.push((hz, rise, 0.0)),
            }
        }
        if let Some(strength) = self.note.judge(flux, keen, dt) {
            self.pending.push((CONFIRM, strength));
        }
        if room {
            self.pending.clear();
        }
        // A note does not count until it has waited a moment: a bass note
        // brings its overtones into the mids, and they are no note of the
        // tune's. Not if at any time while it waits, the ladder born there
        // holds most of the new sound.
        if !self.pending.is_empty() {
            if !looked {
                self.born.find(&self.rise, bin_hz, floor * 0.05, dt);
            }
            // (And brings its own register too: the partials of a chord may
            // stand where the rungs of a ladder would, with nothing below.)
            let above = self.born.weight(300.0, 3500.0);
            let of_bass = self.born.note().is_some()
                && above >= 0.5 * mids
                && self.born.weight(0.0, BASS_TOP * 1.2) >= 0.25 * above;
            if of_bass {
                self.pending.clear();
            }
        }
        for (pitch, heard) in self.note_pitch.iter_mut().zip(self.note.heard) {
            if heard < FOLLOW && *pitch > 0.0 {
                *pitch = followed(*pitch, &self.mags, bin_hz);
            }
        }
        let (note, pitches, fresh) = (&mut self.note, &mut self.note_pitch, &self.fresh);
        let (mags, bass) = (&self.mags, &self.ladder);
        let mut confirmed = 0;
        self.pending.retain_mut(|(wait, strength)| {
            *wait -= dt;
            if *wait > 0.0 {
                return true;
            }
            note.strike(*strength);
            pitches.rotate_right(1);
            pitches[0] = pitch_of(fresh, mags, bin_hz, bass);
            confirmed += 1;
            false
        });
        // (Each note confirmed in this hop, the first first, for the
        // tune's shape, which is heard beside the mind only.)
        if self.mind.is_some() {
            for k in (0..confirmed.min(self.note_pitch.len())).rev() {
                let (pitch, hard) = (self.note_pitch[k], self.note.hits[k]);
                #[cfg(test)]
                self.notes_handed.push((pitch, hard, self.time));
                self.hear_note(pitch, hard, self.time);
            }
        }

        // ---- chroma: energy per pitch class ----------------------------------
        // Spectral peaks between 120 Hz and 4 kHz, each refined to a fraction
        // of an FFT bin and added to the pitch class it is nearest to.
        let k0 = ((120.0 / bin_hz).ceil() as usize).max(1);
        let k1 = ((4000.0 / bin_hz) as usize).min(last - 1);
        let mut classes = [0.0f32; 12];
        // The same peaks note by note, unfolded, and those below them down
        // to 60 Hz: for the nets that tell chords (looks.rs).
        let mut semis = [0.0f32; NOTES];
        // The same, less what belongs to the bass: its overtones stand in
        // this range too, and are no tune. (Its ladder was found above.)
        let mut tunes = [0.0f32; 12];
        // The tune: how much pitched sound there is above the bass, and
        // where on a log-frequency scale its weight lies.
        let (mut tune, mut tune_height) = (0.0f32, 0.0f32);
        for k in k0..=k1 {
            let m = self.mags[k];
            if m < 1e-4 || m <= self.mags[k - 1] || m < self.mags[k + 1] {
                continue;
            }
            let hz = (k as f32 + crest(self.mags[k - 1], m, self.mags[k + 1])) * bin_hz;
            let note = 69.0 + 12.0 * (hz / 440.0).log2();
            // Peaks that fall between two notes are more likely noise, and
            // ones that have only just appeared may be a drum passing through
            // (a kick sweeps down across an octave or two on its way).
            let in_tune = 1.0 - (note - note.round()).abs();
            let settled = 1.0 - (self.rise[k] / m).min(1.0);
            let weight = m * in_tune * settled;
            let class = (note.round() as i32).rem_euclid(12) as usize;
            classes[class] += weight;
            if let Some(semi) = semis.get_mut((note.round() as i32 - LOWEST) as usize) {
                *semi += weight;
            }
            let share = self.ladder.claim(hz, m, bin_hz) / m;
            let weight = weight * (1.0 - share * share).max(0.0).sqrt();
            tunes[class] += weight;
            if hz >= 250.0 {
                tune += weight;
                tune_height += weight * (hz / 250.0).ln();
            }
        }

        for k in ((60.0 / bin_hz).ceil() as usize).max(1)..k0 {
            let m = self.mags[k];
            if m < 1e-4 || m <= self.mags[k - 1] || m < self.mags[k + 1] {
                continue;
            }
            let hz = (k as f32 + crest(self.mags[k - 1], m, self.mags[k + 1])) * bin_hz;
            let note = 69.0 + 12.0 * (hz / 440.0).log2();
            let weight = m * (1.0 - (note - note.round()).abs()) * (1.0 - (self.rise[k] / m).min(1.0));
            if let Some(semi) = semis.get_mut((note.round() as i32 - LOWEST) as usize) {
                *semi += weight;
            }
        }
        // (The looks are made of all this as it was heard. To everything else
        // the room alone is a silence.)
        let as_heard = (classes, grid_flux);
        let (classes, grid_flux, grid_level) = if room {
            (tunes, tune) = ([0.0; 12], 0.0);
            ([0.0; 12], [0.0; 5], [0.0; 5])
        } else {
            (classes, grid_flux, grid_level)
        };

        // ---- the continuous voices: bass line and melody ---------------------
        // The bass line is the low end while it holds steady. A kick does
        // not: it swells for an instant and is dying away from then on. So
        // a reading is only taken when the level is where it was a moment
        // ago, and not in the tenth of a second after a kick, when its swell
        // would pass for steady. Between readings the last one stands.
        let k0 = ((40.0 / bin_hz).round() as usize).max(1);
        let k1 = ((140.0 / bin_hz).round() as usize).clamp(k0, last);
        let low = self.mags[k0..=k1].iter().map(|m| m * m).sum::<f32>().sqrt();
        let was = self.low_trail;
        self.low_trail += (low - was) * (dt / 0.04).min(1.0);
        let steady = (low - was).abs() <= 0.15 * low.max(was) + floor * 0.1;
        // Nor does a dying kick hold a candle to what it was a fifth of a
        // second ago; a bass note, or a silence, does.
        while self.lows.front().is_some_and(|&(at, _)| self.time - at > 0.2) {
            self.lows.pop_front();
        }
        self.lows.push_back((self.time, low));
        let lately = self.lows.iter().map(|&(_, v)| v).fold(0.0, f32::max);
        if steady && self.onsets[0].heard[0] > KICK_SWELL && low >= 0.6 * lately {
            self.low_held = low;
        }
        let held = self.low_held;
        // Each is measured against its own loudest lately, so that a tune
        // does not seem to fade when the drums come in over it; but against
        // a fair share of the whole mix at least, so that the tail of a
        // kick is not taken for a bass line.
        let follow = |level: f32, least: f32, peak: &mut f32, out: &mut f32, ambient: f32| {
            *peak = level.max(*peak * (-dt * 0.12).exp());
            let heard = (level / peak.max(least)).min(1.0);
            let v = heard * (1.0 - idle) + ambient * idle;
            *out += (v - *out) * (1.0 - (-dt * if v > *out { 22.0 } else { 4.0 }).exp());
        };
        follow(
            held,
            self.loud * 0.5,
            &mut self.bass_peak,
            &mut self.bassline,
            0.3 + 0.15 * (t * 0.43).sin(),
        );
        // Only what stands above the level that all twelve pitch classes
        // share is tune; the rest is noise that happens to have peaks.
        // (Noise can pile up in one class by chance; how clearly there is
        // a key at all, as of the last frame, settles it.)
        let above = |classes: &[f32; 12]| {
            let shared = classes.iter().sum::<f32>() / 12.0;
            classes.iter().map(|c| (c - shared).max(0.0)).sum::<f32>() * self.tonal * self.tonal
        };
        let (pitched, voiced) = (above(&tunes), above(&classes));
        // A tune holds its notes. What flashes through the spectrum as one
        // bass note runs into the next (for a moment its overtones stand
        // nowhere in particular) does not last, and is not one.
        while self.tunes.front().is_some_and(|&(at, _)| self.time - at > HOLD as f64) {
            self.tunes.pop_front();
        }
        self.tunes.push_back((self.time, pitched));
        let pitched = self.tunes.iter().map(|&(_, v)| v).fold(f32::MAX, f32::min);
        // (Its fair share of the mix is smaller while a bass line plays:
        // the bass makes the mix louder and the tune no bigger, now that
        // its overtones are not counted as tune. That takes a bass line
        // which has overtones, a third of the pitched sound or more: a low
        // end that holds steady without them took nothing from the tune.)
        let all = classes.iter().sum::<f32>();
        let taken = if all > 0.0 {
            1.0 - tunes.iter().sum::<f32>() / all
        } else {
            0.0
        };
        let rate = if taken > self.taken { 22.0 } else { 4.0 };
        self.taken += (taken - self.taken) * (1.0 - (-dt * rate).exp());
        follow(
            pitched,
            self.loud * 0.1 * (1.0 - 0.55 * self.bassline.min(3.0 * self.taken)),
            &mut self.tune_peak,
            &mut self.melody,
            0.35 + 0.15 * (t * 0.31).cos(),
        );
        follow(
            voiced,
            self.loud * 0.1,
            &mut self.voiced_peak,
            &mut self.voiced,
            0.35 + 0.15 * (t * 0.31).cos(),
        );
        // How high the tune sits: the center of its weight, on a log scale
        // from 250 Hz to 2 kHz. With no tune to speak of, it stays put.
        if pitched > 0.2 * self.tune_peak.max(floor) && tune > 0.0 {
            let height = (tune_height / tune / 8.0f32.ln()).clamp(0.0, 1.0);
            self.pitch += (height - self.pitch) * (1.0 - (-dt * 6.0).exp());
        }
        let wander = 0.5 + 0.25 * (t * 0.17).sin();
        self.pitch += (wander - self.pitch) * idle * (1.0 - (-dt * 2.0).exp());
        // What all twelve have in common is noise and drums, not harmony.
        let mean = classes.iter().sum::<f32>() / 12.0;
        let max = classes.iter().cloned().fold(1e-4, f32::max);
        let up = 1.0 - (-dt * 14.0).exp();
        let down = 1.0 - (-dt * 3.5).exp();
        let (mut kx, mut ky, mut total) = (0.0, 0.0, 0.0);
        for (i, cur) in self.chroma.iter_mut().enumerate() {
            // Seven semitones per step walks the circle of fifths.
            let angle = (i * 7 % 12) as f32 / 12.0 * TAU;
            let heard = ((classes[i] - mean).max(0.0) / max * (12.0 / 11.0)).min(1.0);
            // While idle, a cluster of related notes drifts around the circle.
            let ambient = 0.75 * (0.5 + 0.5 * (angle - t * 0.25).cos()).powi(2);
            let v = heard * (1.0 - idle) + ambient * idle;
            *cur += (v - *cur) * if v > *cur { up } else { down };
            kx += *cur * angle.cos();
            ky += *cur * angle.sin();
            total += *cur;
        }
        self.tonal = (kx.hypot(ky) / total.max(1.0)).min(1.0);
        // A weak tonal center pulls weakly, so noise leaves the key where the
        // last chord put it rather than spinning it.
        // Asked to react less, the key also takes longer to move: within a
        // chord it shifts a little with every note, and a picture steered
        // by it would never rest.
        let react = self.reactivity.clamp(0.0, 1.0);
        // And with no tune to speak of (drums alone) it does not move at
        // all: there is no key to find, only noise to mistake for one.
        let tuned = smoothstep(0.05, 0.3, self.voiced);
        let pull = 1.0 - (-dt * (0.35 + 1.65 * react * react * react) * tuned).exp();
        self.key.0 += (kx / 12.0 - self.key.0) * pull;
        self.key.1 += (ky / 12.0 - self.key.1) * pull;
        if self.key.0.hypot(self.key.1) > 1e-4 {
            self.harmony = (self.key.1.atan2(self.key.0) / TAU).rem_euclid(1.0);
        }
        // (Of what follows, nothing says when something is struck, or how high
        // the tune is.)
        if self.purpose == For::Hits {
            return;
        }

        // ---- the stereo image, the grid, the chord and the key -----------------
        let music = self.flowing && idle < 0.5;
        if picture {
            self.stereo_image(dt);
            self.chords
                .update(&self.chroma, self.voiced, self.ladder.f0, self.bassline, dt, music);
        }
        let voices = [&self.onsets[0], &self.onsets[1], &self.onsets[2], &self.note];
        #[cfg(test)]
        if let Some(told) = &mut self.told {
            let new = |v: usize| (voices[v].count > counted[v]).then_some(voices[v].hits[0]);
            told.push(grid::Told {
                flux: grid_flux,
                level: grid_level,
                kick: new(0),
                snare: new(1),
                chord: self.chords.changed,
                live: music,
                hat: new(2),
                note: new(3),
                classes,
                bass: self.ladder.f0,
                bassline: self.bassline,
                pitch: self.note_pitch[0],
                first: self.first,
                said: self.said,
                said_for: self.said_for,
                form: self.form_said,
                missed: false,
            });
        }
        let hits = std::array::from_fn(|v| voices[v].count > counted[v]);
        // (How hard each was, where one was told; and the kick and the
        // snare alone.)
        let struck: [f32; 4] = std::array::from_fn(|v| if hits[v] { voices[v].hits[0] } else { 0.0 });
        let hard = [struck[0], struck[1]];
        if let Some(hops) = &mut self.hops {
            hops.push(grid::Hop {
                flux: grid_flux,
                level: grid_level,
                classes,
                hits: hard,
                live: music,
                said: self.said,
                said_for: self.said_for,
            });
        }
        self.grid.advise(self.first);
        self.grid.advise_beat(self.said, self.said_for);
        self.said_for += dt;
        let songs = self.grid.songs();
        self.grid.update(&grid_flux, &grid_level, &classes, hard, music, dt);
        // (After a silence the pulse net hears afresh too: what it heard
        // before says nothing of what sounds now. It begins again while
        // it is still silent, and hears the music come back from its first
        // sound: begun again only once the grid had the music back, it
        // missed the first tenth of a second of it, and measured, beats
        // and bars in a song's first ten seconds after a silence went the
        // worse for that.)
        let afresh = (self.grid.hear_anew() || self.grid.after_a_silence())
            && if silence_restart() {
                self.grid.hear_anew()
            } else {
                self.grid.after_a_silence()
            };
        if afresh && net_afresh() {
            if let Some(pulse) = &mut self.pulse {
                pulse.begin_again();
            }
            self.said = grid::Said::default();
        }
        // (A song the grid has told of by its own rules, the mind is not
        // to tell of again when it becomes sure of it later.)
        if self.grid.songs() != songs
            && let Some(mind) = &mut self.mind
        {
            mind.told_already();
        }
        // (Another song: the form begins again with it.)
        let begun = self.grid.songs() != self.songs;
        if begun {
            self.songs = self.grid.songs();
            self.form.begin_song();
            self.feel.begin_again();
        }
        if let Some(said) = self.form_said.take() {
            self.form.advise(&said, music);
        }
        self.form
            .update(&grid_level, &grid_flux, &classes, hits, music, self.grid.heard(), dt);
        self.feel.update(self.grid.heard(), hits, music);

        // ---- the song, summed up for the nets that weigh it up -----------------
        let bass = if self.ladder.f0 > 0.0 {
            69.0 + 12.0 * (self.ladder.f0 / 440.0).log2()
        } else {
            0.0
        };
        let look = self.looker.hear(&Heard {
            mags: &self.mags,
            bin_hz,
            classes: &as_heard.0,
            semis: &semis,
            flux: &as_heard.1,
            hits: struck,
            measures: [
                self.bassline,
                self.melody,
                self.voiced,
                self.tonal,
                self.width,
                self.balance,
                self.stereo,
                bass,
            ],
        });
        if let (Some(look), Some(looks)) = (look, &mut self.looks) {
            looks.push(look);
        }
        if let Some(look) = look {
            self.look = Some((if room { looks::silenced(&look) } else { look }, 0));
        }
        // (Each part begins again with another song too, whose first sounds
        // it has heard by now.)
        if begun {
            self.begin_song_parts(self.song_ago());
        }
        self.same_for = (self.same_for - dt).max(0.0);
        self.hear_look();
        if picture {
            self.hear_phrase();
            self.hear_pull();
        }
    }

    /// The nets' word on the newest look, and each part's. The nets take
    /// turns, two hops apart: asked all at once they would make that one hop
    /// several times as long as the rest, and the frame of the picture it is
    /// heard in late. (Two, so that a piece of sound of 10 ms, which is
    /// heard in one frame, has one of them at most. A Mac's pieces are a
    /// little longer, and have two now and then.) So the last of them has
    /// its say 30 ms after the first.
    fn hear_look(&mut self) {
        let Some((look, hops)) = self.look.take() else {
            return;
        };
        match hops {
            0 => {
                self.hear_pulse(&look);
                self.hear_level(&look);
            }
            // (These two together: the key goes by both.)
            2 => {
                self.hear_chords(&look);
                self.hear_form(&look);
            }
            4 => self.hear_who(&look),
            // (The mind may say that another song has begun, with no silence
            // before it and at whatever tempo: the grid is told, and counts
            // it unless it has told of that song itself.)
            6 => {
                self.hear_mind(&look);
                self.hear_arc(&look);
                return;
            }
            _ => {}
        }
        self.look = Some((look, hops + 1));
    }

    /// The pulse net's word on where the bar is, for the grid's next
    /// hops: the third of its answers is how near the first beat of a
    /// bar the music is (1 on it, 0 a beat to either side). It counts
    /// only while the net takes the music at the grid's own tempo
    /// (the answers from the fifth on are for forty tempos, sixteen
    /// to a doubling, from 40 beats a minute up): a net that counts
    /// half as fast means bars twice as long. And not where the kick
    /// falls on every beat: in the made-up songs of that kind
    /// (band.rs) the net has the bar a beat off. (Of real songs of
    /// that kind it tells the bar as well as of others, so on more
    /// such music measured this may go.)
    fn hear_pulse(&mut self, look: &Look) {
        let Some(pulse) = &mut self.pulse else {
            return;
        };
        let out = pulse.hear(look);
        let likeliest = grid::Said::likeliest(out);
        let apart = (40.0 * 2f32.powf(likeliest as f32 / 16.0) / self.grid.tempo.max(1.0))
            .log2()
            .abs();
        let taught = self.feel.kind(self.grid.lock) != super::feel::Kind::FourOnTheFloor;
        self.first = if apart < PULSE_AGREES && taught {
            out[2].clamp(0.0, 1.0)
        } else {
            0.0
        };
        // Its word on the beat itself: how fast, where it falls, and
        // how sure of each (`grid::Said::of`).
        self.said = grid::Said::of(out);
        self.said_for = 0.0;
    }

    /// The harmony net's word on the chord and the key, for the chords'
    /// next hops. Of its answers, 25 are for the chord and 25 for the
    /// key: each of the 24, and none at all.
    fn hear_chords(&mut self, look: &Look) {
        let Some(net) = &mut self.chord_net else {
            return;
        };
        let out = net.hear(look);
        self.chord_answer.clear();
        self.chord_answer.extend_from_slice(out);
        let likely = |of: &[f32]| -> [f32; 24] {
            let most = of.iter().cloned().fold(f32::MIN, f32::max);
            let all: f32 = of.iter().map(|x| (x - most).exp()).sum();
            std::array::from_fn(|i| (of[i] - most).exp() / all)
        };
        self.chords.advise(&likely(&out[25..50]), &likely(&out[50..75]));
    }

    /// The form net's word on the song's parts, for the form's next hop.
    fn hear_form(&mut self, look: &Look) {
        if let Some(net) = &mut self.form_net {
            self.form_said = Some(super::form::Said::of(net.hear(look)));
        }
    }

    /// The who net's word on whether somebody sings. (In silence,
    /// nobody. The kinds of instrument are still the mind's to say:
    /// on real songs the who net tells the drums and the bass no
    /// better, and on rendered ones worse.)
    fn hear_who(&mut self, look: &Look) {
        if let Some(net) = &mut self.who {
            let sounds = (look[..looks::BANDS].iter().sum::<f32>() > SOUND) as u32 as f32;
            let (voice, kinds) = super::who::heard(net.hear(look));
            self.singing += PLAYING * (sounds * voice - self.singing);
            self.who_kinds = kinds;
        }
    }

    /// The mind's word on the song (where this analyzer has one): who
    /// plays, and whether another song has begun, which the grid is told
    /// where the mind is asked (`songs_by_ear`): at once, or once the tell
    /// is allowed (`tell_allowed`), if the mind has not been unsure of it by
    /// then.
    fn hear_mind(&mut self, look: &Look) {
        let Some(mind) = &mut self.mind else {
            return;
        };
        // (Through a long silence it is shown nothing, and begins
        // again at the first sound after it.)
        let was = self.hushed;
        self.hushed = if look[..looks::BANDS].iter().sum::<f32>() > SOUND {
            0.0
        } else {
            (was + 1.0 / looks::A_SECOND as f32).min(FORGET)
        };
        if self.hushed >= FORGET && was < FORGET {
            mind.begin_again();
        }
        let another = self.hushed < FORGET && mind.see(look);
        let unsure = mind.unsure_since();
        for (shown, sure) in self.playing.iter_mut().zip(mind.playing()) {
            *shown += PLAYING * (sure - *shown);
        }
        // (It says so once. So a song that may not be told yet is kept.)
        if another && self.by_ear && self.same_for <= 0.0 {
            self.untold = Some(0.0);
        }
        if let Some(waited) = self.untold.take().filter(|_| !unsure) {
            if self.tell_allowed() {
                self.grid.another_song(waited);
            } else {
                self.untold = Some(waited + 1.0 / looks::A_SECOND as f32);
            }
        }
        self.hear_roles(look);
    }

    /// Show the picture what has been heard: the spectrum, the waveform and
    /// the band energies, eased frame by frame (`dt` seconds since the last
    /// one), and every hit and the grid as old as they are now, `lead`
    /// seconds on from the last of the music that was listened to.
    fn show(&mut self, dt: f32, lead: f32) {
        for onset in self.onsets.iter_mut().chain([&mut self.beat, &mut self.note]) {
            onset.show(lead);
        }
        if self.purpose == For::Hits {
            return;
        }
        self.grid.show(lead);
        if self.purpose == For::Song {
            return;
        }
        let n = self.fft.len();
        let idle = self.idle;
        let t = self.clock as f32;

        // ---- spectrum -------------------------------------------------------
        // Automatic gain: follow the loudest bin, releasing over a few seconds,
        // so a quiet source (low system volume, a distant microphone) still
        // fills the screen. The floor stops us amplifying pure noise.
        self.agc = self.tallest.max(self.agc * (-dt * 0.35).exp());
        let gain = self.sensitivity / self.agc.max(0.25);

        // ---- contrast -------------------------------------------------------
        let (mut sum, mut moment) = (0.0, 0.0);
        for (i, (v, tilted)) in self.shaped.iter_mut().zip(&self.tilted).enumerate() {
            let c = ((tilted * gain).clamp(0.0, 1.0) - 0.2).max(0.0) / 0.8;
            *v = c * c.sqrt(); // ^1.5
            sum += *v;
            moment += *v * (i as f32 + 0.5);
        }

        // ---- brightness and fullness ----------------------------------------
        // With nothing sounding the centroid has no meaning: hold it, and let
        // the ambient animation sway it instead.
        let heard = if sum > 0.5 {
            moment / (sum * BINS as f32)
        } else {
            self.centroid
        };
        let centroid = heard * (1.0 - idle) + (0.42 + 0.14 * (t * 0.21).sin()) * idle;
        self.centroid += (centroid - self.centroid) * (1.0 - (-dt * 7.0).exp());
        let energy = (sum / BINS as f32 * 3.2).min(1.0) * (1.0 - idle) + 0.25 * idle;
        self.energy += (energy - self.energy) * (1.0 - (-dt / 1.6).exp());

        // ---- smoothing, peaks, texture rows ---------------------------------
        // A calmer picture gets a spectrum that takes longer to move.
        let ease = 0.4 + 0.6 * self.reactivity.clamp(0.0, 1.0);
        let up = 1.0 - (-dt * 45.0 * ease).exp();
        let down = 1.0 - (-dt * 8.0 * ease).exp();
        let up_fast = 1.0 - (-dt * 90.0 * ease).exp();
        let down_fast = 1.0 - (-dt * 22.0 * ease).exp();
        for i in 0..BINS {
            let x = i as f32 / BINS as f32;
            let mut v = self.shaped[i];
            // Ambient motion shown while there is nothing to listen to. (Some
            // seconds into the music, what is left of it no longer changes
            // what sounds, not even in the last bit.)
            if idle >= v * LOST {
                let ambient = (0.2
                    + 0.17 * (x * 9.0 + t * 0.9).sin() * (x * 23.0 - t * 0.6).sin()
                    + 0.1 * (x * 3.0 - t * 0.4).sin())
                    * (1.0 - 0.45 * x);
                v = v * (1.0 - idle) + ambient.max(0.0) * idle;
            }

            let s = &mut self.smooth[i];
            *s += (v - *s) * if v > *s { up } else { down };
            let f = &mut self.fast[i];
            *f += (v - *f) * if v > *f { up_fast } else { down_fast };

            let s = self.smooth[i];
            if s >= self.peaks[i] {
                self.peaks[i] = s;
                self.peak_hold[i] = 0.3;
                self.peak_vel[i] = 0.0;
            } else if self.peak_hold[i] > 0.0 {
                self.peak_hold[i] -= dt;
            } else {
                self.peak_vel[i] += dt * 1.8;
                self.peaks[i] = (self.peaks[i] - self.peak_vel[i] * dt).max(s);
            }

            self.tex[i] = byte(s);
            self.tex[BINS * 2 + i] = byte(self.peaks[i]);
            self.tex[BINS * 3 + i] = byte(self.fast[i]);
        }

        // ---- waveform -------------------------------------------------------
        // Start on a rising zero crossing so the scope holds still, one
        // among the newest samples: all that is at hand reaches far back at
        // a headset's low rates.
        let span = BINS * 2;
        let held = self.samples.len();
        let mut start = held - held.min(n.max(2 * span + 2));
        for i in start + 1..held - (span + 1) {
            if self.samples[i - 1] < 0.0 && self.samples[i] >= 0.0 {
                start = i;
                break;
            }
        }
        let mut peak = 0.0f32;
        let mut sum_sq = 0.0f32;
        for s in &self.samples[start..start + span] {
            peak = peak.max(s.abs());
            sum_sq += s * s;
        }
        let rms = (sum_sq / span as f32).sqrt();
        self.wave_agc = peak.max(self.wave_agc * (-dt * 0.3).exp());
        let wave_gain = 0.85 / self.wave_agc.max(0.03);
        for i in 0..BINS {
            let s = (self.samples[start + i * 2] + self.samples[start + i * 2 + 1]) * 0.5;
            let mut v = s * wave_gain;
            if idle > UNSEEN {
                let x = i as f32 / BINS as f32 * TAU;
                let ambient = 0.22 * (x * 2.0 + t * 1.2).sin() + 0.1 * (x * 5.0 - t * 1.9).sin();
                v = v * (1.0 - idle) + ambient * idle;
            }
            self.tex[BINS + i] = byte(0.5 + 0.5 * v);
        }

        // ---- band energies --------------------------------------------------
        let band = |lo: f32, hi: f32, src: &[f32]| {
            let (a, b) = (bin_of(lo), bin_of(hi).max(bin_of(lo) + 1));
            let slice = &src[a..b.min(BINS)];
            let avg = slice.iter().sum::<f32>() / slice.len() as f32;
            let max = slice.iter().cloned().fold(0.0, f32::max);
            avg * 0.65 + max * 0.35
        };
        let targets = [
            band(30.0, 150.0, &self.fast),
            band(300.0, 2500.0, &self.fast),
            band(3500.0, 14000.0, &self.fast),
            (rms * wave_gain * 2.2).min(1.0) * (1.0 - idle) + 0.2 * idle,
        ];
        let up = 1.0 - (-dt * 35.0).exp();
        let down = 1.0 - (-dt * 7.0).exp();
        let settle = 1.0 - (-dt / 1.5).exp();
        let react = self.reactivity.clamp(0.0, 1.0);
        let outs = [&mut self.bass, &mut self.mid, &mut self.treb, &mut self.level];
        for (i, (out, target)) in outs.into_iter().zip(targets).enumerate() {
            let cur = &mut self.bands[i];
            *cur += (target - *cur) * if target > *cur { up } else { down };
            let calm = &mut self.bands_calm[i];
            *calm += (*cur - *calm) * settle;
            // What a preset sees swings around the recent average, by as
            // much as it is asked to react.
            *out = *calm + (*cur - *calm) * react;
        }
        self.phase_count += (dt * (0.3 + 1.1 * self.level + 1.4 * self.bass * self.bass)) as f64;
        self.phase = self.phase_count as f32;

        // ---- spectrogram history --------------------------------------------
        self.hist_acc += dt * HIST_RATE;
        let mut pushes = 0;
        while self.hist_acc >= 1.0 {
            self.hist_acc -= 1.0;
            if pushes < 4 {
                self.hist_row = (self.hist_row + 1) % HIST_H;
                let row = &mut self.hist[self.hist_row * HIST_W..(self.hist_row + 1) * HIST_W];
                let per = BINS / HIST_W;
                for (j, out) in row.iter_mut().enumerate() {
                    let sum: f32 = self.smooth[j * per..(j + 1) * per].iter().sum();
                    *out = byte(sum / per as f32);
                }
                pushes += 1;
            }
        }
        if pushes > 0 {
            self.hist_dirty = true;
        }
        // "Now" sits between the two newest rows so the scroll is continuous.
        self.hist_head = self.hist_row as f32 - 1.0 + self.hist_acc.min(1.0);
    }

    /// Show the picture what the newest hop left behind: the spectrum, but
    /// for its gain and contrast (see `show`), and the texture's rows of the
    /// pitch classes, and of where each part of the spectrum sits between
    /// the speakers (pan) and how focused it is there (focus).
    ///
    /// Pan is the angle between the energy on the left and on the right, so
    /// a sound panned with the usual sine/cosine law lands where it was put:
    /// -1 hard left, 0 in the middle, 1 hard right. Focus is how alike the
    /// two channels are there (their coherence, over the last tenth of a
    /// second): 1 for a sound panned to one place, however far, and low for
    /// reverb, a chorus, a wide pad, anything that comes from everywhere at
    /// once.
    fn show_heard(&mut self) {
        let last = self.mags.len() - 1;
        self.tallest = 0.0;
        for i in 0..BINS {
            let (b0, b1) = (self.edges[i], self.edges[i + 1]);
            let mag = if b1 - b0 < 1.0 {
                // Narrower than one FFT bin: interpolate.
                let c = (b0 + b1) * 0.5;
                let k = (c as usize).min(last);
                let f = c - k as f32;
                self.mags[k] * (1.0 - f) + self.mags[(k + 1).min(last)] * f
            } else {
                let (k0, k1) = (b0.ceil() as usize, (b1.floor() as usize).min(last));
                self.mags[k0..=k1.max(k0)].iter().cloned().fold(0.0, f32::max)
            };
            let db = 20.0 * (mag + 1e-9).log10();
            let mut v = ((db - DB_FLOOR) / (DB_CEIL - DB_FLOOR)).clamp(0.0, 1.0);
            // Music rolls off toward the top end; tilt it back so highs read.
            let x = i as f32 / BINS as f32;
            v += (x - 0.3) * 0.45 * smoothstep(0.02, 0.2, v);
            self.tilted[i] = v.max(0.0);
            self.tallest = self.tallest.max(v);
        }

        for (i, texel) in self.tex[BINS * 4..BINS * 5].iter_mut().enumerate() {
            *texel = byte(self.chroma[(i / CHROMA_TEXELS).min(11)]);
        }
        let (idle, t) = (self.idle, self.time as f32);
        for i in 0..BINS {
            let (l, r, cross) = (self.left[i], self.right[i], self.cross[i]);
            let (mut pan, mut focus) = (0.0, 1.0);
            if l + r > 1e-12 {
                pan = r.sqrt().atan2(l.sqrt()) / FRAC_PI_4 - 1.0;
                // A sound panned hard to one side has next to nothing on the
                // other to be alike or not: it is as focused as can be.
                if l.min(r) > 0.03 * l.max(r) {
                    focus = (cross.0.hypot(cross.1) / (l * r).sqrt()).min(1.0);
                }
            }
            // While idle, the picture drifts across the stage instead.
            if idle > UNSEEN {
                let x = i as f32 / BINS as f32;
                let drift = 0.45 * (x * 7.0 + t * 0.23).sin() * (t * 0.11 + x * 3.0).cos();
                pan = pan * (1.0 - idle) + drift * idle;
                focus = focus * (1.0 - idle) + (0.6 + 0.3 * (x * 11.0 - t * 0.3).sin()) * idle;
            }
            self.tex[BINS * 5 + i] = byte(0.5 + 0.5 * pan);
            self.tex[BINS * 6 + i] = byte(focus);
        }
    }

    /// How much of each part of the spectrum is on the left, on the right and
    /// common to both, for the picture (see [`Analysis::show_heard`]), the
    /// width and balance of the whole, and whether it is stereo at all.
    fn stereo_image(&mut self, dt: f32) {
        let keep = 1.0 - (-dt / 0.1).exp();
        let (mut all_left, mut all_right, mut all_mid, mut all_side) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for (i, &(k0, k1)) in self.spans.iter().enumerate() {
            let (mut el, mut er, mut cr, mut ci) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for k in k0..=k1 {
                let (mr, mi, sr, si) = (self.mid_re[k], self.mid_im[k], self.side_re[k], self.side_im[k]);
                // Left is mid and side together, right mid less side.
                let (lr, li, rr, ri) = (mr + sr, mi + si, mr - sr, mi - si);
                el += lr * lr + li * li;
                er += rr * rr + ri * ri;
                cr += lr * rr + li * ri;
                ci += li * rr - lr * ri;
                all_mid += mr * mr + mi * mi;
                all_side += sr * sr + si * si;
            }
            all_left += el;
            all_right += er;
            let left = &mut self.left[i];
            *left += (el - *left) * keep;
            let right = &mut self.right[i];
            *right += (er - *right) * keep;
            let cross = &mut self.cross[i];
            cross.0 += (cr - cross.0) * keep;
            cross.1 += (ci - cross.1) * keep;
        }
        let keep = 1.0 - (-dt / 0.3).exp();
        let total = all_left + all_right;
        // In silence, what is left of the sound is let go once it is far too
        // little to matter: fading by a share of itself it would never quite
        // be gone, and some processors take a hundred times as long over
        // numbers that small.
        if total > 0.0 {
            self.fading = true;
        } else if std::mem::take(&mut self.fading) {
            let cross = self.cross.iter_mut().flat_map(|c| [&mut c.0, &mut c.1]);
            for rest in self.left.iter_mut().chain(&mut self.right).chain(cross) {
                *rest = if rest.abs() < 1e-30 { 0.0 } else { *rest };
                self.fading |= *rest != 0.0;
            }
        }
        if total > 1e-9 {
            self.balance += ((all_right - all_left) / total - self.balance) * keep;
            self.width += (all_side / (all_mid + all_side) - self.width) * keep;
        }
        let stereo = if all_side > 1e-7 * all_mid && all_side > 1e-12 {
            1.0
        } else {
            0.0
        };
        let rate = if stereo > self.stereo { 8.0 } else { 0.5 };
        self.stereo += (stereo - self.stereo) * (1.0 - (-dt * rate).exp());
    }

    /// The FFT magnitudes of the newest window (linear: a full-scale sine
    /// reads 1), `bin_hz` apart. For presets' drivers.
    pub fn mags(&self) -> &[f32] {
        &self.mags
    }

    /// How far apart the FFT bins are, in Hz.
    pub fn bin_hz(&self) -> f32 {
        self.rate as f32 / self.fft.len() as f32
    }
}

/// The hearing gate: what the mind is shown of each look. Before the
/// first sound, and through a silence of `FORGET` or more, it is shown
/// nothing; as a silence reaches that, it begins again. The analyzer shows
/// the mind its looks through these same steps, and the mind's lessons
/// are to be written through this, so that it is taught on what it is
/// shown (`the_mind_is_shown_what_the_gate_lets_through`). (For now only
/// the measures and the lessons use it.)
#[cfg(test)]
pub struct Gate {
    hushed: f32,
}

#[cfg(test)]
impl Gate {
    pub fn new() -> Self {
        Self { hushed: FORGET }
    }

    /// Whether the mind begins again before `look`, and whether it is
    /// shown it.
    pub fn pass(&mut self, look: &looks::Look) -> (bool, bool) {
        let was = self.hushed;
        self.hushed = if look[..looks::BANDS].iter().sum::<f32>() > SOUND {
            0.0
        } else {
            (was + 1.0 / looks::A_SECOND as f32).min(FORGET)
        };
        (self.hushed >= FORGET && was < FORGET, self.hushed < FORGET)
    }
}

#[cfg(test)]
impl Default for Gate {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn feed(tap: &Tap, analysis: &mut Analysis, seconds: f32, f: impl Fn(f32) -> f32) {
        feed_at(tap, analysis, seconds, 60.0, f);
    }

    /// The same, as a display of `fps` frames a second hears it.
    fn feed_at(tap: &Tap, analysis: &mut Analysis, seconds: f32, fps: f32, f: impl Fn(f32) -> f32) {
        let mut played = 0usize;
        for frame in 0..(seconds * fps) as usize {
            // (Whole samples each frame, and none lost over the run.)
            let until = ((frame + 1) as f64 * 48_000.0 / fps as f64).round() as usize;
            let chunk: Vec<f32> = (played..until).map(|i| f(i as f32 / 48_000.0)).collect();
            played = until;
            tap.push_interleaved(&chunk, 1);
            analysis.update(Some(tap), 1.0 / fps);
        }
    }

    /// The frame rates the low end is tried at: a kick or a bass note is
    /// weighed in its first few hundredths of a second, which each of
    /// these cuts up differently.
    const RATES: [f32; 3] = [60.0, 144.0, 240.0];

    /// After days of running the clocks the picture goes by still count on
    /// a frame at a time, at the fastest display there is.
    #[test]
    fn the_clocks_run_on_after_days() {
        let mut a = Analysis::new();
        let days = 3.0 * 24.0 * 3600.0;
        (a.clock, a.phase_count) = (days, days);
        for _ in 0..480 {
            a.update(None, 1.0 / 480.0);
        }
        assert!((a.clock - days - 1.0).abs() < 1e-3, "{}", a.clock - days);
        let phase = a.phase_count - days;
        assert!((0.25..0.8).contains(&phase), "{phase}");
    }

    #[test]
    fn a_tone_lights_up_its_band() {
        let tap = Tap::new();
        let mut a = Analysis::new();
        feed(&tap, &mut a, 1.0, |t| 0.5 * (TAU * 80.0 * t).sin());
        assert!(a.bass > 0.5, "bass {}", a.bass);
        assert!(a.treb < 0.1, "treb {}", a.treb);
        assert!(a.idle < 0.05);
        let peak_bin = (0..BINS).max_by_key(|&i| a.tex[i]).unwrap();
        assert!((peak_bin as i32 - bin_of(80.0) as i32).abs() < 12, "peak at {peak_bin}");
    }

    #[test]
    fn the_window_is_about_as_long_at_every_rate() {
        let windows = [
            (8_000, 512),
            (16_000, 1024),
            (24_000, 2048),
            (32_000, 4096),
            (44_100, 4096),
            (48_000, 4096),
            (88_200, 8192),
            (96_000, 8192),
            (192_000, 16_384),
        ];
        for (rate, samples) in windows {
            assert_eq!(window(rate), samples, "at {rate} Hz");
        }
    }

    /// A headset's microphone hands over far fewer samples a second, and its
    /// kicks are told as soon as any other's.
    #[test]
    fn a_slow_device_is_heard_as_soon() {
        let thump = |t: f32| {
            let p = t % 0.5;
            0.8 * (TAU * 60.0 * p).sin() * (-p * 14.0).exp() * smoothstep(0.0, 0.008, p)
        };
        // The frames of the picture, 240 a second, at which a kick is new.
        let kicks_told = |rate: u32| {
            let (tap, mut a) = (Tap::new(), Analysis::new());
            tap.set_rate(rate);
            let (mut told, mut count, mut played) = (Vec::new(), 0.0, 0);
            for frame in 1..=4 * 240 {
                let until = (frame as f64 * rate as f64 / 240.0).round() as usize;
                let chunk: Vec<f32> = (played..until).map(|i| thump(i as f32 / rate as f32)).collect();
                played = until;
                tap.push_interleaved(&chunk, 1);
                a.update(Some(&tap), 1.0 / 240.0);
                if a.beat.count > count {
                    count = a.beat.count;
                    told.push(frame as f32 / 240.0);
                }
            }
            told
        };
        let fast = kicks_told(48_000);
        assert!(fast.len() >= 6, "{fast:?}");
        for rate in [8_000, 16_000, 24_000] {
            let slow = kicks_told(rate);
            assert_eq!(slow.len(), fast.len(), "at {rate} Hz: {slow:?}, at 48,000: {fast:?}");
            for (slow, fast) in slow.iter().zip(&fast) {
                assert!((slow - fast).abs() < 0.02, "at {rate} Hz {slow}, at 48,000 {fast}");
            }
        }
    }

    #[test]
    fn kicks_register_as_beats() {
        let tap = Tap::new();
        let mut a = Analysis::new();
        // 120 BPM kick: a decaying 60 Hz thump every half second, with a
        // few milliseconds of attack so that it has no click.
        feed(&tap, &mut a, 4.0, |t| {
            let p = t % 0.5;
            0.8 * (TAU * 60.0 * p).sin() * (-p * 14.0).exp() * smoothstep(0.0, 0.008, p)
        });
        assert!((6.0..=9.0).contains(&a.beat.count), "beats {}", a.beat.count);
        // The kick is a low onset too, and nothing else is.
        let [low, mid, high] = &a.onsets;
        assert!((6.0..=9.0).contains(&low.count), "low onsets {}", low.count);
        assert_eq!((mid.count, high.count), (0.0, 0.0));
        // Ages run newest first, half a second apart.
        let ages = a.beat.ages;
        assert!(ages[0] < 0.5 && ages[0] < ages[1] && ages[1] < ages[2], "ages {ages:?}");
        assert!((ages[1] - ages[0] - 0.5).abs() < 0.05, "ages {ages:?}");
    }

    /// Where a speaker or a microphone has left nothing of the low end, the
    /// net tells the kicks, if its word is taken for them, and what pulses
    /// with the low end goes by them.
    #[test]
    fn kicks_without_a_low_end_are_told_by_the_net() {
        use super::super::drums::{INPUTS, Layer, Net, SHORT};
        // A net that takes whatever rises between 300 and 400 Hz for a kick.
        let net = || {
            let mut weights = vec![0.0; 3 * INPUTS];
            (weights[5], weights[4 * SHORT + 5]) = (4.0, -4.0);
            let bias = vec![-4.0, -20.0, -20.0];
            Net(vec![Layer {
                ins: INPUTS,
                outs: 3,
                weights,
                bias,
            }])
        };
        // A thump every half second, every other one softer.
        let heard = |word: Word, hz: f32| {
            let (tap, mut a) = (Tap::new(), Analysis::new());
            a.drums = Drums::with(net(), 48_000);
            a.drums.word = word;
            feed(&tap, &mut a, 4.0, |t| {
                let (p, loud) = (t % 0.5, if t % 1.0 < 0.5 { 0.8 } else { 0.5 });
                loud * (TAU * hz * p).sin() * (-p * 14.0).exp() * smoothstep(0.0, 0.008, p)
            });
            let kick = &a.onsets[0];
            (kick.count, a.beat.count, kick.ages, kick.hits)
        };
        let (kicks, _, _, hard) = heard(Word::ByLook, 60.0);
        assert!((7.0..=8.0).contains(&kicks), "{kicks} kicks in the low end");
        // (Once the detector is trusted with them, they are as hard as ever.)
        assert_eq!(heard(Word::Gathered, 60.0).3[..2], hard[..2]);
        let (kicks, beats, _, _) = heard(Word::ByLook, 350.0);
        assert_eq!((kicks, beats), (0.0, 0.0));
        let (kicks, beats, ages, _) = heard(Word::Gathered, 350.0);
        assert!((7.0..=8.0).contains(&kicks), "{kicks} kicks above it");
        assert_eq!(beats, kicks);
        assert!((ages[1] - ages[0] - 0.5).abs() < 0.02, "{ages:?}");
    }

    /// White noise from a small linear congruential generator, -1..1.
    fn noise(i: u32) -> f32 {
        let x = i.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        let x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277_803_737);
        ((x >> 22) ^ x) as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    #[test]
    fn hats_are_high_onsets_only() {
        let tap = Tap::new();
        let mut a = Analysis::new();
        // A closed hi-hat every quarter second: a short burst of noise with
        // everything but the top differenced away (24 dB per octave).
        feed(&tap, &mut a, 4.0, |t| {
            let i = (t * 48_000.0).round() as u32;
            let n = |back: u32| noise(i.wrapping_sub(back));
            let p = t % 0.25;
            0.06 * (n(0) - 4.0 * n(1) + 6.0 * n(2) - 4.0 * n(3) + n(4)) * (-p * 60.0).exp()
        });
        let [low, mid, high] = &a.onsets;
        assert!((12.0..=17.0).contains(&high.count), "high onsets {}", high.count);
        assert_eq!(low.count, 0.0);
        assert_eq!(a.beat.count, 0.0);
        // The very first burst arrives before the level of the mix is known.
        assert!(mid.count <= 1.0, "mid onsets {}", mid.count);
        assert!(a.centroid > 0.7, "centroid {}", a.centroid);
    }

    /// A snare: a burst of noise through the mids and the top (less of it
    /// toward the very top, as the wires of a real one give), over a short
    /// thump of body.
    fn snare_drum(t: f32, every: f32) -> f32 {
        let i = (t * 48_000.0).round() as u32;
        let p = t % every;
        let wires: f32 = (0..4).map(|back| noise(i.wrapping_sub(back))).sum();
        0.35 * 0.5 * wires * (-p * 28.0).exp() + 0.25 * (TAU * 190.0 * p).sin() * (-p * 40.0).exp()
    }

    /// What is heard of one drum by itself: each of forty made-up kits'
    /// kicks, snares and hats struck eight times alone, with every hit
    /// counting. A drum heard as another shows here: a snare whose top is
    /// taken for a hat as well, or whose body for a kick.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn one_drum_alone() {
        for (drum, name) in ["kicks", "snares", "hats"].into_iter().enumerate() {
            let mut all = [0.0f32; 4];
            for seed in 1..=40 {
                let audio = crate::audio::kit::alone(seed, drum, 0.5, 8);
                let tap = Tap::new();
                let mut a = Analysis::new();
                a.reactivity = 1.0;
                feed(&tap, &mut a, 4.2, |t| {
                    audio.get((t * 48_000.0).round() as usize).copied().unwrap_or(0.0)
                });
                let counts = [a.onsets[0].count, a.onsets[1].count, a.onsets[2].count, a.note.count];
                for (sum, c) in all.iter_mut().zip(counts) {
                    *sum += c;
                }
            }
            println!(
                "320 {name} alone: heard as {} kicks, {} snares, {} hats, {} notes",
                all[0], all[1], all[2], all[3]
            );
        }
    }

    #[test]
    fn a_snare_is_a_snare_and_nothing_else() {
        let tap = Tap::new();
        let mut a = Analysis::new();
        feed(&tap, &mut a, 4.0, |t| snare_drum(t, 0.5));
        let [kick, snare, hat] = &a.onsets;
        assert!((7.0..=8.0).contains(&snare.count), "snares {}", snare.count);
        // Its body is not a kick, and it is no note. (Its sizzle may be
        // told as a hi-hat too, and no more than one to a snare: the net
        // was taught on kits as they are played, where a hat is mostly
        // struck with the snare and cannot be heard apart from it. On
        // recordings of kits, the hats it tells are hats: `real_drums`.)
        assert!(hat.count <= snare.count, "hats {} to {} snares", hat.count, snare.count);
        // (The very first one arrives before the level of the mix is known.)
        assert!(kick.count <= 1.0, "kicks {}", kick.count);
        assert!(a.note.count <= 1.0, "notes {}", a.note.count);
        // Hits of equal weight are reported at equal strength.
        assert!(snare.hits.iter().all(|&h| h > 0.8), "hits {:?}", snare.hits);
    }

    #[test]
    fn a_plucked_note_is_a_note_not_a_drum() {
        let tap = Tap::new();
        let mut a = Analysis::new();
        // A plucked string twice a second, climbing an octave over the run.
        let pluck = |t: f32| {
            let p = t % 0.5;
            let hz = 330.0 * 2f32.powf((t / 0.5).floor() / 8.0);
            (1..=4)
                .map(|n| 0.3 / n as f32 * (TAU * hz * n as f32 * p).sin())
                .sum::<f32>()
                * (-p * 7.0).exp()
                * smoothstep(0.0, 0.004, p)
        };
        feed(&tap, &mut a, 4.0, pluck);
        assert!((6.0..=8.0).contains(&a.note.count), "notes {}", a.note.count);
        let [kick, snare, hat] = &a.onsets;
        assert_eq!((kick.count, snare.count, hat.count), (0.0, 0.0, 0.0));
        assert!(a.bassline < 0.2, "bass line {}", a.bassline);
        // The melody swells with each note and falls away as it dies.
        let mut loudest = 0.0f32;
        for i in 0..30 {
            feed(&tap, &mut a, 1.0 / 60.0, |t| pluck(t + i as f32 / 60.0));
            loudest = loudest.max(a.melody);
        }
        assert!(loudest > 0.3, "melody at most {loudest}");
        assert!(a.melody < loudest * 0.8, "melody {} after {loudest}", a.melody);
        // It ended an octave above where it began.
        assert!(a.pitch > 0.4, "pitch {}", a.pitch);
    }

    /// The frequency of a MIDI note, in Hz.
    fn midi(note: f32) -> f32 {
        440.0 * 2f32.powf((note - 69.0) / 12.0)
    }

    /// `seconds` of a sound worked out sample by sample, since a wavering
    /// pitch has to be summed up as it goes: `voice(t)` gives its frequency
    /// at each moment `t` and its level, and the sound is the first six
    /// partials of a saw.
    fn rendered(seconds: f32, voice: impl Fn(f32) -> (f32, f32)) -> Vec<f32> {
        let mut phase = 0.0f64;
        (0..(seconds * 48_000.0) as usize)
            .map(|i| {
                let (hz, level) = voice(i as f32 / 48_000.0);
                phase += hz as f64 / 48_000.0;
                let p = (phase.fract() as f32) * TAU;
                level * (1..=6).map(|n| (p * n as f32).sin() / n as f32).sum::<f32>()
            })
            .collect()
    }

    /// Feeds a rendered sound to a fresh analyzer at 30 frames a second and
    /// at each of `RATES` (a note is weighed in its first few frames, which
    /// each cuts up differently), and gives how many notes it heard at each.
    fn notes_heard(sound: &[f32]) -> Vec<(f32, f32)> {
        std::iter::once(30.0)
            .chain(RATES)
            .map(|fps| {
                let tap = Tap::new();
                let mut a = Analysis::new();
                // (As the app is set at first.)
                a.reactivity = 0.5;
                let seconds = sound.len() as f32 / 48_000.0;
                feed_at(&tap, &mut a, seconds, fps, |t| {
                    sound.get((t * 48_000.0).round() as usize).copied().unwrap_or(0.0)
                });
                (fps, a.note.count)
            })
            .collect()
    }

    #[test]
    fn a_legato_lead_is_heard_note_by_note() {
        // A new note every 0.4 s, sliding from the last in 10 ms with no
        // gap between, and wavering a third of a semitone either way six
        // times a second as it is held.
        const NOTES: [f32; 8] = [69.0, 72.0, 76.0, 74.0, 71.0, 67.0, 69.0, 64.0];
        let lead = rendered(6.0, |t| {
            let (step, p) = ((t / 0.4) as usize, t % 0.4);
            let (from, to) = (NOTES[(step + 7) % 8], NOTES[step % 8]);
            let slide = if step == 0 { 1.0 } else { smoothstep(0.0, 0.01, p) };
            let waver = 0.33 * smoothstep(0.1, 0.25, p) * (TAU * 6.0 * t).sin();
            (
                midi(from + (to - from) * slide + waver),
                0.15 * smoothstep(0.0, 0.02, t),
            )
        });
        for (fps, notes) in notes_heard(&lead) {
            assert!((14.0..=16.0).contains(&notes), "notes {notes} at {fps} fps");
        }
    }

    #[test]
    fn a_held_note_wavering_is_one_note() {
        // Half a semitone either way six times a second, and swelling and
        // fading by a third five times a second.
        let held = rendered(4.0, |t| {
            let waver = 0.5 * (TAU * 6.0 * t).sin();
            let level = 0.15 * (1.0 + 0.3 * (TAU * 5.0 * t).sin()) * smoothstep(0.0, 0.02, t);
            (midi(69.0 + waver), level)
        });
        // (A note may come near once or twice as it wavers, at a frame rate
        // that catches it at its height: once at most.)
        for (fps, notes) in notes_heard(&held) {
            assert!((1.0..=2.0).contains(&notes), "held: notes {notes} at {fps} fps");
        }
        // A sung note: a whole semitone either way, five times a second.
        let sung = rendered(4.0, |t| {
            let waver = 1.0 * (TAU * 5.0 * t).sin() * smoothstep(0.2, 0.6, t);
            (midi(64.0 + waver), 0.15 * smoothstep(0.0, 0.05, t))
        });
        for (fps, notes) in notes_heard(&sung) {
            assert!((1.0..=2.0).contains(&notes), "sung: notes {notes} at {fps} fps");
        }
    }

    #[test]
    fn a_chord_struck_is_one_note() {
        // Three notes struck together every 0.75 s, dying away as a piano's
        // do; each chord shares a note with the next.
        const CHORDS: [[f32; 3]; 4] = [
            [60.0, 64.0, 67.0],
            [60.0, 65.0, 69.0],
            [62.0, 67.0, 71.0],
            [60.0, 64.0, 69.0],
        ];
        let voices: Vec<Vec<f32>> = (0..3)
            .map(|v| {
                rendered(6.0, |t| {
                    let (step, p) = ((t / 0.75) as usize, t % 0.75);
                    (
                        midi(CHORDS[step % 4][v]),
                        0.08 * (-p * 2.5).exp() * smoothstep(0.0, 0.003, p),
                    )
                })
            })
            .collect();
        let chords: Vec<f32> = (0..voices[0].len())
            .map(|i| voices.iter().map(|v| v[i]).sum())
            .collect();
        for (fps, notes) in notes_heard(&chords) {
            assert!((7.0..=9.0).contains(&notes), "notes {notes} at {fps} fps");
        }
    }

    #[test]
    fn a_swell_is_no_note() {
        // A note held from the start; then a chord over it that swells in
        // over a second and a half; then the chord ducking and swelling
        // back twice a second, as a sidechain pumps it.
        let held = rendered(6.0, |t| (midi(57.0), 0.12 * smoothstep(0.0, 0.02, t)));
        let pad: Vec<Vec<f32>> = [64.0, 67.0, 71.0]
            .iter()
            .map(|&n| {
                rendered(6.0, |t| {
                    let pump = if t < 3.0 {
                        1.0
                    } else {
                        1.0 - 0.72 * (-(t % 0.5) * 9.0).exp()
                    };
                    (midi(n), 0.06 * smoothstep(1.0, 2.5, t) * pump)
                })
            })
            .collect();
        let sound: Vec<f32> = (0..held.len())
            .map(|i| held[i] + pad.iter().map(|v| v[i]).sum::<f32>())
            .collect();
        // (The held note is one; the chord swelling in may come near once.)
        for (fps, notes) in notes_heard(&sound) {
            assert!((1.0..=2.0).contains(&notes), "notes {notes} at {fps} fps");
        }
    }

    #[test]
    fn the_bass_line_is_what_the_kicks_leave() {
        let kick = |t: f32| {
            let p = t % 0.5;
            0.8 * (TAU * 60.0 * p).sin() * (-p * 14.0).exp() * smoothstep(0.0, 0.008, p)
        };
        let tap = Tap::new();
        let mut a = Analysis::new();
        feed(&tap, &mut a, 3.0, kick);
        let alone = a.bassline;
        // The same kicks over a held bass note.
        feed(&tap, &mut a, 3.0, |t| kick(t) + 0.3 * (TAU * 82.4 * t).sin());
        assert!(alone < 0.25, "bass line under kicks alone {alone}");
        assert!(a.bassline > 0.6, "bass line with a bass note {}", a.bassline);
        assert!(
            (5.0..=7.0).contains(&(a.onsets[0].count - 6.0)),
            "kicks {}",
            a.onsets[0].count
        );
    }

    #[test]
    fn low_reactivity_calms_the_signals() {
        // A kick on every beat with a hat on every sixteenth.
        let groove = |t: f32| {
            let i = (t * 48_000.0).round() as u32;
            let n = |back: u32| noise(i.wrapping_sub(back));
            let (k, h) = (t % 0.5, t % 0.125);
            0.7 * (TAU * 60.0 * k).sin() * (-k * 14.0).exp() * smoothstep(0.0, 0.008, k)
                + 0.03 * (n(0) - 4.0 * n(1) + 6.0 * n(2) - 4.0 * n(3) + n(4)) * (-h * 70.0).exp()
        };
        let run = |reactivity: f32| {
            let tap = Tap::new();
            let mut a = Analysis::new();
            a.reactivity = reactivity;
            feed(&tap, &mut a, 4.0, groove);
            // The swing of the bass over two more beats.
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for _ in 0..60 {
                feed(&tap, &mut a, 1.0 / 60.0, |t| groove(t + 4.0));
                lo = lo.min(a.bass);
                hi = hi.max(a.bass);
            }
            (hi - lo, a.beat.count, a.onsets[2].count)
        };
        let (swing, beats, hats) = run(1.0);
        let (calm_swing, calm_beats, calm_hats) = run(0.3);
        assert!(calm_swing < swing * 0.5, "bass swing {calm_swing} vs {swing}");
        // Every kick still counts, but only every other hat.
        assert_eq!(beats, calm_beats);
        assert!(hats >= 18.0, "hats {hats}");
        assert!(calm_hats < hats * 0.7, "hats {calm_hats} vs {hats}");
        assert!(calm_hats >= beats, "hats {calm_hats}, beats {beats}");
    }

    #[test]
    fn noise_has_no_pitch() {
        let tap = Tap::new();
        let mut a = Analysis::new();
        feed(&tap, &mut a, 3.0, |t| 0.3 * noise((t * 48_000.0).round() as u32));
        assert!(a.chroma.iter().all(|&c| c < 0.3), "chroma {:?}", a.chroma);
        assert!(a.tonal < 0.25, "tonal {}", a.tonal);
        // Nor does steady noise have onsets, once it has started.
        let before: Vec<f32> = a.onsets.iter().map(|o| o.count).collect();
        feed(&tap, &mut a, 3.0, |t| {
            0.3 * noise((t * 48_000.0).round() as u32 + 144_000)
        });
        let after: Vec<f32> = a.onsets.iter().map(|o| o.count).collect();
        assert_eq!(before, after);
    }

    #[test]
    fn a_note_lights_its_pitch_class() {
        let tone = |f: f32| move |t: f32| 0.4 * (TAU * f * t).sin();
        let tap = Tap::new();
        let mut a = Analysis::new();
        // A4, then the A two octaves above it: the same class.
        for freq in [440.0, 1760.0] {
            feed(&tap, &mut a, 2.0, tone(freq));
            assert!(a.chroma[9] > 0.9, "A at {freq} Hz: {:?}", a.chroma);
            for (i, &c) in a.chroma.iter().enumerate() {
                assert!(i == 9 || c < 0.05, "class {i} at {freq} Hz: {:?}", a.chroma);
            }
            assert!(a.tonal > 0.9, "tonal {}", a.tonal);
        }
        // The chroma row of the texture carries it, in blocks.
        let row = &a.tex[BINS * 4..];
        assert!(row[9 * CHROMA_TEXELS] > 230 && row[10 * CHROMA_TEXELS - 1] > 230);
        assert!(row[9 * CHROMA_TEXELS - 1] < 13 && row[10 * CHROMA_TEXELS] < 13);

        // The centroid follows the pitch.
        let high = a.centroid;
        feed(&tap, &mut a, 1.0, tone(110.0));
        assert!(a.centroid < high - 0.2, "centroid {} after {high}", a.centroid);
    }

    #[test]
    fn harmony_moves_by_fifths() {
        let chord = |notes: [f32; 3]| move |t: f32| notes.iter().map(|f| 0.25 * (TAU * f * t).sin()).sum::<f32>();
        let tap = Tap::new();
        let mut a = Analysis::new();
        // C major, then G major (a fifth up), then F# major (as far as it gets).
        feed(&tap, &mut a, 2.0, chord([261.63, 329.63, 392.0]));
        let c = a.harmony;
        assert!(
            a.chroma[0] > 0.6 && a.chroma[4] > 0.6 && a.chroma[7] > 0.6,
            "{:?}",
            a.chroma
        );
        assert!((0.4..0.8).contains(&a.tonal), "tonal {}", a.tonal);
        feed(&tap, &mut a, 2.0, chord([392.0, 493.88, 587.33]));
        let g = a.harmony;
        feed(&tap, &mut a, 2.0, chord([369.99, 466.16, 554.37]));
        let f_sharp = a.harmony;
        let around = |x: f32, y: f32| ((x - y).rem_euclid(1.0)).min((y - x).rem_euclid(1.0));
        assert!((around(c, g) - 1.0 / 12.0).abs() < 0.02, "C {c} G {g}");
        assert!((around(c, f_sharp) - 0.5).abs() < 0.02, "C {c} F# {f_sharp}");
    }

    /// A bass string `p` seconds after it was plucked at `hz`: every
    /// overtone up to 3 kHz, the nth 1/n as strong as the first and dying
    /// away sooner the higher it is.
    fn bass_string(p: f32, hz: f32) -> f32 {
        let overtones = (1..=(3000.0 / hz) as usize).map(|n| {
            let n = n as f32;
            (TAU * hz * n * p).sin() / n * (-p * (2.0 + 0.3 * n)).exp()
        });
        overtones.sum::<f32>() * smoothstep(0.0, 0.003, p)
    }

    /// A bass line in eighth notes at 120 beats a minute, from the low E of
    /// a bass guitar to the E above; each note is damped as the next one
    /// is plucked.
    fn bass_line(t: f32) -> f32 {
        const RIFF: [f32; 8] = [41.2, 41.2, 55.0, 41.2, 61.7, 55.0, 49.0, 82.4];
        let (step, p) = ((t / 0.25) as usize, t % 0.25);
        let last = if step > 0 {
            bass_string(p + 0.25, RIFF[(step - 1) % 8]) * (1.0 - smoothstep(0.0, 0.02, p))
        } else {
            0.0
        };
        0.35 * (bass_string(p, RIFF[step % 8]) + last)
    }

    /// A slow tune over it: a note every half second, each with a few
    /// overtones, swelling in and fading.
    fn slow_tune(t: f32) -> f32 {
        const NOTES: [f32; 4] = [329.6, 392.0, 493.9, 440.0];
        let (step, p) = ((t / 0.5) as usize, t % 0.5);
        let hz = NOTES[step % 4];
        (1..=3)
            .map(|n| (TAU * hz * n as f32 * p).sin() / (n * n) as f32)
            .sum::<f32>()
            * 0.12
            * smoothstep(0.0, 0.03, p)
            * (1.0 - smoothstep(0.35, 0.5, p))
    }

    /// Plays `sound` for six seconds, and returns the analyzer with the
    /// level of the tune over the last four: at most, and on average.
    fn tune_of(sound: impl Fn(f32) -> f32) -> (Analysis, f32, f32) {
        let tap = Tap::new();
        let mut a = Analysis::new();
        feed(&tap, &mut a, 2.0, &sound);
        let (mut most, mut sum) = (0.0f32, 0.0f32);
        for i in 0..240 {
            feed(&tap, &mut a, 1.0 / 60.0, |t| sound(t + 2.0 + i as f32 / 60.0));
            most = most.max(a.melody);
            sum += a.melody;
        }
        (a, most, sum / 240.0)
    }

    #[test]
    fn a_bass_line_is_not_a_tune() {
        // Its overtones fill the range a tune would sound in, and are none.
        let (a, most, _) = tune_of(bass_line);
        assert!(most < 0.15, "tune at most {most}");
        assert!(a.bassline > 0.6, "bass line {}", a.bassline);
    }

    #[test]
    fn a_tune_over_a_bass_line_is_still_heard() {
        let (alone, _, tune) = tune_of(slow_tune);
        let (a, most, under) = tune_of(|t| bass_line(t) + slow_tune(t));
        assert!(most > 0.6, "tune at most {most}");
        // It reads much as it does alone, and sits as high.
        assert!(under > 0.7 * tune, "tune {under} over the bass line, {tune} alone");
        assert!(
            (a.pitch - alone.pitch).abs() < 0.15,
            "pitch {} and {}",
            a.pitch,
            alone.pitch
        );
        assert!(a.bassline > 0.6, "bass line {}", a.bassline);
        assert!(
            alone.bassline < 0.2,
            "bass line under the tune alone {}",
            alone.bassline
        );
    }

    #[test]
    fn a_plucked_bass_is_not_a_kick() {
        for fps in RATES {
            let tap = Tap::new();
            let mut a = Analysis::new();
            feed_at(&tap, &mut a, 6.0, fps, bass_line);
            let [kick, snare, hat] = &a.onsets;
            assert_eq!((a.beat.count, kick.count), (0.0, 0.0), "at {fps} fps");
            assert_eq!((snare.count, hat.count), (0.0, 0.0), "at {fps} fps");
            // Nor a note of the tune. (Away from 60 frames a second a few
            // of the 24 plucks still pass for one.)
            let notes = if fps == 60.0 { 0.0 } else { 6.0 };
            assert!(a.note.count <= notes, "notes {} at {fps} fps", a.note.count);
        }
    }

    /// A kick on every beat of that bass line: a decaying 60 Hz thump.
    fn kick_line(t: f32) -> f32 {
        let p = t % 0.5;
        0.8 * (TAU * 60.0 * p).sin() * (-p * 14.0).exp() * smoothstep(0.0, 0.008, p)
    }

    #[test]
    fn kicks_come_and_go_over_a_bass_line() {
        for fps in RATES {
            let tap = Tap::new();
            let mut a = Analysis::new();
            // The bass line alone, then with a kick on every beat, then alone.
            feed_at(&tap, &mut a, 3.0, fps, bass_line);
            let before = a.onsets[0].count;
            feed_at(&tap, &mut a, 3.0, fps, |t| bass_line(t + 3.0) + kick_line(t));
            let with = a.onsets[0].count - before;
            feed_at(&tap, &mut a, 3.0, fps, |t| bass_line(t + 6.0));
            let after = a.onsets[0].count - before - with;
            assert_eq!(before, 0.0, "at {fps} fps");
            assert!((5.0..=7.0).contains(&with), "kicks {with} at {fps} fps");
            // (The first note after the kicks stop may be taken for one more.)
            assert!(after <= 1.0, "kicks after the kicks {after} at {fps} fps");
        }
    }

    #[test]
    fn a_kick_with_a_bass_note_is_still_a_kick() {
        // Each kick lands together with a note of the bass line, from the
        // very first, and is never heard without one.
        for fps in RATES {
            let tap = Tap::new();
            let mut a = Analysis::new();
            feed_at(&tap, &mut a, 6.0, fps, |t| kick_line(t) + bass_line(t));
            let (kicks, beats) = (a.onsets[0].count, a.beat.count);
            assert!((11.0..=13.0).contains(&kicks), "kicks {kicks} at {fps} fps");
            assert!((11.0..=13.0).contains(&beats), "beats {beats} at {fps} fps");
        }
    }

    /// A hit is as old as the time that has passed since it, whichever
    /// voice's it is: in the frames between two hits of a voice, its newest
    /// ages a second for each second of the picture's. (The kick's clock
    /// was once moved on twice at every look, and its hits aged at twice
    /// the pace.)
    #[test]
    fn hits_age_at_the_pace_of_time() {
        for fps in RATES {
            let mut was = [(0.0f32, 0.0f32); 4];
            let mut aged = [(0.0f64, 0usize); 4];
            demo(None, 40.0, fps, |_, a| {
                let voices = [&a.onsets[0], &a.onsets[1], &a.onsets[2], &a.note];
                for (v, o) in voices.into_iter().enumerate() {
                    let (count, age) = was[v];
                    if o.count == count && count > 0.0 && o.ages[0] < 1.0 {
                        aged[v].0 += (o.ages[0] - age) as f64;
                        aged[v].1 += 1;
                    }
                    was[v] = (o.count, o.ages[0]);
                }
            });
            for (v, (sum, frames)) in aged.into_iter().enumerate() {
                assert!(frames > 200, "voice {v}: only {frames} frames at {fps} fps");
                let pace = sum * fps as f64 / frames as f64;
                assert!(
                    (0.95..=1.05).contains(&pace),
                    "voice {v} ages at {pace:.3} times the pace of time, at {fps} fps"
                );
            }
        }
    }

    /// As a song begins its count is put right again and again, but no
    /// picture is shown it going back, at any frame rate: what is drawn by
    /// it would cross a beat twice, or take it for a count begun again, as
    /// Groove does, and lose what it has gathered.
    #[test]
    fn the_count_never_goes_back() {
        for fps in RATES {
            let mut was = 0.0;
            demo(None, 12.0, fps, |frame, a| {
                let beats = a.grid.beats();
                assert!(beats >= was, "from {was} to {beats} at frame {frame}, at {fps} fps");
                was = beats;
            });
            assert!(was > 12.0, "only {was} beats in twelve seconds, at {fps} fps");
        }
    }

    /// With nothing playing, the count shown runs on evenly at the pace of
    /// the picture and never back: where nothing has sounded yet, at the
    /// grid's own tempo, and after music the grid had no hold of yet, at
    /// the tempo the net named. (The net names a beat in a silence too, at
    /// a place that hardly moves: a count that followed it crept and leapt,
    /// and a picture drawn by the count stuttered.) Whether the silence
    /// comes as sound with nothing in it, as a sound server hands it over,
    /// or as no sound at all. And until the first silence of all has
    /// lasted a second the count stands still: it may be a song's first
    /// moments, with none of its beats in them.
    #[test]
    fn the_count_runs_evenly_through_a_silence() {
        const FPS: usize = 240;
        const PIECE: usize = 480;
        for (music, comes) in [(0, true), (0, false), (3, true), (3, false)] {
            let audio = crate::audio::ahead::tests::demo_audio(None, music.max(1) as f64);
            let tap = Tap::new();
            let mut a = Analysis::new();
            a.songs_by_ear(true);
            a.heard_by(crate::audio::Source::System);
            let (mut owed, mut sent, mut was) = (0, 0, 0.0);
            let (mut went, mut even) = (0.0, 0.0);
            for frame in 0..FPS * (music + 8) {
                owed += 48_000 / FPS;
                while owed >= PIECE {
                    owed -= PIECE;
                    if sent < music * 48_000 {
                        tap.push_interleaved(&audio[2 * sent..2 * (sent + PIECE)], 2);
                    } else if comes {
                        tap.push_interleaved(&[0.0; 2 * PIECE], 2);
                    }
                    sent += PIECE;
                }
                a.update(Some(&tap), 1.0 / FPS as f32);
                let beats = a.grid.beats();
                if frame == FPS * music {
                    assert!(
                        a.grid.led(),
                        "after {music} s the grid has hold, and the count is its own"
                    );
                }
                if music == 0 && frame < FPS * 9 / 10 {
                    assert_eq!(
                        beats, 0.0,
                        "the count went on at frame {frame}, before anything sounded"
                    );
                }
                // (From two seconds into it: for the first of them the net
                // still has the music it heard, and is followed.)
                if frame >= FPS * (music + 2) {
                    let step = 1.0 / FPS as f64 / a.grid.period() as f64;
                    let off = (beats - was) / step - 1.0;
                    assert!(
                        off.abs() < 0.5,
                        "{music} s of music, then silence (sound comes: {comes}): at frame {frame} the count went on by {:.2} frames' worth",
                        off + 1.0
                    );
                    went += beats - was;
                    even += step;
                }
                was = beats;
            }
            // (The picture's clock runs a fiftieth slow where it is ahead
            // of the sound, as it is after sound that stopped coming.)
            assert!(
                (went / even - 1.0).abs() < 0.03,
                "{music} s of music, then silence (sound comes: {comes}): the count ran at {:.3} of its tempo",
                went / even
            );
            if music == 0 {
                assert_eq!(a.grid.tempo.round(), 120.0, "before anything has sounded");
            }
        }
    }

    /// Talk is no music, and once the net has been unsure of a beat in it
    /// for a few seconds, the count shown runs on evenly through it: here
    /// as system audio hands it over, to a picture drawn 240 times a
    /// second. (The net names a beat in talk too, now here and now there.
    /// A picture drawn by a count that followed it all the while would
    /// stutter.) Not at every frame: a word the net is sure of is taken
    /// still.
    #[test]
    fn the_count_runs_evenly_through_talk() {
        const FPS: usize = 240;
        const PIECE: usize = 480;
        const LONG: usize = 30;
        const FROM: usize = 12;
        for seed in [2, 3] {
            let voice = crate::audio::capture::Voice::of(seed);
            let said = crate::audio::capture::talk(LONG as f32, &voice, 48_000, seed).audio;
            let tap = Tap::new();
            let mut a = Analysis::new();
            a.songs_by_ear(true);
            a.heard_by(crate::audio::Source::System);
            let (mut owed, mut sent, mut was) = (0, 0, 0.0);
            let (mut frames, mut off) = (0, 0);
            for frame in 0..FPS * LONG {
                owed += 48_000 / FPS;
                while owed >= PIECE {
                    owed -= PIECE;
                    let piece: Vec<f32> = said[sent..sent + PIECE].iter().flat_map(|&m| [m, m]).collect();
                    tap.push_interleaved(&piece, 2);
                    sent += PIECE;
                }
                a.update(Some(&tap), 1.0 / FPS as f32);
                let beats = a.grid.beats();
                if frame >= FPS * FROM {
                    let step = 1.0 / FPS as f64 / a.grid.period() as f64;
                    frames += 1;
                    off += (((beats - was) / step - 1.0).abs() > 0.5) as usize;
                }
                was = beats;
            }
            let off = 100.0 * off as f64 / frames as f64;
            assert!(
                off < 3.0,
                "voice {seed}: from {FROM} s on the count went on by half as much again as its pace, or half as little, in {off:.1}% of the frames"
            );
        }
    }

    /// The demo track heard by a picture that stands still now and then:
    /// 60 frames a second, but for those of `stops` (each the sixtieth it
    /// begins at and how many it lasts). `each` sees the analyzer after
    /// every frame, with how many sixtieths have gone by and whether
    /// something still waits to be heard.
    fn demo_with_stops(
        mut a: Analysis,
        seconds: usize,
        stops: &[(usize, usize)],
        mut each: impl FnMut(usize, &Analysis, bool),
    ) -> Analysis {
        let audio = crate::audio::ahead::tests::demo_audio(None, seconds as f64);
        let tap = Tap::new();
        let mut gone = 0;
        while gone < seconds * 60 {
            let long = stops.iter().find(|s| s.0 == gone).map_or(1, |s| s.1);
            tap.push_interleaved(&audio[gone * 1600..(gone + long) * 1600], 2);
            gone += long;
            a.update(Some(&tap), long as f32 / 60.0);
            // (The picture's clock stands where the sound does, whatever
            // of it is still to be heard.)
            let ahead = a.heard_to() as i64 - tap.written() as i64;
            assert!((0..=480).contains(&ahead), "{ahead} frames past what has sounded");
            each(gone, &a, a.read_to != a.last_written);
        }
        a
    }

    /// Everything that is found out about the music, as far as a stop of
    /// the picture's could change it: how much was heard, every hit, and
    /// where in the beat and the bar the music is.
    fn found_out(a: &Analysis) -> (u64, Vec<u32>, [u32; 2]) {
        let hits = a.onsets.iter().chain([&a.beat, &a.note]);
        (
            a.heard,
            hits.flat_map(|o| [o.count].into_iter().chain(o.heard).chain(o.hits))
                .map(f32::to_bits)
                .collect(),
            [a.grid.beat, a.grid.bar].map(f32::to_bits),
        )
    }

    /// What sounds while the picture stands still is heard all the same, in
    /// its next few frames: nothing that is found out about the music
    /// differs for it.
    #[test]
    fn what_sounds_while_the_picture_stands_still_is_heard_too() {
        let mut beats = vec![0.0; 24 * 60 + 1];
        let steady = demo_with_stops(Analysis::new(), 24, &[], |t, a, _| beats[t] = a.grid.beats());
        // (A second, from six seconds in; a third of one, from twelve in;
        // and two more just after one another.)
        let stops = [(360, 60), (720, 20), (900, 30), (934, 30)];
        let mut waited = Vec::new();
        let mut off = [0.0f64; 2];
        let a = demo_with_stops(Analysis::new(), 24, &stops, |t, a, waits| {
            if waits {
                waited.push(t);
            }
            let apart = a.grid.beats() - beats[t];
            let off = &mut off[usize::from(t >= stops[1].0)];
            *off = off.max((apart - apart.round()).abs());
        });
        assert_eq!(found_out(&a), found_out(&steady));
        // A second is caught up with in three frames, half of one in two,
        // and what a frame may hear at once is heard in that frame.
        assert_eq!(waited, [420, 421, 930, 964]);
        // And the count of the beat is shown where the music is meanwhile:
        // as near as its tempo carries it over what is still to be heard,
        // which the net's count, of a song just begun, does less well than
        // the grid's own. (Its number is not the same: one that would have
        // to go back by a beat for it is numbered anew.)
        assert!(off[0] < 0.1 && off[1] < 0.05, "the count was {off:?} beats off");
        // (Without, what came before the newest fifth of a second was lost.)
        let mut deaf = Analysis::new();
        deaf.all_heard = false;
        let deaf = demo_with_stops(deaf, 24, &stops[..1], |_, _, waits| assert!(!waits));
        assert_eq!(steady.heard - deaf.heard, 38_400);
    }

    /// How long this machine takes to catch up with a second that the
    /// picture stood still for, hearing as the app does (with the mind), at
    /// two frame rates: in how many frames, and how long each took beside
    /// the usual one.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn the_cost_of_catching_up() {
        use crate::audio::scores;
        let audio = crate::audio::ahead::tests::demo_audio(None, 40.0);
        for fps in [60, 240] {
            let frame = 2 * 48_000 / fps;
            let mut a = Analysis::new().mindful();
            let tap = Tap::new();
            // The usual frames, and those that each stop cost (the first of
            // them the late one), in milliseconds.
            let (mut usual, mut caught) = (Vec::new(), Vec::<Vec<f64>>::new());
            let (mut gone, mut catching_up) = (0, false);
            while gone < 40 * fps {
                let stopped = gone >= 8 * fps && gone % (2 * fps) == 0;
                let long = if stopped { fps } else { 1 };
                let sounded = gone * frame..((gone + long) * frame).min(audio.len());
                tap.push_interleaved(&audio[sounded], 2);
                gone += long;
                let behind = a.read_to != a.last_written;
                let start = std::time::Instant::now();
                a.update(Some(&tap), long as f32 / fps as f32);
                a.follow(None);
                let took = 1000.0 * start.elapsed().as_secs_f64();
                if stopped {
                    caught.push(vec![took]);
                    catching_up = true;
                } else if !behind {
                    catching_up = false;
                    if gone > 4 * fps {
                        usual.push(took);
                    }
                } else if catching_up {
                    caught.last_mut().expect("a stop").push(took);
                }
            }
            usual.sort_by(f64::total_cmp);
            let middle = usual[usual.len() / 2];
            let most = usual[usual.len() * 99 / 100];
            let frames = caught.iter().map(Vec::len).max().unwrap_or(0);
            let over = caught.iter().flatten().fold(0.0f64, |m, ms| m.max(ms - middle));
            let set = format!("{fps} fps");
            let first: Vec<&[f64]> = caught[..3].iter().map(|stop| &stop[..stop.len().min(6)]).collect();
            println!(
                "{fps} frames a second: a frame takes {middle:.1} ms ({most:.1} at most, of 99 in 100); \
                 after a second's stop {frames} frames take up to {over:.1} ms longer: the first stops' {first:.1?}"
            );
            scores::row("the_cost_of_catching_up", &set, "frames", frames as f64);
            scores::row("the_cost_of_catching_up", &set, "most ms over", over);
        }
    }

    /// An analyzer made for one thing hears of it to the last bit what one
    /// that hears everything does.
    #[test]
    fn what_is_asked_for_alone_is_heard_the_same() {
        const FPS: usize = 100;
        // (With a silence in it, on a device whose rate changes, and with a
        // listener's setting.)
        let mut audio = crate::audio::ahead::tests::demo_audio(None, 40.0);
        let pause = 2 * 48_000 * 15;
        audio.splice(pause..pause, vec![0.0; 2 * 48_000 * 5 / 2]);
        let tap = Tap::new();
        let mut all = Analysis::made_for(For::Picture);
        let mut hits = Analysis::made_for(For::Hits);
        let mut song = Analysis::made_for(For::Song);
        for a in [&mut all, &mut song] {
            (a.hops, a.looks) = (Some(Vec::new()), Some(Vec::new()));
            a.form = Form::ahead();
        }
        for a in [&mut all, &mut hits, &mut song] {
            a.reactivity = 0.5;
        }
        let struck = |a: &Analysis| {
            let voices = [&a.onsets[0], &a.onsets[1], &a.onsets[2], &a.beat, &a.note];
            let voices = voices.map(|o| (o.count, o.since, o.ages, o.hits));
            format!("{voices:?} {:?} {:?}", a.note_pitch, a.pitch)
        };
        let told = |a: &Analysis| {
            let hops = a.hops.iter().flatten().map(|h| {
                let sound = (h.flux, h.level, h.classes, h.hits, h.live);
                format!("{sound:?} {:?} {:?}", h.said, h.said_for)
            });
            // (All of a look but what the analyzer makes of the sound, which
            // no net is shown.)
            let looks = a.looks.iter().flatten().map(|look| {
                let (sound, notes) = (&look[..looks::MEASURES], &look[looks::SEMIS..]);
                format!("{sound:?} {notes:?}")
            });
            let (grid, form) = (&a.grid, &a.form);
            let grid = (grid.heard(), grid.lock, grid.tempo, grid.own_bars());
            let form = (
                form.changes,
                form.age,
                form.told_late,
                form.part,
                form.drops,
                form.drop_age,
            );
            (hops.chain(looks).collect::<Vec<_>>(), format!("{grid:?} {form:?}"))
        };
        for (i, piece) in audio.chunks(2 * 48_000 / FPS).enumerate() {
            if i == 30 * FPS {
                tap.set_rate(44_100);
            }
            tap.push_interleaved(piece, 2);
            for a in [&mut all, &mut hits, &mut song] {
                a.update(Some(&tap), 1.0 / FPS as f32);
            }
            assert_eq!(struck(&hits), struck(&all), "{i} hundredths in");
            assert_eq!(told(&song), told(&all), "{i} hundredths in");
            for a in [&mut all, &mut song] {
                (a.hops, a.looks) = (Some(Vec::new()), Some(Vec::new()));
            }
        }
        let counts = all.onsets.each_ref().map(|o| o.count);
        println!("counts {counts:?} {}, lock {}", all.note.count, all.grid.lock);
        assert!(counts.iter().chain([&all.note.count]).all(|&n| n > 5.0));
    }

    /// What is left of the ambient motion is left out only where nothing
    /// that sounds, and no texel, would show it.
    #[test]
    fn ambient_motion_is_left_out_where_it_is_lost() {
        for i in 0..=1_000_000 {
            let c = i as f32 / 1e6;
            let v = c * c.sqrt();
            assert_eq!(v * (1.0 - v * LOST) + v * LOST, v);
            for x in [c, -c, c * UNSEEN] {
                let with = x * (1.0 - UNSEEN) + UNSEEN;
                assert_eq!(byte(0.5 + 0.5 * with), byte(0.5 + 0.5 * x));
                assert_eq!(byte(with), byte(x));
            }
        }
    }

    /// A crest of the spectrum counts by how many times it stands above the
    /// middle value of the bins around it, which is only looked for where
    /// counting will not do.
    #[test]
    fn a_crest_counts_by_the_middle_value_around_it() {
        let mut rng = crate::audio::band::Rng(7);
        let (mut sure, mut unsure) = (0, 0);
        for _ in 0..300 {
            // (Many of them equal, and many nothing at all.)
            let mags: Vec<f32> = (0..300).map(|_| (4.0 * rng.unit()).powi(3).floor() * 0.01).collect();
            let mut new = Vec::new();
            tonal_flux(&mags, &mags, &[0.0; 300], 14.0, 0.01, &Ladder::new(), &mut new);
            let plain = (AROUND + 1..mags.len() - AROUND).filter_map(|k| {
                let mut around: Vec<f32> = (3..=AROUND).flat_map(|d| [mags[k - d], mags[k + d]]).collect();
                around.sort_by(f32::total_cmp);
                let stands = mags[k] / around[around.len() / 2].max(1e-12);
                let crest = mags[k] > mags[k - 1] && mags[k] >= mags[k + 1];
                let counts = ((stands - PROMINENCE.0) / (PROMINENCE.1 - PROMINENCE.0)).min(1.0);
                let rise = (1.0 + mags[k] / 0.01).ln() * counts - NOTE_DEAD;
                (crest && counts >= 0.0 && rise > 0.0).then_some((counts, rise))
            });
            let (counts, rises): (Vec<f32>, Vec<f32>) = plain.unzip();
            assert_eq!(new.iter().map(|n| n.1).collect::<Vec<_>>(), rises);
            sure += counts.iter().filter(|&&c| c == 1.0).count();
            unsure += counts.iter().filter(|&&c| c < 1.0).count();
        }
        assert!(sure > 100 && unsure > 100, "{sure} sure, {unsure} unsure");
    }

    /// From a tap that was not heard until now, only what is newest; and
    /// where the picture stood still for long, only the end of what sounded.
    #[test]
    fn what_sounded_long_ago_is_let_go() {
        let tap = Tap::new();
        let mut a = Analysis::new();
        let play = |seconds: f32| tap.push_interleaved(&vec![0.1; (seconds * 48_000.0) as usize], 1);
        let fifth = a.reach as u64;
        play(2.0);
        a.update(Some(&tap), 0.1);
        assert_eq!((a.fed, a.read_to), (fifth, tap.written()));
        // (Nothing plays for a frame, and then it goes on.)
        a.update(None, 0.0005);
        let fed = a.fed;
        play(2.0);
        a.update(Some(&tap), 0.1);
        assert_eq!((a.fed - fed, a.read_to), (fifth, tap.written()));
        let fed = a.fed;
        play(10.0);
        for _ in 0..10 {
            a.update(Some(&tap), 0.0005);
        }
        assert_eq!((a.fed - fed, a.read_to), (72_000, tap.written()));
    }

    /// The built-in demo track as a display of `fps` frames a second hears
    /// it, at the default reactivity: the whole mix, or one of its voices
    /// alone (numbered as the shaders number them). `each` sees the analyzer
    /// after every frame, with the number of that frame. (Presets' drivers
    /// are tested with it too.)
    pub(crate) fn demo(solo: Option<usize>, seconds: f32, fps: f32, each: impl FnMut(usize, &Analysis)) {
        demo_with(solo, seconds, fps, false, each);
    }

    /// As `demo`, with the music known ahead, as when the demo is played
    /// here: after each frame's update, the analysis is told what the
    /// scorer heard of the demo about where it has heard to.
    pub(crate) fn demo_ahead(solo: Option<usize>, seconds: f32, fps: f32, each: impl FnMut(usize, &Analysis)) {
        demo_with(solo, seconds, fps, true, each);
    }

    fn demo_with(solo: Option<usize>, seconds: f32, fps: f32, ahead: bool, mut each: impl FnMut(usize, &Analysis)) {
        use crate::audio::ahead::{self, Ahead, REACH};
        let tap = Tap::new();
        let mut a = Analysis::new();
        a.reactivity = 0.5;
        let hits = ahead.then(|| {
            let audio = ahead::tests::demo_audio(solo, seconds as f64 + REACH + 1.0);
            ahead::score(&audio, 48_000, a.sensitivity, a.reactivity)
        });
        let mut synth = crate::audio::demo::DemoSynth::new(48_000);
        match solo {
            // (Past the last voice: all of them but the bass.)
            Some(voice) if voice >= synth.voices.len() => synth.voices[3] = false,
            Some(voice) => synth.voices = std::array::from_fn(|i| i == voice),
            None => {}
        }
        let mut audio = Vec::new();
        let mut played = 0;
        for frame in 0..(seconds * fps) as usize {
            // (Whole samples each frame, and none lost over the run.)
            let until = ((frame + 1) as f64 * 48_000.0 / fps as f64).round() as usize;
            audio.resize((until - played) * 2, 0.0f32);
            played = until;
            synth.render(&mut audio);
            tap.push_interleaved(&audio, 2);
            a.update(Some(&tap), 1.0 / fps);
            if let Some(hits) = &hits {
                let now = tap.written();
                a.ahead = Some(Ahead::of(hits, 1, now, now + (REACH * 48_000.0) as u64, 48_000));
            }
            // (As each frame of the app ends: what is sensed is gathered.)
            a.follow(None);
            each(frame, &a);
        }
    }

    /// Scores the note detector on the demo track, whose every pluck of the
    /// arpeggio is known. For each take: the plucks (and of them the firm
    /// ones, at least half as hard as the hardest), how many of each a note
    /// was heard for, how many notes were heard, and of those how many no
    /// pluck accounts for (and of them how many came with an echo of one,
    /// three sixteenths after it); then how long after its pluck a note is
    /// told. A take with no tune has no plucks, and every note heard in it
    /// is a mistake.
    ///   cargo test --release --locked notes_of_the_demo -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement, not a check"]
    fn notes_of_the_demo() {
        const TAKES: [(&str, [bool; 5]); 5] = [
            ("tune", [false, false, false, false, true]),
            ("mix", [true; 5]),
            ("drums", [true, true, true, false, false]),
            ("bass", [false, false, false, true, false]),
            ("no tune", [true, true, true, true, false]),
        ];
        let fps = std::env::var("BUTTERCANDY_FPS")
            .ok()
            .and_then(|fps| fps.parse().ok())
            .unwrap_or(60.0f32);
        let seconds = 101.0f32;
        let step = 60.0 / 124.0 / 4.0;
        for (name, voices) in TAKES {
            let tap = Tap::new();
            let mut a = Analysis::new();
            a.reactivity = 0.5;
            let mut synth = crate::audio::demo::DemoSynth::new(48_000);
            synth.voices = voices;
            let mut audio = Vec::new();
            let mut played = 0;
            let mut heard: Vec<f64> = Vec::new();
            let mut count = 0.0;
            for frame in 0..(seconds * fps) as usize {
                let until = ((frame + 1) as f64 * 48_000.0 / fps as f64).round() as usize;
                audio.resize((until - played) * 2, 0.0f32);
                played = until;
                synth.render(&mut audio);
                tap.push_interleaved(&audio, 2);
                a.update(Some(&tap), 1.0 / fps);
                if a.note.count > count {
                    heard.push((frame + 1) as f64 / fps as f64 - a.note.ages[0] as f64);
                }
                count = a.note.count;
            }
            let plucks: Vec<(f64, f32)> = if voices[4] {
                synth
                    .plucked
                    .iter()
                    .copied()
                    .filter(|p| p.0 < seconds as f64 - 0.2)
                    .collect()
            } else {
                Vec::new()
            };
            // Each note heard is matched to the earliest pluck not yet
            // matched in the 120 ms before it.
            let mut taken = vec![false; plucks.len()];
            let mut lags = Vec::new();
            let (mut stray, mut echoes) = (0, 0);
            for &h in &heard {
                let found = (0..plucks.len()).find(|&i| !taken[i] && plucks[i].0 <= h && h - plucks[i].0 <= 0.12);
                if let Some(i) = found {
                    taken[i] = true;
                    lags.push(h - plucks[i].0);
                } else {
                    stray += 1;
                    let echo = plucks
                        .iter()
                        .any(|p| (h - p.0 - 3.0 * step) >= 0.0 && (h - p.0 - 3.0 * step) <= 0.12);
                    echoes += echo as usize;
                }
            }
            let firm = |i: &usize| plucks[*i].1 >= 0.5;
            let firm_all = (0..plucks.len()).filter(firm).count();
            let firm_heard = (0..plucks.len()).filter(|i| firm(i) && taken[*i]).count();
            let caught = taken.iter().filter(|&&x| x).count();
            lags.sort_by(f64::total_cmp);
            let lag = |q: f64| {
                lags.get(((lags.len() as f64 - 1.0) * q) as usize)
                    .map_or(0.0, |l| l * 1000.0)
            };
            println!(
                "{name:8} plucks {:4} heard {:4} ({:3.0}%), firm {:4} heard {:4} ({:3.0}%) | notes {:4}, {:4} no pluck's ({:3} echoes) | told after {:3.0}/{:3.0}/{:3.0} ms",
                plucks.len(),
                caught,
                100.0 * caught as f32 / plucks.len().max(1) as f32,
                firm_all,
                firm_heard,
                100.0 * firm_heard as f32 / firm_all.max(1) as f32,
                heard.len(),
                stray,
                echoes,
                lag(0.1),
                lag(0.5),
                lag(0.9),
            );
        }
    }

    /// Prints what the analyzer makes of the demo track, voice by voice: run
    /// it before and after a change to the detectors and compare.
    ///   cargo test --locked demo_track_voice_by_voice -- --ignored --nocapture
    /// With `BUTTERCANDY_TRACE=<file>` it also writes every hit and every
    /// frame's levels there; with `BUTTERCANDY_FPS=<rate>` it hears the track
    /// as a display of that frame rate does, not one of 60.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn demo_track_voice_by_voice() {
        use std::fmt::Write;
        const TAKES: [&str; 7] = ["mix", "kick", "snare", "hats", "bass", "tune", "nobass"];
        const HITS: [&str; 5] = ["beat", "kick", "snare", "hat", "note"];
        // One pass through the arrangement, and the stretch of it in which
        // every voice plays (the second and third sections).
        let (seconds, full) = (101.0, 23.3..54.1);
        let fps = std::env::var("BUTTERCANDY_FPS")
            .ok()
            .and_then(|fps| fps.parse().ok())
            .unwrap_or(60.0f32);
        // A sixteenth note at 124 beats a minute, in seconds.
        let step = 60.0 / 124.0 / 4.0;
        let mut trace = String::new();
        println!(
            "{:6} {:>5} {:>5} {:>5} {:>5} {:>5}   {:>11} {:>11}   (at {fps} fps: hits in {seconds} s; levels as mean/peak over {full:?} s)",
            "take", "beat", "kick", "snare", "hat", "note", "bass line", "tune"
        );
        for (take, name) in TAKES.iter().enumerate() {
            let mut counts = [0.0f32; 5];
            // How long after the sixteenth it belongs to each hit was found.
            let mut late: [Vec<f32>; 5] = Default::default();
            let (mut bass, mut tune, mut frames) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32), 0.0f32);
            demo(take.checked_sub(1), seconds, fps, |frame, a| {
                let now = [
                    a.beat.count,
                    a.onsets[0].count,
                    a.onsets[1].count,
                    a.onsets[2].count,
                    a.note.count,
                ];
                for (voice, (was, now)) in counts.iter_mut().zip(now).enumerate() {
                    if now > *was {
                        let at = (frame + 1) as f32 / fps;
                        late[voice].push((at - (at / step).floor() * step) * 1000.0);
                        writeln!(trace, "hit {name} {} {frame}", HITS[voice]).unwrap();
                    }
                    *was = now;
                }
                writeln!(
                    trace,
                    "level {name} {frame} {:.4} {:.4} {:.4}",
                    a.bassline, a.melody, a.pitch
                )
                .unwrap();
                if full.contains(&(frame as f32 / fps)) {
                    bass = (bass.0 + a.bassline, bass.1.max(a.bassline));
                    tune = (tune.0 + a.melody, tune.1.max(a.melody));
                    frames += 1.0;
                }
            });
            println!(
                "{name:6} {:5} {:5} {:5} {:5} {:5}   {:.2} / {:.2} {:.2} / {:.2}",
                counts[0],
                counts[1],
                counts[2],
                counts[3],
                counts[4],
                bass.0 / frames,
                bass.1,
                tune.0 / frames,
                tune.1
            );
            if take == 0 {
                for (voice, late) in late.iter_mut().enumerate() {
                    late.sort_by(f32::total_cmp);
                    if let (Some(first), Some(last)) = (late.first(), late.last()) {
                        println!(
                            "         {:5} found {first:.0} to {last:.0} ms after its sixteenth (median {:.0})",
                            HITS[voice],
                            late[late.len() / 2]
                        );
                    }
                }
            }
        }
        if let Ok(path) = std::env::var("BUTTERCANDY_TRACE") {
            std::fs::write(path, trace).unwrap();
        }
    }

    /// How far `a` is from `b` around a circle of circumference 1.
    fn around(a: f32, b: f32) -> f32 {
        ((a - b + 0.5).rem_euclid(1.0) - 0.5).abs()
    }

    /// The grid keeps the demo track's time: its tempo, and its bars where
    /// the track has them, as they sound, at each of the frame rates a
    /// display might run at.
    #[test]
    fn the_grid_keeps_the_demo_tracks_time() {
        let bar = 4.0 * 60.0 / 124.0;
        for fps in [60.0, 144.0] {
            let (mut off, mut tempo, mut lock) = (Vec::new(), 0.0, 0.0);
            demo(None, 45.0, fps, |frame, a| {
                let t = (frame + 1) as f32 / fps;
                if t > 25.0 {
                    off.push(around(a.grid.bar, (t / bar).fract()));
                }
                (tempo, lock) = (a.grid.tempo, a.grid.lock);
            });
            off.sort_by(f32::total_cmp);
            let median = off[off.len() / 2];
            let worst = off[off.len() * 19 / 20];
            assert!((tempo - 124.0).abs() < 1.0, "{fps} fps: tempo {tempo}");
            assert!(lock > 0.5, "{fps} fps: lock {lock}");
            assert!(
                median < 0.02 && worst < 0.05,
                "{fps} fps: bar off by {median} (95%: {worst})"
            );
        }
    }

    /// A rock beat, `bpm` beats a minute: the kick on the first and third
    /// beats of each bar, the snare on the second and fourth.
    fn backbeat(t: f32, bpm: f32) -> f32 {
        let beat = 60.0 / bpm;
        let k = t % beat;
        if (t / beat).floor() as i32 % 2 == 0 {
            0.8 * (TAU * 55.0 * k * (1.0 - k)).sin() * (-k * 18.0).exp()
        } else {
            0.6 * noise((t * 48_000.0) as u32) * (-k * 30.0).exp()
        }
    }

    #[test]
    fn the_grid_finds_tempos_from_slow_to_fast() {
        // (The fastest are counted as fast as they are, and not at half
        // that, because the kick and the snare take turns at it.)
        for bpm in [84.0, 100.0, 128.0, 150.0, 174.0, 200.0] {
            let tap = Tap::new();
            let mut a = Analysis::new();
            feed(&tap, &mut a, 20.0, |t| backbeat(t, bpm));
            let tempo = a.grid.tempo;
            assert!((tempo - bpm).abs() < bpm * 0.015, "{bpm} bpm heard as {tempo}");
            assert!(a.grid.lock > 0.5, "{bpm} bpm: lock {}", a.grid.lock);
            // Twenty seconds in: on the beat, as far through it as the
            // music is.
            let since = 20.0 % (60.0 / bpm);
            let beat = since / (60.0 / bpm);
            assert!(
                around(a.grid.beat, beat) < 0.06,
                "{bpm} bpm: beat at {} not {beat}",
                a.grid.beat
            );
            // The snare is on the second and fourth beats, so the kicks
            // between them begin the bar's halves (which half begins the
            // bar, a kick and a snare alone do not say).
            let bars = 20.0 / (240.0 / bpm);
            assert!(
                around(a.grid.bar * 2.0, bars * 2.0) < 0.06,
                "{bpm} bpm: bar at {} not {} or {}",
                a.grid.bar,
                bars.fract(),
                (bars + 0.5).fract()
            );
        }
    }

    /// A waltz, `bpm` beats a minute: a bass note on the first beat of
    /// each bar of three and a chord on the other two, the chord changing
    /// with each bar.
    fn waltz(t: f32, bpm: f32) -> f32 {
        let beat = 60.0 / bpm;
        let k = t % beat;
        let at = (t / beat).floor() as i32;
        let chord: [f32; 3] = if (at / 3) % 2 == 0 {
            [220.0, 277.2, 329.6]
        } else {
            [196.0, 246.9, 293.7]
        };
        if at % 3 == 0 {
            0.8 * (TAU * chord[0] * 0.25 * k).sin() * (-k * 6.0).exp()
        } else {
            0.2 * chord.iter().map(|f| (TAU * f * k).sin()).sum::<f32>() * (-k * 9.0).exp()
        }
    }

    /// A tune, a note every 0.35 s: each a pluck with six overtones.
    const TUNE: [f32; 12] = [69.0, 72.0, 76.0, 74.0, 72.0, 72.0, 67.0, 64.0, 60.0, 62.0, 81.0, 84.0];

    fn tune(t: f32) -> f32 {
        let (at, k) = ((t / 0.35) as usize % TUNE.len(), t % 0.35);
        let hz = 440.0 * 2f32.powf((TUNE[at] - 69.0) / 12.0);
        let rings = (1..=6).map(|n| (TAU * hz * n as f32 * k).sin() / n as f32).sum::<f32>();
        0.3 * rings * (k / 0.004).min(1.0) * (-k * 7.0).exp()
    }

    #[test]
    fn a_tunes_notes_are_told_at_their_pitches() {
        for fps in RATES {
            let tap = Tap::new();
            let mut a = Analysis::new();
            a.reactivity = 1.0;
            // Each note told, and its pitch as last followed.
            let mut told: Vec<(f32, f32)> = Vec::new();
            let mut count = 0.0;
            let mut played = 0usize;
            for frame in 0..(TUNE.len() as f32 * 0.35 * 2.0 * fps) as usize {
                let until = ((frame + 1) as f64 * 48_000.0 / fps as f64).round() as usize;
                let chunk: Vec<f32> = (played..until).map(|i| tune(i as f32 / 48_000.0)).collect();
                played = until;
                tap.push_interleaved(&chunk, 1);
                a.update(Some(&tap), 1.0 / fps);
                let t = (frame + 1) as f32 / fps;
                if a.note.count > count {
                    count = a.note.count;
                    told.push((t - a.note.ages[0], 0.0));
                }
                if let Some(last) = told.last_mut() {
                    last.1 = a.note_pitch[0];
                }
            }
            assert!(told.len() >= 22, "{} notes told at {fps} fps", told.len());
            for (at, pitch) in told {
                // (A note is told a few hundredths of a second after it sounds.)
                let right = TUNE[((at - 0.015) / 0.35) as usize % TUNE.len()];
                assert!(
                    (pitch - right).abs() < 0.3,
                    "the note at {at:.2} s told as {pitch:.2}, not {right}, at {fps} fps"
                );
            }
        }
    }

    /// The parts are handed each note once it is confirmed, where there is
    /// a mind: its pitch as a MIDI note number, how hard it was, and when
    /// that was. Where there is none, nothing: what is made of the tune is
    /// not heard there.
    #[test]
    fn each_note_is_handed_on_where_there_is_a_mind() {
        // (Every other note is struck half as hard.)
        let struck = |t: f32| tune(t) * [1.0, 0.5][(t / 0.35) as usize % 2];
        let hear = |mut a: Analysis| {
            let tap = Tap::new();
            a.reactivity = 1.0;
            feed(&tap, &mut a, 0.35 * 2.0 * TUNE.len() as f32, struck);
            a
        };
        let a = hear(Analysis::new());
        assert!(a.note.count >= 20.0, "{} notes", a.note.count);
        assert!(a.notes_handed.is_empty(), "{} handed on", a.notes_handed.len());
        let a = hear(Analysis::new().mindful());
        let notes = &a.notes_handed;
        assert_eq!(notes.len() as f32, a.note.count);
        assert!(notes.len() >= 20, "{} notes", notes.len());
        let mut hard = [Vec::new(), Vec::new()];
        for &(pitch, how, at) in notes {
            // (Confirmed a few hundredths of a second after it sounds.)
            let nth = (at as f32 / 0.35) as usize;
            let after = at as f32 - nth as f32 * 0.35;
            assert!((0.02..0.12).contains(&after), "told {after} s after it sounds");
            let right = TUNE[nth % TUNE.len()];
            assert!((pitch - right).abs() < 0.5, "{pitch} handed on, not {right}, at {at} s");
            hard[nth % 2].push(how);
        }
        let [full, half] = hard.map(|how| how.iter().sum::<f32>() / how.len() as f32);
        assert!(half < 0.9 * full, "{half} as hard as {full}");
        // (As hard as the picture is told it was.)
        let last: Vec<f32> = notes.iter().rev().take(4).map(|n| n.1).collect();
        assert_eq!(last, a.note.hits);
    }

    #[test]
    fn a_known_songs_time_is_shown_in_place_of_the_grids_own() {
        let tap = Tap::new();
        let mut a = Analysis::new();
        feed(&tap, &mut a, 10.0, |t| backbeat(t, 120.0));
        let own = (a.grid.beats(), a.grid.meter(), a.grid.lock);
        assert_eq!(own.1, 4);
        // The song says: a waltz at 90, a quarter through beat 100, whose
        // bars begin on beats 1, 4, 7...
        let time = grid::Known {
            beats: 100.25,
            period: 60.0 / 90.0,
            lock: 0.9,
            hold: 0.8,
            meter: 3,
            first: 1,
        };
        let known = Known {
            time,
            part: 2,
            changes: 5.0,
            age: 3.0,
            part_for: 3.0,
            next_in: 4.0,
            kind: Some((3, 0.8)),
            drops: 1.0,
            drop_age: 7.0,
            drop_in: AGE_CAP,
        };
        a.follow(Some(known));
        assert!((a.grid.tempo - 90.0).abs() < 0.01, "tempo {}", a.grid.tempo);
        assert_eq!((a.grid.meter(), a.grid.lock, a.grid.hold), (3, 0.9, 0.8));
        assert!(a.grid.in_step());
        // Beat 100 is the first of a bar ((100 - 1) is a multiple of 3),
        // a quarter gone.
        assert_eq!(a.grid.beat_of_bar, 0.0);
        assert!((a.grid.beat - 0.25).abs() < 1e-4, "beat {}", a.grid.beat);
        assert!((a.grid.bar - a.grid.beat / 3.0).abs() < 1e-4);
        // The count went on from where it was, never back; and a bar
        // still begins where the grid says one does.
        let count = a.grid.beats();
        assert!(
            count >= own.0 && count < own.0 + 4.0 + 100.25,
            "{count} after {}",
            own.0
        );
        assert_eq!((count.floor() as i64 - a.grid.first() as i64).rem_euclid(3), 0);
        assert_eq!((a.form.part, a.form.changes, a.form.next_in), (2, 5.0, 4.0));
        assert_eq!((a.form.age, a.form.part_for), (3.0, 3.0));
        assert_eq!((a.form.kind, a.form.kind_sure), (3, 0.8));
        // A place earlier in the song (sought back to): still forward.
        a.follow(Some(Known {
            time: grid::Known { beats: 10.0, ..time },
            ..known
        }));
        assert!(a.grid.beats() >= count, "{} after {count}", a.grid.beats());
        assert_eq!(a.grid.beat_of_bar, 0.0, "beat 10 begins a bar too");
        // And no song: the grid's own time again.
        let count = a.grid.beats();
        a.follow(None);
        assert_eq!(a.grid.meter(), 4);
        assert!((a.grid.tempo - 120.0).abs() < 2.0);
        assert!(a.grid.beats() >= count);
        assert_eq!(a.form.next_in, AGE_CAP);
    }

    /// As a file is paused, the picture's clock falls back to the last of
    /// its sound, a little at every picture, and the count known of the file
    /// with it. The count shown stands still all the while.
    #[test]
    fn the_count_stands_still_through_a_pause() {
        const FPS: u64 = 144;
        let tap = Tap::new();
        let mut a = Analysis::new();
        let mut picture = |tap: Option<&Tap>| {
            a.update(tap, 1.0 / FPS as f32);
            a.grid.know(Some(grid::Known {
                beats: a.heard_to() as f64 / 24_000.0,
                period: 0.5,
                lock: 0.9,
                hold: 0.9,
                meter: 4,
                first: 0,
            }));
            a.grid.show(a.lead);
            a.grid.beats()
        };
        // (The sound comes six pictures' worth at a time, and is paused just
        // before more of it would have come.)
        let mut was = 0.0;
        for frame in 0..FPS {
            if frame % 6 == 0 {
                tap.push_interleaved(&[0.0; 2 * 6 * 48_000 / FPS as usize], 2);
            }
            was = picture(Some(&tap));
        }
        for frame in 0..3 * FPS {
            assert_eq!(picture(None), was, "{frame} pictures into the pause");
        }
    }

    /// A tick every `beats` beats of `bpm` a minute: no kick and no snare.
    fn ticks(t: f32, bpm: f32, beats: f32) -> f32 {
        let k = t % (beats * 60.0 / bpm);
        0.5 * (TAU * 1800.0 * k).sin() * (-k * 60.0).exp() + 0.2 * (TAU * 330.0 * k).sin() * (-k * 6.0).exp()
    }

    #[test]
    fn the_level_the_drums_settled_is_kept_through_a_break() {
        // Fast music, its kick and snare taking turns; then a break with
        // no drums in which something sounds on every other beat, which
        // alone would be counted at half the speed.
        let (bpm, drums, pause) = (174.0, 14.0, 12.0);
        let tap = Tap::new();
        let mut a = Analysis::new();
        feed(&tap, &mut a, drums, |t| backbeat(t, bpm));
        assert!((a.grid.tempo - bpm).abs() < bpm * 0.015, "heard as {}", a.grid.tempo);
        feed(&tap, &mut a, pause, |t| ticks(t, bpm, 2.0));
        assert!(
            (a.grid.tempo - bpm).abs() < bpm * 0.015,
            "in the break, counted at {}",
            a.grid.tempo
        );
        // Alone, it is counted at half that.
        let mut alone = Analysis::new();
        feed(&Tap::new(), &mut alone, pause, |t| ticks(t, bpm, 2.0));
        assert!(
            (alone.grid.tempo - bpm / 2.0).abs() < bpm * 0.01,
            "alone, counted at {}",
            alone.grid.tempo
        );
        // After a silence the level is let go: what comes next is counted
        // as it would be alone.
        feed(&tap, &mut a, 2.0, |_| 0.0);
        feed(&tap, &mut a, pause, |t| ticks(t, bpm, 2.0));
        assert!(
            (a.grid.tempo - bpm / 2.0).abs() < bpm * 0.01,
            "after a silence, counted at {}",
            a.grid.tempo
        );
    }

    #[test]
    fn another_tempo_is_not_counted_at_the_last_ones_level() {
        // Fast music settles its level; then music at another tempo with
        // no drums to go by, which is counted as it would be alone, and
        // not at twice its speed because that is nearer the old one.
        let tap = Tap::new();
        let mut a = Analysis::new();
        feed(&tap, &mut a, 14.0, |t| backbeat(t, 174.0));
        assert!((a.grid.tempo - 174.0).abs() < 3.0, "heard as {}", a.grid.tempo);
        feed(&tap, &mut a, 16.0, |t| ticks(t, 100.0, 1.0));
        assert!((a.grid.tempo - 100.0).abs() < 1.5, "then counted at {}", a.grid.tempo);
    }

    /// How long after `from` seconds of `before` the grid has the tempo
    /// of `after` (within two hundredths of it, and for a second running),
    /// with `gap` seconds of silence between the two; and how many times
    /// it began again on the way. (Until the grid has hold of the music,
    /// the tempo shown is the pulse net's, which wavers by a beat a
    /// minute or two either way: within a hundredth, a 130 for 132 at a
    /// single quarter second put one net's count a whole second later.)
    fn caught_after(
        before: impl Fn(f32) -> f32,
        from: f32,
        gap: f32,
        after: impl Fn(f32) -> f32,
        bpm: f32,
    ) -> (f32, u32) {
        let tap = Tap::new();
        let mut a = Analysis::new();
        feed(&tap, &mut a, from, before);
        feed(&tap, &mut a, gap, |_| 0.0);
        let begun = a.grid.begun();
        let (mut held, mut t) = (0.0, 0.0);
        while t < 20.0 && held < 1.0 {
            feed(&tap, &mut a, 0.25, |x| after(t + x));
            t += 0.25;
            let right = (a.grid.tempo - bpm).abs() < bpm * 0.02;
            held = if right { held + 0.25 } else { 0.0 };
        }
        (t - held, a.grid.begun() - begun)
    }

    #[test]
    fn music_after_a_silence_is_heard_afresh() {
        // One song, a silence, another at another tempo: the second is
        // counted as soon as it would be had nothing come before it.
        let (alone, _) = caught_after(|_| 0.0, 0.0, 0.0, |t| backbeat(t, 132.0), 132.0);
        let (after, begun) = caught_after(|t| backbeat(t, 100.0), 14.0, 2.0, |t| backbeat(t, 132.0), 132.0);
        assert_eq!(begun, 1);
        assert!(after <= alone + 0.5, "after a silence in {after} s, alone in {alone} s");
    }

    #[test]
    #[ignore = "prints, a quarter second at a time, the tempo shown and the pulse net's word, alone and after a silence"]
    fn caught_after_a_silence_step_by_step() {
        for (name, from, gap) in [("alone", 0.0, 0.0), ("after a silence", 14.0, 2.0)] {
            let tap = Tap::new();
            let mut a = Analysis::new();
            feed(&tap, &mut a, from, |t| backbeat(t, 100.0));
            feed(&tap, &mut a, gap, |_| 0.0);
            let mut line = format!("{name}:");
            let mut t = 0.0;
            while t < 4.0 {
                feed(&tap, &mut a, 0.25, |x| backbeat(t + x, 132.0));
                t += 0.25;
                let s = a.said;
                line += &format!(
                    " | {t:.2} {:.0} {:.0} {:.2} {:.2}",
                    a.grid.tempo, s.tempo, s.tempo_sure, s.beat_sure
                );
            }
            println!("{line}");
        }
    }

    #[test]
    fn music_at_another_tempo_is_soon_counted_at_it() {
        // One song straight after another, with no silence between: the
        // grid lets go of all it heard of the first.
        let (after, begun) = caught_after(|t| backbeat(t, 100.0), 14.0, 0.0, |t| backbeat(t, 141.0), 141.0);
        assert_eq!(begun, 1);
        assert!(after <= 5.0, "after {after} s");
    }

    /// A made-up song: a backbeat under two held notes, a fifth apart
    /// from `root` (in Hz), and as bright as `bright` has it.
    fn song(t: f32, bpm: f32, root: f32, bright: f32) -> f32 {
        let held = (TAU * root * t).sin() + (TAU * root * 1.5 * t).sin();
        backbeat(t, bpm) + 0.15 * held + 0.1 * bright * (TAU * root * 8.0 * t).sin()
    }

    #[test]
    fn a_song_that_begins_is_told() {
        let tap = Tap::new();
        let mut a = Analysis::new();
        assert_eq!((a.form.songs, a.form.song_age), (0.0, AGE_CAP));
        // The first sound after the silence the app starts in: awaited
        // once nothing has sounded for a second, and no longer once heard.
        feed(&tap, &mut a, 0.9, |_| 0.0);
        assert!(!a.grid.expects());
        feed(&tap, &mut a, 0.6, |_| 0.0);
        assert!(a.grid.expects());
        feed(&tap, &mut a, 0.5, |t| song(t, 100.0, 220.0, 0.0));
        assert!(!a.grid.expects());
        assert_eq!(a.form.songs, 1.0);
        assert!(a.form.song_age < 0.6, "told {} s ago", a.form.song_age);
        feed(&tap, &mut a, 13.5, |t| song(t + 0.5, 100.0, 220.0, 0.0));
        assert_eq!((a.form.songs, a.form.song_age), (1.0, AGE_CAP));
        // Another after a silence: told with its first sound.
        feed(&tap, &mut a, 2.0, |_| 0.0);
        feed(&tap, &mut a, 0.5, |t| song(t, 141.0, 311.0, 1.0));
        assert_eq!(a.form.songs, 2.0);
        assert!(a.form.song_age < 0.6, "told {} s ago", a.form.song_age);
        feed(&tap, &mut a, 21.5, |t| song(t + 0.5, 141.0, 311.0, 1.0));
        assert_eq!(a.form.songs, 2.0);
        // And one with no silence before it, at another tempo, with other
        // notes and another sound: told once it is plain, a few seconds in.
        feed(&tap, &mut a, 10.0, |t| song(t, 100.0, 220.0, 0.0));
        assert_eq!(a.form.songs, 3.0);
        assert_eq!(a.form.part, 0);
        // A file loaded is another song from its first sound, and a pause
        // is the same song going on.
        a.expect_song();
        assert!(a.grid.expects());
        feed(&tap, &mut a, 0.2, |t| song(t + 10.0, 100.0, 220.0, 0.0));
        assert!(!a.grid.expects());
        assert_eq!(a.form.songs, 4.0);
        feed(&tap, &mut a, 2.0, |_| 0.0);
        assert!(a.grid.expects());
        a.expect_same();
        assert!(!a.grid.expects());
        feed(&tap, &mut a, 1.0, |t| song(t, 100.0, 220.0, 0.0));
        assert_eq!(a.form.songs, 4.0);
    }

    /// The parts are told of a song a moment after it began, having heard
    /// its first sounds already, and how long ago that was: so that they
    /// keep those, and none of the song before.
    #[test]
    fn the_parts_are_told_how_long_ago_a_song_began() {
        let tap = Tap::new();
        let mut a = Analysis::new();
        a.grid.leave_songs_to_the_mind(true);
        // Plays `seconds` of a song, and says when it began to sound, when
        // the parts were told of it and how long ago it was said to have
        // begun (each by the analyzer's clock).
        let play = |a: &mut Analysis, seconds: f32, f: &dyn Fn(f32) -> f32| {
            let (from, told) = (a.time, a.songs_told.len());
            feed(&tap, a, seconds, f);
            assert_eq!(a.songs_told.len(), told + 1, "told once");
            let (at, ago) = a.songs_told[told];
            (from, at, ago as f64)
        };
        let one = |t: f32| song(t + 0.2, 100.0, 220.0, 0.0);
        let other = |t: f32| song(t + 0.2, 141.0, 311.0, 1.0);
        let with_its_first_sound = |from: f64, at: f64, ago: f64| {
            let late = at - ago - from;
            assert!(late.abs() < 0.015, "began {late} s after its first sound");
        };
        // After a silence that the picture came to rest in: a tenth of a
        // second late, and it began with its first sound.
        feed(&tap, &mut a, 3.0, |_| 0.0);
        let (from, at, ago) = play(&mut a, 14.0, &one);
        assert!((0.1..0.14).contains(&(at - from)), "told {} s in", at - from);
        with_its_first_sound(from, at, ago);
        // A song put on over another: told with its first sound, and
        // nothing of the other is the new one's.
        a.expect_song();
        let (from, at, ago) = play(&mut a, 14.0, &one);
        assert!(at - from < 0.02, "told {} s in", at - from);
        with_its_first_sound(from, at, ago);
        // One that the mind tells of: as much is the new song's as the
        // grid keeps.
        a.grid.another_song(0.0);
        let (from, at, ago) = play(&mut a, 2.0, &one);
        assert!(at - from < 0.02);
        assert!((ago - 1.5).abs() < 0.02, "began {ago} s ago");
        feed(&tap, &mut a, 12.0, one);
        // And where a silence came less than that before, no further back
        // than the first sound since.
        feed(&tap, &mut a, 3.0, |_| 0.0);
        let from = a.time;
        feed(&tap, &mut a, 0.8, one);
        a.grid.another_song(0.0);
        let (_, at, ago) = play(&mut a, 20.0, &one);
        with_its_first_sound(from, at, ago);
        // One told by its tempo and its sound: the last few seconds.
        let (from, at, ago) = play(&mut a, 10.0, &other);
        assert!(at - from > 3.0, "told {} s in", at - from);
        assert!((ago - 4.0).abs() < 0.02, "began {ago} s ago");
    }

    #[test]
    fn left_to_the_mind_a_short_silence_alone_is_no_other_song() {
        // (No mind here: only what the grid still tells of by itself.)
        let tap = Tap::new();
        let mut a = Analysis::new();
        a.grid.leave_songs_to_the_mind(true);
        // The first sound of all is a song beginning.
        feed(&tap, &mut a, 1.5, |_| 0.0);
        feed(&tap, &mut a, 0.5, |t| song(t, 100.0, 220.0, 0.0));
        assert_eq!(a.form.songs, 1.0);
        feed(&tap, &mut a, 13.5, |t| song(t + 0.5, 100.0, 220.0, 0.0));
        // A few seconds of silence may be a pause: the mind hears which.
        // (What follows any silence is heard afresh, all the same.)
        feed(&tap, &mut a, 3.0, |_| 0.0);
        feed(&tap, &mut a, 14.0, |t| song(t + 14.0, 100.0, 220.0, 0.0));
        assert_eq!(a.form.songs, 1.0);
        assert_eq!(a.grid.silences(), 2);
        // Music that goes on at another tempo, with other notes and
        // another sound, is still told of.
        feed(&tap, &mut a, 10.0, |t| song(t, 141.0, 311.0, 1.0));
        assert_eq!(a.form.songs, 2.0);
        assert_eq!(a.grid.silences(), 2);
        // After a silence too long to be heard through, a song begins
        // with the first sound.
        feed(&tap, &mut a, 21.0, |_| 0.0);
        assert!(a.grid.expects());
        feed(&tap, &mut a, 0.5, |t| song(t, 100.0, 220.0, 0.0));
        assert_eq!(a.form.songs, 3.0);
        assert_eq!(a.grid.silences(), 3);
        assert!(a.form.song_age < 0.6, "told {} s ago", a.form.song_age);
        // And so it does on the word of whoever plays the music.
        feed(&tap, &mut a, 14.0, |t| song(t + 0.5, 100.0, 220.0, 0.0));
        a.expect_song();
        feed(&tap, &mut a, 0.2, |t| song(t, 141.0, 311.0, 1.0));
        assert_eq!(a.form.songs, 4.0);
    }

    /// A song the mind tells of while none may be told is told once one may
    /// be, as having begun that much longer ago: but not where the mind has
    /// been unsure of it by then, nor where the grid has told one itself.
    #[test]
    fn a_song_that_may_not_be_told_yet_is_told_later() {
        let tap = Tap::new();
        let mut a = Analysis::new().mindful();
        // (One song, played on and on.)
        let played = std::cell::Cell::new(0.0f32);
        let play = |a: &mut Analysis, seconds: f32| {
            let from = played.replace(played.get() + seconds);
            feed(&tap, a, seconds, |t| song(from + t, 100.0, 220.0, 0.0));
        };
        let certain = |a: &mut Analysis, another: bool| a.mind.as_mut().expect("a mind").certain(another);
        // (Plays on until the mind has told of a song: when it did.)
        let tells = |a: &mut Analysis| {
            certain(a, true);
            for _ in 0..40 {
                play(a, 0.05);
                if a.untold.is_some() {
                    return a.time;
                }
            }
            panic!("the mind tells of no song");
        };
        certain(&mut a, false);
        feed(&tap, &mut a, 1.5, |_| 0.0);
        play(&mut a, 11.0);
        assert_eq!(a.form.songs, 1.0);
        // Held back for three seconds, and told when it may be: the grid
        // goes by what came from a second and a half before the mind told
        // of it, as ever, and the parts are told that the song began there.
        a.tells_held = true;
        let said = tells(&mut a);
        play(&mut a, 3.0);
        assert_eq!(a.form.songs, 1.0);
        a.tells_held = false;
        play(&mut a, 0.1);
        assert_eq!(a.form.songs, 2.0);
        let goes_by = a.grid.goes_by() as f64 - (a.time - said);
        assert!(
            (goes_by - 1.5).abs() < 0.07,
            "goes by {goes_by} s before the mind told of it"
        );
        let (at, ago) = a.songs_told[1];
        assert!(at - said > 2.95, "told {} s after the mind told of it", at - said);
        let began = said - (at - ago as f64);
        assert!((began - 1.5).abs() < 0.07, "began {began} s before the mind told of it");
        // (Told once.)
        play(&mut a, 3.0);
        assert_eq!((a.form.songs, a.untold), (2.0, None));
        certain(&mut a, false);
        play(&mut a, 8.0);
        // Held back until the mind is unsure of it: never told.
        a.tells_held = true;
        tells(&mut a);
        certain(&mut a, false);
        play(&mut a, 1.0);
        a.tells_held = false;
        play(&mut a, 8.0);
        assert_eq!((a.form.songs, a.untold), (2.0, None));
        // Held back until the grid has told of a song by itself: that is
        // the one, however long ago it was by then.
        a.tells_held = true;
        tells(&mut a);
        a.expect_song();
        play(&mut a, 11.0);
        assert_eq!(a.form.songs, 3.0);
        a.tells_held = false;
        play(&mut a, 1.0);
        assert_eq!((a.form.songs, a.untold), (3.0, None));
    }

    #[test]
    fn played_here_songs_are_told_as_before_there_was_a_mind() {
        let tap = Tap::new();
        let mut a = Analysis::new().mindful();
        a.songs_by_ear(false);
        feed(&tap, &mut a, 1.5, |_| 0.0);
        feed(&tap, &mut a, 14.0, |t| song(t, 100.0, 220.0, 0.0));
        assert_eq!(a.form.songs, 1.0);
        // What sounds after a silence is another song, by the grid's own
        // rule: the mind is not asked whether it was only a pause.
        feed(&tap, &mut a, 3.0, |_| 0.0);
        feed(&tap, &mut a, 2.0, |t| song(t, 100.0, 220.0, 0.0));
        assert_eq!(a.form.songs, 2.0);
        // Heard from elsewhere again, a short silence is left to the mind.
        a.songs_by_ear(true);
        feed(&tap, &mut a, 12.0, |t| song(t + 2.0, 100.0, 220.0, 0.0));
        feed(&tap, &mut a, 3.0, |_| 0.0);
        feed(&tap, &mut a, 0.5, |t| song(t, 100.0, 220.0, 0.0));
        assert_eq!(a.form.songs, 2.0);
    }

    #[test]
    fn the_mind_begins_again_after_a_long_silence() {
        let nothing = [0.0; mind::ANSWERS];
        let tap = Tap::new();
        let mut a = Analysis::new().mindful();
        // It is shown nothing until there is sound.
        feed(&tap, &mut a, 3.0, |_| 0.0);
        assert_eq!(a.mind().unwrap().answers, nothing);
        feed(&tap, &mut a, 6.0, |t| song(t, 100.0, 220.0, 0.0));
        assert_ne!(a.mind().unwrap().answers, nothing);
        // It hears through a silence of some seconds, and after a longer
        // one has forgotten what it heard.
        feed(&tap, &mut a, 18.0, |_| 0.0);
        assert_ne!(a.mind().unwrap().answers, nothing);
        feed(&tap, &mut a, 3.0, |_| 0.0);
        assert_eq!(a.mind().unwrap().answers, nothing);
        feed(&tap, &mut a, 6.0, |t| song(t, 141.0, 311.0, 1.0));
        assert_ne!(a.mind().unwrap().answers, nothing);
    }

    #[test]
    fn the_mind_is_shown_what_the_gate_lets_through() {
        // Silence first, a song, a silence heard through, the song again,
        // a silence too long to hear through, another song: the looks the
        // mind was shown are those the gate lets through, look for look,
        // and it began again where the gate says.
        let tap = Tap::new();
        let mut a = Analysis::new().mindful();
        a.looks = Some(Vec::new());
        if let Some(mind) = &mut a.mind {
            mind.shown = Some(Vec::new());
        }
        feed(&tap, &mut a, 3.0, |_| 0.0);
        feed(&tap, &mut a, 6.0, |t| song(t, 100.0, 220.0, 0.0));
        feed(&tap, &mut a, 5.0, |_| 0.0);
        feed(&tap, &mut a, 4.0, |t| song(t + 6.0, 100.0, 220.0, 0.0));
        feed(&tap, &mut a, 21.0, |_| 0.0);
        feed(&tap, &mut a, 6.0, |t| song(t, 141.0, 311.0, 1.0));
        let looks = a.looks.take().expect("looks kept");
        let mind = a.mind.as_mut().expect("a mind");
        let (mut gate, mut shown, mut again) = (Gate::new(), Vec::new(), 0);
        for look in &looks {
            let (begins_again, through) = gate.pass(look);
            again += begins_again as usize;
            if through {
                shown.push(*look);
            }
        }
        assert_eq!((again, mind.begun_again), (1, 1));
        let seen = mind.shown.take().expect("what it was shown");
        assert!(
            looks.len() - shown.len() >= 3 * 20,
            "{} of {} shown",
            shown.len(),
            looks.len()
        );
        assert!(
            shown.starts_with(&seen),
            "the mind was shown other looks than the gate lets through"
        );
        // (All but the last, whose turn has not come yet: `hear_look`.)
        assert!(shown.len() - seen.len() <= 1);
    }

    #[test]
    fn the_nets_take_turns_after_a_look() {
        // Heard hop by hop: how many hops after the look each of them has its
        // say.
        let tap = Tap::new();
        let mut a = Analysis::new().mindful();
        a.looks = Some(Vec::new());
        a.mind.as_mut().expect("a mind").shown = Some(Vec::new());
        let came = |a: &Analysis| a.looks.as_ref().map_or(0, Vec::len);
        let shown = |a: &Analysis| a.mind().and_then(|mind| mind.shown.as_ref()).map_or(0, Vec::len);
        let (mut turns, mut since) = (std::collections::BTreeSet::new(), 0);
        for hop in 0..400 {
            let (looks, looked) = (came(&a), shown(&a));
            let (chords, who) = (a.chord_answer.clone(), a.who_kinds);
            let piece: Vec<f32> = (0..240)
                .map(|i| song((hop * 240 + i) as f32 / 48_000.0, 100.0, 220.0, 0.0))
                .collect();
            tap.push_interleaved(&piece, 1);
            a.update(Some(&tap), PACE as f32);
            since = if came(&a) > looks { 0 } else { since + 1 };
            for (net, spoke) in [
                ("pulse", a.said_for == 0.0),
                ("chords", a.chord_answer != chords),
                ("form", a.form_said.is_some()),
                ("who", a.who_kinds != who),
                ("mind", shown(&a) > looked),
            ] {
                if spoke {
                    turns.insert((since, net));
                }
            }
        }
        let turns: Vec<_> = turns.into_iter().collect();
        assert_eq!(
            turns,
            [(0, "pulse"), (2, "chords"), (2, "form"), (4, "who"), (6, "mind")]
        );
    }

    #[test]
    fn a_break_is_no_other_song() {
        // The drums fall silent and what is left plays three against the
        // beat's four, which alone would be counted as another tempo: the
        // grid keeps the beat the drums settled, and it is the same song.
        let bpm = 124.0;
        let tap = Tap::new();
        let mut a = Analysis::new();
        feed(&tap, &mut a, 16.0, |t| backbeat(t, bpm));
        let (songs, bars) = (a.form.songs, a.grid.bars);
        feed(&tap, &mut a, 60.0 / bpm * 16.0, |t| ticks(t, bpm, 0.75));
        assert_eq!(a.grid.begun(), 0);
        assert!(
            (a.grid.tempo - bpm).abs() < bpm * 0.015,
            "in the break, {}",
            a.grid.tempo
        );
        feed(&tap, &mut a, 60.0 / bpm * 8.0, |t| backbeat(t, bpm));
        assert_eq!(a.form.songs, songs);
        assert!(
            (a.grid.tempo - bpm).abs() < bpm * 0.015,
            "after the break, {}",
            a.grid.tempo
        );
        // (Six bars on, to the beat.)
        assert!(
            (a.grid.bars - bars - 6.0).abs() < 0.01,
            "{} bars on",
            a.grid.bars - bars
        );
    }

    #[test]
    fn a_part_told_by_the_song_heard_through_is_one_the_form_goes_on_in() {
        // (A file heard through before tells its parts as that hearing
        // numbered them, which may be past the parts heard here. The form
        // goes on in such a part, told it every frame as the app tells it,
        // and after it is told no more.)
        let tap = Tap::new();
        let mut a = Analysis::new();
        let fps = 60.0f32;
        let mut played = 0usize;
        for frame in 0..(30.0 * fps) as usize {
            let until = ((frame + 1) as f64 * 48_000.0 / fps as f64).round() as usize;
            let chunk: Vec<f32> = (played..until).map(|i| backbeat(i as f32 / 48_000.0, 120.0)).collect();
            played = until;
            tap.push_interleaved(&chunk, 1);
            a.update(Some(&tap), 1.0 / fps);
            // The song says: its sixth part, from 5 s in until 20 s.
            let t = until as f64 / 48_000.0;
            let told = (5.0..20.0).contains(&t);
            a.follow(told.then_some(Known {
                time: grid::Known {
                    beats: t * 2.0,
                    period: 0.5,
                    lock: 0.9,
                    hold: 0.9,
                    meter: 4,
                    first: 0,
                },
                part: 5,
                changes: 5.0,
                age: (t - 5.0) as f32,
                part_for: (t - 5.0) as f32,
                next_in: AGE_CAP,
                kind: None,
                drops: 0.0,
                drop_age: AGE_CAP,
                drop_in: AGE_CAP,
            }));
            if told {
                assert_eq!(a.form.part, 5, "at {t:.2} s");
            }
        }
    }

    #[test]
    fn a_waltz_is_counted_in_threes() {
        for bpm in [90.0, 150.0] {
            let tap = Tap::new();
            let mut a = Analysis::new();
            feed(&tap, &mut a, 24.0, |t| waltz(t, bpm));
            assert_eq!(a.grid.meter(), 3, "{bpm} bpm");
            assert!(
                (a.grid.tempo - bpm).abs() < bpm * 0.015,
                "{bpm} bpm heard as {}",
                a.grid.tempo
            );
            // Twenty-four seconds in, as far through the bar as the music.
            let bars = 24.0 / (180.0 / bpm);
            assert!(
                around(a.grid.bar, bars) < 0.06,
                "{bpm} bpm: bar at {} not {}",
                a.grid.bar,
                bars.fract()
            );
        }
        // And music in four is not.
        let tap = Tap::new();
        let mut a = Analysis::new();
        feed(&tap, &mut a, 24.0, |t| backbeat(t, 120.0));
        assert_eq!(a.grid.meter(), 4);
    }

    #[test]
    fn silence_loosens_the_grid() {
        let tap = Tap::new();
        let mut a = Analysis::new();
        feed(&tap, &mut a, 12.0, |t| backbeat(t, 120.0));
        assert!(a.grid.lock > 0.5);
        let beats = a.grid.bars;
        for _ in 0..300 {
            a.update(None, 1.0 / 60.0);
        }
        assert!(a.grid.lock < 0.1, "lock {}", a.grid.lock);
        // The clock runs on.
        assert!(a.grid.bars > beats);
    }

    #[test]
    fn a_hitch_and_a_silence_tell_on_the_count_held() {
        let tap = Tap::new();
        let mut a = Analysis::new();
        feed(&tap, &mut a, 12.0, |t| 0.6 * backbeat(t, 120.0));
        assert!(a.grid.in_step(), "hold {}", a.grid.hold);
        // A hitch that all of the music is caught up with after: held as
        // firmly. And one that some of it went by unheard in: less so.
        let held = a.grid.hold;
        let mut at = 12 * 48_000;
        let mut hitch = |a: &mut Analysis, long: usize| {
            let missed: Vec<f32> = (at..at + long)
                .map(|i| 0.6 * backbeat(i as f32 / 48_000.0, 120.0))
                .collect();
            at += long;
            tap.push_interleaved(&missed, 1);
            a.update(Some(&tap), 0.1);
        };
        hitch(&mut a, 24_000);
        hitch(&mut a, 800);
        assert_eq!(a.read_to, tap.written());
        assert!(a.grid.hold > 0.95 * held, "{} after {held}", a.grid.hold);
        hitch(&mut a, 96_000);
        assert!(a.grid.hold < 0.95 * held, "{} after {held}", a.grid.hold);
        // And a silence lets go of it.
        for _ in 0..70 {
            a.update(None, 1.0 / 60.0);
        }
        assert!(!a.grid.in_step(), "hold {}", a.grid.hold);
        assert!(a.grid.hold < 0.01, "hold {}", a.grid.hold);
    }

    /// The demo track's chords, every two bars: Am9, Fmaj9, Cmaj7, Gadd9,
    /// which are A minor, F, C and G with notes added (the bass decides
    /// which of the triads in each they are).
    #[test]
    fn the_demo_tracks_chords_are_heard() {
        let bar = 4.0 * 60.0 / 124.0;
        let names = ["Am", "F", "C", "G"];
        let (mut right, mut asked) = (0, 0);
        let mut wrong = Vec::new();
        demo(None, 60.0, 60.0, |frame, a| {
            let t = (frame + 1) as f32 / 60.0;
            let bars = t / bar;
            // Well into each pair of bars, once the bass is playing.
            if t > 9.0 && bars % 2.0 > 1.0 && bars % 2.0 < 1.9 {
                asked += 1;
                let want = names[(bars / 2.0) as usize % 4];
                if a.chords.chord.name() == want {
                    right += 1;
                } else {
                    wrong.push(format!("{t:.1}s: {} for {want}", a.chords.chord.name()));
                }
            }
        });
        assert!(
            right * 10 >= asked * 9,
            "{right} of {asked}: {:?}",
            &wrong[..wrong.len().min(12)]
        );
    }

    /// How long after the demo track's chords change the change is heard.
    ///   cargo test --release chord_change_delay -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement, not a check"]
    fn chord_change_delay() {
        let bar = 4.0 * 60.0 / 124.0;
        let mut was = None;
        let mut late = Vec::new();
        demo(None, 100.0, 60.0, |frame, a| {
            let t = (frame + 1) as f32 / 60.0;
            let chord = a.chords.chord;
            if was.is_some_and(|w| w != chord) && t > 8.0 {
                // The change it belongs to: the last start of a pair of bars.
                let start = (t / (2.0 * bar)).floor() * 2.0 * bar;
                late.push(t - start);
                println!("{t:6.2}: {} ({:.3} s after the change)", chord.name(), t - start);
            }
            was = Some(chord);
        });
        late.sort_by(f32::total_cmp);
        println!("median {:.3} s", late[late.len() / 2]);
    }

    #[test]
    fn stereo_puts_each_sound_where_it_was_panned() {
        let tap = Tap::new();
        let mut a = Analysis::new();
        let x = |hz: f32| (bin_of(hz) as f32 + 0.5) / BINS as f32;
        // 220 Hz hard left, 1760 Hz a third of the way to the right, 5 kHz
        // in the middle.
        let gain = |pan: f32| {
            let th = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
            (th.cos(), th.sin())
        };
        let mut played = 0usize;
        for frame in 0..120 {
            let until = (frame + 1) * 800;
            let mut chunk = Vec::new();
            for i in played..until {
                let t = i as f32 / 48_000.0;
                let mut lr = (0.0, 0.0);
                for (hz, pan) in [(220.0, -1.0), (1760.0, 0.33), (5000.0, 0.0)] {
                    let (gl, gr) = gain(pan);
                    let s = 0.3 * (TAU * hz * t).sin();
                    lr = (lr.0 + s * gl, lr.1 + s * gr);
                }
                chunk.extend([lr.0, lr.1]);
            }
            played = until;
            tap.push_interleaved(&chunk, 2);
            a.update(Some(&tap), 1.0 / 60.0);
        }
        let pan_at = |hz: f32| a.tex[BINS * 5 + (x(hz) * BINS as f32) as usize] as f32 / 255.0 * 2.0 - 1.0;
        let focus_at = |hz: f32| a.tex[BINS * 6 + (x(hz) * BINS as f32) as usize] as f32 / 255.0;
        assert!(pan_at(220.0) < -0.9, "220 Hz at {}", pan_at(220.0));
        assert!((pan_at(1760.0) - 0.33).abs() < 0.08, "1760 Hz at {}", pan_at(1760.0));
        assert!(pan_at(5000.0).abs() < 0.05, "5 kHz at {}", pan_at(5000.0));
        for hz in [220.0, 1760.0, 5000.0] {
            assert!(focus_at(hz) > 0.9, "{hz} Hz focus {}", focus_at(hz));
        }
        assert!(a.stereo > 0.9);
        assert!(a.balance < -0.1, "balance {}", a.balance);

        // A mono source has no stereo image at all.
        let tap = Tap::new();
        let mut a = Analysis::new();
        feed(&tap, &mut a, 2.0, |t| 0.3 * (TAU * 440.0 * t).sin());
        assert!(a.stereo < 0.1, "stereo {}", a.stereo);
        let pan = a.tex[BINS * 5 + (x(440.0) * BINS as f32) as usize] as f32 / 255.0 * 2.0 - 1.0;
        assert!(pan.abs() < 0.05, "mono 440 Hz at {pan}");

        // And nothing is left of any some seconds into a silence.
        let rest = |a: &Analysis| a.left.iter().chain(&a.right).any(|&e| e != 0.0);
        assert!(rest(&a) && a.fading);
        feed(&tap, &mut a, 10.0, |_| 0.0);
        assert!(!rest(&a) && !a.fading);
    }

    /// The same at another rate, such as a headset's.
    fn feed_rate(tap: &Tap, analysis: &mut Analysis, rate: u32, seconds: f32, f: impl Fn(f32) -> f32) {
        tap.set_rate(rate);
        let frame = rate as usize / 100;
        for hop in 0..(seconds * 100.0) as usize {
            let at = |i: usize| (hop * frame + i) as f32 / rate as f32;
            let chunk: Vec<f32> = (0..frame).map(|i| f(at(i))).collect();
            tap.push_interleaved(&chunk, 1);
            analysis.update(Some(tap), 0.01);
        }
    }

    /// A device that adds a trace of a constant offset to its silence comes
    /// to rest all the same.
    #[test]
    fn an_offset_is_no_sound_at_any_rate() {
        for rate in [8_000, 16_000, 24_000, 44_100, 48_000] {
            let (tap, mut a) = (Tap::new(), Analysis::new());
            feed_rate(&tap, &mut a, rate, 8.0, |_| 0.003);
            assert!(a.idle > 0.9, "at {rate} Hz idle is {}", a.idle);
        }
    }

    /// The level follows what sounds as soon at a headset's rates as it
    /// does at others, or nearly.
    #[test]
    fn the_level_is_in_time_at_a_headsets_rates() {
        for (rate, most) in [(8_000, 0.3), (16_000, 0.17), (48_000, 0.15)] {
            let (tap, mut a) = (Tap::new(), Analysis::new());
            let tone = |loud: f32| move |t: f32| loud * (TAU * 440.0 * t).sin();
            feed_rate(&tap, &mut a, rate, 6.0, tone(0.02));
            let before = a.level;
            let mut levels = Vec::new();
            for _ in 0..200 {
                feed_rate(&tap, &mut a, rate, 0.01, tone(0.5));
                levels.push(a.level);
            }
            let half = 0.5 * (before + levels[levels.len() - 1]);
            let after = (levels.iter().position(|&l| l >= half).unwrap() + 1) as f32 * 0.01;
            assert!(after <= most, "at {rate} Hz it is half way there after {after} s");
        }
    }

    #[test]
    fn silence_falls_back_to_the_ambient_animation() {
        let mut a = Analysis::new();
        for _ in 0..240 {
            a.update(None, 1.0 / 60.0);
        }
        assert!(a.idle > 0.9);
        assert!(a.tex[..BINS].iter().any(|&v| v > 20));
        assert_eq!(a.beat.count, 0.0);
        assert_eq!(a.beat.ages, [AGE_CAP; 4]);
        // The idle animation gives the new signals something to do as well.
        assert!(a.chroma.iter().any(|&c| c > 0.3), "chroma {:?}", a.chroma);
        assert!(a.tonal > 0.3, "tonal {}", a.tonal);
        assert!((0.2..0.6).contains(&a.centroid), "centroid {}", a.centroid);
    }
}
