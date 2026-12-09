//! Tonnetz's walk across the lattice of tones.
//!
//! In the Tonnetz (Euler drew the first one, in 1739) every pitch class is
//! a point of a lattice of triangles. A step to the right is a fifth up, a
//! step up and to the right a major third up, and so a step up and to the
//! left is a minor third down. Each triangle is then a triad, its corners
//! its three notes: the ones pointing up are major, the ones pointing down
//! minor, and two triangles that share an edge are two chords that share two
//! notes. A progression is a walk from triangle to triangle.
//!
//! Point (i, j) of the lattice is the pitch class 7i + 4j (mod 12) and sits
//! at (i + j/2, j √3/2) on the plane. Its up triangle is (i, j), (i+1, j),
//! (i, j+1): the major triad on 7i + 4j. Its down triangle is (i+1, j),
//! (i, j+1), (i+1, j+1): the minor triad on 7i + 4j + 4.
//!
//! The twelve pitch classes repeat across the lattice, so each chord is in
//! it many times over, and this driver decides which of them the walk is on:
//! at each change of chord it steps to the nearest triangle of the new chord.
//! A progression then traces a path that can be followed, and one that comes
//! back to where it began draws a closed loop. The view follows the walk;
//! when the walk has wandered far, everything is moved back by a period of
//! the lattice, which changes nothing that can be seen.

use std::collections::VecDeque;

use super::driver::{DATA_LEN, Driver, PARAMS};
use crate::audio::analysis::Analysis;
use crate::audio::harmony::Chord;

/// √3/2: the height of a row of the lattice.
const ROW: f64 = 0.866_025_403_784_438_6;
/// The most steps the shader is sent.
pub const STEPS: usize = 32;
/// How sure of a chord the detector must be for the walk to step to it, how
/// much tune there must be (on average over the last `TUNE_SECS`: a kick's
/// sweep through the low mids is a moment of tune, not a melody), and how
/// long the chord must have held: the harmony is the tune's, and the chords
/// the detector makes out of drums or a bass line alone are not walked (nor
/// the ones the analyzer dreams up in silence, for the idle animation).
const SURE: f32 = 0.3;
const TUNE: f32 = 0.08;
const TUNE_SECS: f64 = 0.4;
const HELD: f32 = 0.1;
/// How long the view takes to follow, in seconds.
const FOLLOW: f64 = 0.9;

/// A triangle of the lattice: its first corner, and whether it is the minor
/// one, pointing down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Triangle {
    i: i32,
    j: i32,
    minor: bool,
}

impl Triangle {
    /// Its middle, on the plane.
    fn center(self) -> [f64; 2] {
        let third = if self.minor { 2.0 / 3.0 } else { 1.0 / 3.0 };
        plane(self.i as f64 + third, self.j as f64 + third)
    }

    fn chord(self) -> Chord {
        let pc = (7 * self.i + 4 * self.j).rem_euclid(12);
        let root = if self.minor { (pc + 4) % 12 } else { pc };
        Chord {
            root: root as u8,
            minor: self.minor,
        }
    }

    /// The triangle of `chord` nearest the point `near` of the plane.
    fn nearest(chord: Chord, near: [f64; 2]) -> Triangle {
        let j0 = (near[1] / ROW).round() as i32;
        let i0 = (near[0] - near[1] / ROW / 2.0).round() as i32;
        let mut best = (
            f64::MAX,
            Triangle {
                i: 0,
                j: 0,
                minor: false,
            },
        );
        for j in j0 - 4..=j0 + 4 {
            for i in i0 - 5..=i0 + 5 {
                let t = Triangle {
                    i,
                    j,
                    minor: chord.minor,
                };
                if t.chord() == chord {
                    let c = t.center();
                    let d = (c[0] - near[0]).hypot(c[1] - near[1]);
                    if d < best.0 {
                        best = (d, t);
                    }
                }
            }
        }
        best.1
    }

    fn moved(self, di: i32, dj: i32) -> Triangle {
        Triangle {
            i: self.i + di,
            j: self.j + dj,
            minor: self.minor,
        }
    }
}

