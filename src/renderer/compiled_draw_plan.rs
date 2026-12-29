//! Prepared draw plans and encoded target outputs.
//!
//! The Compile phase (SPEC-HAL-084) prepares draw data and bindings.
//! [`CompiledDrawPlan`] and [`MultiTargetDrawPlan`] carry compiled data for the
//! renderer's current frame and preparation. The multi-target plan carries the
//! compositor surface stack that determines surface draw order.
//!
//! `WgpuRenderer::render_multi` encodes commands into one
//! [`MultiTargetRenderOutput`] per rendered target. The ordinary submission and
//! presentation path consumes these outputs through `WgpuRenderer::submit_and_present`.

use crate::{
    compositor::{BaseContract, Contract, Contracted, MultiSurfaceContract, SurfaceId, SurfaceStackSnapshot},
    core::{paint::EffectivePaintOrder, scene::TextQuad},
    renderer::{
        batcher::FrameBatches,
        render_graph::{AttachmentHandle, RenderGraphTopology},
        render_target::TargetDescriptor,
    },
};
use std::collections::HashMap;

/// SPEC-HAL-359: One immutable per-surface execution command.
///
/// Commands retain the admitted cross-pipeline Z order after Compile has
/// lowered each primitive family into its pipeline-specific GPU buffers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SurfaceDrawCommand {
    FrostedGlass {
        order:   EffectivePaintOrder,
        z_index: u32,
        ordinal: u64,
    },
    Batch {
        order:       EffectivePaintOrder,
        z_index:     u32,
        batch_index: usize,
    },
    Path {
        order:      EffectivePaintOrder,
        z_index:    u32,
        path_index: usize,
    },
    Text {
        order:      EffectivePaintOrder,
        z_index:    u32,
        quad_start: u32,
        quad_count: u32,
    },
}

impl SurfaceDrawCommand {
    pub(crate) fn in_main_underlay(&self) -> bool {
        self.order().in_main_underlay()
    }
    pub(crate) const fn z_index(&self) -> u32 {
        match self {
            Self::Batch { z_index, .. } | Self::FrostedGlass { z_index, .. } | Self::Path { z_index, .. } | Self::Text { z_index, .. } => *z_index,
        }
    }

    pub(crate) const fn tie_rank(&self) -> u8 {
        match self {
            Self::Batch { .. } => 0,
            Self::FrostedGlass { .. } => 0,
            Self::Path { .. } => 1,
            Self::Text { .. } => 2,
        }
    }

    pub(crate) fn order(&self) -> &EffectivePaintOrder {
        match self {
            Self::Batch { order, .. } | Self::Path { order, .. } | Self::Text { order, .. } | Self::FrostedGlass { order, .. } => order,
        }
    }
}

/// Compile-owned closed ranges of the one per-surface command schedule.
#[derive(Debug, Clone, Default)]
pub(crate) struct SurfaceDrawRanges {
    pub main:         std::ops::Range<usize>,
    pub continuation: Vec<std::ops::Range<usize>>,
}

impl SurfaceDrawRanges {
    pub(crate) fn compile(commands: &[SurfaceDrawCommand]) -> Self {
        let main_end = commands.partition_point(SurfaceDrawCommand::in_main_underlay);
        assert!(commands[main_end..].iter().all(|c| !c.in_main_underlay()), "INV-359-MODAL-COMPILED-PREFIX");
        let mut continuation = Vec::new();
        let mut start = main_end;
        while start < commands.len() {
            let first = &commands[start];
            let class = (first.order().modal_band(), first.z_index() >= crate::core::paint::LAYER_OVERLAY);
            let mut end = start + 1;
            while end < commands.len() {
                let c = &commands[end];
                if (c.order().modal_band(), c.z_index() >= crate::core::paint::LAYER_OVERLAY) != class {
                    break;
                }
                end += 1;
            }
            continuation.push(start..end);
            start = end;
        }
        Self {
            main: 0..main_end,
            continuation,
        }
    }

