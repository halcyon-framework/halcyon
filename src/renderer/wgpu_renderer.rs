// SPEC-HAL-081A: Renderer (frozen contract).

use crate::compositor::SurfaceId;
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
use crate::renderer::batcher::{FrameBatches, PipelineId, PrimitiveData};
use crate::renderer::compiled_draw_plan::MultiTargetRenderOutput;
use crate::renderer::draw_plan::{GradientVertex, RectVertex, ShadowVertex};
use crate::renderer::glyph_atlas::GlyphAtlas;
use crate::renderer::gpu_arena::{GpuResourceArena, GpuResourceId, GpuResourceKind};
use crate::renderer::mesh_cache::MeshCache;
use crate::renderer::path_renderer::PathRenderer;
use crate::renderer::pipelines::path_pipeline::PathVertex;
use crate::renderer::pipelines::text_pipeline::{TextPipeline, create_text_pipeline};
use crate::renderer::staging_pool::StagingBufferPool;
use crate::renderer::text_vertex::TextVertex;
use crate::renderer::vertex::{ImageVertex, SdfRectVertex};
use bytemuck::{Pod, Zeroable};
use std::sync::Arc;

// ============================================================================
// SPEC-R-020 Stage 14: Dynamic Uniform Buffer Constants for Per-Batch Clips
// ============================================================================

/// Maximum number of unique rounded clips per frame.
/// Each clip takes one aligned slot in the uniform buffer.
const MAX_ROUNDED_CLIPS_PER_FRAME: usize = 64;

/// Alignment for uniform buffer dynamic offsets.
/// WGPU's default `min_uniform_buffer_offset_alignment` is 256 bytes.
/// RoundedClipUniform is 64 bytes, so each slot is padded to 256 bytes.
const ROUNDED_CLIP_UNIFORM_ALIGNMENT: u64 = 256;

/// SPEC-HAL-081B: Alignment for globals uniform buffer dynamic offsets.
/// WGPU's default `min_uniform_buffer_offset_alignment` is 256 bytes.
/// Globals is 80 bytes, so each slot is padded to 256 bytes.
const GLOBALS_UNIFORM_ALIGNMENT: u64 = 256;

/// SPEC-HAL-081B: Alignment for path clips storage buffer dynamic offsets.
/// WGPU's default `min_storage_buffer_offset_alignment` is 256 bytes.
/// Each target's clips are padded to this alignment for dynamic offset binding.
const PATH_CLIPS_SLAB_ALIGNMENT: u64 = 256;

/// SPEC-HAL-081B: Swapchain maximum frame latency.
///
/// Controls how many unpresented frames wgpu queues before blocking the next
/// `get_current_texture()` call. Lower values reduce input latency and prevent
/// frame-pacing spikes on high-refresh displays at the cost of reduced
/// CPU/GPU overlap.
///
/// Value of 1: acquire blocks for at most one vsync interval (6.9ms on 144Hz).
pub const SWAPCHAIN_MAX_FRAME_LATENCY: u32 = 1;

/// SPEC-R-013-v2: Shadow shader source.
const SHADOW_SHADER_SRC: &str = include_str!("shaders/shadow.wgsl");

/// SPEC-R-012-v2: Gradient shader source.
const GRADIENT_SHADER_SRC: &str = include_str!("shaders/gradient.wgsl");
/// SPEC-HAL-272: ColorPicker SV shader source.
const COLOR_PICKER_SV_SHADER_SRC: &str = include_str!("shaders/color_picker_sv.wgsl");
/// SPEC-HAL-278: RadialGauge shader source.
const RADIAL_GAUGE_SHADER_SRC: &str = include_str!("shaders/radial_gauge.wgsl");
/// SPEC-R-022: SDF RoundedRect shader source.
const SDF_RECT_SHADER_SRC: &str = include_str!("shaders/sdf_rect.wgsl");

/// SPEC-R-013-v2: Maximum number of unique shadow param sets per frame.
/// Each takes one aligned slot (256 bytes) in the shadow params buffer.
const MAX_SHADOW_PARAMS_PER_FRAME: usize = 64;

/// SPEC-HAL-081B: Per-target slot size for path clips slab buffer.
/// 1024 bytes = 64 ClipRectUniforms (63 actual clips + 1 fullscreen).
/// Must be a multiple of PATH_CLIPS_SLAB_ALIGNMENT.
const PATH_CLIPS_SLOT_SIZE: u64 = 1024;

/// SPEC-HAL-081B: Initial number of per-target slots in path clips slab.
const INITIAL_PATH_CLIPS_SLAB_CAPACITY: u32 = 4;

// ============================================================================
// HAL Debug Logging Helpers
// ============================================================================

/// Check if a HAL debug environment variable is set.
/// Uses a static cache to avoid repeated env var lookups in hot paths.
#[inline]
fn hal_dbg_enabled(var: &str) -> bool {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    static CACHE: OnceLock<Mutex<HashMap<&'static str, bool>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));

    // Fast path: check cache first
    if let Ok(guard) = cache.lock() {
        if let Some(&cached) = guard.get(var) {
            return cached;
        }
    }

    // Slow path: lookup and cache
    let result = std::env::var_os(var).is_some();
    if let Ok(mut guard) = cache.lock() {
        // Intern the string for static lifetime (only for known debug vars)
        let key: &'static str = match var {
            "HAL_DEBUG_FRAME_SIZES" => "HAL_DEBUG_FRAME_SIZES",
            "HAL_DEBUG_PATH_ORDER" => "HAL_DEBUG_PATH_ORDER",
            "HAL_DEBUG_BG_PREPASS" => "HAL_DEBUG_BG_PREPASS",
            _ => return result, // Unknown var, don't cache
        };
        guard.insert(key, result);
    }
    result
}

// RectVertex moved to crate::renderer::draw_plan (SPEC-HAL-084)

// ============================================================================
// SPEC-R-004: Path Pipeline Uniform Types
// ============================================================================

/// Uniform buffer for path pipeline globals.
/// Must match WGSL: struct Globals { viewport_size: vec2<f32>, scale_factor: f32, _padding: f32 }
/// SPEC-R-004 Stage 14: Added scale_factor for transform pipeline.
/// R-010C: Text globals uniform for per-channel LCD subpixel rendering
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct TextGlobalsUniform {
    gamma_r: f32,
    gamma_g: f32,
    gamma_b: f32,
    _pad: f32,
}

// SPEC-HAL-085: PathGlobalsUniform is now replaced by shared Globals struct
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
// SPEC-HAL-085: Global Uniform Types (Shared Across All Pipelines)
// ============================================================================

/// SPEC-HAL-085 Section 6.1: Canonical Global Uniforms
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
    /// Frame time in seconds (SPEC-HAL-041)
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
/// SPEC-HAL-085: Pipeline-specific resources at @group(1) @binding(0)
/// SPEC-R-020 Stage 9: Added precomputed corner zone bounds for GPU optimization
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct RoundedClipUniform {
    /// Clip rectangle in logical coordinates: [x, y, width, height]
    rect_logical: [f32; 4],
    /// Corner radii in logical coordinates: [tl, tr, bl, br]
    radii_logical: [f32; 4],
    /// SPEC-R-020 Stage 9: Precomputed inner safe zone start (local coords)
    /// inner_min.x = max(tl, bl), inner_min.y = max(tl, tr)
    inner_min: [f32; 2],
    /// SPEC-R-020 Stage 9: Precomputed inner safe zone end (local coords)
    /// inner_max.x = width - max(tr, br), inner_max.y = height - max(bl, br)
    inner_max: [f32; 2],
    /// SPEC-R-020 Stage 9: Precomputed outer bounds start (local coords, AA-expanded)
    /// outer_min = [-aa, -aa] where aa = 1.0
    outer_min: [f32; 2],
    /// SPEC-R-020 Stage 9: Precomputed outer bounds end (local coords, AA-expanded)
    /// outer_max = [width + aa, height + aa] where aa = 1.0
    outer_max: [f32; 2],
    /// SPEC-HAL-085: AA radius moved from globals to pipeline-specific
    aa_radius_logical: f32,
    /// Alignment padding to reach 80 bytes (WGSL uniform 16-byte alignment)
    _padding: [f32; 3],
}

impl RoundedClipUniform {
    /// SPEC-R-020 Stage 9+12+13: Construct uniform with CPU-precomputed corner zone bounds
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

/// SPEC-R-013-v2: Shadow pipeline per-batch uniform.
/// Must match WGSL: struct ShadowParams
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct ShadowParamsUniform {
    /// Shape center in logical coordinates
    shape_center: [f32; 2],
    /// Shape half-size in logical coordinates
    shape_half_size: [f32; 2],
    /// Corner radius (logical pixels)
    shape_radius: f32,
    /// Gaussian sigma (logical pixels)
    sigma: f32,
    /// Shadow mode: 0=drop, 1=inner, 2=ring
    mode: u32,
    /// Spread (logical pixels)
    spread: f32,
}

/// SPEC-R-012-v2: Gradient stop for GPU uniform.
/// Must match WGSL: struct GradientStop
/// 32 bytes per stop (vec4 color + f32 offset + 3x padding)
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct GradientStopUniform {
    color: [f32; 4], // linear-space, premultiplied RGBA
    offset: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
}

/// SPEC-R-012-v2: Gradient pipeline per-batch uniform.
/// Must match WGSL: struct GradientParams
/// Total size: 32 (header) + 256 (8 stops × 32) = 288 bytes
/// Padded to 512 bytes per slot for dynamic offset binding (next power of 2 above 288,
/// aligned to 256-byte min_uniform_buffer_offset_alignment).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct GradientParamsUniform {
    rect_origin: [f32; 2],
    rect_size: [f32; 2],
    p0: [f32; 2],
    p1: [f32; 2],
    corner_radius: f32,
    kind: u32,
    stop_count: u32,
    _pad: u32,
    stops: [GradientStopUniform; 8],
}

/// SPEC-HAL-272: Per-instance uniform for the color-picker SV pipeline.
/// Size: 32 bytes (8 × f32). Aligned slot: 256 bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ColorPickerSvParamsUniform {
    rect_origin: [f32; 2],
    rect_size: [f32; 2],
    hue: f32,
    corner_radius: f32,
    _pad: [f32; 2],
}

/// SPEC-HAL-278: Per-instance uniform for the radial gauge pipeline.
/// Size: 240 bytes. Aligned slot: 256 bytes.
/// Zone ranges are vec4 (xy=range, zw=unused) to match WGSL vec4 alignment.
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct RadialGaugeParamsUniform {
    track_color: [f32; 4], // 16 bytes
    fill_color: [f32; 4],  // 16 bytes
    rect_origin: [f32; 2], // 8 bytes
    rect_size: [f32; 2],   // 8 bytes
    fill: f32,             // 4 bytes
    thickness: f32,        // 4 bytes
    start_angle: f32,      // 4 bytes
    sweep_angle: f32,      // 4 bytes
    origin_fill: f32,      // 4 bytes
    zone_count: u32,       // 4 bytes
    mode: u32,             // 4 bytes
    fill_style: u32,       // 0=solid, 1=zone-colored, 2=value-lerp
    zone0_range: [f32; 4], // xy = start, end; zw = 0 (16 bytes)
    zone0_color: [f32; 4], // 16 bytes
    zone1_range: [f32; 4],
    zone1_color: [f32; 4],
    zone2_range: [f32; 4],
    zone2_color: [f32; 4],
    zone3_range: [f32; 4],
    zone3_color: [f32; 4],
    // Tick marks (32 bytes)
    major_divisions: u32,   // 4 @ 208
    minor_per_major: u32,   // 4 @ 212
    tick_length_major: f32, // 4 @ 216
    tick_length_minor: f32, // 4 @ 220
    tick_color: [f32; 4],   // 16 @ 224 — total: 240
}

/// SPEC-R-012-v2: Maximum number of unique gradient param sets per frame.
const MAX_GRADIENT_PARAMS_PER_FRAME: usize = 512;

/// SPEC-R-012-v2: Alignment for gradient params uniform buffer.
/// GradientParamsUniform is 288 bytes. Next aligned boundary at 512 bytes
/// (must be multiple of min_uniform_buffer_offset_alignment = 256).
const GRADIENT_PARAMS_UNIFORM_ALIGNMENT: u64 = 512;

/// SPEC-HAL-272: Maximum number of unique color-picker SV param sets per frame.
const MAX_COLOR_PICKER_SV_PARAMS_PER_FRAME: usize = 64;

/// SPEC-HAL-272: Aligned slot size for color-picker SV params buffer.
/// ColorPickerSvParamsUniform is 32 bytes. Aligned to 256 bytes.
const COLOR_PICKER_SV_PARAMS_UNIFORM_ALIGNMENT: u64 = 256;

/// SPEC-HAL-278: Maximum number of unique radial gauge param sets per frame.
const MAX_RADIAL_GAUGE_PARAMS_PER_FRAME: usize = 64;

/// SPEC-HAL-278: Aligned slot size for radial gauge params buffer.
/// RadialGaugeParamsUniform is 64 bytes (vec4s first for WGSL alignment). Aligned to 256 bytes.
const RADIAL_GAUGE_PARAMS_UNIFORM_ALIGNMENT: u64 = 256;

/// SPEC-HAL-272: Vertex type for the color-picker SV pipeline (position only).
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct ColorPickerSvVertex {
    position: [f32; 2],
}

impl ColorPickerSvVertex {
    fn desc<'a>() -> wgpu::VertexBufferLayout<'a> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ColorPickerSvVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x2,
            }],
        }
    }
}

/// SPEC-HAL-278: Vertex type for the radial gauge pipeline (position only).
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct RadialGaugeVertex {
    position: [f32; 2],
}

impl RadialGaugeVertex {
    fn desc<'a>() -> wgpu::VertexBufferLayout<'a> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<RadialGaugeVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x2,
            }],
        }
    }
}

// ============================================================================
// SPEC-HAL-029: Text Vertex imported from pipelines::text_pipeline
// ============================================================================

/// SPEC-HAL-039: GPU buffer update strategy for a frame.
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
///
/// # Multi-Surface Architecture (SPEC-HAL-081B)
///
/// The renderer operates in multi-surface mode only. All rendering goes through
/// registered render targets via `compile_multi()` / `render_multi()`.
///
/// To render to a window:
/// 1. Create surface: `renderer.create_surface_for_window(window)`
/// 2. Register target: `renderer.register_render_target(surface_id, surface, size, scale)`
/// 3. Build draw plan: `draw_plan_builder.build_multi(&scene, compositor.snapshot_multi())`
/// 4. Compile: `renderer.compile_multi(&draw_plan)`
/// 5. Render: `renderer.render_multi(compiled)`

/// SPEC-HAL-263: Per-texture GPU resource entry.
///
/// Owns all GPU handles for an image texture: Texture + TextureView + BindGroup.
/// Single `image_textures: HashMap<u64, ImageTextureEntry>` is the source of truth.
struct ImageTextureEntry {
    /// Owned texture handle. Some when renderer owns the texture
    /// (register_image_texture / register_image_rgba8_srgb).
    /// None when texture is externally owned (register_image_from_view).
    #[allow(dead_code)]
    _texture: Option<wgpu::Texture>,
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
}

/// SPEC-HAL-295: GPU resource handles for widgets that perform custom rendering.
///
/// Contains Arc-cloned handles to the shared Device and Queue, plus
/// the surface format. Multiple widgets can hold their own GpuResources
/// simultaneously — the Arc clones are cheap and non-exclusive.
///
/// Obtained via `WgpuRenderer::gpu_resources()`.
/// SPEC-HAL-295: Pending texture registration for deferred processing.
///
/// Widgets that create offscreen textures (e.g., Plot) push entries
/// here during layout. The frame loop drains them before compile,
/// calling register_image_from_view or register_image_from_view_nearest.
pub struct PendingImageRegistration {
    pub texture_id: u64,
    pub view: wgpu::TextureView,
    pub nearest: bool,
}

#[derive(Clone)]
pub struct GpuResources {
    pub device: std::sync::Arc<wgpu::Device>,
    pub queue: std::sync::Arc<wgpu::Queue>,
    pub format: wgpu::TextureFormat,
    /// Deferred texture registrations. Widgets push during layout,
    /// frame loop drains before compile.
    pub pending_registrations: std::sync::Arc<std::sync::Mutex<Vec<PendingImageRegistration>>>,
    /// Display scale factor for offscreen texture sizing.
    /// Set by App::run from the window's scale_factor.
    pub scale_factor: f32,
}

pub struct WgpuRenderer {
    // SPEC-HAL-081B: Persistent instance for creating additional surfaces (multi-window)
    instance: wgpu::Instance,
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    // Surface format determined at construction (from adapter capabilities)
    surface_format: wgpu::TextureFormat,
    // Present mode and alpha mode defaults (can be overridden per-target)
    default_present_mode: wgpu::PresentMode,
    default_alpha_mode: wgpu::CompositeAlphaMode,
    rect_pipeline: wgpu::RenderPipeline,
    // SPEC-R-020 Stage 4: Rect pipeline uniform buffers and bind groups
    rect_globals_buffer: wgpu::Buffer,
    rect_globals_bind_group: wgpu::BindGroup,
    // DEBUG: Store layout for per-draw buffer test
    rect_globals_layout: wgpu::BindGroupLayout,
    // SPEC-HAL-081B: Current capacity of globals slab buffer (in aligned slots).
    // Grows dynamically to accommodate any number of render targets.
    globals_slab_capacity: usize,
    rounded_clip_buffer: wgpu::Buffer,
    rounded_clip_bind_group: wgpu::BindGroup,
    // SPEC-R-013-v2: Shadow pipeline
    shadow_pipeline: wgpu::RenderPipeline,
    shadow_params_buffer: wgpu::Buffer,
    shadow_params_bind_group: wgpu::BindGroup,
    shadow_vertex_buffer: Option<wgpu::Buffer>,
    shadow_index_buffer: Option<wgpu::Buffer>,
    shadow_vertex_capacity: u32,
    shadow_index_capacity: u32,
    // SPEC-R-012-v2: Gradient pipeline
    gradient_pipeline: wgpu::RenderPipeline,
    gradient_params_buffer: wgpu::Buffer,
    gradient_params_bind_group: wgpu::BindGroup,
    gradient_vertex_buffer: Option<wgpu::Buffer>,
    gradient_index_buffer: Option<wgpu::Buffer>,
    gradient_vertex_capacity: u32,
    gradient_index_capacity: u32,
    // SPEC-HAL-272: ColorPicker SV pipeline
    color_picker_sv_pipeline: wgpu::RenderPipeline,
    color_picker_sv_params_buffer: wgpu::Buffer,
    color_picker_sv_params_bind_group: wgpu::BindGroup,
    color_picker_sv_vertex_buffer: Option<wgpu::Buffer>,
    color_picker_sv_index_buffer: Option<wgpu::Buffer>,
    color_picker_sv_vertex_capacity: u32,
    color_picker_sv_index_capacity: u32,
    // SPEC-HAL-278: RadialGauge pipeline
    radial_gauge_pipeline: wgpu::RenderPipeline,
    radial_gauge_params_buffer: wgpu::Buffer,
    radial_gauge_params_bind_group: wgpu::BindGroup,
    radial_gauge_vertex_buffer: Option<wgpu::Buffer>,
    radial_gauge_index_buffer: Option<wgpu::Buffer>,
    radial_gauge_vertex_capacity: u32,
    radial_gauge_index_capacity: u32,
    // SPEC-R-022: SDF RoundedRect pipeline
    sdf_rect_pipeline: Option<wgpu::RenderPipeline>,
    sdf_rect_vertex_buffer: Option<wgpu::Buffer>,
    sdf_rect_index_buffer: Option<wgpu::Buffer>,
    sdf_rect_vertex_capacity: u32,
    sdf_rect_index_capacity: u32,
    #[cfg(target_os = "macos")]
    text_engine: BackendTextEngine<CoreTextBackend>,
    #[cfg(target_os = "windows")]
    text_engine: BackendTextEngine<DirectWriteBackend>,
    #[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
    text_engine: BackendTextEngine<FreeTypeBackend>,
    #[cfg(target_arch = "wasm32")]
    text_engine: BackendTextEngine<GlyphonBackend>,

    // SPEC-HAL-039: Persistent batched geometry buffers (rect pipeline)
    vertex_buffer: Option<wgpu::Buffer>,
    index_buffer: Option<wgpu::Buffer>,

    // Capacities in elements (not bytes)
    vertex_capacity: u32,
    index_capacity: u32,

    // SPEC-HAL-263: Dedicated image pipeline geometry buffers
    image_vertex_buffer: Option<wgpu::Buffer>,
    image_index_buffer: Option<wgpu::Buffer>,
    image_vertex_capacity: u32,
    image_index_capacity: u32,

    // SPEC-HAL-263: Image pipeline (texture-sampled quads)
    image_pipeline: wgpu::RenderPipeline,
    image_bind_group_layout: wgpu::BindGroupLayout,
    image_sampler: wgpu::Sampler,
    nearest_sampler: wgpu::Sampler,
    /// SPEC-HAL-263: Per-texture GPU resources (single source of truth).
    /// Each entry owns Texture + TextureView + BindGroup.
    /// Invariant: image_textures.len() == number of registered textures.
    image_textures: std::collections::HashMap<u64, ImageTextureEntry>,
    /// Shared registration queue (same Arc as GpuResources clones)
    pending_registrations: std::sync::Arc<std::sync::Mutex<Vec<PendingImageRegistration>>>,

    // Last frame's batch layout, for SPEC-039 diffing
    last_batches: Option<FrameBatches>,

    // Window focus state - skip rendering when unfocused to avoid macOS 1s throttle
    window_focused: bool,

    // SPEC-R-020 Stage 10: Global toggle for GPU rounded clipping
    gpu_rounded_clips_enabled: bool,

    // SPEC-R-020 Stage 12: AA radius for rounded clips, in logical pixels
    rounded_clip_aa_radius: f32,

    // SPEC-HAL-029: Glyph atlas and text rendering pipeline
    glyph_atlas: GlyphAtlas,
    text_pipeline: TextPipeline,
    // NOTE: text_bind_group is now per-surface, stored in RenderTargetRegistry.
    // This is because bg_view (binding 2) differs per surface.
    text_vertex_buffer: Option<wgpu::Buffer>,
    text_index_buffer: Option<wgpu::Buffer>,
    text_vertex_capacity: u32,
    text_index_capacity: u32,

    // SPEC-HAL-064 Phase 5: Background prepass for LCD-AA compositing
    // NOTE: text_bg_texture/view are now per-surface, stored in RenderTargetRegistry.
    // This eliminates cross-window coupling and max-size waste.
    // Dedicated sampler for background (NOT atlas sampler)
    // Linear filtering, ClampToEdge addressing
    text_bg_sampler: wgpu::Sampler,
    // R-010: Text globals buffer for gamma-aware rendering
    text_globals_buffer: wgpu::Buffer,

