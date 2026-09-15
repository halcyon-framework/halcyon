use crate::compositor::SurfaceId;
use crate::core::app::{RetainedSceneTestHarness, layout_tree, test_begin_frame_layout_tracking};
use crate::core::icon::IconRegistry;
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::Color;
use crate::core::rect_authority::LayoutAuthorityGuard;
use crate::core::theme::Theme;
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, WidgetTree};
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::plot::Plot;
use crate::plot::hit_proxy::HitProxy;
use crate::plot::series::Series;
use crate::plot::transform::Transform;
use crate::renderer::custom_render_pass::{CustomRenderAdmission, audit as gpu_audit};
use crate::renderer::custom_render_prepare::{
    CustomRenderActivity, CustomRenderParticipant, CustomRenderPreparationError,
    CustomRenderPreparationOutcome, CustomRenderPresentationBindings, CustomRenderTargetMetrics,
    CustomRenderTargetSnapshot, audit as preparation_audit,
};
use crate::renderer::pixel_coverage::{
    PhysicalExtent, PhysicalRect, PhysicalTargetMetrics, physical_composition_coverage,
};
use crate::renderer::render_graph::FrameConstants;
use crate::renderer::wgpu_renderer::WgpuRenderer;
use crate::utils::id::WidgetInternalId;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PhaseEvent {
    Layout,
    Prepare,
    Paint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ProbeResourceKey {
    scale_factor_bits: u32,
    target_physical_extent: PhysicalExtent,
    physical_render_extent: PhysicalExtent,
}

#[derive(Default)]
struct ProbeAudit {
    events: Vec<PhaseEvent>,
    metrics: Vec<CustomRenderTargetMetrics>,
    resources: HashMap<SurfaceId, ProbeResourceKey>,
    allocations: HashMap<SurfaceId, usize>,
    publish_next_front: bool,
}

struct ParticipantProbe {
    id: WidgetInternalId,
    audit: Arc<Mutex<ProbeAudit>>,
    admission: Option<CustomRenderAdmission>,
}

impl ParticipantProbe {
    fn new(audit: Arc<Mutex<ProbeAudit>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            audit,
            admission: Some(CustomRenderAdmission::for_test()),
        }
    }

    fn new_unadmitted(audit: Arc<Mutex<ProbeAudit>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            audit,
            admission: None,
        }
    }
}

impl CustomRenderParticipant for ParticipantProbe {
    fn prepare_custom_render(
        &mut self,
        metrics: &CustomRenderTargetMetrics,
    ) -> CustomRenderPreparationOutcome {
        let mut audit = self.audit.lock().unwrap();
        audit.events.push(PhaseEvent::Prepare);
        audit.metrics.push(*metrics);
        if let CustomRenderActivity::Active {
            physical_render_extent,
            ..
        } = metrics.activity
        {
            let key = ProbeResourceKey {
                scale_factor_bits: metrics.scale_factor.to_bits(),
                target_physical_extent: metrics.target_physical_extent,
                physical_render_extent,
            };
            if audit.resources.get(&metrics.surface_id) != Some(&key) {
                audit.resources.insert(metrics.surface_id, key);
                *audit.allocations.entry(metrics.surface_id).or_default() += 1;
            }
        }
        let front_publication_changed = std::mem::take(&mut audit.publish_next_front);
        CustomRenderPreparationOutcome::new(front_publication_changed)
    }
}

impl WidgetDowncast for ParticipantProbe {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ParticipantProbe {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        self.audit.lock().unwrap().events.push(PhaseEvent::Layout);
        LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        self.audit.lock().unwrap().events.push(PhaseEvent::Paint);
        cx.scene.push_rect(rect, Color::WHITE, 0, None);
    }

    fn custom_render_admission(&self) -> Option<&CustomRenderAdmission> {
        self.admission.as_ref()
    }