fn plane(i: f64, j: f64) -> [f64; 2] {
    [i + j / 2.0, j * ROW]
}

struct Step {
    at: [f64; 2],
    /// When it was taken, on `clock`, and how sure the detector was.
    when: f64,
    sure: f32,
}

pub struct Walk {
    /// The triangle the walk is on, and the one before, if it has begun.
    now: Option<Triangle>,
    before: Option<Triangle>,
    steps: VecDeque<Step>,
    view: [f64; 2],
    clock: f64,
    /// How much tune there has been lately.
    tune: f32,
    table: Vec<f32>,
    fresh: bool,
}

impl Default for Walk {
    fn default() -> Self {
        Self::new()
    }
}

impl Walk {
    pub fn new() -> Walk {
        Walk {
            now: None,
            before: None,
            steps: VecDeque::with_capacity(STEPS + 1),
            view: [0.0; 2],
            clock: 0.0,
            tune: 0.0,
            table: vec![0.0; DATA_LEN],
            fresh: true,
        }
    }

    fn step_to(&mut self, chord: Chord, sure: f32) {
        let from = self.now.map_or(self.view, Triangle::center);
        let to = Triangle::nearest(chord, from);
        if Some(to) == self.now {
            return;
        }
        self.before = self.now;
        self.now = Some(to);
        self.steps.push_back(Step {
            at: to.center(),
            when: self.clock,
            sure,
        });
        if self.steps.len() > STEPS {
            self.steps.pop_front();
        }
    }

    /// Move everything by whole periods of the lattice, so that the view is
    /// near the origin. (i, j) and (i, j) + (0, 3) are the same pitch class,
    /// as are (i, j) and (i, j) + (4, -1).
    fn recenter(&mut self) {
        // The view in the lattice's own coordinates, and the shift that
        // brings it nearest the origin: m times (4, -1), then n times (0, 3).
        let b = self.view[1] / ROW;
        let a = self.view[0] - b / 2.0;
        let m = -(a / 4.0).round() as i32;
        let n = -((b - m as f64) / 3.0).round() as i32;
        let (di, dj) = (4 * m, 3 * n - m);
        if di == 0 && dj == 0 {
            return;
        }
        let shift = plane(di as f64, dj as f64);
        let by = |p: &mut [f64; 2]| {
            p[0] += shift[0];
            p[1] += shift[1];
        };
        by(&mut self.view);
        for step in &mut self.steps {
            by(&mut step.at);
        }
        self.now = self.now.map(|t| t.moved(di, dj));
        self.before = self.before.map(|t| t.moved(di, dj));
    }
}

impl Driver for Walk {
    fn update(&mut self, analysis: &Analysis, dt: f32) {
        let dt = dt as f64;
        self.clock += dt;
        let chords = &analysis.chords;
        let heard = self.now.map(Triangle::chord);
        // (While the analyzer is idle, or coming out of it, its tune is part
        // dream.)
        let melody = if analysis.idle < 0.05 { analysis.melody } else { 0.0 };
        self.tune += (melody - self.tune) * (1.0 - (-dt / TUNE_SECS).exp()) as f32;
        if chords.sure > SURE && self.tune > TUNE && chords.held > HELD && heard != Some(chords.chord) {
            self.step_to(chords.chord, chords.sure);
        }
        if let Some(now) = self.now {
            let to = now.center();
            let ease = 1.0 - (-dt / FOLLOW).exp();
            self.view[0] += (to[0] - self.view[0]) * ease;
            self.view[1] += (to[1] - self.view[1]) * ease;
        }
        if self.view[0].abs().max(self.view[1].abs()) > 8.0 {
            self.recenter();
        }
        for (k, step) in self.steps.iter().rev().enumerate() {
            self.table[k * 4..k * 4 + 4].copy_from_slice(&[
                step.at[0] as f32,
                step.at[1] as f32,
                (self.clock - step.when) as f32,
                step.sure,
            ]);
        }
        self.fresh = true;
    }

