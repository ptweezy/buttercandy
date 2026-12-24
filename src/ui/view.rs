//! The buttercandy interface: everything drawn over the visualizer.
//!
//! [`View::build`] lays the whole thing out from a read-only [`Model`] each
//! frame and returns the [`Action`]s the user triggered.

use super::icons::Icon;
use super::logo::{self, Logo};
use super::panels::{Panel, Panels, Place, Places, Release};
use super::{
    Align, BOLD, CLEAR, Color, Glass, Hit, MEDIUM, Pointer, REGULAR, Rect, SEMIBOLD, Ui, alpha, hex, id, mix, white,
};
use crate::audio::Source;
use crate::audio::ear::{self, Ear};
use crate::audio::mind::WHO;
use crate::gfx::about;
use crate::gfx::presets::{self, GENRES, PRESETS};
use crate::palette::PALETTES;
use crate::settings::{MIN_TARGET_FPS, Settings, max_target_fps};
use crate::support::Support;

pub struct TrackRow {
    pub title: String,
    pub artist: String,
    pub duration: Option<f64>,
}

/// Everything the interface needs to know to draw one frame.
pub struct Model<'a> {
    pub source: Source,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub title: &'a str,
    pub subtitle: &'a str,
    pub has_art: bool,
    pub tracks: &'a [TrackRow],
    pub current: Option<usize>,
    pub preset: usize,
    pub palette: usize,
    /// Some of the colors in play, in sRGB, for the palette picker to show:
    /// `COLORS_SHOWN` of them while it is open.
    pub colors: &'a [[f32; 3]],
    pub settings: &'a Settings,
    pub fullscreen: bool,
    pub fps: f32,
    /// The display's refresh rate in Hz, where the system says what it is.
    pub display_hz: Option<u32>,
    /// Log-frequency spectrum, one byte per bin.
    pub spectrum: &'a [u8],
    pub beat: f32,
    /// How strongly each voice the analyzer listens for is sounding, 0..1:
    /// kick, snare, hats, bass line, tune.
    pub voices: [f32; 5],
    /// What the ear believes of the music, for the ear readout.
    pub ear: Ear,
    /// Files are being dragged over the window.
    pub dropping: bool,
    /// This build updates itself, so the settings offer to stop it.
    pub updates: bool,
    /// The version, and what the updater has done about a newer one.
    pub version_note: &'a str,
    /// Whether the settings offer to check for updates at once.
    pub update_check: UpdateCheck,
    /// What this system can do. What it cannot is drawn dimmed, with what
    /// it needs.
    pub support: Support,
    /// What the volume slider and the mute button show.
    pub volume: Loudness,
}

/// The volume the dock shows and sets. It is buttercandy's own for what it
/// plays itself. While it listens it plays nothing, and the volume is the
/// system's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loudness {
    /// 0..1, where the slider stands when not muted.
    pub level: f32,
    pub muted: bool,
    /// It is the system's volume, not buttercandy's own.
    pub system: bool,
    /// Why it cannot be changed, where it cannot: drawn dimmed, with this
    /// as the tip.
    pub locked: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    SetPreset(usize),
    StepPreset(i32),
    /// Switch to a genre, at the preset last shown there.
    SetGenre(usize),
    SetPalette(usize),
    /// How far the colors may go from the palette's own, 0..1.
    SetExtend(f32),
    /// Another set of colors from the same palette.
    NewColors,
    OpenFiles,
    StartSystem,
    StartMic,
    StartDemo,
    TogglePlay,
    Next,
    Prev,
    /// Seek to a fraction of the track.
    Seek(f32),
    SetVolume(f32),
    ToggleMute,
    ToggleFullscreen,
    ToggleAutoCycle,
    SetAutoCycle(u32),
    SetSensitivity(f32),
    /// How strongly the presets react to the music, 0..1.
    SetReactivity(f32),
    SetGlow(f32),
    /// How frosted the interface's glass is, 0 (clear) to 1.
    SetGlassFrost(f32),
    SetRenderScale(f32),
    /// Frames per second to hold the picture to; 0 for no target.
    SetTargetFps(u32),
    ToggleFps,
    /// Open or close a panel, as its key does.
    TogglePanel(Panel),
    /// A panel was dragged here, or (`None`) put back in its usual place.
    MovePanel(Panel, Option<Place>),
    ToggleAutoUpdate,
    /// Look for a newer release at once.
    CheckForUpdates,
    PlayIndex(usize),
    RemoveIndex(usize),
    ClearQueue,
    /// Stop what is playing and go back to the landing screen. The queue
    /// stays, so Space plays it again.
    GoHome,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Popover {
    None,
    Palette,
    Settings,
    /// The list of genres, dropped down from the genre button.
    Genre,
    Help,
}

/// Where checking for updates stands, for the settings.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UpdateCheck {
    /// The settings offer to check at once.
    Ready,
    /// A check the user asked for is under way.
    Checking,
    /// A newer release is in place for the next launch, so there is nothing
    /// to check for until then.
    Installed,
}

pub struct View {
    pub popover: Popover,
    pub queue_open: bool,
    /// Keep the chrome on screen regardless of pointer activity.
    pub pin: bool,
    /// Keep the chrome off screen (toggled with H).
    pub hidden: bool,
    queue_scroll: f32,
    /// Each message, how long it has been up and how long it stays.
    pub(super) toasts: Vec<(String, f32, f32)>,
    idle: f32,
    last_mouse: (f32, f32),
    over_chrome: bool,
    /// The pointer should be hidden (chrome has faded out).
    pub hide_cursor: bool,
    /// Where the genre button was drawn, for the list of genres to hang
    /// from; `None` while the top bar has no room for it.
    genre_anchor: Option<Rect>,
    /// The sheet that tells what the preset on screen is, and where the
    /// idea for it came from (toggled with I).
    pub about_open: bool,
    /// The preset the sheet last told of, and how far it is scrolled.
    about_preset: usize,
    about_scroll: f32,
    /// Where the panels are, and what the pointer does with them.
    pub panels: Panels,
}

/// The sheet the I key opens, laid out for one frame.
struct Sheet {
    rect: Rect,
    /// The most height it has room for, whatever it tells.
    room: f32,
    /// How far open it is, 0..1.
    open: f32,
    /// The preset it tells of, and its two paragraphs, broken into lines.
    preset: usize,
    what: Vec<String>,
    from: Vec<String>,
    /// The height of all it holds, which can be more than it has room for.
    content: f32,
}

const TEXT: Color = [0.98, 0.97, 1.0, 1.0];
const INK: Color = [0.10, 0.06, 0.09, 1.0];
const TOAST_LIFE: f32 = 2.6;
/// The palette picker lays its palettes out in columns: the width of one,
/// and the height of a row.
const PALETTE_COL: f32 = 236.0;
const PALETTE_ROW: f32 = 29.0;
/// Above them, its heading; below them, how far the colors go from the
/// palette's own, and a string of beads in those now in play.
const PALETTE_HEAD: f32 = 42.0;
const PALETTE_FOOT: f32 = 78.0;
pub const COLORS_SHOWN: usize = 37;
/// The list of genres: the height of a row, and the margin around the rows.
const GENRE_ROW: f32 = 36.0;
const GENRE_PAD: f32 = 6.0;
/// The sheet the I key opens: as wide as the queue across from it, its
/// top level with the queue's, its margin, and the height of what comes
/// before its paragraphs (the genre and the preset's name).
const ABOUT_W: f32 = 360.0;
/// Its distance from the left edge, and from what makes way for it.
const ABOUT_X: f32 = 20.0;
const ABOUT_TOP: f32 = 78.0;
const ABOUT_PAD: f32 = 22.0;
const ABOUT_HEAD: f32 = 80.0;
/// Its two paragraphs: what the picture is, a little larger, then where
/// the idea came from. Their type sizes and line heights.
const WHAT_SIZE: f32 = 14.5;
const WHAT_LINE: f32 = 21.0;
const FROM_SIZE: f32 = 13.0;
const FROM_LINE: f32 = 19.5;
/// The space between the two.
const ABOUT_GAP: f32 = 12.0;

/// What the shortcut reference lists, in two columns.
const SHORTCUTS: [(&str, &str); 23] = [
    ("Space", "Play / pause"),
    ("← →", "Previous / next preset"),
    ("1 – 9, 0", "Jump to a preset"),
    ("G", "Next genre of presets"),
    ("[ ]", "Previous / next palette"),
    ("P", "New colors from the palette"),
    ("C", "Auto-cycle presets"),
    ("-  =", "Reactivity"),
    ("↑ ↓", "Volume"),
    ("N  B", "Next / previous track"),
    ("O", "Open music files"),
    ("A", "Capture system audio"),
    ("M", "Microphone"),
    ("D", "Demo track"),
    ("Q", "Show the queue"),
    ("F", "Fullscreen"),
    ("H", "Hide / show controls"),
    ("K", "Voices key"),
    ("I", "About this preset"),
    ("E", "Ear readout"),
    ("S", "Save a screenshot"),
    ("Esc", "Close / leave fullscreen"),
    ("Drag", "Move a panel"),
];

fn dim(a: f32) -> Color {
    [0.98, 0.97, 1.0, a]
}

// ---- glass -------------------------------------------------------------------
// Everything in the interface is cut from one of these kinds of glass. They
// share one shape: flat on top, with a narrow rounded lip that does the
// bending, so the differences are only in how sanded and how tinted each is.

/// The big panes that carry text: the dock, the queue, the landing cards.
/// The film is a neutral gray a shade above black, so the pane stands clear
/// of a dark picture and still quietens a bright one.
fn pane() -> Glass {
    Glass::new(hex(0x26252c, 0.50), white(0.36))
        .frost(0.3)
        .bevel(16.0)
        .bend(2.1)
        .shadow(0.8)
}

/// Deeper and more sanded, for reading closely: popovers, help, toasts.
fn reading_pane() -> Glass {
    Glass::new(hex(0x222128, 0.64), white(0.36))
        .frost(0.42)
        .bevel(16.0)
        .bend(2.1)
        .shadow(0.9)
}

/// Clearer glass for controls: round buttons and the tab bar. It thickens a
/// little under the pointer (`hover`, 0..1), bending more, and flattens
/// when pressed (`press`).
fn lens(hover: f32, press: f32) -> Glass {
    Glass::new(
        mix(hex(0x2a2930, 0.40), hex(0x3c3b45, 0.44), hover),
        white(0.36 + 0.2 * hover),
    )
    .frost(0.16)
    .bevel(13.0)
    .bend(2.0 + 0.4 * hover - 0.9 * press)
    .glow(hover)
    .shadow(0.5)
}

/// Glass tinted with the palette's two accent colors, left to right.
fn stained(a1: Color, a2: Color) -> Glass {
    Glass::new(alpha(a1, 0.88), white(0.5))
        .gradient(alpha(a2, 0.88))
        .frost(0.3)
        .bevel(10.0)
        .bend(1.6)
        .solid()
}

/// White glass: slider knobs and the play button.
fn bead() -> Glass {
    Glass::new(white(0.92), white(0.8))
        .frost(0.3)
        .bevel(8.0)
        .bend(1.4)
        .shadow(0.6)
        .solid()
}

fn fmt_time(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Layout pass state: the toolkit, the model, and the actions collected.
struct Cx<'a> {
    ui: &'a mut Ui,
    m: &'a Model<'a>,
    out: Vec<Action>,
    a1: Color,
    a2: Color,
    /// The tip to show: its words, what it is about, whether it goes below
    /// that, and how far faded in that is.
    tooltip: Option<(String, Rect, bool, f32)>,
}

