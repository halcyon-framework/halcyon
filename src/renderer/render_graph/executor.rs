//! Prepared inputs for render graph pass encoding (SPEC-HAL-084).
//!
//! The Compile phase bundles the topology and resource bindings. Execute
//! combines that bundle with target draw data, renderer resources and the
//! caller's command encoder to build each pass context.

use super::{
    resources::{AttachmentHandle, BufferHandle},
    topology::RenderGraphTopology,
};
use crate::{
    core::{
        math::{RectF, Size},
        scene::{Color, TextQuad},
    },
    renderer::{
        batcher::FrameBatches,
        compiled_draw_plan::SurfaceDrawCommand,
        path::PathDraw,
        pipelines::text_pipeline::TextPipeline,
        pixel_coverage::{PhysicalExtent, PhysicalTargetMetrics, physical_composition_coverage},
    },
};
use std::collections::HashMap;

/// Per-target frame constants supplied to pass executors.
#[derive(Debug, Clone, Copy)]
pub struct FrameConstants {
    /// Floating-point viewport width and height in physical pixels.
    pub viewport_size: [f32; 2],

    /// Target width in whole physical pixels.
    pub physical_width: u32,

    /// Target height in whole physical pixels.
    pub physical_height: u32,

    /// Supplied target width in logical units.
    pub logical_width: f32,

    /// Supplied target height in logical units.
    pub logical_height: f32,

    /// Target scale, expressed as physical pixels per logical unit.
    pub scale_factor: f32,

    /// Supplied RGBA color for render pass clears.
    pub clear_color: Color,
}

impl FrameConstants {
    /// Casts each stored RGBA channel to `f64` to form the wgpu clear color.
    pub fn clear_color_wgpu(&self) -> wgpu::Color {
        wgpu::Color {
            r: self.clear_color.r as f64,
            g: self.clear_color.g as f64,
            b: self.clear_color.b as f64,
            a: self.clear_color.a as f64,
        }
    }

    /// Projects a logical clip to `(x, y, width, height)` in physical pixels
    /// using the shared target coverage conversion (SPEC-HAL-266A).
    ///
    /// The logical target extent comes from dividing the physical width and
    /// height by `scale_factor`. A `None` clip uses that full derived extent.
    /// The shared conversion clips to the target, projects absolute edges
    /// using the pixel-center rule and clamps to the physical bounds.
    ///
    /// Empty coverage returns `(0, 0, 0, 0)`. Submit a wgpu scissor only for
    /// nonempty coverage.
    ///
    /// # Panics
    ///
    /// Panics if target validation or clip coverage conversion rejects the input.
    pub fn clip_rect_to_scissor(&self, clip: Option<&RectF>) -> (u32, u32, u32, u32) {
        let logical_extent = Size::new(self.physical_width as f32 / self.scale_factor, self.physical_height as f32 / self.scale_factor);
        let target = PhysicalTargetMetrics::new(logical_extent, PhysicalExtent::new(self.physical_width, self.physical_height), self.scale_factor)
            .unwrap_or_else(|error| panic!("SPEC-HAL-266A: invalid scissor target: {error}"));

        let logical_rect = clip.copied().unwrap_or(RectF::new(0.0, 0.0, logical_extent.width, logical_extent.height));
        physical_composition_coverage(logical_rect, target)
            .unwrap_or_else(|error| panic!("SPEC-HAL-266A: invalid scissor rect: {error}"))
            .map_or((0, 0, 0, 0), |rect| (rect.x, rect.y, rect.width, rect.height))
    }
}

/// Pass scope in the compiled draw schedule for one target (SPEC-HAL-359).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PassDrawScope {
    /// Initial unbanded commands below `LAYER_OVERLAY`.
    MainUnderlay = 2,

    /// The continuation after the main prefix. It includes base overlay
    /// content, local Main and Overlay content in modal and popover bands,
    /// and admitted window foreground content.
    Overlay = 3,
}

impl PassDrawScope {
    pub(crate) fn contains_command(self, command: &SurfaceDrawCommand) -> bool {
        match self {
            Self::MainUnderlay => command.in_main_underlay(),
            Self::Overlay => !command.in_main_underlay(),
        }
    }

