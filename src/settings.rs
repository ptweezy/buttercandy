//! User preferences, persisted as JSON in the platform config directory.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::ui::panels::Places;

/// The slowest and fastest frame rates the picture can be held to.
pub const MIN_TARGET_FPS: u32 = 15;
pub const MAX_TARGET_FPS: u32 = 1000;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub preset: String,
    pub palette: String,
    /// How far the colors may go from the palette's own, 0 (not at all) to 1
    /// (as far as they still go with it).
    pub extend: f32,
    pub volume: f32,
    pub muted: bool,
    /// Gain applied to the analysis, on top of automatic gain control.
    pub sensitivity: f32,
    /// How hard the visuals react to the music, 0 (gentle) to 1 (every hit).
    pub reactivity: f32,
    /// Bloom amount.
    pub glow: f32,
    /// How frosted the interface's glass is: 0 is clear, 1 clouded and
    /// nearly opaque. Half way is each pane as it was designed.
    pub glass_frost: f32,
    /// Seconds between automatic preset changes; 0 disables cycling.
    pub auto_cycle: u32,
    /// Graphics quality: the internal render resolution as a fraction of
    /// the window's.
    pub render_scale: f32,
    /// Frames per second to hold the picture to. 0 sets no target, which
    /// leaves the pace to the display, as does a target the display is too
    /// slow for (see [`max_target_fps`]).
    pub target_fps: u32,
    pub show_fps: bool,
    /// Show the voices key: one lamp per thing the analyzer listens for.
    pub show_key: bool,
    /// Show the ear readout: what the app believes of the music, in words.
    pub show_ear: bool,
    /// Where the panels were dragged to. One that is not named here stands
    /// in its usual place.
    pub places: Places,
    /// Look for new releases now and then, and install them (src/update/).
    pub auto_update: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            preset: "suminagashi".into(),
            palette: "buttercandy".into(),
            extend: 0.5,
            volume: 0.8,
            muted: false,
            sensitivity: 1.0,
            reactivity: 0.5,
            glow: 0.7,
            glass_frost: 0.5,
            auto_cycle: 0,
            render_scale: 1.0,
            target_fps: 0,
            show_fps: false,
            show_key: false,
            show_ear: false,
            places: Places::default(),
            auto_update: true,
        }
    }
}

/// The fastest frame rate that can be held on a display refreshing at `hz`.
///
/// The display hands out one turn to draw per refresh, and a frame that is
/// ready a moment after its turn waits a whole refresh for the next. A timer
/// running only a little slower than the display keeps landing there, and
/// the picture falls well short of the target: asked for 230 on a 240 Hz
/// display it ran at 208, and asked for 239, at 180. So a target stops at
/// 85% of the display's rate, with frames at least 0.75 ms longer than the
/// display's; 200 on that display, and anything slower, is held exactly.
pub fn max_target_fps(hz: u32) -> u32 {
    let hz = hz.max(1);
    let by_share = hz * 85 / 100;
    let by_time = (1.0 / (1.0 / hz as f64 + 0.00075)) as u32;
    by_share.min(by_time).max(MIN_TARGET_FPS)
}

/// A frame rate target brought into range, leaving 0 (no target) alone.
pub fn clamp_target_fps(fps: u32) -> u32 {
    if fps == 0 {
        0
    } else {
        fps.clamp(MIN_TARGET_FPS, MAX_TARGET_FPS)
    }
}

fn path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("buttercandy").join("settings.json"))
}

