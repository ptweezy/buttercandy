//! The picture behind the window of the macOS disk image: the label on a
//! warm glow, as the landing screen shows it; drops of ink marbled in at the
//! edges, as Suminagashi marbles them, with a few droplets; and a thread of the
//! accent gradient pulled from the app to the Applications folder.
//!
//! Like the icon, it is drawn by the app itself, on the CPU, when a release
//! is packaged (`--dmg-background`), so it cannot drift from the logo or the
//! palette. Where things go comes from packaging/macos/dmg.json, which also
//! lays out the window for dmgbuild, so the picture and the icons on it
//! agree.
//!
//! On a picture, Finder writes the names under the icons in black, in light
//! and dark mode alike, and black is all but lost on a dark ground. So the
//! ground sinks almost to black by the line the names are written on, where
//! they vanish altogether rather than half-showing, and the picture says
//! what to do in the interface's own type instead.

use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap};
use serde_json::Value;

use crate::palette::{self, Palette};
use crate::ui::logo::{self, Logo};

/// The window's layout, in appdmg's format, as dmgbuild reads it.
const SPEC: &str = include_str!("../packaging/macos/dmg.json");

/// The ground: the app's own, lifted a shade at the top, where the label
/// glows, and sinking to a black floor, on which Finder's black names cannot
/// be seen at all. (On the app's own ground they still show faintly.)
const GROUND_TOP: u32 = 0x161020;
const GROUND: u32 = 0x100c16;
const FLOOR: u32 = 0x000000;
/// The landing screen's glow behind the label.
const GLOW: u32 = 0xf8db60;
/// The interface's text color.
const TEXT: [f32; 3] = [0.98, 0.97, 1.0];
/// What the picture says, under the icons.
const CAPTION: &str = "Drag buttercandy into Applications";

type Rgb = [f32; 3];

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Signed distance from (x, y) to a rounded box centered on (cx, cy).
fn round_box(x: f32, y: f32, (cx, cy): (f32, f32), (hw, hh): (f32, f32), r: f32) -> f32 {
    let r = r.min(hw).min(hh);
    let (qx, qy) = ((x - cx).abs() - hw + r, (y - cy).abs() - hh + r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

/// Distance from (x, y) to the segment a-b.
fn segment(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
    ((x - a.0 - dx * t).powi(2) + (y - a.1 - dy * t).powi(2)).sqrt()
}

/// What dmg.json says about the window, in points.
struct Layout {
    /// The whole window, title bar included. The picture starts under the
    /// title bar but is made this tall, so that it reaches the bottom of the
    /// window whatever height the title bar has.
    size: (f32, f32),
    icon: f32,
    text: f32,
    /// The centers of the app's icon and of the Applications folder's.
    app: (f32, f32),
    folder: (f32, f32),
}

impl Layout {
    fn read() -> Result<Self, String> {
        let spec: Value = serde_json::from_str(SPEC).map_err(|e| format!("dmg.json: {e}"))?;
        let num = |v: &Value, what: &str| {
            v.as_f64()
                .map(|n| n as f32)
                .ok_or(format!("dmg.json: {what} is not a number"))
        };
        let at = |kind: &str| -> Result<(f32, f32), String> {
            let item = spec["contents"]
                .as_array()
                .and_then(|items| items.iter().find(|i| i["type"] == kind))
                .ok_or(format!("dmg.json: no item of type {kind}"))?;
            Ok((num(&item["x"], "x")?, num(&item["y"], "y")?))
        };
        let window = &spec["window"]["size"];
        Ok(Self {
            size: (num(&window["width"], "width")?, num(&window["height"], "height")?),
            icon: num(&spec["icon-size"], "icon-size")?,
            text: num(&spec["text-size"], "text-size")?,
            app: at("file")?,
            folder: at("link")?,
        })
    }

    /// Where Finder writes an icon's name: the middle of its line, and half
    /// the room it can take. Measured on macOS 27: the line sits a little
    /// more than the text size below the icon, and a name as short as these
    /// two takes well under a grid cell.
    fn name(&self, (x, y): (f32, f32)) -> ((f32, f32), (f32, f32)) {
        (
            (x, y + self.icon * 0.5 + self.text * 1.45),
            (self.icon * 0.56, self.text),
        )
    }
}

/// The picture, in sRGB, a pixel at a time.
struct Canvas {
    w: u32,
    h: u32,
    /// Pixels per point.
    scale: f32,
    px: Vec<Rgb>,
}

impl Canvas {
    /// Lay `f`'s color over every pixel in a box of points, with the
    /// coverage it gives. `f` is asked about the center of each pixel, in
    /// points.
    fn paint(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), mut f: impl FnMut(f32, f32) -> Option<(Rgb, f32)>) {
        let s = self.scale;
        let (px0, py0) = ((x0 * s).floor().max(0.0) as u32, (y0 * s).floor().max(0.0) as u32);
        let (px1, py1) = (
            ((x1 * s).ceil().max(0.0) as u32).min(self.w),
            ((y1 * s).ceil().max(0.0) as u32).min(self.h),
        );
        for py in py0..py1 {
            for px in px0..px1 {
                let (x, y) = ((px as f32 + 0.5) / s, (py as f32 + 0.5) / s);
                if let Some((color, a)) = f(x, y)
                    && a > 0.0
                {
                    let d = &mut self.px[(py * self.w + px) as usize];
                    *d = mix(*d, color, a.min(1.0));
                }
            }
        }
    }

    /// Lay a straight-alpha RGBA image over the picture, its top-left
    /// corner at (x, y) in pixels.
    fn place(&mut self, rgba: &[u8], (x, y): (u32, u32), w: u32, h: u32) {
        for sy in 0..h.min(self.h.saturating_sub(y)) {
            for sx in 0..w.min(self.w.saturating_sub(x)) {
                let s = &rgba[((sy * w + sx) * 4) as usize..][..4];
                let d = &mut self.px[((y + sy) * self.w + x + sx) as usize];
                *d = mix(*d, [s[0], s[1], s[2]].map(|c| c as f32 / 255.0), s[3] as f32 / 255.0);
            }
        }
    }

    fn rgb8(&self) -> Vec<u8> {
        self.px
            .iter()
            .flat_map(|c| c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8))
            .collect()
    }
}

