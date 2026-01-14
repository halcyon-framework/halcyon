use crate::core::glyph_quad::{GlyphToQuadParams, build_quad_from_glyph};
use crate::core::scene::{Color, SceneGraph, SceneNode, TextQuad};
use crate::platform::backend_text_engine::BackendTextEngine;
use crate::platform::native_font_backend::NativeFontBackend;
use wgpu::util::DeviceExt;

#[cfg(target_os = "macos")]
use crate::platform::native_font_backend_coretext::CoreTextBackend;

#[cfg(target_os = "windows")]
use crate::platform::native_font_backend_directwrite::DirectWriteBackend;

#[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
use crate::platform::native_font_backend_freetype::FreeTypeBackend;

use crate::core::math::RectF;
#[cfg(target_arch = "wasm32")]
use crate::platform::native_font_backend_glyphon::GlyphonBackend;
use crate::renderer::FrameEpoch;
use crate::renderer::batcher::{
    Batcher, FrameBatches, PipelineId, PrimitiveData, primitive_vertex_index_count,
};
use crate::renderer::glyph_atlas::GlyphAtlas;
use crate::renderer::gpu_arena::{GpuResourceArena, GpuResourceId};
use crate::renderer::path_renderer::PathRenderer;
use crate::renderer::pipelines::path_pipeline::PathVertex;
use crate::renderer::pipelines::text_pipeline::{TextPipeline, create_text_pipeline};
use crate::renderer::draw_plan::RectVertex;
use crate::renderer::staging_pool::StagingBufferPool;
use crate::renderer::text_vertex::TextVertex;
use bytemuck::{Pod, Zeroable};
use std::sync::Arc;

// ============================================================================
// RFC-HAL-084: RenderOutput for Platform-Layer Submission
// ============================================================================

/// Output from render() containing the command buffer and surface texture.
///
/// # INV-RG-013 Compliance
///
/// This struct is returned from render() so that the platform layer (main.rs)
/// can perform submission and presentation. The renderer does NOT call
/// queue.submit() or surface.present() internally.
pub struct RenderOutput {
    /// The command buffer ready for submission.
    pub command_buffer: wgpu::CommandBuffer,
    /// The surface texture output to present.
    pub surface_output: wgpu::SurfaceTexture,
}

// ============================================================================
// RFC-R-020 Stage 14: Dynamic Uniform Buffer Constants for Per-Batch Clips
// ============================================================================

/// Maximum number of unique rounded clips per frame.
/// Each clip takes one aligned slot in the uniform buffer.
const MAX_ROUNDED_CLIPS_PER_FRAME: usize = 64;

/// Alignment for uniform buffer dynamic offsets.
/// WGPU's default `min_uniform_buffer_offset_alignment` is 256 bytes.
/// RoundedClipUniform is 64 bytes, so each slot is padded to 256 bytes.
const ROUNDED_CLIP_UNIFORM_ALIGNMENT: u64 = 256;

// RectVertex moved to crate::renderer::draw_plan (RFC-HAL-084)

// ============================================================================
// RFC-R-004: Path Pipeline Uniform Types
// ============================================================================

/// Uniform buffer for path pipeline globals.
/// Must match WGSL: struct Globals { viewport_size: vec2<f32>, scale_factor: f32, _padding: f32 }
/// RFC-R-004 Stage 14: Added scale_factor for transform pipeline.
/// R-010C: Text globals uniform for per-channel LCD subpixel rendering
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct TextGlobalsUniform {
    gamma_r: f32,
    gamma_g: f32,
    gamma_b: f32,
    _pad: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct PathGlobalsUniform {
    viewport_size: [f32; 2],
    scale_factor: f32,
    _padding: f32,
}

/// Clip rectangle for path pipeline.
/// Must match WGSL: struct ClipRect { min: vec2<f32>, max: vec2<f32> }
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct ClipRectUniform {
    min: [f32; 2],
    max: [f32; 2],
}

// ============================================================================
// RFC-R-020 Stage 4: Rect Pipeline Uniform Types
// ============================================================================

/// Uniform buffer for rect pipeline globals.
/// Must match WGSL: struct RectGlobals
/// RFC-R-020 Stage 10+12: Added rounded_clip_enabled toggle and AA radius
///
/// Note: WGSL struct alignment requires size to be multiple of 8 (due to vec2).
/// 5 floats = 20 bytes, padded to 24 bytes.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct RectGlobalsUniform {
    viewport_size: [f32; 2],
    scale_factor: f32,
    /// RFC-R-020 Stage 10: Global toggle for GPU rounded clipping (1.0 = enabled, 0.0 = disabled)
    rounded_clip_enabled: f32,
    /// RFC-R-020 Stage 12: AA radius for rounded clips, in logical pixels. Default = 1.0.
    rounded_clip_aa_radius: f32,
    /// Padding to match WGSL struct alignment (24 bytes total)
    _padding: f32,
}

/// Rounded clip parameters for rect pipeline.
/// Must match WGSL: struct RoundedClip
/// RFC-R-020 Stage 9: Added precomputed corner zone bounds for GPU optimization
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct RoundedClipUniform {
    /// Clip rectangle in logical coordinates: [x, y, width, height]
    rect_logical: [f32; 4],
    /// Corner radii in logical coordinates: [tl, tr, bl, br]
    radii_logical: [f32; 4],
    /// RFC-R-020 Stage 9: Precomputed inner safe zone start (local coords)
    /// inner_min.x = max(tl, bl), inner_min.y = max(tl, tr)
    inner_min: [f32; 2],
    /// RFC-R-020 Stage 9: Precomputed inner safe zone end (local coords)
    /// inner_max.x = width - max(tr, br), inner_max.y = height - max(bl, br)
    inner_max: [f32; 2],
    /// RFC-R-020 Stage 9: Precomputed outer bounds start (local coords, AA-expanded)
    /// outer_min = [-aa, -aa] where aa = 1.0
    outer_min: [f32; 2],
    /// RFC-R-020 Stage 9: Precomputed outer bounds end (local coords, AA-expanded)
    /// outer_max = [width + aa, height + aa] where aa = 1.0
    outer_max: [f32; 2],
}

impl RoundedClipUniform {
    /// RFC-R-020 Stage 9+12+13: Construct uniform with CPU-precomputed corner zone bounds
    ///
    /// # Arguments
    /// * `rect_logical` - [x, y, width, height] in logical coordinates
    /// * `radii_logical` - [tl, tr, bl, br] corner radii in logical coordinates
    /// * `aa` - AA band width in logical pixels (Stage 12: parameterized)
    ///
    /// Stage 13: Inner bounds are now AA-aware, ensuring the safe zone is fully inside
    /// the 100% coverage region for all corners (accounting for smoothstep AA band).
    fn new(rect_logical: [f32; 4], radii_logical: [f32; 4], aa: f32) -> Self {
        let [_x, _y, width, height] = rect_logical;
        let [tl, tr, bl, br] = radii_logical;
        let aa = aa.max(0.0); // Ensure non-negative

        // Stage 13: Per-corner AA-extended radii for inner safe zone computation
        let tl_ext = tl + aa;
        let tr_ext = tr + aa;
        let bl_ext = bl + aa;
        let br_ext = br + aa;

        // Inner safe zone (AA-aware): guaranteed full coverage, no corner testing needed
        // Points here are at least `aa` away from any curved corner arc
        let inner_min_x = tl_ext.max(bl_ext).min(width);
        let inner_min_y = tl_ext.max(tr_ext).min(height);
        let inner_max_x = (width - tr_ext.max(br_ext)).max(0.0);
        let inner_max_y = (height - bl_ext.max(br_ext)).max(0.0);
        let inner_min = [inner_min_x, inner_min_y];
        let inner_max = [inner_max_x, inner_max_y];

        // Outer bounds (AA-expanded rect for early reject)
        // Points outside this are guaranteed fully outside radius+AA
        let outer_min = [-aa, -aa];
        let outer_max = [width + aa, height + aa];

        Self {
            rect_logical,
            radii_logical,
            inner_min,
            inner_max,
            outer_min,
            outer_max,
        }
    }
}

// ============================================================================
// RFC-HAL-029: Text Vertex imported from pipelines::text_pipeline
// ============================================================================

/// RFC-HAL-039: GPU buffer update strategy for a frame.
enum GpuUpdate {
    /// Allocate (or reallocate) buffers and upload entire contents.
    FullRebuild {
        vertices: Vec<RectVertex>,
        indices: Vec<u16>,
    },
    /// Reuse existing buffers and overwrite a contiguous range.
    ///
    /// v1 uses offset = 0 and covers the whole range, but the shape allows
    /// per-batch deltas later.
    OverwriteRange {
        vertex_offset: u32,
        vertices: Vec<RectVertex>,
        index_offset: u32,
        indices: Vec<u16>,
    },
}

/// WGPU-based renderer
pub struct WgpuRenderer {
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    surface: wgpu::Surface<'static>,
    surface_config: wgpu::SurfaceConfiguration,
    rect_pipeline: wgpu::RenderPipeline,
    // RFC-R-020 Stage 4: Rect pipeline uniform buffers and bind groups
    rect_globals_buffer: wgpu::Buffer,
    rect_globals_bind_group: wgpu::BindGroup,
    // DEBUG: Store layout for per-draw buffer test
    rect_globals_layout: wgpu::BindGroupLayout,
    rounded_clip_buffer: wgpu::Buffer,
    rounded_clip_bind_group: wgpu::BindGroup,
    #[cfg(target_os = "macos")]
    text_engine: BackendTextEngine<CoreTextBackend>,
    #[cfg(target_os = "windows")]
    text_engine: BackendTextEngine<DirectWriteBackend>,
    #[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
    text_engine: BackendTextEngine<FreeTypeBackend>,
    #[cfg(target_arch = "wasm32")]
    text_engine: BackendTextEngine<GlyphonBackend>,
    width: u32,
    height: u32,
    physical_width: u32,
    physical_height: u32,
    scale_factor: f32,
    batcher: Batcher,

    // RFC-HAL-039: Persistent batched geometry buffers (rect pipeline)
    vertex_buffer: Option<wgpu::Buffer>,
    index_buffer: Option<wgpu::Buffer>,

    // Capacities in elements (not bytes)
    vertex_capacity: u32,
    index_capacity: u32,

    // Last frame's batch layout, for RFC-039 diffing
    last_batches: Option<FrameBatches>,

    // Window focus state - skip rendering when unfocused to avoid macOS 1s throttle
    window_focused: bool,

    // RFC-R-020 Stage 10: Global toggle for GPU rounded clipping
    gpu_rounded_clips_enabled: bool,

    // RFC-R-020 Stage 12: AA radius for rounded clips, in logical pixels
    rounded_clip_aa_radius: f32,

    // RFC-HAL-029: Glyph atlas and text rendering pipeline
    glyph_atlas: GlyphAtlas,
    text_pipeline: TextPipeline,
    text_bind_group: wgpu::BindGroup,
    text_vertex_buffer: Option<wgpu::Buffer>,
    text_index_buffer: Option<wgpu::Buffer>,
    text_vertex_capacity: u32,
    text_index_capacity: u32,

    // RFC-HAL-064 Phase 5: Background prepass texture for LCD-AA compositing
    // Format = same as swapchain, Size = physical surface size
    // Usage = TEXTURE_BINDING | RENDER_ATTACHMENT
    text_bg_texture: wgpu::Texture,
    text_bg_view: wgpu::TextureView,
    // Dedicated sampler for background (NOT atlas sampler)
    // Linear filtering, ClampToEdge addressing
    text_bg_sampler: wgpu::Sampler,
    // R-010: Text globals buffer for gamma-aware rendering
    text_globals_buffer: wgpu::Buffer,

    // RFC-R-004: Path rendering (owns PathPipeline + PathBatchOwned)
    path_renderer: PathRenderer,
    // Bind groups for path rendering
    path_globals_buffer: wgpu::Buffer,
    path_globals_bind_group: wgpu::BindGroup,
    path_clips_buffer: wgpu::Buffer,
    path_clips_bind_group: wgpu::BindGroup,
    /// RFC-R-004 Stage 13: Current capacity of path clips buffer (in ClipRectUniform count)
    path_clips_capacity: u32,

    // RFC-HAL-029: Rasterization counter for debugging
    #[cfg(debug_assertions)]
    rasterization_count: std::cell::Cell<u32>,

    // RFC-HAL-040 Stage 1: Frame Epoch — monotonically increasing per successful GPU frame.
    // This is the canonical source of truth for resource lifetimes in later stages of RFC-HAL-040.
    frame_epoch: FrameEpoch,

    // RFC-HAL-040 Stage 2: Unified GPU resource arena for tracking resource lifetimes.
    // This is the central registry for all GPU resources - holds metadata only, not actual handles.
    gpu_arena: GpuResourceArena,

    // RFC-HAL-040 Stage 4: Staging buffer pool for CPU→GPU uploads.
    // Reuses buffers across frames instead of allocating new ones each time.
    staging_pool: StagingBufferPool,

