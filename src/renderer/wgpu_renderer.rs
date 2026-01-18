// RFC-HAL-081A: Renderer (frozen contract).

use crate::core::glyph_quad::{GlyphToQuadParams, build_quad_from_glyph};
use crate::core::scene::{Color, TextQuad};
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
    FrameBatches, PipelineId, PrimitiveData, primitive_vertex_index_count,
};
use crate::renderer::compiled_draw_plan::CompiledDrawPlan;
use crate::renderer::draw_plan::RectVertex;
use crate::renderer::glyph_atlas::GlyphAtlas;
use crate::renderer::gpu_arena::{GpuResourceArena, GpuResourceId};
use crate::renderer::path_renderer::PathRenderer;
use crate::renderer::pipelines::path_pipeline::PathVertex;
use crate::renderer::pipelines::text_pipeline::{TextPipeline, create_text_pipeline};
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

/// RFC-HAL-081B: Alignment for globals uniform buffer dynamic offsets.
/// WGPU's default `min_uniform_buffer_offset_alignment` is 256 bytes.
/// Globals is 80 bytes, so each slot is padded to 256 bytes.
const GLOBALS_UNIFORM_ALIGNMENT: u64 = 256;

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

// RFC-HAL-085: PathGlobalsUniform is now replaced by shared Globals struct
// Path pipeline uses the same Globals as rect pipeline

/// Clip rectangle for path pipeline.
/// Must match WGSL: struct ClipRect { min: vec2<f32>, max: vec2<f32> }
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct ClipRectUniform {
    min: [f32; 2],
    max: [f32; 2],
}

// ============================================================================
// RFC-HAL-085: Global Uniform Types (Shared Across All Pipelines)
// ============================================================================

/// RFC-HAL-085 Section 6.1: Canonical Global Uniforms
/// Must match WGSL: struct Globals
///
/// This is shared by ALL pipelines at @group(0) @binding(0).
/// Total size: 80 bytes (mat4x4=64 + vec2=8 + f32=4 + u32=4)
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct Globals {
    /// Absolute Logical → NDC transform matrix
    view_proj: [[f32; 4]; 4],
    /// Physical surface size in pixels
    surface_size: [f32; 2],
    /// Frame time in seconds (RFC-HAL-041)
    time_seconds: f32,
    /// Global debug flags:
    /// - bit 0: rounded_clip_enabled
    flags: u32,
}

impl Globals {
    /// Create globals with orthographic projection for 2D UI.
    ///
    /// The view_proj matrix converts from logical coordinates (origin top-left, y-down)
    /// to NDC (origin center, y-up, range -1..1).
    fn new(
        logical_width: f32,
        logical_height: f32,
        physical_width: f32,
        physical_height: f32,
        rounded_clip_enabled: bool,
    ) -> Self {
        // Orthographic projection: logical coords → NDC
        // NDC x = (logical_x / half_width) - 1.0
        // NDC y = 1.0 - (logical_y / half_height)
        let view_proj = [
            [2.0 / logical_width, 0.0, 0.0, 0.0],
            [0.0, -2.0 / logical_height, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0, 1.0],
        ];

        let flags = if rounded_clip_enabled { 1u32 } else { 0u32 };

        Self {
            view_proj,
            surface_size: [physical_width, physical_height],
            time_seconds: 0.0,
            flags,
        }
    }
}