    // SPEC-R-004: Path rendering (owns PathPipeline + PathBatchOwned)
    path_renderer: PathRenderer,
    // Bind groups for path rendering
    path_globals_buffer: wgpu::Buffer,
    path_globals_bind_group: wgpu::BindGroup,
    path_clips_buffer: wgpu::Buffer,
    path_clips_bind_group: wgpu::BindGroup,
    /// SPEC-R-004 Stage 13: Current capacity of path clips buffer (in ClipRectUniform count)
    path_clips_capacity: u32,
    /// SPEC-HAL-081B: Number of per-target clip slots in the slab buffer.
    /// Each slot is PATH_CLIPS_SLAB_ALIGNMENT bytes and contains one target's clips.
    path_clips_slab_capacity: u32,

    // SPEC-HAL-264: Vector mesh cache (content-addressed tessellation cache)
    mesh_cache: MeshCache,
    // SPEC-HAL-264: Frame counter for mesh cache LRU eviction
    frame_counter: u64,

    // SPEC-HAL-029: Rasterization counter for debugging
    #[cfg(debug_assertions)]
    rasterization_count: std::cell::Cell<u32>,

    // SPEC-HAL-084: Phase ordering enforcement (debug only).
    // Tracks the epoch at which compile_multi() was last called, and whether render_multi() consumed it.
    // Invariants:
    // - compile_multi() must be called before render_multi() in a frame
    // - render_multi() must not be called twice for the same compile_multi() output
    #[cfg(debug_assertions)]
    last_compile_epoch: std::cell::Cell<Option<u64>>,
    #[cfg(debug_assertions)]
    compile_consumed: std::cell::Cell<bool>,

    // SPEC-HAL-040 Stage 1: Frame Epoch — monotonically increasing per successful GPU frame.
    // This is the canonical source of truth for resource lifetimes in later stages of SPEC-HAL-040.
    frame_epoch: FrameEpoch,

    // SPEC-HAL-040 Stage 2: Unified GPU resource arena for tracking resource lifetimes.
    // This is the central registry for all GPU resources - holds metadata only, not actual handles.
    gpu_arena: GpuResourceArena,

    // SPEC-HAL-040 Stage 4: Staging buffer pool for CPU→GPU uploads.
    // Reuses buffers across frames instead of allocating new ones each time.
    staging_pool: StagingBufferPool,

    // SPEC-HAL-040 Stage 7: Pipeline & BindGroup revalidation tracking.
    // Incremented when any event occurs that may invalidate pipelines/bind groups.
    pipeline_generation: u64,
    // The generation at which pipelines were last validated/rebuilt.
    last_validated_pipeline_generation: u64,
    // Track atlas texture ID to detect when it changes (growth).
    last_atlas_texture_id: GpuResourceId,
    // Track surface format to detect when it changes (reconfigure).
    last_surface_format: wgpu::TextureFormat,

    // ========================================================================
    // SPEC-HAL-081B: Multi-Surface Rendering (Unified Path)
    // ========================================================================
    //
    // All rendering goes through registered render targets.
    // There is no implicit primary surface.
    //
    /// Registry for all render targets.
    multi_targets: crate::renderer::render_target::RenderTargetRegistry,
}