    /// Tests a raw Z index against `LAYER_OVERLAY`. Main underlay matches
    /// values below the threshold and overlay matches values at or above it.
    /// Actual command classification also uses the effective paint-order band.
    pub const fn contains_z(self, z_index: u32) -> bool {
        match self {
            Self::MainUnderlay => z_index < crate::core::paint::LAYER_OVERLAY,
            Self::Overlay => z_index >= crate::core::paint::LAYER_OVERLAY,
        }
    }
}

/// Target key and dynamic binding offsets for encoding draws on one target.
#[derive(Debug, Clone, Copy)]
pub struct TargetDrawContext {
    /// Raw renderer-local scene key for this target.
    pub scene_key: u64,

    /// Dynamic byte offset for this target's globals.
    pub globals_offset: u32,

    /// Dynamic byte offset for this target's path clip data.
    pub path_clips_offset: u32,
}

impl TargetDrawContext {
    /// Stores the scene key and offsets as supplied. A debug assertion checks
    /// that the scene key is nonzero.
    pub fn new(scene_key: u64, globals_offset: u32, path_clips_offset: u32) -> Self {
        debug_assert!(scene_key != 0, "target scene_key must be non-zero");
        Self {
            scene_key,
            globals_offset,
            path_clips_offset,
        }
    }

    /// Returns whether the path draw's scene key equals the stored key.
    pub fn path_matches(self, path: &PathDraw) -> bool {
        path.scene_key.get() == self.scene_key
    }
}

/// Prepared draw inputs for one target. The frame data and recorded per-target
/// schedule are borrowed for encoding (SPEC-HAL-359).
#[derive(Clone, Copy)]
pub struct FrameDrawData<'a> {
    /// Scene key and binding offsets for the target being encoded.
    pub target: TargetDrawContext,

    /// Prepared frame batches referenced by this target's draw commands.
    pub frame_batches: &'a FrameBatches,

    /// Dynamic offsets in the rounded-clip buffer, keyed by clip-state hash.
    pub rounded_clip_offsets: &'a HashMap<u64, u32>,

    /// Dynamic offsets for shadow parameters, keyed by batch parameter hash.
    pub shadow_params_offsets: &'a HashMap<u64, u32>,

    /// Dynamic offsets for gradient parameters, keyed by batch parameter hash.
    pub gradient_params_offsets: &'a HashMap<u64, u32>,

    pub(crate) analytic_surface_params_offsets: &'a HashMap<u64, u32>,

    /// Dynamic offsets for color picker saturation/value parameters, keyed
    /// by the batch parameter hash.
    pub color_picker_sv_params_offsets: &'a HashMap<u64, u32>,

    /// Dynamic offsets for radial gauge parameters, keyed by batch parameter hash.
    pub radial_gauge_params_offsets: &'a HashMap<u64, u32>,

    /// Prepared text quads for this target.
    pub text_quads: &'a [TextQuad],

    /// This target's offset into the frame-wide text index buffer, in quads.
    pub text_quad_offset: u32,

    /// This target's starting index in the frame-wide path draw command list.
    pub path_draw_offset: usize,

    // Compiled per-target commands and their pass ranges (SPEC-HAL-359).
    pub(crate) draw_commands: &'a [SurfaceDrawCommand],
    pub(crate) draw_ranges:   &'a crate::renderer::compiled_draw_plan::SurfaceDrawRanges,
}

