//! The panels that open with a key: where each of them stands, which one
//! lies on top, and what a press on one does. What they show is drawn by
//! [`view`](super::view).
//!
//! A panel stands in its usual place until it is dragged from there. After
//! that it stands where it was put ([`Place`]), until a double click on it
//! puts it back.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Input, Rect};

/// How near a panel comes to the window's edges.
const EDGE: f32 = 8.0;
/// How far the pointer moves, held down, before a press is a drag.
const SLOP: f32 = 4.0;
/// The most seconds between the two clicks of a double click.
const TWICE: f32 = 0.4;
/// How quickly a panel that is put back gets there.
const RETURN: f32 = 14.0;
/// How large the button that closes a panel is.
const CLOSE: f32 = 22.0;

/// A panel that opens with a key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Panel {
    /// The voices key.
    Key,
    /// The ear readout.
    Ear,
    /// The sheet about the preset on screen.
    About,
    Queue,
    /// The shortcut reference. It darkens everything else, and a click
    /// beside it closes it, so while it is open it is always on top.
    Help,
}

impl Panel {
    /// Every panel, from the lowest up: how they lie until one is opened or
    /// touched. (Beneath the ear readout, the voices key could be lost.)
    pub const ALL: [Panel; 5] = [Panel::Ear, Panel::Key, Panel::About, Panel::Queue, Panel::Help];

    /// What the saved settings and the command line call it.
    pub fn name(self) -> &'static str {
        match self {
            Panel::Key => "key",
            Panel::Ear => "ear",
            Panel::About => "about",
            Panel::Queue => "queue",
            Panel::Help => "help",
        }
    }

    pub fn named(name: &str) -> Option<Panel> {
        Panel::ALL.into_iter().find(|panel| panel.name() == name)
    }

    /// The key that opens and closes it.
    pub fn key(self) -> &'static str {
        match self {
            Panel::Key => "K",
            Panel::Ear => "E",
            Panel::About => "I",
            Panel::Queue => "Q",
            Panel::Help => "?",
        }
    }

    /// How round its corners are.
    pub fn radius(self) -> f32 {
        match self {
            Panel::Key | Panel::Ear => 24.0,
            Panel::About | Panel::Queue => 28.0,
            Panel::Help => 30.0,
        }
    }

    /// Where the button that closes it goes, when the panel stands at `r`:
    /// on the glass's edge, half way round the top right corner. There it is
    /// in the way of nothing the panel shows, whatever that is.
    pub fn close_button(self, r: Rect) -> Rect {
        let inset = self.radius() * (1.0 - std::f32::consts::FRAC_1_SQRT_2) + CLOSE * 0.5;
        Rect::new(r.right() - inset, r.y + inset - CLOSE, CLOSE, CLOSE)
    }
}

/// Where a panel was put: its top left corner, how large it was, and how
/// large the window was, all in logical pixels.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub size: (f32, f32),
    pub window: (f32, f32),
}

impl Place {
    /// Where that comes to in a `window` that may have another size by now,
    /// for a panel of this `size`: as far across the room it has to move in
    /// as it was then. What was put in a corner is in that corner in any
    /// window, and what was in the middle is in the middle.
    pub fn within(&self, window: (f32, f32), size: (f32, f32)) -> (f32, f32) {
        if window == self.window {
            return (self.x, self.y);
        }
        let room = |window: f32, size: f32| (window - size - 2.0 * EDGE).max(0.0);
        let along = |at: f32, then: f32, now: f32| {
            let share = (at - EDGE) / then;
            // (It had no room at all to move in: that says nothing.)
            let share = if share.is_finite() { share.clamp(0.0, 1.0) } else { 0.5 };
            EDGE + share * now
        };
        (
            along(self.x, room(self.window.0, self.size.0), room(window.0, size.0)),
            along(self.y, room(self.window.1, self.size.1), room(window.1, size.1)),
        )
    }
}

/// Where the panels were put, each by its name. One that is not in here has
/// never been moved, or was put back, and stands in its usual place.
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(from = "serde_json::Value")]
pub struct Places(BTreeMap<String, Place>);

/// A place that cannot be read, as from another version, is left out. The
/// settings beside it are kept.
impl From<serde_json::Value> for Places {
    fn from(saved: serde_json::Value) -> Self {
        let each = saved.as_object().into_iter().flatten();
        let read = each.filter_map(|(name, place)| Some((name.clone(), Place::deserialize(place).ok()?)));
        Self(read.collect())
    }
}

impl Places {
    pub fn of(&self, panel: Panel) -> Option<Place> {
        self.0.get(panel.name()).copied()
    }

    pub fn set(&mut self, panel: Panel, place: Option<Place>) {
        match place {
            Some(place) => self.0.insert(panel.name().to_owned(), place),
            None => self.0.remove(panel.name()),
        };
    }
}

/// `r`, moved no further than it takes to be inside the window and clear of
/// its edges. One with no room to be clear of them stands in the middle, and
/// one larger than the window shows its top left corner.
fn inside(r: Rect, window: (f32, f32)) -> Rect {
    let along = |at: f32, size: f32, window: f32| {
        let edge = ((window - size) * 0.5).clamp(0.0, EDGE);
        at.min(window - size - edge).max(edge)
    };
    Rect::new(along(r.x, r.w, window.0), along(r.y, r.h, window.1), r.w, r.h)
}

/// A panel that is up this frame.
#[derive(Clone, Copy)]
struct Up {
    /// Where it stands, and where it would if it had never been moved.
    r: Rect,
    usual: Rect,
    /// It never was, or has been put back.
    settled: bool,
    /// Open, and not on its way out: it answers the pointer.
    open: bool,
    /// Its close button, which reaches a little past its corner.
    close: Rect,
}

impl Up {
    fn has(&self, p: (f32, f32)) -> bool {
        self.r.contains(p) || self.close.contains(p)
    }
}

/// The panel the pointer went down on, until it comes up again.
struct Held {
    panel: Panel,
    /// Its corner, from where the pointer went down.
    corner: (f32, f32),
    /// The pointer has it by its glass, not by one of its controls.
    by_glass: bool,
    /// The pointer has gone far enough for a drag: the panel goes along.
    moving: bool,
    /// It stood in its usual place.
    settled: bool,
}

pub struct Panels {
    /// From the lowest up. The one opened or touched last is on top, but for
    /// the shortcut reference.
    stack: [Panel; 5],
    up: [Option<Up>; 5],
    held: Option<Held>,
    /// The one the pointer is on.
    under: Option<Panel>,
    /// The last one clicked on its glass, and how long ago.
    clicked: Option<(Panel, f32)>,
    /// How far each still is from its usual place, on its way back there.
    back: [(f32, f32); 5],
    window: (f32, f32),
    input: Input,
}

