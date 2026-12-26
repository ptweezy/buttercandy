//! Everything that turns sound into pixels, independent of where the sound
//! comes from or where the pixels go: analysis, the visualizer, and the UI.
//! Shared by the windowed app and the headless screenshot mode.

use std::thread::JoinHandle;

use crate::audio::analysis::Analysis;
use crate::family;
use crate::gfx::Gpu;
use crate::gfx::renderer::{self, Renderer};
use crate::palette::PALETTES;
use crate::ui::render::{Scene, UiRenderer};
use crate::ui::text::Fonts;
use crate::ui::view::View;
use crate::ui::{Quad, Ui};

pub struct Stage {
    pub analysis: Analysis,
    pub renderer: Renderer,
    pub ui: Ui,
    pub ui_renderer: UiRenderer,
    pub view: View,
    /// Seconds of animation time elapsed. (An `f32` would not count on a
    /// frame at a time for long: at 240 frames a second it goes at twice its
    /// speed after a day, and after a day and a half it stands still.)
    pub time: f64,
}

/// What a stage needs that has nothing to do with the GPU.
pub struct Kit {
    analysis: Analysis,
    fonts: Fonts,
}

impl Kit {
    /// Make one on a thread of its own, if there is one to be had, while a GPU
    /// is opened and the presets are compiled.
    pub fn begin() -> Option<JoinHandle<Self>> {
        std::thread::Builder::new().name("kit".into()).spawn(Self::make).ok()
    }

    fn make() -> Self {
        family::prepare();
        Self {
            analysis: Analysis::new().mindful(),
            fonts: Fonts::find(),
        }
    }
}

impl Stage {
    pub fn new(
        gpu: &Gpu,
        kit: Option<JoinHandle<Kit>>,
        format: wgpu::TextureFormat,
        size: (u32, u32),
        preset: usize,
        palette: usize,
    ) -> Self {
        let renderer = Renderer::new(gpu, format, size.0, size.1, preset, &PALETTES[palette]);
        let Kit { analysis, fonts } = kit.map_or_else(Kit::make, |kit| {
            kit.join().unwrap_or_else(|e| std::panic::resume_unwind(e))
        });
        Self {
            analysis,
            renderer,
            ui: Ui::new(&gpu.device, &gpu.queue, fonts),
            ui_renderer: UiRenderer::new(gpu, format),
            view: View::new(),
            time: 0.0,
        }
    }

    /// Draw the visualizer, then the interface built this frame, into `target`.
    pub fn render(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: (u32, u32), dt: f32, with_ui: bool) {
        self.time += dt as f64;
        let time = self.time as f32;
        self.ui.finish();
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let quads = if with_ui { self.ui.quads.as_slice() } else { &[] };
        let glass = quads.iter().any(Quad::is_glass);
        self.renderer
            .render(gpu, &mut encoder, &mut self.analysis, time, dt, glass);
        let (input, scale) = (&self.ui.input, self.ui.scale);
        let scene = Scene {
            time,
            pointer: input.inside.then_some((input.mouse.0 * scale, input.mouse.1 * scale)),
            beat: self.analysis.beat.pulse,
            atlas: &self.ui.atlas.view,
            frame: self.renderer.frame_view(),
            soft: self.renderer.backdrop_soft_view(),
            blurred: self.renderer.backdrop_view(),
        };
        self.ui_renderer.prepare(gpu, quads, size, &scene);
        {
            let mut pass = renderer::begin(&mut encoder, target, true);
            self.renderer.blit(&mut pass);
            self.ui_renderer.draw(&mut pass);
        }
        gpu.queue.submit([encoder.finish()]);
    }
}