impl Cx<'_> {
    fn hover_anim(&mut self, wid: u64, hit: &Hit) -> (f32, f32) {
        let h = self.ui.anim(wid ^ 0x11, hit.hover as u32 as f32, 18.0);
        let p = self.ui.anim(wid ^ 0x22, hit.held as u32 as f32, 28.0);
        (h, p)
    }

    /// Show `tip` near `r` once the pointer has rested there a moment.
    fn tip(&mut self, wid: u64, hit: &Hit, r: Rect, tip: &str, below: bool) {
        let t = self
            .ui
            .anim_from(wid ^ 0x33, 0.0, if hit.hover && !hit.held { 1.0 } else { 0.0 }, 3.0);
        if hit.hover && t > 0.7 && !tip.is_empty() {
            self.tooltip = Some((tip.to_owned(), r, below, self.ui.alpha));
        }
        if !hit.hover {
            self.ui.reset_anim(wid ^ 0x33);
        }
    }

    /// A round icon button. `fill` picks the look: glass disc, bare, or accent.
    fn icon_button(
        &mut self,
        key: &str,
        cx: f32,
        cy: f32,
        size: f32,
        icon: Icon,
        tip: &str,
        style: Style,
        enabled: bool,
    ) -> bool {
        let wid = id(key, 0);
        let r = Rect::new(cx - size * 0.5, cy - size * 0.5, size, size);
        let hit = if enabled {
            self.ui.interact(wid, r)
        } else {
            Hit::default()
        };
        let (h, p) = self.hover_anim(wid, &hit);
        let grow = size * (0.03 * h - 0.05 * p);
        let rr = r.inset(-grow);
        let icon_size = (size * 0.52).round();
        let fade = if enabled { 1.0 } else { 0.32 };
        match style {
            Style::Glass => {
                self.ui.glass(rr, size, lens(h, p));
                self.ui.icon(icon, cx, cy, icon_size, dim((0.82 + 0.18 * h) * fade));
            }
            Style::Bare => {
                self.ui.rect(rr, size, white(0.10 * h + 0.05 * p));
                self.ui.icon(icon, cx, cy, icon_size, dim((0.72 + 0.28 * h) * fade));
            }
            Style::Accent => {
                self.ui.shadow(rr, size, 10.0, alpha(self.a2, 0.35 + 0.2 * h));
                self.ui.glass(rr, size, stained(self.a1, self.a2).glow(h));
                self.ui.icon(icon, cx, cy, icon_size, INK);
            }
            Style::Solid => {
                self.ui
                    .shadow(rr, size, 14.0, alpha(self.a2, 0.25 + 0.45 * self.m.beat));
                self.ui.glass(rr, size, bead().glow(h).shadow(0.0));
                self.ui.icon(icon, cx, cy, icon_size, INK);
            }
        }
        // A disabled button does not respond, but still says what it is (or
        // why it cannot be used) when the pointer rests on it, unless
        // something else is being dragged across it.
        let tip_hit = if enabled {
            hit
        } else {
            Hit {
                hover: self.ui.active.is_none() && self.ui.hovered(r),
                ..Hit::default()
            }
        };
        self.tip(wid, &tip_hit, r, tip, cy < 120.0);
        hit.clicked
    }

    /// A horizontal slider over 0..1. Returns the new value while dragging.
    fn slider(&mut self, key: &str, r: Rect, value: f32) -> Option<f32> {
        self.stepped_slider(key, r, value, 0)
    }

    /// A slider that stops only at `steps` equal intervals (0 leaves it
    /// smooth). The wheel moves a stepped one a single step at a time, for
    /// landing on an exact value. Returns the new value when it changes.
    fn stepped_slider(&mut self, key: &str, r: Rect, value: f32, steps: u32) -> Option<f32> {
        let wid = id(key, 0);
        let hit = self
            .ui
            .interact(wid, Rect::new(r.x - 6.0, r.cy() - 12.0, r.w + 12.0, 24.0));
        let (h, p) = self.hover_anim(wid, &hit);
        let n = steps as f32;
        let snap = |v: f32| if steps > 0 { (v * n).round() / n } else { v };
        let mut out = None;
        let mut v = value.clamp(0.0, 1.0);
        let mut nv = v;
        if hit.held {
            nv = snap(((self.ui.input.mouse.0 - r.x) / r.w).clamp(0.0, 1.0));
        } else if hit.hover && steps > 0 {
            self.ui.wheel += self.ui.input.scroll;
            let notches = self.ui.wheel.trunc();
            self.ui.wheel -= notches;
            if notches != 0.0 {
                nv = (snap(v) + notches / n).clamp(0.0, 1.0);
            }
        }
        if (nv - v).abs() > 1e-4 {
            out = Some(nv);
            v = nv;
        }
        let track = Rect::new(r.x, r.cy() - 2.0, r.w, 4.0);
        self.ui.rect(track, 2.0, white(0.16));
        if v > 0.0 {
            self.ui.gradient(
                Rect::new(track.x, track.y, track.w * v, track.h),
                2.0,
                self.a1,
                self.a2,
                false,
            );
        }
        // The knob is a bead of glass, which swells when it is picked up.
        let k = 13.0 + 3.0 * h + 4.0 * p;
        let knob = Rect::new(r.x + r.w * v - k * 0.5, r.cy() - k * 0.5, k, k);
        self.ui.glass(knob, k, bead().glow(h));
        out
    }

    /// A slider that cannot be moved: its track alone, dimmed.
    fn locked_slider(&mut self, r: Rect) {
        self.ui
            .rect(Rect::new(r.x, r.cy() - 2.0, r.w, 4.0), 2.0, white(0.16 * 0.32));
    }

    /// Show `tip` once the pointer has rested on `r`, which belongs to a
    /// widget with no tip of its own (the one drawn under `key`) or to
    /// none. Nothing shows while something is being dragged.
    fn resting_tip(&mut self, key: &str, r: Rect, tip: &str) {
        let hit = Hit {
            hover: self.ui.active.is_none() && self.ui.hovered(r),
            ..Hit::default()
        };
        self.tip(id(key, 1), &hit, r, tip, r.cy() < 120.0);
    }

    /// A row of mutually exclusive choices. Returns the index clicked.
    fn segmented(&mut self, key: &str, r: Rect, labels: &[&str], selected: Option<usize>) -> Option<usize> {
        self.ui.rect(r, r.h * 0.5, white(0.08));
        let w = r.w / labels.len() as f32;
        let mut clicked = None;
        for (i, label) in labels.iter().enumerate() {
            let cell = Rect::new(r.x + w * i as f32, r.y, w, r.h);
            let wid = id(key, i);
            let hit = self.ui.interact(wid, cell);
            let (h, _) = self.hover_anim(wid, &hit);
            let on = selected == Some(i);
            if on {
                self.ui
                    .glass(cell.inset(2.0), r.h, stained(self.a1, self.a2).shadow(0.35));
            } else if h > 0.0 {
                self.ui.rect(cell.inset(2.0), r.h, white(0.08 * h));
            }
            self.ui.label(
                label,
                cell,
                12.5,
                SEMIBOLD,
                if on { INK } else { dim(0.7 + 0.3 * h) },
                Align::Center,
            );
            if hit.clicked {
                clicked = Some(i);
            }
        }
        clicked
    }

    /// An on/off switch, 40 by 24. Returns whether it was clicked.
    fn switch(&mut self, key: &str, sw: Rect, value: bool) -> bool {
        let wid = id(key, 0);
        let hit = self.ui.interact(wid, sw);
        let on = self.ui.anim(wid ^ 0x44, value as u32 as f32, 18.0);
        self.ui.rect(sw, 12.0, white(0.14));
        if on > 0.0 {
            let (a1, a2) = (alpha(self.a1, on), alpha(self.a2, on));
            self.ui.gradient(sw, 12.0, a1, a2, false);
        }
        let knob = Rect::new(sw.x + 3.0 + 16.0 * on, sw.y + 3.0, 18.0, 18.0);
        self.ui.glass(knob, 9.0, bead());
        hit.clicked
    }

    /// A text link in `r`, as quiet as the words around it until the
    /// pointer finds it. Returns whether it was clicked.
    fn link(&mut self, key: &str, text: &str, r: Rect, size: f32, tip: &str) -> bool {
        let wid = id(key, 0);
        let hit = self.ui.interact(wid, r.inset(-4.0));
        let (hv, _) = self.hover_anim(wid, &hit);
        self.ui.label(text, r, size, MEDIUM, dim(0.66 + 0.34 * hv), Align::Left);
        // A hairline underline, on the pixel grid like the text, that takes
        // the palette's colors on hover.
        let s = self.ui.scale;
        let rule = Rect::new(r.x, ((r.cy() + size * 0.64) * s).round() / s, r.w, 1.0);
        self.ui.rect(rule, 0.0, white(0.24 * (1.0 - hv)));
        self.ui
            .gradient(rule, 0.0, alpha(self.a1, hv), alpha(self.a2, hv), false);
        self.tip(wid, &hit, r, tip, true);
        hit.clicked
    }
}

#[derive(Clone, Copy)]
enum Style {
    Glass,
    Bare,
    Accent,
    Solid,
}

impl View {
    pub fn new() -> Self {
        Self {
            popover: Popover::None,
            queue_open: false,
            pin: false,
            hidden: false,
            queue_scroll: 0.0,
            toasts: Vec::new(),
            idle: 0.0,
            last_mouse: (-1.0, -1.0),
            over_chrome: false,
            hide_cursor: false,
            genre_anchor: None,
            about_open: false,
            about_preset: 0,
            about_scroll: 0.0,
            panels: Panels::new(),
        }
    }

    /// Show a short message above the dock.
    pub fn toast(&mut self, text: impl Into<String>) {
        self.toast_for(text, TOAST_LIFE);
    }

    /// Show a message above the dock for `life` seconds, for news that is
    /// worth reading twice.
    pub fn toast_for(&mut self, text: impl Into<String>, life: f32) {
        let text = text.into();
        // Repeating the same message (e.g. holding a key) just refreshes it.
        if let Some(last) = self.toasts.last_mut()
            && last.0 == text
        {
            last.1 = last.1.min(0.2);
            return;
        }
        self.toasts.push((text, 0.0, life));
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }

    fn toggle(&mut self, p: Popover) {
        self.popover = if self.popover == p { Popover::None } else { p };
    }

    /// Whether the queue, the settings or the palettes are open where the ear
    /// readout usually stands, and it was not moved from there.
    pub fn is_over_readout(&self, places: &Places) -> bool {
        let settled = |panel: Panel| places.of(panel).is_none();
        let hidden = self.hidden && self.popover == Popover::None;
        let queue = self.queue_open && settled(Panel::Queue);
        !hidden && settled(Panel::Ear) && (queue || matches!(self.popover, Popover::Palette | Popover::Settings))
    }

    /// Open a panel, on top of the others, or close it. Whether the voices
    /// key and the ear readout are up is kept in the `settings`.
    pub fn toggle_panel(&mut self, panel: Panel, settings: &mut Settings) {
        let open = match panel {
            Panel::Key => &mut settings.show_key,
            Panel::Ear => &mut settings.show_ear,
            Panel::About => &mut self.about_open,
            Panel::Queue => &mut self.queue_open,
            Panel::Help => return self.toggle(Popover::Help),
        };
        *open = !*open;
        if *open {
            self.panels.raise(panel);
        }
    }

    /// Any key press or pointer activity counts as "the user is here".
    pub fn wake(&mut self) {
        self.idle = 0.0;
    }

    pub fn build(&mut self, ui: &mut Ui, m: &Model) -> Vec<Action> {
        let (w, h) = ui.size;
        let dt = ui.dt;
        let pal = &PALETTES[m.palette.min(PALETTES.len() - 1)];
        let mut cx = Cx {
            ui,
            m,
            out: Vec::new(),
            a1: hex(pal.accent[0], 1.0),
            a2: hex(pal.accent[1], 1.0),
            tooltip: None,
        };
        cx.ui.frosting = m.settings.glass_frost;

        // ---- visibility: fade the chrome out while the music plays ---------
        let input = cx.ui.input;
        if input.mouse != self.last_mouse || input.down || input.scroll != 0.0 {
            self.idle = 0.0;
            self.last_mouse = input.mouse;
        } else {
            self.idle += dt;
        }
        let pinned = self.pin
            || m.source == Source::None
            || !m.playing
            || self.popover != Popover::None
            || self.queue_open
            || m.dropping
            || (self.over_chrome && input.inside);
        let show = (pinned || self.idle < 3.0) && !(self.hidden && self.popover == Popover::None);
        let vis = cx
            .ui
            .anim(id("chrome", 0), show as u32 as f32, if show { 14.0 } else { 3.0 });
        self.hide_cursor = !show && vis < 0.5;
        self.over_chrome = false;

        // ---- geometry shared between layers -------------------------------
        let pad = 20.0;
        let dock = dock_rect(w, h, pad);
        let actions_x = w - pad - 20.0; // center of the right-most top button
        let queue = Rect::new(w - pad - 340.0, 78.0, 340.0, (dock.y - 14.0 - 78.0).max(120.0));
        let (palettes, palette_cols) = palettes_rect(w, h);
        let pop = if self.popover == Popover::Settings {
            let pop_h = 476.0 + if m.updates { 56.0 } else { 0.0 };
            Rect::new(w - pad - 300.0, 70.0, 300.0, pop_h)
        } else {
            palettes
        };

        // ---- the panels that open with a key ----------------------------------
        // Where each would stand if it had never been moved, and from that
        // where it does.
        let landing = m.source == Source::None && !self.queue_open;
        let places = &m.settings.places;
        let put = |panel: Panel, r: Rect| places.of(panel).map(|place| place.within((w, h), (r.w, r.h)));
        self.panels.begin((w, h), input, dt);
        let mut sheet = self.about_layout(&mut cx, w, dock.y);
        if let Some(s) = &mut sheet {
            // The sheet is as tall as its story. It goes by the height it had
            // when it was put there, so that another story leaves its head
            // where it is.
            let tall = |place: &Place| place.size.1.min(s.room);
            let put = places
                .of(Panel::About)
                .map(|place| place.within((w, h), (s.rect.w, tall(&place))));
            s.rect = self.panels.stand(Panel::About, s.rect, put, self.about_open);
        }
        // The voices key steps aside for the sheet, until either is moved.
        let settled = |panel: Panel| places.of(panel).is_none();
        let aside = sheet.as_ref().filter(|_| settled(Panel::About) && settled(Panel::Key));
        let key = voices_layout(&mut cx, dock.y, aside.map(|s| s.rect), landing).map(|(r, shown, open)| {
            let r = self.panels.stand(Panel::Key, r, put(Panel::Key, r), open);
            (r, shown)
        });
        // The readout makes way for what opens on its side, from under which
        // it would stick out.
        let free = !self.is_over_readout(places);
        let ear = ear_layout(&mut cx, dock.y, w, free).map(|(r, shown, open)| {
            let r = self.panels.stand(Panel::Ear, r, put(Panel::Ear, r), open);
            (r, shown)
        });
        let queue = (self.queue_open && vis > 0.004)
            .then(|| self.panels.stand(Panel::Queue, queue, put(Panel::Queue, queue), true));
        let help = (self.popover == Popover::Help && vis > 0.004).then(|| {
            let r = help_rect(w, h);
            self.panels.stand(Panel::Help, r, put(Panel::Help, r), true)
        });
        // (These two are gone at once when they close, and their × with them.)
        for (panel, up) in [(Panel::Queue, queue.is_some()), (Panel::Help, help.is_some())] {
            if !up {
                cx.ui.reset_anim(id("panel-close", panel as usize));
            }
        }
        if let Some((panel, place)) = self.panels.moved()
            && places.of(panel) != Some(place)
        {
            cx.out.push(Action::MovePanel(panel, Some(place)));
        }

        // Clicking away from an open popover dismisses it. The buttons that
        // open one toggle it themselves when the click lands, unless a panel
        // lies over them.
        let at = input.pressed_at;
        let top_buttons = Rect::new(actions_x - 48.0 * 3.0 - 24.0, 14.0, 48.0 * 4.0, 48.0);
        let on_button = |r: Rect| r.contains(at) && self.panels.at(at).is_none();
        let keep = match self.popover {
            Popover::Palette | Popover::Settings => pop.contains(at) || on_button(top_buttons),
            Popover::Genre => self
                .genre_anchor
                .is_some_and(|anchor| on_button(anchor) || genre_list_rect(cx.ui, anchor).contains(at)),
            Popover::Help => self.panels.at(at) == Some(Panel::Help),
            Popover::None => true,
        };
        if input.pressed && !keep {
            self.popover = Popover::None;
            self.panels.leave(Panel::Help);
        }

        // What lies over what: the open popover over the panels, those one
        // over another, and all of them over the rest. Nothing answers the
        // pointer through what covers it.
        let popover = match self.popover {
            Popover::Palette | Popover::Settings => Some(pop),
            Popover::Genre => self.genre_anchor.map(|anchor| genre_list_rect(cx.ui, anchor)),
            Popover::Help | Popover::None => None,
        };
        self.panels.touch(popover);
        let cover = |ui: &mut Ui, panels: &Panels, panel: Option<Panel>| {
            ui.blockers.clear();
            ui.blockers.extend(popover);
            ui.blockers.extend(panels.over(panel));
        };
        cover(cx.ui, &self.panels, None);
        if self.panels.under().is_some() {
            self.hide_cursor = false;
        }

        cx.ui.alpha = vis;
        if vis > 0.004 {
            // Scrims keep the chrome legible over bright visuals.
            cx.ui
                .gradient(Rect::new(0.0, 0.0, w, 150.0), 0.0, [0.0, 0.0, 0.0, 0.5], CLEAR, true);
            cx.ui.gradient(
                Rect::new(0.0, h - 210.0, w, 210.0),
                0.0,
                CLEAR,
                [0.0, 0.0, 0.0, 0.55],
                true,
            );

            if landing {
                // Quieten the visuals behind the landing screen.
                cx.ui.rect(Rect::new(0.0, 0.0, w, h), 0.0, [0.02, 0.01, 0.04, 0.34]);
            }
            self.top_bar(&mut cx, w, pad, actions_x, landing);
            if self.popover == Popover::Genre && self.genre_anchor.is_none() {
                // The window has narrowed past the button: nothing to hang from.
                self.popover = Popover::None;
            }
            if landing {
                self.hero(&mut cx, w, dock.y, sheet.as_ref().filter(|_| settled(Panel::About)));
            }
            self.dock(&mut cx, dock);
            if m.settings.show_fps {
                let label = format!("{:.0} fps", m.fps);
                cx.ui.text(&label, pad + 2.0, 66.0, 12.0, MEDIUM, dim(0.55));
            }
        }

        // The panels, from the lowest up. The voices key, the ear readout and
        // the sheet stay up when the rest fades, to be read beside the
        // picture. Popovers, the shortcut reference among them, open over
        // all of them.
        for panel in self.panels.stack() {
            cover(cx.ui, &self.panels, Some(panel));
            let drawn = match panel {
                Panel::Key => key.map(|(r, shown)| (voices_key(&mut cx, r, shown), shown)),
                Panel::Ear => ear.map(|(r, shown)| (ear_readout(&mut cx, r, shown), shown)),
                Panel::About => sheet.as_ref().map(|s| (self.about_sheet(&mut cx, s), s.open)),
                Panel::Queue => queue.map(|r| {
                    cx.ui.alpha = vis;
                    (self.queue(&mut cx, r), vis)
                }),
                Panel::Help => None,
            };
            if let Some((r, shown)) = drawn {
                cx.ui.alpha = shown;
                self.panel_frame(&mut cx, panel, r);
            }
        }

        cx.ui.alpha = vis;
        cx.ui.blockers.clear();
        if vis > 0.004 {
            // Drawn whether or not it is open, so that it can roll back up.
            self.genre_list(&mut cx);
            match (self.popover, help) {
                (Popover::Palette, _) => self.palette_popover(&mut cx, pop, palette_cols),
                (Popover::Settings, _) => self.settings_popover(&mut cx, pop),
                (Popover::Help, Some(r)) => {
                    let r = self.help(&mut cx, r);
                    self.panel_frame(&mut cx, Panel::Help, r);
                }
                _ => {}
            }
        }
        if let Some((tip, r, below, shown)) = cx.tooltip.take() {
            cx.ui.alpha = shown;
            tooltip(cx.ui, &tip, r, below, w);
        }

        // Chrome the pointer is resting on should not fade away. (On a panel
        // it is not on the chrome, even where that lies under it.)
        let m_pos = input.mouse;
        self.over_chrome = self.panels.under().is_none() && (m_pos.1 < 76.0 || dock.inset(-10.0).contains(m_pos));

        // ---- always-visible layers ------------------------------------------
        cx.ui.alpha = 1.0;
        self.draw_toasts(&mut cx, w, dock.y, dt);
        if m.dropping {
            drop_overlay(&mut cx, w, h);
        }
        cx.out
    }