    fn custom_render_participant_mut(&mut self) -> Option<&mut dyn CustomRenderParticipant> {
        Some(self)
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}

struct HitMetadataSeries {
    hit_proxy_calls: Arc<AtomicUsize>,
    z_order: u32,
}

impl HitMetadataSeries {
    fn new(hit_proxy_calls: Arc<AtomicUsize>, z_order: u32) -> Self {
        Self {
            hit_proxy_calls,
            z_order,
        }
    }
}

impl Series for HitMetadataSeries {
    fn init(&mut self, _device: &wgpu::Device, _queue: &wgpu::Queue, _format: wgpu::TextureFormat) {
    }

    fn prepare(
        &mut self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _transform: &Transform,
        _viewport: crate::plot::series::PhysicalRect,
    ) {
    }

    fn render<'a>(
        &'a self,
        _render_pass: &mut wgpu::RenderPass<'a>,
        _viewport: crate::plot::series::PhysicalRect,
    ) {
    }

    fn z_order(&self) -> u32 {
        self.z_order
    }

    fn hit_test(&self, _x: f32, _y: f32, _transform: &Transform) -> Option<Box<dyn std::any::Any>> {
        None
    }

    fn hit_proxy(&self) -> HitProxy {
        self.hit_proxy_calls.fetch_add(1, Ordering::Relaxed);
        HitProxy::Candle {
            candles: Vec::new(),
        }
    }
}

struct PlainProbe {
    id: WidgetInternalId,
}

impl PlainProbe {
    fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
        }
    }
}

impl WidgetDowncast for PlainProbe {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for PlainProbe {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene.push_rect(rect, Color::BLACK, 0, None);
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}

struct OffsetContainer {
    id: WidgetInternalId,
    child_rect: RectF,
}

impl WidgetDowncast for OffsetContainer {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for OffsetContainer {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        for child in children {
            cx.layout_child(
                *child,
                Constraints::tight(Size::new(self.child_rect.width, self.child_rect.height)),
            );
            cx.set_child_rect(*child, self.child_rect);
        }
        LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene.push_rect(rect, Color::BLACK, 0, None);
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}

fn target(surface: u64, scale_factor: f32) -> CustomRenderTargetSnapshot {
    CustomRenderTargetSnapshot::new(
        SurfaceId::test_id(surface),
        PhysicalExtent::new((200.0 * scale_factor) as u32, (120.0 * scale_factor) as u32),
        scale_factor,
    )
    .unwrap()
}

fn frame(
    harness: &mut RetainedSceneTestHarness,
    tree: &mut WidgetTree,
    root: NodeId,
    constraints: Constraints,
    target: CustomRenderTargetSnapshot,
) -> crate::core::app::RetainedSceneTestFrame {
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);
    harness.frame_with_custom_render_target(
        tree,
        root,
        constraints,
        &theme,
        &mut text,
        &icons,
        target,
    )
}

#[test]
fn preparation_runs_after_final_layout_before_paint_and_on_clean_reuse() {
    let audit = Arc::new(Mutex::new(ProbeAudit::default()));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ParticipantProbe::new(audit.clone())), None, 0);
    let constraints = Constraints::tight(Size::new(100.25, 50.5));
    let target = target(1, 1.5);
    let mut harness = RetainedSceneTestHarness::new();

    let first = frame(&mut harness, &mut tree, root, constraints, target);
    assert!(first.scene_built);
    assert_eq!(
        audit.lock().unwrap().events,
        [PhaseEvent::Layout, PhaseEvent::Prepare, PhaseEvent::Paint]
    );

    audit.lock().unwrap().events.clear();
    let retained = frame(&mut harness, &mut tree, root, constraints, target);
    assert!(!retained.scene_built);
    assert!(!retained.visual_changed);
    assert_eq!(audit.lock().unwrap().events, [PhaseEvent::Prepare]);

    {
        let mut audit = audit.lock().unwrap();
        audit.events.clear();
        audit.publish_next_front = true;
    }
    let publication = frame(&mut harness, &mut tree, root, constraints, target);
    assert!(publication.scene_built);
    assert!(publication.visual_changed);
    assert_eq!(audit.lock().unwrap().events, [PhaseEvent::Prepare]);
}