    // RFC-HAL-040 Stage 7: Pipeline & BindGroup revalidation tracking.
    // Incremented when any event occurs that may invalidate pipelines/bind groups.
    pipeline_generation: u64,
    // The generation at which pipelines were last validated/rebuilt.
    last_validated_pipeline_generation: u64,
    // Track atlas texture ID to detect when it changes (growth).
    last_atlas_texture_id: GpuResourceId,
    // Track surface format to detect when it changes (reconfigure).
    last_surface_format: wgpu::TextureFormat,
}

/// RFC-R-020 Stage 11: Detect if CPU fallback for rounded clips is needed.
///
/// Returns true when the GPU adapter is known to have issues with discard-heavy
/// fragment shaders or other features required for GPU rounded clipping.
///
/// Triggers on:
/// - Old Intel iGPUs (HD, UHD, Iris series with known issues)
/// - Software renderers (SwiftShader, llvmpipe, etc.)
/// - OpenGL backend (less reliable discard semantics)
fn should_use_cpu_fallback(adapter: &wgpu::Adapter) -> bool {
    let info = adapter.get_info();
    let name = info.name.to_lowercase();

    // Check for software renderers
    if name.contains("swiftshader") || name.contains("software") || name.contains("llvmpipe") {
        return true;
    }

    // Check for OpenGL backend (less reliable discard semantics)
    if info.backend == wgpu::Backend::Gl {
        return true;
    }

    // Check for old Intel integrated GPUs (vendor 0x8086)
    // These often have issues with complex fragment shaders
    if info.vendor == 0x8086 {
        // Intel HD/UHD/Iris naming patterns for older problematic GPUs
        if name.contains("intel(r) hd")
            || name.contains("intel(r) uhd")
            || name.contains("intel(r) iris")
        {
            // Allow newer Iris Xe and Arc GPUs
            if name.contains("iris xe") || name.contains("arc") {
                return false;
            }
            return true;
        }
    }

    false
}