/// A drop of marbled ink: rings of the palette's colors round a clear eye,
/// combed out of round by a slow swirl, as Suminagashi's drops are once the
/// marbler has worked them.
struct Drop {
    at: (f32, f32),
    radius: f32,
    rings: f32,
    /// Where on the palette the innermost ring is; each ring outward moves
    /// on a little.
    hue: f32,
    step: f32,
    /// How hard the comb has worked it, and which way.
    comb: f32,
    seed: f32,
    strength: f32,
}

impl Drop {
    fn ink(&self, pal: &Palette, x: f32, y: f32, scale: f32) -> Option<(Rgb, f32)> {
        let (mut qx, mut qy) = ((x - self.at.0) / self.radius, (y - self.at.1) / self.radius);
        if qx * qx + qy * qy > 1.6 {
            return None;
        }
        // A twist that is strongest at the eye, then a few octaves of slow
        // swirl on top.
        let r0 = (qx * qx + qy * qy).sqrt();
        let (s, c) = (self.comb * (1.0 - r0).max(0.0).powi(2)).sin_cos();
        (qx, qy) = (qx * c - qy * s, qx * s + qy * c);
        let mut amp = 0.07 * self.comb.abs().max(0.6);
        let mut freq = 2.6;
        for k in 0..3 {
            let k = k as f32;
            let (wx, wy) = (
                (qy * freq + self.seed * 1.7 + k * 2.1).sin(),
                (qx * freq - self.seed * 2.3 + k * 1.3).sin(),
            );
            qx += amp * wx;
            qy += amp * wy;
            amp *= 0.5;
            freq *= 1.9;
        }
        let r = (qx * qx + qy * qy).sqrt();
        let t = r * self.rings;
        let ring = t.floor();
        let band = t - ring;
        // About a pixel, in rings, so that the edges are crisp but smooth.
        let aa = self.rings / (self.radius * scale) * 0.9;
        let (on, off) = (0.10, 0.52);
        let line = smoothstep(on - aa, on + aa, band) * (1.0 - smoothstep(off - aa, off + aa, band));
        // Each ring is brightest at its leading edge, where the ink is
        // freshest, and falls away behind it.
        let lit = 1.0 - 0.45 * smoothstep(on, off, band);
        let fresh = 1.0 - smoothstep(on, on + 0.12, band);
        // The last ring ends cleanly; the eye is clear.
        let fade = (1.0 - smoothstep(0.92, 1.0, r)) * smoothstep(0.08, 0.14, r);
        let color = mix(pal.color(self.hue + self.step * ring), [1.0, 0.96, 0.86], 0.35 * fresh);
        Some((color, line * lit * fade * self.strength))
    }
}