    // ---------------------------------------------------------------------

    fn top_bar(&mut self, cx: &mut Cx, w: f32, pad: f32, actions_x: f32, landing: bool) {
        let cy = 38.0;
        let m = cx.m;

        // Brand: the B sweet, tilted, the same picture as the app icon. The
        // landing screen carries the full label instead: only one of the two
        // is ever on screen. Its room is kept either way, so that nothing in
        // the bar moves when the landing screen comes and goes. Away from
        // the landing screen, the B is the way back to it.
        let (a1, a2) = (cx.a1, cx.a2);
        let brand_h = 50.0;
        let brand = Rect::new(
            pad - 4.0,
            cy - brand_h * 0.5,
            brand_h * logo::aspect(Logo::Mark),
            brand_h,
        );
        if !landing {
            let wid = id("brand", 0);
            let hit = cx.ui.interact(wid, brand);
            let (hv, pr) = cx.hover_anim(wid, &hit);
            // The logo is rasterized at exactly the size it is drawn, so
            // rather than swell under the pointer like the buttons, it lifts
            // a little and warms, with the glow the landing screen's logo has.
            if hv > 0.0 {
                cx.ui.shadow(
                    brand.inset(brand_h * 0.18),
                    brand_h,
                    brand_h * 0.45,
                    hex(0xf8db60, 0.36 * hv),
                );
            }
            let lift = 2.0 * hv - pr;
            cx.ui
                .logo(Logo::Mark, Rect::new(brand.x, brand.y - lift, brand.w, brand.h));
            cx.tip(wid, &hit, brand, "Home screen", true);
            if hit.clicked {
                cx.out.push(Action::GoHome);
            }
        }
        let brand_right = brand.right();

        // Right-hand buttons.
        let auto_on = m.settings.auto_cycle > 0;
        let xs = [actions_x - 144.0, actions_x - 96.0, actions_x - 48.0, actions_x];
        if cx.icon_button(
            "auto",
            xs[0],
            cy,
            40.0,
            Icon::Sparkles,
            "Auto-cycle presets (C)",
            if auto_on { Style::Accent } else { Style::Glass },
            true,
        ) {
            cx.out.push(Action::ToggleAutoCycle);
        }
        let pal_on = self.popover == Popover::Palette;
        if cx.icon_button(
            "palette",
            xs[1],
            cy,
            40.0,
            Icon::Swatch,
            if pal_on { "" } else { "Palette" },
            if pal_on { Style::Accent } else { Style::Glass },
            true,
        ) {
            self.toggle(Popover::Palette);
        }
        let set_on = self.popover == Popover::Settings;
        if cx.icon_button(
            "settings",
            xs[2],
            cy,
            40.0,
            Icon::Sliders,
            if set_on { "" } else { "Settings" },
            if set_on { Style::Accent } else { Style::Glass },
            true,
        ) {
            self.toggle(Popover::Settings);
        }
        let fs_icon = if m.fullscreen { Icon::Shrink } else { Icon::Expand };
        if cx.icon_button(
            "fullscreen",
            xs[3],
            cy,
            40.0,
            fs_icon,
            "Fullscreen (F)",
            Style::Glass,
            true,
        ) {
            cx.out.push(Action::ToggleFullscreen);
        }
        let actions_left = xs[0] - 20.0;

        // The genre on screen: a button that drops down the list of genres,
        // then that genre's presets as tabs. Centered; the tabs collapse to
        // a stepper when they do not fit.
        self.genre_anchor = None;
        let shown = m.preset.min(PRESETS.len() - 1);
        let genre = PRESETS[shown].genre;
        let members: Vec<usize> = presets::in_genre(genre).collect();
        let slot = members.iter().position(|&p| p == shown).unwrap_or(0);
        let genre_name = GENRES[genre].name;
        let genre_w = cx.ui.text_width(genre_name, 13.0, SEMIBOLD) + 46.0;
        let gap = 8.0;
        let widths: Vec<f32> = members
            .iter()
            .map(|&p| cx.ui.text_width(PRESETS[p].name, 13.0, SEMIBOLD) + 26.0)
            .collect();
        let tabs_w: f32 = widths.iter().sum::<f32>() + 8.0;
        let total = genre_w + gap + tabs_w;
        let side = (brand_right.max(w - actions_left)) + 18.0;
        if total <= w - side * 2.0 {
            let x0 = (w - total) * 0.5;
            self.genre_button(cx, Rect::new(x0, cy - 20.0, genre_w, 40.0), genre_name);
            let bar = Rect::new(x0 + genre_w + gap, cy - 20.0, tabs_w, 40.0);
            cx.ui.glass(bar, 20.0, lens(0.0, 0.0).frost(0.22));
            let mut x = bar.x + 4.0;
            let mut cells = Vec::with_capacity(members.len());
            for wd in &widths {
                cells.push(Rect::new(x, bar.y + 4.0, *wd, 32.0));
                x += wd;
            }
            // The highlight is a drop of stained glass that flows between
            // tabs: its leading edge sets off first and the rest catches up,
            // so it stretches on the way and gathers itself on arrival.
            let target = cells[slot];
            let (lx, rx) = (target.x, target.right());
            let (lead, trail) = (26.0, 13.0);
            let going_right = cx.ui.anim(id("tab-mid", 0), target.cx(), trail) < target.cx();
            let (lrate, rrate) = if going_right { (trail, lead) } else { (lead, trail) };
            let x0 = cx.ui.anim(id("tab-l", 0), lx, lrate);
            let x1 = cx.ui.anim(id("tab-r", 0), rx, rrate);
            let pill = Rect::new(x0, target.y, (x1 - x0).max(target.h), target.h);
            cx.ui.shadow(pill, 16.0, 12.0, alpha(a2, 0.4));
            cx.ui.glass(pill, 16.0, stained(a1, a2));
            for (cell, &preset) in cells.iter().zip(&members) {
                let wid = id("tab", preset);
                let hit = cx.ui.interact(wid, *cell);
                let (hv, _) = cx.hover_anim(wid, &hit);
                // Ink on the highlight, light elsewhere.
                let overlap = ((cell.right().min(pill.right()) - cell.x.max(pill.x)) / cell.w).clamp(0.0, 1.0);
                let color = mix(dim(0.66 + 0.34 * hv), INK, overlap);
                cx.ui
                    .label(PRESETS[preset].name, *cell, 13.0, SEMIBOLD, color, Align::Center);
                if hit.clicked && preset != m.preset {
                    cx.out.push(Action::SetPreset(preset));
                }
            }
        } else {
            let bar_w = 212.0f32.min(w - 2.0 * (pad + 40.0) - 180.0).max(150.0);
            let bar = Rect::new(((w - bar_w) * 0.5).max(brand_right + 12.0), cy - 20.0, bar_w, 40.0);
            // The genre button goes to the left of the stepper while there
            // is room for it; the G key works either way.
            let genre_x = bar.x - gap - genre_w;
            if genre_x >= brand_right + 12.0 {
                self.genre_button(cx, Rect::new(genre_x, cy - 20.0, genre_w, 40.0), genre_name);
            }
            cx.ui.glass(bar, 20.0, lens(0.0, 0.0).frost(0.22));
            if cx.icon_button(
                "preset-prev",
                bar.x + 20.0,
                cy,
                32.0,
                Icon::ChevronLeft,
                "",
                Style::Bare,
                true,
            ) {
                cx.out.push(Action::StepPreset(-1));
            }
            if cx.icon_button(
                "preset-next",
                bar.right() - 20.0,
                cy,
                32.0,
                Icon::ChevronRight,
                "",
                Style::Bare,
                true,
            ) {
                cx.out.push(Action::StepPreset(1));
            }
            cx.ui.label(
                PRESETS[shown].name,
                Rect::new(bar.x + 38.0, bar.y, bar.w - 76.0, bar.h),
                13.5,
                SEMIBOLD,
                TEXT,
                Align::Center,
            );
        }
    }

    /// Lay out the sheet the I key opens, if it is open or still closing:
    /// the preset's story broken into lines, and the room it takes, which
    /// is all it needs up to the space between the top bar and the dock.
    fn about_layout(&mut self, cx: &mut Cx, w: f32, dock_top: f32) -> Option<Sheet> {
        let open = cx.ui.anim(
            id("about-open", 0),
            self.about_open as u32 as f32,
            if self.about_open { 16.0 } else { 22.0 },
        );
        if open < 0.004 {
            return None;
        }
        let preset = cx.m.preset.min(PRESETS.len() - 1);
        if preset != self.about_preset {
            // A new preset's story starts at its top, and fades in.
            self.about_preset = preset;
            self.about_scroll = 0.0;
            cx.ui.reset_anim(id("about-text", preset));
        }
        let sheet_w = ABOUT_W.min(w - ABOUT_X * 2.0);
        let text_w = sheet_w - ABOUT_PAD * 2.0;
        let (what, from) = match about::of(PRESETS[preset].id) {
            Some(story) => (
                cx.ui.wrap(story.what, text_w, WHAT_SIZE, MEDIUM),
                cx.ui.wrap(story.from, text_w, FROM_SIZE, REGULAR),
            ),
            None => (Vec::new(), Vec::new()),
        };
        let content =
            ABOUT_HEAD + what.len() as f32 * WHAT_LINE + ABOUT_GAP + from.len() as f32 * FROM_LINE + ABOUT_PAD - 4.0;
        // Level with the queue, or below the frame rate where it is shown.
        let top = ABOUT_TOP + if cx.m.settings.show_fps { 14.0 } else { 0.0 };
        let room = (dock_top - 14.0 - top).max(120.0);
        let h = cx.ui.anim(id("about-h", 0), content.min(room), 16.0);
        Some(Sheet {
            rect: Rect::new(ABOUT_X, top, sheet_w, h),
            room,
            open,
            preset,
            what,
            from,
            content,
        })
    }

    /// The sheet that tells what the preset on screen is and where the idea
    /// for it came from: its genre, its name, what the picture is, and
    /// where it comes from. It slides in from the left, and scrolls if the
    /// window is too short for it.
    fn about_sheet(&mut self, cx: &mut Cx, s: &Sheet) -> Rect {
        let outer = cx.ui.alpha;
        let r = slid(s.rect, -24.0 * (1.0 - s.open));
        cx.ui.alpha = s.open;
        cx.ui.glass(r, Panel::About.radius(), reading_pane());

        let max_scroll = (s.content - r.h).max(0.0);
        if max_scroll > 0.0 && cx.ui.hovered(r) {
            self.about_scroll -= cx.ui.input.scroll * 60.0;
        }
        self.about_scroll = self.about_scroll.clamp(0.0, max_scroll);
        let scroll = cx.ui.anim(id("about-scroll", 0), self.about_scroll, 22.0);

        let preset = &PRESETS[s.preset];
        let fade = cx.ui.anim_from(id("about-text", s.preset), 0.0, 1.0, 9.0);
        cx.ui.alpha = s.open * fade;
        // Inside the glass, clear of its rounded corners.
        cx.ui
            .set_clip(Some(Rect::new(r.x, r.y + 10.0, r.w, (r.h - 20.0).max(0.0))));
        let x = r.x + ABOUT_PAD;
        let mut y = r.y + 20.0 - scroll;
        let genre = GENRES[preset.genre].name.to_uppercase();
        cx.ui.text(&genre, x, y, 10.5, BOLD, alpha(cx.a1, 0.9));
        y += 17.0;
        let name = Rect::new(x, y, r.w - ABOUT_PAD * 2.0, 30.0);
        cx.ui.label(preset.name, name, 21.0, BOLD, TEXT, Align::Left);
        y = r.y + ABOUT_HEAD - scroll;
        for line in &s.what {
            cx.ui.text(line, x, y, WHAT_SIZE, MEDIUM, dim(0.92));
            y += WHAT_LINE;
        }
        y += ABOUT_GAP;
        for line in &s.from {
            cx.ui.text(line, x, y, FROM_SIZE, REGULAR, dim(0.68));
            y += FROM_LINE;
        }
        cx.ui.set_clip(None);

        cx.ui.alpha = s.open;
        if max_scroll > 0.0 {
            let track = r.h - 40.0;
            let th = (track * r.h / s.content).max(28.0);
            let ty = r.y + 20.0 + (track - th) * (scroll / max_scroll);
            cx.ui.rect(Rect::new(r.right() - 6.0, ty, 3.0, th), 2.0, white(0.22));
        }
        cx.ui.alpha = outer;
        r
    }

