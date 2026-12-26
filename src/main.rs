//! buttercandy: a music visualizer.
//!
//! Copyright (C) 2026 Parker Loflin. Free software under the GNU Affero
//! General Public License, version 3: see LICENSE.
//! SPDX-License-Identifier: AGPL-3.0-only

// Release builds are a GUI app: no console window on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// Drawing calls take a rectangle, a few metrics and a couple of colors;
// bundling those into structs would only obscure the call sites.
#![allow(clippy::too_many_arguments)]

mod app;
mod audio;
mod colors;
mod crew;
#[cfg(target_os = "linux")]
mod desktop;
mod dmg;
mod family;
mod gfx;
mod library;
mod palette;
mod settings;
mod shot;
mod stage;
mod support;
mod ui;
mod update;

use std::io::Write;
use std::path::PathBuf;

use ui::panels::Panel;

const USAGE: &str = "\
buttercandy [options] [files or folders...]

  --preset <id>        start on a preset: a liquidic one (suminagashi,
                       light-show, ink-drop, watercolor), a fractal
                       (jawbreaker, gumball, gingerbread, lollipop, humbug,
                       rock-candy, pearl), a diagram (groove, tonnetz,
                       loom, soundstage, refrain), a collaboration (duel)
                       or a classic (skyline, corona, wormhole, synthgrid,
                       ribbon, kaleido, sprinkles, gumdrop, sugarplum,
                       cats-eye)
  --palette <id>       start with a palette: buttercandy, aurora, synthwave,
                       ember, lagoon, sherbet, toxic, noir, bubblegum, citrus,
                       peppermint, caramel, jellybean, moonlight, frost,
                       inferno, filament, woodblock, peacock, dusk, ametrine,
                       reef, verdigris, cathedral, starlight, giverny,
                       marigold, peony, orchid, rouge
  --extend <0..1>      how far the colors may go from the palette's own: 0 for
                       those alone, 1 for all that still go with them (default
                       0.5; the slider in the palette picker)
  --system             visualize system audio (what happens by default)
  --demo               start the built-in demo track instead
  --mic                start visualizing the default input device instead
  --idle               start with nothing playing, on the landing screen
  --volume <0..1>      playback volume
  --reactivity <0..1>  how hard the visuals react to the music (the - and =
                       keys change it while running)
  --target-fps <n>     hold the picture to n frames a second; 0, or a rate
                       the display is too slow for, leaves the pace to the
                       display
  --fullscreen         start fullscreen
  --version            print the version, and exit
  --license            print the license and the third-party notices, and exit
  --update             check for a newer release now, install it if this
                       copy updates itself, and exit (a release build also
                       checks every few hours while it runs; Settings turns
                       that off)
  --exit-after <secs>  quit after a while (for smoke tests)
  --window-shot <png>  with --exit-after: save the last frame the window
                       presented, interface included

