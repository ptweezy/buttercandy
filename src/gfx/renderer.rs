//! The visualizer pipeline:
//!
//! ```text
//! preset (HDR, with feedback) ─┬─> bloom chain ─┐
//!                              └────────────────┴─> composite ─> frame ─> blurred backdrop
//! ```
//!
//! `frame` is the finished picture; the caller blits it to the screen and
//! draws the interface over it, sampling `backdrop` for frosted glass.

use bytemuck::{Pod, Zeroable};

use super::Gpu;
use super::driver::{self, DATA_H, DATA_W, Driver, PARAMS};
use super::presets::{self, MAX_LAYERS, PRESETS, Preset};
use crate::audio::analysis::{Analysis, BINS, HIST_H, HIST_W, ROWS};
use crate::audio::sense::Sense;
use crate::colors::Colors;
use crate::crew;
use crate::family;
use crate::palette::{PALETTE_TEXELS, Palette};

const SCENE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const FRAME_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const BLOOM_LEVELS: usize = 6;
const BACKDROP_LEVELS: usize = 4;
const TRANSITION_SECS: f32 = 1.8;
/// The most times a preset's state is stepped in one frame.
const MAX_STEPS: u32 = 32;

/// What every preset is told each frame. Mirrors `Globals` in
/// `shaders/preset_header.wgsl`, which says what each field holds.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
    d: [f32; 4],
    e: [f32; 4],
    f: [f32; 4],
    beat_ages: [f32; 4],
    kick_ages: [f32; 4],
    snare_ages: [f32; 4],
    hat_ages: [f32; 4],
    g: [f32; 4],
    note_ages: [f32; 4],
    kick_hits: [f32; 4],
    snare_hits: [f32; 4],
    hat_hits: [f32; 4],
    note_hits: [f32; 4],
    note_pitches: [f32; 4],
    h: [f32; 4],
    i: [f32; 4],
    j: [f32; 4],
    k: [f32; 4],
    l: [f32; 4],
    m: [f32; 4],
    n: [f32; 4],
    o: [f32; 4],
    p: [f32; 4],
    hear: [f32; 4],
    grid: [f32; 4],
    arc: [f32; 4],
    ahead: [f32; 4],
    moment: [f32; 4],
    phrase: [f32; 4],
    part: [f32; 4],
    pull: [f32; 4],
    key_change: [f32; 4],
    roles: [f32; 4],
    lead: [f32; 4],
    tune: [f32; 4],
    drive: [[f32; 4]; PARAMS],
}

impl Globals {
    /// What every preset is told of a frame of the picture, `size` pixels
    /// large, at `time` and `dt` seconds after the one before: what was
    /// heard of the music in `analysis`, and what was sensed of it beyond
    /// the beat, the notes and the form (`s`: sense.rs). (The steps of a
    /// preset that keeps state, and a driver's numbers, are each slot's own:
    /// `Renderer::feed_slot`.)
    fn of(analysis: &Analysis, s: &Sense, size: (u32, u32), time: f32, dt: f32) -> Self {
        let [low, mid, high] = &analysis.onsets;
        let (grid, chords) = (&analysis.grid, &analysis.chords);
        // A pulse is as tall as the picture is asked to react.
        let react = analysis.reactivity.clamp(0.0, 1.0);
        let beat = analysis.beat.pulse * react;
        Self {
            a: [size.0 as f32, size.1 as f32, time, dt],
            b: [analysis.bass, analysis.mid, analysis.treb, analysis.level],
            c: [beat, analysis.phase, analysis.beat.count, analysis.hist_head],
            d: [dt * 60.0, analysis.centroid, analysis.idle, analysis.energy],
            e: [
                low.pulse * react,
                mid.pulse * react,
                high.pulse * react,
                analysis.harmony,
            ],
            f: [low.count, mid.count, high.count, analysis.tonal],
            beat_ages: analysis.beat.ages,
            kick_ages: low.ages,
            snare_ages: mid.ages,
            hat_ages: high.ages,
            g: [react, analysis.bassline, analysis.melody, analysis.pitch],
            note_ages: analysis.note.ages,
            kick_hits: low.hits,
            snare_hits: mid.hits,
            hat_hits: high.hits,
            note_hits: analysis.note.hits,
            note_pitches: analysis.note_pitch,
            h: [analysis.note.pulse * react, analysis.note.count, 0.0, 0.0],
            i: [grid.tempo, grid.beat, grid.bar, grid.lock],
            j: [grid.bars, grid.beat_of_bar, grid.meter() as f32, analysis.form.drop_age],
            k: [
                chords.chord.root as f32,
                chords.chord.minor as u8 as f32,
                chords.sure,
                chords.held,
            ],
            l: [
                chords.before.root as f32,
                chords.before.minor as u8 as f32,
                chords.bass.map_or(-1.0, |pc| pc as f32),
                analysis.form.next_in,
            ],
            m: [
                chords.key.root as f32,
                chords.key.minor as u8 as f32,
                chords.key_sure,
                analysis.form.drop_in,
            ],
            n: [analysis.width, analysis.balance, analysis.stereo, analysis.form.drops],
            o: [
                analysis.form.part as f32,
                analysis.form.changes,
                analysis.form.age,
                analysis.form.build,
            ],
            p: [analysis.form.songs, analysis.form.song_age, s.song_zw[0], s.song_zw[1]],
            hear: s.hear,
            grid: s.grid,
            arc: s.arc,
            ahead: s.ahead,
            moment: s.moment,
            phrase: s.phrase,
            part: s.part,
            pull: s.pull,
            key_change: s.key_change,
            roles: s.roles,
            lead: s.lead,
            tune: s.tune,
            drive: [[0.0; 4]; PARAMS],
        }
    }
}

/// Mirrors `Post` in `shaders/post.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Post {
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
    d: [f32; 4],
}

struct Target {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    /// Texture + sampler, for passes that read this target.
    bind: wgpu::BindGroup,
}

/// A preset being drawn, with its feedback ping-pong pair.
struct Slot {
    preset: usize,
    targets: [Target; 2],
    /// For a preset that keeps more than one set of state, the sets after
    /// the first on each side of the pair, and for each side a bind group
    /// that reads all its sets at once.
    extra: [Vec<Target>; 2],
    layer_bind: [Option<wgpu::BindGroup>; 2],
    front: usize,
    needs_clear: bool,
    /// How many times its state is stepped this frame.
    steps: u32,
    /// For a preset that keeps state, `targets` hold the state and this the
    /// picture made from it. Made when such a preset is first drawn here.
    shown: Option<Target>,
}

pub struct Renderer {
    /// Bloom amount, 0..2.
    pub glow: f32,
    /// What the presets read their colors from.
    pub colors: Colors,
    render_scale: f32,
    out_size: (u32, u32),
    scene_size: (u32, u32),