    fn hero(&mut self, cx: &mut Cx, w: f32, dock_top: f32, sheet: Option<&Sheet>) {
        let (a1, a2) = (cx.a1, cx.a2);

        // The three places music comes from. The demo track is not one of
        // them: it is the quiet link underneath, for when there is nothing
        // to play. One this system cannot use says what it needs instead of
        // what it does.
        let system_needs = cx.m.support.system_audio.err().map(|needs| format!("Needs {needs}"));
        let cards: [(Icon, &str, &str, &str, Action, bool); 3] = [
            (
                Icon::Music,
                "Open music",
                "Play files from your library",
                "O",
                Action::OpenFiles,
                true,
            ),
            (
                Icon::Monitor,
                "System audio",
                system_needs.as_deref().unwrap_or("Visualize whatever is playing"),
                "A",
                Action::StartSystem,
                system_needs.is_none(),
            ),
            (
                Icon::Mic,
                "Microphone",
                "React to the room",
                "M",
                Action::StartMic,
                true,
            ),
        ];
        // One row, even in the smallest window.
        let (ch, gap) = (132.0, 14.0);
        let n = cards.len() as f32;
        let cw = 204.0f32.min((w - 60.0 - gap * (n - 1.0)) / n);
        let grid_w = cw * n + gap * (n - 1.0);
        let grid_h = ch;

        // Everything has to fit between the top bar and the dock. A short
        // window first shrinks the logo, then closes the gap above the
        // cards, and at last gives up the line of tips. The demo link stays.
        let mut logo_h = (w * 0.105).clamp(84.0, 168.0);
        let (mut lead, mut tips) = (48.0, true);
        let mut short = logo_h + lead + grid_h + 68.0 - (dock_top - 94.0);
        if short > 0.0 {
            let cut = short.min(logo_h - 64.0);
            logo_h -= cut;
            short -= cut;
            let cut = short.min(lead - 28.0);
            lead -= cut;
            short -= cut;
            tips = short <= 0.0;
        }
        let logo_w = logo_h * logo::aspect(Logo::Full);
        let block_h = logo_h + lead + grid_h + if tips { 68.0 } else { 44.0 };
        let top = ((76.0 + dock_top - block_h) * 0.5).max(84.0);
        let gy = top + logo_h + lead;

        // The about sheet does not cover the landing: whatever of it the
        // sheet would hide moves right, as far as it must and no further
        // than the window allows, and moves back when the sheet closes.
        let target = match sheet {
            Some(s) if self.about_open => {
                let edge = ABOUT_X * 2.0 + s.rect.w;
                let mut need: f32 = 0.0;
                for (y, h, width) in [(top, logo_h, logo_w), (gy, grid_h, grid_w)] {
                    if y < s.rect.bottom() && y + h > s.rect.y {
                        need = need.max(edge - (w - width) * 0.5);
                    }
                }
                need.min((w - logo_w.max(grid_w)) * 0.5 - ABOUT_X).max(0.0)
            }
            _ => 0.0,
        };
        let mid = w * 0.5 + cx.ui.anim(id("hero-shift", 0), target, 14.0);

        // The logo, with a warm glow behind it.
        let mark = Rect::new(mid - logo_w * 0.5, top, logo_w, logo_h);
        cx.ui.shadow(
            Rect::new(
                mark.x + logo_w * 0.16,
                mark.y + logo_h * 0.3,
                logo_w * 0.68,
                logo_h * 0.4,
            ),
            logo_h,
            logo_h * 0.7,
            hex(0xf8db60, 0.26),
        );
        cx.ui.logo(Logo::Full, mark);

        let gx = mid - grid_w * 0.5;
        for (i, (icon, title, hint, key, action, enabled)) in cards.into_iter().enumerate() {
            let base = Rect::new(gx + (cw + gap) * i as f32, gy, cw, ch);
            let wid = id("hero-card", i);
            // A card this system cannot use stays in its place but does not
            // respond: its badge is clear glass instead of the palette's,
            // and its words are dimmed, all but the line saying what it needs.
            let hit = if enabled {
                cx.ui.interact(wid, base)
            } else {
                Hit::default()
            };
            let (hv, pr) = cx.hover_anim(wid, &hit);
            let r = Rect::new(base.x, base.y - 4.0 * hv + 2.0 * pr, base.w, base.h);
            cx.ui.shadow(r, 26.0, 24.0, alpha(a2, 0.28 * hv));
            cx.ui.glass(r, 26.0, pane().glow(hv));
            let badge = Rect::new(r.x + 18.0, r.y + 18.0, 40.0, 40.0);
            if enabled {
                cx.ui.glass(badge, 20.0, stained(a1, a2).glow(hv));
                cx.ui.icon(icon, badge.cx(), badge.cy(), 22.0, INK);
            } else {
                cx.ui.glass(badge, 20.0, lens(0.0, 0.0));
                cx.ui.icon(icon, badge.cx(), badge.cy(), 22.0, dim(0.4));
            }
            // Keyboard hint.
            let kr = Rect::new(r.right() - 18.0 - 24.0, r.y + 18.0, 24.0, 22.0);
            cx.ui.rect_bordered(kr, 6.0, white(0.06), 1.0, white(0.14));
            let key_ink = dim(if enabled { 0.6 } else { 0.3 });
            cx.ui.label(key, kr, 11.5, SEMIBOLD, key_ink, Align::Center);
            cx.ui.label(
                title,
                Rect::new(r.x + 18.0, r.y + 70.0, r.w - 36.0, 22.0),
                15.5,
                SEMIBOLD,
                if enabled { TEXT } else { dim(0.5) },
                Align::Left,
            );
            cx.ui.label(
                hint,
                Rect::new(r.x + 18.0, r.y + 93.0, r.w - 36.0, 20.0),
                12.5,
                REGULAR,
                dim(0.6),
                Align::Left,
            );
            if hit.clicked {
                cx.out.push(action);
            }
        }
        let mut y = gy + grid_h + 22.0;
        if tips {
            cx.ui.label(
                "Drop audio files anywhere  ·  press ? for shortcuts",
                Rect::new(mid - w * 0.5, y, w, 20.0),
                12.5,
                REGULAR,
                dim(0.45),
                Align::Center,
            );
            y += 24.0;
        }

        // The demo track: a text link, as quiet as the line above it until
        // the pointer finds it.
        let (ask, link, size) = ("Nothing to play?", "Try the demo track", 12.5);
        let ask_w = cx.ui.text_width(ask, size, REGULAR);
        let link_w = cx.ui.text_width(link, size, MEDIUM);
        let x = mid - (ask_w + 5.0 + link_w) * 0.5;
        cx.ui
            .label(ask, Rect::new(x, y, ask_w, 20.0), size, REGULAR, dim(0.45), Align::Left);
        let lr = Rect::new(x + ask_w + 5.0, y, link_w, 20.0);
        if cx.link("hero-demo", link, lr, size, "Demo track (D)") {
            cx.out.push(Action::StartDemo);
        }
    }

    fn dock(&mut self, cx: &mut Cx, dock: Rect) {
        let m = cx.m;
        let (a1, a2) = (cx.a1, cx.a2);
        cx.ui.glass(dock, 30.0, pane());

        // ---- seek row -------------------------------------------------------
        let bar = Rect::new(dock.x + 64.0, dock.y + 12.0, dock.w - 128.0, 18.0);
        let left = Rect::new(dock.x + 12.0, bar.y, 44.0, bar.h);
        let right = Rect::new(dock.right() - 56.0, bar.y, 44.0, bar.h);
        match m.source {
            Source::Player => {
                let seekable = m.duration > 0.0;
                let wid = id("seek", 0);
                let hit = if seekable {
                    cx.ui.interact(wid, bar.inset(-5.0))
                } else {
                    Hit::default()
                };
                let (hv, _) = cx.hover_anim(wid, &hit);
                let mut frac = if seekable {
                    (m.position / m.duration).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };
                if hit.held || hit.clicked {
                    // Scrub: preview while dragging, commit on release.
                    frac = ((cx.ui.input.mouse.0 - bar.x) / bar.w).clamp(0.0, 1.0);
                    if hit.clicked || cx.ui.input.released {
                        cx.out.push(Action::Seek(frac));
                    }
                }
                let th = 4.0 + 2.0 * hv;
                let track = Rect::new(bar.x, bar.cy() - th * 0.5, bar.w, th);
                cx.ui.rect(track, th, white(0.16));
                if frac > 0.0 {
                    cx.ui
                        .gradient(Rect::new(track.x, track.y, track.w * frac, th), th, a1, a2, false);
                }
                if hv > 0.01 {
                    let k = 14.0 * hv;
                    let knob = Rect::new(bar.x + bar.w * frac - k * 0.5, bar.cy() - k * 0.5, k, k);
                    cx.ui.glass(knob, k, bead().glow(hv));
                }
                let shown = if seekable { frac as f64 * m.duration } else { m.position };
                cx.ui
                    .label(&fmt_time(shown), left, 12.0, MEDIUM, dim(0.7), Align::Right);
                if seekable {
                    cx.ui
                        .label(&fmt_time(m.duration), right, 12.0, MEDIUM, dim(0.7), Align::Left);
                }
            }
            Source::None => {
                cx.ui
                    .rect(Rect::new(bar.x, bar.cy() - 2.0, bar.w, 4.0), 4.0, white(0.10));
            }
            _ => {
                // Live sources have no timeline: show a miniature spectrum instead.
                let n = ((bar.w / 7.0) as usize).clamp(16, 160);
                let step = bar.w / n as f32;
                for i in 0..n {
                    let f = i as f32 / n as f32;
                    let bin = ((0.02 + f * 0.9) * m.spectrum.len() as f32) as usize;
                    let v = m.spectrum.get(bin).copied().unwrap_or(0) as f32 / 255.0;
                    let bh = 2.0 + v * 15.0;
                    let r = Rect::new(
                        bar.x + step * i as f32 + step * 0.2,
                        bar.cy() - bh * 0.5,
                        step * 0.6,
                        bh,
                    );
                    cx.ui.rect(r, 2.0, alpha(mix(a1, a2, f), 0.55 + 0.45 * v));
                }
                let tag = if m.source == Source::Demo { "DEMO" } else { "LIVE" };
                cx.ui.label(tag, left, 10.5, BOLD, alpha(a1, 0.9), Align::Right);
            }
        }

        let cy = dock.y + 61.0;

        // ---- transport (center) ----------------------------------------------
        let has_queue = m.tracks.len() > 1 || (m.source != Source::Player && !m.tracks.is_empty());
        if cx.icon_button(
            "prev",
            dock.cx() - 52.0,
            cy,
            36.0,
            Icon::Prev,
            "Previous (B)",
            Style::Bare,
            has_queue,
        ) {
            cx.out.push(Action::Prev);
        }
        let live = matches!(m.source, Source::System | Source::Mic);
        let play_icon = if live {
            Icon::Stop
        } else if m.playing {
            Icon::Pause
        } else {
            Icon::Play
        };
        let play_tip = if live {
            "Stop listening (Space)"
        } else if m.playing {
            "Pause (Space)"
        } else {
            "Play (Space)"
        };
        if cx.icon_button("play", dock.cx(), cy, 46.0, play_icon, play_tip, Style::Solid, true) {
            cx.out.push(Action::TogglePlay);
        }
        if cx.icon_button(
            "next",
            dock.cx() + 52.0,
            cy,
            36.0,
            Icon::Next,
            "Next (N)",
            Style::Bare,
            has_queue,
        ) {
            cx.out.push(Action::Next);
        }

        // ---- sources, volume, queue (right) -----------------------------------
        let mut x = dock.right() - 16.0 - 17.0;
        if cx.icon_button(
            "queue",
            x,
            cy,
            34.0,
            Icon::List,
            "Queue (Q)",
            if self.queue_open { Style::Accent } else { Style::Bare },
            true,
        ) {
            cx.out.push(Action::TogglePanel(Panel::Queue));
        }
        x -= 17.0 + 12.0;
        let compact = dock.w < 900.0;
        // While buttercandy listens, these two are the system's volume and
        // say so. Where the system's cannot be set they are dimmed, and say
        // why instead.
        let volume = m.volume;
        if !compact {
            let vol = Rect::new(x - 84.0, cy - 9.0, 84.0, 18.0);
            let shown = if volume.muted { 0.0 } else { volume.level };
            let tip = match volume.locked {
                Some(why) => {
                    cx.locked_slider(vol);
                    why
                }
                None => {
                    if let Some(v) = cx.slider("volume", vol, shown) {
                        cx.out.push(Action::SetVolume(v));
                    }
                    if volume.system {
                        "System volume (↑ ↓)"
                    } else {
                        "Volume (↑ ↓)"
                    }
                }
            };
            cx.resting_tip("volume", vol, tip);
            x -= 84.0 + 10.0;
        }
        x -= 17.0;
        let vol_icon = if volume.muted || volume.level <= 0.001 {
            Icon::Mute
        } else {
            Icon::Volume
        };
        let mute_tip = match volume.locked {
            Some(why) => why,
            None if volume.system => "Mute the system",
            None => "Mute",
        };
        if cx.icon_button(
            "mute",
            x,
            cy,
            34.0,
            vol_icon,
            mute_tip,
            Style::Bare,
            volume.locked.is_none(),
        ) {
            cx.out.push(Action::ToggleMute);
        }
        x -= 17.0 + 9.0;
        cx.ui.rect(Rect::new(x, cy - 11.0, 1.0, 22.0), 0.0, white(0.14));
        x -= 9.0 + 17.0;
        // The demo track has no button here: the landing screen offers it,
        // and D starts it from anywhere. A source this system cannot use is
        // disabled, and its tip says what it needs.
        let system_needs = m
            .support
            .system_audio
            .err()
            .map(|needs| format!("System audio needs {needs}"));
        let sources = [
            (
                "src-mic",
                Icon::Mic,
                "Microphone (M)",
                Source::Mic,
                Action::StartMic,
                true,
            ),
            (
                "src-system",
                Icon::Monitor,
                system_needs.as_deref().unwrap_or("System audio (A)"),
                Source::System,
                Action::StartSystem,
                system_needs.is_none(),
            ),
            (
                "src-files",
                Icon::Music,
                "Open music (O)",
                Source::Player,
                Action::OpenFiles,
                true,
            ),
        ];
        for (key, icon, tip, source, action, enabled) in sources {
            let style = if m.source == source { Style::Accent } else { Style::Bare };
            if cx.icon_button(key, x, cy, 34.0, icon, tip, style, enabled) {
                cx.out.push(action);
            }
            x -= 38.0;
        }
        let right_edge = x + 38.0 - 17.0 - 12.0;

        // ---- now playing (left) ------------------------------------------------
        let art = Rect::new(dock.x + 16.0, cy - 21.0, 42.0, 42.0);
        if m.has_art && m.source == Source::Player {
            cx.ui.art(art, 10.0, 1.0);
            cx.ui.rect_bordered(art, 10.0, CLEAR, 1.0, white(0.14));
        } else {
            cx.ui.glass(art, 10.0, stained(a1, a2));
            let icon = match m.source {
                Source::System => Icon::Monitor,
                Source::Mic => Icon::Mic,
                Source::Demo => Icon::Wave,
                _ => Icon::Music,
            };
            cx.ui.icon(icon, art.cx(), art.cy(), 22.0, INK);
        }
        let text_x = art.right() + 12.0;
        let text_w = (right_edge.min(dock.cx() - 86.0) - text_x).max(40.0);
        let single = m.subtitle.is_empty();
        let ty = if single { cy - 10.0 } else { cy - 19.0 };
        cx.ui.label(
            m.title,
            Rect::new(text_x, ty, text_w, 20.0),
            14.0,
            SEMIBOLD,
            TEXT,
            Align::Left,
        );
        if !single {
            cx.ui.label(
                m.subtitle,
                Rect::new(text_x, cy + 1.0, text_w, 18.0),
                12.5,
                REGULAR,
                dim(0.62),
                Align::Left,
            );
        }
    }