/// Draw `text` centered on (cx, cy), in points.
fn caption(canvas: &mut Canvas, text: &str, (cx, cy): (f32, f32), size: f32, weight: u16, color: Rgb, a: f32) {
    let mut fonts = FontSystem::new();
    let family = crate::ui::text::pick_family(&fonts);
    let mut swash = SwashCache::new();
    let s = canvas.scale;
    let mut buffer = Buffer::new(&mut fonts, Metrics::new(size * s, (size * 1.3 * s).ceil()));
    buffer.set_wrap(Wrap::None);
    buffer.set_size(None, None);
    let attrs = Attrs::new().family(Family::Name(&family)).weight(Weight(weight));
    buffer.set_text(text, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(&mut fonts, false);
    let width = buffer.layout_runs().map(|r| r.line_w).fold(0.0, f32::max);
    let height = (size * 1.3 * s).ceil();
    let (x0, y0) = (
        (cx * s - width * 0.5).round() as i32,
        (cy * s - height * 0.5).round() as i32,
    );
    let (w, h) = (canvas.w as i32, canvas.h as i32);
    buffer.draw(&mut fonts, &mut swash, Color::rgb(255, 255, 255), |x, y, bw, bh, c| {
        let cover = c.a() as f32 / 255.0 * a;
        for py in y0 + y..y0 + y + bh as i32 {
            for px in x0 + x..x0 + x + bw as i32 {
                if (0..w).contains(&px) && (0..h).contains(&py) {
                    let d = &mut canvas.px[(py * w + px) as usize];
                    *d = mix(*d, color, cover);
                }
            }
        }
    });
}

/// Save the picture behind the disk image's window, at `scale` pixels per
/// point (2 for the Retina copy).
pub fn save_background(path: &str, scale: f32) -> Result<(), String> {
    if !(1.0..=4.0).contains(&scale) || scale.fract() != 0.0 {
        return Err("--dmg-background takes a --scale of 1, 2, 3 or 4".into());
    }
    let canvas = draw(&Layout::read()?, scale);
    image::save_buffer(path, &canvas.rgb8(), canvas.w, canvas.h, image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("{path}: {e}"))
}

fn draw(l: &Layout, scale: f32) -> Canvas {
    let (w, h) = ((l.size.0 * scale) as u32, (l.size.1 * scale) as u32);
    let pal = &palette::PALETTES[palette::index_of("buttercandy")];
    let mut canvas = Canvas {
        w,
        h,
        scale,
        px: Vec::with_capacity((w * h) as usize),
    };
    // The floor is reached by the top of the names' line.
    let ((_, name_y), (_, name_h)) = l.name(l.app);
    for py in 0..h {
        let y = (py as f32 + 0.5) / scale;
        let row = mix(
            mix(
                palette::rgb(GROUND_TOP),
                palette::rgb(GROUND),
                smoothstep(0.0, l.app.1, y),
            ),
            palette::rgb(FLOOR),
            smoothstep(l.app.1 - l.icon * 0.5, name_y - name_h, y),
        );
        canvas.px.extend(std::iter::repeat_n(row, w as usize));
    }

    // Ink marbled in at the edges, clear of the icons and their names.
    let drops = [
        Drop {
            at: (-58.0, l.app.1 + 34.0),
            radius: 156.0,
            rings: 12.0,
            hue: 0.80,
            step: 0.04,
            comb: 1.4,
            seed: 0.3,
            strength: 0.7,
        },
        Drop {
            at: (l.size.0 + 52.0, l.folder.1 - 66.0),
            radius: 136.0,
            rings: 10.0,
            hue: 0.86,
            step: 0.045,
            comb: -1.2,
            seed: 2.1,
            strength: 0.55,
        },
    ];
    for d in &drops {
        let r = d.radius * 1.3;
        let s = canvas.scale;
        canvas.paint((d.at.0 - r, d.at.1 - r, d.at.0 + r, d.at.1 + r), |x, y| {
            d.ink(pal, x, y, s)
        });
    }
    // And a few pin-point droplets, each a hot ring round a clear eye, as
    // the marbler flicks them on to the bath: (x, y, radius, where on the
    // palette).
    let droplets = [
        (46.0, 66.0, 7.5, 0.17),
        (80.0, 46.0, 5.0, 0.12),
        (112.0, 70.0, 3.5, 0.0),
        (606.0, 352.0, 6.0, 0.9),
        (575.0, 372.0, 3.5, 0.17),
    ];
    for (cx, cy, r, hue) in droplets {
        let color = pal.color(hue);
        let px = 1.0 / canvas.scale;
        let reach = r * 2.4;
        canvas.paint((cx - reach, cy - reach, cx + reach, cy + reach), |x, y| {
            // A touch wider than tall, as a drop lands on a moving bath.
            let d = (((x - cx) / 1.12).powi(2) + (y - cy).powi(2)).sqrt();
            let ring = (d - r * 0.72).abs() - r * 0.28;
            let core = 1.0 - smoothstep(-px, px, ring);
            let glow = 0.25 * (1.0 - smoothstep(0.0, r * 1.4, ring.max(0.0)));
            Some((color, 0.8 * (core + glow).min(1.0)))
        });
    }

    // The label over its glow, as the landing screen has it.
    let logo_h = 84.0;
    let logo_w = logo_h * logo::aspect(Logo::Full);
    let logo_at = ((l.size.0 - logo_w) * 0.5, 40.0);
    let glow_c = (l.size.0 * 0.5, logo_at.1 + logo_h * 0.5);
    let glow = palette::rgb(GLOW);
    canvas.paint(
        (
            glow_c.0 - logo_w,
            glow_c.1 - logo_h * 1.6,
            glow_c.0 + logo_w,
            glow_c.1 + logo_h * 1.6,
        ),
        |x, y| {
            let d = round_box(x, y, glow_c, (logo_w * 0.34, logo_h * 0.2), logo_h);
            Some((glow, 0.26 * (1.0 - smoothstep(-logo_h * 0.2, logo_h * 0.85, d))))
        },
    );
    let (lw, lh) = ((logo_w * scale).round() as u32, (logo_h * scale).round() as u32);
    let label = logo::rasterize(Logo::Full, lw, lh);
    canvas.place(
        &label,
        ((logo_at.0 * scale).round() as u32, (logo_at.1 * scale).round() as u32),
        lw,
        lh,
    );

    // The thread, pulled from the app to the folder in a shallow arc, with
    // its glow, and a head at the folder's end.
    let (a1, a2) = (palette::rgb(pal.accent[0]), palette::rgb(pal.accent[1]));
    let gap = l.icon * 0.5 + 16.0;
    let start = (l.app.0 + gap, l.app.1);
    let end = (l.folder.0 - gap, l.folder.1);
    let bend = (0.5 * (start.0 + end.0), start.1 - 30.0);
    let n = 48;
    let curve: Vec<(f32, f32)> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            (
                u * u * start.0 + 2.0 * u * t * bend.0 + t * t * end.0,
                u * u * start.1 + 2.0 * u * t * bend.1 + t * t * end.1,
            )
        })
        .collect();
    // The head: two strokes back from the end, either side of the way the
    // thread is going there.
    let (tx, ty) = (end.0 - curve[n - 2].0, end.1 - curve[n - 2].1);
    let len = (tx * tx + ty * ty).sqrt();
    let (tx, ty) = (tx / len, ty / len);
    let head = 13.0;
    let barb = |sign: f32| {
        let (s, c) = (sign * 0.68f32).sin_cos();
        (end.0 - head * (tx * c - ty * s), end.1 - head * (tx * s + ty * c))
    };
    let barbs = [barb(1.0), barb(-1.0)];
    let width = 2.4;
    let reach = 22.0;
    let bounds = (start.0 - reach, bend.1 - reach, end.0 + reach, end.1 + reach);
    let thread = |x: f32, y: f32| -> (f32, f32) {
        // Distance to the thread, and how far along it the nearest point is.
        let mut best = (f32::MAX, 0.0);
        for i in 0..n {
            let d = segment(x, y, curve[i], curve[i + 1]);
            if d < best.0 {
                best = (d, i as f32 / n as f32);
            }
        }
        for b in barbs {
            let d = segment(x, y, end, b);
            if d < best.0 {
                best = (d, 1.0);
            }
        }
        best
    };
    let px = 1.0 / canvas.scale;
    canvas.paint(bounds, |x, y| {
        let (d, t) = thread(x, y);
        let color = mix(a1, a2, t);
        let glow = 0.30 * (1.0 - smoothstep(0.0, reach, d)).powi(2);
        let core = 1.0 - smoothstep(width - px, width + px, d);
        Some((color, (glow + core).min(1.0)))
    });

    // What to do, in the dim type of the landing screen's tips.
    let (name, half) = l.name(l.app);
    caption(
        &mut canvas,
        CAPTION,
        (l.size.0 * 0.5, name.1 + half.1 + 34.0),
        13.0,
        400,
        TEXT,
        0.5,
    );

    canvas
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_reads() {
        let l = Layout::read().unwrap();
        assert!(l.app.0 < l.folder.0, "the app is left of the folder");
        assert!(l.icon > 0.0 && l.text > 0.0);
    }

    /// Finder's black names must stay invisible: nothing in the picture may
    /// light the ground under them.
    #[test]
    fn the_ground_under_the_names_is_black() {
        const UNDER_NAMES: u8 = 1;
        let l = Layout::read().unwrap();
        let c = draw(&l, 1.0);
        let rgb = c.rgb8();
        for item in [l.app, l.folder] {
            let ((cx, cy), (hw, hh)) = l.name(item);
            for y in (cy - hh) as u32..(cy + hh) as u32 {
                for x in (cx - hw) as u32..(cx + hw) as u32 {
                    let px = &rgb[((y * c.w + x) * 3) as usize..][..3];
                    assert!(
                        px.iter().all(|&v| v <= UNDER_NAMES),
                        "the ground at {x},{y} under a name is {px:?}"
                    );
                }
            }
        }
    }
}