/// Prepared pipeline and binding borrows supplied by the renderer for pass
/// encoding (SPEC-HAL-084, INV-RG-015).
#[derive(Clone, Copy)]
pub struct RenderResources<'a> {
    /// Render pipeline for rectangle draws.
    pub rect_pipeline: &'a wgpu::RenderPipeline,

    /// Target globals bind group shared by rectangle and other non-path draws.
    pub rect_globals_bind_group: &'a wgpu::BindGroup,

    /// Bind group for prepared rounded-clip data.
    pub rounded_clip_bind_group: &'a wgpu::BindGroup,

    /// Render pipeline for shadow draws.
    pub shadow_pipeline: &'a wgpu::RenderPipeline,

    /// Bind group for prepared shadow parameters.
    pub shadow_params_bind_group: &'a wgpu::BindGroup,

    /// Render pipeline for gradient draws.
    pub gradient_pipeline: &'a wgpu::RenderPipeline,

    /// Bind group for prepared gradient parameters.
    pub gradient_params_bind_group: &'a wgpu::BindGroup,

    pub(crate) analytic_surface_pipeline:          Option<&'a wgpu::RenderPipeline>,
    pub(crate) analytic_surface_params_bind_group: Option<&'a wgpu::BindGroup>,

    /// Render pipeline for the color picker saturation/value surface.
    pub color_picker_sv_pipeline: &'a wgpu::RenderPipeline,

    /// Bind group for prepared saturation/value parameters.
    pub color_picker_sv_params_bind_group: &'a wgpu::BindGroup,

    /// Render pipeline for radial gauge draws.
    pub radial_gauge_pipeline: &'a wgpu::RenderPipeline,

    /// Bind group for prepared radial gauge parameters.
    pub radial_gauge_params_bind_group: &'a wgpu::BindGroup,

    /// Optional render pipeline for signed-distance-field rectangle draws.
    pub sdf_rect_pipeline: Option<&'a wgpu::RenderPipeline>,

    /// Optional render pipeline for analytic shape draws.
    pub shape_pipeline: Option<&'a wgpu::RenderPipeline>,

    /// Render pipeline for image draws.
    pub image_pipeline: &'a wgpu::RenderPipeline,

    pub(crate) presence_terminal_pipelines: &'a HashMap<u64, &'a wgpu::RenderPipeline>,

    /// Prepared image texture bind groups keyed by texture ID.
    pub image_bind_groups: &'a HashMap<u64, &'a wgpu::BindGroup>,

    /// Image index-buffer capacity used to check draw ranges during encoding.
    pub image_index_capacity: u32,

    /// Bind group for target globals in path encoding.
    pub path_globals_bind_group: &'a wgpu::BindGroup,

    /// Bind group for path clip data.
    pub path_clips_bind_group: &'a wgpu::BindGroup,

    /// Path renderer used to encode the prepared path draws.
    pub path_renderer: &'a crate::renderer::PathRenderer,

    /// Text draw pipeline and its text-resource layout.
    pub text_pipeline: &'a TextPipeline,

    /// Text resource bind group at slot 1 with the glyph atlas texture,
    /// filtering sampler and text-parameter uniform.
    pub text_bind_group: &'a wgpu::BindGroup,
}

/// Optional borrows of prepared vertex and index buffers for pass encoding.
/// A field set to `None` supplies no buffer for that role.
#[derive(Clone, Copy)]
pub struct PipelineBuffers<'a> {
    /// Vertex buffer for rectangle draws.
    pub rect_vertex_buffer: Option<&'a wgpu::Buffer>,

    /// Index buffer for rectangle draws.
    pub rect_index_buffer: Option<&'a wgpu::Buffer>,

    /// Vertex buffer for shadow draws.
    pub shadow_vertex_buffer: Option<&'a wgpu::Buffer>,

    /// Index buffer for shadow draws.
    pub shadow_index_buffer: Option<&'a wgpu::Buffer>,

    /// Vertex buffer for gradient draws.
    pub gradient_vertex_buffer: Option<&'a wgpu::Buffer>,

    /// Index buffer for gradient draws.
    pub gradient_index_buffer: Option<&'a wgpu::Buffer>,

    pub(crate) analytic_surface_vertex_buffer: Option<&'a wgpu::Buffer>,
    pub(crate) analytic_surface_index_buffer:  Option<&'a wgpu::Buffer>,

    /// Vertex buffer for color picker saturation/value draws.
    pub color_picker_sv_vertex_buffer: Option<&'a wgpu::Buffer>,

    /// Index buffer for color picker saturation/value draws.
    pub color_picker_sv_index_buffer: Option<&'a wgpu::Buffer>,

    /// Vertex buffer for radial gauge draws.
    pub radial_gauge_vertex_buffer: Option<&'a wgpu::Buffer>,

    /// Index buffer for radial gauge draws.
    pub radial_gauge_index_buffer: Option<&'a wgpu::Buffer>,

    /// Vertex buffer for signed-distance-field rectangle draws.
    pub sdf_rect_vertex_buffer: Option<&'a wgpu::Buffer>,

    /// Index buffer for signed-distance-field rectangle draws.
    pub sdf_rect_index_buffer: Option<&'a wgpu::Buffer>,

    /// Vertex buffer for analytic shape draws.
    pub shape_vertex_buffer: Option<&'a wgpu::Buffer>,

    /// Index buffer for analytic shape draws.
    pub shape_index_buffer: Option<&'a wgpu::Buffer>,

    /// Vertex buffer for image draws.
    pub image_vertex_buffer: Option<&'a wgpu::Buffer>,

    /// Index buffer for image draws.
    pub image_index_buffer: Option<&'a wgpu::Buffer>,

    /// Vertex buffer for text draws.
    pub text_vertex_buffer: Option<&'a wgpu::Buffer>,

    /// Index buffer for text draws.
    pub text_index_buffer: Option<&'a wgpu::Buffer>,
}

