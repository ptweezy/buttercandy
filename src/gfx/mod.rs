//! GPU plumbing shared by the visualizer and the interface.

pub mod about;
mod cats_eye;
mod conductor;
pub mod driver;
mod duel;
mod figure;
mod groove;
mod humbug;
mod jawbreaker;
mod kata;
mod lollipop;
mod loom;
mod pearl;
pub mod presets;
mod refrain;
pub mod renderer;
#[cfg(test)]
mod rock_candy;
#[cfg(test)]
mod sugarplum;
mod tonnetz;

use std::sync::Arc;

use winit::window::Window;

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

fn request_device(adapter: &wgpu::Adapter) -> Result<Gpu, String> {
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("buttercandy"),
        required_features: wgpu::Features::empty(),
        // Nothing here needs more than the baseline WebGPU limits.
        required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
        ..Default::default()
    }))
    .map_err(|e| format!("could not open the GPU device: {e}"))?;
    let info = adapter.get_info();
    log::info!("gpu: {} ({:?})", info.name, info.backend);
    Ok(Gpu { device, queue })
}

/// Instance options: the defaults and whatever the environment asks for
/// (`WGPU_BACKEND=gl`, say), minus validation of indirect draws. We make
/// none, and it needs compute shaders, which an older OpenGL does not have.
fn instance(mut options: wgpu::InstanceDescriptor) -> wgpu::Instance {
    options.flags.remove(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL);
    wgpu::Instance::new(options)
}

/// Where wgpu ranks a kind of card when it is asked for the fastest (1 is
/// best): as `request_adapter` in instance.rs of wgpu-core 30.0.2 has it.
fn rank(kind: wgpu::DeviceType) -> u8 {
    match kind {
        wgpu::DeviceType::DiscreteGpu => 1,
        wgpu::DeviceType::IntegratedGpu => 2,
        wgpu::DeviceType::Other => 3,
        wgpu::DeviceType::VirtualGpu => 4,
        wgpu::DeviceType::Cpu => 5,
    }
}

/// The best card there is, as `ask` finds it (with whatever else it makes on
/// the way) and `kind` knows it. It is the one wgpu picks from all the
/// backends at once: the best, and of equals the one of the earlier backend,
/// in this order. But a backend is only started if it may yet know of a
/// better card than those before it, since that takes time and memory.
fn best_card<T>(
    options: impl Fn() -> wgpu::InstanceDescriptor,
    ask: impl Fn(wgpu::InstanceDescriptor) -> Result<T, String>,
    kind: impl Fn(&T) -> wgpu::DeviceType,
) -> Result<T, String> {
    let mut found = Vec::new();
    // (The best it can know of comes with each. OpenGL calls no card discrete.)
    for (backends, best) in [
        (wgpu::Backends::VULKAN | wgpu::Backends::METAL, 1),
        (wgpu::Backends::DX12, 1),
        (wgpu::Backends::GL, 2),
    ] {
        if found.iter().any(|card| rank(kind(card)) <= best) {
            continue;
        }
        let mut options = options();
        options.backends &= backends;
        if !options.backends.is_empty() {
            found.extend(ask(options));
        }
    }
    match found.into_iter().min_by_key(|card| rank(kind(card))) {
        Some(best) => Ok(best),
        // (Asked all at once, they say best what is wrong.)
        None => ask(options()),
    }
}