#[test]
fn participant_index_tracks_insertion_and_removal() {
    let audit = Arc::new(Mutex::new(ProbeAudit::default()));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(PlainProbe::new()), None, 0);
    assert_eq!(tree.custom_render_participant_count_for_test(), 0);

    let participant = tree.add_child(root, Box::new(ParticipantProbe::new(audit)), None, 0);
    assert_eq!(tree.custom_render_participant_count_for_test(), 1);
    tree.remove_node(participant);
    assert_eq!(tree.custom_render_participant_count_for_test(), 0);
}

#[test]
fn frame_realization_attempt_reaches_preparation_without_invalidating_retained_content() {
    use crate::core::frame_realization::AppFrameAttempts;
    let audit = Arc::new(Mutex::new(ProbeAudit::default()));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ParticipantProbe::new(audit.clone())), None, 0);
    let constraints = Constraints::tight(Size::new(100.25, 50.5));
    let mut harness = RetainedSceneTestHarness::new();
    let mut attempts = AppFrameAttempts::new();
    let first = attempts.next();
    let second = attempts.next();
    frame(
        &mut harness,
        &mut tree,
        root,
        constraints,
        target(1, 1.5).with_app_frame_attempt(first),
    );
    audit.lock().unwrap().events.clear();
    let retained = frame(
        &mut harness,
        &mut tree,
        root,
        constraints,
        target(1, 1.5).with_app_frame_attempt(second),
    );
    assert!(!retained.scene_built);
    assert!(!retained.visual_changed);
    let audit = audit.lock().unwrap();
    assert_eq!(audit.metrics[0].app_frame_attempt, Some(first));
    assert_eq!(audit.metrics[1].app_frame_attempt, Some(second));
    assert_eq!(audit.metrics[0].surface_id, audit.metrics[1].surface_id);
    assert_eq!(audit.allocations[&SurfaceId::test_id(1)], 1);
    assert_eq!(audit.events, [PhaseEvent::Prepare]);
}

#[test]
fn target_resources_are_surface_isolated_idempotent_and_scale_sensitive() {
    let audit = Arc::new(Mutex::new(ProbeAudit::default()));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ParticipantProbe::new(audit.clone())), None, 0);
    let constraints = Constraints::tight(Size::new(100.25, 50.5));
    let mut harness = RetainedSceneTestHarness::new();
    let surface_one = SurfaceId::test_id(1);
    let surface_two = SurfaceId::test_id(2);

    frame(&mut harness, &mut tree, root, constraints, target(1, 1.0));
    frame(&mut harness, &mut tree, root, constraints, target(1, 1.0));
    {
        let audit = audit.lock().unwrap();
        assert_eq!(audit.allocations.get(&surface_one), Some(&1));
        assert_eq!(
            audit.resources[&surface_one].physical_render_extent,
            PhysicalExtent::new(100, 51)
        );
    }

    frame(&mut harness, &mut tree, root, constraints, target(2, 2.0));
    {
        let audit = audit.lock().unwrap();
        assert_eq!(audit.allocations.get(&surface_one), Some(&1));
        assert_eq!(audit.allocations.get(&surface_two), Some(&1));
        assert_eq!(
            audit.resources[&surface_two].physical_render_extent,
            PhysicalExtent::new(201, 101)
        );
    }

    frame(&mut harness, &mut tree, root, constraints, target(1, 1.5));
    let audit = audit.lock().unwrap();
    assert_eq!(audit.allocations.get(&surface_one), Some(&2));
    assert_eq!(audit.allocations.get(&surface_two), Some(&1));
    assert_eq!(
        audit.resources[&surface_one].physical_render_extent,
        PhysicalExtent::new(150, 76)
    );
}

