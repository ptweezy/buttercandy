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
    /// is not on screen stands still (unless its driver `listens`). The
    /// headless renderer's `--warm` calls it for the frames it skips before
    /// its capture too, as if the preset were drawn in them, and `resend`
    /// after each, since nothing was.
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

    /// The driver's own numbers, by name, for the headless renderer's
    /// `--trace` to write beside what the ear believes: what it made of the
    /// music by this frame. The same names every frame, in the same order.
    /// None, unless a driver has something worth following.
    fn trace(&self) -> Vec<(&'static str, f32)> {
        Vec::new()
    }
}

/// The driver of the preset called `id`, if it has one.
pub fn for_preset(id: &str) -> Option<Box<dyn Driver>> {
    match id {
        "cats-eye" => Some(Box::new(super::cats_eye::Trace::new())),
        "jawbreaker" => Some(Box::new(super::jawbreaker::Dive::new())),
        "lollipop" => Some(Box::new(super::lollipop::Swirl::new())),
        "humbug" => Some(Box::new(super::humbug::Fall::new())),
        "pearl" => Some(Box::new(super::pearl::Necklace::new())),
        "groove" => Some(Box::new(super::groove::Record::new())),
        "tonnetz" => Some(Box::new(super::tonnetz::Walk::new())),
        "loom" => Some(Box::new(super::loom::Threads::new())),
        "refrain" => Some(Box::new(super::refrain::Form::new())),
        "duel" => Some(Box::new(super::duel::Duel::new())),
        _ => None,
    }
}

/// Let the `drivers` (by preset: none where one has none) hear `dt` seconds
/// of the music in `analysis` of which nothing is drawn: those of the presets
/// `shown`, and every driver that listens. (`Renderer::hear`)
pub fn hear_undrawn(
    drivers: &mut [Option<Box<dyn Driver>>],
    shown: impl Fn(usize) -> bool,
    analysis: &Analysis,
    dt: f32,
) {
    for (preset, driver) in drivers.iter_mut().enumerate() {
        if let Some(driver) = driver
            && (shown(preset) || driver.listens())
        {
            driver.update(analysis, dt);
            // (Nothing was drawn, so what the preset's shader keeps has seen
            // none of this: it starts afresh when it is drawn.)
            if shown(preset) {
                driver.resend();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_heard_undrawn_is_drawn_afresh() {
        // Jawbreaker's shader keeps the picture from frame to frame, and its
        // driver says when that is no longer the one before (`uDrive[9].y`):
        // in the first frame of all, and no more while every frame is drawn.
        let a = Analysis::new();
        let dt = 1.0 / 60.0;
        let mut drivers = [for_preset("jawbreaker")];
        let drawn = |drivers: &mut [Option<Box<dyn Driver>>]| {
            let driver = drivers[0].as_mut().unwrap();
            driver.update(&a, dt);
            (driver.params()[9][1], driver.take_data().is_some())
        };
        assert_eq!(drawn(&mut drivers), (1.0, true));
        assert_eq!(drawn(&mut drivers).0, 0.0);
        // The shader has seen none of the frames its driver heard undrawn,
        // so the first drawn after them says so, with the table in full.
        for _ in 0..30 {
            hear_undrawn(&mut drivers, |_| true, &a, dt);
        }
        assert_eq!(drawn(&mut drivers), (1.0, true));
        assert_eq!(drawn(&mut drivers).0, 0.0);
    }
}