    pub(crate) fn for_scope(&self, scope: crate::renderer::render_graph::executor::PassDrawScope) -> impl Iterator<Item = &std::ops::Range<usize>> {
        use crate::renderer::render_graph::executor::PassDrawScope;
        std::iter::once(&self.main)
            .filter(move |_| scope == PassDrawScope::MainUnderlay)
            .chain(self.continuation.iter().filter(move |_| scope == PassDrawScope::Overlay))
    }
}

/// A compiled payload for one renderer frame under compositor contract `P`.
///
/// It carries an acquired surface texture, prepared drawing data and a
/// `SurfaceStackSnapshot<P>` (SPEC-HAL-084 and SPEC-HAL-081A). Resource use
/// follows the renderer's frame and preparation lifetime.
///
/// Production multi-target rendering consumes [`MultiTargetDrawPlan`].
pub struct CompiledDrawPlan<P: Contract = BaseContract> {
    // ========================================================================
    // Surface State (from compile phase)
    // ========================================================================
    /// The surface texture output acquired during compile.
    /// Passed to execute phase for final presentation.
    #[allow(dead_code, reason = "Retained exact acquired surface texture custody")]
    pub(crate) surface_output: wgpu::SurfaceTexture,

    // ========================================================================
    // Batch Metadata (from DrawPlan, enriched during compile)
    // ========================================================================
    /// Frame batches with draw ranges and pipeline metadata.
    /// Includes rect batches, text batches, path draws.
    pub(crate) frame_batches: FrameBatches,

    // ========================================================================
    // Text Pipeline Data (built during compile)
    // ========================================================================
    /// Text quads built from primitives using glyph atlas.
    /// Each quad maps to 6 indices in the text index buffer.
    pub(crate) text_quads: Vec<TextQuad>,

    // ========================================================================
    // Clip State (computed during compile)
    // ========================================================================
    /// Map from clip_state.hash to dynamic uniform buffer offset.
    /// Used for per-batch rounded clip binding during execute.
    #[allow(dead_code, reason = "Retained compiled rounded-clip binding metadata")]
    pub(crate) rounded_clip_offsets: HashMap<u64, u32>,

    // ========================================================================
    // Frame Metadata
    // ========================================================================
    /// Clear color converted to wgpu format.
    #[allow(dead_code, reason = "Retained compiled clear-color metadata")]
    pub(crate) clear_color: wgpu::Color,

    // ========================================================================
    // SPEC-HAL-081A: Compositor Surface Stack (Ordering Authority)
    // ========================================================================
    /// Compositor surface stack for surface-ordered rendering.
    ///
    /// INV-COMP-P04: The surface stack is authoritative for draw order.
    /// All rendering MUST iterate surfaces in stack order.
    ///
    /// This is NOT optional - it's mandatory per SPEC-HAL-081A.
    /// The contract parameter `P` is propagated from the snapshot.
    #[allow(dead_code, reason = "Retained compositor ordering snapshot")]
    pub(crate) surface_stack: SurfaceStackSnapshot<P>,

    /// Phase marker for compile-time enforcement.
    /// Zero-cost abstraction - PhantomData adds no runtime overhead.
    pub(crate) _phase: Contracted<P>,
}

impl<P: Contract> CompiledDrawPlan<P> {
    /// Returns whether any stored frame batch uses `PipelineId::Rect`.
    pub fn has_rect_batches(&self) -> bool {
        use crate::renderer::batcher::PipelineId;
        self.frame_batches.batches.iter().any(|b| b.key.pipeline == PipelineId::Rect)
    }

    /// Returns whether the payload contains text quads.
    pub fn has_text(&self) -> bool {
        !self.text_quads.is_empty()
    }

    /// Returns whether the frame batches contain path draw records.
    pub fn has_paths(&self) -> bool {
        !self.frame_batches.paths.is_empty()
    }
}

// ============================================================================
// SPEC-HAL-081B: Multi-Target Compiled Draw Plan
// ============================================================================

// ============================================================================
// SPEC-HAL-163: Per-Surface Compiled Data
// ============================================================================