#[test]
fn zero_and_fully_clipped_participants_are_inactive_without_allocation() {
    let zero_audit = Arc::new(Mutex::new(ProbeAudit::default()));
    let mut zero_tree = WidgetTree::new();
    let zero_root =
        zero_tree.create_root(Box::new(ParticipantProbe::new(zero_audit.clone())), None, 0);
    let mut zero_harness = RetainedSceneTestHarness::new();
    frame(
        &mut zero_harness,
        &mut zero_tree,
        zero_root,
        Constraints::tight(Size::new(0.0, 0.0)),
        target(1, 1.0),
    );
    let zero_audit = zero_audit.lock().unwrap();
    assert!(zero_audit.resources.is_empty());
    assert_eq!(
        zero_audit.metrics.last().unwrap().activity,
        CustomRenderActivity::Inactive
    );
    drop(zero_audit);

    let clipped_audit = Arc::new(Mutex::new(ProbeAudit::default()));
    let mut clipped_tree = WidgetTree::new();
    let clipped_root = clipped_tree.create_root(
        Box::new(OffsetContainer {
            id: WidgetInternalId::new(),
            child_rect: RectF::new(150.0, 150.0, 20.0, 20.0),
        }),
        None,
        0,
    );
    clipped_tree.add_child(
        clipped_root,
        Box::new(ParticipantProbe::new(clipped_audit.clone())),
        None,
        0,
    );
    let mut clipped_harness = RetainedSceneTestHarness::new();
    frame(
        &mut clipped_harness,
        &mut clipped_tree,
        clipped_root,
        Constraints::tight(Size::new(100.0, 100.0)),
        target(1, 1.0),
    );
    let clipped_audit = clipped_audit.lock().unwrap();
    assert!(clipped_audit.resources.is_empty());
    assert_eq!(
        clipped_audit.metrics.last().unwrap().activity,
        CustomRenderActivity::Inactive
    );
}

#[test]
fn no_participant_builds_no_custom_metrics_records() {
    preparation_audit::reset();
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(PlainProbe::new()), None, 0);
    assert!(!tree.has_custom_render_participants());
    let mut harness = RetainedSceneTestHarness::new();
    frame(
        &mut harness,
        &mut tree,
        root,
        Constraints::tight(Size::new(100.0, 100.0)),
        target(1, 1.0),
    );
    assert_eq!(preparation_audit::metrics_snapshots(), 0);
    assert_eq!(harness.custom_render_presentation_binding_stats(), (0, 0));
}

#[test]
fn presentation_bindings_validate_admission_uniqueness_and_frame_scope() {
    let expected = CustomRenderAdmission::for_test();
    let other = CustomRenderAdmission::for_test();
    let surface = SurfaceId::test_id(27);
    let mut bindings = CustomRenderPresentationBindings::default();

    let mismatch = bindings
        .publish_for_target(
            surface,
            expected.presentation_id(),
            other.presentation_binding(700),
        )
        .unwrap_err();
    assert!(matches!(
        mismatch,
        CustomRenderPreparationError::PresentationIdentityMismatch { .. }
    ));
    assert_eq!(bindings.len(), 0);

    bindings
        .publish_for_target(
            surface,
            expected.presentation_id(),
            expected.presentation_binding(701),
        )
        .unwrap();
    assert_eq!(
        bindings.resolve(expected.presentation_id(), surface),
        Some(701)
    );
    let duplicate = bindings
        .publish_for_target(
            surface,
            expected.presentation_id(),
            expected.presentation_binding(702),
        )
        .unwrap_err();
    assert!(matches!(
        duplicate,
        CustomRenderPreparationError::DuplicatePresentationBinding { .. }
    ));

    let allocated_capacity = bindings.capacity();
    bindings.begin_frame();
    assert_eq!(bindings.len(), 0);
    assert_eq!(bindings.capacity(), allocated_capacity);
    assert_eq!(bindings.resolve(expected.presentation_id(), surface), None);
}