impl Gpu {
    /// A device plus a surface for `window`. The OpenGL backend needs the
    /// `display` the window lives on (on Wayland, at least); the others
    /// ignore it.
    pub fn for_window(
        window: Arc<Window>,
        display: winit::event_loop::OwnedDisplayHandle,
    ) -> Result<(Gpu, wgpu::Surface<'static>, wgpu::Adapter), String> {
        let (surface, adapter) = best_card(
            || wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(display.clone())),
            |options| {
                let instance = instance(options);
                let surface = instance
                    .create_surface(window.clone())
                    .map_err(|e| format!("could not create a surface: {e}"))?;
                let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: Some(&surface),
                    ..Default::default()
                }))
                .map_err(|e| format!("no compatible GPU found: {e}"))?;
                Ok((surface, adapter))
            },
            |(_, adapter)| adapter.get_info().device_type,
        )?;
        Ok((request_device(&adapter)?, surface, adapter))
    }

    /// A device with no window, for offscreen rendering.
    pub fn headless() -> Result<Gpu, String> {
        let adapter = best_card(
            wgpu::InstanceDescriptor::new_without_display_handle_from_env,
            |options| {
                pollster::block_on(instance(options).request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    ..Default::default()
                }))
                .map_err(|e| format!("no GPU found: {e}"))
            },
            |adapter| adapter.get_info().device_type,
        )?;
        request_device(&adapter)
    }

    /// Read an RGBA8/BGRA8 texture back as tightly packed RGBA bytes.
    pub fn read_texture(&self, texture: &wgpu::Texture) -> Result<Vec<u8>, String> {
        let (w, h) = (texture.width(), texture.height());
        let bgra = matches!(
            texture.format(),
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        // Rows in a copy must be padded to a multiple of 256 bytes.
        let stride = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (stride * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);

        let (tx, rx) = std::sync::mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |r| {
            let _ = tx.send(r);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;

        let data = buffer.get_mapped_range(..).map_err(|e| e.to_string())?;
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for row in data.chunks_exact(stride as usize) {
            for px in row[..(w * 4) as usize].as_chunks::<4>().0 {
                if bgra {
                    out.extend_from_slice(&[px[2], px[1], px[0], 255]);
                } else {
                    out.extend_from_slice(&[px[0], px[1], px[2], 255]);
                }
            }
        }
        Ok(out)
    }
}

/// Pick a surface format. We do our own gamma encoding, so prefer a format
/// that stores what we write verbatim.
pub fn pick_surface_format(caps: &wgpu::SurfaceCapabilities) -> wgpu::TextureFormat {
    use wgpu::TextureFormat::*;
    for want in [Bgra8Unorm, Rgba8Unorm] {
        if caps.formats.contains(&want) {
            return want;
        }
    }
    caps.formats
        .iter()
        .copied()
        .find(|f| !f.is_srgb())
        .unwrap_or(caps.formats[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::{Backends, DeviceType, InstanceDescriptor};

    /// Whatever cards Vulkan, DirectX and OpenGL know of, it is the best of
    /// them all that is found, and none is asked that can't know of a better
    /// one than was found.
    #[test]
    fn the_best_card_is_found_without_asking_in_vain() {
        use DeviceType::{Cpu, DiscreteGpu as Discrete, IntegratedGpu as Integrated, Other};
        const VULKAN: Backends = Backends::VULKAN.union(Backends::METAL);
        const DIRECTX: Backends = Backends::DX12;
        const OPENGL: Backends = Backends::GL;
        for (known, best, asked) in [
            ([Some(Discrete), Some(Discrete), Some(Other)], VULKAN, 1),
            ([Some(Integrated), Some(Discrete), Some(Other)], DIRECTX, 2),
            ([Some(Integrated), Some(Integrated), Some(Integrated)], VULKAN, 2),
            ([None, Some(Integrated), Some(Integrated)], DIRECTX, 2),
            ([Some(Cpu), None, Some(Integrated)], OPENGL, 3),
            ([Some(Cpu), Some(Cpu), Some(Other)], OPENGL, 3),
            ([Some(Cpu), None, Some(Cpu)], VULKAN, 3),
            ([None, None, Some(Other)], OPENGL, 3),
        ] {
            let calls = std::cell::Cell::new(0);
            let ask = |options: InstanceDescriptor| -> Result<(Backends, DeviceType), String> {
                calls.set(calls.get() + 1);
                let backend = [VULKAN, DIRECTX, OPENGL].iter().position(|&b| b == options.backends);
                let kind = known[backend.expect("asked one by one")];
                Ok((options.backends, kind.ok_or("no such card")?))
            };
            let found = best_card(InstanceDescriptor::new_without_display_handle, ask, |card| card.1);
            assert_eq!((found.unwrap().0, calls.get()), (best, asked), "{known:?}");
        }
    }

    /// Where there is no card, what is said is what all the backends say
    /// together; and only those the environment asks for are asked at all.
    #[test]
    fn no_card_is_told_by_all_and_only_what_is_wanted_is_asked() {
        let asked = std::cell::RefCell::new(Vec::new());
        let ask = |options: InstanceDescriptor| -> Result<DeviceType, String> {
            asked.borrow_mut().push(options.backends);
            Err(format!("none in {:?}", options.backends))
        };
        let wanted = || {
            let mut options = InstanceDescriptor::new_without_display_handle();
            options.backends = Backends::VULKAN | Backends::GL;
            options
        };
        assert_eq!(
            best_card(wanted, ask, |&kind| kind).err(),
            Some(format!("none in {:?}", wanted().backends))
        );
        assert_eq!(asked.take(), [Backends::VULKAN, Backends::GL, wanted().backends]);
    }
}