/// Drawing data prepared during Compile for one surface (SPEC-HAL-163).
///
/// Frame batches, text quads, draw commands and text evidence belong to
/// this surface. Cloning copies the stored data. The renderer manages
/// the buffers and atlas residency for its current preparation.
#[derive(Debug, Clone)]
pub struct SurfaceCompiledData {
    pub(crate) text_realization:                crate::renderer::text_realization::SurfaceTextRealization,
    /// Frame batches for this surface only.
    pub(crate) frame_batches:                   FrameBatches,
    /// Text quads for this surface only.
    pub(crate) text_quads:                      Vec<TextQuad>,
    /// Offset, in text quads, into the frame-global text GPU buffers.
    pub(crate) text_quad_offset:                u32,
    /// Offset, in path draws, into the frame-global path renderer batch.
    pub(crate) path_draw_offset:                usize,
    /// SPEC-HAL-359: Immutable cross-pipeline execution order for this surface.
    pub(crate) draw_commands:                   Vec<SurfaceDrawCommand>,
    pub(crate) draw_ranges:                     SurfaceDrawRanges,
    /// Clear color for this surface.
    pub(crate) clear_color:                     wgpu::Color,
    /// Rounded clip offsets for this surface.
    pub(crate) rounded_clip_offsets:            HashMap<u64, u32>,
    /// SPEC-R-013-v2: Shadow params dynamic uniform offsets, keyed by ShadowParamsData batch_hash
    pub(crate) shadow_params_offsets:           HashMap<u64, u32>,
    /// SPEC-R-012-v2: Gradient params dynamic uniform offsets
    pub(crate) gradient_params_offsets:         HashMap<u64, u32>,
    pub(crate) analytic_surface_params_offsets: HashMap<u64, u32>,
    /// SPEC-HAL-272: ColorPicker SV params dynamic uniform offsets
    pub(crate) color_picker_sv_params_offsets:  HashMap<u64, u32>,
    /// SPEC-HAL-278: RadialGauge params dynamic uniform offsets
    pub(crate) radial_gauge_params_offsets:     HashMap<u64, u32>,
}

impl SurfaceCompiledData {
    /// Borrows this surface's stored text preparation record. Its outcome
    /// and counts describe the result of Compile.
    pub fn text_realization(&self) -> &crate::renderer::text_realization::SurfaceTextRealization {
        &self.text_realization
    }
}

/// Production Compile result for multi-target rendering (SPEC-HAL-081B).
///
/// Stores the compositor snapshot, ordered target descriptors and compiled
/// data keyed by surface ID (SPEC-HAL-163). In Execute, the renderer checks
/// its current preparation and each surface's prepared text before acquiring
/// the corresponding target.
///
/// A later Compile or frame advance ends this plan's resource validity
/// (SPEC-HAL-360). Its queries describe the stored descriptors and prepared
/// payload. Acquisition and encoded output are determined in Execute.
///
/// # Usage
///
/// For an ordinary frame outside the App's loading presentation, supply an
/// existing renderer and an already built `DrawPlan` for its registered targets.
/// [`compile_multi`](crate::renderer::wgpu_renderer::WgpuRenderer::compile_multi)
/// prepares the plan. `?` propagates any `RendererCompileError` to the caller.
///
/// [`RendererCompileOutcome::map`](crate::renderer::RendererCompileOutcome::map)
/// transforms only `Ready`, passing `NoTargets` and any browser `Pending` identity
/// through intact. The same renderer's
/// [`render_multi`](crate::renderer::wgpu_renderer::WgpuRenderer::render_multi)
/// consumes the ready plan. The helper passes each original output once to
/// `submit_and_present` and advances the frame once after the loop.
///
/// For `Pending`, the caller retains the identity and the same renderer while
/// preparation completes. The browser App registers a completion wake and resumes
/// the same preparation. `Ready(())` reports plan processing only. Output
/// production, submission success and physical presentation are separate outcomes.
///
/// ```no_run
/// use halcyon::compositor::MultiSurfaceContract;
/// use halcyon::renderer::{
///     DrawPlan, MultiTargetDrawPlan, RendererCompileError, RendererCompileOutcome,
///     wgpu_renderer::WgpuRenderer,
/// };
///
/// fn draw_frame(
///     renderer: &mut WgpuRenderer,
///     plan: &DrawPlan<MultiSurfaceContract>,
/// ) -> Result<RendererCompileOutcome<()>, RendererCompileError> {
///     let preparation = renderer.compile_multi(plan)?;
///
///     Ok(preparation.map(|compiled: MultiTargetDrawPlan| {
///         for output in renderer.render_multi(compiled) {
///             renderer.submit_and_present(output);
///         }
///
///         renderer.advance_frame();
///     }))
/// }
/// ```
pub struct MultiTargetDrawPlan {
    pub(crate) frosted_surfaces:   HashMap<SurfaceId, crate::renderer::frosted_glass::FrostedSurfacePlan>,
    pub(crate) presence:           HashMap<SurfaceId, Vec<crate::renderer::wgpu_renderer::PresenceFrameUse>>,
    pub(crate) preparation:        std::sync::Arc<()>,
    pub(crate) preparation_epoch:  crate::renderer::FrameEpoch,
    // ========================================================================
    // Target Descriptors (one per base surface)
    // ========================================================================
    /// Target descriptors (metadata only), one per base surface in z-order.
    /// No acquired textures - acquisition happens in render_multi().
    pub(crate) target_descriptors: Vec<TargetDescriptor>,