impl Panels {
    pub fn new() -> Self {
        Self {
            stack: Panel::ALL,
            up: [None; 5],
            held: None,
            under: None,
            clicked: None,
            back: [(0.0, 0.0); 5],
            window: (0.0, 0.0),
            input: Input::default(),
        }
    }

    /// Start a frame, with no panel up yet, in a window of this size.
    pub fn begin(&mut self, window: (f32, f32), input: Input, dt: f32) {
        self.up = [None; 5];
        self.window = window;
        self.input = input;
        if !input.down && !input.released {
            self.held = None;
        }
        if let Some(held) = &mut self.held {
            held.moving |= held.by_glass && input.gone() > SLOP;
        }
        if let Some((_, ago)) = &mut self.clicked {
            *ago += dt;
        }
        let left = (-dt * RETURN).exp();
        for back in &mut self.back {
            *back = (back.0 * left, back.1 * left);
            if back.0.hypot(back.1) < 0.3 {
                *back = (0.0, 0.0);
            }
        }
    }

    /// Put a panel up for this frame, and say where it stands: where the
    /// pointer drags it, or where it was `put`, or else in its `usual`
    /// place. One that is not `open` is only still on its way out.
    pub fn stand(&mut self, panel: Panel, usual: Rect, put: Option<(f32, f32)>, open: bool) -> Rect {
        let dragged = self.held.as_ref().filter(|held| held.panel == panel && held.moving);
        let (x, y) = match (dragged, put) {
            (Some(held), _) => (self.input.mouse.0 + held.corner.0, self.input.mouse.1 + held.corner.1),
            (None, Some(put)) => put,
            (None, None) => {
                let back = self.back[panel as usize];
                (usual.x + back.0, usual.y + back.1)
            }
        };
        let r = inside(Rect::new(x, y, usual.w, usual.h), self.window);
        self.up[panel as usize] = Some(Up {
            r,
            usual,
            settled: put.is_none(),
            open,
            close: panel.close_button(r),
        });
        r
    }

    /// Take a panel down again, in the frame it is closed in.
    pub fn leave(&mut self, panel: Panel) {
        self.up[panel as usize] = None;
    }

    /// Now that all of them stand, see to the pointer. The panel it goes
    /// down on comes to the top. `popover` lies over them all, and keeps the
    /// pointer to itself.
    pub fn touch(&mut self, popover: Option<Rect>) {
        let bare = |p: (f32, f32)| !popover.is_some_and(|r| r.contains(p));
        if self.input.pressed {
            let from = self.input.pressed_at;
            let panel = self.at(from).filter(|_| bare(from));
            self.held = panel.and_then(|panel| {
                let up = self.open(panel)?;
                Some(Held {
                    panel,
                    corner: (up.r.x - from.0, up.r.y - from.1),
                    by_glass: false,
                    moving: false,
                    settled: up.settled,
                })
            });
            if let Some(panel) = panel {
                self.raise(panel);
            }
        }
        // While the pointer is down, it is on what it went down on.
        self.under = if self.input.down {
            self.held.as_ref().map(|held| held.panel)
        } else {
            let p = self.input.mouse;
            self.at(p).filter(|_| self.input.inside && bare(p))
        };
    }

    /// Bring a panel to the top, with only the shortcut reference over it.
    pub fn raise(&mut self, panel: Panel) {
        self.stack.sort_by_key(|p| (*p == Panel::Help, *p == panel));
    }

    /// The panels from the lowest up, in the order to draw them in.
    pub fn stack(&self) -> [Panel; 5] {
        self.stack
    }

    fn open(&self, panel: Panel) -> Option<Up> {
        self.up[panel as usize].filter(|up| up.open)
    }

    /// The panel that has the point `p`: the topmost there.
    pub fn at(&self, p: (f32, f32)) -> Option<Panel> {
        let has = |panel: &Panel| self.open(*panel).is_some_and(|up| up.has(p));
        match self.open(Panel::Help) {
            Some(_) => Some(Panel::Help).filter(has),
            None => self.stack.into_iter().rev().find(has),
        }
    }

    /// The panel the pointer is on.
    pub fn under(&self) -> Option<Panel> {
        self.under
    }

    /// The areas that lie over this panel, or over the rest of the interface
    /// (`None`): the pointer does not reach it there. One on its way out is
    /// out of reach everywhere.
    pub fn over(&self, panel: Option<Panel>) -> impl Iterator<Item = Rect> {
        let whole = Rect::new(0.0, 0.0, self.window.0, self.window.1);
        let leaving = panel.is_some_and(|panel| self.open(panel).is_none());
        let above = self.stack.into_iter().rev().take_while(move |p| Some(*p) != panel);
        let areas = above.filter_map(move |p| {
            let up = self.open(p)?;
            Some([if p == Panel::Help { whole } else { up.r }, up.close])
        });
        leaving.then_some(whole).into_iter().chain(areas.flatten())
    }

    /// The pointer went down on the glass of the panel it is on, and none
    /// of its controls: the panel can be dragged.
    pub fn hold(&mut self) {
        if let Some(held) = &mut self.held {
            held.by_glass = true;
        }
    }

    /// Whether the pointer has this panel by its glass.
    pub fn held(&self, panel: Panel) -> bool {
        self.held
            .as_ref()
            .is_some_and(|held| held.panel == panel && held.by_glass)
    }

    /// The panel being dragged, and the place it is at.
    pub fn moved(&self) -> Option<(Panel, Place)> {
        let held = self.held.as_ref().filter(|held| held.moving)?;
        let r = self.open(held.panel)?.r;
        let place = Place {
            x: r.x,
            y: r.y,
            size: (r.w, r.h),
            window: self.window,
        };
        Some((held.panel, place))
    }

    /// The pointer lets go of a panel it had by its glass. Returns what
    /// that amounts to.
    pub fn release(&mut self, panel: Panel) -> Release {
        let Some(held) = self.held.take_if(|held| held.panel == panel && held.by_glass) else {
            return Release::Nothing;
        };
        let before = self.clicked.take();
        if held.moving && held.settled {
            Release::Moved
        } else if held.moving || self.input.gone() > SLOP {
            // (The latter is a drag over within the frame it began in.)
            Release::Nothing
        } else if before.is_some_and(|(p, ago)| p == panel && ago <= TWICE) {
            Release::Twice
        } else {
            self.clicked = Some((panel, 0.0));
            Release::Nothing
        }
    }

