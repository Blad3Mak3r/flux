//! Draws video frames on an output window through the GPU (wgpu). The picture reaches the window as
//! [`Quad`]s: each takes a rectangle of the picture and stretches it between four corners of the
//! window, with the perspective of a projector seen at an angle (a "corner pin"). With no quads the
//! whole picture is fitted to the window keeping its shape, with black around it; the window is
//! black when there is no picture. Several pictures are drawn one over another, each at its own
//! place and opacity, which is how clips fade and cross-fade, and mixed with what is below by its
//! [`Blend`]. A quad can fade out towards its edges (a soft edge, to blend
//! two projectors where their pictures overlap), and [`Mask`]s black out parts of the window.

mod capture;
mod compose;
mod composite;
pub mod effects;
pub mod mapped;
pub mod palette;
pub mod pattern;
pub mod post;

pub use capture::Captured;
pub use composite::{composite, composite_items, composite_post};
pub use effects::{Effects, Time};
pub use graph::{time_generator, validate_graph, validate_graph_library};
pub use mapped::map_screen;
pub use post::{History, Post};
mod graph;
mod graph_effects;
mod graph_passes;
pub mod isf;
pub use graph_effects::GraphEffects;

mod geometry;
mod pipelines;
mod projection;
mod types;
mod yuv;

pub use geometry::*;
use pipelines::*;
pub use projection::Projection;
pub use types::*;

#[cfg(test)]
mod tests;

use thiserror::Error;
use wgpu::rwh::{HasDisplayHandle, HasWindowHandle};

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("the window cannot be drawn on: {0}")]
    Surface(#[from] wgpu::CreateSurfaceError),
    #[error("no graphics adapter can draw on the window: {0}")]
    Adapter(#[from] wgpu::RequestAdapterError),
    #[error("the graphics device could not start: {0}")]
    Device(#[from] wgpu::RequestDeviceError),
}

/// A rectangle of the picture shown between four points of the window: the slice of a mapping.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    /// `[x, y, width, height]` of the picture, each 0 to 1, from its top left corner.
    pub input: [f32; 4],
    /// Where the rectangle's top left, top right, bottom right and bottom left corners go, as
    /// `[x, y]` from 0 to 1 of the window's width and height, from its top left corner.
    pub corners: [[f32; 2]; 4],
    /// How far in from its left, right, top and bottom edges the quad fades to black, each a
    /// fraction (0 to 1) of its width or height; 0 is a hard edge.
    pub soft: [f32; 4],
    /// The fade's curve: 1 fades the light evenly; more keeps it brighter longer, less darker.
    pub gamma: f32,
}

/// Most quads drawn at once.
pub const MAX_QUADS: usize = 64;
/// Picture slots available on a screen without layer routing.
pub const MAX_LAYERS: usize = 16;
/// Each bank of picture settings fits in a 64 KiB uniform.
const EFFECTS_BANK_LEN: usize = 30;
/// Two banks hold pictures, groups and one shared identity slot for routes.
const MAX_DRAW_SLOTS: usize = 2 * EFFECTS_BANK_LEN;

/// A shape on the window, as `[x, y]` points from 0 to 1 of its width and height, that hides the
/// picture inside it, or outside it when `invert`.
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    pub points: Vec<[f32; 2]>,
    pub invert: bool,
}

/// Most masks drawn at once, and most points of one.
pub const MAX_MASKS: usize = 8;
pub const MAX_MASK_POINTS: usize = 32;
/// The masks' uniform: a header, one line of 4 numbers per mask and two points per line.
const MASKS_SIZE: u64 = 16 + 16 * MAX_MASKS as u64 + 8 * (MAX_MASKS * MAX_MASK_POINTS) as u64;
/// One bank of effects: [`effects::FX_FLOATS`] floats for each picture or group.
const EFFECTS_SIZE: u64 = (effects::FX_FLOATS * EFFECTS_BANK_LEN * 4) as u64;

/// A corner of a quad as the GPU reads it: its place in clip space and its texture coordinate,
/// multiplied by a weight that undoes the perspective (see [`vertices`]).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub pos: [f32; 2],
    pub uvq: [f32; 3],
    /// Where in the quad it is (0 to 1 across, 0 to 1 down), weighted like `uvq`.
    pub local: [f32; 2],
    pub soft: [f32; 4],
    pub gamma: f32,
    /// Where the picture sits in the composition (see [`Picture::place`]).
    pub place: [f32; 4],
    pub opacity: f32,
    /// [`Blend::shading`].
    pub shading: f32,
    /// The picture's place in the layers, which picks its effects.
    pub fx: f32,
    pub crop: [f32; 4],
}

const VERTEX_SIZE: u64 = size_of::<Vertex>() as u64;