    tex_bgl: wgpu::BindGroupLayout,
    /// Reads every set of a preset's state at once.
    layers_bgl: wgpu::BindGroupLayout,
    post_bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// One of each to a slot: two presets drawn in the same frame (during a
    /// cross-dissolve) each see their own driver's numbers and table.
    /// A copy of the globals for each step of a frame, `globals_stride`
    /// bytes apart, differing only in which step it is.
    globals_buf: [wgpu::Buffer; 2],
    globals_bind: [wgpu::BindGroup; 2],
    globals_stride: u64,
    data_tex: [wgpu::Texture; 2],
    /// Each preset's driver, if it has one.
    drivers: Vec<Option<Box<dyn Driver>>>,
    post_buf: wgpu::Buffer,
    audio_tex: wgpu::Texture,
    hist_tex: wgpu::Texture,
    pal_tex: wgpu::Texture,

    preset_layout: wgpu::PipelineLayout,
    /// For the presets that keep more than one set of state.
    layers_layout: wgpu::PipelineLayout,
    preset_pipelines: Vec<Option<wgpu::RenderPipeline>>,
    /// The second pass of the presets that keep state.
    show_pipelines: Vec<Option<wgpu::RenderPipeline>>,
    prefilter: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    bloom_down: wgpu::RenderPipeline,
    bloom_up: wgpu::RenderPipeline,
    blur_down: wgpu::RenderPipeline,
    blur_up: wgpu::RenderPipeline,
    resample: wgpu::RenderPipeline,
    present: wgpu::RenderPipeline,

    slots: [Slot; 2],
    bloom: Vec<Target>,
    frame: Target,
    backdrop: Vec<Target>,

    current: usize,
    transition: Option<f32>,
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn sampler(device: &wgpu::Device, u: wgpu::AddressMode, v: wgpu::AddressMode) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: u,
        address_mode_v: v,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

fn data_texture(device: &wgpu::Device, label: &str, w: u32, h: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// Upload a whole texture's worth of tightly packed texels.
pub fn write_texture(queue: &wgpu::Queue, texture: &wgpu::Texture, bytes_per_texel: u32, data: &[u8]) {
    let (w, h) = (texture.width(), texture.height());
    queue.write_texture(
        texture.as_image_copy(),
        data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(w * bytes_per_texel),
            rows_per_image: Some(h),
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
}

/// A pipeline that draws one fullscreen triangle with `fs_entry`.
pub fn fullscreen_pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    fs_entry: &str,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    let target = wgpu::ColorTargetState {
        format,
        blend,
        write_mask: wgpu::ColorWrites::ALL,
    };
    fullscreen_pipeline_to(device, label, layout, module, fs_entry, &[Some(target)])
}

/// A pipeline that draws one fullscreen triangle with `fs_entry` into
/// several targets at once.
fn fullscreen_pipeline_to(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    fs_entry: &str,
    targets: &[Option<wgpu::ColorTargetState>],
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs_entry),
            compilation_options: Default::default(),
            targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Begin a single-target render pass.
pub fn begin<'a>(encoder: &'a mut wgpu::CommandEncoder, view: &wgpu::TextureView, clear: bool) -> wgpu::RenderPass<'a> {
    let load = if clear {
        wgpu::LoadOp::Clear(wgpu::Color::BLACK)
    } else {
        wgpu::LoadOp::Load
    };
    begin_with(encoder, view, load)
}

/// Begin a single-target render pass that starts from what `load` says.
fn begin_with<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
    begin_all(encoder, &[view], load)
}

/// Begin a render pass into several targets at once, each starting from what
/// `load` says.
fn begin_all<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    views: &[&wgpu::TextureView],
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
    let attachments: Vec<_> = views
        .iter()
        .map(|view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })
        })
        .collect();
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &attachments,
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// What a preset's feedback pair is cleared to before it draws there: black
/// for a picture, and for kept state nothing at all, so that each of its four
/// numbers starts at 0.
fn blank(preset: &Preset) -> wgpu::LoadOp<wgpu::Color> {
    wgpu::LoadOp::Clear(if preset.stateful {
        wgpu::Color::TRANSPARENT
    } else {
        wgpu::Color::BLACK
    })
}

/// How many sets of four numbers a pixel a preset keeps (1 for a picture).
fn layers(preset: &Preset) -> usize {
    if preset.stateful {
        preset.state_layers.clamp(1, MAX_LAYERS) as usize
    } else {
        1
    }
}

/// Compile a preset body into its pipeline (and, if the preset keeps state,
/// the pipeline of its second pass), or say why it would not compile. A
/// preset that keeps more than one set of state reads them with
/// `layers_layout`, the rest with `layout`.
fn compile_preset(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    layers_layout: &wgpu::PipelineLayout,
    preset: &Preset,
    body: &str,
) -> Result<(wgpu::RenderPipeline, Option<wgpu::RenderPipeline>), String> {
    let id = preset.id;
    let n = layers(preset);
    let layout = if n > 1 { layers_layout } else { layout };
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(id),
        source: wgpu::ShaderSource::Wgsl(presets::assemble(body, preset).into()),
    });
    let target = Some(wgpu::ColorTargetState {
        format: SCENE_FORMAT,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    });
    let pipeline = fullscreen_pipeline_to(device, id, layout, &module, "fs_main", &vec![target; n]);
    let show = preset
        .stateful
        .then(|| fullscreen_pipeline(device, id, layout, &module, "fs_show", SCENE_FORMAT, None));
    match pollster::block_on(scope.pop()) {
        None => Ok((pipeline, show)),
        Some(err) => Err(err.to_string()),
    }
}

/// A preset's pipeline and, if it keeps state, that of its second pass.
type Compiled = (Option<wgpu::RenderPipeline>, Option<wgpu::RenderPipeline>);

/// Compile every preset; a broken one is skipped, not fatal. The driver
/// takes seconds over them the first time it sees them, so a few threads
/// share them: only a few, as each takes a good deal of memory. (Not with
/// OpenGL: wgpu lets one thread at a time at its one context, and panics when
/// another has waited for some seconds. Nor with DirectX, whose compiler is
/// not made to be shared.)
fn compile_presets(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    layers_layout: &wgpu::PipelineLayout,
) -> Vec<Compiled> {
    let threads = match device.adapter_info().backend {
        wgpu::Backend::Metal => 4,
        wgpu::Backend::Vulkan => 3,
        _ => 1,
    };
    crew::share(PRESETS.len(), threads.min(crew::all()), |i| {
        let p = &PRESETS[i];
        compile_preset(device, layout, layers_layout, p, p.source)
            .inspect_err(|err| log::error!("preset '{}' failed to compile:\n{err}", p.id))
            .map_or((None, None), |(main, show)| (Some(main), show))
    })
}