    fn queue(&mut self, cx: &mut Cx, base: Rect) -> Rect {
        let m = cx.m;
        let (a1, a2) = (cx.a1, cx.a2);
        let t = cx.ui.anim_from(id("queue-open", 0), 0.0, 1.0, 16.0);
        let r = slid(base, 24.0 * (1.0 - t));
        let outer = cx.ui.alpha;
        cx.ui.alpha = outer * t;
        cx.ui.glass(r, Panel::Queue.radius(), pane());

        cx.ui.text("Queue", r.x + 18.0, r.y + 14.0, 15.5, SEMIBOLD, TEXT);
        if !m.tracks.is_empty() {
            let count = format!("{} track{}", m.tracks.len(), if m.tracks.len() == 1 { "" } else { "s" });
            cx.ui.text(&count, r.x + 74.0, r.y + 17.0, 12.5, REGULAR, dim(0.55));
        }
        if cx.icon_button(
            "queue-add",
            r.right() - 35.0,
            r.y + 26.0,
            30.0,
            Icon::Plus,
            "Add files (O)",
            Style::Bare,
            true,
        ) {
            cx.out.push(Action::OpenFiles);
        }
        if !m.tracks.is_empty() {
            let clear = Rect::new(r.right() - 107.0, r.y + 13.0, 50.0, 26.0);
            let wid = id("queue-clear", 0);
            let hit = cx.ui.interact(wid, clear);
            let (hv, _) = cx.hover_anim(wid, &hit);
            cx.ui.rect(clear, 13.0, white(0.06 + 0.08 * hv));
            cx.ui
                .label("Clear", clear, 12.0, SEMIBOLD, dim(0.65 + 0.35 * hv), Align::Center);
            if hit.clicked {
                cx.out.push(Action::ClearQueue);
            }
        }

        let list = Rect::new(r.x + 8.0, r.y + 50.0, r.w - 16.0, r.h - 60.0);
        if m.tracks.is_empty() {
            cx.ui.icon(Icon::Music, list.cx(), list.cy() - 30.0, 34.0, dim(0.3));
            cx.ui.label(
                "Nothing queued",
                Rect::new(list.x, list.cy() - 4.0, list.w, 22.0),
                14.5,
                SEMIBOLD,
                dim(0.75),
                Align::Center,
            );
            cx.ui.label(
                "Drop audio files here, or press O",
                Rect::new(list.x, list.cy() + 18.0, list.w, 20.0),
                12.5,
                REGULAR,
                dim(0.5),
                Align::Center,
            );
            cx.ui.alpha = outer;
            return r;
        }

        let row_h = 46.0;
        let content = m.tracks.len() as f32 * row_h;
        let max_scroll = (content - list.h).max(0.0);
        if cx.ui.hovered(list) {
            self.queue_scroll -= cx.ui.input.scroll * 60.0;
        }
        self.queue_scroll = self.queue_scroll.clamp(0.0, max_scroll);
        let scroll = cx.ui.anim(id("queue-scroll", 0), self.queue_scroll, 22.0);

        cx.ui.set_clip(Some(list));
        for (i, track) in m.tracks.iter().enumerate() {
            let row = Rect::new(list.x, list.y + i as f32 * row_h - scroll, list.w, row_h);
            if row.bottom() < list.y || row.y > list.bottom() {
                continue;
            }
            let current = m.current == Some(i);
            // The remove button is interacted with first so it wins the click.
            let rm_c = (row.right() - 20.0, row.cy());
            let row_hover = cx.ui.hovered(row);
            let mut removed = false;
            if row_hover {
                let rm = Rect::new(rm_c.0 - 13.0, rm_c.1 - 13.0, 26.0, 26.0);
                let hit = cx.ui.interact(id("queue-rm", i), rm);
                cx.ui.rect(rm, 13.0, white(if hit.hover { 0.14 } else { 0.0 }));
                cx.ui.icon(
                    Icon::Close,
                    rm_c.0,
                    rm_c.1,
                    14.0,
                    dim(if hit.hover { 1.0 } else { 0.55 }),
                );
                removed = hit.clicked;
            }
            let wid = id("queue-row", i);
            let hit = cx.ui.interact(wid, row);
            let (hv, _) = cx.hover_anim(wid, &hit);
            if current {
                cx.ui
                    .gradient(row.inset(1.0), 12.0, alpha(a1, 0.16), alpha(a2, 0.16), false);
            } else if hv > 0.0 {
                cx.ui.rect(row.inset(1.0), 12.0, white(0.06 * hv));
            }
            let num = Rect::new(row.x + 6.0, row.y, 26.0, row.h);
            if current {
                // A tiny equalizer marks the playing track.
                for b in 0..3 {
                    let bin = m.spectrum.len() * (b * 2 + 1) / 12;
                    let v = if m.playing {
                        m.spectrum.get(bin).copied().unwrap_or(0) as f32 / 255.0
                    } else {
                        0.15
                    };
                    let bh = 3.0 + v * 12.0;
                    cx.ui.rect(
                        Rect::new(num.cx() - 6.0 + b as f32 * 5.0, num.cy() + 7.0 - bh, 3.0, bh),
                        1.5,
                        mix(a1, a2, b as f32 * 0.5),
                    );
                }
            } else {
                cx.ui
                    .label(&(i + 1).to_string(), num, 12.0, MEDIUM, dim(0.42), Align::Center);
            }
            let tx = row.x + 38.0;
            let tw = row.w - 38.0 - 52.0;
            let color = if current { TEXT } else { dim(0.86) };
            if track.artist.is_empty() {
                cx.ui.label(
                    &track.title,
                    Rect::new(tx, row.y, tw, row.h),
                    13.5,
                    MEDIUM,
                    color,
                    Align::Left,
                );
            } else {
                cx.ui.label(
                    &track.title,
                    Rect::new(tx, row.y + 5.0, tw, 19.0),
                    13.5,
                    MEDIUM,
                    color,
                    Align::Left,
                );
                cx.ui.label(
                    &track.artist,
                    Rect::new(tx, row.y + 23.0, tw, 17.0),
                    12.0,
                    REGULAR,
                    dim(0.52),
                    Align::Left,
                );
            }
            if !row_hover && let Some(d) = track.duration {
                cx.ui.label(
                    &fmt_time(d),
                    Rect::new(row.right() - 50.0, row.y, 42.0, row.h),
                    12.0,
                    REGULAR,
                    dim(0.5),
                    Align::Right,
                );
            }
            if removed {
                cx.out.push(Action::RemoveIndex(i));
            } else if hit.clicked {
                cx.out.push(Action::PlayIndex(i));
            }
        }
        cx.ui.set_clip(None);

        // Scrollbar.
        if max_scroll > 0.0 {
            let th = (list.h * list.h / content).max(28.0);
            let ty = list.y + (list.h - th) * (scroll / max_scroll);
            cx.ui.rect(Rect::new(r.right() - 6.0, ty, 3.0, th), 2.0, white(0.22));
        }
        cx.ui.alpha = outer;
        r
    }

    /// What every panel has besides what it shows: glass to drag it by, and
    /// while the pointer is on it, a button that closes it. This comes after
    /// the panel's own controls, so that a press on one of those is theirs.
    fn panel_frame(&mut self, cx: &mut Cx, panel: Panel, r: Rect) {
        let on = self.panels.under() == Some(panel);
        let shown = cx
            .ui
            .anim_from(id("panel-close", panel as usize), 0.0, on as u32 as f32, 18.0);
        if shown > 0.004 {
            let outer = cx.ui.alpha;
            cx.ui.alpha = outer * shown;
            let button = panel.close_button(r);
            let (key, tip) = (format!("close-{}", panel.name()), format!("Close ({})", panel.key()));
            let (x, y) = (button.cx(), button.cy());
            if cx.icon_button(&key, x, y, button.w, Icon::Close, &tip, Style::Glass, true) {
                cx.out.push(Action::TogglePanel(panel));
            }
            cx.ui.alpha = outer;
        }

        let hit = cx.ui.grasp(id("panel", panel as usize), r);
        if hit.pressed {
            self.panels.hold();
        }
        if self.panels.held(panel) {
            cx.ui.pointer = Pointer::Grabbing;
        } else if hit.hover && cx.ui.pointer == Pointer::Arrow {
            cx.ui.pointer = Pointer::Grab;
        }
        if cx.ui.input.released {
            match self.panels.release(panel) {
                Release::Moved => self.toast("Double-click a panel to put it back"),
                Release::Twice if cx.m.settings.places.of(panel).is_some() => {
                    self.panels.put_back(panel);
                    cx.out.push(Action::MovePanel(panel, None));
                }
                Release::Twice | Release::Nothing => {}
            }
        }
    }

    fn popover_frame(&mut self, cx: &mut Cx, key: &str, base: Rect) -> Rect {
        let t = cx.ui.anim_from(id(key, 0), 0.0, 1.0, 20.0);
        let r = Rect::new(base.x, base.y - (1.0 - t) * 8.0, base.w, base.h);
        cx.ui.alpha *= t;
        cx.ui.glass(r, 26.0, reading_pane());
        r
    }

    fn palette_popover(&mut self, cx: &mut Cx, base: Rect, cols: usize) {
        let outer = cx.ui.alpha;
        let r = self.popover_frame(cx, "pop-palette", base);
        cx.ui.text("Palette", r.x + 16.0, r.y + 13.0, 13.0, SEMIBOLD, dim(0.6));
        // Its columns are filled one after the other.
        let rows = PALETTES.len().div_ceil(cols);
        // Names line up after the longest string of beads.
        let most = PALETTES.iter().map(|p| p.stops.len()).max().unwrap_or(0);
        for (i, pal) in PALETTES.iter().enumerate() {
            let (col, line) = ((i / rows) as f32, (i % rows) as f32);
            let row = Rect::new(
                r.x + 8.0 + col * (PALETTE_COL + 4.0),
                r.y + PALETTE_HEAD + line * PALETTE_ROW,
                PALETTE_COL,
                PALETTE_ROW - 2.0,
            );
            let wid = id("palette-row", i);
            let hit = cx.ui.interact(wid, row);
            let (hv, _) = cx.hover_anim(wid, &hit);
            let on = i == cx.m.palette;
            cx.ui.rect(row, 12.0, white(if on { 0.10 } else { 0.07 * hv }));
            // The palette as a string of beads.
            for (j, stop) in pal.stops.iter().enumerate().rev() {
                let d = 18.0;
                let bx = row.x + 10.0 + j as f32 * 11.0;
                let bead = Rect::new(bx, row.cy() - d * 0.5, d, d);
                cx.ui.rect_bordered(bead, d, hex(*stop, 1.0), 1.5, hex(0x1a1424, 1.0));
            }
            let lx = row.x + 10.0 + most as f32 * 11.0 + 16.0;
            cx.ui.label(
                pal.name,
                Rect::new(lx, row.y, row.right() - lx - 34.0, row.h),
                13.5,
                if on { SEMIBOLD } else { MEDIUM },
                dim(if on { 1.0 } else { 0.8 + 0.2 * hv }),
                Align::Left,
            );
            if on {
                cx.ui.icon(Icon::Check, row.right() - 20.0, row.cy(), 16.0, cx.a1);
            }
            if hit.clicked && !on {
                cx.out.push(Action::SetPalette(i));
            }
        }

        // From the palette as it was made, at one end, to all the colors
        // that go with it.
        let extend = cx.m.settings.extend;
        let top = r.bottom() - PALETTE_FOOT;
        cx.ui
            .rect(Rect::new(r.x + 16.0, top + 3.0, r.w - 32.0, 1.0), 0.0, white(0.08));
        let y = top + 15.0;
        cx.ui.text("Extended colors", r.x + 16.0, y, 13.0, SEMIBOLD, dim(0.86));
        let value = if extend > 0.0 {
            format!("{:.0}%", extend * 100.0)
        } else {
            "Off".into()
        };
        let value_w = 44.0;
        cx.ui.label(
            &value,
            Rect::new(r.right() - 16.0 - value_w, y, value_w, 17.0),
            12.5,
            MEDIUM,
            dim(0.55),
            Align::Right,
        );
        let x = r.x + 136.0;
        let track = Rect::new(x, y - 0.5, r.right() - 16.0 - value_w - x, 18.0);
        if let Some(v) = cx.slider("extend", track, extend) {
            cx.out.push(Action::SetExtend(v));
        }
        // The colors in play, and another set of them.
        let y = top + 54.0;
        let step = (r.w - 96.0) / (COLORS_SHOWN - 1) as f32;
        for (i, c) in cx.m.colors.iter().enumerate().rev() {
            let d = 18.0;
            let bead = Rect::new(r.x + 16.0 + i as f32 * step, y - d * 0.5, d, d);
            cx.ui
                .rect_bordered(bead, d, [c[0], c[1], c[2], 1.0], 1.5, hex(0x1a1424, 1.0));
        }
        if cx.icon_button(
            "new-colors",
            r.right() - 31.0,
            y,
            30.0,
            Icon::Die,
            "New colors (P)",
            Style::Bare,
            extend > 0.0,
        ) {
            cx.out.push(Action::NewColors);
        }
        cx.ui.alpha = outer;
    }