    // ========================================================================
    // SPEC-HAL-163: Per-Surface Compiled Data
    // ========================================================================
    /// Per-surface compiled data (batches, text quads, clear color).
    /// INV-SCENE-001: Each surface has its own rendering data.
    pub(crate) surface_data: HashMap<SurfaceId, SurfaceCompiledData>,

    // ========================================================================
    // SPEC-HAL-081B: Surface Stack (Ordering Authority)
    // ========================================================================
    /// Compositor surface stack for surface-ordered rendering.
    /// MultiSurfaceContract permits multiple base surfaces.
    pub(crate) surface_stack: SurfaceStackSnapshot<MultiSurfaceContract>,

    /// RenderGraph topology built from the DrawPlan during compile.
    pub(crate) render_graph_topology: RenderGraphTopology,
    /// Output attachment handle used by the RenderGraph passes.
    pub(crate) render_graph_output:   AttachmentHandle,

    /// Phase marker.
    pub(crate) _phase: Contracted<MultiSurfaceContract>,
}

impl MultiTargetDrawPlan {
    /// Borrows the text preparation record for this exact surface ID, or
    /// returns `None` if the plan has no compiled entry for it.
    pub fn text_realization(&self, id: SurfaceId) -> Option<&crate::renderer::text_realization::SurfaceTextRealization> {
        self.surface_data.get(&id).map(SurfaceCompiledData::text_realization)
    }

    /// Counts the target descriptors stored for this preparation.
    pub fn target_count(&self) -> usize {
        self.target_descriptors.len()
    }

    /// Returns whether the stored target descriptor list is nonempty.
    pub fn has_targets(&self) -> bool {
        !self.target_descriptors.is_empty()
    }

    /// Yields borrowed target descriptors in their stored compositor z-order.
    pub fn targets(&self) -> impl Iterator<Item = &TargetDescriptor> {
        self.target_descriptors.iter()
    }

    /// Borrows the first stored descriptor with this surface ID, or returns
    /// `None` if there is no match.
    pub fn get_target(&self, id: SurfaceId) -> Option<&TargetDescriptor> {
        self.target_descriptors.iter().find(|t| t.surface_id == id)
    }

    /// Borrows the compiled data for this exact surface ID, or returns
    /// `None` if the plan has no such entry.
    pub fn surface_compiled_data(&self, id: SurfaceId) -> Option<&SurfaceCompiledData> {
        self.surface_data.get(&id)
    }

    /// Returns whether any stored surface has a `PipelineId::Rect` batch.
    pub fn has_rect_batches(&self) -> bool {
        use crate::renderer::batcher::PipelineId;
        self.surface_data
            .values()
            .any(|data| data.frame_batches.batches.iter().any(|b| b.key.pipeline == PipelineId::Rect))
    }