#[test]
fn participant_trait_without_295a_admission_cannot_enter_registry() {
    preparation_audit::reset();
    let audit = Arc::new(Mutex::new(ProbeAudit::default()));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(
        Box::new(ParticipantProbe::new_unadmitted(audit.clone())),
        None,
        0,
    );
    assert!(!tree.has_custom_render_participants());
    assert_eq!(tree.custom_render_participant_count_for_test(), 0);

    let mut harness = RetainedSceneTestHarness::new();
    frame(
        &mut harness,
        &mut tree,
        root,
        Constraints::tight(Size::new(100.0, 100.0)),
        target(1, 1.0),
    );
    assert_eq!(preparation_audit::metrics_snapshots(), 0);
    assert!(!audit.lock().unwrap().events.contains(&PhaseEvent::Prepare));
}

#[test]
fn invalid_target_metrics_fail_before_a_snapshot_can_reach_a_participant() {
    let surface = SurfaceId::test_id(9);
    assert!(CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(100, 100), 0.0).is_err());
    assert!(
        CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(100, 100), f32::NAN).is_err()
    );
    assert!(CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(0, 100), 1.0).is_err());
}

#[test]
fn plot_layout_stays_logical_and_preparation_owns_first_gpu_allocation() {
    let Some(renderer) = pollster::block_on(WgpuRenderer::new_headless()) else {
        return;
    };
    let mut tree = WidgetTree::new();
    let root = tree.create_root(
        Box::new(Plot::new().with_gpu_resources(renderer.gpu_resources())),
        None,
        0,
    );
    let constraints = Constraints::tight(Size::new(100.25, 50.5));
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();
    let before_layout = gpu_audit::snapshot();

    test_begin_frame_layout_tracking();
    {
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(&mut tree, root, constraints, &theme, &mut text, None);
    }
    let after_layout = gpu_audit::snapshot();
    assert_eq!(
        after_layout.custom_render_passes,
        before_layout.custom_render_passes
    );
    assert_eq!(after_layout.custom_textures, before_layout.custom_textures);
    assert_eq!(after_layout.plot_renderers, before_layout.plot_renderers);
    assert_eq!(after_layout.worker_pools, before_layout.worker_pools);

    let mut harness = RetainedSceneTestHarness::new();
    let icons = IconRegistry::new(&[]);
    harness.frame_with_custom_render_target(
        &mut tree,
        root,
        constraints,
        &theme,
        &mut text,
        &icons,
        target(7, 1.5),
    );
    let after_preparation = gpu_audit::snapshot();
    assert_eq!(
        after_preparation.custom_render_passes,
        after_layout.custom_render_passes + 1
    );
    assert_eq!(
        after_preparation.custom_textures,
        after_layout.custom_textures + 2
    );
    assert_eq!(
        after_preparation.plot_renderers,
        after_layout.plot_renderers + 1
    );
    assert_eq!(
        after_preparation.worker_pools,
        after_layout.worker_pools + 1
    );
    assert_eq!(
        after_preparation.custom_registrations,
        after_layout.custom_registrations
    );

    let plot = tree
        .node(root)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<Plot>()
        .unwrap();
    assert_eq!(
        plot.target_resource_for_test(),
        Some((
            SurfaceId::test_id(7),
            PhysicalExtent::new(150, 76),
            1.5_f32.to_bits(),
            true,
        ))
    );
    assert_eq!(plot.presented_texture_id_for_test(), None);

    let before_stable = gpu_audit::snapshot();
    frame(&mut harness, &mut tree, root, constraints, target(7, 1.5));
    let after_stable = gpu_audit::snapshot();
    assert_eq!(after_stable.custom_textures, before_stable.custom_textures);
    assert_eq!(
        after_stable.custom_unregistrations,
        before_stable.custom_unregistrations
    );

    let before_scale_change = gpu_audit::snapshot();
    frame(&mut harness, &mut tree, root, constraints, target(7, 2.0));
    let after_scale_change = gpu_audit::snapshot();
    assert_eq!(
        after_scale_change.custom_textures,
        before_scale_change.custom_textures + 2
    );
    assert_eq!(
        after_scale_change.custom_unregistrations,
        before_scale_change.custom_unregistrations + 1
    );
    let plot = tree
        .node(root)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<Plot>()
        .unwrap();
    assert_eq!(
        plot.target_resource_for_test(),
        Some((
            SurfaceId::test_id(7),
            PhysicalExtent::new(201, 101),
            2.0_f32.to_bits(),
            true,
        ))
    );
}