impl WgpuRenderer {
    pub async fn new(
        window: Arc<winit::window::Window>,
        physical_width: u32,
        physical_height: u32,
    ) -> Self {
        let scale_factor = window.scale_factor() as f32;

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });

        let surface = instance.create_surface(window.clone()).unwrap();

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .unwrap();

        // RFC-R-020 Stage 11: Detect if CPU fallback is needed for this adapter
        let use_cpu_fallback = should_use_cpu_fallback(&adapter);
        if use_cpu_fallback {
            tracing::warn!("Halcyon: GPU rounded clipping disabled — CPU fallback active");
        }

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: Default::default(),
                label: None,
                trace: Default::default(),
            })
            .await
            .unwrap();

        let device = Arc::new(device);
        let queue = Arc::new(queue);

        // RFC-HAL-024: width/height are PHYSICAL pixels from OS
        // Derive logical size for NDC conversion
        let logical_width = (physical_width as f32 / scale_factor).round() as u32;
        let logical_height = (physical_height as f32 / scale_factor).round() as u32;

        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: physical_width,
            height: physical_height,
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };

        // RFC-HAL-040 Stage 6: Initial surface configuration via centralized path
        // Note: We must call configure directly here since reconfigure_surface()
        // requires &self and we're still building Self. After construction,
        // all reconfigures go through reconfigure_surface().
        surface.configure(&device, &surface_config);

        let (rect_pipeline, rect_globals_layout, rect_rounded_clip_layout) =
            Self::create_rect_pipeline(&device, surface_format);

        // RFC-R-020 Stage 4: Create rect pipeline uniform buffers and bind groups
        let rect_globals_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Rect Globals Buffer"),
            size: std::mem::size_of::<RectGlobalsUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let rect_globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Rect Globals Bind Group"),
            layout: &rect_globals_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: rect_globals_buffer.as_entire_binding(),
            }],
        });

        // RFC-R-020 Stage 14: Create buffer sized for multiple clips with alignment
        // Each clip uses ROUNDED_CLIP_UNIFORM_ALIGNMENT bytes (256), not sizeof(RoundedClipUniform)
        let rounded_clip_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Rounded Clip Buffer"),
            size: MAX_ROUNDED_CLIPS_PER_FRAME as u64 * ROUNDED_CLIP_UNIFORM_ALIGNMENT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // RFC-R-020 Stage 14: Bind only one uniform-sized window for dynamic offset
        let rounded_clip_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Rounded Clip Bind Group"),
            layout: &rect_rounded_clip_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &rounded_clip_buffer,
                    offset: 0,
                    size: Some(
                        std::num::NonZeroU64::new(std::mem::size_of::<RoundedClipUniform>() as u64)
                            .unwrap(),
                    ),
                }),
            }],
        });

        // RFC-HAL-040: Initialize arena and epoch early so GlyphAtlas can register its texture
        let mut gpu_arena = GpuResourceArena::new();
        let frame_epoch = FrameEpoch::zero();

        // RFC-HAL-029: Create glyph atlas and text pipeline
        // RFC-HAL-040 Stage 5: Pass arena/epoch for texture registration
        let glyph_atlas = GlyphAtlas::new(&device, 1024, 1024, &mut gpu_arena, frame_epoch);
        // RFC-HAL-040 Stage 7: Capture texture ID before moving glyph_atlas
        let initial_atlas_texture_id = glyph_atlas.texture_id;
        let text_pipeline = create_text_pipeline(&device, surface_format);

        // RFC-HAL-064 Phase 5: Create background prepass texture for LCD-AA compositing
        let (text_bg_texture, text_bg_view) =
            Self::create_bg_texture(&device, physical_width, physical_height, surface_format);

        // RFC-HAL-064 Phase 5: Create dedicated background sampler
        // MUST be separate from atlas sampler - Linear filtering, ClampToEdge
        let text_bg_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Text Background Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        // R-010C: Create text globals buffer for per-channel LCD subpixel rendering
        let text_globals = TextGlobalsUniform {
            gamma_r: 1.55,
            gamma_g: 1.75,
            gamma_b: 1.65,
            _pad: 0.0,
        };
        let text_globals_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Text Globals Buffer"),
            contents: bytemuck::bytes_of(&text_globals),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // RFC-HAL-064 Phase 5: Create text bind group with all 5 bindings
        let text_bind_group = Self::create_text_bind_group(
            &device,
            &text_pipeline.bind_group_layout,
            &glyph_atlas,
            &text_bg_view,
            &text_bg_sampler,
            &text_globals_buffer,
        );

        // RFC-HAL-103 Stage 3: Bootstrap text engine with SystemUI (falls back to Inter)
        // Renderer consumes the engine's identity verbatim - no recomputation
        let bootstrap_engine =
            crate::platform::font_manager_text_engine::FontManagerTextEngine::new_with_system_ui();
        let font_data = bootstrap_engine.font_data().clone();
        let font_id = bootstrap_engine.font_id();

        // Create TextShaper from the same font data (rustybuzz)
        let shaper = crate::core::text_shaper::TextShaper::from_data(font_data.clone())
            .expect("Failed to create shaper from SystemUI/legacy font");
        let shaper = Arc::new(shaper);

        // Create backend from the SAME font data (ensures glyph ID match)
        #[cfg(target_os = "macos")]
        let backend = CoreTextBackend::new_from_data(font_data.clone(), font_id)
            .unwrap_or_else(|| CoreTextBackend::new()); // Fallback to system font
        #[cfg(target_os = "windows")]
        let backend = DirectWriteBackend::new_from_data(font_data, font_id)
            .unwrap_or_else(|| DirectWriteBackend::new()); // Fallback to system font
        #[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
        let backend = FreeTypeBackend::new(); // TODO: FreeTypeBackend::new_from_data
        #[cfg(target_arch = "wasm32")]
        let backend = GlyphonBackend::new();

        let mut text_engine = BackendTextEngine::new(backend);
        text_engine.set_scale(scale_factor);
        text_engine.set_shaper(shaper, font_id);

        // RFC-R-004: Create path renderer and its bind groups
        let path_renderer = PathRenderer::new(&device, &queue, &surface_config);

        // Create globals buffer for path rendering
        let path_globals_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Path Globals Buffer"),
            size: std::mem::size_of::<PathGlobalsUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let path_globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Path Globals Bind Group"),
            layout: &path_renderer.pipeline().bind_group_layouts().globals,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: path_globals_buffer.as_entire_binding(),
            }],
        });

        // RFC-R-004 Stage 13: Create clips buffer for path rendering with initial capacity
        const INITIAL_PATH_CLIPS_CAPACITY: u32 = 16;
        let path_clips_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Path Clips Buffer"),
            size: (INITIAL_PATH_CLIPS_CAPACITY as usize * std::mem::size_of::<ClipRectUniform>())
                as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let path_clips_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Path Clips Bind Group"),
            layout: &path_renderer.pipeline().bind_group_layouts().clips,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: path_clips_buffer.as_entire_binding(),
            }],
        });

        Self {
            device,
            queue,
            surface,
            surface_config,
            rect_pipeline,
            rect_globals_buffer,
            rect_globals_bind_group,
            rect_globals_layout,
            rounded_clip_buffer,
            rounded_clip_bind_group,
            text_engine,
            width: logical_width,
            height: logical_height,
            physical_width,
            physical_height,
            scale_factor,
            batcher: Batcher::new(),
            vertex_buffer: None,
            index_buffer: None,
            vertex_capacity: 0,
            index_capacity: 0,
            last_batches: None,
            window_focused: true,
            gpu_rounded_clips_enabled: !use_cpu_fallback, // RFC-R-020 Stage 10+11: Disabled on fallback
            rounded_clip_aa_radius: 1.0,                  // RFC-R-020 Stage 12: Default AA radius
            glyph_atlas,
            text_pipeline,
            text_bind_group,
            text_vertex_buffer: None,
            text_index_buffer: None,
            text_vertex_capacity: 0,
            text_index_capacity: 0,
            // RFC-HAL-064 Phase 5: Background prepass texture + sampler
            text_bg_texture,
            text_bg_view,
            text_bg_sampler,
            // R-010: Text globals buffer
            text_globals_buffer,
            path_renderer,
            path_globals_buffer,
            path_globals_bind_group,
            path_clips_buffer,
            path_clips_bind_group,
            path_clips_capacity: INITIAL_PATH_CLIPS_CAPACITY,
            #[cfg(debug_assertions)]
            rasterization_count: std::cell::Cell::new(0),
            // RFC-HAL-040: Use arena/epoch created earlier (glyph atlas texture already registered)
            frame_epoch,
            gpu_arena,
            // RFC-HAL-040 Stage 4: Initialize empty staging buffer pool
            staging_pool: StagingBufferPool::new(),
            // RFC-HAL-040 Stage 7: Pipeline revalidation tracking
            pipeline_generation: 0,
            last_validated_pipeline_generation: 0,
            last_atlas_texture_id: initial_atlas_texture_id,
            last_surface_format: surface_format,
        }
    }

    fn create_rect_pipeline(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> (
        wgpu::RenderPipeline,
        wgpu::BindGroupLayout,
        wgpu::BindGroupLayout,
    ) {
        // RFC-R-020 Stage 4: Create bind group layouts for rect pipeline uniforms
        let globals_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Rect Globals Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        // RFC-R-020 Stage 14: Enable dynamic offsets for per-batch clip binding
        let rounded_clip_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Rounded Clip Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Rect Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/rect.wgsl").into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Rect Pipeline Layout"),
            bind_group_layouts: &[&globals_bind_group_layout, &rounded_clip_bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Rect Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[RectVertex::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                // Alpha model: PREMULTIPLIED - shader outputs (r*a, g*a, b*a, a)
                // BlendComponent::OVER = One / OneMinusSrcAlpha (premultiplied blending)
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent::OVER,
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        (
            pipeline,
            globals_bind_group_layout,
            rounded_clip_bind_group_layout,
        )
    }

    /// RFC-HAL-064 Phase 5: Create background prepass texture.
    ///
    /// Format = same as swapchain
    /// Size = physical surface size
    /// Usage = TEXTURE_BINDING | RENDER_ATTACHMENT
    fn create_bg_texture(
        device: &wgpu::Device,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Text Background Texture"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    /// RFC-HAL-064 Phase 5: Create bind group for text pipeline with 4 bindings.
    ///
    /// @binding(0) atlas_tex - glyph atlas texture
    /// @binding(1) atlas_sampler - atlas sampler
    /// @binding(2) bg_tex - background prepass texture
    /// @binding(3) bg_sampler - dedicated background sampler
    fn create_text_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        atlas: &GlyphAtlas,
        bg_view: &wgpu::TextureView,
        bg_sampler: &wgpu::Sampler,
        text_globals_buffer: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Text Bind Group"),
            layout,
            entries: &[
                // @binding(0) atlas_tex
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&atlas.view),
                },
                // @binding(1) atlas_sampler
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&atlas.sampler),
                },
                // @binding(2) bg_tex
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(bg_view),
                },
                // @binding(3) bg_sampler
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(bg_sampler),
                },
                // @binding(4) text_globals (R-010)
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: text_globals_buffer.as_entire_binding(),
                },
            ],
        })
    }

    pub fn resize(&mut self, physical_width: u32, physical_height: u32) {
        // RFC-HAL-024: Store both physical and logical dimensions
        self.physical_width = physical_width;
        self.physical_height = physical_height;
        self.width = (physical_width as f32 / self.scale_factor).round() as u32;
        self.height = (physical_height as f32 / self.scale_factor).round() as u32;

        // RFC-HAL-040 Stage 6: Update config and reconfigure via single path
        if physical_width > 0 && physical_height > 0 {
            self.surface_config.width = physical_width;
            self.surface_config.height = physical_height;

            // RFC-HAL-064 Phase 5: Recreate background texture to match new surface size
            let (new_bg_texture, new_bg_view) = Self::create_bg_texture(
                &self.device,
                physical_width,
                physical_height,
                self.surface_config.format,
            );
            self.text_bg_texture = new_bg_texture;
            self.text_bg_view = new_bg_view;

            // RFC-HAL-064 Phase 5: Rebuild text bind group with new background view
            self.text_bind_group = Self::create_text_bind_group(
                &self.device,
                &self.text_pipeline.bind_group_layout,
                &self.glyph_atlas,
                &self.text_bg_view,
                &self.text_bg_sampler,
                &self.text_globals_buffer,
            );

            self.reconfigure_surface();
        }
    }

    /// RFC-R-020 Stage 10: Enable or disable GPU rounded clipping globally.
    ///
    /// When disabled, the shader takes a trivial pass-through path and clipping
    /// degenerates to scissor-only (using existing scissor logic).
    ///
    /// Default is `true` (enabled).
    pub fn set_gpu_rounded_clips_enabled(&mut self, enabled: bool) {
        self.gpu_rounded_clips_enabled = enabled;
    }

    /// RFC-R-020 Stage 12: Set AA radius for GPU rounded clips (in logical pixels).
    ///
    /// Value is clamped to [0.25, 4.0] logical pixels to avoid artifacts.
    /// Default is 1.0.
    pub fn set_rounded_clip_aa_radius(&mut self, radius: f32) {
        self.rounded_clip_aa_radius = radius.clamp(0.25, 4.0);
    }

    /// R-010C: Set text gamma for per-channel LCD subpixel rendering.
    ///
    /// Higher values (>1.0) make text appear thicker/bolder.
    /// Lower values (<1.0) make text appear thinner/lighter.
    /// Default is (1.55, 1.75, 1.65) matching Apple's internal LCD gamma weighting.
    pub fn set_text_gamma(&mut self, gamma: f32) {
        // For API compatibility, apply uniform gamma to all channels
        let globals = TextGlobalsUniform {
            gamma_r: gamma,
            gamma_g: gamma,
            gamma_b: gamma,
            _pad: 0.0,
        };
        self.queue
            .write_buffer(&self.text_globals_buffer, 0, bytemuck::bytes_of(&globals));
    }

    /// RFC-HAL-040 Stage 6: Centralized surface reconfiguration.
    ///
    /// Uses the current stored surface_config (which must already have correct
    /// width/height) to configure the surface. This is the ONLY place that
    /// calls `surface.configure()` after construction.
    ///
    /// Called by:
    /// - `resize()` after updating surface_config dimensions
    /// - `render()` on SurfaceError::Lost or SurfaceError::Outdated
    ///
    /// RFC-HAL-040 Stage 7: Only increments pipeline_generation if format changed.
    /// Resize-only reconfigures do NOT invalidate pipelines (format unchanged).
    fn reconfigure_surface(&mut self) {
        self.surface.configure(&self.device, &self.surface_config);
        // RFC-HAL-040 Stage 7: Only invalidate pipelines if format actually changed
        // (happens on monitor switch or color space change, NOT on resize)
        if self.surface_config.format != self.last_surface_format {
            self.pipeline_generation += 1;
        }
    }

    /// RFC-HAL-040 Stage 7: Central pipeline/bind group validation.
    ///
    /// Checks if any GPU resource has changed in a way that requires pipeline
    /// or bind group rebuilding. If `pipeline_generation` has advanced since
    /// last validation, rebuilds all affected resources.
    ///
    /// This method is:
    /// - **Always cheap**: returns immediately if nothing changed
    /// - **Always correct**: rebuilds everything needed
    /// - **Idempotent**: safe to call multiple times
    ///
    /// Called once per frame at the start of `render()`, before encoding passes.
    fn validate_pipelines(&mut self) {
        if self.last_validated_pipeline_generation == self.pipeline_generation {
            return; // Everything up to date
        }

        // Rebuild rect pipeline with current surface format
        let (rect_pipeline, rect_globals_layout, rect_rounded_clip_layout) =
            Self::create_rect_pipeline(&self.device, self.surface_config.format);
        self.rect_pipeline = rect_pipeline;
        self.rect_globals_layout = rect_globals_layout;

        // RFC-R-020 Stage 4: Recreate rect bind groups with new layouts
        self.rect_globals_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Rect Globals Bind Group"),
            layout: &self.rect_globals_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: self.rect_globals_buffer.as_entire_binding(),
            }],
        });

        // RFC-R-020 Stage 14: Bind only one uniform-sized window for dynamic offset
        self.rounded_clip_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Rounded Clip Bind Group"),
            layout: &rect_rounded_clip_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &self.rounded_clip_buffer,
                    offset: 0,
                    size: Some(
                        std::num::NonZeroU64::new(std::mem::size_of::<RoundedClipUniform>() as u64)
                            .unwrap(),
                    ),
                }),
            }],
        });

        // Rebuild text pipeline with current surface format
        self.text_pipeline = create_text_pipeline(&self.device, self.surface_config.format);

        // RFC-HAL-064 Phase 5: Recreate BG texture if surface format changed
        // Background texture must match swapchain format for correct sampling
        let (new_bg_tex, new_bg_view) = Self::create_bg_texture(
            &self.device,
            self.surface_config.width,
            self.surface_config.height,
            self.surface_config.format,
        );
        self.text_bg_texture = new_bg_tex;
        self.text_bg_view = new_bg_view;

        // RFC-HAL-064 Phase 5: Rebuild text bind group with all 5 bindings
        // (atlas_tex, atlas_sampler, bg_tex, bg_sampler, text_globals)
        self.text_bind_group = Self::create_text_bind_group(
            &self.device,
            &self.text_pipeline.bind_group_layout,
            &self.glyph_atlas,
            &self.text_bg_view,
            &self.text_bg_sampler,
            &self.text_globals_buffer,
        );

        // Update tracking
        self.last_surface_format = self.surface_config.format;
        self.last_validated_pipeline_generation = self.pipeline_generation;
    }

    /// Set window focus state. When unfocused, render() returns early to avoid
    /// macOS/Metal blocking for 1 second on get_current_texture().
    pub fn set_focused(&mut self, focused: bool) {
        self.window_focused = focused;
    }

    /// Returns whether the window is currently focused.
    pub fn is_focused(&self) -> bool {
        self.window_focused
    }

    // ========================================================================
    // RFC-HAL-084: Build Phase — Scene to DrawPlan
    // ========================================================================

    /// RFC-HAL-084: Build a DrawPlan from a SceneGraph.
    ///
    /// This method consumes the scene and produces all CPU-only data needed for rendering.
    /// After this call, render() can proceed without any SceneGraph access.
    ///
    /// # Build Phase Operations
    ///
    /// 1. Flatten scene via Batcher (produces primitives)
    /// 2. Build batches (groups primitives by render state)
    /// 3. Collect text quads (using glyph atlas)
    /// 4. Package everything into DrawPlan
    ///
    /// # INV-RG-002 Compliance
    ///
    /// This is the ONLY place where SceneGraph is consumed.
    /// RenderGraph and render() never see SceneGraph directly.
    pub fn build_draw_plan(&mut self, scene: &SceneGraph) -> crate::renderer::DrawPlan {
        use crate::renderer::DrawPlan;

        // RFC-HAL-027: Flatten scene and build batches
        self.batcher.begin_frame();
        self.batcher.flatten_scene(&scene.root);
        let frame_batches = self.batcher.build_batches();

        // Collect primitives from batcher
        let primitives = self.batcher.primitives().to_vec();

        // Collect text quads from text primitives
        // RFC-R-020: Start with None clip (full viewport)
        // RFC-HAL-086 Stage 7: Start with (0,0) scroll offset
        let mut text_quads: Vec<TextQuad> = Vec::new();
        for node in &scene.root {
            self.collect_text_quads(node, &mut text_quads, None, (0.0, 0.0));
        }

        DrawPlan {
            primitives,
            text_quads,
            path_draws: frame_batches.paths.clone(),
            path_clips: frame_batches.path_clips.clone(),
            batches: frame_batches.batches.clone(),
            total_vertices: frame_batches.total_vertices,
            total_indices: frame_batches.total_indices,
            clear_color: scene.clear_color,
        }
    }

    /// RFC-HAL-084: Render a frame and return the command buffer for platform submission.
    ///
    /// # Arguments
    ///
    /// * `draw_plan` - The DrawPlan produced by `build_draw_plan()`.
    ///
    /// # Returns
    ///
    /// - `Ok(Some(RenderOutput))` - Frame rendered, ready for submission
    /// - `Ok(None)` - Frame skipped (unfocused, timeout, surface error handled)
    /// - `Err(SurfaceError)` - Fatal error (OutOfMemory)
    ///
    /// # INV-RG-002 Compliance
    ///
    /// This method does NOT access SceneGraph or SceneCache.
    /// All scene data is consumed upstream via `build_draw_plan()`.
    ///
    /// # INV-RG-013 Compliance
    ///
    /// This method does NOT call queue.submit() or surface.present().
    /// The caller must use the returned RenderOutput to:
    /// 1. Call queue.submit() with the command buffer
    /// 2. Call surface_output.present()
    /// 3. Call renderer.advance_frame() to update epoch
    pub fn render(
        &mut self,
        draw_plan: &crate::renderer::DrawPlan,
    ) -> Result<Option<RenderOutput>, wgpu::SurfaceError> {
        // Skip rendering when unfocused to avoid macOS 1-second throttle
        if !self.window_focused {
            return Ok(None);
        }

        #[cfg(debug_assertions)]
        self.rasterization_count.set(0);

        // RFC-HAL-040 Stage 6: Consistent SurfaceError handling
        // - Lost/Outdated: reconfigure surface and skip frame (no panic)
        // - Timeout: skip frame without reconfigure
        // - OutOfMemory: propagate as hard error
        let surface_output = match self.surface.get_current_texture() {
            Ok(output) => output,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.reconfigure_surface();
                return Ok(None);
            }
            Err(wgpu::SurfaceError::Timeout) => {
                return Ok(None);
            }
            Err(e @ wgpu::SurfaceError::OutOfMemory) => {
                return Err(e);
            }
            // Handle any future SurfaceError variants by propagating
            #[allow(unreachable_patterns)]
            Err(e) => {
                return Err(e);
            }
        };

        // RFC-HAL-040 Stage 7: Validate pipelines before encoding passes.
        // This rebuilds pipelines/bind groups if surface format or atlas changed.
        self.validate_pipelines();

        // RFC-R-020 Stage 4+10+12: Upload rect globals uniform
        let rect_globals = RectGlobalsUniform {
            viewport_size: [self.physical_width as f32, self.physical_height as f32],
            scale_factor: self.scale_factor,
            rounded_clip_enabled: if self.gpu_rounded_clips_enabled {
                1.0
            } else {
                0.0
            },
            rounded_clip_aa_radius: self.rounded_clip_aa_radius,
            _padding: 0.0,
        };
        self.queue.write_buffer(
            &self.rect_globals_buffer,
            0,
            bytemuck::bytes_of(&rect_globals),
        );

        let view = surface_output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render Encoder"),
            });

        // RFC-HAL-084: DrawPlan already contains batches and primitives from build_draw_plan()
        // No scene traversal happens here - all scene consumption is upstream.

        // DEBUG: Log batch order stability - must be identical frame-to-frame
        #[cfg(debug_assertions)]
        {
            use std::sync::atomic::{AtomicU64, Ordering};
            static BATCH_LOG: AtomicU64 = AtomicU64::new(0);
            let log_count = BATCH_LOG.fetch_add(1, Ordering::Relaxed) + 1;
            if log_count <= 5 {
                eprintln!(
                    "[BATCH-ORDER] Frame {} epoch {}: {} batches",
                    log_count,
                    self.frame_epoch.0,
                    draw_plan.batches.len()
                );
                for (i, b) in draw_plan.batches.iter().enumerate() {
                    eprintln!(
                        "  [{}] pipeline={:?} z={} clip_hash={} idx={}..{}",
                        i,
                        b.key.pipeline,
                        b.key.z_layer,
                        b.clip_state.hash,
                        b.index_range.start,
                        b.index_range.start + b.index_range.count
                    );
                }
            }
        }

        // Build vertex/index buffers from flattened primitives in DrawPlan
        let (mut vertices, indices) = self.build_buffers_from_primitives(draw_plan);

        // DEBUG: Apply per-batch tint to vertex colors for state mismatch detection
        // Tint encodes: batch_idx parity (R), pipeline (G), clip_hash bits (B)
        #[cfg(debug_assertions)]
        {
            let vertex_count = vertices.len();
            for (batch_idx, batch) in draw_plan.batches.iter().enumerate() {
                if batch.key.pipeline != PipelineId::Rect {
                    continue; // Only tint rect batches
                }
                let vertex_start = batch.vertex_range.start as usize;
                let vertex_end = ((batch.vertex_range.start + batch.vertex_range.count) as usize)
                    .min(vertex_count);

                // Encode debug info into tint:
                // - R: batch_idx parity (even=1.0, odd=0.85)
                // - G: always 0.9 for rect pipeline
                // - B: clip_hash low 2 bits (0=1.0, 1=0.95, 2=0.90, 3=0.85)
                let r_tint = if batch_idx % 2 == 0 { 1.0f32 } else { 0.85f32 };
                let g_tint = 0.9f32; // rect pipeline marker
                let b_tint = match batch.clip_state.hash & 0x3 {
                    0 => 1.0f32,
                    1 => 0.95f32,
                    2 => 0.90f32,
                    _ => 0.85f32,
                };

                for v in vertices[vertex_start..vertex_end].iter_mut() {
                    v.color[0] *= r_tint;
                    v.color[1] *= g_tint;
                    v.color[2] *= b_tint;
                    // Preserve alpha
                }
            }
        }

        // RFC-HAL-084: Create a temporary FrameBatches for compatibility with existing update logic
        let frame_batches = FrameBatches {
            batches: draw_plan.batches.clone(),
            total_vertices: draw_plan.total_vertices,
            total_indices: draw_plan.total_indices,
            paths: draw_plan.path_draws.clone(),
            path_clips: draw_plan.path_clips.clone(),
        };

        // RFC-HAL-039: update GPU buffers using last frame layout.
        let update = self.build_gpu_update(self.last_batches.as_ref(), &frame_batches, vertices, indices);
        self.apply_gpu_update(update);

        // RFC-HAL-084: Text quads come from DrawPlan (already collected in build_draw_plan)
        let text_quads = &draw_plan.text_quads;

        // Build text vertex/index buffers
        let (text_vertices, text_indices) = self.build_text_buffers(text_quads);
        self.update_text_gpu_buffers(&text_vertices, &text_indices);

        // RFC-HAL-040 Stage 5: Touch atlas texture if text is being drawn this frame.
        // This updates epoch_last_used for lifetime tracking.
        if !text_quads.is_empty() {
            let atlas_texture_id = self.glyph_atlas.texture_id;
            self.gpu_arena.touch(atlas_texture_id, self.frame_epoch);
        }

        // RFC-R-004: Upload path uniforms and build GPU batch from frame
        self.upload_path_globals();
        self.upload_path_clips(&frame_batches);
        self.build_path_batch_from_frame(&frame_batches);
        self.path_renderer.prepare_frame(&self.device, &self.queue);

        // RFC-R-020 Stage 14: Prepare rounded clips ring buffer for dynamic binding
        let rounded_clip_offsets = self.prepare_rounded_clips(&frame_batches);

        // DEBUG: Per-draw buffer test - create fresh buffer+bind_group per rect batch
        // This tests whether shared GPU state is causing flicker
        let rect_globals_data = RectGlobalsUniform {
            viewport_size: [self.physical_width as f32, self.physical_height as f32],
            scale_factor: self.scale_factor,
            rounded_clip_enabled: if self.gpu_rounded_clips_enabled {
                1.0
            } else {
                0.0
            },
            rounded_clip_aa_radius: self.rounded_clip_aa_radius,
            _padding: 0.0,
        };
        let per_batch_globals: Vec<(wgpu::Buffer, wgpu::BindGroup)> = frame_batches
            .batches
            .iter()
            .filter(|b| b.key.pipeline == PipelineId::Rect)
            .enumerate()
            .map(|(i, _batch)| {
                let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("Per-Draw Rect Globals {}", i)),
                    size: std::mem::size_of::<RectGlobalsUniform>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.queue
                    .write_buffer(&buffer, 0, bytemuck::bytes_of(&rect_globals_data));
                let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("Per-Draw Rect Globals BG {}", i)),
                    layout: &self.rect_globals_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    }],
                });
                (buffer, bind_group)
            })
            .collect();

        // ====================================================================
        // RFC-HAL-064 Phase 5: Background Prepass
        //
        // Render ALL non-text batches to the background texture.
        // This texture is sampled by the text shader for LCD-AA compositing.
        // ====================================================================

        // RFC-HAL-084: Clear color comes from DrawPlan
        let clear_color = wgpu::Color {
            r: draw_plan.clear_color.r as f64,
            g: draw_plan.clear_color.g as f64,
            b: draw_plan.clear_color.b as f64,
            a: draw_plan.clear_color.a as f64,
        };

        // DEBUG: Log surface format and clear color for alpha probe
        #[cfg(debug_assertions)]
        {
            use std::sync::atomic::{AtomicU64, Ordering};
            static FRAME_LOG: AtomicU64 = AtomicU64::new(0);
            let count = FRAME_LOG.fetch_add(1, Ordering::Relaxed) + 1;
            if count == 1 {
                tracing::info!(
                    "[ALPHA-PROBE] surface_format={:?} clear_color=({:.4},{:.4},{:.4},{:.4})",
                    self.surface_config.format,
                    draw_plan.clear_color.r,
                    draw_plan.clear_color.g,
                    draw_plan.clear_color.b,
                    draw_plan.clear_color.a
                );
            }
        }

        {
            let mut bg_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Background Prepass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.text_bg_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // Use theme-driven clear color (formerly hardcoded BLACK)
                        load: wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            // Render ALL non-text pipelines to background texture
            // This includes: Rect, Line, Image, Shape, Path
            if let (Some(vb), Some(ib)) = (&self.vertex_buffer, &self.index_buffer) {
                bg_pass.set_pipeline(&self.rect_pipeline);
                bg_pass.set_vertex_buffer(0, vb.slice(..));
                bg_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);

                // DEBUG: Per-draw buffer test - track rect batch index for per-batch bind group
                let mut rect_batch_idx = 0usize;

                for batch in frame_batches.batches.iter() {
                    // Skip text batches - background prepass is for non-text only
                    if batch.key.pipeline == PipelineId::Text {
                        continue;
                    }

                    // Only render rect pipeline for now (others have their own pipelines)
                    if batch.key.pipeline != PipelineId::Rect {
                        continue;
                    }

                    // DEBUG: Per-draw buffer test - bind fresh buffer for each draw
                    // DEBUG ASSERT: rect_batch_idx must be valid in per_batch_globals (bg prepass)
                    #[cfg(debug_assertions)]
                    debug_assert!(
                        rect_batch_idx < per_batch_globals.len(),
                        "DEBUG [bg_pass]: rect_batch_idx ({}) >= per_batch_globals.len() ({}) - bind group mismatch!",
                        rect_batch_idx,
                        per_batch_globals.len()
                    );
                    if let Some((_buf, bg)) = per_batch_globals.get(rect_batch_idx) {
                        bg_pass.set_bind_group(0, bg, &[]);
                    }
                    rect_batch_idx += 1;

                    // RFC-R-020 Stage 14: Use dynamic offset to bind per-batch clip
                    let clip_offset = rounded_clip_offsets
                        .get(&batch.clip_state.hash)
                        .copied()
                        .unwrap_or(0); // Fallback to "no clip" entry at offset 0

                    // DEBUG ASSERT: clip_offset must be in rounded_clip_offsets (bg prepass)
                    #[cfg(debug_assertions)]
                    debug_assert!(
                        rounded_clip_offsets.get(&batch.clip_state.hash).is_some(),
                        "DEBUG [bg_pass]: clip_state.hash ({}) not in rounded_clip_offsets!",
                        batch.clip_state.hash
                    );

                    bg_pass.set_bind_group(1, &self.rounded_clip_bind_group, &[clip_offset]);

                    let clip_ref = if batch.clip_state.is_none() {
                        None
                    } else {
                        Some(&batch.clip_state.rect)
                    };
                    let (sx, sy, sw, sh) = self.clip_rect_to_scissor(clip_ref);
                    bg_pass.set_scissor_rect(sx, sy, sw, sh);

                    let start = batch.index_range.start;
                    let end = batch.index_range.end();
                    bg_pass.draw_indexed(start..end, 0, 0..1);
                }
            }

            // Render path draws to background texture
            bg_pass.set_scissor_rect(0, 0, self.physical_width, self.physical_height);
            self.path_renderer.encode_draws(
                &mut bg_pass,
                &self.path_globals_bind_group,
                &self.path_clips_bind_group,
            );
        }

        // ====================================================================
        // RFC-HAL-064 Phase 5: Main Pass (to swapchain)
        //
        // 1. Render all non-text batches to swapchain
        // 2. Render text using background texture for LCD-AA compositing
        // ====================================================================
        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Main Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // Use theme-driven clear color (formerly hardcoded BLACK)
                        load: wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            // ================================================================
            // RFC-R-001 Stage 3: Canonical Scissor Path
            //
            // All GPU scissor state for primitives is driven solely by:
            // - DrawBatch.clip_state (for batched primitives)
            // - TextQuad.clip_rect (for text rendering)
            //
            // Both paths convert to scissor via clip_rect_to_scissor().
            // No other scissor manipulation is permitted.
            // ================================================================

            // ================================================================
            // RFC-R-002 Stage 3: Renderer-Side Z-Group Enforcement
            //
            // The renderer trusts that batches arrive ALREADY SORTED by
            // DrawBatchKey (z_layer first). No sorting or reordering here.
            // Batches are drawn in exact iteration order.
            //
            // Z-group barrier: when z_layer changes, it's a hard boundary.
            // Never merge across z_layer boundaries.
            // ================================================================

            // RFC-HAL-027 + RFC-HAL-039: Render batches using persistent buffers
            if let (Some(vb), Some(ib)) = (&self.vertex_buffer, &self.index_buffer) {
                render_pass.set_pipeline(&self.rect_pipeline);
                render_pass.set_vertex_buffer(0, vb.slice(..));
                render_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);

                // DEBUG: Per-draw buffer test - track rect batch index for per-batch bind group
                let mut rect_batch_idx = 0usize;

                for (batch_idx, batch) in frame_batches.batches.iter().enumerate() {
                    // RFC-R-002 Stage 3: Verify batch ordering invariant
                    #[cfg(debug_assertions)]
                    if batch_idx > 0 {
                        let prev_batch = &frame_batches.batches[batch_idx - 1];
                        debug_assert!(
                            prev_batch.key <= batch.key,
                            "RFC-R-002: Renderer batch order violated - batch[{}].key > batch[{}].key",
                            batch_idx - 1,
                            batch_idx
                        );
                    }
                    // Only render rect pipeline batches (text handled separately)
                    if batch.key.pipeline != PipelineId::Rect {
                        continue;
                    }

                    // DEBUG: Per-draw buffer test - bind fresh buffer for each draw
                    // DEBUG ASSERT: rect_batch_idx must be valid in per_batch_globals
                    #[cfg(debug_assertions)]
                    debug_assert!(
                        rect_batch_idx < per_batch_globals.len(),
                        "DEBUG: rect_batch_idx ({}) >= per_batch_globals.len() ({}) - bind group mismatch!",
                        rect_batch_idx,
                        per_batch_globals.len()
                    );
                    if let Some((_buf, bg)) = per_batch_globals.get(rect_batch_idx) {
                        render_pass.set_bind_group(0, bg, &[]);
                    }
                    rect_batch_idx += 1;

                    // RFC-R-001 Stage 3: Debug assertion - ClipState/hash must match
                    #[cfg(debug_assertions)]
                    debug_assert_eq!(
                        batch.clip_state.hash, batch.key.clip_hash,
                        "RFC-R-001: batch ClipState hash ({}) != key.clip_hash ({})",
                        batch.clip_state.hash, batch.key.clip_hash
                    );

                    // RFC-R-020 Stage 14: Use dynamic offset to bind per-batch clip
                    let clip_offset = rounded_clip_offsets
                        .get(&batch.clip_state.hash)
                        .copied()
                        .unwrap_or(0); // Fallback to "no clip" entry at offset 0

                    // DEBUG ASSERT: clip_offset must match rounded_clip_offsets for this hash
                    #[cfg(debug_assertions)]
                    {
                        let expected_offset =
                            rounded_clip_offsets.get(&batch.clip_state.hash).copied();
                        debug_assert!(
                            expected_offset.is_some(),
                            "DEBUG: clip_state.hash ({}) not in rounded_clip_offsets! Batch {} pipeline {:?}",
                            batch.clip_state.hash,
                            batch_idx,
                            batch.key.pipeline
                        );
                    }

                    render_pass.set_bind_group(1, &self.rounded_clip_bind_group, &[clip_offset]);

                    // RFC-R-001 Stage 3: Canonical scissor path for batched primitives
                    let clip_ref = if batch.clip_state.is_none() {
                        None
                    } else {
                        Some(&batch.clip_state.rect)
                    };
                    let (sx, sy, sw, sh) = self.clip_rect_to_scissor(clip_ref);
                    // RFC-HAL-086 Stage 6: Debug logging for scissor application (debug builds only)
                    #[cfg(debug_assertions)]
                    if clip_ref.is_some() {
                        use std::sync::atomic::{AtomicU64, Ordering};
                        static SCISSOR_LOG: AtomicU64 = AtomicU64::new(0);
                        let count = SCISSOR_LOG.fetch_add(1, Ordering::Relaxed) + 1;
                        if count <= 5 {
                            let r = clip_ref.unwrap();
                            eprintln!(
                                "[HAL086-Stage6] Scissor applied: logical=({:.1},{:.1},{:.1},{:.1}) -> physical=({},{},{},{})",
                                r.x, r.y, r.width, r.height, sx, sy, sw, sh
                            );
                        }
                    }
                    render_pass.set_scissor_rect(sx, sy, sw, sh);

                    let start = batch.index_range.start;
                    let end = batch.index_range.end();
                    render_pass.draw_indexed(start..end, 0, 0..1);
                }
            }

            // RFC-R-004: Encode path draws (batch is empty for now - no geometry will be drawn)
            // Reset scissor to full viewport for path rendering
            render_pass.set_scissor_rect(0, 0, self.physical_width, self.physical_height);
            self.path_renderer.encode_draws(
                &mut render_pass,
                &self.path_globals_bind_group,
                &self.path_clips_bind_group,
            );

            // RFC-HAL-064 Phase 5 + RFC-HAL-029 + RFC-R-020: Render text with LCD-AA
            // Text shader samples background texture for per-channel compositing
            // RFC-R-001 Stage 3: Text scissor path uses TextQuad.clip_rect via clip_rect_to_scissor()
            if let (Some(vb), Some(ib)) = (&self.text_vertex_buffer, &self.text_index_buffer) {
                if !text_quads.is_empty() {
                    render_pass.set_pipeline(&self.text_pipeline.pipeline);
                    render_pass.set_bind_group(0, &self.text_bind_group, &[]);
                    render_pass.set_vertex_buffer(0, vb.slice(..));
                    render_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);

                    // RFC-R-001 Stage 3: Debug assertion - total indices must be 6 per quad
                    #[cfg(debug_assertions)]
                    let text_total_indices = text_quads.len() as u32 * 6;

                    // RFC-R-020: Group consecutive quads by clip_rect and render with scissor
                    // Each quad contributes 6 indices (2 triangles)
                    let mut batch_start_quad: usize = 0;
                    let mut current_clip: Option<Option<RectF>> = None;

                    for (quad_idx, quad) in text_quads.iter().enumerate() {
                        let is_last = quad_idx == text_quads.len() - 1;
                        let clip_changed =
                            current_clip.is_some() && current_clip != Some(quad.clip_rect);

                        if clip_changed {
                            // Emit draw call for previous batch
                            let batch_end_quad = quad_idx;
                            let index_start = (batch_start_quad * 6) as u32;
                            let index_end = (batch_end_quad * 6) as u32;

                            // RFC-R-001 Stage 3: Debug assertions for text batch indices
                            #[cfg(debug_assertions)]
                            {
                                debug_assert!(
                                    index_start < index_end,
                                    "RFC-R-020: text batch index_start ({}) must be < index_end ({})",
                                    index_start,
                                    index_end
                                );
                                debug_assert!(
                                    index_end <= text_total_indices,
                                    "RFC-R-020: text batch index_end ({}) exceeds total ({})",
                                    index_end,
                                    text_total_indices
                                );
                            }

                            if index_start < index_end {
                                let prev_clip = current_clip.unwrap();
                                // RFC-R-001 Stage 3: Canonical scissor path for text
                                let (sx, sy, sw, sh) =
                                    self.clip_rect_to_scissor(prev_clip.as_ref());
                                render_pass.set_scissor_rect(sx, sy, sw, sh);
                                render_pass.draw_indexed(index_start..index_end, 0, 0..1);
                            }

                            batch_start_quad = quad_idx;
                        }

                        current_clip = Some(quad.clip_rect);

                        // On last quad, emit final batch
                        if is_last {
                            let index_start = (batch_start_quad * 6) as u32;
                            let index_end = ((quad_idx + 1) * 6) as u32;

                            // RFC-R-001 Stage 3: Debug assertions for final text batch
                            #[cfg(debug_assertions)]
                            {
                                debug_assert!(
                                    index_start < index_end,
                                    "RFC-R-020: final text batch index_start ({}) must be < index_end ({})",
                                    index_start,
                                    index_end
                                );
                                debug_assert!(
                                    index_end <= text_total_indices,
                                    "RFC-R-020: final text batch index_end ({}) exceeds total ({})",
                                    index_end,
                                    text_total_indices
                                );
                            }

                            if index_start < index_end {
                                // RFC-R-001 Stage 3: Canonical scissor path for text
                                let (sx, sy, sw, sh) =
                                    self.clip_rect_to_scissor(quad.clip_rect.as_ref());
                                render_pass.set_scissor_rect(sx, sy, sw, sh);
                                render_pass.draw_indexed(index_start..index_end, 0, 0..1);
                            }
                        }
                    }
                }
            }
        }

        // RFC-HAL-039: remember this frame's batch layout for next diff.
        self.last_batches = Some(frame_batches);

        // RFC-HAL-084: Return command buffer and surface for platform-layer submission
        // INV-RG-013: RenderGraph does not call queue.submit() or surface.present()
        Ok(Some(RenderOutput {
            command_buffer: encoder.finish(),
            surface_output,
        }))
    }

    /// RFC-HAL-084: Advance frame epoch after successful GPU submission.
    ///
    /// This MUST be called by the platform layer after:
    /// 1. queue.submit() with the command buffer
    /// 2. surface_output.present()
    ///
    /// # RFC-HAL-040 Semantics
    ///
    /// - Epoch advances exactly once per successful GPU frame
    /// - Epoch is the canonical source of truth for resource lifetimes
    /// - Metadata GC runs after epoch advancement
    pub fn advance_frame(&mut self) {
        // RFC-HAL-040 Stage 1: Advance epoch exactly once per successful GPU frame.
        self.frame_epoch = self.frame_epoch.next();

        // RFC-HAL-040 Stage 3: Run metadata GC after advancing epoch.
        // Removes metadata entries whose destruction epoch has matured.
        self.gpu_arena.collect_garbage(self.frame_epoch);
    }

    /// RFC-HAL-084: Get access to the GPU queue for platform-layer submission.
    ///
    /// # INV-RG-013 Compliance
    ///
    /// The platform layer needs queue access to call queue.submit().
    /// This is intentionally exposed so submission happens outside the renderer.
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// RFC-HAL-027: Build vertex and index buffers from flattened primitives.
    ///
    /// Uses FrameBatches totals to pre-allocate buffers so geometry layout matches
    /// the batch index ranges exactly. Geometry order strictly follows the
    /// flattened primitive order produced by the batcher.
    ///
    /// # Architectural Constraint (PERMANENT)
    ///
    /// **Rect pipeline must NEVER own shape semantics.**
    ///
    /// The rect pipeline is a dumb, batchable quad renderer. It must NOT:
    /// - Contain SDF math for shape computation
    /// - Have per-primitive masking logic
    /// - Define silhouettes (shape boundaries)
    ///
    /// Shape (silhouette) ownership belongs to:
    /// - Clip/mask system (preferred)
    /// - Path primitive with per-batch scissor
    ///
    /// If you are tempted to add shape semantics to rect vertices or shader,
    /// **STOP**. That path is architecturally invalid. See RFC-R-021.
    fn build_buffers_from_primitives(
        &self,
        draw_plan: &crate::renderer::DrawPlan,
    ) -> (Vec<RectVertex>, Vec<u16>) {
        let mut vertices = Vec::with_capacity(draw_plan.total_vertices as usize);
        let mut indices = Vec::with_capacity(draw_plan.total_indices as usize);

        for (prim_idx, prim) in draw_plan.primitives.iter().enumerate() {
            // Debug invariant: capture counts before emission
            #[cfg(debug_assertions)]
            let (v_before, i_before) = (vertices.len() as u32, indices.len() as u32);
            #[cfg(debug_assertions)]
            let (expected_v, expected_i) = primitive_vertex_index_count(&prim.data);

            match &prim.data {
                PrimitiveData::Rect { rect, color } => {
                    self.add_rect(rect, color, &mut vertices, &mut indices);
                }
                PrimitiveData::BorderRect {
                    rect,
                    fill_color,
                    border_color,
                    border_width,
                    radius: _,
                } => {
                    // Draw fill first
                    self.add_rect(rect, fill_color, &mut vertices, &mut indices);
                    // Draw border as 4 rectangles (inside stroke)
                    let bw = *border_width;
                    if bw > 0.0 {
                        // Top border
                        let top = RectF::new(rect.x, rect.y, rect.width, bw);
                        self.add_rect(&top, border_color, &mut vertices, &mut indices);
                        // Bottom border
                        let bottom = RectF::new(rect.x, rect.y + rect.height - bw, rect.width, bw);
                        self.add_rect(&bottom, border_color, &mut vertices, &mut indices);
                        // Left border
                        let left = RectF::new(rect.x, rect.y + bw, bw, rect.height - 2.0 * bw);
                        self.add_rect(&left, border_color, &mut vertices, &mut indices);
                        // Right border
                        let right = RectF::new(
                            rect.x + rect.width - bw,
                            rect.y + bw,
                            bw,
                            rect.height - 2.0 * bw,
                        );
                        self.add_rect(&right, border_color, &mut vertices, &mut indices);
                    }
                }
                PrimitiveData::RoundedRect { rect, color, .. } => {
                    // DEPRECATED: This branch is dead code.
                    // RoundedRect now routes through path pipeline (add_rounded_rect -> add_path).
                    // Kept for enum exhaustiveness; fallback renders as plain rect.
                    self.add_rect(rect, color, &mut vertices, &mut indices);
                }
                PrimitiveData::Text { .. } => {
                    // Text is handled by NativeFontBackend via collect_text_quads.
                }
                PrimitiveData::Image { .. } => {
                    // Image rendering will be wired once image pipelines land.
                }
                // RFC-R-003: Shape primitives (Stage 1 - no rendering yet)
                PrimitiveData::Circle { .. } => {
                    // TODO (Stage 2+): SDF-based circle rendering
                }
                PrimitiveData::Ellipse { .. } => {
                    // TODO (Stage 2+): SDF-based ellipse rendering
                }
                PrimitiveData::Line { .. } => {
                    // TODO (Stage 2+): Line segment rendering
                }
                PrimitiveData::Polyline { .. } => {
                    // TODO (Stage 2+): Polyline rendering
                }
            }

            // Debug invariant: verify counts after emission
            #[cfg(debug_assertions)]
            {
                let actual_v = vertices.len() as u32 - v_before;
                let actual_i = indices.len() as u32 - i_before;
                if (actual_v, actual_i) != (expected_v, expected_i) {
                    panic!(
                        "PRIMITIVE COUNT MISMATCH at index {}!\n\
                         Primitive: {:?}\n\
                         Order key: {}\n\
                         Expected: ({} vertices, {} indices)\n\
                         Actual: ({} vertices, {} indices)\n\
                         This causes GPU buffer corruption!",
                        prim_idx,
                        std::mem::discriminant(&prim.data),
                        prim.order_key,
                        expected_v,
                        expected_i,
                        actual_v,
                        actual_i
                    );
                }
            }
        }

        (vertices, indices)
    }

    /// RFC-R-001 Stage 3: Canonical scissor conversion helper.
    ///
    /// This is the **only** function that converts clip rects to GPU scissor values.
    /// All scissor state in the renderer must flow through this function.
    ///
    /// ## Behavior
    ///
    /// - `None` → full viewport scissor `(0, 0, physical_width, physical_height)`
    /// - `Some(rect)` → logical rect clamped to viewport, converted to physical pixels
    ///
    /// ## Clamping Rules
    ///
    /// - Negative x/y clamped to 0
    /// - Zero/negative width/height clamped to 0 (minimum 1 for GPU)
    /// - Values exceeding viewport clamped to viewport bounds
    ///
    /// ## Debug Assertions
    ///
    /// - Input rect must have finite values (no NaN/inf)
    /// - Output scissor must be within physical viewport bounds
    fn clip_rect_to_scissor(&self, clip: Option<&RectF>) -> (u32, u32, u32, u32) {
        match clip {
            Some(rect) => {
                // RFC-R-001 Stage 3: Debug - input must be finite
                #[cfg(debug_assertions)]
                {
                    debug_assert!(
                        rect.x.is_finite() && rect.y.is_finite(),
                        "RFC-R-001: scissor input position must be finite, got ({}, {})",
                        rect.x,
                        rect.y
                    );
                    debug_assert!(
                        rect.width.is_finite() && rect.height.is_finite(),
                        "RFC-R-001: scissor input size must be finite, got ({}, {})",
                        rect.width,
                        rect.height
                    );
                }

                // Clamp in logical space first
                let logical_x = rect.x.max(0.0);
                let logical_y = rect.y.max(0.0);
                let max_logical_w = (self.width as f32 - logical_x).max(0.0);
                let max_logical_h = (self.height as f32 - logical_y).max(0.0);
                let logical_w = rect.width.max(0.0).min(max_logical_w);
                let logical_h = rect.height.max(0.0).min(max_logical_h);

                // Convert to physical pixels for GPU
                let sx = (logical_x * self.scale_factor).round().max(0.0) as u32;
                let sy = (logical_y * self.scale_factor).round().max(0.0) as u32;
                let sw = (logical_w * self.scale_factor).round().max(1.0) as u32;
                let sh = (logical_h * self.scale_factor).round().max(1.0) as u32;

                // ================================================================
                // CRITICAL: Final GPU scissor bounds enforcement.
                //
                // wgpu REQUIRES scissor rect to be FULLY CONTAINED in render target.
                // It does NOT clamp - it ERRORS. This is a hard GPU validation rule.
                //
                // Post-42F Invariant: Clip Rect Validity
                // Any scissor rect passed to the GPU MUST satisfy:
                //   x + w <= render_target_width
                //   y + h <= render_target_height
                // ================================================================

                // Clamp position to valid range (leave room for at least 1px size)
                let sx = sx.min(self.physical_width.saturating_sub(1));
                let sy = sy.min(self.physical_height.saturating_sub(1));

                // Clamp size to fit within render target from the clamped position
                let max_sw = self.physical_width.saturating_sub(sx);
                let max_sh = self.physical_height.saturating_sub(sy);
                let sw = sw.min(max_sw).max(1);
                let sh = sh.min(max_sh).max(1);

                // Debug assertion: verify we did the math right
                #[cfg(debug_assertions)]
                {
                    debug_assert!(
                        sx + sw <= self.physical_width && sy + sh <= self.physical_height,
                        "RFC-R-001: scissor rect ({}, {}, {}, {}) exceeds physical bounds ({}, {})",
                        sx,
                        sy,
                        sw,
                        sh,
                        self.physical_width,
                        self.physical_height
                    );
                }

                (sx, sy, sw, sh)
            }
            None => (0, 0, self.physical_width, self.physical_height),
        }
    }

    /// RFC-HAL-039: Decide whether we can reuse GPU buffers or must rebuild.
    ///
    /// Strategy v1 ("full_overwrite_same_layout"):
    /// - If there is no previous frame: FullRebuild.
    /// - If batch count or any batch key differs: FullRebuild.
    /// - If vertex/index counts per batch differ: FullRebuild.
    /// - Otherwise: OverwriteRange starting at 0.
    fn build_gpu_update(
        &self,
        prev: Option<&FrameBatches>,
        curr: &FrameBatches,
        vertices: Vec<RectVertex>,
        indices: Vec<u16>,
    ) -> GpuUpdate {
        // No previous layout: full rebuild.
        let Some(prev_batches) = prev else {
            return GpuUpdate::FullRebuild { vertices, indices };
        };

        // Quick structural checks.
        if prev_batches.batches.len() != curr.batches.len() {
            return GpuUpdate::FullRebuild { vertices, indices };
        }

        if prev_batches.total_vertices != curr.total_vertices
            || prev_batches.total_indices != curr.total_indices
        {
            return GpuUpdate::FullRebuild { vertices, indices };
        }

        // Per-batch compatibility.
        for (prev_batch, curr_batch) in prev_batches.batches.iter().zip(curr.batches.iter()) {
            // Batch key must be identical.
            if prev_batch.key != curr_batch.key {
                return GpuUpdate::FullRebuild { vertices, indices };
            }

            // Geometry span must match.
            if prev_batch.vertex_range.count != curr_batch.vertex_range.count
                || prev_batch.index_range.count != curr_batch.index_range.count
            {
                return GpuUpdate::FullRebuild { vertices, indices };
            }
        }

        // Layout is identical: we can reuse buffers and overwrite in-place.
        GpuUpdate::OverwriteRange {
            vertex_offset: 0,
            vertices,
            index_offset: 0,
            indices,
        }
    }

    /// RFC-HAL-039: Apply a GPU update to persistent buffers.
    ///
    /// - FullRebuild: (re)allocate buffers sized exactly to the data.
    /// - OverwriteRange: write into existing buffers via queue.write_buffer.
    fn apply_gpu_update(&mut self, update: GpuUpdate) {
        match update {
            GpuUpdate::FullRebuild { vertices, indices } => {
                let vertex_count = vertices.len() as u32;
                let index_count = indices.len() as u32;

                // If there is nothing to draw, drop buffers and return.
                if vertex_count == 0 || index_count == 0 {
                    self.vertex_buffer = None;
                    self.index_buffer = None;
                    self.vertex_capacity = 0;
                    self.index_capacity = 0;
                    return;
                }

                let vertex_size = std::mem::size_of::<RectVertex>() as u64;
                let index_size = std::mem::size_of::<u16>() as u64;

                let vertex_buffer_size = vertex_size * vertex_count as u64;
                let index_buffer_size = index_size * index_count as u64;

                self.vertex_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Batched Rect Vertex Buffer"),
                    size: vertex_buffer_size,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));

                self.index_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Batched Rect Index Buffer"),
                    size: index_buffer_size,
                    usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));

                if let Some(ref vb) = self.vertex_buffer {
                    self.queue
                        .write_buffer(vb, 0, bytemuck::cast_slice(&vertices));
                }
                if let Some(ref ib) = self.index_buffer {
                    self.queue
                        .write_buffer(ib, 0, bytemuck::cast_slice(&indices));
                }

                self.vertex_capacity = vertex_count;
                self.index_capacity = index_count;
            }

            GpuUpdate::OverwriteRange {
                vertex_offset,
                vertices,
                index_offset,
                indices,
            } => {
                // If there are no buffers yet or capacity is insufficient, fall back.
                let vertex_count = vertices.len() as u32;
                let index_count = indices.len() as u32;

                let need_vertex = vertex_offset + vertex_count;
                let need_index = index_offset + index_count;

                let can_reuse = matches!(
                    (&self.vertex_buffer, &self.index_buffer),
                    (Some(_), Some(_))
                ) && need_vertex <= self.vertex_capacity
                    && need_index <= self.index_capacity;

                if !can_reuse {
                    // Fallback: treat as full rebuild.
                    return self.apply_gpu_update(GpuUpdate::FullRebuild { vertices, indices });
                }

                if let Some(ref vb) = self.vertex_buffer {
                    let byte_offset =
                        vertex_offset as u64 * std::mem::size_of::<RectVertex>() as u64;
                    self.queue
                        .write_buffer(vb, byte_offset, bytemuck::cast_slice(&vertices));
                }

                if let Some(ref ib) = self.index_buffer {
                    let byte_offset = index_offset as u64 * std::mem::size_of::<u16>() as u64;
                    self.queue
                        .write_buffer(ib, byte_offset, bytemuck::cast_slice(&indices));
                }
            }
        }
    }

    /// RFC-HAL-029 + RFC-R-020: Collect text nodes and convert them to text quads using the glyph atlas.
    ///
    /// RFC-R-020: Now tracks effective clip rect (Option<RectF>) for each text quad,
    /// enabling unified scissor-based clipping consistent with other primitives.
    ///
    /// RFC-HAL-086 Stage 7: Also tracks cumulative scroll offset to apply to text positions.
    fn collect_text_quads(
        &mut self,
        node: &SceneNode,
        text_quads: &mut Vec<TextQuad>,
        current_clip: Option<RectF>,
        scroll_offset: (f32, f32),
    ) {
        match node {
            SceneNode::Text(text_node) => {
                // RFC-HAL-086 Stage 7: Apply scroll offset to text position (content shifts by -offset)
                let scrolled_x = text_node.position.x - scroll_offset.0;
                let scrolled_y = text_node.position.y - scroll_offset.1;

                // PHASE 1: Shape text using TextShaper (rustybuzz)
                // Shape via TextShaper - returns GlyphRun and Vec<GlyphKey>
                let (glyph_run, glyph_keys) = self
                    .text_engine
                    .shape_with_keys(&text_node.text, text_node.font_size);

                // Get font metrics for baseline calculation
                let metrics = self
                    .text_engine
                    .backend_mut()
                    .font_metrics(text_node.font_size, self.scale_factor);

                // RFC-066 Fix: single-snap model - snap origin ONCE here
                let origin_phys_x = (scrolled_x * self.scale_factor).floor();
                let origin_phys_y = (scrolled_y * self.scale_factor).floor();

                // TEMPORARY LOGGING: Trace Y input (remove after investigation)
                {
                    use std::sync::atomic::{AtomicU64, Ordering};
                    static LOG_COUNT: AtomicU64 = AtomicU64::new(0);
                    let count = LOG_COUNT.fetch_add(1, Ordering::Relaxed);
                    if count < 5 {
                        eprintln!(
                            "[RENDERER Y INPUT] text='{}', input_y={:.2} (logical), origin_phys_y={:.2} (physical), scale={:.2}, font_size={:.1}, metrics.ascent={:.2}",
                            &text_node.text[..text_node.text.len().min(20)],
                            scrolled_y,
                            origin_phys_y,
                            self.scale_factor,
                            text_node.font_size,
                            metrics.ascent
                        );
                    }
                }

                // RFC-HAL-066: Build quad params once per text node
                let quad_params = GlyphToQuadParams {
                    origin_phys_x,
                    origin_phys_y,
                    metrics,
                    scale_factor: self.scale_factor,
                    color: text_node.color,
                };

                // RFC-EXIT-A1: Emit background quads BEFORE glyphs
                // Background spans are rendered as solid color quads (downsample_u = -1.0)
                // COORDINATE FIX: TextQuad.pos expects LOGICAL coordinates (scaled in build_text_buffers)
                for bg in &text_node.backgrounds {
                    text_quads.push(TextQuad {
                        pos: RectF::new(
                            scrolled_x + bg.x_offset,
                            scrolled_y + bg.y_offset,
                            bg.width,
                            bg.height,
                        ),
                        uv: RectF::new(0.0, 0.0, 0.0, 0.0), // Unused in solid color mode
                        color: bg.color,
                        clip_rect: current_clip,
                        downsample_u: -1.0, // Signal solid color mode to shader
                    });
                }

                // PHASE 2: Process each glyph (rasterize if needed, build quads)
                for (glyph, key) in glyph_run.glyphs.iter().zip(glyph_keys.iter()) {
                    /*
                    // Check atlas cache first
                    #[cfg(debug_assertions)]
                    {
                        let atlas_hit = self.glyph_atlas.get(key).is_some();
                        println!(
                            "ATLAS: lookup glyph_id={} font_id={} -> hit={}",
                            key.glyph_id, key.font_id, atlas_hit
                        );
                    }
                     */

                    let atlas_entry = if let Some(entry) = self.glyph_atlas.get(key) {
                        entry
                    } else {
                        // Rasterize glyph via backend
                        #[cfg(debug_assertions)]
                        println!(
                            "RASTER: glyph_id={} font_id={} -> rasterizing",
                            key.glyph_id, key.font_id
                        );

                        if let Some(bitmap) = self
                            .text_engine
                            .backend_mut()
                            .rasterize_glyph(key, self.scale_factor)
                        {
                            #[cfg(debug_assertions)]
                            {
                                let count = self.rasterization_count.get();
                                self.rasterization_count.set(count + 1);
                            }

                            // RFC-HAL-040 Stage 5: Pass arena/epoch for texture growth tracking
                            // R-010B: 2× oversample for sharper LCD text
                            let oversample = 2.0_f32;
                            let epoch = self.frame_epoch;
                            if let Some(entry) = self.glyph_atlas.insert_glyph(
                                *key,
                                &bitmap.pixels,
                                bitmap.format,
                                bitmap.metrics,
                                oversample,
                                &self.device,
                                &self.queue,
                                &mut self.gpu_arena,
                                epoch,
                            ) {
                                // RFC-HAL-040 Stage 7: Detect atlas texture change and invalidate
                                //
                                // If the atlas grew and swapped textures, texture_id will differ
                                // from the last tracked one. We bump pipeline_generation once and
                                // update last_atlas_texture_id so validate_pipelines() can rebuild
                                // the text pipeline + bind group before the next draw.
                                if self.glyph_atlas.texture_id != self.last_atlas_texture_id {
                                    self.pipeline_generation += 1;
                                    self.last_atlas_texture_id = self.glyph_atlas.texture_id;
                                }

                                // NOTE: We no longer recreate text_bind_group here.
                                // validate_pipelines() handles all pipeline/bind group rebuilds
                                // in a centralized, idempotent way based on pipeline_generation.
                                entry
                            } else {
                                continue; // Skip this glyph if atlas insertion failed
                            }
                        } else {
                            continue; // Skip if rasterization failed
                        }
                    };

                    // RFC-HAL-066: Delegate quad building to glyph_quad module
                    if let Some(glyph_quad) =
                        build_quad_from_glyph(glyph, &atlas_entry, &quad_params)
                    {
                        // Convert GlyphQuad to TextQuad for renderer
                        // RFC-R-020: Include clip_rect for unified scissor clipping
                        // R-010B FIX: Include per-glyph downsample_u
                        text_quads.push(TextQuad {
                            pos: RectF::new(
                                glyph_quad.x,
                                glyph_quad.y,
                                glyph_quad.width,
                                glyph_quad.height,
                            ),
                            uv: atlas_entry.uv_rect,
                            color: text_node.color,
                            clip_rect: current_clip,
                            downsample_u: glyph_quad.downsample_u,
                        });
                    }
                }
            }
            SceneNode::Clip(clip_node) => {
                // RFC-R-020: Compute effective clip as intersection of parent clip and this node's clip
                // Stage 43 FIX: If clips don't intersect, skip children entirely (they're fully clipped)
                //
                // CRITICAL: clip_node.rect is in CONTENT coordinates when inside a ScrollNode,
                // but parent_clip is in SCREEN coordinates. We must transform clip_node.rect
                // to screen coordinates before computing intersection.
                let clip_in_screen_coords = RectF::new(
                    clip_node.rect.x - scroll_offset.0,
                    clip_node.rect.y - scroll_offset.1,
                    clip_node.rect.width,
                    clip_node.rect.height,
                );

                let new_clip = match current_clip {
                    Some(parent_clip) => {
                        match parent_clip.intersection(&clip_in_screen_coords) {
                            Some(intersected) => Some(intersected),
                            None => {
                                // Clips don't overlap - all children are fully clipped, skip them
                                return;
                            }
                        }
                    }
                    None => Some(clip_in_screen_coords),
                };

                for child in &clip_node.children {
                    self.collect_text_quads(child, text_quads, new_clip, scroll_offset);
                }
            }
            SceneNode::Layer(layer_node) => {
                for child in &layer_node.children {
                    self.collect_text_quads(child, text_quads, current_clip, scroll_offset);
                }
            }
            // RFC-HAL-086 Stage 7: Handle ScrollNode - accumulate scroll offset
            SceneNode::Scroll(scroll_node) => {
                let new_scroll = (
                    scroll_offset.0 + scroll_node.offset.0,
                    scroll_offset.1 + scroll_node.offset.1,
                );
                for child in &scroll_node.children {
                    self.collect_text_quads(child, text_quads, current_clip, new_scroll);
                }
            }
            _ => {}
        }
    }

    /// RFC-HAL-029: Build text vertex and index buffers from text quads.
    /// RFC-HAL-064 Phase 5: Now computes screen_uv on CPU for pixel-perfect background sampling.
    fn build_text_buffers(&self, text_quads: &[TextQuad]) -> (Vec<TextVertex>, Vec<u16>) {
        let mut vertices = Vec::with_capacity(text_quads.len() * 4);
        let mut indices = Vec::with_capacity(text_quads.len() * 6);

        let phys_w = self.physical_width as f32;
        let phys_h = self.physical_height as f32;

        for quad in text_quads {
            // Use text_quad_to_ndc for pixel-perfect text rendering
            // This converts using physical dimensions to avoid rounding errors
            let (x0, y0, x1, y1) = self.text_quad_to_ndc(&quad.pos);
            let base = vertices.len() as u16;
            let color_array = [quad.color.r, quad.color.g, quad.color.b, quad.color.a];

            // UV coordinates (atlas space)
            let u0 = quad.uv.x;
            let v0 = quad.uv.y;
            let u1 = quad.uv.x + quad.uv.width;
            let v1 = quad.uv.y + quad.uv.height;

            // RFC-HAL-064 Phase 5: Compute screen_uv on CPU for pixel-perfect background sampling
            // Convert quad position to physical pixels, then normalize to [0,1]
            let px_x = quad.pos.x * self.scale_factor;
            let px_y = quad.pos.y * self.scale_factor;
            let px_w = quad.pos.width * self.scale_factor;
            let px_h = quad.pos.height * self.scale_factor;

            let su0 = px_x / phys_w;
            let sv0 = px_y / phys_h;
            let su1 = (px_x + px_w) / phys_w;
            let sv1 = (px_y + px_h) / phys_h;

            // Add vertices (top-left, top-right, bottom-right, bottom-left)
            // R-010B FIX: Include per-glyph downsample_u
            vertices.push(TextVertex {
                position: [x0, y0],
                uv: [u0, v0],
                color: color_array,
                screen_uv: [su0, sv0],
                downsample_u: quad.downsample_u,
            });
            vertices.push(TextVertex {
                position: [x1, y0],
                uv: [u1, v0],
                color: color_array,
                screen_uv: [su1, sv0],
                downsample_u: quad.downsample_u,
            });
            vertices.push(TextVertex {
                position: [x1, y1],
                uv: [u1, v1],
                color: color_array,
                screen_uv: [su1, sv1],
                downsample_u: quad.downsample_u,
            });
            vertices.push(TextVertex {
                position: [x0, y1],
                uv: [u0, v1],
                color: color_array,
                screen_uv: [su0, sv1],
                downsample_u: quad.downsample_u,
            });

            // Add indices for two triangles
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }

        (vertices, indices)
    }

    /// RFC-HAL-029: Update text GPU buffers.
    fn update_text_gpu_buffers(&mut self, vertices: &[TextVertex], indices: &[u16]) {
        let vertex_count = vertices.len() as u32;
        let index_count = indices.len() as u32;

        // Skip if nothing to render
        if vertex_count == 0 || index_count == 0 {
            return;
        }

        // Check if we need to reallocate
        let need_realloc = self.text_vertex_buffer.is_none()
            || vertex_count > self.text_vertex_capacity
            || index_count > self.text_index_capacity;

        if need_realloc {
            // Allocate with some extra capacity to avoid frequent reallocations
            let new_vertex_capacity = (vertex_count * 3 / 2).max(256);
            let new_index_capacity = (index_count * 3 / 2).max(512);

            self.text_vertex_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Text Vertex Buffer"),
                size: (new_vertex_capacity as usize * std::mem::size_of::<TextVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));

            self.text_index_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Text Index Buffer"),
                size: (new_index_capacity as usize * std::mem::size_of::<u16>()) as u64,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));

            self.text_vertex_capacity = new_vertex_capacity;
            self.text_index_capacity = new_index_capacity;
        }

        // Upload data
        if let Some(ref vb) = self.text_vertex_buffer {
            self.queue
                .write_buffer(vb, 0, bytemuck::cast_slice(vertices));
        }
        if let Some(ref ib) = self.text_index_buffer {
            self.queue
                .write_buffer(ib, 0, bytemuck::cast_slice(indices));
        }
    }

    fn add_rect(
        &self,
        rect: &RectF,
        color: &Color,
        vertices: &mut Vec<RectVertex>,
        indices: &mut Vec<u16>,
    ) {
        let x0 = rect.x;
        let y0 = rect.y;
        let x1 = rect.x + rect.width;
        let y1 = rect.y + rect.height;

        let base = vertices.len() as u16;
        let color_array = [color.r, color.g, color.b, color.a];

        vertices.push(RectVertex {
            position: [x0, y0],
            color: color_array,
        });
        vertices.push(RectVertex {
            position: [x1, y0],
            color: color_array,
        });
        vertices.push(RectVertex {
            position: [x1, y1],
            color: color_array,
        });
        vertices.push(RectVertex {
            position: [x0, y1],
            color: color_array,
        });

        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Convert text quad to NDC using physical coordinates.
    ///
    /// For text rendering, we need pixel-perfect alignment between atlas bitmaps
    /// and screen pixels. Using physical coordinates directly avoids rounding
    /// errors introduced by the logical→physical→logical conversion in self.width/height.
    ///
    /// The input rect from GlyphQuad has:
    /// - Positions in logical pixels (already scaled back from physical)
    /// - Dimensions in logical pixels (bitmap_px / scale_factor)
    ///
    /// We convert everything to physical pixels and then to NDC using
    /// physical_width/height to ensure exact pixel mapping.
    fn text_quad_to_ndc(&self, rect: &RectF) -> (f32, f32, f32, f32) {
        // Convert logical coordinates to physical pixels
        // Position: logical → physical
        let px_x = rect.x * self.scale_factor;
        let px_y = rect.y * self.scale_factor;
        // Dimensions: logical → physical (restores raw bitmap pixel size)
        let px_w = rect.width * self.scale_factor;
        let px_h = rect.height * self.scale_factor;

        // Convert physical pixels to NDC using physical viewport
        // This avoids rounding errors from logical dimension computation
        let phys_w = self.physical_width as f32;
        let phys_h = self.physical_height as f32;

        let x0 = (px_x / phys_w) * 2.0 - 1.0;
        let y0 = 1.0 - (px_y / phys_h) * 2.0;
        let x1 = ((px_x + px_w) / phys_w) * 2.0 - 1.0;
        let y1 = 1.0 - ((px_y + px_h) / phys_h) * 2.0;

        (x0, y0, x1, y1)
    }

    #[cfg(target_os = "macos")]
    pub fn text_engine_mut(&mut self) -> &mut BackendTextEngine<CoreTextBackend> {
        &mut self.text_engine
    }

    #[cfg(target_os = "windows")]
    pub fn text_engine_mut(&mut self) -> &mut BackendTextEngine<DirectWriteBackend> {
        &mut self.text_engine
    }

    #[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
    pub fn text_engine_mut(&mut self) -> &mut BackendTextEngine<FreeTypeBackend> {
        &mut self.text_engine
    }

    #[cfg(target_arch = "wasm32")]
    pub fn text_engine_mut(&mut self) -> &mut BackendTextEngine<GlyphonBackend> {
        &mut self.text_engine
    }

    pub fn scale_factor(&self) -> f32 {
        self.scale_factor
    }

    /// RFC-HAL-040 Stage 1: Get the current frame epoch.
    ///
    /// This is a read-only view of the monotonically increasing frame counter.
    /// The epoch advances by exactly 1 after each successful `render()` call
    /// that submits GPU work. It does NOT advance on skipped frames (unfocused,
    /// surface error before submit).
    ///
    /// Later stages of RFC-HAL-040 will use this for:
    /// - Tagging resource creation epoch
    /// - Tracking last-used epoch
    /// - Determining safe destruction epoch
    pub fn frame_epoch(&self) -> FrameEpoch {
        self.frame_epoch
    }

    /// RFC-HAL-040 Stage 2: Get read-only access to the GPU resource arena.
    ///
    /// The arena holds metadata for all registered GPU resources, including
    /// their creation epoch and last-used epoch. This is useful for debugging
    /// and profiling resource lifetimes.
    pub fn gpu_arena(&self) -> &GpuResourceArena {
        &self.gpu_arena
    }

    /// RFC-HAL-040 Stage 2: Get mutable access to the GPU resource arena.
    ///
    /// Used internally for registering new resources and updating last-used epochs.
    /// Stage 2 does NOT call this anywhere - actual integration with resource
    /// creation happens in Stage 4+.
    fn gpu_arena_mut(&mut self) -> &mut GpuResourceArena {
        &mut self.gpu_arena
    }

    /// RFC-HAL-040 Stage 4: Get mutable access to the staging buffer pool.
    ///
    /// Used internally for allocating and recycling staging buffers during
    /// CPU→GPU uploads.
    #[allow(dead_code)]
    fn staging_pool_mut(&mut self) -> &mut StagingBufferPool {
        &mut self.staging_pool
    }

    /// Update the scale factor (DPI scaling).
    ///
    /// Called when the window moves between displays with different scale factors.
    /// Invalidates the glyph atlas since all glyphs are rasterized at a specific scale.
    pub fn set_scale_factor(&mut self, scale_factor: f64) {
        let sf = scale_factor as f32;
        if (self.scale_factor - sf).abs() < f32::EPSILON {
            return;
        }

        tracing::info!("Scale factor changed: {} -> {}", self.scale_factor, sf);

        self.scale_factor = sf;

        // Invalidate glyph atlas - all glyphs are scale-dependent
        self.glyph_atlas.clear(&self.queue);

        // RFC-HAL-064 Phase 5: Recreate bind group with all 5 bindings
        self.text_bind_group = Self::create_text_bind_group(
            &self.device,
            &self.text_pipeline.bind_group_layout,
            &self.glyph_atlas,
            &self.text_bg_view,
            &self.text_bg_sampler,
            &self.text_globals_buffer,
        );

        // Update text engine scale (clears its internal shape cache)
        self.text_engine.set_scale(sf);

        // Update logical dimensions based on current physical size
        self.width = (self.physical_width as f32 / sf).round() as u32;
        self.height = (self.physical_height as f32 / sf).round() as u32;
    }

    // ========================================================================
    // RFC-R-020 Stage 14: Rounded Clip Ring Buffer Preparation
    // ========================================================================

    /// Prepare rounded clips for a frame: collect unique clips, upload to ring buffer.
    ///
    /// Returns a HashMap mapping clip_hash to the byte offset in the buffer.
    /// This offset is used with `set_bind_group(..., &[offset])` for dynamic binding.
    fn prepare_rounded_clips(&self, frame: &FrameBatches) -> std::collections::HashMap<u64, u32> {
        use std::collections::HashMap;

        let mut clip_offsets: HashMap<u64, u32> = HashMap::new();
        let mut clip_data: Vec<u8> = Vec::new();
        let mut current_index: usize = 0;

        // Always include a "no clip" entry at index 0 for batches without clips
        let no_clip_uniform = RoundedClipUniform::new(
            [0.0, 0.0, self.width as f32, self.height as f32],
            [0.0, 0.0, 0.0, 0.0],
            self.rounded_clip_aa_radius,
        );
        clip_offsets.insert(0, 0); // hash 0 = no clip = offset 0
        let uniform_bytes = bytemuck::bytes_of(&no_clip_uniform);
        clip_data.extend_from_slice(uniform_bytes);
        // Pad to alignment
        clip_data.resize(ROUNDED_CLIP_UNIFORM_ALIGNMENT as usize, 0);
        current_index += 1;

        // Collect unique clips from batches
        for batch in &frame.batches {
            if batch.key.pipeline != PipelineId::Rect {
                continue;
            }

            let hash = batch.clip_state.hash;
            if clip_offsets.contains_key(&hash) {
                continue; // Already have this clip
            }

            if current_index >= MAX_ROUNDED_CLIPS_PER_FRAME {
                // Exceeded capacity - use offset 0 (no clip) for remaining batches
                // This is a fallback; in practice, 64 unique clips per frame is plenty
                continue;
            }

            let (rect_logical, radii_logical) = if batch.clip_state.is_none() {
                (
                    [0.0, 0.0, self.width as f32, self.height as f32],
                    [0.0, 0.0, 0.0, 0.0],
                )
            } else if let Some(rounded) = &batch.clip_state.rounded {
                (
                    [
                        batch.clip_state.rect.x,
                        batch.clip_state.rect.y,
                        batch.clip_state.rect.width,
                        batch.clip_state.rect.height,
                    ],
                    [rounded.tl, rounded.tr, rounded.bl, rounded.br],
                )
            } else {
                (
                    [
                        batch.clip_state.rect.x,
                        batch.clip_state.rect.y,
                        batch.clip_state.rect.width,
                        batch.clip_state.rect.height,
                    ],
                    [0.0, 0.0, 0.0, 0.0],
                )
            };

            let uniform =
                RoundedClipUniform::new(rect_logical, radii_logical, self.rounded_clip_aa_radius);
            let offset = (current_index as u64 * ROUNDED_CLIP_UNIFORM_ALIGNMENT) as u32;
            clip_offsets.insert(hash, offset);

            let uniform_bytes = bytemuck::bytes_of(&uniform);
            clip_data.extend_from_slice(uniform_bytes);
            // Pad to alignment
            clip_data.resize(
                (current_index + 1) * ROUNDED_CLIP_UNIFORM_ALIGNMENT as usize,
                0,
            );
            current_index += 1;
        }

        // Upload all clips at once
        if !clip_data.is_empty() {
            self.queue
                .write_buffer(&self.rounded_clip_buffer, 0, &clip_data);
        }

        clip_offsets
    }

    // ========================================================================
    // RFC-R-004: Path Pipeline Uniform Uploads
    // ========================================================================

    /// Upload current viewport size and scale factor to path globals buffer.
    /// RFC-R-004 Stage 14: Now includes scale_factor for transform pipeline.
    fn upload_path_globals(&self) {
        let globals = PathGlobalsUniform {
            viewport_size: [self.physical_width as f32, self.physical_height as f32],
            scale_factor: self.scale_factor,
            _padding: 0.0,
        };
        self.queue
            .write_buffer(&self.path_globals_buffer, 0, bytemuck::bytes_of(&globals));
    }

    /// RFC-R-004 Stage 13: Upload path clip rects from frame to GPU.
    ///
    /// - Index 0 is always the fullscreen clip (for paths with clip_id=0, i.e., no clipping).
    /// - Indices 1..N correspond to frame.path_clips[0..N-1].
    /// - Resizes the buffer and recreates bind group if capacity is insufficient.
    fn upload_path_clips(&mut self, frame: &FrameBatches) {
        // Total clips = 1 (fullscreen) + frame.path_clips.len()
        let total_clips = 1 + frame.path_clips.len() as u32;

        // Ensure capacity, grow buffer if needed
        if total_clips > self.path_clips_capacity {
            let new_capacity = total_clips.max(self.path_clips_capacity * 2).max(16);
            let new_size = (new_capacity as usize) * std::mem::size_of::<ClipRectUniform>();

            self.path_clips_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Path Clips Buffer"),
                size: new_size as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });

            // Recreate bind group with new buffer
            self.path_clips_bind_group =
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Path Clips Bind Group"),
                    layout: &self.path_renderer.pipeline().bind_group_layouts().clips,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.path_clips_buffer.as_entire_binding(),
                    }],
                });

            self.path_clips_capacity = new_capacity;
        }

        // Build clip data: index 0 = fullscreen, then frame.path_clips
        let mut clip_data: Vec<ClipRectUniform> = Vec::with_capacity(total_clips as usize);

        // Index 0: Fullscreen clip (no clipping)
        clip_data.push(ClipRectUniform {
            min: [0.0, 0.0],
            max: [self.physical_width as f32, self.physical_height as f32],
        });

        // Indices 1..N: Actual clip rects from frame
        // Convert from logical coordinates to physical coordinates
        for clip_rect in &frame.path_clips {
            clip_data.push(ClipRectUniform {
                min: [
                    clip_rect.x * self.scale_factor,
                    clip_rect.y * self.scale_factor,
                ],
                max: [
                    (clip_rect.x + clip_rect.width) * self.scale_factor,
                    (clip_rect.y + clip_rect.height) * self.scale_factor,
                ],
            });
        }

        // Upload to GPU
        self.queue
            .write_buffer(&self.path_clips_buffer, 0, bytemuck::cast_slice(&clip_data));
    }

    /// RFC-R-004 Stage 12: Build path batch from frame's path draws.
    ///
    /// Iterates over all PathDraw entries in the frame and flattens them into
    /// the path renderer's owned batch (vertices, indices, instances).
    ///
    /// Each PathDraw produces:
    /// - N vertices (from mesh.vertices)
    /// - M indices (from mesh.indices, rebased by vertex offset)
    /// - 1 instance (color, transform, clip_id, stroke_flag)
    /// - 1 draw command (for correct per-path rendering)
    fn build_path_batch_from_frame(&mut self, frame: &FrameBatches) {
        use crate::renderer::pipelines::path_pipeline::PathDrawCommand;

        let batch = self.path_renderer.batch_mut();
        batch.clear();

        if frame.paths.is_empty() {
            return;
        }

        let mut vertex_offset: u32 = 0;
        let mut index_offset: u32 = 0;
        let mut instance_id: u32 = 0;

        for path_draw in &frame.paths {
            // Skip empty meshes
            if path_draw.mesh.vertices.is_empty() || path_draw.mesh.indices.is_empty() {
                continue;
            }

            let path_index_count = path_draw.mesh.indices.len() as u32;

            // 1) Push vertices
            for v in &path_draw.mesh.vertices {
                batch.vertices.push(PathVertex { position: *v });
            }

            // 2) Push indices (rebased by current vertex offset)
            for &idx in &path_draw.mesh.indices {
                batch.indices.push(idx + vertex_offset);
            }

            // 3) Push instance (Stage 20: use to_instance() for clean CPU→GPU packaging)
            batch.instances.push(path_draw.to_instance());

            // 4) Push draw command for per-path rendering (fixes hover bleed bug)
            batch.draw_commands.push(PathDrawCommand {
                start_index: index_offset,
                index_count: path_index_count,
                instance_id,
            });

            vertex_offset += path_draw.mesh.vertices.len() as u32;
            index_offset += path_index_count;
            instance_id += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_path_globals_uniform_layout() {
        let globals = PathGlobalsUniform {
            viewport_size: [1920.0, 1080.0],
            scale_factor: 2.0,
            _padding: 0.0,
        };
        assert_eq!(globals.viewport_size, [1920.0, 1080.0]);
        assert_eq!(globals.scale_factor, 2.0);
        // Size must match WGSL: vec2<f32> (8) + f32 (4) + f32 (4) = 16 bytes
        assert_eq!(std::mem::size_of::<PathGlobalsUniform>(), 16);
    }

    #[test]
    fn test_clip_rect_uniform_layout() {
        let clip = ClipRectUniform {
            min: [0.0, 0.0],
            max: [1920.0, 1080.0],
        };
        assert_eq!(clip.min, [0.0, 0.0]);
        assert_eq!(clip.max, [1920.0, 1080.0]);
        assert_eq!(std::mem::size_of::<ClipRectUniform>(), 16);
    }

    // ========================================================================
    // RFC-HAL-024 Stage 7: Logical→Physical Conversion Contract Tests
    // ========================================================================

    /// RFC-HAL-024 Stage 7: Test helper to verify logical→physical conversion
    /// without requiring GPU initialization.
    ///
    /// This mirrors the logic in `clip_rect_to_scissor` for testing purposes.
    fn logical_rect_to_physical(
        rect: &RectF,
        logical_width: u32,
        logical_height: u32,
        scale_factor: f32,
    ) -> (u32, u32, u32, u32) {
        // Clamp in logical space first
        let logical_x = rect.x.max(0.0);
        let logical_y = rect.y.max(0.0);
        let max_logical_w = (logical_width as f32 - logical_x).max(0.0);
        let max_logical_h = (logical_height as f32 - logical_y).max(0.0);
        let logical_w = rect.width.max(0.0).min(max_logical_w);
        let logical_h = rect.height.max(0.0).min(max_logical_h);

        // Convert to physical pixels for GPU
        let sx = (logical_x * scale_factor).round().max(0.0) as u32;
        let sy = (logical_y * scale_factor).round().max(0.0) as u32;
        let sw = (logical_w * scale_factor).round().max(1.0) as u32;
        let sh = (logical_h * scale_factor).round().max(1.0) as u32;

        (sx, sy, sw, sh)
    }

    /// RFC-HAL-024 Stage 7: Given an absolute_paint_rect in logical coords,
    /// verify the physical conversion is exactly (logical * scale_factor).
    #[test]
    fn test_stage7_logical_to_physical_conversion() {
        // Simulate absolute_paint_rect at (10, 20) with size (50, 30) in logical pixels
        let abs_rect = RectF::new(10.0, 20.0, 50.0, 30.0);

        // Scale factor 2.0 (common for HiDPI displays)
        let scale_factor = 2.0;
        let logical_width = 800;
        let logical_height = 600;

        let (phys_x, phys_y, phys_w, phys_h) =
            logical_rect_to_physical(&abs_rect, logical_width, logical_height, scale_factor);

        // Expected: (10*2, 20*2, 50*2, 30*2) = (20, 40, 100, 60)
        assert_eq!(phys_x, 20, "physical x should be logical_x * scale_factor");
        assert_eq!(phys_y, 40, "physical y should be logical_y * scale_factor");
        assert_eq!(
            phys_w, 100,
            "physical width should be logical_width * scale_factor"
        );
        assert_eq!(
            phys_h, 60,
            "physical height should be logical_height * scale_factor"
        );
    }

    /// RFC-HAL-024 Stage 7: Verify clamping behavior at viewport boundaries.
    #[test]
    fn test_stage7_clamp_to_viewport() {
        // Rect extends beyond viewport (logical viewport is 100x100)
        let abs_rect = RectF::new(80.0, 90.0, 50.0, 50.0);
        let scale_factor = 1.5;
        let logical_width = 100;
        let logical_height = 100;

        let (phys_x, phys_y, phys_w, phys_h) =
            logical_rect_to_physical(&abs_rect, logical_width, logical_height, scale_factor);

        // Logical clamped: x=80, y=90, w=20 (100-80), h=10 (100-90)
        // Physical: 80*1.5=120, 90*1.5=135, 20*1.5=30, 10*1.5=15
        assert_eq!(phys_x, 120);
        assert_eq!(phys_y, 135);
        assert_eq!(phys_w, 30);
        assert_eq!(phys_h, 15);
    }

    /// RFC-HAL-024 Stage 7: Negative coords get clamped to 0.
    #[test]
    fn test_stage7_clamp_negative_coords() {
        let abs_rect = RectF::new(-10.0, -5.0, 50.0, 30.0);
        let scale_factor = 2.0;
        let logical_width = 800;
        let logical_height = 600;

        let (phys_x, phys_y, phys_w, phys_h) =
            logical_rect_to_physical(&abs_rect, logical_width, logical_height, scale_factor);

        // Logical x/y clamped to 0, then converted
        assert_eq!(phys_x, 0);
        assert_eq!(phys_y, 0);
        // Width/height are still positive, converted at scale
        assert_eq!(phys_w, 100); // 50 * 2
        assert_eq!(phys_h, 60); // 30 * 2
    }
}