impl Settings {
    pub fn load() -> Self {
        let loaded = path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok());
        let mut s = loaded.unwrap_or_default();
        s.extend = s.extend.clamp(0.0, 1.0);
        s.volume = s.volume.clamp(0.0, 1.0);
        s.sensitivity = s.sensitivity.clamp(0.25, 3.0);
        s.reactivity = s.reactivity.clamp(0.0, 1.0);
        s.glow = s.glow.clamp(0.0, 2.0);
        s.glass_frost = s.glass_frost.clamp(0.0, 1.0);
        s.render_scale = s.render_scale.clamp(0.25, 1.0);
        s.target_fps = clamp_target_fps(s.target_fps);
        s
    }

    pub fn save(&self) {
        let Some(path) = path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match serde_json::to_string_pretty(self) {
            Ok(json) => {
                if let Err(e) = std::fs::write(&path, json) {
                    log::warn!("could not save settings to {}: {e}", path.display());
                }
            }
            Err(e) => log::warn!("could not serialize settings: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::panels::{Panel, Place};

    #[test]
    fn targets_stop_short_of_the_display() {
        assert_eq!(max_target_fps(60), 51);
        assert_eq!(max_target_fps(144), 122);
        // Here it is the 0.75 ms that counts.
        assert_eq!(max_target_fps(240), 203);
        // Never below the slowest target there is.
        assert_eq!(max_target_fps(10), MIN_TARGET_FPS);
        assert_eq!(max_target_fps(0), MIN_TARGET_FPS);
    }

    #[test]
    fn no_target_stays_no_target() {
        assert_eq!(clamp_target_fps(0), 0);
        assert_eq!(clamp_target_fps(5), MIN_TARGET_FPS);
        assert_eq!(clamp_target_fps(60), 60);
        assert_eq!(clamp_target_fps(u32::MAX), MAX_TARGET_FPS);
    }

    /// A file written before the panels could be moved loads as it did then,
    /// and leaves them all in their usual places.
    #[test]
    fn an_older_file_still_loads() {
        let old = r#"{
            "preset": "corona", "palette": "ember", "volume": 0.35, "muted": true,
            "sensitivity": 1.5, "reactivity": 0.2, "glow": 1.1, "glass_frost": 0.9,
            "auto_cycle": 60, "render_scale": 0.75, "target_fps": 120,
            "show_fps": true, "show_key": true, "auto_update": false
        }"#;
        let s: Settings = serde_json::from_str(old).unwrap();
        assert_eq!((s.preset.as_str(), s.palette.as_str()), ("corona", "ember"));
        assert_eq!((s.volume, s.muted, s.sensitivity, s.reactivity), (0.35, true, 1.5, 0.2));
        assert_eq!((s.glow, s.glass_frost, s.render_scale), (1.1, 0.9, 0.75));
        assert_eq!((s.auto_cycle, s.target_fps), (60, 120));
        assert_eq!((s.show_fps, s.show_key, s.auto_update), (true, true, false));
        assert_eq!(s.places, Places::default());
        assert!(!s.show_ear);
        assert_eq!(s.extend, Settings::default().extend);
    }

    /// Nothing that is wrong with where a panel was put costs the settings
    /// beside it, or the other panels their places.
    #[test]
    fn a_place_that_makes_no_sense_is_left_out() {
        let good = r#"{"x": 1.0, "y": 2.0, "size": [96.0, 161.0], "window": [1280.0, 760.0]}"#;
        for bad in [
            "null",
            "[]",
            r#"{"x": 1.0, "y": 2.0}"#,
            r#"{"x": null, "y": 2.0, "size": [96.0, 161.0], "window": [1280.0, 760.0]}"#,
            r#"{"x": 1.0, "y": 2.0, "size": [96.0, 161.0, 1.0], "window": [1280.0, 760.0]}"#,
        ] {
            let file = format!(r#"{{"volume": 0.35, "places": {{"key": {bad}, "ear": {good}}}}}"#);
            let s: Settings = serde_json::from_str(&file).unwrap();
            assert_eq!(s.volume, 0.35, "{bad}");
            assert_eq!(s.places.of(Panel::Key), None, "{bad}");
            assert_eq!(
                s.places.of(Panel::Ear).map(|place| (place.x, place.y)),
                Some((1.0, 2.0))
            );
        }
        for places in ["null", "[1, 2]", "7"] {
            let s: Settings = serde_json::from_str(&format!(r#"{{"volume": 0.35, "places": {places}}}"#)).unwrap();
            assert_eq!((s.volume, s.places), (0.35, Places::default()), "{places}");
        }
    }

    #[test]
    fn where_the_panels_were_put_is_kept() {
        let place = Place {
            x: 612.5,
            y: 8.0,
            size: (96.0, 161.0),
            window: (1280.0, 760.0),
        };
        let mut s = Settings::default();
        s.places.set(Panel::Key, Some(place));
        s.places.set(Panel::Help, Some(Place { y: 40.0, ..place }));
        let again: Settings = serde_json::from_str(&serde_json::to_string_pretty(&s).unwrap()).unwrap();
        assert_eq!(again.places, s.places);
        assert_eq!(again.places.of(Panel::Key), Some(place));
        assert_eq!(again.places.of(Panel::Queue), None);
        // Put back, it is out of the file as well.
        s.places.set(Panel::Key, None);
        s.places.set(Panel::Help, None);
        assert_eq!(s.places, Places::default());
    }
}