    /// The button that names the genre on screen and drops down the list of
    /// genres. (The G key steps to the next genre instead.)
    fn genre_button(&mut self, cx: &mut Cx, r: Rect, name: &str) {
        self.genre_anchor = Some(r);
        let open = self.popover == Popover::Genre;
        let wid = id("genre", 0);
        let hit = cx.ui.interact(wid, r);
        let (hv, pr) = cx.hover_anim(wid, &hit);
        // Lit while its list is down, as if the pointer were still on it.
        let lit = hv.max(cx.ui.anim(id("genre-lit", 0), open as u32 as f32, 18.0));
        cx.ui.glass(r, 20.0, lens(lit, pr).frost(0.22));
        cx.ui.label(
            name,
            Rect::new(r.x + 16.0, r.y, r.w - 46.0, r.h),
            13.0,
            SEMIBOLD,
            dim(0.78 + 0.22 * lit),
            Align::Center,
        );
        cx.ui.icon(
            Icon::ChevronDown,
            r.right() - 19.0,
            r.cy(),
            15.0,
            dim(0.55 + 0.45 * lit),
        );
        cx.tip(
            wid,
            &hit,
            r,
            if open { "" } else { "Choose a genre (G for the next)" },
            true,
        );
        if hit.clicked {
            self.toggle(Popover::Genre);
        }
    }

    /// The genres, in a list that unrolls downward from the genre button and
    /// rolls back up once one is picked or the list is dismissed. The genre
    /// on screen wears the stained glass that the preset on screen wears in
    /// the tab bar.
    fn genre_list(&mut self, cx: &mut Cx) {
        let open = self.popover == Popover::Genre;
        let t = cx.ui.anim_from(
            id("genre-open", 0),
            0.0,
            open as u32 as f32,
            if open { 18.0 } else { 24.0 },
        );
        let Some(anchor) = self.genre_anchor else {
            return;
        };
        if t <= 0.004 {
            return;
        }
        let full = genre_list_rect(cx.ui, anchor);
        let r = Rect::new(full.x, full.y, full.w, full.h * t);
        let outer = cx.ui.alpha;
        cx.ui.alpha *= (t * 2.5).min(1.0);
        cx.ui
            .glass(r, (r.h * 0.5).min(20.0), reading_pane().bevel((r.h * 0.5).min(16.0)));
        // While it moves, the rows show only where the glass already is:
        // above its lower margin, which keeps them inside its rounded corners.
        let moving = t < 1.0;
        if moving {
            cx.ui
                .set_clip(Some(Rect::new(r.x, r.y, r.w, (r.h - GENRE_PAD).max(0.0))));
        }
        let current = PRESETS[cx.m.preset.min(PRESETS.len() - 1)].genre;
        for (g, genre) in GENRES.iter().enumerate() {
            let row = Rect::new(
                full.x + GENRE_PAD,
                full.y + GENRE_PAD + g as f32 * GENRE_ROW,
                full.w - GENRE_PAD * 2.0,
                GENRE_ROW - 2.0,
            );
            let wid = id("genre-row", g);
            // Only an open list answers the pointer, not one rolling up.
            let hit = if open { cx.ui.interact(wid, row) } else { Hit::default() };
            let (hv, _) = cx.hover_anim(wid, &hit);
            let on = g == current;
            let radius = 20.0 - GENRE_PAD;
            if on {
                cx.ui.glass(row, radius, stained(cx.a1, cx.a2).shadow(0.35));
            } else if hv > 0.0 {
                cx.ui.rect(row, radius, white(0.07 * hv));
            }
            cx.ui.label(
                genre.name,
                Rect::new(row.x + 14.0, row.y, row.w - 54.0, row.h),
                13.5,
                if on { SEMIBOLD } else { MEDIUM },
                if on { INK } else { dim(0.8 + 0.2 * hv) },
                Align::Left,
            );
            // How many presets it holds.
            cx.ui.label(
                &presets::in_genre(g).count().to_string(),
                Rect::new(row.right() - 40.0, row.y, 26.0, row.h),
                12.0,
                MEDIUM,
                if on { alpha(INK, 0.6) } else { dim(0.42 + 0.2 * hv) },
                Align::Right,
            );
            if hit.clicked {
                if !on {
                    cx.out.push(Action::SetGenre(g));
                }
                self.popover = Popover::None;
            }
        }
        if moving {
            cx.ui.set_clip(None);
        }
        cx.ui.alpha = outer;
    }

    fn settings_popover(&mut self, cx: &mut Cx, base: Rect) {
        let outer = cx.ui.alpha;
        let r = self.popover_frame(cx, "pop-settings", base);
        let s = cx.m.settings;
        let (x, w) = (r.x + 18.0, r.w - 36.0);
        let mut y = r.y + 16.0;

        let heading = |cx: &mut Cx, y: f32, label: &str, value: &str| {
            cx.ui.text(label, x, y, 13.0, SEMIBOLD, dim(0.86));
            if !value.is_empty() {
                cx.ui
                    .label(value, Rect::new(x, y, w, 17.0), 12.5, MEDIUM, dim(0.55), Align::Right);
            }
        };

        heading(cx, y, "Sensitivity", &format!("{:.1}×", s.sensitivity));
        if let Some(v) = cx.slider(
            "sensitivity",
            Rect::new(x, y + 24.0, w, 18.0),
            (s.sensitivity - 0.25) / 2.75,
        ) {
            cx.out.push(Action::SetSensitivity(0.25 + v * 2.75));
        }
        y += 56.0;

        heading(cx, y, "Reactivity", &format!("{:.0}%", s.reactivity * 100.0));
        if let Some(v) = cx.slider("reactivity", Rect::new(x, y + 24.0, w, 18.0), s.reactivity) {
            cx.out.push(Action::SetReactivity(v));
        }
        y += 56.0;

        heading(cx, y, "Glow", &format!("{:.0}%", s.glow * 100.0));
        if let Some(v) = cx.slider("glow", Rect::new(x, y + 24.0, w, 18.0), s.glow / 2.0) {
            cx.out.push(Action::SetGlow(v * 2.0));
        }
        y += 56.0;

        // From clear glass at one end to clouded, nearly opaque at the other.
        heading(cx, y, "Glass frost", &format!("{:.0}%", s.glass_frost * 100.0));
        if let Some(v) = cx.slider("glass-frost", Rect::new(x, y + 24.0, w, 18.0), s.glass_frost) {
            cx.out.push(Action::SetGlassFrost(v));
        }
        y += 56.0;

        heading(cx, y, "Auto-cycle presets", "");
        let cycles = [0u32, 15, 30, 60];
        let sel = cycles.iter().position(|c| *c == s.auto_cycle);
        if let Some(i) = cx.segmented(
            "cycle",
            Rect::new(x, y + 24.0, w, 30.0),
            &["Off", "15 s", "30 s", "60 s"],
            sel,
        ) {
            cx.out.push(Action::SetAutoCycle(cycles[i]));
        }
        y += 66.0;

        // The render resolution, from a quarter of the window's up to all of
        // it, in steps of 5%.
        heading(cx, y, "Graphics quality", &format!("{:.0}%", s.render_scale * 100.0));
        let at = (s.render_scale - 0.25) / 0.75;
        if let Some(v) = cx.stepped_slider("quality", Rect::new(x, y + 24.0, w, 18.0), at, 15) {
            cx.out.push(Action::SetRenderScale(0.25 + v * 0.75));
        }
        y += 56.0;

        // One step per frame a second, up to the fastest rate that can be
        // held on this display, and then one more: the top of the slider
        // sets no target at all, and the display paces the picture.
        let most = cx.m.display_hz.map_or(240, max_target_fps);
        let held = s.target_fps > 0 && s.target_fps <= most;
        let value = match cx.m.display_hz {
            _ if held => format!("{} fps", s.target_fps),
            Some(hz) => format!("Display · {hz} Hz"),
            None => "Display rate".into(),
        };
        heading(cx, y, "Target frame rate", &value);
        let steps = most - MIN_TARGET_FPS + 1;
        let at = if held {
            (s.target_fps - MIN_TARGET_FPS) as f32 / steps as f32
        } else {
            1.0
        };
        if let Some(v) = cx.stepped_slider("target-fps", Rect::new(x, y + 24.0, w, 18.0), at, steps) {
            let fps = MIN_TARGET_FPS + (v * steps as f32).round() as u32;
            cx.out.push(Action::SetTargetFps(if fps <= most { fps } else { 0 }));
        }
        y += 58.0;

        heading(cx, y + 3.0, "Show frame rate", "");
        if cx.switch(
            "fps-switch",
            Rect::new(r.right() - 18.0 - 40.0, y, 40.0, 24.0),
            s.show_fps,
        ) {
            cx.out.push(Action::ToggleFps);
        }

        // Updates, with the version and any news of a newer one on a line
        // of its own below, which ends in a link to check at once, switch
        // or no switch: a build from source has none of it.
        if cx.m.updates {
            y += 40.0;
            heading(cx, y + 3.0, "Update automatically", "");
            if cx.switch(
                "update-switch",
                Rect::new(r.right() - 18.0 - 40.0, y, 40.0, 24.0),
                s.auto_update,
            ) {
                cx.out.push(Action::ToggleAutoUpdate);
            }
            let size = 11.5;
            let mut note = Rect::new(x, y + 30.0, w, 15.0);
            let end = match cx.m.update_check {
                UpdateCheck::Ready => Some("Check now"),
                UpdateCheck::Checking => Some("Checking…"),
                UpdateCheck::Installed => None,
            };
            if let Some(end) = end {
                let end_w = cx.ui.text_width(end, size, MEDIUM);
                let at = Rect::new(note.right() - end_w, note.y, end_w, note.h);
                note.w -= end_w + 12.0;
                if cx.m.update_check == UpdateCheck::Checking {
                    cx.ui.label(end, at, size, MEDIUM, dim(0.5), Align::Left);
                } else if cx.link("update-check", end, at, size, "") {
                    cx.out.push(Action::CheckForUpdates);
                }
            }
            cx.ui
                .label(cx.m.version_note, note, size, MEDIUM, dim(0.5), Align::Left);
        }
        cx.ui.alpha = outer;
    }

    fn help(&mut self, cx: &mut Cx, base: Rect) -> Rect {
        let outer = cx.ui.alpha;
        let t = cx.ui.anim_from(id("help-open", 0), 0.0, 1.0, 16.0);
        cx.ui.alpha = outer * t;
        let (w, h) = cx.ui.size;
        cx.ui.rect(Rect::new(0.0, 0.0, w, h), 0.0, [0.0, 0.0, 0.0, 0.5]);
        let r = Rect::new(base.x, base.y - (1.0 - t) * 10.0, base.w, base.h);
        cx.ui.glass(r, Panel::Help.radius(), reading_pane());
        cx.ui
            .text("Keyboard shortcuts", r.x + 26.0, r.y + 22.0, 19.0, BOLD, TEXT);
        let rows = SHORTCUTS.len().div_ceil(2);
        let col_w = (r.w - 52.0) * 0.5;
        for (i, (key, what)) in SHORTCUTS.iter().enumerate() {
            let (col, row) = (i / rows, i % rows);
            let x = r.x + 26.0 + col as f32 * col_w;
            let y = r.y + 70.0 + row as f32 * 34.0;
            let kw = cx.ui.text_width(key, 12.0, SEMIBOLD) + 18.0;
            let kr = Rect::new(x, y, kw.max(30.0), 24.0);
            cx.ui.rect_bordered(kr, 7.0, white(0.07), 1.0, white(0.16));
            cx.ui.label(key, kr, 12.0, SEMIBOLD, dim(0.9), Align::Center);
            cx.ui.label(
                what,
                Rect::new(x + 76.0, y, col_w - 84.0, 24.0),
                13.0,
                REGULAR,
                dim(0.72),
                Align::Left,
            );
        }
        cx.ui.alpha = outer;
        r
    }

    fn draw_toasts(&mut self, cx: &mut Cx, w: f32, dock_top: f32, dt: f32) {
        for t in &mut self.toasts {
            t.1 += dt;
        }
        self.toasts.retain(|t| t.1 < t.2);
        let mut y = dock_top - 16.0;
        for (i, (text, age, life)) in self.toasts.iter().enumerate().rev() {
            let fade = (age / 0.18).min(1.0) * ((life - age) / 0.45).clamp(0.0, 1.0);
            let slide = cx.ui.anim_from(id(text, 0xbeef + i), 10.0, 0.0, 18.0);
            let tw = cx.ui.text_width(text, 13.5, MEDIUM);
            let r = Rect::new((w - tw) * 0.5 - 18.0, y - 38.0 + slide, tw + 36.0, 38.0);
            cx.ui.alpha = fade;
            cx.ui.glass(r, 19.0, reading_pane());
            cx.ui.label(text, r, 13.5, MEDIUM, TEXT, Align::Center);
            y -= 46.0;
        }
        cx.ui.alpha = 1.0;
    }
}

/// The dock, at the foot of a window `w` by `h`, `pad` from its edges.
fn dock_rect(w: f32, h: f32, pad: f32) -> Rect {
    let dock_w = (w - pad * 2.0).min(1080.0);
    Rect::new((w - dock_w) * 0.5, h - pad - 92.0, dock_w, 92.0)
}

/// The palette picker, under its button in a window `w` by `h`, and its
/// number of columns: two, or three where two would reach down to the dock.
pub(super) fn palettes_rect(w: f32, h: f32) -> (Rect, usize) {
    let sized = |cols: usize| {
        let pw = 8.0 + cols as f32 * (PALETTE_COL + 4.0) - 4.0 + 8.0;
        let ph = PALETTE_HEAD + PALETTES.len().div_ceil(cols) as f32 * PALETTE_ROW + PALETTE_FOOT;
        Rect::new(w - 20.0 - pw, 70.0, pw, ph)
    };
    let two = sized(2);
    if two.bottom() <= dock_rect(w, h, 20.0).y - 8.0 {
        (two, 2)
    } else {
        (sized(3), 3)
    }
}

/// The shortcut reference, in the middle of a window `w` by `h`.
fn help_rect(w: f32, h: f32) -> Rect {
    let rows = SHORTCUTS.len().div_ceil(2);
    let rw = 560.0f32.min(w - 40.0);
    let rh = 74.0 + rows as f32 * 34.0 + 18.0;
    Rect::new((w - rw) * 0.5, (h - rh) * 0.5, rw, rh)
}

/// `r`, moved `by` to the right.
fn slid(r: Rect, by: f32) -> Rect {
    Rect { x: r.x + by, ..r }
}

/// The voices key: the height of a row, and the margin around the rows.
const KEY_ROW: f32 = 27.0;
const KEY_PAD: f32 = 13.0;
const KEY_NAMES: [&str; 5] = ["Kick", "Snare", "Hats", "Bass", "Tune"];