Headless rendering (no window, no audio device):
  --shot <file.png>    render the demo track offscreen and save one frame
  --size <WxH>         image size (default 1600x900)
  --scale <factor>     interface scale factor (default 1)
  --seconds <n>        seconds to render before the capture (default 4)
  --skip <n>           seconds of music to skip first (default 12)
  --ui <state>         interface to draw: none, hero, demo, system, player,
                       queue, palette, settings, genres, help, drop, key,
                       about, ear (default none)
  --mouse <x,y>        pointer position, in logical pixels
  --place <panel=x,y>  open a panel with its top left corner at this point,
                       as if it had been dragged there: key, ear, about,
                       queue or help. Can be given for several, the last one
                       on top; with --ui none, the first three are drawn
                       alone, as they are once the rest has faded, and the
                       other two with the controls
  --toast <text>       show a toast
  --oldest             draw the interface as on the oldest system buttercandy
                       runs on, with what that system lacks dimmed
  --silent             render without audio (the idle animation)
  --track <file>       render to this sound file instead of the demo track,
                       from its start (so --skip counts from there)
  --hear <how>         how the music is heard: ahead (the default, as shots
                       always have: as the app plays the demo track, with its
                       hits known a moment ahead, but with no song said to
                       begin unless the ear readout is drawn), demo (exactly as
                       the app plays the demo track), file (as the app plays a
                       file, which it hears through beside it, learning its
                       beat and then, at its end, its parts, and knows no
                       further than its end, after which a shot plays silence;
                       the demo track is played as a file of whole passes of
                       its sections), live (as the app hears system audio:
                       nothing known ahead, a new song told by ear, and nothing
                       at all where the music's player would have stopped:
                       where it is exactly silent for a second and a half or
                       more) or mic (as live, but every silence comes, as from
                       a microphone); every frame is given its music at once
  --survey-speed <x>   how many times faster than it plays --hear file hears
                       the file through (default 20, about the app's pace on
                       a slow computer; done: all of it before it plays)
  --warm               let the presets that have a driver hear the music
                       skipped before the capture too (without it, they
                       start hearing at the first frame drawn; Marcus's Duel
                       and Refrain always hear it in the app); the drivers
                       only, not the picture's clock or what a preset's
                       picture keeps from frame to frame
  --trace <file.tsv>   write down what the ear believes as the music plays,
                       a row every --trace-every seconds of it, from its
                       start (the skipped music included): the readout's
                       values, what is sensed beyond the beat, the notes and
                       the form, and the driver's own numbers where the
                       preset has one; with several takes, one file each
  --trace-every <secs> time between the rows of --trace (default 0.05; 0 for
                       every frame, as --sense wants a trace to play back)
  --unknowing          sense nothing of the music beyond its beat, its notes
                       and its form (to see what a preset shows without)
  --sense <file.tsv>   take what is sensed beyond the beat, the notes and
                       the form from a --trace written before, row by row as
                       the music's time comes to each, instead of sensing
                       it; or from a table made up like one: a column t, in
                       seconds, one for each value it gives (the rest stay
                       unknown), and knows, the bits of those that are known,
                       for the drivers that ask; what the ear would never
                       give is refused
  --preset-file <wgsl> render this preset file instead of the built-in preset
                       of the same name (or the one given with --preset);
                       a compile error is printed and exits non-zero
  --sheet <COLSxROWS>  save a contact sheet of successive frames instead of
                       one, each --size, so a single image shows motion
  --every <secs>       time between the frames of a sheet (default 0.8)
  --fps <n>            frame rate to simulate (default 60): the picture should
                       not depend on it
  --motion             also measure how much the picture changes from frame
                       to frame over the --seconds before the capture
  --sheet palettes     a sheet of the same moment in every palette
  --sheet sets         a sheet of the same moment in twelve of the sets of
                       colors made from the palette (each part of a song wears
                       one of its own)
  --set <n>            wear the n-th of those sets (default 1)
  --sheet presets      a sheet of the same moment in every preset of the
                       chosen preset's genre
  --solo <voice>       play only one voice of the demo track: kick, snare,
                       hats, bass or tune
  --sheet voices       a sheet with one column per voice, each playing alone,
                       and four moments --every apart down each column
  --logo-sheet <png>   save the logo at every size it is used, and exit
  --icon <png>         save the app icon, a square as wide as the smaller
                       side of --size, and exit
  --tile               with --icon, put it on the rounded tile macOS expects
                       (packaging builds the macOS icon this way)
  --dmg-background <png>
                       save the picture behind the macOS disk image's
                       window, at --scale pixels per point, and exit
                       (packaging builds it this way)

Linux:
  --install-desktop    add buttercandy to the applications menu, with its
                       icon (without this the dock shows a generic one)
  --uninstall-desktop  remove it again
";