#[test]
fn inactive_plot_preparation_allocates_no_gpu_resources() {
    let Some(renderer) = pollster::block_on(WgpuRenderer::new_headless()) else {
        return;
    };
    let mut tree = WidgetTree::new();
    let root = tree.create_root(
        Box::new(Plot::new().with_gpu_resources(renderer.gpu_resources())),
        None,
        0,
    );
    let before = gpu_audit::snapshot();
    let mut harness = RetainedSceneTestHarness::new();
    frame(
        &mut harness,
        &mut tree,
        root,
        Constraints::tight(Size::new(0.0, 0.0)),
        target(8, 2.0),
    );
    let after = gpu_audit::snapshot();
    assert_eq!(after.custom_render_passes, before.custom_render_passes);
    assert_eq!(after.custom_textures, before.custom_textures);
    assert_eq!(after.plot_renderers, before.plot_renderers);
    assert_eq!(after.worker_pools, before.worker_pools);

    let plot = tree
        .node(root)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<Plot>()
        .unwrap();
    assert_eq!(plot.target_resource_for_test(), None);
    assert_eq!(plot.presented_texture_id_for_test(), None);
}

#[test]
fn plot_hit_metadata_is_created_once_before_low_level_gpu_initialization() {
    let Some(renderer) = pollster::block_on(WgpuRenderer::new_headless()) else {
        return;
    };
    let hit_proxy_calls = Arc::new(AtomicUsize::new(0));
    let mut plot = Plot::new()
        .add_series(Box::new(HitMetadataSeries::new(
            hit_proxy_calls.clone(),
            10,
        )))
        .add_series(Box::new(HitMetadataSeries::new(
            hit_proxy_calls.clone(),
            20,
        )))
        .with_gpu_resources(renderer.gpu_resources());

    assert_eq!(plot.hit_entry_count_for_test(), 2);
    assert_eq!(hit_proxy_calls.load(Ordering::Relaxed), 2);

    plot.init_rendering(32, 24);
    assert_eq!(plot.hit_entry_count_for_test(), 2);
    assert_eq!(hit_proxy_calls.load(Ordering::Relaxed), 2);

    plot.init_rendering(48, 36);
    assert_eq!(plot.hit_entry_count_for_test(), 2);
    assert_eq!(hit_proxy_calls.load(Ordering::Relaxed), 2);
}

#[test]
fn low_level_plot_hidpi_scale_compatibility() {
    let Some(renderer) = pollster::block_on(WgpuRenderer::new_headless()) else {
        return;
    };
    let mut gpu = renderer.gpu_resources();
    gpu.scale_factor = 2.0;
    let mut plot = Plot::new().with_gpu_resources(gpu);

    plot.init_rendering(64, 48);
    assert_eq!(plot.render_submission_for_test(), Some((2.0, 1)));

    plot.set_crosshair(Some((8.0, 6.0)));
    plot.render();
    assert_eq!(plot.render_submission_for_test(), Some((2.0, 2)));
}