struct Uploaded {
    id: u64,
    width: u32,
    height: u32,
    nearest: bool,
    /// Bytes of a block when the texture is BC1 (8, opaque whatever its blocks say, see
    /// `Pixels::Bc1`) or BC3 (16); 0 for RGBA.
    block: u32,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    graph: Option<graph::PictureProgram>,
}

/// What [`Screen::stage`] leaves for the passes: the first pass's steps and the vertices of the
/// program's picture and of the composition on the target.
struct Staged<'a> {
    steps: Vec<compose::Drawn<'a>>,
    program: std::ops::Range<u32>,
    result: std::ops::Range<u32>,
}

/// A window the GPU can draw on.
trait Window: HasWindowHandle + HasDisplayHandle + Send + Sync {}
impl<W: HasWindowHandle + HasDisplayHandle + Send + Sync> Window for W {}

/// A window's GPU surface, made before the device that draws on it.
pub struct Target {
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    window: std::sync::Arc<dyn Window>,
}

/// A new surface for the window of a [`Screen`], to hand to [`Screen::replace_surface`].
pub struct Fresh(wgpu::Surface<'static>);

/// Makes a new surface of a screen's window. It can be sent to the thread the platform wants
/// windows touched from (the main thread on macOS).
pub struct SurfaceMaker {
    instance: wgpu::Instance,
    window: std::sync::Arc<dyn Window>,
}

impl SurfaceMaker {
    pub fn make(&self) -> Result<Fresh, RenderError> {
        let window = std::sync::Arc::clone(&self.window);
        Ok(Fresh(self.instance.create_surface(window)?))
    }
}

/// How many refreshes in a row may find the surface lost and be answered by configuring it again
/// before it is made anew from the window.
const LOST_BEFORE_NEW: u32 = 3;

/// Counts the refreshes in a row that found the surface lost.
#[derive(Default)]
struct LostRun(u32);

impl LostRun {
    /// A refresh found the surface lost; `true` once configuring it again has failed
    /// [`LOST_BEFORE_NEW`] times in a row.
    fn lost(&mut self) -> bool {
        self.0 = self.0.saturating_add(1);
        self.0 >= LOST_BEFORE_NEW
    }

    fn drawn(&mut self) {
        self.0 = 0;
    }
}

/// A window the pictures are drawn on.
pub struct Screen {
    /// `None` for a screen that draws offscreen (see [`Screen::offscreen`]).
    surface: Option<wgpu::Surface<'static>>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// Draws the composition onto the window.
    present: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    masks: wgpu::Buffer,
    effects: [wgpu::Buffer; 2],
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// The same without smoothing, for the pictures that ask for it.
    nearest: wgpu::Sampler,
    /// The GPU takes BC (DXT) textures, so a BC1 or BC3 picture is uploaded as it is.
    bc_textures: bool,
    /// The GPU takes 16-bit textures, so it converts P010 pictures (NV12 it always does).
    wide_textures: bool,
    /// Turns YUV pictures into RGBA, made by the first.
    yuv: Option<yuv::Converter>,
    /// The texture of each layer, from the bottom.
    pictures: Vec<Option<Uploaded>>,
    route_size: (u32, u32),
    routes: Vec<Option<std::sync::Arc<compose::RouteTexture>>>,
    ordered_effects: Option<graph_effects::Renderer>,
    errors: Errors,
    shader: wgpu::ShaderModule,
    pipeline_layouts: [wgpu::PipelineLayout; 2],
    masks_layout: wgpu::BindGroupLayout,
    /// The format the composition is drawn in when it has effects (see [`compose`]).
    composition_format: wgpu::TextureFormat,
    /// What draws a composition with effects, made when the first one is drawn.
    compose: Option<compose::Compose>,
    /// What reads the composition back, made by the first [`Screen::capture`].
    capture: Option<capture::Capture>,
    adapter: Adapter,
    instance: wgpu::Instance,
    /// Set when the device is lost (the driver reset or the GPU went away); see [`Screen::recover`].
    lost: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// The window of `surface`, to make the surface again when it stays lost; `None` offscreen.
    window: Option<std::sync::Arc<dyn Window>>,
    lost_run: LostRun,
}

/// How many times the window's surface was found lost and configured again, for the app to log.
static SURFACE_LOSSES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many times a lost window surface was found since the app started.
pub fn surface_losses() -> u64 {
    SURFACE_LOSSES.load(std::sync::atomic::Ordering::Relaxed)
}

/// How many times a lost graphics device was replaced, for the app to log: the render crate never
/// logs.
static DEVICE_RESETS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many lost graphics devices [`Screen::recover`] has replaced since the app started.
pub fn device_resets() -> u64 {
    DEVICE_RESETS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The graphics adapter a screen draws through, without exposing wgpu to the app crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adapter {
    pub name: String,
    pub vendor: u32,
    pub device: u32,
}

/// The last error the GPU reported while drawing, shared with whoever reports it. A GPU error never
/// panics: the picture it hit is lost and drawing goes on.
pub type Errors = std::sync::Arc<std::sync::Mutex<Option<String>>>;

/// Whether Mesa's Vulkan driver for this Intel GPU (PCI ids) is known to be incomplete: Ivy Bridge,
/// Bay Trail and Haswell (Gen7), which Mesa serves with `hasvk`. Its OpenGL driver is mature.
fn incomplete_vulkan(vendor: u32, device: u32) -> bool {
    const INTEL: u32 = 0x8086;
    const IVY_BRIDGE_BAY_TRAIL: [u32; 11] = [
        0x0152, 0x0155, 0x0156, 0x0157, 0x015A, 0x0162, 0x0166, 0x016A, 0x0F31, 0x0F32, 0x0F33,
    ];
    vendor == INTEL
        && (IVY_BRIDGE_BAY_TRAIL.contains(&device)
            || (matches!(device >> 8, 0x04 | 0x0A | 0x0C | 0x0D) && device & 0xFF < 0x30))
}

/// The backends to use when `WGPU_BACKEND` does not say: OpenGL when every Vulkan adapter is an
/// Intel Gen7 GPU, else `None` for wgpu's defaults. Decided once, on Linux only.
fn gl_fallback() -> Option<wgpu::Backends> {
    static CHOICE: std::sync::OnceLock<Option<wgpu::Backends>> = std::sync::OnceLock::new();
    *CHOICE.get_or_init(|| {
        if !cfg!(target_os = "linux") || wgpu::Backends::from_env().is_some() {
            return None;
        }
        let probe = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapters = pollster::block_on(probe.enumerate_adapters(wgpu::Backends::VULKAN));
        let all_gen7 = !adapters.is_empty()
            && adapters.iter().all(|adapter| {
                let info = adapter.get_info();
                incomplete_vulkan(info.vendor, info.device)
            });
        all_gen7.then_some(wgpu::Backends::GL)
    })
}

/// What to log once, if the screens draw through OpenGL because Vulkan is incomplete on this GPU.
/// The crate never logs itself: the app does, after the first screen started.
pub fn backend_note() -> Option<&'static str> {
    gl_fallback().map(
        |_| "video output: Vulkan is incomplete on this Intel GPU (Gen7), drawing through OpenGL",
    )
}

/// The wgpu instance of a screen. `WGPU_BACKEND` wins over everything else.
fn new_instance() -> wgpu::Instance {
    // Without a display handle: Vulkan, DX12 and Metal take what they need from the window,
    // and the GL backend's handle check refuses some window systems' handles.
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    if let Some(backends) = wgpu::Backends::from_env().or_else(gl_fallback) {
        descriptor.backends = backends;
    }
    wgpu::Instance::new(descriptor)
}

impl Screen {
    /// Makes the GPU surface of `window`. Call it on the thread the platform wants windows touched
    /// from (the main thread on macOS); [`Screen::new`] can then run on any thread.
    pub fn target<W>(window: W) -> Result<Target, RenderError>
    where
        W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
    {
        let instance = new_instance();
        let window: std::sync::Arc<dyn Window> = std::sync::Arc::new(window);
        let surface = instance.create_surface(std::sync::Arc::clone(&window))?;
        Ok(Target {
            instance,
            surface,
            window,
        })
    }

    /// Starts the GPU on `target`, whose drawable area is `width` x `height` pixels. Blocks until
    /// the device is ready, which can take a moment.
    pub fn new(target: Target, width: u32, height: u32) -> Result<Self, RenderError> {
        let Target {
            instance,
            surface,
            window,
        } = target;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))?;
        let mut screen = Self::start(
            &instance,
            &adapter,
            Some(surface),
            (width, height),
            Errors::default(),
        )?;
        screen.window = Some(window);
        Ok(screen)
    }

    /// Whether the surface stayed lost after being configured again, so that it must be made
    /// anew: see [`Screen::surface_maker`].
    pub fn surface_stale(&self) -> bool {
        self.lost_run.0 >= LOST_BEFORE_NEW
    }

    /// What makes a new surface of this screen's window, if it has one.
    pub fn surface_maker(&self) -> Option<SurfaceMaker> {
        Some(SurfaceMaker {
            instance: self.instance.clone(),
            window: self.window.clone()?,
        })
    }

    /// Draws on `fresh` from now on, in place of the lost surface.
    pub fn replace_surface(&mut self, fresh: Fresh) {
        fresh.0.configure(&self.device, &self.config);
        self.surface = Some(fresh.0);
        self.lost_run = LostRun::default();
    }

    /// Starts the GPU with no window, to draw the composition with [`Screen::capture`].
    pub fn offscreen() -> Result<Self, RenderError> {
        let instance = new_instance();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))?;
        Self::start(&instance, &adapter, None, (1, 1), Errors::default())
    }

    /// Whether the graphics device was lost, which leaves the screen drawing nothing until
    /// [`Screen::recover`] makes a new one.
    pub fn device_lost(&self) -> bool {
        self.lost.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Replaces a lost device by a new one on the same window, keeping the surface and the place
    /// the errors are reported to. Everything drawn so far (textures, programs, histories) starts
    /// again with the next frame. On failure the screen stays as it was, lost, to try again later.
    pub fn recover(&mut self) -> Result<(), RenderError> {
        let instance = self.instance.clone();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: self.surface.as_ref(),
            ..Default::default()
        }))?;
        let size = (self.config.width, self.config.height);
        let mut fresh = Self::start(
            &instance,
            &adapter,
            self.surface.take(),
            size,
            self.errors(),
        )?;
        fresh.window = self.window.take();
        std::mem::swap(self, &mut fresh);
        DEVICE_RESETS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    }

    fn start(
        instance: &wgpu::Instance,
        adapter: &wgpu::Adapter,
        surface: Option<wgpu::Surface<'static>>,
        (width, height): (u32, u32),
        errors: Errors,
    ) -> Result<Self, RenderError> {
        let info = adapter.get_info();
        let bc_textures = adapter
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
        let wide_textures = adapter
            .features()
            .contains(wgpu::Features::TEXTURE_FORMAT_16BIT_NORM);
        let mut required_features = wgpu::Features::empty();
        if bc_textures {
            required_features |= wgpu::Features::TEXTURE_COMPRESSION_BC;
        }
        if wide_textures {
            required_features |= wgpu::Features::TEXTURE_FORMAT_16BIT_NORM;
        }
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("xhape-render"),
                required_features,
                ..Default::default()
            }))?;
        let features = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
        let composition_format =
            compose::composition_format(features.allowed_usages, features.flags);
        let lost = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = std::sync::Arc::clone(&lost);
        // Dropping a device reports it as destroyed, which is not a loss.
        device.set_device_lost_callback(move |reason, _| {
            if reason == wgpu::DeviceLostReason::Unknown {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        });
        let flag = std::sync::Arc::clone(&lost);
        let sink = std::sync::Arc::clone(&errors);
        device.on_uncaptured_error(std::sync::Arc::new(move |error: wgpu::Error| {
            if matches!(error, wgpu::Error::OutOfMemory { .. }) {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            *sink
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(error.to_string());
        }));

        let config = match &surface {
            Some(surface) => {
                let caps = surface.get_capabilities(adapter);
                // The pictures are sRGB, so an sRGB surface keeps their colours as they are.
                let format = caps
                    .formats
                    .iter()
                    .copied()
                    .find(wgpu::TextureFormat::is_srgb)
                    .unwrap_or(caps.formats[0]);
                let config = wgpu::SurfaceConfiguration {
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    format,
                    width: width.max(1),
                    height: height.max(1),
                    // Waits for the display: one picture per refresh, never torn.
                    present_mode: wgpu::PresentMode::Fifo,
                    desired_maximum_frame_latency: 1,
                    alpha_mode: caps.alpha_modes[0],
                    view_formats: vec![],
                    color_space: wgpu::SurfaceColorSpace::Auto,
                };
                surface.configure(&device, &config);
                config
            }
            None => wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: capture::FORMAT,
                width: 1,
                height: 1,
                present_mode: wgpu::PresentMode::Fifo,
                desired_maximum_frame_latency: 1,
                alpha_mode: wgpu::CompositeAlphaMode::Auto,
                view_formats: vec![],
                color_space: wgpu::SurfaceColorSpace::Auto,
            },
        };
        let format = config.format;

        let layout = picture_group_layout(&device);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("picture"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let masks_layout = masks_group_layout(&device);
        let masks = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("masks"),
            size: MASKS_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let effects = std::array::from_fn(|_| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("effects"),
                size: EFFECTS_SIZE,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let pipeline_layouts = pipeline_layouts(&device, &layout, &masks_layout);
        let present = picture_pipeline(&device, &shader, &pipeline_layouts, format, false);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("picture"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let nearest = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("picture crisp"),
            ..Default::default()
        });
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("quads"),
            size: VERTEX_SIZE * 6 * (MAX_QUADS * MAX_DRAW_SLOTS) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            surface,
            device,
            queue,
            config,
            present,
            vertices,
            masks,
            effects,
            layout,
            sampler,
            nearest,
            bc_textures,
            wide_textures,
            yuv: None,
            pictures: (0..MAX_DRAW_SLOTS).map(|_| None).collect(),
            route_size: (0, 0),
            routes: Vec::new(),
            ordered_effects: None,
            errors,
            shader,
            pipeline_layouts,
            masks_layout,
            composition_format,
            compose: None,
            capture: None,
            adapter: Adapter {
                name: info.name,
                vendor: info.vendor,
                device: info.device,
            },
            instance: instance.clone(),
            lost,
            window: None,
            lost_run: LostRun::default(),
        })
    }

    /// The graphics adapter this screen draws through.
    pub fn adapter(&self) -> &Adapter {
        &self.adapter
    }

    /// Where the last GPU error is kept.
    pub fn errors(&self) -> Errors {
        std::sync::Arc::clone(&self.errors)
    }

    /// The window's drawable area changed size.
    pub fn resize(&mut self, width: u32, height: u32) {
        if (width, height) != (self.config.width, self.config.height) && width > 0 && height > 0 {
            self.config.width = width;
            self.config.height = height;
            if let Some(surface) = &self.surface {
                surface.configure(&self.device, &self.config);
            }
        }
    }

    /// Draws `items` one over another from the first (at most [`MAX_DRAW_SLOTS`] pictures and groups
    /// together, the top ones kept), each placed in a composition of `composition` pixels,
    /// through `quads` (at most [`MAX_QUADS`]) or with the composition fitted to the window when
    /// there are none, with `masks` hiding parts of it; black for no picture. Waits for the
    /// display's next refresh, so a loop calling it runs at the display's rate.
    ///
    /// The pictures are drawn into a texture of the composition's size first, which the effects
    /// change (and remember, for the next frame) and which is then drawn onto the window through
    /// the quads and masks as if it were a picture.
    pub fn draw(
        &mut self,
        items: &[Item<'_>],
        composition: (u32, u32),
        quads: &[Quad],
        masks: &[Mask],
        post: &Post,
    ) -> Result<bool, RenderError> {
        if self.surface.is_none() {
            return Ok(false);
        }
        let Some(surface) = &self.surface else {
            return Ok(false);
        };
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                self.lost_run.drawn();
                frame
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Validation => {
                surface.configure(&self.device, &self.config);
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                // Configuring again often brings it back; if not, the app makes it anew.
                surface.configure(&self.device, &self.config);
                SURFACE_LOSSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                self.lost_run.lost();
                return Ok(false);
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let staged = self.stage(items, composition, quads, masks, post, &mut encoder);
        self.draw_composition(
            &mut encoder,
            &staged.steps,
            staged.program.clone(),
            post,
            composition,
        );
        self.present_pass(&mut encoder, &view, items, staged.result);
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        Ok(true)
    }

    /// Uploads the pictures and writes the vertices, masks and effects of a frame: what the
    /// passes of [`Self::draw_composition`] and [`Self::present_pass`] read.
    fn stage<'a>(
        &mut self,
        items: &[Item<'a>],
        composition: (u32, u32),
        quads: &[Quad],
        masks: &[Mask],
        post: &Post,
        encoder: &mut wgpu::CommandEncoder,
    ) -> Staged<'a> {
        self.queue.write_buffer(
            &self.masks,
            0,
            &mask_bytes(masks, (self.config.width, self.config.height)),
        );
        let fitted;
        let quads = if quads.is_empty() {
            fitted = [fitted_quad(
                composition,
                (self.config.width, self.config.height),
            )];
            &fitted[..]
        } else {
            &quads[..quads.len().min(MAX_QUADS)]
        };
        // The pictures always go into the composition's textures, each over the whole of it: every
        // blend reads the light below, and the quads and masks cut the result afterwards.
        if post.is_empty()
            && let Some(compose) = &mut self.compose
        {
            compose.forget();
        }
        let whole = [whole_quad()];
        let into = &whole[..];
        // Each picture's vertices, and the range of them it draws.
        let mut data: Vec<Vertex> = Vec::new();
        let mut steps = Vec::new();
        let mut uses_scratch = [false; MAX_DRAW_SLOTS + 2];
        uses_scratch[MAX_DRAW_SLOTS + 1] = post.graph_effects.is_some();
        let mut active_routes = [false; xhape_project::vj::MAX_LAYERS];
        for item in items {
            if let Item::Route { index, .. } = item
                && let Some(active) = active_routes.get_mut(*index)
            {
                *active = true;
            }
        }
        let route_size =
            compose::work_size(composition, self.device.limits().max_texture_dimension_2d);
        if route_size != self.route_size {
            self.routes.clear();
            self.route_size = route_size;
        }
        let has_routes = active_routes.contains(&true);
        self.routes.resize_with(active_routes.len(), || None);
        for (route, active) in self.routes.iter_mut().zip(active_routes) {
            if active {
                route.get_or_insert_with(|| {
                    std::sync::Arc::new(compose::RouteTexture::new(
                        &self.device,
                        self.composition_format,
                        route_size,
                        &self.layout,
                        &self.sampler,
                    ))
                });
            } else {
                *route = None;
            }
        }
        let has_ordered_effects = uses_scratch[MAX_DRAW_SLOTS + 1]
            || items.iter().any(|item| match item {
                Item::Picture(picture) => picture.graph_effects.is_some(),
                Item::Group(group) => {
                    group.graph_effects.is_some()
                        || group
                            .pictures
                            .iter()
                            .any(|picture| picture.graph_effects.is_some())
                }
                Item::Route { pictures, .. } => pictures
                    .iter()
                    .any(|picture| picture.graph_effects.is_some()),
            });
        if has_ordered_effects && self.ordered_effects.is_none() {
            self.ordered_effects = Some(graph_effects::Renderer::new(
                (&self.device, &self.queue),
                &self.sampler,
                &self.layout,
                self.composition_format,
            ));
        }
        let mut effects = [Effects::default().pack(); MAX_DRAW_SLOTS];
        let slot_limit = if has_routes {
            MAX_DRAW_SLOTS - 1
        } else {
            self.pictures[MAX_LAYERS..].fill_with(|| None);
            MAX_LAYERS
        };
        // The textures are per picture, from the bottom; the pictures of the bottom are the ones
        // left out when there are too many.
        let mut skip = items
            .iter()
            .map(Item::count)
            .sum::<usize>()
            .saturating_sub(slot_limit);
        let mut slot = 0;
        let mut graph_drawn = [false; MAX_DRAW_SLOTS];
        for item in items {
            let (pictures, group) = match item {
                Item::Picture(picture) => (std::slice::from_ref(picture), None),
                Item::Group(group) => (&group.pictures[..], Some(group)),
                Item::Route { pictures, .. } => (&pictures[..], None),
            };
            let mut staged = Vec::new();
            let mut source_effect = None;
            for picture in pictures {
                let simple = picture.simple_route();
                if skip > 0 && !simple {
                    skip -= 1;
                    continue;
                }
                let at = if simple { MAX_DRAW_SLOTS - 1 } else { slot };
                let route = match picture.pixels {
                    Pixels::Routed(index) => self.routes.get(index).and_then(Option::clone),
                    _ => None,
                };
                let ready = at < MAX_DRAW_SLOTS
                    && (simple || slot < slot_limit)
                    && picture.opacity > 0.0
                    && (route.is_some()
                        || match picture.graph {
                            Some(source) => {
                                graph_drawn[at] = true;
                                self.draw_graph_picture(
                                    at,
                                    (picture.id, source),
                                    composition,
                                    post,
                                    encoder,
                                )
                            }
                            None => self.upload(at, *picture),
                        });
                if ready {
                    let (source, size, block) = if let Some(route) = &route {
                        (
                            graph_effects::Source {
                                view: route.view().clone(),
                                picture: route.picture.clone(),
                            },
                            route_size,
                            0,
                        )
                    } else if let Some(uploaded) = &self.pictures[at] {
                        (
                            graph_effects::Source {
                                view: uploaded.view.clone(),
                                picture: uploaded.bind_group.clone(),
                            },
                            (uploaded.width, uploaded.height),
                            uploaded.block,
                        )
                    } else {
                        continue;
                    };
                    let processed = picture
                        .graph_effects
                        .zip(self.ordered_effects.as_mut())
                        .and_then(|(chain, renderer)| {
                            uses_scratch[at] = true;
                            if route.is_some() {
                                source_effect = Some((chain, at, source.clone()));
                                return None;
                            }
                            renderer.run(encoder, (at, size), &source, chain, post.graph_signals)
                        });
                    let binding = processed.map_or(source.picture, |image| image.picture.clone());
                    let first = data.len() as u32;
                    data.extend(into.iter().flat_map(vertices).map(|vertex| {
                        let mut vertex = Vertex {
                            place: picture.place,
                            opacity: picture.opacity.min(1.0),
                            shading: picture.blend.shading(),
                            fx: at as f32,
                            ..vertex
                        };
                        if let Some(projection) = picture.projection {
                            vertex.uvq = projection.map(vertex.uvq);
                            vertex.place = [0.0, 0.0, 1.0, 1.0];
                            vertex.crop = projection.bounds;
                        }
                        vertex
                    }));
                    if processed.is_none() && source_effect.is_none() {
                        effects[at] = picture.effects.pack();
                        // The shader's fourth number: the picture is BC1, opaque whatever it says.
                        effects[at][3] = f32::from(u8::from(block == 8));
                    }
                    staged.push((binding, first..data.len() as u32, picture.mixer));
                }
                slot += usize::from(!simple);
            }
            if let Item::Route {
                index,
                mask,
                opacity,
                transition,
                ..
            } = item
            {
                if let Some(Some(output)) = self.routes.get(*index) {
                    steps.push(compose::Drawn::Route {
                        pictures: staged,
                        output: output.clone(),
                        mask: mask.and_then(|index| self.routes.get(index).and_then(Option::clone)),
                        opacity: *opacity,
                        transition: *transition,
                        source_effect,
                    });
                }
                continue;
            }
            match group {
                None => {
                    steps.extend(staged.pop().map(|(binding, range, mixer)| {
                        compose::Drawn::Picture(binding, range, mixer)
                    }))
                }
                Some(group) if !staged.is_empty() && slot < slot_limit && group.opacity > 0.0 => {
                    // The group's mix is drawn whole, with its own effects in the slot after its
                    // pictures'.
                    let at = slot;
                    slot += 1;
                    let first = data.len() as u32;
                    data.extend(into.iter().flat_map(vertices).map(|vertex| Vertex {
                        place: [0.0, 0.0, 1.0, 1.0],
                        opacity: group.opacity.min(1.0),
                        shading: group.blend.shading(),
                        fx: at as f32,
                        ..vertex
                    }));
                    if group.graph_effects.is_none() {
                        effects[at] = group.effects.pack();
                    } else {
                        uses_scratch[MAX_DRAW_SLOTS] = true;
                    }
                    steps.push(compose::Drawn::Group {
                        pictures: staged,
                        range: first..data.len() as u32,
                        chain: group.graph_effects,
                        mixer: group.mixer,
                        transition: group.transition,
                    });
                }
                Some(_) => {}
            }
        }
        // The composition's program and the composition on the window: one picture the size of
        // the composition each.
        let first = data.len() as u32;
        data.extend(vertices(&whole[0]));
        let program = first..data.len() as u32;
        let first = data.len() as u32;
        data.extend(quads.iter().flat_map(vertices));
        let result = first..data.len() as u32;
        for (buffer, bank) in self
            .effects
            .iter()
            .zip(effects.as_chunks::<EFFECTS_BANK_LEN>().0)
            .take(if has_routes { 2 } else { 1 })
        {
            self.queue.write_buffer(buffer, 0, &effect_bytes(bank));
        }
        if !data.is_empty() {
            self.queue
                .write_buffer(&self.vertices, 0, &vertex_bytes(&data));
        }
        if let Some(renderer) = &mut self.ordered_effects {
            renderer.forget_inactive(&uses_scratch);
        }
        // A graph that is not drawn lets go of its textures and history.
        for (picture, drawn) in self.pictures.iter_mut().zip(graph_drawn) {
            if let Some(program) = picture
                .as_mut()
                .filter(|_| !drawn)
                .and_then(|p| p.graph.as_mut())
            {
                program.release();
            }
        }
        Staged {
            steps,
            program,
            result,
        }
    }

    /// Records the pass that draws the composition's result onto `view` through the quads.
    fn present_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        items: &[Item<'_>],
        result: std::ops::Range<u32>,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("picture"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        if let Some(compose) = &self.compose
            && let Some(group) = compose.result(items.iter().any(Item::nearest))
        {
            pass.set_bind_group(1, &compose.window_group, &[]);
            pass.set_pipeline(&self.present);
            pass.set_bind_group(0, group, &[]);
            pass.draw(result, 0..1);
        }
    }

    /// Records the passes that draw the pictures into the composition and apply `post` to it.
    fn draw_composition(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        steps: &[compose::Drawn<'_>],
        program: std::ops::Range<u32>,
        post: &Post,
        composition: (u32, u32),
    ) {
        if self.compose.is_none() {
            let shared = compose::Shared {
                masks_layout: &self.masks_layout,
                masks: &self.masks,
                effects: [&self.effects[0], &self.effects[1]],
            };
            let (device, shader, layouts) = (&self.device, &self.shader, &self.pipeline_layouts);
            self.compose = Some(compose::Compose::new(
                device,
                self.composition_format,
                &shared,
                |format, reads| picture_pipeline(device, shader, layouts, format, reads),
            ));
        }
        let Some(compose) = self.compose.as_mut() else {
            return;
        };
        compose.run(
            compose::Inputs {
                device: &self.device,
                queue: &self.queue,
                encoder,
                vertices: &self.vertices,
                layers: steps,
                program,
                post,
                composition,
            },
            &self.sampler,
            &self.layout,
            self.ordered_effects.as_mut(),
        );
    }

    /// Puts `picture` in the texture of layer `slot`; `false` when it cannot be shown.
    fn upload(&mut self, slot: usize, picture: Picture<'_>) -> bool {
        if picture.width == 0
            || picture.height == 0
            || !picture.pixels.fits(picture.width, picture.height)
        {
            return false;
        }
        if self.pictures[slot]
            .as_ref()
            .is_some_and(|p| p.graph.is_none() && p.id == picture.id)
        {
            return true;
        }
        let size = wgpu::Extent3d {
            width: picture.width,
            height: picture.height,
            depth_or_array_layers: 1,
        };
        // The graph's effects read the picture in their own passes, which know no BC textures.
        let compressed = picture
            .pixels
            .blocks()
            .filter(|_| self.bc_textures && picture.graph_effects.is_none());
        let block = compressed.map_or(0, |(_, bytes)| bytes);
        let reuse = self.pictures[slot].take().filter(|p| {
            p.graph.is_none()
                && (p.width, p.height, p.nearest, p.block)
                    == (picture.width, picture.height, picture.nearest, block)
        });
        let uploaded =
            reuse.unwrap_or_else(|| self.picture_texture(size, picture.nearest, None, block));
        // Planes the GPU converts into the texture; a GPU without 16-bit textures leaves P010 to the CPU.
        if let Pixels::Yuv(planes, format) = picture.pixels
            && (self.wide_textures || !format.wide)
        {
            let view = uploaded.texture.create_view(&Default::default());
            self.yuv
                .get_or_insert_with(|| yuv::Converter::new(&self.device))
                .convert(
                    (&self.device, &self.queue),
                    slot,
                    &view,
                    (picture.width, picture.height),
                    planes,
                    format,
                );
            self.pictures[slot] = Some(Uploaded {
                id: picture.id,
                ..uploaded
            });
            return true;
        }
        let decoded;
        let (data, bytes_per_row, rows) = match compressed {
            Some((blocks, bytes)) => (blocks, picture.width / 4 * bytes, picture.height / 4),
            None => {
                decoded = picture.pixels.rgba(picture.width, picture.height);
                (&decoded[..], picture.width * 4, picture.height)
            }
        };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &uploaded.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(rows),
            },
            size,
        );
        self.pictures[slot] = Some(Uploaded {
            id: picture.id,
            ..uploaded
        });
        true
    }

    fn picture_texture(
        &self,
        size: wgpu::Extent3d,
        nearest: bool,
        graph: Option<graph::PictureProgram>,
        block: u32,
    ) -> Uploaded {
        use wgpu::TextureUsages as U;
        let (format, usage) = if graph.is_some() {
            (
                self.composition_format,
                U::TEXTURE_BINDING | U::RENDER_ATTACHMENT,
            )
        } else {
            (
                match block {
                    8 => wgpu::TextureFormat::Bc1RgbaUnormSrgb,
                    16 => wgpu::TextureFormat::Bc3RgbaUnormSrgb,
                    _ => wgpu::TextureFormat::Rgba8UnormSrgb,
                },
                // An RGBA texture is also drawn into, when its picture is YUV (see [`yuv`]).
                if block == 0 {
                    U::TEXTURE_BINDING | U::COPY_DST | U::RENDER_ATTACHMENT
                } else {
                    U::TEXTURE_BINDING | U::COPY_DST
                },
            )
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("picture"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(if nearest {
                        &self.nearest
                    } else {
                        &self.sampler
                    }),
                },
            ],
        });
        Uploaded {
            id: 0,
            width: size.width,
            height: size.height,
            nearest,
            block,
            texture,
            view,
            bind_group,
            graph,
        }
    }

    fn draw_graph_picture(
        &mut self,
        slot: usize,
        (clip, source): (u64, GraphSource<'_>),
        size: (u32, u32),
        post: &Post,
        encoder: &mut wgpu::CommandEncoder,
    ) -> bool {
        let size = compose::work_size(size, self.device.limits().max_texture_dimension_2d);
        let previous = self.pictures[slot].take();
        let picture = match previous {
            Some(picture) if (picture.width, picture.height) == size && picture.graph.is_some() => {
                picture
            }
            previous => {
                let graph = previous
                    .and_then(|picture| picture.graph)
                    .unwrap_or_else(|| {
                        graph::PictureProgram::new(
                            &self.device,
                            self.composition_format,
                            source.patch,
                        )
                    });
                let extent = wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                };
                self.picture_texture(extent, false, Some(graph), 0)
            }
        };
        let mut picture = picture;
        if picture
            .graph
            .as_ref()
            .is_some_and(|program| !graph::same_program(&program.patch, source.patch))
        {
            picture.graph = Some(graph::PictureProgram::new(
                &self.device,
                self.composition_format,
                source.patch,
            ));
        }
        let drawn = picture.graph.as_mut().is_some_and(|program| {
            program.draw(
                (&self.device, &self.queue),
                encoder,
                &picture.view,
                (size, clip),
                (
                    source,
                    // A graph's media nodes take places of their own in the converter, after the layers'.
                    graph_passes::Upload {
                        yuv: Some(&mut self.yuv),
                        wide: self.wide_textures,
                        slot: MAX_DRAW_SLOTS + slot * xhape_project::graph::MAX_MEDIA_NODES,
                    },
                ),
                post.graph_signals,
            )
        });
        self.pictures[slot] = Some(picture);
        drawn
    }
}