/// Where the voices key usually goes, how far faded in it is, and whether it
/// is open; `None` while there is nothing of it to see. It sits at the left
/// edge, clear of the middle of the picture. While the sheet about the
/// preset (`sheet`) is open, the key moves under it, or beside it where
/// there is no room below. On the landing screen (`landing`) the cards take
/// that place, so there the key, with nothing to show before the music
/// starts, steps aside instead.
fn voices_layout(cx: &mut Cx, dock_top: f32, sheet: Option<Rect>, landing: bool) -> Option<(Rect, f32, bool)> {
    let (w, h) = (96.0, KEY_ROW * KEY_NAMES.len() as f32 + KEY_PAD * 2.0);
    let home = (16.0, ((76.0 + dock_top - h) * 0.5).max(84.0));
    let (x, y, beside) = match sheet {
        Some(s) if s.bottom() + 12.0 + h <= dock_top - 12.0 => (s.x, s.bottom() + 12.0, false),
        Some(s) => (s.right() + 12.0, home.1, true),
        None => (home.0, home.1, false),
    };
    let open = cx.m.settings.show_key && !(landing && beside);
    let shown = cx.ui.anim(id("voices-key", 0), open as u32 as f32, 14.0);
    if shown < 0.004 {
        return None;
    }
    let x = cx.ui.anim(id("voices-key-x", 0), x, 14.0);
    let y = cx.ui.anim(id("voices-key-y", 0), y, 14.0);
    Some((Rect::new(x, y, w, h), shown, open))
}

/// The voices key: a lamp for each thing the analyzer listens for, in the
/// color every preset draws that voice in, lit by how strongly it is
/// sounding. It teaches the color code, and shows at a glance whether the
/// analyzer is hearing the music right. It stays up when the rest of the
/// interface fades away.
fn voices_key(cx: &mut Cx, base: Rect, shown: f32) -> Rect {
    let r = slid(base, -12.0 * (1.0 - shown));
    cx.ui.alpha = shown;
    let (row, pad) = (KEY_ROW, KEY_PAD);
    let colors = PALETTES[cx.m.palette].voices;
    cx.ui.glass(r, Panel::Key.radius(), pane());
    for (i, name) in KEY_NAMES.iter().enumerate() {
        let level = cx.m.voices[i].clamp(0.0, 1.0);
        let color = hex(colors[i], 1.0);
        let cy = r.y + pad + row * (i as f32 + 0.5);
        // The lamp swells and blooms as it lights.
        let d = 10.0 + 3.0 * level;
        let lamp = Rect::new(r.x + pad + 7.0 - d * 0.5, cy - d * 0.5, d, d);
        cx.ui.shadow(lamp, d, 9.0, alpha(color, 0.85 * level));
        cx.ui
            .rect(lamp, d, mix(alpha(color, 0.28), mix(color, white(1.0), 0.3), level));
        cx.ui.label(
            name,
            Rect::new(r.x + pad + 24.0, cy - 9.0, r.w - pad * 2.0 - 24.0, 18.0),
            12.5,
            MEDIUM,
            dim(0.58 + 0.42 * level),
            Align::Left,
        );
    }
    r
}

/// The rows of the ear readout, top to bottom: today's, and each that shows
/// what a newer part of the ear hears, once what it says has been measured
/// to be worth showing (`Ear::SHOWN_*`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum EarRow {
    Hearing,
    Song,
    Arc,
    Through,
    Ending,
    SameSong,
    Part,
    Phrase,
    Next,
    Build,
    Moment,
    Tempo,
    Beat,
    Feel,
    Key,
    Chord,
    Pull,
    Energy,
    Singing,
    Lead,
    Playing,
    PlayingMore,
    Roles,
}

impl EarRow {
    /// What the row is called, at its left.
    fn name(self) -> &'static str {
        match self {
            EarRow::Hearing => "Hearing",
            EarRow::Song => "Song",
            EarRow::Arc => "Arc",
            EarRow::Through => "Through",
            EarRow::Ending => "Ending",
            EarRow::SameSong => "Same song",
            EarRow::Part => "Part",
            EarRow::Phrase => "Phrase",
            EarRow::Next => "Next",
            EarRow::Build => "Build",
            EarRow::Moment => "Moment",
            EarRow::Tempo => "Tempo",
            EarRow::Beat => "Beat",
            EarRow::Feel => "Feel",
            EarRow::Key => "Key",
            EarRow::Chord => "Chord",
            EarRow::Pull => "Pull",
            EarRow::Energy => "Energy",
            EarRow::Singing => "Singing",
            EarRow::Lead => "Lead",
            EarRow::Playing => "Playing",
            EarRow::PlayingMore => "",
            EarRow::Roles => "Roles",
        }
    }
}

/// Every row the readout may show, and whether it shows it.
const EAR_ROWS: [(EarRow, bool); 23] = [
    (
        EarRow::Hearing,
        Ear::SHOWN_HEARING || Ear::SHOWN_OVER_ROOM || Ear::SHOWN_DELAY,
    ),
    (EarRow::Song, true),
    (EarRow::Arc, Ear::SHOWN_ARC),
    (EarRow::Through, true),
    (EarRow::Ending, !(Ear::SHOWN_ENDING && Ear::ROWS_GIVE_WAY)),
    (EarRow::SameSong, true),
    (EarRow::Part, true),
    (EarRow::Phrase, Ear::SHOWN_PHRASE),
    (EarRow::Next, true),
    (EarRow::Build, !(Ear::SHOWN_MOMENT && Ear::ROWS_GIVE_WAY)),
    (EarRow::Moment, Ear::SHOWN_MOMENT),
    (EarRow::Tempo, true),
    (EarRow::Beat, true),
    (EarRow::Feel, true),
    (EarRow::Key, true),
    (EarRow::Chord, true),
    (EarRow::Pull, Ear::SHOWN_TENSION || Ear::SHOWN_HOME),
    (EarRow::Energy, true),
    (EarRow::Singing, true),
    (EarRow::Lead, Ear::SHOWN_LEAD),
    (EarRow::Playing, true),
    (EarRow::PlayingMore, true),
    (EarRow::Roles, Ear::SHOWN_PAD || Ear::SHOWN_COMP || Ear::SHOWN_ARP),
];

/// Where the ear readout goes, and how tall its rows are, for `n` rows in a
/// window `w` wide whose dock's top is at `dock_top`: at the right, in the
/// middle between the top bar and the dock. The rows are 24 tall, whether or
/// not the dock leaves them the room; or where they may `shrink`, as much
/// shorter as it takes to stay clear of it.
fn readout_rect(dock_top: f32, w: f32, n: usize, shrink: bool) -> (Rect, f32) {
    let (pad, pw) = (14.0, 284.0);
    let room = dock_top - 84.0 - 8.0;
    let fits = (room - pad * 2.0) / n.max(1) as f32;
    let row = if shrink { fits.min(24.0) } else { 24.0 };
    let ph = row * n as f32 + pad * 2.0;
    let y = ((76.0 + dock_top - ph) * 0.5).max(84.0);
    (Rect::new(w - 16.0 - pw, y, pw, ph), row)
}

/// Where the ear readout usually goes, how far faded in it is, and whether
/// it is open; `None` while there is nothing of it to see. It is open for as
/// long as a file is loaded or the app listens, and its side is `free`.
fn ear_layout(cx: &mut Cx, dock_top: f32, w: f32, free: bool) -> Option<(Rect, f32, bool)> {
    let open = cx.m.settings.show_ear && cx.m.source != Source::None && free;
    let shown = cx.ui.anim(id("ear-readout", 0), open as u32 as f32, 14.0);
    let n = EAR_ROWS.iter().filter(|(_, on)| *on).count();
    let (r, _) = readout_rect(dock_top, w, n, Ear::ROWS_SHRINK);
    (shown >= 0.004).then_some((r, shown, open))
}