/// The size of a slot's feedback pair: the picture's (`scene`), or for a
/// preset that keeps a fixed number of rows of state, that many rows in the
/// shape of the window (`out`), which the render scale does not change.
fn state_size(preset: &Preset, scene: (u32, u32), out: (u32, u32)) -> (u32, u32) {
    match preset.state_rows {
        0 => scene,
        rows => {
            let w = (rows as f32 * out.0 as f32 / out.1.max(1) as f32).round() as u32;
            (w.max(1), rows)
        }
    }
}

fn smootherstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

impl Renderer {
    pub fn new(
        gpu: &Gpu,
        out_format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        preset: usize,
        palette: &Palette,
    ) -> Self {
        let device = &gpu.device;
        let started = std::time::Instant::now();

        let tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texture + sampler"),
            entries: &[texture_entry(0), sampler_entry(1)],
        });
        let layers_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("state layers"),
            entries: &[
                texture_entry(0),
                sampler_entry(1),
                texture_entry(2),
                texture_entry(3),
                texture_entry(4),
            ],
        });
        let globals_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("preset globals"),
            entries: &[
                // One step's copy of the globals, picked by offset.
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(size_of::<Globals>() as u64),
                    },
                    count: None,
                },
                texture_entry(1),
                texture_entry(2),
                texture_entry(3),
                sampler_entry(4),
                sampler_entry(5),
                sampler_entry(6),
                // A driver's table: 32-bit floats, read texel by texel.
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                uniform_entry(0),
                texture_entry(1),
                texture_entry(2),
                texture_entry(3),
                sampler_entry(4),
            ],
        });

        let clamp = wgpu::AddressMode::ClampToEdge;
        let repeat = wgpu::AddressMode::Repeat;
        let sampler_clamp = sampler(device, clamp, clamp);
        let sampler_hist = sampler(device, clamp, repeat);
        let sampler_pal = sampler(device, repeat, clamp);

        let audio_tex = data_texture(device, "audio", BINS as u32, ROWS as u32, wgpu::TextureFormat::R8Unorm);
        let hist_tex = data_texture(
            device,
            "history",
            HIST_W as u32,
            HIST_H as u32,
            wgpu::TextureFormat::R8Unorm,
        );
        let pal_tex = data_texture(
            device,
            "palette",
            PALETTE_TEXELS as u32,
            family::ROWS as u32,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        );

        let uniform = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let post_buf = uniform("post", size_of::<Post>() as u64);

        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        let globals_stride =
            (size_of::<Globals>() as u64).next_multiple_of(device.limits().min_uniform_buffer_offset_alignment as u64);
        let globals_buf = [0, 1].map(|_| uniform("globals", globals_stride * MAX_STEPS as u64));
        let data_tex =
            [0, 1].map(|_| data_texture(device, "driver table", DATA_W, DATA_H, wgpu::TextureFormat::Rgba32Float));
        let globals_bind = [0, 1].map(|i| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("preset globals"),
                layout: &globals_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &globals_buf[i],
                            offset: 0,
                            size: wgpu::BufferSize::new(size_of::<Globals>() as u64),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view(&audio_tex)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&view(&hist_tex)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&view(&pal_tex)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::Sampler(&sampler_clamp),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::Sampler(&sampler_hist),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: wgpu::BindingResource::Sampler(&sampler_pal),
                    },
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: wgpu::BindingResource::TextureView(&view(&data_tex[i])),
                    },
                ],
            })
        });

        let layout = |label, groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let preset_layout = layout("preset", &[Some(&globals_bgl), Some(&tex_bgl)]);
        let layers_layout = layout("preset layers", &[Some(&globals_bgl), Some(&layers_bgl)]);
        let post_layout = layout("post", &[Some(&post_bgl)]);
        let tex_layout = layout("texture", &[Some(&tex_bgl)]);

        let module = |label, body: &str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(format!("{}\n{body}", presets::FULLSCREEN).into()),
            })
        };
        let post_module = module("post", include_str!("shaders/post.wgsl"));
        let blur_module = module("blur", include_str!("shaders/blur.wgsl"));

        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::REPLACE,
        };
        let prefilter = fullscreen_pipeline(
            device,
            "bloom prefilter",
            &post_layout,
            &post_module,
            "fs_prefilter",
            SCENE_FORMAT,
            None,
        );
        let composite = fullscreen_pipeline(
            device,
            "composite",
            &post_layout,
            &post_module,
            "fs_composite",
            FRAME_FORMAT,
            None,
        );
        let bloom_down = fullscreen_pipeline(
            device,
            "bloom down",
            &tex_layout,
            &blur_module,
            "fs_down",
            SCENE_FORMAT,
            None,
        );
        let bloom_up = fullscreen_pipeline(
            device,
            "bloom up",
            &tex_layout,
            &blur_module,
            "fs_up",
            SCENE_FORMAT,
            Some(additive),
        );
        let blur_down = fullscreen_pipeline(
            device,
            "backdrop down",
            &tex_layout,
            &blur_module,
            "fs_down",
            FRAME_FORMAT,
            None,
        );
        let blur_up = fullscreen_pipeline(
            device,
            "backdrop up",
            &tex_layout,
            &blur_module,
            "fs_up",
            FRAME_FORMAT,
            None,
        );
        let resample = fullscreen_pipeline(
            device,
            "resample",
            &tex_layout,
            &blur_module,
            "fs_copy",
            SCENE_FORMAT,
            None,
        );
        let present_entry = if out_format.is_srgb() {
            "fs_blit_linear"
        } else {
            "fs_blit"
        };
        let present = fullscreen_pipeline(
            device,
            "present",
            &tex_layout,
            &blur_module,
            present_entry,
            out_format,
            None,
        );

        let (preset_pipelines, show_pipelines) = compile_presets(device, &preset_layout, &layers_layout)
            .into_iter()
            .unzip();

        let (slots, bloom, frame, backdrop, scene_size) =
            Self::build_targets(device, &tex_bgl, &sampler_clamp, (width, height), 1.0, preset);

        let r = Self {
            glow: 0.7,
            colors: Colors::new(palette),
            render_scale: 1.0,
            out_size: (width.max(1), height.max(1)),
            scene_size,
            tex_bgl,
            layers_bgl,
            post_bgl,
            sampler: sampler_clamp,
            globals_buf,
            globals_bind,
            globals_stride,
            data_tex,
            drivers: PRESETS.iter().map(|p| driver::for_preset(p.id)).collect(),
            post_buf,
            audio_tex,
            hist_tex,
            pal_tex,
            preset_layout,
            layers_layout,
            preset_pipelines,
            show_pipelines,
            prefilter,
            composite,
            bloom_down,
            bloom_up,
            blur_down,
            blur_up,
            resample,
            present,
            slots,
            bloom,
            frame,
            backdrop,
            current: 0,
            transition: None,
        };
        log::info!(
            "renderer ready in {:.0} ms ({} presets)",
            started.elapsed().as_secs_f32() * 1000.0,
            PRESETS.len()
        );
        r
    }

    fn target(
        device: &wgpu::Device,
        bgl: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        label: &str,
        w: u32,
        h: u32,
        format: wgpu::TextureFormat,
    ) -> Target {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: w.max(1),
                height: h.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        Target { texture, view, bind }
    }

    /// The targets drawn at the render scale: each slot's feedback pair (for
    /// the slot's preset) and the bloom chain, with the size they came out at.
    fn scene_targets(
        device: &wgpu::Device,
        bgl: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        out: (u32, u32),
        scale: f32,
        presets: [usize; 2],
    ) -> ([Slot; 2], Vec<Target>, (u32, u32)) {
        let sw = ((out.0.max(1) as f32 * scale).round() as u32).max(1);
        let sh = ((out.1.max(1) as f32 * scale).round() as u32).max(1);
        let make = |label: &str, w, h, format| Self::target(device, bgl, sampler, label, w, h, format);
        let slot = |preset| Slot {
            preset,
            targets: Self::feedback_pair(device, bgl, sampler, state_size(&PRESETS[preset], (sw, sh), out)),
            extra: [Vec::new(), Vec::new()],
            layer_bind: [None, None],
            front: 0,
            needs_clear: true,
            steps: 1,
            shown: None,
        };
        let mut bloom = Vec::new();
        for i in 0..BLOOM_LEVELS {
            let (w, h) = (sw >> (i + 1), sh >> (i + 1));
            if i > 0 && w.min(h) < 4 {
                break;
            }
            bloom.push(make("bloom", w, h, SCENE_FORMAT));
        }
        ([slot(presets[0]), slot(presets[1])], bloom, (sw, sh))
    }

    /// A slot's feedback pair, `size` big.
    fn feedback_pair(
        device: &wgpu::Device,
        bgl: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        size: (u32, u32),
    ) -> [Target; 2] {
        [0, 1].map(|_| Self::target(device, bgl, sampler, "scene", size.0, size.1, SCENE_FORMAT))
    }

    #[allow(clippy::type_complexity)]
    fn build_targets(
        device: &wgpu::Device,
        bgl: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        out: (u32, u32),
        scale: f32,
        preset: usize,
    ) -> ([Slot; 2], Vec<Target>, Target, Vec<Target>, (u32, u32)) {
        let (ow, oh) = (out.0.max(1), out.1.max(1));
        let (slots, bloom, scene_size) = Self::scene_targets(device, bgl, sampler, out, scale, [preset; 2]);
        let make = |label: &str, w, h, format| Self::target(device, bgl, sampler, label, w, h, format);
        let frame = make("frame", ow, oh, FRAME_FORMAT);
        let backdrop = (0..BACKDROP_LEVELS)
            .map(|i| make("backdrop", ow >> (i + 1), oh >> (i + 1), FRAME_FORMAT))
            .collect();
        (slots, bloom, frame, backdrop, scene_size)
    }

    fn rebuild(&mut self, gpu: &Gpu) {
        let showing = self.preset();
        let (slots, bloom, frame, backdrop, scene_size) = Self::build_targets(
            &gpu.device,
            &self.tex_bgl,
            &self.sampler,
            self.out_size,
            self.render_scale,
            showing,
        );
        self.slots = slots;
        self.bloom = bloom;
        self.frame = frame;
        self.backdrop = backdrop;
        self.scene_size = scene_size;
        self.current = 0;
        self.transition = None;
        self.resend(showing);
    }

    /// The preset is about to be drawn into targets that have not seen it.
    fn resend(&mut self, preset: usize) {
        if let Some(driver) = &mut self.drivers[preset] {
            driver.resend();
        }
    }

    pub fn resize(&mut self, gpu: &Gpu, width: u32, height: u32) {
        let size = (width.max(1), height.max(1));
        if size != self.out_size {
            self.out_size = size;
            self.rebuild(gpu);
        }
    }

    /// Change the internal resolution. The picture is carried over to the
    /// new targets, so a feedback preset keeps its trails and a dissolve
    /// carries on while the quality slider is dragged.
    pub fn set_render_scale(&mut self, gpu: &Gpu, scale: f32) {
        let scale = scale.clamp(0.25, 1.0);
        if scale == self.render_scale {
            return;
        }
        self.render_scale = scale;
        let presets = [self.slots[0].preset, self.slots[1].preset];
        let (mut slots, bloom, scene_size) =
            Self::scene_targets(&gpu.device, &self.tex_bgl, &self.sampler, self.out_size, scale, presets);
        if scene_size == self.scene_size {
            return;
        }
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        for (i, new) in slots.iter_mut().enumerate() {
            let old = &mut self.slots[i];
            new.preset = old.preset;
            // Only a slot on screen has a picture worth keeping.
            let showing = i == self.current || self.transition.is_some();
            if layers(&PRESETS[old.preset]) > 1 {
                // Several sets of state are carried over whole when their
                // size has not changed (as for a fixed number of rows), and
                // otherwise start again.
                let size = |t: &[Target; 2]| (t[0].texture.width(), t[0].texture.height());
                if showing && !old.needs_clear && size(&old.targets) == size(&new.targets) {
                    std::mem::swap(&mut new.targets, &mut old.targets);
                    std::mem::swap(&mut new.extra, &mut old.extra);
                    std::mem::swap(&mut new.layer_bind, &mut old.layer_bind);
                    new.front = old.front;
                    new.needs_clear = false;
                }
                continue;
            }
            if showing && !old.needs_clear {
                // All but the rows the preset keeps as memory, which are
                // left as empty as the clear makes them.
                let (top, bottom) = PRESETS[old.preset].memory;
                let (w, h) = (new.targets[0].texture.width(), new.targets[0].texture.height());
                let rows = h.saturating_sub(top + bottom);
                let mut pass = begin_with(&mut encoder, &new.targets[new.front].view, blank(&PRESETS[old.preset]));
                if rows > 0 {
                    pass.set_scissor_rect(0, top, w, rows);
                    pass.set_pipeline(&self.resample);
                    pass.set_bind_group(0, &old.targets[old.front].bind, &[]);
                    pass.draw(0..3, 0..1);
                }
                new.needs_clear = false;
            }
        }
        gpu.queue.submit([encoder.finish()]);
        for preset in [slots[0].preset, slots[1].preset] {
            self.resend(preset);
        }
        self.slots = slots;
        self.bloom = bloom;
        self.scene_size = scene_size;
    }

    /// The preset on screen, or the one being faded in.
    pub fn preset(&self) -> usize {
        let slot = if self.transition.is_some() {
            1 - self.current
        } else {
            self.current
        };
        self.slots[slot].preset
    }

    /// Replace a preset's shader with `body`, the text of a preset file. On
    /// a compile error the preset is left as it was.
    pub fn load_preset(&mut self, gpu: &Gpu, index: usize, body: &str) -> Result<(), String> {
        let (pipeline, show) = compile_preset(
            &gpu.device,
            &self.preset_layout,
            &self.layers_layout,
            &PRESETS[index],
            body,
        )?;
        self.preset_pipelines[index] = Some(pipeline);
        self.show_pipelines[index] = show;
        Ok(())
    }

    /// Let every driver take its own path from here on (see
    /// `Driver::shuffle`), and the colors theirs.
    pub fn shuffle(&mut self, seed: u64) {
        self.colors.shuffle(seed);
        for (i, driver) in self.drivers.iter_mut().enumerate() {
            if let Some(driver) = driver {
                driver.shuffle(seed.wrapping_add(i as u64));
            }
        }
    }

    /// Let the colors and the drivers hear `dt` seconds of the music in
    /// `analysis` without anything being drawn: the drivers of the presets on
    /// screen, and every driver that listens, as `render` would. For frames
    /// that are not drawn (the headless renderer's `--warm`, before its
    /// capture).
    pub fn hear(&mut self, analysis: &Analysis, dt: f32) {
        let dt = dt.clamp(0.0005, 0.05);
        self.colors.step(&analysis.form, dt);
        let drawn = [self.slots[self.current].preset, self.slots[1 - self.current].preset];
        let both = self.transition.is_some();
        let shown = |preset| preset == drawn[0] || (both && preset == drawn[1]);
        driver::hear_undrawn(&mut self.drivers, shown, analysis, dt);
    }

    /// The numbers the driver of the preset on screen (or being faded in)
    /// gives the headless renderer's `--trace` (see `Driver::trace`).
    pub fn trace(&self) -> Vec<(&'static str, f32)> {
        self.drivers[self.preset()]
            .as_ref()
            .map_or_else(Vec::new, |driver| driver.trace())
    }

    pub fn preset_available(&self, index: usize) -> bool {
        self.preset_pipelines.get(index).is_some_and(|p| p.is_some())
    }

    /// Switch presets, cross-dissolving unless `instant`.
    pub fn set_preset(&mut self, index: usize, instant: bool) {
        if index >= PRESETS.len() || index == self.preset() {
            return;
        }
        // If a transition is already running, land it first.
        if self.transition.take().is_some() {
            self.current = 1 - self.current;
        }
        let incoming = 1 - self.current;
        self.slots[incoming].preset = index;
        self.slots[incoming].needs_clear = true;
        self.resend(index);
        if instant {
            self.current = incoming;
        } else {
            self.transition = Some(0.0);
        }
    }

    /// Give a slot's preset this frame's numbers: the globals, and whatever
    /// its driver has to add.
    fn feed_slot(&mut self, gpu: &Gpu, analysis: &Analysis, dt: f32, globals: &mut Globals, index: usize) {
        globals.drive = [[0.0; 4]; PARAMS];
        if let Some(driver) = &mut self.drivers[self.slots[index].preset] {
            driver.update(analysis, dt);
            globals.drive = driver.params();
            if let Some(table) = driver.take_data() {
                write_texture(&gpu.queue, &self.data_tex[index], 16, bytemuck::cast_slice(table));
            }
        }
        // A copy for each step of the frame, saying which it is. A frame
        // shorter than a sixtieth of a second runs its share of the steps,
        // counted with a little slack so that one of exactly a sixtieth runs
        // them all; a longer frame runs them all and no more.
        let preset = &PRESETS[self.slots[index].preset];
        let steps = if preset.stateful {
            let n = preset.state_steps.clamp(1, MAX_STEPS);
            ((n as f32 * dt * 60.0 - 0.01).ceil() as u32).clamp(1, n)
        } else {
            1
        };
        self.slots[index].steps = steps;
        let stride = self.globals_stride as usize;
        let mut bytes = vec![0u8; stride * steps as usize];
        for step in 0..steps {
            globals.h[2] = steps as f32;
            globals.h[3] = step as f32;
            let at = step as usize * stride;
            bytes[at..at + size_of::<Globals>()].copy_from_slice(bytemuck::bytes_of(globals));
        }
        gpu.queue.write_buffer(&self.globals_buf[index], 0, &bytes);
    }

    /// Give a slot the target its preset's picture goes to, if the preset
    /// keeps state, and take it away if it does not; and a feedback pair of
    /// the size the preset keeps its state at.
    fn fit_slot(&mut self, gpu: &Gpu, index: usize) {
        let preset = &PRESETS[self.slots[index].preset];
        let size = state_size(preset, self.scene_size, self.out_size);
        let n = layers(preset);
        let device = &gpu.device;
        let slot = &mut self.slots[index];
        let pair = &slot.targets[0].texture;
        let resized = (pair.width(), pair.height()) != size;
        if resized {
            slot.targets = Self::feedback_pair(device, &self.tex_bgl, &self.sampler, size);
            slot.needs_clear = true;
        }
        // The sets of state after the first, and what reads them all.
        if resized || slot.extra[0].len() != n - 1 {
            let make = || {
                Self::target(
                    device,
                    &self.tex_bgl,
                    &self.sampler,
                    "state",
                    size.0,
                    size.1,
                    SCENE_FORMAT,
                )
            };
            slot.extra = [0, 1].map(|_| (1..n).map(|_| make()).collect());
            slot.layer_bind = [None, None];
            slot.needs_clear = true;
        }
        if n > 1 && slot.layer_bind[0].is_none() {
            slot.layer_bind = [0, 1].map(|side| {
                Some(Self::layer_bind(
                    device,
                    &self.layers_bgl,
                    &self.sampler,
                    &slot.targets[side],
                    &slot.extra[side],
                ))
            });
        }
        let stateful = preset.stateful;
        if stateful && self.slots[index].shown.is_none() {
            let (w, h) = self.scene_size;
            self.slots[index].shown = Some(Self::target(
                &gpu.device,
                &self.tex_bgl,
                &self.sampler,
                "shown",
                w,
                h,
                SCENE_FORMAT,
            ));
        } else if !stateful {
            self.slots[index].shown = None;
        }
    }

    /// A bind group that reads every set of one side of a slot's state: the
    /// first, the sampler, then the rest, with the first again in the places
    /// of sets the preset does not keep.
    fn layer_bind(
        device: &wgpu::Device,
        bgl: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        first: &Target,
        rest: &[Target],
    ) -> wgpu::BindGroup {
        let view = |i: usize| wgpu::BindingResource::TextureView(rest.get(i).map_or(&first.view, |t| &t.view));
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("state layers"),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&first.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: view(0),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: view(1),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: view(2),
                },
            ],
        })
    }

    fn draw_slot(&mut self, encoder: &mut wgpu::CommandEncoder, index: usize) {
        let stride = self.globals_stride;
        let slot = &mut self.slots[index];
        if slot.needs_clear {
            // Feedback presets must not inherit another preset's last frame.
            let blank = blank(&PRESETS[slot.preset]);
            for t in slot.targets.iter().chain(slot.extra.iter().flatten()) {
                drop(begin_with(encoder, &t.view, blank));
            }
            slot.needs_clear = false;
        }
        // Each step reads one side of the pair, every set of it, and writes
        // the other.
        let steps = slot.steps.max(1);
        for step in 0..steps {
            let back = 1 - slot.front;
            {
                let views: Vec<&wgpu::TextureView> = std::iter::once(&slot.targets[back].view)
                    .chain(slot.extra[back].iter().map(|t| &t.view))
                    .collect();
                let mut pass = begin_all(encoder, &views, wgpu::LoadOp::Clear(wgpu::Color::BLACK));
                if let Some(pipeline) = &self.preset_pipelines[slot.preset] {
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, &self.globals_bind[index], &[(step as u64 * stride) as u32]);
                    let read = slot.layer_bind[slot.front]
                        .as_ref()
                        .unwrap_or(&slot.targets[slot.front].bind);
                    pass.set_bind_group(1, read, &[]);
                    pass.draw(0..3, 0..1);
                }
            }
            slot.front = back;
        }
        // A preset that keeps state: now make the picture from it.
        if let (Some(shown), Some(pipeline)) = (&slot.shown, &self.show_pipelines[slot.preset]) {
            let mut pass = begin(encoder, &shown.view, true);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.globals_bind[index], &[((steps - 1) as u64 * stride) as u32]);
            let read = slot.layer_bind[slot.front]
                .as_ref()
                .unwrap_or(&slot.targets[slot.front].bind);
            pass.set_bind_group(1, read, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn post_bind(
        &self,
        gpu: &Gpu,
        a: &wgpu::TextureView,
        b: &wgpu::TextureView,
        bloom: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("post"),
            layout: &self.post_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.post_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(a),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(b),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(bloom),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }

    /// Render one frame of the visualizer into `frame`, and refresh the
    /// backdrop where there is `glass` to see it through.
    pub fn render(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        analysis: &mut Analysis,
        time: f32,
        dt: f32,
        glass: bool,
    ) {
        let dt = dt.clamp(0.0005, 0.05);
        write_texture(&gpu.queue, &self.audio_tex, 1, &analysis.tex);
        if analysis.hist_dirty {
            write_texture(&gpu.queue, &self.hist_tex, 1, &analysis.hist);
            analysis.hist_dirty = false;
        }
        self.colors.step(&analysis.form, dt);
        if let Some(texels) = self.colors.fresh() {
            write_texture(&gpu.queue, &self.pal_tex, 4, texels);
        }
        let mut globals = Globals::of(analysis, &analysis.sense, self.scene_size, time, dt);

        let mut mix = 0.0;
        if let Some(t) = self.transition {
            let t = t + dt / TRANSITION_SECS;
            if t >= 1.0 {
                self.current = 1 - self.current;
                self.transition = None;
            } else {
                self.transition = Some(t);
                mix = smootherstep(t);
            }
        }
        let post = Post {
            a: [mix, 0.75, 0.5, self.glow],
            // (The beat, as the presets have it.)
            b: [globals.c[0], time, 0.005, 0.028],
            c: [0.55, 0.85, 1.0 / self.bloom.len() as f32, 0.0],
            d: [self.out_size.0 as f32, self.out_size.1 as f32, 0.0, 0.0],
        };
        gpu.queue.write_buffer(&self.post_buf, 0, bytemuck::bytes_of(&post));

        self.fit_slot(gpu, self.current);
        self.feed_slot(gpu, analysis, dt, &mut globals, self.current);
        self.draw_slot(encoder, self.current);
        if self.transition.is_some() {
            self.fit_slot(gpu, 1 - self.current);
            self.feed_slot(gpu, analysis, dt, &mut globals, 1 - self.current);
            self.draw_slot(encoder, 1 - self.current);
        }
        // A driver that keeps the music's history hears it off screen too.
        let drawn = [self.slots[self.current].preset, self.slots[1 - self.current].preset];
        let both = self.transition.is_some();
        for (i, driver) in self.drivers.iter_mut().enumerate() {
            if let Some(driver) = driver
                && driver.listens()
                && i != drawn[0]
                && !(both && i == drawn[1])
            {
                driver.update(analysis, dt);
            }
        }

        fn front(s: &Slot) -> &wgpu::TextureView {
            match &s.shown {
                Some(shown) => &shown.view,
                None => &s.targets[s.front].view,
            }
        }
        let a = front(&self.slots[self.current]);
        let b = if self.transition.is_some() {
            front(&self.slots[1 - self.current])
        } else {
            a
        };

        // Bloom: threshold + downsample, then accumulate back up the chain.
        // (With the glow turned off, the composite adds none of it.)
        if self.glow > 0.0 {
            {
                let bind = self.post_bind(gpu, a, b, a);
                let mut pass = begin(encoder, &self.bloom[0].view, true);
                pass.set_pipeline(&self.prefilter);
                pass.set_bind_group(0, &bind, &[]);
                pass.draw(0..3, 0..1);
            }
            for i in 1..self.bloom.len() {
                let mut pass = begin(encoder, &self.bloom[i].view, true);
                pass.set_pipeline(&self.bloom_down);
                pass.set_bind_group(0, &self.bloom[i - 1].bind, &[]);
                pass.draw(0..3, 0..1);
            }
            for i in (0..self.bloom.len() - 1).rev() {
                let mut pass = begin(encoder, &self.bloom[i].view, false);
                pass.set_pipeline(&self.bloom_up);
                pass.set_bind_group(0, &self.bloom[i + 1].bind, &[]);
                pass.draw(0..3, 0..1);
            }
        }

        {
            let bind = self.post_bind(gpu, a, b, &self.bloom[0].view);
            let mut pass = begin(encoder, &self.frame.view, true);
            pass.set_pipeline(&self.composite);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }

        // Backdrop: blur the finished frame for the glass panels.
        if glass {
            for i in 0..self.backdrop.len() {
                let src = if i == 0 {
                    &self.frame.bind
                } else {
                    &self.backdrop[i - 1].bind
                };
                let mut pass = begin(encoder, &self.backdrop[i].view, true);
                pass.set_pipeline(&self.blur_down);
                pass.set_bind_group(0, src, &[]);
                pass.draw(0..3, 0..1);
            }
            for i in (1..self.backdrop.len() - 1).rev() {
                let mut pass = begin(encoder, &self.backdrop[i].view, true);
                pass.set_pipeline(&self.blur_up);
                pass.set_bind_group(0, &self.backdrop[i + 1].bind, &[]);
                pass.draw(0..3, 0..1);
            }
        }
    }

    /// Draw the finished frame into the caller's (screen) render pass.
    pub fn blit(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.present);
        pass.set_bind_group(0, &self.frame.bind, &[]);
        pass.draw(0..3, 0..1);
    }

    /// The blurred copy of the frame, for frosted-glass panels. (Of the last
    /// frame that was drawn with glass in it.)
    pub fn backdrop_view(&self) -> &wgpu::TextureView {
        &self.backdrop[1].view
    }

    /// The frame at half size, which blurs it only very slightly: what
    /// lightly frosted glass builds its haze from. (Of the last frame that was
    /// drawn with glass in it.)
    pub fn backdrop_soft_view(&self) -> &wgpu::TextureView {
        &self.backdrop[0].view
    }

    /// The finished frame as it is, for clear glass to refract.
    pub fn frame_view(&self) -> &wgpu::TextureView {
        &self.frame.view
    }

    /// The finished frame, without any interface drawn over it.
    pub fn frame_texture(&self) -> &wgpu::Texture {
        &self.frame.texture
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::sense::tests::{NUMBERS, put, values};
    use std::collections::BTreeMap;
    use std::mem::offset_of;

    /// The shaders as naga reads them: a preset's whole module.
    fn shaders() -> naga::Module {
        let preset = &PRESETS[0];
        let source = presets::assemble(preset.source, preset);
        naga::front::wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)))
    }

    /// The members of the shaders' `Globals`.
    fn rows(module: &naga::Module) -> (&[naga::StructMember], usize) {
        let (_, globals) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("Globals"))
            .expect("the shaders' Globals");
        let naga::TypeInner::Struct { members, span } = &globals.inner else {
            panic!("the shaders' Globals is not a struct");
        };
        (members, *span as usize)
    }

    /// What every preset is told each frame is laid out in Rust as the
    /// shaders read it: the same members in the same order, each at the
    /// same place, and the whole no larger than the uniform buffer holds a
    /// step. (A WGSL struct larger than Rust's fails only on a GPU, and a
    /// smaller one reads its rows from the wrong place without a word.)
    #[test]
    fn the_globals_are_laid_out_as_the_shaders_read_them() {
        const FIELDS: [(&str, usize); 39] = [
            ("a", offset_of!(Globals, a)),
            ("b", offset_of!(Globals, b)),
            ("c", offset_of!(Globals, c)),
            ("d", offset_of!(Globals, d)),
            ("e", offset_of!(Globals, e)),
            ("f", offset_of!(Globals, f)),
            ("beat_ages", offset_of!(Globals, beat_ages)),
            ("kick_ages", offset_of!(Globals, kick_ages)),
            ("snare_ages", offset_of!(Globals, snare_ages)),
            ("hat_ages", offset_of!(Globals, hat_ages)),
            ("g", offset_of!(Globals, g)),
            ("note_ages", offset_of!(Globals, note_ages)),
            ("kick_hits", offset_of!(Globals, kick_hits)),
            ("snare_hits", offset_of!(Globals, snare_hits)),
            ("hat_hits", offset_of!(Globals, hat_hits)),
            ("note_hits", offset_of!(Globals, note_hits)),
            ("note_pitches", offset_of!(Globals, note_pitches)),
            ("h", offset_of!(Globals, h)),
            ("i", offset_of!(Globals, i)),
            ("j", offset_of!(Globals, j)),
            ("k", offset_of!(Globals, k)),
            ("l", offset_of!(Globals, l)),
            ("m", offset_of!(Globals, m)),
            ("n", offset_of!(Globals, n)),
            ("o", offset_of!(Globals, o)),
            ("p", offset_of!(Globals, p)),
            ("hear", offset_of!(Globals, hear)),
            ("grid", offset_of!(Globals, grid)),
            ("arc", offset_of!(Globals, arc)),
            ("ahead", offset_of!(Globals, ahead)),
            ("moment", offset_of!(Globals, moment)),
            ("phrase", offset_of!(Globals, phrase)),
            ("part", offset_of!(Globals, part)),
            ("pull", offset_of!(Globals, pull)),
            ("key_change", offset_of!(Globals, key_change)),
            ("roles", offset_of!(Globals, roles)),
            ("lead", offset_of!(Globals, lead)),
            ("tune", offset_of!(Globals, tune)),
            ("drive", offset_of!(Globals, drive)),
        ];
        // (Every field is listed: the last ends where the struct does.)
        assert_eq!(
            FIELDS[FIELDS.len() - 1].1 + size_of::<[[f32; 4]; PARAMS]>(),
            size_of::<Globals>()
        );
        let module = shaders();
        let (members, span) = rows(&module);
        assert_eq!(
            span,
            size_of::<Globals>(),
            "the shaders' Globals is not the size of Rust's"
        );
        let names: Vec<&str> = members.iter().map(|m| m.name.as_deref().unwrap_or("?")).collect();
        let fields: Vec<&str> = FIELDS.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            names, fields,
            "the shaders' Globals has other members than Rust's, or in another order"
        );
        for (member, (name, offset)) in members.iter().zip(FIELDS) {
            assert_eq!(member.offset as usize, offset, "{name} is not where Rust has it");
        }
        assert_eq!(
            size_of::<Globals>().next_multiple_of(256),
            768,
            "Globals has outgrown the 768 bytes a step of the uniform buffer holds: no 13th row of the song's shape. Anything more goes into Sense (src/audio/sense.rs), for drivers and the readout"
        );
    }

    /// `loadGlobals`, walked through as naga reads it: what each of the
    /// `u*` holds once it has run, given the numbers of `Globals`.
    struct Walk<'a> {
        module: &'a naga::Module,
        function: &'a naga::Function,
        numbers: &'a [f32],
        held: BTreeMap<&'a str, Vec<f32>>,
    }

    impl<'a> Walk<'a> {
        fn through(module: &'a naga::Module, numbers: &'a [f32]) -> BTreeMap<&'a str, Vec<f32>> {
            let (_, function) = module
                .functions
                .iter()
                .find(|(_, f)| f.name.as_deref() == Some("loadGlobals"))
                .expect("loadGlobals");
            let mut walk = Self {
                module,
                function,
                numbers,
                held: BTreeMap::new(),
            };
            for statement in function.body.iter() {
                match statement {
                    naga::Statement::Store { pointer, value } => {
                        let value = walk.value(*value);
                        walk.held.insert(walk.variable(*pointer), value);
                    }
                    naga::Statement::Emit(_) | naga::Statement::Return { .. } => {}
                    other => panic!("loadGlobals does what this walk cannot follow: {other:?}"),
                }
            }
            walk.held
        }

        fn variable(&self, at: naga::Handle<naga::Expression>) -> &'a str {
            let naga::Expression::GlobalVariable(at) = self.function.expressions[at] else {
                panic!("loadGlobals reads or sets what is no variable of its own");
            };
            self.module.global_variables[at].name.as_deref().unwrap_or("?")
        }

        /// What stands where a pointer points: a row of `Globals`, one
        /// number of a row, or a variable set before.
        fn at(&self, pointer: naga::Handle<naga::Expression>) -> Vec<f32> {
            match self.function.expressions[pointer] {
                naga::Expression::AccessIndex { base, index } => {
                    if !matches!(self.function.expressions[base], naga::Expression::GlobalVariable(_)) {
                        return vec![self.at(base)[index as usize]];
                    }
                    assert_eq!(self.variable(base), "G");
                    let (members, span) = rows(self.module);
                    let from = members[index as usize].offset as usize;
                    let to = members.get(index as usize + 1).map_or(span, |m| m.offset as usize);
                    self.numbers[from / 4..to / 4].to_vec()
                }
                _ => self.held[self.variable(pointer)].clone(),
            }
        }

        fn value(&self, of: naga::Handle<naga::Expression>) -> Vec<f32> {
            use naga::{BinaryOperator as Op, Expression as E, MathFunction as Math};
            let both = |a, b, f: fn(f32, f32) -> f32| {
                let (a, b): (Vec<f32>, Vec<f32>) = (self.value(a), self.value(b));
                assert_eq!((a.len(), b.len()), (1, 1));
                vec![f(a[0], b[0])]
            };
            match self.function.expressions[of] {
                E::Load { pointer } => self.at(pointer),
                E::AccessIndex { base, index } => vec![self.value(base)[index as usize]],
                E::Swizzle { size, vector, pattern } => {
                    let vector = self.value(vector);
                    pattern[..size as usize].iter().map(|&c| vector[c as usize]).collect()
                }
                E::Literal(naga::Literal::F32(x)) => vec![x],
                E::Select {
                    condition,
                    accept,
                    reject,
                } => {
                    let yes = self.value(condition)[0] != 0.0;
                    self.value(if yes { accept } else { reject })
                }
                E::Binary { op, left, right } => match op {
                    Op::Divide => both(left, right, |a, b| a / b),
                    Op::Modulo => both(left, right, |a, b| a % b),
                    Op::GreaterEqual => both(left, right, |a, b| (a >= b) as u8 as f32),
                    Op::Greater => both(left, right, |a, b| (a > b) as u8 as f32),
                    op => panic!("loadGlobals does what this walk cannot follow: {op:?}"),
                },
                E::Math {
                    fun: fun @ (Math::Max | Math::Min),
                    arg,
                    arg1: Some(other),
                    ..
                } => both(arg, other, if fun == Math::Max { f32::max } else { f32::min }),
                ref other => panic!("loadGlobals does what this walk cannot follow: {other:?}"),
            }
        }
    }

    /// Where the row and the place in it stand, in numbers from the first
    /// of `Globals`.
    fn place(module: &naga::Module, row: &str, at: usize) -> usize {
        let member = rows(module).0.iter().find(|m| m.name.as_deref() == Some(row));
        member.unwrap_or_else(|| panic!("no row {row}")).offset as usize / 4 + at
    }

    /// The shaders unpack each number sensed of the music from where the one
    /// table has it (`sense::tests::NUMBERS`), and have nothing of the rows
    /// that are sensed that the table does not name.
    #[test]
    fn the_shaders_unpack_what_is_sensed_from_where_it_is_put() {
        let module = shaders();
        // (Each number of `Globals` says which it is.)
        let which: Vec<f32> = (0..size_of::<Globals>() / 4).map(|i| i as f32).collect();
        let held = Walk::through(&module, &which);
        let one = |name: &str| -> f32 {
            let (name, at) = name.split_once('.').unwrap_or((name, "x"));
            let held = held.get(name).unwrap_or_else(|| panic!("loadGlobals sets no {name}"));
            held["xyzw".find(at).expect("one of four")]
        };
        let mut named = Vec::new();
        for n in &NUMBERS {
            let place = place(&module, n.row, n.at);
            named.push(place);
            if n.preset == "uKeyWas" {
                // (The two of it: which tonic, and whether minor.)
                let said = (one("uKeyWasTonic"), one("uKeyWasMinor"));
                assert_eq!(said, ((place % 12) as f32, (place >= 12) as u8 as f32));
            } else {
                assert_eq!(one(n.preset) as usize, place, "{} is unpacked from elsewhere", n.preset);
            }
        }
        // (The two spare places are unpacked with their rows, or not.)
        named.extend([place(&module, "hear", 3), place(&module, "grid", 3)]);
        let sensed = place(&module, "hear", 0)..place(&module, "drive", 0);
        for (name, held) in &held {
            for x in held.iter().map(|&x| x as usize).filter(|x| sensed.contains(x)) {
                assert!(
                    named.contains(&x),
                    "{name} is unpacked from {x}, which the table does not name"
                );
            }
        }
        assert_eq!(
            named.len(),
            2 + sensed.len(),
            "a place of the rows sensed that the table does not name"
        );
    }

    /// And the renderer puts each there, whatever else it says: every one a
    /// value of its own, the one its reader and a trace have.
    #[test]
    fn what_is_sensed_is_put_where_the_shaders_unpack_it() {
        let module = shaders();
        let mut s = Sense::UNKNOWN;
        for (k, n) in NUMBERS.iter().enumerate() {
            // (The key before is packed: C minor.)
            put(&mut s, n, if n.preset == "uKeyWas" { 12.0 } else { 30.0 + k as f32 });
        }
        let globals = Globals::of(&Analysis::new(), &s, (1920, 1080), 1.0, 1.0 / 60.0);
        let numbers: &[f32] = bytemuck::cast_slice(bytemuck::bytes_of(&globals));
        let held = Walk::through(&module, numbers);
        let names = Sense::trace_header();
        for n in &NUMBERS {
            let x = (n.read)(&s);
            assert_eq!(
                numbers[place(&module, n.row, n.at)],
                x,
                "{} is not put where the table has it",
                n.preset
            );
            let at = names.split('\t').position(|name| name == n.trace).expect("a name");
            assert_eq!(values(&s)[at].parse(), Ok(x), "{} is traced by another name", n.trace);
        }
        assert_eq!((&held["uKeyWasTonic"], &held["uKeyWasMinor"]), (&vec![0.0], &vec![1.0]));
        // The key before comes apart in the shaders as it does in Rust.
        for packed in [-1.0, 0.0, 9.0, 11.0, 12.0, 21.0, 23.0] {
            let s = Sense {
                key_change: [10.0, packed, 0.0, 0.0],
                ..Sense::UNKNOWN
            };
            let globals = Globals::of(&Analysis::new(), &s, (1920, 1080), 1.0, 1.0 / 60.0);
            let held = Walk::through(&module, bytemuck::cast_slice(bytemuck::bytes_of(&globals)));
            let (tonic, minor) = s
                .key_before()
                .map_or((-1.0, 0.0), |(tonic, minor)| (tonic as f32, minor as u8 as f32));
            assert_eq!(
                (&held["uKeyWasTonic"], &held["uKeyWasMinor"]),
                (&vec![tonic], &vec![minor]),
                "packed as {packed}"
            );
        }
    }
}