#[derive(Clone)]
pub struct Opts {
    // Windowed.
    pub files: Vec<PathBuf>,
    pub preset_arg: Option<String>,
    pub palette_arg: Option<String>,
    pub source: Option<String>,
    pub volume: Option<f32>,
    pub reactivity: Option<f32>,
    /// How far the colors may go from the palette's own.
    pub extend: Option<f32>,
    pub target_fps: Option<u32>,
    pub fullscreen: bool,
    pub exit_after: Option<f32>,
    pub window_shot: Option<String>,
    // Headless.
    pub shot: Option<String>,
    pub preset: String,
    pub palette: String,
    pub size: (u32, u32),
    pub scale: f32,
    pub seconds: f32,
    pub skip: f32,
    pub ui: String,
    pub mouse: Option<(f32, f32)>,
    /// The panels to open, each with its top left corner at a point.
    pub places: Vec<(Panel, (f32, f32))>,
    pub toast: String,
    /// Pose the interface as the oldest supported system draws it.
    pub oldest: bool,
    pub silent: bool,
    pub preset_file: Option<String>,
    pub sheet: Option<shot::Sheet>,
    /// Which of the palette's sets of colors to begin with.
    pub set: u64,
    pub every: f32,
    pub fps: f32,
    pub motion: bool,
    pub solo: Option<usize>,
    /// Render to this sound file instead of the demo track.
    pub track: Option<String>,
    /// How the music is heard: as the demo track, a file, system audio or a
    /// microphone; and how many times faster than it plays a file is heard
    /// through beside it (infinite: before it plays).
    pub hear: shot::Hear,
    pub survey_speed: f32,
    /// Drivers hear the music skipped before the capture too.
    pub warm: bool,
    /// Sense nothing beyond the beat, the notes and the form; or take what
    /// is sensed from this trace, or a table made up like one, instead.
    pub unknowing: bool,
    pub sense: Option<String>,
    /// Write what the ear believes here, a row every `trace_every` seconds
    /// of music.
    pub trace: Option<String>,
    pub trace_every: f32,
    pub logo_sheet: Option<String>,
    /// Save the app icon here, and exit.
    pub icon: Option<String>,
    /// Draw that icon on the macOS tile.
    pub tile: bool,
    /// Save the disk image's background here, and exit.
    pub dmg_background: Option<String>,
    /// Install (`true`) or remove (`false`) the launcher entry, and exit.
    pub desktop_entry: Option<bool>,
    /// Check for a newer release, install it, and exit.
    pub update_now: bool,
}