/// Rounded clip parameters for rect pipeline.
/// Must match WGSL: struct RoundedClip
/// RFC-HAL-085: Pipeline-specific resources at @group(1) @binding(0)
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
    /// RFC-HAL-085: AA radius moved from globals to pipeline-specific
    aa_radius_logical: f32,
    /// Alignment padding to reach 80 bytes (WGSL uniform 16-byte alignment)
    _padding: [f32; 3],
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
            aa_radius_logical: aa,
            _padding: [0.0; 3],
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
    // RFC-HAL-081B: Persistent instance for creating additional surfaces (multi-window)
    instance: wgpu::Instance,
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
    // RFC-HAL-081B: Current capacity of globals slab buffer (in aligned slots).
    // Grows dynamically to accommodate any number of render targets.
    globals_slab_capacity: usize,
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

    // RFC-HAL-084: Phase ordering enforcement (debug only).
    // Tracks the epoch at which compile() was last called, and whether render() consumed it.
    // Invariants:
    // - compile() must be called before render() in a frame
    // - render() must not be called twice for the same compile() output
    #[cfg(debug_assertions)]
    last_compile_epoch: std::cell::Cell<Option<u64>>,
    #[cfg(debug_assertions)]
    compile_consumed: std::cell::Cell<bool>,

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

    // ========================================================================
    // RFC-HAL-081B: Multi-Surface Rendering Support
    // ========================================================================
    //
    // For multi-surface rendering, targets are registered in this registry.
    // The primary single-surface fields above (surface, surface_config) remain
    // unchanged for backwards compatibility with existing single-surface code.
    //
    // Multi-surface mode is opt-in: call register_render_target() to add
    // surfaces, then use compile_multi()/render_multi() instead of the
    // single-surface compile()/render() methods.
    //
    /// Registry for multi-surface render targets.
    /// None means multi-surface mode is not enabled.
    multi_targets: Option<crate::renderer::render_target::RenderTargetRegistry>,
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

        // RFC-HAL-085: Create shared globals buffer (used by all pipelines)
        // RFC-HAL-081B: Initial capacity of 1 slot (single-surface), grows dynamically
        // Each target gets its own aligned slot for dynamic offset binding
        const INITIAL_GLOBALS_SLAB_CAPACITY: usize = 1;
        let rect_globals_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Globals Buffer (Multi-Target Slab)"),
            size: INITIAL_GLOBALS_SLAB_CAPACITY as u64 * GLOBALS_UNIFORM_ALIGNMENT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // RFC-HAL-081B: Bind only one uniform-sized window for dynamic offset
        let rect_globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Rect Globals Bind Group"),
            layout: &rect_globals_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &rect_globals_buffer,
                    offset: 0,
                    size: Some(
                        std::num::NonZeroU64::new(std::mem::size_of::<Globals>() as u64).unwrap(),
                    ),
                }),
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
        // RFC-HAL-085: Text pipeline uses shared globals layout
        let text_pipeline = create_text_pipeline(&device, surface_format, &rect_globals_layout);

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
            &text_pipeline.resources_bind_group_layout,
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
        // CRITICAL: Glyph IDs are font-specific. Shaper and rasterizer MUST use identical bytes.
        #[cfg(target_os = "macos")]
        let backend = CoreTextBackend::new_from_data(font_data.clone(), font_id)
            .unwrap_or_else(|| CoreTextBackend::new()); // Fallback to system font
        #[cfg(target_os = "windows")]
        let backend = DirectWriteBackend::new_from_data(font_data.clone(), font_id)
            .unwrap_or_else(|| DirectWriteBackend::new()); // Fallback to system font
        #[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
        let backend =
            FreeTypeBackend::new(font_data.clone(), font_id).expect("FreeType: failed to init");
        #[cfg(target_arch = "wasm32")]
        let backend = GlyphonBackend::new();

        let mut text_engine = BackendTextEngine::new(backend);
        text_engine.set_scale(scale_factor);
        text_engine.set_shaper(shaper, font_id);

        // RFC-R-004: Create path renderer and its bind groups
        let path_renderer = PathRenderer::new(&device, &queue, &surface_config);

        // Create globals buffer for path rendering
        // RFC-HAL-085: Path pipeline uses same Globals struct as rect pipeline
        let path_globals_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Path Globals Buffer"),
            size: std::mem::size_of::<Globals>() as u64,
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
            instance,
            device,
            queue,
            surface,
            surface_config,
            rect_pipeline,
            rect_globals_buffer,
            rect_globals_bind_group,
            rect_globals_layout,
            globals_slab_capacity: INITIAL_GLOBALS_SLAB_CAPACITY,
            rounded_clip_buffer,
            rounded_clip_bind_group,
            text_engine,
            width: logical_width,
            height: logical_height,
            physical_width,
            physical_height,
            scale_factor,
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
            #[cfg(debug_assertions)]
            last_compile_epoch: std::cell::Cell::new(None),
            #[cfg(debug_assertions)]
            compile_consumed: std::cell::Cell::new(true),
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
            // RFC-HAL-081B: Multi-surface disabled by default
            multi_targets: None,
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
        // RFC-HAL-081B: Enable dynamic offset for per-target globals in multi-surface mode
        let globals_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Rect Globals Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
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
                &self.text_pipeline.resources_bind_group_layout,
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
        // RFC-HAL-081B: Bind only one uniform-sized window for dynamic offset
        self.rect_globals_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Rect Globals Bind Group"),
            layout: &self.rect_globals_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &self.rect_globals_buffer,
                    offset: 0,
                    size: Some(
                        std::num::NonZeroU64::new(std::mem::size_of::<Globals>() as u64).unwrap(),
                    ),
                }),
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

        // RFC-HAL-085: Rebuild text pipeline with shared globals layout
        self.text_pipeline = create_text_pipeline(
            &self.device,
            self.surface_config.format,
            &self.rect_globals_layout,
        );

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
            &self.text_pipeline.resources_bind_group_layout,
            &self.glyph_atlas,
            &self.text_bg_view,
            &self.text_bg_sampler,
            &self.text_globals_buffer,
        );

        // Update tracking
        self.last_surface_format = self.surface_config.format;
        self.last_validated_pipeline_generation = self.pipeline_generation;
    }

    /// Set window focus state.
    ///
    /// RFC-HAL-082A: The renderer does NOT use this to gate rendering.
    /// This is provided for the App layer to query via `is_focused()` when
    /// deciding whether to call compile/render (e.g., to avoid macOS 1-second
    /// throttle on `get_current_texture()` when unfocused).
    pub fn set_focused(&mut self, focused: bool) {
        self.window_focused = focused;
    }

    /// Returns whether the window is currently focused.
    ///
    /// RFC-HAL-082A: The renderer is execution-only and does not use this
    /// internally. The App layer should check this before calling compile/render.
    pub fn is_focused(&self) -> bool {
        self.window_focused
    }

    /// RFC-HAL-081B: Ensure globals slab buffer can hold at least `required_slots` targets.
    ///
    /// If the current capacity is insufficient, the buffer is reallocated to the
    /// next power of 2 >= required_slots. The bind group is recreated to reference
    /// the new buffer.
    ///
    /// # Growth Strategy
    ///
    /// Uses `next_power_of_two()` to minimize reallocations while avoiding
    /// arbitrary caps. Any number of targets is supported until allocation fails.
    fn ensure_globals_slab_capacity(&mut self, required_slots: usize) {
        if required_slots <= self.globals_slab_capacity {
            return;
        }

        // Grow to next power of 2 (minimum 1)
        let new_capacity = required_slots.max(1).next_power_of_two();

        tracing::debug!(
            "RFC-HAL-081B: Growing globals slab {} -> {} slots",
            self.globals_slab_capacity,
            new_capacity
        );

        // Reallocate buffer
        self.rect_globals_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Globals Buffer (Multi-Target Slab)"),
            size: new_capacity as u64 * GLOBALS_UNIFORM_ALIGNMENT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Recreate bind group to reference new buffer
        self.rect_globals_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Rect Globals Bind Group"),
            layout: &self.rect_globals_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &self.rect_globals_buffer,
                    offset: 0,
                    size: Some(
                        std::num::NonZeroU64::new(std::mem::size_of::<Globals>() as u64).unwrap(),
                    ),
                }),
            }],
        });

        self.globals_slab_capacity = new_capacity;
    }

    /// RFC-HAL-084: Compile phase — transform DrawPlan into GPU-ready CompiledDrawPlan.
    ///
    /// This method performs all GPU-dependent preparation:
    /// - Surface texture acquisition
    /// - Pipeline validation
    /// - Text quad building (requires glyph atlas)
    /// - Vertex/index buffer generation and upload
    /// - Clip state preparation
    ///
    /// # Arguments
    ///
    /// * `draw_plan` - The DrawPlan produced by `DrawPlanBuilder::build()`.
    ///
    /// # Returns
    ///
    /// - `Ok(Some(CompiledDrawPlan))` - Compilation successful, ready for execute
    /// - `Ok(None)` - Frame skipped (unfocused, timeout, surface error handled)
    /// - `Err(SurfaceError)` - Fatal error (OutOfMemory)
    ///
    /// # INV-COMPILE-001
    ///
    /// All GPU buffer uploads happen here. The execute phase does NO buffer writes.
    ///
    /// # INV-COMPILE-002
    ///
    /// This is the only place where DrawPlan is consumed by GPU operations.
    pub fn compile(
        &mut self,
        draw_plan: &crate::renderer::DrawPlan,
    ) -> Result<Option<CompiledDrawPlan>, wgpu::SurfaceError> {
        // ====================================================================
        // RFC-HAL-084: COMPILE PHASE — ALL GPU WRITES HAPPEN HERE
        //
        // INV-COMPILE-002: This is the ONLY function that performs:
        // - queue.write_buffer() calls
        // - Buffer allocations via GPU arena
        // - Texture uploads (glyph atlas)
        // - Uniform buffer updates
        //
        // If you need to write to GPU buffers, do it HERE, not in render().
        // ====================================================================
        //
        // RFC-HAL-082A: Focus gating removed from renderer (sovereignty fix).
        // The renderer is execution-only; "should we render" decisions belong
        // in the App layer where InteractionDomains / focus events live.

        // RFC-HAL-081A: Surface stack is MANDATORY (not Option).
        // The type system now enforces this - DrawPlan<P> carries SurfaceStackSnapshot<P> directly.
        tracing::trace!(
            "RFC-HAL-081A: Rendering with {} surfaces (phase: {})",
            draw_plan.surface_stack.len(),
            draw_plan.surface_stack.phase_name()
        );

        // RFC-HAL-081A: scene_key integrity is now enforced by SceneKey type at compile-time.
        // SceneKey wraps NonZeroU64, making it impossible for scene_key to be 0.
        // No runtime validation needed - the type system guarantees non-zero.

        #[cfg(debug_assertions)]
        self.rasterization_count.set(0);

        // RFC-HAL-084: Track compile() invocation for phase ordering enforcement
        #[cfg(debug_assertions)]
        {
            self.last_compile_epoch.set(Some(self.frame_epoch.value()));
            self.compile_consumed.set(false);
        }

        // RFC-HAL-040 Stage 6: Consistent SurfaceError handling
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
            #[allow(unreachable_patterns)]
            Err(e) => {
                return Err(e);
            }
        };

        // RFC-HAL-040 Stage 7: Validate pipelines before buffer operations
        self.validate_pipelines();

        // RFC-HAL-085: Upload shared globals uniform (used by all pipelines)
        let logical_width = self.physical_width as f32 / self.scale_factor;
        let logical_height = self.physical_height as f32 / self.scale_factor;
        let globals = Globals::new(
            logical_width,
            logical_height,
            self.physical_width as f32,
            self.physical_height as f32,
            self.gpu_rounded_clips_enabled,
        );
        self.queue
            .write_buffer(&self.rect_globals_buffer, 0, bytemuck::bytes_of(&globals));

        // Build vertex/index buffers from flattened primitives
        let (vertices, indices) = self.build_buffers_from_primitives(draw_plan);

        // Create FrameBatches for compatibility with existing update logic
        let frame_batches = FrameBatches {
            batches: draw_plan.batches.clone(),
            total_vertices: draw_plan.total_vertices,
            total_indices: draw_plan.total_indices,
            paths: draw_plan.path_draws.clone(),
            path_clips: draw_plan.path_clips.clone(),
        };

        // RFC-HAL-039: Update GPU buffers
        let update = self.build_gpu_update(
            self.last_batches.as_ref(),
            &frame_batches,
            vertices,
            indices,
        );
        self.apply_gpu_update(update);

        // RFC-HAL-084: Build text quads from primitives (requires glyph atlas)
        let text_quads = self.build_text_quads_from_primitives(draw_plan);

        // Build and upload text vertex/index buffers
        let (text_vertices, text_indices) = self.build_text_buffers(&text_quads);
        self.update_text_gpu_buffers(&text_vertices, &text_indices);

        // RFC-HAL-040 Stage 5: Touch atlas texture if text is being drawn
        if !text_quads.is_empty() {
            let atlas_texture_id = self.glyph_atlas.texture_id;
            self.gpu_arena.touch(atlas_texture_id, self.frame_epoch);
        }

        // RFC-R-004: Upload path uniforms and prepare path batch
        self.upload_path_globals();
        self.upload_path_clips(&frame_batches);
        self.build_path_batch_from_frame(&frame_batches);
        self.path_renderer.prepare_frame(&self.device, &self.queue);

        // RFC-R-020 Stage 14: Prepare rounded clips
        let rounded_clip_offsets = self.prepare_rounded_clips(&frame_batches);

        // Convert clear color to wgpu format
        let clear_color = wgpu::Color {
            r: draw_plan.clear_color.r as f64,
            g: draw_plan.clear_color.g as f64,
            b: draw_plan.clear_color.b as f64,
            a: draw_plan.clear_color.a as f64,
        };

        // Remember batch layout for next frame diff
        self.last_batches = Some(frame_batches.clone());

        // RFC-HAL-081A: Surface stack is authoritative for draw order (INV-COMP-P04).
        // No Option unwrapping needed - the type system guarantees it's present.
        let surface_stack = draw_plan.surface_stack.clone();

        Ok(Some(CompiledDrawPlan {
            surface_output,
            frame_batches,
            text_quads,
            rounded_clip_offsets,
            clear_color,
            surface_stack,
            _phase: crate::compositor::Contracted::new(),
        }))
    }

    /// RFC-HAL-084: Execute phase — encode draw commands from CompiledDrawPlan.
    ///
    /// This method performs ONLY command encoding. All GPU buffer uploads
    /// have already been done in the compile() phase.
    ///
    /// # Arguments
    ///
    /// * `compiled` - The CompiledDrawPlan produced by `compile()`.
    ///
    /// # Returns
    ///
    /// - `RenderOutput` - Command buffer and surface for platform-layer submission
    ///
    /// # INV-COMPILE-003 Compliance
    ///
    /// This method does NO buffer writes. All uploads happen in compile().
    ///
    /// # INV-RG-013 Compliance
    ///
    /// This method does NOT call queue.submit() or surface.present().
    /// The caller must use the returned RenderOutput to:
    /// 1. Call queue.submit() with the command buffer
    /// 2. Call surface_output.present()
    /// 3. Call renderer.advance_frame() to update epoch
    pub fn render(&mut self, compiled: CompiledDrawPlan) -> RenderOutput {
        // ====================================================================
        // RFC-HAL-084: EXECUTE PHASE — COMMAND ENCODING ONLY
        //
        // INV-COMPILE-003: This function performs ZERO buffer writes.
        // - No queue.write_buffer() calls
        // - No buffer allocations
        // - No texture uploads
        //
        // All GPU data was prepared in compile(). This function only:
        // - Creates command encoder
        // - Sets pipelines and bind groups
        // - Issues draw calls
        // - Returns command buffer for submission
        //
        // If you need GPU writes, add them to compile(), not here.
        // ====================================================================

        // RFC-HAL-084: Phase ordering enforcement (debug only)
        // Asserts:
        // 1. compile() was called for this epoch (prevents render without compile)
        // 2. render() is not called twice for the same compile output
        #[cfg(debug_assertions)]
        {
            let current_epoch = self.frame_epoch.value();
            debug_assert!(
                self.last_compile_epoch.get() == Some(current_epoch),
                "RFC-HAL-084 VIOLATION: render() called without compile() for epoch {}. \
                 Last compile was for epoch {:?}",
                current_epoch,
                self.last_compile_epoch.get()
            );
            debug_assert!(
                !self.compile_consumed.get(),
                "RFC-HAL-084 VIOLATION: render() called twice for epoch {}. \
                 Each compile() output must be consumed exactly once.",
                current_epoch
            );
            self.compile_consumed.set(true);
        }

        // ====================================================================
        // RFC-HAL-081A: Surface Stack Authority Enforcement
        //
        // INV-COMP-P04: The compositor surface stack is authoritative for
        // draw order. Rendering MUST iterate surfaces in stack order, not
        // raw batch order.
        //
        // Implementation: Build scene_key → batch index mapping, then iterate
        // surfaces in stack order and submit batches per surface.
        // ====================================================================
        let surface_stack = &compiled.surface_stack;

        // Contract Guard: surface_stack must not be empty
        #[cfg(debug_assertions)]
        debug_assert!(
            !surface_stack.is_empty(),
            "RFC-HAL-081A violation: surface_stack is empty. \
             Compositor must provide at least one surface for rendering."
        );

        // Contract Guard: Must have a visible surface with non-zero scene_key
        #[cfg(debug_assertions)]
        {
            let has_valid_surface = surface_stack
                .iter()
                .any(|s| s.scene_key != 0 && s.is_visible());
            debug_assert!(
                has_valid_surface,
                "RFC-HAL-081A violation: No visible surface with valid scene_key (non-zero). \
                 Current contract requires at least one visible surface with explicit scene_key."
            );
        }

        // RFC-HAL-081A: scene_key integrity is now enforced by SceneKey type.
        // Collect valid scene_keys from surface stack for authority validation
        let valid_scene_keys: std::collections::HashSet<u64> =
            surface_stack.iter().map(|s| s.scene_key).collect();

        let view = compiled
            .surface_output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render Encoder"),
            });

        // Extract references from compiled for readability
        let frame_batches = &compiled.frame_batches;
        let text_quads = &compiled.text_quads;
        let rounded_clip_offsets = &compiled.rounded_clip_offsets;
        let clear_color = compiled.clear_color;

        // ====================================================================
        // RFC-HAL-081A: Validate all batch scene_keys before rendering
        //
        // INV-COMP-P04: Any batch referencing a scene_key not in the surface
        // stack is a contract violation. Panic in debug builds.
        // ====================================================================
        #[cfg(debug_assertions)]
        {
            for batch in frame_batches.batches.iter() {
                if !valid_scene_keys.contains(&batch.scene_key.get()) {
                    panic!(
                        "RFC-HAL-081A violation: DrawBatch references scene_key {} \
                         which is not present in surface_stack. \
                         Valid scene_keys: {:?}",
                        batch.scene_key.get(),
                        valid_scene_keys
                    );
                }
            }
            for path in frame_batches.paths.iter() {
                if !valid_scene_keys.contains(&path.scene_key.get()) {
                    panic!(
                        "RFC-HAL-081A violation: PathDraw references scene_key {} \
                         which is not present in surface_stack. \
                         Valid scene_keys: {:?}",
                        path.scene_key.get(),
                        valid_scene_keys
                    );
                }
            }
        }

        // ====================================================================
        // RFC-HAL-064 Phase 5: Background Prepass
        //
        // Render ALL non-text batches to the background texture.
        // This texture is sampled by the text shader for LCD-AA compositing.
        //
        // RFC-HAL-081A: Surface-ordered submission - iterate surfaces in
        // stack order and render batches matching each surface's scene_key.
        // ====================================================================
        {
            let mut bg_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Background Prepass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.text_bg_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            // RFC-HAL-081A: Single-surface rendering only.
            // This surface→batch filtering is O(S×B) by design.
            // Future multi-surface support (RFC-HAL-081B) requires pre-partitioned per-surface buckets.
            #[cfg(debug_assertions)]
            debug_assert!(
                surface_stack.len() <= 1,
                "RFC-HAL-081A: Multiple surfaces not supported. Current contract enforces single surface."
            );

            // RFC-HAL-081A: Surface-ordered submission
            // Iterate surfaces in z-order (lowest to highest)
            for surface in surface_stack.iter() {
                // Skip hidden surfaces
                if !surface.is_visible() {
                    continue;
                }

                let target_scene_key = surface.scene_key;

                // Render rect batches for this surface
                if let (Some(vb), Some(ib)) = (&self.vertex_buffer, &self.index_buffer) {
                    bg_pass.set_pipeline(&self.rect_pipeline);
                    bg_pass.set_vertex_buffer(0, vb.slice(..));
                    bg_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                    bg_pass.set_bind_group(0, &self.rect_globals_bind_group, &[0]);

                    for batch in frame_batches.batches.iter() {
                        // RFC-HAL-081A: Filter by scene_key
                        if batch.scene_key.get() != target_scene_key {
                            continue;
                        }

                        // Skip text batches - background prepass is for non-text only
                        if batch.key.pipeline == PipelineId::Text {
                            continue;
                        }

                        // Only render rect pipeline for now (others have their own pipelines)
                        if batch.key.pipeline != PipelineId::Rect {
                            continue;
                        }

                        // RFC-R-020 Stage 14: Use dynamic offset to bind per-batch clip
                        let clip_offset = rounded_clip_offsets
                            .get(&batch.clip_state.hash)
                            .copied()
                            .unwrap_or(0);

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

                // Render path draws for this surface
                bg_pass.set_scissor_rect(0, 0, self.physical_width, self.physical_height);
                for (idx, path) in frame_batches.paths.iter().enumerate() {
                    // RFC-HAL-081A: Filter by scene_key
                    if path.scene_key.get() != target_scene_key {
                        continue;
                    }

                    let path_batch = self.path_renderer.batch();
                    if idx < path_batch.draw_commands.len() {
                        let cmd = &path_batch.draw_commands[idx];
                        if let (Some(vb), Some(ib), Some(inst)) = (
                            self.path_renderer.pipeline().vertex_buffer(),
                            self.path_renderer.pipeline().index_buffer(),
                            self.path_renderer.pipeline().instance_buffer(),
                        ) {
                            bg_pass.set_pipeline(self.path_renderer.pipeline().render_pipeline());
                            bg_pass.set_bind_group(0, &self.path_globals_bind_group, &[]);
                            bg_pass.set_bind_group(1, &self.path_clips_bind_group, &[]);
                            bg_pass.set_vertex_buffer(0, vb.slice(..));
                            bg_pass.set_vertex_buffer(1, inst.slice(..));
                            bg_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                            bg_pass.draw_indexed(
                                cmd.start_index..(cmd.start_index + cmd.index_count),
                                0,
                                cmd.instance_id..(cmd.instance_id + 1),
                            );
                        }
                    }
                }
            }
        }

        // ====================================================================
        // RFC-HAL-064 Phase 5: Main Pass (to swapchain)
        //
        // 1. Render all non-text batches to swapchain
        // 2. Render text using background texture for LCD-AA compositing
        //
        // RFC-HAL-081A: Surface-ordered submission - iterate surfaces in
        // stack order and render batches matching each surface's scene_key.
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
            // RFC-HAL-081A: Surface-Ordered Rendering
            //
            // INV-COMP-P04: Surface stack order is authoritative for draw
            // submission. We iterate surfaces in z-order and for each surface,
            // render batches matching that surface's scene_key.
            //
            // Within each surface, batches maintain their z-ordering from
            // the batcher. The surface ordering provides the outer z-grouping.
            // ================================================================

            // RFC-HAL-081A: Single-surface rendering only.
            // This surface→batch filtering is O(S×B) by design.
            // Future multi-surface support (RFC-HAL-081B) requires pre-partitioned per-surface buckets.
            #[cfg(debug_assertions)]
            debug_assert!(
                surface_stack.len() <= 1,
                "RFC-HAL-081A: Multiple surfaces not supported. Current contract enforces single surface."
            );

            // RFC-HAL-081A: Iterate surfaces in z-order (lowest to highest)
            for surface in surface_stack.iter() {
                // Skip hidden surfaces
                if !surface.is_visible() {
                    continue;
                }

                let target_scene_key = surface.scene_key;

                // ============================================================
                // Interleaved Z-Ordered Rendering for this surface
                // ============================================================
                {
                    // Filter rect batches for this surface's scene_key
                    let rect_batches: Vec<_> = frame_batches
                        .batches
                        .iter()
                        .enumerate()
                        .filter(|(_, b)| {
                            b.key.pipeline == PipelineId::Rect
                                && b.scene_key.get() == target_scene_key
                        })
                        .collect();

                    // Filter path indices for this surface's scene_key
                    let path_indices: Vec<usize> = frame_batches
                        .paths
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.scene_key.get() == target_scene_key)
                        .map(|(i, _)| i)
                        .collect();

                    // Get path draw commands
                    let path_batch = self.path_renderer.batch();
                    let path_cmds = &path_batch.draw_commands;

                    let mut rect_idx = 0usize;
                    let mut path_iter_idx = 0usize;

                    // Track current pipeline to minimize switches
                    #[derive(PartialEq, Eq, Clone, Copy)]
                    enum CurrentPipeline {
                        None,
                        Rect,
                        Path,
                    }
                    let mut current_pipeline = CurrentPipeline::None;

                    // Helper: set up rect pipeline if not already active
                    let setup_rect_pipeline =
                        |pass: &mut wgpu::RenderPass<'_>, current: &mut CurrentPipeline| {
                            if *current != CurrentPipeline::Rect {
                                if let (Some(vb), Some(ib)) =
                                    (&self.vertex_buffer, &self.index_buffer)
                                {
                                    pass.set_pipeline(&self.rect_pipeline);
                                    pass.set_vertex_buffer(0, vb.slice(..));
                                    pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                                    pass.set_bind_group(0, &self.rect_globals_bind_group, &[0]);
                                    *current = CurrentPipeline::Rect;
                                }
                            }
                        };

                    // Helper: set up path pipeline if not already active
                    let setup_path_pipeline =
                        |pass: &mut wgpu::RenderPass<'_>, current: &mut CurrentPipeline| {
                            if *current != CurrentPipeline::Path {
                                if let (Some(vb), Some(ib), Some(inst)) = (
                                    self.path_renderer.pipeline().vertex_buffer(),
                                    self.path_renderer.pipeline().index_buffer(),
                                    self.path_renderer.pipeline().instance_buffer(),
                                ) {
                                    pass.set_pipeline(
                                        self.path_renderer.pipeline().render_pipeline(),
                                    );
                                    pass.set_bind_group(0, &self.path_globals_bind_group, &[]);
                                    pass.set_bind_group(1, &self.path_clips_bind_group, &[]);
                                    pass.set_vertex_buffer(0, vb.slice(..));
                                    pass.set_vertex_buffer(1, inst.slice(..));
                                    pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                                    *current = CurrentPipeline::Path;
                                }
                            }
                        };

                    // Two-pointer merge within this surface
                    while rect_idx < rect_batches.len() || path_iter_idx < path_indices.len() {
                        // Get z_index for next rect batch and next path draw
                        let rect_z = rect_batches
                            .get(rect_idx)
                            .map(|(_, b)| b.key.z_layer as u32);
                        let path_z = path_indices
                            .get(path_iter_idx)
                            .and_then(|&pi| frame_batches.paths.get(pi).map(|p| p.z_index));

                        // Decide which to render next (lower z first, rect wins ties)
                        let render_rect = match (rect_z, path_z) {
                            (Some(rz), Some(pz)) => rz <= pz,
                            (Some(_), None) => true,
                            (None, Some(_)) => false,
                            (None, None) => break,
                        };

                        if render_rect {
                            let (_, batch) = rect_batches[rect_idx];
                            rect_idx += 1;

                            setup_rect_pipeline(&mut render_pass, &mut current_pipeline);

                            // Set clip uniform
                            let clip_offset = rounded_clip_offsets
                                .get(&batch.clip_state.hash)
                                .copied()
                                .unwrap_or(0);
                            render_pass.set_bind_group(
                                1,
                                &self.rounded_clip_bind_group,
                                &[clip_offset],
                            );

                            // Set scissor
                            let clip_ref = if batch.clip_state.is_none() {
                                None
                            } else {
                                Some(&batch.clip_state.rect)
                            };
                            let (sx, sy, sw, sh) = self.clip_rect_to_scissor(clip_ref);
                            render_pass.set_scissor_rect(sx, sy, sw, sh);

                            // Draw
                            let start = batch.index_range.start;
                            let end = batch.index_range.end();
                            render_pass.draw_indexed(start..end, 0, 0..1);
                        } else {
                            // Render path
                            let path_idx = path_indices[path_iter_idx];
                            path_iter_idx += 1;

                            if path_idx < path_cmds.len() {
                                let cmd = &path_cmds[path_idx];

                                setup_path_pipeline(&mut render_pass, &mut current_pipeline);

                                // Reset scissor to full viewport for path rendering
                                render_pass.set_scissor_rect(
                                    0,
                                    0,
                                    self.physical_width,
                                    self.physical_height,
                                );

                                // Draw single path
                                render_pass.draw_indexed(
                                    cmd.start_index..(cmd.start_index + cmd.index_count),
                                    0,
                                    cmd.instance_id..(cmd.instance_id + 1),
                                );
                            }
                        }
                    }
                }
            }

            // RFC-HAL-064 Phase 5 + RFC-HAL-029 + RFC-R-020: Render text with LCD-AA
            // Text shader samples background texture for per-channel compositing
            // RFC-R-001 Stage 3: Text scissor path uses TextQuad.clip_rect via clip_rect_to_scissor()
            if let (Some(vb), Some(ib)) = (&self.text_vertex_buffer, &self.text_index_buffer) {
                if !text_quads.is_empty() {
                    render_pass.set_pipeline(&self.text_pipeline.pipeline);
                    // RFC-HAL-085: group(0) = shared Globals, group(1) = text resources
                    render_pass.set_bind_group(0, &self.rect_globals_bind_group, &[0]);
                    render_pass.set_bind_group(1, &self.text_bind_group, &[]);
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

        // RFC-HAL-084: Return command buffer and surface for platform-layer submission
        // INV-RG-013: RenderGraph does not call queue.submit() or surface.present()
        // Note: last_batches is updated in compile(), not here
        RenderOutput {
            command_buffer: encoder.finish(),
            surface_output: compiled.surface_output,
        }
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
                PrimitiveData::RoundedRect {
                    rect,
                    color,
                    radius,
                } => {
                    // RFC-HAL-085/RFC-R-021: RoundedRect routes through rect pipeline.
                    // Corner AA is applied via rounded_clip shader when clip matches rect.
                    // TODO: Per-primitive radius support (currently uses clip-based AA).
                    let _ = radius; // Radius passed to shader via rounded clip uniform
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

    /// RFC-HAL-081B: Clip rect to scissor with explicit target dimensions.
    ///
    /// Same logic as clip_rect_to_scissor but takes dimensions as parameters
    /// for multi-surface support where each target has different dimensions.
    fn clip_rect_to_scissor_for_target(
        clip: Option<&RectF>,
        logical_width: u32,
        logical_height: u32,
        physical_width: u32,
        physical_height: u32,
        scale_factor: f32,
    ) -> (u32, u32, u32, u32) {
        match clip {
            Some(rect) => {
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
                let max_logical_w = (logical_width as f32 - logical_x).max(0.0);
                let max_logical_h = (logical_height as f32 - logical_y).max(0.0);
                let logical_w = rect.width.max(0.0).min(max_logical_w);
                let logical_h = rect.height.max(0.0).min(max_logical_h);

                // Convert to physical pixels for GPU
                let sx = (logical_x * scale_factor).round().max(0.0) as u32;
                let sy = (logical_y * scale_factor).round().max(0.0) as u32;
                let sw = (logical_w * scale_factor).round().max(1.0) as u32;
                let sh = (logical_h * scale_factor).round().max(1.0) as u32;

                // Clamp position to valid range
                let sx = sx.min(physical_width.saturating_sub(1));
                let sy = sy.min(physical_height.saturating_sub(1));

                // Clamp size to fit within render target
                let max_sw = physical_width.saturating_sub(sx);
                let max_sh = physical_height.saturating_sub(sy);
                let sw = sw.min(max_sw).max(1);
                let sh = sh.min(max_sh).max(1);

                #[cfg(debug_assertions)]
                {
                    debug_assert!(
                        sx + sw <= physical_width && sy + sh <= physical_height,
                        "RFC-R-001: scissor rect ({}, {}, {}, {}) exceeds physical bounds ({}, {})",
                        sx,
                        sy,
                        sw,
                        sh,
                        physical_width,
                        physical_height
                    );
                }

                (sx, sy, sw, sh)
            }
            None => (0, 0, physical_width, physical_height),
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

    /// RFC-HAL-084: Build text quads from primitives.
    ///
    /// This is part of the Compile phase - it requires glyph atlas (GPU).
    /// Text primitives contain position/text/font_size/color, and this method
    /// shapes them via text_engine and builds TextQuads with atlas UV coords.
    fn build_text_quads_from_primitives(
        &mut self,
        draw_plan: &crate::renderer::DrawPlan,
    ) -> Vec<TextQuad> {
        let mut text_quads = Vec::new();

        for prim in &draw_plan.primitives {
            if let PrimitiveData::Text {
                position,
                text,
                font_size,
                color,
                backgrounds,
            } = &prim.data
            {
                // Get effective clip rect from primitive's clip state
                let current_clip = if prim.clip_state.is_none() {
                    None
                } else {
                    Some(prim.clip_state.rect)
                };

                // RFC-EXIT-A1: Emit background quads FIRST (selection/caret)
                // Background quads use downsample_u = -1.0 to signal solid color mode
                for bg in backgrounds {
                    let bg_rect = RectF::new(
                        position.x + bg.x_offset,
                        position.y + bg.y_offset,
                        bg.width,
                        bg.height,
                    );
                    text_quads.push(TextQuad {
                        pos: bg_rect,
                        uv: RectF::new(0.0, 0.0, 1.0, 1.0), // Dummy UV (not used)
                        color: bg.color,
                        clip_rect: current_clip,
                        downsample_u: -1.0, // Sentinel: solid color mode
                    });
                }

                // Shape text using TextShaper (rustybuzz)
                let (glyph_run, glyph_keys) = self.text_engine.shape_with_keys(text, *font_size);

                // Get font metrics for baseline calculation
                let metrics = self
                    .text_engine
                    .backend_mut()
                    .font_metrics(*font_size, self.scale_factor);

                // RFC-066 Fix: single-snap model - snap origin ONCE here
                let origin_phys_x = (position.x * self.scale_factor).floor();
                let origin_phys_y = (position.y * self.scale_factor).floor();

                // RFC-HAL-066: Build quad params once per text primitive
                let quad_params = GlyphToQuadParams {
                    origin_phys_x,
                    origin_phys_y,
                    metrics,
                    scale_factor: self.scale_factor,
                    color: *color,
                };

                // Process each glyph (rasterize if needed, build quads)
                for (glyph, key) in glyph_run.glyphs.iter().zip(glyph_keys.iter()) {
                    let atlas_entry = if let Some(entry) = self.glyph_atlas.get(key) {
                        entry
                    } else {
                        // Rasterize glyph via backend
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
                                // Detect atlas texture change and invalidate
                                if self.glyph_atlas.texture_id != self.last_atlas_texture_id {
                                    self.pipeline_generation += 1;
                                    self.last_atlas_texture_id = self.glyph_atlas.texture_id;
                                }
                                entry
                            } else {
                                continue;
                            }
                        } else {
                            continue;
                        }
                    };

                    // Build quad from glyph
                    if let Some(glyph_quad) =
                        build_quad_from_glyph(glyph, &atlas_entry, &quad_params)
                    {
                        text_quads.push(TextQuad {
                            pos: RectF::new(
                                glyph_quad.x,
                                glyph_quad.y,
                                glyph_quad.width,
                                glyph_quad.height,
                            ),
                            uv: atlas_entry.uv_rect,
                            color: *color,
                            clip_rect: current_clip,
                            downsample_u: glyph_quad.downsample_u,
                        });
                    }
                }
            }
        }

        text_quads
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
            &self.text_pipeline.resources_bind_group_layout,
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

    /// RFC-HAL-085: Upload shared Globals to path globals buffer.
    /// Uses same Globals struct as rect pipeline for consistency.
    fn upload_path_globals(&self) {
        let logical_width = self.physical_width as f32 / self.scale_factor;
        let logical_height = self.physical_height as f32 / self.scale_factor;
        let globals = Globals::new(
            logical_width,
            logical_height,
            self.physical_width as f32,
            self.physical_height as f32,
            self.gpu_rounded_clips_enabled,
        );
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

    // ========================================================================
    // RFC-HAL-081B: Multi-Surface Rendering APIs
    // ========================================================================

    /// RFC-HAL-081B: Enable multi-surface rendering mode.
    ///
    /// Creates the render target registry. After calling this, you can register
    /// additional render targets with `register_render_target()`.
    ///
    /// # Note
    ///
    /// This does NOT automatically register the primary surface. If you want
    /// multi-surface rendering, you must register all surfaces explicitly.
    pub fn enable_multi_surface(&mut self) {
        if self.multi_targets.is_none() {
            self.multi_targets = Some(crate::renderer::render_target::RenderTargetRegistry::new());
        }
    }

    /// RFC-HAL-081B: Check if multi-surface mode is enabled.
    pub fn is_multi_surface_enabled(&self) -> bool {
        self.multi_targets.is_some()
    }

    /// RFC-HAL-081B: Create a wgpu::Surface for an additional OS window.
    ///
    /// This is transport infrastructure for multi-window rendering. The returned
    /// surface can be passed to `register_render_target()` to enable rendering
    /// to the window.
    ///
    /// # Arguments
    ///
    /// * `window` - Arc-wrapped winit window handle
    ///
    /// # Returns
    ///
    /// A wgpu::Surface bound to the window, ready for configuration and registration.
    ///
    /// # Panics
    ///
    /// Panics if surface creation fails (e.g., unsupported platform).
    pub fn create_surface_for_window(
        &self,
        window: std::sync::Arc<winit::window::Window>,
    ) -> wgpu::Surface<'static> {
        self.instance
            .create_surface(window)
            .expect("RFC-HAL-081B: Failed to create surface for window")
    }

    /// RFC-HAL-081B: Register a render target for multi-surface rendering.
    ///
    /// # Arguments
    ///
    /// * `surface_id` - The compositor SurfaceId for this target
    /// * `surface` - The WGPU surface (created from OS window handle)
    /// * `physical_size` - (width, height) in physical pixels
    /// * `scale_factor` - HiDPI scale factor
    ///
    /// # Panics
    ///
    /// Panics if multi-surface mode is not enabled. Call `enable_multi_surface()` first.
    pub fn register_render_target(
        &mut self,
        surface_id: crate::compositor::SurfaceId,
        surface: wgpu::Surface<'static>,
        physical_size: (u32, u32),
        scale_factor: f32,
    ) {
        let registry = self
            .multi_targets
            .as_mut()
            .expect("RFC-HAL-081B: Must call enable_multi_surface() before registering targets");

        // Configure the surface with same format as primary
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: self.surface_config.format,
            width: physical_size.0,
            height: physical_size.1,
            present_mode: self.surface_config.present_mode,
            alpha_mode: self.surface_config.alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&self.device, &config);

        let bundle = crate::renderer::render_target::SurfaceBundle::new(
            surface,
            config,
            physical_size,
            scale_factor,
        );
        registry.register(surface_id, bundle);
    }

    /// RFC-HAL-081B: Unregister a render target.
    ///
    /// Returns true if the target was found and removed.
    pub fn unregister_render_target(&mut self, surface_id: crate::compositor::SurfaceId) -> bool {
        if let Some(registry) = &mut self.multi_targets {
            registry.unregister(surface_id).is_some()
        } else {
            false
        }
    }

    /// RFC-HAL-081B: Resize a registered render target.
    ///
    /// # Arguments
    ///
    /// * `surface_id` - The target to resize
    /// * `physical_size` - New (width, height) in physical pixels
    /// * `scale_factor` - New scale factor
    ///
    /// Returns true if the target was found and resized.
    pub fn resize_render_target(
        &mut self,
        surface_id: crate::compositor::SurfaceId,
        physical_size: (u32, u32),
        scale_factor: f32,
    ) -> bool {
        if let Some(registry) = &mut self.multi_targets {
            if let Some(bundle) = registry.get_mut(surface_id) {
                bundle.reconfigure(&self.device, physical_size, scale_factor);
                return true;
            }
        }
        false
    }

    /// RFC-HAL-081B: Get the number of registered render targets.
    pub fn render_target_count(&self) -> usize {
        self.multi_targets.as_ref().map(|r| r.len()).unwrap_or(0)
    }

    /// RFC-HAL-081B: Check if a render target is registered.
    pub fn has_render_target(&self, surface_id: crate::compositor::SurfaceId) -> bool {
        self.multi_targets
            .as_ref()
            .map(|r| r.contains(surface_id))
            .unwrap_or(false)
    }

    /// RFC-HAL-081B: Compile draw plan for multi-surface rendering.
    ///
    /// This is the multi-surface variant of `compile()`. It acquires textures
    /// from all registered render targets that appear in the compositor snapshot.
    ///
    /// # Arguments
    ///
    /// * `draw_plan` - The draw plan with MultiSurfaceContract snapshot
    ///
    /// # Returns
    ///
    /// * `Ok(Some(plan))` - Successfully compiled, ready for render_multi()
    /// * `Ok(None)` - Skipped (unfocused or surface error)
    /// * `Err(e)` - Fatal surface error (out of memory)
    ///
    /// # Panics
    ///
    /// * In debug builds, panics if a SurfaceId from the snapshot has no registered render target
    pub fn compile_multi(
        &mut self,
        draw_plan: &crate::renderer::draw_plan::DrawPlan<crate::compositor::MultiSurfaceContract>,
    ) -> Result<Option<crate::renderer::compiled_draw_plan::MultiTargetDrawPlan>, wgpu::SurfaceError>
    {
        use crate::compositor::Contracted;
        use crate::renderer::compiled_draw_plan::MultiTargetDrawPlan;
        use crate::renderer::render_target::AcquiredTarget;

        // RFC-HAL-082A: Focus gating removed from renderer (sovereignty fix).
        // The renderer is execution-only; "should we render" decisions belong
        // in the App layer where InteractionDomains / focus events live.

        // RFC-HAL-081B: Ensure globals slab can hold all targets from snapshot.
        // No fixed upper bound - grows dynamically to any size until alloc fails.
        // Must happen before borrowing multi_targets to avoid borrow conflicts.
        let required_slots = draw_plan.surface_stack.len();
        self.ensure_globals_slab_capacity(required_slots);

        let registry = self.multi_targets.as_ref().expect(
            "RFC-HAL-081B: Must call enable_multi_surface() and register targets before compile_multi()",
        );

        // RFC-HAL-084: Track compile() invocation for phase ordering enforcement
        #[cfg(debug_assertions)]
        {
            self.last_compile_epoch.set(Some(self.frame_epoch.value()));
            self.compile_consumed.set(false);
        }

        // Acquire textures for each base surface in the snapshot
        // INV-MT-003: Only base surfaces are in the snapshot - enforced by type system
        // (SurfaceStackSnapshot<MultiSurfaceContract> iterates SurfaceDescriptor<BaseSurfaceTag>)
        let mut acquired_targets = Vec::new();
        for surface_desc in draw_plan.surface_stack.iter() {
            let surface_id = surface_desc.id;

            // Get the registered target for this surface
            let bundle = registry.get(surface_id);

            #[cfg(debug_assertions)]
            {
                if bundle.is_none() {
                    panic!(
                        "RFC-HAL-081B: No render target registered for SurfaceId {:?}. \
                         All surfaces in compositor snapshot must have registered targets.",
                        surface_id
                    );
                }
            }

            let bundle = match bundle {
                Some(b) => b,
                None => {
                    // In release builds, skip unregistered targets (graceful degradation)
                    tracing::warn!(
                        "RFC-HAL-081B: Skipping unregistered SurfaceId {:?}",
                        surface_id
                    );
                    continue;
                }
            };

            // Acquire the surface texture
            let surface_output = match bundle.get_current_texture() {
                Ok(output) => output,
                Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                    // Surface needs reconfiguration - skip this frame
                    tracing::warn!(
                        "RFC-HAL-081B: Surface {:?} lost/outdated, skipping",
                        surface_id
                    );
                    return Ok(None);
                }
                Err(wgpu::SurfaceError::Timeout) => {
                    return Ok(None);
                }
                Err(e @ wgpu::SurfaceError::OutOfMemory) => {
                    return Err(e);
                }
                #[allow(unreachable_patterns)]
                Err(e) => {
                    return Err(e);
                }
            };

            // RFC-HAL-081B: Compute offset for this target's globals in the slab buffer
            // Capacity was ensured above via ensure_globals_slab_capacity()
            let target_index = acquired_targets.len();
            let globals_offset = (target_index as u64 * GLOBALS_UNIFORM_ALIGNMENT) as u32;

            // RFC-HAL-081B: Upload this target's globals to its distinct offset
            // This must happen during compile, not render, because all command buffers
            // will be submitted together and must reference different buffer regions.
            let globals = Globals::new(
                bundle.logical_size.0 as f32,
                bundle.logical_size.1 as f32,
                bundle.physical_size.0 as f32,
                bundle.physical_size.1 as f32,
                self.gpu_rounded_clips_enabled,
            );
            // Pad to GLOBALS_UNIFORM_ALIGNMENT bytes
            let mut globals_data = [0u8; GLOBALS_UNIFORM_ALIGNMENT as usize];
            globals_data[..std::mem::size_of::<Globals>()]
                .copy_from_slice(bytemuck::bytes_of(&globals));
            self.queue.write_buffer(
                &self.rect_globals_buffer,
                globals_offset as u64,
                &globals_data,
            );

            acquired_targets.push(AcquiredTarget {
                surface_id,
                surface_output,
                physical_size: bundle.physical_size,
                logical_size: bundle.logical_size,
                scale_factor: bundle.scale_factor,
                globals_offset,
            });
        }

        if acquired_targets.is_empty() {
            return Ok(None);
        }

        // RFC-HAL-040 Stage 7: Validate pipelines before buffer operations
        self.validate_pipelines();

        // Build vertex/index buffers from flattened primitives
        let (vertices, indices) = self.build_buffers_from_primitives_generic(draw_plan);

        // Create FrameBatches for compatibility with existing update logic
        let frame_batches = FrameBatches {
            batches: draw_plan.batches.clone(),
            total_vertices: draw_plan.total_vertices,
            total_indices: draw_plan.total_indices,
            paths: draw_plan.path_draws.clone(),
            path_clips: draw_plan.path_clips.clone(),
        };

        // RFC-HAL-039: Update GPU buffers
        let update = self.build_gpu_update(
            self.last_batches.as_ref(),
            &frame_batches,
            vertices,
            indices,
        );
        self.apply_gpu_update(update);

        // RFC-HAL-084: Build text quads from primitives
        let text_quads = self.build_text_quads_from_primitives_generic(draw_plan);

        // Build and upload text vertex/index buffers
        let (text_vertices, text_indices) = self.build_text_buffers(&text_quads);
        self.update_text_gpu_buffers(&text_vertices, &text_indices);

        // RFC-R-004: Upload path uniforms and prepare path batch
        self.upload_path_globals();
        self.upload_path_clips(&frame_batches);
        self.build_path_batch_from_frame(&frame_batches);
        self.path_renderer.prepare_frame(&self.device, &self.queue);

        // RFC-R-020 Stage 14: Prepare rounded clips
        let rounded_clip_offsets = self.prepare_rounded_clips(&frame_batches);

        // Convert clear color
        let clear_color = wgpu::Color {
            r: draw_plan.clear_color.r as f64,
            g: draw_plan.clear_color.g as f64,
            b: draw_plan.clear_color.b as f64,
            a: draw_plan.clear_color.a as f64,
        };

        // Remember batch layout for next frame diff
        self.last_batches = Some(frame_batches.clone());

        Ok(Some(MultiTargetDrawPlan {
            acquired_targets,
            frame_batches,
            text_quads,
            rounded_clip_offsets,
            clear_color,
            surface_stack: draw_plan.surface_stack.clone(),
            _phase: Contracted::new(),
        }))
    }

    /// RFC-HAL-081B: Generic buffer building for multi-surface DrawPlan.
    fn build_buffers_from_primitives_generic<P: crate::compositor::Contract>(
        &self,
        draw_plan: &crate::renderer::draw_plan::DrawPlan<P>,
    ) -> (Vec<RectVertex>, Vec<u16>) {
        // Same logic as build_buffers_from_primitives, but generic over contract
        let mut vertices = Vec::with_capacity(draw_plan.total_vertices as usize);
        let mut indices = Vec::with_capacity(draw_plan.total_indices as usize);

        for prim in draw_plan.primitives.iter() {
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
                    self.add_rect(rect, fill_color, &mut vertices, &mut indices);
                    let bw = *border_width;
                    if bw > 0.0 {
                        let top = RectF::new(rect.x, rect.y, rect.width, bw);
                        self.add_rect(&top, border_color, &mut vertices, &mut indices);
                        let bottom = RectF::new(rect.x, rect.y + rect.height - bw, rect.width, bw);
                        self.add_rect(&bottom, border_color, &mut vertices, &mut indices);
                        let left = RectF::new(rect.x, rect.y + bw, bw, rect.height - 2.0 * bw);
                        self.add_rect(&left, border_color, &mut vertices, &mut indices);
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
                    self.add_rect(rect, color, &mut vertices, &mut indices);
                }
                PrimitiveData::Text { .. } => {}
                PrimitiveData::Image { .. } => {}
                PrimitiveData::Circle { .. } => {}
                PrimitiveData::Ellipse { .. } => {}
                PrimitiveData::Line { .. } => {}
                PrimitiveData::Polyline { .. } => {}
            }
        }

        (vertices, indices)
    }

    /// RFC-HAL-081B: Generic text quad building for multi-surface DrawPlan.
    ///
    /// Same logic as build_text_quads_from_primitives, but generic over contract.
    fn build_text_quads_from_primitives_generic<P: crate::compositor::Contract>(
        &mut self,
        draw_plan: &crate::renderer::draw_plan::DrawPlan<P>,
    ) -> Vec<TextQuad> {
        let mut text_quads = Vec::new();

        for prim in draw_plan.primitives.iter() {
            if let PrimitiveData::Text {
                position,
                text,
                font_size,
                color,
                backgrounds,
            } = &prim.data
            {
                // Get effective clip rect from primitive's clip state
                let current_clip = if prim.clip_state.is_none() {
                    None
                } else {
                    Some(prim.clip_state.rect)
                };

                // RFC-EXIT-A1: Emit background quads FIRST (selection/caret)
                // Background quads use downsample_u = -1.0 to signal solid color mode
                for bg in backgrounds {
                    let bg_rect = RectF::new(
                        position.x + bg.x_offset,
                        position.y + bg.y_offset,
                        bg.width,
                        bg.height,
                    );
                    text_quads.push(TextQuad {
                        pos: bg_rect,
                        uv: RectF::new(0.0, 0.0, 1.0, 1.0), // Dummy UV (not used)
                        color: bg.color,
                        clip_rect: current_clip,
                        downsample_u: -1.0, // Sentinel: solid color mode
                    });
                }

                // Shape text using TextShaper (rustybuzz)
                let (glyph_run, glyph_keys) = self.text_engine.shape_with_keys(text, *font_size);

                // Get font metrics for baseline calculation
                let metrics = self
                    .text_engine
                    .backend_mut()
                    .font_metrics(*font_size, self.scale_factor);

                // RFC-066 Fix: single-snap model - snap origin ONCE here
                let origin_phys_x = (position.x * self.scale_factor).floor();
                let origin_phys_y = (position.y * self.scale_factor).floor();

                // RFC-HAL-066: Build quad params once per text primitive
                let quad_params = GlyphToQuadParams {
                    origin_phys_x,
                    origin_phys_y,
                    metrics,
                    scale_factor: self.scale_factor,
                    color: *color,
                };

                // Process each glyph (rasterize if needed, build quads)
                for (glyph, key) in glyph_run.glyphs.iter().zip(glyph_keys.iter()) {
                    let atlas_entry = if let Some(entry) = self.glyph_atlas.get(key) {
                        entry
                    } else {
                        // Rasterize glyph via backend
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
                                // Detect atlas texture change and invalidate
                                if self.glyph_atlas.texture_id != self.last_atlas_texture_id {
                                    self.pipeline_generation += 1;
                                    self.last_atlas_texture_id = self.glyph_atlas.texture_id;
                                }
                                entry
                            } else {
                                continue;
                            }
                        } else {
                            continue;
                        }
                    };

                    // Build quad from glyph
                    if let Some(glyph_quad) =
                        build_quad_from_glyph(glyph, &atlas_entry, &quad_params)
                    {
                        text_quads.push(TextQuad {
                            pos: RectF::new(
                                glyph_quad.x,
                                glyph_quad.y,
                                glyph_quad.width,
                                glyph_quad.height,
                            ),
                            uv: atlas_entry.uv_rect,
                            color: *color,
                            clip_rect: current_clip,
                            downsample_u: glyph_quad.downsample_u,
                        });
                    }
                }
            }
        }

        text_quads
    }

    /// RFC-HAL-081B: Render multi-target draw plan.
    ///
    /// Produces one command buffer per render target. The caller must submit
    /// each command buffer and present each surface.
    ///
    /// # Arguments
    ///
    /// * `compiled` - The MultiTargetDrawPlan from compile_multi()
    ///
    /// # Returns
    ///
    /// A vector of MultiTargetRenderOutput, one per target in z-order.
    pub fn render_multi(
        &mut self,
        compiled: crate::renderer::compiled_draw_plan::MultiTargetDrawPlan,
    ) -> Vec<crate::renderer::compiled_draw_plan::MultiTargetRenderOutput> {
        use crate::renderer::compiled_draw_plan::MultiTargetRenderOutput;

        // RFC-HAL-084: Phase ordering enforcement (debug only)
        #[cfg(debug_assertions)]
        {
            let current_epoch = self.frame_epoch.value();
            debug_assert!(
                self.last_compile_epoch.get() == Some(current_epoch),
                "RFC-HAL-084 VIOLATION: render_multi() called without compile_multi() for epoch {}",
                current_epoch
            );
            debug_assert!(
                !self.compile_consumed.get(),
                "RFC-HAL-084 VIOLATION: render_multi() called twice for epoch {}",
                current_epoch
            );
            self.compile_consumed.set(true);
        }

        let mut outputs = Vec::with_capacity(compiled.acquired_targets.len());

        for acquired in compiled.acquired_targets.into_iter() {
            let surface_id = acquired.surface_id;
            let surface_output = acquired.surface_output;
            let logical_size = acquired.logical_size;
            let physical_size = acquired.physical_size;
            let target_scale_factor = acquired.scale_factor;
            let globals_offset = acquired.globals_offset;

            let view = surface_output
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());

            // RFC-HAL-081B: Globals were uploaded to distinct offsets during compile_multi().
            // We just use the pre-computed offset for dynamic uniform binding.

            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some(&format!("Render Encoder (Surface {:?})", surface_id)),
                });

            // Find the scene_key for this surface from the snapshot
            let target_scene_key = compiled
                .surface_stack
                .iter()
                .find(|s| s.id == surface_id)
                .map(|s| s.scene_key)
                .unwrap_or(0);

            // Render batches for this target's scene_key
            self.encode_render_passes_for_target(
                &mut encoder,
                &view,
                target_scene_key,
                &compiled.frame_batches,
                &compiled.text_quads,
                &compiled.rounded_clip_offsets,
                compiled.clear_color,
                globals_offset,
                logical_size,
                physical_size,
                target_scale_factor,
            );

            outputs.push(MultiTargetRenderOutput {
                surface_id,
                command_buffer: encoder.finish(),
                surface_output,
            });
        }

        outputs
    }

    /// RFC-HAL-081B: Encode render passes for a single target.
    ///
    /// This is the core rendering logic, extracted to support both single-surface
    /// and multi-surface modes.
    ///
    /// # Arguments
    ///
    /// * `globals_offset` - Dynamic offset into globals buffer (bytes)
    /// * `logical_size` - Target logical size (width, height)
    /// * `physical_size` - Target physical size (width, height)
    /// * `scale_factor` - Target DPI scale factor
    ///
    /// These dimensions and offset MUST be per-target, not renderer-global, to support
    /// multi-surface rendering with different window sizes/DPIs.
    #[allow(clippy::too_many_arguments)]
    fn encode_render_passes_for_target(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        target_scene_key: u64,
        frame_batches: &FrameBatches,
        text_quads: &[crate::core::scene::TextQuad],
        rounded_clip_offsets: &std::collections::HashMap<u64, u32>,
        clear_color: wgpu::Color,
        globals_offset: u32,
        logical_size: (u32, u32),
        physical_size: (u32, u32),
        scale_factor: f32,
    ) {
        // ====================================================================
        // Background Prepass (non-text batches for LCD-AA)
        // ====================================================================
        {
            let mut bg_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Background Prepass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.text_bg_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            // Render rect batches for this target
            if let (Some(vb), Some(ib)) = (&self.vertex_buffer, &self.index_buffer) {
                bg_pass.set_pipeline(&self.rect_pipeline);
                bg_pass.set_vertex_buffer(0, vb.slice(..));
                bg_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                bg_pass.set_bind_group(0, &self.rect_globals_bind_group, &[globals_offset]);

                for batch in frame_batches.batches.iter() {
                    if batch.scene_key.get() != target_scene_key {
                        continue;
                    }
                    if batch.key.pipeline == crate::renderer::batcher::PipelineId::Text {
                        continue;
                    }
                    if batch.key.pipeline != crate::renderer::batcher::PipelineId::Rect {
                        continue;
                    }

                    let clip_offset = rounded_clip_offsets
                        .get(&batch.clip_state.hash)
                        .copied()
                        .unwrap_or(0);
                    bg_pass.set_bind_group(1, &self.rounded_clip_bind_group, &[clip_offset]);

                    let clip_ref = if batch.clip_state.is_none() {
                        None
                    } else {
                        Some(&batch.clip_state.rect)
                    };
                    let (sx, sy, sw, sh) = Self::clip_rect_to_scissor_for_target(
                        clip_ref,
                        logical_size.0,
                        logical_size.1,
                        physical_size.0,
                        physical_size.1,
                        scale_factor,
                    );
                    bg_pass.set_scissor_rect(sx, sy, sw, sh);

                    let start = batch.index_range.start;
                    let end = batch.index_range.end();
                    bg_pass.draw_indexed(start..end, 0, 0..1);
                }
            }

            // Render path draws for this target
            bg_pass.set_scissor_rect(0, 0, physical_size.0, physical_size.1);
            for (idx, path) in frame_batches.paths.iter().enumerate() {
                if path.scene_key.get() != target_scene_key {
                    continue;
                }

                let path_batch = self.path_renderer.batch();
                if idx < path_batch.draw_commands.len() {
                    let cmd = &path_batch.draw_commands[idx];
                    if let (Some(vb), Some(ib), Some(inst)) = (
                        self.path_renderer.pipeline().vertex_buffer(),
                        self.path_renderer.pipeline().index_buffer(),
                        self.path_renderer.pipeline().instance_buffer(),
                    ) {
                        bg_pass.set_pipeline(self.path_renderer.pipeline().render_pipeline());
                        bg_pass.set_bind_group(0, &self.path_globals_bind_group, &[]);
                        bg_pass.set_bind_group(1, &self.path_clips_bind_group, &[]);
                        bg_pass.set_vertex_buffer(0, vb.slice(..));
                        bg_pass.set_vertex_buffer(1, inst.slice(..));
                        bg_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                        bg_pass.draw_indexed(
                            cmd.start_index..(cmd.start_index + cmd.index_count),
                            0,
                            cmd.instance_id..(cmd.instance_id + 1),
                        );
                    }
                }
            }
        }

        // ====================================================================
        // Main Pass (all content + text with LCD-AA)
        // ====================================================================
        {
            let mut main_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Main Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            // Render rect batches
            if let (Some(vb), Some(ib)) = (&self.vertex_buffer, &self.index_buffer) {
                main_pass.set_pipeline(&self.rect_pipeline);
                main_pass.set_vertex_buffer(0, vb.slice(..));
                main_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                main_pass.set_bind_group(0, &self.rect_globals_bind_group, &[globals_offset]);

                for batch in frame_batches.batches.iter() {
                    if batch.scene_key.get() != target_scene_key {
                        continue;
                    }
                    if batch.key.pipeline == crate::renderer::batcher::PipelineId::Text {
                        continue;
                    }
                    if batch.key.pipeline != crate::renderer::batcher::PipelineId::Rect {
                        continue;
                    }

                    let clip_offset = rounded_clip_offsets
                        .get(&batch.clip_state.hash)
                        .copied()
                        .unwrap_or(0);
                    main_pass.set_bind_group(1, &self.rounded_clip_bind_group, &[clip_offset]);

                    let clip_ref = if batch.clip_state.is_none() {
                        None
                    } else {
                        Some(&batch.clip_state.rect)
                    };
                    let (sx, sy, sw, sh) = Self::clip_rect_to_scissor_for_target(
                        clip_ref,
                        logical_size.0,
                        logical_size.1,
                        physical_size.0,
                        physical_size.1,
                        scale_factor,
                    );
                    main_pass.set_scissor_rect(sx, sy, sw, sh);

                    let start = batch.index_range.start;
                    let end = batch.index_range.end();
                    main_pass.draw_indexed(start..end, 0, 0..1);
                }
            }

            // Render path draws
            for (idx, path) in frame_batches.paths.iter().enumerate() {
                if path.scene_key.get() != target_scene_key {
                    continue;
                }

                let path_batch = self.path_renderer.batch();
                if idx < path_batch.draw_commands.len() {
                    let cmd = &path_batch.draw_commands[idx];
                    if let (Some(vb), Some(ib), Some(inst)) = (
                        self.path_renderer.pipeline().vertex_buffer(),
                        self.path_renderer.pipeline().index_buffer(),
                        self.path_renderer.pipeline().instance_buffer(),
                    ) {
                        main_pass.set_pipeline(self.path_renderer.pipeline().render_pipeline());
                        main_pass.set_bind_group(0, &self.path_globals_bind_group, &[]);
                        main_pass.set_bind_group(1, &self.path_clips_bind_group, &[]);
                        main_pass.set_vertex_buffer(0, vb.slice(..));
                        main_pass.set_vertex_buffer(1, inst.slice(..));
                        main_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                        main_pass.draw_indexed(
                            cmd.start_index..(cmd.start_index + cmd.index_count),
                            0,
                            cmd.instance_id..(cmd.instance_id + 1),
                        );
                    }
                }
            }

            // Render text
            if !text_quads.is_empty() {
                if let (Some(tvb), Some(tib)) = (&self.text_vertex_buffer, &self.text_index_buffer)
                {
                    main_pass.set_pipeline(&self.text_pipeline.pipeline);
                    main_pass.set_vertex_buffer(0, tvb.slice(..));
                    main_pass.set_index_buffer(tib.slice(..), wgpu::IndexFormat::Uint16);
                    main_pass.set_bind_group(0, &self.rect_globals_bind_group, &[globals_offset]);
                    main_pass.set_bind_group(1, &self.text_bind_group, &[]);

                    // TODO: Filter text quads by scene_key when text batching supports it
                    let text_index_count = (text_quads.len() * 6) as u32;
                    main_pass.draw_indexed(0..text_index_count, 0, 0..1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_globals_uniform_layout() {
        // RFC-HAL-085: Globals struct is shared across all pipelines
        let globals = Globals::new(960.0, 540.0, 1920.0, 1080.0, true);
        assert_eq!(globals.surface_size, [1920.0, 1080.0]);
        assert_eq!(globals.flags, 1);
        // Size: mat4x4<f32> (64) + vec2<f32> (8) + f32 (4) + u32 (4) = 80 bytes
        assert_eq!(std::mem::size_of::<Globals>(), 80);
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

    // ========================================================================
    // RFC-HAL-081B: Globals Slab Capacity Growth Tests
    // ========================================================================

    /// RFC-HAL-081B: Verify globals slab capacity growth formula has no arbitrary cap.
    ///
    /// This tests the power-of-two growth logic used by `ensure_globals_slab_capacity()`
    /// without requiring GPU initialization. Ensures >8 targets work without panic.
    #[test]
    fn test_globals_slab_capacity_growth_no_arbitrary_cap() {
        // Helper that mirrors the capacity calculation in ensure_globals_slab_capacity()
        fn compute_new_capacity(required_slots: usize) -> usize {
            required_slots.max(1).next_power_of_two()
        }

        // Test that capacity grows correctly for various target counts
        assert_eq!(compute_new_capacity(1), 1);
        assert_eq!(compute_new_capacity(2), 2);
        assert_eq!(compute_new_capacity(3), 4);
        assert_eq!(compute_new_capacity(4), 4);
        assert_eq!(compute_new_capacity(5), 8);
        assert_eq!(compute_new_capacity(8), 8);

        // Critical: >8 targets must work (was MAX_RENDER_TARGETS limit)
        assert_eq!(compute_new_capacity(9), 16);
        assert_eq!(compute_new_capacity(16), 16);
        assert_eq!(compute_new_capacity(17), 32);
        assert_eq!(compute_new_capacity(32), 32);
        assert_eq!(compute_new_capacity(33), 64);

        // Very large counts should still work (limited only by memory/usize)
        assert_eq!(compute_new_capacity(100), 128);
        assert_eq!(compute_new_capacity(1000), 1024);

        // Verify buffer size calculation doesn't overflow for reasonable counts
        let large_capacity = compute_new_capacity(256);
        let buffer_size = large_capacity as u64 * GLOBALS_UNIFORM_ALIGNMENT;
        assert_eq!(buffer_size, 256 * 256); // 256 slots * 256 bytes/slot = 64KB
    }

    /// RFC-HAL-081B: Verify GLOBALS_UNIFORM_ALIGNMENT is appropriate for dynamic offsets.
    #[test]
    fn test_globals_uniform_alignment() {
        // WGPU requires min_uniform_buffer_offset_alignment of 256 bytes
        assert_eq!(GLOBALS_UNIFORM_ALIGNMENT, 256);

        // Globals struct (80 bytes) must fit within one aligned slot
        assert!(std::mem::size_of::<Globals>() <= GLOBALS_UNIFORM_ALIGNMENT as usize);
    }
}