    /// Returns whether any stored surface contains text quads.
    pub fn has_text(&self) -> bool {
        self.surface_data.values().any(|data| !data.text_quads.is_empty())
    }

    /// Returns whether any stored surface's frame batches contain path draws.
    pub fn has_paths(&self) -> bool {
        self.surface_data.values().any(|data| !data.frame_batches.paths.is_empty())
    }
}

/// Encoded output for one target in the multi-surface renderer (SPEC-HAL-081B).
///
/// The original command stays in its private wrapper under SPEC-HAL-385.
/// Pass the output to `WgpuRenderer::submit_and_present`, discard it with
/// [`Self::cancel_unsubmitted`], or take ownership of the raw parts with
/// [`Self::into_raw_parts`].
///
/// ```compile_fail,E0609
/// use halcyon::renderer::MultiTargetRenderOutput;
/// fn frosted_glass_cannot_replace_managed_raw(output: &mut MultiTargetRenderOutput) {
///     let _borrow = &mut output.command_buffer;
/// }
/// ```
///
/// ```compile_fail,E0616
/// use halcyon::renderer::MultiTargetRenderOutput;
/// fn frosted_glass_command_owner_is_private(output: &mut MultiTargetRenderOutput) {
///     let _borrow = &mut output.commands;
/// }
/// ```
///
/// ```
/// use halcyon::{compositor::SurfaceId, renderer::MultiTargetRenderOutput};
/// let _: fn(SurfaceId,wgpu::CommandBuffer,wgpu::SurfaceTexture)->MultiTargetRenderOutput = MultiTargetRenderOutput::new;
/// let _: fn(MultiTargetRenderOutput)->(SurfaceId,wgpu::CommandBuffer,wgpu::SurfaceTexture) = MultiTargetRenderOutput::into_raw_parts;
/// let _: fn(MultiTargetRenderOutput) = MultiTargetRenderOutput::cancel_unsubmitted;
/// ```
pub struct MultiTargetRenderOutput {
    commands: crate::renderer::frosted_glass::EncodedTargetCommands,

    /// Surface identifier recorded for this output.
    pub surface_id: SurfaceId,

    /// Acquired surface texture retained for presentation.
    pub surface_output: wgpu::SurfaceTexture,
}

impl MultiTargetRenderOutput {
    /// Wraps a caller-supplied command buffer as unmanaged alongside its surface texture.
    ///
    /// The caller is responsible for matching the surface ID, texture and
    /// commands to the intended submission.
    pub fn new(surface_id: SurfaceId, command_buffer: wgpu::CommandBuffer, surface_output: wgpu::SurfaceTexture) -> Self {
        Self {
            surface_id,
            commands: crate::renderer::frosted_glass::EncodedTargetCommands::unmanaged(command_buffer),
            surface_output,
        }
    }

    pub(crate) fn from_encoded(
        surface_id: SurfaceId,
        commands: crate::renderer::frosted_glass::EncodedTargetCommands,
        surface_output: wgpu::SurfaceTexture,
    ) -> Self {
        Self {
            surface_id,
            commands,
            surface_output,
        }
    }
    pub(crate) fn into_submission_parts(self) -> (crate::renderer::frosted_glass::EncodedTargetCommands, wgpu::SurfaceTexture) {
        (self.commands, self.surface_output)
    }

    /// Discards an unsubmitted output.
    ///
    /// Drops the command buffer and cancels any attached managed use before
    /// dropping the surface texture.
    pub fn cancel_unsubmitted(self) {
        drop(self.commands);
        drop(self.surface_output);
    }

    /// Returns the surface ID, original command buffer and surface texture for
    /// caller-managed submission and presentation.
    ///
    /// Export quarantines any attached managed optical use under SPEC-HAL-385.
    /// Its budget charge remains with the renderer if the caller drops or
    /// submits the raw command buffer or rewraps it with [`Self::new`].
    pub fn into_raw_parts(self) -> (SurfaceId, wgpu::CommandBuffer, wgpu::SurfaceTexture) {
        (self.surface_id, self.commands.into_raw(), self.surface_output)
    }
}