    /// Send a panel gliding back to its usual place, from where it is.
    pub fn put_back(&mut self, panel: Panel) {
        if let Some(up) = self.up[panel as usize] {
            self.back[panel as usize] = (up.r.x - up.usual.x, up.r.y - up.usual.y);
        }
    }
}

/// What letting go of a panel's glass amounts to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Release {
    Nothing,
    /// It has been dragged from its usual place.
    Moved,
    /// It has been clicked twice.
    Twice,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Source;
    use crate::audio::ear::Ear;
    use crate::settings::Settings;
    use crate::support::Support;
    use crate::ui::view::{Action, COLORS_SHOWN, Loudness, Model, Popover, TrackRow, UpdateCheck, View, palettes_rect};
    use crate::ui::{Pointer, Ui, id};

    /// The interface in a window of its own, worked as the app works it, but
    /// with nothing drawn: this needs no GPU.
    struct Desk {
        ui: Ui,
        view: View,
        settings: Settings,
        tracks: Vec<TrackRow>,
        source: Source,
        preset: usize,
        /// The window's size in logical pixels, and how many physical ones
        /// there are to each.
        window: (f32, f32),
        scale: f32,
        input: Input,
        /// What has been asked for since this was last looked at, and the
        /// moves among it by themselves.
        asked: Vec<Action>,
        moves: Vec<(Panel, Option<Place>)>,
    }

    impl Desk {
        /// A window as large as the app opens, with music playing. `None` on
        /// a system without a single font, where no text can be laid out.
        fn new() -> Option<Self> {
            let (device, queue) = wgpu::Device::noop(&Default::default());
            let ui = Ui::new(&device, &queue, crate::ui::text::Fonts::find());
            if !ui.text.has_fonts() {
                return None;
            }
            let track = |i| TrackRow {
                title: format!("Track {i}"),
                artist: String::new(),
                duration: Some(60.0),
            };
            let mut desk = Self {
                ui,
                view: View::new(),
                settings: Settings::default(),
                tracks: (0..40).map(track).collect(),
                source: Source::Player,
                preset: 0,
                window: (1280.0, 760.0),
                scale: 1.0,
                input: Input::default(),
                asked: Vec::new(),
                moves: Vec::new(),
            };
            desk.view.pin = true;
            desk.settle();
            Some(desk)
        }

        /// One frame, `dt` seconds after the last, and what it asks for.
        fn frame(&mut self, dt: f32) {
            let px = |logical: f32| (logical * self.scale).round() as u32;
            let size = (px(self.window.0), px(self.window.1));
            self.ui.begin(size, self.scale, dt, self.input);
            let model = Model {
                source: self.source,
                playing: true,
                position: 10.0,
                duration: 60.0,
                title: "Track 0",
                subtitle: "",
                has_art: false,
                tracks: &self.tracks,
                current: Some(0),
                preset: self.preset,
                palette: 0,
                colors: &[[0.5; 3]; COLORS_SHOWN],
                settings: &self.settings,
                fullscreen: false,
                fps: 60.0,
                display_hz: Some(60),
                spectrum: &[0; 64],
                beat: 0.0,
                voices: [0.0; 5],
                ear: Ear::default(),
                dropping: false,
                updates: true,
                version_note: "",
                update_check: UpdateCheck::Ready,
                support: Support::oldest(),
                volume: Loudness {
                    level: 0.5,
                    muted: false,
                    system: false,
                    locked: None,
                },
            };
            let asked = self.view.build(&mut self.ui, &model);
            self.ui.finish();
            self.input.pressed = false;
            self.input.released = false;
            self.input.scroll = 0.0;
            for action in asked {
                match action {
                    Action::MovePanel(panel, place) => {
                        self.settings.places.set(panel, place);
                        self.moves.push((panel, place));
                        continue;
                    }
                    Action::TogglePanel(panel) => self.view.toggle_panel(panel, &mut self.settings),
                    _ => {}
                }
                self.asked.push(action);
            }
        }

        /// Wait until everything that moves by itself has got there.
        fn settle(&mut self) {
            for _ in 0..30 {
                self.frame(0.1);
            }
        }

        /// Press a panel's key.
        fn key(&mut self, panel: Panel) {
            self.view.toggle_panel(panel, &mut self.settings);
            self.settle();
        }

        fn open(&self, panel: Panel) -> bool {
            self.view.panels.open(panel).is_some()
        }

        /// Whether a panel shows the button that closes it.
        fn closable(&self, panel: Panel) -> bool {
            let shown = self.ui.anims.get(&id("panel-close", panel as usize));
            shown.is_some_and(|(shown, _)| *shown > 0.05)
        }

        fn r(&self, panel: Panel) -> Rect {
            self.view.panels.up[panel as usize].expect("not up").r
        }

        fn point(&mut self, at: (f32, f32)) {
            self.input.mouse = at;
            self.input.inside = true;
            self.frame(1.0 / 60.0);
        }

        fn button(&mut self, down: bool) {
            self.input.button(down);
            self.frame(1.0 / 60.0);
        }

        fn click(&mut self, at: (f32, f32)) {
            self.point(at);
            self.button(true);
            self.button(false);
        }

        fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
            self.point(from);
            self.button(true);
            self.point(((from.0 + to.0) * 0.5, (from.1 + to.1) * 0.5));
            self.point(to);
            self.button(false);
        }

        /// Drag a panel until its corner is at `to`.
        fn put(&mut self, panel: Panel, to: (f32, f32)) {
            let (r, from) = (self.r(panel), grip(self.r(panel)));
            self.drag(from, (from.0 + to.0 - r.x, from.1 + to.1 - r.y));
        }

        fn asked(&mut self) -> Vec<Action> {
            std::mem::take(&mut self.asked)
        }
    }

    /// Where any panel has nothing but its glass: beside its title, or its
    /// first row.
    fn grip(r: Rect) -> (f32, f32) {
        (r.x + 30.0, r.y + 24.0)
    }

    fn corner(r: Rect) -> (f32, f32) {
        (r.x, r.y)
    }

    fn middle(r: Rect) -> (f32, f32) {
        (r.cx(), r.cy())
    }

    #[test]
    fn a_panel_is_kept_inside_the_window() {
        for window in [
            (780.0, 520.0),
            (1280.0, 760.0),
            (3840.0, 2160.0),
            (300.0, 170.0),
            (90.0, 80.0),
        ] {
            for size in [(96.0, 161.0), (284.0, 460.0), (560.0, 466.0)] {
                for at in [-5000.0, -1.0, 0.0, 7.5, 8.0, 133.25, 420.0, 5000.0] {
                    for r in [
                        inside(Rect::new(at, 20.0, size.0, size.1), window),
                        inside(Rect::new(20.0, at, size.0, size.1), window),
                    ] {
                        assert_eq!((r.w, r.h), size);
                        for (at, size, window) in [(r.x, r.w, window.0), (r.y, r.h, window.1)] {
                            if size > window {
                                assert_eq!(at, 0.0, "{r:?} in {window:?}");
                                continue;
                            }
                            let edge = ((window - size) * 0.5).min(EDGE);
                            assert!(at >= edge && at + size <= window - edge, "{r:?} in {window:?}");
                        }
                        // Where it was let be, it stays.
                        assert_eq!(inside(r, window), r);
                    }
                }
            }
        }
    }

    #[test]
    fn a_place_means_the_same_in_another_window() {
        let window = (1280.0, 760.0);
        let size = (96.0, 161.0);
        let (right, bottom) = (window.0 - 96.0 - EDGE, window.1 - 161.0 - EDGE);
        let place = |x, y| Place { x, y, size, window };
        // The same window: exactly there.
        assert_eq!(place(612.3, 77.7).within(window, size), (612.3, 77.7));
        for other in [(780.0, 520.0), (1920.0, 1080.0), (3840.0, 1200.0)] {
            let room = (other.0 - 96.0 - 2.0 * EDGE, other.1 - 161.0 - 2.0 * EDGE);
            for (sx, x) in [(0.0, EDGE), (0.5, (EDGE + right) * 0.5), (1.0, right)] {
                for (sy, y) in [(0.0, EDGE), (0.5, (EDGE + bottom) * 0.5), (1.0, bottom)] {
                    let (ox, oy) = place(x, y).within(other, size);
                    assert!((ox - EDGE - sx * room.0).abs() < 0.01, "{x} went to {ox} in {other:?}");
                    assert!((oy - EDGE - sy * room.1).abs() < 0.01, "{y} went to {oy} in {other:?}");
                }
            }
        }
        // A panel that has grown since, or a window it had no room in, or a
        // file that makes no sense: still somewhere inside.
        let grown = (284.0, 460.0);
        for place in [
            place(right, bottom),
            Place {
                window: (96.0, 161.0),
                ..place(0.0, 0.0)
            },
            Place {
                window: (0.0, 0.0),
                size: (0.0, 0.0),
                ..place(EDGE, EDGE)
            },
        ] {
            let (x, y) = place.within((780.0, 520.0), grown);
            let r = Rect::new(x, y, grown.0, grown.1);
            assert_eq!(inside(r, (780.0, 520.0)), r, "{place:?}");
        }
    }

    /// In every window from the smallest there is (780 by 520) up, the panels
    /// are where they were before they could be moved, whichever are open.
    #[test]
    fn a_panel_never_moved_is_where_it_always_was() {
        let Some(mut desk) = Desk::new() else { return };
        for panel in [Panel::Key, Panel::Ear, Panel::Help] {
            desk.key(panel);
        }
        for w in (780..=2560).step_by(178) {
            for h in (520..=1440).step_by(92) {
                let (w, h) = (w as f32, h as f32);
                desk.window = (w, h);
                let dock = h - 112.0;
                // With the sheet open, and with the queue.
                for sheet in [true, false] {
                    desk.view.about_open = sheet;
                    desk.view.queue_open = !sheet;
                    desk.settle();
                    let key = Rect::new(16.0, ((76.0 + dock - 161.0) * 0.5).max(84.0), 96.0, 161.0);
                    if sheet {
                        let about = desk.r(Panel::About);
                        assert_eq!((about.x, about.y, about.w), (20.0, 78.0, 360.0));
                        assert!(about.bottom() <= dock - 14.0, "{about:?} in {w} by {h}");
                        // The voices key is under it, or beside it.
                        let under = about.bottom() + 12.0;
                        let at = if under + 161.0 <= dock - 12.0 {
                            (20.0, under)
                        } else {
                            (392.0, key.y)
                        };
                        assert_eq!(corner(desk.r(Panel::Key)), at, "in {w} by {h}");
                        let ear = desk.r(Panel::Ear);
                        assert_eq!((ear.x, ear.w), (w - 300.0, 284.0));
                        let off = ear.cy() - (76.0 + dock) * 0.5;
                        assert!(off.abs() < 0.01 || ear.y == 84.0, "{ear:?} in {w} by {h}");
                    } else {
                        assert_eq!(desk.r(Panel::Key), key, "in {w} by {h}");
                        let queue = Rect::new(w - 360.0, 78.0, 340.0, dock - 92.0);
                        assert_eq!(desk.r(Panel::Queue), queue, "in {w} by {h}");
                    }
                    let help = Rect::new((w - 560.0) * 0.5, (h - 500.0) * 0.5, 560.0, 500.0);
                    assert_eq!(desk.r(Panel::Help), help, "in {w} by {h}");
                }
            }
        }
        assert_eq!(desk.moves, []);
    }

    #[test]
    fn a_dragged_panel_follows_the_pointer() {
        let Some(mut desk) = Desk::new() else { return };
        for panel in Panel::ALL {
            desk.key(panel);
            let was = desk.r(panel);
            let from = grip(was);
            let by = |x: f32, y: f32| (from.0 + x, from.1 + y);
            desk.point(from);
            assert_eq!(desk.ui.pointer, Pointer::Grab, "{panel:?}");
            desk.button(true);
            assert_eq!(desk.ui.pointer, Pointer::Grabbing, "{panel:?}");
            // A hand is never quite still: this is no drag yet.
            for (x, y) in [(1.0, 0.0), (-2.0, 3.0)] {
                desk.point(by(x, y));
                assert_eq!(desk.r(panel), was, "{panel:?}");
            }
            // This is, and then it is held to the pointer's every move, also
            // back to where it began, but not out of the window.
            for (x, y) in [
                (60.0, 4.0),
                (61.5, 37.25),
                (-3000.0, 2.0),
                (2.0, -900.0),
                (1.0, 0.0),
                (9.0, 7.0),
            ] {
                desk.point(by(x, y));
                let to = inside(Rect::new(was.x + x, was.y + y, was.w, was.h), desk.window);
                assert_eq!(desk.r(panel), to, "{panel:?}");
            }
            desk.button(false);
            // Let go, it stays there.
            let there = desk.r(panel);
            desk.point((700.0, 20.0));
            desk.settle();
            assert_eq!(desk.r(panel), there, "{panel:?}");
            assert_eq!(desk.moves.last().map(|(moved, _)| *moved), Some(panel));
            assert_eq!(desk.asked(), [], "{panel:?}");
            desk.key(panel);
        }
    }

    #[test]
    fn a_press_that_does_not_move_is_a_click() {
        let Some(mut desk) = Desk::new() else { return };
        desk.key(Panel::Queue);
        let was = desk.r(Panel::Queue);
        // On its glass nothing comes of it.
        let at = grip(was);
        desk.click(at);
        desk.drag(at, (at.0 + 2.0, at.1 - 2.0));
        assert_eq!((desk.asked(), desk.moves.len()), (vec![], 0));
        // On a row it plays the track, also when the hand is not quite still.
        let row = |i: usize| (was.x + 200.0, was.y + 50.0 + 46.0 * i as f32 + 23.0);
        desk.click(row(2));
        desk.drag(row(3), (row(3).0 + 10.0, row(3).1));
        assert_eq!(desk.asked(), [Action::PlayIndex(2), Action::PlayIndex(3)]);
        // Neither a row nor a button moves the panel along with the pointer.
        let clear = (was.right() - 82.0, was.y + 26.0);
        for from in [row(1), clear, (was.right() - 35.0, was.y + 26.0)] {
            desk.drag(from, (from.0 - 90.0, from.1 + 120.0));
        }
        assert_eq!((desk.asked(), desk.moves.len()), (vec![], 0));
        assert_eq!(desk.r(Panel::Queue), was);
        // Nor is a double click on a track one on the panel.
        desk.put(Panel::Queue, (400.0, 100.0));
        desk.moves.clear();
        for _ in 0..2 {
            desk.click((600.0, 173.0));
            assert_eq!(desk.ui.pointer, Pointer::Hand);
        }
        assert_eq!(desk.moves, []);
    }

    /// A click over within one frame, as at a low frame rate, is one too; and
    /// the pointer counts where it went down and came up, not where it has
    /// got to since.
    #[test]
    fn a_press_counts_where_it_landed() {
        let Some(mut desk) = Desk::new() else { return };
        desk.key(Panel::Queue);
        desk.key(Panel::Key);
        let row = (1100.0, 151.0);
        desk.point(row);
        desk.input.button(true);
        desk.input.button(false);
        desk.frame(0.1);
        assert_eq!(desk.asked(), [Action::PlayIndex(0)]);
        // It has left the voices key by the time a frame is drawn.
        let was = desk.r(Panel::Key);
        desk.point(grip(was));
        desk.input.button(true);
        desk.point((600.0, 300.0));
        desk.point((600.0, 301.0));
        desk.button(false);
        let from = grip(was);
        let to = (was.x + 600.0 - from.0, was.y + 301.0 - from.1);
        assert_eq!(corner(desk.r(Panel::Key)), to);
        // A click is one, and a panel stays where it is dropped, however far
        // the pointer has got by the next frame.
        desk.moves.clear();
        for on in [(600.0, 301.0), (640.0, 709.0)] {
            desk.point(on);
            desk.button(true);
            desk.input.button(false);
            desk.point((on.0 + 60.0, on.1 - 90.0));
        }
        assert_eq!((desk.asked(), desk.moves.len()), (vec![Action::TogglePlay], 0));
        desk.point((600.0, 301.0));
        desk.button(true);
        desk.point((640.0, 301.0));
        desk.input.button(false);
        desk.point((700.0, 400.0));
        assert_eq!(corner(desk.r(Panel::Key)), (to.0 + 40.0, to.1));
    }

    #[test]
    fn the_panel_touched_last_gets_the_click_and_the_wheel() {
        let Some(mut desk) = Desk::new() else { return };
        desk.key(Panel::Key);
        desk.key(Panel::Queue);
        // The voices key, over the left half of the queue's first rows.
        desk.put(Panel::Key, (930.0, 120.0));
        let (both, queue) = ((1000.0, 151.0), (1150.0, 151.0));
        assert!(desk.r(Panel::Key).contains(both) && desk.r(Panel::Queue).contains(both));
        let scrolled = |desk: &mut Desk, at| {
            desk.point(at);
            desk.input.scroll = -4.0;
            desk.settle();
        };
        // It was touched last, so it is on top.
        desk.click(both);
        scrolled(&mut desk, both);
        assert_eq!(desk.asked(), []);
        // The queue is still where the wheel would have moved it from. That
        // click brings it to the top, and all of it is within reach.
        desk.click(queue);
        desk.click(both);
        assert_eq!(desk.asked(), [Action::PlayIndex(0), Action::PlayIndex(0)]);
        scrolled(&mut desk, both);
        desk.click(both);
        assert!(!matches!(desk.asked()[..], [Action::PlayIndex(0)]));
        // And opening one is touching it. (Closing it is not.)
        desk.key(Panel::Key);
        assert_eq!(desk.view.panels.stack()[3..], [Panel::Queue, Panel::Help]);
        desk.key(Panel::Key);
        desk.click(both);
        assert_eq!(desk.asked(), []);
        // Its x is all its own, also where it reaches past the corner.
        let r = desk.r(Panel::Key);
        let x = Panel::Key.close_button(r);
        let tip = (x.right() - 1.0, x.cy());
        assert!(!r.contains(tip) && desk.r(Panel::Queue).contains(tip));
        desk.click(tip);
        assert_eq!(desk.asked(), [Action::TogglePanel(Panel::Key)]);
    }

    #[test]
    fn raising_a_panel_leaves_the_others_as_they_lay() {
        let mut panels = Panels::new();
        panels.raise(Panel::Ear);
        // (Nothing comes over the shortcut reference.)
        let up = [Panel::Key, Panel::About, Panel::Queue, Panel::Ear, Panel::Help];
        assert_eq!(panels.stack(), up);
    }

    #[test]
    fn nothing_reaches_what_a_panel_covers() {
        let Some(mut desk) = Desk::new() else { return };
        // The dock's play button, and a button in the top bar.
        let play = (640.0, 709.0);
        let palettes = (1144.0, 38.0);
        desk.click(play);
        assert_eq!(desk.asked(), [Action::TogglePlay]);
        for panel in [Panel::Key, Panel::Ear, Panel::About, Panel::Queue] {
            desk.key(panel);
            desk.put(panel, (600.0, 700.0));
            assert!(desk.r(panel).contains(play), "{panel:?}");
            let open = desk.view.popover;
            desk.click(play);
            assert!(!desk.asked().contains(&Action::TogglePlay), "{panel:?}");
            desk.put(panel, (1100.0, 8.0));
            assert!(desk.r(panel).contains(palettes), "{panel:?}");
            desk.click(palettes);
            assert_eq!(desk.view.popover, open, "{panel:?}");
            desk.key(panel);
        }
        // (With nothing over it, it answers.)
        desk.asked();
        desk.click(play);
        desk.click(palettes);
        assert_eq!(desk.asked(), [Action::TogglePlay]);
        assert_ne!(desk.view.popover, Popover::None);
        // What a button opened, it closes; and the dock's does as Q does.
        desk.click(palettes);
        assert_eq!(desk.view.popover, Popover::None);
        desk.click((1147.0, 709.0));
        assert_eq!(desk.asked(), [Action::TogglePanel(Panel::Queue)]);
    }

    #[test]
    fn a_hidden_queue_takes_no_clicks() {
        let Some(mut desk) = Desk::new() else { return };
        desk.key(Panel::Queue);
        desk.view.hidden = true;
        desk.settle();
        desk.click((1100.0, 151.0));
        assert_eq!(desk.asked(), []);
    }

    #[test]
    fn popovers_open_over_the_panels() {
        let Some(mut desk) = Desk::new() else { return };
        // The voices key, under the last rows of the palettes and out beyond
        // them.
        let end = palettes_rect(1280.0, 760.0).0.bottom();
        desk.key(Panel::Key);
        desk.put(Panel::Key, (1060.0, end - 135.0));
        desk.key(Panel::About);
        desk.moves.clear();
        desk.view.popover = Popover::Palette;
        desk.settle();
        let stack = desk.view.panels.stack();
        let was = desk.r(Panel::Key);
        // A row of the palettes, with the key under it.
        let row = (1100.0, end - 125.0);
        assert!(was.contains(row));
        desk.click(row);
        assert!(matches!(desk.asked()[..], [Action::SetPalette(_)]));
        desk.drag(row, (900.0, 300.0));
        assert_eq!((desk.r(Panel::Key), desk.moves.len()), (was, 0));
        assert_eq!(desk.view.popover, Popover::Palette);
        // Nor is the key touched by it.
        assert_eq!(desk.view.panels.stack(), stack);
        desk.point(row);
        assert_eq!(desk.view.panels.under(), None);
        // Where it sticks out from under them it answers, and that closes
        // them.
        let below = (1100.0, end + 6.0);
        assert!(was.contains(below));
        desk.drag(below, (1000.0, end + 6.0));
        assert_eq!(desk.view.popover, Popover::None);
        assert_eq!(corner(desk.r(Panel::Key)), (was.x - 100.0, was.y));
    }

    /// The button the genres hang from is as wide as its words, so it is
    /// looked for.
    #[test]
    fn the_genres_open_over_the_panels() {
        let Some(mut desk) = Desk::new() else { return };
        let mut along = (100..640).step_by(10).map(|x| (x as f32, 38.0));
        let button = along.find(|&at| {
            desk.click(at);
            desk.view.popover == Popover::Genre
        });
        let button = button.expect("no button");
        // It closes them as well.
        desk.click(button);
        assert_eq!(desk.view.popover, Popover::None);
        // The third of them, with the voices key under it.
        desk.key(Panel::Key);
        desk.put(Panel::Key, (button.0, 120.0));
        desk.click(button);
        desk.asked();
        let row = (button.0 + 10.0, 161.0);
        assert!(desk.r(Panel::Key).contains(row));
        desk.click(row);
        assert_eq!(desk.asked(), [Action::SetGenre(2)]);
    }

    /// The panel can be closed by its key while the pointer still has it.
    #[test]
    fn a_panel_closed_in_mid_drag_is_let_go() {
        let Some(mut desk) = Desk::new() else { return };
        desk.key(Panel::Key);
        desk.point(grip(desk.r(Panel::Key)));
        desk.button(true);
        desk.point((600.0, 300.0));
        desk.key(Panel::Key);
        desk.button(false);
        desk.key(Panel::Key);
        let was = desk.r(Panel::Key);
        desk.point((300.0, 400.0));
        assert_eq!(desk.r(Panel::Key), was);
    }

    #[test]
    fn a_double_click_puts_a_panel_back() {
        let Some(mut desk) = Desk::new() else { return };
        for panel in Panel::ALL {
            desk.key(panel);
            let usual = desk.r(panel);
            desk.put(panel, (150.0, 60.0));
            let put = desk.r(panel);
            assert_ne!(put, usual, "{panel:?}");
            // Two clicks a while apart are no double click.
            for _ in 0..2 {
                desk.click(grip(put));
                desk.settle();
            }
            // Nor is one before a drag.
            desk.click(grip(put));
            desk.put(panel, (170.0, 60.0));
            let put = desk.r(panel);
            assert_eq!(corner(put), (170.0, 60.0), "{panel:?}");
            desk.settle();
            desk.click(grip(put));
            desk.click(grip(put));
            assert_eq!(desk.moves.pop(), Some((panel, None)));
            assert_eq!(desk.settings.places, Places::default());
            // It glides there, rather than jumping.
            desk.frame(1.0 / 60.0);
            let gone = (desk.r(panel).x - put.x).abs() / (usual.x - put.x).abs();
            assert!(gone > 0.0 && gone < 0.6, "{panel:?}: {gone} of the way at once");
            desk.settle();
            assert_eq!(desk.r(panel), usual, "{panel:?}");
            // And there, a double click does nothing.
            desk.moves.clear();
            desk.click(grip(usual));
            desk.click(grip(usual));
            assert_eq!((desk.moves.len(), desk.asked().len()), (0, 0), "{panel:?}");
            desk.key(panel);
        }
    }

    #[test]
    fn the_first_drag_tells_how_to_undo_it() {
        let Some(mut desk) = Desk::new() else { return };
        desk.key(Panel::Key);
        for (to, told) in [((300.0, 200.0), 1), ((400.0, 300.0), 0)] {
            assert_eq!(desk.view.toasts.len(), 0);
            desk.put(Panel::Key, to);
            assert_eq!(desk.view.toasts.len(), told, "{to:?}");
            desk.settle();
        }
    }

    #[test]
    fn every_panel_has_a_button_that_closes_it() {
        let Some(mut desk) = Desk::new() else { return };
        for panel in Panel::ALL {
            // In its usual place, and in the top right corner of the window.
            for moved in [false, true] {
                desk.key(panel);
                if moved {
                    desk.put(panel, (5000.0, -5000.0));
                }
                assert!(desk.open(panel), "{panel:?}");
                let r = desk.r(panel);
                let button = panel.close_button(r);
                assert!(button.right() <= desk.window.0 && button.y >= 0.0, "{panel:?}");
                // The part of it that is past the panel's corner is the
                // panel's too.
                let tip = (button.right() - 1.0, button.y + 1.0);
                assert!(!r.contains(tip), "{panel:?}");
                for at in [middle(button), tip] {
                    desk.point(at);
                    assert_eq!(desk.view.panels.under(), Some(panel));
                    assert_eq!(desk.ui.pointer, Pointer::Hand, "{panel:?}");
                }
                // It is the button's as far as its edge, and a second click
                // finds nothing there any more.
                desk.click((button.cx() - 7.5, button.cy() + 7.5));
                desk.click(middle(button));
                assert_eq!(desk.asked(), [Action::TogglePanel(panel)]);
                assert!(!desk.open(panel), "{panel:?}");
                // Those that stay up when the rest fades, fade themselves.
                let fades = matches!(panel, Panel::Key | Panel::Ear | Panel::About);
                assert_eq!(desk.view.panels.up[panel as usize].is_some(), fades, "{panel:?}");
                // The next time the panel opens, it is there only with the
                // pointer.
                desk.point((640.0, 20.0));
                desk.settle();
                desk.view.toggle_panel(panel, &mut desk.settings);
                desk.frame(1.0 / 60.0);
                assert!(!desk.closable(panel), "{panel:?}");
                desk.key(panel);
            }
        }
    }

    #[test]
    fn only_the_panel_under_the_pointer_shows_its_button() {
        let Some(mut desk) = Desk::new() else { return };
        desk.key(Panel::Key);
        desk.key(Panel::Queue);
        let (key, queue) = (grip(desk.r(Panel::Key)), grip(desk.r(Panel::Queue)));
        for (at, shown) in [
            (key, (true, false)),
            (queue, (false, true)),
            ((640.0, 300.0), (false, false)),
        ] {
            desk.point(at);
            desk.settle();
            assert_eq!(
                (desk.closable(Panel::Key), desk.closable(Panel::Queue)),
                shown,
                "{at:?}"
            );
        }
    }

    #[test]
    fn the_shortcut_reference_covers_everything() {
        let Some(mut desk) = Desk::new() else { return };
        desk.key(Panel::Queue);
        desk.put(Panel::Queue, (470.0, 78.0));
        desk.key(Panel::Help);
        // A track under it, and the play button beside it.
        let play = (640.0, 709.0);
        for (at, pointer) in [((640.0, 300.0), Pointer::Grab), (play, Pointer::Arrow)] {
            desk.point(at);
            assert_eq!(desk.ui.pointer, pointer, "{at:?}");
        }
        // The click that closes it goes on to what is there.
        desk.click(play);
        assert_eq!(desk.asked(), [Action::TogglePlay]);
    }

    /// Where the panels were put is kept, but not which was on top. The
    /// voices key fits beneath the ear readout as a whole.
    #[test]
    fn the_voices_key_is_not_lost_beneath_the_readout() {
        let Some(mut desk) = Desk::new() else { return };
        desk.key(Panel::Ear);
        desk.key(Panel::Key);
        let ear = desk.r(Panel::Ear);
        desk.put(Panel::Key, (ear.x + 150.0, ear.y + 100.0));
        // The next start.
        desk.view = View::new();
        desk.settle();
        let key = desk.r(Panel::Key);
        assert!(ear.contains(corner(key)) && ear.contains((key.right(), key.bottom())));
        assert_eq!(desk.view.panels.at(middle(key)), Some(Panel::Key));
    }

    #[test]
    fn a_click_on_the_shortcut_reference_keeps_it_open() {
        let Some(mut desk) = Desk::new() else { return };
        desk.key(Panel::Key);
        desk.key(Panel::Help);
        desk.click(middle(desk.r(Panel::Help)));
        desk.put(Panel::Help, (300.0, 100.0));
        assert_eq!(desk.view.popover, Popover::Help);
        // Beside it is out, wherever it was put. Even another panel that
        // lies there is no part of it.
        assert_eq!(desk.view.panels.at(middle(desk.r(Panel::Key))), None);
        desk.click((200.0, 400.0));
        assert_eq!(desk.view.popover, Popover::None);
        assert!(!desk.open(Panel::Help) && desk.open(Panel::Key));
    }

    #[test]
    fn the_pointer_does_not_fade_on_a_panel() {
        let Some(mut desk) = Desk::new() else { return };
        desk.view.pin = false;
        let rest = |desk: &mut Desk, at| {
            desk.point(at);
            for _ in 0..100 {
                desk.frame(0.1);
            }
            desk.view.hide_cursor
        };
        assert!(rest(&mut desk, (640.0, 300.0)));
        for panel in [Panel::Key, Panel::Ear, Panel::About] {
            desk.key(panel);
            let r = desk.r(panel);
            assert!(!rest(&mut desk, middle(r)), "{panel:?}");
            // Beside it, it does; and the panel stays up without it.
            assert!(rest(&mut desk, (640.0, 300.0)), "{panel:?}");
            assert_eq!(desk.r(panel), r);
            desk.key(panel);
        }
    }

    /// All that is told of a pointer that leaves is that it has: where it
    /// was last stays as it is.
    #[test]
    fn a_pointer_that_has_left_the_window_is_on_nothing() {
        let Some(mut desk) = Desk::new() else { return };
        desk.key(Panel::Key);
        desk.point(grip(desk.r(Panel::Key)));
        desk.input.inside = false;
        desk.frame(1.0 / 60.0);
        assert_eq!((desk.view.panels.under(), desk.ui.pointer), (None, Pointer::Arrow));
    }

    /// On the landing screen the voices key and the cards make room for the
    /// sheet, until it is moved.
    #[test]
    fn the_landing_makes_room_for_the_sheet_until_it_is_moved() {
        let Some(mut desk) = Desk::new() else { return };
        (desk.window, desk.source) = ((780.0, 520.0), Source::None);
        desk.key(Panel::Key);
        desk.key(Panel::About);
        assert!(!desk.open(Panel::Key));
        desk.put(Panel::About, (400.0, 180.0));
        desk.settle();
        assert!(desk.open(Panel::Key));
        // The first card begins at 70 again. Beside the sheet it would at 120.
        desk.key(Panel::Key);
        desk.click((90.0, 265.0));
        assert_eq!(desk.asked(), [Action::OpenFiles]);
    }

    #[test]
    fn the_voices_key_makes_way_until_it_or_the_sheet_is_moved() {
        let Some(mut desk) = Desk::new() else { return };
        desk.key(Panel::Key);
        let home = desk.r(Panel::Key);
        desk.key(Panel::About);
        let aside = desk.r(Panel::Key);
        assert_ne!(aside, home);
        // The sheet moved: the key goes home.
        desk.put(Panel::About, (400.0, 100.0));
        desk.settle();
        assert_eq!(desk.r(Panel::Key), home);
        // The sheet put back: it steps aside again.
        let sheet = desk.r(Panel::About);
        desk.click(grip(sheet));
        desk.click(grip(sheet));
        desk.settle();
        assert_eq!(desk.r(Panel::Key), aside);
        // The key moved: it stays, whatever the sheet does.
        desk.put(Panel::Key, (600.0, 200.0));
        for _ in 0..2 {
            desk.key(Panel::About);
            assert_eq!(corner(desk.r(Panel::Key)), (600.0, 200.0));
        }
    }

    #[test]
    fn the_ear_readout_makes_way_until_it_or_the_queue_is_moved() {
        let Some(mut desk) = Desk::new() else { return };
        desk.key(Panel::Ear);
        let home = desk.r(Panel::Ear);
        desk.key(Panel::Queue);
        assert!(!desk.open(Panel::Ear));
        // The queue is dragged off, if only a little: the readout is back,
        // under the queue that the pointer still has.
        let (from, both) = (grip(desk.r(Panel::Queue)), middle(home));
        desk.point(from);
        desk.button(true);
        desk.point((from.0 - 60.0, from.1));
        desk.settle();
        assert_eq!(desk.r(Panel::Ear), home);
        assert!(desk.r(Panel::Queue).contains(both));
        assert_eq!(desk.view.panels.at(both), Some(Panel::Queue));
        desk.button(false);
        assert_eq!(desk.view.panels.at(both), Some(Panel::Queue));
        // The queue put back: it makes way again.
        let queue = desk.r(Panel::Queue);
        desk.click(grip(queue));
        desk.click(grip(queue));
        desk.settle();
        assert!(!desk.open(Panel::Ear));
        // The readout moved: it stays, whatever opens, for as long as there
        // is something to hear.
        desk.key(Panel::Queue);
        desk.put(Panel::Ear, (300.0, 100.0));
        desk.key(Panel::Queue);
        desk.view.popover = Popover::Settings;
        desk.settle();
        assert!(desk.open(Panel::Ear));
        assert_eq!(corner(desk.r(Panel::Ear)), (300.0, 100.0));
        desk.source = Source::None;
        desk.settle();
        assert!(!desk.open(Panel::Ear));
    }

    #[test]
    fn a_panel_stays_inside_a_window_that_changes() {
        let Some(mut desk) = Desk::new() else { return };
        // Each in another corner, and the queue in the middle.
        let far = 5000.0;
        for (panel, to) in [
            (Panel::Key, (far, far)),
            (Panel::Ear, (far, -far)),
            (Panel::About, (-far, -far)),
            (Panel::Queue, (470.0, 100.0)),
            (Panel::Help, (-far, far)),
        ] {
            desk.key(panel);
            desk.put(panel, to);
        }
        let was = Panel::ALL.map(|panel| desk.r(panel));
        desk.moves.clear();
        for window in [
            (780.0, 520.0),
            (2560.0, 1440.0),
            (900.0, 1300.0),
            (400.0, 300.0),
            (640.0, 380.0),
        ] {
            for scale in [1.0, 1.5, 2.0] {
                (desk.window, desk.scale) = (window, scale);
                // From the first frame on.
                desk.frame(1.0 / 60.0);
                for _ in 0..2 {
                    for panel in Panel::ALL {
                        let r = desk.r(panel);
                        assert_eq!(inside(r, desk.ui.size), r, "{panel:?} in {window:?} at {scale}");
                    }
                    desk.settle();
                }
                if window.0 < 780.0 {
                    continue;
                }
                let (key, ear) = (desk.r(Panel::Key), desk.r(Panel::Ear));
                assert_eq!((key.right(), key.bottom()), (window.0 - EDGE, window.1 - EDGE));
                assert_eq!((ear.right(), ear.y), (window.0 - EDGE, EDGE));
                assert_eq!(corner(desk.r(Panel::About)), (EDGE, EDGE));
                assert!((desk.r(Panel::Queue).cx() - window.0 * 0.5).abs() < 1.0);
            }
        }
        // In the first window again, they are exactly where they were.
        (desk.window, desk.scale) = ((1280.0, 760.0), 1.0);
        desk.settle();
        assert_eq!(Panel::ALL.map(|panel| desk.r(panel)), was);
        assert_eq!(desk.moves, []);
    }

    /// The sheet is as tall as the preset's story, and keeps its head still
    /// when another story takes its place.
    #[test]
    fn the_sheet_keeps_its_place_whatever_it_tells() {
        let Some(mut desk) = Desk::new() else { return };
        desk.key(Panel::About);
        desk.put(Panel::About, (500.0, 150.0));
        let mut tall = std::collections::BTreeSet::new();
        let mut elsewhere = None;
        for preset in 0..crate::gfx::presets::PRESETS.len() {
            desk.preset = preset;
            desk.window = (1280.0, 760.0);
            desk.settle();
            let r = desk.r(Panel::About);
            assert_eq!(corner(r), (500.0, 150.0), "preset {preset}");
            tall.insert(r.h as u32);
            // Nor does it stand anywhere else in a larger window.
            desk.window = (1600.0, 1000.0);
            desk.settle();
            let at = corner(desk.r(Panel::About));
            assert_eq!(*elsewhere.get_or_insert(at), at, "preset {preset}");
        }
        assert!(tall.len() > 3, "all as tall: {tall:?}");
        let across = |x: f32, w: f32| (x - EDGE) / (w - 360.0 - 2.0 * EDGE);
        let x = elsewhere.unwrap().0;
        assert!((across(x, 1600.0) - across(500.0, 1280.0)).abs() < 1e-4, "at {x}");
        // At the foot of a window it stays there, also in one that it has to
        // shrink for.
        desk.put(Panel::About, (500.0, 5000.0));
        desk.window = (780.0, 400.0);
        desk.settle();
        let foot = desk.r(Panel::About).bottom();
        assert!((foot - (400.0 - EDGE)).abs() < 0.01, "at {foot}");
    }
}