/// SPEC-R-020 Stage 11: Detect if CPU fallback for rounded clips is needed.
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

        // SPEC-R-020 Stage 11: Detect if CPU fallback is needed for this adapter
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

        // SPEC-HAL-081B: Query surface capabilities for format selection.
        // The temporary surface is used only for adapter/format discovery.
        // Actual render targets are registered via register_render_target().
        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        // Store defaults for render target configuration
        let default_present_mode = wgpu::PresentMode::AutoVsync;
        let default_alpha_mode = surface_caps.alpha_modes[0];

        // SPEC-HAL-081B: Drop the temporary surface - all rendering goes through
        // registered render targets. The surface was only used for adapter selection
        // and capability querying.
        drop(surface);

        Self::init_core(
            instance,
            device,
            queue,
            surface_format,
            default_present_mode,
            default_alpha_mode,
            use_cpu_fallback,
            scale_factor,
        )
    }

    /// Create a headless WgpuRenderer without a window or surface.
    ///
    /// Returns `None` if no GPU adapter is available (e.g. headless CI).
    /// The renderer can compile draw plans but cannot present to a surface.
    /// Use `register_headless_render_target()` to register compile-phase targets.
    pub async fn new_headless() -> Option<Self> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            })
            .await
            .ok()?;

        let use_cpu_fallback = should_use_cpu_fallback(&adapter);

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: Default::default(),
                label: None,
                trace: Default::default(),
            })
            .await
            .ok()?;

        let device = Arc::new(device);
        let queue = Arc::new(queue);

        // Headless: use standard sRGB format (no surface caps to query)
        let surface_format = wgpu::TextureFormat::Bgra8UnormSrgb;
        let default_present_mode = wgpu::PresentMode::AutoVsync;
        let default_alpha_mode = wgpu::CompositeAlphaMode::Auto;

        Some(Self::init_core(
            instance,
            device,
            queue,
            surface_format,
            default_present_mode,
            default_alpha_mode,
            use_cpu_fallback,
            1.0,
        ))
    }

    /// Shared initialization core: creates all pipelines, buffers, bind groups, and subsystems.
    ///
    /// Both `new()` and `new_headless()` delegate here after adapter/device creation.
    /// No surface or window state is touched — only GPU pipeline and subsystem setup.
    fn init_core(
        instance: wgpu::Instance,
        device: Arc<wgpu::Device>,
        queue: Arc<wgpu::Queue>,
        surface_format: wgpu::TextureFormat,
        default_present_mode: wgpu::PresentMode,
        default_alpha_mode: wgpu::CompositeAlphaMode,
        use_cpu_fallback: bool,
        scale_factor: f32,
    ) -> Self {
        let (rect_pipeline, rect_globals_layout, rect_rounded_clip_layout) =
            Self::create_rect_pipeline(&device, surface_format);

        // SPEC-HAL-085: Create shared globals buffer (used by all pipelines)
        // SPEC-HAL-081B: Initial capacity of 1 slot (one window), grows dynamically
        // Each target gets its own aligned slot for dynamic offset binding
        const INITIAL_GLOBALS_SLAB_CAPACITY: usize = 1;
        let rect_globals_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Globals Buffer (Multi-Target Slab)"),
            size: INITIAL_GLOBALS_SLAB_CAPACITY as u64 * GLOBALS_UNIFORM_ALIGNMENT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // SPEC-HAL-081B: Bind only one uniform-sized window for dynamic offset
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

        // SPEC-R-020 Stage 14: Create buffer sized for multiple clips with alignment
        // Each clip uses ROUNDED_CLIP_UNIFORM_ALIGNMENT bytes (256), not sizeof(RoundedClipUniform)
        let rounded_clip_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Rounded Clip Buffer"),
            size: MAX_ROUNDED_CLIPS_PER_FRAME as u64 * ROUNDED_CLIP_UNIFORM_ALIGNMENT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // SPEC-R-020 Stage 14: Bind only one uniform-sized window for dynamic offset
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

        // SPEC-HAL-040: Initialize arena and epoch early so GlyphAtlas can register its texture
        let mut gpu_arena = GpuResourceArena::new();
        let frame_epoch = FrameEpoch::zero();

        // SPEC-HAL-029: Create glyph atlas and text pipeline
        // SPEC-HAL-040 Stage 5: Pass arena/epoch for texture registration
        let glyph_atlas = GlyphAtlas::new(&device, 1024, 1024, &mut gpu_arena, frame_epoch);
        // SPEC-HAL-040 Stage 7: Capture texture ID before moving glyph_atlas
        let initial_atlas_texture_id = glyph_atlas.texture_id;
        // SPEC-HAL-085: Text pipeline uses shared globals layout
        let text_pipeline = create_text_pipeline(&device, surface_format, &rect_globals_layout);

        // SPEC-HAL-064 Phase 5: Create dedicated background sampler
        // MUST be separate from atlas sampler - Linear filtering, ClampToEdge
        // NOTE: text_bg_texture/view are now per-surface (RenderTargetRegistry).
        // NOTE: text_bind_group is now per-surface (includes per-surface bg_view).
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

        // SPEC-HAL-103 Stage 3: Bootstrap text engine with SystemUI (falls back to Inter)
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

        // SPEC-R-004: Create path renderer and its bind groups
        let path_renderer = PathRenderer::new(&device, &queue, surface_format);

        // Create globals buffer for path rendering
        // SPEC-HAL-085: Path pipeline uses same Globals struct as rect pipeline
        // SPEC-HAL-081B: Multi-target slab buffer (same as rect globals)
        let path_globals_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Path Globals Buffer (Multi-Target Slab)"),
            size: INITIAL_GLOBALS_SLAB_CAPACITY as u64 * GLOBALS_UNIFORM_ALIGNMENT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // SPEC-HAL-081B: Bind only one uniform-sized window for dynamic offset
        let path_globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Path Globals Bind Group"),
            layout: &path_renderer.pipeline().bind_group_layouts().globals,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &path_globals_buffer,
                    offset: 0,
                    size: Some(
                        std::num::NonZeroU64::new(std::mem::size_of::<Globals>() as u64).unwrap(),
                    ),
                }),
            }],
        });

        // SPEC-R-004 Stage 13: Create clips buffer for path rendering with initial capacity
        // SPEC-HAL-081B: Use slab-style buffer for per-target clips with dynamic offsets
        let path_clips_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Path Clips Buffer (Multi-Target Slab)"),
            size: INITIAL_PATH_CLIPS_SLAB_CAPACITY as u64 * PATH_CLIPS_SLOT_SIZE,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // SPEC-HAL-081B: Bind entire buffer for dynamic offset binding
        let path_clips_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Path Clips Bind Group"),
            layout: &path_renderer.pipeline().bind_group_layouts().clips,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: path_clips_buffer.as_entire_binding(),
            }],
        });

        // SPEC-HAL-263: Create image pipeline and sampler (no dummy texture — SPEC requires
        // debug panic / release skip for missing texture_id, not placeholder rendering)
        let (image_pipeline, image_bind_group_layout) =
            Self::create_image_pipeline(&device, surface_format, &rect_globals_layout);
        let image_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Image Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let nearest_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Nearest Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        // SPEC-R-013-v2: Shadow pipeline
        let (shadow_pipeline, shadow_params_layout) =
            Self::create_shadow_pipeline(&device, surface_format, &rect_globals_layout);

        let shadow_params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Shadow Params Buffer"),
            size: MAX_SHADOW_PARAMS_PER_FRAME as u64 * ROUNDED_CLIP_UNIFORM_ALIGNMENT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let shadow_params_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Shadow Params Bind Group"),
            layout: &shadow_params_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &shadow_params_buffer,
                    offset: 0,
                    size:
                        Some(
                            std::num::NonZeroU64::new(
                                std::mem::size_of::<ShadowParamsUniform>() as u64
                            )
                            .unwrap(),
                        ),
                }),
            }],
        });

        // SPEC-R-012-v2: Gradient pipeline
        let (gradient_pipeline, gradient_params_layout) =
            Self::create_gradient_pipeline(&device, surface_format, &rect_globals_layout);

        let gradient_params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Gradient Params Buffer"),
            size: MAX_GRADIENT_PARAMS_PER_FRAME as u64 * GRADIENT_PARAMS_UNIFORM_ALIGNMENT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let gradient_params_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Gradient Params Bind Group"),
            layout: &gradient_params_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &gradient_params_buffer,
                    offset: 0,
                    size: Some(
                        std::num::NonZeroU64::new(
                            std::mem::size_of::<GradientParamsUniform>() as u64
                        )
                        .unwrap(),
                    ),
                }),
            }],
        });

        // SPEC-HAL-272: ColorPicker SV pipeline
        let (color_picker_sv_pipeline, color_picker_sv_params_layout) =
            Self::create_color_picker_sv_pipeline(&device, surface_format, &rect_globals_layout);

        let color_picker_sv_params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ColorPicker SV Params Buffer"),
            size: MAX_COLOR_PICKER_SV_PARAMS_PER_FRAME as u64
                * COLOR_PICKER_SV_PARAMS_UNIFORM_ALIGNMENT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let color_picker_sv_params_bind_group =
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ColorPicker SV Params Bind Group"),
                layout: &color_picker_sv_params_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &color_picker_sv_params_buffer,
                        offset: 0,
                        size: Some(
                            std::num::NonZeroU64::new(
                                std::mem::size_of::<ColorPickerSvParamsUniform>() as u64,
                            )
                            .unwrap(),
                        ),
                    }),
                }],
            });

        // SPEC-HAL-278: RadialGauge pipeline
        let (radial_gauge_pipeline, radial_gauge_params_layout) =
            Self::create_radial_gauge_pipeline(&device, surface_format, &rect_globals_layout);

        let radial_gauge_params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("RadialGauge Params Buffer"),
            size: MAX_RADIAL_GAUGE_PARAMS_PER_FRAME as u64 * RADIAL_GAUGE_PARAMS_UNIFORM_ALIGNMENT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let radial_gauge_params_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("RadialGauge Params Bind Group"),
            layout: &radial_gauge_params_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &radial_gauge_params_buffer,
                    offset: 0,
                    size: Some(
                        std::num::NonZeroU64::new(
                            std::mem::size_of::<RadialGaugeParamsUniform>() as u64
                        )
                        .unwrap(),
                    ),
                }),
            }],
        });

        // SPEC-R-022: SDF RoundedRect pipeline
        let sdf_rect_pipeline =
            Self::create_sdf_rect_pipeline(&device, surface_format, &rect_globals_layout);

        Self {
            instance,
            device,
            queue,
            surface_format,
            default_present_mode,
            default_alpha_mode,
            rect_pipeline,
            rect_globals_buffer,
            rect_globals_bind_group,
            rect_globals_layout,
            globals_slab_capacity: INITIAL_GLOBALS_SLAB_CAPACITY,
            rounded_clip_buffer,
            rounded_clip_bind_group,
            shadow_pipeline,
            shadow_params_buffer,
            shadow_params_bind_group,
            shadow_vertex_buffer: None,
            shadow_index_buffer: None,
            shadow_vertex_capacity: 0,
            shadow_index_capacity: 0,
            gradient_pipeline,
            gradient_params_buffer,
            gradient_params_bind_group,
            gradient_vertex_buffer: None,
            gradient_index_buffer: None,
            gradient_vertex_capacity: 0,
            gradient_index_capacity: 0,
            color_picker_sv_pipeline,
            color_picker_sv_params_buffer,
            color_picker_sv_params_bind_group,
            color_picker_sv_vertex_buffer: None,
            color_picker_sv_index_buffer: None,
            color_picker_sv_vertex_capacity: 0,
            color_picker_sv_index_capacity: 0,
            radial_gauge_pipeline,
            radial_gauge_params_buffer,
            radial_gauge_params_bind_group,
            radial_gauge_vertex_buffer: None,
            radial_gauge_index_buffer: None,
            radial_gauge_vertex_capacity: 0,
            radial_gauge_index_capacity: 0,
            sdf_rect_pipeline: Some(sdf_rect_pipeline),
            sdf_rect_vertex_buffer: None,
            sdf_rect_index_buffer: None,
            sdf_rect_vertex_capacity: 0,
            sdf_rect_index_capacity: 0,
            text_engine,
            vertex_buffer: None,
            index_buffer: None,
            vertex_capacity: 0,
            index_capacity: 0,
            image_vertex_buffer: None,
            image_index_buffer: None,
            image_vertex_capacity: 0,
            image_index_capacity: 0,
            image_pipeline,
            image_bind_group_layout,
            image_sampler,
            nearest_sampler,
            image_textures: std::collections::HashMap::new(),
            pending_registrations: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            last_batches: None,
            window_focused: true,
            gpu_rounded_clips_enabled: !use_cpu_fallback, // SPEC-R-020 Stage 10+11: Disabled on fallback
            rounded_clip_aa_radius: 1.0,                  // SPEC-R-020 Stage 12: Default AA radius
            glyph_atlas,
            text_pipeline,
            // NOTE: text_bind_group is now per-surface (RenderTargetRegistry)
            text_vertex_buffer: None,
            text_index_buffer: None,
            text_vertex_capacity: 0,
            text_index_capacity: 0,
            // SPEC-HAL-064 Phase 5: Background sampler only (texture/view per-surface)
            text_bg_sampler,
            // R-010: Text globals buffer
            text_globals_buffer,
            path_renderer,
            path_globals_buffer,
            path_globals_bind_group,
            path_clips_buffer,
            path_clips_bind_group,
            path_clips_capacity: (PATH_CLIPS_SLOT_SIZE
                / std::mem::size_of::<ClipRectUniform>() as u64)
                as u32,
            path_clips_slab_capacity: INITIAL_PATH_CLIPS_SLAB_CAPACITY,
            mesh_cache: MeshCache::new(),
            frame_counter: 0,
            #[cfg(debug_assertions)]
            rasterization_count: std::cell::Cell::new(0),
            #[cfg(debug_assertions)]
            last_compile_epoch: std::cell::Cell::new(None),
            #[cfg(debug_assertions)]
            compile_consumed: std::cell::Cell::new(true),
            // SPEC-HAL-040: Use arena/epoch created earlier (glyph atlas texture already registered)
            frame_epoch,
            gpu_arena,
            // SPEC-HAL-040 Stage 4: Initialize empty staging buffer pool
            staging_pool: StagingBufferPool::new(),
            // SPEC-HAL-040 Stage 7: Pipeline revalidation tracking
            pipeline_generation: 0,
            last_validated_pipeline_generation: 0,
            last_atlas_texture_id: initial_atlas_texture_id,
            last_surface_format: surface_format,
            // SPEC-HAL-081B: Multi-surface is the only mode
            multi_targets: crate::renderer::render_target::RenderTargetRegistry::new(),
        }
    }

    /// Register a headless render target (no wgpu::Surface).
    ///
    /// Provides compile-phase metadata only. Cannot be used for rendering.
    /// Useful for testing compile_multi without a real window.
    pub fn register_headless_render_target(
        &mut self,
        surface_id: SurfaceId,
        physical_size: (u32, u32),
        scale_factor: f32,
    ) -> Result<(), crate::renderer::render_target::RenderTargetError> {
        self.multi_targets
            .register_headless(surface_id, physical_size, scale_factor)
    }

    fn create_rect_pipeline(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> (
        wgpu::RenderPipeline,
        wgpu::BindGroupLayout,
        wgpu::BindGroupLayout,
    ) {
        // SPEC-R-020 Stage 4: Create bind group layouts for rect pipeline uniforms
        // SPEC-HAL-081B: Enable dynamic offset for per-target globals in multi-surface mode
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

        // SPEC-R-020 Stage 14: Enable dynamic offsets for per-batch clip binding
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

    /// SPEC-HAL-263: Create image pipeline with texture+sampler bind group.
    ///
    /// Bind group layout:
    /// - group(0) = Globals (shared with rect, passed as `globals_layout`)
    /// - group(1) = image_tex (texture_2d) + image_sampler (sampler)
    ///
    /// Vertex layout: ImageVertex (position + uv + color)
    fn create_image_pipeline(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        globals_layout: &wgpu::BindGroupLayout,
    ) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
        // group(1): texture + sampler + rounded_clip_ubo (SPEC-HAL-263 Section 6.1)
        let image_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Image Bind Group Layout"),
                entries: &[
                    // @binding(0) image_tex: texture_2d<f32>
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    // @binding(1) image_sampler: sampler
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    // @binding(2) rounded_clip: uniform with dynamic offset
                    // Same model as Rect pipeline (SPEC-HAL-263 Section 6.1)
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: true,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Image Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/image.wgsl").into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Image Pipeline Layout"),
            bind_group_layouts: &[globals_layout, &image_bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Image Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[ImageVertex::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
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

        (pipeline, image_bind_group_layout)
    }

    /// SPEC-R-013-v2: Create shadow pipeline.
    ///
    /// Bind group layout:
    ///   group(0) = Globals (shared, reused from rect pipeline)
    ///   group(1) = ShadowParams uniform with dynamic offset (per-batch)
    ///
    /// Vertex layout: ShadowVertex (position + color + shadow_offset)
    fn create_shadow_pipeline(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        globals_layout: &wgpu::BindGroupLayout,
    ) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
        let shadow_params_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Shadow Params Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Shadow Shader"),
            source: wgpu::ShaderSource::Wgsl(SHADOW_SHADER_SRC.into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Shadow Pipeline Layout"),
            bind_group_layouts: &[globals_layout, &shadow_params_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Shadow Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[ShadowVertex::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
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

        (pipeline, shadow_params_layout)
    }

    /// SPEC-R-012-v2: Create gradient pipeline.
    ///
    /// Bind group layout:
    ///   group(0) = Globals (shared)
    ///   group(1) = GradientParams uniform with dynamic offset (per-batch)
    ///
    /// Vertex layout: GradientVertex (position only)
    fn create_gradient_pipeline(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        globals_layout: &wgpu::BindGroupLayout,
    ) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
        let gradient_params_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Gradient Params Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Gradient Shader"),
            source: wgpu::ShaderSource::Wgsl(GRADIENT_SHADER_SRC.into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Gradient Pipeline Layout"),
            bind_group_layouts: &[globals_layout, &gradient_params_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Gradient Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[GradientVertex::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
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

        (pipeline, gradient_params_layout)
    }

    fn create_color_picker_sv_pipeline(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        rect_globals_layout: &wgpu::BindGroupLayout,
    ) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ColorPicker SV Shader"),
            source: wgpu::ShaderSource::Wgsl(COLOR_PICKER_SV_SHADER_SRC.into()),
        });

        let params_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ColorPicker SV Params Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: Some(
                            std::num::NonZeroU64::new(
                                std::mem::size_of::<ColorPickerSvParamsUniform>() as u64,
                            )
                            .unwrap(),
                        ),
                    },
                    count: None,
                }],
            });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ColorPicker SV Pipeline Layout"),
            bind_group_layouts: &[rect_globals_layout, &params_bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ColorPicker SV Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[ColorPickerSvVertex::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent::OVER,
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        (pipeline, params_bind_group_layout)
    }

    /// SPEC-HAL-278: Create the radial gauge render pipeline.
    fn create_radial_gauge_pipeline(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        rect_globals_layout: &wgpu::BindGroupLayout,
    ) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("RadialGauge Shader"),
            source: wgpu::ShaderSource::Wgsl(RADIAL_GAUGE_SHADER_SRC.into()),
        });

        let params_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("RadialGauge Params Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: Some(
                            std::num::NonZeroU64::new(
                                std::mem::size_of::<RadialGaugeParamsUniform>() as u64,
                            )
                            .unwrap(),
                        ),
                    },
                    count: None,
                }],
            });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("RadialGauge Pipeline Layout"),
            bind_group_layouts: &[rect_globals_layout, &params_bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("RadialGauge Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[RadialGaugeVertex::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent::OVER,
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        (pipeline, params_bind_group_layout)
    }

    /// SPEC-HAL-263: Create a bind group for a specific image texture.
    ///
    /// Each per-texture bind group contains:
    /// - binding(0): texture_view for this texture_id
    /// - binding(1): shared image sampler
    /// - binding(2): shared rounded_clip_buffer (dynamic offset per batch)
    fn create_image_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        texture_view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        rounded_clip_buffer: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Image Bind Group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: rounded_clip_buffer,
                        offset: 0,
                        size: Some(
                            std::num::NonZeroU64::new(
                                std::mem::size_of::<RoundedClipUniform>() as u64
                            )
                            .unwrap(),
                        ),
                    }),
                },
            ],
        })
    }

    // NOTE: create_bg_texture removed - BG texture creation is now per-surface
    // in RenderTargetRegistry::ensure_bg_attachment()

    /// SPEC-HAL-064 Phase 5: Create bind group for text pipeline with 4 bindings.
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

    /// SPEC-R-020 Stage 10: Enable or disable GPU rounded clipping globally.
    ///
    /// When disabled, the shader takes a trivial pass-through path and clipping
    /// degenerates to scissor-only (using existing scissor logic).
    ///
    /// Default is `true` (enabled).
    pub fn set_gpu_rounded_clips_enabled(&mut self, enabled: bool) {
        self.gpu_rounded_clips_enabled = enabled;
    }

    /// SPEC-R-020 Stage 12: Set AA radius for GPU rounded clips (in logical pixels).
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

    /// SPEC-HAL-040 Stage 7: Central pipeline/bind group validation.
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
    /// Called once per frame at the start of compile_multi(), before encoding passes.
    fn validate_pipelines(&mut self) {
        let validate_start = std::time::Instant::now();

        // INV-RESIZE-BG-FIRST: ALWAYS ensure BG attachments are sized correctly.
        // This runs every frame but is cheap (just size comparison) when no resize occurred.
        // BG attachments are size-dependent; pipelines are format-dependent.
        // Decoupling these prevents expensive pipeline rebuilds on every resize.
        let surface_ids: Vec<_> = self.multi_targets.surface_ids().collect();
        for surface_id in surface_ids {
            let size_px = self
                .multi_targets
                .configured_size_px(surface_id)
                .unwrap_or((1, 1));

            let bg_start = std::time::Instant::now();
            let recreated = self
                .multi_targets
                .ensure_bg_attachment(surface_id, &self.device, self.surface_format, size_px)
                .unwrap_or(false);
            let bg_us = bg_start.elapsed().as_micros();

            // Create text bind group if BG was (re)created OR bind group is missing
            let needs_bind_group =
                recreated || self.multi_targets.get_text_bind_group(surface_id).is_none();

            if needs_bind_group {
                let bind_start = std::time::Instant::now();
                if let Some(bg_view) = self.multi_targets.get_bg_view(surface_id) {
                    let bind_group = Self::create_text_bind_group(
                        &self.device,
                        &self.text_pipeline.resources_bind_group_layout,
                        &self.glyph_atlas,
                        bg_view,
                        &self.text_bg_sampler,
                        &self.text_globals_buffer,
                    );
                    let _ = self
                        .multi_targets
                        .set_text_bind_group(surface_id, bind_group);
                }
                let bind_us = bind_start.elapsed().as_micros();
                tracing::debug!(
                    surface = surface_id.raw(),
                    recreated,
                    bg_us,
                    bind_us,
                    size_w = size_px.0,
                    size_h = size_px.1,
                    "validate_pipelines: BG recreated + bind group"
                );
            } else if bg_us > 10 {
                tracing::trace!(
                    surface = surface_id.raw(),
                    bg_us,
                    "validate_pipelines: BG check (no recreate)"
                );
            }
        }

        // Pipeline/bind group recreation is format-dependent, not size-dependent.
        // Only rebuild when format actually changes.
        if self.last_validated_pipeline_generation == self.pipeline_generation {
            let total_us = validate_start.elapsed().as_micros();
            if total_us > 50 {
                tracing::debug!(
                    total_us,
                    gen = self.pipeline_generation,
                    "validate_pipelines: early exit (no gen change)"
                );
            }
            return; // Pipelines up to date
        }

        tracing::debug!(
            old_gen = self.last_validated_pipeline_generation,
            new_gen = self.pipeline_generation,
            "validate_pipelines: PIPELINE REBUILD triggered"
        );

        // Rebuild rect pipeline with current surface format
        let (rect_pipeline, rect_globals_layout, rect_rounded_clip_layout) =
            Self::create_rect_pipeline(&self.device, self.surface_format);
        self.rect_pipeline = rect_pipeline;
        self.rect_globals_layout = rect_globals_layout;

        // SPEC-R-020 Stage 4: Recreate rect bind groups with new layouts
        // SPEC-HAL-081B: Bind only one uniform-sized window for dynamic offset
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

        // SPEC-R-020 Stage 14: Bind only one uniform-sized window for dynamic offset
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

        // SPEC-HAL-085: Rebuild text pipeline with shared globals layout
        self.text_pipeline =
            create_text_pipeline(&self.device, self.surface_format, &self.rect_globals_layout);

        // SPEC-HAL-263: Rebuild image pipeline with shared globals layout
        let (image_pipeline, image_bind_group_layout) = Self::create_image_pipeline(
            &self.device,
            self.surface_format,
            &self.rect_globals_layout,
        );
        self.image_pipeline = image_pipeline;
        self.image_bind_group_layout = image_bind_group_layout;
        // SPEC-HAL-263 Section 10: Device loss / format change invalidates all GPU resources.
        // Clear entire image_textures — textures and bind groups are both invalid.
        // Callers must re-register via register_image_rgba8_srgb().
        self.image_textures.clear();
        // INV-VMP-008: Device loss invalidates all cached meshes.
        self.mesh_cache.clear();

        // SPEC-HAL-081B: Per-surface BG attachment management
        // Each surface gets its own BG texture sized to its configured physical size.
        // This eliminates cross-window coupling and max-size waste.
        let surface_ids: Vec<_> = self.multi_targets.surface_ids().collect();
        for surface_id in surface_ids {
            // Get this surface's configured size
            let size_px = self
                .multi_targets
                .configured_size_px(surface_id)
                .unwrap_or((1, 1));

            // Ensure BG attachment exists and matches size/format
            let recreated = self
                .multi_targets
                .ensure_bg_attachment(surface_id, &self.device, self.surface_format, size_px)
                .unwrap_or(false);

            // If BG attachment was (re)created, or text_bind_group is missing, create it
            let needs_bind_group =
                recreated || self.multi_targets.get_text_bind_group(surface_id).is_none();

            if needs_bind_group {
                if let Some(bg_view) = self.multi_targets.get_bg_view(surface_id) {
                    let bind_group = Self::create_text_bind_group(
                        &self.device,
                        &self.text_pipeline.resources_bind_group_layout,
                        &self.glyph_atlas,
                        bg_view,
                        &self.text_bg_sampler,
                        &self.text_globals_buffer,
                    );
                    let _ = self
                        .multi_targets
                        .set_text_bind_group(surface_id, bind_group);
                }
            }

            // Debug assertion: per-surface BG matches configured size
            #[cfg(debug_assertions)]
            {
                if let Some(bg_size) = self.multi_targets.get_bg_size(surface_id) {
                    debug_assert!(
                        bg_size == size_px,
                        "INV-RENDER-PER-SURFACE-BG: surface {:?} bg_size {:?} != configured_size {:?}",
                        surface_id,
                        bg_size,
                        size_px
                    );
                }
            }
        }

        // Update tracking
        self.last_surface_format = self.surface_format;
        self.last_validated_pipeline_generation = self.pipeline_generation;

        let total_us = validate_start.elapsed().as_micros();
        tracing::debug!(
            total_us,
            gen = self.pipeline_generation,
            "validate_pipelines: FULL REBUILD complete"
        );
    }

    /// Set window focus state.
    ///
    /// SPEC-HAL-082A: The renderer does NOT use this to gate rendering.
    /// This is provided for the App layer to query via `is_focused()` when
    /// deciding whether to call compile/render (e.g., to avoid macOS 1-second
    /// throttle on `get_current_texture()` when unfocused).
    pub fn set_focused(&mut self, focused: bool) {
        self.window_focused = focused;
    }

    /// Returns whether the window is currently focused.
    ///
    /// SPEC-HAL-082A: The renderer is execution-only and does not use this
    /// internally. The App layer should check this before calling compile/render.
    pub fn is_focused(&self) -> bool {
        self.window_focused
    }

    /// SPEC-HAL-081B: Ensure globals slab buffer can hold at least `required_slots` targets.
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
            "SPEC-HAL-081B: Growing globals slab {} -> {} slots",
            self.globals_slab_capacity,
            new_capacity
        );

        let new_size = new_capacity as u64 * GLOBALS_UNIFORM_ALIGNMENT;

        // Reallocate rect globals buffer
        self.rect_globals_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Globals Buffer (Multi-Target Slab)"),
            size: new_size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Recreate rect globals bind group to reference new buffer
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

        // SPEC-HAL-081B: Also grow path globals buffer (same multi-target slab)
        self.path_globals_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Path Globals Buffer (Multi-Target Slab)"),
            size: new_size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Recreate path globals bind group to reference new buffer
        self.path_globals_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Path Globals Bind Group"),
            layout: &self.path_renderer.pipeline().bind_group_layouts().globals,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &self.path_globals_buffer,
                    offset: 0,
                    size: Some(
                        std::num::NonZeroU64::new(std::mem::size_of::<Globals>() as u64).unwrap(),
                    ),
                }),
            }],
        });

        self.globals_slab_capacity = new_capacity;
    }

    /// SPEC-HAL-081B: Ensure path clips slab buffer has capacity for the given number of targets.
    fn ensure_path_clips_slab_capacity(&mut self, required_slots: usize) {
        if required_slots <= self.path_clips_slab_capacity as usize {
            return;
        }

        // Grow to next power of 2 (minimum 1)
        let new_capacity = required_slots.max(1).next_power_of_two() as u32;

        tracing::debug!(
            "SPEC-HAL-081B: Growing path clips slab {} -> {} slots",
            self.path_clips_slab_capacity,
            new_capacity
        );

        let new_size = new_capacity as u64 * PATH_CLIPS_SLOT_SIZE;

        // Reallocate path clips buffer
        self.path_clips_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Path Clips Buffer (Multi-Target Slab)"),
            size: new_size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Recreate path clips bind group to reference new buffer
        self.path_clips_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Path Clips Bind Group"),
            layout: &self.path_renderer.pipeline().bind_group_layouts().clips,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: self.path_clips_buffer.as_entire_binding(),
            }],
        });

        self.path_clips_slab_capacity = new_capacity;
    }

    /// SPEC-HAL-084: Advance frame epoch after successful GPU submission.
    ///
    /// This MUST be called by the platform layer after:
    /// 1. queue.submit() with the command buffer
    /// 2. surface_output.present()
    ///
    /// # SPEC-HAL-040 Semantics
    ///
    /// - Epoch advances exactly once per successful GPU frame
    /// - Epoch is the canonical source of truth for resource lifetimes
    /// - Metadata GC runs after epoch advancement
    pub fn advance_frame(&mut self) {
        // SPEC-HAL-040 Stage 1: Advance epoch exactly once per successful GPU frame.
        self.frame_epoch = self.frame_epoch.next();

        // SPEC-HAL-040 Stage 3: Run metadata GC after advancing epoch.
        // Removes metadata entries whose destruction epoch has matured.
        self.gpu_arena.collect_garbage(self.frame_epoch);

        // SPEC-HAL-264: Evict stale mesh cache entries.
        // Paths with changing data (sparklines, animated shapes) generate new
        // cache keys every frame. Without eviction, the cache grows unboundedly.
        self.frame_counter += 1;
        self.mesh_cache.evict_stale(self.frame_counter, 120, 64);
    }

    /// SPEC-HAL-264: Access the mesh cache for passing to DrawPlanBuilder::build_multi().
    /// INV-VMP-001: MeshCache is renderer-owned.
    pub fn mesh_cache(&mut self) -> &mut MeshCache {
        &mut self.mesh_cache
    }

    /// SPEC-HAL-264: Current frame counter for mesh cache LRU tracking.
    pub fn frame_counter(&self) -> u64 {
        self.frame_counter
    }

    /// SPEC-HAL-084 / INV-RG-013: Submit a rendered output and present it.
    ///
    /// Submits the command buffer to the GPU queue and presents the surface texture.
    /// This replaces direct queue access — the renderer owns all GPU handle interactions.
    pub fn submit_and_present(&self, output: MultiTargetRenderOutput) {
        self.queue.submit(std::iter::once(output.command_buffer));
        output.surface_output.present();
    }

    /// SPEC-HAL-081B: Clip rect to scissor with explicit target dimensions.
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
                        "SPEC-R-001: scissor input position must be finite, got ({}, {})",
                        rect.x,
                        rect.y
                    );
                    debug_assert!(
                        rect.width.is_finite() && rect.height.is_finite(),
                        "SPEC-R-001: scissor input size must be finite, got ({}, {})",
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
                        "SPEC-R-001: scissor rect ({}, {}, {}, {}) exceeds physical bounds ({}, {})",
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

    /// SPEC-HAL-039: Decide whether we can reuse GPU buffers or must rebuild.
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

    /// SPEC-HAL-039: Apply a GPU update to persistent buffers.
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

    /// SPEC-HAL-029: Build text vertex and index buffers from text quads.
    /// SPEC-HAL-064 Phase 5: Now computes screen_uv on CPU for pixel-perfect background sampling.
    /// INV-SIZE-001: Takes explicit parameters for per-target rendering.
    fn build_text_buffers(
        text_quads: &[TextQuad],
        scale_factor: f32,
        physical_width: u32,
        physical_height: u32,
    ) -> (Vec<TextVertex>, Vec<u16>) {
        let mut vertices = Vec::with_capacity(text_quads.len() * 4);
        let mut indices = Vec::with_capacity(text_quads.len() * 6);

        let phys_w = physical_width as f32;
        let phys_h = physical_height as f32;

        for quad in text_quads {
            // Use text_quad_to_ndc_for_target for pixel-perfect text rendering
            // This converts using physical dimensions to avoid rounding errors
            let (x0, y0, x1, y1) = Self::text_quad_to_ndc_for_target(
                &quad.pos,
                scale_factor,
                physical_width,
                physical_height,
            );
            let base = vertices.len() as u16;
            let color_array = [quad.color.r, quad.color.g, quad.color.b, quad.color.a];

            // UV coordinates (atlas space)
            let u0 = quad.uv.x;
            let v0 = quad.uv.y;
            let u1 = quad.uv.x + quad.uv.width;
            let v1 = quad.uv.y + quad.uv.height;

            // SPEC-HAL-064 Phase 5: Compute screen_uv on CPU for pixel-perfect background sampling
            // Convert quad position to physical pixels, then normalize to [0,1]
            let px_x = quad.pos.x * scale_factor;
            let px_y = quad.pos.y * scale_factor;
            let px_w = quad.pos.width * scale_factor;
            let px_h = quad.pos.height * scale_factor;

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

    /// SPEC-HAL-029: Update text GPU buffers.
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

    /// SPEC-HAL-263: Emit 4 image vertices + 6 indices for one image quad.
    fn add_image_quad(
        rect: &RectF,
        uv_rect: &RectF,
        tint: &Color,
        vertices: &mut Vec<ImageVertex>,
        indices: &mut Vec<u16>,
    ) {
        let x0 = rect.x;
        let y0 = rect.y;
        let x1 = rect.x + rect.width;
        let y1 = rect.y + rect.height;

        let u0 = uv_rect.x;
        let v0 = uv_rect.y;
        let u1 = uv_rect.x + uv_rect.width;
        let v1 = uv_rect.y + uv_rect.height;

        let color = [tint.r, tint.g, tint.b, tint.a];
        let base = vertices.len() as u16;

        vertices.push(ImageVertex {
            position: [x0, y0],
            uv: [u0, v0],
            color,
        });
        vertices.push(ImageVertex {
            position: [x1, y0],
            uv: [u1, v0],
            color,
        });
        vertices.push(ImageVertex {
            position: [x1, y1],
            uv: [u1, v1],
            color,
        });
        vertices.push(ImageVertex {
            position: [x0, y1],
            uv: [u0, v1],
            color,
        });

        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// SPEC-HAL-263: Build image vertex/index buffers from a surface's primitives.
    fn build_image_buffers_from_surface_primitives(
        primitives: &[crate::renderer::batcher::FlatPrimitive],
    ) -> (Vec<ImageVertex>, Vec<u16>) {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        for prim in primitives.iter() {
            if let PrimitiveData::Image {
                rect,
                uv_rect,
                tint,
                ..
            } = &prim.data
            {
                Self::add_image_quad(rect, uv_rect, tint, &mut vertices, &mut indices);
            }
        }

        (vertices, indices)
    }

    /// SPEC-HAL-263: Upload image vertex/index data to dedicated GPU buffers.
    fn update_image_gpu_buffers(&mut self, vertices: &[ImageVertex], indices: &[u16]) {
        let vertex_count = vertices.len() as u32;
        let index_count = indices.len() as u32;

        if vertex_count == 0 || index_count == 0 {
            return;
        }

        let need_realloc = self.image_vertex_buffer.is_none()
            || vertex_count > self.image_vertex_capacity
            || index_count > self.image_index_capacity;

        if need_realloc {
            let new_vertex_capacity = (vertex_count * 3 / 2).max(64);
            let new_index_capacity = (index_count * 3 / 2).max(128);

            self.image_vertex_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Image Vertex Buffer"),
                size: (new_vertex_capacity as usize * std::mem::size_of::<ImageVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));

            self.image_index_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Image Index Buffer"),
                size: (new_index_capacity as usize * std::mem::size_of::<u16>()) as u64,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));

            self.image_vertex_capacity = new_vertex_capacity;
            self.image_index_capacity = new_index_capacity;
        }

        if let Some(ref vb) = self.image_vertex_buffer {
            self.queue
                .write_buffer(vb, 0, bytemuck::cast_slice(vertices));
        }
        if let Some(ref ib) = self.image_index_buffer {
            self.queue
                .write_buffer(ib, 0, bytemuck::cast_slice(indices));
        }
    }

    /// SPEC-R-013-v2: Build shadow vertex/index buffers AND collect unique shadow params.
    fn build_shadow_buffers_from_surface_primitives(
        primitives: &[crate::renderer::batcher::FlatPrimitive],
    ) -> (Vec<ShadowVertex>, Vec<u16>, Vec<(u64, ShadowParamsUniform)>) {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut unique_params: std::collections::HashMap<u64, ShadowParamsUniform> =
            std::collections::HashMap::new();

        for prim in primitives.iter() {
            if let PrimitiveData::Shadow {
                quad_rect,
                color,
                offset,
                params,
            } = &prim.data
            {
                // Collect unique params
                let hash = params.batch_hash();
                unique_params
                    .entry(hash)
                    .or_insert_with(|| ShadowParamsUniform {
                        shape_center: [params.shape_center.0, params.shape_center.1],
                        shape_half_size: [params.shape_half_size.0, params.shape_half_size.1],
                        shape_radius: params.shape_radius,
                        sigma: params.sigma,
                        mode: params.mode,
                        spread: params.spread,
                    });

                let base = vertices.len() as u16;
                let c = [
                    color.r * color.a,
                    color.g * color.a,
                    color.b * color.a,
                    color.a,
                ];
                let off = [offset.0, offset.1];

                // 4 vertices: top-left, top-right, bottom-right, bottom-left
                vertices.push(ShadowVertex::new([quad_rect.x, quad_rect.y], c, off));
                vertices.push(ShadowVertex::new(
                    [quad_rect.x + quad_rect.width, quad_rect.y],
                    c,
                    off,
                ));
                vertices.push(ShadowVertex::new(
                    [
                        quad_rect.x + quad_rect.width,
                        quad_rect.y + quad_rect.height,
                    ],
                    c,
                    off,
                ));
                vertices.push(ShadowVertex::new(
                    [quad_rect.x, quad_rect.y + quad_rect.height],
                    c,
                    off,
                ));

                // 2 triangles
                indices.push(base);
                indices.push(base + 1);
                indices.push(base + 2);
                indices.push(base + 2);
                indices.push(base + 3);
                indices.push(base);
            }
        }

        let params_vec: Vec<(u64, ShadowParamsUniform)> = unique_params.into_iter().collect();
        (vertices, indices, params_vec)
    }

    /// SPEC-R-013-v2: Upload shadow vertex/index data to dedicated GPU buffers.
    fn update_shadow_gpu_buffers(&mut self, vertices: &[ShadowVertex], indices: &[u16]) {
        let vertex_count = vertices.len() as u32;
        let index_count = indices.len() as u32;

        if vertex_count == 0 || index_count == 0 {
            return;
        }

        let need_realloc = self.shadow_vertex_buffer.is_none()
            || vertex_count > self.shadow_vertex_capacity
            || index_count > self.shadow_index_capacity;

        if need_realloc {
            let new_vertex_capacity = (vertex_count * 3 / 2).max(64);
            let new_index_capacity = (index_count * 3 / 2).max(128);

            self.shadow_vertex_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Shadow Vertex Buffer"),
                size: (new_vertex_capacity as usize * std::mem::size_of::<ShadowVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));

            self.shadow_index_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Shadow Index Buffer"),
                size: (new_index_capacity as usize * std::mem::size_of::<u16>()) as u64,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));

            self.shadow_vertex_capacity = new_vertex_capacity;
            self.shadow_index_capacity = new_index_capacity;
        }

        if let Some(ref vb) = self.shadow_vertex_buffer {
            self.queue
                .write_buffer(vb, 0, bytemuck::cast_slice(vertices));
        }
        if let Some(ref ib) = self.shadow_index_buffer {
            self.queue
                .write_buffer(ib, 0, bytemuck::cast_slice(indices));
        }
    }

    /// SPEC-R-013-v2: Upload unique shadow params to uniform buffer.
    /// Returns hash→byte_offset map for dynamic binding.
    fn upload_shadow_params(
        &self,
        unique_params: &[(u64, ShadowParamsUniform)],
    ) -> std::collections::HashMap<u64, u32> {
        use std::collections::HashMap;

        let mut offsets: HashMap<u64, u32> = HashMap::new();
        let mut buffer_data: Vec<u8> = Vec::new();

        for (idx, (hash, uniform)) in unique_params.iter().enumerate() {
            if idx >= MAX_SHADOW_PARAMS_PER_FRAME {
                break;
            }

            let offset = (idx as u64 * ROUNDED_CLIP_UNIFORM_ALIGNMENT) as u32;
            offsets.insert(*hash, offset);

            let uniform_bytes = bytemuck::bytes_of(uniform);
            buffer_data.extend_from_slice(uniform_bytes);
            // Pad to alignment
            let aligned = ((buffer_data.len() as u64 + ROUNDED_CLIP_UNIFORM_ALIGNMENT - 1)
                / ROUNDED_CLIP_UNIFORM_ALIGNMENT
                * ROUNDED_CLIP_UNIFORM_ALIGNMENT) as usize;
            buffer_data.resize(aligned, 0);
        }

        if !buffer_data.is_empty() {
            self.queue
                .write_buffer(&self.shadow_params_buffer, 0, &buffer_data);
        }

        offsets
    }

    /// SPEC-R-012-v2: Build gradient vertex/index buffers AND collect unique gradient params.
    fn build_gradient_buffers_from_surface_primitives(
        primitives: &[crate::renderer::batcher::FlatPrimitive],
    ) -> (
        Vec<GradientVertex>,
        Vec<u16>,
        Vec<(u64, GradientParamsUniform)>,
    ) {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut unique_params: std::collections::HashMap<u64, GradientParamsUniform> =
            std::collections::HashMap::new();

        for prim in primitives.iter() {
            if let PrimitiveData::GradientRect { rect, params, .. } = &prim.data {
                // Collect unique params
                let hash = params.batch_hash();
                unique_params.entry(hash).or_insert_with(|| {
                    let mut stops = [GradientStopUniform {
                        color: [0.0; 4],
                        offset: 0.0,
                        _pad0: 0.0,
                        _pad1: 0.0,
                        _pad2: 0.0,
                    }; 8];
                    for (i, stop) in params.stops.iter().take(8).enumerate() {
                        stops[i] = GradientStopUniform {
                            color: stop.color,
                            offset: stop.offset,
                            _pad0: 0.0,
                            _pad1: 0.0,
                            _pad2: 0.0,
                        };
                    }
                    GradientParamsUniform {
                        rect_origin: [params.rect_origin.0, params.rect_origin.1],
                        rect_size: [params.rect_size.0, params.rect_size.1],
                        p0: [params.p0.0, params.p0.1],
                        p1: [params.p1.0, params.p1.1],
                        corner_radius: params.corner_radius,
                        kind: params.kind,
                        stop_count: params.stops.len().min(8) as u32,
                        _pad: 0,
                        stops,
                    }
                });

                // Build quad vertices
                let base = vertices.len() as u16;
                vertices.push(GradientVertex::new([rect.x, rect.y]));
                vertices.push(GradientVertex::new([rect.x + rect.width, rect.y]));
                vertices.push(GradientVertex::new([
                    rect.x + rect.width,
                    rect.y + rect.height,
                ]));
                vertices.push(GradientVertex::new([rect.x, rect.y + rect.height]));

                indices.push(base);
                indices.push(base + 1);
                indices.push(base + 2);
                indices.push(base + 2);
                indices.push(base + 3);
                indices.push(base);
            }
        }

        let mut params_vec: Vec<(u64, GradientParamsUniform)> = unique_params.into_iter().collect();
        params_vec.sort_by_key(|(hash, _)| *hash);
        (vertices, indices, params_vec)
    }

    /// SPEC-R-012-v2: Upload gradient vertex/index data to dedicated GPU buffers.
    fn update_gradient_gpu_buffers(&mut self, vertices: &[GradientVertex], indices: &[u16]) {
        let vertex_count = vertices.len() as u32;
        let index_count = indices.len() as u32;

        if vertex_count == 0 || index_count == 0 {
            return;
        }

        let need_realloc = self.gradient_vertex_buffer.is_none()
            || vertex_count > self.gradient_vertex_capacity
            || index_count > self.gradient_index_capacity;

        if need_realloc {
            let new_vertex_capacity = (vertex_count * 3 / 2).max(64);
            let new_index_capacity = (index_count * 3 / 2).max(128);

            self.gradient_vertex_buffer =
                Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Gradient Vertex Buffer"),
                    size: (new_vertex_capacity as usize * std::mem::size_of::<GradientVertex>())
                        as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));

            self.gradient_index_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Gradient Index Buffer"),
                size: (new_index_capacity as usize * std::mem::size_of::<u16>()) as u64,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));

            self.gradient_vertex_capacity = new_vertex_capacity;
            self.gradient_index_capacity = new_index_capacity;
        }

        if let Some(ref vb) = self.gradient_vertex_buffer {
            self.queue
                .write_buffer(vb, 0, bytemuck::cast_slice(vertices));
        }
        if let Some(ref ib) = self.gradient_index_buffer {
            self.queue
                .write_buffer(ib, 0, bytemuck::cast_slice(indices));
        }
    }

    /// SPEC-R-012-v2: Upload unique gradient params to uniform buffer.
    fn upload_gradient_params(
        &self,
        unique_params: &[(u64, GradientParamsUniform)],
    ) -> std::collections::HashMap<u64, u32> {
        use std::collections::HashMap;

        let mut offsets: HashMap<u64, u32> = HashMap::new();
        let mut buffer_data: Vec<u8> = Vec::new();

        for (idx, (hash, uniform)) in unique_params.iter().enumerate() {
            if idx >= MAX_GRADIENT_PARAMS_PER_FRAME {
                break;
            }

            let offset = (idx as u64 * GRADIENT_PARAMS_UNIFORM_ALIGNMENT) as u32;
            offsets.insert(*hash, offset);

            let uniform_bytes = bytemuck::bytes_of(uniform);
            buffer_data.extend_from_slice(uniform_bytes);
            let aligned = ((buffer_data.len() as u64 + GRADIENT_PARAMS_UNIFORM_ALIGNMENT - 1)
                / GRADIENT_PARAMS_UNIFORM_ALIGNMENT
                * GRADIENT_PARAMS_UNIFORM_ALIGNMENT) as usize;
            buffer_data.resize(aligned, 0);
        }

        if !buffer_data.is_empty() {
            self.queue
                .write_buffer(&self.gradient_params_buffer, 0, &buffer_data);
        }

        offsets
    }

    /// SPEC-HAL-272: Build CPU-side vertex/index buffers and params map for all
    /// ColorPickerSv primitives in the given primitive list.
    fn build_color_picker_sv_buffers_from_surface_primitives(
        primitives: &[crate::renderer::batcher::FlatPrimitive],
        scale_factor: f32,
    ) -> (
        Vec<ColorPickerSvVertex>,
        Vec<u32>,
        std::collections::HashMap<u64, (u32, ColorPickerSvParamsUniform)>,
    ) {
        use crate::renderer::batcher::PrimitiveData;

        let mut vertices: Vec<ColorPickerSvVertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let mut params_map: std::collections::HashMap<u64, (u32, ColorPickerSvParamsUniform)> =
            std::collections::HashMap::new();
        let mut param_slot: u32 = 0;

        let sx = scale_factor;
        let sy = scale_factor;

        for prim in primitives {
            if let PrimitiveData::ColorPickerSv { rect, hue, radius } = &prim.data {
                let hue_bits = hue.to_bits() as u64;
                params_map.entry(hue_bits).or_insert_with(|| {
                    let slot = param_slot;
                    param_slot += 1;
                    let params = ColorPickerSvParamsUniform {
                        rect_origin: [rect.x * sx, rect.y * sy],
                        rect_size: [rect.width * sx, rect.height * sy],
                        hue: *hue,
                        corner_radius: *radius * sx,
                        _pad: [0.0; 2],
                    };
                    (slot, params)
                });

                let base = vertices.len() as u32;
                vertices.extend_from_slice(&[
                    ColorPickerSvVertex {
                        position: [rect.x * sx, rect.y * sy],
                    },
                    ColorPickerSvVertex {
                        position: [(rect.x + rect.width) * sx, rect.y * sy],
                    },
                    ColorPickerSvVertex {
                        position: [(rect.x + rect.width) * sx, (rect.y + rect.height) * sy],
                    },
                    ColorPickerSvVertex {
                        position: [rect.x * sx, (rect.y + rect.height) * sy],
                    },
                ]);
                indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        }

        (vertices, indices, params_map)
    }

    /// SPEC-HAL-272: Upload ColorPickerSv vertex/index data to GPU, lazily reallocating.
    fn update_color_picker_sv_gpu_buffers(
        &mut self,
        vertices: &[ColorPickerSvVertex],
        indices: &[u32],
    ) {
        if vertices.is_empty() {
            return;
        }
        let needed_verts = vertices.len() as u32;
        let needed_idxs = indices.len() as u32;

        if self.color_picker_sv_vertex_buffer.is_none()
            || self.color_picker_sv_vertex_capacity < needed_verts
        {
            let cap = (needed_verts * 3 / 2).max(64);
            self.color_picker_sv_vertex_buffer =
                Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("ColorPicker SV Vertex Buffer"),
                    size: cap as u64 * std::mem::size_of::<ColorPickerSvVertex>() as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            self.color_picker_sv_vertex_capacity = cap;
        }
        if self.color_picker_sv_index_buffer.is_none()
            || self.color_picker_sv_index_capacity < needed_idxs
        {
            let cap = (needed_idxs * 3 / 2).max(64);
            self.color_picker_sv_index_buffer =
                Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("ColorPicker SV Index Buffer"),
                    size: cap as u64 * std::mem::size_of::<u32>() as u64,
                    usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            self.color_picker_sv_index_capacity = cap;
        }
        self.queue.write_buffer(
            self.color_picker_sv_vertex_buffer.as_ref().unwrap(),
            0,
            bytemuck::cast_slice(vertices),
        );
        self.queue.write_buffer(
            self.color_picker_sv_index_buffer.as_ref().unwrap(),
            0,
            bytemuck::cast_slice(indices),
        );
    }

    /// SPEC-HAL-272: Write ColorPickerSv params to the uniform buffer.
    /// Returns hue_bits → dynamic_offset_bytes map for draw-time binding.
    fn upload_color_picker_sv_params(
        &self,
        params_map: &std::collections::HashMap<u64, (u32, ColorPickerSvParamsUniform)>,
    ) -> std::collections::HashMap<u64, u32> {
        let mut offsets: std::collections::HashMap<u64, u32> = std::collections::HashMap::new();
        for (hue_bits, (slot, params)) in params_map {
            let byte_offset = *slot as u64 * COLOR_PICKER_SV_PARAMS_UNIFORM_ALIGNMENT;
            let mut padded = [0u8; COLOR_PICKER_SV_PARAMS_UNIFORM_ALIGNMENT as usize];
            let src = bytemuck::bytes_of(params);
            padded[..src.len()].copy_from_slice(src);
            self.queue
                .write_buffer(&self.color_picker_sv_params_buffer, byte_offset, &padded);
            offsets.insert(*hue_bits, byte_offset as u32);
        }
        offsets
    }

    /// SPEC-HAL-278: Build CPU-side vertex/index buffers and params map for all
    /// RadialGauge primitives in the given primitive list.
    fn build_radial_gauge_buffers_from_surface_primitives(
        primitives: &[crate::renderer::batcher::FlatPrimitive],
        _scale_factor: f32,
    ) -> (
        Vec<RadialGaugeVertex>,
        Vec<u32>,
        std::collections::HashMap<u64, (u32, RadialGaugeParamsUniform)>,
    ) {
        use crate::renderer::batcher::PrimitiveData;

        let mut vertices: Vec<RadialGaugeVertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let mut params_map: std::collections::HashMap<u64, (u32, RadialGaugeParamsUniform)> =
            std::collections::HashMap::new();
        let mut param_slot: u32 = 0;

        for prim in primitives {
            if let PrimitiveData::RadialGauge {
                rect,
                fill,
                thickness,
                track_color,
                fill_color,
                start_angle,
                sweep_angle,
                origin_fill,
                mode,
                zone_count,
                zones,
                fill_style,
                major_divisions,
                minor_per_major,
                tick_length_major,
                tick_length_minor,
                tick_color,
            } = &prim.data
            {
                let param_hash = prim.key.texture_id.unwrap_or(0);
                params_map.entry(param_hash).or_insert_with(|| {
                    let slot = param_slot;
                    param_slot += 1;
                    let z = zones;
                    let params = RadialGaugeParamsUniform {
                        track_color: *track_color,
                        fill_color: *fill_color,
                        rect_origin: [rect.x, rect.y],
                        rect_size: [rect.width, rect.height],
                        fill: *fill,
                        thickness: *thickness,
                        start_angle: *start_angle,
                        sweep_angle: *sweep_angle,
                        origin_fill: *origin_fill,
                        zone_count: *zone_count,
                        mode: *mode,
                        fill_style: *fill_style,
                        zone0_range: [z[0].0, z[0].1, 0.0, 0.0],
                        zone0_color: z[0].2,
                        zone1_range: [z[1].0, z[1].1, 0.0, 0.0],
                        zone1_color: z[1].2,
                        zone2_range: [z[2].0, z[2].1, 0.0, 0.0],
                        zone2_color: z[2].2,
                        zone3_range: [z[3].0, z[3].1, 0.0, 0.0],
                        zone3_color: z[3].2,
                        major_divisions: *major_divisions,
                        minor_per_major: *minor_per_major,
                        tick_length_major: *tick_length_major,
                        tick_length_minor: *tick_length_minor,
                        tick_color: *tick_color,
                    };
                    (slot, params)
                });

                let base = vertices.len() as u32;
                vertices.extend_from_slice(&[
                    RadialGaugeVertex {
                        position: [0.0, 0.0],
                    },
                    RadialGaugeVertex {
                        position: [1.0, 0.0],
                    },
                    RadialGaugeVertex {
                        position: [1.0, 1.0],
                    },
                    RadialGaugeVertex {
                        position: [0.0, 1.0],
                    },
                ]);
                indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        }

        (vertices, indices, params_map)
    }

    /// SPEC-HAL-278: Upload RadialGauge vertex/index data to GPU, lazily reallocating.
    fn update_radial_gauge_gpu_buffers(&mut self, vertices: &[RadialGaugeVertex], indices: &[u32]) {
        if vertices.is_empty() {
            return;
        }
        let needed_verts = vertices.len() as u32;
        let needed_idxs = indices.len() as u32;

        if self.radial_gauge_vertex_buffer.is_none()
            || self.radial_gauge_vertex_capacity < needed_verts
        {
            let cap = (needed_verts * 3 / 2).max(64);
            self.radial_gauge_vertex_buffer =
                Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("RadialGauge Vertex Buffer"),
                    size: cap as u64 * std::mem::size_of::<RadialGaugeVertex>() as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            self.radial_gauge_vertex_capacity = cap;
        }
        if self.radial_gauge_index_buffer.is_none()
            || self.radial_gauge_index_capacity < needed_idxs
        {
            let cap = (needed_idxs * 3 / 2).max(64);
            self.radial_gauge_index_buffer =
                Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("RadialGauge Index Buffer"),
                    size: cap as u64 * std::mem::size_of::<u32>() as u64,
                    usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            self.radial_gauge_index_capacity = cap;
        }
        self.queue.write_buffer(
            self.radial_gauge_vertex_buffer.as_ref().unwrap(),
            0,
            bytemuck::cast_slice(vertices),
        );
        self.queue.write_buffer(
            self.radial_gauge_index_buffer.as_ref().unwrap(),
            0,
            bytemuck::cast_slice(indices),
        );
    }

    /// SPEC-HAL-278: Write RadialGauge params to the uniform buffer.
    /// Returns param_hash → dynamic_offset_bytes map for draw-time binding.
    fn upload_radial_gauge_params(
        &self,
        params_map: &std::collections::HashMap<u64, (u32, RadialGaugeParamsUniform)>,
    ) -> std::collections::HashMap<u64, u32> {
        let mut offsets: std::collections::HashMap<u64, u32> = std::collections::HashMap::new();
        for (param_hash, (slot, params)) in params_map {
            let byte_offset = *slot as u64 * RADIAL_GAUGE_PARAMS_UNIFORM_ALIGNMENT;
            let mut padded = [0u8; RADIAL_GAUGE_PARAMS_UNIFORM_ALIGNMENT as usize];
            let src = bytemuck::bytes_of(params);
            padded[..src.len()].copy_from_slice(src);
            self.queue
                .write_buffer(&self.radial_gauge_params_buffer, byte_offset, &padded);
            offsets.insert(*param_hash, byte_offset as u32);
        }
        offsets
    }

    /// SPEC-R-022: Create the SDF rounded rect pipeline.
    /// Only uses globals at group(0) — all shape params are per-vertex.
    fn create_sdf_rect_pipeline(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        globals_layout: &wgpu::BindGroupLayout,
    ) -> wgpu::RenderPipeline {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("SDF Rect Shader"),
            source: wgpu::ShaderSource::Wgsl(SDF_RECT_SHADER_SRC.into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("SDF Rect Pipeline Layout"),
            bind_group_layouts: &[globals_layout],
            push_constant_ranges: &[],
        });

        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("SDF Rect Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[SdfRectVertex::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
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
        })
    }

    /// SPEC-R-022: Build SDF rect vertex/index data from surface primitives.
    fn build_sdf_rect_buffers_from_surface_primitives(
        primitives: &[crate::renderer::batcher::FlatPrimitive],
    ) -> (Vec<SdfRectVertex>, Vec<u16>) {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        for prim in primitives.iter() {
            if let PrimitiveData::SdfRect {
                quad_rect,
                fill_color,
                border_color,
                rect_center,
                rect_half_size,
                radius,
                border_width,
            } = &prim.data
            {
                let base = vertices.len() as u16;
                let fc = [fill_color.r, fill_color.g, fill_color.b, fill_color.a];
                let bc = [
                    border_color.r,
                    border_color.g,
                    border_color.b,
                    border_color.a,
                ];
                let center = [rect_center.0, rect_center.1];
                let half = [rect_half_size.0, rect_half_size.1];

                let make_vert = |pos: [f32; 2]| SdfRectVertex {
                    position: pos,
                    fill_color: fc,
                    border_color: bc,
                    rect_center: center,
                    rect_half_size: half,
                    radius: *radius,
                    border_width: *border_width,
                };

                vertices.push(make_vert([quad_rect.x, quad_rect.y]));
                vertices.push(make_vert([quad_rect.x + quad_rect.width, quad_rect.y]));
                vertices.push(make_vert([
                    quad_rect.x + quad_rect.width,
                    quad_rect.y + quad_rect.height,
                ]));
                vertices.push(make_vert([quad_rect.x, quad_rect.y + quad_rect.height]));

                indices.push(base);
                indices.push(base + 1);
                indices.push(base + 2);
                indices.push(base + 2);
                indices.push(base + 3);
                indices.push(base);
            }
        }

        (vertices, indices)
    }

    /// SPEC-R-022: Upload SDF rect vertex/index data to dedicated GPU buffers.
    fn update_sdf_rect_gpu_buffers(&mut self, vertices: &[SdfRectVertex], indices: &[u16]) {
        let vertex_count = vertices.len() as u32;
        let index_count = indices.len() as u32;

        if vertex_count == 0 || index_count == 0 {
            return;
        }

        let need_realloc = self.sdf_rect_vertex_buffer.is_none()
            || vertex_count > self.sdf_rect_vertex_capacity
            || index_count > self.sdf_rect_index_capacity;

        if need_realloc {
            let new_vertex_capacity = (vertex_count * 3 / 2).max(64);
            let new_index_capacity = (index_count * 3 / 2).max(128);

            self.sdf_rect_vertex_buffer =
                Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("SDF Rect Vertex Buffer"),
                    size: (new_vertex_capacity as usize * std::mem::size_of::<SdfRectVertex>())
                        as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));

            self.sdf_rect_index_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("SDF Rect Index Buffer"),
                size: (new_index_capacity as usize * std::mem::size_of::<u16>()) as u64,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));

            self.sdf_rect_vertex_capacity = new_vertex_capacity;
            self.sdf_rect_index_capacity = new_index_capacity;
        }

        if let Some(ref vb) = self.sdf_rect_vertex_buffer {
            self.queue
                .write_buffer(vb, 0, bytemuck::cast_slice(vertices));
        }
        if let Some(ref ib) = self.sdf_rect_index_buffer {
            self.queue
                .write_buffer(ib, 0, bytemuck::cast_slice(indices));
        }
    }

    /// Convert text quad to NDC using physical coordinates.
    ///
    /// For text rendering, we need pixel-perfect alignment between atlas bitmaps
    /// and screen pixels. Using physical coordinates directly avoids rounding
    /// errors introduced by logical→physical→logical conversion.
    ///
    /// INV-SIZE-001: Takes explicit parameters for per-target rendering.
    ///
    /// The input rect from GlyphQuad has:
    /// - Positions in logical pixels (already scaled back from physical)
    /// - Dimensions in logical pixels (bitmap_px / scale_factor)
    ///
    /// We convert everything to physical pixels and then to NDC using
    /// physical_width/height to ensure exact pixel mapping.
    fn text_quad_to_ndc_for_target(
        rect: &RectF,
        scale_factor: f32,
        physical_width: u32,
        physical_height: u32,
    ) -> (f32, f32, f32, f32) {
        // Convert logical coordinates to physical pixels
        // Position: logical → physical
        let px_x = rect.x * scale_factor;
        let px_y = rect.y * scale_factor;
        // Dimensions: logical → physical (restores raw bitmap pixel size)
        let px_w = rect.width * scale_factor;
        let px_h = rect.height * scale_factor;

        // Convert physical pixels to NDC using physical viewport
        // This avoids rounding errors from logical dimension computation
        let phys_w = physical_width as f32;
        let phys_h = physical_height as f32;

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

    /// INV-SCALE-001: Get the scale factor for a specific surface.
    ///
    /// Returns the per-target scale factor, or 1.0 if the surface is not registered.
    pub fn scale_factor(&self, surface_id: crate::compositor::SurfaceId) -> f32 {
        self.multi_targets.scale_factor(surface_id).unwrap_or(1.0)
    }

    // ========================================================================
    // SPEC-HAL-295: GPU Resource Accessors for Custom Rendering
    // ========================================================================

    /// SPEC-HAL-295: Get a clone of the shared Device handle.
    ///
    /// Used by widgets that perform custom GPU rendering (Plot, custom
    /// render passes). The Arc clone is cheap and allows the widget to
    /// create pipelines, buffers, and textures independently.
    pub fn device(&self) -> std::sync::Arc<wgpu::Device> {
        self.device.clone()
    }

    /// SPEC-HAL-295: Get a clone of the shared Queue handle.
    ///
    /// Used by widgets that perform custom GPU rendering. The Arc clone
    /// allows the widget to submit command buffers independently of
    /// Halcyon's frame loop.
    pub fn queue(&self) -> std::sync::Arc<wgpu::Queue> {
        self.queue.clone()
    }

    /// SPEC-HAL-295: Get the surface texture format.
    ///
    /// Used by widgets creating custom render pipelines — the pipeline's
    /// color target format must match the surface format.
    pub fn surface_format(&self) -> wgpu::TextureFormat {
        self.surface_format
    }

    /// SPEC-HAL-295: Get all GPU resources needed for custom rendering.
    ///
    /// Convenience method that bundles device, queue, and format into
    /// a single struct for widget initialization.
    pub fn gpu_resources(&self) -> GpuResources {
        GpuResources {
            device: self.device.clone(),
            queue: self.queue.clone(),
            format: self.surface_format,
            pending_registrations: self.pending_registrations.clone(),
            scale_factor: 1.0,
        }
    }

    /// SPEC-HAL-040 Stage 1: Get the current frame epoch.
    ///
    /// This is a read-only view of the monotonically increasing frame counter.
    /// The epoch advances by exactly 1 via `advance_frame()` after each successful
    /// frame that submits GPU work. It does NOT advance on skipped frames (unfocused,
    /// surface error before submit).
    ///
    /// Later stages of SPEC-HAL-040 will use this for:
    /// - Tagging resource creation epoch
    /// - Tracking last-used epoch
    /// - Determining safe destruction epoch
    pub fn frame_epoch(&self) -> FrameEpoch {
        self.frame_epoch
    }

    /// SPEC-HAL-040 Stage 2: Get read-only access to the GPU resource arena.
    ///
    /// The arena holds metadata for all registered GPU resources, including
    /// their creation epoch and last-used epoch. This is useful for debugging
    /// and profiling resource lifetimes.
    pub fn gpu_arena(&self) -> &GpuResourceArena {
        &self.gpu_arena
    }

    /// SPEC-HAL-040 Stage 2: Get mutable access to the GPU resource arena.
    ///
    /// Used internally for registering new resources and updating last-used epochs.
    /// Stage 2 does NOT call this anywhere - actual integration with resource
    /// creation happens in Stage 4+.
    fn gpu_arena_mut(&mut self) -> &mut GpuResourceArena {
        &mut self.gpu_arena
    }

    /// SPEC-HAL-040 Stage 4: Get mutable access to the staging buffer pool.
    ///
    /// Used internally for allocating and recycling staging buffers during
    /// CPU→GPU uploads.
    #[allow(dead_code)]
    fn staging_pool_mut(&mut self) -> &mut StagingBufferPool {
        &mut self.staging_pool
    }

    // ========================================================================
    // SPEC-HAL-263: Image Texture Registration API
    // ========================================================================

    /// SPEC-HAL-263: Register an image texture for use by the Image pipeline.
    ///
    /// This is the ONLY legal way to make a `texture_id` usable by ImageNode.
    /// Must be called before any scene references this texture_id.
    ///
    /// Creates a single ImageTextureEntry owning Texture + TextureView + BindGroup.
    ///
    /// # Arguments
    ///
    /// * `texture_id` - Application-chosen u64 identifier (INV-IMG-002: identity by handle)
    /// * `texture` - The wgpu::Texture to register (caller transfers ownership)
    pub fn register_image_texture(&mut self, texture_id: u64, texture: wgpu::Texture) {
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let bind_group = Self::create_image_bind_group(
            &self.device,
            &self.image_bind_group_layout,
            &view,
            &self.image_sampler,
            &self.rounded_clip_buffer,
        );

        self.image_textures.insert(
            texture_id,
            ImageTextureEntry {
                _texture: Some(texture),
                view,
                bind_group,
            },
        );
    }

    /// SPEC-HAL-295: Register an externally-owned texture for image display.
    ///
    /// Unlike `register_image_texture`, this does NOT take ownership of the
    /// wgpu::Texture. The caller (e.g., Plot) keeps the texture alive.
    /// The renderer stores only the TextureView and BindGroup for sampling.
    ///
    /// The caller must ensure the source texture outlives this registration.
    /// Call `unregister_image()` before dropping the source texture.
    pub fn register_image_from_view(&mut self, texture_id: u64, view: wgpu::TextureView) {
        let bind_group = Self::create_image_bind_group(
            &self.device,
            &self.image_bind_group_layout,
            &view,
            &self.image_sampler,
            &self.rounded_clip_buffer,
        );

        self.image_textures.insert(
            texture_id,
            ImageTextureEntry {
                _texture: None,
                view,
                bind_group,
            },
        );
    }

    /// SPEC-HAL-295: Register externally-owned texture with nearest filtering.
    ///
    /// Same as register_image_from_view but uses Nearest sampler instead
    /// of Linear. Use for pixel-perfect content like charts where linear
    /// filtering would blur candle edges.
    pub fn register_image_from_view_nearest(&mut self, texture_id: u64, view: wgpu::TextureView) {
        let bind_group = Self::create_image_bind_group(
            &self.device,
            &self.image_bind_group_layout,
            &view,
            &self.nearest_sampler,
            &self.rounded_clip_buffer,
        );

        self.image_textures.insert(
            texture_id,
            ImageTextureEntry {
                _texture: None,
                view,
                bind_group,
            },
        );
    }

    /// SPEC-HAL-295: Drain pending texture registrations.
    ///
    /// Called by the frame loop between build_scene and compile_multi.
    /// Processes all registrations queued by widgets during layout.
    pub fn drain_pending_image_registrations(&mut self) {
        let entries: Vec<PendingImageRegistration> = {
            let mut queue = self
                .pending_registrations
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *queue)
        };

        for entry in entries {
            if entry.nearest {
                self.register_image_from_view_nearest(entry.texture_id, entry.view);
            } else {
                self.register_image_from_view(entry.texture_id, entry.view);
            }
        }
    }

    /// SPEC-HAL-263: Unregister an image texture, releasing all GPU resources.
    ///
    /// Removes the Texture + TextureView + BindGroup immediately.
    /// Any subsequent frame that references this texture_id will trigger
    /// INV-IMG-005 (debug: panic, release: skip).
    ///
    /// Safe to call even if texture_id is not currently registered (no-op).
    pub fn unregister_image(&mut self, texture_id: u64) {
        self.image_textures.remove(&texture_id);
    }

    /// SPEC-HAL-263: Register an image texture from raw RGBA8 sRGB pixel data.
    ///
    /// Creates a GPU texture internally, uploads the pixel data, and registers it
    /// for use by the Image pipeline. This is the preferred high-level API — callers
    /// never touch wgpu handles directly.
    ///
    /// # Arguments
    ///
    /// * `texture_id` - Application-chosen u64 identifier (INV-IMG-002)
    /// * `w` - Texture width in pixels
    /// * `h` - Texture height in pixels
    /// * `rgba` - RGBA8 pixel data (must be exactly `w * h * 4` bytes, sRGB color space)
    ///
    /// # Panics
    ///
    /// Panics if `rgba.len() != (w * h * 4) as usize`.
    pub fn register_image_rgba8_srgb(&mut self, texture_id: u64, w: u32, h: u32, rgba: &[u8]) {
        assert_eq!(
            rgba.len(),
            (w * h * 4) as usize,
            "SPEC-HAL-263: RGBA8 data length mismatch: expected {}x{}x4={}, got {}",
            w,
            h,
            w * h * 4,
            rgba.len()
        );
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Image Texture"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.register_image_texture(texture_id, texture);
    }

    /// Update the scale factor (DPI scaling) for a specific surface.
    ///
    /// INV-SCALE-001: Scale factor is per-target, not renderer-global.
    /// Called when the window moves between displays with different scale factors.
    /// Invalidates the glyph atlas since all glyphs are rasterized at a specific scale.
    ///
    /// # Arguments
    ///
    /// * `surface_id` - The surface to update
    /// * `scale_factor` - New scale factor (f64 from winit, converted to f32)
    pub fn set_scale_factor(
        &mut self,
        surface_id: crate::compositor::SurfaceId,
        scale_factor: f64,
    ) {
        let sf = scale_factor as f32;

        // Get current scale factor for this surface to check if it changed
        let current_sf = self.multi_targets.scale_factor(surface_id).unwrap_or(1.0);
        if (current_sf - sf).abs() < f32::EPSILON {
            return;
        }

        tracing::info!(
            "Scale factor changed for surface {:?}: {} -> {}",
            surface_id.raw(),
            current_sf,
            sf
        );

        // INV-SCALE-001: Update per-target scale factor in registry
        if let Err(e) = self.multi_targets.set_scale_factor(surface_id, sf) {
            tracing::warn!(
                "Failed to set scale factor for surface {:?}: {}",
                surface_id.raw(),
                e
            );
            return;
        }

        // Invalidate glyph atlas - all glyphs are scale-dependent
        self.glyph_atlas.clear(&self.queue);

        // SPEC-HAL-081B: Per-surface text_bind_groups need recreation (atlas cleared).
        // Trigger pipeline validation which will recreate all per-surface bind groups.
        self.pipeline_generation += 1;

        // Update text engine scale (clears its internal shape cache)
        self.text_engine.set_scale(sf);
    }

    // ========================================================================
    // SPEC-R-020 Stage 14: Rounded Clip Ring Buffer Preparation
    // ========================================================================

    /// Prepare rounded clips for a frame: collect unique clips, upload to ring buffer.
    ///
    /// Returns a HashMap mapping clip_hash to the byte offset in the buffer.
    /// This offset is used with `set_bind_group(..., &[offset])` for dynamic binding.
    ///
    /// # Arguments
    ///
    /// * `frame` - Frame batches containing clips
    /// * `logical_width` - Target logical width for fullscreen/no-clip rects
    /// * `logical_height` - Target logical height for fullscreen/no-clip rects
    fn prepare_rounded_clips(
        &self,
        frame: &FrameBatches,
        logical_width: u32,
        logical_height: u32,
    ) -> std::collections::HashMap<u64, u32> {
        use std::collections::HashMap;

        let mut clip_offsets: HashMap<u64, u32> = HashMap::new();
        let mut clip_data: Vec<u8> = Vec::new();
        let mut current_index: usize = 0;

        // Always include a "no clip" entry at index 0 for batches without clips
        // INV-SCISSOR-001: Use per-target dimensions, not renderer globals
        let no_clip_uniform = RoundedClipUniform::new(
            [0.0, 0.0, logical_width as f32, logical_height as f32],
            [0.0, 0.0, 0.0, 0.0],
            self.rounded_clip_aa_radius,
        );
        clip_offsets.insert(0, 0); // hash 0 = no clip = offset 0
        let uniform_bytes = bytemuck::bytes_of(&no_clip_uniform);
        clip_data.extend_from_slice(uniform_bytes);
        // Pad to alignment
        clip_data.resize(ROUNDED_CLIP_UNIFORM_ALIGNMENT as usize, 0);
        current_index += 1;

        // Collect unique clips from batches (Rect + Image pipelines use rounded clip UBO)
        for batch in &frame.batches {
            if batch.key.pipeline != PipelineId::Rect && batch.key.pipeline != PipelineId::Image {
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

            // INV-SCISSOR-001: Use per-target dimensions, not renderer globals
            let (rect_logical, radii_logical) = if batch.clip_state.is_none() {
                (
                    [0.0, 0.0, logical_width as f32, logical_height as f32],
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
    // SPEC-R-004: Path Pipeline Uniform Uploads
    // ========================================================================

    /// SPEC-HAL-085: Upload shared Globals to path globals buffer.
    /// Uses same Globals struct as rect pipeline for consistency.
    ///
    /// # Arguments
    ///
    /// * `globals_offset` - Byte offset into path globals buffer (for dynamic binding)
    /// * `logical_width` - Target logical width
    /// * `logical_height` - Target logical height
    /// * `physical_width` - Target physical width
    /// * `physical_height` - Target physical height
    ///
    /// SPEC-HAL-081B: Takes per-target offset and dimensions for multi-surface support.
    fn upload_path_globals(
        &self,
        globals_offset: u32,
        logical_width: f32,
        logical_height: f32,
        physical_width: f32,
        physical_height: f32,
    ) {
        let globals = Globals::new(
            logical_width,
            logical_height,
            physical_width,
            physical_height,
            self.gpu_rounded_clips_enabled,
        );
        // Pad to GLOBALS_UNIFORM_ALIGNMENT bytes (same as rect globals)
        let mut globals_data = [0u8; GLOBALS_UNIFORM_ALIGNMENT as usize];
        globals_data[..std::mem::size_of::<Globals>()]
            .copy_from_slice(bytemuck::bytes_of(&globals));
        self.queue.write_buffer(
            &self.path_globals_buffer,
            globals_offset as u64,
            &globals_data,
        );
    }

    /// SPEC-HAL-081B: Upload path clip rects for a specific target to GPU slab buffer.
    ///
    /// - Index 0 is always the fullscreen clip (for paths with clip_id=0, i.e., no clipping).
    /// - Indices 1..N correspond to path_clips[0..N-1].
    /// - Writes to the specified offset in the slab buffer.
    ///
    /// # Arguments
    ///
    /// * `slot_offset` - Byte offset into the slab buffer for this target
    /// * `path_clips` - Clip rects from the draw plan
    /// * `physical_width` - Target physical width for fullscreen clip
    /// * `physical_height` - Target physical height for fullscreen clip
    /// * `scale_factor` - Scale factor for logical→physical conversion
    ///
    /// # Panics
    ///
    /// Debug assertion if total clips exceed PATH_CLIPS_SLOT_SIZE capacity.
    fn upload_path_clips_at_offset(
        &self,
        slot_offset: u64,
        path_clips: &[crate::core::math::RectF],
        physical_width: f32,
        physical_height: f32,
        scale_factor: f32,
    ) {
        // Total clips = 1 (fullscreen) + path_clips.len()
        let total_clips = 1 + path_clips.len();
        let total_bytes = total_clips * std::mem::size_of::<ClipRectUniform>();

        #[cfg(debug_assertions)]
        debug_assert!(
            total_bytes as u64 <= PATH_CLIPS_SLOT_SIZE,
            "INV-PATH-CLIPS: {} clips ({} bytes) exceeds slot size {} bytes",
            total_clips,
            total_bytes,
            PATH_CLIPS_SLOT_SIZE
        );

        // Build clip data: index 0 = fullscreen, then path_clips
        let mut clip_data: Vec<ClipRectUniform> = Vec::with_capacity(total_clips);

        // Index 0: Fullscreen clip (no clipping)
        // INV-SCISSOR-001: Use per-target dimensions
        clip_data.push(ClipRectUniform {
            min: [0.0, 0.0],
            max: [physical_width, physical_height],
        });

        // Indices 1..N: Actual clip rects from frame
        // Convert from logical coordinates to physical coordinates
        for clip_rect in path_clips {
            clip_data.push(ClipRectUniform {
                min: [clip_rect.x * scale_factor, clip_rect.y * scale_factor],
                max: [
                    (clip_rect.x + clip_rect.width) * scale_factor,
                    (clip_rect.y + clip_rect.height) * scale_factor,
                ],
            });
        }

        // Upload to GPU at the specified offset
        self.queue.write_buffer(
            &self.path_clips_buffer,
            slot_offset,
            bytemuck::cast_slice(&clip_data),
        );
    }

    /// SPEC-R-004 Stage 12: Build path batch from frame's path draws.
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

        // HAL_DEBUG_PATH_ORDER: Dump path ordering to prove stability/instability
        if hal_dbg_enabled("HAL_DEBUG_PATH_ORDER") {
            eprintln!("[PATH_ORDER] frame paths={}:", frame.paths.len());
            for (i, path_draw) in frame.paths.iter().enumerate() {
                eprintln!(
                    "  {}: scene_key={} z={} bias={} ins_order={} bounds=({:.0},{:.0},{:.0},{:.0})",
                    i,
                    path_draw.scene_key.get(),
                    path_draw.z_index,
                    path_draw.sort_bias,
                    path_draw.insertion_order,
                    path_draw.bounds.x,
                    path_draw.bounds.y,
                    path_draw.bounds.width,
                    path_draw.bounds.height,
                );
            }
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
    // SPEC-HAL-081B: Multi-Surface Rendering APIs
    // ========================================================================

    /// SPEC-HAL-081B: Create a wgpu::Surface for an OS window.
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
            .expect("SPEC-HAL-081B: Failed to create surface for window")
    }

    /// SPEC-HAL-081B: Register a render target for rendering.
    ///
    /// # Arguments
    ///
    /// * `surface_id` - The compositor SurfaceId for this target
    /// * `surface` - The WGPU surface (created from OS window handle)
    /// * `physical_size` - (width, height) in physical pixels
    /// * `scale_factor` - HiDPI scale factor
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Target registered successfully
    /// * `Err(DuplicateRegistration)` - SurfaceId already registered (INV-RT-002)
    pub fn register_render_target(
        &mut self,
        surface_id: crate::compositor::SurfaceId,
        surface: wgpu::Surface<'static>,
        physical_size: (u32, u32),
        scale_factor: f32,
    ) -> Result<(), crate::renderer::render_target::RenderTargetError> {
        // Build configuration (renderer is the single authority)
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: self.surface_format,
            width: physical_size.0,
            height: physical_size.1,
            present_mode: self.default_present_mode,
            alpha_mode: self.default_alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: SWAPCHAIN_MAX_FRAME_LATENCY,
        };

        // Configure surface before registration
        surface.configure(&self.device, &config);

        // Register bundle with the configured size (INV-SCISSOR-001) and scale factor (INV-SCALE-001)
        let bundle = crate::renderer::render_target::SurfaceBundle::new(surface);
        self.multi_targets
            .register(surface_id, bundle, physical_size, scale_factor)
    }

    /// SPEC-HAL-081B: Unregister a render target.
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Target removed successfully
    /// * `Err(NotRegistered)` - SurfaceId not found
    /// * `Err(UnregisterWhileAcquired)` - Target is currently acquired (INV-RT-009)
    pub fn unregister_render_target(
        &mut self,
        surface_id: crate::compositor::SurfaceId,
    ) -> Result<(), crate::renderer::render_target::RenderTargetError> {
        self.multi_targets.unregister(surface_id).map(|_| ())
    }

    /// SPEC-HAL-081B: Resize a registered render target.
    ///
    /// Renderer builds the full configuration and passes it to the registry.
    /// The registry applies it verbatim.
    ///
    /// INV-RSZ-001: Also updates renderer's cached dimension fields so that
    /// scissor/viewport/NDC computations use correct values for the next frame.
    ///
    /// # Arguments
    ///
    /// * `surface_id` - The target to resize
    /// * `physical_size` - New (width, height) in physical pixels
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Target resized successfully
    /// * `Err(NotRegistered)` - SurfaceId not found
    /// * `Err(ResizeWhileAcquired)` - Target is currently acquired (INV-RT-004)
    pub fn resize_render_target(
        &mut self,
        surface_id: crate::compositor::SurfaceId,
        physical_size: (u32, u32),
    ) -> Result<(), crate::renderer::render_target::RenderTargetError> {
        if physical_size.0 == 0 || physical_size.1 == 0 {
            return Ok(());
        }

        let resize_start = std::time::Instant::now();

        // Build configuration (renderer is the single authority)
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: self.surface_format,
            width: physical_size.0,
            height: physical_size.1,
            present_mode: self.default_present_mode,
            alpha_mode: self.default_alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: SWAPCHAIN_MAX_FRAME_LATENCY,
        };

        // Registry applies config verbatim
        let configure_start = std::time::Instant::now();
        self.multi_targets
            .configure(surface_id, &self.device, &config)?;
        let configure_us = configure_start.elapsed().as_micros();

        // HAL_DEBUG_RESIZE: Log configure completion (Probe B)
        if hal_dbg_enabled("HAL_DEBUG_RESIZE") {
            let stored = self.multi_targets.configured_size_px(surface_id);
            eprintln!(
                "[HAL_RESIZE] B. configure: surface={:?} requested=({}, {}) registry=({}, {})",
                surface_id.raw(),
                physical_size.0,
                physical_size.1,
                stored.map_or(0, |s| s.0),
                stored.map_or(0, |s| s.1),
            );
        }

        // INV-RESIZE-EFFICIENT: Do NOT increment pipeline_generation on resize.
        // BG attachment resizing is handled by validate_pipelines() via ensure_bg_attachment(),
        // which is efficient (only recreates when size actually changes).
        // Pipeline recreation is format-dependent, not size-dependent.

        let total_us = resize_start.elapsed().as_micros();
        tracing::debug!(
            surface = surface_id.raw(),
            w = physical_size.0,
            h = physical_size.1,
            configure_us,
            total_us,
            "resize_render_target"
        );

        Ok(())
    }

    /// SPEC-HAL-081B: Get the number of registered render targets (debug-only).
    ///
    /// This is a diagnostic helper for debug assertions only.
    /// Production code should not reason about registry cardinality.
    #[cfg(debug_assertions)]
    pub fn render_target_count(&self) -> usize {
        self.multi_targets.len()
    }

    /// SPEC-HAL-081B: Check if a render target is registered (debug-only).
    ///
    /// This is a diagnostic helper for debug assertions only.
    /// Production code should not query registration state.
    #[cfg(debug_assertions)]
    pub fn has_render_target(&self, surface_id: crate::compositor::SurfaceId) -> bool {
        self.multi_targets.contains(surface_id)
    }

    /// SPEC-HAL-081B: Compile draw plan for rendering.
    ///
    /// Acquires textures from all registered render targets that appear in the
    /// compositor snapshot. One window is simply N=1 targets.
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
    ///
    /// # SPEC-HAL-163: Surface-Scoped Scene Partitioning
    ///
    /// Each surface's scene is compiled independently (INV-SCENE-004: Renderer never sees a mixed scene).
    /// Per-surface data is stored in `MultiTargetDrawPlan.surface_data`.
    pub fn compile_multi(
        &mut self,
        draw_plan: &crate::renderer::draw_plan::DrawPlan<crate::compositor::MultiSurfaceContract>,
    ) -> Result<Option<crate::renderer::compiled_draw_plan::MultiTargetDrawPlan>, wgpu::SurfaceError>
    {
        use crate::compositor::Contracted;
        use crate::renderer::compiled_draw_plan::{MultiTargetDrawPlan, SurfaceCompiledData};
        use crate::renderer::render_target::TargetDescriptor;
        use std::collections::HashMap;

        // SPEC-HAL-082A: Focus gating removed from renderer (sovereignty fix).
        // The renderer is execution-only; "should we render" decisions belong
        // in the App layer where InteractionDomains / focus events live.

        // SPEC-HAL-081B: Ensure globals slab can hold all targets from snapshot.
        // No fixed upper bound - grows dynamically to any size until alloc fails.
        let required_slots = draw_plan.surface_stack.len();
        self.ensure_globals_slab_capacity(required_slots);
        self.ensure_path_clips_slab_capacity(required_slots);

        // SPEC-HAL-084: Track compile_multi() invocation for phase ordering enforcement
        #[cfg(debug_assertions)]
        {
            self.last_compile_epoch.set(Some(self.frame_epoch.value()));
            self.compile_consumed.set(false);
        }

        // SPEC-HAL-163: Build per-surface compiled data
        let mut surface_data: HashMap<SurfaceId, SurfaceCompiledData> = HashMap::new();

        // Build target descriptors for each base surface in the snapshot.
        // INV-MT-003: Only base surfaces are in the snapshot - enforced by type system
        // (SurfaceStackSnapshot<MultiSurfaceContract> iterates SurfaceDescriptor<BaseSurfaceTag>)
        //
        // NOTE: No texture acquisition here. Acquisition is an execution-time concern
        // handled exclusively by render_multi(). compile_multi() produces purely
        // declarative GPU work descriptions.
        //
        // NOTE: TargetDescriptor is built from compositor snapshot (logical bounds)
        // and registry (physical size). Registry lookups for contains() are debug-only.
        // INV-SCISSOR-001: Physical size comes from authoritative REGISTRY storage
        // (the value passed to Surface::configure()), NOT from compositor snapshot,
        // and NOT derived from bounds × scale_factor (which causes float drift).
        let mut target_descriptors = Vec::new();

        // SPEC-HAL-163: Track vertex/index offsets for shared buffer accumulation
        let mut global_vertex_offset: u32 = 0;
        let mut global_index_offset: u32 = 0;
        // SPEC-HAL-263: Per-pipeline offset tracking for image buffer
        let mut global_image_vertex_offset: u32 = 0;
        let mut global_image_index_offset: u32 = 0;
        let mut all_vertices: Vec<RectVertex> = Vec::new();
        let mut all_indices: Vec<u16> = Vec::new();
        // SPEC-HAL-263: Separate image vertex/index accumulation
        let mut all_image_vertices: Vec<ImageVertex> = Vec::new();
        let mut all_image_indices: Vec<u16> = Vec::new();
        // SPEC-R-013-v2: Separate shadow vertex/index accumulation
        let mut all_shadow_vertices: Vec<ShadowVertex> = Vec::new();
        let mut all_shadow_indices: Vec<u16> = Vec::new();
        // SPEC-R-012-v2: Separate gradient vertex/index accumulation
        let mut all_gradient_vertices: Vec<GradientVertex> = Vec::new();
        let mut all_gradient_indices: Vec<u16> = Vec::new();
        // SPEC-R-022: Separate SDF rect vertex/index accumulation
        let mut all_sdf_rect_vertices: Vec<SdfRectVertex> = Vec::new();
        let mut all_sdf_rect_indices: Vec<u16> = Vec::new();

        for surface_desc in draw_plan.surface_stack.iter() {
            let surface_id = surface_desc.id;

            // Debug-only: verify target is registered
            // In release builds, no registry access - we trust compositor snapshot validity.
            // If a target is missing, render_multi() will handle it via acquire() error.
            #[cfg(debug_assertions)]
            {
                if !self.multi_targets.contains(surface_id) {
                    panic!(
                        "SPEC-HAL-081B: No render target registered for SurfaceId {:?}. \
                         All surfaces in compositor snapshot must have registered targets.",
                        surface_id
                    );
                }
            }

            // Build sizes from compositor snapshot data only (no registry.get())
            // Logical size comes from compositor surface bounds
            let logical_w = surface_desc.bounds.width as u32;
            let logical_h = surface_desc.bounds.height as u32;
            let logical_size = (logical_w, logical_h);

            // INV-SCISSOR-001: Physical size from authoritative REGISTRY storage.
            // This is the exact (u32, u32) last passed to Surface::configure().
            // FORBIDDEN: deriving physical size from bounds × scale_factor (causes float drift).
            // The registry is the single source of truth because it calls Surface::configure().
            let physical_size = self
                .multi_targets
                .configured_size_px(surface_id)
                .unwrap_or_else(|| {
                    // This should never happen if register_render_target was called.
                    debug_assert!(
                        false,
                        "INV-SCISSOR-001: configured_size_px not available for surface {:?}. \
                         Target must be registered before compile_multi().",
                        surface_id
                    );
                    (0, 0)
                });

            // HAL_DEBUG_FRAME_SIZES: Log compile_multi iteration (Probe C)
            if hal_dbg_enabled("HAL_DEBUG_FRAME_SIZES") {
                eprintln!(
                    "[HAL_FRAME] C. compile_multi: surface={:?} physical=({}, {}) logical=({}, {}) bounds=({:.1}, {:.1})",
                    surface_id.raw(),
                    physical_size.0,
                    physical_size.1,
                    logical_w,
                    logical_h,
                    surface_desc.bounds.width,
                    surface_desc.bounds.height,
                );
            }

            // Debug-only invariants for compile_multi (INV-CM-001 through INV-CM-004)
            #[cfg(debug_assertions)]
            {
                // INV-CM-001: physical_size must be non-zero
                debug_assert!(
                    physical_size.0 > 0 && physical_size.1 > 0,
                    "INV-CM-001: physical_size must be non-zero for surface {:?}, got ({}, {})",
                    surface_id,
                    physical_size.0,
                    physical_size.1
                );

                // INV-CM-002: logical_size must be non-zero
                debug_assert!(
                    logical_w > 0 && logical_h > 0,
                    "INV-CM-002: logical_size must be non-zero for surface {:?}, got ({}, {})",
                    surface_id,
                    logical_w,
                    logical_h
                );

                // INV-CM-003: physical_size must match registry (already guaranteed by configured_size_px)
                // This is a sanity check that the value we got is the same if re-fetched
                let re_fetched = self.multi_targets.configured_size_px(surface_id);
                debug_assert!(
                    re_fetched == Some(physical_size),
                    "INV-CM-003: physical_size mismatch for surface {:?}: stored={:?} vs fetched={:?}",
                    surface_id,
                    physical_size,
                    re_fetched
                );

                // INV-CM-004: scale_factor must be positive
                let sf = self.multi_targets.scale_factor(surface_id).unwrap_or(1.0);
                debug_assert!(
                    sf > 0.0,
                    "INV-CM-004: scale_factor must be positive for surface {:?}, got {}",
                    surface_id,
                    sf
                );
            }

            // INV-SCALE-001: Use per-target scale factor from registry
            let scale_factor = self.multi_targets.scale_factor(surface_id).unwrap_or(1.0);

            // SPEC-HAL-081B: Compute offset for this target's globals in the slab buffer
            // Capacity was ensured above via ensure_globals_slab_capacity()
            let target_index = target_descriptors.len();
            let globals_offset = (target_index as u64 * GLOBALS_UNIFORM_ALIGNMENT) as u32;

            // INV-GLOBALS-OFFSET: Dynamic offset must be aligned and within buffer bounds
            #[cfg(debug_assertions)]
            {
                debug_assert!(
                    globals_offset as u64 % GLOBALS_UNIFORM_ALIGNMENT == 0,
                    "INV-GLOBALS-OFFSET: globals_offset {} not aligned to {}",
                    globals_offset,
                    GLOBALS_UNIFORM_ALIGNMENT
                );
                let globals_end = globals_offset as u64 + std::mem::size_of::<Globals>() as u64;
                let buffer_size = self.globals_slab_capacity as u64 * GLOBALS_UNIFORM_ALIGNMENT;
                debug_assert!(
                    globals_end <= buffer_size,
                    "INV-GLOBALS-OFFSET: globals_offset {} + sizeof(Globals) {} = {} exceeds buffer size {}",
                    globals_offset,
                    std::mem::size_of::<Globals>(),
                    globals_end,
                    buffer_size
                );
            }

            // SPEC-HAL-081B: Upload this target's globals to its distinct offset
            // This must happen during compile, not render, because all command buffers
            // will be submitted together and must reference different buffer regions.
            let proj_logical_w = physical_size.0 as f32 / scale_factor;
            let proj_logical_h = physical_size.1 as f32 / scale_factor;
            let globals = Globals::new(
                proj_logical_w,
                proj_logical_h,
                physical_size.0 as f32,
                physical_size.1 as f32,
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

            // SPEC-HAL-081B: Upload path globals at same offset (both use Globals struct)
            self.upload_path_globals(
                globals_offset,
                proj_logical_w,
                proj_logical_h,
                physical_size.0 as f32,
                physical_size.1 as f32,
            );

            // SPEC-HAL-163: Get this surface's scene data (INV-SCENE-001: surface-scoped)
            let surface_scene = draw_plan.surface_data.get(&surface_id);

            // SPEC-HAL-081B: Upload path clips for this target at its slot offset
            let path_clips_offset = (target_index as u64 * PATH_CLIPS_SLOT_SIZE) as u32;
            if let Some(scene) = surface_scene {
                self.upload_path_clips_at_offset(
                    path_clips_offset as u64,
                    &scene.path_clips,
                    physical_size.0 as f32,
                    physical_size.1 as f32,
                    scale_factor,
                );
            }

            target_descriptors.push(TargetDescriptor {
                surface_id,
                physical_size,
                logical_size,
                scale_factor,
                globals_offset,
                path_clips_offset,
            });

            // SPEC-HAL-163: Build per-surface vertices/indices and adjust batch ranges
            if let Some(scene) = surface_scene {
                // Build vertices/indices from this surface's primitives
                let (surf_vertices, surf_indices) =
                    self.build_buffers_from_surface_primitives(&scene.primitives);

                // Adjust batch ranges for global buffer offset and clone
                // SPEC-HAL-263: Per-pipeline offset adjustment
                let mut adjusted_batches = scene.batches.clone();
                for batch in &mut adjusted_batches {
                    match batch.key.pipeline {
                        crate::renderer::batcher::PipelineId::Image => {
                            batch.vertex_range.start += global_image_vertex_offset;
                            batch.index_range.start += global_image_index_offset;
                        }
                        // These pipelines use dedicated GPU buffers indexed from 0.
                        // Do NOT add any offset — their batch ranges are already correct.
                        crate::renderer::batcher::PipelineId::Shadow => {}
                        crate::renderer::batcher::PipelineId::Gradient => {}
                        crate::renderer::batcher::PipelineId::ColorPickerSv => {}
                        crate::renderer::batcher::PipelineId::RadialGauge => {}
                        crate::renderer::batcher::PipelineId::SdfRect => {} // SPEC-R-022: dedicated SDF rect buffers
                        _ => {
                            batch.vertex_range.start += global_vertex_offset;
                            batch.index_range.start += global_index_offset;
                        }
                    }
                }

                // Compute overlay_start_batch_idx for this surface
                let overlay_start_batch_idx = adjusted_batches
                    .iter()
                    .position(|b| b.key.z_layer >= crate::core::paint::LAYER_OVERLAY)
                    .unwrap_or(adjusted_batches.len());

                // Build FrameBatches for this surface
                let frame_batches = FrameBatches {
                    batches: adjusted_batches,
                    total_vertices: scene.total_vertices,
                    total_indices: scene.total_indices,
                    total_image_vertices: scene.total_image_vertices,
                    total_image_indices: scene.total_image_indices,
                    paths: scene.path_draws.clone(),
                    path_clips: scene.path_clips.clone(),
                    overlay_start_batch_idx,
                };

                // Build text quads for this surface
                let text_quads =
                    self.build_text_quads_from_surface_primitives(&scene.primitives, scale_factor);

                // INV-IMG-005 (Compile-Phase Texture Validation):
                // Every Image batch must reference a registered texture.
                // Debug: panic. Release: warn + skip batch.
                for batch in &frame_batches.batches {
                    if batch.key.pipeline != PipelineId::Image {
                        continue;
                    }
                    if let Some(tex_id) = batch.key.texture_id {
                        if !self.image_textures.contains_key(&tex_id) {
                            #[cfg(debug_assertions)]
                            panic!(
                                "INV-IMG-005: Image batch references texture_id={} which is not registered. \
                                 Register the texture before submitting ImageNodes to the scene.",
                                tex_id
                            );
                            #[cfg(not(debug_assertions))]
                            {
                                tracing::warn!(
                                    texture_id = tex_id,
                                    "INV-IMG-005: Skipping image batch — texture_id not registered"
                                );
                            }
                        }
                    }
                }

                // Prepare rounded clips for this surface
                let rounded_clip_offsets =
                    self.prepare_rounded_clips(&frame_batches, logical_w, logical_h);

                // Convert clear color
                let clear_color = wgpu::Color {
                    r: scene.clear_color.r as f64,
                    g: scene.clear_color.g as f64,
                    b: scene.clear_color.b as f64,
                    a: scene.clear_color.a as f64,
                };

                // Accumulate into global buffers
                all_vertices.extend(surf_vertices);
                all_indices.extend(surf_indices);

                // SPEC-HAL-263: Build and accumulate image vertices for this surface
                let (surf_image_verts, surf_image_idxs) =
                    Self::build_image_buffers_from_surface_primitives(&scene.primitives);
                all_image_vertices.extend(surf_image_verts);
                all_image_indices.extend(surf_image_idxs);

                // SPEC-R-013-v2: Build and accumulate shadow vertices for this surface
                let (surf_shadow_verts, surf_shadow_idxs, surf_shadow_params) =
                    Self::build_shadow_buffers_from_surface_primitives(&scene.primitives);
                let shadow_params_offsets = self.upload_shadow_params(&surf_shadow_params);
                all_shadow_vertices.extend(surf_shadow_verts);
                all_shadow_indices.extend(surf_shadow_idxs);

                // SPEC-R-012-v2: Build and accumulate gradient vertices for this surface
                let (surf_gradient_verts, surf_gradient_idxs, surf_gradient_params) =
                    Self::build_gradient_buffers_from_surface_primitives(&scene.primitives);
                let gradient_params_offsets = self.upload_gradient_params(&surf_gradient_params);
                all_gradient_vertices.extend(surf_gradient_verts);
                all_gradient_indices.extend(surf_gradient_idxs);

                // SPEC-HAL-272: Build and accumulate color picker SV vertices for this surface
                let (surf_cp_sv_verts, surf_cp_sv_idxs, surf_cp_sv_params) =
                    Self::build_color_picker_sv_buffers_from_surface_primitives(
                        &scene.primitives,
                        scale_factor,
                    );
                let color_picker_sv_params_offsets =
                    self.upload_color_picker_sv_params(&surf_cp_sv_params);
                if !surf_cp_sv_verts.is_empty() {
                    self.update_color_picker_sv_gpu_buffers(&surf_cp_sv_verts, &surf_cp_sv_idxs);
                }

                // SPEC-HAL-278: Build and accumulate radial gauge vertices for this surface
                let (surf_rg_verts, surf_rg_idxs, surf_rg_params) =
                    Self::build_radial_gauge_buffers_from_surface_primitives(
                        &scene.primitives,
                        scale_factor,
                    );
                let radial_gauge_params_offsets = self.upload_radial_gauge_params(&surf_rg_params);
                if !surf_rg_verts.is_empty() {
                    self.update_radial_gauge_gpu_buffers(&surf_rg_verts, &surf_rg_idxs);
                }

                // SPEC-R-022: Build and accumulate SDF rect vertices for this surface
                let (surf_sdf_verts, surf_sdf_idxs) =
                    Self::build_sdf_rect_buffers_from_surface_primitives(&scene.primitives);
                all_sdf_rect_vertices.extend(surf_sdf_verts);
                all_sdf_rect_indices.extend(surf_sdf_idxs);

                // Update global offsets for next surface
                global_vertex_offset += scene.total_vertices;
                global_index_offset += scene.total_indices;
                global_image_vertex_offset += scene.total_image_vertices;
                global_image_index_offset += scene.total_image_indices;

                // Store per-surface compiled data
                surface_data.insert(
                    surface_id,
                    SurfaceCompiledData {
                        frame_batches,
                        text_quads,
                        clear_color,
                        rounded_clip_offsets,
                        shadow_params_offsets,
                        gradient_params_offsets,
                        color_picker_sv_params_offsets,
                        radial_gauge_params_offsets,
                    },
                );
            } else {
                // INV-SCENE-005: Empty surface is valid
                let empty_frame_batches = FrameBatches {
                    batches: Vec::new(),
                    total_vertices: 0,
                    total_indices: 0,
                    total_image_vertices: 0,
                    total_image_indices: 0,
                    paths: Vec::new(),
                    path_clips: Vec::new(),
                    overlay_start_batch_idx: 0,
                };
                surface_data.insert(
                    surface_id,
                    SurfaceCompiledData {
                        frame_batches: empty_frame_batches,
                        text_quads: Vec::new(),
                        clear_color: wgpu::Color::BLACK,
                        rounded_clip_offsets: HashMap::new(),
                        shadow_params_offsets: HashMap::new(),
                        gradient_params_offsets: HashMap::new(),
                        color_picker_sv_params_offsets: HashMap::new(),
                        radial_gauge_params_offsets: HashMap::new(),
                    },
                );
            }
        }

        if target_descriptors.is_empty() {
            return Ok(None);
        }

        // SPEC-HAL-040 Stage 7: Validate pipelines before buffer operations
        self.validate_pipelines();

        // ========================================================================
        // SPEC-HAL-163: TRANSITIONAL COMPATIBILITY LAYER
        // ========================================================================
        //
        // This combined FrameBatches exists ONLY to feed the legacy GPU buffer
        // update path (`build_gpu_update` / `apply_gpu_update`), which expects
        // a single FrameBatches for the entire frame.
        //
        // **This is explicitly transitional.**
        //
        // Semantic limitations of combined batches:
        // - `overlay_start_batch_idx = 0` is NOT meaningful globally; overlay
        //   ordering is per-surface, computed in SurfaceCompiledData.
        // - Batch ordering across surfaces is now implicit (HashMap iteration
        //   order). Per-surface ordering is preserved within each surface.
        // - Path clip indices are surface-local; combined clips may have
        //   duplicates across surfaces.
        //
        // Future: GPU buffer management should be refactored to be per-surface
        // or explicitly multi-surface aware. This combined path is a bridge.
        // ========================================================================
        let mut combined_batches = Vec::new();
        let mut combined_paths = Vec::new();
        let mut combined_path_clips = Vec::new();
        // ====================================================================
        // SPEC-HAL-163 (INV-SCENE-004): DETERMINISTIC ITERATION REQUIRED
        // ====================================================================
        // MUST iterate in surface_stack order, NOT HashMap::values().
        // HashMap iteration is nondeterministic and violates INV-SCENE-004.
        // Reverting to `surface_data.values()` is an invariant violation.
        // ====================================================================
        for surface_desc in draw_plan.surface_stack.iter() {
            if let Some(surface_compiled) = surface_data.get(&surface_desc.id) {
                combined_batches.extend(surface_compiled.frame_batches.batches.clone());
                combined_paths.extend(surface_compiled.frame_batches.paths.clone());
                combined_path_clips.extend(surface_compiled.frame_batches.path_clips.clone());
            }
        }
        let combined_frame_batches = FrameBatches {
            batches: combined_batches,
            total_vertices: global_vertex_offset,
            total_indices: global_index_offset,
            total_image_vertices: global_image_vertex_offset,
            total_image_indices: global_image_index_offset,
            paths: combined_paths,
            path_clips: combined_path_clips,
            // TRANSITIONAL: Not meaningful for combined batches; per-surface
            // overlay ordering is in SurfaceCompiledData.frame_batches
            overlay_start_batch_idx: 0,
        };

        // SPEC-HAL-039: Update GPU buffers with combined data
        let update = self.build_gpu_update(
            self.last_batches.as_ref(),
            &combined_frame_batches,
            all_vertices,
            all_indices,
        );
        self.apply_gpu_update(update);

        // SPEC-HAL-263: Upload image geometry to dedicated GPU buffers
        self.update_image_gpu_buffers(&all_image_vertices, &all_image_indices);

        // SPEC-R-013-v2: Upload shadow geometry to dedicated GPU buffers
        self.update_shadow_gpu_buffers(&all_shadow_vertices, &all_shadow_indices);

        // SPEC-R-012-v2: Upload gradient geometry to dedicated GPU buffers
        self.update_gradient_gpu_buffers(&all_gradient_vertices, &all_gradient_indices);

        // SPEC-R-022: Upload SDF rect geometry to dedicated GPU buffers
        self.update_sdf_rect_gpu_buffers(&all_sdf_rect_vertices, &all_sdf_rect_indices);

        // INV-SIZE-001: Use first target's dimensions for text rendering
        let (text_scale_factor, text_physical_w, text_physical_h) =
            if let Some(first) = target_descriptors.first() {
                (
                    first.scale_factor,
                    first.physical_size.0,
                    first.physical_size.1,
                )
            } else {
                // No targets - use sensible defaults (nothing to render anyway)
                (1.0, 1, 1)
            };

        // SPEC-HAL-163: TRANSITIONAL - Build combined text quads for GPU buffer upload
        // Same rationale as combined FrameBatches above - legacy text buffer path
        // expects a single Vec<TextQuad> for the entire frame.
        // MUST iterate in surface_stack order (deterministic), NOT HashMap::values().
        let mut combined_text_quads = Vec::new();
        for surface_desc in draw_plan.surface_stack.iter() {
            if let Some(surface_compiled) = surface_data.get(&surface_desc.id) {
                combined_text_quads.extend(surface_compiled.text_quads.clone());
            }
        }

        // Build and upload text vertex/index buffers
        let (text_vertices, text_indices) = Self::build_text_buffers(
            &combined_text_quads,
            text_scale_factor,
            text_physical_w,
            text_physical_h,
        );
        self.update_text_gpu_buffers(&text_vertices, &text_indices);

        // SPEC-R-004: Prepare path batch (clips already uploaded per-target above)
        self.build_path_batch_from_frame(&combined_frame_batches);
        self.path_renderer.prepare_frame(&self.device, &self.queue);

        // Remember batch layout for next frame diff
        self.last_batches = Some(combined_frame_batches);

        Ok(Some(MultiTargetDrawPlan {
            target_descriptors,
            surface_data,
            surface_stack: draw_plan.surface_stack.clone(),
            _phase: Contracted::new(),
        }))
    }

    /// SPEC-HAL-163: Build vertex/index buffers from a surface's primitives.
    ///
    /// INV-SCENE-001: Each surface's primitives are processed independently.
    fn build_buffers_from_surface_primitives(
        &self,
        primitives: &[crate::renderer::batcher::FlatPrimitive],
    ) -> (Vec<RectVertex>, Vec<u16>) {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        for prim in primitives.iter() {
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
                PrimitiveData::Image { .. } => {} // SPEC-HAL-263: emitted via build_image_buffers
                PrimitiveData::Circle { .. } => {}
                PrimitiveData::Ellipse { .. } => {}
                PrimitiveData::Line { .. } => {}
                PrimitiveData::Polyline { .. } => {}
                PrimitiveData::Shadow { .. } => {} // SPEC-R-013-v2: separate shadow buffers
                PrimitiveData::GradientRect { .. } => {} // SPEC-R-012-v2: separate gradient buffers
                PrimitiveData::ColorPickerSv { .. } => {} // SPEC-HAL-272: separate SV buffers
                PrimitiveData::RadialGauge { .. } => {} // SPEC-HAL-278: separate radial gauge buffers
                PrimitiveData::SdfRect { .. } => {}     // SPEC-R-022: separate SDF rect buffers
            }
        }

        (vertices, indices)
    }

    /// SPEC-HAL-163: Build text quads from a surface's primitives.
    ///
    /// INV-SCENE-001: Each surface's primitives are processed independently.
    /// INV-SIZE-001: Takes scale_factor parameter for per-target rendering.
    fn build_text_quads_from_surface_primitives(
        &mut self,
        primitives: &[crate::renderer::batcher::FlatPrimitive],
        scale_factor: f32,
    ) -> Vec<TextQuad> {
        let mut text_quads = Vec::new();

        for prim in primitives.iter() {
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

                // SPEC-EXIT-A1: Emit background quads FIRST (selection/caret)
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
                    .font_metrics(*font_size, scale_factor);

                // SPEC-066 Fix: single-snap model - snap origin ONCE here
                let origin_phys_x = (position.x * scale_factor).floor();
                let origin_phys_y = (position.y * scale_factor).floor();

                // SPEC-HAL-066: Build quad params once per text primitive
                let quad_params = GlyphToQuadParams {
                    origin_phys_x,
                    origin_phys_y,
                    metrics,
                    scale_factor,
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
                            .rasterize_glyph(key, scale_factor)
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

    /// SPEC-HAL-081B: Render multi-target draw plan.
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

        // SPEC-HAL-264: Advance frame counter and evict stale mesh cache entries
        self.frame_counter += 1;
        self.mesh_cache.evict_stale(self.frame_counter, 120, 16);

        // SPEC-HAL-084: Phase ordering enforcement (debug only)
        #[cfg(debug_assertions)]
        {
            let current_epoch = self.frame_epoch.value();
            debug_assert!(
                self.last_compile_epoch.get() == Some(current_epoch),
                "SPEC-HAL-084 VIOLATION: render_multi() called without compile_multi() for epoch {}",
                current_epoch
            );
            debug_assert!(
                !self.compile_consumed.get(),
                "SPEC-HAL-084 VIOLATION: render_multi() called twice for epoch {}",
                current_epoch
            );
            self.compile_consumed.set(true);
        }

        let mut outputs = Vec::with_capacity(compiled.target_descriptors.len());

        for descriptor in compiled.target_descriptors.iter() {
            let surface_id = descriptor.surface_id;

            // INV-RT-005/008: Acquire the target via Registry before encoding.
            // This is the ONLY place where texture acquisition happens.
            // The guard is held for the entire encoding of this target.
            let guard = self.multi_targets.acquire(surface_id).expect(
                "INV-RT-008: render_multi() target must be registered; \
                 compile_multi() should have verified this",
            );

            // Debug assertion: target is now acquired.
            // INV-RT-004: While acquired, configure() will fail with ResizeWhileAcquired,
            // enforcing swapchain immutability during encoding.
            #[cfg(debug_assertions)]
            debug_assert!(
                self.multi_targets.is_acquired(surface_id),
                "INV-RT-008: Target {:?} must be acquired before encoding render passes",
                surface_id
            );

            // Acquire the surface texture just-in-time via the guard
            let surface_output = match guard.get_current_texture() {
                Ok(output) => output,
                Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                    // Surface needs reconfiguration - skip this target
                    tracing::warn!(
                        "SPEC-HAL-081B: Surface {:?} lost/outdated, skipping",
                        surface_id
                    );
                    continue;
                }
                Err(wgpu::SurfaceError::Timeout) => {
                    // Timeout - skip this target
                    continue;
                }
                Err(e) => {
                    // Fatal error - log and skip
                    tracing::error!("Surface {:?} error: {:?}", surface_id, e);
                    continue;
                }
            };

            let logical_size = descriptor.logical_size;
            let physical_size = descriptor.physical_size;
            let target_scale_factor = descriptor.scale_factor;
            let globals_offset = descriptor.globals_offset;
            let path_clips_offset = descriptor.path_clips_offset;

            let view = surface_output
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());

            // SPEC-HAL-081B: Globals were uploaded to distinct offsets during compile_multi().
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

            // SPEC-HAL-163: Get per-surface compiled data (INV-SCENE-004)
            let surface_compiled = match compiled.surface_data.get(&surface_id) {
                Some(data) => data,
                None => {
                    // INV-SCENE-005: Empty surface is valid, skip rendering
                    continue;
                }
            };

            // Render batches for this target using its per-surface data
            self.encode_render_passes_for_target(
                &mut encoder,
                &view,
                surface_id,
                target_scene_key,
                &surface_compiled.frame_batches,
                &surface_compiled.text_quads,
                &surface_compiled.rounded_clip_offsets,
                &surface_compiled.shadow_params_offsets,
                &surface_compiled.gradient_params_offsets,
                &surface_compiled.color_picker_sv_params_offsets,
                &surface_compiled.radial_gauge_params_offsets,
                surface_compiled.clear_color,
                globals_offset,
                path_clips_offset,
                logical_size,
                physical_size,
                target_scale_factor,
            );

            outputs.push(MultiTargetRenderOutput {
                surface_id,
                command_buffer: encoder.finish(),
                surface_output,
            });

            // guard drops here, releasing the target (INV-RT-007)
        }

        // Debug assertion: all guards dropped, no targets left acquired
        #[cfg(debug_assertions)]
        for output in &outputs {
            debug_assert!(
                !self.multi_targets.is_acquired(output.surface_id),
                "INV-RT-007: Target {:?} must be released after render_multi() completes",
                output.surface_id
            );
        }

        outputs
    }

    /// SPEC-HAL-081B: Encode render passes for a single target.
    ///
    /// This is the core rendering logic, used by `render_multi()` for each target
    /// in the render target set (N ≥ 1).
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
        surface_id: SurfaceId,
        target_scene_key: u64,
        frame_batches: &FrameBatches,
        text_quads: &[crate::core::scene::TextQuad],
        rounded_clip_offsets: &std::collections::HashMap<u64, u32>,
        shadow_params_offsets: &std::collections::HashMap<u64, u32>,
        gradient_params_offsets: &std::collections::HashMap<u64, u32>,
        color_picker_sv_params_offsets: &std::collections::HashMap<u64, u32>,
        radial_gauge_params_offsets: &std::collections::HashMap<u64, u32>,
        clear_color: wgpu::Color,
        globals_offset: u32,
        path_clips_offset: u32,
        logical_size: (u32, u32),
        physical_size: (u32, u32),
        scale_factor: f32,
    ) {
        // HAL_DEBUG_FRAME_SIZES: Log encode start (Probe D)
        if hal_dbg_enabled("HAL_DEBUG_FRAME_SIZES") {
            eprintln!(
                "[HAL_FRAME] D. encode: scene_key={} physical=({}, {}) logical=({}, {}) scale={}",
                target_scene_key,
                physical_size.0,
                physical_size.1,
                logical_size.0,
                logical_size.1,
                scale_factor,
            );
        }

        // INV-SCISSOR-001: Verify per-target dimensions are valid before encoding.
        // All scissor rects will be clamped to physical_size. If physical_size is
        // wrong (doesn't match configured surface), wgpu will panic on set_scissor_rect.
        #[cfg(debug_assertions)]
        {
            debug_assert!(
                physical_size.0 > 0 && physical_size.1 > 0,
                "INV-SCISSOR-001: physical_size must be non-zero, got {:?}",
                physical_size
            );
            debug_assert!(
                logical_size.0 > 0 && logical_size.1 > 0,
                "INV-SCISSOR-001: logical_size must be non-zero, got {:?}",
                logical_size
            );
            debug_assert!(
                scale_factor > 0.0 && scale_factor.is_finite(),
                "INV-SCISSOR-001: scale_factor must be positive and finite, got {}",
                scale_factor
            );

            // INV-PATH-SCISSOR: Verify path clips offset is properly aligned.
            // The fullscreen scissor (clip index 0) at this offset should equal
            // (0, 0, physical_size.width, physical_size.height) which was uploaded
            // during compile_multi() using this target's dimensions.
            debug_assert!(
                path_clips_offset as u64 % PATH_CLIPS_SLAB_ALIGNMENT == 0,
                "INV-PATH-SCISSOR: path_clips_offset {} not aligned to {}",
                path_clips_offset,
                PATH_CLIPS_SLAB_ALIGNMENT
            );
        }

        // ====================================================================
        // Background Prepass (non-text batches for LCD-AA)
        // ====================================================================
        // SPEC-HAL-081B: Get per-surface BG attachment
        let bg_view = self
            .multi_targets
            .get_bg_view(surface_id)
            .expect("INV-RENDER-PER-SURFACE-BG: BG attachment must exist for surface");
        let bg_size = self.multi_targets.get_bg_size(surface_id).unwrap_or((1, 1));

        // HAL_DEBUG_BG_PREPASS: Count batches that will be rendered in BG pass
        let bg_rect_batch_count = frame_batches
            .batches
            .iter()
            .filter(|b| {
                b.scene_key.get() == target_scene_key
                    && b.key.pipeline != crate::renderer::batcher::PipelineId::Text
                    && b.key.pipeline == crate::renderer::batcher::PipelineId::Rect
            })
            .count();
        let bg_path_count = frame_batches
            .paths
            .iter()
            .filter(|p| p.scene_key.get() == target_scene_key)
            .count();
        let bg_total_draws = bg_rect_batch_count + bg_path_count;

        if hal_dbg_enabled("HAL_DEBUG_BG_PREPASS") {
            let total_batches = frame_batches.batches.len();
            let rect_batches_any_key = frame_batches
                .batches
                .iter()
                .filter(|b| b.key.pipeline == crate::renderer::batcher::PipelineId::Rect)
                .count();
            let path_draw_cmds = self.path_renderer.batch().draw_commands.len();
            let rect_buf_state = if self.vertex_buffer.is_some() && self.index_buffer.is_some() {
                "Some"
            } else {
                "None"
            };
            let path_buf_state = if self.path_renderer.pipeline().vertex_buffer().is_some()
                && self.path_renderer.pipeline().index_buffer().is_some()
                && self.path_renderer.pipeline().instance_buffer().is_some()
            {
                "Some"
            } else {
                "None"
            };
            eprintln!(
                "[BG_PREPASS] surface={} scene_key={} text_quads={} total_batches={} rect_any_key={} bg_rect={} paths={}/{} rect_buf={} path_buf={} clear=({:.2},{:.2},{:.2},{:.2})",
                surface_id.raw(),
                target_scene_key,
                text_quads.len(),
                total_batches,
                rect_batches_any_key,
                bg_rect_batch_count,
                bg_path_count,
                path_draw_cmds,
                rect_buf_state,
                path_buf_state,
                clear_color.r,
                clear_color.g,
                clear_color.b,
                clear_color.a,
            );
        }

        // INV-BG-PREPASS: If text uses BG sampling (text_quads > 0), BG pass must have draws
        #[cfg(debug_assertions)]
        if !text_quads.is_empty() && bg_total_draws == 0 {
            debug_assert!(
                false,
                "INV-BG-PREPASS: sampling bg_view ({} text_quads) but bg pass has 0 draws (surface={}, scene_key={})",
                text_quads.len(),
                surface_id.raw(),
                target_scene_key
            );
        }

        {
            let mut bg_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Background Prepass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: bg_view,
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

            // INV-RENDER-SURFACE-STATE-RESET: Establish per-surface scissor baseline.
            // Attachment is per-surface bg_texture, sized exactly to configured physical size.
            let bg_attach_w = bg_size.0;
            let bg_attach_h = bg_size.1;
            #[cfg(debug_assertions)]
            debug_assert!(
                physical_size.0 <= bg_attach_w && physical_size.1 <= bg_attach_h,
                "INV-SCISSOR-ATTACHMENT (bg baseline): surface {} scissor ({}, {}) > attachment ({}, {})",
                surface_id.raw(),
                physical_size.0,
                physical_size.1,
                bg_attach_w,
                bg_attach_h
            );
            bg_pass.set_scissor_rect(0, 0, physical_size.0, physical_size.1);

            // Unified z-ordered dispatch loop for bg prepass batches.
            // All pipeline types are dispatched in a single pass over the batch list,
            // preserving z-order across pipeline boundaries.
            {
                use crate::renderer::batcher::PipelineId;
                let mut current_pipeline: Option<PipelineId> = None;

                for batch in frame_batches.batches.iter() {
                    if batch.scene_key.get() != target_scene_key {
                        continue;
                    }
                    if batch.key.pipeline == PipelineId::Text {
                        continue;
                    }

                    // Scissor clipping (common to all pipelines)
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

                    match batch.key.pipeline {
                        PipelineId::Rect => {
                            if let (Some(vb), Some(ib)) = (&self.vertex_buffer, &self.index_buffer)
                            {
                                if current_pipeline != Some(PipelineId::Rect) {
                                    bg_pass.set_pipeline(&self.rect_pipeline);
                                    bg_pass.set_vertex_buffer(0, vb.slice(..));
                                    bg_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                                    bg_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::Rect);
                                }

                                let clip_offset = rounded_clip_offsets
                                    .get(&batch.clip_state.hash)
                                    .copied()
                                    .unwrap_or(0);
                                bg_pass.set_bind_group(
                                    1,
                                    &self.rounded_clip_bind_group,
                                    &[clip_offset],
                                );

                                #[cfg(debug_assertions)]
                                {
                                    let end_x = sx as u64 + sw as u64;
                                    let end_y = sy as u64 + sh as u64;
                                    debug_assert!(
                                        end_x <= bg_attach_w as u64 && end_y <= bg_attach_h as u64,
                                        "INV-SCISSOR-ATTACHMENT (bg rect): scissor ({},{},{},{}) end=({},{}) > attachment ({}, {})",
                                        sx,
                                        sy,
                                        sw,
                                        sh,
                                        end_x,
                                        end_y,
                                        bg_attach_w,
                                        bg_attach_h
                                    );
                                }
                                bg_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                bg_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        PipelineId::Shadow => {
                            if let (Some(vb), Some(ib)) =
                                (&self.shadow_vertex_buffer, &self.shadow_index_buffer)
                            {
                                if current_pipeline != Some(PipelineId::Shadow) {
                                    bg_pass.set_pipeline(&self.shadow_pipeline);
                                    bg_pass.set_vertex_buffer(0, vb.slice(..));
                                    bg_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                                    bg_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::Shadow);
                                }

                                let params_hash = batch.key.texture_id.unwrap_or(0);
                                let params_offset = shadow_params_offsets
                                    .get(&params_hash)
                                    .copied()
                                    .unwrap_or(0);
                                bg_pass.set_bind_group(
                                    1,
                                    &self.shadow_params_bind_group,
                                    &[params_offset],
                                );

                                #[cfg(debug_assertions)]
                                {
                                    let end_x = sx as u64 + sw as u64;
                                    let end_y = sy as u64 + sh as u64;
                                    debug_assert!(
                                        end_x <= bg_attach_w as u64 && end_y <= bg_attach_h as u64,
                                        "INV-SCISSOR-ATTACHMENT (bg shadow): scissor ({},{},{},{}) end=({},{}) > attachment ({}, {})",
                                        sx,
                                        sy,
                                        sw,
                                        sh,
                                        end_x,
                                        end_y,
                                        bg_attach_w,
                                        bg_attach_h
                                    );
                                }
                                bg_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                bg_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        PipelineId::Gradient => {
                            if let (Some(vb), Some(ib)) =
                                (&self.gradient_vertex_buffer, &self.gradient_index_buffer)
                            {
                                if current_pipeline != Some(PipelineId::Gradient) {
                                    bg_pass.set_pipeline(&self.gradient_pipeline);
                                    bg_pass.set_vertex_buffer(0, vb.slice(..));
                                    bg_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                                    bg_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::Gradient);
                                }

                                let params_hash = batch.key.texture_id.unwrap_or(0);
                                let params_offset = gradient_params_offsets
                                    .get(&params_hash)
                                    .copied()
                                    .unwrap_or(0);
                                bg_pass.set_bind_group(
                                    1,
                                    &self.gradient_params_bind_group,
                                    &[params_offset],
                                );

                                bg_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                bg_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        PipelineId::ColorPickerSv => {
                            if let (Some(vb), Some(ib)) = (
                                &self.color_picker_sv_vertex_buffer,
                                &self.color_picker_sv_index_buffer,
                            ) {
                                if current_pipeline != Some(PipelineId::ColorPickerSv) {
                                    bg_pass.set_pipeline(&self.color_picker_sv_pipeline);
                                    bg_pass.set_vertex_buffer(0, vb.slice(..));
                                    bg_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                                    bg_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::ColorPickerSv);
                                }

                                let hue_bits = batch.key.texture_id.unwrap_or(0);
                                let params_offset = color_picker_sv_params_offsets
                                    .get(&hue_bits)
                                    .copied()
                                    .unwrap_or(0);
                                bg_pass.set_bind_group(
                                    1,
                                    &self.color_picker_sv_params_bind_group,
                                    &[params_offset],
                                );

                                bg_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                bg_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        PipelineId::SdfRect => {
                            if let (Some(vb), Some(ib)) =
                                (&self.sdf_rect_vertex_buffer, &self.sdf_rect_index_buffer)
                            {
                                if let Some(pipeline) = &self.sdf_rect_pipeline {
                                    if current_pipeline != Some(PipelineId::SdfRect) {
                                        bg_pass.set_pipeline(pipeline);
                                        bg_pass.set_vertex_buffer(0, vb.slice(..));
                                        bg_pass.set_index_buffer(
                                            ib.slice(..),
                                            wgpu::IndexFormat::Uint16,
                                        );
                                        bg_pass.set_bind_group(
                                            0,
                                            &self.rect_globals_bind_group,
                                            &[globals_offset],
                                        );
                                        current_pipeline = Some(PipelineId::SdfRect);
                                    }

                                    bg_pass.set_scissor_rect(sx, sy, sw, sh);

                                    let start = batch.index_range.start;
                                    let end = batch.index_range.end();
                                    bg_pass.draw_indexed(start..end, 0, 0..1);
                                }
                            }
                        }

                        PipelineId::RadialGauge => {
                            if let (Some(vb), Some(ib)) = (
                                &self.radial_gauge_vertex_buffer,
                                &self.radial_gauge_index_buffer,
                            ) {
                                if current_pipeline != Some(PipelineId::RadialGauge) {
                                    bg_pass.set_pipeline(&self.radial_gauge_pipeline);
                                    bg_pass.set_vertex_buffer(0, vb.slice(..));
                                    bg_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                                    bg_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::RadialGauge);
                                }

                                let param_hash = batch.key.texture_id.unwrap_or(0);
                                let params_offset = radial_gauge_params_offsets
                                    .get(&param_hash)
                                    .copied()
                                    .unwrap_or(0);
                                bg_pass.set_bind_group(
                                    1,
                                    &self.radial_gauge_params_bind_group,
                                    &[params_offset],
                                );

                                bg_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                bg_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        _ => {}
                    }
                }
            }

            // Render path draws for this target
            #[cfg(debug_assertions)]
            debug_assert!(
                physical_size.0 <= bg_attach_w && physical_size.1 <= bg_attach_h,
                "INV-SCISSOR-ATTACHMENT (bg path): surface {} scissor ({}, {}) > attachment ({}, {})",
                surface_id.raw(),
                physical_size.0,
                physical_size.1,
                bg_attach_w,
                bg_attach_h
            );
            bg_pass.set_scissor_rect(0, 0, physical_size.0, physical_size.1);
            let mut bg_paths_drawn = 0u32;
            let mut bg_paths_skipped_key = 0u32;
            let mut bg_paths_skipped_idx = 0u32;
            let mut bg_paths_skipped_buf = 0u32;
            for (idx, path) in frame_batches.paths.iter().enumerate() {
                if path.scene_key.get() != target_scene_key {
                    bg_paths_skipped_key += 1;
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
                        // SPEC-HAL-081B: Use per-target offset for path globals and clips
                        bg_pass.set_bind_group(0, &self.path_globals_bind_group, &[globals_offset]);
                        bg_pass.set_bind_group(
                            1,
                            &self.path_clips_bind_group,
                            &[path_clips_offset],
                        );
                        bg_pass.set_vertex_buffer(0, vb.slice(..));
                        bg_pass.set_vertex_buffer(1, inst.slice(..));
                        bg_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                        bg_pass.draw_indexed(
                            cmd.start_index..(cmd.start_index + cmd.index_count),
                            0,
                            cmd.instance_id..(cmd.instance_id + 1),
                        );
                        bg_paths_drawn += 1;
                    } else {
                        bg_paths_skipped_buf += 1;
                    }
                } else {
                    bg_paths_skipped_idx += 1;
                }
            }
            if hal_dbg_enabled("HAL_DEBUG_BG_PREPASS") {
                eprintln!(
                    "[BG_PASS_PATHS] drawn={} skipped_key={} skipped_idx={} skipped_buf={}",
                    bg_paths_drawn,
                    bg_paths_skipped_key,
                    bg_paths_skipped_idx,
                    bg_paths_skipped_buf
                );
            }

            // HAL_DEBUG_PATH_VIS: Per-target PATH visibility sanity check
            if hal_dbg_enabled("HAL_DEBUG_PATH_VIS") {
                let paths_expected = frame_batches
                    .paths
                    .iter()
                    .filter(|p| p.scene_key.get() == target_scene_key)
                    .count();
                let vb_state = if self.path_renderer.pipeline().vertex_buffer().is_some() {
                    "Some"
                } else {
                    "None"
                };
                let ib_state = if self.path_renderer.pipeline().index_buffer().is_some() {
                    "Some"
                } else {
                    "None"
                };
                let inst_state = if self.path_renderer.pipeline().instance_buffer().is_some() {
                    "Some"
                } else {
                    "None"
                };
                eprintln!(
                    "[PATH_VIS] surface={} pass=bg expected={} issued={} vb={} ib={} inst={} globals_off={} scissor=(0,0,{},{})",
                    surface_id.raw(),
                    paths_expected,
                    bg_paths_drawn,
                    vb_state,
                    ib_state,
                    inst_state,
                    globals_offset,
                    physical_size.0,
                    physical_size.1,
                );
            }
        }

        // ====================================================================
        // Main Pass (all content + text with LCD-AA)
        // ====================================================================
        // Compute overlay split point before main pass (needed for overlay pass later)
        let overlay_start = frame_batches.overlay_start_batch_idx;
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

            // INV-RENDER-SURFACE-STATE-RESET: Establish per-surface scissor baseline.
            // Each surface must initialize scissor state before any draw.
            // This prevents scissor leaking across surfaces in multi-window scenarios.
            // Attachment is surface view; scissor = attachment size (trivially valid).
            main_pass.set_scissor_rect(0, 0, physical_size.0, physical_size.1);

            // Unified z-ordered dispatch loop for underlay batches.
            // All pipeline types are dispatched in a single pass over the batch list,
            // preserving z-order across pipeline boundaries.
            {
                use crate::renderer::batcher::PipelineId;
                let mut current_pipeline: Option<PipelineId> = None;

                for batch in frame_batches.batches[..overlay_start].iter() {
                    if batch.scene_key.get() != target_scene_key {
                        continue;
                    }
                    if batch.key.pipeline == PipelineId::Text {
                        continue;
                    }

                    // Scissor clipping (common to all pipelines)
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

                    match batch.key.pipeline {
                        PipelineId::Rect => {
                            if let (Some(vb), Some(ib)) = (&self.vertex_buffer, &self.index_buffer)
                            {
                                if current_pipeline != Some(PipelineId::Rect) {
                                    main_pass.set_pipeline(&self.rect_pipeline);
                                    main_pass.set_vertex_buffer(0, vb.slice(..));
                                    main_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                                    main_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::Rect);
                                }

                                let clip_offset = rounded_clip_offsets
                                    .get(&batch.clip_state.hash)
                                    .copied()
                                    .unwrap_or(0);
                                main_pass.set_bind_group(
                                    1,
                                    &self.rounded_clip_bind_group,
                                    &[clip_offset],
                                );

                                #[cfg(debug_assertions)]
                                {
                                    let end_x = sx as u64 + sw as u64;
                                    let end_y = sy as u64 + sh as u64;
                                    debug_assert!(
                                        end_x <= physical_size.0 as u64
                                            && end_y <= physical_size.1 as u64,
                                        "INV-SCISSOR-ATTACHMENT (main rect underlay): scissor ({},{},{},{}) end=({},{}) > attachment ({}, {})",
                                        sx,
                                        sy,
                                        sw,
                                        sh,
                                        end_x,
                                        end_y,
                                        physical_size.0,
                                        physical_size.1
                                    );
                                }
                                main_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                main_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        PipelineId::Shadow => {
                            if let (Some(vb), Some(ib)) =
                                (&self.shadow_vertex_buffer, &self.shadow_index_buffer)
                            {
                                if current_pipeline != Some(PipelineId::Shadow) {
                                    main_pass.set_pipeline(&self.shadow_pipeline);
                                    main_pass.set_vertex_buffer(0, vb.slice(..));
                                    main_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                                    main_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::Shadow);
                                }

                                let params_hash = batch.key.texture_id.unwrap_or(0);
                                let params_offset = shadow_params_offsets
                                    .get(&params_hash)
                                    .copied()
                                    .unwrap_or(0);
                                main_pass.set_bind_group(
                                    1,
                                    &self.shadow_params_bind_group,
                                    &[params_offset],
                                );

                                main_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                main_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        PipelineId::Gradient => {
                            if let (Some(vb), Some(ib)) =
                                (&self.gradient_vertex_buffer, &self.gradient_index_buffer)
                            {
                                if current_pipeline != Some(PipelineId::Gradient) {
                                    main_pass.set_pipeline(&self.gradient_pipeline);
                                    main_pass.set_vertex_buffer(0, vb.slice(..));
                                    main_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                                    main_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::Gradient);
                                }

                                let params_hash = batch.key.texture_id.unwrap_or(0);
                                let params_offset = gradient_params_offsets
                                    .get(&params_hash)
                                    .copied()
                                    .unwrap_or(0);
                                main_pass.set_bind_group(
                                    1,
                                    &self.gradient_params_bind_group,
                                    &[params_offset],
                                );

                                main_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                main_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        PipelineId::ColorPickerSv => {
                            if let (Some(vb), Some(ib)) = (
                                &self.color_picker_sv_vertex_buffer,
                                &self.color_picker_sv_index_buffer,
                            ) {
                                if current_pipeline != Some(PipelineId::ColorPickerSv) {
                                    main_pass.set_pipeline(&self.color_picker_sv_pipeline);
                                    main_pass.set_vertex_buffer(0, vb.slice(..));
                                    main_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                                    main_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::ColorPickerSv);
                                }

                                let hue_bits = batch.key.texture_id.unwrap_or(0);
                                let params_offset = color_picker_sv_params_offsets
                                    .get(&hue_bits)
                                    .copied()
                                    .unwrap_or(0);
                                main_pass.set_bind_group(
                                    1,
                                    &self.color_picker_sv_params_bind_group,
                                    &[params_offset],
                                );

                                main_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                main_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        PipelineId::SdfRect => {
                            if let (Some(vb), Some(ib)) =
                                (&self.sdf_rect_vertex_buffer, &self.sdf_rect_index_buffer)
                            {
                                if let Some(pipeline) = &self.sdf_rect_pipeline {
                                    if current_pipeline != Some(PipelineId::SdfRect) {
                                        main_pass.set_pipeline(pipeline);
                                        main_pass.set_vertex_buffer(0, vb.slice(..));
                                        main_pass.set_index_buffer(
                                            ib.slice(..),
                                            wgpu::IndexFormat::Uint16,
                                        );
                                        main_pass.set_bind_group(
                                            0,
                                            &self.rect_globals_bind_group,
                                            &[globals_offset],
                                        );
                                        current_pipeline = Some(PipelineId::SdfRect);
                                    }

                                    main_pass.set_scissor_rect(sx, sy, sw, sh);

                                    let start = batch.index_range.start;
                                    let end = batch.index_range.end();
                                    main_pass.draw_indexed(start..end, 0, 0..1);
                                }
                            }
                        }

                        PipelineId::RadialGauge => {
                            if let (Some(vb), Some(ib)) = (
                                &self.radial_gauge_vertex_buffer,
                                &self.radial_gauge_index_buffer,
                            ) {
                                if current_pipeline != Some(PipelineId::RadialGauge) {
                                    main_pass.set_pipeline(&self.radial_gauge_pipeline);
                                    main_pass.set_vertex_buffer(0, vb.slice(..));
                                    main_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                                    main_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::RadialGauge);
                                }

                                let param_hash = batch.key.texture_id.unwrap_or(0);
                                let params_offset = radial_gauge_params_offsets
                                    .get(&param_hash)
                                    .copied()
                                    .unwrap_or(0);
                                main_pass.set_bind_group(
                                    1,
                                    &self.radial_gauge_params_bind_group,
                                    &[params_offset],
                                );

                                main_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                main_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        PipelineId::Image => {
                            if let (Some(vb), Some(ib)) =
                                (&self.image_vertex_buffer, &self.image_index_buffer)
                            {
                                if current_pipeline != Some(PipelineId::Image) {
                                    main_pass.set_pipeline(&self.image_pipeline);
                                    main_pass.set_vertex_buffer(0, vb.slice(..));
                                    main_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                                    main_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::Image);
                                }

                                // INV-IMG-001: Execute-phase resource guard
                                #[cfg(debug_assertions)]
                                {
                                    let end = batch.index_range.end();
                                    debug_assert!(
                                        end <= self.image_index_capacity,
                                        "INV-IMG-001: Image batch index range {}..{} exceeds compiled buffer capacity {}",
                                        batch.index_range.start,
                                        end,
                                        self.image_index_capacity
                                    );
                                }

                                // INV-IMG-001: Per-texture entry lookup
                                let tex_id = match batch.key.texture_id {
                                    Some(id) => id,
                                    None => continue,
                                };
                                let image_entry = match self.image_textures.get(&tex_id) {
                                    Some(entry) => entry,
                                    None => {
                                        #[cfg(debug_assertions)]
                                        panic!(
                                            "INV-IMG-001: Execute phase found no entry for texture_id={} — INV-IMG-005 should have rejected this at compile",
                                            tex_id
                                        );
                                        #[cfg(not(debug_assertions))]
                                        continue;
                                    }
                                };

                                // Rounded clip dynamic offset (same model as Rect)
                                let clip_offset = rounded_clip_offsets
                                    .get(&batch.clip_state.hash)
                                    .copied()
                                    .unwrap_or(0);
                                #[cfg(debug_assertions)]
                                debug_assert!(
                                    rounded_clip_offsets.contains_key(&batch.clip_state.hash),
                                    "INV-IMG-001: Image batch clip_state.hash={} not in rounded_clip_offsets",
                                    batch.clip_state.hash
                                );
                                main_pass.set_bind_group(
                                    1,
                                    &image_entry.bind_group,
                                    &[clip_offset],
                                );

                                main_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                main_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        _ => {}
                    }
                }
            }

            // Render path draws
            // DIAG-SCISSOR-RESET: Force full-surface scissor before PATH to prevent
            // scissor leakage from previous rect batches (which set per-clip scissors).
            main_pass.set_scissor_rect(0, 0, physical_size.0, physical_size.1);

            let mut main_paths_drawn = 0u32;
            let mut main_paths_skipped_key = 0u32;
            let mut main_paths_skipped_idx = 0u32;
            let mut main_paths_skipped_buf = 0u32;
            for (idx, path) in frame_batches.paths.iter().enumerate() {
                if path.scene_key.get() != target_scene_key {
                    main_paths_skipped_key += 1;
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
                        // SPEC-HAL-081B: Use per-target offset for path globals and clips
                        main_pass.set_bind_group(
                            0,
                            &self.path_globals_bind_group,
                            &[globals_offset],
                        );
                        main_pass.set_bind_group(
                            1,
                            &self.path_clips_bind_group,
                            &[path_clips_offset],
                        );
                        main_pass.set_vertex_buffer(0, vb.slice(..));
                        main_pass.set_vertex_buffer(1, inst.slice(..));
                        main_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                        main_pass.draw_indexed(
                            cmd.start_index..(cmd.start_index + cmd.index_count),
                            0,
                            cmd.instance_id..(cmd.instance_id + 1),
                        );
                        main_paths_drawn += 1;
                    } else {
                        main_paths_skipped_buf += 1;
                    }
                } else {
                    main_paths_skipped_idx += 1;
                }
            }
            if hal_dbg_enabled("HAL_DEBUG_BG_PREPASS") {
                eprintln!(
                    "[MAIN_PASS_PATHS] drawn={} skipped_key={} skipped_idx={} skipped_buf={}",
                    main_paths_drawn,
                    main_paths_skipped_key,
                    main_paths_skipped_idx,
                    main_paths_skipped_buf
                );
            }

            // HAL_DEBUG_PATH_VIS: Per-target PATH visibility sanity check (main pass)
            if hal_dbg_enabled("HAL_DEBUG_PATH_VIS") {
                let paths_expected = frame_batches
                    .paths
                    .iter()
                    .filter(|p| p.scene_key.get() == target_scene_key)
                    .count();
                let vb_state = if self.path_renderer.pipeline().vertex_buffer().is_some() {
                    "Some"
                } else {
                    "None"
                };
                let ib_state = if self.path_renderer.pipeline().index_buffer().is_some() {
                    "Some"
                } else {
                    "None"
                };
                let inst_state = if self.path_renderer.pipeline().instance_buffer().is_some() {
                    "Some"
                } else {
                    "None"
                };
                eprintln!(
                    "[PATH_VIS] surface={} pass=main expected={} issued={} vb={} ib={} inst={} globals_off={} scissor=(0,0,{},{})",
                    surface_id.raw(),
                    paths_expected,
                    main_paths_drawn,
                    vb_state,
                    ib_state,
                    inst_state,
                    globals_offset,
                    physical_size.0,
                    physical_size.1,
                );
            }

            // Render text with per-clip-region batching
            // Text quads are grouped by clip_rect to ensure proper scissoring.
            // Quads with clip_rect=None use fullscreen scissor.
            // Quads with clip_rect=Some(rect) use that rect as scissor.
            // DIAG-SCISSOR-RESET: Force full-surface scissor before TEXT to prevent
            // scissor leakage from PATH draws (which don't set their own scissor).
            main_pass.set_scissor_rect(0, 0, physical_size.0, physical_size.1);

            if !text_quads.is_empty() {
                // SPEC-HAL-081B: Get per-surface text bind group (includes per-surface bg_view)
                let text_bind_group = self
                    .multi_targets
                    .get_text_bind_group(surface_id)
                    .expect("INV-RENDER-PER-SURFACE-BG: text_bind_group must exist for surface");
                if let (Some(tvb), Some(tib)) = (&self.text_vertex_buffer, &self.text_index_buffer)
                {
                    main_pass.set_pipeline(&self.text_pipeline.pipeline);
                    main_pass.set_vertex_buffer(0, tvb.slice(..));
                    main_pass.set_index_buffer(tib.slice(..), wgpu::IndexFormat::Uint16);
                    main_pass.set_bind_group(0, &self.rect_globals_bind_group, &[globals_offset]);
                    main_pass.set_bind_group(1, text_bind_group, &[]);

                    // Batch text quads by clip_rect for proper scissoring
                    // Track current clip to minimize scissor changes
                    let mut current_clip: Option<Option<RectF>> = None;
                    let mut batch_start: u32 = 0;

                    for (i, quad) in text_quads.iter().enumerate() {
                        let quad_clip = quad.clip_rect;

                        // Check if clip changed
                        if current_clip.is_none() || current_clip != Some(quad_clip) {
                            // Flush previous batch if any
                            if let Some(_) = current_clip {
                                let batch_end = (i * 6) as u32;
                                if batch_end > batch_start {
                                    main_pass.draw_indexed(batch_start..batch_end, 0, 0..1);
                                }
                            }

                            // Set new scissor
                            let (sx, sy, sw, sh) = match quad_clip {
                                None => (0, 0, physical_size.0, physical_size.1),
                                Some(clip) => Self::clip_rect_to_scissor_for_target(
                                    Some(&clip),
                                    logical_size.0,
                                    logical_size.1,
                                    physical_size.0,
                                    physical_size.1,
                                    scale_factor,
                                ),
                            };
                            #[cfg(debug_assertions)]
                            {
                                let end_x = sx as u64 + sw as u64;
                                let end_y = sy as u64 + sh as u64;
                                debug_assert!(
                                    end_x <= physical_size.0 as u64
                                        && end_y <= physical_size.1 as u64,
                                    "INV-SCISSOR-ATTACHMENT (main text): scissor ({},{},{},{}) end=({},{}) > attachment ({}, {})",
                                    sx,
                                    sy,
                                    sw,
                                    sh,
                                    end_x,
                                    end_y,
                                    physical_size.0,
                                    physical_size.1
                                );
                            }
                            main_pass.set_scissor_rect(sx, sy, sw, sh);

                            current_clip = Some(quad_clip);
                            batch_start = (i * 6) as u32;
                        }
                    }

                    // Flush final batch
                    let final_end = (text_quads.len() * 6) as u32;
                    if final_end > batch_start {
                        main_pass.draw_indexed(batch_start..final_end, 0, 0..1);
                    }
                }
            }
        }

        // ====================================================================
        // Overlay Pass (carets and other overlays above text)
        // Separate pass to avoid pipeline/scissor thrashing during resize.
        // Only created if there are overlay batches to draw.
        // ====================================================================
        if overlay_start < frame_batches.batches.len() {
            let mut overlay_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Overlay Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load, // Preserve main pass content
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            // Full-surface scissor once
            overlay_pass.set_scissor_rect(0, 0, physical_size.0, physical_size.1);

            // Unified z-ordered dispatch loop for overlay batches.
            // All pipeline types are dispatched in a single pass over the batch list,
            // preserving z-order across pipeline boundaries.
            {
                use crate::renderer::batcher::PipelineId;
                let mut current_pipeline: Option<PipelineId> = None;

                for batch in frame_batches.batches[overlay_start..].iter() {
                    if batch.scene_key.get() != target_scene_key {
                        continue;
                    }
                    if batch.key.pipeline == PipelineId::Text {
                        continue;
                    }

                    // Scissor clipping (common to all pipelines)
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

                    match batch.key.pipeline {
                        PipelineId::Rect => {
                            if let (Some(vb), Some(ib)) = (&self.vertex_buffer, &self.index_buffer)
                            {
                                if current_pipeline != Some(PipelineId::Rect) {
                                    overlay_pass.set_pipeline(&self.rect_pipeline);
                                    overlay_pass.set_vertex_buffer(0, vb.slice(..));
                                    overlay_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                                    overlay_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::Rect);
                                }

                                let clip_offset = rounded_clip_offsets
                                    .get(&batch.clip_state.hash)
                                    .copied()
                                    .unwrap_or(0);
                                overlay_pass.set_bind_group(
                                    1,
                                    &self.rounded_clip_bind_group,
                                    &[clip_offset],
                                );

                                overlay_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                overlay_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        PipelineId::Shadow => {
                            if let (Some(vb), Some(ib)) =
                                (&self.shadow_vertex_buffer, &self.shadow_index_buffer)
                            {
                                if current_pipeline != Some(PipelineId::Shadow) {
                                    overlay_pass.set_pipeline(&self.shadow_pipeline);
                                    overlay_pass.set_vertex_buffer(0, vb.slice(..));
                                    overlay_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                                    overlay_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::Shadow);
                                }

                                let params_hash = batch.key.texture_id.unwrap_or(0);
                                let params_offset = shadow_params_offsets
                                    .get(&params_hash)
                                    .copied()
                                    .unwrap_or(0);
                                overlay_pass.set_bind_group(
                                    1,
                                    &self.shadow_params_bind_group,
                                    &[params_offset],
                                );

                                overlay_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                overlay_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        PipelineId::Gradient => {
                            if let (Some(vb), Some(ib)) =
                                (&self.gradient_vertex_buffer, &self.gradient_index_buffer)
                            {
                                if current_pipeline != Some(PipelineId::Gradient) {
                                    overlay_pass.set_pipeline(&self.gradient_pipeline);
                                    overlay_pass.set_vertex_buffer(0, vb.slice(..));
                                    overlay_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                                    overlay_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::Gradient);
                                }

                                let params_hash = batch.key.texture_id.unwrap_or(0);
                                let params_offset = gradient_params_offsets
                                    .get(&params_hash)
                                    .copied()
                                    .unwrap_or(0);
                                overlay_pass.set_bind_group(
                                    1,
                                    &self.gradient_params_bind_group,
                                    &[params_offset],
                                );

                                overlay_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                overlay_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        PipelineId::ColorPickerSv => {
                            if let (Some(vb), Some(ib)) = (
                                &self.color_picker_sv_vertex_buffer,
                                &self.color_picker_sv_index_buffer,
                            ) {
                                if current_pipeline != Some(PipelineId::ColorPickerSv) {
                                    overlay_pass.set_pipeline(&self.color_picker_sv_pipeline);
                                    overlay_pass.set_vertex_buffer(0, vb.slice(..));
                                    overlay_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                                    overlay_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::ColorPickerSv);
                                }

                                let hue_bits = batch.key.texture_id.unwrap_or(0);
                                let params_offset = color_picker_sv_params_offsets
                                    .get(&hue_bits)
                                    .copied()
                                    .unwrap_or(0);
                                overlay_pass.set_bind_group(
                                    1,
                                    &self.color_picker_sv_params_bind_group,
                                    &[params_offset],
                                );

                                overlay_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                overlay_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        PipelineId::SdfRect => {
                            if let (Some(vb), Some(ib)) =
                                (&self.sdf_rect_vertex_buffer, &self.sdf_rect_index_buffer)
                            {
                                if let Some(pipeline) = &self.sdf_rect_pipeline {
                                    if current_pipeline != Some(PipelineId::SdfRect) {
                                        overlay_pass.set_pipeline(pipeline);
                                        overlay_pass.set_vertex_buffer(0, vb.slice(..));
                                        overlay_pass.set_index_buffer(
                                            ib.slice(..),
                                            wgpu::IndexFormat::Uint16,
                                        );
                                        overlay_pass.set_bind_group(
                                            0,
                                            &self.rect_globals_bind_group,
                                            &[globals_offset],
                                        );
                                        current_pipeline = Some(PipelineId::SdfRect);
                                    }

                                    overlay_pass.set_scissor_rect(sx, sy, sw, sh);

                                    let start = batch.index_range.start;
                                    let end = batch.index_range.end();
                                    overlay_pass.draw_indexed(start..end, 0, 0..1);
                                }
                            }
                        }

                        PipelineId::RadialGauge => {
                            if let (Some(vb), Some(ib)) = (
                                &self.radial_gauge_vertex_buffer,
                                &self.radial_gauge_index_buffer,
                            ) {
                                if current_pipeline != Some(PipelineId::RadialGauge) {
                                    overlay_pass.set_pipeline(&self.radial_gauge_pipeline);
                                    overlay_pass.set_vertex_buffer(0, vb.slice(..));
                                    overlay_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                                    overlay_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::RadialGauge);
                                }

                                let param_hash = batch.key.texture_id.unwrap_or(0);
                                let params_offset = radial_gauge_params_offsets
                                    .get(&param_hash)
                                    .copied()
                                    .unwrap_or(0);
                                overlay_pass.set_bind_group(
                                    1,
                                    &self.radial_gauge_params_bind_group,
                                    &[params_offset],
                                );

                                overlay_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                overlay_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        PipelineId::Image => {
                            if let (Some(vb), Some(ib)) =
                                (&self.image_vertex_buffer, &self.image_index_buffer)
                            {
                                if current_pipeline != Some(PipelineId::Image) {
                                    overlay_pass.set_pipeline(&self.image_pipeline);
                                    overlay_pass.set_vertex_buffer(0, vb.slice(..));
                                    overlay_pass
                                        .set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                                    overlay_pass.set_bind_group(
                                        0,
                                        &self.rect_globals_bind_group,
                                        &[globals_offset],
                                    );
                                    current_pipeline = Some(PipelineId::Image);
                                }

                                // INV-IMG-001: Execute-phase resource guard — assert compile prepared this batch.
                                #[cfg(debug_assertions)]
                                {
                                    let end = batch.index_range.end();
                                    debug_assert!(
                                        end <= self.image_index_capacity,
                                        "INV-IMG-001: Image batch index range {}..{} exceeds compiled buffer capacity {}",
                                        batch.index_range.start,
                                        end,
                                        self.image_index_capacity
                                    );
                                }

                                // INV-IMG-001: Per-texture entry lookup — overlay (INV-IMG-005 should have caught missing).
                                let tex_id = match batch.key.texture_id {
                                    Some(id) => id,
                                    None => continue,
                                };
                                let image_entry = match self.image_textures.get(&tex_id) {
                                    Some(entry) => entry,
                                    None => {
                                        #[cfg(debug_assertions)]
                                        panic!(
                                            "INV-IMG-001: Execute phase found no entry for overlay texture_id={} — INV-IMG-005 should have rejected this at compile",
                                            tex_id
                                        );
                                        #[cfg(not(debug_assertions))]
                                        continue;
                                    }
                                };

                                // Rounded clip dynamic offset (same model as Rect)
                                let clip_offset = rounded_clip_offsets
                                    .get(&batch.clip_state.hash)
                                    .copied()
                                    .unwrap_or(0);
                                #[cfg(debug_assertions)]
                                debug_assert!(
                                    rounded_clip_offsets.contains_key(&batch.clip_state.hash),
                                    "INV-IMG-001: Overlay image batch clip_state.hash={} not in rounded_clip_offsets",
                                    batch.clip_state.hash
                                );
                                overlay_pass.set_bind_group(
                                    1,
                                    &image_entry.bind_group,
                                    &[clip_offset],
                                );

                                overlay_pass.set_scissor_rect(sx, sy, sw, sh);

                                let start = batch.index_range.start;
                                let end = batch.index_range.end();
                                overlay_pass.draw_indexed(start..end, 0, 0..1);
                            }
                        }

                        _ => {}
                    }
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
        // SPEC-HAL-085: Globals struct is shared across all pipelines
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
    // SPEC-HAL-024 Stage 7: Logical→Physical Conversion Contract Tests
    // ========================================================================

    /// SPEC-HAL-024 Stage 7: Test helper to verify logical→physical conversion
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

    /// SPEC-HAL-024 Stage 7: Given an absolute_paint_rect in logical coords,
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

    /// SPEC-HAL-024 Stage 7: Verify clamping behavior at viewport boundaries.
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

    /// SPEC-HAL-024 Stage 7: Negative coords get clamped to 0.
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
    // SPEC-HAL-081B: Globals Slab Capacity Growth Tests
    // ========================================================================

    /// SPEC-HAL-081B: Verify globals slab capacity growth formula has no arbitrary cap.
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

    /// SPEC-HAL-081B: Verify GLOBALS_UNIFORM_ALIGNMENT is appropriate for dynamic offsets.
    #[test]
    fn test_globals_uniform_alignment() {
        // WGPU requires min_uniform_buffer_offset_alignment of 256 bytes
        assert_eq!(GLOBALS_UNIFORM_ALIGNMENT, 256);

        // Globals struct (80 bytes) must fit within one aligned slot
        assert!(std::mem::size_of::<Globals>() <= GLOBALS_UNIFORM_ALIGNMENT as usize);
    }

    #[test]
    fn radial_gauge_uniform_fits_slot() {
        let size = std::mem::size_of::<RadialGaugeParamsUniform>();
        assert!(
            size <= 256,
            "RadialGaugeParamsUniform is {} bytes, exceeds 256-byte slot",
            size
        );
    }
}