fn pair<T: std::str::FromStr>(s: &str, sep: char) -> Option<(T, T)> {
    let (a, b) = s.split_once(sep)?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

fn parse() -> Result<Opts, String> {
    let mut o = Opts {
        files: Vec::new(),
        preset_arg: None,
        palette_arg: None,
        source: None,
        volume: None,
        reactivity: None,
        extend: None,
        target_fps: None,
        fullscreen: false,
        exit_after: None,
        window_shot: None,
        shot: None,
        preset: "suminagashi".into(),
        palette: "buttercandy".into(),
        size: (1600, 900),
        scale: 1.0,
        seconds: 4.0,
        skip: 12.0,
        ui: "none".into(),
        mouse: None,
        places: Vec::new(),
        toast: String::new(),
        oldest: false,
        silent: false,
        preset_file: None,
        sheet: None,
        set: 1,
        every: 0.8,
        fps: 60.0,
        motion: false,
        solo: None,
        track: None,
        hear: shot::Hear::Ahead,
        survey_speed: shot::SURVEY_SPEED,
        warm: false,
        unknowing: false,
        sense: None,
        trace: None,
        trace_every: 0.05,
        logo_sheet: None,
        icon: None,
        tile: false,
        dmg_background: None,
        desktop_entry: None,
        update_now: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
        let number = |name: &str, v: String| v.parse::<f32>().map_err(|_| format!("{name}: '{v}' is not a number"));
        match arg.as_str() {
            "-h" | "--help" => return Err(USAGE.into()),
            "-V" | "--version" => {
                // A release build is stamped with its release's version.
                println!("buttercandy {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--license" => {
                // The notices the adapted code asks for go wherever the
                // program does, the bare Windows download included.
                let text = concat!(include_str!("../THIRD-PARTY.md"), "\n", include_str!("../LICENSE"));
                let mut out = std::io::stdout().lock();
                // A pager that quits early is not an error.
                let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
                std::process::exit(0);
            }
            "--preset" => {
                let v = value("--preset")?;
                o.preset = v.clone();
                o.preset_arg = Some(v);
            }
            "--palette" => {
                let v = value("--palette")?;
                o.palette = v.clone();
                o.palette_arg = Some(v);
            }
            "--demo" => o.source = Some("demo".into()),
            "--system" => o.source = Some("system".into()),
            "--mic" => o.source = Some("mic".into()),
            "--idle" => o.source = Some("idle".into()),
            "--volume" => o.volume = Some(number("--volume", value("--volume")?)?),
            "--reactivity" => o.reactivity = Some(number("--reactivity", value("--reactivity")?)?.clamp(0.0, 1.0)),
            "--extend" => o.extend = Some(number("--extend", value("--extend")?)?.clamp(0.0, 1.0)),
            "--target-fps" => o.target_fps = Some(number("--target-fps", value("--target-fps")?)?.max(0.0) as u32),
            "--fullscreen" => o.fullscreen = true,
            "--exit-after" => o.exit_after = Some(number("--exit-after", value("--exit-after")?)?),
            "--window-shot" => o.window_shot = Some(value("--window-shot")?),
            "--shot" => o.shot = Some(value("--shot")?),
            "--size" => o.size = pair(&value("--size")?, 'x').ok_or("--size expects WIDTHxHEIGHT")?,
            "--scale" => o.scale = number("--scale", value("--scale")?)?,
            "--seconds" => o.seconds = number("--seconds", value("--seconds")?)?,
            "--skip" => o.skip = number("--skip", value("--skip")?)?,
            "--ui" => o.ui = value("--ui")?,
            "--mouse" => o.mouse = Some(pair(&value("--mouse")?, ',').ok_or("--mouse expects X,Y")?),
            "--place" => {
                let v = value("--place")?;
                let place = v
                    .split_once('=')
                    .and_then(|(panel, at)| Some((Panel::named(panel)?, pair(at, ',')?)));
                let names = Panel::ALL.map(Panel::name).join(", ");
                o.places
                    .push(place.ok_or(format!("--place expects PANEL=X,Y, with PANEL one of {names}"))?);
            }
            "--toast" => o.toast = value("--toast")?,
            "--oldest" => o.oldest = true,
            "--silent" => o.silent = true,
            "--preset-file" => o.preset_file = Some(value("--preset-file")?),
            "--sheet" => {
                o.sheet = Some(match value("--sheet")?.as_str() {
                    "palettes" => shot::Sheet::Palettes,
                    "presets" => shot::Sheet::Presets,
                    "voices" => shot::Sheet::Voices,
                    "sets" => shot::Sheet::Sets,
                    grid => {
                        let (cols, rows) = pair(grid, 'x')
                            .ok_or("--sheet expects COLSxROWS, 'palettes', 'sets', 'presets' or 'voices'")?;
                        shot::Sheet::Times { cols, rows }
                    }
                })
            }
            "--set" => o.set = number("--set", value("--set")?)?.max(1.0) as u64,
            "--every" => o.every = number("--every", value("--every")?)?,
            "--fps" => o.fps = number("--fps", value("--fps")?)?,
            "--motion" => o.motion = true,
            "--solo" => {
                let v = value("--solo")?;
                let voice = shot::VOICES.iter().position(|name| *name == v);
                o.solo = Some(voice.ok_or(format!("--solo: '{v}' is not one of {}", shot::VOICES.join(", ")))?);
            }
            "--track" => o.track = Some(value("--track")?),
            "--hear" => {
                let v = value("--hear")?;
                let how = shot::Hear::named(&v);
                o.hear = how.ok_or(format!("--hear: '{v}' is not one of {}", shot::Hear::NAMES.join(", ")))?;
            }
            "--survey-speed" => {
                let v = value("--survey-speed")?;
                o.survey_speed = match v.as_str() {
                    "done" => f32::INFINITY,
                    _ => number("--survey-speed", v)?,
                };
                if o.survey_speed.is_nan() || o.survey_speed <= 0.0 {
                    return Err("--survey-speed: must be above 0, or done".into());
                }
            }
            "--warm" => o.warm = true,
            "--unknowing" => o.unknowing = true,
            "--sense" => o.sense = Some(value("--sense")?),
            "--trace" => o.trace = Some(value("--trace")?),
            "--trace-every" => o.trace_every = number("--trace-every", value("--trace-every")?)?.max(0.0),
            "--logo-sheet" => o.logo_sheet = Some(value("--logo-sheet")?),
            "--icon" => o.icon = Some(value("--icon")?),
            "--tile" => o.tile = true,
            "--dmg-background" => o.dmg_background = Some(value("--dmg-background")?),
            "--install-desktop" => o.desktop_entry = Some(true),
            "--uninstall-desktop" => o.desktop_entry = Some(false),
            "--update" => o.update_now = true,
            flag if flag.starts_with("--") => return Err(format!("unknown option {flag}\n\n{USAGE}")),
            file => o.files.push(PathBuf::from(file)),
        }
    }
    Ok(o)
}

/// Release builds on Windows are GUI-subsystem programs with no console of
/// their own. When started from a terminal, borrow that terminal so `--help`,
/// errors and `--shot` output are still visible.
#[cfg(all(windows, not(debug_assertions)))]
fn attach_parent_console() {
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    // SAFETY: a plain Win32 call with no pointers; failure (no parent
    // console, or output already redirected) is harmless and ignored.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(all(windows, not(debug_assertions))))]
fn attach_parent_console() {}

#[cfg(target_os = "linux")]
fn desktop_entry(install: bool) -> Result<(), String> {
    if install {
        desktop::install()
    } else {
        desktop::uninstall()
    }
}

#[cfg(not(target_os = "linux"))]
fn desktop_entry(_install: bool) -> Result<(), String> {
    Err("--install-desktop is for Linux; other systems take the icon from the window".into())
}

/// Save the app icon as a square PNG, `side` pixels wide: the same drawing
/// the window and the Linux launcher entry use, on the macOS tile if `tile`.
/// The macOS bundle's icon is built from this, so it cannot drift from the
/// logo.
fn save_icon(path: &str, side: u32, tile: bool) -> Result<(), String> {
    if side == 0 {
        return Err("--icon needs a --size of at least 1x1".into());
    }
    let rgba = ui::logo::icon(side, tile);
    image::save_buffer(path, &rgba, side, side, image::ExtendedColorType::Rgba8).map_err(|e| format!("{path}: {e}"))
}

fn main() {
    attach_parent_console();
    // The PulseAudio client logs an error each time a stream is closed.
    let filter = "warn,buttercandy=info,pulseaudio::client::reactor=off";
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(filter)).init();
    let opts = match parse() {
        Ok(o) => o,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(2);
        }
    };
    let result = if opts.update_now {
        update::run_now()
    } else if let Some(install) = opts.desktop_entry {
        desktop_entry(install)
    } else if let Some(path) = opts.icon.clone() {
        save_icon(&path, opts.size.0.min(opts.size.1), opts.tile)
    } else if let Some(path) = opts.dmg_background.clone() {
        dmg::save_background(&path, opts.scale)
    } else if let Some(path) = opts.logo_sheet.clone() {
        shot::logo_sheet(&path)
    } else if let Some(path) = opts.shot.clone() {
        shot::run(&opts, &path)
    } else {
        app::run(opts)
    };
    if let Err(e) = result {
        eprintln!("buttercandy: {e}");
        std::process::exit(1);
    }
}