/// Prepared resource bindings for pass encoding, with attachment and buffer
/// maps keyed by graph-local handles.
pub struct BoundResources {
    pub(crate) frosted:     Option<crate::renderer::frosted_glass::backing::FrostedPassResources>,
    pub(crate) attachments: HashMap<AttachmentHandle, wgpu::TextureView>,
    pub(crate) buffers:     HashMap<BufferHandle, wgpu::Buffer>,
}

impl BoundResources {
    /// Creates empty attachment and buffer maps and leaves the frosted binding absent.
    pub fn new() -> Self {
        Self {
            frosted:     None,
            attachments: HashMap::new(),
            buffers:     HashMap::new(),
        }
    }

    /// Borrows the texture view for `handle` if it is present in the attachment map.
    pub fn get_attachment(&self, handle: AttachmentHandle) -> Option<&wgpu::TextureView> {
        self.attachments.get(&handle)
    }

    /// Borrows the buffer for `handle` if it is present in the buffer map.
    pub fn get_buffer(&self, handle: BufferHandle) -> Option<&wgpu::Buffer> {
        self.buffers.get(&handle)
    }
}

impl Default for BoundResources {
    /// Creates an empty binding bundle, equivalent to [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// Command-encoding inputs for one pass (SPEC-HAL-084, INV-RG-015).
///
/// The context brings together the caller's encoder and prepared draw and
/// resource views. Allocation, submission and presentation remain outside
/// the pass context.
pub struct PassContext<'a> {
    /// Static name of the pass being encoded.
    pub pass_name: &'static str,

    /// Mutable borrow of the caller's command encoder.
    pub encoder: &'a mut wgpu::CommandEncoder,

    /// Shared borrow of the graph's prepared resource bindings.
    pub resources: &'a BoundResources,

    /// Per-frame constants supplied by value to this pass.
    pub constants: FrameConstants,

    /// Prepared draw data for this pass's target.
    pub draw_data: FrameDrawData<'a>,

    /// Prepared pipeline and binding borrows supplied by the renderer.
    pub render_resources: RenderResources<'a>,

    /// Prepared vertex and index buffer borrows supplied by the renderer.
    pub buffers: PipelineBuffers<'a>,
}

/// Compile-phase bundle for pass encoding (SPEC-HAL-084).
///
/// It borrows the topology, owns the prepared binding container and stores the
/// per-frame constants. [`RenderGraph::compile`](super::graph::RenderGraph::compile)
/// takes the attachment views from its caller.
pub struct CompiledGraph<'a> {
    pub(crate) topology:        &'a RenderGraphTopology,
    pub(crate) bound_resources: BoundResources,
    pub(crate) constants:       FrameConstants,
}

impl CompiledGraph<'_> {
    /// Borrows the Build-phase topology held by this bundle.
    pub fn topology(&self) -> &RenderGraphTopology {
        self.topology
    }

    /// Borrows the prepared resource bindings.
    pub fn resources(&self) -> &BoundResources {
        &self.bound_resources
    }

    /// Returns a copy of the stored per-frame constants.
    pub fn constants(&self) -> FrameConstants {
        self.constants
    }
}
