//! CPU companions to presets.
//!
//! A preset is a fragment shader, and a fragment shader has 32-bit floats and
//! no memory of its own. A preset that needs more than that (64-bit
//! arithmetic, a path worked out ahead of time) has a driver: a piece of Rust
//! that runs once a frame, just before the preset is drawn, and hands the
//! shader forty numbers (`uDrive`) and a table (`driveData`). The
//! headless renderer runs drivers too, so a preset with one can be shot and
//! tested like any other.

use crate::audio::analysis::Analysis;

/// The table is a texture this many texels wide and high, four floats each.
pub const DATA_W: u32 = 1024;
pub const DATA_H: u32 = 16;
/// Floats in the whole table.
pub const DATA_LEN: usize = (DATA_W * DATA_H * 4) as usize;
/// `uDrive` is this many vec4s.
pub const PARAMS: usize = 10;

pub trait Driver {
    /// Advance by `dt` seconds of the music in `analysis`. Called once for
    /// every frame the preset is drawn in, and not otherwise: a preset that
    /// is not on screen stands still (unless its driver `listens`).
    fn update(&mut self, analysis: &Analysis, dt: f32);

    /// Whether the driver hears the music while its preset is off screen as
    /// well, and so is updated on every frame: for one that keeps the
    /// music's history, which gaps would make a lie of.
    fn listens(&self) -> bool {
        false
    }

    /// What the shader reads as `uDrive[0]` to `uDrive[9]` this frame.
    fn params(&self) -> [[f32; 4]; PARAMS];

    /// The whole table (`DATA_LEN` floats, row by row), if it has changed
    /// since it was last taken.
    fn take_data(&mut self) -> Option<&[f32]>;

    /// The preset is about to be drawn somewhere that has not seen it: the
    /// table is wanted again in full, and whatever state the shader kept is
    /// gone.
    fn resend(&mut self);

    /// Take a different path from the one every run starts on. The windowed
    /// app calls this once; headless runs do not, so they repeat exactly.
    fn shuffle(&mut self, _seed: u64) {}

    /// Whether the listener can move the preset's camera, with `explore`.
    fn explorable(&self) -> bool {
        false
    }

    /// The listener moved the camera: `drag` is how far the pointer moved
    /// while held over the picture (in window heights, right and down),
    /// `zoom` how far the wheel turned (lines, away from the listener
    /// positive), and `at` where the pointer is (from the middle of the
    /// window, in half its height, up positive).
    fn explore(&mut self, _drag: [f32; 2], _zoom: f32, _at: [f32; 2]) {}
}

/// The driver of the preset called `id`, if it has one.
pub fn for_preset(id: &str) -> Option<Box<dyn Driver>> {
    match id {
        "jawbreaker" => Some(Box::new(super::jawbreaker::Dive::new())),
        "lollipop" => Some(Box::new(super::lollipop::Swirl::new())),
        "humbug" => Some(Box::new(super::humbug::Fall::new())),
        "pearl" => Some(Box::new(super::pearl::Necklace::new())),
        "groove" => Some(Box::new(super::groove::Record::new())),
        "tonnetz" => Some(Box::new(super::tonnetz::Walk::new())),
        "loom" => Some(Box::new(super::loom::Threads::new())),
        "refrain" => Some(Box::new(super::refrain::Form::new())),
        "orchestrion" => Some(Box::new(super::orchestrion::Machine::new())),
        _ => None,
    }
}