#[test]
fn fractional_pixel_coverage_matches_production_image_raster_and_scissor() {
    let Some(mut renderer) = pollster::block_on(WgpuRenderer::new_headless()) else {
        return;
    };
    const TEXTURE_ID: u64 = 266_001;
    renderer.register_image_rgba8_srgb(TEXTURE_ID, 1, 1, &[255, 255, 255, 255]);

    let rects = [
        RectF::new(0.25, 0.75, 3.5, 2.25),
        RectF::new(-0.4, -0.2, 2.3, 1.7),
        RectF::new(6.6, 4.3, 2.2, 2.0),
        RectF::new(0.5, 1.5, 4.0, 3.0),
    ];
    for scale_factor in [1.0, 1.5, 2.0] {
        let physical_extent =
            PhysicalExtent::new((8.0 * scale_factor) as u32, (6.0 * scale_factor) as u32);
        let target =
            PhysicalTargetMetrics::new(Size::new(8.0, 6.0), physical_extent, scale_factor).unwrap();
        let constants = FrameConstants {
            viewport_size: [physical_extent.width as f32, physical_extent.height as f32],
            physical_width: physical_extent.width,
            physical_height: physical_extent.height,
            logical_width: 8.0,
            logical_height: 6.0,
            scale_factor,
            clear_color: Color::TRANSPARENT.into(),
            background_width: physical_extent.width,
            background_height: physical_extent.height,
        };

        for logical_rect in rects {
            let expected = physical_composition_coverage(logical_rect, target).unwrap();
            let raster = renderer.render_registered_image_coverage_for_test(
                TEXTURE_ID,
                logical_rect,
                None,
                physical_extent,
                scale_factor,
            );
            assert_eq!(
                raster, expected,
                "production Image coverage diverged at DPR {scale_factor} for {logical_rect:?}"
            );
            let scissor = constants.clip_rect_to_scissor(Some(&logical_rect));
            assert_eq!(
                scissor,
                expected.map_or((0, 0, 0, 0), |rect| {
                    (rect.x, rect.y, rect.width, rect.height)
                })
            );
        }

        let image_rect = RectF::new(-0.25, 0.25, 8.5, 5.4);
        let clip_rect = RectF::new(1.1, 0.7, 4.25, 3.2);
        let visible_rect = image_rect.intersection(&clip_rect).unwrap();
        let expected = physical_composition_coverage(visible_rect, target).unwrap();
        let raster = renderer.render_registered_image_coverage_for_test(
            TEXTURE_ID,
            image_rect,
            Some(clip_rect),
            physical_extent,
            scale_factor,
        );
        assert_eq!(
            raster, expected,
            "production Image plus scissor coverage diverged at DPR {scale_factor}"
        );
    }
}

#[test]
fn render_extent_is_size_anchored_while_composition_tracks_fractional_raster_phase() {
    let Some(mut renderer) = pollster::block_on(WgpuRenderer::new_headless()) else {
        return;
    };
    const DENSITY_TEXTURE_ID: u64 = 266_002;
    const COVERAGE_TEXTURE_ID: u64 = 266_003;
    renderer.register_image_rgba8_srgb(DENSITY_TEXTURE_ID, 2, 3, &[255; 2 * 3 * 4]);
    renderer.register_image_rgba8_srgb(COVERAGE_TEXTURE_ID, 1, 3, &[255; 3 * 4]);

    let physical_target = PhysicalExtent::new(12, 9);
    let snapshot =
        CustomRenderTargetSnapshot::new(SurfaceId::test_id(10), physical_target, 1.5).unwrap();
    let viewport = RectF::new(0.0, 0.0, 8.0, 6.0);
    let rects = [
        RectF::new(0.0, 0.0, 1.0, 2.0),
        RectF::new(0.25, 0.0, 1.0, 2.0),
    ];
    let mut coverage_widths = Vec::new();

    for logical_rect in rects {
        let metrics = snapshot.metrics_for(logical_rect, viewport).unwrap();
        let CustomRenderActivity::Active {
            physical_render_extent,
            physical_composition_coverage,
        } = metrics.activity
        else {
            panic!("positive visible fractional rect must remain active");
        };
        assert_eq!(physical_render_extent, PhysicalExtent::new(2, 3));
        coverage_widths.push(physical_composition_coverage.width);

        let density_raster = renderer.render_registered_image_coverage_for_test(
            DENSITY_TEXTURE_ID,
            logical_rect,
            None,
            physical_target,
            1.5,
        );
        let coverage_sized_raster = renderer.render_registered_image_coverage_for_test(
            COVERAGE_TEXTURE_ID,
            logical_rect,
            None,
            physical_target,
            1.5,
        );
        assert_eq!(density_raster, Some(physical_composition_coverage));
        assert_eq!(coverage_sized_raster, density_raster);
    }

    assert_eq!(coverage_widths, vec![1, 2]);
}