    fn params(&self) -> [[f32; 4]; PARAMS] {
        let mut p = [[0.0; 4]; PARAMS];
        let since = self.steps.back().map_or(100.0, |s| self.clock - s.when) as f32;
        p[0] = [self.view[0] as f32, self.view[1] as f32, self.steps.len() as f32, since];
        // The triangles the walk is on and came from (-1000 for none).
        let tri = |t: Option<Triangle>| {
            t.map_or([-1000.0, -1000.0, 0.0, 0.0], |t| {
                [t.i as f32, t.j as f32, t.minor as u8 as f32, 0.0]
            })
        };
        p[1] = tri(self.now);
        p[2] = tri(self.before);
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

    fn chord(root: u8, minor: bool) -> Chord {
        Chord { root, minor }
    }

    #[test]
    fn triangles_are_the_triads_they_should_be() {
        let up = Triangle {
            i: 0,
            j: 0,
            minor: false,
        };
        assert_eq!(up.chord(), chord(0, false));
        let down = Triangle {
            i: 0,
            j: 0,
            minor: true,
        };
        assert_eq!(down.chord(), chord(4, true));
        // A step to the right is a fifth: G major.
        assert_eq!(up.moved(1, 0).chord(), chord(7, false));
    }

    /// Chords that share two notes are a step apart: C to A minor (R), C to
    /// E minor (L), C to C minor (P).
    #[test]
    fn neighboring_chords_are_neighbors() {
        let c = Triangle::nearest(chord(0, false), [0.0, 0.0]);
        for (root, minor) in [(9, true), (4, true), (0, true)] {
            let to = Triangle::nearest(chord(root, minor), c.center());
            let a = c.center();
            let b = to.center();
            let d = (a[0] - b[0]).hypot(a[1] - b[1]);
            assert!(d < 0.6, "{} is {d} from C", to.chord().name());
        }
    }

    #[test]
    fn recentering_changes_no_chord() {
        let mut walk = Walk::new();
        walk.view = [20.0, -13.0];
        walk.step_to(chord(9, true), 1.0);
        let before = walk.now.unwrap();
        walk.recenter();
        let after = walk.now.unwrap();
        assert_eq!(before.chord(), after.chord());
        assert!(walk.view[0].abs() < 4.0 && walk.view[1].abs() < 4.0, "{:?}", walk.view);
        let (a, v) = (after.center(), walk.view);
        let (b, w) = (before.center(), [20.0, -13.0]);
        assert!(((a[0] - v[0]) - (b[0] - w[0])).abs() < 1e-9);
        assert!(((a[1] - v[1]) - (b[1] - w[1])).abs() < 1e-9);
    }

    /// The demo track goes round A minor, F, C and G: the walk comes back
    /// to the triangles it has been on, and never wanders off.
    #[test]
    fn the_demo_progression_walks_a_loop() {
        let mut walk = Walk::new();
        let mut seen = Vec::new();
        demo(None, 60.0, 60.0, |_, a| {
            walk.update(a, 1.0 / 60.0);
            if let Some(t) = walk.now
                && !seen.contains(&t)
            {
                seen.push(t);
            }
        });
        let names: Vec<String> = seen.iter().map(|t| t.chord().name()).collect();
        assert!(seen.len() <= 6, "the walk went through {names:?}");
        for name in ["Am", "F", "C", "G"] {
            assert!(names.iter().any(|n| n == name), "{name} not in {names:?}");
        }
    }

    /// The drums alone have no harmony to follow: the walk stays put.
    #[test]
    fn the_drums_alone_take_no_steps() {
        for voice in 0..3 {
            let mut walk = Walk::new();
            let mut melody: f32 = 0.0;
            demo(Some(voice), 60.0, 60.0, |_, a| {
                walk.update(a, 1.0 / 60.0);
                melody = melody.max(a.melody);
            });
            let at: Vec<[f64; 2]> = walk.steps.iter().map(|s| s.at).collect();
            assert!(
                walk.steps.is_empty(),
                "voice {voice} (melody up to {melody}) walked to {at:?}"
            );
        }
    }
}