/// The ear readout: what the app believes of the music at this moment, in
/// words. Which song this is and how far through, whether it is ending,
/// which part is playing, what the music is about to do, its tempo and
/// its key. It is there to hold the ear against what one hears oneself,
/// so it says only what the analyzer believes, right or wrong, and dims
/// what it is unsure of. Its usual place is at the right edge, across from
/// the voices key, and it stays up when the rest of the interface fades away.
fn ear_readout(cx: &mut Cx, base: Rect, shown: f32) -> Rect {
    let r = slid(base, 12.0 * (1.0 - shown));
    cx.ui.alpha = shown;
    let e = cx.m.ear;
    let rows: Vec<EarRow> = EAR_ROWS.iter().filter(|(_, on)| *on).map(|(kind, _)| *kind).collect();
    let (pad, named) = (14.0, 66.0);
    let row = (r.h - pad * 2.0) / rows.len() as f32;
    cx.ui.glass(r, Panel::Ear.radius(), pane());
    let (a1, a2) = (cx.a1, cx.a2);
    let (x, right) = (r.x + pad + named, r.right() - pad);
    let at = |i: usize| r.y + pad + row * (i as f32 + 0.5);
    // How plainly a thing is said goes by how sure the ear is of it.
    let said = |sure: f32| dim(0.42 + 0.58 * sure.clamp(0.0, 1.0));
    let live = e.live as u32 as f32;
    // How firmly the grid has hold of the music: of the count, once that
    // is known.
    let hold = if Ear::SHOWN_HOLD { e.hold } else { e.lock };

    for (i, kind) in rows.iter().enumerate() {
        let line = Rect::new(r.x + pad, at(i) - 9.0, named, 18.0);
        cx.ui.label(kind.name(), line, 11.5, MEDIUM, dim(0.5), Align::Left);
    }
    let words = |cx: &mut Cx, i: usize, from: f32, text: &str, color: Color| {
        let line = Rect::new(from, at(i) - 9.0, right - from, 18.0);
        cx.ui.label(text, line, 12.5, MEDIUM, color, Align::Left);
    };
    // A word or two in smaller type, `wide` across.
    let small = |cx: &mut Cx, i: usize, from: f32, wide: f32, text: &str, color: Color| {
        let line = Rect::new(from, at(i) - 9.0, wide, 18.0);
        cx.ui.label(text, line, 11.5, MEDIUM, color, Align::Left);
    };
    // A level: a track with as much of it lit as `level` says.
    let meter = |cx: &mut Cx, i: usize, level: f32, wide: f32| {
        let track = Rect::new(x, at(i) - 2.5, wide, 5.0);
        cx.ui.rect(track, 2.5, white(0.12));
        let lit = Rect::new(x, track.y, wide * level.clamp(0.0, 1.0), 5.0);
        if lit.w > 0.5 {
            cx.ui.gradient(lit, 2.5, a1, a2, false);
        }
    };
    // A lamp with its middle `along` the row, lit by `level`.
    let lamp = |cx: &mut Cx, i: usize, along: f32, level: f32, color: Color| {
        let level = level.clamp(0.0, 1.0);
        let d = 8.0 + 2.5 * level;
        let spot = Rect::new(along - d * 0.5, at(i) - d * 0.5, d, d);
        cx.ui.shadow(spot, d, 8.0, alpha(color, 0.8 * level));
        cx.ui
            .rect(spot, d, mix(alpha(color, 0.25), mix(color, white(1.0), 0.3), level));
    };
    // (Lamps with their names go two or three to a row.)
    let each = (right - x) / 3.0;

    for (i, &kind) in rows.iter().enumerate() {
        match kind {
            // What the sound is, how far the music stands over the room, and
            // the delay it comes with: in short where there is no room for
            // all of it in full.
            EarRow::Hearing => {
                let heard = e.hearing_name().filter(|_| Ear::SHOWN_HEARING);
                let line = |short: bool| {
                    let parts = [
                        heard.map(|(word, _)| word.to_owned()),
                        e.over_room(short).filter(|_| Ear::SHOWN_OVER_ROOM),
                        e.delay_name(short).filter(|_| Ear::SHOWN_DELAY),
                    ];
                    parts.into_iter().flatten().collect::<Vec<_>>().join("  ·  ")
                };
                let mut text = line(false);
                if cx.ui.text_width(&text, 12.5, MEDIUM) > right - x {
                    text = line(true);
                }
                match heard {
                    _ if text.is_empty() => words(cx, i, x, "–", said(0.0)),
                    Some((_, sure)) => words(cx, i, x, &text, said(sure)),
                    None => words(cx, i, x, &text, said(live)),
                }
            }
            // The song, and how long it has been playing.
            EarRow::Song => words(cx, i, x, &e.song_name(Ear::SHOWN_SONG_HOW), said(live)),
            // The song so far, a thin bar for each stretch of it as tall as
            // the music was big; now, as a dot; and where it is heading. Dim
            // at first, while there is little of the song to go by.
            EarRow::Arc => {
                let bars = e.arc_bars.0;
                if bars.iter().all(|&big| big <= 0.0) {
                    words(cx, i, x, "–", said(0.0));
                    continue;
                }
                let sure = (e.song_for / ear::ARC_EARLY).min(1.0) * live;
                let tall = (row - 4.0).min(16.0);
                let foot = at(i) + tall * 0.5;
                for (k, &big) in bars.iter().enumerate() {
                    let h = (big.clamp(0.0, 1.0) * tall).max(1.0);
                    let color = mix(a1, a2, k as f32 / bars.len() as f32);
                    let bar = Rect::new(x + 3.0 * k as f32, foot - h, 2.0, h);
                    cx.ui.rect(bar, 0.0, alpha(color, 0.3 + 0.6 * sure));
                }
                let (end, d) = (x + 3.0 * bars.len() as f32, 6.0);
                let top = foot - e.arc.clamp(0.0, 1.0) * tall - d * 0.5;
                let now = Rect::new(end + 4.0, top.max(at(i) - row * 0.5), d, d);
                cx.ui.rect(now, d, alpha(a2, 0.3 + 0.7 * sure));
                if e.arc_trend.abs() > ear::TREND {
                    let arrow = if e.arc_trend > 0.0 { "↑" } else { "↓" };
                    words(cx, i, end + 18.0, arrow, said(sure));
                }
            }
            // How far through the song, and whether it is ending.
            EarRow::Through => {
                match e.through.filter(|_| e.live) {
                    Some(through) => {
                        meter(cx, i, through, 84.0);
                        words(cx, i, x + 92.0, &format!("{:.0}%", through * 100.0), said(0.6));
                    }
                    None => words(cx, i, x, "–", said(0.0)),
                }
                if Ear::SHOWN_ENDING {
                    let ending = e.song_ends() * live;
                    lamp(cx, i, x + 138.0, ending, a2);
                    if ending >= ear::END_SURE {
                        small(cx, i, x + 148.0, right - x - 148.0, "ending", said(ending));
                    }
                }
            }
            EarRow::Ending => {
                lamp(cx, i, x + 5.0, e.ending * live, a2);
                if e.ending * live >= 0.5 {
                    words(cx, i, x + 18.0, "soon", said(e.ending));
                }
            }
            // How like the song so far the music is just now, by its
            // fingerprint.
            EarRow::SameSong => match e.same.filter(|_| e.live) {
                Some(same) => {
                    meter(cx, i, same, 84.0);
                    words(cx, i, x + 92.0, &format!("{:.0}%", same * 100.0), said(0.6));
                }
                None => words(cx, i, x, "–", said(0.0)),
            },
            // The part, where the bar is in its lines of four or eight, and
            // what the music is about to do. (What kind of part it is goes
            // last and never leaves, only dims: how sure the net is of it
            // goes up and down with every look.)
            EarRow::Part => {
                let part = format!("{}  ·  {}", e.part_name(), ear::clock(e.part_for));
                words(cx, i, x, &part, said(live));
                let sure = cx.ui.anim(id("ear-kind", 0), e.kind_sure, 2.0);
                words(cx, i, x + 92.0, e.kind_name(), said(sure * live));
            }
            EarRow::Phrase => {
                let [bar, four, eight, _] = e.phrase;
                let (lamps, sure) = if eight >= ear::PHRASE_SURE {
                    (8, eight)
                } else if four >= ear::PHRASE_SURE {
                    (4, four)
                } else {
                    (0, 0.0)
                };
                if lamps == 0 {
                    words(cx, i, x, "–", said(0.0));
                }
                // (The line's first bar in the accent.)
                let lit = (bar.floor() as i64).rem_euclid(lamps.max(1)) as usize;
                for k in 0..lamps as usize {
                    let on = (k == lit) as u32 as f32 * sure.clamp(0.0, 1.0) * live;
                    lamp(cx, i, x + 5.0 + 16.0 * k as f32, on, if k == 0 { a2 } else { a1 });
                }
            }
            EarRow::Next => {
                for (k, name) in ear::NEXT.iter().enumerate() {
                    // (A lift, as the song's arc foresees it where it does so
                    // better than the mind.)
                    let level = (if k == 0 && Ear::SHOWN_LIFT_NET {
                        e.lifts()
                    } else {
                        e.next[k]
                    }) * live;
                    let left = x + 1.5 * each * k as f32;
                    lamp(cx, i, left + 5.0, level, a1);
                    small(cx, i, left + 14.0, 1.5 * each - 14.0, name, said(level));
                }
            }
            EarRow::Build => meter(cx, i, e.build * live, right - x),
            EarRow::Moment => match e.moment_name() {
                Some((moment, sure)) => words(cx, i, x, &moment, said(sure * live)),
                None => words(cx, i, x, "–", said(0.0)),
            },
            // The grid: its tempo and its bar, and which beat of the bar this
            // is (its first in the accent, as surely as it is known to begin
            // the bar).
            EarRow::Tempo => {
                let other = e.other_tempo().filter(|_| Ear::SHOWN_LEVEL);
                words(cx, i, x, &e.tempo_name(other), said(hold * live));
            }
            EarRow::Beat => {
                let first = if Ear::SHOWN_BAR_SURE {
                    mix(a1, a2, e.bar_sure.clamp(0.0, 1.0))
                } else {
                    a2
                };
                for beat in 0..e.meter.clamp(1, 8) {
                    let on = (beat == e.beat) as u32 as f32 * hold.clamp(0.0, 1.0) * live;
                    lamp(
                        cx,
                        i,
                        x + 5.0 + 16.0 * beat as f32,
                        on,
                        if beat == 0 { first } else { a1 },
                    );
                }
            }
            EarRow::Feel => words(cx, i, x, e.feel.name(), said(e.lock * live)),
            // The key (and from where it lately changed), the chord (and how
            // often it changes), the pull of the harmony, and how full the
            // sound is.
            EarRow::Key => {
                let key = match e.key_change().filter(|_| Ear::SHOWN_KEY_CHANGE) {
                    Some(change) => format!("{}  ·  {change}", e.key_name()),
                    None => e.key_name(),
                };
                words(cx, i, x, &key, said(e.key_sure * live));
            }
            EarRow::Chord => {
                let belief = if Ear::SHOWN_BELIEF { e.chord_belief } else { 0.7 };
                words(cx, i, x, &e.chord.name(), said(belief * live));
                if let Some(often) = e.chords_a_bar().filter(|_| Ear::SHOWN_CHORDS_A_BAR) {
                    small(cx, i, x + 92.0, right - x - 92.0, &often, said(0.6 * live));
                }
            }
            // How far the harmony is from home, and a lamp that lights as it
            // comes home.
            EarRow::Pull => {
                let mut from = x;
                if Ear::SHOWN_TENSION {
                    meter(cx, i, e.tension * live, 84.0);
                    from += 92.0;
                }
                if Ear::SHOWN_HOME {
                    let home = e.home() * live;
                    lamp(cx, i, from + 5.0, home, a2);
                    small(cx, i, from + 14.0, right - from - 14.0, "home", said(home));
                }
            }
            EarRow::Energy => meter(cx, i, e.energy * live, right - x),
            // Whether somebody sings, whether something leads and what (and
            // its last notes, high and low as they went); and who is playing:
            // a lamp for each kind of instrument the mind can tell, two to a
            // row, and for each role it has been measured to tell.
            EarRow::Singing => meter(cx, i, e.singing * live, right - x),
            EarRow::Lead => {
                let lead = e.roles[0] * live;
                lamp(cx, i, x + 5.0, lead, a1);
                small(cx, i, x + 14.0, 56.0, e.lead_name(), said(lead));
                let notes = e.lead_pitches.iter().filter(|&&pitch| pitch > 0.0);
                let (lo, hi) = notes.fold((f32::MAX, f32::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)));
                let (from, tall, d) = (x + 74.0, (row - 6.0).min(14.0), 3.0);
                let step = (right - from - d) / (ear::LEAD_NOTES - 1) as f32;
                for (k, &pitch) in e.lead_pitches.iter().enumerate().filter(|(_, p)| **p > 0.0) {
                    let high = if hi > lo { (pitch - lo) / (hi - lo) } else { 0.5 };
                    let y = at(i) + (0.5 - high) * tall;
                    let note = Rect::new(from + step * k as f32, y - d * 0.5, d, d);
                    cx.ui.rect(note, d, alpha(a1, 0.25 + 0.75 * lead));
                }
            }
            EarRow::Playing | EarRow::PlayingMore => {
                let half = (kind == EarRow::PlayingMore) as usize;
                for (k, &who) in ear::SHOWN.iter().enumerate().skip(2 * half).take(2) {
                    let level = e.playing[who] * live;
                    let left = x + 1.5 * each * (k % 2) as f32;
                    lamp(cx, i, left + 5.0, level, a1);
                    small(cx, i, left + 14.0, 1.5 * each - 14.0, WHO[who], said(level));
                }
            }
            EarRow::Roles => {
                let roles = [
                    ("Pad", Ear::SHOWN_PAD),
                    ("Comp", Ear::SHOWN_COMP),
                    ("Arp", Ear::SHOWN_ARP),
                ];
                for (k, (name, _)) in roles.into_iter().enumerate().filter(|(_, (_, on))| *on) {
                    let level = e.roles[k + 1] * live;
                    let left = x + each * k as f32;
                    lamp(cx, i, left + 5.0, level, a1);
                    small(cx, i, left + 14.0, each - 14.0, name, said(level));
                }
            }
        }
    }
    r
}

/// The list of genres, open, hanging below the genre button `anchor`: as
/// wide as the longest name needs, or as the button if that is wider.
fn genre_list_rect(ui: &mut Ui, anchor: Rect) -> Rect {
    let longest = GENRES
        .iter()
        .map(|g| ui.text_width(g.name, 13.5, SEMIBOLD))
        .fold(0.0, f32::max);
    Rect::new(
        anchor.x,
        anchor.bottom() + 8.0,
        (longest + 90.0).max(anchor.w),
        GENRE_PAD * 2.0 + GENRES.len() as f32 * GENRE_ROW - 2.0,
    )
}

fn tooltip(ui: &mut Ui, tip: &str, anchor: Rect, below: bool, w: f32) {
    let tw = ui.text_width(tip, 12.0, MEDIUM);
    let r_w = tw + 20.0;
    let x = (anchor.cx() - r_w * 0.5).clamp(8.0, w - r_w - 8.0);
    let y = if below {
        anchor.bottom() + 10.0
    } else {
        anchor.y - 10.0 - 28.0
    };
    let r = Rect::new(x, y, r_w, 28.0);
    ui.glass(r, 11.0, reading_pane().bevel(8.0).shadow(0.7));
    ui.label(tip, r, 12.0, MEDIUM, dim(0.92), Align::Center);
}

fn drop_overlay(cx: &mut Cx, w: f32, h: f32) {
    cx.ui.rect(Rect::new(0.0, 0.0, w, h), 0.0, [0.02, 0.01, 0.05, 0.5]);
    // One great sheet of glass to drop the files onto, rimmed in the accent.
    let r = Rect::new(28.0, 28.0, w - 56.0, h - 56.0);
    let sheet = Glass::new(hex(0x26252c, 0.4), alpha(cx.a1, 0.6))
        .frost(0.34)
        .bevel(22.0)
        .bend(2.0);
    cx.ui.glass(r, 34.0, sheet);
    cx.ui
        .icon_gradient(Icon::Music, w * 0.5, h * 0.5 - 40.0, 64.0, cx.a1, cx.a2);
    cx.ui.label(
        "Drop to play",
        Rect::new(0.0, h * 0.5 + 6.0, w, 40.0),
        28.0,
        BOLD,
        TEXT,
        Align::Center,
    );
    cx.ui.label(
        "Audio files are added to the queue",
        Rect::new(0.0, h * 0.5 + 48.0, w, 24.0),
        14.0,
        REGULAR,
        dim(0.65),
        Align::Center,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the ear readout was when it had today's sixteen rows and no
    /// way to fit itself to the window: in the middle between the top bar
    /// and the dock, and never above 84.
    fn as_it_was(dock_top: f32, w: f32) -> (Rect, f32) {
        let ph = 24.0 * 16.0 + 14.0 * 2.0;
        let y = ((76.0 + dock_top - ph) * 0.5).max(84.0);
        (Rect::new(w - 16.0 - 284.0, y, 284.0, ph), 24.0)
    }

    /// The readout's rows, top to bottom: today's sixteen, and the pull of the
    /// harmony. No other newer one is among them until what it says has been
    /// measured to be worth showing: whoever turns its switch on puts its name
    /// in here.
    #[test]
    fn the_ear_readout_has_todays_rows_in_their_order() {
        let shown = EAR_ROWS.iter().filter(|(_, on)| *on);
        let names: Vec<&str> = shown.map(|(row, _)| row.name()).collect();
        #[rustfmt::skip]
        let today = [
            "Song",
            "Through",
            "Ending",
            "Same song",
            "Part",
            "Phrase",
            "Next",
            "Build",
            "Tempo",
            "Beat",
            "Feel",
            "Key",
            "Chord",
            "Pull",
            "Energy",
            "Singing",
            "Playing",
            "",
        ];
        assert_eq!(names, today);
    }

    #[test]
    fn the_palettes_fit_the_window() {
        // In the window the app opens with they are in two columns, above
        // the dock.
        let (r, cols) = palettes_rect(1280.0, 760.0);
        assert!(
            cols == 2 && r.bottom() < dock_rect(1280.0, 760.0, 20.0).y,
            "{cols}, {r:?}"
        );
        // And from the smallest there is, none is out of sight.
        for h in (520..1600).step_by(8) {
            for w in [780.0, 1280.0, 1920.0] {
                let (r, cols) = palettes_rect(w, h as f32);
                assert!(
                    r.x >= 20.0 && r.bottom() <= h as f32 - 20.0,
                    "{w} by {h}: {cols}, {r:?}"
                );
            }
        }
    }

    #[test]
    fn the_ear_readout_makes_way_for_what_is_open_on_its_side() {
        let place = Place {
            x: 300.0,
            y: 100.0,
            size: (284.0, 412.0),
            window: (1280.0, 760.0),
        };
        for (popover, queue_open, hidden, moved, makes_way) in [
            (Popover::None, false, false, None, false),
            (Popover::Genre, false, false, None, false),
            (Popover::Settings, false, true, None, true),
            (Popover::Palette, false, false, None, true),
            (Popover::None, true, false, None, true),
            // (Hidden, the queue is not there to see until something else is
            // opened.)
            (Popover::None, true, true, None, false),
            (Popover::Help, true, true, None, true),
            // Moved, neither is in the other's way.
            (Popover::None, true, false, Some(Panel::Queue), false),
            (Popover::Settings, true, false, Some(Panel::Queue), true),
            (Popover::Settings, true, false, Some(Panel::Ear), false),
            (Popover::Settings, true, false, Some(Panel::Key), true),
        ] {
            let mut view = View::new();
            (view.popover, view.queue_open, view.hidden) = (popover, queue_open, hidden);
            let mut places = Places::default();
            if let Some(panel) = moved {
                places.set(panel, Some(place));
            }
            let told = view.is_over_readout(&places);
            assert_eq!(told, makes_way, "{popover:?}, {queue_open}, {hidden}, {moved:?}");
        }
    }

    #[test]
    fn the_ear_readout_fits_above_the_dock() {
        // From the smallest window there is (780 by 520) up, in steps of 8
        // pixels at each of these scales.
        for scale in [1.0f32, 1.25, 1.5, 2.0] {
            let (from, to) = ((520.0 * scale) as u32, (1600.0 * scale) as u32);
            for px in (from..=to).step_by(8) {
                let h = px as f32 / scale;
                for w in [780.0, 1920.0] {
                    let dock = dock_rect(w, h, 20.0).y;
                    // Where the rows may shrink, however many are shown fit
                    // between the top bar and the dock, and are tall enough
                    // for their type.
                    for n in 1..=EAR_ROWS.len() {
                        let (r, row) = readout_rect(dock, w, n, true);
                        assert!(r.y >= 84.0, "{n} rows, {h} tall: {r:?} under the top bar");
                        assert!(
                            r.bottom() < dock - 7.99,
                            "{n} rows, {h} tall: {r:?}, the dock at {dock}"
                        );
                        assert!((12.5..=24.0).contains(&row), "{n} rows, {h} tall: rows of {row}");
                    }
                    // Today's sixteen are where they were in every window
                    // until then, and after that wherever they fit as they
                    // are.
                    assert_eq!(readout_rect(dock, w, 16, false), as_it_was(dock, w), "{h} tall");
                    if as_it_was(dock, w).0.bottom() <= dock - 8.0 {
                        assert_eq!(readout_rect(dock, w, 16, true), as_it_was(dock, w), "{h} tall");
                    }
                }
            }
        }
    }
}
