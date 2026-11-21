use crate::compositor::{Compositor, SceneKey, SurfaceId};
use crate::core::appearance::FrameworkAppearanceSnapshot;
use crate::core::event::{
    FusedInputEvent, InteractionDomains, KeyboardAuthorityMode, RawInputEvent,
    SessionQualifiedInput, WindowId,
};
#[cfg(any(target_arch = "wasm32", test))]
use crate::core::event_router::browser_text::{
    BrowserTextAction, BrowserTextReport, BrowserTextSession, BrowserTextSource,
};
use crate::core::event_router::{EventRouter, RelativePointerWindowFacts};
use crate::core::focus_authority::FocusResolver;
use crate::core::frame_projection_binding_registry::{
    FrameProjectionAuthorityAccess, FrameProjectionBinding, FrameProjectionBindingRegistry,
    FrameProjectionRuntimeAccess, FrameProjectionWindowAccess, NavigationProjectionSource,
    ScreenHostProjectionKey, pull_navigation_frame_projection,
};
use crate::core::frame_realization::{
    AppFrameAttempts, AppFrameCompileOutcome, AppFrameObserver, AppFrameRecorder,
    RequiredTextFaultGuard,
};
use crate::core::input_fusion::InputFusion;
use crate::core::layout::Constraints;
use crate::core::layout_transition::{
    ActiveLayoutTransitions, AuthorizationContext, InterpolatedVisualRects,
    compute_current_layout_interpolated_visual_rects, resolve_layout_transition_candidates,
};
#[cfg(test)]
use crate::core::layout_transition::compute_interpolated_visual_rects;
use crate::core::math::{Point, RectF, Size};
use crate::core::navigation_orchestrator::{
    IncrementalSceneKeyAllocator, NavigationSurfaceOrchestrator, SceneKeyAllocator,
};
use crate::core::overlay_domain_coordinator::OverlayDomainCoordinator;
use crate::core::overlay_root::{DismissPolicy, OverlayRoot};
use crate::core::rect_authority::{
    LayoutAuthorityGuard, PaintAuthorityGuard, TransitionAuthorityGuard, UpdateAuthorityGuard,
};
use crate::core::relative_pointer::RelativePointerCancellationReason;
use crate::core::scene::{
    RecycledSceneStorage, SceneBuilder, SceneFrame, SceneGraph, SceneNode, SceneSwapchain,
};
use crate::core::scene_diff::{
    BasicCacheConsumer, CacheConsumers, SceneCache, SceneCacheExecutionMode,
    compute_scene_diff_for_cache, dispatch_cache_operations,
};
#[cfg(debug_assertions)]
use crate::core::scene_diff::{assert_identity_stability, trace_identity_changes};
use crate::core::scene_identity::SceneNodeKey;
use crate::core::scheduler::HighFreqScheduler;
use crate::core::scroll_link::ScrollLinkCoordinator;
use crate::core::text_engine::TextEngine;
use crate::core::theme::Theme;
use crate::core::transition::TransitionLayer;
use crate::core::widget::{
    LayoutContext, OverlayHitOutput, PaintContext, ScrollSyncInvalidation, UpdateContext,
};
use crate::core::widget_tree::{NodeId, OverflowMode, OverlayHitEntry, WidgetDirty, WidgetTree};
use crate::model::navigation_host::{NavigationHost, NavigationNodeId};
use crate::model::notification::{
    NotificationAction, NotificationHandle, NotificationLevel, NotificationManager,
};
use crate::model::signal_store::SignalStore;
use crate::model::toast::{ToastAction, ToastHandle, ToastManager};
use crate::prelude::ScrollArea;
use crate::renderer::custom_render_prepare::{
    CustomRenderPresentationBindings, CustomRenderTargetSnapshot,
};
use crate::renderer::image_binding::{
    ImageBinding, ImageBindingIdentity, ImageBindingInvalidations,
};
use crate::renderer::sdf_frame_custody::{SdfFramePlan, SdfSceneCustody};
use crate::renderer::sdf_material_status::SdfMaterialPublication;
use crate::renderer::wgpu_renderer::WgpuRenderer;
use crate::runtime::ActionRegistry;
use crate::utils::id::TreeWidgetId;
use crate::widgets::screen_host::ScreenHost;
use crate::widgets::toast::ToastWidget;
use crate::platform::window::AppLoopEvent;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use web_time::{Duration, Instant};

mod cursor_output;
mod ui_scale;
pub use cursor_output::UiThreadCursorOutput;
use ui_scale::UiScaleState;
pub use ui_scale::{
    UiScale, UiScaleEffectiveSnapshot, UiScaleReceipt, UiScaleRejection, UiScaleRequestOutcome,
    UiScaleRequestStatus, UiScaleStatus, UiScaleTargetFailure, UiScaleTargetOutput,
    UiScaleTargetStatus, UiScaleValueError,
};

// ============================================================================
// SPEC-HAL-131A Stage 16: Anchor Resolution Phase Tracking
// ============================================================================
//
// Thread-local flag to detect if realization is attempted during anchor resolution.
// INV-SCROLL-DIRTY-3: Anchor resolution MUST NOT trigger realization.
//
// Set to true during post_layout_resolve_scroll_anchors(), false otherwise.
// List::layout() checks this flag and panics if true (debug builds only).

thread_local! {
    static ANCHOR_RESOLUTION_ACTIVE: Cell<bool> = const { Cell::new(false) };
}

#[derive(Clone)]
struct SharedSceneKeyAllocator {
    next: Rc<Cell<u64>>,
}

impl SharedSceneKeyAllocator {
    fn new(start: u64) -> Self {
        Self {
            next: Rc::new(Cell::new(start)),
        }
    }

    fn allocate_key(&self) -> SceneKey {
        let key = SceneKey::new(self.next.get());
        self.next.set(key.get() + 1);
        key
    }
}

impl SceneKeyAllocator for SharedSceneKeyAllocator {
    fn allocate(&mut self) -> SceneKey {
        self.allocate_key()
    }
}

#[cfg(test)]
mod shared_scene_key_allocator_tests {
    use super::SharedSceneKeyAllocator;
    use crate::compositor::SceneKey;

    #[test]
    fn clones_share_one_monotonic_sequence() {
        let allocator = SharedSceneKeyAllocator::new(SceneKey::BASE.get() + 1);
        let clone = allocator.clone();

        let first = allocator.allocate_key();
        let second = clone.allocate_key();
        let third = allocator.allocate_key();

        assert_eq!(first, SceneKey::new(SceneKey::BASE.get() + 1));
        assert_eq!(second, SceneKey::new(SceneKey::BASE.get() + 2));
        assert_eq!(third, SceneKey::new(SceneKey::BASE.get() + 3));
    }
}

// ============================================================================
// DEBUG: Layout Epoch Tracking for Paint-Without-Layout Detection
// ============================================================================
//
// INV-PAINT-REQUIRES-LAYOUT-EPOCH: A node may not be painted unless laid out
// in the current layout epoch.
//
// Incremented at start of layout_tree(). Stamped on nodes in layout_node().
// Asserted in paint_node() to catch paint-without-layout violations.

#[cfg(debug_assertions)]
thread_local! {
    static LAYOUT_EPOCH: Cell<u64> = const { Cell::new(0) };
}

// ============================================================================
// SINGLE-LAYOUT-PER-FRAME INVARIANT ENFORCEMENT
// ============================================================================
thread_local! {
    /// Count of layout_tree calls in current frame
    static LAYOUT_TREE_CALLS_THIS_FRAME: Cell<u32> = const { Cell::new(0) };
}

// ============================================================================
// SPEC-HAL-161: SIGNAL DELIVERY PHASE GUARD
// ============================================================================
//
// INV-XWIN-003: Signal delivery must not occur during layout/scene/paint.
// This thread-local tracks whether we're in a "frame critical section" where
// signal delivery is forbidden.
//
// Set while layout/scene/paint is active. deliver_signals() asserts this is
// false in debug builds.

thread_local! {
    /// True when inside layout/scene/paint (signal delivery forbidden)
    static IN_FRAME_CRITICAL_SECTION: Cell<bool> = const { Cell::new(false) };
}

/// Enter the frame critical section (layout/scene/paint).
/// Signal delivery is forbidden while this is active.
#[inline]
fn frame_critical_section_enter() {
    IN_FRAME_CRITICAL_SECTION.with(|c| c.set(true));
}

/// Exit the frame critical section.
#[inline]
fn frame_critical_section_exit() {
    IN_FRAME_CRITICAL_SECTION.with(|c| c.set(false));
}

fn apply_window_cursor(
    window: &winit::window::Window,
    event_router: &mut EventRouter,
    apply_default: bool,
    relative_locked: bool,
) {
    apply_event_router_cursor(
        event_router,
        apply_default,
        relative_locked,
        |visible, icon| {
            if let Some(visible) = visible {
                window.set_cursor_visible(visible);
            }
            if let Some(icon) = icon {
                window.set_cursor(crate::core::event::cursor_to_winit(icon));
            }
        },
    );
}

fn apply_event_router_cursor(
    event_router: &mut EventRouter,
    apply_default: bool,
    relative_locked: bool,
    mut apply: impl FnMut(Option<bool>, Option<crate::core::event::CursorIcon>),
) {
    use crate::core::event::CursorIcon;
    let explicit_request = event_router.take_requested_cursor();

    if relative_locked {
        // The relative lease owns visibility until its platform terminator runs.
        event_router.cursor_hidden_sticky = false;
        return;
    }

    if let Some(CursorIcon::Hidden) = explicit_request {
        if !event_router.cursor_hidden_sticky {
            apply(Some(false), None);
            event_router.cursor_hidden_sticky = true;
        }
    } else if let Some(cursor) = explicit_request {
        let visible = event_router.cursor_hidden_sticky.then_some(true);
        event_router.cursor_hidden_sticky = false;
        apply(visible, Some(cursor));
    } else if apply_default && !event_router.cursor_hidden_sticky {
        apply(None, Some(CursorIcon::Default));
    }
}

fn cursor_default_event(event: &FusedInputEvent, pointer_captured: bool) -> bool {
    // Scroll routes to its scroll owner; derivative drags route to Capture.
    // Neither establishes a new unclaimed hover position.
    event.window_id() == WindowId::PRIMARY
        && match event {
            FusedInputEvent::PointerMove { .. } | FusedInputEvent::PointerUp { .. } => true,
            // A further button press stays with Capture and does not replace its cursor.
            FusedInputEvent::PointerDown { .. } => !pointer_captured,
            _ => false,
        }
}

fn publish_ui_cursor(
    output: Option<&cursor_output::CursorOutputSender>,
    event_router: &mut EventRouter,
    apply_default: bool,
    relative_locked: bool,
) {
    if let Some(output) = output {
        apply_event_router_cursor(
            event_router,
            apply_default,
            relative_locked,
            |visible, icon| {
                output.publish(visible, icon);
            },
        );
    }
}

struct FrameCriticalSectionGuard;

impl FrameCriticalSectionGuard {
    #[inline]
    fn enter() -> Self {
        frame_critical_section_enter();
        Self
    }
}

impl Drop for FrameCriticalSectionGuard {
    fn drop(&mut self) {
        frame_critical_section_exit();
    }
}

/// Check if we're currently in a frame critical section.
/// Used by deliver_signals() to enforce INV-XWIN-003.
#[inline]
pub fn in_frame_critical_section() -> bool {
    IN_FRAME_CRITICAL_SECTION.with(|c| c.get())
}

/// Called at start of each frame to reset layout_tree call counter
fn frame_begin_layout_tracking() {
    LAYOUT_TREE_CALLS_THIS_FRAME.with(|c| c.set(0));
}

#[cfg(test)]
pub(crate) fn test_begin_frame_layout_tracking() {
    frame_begin_layout_tracking();
}

/// Called at start of layout_tree to count and assert single-call invariant
fn layout_tree_call_enter() -> u32 {
    LAYOUT_TREE_CALLS_THIS_FRAME.with(|c| {
        let count = c.get() + 1;
        c.set(count);
        count
    })
}

/// DEBUG: Get current layout epoch for stamping/checking.
#[cfg(debug_assertions)]
#[inline]
pub fn current_layout_epoch() -> u64 {
    LAYOUT_EPOCH.with(|e| e.get())
}

/// DEBUG: Increment layout epoch at start of layout pass.
#[cfg(debug_assertions)]
#[inline]
fn increment_layout_epoch() {
    LAYOUT_EPOCH.with(|e| e.set(e.get().wrapping_add(1)));
}

/// SPEC-HAL-131A Stage 16: Check if anchor resolution is currently active.
///
/// Used by realization code (e.g., List::layout()) to assert that realization
/// is not being triggered during anchor resolution phase.
///
/// INV-SCROLL-DIRTY-3: Anchor resolution MUST NOT trigger realization.
#[inline]
pub fn is_anchor_resolution_active() -> bool {
    ANCHOR_RESOLUTION_ACTIVE.with(|f| f.get())
}

// ============================================================================
// HAL_PROFILE_RESIZE: Performance counters for resize analysis
// ============================================================================
mod resize_profiler {
    use std::cell::RefCell;
    use web_time::Instant;

    #[derive(Default)]
    pub struct ResizeCounters {
        pub resize_events: u32,
        pub mouse_move_events: u32,
        pub layout_passes: u32,
        pub layout_wrap_calls: u32,
        pub layout_child_calls: u32,
        pub relayout_child_calls: u32,
        pub text_measure_calls: u32,
        pub layout_time_us: u64,
        pub text_time_us: u64,
        pub frames: u32,
        pub local_paints: u32,
        /// HAL_AUDIT_INVALIDATION: count of mark_layout_dirty calls
        pub invalidation_count: u32,
        /// HAL_AUDIT_INVALIDATION: count of invalidations while LayoutAuthorityGuard held
        pub invalidation_during_layout: u32,
        /// Pipeline stage: build_scene (layout + paint)
        pub build_scene_time_us: u64,
        /// Pipeline stage: draw_plan_builder.build_multi
        pub draw_plan_time_us: u64,
        /// Pipeline stage: renderer.compile_multi (GPU buffer build)
        pub compile_time_us: u64,
        /// Pipeline stage: renderer.render_multi (command encoding)
        pub render_time_us: u64,
        /// Pipeline stage: queue.submit + present
        pub submit_time_us: u64,
        last_report: Option<Instant>,
    }

    impl ResizeCounters {
        pub fn new() -> Self {
            Self {
                last_report: Some(Instant::now()),
                ..Default::default()
            }
        }

        pub fn maybe_report(&mut self) -> bool {
            let now = Instant::now();
            if let Some(last) = self.last_report {
                if now.duration_since(last).as_secs_f32() >= 1.0 {
                    let fps = self.frames as f32;
                    // Pipeline timing breakdown (per-second totals in ms)
                    eprintln!(
                        "[HAL_PROFILE_RESIZE] fps={:.0} | build_scene={:.1}ms draw_plan={:.1}ms compile={:.1}ms render={:.1}ms submit={:.1}ms | \
                         layout={:.1}ms text={:.1}ms | resize_ev={} layout_pass={} local_paints={}",
                        fps,
                        self.build_scene_time_us as f32 / 1000.0,
                        self.draw_plan_time_us as f32 / 1000.0,
                        self.compile_time_us as f32 / 1000.0,
                        self.render_time_us as f32 / 1000.0,
                        self.submit_time_us as f32 / 1000.0,
                        self.layout_time_us as f32 / 1000.0,
                        self.text_time_us as f32 / 1000.0,
                        self.resize_events,
                        self.layout_passes,
                        self.local_paints,
                    );
                    // Reset counters
                    self.resize_events = 0;
                    self.mouse_move_events = 0;
                    self.layout_passes = 0;
                    self.layout_wrap_calls = 0;
                    self.layout_child_calls = 0;
                    self.relayout_child_calls = 0;
                    self.text_measure_calls = 0;
                    self.layout_time_us = 0;
                    self.text_time_us = 0;
                    self.frames = 0;
                    self.local_paints = 0;
                    self.invalidation_count = 0;
                    self.invalidation_during_layout = 0;
                    self.build_scene_time_us = 0;
                    self.draw_plan_time_us = 0;
                    self.compile_time_us = 0;
                    self.render_time_us = 0;
                    self.submit_time_us = 0;
                    self.last_report = Some(now);
                    return true;
                }
            }
            false
        }
    }

    thread_local! {
        pub static COUNTERS: RefCell<ResizeCounters> = RefCell::new(ResizeCounters::new());
    }

    pub fn is_enabled() -> bool {
        static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ENABLED.get_or_init(|| std::env::var_os("HAL_PROFILE_RESIZE").is_some())
    }

    pub fn inc_resize_event() {
        if is_enabled() {
            COUNTERS.with(|c| c.borrow_mut().resize_events += 1);
        }
    }

    pub fn inc_mouse_move_event() {
        if is_enabled() {
            COUNTERS.with(|c| c.borrow_mut().mouse_move_events += 1);
        }
    }

    pub fn inc_layout_pass() {
        if is_enabled() {
            COUNTERS.with(|c| {
                let mut c = c.borrow_mut();
                c.layout_passes += 1;
            });
        }
    }

    pub fn inc_local_paint() {
        if is_enabled() {
            COUNTERS.with(|c| c.borrow_mut().local_paints += 1);
        }
    }

    pub fn inc_layout_wrap_call() {
        if is_enabled() {
            COUNTERS.with(|c| c.borrow_mut().layout_wrap_calls += 1);
        }
    }

    pub fn inc_layout_child_call() {
        if is_enabled() {
            COUNTERS.with(|c| {
                let mut c = c.borrow_mut();
                c.layout_child_calls += 1;
            });
        }
    }

    pub fn inc_relayout_child_call() {
        if is_enabled() {
            COUNTERS.with(|c| {
                let mut c = c.borrow_mut();
                c.relayout_child_calls += 1;
            });
        }
    }

    pub fn inc_text_measure_call() {
        if is_enabled() {
            COUNTERS.with(|c| c.borrow_mut().text_measure_calls += 1);
        }
    }

    pub fn add_layout_time_us(us: u64) {
        if is_enabled() {
            COUNTERS.with(|c| {
                let mut c = c.borrow_mut();
                c.layout_time_us += us;
            });
        }
    }

    pub fn add_text_time_us(us: u64) {
        if is_enabled() {
            COUNTERS.with(|c| c.borrow_mut().text_time_us += us);
        }
    }

    pub fn add_build_scene_time_us(us: u64) {
        if is_enabled() {
            COUNTERS.with(|c| {
                let mut c = c.borrow_mut();
                c.build_scene_time_us += us;
            });
        }
    }

    pub fn add_draw_plan_time_us(us: u64) {
        if is_enabled() {
            COUNTERS.with(|c| {
                let mut c = c.borrow_mut();
                c.draw_plan_time_us += us;
            });
        }
    }

    pub fn add_compile_time_us(us: u64) {
        if is_enabled() {
            COUNTERS.with(|c| {
                let mut c = c.borrow_mut();
                c.compile_time_us += us;
            });
        }
    }

    pub fn add_render_time_us(us: u64) {
        if is_enabled() {
            COUNTERS.with(|c| {
                let mut c = c.borrow_mut();
                c.render_time_us += us;
            });
        }
    }

    pub fn add_submit_time_us(us: u64) {
        if is_enabled() {
            COUNTERS.with(|c| {
                let mut c = c.borrow_mut();
                c.submit_time_us += us;
            });
        }
    }

    pub fn inc_frame() {
        if is_enabled() {
            COUNTERS.with(|c| {
                let mut counters = c.borrow_mut();
                counters.frames += 1;
                counters.maybe_report();
            });
        }
    }

    /// HAL_AUDIT_INVALIDATION: Track layout invalidation calls
    pub fn inc_invalidation(during_layout: bool) {
        if is_enabled() {
            COUNTERS.with(|c| {
                let mut counters = c.borrow_mut();
                counters.invalidation_count += 1;
                if during_layout {
                    counters.invalidation_during_layout += 1;
                }
            });
        }
    }
}

pub use resize_profiler::{
    add_build_scene_time_us as profiler_add_build_scene_time_us,
    add_compile_time_us as profiler_add_compile_time_us,
    add_draw_plan_time_us as profiler_add_draw_plan_time_us,
    add_layout_time_us as profiler_add_layout_time_us,
    add_render_time_us as profiler_add_render_time_us,
    add_submit_time_us as profiler_add_submit_time_us,
    add_text_time_us as profiler_add_text_time_us, inc_invalidation as profiler_inc_invalidation,
    inc_layout_child_call as profiler_inc_layout_child_call,
    inc_layout_pass as profiler_inc_layout_pass,
    inc_layout_wrap_call as profiler_inc_layout_wrap_call,
    inc_mouse_move_event as profiler_inc_mouse_move_event,
    inc_relayout_child_call as profiler_inc_relayout_child_call,
    inc_resize_event as profiler_inc_resize_event,
    inc_text_measure_call as profiler_inc_text_measure_call,
};

// ============================================================================
// HAL_DUMP_LAYOUT / HAL_ASSERT_CONTAINMENT: Layout analysis tools
// ============================================================================

fn is_dump_layout_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("HAL_DUMP_LAYOUT").is_some())
}

fn is_assert_containment_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("HAL_ASSERT_CONTAINMENT").is_some())
}

/// Dump layout snapshot for tracked nodes (throttled to once per second)
pub fn dump_layout_snapshot(tree: &WidgetTree, root: NodeId) {
    if !is_dump_layout_enabled() {
        return;
    }

    static LAST_DUMP: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    let now = Instant::now();
    {
        let mut last = LAST_DUMP.lock().unwrap();
        if let Some(t) = *last {
            if now.duration_since(t).as_secs_f32() < 1.0 {
                return;
            }
        }
        *last = Some(now);
    }

    eprintln!("\n[HAL_DUMP_LAYOUT] === Layout Snapshot ===");
    dump_node_recursive(tree, root, 0);
    eprintln!("[HAL_DUMP_LAYOUT] === End Snapshot ===\n");
}

fn dump_node_recursive(tree: &WidgetTree, node_id: NodeId, depth: usize) {
    let indent = "  ".repeat(depth);
    if let Some(node) = tree.node(node_id) {
        let type_name = node.widget.debug_type_name();
        if let Some(rect) = tree.get_rect(node_id) {
            let abs_rect = tree
                .get_absolute_paint_rect(node_id)
                .unwrap_or(RectF::zero());
            eprintln!(
                "[HAL_DUMP_LAYOUT] {}{} {:?} rect=({:.1},{:.1},{:.1},{:.1}) abs=({:.1},{:.1},{:.1},{:.1})",
                indent,
                type_name,
                node_id,
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                abs_rect.x,
                abs_rect.y,
                abs_rect.width,
                abs_rect.height
            );
        }
    }

    for child_id in tree.children(node_id) {
        dump_node_recursive(tree, child_id, depth + 1);
    }
}

/// Assert containment: every child must be fully contained by its parent rect
pub fn assert_containment(tree: &WidgetTree, root: NodeId) {
    if !is_assert_containment_enabled() {
        return;
    }

    check_containment_recursive(tree, root);
}

fn check_containment_recursive(tree: &WidgetTree, node_id: NodeId) {
    let parent_rect = match tree.get_rect(node_id) {
        Some(r) => r,
        None => return,
    };
    let parent_type = tree
        .node(node_id)
        .map(|n| n.widget.debug_type_name())
        .unwrap_or("Unknown");

    const EPSILON: f32 = 0.5;

    for child_id in tree.children(node_id) {
        if let Some(child_rect) = tree.get_rect(child_id) {
            let child_type = tree
                .node(child_id)
                .map(|n| n.widget.debug_type_name())
                .unwrap_or("Unknown");

            // Check each edge
            let violations = [
                (child_rect.x < -EPSILON, "left"),
                (child_rect.y < -EPSILON, "top"),
                (
                    child_rect.x + child_rect.width > parent_rect.width + EPSILON,
                    "right",
                ),
                (
                    child_rect.y + child_rect.height > parent_rect.height + EPSILON,
                    "bottom",
                ),
            ];

            for (violated, edge) in violations {
                if violated {
                    eprintln!(
                        "\n[HAL_ASSERT_CONTAINMENT] VIOLATION: {} edge\n\
                         Parent: {} {:?} rect=({:.1},{:.1},{:.1},{:.1})\n\
                         Child:  {} {:?} rect=({:.1},{:.1},{:.1},{:.1})\n",
                        edge,
                        parent_type,
                        node_id,
                        0.0,
                        0.0,
                        parent_rect.width,
                        parent_rect.height,
                        child_type,
                        child_id,
                        child_rect.x,
                        child_rect.y,
                        child_rect.width,
                        child_rect.height
                    );
                    // Only report first violation
                    return;
                }
            }
        }

        // Recurse into children
        check_containment_recursive(tree, child_id);
    }
}

// ============================================================================
// SPEC-HAL-042: Frame Loop & Engine Ticker
// SPEC-HAL-043: Frame Timers, Throttling, Idle Frames (Phase 1: API surface)
// ============================================================================

/// SPEC-HAL-043: Reason why the current frame was triggered.
/// Used for throttling decisions and debugging.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrameReason {
    /// Frame triggered by user input (mouse, keyboard, etc.)
    Input,
    /// Frame triggered by an active animation
    Animation,
    /// Frame triggered by a timer expiration
    Timer,
    /// Frame explicitly forced (startup, resize, window redraw) - MUST render
    Forced,
    /// Default platform tick with no specific event - can lead to idle after 2 frames
    #[default]
    Tick,
}

/// SPEC-HAL-043 Phase 2: Engine activity state for idle detection.
/// Tracks whether the engine has meaningful work or is idle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EngineActivity {
    /// Engine has active input, animations, or timers
    #[default]
    Active,
    /// Engine is idle (consecutive Forced frames, no activity)
    Idle,
}

/// SPEC-HAL-043 Phase 3: Target frame interval when idle (~30 FPS).
/// Render is throttled to this rate when engine is idle to save CPU/GPU.
const IDLE_FRAME_INTERVAL: Duration = Duration::from_millis(33);

/// SPEC-HAL-354: Fallback cadence when the platform cannot report a display rate.
const DEFAULT_ACTIVE_REFRESH_RATE_MILLIHERTZ: u32 = 120_000;

fn frame_interval_for_refresh_rate(refresh_rate_millihertz: Option<u32>) -> Duration {
    let refresh_rate_millihertz = refresh_rate_millihertz
        .filter(|rate| *rate > 0)
        .unwrap_or(DEFAULT_ACTIVE_REFRESH_RATE_MILLIHERTZ);
    let rate = u64::from(refresh_rate_millihertz);
    let nanos = (1_000_000_000_000_u64 + rate / 2) / rate;
    Duration::from_nanos(nanos.max(1))
}

/// Owns the stable platform deadline for continuous engine work.
///
/// A deadline persists across event-loop callbacks. Recomputing `now + interval`
/// at callback entry and then immediately requesting redraw from `AboutToWait`
/// bypasses `WaitUntil` and permits an update-only widget to spin the loop.
#[derive(Debug)]
pub(crate) struct ContinuousFramePacer {
    next_tick: Option<Instant>,
    frame_interval: Duration,
}

impl Default for ContinuousFramePacer {
    fn default() -> Self {
        Self::new(None)
    }
}

impl ContinuousFramePacer {
    pub(crate) fn new(refresh_rate_millihertz: Option<u32>) -> Self {
        Self {
            next_tick: None,
            frame_interval: frame_interval_for_refresh_rate(refresh_rate_millihertz),
        }
    }

    pub(crate) fn set_refresh_rate_millihertz(&mut self, refresh_rate_millihertz: Option<u32>) {
        let frame_interval = frame_interval_for_refresh_rate(refresh_rate_millihertz);
        if self.frame_interval != frame_interval {
            self.frame_interval = frame_interval;
            self.next_tick = None;
        }
    }

    pub(crate) fn deadline(&mut self, now: Instant, needed: bool) -> Option<Instant> {
        if !needed {
            self.next_tick = None;
            return None;
        }

        Some(*self.next_tick.get_or_insert(now + self.frame_interval))
    }

    pub(crate) fn take_due(&mut self, now: Instant, needed: bool) -> bool {
        let Some(deadline) = self.deadline(now, needed) else {
            return false;
        };
        if now < deadline {
            return false;
        }

        // Preserve the display-rate phase so ordinary WaitUntil wake latency does
        // not accumulate into a slower cadence. A real stall skips every elapsed
        // period in one step, so no catch-up redraw burst is emitted.
        let elapsed = now.saturating_duration_since(deadline);
        let periods = elapsed
            .as_nanos()
            .checked_div(self.frame_interval.as_nanos())
            .unwrap_or(0)
            .saturating_add(1);
        self.next_tick = u32::try_from(periods)
            .ok()
            .and_then(|periods| self.frame_interval.checked_mul(periods))
            .and_then(|advance| deadline.checked_add(advance))
            .or_else(|| now.checked_add(self.frame_interval));
        true
    }
}

/// Per-frame time snapshot used by all engine subsystems.
/// SPEC-HAL-042: Single source of truth for frame timing.
/// SPEC-HAL-043: Extended with frame reason.
#[derive(Debug, Clone, Copy)]
pub struct FrameTime {
    /// Current frame timestamp
    pub now: Instant,
    /// Time since previous frame (clamped to 0 if negative)
    pub dt: Duration,
    /// Monotonic frame counter
    pub frame_index: u64,
    /// SPEC-HAL-043: Why this frame was triggered
    pub reason: FrameReason,
}

/// SPEC-HAL-042: Centralized frame timing for the engine.
/// SPEC-HAL-043: Extended with frame reason, activity, and throttling.
/// Ensures all subsystems use the same `now` and `dt`.
pub struct EngineTicker {
    /// SPEC-HAL-101 Stage-4: Engine start time for frame_time_ms computation
    start_time: Instant,
    last_frame_time: Instant,
    frame_index: u64,
    /// SPEC-HAL-043: Pending reason for the next frame
    pending_reason: FrameReason,
    /// SPEC-HAL-043 Phase 2: Previous frame's reason (for Forced→Forced detection)
    last_frame_reason: FrameReason,
    /// SPEC-HAL-043 Phase 2: Current engine activity state
    activity: EngineActivity,
    /// SPEC-HAL-043 Phase 3: Last time we actually rendered (for throttling)
    last_render_time: Instant,
}

impl EngineTicker {
    /// Create a new ticker with the given start time.
    /// Note: last_render_time is initialized in the past so the first frame always renders.
    pub fn new(start: Instant) -> Self {
        Self {
            start_time: start,
            last_frame_time: start,
            frame_index: 0,
            pending_reason: FrameReason::Forced,
            last_frame_reason: FrameReason::Forced,
            activity: EngineActivity::Active, // Start active, settle to idle if no work
            last_render_time: start - IDLE_FRAME_INTERVAL, // Ensure first frame renders
        }
    }

    /// SPEC-HAL-101 Stage-4: Get frame time in milliseconds since engine start.
    /// Used for caret blinking and other time-based widget state.
    pub fn frame_time_ms(&self, now: Instant) -> u64 {
        now.duration_since(self.start_time).as_millis() as u64
    }

    /// Full-precision monotonic time for Timeline evaluation.
    pub(crate) fn timeline_time_secs(&self, now: Instant) -> f64 {
        now.duration_since(self.start_time).as_secs_f64()
    }

    /// SPEC-HAL-043: Notify the ticker of why the next frame should run.
    /// Sets the reason that will be attached to the next FrameTime.
    /// Multiple calls before begin_frame() will overwrite; last reason wins.
    /// SPEC-HAL-043 Phase 2: Non-Tick reasons immediately mark engine as Active.
    pub fn notify_reason(&mut self, reason: FrameReason) {
        self.pending_reason = reason;
        // Any explicit reason (Input/Animation/Timer/Forced) marks us active
        // Only Tick (default platform tick) can lead to idle
        if reason != FrameReason::Tick {
            self.activity = EngineActivity::Active;
        }
    }

    /// SPEC-HAL-043 Phase 2: Returns true if the engine is currently idle.
    /// Idle means consecutive Tick frames with no input/animation/timer/forced activity.
    pub fn is_idle(&self) -> bool {
        self.activity == EngineActivity::Idle
    }

    /// SPEC-HAL-043 Phase 2: Returns the current engine activity state.
    pub fn activity(&self) -> EngineActivity {
        self.activity
    }

    /// SPEC-HAL-043 Phase 3: Check if rendering should be throttled this frame.
    /// Returns true if we should skip rendering (idle + interval not met).
    /// Returns false if we should render (active, or enough time passed).
    pub fn should_throttle(&self, now: Instant) -> bool {
        // Always render when active
        if self.activity != EngineActivity::Idle {
            return false;
        }
        // When idle, render only if enough time has passed since last render
        now.duration_since(self.last_render_time) < IDLE_FRAME_INTERVAL
    }

    /// Begin a new frame. Returns timing info for all subsystems.
    /// Call this once at the start of each genuinely separate frame, before any
    /// executing frame phase. This also initializes the frame's layout accounting.
    /// Pass the returned timing to scene consumers; they do not begin a frame.
    ///
    /// SPEC-HAL-041: This is the ONLY place that calls Instant::now() for frame timing.
    /// All subsystems must use the returned FrameTime, never call Instant::now() directly.
    ///
    /// SPEC-HAL-043: Includes the pending reason and resets it to Tick.
    /// SPEC-HAL-043 Phase 2: Updates activity state based on Tick→Tick detection.
    /// NOTE: Does NOT update last_render_time; caller must call mark_rendered().
    pub fn begin_frame(&mut self) -> FrameTime {
        let now = Instant::now();
        self.begin_frame_at(now)
    }

    /// Begin a new frame with a specific timestamp (for testing).
    ///
    /// Production code should use `begin_frame()` which calls `Instant::now()` internally.
    /// This method is provided for deterministic testing only.
    /// It has the same once-per-frame accounting and phase contract as `begin_frame()`.
    pub fn begin_frame_at(&mut self, now: Instant) -> FrameTime {
        #[cfg(debug_assertions)]
        debug_assert!(
            !in_frame_critical_section()
                && !crate::core::rect_authority::is_update_authority_active()
                && !crate::core::rect_authority::is_layout_authority_active()
                && !crate::core::rect_authority::is_transition_authority_active()
                && !crate::core::rect_authority::is_paint_authority_active(),
            "INV-FRAME-BEGIN-PHASE: cannot restart a frame from an executing phase"
        );
        frame_begin_layout_tracking();
        let dt = now.saturating_duration_since(self.last_frame_time);
        self.last_frame_time = now;
        let prev_index = self.frame_index;
        self.frame_index = prev_index + 1;
        let reason = self.pending_reason;

        // SPEC-HAL-043 Phase 2: Update activity state
        // Idle ONLY after two consecutive Tick frames (no input/animation/timer/forced)
        // Forced (resize/startup) ALWAYS keeps engine Active
        if reason == FrameReason::Tick && self.last_frame_reason == FrameReason::Tick {
            self.activity = EngineActivity::Idle;
        } else {
            self.activity = EngineActivity::Active;
        }

        // Store this frame's reason for next frame's comparison
        self.last_frame_reason = reason;
        // Reset to Tick (default) - only explicit notify_reason() calls change this
        self.pending_reason = FrameReason::Tick;

        FrameTime {
            now,
            dt,
            frame_index: prev_index,
            reason,
        }
    }

    /// SPEC-HAL-043 Phase 3: Must be called after a successful render.
    /// Updates last_render_time for throttling decisions.
    pub fn mark_rendered(&mut self, now: Instant) {
        self.last_render_time = now;
    }
}

fn should_throttle_native_frame(
    ticker: &EngineTicker,
    now: Instant,
    tree: &WidgetTree,
    root: NodeId,
) -> bool {
    // HAL354: a settled paint/composition dependency is work for this already
    // delivered frame. Only authoritative Paint clears it. Do not require a
    // second wake, queue a future reason, or relax throttling for a clean Tick.
    ticker.should_throttle(now) && !tree.node(root).is_some_and(|node| node.dirty_composition)
}

// ============================================================================
// SPEC-HAL-042 Phase-2: Engine Frame Context
// ============================================================================

/// SPEC-HAL-042 Phase-2: Per-frame context for timing coordination.
/// Kept minimal to avoid borrow conflicts with renderer-owned text_engine.
/// Future SPECs (043-046) will extend with timers, throttling, etc.
#[derive(Debug, Clone, Copy)]
pub struct EngineFrameContext {
    pub time: FrameTime,
}

// ============================================================================
// SPEC-HAL-044: Build Scene (CPU-only, no GPU)
// ============================================================================

// ============================================================================
// SPEC-HAL-133: Pre-Layout Linked Scroll Processing
// ============================================================================

/// SPEC-HAL-133: Process linked scroll intents before layout.
///
/// Called between input handling and layout_tree().
/// Drains pending intents from the coordinator and propagates anchors
/// to ScrollArea widgets in the same group.
///
/// INV-LINK-ORDER-1: Occurs before layout_tree()
/// INV-LINK-ORDER-2: Pure scroll-state mutation only
/// INV-LINK-ORDER-3: No anchor resolution (that happens after layout)
/// INV-LINK-ANCHOR-2: Missing anchor target = no-op for that target
///
/// Note: `pub(crate)` for internal engine-path tests only (src/tests/).
/// NOT exposed to external crates (not in prelude, not re-exported).
pub(crate) fn process_linked_scroll_intents(
    coordinator: &mut ScrollLinkCoordinator,
    tree: &mut WidgetTree,
) {
    // Drain all pending intents
    let intents = coordinator.drain_intents();

    if intents.is_empty() {
        return;
    }

    // Phase 1: Collect all ScrollArea nodes with their group info
    let mut all_nodes = Vec::new();
    tree.for_each_node_in_stable_order(|node_id| {
        all_nodes.push(node_id);
    });

    // Phase 2: For each intent, propagate anchor to matching group members
    for (group_id, intent) in intents {
        // INV-LINK-ANCHOR-2: If no anchor, skip (no-op for all targets)
        let Some(anchor) = intent.anchor else {
            continue;
        };

        // SPEC-HAL-133 Phase 2: Capture axis for filtering
        let intent_axis = intent.axis;

        // Find all ScrollAreas in this group and set their anchor
        for &node_id in &all_nodes {
            if let Some(scroll_area) = tree
                .node_mut(node_id)
                .and_then(|node| node.widget_mut().as_any_mut().downcast_mut::<ScrollArea>())
            {
                // INV-LINK-ORDER-2: mutate the same mounted widget's scroll
                // state; a temporary take/true replacement would retire its
                // concrete mount and every qualified G1 link.
                if scroll_area.scroll_group() == Some(group_id) {
                    // Missing content anchors remain resolver-owned no-ops.
                    scroll_area.set_linked_anchor(anchor, intent_axis);
                }
            }
        }
    }
}

// ============================================================================
// SPEC-HAL-131A Stage 14: Post-Layout Anchor Resolution
// ============================================================================

/// SPEC-HAL-131A Stage 14: Resolve scroll anchors after layout, before paint.
///
/// This is the post-layout phase that resolves scroll anchors for all
/// ScrollArea widgets in the tree. Called between layout_tree and paint_tree.
///
/// SPEC-HAL-131A Stage 14: Engine-owned post-layout anchor resolution.
///
/// Frame ordering: layout_tree() → post_layout_resolve_scroll_anchors() → paint_tree()
///
/// This is engine-owned, NOT a Widget trait hook:
/// - Iterates typed index of ScrollArea nodes
/// - Matches concrete ScrollArea type via downcast
/// - Calls ScrollArea::post_layout_resolve_anchors directly
pub fn post_layout_resolve_scroll_anchors(tree: &mut WidgetTree) {
    use crate::widgets::list::List;
    use crate::widgets::scroll_area::LayoutScrollAnchorResolution;

    // SPEC-HAL-131A Stage 16: Set anchor resolution phase flag
    // INV-SCROLL-DIRTY-3: Realization code checks this flag and panics if true
    ANCHOR_RESOLUTION_ACTIVE.with(|f| f.set(true));

    // Phase 1: Collect work items (read-only)
    // Build vector of (scroll_node_id, content_node_id)
    let mut work = Vec::new();

    for &scroll_id in tree.scroll_anchor_nodes() {
        let scroll = tree
            .node(scroll_id)
            .and_then(|node| node.widget.as_any().downcast_ref::<ScrollArea>())
            .expect("post-layout anchors: indexed ScrollArea is missing or stale");
        let content_id = scroll.content();
        let content = tree
            .node(content_id)
            .expect("post-layout anchors: invalid ScrollArea content pair");
        assert_eq!(
            content.parent(),
            Some(scroll_id),
            "post-layout anchors: wired content is not a child of its ScrollArea"
        );
        work.push((scroll_id, content_id));
    }

    // List scroll-follow-active: Collect requested scroll positions from List nodes.
    // List uses direct scroll_y values instead of anchor-based resolution.
    let mut direct_scroll_requests: Vec<(NodeId, f32)> = Vec::new();
    for &(scroll_id, content_id) in &work {
        if let Some(content_node) = tree.node_mut(content_id) {
            if let Some(list) = content_node.widget.as_any_mut().downcast_mut::<List>() {
                if let Some(scroll_y) = list.take_requested_scroll_y() {
                    direct_scroll_requests.push((scroll_id, scroll_y));
                }
            }
        }
    }

    // Generic scroll-follow-active: Use Widget::take_requested_scroll_y() for any widget.
    // This handles ListViewBody and any future widgets with scroll requests.
    for &(scroll_id, content_id) in &work {
        if let Some(content_node) = tree.node_mut(content_id) {
            if let Some(scroll_y) = content_node.widget.take_requested_scroll_y() {
                direct_scroll_requests.push((scroll_id, scroll_y));
            }
        }
    }

    // Apply direct scroll requests to ScrollArea.
    for (scroll_id, scroll_y) in direct_scroll_requests {
        if let Some(scroll_node) = tree.node_mut(scroll_id) {
            if let Some(scroll) = scroll_node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                scroll.scroll_to_y(scroll_y);
            }
        }
    }

    // Phase 2: Execute resolutions using split-borrow helper
    // node_and_node_mut guarantees disjoint borrows via split_at_mut
    for (scroll_id, content_id) in work {
        // Read final layout geometry before taking the disjoint tree borrows.
        #[cfg(debug_assertions)]
        let content_rect = tree
            .get_rect(content_id)
            .expect("post-layout anchors: invalid ScrollArea content pair");
        let (content_node, scroll_node) = tree
            .node_and_node_mut(content_id, scroll_id)
            .expect("post-layout anchors: invalid ScrollArea content pair");
        let scroll = scroll_node
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .expect("post-layout anchors: indexed ScrollArea is missing or stale");
        let Some(resolver) = content_node.widget.as_anchor_resolver() else {
            continue;
        };

        // SPEC-HAL-131A Stage 15: INV-REALIZE-ORDER-1 applies to the resolver handoff.
        #[cfg(debug_assertions)]
        debug_assert!(
            content_rect.width > 0.0 || content_rect.height > 0.0,
            "INV-REALIZE-ORDER-1 VIOLATION: Content node {:?} with anchor resolver not realized",
            content_id
        );

        scroll.post_layout_resolve_anchors(resolver);
    }

    // SPEC-HAL-352: Resolve explicit layout-change transactions from the
    // completed layout. Geometry collection is read-only; ScrollArea remains
    // the sole mutation owner.
    let mut layout_anchor_work: Vec<(NodeId, Option<LayoutScrollAnchorResolution>)> = Vec::new();
    for &scroll_id in tree.scroll_anchor_nodes() {
        let Some(transaction) = tree
            .node(scroll_id)
            .and_then(|node| node.widget.as_any().downcast_ref::<ScrollArea>())
            .and_then(ScrollArea::pending_layout_anchor)
        else {
            continue;
        };

        let resolution = tree
            .find_by_id(transaction.anchor)
            .zip(tree.find_by_id(transaction.affected_region))
            .and_then(|(anchor_id, region_id)| {
                if !tree.is_descendant_or_same(anchor_id, region_id) {
                    return None;
                }
                let anchor_rect = tree.layout_anchor_content_rect(scroll_id, anchor_id)?;
                let region_rect = tree.layout_anchor_content_rect(scroll_id, region_id)?;
                Some(LayoutScrollAnchorResolution {
                    anchor_content_y: anchor_rect.y,
                    affected_region_bottom_y: region_rect.y + region_rect.height,
                })
            });
        layout_anchor_work.push((scroll_id, resolution));
    }

    for (scroll_id, resolution) in layout_anchor_work {
        let Some(scroll) = tree
            .node_mut(scroll_id)
            .and_then(|node| node.widget.as_any_mut().downcast_mut::<ScrollArea>())
        else {
            continue;
        };
        if let Some(resolution) = resolution {
            scroll.resolve_layout_anchor_transaction(resolution);
        } else {
            scroll.cancel_pending_layout_anchor();
        }
    }

    // SPEC-HAL-131A Stage 16: Clear anchor resolution phase flag
    ANCHOR_RESOLUTION_ACTIVE.with(|f| f.set(false));
}

/// SPEC-HAL-134: Synchronize ScrollArea scroll offsets to descendant List widgets.
///
/// This is the engine-owned pass that propagates resolved scroll offsets from
/// ScrollArea widgets to any List widgets in their subtrees. Lists use this
/// to update their visible_range for virtualization.
///
/// Frame ordering: layout_tree() → post_layout_resolve_scroll_anchors() →
///                 post_layout_sync_scroll_to_lists() → paint_tree()
///
/// INV-SCROLL-SYNC-1: Engine owns all ScrollArea ↔ List coordination.
/// INV-SCROLL-SYNC-2: Lists see scroll updates every frame where offset changes.
/// INV-SCROLL-SYNC-3: Called after anchor resolution (scroll offset is final).
/// INV-SCROLL-SYNC-4: Lists must be in ScrollCompute phase (guaranteed by layout completion).

/// PRE-LAYOUT scroll→virtualizing widget sync.
///
/// Called BEFORE layout_tree() to ensure List.visible_range and TabularSubstrate visible range
/// match current scroll_y. This prevents the "1-frame lag" where children are positioned
/// at old visible_range, then scroll transform (-scroll_y) moves them off-screen, causing black gaps.
///
/// INV-PRE-SYNC-1: Uses current scroll_y from ScrollArea state (from input events).
/// INV-PRE-SYNC-2: Lists must be in ScrollCompute phase (default state between frames).
/// INV-PRE-SYNC-3: TabularSubstrate follows same sync pattern as List.
pub fn pre_layout_sync_scroll_to_lists(tree: &mut WidgetTree) {
    // Phase 1: Collect (scroll_node_id, scroll_y, content_node_id) tuples
    let mut work: Vec<(NodeId, f32, NodeId)> = Vec::new();

    for &node_id in tree.scroll_anchor_nodes() {
        if let Some(node) = tree.node(node_id) {
            if let Some(scroll) = node.widget.as_any().downcast_ref::<ScrollArea>() {
                // INV-LIST-VISUAL-SYNC-1: Use visual_scroll_y (NOT target_scroll_y).
                // The scroll transform uses visual_offset, so visible_range must match.
                // Using target would cause mismatch during smooth scrolling.
                let scroll_y = scroll.visual_scroll_y();
                work.push((node_id, scroll_y, scroll.content()));
            }
        }
    }

    // Phase 2: For each ScrollArea, sync scroll to all descendant widgets via
    // Widget::sync_scroll trait method. This is the SINGLE scroll-sync dispatch point.
    // List uses update_visible_range_from_scroll; ListViewBody uses
    // set_scroll_y_from_scroll_area (non-token setter — layout resolves geometry).
    // CRITICAL: Must happen BEFORE layout so realization uses correct scroll_y.
    for (_scroll_id, scroll_y, content_id) in work {
        let mut to_visit = vec![content_id];
        while let Some(current_id) = to_visit.pop() {
            let invalidation = if let Some(node) = tree.node_mut(current_id) {
                // Skip ScrollAreas (they own their own sync)
                if node.widget.as_any().downcast_ref::<ScrollArea>().is_some() {
                    continue;
                }
                if node.widget.sync_scroll(scroll_y) {
                    Some(node.widget.scroll_sync_invalidation())
                } else {
                    None
                }
            } else {
                None
            };

            if let Some(invalidation) = invalidation {
                match invalidation {
                    ScrollSyncInvalidation::Layout => tree.mark_layout_dirty(current_id),
                    ScrollSyncInvalidation::Paint => tree.mark_paint_dirty(current_id),
                }
            }

            // Add children to visit queue
            for child_id in tree.children(current_id) {
                to_visit.push(child_id);
            }
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PostLayoutScrollSyncResult {
    pub layout_deferred: bool,
}

pub fn post_layout_sync_scroll_to_lists(tree: &mut WidgetTree) -> PostLayoutScrollSyncResult {
    let mut result = PostLayoutScrollSyncResult::default();

    // Phase 1: Collect (scroll_node_id, scroll_y, content_node_id) tuples
    // Read-only pass to gather scroll offsets and content roots
    let mut work: Vec<(NodeId, f32, NodeId)> = Vec::new();

    for &node_id in tree.scroll_anchor_nodes() {
        if let Some(node) = tree.node(node_id) {
            if let Some(scroll) = node.widget.as_any().downcast_ref::<ScrollArea>() {
                // INV-LIST-VISUAL-SYNC-1: Use visual_scroll_y (NOT target_scroll_y).
                // The scroll transform uses visual_offset, so visible_range must match.
                // Using target would cause mismatch during smooth scrolling.
                let scroll_y = scroll.visual_scroll_y();
                work.push((node_id, scroll_y, scroll.content()));
            }
        }
    }

    // Phase 2: For each ScrollArea, sync scroll to all descendant widgets via
    // Widget::sync_scroll trait method. Single dispatch point — same as pre-layout.
    // INV-SCROLL-SYNC-5: Do NOT descend into nested ScrollAreas (they own their own sync).
    for (scroll_id, scroll_y, content_id) in work {
        let mut to_visit = vec![content_id];
        while let Some(current_id) = to_visit.pop() {
            let invalidation = if let Some(node) = tree.node_mut(current_id) {
                // Skip ScrollAreas (they own their own sync)
                if node.widget.as_any().downcast_ref::<ScrollArea>().is_some() {
                    continue;
                }
                if node.widget.sync_scroll(scroll_y) {
                    Some(node.widget.scroll_sync_invalidation())
                } else {
                    None
                }
            } else {
                None
            };

            if let Some(invalidation) = invalidation {
                match invalidation {
                    ScrollSyncInvalidation::Layout => {
                        tree.mark_layout_dirty(current_id);
                        result.layout_deferred = true;
                    }
                    ScrollSyncInvalidation::Paint => tree.mark_paint_dirty(current_id),
                }
            }

            // Add children to visit queue
            for child_id in tree.children(current_id) {
                to_visit.push(child_id);
            }
        }

        // Phase 5: Sync separator_hit_bands from content to ScrollArea.
        //
        // INV-RESIZE-ARM-FORWARDING (HARDENED): ScrollArea uses cached separator positions
        // to filter PointerDown forwarding by geometry, preventing authority leaks.
        //
        // Query content widget's separator_hit_bands (via Widget trait method) and
        // cache in ScrollArea. Positions are in content-local coordinates.
        let separator_bands: Option<Vec<f32>> = tree
            .node(content_id)
            .and_then(|node| node.widget.separator_hit_bands());

        if let Some(bands) = separator_bands {
            if let Some(node) = tree.node_mut(scroll_id) {
                if let Some(scroll) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                    scroll.set_separator_hit_bands(bands);
                }
            }
        }
    }

    result
}

/// Per-frame widget update for time-based state changes.
///
/// Called before layout_tree() to allow widgets to update scroll, animation,
/// or other time-dependent state based on real frame delta time.
///
/// INV-UPDATE-1: Runs once per frame, before layout.
/// INV-UPDATE-2: Widgets receive real dt (seconds since last frame).
/// INV-UPDATE-3: This is the only place for time-based scroll mutation.
type FlatViewport3DFrameTransfer<'a> = Option<(
    &'a mut crate::three_d::transfer::FlatViewport3DTransfers,
    Option<crate::core::frame_realization::AppFrameAttemptId>,
)>;

fn pre_layout_update_widgets(
    tree: &mut WidgetTree,
    root: NodeId,
    dt: f32,
    transition_layer: &mut TransitionLayer,
    theme: &Theme,
    appearance: Option<&FrameworkAppearanceSnapshot>,
    flat_viewport3d: FlatViewport3DFrameTransfer<'_>,
) {
    pre_layout_update_widgets_with_geometry(
        tree,
        root,
        dt,
        transition_layer,
        theme,
        appearance,
        flat_viewport3d,
        None,
        1.0,
    );
}

#[allow(clippy::too_many_arguments)]
fn pre_layout_update_widgets_with_geometry(
    tree: &mut WidgetTree,
    root: NodeId,
    dt: f32,
    transition_layer: &mut TransitionLayer,
    theme: &Theme,
    appearance: Option<&FrameworkAppearanceSnapshot>,
    flat_viewport3d: FlatViewport3DFrameTransfer<'_>,
    layout_transitions: Option<&ActiveLayoutTransitions>,
    scale_factor: f32,
) {
    tree.sync_linked_horizontal_scroll_projections();
    let (mut transfers, cutoff_frame) = match flat_viewport3d {
        Some((transfers, frame)) => (Some(transfers), frame),
        None => (None, None),
    };
    // HAL-021/101: settle retired concrete owners before any successor Update.
    // The existing single Timeline advance and terminal observation window remain.
    transition_layer
        .animation_context()
        .cancel_retired_widget_owners();
    let mut cx = UpdateContext::with_theme(Some(transition_layer.animation_context()), theme);
    cx.set_flat_viewport3d_transfers(transfers.as_deref_mut());
    update_widget_recursive(
        tree,
        root,
        dt,
        &mut cx,
        appearance,
        layout_transitions,
        scale_factor,
    );
    // INV-354-G1-CUTOFF: the entire timed traversal and all producer borrows end
    // before the sole owner transfer, still inside the caller's Update authority.
    drop(cx);
    if let Some(transfers) = transfers {
        if transfers.has_active_for_tree(tree) {
            transfers.cutoff(tree, cutoff_frame);
        }
    }
}

fn update_widget_recursive(
    tree: &mut WidgetTree,
    node_id: NodeId,
    dt: f32,
    cx: &mut UpdateContext,
    appearance: Option<&FrameworkAppearanceSnapshot>,
    layout_transitions: Option<&ActiveLayoutTransitions>,
    scale_factor: f32,
) {
    let children: Vec<NodeId> = tree.children(node_id);
    let owner = tree.node(node_id).map(|node| node.id);
    let mut invalidations = (false, false, false);
    let mut needs_animation = false;
    if let Some(owner) = owner {
        cx.begin_widget_update_for_owner(owner);
        cx.prepare_flat_viewport3d_source(tree, owner);
        cx.set_appearance_facts(appearance.map(|snapshot| snapshot.for_owner(owner)));
        cx.set_composite_delegation(
            appearance.and_then(|snapshot| tree.composite_delegation(owner, snapshot)),
        );
        let mut geometry = tree.own_presentation_geometry(node_id, scale_factor);
        if let Some(transitions) = layout_transitions.filter(|transitions| transitions.has_active())
        {
            let mut ancestor = Some(node_id);
            while let Some(id) = ancestor {
                let Some(node) = tree.node(id) else {
                    geometry = None;
                    break;
                };
                if transitions
                    .get(node.id)
                    .is_some_and(|state| cx.animation_is_active(state.handle))
                {
                    geometry = None;
                    break;
                }
                ancestor = node.parent;
            }
        }
        cx.set_own_presentation_geometry(geometry);
        if let Some((widget, mount)) = tree.widget_with_animation_mount_mut(node_id) {
            let mut own_cx = cx.for_widget_update(owner, mount);
            widget.update(dt, &mut own_cx);
            invalidations = own_cx.take_widget_invalidations();
            needs_animation = widget.needs_animation();
        }
    } else {
        cx.begin_widget_update();
    }
    tree.capture_button_sdf_request(node_id);
    let (paint_invalidated, subtree_paint_invalidated, layout_invalidated) = invalidations;
    if layout_invalidated {
        tree.mark_layout_dirty(node_id);
    } else if subtree_paint_invalidated {
        tree.mark_subtree_paint_dirty(node_id);
    } else if paint_invalidated || needs_animation {
        tree.mark_paint_dirty(node_id);
    }
    for child_id in children {
        update_widget_recursive(
            tree,
            child_id,
            dt,
            cx,
            appearance,
            layout_transitions,
            scale_factor,
        );
    }
}

// ============================================================================
// SPEC-HAL-190: Deferred Mutation Phase
// ============================================================================

/// SPEC-HAL-190 Section 15.1: Deferred Mutation Phase.
///
/// This phase runs after event routing and before layout. It processes
/// all pending intents that were emitted during event handling.
///
/// # Invariants
///
/// - INV-INTENT-PROCESS-1: `process_intents` is called exactly once per frame if non-empty.
/// - INV-INTENT-PROCESS-2: Buffer is cleared before the call; owner receives owned data.
/// - INV-INTENT-BEST-EFFORT: If owner widget is removed before phase runs, intents are silently dropped.
///
/// # Phase Sequence
///
/// 1. EVENT ROUTING (input events delivered to widgets)
/// 2. DEFERRED MUTATION ← this phase (intents processed by authority owners)
/// 3. LAYOUT (geometry computed)
/// 4. POST-LAYOUT SYNC (scroll anchors resolved)
/// 5. PAINT (scene rendered)
fn run_deferred_mutation_phase(tree: &mut WidgetTree) {
    // Drain all intent buffers. Each (owner_id, intents) pair represents
    // a set of intents targeting a specific authority owner.
    let pending_intents = tree.drain_intent_buffers();

    // Process each owner's intents
    for (owner_id, intents) in pending_intents {
        // Look up the node by TreeWidgetId
        if let Some(node_id) = tree.find_by_id(owner_id) {
            // Get mutable access to the widget
            if let Some(node) = tree.node_mut(node_id) {
                // INV-AUTH-OWNER-MECHANICAL: Only call process_intents on AuthorityOwner.
                // Widgets that don't implement AuthorityOwner return None from as_authority_owner().
                // This mechanically enforces that only authority owners receive intents.
                if let Some(owner) = node.widget.as_authority_owner() {
                    owner.process_intents(intents);
                }
                // If not an AuthorityOwner, intents are silently dropped.
                // This is a programming error - emit_intent should only target authority owners.
            }
            // If node_mut returns None, widget was removed between find_by_id and here.
            // INV-INTENT-BEST-EFFORT: silently drop intents.
        }
        // If find_by_id returns None, owner widget was removed.
        // INV-INTENT-BEST-EFFORT: silently drop intents.
    }
}

pub(crate) fn next_qualified_widget_input(
    tree: &WidgetTree,
    intake: &mut std::vec::IntoIter<crate::core::event::SessionQualifiedInput>,
    deferred: &mut Vec<crate::core::event::SessionQualifiedInput>,
) -> Option<crate::core::event::SessionQualifiedInput> {
    let next = intake.next()?;
    if tree.has_pending_widget_availability() {
        deferred.push(next);
        deferred.extend(intake.by_ref());
        None
    } else {
        Some(next)
    }
}

/// SPEC-HAL-131C: Populates input projection snapshots for virtualizing containers.
///
/// INV-PROJECTION-SNAPSHOT-1: Called after layout_tree(), projections are read-only after.
/// INV-INPUT-PROJECTION-1: Input queries projection snapshot, never realized tree.
/// INV-INPUT-PROJECTION-2: Projection population does not trigger realization.
///
/// This iterates through the widget tree looking for widgets that implement
/// InputProjectionProvider and builds their projections for hit-testing.
pub fn post_layout_populate_input_projections(tree: &mut WidgetTree) {
    use crate::core::input_projection::{InputProjection, InputProjectionEntry};

    // Clear existing projections
    tree.clear_input_projections();

    // Collect all nodes first (avoid borrow conflicts)
    let mut all_nodes = Vec::new();
    tree.for_each_node_in_stable_order(|node_id| {
        all_nodes.push(node_id);
    });

    // Find widgets that provide input projections
    for node_id in all_nodes {
        let Some(node) = tree.node(node_id) else {
            continue;
        };

        let Some(provider) = node.widget.as_input_projection_provider() else {
            continue;
        };

        // Build the projection from the provider
        let item_count = provider.logical_item_count();
        if item_count == 0 {
            continue;
        }

        let mut projection = InputProjection::new();
        // SPEC-HAL-141: Access geometry through WidgetTree getter (private field).
        let abs_rect = tree
            .get_absolute_paint_rect(node_id)
            .unwrap_or(RectF::zero());
        projection.set_container(node.id, abs_rect);
        projection.set_content_extent(provider.content_width(), {
            // Get total content height from last item bounds
            if let Some(last_bounds) = provider.logical_item_bounds(item_count - 1) {
                last_bounds.y + last_bounds.height
            } else {
                0.0
            }
        });

        // Get scroll offset from parent ScrollArea if applicable
        if let Some(parent_id) = node.parent {
            if let Some(parent_node) = tree.node(parent_id) {
                if let Some(scroll) = parent_node.widget.as_any().downcast_ref::<ScrollArea>() {
                    let offset = scroll.logical_offset();
                    projection.set_scroll_offset(offset.x, offset.y);
                }
            }
        }

        // Add entries for all logical items
        let realized_range = provider.realized_range();

        // SPEC-HAL-134 Phase 3: Downstream consumers MUST treat realized_range as authoritative.
        // INV-VIRT-DECOUPLE-1: realized_range is derived ONLY from visible_range + prefetch.
        // This function MUST NOT recompute, clamp, supplement, or reinterpret the range.
        debug_assert!(
            realized_range.start <= realized_range.end,
            "SPEC-HAL-134/131B: realized_range must be well-formed (start <= end). \
             Callers must not modify or reinterpret visible_range."
        );
        debug_assert!(
            realized_range.end <= item_count,
            "SPEC-HAL-134/131B: realized_range.end ({}) must not exceed item_count ({}). \
             Callers must not extend beyond authoritative range.",
            realized_range.end,
            item_count
        );

        for i in 0..item_count {
            if let (Some(bounds), Some(id)) =
                (provider.logical_item_bounds(i), provider.logical_item_id(i))
            {
                // Check if this item is realized
                let realized_widget = if realized_range.contains(&i) {
                    provider.realized_widget_for_item(i)
                } else {
                    None
                };

                projection.add_entry(InputProjectionEntry {
                    logical_id: id,
                    content_bounds: bounds,
                    realized_widget,
                    logical_index: i,
                });
            }
        }

        tree.set_input_projection(node_id, projection);
    }
}

/// Reveal a focused widget by scrolling the nearest ancestor ScrollArea.
///
/// Called after layout to ensure focused widgets are visible in their scroll container.
/// This is the engine-level "focus follow scroll" mechanism for non-List widgets.
///
/// Requirements:
/// - `focus_widget_id`: The widget that just gained focus
/// - Finds the nearest ancestor ScrollArea (if any)
/// - Computes widget rect in ScrollArea's content coordinate space
/// - Calls resolve_reveal_rect() with ScrollAlign::Nearest
///
/// Input arbitration:
/// - If the ScrollArea is in drag mode (active scroll gesture), skip reveal
/// - If the ScrollArea has a pending anchor this frame, skip reveal
pub fn post_layout_reveal_focused_widget(tree: &mut WidgetTree, focus_widget_id: TreeWidgetId) {
    use crate::core::event::ScrollAlign;
    use crate::core::scroll_container::ScrollInputMode;

    let Some(focus_node_id) = tree.find_node_by_widget_id(focus_widget_id) else {
        return;
    };

    // Get the focused widget's absolute rect (computed during layout)
    // SPEC-HAL-141: Access geometry through WidgetTree getter (private field).
    let Some(focus_rect) = tree.get_absolute_paint_rect(focus_node_id) else {
        return;
    };

    // Walk up the tree to find the nearest ancestor ScrollArea
    let mut current_id = tree.parent(focus_node_id);
    let mut scroll_area_id: Option<NodeId> = None;

    while let Some(node_id) = current_id {
        if let Some(node) = tree.node(node_id) {
            if node.widget.as_any().downcast_ref::<ScrollArea>().is_some() {
                scroll_area_id = Some(node_id);
                break;
            }
            current_id = node.parent;
        } else {
            break;
        }
    }

    let Some(scroll_node_id) = scroll_area_id else {
        // No ancestor ScrollArea found - nothing to do
        return;
    };

    // Get ScrollArea info: absolute rect, whether it's in drag mode, has pending anchor
    // SPEC-HAL-141: Access geometry through WidgetTree getter (private field).
    let Some(scroll_abs_rect) = tree.get_absolute_paint_rect(scroll_node_id) else {
        return;
    };
    let (in_drag_mode, has_pending_anchor) = {
        let Some(scroll_node) = tree.node(scroll_node_id) else {
            return;
        };
        let Some(scroll) = scroll_node.widget.as_any().downcast_ref::<ScrollArea>() else {
            return;
        };

        let in_drag = scroll_node
            .widget
            .scroll_container()
            .map(|c| c.input_mode() == ScrollInputMode::Drag)
            .unwrap_or(false);
        let has_anchor = scroll.is_anchor_dirty();

        (in_drag, has_anchor)
    };

    // Input arbitration: Skip if active scroll gesture in progress
    if in_drag_mode {
        return;
    }

    // Skip if ScrollArea has pending anchor this frame
    if has_pending_anchor {
        return;
    }

    // Compute the focused widget rect in ScrollArea's content coordinate space.
    //
    // absolute_paint_rect is computed during LAYOUT (not paint), so scroll transforms
    // have NOT been applied. It represents the widget's position in content space,
    // offset by the ScrollArea's screen position.
    //
    // Content-relative position = focus_rect - scroll_abs_rect
    // (No need to add scroll offset - that's only relevant during paint)
    let content_rect = RectF::new(
        focus_rect.x - scroll_abs_rect.x,
        focus_rect.y - scroll_abs_rect.y,
        focus_rect.width,
        focus_rect.height,
    );

    // Call resolve_reveal_rect on the ScrollArea
    if let Some(scroll_node) = tree.node_mut(scroll_node_id) {
        if let Some(scroll) = scroll_node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.resolve_reveal_rect(content_rect, ScrollAlign::Nearest);
        }
    }
}

/// SPEC-HAL-044: Builds a scene graph without rendering.
///
/// This is a pure CPU operation that:
/// 1. Performs layout pass (computes widget sizes and positions)
/// 2. Post-layout input projection population (SPEC-HAL-131C)
/// 3. Post-layout anchor resolution (SPEC-HAL-131A Stage 14)
/// 4. Post-layout focus reveal (scrolls focused widget into view)
/// 5. Performs paint pass (builds scene graph from widget tree)
///
/// Returns the completed SceneGraph ready for rendering on another thread.
///
/// Note: Input processing must be done BEFORE calling this function.
///
/// SPEC-HAL-101 Stage-4C: Added frame_time_ms for caret blinking.
/// SPEC-HAL-021: Added timeline for animation value consumption during paint.
/// SPEC-HAL-078 Stage 3: Added active_layout_transitions for paint-time interpolation.
/// SPEC-HAL-145: Pre-computes interpolated rects under TransitionAuthority before paint.
/// SPEC-HAL-078 FIX: Candidate collection/binding now happens AFTER layout (inside this function).
/// SPEC-HAL-226A: Tooltip render state passed from the frame loop into paint_tree.
#[derive(Clone, PartialEq)]
pub struct TooltipRenderState {
    pub anchor: crate::core::math::Point,
    pub content: crate::model::tooltip::TooltipPayload,
}

#[derive(Clone, Copy)]
enum TooltipSceneInput<'a> {
    Explicit(Option<&'a TooltipRenderState>),
    Managed {
        visible_target: Option<&'a crate::model::tooltip::TooltipTrigger>,
        pointer: Point,
        viewport: RectF,
    },
}

impl TooltipSceneInput<'_> {
    fn resolve(
        self,
        triggers: &[crate::model::tooltip::TooltipTrigger],
        theme: &Theme,
        text_engine: &mut dyn TextEngine,
    ) -> Option<TooltipRenderState> {
        let (visible_target, pointer, viewport) = match self {
            Self::Explicit(explicit) => return explicit.cloned(),
            Self::Managed {
                visible_target,
                pointer,
                viewport,
            } => (visible_target, pointer, viewport),
        };
        let target = visible_target?;
        let current = triggers
            .iter()
            .find(|trigger| trigger.trigger_rect.contains(pointer))?;
        // Preserve the manager's widget+region dwell identity. Paint only derives
        // current output; a changed region settles at the next legal Update.
        if current.widget_id != target.widget_id || current.trigger_rect != target.trigger_rect {
            return None;
        }
        let crate::model::tooltip::TooltipPayload::Text(text) = &current.content;
        let run = text_engine.shape(text, theme.typography.font_size);
        let size = Size::new(
            run.width + crate::widgets::tooltip_surface::TOOLTIP_PADDING_X * 2.0,
            run.height + crate::widgets::tooltip_surface::TOOLTIP_PADDING_Y * 2.0,
        );
        Some(TooltipRenderState {
            anchor: crate::model::tooltip::compute_tooltip_anchor(
                current.trigger_rect,
                size,
                viewport,
                theme.tooltip.gap,
                current.placement,
            ),
            content: current.content.clone(),
        })
    }
}

fn advance_tooltip_manager(
    manager: &mut crate::model::tooltip::TooltipManager,
    pointer: Point,
    dt: f32,
    frame_time_ms: u64,
    suppressed: bool,
) -> Option<crate::model::tooltip::TooltipTrigger> {
    if suppressed {
        manager.suppress_interaction();
    } else {
        manager.tick(dt, frame_time_ms);
        manager.update_from_pointer(pointer.x, pointer.y, frame_time_ms);
    }
    manager
        .is_visible()
        .then(|| manager.hover_target_snapshot())
        .flatten()
}

fn publish_tooltip_triggers(
    manager: &mut crate::model::tooltip::TooltipManager,
    triggers: Vec<crate::model::tooltip::TooltipTrigger>,
    pointer: Point,
) -> bool {
    let previous = manager.hover_target_snapshot();
    // A completed empty snapshot retires the last declaration. This publication
    // is consumed by the manager at the next pre-layout checkpoint.
    *manager.triggers_mut() = triggers;
    match (
        previous.as_ref(),
        manager.find_trigger_at(pointer.x, pointer.y),
    ) {
        (None, None) => false,
        (Some(previous), Some(current)) => {
            previous.widget_id != current.widget_id
                || previous.trigger_rect != current.trigger_rect
                || previous.content != current.content
                || previous.placement != current.placement
        }
        _ => true,
    }
}

fn should_suppress_tooltips(
    widget_tree: &WidgetTree,
    keyboard_mode: KeyboardAuthorityMode,
    any_pointer_captured: bool,
    active_drag: bool,
) -> bool {
    keyboard_mode == KeyboardAuthorityMode::Capture
        || any_pointer_captured
        || active_drag
        || widget_tree.has_blocking_overlay_hit_region()
}

/// Legacy scene entry without domain-qualified appearance facts. Use
/// `build_scene_with_appearance` for consumers of the framework publication.
pub fn build_scene(
    widget_tree: &mut WidgetTree,
    root: NodeId,
    constraints: Constraints,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
    icon_registry: &crate::core::icon::IconRegistry,
    frame_time_ms: u64,
    frame_dt: f32,
    transition_layer: &mut TransitionLayer,
    active_layout_transitions: &mut ActiveLayoutTransitions,
    pending_focus_reveal: Option<TreeWidgetId>,
    scale_factor: f32,
    signals: Option<&mut SignalStore>,
    active_drag: Option<&crate::core::drag_drop::DragSession>,
    // SPEC-HAL-145 / SPEC-HAL-078A: When true, layout-transition candidate
    // binding is suppressed for this frame (direct manipulation in progress).
    // Caller passes `pointer_capture_manager.is_any_captured()` from the
    // active interaction domain.
    any_pointer_captured: bool,
    tooltip_triggers: &mut Vec<crate::model::tooltip::TooltipTrigger>,
    tooltip_render: Option<&TooltipRenderState>,
    focused_widget: Option<TreeWidgetId>,
    keyboard_mode: crate::core::event::KeyboardAuthorityMode,
) -> SceneGraph {
    let mut retained_cache = RetainedSceneCache::default();
    let mut recycled_scene = None;
    let mut custom_render_presentation_bindings = CustomRenderPresentationBindings::default();
    build_scene_reusing(
        widget_tree,
        root,
        constraints,
        theme,
        text_engine,
        icon_registry,
        frame_time_ms,
        frame_dt,
        transition_layer,
        active_layout_transitions,
        pending_focus_reveal,
        scale_factor,
        None,
        &mut custom_render_presentation_bindings,
        signals,
        active_drag,
        any_pointer_captured,
        tooltip_triggers,
        TooltipSceneInput::Explicit(tooltip_render),
        focused_widget,
        keyboard_mode,
        None,
        true,
        &mut recycled_scene,
        &mut retained_cache,
        None,
        false,
    )
    .scene
    .expect("fresh build_scene must produce a scene")
}

struct SceneBuildOutcome {
    scene: Option<SceneGraph>,
    visual_changed: bool,
    needs_next_frame: bool,
    material_pending: bool,
    plot_evidence: Vec<crate::plot::PlotPreparationEvidence>,
}

#[must_use]
enum SceneBuildContinuation {
    Deferred(SceneBuildOutcome),
    Paint(ScenePaintContinuation),
}

/// Same-attempt owned paint inputs; no Widget, tree or text-engine borrow escapes.
struct ScenePaintContinuation {
    tree_lifetime: crate::core::widget_tree::WidgetTreeLifetimeToken,
    root: NodeId,
    root_owner: Option<TreeWidgetId>,
    frame_time_ms: u64,
    scale_factor: f32,
    custom_render_target: Option<CustomRenderTargetSnapshot>,
    appearance: Option<FrameworkAppearanceSnapshot>,
    focused_widget: Option<TreeWidgetId>,
    keyboard_mode: KeyboardAuthorityMode,
    debug_outlines: bool,
    active_drag: Option<RetainedDragState>,
    interpolated_rects: InterpolatedVisualRects,
    front_publication_changed: bool,
    plot_evidence: Vec<crate::plot::PlotPreparationEvidence>,
    force_scene: bool,
}

// Resource-only engine hook. It cannot mutate the tree or rerun Widget Update.
type CanonicalPrePaintHook = fn(&mut WgpuRenderer, &WidgetTree, &mut RetainedSceneCache);

fn prepare_canonical_sdf_materials(
    renderer: &mut WgpuRenderer,
    tree: &WidgetTree,
    cache: &mut RetainedSceneCache,
) {
    if cache.qualified_sdf_requests.is_none() && cache.sdf_material_staging.is_none() {
        return;
    }
    let current = cache.current_sdf_frame_inputs(tree);
    if current.is_empty() && cache.sdf_material_staging.is_none() {
        return;
    }
    let eligible = cache.active_sdf_size_replacement_keys(&current);
    let selected = cache
        .selected_sdf_materials
        .iter()
        .flat_map(|selected| selected.values())
        .flatten()
        .filter(|publication| {
            current.iter().any(|input| {
                cache
                    .sdf_material_staging
                    .as_ref()
                    .is_some_and(|staging| staging.can_continue_selection(input, publication.key()))
            })
        })
        .map(|publication| publication.key().clone())
        .collect::<Vec<_>>();
    let staging = cache
        .sdf_material_staging
        .get_or_insert_with(Default::default);
    if eligible.is_empty() {
        staging.prepare_before_paint(renderer, &current, &selected);
    } else {
        staging.prepare_with_active_size_replacements(renderer, &current, &selected, &eligible);
    }
    if current.is_empty() && staging.is_empty() {
        cache.sdf_material_staging = None;
    }
}

/// Build a scene with the same authoritative appearance publication as App.
/// Consumers such as Button require this source; the legacy snapshot-free
/// helper cannot establish window/domain/capture truth.
/// Begin each genuinely separate frame once through `EngineTicker` and pass that
/// frame's returned timing here. This helper consumes the begun frame; it does
/// not begin a frame or reset layout accounting.
#[allow(clippy::too_many_arguments)]
pub fn build_scene_with_appearance(
    widget_tree: &mut WidgetTree,
    root: NodeId,
    constraints: Constraints,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
    icon_registry: &crate::core::icon::IconRegistry,
    frame_time_ms: u64,
    frame_dt: f32,
    transition_layer: &mut TransitionLayer,
    active_layout_transitions: &mut ActiveLayoutTransitions,
    pending_focus_reveal: Option<TreeWidgetId>,
    scale_factor: f32,
    signals: Option<&mut SignalStore>,
    active_drag: Option<&crate::core::drag_drop::DragSession>,
    // SPEC-HAL-145 / SPEC-HAL-078A: When true, layout-transition candidate
    // binding is suppressed for this frame (direct manipulation in progress).
    // Caller passes `pointer_capture_manager.is_any_captured()` from the
    // active interaction domain.
    any_pointer_captured: bool,
    tooltip_triggers: &mut Vec<crate::model::tooltip::TooltipTrigger>,
    tooltip_render: Option<&TooltipRenderState>,
    domains: &InteractionDomains,
    window: WindowId,
) -> SceneGraph {
    let mut retained_cache = RetainedSceneCache::default();
    let mut recycled_scene = None;
    let mut custom_render_presentation_bindings = CustomRenderPresentationBindings::default();
    build_scene_reusing(
        widget_tree,
        root,
        constraints,
        theme,
        text_engine,
        icon_registry,
        frame_time_ms,
        frame_dt,
        transition_layer,
        active_layout_transitions,
        pending_focus_reveal,
        scale_factor,
        None,
        &mut custom_render_presentation_bindings,
        signals,
        active_drag,
        any_pointer_captured,
        tooltip_triggers,
        TooltipSceneInput::Explicit(tooltip_render),
        None,
        KeyboardAuthorityMode::Navigation,
        Some((domains, window)),
        true,
        &mut recycled_scene,
        &mut retained_cache,
        None,
        false,
    )
    .scene
    .expect("fresh build_scene_with_appearance must produce a scene")
}

mod transient_presentation;
use transient_presentation::PresentationRuntime;

struct GestureSceneAccess<'a> {
    domains: &'a mut InteractionDomains,
    window: WindowId,
    router: &'a mut EventRouter,
    fusion: &'a mut InputFusion,
}

struct SessionInputDelivery<'a>(&'a crate::core::event::SessionQualifiedInput);

enum DeferredAppInput {
    Raw(RawInputEvent),
    #[cfg(any(target_arch = "wasm32", test))]
    Browser {
        source: BrowserTextSource,
        report: BrowserTextReport,
    },
    #[cfg(any(target_arch = "wasm32", test))]
    ProxyPaste,
    #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
    HostChoice(crate::core::event_router::host_choice::ChoiceReply),
}

/// The raw prefix has already reached App ingress. Stop at a browser report,
/// which needs to see the results of every preceding qualified event.
fn fuse_deferred_raw_prefix(
    deferred: &mut VecDeque<DeferredAppInput>,
    fused: &mut Vec<SessionQualifiedInput>,
    fusion: &mut InputFusion,
    tree: &WidgetTree,
    domains: &mut InteractionDomains,
) {
    let state = domains.primary_state_mut();
    let gate = EventRouter::relative_ingress_gate(state);
    while matches!(deferred.front(), Some(DeferredAppInput::Raw(_))) {
        let Some(DeferredAppInput::Raw(raw)) = deferred.pop_front() else {
            unreachable!("the raw prefix was just checked");
        };
        fusion.process_raw_with_gesture_sessions(
            raw,
            crate::core::event::InteractionDomainId::PRIMARY,
            &mut state.gesture_registry,
            tree,
            gate.as_ref(),
            fused,
        );
    }
}

#[cfg(any(target_arch = "wasm32", test))]
#[derive(Default)]
struct AppBrowserEditor {
    session: Option<BrowserTextSession>,
    pending_paste: Option<crate::core::event_router::browser_paste::BrowserPaste>,
    visible_size: Option<Size>,
    geometry_pending: bool,
    restore_canvas_focus: bool,
}

#[cfg(any(target_arch = "wasm32", test))]
impl AppBrowserEditor {
    fn record_proxy_paste(&self, deferred: &mut VecDeque<DeferredAppInput>) {
        if self.session.is_some() {
            deferred.push_back(DeferredAppInput::ProxyPaste);
        }
    }

    fn proxy_paste_pending(deferred: &VecDeque<DeferredAppInput>) -> bool {
        deferred
            .iter()
            .any(|input| matches!(input, DeferredAppInput::ProxyPaste))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppInputDrain {
    Drained,
    AvailabilityPending,
    #[cfg(any(target_arch = "wasm32", test))]
    GeometryPending,
}

struct AppInputDelivery<'a> {
    app_root: &'a mut AppRoot,
    widget_tree: &'a mut WidgetTree,
    event_router: &'a mut EventRouter,
    interaction_domains: &'a mut InteractionDomains,
    input_fusion: &'a mut InputFusion,
    text_engine: &'a mut dyn TextEngine,
    transition_layer: &'a mut TransitionLayer,
    active_layout_transitions: &'a ActiveLayoutTransitions,
    tooltip_manager: &'a mut crate::model::tooltip::TooltipManager,
    last_pointer_pos: &'a mut Point,
    window: Option<&'a winit::window::Window>,
    viewport: RectF,
    #[cfg(any(target_arch = "wasm32", test))]
    browser: &'a mut AppBrowserEditor,
    #[cfg(target_arch = "wasm32")]
    browser_text: Option<&'a crate::platform::web::BrowserTextBridge>,
    #[cfg(target_os = "ios")]
    ios_choice: &'a mut crate::platform::native_choice_ios::NativeChoiceHost,
    #[cfg(all(target_os = "macos", debug_assertions))]
    engine_conformance:
        Option<&'a crate::platform::relative_pointer_macos_conformance::EngineRecorder>,
}

impl AppInputDelivery<'_> {
    fn drain_frame_input(
        &mut self,
        fused: &mut Vec<SessionQualifiedInput>,
        _deferred: &mut VecDeque<DeferredAppInput>,
        _geometry_pending: bool,
        default_cursor_event: &mut bool,
    ) -> AppInputDrain {
        let status = self.drain_ready(fused, default_cursor_event);
        #[cfg(any(target_arch = "wasm32", test))]
        if status == AppInputDrain::Drained {
            return self.drain_browser_input(
                fused,
                _deferred,
                _geometry_pending,
                default_cursor_event,
            );
        }
        #[cfg(all(target_os = "ios", not(test)))]
        if status == AppInputDrain::Drained && !_geometry_pending {
            while !self.widget_tree.has_pending_widget_availability() {
                fuse_deferred_raw_prefix(
                    _deferred, fused, self.input_fusion, self.widget_tree, self.interaction_domains,
                );
                self.input_fusion.flush_with_gesture_sessions(fused);
                let status = self.drain_ready(fused, default_cursor_event);
                if status != AppInputDrain::Drained {
                    return status;
                }
                match _deferred.pop_front() {
                    Some(DeferredAppInput::HostChoice(reply)) => self.apply_host_choice(reply),
                    Some(DeferredAppInput::Raw(_)) => unreachable!("the raw prefix was just drained"),
                    None => break,
                }
            }
        }
        status
    }

    /// Settle the ordinary qualified input lane. Taking the batch gives each
    /// event one terminal delivery and preserves its unread suffix at a cutoff.
    fn drain_ready(
        &mut self,
        fused_events: &mut Vec<SessionQualifiedInput>,
        default_cursor_event: &mut bool,
    ) -> AppInputDrain {
        let Self {
            app_root,
            widget_tree,
            event_router,
            interaction_domains,
            input_fusion,
            text_engine,
            transition_layer,
            active_layout_transitions,
            tooltip_manager,
            last_pointer_pos,
            window,
            viewport,
            #[cfg(any(target_arch = "wasm32", test))]
            browser,
            #[cfg(target_arch = "wasm32")]
            browser_text,
            #[cfg(target_os = "ios")]
            ios_choice,
            #[cfg(all(target_os = "macos", debug_assertions))]
            engine_conformance,
        } = self;
        let text_engine = &mut **text_engine;
        let mut availability_intake = std::mem::take(fused_events).into_iter();
        while let Some(qualified) =
            next_qualified_widget_input(widget_tree, &mut availability_intake, fused_events)
        {
            #[cfg(any(target_arch = "wasm32", test))]
            if browser.pending_paste.as_ref().is_some_and(|paste| {
                app_root
                    .browser_paste_root()
                    .is_none_or(|root| !paste.is_current(widget_tree, interaction_domains, root))
            }) {
                browser.pending_paste = None;
                tracing::warn!("Browser Paste refused: stale input owner/source");
            }
            // Settle the preceding admitted event even if it took an early exit.
            if let Some(window) = *window {
                apply_window_cursor(
                    window,
                    event_router,
                    *default_cursor_event,
                    EventRouter::relative_ingress_gate(interaction_domains.primary_state())
                        .is_some(),
                );
            }
            *default_cursor_event = false;
            let _delivery = SessionInputDelivery(&qualified);
            let event = qualified.event().clone();
            #[cfg(target_arch = "wasm32")]
            event_router.set_host_choice_offer(
                if let (Some(text), Some(window), Some(motion)) = (*browser_text, *window, qualified.touch_motion())
                    && matches!(&event, FusedInputEvent::TouchUp { .. })
                {
                    text.choice().map(|choice| {
                        choice.offer(window.id(), motion.native_contact).unwrap_or(
                            crate::core::event_router::host_choice::HostOffer::MissingTrustedSelect,
                        )
                    })
                } else {
                    None
                },
            );
            #[cfg(target_os = "ios")]
            event_router.set_host_choice_offer(
                window.as_ref().filter(|_| matches!(&event, FusedInputEvent::TouchUp { .. }))
                    .filter(|window| ios_choice.available(window))
                    .map(|_| crate::core::event_router::host_choice::HostOffer::Native(event.window_id())),
            );
            // SPEC-HAL-226A: Track pointer position for tooltip hover detection
            match &event {
                FusedInputEvent::PointerMove { pos, .. }
                | FusedInputEvent::PointerDown { pos, .. }
                | FusedInputEvent::PointerUp { pos, .. } => {
                    **last_pointer_pos = *pos;
                }
                _ => {}
            }
            // SPEC-HAL-226A: Dismiss tooltip on pointer-down or Escape
            if matches!(&event, FusedInputEvent::PointerDown { .. }) {
                tooltip_manager.pointer_down();
            }
            if let FusedInputEvent::KeyDown { key_code, .. } = &event {
                if *key_code == crate::core::event::KeyCode::Escape {
                    tooltip_manager.escape_pressed();
                }
            }

            if let Some(snapshot) = app_root.capture_blueprint_shortcut(
                &event,
                widget_tree,
                interaction_domains,
                event_router,
                text_engine,
            ) {
                write_blueprint_shortcut_snapshot(&snapshot);
                qualified.finish_delivery(true);
                continue;
            }

            // SPEC-HAL-151: Active-window gate - drop events from non-active windows
            // except FocusChanged, Resize, and Tick which are always routed
            if !interaction_domains.should_route_event(&event) {
                tracing::debug!(
                    "SPEC-HAL-151: Dropped event from non-active window {:?}",
                    event.window_id().0
                );
                continue;
            }

            let event_window_id = event.window_id();
            let relative_facts = interaction_domains.domain_for_window(event_window_id).map(
                |interaction_domain_id| RelativePointerWindowFacts {
                    window_id: event_window_id,
                    interaction_domain_id,
                    focused_window_id: interaction_domains.active_window(),
                    client_bounds: *viewport,
                },
            );
            if let FusedInputEvent::FocusChanged {
                window_id,
                focused: false,
                ..
            } = &event
            {
                if let Some(state) = interaction_domains.resolve_window_mut(*window_id) {
                    #[cfg(all(target_os = "macos", debug_assertions))]
                    if let Some(recorder) = engine_conformance {
                        recorder.record(
                            "engine_trigger",
                            serde_json::json!({"trigger": "focus_loss"}),
                        );
                    }
                    event_router.cancel_active_relative_with_tree(
                        widget_tree,
                        state,
                        RelativePointerCancellationReason::FocusLost,
                        None,
                    );
                    input_fusion.discard_pending_relative_pointer();
                    #[cfg(all(target_os = "macos", debug_assertions))]
                    if let Some(recorder) = engine_conformance {
                        recorder.record_state("focus_loss", state);
                    }
                }
            }

            // SPEC-HAL-151: Handle FocusChanged specially for domain teardown
            let domain_state = if let FusedInputEvent::FocusChanged {
                window_id, focused, ..
            } = &event
            {
                match handle_window_focus_changed(
                    interaction_domains,
                    event_router,
                    widget_tree,
                    *window_id,
                    *focused,
                    text_engine,
                ) {
                    Some(state) => state,
                    None => {
                        tracing::debug!(
                            "SPEC-HAL-151: No domain for window {:?}, dropping FocusChanged",
                            window_id.0
                        );
                        continue;
                    }
                }
            } else {
                // SPEC-HAL-151: Resolve domain from window_id
                let window_id = event.window_id();
                match interaction_domains.resolve_window_mut(window_id) {
                    Some(state) => state,
                    None => {
                        tracing::debug!(
                            "SPEC-HAL-151: No domain for window {:?}, dropping event",
                            window_id.0
                        );
                        continue;
                    }
                }
            };

            if !prepare_session_input_for_app(widget_tree, event_router, domain_state, &qualified) {
                continue;
            }
            *default_cursor_event = cursor_default_event(
                &event,
                domain_state
                    .pointer_capture_manager
                    .is_captured(crate::core::event::PointerId::MOUSE),
            );
            if matches!(
                &event,
                FusedInputEvent::KeyDown {
                    key_code: crate::core::event::KeyCode::Escape,
                    ..
                }
            ) {
                if event_router.cancel_active_relative_with_tree(
                    widget_tree,
                    domain_state,
                    RelativePointerCancellationReason::ExplicitSemanticCancel,
                    relative_facts,
                ) {
                    input_fusion.discard_pending_relative_pointer();
                }
            }
            cancel_relative_overlay_takeover(app_root, widget_tree, event_router, domain_state);
            if EventRouter::claims_relative_event(&event, domain_state) {
                let input_root = app_root.active_input_root_node();
                event_router.route_session_input_event_with_relative_facts(
                    widget_tree,
                    qualified.clone(),
                    Some(input_root),
                    text_engine,
                    Some(transition_layer.animation_context()),
                    domain_state,
                    &mut app_root.context.registry.binding_registry,
                    relative_facts.expect("active relative lease has a registered domain"),
                );
                let gate = EventRouter::relative_ingress_gate(domain_state);
                input_fusion.reconcile_relative_ingress(gate.as_ref());
                #[cfg(all(target_os = "macos", debug_assertions))]
                if let Some(recorder) = engine_conformance {
                    recorder.record_state("relative_route", domain_state);
                }
                continue;
            }

            let mut reserved_action = |reservation| {
                if reservation == crate::core::event::KeyboardKeyReservation::Fullscreen
                    && let Some(window) = *window
                {
                    if window.fullscreen().is_some() {
                        window.set_fullscreen(None);
                    } else {
                        window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
                    }
                    window.request_redraw();
                }
            };
            let app_dispatch = dispatch_session_input_to_app_root_with_captured_routing(
                app_root,
                widget_tree,
                event_router,
                domain_state,
                &qualified,
                text_engine,
                Some(&mut reserved_action),
                Some(transition_layer.animation_context()),
                relative_facts,
            );
            cancel_relative_overlay_takeover(app_root, widget_tree, event_router, domain_state);
            #[cfg(any(target_arch = "wasm32", test))]
            if app_dispatch.blocks_browser_paste(&qualified, domain_state) {
                browser.pending_paste = None;
            }
            if app_dispatch.handled {
                if app_dispatch.captured_key
                    != crate::core::event_router::CapturedAppKeyOutcome::NotEligible
                {
                    let pending_focus = event_router.geometry_pending_focus_reveal();
                    geometry_effect_checkpoint(
                        widget_tree,
                        event_router,
                        domain_state,
                        Some((active_layout_transitions, transition_layer)),
                        pending_focus,
                    );
                    let gate = EventRouter::relative_ingress_gate(domain_state);
                    input_fusion.reconcile_relative_ingress(gate.as_ref());
                }
                continue;
            }
            let input_root = app_root.active_input_root_node();
            if let Some(modal_root) = app_root.active_modal_input_root_node() {
                event_router.enforce_modal_input_boundary(widget_tree, modal_root, domain_state);
            }
            // SPEC-HAL-021 Stage 5 / SPEC-HAL-038 Stage 6: Construct
            // animation capability BEFORE dispatch_engine_action so
            // keyboard activation receives it.
            let animation = Some(transition_layer.animation_context());
            // SPEC-HAL-176: Engine action dispatch (shared with run_ui_loop)
            if dispatch_engine_action(
                &event,
                &mut app_root.context.registry.binding_registry,
                event_router,
                widget_tree,
                input_root,
                domain_state,
                text_engine,
                animation,
            ) {
                qualified.finish_delivery(true);
                #[cfg(any(target_arch = "wasm32", test))]
                {
                    browser.pending_paste = None;
                }
                geometry_effect_checkpoint(widget_tree, event_router, domain_state, None, None);
                continue;
            }
            // SPEC-HAL-021 Stage 5: Animation capability for all event types.
            // INV-TL-2: Router accepts but does not own animation.
            let animation = Some(transition_layer.animation_context());
            if domain_state.relative_pointer_authority.is_some() {
                event_router.route_session_input_event_with_relative_facts(
                    widget_tree,
                    qualified.clone(),
                    Some(input_root),
                    text_engine,
                    animation,
                    domain_state,
                    &mut app_root.context.registry.binding_registry,
                    relative_facts.expect("relative authority has a registered domain"),
                );
            } else {
                event_router.route_session_input_event(
                    widget_tree,
                    qualified.clone(),
                    Some(input_root),
                    text_engine,
                    animation,
                    domain_state,
                    &mut app_root.context.registry.binding_registry,
                );
            }
            let pending_focus = event_router.geometry_pending_focus_reveal();
            geometry_effect_checkpoint(
                widget_tree,
                event_router,
                domain_state,
                Some((active_layout_transitions, transition_layer)),
                pending_focus,
            );
            let gate = EventRouter::relative_ingress_gate(domain_state);
            input_fusion.reconcile_relative_ingress(gate.as_ref());
            #[cfg(target_arch = "wasm32")]
            if let Some(choice) = browser_text.and_then(|text| text.choice()) {
                if let Some(request) = event_router.take_host_choice_request()
                    && (event_router.current_host_choice(widget_tree, input_root, domain_state, event.window_id())
                        != Some(&request.lease) || !choice.arm(&request))
                {
                    event_router.retire_host_choice(&request.lease);
                }
                choice.retain(event_router.current_host_choice(
                    widget_tree, input_root, domain_state, event.window_id(),
                ));
            }
            #[cfg(target_os = "ios")]
            if let Some(window) = *window {
                if let Some(request) = event_router.take_host_choice_request() {
                    let lease = request.lease.clone();
                    if event_router.current_host_choice(widget_tree, input_root, domain_state, event.window_id())
                        != Some(&lease) || !ios_choice.present(window, request)
                    {
                        event_router.retire_host_choice(&lease);
                    }
                }
                ios_choice.retain(event_router.current_host_choice(
                    widget_tree, input_root, domain_state, event.window_id(),
                ));
            }
            #[cfg(target_arch = "wasm32")]
            if let (Some(text), Some(window)) = (*browser_text, *window)
                && let Some((motion, owner)) = event_router.take_touch_keyboard_activation()
                && text.trusted_touch_up(window.id(), motion.native_contact)
                && let Some(root) = app_root.browser_paste_root()
                && let Some((target, projection)) =
                    crate::core::event_router::browser_text::BrowserTextTarget::qualify(
                        widget_tree,
                        interaction_domains,
                        WindowId::PRIMARY,
                        root,
                    )
                && target.owner() == owner
                && text.activate(window.id(), motion.native_contact, &projection)
            {
                browser.session = Some(
                    crate::core::event_router::browser_text::BrowserTextSession::new(
                        target, projection,
                    ),
                );
            }
            #[cfg(all(target_os = "macos", debug_assertions))]
            if let Some(recorder) = engine_conformance {
                recorder.record_state("route", domain_state);
            }
        }
        if widget_tree.has_pending_widget_availability() {
            AppInputDrain::AvailabilityPending
        } else {
            AppInputDrain::Drained
        }
    }

    #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
    fn apply_host_choice(&mut self, reply: crate::core::event_router::host_choice::ChoiceReply) {
        let Some(state) = self.interaction_domains.resolve_window_mut(reply.lease.press.window) else {
            return;
        };
        let root = self.app_root.active_input_root_node();
        self.event_router.route_host_choice(
            self.widget_tree, root, state, reply, self.text_engine,
            Some(self.transition_layer.animation_context()),
        );
        let pending_focus = self.event_router.geometry_pending_focus_reveal();
        geometry_effect_checkpoint(
            self.widget_tree, self.event_router, state,
            Some((self.active_layout_transitions, self.transition_layer)),
            pending_focus,
        );
    }
}

#[cfg(any(target_arch = "wasm32", test))]
impl AppInputDelivery<'_> {
    fn receive_browser_input(
        &mut self,
        report: BrowserTextReport,
        fused: &mut Vec<SessionQualifiedInput>,
        deferred: &mut VecDeque<DeferredAppInput>,
        geometry_pending: bool,
        default_cursor_event: &mut bool,
    ) -> AppInputDrain {
        if let Some(session) = &self.browser.session {
            deferred.push_back(DeferredAppInput::Browser {
                source: session.source(),
                report,
            });
        }
        self.drain_browser_input(fused, deferred, geometry_pending, default_cursor_event)
    }

    fn drain_browser_input(
        &mut self,
        fused: &mut Vec<SessionQualifiedInput>,
        deferred: &mut VecDeque<DeferredAppInput>,
        geometry_pending: bool,
        default_cursor_event: &mut bool,
    ) -> AppInputDrain {
        loop {
            if geometry_pending
                || self.browser.geometry_pending
                || self.app_root.context.ui_scale.pending().is_some()
            {
                return AppInputDrain::GeometryPending;
            }
            self.input_fusion.flush_with_gesture_sessions(fused);
            let status = self.drain_ready(fused, default_cursor_event);
            if status != AppInputDrain::Drained {
                return status;
            }
            if self.app_root.context.ui_scale.pending().is_some() {
                return AppInputDrain::GeometryPending;
            }
            // A canvas paste keeps the ordinary frame intake. A proxy paste
            // also waits for earlier browser reports, including its shortcut.
            if self.browser.pending_paste.is_some()
                && !AppBrowserEditor::proxy_paste_pending(deferred)
            {
                self.settle_browser_paste();
                if self.widget_tree.has_pending_widget_availability() {
                    return AppInputDrain::AvailabilityPending;
                }
            }
            if matches!(deferred.front(), Some(DeferredAppInput::Raw(_))) {
                fuse_deferred_raw_prefix(
                    deferred,
                    fused,
                    self.input_fusion,
                    self.widget_tree,
                    self.interaction_domains,
                );
                continue;
            }
            match deferred.pop_front() {
                Some(DeferredAppInput::Browser { source, report }) => {
                    self.apply_browser_report(source, report, fused);
                }
                Some(DeferredAppInput::ProxyPaste) => self.settle_browser_paste(),
                Some(DeferredAppInput::HostChoice(reply)) => self.apply_host_choice(reply),
                Some(DeferredAppInput::Raw(_)) => unreachable!("the raw prefix was just drained"),
                None => {
                    self.refresh_browser_projection();
                    return if self.browser.geometry_pending {
                        AppInputDrain::GeometryPending
                    } else {
                        AppInputDrain::Drained
                    };
                }
            }
        }
    }

    fn settle_browser_paste(&mut self) {
        let Some(paste) = self.browser.pending_paste.take() else {
            return;
        };
        let result = self
            .app_root
            .browser_paste_root()
            .ok_or(crate::core::event_router::browser_paste::PasteRefusal::StaleOwner)
            .and_then(|root| {
                self.event_router.route_browser_paste(
                    self.widget_tree,
                    self.interaction_domains,
                    root,
                    paste,
                    self.text_engine,
                    Some(self.transition_layer.animation_context()),
                )
            });
        if let Err(reason) = result {
            tracing::warn!(?reason, "Browser Paste refused");
        }
    }

    fn current_browser_projection(
        &self,
    ) -> Option<(
        NodeId,
        crate::core::event_router::browser_text::BrowserTextProjection,
    )> {
        let session = self.browser.session.as_ref()?;
        let root = self.app_root.browser_paste_root()?;
        let projection =
            session
                .target
                .current_projection(self.widget_tree, self.interaction_domains, root)?;
        Some((root, projection))
    }

    fn publish_browser_projection(
        &mut self,
        projection: crate::core::event_router::browser_text::BrowserTextProjection,
    ) {
        if let Some(session) = self.browser.session.as_mut() {
            #[cfg(target_arch = "wasm32")]
            if let Some(text) = self.browser_text {
                text.project(&projection);
            }
            session.projection = projection;
        }
    }

    fn refresh_browser_projection(&mut self) {
        if self.browser.session.is_none() {
            return;
        }
        if let Some((_, projection)) = self.current_browser_projection() {
            self.publish_browser_projection(projection);
            self.browser.restore_canvas_focus = false;
        } else {
            self.retire_browser_session();
        }
    }

    fn retire_browser_session(&mut self) {
        #[cfg(target_arch = "wasm32")]
        if let Some(text) = self.browser_text {
            let restore_focus = self.browser.restore_canvas_focus && text.has_proxy_focus();
            text.retire();
            if restore_focus {
                text.restore_canvas_focus();
            }
        }
        self.browser.session = None;
        self.browser.geometry_pending |= self.browser.visible_size.take().is_some();
        self.browser.restore_canvas_focus = false;
    }

    fn apply_browser_report(
        &mut self,
        source: BrowserTextSource,
        report: BrowserTextReport,
        fused: &mut Vec<SessionQualifiedInput>,
    ) {
        if !self
            .browser
            .session
            .as_ref()
            .is_some_and(|session| session.owns_source(&source))
        {
            return;
        }
        let Some((root, current)) = self.current_browser_projection() else {
            self.retire_browser_session();
            return;
        };
        let session = self
            .browser
            .session
            .as_mut()
            .expect("qualified editor lease");
        match report {
            BrowserTextReport::Key {
                mut key,
                shortcut_text,
            } => {
                use crate::core::event::{KeyCode, KeyState, KeyboardKeyReservation};
                if let RawInputEvent::Key {
                    key_code,
                    modifiers,
                    state,
                    repeat,
                    reservation,
                    ..
                } = &mut key
                {
                    *reservation = KeyboardKeyReservation::from_observed_key(
                        *key_code,
                        *modifiers,
                        *state == KeyState::Down,
                        *repeat,
                    );
                    self.browser.restore_canvas_focus |=
                        matches!(key_code, KeyCode::Escape | KeyCode::Tab);
                }
                let state = self.interaction_domains.primary_state_mut();
                let gate = EventRouter::relative_ingress_gate(state);
                for raw in std::iter::once(key).chain(shortcut_text) {
                    self.input_fusion.process_raw_with_gesture_sessions(
                        raw,
                        crate::core::event::InteractionDomainId::PRIMARY,
                        &mut state.gesture_registry,
                        self.widget_tree,
                        gate.as_ref(),
                        fused,
                    );
                }
                // The next drain settles these exact events, including the
                // original shortcut's Text half, before any later report.
            }
            BrowserTextReport::Viewport(visible_size) => {
                self.browser.geometry_pending |= self.browser.visible_size != visible_size;
                self.browser.visible_size = visible_size;
                self.event_router
                    .request_browser_caret_reveal(&session.target);
            }
            BrowserTextReport::Blur => {
                if current.composing {
                    self.event_router.route_browser_text(
                        self.widget_tree,
                        self.interaction_domains,
                        root,
                        &session.target,
                        &current,
                        &BrowserTextAction::Composition(crate::core::event::ImeEvent::Cancel),
                        self.text_engine,
                    );
                }
                let state = self.interaction_domains.primary_state_mut();
                state.keyboard_mode = KeyboardAuthorityMode::Navigation;
                self.event_router
                    .notify_capture_leave(self.widget_tree, state, self.text_engine);
                self.retire_browser_session();
            }
            edit => {
                let source_is_current = source.matches_projection(&current);
                session.projection = current;
                let action = match edit {
                    BrowserTextReport::Commit(_) if !source_is_current => {
                        session.end_composition(String::new())
                    }
                    _ if !source_is_current => None,
                    BrowserTextReport::BeforeInput => {
                        session.before_input();
                        None
                    }
                    BrowserTextReport::Input {
                        value,
                        kind,
                        composing,
                        selection,
                    } => session.after_input(&value, &kind, composing, selection),
                    BrowserTextReport::PreEdit(value) => Some(session.update_composition(value)),
                    BrowserTextReport::Commit(value) => session.end_composition(value),
                    BrowserTextReport::Select(anchor, head) => {
                        session.projection.select(anchor, head)
                    }
                    _ => unreachable!("non-edit reports were already handled"),
                };
                if let Some(action) = action
                    && let Some(projection) = self.event_router.route_browser_text(
                        self.widget_tree,
                        self.interaction_domains,
                        root,
                        &session.target,
                        &session.projection,
                        &action,
                        self.text_engine,
                    )
                {
                    session.projection = projection;
                }
            }
        }
    }
}

fn observe_raw_geometry_allocation(
    tree: &mut WidgetTree,
    root: NodeId,
    raw: &RawInputEvent,
    scale: f32,
) {
    if let RawInputEvent::Resize { width, height, .. } = raw {
        tree.observe_geometry_allocation(
            root,
            Constraints::loose(Size::new(*width, *height)),
            scale,
        );
    }
    if let RawInputEvent::ScaleFactorChanged { scale_factor, .. } = raw {
        tree.observe_geometry_scale(root, *scale_factor);
    }
}

impl Drop for SessionInputDelivery<'_> {
    fn drop(&mut self) {
        self.0.finish_delivery(true);
    }
}

fn touch_contact_identity(
    event: &FusedInputEvent,
) -> Option<(WindowId, crate::core::event::PointerId)> {
    match event {
        FusedInputEvent::TouchDown {
            window_id,
            pointer_id,
            ..
        }
        | FusedInputEvent::TouchMove {
            window_id,
            pointer_id,
            ..
        }
        | FusedInputEvent::TouchUp {
            window_id,
            pointer_id,
            ..
        }
        | FusedInputEvent::TouchCancel {
            window_id,
            pointer_id,
            ..
        } => Some((*window_id, *pointer_id)),
        _ => None,
    }
}

#[cfg(any(target_os = "ios", test))]
fn cancel_window_touch_input(
    app: &mut AppRoot,
    tree: &mut WidgetTree,
    router: &mut EventRouter,
    state: &mut crate::core::event::InteractionDomainState,
    fusion: &mut InputFusion,
    window_id: WindowId,
    pending: &mut Vec<crate::core::event::SessionQualifiedInput>,
    deferred: &mut VecDeque<DeferredAppInput>,
) {
    fusion.cancel_touch_contacts_with_gesture_sessions(window_id, Instant::now(), pending);
    let mut pointers = Vec::new();
    pending.retain(|input| {
        if let Some((window, pointer)) = touch_contact_identity(input.event()) {
            if window == window_id {
                pointers.push(pointer);
                input.finish_delivery(true);
                return false;
            }
        }
        true
    });
    pointers.extend(
        state
            .gesture_registry
            .active_pointers()
            .into_iter()
            .filter(|pointer| {
                state.gesture_registry.session_pointer_type(*pointer)
                    == Some(crate::core::event::PointerType::Touch)
            }),
    );
    pointers.sort_unstable_by_key(|pointer| pointer.0);
    pointers.dedup();
    for pointer in pointers {
        router.cancel_pointer_session_with_tree(
            tree,
            pointer,
            crate::core::event::CancellationReason::SystemCancel,
            state,
        );
    }
    deferred.retain(|input| !matches!(
        input,
        DeferredAppInput::Raw(RawInputEvent::Touch { window_id: window, .. })
            if *window == window_id
    ));
    app.modal_dismiss_touch_sequences
        .retain(|(window, _)| *window != window_id);
}

fn prepare_session_input_for_app(
    tree: &mut WidgetTree,
    router: &mut EventRouter,
    state: &mut crate::core::event::InteractionDomainState,
    input: &crate::core::event::SessionQualifiedInput,
) -> bool {
    if !router.prepare_session_input(tree, input, state) {
        return false;
    }
    let pending_focus = router.geometry_pending_focus_reveal();
    geometry_effect_checkpoint(tree, router, state, None, pending_focus);
    router.prepare_session_input(tree, input, state)
}

pub(crate) fn dispatch_session_input_to_app_root(
    app: &mut AppRoot,
    tree: &mut WidgetTree,
    router: &mut EventRouter,
    state: &mut crate::core::event::InteractionDomainState,
    input: &crate::core::event::SessionQualifiedInput,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
) -> bool {
    dispatch_session_input_to_app_root_with_reserved_action(
        app,
        tree,
        router,
        state,
        input,
        text_engine,
        None,
    )
}

struct SessionAppInputDispatch {
    handled: bool,
    captured_key: crate::core::event_router::CapturedAppKeyOutcome,
}

#[cfg(any(target_arch = "wasm32", test))]
impl SessionAppInputDispatch {
    fn blocks_browser_paste(
        &self,
        input: &crate::core::event::SessionQualifiedInput,
        state: &crate::core::event::InteractionDomainState,
    ) -> bool {
        use crate::core::event_router::CapturedAppKeyOutcome;
        if input.registered_global_shortcut().is_some() {
            return true;
        }
        if !self.handled {
            return false;
        }
        match self.captured_key {
            CapturedAppKeyOutcome::WidgetHandled => false,
            // `handled` also seals both-decline against replay. Only the existing
            // exact paired-Text receipt establishes actual App consumption here.
            CapturedAppKeyOutcome::AppFallback => matches!(
                input.event(), FusedInputEvent::KeyDown { time, .. }
                if state.swallow_text_at == Some(*time)
            ),
            // Clipboard reservation intentionally leaves its payload to the editor;
            // it is not an App command taking over the captured paste owner.
            CapturedAppKeyOutcome::NotEligible => !matches!(
                input.event(),
                FusedInputEvent::KeyDown {
                    reservation: Some(crate::core::event::KeyboardKeyReservation::Clipboard),
                    ..
                } | FusedInputEvent::KeyUp {
                    reservation: Some(crate::core::event::KeyboardKeyReservation::Clipboard),
                    ..
                }
            ),
        }
    }
}

impl From<bool> for SessionAppInputDispatch {
    fn from(handled: bool) -> Self {
        Self {
            handled,
            captured_key: crate::core::event_router::CapturedAppKeyOutcome::NotEligible,
        }
    }
}

fn dispatch_session_input_to_app_root_with_reserved_action(
    app: &mut AppRoot,
    tree: &mut WidgetTree,
    router: &mut EventRouter,
    state: &mut crate::core::event::InteractionDomainState,
    input: &crate::core::event::SessionQualifiedInput,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
    reserved_action: Option<&mut dyn FnMut(crate::core::event::KeyboardKeyReservation)>,
) -> bool {
    dispatch_session_input_to_app_root_with_captured_routing(
        app,
        tree,
        router,
        state,
        input,
        text_engine,
        reserved_action,
        None,
        None,
    )
    .handled
}

fn dispatch_session_input_to_app_root_with_captured_routing(
    app: &mut AppRoot,
    tree: &mut WidgetTree,
    router: &mut EventRouter,
    state: &mut crate::core::event::InteractionDomainState,
    input: &crate::core::event::SessionQualifiedInput,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
    reserved_action: Option<&mut dyn FnMut(crate::core::event::KeyboardKeyReservation)>,
    animation: Option<crate::core::animation::AnimationContext<'_>>,
    relative_facts: Option<crate::core::event_router::RelativePointerWindowFacts>,
) -> SessionAppInputDispatch {
    if !prepare_session_input_for_app(tree, router, state, input) {
        return true.into();
    }
    if matches!(input.event(), FusedInputEvent::TouchCancel { .. }) {
        if let Some(identity) = touch_contact_identity(input.event()) {
            app.modal_dismiss_touch_sequences.remove(&identity);
        }
        let input_root = app.active_input_root_node();
        router.route_session_input_event(
            tree,
            input.clone(),
            Some(input_root),
            text_engine,
            None,
            state,
            &mut app.context.registry.binding_registry,
        );
        return true.into();
    }
    if matches!(
        input.event(),
        FusedInputEvent::TouchMove { .. } | FusedInputEvent::TouchUp { .. }
    ) && state.touch_scroll_source().is_some_and(|source| {
        input
            .touch_motion()
            .is_some_and(|motion| motion.press == source.press)
    }) {
        // HAL-396: subsequent samples and final Up belong to the qualified
        // capture. The ordinary router still checks the current input root.
        return false.into();
    }
    if let FusedInputEvent::TextInput { time, .. } = input.event() {
        if state.swallow_text_at.take() == Some(*time) {
            input.finish_delivery(true);
            return true.into();
        }
    }
    use crate::core::event::{
        KeyboardCaptureInterruption, KeyboardCaptureInterruptionReason, KeyboardKeyReservation,
    };
    let physical_owner = EventRouter::physical_keyboard_capture_owner(tree, state);
    if let Some(key) = input.event().key_event() {
        let reservation = match input.event() {
            FusedInputEvent::KeyDown { reservation, .. }
            | FusedInputEvent::KeyUp { reservation, .. } => *reservation,
            _ => None,
        };
        if let Some(reservation) = reservation {
            if reservation == KeyboardKeyReservation::Clipboard && physical_owner.is_some() {
                if let FusedInputEvent::KeyDown { time, .. } = input.event() {
                    state.swallow_text_at = Some(*time);
                }
                return false.into();
            }
            if key.is_down {
                router.interrupt_physical_keyboard_capture(
                    tree,
                    state,
                    KeyboardCaptureInterruption {
                        reason: KeyboardCaptureInterruptionReason::Reserved(reservation),
                        key: Some(key),
                    },
                    text_engine,
                );
                if reservation == KeyboardKeyReservation::Fullscreen {
                    if let FusedInputEvent::KeyDown { time, .. } = input.event() {
                        state.swallow_text_at = Some(*time);
                    }
                }
                if let Some(action) = reserved_action {
                    action(reservation);
                }
            }
            input.finish_delivery(true);
            return true.into();
        }
        if physical_owner.is_some() {
            if key.is_down && key.key_code == crate::core::event::KeyCode::Escape {
                router.interrupt_physical_keyboard_capture(
                    tree,
                    state,
                    KeyboardCaptureInterruption {
                        reason: KeyboardCaptureInterruptionReason::Escape,
                        key: Some(key),
                    },
                    text_engine,
                );
                input.finish_delivery(true);
                return true.into();
            }
            if !key.is_down {
                return false.into();
            }
            let app_reserved = app.reserves_key(&key);
            let registered_global = input.registered_global_shortcut().is_some();
            if !app_reserved && !registered_global {
                return false.into();
            }
            router.interrupt_physical_keyboard_capture(
                tree,
                state,
                KeyboardCaptureInterruption {
                    reason: KeyboardCaptureInterruptionReason::AppConsumed,
                    key: Some(key),
                },
                text_engine,
            );
            if registered_global {
                if let FusedInputEvent::KeyDown { time, .. } = input.event() {
                    state.swallow_text_at = Some(*time);
                }
                if !app_reserved {
                    input.finish_delivery(true);
                    return true.into();
                }
            }
        }
    } else if physical_owner.is_some() && matches!(input.event(), FusedInputEvent::TextInput { .. })
    {
        return false.into();
    }
    if matches!(
        input.event(),
        FusedInputEvent::KeyDown {
            key_code: crate::core::event::KeyCode::Escape,
            ..
        }
    ) {
        let active_capture = state.keyboard_mode
            == crate::core::event::KeyboardAuthorityMode::Capture
            && app.active_modal_input_root_node().is_none_or(|modal_root| {
                state
                    .focus_manager
                    .focused()
                    .is_some_and(|owner| tree.is_descendant_of_node(owner, modal_root))
            });
        let action = if active_capture {
            Some(crate::runtime::actions::ActionId::RELEASE_CAPTURE)
        } else if app.overlay_root.is_empty() {
            Some(crate::runtime::actions::ActionId::EXIT_SCOPE)
        } else {
            None
        };
        let structural = action.is_some_and(|action| {
            router.handle_engine_action(
                tree,
                action,
                Some(app.active_input_root_node()),
                state,
                text_engine,
                None,
            )
        });
        if !structural {
            app.handle_fused_input_modal_first(input.event(), tree);
        }
        // Escape has completed its structural and Screen/App path. Do not
        // consult the widget again or deliver a second synthesized key.
        if let FusedInputEvent::KeyDown { time, .. } = input.event() {
            state.swallow_text_at = Some(*time);
        }
        prepare_session_input_for_app(tree, router, state, input);
        input.finish_delivery(true);
        return true.into();
    }
    // HAL328 §20: Capture-modified engine dispatch otherwise returns false;
    // the existing router still settles availability and every input phase.
    // Reservations, physical capture and modal/overlay routes above retain
    // their original precedence. Only this exact normal target is deferred.
    if app.modals.is_empty() && app.overlay_root.is_empty() {
        let root = app.active_input_root_node();
        if let Some(target) =
            crate::core::event_router::CapturedAppKeyTarget::qualify(tree, state, input, root)
        {
            let outcome = router.route_session_input_event_for_app(
                tree,
                input.clone(),
                root,
                text_engine,
                animation,
                state,
                &mut app.context.registry.binding_registry,
                &target,
                relative_facts,
            );
            finish_captured_app_key(
                app,
                tree,
                router,
                state,
                input,
                text_engine,
                &target,
                outcome,
            );
            // Both-decline and stale qualification drop here, never replay.
            return SessionAppInputDispatch {
                handled: true,
                captured_key: outcome,
            };
        }
    }
    let consumed = app.handle_fused_input_modal_first(input.event(), tree);
    let current = prepare_session_input_for_app(tree, router, state, input);
    if consumed || !current {
        input.finish_delivery(true);
    }
    (consumed || !current).into()
}

fn finish_captured_app_key(
    app: &mut AppRoot,
    tree: &mut WidgetTree,
    router: &mut EventRouter,
    state: &mut crate::core::event::InteractionDomainState,
    input: &crate::core::event::SessionQualifiedInput,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
    target: &crate::core::event_router::CapturedAppKeyTarget,
    outcome: crate::core::event_router::CapturedAppKeyOutcome,
) {
    use crate::core::event_router::CapturedAppKeyOutcome;
    if outcome != CapturedAppKeyOutcome::AppFallback
        || !app.modals.is_empty()
        || !app.overlay_root.is_empty()
        || !target.is_current(tree, state, input.event(), app.active_input_root_node())
    {
        return;
    }
    // The original widget dispatch and all tree/widget borrows have ended.
    let consumed = app.handle_fused_input_modal_first(input.event(), tree);
    if consumed {
        if let FusedInputEvent::KeyDown { time, .. } = input.event() {
            state.swallow_text_at = Some(*time);
        }
    }
    let current = prepare_session_input_for_app(tree, router, state, input);
    input.finish_delivery(consumed || !current);
}

pub(crate) fn settle_ui_scale_for_frame(
    context: &mut AppContext,
    tree: &mut WidgetTree,
    router: &mut EventRouter,
    state: &mut crate::core::event::InteractionDomainState,
    fusion: &mut InputFusion,
    root: NodeId,
    current_shaping_scale: f32,
    targets: &[(crate::compositor::SurfaceId, f32, (u32, u32))],
    refresh_metrics: bool,
) -> Result<Option<Vec<(crate::compositor::SurfaceId, f32, RectF)>>, UiScaleRejection> {
    let pending = context.ui_scale.pending();
    if pending.is_none() && !refresh_metrics {
        return Ok(None);
    }
    let requested = pending.unwrap_or_else(|| context.ui_scale.admitted());
    let mut prepared = Vec::with_capacity(targets.len());
    for &(surface, density, (width, height)) in targets {
        let metrics = crate::utils::coords::effective_scale_factor(density, requested.get())
            .and_then(|scale| {
                if width == 0 || height == 0 {
                    Ok((scale, RectF::new(0.0, 0.0, 0.0, 0.0)))
                } else {
                    crate::utils::coords::checked_logical_viewport(width, height, scale)
                        .map(|viewport| (scale, viewport))
                }
            });
        let Ok((scale, viewport)) = metrics else {
            let reason = UiScaleRejection::InvalidTargetMetrics { surface };
            if pending.is_none() {
                return Err(reason);
            }
            context.ui_scale.reject_pending(reason);
            return Ok(None);
        };
        prepared.push((surface, scale, viewport));
    }
    // The caller has routed the complete old normalized batch and Screen actions.
    router.cancel_active_relative_with_tree(
        tree,
        state,
        RelativePointerCancellationReason::NormalizationChanged,
        None,
    );
    fusion.discard_pending_relative_pointer();
    if let Some((_, scale, viewport)) = prepared.first() {
        let constraints = Constraints::loose(Size::new(viewport.width, viewport.height));
        tree.observe_geometry_allocation(root, constraints, *scale);
        router.retire_invalid_absolute_geometry(tree, state);
        if *scale != current_shaping_scale {
            // Layout's root and child caches can both still have equal constraints.
            tree.mark_subtree_dirty(root);
        } else if tree
            .node(root)
            .is_some_and(|node| node.last_constraints != Some(constraints))
        {
            tree.mark_layout_dirty(root);
        }
    }
    context.ui_scale.admit_pending();
    Ok(Some(prepared))
}

fn geometry_effect_checkpoint(
    tree: &mut WidgetTree,
    router: &mut EventRouter,
    state: &mut crate::core::event::InteractionDomainState,
    transitions: Option<(&ActiveLayoutTransitions, &TransitionLayer)>,
    pending_focus: Option<TreeWidgetId>,
) {
    router.retire_stale_touch_scroll(tree, state);
    let watches = state.gesture_registry.geometry_watches();
    if watches.is_empty() {
        return;
    }
    let mut effects = std::collections::HashSet::new();
    for (_, _, watch) in &watches {
        for (id, _) in &watch.path {
            if let Some(node) = tree.node(*id) {
                if let Some(scroll) = node.widget.as_any().downcast_ref::<ScrollArea>() {
                    if scroll.has_geometry_scroll_effect()
                        || tree
                            .node(scroll.content())
                            .is_some_and(|content| content.widget.has_requested_scroll())
                    {
                        effects.insert(*id);
                    }
                }
            }
        }
    }
    if let Some((transitions, layer)) = transitions {
        for (owner, transition) in transitions.iter() {
            if !layer.timeline().is_active(transition.handle) {
                continue;
            }
            if let Some(id) = tree.find_node_by_widget_id(*owner) {
                effects.insert(id);
            }
        }
    }
    if let Some(focus) = pending_focus.and_then(|owner| tree.find_node_by_widget_id(owner)) {
        let mut current = tree.parent(focus);
        while let Some(id) = current {
            let Some(node) = tree.node(id) else { break };
            if let Some(scroll) = node.widget.as_any().downcast_ref::<ScrollArea>() {
                let in_drag = node.widget.scroll_container().is_some_and(|container| {
                    container.input_mode() == crate::core::scroll_container::ScrollInputMode::Drag
                });
                if !in_drag && !scroll.is_anchor_dirty() {
                    if let (Some(rect), Some(origin)) = (
                        tree.get_absolute_paint_rect(focus),
                        tree.get_absolute_paint_rect(id),
                    ) {
                        let relative = RectF::new(
                            rect.x - origin.x,
                            rect.y - origin.y,
                            rect.width,
                            rect.height,
                        );
                        if scroll.reveal_would_change_geometry(
                            relative,
                            crate::core::event::ScrollAlign::Nearest,
                        ) {
                            effects.insert(id);
                        }
                    }
                }
                break;
            }
            current = node.parent;
        }
    }
    for id in effects {
        tree.record_geometry_origin(id);
    }
    router.retire_invalid_absolute_geometry(tree, state);
}

/// Consume one frame already begun by EngineTicker, including opted-in gesture
/// retirement after the normal Update and before Layout. This does not begin a frame.
#[allow(clippy::too_many_arguments)]
pub fn build_scene_with_gesture_sessions(
    widget_tree: &mut WidgetTree,
    root: NodeId,
    constraints: Constraints,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
    icon_registry: &crate::core::icon::IconRegistry,
    frame_time_ms: u64,
    frame_dt: f32,
    transition_layer: &mut TransitionLayer,
    active_layout_transitions: &mut ActiveLayoutTransitions,
    pending_focus_reveal: Option<TreeWidgetId>,
    scale_factor: f32,
    signals: Option<&mut SignalStore>,
    tooltip_triggers: &mut Vec<crate::model::tooltip::TooltipTrigger>,
    tooltip_render: Option<&TooltipRenderState>,
    domains: &mut InteractionDomains,
    window: WindowId,
    router: &mut EventRouter,
    fusion: &mut InputFusion,
) -> SceneGraph {
    let mut retained_cache = RetainedSceneCache::default();
    let mut recycled_scene = None;
    let mut bindings = CustomRenderPresentationBindings::default();
    build_scene_reusing(
        widget_tree,
        root,
        constraints,
        theme,
        text_engine,
        icon_registry,
        frame_time_ms,
        frame_dt,
        transition_layer,
        active_layout_transitions,
        pending_focus_reveal,
        scale_factor,
        None,
        &mut bindings,
        signals,
        None,
        false,
        tooltip_triggers,
        TooltipSceneInput::Explicit(tooltip_render),
        None,
        KeyboardAuthorityMode::Navigation,
        None,
        true,
        &mut recycled_scene,
        &mut retained_cache,
        Some(GestureSceneAccess {
            domains,
            window,
            router,
            fusion,
        }),
        false,
    )
    .scene
    .expect("fresh build_scene_with_gesture_sessions must produce a scene")
}

#[allow(clippy::too_many_arguments)]
fn build_scene_reusing(
    widget_tree: &mut WidgetTree,
    root: NodeId,
    constraints: Constraints,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
    icon_registry: &crate::core::icon::IconRegistry,
    frame_time_ms: u64,
    frame_dt: f32,
    transition_layer: &mut TransitionLayer,
    active_layout_transitions: &mut ActiveLayoutTransitions,
    pending_focus_reveal: Option<TreeWidgetId>,
    scale_factor: f32,
    custom_render_target: Option<CustomRenderTargetSnapshot>,
    custom_render_presentation_bindings: &mut CustomRenderPresentationBindings,
    signals: Option<&mut SignalStore>,
    active_drag: Option<&crate::core::drag_drop::DragSession>,
    any_pointer_captured: bool,
    tooltip_triggers: &mut Vec<crate::model::tooltip::TooltipTrigger>,
    tooltip_render: TooltipSceneInput<'_>,
    focused_widget: Option<TreeWidgetId>,
    keyboard_mode: crate::core::event::KeyboardAuthorityMode,
    appearance_source: Option<(&InteractionDomains, WindowId)>,
    force_scene: bool,
    recycled_scene: &mut Option<RecycledSceneStorage>,
    retained_cache: &mut RetainedSceneCache,
    gesture_source: Option<GestureSceneAccess<'_>>,
    debug_outlines: bool,
) -> SceneBuildOutcome {
    match prepare_scene_paint(
        widget_tree,
        root,
        constraints,
        theme,
        text_engine,
        frame_time_ms,
        frame_dt,
        transition_layer,
        active_layout_transitions,
        pending_focus_reveal,
        scale_factor,
        custom_render_target,
        custom_render_presentation_bindings,
        signals,
        active_drag,
        any_pointer_captured,
        focused_widget,
        keyboard_mode,
        appearance_source,
        force_scene,
        retained_cache,
        gesture_source,
        None,
        debug_outlines,
    ) {
        SceneBuildContinuation::Deferred(outcome) => outcome,
        SceneBuildContinuation::Paint(continuation) => resume_scene_paint(
            continuation,
            widget_tree,
            theme,
            text_engine,
            icon_registry,
            transition_layer,
            tooltip_triggers,
            tooltip_render,
            recycled_scene,
            retained_cache,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn build_canonical_scene_reusing(
    widget_tree: &mut WidgetTree,
    root: NodeId,
    constraints: Constraints,
    theme: &Theme,
    renderer: &mut WgpuRenderer,
    icon_registry: &crate::core::icon::IconRegistry,
    frame_time_ms: u64,
    frame_dt: f32,
    transition_layer: &mut TransitionLayer,
    active_layout_transitions: &mut ActiveLayoutTransitions,
    pending_focus_reveal: Option<TreeWidgetId>,
    scale_factor: f32,
    custom_render_target: Option<CustomRenderTargetSnapshot>,
    custom_render_presentation_bindings: &mut CustomRenderPresentationBindings,
    signals: Option<&mut SignalStore>,
    active_drag: Option<&crate::core::drag_drop::DragSession>,
    any_pointer_captured: bool,
    tooltip_triggers: &mut Vec<crate::model::tooltip::TooltipTrigger>,
    tooltip_render: TooltipSceneInput<'_>,
    focused_widget: Option<TreeWidgetId>,
    keyboard_mode: KeyboardAuthorityMode,
    appearance_source: Option<(&InteractionDomains, WindowId)>,
    force_scene: bool,
    recycled_scene: &mut Option<RecycledSceneStorage>,
    retained_cache: &mut RetainedSceneCache,
    gesture_source: Option<GestureSceneAccess<'_>>,
    pre_paint: Option<CanonicalPrePaintHook>,
    flat_viewport3d: FlatViewport3DFrameTransfer<'_>,
    debug_outlines: bool,
) -> SceneBuildOutcome {
    let continuation = prepare_scene_paint(
        widget_tree,
        root,
        constraints,
        theme,
        renderer.text_engine_mut(),
        frame_time_ms,
        frame_dt,
        transition_layer,
        active_layout_transitions,
        pending_focus_reveal,
        scale_factor,
        custom_render_target,
        custom_render_presentation_bindings,
        signals,
        active_drag,
        any_pointer_captured,
        focused_widget,
        keyboard_mode,
        appearance_source,
        force_scene,
        retained_cache,
        gesture_source,
        flat_viewport3d,
        debug_outlines,
    );
    match continuation {
        SceneBuildContinuation::Deferred(outcome) => outcome,
        SceneBuildContinuation::Paint(continuation) => {
            // Segment 1 returned owned data, so the text-engine borrow has ended.
            if let Some(prepare_resources) = pre_paint {
                let current = retained_cache.current_sdf_frame_inputs(widget_tree);
                let eligible = retained_cache.active_sdf_size_replacement_keys(&current);
                retained_cache.cancel_obsolete_sdf_composition(widget_tree, &eligible);
                prepare_resources(renderer, widget_tree, retained_cache);
                if let Some(staging) = retained_cache.sdf_material_staging.as_mut() {
                    staging
                        .admit_active_size_replacements_before_paint(renderer, &current, &eligible);
                    if current.iter().any(|input| {
                        staging.active_size_replacement_pending(renderer, input, &eligible)
                    }) {
                        return SceneBuildOutcome {
                            scene: None,
                            visual_changed: false,
                            needs_next_frame: false,
                            material_pending: true,
                            plot_evidence: continuation.plot_evidence,
                        };
                    }
                }
                retained_cache.commit_sdf_materials_before_paint(renderer, widget_tree);
                if !continuation.plot_evidence.iter().any(|plot| plot.pending_surface().is_some()) {
                    retained_cache.prepare_sdf_paint_inputs(widget_tree);
                }
            }
            resume_scene_paint(
                continuation,
                widget_tree,
                theme,
                renderer.text_engine_mut(),
                icon_registry,
                transition_layer,
                tooltip_triggers,
                tooltip_render,
                recycled_scene,
                retained_cache,
            )
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn prepare_scene_paint(
    widget_tree: &mut WidgetTree,
    root: NodeId,
    constraints: Constraints,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
    frame_time_ms: u64,
    frame_dt: f32,
    transition_layer: &mut TransitionLayer,
    active_layout_transitions: &mut ActiveLayoutTransitions,
    pending_focus_reveal: Option<TreeWidgetId>,
    scale_factor: f32,
    custom_render_target: Option<CustomRenderTargetSnapshot>,
    custom_render_presentation_bindings: &mut CustomRenderPresentationBindings,
    signals: Option<&mut SignalStore>,
    active_drag: Option<&crate::core::drag_drop::DragSession>,
    any_pointer_captured: bool,
    focused_widget: Option<TreeWidgetId>,
    keyboard_mode: KeyboardAuthorityMode,
    appearance_source: Option<(&InteractionDomains, WindowId)>,
    force_scene: bool,
    retained_cache: &mut RetainedSceneCache,
    mut gesture_source: Option<GestureSceneAccess<'_>>,
    flat_viewport3d: FlatViewport3DFrameTransfer<'_>,
    debug_outlines: bool,
) -> SceneBuildContinuation {
    if widget_tree.has_pending_widget_availability() {
        return SceneBuildContinuation::Deferred(SceneBuildOutcome {
            scene: None,
            visual_changed: false,
            needs_next_frame: true,
            material_pending: false,
            plot_evidence: Vec::new(),
        });
    }
    // INV-354-OUTLINE-DELTA: invalidate changed presentation before Layout/Paint.
    // The cache records only the last consumed immutable frame value.
    if retained_cache
        .context_key
        .is_some_and(|previous| previous.debug_outlines != debug_outlines)
    {
        widget_tree.mark_subtree_paint_dirty(root);
    }
    widget_tree.observe_geometry_allocation(root, constraints, scale_factor);
    if let Some(access) = gesture_source.as_mut() {
        if let Some(state) = access.domains.resolve_window_mut(access.window) {
            geometry_effect_checkpoint(
                widget_tree,
                access.router,
                state,
                Some((&*active_layout_transitions, &*transition_layer)),
                pending_focus_reveal,
            );
        }
    } else {
        assert!(
            widget_tree.geometry_protected_owners.is_empty(),
            "INV-ABSOLUTE-GEOMETRY-QUALIFIED-SCENE-HOST"
        );
    }
    if widget_tree.has_pending_widget_availability() {
        return SceneBuildContinuation::Deferred(SceneBuildOutcome {
            scene: None,
            visual_changed: false,
            needs_next_frame: true,
            material_pending: false,
            plot_evidence: Vec::new(),
        });
    }
    let mut appearance = gesture_source
        .as_ref()
        .and_then(|access| {
            FrameworkAppearanceSnapshot::capture(access.domains, access.window, widget_tree)
        })
        .or_else(|| {
            appearance_source.and_then(|(domains, window)| {
                FrameworkAppearanceSnapshot::capture(domains, window, widget_tree)
            })
        });
    let mut any_pointer_captured = any_pointer_captured;
    publish_framework_appearance(widget_tree, retained_cache, appearance.as_ref());
    let (focused_widget, keyboard_mode) = match (appearance_source, appearance.as_ref()) {
        (_, Some(snapshot)) => (snapshot.active_focused_owner(), snapshot.keyboard_mode()),
        (Some(_), None) => (None, KeyboardAuthorityMode::Navigation),
        (None, None) => (focused_widget, keyboard_mode),
    };
    #[cfg(test)]
    custom_render_presentation_bindings.reset_for_test();
    // =========================================================================
    // SPEC-HAL-131A/C ENGINE LAW: Frame Pipeline Ordering
    // =========================================================================
    // The following sequence is a STABLE INVARIANT. Reordering is forbidden
    // (except for pre-layout sync which is a targeted fix for virtualization).
    //
    //   0a. pre_layout_sync_scroll_to_lists()      — sync scroll offset to List widgets BEFORE layout
    //   1. layout_tree()                           — compute widget geometry
    //   2. post_layout_populate_input_projections()— build input projection snapshots
    //   3. post_layout_resolve_scroll_anchors()    — resolve scroll anchors
    //   4. post_layout_reveal_focused_widget()     — scroll focused widget into view (non-List)
    //   5. post_layout_sync_scroll_to_lists()      — sync scroll offset to List widgets (for anchor changes)
    //   6. paint_tree()                            — build scene graph
    //
    // PRE-LAYOUT INTENT RESOLUTION (step 0a): Resolves ScrollIntents from keyboard
    // navigation to ScrollArea offsets BEFORE pre_layout_sync runs. This ensures
    // Lists see the correct scroll offset for virtualization.
    //
    // PRE-LAYOUT SYNC (step 0b): Ensures List.visible_range matches current scroll_y
    // BEFORE layout runs. This prevents the "1-frame lag" where children are
    // positioned at old visible_range, then scroll transform moves them off-screen.
    //
    // POST-LAYOUT SYNC (step 4): Catches scroll changes from anchor resolution.
    // If anchor resolution changed scroll_y, Lists get updated for next frame.
    //
    // Anchor resolution MUST occur between layout and paint:
    // - Anchors depend on layout results (content extent, item positions)
    // - Paint depends on resolved scroll offset (no anchor access in paint)
    //
    // Input projection MUST occur after layout but before paint:
    // - INV-PROJECTION-SNAPSHOT-1: Computed during layout phase, read-only after
    // - INV-INPUT-PROJECTION-1: Input queries projection snapshot, not realized tree
    //
    // INV-ANCHOR-RESOLVE-1: Anchor resolved before layout callback fires
    // INV-ANCHOR-RESOLVE-2: Paint consumes resolved logical_offset only
    // =========================================================================

    // 0a. Pre-layout scroll→List sync (ensures visible_range matches scroll_y BEFORE layout)
    pre_layout_sync_scroll_to_lists(widget_tree);

    // 0c. Per-frame widget update (time-based state changes like auto-scroll)
    // SPEC-HAL-146: Update phase is the only legal time for visual state mutations.
    let mut presentation = retained_cache.presentation.take();
    if presentation.is_none() && widget_tree.presentation_inbox.is_some() {
        presentation = Some(Box::new(PresentationRuntime::default()));
    }
    {
        let _update_authority = UpdateAuthorityGuard::enter();
        if let Err(error) = active_layout_transitions.retire_stale_mounted(widget_tree, root, transition_layer) {
            tracing::debug!(?error, "HAL078 mounted retirement refused unqualified evidence");
        }
        pre_layout_update_widgets_with_geometry(
            widget_tree,
            root,
            frame_dt,
            transition_layer,
            theme,
            appearance.as_ref(),
            flat_viewport3d,
            Some(active_layout_transitions),
            scale_factor,
        );
        if let Some(access) = gesture_source.as_mut() {
            if let Some(state) = access.domains.resolve_window_mut(access.window) {
                geometry_effect_checkpoint(
                    widget_tree,
                    access.router,
                    state,
                    Some((&*active_layout_transitions, &*transition_layer)),
                    pending_focus_reveal,
                );
                let gate = EventRouter::relative_ingress_gate(state);
                access.fusion.reconcile_relative_ingress(gate.as_ref());
                any_pointer_captured = state.pointer_capture_manager.is_any_captured();
            }
            if widget_tree.has_pending_widget_availability() {
                retained_cache.qualified_sdf_requests = None;
                if let Some(runtime) = &mut presentation {
                    runtime.expire_frame();
                }
                retained_cache.presentation = presentation;
                return SceneBuildContinuation::Deferred(SceneBuildOutcome {
                    scene: None,
                    visual_changed: false,
                    needs_next_frame: true,
                    material_pending: false,
                    plot_evidence: Vec::new(),
                });
            }
            appearance =
                FrameworkAppearanceSnapshot::capture(access.domains, access.window, widget_tree);
            for owner in access.router.take_geometry_capture_changes(widget_tree) {
                if let (Some(snapshot), Some(node_id)) = (
                    appearance.as_ref(),
                    widget_tree.find_node_by_widget_id(owner),
                ) {
                    if let Some(node) = widget_tree.node_mut(node_id) {
                        if node.widget.absolute_drag_geometry_dependency().is_some() {
                            node.widget.settle_absolute_drag_geometry_appearance(
                                snapshot.for_owner(owner),
                            );
                        }
                    }
                    widget_tree.mark_paint_dirty(node_id);
                }
            }
            publish_framework_appearance(widget_tree, retained_cache, appearance.as_ref());
        }
        if let Some(runtime) = &mut presentation {
            let window_active = widget_tree
                .presentation_inbox
                .as_ref()
                .is_some_and(|inbox| {
                    appearance.as_ref().is_some_and(|snapshot| {
                        let facts = snapshot.for_owner(inbox.configuration.owner);
                        facts.window_active && facts.interaction_domain_active
                    })
                });
            runtime.update(
                widget_tree,
                transition_layer,
                active_layout_transitions,
                frame_time_ms,
                !any_pointer_captured
                    && window_active
                    && !widget_tree.has_blocking_overlay_hit_region(),
            );
        }
    }
    let active_drag = gesture_source
        .as_ref()
        .and_then(|access| {
            access
                .domains
                .state(access.domains.domain_for_window(access.window)?)?
                .drag_drop
                .session()
        })
        .or(active_drag)
        .map(RetainedDragState::capture);
    // SPEC-HAL-021: Mark layout phase started (debug invariant ANIM-INV-4).
    // After this point, Timeline must not be mutated until paint completes.
    #[cfg(debug_assertions)]
    crate::core::animation::debug_mark_layout_started();

    // SPEC-HAL-141: Enter layout authority scope.
    // All rect mutations must happen within this scope.
    let _layout_authority = LayoutAuthorityGuard::enter();

    // 1. Layout (with profiling)
    let layout_start = web_time::Instant::now();
    #[cfg(debug_assertions)]
    let hal_pass_probe_enabled = hal_pass_probe::is_enabled();
    #[cfg(debug_assertions)]
    if hal_pass_probe_enabled {
        hal_pass_probe::reset();
    }
    layout_tree(widget_tree, root, constraints, theme, text_engine, signals);
    widget_tree.complete_geometry_allocation();
    // SPEC-HAL-366: Publish first-tight retained X before input/paint projections.
    widget_tree.sync_linked_horizontal_scroll_projections();
    resize_profiler::add_layout_time_us(layout_start.elapsed().as_micros() as u64);
    #[cfg(debug_assertions)]
    if hal_pass_probe_enabled {
        let hal_layout_us = layout_start.elapsed().as_micros() as u64;
        if hal_layout_us > 8_000 {
            hal_pass_probe::dump(hal_layout_us);
        }
    }
    // HAL_DUMP_LAYOUT / HAL_ASSERT_CONTAINMENT: Post-layout analysis
    dump_layout_snapshot(widget_tree, root);
    assert_containment(widget_tree, root);
    // 2. Post-layout input projection population (SPEC-HAL-131C)
    post_layout_populate_input_projections(widget_tree);

    // 3. Post-layout anchor resolution (SPEC-HAL-131A Stage 14)
    post_layout_resolve_scroll_anchors(widget_tree);

    // 4. Post-layout focus reveal (scroll focused widget into view)
    if let Some(focus_id) = pending_focus_reveal {
        post_layout_reveal_focused_widget(widget_tree, focus_id);
    }

    // 5. Post-layout scroll→List sync (SPEC-HAL-134)
    let post_layout_scroll_sync = post_layout_sync_scroll_to_lists(widget_tree);
    if let Some(access) = gesture_source.as_ref() {
        if let Some(state) = access.domains.state(
            access
                .domains
                .domain_for_window(access.window)
                .expect("registered geometry scene window"),
        ) {
            for (_, _, watch) in state.gesture_registry.geometry_watches() {
                assert!(
                    widget_tree.absolute_drag_geometry_is_current(&watch),
                    "INV-ABSOLUTE-GEOMETRY-COMPLETE-DOMAIN: unadmitted basis change after retirement checkpoint"
                );
            }
        }
    }
    // SPEC-HAL-141: Exit layout authority scope before transition/paint.
    // Only layout phase may mutate rects via set_rect.
    drop(_layout_authority);

    // SPEC-HAL-021: Mark layout phase ended (debug invariant ANIM-INV-4).
    // Timeline can now be mutated again — transition binding may start animations.
    // Moved here from after paint: layout is done when LayoutAuthority drops.
    // Transition binding (below) legally starts animations post-layout.
    #[cfg(debug_assertions)]
    crate::core::animation::debug_mark_layout_ended();

    if post_layout_scroll_sync.layout_deferred || widget_tree.has_pending_widget_availability() {
        retained_cache.qualified_sdf_requests = None;
        if let Some(runtime) = &mut presentation {
            runtime.expire_frame();
        }
        retained_cache.presentation = presentation;
        return SceneBuildContinuation::Deferred(SceneBuildOutcome {
            scene: None,
            visual_changed: false,
            needs_next_frame: true,
            material_pending: false,
            plot_evidence: Vec::new(),
        });
    }

    if !widget_tree.complete_layout_transition_layout(root) {
        tracing::debug!("HAL078 final layout could not authenticate complete geometry history");
    }

    // =========================================================================
    // SPEC-HAL-078 FIX: Candidate Collection/Binding (AFTER layout)
    // =========================================================================
    // Candidates are now collected AFTER layout so `to_rect` equals authoritative
    // post-layout geometry. This fixes the stale `to_rect` bug.
    //
    // Frame order: Layout → Collect → Bind → Interpolate → Paint
    //
    // SPEC-HAL-145 / SPEC-HAL-078A DIRECT-MANIPULATION GATE: When any pointer
    // is captured, the user is direct-manipulating (SplitPane drag, scrollbar
    // drag, slider drag, text selection drag, etc.). Layout transitions exist
    // to smooth NON-user-driven layout changes (window resize, theme switch,
    // screen transition, panel toggle). Binding transitions during direct
    // manipulation introduces a 300ms-eased lag between input and visual
    // response. Skip the entire binding block; in-flight transitions from
    // earlier frames continue under their existing handles.
    // =========================================================================
    if !any_pointer_captured {
        // FIX 2: Compute conflict flags for CONFLICT-1 enforcement
        // This determines which widgets are inside scroll containers, virtualized, etc.
        let mut conflict_flags = std::collections::HashMap::new();
        widget_tree.compute_conflict_flags(&mut conflict_flags);

        // Collect candidates (compares current frame vs previous frame geometry)
        let mut layout_transition_candidates = Vec::new();
        widget_tree.collect_layout_transition_candidates(&mut layout_transition_candidates);

        // Build authorization context
        let auth_ctx = AuthorizationContext::minimal(widget_tree.layout_transition_store());

        // Unified resolver: authorization → CONFLICT-1 → Stage 1 (hierarchy) → Stage 2 (spatial)
        #[cfg(debug_assertions)]
        let resolved_candidates = resolve_layout_transition_candidates(
            layout_transition_candidates,
            &auth_ctx,
            widget_tree,
            &conflict_flags,
            current_layout_epoch(),
        );
        #[cfg(not(debug_assertions))]
        let resolved_candidates = resolve_layout_transition_candidates(
            layout_transition_candidates,
            &auth_ctx,
            widget_tree,
            &conflict_flags,
        );

        // FIX 3: Reflow safety gate - filter out candidates whose widgets have dirty_layout
        // SPEC-HAL-145/146: If a widget participated in reflow, don't bind transition.
        // dirty_layout == true after layout means widget was skipped or has stale geometry.
        let safe_candidates: Vec<_> = resolved_candidates
            .candidates()
            .iter()
            .filter(|c| {
                if presentation
                    .as_ref()
                    .is_some_and(|runtime| runtime.claimed.contains(&c.id))
                {
                    return false;
                }
                if let Some(node_id) = widget_tree.find_by_id(c.id) {
                    if let Some(node) = widget_tree.node(node_id) {
                        // Only bind if dirty_layout is false (widget was properly laid out)
                        return !node.dirty_layout;
                    }
                }
                false // Unknown widget - don't bind
            })
            .copied()
            .collect();

        // Bind candidates to TransitionLayer (creates real animations)
        if let Err(error) =
            active_layout_transitions.bind_candidates_mounted(&safe_candidates, transition_layer, widget_tree)
        {
            tracing::error!(
                %error,
                "layout transition admission rejected; authoritative layout remains active"
            );
        }
    }
    // =========================================================================
    // SPEC-HAL-145: Transition Interpolation Phase
    // =========================================================================
    // Pre-compute interpolated visual rects for all active layout transitions.
    // This phase runs AFTER layout and BEFORE paint, under TransitionAuthority.
    //
    // Frame order: Layout → Transition → Paint
    // - Layout: set_rect under LayoutAuthority (done above)
    // - Transition: lerp_rect under TransitionAuthority (this phase)
    // - Paint: read pre-computed rects, no authority (below)
    //
    // INV-AUTH-MUTUAL-EXCLUSIVE: Layout and Transition are mutually exclusive.
    // INV-TRANSITION-NO-RECT-ASSIGN: Transition MUST NOT call set_rect.
    // INV-TRANSITION-INTERPOLATE-ONLY: Transition may only lerp between snapshots.
    // =========================================================================
    let interpolated_rects = {
        let _transition_authority = TransitionAuthorityGuard::enter();
        compute_current_layout_interpolated_visual_rects(
            active_layout_transitions, transition_layer.timeline(), widget_tree,
        )
        // TransitionAuthorityGuard drops here - before paint begins
    };
    retained_cache.qualify_sdf_requests_after_layout(widget_tree, root, custom_render_target);
    widget_tree.prepare_cell_edges(root, appearance.as_ref());
    let custom_render_outcome = custom_render_target
        .map_or_else(
            || Ok(Default::default()),
            |target| {
                widget_tree
                    .prepare_custom_render_participants(target, custom_render_presentation_bindings)
            },
        )
        .unwrap_or_else(|error| panic!("SPEC-HAL-266A: custom render preparation failed: {error}"));
    // Keep presentation cache-owned across the yield, including cancellation.
    retained_cache.presentation = presentation;
    SceneBuildContinuation::Paint(ScenePaintContinuation {
        tree_lifetime: widget_tree.snapshot_tree_lifetime(),
        root,
        root_owner: widget_tree.node(root).map(|node| node.id),
        frame_time_ms,
        scale_factor,
        custom_render_target,
        appearance,
        focused_widget,
        keyboard_mode,
        active_drag,
        interpolated_rects,
        front_publication_changed: custom_render_outcome.front_publication_changed,
        plot_evidence: custom_render_outcome.plot_evidence,
        force_scene,
        debug_outlines,
    })
}

#[allow(clippy::too_many_arguments)]
fn resume_scene_paint(
    continuation: ScenePaintContinuation,
    widget_tree: &mut WidgetTree,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
    icon_registry: &crate::core::icon::IconRegistry,
    transition_layer: &TransitionLayer,
    tooltip_triggers: &mut Vec<crate::model::tooltip::TooltipTrigger>,
    tooltip_render: TooltipSceneInput<'_>,
    recycled_scene: &mut Option<RecycledSceneStorage>,
    retained_cache: &mut RetainedSceneCache,
) -> SceneBuildOutcome {
    let ScenePaintContinuation {
        tree_lifetime,
        root,
        root_owner,
        frame_time_ms,
        scale_factor,
        custom_render_target,
        appearance,
        focused_widget,
        keyboard_mode,
        debug_outlines,
        active_drag,
        interpolated_rects,
        front_publication_changed,
        plot_evidence,
        force_scene,
    } = continuation;
    assert_eq!(
        widget_tree.snapshot_tree_lifetime(),
        tree_lifetime,
        "scene continuation changed tree"
    );
    assert_eq!(
        widget_tree.node(root).map(|node| node.id),
        root_owner,
        "scene continuation changed root"
    );
    if plot_evidence.iter().any(|plot| plot.pending_surface().is_some()) {
        return SceneBuildOutcome {
            scene: None,
            visual_changed: false,
            needs_next_frame: false,
            material_pending: false,
            plot_evidence,
        };
    }
    let mut presentation = retained_cache.presentation.take();
    // 6. Build scene
    // SPEC-HAL-145: Paint uses pre-computed interpolated rects, no rect authority active.
    // SPEC-HAL-146: Paint phase authority permits visual state mutations (animation reads, caret blink).
    // INV-PAINT-NO-RECT-MUTATE: Paint phase may not mutate rects under any authority.
    let paint_outcome = {
        let _paint_authority = PaintAuthorityGuard::enter();
        paint_tree_reusing(
            widget_tree,
            root,
            theme,
            text_engine,
            icon_registry,
            frame_time_ms,
            transition_layer.timeline(),
            &interpolated_rects,
            scale_factor,
            active_drag.as_ref(),
            tooltip_triggers,
            tooltip_render,
            focused_widget,
            keyboard_mode,
            appearance.as_ref(),
            force_scene
                || front_publication_changed
                || presentation.as_ref().is_some_and(|runtime| runtime.changed),
            recycled_scene,
            retained_cache,
            presentation.as_deref_mut(),
            custom_render_target,
            debug_outlines,
        )
    };

    retained_cache.finish_sdf_scene_paint(paint_outcome.scene.as_ref());

    // SPEC-HAL-086 Stage 8: Set overlay hit regions from paint-collected data
    widget_tree.publish_overlay_hit_entries(paint_outcome.overlay_hit_regions);
    let presentation_changed = presentation.as_ref().is_some_and(|runtime| runtime.changed);
    retained_cache.presentation = presentation;

    // SPEC-HAL-087 Stage 2: Verify tree consistency after scene build
    #[cfg(debug_assertions)]
    widget_tree.verify_all_nodes_consistent();

    SceneBuildOutcome {
        scene: paint_outcome.scene,
        visual_changed: paint_outcome.visual_changed
            || front_publication_changed
            || presentation_changed,
        needs_next_frame: false,
        material_pending: false,
        plot_evidence,
    }
}

#[cfg(test)]
pub(crate) use crate::core::widget_availability::apply_pending_widget_availability as settle_test_widget_availability;

#[cfg(test)]
pub(crate) struct RetainedSceneTestHarness {
    cache: RetainedSceneCache,
    recycled_scene: Option<RecycledSceneStorage>,
    transition_layer: TransitionLayer,
    active_layout_transitions: ActiveLayoutTransitions,
    custom_render_presentation_bindings: CustomRenderPresentationBindings,
    frame_time_ms: u64,
}

#[cfg(test)]
impl RetainedSceneTestHarness {
    pub(crate) fn new() -> Self {
        Self {
            cache: RetainedSceneCache::default(),
            recycled_scene: None,
            transition_layer: TransitionLayer::default(),
            active_layout_transitions: ActiveLayoutTransitions::default(),
            custom_render_presentation_bindings: CustomRenderPresentationBindings::default(),
            frame_time_ms: 0,
        }
    }

    pub(crate) fn advance_transition_time(&mut self, now_secs: f64) {
        self.transition_layer.advance(now_secs);
        self.frame_time_ms = (now_secs * 1000.0) as u64;
    }

    pub(crate) fn checkpoint_gesture_geometry(
        &self,
        tree: &mut WidgetTree,
        router: &mut EventRouter,
        state: &mut crate::core::event::InteractionDomainState,
    ) {
        geometry_effect_checkpoint(
            tree,
            router,
            state,
            Some((&self.active_layout_transitions, &self.transition_layer)),
            None,
        );
    }

    pub(crate) fn animation_context(&mut self) -> crate::core::animation::AnimationContext<'_> {
        self.transition_layer.animation_context()
    }

    pub(crate) fn interpolated_rect(&self, widget_id: TreeWidgetId) -> Option<RectF> {
        let _guard = crate::core::rect_authority::TransitionAuthorityGuard::enter();
        compute_interpolated_visual_rects(
            &self.active_layout_transitions,
            self.transition_layer.timeline(),
        )
        .get(&widget_id)
        .copied()
    }

    pub(crate) fn custom_render_presentation_binding_stats(&self) -> (usize, usize) {
        (
            self.custom_render_presentation_bindings.len(),
            self.custom_render_presentation_bindings.capacity(),
        )
    }

    pub(crate) fn custom_render_presentation_bindings(&self) -> &CustomRenderPresentationBindings {
        &self.custom_render_presentation_bindings
    }

    pub(crate) fn custom_render_presentation_bindings_mut(
        &mut self,
    ) -> &mut CustomRenderPresentationBindings {
        &mut self.custom_render_presentation_bindings
    }

    pub(crate) fn image_dependency_counts(&self) -> Option<(usize, usize)> {
        self.cache
            .image_dependencies
            .as_ref()
            .map(|dependencies| (dependencies.by_owner.len(), dependencies.by_identity.len()))
    }

    pub(crate) fn overlay_fragment(&self, owner: TreeWidgetId) -> Option<Arc<[SceneNode]>> {
        self.cache
            .entries
            .get(&owner)
            .map(|entry| entry.overlay.clone())
    }

    pub(crate) fn local_fragment(&self, owner: TreeWidgetId) -> Option<Arc<[SceneNode]>> {
        self.cache
            .entries
            .get(&owner)
            .map(|entry| Arc::clone(&entry.local))
    }

    pub(crate) fn frame(
        &mut self,
        widget_tree: &mut WidgetTree,
        root: NodeId,
        constraints: Constraints,
        theme: &Theme,
        text_engine: &mut dyn TextEngine,
        icon_registry: &crate::core::icon::IconRegistry,
    ) -> RetainedSceneTestFrame {
        self.frame_with_optional_custom_render_target(
            widget_tree,
            root,
            constraints,
            theme,
            text_engine,
            icon_registry,
            None,
            None,
        )
    }

    pub(crate) fn frame_with_custom_render_target(
        &mut self,
        widget_tree: &mut WidgetTree,
        root: NodeId,
        constraints: Constraints,
        theme: &Theme,
        text_engine: &mut dyn TextEngine,
        icon_registry: &crate::core::icon::IconRegistry,
        custom_render_target: CustomRenderTargetSnapshot,
    ) -> RetainedSceneTestFrame {
        self.frame_with_optional_custom_render_target(
            widget_tree,
            root,
            constraints,
            theme,
            text_engine,
            icon_registry,
            Some(custom_render_target),
            None,
        )
    }

    pub(crate) fn frame_with_appearance(
        &mut self,
        widget_tree: &mut WidgetTree,
        root: NodeId,
        constraints: Constraints,
        theme: &Theme,
        text_engine: &mut dyn TextEngine,
        icon_registry: &crate::core::icon::IconRegistry,
        domains: &InteractionDomains,
        window: WindowId,
    ) -> RetainedSceneTestFrame {
        self.frame_with_optional_custom_render_target(
            widget_tree,
            root,
            constraints,
            theme,
            text_engine,
            icon_registry,
            None,
            Some((domains, window)),
        )
    }

    pub(crate) fn frame_with_gesture_sessions(
        &mut self,
        widget_tree: &mut WidgetTree,
        root: NodeId,
        constraints: Constraints,
        theme: &Theme,
        text_engine: &mut dyn TextEngine,
        icon_registry: &crate::core::icon::IconRegistry,
        frame_time: &FrameTime,
        pending_focus_reveal: Option<TreeWidgetId>,
        domains: &mut InteractionDomains,
        window: WindowId,
        router: &mut EventRouter,
        fusion: &mut InputFusion,
    ) -> RetainedSceneTestFrame {
        self.frame_time_ms += frame_time.dt.as_millis() as u64;
        self.transition_layer
            .advance(self.frame_time_ms as f64 / 1000.0);
        let mut tooltip_triggers = Vec::new();
        let outcome = build_scene_reusing(
            widget_tree,
            root,
            constraints,
            theme,
            text_engine,
            icon_registry,
            self.frame_time_ms,
            frame_time.dt.as_secs_f32(),
            &mut self.transition_layer,
            &mut self.active_layout_transitions,
            pending_focus_reveal,
            1.0,
            None,
            &mut self.custom_render_presentation_bindings,
            None,
            None,
            false,
            &mut tooltip_triggers,
            TooltipSceneInput::Explicit(None),
            None,
            KeyboardAuthorityMode::Navigation,
            None,
            false,
            &mut self.recycled_scene,
            &mut self.cache,
            Some(GestureSceneAccess {
                domains,
                window,
                router,
                fusion,
            }),
            false,
        );
        let scene_built = outcome.scene.is_some();
        let scene_root = outcome
            .scene
            .as_ref()
            .map(|scene| scene.root.clone())
            .unwrap_or_default();
        if let Some(scene) = outcome.scene {
            self.recycled_scene = Some(scene.into_recycled_storage());
        }
        RetainedSceneTestFrame {
            scene_built,
            visual_changed: outcome.visual_changed,
            needs_next_frame: outcome.needs_next_frame,
            cache_entries: self.cache.entries.len(),
            scene_root,
            tooltip_triggers,
            plot_evidence: outcome.plot_evidence,
        }
    }

    pub(crate) fn frame_with_tooltips(
        &mut self,
        widget_tree: &mut WidgetTree,
        root: NodeId,
        constraints: Constraints,
        theme: &Theme,
        text_engine: &mut dyn TextEngine,
        icon_registry: &crate::core::icon::IconRegistry,
        manager: &mut crate::model::tooltip::TooltipManager,
        pointer: Point,
        dt: f32,
    ) -> (RetainedSceneTestFrame, bool) {
        self.frame_time_ms += (dt * 1000.0) as u64;
        let target = advance_tooltip_manager(manager, pointer, dt, self.frame_time_ms, false);
        let frame = self.frame_with_scene_inputs(
            widget_tree,
            root,
            constraints,
            theme,
            text_engine,
            icon_registry,
            None,
            None,
            TooltipSceneInput::Managed {
                visible_target: target.as_ref(),
                pointer,
                viewport: RectF::new(0.0, 0.0, constraints.max_width, constraints.max_height),
            },
            false,
        );
        let pending = if frame.needs_next_frame {
            false
        } else {
            publish_tooltip_triggers(manager, frame.tooltip_triggers.clone(), pointer)
        };
        (frame, pending || manager.needs_tick())
    }

    pub(crate) fn frame_with_optional_custom_render_target(
        &mut self,
        widget_tree: &mut WidgetTree,
        root: NodeId,
        constraints: Constraints,
        theme: &Theme,
        text_engine: &mut dyn TextEngine,
        icon_registry: &crate::core::icon::IconRegistry,
        custom_render_target: Option<CustomRenderTargetSnapshot>,
        appearance_source: Option<(&InteractionDomains, WindowId)>,
    ) -> RetainedSceneTestFrame {
        self.frame_with_scene_inputs(
            widget_tree,
            root,
            constraints,
            theme,
            text_engine,
            icon_registry,
            custom_render_target,
            appearance_source,
            TooltipSceneInput::Explicit(None),
            false,
        )
    }

    fn frame_with_app_context(
        &mut self,
        widget_tree: &mut WidgetTree,
        root: NodeId,
        constraints: Constraints,
        app: &AppContext,
        text_engine: &mut dyn TextEngine,
        icon_registry: &crate::core::icon::IconRegistry,
    ) -> RetainedSceneTestFrame {
        self.frame_with_scene_inputs(
            widget_tree,
            root,
            constraints,
            &app.theme,
            text_engine,
            icon_registry,
            None,
            None,
            TooltipSceneInput::Explicit(None),
            app.debug_outlines_enabled(),
        )
    }

    fn frame_with_scene_inputs(
        &mut self,
        widget_tree: &mut WidgetTree,
        root: NodeId,
        constraints: Constraints,
        theme: &Theme,
        text_engine: &mut dyn TextEngine,
        icon_registry: &crate::core::icon::IconRegistry,
        custom_render_target: Option<CustomRenderTargetSnapshot>,
        appearance_source: Option<(&InteractionDomains, WindowId)>,
        tooltip_render: TooltipSceneInput<'_>,
        debug_outlines: bool,
    ) -> RetainedSceneTestFrame {
        test_begin_frame_layout_tracking();
        let mut tooltip_triggers = Vec::new();
        let scale_factor = custom_render_target
            .map(CustomRenderTargetSnapshot::scale_factor)
            .unwrap_or(1.0);
        let outcome = build_scene_reusing(
            widget_tree,
            root,
            constraints,
            theme,
            text_engine,
            icon_registry,
            self.frame_time_ms,
            0.0,
            &mut self.transition_layer,
            &mut self.active_layout_transitions,
            None,
            scale_factor,
            custom_render_target,
            &mut self.custom_render_presentation_bindings,
            None,
            None,
            false,
            &mut tooltip_triggers,
            tooltip_render,
            None,
            KeyboardAuthorityMode::Navigation,
            appearance_source,
            false,
            &mut self.recycled_scene,
            &mut self.cache,
            None,
            debug_outlines,
        );
        let scene_built = outcome.scene.is_some();
        let scene_root = outcome
            .scene
            .as_ref()
            .map(|scene| scene.root.clone())
            .unwrap_or_default();
        if let Some(scene) = outcome.scene {
            self.recycled_scene = Some(scene.into_recycled_storage());
        }
        RetainedSceneTestFrame {
            scene_built,
            visual_changed: outcome.visual_changed,
            needs_next_frame: outcome.needs_next_frame,
            cache_entries: self.cache.entries.len(),
            scene_root,
            tooltip_triggers,
            plot_evidence: outcome.plot_evidence,
        }
    }
    /// Internal proof seam over the actual canonical Update/Layout/preparation owner.
    /// Public App::run composition is proved separately at the external boundary.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn frame_with_flat_viewport3d_transfers(
        &mut self,
        widget_tree: &mut WidgetTree,
        app: &mut AppContext,
        root: NodeId,
        constraints: Constraints,
        theme: &Theme,
        renderer: &mut WgpuRenderer,
        icon_registry: &crate::core::icon::IconRegistry,
        dt: f32,
        custom_render_target: Option<CustomRenderTargetSnapshot>,
        frame: Option<crate::core::frame_realization::AppFrameAttemptId>,
    ) -> RetainedSceneTestFrame {
        test_begin_frame_layout_tracking();
        self.frame_time_ms += (f64::from(dt) * 1000.0) as u64;
        self.transition_layer
            .advance(self.frame_time_ms as f64 / 1000.0);
        let mut tooltip_triggers = Vec::new();
        let scale = custom_render_target.map_or(1.0, CustomRenderTargetSnapshot::scale_factor);
        let debug_outlines = app.debug_outlines_enabled();
        let outcome = build_canonical_scene_reusing(
            widget_tree,
            root,
            constraints,
            theme,
            renderer,
            icon_registry,
            self.frame_time_ms,
            dt,
            &mut self.transition_layer,
            &mut self.active_layout_transitions,
            None,
            scale,
            custom_render_target,
            &mut self.custom_render_presentation_bindings,
            Some(&mut app.signals),
            None,
            false,
            &mut tooltip_triggers,
            TooltipSceneInput::Explicit(None),
            None,
            KeyboardAuthorityMode::Navigation,
            None,
            false,
            &mut self.recycled_scene,
            &mut self.cache,
            None,
            None,
            app.flat_viewport3d_transfers
                .as_deref_mut()
                .map(|owner| (owner, frame)),
            debug_outlines,
        );
        let scene_built = outcome.scene.is_some();
        let scene_root = outcome
            .scene
            .as_ref()
            .map(|scene| scene.root.clone())
            .unwrap_or_default();
        if let Some(scene) = outcome.scene {
            self.recycled_scene = Some(scene.into_recycled_storage());
        }
        RetainedSceneTestFrame {
            scene_built,
            visual_changed: outcome.visual_changed,
            needs_next_frame: outcome.needs_next_frame,
            cache_entries: self.cache.entries.len(),
            scene_root,
            tooltip_triggers,
            plot_evidence: outcome.plot_evidence,
        }
    }
}

#[cfg(test)]
pub(crate) struct RetainedSceneTestFrame {
    pub scene_built: bool,
    pub visual_changed: bool,
    pub needs_next_frame: bool,
    pub cache_entries: usize,
    pub scene_root: Vec<SceneNode>,
    pub tooltip_triggers: Vec<crate::model::tooltip::TooltipTrigger>,
    pub(crate) plot_evidence: Vec<crate::plot::PlotPreparationEvidence>,
}

/// SPEC-HAL-042 Phase-2: Executes a full engine frame.
///
/// Canonical frame order:
/// 1. Layout (computes widget sizes and positions)
/// 2. Paint (builds scene graph from widget tree)
/// 3. Render (submits scene to GPU)
///
/// Note: Input processing (InputFusion::process_frame + event routing) must be
/// called BEFORE this function. This function handles layout → paint → render only.
///
/// SPEC-HAL-044: Now delegates to build_scene for layout/paint, then renders.
/// SPEC-HAL-084: DrawPlanBuilder now owns Build phase (SceneGraph consumption).
///
/// # Arguments
///
/// * `compositor` - Compositor with at least one surface created. The surface_id from
///   `compositor.create_surface()` must match what was registered via `renderer.register_render_target()`.
pub fn run_single_frame(
    widget_tree: &mut WidgetTree,
    root: NodeId,
    constraints: Constraints,
    theme: &Theme,
    icon_registry: &crate::core::icon::IconRegistry,
    renderer: &mut WgpuRenderer,
    draw_plan_builder: &mut crate::renderer::DrawPlanBuilder,
    compositor: &crate::compositor::Compositor,
) {
    // SPEC-HAL-161: Signal delivery is forbidden during layout/scene/paint.
    let _frame_critical_section = FrameCriticalSectionGuard::enter();

    // Build scene (layout + paint)
    // Note: frame_time_ms = 0 since this is a single-frame render without ticker
    // SPEC-HAL-021 Stage 3: Empty TransitionLayer for single-frame render (no animations)
    // SPEC-HAL-078 Stage 3: Empty ActiveLayoutTransitions for single-frame render
    let mut transition_layer = crate::core::transition::TransitionLayer::new();
    let mut active_layout_transitions = ActiveLayoutTransitions::new();
    let scene = {
        let text_engine = renderer.text_engine_mut();
        let mut tooltip_triggers = Vec::new();
        build_scene(
            widget_tree,
            root,
            constraints,
            theme,
            text_engine,
            icon_registry,
            0,
            0.016, // Default dt for single-frame render
            &mut transition_layer,
            &mut active_layout_transitions,
            None,  // No focus reveal in single-frame render
            1.0,   // Default DPR for single-frame render
            None,  // No signals in single-frame render
            None,  // No active drag in single-frame render
            false, // No active pointer capture in single-frame render
            &mut tooltip_triggers,
            None, // No tooltip in single-frame render
            None, // No focused widget in single-frame render
            crate::core::event::KeyboardAuthorityMode::Navigation,
        )
    };

    // SPEC-HAL-081B: Use caller's compositor for multi-surface rendering
    // The compositor must have a surface whose ID matches a registered render target.
    let surface_stack = compositor.snapshot_multi();

    // ========================================================================
    // SPEC-HAL-163: Per-surface scene ownership (INV-SCENE-001)
    // ========================================================================
    // INVARIANT: SceneGraphs must NEVER be cloned across surfaces.
    // Any reintroduction of `scene.clone()` here is an invariant violation.
    //
    // Enforcement: Primary surface receives scene via Option::take() (move).
    // All other surfaces receive SceneGraph::new() (empty, valid per INV-SCENE-005).
    // ========================================================================
    let mut surface_scenes = std::collections::HashMap::new();
    let mut scene_slot = Some(scene);
    for surface_desc in surface_stack.iter() {
        let surface_scene = scene_slot
            .take()
            .unwrap_or_else(crate::core::scene::SceneGraph::new);
        surface_scenes.insert(surface_desc.id, surface_scene);
    }

    // SPEC-HAL-081B + SPEC-HAL-163: Build phase — consume scenes to produce DrawPlan
    let frame_counter = renderer.frame_counter();
    let surface_scale_factors: std::collections::HashMap<_, _> = surface_stack
        .iter()
        .map(|desc| (desc.id, renderer.scale_factor(desc.id)))
        .collect();
    let draw_plan = match draw_plan_builder.build_multi(
        &surface_scenes,
        surface_stack,
        renderer.mesh_cache(),
        |surface_id| {
            surface_scale_factors
                .get(&surface_id)
                .copied()
                .unwrap_or(1.0)
        },
        frame_counter,
    ) {
        Ok(plan) => plan,
        Err(error) => {
            tracing::error!(%error, "DrawPlan Build refused");
            return;
        }
    };
    // SPEC-HAL-081B: Compile phase — GPU buffer uploads (multi-target)
    match renderer.compile_multi(&draw_plan) {
        Ok(crate::renderer::RendererCompileOutcome::Ready(compiled)) => {
            // SPEC-HAL-081B: Execute phase — command encoding per target
            let outputs = renderer.render_multi(compiled);
            // Platform-layer submission (INV-RG-013) for each target
            for output in outputs {
                renderer.submit_and_present(output);
            }
            renderer.advance_frame();
        }
        Ok(crate::renderer::RendererCompileOutcome::NoTargets) => {
            // Frame skipped (no registered targets)
        }
        Ok(crate::renderer::RendererCompileOutcome::Pending(identity)) => {
            tracing::warn!(
                ?identity,
                "Compile pending; no frame encoded by this native single-frame driver"
            );
        }
        Err(e) => {
            tracing::error!("Multi-surface compile error: {:?}", e);
        }
    }
}

// ============================================================================
// SPEC-HAL-161: Signal Delivery Phase
// ============================================================================

/// SPEC-HAL-161: Deliver pending cross-window signals.
/// SPEC-HAL-162: Validates target lifecycle before delivery.
///
/// # Phase Placement (BINDING)
///
/// This function MUST be called in the **Signal Delivery Phase**:
/// - AFTER: `input_fusion.process_frame()` + `event_router.route_input_event()` loop
/// - AFTER: teardown phase (SPEC-HAL-162)
/// - BEFORE: `run_single_frame()` (layout + scene + paint)
///
/// # Invariants Enforced
///
/// - INV-XWIN-003: Phase-correct delivery (only in this phase)
/// - INV-XWIN-004: No re-entrancy (bus.drain_pending() asserts this)
/// - INV-XWIN-005: Deterministic FIFO ordering
/// - INV-LIFE-002: No post-mortem delivery (target must be Alive)
/// - INV-LIFE-003: Validity checked at delivery time
/// - INV-LIFE-004: Dropped signals cause no side effects
///
/// # Example Wiring (in RedrawRequested handler)
///
/// ```ignore
/// // 1. Frame timing
/// let frame_time = ticker.begin_frame();
///
/// // 2. Input processing
/// input_fusion.process_frame(&frame_time, &mut ticker, &mut fused_events);
/// for fused in fused_events.drain(..) {
///     event_router.route_input_event(...);
/// }
///
/// // 3. Teardown phase (SPEC-HAL-162)
/// // lifecycle.process_pending_teardowns();
///
/// // 4. Signal Delivery Phase (SPEC-HAL-161 + SPEC-HAL-162)
/// deliver_signals(&mut signal_bus, &lifecycle, |envelope| {
///     // Handle signal - may enqueue deferred mutations
///     // MUST NOT call routing/layout/scene/paint
/// });
///
/// // 5. Layout + Paint + Render
/// run_single_frame(...);
/// ```
///
/// # Handler Contract
///
/// The handler closure MUST NOT:
/// - Call `event_router.route_input_event()` (INV-XWIN-004)
/// - Call `layout_tree()` or `run_single_frame()` (INV-XWIN-004)
/// - Build scene graphs (INV-XWIN-004)
/// - Invoke compositor operations (INV-XWIN-004)
///
/// The handler MAY:
/// - Update application state
/// - Enqueue deferred mutations
/// - Send response signals via `signal_bus.enqueue()`
pub fn deliver_signals<F>(
    signal_bus: &mut crate::core::signal_bus::SignalBus,
    lifecycle: &crate::core::lifecycle::LifecycleRegistry,
    mut handler: F,
) where
    F: FnMut(crate::core::signal_bus::SignalEnvelope),
{
    // INV-XWIN-003: Phase correctness — must not be in layout/scene/paint.
    debug_assert!(
        !in_frame_critical_section(),
        "INV-XWIN-003 VIOLATION: deliver_signals() called during layout/scene/paint. \
         Signal delivery must occur BEFORE run_single_frame()."
    );

    // INV-XWIN-004: drain_pending() asserts no re-entrancy in debug builds.
    let signals = signal_bus.drain_pending();

    // INV-XWIN-005: Deliver in FIFO order (Vec maintains enqueue order).
    // INV-LIFE-002/003: Validate target at delivery time, drop if not alive.
    for envelope in signals {
        // INV-LIFE-003: Check validity at delivery time, not enqueue time.
        if !lifecycle.is_target_alive(&envelope.target) {
            // INV-LIFE-002: No post-mortem delivery.
            // INV-LIFE-004: Silent drop in release, log in debug.
            #[cfg(debug_assertions)]
            tracing::debug!(
                "SPEC-HAL-162: Signal dropped — target {:?} not alive (source: {:?})",
                envelope.target,
                envelope.source
            );
            continue;
        }
        handler(envelope);
    }
}

/// Perform layout on the entire widget tree
/// SPEC-HAL-024: Layout computes ONLY relative coordinates
/// SPEC-HAL-024 Stage 2: Also computes absolute_xy for each node after layout
/// SPEC-HAL-024 Stage 3: Also computes absolute_paint_rect for each node after layout
/// SPEC-HAL-026: Honors dirty flags for incremental layout
/// SPEC-HAL-088 Stage 2: Also computes viewport for each node after absolute rects
pub fn layout_tree(
    tree: &mut WidgetTree,
    root: NodeId,
    constraints: Constraints,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
    signals: Option<&mut SignalStore>,
) -> Size {
    let can_reuse_root_geometry = tree.node(root).is_some_and(|node| {
        !node.dirty_layout
            && node.last_constraints == Some(constraints)
            && tree.get_cached_size(root).is_some()
    });
    if can_reuse_root_geometry {
        return tree.get_cached_size(root).unwrap_or(Size::zero());
    }

    // SINGLE-LAYOUT-PER-FRAME INVARIANT: Count and assert
    let call_count = layout_tree_call_enter();
    resize_profiler::inc_layout_pass(); // Track in profiler

    // Assert single layout per frame (violations indicate scheduler bug)
    if call_count > 1 {
        eprintln!(
            "[LAYOUT_INVARIANT_VIOLATION] layout_tree called {} times this frame! \
             This should be exactly 1. Check for secondary layout triggers.",
            call_count
        );
        #[cfg(debug_assertions)]
        debug_assert!(
            call_count == 1,
            "SINGLE-LAYOUT-PER-FRAME INVARIANT VIOLATED: layout_tree called {} times",
            call_count
        );
    }

    // DEBUG: Increment layout epoch for paint-without-layout detection
    #[cfg(debug_assertions)]
    increment_layout_epoch();

    // SPEC-HAL-026: the Phase-3 "force root dirty every frame" safety net was
    // removed here. It masked off-pool tree-children of virtualized widgets
    // retaining dirty_layout=true, which made §7 Rule 4's walk-up in
    // mark_layout_dirty early-exit before reaching root. The virtualized
    // widgets no longer leave persistent off-pool dirty children — ListView
    // lays out ScrollArea/Footer in the allocation pass; TreeViewBody and
    // PropertyEditorBody (v2) remove stale child widgets via remove_node and
    // lay out the eligible pool (INV-CHILD-BOUNDED) — so mark_layout_dirty
    // reaches root for every real change and the net is redundant. If any
    // surface shows stale layout, revert this and fix the widget that leaves
    // the persistent leftover (the real §8 target); do not reinstate the net
    // as a permanent fix.

    let size = layout_node(tree, root, constraints, theme, text_engine, signals);

    // SPEC-HAL-024 Stage 2: absolute_xy (layout-only, no scroll)
    compute_absolute_positions(tree, root, Point::zero());

    // SPEC-HAL-024 Stage 3B: absolute_paint_rect (visual position + scroll)
    compute_absolute_paint_rects(tree, root, Point::zero());

    // SPEC-HAL-088 Stage 2: viewport propagation (ancestor clipping)
    tree.compute_viewports(root);

    size
}

/// SPEC-HAL-024: Layout computes ONLY relative coordinates, no absolutes
/// SPEC-HAL-026: Skips layout for clean widgets with unchanged constraints
fn layout_node(
    tree: &mut WidgetTree,
    node_id: NodeId,
    constraints: Constraints,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
    signals: Option<&mut SignalStore>,
) -> Size {
    // SPEC-HAL-026: Check if we can skip layout (clean widget with same constraints)
    // SPEC-HAL-141: Access geometry through WidgetTree getter (private field).
    {
        let skip_result = tree.node(node_id).and_then(|node| {
            if !node.dirty_layout {
                if let Some(last) = node.last_constraints {
                    if constraints == last {
                        return tree.get_cached_size(node_id);
                    }
                }
            }
            None
        });
        if let Some(cached_size) = skip_result {
            return cached_size;
        }
    }

    // SPEC-HAL-026: Remember size before layout for change detection
    // SPEC-HAL-141: Use getter for private geometry field
    let size_before = tree.get_cached_size(node_id).unwrap_or(Size::zero());
    let parent_id = tree.node(node_id).and_then(|n| n.parent);

    // Take/restore pattern: temporarily extract widget from tree
    let (mut widget, children, rect) = match tree.take_widget(node_id) {
        Some(data) => data,
        None => {
            // SPEC-HAL-158 INV-ZERO-2: Illegal zero-size return (ERROR classification)
            // Missing node in layout_node is a layout error, not an intentional zero.
            debug_assert!(
                false,
                "INV-ZERO-2 VIOLATION: layout_node() failed to take widget for NodeId {:?}",
                node_id
            );
            tracing::error!(
                "INV-ZERO-2: layout_node() returning zero for missing NodeId {:?}",
                node_id
            );
            return Size::zero();
        }
    };

    // Create context with mutable tree reference
    let mut cx = match signals {
        Some(s) => LayoutContext::new_with_signals(tree, text_engine, theme, s),
        None => LayoutContext::new(tree, text_engine, theme),
    };
    // SPEC-HAL-134: Engine-controlled pre-layout hook.
    // INV-PHASE-TRANSITION-1: Phase transitions happen in pre_layout(), not in layout().
    widget.pre_layout();

    // SPEC-HAL-154: Sealing enforcement is handled by LayoutContext dispatchers
    // (layout_child, layout_child_full, relayout_child_with_size, relayout_child_with_constraints)
    // which are the actual paths through which widgets get laid out.
    // Root widget sealing happens when it's laid out as a child of the window.

    // SPEC-HAL-086 Stage 2: Call layout with children slice, extract size from LayoutResult
    let result = widget.layout(&mut cx, constraints, &children);
    let size = result.size;

    // Update rect with new size (relative to parent)
    let new_rect = RectF::new(rect.x, rect.y, size.width, size.height);

    // Restore widget back into tree
    tree.restore_widget(node_id, widget, new_rect);

    // SPEC-HAL-026: Update cached values and clear dirty flag
    // SPEC-HAL-141: Use guarded setter for geometry field
    tree.set_cached_size(node_id, size);
    // Store content_size for scroll extent aggregation by parent widgets
    tree.set_content_size(node_id, result.content_size);
    // SPEC-HAL-086 Stage 5: Store scroll_offset from layout result for position computation
    if let Some(node) = tree.node_mut(node_id) {
        node.last_constraints = Some(constraints);
        node.dirty_layout = false;
        // DEBUG: Stamp layout epoch to prove this node was laid out this frame
        #[cfg(debug_assertions)]
        {
            node.layout_epoch = current_layout_epoch();
        }
    }
    tree.set_layout_scroll_offset(node_id, result.scroll_offset);
    tree.mark_paint_dirty(node_id);

    // SPEC-HAL-026: Size change propagation - mark parent dirty if size changed
    if size != size_before {
        if let Some(pid) = parent_id {
            tree.mark_layout_dirty(pid);
        }
    }

    size
}

/// SPEC-HAL-024 Stage 2: Compute absolute_xy for all nodes in the tree.
///
/// This is called after layout completes, traversing the tree to compute
/// each node's absolute position from parent.absolute_xy + node.rect.(x, y).
///
/// SPEC-HAL-086 Stage 7: Scroll offset is NO LONGER applied here.
/// Scroll transforms are now part of the scene graph via ScrollNode.
/// This function computes canonical absolute positions (unscrolled).
///
/// Note: layout_scroll_offset is still stored for use in hit-testing,
/// but is not applied during position computation.
pub fn compute_absolute_positions(tree: &mut WidgetTree, node_id: NodeId, parent_abs: Point) {
    // Get the node's relative rect and compute its absolute position
    let (abs_xy, children) = {
        let rect = match tree.get_rect(node_id) {
            Some(r) => r,
            None => return,
        };
        let abs_xy = Point::new(parent_abs.x + rect.x, parent_abs.y + rect.y);
        (abs_xy, tree.children(node_id))
    };

    // Store the absolute position (SPEC-HAL-141: uses guarded setter)
    tree.set_absolute_xy(node_id, abs_xy);

    // SPEC-HAL-086 Stage 7: Children use parent's absolute position directly.
    // Scroll offset is NOT applied here - it's in the scene graph.

    // Recurse into children with the computed parent_abs
    for child_id in children {
        compute_absolute_positions(tree, child_id, abs_xy);
    }
}

/// SPEC-HAL-024 Stage 3B: Compute `absolute_paint_rect` for all nodes.
///
/// This function mirrors paint traversal semantics:
/// - Uses layout-relative `rect` plus a propagated `parent_abs` position.
/// - `absolute_paint_rect` is the **logical** rect used by paint.
///
/// SPEC-HAL-086 Stage 7: Scroll offsets are NO LONGER applied here.
/// Scroll transforms are now part of the scene graph via ScrollNode.
/// The batcher applies scroll offsets during primitive insertion.
///
/// Note: Does NOT use `absolute_xy`. This function is independent of `compute_absolute_positions`.
pub fn compute_absolute_paint_rects(tree: &mut WidgetTree, node_id: NodeId, parent_abs: Point) {
    compute_absolute_paint_rects_recursive(tree, node_id, parent_abs);
    tree.record_layout_transition_traversal(node_id);
}

fn compute_absolute_paint_rects_recursive(tree: &mut WidgetTree, node_id: NodeId, parent_abs: Point) {
    // Get this node's rect, widget_id, and children in a single immutable borrow.
    let (rect, widget_id, children) = {
        let node = match tree.node(node_id) {
            Some(n) => n,
            None => return,
        };
        // SPEC-HAL-141: Use getter for private geometry field
        let rect = tree.get_rect(node_id).unwrap_or(RectF::zero());
        let widget_id = node.id;
        let children = tree.children(node_id);

        (rect, widget_id, children)
    };

    // Compute this node's absolute paint rect from parent_abs + relative rect.
    let abs_rect = RectF::new(
        parent_abs.x + rect.x,
        parent_abs.y + rect.y,
        rect.width,
        rect.height,
    );

    // Write absolute_paint_rect (SPEC-HAL-141: uses guarded setter).
    // SPEC-HAL-088 Stage 2: viewport is computed separately by compute_viewports().
    tree.set_absolute_paint_rect(node_id, abs_rect);

    // SPEC-HAL-078 Stage 0: Record authoritative geometry for transition tracking.
    // LT-INV-5: Keyed strictly by TreeWidgetId.
    tree.record_layout_transition(widget_id, abs_rect);

    // SPEC-HAL-086 Stage 7: Children use parent's absolute position directly.
    // Scroll offset is NOT applied here - it's applied during scene building/batching.
    let child_parent_abs = Point::new(abs_rect.x, abs_rect.y);

    // Recurse into children with the computed parent_abs.
    for child_id in children {
        compute_absolute_paint_rects_recursive(tree, child_id, child_parent_abs);
    }
}

/// Paint the entire widget tree into a scene graph
///
/// SPEC-HAL-035: Caller MUST invoke `tree.recompute_dirty_flags()` before calling
/// this function to enable the widget diff optimization. If not called, all nodes
/// will be treated as dirty (safe but suboptimal).
///
/// SPEC-HAL-024 Stage 7: Uses `absolute_paint_rect` as canonical geometry.
/// Caller MUST have called `compute_absolute_paint_rects()` after layout.
///
/// SPEC-HAL-101 Stage-4C: Added frame_time_ms for caret blinking.
/// SPEC-HAL-078 Stage 3: Added active_layout_transitions for paint-time interpolation.
/// SPEC-HAL-145: Now receives pre-computed interpolated rects (transition phase already completed).
pub fn paint_tree(
    tree: &WidgetTree,
    root: NodeId,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
    icon_registry: &crate::core::icon::IconRegistry,
    frame_time_ms: u64,
    timeline: &crate::core::animation::Timeline,
    interpolated_rects: &InterpolatedVisualRects,
    scale_factor: f32,
    active_drag: Option<&crate::core::drag_drop::DragSession>,
    tooltip_triggers: &mut Vec<crate::model::tooltip::TooltipTrigger>,
    tooltip_render: Option<&TooltipRenderState>,
    focused_widget: Option<crate::utils::id::TreeWidgetId>,
    keyboard_mode: crate::core::event::KeyboardAuthorityMode,
) -> (SceneGraph, Vec<crate::core::widget_tree::OverlayHitRegion>) {
    paint_tree_fresh(
        tree,
        root,
        theme,
        text_engine,
        icon_registry,
        frame_time_ms,
        timeline,
        interpolated_rects,
        scale_factor,
        active_drag,
        tooltip_triggers,
        tooltip_render,
        focused_widget,
        keyboard_mode,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn paint_tree_fresh(
    tree: &WidgetTree,
    root: NodeId,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
    icon_registry: &crate::core::icon::IconRegistry,
    frame_time_ms: u64,
    timeline: &crate::core::animation::Timeline,
    interpolated_rects: &InterpolatedVisualRects,
    scale_factor: f32,
    active_drag: Option<&crate::core::drag_drop::DragSession>,
    tooltip_triggers: &mut Vec<crate::model::tooltip::TooltipTrigger>,
    tooltip_render: Option<&TooltipRenderState>,
    focused_widget: Option<crate::utils::id::TreeWidgetId>,
    keyboard_mode: crate::core::event::KeyboardAuthorityMode,
    debug_outlines: bool,
) -> (SceneGraph, Vec<crate::core::widget_tree::OverlayHitRegion>) {
    let mut scene_builder = SceneBuilder::with_scale_factor(scale_factor);

    // Set clear color from theme (fixes black background issue)
    scene_builder.set_clear_color(theme.colors.surfaces.base0.into());

    // Collect overlay hit regions during paint (scrollbars, etc.)
    let mut overlay_hit_regions = Vec::new();

    let has_main_affordances = tree.has_control_subtree_main_affordances();
    if has_main_affordances {
        tree.assert_control_subtree_orders_current();
        let mut cache = RetainedSceneCache::default();
        let mut environment = RetainedPaintEnvironment {
            tree,
            theme,
            text_engine,
            icon_registry,
            frame_time_ms,
            timeline,
            interpolated_rects,
            scale_factor,
            focused_widget,
            keyboard_mode,
            appearance: None,
            debug_outlines,
            cache: &mut cache,
            cleaned_nodes: Vec::new(),
            recomposed_fragments: 0,
        };
        let fragment = environment.build_fragment(root, 0).unwrap_or_default();
        assert!(
            fragment.main_affordances.is_empty(),
            "INV-359-MAIN-AFFORDANCE-ONCE: unconsumed export at scene root"
        );
        scene_builder.push_retained_fragment(fragment.composed);
        overlay_hit_regions.extend(
            fragment.overlay_hit_regions.into_iter().map(|entry| entry.region),
        );
        tooltip_triggers.extend(fragment.tooltip_triggers);
        #[cfg(debug_assertions)]
        scene_builder.extend_retained_key_widget_map(&fragment.key_widget_map);
    }

    {
        let mut cx = PaintContext::new(
            tree,
            &mut scene_builder,
            theme,
            text_engine,
            icon_registry,
            frame_time_ms,
            timeline,
            interpolated_rects,
            &mut overlay_hit_regions,
            tooltip_triggers,
            scale_factor,
            focused_widget,
            keyboard_mode,
        );

        // SPEC-HAL-024 Stage 7: Paint uses pre-computed absolute_paint_rect
        // SPEC-HAL-035: Start with ancestor_dirty=false; root determines its own dirtiness
        // A fresh snapshot emits the current immutable outline presentation.
        if !has_main_affordances {
            paint_node(
                root,
                &mut cx,
                tree.any_widget_needs_animation() || debug_outlines,
                0,
                debug_outlines,
            );
        }

        // SPEC-HAL-241: Paint drag proxy ghost after all widgets
        if let Some(drag) = active_drag {
            if drag.ghost_alpha > 0.001 {
                if let Some(node_id) = cx.tree.find_node_by_widget_id(drag.source_widget) {
                    let ghost_rect = RectF::new(
                        drag.display_pos.x + 8.0,
                        drag.display_pos.y + 8.0,
                        drag.source_size.width,
                        drag.source_size.height,
                    );
                    if let Some(node) = cx.tree.node(node_id) {
                        node.widget
                            .paint_drag_proxy(&mut cx, ghost_rect, drag.ghost_alpha);
                    }
                }
            }
        }

        // SPEC-HAL-226A: Paint tooltip overlay from manager state.
        if let Some(tooltip) = tooltip_render {
            crate::widgets::tooltip_surface::TooltipSurface::paint_standalone(
                &mut cx,
                tooltip.anchor,
                &tooltip.content,
            );
        }
    }

    (scene_builder.build(), overlay_hit_regions)
}

#[derive(Clone, Default)]
struct RetainedWidgetScene {
    local: Arc<[SceneNode]>,
    overlay: Arc<[SceneNode]>,
    overlay_eligibility: MainAffordanceEligibility,
    own_overlay_hit_regions: Vec<OverlayHitEntry>,
    own_tooltip_triggers: Vec<crate::model::tooltip::TooltipTrigger>,
    composed: Arc<[SceneNode]>,
    main_affordances: Vec<MainAffordanceExport>,
    overlay_hit_regions: Vec<OverlayHitEntry>,
    tooltip_triggers: Vec<crate::model::tooltip::TooltipTrigger>,
    #[cfg(debug_assertions)]
    own_key_widget_map: HashMap<SceneNodeKey, u64>,
    #[cfg(debug_assertions)]
    key_widget_map: HashMap<SceneNodeKey, u64>,
}

struct PaintedLocalFragments {
    local: Arc<[SceneNode]>,
    overlay: Arc<[SceneNode]>,
    overlay_eligibility: MainAffordanceEligibility,
    overlay_hit_regions: Vec<OverlayHitEntry>,
    tooltip_triggers: Vec<crate::model::tooltip::TooltipTrigger>,
    #[cfg(debug_assertions)]
    key_widget_map: HashMap<SceneNodeKey, u64>,
}

#[derive(Clone)]
struct MainAffordanceExport {
    member: crate::core::paint::ControlSubtreeMember,
    nodes: Arc<[SceneNode]>,
}

#[derive(Clone, Copy, Default)]
struct MainAffordanceEligibility {
    violation: Option<&'static str>,
}

impl MainAffordanceEligibility {
    fn capture(nodes: &[SceneNode], has_hits: bool, has_tooltips: bool) -> Self {
        Self {
            violation: if has_hits {
                Some("overlay-origin hit regions")
            } else if has_tooltips {
                Some("overlay-origin tooltip triggers")
            } else {
                Self::scene_violation(nodes)
            },
        }
    }

    fn scene_violation(nodes: &[SceneNode]) -> Option<&'static str> {
        use crate::core::paint::LAYER_OVERLAY;
        for node in nodes {
            let z = match node {
                SceneNode::RetainedFragment(n) => {
                    if n.control_subtree_member.is_some() {
                        return Some("source composition scope");
                    }
                    if let Some(reason) = Self::scene_violation(&n.children) {
                        return Some(reason);
                    }
                    continue;
                }
                SceneNode::Clip(n) => {
                    if let Some(reason) = Self::scene_violation(&n.children) {
                        return Some(reason);
                    }
                    continue;
                }
                SceneNode::Scroll(n) => {
                    if let Some(reason) = Self::scene_violation(&n.children) {
                        return Some(reason);
                    }
                    continue;
                }
                SceneNode::Layer(_) | SceneNode::ScrollbarV(_) | SceneNode::ScrollbarH(_) => {
                    return Some("surface or input output");
                }
                SceneNode::Rect(n) => n.z_index,
                SceneNode::BorderRect(n) => n.z_index,
                SceneNode::RoundedRect(n) => n.z_index,
                SceneNode::Text(n) => n.z_index,
                SceneNode::Image(n) => n.z_index,
                SceneNode::Circle(n) => n.z_index,
                SceneNode::Ellipse(n) => n.z_index,
                SceneNode::Line(n) => n.z_index,
                SceneNode::Polyline(n) => n.z_index,
                SceneNode::LuminousContour(n) => n.z_index(),
                SceneNode::LocalAmbientGlow(n) => n.z_index(),
                SceneNode::AnalyticSurface(n) => n.z_index(),
                SceneNode::FrostedGlass(n) => n.z_index(),
                SceneNode::Path(n) => n.z_index,
                SceneNode::Shadow(n) => n.z_index,
                SceneNode::GradientRect(n) => n.z_index,
                SceneNode::ColorPickerSv(n) => n.z_index,
                SceneNode::RadialGauge(n) => n.z_index,
            };
            if z >= LAYER_OVERLAY {
                return Some("global overlay pass");
            }
        }
        None
    }

    fn assert_exportable(self) {
        assert!(
            self.violation.is_none(),
            "INV-359-MAIN-AFFORDANCE-OUTPUT: complete current overlay must be decorative main output ({:?})",
            self.violation
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct RetainedPaintContextKey {
    scale_factor_bits: u32,
    focused_widget: Option<TreeWidgetId>,
    keyboard_mode: KeyboardAuthorityMode,
    debug_outlines: bool,
}

struct SdfOutputMaterialBasis {
    input: crate::renderer::wgpu_renderer::SdfMaterialFrameInput,
    pending: bool,
}

#[derive(Default)]
struct RetainedSceneCache {
    entries: HashMap<TreeWidgetId, RetainedWidgetScene>,
    context_key: Option<RetainedPaintContextKey>,
    structure_generation: u64,
    transient_state: Option<RetainedTransientState>,
    appearance: Option<FrameworkAppearanceSnapshot>,
    presentation: Option<Box<PresentationRuntime>>,
    interpolated_rects: InterpolatedVisualRects,
    image_dependencies: Option<Box<RetainedImageDependencies>>,
    image_wake: Option<winit::event_loop::EventLoopProxy<()>>,
    qualified_sdf_requests: Option<Box<Vec<TargetQualifiedButtonSdfRequest>>>,
    sdf_material_staging: Option<Box<crate::renderer::wgpu_renderer::SdfMaterialStaging>>,
    selected_sdf_materials: Option<Box<HashMap<TreeWidgetId, Option<SdfMaterialPublication>>>>,
    // P13 must populate this from genuine first Image references, before emission.
    // Reused retained scenes keep these references until their old E is removed.
    sdf_scene_custody: SdfSceneCustody,
    sdf_paint_inputs: Option<Box<HashMap<TreeWidgetId, crate::core::widget::ButtonSdfPaintInput>>>,
    sdf_scene_images: Option<Box<HashSet<ImageBindingIdentity>>>,
    sdf_output_bases: Option<Box<HashMap<TreeWidgetId, SdfOutputMaterialBasis>>>,
}

#[derive(Debug, Clone, PartialEq)]
struct TargetQualifiedButtonSdfRequest {
    request: crate::core::widget_tree::CapturedButtonSdfRequest,
    key: crate::renderer::sdf_material_status::SdfMaterialKey,
    // Keep current frame provenance even when the resource key remains equal.
    metrics: crate::renderer::custom_render_prepare::CustomRenderTargetMetrics,
}

/// Read the same enclosing scopes as retained composition, starting at the
/// subtree being painted. The Button's own child clip and scroll do not apply
/// to its local face. Both returned rects are in composed logical coordinates.
fn button_sdf_composition_placement(
    tree: &WidgetTree,
    root: NodeId,
    owner: NodeId,
    face: RectF,
) -> Option<(RectF, RectF)> {
    let mut ancestors = Vec::new();
    let mut id = owner;
    loop {
        let node = tree.node(id)?;
        if !tree.composite_presentation_visible(id) {
            return None;
        }
        if id == root {
            break;
        }
        id = node.parent?;
        ancestors.push(id);
    }

    let mut clip: Option<RectF> = None;
    let mut scroll = (0.0, 0.0);
    for id in ancestors.into_iter().rev() {
        let node = tree.node(id)?;
        let allocation = tree.get_absolute_paint_rect(id)?;
        let widget_clip = node
            .widget
            .clip_bounds()
            .map(|local| local.translate(allocation.x, allocation.y));
        for source in [tree.child_clip_source(id), widget_clip].into_iter().flatten() {
            let projected = source.translate(-scroll.0, -scroll.1);
            clip = Some(match clip {
                Some(enclosing) => enclosing.intersection(&projected)?,
                None => projected,
            });
        }
        // An owner's scrollport is fixed in the enclosing scope. Its offset
        // shifts only subsequent descendants, in the scene's outer-to-inner order.
        if let Some((x, y)) = node.widget.scroll_offset() {
            scroll = (scroll.0 + x, scroll.1 + y);
        }
    }
    let composed = face.translate(-scroll.0, -scroll.1);
    let visible = match clip {
        Some(clip) => composed.intersection(&clip)?,
        None => composed,
    };
    Some((composed, visible))
}

impl RetainedSceneCache {
    fn active_sdf_size_replacement_keys(
        &mut self,
        current: &[crate::renderer::wgpu_renderer::SdfMaterialFrameInput],
    ) -> Vec<crate::renderer::sdf_material_status::SdfMaterialKey> {
        use crate::renderer::custom_render_prepare::CustomRenderActivity;
        use crate::renderer::sdf_material_status::SdfMaterialStatus;

        let Some(bases) = self.sdf_output_bases.as_mut() else {
            return Vec::new();
        };
        let by_owner: HashMap<_, _> = current
            .iter()
            .map(|input| (input.key.owner(), input))
            .collect();
        let mut eligible = Vec::new();
        bases.retain(|owner, basis| {
            let Some(input) = by_owner.get(owner).copied() else {
                return false;
            };
            let old = &basis.input;
            let metrics = input.key.metrics();
            let same_request = input.source.has_pressed_cell()
                && input.source == old.source
                && input.key.tree_lifetime() == old.key.tree_lifetime()
                && input.key.metrics().surface_id == old.key.metrics().surface_id
                && input.key.revision() == old.key.revision()
                && metrics.scale_factor == old.key.metrics().scale_factor
                && matches!(metrics.activity, CustomRenderActivity::Active { .. });
            let failed = self
                .selected_sdf_materials
                .as_ref()
                .and_then(|selected| selected.get(owner))
                .and_then(Option::as_ref)
                .is_some_and(|publication| {
                    matches!(publication.status(), SdfMaterialStatus::Unavailable { .. })
                });
            if !same_request || failed {
                return false;
            }
            if basis.pending
                || metrics.final_logical_rect.size() != old.key.metrics().final_logical_rect.size()
            {
                basis.pending = true;
                eligible.push(input.key.clone());
            }
            true
        });
        if bases.is_empty() {
            self.sdf_output_bases = None;
        }
        eligible
    }

    fn cancel_obsolete_sdf_composition(
        &mut self,
        tree: &mut WidgetTree,
        eligible: &[crate::renderer::sdf_material_status::SdfMaterialKey],
    ) {
        for key in eligible {
            let owner = key.owner();
            // The current attempt must rebuild this local output and its composed
            // ancestors before it may submit; previous plan/output clones keep
            // their independent CPU/sampling protection.
            let mut node_id = tree.find_node_by_widget_id(owner);
            while let Some(id) = node_id {
                let Some(node) = tree.node(id) else { break };
                let ancestor = node.id;
                node_id = node.parent;
                self.entries.remove(&ancestor);
                self.replace_image_dependencies(ancestor, Vec::new());
            }
            tree.mark_paint_dirty_by_widget_id(owner);
            for (old, identity) in self.sdf_scene_custody.references() {
                if old.owner() == owner
                    && old.tree_lifetime() == key.tree_lifetime()
                    && old.metrics().surface_id == key.metrics().surface_id
                {
                    if let Some(images) = self.sdf_scene_images.as_mut() {
                        images.remove(&identity);
                    }
                    self.sdf_scene_custody.release_after_removal(&old, identity);
                }
            }
        }
    }

    fn note_sdf_target_output(&mut self, surface: SurfaceId) {
        let mut output = Vec::new();
        for qualified in self
            .qualified_sdf_requests
            .iter()
            .flat_map(|requests| requests.iter())
        {
            if qualified.key.metrics().surface_id != surface {
                continue;
            }
            let request = qualified.request.request();
            let Some(input) = self
                .sdf_paint_inputs
                .as_ref()
                .and_then(|inputs| inputs.get(&qualified.key.owner()))
                .filter(|input| {
                    input.key == qualified.key && input.requested_revision == request.revision
                })
            else {
                continue;
            };
            let Some(_) = input.image.as_ref().filter(|image| {
                image.binding.availability().is_ok()
                    && self
                        .sdf_scene_images
                        .as_ref()
                        .is_some_and(|images| images.contains(&image.binding.identity()))
            }) else {
                continue;
            };
            output.push(crate::renderer::wgpu_renderer::SdfMaterialFrameInput {
                key: qualified.key.clone(),
                request_revision: request.revision,
                source: request.source,
                pressed: request.pressed,
                hovered: request.hovered,
            });
        }
        if output.is_empty() {
            return;
        }
        let bases = self.sdf_output_bases.get_or_insert_with(Default::default);
        for input in output {
            bases.insert(
                input.key.owner(),
                SdfOutputMaterialBasis {
                    input,
                    pending: false,
                },
            );
        }
    }

    fn prepare_sdf_paint_inputs(&mut self, tree: &mut WidgetTree) {
        use crate::core::widget::{ButtonSdfPaintImage, ButtonSdfPaintInput};
        use crate::renderer::sdf_material_status::SdfMaterialStatus;

        if self.selected_sdf_materials.is_none() && self.sdf_paint_inputs.is_none() {
            return;
        }
        let previous = self.sdf_paint_inputs.take().unwrap_or_default();
        let mut next = HashMap::new();
        for current in self.current_sdf_frame_inputs(tree) {
            let owner = current.key.owner();
            let publication = self
                .selected_sdf_materials
                .as_ref()
                .and_then(|selected| selected.get(&owner))
                .and_then(Option::as_ref)
                .filter(|publication| {
                    publication.key() == &current.key
                        || self.sdf_material_staging.as_ref().is_some_and(|staging| {
                            staging.can_continue_selection(&current, publication.key())
                        })
                });
            let was_active = previous
                .get(&owner)
                .is_some_and(|input| input.key.tree_lifetime() == current.key.tree_lifetime());
            // Initial pending admission preserves the existing valid selection.
            // Once selected, missing renewed evidence omits SDF rather than
            // falling back to another material or reusing an obsolete image.
            if publication.is_none() && !was_active {
                continue;
            }
            let mut input = ButtonSdfPaintInput {
                requested_revision: current.request_revision,
                key: publication
                    .map(|publication| publication.key().clone())
                    .unwrap_or(current.key),
                image: None,
            };
            if let Some(SdfMaterialStatus::Ready { binding }) = publication.map(|p| p.status()) {
                let identity = binding.identity();
                if let Some(staging) = &self.sdf_material_staging {
                    if !self.sdf_scene_custody.has_reference(&input.key, identity) {
                        match staging.retain_image_reference(&input.key, identity) {
                            Ok(reference) => self.sdf_scene_custody.retain_reference(reference),
                            Err(error) => tracing::error!(
                                ?error,
                                ?owner,
                                "SDF Image acquisition rejected before Paint"
                            ),
                        }
                    }
                    if self.sdf_scene_custody.has_reference(&input.key, identity) {
                        if let Some((coverage, uv)) = staging.paint_mapping(
                            &input.key,
                            identity,
                            current.pressed,
                            current.hovered,
                        ) {
                            input.image = Some(ButtonSdfPaintImage {
                                binding: binding.clone(),
                                coverage,
                                uv,
                            });
                        }
                    }
                }
            }
            if previous.get(&owner) != Some(&input) {
                tree.mark_paint_dirty_by_widget_id(owner);
            }
            next.insert(owner, input);
        }
        for (owner, input) in previous.iter() {
            if !next.contains_key(owner) {
                // Discard only this owner's old local E. Its old composed root
                // remains protected until the normal retained Paint replaces it.
                self.entries.remove(owner);
                if tree.is_live_mount(input.key.tree_lifetime(), *owner) {
                    tree.mark_paint_dirty_by_widget_id(*owner);
                }
            }
        }
        if !next.is_empty() {
            self.sdf_paint_inputs = Some(Box::new(next));
        }
    }

    fn finish_sdf_scene_paint(&mut self, scene: Option<&SceneGraph>) {
        if self.sdf_scene_custody.references().is_empty() {
            self.sdf_scene_images = None;
            return;
        }
        if let Some(scene) = scene {
            fn collect(nodes: &[SceneNode], identities: &mut HashSet<ImageBindingIdentity>) {
                for node in nodes {
                    match node {
                        SceneNode::Image(image) => {
                            if let crate::core::scene::ImageTextureSource::Admitted(identity) =
                                image.texture_source
                            {
                                identities.insert(identity);
                            }
                        }
                        SceneNode::RetainedFragment(node) => collect(&node.children, identities),
                        SceneNode::Clip(node) => collect(&node.children, identities),
                        SceneNode::Layer(node) => collect(&node.children, identities),
                        SceneNode::Scroll(node) => collect(&node.children, identities),
                        _ => {}
                    }
                }
            }
            let mut identities = HashSet::new();
            collect(&scene.root, &mut identities);
            self.sdf_scene_images = Some(Box::new(identities));
        }
        for (key, identity) in self.sdf_scene_custody.references() {
            let owner = key.owner();
            let retained = self.entries.contains_key(&owner)
                && self
                    .image_dependencies
                    .as_ref()
                    .and_then(|dependencies| dependencies.by_owner.get(&owner))
                    .is_some_and(|bindings| {
                        bindings
                            .iter()
                            .any(|binding| binding.identity() == identity)
                    });
            let in_scene = self
                .sdf_scene_images
                .as_ref()
                .is_some_and(|identities| identities.contains(&identity));
            let replaced_eligibility = self
                .sdf_paint_inputs
                .as_ref()
                .and_then(|inputs| inputs.get(&owner))
                .is_some_and(|input| {
                    input.key != key
                        && input.image.as_ref().is_some_and(|image| {
                            image.binding.identity() == identity
                                && self.sdf_scene_custody.has_reference(&input.key, identity)
                        })
                });
            if (!retained && !in_scene) || replaced_eligibility {
                // Both replacement and composition have finished before this
                // release. Prior frame/plan/output clones retain their own use.
                self.sdf_scene_custody.release_after_removal(&key, identity);
                if !self.entries.contains_key(&owner) {
                    self.replace_image_dependencies(owner, Vec::new());
                }
            }
        }
    }

    fn commit_sdf_materials_before_paint(
        &mut self,
        renderer: &mut WgpuRenderer,
        tree: &mut WidgetTree,
    ) {
        if self.sdf_material_staging.is_none() && self.selected_sdf_materials.is_none() {
            return;
        }
        let current = self.current_sdf_frame_inputs(tree);
        let publications = self
            .sdf_material_staging
            .as_ref()
            .map(|staging| staging.publications_before_paint(renderer, &current))
            .unwrap_or_default();
        let mut selected = self.selected_sdf_materials.take().unwrap_or_default();
        selected.retain(|_, publication| {
            let Some(publication) = publication else {
                return false;
            };
            let key = publication.key();
            if current.iter().any(|input| {
                &input.key == key
                    || self
                        .sdf_material_staging
                        .as_ref()
                        .is_some_and(|staging| staging.can_continue_selection(input, key))
            }) {
                return true;
            }
            // Withdrawal/changed target is intentional absence, not Unavailable.
            // A removed or prior-tree owner has no current paint to invalidate.
            if tree.is_live_mount(key.tree_lifetime(), key.owner()) {
                tree.mark_paint_dirty_by_widget_id(key.owner());
            }
            false
        });
        for input in &current {
            let owner = input.key.owner();
            let next = publications
                .iter()
                .find(|(publication, _)| publication.key() == &input.key)
                .cloned()
                .or_else(|| {
                    let old = selected.get(&owner)?.as_ref()?;
                    self.sdf_material_staging.as_ref()?.continuing_publication(
                        renderer,
                        input,
                        old.key(),
                    )
                });
            let Some((publication, identity)) = next else {
                // Missing initial evidence has no invented status. A committed
                // image without renewed resource evidence must cease projection.
                if selected.remove(&owner).is_some() {
                    tree.mark_paint_dirty_by_widget_id(owner);
                }
                continue;
            };
            let committed_key = publication.key().clone();
            let slot = selected.entry(owner).or_insert(None);
            if let Err(error) =
                tree.publish_sdf_material(slot, &committed_key, identity, publication)
            {
                tracing::error!(?error, ?owner, "SDF pre-Paint material commit rejected");
            }
        }
        selected.retain(|_, publication| publication.is_some());
        if !selected.is_empty() {
            self.selected_sdf_materials = Some(selected);
        }
    }

    fn current_sdf_frame_inputs(
        &self,
        tree: &WidgetTree,
    ) -> Vec<crate::renderer::wgpu_renderer::SdfMaterialFrameInput> {
        self.qualified_sdf_requests
            .iter()
            .flat_map(|requests| requests.iter())
            .filter(|qualified| tree.is_current_button_sdf_request(&qualified.request))
            .map(|qualified| {
                let request = qualified.request.request();
                crate::renderer::wgpu_renderer::SdfMaterialFrameInput {
                    key: qualified.key.clone(),
                    request_revision: request.revision,
                    source: request.source,
                    pressed: request.pressed,
                    hovered: request.hovered,
                }
            })
            .collect()
    }

    fn admit_sdf_materials_after_paint(
        &mut self,
        renderer: &mut WgpuRenderer,
        tree: &WidgetTree,
    ) -> bool {
        if self.sdf_material_staging.is_none() {
            return false;
        }
        let current = self.current_sdf_frame_inputs(tree);
        let eligible = self.active_sdf_size_replacement_keys(&current);
        let cold: Vec<_> = current
            .into_iter()
            .filter(|input| !eligible.iter().any(|key| key == &input.key))
            .collect();
        let staging = self
            .sdf_material_staging
            .as_mut()
            .expect("existing Frame A owner");
        let changed = staging.admit_after_paint(renderer, &cold);
        changed || staging.needs_followup()
    }

    /// Only the final-layout, pre-preparation boundary supplies these inputs.
    /// This freezes target metadata; it neither prepares nor admits a material.
    fn qualify_sdf_requests_after_layout(
        &mut self,
        tree: &WidgetTree,
        root: NodeId,
        target: Option<CustomRenderTargetSnapshot>,
    ) {
        let Some(target) = target else {
            self.qualified_sdf_requests = None;
            return;
        };
        let mut qualified = Vec::new();
        for request in tree.snapshot_button_sdf_requests() {
            if !tree.is_current_button_sdf_request(&request) {
                continue;
            }
            let Some(node_id) = tree.find_by_id(request.owner()) else {
                continue;
            };
            if tree.node(node_id).is_none_or(|node| node.dirty_layout) {
                continue;
            }
            let (Some(rect), Some(viewport)) = (
                tree.get_absolute_paint_rect(node_id),
                tree.get_viewport(node_id),
            ) else {
                continue;
            };
            let Some((composed, visible)) =
                button_sdf_composition_placement(tree, root, node_id, rect)
            else {
                continue;
            };
            let Ok(metrics) = target.metrics_for_visible_rect(rect, viewport, Some(visible))
            else {
                continue;
            };
            let Ok(key) = crate::renderer::sdf_material_status::SdfMaterialKey::new(
                request.tree_lifetime().clone(),
                request.owner(),
                metrics.surface_id,
                if request.request().source.uses_basis_revision() {
                    request.request().basis_revision
                } else {
                    request.request().revision
                },
                metrics,
            ) else {
                continue;
            };
            qualified.push(TargetQualifiedButtonSdfRequest {
                request,
                key: key.with_composited_placement(composed, visible),
                metrics,
            });
        }
        if qualified.is_empty() {
            self.qualified_sdf_requests = None;
        } else if self.qualified_sdf_requests.as_deref() != Some(&qualified) {
            self.qualified_sdf_requests = Some(Box::new(qualified));
        }
    }
}

#[cfg(test)]
#[path = "app/sdf_button_gpu_tests.rs"]
mod sdf_button_gpu_tests;

#[cfg(test)]
#[path = "app/input_value_typography_tests.rs"]
mod input_value_typography_tests;

#[cfg(test)]
mod sdf_target_qualification_tests {
    use super::*;
    use crate::core::widget::Widget;
    use crate::renderer::custom_render_prepare::CustomRenderActivity;
    use crate::renderer::pixel_coverage::PhysicalExtent;
    use crate::renderer::sdf_material_status::{SdfMaterialKey, SdfMaterialRevision};
    use crate::widgets::{
        button::{Button, ButtonSdfRestingProfile},
        flex::Flex,
        label::Label,
    };

    #[test]
    fn app_qualifies_first_button_sdf_request_from_active_target_after_layout() {
        fn button(tree: &mut WidgetTree, node: NodeId) -> &mut Button {
            tree.node_mut(node)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<Button>()
                .unwrap()
        }

        let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
            .expect("SDF target qualification requires a real renderer");
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 240.0, 100.0));
        let surface =
            compositor.create_surface(0, RectF::new(0.0, 0.0, 240.0, 100.0), SceneKey::BASE);
        renderer
            .register_headless_render_target(surface, (480, 200), 2.0)
            .unwrap();
        assert!(renderer.target_has_active_extent(surface));
        let target = renderer.custom_render_target_snapshot(surface).unwrap();

        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let owner_node = tree.add_child(root, Box::new(Button::with_text("Stage")), None, 0);
        let peer = tree.add_child(root, Box::new(Label::new("unchanged peer")), None, 0);
        let owner = tree.node(owner_node).unwrap().id;
        let root_owner = tree.node(root).unwrap().id;
        let peer_owner = tree.node(peer).unwrap().id;
        assert!(!tree.has_custom_render_participants());
        assert!(tree.presentation_inbox.is_none());
        button(&mut tree, owner_node)
            .request_sdf_material(Some(ButtonSdfRestingProfile::Light))
            .unwrap();
        assert!(
            button(&mut tree, owner_node)
                .sdf_request_snapshot()
                .is_none()
        );
        assert!(tree.snapshot_button_sdf_requests().is_empty());

        let theme = Theme::default();
        let domains = InteractionDomains::new();
        let focus_before = (
            domains.primary_state().focus_manager.focused(),
            domains.primary_state().keyboard_mode,
        );
        let icons = crate::core::icons::builtin_registry();
        let mut text = crate::platform::font_manager_text_engine::FontManagerTextEngine::new();
        let mut harness = RetainedSceneTestHarness::new();
        let mut frame = |tree: &mut WidgetTree, harness: &mut RetainedSceneTestHarness, target| {
            harness.frame_with_optional_custom_render_target(
                tree,
                root,
                Constraints::tight(Size::new(240.0, 100.0)),
                &theme,
                &mut text,
                &icons,
                target,
                Some((&domains, WindowId::PRIMARY)),
            )
        };
        frame(&mut tree, &mut harness, Some(target));
        let first = harness.cache.qualified_sdf_requests.as_ref().unwrap()[0].clone();
        assert_eq!(
            harness.cache.qualified_sdf_requests.as_ref().unwrap().len(),
            1
        );
        assert_eq!(first.request.owner(), owner);
        assert_eq!(
            first.request.request().profile,
            ButtonSdfRestingProfile::Light
        );
        assert_eq!(
            first.request.request().revision,
            SdfMaterialRevision::initial()
        );
        assert!(!button(&mut tree, owner_node).needs_update());
        let metrics = target
            .metrics_for(
                tree.get_absolute_paint_rect(owner_node).unwrap(),
                tree.get_viewport(owner_node).unwrap(),
            )
            .unwrap();
        assert_eq!(metrics.surface_id, surface);
        assert_eq!(metrics.scale_factor, 2.0);
        assert_eq!(
            metrics.target_physical_extent,
            PhysicalExtent::new(480, 200)
        );
        assert_eq!(metrics.target_logical_extent, Size::new(240.0, 100.0));
        assert!(matches!(
            metrics.activity,
            CustomRenderActivity::Active { .. }
        ));
        assert_eq!(
            first.key,
            SdfMaterialKey::new(
                tree.snapshot_tree_lifetime(),
                owner,
                surface,
                first.request.request().revision,
                metrics,
            )
            .unwrap()
            .with_composited_placement(metrics.final_logical_rect, metrics.final_logical_rect)
        );

        let geometry = |tree: &WidgetTree| {
            [root, owner_node, peer].map(|id| {
                let node = tree.node(id).unwrap();
                (
                    node.id,
                    node.widget.id(),
                    tree.get_absolute_paint_rect(id),
                    tree.get_viewport(id),
                    node.last_constraints,
                )
            })
        };
        let original_geometry = geometry(&tree);
        #[cfg(debug_assertions)]
        let original_epochs =
            [root, owner_node, peer].map(|id| tree.node(id).unwrap().layout_epoch);
        let locals = [root_owner, owner, peer_owner].map(|id| harness.local_fragment(id).unwrap());
        button(&mut tree, owner_node)
            .request_sdf_material(Some(ButtonSdfRestingProfile::Light))
            .unwrap();
        let same_target = renderer.custom_render_target_snapshot(surface).unwrap();
        assert_eq!(same_target, target);
        let equal_frame = frame(&mut tree, &mut harness, Some(same_target));
        assert!(!equal_frame.scene_built && !equal_frame.visual_changed);
        assert_eq!(
            harness.cache.qualified_sdf_requests.as_deref().unwrap(),
            &vec![first.clone()]
        );

        button(&mut tree, owner_node)
            .request_sdf_material(Some(ButtonSdfRestingProfile::Dark))
            .unwrap();
        frame(&mut tree, &mut harness, Some(same_target));
        let dark = harness.cache.qualified_sdf_requests.as_ref().unwrap()[0].clone();
        assert_ne!(dark.key, first.key);
        assert_eq!(
            dark.request.request().profile,
            ButtonSdfRestingProfile::Dark
        );
        assert_eq!(
            dark.request.request().revision,
            first
                .request
                .request()
                .revision
                .checked_increment()
                .unwrap()
        );
        assert!(!tree.is_current_button_sdf_request(&first.request));
        assert_eq!(geometry(&tree), original_geometry);
        #[cfg(debug_assertions)]
        assert_eq!(
            [root, owner_node, peer].map(|id| tree.node(id).unwrap().layout_epoch),
            original_epochs
        );
        for (id, local) in [root_owner, owner, peer_owner].into_iter().zip(&locals) {
            assert!(Arc::ptr_eq(local, &harness.local_fragment(id).unwrap()));
        }
        assert_eq!(
            (
                domains.primary_state().focus_manager.focused(),
                domains.primary_state().keyboard_mode
            ),
            focus_before
        );

        button(&mut tree, owner_node)
            .request_sdf_material(None)
            .unwrap();
        frame(&mut tree, &mut harness, Some(same_target));
        assert!(harness.cache.qualified_sdf_requests.is_none());
        assert!(!tree.is_current_button_sdf_request(&dark.request));
        button(&mut tree, owner_node)
            .request_sdf_material(Some(ButtonSdfRestingProfile::Light))
            .unwrap();
        frame(&mut tree, &mut harness, Some(same_target));
        let restored = harness.cache.qualified_sdf_requests.as_ref().unwrap()[0].clone();
        tree.remove_node(owner_node);
        assert!(!tree.is_current_button_sdf_request(&restored.request));
        frame(&mut tree, &mut harness, Some(same_target));
        assert!(harness.cache.qualified_sdf_requests.is_none());
    }
}

struct RetainedImageDependencies {
    invalidations: Arc<ImageBindingInvalidations>,
    by_identity: HashMap<ImageBindingIdentity, HashSet<TreeWidgetId>>,
    by_owner: HashMap<TreeWidgetId, Vec<ImageBinding>>,
}

impl RetainedImageDependencies {
    fn new(wake: Option<&winit::event_loop::EventLoopProxy<()>>) -> Self {
        let wake = wake.cloned().map(|proxy| {
            Box::new(move || {
                let _ = proxy.send_event(());
            }) as Box<dyn Fn() + Send + Sync>
        });
        Self {
            invalidations: Arc::new(ImageBindingInvalidations::new(wake)),
            by_identity: HashMap::new(),
            by_owner: HashMap::new(),
        }
    }

    fn replace(&mut self, owner: TreeWidgetId, bindings: Vec<ImageBinding>) {
        if let Some(previous) = self.by_owner.remove(&owner) {
            for binding in previous {
                let identity = binding.identity();
                if let Some(owners) = self.by_identity.get_mut(&identity) {
                    owners.remove(&owner);
                    if owners.is_empty() {
                        self.by_identity.remove(&identity);
                    }
                }
            }
        }
        let mut unique = Vec::new();
        for binding in bindings {
            if unique.contains(&binding) {
                continue;
            }
            self.by_identity
                .entry(binding.identity())
                .or_default()
                .insert(owner);
            binding.observe(&self.invalidations);
            unique.push(binding);
        }
        if !unique.is_empty() {
            self.by_owner.insert(owner, unique);
        }
    }

    fn invalidate(&self, tree: &mut WidgetTree) {
        for identity in self.invalidations.take() {
            if let Some(owners) = self.by_identity.get(&identity) {
                for owner in owners {
                    tree.mark_paint_dirty_by_widget_id(*owner);
                }
            }
        }
    }
}

impl RetainedSceneCache {
    fn replace_image_dependencies(&mut self, owner: TreeWidgetId, bindings: Vec<ImageBinding>) {
        if bindings.is_empty() && self.image_dependencies.is_none() {
            return;
        }
        let dependencies = self.image_dependencies.get_or_insert_with(|| {
            Box::new(RetainedImageDependencies::new(self.image_wake.as_ref()))
        });
        dependencies.replace(owner, bindings);
        if dependencies.by_owner.is_empty() {
            self.image_dependencies = None;
        }
    }
}

pub(crate) fn drain_requested_images_for_reused_scene(renderer: &mut WgpuRenderer) {
    if renderer.has_pending_image_admissions() || renderer.has_pending_image_unregistrations() {
        renderer.drain_pending_image_registrations();
    }
}

struct CompiledAppAttempt {
    id: crate::core::frame_realization::AppFrameAttemptId,
    plots: Vec<crate::plot::PlotPreparationEvidence>,
    recorder: Option<AppFrameRecorder>,
    primary_output_ready: bool,
    startup_ready: bool,
    should_present: bool,
    render_time: Instant,
    build_scene_started: Instant,
    compile_started: Instant,
    draw_plan_us: u128,
}

struct SuspendedAppCompile {
    identity: crate::renderer::RendererPreparationIdentity,
    attempt: CompiledAppAttempt,
}

fn cancel_suspended_app_compile(
    renderer: &mut WgpuRenderer,
    suspended: &mut Option<SuspendedAppCompile>,
) {
    if let Some(waiting) = suspended.take() {
        renderer.cancel_pending_preparation(&waiting.identity);
    }
}

#[cfg(target_arch = "wasm32")]
fn browser_input_constraints(
    physical: winit::dpi::PhysicalSize<u32>,
    platform_density: f32,
    scale: f32,
    visible: Option<Size>,
) -> Constraints {
    let logical = Size::new(physical.width as f32 / scale, physical.height as f32 / scale);
    Constraints::loose(visible.map_or(logical, |visible| Size::new(
        logical.width.min(visible.width * platform_density / scale),
        logical.height.min(visible.height * platform_density / scale),
    )))
}

// Both immediate and asynchronously qualified frames use this same Encode and
// sealed submission path. No requested scene is rebuilt to settle a Promise.
fn finish_compiled_app_attempt(
    renderer: &mut WgpuRenderer,
    compiled: crate::renderer::sdf_frame_custody::SdfCompiledFrame,
    attempt: &mut CompiledAppAttempt,
    window: &winit::window::Window,
    base_surface_id: SurfaceId,
    primary_visible: &mut bool,
    required_text_faults: &mut RequiredTextFaultGuard,
    retained_scene_cache: &mut RetainedSceneCache,
    context: &mut AppContext,
) {
    let compile_us = attempt.compile_started.elapsed().as_micros();
    resize_profiler::add_compile_time_us(compile_us as u64);
    required_text_faults.compiled(attempt.id, compiled.plan());
    let plot_images: Vec<_> = if attempt.primary_output_ready {
        attempt.plots.iter().filter_map(|plot| {
            let front = plot.front.as_ref()?;
            let binding = renderer.compiled_plot_image(compiled.plan(), base_surface_id, front.texture_id());
            Some((front.clone(), binding))
        }).collect()
    } else { Vec::new() };
    if let Some(recorder) = &mut attempt.recorder { recorder.compiled_frame(&compiled); }
    let render_start = Instant::now();
    let outputs = renderer.render_sdf_frame(compiled).unwrap_or_else(|error| {
        tracing::error!(
            ?error,
            "SDF output custody failed; frame cancelled before submission"
        );
        Vec::new()
    });
    let render_us = render_start.elapsed().as_micros();
    resize_profiler::add_render_time_us(render_us as u64);
    let submit_start = Instant::now();
    for output in outputs {
        let surface_id = output.surface_id();
        required_text_faults.assert_output_allowed(attempt.id, surface_id);
        if surface_id == base_surface_id {
            let mut coherent = true;
            for (front, binding) in &plot_images {
                if let Some(required) = front.required_binding()
                    && (Some(required.identity()) != *binding || required.availability().is_err())
                {
                    coherent = false;
                    front.withdraw();
                    tracing::warn!(
                        texture_id = front.texture_id(),
                        "Current Plot image refused before target submission"
                    );
                }
            }
            if !coherent {
                renderer.gpu_resources().image_admission.notify();
                continue;
            }
        }
        if let Some(recorder) = &mut attempt.recorder {
            recorder.output_produced(surface_id);
        }
        if !*primary_visible && attempt.startup_ready && surface_id == base_surface_id {
            crate::platform::window::prepare_startup_visibility(window);
            if let Err(error) =
                renderer.submit_sdf_output_startup(output, || window.set_visible(true))
            {
                tracing::error!(
                    ?error,
                    "Startup Image custody validation failed; target not presented"
                );
                continue;
            }
            crate::platform::window::finish_startup_visibility(window);
            *primary_visible = true;
        } else if let Err(error) = renderer.submit_sdf_output(output) {
            tracing::error!(
                ?error,
                ?surface_id,
                "SDF submission rejected; target not presented"
            );
            continue;
        }
        required_text_faults.submitted_and_presented(attempt.id, surface_id);
        if surface_id == base_surface_id {
            for (front, binding) in &plot_images {
                if let Some(binding) = binding {
                    front.record_submitted(*binding);
                }
            }
        }
        retained_scene_cache.note_sdf_target_output(surface_id);
        context
            .ui_scale
            .set_output(surface_id, UiScaleTargetOutput::Submitted);
        if let Some(runtime) = &mut retained_scene_cache.presentation {
            runtime.submitted(attempt.id, surface_id, renderer.frame_epoch());
        }
        if let Some(recorder) = &mut attempt.recorder {
            recorder.submitted_and_presented(surface_id);
        }
    }
    let submit_us = submit_start.elapsed().as_micros();
    resize_profiler::add_submit_time_us(submit_us as u64);
    renderer.advance_frame();
    tracing::debug!(
        build_scene_us = attempt.build_scene_started.elapsed().as_micros(),
        draw_plan_us = attempt.draw_plan_us,
        compile_us,
        render_us,
        submit_us,
        "frame: pipeline stages"
    );
}

fn publish_framework_appearance(
    tree: &mut WidgetTree,
    cache: &mut RetainedSceneCache,
    next: Option<&FrameworkAppearanceSnapshot>,
) {
    let previous = cache.appearance.as_ref();
    if previous == next {
        return;
    }
    let mut owners: Vec<_> = previous
        .into_iter()
        .chain(next)
        .flat_map(FrameworkAppearanceSnapshot::owners)
        .collect();
    owners.sort_unstable_by_key(|owner| owner.0);
    owners.dedup();
    for owner in owners {
        if previous.map(|snapshot| snapshot.for_owner(owner))
            != next.map(|snapshot| snapshot.for_owner(owner))
        {
            if let Some(node) = tree.find_by_id(owner) {
                tree.mark_paint_dirty(node);
            }
        }
    }
    cache.appearance = next.cloned();
}

#[derive(Clone, PartialEq)]
struct RetainedTransientState {
    drag: Option<RetainedDragState>,
    tooltip: Option<TooltipRenderState>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct RetainedDragState {
    source_widget: TreeWidgetId,
    display_x_bits: u32,
    display_y_bits: u32,
    width_bits: u32,
    height_bits: u32,
    alpha_bits: u32,
}

impl RetainedDragState {
    fn capture(drag: &crate::core::drag_drop::DragSession) -> Self {
        Self {
            source_widget: drag.source_widget,
            display_x_bits: drag.display_pos.x.to_bits(),
            display_y_bits: drag.display_pos.y.to_bits(),
            width_bits: drag.source_size.width.to_bits(),
            height_bits: drag.source_size.height.to_bits(),
            alpha_bits: drag.ghost_alpha.to_bits(),
        }
    }
}

struct RetainedPaintOutcome {
    scene: Option<SceneGraph>,
    overlay_hit_regions: Vec<OverlayHitEntry>,
    visual_changed: bool,
}

struct RetainedPaintEnvironment<'a> {
    tree: &'a WidgetTree,
    theme: &'a Theme,
    text_engine: &'a mut dyn TextEngine,
    icon_registry: &'a crate::core::icon::IconRegistry,
    frame_time_ms: u64,
    timeline: &'a crate::core::animation::Timeline,
    interpolated_rects: &'a InterpolatedVisualRects,
    scale_factor: f32,
    focused_widget: Option<TreeWidgetId>,
    keyboard_mode: KeyboardAuthorityMode,
    appearance: Option<&'a FrameworkAppearanceSnapshot>,
    debug_outlines: bool,
    cache: &'a mut RetainedSceneCache,
    cleaned_nodes: Vec<NodeId>,
    recomposed_fragments: usize,
}

impl RetainedPaintEnvironment<'_> {
    fn build_fragment(&mut self, node_id: NodeId, depth: usize) -> Option<RetainedWidgetScene> {
        let node = self.tree.node(node_id)?;
        if !self.tree.composite_presentation_visible(node_id) {
            return None;
        }

        #[cfg(debug_assertions)]
        debug_assert!(
            node.layout_epoch > 0 && !node.dirty_layout,
            "SPEC-HAL-354: retained paint requires valid completed geometry for {:?}",
            node_id
        );

        let widget_id = node.id;
        let cached = self.cache.entries.get(&widget_id).cloned();
        if !node.dirty_composition {
            if let Some(cached) = cached {
                return Some(cached);
            }
        }

        let repaint_local = node.dirty_paint || cached.is_none();
        let painted = if repaint_local {
            self.paint_local_fragments(node_id, depth)?
        } else {
            let cached = cached.as_ref()?;
            PaintedLocalFragments {
                local: cached.local.clone(),
                overlay: cached.overlay.clone(),
                overlay_eligibility: cached.overlay_eligibility,
                overlay_hit_regions: cached.own_overlay_hit_regions.clone(),
                tooltip_triggers: cached.own_tooltip_triggers.clone(),
                #[cfg(debug_assertions)]
                key_widget_map: cached.own_key_widget_map.clone(),
            }
        };
        let local = painted.local;
        let overlay = painted.overlay;
        let overlay_eligibility = painted.overlay_eligibility;
        let own_overlay_hit_regions = painted.overlay_hit_regions;
        let own_tooltip_triggers = painted.tooltip_triggers;
        #[cfg(debug_assertions)]
        let own_key_widget_map = painted.key_widget_map;

        let (
            abs_rect,
            children,
            spec088_clip,
            clip_bounds,
            clip_rounded,
            scroll_offset,
        ) = {
            let node = self.tree.node(node_id)?;
            (
                self.tree
                    .get_absolute_paint_rect(node_id)
                    .unwrap_or(RectF::zero()),
                self.tree.control_subtree_children(node_id),
                self.tree.child_clip_source(node_id),
                node.widget.clip_bounds(),
                node.widget.clip_bounds_rounded(),
                node.widget.scroll_offset(),
            )
        };

        let mut builder = SceneBuilder::with_scale_factor(self.scale_factor);
        builder.push_retained_fragment(local.clone());
        let mut main_affordances = Vec::new();
        let mut overlay_hit_regions = own_overlay_hit_regions.clone();
        let mut tooltip_triggers = own_tooltip_triggers.clone();
        #[cfg(debug_assertions)]
        let mut key_widget_map = own_key_widget_map.clone();

        if let Some(source) = spec088_clip {
            builder.begin_clip(source, None);
        }
        let absolute_clip = clip_bounds.map(|clip_rect| {
            RectF::new(
                abs_rect.x + clip_rect.x,
                abs_rect.y + clip_rect.y,
                clip_rect.width,
                clip_rect.height,
            )
        });
        if let Some(abs_clip) = absolute_clip {
            #[cfg(debug_assertions)]
            if std::env::var("HALCYON_DEBUG_CLIPS").is_ok() {
                paint_clip_debug_outline(&mut builder, abs_clip);
            }
            builder.begin_clip(abs_clip, clip_rounded.map(Into::into));
        }
        if let Some(offset) = scroll_offset {
            builder.begin_scroll(offset);
        }

        for (child_id, member) in children {
            if let Some(child_rect) = self.tree.get_absolute_paint_rect(child_id) {
                if child_rect.width <= 0.0 && child_rect.height <= 0.0 {
                    continue;
                }
            }
            if let Some(child) = self.build_fragment(child_id, depth + 1) {
                builder.push_control_subtree_fragment(child.composed.clone(), member);
                for export in child.main_affordances {
                    if export.member.scope == widget_id {
                        builder.push_control_subtree_fragment(export.nodes, Some(export.member));
                    } else {
                        let mut scoped = SceneBuilder::with_scale_factor(self.scale_factor);
                        if let Some(source) = spec088_clip {
                            scoped.begin_clip(source, None);
                        }
                        if let Some(clip) = absolute_clip {
                            scoped.begin_clip(clip, clip_rounded.map(Into::into));
                        }
                        if let Some(offset) = scroll_offset {
                            scoped.begin_scroll(offset);
                        }
                        scoped.push_retained_fragment(export.nodes);
                        if scroll_offset.is_some() {
                            scoped.end_scroll();
                        }
                        if absolute_clip.is_some() {
                            scoped.end_clip();
                        }
                        if spec088_clip.is_some() {
                            scoped.end_clip();
                        }
                        main_affordances.push(MainAffordanceExport {
                            member: export.member,
                            nodes: Arc::from(scoped.build().root),
                        });
                    }
                }
                overlay_hit_regions.extend(child.overlay_hit_regions);
                tooltip_triggers.extend(child.tooltip_triggers.iter().cloned());
                #[cfg(debug_assertions)]
                merge_retained_key_widget_map(&mut key_widget_map, &child.key_widget_map);
            }
        }

        if scroll_offset.is_some() {
            builder.end_scroll();
        }
        if clip_bounds.is_some() {
            builder.end_clip();
        }
        if spec088_clip.is_some() {
            builder.end_clip();
        }
        if let Some(member) = self.tree.control_subtree_main_affordance(node_id) {
            overlay_eligibility.assert_exportable();
            main_affordances.push(MainAffordanceExport {
                member,
                nodes: overlay.clone(),
            });
        } else {
            builder.push_retained_fragment(overlay.clone());
        }

        let composed = Arc::<[SceneNode]>::from(builder.build().root);
        let retained = RetainedWidgetScene {
            local,
            overlay,
            overlay_eligibility,
            own_overlay_hit_regions,
            own_tooltip_triggers,
            composed,
            main_affordances,
            overlay_hit_regions,
            tooltip_triggers,
            #[cfg(debug_assertions)]
            own_key_widget_map,
            #[cfg(debug_assertions)]
            key_widget_map,
        };
        self.cache.entries.insert(widget_id, retained.clone());
        self.cleaned_nodes.push(node_id);
        self.recomposed_fragments += 1;
        Some(retained)
    }

    fn paint_local_fragments(
        &mut self,
        node_id: NodeId,
        depth: usize,
    ) -> Option<PaintedLocalFragments> {
        let node = self.tree.node(node_id)?;
        let widget_id = node.id;
        let abs_rect = self
            .tree
            .get_absolute_paint_rect(node_id)
            .unwrap_or(RectF::zero());
        let visual_rect = self
            .interpolated_rects
            .get(&widget_id)
            .copied()
            .unwrap_or(abs_rect);
        let children = self.tree.children(node_id);

        let mut local_builder = SceneBuilder::with_scale_factor(self.scale_factor);
        let mut local_overlay_hit_regions = Vec::new();
        let mut local_tooltip_triggers = Vec::new();
        {
            let mut cx = PaintContext::new_with_overlay_output(
                self.tree,
                &mut local_builder,
                self.theme,
                self.text_engine,
                self.icon_registry,
                self.frame_time_ms,
                self.timeline,
                self.interpolated_rects,
                OverlayHitOutput::Retained(&mut local_overlay_hit_regions),
                &mut local_tooltip_triggers,
                self.scale_factor,
                self.focused_widget,
                self.keyboard_mode,
            );
            crate::core::deferred_wiring::assert_sealed_for_phase(node.widget.as_ref(), "paint");
            cx.set_current_node(node_id);
            cx.set_appearance_snapshot(self.appearance);
            cx.set_button_sdf_material(
                self.cache
                    .sdf_paint_inputs
                    .as_ref()
                    .and_then(|inputs| inputs.get(&widget_id)),
            );
            cx.scene.set_current_painting_widget(widget_id.0);
            resize_profiler::inc_local_paint();
            node.widget.paint(&mut cx, visual_rect, &children);
            cx.paint_focus_indicator_for(widget_id, visual_rect);
            if self.debug_outlines {
                paint_debug_outline(&mut cx, visual_rect, depth);
            }
            cx.scene.clear_current_painting_widget();
        }
        let mut image_dependencies = local_builder.take_admitted_image_dependencies();
        let local_scene = local_builder.build();
        #[cfg(debug_assertions)]
        let mut own_key_widget_map = local_scene.key_widget_map().clone();
        let local = Arc::<[SceneNode]>::from(local_scene.root);

        let mut overlay_builder = SceneBuilder::with_scale_factor(self.scale_factor);
        let mut overlay_hit_regions = Vec::new();
        let mut overlay_tooltip_triggers = Vec::new();
        {
            let mut cx = PaintContext::new_with_overlay_output(
                self.tree,
                &mut overlay_builder,
                self.theme,
                self.text_engine,
                self.icon_registry,
                self.frame_time_ms,
                self.timeline,
                self.interpolated_rects,
                OverlayHitOutput::Retained(&mut overlay_hit_regions),
                &mut overlay_tooltip_triggers,
                self.scale_factor,
                self.focused_widget,
                self.keyboard_mode,
            );
            cx.set_current_node(node_id);
            cx.set_appearance_snapshot(self.appearance);
            cx.scene.set_current_painting_widget(widget_id.0);
            node.widget.paint_overlay(&mut cx, abs_rect, widget_id);
            cx.scene.clear_current_painting_widget();
        }
        image_dependencies.extend(overlay_builder.take_admitted_image_dependencies());
        self.cache
            .replace_image_dependencies(widget_id, image_dependencies);
        let overlay_scene = overlay_builder.build();
        #[cfg(debug_assertions)]
        merge_retained_key_widget_map(&mut own_key_widget_map, overlay_scene.key_widget_map());
        let overlay = Arc::<[SceneNode]>::from(overlay_scene.root);
        let overlay_eligibility = MainAffordanceEligibility::capture(
            &overlay,
            !overlay_hit_regions.is_empty(),
            !overlay_tooltip_triggers.is_empty(),
        );

        local_overlay_hit_regions.extend(overlay_hit_regions);
        local_tooltip_triggers.extend(overlay_tooltip_triggers);
        Some(PaintedLocalFragments {
            local,
            overlay,
            overlay_eligibility,
            overlay_hit_regions: local_overlay_hit_regions,
            tooltip_triggers: local_tooltip_triggers,
            #[cfg(debug_assertions)]
            key_widget_map: own_key_widget_map,
        })
    }
}

#[cfg(debug_assertions)]
fn merge_retained_key_widget_map(
    destination: &mut HashMap<SceneNodeKey, u64>,
    source: &HashMap<SceneNodeKey, u64>,
) {
    for (key, widget_id) in source {
        let previous = destination.insert(*key, *widget_id);
        debug_assert!(
            previous.is_none(),
            "SPEC-HAL-083: retained SceneNodeKey {:?} was emitted more than once",
            key
        );
    }
}

fn paint_debug_outline(cx: &mut PaintContext, visual_rect: RectF, depth: usize) {
    let one_px = 1.0 / cx.scale_factor;
    let thick = 3.0 * one_px;
    let outline_color = match depth % 4 {
        0 => crate::core::paint::Color::from_srgb(1.0, 0.0, 0.0, 0.8),
        1 => crate::core::paint::Color::from_srgb(0.0, 0.8, 0.0, 0.8),
        2 => crate::core::paint::Color::from_srgb(0.0, 0.4, 1.0, 0.8),
        _ => crate::core::paint::Color::from_srgb(1.0, 0.6, 0.0, 0.8),
    };
    cx.scene.push_rect(
        RectF::new(visual_rect.x, visual_rect.y, visual_rect.width, thick),
        outline_color,
        99,
        None,
    );
    cx.scene.push_rect(
        RectF::new(
            visual_rect.x,
            visual_rect.y + visual_rect.height - thick,
            visual_rect.width,
            thick,
        ),
        outline_color,
        99,
        None,
    );
    cx.scene.push_rect(
        RectF::new(visual_rect.x, visual_rect.y, thick, visual_rect.height),
        outline_color,
        99,
        None,
    );
    cx.scene.push_rect(
        RectF::new(
            visual_rect.x + visual_rect.width - thick,
            visual_rect.y,
            thick,
            visual_rect.height,
        ),
        outline_color,
        99,
        None,
    );
}

#[cfg(debug_assertions)]
fn paint_clip_debug_outline(builder: &mut SceneBuilder, rect: RectF) {
    let color = crate::core::paint::Color::from_srgb(1.0, 0.0, 1.0, 0.8).into();
    let width = 2.0;
    builder.push_rect(
        RectF::new(rect.x, rect.y, rect.width, width),
        color,
        100,
        None,
    );
    builder.push_rect(
        RectF::new(rect.x, rect.y + rect.height - width, rect.width, width),
        color,
        100,
        None,
    );
    builder.push_rect(
        RectF::new(rect.x, rect.y, width, rect.height),
        color,
        100,
        None,
    );
    builder.push_rect(
        RectF::new(rect.x + rect.width - width, rect.y, width, rect.height),
        color,
        100,
        None,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_tree_reusing(
    tree: &mut WidgetTree,
    root: NodeId,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
    icon_registry: &crate::core::icon::IconRegistry,
    frame_time_ms: u64,
    timeline: &crate::core::animation::Timeline,
    interpolated_rects: &InterpolatedVisualRects,
    scale_factor: f32,
    active_drag: Option<&RetainedDragState>,
    tooltip_triggers: &mut Vec<crate::model::tooltip::TooltipTrigger>,
    tooltip_render: TooltipSceneInput<'_>,
    focused_widget: Option<TreeWidgetId>,
    keyboard_mode: KeyboardAuthorityMode,
    appearance: Option<&FrameworkAppearanceSnapshot>,
    force_scene: bool,
    recycled_scene: &mut Option<RecycledSceneStorage>,
    retained_cache: &mut RetainedSceneCache,
    mut presentation: Option<&mut PresentationRuntime>,
    presentation_target: Option<CustomRenderTargetSnapshot>,
    debug_outlines: bool,
) -> RetainedPaintOutcome {
    tree.assert_control_subtree_orders_current();
    let structure_generation = tree.structure_generation();
    if retained_cache.structure_generation != structure_generation {
        retained_cache.entries.clear();
        retained_cache.image_dependencies = None;
        retained_cache.structure_generation = structure_generation;
    }
    if let Some(dependencies) = &retained_cache.image_dependencies {
        dependencies.invalidate(tree);
    }
    let context_key = RetainedPaintContextKey {
        scale_factor_bits: scale_factor.to_bits(),
        focused_widget,
        keyboard_mode,
        debug_outlines,
    };
    if let Some(previous) = retained_cache.context_key {
        if previous.focused_widget != focused_widget || previous.keyboard_mode != keyboard_mode {
            for owner in previous.focused_widget.into_iter().chain(focused_widget) {
                if let Some(node) = tree.find_by_id(owner) {
                    tree.mark_paint_dirty(node);
                }
            }
        }
    }
    if retained_cache.context_key.map(|key| key.scale_factor_bits)
        != Some(context_key.scale_factor_bits)
        || cfg!(debug_assertions) && std::env::var("HALCYON_DEBUG_CLIPS").is_ok()
    {
        tree.mark_subtree_paint_dirty(root);
    }
    retained_cache.context_key = Some(context_key);
    for (owner, rect) in &retained_cache.interpolated_rects {
        if interpolated_rects.get(owner) != Some(rect) {
            tree.mark_paint_dirty_by_widget_id(*owner);
        }
    }
    for (owner, rect) in interpolated_rects {
        if retained_cache.interpolated_rects.get(owner) != Some(rect) {
            tree.mark_paint_dirty_by_widget_id(*owner);
        }
    }
    retained_cache
        .interpolated_rects
        .clone_from(interpolated_rects);
    tree.invalidate_changed_combo_popup_hits();

    let drag_state = active_drag.cloned();

    let root_widget_id = tree.node(root).map(|node| node.id);
    let root_is_clean = tree.node(root).is_some_and(|node| !node.dirty_composition);
    if !force_scene && root_is_clean {
        if let Some(root_scene) =
            root_widget_id.and_then(|widget_id| retained_cache.entries.get(&widget_id))
        {
            let transient_state = RetainedTransientState {
                drag: drag_state,
                tooltip: tooltip_render.resolve(&root_scene.tooltip_triggers, theme, text_engine),
            };
            if retained_cache.transient_state.as_ref() == Some(&transient_state) {
                tooltip_triggers.extend(root_scene.tooltip_triggers.iter().cloned());
                return RetainedPaintOutcome {
                    scene: None,
                    overlay_hit_regions: root_scene.overlay_hit_regions.clone(),
                    visual_changed: false,
                };
            }
        }
    }

    let (root_scene, cleaned_nodes, recomposed_fragments) = {
        let mut environment = RetainedPaintEnvironment {
            tree,
            theme,
            text_engine,
            icon_registry,
            frame_time_ms,
            timeline,
            interpolated_rects,
            scale_factor,
            focused_widget,
            keyboard_mode,
            appearance,
            debug_outlines,
            cache: retained_cache,
            cleaned_nodes: Vec::new(),
            recomposed_fragments: 0,
        };
        let root_scene = environment.build_fragment(root, 0).unwrap_or_default();
        assert!(
            root_scene.main_affordances.is_empty(),
            "INV-359-MAIN-AFFORDANCE-ONCE: unconsumed export at scene root"
        );
        (
            root_scene,
            environment.cleaned_nodes,
            environment.recomposed_fragments,
        )
    };

    for node_id in cleaned_nodes {
        if let Some(node) = tree.node_mut(node_id) {
            node.dirty_paint = false;
            node.dirty_composition = false;
            node.dirty_flags = WidgetDirty::Unchanged;
        }
    }

    let root_scene = match presentation.as_deref_mut() {
        Some(runtime) => runtime.compose(
            tree,
            retained_cache,
            root,
            &root_scene,
            text_engine,
            scale_factor,
            presentation_target,
            interpolated_rects,
            appearance,
        ),
        None => root_scene,
    };
    tooltip_triggers.extend(root_scene.tooltip_triggers.iter().cloned());
    let tooltip_render = tooltip_render.resolve(tooltip_triggers, theme, text_engine);
    let transient_state = RetainedTransientState {
        drag: drag_state,
        tooltip: tooltip_render.clone(),
    };
    let transient_changed = retained_cache.transient_state.as_ref() != Some(&transient_state);
    retained_cache.transient_state = Some(transient_state);
    let mut overlay_hit_regions = root_scene.overlay_hit_regions;
    let mut scene_builder = recycled_scene.take().map_or_else(
        || SceneBuilder::with_scale_factor(scale_factor),
        |storage| SceneBuilder::with_recycled_storage(scale_factor, storage),
    );
    scene_builder.set_clear_color(theme.colors.surfaces.base0.into());
    scene_builder.push_retained_fragment(root_scene.composed);
    #[cfg(debug_assertions)]
    scene_builder.extend_retained_key_widget_map(&root_scene.key_widget_map);

    {
        let mut cx = PaintContext::new_with_overlay_output(
            tree,
            &mut scene_builder,
            theme,
            text_engine,
            icon_registry,
            frame_time_ms,
            timeline,
            interpolated_rects,
            OverlayHitOutput::Retained(&mut overlay_hit_regions),
            tooltip_triggers,
            scale_factor,
            focused_widget,
            keyboard_mode,
        );

        if let Some(drag) = active_drag {
            let ghost_alpha = f32::from_bits(drag.alpha_bits);
            if ghost_alpha > 0.001 {
                if let Some(node_id) = cx.tree.find_node_by_widget_id(drag.source_widget) {
                    let ghost_rect = RectF::new(
                        f32::from_bits(drag.display_x_bits) + 8.0,
                        f32::from_bits(drag.display_y_bits) + 8.0,
                        f32::from_bits(drag.width_bits),
                        f32::from_bits(drag.height_bits),
                    );
                    if let Some(node) = cx.tree.node(node_id) {
                        node.widget
                            .paint_drag_proxy(&mut cx, ghost_rect, ghost_alpha);
                    }
                }
            }
        }

        if let Some(tooltip) = tooltip_render.as_ref() {
            crate::widgets::tooltip_surface::TooltipSurface::paint_standalone(
                &mut cx,
                tooltip.anchor,
                &tooltip.content,
            );
        }
    }

    RetainedPaintOutcome {
        scene: Some(scene_builder.build()),
        overlay_hit_regions,
        visual_changed: recomposed_fragments > 0 || transient_changed,
    }
}

/// THE HALCYON COORDINATE MODEL - SPEC-HAL-024 Stage 7
/// Paint traversal uses `absolute_paint_rect` as the single source of truth.
/// Scroll offset is already baked into `absolute_paint_rect` by `compute_absolute_paint_rects()`.
///
/// SPEC-HAL-035: ancestor_dirty indicates whether any ancestor is dirty.
/// If this node AND all ancestors are Unchanged, we can skip painting entirely.
fn paint_node(
    node_id: NodeId,
    cx: &mut PaintContext,
    ancestor_dirty: bool,
    depth: usize,
    debug_outlines: bool,
) {
    if depth == 0 {
        cx.tree.assert_control_subtree_orders_current();
    }
    // Get node
    let node = match cx.tree.node(node_id) {
        Some(n) => n,
        None => return,
    };

    if !cx.tree.composite_presentation_visible(node_id) {
        return;
    }

    // DEBUG: INV-PAINT-REQUIRES-LAYOUT-EPOCH assertion.
    // Reused geometry may originate in an earlier completed layout epoch.
    #[cfg(debug_assertions)]
    {
        debug_assert!(
            node.layout_epoch > 0 && !node.dirty_layout,
            "INV-PAINT-REQUIRES-LAYOUT-EPOCH VIOLATION: node {:?} painted with invalid \
             retained geometry (layout_epoch={}, dirty_layout={})",
            node_id,
            node.layout_epoch,
            node.dirty_layout
        );
    }

    // SPEC-HAL-035: Check dirty flags for skip optimization
    let dirty_flags = node.dirty_flags;
    let this_dirty = dirty_flags != WidgetDirty::Unchanged;
    let mut subtree_dirty = ancestor_dirty || this_dirty;

    // Force repaint for widgets that need continuous animation frames.
    // needs_animation() == true means the widget's visual output changes
    // every frame (live data, ongoing animation).
    subtree_dirty = subtree_dirty || node.widget.needs_animation();

    // SPEC-HAL-035: If neither this node nor any ancestor is dirty, skip entirely
    // This is a conservative check - we only skip when we're certain nothing changed
    if !subtree_dirty {
        return;
    }

    // SPEC-HAL-024 Stage 7: Use pre-computed absolute_paint_rect as canonical geometry
    // SPEC-HAL-086 Stage 7: This rect is in absolute logical coordinates WITHOUT scroll applied.
    // Scroll transforms are now in the scene graph via ScrollNode, not baked into positions.
    // SPEC-HAL-141: Use getter for private geometry field
    let abs_rect = cx
        .tree
        .get_absolute_paint_rect(node_id)
        .unwrap_or(RectF::zero());

    // SPEC-HAL-078 Stage 3: Store widget ID for paint-time interpolation lookup
    let widget_id = node.id;

    // HAL088 §17: a declaring allocation, not an inherited viewport aggregate.
    let spec088_clip = cx.tree.child_clip_source(node_id);

    // Get children before calling widget.paint (to avoid borrow conflicts)
    let children = cx.tree.children(node_id);

    // Check if widget needs clipping and/or scrolling for its children
    let (clip_bounds, clip_rounded, scroll_offset) = if let Some(node) = cx.tree.node(node_id) {
        let bounds = node.widget.clip_bounds();
        // SPEC-R-020 Stage 5: Query rounded corners only if clipping is active
        let rounded = if bounds.is_some() {
            node.widget.clip_bounds_rounded()
        } else {
            None
        };
        // SPEC-HAL-086 Stage 7: Get scroll offset for scene graph scroll node
        let scroll = node.widget.scroll_offset();
        (bounds, rounded, scroll)
    } else {
        (None, None, None)
    };

    // SPEC-HAL-078 Stage 3: Compute visual rect for paint (may be interpolated)
    // LT-INV-30: Layout remains authoritative (abs_rect unchanged)
    // LT-INV-31: Interpolation is paint-only (only affects visual_rect)
    // LT-INV-32: Input & hit-testing use non-interpolated geometry
    let visual_rect = cx.visual_rect_for_paint(widget_id, abs_rect);

    // SPEC Section 6: Call widget.paint with visual rect (may be interpolated)
    // Widget must paint ONLY itself, NOT its children
    // LT-INV-33: No mutation of WidgetTree during paint
    if let Some(node) = cx.tree.node(node_id) {
        // SPEC-HAL-154: Centralized paint guard (debug-only).
        crate::core::deferred_wiring::assert_sealed_for_phase(node.widget.as_ref(), "paint");

        // SPEC-HAL-190: Set current node for authority lookup.
        cx.set_current_node(node_id);

        // SPEC-HAL-083 Phase-9: Set current painting widget for key emission tracking
        #[cfg(debug_assertions)]
        cx.scene.set_current_painting_widget(widget_id.0);

        node.widget.paint(cx, visual_rect, &children);

        // SPEC-HAL-083 Phase-9: Clear current painting widget after paint
        #[cfg(debug_assertions)]
        cx.scene.clear_current_painting_widget();
    }

    // SPEC-HAL-328 §12: Emit the framework focus indicator inside the same
    // scroll-node / clip scope as the widget's own primitives. paint_node's
    // ancestors have already pushed `begin_scroll` / `begin_clip` wrappings
    // for any scroll containers between root and this node, so the indicator
    // primitive gets the same scroll translation as everything the widget
    // just painted. No-op if widget_id is not the focused widget or if the
    // widget opts out via `paints_own_focus_indicator() == true`.
    cx.paint_focus_indicator_for(widget_id, visual_rect);

    // SPEC-HAL-093 v3: Debug widget outline overlay (toggled by F12).
    if debug_outlines {
        let one_px = 1.0 / cx.scale_factor;
        let thick = 3.0 * one_px; // 3 physical pixels — visible in screenshots
        let outline_color = match depth % 4 {
            0 => crate::core::paint::Color::from_srgb(1.0, 0.0, 0.0, 0.8), // Red
            1 => crate::core::paint::Color::from_srgb(0.0, 0.8, 0.0, 0.8), // Green
            2 => crate::core::paint::Color::from_srgb(0.0, 0.4, 1.0, 0.8), // Blue
            _ => crate::core::paint::Color::from_srgb(1.0, 0.6, 0.0, 0.8), // Orange
        };
        // Top
        cx.scene.push_rect(
            RectF::new(visual_rect.x, visual_rect.y, visual_rect.width, thick),
            outline_color,
            99,
            None,
        );
        // Bottom
        cx.scene.push_rect(
            RectF::new(
                visual_rect.x,
                visual_rect.y + visual_rect.height - thick,
                visual_rect.width,
                thick,
            ),
            outline_color,
            99,
            None,
        );
        // Left
        cx.scene.push_rect(
            RectF::new(visual_rect.x, visual_rect.y, thick, visual_rect.height),
            outline_color,
            99,
            None,
        );
        // Right
        cx.scene.push_rect(
            RectF::new(
                visual_rect.x + visual_rect.width - thick,
                visual_rect.y,
                thick,
                visual_rect.height,
            ),
            outline_color,
            99,
            None,
        );
    }

    // This child boundary precedes this owner's ScrollNode.
    if let Some(source) = spec088_clip {
        cx.scene.begin_clip(source, None);
    }

    // SPEC Section 5: Paint traversal applies clipping, not widgets
    // If widget needs clipping, wrap children in a clip node
    if let Some(clip_rect) = clip_bounds {
        // Convert relative clip bounds to absolute coordinates
        let abs_clip = RectF::new(
            abs_rect.x + clip_rect.x,
            abs_rect.y + clip_rect.y,
            clip_rect.width,
            clip_rect.height,
        );

        // Stage 42H: Debug overlay for clip visualization.
        // INV-42H-4 (Clip Stack Validity): Visualize clip rects to verify correctness.
        // Feature-gated: only in debug builds with explicit env var.
        #[cfg(debug_assertions)]
        if std::env::var("HALCYON_DEBUG_CLIPS").is_ok() {
            // Draw colored outline for clip rect (z-order 100 to appear on top)
            // Using 4 edge rectangles since PaintSink has simplified push_border_rect
            let outline_color = crate::core::paint::Color::from_srgb(1.0, 0.0, 1.0, 0.8); // Magenta
            let bw = 2.0; // border width
            // Top edge
            cx.scene.push_rect(
                RectF::new(abs_clip.x, abs_clip.y, abs_clip.width, bw),
                outline_color,
                100,
                cx.scene_key,
            );
            // Bottom edge
            cx.scene.push_rect(
                RectF::new(
                    abs_clip.x,
                    abs_clip.y + abs_clip.height - bw,
                    abs_clip.width,
                    bw,
                ),
                outline_color,
                100,
                cx.scene_key,
            );
            // Left edge
            cx.scene.push_rect(
                RectF::new(abs_clip.x, abs_clip.y, bw, abs_clip.height),
                outline_color,
                100,
                cx.scene_key,
            );
            // Right edge
            cx.scene.push_rect(
                RectF::new(
                    abs_clip.x + abs_clip.width - bw,
                    abs_clip.y,
                    bw,
                    abs_clip.height,
                ),
                outline_color,
                100,
                cx.scene_key,
            );
        }

        // SPEC-R-020 Stage 5: Pass rounded corners to scene builder
        cx.scene.begin_clip(abs_clip, clip_rounded);
    }

    // SPEC-HAL-086 Stage 7: If widget has scroll offset, wrap children in ScrollNode
    // ScrollNode applies translation during batcher flattening, not during layout
    if let Some(offset) = scroll_offset {
        cx.scene.begin_scroll(offset);
    }

    // SPEC-HAL-024 Stage 7: Children already have their own absolute_paint_rect
    // SPEC-HAL-086 Stage 7: Children's absolute_paint_rect no longer has scroll baked in.
    // Scroll transform is applied by ScrollNode during batcher flattening.
    // SPEC-HAL-035: Propagate subtree_dirty to children
    for (child_id, member) in cx.tree.control_subtree_children(node_id) {
        // Skip children whose rect has been collapsed to zero
        // by a content multiplexer (e.g. TabSwitcher hides inactive tabs by
        // setting rect to zero). Layout was still run on these nodes (so
        // INV-PAINT-REQUIRES-LAYOUT-EPOCH holds), but they must not paint.
        if let Some(child_rect) = cx.tree.get_absolute_paint_rect(child_id) {
            if child_rect.width <= 0.0 && child_rect.height <= 0.0 {
                continue;
            }
        }
        if let Some(member) = member {
            cx.scene.begin_control_subtree_member(member);
        }
        paint_node(child_id, cx, subtree_dirty, depth + 1, debug_outlines);
        if member.is_some() {
            cx.scene.end_control_subtree_member();
        }
    }

    // SPEC-HAL-086 Stage 7: End scroll transform if we started one
    if scroll_offset.is_some() {
        cx.scene.end_scroll();
    }

    // End clipping if we started it
    if clip_bounds.is_some() {
        cx.scene.end_clip();
    }

    // SPEC-HAL-088 Stage 5: End viewport clip if we started one
    if spec088_clip.is_some() {
        cx.scene.end_clip();
    }

    // Paint overlay elements (e.g., scrollbars) after children
    // Pass tree-managed widget_id (node.id) for scene nodes that need hit-test routing
    if let Some(node) = cx.tree.node(node_id) {
        let tree_widget_id = node.id;
        node.widget.paint_overlay(cx, abs_rect, tree_widget_id);
    }
}

// ============================================================================
// SPEC-HAL-044: UI Engine - Dedicated UI Thread Abstraction
// ============================================================================

/// SPEC-HAL-044: Configuration for spawning a UI thread.
///
/// Contains only Send-able configuration. The widget tree is built inside
/// the UI thread via a builder closure, so widgets don't need to be Send.
pub struct UiThreadConfig {
    /// Application input policy installed before the first input and paint.
    pub ui_interaction_policy: crate::core::event::UiInteractionPolicy,
    /// Theme for widget rendering
    pub theme: Theme,
    /// Text engine for layout/paint (must be Send)
    pub text_engine: Box<dyn TextEngine + Send>,
    /// Initial layout constraints
    pub initial_constraints: Constraints,
    /// SPEC-HAL-018 Stage 14: Optional initial screen builder.
    /// If provided, this closure is called inside the UI thread to create
    /// the initial screen, which is then pushed onto the screen stack.
    /// The closure runs in the UI thread, so the Screen doesn't need to be Send.
    pub initial_screen: Option<Box<dyn FnOnce() -> Box<dyn Screen> + Send>>,
    /// SPEC-HAL-266: Initial device pixel ratio from the OS window.
    pub initial_scale_factor: f32,
}

impl UiThreadConfig {
    pub fn new(
        theme: Theme,
        text_engine: Box<dyn TextEngine + Send>,
        initial_constraints: Constraints,
    ) -> Self {
        Self {
            ui_interaction_policy: Default::default(),
            theme,
            text_engine,
            initial_constraints,
            initial_screen: None,
            initial_scale_factor: 1.0,
        }
    }

    pub fn with_ui_interaction_policy(
        mut self,
        policy: crate::core::event::UiInteractionPolicy,
    ) -> Self {
        self.ui_interaction_policy = policy;
        self
    }

    pub(crate) fn interaction_domains(&self) -> InteractionDomains {
        InteractionDomains::with_ui_interaction_policy(self.ui_interaction_policy)
    }
}

/// SPEC-HAL-044/045: Spawn a UI thread that runs the engine loop.
///
/// The widget tree is built inside the UI thread via the `builder` closure,
/// so widgets don't need to implement Send. Only the configuration and
/// swapchain cross the thread boundary.
///
/// # Arguments
/// - `config`: Send-able configuration (theme, text engine, constraints)
/// - `builder`: Closure that builds the widget tree inside the UI thread
/// - `input_rx`: Receiver for raw input events from platform thread
/// - `scene_swapchain`: Triple-buffer swapchain for scene frames (SPEC-HAL-045)
///
/// # Returns
/// A `JoinHandle` for the spawned UI thread.
pub fn spawn_ui_thread<F>(
    config: UiThreadConfig,
    builder: F,
    input_rx: Receiver<RawInputEvent>,
    scene_swapchain: Arc<SceneSwapchain>,
) -> std::thread::JoinHandle<()>
where
    F: FnOnce() -> (WidgetTree, NodeId) + Send + 'static,
{
    std::thread::spawn(move || {
        run_ui_loop(config, builder, input_rx, scene_swapchain);
    })
}

/// Spawn the dedicated UI loop with ordered native cursor feedback.
///
/// The host must drain the returned output on its native event-loop thread,
/// independently of rendering, and restore it before window destruction.
/// Existing scene and input channel contracts are unchanged.
pub fn spawn_ui_thread_with_cursor_output<F>(
    config: UiThreadConfig,
    builder: F,
    input_rx: Receiver<RawInputEvent>,
    scene_swapchain: Arc<SceneSwapchain>,
) -> (std::thread::JoinHandle<()>, UiThreadCursorOutput)
where
    F: FnOnce() -> (WidgetTree, NodeId) + Send + 'static,
{
    let (sender, output) = cursor_output::channel();
    let thread = std::thread::spawn(move || {
        run_ui_loop_with_cursor_output(config, builder, input_rx, scene_swapchain, Some(sender));
    });
    (thread, output)
}

/// Apply layout-produced focus/capture requests through the existing interaction owner.
/// The immutable appearance publication observes them on the next frame.
pub(crate) fn apply_deferred_focus_requests(
    widget_tree: &mut WidgetTree,
    event_router: &mut EventRouter,
    domain_state: &mut crate::core::event::InteractionDomainState,
    text_engine: &mut dyn TextEngine,
) {
    for focus_node in widget_tree.take_deferred_focus_requests() {
        let Some(widget_id) = widget_tree.widget_id_for_node(focus_node) else {
            continue;
        };
        event_router.request_focus_with_text_engine(
            widget_tree,
            widget_id,
            domain_state,
            Some(&mut *text_engine),
        );
        let is_capture_eligible = widget_tree
            .node(focus_node)
            .is_some_and(|node| node.widget.capture_eligible());
        if is_capture_eligible {
            event_router.enter_capture_with_text_engine(
                widget_tree,
                widget_id,
                focus_node,
                domain_state,
                Some(&mut *text_engine),
            );
        }
    }
}

pub(crate) fn handle_window_focus_changed<'a>(
    interaction_domains: &'a mut InteractionDomains,
    event_router: &mut EventRouter,
    widget_tree: &mut WidgetTree,
    window_id: WindowId,
    focused: bool,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
) -> Option<&'a mut crate::core::event::InteractionDomainState> {
    if !focused {
        if let Some(state) = interaction_domains.resolve_window_mut(window_id) {
            // Preserve lifecycle delivery before domain teardown erases its owner.
            if let Some(owner) = state.focus_manager.focused() {
                state.focus_manager.remember_focus(owner);
            }
            event_router.cancel_all_pointer_sessions_with_tree(
                widget_tree,
                crate::core::event::CancellationReason::SystemCancel,
                state,
            );
            if state.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture {
                event_router.interrupt_physical_keyboard_capture(
                    widget_tree,
                    state,
                    crate::core::event::KeyboardCaptureInterruption {
                        reason: crate::core::event::KeyboardCaptureInterruptionReason::FocusLost,
                        key: None,
                    },
                    text_engine,
                );
            }
            if state.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture {
                state.keyboard_mode = crate::core::event::KeyboardAuthorityMode::Navigation;
                event_router.notify_capture_leave(widget_tree, state, text_engine);
            }
            event_router.clear_focus(widget_tree, state);
        }
    }
    interaction_domains.handle_focus_changed(window_id, focused)
}

fn dispatch_engine_action(
    event: &FusedInputEvent,
    binding_registry: &mut crate::runtime::binding_registry::BindingRegistry,
    event_router: &mut EventRouter,
    widget_tree: &mut WidgetTree,
    active_root: NodeId,
    domain_state: &mut crate::core::event::InteractionDomainState,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
    animation: Option<crate::core::animation::AnimationContext<'_>>,
) -> bool {
    use crate::core::event::KeyboardAuthorityMode;
    crate::core::widget_availability::observe_keyboard_boundary(widget_tree, domain_state, event);
    // KeyDown: control keys (arrows, Tab, Enter, Escape, Space, F-keys)
    if let FusedInputEvent::KeyDown {
        time,
        key_code,
        physical_key,
        modifiers,
        repeat,
        ..
    } = event
    {
        let consumed = match domain_state.keyboard_mode {
            KeyboardAuthorityMode::Capture => {
                // SPEC-HAL-328 §3.2 / INV-KBD-MODE-4: Escape unconditionally
                // releases capture. No widget consultation. No veto.
                if *key_code == crate::core::event::KeyCode::Escape {
                    event_router.handle_engine_action(
                        widget_tree,
                        crate::runtime::actions::ActionId::RELEASE_CAPTURE,
                        Some(active_root),
                        domain_state,
                        text_engine,
                        animation,
                    )
                } else if modifiers.ctrl || modifiers.alt || modifiers.meta {
                    // SPEC-HAL-328 §2.4: Modifier combos fall through so
                    // route_input_event can offer them to the widget first
                    // and then to the App-scope binding registry.
                    false
                } else {
                    // Plain keys (and Tab/Shift+Tab) fall through to
                    // route_input_event for widget-first dispatch (§3.7).
                    false
                }
            }
            KeyboardAuthorityMode::Navigation => {
                let action_id = binding_registry.lookup_key(*key_code, *physical_key, *modifiers);
                if domain_state.ui_interaction_policy()
                    == crate::core::event::UiInteractionPolicy::PointerDriven
                    && action_id.is_some_and(|id| {
                        matches!(
                            id,
                            crate::runtime::actions::ActionId::FOCUS_NEXT
                                | crate::runtime::actions::ActionId::FOCUS_PREV
                                | crate::runtime::actions::ActionId::FOCUS_LEFT
                                | crate::runtime::actions::ActionId::FOCUS_RIGHT
                                | crate::runtime::actions::ActionId::FOCUS_UP
                                | crate::runtime::actions::ActionId::FOCUS_DOWN
                                | crate::runtime::actions::ActionId::ACTIVATE
                                | crate::runtime::actions::ActionId::ENTER_WIDGET
                        )
                    })
                {
                    return false;
                }
                match action_id {
                    // INV-112-K3: a held key cannot arm a newly focused Button.
                    Some(id)
                        if *repeat
                            && matches!(
                                id,
                                crate::runtime::actions::ActionId::ACTIVATE
                                    | crate::runtime::actions::ActionId::ENTER_WIDGET
                            )
                            && domain_state
                                .focus_manager
                                .focused()
                                .and_then(|owner| widget_tree.find_node_by_widget_id(owner))
                                .and_then(|node| widget_tree.node(node))
                                .is_some_and(|node| {
                                    node.widget.as_any().is::<crate::widgets::button::Button>()
                                }) =>
                    {
                        true
                    }
                    // SPEC-HAL-328 §3.7: Spatial navigation (FOCUS_LEFT/
                    // RIGHT/UP/DOWN) is routed widget-first via
                    // route_input_event so widgets can override arrow
                    // semantics (Slider value steps, RadioGroup member
                    // selection, etc.). Non-spatial engine actions
                    // (ACTIVATE, ENTER_WIDGET, ESCAPE, etc.) consume
                    // here.
                    Some(id) if id.is_engine_action() && !id.is_spatial_navigation() => {
                        use crate::runtime::actions::ActionId;

                        let activating = !*repeat
                            && matches!(id, ActionId::ACTIVATE | ActionId::ENTER_WIDGET);
                        let activation_mount = if activating {
                            domain_state.focus_manager.focused_mount(widget_tree)
                        } else {
                            None
                        };
                        let handled = event_router.handle_engine_action(
                            widget_tree,
                            id,
                            Some(active_root),
                            domain_state,
                            text_engine,
                            animation,
                        );
                        if handled {
                            let mount = if matches!(id, ActionId::FOCUS_NEXT | ActionId::FOCUS_PREV) {
                                domain_state.focus_manager.focused_mount(widget_tree)
                            } else {
                                activation_mount
                            };
                            event_router.note_keyboard_focus_cue(mount, domain_state);
                        }
                        handled
                    }
                    _ => false,
                }
            }
        };

        // SPEC-HAL-176: When this Key was consumed at engine level (mode
        // switch, ENTER_WIDGET, ACTIVATE, EXIT_SCOPE, Escape-release-capture,
        // etc.), arm the paired-TextInput suppression. The platform layer
        // (window.rs convert_window_event) timestamps Key and TextInput from
        // a single physical press with the same `Instant`, so a time match
        // on the next TextInput identifies the paired residue.
        if consumed {
            domain_state.swallow_text_at = Some(*time);
        }

        return consumed;
    }

    // SPEC-HAL-176: TextInput is dispatched to focused input controls
    // (TextField, TextArea) for typing. When the paired KeyDown of this
    // press was consumed at engine level above, suppress the residue here
    // so that e.g. pressing `i` in Navigation mode performs the mode
    // switch without also typing `i` into the focused TextField. Match
    // by timestamp — paired Key and TextInput share the same `Instant`
    // assigned by the platform layer.
    if let FusedInputEvent::TextInput { time, .. } = event {
        let armed = domain_state.swallow_text_at;
        // Clear the flag on every TextInput, whether matched or not — the
        // paired TextInput always arrives immediately after its Key, so a
        // non-matching TextInput means the armed press never had a paired
        // TextInput (e.g. Escape) and the flag is stale.
        domain_state.swallow_text_at = None;
        if armed == Some(*time) {
            return true;
        }
    }

    false
}

/// SPEC-HAL-044/045: Run the UI thread loop (called from within the UI thread).
///
/// This is an infinite loop that:
/// 1. Drains all available `RawInputEvent` from `input_rx`
/// 2. Determines `FrameReason` based on input
/// 3. Processes frame timing via ticker
/// 4. Processes input fusion and routes events
/// 5. Builds scene if not throttled
/// 6. Publishes `SceneFrame` to triple-buffer swapchain (SPEC-HAL-045)
///
/// The loop exits when the input channel is disconnected.
fn cancel_relative_overlay_takeover(
    app_root: &AppRoot,
    tree: &mut WidgetTree,
    event_router: &mut EventRouter,
    domain_state: &mut crate::core::event::InteractionDomainState,
) {
    let Some(binding) = domain_state
        .relative_pointer_authority
        .as_ref()
        .and_then(|authority| authority.active())
        .map(|activation| activation.binding())
    else {
        return;
    };
    if app_root.overlay_root.is_empty() {
        return;
    }
    let owner_in_modal = app_root
        .active_modal_input_root_node()
        .is_some_and(|modal_root| tree.is_descendant_of_node(binding.capture_owner(), modal_root));
    if !owner_in_modal {
        event_router.cancel_active_relative_with_tree(
            tree,
            domain_state,
            RelativePointerCancellationReason::CaptureLost,
            None,
        );
    }
}

pub fn run_ui_loop<F>(
    config: UiThreadConfig,
    builder: F,
    input_rx: Receiver<RawInputEvent>,
    scene_swapchain: Arc<SceneSwapchain>,
) where
    F: FnOnce() -> (WidgetTree, NodeId),
{
    run_ui_loop_with_cursor_output(config, builder, input_rx, scene_swapchain, None);
}

fn run_ui_loop_with_cursor_output<F>(
    config: UiThreadConfig,
    builder: F,
    input_rx: Receiver<RawInputEvent>,
    scene_swapchain: Arc<SceneSwapchain>,
    cursor_output: Option<cursor_output::CursorOutputSender>,
) where
    F: FnOnce() -> (WidgetTree, NodeId),
{
    // Build widget tree inside the UI thread - widgets don't need to be Send
    let (mut widget_tree, root) = builder();
    // SPEC-HAL-151: Interaction domains own per-window interaction state.
    let mut interaction_domains = config.interaction_domains();

    let mut theme = config.theme.clone();

    // SPEC-HAL-018 Stage 3: AppRoot now owns the active render root.
    let mut app_root = AppRoot::new(AppContext::new(theme.clone()), root);

    // SPEC-HAL-018 Stage 14: Push initial screen if provided via config.
    // The initial_screen builder runs in the UI thread, so Screen doesn't need Send.
    if let Some(screen_builder) = config.initial_screen {
        let initial_screen = screen_builder();
        app_root.push_screen(initial_screen);
    }

    let mut text_engine = config.text_engine;
    let mut constraints = config.initial_constraints;

    let mut ticker = EngineTicker::new(Instant::now());
    let mut input_fusion = InputFusion::new();
    let mut event_router = EventRouter::new();
    // SPEC-HAL-046: High-frequency scheduler for animations/charts
    let mut scheduler = HighFreqScheduler::default_120hz();
    // SPEC-HAL-133: Scroll link coordinator for synchronized scrolling
    let mut scroll_link = ScrollLinkCoordinator::new();
    // SPEC-HAL-021 Stage 3: TransitionLayer owns animation timelines and policy
    // INV-TL-4: TransitionLayer is the sole animation policy owner
    let mut transition_layer = TransitionLayer::new();
    let mut frame_id: u64 = 0;
    let mut fused_events = Vec::new();
    // SPEC-HAL-078 Stage 2: Engine-owned storage for active layout transitions
    // SPEC-HAL-078 FIX: Candidate collection buffer now local to build_scene
    let mut active_layout_transitions = ActiveLayoutTransitions::new();
    // SPEC-HAL-265 M8: Icon registry for paint-time icon lookup
    let icon_registry = crate::core::icons::builtin_registry();
    // SPEC-HAL-266: Track current scale factor for scene build
    let mut scale_factor = config.initial_scale_factor;
    // SPEC-HAL-081A: Single-window compositor for surface ordering
    let viewport_rect = RectF::new(0.0, 0.0, constraints.max_width, constraints.max_height);
    let mut compositor = Compositor::new(viewport_rect);
    // Create base surface covering the viewport (scene_key 1 = main scene content)
    let base_surface = compositor.create_surface(0, viewport_rect, SceneKey::BASE);

    // SPEC-HAL-248: Navigation projection pull is live for the primary root.
    let nav_orchestrator = NavigationSurfaceOrchestrator::new_with_existing_root_surface(
        NavigationHost::new(NavigationNodeId(1)),
        viewport_rect,
        base_surface,
        &mut compositor,
        Box::new(IncrementalSceneKeyAllocator::new()),
    );
    let overlay_domains = OverlayDomainCoordinator::new()
        .expect("primary overlay-domain coordinator identity must be available");
    overlay_domains
        .register_domain(
            &interaction_domains,
            crate::core::event::InteractionDomainId::PRIMARY,
        )
        .expect("primary interaction domain must admit frame projection");
    let focus_resolver = FocusResolver::new();
    let mut projection_bindings = FrameProjectionBindingRegistry::new(&overlay_domains);
    let screen_host_key = ScreenHostProjectionKey::new(WindowId::PRIMARY, root);
    let root_is_screen_host = widget_tree
        .node(root)
        .is_some_and(|node| node.widget.as_any().downcast_ref::<ScreenHost>().is_some());
    if root_is_screen_host {
        let guard = overlay_domains
            .begin_domain_transition(crate::core::event::InteractionDomainId::PRIMARY)
            .expect("primary projection binding guard must be available");
        projection_bindings
            .install_or_replace(
                FrameProjectionAuthorityAccess::new(
                    &interaction_domains,
                    &overlay_domains,
                    &focus_resolver,
                ),
                FrameProjectionWindowAccess::new(
                    WindowId::PRIMARY,
                    crate::core::event::InteractionDomainId::PRIMARY,
                    &compositor,
                    &mut widget_tree,
                ),
                screen_host_key,
                FrameProjectionBinding::new(
                    crate::core::event::InteractionDomainId::PRIMARY,
                    vec![NavigationProjectionSource::standalone(
                        crate::core::event::InteractionDomainId::PRIMARY,
                        nav_orchestrator.projection_handle(),
                    )],
                ),
                &guard,
            )
            .expect("primary ScreenHost frame binding must install");
    }

    // SPEC-HAL-226A: Framework-level tooltip manager
    let mut tooltip_manager =
        crate::model::tooltip::TooltipManager::new(crate::model::tooltip::TooltipTiming {
            show_delay_ms: theme.tooltip.show_delay_ms,
            hide_delay_ms: theme.tooltip.hide_delay_ms,
            reshow_window_ms: theme.tooltip.reshow_window_ms,
        });
    let mut last_pointer_pos = crate::core::math::Point::zero();

    loop {
        // 1. Drain all available RawInputEvents, handle resize
        let mut had_input = false;
        loop {
            match input_rx.try_recv() {
                Ok(raw_event) => {
                    had_input = true;
                    // SPEC-HAL-044: Handle resize events to update constraints
                    if let RawInputEvent::Resize { width, height, .. } = &raw_event {
                        constraints = Constraints::loose(Size::new(*width, *height));
                        // SPEC-HAL-081A: Update compositor viewport only.
                        // INV-RSZ-002: Do NOT call set_surface_bounds here - the render thread
                        // path handles it atomically with resize_render_target to prevent race
                        // conditions where an older resize event overwrites correct bounds.
                        let new_viewport = RectF::new(0.0, 0.0, *width, *height);
                        compositor.set_viewport(new_viewport);
                    }
                    // SPEC-HAL-266: Track scale factor changes for scene build
                    if let RawInputEvent::ScaleFactorChanged {
                        scale_factor: sf, ..
                    } = &raw_event
                    {
                        if EventRouter::relative_ingress_gate(interaction_domains.primary_state())
                            .is_some()
                        {
                            event_router.cancel_active_relative_with_tree(
                                &mut widget_tree,
                                interaction_domains.primary_state_mut(),
                                RelativePointerCancellationReason::NormalizationChanged,
                                None,
                            );
                            input_fusion.discard_pending_relative_pointer();
                        }
                        scale_factor = *sf;
                    }
                    let gate =
                        EventRouter::relative_ingress_gate(interaction_domains.primary_state());
                    widget_tree.observe_geometry_allocation(root, constraints, scale_factor);
                    input_fusion.process_raw_with_gesture_sessions(
                        raw_event,
                        crate::core::event::InteractionDomainId::PRIMARY,
                        &mut interaction_domains.primary_state_mut().gesture_registry,
                        &widget_tree,
                        gate.as_ref(),
                        &mut fused_events,
                    );
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    event_router.cancel_active_relative_with_tree(
                        &mut widget_tree,
                        interaction_domains.primary_state_mut(),
                        RelativePointerCancellationReason::ApplicationShutdown,
                        None,
                    );
                    input_fusion.discard_pending_relative_pointer();
                    event_router.cancel_all_pointer_sessions_with_tree(
                        &mut widget_tree,
                        crate::core::event::CancellationReason::SystemCancel,
                        interaction_domains.primary_state_mut(),
                    );
                    tracing::info!("UI thread: input channel disconnected, exiting");
                    return;
                }
            }
        }

        // 2. Determine frame reason
        if had_input {
            ticker.notify_reason(FrameReason::Input);
        }
        // 3. Begin frame timing
        // SPEC-HAL-041: begin_frame() is the ONLY place that calls Instant::now()
        // All timing below uses frame_time.now exclusively
        let frame_time = ticker.begin_frame();

        // SPEC-HAL-133: Begin linked scroll frame (clears seen tokens)
        scroll_link.begin_frame();

        // SPEC-HAL-078 Stage 0: Begin layout transition frame (swap geometry buffers)
        // Must occur before any compute_absolute_paint_rects calls.
        widget_tree.begin_layout_transition_frame();

        // 4. SPEC-HAL-046: Run high-frequency scheduler only when jobs exist.
        if scheduler.has_jobs() {
            scheduler.run(&frame_time);
        }

        // 4.5 SPEC-HAL-088 Stage 3: Update scroll animations BEFORE event routing
        //     so that hit-testing uses viewports matching the displayed content.
        //     This advances visual offsets toward targets set in PREVIOUS frame.
        //     SPEC-HAL-146: Visual state mutations require UpdateAuthorityGuard.
        let dt_secs = frame_time.dt.as_secs_f32();
        {
            let _update_authority = UpdateAuthorityGuard::enter();
            widget_tree.update_scroll_animations(dt_secs);
        }
        geometry_effect_checkpoint(
            &mut widget_tree,
            &mut event_router,
            interaction_domains.primary_state_mut(),
            Some((&active_layout_transitions, &transition_layer)),
            None,
        );

        // 4.55 SPEC-HAL-021 Stage 3: Advance TransitionLayer BEFORE layout.
        //      INV-TL-3: Timeline does not request frames; caller decides when to call.
        //      ANIM-INV-4: Must complete before layout begins.
        let now_secs = ticker.timeline_time_secs(frame_time.now);
        transition_layer.advance(now_secs);

        // SPEC-HAL-078 Stage 2: Clean up completed layout transitions
        // LT-INV-22: Timeline is the only time authority.
        active_layout_transitions.cleanup_completed(&transition_layer);

        // 4.6 SPEC-HAL-088 Stage 3: Recompute positions and viewports for hit-testing
        //     This ensures hit-test regions match what's currently displayed.
        //     SPEC-HAL-141: Must hold Layout authority for geometry mutations.
        {
            let _layout_authority = LayoutAuthorityGuard::enter();
            let active_root = app_root.active_root_node();
            compute_absolute_positions(&mut widget_tree, active_root, Point::zero());
            compute_absolute_paint_rects(&mut widget_tree, active_root, Point::zero());
            widget_tree.compute_viewports(active_root);
        }

        // SPEC-HAL-078 FIX: Candidate collection/binding moved to build_scene (AFTER layout)
        // This ensures to_rect equals post-layout authoritative geometry.

        // SPEC-HAL-086 Stage 12: Signal animation needed if any scroll is active
        // This ensures drag mode gets continuous frames (not just input-driven).
        if widget_tree.any_scroll_needs_animation() {
            ticker.notify_reason(FrameReason::Animation);
        }

        // SPEC-HAL-354: Keep update ticks alive for animation and update-only
        // widgets. Update-only polling does not imply paint invalidation.
        if widget_tree.any_widget_needs_update() {
            ticker.notify_reason(FrameReason::Animation);
        }

        // SPEC-HAL-021 / SPEC-HAL-078: keep frames alive while transitions are active
        if transition_layer.has_active_animations() {
            ticker.notify_reason(FrameReason::Animation);
        }

        // SPEC-HAL-241: Update drag ghost smoothing
        if let Some(session) = interaction_domains
            .primary_state_mut()
            .drag_drop
            .session_mut()
        {
            session.update(dt_secs);
            ticker.notify_reason(FrameReason::Animation);
        }
        interaction_domains
            .primary_state_mut()
            .drag_drop
            .cleanup_if_faded();

        // 5. Process input fusion (flush coalesced events)
        input_fusion.process_frame_with_gesture_sessions(
            &frame_time,
            &mut ticker,
            &mut fused_events,
        );

        // 6. Route fused events through AppRoot then widgets.
        //    Active overlays bypass base-screen input before widget-tree routing.
        // SPEC-HAL-038 Stage 2: Get active root for Tab navigation
        let active_root = app_root.active_root_node();

        // SPEC-HAL-101 Stage-4: Set frame time for caret blinking
        event_router.set_frame_time_ms(ticker.frame_time_ms(frame_time.now));

        let mut default_cursor_event = false;
        let mut availability_intake = std::mem::take(&mut fused_events).into_iter();
        while let Some(qualified) =
            next_qualified_widget_input(&widget_tree, &mut availability_intake, &mut fused_events)
        {
            publish_ui_cursor(
                cursor_output.as_ref(),
                &mut event_router,
                default_cursor_event,
                EventRouter::relative_ingress_gate(interaction_domains.primary_state()).is_some(),
            );
            default_cursor_event = false;
            let _delivery = SessionInputDelivery(&qualified);
            let event = qualified.event().clone();
            // SPEC-HAL-226A: Track pointer position for tooltip hover detection
            match &event {
                FusedInputEvent::PointerMove { pos, .. }
                | FusedInputEvent::PointerDown { pos, .. }
                | FusedInputEvent::PointerUp { pos, .. } => {
                    last_pointer_pos = *pos;
                }
                _ => {}
            }
            // SPEC-HAL-226A: Dismiss tooltip on pointer-down or Escape
            if matches!(&event, FusedInputEvent::PointerDown { .. }) {
                tooltip_manager.pointer_down();
            }
            if let FusedInputEvent::KeyDown { key_code, .. } = &event {
                if *key_code == crate::core::event::KeyCode::Escape {
                    tooltip_manager.escape_pressed();
                }
            }

            if let Some(snapshot) = app_root.capture_blueprint_shortcut(
                &event,
                &mut widget_tree,
                &mut interaction_domains,
                &mut event_router,
                text_engine.as_mut(),
            ) {
                write_blueprint_shortcut_snapshot(&snapshot);
                qualified.finish_delivery(true);
                continue;
            }

            // SPEC-HAL-151: Active-window gate - drop events from non-active windows
            // except FocusChanged, Resize, and Tick which are always routed
            if !interaction_domains.should_route_event(&event) {
                tracing::debug!(
                    "SPEC-HAL-151: Dropped event from non-active window {:?}",
                    event.window_id().0
                );
                continue;
            }

            let event_window_id = event.window_id();
            let relative_facts = interaction_domains.domain_for_window(event_window_id).map(
                |interaction_domain_id| RelativePointerWindowFacts {
                    window_id: event_window_id,
                    interaction_domain_id,
                    focused_window_id: interaction_domains.active_window(),
                    client_bounds: compositor.viewport(),
                },
            );
            if let FusedInputEvent::FocusChanged {
                window_id,
                focused: false,
                ..
            } = &event
            {
                if let Some(state) = interaction_domains.resolve_window_mut(*window_id) {
                    event_router.cancel_active_relative_with_tree(
                        &mut widget_tree,
                        state,
                        RelativePointerCancellationReason::FocusLost,
                        None,
                    );
                    input_fusion.discard_pending_relative_pointer();
                }
            }

            // SPEC-HAL-151: Handle FocusChanged specially for domain teardown
            let domain_state = if let FusedInputEvent::FocusChanged {
                window_id, focused, ..
            } = &event
            {
                match handle_window_focus_changed(
                    &mut interaction_domains,
                    &mut event_router,
                    &mut widget_tree,
                    *window_id,
                    *focused,
                    text_engine.as_mut(),
                ) {
                    Some(state) => state,
                    None => {
                        tracing::debug!(
                            "SPEC-HAL-151: No domain for window {:?}, dropping FocusChanged",
                            window_id.0
                        );
                        continue;
                    }
                }
            } else {
                // SPEC-HAL-151: Resolve domain from window_id
                let window_id = event.window_id();
                match interaction_domains.resolve_window_mut(window_id) {
                    Some(state) => state,
                    None => {
                        tracing::debug!(
                            "SPEC-HAL-151: No domain for window {:?}, dropping event",
                            window_id.0
                        );
                        continue;
                    }
                }
            };

            if !prepare_session_input_for_app(
                &mut widget_tree,
                &mut event_router,
                domain_state,
                &qualified,
            ) {
                continue;
            }
            default_cursor_event = cursor_default_event(
                &event,
                domain_state.pointer_capture_manager.is_any_captured(),
            );
            if matches!(
                &event,
                FusedInputEvent::KeyDown {
                    key_code: crate::core::event::KeyCode::Escape,
                    ..
                }
            ) {
                if event_router.cancel_active_relative_with_tree(
                    &mut widget_tree,
                    domain_state,
                    RelativePointerCancellationReason::ExplicitSemanticCancel,
                    relative_facts,
                ) {
                    input_fusion.discard_pending_relative_pointer();
                }
            }
            cancel_relative_overlay_takeover(
                &app_root,
                &mut widget_tree,
                &mut event_router,
                domain_state,
            );
            if EventRouter::claims_relative_event(&event, domain_state) {
                let input_root = app_root.active_input_root_node();
                event_router.route_session_input_event_with_relative_facts(
                    &mut widget_tree,
                    qualified.clone(),
                    Some(input_root),
                    text_engine.as_mut(),
                    Some(transition_layer.animation_context()),
                    domain_state,
                    &mut app_root.context.registry.binding_registry,
                    relative_facts.expect("active relative lease has a registered domain"),
                );
                let gate = EventRouter::relative_ingress_gate(domain_state);
                input_fusion.reconcile_relative_ingress(gate.as_ref());
                continue;
            }

            let app_dispatch = dispatch_session_input_to_app_root_with_captured_routing(
                &mut app_root,
                &mut widget_tree,
                &mut event_router,
                domain_state,
                &qualified,
                text_engine.as_mut(),
                None,
                Some(transition_layer.animation_context()),
                relative_facts,
            );
            cancel_relative_overlay_takeover(
                &app_root,
                &mut widget_tree,
                &mut event_router,
                domain_state,
            );
            if app_dispatch.handled {
                if app_dispatch.captured_key
                    != crate::core::event_router::CapturedAppKeyOutcome::NotEligible
                {
                    let pending_focus = event_router.geometry_pending_focus_reveal();
                    geometry_effect_checkpoint(
                        &mut widget_tree,
                        &mut event_router,
                        domain_state,
                        Some((&active_layout_transitions, &transition_layer)),
                        pending_focus,
                    );
                    let gate = EventRouter::relative_ingress_gate(domain_state);
                    input_fusion.reconcile_relative_ingress(gate.as_ref());
                }
                // Event fully handled at app/screen level – do not send to widgets
                continue;
            }

            let input_root = app_root.active_input_root_node();
            if let Some(modal_root) = app_root.active_modal_input_root_node() {
                event_router.enforce_modal_input_boundary_with_text_engine(
                    &mut widget_tree,
                    modal_root,
                    domain_state,
                    Some(text_engine.as_mut()),
                );
            }

            // SPEC-HAL-021 Stage 5 / SPEC-HAL-038 Stage 6: Construct animation
            // capability BEFORE dispatch_engine_action so keyboard activation
            // (Enter/Space/i via binding registry → handle_engine_action →
            // activate_focused_widget → on_keyboard_activate) can start
            // animations like Button's press-pulse feedback. If the engine
            // action consumes the event, the animation context is moved in
            // and dropped with the call; otherwise a fresh context is built
            // for the fallback route_input_event path below.
            // INV-TL-2: Router accepts animation capability but does not own or create it.
            let animation = Some(transition_layer.animation_context());

            // SPEC-HAL-176: Engine action dispatch (shared with App::run)
            if dispatch_engine_action(
                &event,
                &mut app_root.context.registry.binding_registry,
                &mut event_router,
                &mut widget_tree,
                input_root,
                domain_state,
                text_engine.as_mut(),
                animation,
            ) {
                qualified.finish_delivery(true);
                geometry_effect_checkpoint(
                    &mut widget_tree,
                    &mut event_router,
                    domain_state,
                    None,
                    None,
                );
                continue;
            }

            // Fallback: normal widget routing
            // SPEC-HAL-038 Stage 2: Pass root for Tab navigation
            // SPEC-HAL-021 Stage 5: Fresh animation context for fallback path —
            // the one passed to dispatch_engine_action was moved into that call.
            // Hover, toggle, activation — any widget interaction may start animations.
            // INV-TL-2: Router accepts animation capability but does not own or create it.
            // Phase-safe: event routing (Phase 1) is before timeline.advance (pre-layout).
            let animation = Some(transition_layer.animation_context());
            if domain_state.relative_pointer_authority.is_some() {
                event_router.route_session_input_event_with_relative_facts(
                    &mut widget_tree,
                    qualified.clone(),
                    Some(input_root),
                    text_engine.as_mut(),
                    animation,
                    domain_state,
                    &mut app_root.context.registry.binding_registry,
                    relative_facts.expect("relative authority has a registered domain"),
                );
            } else {
                event_router.route_session_input_event(
                    &mut widget_tree,
                    qualified.clone(),
                    Some(input_root),
                    text_engine.as_mut(),
                    animation,
                    domain_state,
                    &mut app_root.context.registry.binding_registry,
                );
            }
            let pending_focus = event_router.geometry_pending_focus_reveal();
            geometry_effect_checkpoint(
                &mut widget_tree,
                &mut event_router,
                domain_state,
                Some((&active_layout_transitions, &transition_layer)),
                pending_focus,
            );
            let gate = EventRouter::relative_ingress_gate(domain_state);
            input_fusion.reconcile_relative_ingress(gate.as_ref());
        }
        publish_ui_cursor(
            cursor_output.as_ref(),
            &mut event_router,
            default_cursor_event,
            EventRouter::relative_ingress_gate(interaction_domains.primary_state()).is_some(),
        );

        // Apply bound control writes in the same post-route phase as the native
        // application loop before retained screen state is updated or rebuilt.
        app_root.flush_pending_actions_with_composite_editors(
            &mut widget_tree,
            &mut event_router,
            interaction_domains.primary_state_mut(),
            text_engine.as_mut(),
        );

        // 7. SPEC-HAL-018 Stage 9: Process queued navigation commands
        //    Screens/modals can queue navigation via ScreenContext helpers (nav_push_screen, etc.)
        //    Commands are processed here, after input but before rebuild.
        app_root.process_nav_queue();

        // 7.5 SPEC-HAL-248: Pull navigation projection into ScreenHost.
        //     Pull projection and apply to compositor.
        //     ScreenHost is the sole runtime consumer of projection data.
        debug_assert_eq!(
            nav_orchestrator.compositor_identity(),
            compositor.identity()
        );
        let _ = pull_navigation_frame_projection(
            FrameProjectionRuntimeAccess::new(
                &mut projection_bindings,
                FrameProjectionAuthorityAccess::new(
                    &interaction_domains,
                    &overlay_domains,
                    &focus_resolver,
                ),
                &compositor,
                FrameProjectionWindowAccess::new(
                    WindowId::PRIMARY,
                    crate::core::event::InteractionDomainId::PRIMARY,
                    &compositor,
                    &mut widget_tree,
                ),
            ),
            screen_host_key,
        );

        // 8. SPEC-HAL-018 Stage 4: Rebuild app view under ScreenHost root (screens + modals)
        //    This calls Screen::build() for active screen and all modals,
        //    populating the ScreenHost's children before layout/paint.
        app_root.rebuild_active_view(&mut widget_tree);

        // 8.1 SPEC-HAL-128 Stage 5: Lifecycle cleanup for destroyed widgets
        //     After rebuild, widgets may have been removed. Drain pending removals
        //     and notify EventRouter to clean up gesture/capture state.
        //
        // SPEC-HAL-151: Single widget tree belongs to PRIMARY window.
        // Multi-window requires per-window widget trees (not yet implemented).
        debug_assert!(
            interaction_domains.active_window() == Some(WindowId::PRIMARY)
                || interaction_domains.active_window().is_none(),
            "INV-151-PRIMARY-ONLY: Lifecycle cleanup uses primary domain; multi-window requires per-window trees"
        );
        let removed_widget_ids = widget_tree.drain_pending_removals();
        if !removed_widget_ids.is_empty() {
            for widget_id in &removed_widget_ids {
                transition_layer.cancel_animation_owner(
                    crate::core::animation::AnimationOwnerId::new(widget_id.0),
                );
            }
            let domain_state = interaction_domains.primary_state_mut();
            event_router.on_widgets_destroyed(&removed_widget_ids, domain_state);

            // Focus recovery: if the focused widget was destroyed by rebuild,
            // remember its position in the focus chain, rebuild the chain on the
            // new tree, and re-focus the widget at the same index.
            if let Some(focused_id) = domain_state.focus_manager.focused() {
                if removed_widget_ids.contains(&focused_id) {
                    let old_index = domain_state.focus_manager.focus_chain_index(focused_id);
                    event_router.clear_focus(&mut widget_tree, domain_state);
                    domain_state
                        .focus_manager
                        .rebuild_focus_chain(&widget_tree, active_root);
                    let target = old_index
                        .and_then(|idx| domain_state.focus_manager.focus_chain_at(idx))
                        .or_else(|| domain_state.focus_manager.focus_chain_at(0));
                    if let Some(target_id) = target {
                        event_router.request_focus_for_widget(
                            &mut widget_tree,
                            target_id,
                            domain_state,
                        );
                    }
                }
            }
        }
        let relative_facts = interaction_domains
            .domain_for_window(WindowId::PRIMARY)
            .map(|interaction_domain_id| RelativePointerWindowFacts {
                window_id: WindowId::PRIMARY,
                interaction_domain_id,
                focused_window_id: interaction_domains.active_window(),
                client_bounds: compositor.viewport(),
            });
        {
            let domain_state = interaction_domains.primary_state_mut();
            event_router.drain_relative_pointer_semantic_cancels(
                &mut widget_tree,
                domain_state,
                relative_facts,
            );
            let gate = EventRouter::relative_ingress_gate(domain_state);
            input_fusion.reconcile_relative_ingress(gate.as_ref());
        }
        publish_ui_cursor(
            cursor_output.as_ref(),
            &mut event_router,
            false,
            EventRouter::relative_ingress_gate(interaction_domains.primary_state()).is_some(),
        );
        // SPEC-HAL-031: Clean up signal subscriptions for removed nodes
        let removed_node_ids = widget_tree.drain_pending_node_removals();
        if !removed_node_ids.is_empty() {
            app_root
                .context
                .signals
                .remove_subscribers(&removed_node_ids);
        }

        // 8.5 SPEC-HAL-038 Stage 3: Sync focus scopes with modal state
        //     After rebuild, modals have their mounted_nodes set.
        //     Sync the scope stack to match current modal stack.
        //
        // SPEC-HAL-151: Focus scopes are primary-window-only until per-window trees exist.
        debug_assert!(
            interaction_domains.active_window() == Some(WindowId::PRIMARY)
                || interaction_domains.active_window().is_none(),
            "INV-151-PRIMARY-ONLY: Focus scope sync uses primary domain; multi-window requires per-window trees"
        );
        let modal_nodes = app_root.modal_mounted_nodes();
        {
            let domain_state = interaction_domains.primary_state_mut();
            event_router.sync_focus_scopes(&mut widget_tree, &modal_nodes, domain_state);
            event_router.ensure_focus_within_active_scope(&mut widget_tree, domain_state);
        }

        let composite_frame_time = event_router.frame_time_ms();
        widget_tree.process_composite_choice_work(
            &mut event_router,
            interaction_domains.primary_state_mut(),
            text_engine.as_mut(),
            composite_frame_time,
        );

        if widget_tree.has_pending_widget_availability() {
            crate::core::widget_availability::apply_pending_widget_availability(
                &mut widget_tree,
                &mut event_router,
                &mut input_fusion,
                interaction_domains.primary_state_mut(),
                &mut app_root.context.registry.binding_registry,
                text_engine.as_mut(),
            );
        }

        // 9. Check throttling - sleep to avoid busy-spinning when idle
        // SPEC-HAL-041: Use frame_time.now, not a separate Instant::now() call
        {
            let _update = UpdateAuthorityGuard::enter();
            if widget_tree.advance_kinetic_scroll_for_frame(&frame_time) {
                ticker.notify_reason(FrameReason::Animation);
            }
        }
        if !fused_events.is_empty() {
            ticker.notify_reason(FrameReason::Input);
        }
        if ticker.should_throttle(frame_time.now) {
            // Sleep briefly instead of busy-spinning. 4ms keeps input latency low
            // while reducing idle CPU from 100% to ~1%.
            std::thread::sleep(std::time::Duration::from_millis(4));
            continue;
        }

        // 9.1 Runtime theme switch: sync local theme from AppContext if changed
        if app_root.context.take_theme_changed() {
            theme = app_root.context.theme.clone();
            widget_tree.mark_subtree_dirty(root);
        }

        // 9.2 SPEC-HAL-031: Apply signal-driven dirty marks before layout
        let dirty_nodes = app_root.context.signals.take_pending_dirty();
        for node_id in dirty_nodes {
            widget_tree.mark_layout_dirty(node_id);
        }

        // 9.5 SPEC-HAL-133: Process linked scroll intents
        //     INV-LINK-ORDER-1: Occurs before layout_tree()
        //     INV-LINK-ORDER-2: Pure scroll-state mutation only
        //     INV-LINK-ORDER-3: No anchor resolution (that happens after layout)
        //     Drain intents and apply anchors to linked ScrollAreas
        process_linked_scroll_intents(&mut scroll_link, &mut widget_tree);

        // HAL383: settle staged editors at the existing deferred cut before first Layout.
        widget_tree.process_text_field_handoffs(text_engine.as_mut(), &theme);

        // 10. Build scene
        // Note: active_root already computed for Tab navigation at step 6
        // SPEC-HAL-101 Stage-4C: Pass frame_time_ms for caret blinking
        // SPEC-HAL-021 Stage 3: Pass timeline from TransitionLayer for animation value consumption
        // SPEC-HAL-078 Stage 3: Pass active_layout_transitions for paint-time interpolation
        // SPEC-HAL-078 FIX: transition_layer and active_layout_transitions now mutable for binding
        // INV-TL-1: Widgets query values via handles, not references
        let frame_time_ms = ticker.frame_time_ms(frame_time.now);
        let frame_dt = frame_time.dt.as_secs_f32();
        // Take pending focus reveal for post-layout scroll adjustment
        let pending_focus_reveal = event_router.take_pending_focus_reveal();
        geometry_effect_checkpoint(
            &mut widget_tree,
            &mut event_router,
            interaction_domains.primary_state_mut(),
            Some((&active_layout_transitions, &transition_layer)),
            pending_focus_reveal,
        );
        let active_drag = None;
        let active_drag_present = interaction_domains
            .primary_state()
            .drag_drop
            .session()
            .is_some();
        let focused_widget = interaction_domains.primary_state().focus_manager.focused();
        let keyboard_mode = interaction_domains.primary_state().keyboard_mode;
        let any_pointer_captured = interaction_domains
            .primary_state()
            .pointer_capture_manager
            .is_any_captured();
        let tooltip_suppressed = should_suppress_tooltips(
            &widget_tree,
            keyboard_mode,
            any_pointer_captured,
            active_drag_present,
        );
        let visible_tooltip_target = advance_tooltip_manager(
            &mut tooltip_manager,
            last_pointer_pos,
            frame_dt,
            frame_time_ms,
            tooltip_suppressed,
        );
        let tooltip_render = TooltipSceneInput::Managed {
            visible_target: visible_tooltip_target.as_ref(),
            pointer: last_pointer_pos,
            viewport: RectF::new(0.0, 0.0, constraints.max_width, constraints.max_height),
        };

        let mut tooltip_triggers = Vec::new();
        let mut frame_retained_cache = RetainedSceneCache::default();
        let mut frame_recycled_scene = None;
        let mut custom_render_presentation_bindings = CustomRenderPresentationBindings::default();
        let debug_outlines = app_root.context.debug_outlines_enabled();
        let scene_outcome = build_scene_reusing(
            &mut widget_tree,
            active_root,
            constraints,
            &theme,
            text_engine.as_mut(),
            &icon_registry,
            frame_time_ms,
            frame_dt,
            &mut transition_layer,
            &mut active_layout_transitions,
            pending_focus_reveal,
            scale_factor,
            None,
            &mut custom_render_presentation_bindings,
            Some(&mut app_root.context.signals),
            active_drag,
            any_pointer_captured,
            &mut tooltip_triggers,
            tooltip_render,
            focused_widget,
            keyboard_mode,
            None,
            true,
            &mut frame_recycled_scene,
            &mut frame_retained_cache,
            Some(GestureSceneAccess {
                domains: &mut interaction_domains,
                window: WindowId::PRIMARY,
                router: &mut event_router,
                fusion: &mut input_fusion,
            }),
            debug_outlines,
        );
        publish_ui_cursor(
            cursor_output.as_ref(),
            &mut event_router,
            false,
            EventRouter::relative_ingress_gate(interaction_domains.primary_state()).is_some(),
        );
        if scene_outcome.needs_next_frame {
            ticker.notify_reason(FrameReason::Animation);
            continue;
        }
        let scene = scene_outcome
            .scene
            .expect("fresh build_scene must produce a scene");

        // SPEC-HAL-260: Apply deferred focus + capture from layout phase.
        apply_deferred_focus_requests(
            &mut widget_tree,
            &mut event_router,
            interaction_domains.primary_state_mut(),
            text_engine.as_mut(),
        );
        publish_ui_cursor(
            cursor_output.as_ref(),
            &mut event_router,
            false,
            EventRouter::relative_ingress_gate(interaction_domains.primary_state()).is_some(),
        );
        // Deferred focus or layout-owned scroll changes may need another frame.
        if widget_tree.any_widget_needs_update() || widget_tree.any_scroll_needs_animation() {
            ticker.notify_reason(FrameReason::Animation);
        }

        let tooltip_hover_pending =
            publish_tooltip_triggers(&mut tooltip_manager, tooltip_triggers, last_pointer_pos);
        if !tooltip_suppressed && (tooltip_hover_pending || tooltip_manager.needs_tick()) {
            ticker.notify_reason(FrameReason::Timer);
        }

        // 11. Create and publish SceneFrame to swapchain (SPEC-HAL-045)
        // SPEC-HAL-041: Use frame_time.now for scene timestamp
        // SPEC-HAL-081B: surface_stack is MANDATORY (MultiSurfaceContract)
        let surface_snapshot = compositor.snapshot_multi();
        let frame = SceneFrame::new(frame_time.now, frame_id, scene, surface_snapshot);

        frame_id += 1;

        // SPEC-HAL-045: Publish to triple-buffer swapchain
        // Non-blocking - always succeeds, overwrites oldest slot
        scene_swapchain.publish(frame);

        // 12. Mark rendered
        // SPEC-HAL-041: Use frame_time.now consistently
        ticker.mark_rendered(frame_time.now);

        // Brief sleep to avoid busy-spinning on frames that completed quickly.
        // 1ms is short enough for smooth animation while preventing 100% CPU.
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

// ============================================================================
// SPEC-HAL-018: App Framework - Stage 1
// Screens, Navigation Stack, Modal Stack, App Context, Global Shortcuts
// ============================================================================

/// SPEC-HAL-018: Application-level events.
///
/// Stage 1: only a simple custom marker; extended by later SPECs when
/// concrete app-level events are introduced.
#[derive(Debug, Clone)]
pub enum AppEvent {
    /// Custom named event for extensibility.
    Custom(&'static str),
}

/// SPEC-HAL-018 Stage 9: Navigation commands queued by screens/modals.
///
/// Screens request navigation via ScreenContext helpers (nav_push_screen, etc.).
/// Commands are queued in AppContext and processed by AppRoot::process_nav_queue()
/// once per frame, after input handling but before rebuild_active_view.
///
/// This decouples navigation requests from immediate execution, allowing
/// screens to request navigation without directly touching ScreenStack/ModalStack.
pub enum NavCommand {
    PushScreen(Box<dyn Screen>),
    PopScreen,
    ReplaceScreen(Box<dyn Screen>),
    ClearScreens,
    OpenModal(Box<dyn Screen>),
    CloseModal,
    CloseAllModals,
}

#[derive(Debug, Clone)]
pub struct ChildWindowRequest {
    pub id: WindowId,
    pub parent: WindowId,
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub initial_value: String,
}

#[derive(Debug, Clone)]
pub struct ChildWindowSceneState {
    pub window_id: WindowId,
    pub parent_window_id: WindowId,
    pub title: String,
    pub bounds: RectF,
    pub edit_buffer: String,
    pub hovered_action: Option<ChildWindowAction>,
    pub armed_action: Option<ChildWindowAction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChildWindowAction {
    Confirm,
    Cancel,
}

#[derive(Debug, Clone, Copy)]
pub struct ChildWindowActionRegion {
    pub action: ChildWindowAction,
    pub rect: RectF,
}

pub struct ChildWindowPaintContext<'a> {
    pub theme: &'a Theme,
    pub text_engine: &'a mut dyn TextEngine,
    pub scene: &'a mut dyn crate::core::paint::PaintSink,
    pub action_regions: &'a mut Vec<ChildWindowActionRegion>,
}

/// HAL373: a send-only notification for the canonical native App event loop.
///
/// Publish producer-owned completion state before calling [`Self::wake`]. The
/// notification carries no payload and grants no UI, source or resource access.
/// Clones share one native proxy; they do not create additional platform senders.
///
/// Only native `App::run` issues this capability:
/// ```compile_fail
/// use halcyon::core::app::UiWakeHandle;
/// let forged = UiWakeHandle {};
/// ```
#[derive(Clone, Debug)]
pub struct UiWakeHandle {
    proxy: Arc<winit::event_loop::EventLoopProxy<()>>,
}

/// The native loop no longer accepts wake notifications.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum UiWakeError {
    #[error("the native UI event loop is closed")]
    EventLoopClosed,
}

impl UiWakeHandle {
    /// Queue the existing unit `UserEvent(())` on this App's native event loop.
    ///
    /// `Ok(())` reports enqueueing only, not a frame, result installation or
    /// presentation. Hidden-window retention and redraw stay with `App::run`;
    /// consumers retain responsibility for mount/source eligibility on UI.
    pub fn wake(&self) -> Result<(), UiWakeError> {
        self.proxy
            .send_event(())
            .map_err(|_| UiWakeError::EventLoopClosed)
    }
}

/// SPEC-HAL-018: Global application context.
///
/// In the full SPEC this also holds settings, workspace state, data bus,
/// trading API, session info, etc. Stage 1 only models `theme` so it can
/// be wired to existing engine code without pulling in placeholder types.
///
/// Stage 9: Added nav_queue for deferred navigation commands.
/// SPEC-HAL-020 Stage 1: Added registry for action system (placeholder, unused yet).
pub struct AppContext {
    pub theme: Theme,
    // INV-354-OUTLINE-OWNER: presentation belongs only to this App lifetime.
    debug_outlines: bool,
    developer_shortcuts_enabled: bool,
    ui_waker: Option<UiWakeHandle>,
    ui_scale: UiScaleState,
    ui_scale_runtime: bool,
    /// SPEC-HAL-018 Stage 9: Queue of navigation commands to be processed by AppRoot.
    nav_queue: Vec<NavCommand>,
    /// SPEC-HAL-020 Stage 1: Action registry (placeholder, not yet used in event routing).
    pub registry: ActionRegistry,
    /// SPEC-HAL-031: Reactive signals for targeted widget invalidation.
    pub signals: SignalStore,
    /// SPEC-HAL-161: Main-loop-owned bus for cross-window/domain signal delivery.
    pub signal_bus: crate::core::signal_bus::SignalBus,
    /// SPEC-HAL-269: Shared toast manager for non-modal notifications.
    pub toast_manager: Rc<RefCell<ToastManager>>,
    /// SPEC-HAL-270: Persistent notification log.
    pub notification_manager: Rc<RefCell<NotificationManager>>,
    /// SPEC-HAL-333 INV-G1: application-supplied menu model. None = no app menu.
    menu_model: Option<crate::model::menu_model::MenuModel>,
    /// SPEC-HAL-333 INV-G1: cleared by set_menu_model; AppRoot installs once.
    menu_model_installed: bool,
    /// Exit request flag - when true, App::run will exit the event loop.
    exit_requested: bool,
    /// Theme changed flag - when true, engine syncs theme and marks tree dirty.
    theme_changed: bool,
    /// Screen invalidation requested during handle_input/flush (deferred because entry is popped).
    screen_invalidate_requested: bool,
    /// Runtime child OS windows requested by screens. App::run owns creation.
    pending_child_windows: Vec<ChildWindowRequest>,
    /// Monotonic runtime window ID allocator. WindowId::PRIMARY remains 0.
    next_runtime_window_id: u64,
    /// SPEC-HAL-295: GPU resources for widgets that perform custom rendering.
    /// None until the renderer is created (populated by App::run).
    gpu_resources: Option<crate::renderer::wgpu_renderer::GpuResources>,
    frame_realization_observer: Option<AppFrameObserver>,
    // INV-354-G1-RESULT-OWNER: only the application owns link/result reservations.
    flat_viewport3d_transfers: Option<Box<crate::three_d::transfer::FlatViewport3DTransfers>>,
    flat_viewport3d_transfer_admission_error: Option<crate::three_d::FlatViewport3DTransferError>,
}

impl Drop for AppContext {
    fn drop(&mut self) {
        if let Some(owner) = self.flat_viewport3d_transfers.as_deref_mut() {
            owner.shutdown();
        }
    }
}

impl AppContext {
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            debug_outlines: false,
            developer_shortcuts_enabled: true,
            ui_waker: None,
            ui_scale: UiScaleState::initial(UiScale::ONE),
            ui_scale_runtime: false,
            nav_queue: Vec::new(),
            registry: ActionRegistry::new(),
            signals: SignalStore::new(),
            signal_bus: crate::core::signal_bus::SignalBus::new(),
            toast_manager: Rc::new(RefCell::new(ToastManager::new())),
            notification_manager: Rc::new(RefCell::new(NotificationManager::new())),
            menu_model: None,
            menu_model_installed: false,
            exit_requested: false,
            theme_changed: false,
            screen_invalidate_requested: false,
            pending_child_windows: Vec::new(),
            next_runtime_window_id: 1,
            gpu_resources: None,
            frame_realization_observer: None,
            flat_viewport3d_transfers: None,
            flat_viewport3d_transfer_admission_error: None,
        }
    }

    fn from_config(config: &AppConfig) -> Self {
        let mut context = Self::new(config.theme.clone());
        context.developer_shortcuts_enabled = config.developer_shortcuts_enabled;
        context
    }

    /// Set this App's widget outlines (HAL354 §10). Equal values are a no-op.
    /// The next ordinary frame snapshots the value and invalidates paint only.
    pub fn set_debug_outlines_enabled(&mut self, enabled: bool) {
        if self.debug_outlines == enabled {
            return;
        }
        self.debug_outlines = enabled;
        if let Some(wake) = &self.ui_waker {
            if let Err(error) = wake.wake() {
                tracing::debug!(%error, "outline presentation changed after native loop closed");
            }
        }
    }

    /// Read this App's owned outline presentation value (HAL354 §10).
    pub fn debug_outlines_enabled(&self) -> bool {
        self.debug_outlines
    }

    /// The canonical native App's wake-only capability, when one is attached.
    /// Manually constructed contexts and AppRoots have no native sender.
    pub fn ui_waker(&self) -> Option<UiWakeHandle> {
        self.ui_waker.clone()
    }

    /// Explicit finite G1 admission for a manually constructed AppRoot.
    /// Standard App::run uses the equivalent AppConfig builder. HAL-354 G1
    /// reservations have no numeric default and are disabled in AppContext::new.
    pub fn new_with_flat_viewport3d_transfer_capacity(
        theme: Theme,
        capacity: std::num::NonZeroUsize,
    ) -> Result<Self, crate::three_d::FlatViewport3DTransferError> {
        let owner = crate::three_d::transfer::FlatViewport3DTransfers::new(capacity)?;
        let mut app = Self::new(theme);
        app.flat_viewport3d_transfers = Some(Box::new(owner));
        Ok(app)
    }

    fn flat_viewport3d_transfer_owner(
        &mut self,
    ) -> Result<
        &mut crate::three_d::transfer::FlatViewport3DTransfers,
        crate::three_d::FlatViewport3DTransferError,
    > {
        if let Some(error) = &self.flat_viewport3d_transfer_admission_error {
            return Err(error.clone());
        }
        self.flat_viewport3d_transfers
            .as_deref_mut()
            .ok_or(crate::three_d::FlatViewport3DTransferError::Disabled)
    }

    /// Declare one exact separately mounted producer and ordinary flat recipient.
    /// HAL-354 G1 admits only the current concrete mounts, one writer and one
    /// reserved application-owned result slot; this operation borrows no peer
    /// into either Widget and transfers no semantic authority.
    pub fn admit_flat_viewport3d_link(
        &mut self,
        tree: &mut WidgetTree,
        source: TreeWidgetId,
        target: TreeWidgetId,
    ) -> Result<crate::three_d::FlatViewport3DLinkId, crate::three_d::FlatViewport3DTransferError>
    {
        self.flat_viewport3d_transfer_owner()?
            .admit(tree, source, target)
    }

    /// Retire the exact link without erasing an unconsumed terminal receipt.
    /// A successor mount requires a new explicit admission.
    pub fn retire_flat_viewport3d_link(
        &mut self,
        link: &crate::three_d::FlatViewport3DLinkId,
    ) -> Result<(), crate::three_d::FlatViewport3DTransferError> {
        self.flat_viewport3d_transfer_owner()?.retire(link)
    }

    /// Clone an owned G1 mechanical result without consuming it.
    /// The application retains this source-qualified receipt after both Widgets
    /// and the originating Screen disappear. Prepared renderer status is a
    /// separate historical observation through ordinary scoped tree access.
    pub fn flat_viewport3d_link_result(
        &mut self,
        link: &crate::three_d::FlatViewport3DLinkId,
    ) -> Result<
        Option<crate::three_d::FlatViewport3DLinkResult>,
        crate::three_d::FlatViewport3DTransferError,
    > {
        self.flat_viewport3d_transfer_owner()?.result(link)
    }

    /// Consume one terminal G1 receipt, reopening a live link or releasing a
    /// retired reservation. A pending AcceptedForCutoff candidate is not consumed.
    pub fn take_flat_viewport3d_link_result(
        &mut self,
        link: &crate::three_d::FlatViewport3DLinkId,
    ) -> Result<
        Option<crate::three_d::FlatViewport3DLinkResult>,
        crate::three_d::FlatViewport3DTransferError,
    > {
        self.flat_viewport3d_transfer_owner()?.take_result(link)
    }

    /// Read the latest completed canonical App attempt from an ordinary callback.
    /// None unless configured with `AppConfig::with_frame_realization_observer`.
    pub fn frame_realization_observer(&self) -> Option<&AppFrameObserver> {
        self.frame_realization_observer.as_ref()
    }

    /// SPEC-HAL-024 E.3: queue scale for the post-input App checkpoint.
    /// Non-default requests require canonical `App::run`; dedicated UI threads stay at 1.
    pub fn request_ui_scale(&mut self, scale: UiScale) -> Result<UiScaleReceipt, UiScaleRejection> {
        if !self.ui_scale_runtime && scale != UiScale::ONE {
            return Err(UiScaleRejection::UnsupportedRuntime);
        }
        self.ui_scale.request(scale)
    }

    /// SPEC-HAL-024 E.3: read requested, admitted and selected target scale state.
    /// `Submitted` reports submission, without promising synchronized scanout.
    pub fn ui_scale_status(&self, surface: Option<SurfaceId>) -> UiScaleStatus {
        self.ui_scale.status(surface)
    }

    /// Set a new theme at runtime. Triggers full tree rebuild next frame.
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
        self.theme_changed = true;
    }

    /// Check and clear the theme-changed flag.
    pub fn take_theme_changed(&mut self) -> bool {
        std::mem::take(&mut self.theme_changed)
    }

    /// SPEC-HAL-295: Get GPU resources for custom widget rendering.
    ///
    /// Returns None if the renderer hasn't been created yet (headless mode).
    pub fn gpu_resources(&self) -> Option<&crate::renderer::wgpu_renderer::GpuResources> {
        self.gpu_resources.as_ref()
    }

    /// SPEC-HAL-295: Set GPU resources (called by App::run after renderer creation).
    pub fn set_gpu_resources(&mut self, gpu: crate::renderer::wgpu_renderer::GpuResources) {
        self.gpu_resources = Some(gpu);
    }

    /// Request screen rebuild. Works even when screen entry is popped.
    pub fn request_invalidate(&mut self) {
        self.screen_invalidate_requested = true;
    }

    /// Check and clear the invalidate flag.
    pub fn take_invalidate_requested(&mut self) -> bool {
        std::mem::take(&mut self.screen_invalidate_requested)
    }

    pub fn request_child_window(
        &mut self,
        parent: WindowId,
        title: impl Into<String>,
        width: u32,
        height: u32,
        initial_value: impl Into<String>,
    ) -> WindowId {
        let id = WindowId(self.next_runtime_window_id);
        self.next_runtime_window_id += 1;
        self.pending_child_windows.push(ChildWindowRequest {
            id,
            parent,
            title: title.into(),
            width,
            height,
            initial_value: initial_value.into(),
        });
        id
    }

    pub fn take_child_window_requests(&mut self) -> Vec<ChildWindowRequest> {
        std::mem::take(&mut self.pending_child_windows)
    }

    /// SPEC-HAL-018 Stage 9: Queue a navigation command for processing.
    ///
    /// Called by ScreenContext helpers (nav_push_screen, nav_pop_screen, etc.).
    /// Commands are processed by AppRoot::process_nav_queue() once per frame.
    pub fn queue_nav(&mut self, cmd: NavCommand) {
        self.nav_queue.push(cmd);
    }

    /// SPEC-HAL-018 Stage 9: Take all queued navigation commands.
    ///
    /// Called by AppRoot::process_nav_queue() to drain the queue.
    pub fn take_nav_queue(&mut self) -> Vec<NavCommand> {
        std::mem::take(&mut self.nav_queue)
    }

    /// Request application exit.
    ///
    /// Sets a flag that App::run checks each frame. When true, the event loop
    /// will exit cleanly. Use this from Screen::handle_input for "Escape to exit"
    /// or similar functionality.
    pub fn request_exit(&mut self) {
        self.exit_requested = true;
    }

    /// Check if exit has been requested.
    pub fn exit_requested(&self) -> bool {
        self.exit_requested
    }

    /// SPEC-HAL-269: Push a toast notification.
    pub fn push_toast(
        &mut self,
        message: impl Into<String>,
        duration_ms: u64,
        action: Option<ToastAction>,
    ) -> ToastHandle {
        self.toast_manager
            .borrow_mut()
            .push(message, duration_ms, action)
    }

    /// SPEC-HAL-270: Push a persistent notification to the log.
    pub fn push_notification(
        &mut self,
        level: NotificationLevel,
        message: impl Into<String>,
        title: Option<impl Into<String>>,
        action: Option<NotificationAction>,
        timestamp_ms: u64,
    ) -> NotificationHandle {
        self.notification_manager
            .borrow_mut()
            .push(level, message, title, action, timestamp_ms)
    }

    /// SPEC-HAL-333 INV-G1: supply or replace the application menu model.
    /// AppRoot installs it on the active host on the next frame.
    pub fn set_menu_model(&mut self, model: crate::model::menu_model::MenuModel) {
        self.menu_model = Some(model);
        self.menu_model_installed = false;
    }

    /// SPEC-HAL-333 INV-A5: runtime mutation access to the menu model.
    /// Dirty item ids accumulate in the model and are mirrored to the host
    /// each frame by AppRoot.
    pub fn menu_model_mut(&mut self) -> Option<&mut crate::model::menu_model::MenuModel> {
        self.menu_model.as_mut()
    }
}

fn trace_native_layout_transition_members(
    phase: &'static str,
    attempt_sequence: u64,
    frame_number: u64,
    tree: &WidgetTree,
    active: &ActiveLayoutTransitions,
    layer: &TransitionLayer,
    painted_rects: Option<&InterpolatedVisualRects>,
) {
    if !tracing::enabled!(target: "halcyon::native_layout_transition_pacer", tracing::Level::TRACE) {
        return;
    }
    for (owner, state) in active.iter() {
        use crate::core::animation::AnimationSample;
        let (status, progress) = match layer.timeline().sample::<f32>(state.handle) {
            AnimationSample::Active(value) => ("Active", value),
            AnimationSample::Completed(value) => ("Completed", value),
            AnimationSample::Cancelled => ("Cancelled", 0.0),
            AnimationSample::Missing => ("Missing", 0.0),
            AnimationSample::TypeMismatch => ("TypeMismatch", 0.0),
        };
        let current = tree.layout_transition_store().get_current(*owner);
        let canonical = tree.find_by_id(*owner)
            .and_then(|node| tree.get_absolute_paint_rect(node));
        let painted = painted_rects.and_then(|rects| rects.get(owner).copied().or(canonical));
        let finite = [state.from.x, state.from.y, state.from.width, state.from.height,
            state.to.x, state.to.y, state.to.width, state.to.height]
            .iter().all(|value| value.is_finite());
        tracing::trace!(target: "halcyon::native_layout_transition_pacer",
            event = "member", phase, attempt_sequence, frame_number,
            owner = owner.0, handle = state.handle.id.0, status, progress = f64::from(progress),
            from_x = f64::from(state.from.x), from_y = f64::from(state.from.y),
            from_w = f64::from(state.from.width), from_h = f64::from(state.from.height),
            to_x = f64::from(state.to.x), to_y = f64::from(state.to.y),
            to_w = f64::from(state.to.width), to_h = f64::from(state.to.height),
            finite, current_available = current.is_some(), current_matches = current == Some(state.to),
            canonical_matches = canonical == Some(state.to),
            paint_rect_available = painted.is_some(),
            projected = painted_rects.is_some_and(|rects| rects.contains_key(owner)),
            paint_x = ?painted.map(|rect| rect.x), paint_y = ?painted.map(|rect| rect.y),
            paint_w = ?painted.map(|rect| rect.width), paint_h = ?painted.map(|rect| rect.height));
    }
}

#[cfg(test)]
mod ui_wake_tests {
    use super::*;

    #[test]
    fn stale_projection_withdrawal_repaints_only_its_retained_local_fragment() {
        use crate::core::layout::{Alignment, EdgeInsets, FlexParams};
        use crate::widgets::{button::Button, fixed_spacer::FixedSpacer, flex::Flex};

        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()
            .with_align_items(Alignment::Stretch).with_padding(EdgeInsets::all(8.0))), None, 0);
        let spacer = tree.add_child(root, Box::new(FixedSpacer::vertical(1.0)), None, 0);
        tree.set_flex(spacer, FlexParams::fixed(144.0));
        let button = tree.add_child(root, Box::new(Button::with_text("Action").with_enabled(false)), None, 0);
        tree.set_flex(button, FlexParams::fixed(32.0));
        let owner = tree.node(button).unwrap().id;
        let root_owner = tree.node(root).unwrap().id;
        let theme = Theme::default();
        let icons = crate::core::icons::builtin_registry();
        let mut text = crate::platform::font_manager_text_engine::FontManagerTextEngine::new();
        let mut h = RetainedSceneTestHarness::new();
        h.advance_transition_time(0.0);
        tree.begin_layout_transition_frame();
        h.frame(&mut tree, root, Constraints::tight(Size::new(640.0, 480.0)), &theme, &mut text, &icons);
        tree.set_flex(spacer, FlexParams::fixed(216.0));
        h.advance_transition_time(0.001);
        tree.begin_layout_transition_frame();
        h.frame(&mut tree, root, Constraints::tight(Size::new(640.0, 480.0)), &theme, &mut text, &icons);
        let original_handle = h.active_layout_transitions.get(owner).unwrap().handle;
        assert!(h.cache.interpolated_rects.contains_key(&owner));
        let before_button = h.local_fragment(owner).unwrap();
        let before_root = h.cache.entries[&root_owner].composed.clone();

        h.advance_transition_time(0.02);
        tree.begin_layout_transition_frame();
        let changed = h.frame(&mut tree, root, Constraints::tight(Size::new(480.0, 400.0)), &theme, &mut text, &icons);
        assert!(changed.scene_built && changed.visual_changed);
        assert_eq!(h.active_layout_transitions.get(owner).unwrap().handle, original_handle);
        assert!(!h.cache.interpolated_rects.contains_key(&owner));
        assert_eq!(tree.get_absolute_paint_rect(button), Some(RectF::new(8.0, 224.0, 464.0, 32.0)));
        let current_button = h.local_fragment(owner).unwrap();
        assert!(!Arc::ptr_eq(&before_button, &current_button));
        assert!(!Arc::ptr_eq(&before_root, &h.cache.entries[&root_owner].composed));

        h.advance_transition_time(0.04);
        tree.begin_layout_transition_frame();
        h.frame(&mut tree, root, Constraints::tight(Size::new(480.0, 400.0)), &theme, &mut text, &icons);
        assert!(!h.cache.interpolated_rects.contains_key(&owner));
        assert!(Arc::ptr_eq(&current_button, &h.local_fragment(owner).unwrap()));
        assert!(h.active_layout_transitions.get(owner).is_none());
        assert_eq!(h.transition_layer.timeline().sample::<f32>(original_handle),
            crate::core::animation::AnimationSample::Cancelled);

        h.advance_transition_time(0.06);
        tree.begin_layout_transition_frame();
        h.frame(&mut tree, root, Constraints::tight(Size::new(640.0, 480.0)), &theme, &mut text, &icons);
        assert_eq!(h.transition_layer.timeline().sample::<f32>(original_handle),
            crate::core::animation::AnimationSample::Missing);
        assert!(h.active_layout_transitions.get(owner).is_none());
        assert!(!h.cache.interpolated_rects.contains_key(&owner));
        assert_eq!(tree.get_absolute_paint_rect(button), Some(RectF::new(8.0, 224.0, 624.0, 32.0)));
    }

    #[test]
    fn postbuild_timeline_activity_drives_layout_progress_and_settles_retained_output() {
        use crate::widgets::{fixed_spacer::FixedSpacer, flex::Flex, label::Label};

        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::row()), None, 0);
        let child = tree.add_child(root, Box::new(FixedSpacer::new(40.0, 40.0)), None, 0);
        tree.add_child(root, Box::new(Label::new("follows layout")), None, 0);
        let owner = tree.node(child).unwrap().id;
        let theme = Theme::default();
        let icons = crate::core::icons::builtin_registry();
        let mut text = crate::platform::font_manager_text_engine::FontManagerTextEngine::new();
        let mut retained = RetainedSceneTestHarness::new();
        let constraints = Constraints::tight(Size::new(320.0, 100.0));
        retained.advance_transition_time(0.0);
        tree.begin_layout_transition_frame();
        retained.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
        let before = tree.get_absolute_paint_rect(child).unwrap();
        assert!(!retained.transition_layer.has_active_animations());

        let start = Instant::now();
        let mut pacer = ContinuousFramePacer::new(Some(60_000));
        assert_eq!(pacer.deadline(start, false), None);

        // The early activity query above precedes this real Layout/Stage2 bind.
        // No update-only receiver, scroll, timer or widget animation drives it.
        tree.replace_widget_only(child, Box::new(FixedSpacer::new(120.0, 40.0)));
        tree.begin_layout_transition_frame();
        retained.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
        let target = tree.get_absolute_paint_rect(child).unwrap();
        let state = *retained.active_layout_transitions.get(owner).unwrap();
        assert_eq!(state.from, before);
        assert_eq!(state.to, target);
        assert_ne!(before, target);
        assert!(!tree.any_widget_needs_update());
        assert!(!tree.any_scroll_needs_animation());
        assert!(retained.transition_layer.has_active_animations());
        assert_eq!(retained.interpolated_rect(owner), Some(before));

        let next = pacer.deadline(start, retained.transition_layer.has_active_animations()).unwrap();
        assert!(pacer.take_due(next, retained.transition_layer.has_active_animations()));
        retained.advance_transition_time(next.duration_since(start).as_secs_f64());
        retained.active_layout_transitions.cleanup_completed(&retained.transition_layer);
        tree.begin_layout_transition_frame();
        retained.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
        let progressing = retained.interpolated_rect(owner).unwrap();
        assert!(progressing.width > before.width && progressing.width < target.width);
        assert_eq!(retained.active_layout_transitions.get(owner).unwrap().handle, state.handle);

        // Completion may leave one already-latched CPU frame. It must not
        // manufacture another scene/output when the projection is unchanged.
        retained.advance_transition_time(0.5);
        retained.active_layout_transitions.cleanup_completed(&retained.transition_layer);
        tree.begin_layout_transition_frame();
        retained.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
        assert!(!retained.transition_layer.has_active_animations());
        assert_eq!(retained.interpolated_rect(owner), None);
        retained.advance_transition_time(0.6);
        tree.begin_layout_transition_frame();
        let quiet = retained.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
        assert!(!quiet.scene_built && !quiet.visual_changed);
        assert_eq!(pacer.deadline(start + Duration::from_millis(600), false), None);
        assert!(!pacer.take_due(start + Duration::from_millis(600), false));
    }

    #[test]
    fn native_paint_settlement_is_not_lost_at_the_idle_gate() {
        use crate::widgets::{flex::Flex, label::Label};

        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let child = tree.add_child(root, Box::new(Label::new("retained")), None, 0);
        let theme = Theme::default();
        let icons = crate::core::icons::builtin_registry();
        let mut text = crate::platform::font_manager_text_engine::FontManagerTextEngine::new();
        let mut retained = RetainedSceneTestHarness::new();
        let constraints = Constraints::tight(Size::new(240.0, 100.0));
        retained.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
        assert!(!tree.node(root).unwrap().dirty_composition);
        let geometry = tree.get_absolute_paint_rect(child).unwrap();

        let start = Instant::now();
        let mut ticker = EngineTicker::new(start);
        for elapsed in [0, 34, 68] {
            let frame = ticker.begin_frame_at(start + Duration::from_millis(elapsed));
            ticker.mark_rendered(frame.now);
        }
        let frame = ticker.begin_frame_at(start + Duration::from_millis(69));
        assert_eq!(frame.reason, FrameReason::Tick);
        assert!(ticker.is_idle() && ticker.should_throttle(frame.now));
        assert!(should_throttle_native_frame(
            &ticker, frame.now, &tree, root
        ));

        // Real paint-only invalidation as settled by Screen flush, after the
        // current event's frame time was captured. There is no second wake.
        for _ in 0..3 {
            tree.mark_paint_dirty(child);
        }
        assert!(!tree.any_widget_needs_update());
        assert!(!tree.node(root).unwrap().dirty_layout);
        assert!(!tree.node(child).unwrap().dirty_layout);
        assert!(tree.node(child).unwrap().dirty_paint);
        assert!(tree.node(root).unwrap().dirty_composition);
        assert!(ticker.should_throttle(frame.now));
        assert!(
            !should_throttle_native_frame(&ticker, frame.now, &tree, root),
            "settled retained paint must reach the current AppFrame without another UserEvent"
        );

        let painted = retained.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
        assert!(painted.scene_built);
        assert!(!tree.node(root).unwrap().dirty_composition);
        assert!(!tree.node(child).unwrap().dirty_paint);
        assert_eq!(tree.get_absolute_paint_rect(child).unwrap(), geometry);
        // The admission predicate queues nothing and does not change ticker
        // activity/reasons. A clean unprompted Tick keeps the original policy.
        assert!(ticker.is_idle());
        assert_eq!(ticker.pending_reason, FrameReason::Tick);
        assert!(should_throttle_native_frame(
            &ticker, frame.now, &tree, root
        ));
        assert!(!ticker.should_throttle(start + Duration::from_millis(101)));
    }

    #[test]
    fn native_paint_settlement_gate_follows_screen_flush() {
        let source = include_str!("app.rs");
        let gate = source.rfind("if should_throttle_native_frame(").unwrap();
        let flush = source[..gate]
            .rfind("app_root.flush_pending_actions_with_composite_editors(")
            .unwrap();
        assert!(flush < gate);
        assert!(source[gate..].starts_with(
            "if should_throttle_native_frame(\n                            &ticker,\n                            frame_time.now,\n                            &widget_tree,\n                            app_root.active_root_node(),\n                        )"
        ));
    }

    #[test]
    fn native_ui_wake_actual_user_event_owner_notifies_before_about_to_wait() {
        // Wiring proof for the actual native arm, alongside the exercised
        // ticker and real App::run regression. This grants no scheduler policy.
        let source = include_str!("app.rs");
        let arm = source
            .rsplit_once("\n                    WinitEvent::UserEvent(()) => {")
            .unwrap()
            .1
            .split("WinitEvent::AboutToWait => {")
            .next()
            .unwrap();
        assert!(arm.contains("pending_render = true;"));
        assert!(
            arm.contains("ticker.notify_reason(FrameReason::Forced);"),
            "native wake must retain its explicit ticker reason before the one-shot redraw can be throttled"
        );
        assert!(
            !arm.contains("request_redraw"),
            "existing AboutToWait owns coalescing"
        );
    }

    #[test]
    fn hal373_ui_waker_manual_contexts_have_no_native_sender() {
        assert!(AppContext::new(Theme::default()).ui_waker().is_none());
        let context = AppContext::new_with_flat_viewport3d_transfer_capacity(
            Theme::default(),
            std::num::NonZeroUsize::new(1).unwrap(),
        )
        .unwrap();
        assert!(context.ui_waker().is_none());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let app = AppRoot::new(context, root);
        assert!(app.context.ui_waker().is_none());
    }

    #[test]
    fn hal373_ui_waker_is_send_sync_clone_without_ui_context() {
        fn send_sync_clone<T: Send + Sync + Clone>() {}
        send_sync_clone::<UiWakeHandle>();
        send_sync_clone::<UiWakeError>();
    }
}

/// SPEC-HAL-018: Per-screen context.
///
/// Stage 1: gives access to app context, screen stack, and modal stack.
/// Global shortcuts are *not* exposed through `ScreenContext` yet to avoid
/// the self-borrow pattern that made the first attempt unworkable.
/// Shortcuts are accessed through `AppRoot` directly.
///
/// Stage 44: Now includes optional tree access for directive polling in handle_input.
struct CompositeEditorScreenResources<'a> {
    router: &'a mut EventRouter,
    domain: &'a mut crate::core::event::InteractionDomainState,
    text_engine: &'a mut dyn crate::core::text_engine::TextEngine,
    frame_time_ms: u64,
}

impl CompositeEditorScreenResources<'_> {
    fn reborrow(&mut self) -> CompositeEditorScreenResources<'_> {
        CompositeEditorScreenResources {
            router: &mut *self.router,
            domain: &mut *self.domain,
            text_engine: &mut *self.text_engine,
            frame_time_ms: self.frame_time_ms,
        }
    }
}

pub struct ScreenContext<'a> {
    pub app: &'a mut AppContext,
    pub screens: &'a mut ScreenStack,
    pub modals: &'a mut ModalStack,
    /// Stage 44: Widget tree access for directive polling.
    /// Only available in handle_input (None during lifecycle methods).
    pub tree: Option<&'a mut WidgetTree>,
    composite_editors: Option<CompositeEditorScreenResources<'a>>,
}

impl ScreenContext<'_> {
    /// Synchronous qualified operations during the engine's post-route flush.
    /// Other callbacks return WrongPhase; tree access is suspended in the closure.
    pub fn with_composite_editors<R>(
        &mut self,
        apply: impl FnOnce(&mut crate::core::composite_text_edit::CompositeEditorOwnerContext<'_>) -> R,
    ) -> Result<R, crate::core::composite_text_edit::CompositeEditOutcome> {
        use crate::core::composite_text_edit::{CompositeEditOutcome, CompositeEditorOwnerContext};
        let resources = self
            .composite_editors
            .as_mut()
            .ok_or(CompositeEditOutcome::WrongPhase)?;
        let tree = self.tree.take().ok_or(CompositeEditOutcome::Unavailable)?;
        let mut owner = CompositeEditorOwnerContext {
            tree: &mut *tree,
            router: &mut *resources.router,
            domain: &mut *resources.domain,
            text_engine: &mut *resources.text_engine,
            frame_time_ms: resources.frame_time_ms,
        };
        let result = apply(&mut owner);
        drop(owner);
        self.tree = Some(tree);
        Ok(result)
    }

    pub fn request_widget_enabled(
        &mut self,
        node: NodeId,
        enabled: bool,
    ) -> Result<(), crate::core::widget_tree::WidgetAvailabilityError> {
        self.tree
            .as_deref_mut()
            .ok_or(crate::core::widget_tree::WidgetAvailabilityError::TreeUnavailable)?
            .request_widget_enabled(node, enabled)
    }

    pub fn request_widget_read_only(
        &mut self,
        node: NodeId,
        read_only: bool,
    ) -> Result<(), crate::core::widget_tree::WidgetAvailabilityError> {
        self.tree
            .as_deref_mut()
            .ok_or(crate::core::widget_tree::WidgetAvailabilityError::TreeUnavailable)?
            .request_widget_read_only(node, read_only)
    }
}

// SPEC-HAL-018 Stage 9: Navigation helper methods for ScreenContext
impl<'a> ScreenContext<'a> {
    /// Construct the ordinary screen context from its application-owned borrows.
    /// This does not grant the engine's post-route composite editor capability.
    pub fn new(
        app: &'a mut AppContext,
        screens: &'a mut ScreenStack,
        modals: &'a mut ModalStack,
        tree: Option<&'a mut WidgetTree>,
    ) -> Self {
        Self {
            app,
            screens,
            modals,
            tree,
            composite_editors: None,
        }
    }
    /// Queue a push_screen navigation command.
    ///
    /// The screen will be pushed onto the stack by AppRoot::process_nav_queue()
    /// after input handling completes. Lifecycle (on_leave/on_enter) is handled
    /// by AppRoot, not by the caller.
    pub fn nav_push_screen(&mut self, screen: Box<dyn Screen>) {
        self.app.queue_nav(NavCommand::PushScreen(screen));
    }

    /// Queue a pop_screen navigation command.
    ///
    /// The top screen will be popped by AppRoot::process_nav_queue().
    pub fn nav_pop_screen(&mut self) {
        self.app.queue_nav(NavCommand::PopScreen);
    }

    /// Queue a replace_screen navigation command.
    ///
    /// The top screen will be replaced by AppRoot::process_nav_queue().
    pub fn nav_replace_screen(&mut self, screen: Box<dyn Screen>) {
        self.app.queue_nav(NavCommand::ReplaceScreen(screen));
    }

    /// Queue a clear_screens navigation command.
    ///
    /// All screens will be cleared by AppRoot::process_nav_queue().
    pub fn nav_clear_screens(&mut self) {
        self.app.queue_nav(NavCommand::ClearScreens);
    }

    /// Queue an open_modal navigation command.
    ///
    /// The modal will be opened by AppRoot::process_nav_queue().
    pub fn nav_open_modal(&mut self, modal: Box<dyn Screen>) {
        self.app.queue_nav(NavCommand::OpenModal(modal));
    }

    /// Queue a close_modal navigation command.
    ///
    /// The top modal will be closed by AppRoot::process_nav_queue().
    pub fn nav_close_modal(&mut self) {
        self.app.queue_nav(NavCommand::CloseModal);
    }

    /// Queue a close_all_modals navigation command.
    ///
    /// All modals will be closed by AppRoot::process_nav_queue().
    pub fn nav_close_all_modals(&mut self) {
        self.app.queue_nav(NavCommand::CloseAllModals);
    }

    /// SPEC-HAL-018 Stage 12: Request a rebuild of the current screen.
    ///
    /// Call this from handle_input when screen state changes require a rebuild.
    /// The rebuild will happen on the next frame in rebuild_active_view.
    pub fn request_screen_rebuild(&mut self) {
        self.app.request_invalidate();
        self.screens.mark_top_rebuild();
    }

    /// SPEC-HAL-018 Stage 12B: Alias for request_screen_rebuild().
    ///
    /// Shorthand for requesting a rebuild of the current screen.
    /// Equivalent to `request_screen_rebuild()`.
    pub fn invalidate(&mut self) {
        self.request_screen_rebuild();
    }

    /// SPEC-HAL-018 Stage 12: Request a rebuild of the top modal.
    ///
    /// Call this from handle_input when modal state changes require a rebuild.
    /// The rebuild will happen on the next frame in rebuild_active_view.
    pub fn request_modal_rebuild(&mut self) {
        self.modals.mark_top_rebuild();
    }

    /// Request application exit.
    ///
    /// Call this from handle_input to exit the application (e.g., on Escape key).
    /// The exit will happen at the end of the current frame.
    pub fn request_exit(&mut self) {
        self.app.request_exit();
    }

    pub fn request_child_window(
        &mut self,
        title: impl Into<String>,
        width: u32,
        height: u32,
        initial_value: impl Into<String>,
    ) -> WindowId {
        self.app
            .request_child_window(WindowId::PRIMARY, title, width, height, initial_value)
    }

    /// Switch to a different theme at runtime.
    pub fn set_theme(&mut self, theme: Theme) {
        self.app.set_theme(theme);
    }

    /// Toggle between light and dark theme, preserving density.
    pub fn toggle_theme(&mut self) {
        let new_theme = if self.app.theme.is_dark() {
            Theme::light_with_density(self.app.theme.density)
        } else {
            Theme::dark_with_density(self.app.theme.density)
        };
        self.app.set_theme(new_theme);
    }

    /// SPEC-HAL-269: Push a toast notification.
    pub fn push_toast(
        &mut self,
        message: impl Into<String>,
        duration_ms: u64,
        action: Option<ToastAction>,
    ) -> ToastHandle {
        self.app.push_toast(message, duration_ms, action)
    }

    /// SPEC-HAL-270: Push a persistent notification to the log.
    pub fn push_notification(
        &mut self,
        level: NotificationLevel,
        message: impl Into<String>,
        title: Option<impl Into<String>>,
        action: Option<NotificationAction>,
        timestamp_ms: u64,
    ) -> NotificationHandle {
        self.app
            .push_notification(level, message, title, action, timestamp_ms)
    }

    /// SPEC-HAL-270: Read access to the notification log.
    pub fn notification_manager(&self) -> std::cell::Ref<'_, NotificationManager> {
        self.app.notification_manager.borrow()
    }
}

/// SPEC-HAL-018 Stage 4: Build-time context for Screen::build().
///
/// This context is used ONLY during the build phase (constructing widget trees).
/// It deliberately excludes screens/modals to avoid borrow conflicts.
/// Navigation must happen in event handlers, not during build.
///
/// Stage 10: Extended with tree access for widget mounting.
pub struct ScreenFrameContext<'a> {
    pub app: &'a mut AppContext,
    /// SPEC-HAL-018 Stage 10: Tree access for mounting widgets.
    pub tree: &'a mut WidgetTree,
    /// SPEC-HAL-018 Stage 10: Parent node to mount screen widgets under.
    pub parent_node: NodeId,
}

impl<'a> ScreenFrameContext<'a> {
    pub fn request_widget_enabled(
        &mut self,
        node: NodeId,
        enabled: bool,
    ) -> Result<(), crate::core::widget_tree::WidgetAvailabilityError> {
        self.tree.request_widget_enabled(node, enabled)
    }

    pub fn request_widget_read_only(
        &mut self,
        node: NodeId,
        read_only: bool,
    ) -> Result<(), crate::core::widget_tree::WidgetAvailabilityError> {
        self.tree.request_widget_read_only(node, read_only)
    }

    /// SPEC-HAL-018 Stage 10: Mount a widget as a child of the current parent node.
    ///
    /// Called by Screen::build() implementations to add their root widget
    /// (and its subtree) to the tree under ScreenHost.
    ///
    /// Returns the NodeId of the newly mounted widget.
    pub fn mount_child(&mut self, widget: Box<dyn crate::core::widget::Widget>) -> NodeId {
        self.tree.add_child(self.parent_node, widget, None, 0)
    }
}

/// SPEC-HAL-018: A full-screen UI state.
///
/// Each screen owns its own widget tree and exposes its root widget via
/// `build()`. Navigation and app-level logic go through `ScreenContext`.
///
/// Stage 4: `build()` uses `ScreenFrameContext` (build-time only, no navigation).
/// Lifecycle methods (`on_enter`, `on_leave`, `handle_app_event`) use full `ScreenContext`.
///
/// # Incremental Rebuild Pattern (Stage 12B/15)
///
/// The engine rebuilds a screen when **either**:
/// - The stack entry's `needs_rebuild` flag is set (via `ScreenContext::invalidate()`), **or**
/// - `screen.take_rebuild_flag()` returns true.
///
/// By default, `take_rebuild_flag()` returns true (always rebuild).
/// For screens that want incremental rebuild behavior, implement the pattern:
///
/// ```ignore
/// struct MyScreen {
///     // Screen state
///     counter: u32,
///     // Internal rebuild flag
///     needs_rebuild: bool,
/// }
///
/// impl MyScreen {
///     fn new() -> Self {
///         Self {
///             counter: 0,
///             needs_rebuild: true, // Initial build required
///         }
///     }
/// }
///
/// impl Screen for MyScreen {
///     fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {
///         // Reset state on screen entry
///         self.counter = 0;
///         self.needs_rebuild = true;
///     }
///
///     fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
///         // When state changes, mark for rebuild and notify context
///         if some_state_change {
///             self.counter += 1;
///             self.needs_rebuild = true;
///             cx.invalidate(); // or cx.request_screen_rebuild()
///             return true;
///         }
///         false
///     }
///
///     fn mark_rebuild(&mut self) {
///         self.needs_rebuild = true;
///     }
///
///     fn take_rebuild_flag(&mut self) -> bool {
///         std::mem::take(&mut self.needs_rebuild)
///     }
///
///     fn build<'a>(&'a mut self, cx: &mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
///         // Build widgets based on current state
///     }
/// }
/// ```
pub trait Screen {
    /// Build and return the root widget for this screen.
    ///
    /// The returned reference must point into widget state owned by the
    /// screen itself.
    ///
    /// Stage 4: Uses `ScreenFrameContext` which only provides app context.
    /// Navigation (push/pop/replace) must NOT happen inside build().
    fn build<'a>(
        &'a mut self,
        cx: &'a mut ScreenFrameContext<'a>,
    ) -> &'a mut dyn crate::core::widget::Widget;

    /// Called when this screen becomes the active (top) screen.
    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    /// Called when this screen is no longer the active screen.
    fn on_leave(&mut self, _cx: &mut ScreenContext<'_>) {}

    /// Whether this screen's required initial content is ready for presentation.
    ///
    /// Called read-only after ordinary action settlement, before scene preparation.
    /// Pending producers must use their existing wake ingress. An error aborts
    /// startup; readiness alone does not certify rendering or presentation.
    fn startup_ready(&self) -> Result<bool, String> {
        Ok(true)
    }

    /// Handle application-level events not routed through the widget tree.
    fn handle_app_event(&mut self, _event: &AppEvent, _cx: &mut ScreenContext<'_>) {}

    /// Handle a lifecycle-approved cross-window/domain signal.
    ///
    /// Called in the Signal Delivery Phase after input routing and before
    /// layout/scene/paint. Return true if the signal mutated screen state or was
    /// otherwise consumed.
    fn handle_signal(
        &mut self,
        _signal: &crate::core::signal_bus::SignalEnvelope,
        _cx: &mut ScreenContext<'_>,
    ) -> bool {
        false
    }

    /// Paint a runtime child OS window scene without creating a second widget tree.
    ///
    /// SPEC-HAL-151 still constrains the retained widget tree to the primary
    /// window. This hook gives screens a bounded, surface-scoped render path for
    /// child windows while keeping layout, focus, and input authority unchanged.
    fn paint_child_window_scene(
        &self,
        _window: &ChildWindowSceneState,
        _cx: &mut ChildWindowPaintContext<'_>,
    ) -> bool {
        false
    }

    /// SPEC-HAL-018 Stage 7: Handle fused input events before widget tree routing.
    ///
    /// Called on modals (top-first) and base screen before global shortcuts.
    /// Return true if the event was fully consumed and should not propagate.
    ///
    /// Navigation via cx is allowed here (unlike build()).
    fn handle_input(
        &mut self,
        _event: &crate::core::event::FusedInputEvent,
        _cx: &mut ScreenContext<'_>,
    ) -> bool {
        false
    }

    /// Flush pending actions after widget tree routing, before build_scene.
    ///
    /// Called once per frame after all events have been routed through the widget tree.
    /// Use this to poll pending actions from widgets and apply them to models,
    /// ensuring same-frame application of discrete actions (e.g., auto-size).
    ///
    /// This runs after route_input_event but before build_scene, so any model
    /// changes made here will be reflected in the same frame's render.
    ///
    /// Do NOT call request_redraw() from this method.
    fn flush_pending_actions(&mut self, _cx: &mut ScreenContext<'_>) {}

    /// SPEC-HAL-018 Stage 8: Return true if this modal covers the given logical point.
    ///
    /// This is used for modal hit-test shielding. When a modal is open, pointer
    /// events that fall outside the modal's coverage area are consumed (blocked)
    /// rather than routed to widgets underneath.
    ///
    /// Default: full-screen coverage (all points covered).
    ///
    /// Override for:
    /// - Dialog boxes: return true only inside the dialog rect
    /// - Bottom sheets: return true only in the sheet area
    /// - Transparent overlays that should pass through clicks
    /// - Custom modal shapes
    ///
    /// Base screens should leave default behavior untouched.
    fn covers_point(&self, _logical_pos: Point) -> bool {
        true
    }

    /// SPEC-HAL-127 Stage 4: Return the dismiss policy for this modal.
    ///
    /// S4.INV1: OverlayRoot uses this to decide when to dismiss the modal.
    /// Modal code must not decide dismissal itself.
    ///
    /// Default: modal_default() - dismiss on Escape only, not outside click.
    /// Override for palettes/popups that should dismiss on outside click.
    fn dismiss_policy(&self) -> DismissPolicy {
        DismissPolicy::modal_default()
    }

    /// SPEC-HAL-018 Stage 12: Mark this screen for rebuild.
    ///
    /// Called when screen state changes require a rebuild. Override to track
    /// internal state for incremental rebuild behavior.
    fn mark_rebuild(&mut self) {}

    /// SPEC-HAL-018 Stage 12: Check and consume the rebuild flag.
    ///
    /// Default returns true (always rebuild). Screens that want incremental
    /// behavior should override to track and return their internal needs_rebuild state.
    fn take_rebuild_flag(&mut self) -> bool {
        true
    }

    /// Per-frame update hook with tree access.
    /// Runs every frame regardless of rebuild flag.
    /// Use for data-driven value updates on retained widgets.
    /// Do NOT modify tree structure here. Value updates on existing widgets
    /// and non-structural relative-pointer semantic-cancel intents are allowed.
    fn update(&mut self, _tree: &mut crate::core::widget_tree::WidgetTree) {}
}

/// SPEC-HAL-018 Stage 12: Wrapper for screens/modals with rebuild tracking.
///
/// Each entry tracks whether the screen needs to be rebuilt on the next frame.
/// This enables incremental rebuilds: only screens that changed are rebuilt.
pub(crate) struct ScreenEntry {
    screen: Box<dyn Screen>,
    needs_rebuild: bool,
    /// The NodeId of this screen's mounted root widget (if any).
    /// Used for per-screen conditional rebuild: we remove only this node
    /// when rebuilding, not all children of ScreenHost.
    mounted_node: Option<NodeId>,
}

impl ScreenEntry {
    fn new(screen: Box<dyn Screen>) -> Self {
        Self {
            screen,
            // New screens always need initial build
            needs_rebuild: true,
            // No mounted widget yet
            mounted_node: None,
        }
    }

    /// SPEC-HAL-127 Stage 3: Read-only covers_point check for shielding.
    ///
    /// S3.INV3: Delegates to Screen::covers_point without mutation.
    pub(crate) fn covers_point(&self, pos: Point) -> bool {
        self.screen.covers_point(pos)
    }
}

/// SPEC-HAL-018: Stack of screens for navigation.
///
/// Represents the primary "where am I" navigation stack: dashboards,
/// detail views, etc.
pub struct ScreenStack {
    stack: Vec<ScreenEntry>,
}

impl ScreenStack {
    pub fn new() -> Self {
        Self { stack: Vec::new() }
    }

    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    pub fn len(&self) -> usize {
        self.stack.len()
    }

    /// Get mutable reference to the current (top) screen.
    pub fn current_mut(&mut self) -> Option<&mut Box<dyn Screen>> {
        self.stack.last_mut().map(|e| &mut e.screen)
    }

    /// Push a new screen onto the stack.
    pub fn push(&mut self, screen: Box<dyn Screen>) {
        self.stack.push(ScreenEntry::new(screen));
    }

    /// Pop the top screen from the stack.
    pub fn pop(&mut self) -> Option<Box<dyn Screen>> {
        self.stack.pop().map(|e| e.screen)
    }

    /// Replace the top screen with a new one.
    pub fn replace(&mut self, screen: Box<dyn Screen>) -> Option<Box<dyn Screen>> {
        let old = self.stack.pop().map(|e| e.screen);
        self.stack.push(ScreenEntry::new(screen));
        old
    }

    /// Clear all screens, returning them in reverse order (top-to-bottom).
    ///
    /// Stage 6: Returns screens so AppRoot can call on_leave on each.
    pub fn drain_reverse(&mut self) -> Vec<Box<dyn Screen>> {
        let mut result: Vec<_> = self.stack.drain(..).map(|e| e.screen).collect();
        result.reverse();
        result
    }

    /// SPEC-HAL-018 Stage 12/15: Mark the top screen for rebuild.
    ///
    /// Called when screen state changes require a rebuild.
    /// Stage 15: Also calls screen.mark_rebuild() to sync internal flag.
    pub fn mark_top_rebuild(&mut self) {
        if let Some(entry) = self.stack.last_mut() {
            entry.needs_rebuild = true;
            entry.screen.mark_rebuild();
        }
    }

    /// SPEC-HAL-018 Stage 12: Pop the top entry (screen + rebuild flag).
    ///
    /// Used by rebuild_active_view for conditional rebuild logic.
    pub(crate) fn pop_entry(&mut self) -> Option<ScreenEntry> {
        self.stack.pop()
    }

    /// SPEC-HAL-018 Stage 12: Push an entry back (screen + rebuild flag).
    ///
    /// Used by rebuild_active_view after building.
    pub(crate) fn push_entry(&mut self, entry: ScreenEntry) {
        self.stack.push(entry);
    }
}

impl Default for ScreenStack {
    fn default() -> Self {
        Self::new()
    }
}

/// SPEC-HAL-018: Stack of modal overlays.
///
/// Stage 1 models modals as screens layered above the active screen,
/// which matches the conceptual SPEC design.
pub struct ModalStack {
    stack: Vec<ScreenEntry>,
}

impl ModalStack {
    pub fn new() -> Self {
        Self { stack: Vec::new() }
    }

    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    pub fn len(&self) -> usize {
        self.stack.len()
    }

    /// Get mutable reference to the top modal.
    pub fn top_mut(&mut self) -> Option<&mut Box<dyn Screen>> {
        self.stack.last_mut().map(|e| &mut e.screen)
    }

    /// SPEC-HAL-127 Stage 3: Read-only access to top entry for shielding checks.
    ///
    /// S3.INV3: This method allows shielding checks without ModalStack mutation.
    pub(crate) fn top_entry(&self) -> Option<&ScreenEntry> {
        self.stack.last()
    }

    /// Open a new modal on top of the stack (raw, no lifecycle).
    ///
    /// Note: AppRoot::open_modal wraps this with lifecycle calls.
    pub fn open(&mut self, modal: Box<dyn Screen>) {
        self.stack.push(ScreenEntry::new(modal));
    }

    /// Stage 7: Re-add a modal entry without lifecycle (for pop-modify-push pattern).
    ///
    /// Used internally when temporarily removing a modal to call methods on it
    /// without borrow conflicts, then putting it back.
    pub(crate) fn open_entry(&mut self, entry: ScreenEntry) {
        self.stack.push(entry);
    }

    /// Close the top modal. Returns the closed modal if any.
    ///
    /// Stage 6: Returns the modal so AppRoot can call on_leave.
    pub fn close_top(&mut self) -> Option<Box<dyn Screen>> {
        self.stack.pop().map(|e| e.screen)
    }

    /// SPEC-HAL-018 Stage 12: Pop the top entry (modal + rebuild flag).
    ///
    /// Used by rebuild_active_view for conditional rebuild logic.
    pub(crate) fn pop_entry(&mut self) -> Option<ScreenEntry> {
        self.stack.pop()
    }

    /// Close all modals, returning them in reverse order (top-to-bottom).
    ///
    /// Stage 6: Returns modals so AppRoot can call on_leave on each.
    pub fn drain_reverse(&mut self) -> Vec<Box<dyn Screen>> {
        let mut result: Vec<_> = self.stack.drain(..).map(|e| e.screen).collect();
        result.reverse();
        result
    }

    /// Iterate over all modals mutably (bottom-to-top order).
    ///
    /// Stage 4: Used by AppRoot::rebuild_active_view to call build() on each modal.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Box<dyn Screen>> {
        self.stack.iter_mut().map(|e| &mut e.screen)
    }

    /// SPEC-HAL-018 Stage 12/15: Mark the top modal for rebuild.
    ///
    /// Called when modal state changes require a rebuild.
    /// Stage 15: Also calls screen.mark_rebuild() to sync internal flag.
    pub fn mark_top_rebuild(&mut self) {
        if let Some(entry) = self.stack.last_mut() {
            entry.needs_rebuild = true;
            entry.screen.mark_rebuild();
        }
    }

    /// SPEC-HAL-018 Stage 12: Drain all entries, returning them in reverse order.
    ///
    /// Used by close_all_modals to get mounted_nodes for cleanup.
    pub(crate) fn drain_entries_reverse(&mut self) -> Vec<ScreenEntry> {
        let mut result: Vec<_> = self.stack.drain(..).collect();
        result.reverse();
        result
    }

    /// SPEC-HAL-038 Stage 3: Get mounted nodes of all modals in stack order.
    ///
    /// Returns NodeIds in bottom-to-top order, suitable for focus scope sync.
    /// Only includes modals that have been mounted (have mounted_node set).
    pub fn mounted_nodes(&self) -> Vec<NodeId> {
        self.stack
            .iter()
            .filter_map(|entry| entry.mounted_node)
            .collect()
    }
}

impl Default for ModalStack {
    fn default() -> Self {
        Self::new()
    }
}

/// SPEC-HAL-018: Keyboard shortcut (key + modifier state).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub key: crate::core::event::BindingKey,
    pub modifiers: crate::core::event::Modifiers,
}

impl Shortcut {
    pub fn new(key: crate::core::event::KeyCode, modifiers: crate::core::event::Modifiers) -> Self {
        Self {
            key: key.into(),
            modifiers,
        }
    }

    /// Convenience: shortcut with no modifiers.
    pub fn key(key: crate::core::event::KeyCode) -> Self {
        Self {
            key: key.into(),
            modifiers: crate::core::event::Modifiers::default(),
        }
    }
}

/// SPEC-HAL-018: Shortcut handler.
///
/// Uses a higher-ranked lifetime so a single handler can operate with any
/// temporary `ScreenContext<'_>` constructed by the caller.
pub type ShortcutHandler = Box<dyn for<'a> Fn(&mut ScreenContext<'a>) -> bool>;

/// SPEC-HAL-018: Global keyboard shortcuts registry.
///
/// Stage 1: simple linear scan, no grouping or categories.
pub struct GlobalShortcuts {
    bindings: Vec<(Shortcut, ShortcutHandler)>,
}

impl GlobalShortcuts {
    fn contains_key(&self, event: &crate::core::event::KeyEvent) -> bool {
        self.bindings.iter().any(|(shortcut, _)| {
            shortcut.key.matches(event.key_code, event.physical_key)
                && shortcut.modifiers == event.modifiers
        })
    }
    pub fn new() -> Self {
        Self {
            bindings: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    /// Bind a keyboard shortcut to a handler.
    ///
    /// Handler returns true if the shortcut was consumed.
    pub fn bind<F>(&mut self, shortcut: Shortcut, handler: F)
    where
        F: for<'a> Fn(&mut ScreenContext<'a>) -> bool + 'static,
    {
        self.bindings.push((shortcut, Box::new(handler)));
    }

    /// Try to handle a key event. Returns true if handled.
    ///
    /// Note: This is not yet wired into the engine loop; Stage 2 will
    /// integrate this with `FusedInputEvent` routing.
    pub fn try_handle(
        &self,
        key: crate::core::event::KeyCode,
        modifiers: crate::core::event::Modifiers,
        cx: &mut ScreenContext<'_>,
    ) -> bool {
        self.try_handle_key(
            key,
            crate::core::event::PhysicalKeyCode::Unknown,
            modifiers,
            cx,
        )
    }

    fn try_handle_key(
        &self,
        key: crate::core::event::KeyCode,
        physical: crate::core::event::PhysicalKeyCode,
        modifiers: crate::core::event::Modifiers,
        cx: &mut ScreenContext<'_>,
    ) -> bool {
        for (shortcut, handler) in &self.bindings {
            if shortcut.key.matches(key, physical) && shortcut.modifiers == modifiers {
                if handler(cx) {
                    return true;
                }
            }
        }
        false
    }
}

impl Default for GlobalShortcuts {
    fn default() -> Self {
        Self::new()
    }
}

/// SPEC-HAL-018: Application root container.
///
/// Owns global context, screen stack, modal stack, and shortcuts.
/// Stage 3: Also owns the active render root NodeId.
pub struct AppRoot {
    pub context: AppContext,
    pub screens: ScreenStack,
    pub modals: ModalStack,
    pub shortcuts: GlobalShortcuts,
    /// SPEC-HAL-127: The single authoritative overlay stack.
    ///
    /// Stage 1: Structure only. Not wired to input routing yet.
    /// ModalStack remains the storage of modal screens.
    /// OverlayRoot will eventually become the authority for overlay ordering
    /// and input capture semantics.
    pub overlay_root: OverlayRoot,
    root_node: NodeId,
    /// SPEC-HAL-018 Stage 12: The currently mounted base screen widget.
    /// Only ONE base screen widget should be in the tree at a time.
    /// When the screen stack changes (push/pop/replace), this is updated.
    base_screen_node: Option<NodeId>,
    /// SPEC-HAL-018 Stage 12 / SPEC-HAL-127 Stage 4.2: Pending widget teardowns.
    ///
    /// When modals are closed, their mounted NodeIds are queued here for
    /// deferred removal from the widget tree.
    ///
    /// On close_modal/close_all_modals:
    ///   - Screen is removed from ModalStack immediately
    ///   - OverlayRoot entry is popped immediately (for correct top_id behavior)
    ///   - If mounted_node exists, it's pushed here for deferred widget removal
    ///
    /// On rebuild_active_view:
    ///   - For each pending teardown: remove widget from tree (unmount)
    pending_widget_teardowns: Vec<NodeId>,
    /// SPEC-HAL-137 INV-OVL-INPUT-1: when PointerDown outside a modal dismisses
    /// it, the rest of that physical pointer sequence is still owned by the
    /// dismissed modal boundary and must not click through to base content.
    modal_dismiss_pointer_sequence_active: bool,
    modal_dismiss_touch_sequences:
        std::collections::HashSet<(WindowId, crate::core::event::PointerId)>,
    /// SPEC-HAL-269: Mounted toast widget node (non-modal overlay).
    toast_widget_node: Option<NodeId>,
    /// SPEC-HAL-333 Rev 4 INV-G1: the menu host projection. None
    /// until App::run constructs it after window creation.
    menu_host: Option<Box<dyn crate::platform::menu_host::MenuHost>>,
    /// SPEC-HAL-333 Rev 4 INV-G2: the mounted in-window bar node.
    menu_bar_node: Option<NodeId>,
}

impl AppRoot {
    /// Create a new AppRoot with the given context and initial root node.
    ///
    /// SPEC-HAL-020 Stage 3: Automatically registers built-in actions.
    pub fn new(mut context: AppContext, root_node: NodeId) -> Self {
        // SPEC-HAL-020 Stage 3: Register built-in actions at startup
        crate::runtime::register_builtin_actions(&mut context.registry);

        Self {
            context,
            screens: ScreenStack::new(),
            modals: ModalStack::new(),
            shortcuts: GlobalShortcuts::new(),
            overlay_root: OverlayRoot::new(),
            root_node,
            base_screen_node: None,
            pending_widget_teardowns: Vec::new(),
            modal_dismiss_pointer_sequence_active: false,
            modal_dismiss_touch_sequences: std::collections::HashSet::new(),
            toast_widget_node: None,
            menu_host: None,
            menu_bar_node: None,
        }
    }

    /// Set the base/root node used for rendering.
    ///
    /// Future stages will let screens/modals update this.
    pub fn set_root_node(&mut self, node: NodeId) {
        self.root_node = node;
    }

    /// Get the currently active root node for rendering.
    ///
    /// Stage 3: just returns the base root. Modal/screen composition comes later.
    pub fn active_root_node(&self) -> NodeId {
        self.root_node
    }

    /// SPEC-HAL-137 INV-OVL-INPUT-1: the active modal subtree is the
    /// only widget-tree input root while a modal is mounted.
    pub fn active_modal_input_root_node(&self) -> Option<NodeId> {
        self.modals.top_entry().and_then(|entry| entry.mounted_node)
    }

    /// SPEC-HAL-137 INV-OVL-INPUT-1: base content is the input root only
    /// when no mounted modal exists.
    pub fn active_input_root_node(&self) -> NodeId {
        self.active_modal_input_root_node()
            .unwrap_or_else(|| self.active_root_node())
    }

    #[cfg(any(target_arch = "wasm32", test))]
    fn browser_paste_root(&self) -> Option<NodeId> {
        if self.context.exit_requested()
            || !self.pending_widget_teardowns.is_empty()
            || self.screens.stack.last().is_some_and(|entry| entry.needs_rebuild)
            || self.modals.stack.last().is_some_and(|entry| entry.needs_rebuild)
        {
            return None;
        }
        let root = self.active_input_root_node();
        if self.overlay_root.top().is_some_and(|entry| entry.mounted_node != Some(root)) {
            return None;
        }
        Some(root)
    }

    // ========================================================================
    // SPEC-HAL-018 Stage 6: Screen Stack Operations (with lifecycle)
    // ========================================================================

    /// Push a new screen onto the stack.
    ///
    /// Stage 6: Calls on_leave on old top (if any), then on_enter on new screen.
    pub fn push_screen(&mut self, screen: Box<dyn Screen>) {
        // 1. Pop old top temporarily to call on_leave (avoids double borrow)
        if let Some(mut old_top) = self.screens.pop() {
            {
                let mut cx = ScreenContext {
                    composite_editors: None,
                    app: &mut self.context,
                    screens: &mut self.screens,
                    modals: &mut self.modals,
                    tree: None,
                };
                old_top.on_leave(&mut cx);
            }
            // Put it back
            self.screens.push(old_top);
        }

        // 2. Push new screen
        self.screens.push(screen);

        // 3. Pop new screen temporarily to call on_enter
        if let Some(mut new_top) = self.screens.pop() {
            {
                let mut cx = ScreenContext {
                    composite_editors: None,
                    app: &mut self.context,
                    screens: &mut self.screens,
                    modals: &mut self.modals,
                    tree: None,
                };
                new_top.on_enter(&mut cx);
            }
            // Put it back
            self.screens.push(new_top);
        }
    }

    /// Pop the top screen from the stack.
    ///
    /// Stage 6: Calls on_leave on popped screen, then on_enter on new top (if any).
    /// Stage 12: Marks the new top for rebuild (so it will mount its widget).
    pub fn pop_screen(&mut self) -> Option<Box<dyn Screen>> {
        // 1. Pop and call on_leave
        let mut popped = self.screens.pop()?;
        {
            let mut cx = ScreenContext {
                composite_editors: None,
                app: &mut self.context,
                screens: &mut self.screens,
                modals: &mut self.modals,
                tree: None,
            };
            popped.on_leave(&mut cx);
        }

        // 2. Pop new top temporarily to call on_enter (if any)
        if let Some(mut new_top) = self.screens.pop() {
            {
                let mut cx = ScreenContext {
                    composite_editors: None,
                    app: &mut self.context,
                    screens: &mut self.screens,
                    modals: &mut self.modals,
                    tree: None,
                };
                new_top.on_enter(&mut cx);
            }
            // Put it back
            self.screens.push(new_top);
        }

        // Stage 12: Mark the new top for rebuild
        // When a screen is popped, the screen underneath needs to rebuild its widget
        self.screens.mark_top_rebuild();

        Some(popped)
    }

    /// Replace the top screen with a new one.
    ///
    /// Stage 6: Calls on_leave on old screen, then on_enter on new screen.
    pub fn replace_screen(&mut self, screen: Box<dyn Screen>) -> Option<Box<dyn Screen>> {
        // 1. Pop old and call on_leave
        let old = if let Some(mut old_screen) = self.screens.pop() {
            {
                let mut cx = ScreenContext {
                    composite_editors: None,
                    app: &mut self.context,
                    screens: &mut self.screens,
                    modals: &mut self.modals,
                    tree: None,
                };
                old_screen.on_leave(&mut cx);
            }
            Some(old_screen)
        } else {
            None
        };

        // 2. Push new screen
        self.screens.push(screen);

        // 3. Pop new screen temporarily to call on_enter
        if let Some(mut new_top) = self.screens.pop() {
            {
                let mut cx = ScreenContext {
                    composite_editors: None,
                    app: &mut self.context,
                    screens: &mut self.screens,
                    modals: &mut self.modals,
                    tree: None,
                };
                new_top.on_enter(&mut cx);
            }
            // Put it back
            self.screens.push(new_top);
        }

        old
    }

    /// Clear all screens.
    ///
    /// Stage 6: Calls on_leave on each screen in reverse order (top-to-bottom).
    pub fn clear_screens(&mut self) {
        for mut screen in self.screens.drain_reverse() {
            let mut cx = ScreenContext {
                composite_editors: None,
                app: &mut self.context,
                screens: &mut self.screens,
                modals: &mut self.modals,
                tree: None,
            };
            screen.on_leave(&mut cx);
        }
    }

    // ========================================================================
    // SPEC-HAL-018 Stage 6: Modal Stack Operations (with lifecycle)
    // ========================================================================

    /// Open a new modal on top of the stack.
    ///
    /// Stage 6: Calls on_enter on the new modal.
    /// S4.INV1: Captures dismiss_policy from modal before adding to OverlayRoot.
    pub fn open_modal(&mut self, mut modal: Box<dyn Screen>) {
        // S4.INV1: Capture dismiss_policy before giving up ownership
        let dismiss_policy = modal.dismiss_policy();

        // 1. Call on_enter before adding to stack
        {
            let mut cx = ScreenContext {
                composite_editors: None,
                app: &mut self.context,
                screens: &mut self.screens,
                modals: &mut self.modals,
                tree: None,
            };
            modal.on_enter(&mut cx);
        }

        // 2. Add to stack
        self.modals.open(modal);

        // 3. S2.INV1: Mirror to OverlayRoot (mounted_node is None until rebuild)
        // S4.INV1: Pass dismiss_policy captured from the modal
        self.overlay_root.push_modal(None, dismiss_policy);

        // S2.INV1: Assert parity after lifecycle operation
        self.overlay_root.assert_in_sync(self.modals.len());
    }

    /// Close the top modal.
    ///
    /// Stage 6: Calls on_leave on the closed modal. Returns true if a modal was closed.
    /// Stage 12: Queues the modal's mounted widget for removal.
    pub fn close_modal(&mut self) -> bool {
        // Stage 12: Use pop_entry to get mounted_node for cleanup
        if let Some(mut entry) = self.modals.pop_entry() {
            // Queue widget for deferred teardown (if mounted)
            if let Some(node) = entry.mounted_node {
                self.pending_widget_teardowns.push(node);
            }

            // Pop from overlay_root immediately (for correct top_id behavior)
            self.overlay_root.pop_top_modal();

            let mut cx = ScreenContext {
                composite_editors: None,
                app: &mut self.context,
                screens: &mut self.screens,
                modals: &mut self.modals,
                tree: None,
            };
            entry.screen.on_leave(&mut cx);

            // S2.INV1: Assert parity after lifecycle operation
            self.overlay_root.assert_in_sync(self.modals.len());

            true
        } else {
            false
        }
    }

    /// Close all modals.
    ///
    /// Stage 6: Calls on_leave on each modal in reverse order (top-to-bottom).
    /// Stage 12: Queues all modal mounted widgets for removal.
    /// S4.2.INV5: Each modal completes full lifecycle before next begins.
    pub fn close_all_modals(&mut self) {
        // Stage 12: Use drain_entries_reverse to get mounted_nodes (top-to-bottom)
        // S4.2.INV5: Each modal's lifecycle (on_leave) completes before next
        for mut entry in self.modals.drain_entries_reverse() {
            // Queue widget for deferred teardown (if mounted)
            if let Some(node) = entry.mounted_node {
                self.pending_widget_teardowns.push(node);
            }

            // Pop from overlay_root immediately (for correct top_id behavior)
            self.overlay_root.pop_top_modal();

            let mut cx = ScreenContext {
                composite_editors: None,
                app: &mut self.context,
                screens: &mut self.screens,
                modals: &mut self.modals,
                tree: None,
            };
            entry.screen.on_leave(&mut cx);
        }

        // S2.INV1: Both stacks should now be empty
        debug_assert!(
            self.modals.is_empty(),
            "S2.INV1.a violation: ModalStack not empty after close_all_modals"
        );
        self.overlay_root.assert_in_sync(self.modals.len());
    }

    /// SPEC-HAL-020 Stage 7: Open the action palette modal.
    ///
    /// Convenience method for opening the action palette as a modal overlay.
    /// The palette allows searching and executing actions via keyboard shortcuts.
    pub fn open_action_palette(&mut self) {
        let modal = Box::new(crate::core::action_palette_modal::ActionPaletteModal::new());
        self.open_modal(modal);
    }

    /// Stage 6: Initialize the first screen's lifecycle.
    ///
    /// Call this after pushing the initial screen (via raw ScreenStack::push)
    /// to fire on_enter exactly once. This should be called before the first frame.
    ///
    /// Note: This is for bootstrapping only. Normal screen operations via
    /// push_screen/pop_screen/replace_screen handle lifecycle automatically.
    pub fn initialize_screens(&mut self) {
        // Pop screen temporarily to call on_enter (avoids double borrow)
        if let Some(mut screen) = self.screens.pop() {
            {
                let mut cx = ScreenContext {
                    composite_editors: None,
                    app: &mut self.context,
                    screens: &mut self.screens,
                    modals: &mut self.modals,
                    tree: None,
                };
                screen.on_enter(&mut cx);
            }
            // Put it back
            self.screens.push(screen);
        }
    }

    /// SPEC-HAL-018 Stage 4/10/12: Rebuild the subtree under `root_node` to reflect
    /// the current base screen + modals.
    ///
    /// Model A1: stateless host, screens own their internal widget state.
    /// This is called once per frame BEFORE layout/paint.
    ///
    /// # Important
    /// - ScreenFrameContext borrows AppContext + tree, NOT screens/modals
    /// - Navigation must NOT happen inside Screen::build()
    /// - Screen::build() should use cx.mount_child() to add widgets to tree
    ///
    /// # Stage 12 behavior (incremental rebuild)
    /// - Only rebuilds screens/modals that have needs_rebuild = true
    /// - Base screen widget tracked in AppRoot::base_screen_node
    /// - Modal widgets tracked per-entry in ScreenEntry::mounted_node
    /// - When rebuilding, removes only that screen's subtree (not all children)
    /// - Skips build entirely for screens that don't need rebuild
    /// - Order: base screen first, then modals in stack order (bottom-to-top)
    pub fn rebuild_active_view(&mut self, tree: &mut WidgetTree) {
        // Process pending widget teardowns (deferred from close_modal/close_all_modals)
        for node in self.pending_widget_teardowns.drain(..) {
            tree.remove_node(node);
        }

        // Early return: if no screens and no modals, nothing to rebuild.
        if self.screens.is_empty() && self.modals.is_empty() {
            return;
        }

        // Stage 12/15: Build base screen conditionally.
        // Use pop_entry to get the entry with rebuild flag, not just the screen.
        // Stage 15: OR entry.needs_rebuild with screen.take_rebuild_flag() so screens
        // can trigger rebuild purely via their internal flag.
        if let Some(mut entry) = self.screens.pop_entry() {
            let mut needs = entry.needs_rebuild;
            if !needs {
                needs = entry.screen.take_rebuild_flag();
            }

            if needs {
                // INV-REBUILD-1: Consume screen rebuild flag to prevent spurious next-frame rebuild
                let _ = entry.screen.take_rebuild_flag();

                #[cfg(debug_assertions)]
                tracing::debug!("rebuild_active_view: base screen REBUILDING");

                // Remove old base screen widget if any (tracked in AppRoot)
                if let Some(old_node) = self.base_screen_node.take() {
                    tree.remove_node(old_node);
                }

                // Build and mount new widget.
                let before_children = tree.children(self.root_node);
                {
                    let mut frame_cx = ScreenFrameContext {
                        app: &mut self.context,
                        tree,
                        parent_node: self.root_node,
                    };
                    let _ = entry.screen.build(&mut frame_cx);
                }

                // Store the mounted node in AppRoot (not in entry). This must be
                // derived from the exact insertion delta, not root child position:
                // root overlays such as ToastWidget may already be mounted.
                let after_children = tree.children(self.root_node);
                let mounted_children: Vec<NodeId> = after_children
                    .iter()
                    .copied()
                    .filter(|node| !before_children.contains(node))
                    .collect();
                assert_eq!(
                    mounted_children.len(),
                    1,
                    "INV-REBUILD-ROOT: Screen::build must mount exactly one root widget"
                );
                self.base_screen_node = mounted_children.first().copied();

                // Mark root dirty so layout re-runs for new children
                tree.mark_layout_dirty(self.root_node);

                // Reset rebuild flag
                entry.needs_rebuild = false;
            } else {
                #[cfg(debug_assertions)]
                tracing::debug!("rebuild_active_view: base screen SKIPPED (no rebuild needed)");
            }
            // Per-frame data update (runs even when tree is not rebuilt)
            entry.screen.update(tree);

            // Put entry back
            self.screens.push_entry(entry);
        }

        // Stage 12: Build modals conditionally (bottom-to-top order).
        // Pop all entries, conditionally build each one, push them all back.
        let modal_count = self.modals.len();
        if modal_count > 0 {
            // Collect all modal entries (pop_entry returns top first)
            let mut temp_entries: Vec<ScreenEntry> = Vec::with_capacity(modal_count);
            for _ in 0..modal_count {
                if let Some(entry) = self.modals.pop_entry() {
                    temp_entries.push(entry);
                }
            }
            // temp_entries is now top-to-bottom; reverse to get bottom-to-top
            temp_entries.reverse();

            // Build each modal in bottom-to-top order (only if needs_rebuild)
            // Stage 15: OR entry.needs_rebuild with screen.take_rebuild_flag()
            for (idx, entry) in temp_entries.iter_mut().enumerate() {
                let mut needs = entry.needs_rebuild;
                if !needs {
                    needs = entry.screen.take_rebuild_flag();
                }

                if needs {
                    // INV-REBUILD-1: Consume screen rebuild flag to prevent spurious next-frame rebuild
                    let _ = entry.screen.take_rebuild_flag();

                    #[cfg(debug_assertions)]
                    tracing::debug!("rebuild_active_view: modal[{}] REBUILDING", idx);

                    // Remove old mounted widget if any
                    if let Some(old_node) = entry.mounted_node.take() {
                        tree.remove_node(old_node);
                    }

                    // Build and mount new widget.
                    let before_children = tree.children(self.root_node);
                    {
                        let mut frame_cx = ScreenFrameContext {
                            app: &mut self.context,
                            tree,
                            parent_node: self.root_node,
                        };
                        let _ = entry.screen.build(&mut frame_cx);
                    }

                    // Store the mounted node by exact insertion delta, not sibling order.
                    let after_children = tree.children(self.root_node);
                    let mounted_children: Vec<NodeId> = after_children
                        .iter()
                        .copied()
                        .filter(|node| !before_children.contains(node))
                        .collect();
                    assert_eq!(
                        mounted_children.len(),
                        1,
                        "INV-REBUILD-MODAL: modal Screen::build must mount exactly one root widget"
                    );
                    entry.mounted_node = mounted_children.first().copied();

                    // Modal subtrees must be hit-tested BEFORE the base screen.
                    // hit_test_node sorts children by z_order descending, so a higher
                    // z_order ensures the modal is checked first. Use idx so stacked
                    // modals have ascending z_order (topmost = highest).
                    if let Some(modal_node_id) = entry.mounted_node {
                        if let Some(node) = tree.node_mut(modal_node_id) {
                            node.z_order = (100 + idx) as i16;
                        }
                    }

                    // Mark root dirty so layout re-runs for new children
                    tree.mark_layout_dirty(self.root_node);

                    // Reset rebuild flag
                    entry.needs_rebuild = false;
                } else {
                    #[cfg(debug_assertions)]
                    tracing::debug!(
                        "rebuild_active_view: modal[{}] SKIPPED (no rebuild needed)",
                        idx
                    );
                }
            }

            // Push all entries back in order (bottom-to-top)
            for entry in temp_entries {
                self.modals.open_entry(entry);
            }
        }

        self.sync_toast_widget(tree);
    }

    fn sync_toast_widget(&mut self, tree: &mut WidgetTree) {
        // SPEC-HAL-269: Mount/unmount ToastWidget based on queue state.
        let has_active_toasts = self.context.toast_manager.borrow().has_active();
        if let Some(node) = self.toast_widget_node {
            let node_valid = tree
                .node(node)
                .is_some_and(|stored| stored.parent == Some(self.root_node));
            if !node_valid {
                self.toast_widget_node = None;
            }
        }

        if has_active_toasts {
            if let Some(node) = self.toast_widget_node {
                tree.mark_layout_dirty(node);
            } else {
                let widget = ToastWidget::new(Rc::clone(&self.context.toast_manager));
                let node = tree.add_child(self.root_node, Box::new(widget), None, 200);
                self.toast_widget_node = Some(node);
                tree.mark_layout_dirty(self.root_node);
            }
        } else {
            if let Some(node) = self.toast_widget_node.take() {
                if tree.node(node).is_some() {
                    tree.remove_node(node);
                }
                tree.mark_layout_dirty(self.root_node);
            }
        }
    }

    /// SPEC-HAL-333 Rev 4 INV-G1: install the menu host. Called once by
    /// App::run after window creation and host resolution.
    pub fn set_menu_host(
        &mut self,
        mut host: Box<dyn crate::platform::menu_host::MenuHost>,
        bar_node: Option<NodeId>,
    ) {
        host.initialize_application_roles(self.context.ui_waker());
        self.menu_host = Some(host);
        self.menu_bar_node = bar_node;
    }

    /// INV-333-QUIT-OWNER: terminal control only, after the native callback.
    /// No Screen flush, ordinary action dispatch, tree or rendering access.
    fn take_standard_quit_request(&mut self) -> bool {
        let requested = self.menu_host.as_mut().is_some_and(|host| host.take_quit_request());
        if requested {
            self.context.request_exit();
            tracing::info!(target: "halcyon::native_quit", "HAL333_QUIT core_consumed");
        }
        requested
    }

    /// SPEC-HAL-333 Class G (INV-G3): per-frame menu-host duties, in the same
    /// AppRoot phase as action flushing — never layout or paint.
    /// 1. Install the application model once per replacement (INV-G1).
    /// 2. Mirror dirty item state to the host (INV-A5).
    /// 3. Drain activations and dispatch through the Action System (INV-E1/E2).
    /// 4. In-window: apply staged projection and mark the bar layout-dirty
    ///    (SPEC-HAL-158: dirty authority lives here, never in the widget).
    fn sync_menu_host(&mut self, tree: &mut WidgetTree) {
        if self.take_standard_quit_request() {
            tracing::info!(target: "halcyon::native_quit", "HAL333_QUIT menu_sync_exit");
            return;
        }
        let Some(host) = self.menu_host.as_mut() else {
            return;
        };

        {
            let context = &mut self.context;
            if let Some(model) = context.menu_model.as_mut() {
                if !context.menu_model_installed {
                    host.install(model, &context.registry);
                    context.menu_model_installed = true;
                }
                for id in model.drain_dirty() {
                    host.sync_item(model, id);
                }
            }
        }

        let activations = host.drain_activations();
        for item_id in activations {
            let Some(action_id) = self
                .context
                .menu_model
                .as_ref()
                .and_then(|m| m.bound_action(item_id))
            else {
                continue;
            };
            // INV-E1: menu items bind app-scope commands. Engine-ranged ids
            // (SPEC-HAL-176) are keyboard-router territory; a menu binding
            // one is an authoring error — rejected, never half-dispatched.
            if action_id.is_engine_action() {
                tracing::debug!(
                    "SPEC-HAL-333: menu item {item_id} bound to engine action {action_id:?}; ignored"
                );
                continue;
            }
            let handler = self
                .context
                .registry
                .actions
                .get(&action_id)
                .map(|a| a.handler);
            if let Some(handler) = handler {
                handler(&mut self.context);
            }
        }

        if let Some(node) = self.menu_bar_node {
            let applied = tree
                .node_mut(node)
                .and_then(|n| {
                    n.widget
                        .as_any_mut()
                        .downcast_mut::<crate::widgets::menu_bar::MenuBar>()
                })
                .map(|bar| bar.apply_mailbox())
                .unwrap_or(false);
            if applied {
                tree.mark_layout_dirty(node);
            }
        }
    }

    /// Bind a global keyboard shortcut on the app root.
    pub fn bind_shortcut<F>(&mut self, shortcut: Shortcut, handler: F)
    where
        F: for<'a> Fn(&mut ScreenContext<'a>) -> bool + 'static,
    {
        self.shortcuts.bind(shortcut, handler);
    }

    // ========================================================================
    // SPEC-HAL-127 STAGE 4.1 INVARIANTS — AppRoot Dismissal Semantics
    // ========================================================================
    //
    // **S4.1.INV1 — One Event → At Most One Modal Close**
    //   A single input event must trigger zero or one close_modal() call.
    //   Never more than one per event.
    //
    // **S4.1.INV2 — ESC Dismissal Is Centralized**
    //   If overlay_root.top().dismiss_policy.on_escape == true:
    //     - ESC closes exactly one modal
    //     - ESC is consumed (returns true)
    //   If false:
    //     - No modal closes
    //     - ESC propagation behavior is explicitly tested
    //
    // **S4.1.INV3 — Outside Click Dismissal Is Centralized**
    //   On PointerDown outside top modal:
    //     - If on_outside_click == true: modal closes once
    //     - If false: modal does not close
    //     - Event is consumed in both cases (shielding)
    //
    // **S4.1.INV4 — No Double Dismissal Paths**
    //   No modal may be closed both by:
    //     - shielding path AND key handling path for the same event.
    //   Only one path fires per event.
    // ========================================================================

    // F9 retires physical Capture before reading the tree and bypasses ordinary routing.
    fn capture_blueprint_shortcut(
        &self,
        event: &FusedInputEvent,
        tree: &mut WidgetTree,
        domains: &mut InteractionDomains,
        router: &mut EventRouter,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
    ) -> Option<TreeSnapshot> {
        use crate::core::event::{
            KeyCode, KeyboardCaptureInterruption, KeyboardCaptureInterruptionReason,
        };

        if !self.context.developer_shortcuts_enabled
            || !matches!(
                event,
                FusedInputEvent::KeyDown {
                    key_code: KeyCode::F9,
                    ..
                }
            )
        {
            return None;
        }
        if domains.should_route_event(event)
            && let Some(state) = domains.resolve_window_mut(event.window_id())
        {
            router.interrupt_physical_keyboard_capture(
                tree,
                state,
                KeyboardCaptureInterruption {
                    reason: KeyboardCaptureInterruptionReason::AppConsumed,
                    key: event.key_event(),
                },
                text_engine,
            );
        }
        eprintln!("[F9] Exporting BlueprintSnapshot...");
        Some(capture_tree_snapshot(tree))
    }

    /// SPEC-HAL-018 Stage 2+5: High-level input routing (shortcuts + ESC).
    ///
    /// Returns true if the event was fully handled at the app layer and
    /// should NOT be routed further into the widget tree.
    ///
    /// Routing order:
    /// 1. Global shortcuts (Stage 2)
    /// 2. ESC closes top modal if any exist (Stage 5)
    /// 3. Otherwise, event falls through
    ///
    /// Note: Stage 7 introduces handle_fused_input_modal_first which wraps this.
    fn reserves_key(&mut self, key: &crate::core::event::KeyEvent) -> bool {
        (self.context.developer_shortcuts_enabled && key.key_code == crate::core::event::KeyCode::F12)
            || self.shortcuts.contains_key(key)
            || self
                .context
                .registry
                .binding_registry
                .lookup_key(key.key_code, key.physical_key, key.modifiers)
                .is_some_and(|id| {
                    !id.is_engine_action() && self.context.registry.actions.contains_key(&id)
                })
    }

    fn handle_fused_input_pre(&mut self, event: &crate::core::event::FusedInputEvent) -> bool {
        use crate::core::event::{FusedInputEvent, KeyCode};

        // Only handle KeyDown events at app level
        if let FusedInputEvent::KeyDown {
            key_code,
            physical_key,
            modifiers,
            ..
        } = event
        {
            // INV-354-OUTLINE-OWNER: F12 changes only this App's presentation.
            // A full rebuild would discard the mounted tree for a paint-only change.
            // The next eligible frame consumes this App's presentation snapshot.
            if self.context.developer_shortcuts_enabled && *key_code == KeyCode::F12 {
                let enabled = !self.context.debug_outlines_enabled();
                self.context.set_debug_outlines_enabled(enabled);
                eprintln!("[DEBUG] Widget outlines: {}", enabled);
                return true;
            }

            // 1. Global shortcuts get first crack
            let mut cx = ScreenContext {
                composite_editors: None,
                app: &mut self.context,
                screens: &mut self.screens,
                modals: &mut self.modals,
                tree: None,
            };

            if self
                .shortcuts
                .try_handle_key(*key_code, *physical_key, *modifiers, &mut cx)
            {
                return true;
            }

            // 2. SPEC-HAL-127 Stage 4: ESC closes top modal (if policy allows)
            // S4.INV1: OverlayRoot owns dismissal policy
            // S4.INV2: Modal code must not decide dismissal
            if *key_code == KeyCode::Escape && !self.overlay_root.is_empty() {
                // S4.INV1: Check dismiss policy from OverlayRoot
                let should_dismiss = self
                    .overlay_root
                    .top()
                    .map(|entry| entry.dismiss_policy.on_escape)
                    .unwrap_or(false);
                if should_dismiss {
                    self.close_modal();
                    return true;
                }
            }
        }

        // Not handled at app level
        false
    }

    fn handle_overlay_pointer_shielding(
        &mut self,
        event: &crate::core::event::FusedInputEvent,
    ) -> bool {
        use crate::core::event::FusedInputEvent;

        if let Some(identity) = touch_contact_identity(event) {
            if self.modal_dismiss_touch_sequences.contains(&identity) {
                if matches!(
                    event,
                    FusedInputEvent::TouchUp { .. } | FusedInputEvent::TouchCancel { .. }
                ) {
                    self.modal_dismiss_touch_sequences.remove(&identity);
                }
                return true;
            }
        }

        if self.modal_dismiss_pointer_sequence_active {
            match event {
                FusedInputEvent::PointerMove { .. }
                | FusedInputEvent::PointerUp { .. }
                | FusedInputEvent::DragStart { .. }
                | FusedInputEvent::DragUpdate { .. }
                | FusedInputEvent::DragEnd { .. } => {
                    if matches!(
                        event,
                        FusedInputEvent::PointerUp { .. } | FusedInputEvent::DragEnd { .. }
                    ) {
                        self.modal_dismiss_pointer_sequence_active = false;
                    }
                    return true;
                }
                _ => {}
            }
        }

        if self.overlay_root.is_empty() {
            return false;
        }

        // SPEC-HAL-127 Stage 4: Modal pointer/scroll shielding + outside-click dismissal
        // S3.INV2: OverlayRoot is the authority for modal presence.
        // S3.INV3: No ModalStack mutation during shielding checks.
        // S3.INV4: Same path for pointer and scroll events.
        // S4.INV1: OverlayRoot owns dismissal policy (outside click).
        let (pointer_pos, is_pointer_down): (Option<Point>, bool) =
            match event {
                FusedInputEvent::PointerMove { pos, .. }
                | FusedInputEvent::TouchMove { pos, .. } => (Some(*pos), false),
                FusedInputEvent::PointerDown { pos, .. }
                | FusedInputEvent::TouchDown { pos, .. } => (Some(*pos), true),
                FusedInputEvent::PointerUp { pos, .. }
                | FusedInputEvent::TouchUp { pos, .. }
                | FusedInputEvent::TouchCancel { pos, .. } => (Some(*pos), false),
                FusedInputEvent::DragStart { origin, .. } => (Some(*origin), false),
                FusedInputEvent::DragUpdate { current, .. } => (Some(*current), false),
                FusedInputEvent::DragEnd { current, .. } => (Some(*current), false),
                FusedInputEvent::Scroll { pos, .. } => (Some(*pos), false),
                _ => (None, false),
            };

        let Some(pos) = pointer_pos else {
            return false;
        };

        if let Some(entry) = self.modals.top_entry() {
            if !entry.covers_point(pos) {
                // S4.INV4: One dismissal decision per event.
                if is_pointer_down {
                    let should_dismiss = self
                        .overlay_root
                        .top()
                        .map(|e| e.dismiss_policy.on_outside_click)
                        .unwrap_or(false);
                    if should_dismiss {
                        self.close_modal();
                        if let Some(identity) = touch_contact_identity(event) {
                            self.modal_dismiss_touch_sequences.insert(identity);
                        } else {
                            self.modal_dismiss_pointer_sequence_active = true;
                        }
                    }
                }

                // No click-through: outside pointer/scroll input is consumed here.
                return true;
            }
        }

        false
    }

    /// SPEC-HAL-018 Stage 7+8: Modal-priority input routing with pointer shielding.
    ///
    /// Returns true if the event was fully handled and should NOT be routed
    /// to the widget tree.
    ///
    /// Routing order:
    /// 1. Top modal (if any) via Screen::handle_input
    /// 2. If an overlay is active: AppRoot Escape/global handling
    /// 3. If an overlay is active: overlay pointer/scroll shielding
    /// 4. Base screen only when no overlay is active
    /// 5. AppRoot/action shortcut handling
    /// 6. Otherwise falls through to widget tree
    ///
    /// Stage 44: tree is now passed to ScreenContext for directive polling.
    pub fn handle_fused_input_modal_first(
        &mut self,
        event: &crate::core::event::FusedInputEvent,
        tree: &mut WidgetTree,
    ) -> bool {
        use crate::core::event::FusedInputEvent;

        // 1. Top modal gets first crack (if any)
        //    Use pop-modify-push pattern to avoid borrow conflicts
        //    Stage 12: Use pop_entry/open_entry to preserve mounted_node
        if let Some(mut entry) = self.modals.pop_entry() {
            let handled = {
                let mut cx = ScreenContext {
                    composite_editors: None,
                    app: &mut self.context,
                    screens: &mut self.screens,
                    modals: &mut self.modals,
                    tree: Some(tree),
                };
                entry.screen.handle_input(event, &mut cx)
            };
            // Put it back
            self.modals.open_entry(entry);

            // Apply deferred invalidate (entry is now back on stack)
            if self.context.take_invalidate_requested() {
                self.screens.mark_top_rebuild();
            }

            if handled {
                return true;
            }
        }

        if self.handle_overlay_pointer_shielding(event) {
            return true;
        }

        if !self.overlay_root.is_empty() {
            if self.handle_fused_input_pre(event) {
                return true;
            }
            return false;
        }

        // 2. Base screen gets next shot (if any)
        //    Stage 12: Use pop_entry/push_entry to preserve rebuild flag
        if let Some(mut entry) = self.screens.pop_entry() {
            let handled = {
                let mut cx = ScreenContext {
                    composite_editors: None,
                    app: &mut self.context,
                    screens: &mut self.screens,
                    modals: &mut self.modals,
                    tree: Some(tree),
                };
                entry.screen.handle_input(event, &mut cx)
            };
            // Put it back
            self.screens.push_entry(entry);

            // Apply deferred invalidate (entry is now back on stack)
            if self.context.take_invalidate_requested() {
                self.screens.mark_top_rebuild();
            }

            if handled {
                return true;
            }
        }

        // 3. AppRoot-level handling (global shortcuts, ESC)
        if self.handle_fused_input_pre(event) {
            return true;
        }

        // 4. SPEC-HAL-020 Stage 2: Action system shortcut dispatch
        //    After global shortcuts but before modal pointer shielding.
        //    Only handles KeyDown events.
        if let FusedInputEvent::KeyDown {
            key_code,
            physical_key,
            modifiers,
            ..
        } = event
        {
            // SPEC-HAL-020C: Layered binding lookup
            // Look up action via binding_registry (mutable for lazy resolve), then copy handler.
            // SPEC-HAL-176: Skip engine-level actions (100..199) — they are dispatched by
            // the event router which has full context (tree, domain_state, focus).
            let handler_opt = {
                let action_id = self.context.registry.binding_registry.lookup_key(
                    *key_code,
                    *physical_key,
                    *modifiers,
                );
                action_id
                    .filter(|id| !id.is_engine_action())
                    .and_then(|id| self.context.registry.actions.get(&id))
                    .map(|action| action.handler)
            };
            // If found, call handler with mutable context (no borrow conflict)
            if let Some(handler) = handler_opt {
                handler(&mut self.context);
                return true;
            }
        }

        // 6. Not handled - falls through to widget tree
        false
    }

    /// Flush pending actions from all screens after event routing.
    ///
    /// Called once per frame after all events have been routed through the widget tree
    /// but before build_scene. This allows screens to poll pending actions from widgets
    /// and apply them to models, ensuring same-frame application.
    ///
    /// Order: modal (if any), then base screen.
    pub fn flush_pending_actions_all(&mut self, tree: &mut WidgetTree) {
        self.flush_pending_actions_inner(tree, None);
    }

    fn flush_pending_actions_with_composite_editors(
        &mut self,
        tree: &mut WidgetTree,
        router: &mut EventRouter,
        domain: &mut crate::core::event::InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
    ) {
        let frame_time_ms = router.frame_time_ms();
        self.flush_pending_actions_inner(
            tree,
            Some(CompositeEditorScreenResources {
                router,
                domain,
                text_engine,
                frame_time_ms,
            }),
        );
    }

    fn flush_pending_startup_modal_actions(&mut self, tree: &mut WidgetTree) {
        self.flush_pending_startup_modal_actions_inner(tree, None);
    }

    fn flush_pending_startup_modal_actions_with_composite_editors(
        &mut self,
        tree: &mut WidgetTree,
        router: &mut EventRouter,
        domain: &mut crate::core::event::InteractionDomainState,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
    ) {
        let frame_time_ms = router.frame_time_ms();
        self.flush_pending_startup_modal_actions_inner(
            tree,
            Some(CompositeEditorScreenResources {
                router,
                domain,
                text_engine,
                frame_time_ms,
            }),
        );
    }

    fn flush_pending_actions_inner(
        &mut self,
        tree: &mut WidgetTree,
        mut resources: Option<CompositeEditorScreenResources<'_>>,
    ) {
        // 1. Modal flush (if any)
        if let Some(mut entry) = self.modals.pop_entry() {
            {
                let mut cx = ScreenContext {
                    app: &mut self.context,
                    screens: &mut self.screens,
                    modals: &mut self.modals,
                    tree: Some(tree),
                    composite_editors: resources.as_mut().map(|r| r.reborrow()),
                };
                entry.screen.flush_pending_actions(&mut cx);
            }
            self.modals.open_entry(entry);

            // Apply deferred invalidate (entry is now back on stack)
            if self.context.take_invalidate_requested() {
                self.screens.mark_top_rebuild();
            }
        }

        // 2. Base screen flush (if any)
        if let Some(mut entry) = self.screens.pop_entry() {
            {
                let mut cx = ScreenContext {
                    app: &mut self.context,
                    screens: &mut self.screens,
                    modals: &mut self.modals,
                    tree: Some(tree),
                    composite_editors: resources.as_mut().map(|r| r.reborrow()),
                };
                entry.screen.flush_pending_actions(&mut cx);
            }
            self.screens.push_entry(entry);

            // Apply deferred invalidate (entry is now back on stack)
            if self.context.take_invalidate_requested() {
                self.screens.mark_top_rebuild();
            }
        }

        self.sync_toast_widget(tree);
        self.sync_menu_host(tree);
    }

    fn flush_pending_startup_modal_actions_inner(
        &mut self,
        tree: &mut WidgetTree,
        mut resources: Option<CompositeEditorScreenResources<'_>>,
    ) {
        for index in (0..self.modals.stack.len().saturating_sub(1)).rev() {
            let mut entry = self.modals.stack.remove(index);
            {
                let mut cx = ScreenContext {
                    app: &mut self.context,
                    screens: &mut self.screens,
                    modals: &mut self.modals,
                    tree: Some(tree),
                    composite_editors: resources.as_mut().map(|r| r.reborrow()),
                };
                entry.screen.flush_pending_actions(&mut cx);
            }
            self.modals.stack.insert(index, entry);
            if self.context.take_invalidate_requested() {
                self.screens.mark_top_rebuild();
            }
        }
    }

    fn startup_ready(&self) -> Result<bool, String> {
        let mut ready = true;
        if let Some(entry) = self.screens.stack.last() {
            ready &= entry.screen.startup_ready()?;
        }
        for entry in &self.modals.stack {
            ready &= entry.screen.startup_ready()?;
        }
        Ok(ready)
    }

    /// Deliver a signal to application-level screen owners.
    ///
    /// Order matches input ownership: top modal first, then base screen. Signal
    /// handling remains outside widget-tree routing and before layout.
    fn deliver_signal_modal_first(
        &mut self,
        signal: &crate::core::signal_bus::SignalEnvelope,
        tree: &mut WidgetTree,
    ) -> bool {
        if let Some(mut entry) = self.modals.pop_entry() {
            let handled = {
                let mut cx = ScreenContext {
                    composite_editors: None,
                    app: &mut self.context,
                    screens: &mut self.screens,
                    modals: &mut self.modals,
                    tree: Some(tree),
                };
                entry.screen.handle_signal(signal, &mut cx)
            };
            self.modals.open_entry(entry);

            if self.context.take_invalidate_requested() {
                self.screens.mark_top_rebuild();
            }

            if handled {
                return true;
            }
        }

        if let Some(mut entry) = self.screens.pop_entry() {
            let handled = {
                let mut cx = ScreenContext {
                    composite_editors: None,
                    app: &mut self.context,
                    screens: &mut self.screens,
                    modals: &mut self.modals,
                    tree: Some(tree),
                };
                entry.screen.handle_signal(signal, &mut cx)
            };
            self.screens.push_entry(entry);

            if self.context.take_invalidate_requested() {
                self.screens.mark_top_rebuild();
            }

            if handled {
                return true;
            }
        }

        false
    }

    fn paint_child_window_scene_modal_first(
        &mut self,
        window: &ChildWindowSceneState,
        theme: &Theme,
        text_engine: &mut dyn TextEngine,
        scene: &mut dyn crate::core::paint::PaintSink,
        action_regions: &mut Vec<ChildWindowActionRegion>,
    ) -> bool {
        if let Some(entry) = self.modals.pop_entry() {
            let handled = {
                let mut cx = ChildWindowPaintContext {
                    theme,
                    text_engine,
                    scene,
                    action_regions,
                };
                entry.screen.paint_child_window_scene(window, &mut cx)
            };
            self.modals.open_entry(entry);
            if handled {
                return true;
            }
            action_regions.clear();
        }

        if let Some(entry) = self.screens.pop_entry() {
            let handled = {
                let mut cx = ChildWindowPaintContext {
                    theme,
                    text_engine,
                    scene,
                    action_regions,
                };
                entry.screen.paint_child_window_scene(window, &mut cx)
            };
            self.screens.push_entry(entry);
            if handled {
                return true;
            }
        }

        false
    }

    /// SPEC-HAL-018 Stage 9: Process navigation commands queued by screens/modals.
    ///
    /// Executes commands using existing lifecycle-aware methods:
    /// push_screen/pop_screen/replace_screen/clear_screens,
    /// open_modal/close_modal/close_all_modals.
    ///
    /// Called once per frame in run_ui_loop, after input handling but before
    /// rebuild_active_view. This ensures navigation requests from screen input
    /// handlers take effect before the next frame is built.
    ///
    /// The queue is always empty initially (no screens use nav_* helpers yet),
    /// so this is a no-op until screens start using the new API.
    pub fn process_nav_queue(&mut self) {
        // Take queued commands from AppContext
        let cmds = self.context.take_nav_queue();

        for cmd in cmds {
            match cmd {
                NavCommand::PushScreen(screen) => {
                    self.push_screen(screen);
                }
                NavCommand::PopScreen => {
                    self.pop_screen();
                }
                NavCommand::ReplaceScreen(screen) => {
                    self.replace_screen(screen);
                }
                NavCommand::ClearScreens => {
                    self.clear_screens();
                }
                NavCommand::OpenModal(modal) => {
                    self.open_modal(modal);
                }
                NavCommand::CloseModal => {
                    self.close_modal();
                }
                NavCommand::CloseAllModals => {
                    self.close_all_modals();
                }
            }
        }
    }

    // ========================================================================
    // SPEC-HAL-038 Stage 3: Focus Scope Integration
    // ========================================================================

    /// SPEC-HAL-038 Stage 3: Get the mounted nodes of all open modals.
    ///
    /// Returns modal nodes in stack order (bottom-to-top), suitable for
    /// passing to EventRouter::sync_focus_scopes().
    ///
    /// Only returns nodes that have been mounted (have a mounted_node).
    /// Modals that haven't been built yet will not be included.
    pub fn modal_mounted_nodes(&self) -> Vec<NodeId> {
        self.modals.mounted_nodes()
    }
}

#[cfg(test)]
mod app_root_toast_tests {
    use super::*;
    use crate::core::event::{
        Event, EventPhase, FusedInputEvent, InteractionDomainState, KeyCode, Modifiers,
        PointerButton, PointerDevice, WindowId,
    };
    use crate::core::layout::{Constraints, LayoutResult};
    use crate::core::math::{Point, RectF, Size};
    use crate::core::rect_authority::LayoutAuthorityGuard;
    use crate::core::widget::{
        EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast,
    };
    use crate::model::form_binder::FormBinder;
    use crate::platform::font_manager_text_engine::FontManagerTextEngine;
    use crate::three_d::{
        CameraNavigationController3, CameraNavigationMode3, CameraNavigationPolicy3, CameraState3,
        PerspectiveProjection, WorldPoint3,
    };
    use crate::utils::id::WidgetInternalId;
    use crate::widgets::switch::Switch;

    struct CapturedFlyNavigationProbe {
        internal_id: WidgetInternalId,
        navigation: CameraNavigationController3,
        capture_entries: u8,
        motion_updates: u8,
    }

    impl CapturedFlyNavigationProbe {
        fn new(mode: CameraNavigationMode3) -> Self {
            let camera = CameraState3::try_orbit(
                WorldPoint3::try_new(0.0, 0.0, -3.0).unwrap(),
                0.0,
                0.0,
                3.8,
                PerspectiveProjection::try_finite(55.0_f32.to_radians(), 0.1, 100.0)
                    .unwrap()
                    .into(),
            )
            .unwrap();
            Self {
                internal_id: WidgetInternalId::new(),
                navigation: CameraNavigationController3::try_new(
                    camera,
                    CameraNavigationPolicy3::default(),
                    mode,
                )
                .unwrap(),
                capture_entries: 0,
                motion_updates: 0,
            }
        }

        fn set_fly(&mut self, fly: bool) {
            self.navigation.set_mode(if fly {
                CameraNavigationMode3::Fly
            } else {
                CameraNavigationMode3::Orbit
            });
        }
    }

    impl WidgetDowncast for CapturedFlyNavigationProbe {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl Widget for CapturedFlyNavigationProbe {
        fn layout(
            &mut self,
            _cx: &mut LayoutContext,
            _constraints: Constraints,
            _children: &[NodeId],
        ) -> LayoutResult {
            LayoutResult::fit(Size::new(240.0, 120.0))
        }

        fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

        fn update(&mut self, dt: f32, _cx: &mut UpdateContext) {
            if self.navigation.advance(dt).unwrap() {
                self.motion_updates += 1;
            }
        }

        fn id(&self) -> WidgetInternalId {
            self.internal_id
        }

        fn focusable(&self) -> bool {
            true
        }

        fn capture_eligible(&self) -> bool {
            true
        }

        fn needs_update(&self) -> bool {
            self.navigation.needs_update()
        }

        fn on_capture_enter(&mut self, _cx: &mut EventContext) {
            self.capture_entries += 1;
        }

        fn handle_event(
            &mut self,
            cx: &mut EventContext,
            event: &Event,
            phase: EventPhase,
        ) -> bool {
            if phase != EventPhase::Target {
                return false;
            }
            let Event::Key(key) = event else {
                return false;
            };
            let handled = self.navigation.handle_key_event(key, cx.keyboard_mode);
            if handled {
                cx.request_continuous_frames();
            }
            handled
        }
    }

    struct BoundControlScreen {
        host: ScreenHost,
        binder: FormBinder,
        applied: Rc<Cell<bool>>,
    }

    impl BoundControlScreen {
        fn with_pending_fly_binding(applied: Rc<Cell<bool>>) -> Self {
            let mut binder = FormBinder::new();
            binder.set_bool("viewport_3d_fly", true);
            Self {
                host: ScreenHost::new(),
                binder,
                applied,
            }
        }
    }

    impl Screen for BoundControlScreen {
        fn build<'a>(
            &'a mut self,
            _cx: &'a mut ScreenFrameContext<'a>,
        ) -> &'a mut dyn crate::core::widget::Widget {
            &mut self.host
        }

        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            let mut fly = self.applied.get();
            self.binder.bind(cx, |binding| {
                binding.bool("viewport_3d_fly").sync(&mut fly);
            });
            self.applied.set(fly);
        }
    }

    #[test]
    fn sync_toast_widget_marks_existing_node_dirty_after_push() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app_root = AppRoot::new(AppContext::new(Theme::dark()), root);

        app_root.context.push_toast("first", 1000, None);
        app_root.sync_toast_widget(&mut tree);
        let toast_node = app_root
            .toast_widget_node
            .expect("toast widget should mount after first push");

        tree.node_mut(toast_node)
            .expect("mounted toast node should exist")
            .dirty_layout = false;

        app_root.context.push_toast("second", 1000, None);
        app_root.sync_toast_widget(&mut tree);

        assert!(
            tree.node(toast_node)
                .expect("mounted toast node should still exist")
                .dirty_layout,
            "existing toast widget must be re-laid out after manager queue changes"
        );
    }

    #[test]
    fn post_route_flush_applies_a_bound_showcase_control_value() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app_root = AppRoot::new(AppContext::new(Theme::dark()), root);
        let applied = Rc::new(Cell::new(false));
        app_root.push_screen(Box::new(BoundControlScreen::with_pending_fly_binding(
            Rc::clone(&applied),
        )));

        app_root.flush_pending_actions_all(&mut tree);

        assert!(applied.get());
    }

    #[test]
    fn mounted_showcase_fly_routes_key_tick_and_release_without_free_look() {
        let binder = FormBinder::new();
        let mut fly_toggle = Switch::on(true).with_label("Fly camera");
        fly_toggle.set_binding("viewport_3d_fly", binder.writer());

        let theme = Theme::dark();
        let mut layout_tree = WidgetTree::new();
        let mut layout_text_engine = FontManagerTextEngine::new();
        let toggle_layout = {
            let mut cx = LayoutContext::new(&mut layout_tree, &mut layout_text_engine, &theme);
            fly_toggle.layout(&mut cx, Constraints::unbounded(), &[])
        };

        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let toggle_node = tree.add_child(root, Box::new(fly_toggle), None, 0);
        let viewport_node = tree.add_child(
            root,
            Box::new(CapturedFlyNavigationProbe::new(CameraNavigationMode3::Fly)),
            None,
            1,
        );
        {
            let _layout = LayoutAuthorityGuard::enter();
            tree.set_rect(root, RectF::new(0.0, 0.0, 320.0, 220.0));
            tree.set_rect(
                toggle_node,
                RectF::new(
                    0.0,
                    0.0,
                    toggle_layout.size.width,
                    toggle_layout.size.height,
                ),
            );
            tree.set_rect(viewport_node, RectF::new(0.0, 80.0, 240.0, 120.0));
            compute_absolute_positions(&mut tree, root, Point::zero());
            compute_absolute_paint_rects(&mut tree, root, Point::zero());
            tree.compute_viewports(root);
        }

        let mut router = EventRouter::new();
        let mut domain_state = InteractionDomainState::new();
        let mut text_engine = FontManagerTextEngine::new();
        let mut bindings = crate::runtime::binding_registry::BindingRegistry::new();
        tree.defer_focus_sequence([toggle_node, viewport_node]);
        apply_deferred_focus_requests(&mut tree, &mut router, &mut domain_state, &mut text_engine);

        let viewport_id = tree.widget_id_for_node(viewport_node).unwrap();
        assert_eq!(domain_state.focus_manager.focused(), Some(viewport_id));
        assert_eq!(
            domain_state.keyboard_mode,
            crate::core::event::KeyboardAuthorityMode::Capture
        );
        assert_eq!(
            tree.node(viewport_node)
                .and_then(|node| node
                    .widget
                    .as_any()
                    .downcast_ref::<CapturedFlyNavigationProbe>())
                .unwrap()
                .capture_entries,
            1,
            "the mounted viewport must acknowledge router-owned capture entry"
        );
        router.reset_continuous_frames_request();

        for key_code in [
            KeyCode::Character('w'),
            KeyCode::Character('a'),
            KeyCode::Character('s'),
            KeyCode::Character('d'),
        ] {
            router.route_input_event(
                &mut tree,
                FusedInputEvent::KeyDown {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    key_code,
                    physical_key: crate::core::event::PhysicalKeyCode::Unknown,
                    reservation: None,
                    modifiers: Modifiers::default(),
                    repeat: false,
                },
                Some(root),
                &mut text_engine,
                None,
                &mut domain_state,
                &mut bindings,
            );
            assert!(
                router.continuous_frames_requested(),
                "routed Fly key-down must request the normal update cadence"
            );
            let mut transition_layer = TransitionLayer::new();
            {
                let _update = UpdateAuthorityGuard::enter();
                pre_layout_update_widgets(
                    &mut tree,
                    root,
                    1.0 / 60.0,
                    &mut transition_layer,
                    &theme,
                    None,
                    None,
                );
            }
            let moved = tree
                .node(viewport_node)
                .and_then(|node| {
                    node.widget
                        .as_any()
                        .downcast_ref::<CapturedFlyNavigationProbe>()
                })
                .unwrap()
                .motion_updates;
            assert!(
                moved > 0,
                "routed Fly key {key_code:?} must move on the normal update tick before any free-look gesture"
            );
            router.route_input_event(
                &mut tree,
                FusedInputEvent::KeyUp {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    key_code,
                    physical_key: crate::core::event::PhysicalKeyCode::Unknown,
                    reservation: None,
                    modifiers: Modifiers::default(),
                },
                Some(root),
                &mut text_engine,
                None,
                &mut domain_state,
                &mut bindings,
            );
            for _ in 0..30 {
                let _update = UpdateAuthorityGuard::enter();
                pre_layout_update_widgets(
                    &mut tree,
                    root,
                    1.0 / 60.0,
                    &mut transition_layer,
                    &theme,
                    None,
                    None,
                );
            }
            assert!(
                !tree
                    .node(viewport_node)
                    .and_then(|node| node
                        .widget
                        .as_any()
                        .downcast_ref::<CapturedFlyNavigationProbe>())
                    .unwrap()
                    .navigation
                    .needs_update(),
                "routed Fly key-up must decelerate to a finite stopped state"
            );
        }
    }

    #[test]
    fn routed_showcase_fly_toggle_routes_key_and_tick_without_free_look() {
        let mut binder = FormBinder::new();
        let mut fly_toggle = Switch::on(false).with_label("Fly camera");
        fly_toggle.set_binding("viewport_3d_fly", binder.writer());

        let theme = Theme::dark();
        let mut layout_tree = WidgetTree::new();
        let mut layout_text_engine = FontManagerTextEngine::new();
        let toggle_layout = {
            let mut cx = LayoutContext::new(&mut layout_tree, &mut layout_text_engine, &theme);
            fly_toggle.layout(&mut cx, Constraints::unbounded(), &[])
        };

        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let toggle_node = tree.add_child(root, Box::new(fly_toggle), None, 0);
        let viewport_node = tree.add_child(
            root,
            Box::new(CapturedFlyNavigationProbe::new(
                CameraNavigationMode3::Orbit,
            )),
            None,
            1,
        );
        {
            let _layout = LayoutAuthorityGuard::enter();
            tree.set_rect(root, RectF::new(0.0, 0.0, 320.0, 220.0));
            tree.set_rect(
                toggle_node,
                RectF::new(
                    0.0,
                    0.0,
                    toggle_layout.size.width,
                    toggle_layout.size.height,
                ),
            );
            tree.set_rect(viewport_node, RectF::new(0.0, 80.0, 240.0, 120.0));
            compute_absolute_positions(&mut tree, root, Point::zero());
            compute_absolute_paint_rects(&mut tree, root, Point::zero());
            tree.compute_viewports(root);
        }

        let mut router = EventRouter::new();
        let mut domain_state = InteractionDomainState::new();
        let mut text_engine = FontManagerTextEngine::new();
        let mut bindings = crate::runtime::binding_registry::BindingRegistry::new();
        router.route_input_event(
            &mut tree,
            FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos: Point::new(1.0, 1.0),
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            },
            Some(root),
            &mut text_engine,
            None,
            &mut domain_state,
            &mut bindings,
        );

        let mut app = AppContext::new(Theme::dark());
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        let binding_cx = ScreenContext {
            composite_editors: None,
            app: &mut app,
            screens: &mut screens,
            modals: &mut modals,
            tree: None,
        };
        let mut fly = false;
        binder.bind(&binding_cx, |binding| {
            binding.bool("viewport_3d_fly").sync(&mut fly);
        });
        assert!(
            fly,
            "the routed Fly toggle must update its bound control state"
        );

        tree.node_mut(viewport_node)
            .and_then(|node| {
                node.widget
                    .as_any_mut()
                    .downcast_mut::<CapturedFlyNavigationProbe>()
            })
            .unwrap()
            .set_fly(fly);
        tree.defer_focus_sequence([toggle_node, viewport_node]);
        apply_deferred_focus_requests(&mut tree, &mut router, &mut domain_state, &mut text_engine);
        router.reset_continuous_frames_request();

        router.route_input_event(
            &mut tree,
            FusedInputEvent::KeyDown {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code: KeyCode::Character('w'),
                physical_key: crate::core::event::PhysicalKeyCode::Unknown,
                reservation: None,
                modifiers: Modifiers::default(),
                repeat: false,
            },
            Some(root),
            &mut text_engine,
            None,
            &mut domain_state,
            &mut bindings,
        );
        assert!(
            router.continuous_frames_requested(),
            "the routed Fly toggle key-down must request the normal update cadence"
        );
        let mut transition_layer = TransitionLayer::new();
        {
            let _update = UpdateAuthorityGuard::enter();
            pre_layout_update_widgets(
                &mut tree,
                root,
                1.0 / 60.0,
                &mut transition_layer,
                &theme,
                None,
                None,
            );
        }
        let probe = tree
            .node(viewport_node)
            .and_then(|node| {
                node.widget
                    .as_any()
                    .downcast_ref::<CapturedFlyNavigationProbe>()
            })
            .unwrap();
        assert_eq!(probe.capture_entries, 1);
        assert!(
            probe.motion_updates > 0,
            "a routed Fly-toggle must permit normal key routing and update motion before any free-look gesture"
        );
    }
}

#[cfg(test)]
mod app_menu_host_tests {
    use super::*;
    use crate::model::menu_item::MenuItem;
    use crate::model::menu_model::MenuModel;
    use crate::runtime::actions::{Action, ActionId, ActionScope};
    use crate::widgets::menu_bar::{InWindowMenuHost, MenuBar, MenuBarMailbox};

    #[derive(Default)]
    struct RoleState {
        initialized: usize,
        quit: bool,
        installed: usize,
        ordinary_drains: usize,
    }
    struct RoleHost(Rc<RefCell<RoleState>>);
    impl crate::platform::menu_host::MenuHost for RoleHost {
        fn initialize_application_roles(&mut self, wake: Option<UiWakeHandle>) {
            assert!(wake.is_none(), "manual owner fixture does not forge a native waker");
            self.0.borrow_mut().initialized += 1;
        }
        fn take_quit_request(&mut self) -> bool { std::mem::take(&mut self.0.borrow_mut().quit) }
        fn install(&mut self, _: &MenuModel, _: &ActionRegistry) { self.0.borrow_mut().installed += 1; }
        fn sync_item(&mut self, _: &MenuModel, _: crate::model::menu_item::MenuItemId) {}
        fn drain_activations(&mut self) -> Vec<crate::model::menu_item::MenuItemId> {
            self.0.borrow_mut().ordinary_drains += 1;
            vec![1]
        }
        fn occupies_in_window_bar(&self) -> bool { false }
    }

    #[test]
    fn standard_roles_initialize_without_model_and_terminal_drain_does_not_dispatch() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(Theme::dark()), root);
        let roles = Rc::new(RefCell::new(RoleState::default()));
        app.set_menu_host(Box::new(RoleHost(roles.clone())), None);
        assert_eq!(roles.borrow().initialized,1);
        assert!(app.context.menu_model.is_none());
        assert!(!app.context.exit_requested());
        roles.borrow_mut().quit = true;
        assert!(app.take_standard_quit_request());
        assert!(!app.take_standard_quit_request());
        assert!(app.context.exit_requested());
        assert_eq!(roles.borrow().ordinary_drains,0);
        assert_eq!(roles.borrow().installed,0);
    }

    #[test]
    fn standard_quit_wins_normal_sync_without_product_install_or_action() {
        let mut r=rig();
        let roles=Rc::new(RefCell::new(RoleState::default()));
        r.app_root.set_menu_host(Box::new(RoleHost(roles.clone())),None);
        r.app_root.context.registry.add(Action {id:ActionId(2000),name:"Ordinary item",description:"",category:"Test",
            shortcut:None,scope:ActionScope::Global,handler:invalidate_handler});
        let mut model=MenuModel::new();model.add_title("File",vec![row(1,"Ordinary item")]);
        model.bind(1,ActionId(2000),&r.app_root.context.registry);
        r.app_root.context.set_menu_model(model);
        roles.borrow_mut().quit=true;
        r.app_root.sync_menu_host(&mut r.tree);
        assert!(r.app_root.context.exit_requested());
        assert_eq!(roles.borrow().installed,0);
        assert_eq!(roles.borrow().ordinary_drains,0);
        assert!(!r.app_root.context.take_invalidate_requested());
    }

    #[test]
    fn external_in_window_host_keeps_default_standard_role_behavior() {
        let mut r=rig();
        assert!(!r.app_root.take_standard_quit_request());
        assert!(!r.app_root.context.exit_requested());
    }

    fn invalidate_handler(cx: &mut AppContext) {
        cx.request_invalidate();
    }

    fn row(id: u32, label: &str) -> MenuItem {
        MenuItem::ActionRow {
            id,
            label: label.to_string(),
            icon: None,
            shortcut: None,
            disabled: false,
            submenu: None,
        }
    }

    struct Rig {
        tree: WidgetTree,
        app_root: AppRoot,
        bar_node: NodeId,
        mailbox: Rc<RefCell<MenuBarMailbox>>,
    }

    fn rig() -> Rig {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app_root = AppRoot::new(AppContext::new(Theme::dark()), root);

        // The App::run wiring shape: mailbox, mounted bar, in-window host.
        let mailbox = Rc::new(RefCell::new(MenuBarMailbox::default()));
        let bar = MenuBar::new(Rc::clone(&mailbox));
        let bar_node = tree.add_child(root, Box::new(bar), None, 100);
        app_root.set_menu_host(
            Box::new(InWindowMenuHost::new(Rc::clone(&mailbox))),
            Some(bar_node),
        );

        Rig {
            tree,
            app_root,
            bar_node,
            mailbox,
        }
    }

    #[test]
    fn no_host_sync_is_no_op() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app_root = AppRoot::new(AppContext::new(Theme::dark()), root);
        app_root.sync_menu_host(&mut tree);
    }

    #[test]
    fn install_applies_once_and_marks_bar_dirty() {
        let mut r = rig();
        let mut model = MenuModel::new();
        model.add_title("File", vec![row(1, "Do")]);
        r.app_root.context.set_menu_model(model);

        r.tree.node_mut(r.bar_node).unwrap().dirty_layout = false;
        r.app_root.sync_menu_host(&mut r.tree);
        assert!(
            r.tree.node(r.bar_node).unwrap().dirty_layout,
            "install must mark the bar layout-dirty"
        );

        // Nothing changed: second frame applies nothing, no dirty.
        r.tree.node_mut(r.bar_node).unwrap().dirty_layout = false;
        r.app_root.sync_menu_host(&mut r.tree);
        assert!(!r.tree.node(r.bar_node).unwrap().dirty_layout);
    }

    #[test]
    fn model_mutation_syncs_and_marks_bar_dirty() {
        let mut r = rig();
        let mut model = MenuModel::new();
        model.add_title("File", vec![row(1, "Do")]);
        r.app_root.context.set_menu_model(model);
        r.app_root.sync_menu_host(&mut r.tree); // install frame

        r.app_root
            .context
            .menu_model_mut()
            .unwrap()
            .set_enabled(1, false);

        r.tree.node_mut(r.bar_node).unwrap().dirty_layout = false;
        r.app_root.sync_menu_host(&mut r.tree);
        assert!(
            r.tree.node(r.bar_node).unwrap().dirty_layout,
            "item sync must reach the bar and mark it dirty"
        );
    }

    #[test]
    fn activation_dispatches_bound_app_action() {
        let mut r = rig();
        r.app_root.context.registry.add(Action {
            id: ActionId(2000),
            name: "Test Menu Action",
            description: "",
            category: "Test",
            shortcut: None,
            scope: ActionScope::Global,
            handler: invalidate_handler,
        });
        let mut model = MenuModel::new();
        model.add_title("File", vec![row(1, "Do")]);
        model.bind(1, ActionId(2000), &r.app_root.context.registry);
        r.app_root.context.set_menu_model(model);
        r.app_root.sync_menu_host(&mut r.tree); // install frame

        // Activation arrives from the bar (test injector).
        r.mailbox.borrow_mut().push_activation_for_test(1);
        r.app_root.sync_menu_host(&mut r.tree);

        assert!(
            r.app_root.context.take_invalidate_requested(),
            "bound app action handler must execute on activation"
        );
    }
}

#[cfg(test)]
pub(crate) mod app_root_overlay_input_tests {
    use super::*;
    use crate::core::event::{
        CursorIcon, InteractionDomainState, KeyCode, Modifiers, PointerButton, PointerDevice,
        PointerId,
    };
    use crate::core::layout::LayoutResult;
    use crate::core::widget::{EventContext, Widget, WidgetDowncast};
    use crate::platform::font_manager_text_engine::FontManagerTextEngine;
    use crate::utils::id::WidgetInternalId;
    use web_time::Instant;

    struct BrowserInputOrderScreen {
        host: ScreenHost,
        nodes: Rc<Cell<Option<[NodeId; 3]>>>,
    }

    impl Screen for BrowserInputOrderScreen {
        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            use crate::widgets::{button::Button, flex::Flex, text_field::TextField};
            let column = cx.mount_child(Box::new(Flex::column().with_spacing(8.0)));
            self.nodes.set(Some([
                cx.tree
                    .add_child(column, Box::new(TextField::new().with_text("ab")), None, 0),
                cx.tree.add_child(
                    column,
                    Box::new(TextField::new().with_text("next")),
                    None,
                    0,
                ),
                cx.tree
                    .add_child(column, Box::new(Button::with_text("Availability")), None, 0),
            ]));
            &mut self.host
        }

        fn handle_input(&mut self, _: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
            false
        }
    }

    struct BrowserInputOrderFixture {
        app: AppRoot,
        tree: WidgetTree,
        root: NodeId,
        nodes: [NodeId; 3],
        router: EventRouter,
        domains: InteractionDomains,
        fusion: InputFusion,
        text: FontManagerTextEngine,
        timeline: TransitionLayer,
        transitions: ActiveLayoutTransitions,
        tooltip: crate::model::tooltip::TooltipManager,
        pointer: Point,
        ticker: EngineTicker,
        browser: AppBrowserEditor,
        fused: Vec<SessionQualifiedInput>,
        deferred: VecDeque<DeferredAppInput>,
    }

    impl BrowserInputOrderFixture {
        fn new() -> Self {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
            let theme = Theme::dark();
            let nodes = Rc::new(Cell::new(None));
            let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
            app.push_screen(Box::new(BrowserInputOrderScreen {
                host: ScreenHost::new(),
                nodes: nodes.clone(),
            }));
            app.rebuild_active_view(&mut tree);
            let mut text = FontManagerTextEngine::new_with_system_ui();
            let mut ticker = EngineTicker::new(Instant::now());
            ticker.begin_frame();
            {
                let _layout = LayoutAuthorityGuard::enter();
                layout_tree(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(320.0, 160.0)),
                    &theme,
                    &mut text,
                    None,
                );
            }
            let mut fixture = Self {
                app,
                tree,
                root,
                nodes: nodes.get().unwrap(),
                router: EventRouter::new(),
                domains: InteractionDomains::new(),
                fusion: InputFusion::new(),
                text,
                timeline: TransitionLayer::new(),
                transitions: ActiveLayoutTransitions::new(),
                tooltip: crate::model::tooltip::TooltipManager::new(Default::default()),
                pointer: Point::zero(),
                ticker,
                browser: AppBrowserEditor::default(),
                fused: Vec::new(),
                deferred: VecDeque::new(),
            };
            fixture.capture(0);
            fixture
        }

        fn capture(&mut self, index: usize) {
            let state = self.domains.primary_state_mut();
            let owner = self.tree.widget_id_for_node(self.nodes[index]).unwrap();
            self.router
                .request_focus_for_widget(&mut self.tree, owner, state);
            state
                .focus_manager
                .rebuild_focus_chain(&self.tree, self.root);
            if state.keyboard_mode != KeyboardAuthorityMode::Capture {
                assert!(self.router.handle_engine_action(
                    &mut self.tree,
                    crate::runtime::actions::ActionId::ENTER_WIDGET,
                    Some(self.root),
                    state,
                    &mut self.text,
                    None,
                ));
            }
            let (target, projection) =
                crate::core::event_router::browser_text::BrowserTextTarget::qualify(
                    &self.tree,
                    &self.domains,
                    WindowId::PRIMARY,
                    self.app.browser_paste_root().unwrap(),
                )
                .unwrap();
            assert_eq!(target.owner(), owner);
            self.browser.session = Some(BrowserTextSession::new(target, projection));
        }

        fn field(&self, index: usize) -> &crate::widgets::text_field::TextField {
            self.tree
                .node(self.nodes[index])
                .unwrap()
                .widget
                .as_any()
                .downcast_ref()
                .unwrap()
        }

        fn delivery<T>(
            &mut self,
            run: impl FnOnce(
                &mut AppInputDelivery<'_>,
                &mut Vec<SessionQualifiedInput>,
                &mut VecDeque<DeferredAppInput>,
            ) -> T,
        ) -> T {
            run(
                &mut AppInputDelivery {
                    app_root: &mut self.app,
                    widget_tree: &mut self.tree,
                    event_router: &mut self.router,
                    interaction_domains: &mut self.domains,
                    input_fusion: &mut self.fusion,
                    text_engine: &mut self.text,
                    transition_layer: &mut self.timeline,
                    active_layout_transitions: &self.transitions,
                    tooltip_manager: &mut self.tooltip,
                    last_pointer_pos: &mut self.pointer,
                    window: None,
                    viewport: RectF::new(0.0, 0.0, 320.0, 160.0),
                    browser: &mut self.browser,
                    #[cfg(all(target_os = "macos", debug_assertions))]
                    engine_conformance: None,
                },
                &mut self.fused,
                &mut self.deferred,
            )
        }

        fn receive(&mut self, report: BrowserTextReport) -> AppInputDrain {
            self.delivery(|delivery, fused, deferred| {
                delivery.receive_browser_input(report, fused, deferred, false, &mut false)
            })
        }

        fn frame(&mut self) -> AppInputDrain {
            let frame = self.ticker.begin_frame();
            fuse_deferred_raw_prefix(
                &mut self.deferred,
                &mut self.fused,
                &mut self.fusion,
                &self.tree,
                &mut self.domains,
            );
            self.fusion.process_frame_with_gesture_sessions(
                &frame,
                &mut self.ticker,
                &mut self.fused,
            );
            self.delivery(|delivery, fused, deferred| {
                delivery.drain_frame_input(fused, deferred, false, &mut false)
            })
        }

        fn assert_editor(&self, value: &str, anchor: usize, head: usize) {
            let field = self.field(0);
            assert_eq!(field.text(), value);
            assert_eq!(
                (field.selection().anchor, field.selection().head),
                (anchor, head)
            );
            assert_eq!(field.cursor_pos(), head);
            let projection = &self.browser.session.as_ref().unwrap().projection;
            assert_eq!(projection.value, value);
            assert_eq!(projection.selection, (anchor as u32, head as u32));
        }
    }

    fn browser_physical_key(
        logical: KeyCode,
        physical: crate::core::event::PhysicalKeyCode,
        modifiers: Modifiers,
    ) -> BrowserTextReport {
        BrowserTextReport::Key {
            key: physical_raw_key(logical, physical, modifiers, false, None),
            shortcut_text: None,
        }
    }

    fn browser_insert_report(value: &str) -> BrowserTextReport {
        BrowserTextReport::Input {
            value: value.into(),
            kind: "insertText".into(),
            composing: false,
            selection: None,
        }
    }

    #[test]
    fn hal398_app_settles_caret_before_dom_insert_and_does_not_replay() {
        use crate::core::event::PhysicalKeyCode;
        let mut f = BrowserInputOrderFixture::new();
        f.assert_editor("ab", 2, 2);
        let position = Point::new(270.0, 145.0);
        f.fusion.process_raw_with_gesture_sessions(
            RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                device: PointerDevice::Mouse,
                position,
                delta: (12.0, 4.0),
            },
            crate::core::event::InteractionDomainId::PRIMARY,
            &mut f.domains.primary_state_mut().gesture_registry,
            &f.tree,
            None,
            &mut f.fused,
        );
        assert!(f.fused.is_empty(), "the earlier move is still coalesced");
        assert_eq!(
            f.receive(browser_physical_key(
                KeyCode::Left,
                PhysicalKeyCode::ArrowLeft,
                Modifiers::default()
            )),
            AppInputDrain::Drained
        );
        assert_eq!(f.pointer, position);
        f.assert_editor("ab", 1, 1);
        assert_eq!(
            f.receive(BrowserTextReport::BeforeInput),
            AppInputDrain::Drained
        );
        assert_eq!(
            f.receive(browser_insert_report("axb")),
            AppInputDrain::Drained
        );
        f.assert_editor("axb", 2, 2);
        assert!(f.fused.is_empty() && f.deferred.is_empty());
        assert_eq!(f.frame(), AppInputDrain::Drained);
        f.assert_editor("axb", 2, 2);
    }

    #[test]
    fn hal398_app_projects_shift_selection_before_dom_replacement() {
        use crate::core::event::PhysicalKeyCode;
        let mut f = BrowserInputOrderFixture::new();
        assert_eq!(
            f.receive(browser_physical_key(
                KeyCode::Left,
                PhysicalKeyCode::ArrowLeft,
                Modifiers {
                    shift: true,
                    ..Modifiers::default()
                }
            )),
            AppInputDrain::Drained
        );
        f.assert_editor("ab", 2, 1);
        assert_eq!(
            f.receive(BrowserTextReport::BeforeInput),
            AppInputDrain::Drained
        );
        assert_eq!(
            f.receive(browser_insert_report("ax")),
            AppInputDrain::Drained
        );
        f.assert_editor("ax", 2, 2);
        assert_eq!(f.frame(), AppInputDrain::Drained);
        f.assert_editor("ax", 2, 2);
    }

    #[test]
    fn hal398_app_escape_and_tab_retire_the_original_editor_lease() {
        use crate::core::event::PhysicalKeyCode;
        for (logical, physical) in [
            (KeyCode::Escape, PhysicalKeyCode::Escape),
            (KeyCode::Tab, PhysicalKeyCode::Tab),
        ] {
            let mut f = BrowserInputOrderFixture::new();
            let source = f.browser.session.as_ref().unwrap().source();
            assert_eq!(
                f.receive(browser_physical_key(
                    logical,
                    physical,
                    Modifiers::default()
                )),
                AppInputDrain::Drained
            );
            assert!(f.browser.session.is_none());
            f.capture(1);
            f.deferred.push_back(DeferredAppInput::Browser {
                source,
                report: browser_insert_report("abx"),
            });
            assert_eq!(f.frame(), AppInputDrain::Drained);
            assert_eq!(f.field(0).text(), "ab");
            assert_eq!(f.field(1).text(), "next");
            assert_eq!(f.browser.session.as_ref().unwrap().projection.value, "next");
        }
    }

    #[test]
    fn hal398_app_availability_cutoff_keeps_later_reports_in_order() {
        use crate::core::event::PhysicalKeyCode;
        let mut f = BrowserInputOrderFixture::new();
        f.tree.request_widget_enabled(f.nodes[2], false).unwrap();
        assert_eq!(
            f.receive(BrowserTextReport::BeforeInput),
            AppInputDrain::AvailabilityPending
        );
        assert_eq!(
            f.receive(browser_insert_report("abx")),
            AppInputDrain::AvailabilityPending
        );
        assert_eq!(
            f.receive(browser_physical_key(
                KeyCode::Left,
                PhysicalKeyCode::ArrowLeft,
                Modifiers::default()
            )),
            AppInputDrain::AvailabilityPending
        );
        f.assert_editor("ab", 2, 2);
        assert_eq!(f.deferred.len(), 3);
        crate::core::widget_availability::apply_pending_widget_availability(
            &mut f.tree,
            &mut f.router,
            &mut f.fusion,
            f.domains.primary_state_mut(),
            &mut f.app.context.registry.binding_registry,
            &mut f.text,
        );
        assert_eq!(f.frame(), AppInputDrain::Drained);
        f.assert_editor("abx", 2, 2);
        assert!(f.fused.is_empty() && f.deferred.is_empty());
    }

    #[test]
    fn hal398_app_proxy_paste_respects_deferred_key_order() {
        use crate::core::event::PhysicalKeyCode;
        use crate::core::event_router::browser_paste::BrowserPasteTarget;

        let queue_paste = |f: &mut BrowserInputOrderFixture| {
            let target = BrowserPasteTarget::qualify(
                &f.tree,
                &f.domains,
                WindowId::PRIMARY,
                f.app.browser_paste_root().unwrap(),
            )
            .unwrap();
            f.browser.pending_paste = Some(target.with_text("x".into()).unwrap());
            f.browser.record_proxy_paste(&mut f.deferred);
        };
        let left = || {
            browser_physical_key(
                KeyCode::Left,
                PhysicalKeyCode::ArrowLeft,
                Modifiers::default(),
            )
        };

        let mut f = BrowserInputOrderFixture::new();
        f.browser.geometry_pending = true;
        assert_eq!(f.receive(left()), AppInputDrain::GeometryPending);
        queue_paste(&mut f);
        f.assert_editor("ab", 2, 2);

        f.browser.geometry_pending = false;
        assert_eq!(f.frame(), AppInputDrain::Drained);
        // The earlier key changes the paste's snapshotted caret. The existing
        // exact-source check must refuse it instead of applying it at either caret.
        f.assert_editor("ab", 1, 1);
        assert!(f.browser.pending_paste.is_none());

        queue_paste(&mut f);
        assert_eq!(f.receive(left()), AppInputDrain::Drained);
        f.assert_editor("axb", 1, 1);
        assert_eq!(f.frame(), AppInputDrain::Drained);
        f.assert_editor("axb", 1, 1);
    }

    struct ActivatingWidget {
        id: WidgetInternalId,
        activations: Rc<Cell<u32>>,
    }

    impl ActivatingWidget {
        fn new(activations: Rc<Cell<u32>>) -> Self {
            Self {
                id: WidgetInternalId::new(),
                activations,
            }
        }
    }

    impl WidgetDowncast for ActivatingWidget {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl Widget for ActivatingWidget {
        fn layout(
            &mut self,
            _cx: &mut LayoutContext,
            _constraints: Constraints,
            _children: &[NodeId],
        ) -> LayoutResult {
            LayoutResult::fit(Size::new(80.0, 24.0))
        }

        fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

        fn id(&self) -> WidgetInternalId {
            self.id
        }

        fn focusable(&self) -> bool {
            true
        }

        fn accepts_keyboard_activation(&self) -> bool {
            true
        }

        fn on_keyboard_activate(&mut self, _cx: &mut EventContext) {
            self.activations.set(self.activations.get() + 1);
        }
    }

    #[derive(Default)]
    struct LifecycleProbe {
        capture_enters: Cell<u32>,
        capture_leaves: Cell<u32>,
        blurs: Cell<u32>,
    }

    struct LifecycleProbeWidget {
        id: WidgetInternalId,
        probe: Rc<LifecycleProbe>,
        capture_eligible: bool,
        releases_pointer_on_capture_leave: bool,
    }

    impl LifecycleProbeWidget {
        fn new(
            probe: Rc<LifecycleProbe>,
            capture_eligible: bool,
            releases_pointer_on_capture_leave: bool,
        ) -> Self {
            Self {
                id: WidgetInternalId::new(),
                probe,
                capture_eligible,
                releases_pointer_on_capture_leave,
            }
        }
    }

    impl WidgetDowncast for LifecycleProbeWidget {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl Widget for LifecycleProbeWidget {
        fn layout(
            &mut self,
            _cx: &mut LayoutContext,
            _constraints: Constraints,
            _children: &[NodeId],
        ) -> LayoutResult {
            LayoutResult::fit(Size::new(80.0, 24.0))
        }

        fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

        fn id(&self) -> WidgetInternalId {
            self.id
        }

        fn focusable(&self) -> bool {
            true
        }

        fn capture_eligible(&self) -> bool {
            self.capture_eligible
        }

        fn on_capture_enter(&mut self, _cx: &mut EventContext) {
            self.probe
                .capture_enters
                .set(self.probe.capture_enters.get() + 1);
        }

        fn on_capture_leave(&mut self, cx: &mut EventContext) {
            self.probe
                .capture_leaves
                .set(self.probe.capture_leaves.get() + 1);
            if self.releases_pointer_on_capture_leave {
                cx.release_pointer();
                cx.request_cursor(CursorIcon::Default);
            }
        }

        fn on_blur(&mut self, _cx: &mut EventContext) {
            self.probe.blurs.set(self.probe.blurs.get() + 1);
        }
    }

    struct CountingScreen {
        handled_count: Rc<Cell<u32>>,
        host: ScreenHost,
    }

    impl CountingScreen {
        fn new(handled_count: Rc<Cell<u32>>) -> Self {
            Self {
                handled_count,
                host: ScreenHost::new(),
            }
        }
    }

    impl Screen for CountingScreen {
        fn build<'a>(
            &'a mut self,
            _cx: &'a mut ScreenFrameContext<'a>,
        ) -> &'a mut dyn crate::core::widget::Widget {
            &mut self.host
        }

        fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
            self.handled_count.set(self.handled_count.get() + 1);
            true
        }
    }

    #[test]
    fn browser_paste_app_root_refuses_pending_screen_retirement_and_exit() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(Theme::default()), root);
        assert_eq!(app.browser_paste_root(), Some(root));
        app.push_screen(Box::new(CountingScreen::new(Rc::new(Cell::new(0)))));
        assert_eq!(
            app.browser_paste_root(),
            None,
            "unbuilt Screen is not the old mounted owner"
        );
        let mut app = AppRoot::new(AppContext::new(Theme::default()), root);
        app.pending_widget_teardowns.push(root);
        assert_eq!(app.browser_paste_root(), None);
        let mut app = AppRoot::new(AppContext::new(Theme::default()), root);
        app.context.request_exit();
        assert_eq!(app.browser_paste_root(), None);
    }

    struct PopupBoundaryScreen {
        host: ScreenHost,
    }

    impl PopupBoundaryScreen {
        fn new() -> Self {
            Self {
                host: ScreenHost::new(),
            }
        }
    }

    impl Screen for PopupBoundaryScreen {
        fn build<'a>(
            &'a mut self,
            _cx: &'a mut ScreenFrameContext<'a>,
        ) -> &'a mut dyn crate::core::widget::Widget {
            &mut self.host
        }

        fn dismiss_policy(&self) -> DismissPolicy {
            DismissPolicy::popup_default()
        }

        fn covers_point(&self, logical_pos: Point) -> bool {
            RectF::new(0.0, 0.0, 50.0, 50.0).contains(logical_pos)
        }
    }

    struct MountedModalScreen {
        placeholder: ScreenHost,
    }

    impl MountedModalScreen {
        fn new() -> Self {
            Self {
                placeholder: ScreenHost::new(),
            }
        }
    }

    struct ScopeModalRoot {
        id: WidgetInternalId,
    }

    impl ScopeModalRoot {
        fn new() -> Self {
            Self {
                id: WidgetInternalId::new(),
            }
        }
    }

    impl WidgetDowncast for ScopeModalRoot {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl Widget for ScopeModalRoot {
        fn layout(
            &mut self,
            _cx: &mut LayoutContext,
            _constraints: Constraints,
            _children: &[NodeId],
        ) -> LayoutResult {
            LayoutResult::fit(Size::new(180.0, 64.0))
        }

        fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

        fn id(&self) -> WidgetInternalId {
            self.id
        }

        fn is_focus_scope(&self) -> bool {
            true
        }
    }

    struct FocusableModalScreen {
        placeholder: ScreenHost,
        focus_target_count: Rc<Cell<u32>>,
    }

    impl FocusableModalScreen {
        fn new(focus_target_count: Rc<Cell<u32>>) -> Self {
            Self {
                placeholder: ScreenHost::new(),
                focus_target_count,
            }
        }
    }

    impl Screen for FocusableModalScreen {
        fn build<'a>(
            &'a mut self,
            cx: &'a mut ScreenFrameContext<'a>,
        ) -> &'a mut dyn crate::core::widget::Widget {
            let scope_root = cx.mount_child(Box::new(ScopeModalRoot::new()));
            cx.tree.add_child(
                scope_root,
                Box::new(ActivatingWidget::new(Rc::clone(&self.focus_target_count))),
                None,
                0,
            );
            &mut self.placeholder
        }

        fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
            false
        }

        fn covers_point(&self, _logical_pos: Point) -> bool {
            true
        }

        fn dismiss_policy(&self) -> DismissPolicy {
            DismissPolicy::modal_default()
        }
    }

    impl Screen for MountedModalScreen {
        fn build<'a>(
            &'a mut self,
            cx: &'a mut ScreenFrameContext<'a>,
        ) -> &'a mut dyn crate::core::widget::Widget {
            cx.mount_child(Box::new(ScreenHost::new()));
            &mut self.placeholder
        }

        fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
            false
        }

        fn covers_point(&self, _logical_pos: Point) -> bool {
            true
        }

        fn dismiss_policy(&self) -> DismissPolicy {
            DismissPolicy::modal_default()
        }
    }

    fn empty_modifiers() -> Modifiers {
        Modifiers {
            ctrl: false,
            alt: false,
            shift: false,
            meta: false,
        }
    }

    #[derive(Default)]
    struct PhysicalResponseTrace {
        keys: RefCell<Vec<crate::core::event::KeyEvent>>,
        responses: RefCell<Vec<crate::core::event::KeyEvent>>,
        pending: RefCell<Vec<crate::core::event::KeyEvent>>,
        committed: Cell<usize>,
        interruptions: RefCell<Vec<crate::core::event::KeyboardCaptureInterruption>>,
        leaves: Cell<u32>,
        unmounts: Cell<u32>,
        screen_keys: Cell<u32>,
        screen_shortcuts: Cell<u32>,
        pending_at_shortcut: Cell<usize>,
        text: RefCell<Vec<String>>,
        redirect_on_tab: Cell<Option<crate::utils::id::TreeWidgetId>>,
        release_on_tab: Cell<bool>,
        app_consumes: Cell<bool>,
        screen_widget_key_counts: RefCell<Vec<usize>>,
        screen_events: RefCell<Vec<FusedInputEvent>>,
        notifications: RefCell<Option<std::sync::mpsc::Sender<&'static str>>>,
        capture_gate: RefCell<Option<std::sync::mpsc::Receiver<()>>>,
        notify_pending: Cell<bool>,
    }

    struct PhysicalResponseWidget {
        id: WidgetInternalId,
        trace: Rc<PhysicalResponseTrace>,
        active: bool,
        physical: bool,
    }

    impl WidgetDowncast for PhysicalResponseWidget {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl Widget for PhysicalResponseWidget {
        fn layout(
            &mut self,
            _cx: &mut LayoutContext,
            _constraints: Constraints,
            _children: &[NodeId],
        ) -> LayoutResult {
            LayoutResult::fit(Size::new(80.0, 24.0))
        }
        fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}
        fn id(&self) -> WidgetInternalId {
            self.id
        }
        fn focusable(&self) -> bool {
            true
        }
        fn capture_eligible(&self) -> bool {
            true
        }
        fn physical_keyboard_capture(&self) -> bool {
            self.physical
        }
        fn on_capture_enter(&mut self, _cx: &mut EventContext) {
            self.active = true;
            if let Some(sender) = self.trace.notifications.borrow().as_ref() {
                sender.send("capture").unwrap();
            }
            if let Some(gate) = self.trace.capture_gate.borrow_mut().take() {
                gate.recv_timeout(Duration::from_secs(5)).unwrap();
            }
        }
        fn on_capture_leave(&mut self, _cx: &mut EventContext) {
            self.active = false;
            self.trace.pending.borrow_mut().clear();
            self.trace.leaves.set(self.trace.leaves.get() + 1);
        }
        fn on_unmount(&mut self) {
            self.active = false;
            self.trace.pending.borrow_mut().clear();
            self.trace.unmounts.set(self.trace.unmounts.get() + 1);
        }
        fn on_keyboard_capture_interrupted(
            &mut self,
            interruption: &crate::core::event::KeyboardCaptureInterruption,
            _cx: &mut EventContext,
        ) {
            self.trace
                .interruptions
                .borrow_mut()
                .push(interruption.clone());
            self.trace.pending.borrow_mut().clear();
        }
        fn handle_event(
            &mut self,
            cx: &mut EventContext,
            event: &crate::core::event::Event,
            phase: crate::core::event::EventPhase,
        ) -> bool {
            use crate::core::event::{Event, EventPhase};
            if phase != EventPhase::Target {
                return false;
            }
            match event {
                Event::Key(key) if self.active => {
                    self.trace.keys.borrow_mut().push(key.clone());
                    if key.is_down {
                        self.trace.notify_pending.set(true);
                        if let Some(sender) = self.trace.notifications.borrow().as_ref() {
                            sender.send("widget").unwrap();
                        }
                    }
                    if key.key_code == KeyCode::Tab {
                        if let Some(owner) = self.trace.redirect_on_tab.get() {
                            cx.redirect_focus(owner);
                        }
                        if self.trace.release_on_tab.get() {
                            cx.release_keyboard_capture();
                        }
                        return false;
                    }
                    if key.is_down && !key.is_repeat && !key.physical_key.is_modifier() {
                        self.trace.responses.borrow_mut().push(key.clone());
                        self.trace.pending.borrow_mut().push(key.clone());
                    }
                    true
                }
                Event::Text(text) => {
                    self.trace.text.borrow_mut().push(text.text.clone());
                    true
                }
                _ => false,
            }
        }
    }

    struct PhysicalResponseScreen {
        host: ScreenHost,
        trace: Rc<PhysicalResponseTrace>,
    }

    impl Screen for PhysicalResponseScreen {
        fn build<'a>(&'a mut self, _cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            &mut self.host
        }
        fn handle_input(&mut self, event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
            if event.key_event().is_some() {
                self.trace.screen_keys.set(self.trace.screen_keys.get() + 1);
            }
            if matches!(event, FusedInputEvent::Shortcut { .. }) {
                self.trace
                    .screen_shortcuts
                    .set(self.trace.screen_shortcuts.get() + 1);
                self.trace
                    .pending_at_shortcut
                    .set(self.trace.pending.borrow().len());
                return true;
            }
            false
        }
        fn flush_pending_actions(&mut self, _cx: &mut ScreenContext<'_>) {
            let count = self.trace.pending.borrow_mut().drain(..).count();
            self.trace.committed.set(self.trace.committed.get() + count);
        }
    }

    fn physical_response_fixture() -> (
        AppRoot,
        WidgetTree,
        EventRouter,
        InteractionDomainState,
        NodeId,
        crate::utils::id::TreeWidgetId,
        Rc<PhysicalResponseTrace>,
    ) {
        physical_response_fixture_with_policy(true, AppContext::new(Theme::dark()))
    }

    fn physical_response_fixture_with_policy(
        physical: bool,
        context: AppContext,
    ) -> (
        AppRoot,
        WidgetTree,
        EventRouter,
        InteractionDomainState,
        NodeId,
        crate::utils::id::TreeWidgetId,
        Rc<PhysicalResponseTrace>,
    ) {
        let trace = Rc::new(PhysicalResponseTrace::default());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let owner = tree.add_child(
            root,
            Box::new(PhysicalResponseWidget {
                id: WidgetInternalId::new(),
                trace: Rc::clone(&trace),
                active: false,
                physical,
            }),
            None,
            0,
        );
        let owner_id = tree.widget_id_for_node(owner).unwrap();
        let mut app = AppRoot::new(context, root);
        app.push_screen(Box::new(PhysicalResponseScreen {
            host: ScreenHost::new(),
            trace: Rc::clone(&trace),
        }));
        let mut router = EventRouter::new();
        let mut state = InteractionDomainState::new();
        router.request_focus_for_widget(&mut tree, owner_id, &mut state);
        (app, tree, router, state, root, owner_id, trace)
    }

    pub(crate) fn dispatch_physical_raw(
        app: &mut AppRoot,
        tree: &mut WidgetTree,
        router: &mut EventRouter,
        state: &mut InteractionDomainState,
        fusion: &mut InputFusion,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
        raw: RawInputEvent,
    ) {
        let mut events = Vec::new();
        fusion.process_raw_with_gesture_sessions(
            raw,
            crate::core::event::InteractionDomainId::PRIMARY,
            &mut state.gesture_registry,
            tree,
            None,
            &mut events,
        );
        fusion.flush_with_gesture_sessions(&mut events);
        for input in events {
            if dispatch_session_input_to_app_root(app, tree, router, state, &input, text_engine) {
                continue;
            }
            let root = app.active_input_root_node();
            if dispatch_engine_action(
                input.event(),
                &mut app.context.registry.binding_registry,
                router,
                tree,
                root,
                state,
                text_engine,
                None,
            ) {
                continue;
            }
            router.route_session_input_event(
                tree,
                input,
                Some(root),
                text_engine,
                None,
                state,
                &mut app.context.registry.binding_registry,
            );
        }
    }

    #[test]
    fn captured_modifier_consumed_widget_does_not_reach_screen() {
        use crate::core::event::{KeyboardAuthorityMode, PhysicalKeyCode};
        let (mut app, mut tree, mut router, mut state, root, owner, trace) =
            physical_response_fixture_with_policy(false, AppContext::new(Theme::dark()));
        let mut text = FontManagerTextEngine::new();
        let mut fusion = InputFusion::new();
        assert!(router.handle_engine_action(
            &mut tree,
            crate::runtime::actions::ActionId::ENTER_WIDGET,
            Some(root),
            &mut state,
            &mut text,
            None,
        ));
        assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Capture);
        assert_eq!(state.focus_manager.focused(), Some(owner));
        let modifiers = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        let raw = physical_raw_key(
            KeyCode::Character('k'),
            PhysicalKeyCode::KeyK,
            modifiers,
            false,
            None,
        );
        let time = match &raw {
            RawInputEvent::Key { time, .. } => *time,
            _ => unreachable!(),
        };
        dispatch_physical_raw(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &mut fusion,
            &mut text,
            raw,
        );
        assert_eq!(
            trace.keys.borrow().len(),
            1,
            "actual captured widget sees the original key once"
        );
        assert_eq!(
            trace.responses.borrow().len(),
            1,
            "the real target handled it"
        );
        assert_eq!(
            trace.screen_keys.get(),
            0,
            "INV-MODIFIER-WIDGET-FIRST: consumed modified key must never reach Screen/App"
        );
        assert_eq!(state.swallow_text_at, Some(time));
        assert_eq!(state.focus_manager.focused(), Some(owner));
        assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Capture);
        assert_eq!(trace.leaves.get(), 0);
    }

    struct CapturedModifierScreen {
        host: ScreenHost,
        trace: Rc<PhysicalResponseTrace>,
        nodes: Rc<Cell<Option<(NodeId, NodeId)>>>,
        initial_focus: bool,
    }

    impl Screen for CapturedModifierScreen {
        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            let column = cx.mount_child(Box::new(
                crate::widgets::flex::Flex::column().with_spacing(8.0),
            ));
            let probe = cx.tree.add_child(
                column,
                Box::new(PhysicalResponseWidget {
                    id: WidgetInternalId::new(),
                    trace: self.trace.clone(),
                    active: false,
                    physical: false,
                }),
                None,
                0,
            );
            let field = cx.tree.add_child(
                column,
                Box::new(crate::widgets::text_field::TextField::new().with_text("editor")),
                None,
                0,
            );
            self.nodes.set(Some((probe, field)));
            if self.initial_focus {
                cx.tree.defer_focus_sequence([probe]);
            }
            &mut self.host
        }

        fn handle_input(&mut self, event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
            if matches!(event, FusedInputEvent::KeyDown { .. }) {
                self.trace.screen_keys.set(self.trace.screen_keys.get() + 1);
                self.trace
                    .screen_widget_key_counts
                    .borrow_mut()
                    .push(self.trace.keys.borrow().len());
                self.trace.screen_events.borrow_mut().push(event.clone());
                self.trace.notify_pending.set(true);
                if let Some(sender) = self.trace.notifications.borrow().as_ref() {
                    sender.send("screen").unwrap();
                }
                return self.trace.app_consumes.get();
            }
            false
        }

        fn flush_pending_actions(&mut self, _cx: &mut ScreenContext<'_>) {
            let count = self.trace.pending.borrow_mut().drain(..).count();
            self.trace.committed.set(self.trace.committed.get() + count);
            if self.trace.notify_pending.replace(false) {
                assert!(
                    self.trace.text.borrow().is_empty(),
                    "consumed paired Text cannot reach the UI-loop target"
                );
                if let Some(sender) = self.trace.notifications.borrow().as_ref() {
                    sender.send("flush").unwrap();
                }
            }
        }
    }

    struct CapturedModifierFixture {
        app: AppRoot,
        tree: WidgetTree,
        router: EventRouter,
        state: InteractionDomainState,
        fusion: InputFusion,
        text: FontManagerTextEngine,
        root: NodeId,
        probe: NodeId,
        field: NodeId,
        trace: Rc<PhysicalResponseTrace>,
    }

    impl CapturedModifierFixture {
        fn new() -> Self {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
            let trace = Rc::new(PhysicalResponseTrace::default());
            trace.app_consumes.set(true);
            let nodes = Rc::new(Cell::new(None));
            let mut app = AppRoot::new(AppContext::new(Theme::dark()), root);
            app.push_screen(Box::new(CapturedModifierScreen {
                host: ScreenHost::new(),
                trace: trace.clone(),
                nodes: nodes.clone(),
                initial_focus: false,
            }));
            app.rebuild_active_view(&mut tree);
            let (probe, field) = nodes.get().unwrap();
            let mut text = FontManagerTextEngine::new_with_system_ui();
            test_begin_frame_layout_tracking();
            {
                let _layout = LayoutAuthorityGuard::enter();
                layout_tree(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(320.0, 160.0)),
                    &app.context.theme,
                    &mut text,
                    None,
                );
            }
            let mut fixture = Self {
                app,
                tree,
                router: EventRouter::new(),
                state: InteractionDomainState::new(),
                fusion: InputFusion::new(),
                text,
                root,
                probe,
                field,
                trace,
            };
            fixture.enter(probe);
            fixture
        }

        fn enter(&mut self, node: NodeId) {
            if self.state.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture {
                assert!(self.router.handle_engine_action(
                    &mut self.tree,
                    crate::runtime::actions::ActionId::RELEASE_CAPTURE,
                    Some(self.root),
                    &mut self.state,
                    &mut self.text,
                    None
                ));
            }
            let owner = self.tree.widget_id_for_node(node).unwrap();
            self.router
                .request_focus_for_widget(&mut self.tree, owner, &mut self.state);
            assert!(self.router.handle_engine_action(
                &mut self.tree,
                crate::runtime::actions::ActionId::ENTER_WIDGET,
                Some(self.root),
                &mut self.state,
                &mut self.text,
                None
            ));
            assert_eq!(self.state.focus_manager.focused(), Some(owner));
            assert_eq!(
                self.state.keyboard_mode,
                crate::core::event::KeyboardAuthorityMode::Capture
            );
        }

        fn raw(&mut self, raw: RawInputEvent) {
            dispatch_physical_raw(
                &mut self.app,
                &mut self.tree,
                &mut self.router,
                &mut self.state,
                &mut self.fusion,
                &mut self.text,
                raw,
            );
        }

        fn key(&mut self, key: KeyCode, modifiers: Modifiers) -> Instant {
            let raw = physical_raw_key(
                key,
                crate::core::event::PhysicalKeyCode::Unknown,
                modifiers,
                false,
                None,
            );
            let time = match &raw {
                RawInputEvent::Key { time, .. } => *time,
                _ => unreachable!(),
            };
            self.raw(raw);
            time
        }

        fn qualified_tab(&mut self) -> crate::core::event::SessionQualifiedInput {
            let mut events = Vec::new();
            self.fusion.process_raw_with_gesture_sessions(
                physical_raw_key(
                    KeyCode::Tab,
                    crate::core::event::PhysicalKeyCode::Tab,
                    Modifiers {
                        ctrl: true,
                        ..Modifiers::default()
                    },
                    false,
                    None,
                ),
                self.state.focus_manager.interaction_domain_id(),
                &mut self.state.gesture_registry,
                &self.tree,
                None,
                &mut events,
            );
            self.fusion.flush_with_gesture_sessions(&mut events);
            assert_eq!(events.len(), 1);
            events.pop().unwrap()
        }
    }

    #[test]
    fn captured_modifier_refusal_reaches_screen_once_after_widget() {
        for modifiers in [
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
            Modifiers {
                alt: true,
                ..Modifiers::default()
            },
            Modifiers {
                meta: true,
                ..Modifiers::default()
            },
        ] {
            let mut f = CapturedModifierFixture::new();
            let owner = f.state.focus_manager.focused();
            let time = f.key(KeyCode::Tab, modifiers);
            assert_eq!(f.trace.keys.borrow().len(), 1);
            assert_eq!(f.trace.screen_keys.get(), 1);
            assert_eq!(&*f.trace.screen_widget_key_counts.borrow(), &[1]);
            assert_eq!(f.state.focus_manager.focused(), owner);
            assert_eq!(
                f.state.keyboard_mode,
                crate::core::event::KeyboardAuthorityMode::Capture
            );
            assert_eq!(f.state.swallow_text_at, Some(time));
            assert!(
                matches!(&f.trace.screen_events.borrow()[0], FusedInputEvent::KeyDown { window_id: WindowId::PRIMARY, time: delivered, key_code: KeyCode::Tab, physical_key: crate::core::event::PhysicalKeyCode::Unknown, reservation: None, modifiers: delivered_modifiers, repeat: false } if *delivered == time && *delivered_modifiers == modifiers)
            );
        }
    }

    #[test]
    fn browser_paste_original_app_intake_distinguishes_clipboard_seal_and_app_consumption() {
        use crate::core::event::{KeyboardKeyReservation, PhysicalKeyCode};
        for (clipboard, consumes) in [(true, true), (false, false), (false, true)] {
            let mut f = CapturedModifierFixture::new();
            f.enter(f.field);
            f.trace.app_consumes.set(consumes);
            let raw = physical_raw_key(
                if clipboard {
                    KeyCode::Character('v')
                } else {
                    KeyCode::Tab
                },
                PhysicalKeyCode::Unknown,
                Modifiers {
                    ctrl: true,
                    ..Modifiers::default()
                },
                false,
                clipboard.then_some(KeyboardKeyReservation::Clipboard),
            );
            let mut events = Vec::new();
            f.fusion.process_raw_with_gesture_sessions(
                raw,
                f.state.focus_manager.interaction_domain_id(),
                &mut f.state.gesture_registry,
                &f.tree,
                None,
                &mut events,
            );
            f.fusion.flush_with_gesture_sessions(&mut events);
            assert_eq!(events.len(), 1);
            let input = events.pop().unwrap();
            let result = dispatch_session_input_to_app_root_with_captured_routing(
                &mut f.app,
                &mut f.tree,
                &mut f.router,
                &mut f.state,
                &input,
                &mut f.text,
                None,
                None,
                None,
            );
            assert!(
                result.handled,
                "original intake seals this key against replay"
            );
            assert_eq!(
                result.blocks_browser_paste(&input, &f.state),
                !clipboard && consumes
            );
            assert_eq!(f.trace.screen_keys.get(), u32::from(!clipboard));
            assert_eq!(
                f.state.focus_manager.focused(),
                f.tree.widget_id_for_node(f.field)
            );
            assert_eq!(f.state.keyboard_mode, KeyboardAuthorityMode::Capture);
        }
    }

    #[test]
    fn captured_modifier_both_decline_keeps_capture_and_does_not_swallow_text() {
        let mut f = CapturedModifierFixture::new();
        f.trace.app_consumes.set(false);
        let owner = f.state.focus_manager.focused();
        let time = f.key(
            KeyCode::Tab,
            Modifiers {
                ctrl: true,
                shift: true,
                ..Modifiers::default()
            },
        );
        assert_eq!(&*f.trace.screen_widget_key_counts.borrow(), &[1]);
        assert_eq!(f.state.focus_manager.focused(), owner);
        assert_eq!(
            f.state.keyboard_mode,
            crate::core::event::KeyboardAuthorityMode::Capture
        );
        assert_eq!(f.state.swallow_text_at, None);
        assert_eq!(f.trace.leaves.get(), 0);
        f.raw(RawInputEvent::TextInput {
            window_id: WindowId::PRIMARY,
            time,
            text: "same".into(),
            modifiers: Modifiers::default(),
        });
        assert_eq!(&*f.trace.text.borrow(), &["same"]);
    }

    #[test]
    fn captured_modifier_widget_and_app_consumption_suppress_only_exact_paired_text() {
        for key in [KeyCode::Character('k'), KeyCode::Tab] {
            let mut f = CapturedModifierFixture::new();
            let time = f.key(
                key,
                Modifiers {
                    ctrl: true,
                    ..Modifiers::default()
                },
            );
            f.raw(RawInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time,
                text: "paired".into(),
                modifiers: Modifiers::default(),
            });
            assert!(f.trace.text.borrow().is_empty());
            assert_eq!(f.state.swallow_text_at, None);
            f.raw(RawInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time: time + Duration::from_millis(1),
                text: "fresh".into(),
                modifiers: Modifiers::default(),
            });
            assert_eq!(&*f.trace.text.borrow(), &["fresh"]);
            assert_eq!(f.trace.screen_keys.get(), u32::from(key == KeyCode::Tab));
            assert_eq!(f.trace.keys.borrow().len(), 1);
        }
    }

    #[test]
    fn captured_modifier_real_text_field_modified_home_precedes_app() {
        let mut f = CapturedModifierFixture::new();
        f.enter(f.field);
        let modifiers = Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::default()
        };
        let time = f.key(KeyCode::Home, modifiers);
        let snapshot = f
            .tree
            .node(f.field)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<crate::widgets::text_field::TextField>()
            .unwrap()
            .capture_edit_handoff()
            .unwrap();
        assert_eq!(snapshot.text(), "editor");
        assert_eq!(
            (
                snapshot.selection_anchor_byte(),
                snapshot.selection_head_byte()
            ),
            (6, 0)
        );
        assert_eq!(
            f.trace.screen_keys.get(),
            0,
            "the Screen would consume this shortcut if incorrectly called first"
        );
        assert_eq!(f.state.swallow_text_at, Some(time));
        f.raw(RawInputEvent::TextInput {
            window_id: WindowId::PRIMARY,
            time,
            text: "paired".into(),
            modifiers: Modifiers::default(),
        });
        let current = f
            .tree
            .node(f.field)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<crate::widgets::text_field::TextField>()
            .unwrap()
            .capture_edit_handoff()
            .unwrap();
        assert_eq!(current.text(), "editor");
    }

    #[test]
    fn captured_modifier_actual_focus_redirect_and_release_drop_fallback() {
        for redirect in [false, true] {
            let mut f = CapturedModifierFixture::new();
            let next = f.tree.widget_id_for_node(f.field).unwrap();
            if redirect {
                f.trace.redirect_on_tab.set(Some(next));
            } else {
                f.trace.release_on_tab.set(true);
            }
            f.key(
                KeyCode::Tab,
                Modifiers {
                    ctrl: true,
                    ..Modifiers::default()
                },
            );
            assert_eq!(f.trace.keys.borrow().len(), 1);
            assert_eq!(
                f.trace.screen_keys.get(),
                0,
                "an actual changed owner/mode cannot redirect the old key to App"
            );
            assert_eq!(f.state.swallow_text_at, None);
            if redirect {
                assert_eq!(f.state.focus_manager.focused(), Some(next));
            } else {
                assert_eq!(
                    f.state.keyboard_mode,
                    crate::core::event::KeyboardAuthorityMode::Navigation
                );
            }
        }
    }

    #[test]
    fn captured_modifier_retired_replaced_and_modal_targets_cannot_fall_through() {
        use crate::core::event_router::{CapturedAppKeyOutcome, CapturedAppKeyTarget};
        for change in [0, 1, 2] {
            let mut f = CapturedModifierFixture::new();
            let input = f.qualified_tab();
            assert!(prepare_session_input_for_app(
                &mut f.tree,
                &mut f.router,
                &mut f.state,
                &input
            ));
            let target = CapturedAppKeyTarget::qualify(&f.tree, &f.state, &input, f.root).unwrap();
            let actual = f.router.route_session_input_event_for_app(
                &mut f.tree,
                input.clone(),
                f.root,
                &mut f.text,
                None,
                &mut f.state,
                &mut f.app.context.registry.binding_registry,
                &target,
                None,
            );
            assert_eq!(actual, CapturedAppKeyOutcome::AppFallback);
            assert_eq!(f.trace.keys.borrow().len(), 1);
            match change {
                0 => {
                    f.tree.remove_node(f.probe);
                }
                1 => {
                    f.tree.replace_widget_only(
                        f.probe,
                        Box::new(PhysicalResponseWidget {
                            id: WidgetInternalId::new(),
                            trace: f.trace.clone(),
                            active: false,
                            physical: false,
                        }),
                    );
                }
                _ => {
                    f.app.modals.open(Box::new(MountedModalScreen::new()));
                }
            }
            finish_captured_app_key(
                &mut f.app,
                &mut f.tree,
                &mut f.router,
                &mut f.state,
                &input,
                &mut f.text,
                &target,
                actual,
            );
            assert_eq!(f.trace.screen_keys.get(), 0);
            assert_eq!(
                f.trace.keys.borrow().len(),
                1,
                "no replay to the old or successor widget"
            );
        }
    }

    #[test]
    fn captured_modifier_plain_and_shift_tab_keep_auto_capture_chain() {
        let mut f = CapturedModifierFixture::new();
        f.trace.app_consumes.set(false);
        f.key(KeyCode::Tab, Modifiers::default());
        assert_eq!(
            f.state.focus_manager.focused(),
            f.tree.widget_id_for_node(f.field)
        );
        assert_eq!(
            f.state.keyboard_mode,
            crate::core::event::KeyboardAuthorityMode::Capture
        );
        f.key(
            KeyCode::Tab,
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
        );
        assert_eq!(
            f.state.focus_manager.focused(),
            f.tree.widget_id_for_node(f.probe)
        );
        assert_eq!(
            f.state.keyboard_mode,
            crate::core::event::KeyboardAuthorityMode::Capture
        );
        assert_eq!(f.trace.screen_keys.get(), 2);
        assert_eq!(
            f.trace.screen_widget_key_counts.borrow()[0],
            0,
            "plain Tab keeps its original pre-widget App path"
        );
    }

    #[test]
    fn captured_modifier_reservation_escape_and_noneligible_keys_keep_precedence() {
        let mut f = CapturedModifierFixture::new();
        f.raw(physical_raw_key(
            KeyCode::Character('k'),
            crate::core::event::PhysicalKeyCode::Unknown,
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
            false,
            Some(crate::core::event::KeyboardKeyReservation::Fullscreen),
        ));
        assert!(f.trace.keys.borrow().is_empty());
        assert_eq!(f.trace.screen_keys.get(), 0);
        f.key(
            KeyCode::Control,
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
        );
        assert!(
            f.trace.keys.borrow().is_empty(),
            "bare modifier retains Screen/App precedence"
        );
        assert_eq!(f.trace.screen_keys.get(), 1);
        f.key(KeyCode::F1, Modifiers::default());
        assert!(
            f.trace.keys.borrow().is_empty(),
            "unmodified function keys retain Screen/App precedence"
        );
        assert_eq!(f.trace.screen_keys.get(), 2);
        f.key(
            KeyCode::Escape,
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
        );
        assert_eq!(
            f.state.keyboard_mode,
            crate::core::event::KeyboardAuthorityMode::Navigation
        );
        assert_eq!(
            f.trace.screen_keys.get(),
            2,
            "Escape remains structural before widgets/App"
        );
        assert!(f.trace.keys.borrow().is_empty());
    }

    #[test]
    fn captured_modifier_wrong_domain_window_root_and_relative_facts_are_rejected() {
        use crate::core::event::{InteractionDomainId, KeyboardAuthorityMode};
        use crate::core::event_router::{
            CapturedAppKeyOutcome, CapturedAppKeyTarget, RelativePointerWindowFacts,
        };
        let mut f = CapturedModifierFixture::new();
        let input = f.qualified_tab();
        let target = CapturedAppKeyTarget::qualify(&f.tree, &f.state, &input, f.root).unwrap();
        assert!(!target.is_current(&f.tree, &f.state, input.event(), f.field));
        let foreign_state = InteractionDomainState::new_for_domain(
            InteractionDomainId(71),
            f.state.ui_interaction_policy(),
        );
        assert!(!target.is_current(&f.tree, &foreign_state, input.event(), f.root));
        let facts = RelativePointerWindowFacts {
            window_id: WindowId::PRIMARY,
            interaction_domain_id: InteractionDomainId::PRIMARY,
            focused_window_id: Some(WindowId::PRIMARY),
            client_bounds: RectF::new(0.0, 0.0, 320.0, 160.0),
        };
        for wrong in [
            RelativePointerWindowFacts {
                window_id: WindowId(7),
                ..facts
            },
            RelativePointerWindowFacts {
                interaction_domain_id: InteractionDomainId(7),
                ..facts
            },
            RelativePointerWindowFacts {
                focused_window_id: None,
                ..facts
            },
        ] {
            assert_eq!(
                f.router.route_session_input_event_for_app(
                    &mut f.tree,
                    input.clone(),
                    f.root,
                    &mut f.text,
                    None,
                    &mut f.state,
                    &mut f.app.context.registry.binding_registry,
                    &target,
                    Some(wrong)
                ),
                CapturedAppKeyOutcome::NotEligible
            );
        }
        assert!(f.trace.keys.borrow().is_empty());
        assert_eq!(f.trace.screen_keys.get(), 0);
        assert_eq!(f.state.keyboard_mode, KeyboardAuthorityMode::Capture);
        assert_eq!(
            f.router.route_session_input_event_for_app(
                &mut f.tree,
                input.clone(),
                f.root,
                &mut f.text,
                None,
                &mut f.state,
                &mut f.app.context.registry.binding_registry,
                &target,
                Some(facts)
            ),
            CapturedAppKeyOutcome::AppFallback
        );
        let mut raw = physical_raw_key(
            KeyCode::Tab,
            crate::core::event::PhysicalKeyCode::Tab,
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
            false,
            None,
        );
        if let RawInputEvent::Key { window_id, .. } = &mut raw {
            *window_id = WindowId(7);
        }
        let mut foreign_input = Vec::new();
        f.fusion.process_raw_with_gesture_sessions(
            raw,
            InteractionDomainId::PRIMARY,
            &mut f.state.gesture_registry,
            &f.tree,
            None,
            &mut foreign_input,
        );
        f.fusion.flush_with_gesture_sessions(&mut foreign_input);
        assert_eq!(foreign_input.len(), 1);
        finish_captured_app_key(
            &mut f.app,
            &mut f.tree,
            &mut f.router,
            &mut f.state,
            &foreign_input[0],
            &mut f.text,
            &target,
            CapturedAppKeyOutcome::AppFallback,
        );
        assert_eq!(
            f.trace.screen_keys.get(),
            0,
            "original qualification cannot authenticate another window's key"
        );
        assert_eq!(f.trace.keys.borrow().len(), 1);
    }

    #[test]
    fn captured_modifier_public_router_without_app_recipient_does_not_navigate() {
        for qualified in [false, true] {
            let mut f = CapturedModifierFixture::new();
            let owner = f.state.focus_manager.focused();
            let input = f.qualified_tab();
            if qualified {
                f.router.route_session_input_event(
                    &mut f.tree,
                    input,
                    Some(f.root),
                    &mut f.text,
                    None,
                    &mut f.state,
                    &mut f.app.context.registry.binding_registry,
                );
            } else {
                f.router.route_input_event(
                    &mut f.tree,
                    input.event().clone(),
                    Some(f.root),
                    &mut f.text,
                    None,
                    &mut f.state,
                    &mut f.app.context.registry.binding_registry,
                );
            }
            assert_eq!(f.trace.keys.borrow().len(), 1);
            assert_eq!(f.trace.screen_keys.get(), 0);
            assert_eq!(f.state.focus_manager.focused(), owner);
            assert_eq!(
                f.state.keyboard_mode,
                crate::core::event::KeyboardAuthorityMode::Capture
            );
        }
    }

    #[test]
    fn captured_modifier_real_ui_loop_orders_widget_screen_and_flush_once() {
        use std::sync::mpsc;
        let (input_tx, input_rx) = mpsc::channel();
        let (witness_tx, witness_rx) = mpsc::channel();
        let (start_tx, start_rx) = mpsc::channel();
        let mut config = UiThreadConfig::new(
            Theme::dark(),
            Box::new(FontManagerTextEngine::new_with_system_ui()),
            Constraints::tight(Size::new(320.0, 160.0)),
        );
        config.initial_screen = Some(Box::new(move || {
            let trace = Rc::new(PhysicalResponseTrace::default());
            trace.app_consumes.set(true);
            *trace.notifications.borrow_mut() = Some(witness_tx);
            *trace.capture_gate.borrow_mut() = Some(start_rx);
            Box::new(CapturedModifierScreen {
                host: ScreenHost::new(),
                trace,
                nodes: Rc::new(Cell::new(None)),
                initial_focus: true,
            })
        }));
        let worker = spawn_ui_thread(
            config,
            || {
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
                (tree, root)
            },
            input_rx,
            SceneSwapchain::new(),
        );
        assert_eq!(
            witness_rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            "capture",
            "original deferred focus must genuinely enter Capture"
        );
        let mut raw = Vec::new();
        for code in [KeyCode::Character('k'), KeyCode::Tab] {
            let key = physical_raw_key(
                code,
                crate::core::event::PhysicalKeyCode::Unknown,
                Modifiers {
                    ctrl: true,
                    ..Modifiers::default()
                },
                false,
                None,
            );
            let time = match &key {
                RawInputEvent::Key { time, .. } => *time,
                _ => unreachable!(),
            };
            raw.push(key);
            raw.push(RawInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time,
                text: "paired".into(),
                modifiers: Modifiers::default(),
            });
        }
        // One atomic input batch; the existing loop's post-route flush is the witness.
        for event in raw {
            input_tx.send(event).unwrap();
        }
        start_tx.send(()).unwrap();
        let mut order = Vec::new();
        loop {
            let item = witness_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            order.push(item);
            if item == "flush" {
                break;
            }
        }
        drop(input_tx);
        worker.join().unwrap();
        assert_eq!(order, ["widget", "widget", "screen", "flush"]);
        assert!(
            witness_rx
                .try_iter()
                .all(|event| event != "widget" && event != "screen"),
            "no second routing/Screen pass"
        );
    }

    struct AvailabilityCutoffScreen {
        host: ScreenHost,
        nodes: Rc<Cell<Option<(NodeId, NodeId)>>>,
        seen: Rc<RefCell<Vec<FusedInputEvent>>>,
        clicks: Rc<Cell<u32>>,
        requested: bool,
    }

    impl Screen for AvailabilityCutoffScreen {
        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            let column = cx.mount_child(Box::new(
                crate::widgets::flex::Flex::column().with_spacing(8.0),
            ));
            let clicks = Rc::clone(&self.clicks);
            let button = cx.tree.add_child(
                column,
                Box::new(
                    crate::widgets::button::Button::with_text("Apply")
                        .on_click(move || clicks.set(clicks.get() + 1)),
                ),
                None,
                0,
            );
            let field = cx.tree.add_child(
                column,
                Box::new(crate::widgets::text_field::TextField::new().with_text("field")),
                None,
                0,
            );
            self.nodes.set(Some((button, field)));
            &mut self.host
        }

        fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
            self.seen.borrow_mut().push(event.clone());
            if matches!(
                event,
                FusedInputEvent::KeyDown {
                    key_code: KeyCode::Character('i'),
                    repeat: false,
                    ..
                }
            ) && !self.requested
            {
                self.requested = true;
                cx.request_widget_enabled(self.nodes.get().unwrap().0, false)
                    .unwrap();
            }
            false
        }
    }

    #[test]
    fn atomic_availability_preserves_paired_text_across_deferred_cutoff() {
        use crate::core::event::{KeyState, PhysicalKeyCode, RawButtonState, UiInteractionPolicy};
        use crate::core::widget_availability::apply_pending_widget_availability;
        use crate::runtime::actions::ActionId;
        use crate::widgets::{button::Button, text_field::TextField};

        for policy in [
            UiInteractionPolicy::NavigationAndCapture,
            UiInteractionPolicy::PointerDriven,
        ] {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
            let nodes = Rc::new(Cell::new(None));
            let seen = Rc::new(RefCell::new(Vec::new()));
            let clicks = Rc::new(Cell::new(0));
            let theme = Theme::light();
            let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
            app.push_screen(Box::new(AvailabilityCutoffScreen {
                host: ScreenHost::new(),
                nodes: Rc::clone(&nodes),
                seen: Rc::clone(&seen),
                clicks: Rc::clone(&clicks),
                requested: false,
            }));
            app.rebuild_active_view(&mut tree);
            let (button, field) = nodes.get().unwrap();
            let button_owner = tree.widget_id_for_node(button).unwrap();
            let field_owner = tree.widget_id_for_node(field).unwrap();
            let mut text = FontManagerTextEngine::new();
            test_begin_frame_layout_tracking();
            {
                let _layout = crate::core::rect_authority::LayoutAuthorityGuard::enter();
                layout_tree(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(320.0, 160.0)),
                    &theme,
                    &mut text,
                    None,
                );
            }
            let mut router = EventRouter::new();
            let mut state = InteractionDomainState::with_ui_interaction_policy(policy);
            let mut fusion = InputFusion::new();
            router.request_focus_for_widget(&mut tree, button_owner, &mut state);
            assert_eq!(
                app.context.registry.binding_registry.lookup_key(
                    KeyCode::Character('i'),
                    PhysicalKeyCode::KeyI,
                    Modifiers::default()
                ),
                Some(ActionId::ENTER_WIDGET)
            );

            let time = Instant::now();
            let fresh_time = time + Duration::from_millis(1);
            let mut events = Vec::new();
            for raw in [
                RawInputEvent::Key {
                    window_id: WindowId::PRIMARY,
                    time,
                    key_code: KeyCode::Character('i'),
                    physical_key: PhysicalKeyCode::KeyI,
                    reservation: None,
                    state: KeyState::Down,
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
                RawInputEvent::TextInput {
                    window_id: WindowId::PRIMARY,
                    time,
                    text: "i".into(),
                    modifiers: Modifiers::default(),
                },
                RawInputEvent::TextInput {
                    window_id: WindowId::PRIMARY,
                    time: fresh_time,
                    text: "fresh".into(),
                    modifiers: Modifiers::default(),
                },
                RawInputEvent::Key {
                    window_id: WindowId::PRIMARY,
                    time: time + Duration::from_millis(2),
                    key_code: KeyCode::Character('i'),
                    physical_key: PhysicalKeyCode::KeyI,
                    reservation: None,
                    state: KeyState::Up,
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
            ] {
                fusion.process_raw_with_gesture_sessions(
                    raw,
                    state.focus_manager.interaction_domain_id(),
                    &mut state.gesture_registry,
                    &tree,
                    None,
                    &mut events,
                );
            }
            fusion.flush_with_gesture_sessions(&mut events);
            assert_eq!(events.len(), 4);
            let originals: Vec<_> = events.iter().skip(1).cloned().collect();
            let mut intake = events.into_iter();
            let mut deferred = Vec::new();
            let key = next_qualified_widget_input(&tree, &mut intake, &mut deferred).unwrap();
            assert!(!dispatch_session_input_to_app_root(
                &mut app,
                &mut tree,
                &mut router,
                &mut state,
                &key,
                &mut text
            ));
            assert!(tree.has_pending_widget_availability());
            let input_root = app.active_input_root_node();
            let engine_consumed = dispatch_engine_action(
                key.event(),
                &mut app.context.registry.binding_registry,
                &mut router,
                &mut tree,
                input_root,
                &mut state,
                &mut text,
                None,
            );
            assert_eq!(
                engine_consumed,
                policy == UiInteractionPolicy::NavigationAndCapture
            );
            if !engine_consumed {
                router.route_session_input_event(
                    &mut tree,
                    key,
                    Some(input_root),
                    &mut text,
                    None,
                    &mut state,
                    &mut app.context.registry.binding_registry,
                );
            }
            assert_eq!(
                state.swallow_text_at,
                Some(time),
                "real engine/router consumption arms evidence"
            );
            assert_eq!(
                tree.node(button)
                    .unwrap()
                    .widget
                    .as_any()
                    .downcast_ref::<Button>()
                    .unwrap()
                    .keyboard_pulse_active
                    .get(),
                engine_consumed
            );
            assert!(next_qualified_widget_input(&tree, &mut intake, &mut deferred).is_none());
            assert_eq!(deferred.len(), originals.len());
            for (parked, original) in deferred.iter().zip(&originals) {
                assert!(
                    std::ptr::eq(parked.event(), original.event()),
                    "original envelope retained in order"
                );
            }
            let settlement = apply_pending_widget_availability(
                &mut tree,
                &mut router,
                &mut fusion,
                &mut state,
                &mut app.context.registry.binding_registry,
                &mut text,
            );
            assert!(settlement.rejected.is_empty());
            assert_eq!(settlement.changed, vec![button_owner]);
            assert_eq!(state.focus_manager.focused(), Some(field_owner));
            assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
            assert!(
                !tree
                    .node(button)
                    .unwrap()
                    .widget
                    .as_any()
                    .downcast_ref::<Button>()
                    .unwrap()
                    .keyboard_pulse_active
                    .get()
            );
            assert_eq!(
                state.swallow_text_at,
                Some(time),
                "availability does not own paired consumption"
            );
            assert_eq!(clicks.get(), 0);

            let mut intake = deferred.into_iter();
            let mut deferred = Vec::new();
            let residue = next_qualified_widget_input(&tree, &mut intake, &mut deferred).unwrap();
            assert!(std::ptr::eq(residue.event(), originals[0].event()));
            assert!(
                matches!(residue.event(), FusedInputEvent::TextInput { time: paired, text, .. }
                if *paired == time && text == "i")
            );
            assert!(
                dispatch_session_input_to_app_root(
                    &mut app,
                    &mut tree,
                    &mut router,
                    &mut state,
                    &residue,
                    &mut text
                ),
                "residue consumed before Screen/engine/widget"
            );
            assert_eq!(
                seen.borrow().len(),
                1,
                "Screen saw only the original KeyDown"
            );
            assert_eq!(
                state.swallow_text_at, None,
                "the authoritative Text consumer retires evidence"
            );
            while let Some(input) = next_qualified_widget_input(&tree, &mut intake, &mut deferred) {
                if dispatch_session_input_to_app_root(
                    &mut app,
                    &mut tree,
                    &mut router,
                    &mut state,
                    &input,
                    &mut text,
                ) {
                    continue;
                }
                if dispatch_engine_action(
                    input.event(),
                    &mut app.context.registry.binding_registry,
                    &mut router,
                    &mut tree,
                    input_root,
                    &mut state,
                    &mut text,
                    None,
                ) {
                    continue;
                }
                router.route_session_input_event(
                    &mut tree,
                    input,
                    Some(input_root),
                    &mut text,
                    None,
                    &mut state,
                    &mut app.context.registry.binding_registry,
                );
            }
            assert!(deferred.is_empty());
            assert_eq!(seen.borrow().len(), 3);
            assert!(
                matches!(&seen.borrow()[1], FusedInputEvent::TextInput { time, text, .. }
                if *time == fresh_time && text == "fresh")
            );
            assert!(matches!(
                &seen.borrow()[2],
                FusedInputEvent::KeyUp {
                    key_code: KeyCode::Character('i'),
                    ..
                }
            ));
            assert_eq!(
                tree.node(field)
                    .unwrap()
                    .widget
                    .as_any()
                    .downcast_ref::<TextField>()
                    .unwrap()
                    .text(),
                "field"
            );
            assert_eq!(
                clicks.get(),
                0,
                "late old KeyUp cannot activate the disabled owner"
            );

            let field_rect = tree.get_absolute_paint_rect(field).unwrap();
            let position = Point::new(
                field_rect.x + field_rect.width * 0.5,
                field_rect.y + field_rect.height * 0.5,
            );
            let fresh_press = time + Duration::from_secs(1);
            for (offset, button_state) in
                [(0, RawButtonState::Pressed), (1, RawButtonState::Released)]
            {
                dispatch_physical_raw(
                    &mut app,
                    &mut tree,
                    &mut router,
                    &mut state,
                    &mut fusion,
                    &mut text,
                    RawInputEvent::PointerButton {
                        window_id: WindowId::PRIMARY,
                        time: fresh_press + Duration::from_millis(offset),
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                        state: button_state,
                        position,
                    },
                );
            }
            assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Capture);
            dispatch_physical_raw(
                &mut app,
                &mut tree,
                &mut router,
                &mut state,
                &mut fusion,
                &mut text,
                RawInputEvent::TextInput {
                    window_id: WindowId::PRIMARY,
                    time: fresh_press + Duration::from_millis(2),
                    text: "Z".into(),
                    modifiers: Modifiers::default(),
                },
            );
            assert_eq!(
                tree.node(field)
                    .unwrap()
                    .widget
                    .as_any()
                    .downcast_ref::<TextField>()
                    .unwrap()
                    .text(),
                "fieldZ"
            );
            println!(
                "ATOMIC PAIRED TEXT {policy:?}: original pair survives cutoff; residue suppressed before Screen; fresh text/pointer/keyboard PASS"
            );
        }
    }

    struct HeldKeyButtonScreen {
        host: ScreenHost,
        nodes: Rc<Cell<Option<[NodeId; 3]>>>,
        clicks: [Rc<Cell<u32>>; 2],
        seen: Rc<RefCell<Vec<FusedInputEvent>>>,
    }

    impl Screen for HeldKeyButtonScreen {
        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            let column = cx.mount_child(Box::new(
                crate::widgets::flex::Flex::column().with_spacing(8.0),
            ));
            let buttons = [0, 1].map(|index| {
                let clicks = Rc::clone(&self.clicks[index]);
                cx.tree.add_child(
                    column,
                    Box::new(
                        crate::widgets::button::Button::with_text(if index == 0 {
                            "Original"
                        } else {
                            "Successor"
                        })
                        .on_click(move || clicks.set(clicks.get() + 1)),
                    ),
                    None,
                    0,
                )
            });
            let peer = cx.tree.add_child(
                column,
                Box::new(crate::widgets::label::Label::new("retained peer")),
                None,
                0,
            );
            self.nodes.set(Some([buttons[0], buttons[1], peer]));
            &mut self.host
        }

        fn handle_input(&mut self, event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
            self.seen.borrow_mut().push(event.clone());
            false
        }
    }

    #[test]
    fn atomic_availability_held_key_cannot_arm_focus_successor() {
        use crate::core::event::{
            InteractionDomains, KeyState, PhysicalKeyCode, RawButtonState, UiInteractionPolicy,
        };
        use crate::core::widget_availability::apply_pending_widget_availability;
        use crate::runtime::actions::ActionId;
        use crate::widgets::button::Button;

        let pulse = |tree: &WidgetTree, node| {
            tree.node(node)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<Button>()
                .unwrap()
                .keyboard_pulse_active
                .get()
        };
        for policy in [
            UiInteractionPolicy::NavigationAndCapture,
            UiInteractionPolicy::PointerDriven,
        ] {
            for (key_code, physical_key, paired_text, action) in [
                (
                    KeyCode::Space,
                    PhysicalKeyCode::Space,
                    Some(" "),
                    ActionId::ACTIVATE,
                ),
                (
                    KeyCode::Enter,
                    PhysicalKeyCode::Enter,
                    None,
                    ActionId::ENTER_WIDGET,
                ),
                (
                    KeyCode::Character('i'),
                    PhysicalKeyCode::KeyI,
                    Some("i"),
                    ActionId::ENTER_WIDGET,
                ),
            ] {
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
                let nodes = Rc::new(Cell::new(None));
                let clicks = [Rc::new(Cell::new(0)), Rc::new(Cell::new(0))];
                let seen = Rc::new(RefCell::new(Vec::new()));
                let theme = Theme::light();
                let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
                app.push_screen(Box::new(HeldKeyButtonScreen {
                    host: ScreenHost::new(),
                    nodes: Rc::clone(&nodes),
                    clicks: clicks.clone(),
                    seen: Rc::clone(&seen),
                }));
                app.rebuild_active_view(&mut tree);
                let [original, successor, peer] = nodes.get().unwrap();
                let original_owner = tree.widget_id_for_node(original).unwrap();
                let successor_owner = tree.widget_id_for_node(successor).unwrap();
                let peer_owner = tree.widget_id_for_node(peer).unwrap();
                let root_owner = tree.widget_id_for_node(root).unwrap();
                let mut text = FontManagerTextEngine::new();
                let mut router = EventRouter::new();
                let mut domains = InteractionDomains::with_ui_interaction_policy(policy);
                let mut fusion = InputFusion::new();
                let mut retained = RetainedSceneTestHarness::new();
                let mut frame_index = 0;
                let time = Instant::now();
                macro_rules! frame {
                    () => {{
                        test_begin_frame_layout_tracking();
                        frame_index += 1;
                        retained.frame_with_gesture_sessions(
                            &mut tree,
                            root,
                            Constraints::tight(Size::new(320.0, 160.0)),
                            &theme,
                            &mut text,
                            &crate::core::icons::builtin_registry(),
                            &FrameTime {
                                now: time + Duration::from_millis(frame_index * 16),
                                dt: Duration::from_millis(16),
                                frame_index,
                                reason: FrameReason::Input,
                            },
                            None,
                            &mut domains,
                            WindowId::PRIMARY,
                            &mut router,
                            &mut fusion,
                        )
                    }};
                }
                macro_rules! raw {
                    ($event:expr) => {
                        dispatch_physical_raw(
                            &mut app,
                            &mut tree,
                            &mut router,
                            domains.primary_state_mut(),
                            &mut fusion,
                            &mut text,
                            $event,
                        )
                    };
                }
                let key = |time, state, repeat| RawInputEvent::Key {
                    window_id: WindowId::PRIMARY,
                    time,
                    key_code,
                    physical_key,
                    reservation: None,
                    state,
                    repeat,
                    modifiers: Modifiers::default(),
                };
                frame!();
                router.request_focus_for_widget(
                    &mut tree,
                    original_owner,
                    domains.primary_state_mut(),
                );
                frame!();
                assert_eq!(
                    app.context.registry.binding_registry.lookup_key(
                        key_code,
                        physical_key,
                        Modifiers::default()
                    ),
                    Some(action)
                );
                let keyboard_allowed = policy == UiInteractionPolicy::NavigationAndCapture;

                raw!(key(time, KeyState::Down, false));
                assert_eq!(pulse(&tree, original), keyboard_allowed);
                for offset in [1, 2] {
                    raw!(key(
                        time + Duration::from_millis(offset),
                        KeyState::Down,
                        true
                    ));
                    assert_eq!(pulse(&tree, original), keyboard_allowed);
                    assert_eq!(clicks[0].get(), 0);
                }
                raw!(key(time + Duration::from_millis(3), KeyState::Up, false));
                assert_eq!(clicks[0].get(), u32::from(keyboard_allowed));
                assert!(!pulse(&tree, original));

                raw!(key(time + Duration::from_secs(1), KeyState::Down, false));
                assert_eq!(pulse(&tree, original), keyboard_allowed);
                tree.request_widget_enabled(original, false).unwrap();
                let repeat_time = time + Duration::from_secs(2);
                let mut pending_raw = vec![key(repeat_time, KeyState::Down, true)];
                if let Some(value) = paired_text {
                    pending_raw.push(RawInputEvent::TextInput {
                        window_id: WindowId::PRIMARY,
                        time: repeat_time,
                        text: value.into(),
                        modifiers: Modifiers::default(),
                    });
                }
                pending_raw.push(key(
                    repeat_time + Duration::from_millis(1),
                    KeyState::Up,
                    false,
                ));
                pending_raw.push(RawInputEvent::TextInput {
                    window_id: WindowId::PRIMARY,
                    time: repeat_time + Duration::from_millis(2),
                    text: "fresh".into(),
                    modifiers: Modifiers::default(),
                });
                let mut events = Vec::new();
                for raw in pending_raw {
                    let state = domains.primary_state_mut();
                    fusion.process_raw_with_gesture_sessions(
                        raw,
                        state.focus_manager.interaction_domain_id(),
                        &mut state.gesture_registry,
                        &tree,
                        None,
                        &mut events,
                    );
                }
                fusion.flush_with_gesture_sessions(&mut events);
                let originals = events.clone();
                let mut intake = events.into_iter();
                let mut deferred = Vec::new();
                assert!(next_qualified_widget_input(&tree, &mut intake, &mut deferred).is_none());
                assert_eq!(deferred.len(), originals.len());
                for (parked, original) in deferred.iter().zip(&originals) {
                    assert!(std::ptr::eq(parked.event(), original.event()));
                }
                let settlement = apply_pending_widget_availability(
                    &mut tree,
                    &mut router,
                    &mut fusion,
                    domains.primary_state_mut(),
                    &mut app.context.registry.binding_registry,
                    &mut text,
                );
                assert!(settlement.rejected.is_empty());
                assert_eq!(settlement.changed, vec![original_owner]);
                assert_eq!(
                    domains.primary_state().focus_manager.focused(),
                    Some(successor_owner)
                );
                assert_eq!(
                    domains.primary_state().keyboard_mode,
                    KeyboardAuthorityMode::Navigation
                );
                assert!(!pulse(&tree, original) && !pulse(&tree, successor));
                assert_eq!(clicks[1].get(), 0);
                frame!();
                frame!();
                let owners = [root_owner, original_owner, successor_owner, peer_owner];
                let locals = owners.map(|owner| retained.local_fragment(owner).unwrap());
                let geometry = [root, original, successor, peer].map(|node| {
                    (
                        tree.get_absolute_paint_rect(node).unwrap(),
                        tree.node(node).unwrap().layout_epoch,
                    )
                });
                assert!([root, original, successor, peer].iter().all(|node| {
                    let node = tree.node(*node).unwrap();
                    !node.dirty_layout && !node.dirty_paint && !node.dirty_composition
                }));
                let trace_start = seen.borrow().len();
                let mut intake = deferred.into_iter();
                let mut deferred = Vec::new();
                let mut delivered = 0;
                while let Some(input) =
                    next_qualified_widget_input(&tree, &mut intake, &mut deferred)
                {
                    assert!(std::ptr::eq(input.event(), originals[delivered].event()));
                    delivered += 1;
                    if dispatch_session_input_to_app_root(
                        &mut app,
                        &mut tree,
                        &mut router,
                        domains.primary_state_mut(),
                        &input,
                        &mut text,
                    ) {
                        continue;
                    }
                    let input_root = app.active_input_root_node();
                    let consumed = dispatch_engine_action(
                        input.event(),
                        &mut app.context.registry.binding_registry,
                        &mut router,
                        &mut tree,
                        input_root,
                        domains.primary_state_mut(),
                        &mut text,
                        None,
                    );
                    if matches!(input.event(), FusedInputEvent::KeyDown { repeat: true, .. }) {
                        assert_eq!(consumed, keyboard_allowed);
                        assert!(
                            !pulse(&tree, successor),
                            "repeat must never arm focus successor"
                        );
                        if keyboard_allowed {
                            assert_eq!(domains.primary_state().swallow_text_at, Some(repeat_time));
                        }
                    }
                    if !consumed {
                        router.route_session_input_event(
                            &mut tree,
                            input,
                            Some(input_root),
                            &mut text,
                            None,
                            domains.primary_state_mut(),
                            &mut app.context.registry.binding_registry,
                        );
                    }
                }
                assert_eq!(delivered, originals.len());
                assert!(deferred.is_empty());
                assert!(!pulse(&tree, successor));
                assert_eq!(clicks[0].get(), u32::from(keyboard_allowed));
                assert_eq!(clicks[1].get(), 0);
                let trace = seen.borrow();
                assert!(!trace[trace_start..].iter().any(|event| {
                    matches!(event, FusedInputEvent::TextInput { time, .. } if *time == repeat_time)
                }));
                assert!(trace[trace_start..].iter().any(|event| {
                    matches!(event, FusedInputEvent::TextInput { text, .. } if text == "fresh")
                }));
                drop(trace);
                assert!(
                    [root, original, successor, peer].iter().all(|node| {
                        let node = tree.node(*node).unwrap();
                        !node.dirty_layout && !node.dirty_paint && !node.dirty_composition
                    }),
                    "skipped repeat adds no owner or composition dirtiness"
                );
                let repeated_frame = frame!();
                assert!(!repeated_frame.scene_built);
                for (owner, local) in owners.into_iter().zip(locals) {
                    assert!(Arc::ptr_eq(
                        &local,
                        &retained.local_fragment(owner).unwrap()
                    ));
                }
                assert_eq!(
                    geometry,
                    [root, original, successor, peer].map(|node| (
                        tree.get_absolute_paint_rect(node).unwrap(),
                        tree.node(node).unwrap().layout_epoch,
                    ))
                );

                let fresh_time = time + Duration::from_secs(4);
                raw!(key(fresh_time, KeyState::Down, false));
                assert_eq!(pulse(&tree, successor), keyboard_allowed);
                raw!(key(
                    fresh_time + Duration::from_millis(1),
                    KeyState::Up,
                    false
                ));
                assert_eq!(clicks[1].get(), u32::from(keyboard_allowed));
                if !keyboard_allowed {
                    let rect = tree.get_absolute_paint_rect(successor).unwrap();
                    let position =
                        Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
                    for (offset, state) in
                        [(0, RawButtonState::Pressed), (1, RawButtonState::Released)]
                    {
                        raw!(RawInputEvent::PointerButton {
                            window_id: WindowId::PRIMARY,
                            time: fresh_time
                                + Duration::from_secs(1)
                                + Duration::from_millis(offset),
                            device: PointerDevice::Mouse,
                            button: PointerButton::Primary,
                            state,
                            position,
                        });
                    }
                    assert_eq!(clicks[1].get(), 1);
                }
                assert_eq!(
                    domains.primary_state().keyboard_mode,
                    KeyboardAuthorityMode::Navigation
                );
                println!(
                    "ATOMIC HELD KEY {policy:?} {key_code:?}: same-owner hold, successor repeat/pair cutoff, retained reuse and fresh activation PASS"
                );
            }
        }
    }

    struct OutlineAppFixture {
        app: AppRoot,
        tree: WidgetTree,
        root: NodeId,
        children: [NodeId; 2],
        retained: RetainedSceneTestHarness,
        router: EventRouter,
        state: InteractionDomainState,
        fusion: InputFusion,
        text: FontManagerTextEngine,
        icons: crate::core::icon::IconRegistry,
    }

    impl OutlineAppFixture {
        fn new() -> Self {
            Self::with_config(&AppConfig::default())
        }

        fn with_config(config: &AppConfig) -> Self {
            use crate::widgets::{fixed_spacer::FixedSpacer, flex::Flex};
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::row()), None, 0);
            let children = [
                tree.add_child(root, Box::new(FixedSpacer::new(40.0, 40.0)), None, 0),
                tree.add_child(root, Box::new(FixedSpacer::new(40.0, 40.0)), None, 0),
            ];
            Self {
                app: AppRoot::new(AppContext::from_config(config), root),
                tree,
                root,
                children,
                retained: RetainedSceneTestHarness::new(),
                router: EventRouter::new(),
                state: InteractionDomainState::new(),
                fusion: InputFusion::new(),
                text: FontManagerTextEngine::new(),
                icons: crate::core::icons::builtin_registry(),
            }
        }

        fn frame(&mut self) -> RetainedSceneTestFrame {
            self.tree.begin_layout_transition_frame();
            self.retained.frame_with_app_context(
                &mut self.tree,
                self.root,
                Constraints::tight(Size::new(160.0, 80.0)),
                &self.app.context,
                &mut self.text,
                &self.icons,
            )
        }

        fn f12(&mut self) {
            use crate::core::event::{KeyState, PhysicalKeyCode};
            let time = Instant::now();
            for state in [KeyState::Down, KeyState::Up] {
                dispatch_physical_raw(
                    &mut self.app,
                    &mut self.tree,
                    &mut self.router,
                    &mut self.state,
                    &mut self.fusion,
                    &mut self.text,
                    RawInputEvent::Key {
                        window_id: WindowId::PRIMARY,
                        time,
                        key_code: KeyCode::F12,
                        physical_key: PhysicalKeyCode::F12,
                        reservation: None,
                        state,
                        repeat: false,
                        modifiers: Modifiers::default(),
                    },
                );
            }
        }

        fn locals(&self) -> [Arc<[SceneNode]>; 3] {
            [self.root, self.children[0], self.children[1]].map(|node| {
                self.retained
                    .local_fragment(self.tree.node(node).unwrap().id)
                    .unwrap()
            })
        }

        fn assert_quiet(&mut self) {
            let before = self.locals();
            let frame = self.frame();
            assert!(!frame.scene_built && !frame.visual_changed);
            for (before, after) in before.iter().zip(self.locals()) {
                assert!(Arc::ptr_eq(before, &after));
            }
        }
    }

    fn outline_tokens(
        nodes: &[SceneNode],
    ) -> Vec<(RectF, crate::core::scene::Color, crate::core::scene::ZIndex)> {
        fn collect(
            nodes: &[SceneNode],
            tokens: &mut Vec<(RectF, crate::core::scene::Color, crate::core::scene::ZIndex)>,
        ) {
            for node in nodes {
                match node {
                    SceneNode::RetainedFragment(fragment) => collect(&fragment.children, tokens),
                    SceneNode::Rect(rect) => {
                        assert_eq!(rect.z_index, 99);
                        tokens.push((rect.rect, rect.color, rect.z_index));
                    }
                    _ => panic!("outline fixture emitted unexpected primitive"),
                }
            }
        }
        let mut tokens = Vec::new();
        collect(nodes, &mut tokens);
        tokens
    }

    #[test]
    fn app_owned_outlines_f12_and_programmatic_changes_reuse_independent_apps() {
        let mut a = OutlineAppFixture::new();
        let mut b = OutlineAppFixture::new();
        assert!(!a.app.context.debug_outlines_enabled());
        assert!(!b.app.context.debug_outlines_enabled());
        assert!(outline_tokens(&a.frame().scene_root).is_empty());
        assert!(outline_tokens(&b.frame().scene_root).is_empty());
        a.assert_quiet();
        b.assert_quiet();
        let b_locals = b.locals();
        let structure = a.tree.structure_generation();
        let geometry =
            [a.root, a.children[0], a.children[1]].map(|node| a.tree.get_absolute_paint_rect(node));
        a.f12();
        assert!(a.app.context.debug_outlines_enabled());
        assert!(!b.app.context.debug_outlines_enabled());
        assert_eq!(a.tree.structure_generation(), structure);
        assert!(
            [a.root, a.children[0], a.children[1]].iter().all(|node| {
                let node = a.tree.node(*node).unwrap();
                !node.dirty_layout && !node.dirty_paint && !node.dirty_composition
            }),
            "input changes only the App value, not WidgetTree state"
        );
        let on = a.frame();
        assert!(on.scene_built && on.visual_changed);
        assert_eq!(outline_tokens(&on.scene_root).len(), 12);
        assert_eq!(
            geometry,
            [a.root, a.children[0], a.children[1]].map(|node| a.tree.get_absolute_paint_rect(node))
        );
        a.assert_quiet();
        b.assert_quiet();
        let locals = a.locals();
        {
            let _update = UpdateAuthorityGuard::enter();
            a.tree.mark_paint_dirty(a.children[0]);
        }
        assert!(a.frame().visual_changed);
        let narrowed = a.locals();
        assert!(Arc::ptr_eq(&locals[0], &narrowed[0]));
        assert!(!Arc::ptr_eq(&locals[1], &narrowed[1]));
        assert!(
            Arc::ptr_eq(&locals[2], &narrowed[2]),
            "unchanged ON never repaints the sibling"
        );
        a.assert_quiet();
        a.f12();
        assert!(!a.app.context.debug_outlines_enabled());
        let off = a.frame();
        assert!(off.scene_built && off.visual_changed);
        assert!(outline_tokens(&off.scene_root).is_empty());
        a.assert_quiet();
        a.app.context.set_debug_outlines_enabled(false);
        a.assert_quiet();
        a.app.context.set_debug_outlines_enabled(true);
        assert_eq!(outline_tokens(&a.frame().scene_root).len(), 12);
        a.app.context.set_debug_outlines_enabled(true);
        a.assert_quiet();
        a.app.context.set_debug_outlines_enabled(false);
        assert!(outline_tokens(&a.frame().scene_root).is_empty());
        a.assert_quiet();
        b.assert_quiet();
        for (before, after) in b_locals.iter().zip(b.locals()) {
            assert!(Arc::ptr_eq(before, &after));
        }
        assert!(!AppContext::new(Theme::default()).debug_outlines_enabled());
    }

    #[test]
    fn app_owned_outlines_disabled_f12_preserves_app_bindings_and_retained_paint() {
        let mut disabled = OutlineAppFixture::with_config(
            &AppConfig::new("Public app").with_developer_shortcuts_enabled(false),
        );
        let mut enabled = OutlineAppFixture::new();
        assert!(outline_tokens(&disabled.frame().scene_root).is_empty());
        assert!(outline_tokens(&enabled.frame().scene_root).is_empty());

        disabled.f12();
        assert!(!disabled.app.context.debug_outlines_enabled());
        disabled.assert_quiet();

        let binding_calls = Rc::new(Cell::new(0));
        let calls = Rc::clone(&binding_calls);
        disabled.app.bind_shortcut(Shortcut::key(KeyCode::F12), move |_| {
            calls.set(calls.get() + 1);
            true
        });
        disabled.f12();
        assert_eq!(binding_calls.get(), 1);
        assert!(!disabled.app.context.debug_outlines_enabled());
        disabled.assert_quiet();

        enabled.f12();
        assert!(enabled.app.context.debug_outlines_enabled());
        assert_eq!(outline_tokens(&enabled.frame().scene_root).len(), 12);
        assert!(!disabled.app.context.debug_outlines_enabled());
        disabled.assert_quiet();
    }

    #[test]
    fn app_owned_outlines_developer_policy_guards_f9_before_capture_and_export() {
        use crate::core::event::{
            KeyboardAuthorityMode, KeyboardCaptureInterruptionReason, PhysicalKeyCode,
        };

        for (config, enabled) in [
            (
                AppConfig::default().with_developer_shortcuts_enabled(false),
                false,
            ),
            (AppConfig::default(), true),
        ] {
            let (mut app, mut tree, mut router, state, root, owner, trace) =
                physical_response_fixture_with_policy(true, AppContext::from_config(&config));
            let mut domains = config.interaction_domains();
            *domains.primary_state_mut() = state;
            let mut text = FontManagerTextEngine::new();
            assert!(router.handle_engine_action(
                &mut tree,
                crate::runtime::actions::ActionId::ENTER_WIDGET,
                Some(root),
                domains.primary_state_mut(),
                &mut text,
                None,
            ));
            let event = FusedInputEvent::KeyDown {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code: KeyCode::F9,
                physical_key: PhysicalKeyCode::F9,
                reservation: None,
                modifiers: Modifiers::default(),
                repeat: false,
            };
            let snapshot = app.capture_blueprint_shortcut(
                &event,
                &mut tree,
                &mut domains,
                &mut router,
                &mut text,
            );
            if enabled {
                let snapshot = snapshot.expect("default F9 captures the mounted tree for export");
                assert!(snapshot.widgets.contains_key(&owner.0));
                assert_eq!(
                    domains.primary_state().keyboard_mode,
                    KeyboardAuthorityMode::Navigation
                );
                let interruptions = trace.interruptions.borrow();
                assert_eq!(interruptions.len(), 1);
                assert_eq!(
                    interruptions[0].reason,
                    KeyboardCaptureInterruptionReason::AppConsumed
                );
            } else {
                assert!(snapshot.is_none());
                let mut fusion = InputFusion::new();
                for (key, physical) in [
                    (KeyCode::F9, PhysicalKeyCode::F9),
                    (KeyCode::F12, PhysicalKeyCode::F12),
                ] {
                    dispatch_physical_raw(
                        &mut app,
                        &mut tree,
                        &mut router,
                        domains.primary_state_mut(),
                        &mut fusion,
                        &mut text,
                        physical_raw_key(key, physical, Modifiers::default(), false, None),
                    );
                }
                let keys = trace.keys.borrow();
                assert_eq!(
                    keys.iter().map(|key| key.key_code).collect::<Vec<_>>(),
                    [KeyCode::F9, KeyCode::F12]
                );
                assert!(trace.interruptions.borrow().is_empty());
                assert_eq!(
                    domains.primary_state().keyboard_mode,
                    KeyboardAuthorityMode::Capture
                );
                assert!(!app.context.debug_outlines_enabled());
            }
            assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
        }
    }

    #[test]
    fn app_owned_outlines_immutable_snapshot_matches_fresh_visual_tokens() {
        let mut f = OutlineAppFixture::new();
        f.frame();
        f.f12();
        f.tree.begin_layout_transition_frame();
        test_begin_frame_layout_tracking();
        let continuation = prepare_scene_paint(
            &mut f.tree,
            f.root,
            Constraints::tight(Size::new(160.0, 80.0)),
            &f.app.context.theme,
            &mut f.text,
            0,
            0.0,
            &mut f.retained.transition_layer,
            &mut f.retained.active_layout_transitions,
            None,
            1.0,
            None,
            &mut f.retained.custom_render_presentation_bindings,
            None,
            None,
            false,
            None,
            KeyboardAuthorityMode::Navigation,
            None,
            false,
            &mut f.retained.cache,
            None,
            None,
            f.app.context.debug_outlines_enabled(),
        );
        let SceneBuildContinuation::Paint(continuation) = continuation else {
            panic!("current outline snapshot must reach paint");
        };
        assert!(continuation.debug_outlines);
        f.app.context.set_debug_outlines_enabled(false);
        let outcome = resume_scene_paint(
            continuation,
            &mut f.tree,
            &f.app.context.theme,
            &mut f.text,
            &f.icons,
            &f.retained.transition_layer,
            &mut Vec::new(),
            TooltipSceneInput::Explicit(None),
            &mut f.retained.recycled_scene,
            &mut f.retained.cache,
        );
        let scene = outcome.scene.unwrap();
        let retained = outline_tokens(&scene.root);
        assert_eq!(retained.len(), 12);
        assert!(f.retained.cache.context_key.unwrap().debug_outlines);
        let rects = InterpolatedVisualRects::default();
        for scale in [1.0, 2.0] {
            let (fresh, _) = {
                let _paint = PaintAuthorityGuard::enter();
                paint_tree_fresh(
                    &f.tree,
                    f.root,
                    &f.app.context.theme,
                    &mut f.text,
                    &f.icons,
                    0,
                    f.retained.transition_layer.timeline(),
                    &rects,
                    scale,
                    None,
                    &mut Vec::new(),
                    None,
                    None,
                    KeyboardAuthorityMode::Navigation,
                    true,
                )
            };
            let tokens = outline_tokens(&fresh.root);
            if scale == 1.0 {
                assert_eq!(tokens, retained);
            }
            let mut expected = Vec::new();
            for (node, color) in [
                (
                    f.root,
                    crate::core::paint::Color::from_srgb(1.0, 0.0, 0.0, 0.8),
                ),
                (
                    f.children[0],
                    crate::core::paint::Color::from_srgb(0.0, 0.8, 0.0, 0.8),
                ),
                (
                    f.children[1],
                    crate::core::paint::Color::from_srgb(0.0, 0.8, 0.0, 0.8),
                ),
            ] {
                let r = f.tree.get_absolute_paint_rect(node).unwrap();
                let thickness = 3.0 / scale;
                for edge in [
                    RectF::new(r.x, r.y, r.width, thickness),
                    RectF::new(r.x, r.y + r.height - thickness, r.width, thickness),
                    RectF::new(r.x, r.y, thickness, r.height),
                    RectF::new(r.x + r.width - thickness, r.y, thickness, r.height),
                ] {
                    expected.push((edge, color.into(), 99));
                }
            }
            assert_eq!(
                tokens, expected,
                "original depth colors, Z and three physical pixels"
            );
        }
        assert!(
            outline_tokens(&f.frame().scene_root).is_empty(),
            "next frame consumes the owner's newer OFF value"
        );
        f.assert_quiet();
    }

    fn physical_raw_key(
        logical: KeyCode,
        physical: crate::core::event::PhysicalKeyCode,
        modifiers: Modifiers,
        repeat: bool,
        reservation: Option<crate::core::event::KeyboardKeyReservation>,
    ) -> RawInputEvent {
        RawInputEvent::Key {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            key_code: logical,
            physical_key: physical,
            reservation,
            state: crate::core::event::KeyState::Down,
            repeat,
            modifiers,
        }
    }

    #[test]
    fn physical_keyboard_capture_interrupts_before_fusion_shortcut_consumption() {
        use crate::core::event::{KeyboardAuthorityMode, PhysicalKeyCode, ShortcutScope};
        use crate::core::input_fusion::KeyChord;
        let (mut app, mut tree, mut router, mut state, root, owner, trace) =
            physical_response_fixture();
        let mut text = FontManagerTextEngine::new();
        let mut fusion = InputFusion::new();
        let modifiers = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        fusion.register_shortcut(
            ShortcutScope::Global,
            KeyChord::physical(PhysicalKeyCode::KeyA, modifiers).unwrap(),
        );
        assert!(router.handle_engine_action(
            &mut tree,
            crate::runtime::actions::ActionId::ENTER_WIDGET,
            Some(root),
            &mut state,
            &mut text,
            None,
        ));
        dispatch_physical_raw(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &mut fusion,
            &mut text,
            physical_raw_key(
                KeyCode::Character('ф'),
                PhysicalKeyCode::KeyA,
                modifiers,
                false,
                None,
            ),
        );
        assert_eq!(trace.screen_shortcuts.get(), 1);
        assert_eq!(trace.pending_at_shortcut.get(), 0);
        assert_eq!(trace.interruptions.borrow().len(), 1);
        assert_eq!(trace.leaves.get(), 1);
        assert!(trace.pending.borrow().is_empty());
        assert_eq!(trace.committed.get(), 0);
        assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert_eq!(state.focus_manager.focused(), Some(owner));
        assert!(trace.keys.borrow().is_empty());
        assert!(trace.responses.borrow().is_empty());
    }

    #[test]
    fn physical_keyboard_registered_global_reservation_preserves_other_modes() {
        use crate::core::event::{KeyboardAuthorityMode, PhysicalKeyCode, ShortcutScope};
        use crate::core::input_fusion::KeyChord;
        use crate::runtime::binding_registry::{
            Binding, BindingLayer, BindingPriority, InputPattern,
        };
        let modifiers = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        for (captured, physical) in [(false, true), (true, false), (true, true)] {
            let (mut app, mut tree, mut router, mut state, root, owner, trace) =
                physical_response_fixture_with_policy(physical, AppContext::new(Theme::dark()));
            let mut text = FontManagerTextEngine::new();
            let mut fusion = InputFusion::new();
            let normal = crate::runtime::actions::ActionId(900);
            app.context.registry.binding_registry.add(Binding {
                pattern: InputPattern::from_key_modifiers(KeyCode::Character('ф'), modifiers),
                action_id: normal,
                layer: BindingLayer::App,
                priority: BindingPriority::Normal,
                tag: None,
            });
            app.context.registry.binding_registry.add(Binding {
                pattern: InputPattern::from_physical_key_modifiers(
                    PhysicalKeyCode::KeyA,
                    modifiers,
                )
                .unwrap(),
                action_id: crate::runtime::actions::ActionId(901),
                layer: BindingLayer::Runtime,
                priority: BindingPriority::Soft,
                tag: None,
            });
            fusion.register_shortcut(
                ShortcutScope::Global,
                KeyChord::physical(PhysicalKeyCode::KeyA, modifiers).unwrap(),
            );
            if captured {
                assert!(router.handle_engine_action(
                    &mut tree,
                    crate::runtime::actions::ActionId::ENTER_WIDGET,
                    Some(root),
                    &mut state,
                    &mut text,
                    None,
                ));
            }
            dispatch_physical_raw(
                &mut app,
                &mut tree,
                &mut router,
                &mut state,
                &mut fusion,
                &mut text,
                physical_raw_key(
                    KeyCode::Character('ф'),
                    PhysicalKeyCode::KeyA,
                    modifiers,
                    false,
                    None,
                ),
            );
            assert_eq!(
                app.context.registry.binding_registry.lookup_key(
                    KeyCode::Character('ф'),
                    PhysicalKeyCode::KeyA,
                    modifiers,
                ),
                Some(normal),
            );
            assert_eq!(trace.screen_shortcuts.get(), 1);
            assert_eq!(state.focus_manager.focused(), Some(owner));
            if captured && physical {
                assert_eq!(trace.screen_keys.get(), 0);
                assert_eq!(trace.pending_at_shortcut.get(), 0);
                assert!(trace.keys.borrow().is_empty());
                assert!(trace.responses.borrow().is_empty());
                assert_eq!(trace.interruptions.borrow().len(), 1);
                assert_eq!(trace.leaves.get(), 1);
                assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
            } else {
                assert_eq!(trace.screen_keys.get(), 1);
                assert!(trace.interruptions.borrow().is_empty());
                assert_eq!(trace.leaves.get(), 0);
                if captured {
                    assert_eq!(trace.keys.borrow().len(), 1);
                    let key = trace.keys.borrow()[0].clone();
                    assert_eq!(key.key_code, KeyCode::Character('ф'));
                    assert_eq!(key.physical_key, PhysicalKeyCode::KeyA);
                    assert_eq!(key.modifiers, modifiers);
                    assert_eq!(trace.pending_at_shortcut.get(), 1);
                    assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Capture);
                } else {
                    assert!(trace.keys.borrow().is_empty());
                    assert_eq!(trace.pending_at_shortcut.get(), 0);
                    assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
                }
            }
        }
    }

    #[test]
    fn physical_keyboard_keybind_editor_registered_global_does_not_commit() {
        use crate::core::event::{
            KeyboardAuthorityMode, KeyboardCaptureInterruptionReason, PhysicalBindingUnavailable,
            PhysicalKeyCode, ShortcutScope,
        };
        use crate::core::input_fusion::KeyChord;
        use crate::runtime::actions::Shortcut as RecordedShortcut;
        use crate::widgets::keybind_editor::{KeyRecordingUnavailable, KeybindEditor};
        let trace = Rc::new(PhysicalResponseTrace::default());
        let committed = Rc::clone(&trace);
        let unavailable = Rc::new(RefCell::new(Vec::new()));
        let unavailable_log = Rc::clone(&unavailable);
        let cancelled = Rc::new(Cell::new(0));
        let cancellation_log = Rc::clone(&cancelled);
        let original = RecordedShortcut::key_only(KeyCode::Character('p'));
        let editor = KeybindEditor::new()
            .with_value(Some(original))
            .with_physical_keys(true)
            .on_change(move |_| committed.committed.set(committed.committed.get() + 1))
            .on_unavailable(move |reason| unavailable_log.borrow_mut().push(reason))
            .on_cancel(move || cancellation_log.set(cancellation_log.get() + 1));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(editor), None, 0);
        let owner = tree.widget_id_for_node(root).unwrap();
        let mut app = AppRoot::new(AppContext::new(Theme::dark()), root);
        app.push_screen(Box::new(PhysicalResponseScreen {
            host: ScreenHost::new(),
            trace: Rc::clone(&trace),
        }));
        let mut router = EventRouter::new();
        let mut state = InteractionDomainState::new();
        let mut text = FontManagerTextEngine::new();
        let mut fusion = InputFusion::new();
        let modifiers = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        fusion.register_shortcut(
            ShortcutScope::Global,
            KeyChord::physical(PhysicalKeyCode::KeyA, modifiers).unwrap(),
        );
        router.request_focus_for_widget(&mut tree, owner, &mut state);
        assert!(router.handle_engine_action(
            &mut tree,
            crate::runtime::actions::ActionId::ENTER_WIDGET,
            Some(root),
            &mut state,
            &mut text,
            None,
        ));
        dispatch_physical_raw(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &mut fusion,
            &mut text,
            physical_raw_key(
                KeyCode::Character('ф'),
                PhysicalKeyCode::KeyA,
                modifiers,
                false,
                None,
            ),
        );
        assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert_eq!(state.focus_manager.focused(), Some(owner));
        assert_eq!(trace.committed.get(), 0);
        assert_eq!(trace.screen_keys.get(), 0);
        assert_eq!(trace.screen_shortcuts.get(), 1);
        assert_eq!(cancelled.get(), 1);
        assert_eq!(
            unavailable.borrow().as_slice(),
            &[KeyRecordingUnavailable::PhysicalBinding(
                PhysicalBindingUnavailable::Reserved(
                    KeyboardCaptureInterruptionReason::AppConsumed
                )
            )],
        );
        assert_eq!(
            tree.node(root)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<KeybindEditor>()
                .unwrap()
                .value(),
            Some(original),
        );
        assert!(router.handle_engine_action(
            &mut tree,
            crate::runtime::actions::ActionId::ENTER_WIDGET,
            Some(root),
            &mut state,
            &mut text,
            None,
        ));
        dispatch_physical_raw(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &mut fusion,
            &mut text,
            physical_raw_key(
                KeyCode::Character('й'),
                PhysicalKeyCode::KeyQ,
                Modifiers::default(),
                false,
                None,
            ),
        );
        assert_eq!(trace.committed.get(), 1);
        assert_eq!(cancelled.get(), 1);
        assert_eq!(trace.screen_shortcuts.get(), 1);
        assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert_eq!(
            tree.node(root)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<KeybindEditor>()
                .unwrap()
                .value(),
            Some(
                RecordedShortcut::from_physical_key_and_modifiers(
                    PhysicalKeyCode::KeyQ,
                    Modifiers::default(),
                )
                .unwrap()
            ),
        );
    }

    #[test]
    fn physical_keyboard_capture_settles_before_reserved_actions() {
        use crate::core::event::{
            KeyboardAuthorityMode, KeyboardCaptureInterruptionReason as Reason,
            KeyboardKeyReservation, PhysicalKeyCode,
        };
        let (mut app, mut tree, mut router, mut state, root, owner, trace) =
            physical_response_fixture();
        let mut text = FontManagerTextEngine::new();
        let mut fusion = InputFusion::new();
        let action_count = Rc::new(Cell::new(0));
        let count = Rc::clone(&action_count);
        let observed = Rc::clone(&trace);
        app.bind_shortcut(Shortcut::key(KeyCode::F9), move |_cx| {
            assert!(observed.pending.borrow().is_empty());
            assert_eq!(observed.leaves.get(), 1);
            assert_eq!(
                observed.interruptions.borrow().last().unwrap().reason,
                Reason::AppConsumed
            );
            count.set(count.get() + 1);
            true
        });
        assert!(router.handle_engine_action(
            &mut tree,
            crate::runtime::actions::ActionId::ENTER_WIDGET,
            Some(root),
            &mut state,
            &mut text,
            None,
        ));
        dispatch_physical_raw(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &mut fusion,
            &mut text,
            physical_raw_key(
                KeyCode::Character('a'),
                PhysicalKeyCode::KeyA,
                Modifiers::default(),
                false,
                None,
            ),
        );
        assert_eq!(trace.pending.borrow().len(), 1);
        dispatch_physical_raw(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &mut fusion,
            &mut text,
            physical_raw_key(
                KeyCode::F9,
                PhysicalKeyCode::F9,
                Modifiers::default(),
                false,
                None,
            ),
        );
        assert_eq!(action_count.get(), 1);
        assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert!(EventRouter::physical_keyboard_capture_owner(&tree, &state).is_none());
        assert_eq!(state.focus_manager.focused(), Some(owner));
        app.flush_pending_actions_all(&mut tree);
        assert_eq!(trace.committed.get(), 0);

        assert!(router.handle_engine_action(
            &mut tree,
            crate::runtime::actions::ActionId::ENTER_WIDGET,
            Some(root),
            &mut state,
            &mut text,
            None,
        ));
        dispatch_physical_raw(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &mut fusion,
            &mut text,
            physical_raw_key(
                KeyCode::Character('x'),
                PhysicalKeyCode::KeyX,
                Modifiers::default(),
                false,
                None,
            ),
        );
        let modifiers = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        let reservation = KeyboardKeyReservation::from_observed_key(
            KeyCode::Character('F'),
            modifiers,
            true,
            false,
        );
        let raw = physical_raw_key(
            KeyCode::Character('F'),
            PhysicalKeyCode::KeyJ,
            modifiers,
            false,
            reservation,
        );
        let mut events = Vec::new();
        fusion.process_raw_with_gesture_sessions(
            raw,
            crate::core::event::InteractionDomainId::PRIMARY,
            &mut state.gesture_registry,
            &tree,
            None,
            &mut events,
        );
        fusion.flush_with_gesture_sessions(&mut events);
        assert_eq!(events.len(), 1);
        let mut actuator_calls = 0;
        let mut actuator = |reservation| {
            assert_eq!(reservation, KeyboardKeyReservation::Fullscreen);
            assert!(trace.pending.borrow().is_empty());
            assert_eq!(trace.leaves.get(), 2);
            let interruptions = trace.interruptions.borrow();
            let interruption = interruptions.last().unwrap();
            assert_eq!(
                interruption.reason,
                Reason::Reserved(KeyboardKeyReservation::Fullscreen)
            );
            assert_eq!(
                interruption.key.as_ref().unwrap().physical_key,
                PhysicalKeyCode::KeyJ
            );
            actuator_calls += 1;
        };
        assert!(dispatch_session_input_to_app_root_with_reserved_action(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &events[0],
            &mut text,
            Some(&mut actuator),
        ));
        assert_eq!(actuator_calls, 1);
        assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert!(EventRouter::physical_keyboard_capture_owner(&tree, &state).is_none());
        assert_eq!(state.focus_manager.focused(), Some(owner));
        app.flush_pending_actions_all(&mut tree);
        assert_eq!(trace.committed.get(), 0);
    }

    #[test]
    fn physical_keyboard_capture_keeps_wrong_responses_and_settles_interruptions() {
        use crate::core::event::{
            KeyboardAuthorityMode, KeyboardCaptureInterruptionReason as Reason,
            KeyboardKeyReservation, PhysicalKeyCode,
        };
        let (mut app, mut tree, mut router, mut state, root, owner, trace) =
            physical_response_fixture();
        let mut fusion = InputFusion::new();
        let mut text = FontManagerTextEngine::new();
        assert!(router.handle_engine_action(
            &mut tree,
            crate::runtime::actions::ActionId::ENTER_WIDGET,
            Some(root),
            &mut state,
            &mut text,
            None
        ));
        let mods = Modifiers {
            ctrl: true,
            meta: false,
            alt: false,
            shift: true,
        };
        for (logical, physical, repeat) in [
            (KeyCode::Character('ф'), PhysicalKeyCode::KeyA, false),
            (KeyCode::Character('w'), PhysicalKeyCode::KeyW, false),
            (KeyCode::Character('w'), PhysicalKeyCode::KeyW, true),
            (KeyCode::Shift, PhysicalKeyCode::ShiftRight, false),
        ] {
            dispatch_physical_raw(
                &mut app,
                &mut tree,
                &mut router,
                &mut state,
                &mut fusion,
                &mut text,
                physical_raw_key(logical, physical, mods, repeat, None),
            );
        }
        assert_eq!(trace.responses.borrow().len(), 2);
        assert_eq!(
            trace.responses.borrow()[0].physical_key,
            PhysicalKeyCode::KeyA
        );
        assert_eq!(
            trace.responses.borrow()[0].key_code,
            KeyCode::Character('ф')
        );
        assert_eq!(trace.responses.borrow()[1].modifiers, mods);
        assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Capture);
        assert_eq!(state.focus_manager.focused(), Some(owner));
        assert_eq!(trace.screen_keys.get(), 0);
        app.flush_pending_actions_all(&mut tree);
        assert_eq!(trace.committed.get(), 2);

        for (logical, physical, reservation, reason) in [
            (
                KeyCode::Character('F'),
                PhysicalKeyCode::KeyF,
                Some(KeyboardKeyReservation::Fullscreen),
                Reason::Reserved(KeyboardKeyReservation::Fullscreen),
            ),
            (
                KeyCode::F12,
                PhysicalKeyCode::F12,
                None,
                Reason::AppConsumed,
            ),
            (
                KeyCode::Escape,
                PhysicalKeyCode::Escape,
                None,
                Reason::Escape,
            ),
        ] {
            if state.keyboard_mode != KeyboardAuthorityMode::Capture {
                assert!(router.handle_engine_action(
                    &mut tree,
                    crate::runtime::actions::ActionId::ENTER_WIDGET,
                    Some(root),
                    &mut state,
                    &mut text,
                    None
                ));
            }
            dispatch_physical_raw(
                &mut app,
                &mut tree,
                &mut router,
                &mut state,
                &mut fusion,
                &mut text,
                physical_raw_key(
                    KeyCode::Character('x'),
                    PhysicalKeyCode::KeyX,
                    Modifiers::default(),
                    false,
                    None,
                ),
            );
            assert_eq!(trace.pending.borrow().len(), 1);
            dispatch_physical_raw(
                &mut app,
                &mut tree,
                &mut router,
                &mut state,
                &mut fusion,
                &mut text,
                physical_raw_key(logical, physical, mods, false, reservation),
            );
            assert_eq!(trace.interruptions.borrow().last().unwrap().reason, reason);
            assert_eq!(
                trace
                    .interruptions
                    .borrow()
                    .last()
                    .unwrap()
                    .key
                    .as_ref()
                    .unwrap()
                    .physical_key,
                physical
            );
            assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
            assert_eq!(state.focus_manager.focused(), Some(owner));
            app.flush_pending_actions_all(&mut tree);
            assert_eq!(
                trace.committed.get(),
                2,
                "no interrupted pending response may commit"
            );
        }
        assert_eq!(trace.leaves.get(), 3);
        assert!(router.handle_engine_action(
            &mut tree,
            crate::runtime::actions::ActionId::ENTER_WIDGET,
            Some(root),
            &mut state,
            &mut text,
            None
        ));
        dispatch_physical_raw(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &mut fusion,
            &mut text,
            physical_raw_key(
                KeyCode::Character('a'),
                PhysicalKeyCode::KeyA,
                Modifiers::default(),
                false,
                None,
            ),
        );
        let mut domains = InteractionDomains::new();
        domains.register_window(WindowId::PRIMARY);
        *domains.resolve_window_mut(WindowId::PRIMARY).unwrap() = state;
        handle_window_focus_changed(
            &mut domains,
            &mut router,
            &mut tree,
            WindowId::PRIMARY,
            false,
            &mut text,
        );
        assert_eq!(
            trace.interruptions.borrow().last().unwrap().reason,
            Reason::FocusLost
        );
        app.flush_pending_actions_all(&mut tree);
        assert_eq!(trace.committed.get(), 2);
        assert_eq!(trace.leaves.get(), 4);
        let responses_before_return = trace.responses.borrow().len();
        handle_window_focus_changed(
            &mut domains,
            &mut router,
            &mut tree,
            WindowId::PRIMARY,
            true,
            &mut text,
        );
        let returned = domains.resolve_window_mut(WindowId::PRIMARY).unwrap();
        assert_eq!(returned.keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert!(EventRouter::physical_keyboard_capture_owner(&tree, returned).is_none());
        dispatch_physical_raw(
            &mut app,
            &mut tree,
            &mut router,
            returned,
            &mut fusion,
            &mut text,
            physical_raw_key(
                KeyCode::Character('ж'),
                PhysicalKeyCode::KeyZ,
                Modifiers::default(),
                false,
                None,
            ),
        );
        assert_eq!(returned.keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert!(EventRouter::physical_keyboard_capture_owner(&tree, returned).is_none());
        assert_eq!(trace.responses.borrow().len(), responses_before_return);
        assert!(trace.pending.borrow().is_empty());
        assert_eq!(trace.leaves.get(), 4);
    }

    #[test]
    fn physical_keyboard_capture_preserves_tab_and_logical_screen_defaults() {
        use crate::core::event::{KeyboardAuthorityMode, PhysicalKeyCode};
        let (mut app, mut tree, mut router, mut state, root, owner, trace) =
            physical_response_fixture();
        let activations = Rc::new(Cell::new(0));
        let next = tree.add_child(root, Box::new(ActivatingWidget::new(activations)), None, 1);
        let next_id = tree.widget_id_for_node(next).unwrap();
        let mut text = FontManagerTextEngine::new();
        let mut fusion = InputFusion::new();
        assert!(router.handle_engine_action(
            &mut tree,
            crate::runtime::actions::ActionId::ENTER_WIDGET,
            Some(root),
            &mut state,
            &mut text,
            None
        ));
        dispatch_physical_raw(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &mut fusion,
            &mut text,
            physical_raw_key(
                KeyCode::Tab,
                PhysicalKeyCode::Tab,
                Modifiers::default(),
                false,
                None,
            ),
        );
        assert_eq!(state.focus_manager.focused(), Some(next_id));
        assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert_eq!(trace.leaves.get(), 1);
        assert!(trace.responses.borrow().is_empty());
        assert_eq!(trace.interruptions.borrow().len(), 1);
        assert_eq!(
            trace.interruptions.borrow()[0].reason,
            crate::core::event::KeyboardCaptureInterruptionReason::Tab
        );
        assert_eq!(
            trace.interruptions.borrow()[0]
                .key
                .as_ref()
                .unwrap()
                .physical_key,
            PhysicalKeyCode::Tab
        );
        let count = Rc::new(Cell::new(0));
        app.push_screen(Box::new(CountingScreen::new(Rc::clone(&count))));
        dispatch_physical_raw(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &mut fusion,
            &mut text,
            physical_raw_key(
                KeyCode::Character('a'),
                PhysicalKeyCode::KeyA,
                Modifiers::default(),
                false,
                None,
            ),
        );
        assert_eq!(count.get(), 1);
        assert_ne!(state.focus_manager.focused(), Some(owner));
    }

    #[test]
    fn physical_keyboard_capture_selects_clipboard_key_or_text_once() {
        use crate::core::event::{
            KeyState, KeyboardAuthorityMode, KeyboardKeyReservation, PhysicalKeyCode,
        };
        let modifiers = Modifiers {
            ctrl: !cfg!(target_os = "macos"),
            meta: cfg!(target_os = "macos"),
            alt: false,
            shift: false,
        };
        for physical in [false, true] {
            let (mut app, mut tree, mut router, mut state, root, owner, trace) =
                physical_response_fixture_with_policy(physical, AppContext::new(Theme::dark()));
            let mut fusion = InputFusion::new();
            let mut text = FontManagerTextEngine::new();
            assert!(router.handle_engine_action(
                &mut tree,
                crate::runtime::actions::ActionId::ENTER_WIDGET,
                Some(root),
                &mut state,
                &mut text,
                None
            ));
            let time = Instant::now();
            dispatch_physical_raw(
                &mut app,
                &mut tree,
                &mut router,
                &mut state,
                &mut fusion,
                &mut text,
                RawInputEvent::Key {
                    window_id: WindowId::PRIMARY,
                    time,
                    key_code: KeyCode::Character('v'),
                    physical_key: PhysicalKeyCode::KeyV,
                    reservation: Some(KeyboardKeyReservation::Clipboard),
                    state: KeyState::Down,
                    repeat: false,
                    modifiers,
                },
            );
            dispatch_physical_raw(
                &mut app,
                &mut tree,
                &mut router,
                &mut state,
                &mut fusion,
                &mut text,
                RawInputEvent::TextInput {
                    window_id: WindowId::PRIMARY,
                    time,
                    text: "v".into(),
                    modifiers,
                },
            );
            assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Capture);
            assert_eq!(state.focus_manager.focused(), Some(owner));
            assert!(trace.interruptions.borrow().is_empty());
            assert_eq!(trace.screen_keys.get(), 0);
            if !physical {
                assert!(trace.keys.borrow().is_empty());
                assert!(trace.responses.borrow().is_empty());
                assert_eq!(&*trace.text.borrow(), &[String::from("v")]);
                app.flush_pending_actions_all(&mut tree);
                assert_eq!(trace.committed.get(), 0);
                continue;
            }
            assert_eq!(trace.responses.borrow().len(), 1);
            assert_eq!(
                trace.responses.borrow()[0].physical_key,
                PhysicalKeyCode::KeyV
            );
            assert_eq!(trace.responses.borrow()[0].modifiers, modifiers);
            assert!(trace.text.borrow().is_empty());
            dispatch_physical_raw(
                &mut app,
                &mut tree,
                &mut router,
                &mut state,
                &mut fusion,
                &mut text,
                physical_raw_key(
                    KeyCode::Character('v'),
                    PhysicalKeyCode::KeyV,
                    modifiers,
                    true,
                    Some(KeyboardKeyReservation::Clipboard),
                ),
            );
            dispatch_physical_raw(
                &mut app,
                &mut tree,
                &mut router,
                &mut state,
                &mut fusion,
                &mut text,
                RawInputEvent::Key {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    key_code: KeyCode::Character('v'),
                    physical_key: PhysicalKeyCode::KeyV,
                    reservation: Some(KeyboardKeyReservation::Clipboard),
                    state: KeyState::Up,
                    repeat: false,
                    modifiers,
                },
            );
            assert_eq!(trace.keys.borrow().len(), 3);
            assert!(trace.keys.borrow()[1].is_repeat);
            assert!(!trace.keys.borrow()[2].is_down);
            assert_eq!(trace.responses.borrow().len(), 1);
            app.flush_pending_actions_all(&mut tree);
            assert_eq!(trace.committed.get(), 1);
            assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Capture);

            let time = Instant::now();
            dispatch_physical_raw(
                &mut app,
                &mut tree,
                &mut router,
                &mut state,
                &mut fusion,
                &mut text,
                RawInputEvent::Key {
                    window_id: WindowId::PRIMARY,
                    time,
                    key_code: KeyCode::Character('v'),
                    physical_key: PhysicalKeyCode::KeyV,
                    reservation: Some(KeyboardKeyReservation::Clipboard),
                    state: KeyState::Down,
                    repeat: false,
                    modifiers,
                },
            );
            assert_eq!(trace.pending.borrow().len(), 1);
            assert!(router.handle_engine_action(
                &mut tree,
                crate::runtime::actions::ActionId::RELEASE_CAPTURE,
                Some(root),
                &mut state,
                &mut text,
                None
            ));
            dispatch_physical_raw(
                &mut app,
                &mut tree,
                &mut router,
                &mut state,
                &mut fusion,
                &mut text,
                RawInputEvent::TextInput {
                    window_id: WindowId::PRIMARY,
                    time,
                    text: "v".into(),
                    modifiers,
                },
            );
            assert!(trace.text.borrow().is_empty());
            assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
            app.flush_pending_actions_all(&mut tree);
            assert_eq!(trace.committed.get(), 1);
            assert_eq!(trace.leaves.get(), 1);
        }
    }

    #[test]
    fn physical_keyboard_capture_unmount_discards_pending_and_fresh_owner_works() {
        use crate::core::event::{KeyboardAuthorityMode, PhysicalKeyCode};
        let (mut app, mut tree, mut router, mut state, root, owner, trace) =
            physical_response_fixture();
        let mut fusion = InputFusion::new();
        let mut text = FontManagerTextEngine::new();
        assert!(router.handle_engine_action(
            &mut tree,
            crate::runtime::actions::ActionId::ENTER_WIDGET,
            Some(root),
            &mut state,
            &mut text,
            None
        ));
        dispatch_physical_raw(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &mut fusion,
            &mut text,
            physical_raw_key(
                KeyCode::Character('a'),
                PhysicalKeyCode::KeyA,
                Modifiers::default(),
                false,
                None,
            ),
        );
        assert_eq!(trace.pending.borrow().len(), 1);
        let old_node = tree.find_node_by_widget_id(owner).unwrap();
        tree.remove_node(old_node);
        router.on_widgets_destroyed(&[owner], &mut state);
        router.clear_focus(&mut tree, &mut state);
        assert!(tree.find_node_by_widget_id(owner).is_none());
        assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert_eq!(
            EventRouter::physical_keyboard_capture_owner(&tree, &state),
            None
        );
        assert_eq!(trace.unmounts.get(), 1);
        assert_eq!(trace.leaves.get(), 0, "no callback to a dead capture mount");
        assert!(trace.interruptions.borrow().is_empty());
        app.flush_pending_actions_all(&mut tree);
        assert_eq!(trace.committed.get(), 0);

        let new_node = tree.add_child(
            root,
            Box::new(PhysicalResponseWidget {
                id: WidgetInternalId::new(),
                trace: Rc::clone(&trace),
                active: false,
                physical: true,
            }),
            None,
            0,
        );
        let new_owner = tree.widget_id_for_node(new_node).unwrap();
        assert_eq!(new_node, old_node);
        assert_ne!(new_owner, owner);
        router.request_focus_for_widget(&mut tree, new_owner, &mut state);
        assert!(router.handle_engine_action(
            &mut tree,
            crate::runtime::actions::ActionId::ENTER_WIDGET,
            Some(root),
            &mut state,
            &mut text,
            None
        ));
        dispatch_physical_raw(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &mut fusion,
            &mut text,
            physical_raw_key(
                KeyCode::Character('b'),
                PhysicalKeyCode::KeyB,
                Modifiers::default(),
                false,
                None,
            ),
        );
        app.flush_pending_actions_all(&mut tree);
        assert_eq!(trace.committed.get(), 1);
        assert_eq!(state.focus_manager.focused(), Some(new_owner));
        assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Capture);
        assert_eq!(trace.unmounts.get(), 1);
        assert_eq!(trace.leaves.get(), 0);
    }

    fn test_app_root(base_count: Rc<Cell<u32>>) -> (AppRoot, WidgetTree) {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app_root = AppRoot::new(AppContext::new(Theme::dark()), root);
        app_root.push_screen(Box::new(CountingScreen::new(base_count)));
        app_root.open_modal(Box::new(PopupBoundaryScreen::new()));
        (app_root, tree)
    }

    fn make_enter_event() -> FusedInputEvent {
        FusedInputEvent::KeyDown {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            key_code: KeyCode::Enter,
            physical_key: crate::core::event::PhysicalKeyCode::Unknown,
            reservation: None,
            modifiers: empty_modifiers(),
            repeat: false,
        }
    }

    fn app_with_focused_base_activation(
        activations: Rc<Cell<u32>>,
    ) -> (AppRoot, WidgetTree, EventRouter, InteractionDomainState) {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let base_node = tree.add_child(root, Box::new(ActivatingWidget::new(activations)), None, 0);
        let base_widget_id = tree.widget_id_for_node(base_node).unwrap();
        let mut app_root = AppRoot::new(AppContext::new(Theme::dark()), root);
        let mut event_router = EventRouter::new();
        let mut domain_state = InteractionDomainState::new();

        event_router.request_focus_for_widget(&mut tree, base_widget_id, &mut domain_state);
        app_root.open_modal(Box::new(MountedModalScreen::new()));
        app_root.rebuild_active_view(&mut tree);

        (app_root, tree, event_router, domain_state)
    }

    pub(crate) struct RecordingInputScreen {
        pub(crate) host: ScreenHost,
        pub(crate) events: Rc<RefCell<Vec<FusedInputEvent>>>,
    }

    impl Screen for RecordingInputScreen {
        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            cx.mount_child(Box::new(ScreenHost::new()));
            &mut self.host
        }

        fn handle_input(&mut self, event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
            self.events.borrow_mut().push(event.clone());
            false
        }
    }

    fn qualified_escape_input(
        tree: &WidgetTree,
        state: &mut InteractionDomainState,
        modifiers: Modifiers,
        repeat: bool,
    ) -> crate::core::event::SessionQualifiedInput {
        let mut fusion = InputFusion::new();
        let mut events = Vec::new();
        fusion.process_raw_with_gesture_sessions(
            physical_raw_key(
                KeyCode::Escape,
                crate::core::event::PhysicalKeyCode::Escape,
                modifiers,
                repeat,
                None,
            ),
            crate::core::event::InteractionDomainId::PRIMARY,
            &mut state.gesture_registry,
            tree,
            None,
            &mut events,
        );
        fusion.flush_with_gesture_sessions(&mut events);
        assert_eq!(events.len(), 1);
        events.pop().unwrap()
    }

    #[test]
    fn root_escape_delivers_original_screen_input_once() {
        let events = Rc::new(RefCell::new(Vec::new()));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(Theme::dark()), root);
        app.push_screen(Box::new(RecordingInputScreen {
            host: ScreenHost::new(),
            events: Rc::clone(&events),
        }));
        let mut router = EventRouter::new();
        let mut state = InteractionDomainState::new();
        let mut text = FontManagerTextEngine::new();
        let modifiers = Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::default()
        };

        for (index, repeat) in [false, true].into_iter().enumerate() {
            let input = qualified_escape_input(&tree, &mut state, modifiers, repeat);
            let original_time = match input.event() {
                FusedInputEvent::KeyDown { time, .. } => *time,
                _ => panic!("Escape must normalize to KeyDown"),
            };
            assert!(dispatch_session_input_to_app_root(
                &mut app,
                &mut tree,
                &mut router,
                &mut state,
                &input,
                &mut text,
            ));
            let recorded = events.borrow();
            assert_eq!(recorded.len(), index + 1);
            match &recorded[index] {
                FusedInputEvent::KeyDown {
                    window_id,
                    time,
                    key_code,
                    physical_key,
                    reservation,
                    modifiers: delivered_modifiers,
                    repeat: delivered_repeat,
                } => {
                    assert_eq!(*window_id, WindowId::PRIMARY);
                    assert_eq!(*time, original_time);
                    assert_eq!(*key_code, KeyCode::Escape);
                    assert_eq!(*physical_key, crate::core::event::PhysicalKeyCode::Escape);
                    assert_eq!(*reservation, None);
                    assert_eq!(*delivered_modifiers, modifiers);
                    assert_eq!(*delivered_repeat, repeat);
                }
                _ => panic!("Screen must receive the original Escape KeyDown"),
            }
            assert_eq!(state.swallow_text_at, Some(original_time));
            assert!(state.focus_manager.focused().is_none());
            assert!(!app.context.exit_requested());
        }
    }

    #[test]
    fn logical_capture_escape_releases_before_screen_and_global_shortcut() {
        use crate::core::event::KeyboardAuthorityMode;
        use crate::prelude::TextField;

        let events = Rc::new(RefCell::new(Vec::new()));
        let global_count = Rc::new(Cell::new(0));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let field_node = tree.add_child(
            root,
            Box::new(TextField::new().with_text("current edited text")),
            None,
            0,
        );
        let field_id = tree.widget_id_for_node(field_node).unwrap();
        let mut app = AppRoot::new(AppContext::new(Theme::dark()), root);
        app.push_screen(Box::new(RecordingInputScreen {
            host: ScreenHost::new(),
            events: Rc::clone(&events),
        }));
        let handled = Rc::clone(&global_count);
        app.bind_shortcut(Shortcut::key(KeyCode::Escape), move |_cx| {
            handled.set(handled.get() + 1);
            true
        });
        let mut router = EventRouter::new();
        let mut state = InteractionDomainState::new();
        let mut text = FontManagerTextEngine::new();
        router.request_focus_for_widget(&mut tree, field_id, &mut state);
        assert!(router.handle_engine_action(
            &mut tree,
            crate::runtime::actions::ActionId::ENTER_WIDGET,
            Some(root),
            &mut state,
            &mut text,
            None,
        ));
        assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Capture);

        let input = qualified_escape_input(&tree, &mut state, Modifiers::default(), false);
        assert!(dispatch_session_input_to_app_root(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &input,
            &mut text,
        ));
        assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert_eq!(state.focus_manager.focused(), Some(field_id));
        assert!(events.borrow().is_empty());
        assert_eq!(global_count.get(), 0);
        assert_eq!(
            tree.node(field_node)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<TextField>()
                .unwrap()
                .text(),
            "current edited text",
        );

        let input = qualified_escape_input(&tree, &mut state, Modifiers::default(), false);
        assert!(dispatch_session_input_to_app_root(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &input,
            &mut text,
        ));
        assert_eq!(events.borrow().len(), 1);
        assert_eq!(global_count.get(), 1);
        assert_eq!(state.focus_manager.focused(), Some(field_id));
    }

    #[test]
    fn structural_scope_escape_is_consumed_before_screen_input() {
        let count = Rc::new(Cell::new(0));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let scope = tree.add_child(root, Box::new(ScopeModalRoot::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(Theme::dark()), root);
        app.push_screen(Box::new(CountingScreen::new(Rc::clone(&count))));
        let mut router = EventRouter::new();
        let mut state = InteractionDomainState::new();
        let mut text = FontManagerTextEngine::new();
        router.push_focus_scope(scope, &mut state);
        assert_eq!(state.focus_manager.active_scope(), Some(scope));

        let input = qualified_escape_input(&tree, &mut state, Modifiers::default(), false);
        assert!(dispatch_session_input_to_app_root(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &input,
            &mut text,
        ));
        assert_eq!(state.focus_manager.scope_depth(), 0);
        assert_eq!(count.get(), 0);
    }

    #[test]
    fn synchronized_modal_escape_dismisses_without_base_screen_delivery() {
        let events = Rc::new(RefCell::new(Vec::new()));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(Theme::dark()), root);
        app.push_screen(Box::new(RecordingInputScreen {
            host: ScreenHost::new(),
            events: Rc::clone(&events),
        }));
        app.open_modal(Box::new(FocusableModalScreen::new(Rc::new(Cell::new(0)))));
        app.rebuild_active_view(&mut tree);
        let mut router = EventRouter::new();
        let mut state = InteractionDomainState::new();
        let mut text = FontManagerTextEngine::new();
        router.sync_focus_scopes(&mut tree, &app.modal_mounted_nodes(), &mut state);
        router.ensure_focus_within_active_scope(&mut tree, &mut state);
        let modal_root = app.active_modal_input_root_node().unwrap();
        assert_eq!(state.focus_manager.active_scope(), Some(modal_root));
        assert!(tree.is_descendant_of_node(state.focus_manager.focused().unwrap(), modal_root));

        let input = qualified_escape_input(&tree, &mut state, Modifiers::default(), false);
        assert!(dispatch_session_input_to_app_root(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &input,
            &mut text,
        ));
        assert!(app.modals.is_empty());
        assert!(app.overlay_root.is_empty());
        assert!(events.borrow().is_empty());
        app.rebuild_active_view(&mut tree);
        router.sync_focus_scopes(&mut tree, &app.modal_mounted_nodes(), &mut state);
        assert_eq!(state.focus_manager.scope_depth(), 0);
    }

    #[test]
    fn modal_escape_preserves_parent_focus_before_dismissal() {
        let activations = Rc::new(Cell::new(0));
        let (mut app, mut tree, mut router, mut state) =
            app_with_focused_base_activation(Rc::clone(&activations));
        let parent_focus = state.focus_manager.focused();
        assert!(parent_focus.is_some());
        let mut text = FontManagerTextEngine::new();
        let input = qualified_escape_input(&tree, &mut state, Modifiers::default(), false);

        assert!(dispatch_session_input_to_app_root(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &input,
            &mut text,
        ));
        assert!(app.modals.is_empty());
        assert!(app.overlay_root.is_empty());
        assert_eq!(state.focus_manager.focused(), parent_focus);
        assert_eq!(activations.get(), 0);
    }

    #[test]
    fn overlay_escape_dismisses_before_base_screen_input() {
        let base_count = Rc::new(Cell::new(0));
        let (mut app_root, mut tree) = test_app_root(Rc::clone(&base_count));
        let event = FusedInputEvent::KeyDown {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            key_code: KeyCode::Escape,
            physical_key: crate::core::event::PhysicalKeyCode::Unknown,
            reservation: None,
            modifiers: empty_modifiers(),
            repeat: false,
        };

        assert!(app_root.handle_fused_input_modal_first(&event, &mut tree));
        assert_eq!(base_count.get(), 0);
        assert!(app_root.modals.is_empty());
        assert!(app_root.overlay_root.is_empty());
    }

    #[test]
    fn overlay_outside_pointer_down_dismisses_without_clickthrough() {
        let base_count = Rc::new(Cell::new(0));
        let (mut app_root, mut tree) = test_app_root(Rc::clone(&base_count));
        let event = FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos: Point::new(100.0, 100.0),
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            click_count: 1,
        };

        assert!(app_root.handle_fused_input_modal_first(&event, &mut tree));
        assert_eq!(base_count.get(), 0);
        assert!(app_root.modals.is_empty());
        assert!(app_root.overlay_root.is_empty());
    }

    #[test]
    fn overlay_inside_pointer_down_bypasses_base_screen() {
        let base_count = Rc::new(Cell::new(0));
        let (mut app_root, mut tree) = test_app_root(Rc::clone(&base_count));
        let event = FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos: Point::new(10.0, 10.0),
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            click_count: 1,
        };

        assert!(!app_root.handle_fused_input_modal_first(&event, &mut tree));
        assert_eq!(base_count.get(), 0);
        assert_eq!(app_root.modals.len(), 1);
        assert_eq!(app_root.overlay_root.len(), 1);
    }

    #[test]
    fn modal_boundary_clears_base_focus_before_keyboard_dispatch() {
        let activations = Rc::new(Cell::new(0));
        let (mut app_root, mut tree, mut event_router, mut domain_state) =
            app_with_focused_base_activation(Rc::clone(&activations));
        let event = make_enter_event();

        assert!(!app_root.handle_fused_input_modal_first(&event, &mut tree));
        let input_root = app_root.active_input_root_node();
        assert_ne!(input_root, app_root.active_root_node());
        event_router.enforce_modal_input_boundary(&mut tree, input_root, &mut domain_state);

        let mut text_engine = FontManagerTextEngine::new();
        let handled = dispatch_engine_action(
            &event,
            &mut app_root.context.registry.binding_registry,
            &mut event_router,
            &mut tree,
            input_root,
            &mut domain_state,
            &mut text_engine,
            None,
        );

        assert!(!handled);
        assert_eq!(activations.get(), 0);
        assert!(domain_state.focus_manager.focused().is_none());
    }

    #[test]
    fn modal_tab_entry_does_not_restore_base_last_focus() {
        let activations = Rc::new(Cell::new(0));
        let (app_root, mut tree, mut event_router, mut domain_state) =
            app_with_focused_base_activation(activations);
        let input_root = app_root.active_input_root_node();

        event_router.enforce_modal_input_boundary(&mut tree, input_root, &mut domain_state);
        assert!(domain_state.focus_manager.focused().is_none());

        let handled =
            event_router.handle_tab_navigation(&mut tree, input_root, false, &mut domain_state);

        assert!(!handled);
        assert!(domain_state.focus_manager.focused().is_none());
    }

    #[test]
    fn modal_scope_entry_moves_focus_inside_modal_scope() {
        let base_activations = Rc::new(Cell::new(0));
        let modal_activations = Rc::new(Cell::new(0));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let base_node = tree.add_child(
            root,
            Box::new(ActivatingWidget::new(Rc::clone(&base_activations))),
            None,
            0,
        );
        let base_widget_id = tree.widget_id_for_node(base_node).unwrap();
        let mut app_root = AppRoot::new(AppContext::new(Theme::dark()), root);
        let mut event_router = EventRouter::new();
        let mut domain_state = InteractionDomainState::new();

        event_router.request_focus_for_widget(&mut tree, base_widget_id, &mut domain_state);
        app_root.open_modal(Box::new(FocusableModalScreen::new(Rc::clone(
            &modal_activations,
        ))));
        app_root.rebuild_active_view(&mut tree);

        let modal_nodes = app_root.modal_mounted_nodes();
        event_router.sync_focus_scopes(&mut tree, &modal_nodes, &mut domain_state);
        event_router.ensure_focus_within_active_scope(&mut tree, &mut domain_state);

        let modal_root = app_root.active_modal_input_root_node().unwrap();
        let focused = domain_state.focus_manager.focused().unwrap();
        assert!(tree.is_descendant_of_node(focused, modal_root));
        assert_ne!(focused, base_widget_id);
    }

    #[test]
    fn showcase_ordered_deferred_focus_cancels_old_capture_before_reentering_new_capture() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let viewport_probe = Rc::new(LifecycleProbe::default());
        let control_probe = Rc::new(LifecycleProbe::default());
        let viewport_node = tree.add_child(
            root,
            Box::new(LifecycleProbeWidget::new(
                Rc::clone(&viewport_probe),
                true,
                true,
            )),
            None,
            0,
        );
        let control_node = tree.add_child(
            root,
            Box::new(LifecycleProbeWidget::new(
                Rc::clone(&control_probe),
                false,
                false,
            )),
            None,
            1,
        );
        let viewport_id = tree.widget_id_for_node(viewport_node).unwrap();
        let mut event_router = EventRouter::new();
        let mut domain_state = InteractionDomainState::new();
        let mut text_engine = FontManagerTextEngine::new();

        event_router.request_focus_for_widget(&mut tree, viewport_id, &mut domain_state);
        event_router.enter_capture_for_widget(
            &mut tree,
            viewport_id,
            viewport_node,
            &mut domain_state,
        );
        domain_state
            .pointer_capture_manager
            .request_capture(PointerId::MOUSE, viewport_id)
            .unwrap();
        domain_state
            .pointer_capture
            .capture(viewport_id, PointerButton::Primary);

        tree.defer_focus_sequence([control_node, viewport_node]);
        apply_deferred_focus_requests(
            &mut tree,
            &mut event_router,
            &mut domain_state,
            &mut text_engine,
        );

        assert_eq!(viewport_probe.capture_leaves.get(), 1);
        assert_eq!(viewport_probe.blurs.get(), 1);
        assert_eq!(viewport_probe.capture_enters.get(), 2);
        assert_eq!(control_probe.blurs.get(), 1);
        assert_eq!(domain_state.focus_manager.focused(), Some(viewport_id));
        assert_eq!(
            domain_state.keyboard_mode,
            crate::core::event::KeyboardAuthorityMode::Capture
        );
        assert!(
            domain_state
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE)
                .is_none(),
            "the old interaction must release pointer capture before the new mode enters capture"
        );
        assert_eq!(
            event_router.take_requested_cursor(),
            Some(CursorIcon::Default)
        );
    }

    fn touch_contact_button_fixture() -> (
        AppRoot,
        WidgetTree,
        NodeId,
        FontManagerTextEngine,
        Rc<Cell<u32>>,
    ) {
        let activations = Rc::new(Cell::new(0));
        let callback = Rc::clone(&activations);
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(
                crate::widgets::button::Button::with_text("Tap").on_click(move || {
                    callback.set(callback.get() + 1);
                }),
            ),
            None,
            0,
        );
        let theme = Theme::dark();
        let mut text = FontManagerTextEngine::new();
        RetainedSceneTestHarness::new().frame(
            &mut tree,
            root,
            Constraints::loose(Size::new(200.0, 100.0)),
            &theme,
            &mut text,
            &crate::core::icon::IconRegistry::new(&[]),
        );
        (
            AppRoot::new(AppContext::new(theme), root),
            tree,
            root,
            text,
            activations,
        )
    }

    fn queue_touch_contact(
        fusion: &mut InputFusion,
        state: &mut InteractionDomainState,
        tree: &WidgetTree,
        pending: &mut Vec<crate::core::event::SessionQualifiedInput>,
        contact_id: u64,
        phase: crate::core::event::TouchPhase,
    ) {
        fusion.process_raw_with_gesture_sessions(
            RawInputEvent::Touch {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                contact_id,
                phase,
                pos: Point::new(10.0, 10.0),
            },
            crate::core::event::InteractionDomainId::PRIMARY,
            &mut state.gesture_registry,
            tree,
            None,
            pending,
        );
    }

    #[test]
    fn touch_contact_cancel_bypasses_screen_and_modal_consumption() {
        use crate::core::event::TouchPhase;
        let (mut app, mut tree, root, mut text, activations) = touch_contact_button_fixture();
        let mut router = EventRouter::new();
        let mut state = InteractionDomainState::new();
        let mut fusion = InputFusion::new();
        let mut pending = Vec::new();
        queue_touch_contact(
            &mut fusion,
            &mut state,
            &tree,
            &mut pending,
            1,
            TouchPhase::Started,
        );
        let down = pending.pop().unwrap();
        let identity = touch_contact_identity(down.event()).unwrap();
        router.route_session_input_event(
            &mut tree,
            down,
            Some(root),
            &mut text,
            None,
            &mut state,
            &mut app.context.registry.binding_registry,
        );
        assert!(state.pointer_capture_manager.is_captured(identity.1));
        let base_count = Rc::new(Cell::new(0));
        let modal_count = Rc::new(Cell::new(0));
        app.push_screen(Box::new(CountingScreen::new(Rc::clone(&base_count))));
        app.open_modal(Box::new(CountingScreen::new(Rc::clone(&modal_count))));
        app.modal_dismiss_touch_sequences.insert(identity);
        queue_touch_contact(
            &mut fusion,
            &mut state,
            &tree,
            &mut pending,
            1,
            TouchPhase::Cancelled,
        );
        let cancel = pending.pop().unwrap();
        assert!(dispatch_session_input_to_app_root(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &cancel,
            &mut text,
        ));
        assert!(!state.pointer_capture_manager.is_captured(identity.1));
        assert!(!state.gesture_registry.has_session(identity.1));
        assert!(!app.modal_dismiss_touch_sequences.contains(&identity));
        assert!(cancel.is_replayed());
        assert_eq!(base_count.get(), 0);
        assert_eq!(modal_count.get(), 0);
        assert_eq!(activations.get(), 0);
    }

    #[test]
    fn touch_contact_outside_dismiss_shields_only_its_contact_until_terminal() {
        for cancelled in [false, true] {
            let base_count = Rc::new(Cell::new(0));
            let (mut app, mut tree) = test_app_root(Rc::clone(&base_count));
            let down = FusedInputEvent::TouchDown {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pointer_id: PointerId(7),
                pos: Point::new(100.0, 100.0),
                button: PointerButton::Primary,
                click_count: 1,
            };
            assert!(app.handle_fused_input_modal_first(&down, &mut tree));
            assert!(app.modals.is_empty());
            let other = FusedInputEvent::TouchDown {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pointer_id: PointerId(8),
                pos: Point::new(10.0, 10.0),
                button: PointerButton::Primary,
                click_count: 1,
            };
            assert!(app.handle_fused_input_modal_first(&other, &mut tree));
            assert_eq!(base_count.get(), 1);
            let moved = FusedInputEvent::TouchMove {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pointer_id: PointerId(7),
                pos: Point::new(10.0, 10.0),
                delta: (-90.0, -90.0),
                buttons: crate::core::event::PointerButtonsState::new(),
            };
            assert!(app.handle_fused_input_modal_first(&moved, &mut tree));
            let terminal = if cancelled {
                FusedInputEvent::TouchCancel {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    pointer_id: PointerId(7),
                    pos: Point::new(10.0, 10.0),
                }
            } else {
                FusedInputEvent::TouchUp {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    pointer_id: PointerId(7),
                    pos: Point::new(10.0, 10.0),
                    button: PointerButton::Primary,
                }
            };
            assert!(app.handle_fused_input_modal_first(&terminal, &mut tree));
            assert_eq!(base_count.get(), 1);
            assert!(app.modal_dismiss_touch_sequences.is_empty());
            assert!(!app.modal_dismiss_pointer_sequence_active);
        }
    }

    #[test]
    fn touch_contact_suspend_settles_live_queued_and_deferred_input() {
        use crate::core::event::{SessionQualifiedInput, TouchPhase};
        let (mut app, mut tree, root, mut text, activations) = touch_contact_button_fixture();
        let mut router = EventRouter::new();
        let mut state = InteractionDomainState::new();
        let mut fusion = InputFusion::new();
        let mut pending = Vec::new();
        queue_touch_contact(
            &mut fusion,
            &mut state,
            &tree,
            &mut pending,
            1,
            TouchPhase::Started,
        );
        let down = pending.pop().unwrap();
        let identity = touch_contact_identity(down.event()).unwrap();
        router.route_session_input_event(
            &mut tree,
            down,
            Some(root),
            &mut text,
            None,
            &mut state,
            &mut app.context.registry.binding_registry,
        );
        assert!(state.pointer_capture_manager.is_captured(identity.1));
        queue_touch_contact(
            &mut fusion,
            &mut state,
            &tree,
            &mut pending,
            2,
            TouchPhase::Started,
        );
        let queued_down = pending.last().unwrap().clone();
        queue_touch_contact(
            &mut fusion,
            &mut state,
            &tree,
            &mut pending,
            2,
            TouchPhase::Ended,
        );
        queue_touch_contact(
            &mut fusion,
            &mut state,
            &tree,
            &mut pending,
            3,
            TouchPhase::Started,
        );
        let other_window = WindowId(2);
        pending.push(SessionQualifiedInput::unqualified(
            FusedInputEvent::TouchDown {
                window_id: other_window,
                time: Instant::now(),
                pointer_id: PointerId(99),
                pos: Point::new(10.0, 10.0),
                button: PointerButton::Primary,
                click_count: 1,
            },
        ));
        fusion.process_raw_with_gesture_sessions(
            RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                device: PointerDevice::Mouse,
                position: Point::new(7.0, 9.0),
                delta: (7.0, 9.0),
            },
            crate::core::event::InteractionDomainId::PRIMARY,
            &mut state.gesture_registry,
            &tree,
            None,
            &mut pending,
        );
        let raw_touch = |window_id| RawInputEvent::Touch {
            window_id,
            time: Instant::now(),
            contact_id: 88,
            phase: TouchPhase::Started,
            pos: Point::new(10.0, 10.0),
        };
        let mut deferred = VecDeque::from([
            DeferredAppInput::Raw(raw_touch(WindowId::PRIMARY)),
            DeferredAppInput::Raw(raw_touch(other_window)),
        ]);
        app.modal_dismiss_touch_sequences.insert(identity);
        app.modal_dismiss_touch_sequences
            .insert((other_window, PointerId(99)));
        cancel_window_touch_input(
            &mut app,
            &mut tree,
            &mut router,
            &mut state,
            &mut fusion,
            WindowId::PRIMARY,
            &mut pending,
            &mut deferred,
        );
        assert!(!state.pointer_capture_manager.is_captured(identity.1));
        assert!(state.gesture_registry.active_pointers().is_empty());
        assert!(queued_down.is_replayed());
        assert_eq!(pending.len(), 2);
        assert!(pending.iter().any(|input| matches!(input.event(), FusedInputEvent::PointerMove { pos, .. } if *pos == Point::new(7.0, 9.0))));
        assert!(
            pending
                .iter()
                .any(|input| touch_contact_identity(input.event())
                    == Some((other_window, PointerId(99))))
        );
        assert_eq!(deferred.len(), 1);
        assert!(matches!(&deferred[0],
            DeferredAppInput::Raw(raw) if raw.window_id() == other_window));
        assert_eq!(app.modal_dismiss_touch_sequences.len(), 1);
        assert!(
            app.modal_dismiss_touch_sequences
                .contains(&(other_window, PointerId(99)))
        );
        let mut late = Vec::new();
        queue_touch_contact(
            &mut fusion,
            &mut state,
            &tree,
            &mut late,
            1,
            TouchPhase::Ended,
        );
        assert!(late.is_empty());
        assert_eq!(activations.get(), 0);
    }

    #[test]
    fn outside_dismiss_consumes_followup_pointer_up_after_modal_closes() {
        let base_count = Rc::new(Cell::new(0));
        let (mut app_root, mut tree) = test_app_root(Rc::clone(&base_count));
        let down = FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos: Point::new(100.0, 100.0),
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            click_count: 1,
        };
        let up = FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos: Point::new(100.0, 100.0),
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
        };

        assert!(app_root.handle_fused_input_modal_first(&down, &mut tree));
        assert!(app_root.modals.is_empty());
        assert!(app_root.overlay_root.is_empty());
        assert!(app_root.handle_fused_input_modal_first(&up, &mut tree));
        assert_eq!(base_count.get(), 0);
    }
}

#[cfg(test)]
mod app_signal_tests {
    use super::*;
    use crate::core::event::WindowId;
    use crate::core::lifecycle::LifecycleRegistry;
    use crate::core::signal_bus::{SignalEnvelope, SignalPayload};
    use crate::core::widget::Widget;
    use std::cell::Cell;
    use std::rc::Rc;

    struct SignalScreen {
        handled_count: Rc<Cell<u32>>,
        host: ScreenHost,
    }

    impl SignalScreen {
        fn new(handled_count: Rc<Cell<u32>>) -> Self {
            Self {
                handled_count,
                host: ScreenHost::new(),
            }
        }
    }

    impl Screen for SignalScreen {
        fn build<'a>(&'a mut self, _cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            &mut self.host
        }

        fn handle_signal(
            &mut self,
            signal: &crate::core::signal_bus::SignalEnvelope,
            _cx: &mut ScreenContext<'_>,
        ) -> bool {
            if signal.payload == SignalPayload::SettingsChanged {
                self.handled_count.set(self.handled_count.get() + 1);
                return true;
            }
            false
        }
    }

    #[test]
    fn app_context_signal_bus_delivers_for_alive_primary_window() {
        let mut context = AppContext::new(Theme::dark());
        let mut lifecycle = LifecycleRegistry::new();
        assert!(lifecycle.register_window(WindowId::PRIMARY));
        assert!(lifecycle.activate_window(WindowId::PRIMARY));

        context.signal_bus.enqueue(SignalEnvelope::system_to_window(
            WindowId::PRIMARY,
            SignalPayload::SettingsChanged,
        ));

        let mut delivered = Vec::new();
        deliver_signals(&mut context.signal_bus, &lifecycle, |envelope| {
            delivered.push(envelope.payload);
        });

        assert_eq!(delivered, vec![SignalPayload::SettingsChanged]);
        assert!(context.signal_bus.is_empty());
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "INV-XWIN-003")]
    fn inv_xwin_003_signal_delivery_forbidden_inside_frame_critical_section() {
        let mut context = AppContext::new(Theme::dark());
        let mut lifecycle = LifecycleRegistry::new();
        assert!(lifecycle.register_window(WindowId::PRIMARY));
        assert!(lifecycle.activate_window(WindowId::PRIMARY));
        context.signal_bus.enqueue(SignalEnvelope::system_to_window(
            WindowId::PRIMARY,
            SignalPayload::SettingsChanged,
        ));

        let _frame_critical_section = FrameCriticalSectionGuard::enter();
        deliver_signals(&mut context.signal_bus, &lifecycle, |_| {});
    }

    #[test]
    fn app_root_delivers_signal_to_base_screen() {
        let handled_count = Rc::new(Cell::new(0));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app_root = AppRoot::new(AppContext::new(Theme::dark()), root);
        app_root.push_screen(Box::new(SignalScreen::new(Rc::clone(&handled_count))));

        let signal =
            SignalEnvelope::system_to_window(WindowId::PRIMARY, SignalPayload::SettingsChanged);

        assert!(app_root.deliver_signal_modal_first(&signal, &mut tree));
        assert_eq!(handled_count.get(), 1);
    }
}

// ============================================================================
// SPEC-HAL-018 Stage 16: App Facade for Simplified Example Setup
// ============================================================================

/// SPEC-HAL-018 Stage 16: Configuration for the App facade.
///
/// Allows customizing window title, windowed size, startup fullscreen, and theme.
pub struct AppConfig {
    /// Application input policy; keyboard navigation and Capture remain the default.
    pub ui_interaction_policy: crate::core::event::UiInteractionPolicy,
    developer_shortcuts_enabled: bool,
    /// App-local logical UI scale, independent of the OS device pixel ratio.
    pub ui_scale: UiScale,
    /// Immutable application faces admitted before the first Screen is measured.
    pub font_assets: Vec<crate::platform::font_manager::FontAsset>,
    /// Window title
    pub title: String,
    /// Requested windowed width in logical pixels
    pub width: f32,
    /// Requested windowed height in logical pixels
    pub height: f32,
    /// Request native fullscreen at initial window creation; default is windowed.
    pub fullscreen: bool,
    /// Theme for widget rendering
    pub theme: Theme,
    #[cfg(target_os = "ios")]
    ios_window_binding: Option<fn(&winit::window::Window)>,
    frame_realization_observer: Option<AppFrameObserver>,
    flat_viewport3d_transfer_capacity: Option<std::num::NonZeroUsize>,
    #[cfg(all(target_os = "macos", debug_assertions))]
    relative_pointer_engine_conformance:
        Option<crate::platform::relative_pointer_macos_conformance::EngineRecorder>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            title: "Halcyon App".to_string(),
            ui_interaction_policy: crate::core::event::UiInteractionPolicy::default(),
            developer_shortcuts_enabled: true,
            ui_scale: UiScale::ONE,
            font_assets: Vec::new(),
            width: 800.0,
            height: 600.0,
            fullscreen: false,
            theme: Theme::default(),
            #[cfg(target_os = "ios")]
            ios_window_binding: None,
            frame_realization_observer: None,
            flat_viewport3d_transfer_capacity: None,
            #[cfg(all(target_os = "macos", debug_assertions))]
            relative_pointer_engine_conformance: None,
        }
    }
}

impl AppConfig {
    pub(crate) fn interaction_domains(&self) -> InteractionDomains {
        InteractionDomains::with_ui_interaction_policy(self.ui_interaction_policy)
    }

    /// Enable the HAL-354 G1 flat viewport transfer with an explicit finite
    /// application-wide reservation bound. Default configuration admits no links.
    /// Allocation failure remains a typed admission error at AppContext.
    pub fn with_flat_viewport3d_transfer_capacity(
        mut self,
        capacity: std::num::NonZeroUsize,
    ) -> Self {
        self.flat_viewport3d_transfer_capacity = Some(capacity);
        self
    }

    pub fn with_ui_interaction_policy(
        mut self,
        policy: crate::core::event::UiInteractionPolicy,
    ) -> Self {
        self.ui_interaction_policy = policy;
        self
    }

    /// Set whether F9 exports a blueprint snapshot and F12 toggles widget outlines.
    /// Both developer shortcuts are enabled by default.
    /// When disabled, those keys follow the app's ordinary input routing.
    pub fn with_developer_shortcuts_enabled(mut self, enabled: bool) -> Self {
        self.developer_shortcuts_enabled = enabled;
        self
    }

    pub fn with_ui_scale(mut self, scale: UiScale) -> Self {
        self.ui_scale = scale;
        self
    }

    pub fn with_font_assets(
        mut self,
        assets: Vec<crate::platform::font_manager::FontAsset>,
    ) -> Self {
        self.font_assets = assets;
        self
    }

    #[cfg(all(target_os = "macos", debug_assertions))]
    pub(crate) fn with_relative_pointer_engine_conformance(
        mut self,
        recorder: crate::platform::relative_pointer_macos_conformance::EngineRecorder,
    ) -> Self {
        self.relative_pointer_engine_conformance = Some(recorder);
        self
    }

    /// Create a new AppConfig with a title
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Default::default()
        }
    }

    /// Set the requested windowed size in logical pixels.
    pub fn with_size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Request native fullscreen once at startup, preserving the windowed size.
    pub fn with_fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = fullscreen;
        self
    }

    /// Set theme
    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    /// Bind the created primary window to the application's UIKit scene host.
    /// The callback configures native transport only, before UIApplicationMain.
    #[cfg(target_os = "ios")]
    pub fn with_ios_window_binding(mut self, binding: fn(&winit::window::Window)) -> Self {
        self.ios_window_binding = Some(binding);
        self
    }

    /// Observe immutable results of canonical App attempts, retaining only the
    /// latest snapshot. Does not create an event queue or request frames.
    pub fn with_frame_realization_observer(mut self) -> (Self, AppFrameObserver) {
        let observer = AppFrameObserver::new();
        self.frame_realization_observer = Some(observer.clone());
        (self, observer)
    }
}

fn startup_viewport_rect(physical_size: winit::dpi::PhysicalSize<u32>, scale_factor: f32) -> RectF {
    crate::utils::coords::checked_logical_viewport(
        physical_size.width,
        physical_size.height,
        scale_factor,
    )
    .expect("initial App viewport cannot represent its UI scale")
}

#[cfg(test)]
mod startup_fullscreen_tests {
    use super::{
        AppConfig, AppContext, AppRoot, RectF, Screen, ScreenEntry, ScreenFrameContext, Theme,
        WidgetTree, startup_viewport_rect,
    };
    use crate::core::widget::Widget;
    use crate::widgets::label::Label;
    use winit::dpi::PhysicalSize;

    struct ReadinessScreen(Result<bool, String>, Label);

    impl Screen for ReadinessScreen {
        fn build<'a>(&'a mut self, _: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            &mut self.1
        }

        fn startup_ready(&self) -> Result<bool, String> {
            self.0.clone()
        }

        fn flush_pending_actions(&mut self, _: &mut super::ScreenContext<'_>) {
            if self.0 == Ok(false) {
                self.0 = Ok(true);
            }
        }
    }

    fn readiness_screen(readiness: Result<bool, String>) -> Box<dyn Screen> {
        Box::new(ReadinessScreen(readiness, Label::new("startup")))
    }

    #[test]
    fn startup_readiness_combines_active_screen_and_modals_without_masking_failure() {
        let mut tree = WidgetTree::new();
        let host = tree.create_root(Box::new(Label::new("host")), None, 0);
        let mut root = AppRoot::new(AppContext::new(Theme::default()), host);
        assert_eq!(root.startup_ready(), Ok(true));
        root.screens
            .push(readiness_screen(Err("inactive screen".into())));
        root.screens.push(readiness_screen(Ok(true)));
        assert_eq!(root.startup_ready(), Ok(true));
        root.modals
            .stack
            .push(ScreenEntry::new(readiness_screen(Ok(false))));
        assert_eq!(root.startup_ready(), Ok(false));
        root.screens.push(readiness_screen(Ok(false)));
        root.modals
            .stack
            .push(ScreenEntry::new(readiness_screen(Err(
                "modal resource failure".into(),
            ))));
        assert_eq!(root.startup_ready(), Err("modal resource failure".into()));
        root.modals.stack.clear();
        root.screens
            .push(readiness_screen(Err("screen resource failure".into())));
        assert_eq!(root.startup_ready(), Err("screen resource failure".into()));
    }

    #[test]
    fn startup_lower_modal_receives_action_settlement_before_readiness() {
        let mut tree = WidgetTree::new();
        let host = tree.create_root(Box::new(Label::new("host")), None, 0);
        let mut root = AppRoot::new(AppContext::new(Theme::default()), host);
        root.screens.push(readiness_screen(Ok(true)));
        for _ in 0..2 {
            root.modals
                .stack
                .push(ScreenEntry::new(readiness_screen(Ok(false))));
        }
        root.flush_pending_actions_all(&mut tree);
        assert_eq!(root.startup_ready(), Ok(false));
        root.flush_pending_startup_modal_actions(&mut tree);
        assert_eq!(root.startup_ready(), Ok(true));
        assert_eq!(root.modals.stack.len(), 2);
    }

    #[test]
    fn startup_fullscreen_config_defaults_and_builder_preserve_windowed_size() {
        let default = AppConfig::default();
        assert!(!default.fullscreen);
        assert_eq!(default.title, "Halcyon App");
        assert_eq!((default.width, default.height), (800.0, 600.0));

        let windowed = AppConfig::new("Home").with_size(720.0, 480.0);
        assert!(!windowed.fullscreen);
        let fullscreen = windowed.with_fullscreen(true);
        assert!(fullscreen.fullscreen);
        assert_eq!(fullscreen.title, "Home");
        assert_eq!((fullscreen.width, fullscreen.height), (720.0, 480.0));

        let resized = fullscreen.with_size(960.0, 640.0);
        assert!(resized.fullscreen);
        let restored = resized.with_fullscreen(false);
        assert!(!restored.fullscreen);
        assert_eq!(restored.title, "Home");
        assert_eq!((restored.width, restored.height), (960.0, 640.0));
    }

    #[test]
    fn startup_fullscreen_initial_bounds_use_obtained_extent_once() {
        let config = AppConfig::new("Home")
            .with_size(720.0, 480.0)
            .with_fullscreen(true);
        for (scale, expected) in [
            (1.0, RectF::new(0.0, 0.0, 1920.0, 1080.0)),
            (1.25, RectF::new(0.0, 0.0, 1536.0, 864.0)),
            (2.0, RectF::new(0.0, 0.0, 960.0, 540.0)),
        ] {
            let actual = startup_viewport_rect(PhysicalSize::new(1920, 1080), scale);
            assert_eq!(actual, expected);
            assert_ne!(actual, RectF::new(0.0, 0.0, config.width, config.height));
        }
        for scale in [1.0, 1.25, 2.0] {
            let physical = PhysicalSize::new(
                (config.width * scale) as u32,
                (config.height * scale) as u32,
            );
            assert_eq!(
                startup_viewport_rect(physical, scale),
                RectF::new(0.0, 0.0, config.width, config.height),
            );
        }
    }
}

/// Widget information recorded by the local F9 blueprint export.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
struct WidgetSnapshot {
    id: u64,
    type_name: String,
    label: Option<String>,
    hint: Option<String>,
    grow: Option<f32>,
    spacing: Option<f32>,
    placeholder: Option<String>,
    value: Option<f32>,
    style: Option<String>,
    parent_id: Option<u64>,
}

#[derive(serde::Serialize)]
struct TreeSnapshot {
    widgets: std::collections::HashMap<u64, WidgetSnapshot>,
}

fn capture_tree_snapshot(tree: &WidgetTree) -> TreeSnapshot {
    let mut widgets: std::collections::HashMap<u64, WidgetSnapshot> =
        std::collections::HashMap::new();

    for (node_id, node) in tree.iter_nodes() {
        let id = match tree.widget_id_for_node(node_id) {
            Some(id) => id.0,
            None => continue,
        };
        let type_name = node.widget.debug_type_name().to_string();
        let label = node.widget.text_info().map(|(t, _, _)| t.to_string());
        let hint = if node.diagnostic_hint.is_empty() {
            None
        } else {
            Some(node.diagnostic_hint.clone())
        };
        let grow = Some(node.flex.grow);

        let mut spacing: Option<f32> = None;
        let mut placeholder: Option<String> = None;
        let mut value: Option<f32> = None;
        let mut style: Option<String> = None;

        if let Some(flex) = node
            .widget
            .as_any()
            .downcast_ref::<crate::widgets::flex::Flex>()
        {
            spacing = Some(flex.spacing());
        }
        if let Some(tf) = node
            .widget
            .as_any()
            .downcast_ref::<crate::widgets::text_field::TextField>()
        {
            placeholder = tf.placeholder().map(|s| s.to_string());
        }
        if let Some(slider) = node
            .widget
            .as_any()
            .downcast_ref::<crate::widgets::slider::Slider>()
        {
            value = Some(slider.value());
            style = Some(format!("{:?}", slider.display_style()));
        }
        if let Some(pb) = node
            .widget
            .as_any()
            .downcast_ref::<crate::widgets::progress_bar::ProgressBar>()
        {
            value = Some(pb.value());
        }

        let parent_id = node
            .parent
            .and_then(|pn| tree.widget_id_for_node(pn).map(|id| id.0));

        widgets.insert(
            id,
            WidgetSnapshot {
                id,
                type_name,
                label,
                hint,
                grow,
                spacing,
                placeholder,
                value,
                style,
                parent_id,
            },
        );
    }

    TreeSnapshot { widgets }
}

fn write_blueprint_shortcut_snapshot(snapshot: &TreeSnapshot) {
    let json = serde_json::to_string_pretty(snapshot).unwrap_or_default();
    let filename = format!("blueprint_{}.json", chrono::Utc::now().format("%Y%m%d_%H%M%S"));
    match std::fs::write(&filename, &json) {
        Ok(_) => eprintln!("[F9] Blueprint exported to {}", filename),
        Err(e) => eprintln!("[F9] Export failed: {}", e),
    }
}

/// SPEC-HAL-018 Stage 16: Simplified App facade for examples.
///
/// Provides a high-level API for running Halcyon applications:
/// ```ignore
/// let app = App::new(AppConfig::new("My App").with_size(800.0, 600.0));
/// app.run(MyScreen::new());
/// ```
///
/// The App facade:
/// - Creates the window and renderer
/// - Sets up AppRoot with proper ScreenHost
/// - Runs the event loop with correct frame timing
/// - Ensures widgets live under AppRoot → ScreenHost → Screen hierarchy
///
/// This is the ONLY supported way to run examples. Direct WidgetTree::new()
/// and create_root() calls bypass the proper constraint propagation pipeline.
pub struct App {
    config: AppConfig,
}

impl App {
    /// Create a new App with the given configuration
    pub fn new(config: AppConfig) -> Self {
        Self { config }
    }

    /// Run the application with the given initial screen.
    ///
    /// Native platforms block until the window is closed. The browser schedules
    /// asynchronous GPU initialization and transfers the same loop to its host.
    /// The screen's `build()` method will be called to construct the widget tree.
    pub fn run<S: Screen + 'static>(self, screen: S) {
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(self.run_async(screen));
        #[cfg(not(target_arch = "wasm32"))]
        pollster::block_on(self.run_async(screen));
    }

    async fn run_async<S: Screen + 'static>(mut self, screen: S) {
        use crate::core::event::{InteractionDomainId, Modifiers, WindowId};
        use crate::core::math::Point;
        use crate::platform::window::{
            HalcyonEvent, Window, convert_modifiers, convert_window_event, convert_window_event_at,
            create_app_event_loop,
        };
        use crate::renderer::DrawPlanBuilder;
        use crate::renderer::wgpu_renderer::WgpuRenderer;
        use std::collections::HashMap;
        use std::sync::Arc;
        use web_time::Instant;
        use winit::event::{Event as WinitEvent, StartCause, WindowEvent as WinitWindowEvent};
        use winit::event_loop::ControlFlow;
        use winit::keyboard::{Key, NamedKey};
        use winit::window::WindowId as WinitWindowId;

        struct RuntimeChildWindow {
            window: Arc<winit::window::Window>,
            window_id: WindowId,
            parent_window_id: WindowId,
            surface_id: crate::compositor::SurfaceId,
            title: String,
            platform_density: f32,
            scale_factor: f32,
            physical_size: winit::dpi::PhysicalSize<u32>,
            edit_buffer: String,
            action_regions: Vec<ChildWindowActionRegion>,
            last_cursor_pos: Point,
            physical_cursor_pos: Option<(f64, f64)>,
            hovered_action: Option<ChildWindowAction>,
            armed_action: Option<ChildWindowAction>,
        }

        fn child_text_key(key: &Key) -> Option<char> {
            match key {
                Key::Character(text) => text
                    .chars()
                    .next()
                    .filter(|ch| ch.is_ascii_alphabetic() || *ch == ' '),
                Key::Named(NamedKey::Space) => Some(' '),
                _ => None,
            }
        }

        // Same primary-exit preparation for app actions, native Quit and primary
        // CloseRequested. Child close keeps its separate dialog operation.
        fn exit_primary_native_app(
            elwt: &winit::event_loop::ActiveEventLoop,
            window: &winit::window::Window,
            router: &mut EventRouter,
            tree: &mut WidgetTree,
            state: &mut crate::core::event::InteractionDomainState,
            fusion: &mut InputFusion,
            #[cfg(all(target_os = "macos", debug_assertions))]
            recorder: Option<&crate::platform::relative_pointer_macos_conformance::EngineRecorder>,
            _reason: &str,
        ) {
            if elwt.exiting() { return; }
            router.cancel_active_relative_with_tree(
                tree, state, RelativePointerCancellationReason::ApplicationShutdown, None,
            );
            fusion.discard_pending_relative_pointer();
            #[cfg(all(target_os = "macos", debug_assertions))]
            if let Some(recorder) = recorder { recorder.record_state(_reason, state); }
            window.set_cursor_visible(true);
            router.cursor_hidden_sticky = false;
            elwt.exit();
            tracing::info!(target: "halcyon::native_quit", exiting = elwt.exiting(), "HAL333_QUIT native_stop_called");
        }

        let event_loop = create_app_event_loop();
        #[cfg(target_arch = "wasm32")]
        let choice_overlay = crate::platform::web::create_input_overlay();
        let window_obj = Window::with_endpoint_and_fullscreen(
            &event_loop,
            &self.config.title,
            self.config.width as u32,
            self.config.height as u32,
            None,
            self.config.fullscreen,
            false,
            #[cfg(target_arch = "wasm32")]
            choice_overlay.clone(),
        );
        #[cfg(not(target_arch = "wasm32"))]
        let mut platform_density = window_obj.scale_factor;
        let window = Arc::new(window_obj.winit_window);
        let event_loop_proxy = event_loop.create_proxy();
        #[cfg(target_os = "ios")]
        let mut ios_choice = crate::platform::native_choice_ios::NativeChoiceHost::new(event_loop_proxy.clone());
        #[cfg(target_arch = "wasm32")]
        let mut browser_loop = crate::platform::web::BrowserAppLoop::start(event_loop, window.id());
        #[cfg(target_arch = "wasm32")]
        browser_loop.wait_for_initial_size().await
            .expect("browser did not supply a primary viewport");
        #[cfg(target_arch = "wasm32")]
        let mut platform_density = window.scale_factor() as f32;
        let mut scale_factor = crate::utils::coords::effective_scale_factor(
            platform_density,
            self.config.ui_scale.get(),
        )
        .expect("initial App UI scale cannot be represented at platform density");

        #[cfg(target_os = "ios")]
        if let Some(binding) = self.config.ios_window_binding.take() {
            binding(window.as_ref());
        }

        let physical_size = window.inner_size();
        let mut primary_physical_size = physical_size;
        let viewport_rect = startup_viewport_rect(physical_size, scale_factor);
        let mut renderer = WgpuRenderer::new(
            window.clone(),
            physical_size.width,
            physical_size.height,
        ).await;
        renderer
            .admit_font_assets(&self.config.font_assets)
            .expect("application font admission failed before Screen construction");

        // SPEC-HAL-081B: Create wgpu surface for the window and register as render target
        let wgpu_surface = renderer.create_surface_for_window(window.clone());

        // SPEC-HAL-084: DrawPlanBuilder owns Build phase (consumes SceneGraph, produces DrawPlan)
        let mut draw_plan_builder: DrawPlanBuilder<crate::compositor::MultiSurfaceContract> =
            DrawPlanBuilder::new();
        let mut recycled_primary_scene: Option<RecycledSceneStorage> = None;
        let image_wake = event_loop_proxy.clone();
        let ui_waker = UiWakeHandle {
            proxy: Arc::new(image_wake.clone()),
        };
        let admission_wake = image_wake.clone();
        renderer.set_image_admission_wake(Box::new(move || {
            let _ = admission_wake.send_event(());
        }));
        let mut retained_scene_cache = RetainedSceneCache {
            image_wake: Some(image_wake),
            ..RetainedSceneCache::default()
        };
        let mut custom_render_presentation_bindings = CustomRenderPresentationBindings::default();

        let mut theme = self.config.theme.clone();

        // Create widget tree with ScreenHost as root
        let mut widget_tree = WidgetTree::new();
        let screen_host = widget_tree.create_root(
            Box::new(crate::widgets::screen_host::ScreenHost::new()),
            None,
            0,
        );

        // Set up AppRoot with proper Screen infrastructure
        let mut gpu = renderer.gpu_resources();
        gpu.scale_factor = scale_factor;
        let mut app_context = AppContext::from_config(&self.config);
        app_context.ui_waker = Some(ui_waker);
        app_context.ui_scale = UiScaleState::initial(self.config.ui_scale);
        app_context.ui_scale_runtime = true;
        app_context.set_gpu_resources(gpu);
        app_context.frame_realization_observer = self.config.frame_realization_observer.take();
        if let Some(capacity) = self.config.flat_viewport3d_transfer_capacity {
            match crate::three_d::transfer::FlatViewport3DTransfers::new(capacity) {
                Ok(owner) => app_context.flat_viewport3d_transfers = Some(Box::new(owner)),
                Err(error) => app_context.flat_viewport3d_transfer_admission_error = Some(error),
            }
        }
        let mut frame_attempts = AppFrameAttempts::new();
        let mut required_text_faults = RequiredTextFaultGuard::default();
        let mut app_root = AppRoot::new(app_context, screen_host);

        // SPEC-HAL-333 Rev 4 Class G (INV-G1/G2): macOS projects to the native
        // main menu; other platforms keep the in-window bar host.
        match crate::platform::menu_host::resolve_menu_host_kind() {
            crate::platform::menu_host::MenuHostKind::MacOsNative => {
                #[cfg(target_os = "macos")]
                {
                    app_root.set_menu_host(
                        Box::new(crate::platform::native_menu_macos::MacOsMenuHost::new()),
                        None,
                    );
                }
                #[cfg(not(target_os = "macos"))]
                {
                    unreachable!("macOS native menu host selected on a non-macOS target");
                }
            }
            crate::platform::menu_host::MenuHostKind::InWindow => {
                use crate::widgets::menu_bar::{InWindowMenuHost, MenuBar, MenuBarMailbox};
                let mailbox = std::rc::Rc::new(std::cell::RefCell::new(MenuBarMailbox::default()));
                let bar = MenuBar::new(std::rc::Rc::clone(&mailbox));
                // z_order 100: above base content in sibling ordering,
                // below the toast overlay (200).
                let node = widget_tree.add_child(screen_host, Box::new(bar), None, 100);
                if let Some(n) = widget_tree.node_mut(screen_host) {
                    if let Some(sh) = n
                        .widget
                        .as_any_mut()
                        .downcast_mut::<crate::widgets::screen_host::ScreenHost>()
                    {
                        sh.set_menu_bar_child(Some(node));
                    }
                }
                app_root.set_menu_host(Box::new(InWindowMenuHost::new(mailbox)), Some(node));
            }
        }

        app_root.push_screen(Box::new(screen));

        // Initial rebuild to populate the tree before first frame
        app_root.rebuild_active_view(&mut widget_tree);

        let mut event_router = EventRouter::new();
        #[cfg(all(target_os = "macos", debug_assertions))]
        let engine_conformance = self.config.relative_pointer_engine_conformance.take();
        // SPEC-HAL-151: Interaction domains own per-window interaction state
        let mut interaction_domains = self.config.interaction_domains();
        #[cfg(target_os = "macos")]
        {
            let platform =
                crate::platform::relative_pointer_macos::MacOsRelativePointerPlatform::new(
                    WindowId::PRIMARY,
                    window.clone(),
                );
            #[cfg(debug_assertions)]
            if let Some(recorder) = engine_conformance.as_ref() {
                let platform =
                    crate::platform::relative_pointer_macos_conformance::EngineConformancePlatform::new(
                        platform,
                        window.clone(),
                        recorder.clone(),
                    );
                interaction_domains
                    .primary_state_mut()
                    .relative_pointer_authority = Some(Box::new(
                    crate::core::relative_pointer_authority::RelativePointerLeaseAuthority::new(
                        WindowId::PRIMARY,
                        InteractionDomainId::PRIMARY,
                        platform,
                    ),
                ));
            } else {
                interaction_domains
                    .primary_state_mut()
                    .relative_pointer_authority = Some(Box::new(
                    crate::core::relative_pointer_authority::RelativePointerLeaseAuthority::new(
                        WindowId::PRIMARY,
                        InteractionDomainId::PRIMARY,
                        platform,
                    ),
                ));
            }
            #[cfg(not(debug_assertions))]
            {
                interaction_domains
                    .primary_state_mut()
                    .relative_pointer_authority = Some(Box::new(
                    crate::core::relative_pointer_authority::RelativePointerLeaseAuthority::new(
                        WindowId::PRIMARY,
                        InteractionDomainId::PRIMARY,
                        platform,
                    ),
                ));
            }
        }
        // SPEC-HAL-162: Primary window/domain are alive for signal delivery in single-window mode.
        let mut lifecycle = crate::core::lifecycle::LifecycleRegistry::new();
        lifecycle.register_window(WindowId::PRIMARY);
        lifecycle.activate_window(WindowId::PRIMARY);
        lifecycle.register_domain(InteractionDomainId::PRIMARY);
        lifecycle.activate_domain(InteractionDomainId::PRIMARY);
        let mut input_fusion = crate::core::input_fusion::InputFusion::new();
        let mut ticker = EngineTicker::new(Instant::now());
        let mut frame_number: u64 = 0;
        let mut fused_events = Vec::new();
        let mut last_cursor_pos = (0.0, 0.0);
        let mut current_modifiers = Modifiers::default();
        let mut modifier_keys = crate::platform::window::ModifierKeyTracker::default();
        #[cfg(target_os = "macos")]
        let mut primary_os_focused = false;
        // SPEC-HAL-021 Stage 3: TransitionLayer owns animation timelines and policy
        // INV-TL-4: TransitionLayer is the sole animation policy owner
        let mut transition_layer = crate::core::transition::TransitionLayer::new();
        // SPEC-HAL-078 Stage 3: Engine-owned storage for active layout transitions
        // SPEC-HAL-078 FIX: Now mutable since binding happens inside build_scene
        let mut active_layout_transitions = ActiveLayoutTransitions::new();
        // SPEC-HAL-265 M8: Icon registry for paint-time icon lookup
        let icon_registry = crate::core::icons::builtin_registry();
        // SPEC-HAL-081B: Create compositor for surface-ordered rendering
        // Multi-surface contract: base surface covering viewport with scene_key=BASE
        let mut compositor = crate::compositor::Compositor::new(viewport_rect);
        let base_surface_id =
            compositor.create_surface(0, viewport_rect, crate::compositor::SceneKey::BASE);
        // SPEC-HAL-248: Main winit frame loop owns the same projection pull path as run_ui_loop.
        let shared_scene_key_allocator = SharedSceneKeyAllocator::new(SceneKey::BASE.get() + 1);
        let nav_orchestrator = NavigationSurfaceOrchestrator::new_with_existing_root_surface(
            NavigationHost::new(NavigationNodeId(1)),
            viewport_rect,
            base_surface_id,
            &mut compositor,
            Box::new(shared_scene_key_allocator.clone()),
        );
        let overlay_domains = OverlayDomainCoordinator::new()
            .expect("primary overlay-domain coordinator identity must be available");
        overlay_domains
            .register_domain(
                &interaction_domains,
                crate::core::event::InteractionDomainId::PRIMARY,
            )
            .expect("primary interaction domain must admit frame projection");
        let focus_resolver = FocusResolver::new();
        let mut projection_bindings = FrameProjectionBindingRegistry::new(&overlay_domains);
        let screen_host_key = ScreenHostProjectionKey::new(WindowId::PRIMARY, screen_host);
        {
            let guard = overlay_domains
                .begin_domain_transition(crate::core::event::InteractionDomainId::PRIMARY)
                .expect("primary projection binding guard must be available");
            projection_bindings
                .install_or_replace(
                    FrameProjectionAuthorityAccess::new(
                        &interaction_domains,
                        &overlay_domains,
                        &focus_resolver,
                    ),
                    FrameProjectionWindowAccess::new(
                        WindowId::PRIMARY,
                        crate::core::event::InteractionDomainId::PRIMARY,
                        &compositor,
                        &mut widget_tree,
                    ),
                    screen_host_key,
                    FrameProjectionBinding::new(
                        crate::core::event::InteractionDomainId::PRIMARY,
                        vec![NavigationProjectionSource::standalone(
                            crate::core::event::InteractionDomainId::PRIMARY,
                            nav_orchestrator.projection_handle(),
                        )],
                    ),
                    &guard,
                )
                .expect("primary ScreenHost frame binding must install");
        }

        // SPEC-HAL-081B: Register the render target for the base surface
        renderer
            .register_render_target(
                base_surface_id,
                wgpu_surface,
                (physical_size.width, physical_size.height),
                scale_factor as f32,
            )
            .expect("SPEC-HAL-081B: Failed to register render target");
        app_root.context.ui_scale.set_target(
            base_surface_id,
            platform_density,
            (physical_size.width, physical_size.height),
            scale_factor,
            UiScaleTargetOutput::Pending,
        );
        // SPEC-HAL-083 Phase-4: Identity-only snapshot for scene diff (no heavy data).
        let mut prev_scene_keys: Option<Vec<SceneNodeKey>> = None;

        // SPEC-HAL-083 Phase-16: Scene cache and consumers
        // Cache stores entries keyed by SceneNodeKey. Consumers process diff events.
        let mut scene_cache = SceneCache::new();
        let mut cache_consumers = {
            let mut consumers = CacheConsumers::new();
            consumers.register(Box::new(BasicCacheConsumer::new()));
            consumers
        };

        // Resize event coalescing: store pending resize, process once per frame
        // This eliminates the 100-200+ resize events/second on Linux during resize
        let mut pending_resize: Option<winit::dpi::PhysicalSize<u32>> = None;
        let mut pending_platform_density: Option<f32> = None;
        let mut last_physical_cursor_pos: Option<(f64, f64)> = None;
        let mut scale_geometry_pending = false;
        let mut deferred_scale_input = VecDeque::new();
        let mut runtime_child_windows: HashMap<WinitWindowId, RuntimeChildWindow> = HashMap::new();

        // Linux resize burst pacing: cap frame rate to 60Hz during active resize
        // to prevent compositor starvation that causes jank
        #[cfg(target_os = "linux")]
        let mut last_resize_time: Option<Instant> = None;
        #[cfg(target_os = "linux")]
        let mut in_resize_burst: bool = false;
        #[cfg(target_os = "linux")]
        let mut next_frame_tick: Option<Instant> = None;
        #[cfg(target_os = "linux")]
        const RESIZE_BURST_THRESHOLD_MS: u64 = 50; // Events <50ms apart = burst
        #[cfg(target_os = "linux")]
        const RESIZE_BURST_EXIT_MS: u64 = 150; // Exit burst after 150ms idle
        // Adaptive pacing bounds
        #[cfg(target_os = "linux")]
        const RESIZE_MIN_INTERVAL_MS: u64 = 7; // ~144Hz max
        #[cfg(target_os = "linux")]
        const RESIZE_MAX_INTERVAL_MS: u64 = 24; // ~42Hz min
        #[cfg(target_os = "linux")]
        const RESIZE_TARGET_UTILIZATION: f64 = 0.70;
        // Quantization bands to prevent interval oscillation
        #[cfg(target_os = "linux")]
        const RESIZE_INTERVAL_BANDS: [u64; 6] = [7, 8, 10, 12, 16, 24];

        // Linux-only: redraw gating to ignore compositor-injected RedrawRequested events
        // INV-LINUX-REDRAW-1: request_redraw() forbidden inside RedrawRequested on Linux;
        // all redraw scheduling must go through AboutToWait.
        // Latch: any widget/scroll/transition needs continuous animation frames (survives to AboutToWait)
        let mut animation_needed: bool = false;
        // Correlation metadata only; never participates in frame admission.
        let mut native_layout_trace_last_attempt = 0u64;

        // Single pending-render flag. Input event handlers set this; AboutToWait
        // translates it into at most one window.request_redraw() per vsync cadence.
        let mut pending_render: bool = true;
        let mut suspended_app_compile: Option<SuspendedAppCompile> = None;
        let mut primary_visible = false;
        #[cfg(target_os = "ios")]
        let mut ios_suspended = false;
        #[cfg(target_os = "ios")]
        let mut ios_restore_target = false;

        // SPEC-HAL-226A: Framework-level tooltip manager
        let mut tooltip_manager =
            crate::model::tooltip::TooltipManager::new(crate::model::tooltip::TooltipTiming {
                show_delay_ms: theme.tooltip.show_delay_ms,
                hide_delay_ms: theme.tooltip.hide_delay_ms,
                reshow_window_ms: theme.tooltip.reshow_window_ms,
            });
        let mut last_pointer_pos = Point::zero();

        #[cfg(target_os = "linux")]
        let mut linux_continuous_redraw_latch: bool = false;
        #[cfg(target_os = "linux")]
        let mut linux_redraw_pending: bool = false;
        #[cfg(target_os = "linux")]
        let mut linux_frame_cost_ema_ms: Option<f64> = None;
        #[cfg(not(target_os = "linux"))]
        let mut continuous_frame_pacer = ContinuousFramePacer::new(
            window
                .current_monitor()
                .and_then(|monitor| monitor.refresh_rate_millihertz()),
        );

        #[cfg(target_arch = "wasm32")]
        let browser_window = window.clone();
        #[cfg(any(target_arch = "wasm32", test))]
        let mut browser = AppBrowserEditor::default();
        #[cfg(target_arch = "wasm32")]
        let browser_paste_wake = event_loop_proxy.clone();
        let event_handler = move |input: AppLoopEvent, active: Option<&winit::event_loop::ActiveEventLoop>| {
                #[cfg(target_arch = "wasm32")]
                let (event, browser_text) = match input {
                    AppLoopEvent::Native(event) => (event, None),
                    AppLoopEvent::BrowserNative { event, text } => (event, Some(text)),
                    AppLoopEvent::BrowserChoice(reply) => {
                        if !app_root.context.exit_requested() {
                            cancel_suspended_app_compile(&mut renderer, &mut suspended_app_compile);
                            deferred_scale_input.push_back(DeferredAppInput::HostChoice(reply));
                            pending_render = true;
                            ticker.notify_reason(FrameReason::Input);
                            window.request_redraw();
                        }
                        return;
                    }
                    AppLoopEvent::BrowserChoiceGeometry(origin) => {
                        if origin == window.id() {
                            event_router.retire_host_choice_window(WindowId::PRIMARY);
                            pending_render = true;
                            ticker.notify_reason(FrameReason::Input);
                            window.request_redraw();
                        }
                        return;
                    }
                    AppLoopEvent::BrowserText { text, event } => {
                        if app_root.context.exit_requested() || browser.session.is_none() {
                            return;
                        }
                        // A genuinely sourced browser callback can mutate the
                        // picture, just like other native ingress.
                        cancel_suspended_app_compile(&mut renderer, &mut suspended_app_compile);
                        let geometry_pending = scale_geometry_pending
                            || pending_resize.is_some()
                            || pending_platform_density.is_some();
                        let mut default_cursor_event = false;
                        AppInputDelivery {
                            app_root: &mut app_root,
                            widget_tree: &mut widget_tree,
                            event_router: &mut event_router,
                            interaction_domains: &mut interaction_domains,
                            input_fusion: &mut input_fusion,
                            text_engine: renderer.text_engine_mut(),
                            transition_layer: &mut transition_layer,
                            active_layout_transitions: &active_layout_transitions,
                            tooltip_manager: &mut tooltip_manager,
                            last_pointer_pos: &mut last_pointer_pos,
                            window: Some(window.as_ref()),
                            viewport: compositor.viewport(),
                            browser: &mut browser,
                            browser_text: Some(&text),
                        }.receive_browser_input(
                            event, &mut fused_events, &mut deferred_scale_input,
                            geometry_pending, &mut default_cursor_event,
                        );
                        apply_window_cursor(
                            window.as_ref(), &mut event_router, default_cursor_event,
                            EventRouter::relative_ingress_gate(interaction_domains.primary_state()).is_some(),
                        );
                        pending_render = true;
                        ticker.notify_reason(FrameReason::Input);
                        window.request_redraw();
                        return;
                    }
                    AppLoopEvent::Paste { window: origin, event } => {
                        use crate::core::event_router::browser_paste::{BrowserPasteTarget, PasteRefusal};
                        let intake = (|| {
                            if origin != window.id() { return Err(PasteRefusal::UntrustedSource); }
                            if browser.pending_paste.is_some()
                                || AppBrowserEditor::proxy_paste_pending(&deferred_scale_input)
                            {
                                return Err(PasteRefusal::Busy);
                            }
                            let root = app_root.browser_paste_root().ok_or(PasteRefusal::StaleOwner)?;
                            let target = BrowserPasteTarget::qualify(
                                &widget_tree, &interaction_domains, WindowId::PRIMARY, root,
                            )?;
                            // Still inside the genuine trusted ClipboardEvent; no widget borrow survives.
                            let text = crate::platform::web::read_paste_text(&event, target.text_policy())?;
                            let request = target.with_text(text)?;
                            if !request.is_current(&widget_tree, &interaction_domains, root) {
                                return Err(PasteRefusal::StaleOwner);
                            }
                            browser.pending_paste = Some(request);
                            if browser_paste_wake.send_event(()).is_err() {
                                browser.pending_paste = None;
                                return Err(PasteRefusal::Unavailable);
                            }
                            browser.record_proxy_paste(&mut deferred_scale_input);
                            event.prevent_default();
                            Ok(())
                        })();
                        if let Err(reason) = intake {
                            tracing::warn!(?reason, "Browser Paste refused");
                        }
                        return;
                    }
                };
                #[cfg(not(target_arch = "wasm32"))]
                let AppLoopEvent::Native(event) = input;
                let Some(elwt) = active else { return; };
                #[cfg(target_arch = "wasm32")]
                let projected_touch_time = match &event {
                    WinitEvent::WindowEvent { window_id, event: WinitWindowEvent::Touch(touch) }
                        if *window_id == window.id() => browser_text.as_ref()
                            .and_then(|text| text.choice())
                            .and_then(|choice| choice.take_input_time(touch)),
                    _ => None,
                };
                #[cfg(not(target_arch = "wasm32"))]
                let projected_touch_time: Option<Instant> = None;
                #[cfg(target_arch = "wasm32")]
                if matches!(&event, WinitEvent::WindowEvent { window_id, event: WinitWindowEvent::Focused(false) } if *window_id == window.id()) {
                    if browser_text.as_ref().is_some_and(|text| text.has_proxy_focus())
                        && browser.session.is_some()
                    {
                        // A canvas-to-proxy transition remains inside this window.
                        return;
                    }
                    if browser_text.as_ref().and_then(|text| text.choice()).is_some_and(|choice| choice.has_focus()) {
                        return;
                    }
                    if let Some(text) = &browser_text { text.retire(); }
                    browser.session = None;
                    browser.geometry_pending |= browser.visible_size.take().is_some();
                    browser.restore_canvas_focus = false;
                    browser.pending_paste = None;
                    deferred_scale_input.retain(|input| matches!(input, DeferredAppInput::Raw(_)));
                }
                #[cfg(any(target_arch = "wasm32", target_os = "ios"))]
                if matches!(&event, WinitEvent::WindowEvent {
                    window_id,
                    event: WinitWindowEvent::Focused(false) | WinitWindowEvent::Resized(_)
                        | WinitWindowEvent::ScaleFactorChanged { .. } | WinitWindowEvent::CloseRequested,
                } if *window_id == window.id()) {
                    event_router.retire_host_choice_window(WindowId::PRIMARY);
                    #[cfg(target_arch = "wasm32")]
                    if let Some(choice) = browser_text.as_ref().and_then(|text| text.choice()) {
                        choice.clear(&widget_tree);
                    }
                    #[cfg(target_os = "ios")]
                    ios_choice.retain(None);
                }
                // Winit may deliver queued callbacks after stop was requested.
                // A consumed (now empty) role must not admit another UI frame.
                if elwt.exiting() { return; }
                // INV-333-QUIT-NO-RENDER-DEPENDENCY: a previously queued redraw
                // can precede the unit wake. Settle the published lifecycle role
                // at native ingress, including UserEvent, before any frame or
                // Screen flush. This is a bounded event drain, not a poll/clock.
                if app_root.take_standard_quit_request() {
                    tracing::info!(target: "halcyon::native_quit", "HAL333_QUIT native_ingress_exit");
                    exit_primary_native_app(
                        elwt,
                        window.as_ref(),
                        &mut event_router,
                        &mut widget_tree,
                        interaction_domains.primary_state_mut(),
                        &mut input_fusion,
                        #[cfg(all(target_os = "macos", debug_assertions))]
                        engine_conformance.as_ref(),
                        "application_shutdown",
                    );
                    return;
                }
                if let Some(waiting) = suspended_app_compile.as_ref() {
                    // Retire a pacing deadline while this frame waits for a JS
                    // Promise; only its one-shot event may resume the frame.
                    elwt.set_control_flow(ControlFlow::Wait);
                    let completed = matches!(&event, WinitEvent::UserEvent(()))
                        && waiting.identity.take_completion_notice();
                    if completed {
                        let mut waiting = suspended_app_compile.take().unwrap();
                        if window.inner_size() != primary_physical_size
                            || window.scale_factor() as f32 != platform_density
                        {
                            renderer.cancel_pending_preparation(&waiting.identity);
                            // The queued real resize/scale event owns new target
                            // geometry; an old completion cannot publish it.
                            return;
                        }
                        match renderer.resume_sdf_compile(&waiting.identity) {
                            Ok(crate::renderer::RendererCompileOutcome::Ready(frame)) => {
                                finish_compiled_app_attempt(
                                    &mut renderer,
                                    frame,
                                    &mut waiting.attempt,
                                    window.as_ref(),
                                    base_surface_id,
                                    &mut primary_visible,
                                    &mut required_text_faults,
                                    &mut retained_scene_cache,
                                    &mut app_root.context,
                                );
                                if waiting.attempt.should_present {
                                    ticker.mark_rendered(waiting.attempt.render_time);
                                    frame_number += 1;
                                    resize_profiler::inc_frame();
                                }
                            }
                            Ok(crate::renderer::RendererCompileOutcome::Pending(_)) => {
                                suspended_app_compile = Some(waiting);
                                return;
                            }
                            Ok(crate::renderer::RendererCompileOutcome::NoTargets) => {
                                if let Some(recorder) = &mut waiting.attempt.recorder {
                                    recorder.unavailable(AppFrameCompileOutcome::NoTargets);
                                }
                            }
                            Err(error) => {
                                tracing::error!(
                                    ?error,
                                    "Suspended Compile failed; no frame encoded"
                                );
                                if let Some(recorder) = &mut waiting.attempt.recorder {
                                    recorder.unavailable(AppFrameCompileOutcome::Failed(error));
                                }
                            }
                        }
                        required_text_faults.emit_diagnostics();
                        if let Some(mut recorder) = waiting.attempt.recorder {
                            #[cfg(feature = "test-harness")]
                            recorder.observe_submitted_hud_for_test_harness(&renderer);
                            if let Some(observer) = app_root.context.frame_realization_observer() {
                                observer.publish(recorder.finish());
                            }
                        }
                        return;
                    }
                    if matches!(
                        &event,
                        WinitEvent::AboutToWait
                            | WinitEvent::NewEvents(_)
                            | WinitEvent::WindowEvent {
                                event: WinitWindowEvent::RedrawRequested,
                                ..
                            }
                    ) {
                        // Current input is frozen while the GPU qualification is
                        // pending. A completion wake, not a pacing tick, resumes it.
                        return;
                    }
                    // Any real input/dependency/lifecycle event supersedes the
                    // frozen attempt before ordinary processing mutates state.
                    cancel_suspended_app_compile(&mut renderer, &mut suspended_app_compile);
                }
                // Default to Wait, but resize burst on Linux uses WaitUntil
                #[cfg(not(target_os = "linux"))]
                {
                    let now = Instant::now();
                    if let Some(target) = continuous_frame_pacer.deadline(now, animation_needed) {
                        // A stable deadline must survive through AboutToWait.
                        // Replacing it on each callback would bypass the wait.
                        elwt.set_control_flow(ControlFlow::WaitUntil(target));
                    } else {
                        elwt.set_control_flow(ControlFlow::Wait);
                    }
                }
                #[cfg(target_os = "linux")]
                {
                    if in_resize_burst {
                        if let Some(tick) = next_frame_tick {
                            elwt.set_control_flow(ControlFlow::WaitUntil(tick));
                        } else {
                            elwt.set_control_flow(ControlFlow::Wait);
                        }
                    } else {
                        elwt.set_control_flow(ControlFlow::Wait);
                    }
                }

                #[cfg(target_os = "ios")]
                if ios_suspended {
                    elwt.set_control_flow(ControlFlow::Wait);
                    if matches!(
                        &event,
                        WinitEvent::AboutToWait
                            | WinitEvent::WindowEvent {
                                event: WinitWindowEvent::RedrawRequested,
                                ..
                            }
                    ) {
                        return;
                    }
                }

                let primary_inactive = {
                    let size = pending_resize.unwrap_or(primary_physical_size);
                    size.width == 0 || size.height == 0
                };
                let startup_frame = (!primary_visible || primary_inactive)
                    && matches!(&event, WinitEvent::AboutToWait)
                    && (pending_render || pending_resize.is_some());
                let primary_redraw = primary_visible
                    && matches!(
                        &event,
                        WinitEvent::WindowEvent {
                            window_id,
                            event: WinitWindowEvent::RedrawRequested,
                        } if *window_id == window.id()
                    );
                // Winit's Web request_redraw defers to a browser animation frame.
                // A trusted touch release instead enters this same App frame now,
                // so only its admitted editor Tap can open the host keyboard.
                #[cfg(target_arch = "wasm32")]
                let browser_touch_frame = if !primary_inactive
                    && let Some(text) = &browser_text
                    && let WinitEvent::WindowEvent { window_id, event: window_event @ WinitWindowEvent::Touch(touch) } = &event
                    && *window_id == window.id()
                    && touch.phase == winit::event::TouchPhase::Ended
                    && (text.trusted_touch_up(*window_id, touch.id)
                        || text.choice().is_some_and(|choice| choice.offer(*window_id, touch.id).is_some()))
                {
                    for converted in convert_window_event_at(
                        window_event, WindowId::PRIMARY, scale_factor, last_cursor_pos, current_modifiers,
                        projected_touch_time.unwrap_or_else(Instant::now),
                    ) {
                        if let HalcyonEvent::RawInput(raw) = converted {
                            if scale_geometry_pending || !deferred_scale_input.is_empty() {
                                deferred_scale_input.push_back(DeferredAppInput::Raw(raw));
                            } else {
                                let state = interaction_domains.primary_state_mut();
                                let gate = EventRouter::relative_ingress_gate(state);
                                observe_raw_geometry_allocation(
                                    &mut widget_tree, app_root.active_root_node(), &raw, scale_factor,
                                );
                                input_fusion.process_raw_with_gesture_sessions(
                                    raw, crate::core::event::InteractionDomainId::PRIMARY,
                                    &mut state.gesture_registry, &widget_tree, gate.as_ref(), &mut fused_events,
                                );
                            }
                        }
                    }
                    ticker.notify_reason(FrameReason::Input);
                    true
                } else { false };
                #[cfg(not(target_arch = "wasm32"))]
                let browser_touch_frame = false;
                match event {
                    #[cfg(target_os = "ios")]
                    WinitEvent::Suspended => {
                        event_router.retire_host_choice_window(WindowId::PRIMARY);
                        ios_choice.retain(None);
                        cancel_window_touch_input(
                            &mut app_root,
                            &mut widget_tree,
                            &mut event_router,
                            interaction_domains.primary_state_mut(),
                            &mut input_fusion,
                            WindowId::PRIMARY,
                            &mut fused_events,
                            &mut deferred_scale_input,
                        );
                        if !ios_suspended {
                            renderer
                                .unregister_render_target(base_surface_id)
                                .expect("iOS suspension must release the idle primary target");
                            ios_restore_target = true;
                            ios_suspended = true;
                            tracing::info!(frame_number, "iOS suspended; primary target released");
                        }
                        animation_needed = false;
                        elwt.set_control_flow(ControlFlow::Wait);
                    }
                    #[cfg(target_os = "ios")]
                    WinitEvent::Resumed => {
                        ios_suspended = false;
                        pending_render = true;
                        ticker.notify_reason(FrameReason::Forced);
                        tracing::info!(frame_number, "iOS resumed; canonical frame requested");
                    }
                    _ if startup_frame || primary_redraw || browser_touch_frame => {
                        #[cfg(target_os = "ios")]
                        if ios_restore_target {
                            let size = window.inner_size();
                            if size.width == 0 || size.height == 0 {
                                pending_render = true;
                                return;
                            }
                            let surface = renderer.create_surface_for_window(window.clone());
                            renderer
                                .register_render_target(
                                    base_surface_id,
                                    surface,
                                    (size.width, size.height),
                                    scale_factor,
                                )
                                .expect("iOS resume must restore the primary render target");
                            ios_restore_target = false;
                            pending_resize = Some(size);
                            widget_tree.mark_paint_dirty(screen_host);
                            prev_scene_keys = None;
                            tracing::info!(frame_number, "iOS primary target restored");
                        }
                        pending_render = false;
                        if startup_frame {
                            ticker.notify_reason(FrameReason::Forced);
                            #[cfg(target_os = "linux")]
                            {
                                linux_redraw_pending = true;
                            }
                        }
                        #[cfg(all(target_os = "macos", debug_assertions))]
                        if let Some(recorder) = engine_conformance.as_ref() {
                            recorder.set_frame(frame_number + 1);
                        }
                        // INV-LINUX-REDRAW-2: Skip compositor-injected RedrawRequested during burst
                        #[cfg(target_os = "linux")]
                        {
                            if in_resize_burst && !linux_redraw_pending {
                                return;
                            }
                            linux_redraw_pending = false;
                        }

                        // Adaptive pacing: track frame start for duration measurement
                        #[cfg(target_os = "linux")]
                        let frame_start = Instant::now();

                        // Stage 42G: Reset continuous frames flag at start of each frame.
                        // INV-42G-3: Widgets must re-request if still needed.
                        event_router.reset_continuous_frames_request();

                        // INV-CURSOR-EPHEMERAL: Reset cursor request at start of each frame.
                        // Widgets must re-request cursor each frame if still hovering.
                        event_router.reset_cursor_request();

                        // Process coalesced resize events (once per frame)
                        // This reduces 100-200+ resize events/second to 1 per frame
                        if let Some(size) = pending_resize.take() {
                            primary_physical_size = size;
                            let resize_frame_start = Instant::now();

                            // SPEC-HAL-081B: Resize via render target registry
                            let resize_target_start = Instant::now();
                            if let Err(error) = renderer
                                .resize_render_target(base_surface_id, (size.width, size.height))
                            {
                                tracing::error!(%error, "primary target resize failed");
                                app_root.context.ui_scale.set_output(base_surface_id,
                                    UiScaleTargetOutput::Unavailable(UiScaleTargetFailure::InvalidMetrics));
                            }
                            let resize_target_us = resize_target_start.elapsed().as_micros();

                            // INV-RSZ-002: Use renderer.scale_factor() to ensure same scale
                            // factor is used for compositor bounds as compile_multi uses.
                            // INV-SCALE-001: Per-target scale factor from registry.
                            let sf = renderer.scale_factor(base_surface_id);
                            let logical_w = size.width as f32 / sf;
                            let logical_h = size.height as f32 / sf;
                            let new_bounds = RectF::new(0.0, 0.0, logical_w, logical_h);

                            let compositor_start = Instant::now();
                            compositor.set_viewport(new_bounds);
                            // INV-RSZ-002: Update compositor surface bounds so compile_multi()
                            // derives correct per-target dimensions from snapshot.
                            compositor.set_surface_bounds(base_surface_id, new_bounds);
                            let compositor_us = compositor_start.elapsed().as_micros();

                            let resize_total_us = resize_frame_start.elapsed().as_micros();
                            tracing::debug!(
                                w = size.width,
                                h = size.height,
                                resize_target_us,
                                compositor_us,
                                resize_total_us,
                                "frame: resize applied"
                            );

                        }

                        let physical_size = primary_physical_size;
                        // INV-SCALE-001: Per-target scale factor from registry.
                        let mut scale = renderer.scale_factor(base_surface_id);
                        #[cfg(target_arch = "wasm32")]
                        let mut constraints = browser_input_constraints(
                            physical_size, platform_density, scale, browser.visible_size,
                        );
                        #[cfg(not(target_arch = "wasm32"))]
                        let mut constraints = Constraints::loose(Size::new(
                            physical_size.width as f32 / scale, physical_size.height as f32 / scale,
                        ));
                        widget_tree.observe_geometry_allocation(
                            app_root.active_root_node(),
                            constraints,
                            scale_factor,
                        );

                        // SPEC-HAL-041/042: Canonical frame timing
                        let frame_time = ticker.begin_frame();

                        // SPEC-HAL-088 Stage 3: Update scroll animations BEFORE event routing
                        // SPEC-HAL-146: Must hold Update authority for visual state mutations.
                        let dt_secs = frame_time.dt.as_secs_f32();
                        {
                            let _update_authority = UpdateAuthorityGuard::enter();
                            widget_tree.update_scroll_animations(dt_secs);
                        }
                        geometry_effect_checkpoint(
                            &mut widget_tree,
                            &mut event_router,
                            interaction_domains.primary_state_mut(),
                            Some((&active_layout_transitions, &transition_layer)),
                            None,
                        );

                        // Get active root for this frame (used by geometry update, event routing, and scene building)
                        let active_root = app_root.active_root_node();

                        // SPEC-HAL-088 Stage 3: Recompute positions and viewports for hit-testing
                        // SPEC-HAL-141: Must hold Layout authority for geometry mutations.
                        {
                            let _layout_authority = LayoutAuthorityGuard::enter();
                            compute_absolute_positions(
                                &mut widget_tree,
                                active_root,
                                Point::zero(),
                            );
                            compute_absolute_paint_rects(
                                &mut widget_tree,
                                active_root,
                                Point::zero(),
                            );
                            widget_tree.compute_viewports(active_root);
                        }

                        // SPEC-HAL-086 Stage 12: Signal animation when scroll needs continuous frames
                        if widget_tree.any_scroll_needs_animation() {
                            ticker.notify_reason(FrameReason::Animation);
                        }

                        // SPEC-HAL-354: Signal update ticks for animation
                        // and update-only widgets.
                        if widget_tree.any_widget_needs_update() {
                            ticker.notify_reason(FrameReason::Animation);
                        }

                        // Latch: any widget needs continuous update ticks.
                        animation_needed = widget_tree.any_scroll_needs_animation()
                            || widget_tree.any_widget_needs_update()
                            || transition_layer.has_active_animations();

                        // SPEC-HAL-241: Update drag ghost smoothing
                        if let Some(session) = interaction_domains.primary_state_mut().drag_drop.session_mut() {
                            session.update(dt_secs);
                            ticker.notify_reason(FrameReason::Animation);
                        }
                        interaction_domains.primary_state_mut().drag_drop.cleanup_if_faded();

                        // Process input fusion
                        if !scale_geometry_pending {
                            fuse_deferred_raw_prefix(
                                &mut deferred_scale_input, &mut fused_events, &mut input_fusion,
                                &widget_tree, &mut interaction_domains,
                            );
                        }
                        input_fusion.process_frame_with_gesture_sessions(
                            &frame_time,
                            &mut ticker,
                            &mut fused_events,
                        );
                        // SPEC-HAL-101 Stage-4: Set frame time for caret blinking
                        event_router
                            .set_frame_time_ms(ticker.frame_time_ms(frame_time.now));

                        // SPEC-HAL-021 Stage 5: Advance timeline BEFORE events
                        // so that animations started during this frame's events
                        // get start_time = current now (not stale last_update_time).
                        // ANIM-INV-4: Still before layout (events → advance → layout).
                        let now_secs = ticker.timeline_time_secs(frame_time.now);
                        transition_layer.advance(now_secs);
                        trace_native_layout_transition_members(
                            "after_advance_previous_attempt", native_layout_trace_last_attempt,
                            frame_number, &widget_tree, &active_layout_transitions, &transition_layer,
                            None,
                        );
                        active_layout_transitions.cleanup_completed(&transition_layer);

                        #[cfg(target_arch = "wasm32")]
                        let previous_browser_visible_size = browser.visible_size;
                        #[cfg(target_arch = "wasm32")]
                        let had_deferred_browser_input =
                            !deferred_scale_input.is_empty() || browser.pending_paste.is_some();
                        let mut default_cursor_event = false;
                        {
                            let mut delivery = AppInputDelivery {
                                app_root: &mut app_root,
                                widget_tree: &mut widget_tree,
                                event_router: &mut event_router,
                                interaction_domains: &mut interaction_domains,
                                input_fusion: &mut input_fusion,
                                text_engine: renderer.text_engine_mut(),
                                transition_layer: &mut transition_layer,
                                active_layout_transitions: &active_layout_transitions,
                                tooltip_manager: &mut tooltip_manager,
                                last_pointer_pos: &mut last_pointer_pos,
                                window: Some(window.as_ref()),
                                viewport: compositor.viewport(),
                                #[cfg(any(target_arch = "wasm32", test))]
                                browser: &mut browser,
                                #[cfg(target_arch = "wasm32")]
                                browser_text: browser_text.as_ref(),
                                #[cfg(target_os = "ios")]
                                ios_choice: &mut ios_choice,
                                #[cfg(all(target_os = "macos", debug_assertions))]
                                engine_conformance: engine_conformance.as_ref(),
                            };
                            delivery.drain_frame_input(
                                &mut fused_events, &mut deferred_scale_input,
                                scale_geometry_pending || pending_platform_density.is_some(),
                                &mut default_cursor_event,
                            );
                        }

                        #[cfg(target_arch = "wasm32")]
                        if browser.visible_size != previous_browser_visible_size {
                            constraints = browser_input_constraints(
                                physical_size, platform_density, scale, browser.visible_size,
                            );
                            widget_tree.observe_geometry_allocation(
                                app_root.active_root_node(), constraints, scale,
                            );
                        }
                        #[cfg(target_arch = "wasm32")]
                        if had_deferred_browser_input || !deferred_scale_input.is_empty() {
                            pending_render = true;
                            ticker.notify_reason(FrameReason::Input);
                        }

                        {
                            let _update = UpdateAuthorityGuard::enter();
                            if widget_tree.advance_kinetic_scroll_for_frame(&frame_time) {
                                ticker.notify_reason(FrameReason::Animation);
                                animation_needed = true;
                            }
                        }
                        // SPEC-HAL-021: Keep engine active while timeline animations run.
                        // Must be BEFORE should_throttle — otherwise throttled frames
                        // never reach the animation_needed check, starving the animation.
                        if !fused_events.is_empty() {
                            pending_render = true;
                            ticker.notify_reason(FrameReason::Input);
                        }
                        if transition_layer.has_active_animations()
                            || retained_scene_cache.presentation.as_ref().is_some_and(|runtime| runtime.needs_reconciliation()) {
                            ticker.notify_reason(FrameReason::Animation);
                            animation_needed = true;
                        }

                        // Post-route flush: Apply pending actions from screens/widgets
                        // before build_scene. Enables same-frame application of discrete
                        // actions (e.g., column auto-size) without affecting continuous
                        // smoothing paths like drag-resize.
                        if !primary_visible {
                            app_root.flush_pending_startup_modal_actions_with_composite_editors(
                                &mut widget_tree, &mut event_router,
                                interaction_domains.primary_state_mut(), renderer.text_engine_mut(),
                            );
                        }
                        app_root.flush_pending_actions_with_composite_editors(
                            &mut widget_tree, &mut event_router,
                            interaction_domains.primary_state_mut(), renderer.text_engine_mut(),
                        );

                        let next_density = if scale_geometry_pending {
                            platform_density
                        } else {
                            pending_platform_density.take().unwrap_or(platform_density)
                        };
                        let mut scale_targets = Vec::new();
                        if app_root.context.ui_scale.pending().is_some() || next_density != platform_density {
                            scale_targets.push((base_surface_id, next_density,
                                (physical_size.width, physical_size.height)));
                            scale_targets.extend(runtime_child_windows.values().map(|child| {
                                let size = child.physical_size;
                                (child.surface_id, child.platform_density, (size.width, size.height))
                            }));
                        }
                        let current_shaping_scale = renderer.text_engine_mut().scale();
                        let prepared_scale = if scale_geometry_pending { Ok(None) } else { settle_ui_scale_for_frame(
                            &mut app_root.context,
                            &mut widget_tree,
                            &mut event_router,
                            interaction_domains.primary_state_mut(),
                            &mut input_fusion,
                            screen_host,
                            current_shaping_scale,
                            &scale_targets,
                            next_density != platform_density,
                        ) };
                        let prepared_scale = prepared_scale.and_then(|prepared| {
                            if prepared.is_none() && next_density != platform_density {
                                settle_ui_scale_for_frame(
                                    &mut app_root.context, &mut widget_tree, &mut event_router,
                                    interaction_domains.primary_state_mut(), &mut input_fusion,
                                    screen_host, current_shaping_scale, &scale_targets, true,
                                )
                            } else { Ok(prepared) }
                        });
                        let prepared_scale = match prepared_scale {
                            Ok(prepared) => prepared,
                            Err(reason) => {
                                app_root.context.ui_scale.set_output(base_surface_id,
                                    UiScaleTargetOutput::Unavailable(UiScaleTargetFailure::InvalidMetrics));
                                tracing::error!(?reason, "App platform metrics cannot represent admitted UI scale");
                                elwt.exit();
                                return;
                            }
                        };
                        if let Some(prepared) = prepared_scale {
                            scale_geometry_pending = true;
                            platform_density = next_density;
                            for ((surface, _, physical), (_, effective, bounds)) in
                                scale_targets.iter().zip(prepared)
                            {
                                renderer.set_target_scale_factor(*surface, effective, *surface == base_surface_id);
                                compositor.set_surface_bounds(*surface, bounds);
                                let output = if physical.0 == 0 || physical.1 == 0 {
                                    UiScaleTargetOutput::Inactive
                                } else {
                                    UiScaleTargetOutput::Pending
                                };
                                app_root.context.ui_scale.set_output(*surface, output);
                                if *surface == base_surface_id {
                                    scale_factor = effective;
                                    scale = effective;
                                    let viewport = Size::new(bounds.width, bounds.height);
                                    #[cfg(target_arch = "wasm32")]
                                    let viewport = browser.visible_size.map_or(viewport, |visible| {
                                        Size::new(
                                            viewport.width.min(visible.width * platform_density / scale),
                                            viewport.height.min(visible.height * platform_density / scale),
                                        )
                                    });
                                    constraints = Constraints::loose(viewport);
                                    compositor.set_viewport(bounds);
                                } else if let Some(child) = runtime_child_windows.values_mut()
                                    .find(|child| child.surface_id == *surface)
                                {
                                    child.scale_factor = effective;
                                    if let Some((x, y)) = child.physical_cursor_pos {
                                        child.last_cursor_pos = crate::utils::coords::physical_xy_to_logical_point(
                                            x, y, effective.into(),
                                        );
                                    }
                                    child.action_regions.clear();
                                    child.hovered_action = None;
                                    child.armed_action = None;
                                    child.window.request_redraw();
                                }
                            }
                            if let Some((x, y)) = last_physical_cursor_pos {
                                last_pointer_pos = crate::utils::coords::physical_xy_to_logical_point(
                                    x, y, scale_factor.into(),
                                );
                                last_cursor_pos = (last_pointer_pos.x, last_pointer_pos.y);
                            }
                            if let Some(mut gpu) = app_root.context.gpu_resources().cloned() {
                                gpu.scale_factor = scale_factor;
                                app_root.context.set_gpu_resources(gpu);
                            }
                            ticker.notify_reason(FrameReason::Forced);
                        }

                        if physical_size.width == 0 || physical_size.height == 0 {
                            app_root.context.ui_scale.set_target(
                                base_surface_id, platform_density,
                                (physical_size.width, physical_size.height), scale_factor,
                                UiScaleTargetOutput::Inactive,
                            );
                        }

                        for request in app_root.context.take_child_window_requests() {
                            let child_logical_size = winit::dpi::LogicalSize::new(
                                request.width as f64,
                                request.height as f64,
                            );
                            let attrs = winit::window::Window::default_attributes()
                                .with_title(request.title.clone())
                                .with_inner_size(child_logical_size)
                                .with_min_inner_size(child_logical_size)
                                .with_max_inner_size(child_logical_size)
                                .with_resizable(false)
                                .with_enabled_buttons(
                                    winit::window::WindowButtons::MINIMIZE
                                        | winit::window::WindowButtons::CLOSE,
                                );
                            let child_window = match elwt.create_window(attrs) {
                                Ok(child_window) => Arc::new(child_window),
                                Err(err) => {
                                    tracing::error!(
                                        "runtime child window creation failed: {:?}",
                                        err
                                    );
                                    continue;
                                }
                            };

                            let child_winit_id = child_window.id();
                            let child_density = child_window.scale_factor() as f32;
                            let child_scale_factor = match crate::utils::coords::effective_scale_factor(
                                child_density, app_root.context.ui_scale.admitted().get(),
                            ) {
                                Ok(scale) => scale,
                                Err(reason) => {
                                    tracing::error!(?reason, "child target cannot represent admitted App UI scale");
                                    continue;
                                }
                            };
                            let child_size = child_window.inner_size();
                            let child_viewport = RectF::new(
                                0.0,
                                0.0,
                                child_size.width as f32 / child_scale_factor,
                                child_size.height as f32 / child_scale_factor,
                            );
                            let child_surface =
                                renderer.create_surface_for_window(child_window.clone());
                            let surface_id = compositor.create_surface(
                                1,
                                child_viewport,
                                shared_scene_key_allocator.allocate_key(),
                            );
                            match renderer.register_render_target(
                                surface_id,
                                child_surface,
                                (child_size.width, child_size.height),
                                child_scale_factor,
                            ) {
                                Ok(()) => {
                                    app_root.context.ui_scale.set_target(
                                        surface_id, child_density,
                                        (child_size.width, child_size.height), child_scale_factor,
                                        UiScaleTargetOutput::Pending,
                                    );
                                    lifecycle.register_window(request.id);
                                    lifecycle.activate_window(request.id);
                                    runtime_child_windows.insert(
                                        child_winit_id,
                                        RuntimeChildWindow {
                                            window: child_window.clone(),
                                            window_id: request.id,
                                            parent_window_id: request.parent,
                                            surface_id,
                                            title: request.title,
                                            platform_density: child_density,
                                            scale_factor: child_scale_factor,
                                            physical_size: child_size,
                                            edit_buffer: request.initial_value,
                                            action_regions: Vec::new(),
                                            last_cursor_pos: Point::zero(),
                                            physical_cursor_pos: None,
                                            hovered_action: None,
                                            armed_action: None,
                                        },
                                    );
                                    app_root.context.signal_bus.enqueue(
                                        crate::core::signal_bus::SignalEnvelope::window_to_window(
                                            request.id,
                                            request.parent,
                                            crate::core::signal_bus::SignalKind::Notification,
                                            crate::core::signal_bus::SignalPayload::Custom {
                                                id: 0x4857_4F50,
                                                data: b"opened".to_vec(),
                                            },
                                        ),
                                    );
                                    child_window.request_redraw();
                                    window.request_redraw();
                                    ticker.notify_reason(FrameReason::Forced);
                                }
                                Err(err) => {
                                    tracing::error!(
                                        "runtime child render target registration failed: {:?}",
                                        err
                                    );
                                    compositor.destroy_surface(surface_id);
                                    required_text_faults.retire(surface_id);
                                }
                            }
                        }

                        // SPEC-HAL-269: Flush dismissed toasts in Phase 2
                        app_root.context.toast_manager.borrow_mut().flush_dismissed();
                        app_root.sync_toast_widget(&mut widget_tree);

                        // SPEC-HAL-161: Signal Delivery Phase.
                        // Must run after input routing and before layout/scene/paint.
                        let mut delivered_signals = Vec::new();
                        deliver_signals(
                            &mut app_root.context.signal_bus,
                            &lifecycle,
                            |envelope| delivered_signals.push(envelope),
                        );

                        let mut handled_signal = false;
                        for envelope in delivered_signals {
                            handled_signal |=
                                app_root.deliver_signal_modal_first(&envelope, &mut widget_tree);
                        }
                        if handled_signal {
                            ticker.notify_reason(FrameReason::Forced);
                        }

                        // Stage 42I: Immediate redraw after event routing when continuous frames needed.
                        // INV-42I-SMOOTH-1: During resize drag, request_redraw() immediately after
                        // routing to ensure smooth frame cadence. AboutToWait alone is too indirect
                        // during heavy event traffic.
                        // INV-LINUX-REDRAW-1: On Linux, latch intent; AboutToWait schedules.
                        if event_router.continuous_frames_requested() {
                            #[cfg(target_os = "linux")]
                            {
                                linux_continuous_redraw_latch = true;
                            }
                            #[cfg(not(target_os = "linux"))]
                            {
                                window.request_redraw();
                            }
                        }

                        // INV-CURSOR-EPHEMERAL: Apply cursor request from widgets.
                        // SPEC-HAL-268: Sticky cursor-hidden state — Hidden persists across
                        // events that don't explicitly request a cursor.
                        apply_window_cursor(
                            window.as_ref(),
                            &mut event_router,
                            default_cursor_event,
                            EventRouter::relative_ingress_gate(
                                interaction_domains.primary_state(),
                            )
                            .is_some(),
                        );

                        // Process navigation commands
                        app_root.process_nav_queue();

                        // Check for exit request
                        if app_root.context.exit_requested() {
                            exit_primary_native_app(
                                elwt,
                                window.as_ref(),
                                &mut event_router,
                                &mut widget_tree,
                                interaction_domains.primary_state_mut(),
                                &mut input_fusion,
                                #[cfg(all(target_os = "macos", debug_assertions))]
                                engine_conformance.as_ref(),
                                "application_shutdown",
                            );
                            return;
                        }

                        // SPEC-HAL-248: Pull navigation projection into ScreenHost.
                        debug_assert_eq!(
                            nav_orchestrator.compositor_identity(),
                            compositor.identity()
                        );
                        let _ = pull_navigation_frame_projection(
                            FrameProjectionRuntimeAccess::new(
                                &mut projection_bindings,
                                FrameProjectionAuthorityAccess::new(
                                    &interaction_domains,
                                    &overlay_domains,
                                    &focus_resolver,
                                ),
                                &compositor,
                                FrameProjectionWindowAccess::new(
                                    WindowId::PRIMARY,
                                    crate::core::event::InteractionDomainId::PRIMARY,
                                    &compositor,
                                    &mut widget_tree,
                                ),
                            ),
                            screen_host_key,
                        );

                        // Rebuild active view
                        app_root.rebuild_active_view(&mut widget_tree);

                        // SPEC-HAL-128 Stage 5: Lifecycle cleanup for destroyed widgets
                        //
                        // SPEC-HAL-151: Single widget tree belongs to PRIMARY window.
                        // Multi-window requires per-window widget trees (not yet implemented).
                        debug_assert!(
                            interaction_domains.active_window() == Some(WindowId::PRIMARY)
                                || interaction_domains.active_window().is_none(),
                            "INV-151-PRIMARY-ONLY: Lifecycle cleanup uses primary domain; multi-window requires per-window trees"
                        );
                        let removed_widget_ids = widget_tree.drain_pending_removals();
                        if !removed_widget_ids.is_empty() {
                            for widget_id in &removed_widget_ids {
                                transition_layer.cancel_animation_owner(
                                    crate::core::animation::AnimationOwnerId::new(
                                        widget_id.0,
                                    ),
                                );
                            }
                            let domain_state = interaction_domains.primary_state_mut();
                            event_router.on_widgets_destroyed(&removed_widget_ids, domain_state);
                            #[cfg(all(target_os = "macos", debug_assertions))]
                            if let Some(recorder) = engine_conformance.as_ref() {
                                recorder.record_state("owner_unmount", domain_state);
                            }

                            // Focus recovery: if the focused widget was destroyed by rebuild,
                            // remember its position in the focus chain, rebuild the chain on the
                            // new tree, and re-focus the widget at the same index.
                            if let Some(focused_id) = domain_state.focus_manager.focused() {
                                if removed_widget_ids.contains(&focused_id) {
                                    let old_index =
                                        domain_state.focus_manager.focus_chain_index(focused_id);
                                    event_router.clear_focus(&mut widget_tree, domain_state);
                                    domain_state
                                        .focus_manager
                                        .rebuild_focus_chain(&widget_tree, active_root);
                                    let target = old_index
                                        .and_then(|idx| {
                                            domain_state.focus_manager.focus_chain_at(idx)
                                        })
                                        .or_else(|| domain_state.focus_manager.focus_chain_at(0));
                                    if let Some(target_id) = target {
                                        event_router.request_focus_for_widget(
                                            &mut widget_tree,
                                            target_id,
                                            domain_state,
                                        );
                                    }
                                }
                            }
                        }
                        let relative_facts = interaction_domains
                            .domain_for_window(WindowId::PRIMARY)
                            .map(|interaction_domain_id| RelativePointerWindowFacts {
                                window_id: WindowId::PRIMARY,
                                interaction_domain_id,
                                focused_window_id: interaction_domains.active_window(),
                                client_bounds: compositor.viewport(),
                            });
                        {
                            let domain_state = interaction_domains.primary_state_mut();
                            let _semantic_cancelled =
                                event_router.drain_relative_pointer_semantic_cancels(
                                &mut widget_tree,
                                domain_state,
                                relative_facts,
                            );
                            let gate = EventRouter::relative_ingress_gate(domain_state);
                            input_fusion.reconcile_relative_ingress(gate.as_ref());
                            #[cfg(all(target_os = "macos", debug_assertions))]
                            if _semantic_cancelled {
                                if let Some(recorder) = engine_conformance.as_ref() {
                                    recorder.record_state("semantic_cancel", domain_state);
                                }
                            }
                        }
                        // SPEC-HAL-031: Clean up signal subscriptions for removed nodes
                        let removed_node_ids = widget_tree.drain_pending_node_removals();
                        if !removed_node_ids.is_empty() {
                            app_root.context.signals.remove_subscribers(&removed_node_ids);
                        }

                        // Sync focus scopes with modal state
                        //
                        // SPEC-HAL-151: Focus scopes are primary-window-only until per-window trees exist.
                        debug_assert!(
                            interaction_domains.active_window() == Some(WindowId::PRIMARY)
                                || interaction_domains.active_window().is_none(),
                            "INV-151-PRIMARY-ONLY: Focus scope sync uses primary domain; multi-window requires per-window trees"
                        );
                        let modal_nodes = app_root.modal_mounted_nodes();
                        {
                            let domain_state = interaction_domains.primary_state_mut();
                            event_router.sync_focus_scopes(
                                &mut widget_tree,
                                &modal_nodes,
                                domain_state,
                            );
                            event_router.ensure_focus_within_active_scope(
                                &mut widget_tree,
                                domain_state,
                            );
                        }

                        // SPEC-HAL-356: Rebuild lifecycle can destroy the active cursor
                        // owner after the routed-event cursor pass. Apply that restoration
                        // immediately instead of waiting for another input event.
                        apply_window_cursor(
                            window.as_ref(),
                            &mut event_router,
                            false,
                            EventRouter::relative_ingress_gate(
                                interaction_domains.primary_state(),
                            )
                            .is_some(),
                        );

                        // SPEC-HAL-226A: Keep engine active while tooltip timer runs.
                        // notify_reason prevents throttle-skipping the frame.
                        // animation_needed drives AboutToWait → request_redraw → next frame.
                        // Both are required: one prevents skipping, the other causes delivery.
                        if tooltip_manager.needs_tick() {
                            ticker.notify_reason(FrameReason::Timer);
                            animation_needed = true;
                        }

                        // SPEC-HAL-021 / SPEC-HAL-354: Keep engine active during animations
                        // and update-only polling.
                        // Must run BEFORE should_throttle — mirrors run_ui_loop lines 2806-2814.
                        if widget_tree.any_widget_needs_update() {
                            ticker.notify_reason(FrameReason::Animation);
                            animation_needed = true;
                        }
                        if transition_layer.has_active_animations() {
                            ticker.notify_reason(FrameReason::Animation);
                            animation_needed = true;
                        }

                        // Check throttling
                        if app_root.context.ui_scale.pending().is_some() || scale_geometry_pending {
                            ticker.notify_reason(FrameReason::Forced);
                            animation_needed = true;
                            pending_render = true;
                        }
                        if should_throttle_native_frame(
                            &ticker,
                            frame_time.now,
                            &widget_tree,
                            app_root.active_root_node(),
                        ) {
                            return;
                        }

                        // Runtime theme switch: sync local theme from AppContext if changed
                        if app_root.context.take_theme_changed() {
                            theme = app_root.context.theme.clone();
                            widget_tree.mark_subtree_dirty(active_root);
                        }

                        // SPEC-HAL-031: Apply signal-driven dirty marks before layout
                        let dirty_nodes = app_root.context.signals.take_pending_dirty();
                        for node_id in dirty_nodes {
                            widget_tree.mark_layout_dirty(node_id);
                        }

                        // SPEC-HAL-190: Deferred Mutation Phase
                        // Process intents emitted during event routing before layout runs.
                        // This allows authority owners to mutate their state in response to
                        // child widget intents, with changes reflected in the upcoming layout.
                        run_deferred_mutation_phase(&mut widget_tree);

                        let composite_frame_time = event_router.frame_time_ms();
                        widget_tree.process_composite_choice_work(
                            &mut event_router, interaction_domains.primary_state_mut(),
                            renderer.text_engine_mut(), composite_frame_time,
                        );

                        if widget_tree.has_pending_widget_availability() {
                            debug_assert!(interaction_domains.active_window() == Some(WindowId::PRIMARY)
                                || interaction_domains.active_window().is_none());
                            crate::core::widget_availability::apply_pending_widget_availability(
                                &mut widget_tree,
                                &mut event_router,
                                &mut input_fusion,
                                interaction_domains.primary_state_mut(),
                                &mut app_root.context.registry.binding_registry,
                                renderer.text_engine_mut(),
                            );
                        }

                        // HAL383: all installation/deferred work is settled; Layout sees applied text.
                        widget_tree.process_text_field_handoffs(renderer.text_engine_mut(), &theme);

                        // Build and render scene
                        // SPEC-HAL-078 Stage 3: Pass active_layout_transitions for paint-time interpolation
                        // SPEC-HAL-078 FIX: transition_layer and active_layout_transitions now mutable
                        // SPEC-HAL-021 Stage 5: transition_layer.advance() ran BEFORE event routing.
                        let frame_time_ms = ticker.frame_time_ms(frame_time.now);
                        let frame_dt = frame_time.dt.as_secs_f32();
                        // Take pending focus reveal for post-layout scroll adjustment
                        let pending_focus_reveal = event_router.take_pending_focus_reveal();
                        geometry_effect_checkpoint(
                            &mut widget_tree,
                            &mut event_router,
                            interaction_domains.primary_state_mut(),
                            Some((&active_layout_transitions, &transition_layer)),
                            pending_focus_reveal,
                        );
                        // SPEC-HAL-078 Stage 0: Swap layout transition geometry buffers.
                        // begin_layout_transition_frame() clears the current-frame geometry
                        // map and moves it to previous. Without this, the map grows unboundedly
                        // (~69 entries per frame) and collect_rect_change_candidates() becomes
                        // O(total_frames × widgets), causing linear FPS decay.
                        widget_tree.begin_layout_transition_frame();

                        let build_scene_start = Instant::now();
                        let active_drag = None;
                        let active_drag_present = interaction_domains
                            .primary_state()
                            .drag_drop
                            .session()
                            .is_some();
                        let focused_widget = interaction_domains.primary_state().focus_manager.focused();
                        let keyboard_mode = interaction_domains.primary_state().keyboard_mode;
                        let any_pointer_captured = interaction_domains
                            .primary_state()
                            .pointer_capture_manager
                            .is_any_captured();
                        let tooltip_suppressed = should_suppress_tooltips(
                            &widget_tree,
                            keyboard_mode,
                            any_pointer_captured,
                            active_drag_present,
                        );

                        let visible_tooltip_target = advance_tooltip_manager(
                            &mut tooltip_manager,
                            last_pointer_pos,
                            frame_dt,
                            frame_time_ms,
                            tooltip_suppressed,
                        );
                        if tooltip_manager.needs_tick() {
                            ticker.notify_reason(FrameReason::Timer);
                            animation_needed = true;
                        }
                        let tooltip_render = TooltipSceneInput::Managed {
                            visible_target: visible_tooltip_target.as_ref(),
                            pointer: last_pointer_pos,
                            viewport: RectF::new(0.0, 0.0, constraints.max_width, constraints.max_height),
                        };

                        // SPEC-HAL-161: Production frame path must enforce the
                        // same no-signal-delivery critical section as run_single_frame().
                        let startup_ready = if !primary_visible && renderer.target_has_active_extent(base_surface_id) {
                            let ready = app_root.startup_ready().unwrap_or_else(|error| {
                                panic!("SPEC-HAL-018 §16: startup readiness failed: {error}")
                            });
                            if ready {
                                widget_tree.mark_paint_dirty(active_root);
                            }
                            ready
                        } else {
                            false
                        };
                        required_text_faults.retain_live_surfaces(|surface| {
                            compositor.surface_visibility(surface).is_some()
                        });
                        let attempt_id = frame_attempts.next();
                        let mut frame_recorder = app_root.context.frame_realization_observer()
                            .map(|_| AppFrameRecorder::new(
                                attempt_id,
                                compositor.snapshot_multi().iter().map(|surface| surface.id),
                            ));
                        let _frame_critical_section = FrameCriticalSectionGuard::enter();
                        let mut presentation_frame = custom_render_presentation_bindings.begin_frame();
                        let mut tooltip_triggers = Vec::new();
                        let custom_render_target = if renderer.target_has_active_extent(base_surface_id) {
                            Some(
                                renderer
                                    .custom_render_target_snapshot(base_surface_id)
                                    .unwrap_or_else(|error| {
                                        panic!(
                                            "SPEC-HAL-266A: base target snapshot failed: {error}"
                                        )
                                    })
                                    .with_app_frame_attempt(attempt_id),
                            )
                        } else {
                            widget_tree.withdraw_inactive_plot_surface(base_surface_id);
                            None
                        };
                        let scene_scale_factor = custom_render_target
                            .map_or(scale, CustomRenderTargetSnapshot::scale_factor);
                        let native_layout_trace_prebuild = tracing::enabled!(
                            target: "halcyon::native_layout_transition_pacer", tracing::Level::TRACE
                        ).then(|| (transition_layer.has_active_animations(), animation_needed));
                        let debug_outlines = app_root.context.debug_outlines_enabled();
                        let scene_outcome = build_canonical_scene_reusing(
                            &mut widget_tree,
                            active_root,
                            constraints,
                            &theme,
                            &mut renderer,
                            &icon_registry,
                            frame_time_ms,
                            frame_dt,
                            &mut transition_layer,
                            &mut active_layout_transitions,
                            pending_focus_reveal,
                            scene_scale_factor,
                            custom_render_target,
                            presentation_frame.preparation(),
                            Some(&mut app_root.context.signals),
                            active_drag,
                            any_pointer_captured,
                            &mut tooltip_triggers,
                            tooltip_render,
                            focused_widget,
                            keyboard_mode,
                            None,
                            !runtime_child_windows.is_empty(),
                            &mut recycled_primary_scene,
                            &mut retained_scene_cache,
                            Some(GestureSceneAccess {
                                domains: &mut interaction_domains,
                                window: WindowId::PRIMARY,
                                router: &mut event_router,
                                fusion: &mut input_fusion,
                            }),
                            Some(prepare_canonical_sdf_materials),
                            app_root.context.flat_viewport3d_transfers.as_deref_mut()
                                .map(|owner| (owner, Some(attempt_id))),
                            debug_outlines,
                        );
                        resize_profiler::add_build_scene_time_us(build_scene_start.elapsed().as_micros() as u64);
                        let primary_geometry_ready = !scene_outcome.needs_next_frame;
                        let plot_pending = scene_outcome.plot_evidence.iter()
                            .any(|plot| plot.pending_surface() == Some(base_surface_id));
                        let primary_output_ready = primary_geometry_ready
                            && !scene_outcome.material_pending && !plot_pending;
                        if plot_pending {
                            app_root.context.ui_scale.set_output(base_surface_id, UiScaleTargetOutput::Pending);
                        }
                        if !primary_geometry_ready {
                            pending_render = true;
                            if !primary_visible || primary_inactive {
                                if let Some(wake) = retained_scene_cache.image_wake.as_ref() {
                                    let _ = wake.send_event(());
                                }
                            }
                            ticker.notify_reason(FrameReason::Animation);
                            animation_needed = true;
                            if renderer.target_has_active_extent(base_surface_id) {
                                app_root.context.ui_scale.set_output(base_surface_id, UiScaleTargetOutput::Pending);
                            }
                            if runtime_child_windows.is_empty() {
                                drop(_frame_critical_section);
                                if let Some(mut recorder) = frame_recorder {
                                    recorder.unavailable(AppFrameCompileOutcome::LayoutDeferred);
                                    app_root.context.frame_realization_observer().unwrap()
                                        .publish(recorder.finish());
                                }
                                return;
                            }
                        }
                        if scene_outcome.material_pending {
                            pending_render = true;
                            window.request_redraw();
                            ticker.notify_reason(FrameReason::Forced);
                            app_root.context.ui_scale.set_output(base_surface_id, UiScaleTargetOutput::Pending);
                        }


                        // SPEC-HAL-260: Apply deferred focus + capture from layout phase.
                        if primary_geometry_ready {
                        scale_geometry_pending = false;
                        #[cfg(target_arch = "wasm32")]
                        { browser.geometry_pending = false; }
                        app_root.context.ui_scale.set_target(
                            base_surface_id, platform_density,
                            (physical_size.width, physical_size.height), scale_factor,
                            app_root.context.ui_scale.status(Some(base_surface_id)).target.unwrap().output,
                        );
                        apply_deferred_focus_requests(
                            &mut widget_tree, &mut event_router,
                            interaction_domains.primary_state_mut(), renderer.text_engine_mut(),
                        );
                        }
                        #[cfg(target_arch = "wasm32")]
                        if let Some(choice) = browser_text.as_ref().and_then(|text| text.choice()) {
                            let root = app_root.active_input_root_node();
                            let live = event_router.current_host_choice(
                                &widget_tree, root, interaction_domains.primary_state(), WindowId::PRIMARY,
                            );
                            choice.retain(live);
                            if primary_geometry_ready {
                                choice.synchronize(&widget_tree, root, compositor.viewport());
                            } else {
                                choice.clear(&widget_tree);
                            }
                        }
                        #[cfg(target_os = "ios")]
                        ios_choice.retain(event_router.current_host_choice(
                            &widget_tree, app_root.active_input_root_node(),
                            interaction_domains.primary_state(), WindowId::PRIMARY,
                        ));
                        for child in runtime_child_windows.values() {
                            let size = child.physical_size;
                            let output = if size.width == 0 || size.height == 0 {
                                UiScaleTargetOutput::Inactive
                            } else {
                                app_root.context.ui_scale.status(Some(child.surface_id)).target
                                    .map_or(UiScaleTargetOutput::Pending, |target| target.output)
                            };
                            app_root.context.ui_scale.set_target(
                                child.surface_id, child.platform_density,
                                (size.width, size.height), child.scale_factor, output,
                            );
                        }

                        if primary_output_ready {
                            let tooltip_hover_pending = publish_tooltip_triggers(
                                &mut tooltip_manager, tooltip_triggers, last_pointer_pos,
                            );
                            if !tooltip_suppressed && (tooltip_hover_pending || tooltip_manager.needs_tick()) {
                                ticker.notify_reason(FrameReason::Timer);
                                animation_needed = true;
                            }
                        }

                        // Recompute animation_needed AFTER event routing + build_scene.
                        // Widget state may have changed (e.g. capture entered, zone switched),
                        // and layout can set a new smooth-scroll target.
                        if widget_tree.any_widget_needs_update()
                            || widget_tree.any_scroll_needs_animation()
                            || transition_layer.has_active_animations()
                            || retained_scene_cache.presentation.as_ref().is_some_and(|runtime| runtime.needs_reconciliation())
                        {
                            animation_needed = true;
                        }

                        if let Some((prebuild_timeline, prebuild_demand)) = native_layout_trace_prebuild {
                            if native_layout_trace_last_attempt == 0 {
                                let adapter = renderer.gpu_resources().adapter.get_info();
                                tracing::trace!(target: "halcyon::native_layout_transition_pacer",
                                    event = "adapter", attempt_sequence = attempt_id.sequence(),
                                    backend = ?adapter.backend, name = %adapter.name);
                            }
                            trace_native_layout_transition_members(
                                "postbuild", attempt_id.sequence(), frame_number,
                                &widget_tree, &active_layout_transitions, &transition_layer,
                                primary_output_ready.then_some(&retained_scene_cache.interpolated_rects),
                            );
                            tracing::trace!(target: "halcyon::native_layout_transition_pacer",
                                event = "frame", attempt_sequence = attempt_id.sequence(), frame_number,
                                layout_epoch_known = cfg!(debug_assertions),
                                layout_epoch = {
                                    #[cfg(debug_assertions)] { current_layout_epoch() }
                                    #[cfg(not(debug_assertions))] { 0u64 }
                                },
                                prebuild_timeline, prebuild_demand,
                                timeline_active = transition_layer.has_active_animations(),
                                widget_active = widget_tree.any_widget_needs_update(),
                                scroll_active = widget_tree.any_scroll_needs_animation(),
                                presentation_active = retained_scene_cache.presentation.as_ref()
                                    .is_some_and(|runtime| runtime.needs_reconciliation()),
                                tooltip_active = tooltip_manager.needs_tick(),
                                capture_active = any_pointer_captured,
                                continuous_input = event_router.continuous_frames_requested(),
                                animation_needed, pending_render, primary_visible,
                                geometry_ready = primary_geometry_ready,
                                material_pending = scene_outcome.material_pending, plot_pending,
                                visual_changed = scene_outcome.visual_changed,
                                scene_built = scene_outcome.scene.is_some(),
                                physical_w = physical_size.width, physical_h = physical_size.height,
                                scale = f64::from(scale));
                        }

                        if primary_output_ready {
                            if retained_scene_cache.admit_sdf_materials_after_paint(
                                &mut renderer,
                                &widget_tree,
                            ) {
                                // Actual staged registration/retirement work needs
                                // another ordinary frame, not animation or dirty Paint.
                                pending_render = true;
                                window.request_redraw();
                            }
                        }

                        let should_present = (primary_output_ready && scene_outcome.visual_changed)
                            || !runtime_child_windows.is_empty();
                        let should_compile = should_present || scene_outcome.material_pending;
                        if !should_compile {
                            drain_requested_images_for_reused_scene(&mut renderer);
                        }
                        if should_compile {
                            if primary_output_ready && renderer.target_has_active_extent(base_surface_id) {
                                app_root.context.ui_scale.set_output(base_surface_id,
                                    UiScaleTargetOutput::Unavailable(UiScaleTargetFailure::OutputNotProduced));
                            }
                            for child in runtime_child_windows.values() {
                                let size = child.physical_size;
                                if size.width > 0 && size.height > 0
                                    && renderer.target_has_active_extent(child.surface_id)
                                {
                                    app_root.context.ui_scale.set_output(child.surface_id,
                                        UiScaleTargetOutput::Unavailable(UiScaleTargetFailure::OutputNotProduced));
                                }
                            }
                            let scene = if primary_output_ready { Some(scene_outcome
                                .scene
                                .expect("presented frame must produce a scene")) } else { None };
                        // ============================================================
                        // SPEC-HAL-083 Phase-4/16: Scene Diff + SceneCache at UI→Render Handoff
                        // Compute identity-based diff, then update the CPU-only scene cache.
                        // ============================================================
                        if let Some(scene) = scene.as_ref() {
                        let (current_keys, delta) =
                            compute_scene_diff_for_cache(prev_scene_keys.as_ref(), &scene, &scene_cache);

                        #[cfg(debug_assertions)]
                        {
                            // Log if env flag set (check every frame is fine for debug)
                            if std::env::var("HALCYON_TRACE_SCENE_DIFF").is_ok() && !delta.is_empty()
                            {
                                tracing::debug!(
                                    "SPEC-HAL-083 SceneDiff: +{} -{} ~{}",
                                    delta.inserts.len(),
                                    delta.removes.len(),
                                    delta.updates.len()
                                );
                            }

                            // SPEC-HAL-083 Phase-11: Identity consumption dry-run
                            // Logs detailed identity changes when HALCYON_TRACE_SCENE_IDENTITY=1
                            trace_identity_changes(&delta, &current_keys);

                            // SPEC-HAL-083 Phase-12: Identity stability assertions
                            // Verifies stable keys maintain widget affinity across frames
                            assert_identity_stability(&delta, scene.key_widget_map());
                        }

                        // SPEC-HAL-083 Phase-16: Dispatch cache operations after diff, before render.
                        dispatch_cache_operations(
                            SceneCacheExecutionMode::Enabled,
                            &mut cache_consumers,
                            &delta,
                            &scene,
                            &mut scene_cache,
                        );

                        prev_scene_keys = Some(current_keys);
                        }

                        // SPEC-HAL-081B + SPEC-HAL-163: Build phase — consume scene to produce DrawPlan
                        // Multi-surface path via snapshot_multi() and build_multi()
                        let surface_stack = compositor.snapshot_multi();

                        // ============================================================
                        // SPEC-HAL-163: Per-surface scene ownership (INV-SCENE-001)
                        // ============================================================
                        // INVARIANT: SceneGraphs must NEVER be cloned across surfaces.
                        // Any reintroduction of `scene.clone()` here is an invariant violation.
                        //
                        // Enforcement: Primary surface receives scene via Option::take() (move).
                        // All other surfaces receive SceneGraph::new() (empty, valid per INV-SCENE-005).
                        // ============================================================
                        let mut surface_scenes = std::collections::HashMap::new();
                        let mut scene_slot = scene;
                        for surface_desc in surface_stack.iter() {
                            if plot_pending && surface_desc.id == base_surface_id {
                                continue;
                            }
                            let surface_scene = if surface_desc.id == base_surface_id {
                                scene_slot
                                    .take()
                                    .unwrap_or_else(crate::core::scene::SceneGraph::new)
                            } else if let Some((
                                child_winit_id,
                                child_size,
                                child_window_id,
                                parent_window_id,
                                title,
                                scale_factor,
                                edit_buffer,
                                hovered_action,
                                armed_action,
                            )) = runtime_child_windows
                                .iter()
                                .find(|(_, child)| child.surface_id == surface_desc.id)
                                .map(|(child_winit_id, child_window)| {
                                    (
                                        *child_winit_id,
                                        child_window.physical_size,
                                        child_window.window_id,
                                        child_window.parent_window_id,
                                        child_window.title.clone(),
                                        child_window.scale_factor,
                                        child_window.edit_buffer.clone(),
                                        child_window.hovered_action,
                                        child_window.armed_action,
                                    )
                                })
                            {
                                let child_bounds = RectF::new(
                                    0.0,
                                    0.0,
                                    child_size.width as f32 / scale_factor,
                                    child_size.height as f32 / scale_factor,
                                );
                                let mut child_scene_builder =
                                    SceneBuilder::with_scale_factor(scale_factor);
                                child_scene_builder
                                    .set_clear_color(theme.colors.surfaces.base0.into());
                                let child_window_state = ChildWindowSceneState {
                                    window_id: child_window_id,
                                    parent_window_id,
                                    title,
                                    bounds: child_bounds,
                                    edit_buffer,
                                    hovered_action,
                                    armed_action,
                                };
                                let mut action_regions = Vec::new();
                                {
                                    let text_engine = renderer.text_engine_mut();
                                    let scene = &mut child_scene_builder
                                        as &mut dyn crate::core::paint::PaintSink;
                                    let _ = app_root.paint_child_window_scene_modal_first(
                                        &child_window_state,
                                        &theme,
                                        text_engine,
                                        scene,
                                        &mut action_regions,
                                    );
                                }
                                if let Some(child) =
                                    runtime_child_windows.get_mut(&child_winit_id)
                                {
                                    child.action_regions = action_regions;
                                }
                                child_scene_builder.build()
                            } else {
                                let mut child_scene = crate::core::scene::SceneGraph::new();
                                child_scene.clear_color =
                                    theme.colors.surfaces.level2.into();
                                child_scene
                            };
                            surface_scenes.insert(surface_desc.id, surface_scene);
                        }

                        // SPEC-HAL-295: Process deferred texture registrations.
                        // Admitted producers queue them through their declared publication
                        // lifecycle. Drain before compile so the renderer knows about new textures.
                        renderer.drain_pending_image_registrations();

                        let draw_plan_start = Instant::now();
                        let fc = renderer.frame_counter();
                        let mut image_occurrences = presentation_frame.begin_materialization(fc, Some(attempt_id));
                        let surface_scale_factors: std::collections::HashMap<_, _> =
                            surface_stack
                                .iter()
                                .map(|desc| (desc.id, renderer.scale_factor(desc.id)))
                                .collect();
                        let draw_plan = match draw_plan_builder
                            .build_multi_with_presentation_bindings(
                            &surface_scenes,
                            surface_stack,
                            renderer.mesh_cache(),
                            &mut image_occurrences,
                            |surface_id| {
                                surface_scale_factors
                                    .get(&surface_id)
                                    .copied()
                                    .unwrap_or(1.0)
                            },
                            fc,
                        ) {
                            Ok(plan) => plan,
                            Err(error) => {
                                tracing::error!(%error, "DrawPlan Build refused");
                                return;
                            }
                        };
                        if primary_output_ready {
                        recycled_primary_scene = surface_scenes
                            .remove(&base_surface_id)
                            .map(SceneGraph::into_recycled_storage);
                        }
                        let draw_plan_us = draw_plan_start.elapsed().as_micros();
                        resize_profiler::add_draw_plan_time_us(draw_plan_us as u64);

                        // SPEC-HAL-081B: Compile phase — GPU buffer uploads (multi-target)
                        let compile_start = Instant::now();
                        let guarded_plan = SdfFramePlan::new(
                            draw_plan,
                            retained_scene_cache.sdf_scene_custody.clone(),
                        );
                        let compiled = if primary_output_ready {
                            renderer.compile_sdf_frame_with_presentation_bindings(
                                guarded_plan, None, image_occurrences.freeze(),
                            )
                        } else {
                            let surfaces = compositor.snapshot_multi().iter()
                                .filter(|surface| surface.id != base_surface_id)
                                .map(|surface| surface.id).collect();
                            renderer.compile_sdf_frame_with_presentation_bindings(
                                guarded_plan, Some(&surfaces), image_occurrences.freeze(),
                            )
                        };
                        let mut compiled_frame = None;
                        let mut compile_attempt = CompiledAppAttempt {
                            id: attempt_id, plots: scene_outcome.plot_evidence,
                            recorder: frame_recorder.take(), primary_output_ready,
                            startup_ready, should_present, render_time: frame_time.now,
                            build_scene_started: build_scene_start, compile_started: compile_start, draw_plan_us,
                        };
                        match compiled {
                            Ok(crate::renderer::RendererCompileOutcome::Ready(frame)) => {
                                compiled_frame = Some(frame);
                            }
                            Ok(crate::renderer::RendererCompileOutcome::Pending(identity)) => {
                                if let Some(recorder) = &mut compile_attempt.recorder {
                                    recorder.unavailable(AppFrameCompileOutcome::Pending(identity.clone()));
                                }
                                suspended_app_compile = Some(SuspendedAppCompile {
                                    identity: identity.clone(), attempt: compile_attempt,
                                });
                                let wake = event_loop_proxy.clone();
                                identity.on_completed(move || { let _ = wake.send_event(()); });
                                drop(_frame_critical_section);
                                if let Some(waiting) = &suspended_app_compile {
                                    if let Some(recorder) = &waiting.attempt.recorder {
                                        if let Some(observer) = app_root.context.frame_realization_observer() {
                                            observer.publish(recorder.snapshot());
                                        }
                                    }
                                }
                                return;
                            }
                            Ok(crate::renderer::RendererCompileOutcome::NoTargets) => {
                                // Frame skipped (no registered targets)
                                if let Some(recorder) = &mut compile_attempt.recorder {
                                    recorder.unavailable(AppFrameCompileOutcome::NoTargets);
                                }
                            }
                            Err(e) => {
                                tracing::error!("Multi-surface compile error: {:?}", e);
                                if let Some(recorder) = &mut compile_attempt.recorder {
                                    recorder.unavailable(AppFrameCompileOutcome::Failed(e));
                                }
                            }
                        }
                        drop(_frame_critical_section);
                        if let Some(frame) = compiled_frame {
                            finish_compiled_app_attempt(
                                &mut renderer, frame, &mut compile_attempt, window.as_ref(),
                                base_surface_id, &mut primary_visible, &mut required_text_faults,
                                &mut retained_scene_cache, &mut app_root.context,
                            );
                        }
                        frame_recorder = compile_attempt.recorder.take();
                        } else {
                            drop(_frame_critical_section);
                        }

                        required_text_faults.emit_diagnostics();
                        if should_present {
                            ticker.mark_rendered(frame_time.now);
                            frame_number += 1;

                            // HAL_PROFILE_RESIZE: Count completed frames
                            resize_profiler::inc_frame();
                        }
                        #[cfg(feature = "test-harness")]
                        if let Some(recorder) = frame_recorder.as_mut() {
                            recorder.observe_submitted_hud_for_test_harness(&renderer);
                        }
                        if let Some(recorder) = frame_recorder {
                            let receipt = recorder.finish();
                            if tracing::enabled!(target: "halcyon::native_layout_transition_pacer", tracing::Level::TRACE) {
                                let output = receipt.surface(base_surface_id);
                                tracing::trace!(target: "halcyon::native_layout_transition_pacer",
                                    event = "output", attempt_sequence = attempt_id.sequence(), frame_number,
                                    compiled = should_compile, should_present,
                                    output_produced = output.is_some_and(|s| s.output_produced()),
                                    submitted = output.is_some_and(|s| s.submitted()),
                                    presented = output.is_some_and(|s| s.presented_called()));
                            }
                            #[cfg(target_os = "ios")]
                            tracing::debug!(?receipt, "iOS canonical frame realization");
                            app_root.context.frame_realization_observer().unwrap()
                                .publish(receipt);
                        }
                        native_layout_trace_last_attempt = attempt_id.sequence();

                        // Adaptive pacing: update EMA of frame cost
                        #[cfg(target_os = "linux")]
                        {
                            let cost_ms = frame_start.elapsed().as_secs_f64() * 1000.0;
                            linux_frame_cost_ema_ms = Some(match linux_frame_cost_ema_ms {
                                Some(ema) => ema * 0.8 + cost_ms * 0.2,
                                None => cost_ms,
                            });
                        }
                    }
                    WinitEvent::WindowEvent {
                        window_id,
                        event: win_event,
                    } => {
                        if runtime_child_windows.contains_key(&window_id) {
                            pending_render = true;
                            ticker.notify_reason(FrameReason::Input);
                            let mut response =
                                None::<crate::core::signal_bus::SignalPayload>;

                            match win_event {
                                WinitWindowEvent::CloseRequested => {
                                    response =
                                        Some(crate::core::signal_bus::SignalPayload::DialogCancel);
                                }
                                WinitWindowEvent::ScaleFactorChanged {
                                    scale_factor: new_scale_factor,
                                    ..
                                } => {
                                    if let Some(child) = runtime_child_windows.get_mut(&window_id) {
                                        child.platform_density = new_scale_factor as f32;
                                        child.scale_factor = crate::utils::coords::effective_scale_factor(
                                            child.platform_density,
                                            app_root.context.ui_scale.admitted().get(),
                                        ).expect("child DPI cannot represent admitted App UI scale");
                                        if let Some((x, y)) = child.physical_cursor_pos {
                                            child.last_cursor_pos = crate::utils::coords::physical_xy_to_logical_point(
                                                x, y, child.scale_factor.into(),
                                            );
                                        }
                                        child.action_regions.clear();
                                        child.hovered_action = None;
                                        child.armed_action = None;
                                        child.window.set_cursor(crate::core::event::cursor_to_winit(
                                            crate::core::event::CursorIcon::Default,
                                        ));
                                        renderer.set_target_scale_factor(child.surface_id, child.scale_factor, false);
                                        let size = child.window.inner_size();
                                        child.physical_size = size;
                                        if let Err(error) = renderer.resize_render_target(
                                            child.surface_id, (size.width, size.height),
                                        ) {
                                            tracing::error!(%error, "child target DPI resize failed");
                                            app_root.context.ui_scale.set_output(child.surface_id,
                                                UiScaleTargetOutput::Unavailable(UiScaleTargetFailure::InvalidMetrics));
                                        }
                                        let logical_w = size.width as f32 / child.scale_factor;
                                        let logical_h = size.height as f32 / child.scale_factor;
                                        compositor.set_surface_bounds(
                                            child.surface_id,
                                            RectF::new(0.0, 0.0, logical_w, logical_h),
                                        );
                                        child.window.request_redraw();
                                        window.request_redraw();
                                    }
                                }
                                WinitWindowEvent::Resized(size) => {
                                    if size.width > 0 && size.height > 0 {
                                        if let Some(child) =
                                            runtime_child_windows.get_mut(&window_id)
                                        {
                                            child.physical_size = size;
                                            if let Err(error) = renderer.resize_render_target(
                                                child.surface_id,
                                                (size.width, size.height),
                                            ) {
                                                tracing::error!(%error, "child target resize failed");
                                                app_root.context.ui_scale.set_output(child.surface_id,
                                                    UiScaleTargetOutput::Unavailable(UiScaleTargetFailure::InvalidMetrics));
                                            }
                                            let logical_w = size.width as f32 / child.scale_factor;
                                            let logical_h = size.height as f32 / child.scale_factor;
                                            child.action_regions.clear();
                                            child.hovered_action = None;
                                            child.armed_action = None;
                                            child.window.set_cursor(crate::core::event::cursor_to_winit(
                                                crate::core::event::CursorIcon::Default,
                                            ));
                                            compositor.set_surface_bounds(
                                                child.surface_id,
                                                RectF::new(0.0, 0.0, logical_w, logical_h),
                                            );
                                            child.window.request_redraw();
                                            window.request_redraw();
                                        }
                                    } else if let Some(child) = runtime_child_windows.get_mut(&window_id) {
                                        child.physical_size = size;
                                        if let Err(error) = renderer.resize_render_target(
                                            child.surface_id, (size.width, size.height),
                                        ) {
                                            tracing::error!(%error, "child target suspension failed");
                                        }
                                        child.action_regions.clear();
                                        child.hovered_action = None;
                                        child.armed_action = None;
                                        compositor.set_surface_bounds(child.surface_id, RectF::new(0.0, 0.0, 0.0, 0.0));
                                        app_root.context.ui_scale.set_target(
                                            child.surface_id, child.platform_density,
                                            (size.width, size.height), child.scale_factor,
                                            UiScaleTargetOutput::Inactive,
                                        );
                                        window.request_redraw();
                                    }
                                }
                                WinitWindowEvent::KeyboardInput { event: key_event, .. } => {
                                    if key_event.state == winit::event::ElementState::Pressed
                                        && !key_event.repeat
                                    {
                                        if let Some(child) =
                                            runtime_child_windows.get_mut(&window_id)
                                        {
                                            match &key_event.logical_key {
                                                Key::Named(NamedKey::Escape) => {
                                                    response = Some(
                                                        crate::core::signal_bus::SignalPayload::DialogCancel,
                                                    );
                                                }
                                                Key::Named(NamedKey::Enter) => {
                                                    response = Some(
                                                        crate::core::signal_bus::SignalPayload::DialogConfirm {
                                                            value: Some(child.edit_buffer.clone()),
                                                        },
                                                    );
                                                }
                                                Key::Named(NamedKey::Backspace) => {
                                                    child.edit_buffer.pop();
                                                    child.window.request_redraw();
                                                    window.request_redraw();
                                                }
                                                key => {
                                                    if let Some(ch) = child_text_key(key) {
                                                        child.edit_buffer.push(ch);
                                                        child.window.request_redraw();
                                                        window.request_redraw();
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                WinitWindowEvent::CursorMoved { position, .. } => {
                                    if let Some(child) = runtime_child_windows.get_mut(&window_id) {
                                        child.physical_cursor_pos = Some((position.x, position.y));
                                        child.last_cursor_pos = crate::utils::coords::physical_xy_to_logical_point(
                                            position.x, position.y, child.scale_factor.into(),
                                        );
                                        let hovered_action = child
                                            .action_regions
                                            .iter()
                                            .rev()
                                            .find(|region| region.rect.contains(child.last_cursor_pos))
                                            .map(|region| region.action);
                                        if child.hovered_action != hovered_action {
                                            child.hovered_action = hovered_action;
                                            let cursor = if hovered_action.is_some() {
                                                crate::core::event::CursorIcon::Pointer
                                            } else {
                                                crate::core::event::CursorIcon::Default
                                            };
                                            child.window.set_cursor(crate::core::event::cursor_to_winit(
                                                cursor,
                                            ));
                                            child.window.request_redraw();
                                            window.request_redraw();
                                        }
                                    }
                                }
                                WinitWindowEvent::CursorLeft { .. } => {
                                    if let Some(child) = runtime_child_windows.get_mut(&window_id) {
                                        child.hovered_action = None;
                                        child.armed_action = None;
                                        child.window.set_cursor(crate::core::event::cursor_to_winit(
                                            crate::core::event::CursorIcon::Default,
                                        ));
                                        child.window.request_redraw();
                                        window.request_redraw();
                                    }
                                }
                                WinitWindowEvent::MouseInput { state, button, .. } => {
                                    if button == winit::event::MouseButton::Left {
                                        if let Some(child) =
                                            runtime_child_windows.get_mut(&window_id)
                                        {
                                            let current_action = child
                                                .action_regions
                                                .iter()
                                                .rev()
                                                .find(|region| {
                                                    region.rect.contains(child.last_cursor_pos)
                                                })
                                                .map(|region| region.action);
                                            match state {
                                                winit::event::ElementState::Pressed => {
                                                    child.armed_action = current_action;
                                                    if current_action.is_some() {
                                                        child.window.request_redraw();
                                                        window.request_redraw();
                                                    }
                                                }
                                                winit::event::ElementState::Released => {
                                                    let armed_action = child.armed_action.take();
                                                    if armed_action.is_some() {
                                                        child.window.request_redraw();
                                                        window.request_redraw();
                                                    }
                                                    match (armed_action, current_action) {
                                                        (
                                                            Some(ChildWindowAction::Cancel),
                                                            Some(ChildWindowAction::Cancel),
                                                        ) => {
                                                            response = Some(
                                                                crate::core::signal_bus::SignalPayload::DialogCancel,
                                                            );
                                                        }
                                                        (
                                                            Some(ChildWindowAction::Confirm),
                                                            Some(ChildWindowAction::Confirm),
                                                        ) => {
                                                            response = Some(
                                                                crate::core::signal_bus::SignalPayload::DialogConfirm {
                                                                    value: Some(child.edit_buffer.clone()),
                                                                },
                                                            );
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                WinitWindowEvent::RedrawRequested => {
                                    window.request_redraw();
                                }
                                _ => {}
                            }

                            if let Some(payload) = response {
                                if let Some(child) = runtime_child_windows.remove(&window_id) {
                                        app_root.context.ui_scale.remove_target(child.surface_id);
                                    app_root.context.signal_bus.enqueue(
                                        crate::core::signal_bus::SignalEnvelope::window_to_window(
                                            child.window_id,
                                            child.parent_window_id,
                                            crate::core::signal_bus::SignalKind::Response,
                                            payload,
                                        ),
                                    );
                                    lifecycle.begin_window_teardown(child.window_id);
                                    lifecycle.finalize_window_teardown(child.window_id);
                                    compositor.destroy_surface(child.surface_id);
                                    required_text_faults.retire(child.surface_id);
                                    let _ = renderer.unregister_render_target(child.surface_id);
                                    window.request_redraw();
                                }
                            }

                            return;
                        }

                        // Track focus state
                        if let WinitWindowEvent::Focused(focused) = &win_event {
                            renderer.set_focused(*focused);
                            #[cfg(target_os = "macos")]
                            {
                                primary_os_focused = *focused;
                            }
                            if *focused {
                                #[cfg(target_os = "macos")]
                                {
                                    let cursor_rects_refreshed = crate::platform::relative_pointer_macos::refresh_cursor_rects_after_focus(window.as_ref());
                                    #[cfg(debug_assertions)]
                                    if let Some(recorder) = engine_conformance.as_ref() {
                                        recorder.record(
                                            "engine_cursor_rects_refreshed",
                                            serde_json::json!({"refreshed": cursor_rects_refreshed}),
                                        );
                                    }
                                    #[cfg(not(debug_assertions))]
                                    let _ = cursor_rects_refreshed;
                                }
                                window.request_redraw();
                            }
                        }

                        #[cfg(not(target_os = "linux"))]
                        if matches!(
                            &win_event,
                            WinitWindowEvent::Moved(_)
                                | WinitWindowEvent::ScaleFactorChanged { .. }
                                | WinitWindowEvent::Focused(true)
                        ) {
                            continuous_frame_pacer.set_refresh_rate_millihertz(
                                window
                                    .current_monitor()
                                    .and_then(|monitor| monitor.refresh_rate_millihertz()),
                            );
                        }

                        if let WinitWindowEvent::ScaleFactorChanged {
                            scale_factor: new_scale_factor,
                            ..
                        } = &win_event
                        {
                            pending_platform_density = Some(*new_scale_factor as f32);
                            pending_resize = Some(window.inner_size());
                            #[cfg(target_arch = "wasm32")]
                            { browser.geometry_pending = true; }
                            ticker.notify_reason(FrameReason::Forced);
                            window.request_redraw();
                        }

                        // Track modifier key state from ModifiersChanged events
                        if let WinitWindowEvent::ModifiersChanged(mods) = &win_event {
                            current_modifiers = convert_modifiers(&mods.state());
                            modifier_keys.observe_snapshot(current_modifiers);
                        }

                        // Track modifier key state from KeyboardInput events.
                        // Winit sends KeyboardInput BEFORE ModifiersChanged for modifier
                        // key releases, so we must update modifiers here to avoid stale
                        // state when processing subsequent pointer events.
                        if let WinitWindowEvent::KeyboardInput { event, .. } = &win_event {
                            current_modifiers = modifier_keys.update_key(
                                crate::platform::window::convert_physical_key(event.physical_key),
                                event.state == winit::event::ElementState::Pressed,
                            );
                        }
                        if matches!(&win_event, WinitWindowEvent::Focused(false)) {
                            modifier_keys.clear();
                            current_modifiers = Modifiers::default();
                        }

                        // Handle cursor movement
                        if let WinitWindowEvent::CursorMoved { position, .. } = &win_event {
                            last_physical_cursor_pos = Some((position.x, position.y));
                            resize_profiler::inc_mouse_move_event();
                            let new_pos = (
                                position.x as f32 / scale_factor,
                                position.y as f32 / scale_factor,
                            );
                            for halcyon_event in convert_window_event_at(
                                &win_event,
                                WindowId::PRIMARY,
                                scale_factor,
                                last_cursor_pos,
                                current_modifiers,
                                projected_touch_time.unwrap_or_else(Instant::now),
                            ) {
                                if let HalcyonEvent::RawInput(raw) = halcyon_event {
                                    if scale_geometry_pending || !deferred_scale_input.is_empty() {
                                        deferred_scale_input.push_back(DeferredAppInput::Raw(raw));
                                        ticker.notify_reason(FrameReason::Input);
                                        pending_render = true;
                                        continue;
                                    }
                                    let gate = EventRouter::relative_ingress_gate(
                                        interaction_domains.primary_state(),
                                    );
                                    observe_raw_geometry_allocation(
                                        &mut widget_tree,
                                        app_root.active_root_node(),
                                        &raw,
                                        scale_factor,
                                    );
                                    input_fusion.process_raw_with_gesture_sessions(
                                        raw,
                                        crate::core::event::InteractionDomainId::PRIMARY,
                                        &mut interaction_domains.primary_state_mut().gesture_registry,
                                        &widget_tree,
                                        gate.as_ref(),
                                        &mut fused_events,
                                    );
                                }
                            }
                            last_cursor_pos = new_pos;
                            ticker.notify_reason(FrameReason::Input);
                            pending_render = true;

                            #[cfg(target_os = "linux")]
                            {
                                if in_resize_burst {
                                    linux_continuous_redraw_latch = true;
                                }
                            }
                        } else {
                            for halcyon_event in convert_window_event(
                                &win_event,
                                WindowId::PRIMARY,
                                scale_factor,
                                last_cursor_pos,
                                current_modifiers,
                            ) {
                                if let HalcyonEvent::RawInput(mut raw) = halcyon_event {
                                    if let RawInputEvent::Key { key_code, modifiers, state, repeat, reservation, .. } = &mut raw {
                                        if let Some(observed) = crate::core::event::KeyboardKeyReservation::from_observed_key(
                                            *key_code, *modifiers, *state == crate::core::event::KeyState::Down, *repeat,
                                        ) {
                                            *reservation = Some(observed);
                                            window.request_redraw();
                                        }
                                    }
                                    if scale_geometry_pending || !deferred_scale_input.is_empty() {
                                        deferred_scale_input.push_back(DeferredAppInput::Raw(raw));
                                        ticker.notify_reason(FrameReason::Input);
                                        pending_render = true;
                                        continue;
                                    }
                                    let gate = EventRouter::relative_ingress_gate(
                                        interaction_domains.primary_state(),
                                    );
                                    observe_raw_geometry_allocation(
                                        &mut widget_tree,
                                        app_root.active_root_node(),
                                        &raw,
                                        scale_factor,
                                    );
                                    input_fusion.process_raw_with_gesture_sessions(
                                        raw,
                                        crate::core::event::InteractionDomainId::PRIMARY,
                                        &mut interaction_domains.primary_state_mut().gesture_registry,
                                        &widget_tree,
                                        gate.as_ref(),
                                        &mut fused_events,
                                    );
                                    ticker.notify_reason(FrameReason::Input);
                                    pending_render = true;

                                    #[cfg(target_os = "linux")]
                                    {
                                        if in_resize_burst {
                                            linux_continuous_redraw_latch = true;
                                        }
                                    }
                                }
                            }
                        }

                        match win_event {
                            WinitWindowEvent::CloseRequested => {
                                #[cfg(all(target_os = "macos", debug_assertions))]
                                if let Some(recorder) = engine_conformance.as_ref() {
                                    recorder.record(
                                        "engine_trigger",
                                        serde_json::json!({"trigger": "window_close"}),
                                    );
                                }
                                exit_primary_native_app(
                                    elwt,
                                    window.as_ref(),
                                    &mut event_router,
                                    &mut widget_tree,
                                    interaction_domains.primary_state_mut(),
                                    &mut input_fusion,
                                    #[cfg(all(target_os = "macos", debug_assertions))]
                                    engine_conformance.as_ref(),
                                    "window_close",
                                );
                            }
                            WinitWindowEvent::Resized(size) => {
                                // Resize event coalescing: store pending size, process once per frame
                                resize_profiler::inc_resize_event();
                                pending_resize = Some(size);
                                #[cfg(target_arch = "wasm32")]
                                { browser.geometry_pending = true; }
                                ticker.notify_reason(FrameReason::Forced);

                                // Linux: detect resize burst and enable frame pacing
                                #[cfg(target_os = "linux")]
                                {
                                    let now = Instant::now();
                                    let entering_burst = if let Some(last) = last_resize_time {
                                        now.duration_since(last).as_millis() < RESIZE_BURST_THRESHOLD_MS as u128
                                    } else {
                                        false
                                    };
                                    last_resize_time = Some(now);

                                    if entering_burst && !in_resize_burst {
                                        // Entering burst: set tick ONCE, AboutToWait owns it after
                                        in_resize_burst = true;
                                        next_frame_tick = Some(now + Duration::from_millis(16));
                                    } else if in_resize_burst {
                                        // Already in burst: do NOT touch next_frame_tick
                                        // AboutToWait owns tick advancement
                                    } else {
                                        // First resize event, process immediately
                                        window.request_redraw();
                                    }
                                }
                                #[cfg(not(target_os = "linux"))]
                                {
                                    window.request_redraw();
                                }
                            }
                            WinitWindowEvent::RedrawRequested => {}
                            _ => {}
                        }
                    }
                    #[cfg(target_os = "macos")]
                    WinitEvent::DeviceEvent {
                        event: winit::event::DeviceEvent::MouseMotion { delta },
                        ..
                    } => {
                        let gate =
                            EventRouter::relative_ingress_gate(interaction_domains.primary_state());
                        #[cfg(debug_assertions)]
                        if let (Some(recorder), Some(gate)) =
                            (engine_conformance.as_ref(), gate)
                        {
                            recorder.record(
                                "engine_device",
                                serde_json::json!({
                                    "delta": [delta.0, delta.1],
                                    "lease_id": gate.lease_id().get(),
                                    "focused": primary_os_focused,
                                    "window_scale": window.scale_factor(),
                                }),
                            );
                        }
                        let focused_window_id = if primary_os_focused {
                            interaction_domains.active_window()
                        } else {
                            None
                        };
                        if let Some(raw) =
                            crate::platform::relative_pointer_macos::relative_motion_from_device_event(
                                gate,
                                focused_window_id,
                                WindowId::PRIMARY,
                                delta,
                                Instant::now(),
                            )
                        {
                            input_fusion.process_raw_with_gesture_sessions(
                                raw,
                                crate::core::event::InteractionDomainId::PRIMARY,
                                &mut interaction_domains.primary_state_mut().gesture_registry,
                                &widget_tree,
                                gate.as_ref(),
                                &mut fused_events,
                            );
                            ticker.notify_reason(FrameReason::Input);
                            pending_render = true;
                        }
                    }
                    WinitEvent::NewEvents(StartCause::Init) => {
                        pending_render = true;
                        if primary_visible {
                            window.request_redraw();
                        }
                    }
                    WinitEvent::UserEvent(()) => {
                        // Standard Quit has already been drained at native ingress.
                        // Wake-only ingress for resource dependency changes.
                        pending_render = true;
                        ticker.notify_reason(FrameReason::Forced);
                        #[cfg(target_os = "ios")]
                        if let Some(reply) = ios_choice.take_reply() {
                            deferred_scale_input.push_back(DeferredAppInput::HostChoice(reply));
                        }
                    }
                    WinitEvent::AboutToWait => {
                        if !primary_visible {
                            return;
                        }
                        // Coalesced input redraw: at most one request_redraw per vsync cadence.
                        if pending_render {
                            pending_render = false;
                            window.request_redraw();
                            tracing::trace!(target: "halcyon::native_layout_transition_pacer",
                                event = "request", cause = "pending_render", frame_number,
                                last_attempt_sequence = native_layout_trace_last_attempt, animation_needed);
                        }

                        // Linux resize burst pacing: check for burst exit and manage frame timing
                        #[cfg(target_os = "linux")]
                        {
                            let now = Instant::now();

                            // Check if resize burst should exit (no resize event in 150ms)
                            if in_resize_burst {
                                if let Some(last) = last_resize_time {
                                    if now.duration_since(last).as_millis()
                                        >= RESIZE_BURST_EXIT_MS as u128
                                    {
                                        // Exit resize burst, return to normal mode
                                        in_resize_burst = false;
                                        next_frame_tick = None;
                                    }
                                }
                            }

                            // Compute needs_redraw including latched intent
                            let needs_redraw = pending_resize.is_some()
                                || linux_continuous_redraw_latch
                                || event_router.continuous_frames_requested()
                                || animation_needed;

                            // During resize burst, pace frames adaptively based on EMA frame cost
                            if in_resize_burst {
                                if needs_redraw {
                                    if let Some(tick) = next_frame_tick {
                                        if now >= tick {
                                            linux_redraw_pending = true;
                                            window.request_redraw();
                                            linux_continuous_redraw_latch = false;

                                            // Compute adaptive interval using EMA, ceil, clamp, quantize
                                            let interval_ms = if let Some(ema) = linux_frame_cost_ema_ms {
                                                let ideal = ema / RESIZE_TARGET_UTILIZATION;
                                                let ceiled = ideal.ceil() as u64;
                                                let clamped =
                                                    ceiled.clamp(RESIZE_MIN_INTERVAL_MS, RESIZE_MAX_INTERVAL_MS);
                                                // Quantize to stable band
                                                *RESIZE_INTERVAL_BANDS
                                                    .iter()
                                                    .find(|&&b| b >= clamped)
                                                    .unwrap_or(&RESIZE_MAX_INTERVAL_MS)
                                            } else {
                                                16 // Conservative default
                                            };
                                            // Advance from tick, not now (prevents drift)
                                            next_frame_tick = Some(tick + Duration::from_millis(interval_ms));
                                        }
                                    }
                                }
                                return;
                            }

                            // Not in burst: normal redraw scheduling
                            if needs_redraw {
                                linux_redraw_pending = true;
                                window.request_redraw();
                                linux_continuous_redraw_latch = false;
                            }
                            return;
                        }

                        // Non-Linux: continuous update/animation work is admitted only
                        // when its stable display-rate deadline is due. Input-driven
                        // continuous frames remain immediate and coalesce through winit.
                        #[cfg(not(target_os = "linux"))]
                        {
                            let continuous_input = event_router.continuous_frames_requested();
                            let pacer_due = !continuous_input
                                && continuous_frame_pacer.take_due(Instant::now(), animation_needed);
                            if continuous_input || pacer_due {
                                window.request_redraw();
                                tracing::trace!(target: "halcyon::native_layout_transition_pacer",
                                    event = "request", cause = if continuous_input { "continuous_input" } else { "pacer" },
                                    frame_number, last_attempt_sequence = native_layout_trace_last_attempt, animation_needed);
                            }
                        }
                    }
                    _ => {}
                }
            };
        #[cfg(target_arch = "wasm32")]
        {
            if browser_loop.install(browser_window.as_ref(), choice_overlay, event_handler).is_err() {
                tracing::error!("Browser input listener installation failed; App runtime not activated");
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut event_handler = event_handler;
            #[allow(deprecated)]
            event_loop.run(move |event, active| {
                event_handler(AppLoopEvent::Native(event), Some(active));
            }).unwrap();
        }
    }
}

#[cfg(debug_assertions)]
pub(crate) mod hal_pass_probe {
    use std::cell::RefCell;
    use std::collections::HashMap;

    thread_local! {
        static ACC: RefCell<HashMap<&'static str, (u32, u64)>> = RefCell::new(HashMap::new());
    }

    pub(crate) fn is_enabled() -> bool {
        static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ENABLED.get_or_init(|| std::env::var_os("HAL_PROFILE_LAYOUT_PASS").is_some())
    }

    pub(crate) fn reset() {
        ACC.with(|a| a.borrow_mut().clear());
    }

    pub(crate) fn record(type_name: &'static str, us: u64) {
        if !is_enabled() {
            return;
        }
        ACC.with(|a| {
            let mut m = a.borrow_mut();
            let e = m.entry(type_name).or_insert((0, 0));
            e.0 += 1;
            e.1 += us;
        });
    }

    pub(crate) fn dump(total_layout_us: u64) {
        if !is_enabled() {
            return;
        }
        ACC.with(|a| {
            let m = a.borrow();
            let mut rows: Vec<(&'static str, u32, u64)> =
                m.iter().map(|(k, v)| (*k, v.0, v.1)).collect();
            // Sort by call count descending.
            rows.sort_by(|x, y| y.1.cmp(&x.1));
            let total_calls: u32 = rows.iter().map(|r| r.1).sum();
            eprintln!(
                "[HAL-PASS] layout_phase={:.1}ms total_layout_child_calls={}",
                total_layout_us as f64 / 1000.0,
                total_calls
            );
            for (name, count, incl_us) in rows.iter().take(8) {
                eprintln!(
                    "[HAL-PASS]   {:<30} calls={:<6} inclusive={:.1}ms",
                    name,
                    count,
                    *incl_us as f64 / 1000.0
                );
            }
        });
    }
}

#[cfg(test)]
mod cursor_application_tests {
    use super::*;
    use crate::core::event::{
        CursorIcon, Event, EventPhase, InteractionDomainId, KeyCode, KeyState, Modifiers,
        PhysicalKeyCode, PointerButton, PointerDevice, PointerEventKind, PointerId, RawButtonState,
        RawInputEvent, UiInteractionPolicy,
    };
    use crate::core::paint::TrackDisplayStyle;
    use crate::core::widget::{EventContext, Widget, WidgetDowncast};
    use crate::platform::font_manager_text_engine::FontManagerTextEngine;
    use crate::utils::id::WidgetInternalId;
    use crate::widgets::combo_box::ComboBox;
    use crate::widgets::screen_host::ScreenHost;
    use crate::widgets::slider::{Slider, ValueFieldSide};
    use crate::widgets::spin_box::SpinBox;
    use crate::widgets::tag_input::{
        TagCreationMode, TagDisplayMode, TagInput, TagInputPolicy, TagItem,
    };
    use crate::widgets::text_area::{TextArea, TextAreaConfig};
    use crate::widgets::text_edit::TextEdit;
    use crate::widgets::text_field::{TextField, TextFieldConfig};
    use web_time::Instant;

    struct Fixture {
        tree: WidgetTree,
        root: NodeId,
        app: AppRoot,
        router: EventRouter,
        domains: InteractionDomains,
        fusion: InputFusion,
        text: FontManagerTextEngine,
        retained: RetainedSceneTestHarness,
        icon: CursorIcon,
        visible: bool,
        output: Vec<(Option<bool>, Option<CursorIcon>)>,
        cursor_sender: Option<cursor_output::CursorOutputSender>,
    }
    impl Fixture {
        fn new(widget: Box<dyn Widget>, policy: UiInteractionPolicy) -> Self {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(widget, None, 0);
            Self::from_tree(tree, root, policy)
        }
        fn from_tree(tree: WidgetTree, root: NodeId, policy: UiInteractionPolicy) -> Self {
            let mut this = Self {
                tree,
                root,
                app: AppRoot::new(AppContext::new(Theme::dark()), root),
                router: EventRouter::new(),
                domains: AppConfig::default()
                    .with_ui_interaction_policy(policy)
                    .interaction_domains(),
                fusion: InputFusion::new(),
                text: FontManagerTextEngine::new(),
                retained: RetainedSceneTestHarness::new(),
                icon: CursorIcon::Default,
                visible: true,
                output: Vec::new(),
                cursor_sender: None,
            };
            this.frame();
            this
        }
        fn frame(&mut self) {
            self.retained.frame_with_appearance(
                &mut self.tree,
                self.root,
                Constraints::loose(Size::new(300.0, 120.0)),
                &Theme::dark(),
                &mut self.text,
                &crate::core::icon::IconRegistry::new(&[]),
                &self.domains,
                WindowId::PRIMARY,
            );
        }
        fn settle(&mut self, default: bool, relative: bool) {
            if let Some(sender) = &self.cursor_sender {
                publish_ui_cursor(Some(sender), &mut self.router, default, relative);
                return;
            }
            apply_event_router_cursor(&mut self.router, default, relative, |visible, icon| {
                self.output.push((visible, icon));
                if let Some(value) = visible {
                    self.visible = value;
                }
                if let Some(value) = icon {
                    self.icon = value;
                }
            });
        }
        fn batch(&mut self, raw: Vec<RawInputEvent>) -> usize {
            let mut inputs = Vec::new();
            for raw in raw {
                self.fusion.process_raw_with_gesture_sessions(
                    raw,
                    InteractionDomainId::PRIMARY,
                    &mut self.domains.primary_state_mut().gesture_registry,
                    &self.tree,
                    None,
                    &mut inputs,
                );
            }
            self.fusion.flush_with_gesture_sessions(&mut inputs);
            let count = inputs.len();
            let mut default = false;
            self.router.reset_cursor_request();
            for input in inputs {
                self.settle(
                    default,
                    EventRouter::relative_ingress_gate(self.domains.primary_state()).is_some(),
                );
                default = false;
                if !self.domains.should_route_event(input.event()) {
                    continue;
                }
                let Some(state) = self.domains.resolve_window_mut(input.event().window_id()) else {
                    continue;
                };
                if !prepare_session_input_for_app(&mut self.tree, &mut self.router, state, &input) {
                    continue;
                }
                default = cursor_default_event(
                    input.event(),
                    state.pointer_capture_manager.is_captured(PointerId::MOUSE),
                );
                if dispatch_session_input_to_app_root(
                    &mut self.app,
                    &mut self.tree,
                    &mut self.router,
                    state,
                    &input,
                    &mut self.text,
                ) {
                    continue;
                }
                if dispatch_engine_action(
                    input.event(),
                    &mut self.app.context.registry.binding_registry,
                    &mut self.router,
                    &mut self.tree,
                    self.root,
                    state,
                    &mut self.text,
                    None,
                ) {
                    continue;
                }
                self.router.route_session_input_event(
                    &mut self.tree,
                    input,
                    Some(self.root),
                    &mut self.text,
                    None,
                    state,
                    &mut self.app.context.registry.binding_registry,
                );
            }
            self.settle(
                default,
                EventRouter::relative_ingress_gate(self.domains.primary_state()).is_some(),
            );
            count
        }
        fn hover(&mut self, point: Point, expected: CursorIcon) {
            self.batch(vec![moved(point)]);
            assert_eq!(self.icon, expected, "pointer at {point:?}");
        }
        fn rect(&self) -> RectF {
            self.tree.get_absolute_paint_rect(self.root).unwrap()
        }
        fn assert_no_capture(&self) {
            let state = self.domains.primary_state();
            assert_eq!(state.focus_manager.focused(), None);
            assert_eq!(
                state.keyboard_mode,
                crate::core::event::KeyboardAuthorityMode::Navigation
            );
            assert!(!state.pointer_capture_manager.is_captured(PointerId::MOUSE));
        }
    }
    fn moved(position: Point) -> RawInputEvent {
        RawInputEvent::PointerMoved {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            device: PointerDevice::Mouse,
            position,
            delta: (1.0, 0.0),
        }
    }
    fn key(state: KeyState) -> RawInputEvent {
        RawInputEvent::Key {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            key_code: KeyCode::Shift,
            physical_key: PhysicalKeyCode::Unknown,
            reservation: None,
            state,
            repeat: false,
            modifiers: Modifiers::default(),
        }
    }
    fn button(position: Point, button: PointerButton, state: RawButtonState) -> RawInputEvent {
        RawInputEvent::PointerButton {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            device: PointerDevice::Mouse,
            button,
            state,
            position,
        }
    }
    struct ConsumeOutside {
        host: ScreenHost,
        consumed: Rc<Cell<usize>>,
    }
    impl Screen for ConsumeOutside {
        fn build<'a>(&'a mut self, _cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            &mut self.host
        }
        fn handle_input(&mut self, event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
            if matches!(event, FusedInputEvent::PointerMove { pos, .. } if pos.x > 300.0) {
                self.consumed.set(self.consumed.get() + 1);
                true
            } else {
                false
            }
        }
    }
    #[test]
    fn cursor_host_settles_real_fusion_batches_and_app_consumed_pointer_exits() {
        for policy in [
            UiInteractionPolicy::NavigationAndCapture,
            UiInteractionPolicy::PointerDriven,
        ] {
            for consume in [false, true] {
                let mut f = Fixture::new(Box::new(TextField::new().with_text("kept")), policy);
                let consumed = Rc::new(Cell::new(0));
                if consume {
                    f.app.push_screen(Box::new(ConsumeOutside {
                        host: ScreenHost::new(),
                        consumed: Rc::clone(&consumed),
                    }));
                }
                assert!(
                    f.batch(vec![
                        moved(Point::new(20.0, 10.0)),
                        key(KeyState::Down),
                        moved(Point::new(400.0, 10.0)),
                        key(KeyState::Up)
                    ]) >= 4
                );
                assert!(
                    f.output
                        .iter()
                        .any(|(_, icon)| *icon == Some(CursorIcon::Text))
                );
                assert_eq!(f.icon, CursorIcon::Default);
                assert_eq!(consumed.get(), usize::from(consume));
                f.output.clear();
                f.batch(vec![
                    moved(Point::new(20.0, 10.0)),
                    key(KeyState::Down),
                    key(KeyState::Up),
                ]);
                assert_eq!(f.icon, CursorIcon::Text);
                assert!(
                    !f.output
                        .iter()
                        .any(|(_, icon)| *icon == Some(CursorIcon::Default))
                );
                f.output.clear();
                f.batch(vec![
                    RawInputEvent::PointerWheel {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        device: PointerDevice::Mouse,
                        delta: crate::core::event::WheelDelta::Pixels(0.0, -1.0),
                        position: Point::new(20.0, 10.0),
                    },
                    key(KeyState::Down),
                    key(KeyState::Up),
                ]);
                assert_eq!(f.icon, CursorIcon::Text);
                assert!(f.output.is_empty());
                f.output.clear();
                f.batch(vec![key(KeyState::Down), key(KeyState::Up)]);
                assert!(f.output.is_empty());
                f.assert_no_capture();
                assert_eq!(
                    f.tree
                        .node(f.root)
                        .unwrap()
                        .widget
                        .as_any()
                        .downcast_ref::<TextField>()
                        .unwrap()
                        .text(),
                    "kept"
                );
            }
        }
    }
    #[test]
    fn cursor_editable_text_owners_exclude_disabled_read_only_and_scrollbar_gutters() {
        for policy in [
            UiInteractionPolicy::NavigationAndCapture,
            UiInteractionPolicy::PointerDriven,
        ] {
            for (enabled, read_only) in [(true, false), (true, true), (false, false)] {
                let mut field = TextField::new().with_text("kept");
                field.set_config_for_test(TextFieldConfig {
                    is_enabled: enabled,
                    is_read_only: read_only,
                    ..Default::default()
                });
                let mut f = Fixture::new(Box::new(field), policy);
                let expected = if enabled && !read_only {
                    CursorIcon::Text
                } else {
                    CursorIcon::Default
                };
                f.hover(Point::new(20.0, 10.0), expected);
                f.hover(Point::new(400.0, 10.0), CursorIcon::Default);
                f.assert_no_capture();
                let mut area = TextArea::new()
                    .with_text("long line of text ".repeat(100))
                    .with_fixed_height(120.0);
                area.set_config_for_test(TextAreaConfig {
                    is_enabled: enabled,
                    is_read_only: read_only,
                    fixed_height: Some(120.0),
                    ..Default::default()
                });
                let mut f = Fixture::new(Box::new(area), policy);
                let viewport = f
                    .tree
                    .node(f.root)
                    .unwrap()
                    .widget
                    .as_any()
                    .downcast_ref::<TextArea>()
                    .unwrap()
                    .debug_text_viewport_for_test();
                f.hover(Point::new(viewport.x + 2.0, viewport.y + 2.0), expected);
                f.hover(Point::new(299.0, 110.0), CursorIcon::Default);
                f.hover(Point::new(400.0, 10.0), CursorIcon::Default);
                f.assert_no_capture();
            }
            let mut f = Fixture::new(Box::new(TextEdit::with_text("editor")), policy);
            f.hover(Point::new(20.0, 10.0), CursorIcon::Text);
            f.hover(Point::new(400.0, 10.0), CursorIcon::Default);
            f.assert_no_capture();
        }
    }
    #[test]
    fn slider_value_field_first_click_selects_all_and_later_click_places_caret() {
        use crate::core::composite_text_edit::CompositeEditorId;
        use crate::core::event::KeyboardAuthorityMode;
        use crate::core::math::snap_to_physical;
        use crate::core::scene::{SceneNode, TextNode};
        use std::cell::Cell;
        use std::rc::Rc;

        fn collect(
            nodes: &[SceneNode],
            field: RectF,
            fields: &mut Vec<RectF>,
            texts: &mut Vec<TextNode>,
        ) {
            for node in nodes {
                match node {
                    SceneNode::RetainedFragment(fragment) => {
                        collect(&fragment.children, field, fields, texts)
                    }
                    SceneNode::Clip(clip) => collect(&clip.children, field, fields, texts),
                    SceneNode::Scroll(scroll) => collect(&scroll.children, field, fields, texts),
                    SceneNode::Layer(layer) => collect(&layer.children, field, fields, texts),
                    SceneNode::RoundedRect(rect)
                        if rect.z_index == crate::core::scene::LAYER_CONTENT && rect.rect == field =>
                    {
                        fields.push(rect.rect)
                    }
                    SceneNode::Text(text) => texts.push(text.clone()),
                    _ => {}
                }
            }
        }

        fn contains_local(nodes: &[SceneNode], local: &Arc<[SceneNode]>) -> bool {
            nodes.iter().any(|node| match node {
                SceneNode::RetainedFragment(fragment) => {
                    Arc::ptr_eq(&fragment.children, local) || contains_local(&fragment.children, local)
                }
                SceneNode::Clip(clip) => contains_local(&clip.children, local),
                SceneNode::Scroll(scroll) => contains_local(&scroll.children, local),
                SceneNode::Layer(layer) => contains_local(&layer.children, local),
                _ => false,
            })
        }

        fn editor_texts(f: &Fixture, id: &CompositeEditorId, field: RectF) -> Vec<TextNode> {
            let child = f
                .tree
                .composite_child(id)
                .expect("current sealed editor child");
            assert_eq!(f.tree.widget_id_for_node(child), Some(id.child()));
            assert!(f.tree.composite_child_presentation_visible(id.child()));
            let local = f
                .retained
                .local_fragment(id.child())
                .expect("active child paint");
            assert!(
                contains_local(&f.retained.cache.entries[&id.host()].composed, &local),
                "the real child's local Arc must participate in the host's composed scene"
            );
            let mut fields = Vec::new();
            let mut texts = Vec::new();
            collect(&local, field, &mut fields, &mut texts);
            assert!(
                fields.is_empty(),
                "the child does not duplicate the host chrome"
            );
            texts
        }

        fn width(f: &mut Fixture, text: &TextNode, source: &str) -> f32 {
            f.text
                .shape_bound_text(
                    source,
                    text.font_size,
                    text.binding.as_ref().expect("actual editor face binding"),
                )
                .expect("measure the actual displayed editor face")
                .width
        }

        let mut completed = 0;
        for policy in [
            UiInteractionPolicy::NavigationAndCapture,
            UiInteractionPolicy::PointerDriven,
        ] {
            for style in [
                TrackDisplayStyle::Track,
                TrackDisplayStyle::Bar,
                TrackDisplayStyle::Pill,
                TrackDisplayStyle::Radial,
            ] {
                for side in [ValueFieldSide::Left, ValueFieldSide::Right] {
                    for insertion_prefix in [None, Some(""), Some("42")] {
                        let changes = Rc::new(Cell::new(0));
                        let changed = Rc::clone(&changes);
                        let slider = Slider::new(0.0, 1000.0)
                            .with_value(42.0)
                            .with_value_display()
                            .with_label("Level")
                            .with_value_field_side(side)
                            .with_display_style(style)
                            .on_value_changed(move |_| changed.set(changed.get() + 1));
                        let mut f = Fixture::new(Box::new(slider), policy);
                        let owner = f.tree.widget_id_for_node(f.root).unwrap();
                        let composite = f
                            .tree
                            .node(f.root)
                            .unwrap()
                            .widget
                            .as_any()
                            .downcast_ref::<Slider>()
                            .unwrap()
                            .composite_id()
                            .cloned()
                            .expect("Slider installs its sealed TextField during tree construction");
                        let child = f
                            .tree
                            .composite_child(&composite)
                            .expect("installed editor child");
                        assert_eq!(composite.host(), owner);
                        assert_eq!(f.tree.widget_id_for_node(child), Some(composite.child()));
                        assert_eq!(f.tree.node(child).unwrap().parent, Some(f.root));
                        let child_rect = f
                            .tree
                            .get_absolute_paint_rect(child)
                            .expect("editor allocation");
                        let field_bounds = RectF::new(
                            snap_to_physical(child_rect.x, 1.0),
                            snap_to_physical(child_rect.y, 1.0),
                            snap_to_physical(child_rect.right(), 1.0)
                                - snap_to_physical(child_rect.x, 1.0),
                            snap_to_physical(child_rect.bottom(), 1.0)
                                - snap_to_physical(child_rect.y, 1.0),
                        );
                        let mut fields = Vec::new();
                        let mut texts = Vec::new();
                        collect(
                            &f.retained.local_fragment(owner).unwrap(),
                            field_bounds,
                            &mut fields,
                            &mut texts,
                        );
                        assert_eq!(
                            fields.len(),
                            1,
                            "actual host chrome for the sealed child allocation"
                        );
                        let field = fields[0];
                        assert!(
                            !f.tree
                                .composite_child_presentation_visible(composite.child())
                        );
                        assert_eq!(
                            f.tree.composite_editor_snapshot(&composite).unwrap().text,
                            "42.0"
                        );
                        let inactive = texts
                            .iter()
                            .find(|text| text.text == "42.0")
                            .expect("inactive host value");
                        assert!(inactive.backgrounds.is_empty());
                        eprintln!(
                            "SLIDER_TREE_EDIT_PROOF policy={policy:?} style={style:?} side={side:?} prefix={insertion_prefix:?} phase=inactive host={} child={} field={field:?}",
                            owner.0,
                            composite.child().0
                        );
                        let point = Point::new(field.x + 1.0, field.y + field.height * 0.5);
                        f.batch(vec![
                            button(point, PointerButton::Primary, RawButtonState::Pressed),
                            button(point, PointerButton::Primary, RawButtonState::Released),
                        ]);
                        assert_eq!(
                            f.domains.primary_state().focus_manager.focused(),
                            Some(owner)
                        );
                        assert_eq!(
                            f.domains.primary_state().keyboard_mode,
                            KeyboardAuthorityMode::Capture
                        );
                        assert!(
                            !f.domains
                                .primary_state()
                                .pointer_capture_manager
                                .is_captured(PointerId::MOUSE)
                        );
                        let slider = f
                            .tree
                            .node(f.root)
                            .unwrap()
                            .widget
                            .as_any()
                            .downcast_ref::<Slider>()
                            .unwrap();
                        assert_eq!(slider.value(), 42.0);
                        assert!(!slider.state().active);
                        assert_eq!(changes.get(), 0);
                        f.frame();
                        let entered = f.tree.composite_editor_snapshot(&composite).unwrap();
                        eprintln!(
                            "SLIDER_TREE_EDIT_PROOF phase=entered session={} cursor={} selection={}..{} bytes={}",
                            entered.session,
                            entered.cursor,
                            entered.selection_anchor,
                            entered.selection_focus,
                            entered.text.len()
                        );
                        assert_eq!(entered.text, "42.0");
                        assert_eq!(entered.selection_anchor.min(entered.selection_focus), 0);
                        assert_eq!(
                            entered.selection_anchor.max(entered.selection_focus),
                            entered.text.len()
                        );
                        texts = editor_texts(&f, &composite, field);
                        let text = texts
                            .iter()
                            .find(|text| text.text == "42.0")
                            .expect("editable value glyphs");
                        let text_width = width(&mut f, text, "42.0");
                        assert_eq!(
                            text.backgrounds.len(),
                            2,
                            "first click must retain selection and caret"
                        );
                        let selection = &text.backgrounds[0];
                        assert!(selection.x_offset.abs() < 0.001);
                        assert!((selection.width - text_width).abs() < 0.5);
                        assert!(selection.height > 0.0);
                        let caret = &text.backgrounds[1];
                        assert_eq!(caret.width, Theme::dark().typography.caret_thickness);
                        assert!(caret.height > 0.0);
                        if let Some(prefix) = insertion_prefix {
                            let caret_x = text.position.x + width(&mut f, text, prefix);
                            let point = Point::new(caret_x + 0.1, point.y);
                            f.batch(vec![
                                button(point, PointerButton::Primary, RawButtonState::Pressed),
                                button(point, PointerButton::Primary, RawButtonState::Released),
                            ]);
                            f.frame();
                            let positioned = f.tree.composite_editor_snapshot(&composite).unwrap();
                            assert_eq!(positioned.cursor, prefix.len());
                            assert_eq!(positioned.selection_anchor, positioned.selection_focus);
                            texts = editor_texts(&f, &composite, field);
                            let text = texts.iter().find(|text| text.text == "42.0").unwrap();
                            assert_eq!(text.backgrounds.len(), 1);
                            let caret = &text.backgrounds[0];
                            assert_eq!(caret.width, Theme::dark().typography.caret_thickness);
                            assert!(
                                (text.position.x + caret.x_offset - caret_x).abs() < 0.5,
                                "{style:?}/{side:?}/{policy:?}: wrong subsequent-click caret"
                            );
                        }
                        f.batch(vec![RawInputEvent::TextInput {
                            window_id: WindowId::PRIMARY,
                            time: Instant::now(),
                            text: "7".into(),
                            modifiers: Modifiers::default(),
                        }]);
                        assert_eq!(changes.get(), 0, "typing remains pending until commit");
                        assert_eq!(
                            f.tree
                                .node(f.root)
                                .unwrap()
                                .widget
                                .as_any()
                                .downcast_ref::<Slider>()
                                .unwrap()
                                .value(),
                            42.0
                        );
                        f.batch(vec![RawInputEvent::Key {
                            window_id: WindowId::PRIMARY,
                            time: Instant::now(),
                            key_code: KeyCode::Enter,
                            physical_key: PhysicalKeyCode::Unknown,
                            reservation: None,
                            state: KeyState::Down,
                            repeat: false,
                            modifiers: Modifiers::default(),
                        }]);
                        let slider = f
                            .tree
                            .node(f.root)
                            .unwrap()
                            .widget
                            .as_any()
                            .downcast_ref::<Slider>()
                            .unwrap();
                        let expected = match insertion_prefix {
                            None => 7.0,
                            Some("") => 742.0,
                            Some("42") => 427.0,
                            _ => unreachable!(),
                        };
                        assert_eq!(slider.value(), expected);
                        assert_eq!(changes.get(), 1);
                        assert_eq!(f.tree.widget_id_for_node(f.root), Some(owner));
                        assert_eq!(f.tree.composite_child(&composite), Some(child));
                        completed += 1;
                    }
                }
            }
        }
        assert_eq!(
            completed, 48,
            "the original policy/style/side/insertion matrix"
        );
    }

    #[test]
    fn cursor_compound_inputs_exclude_affordances_buttons_track_labels_and_disabled_fields() {
        let policy = UiInteractionPolicy::PointerDriven;
        for enabled in [true, false] {
            let mut combo = ComboBox::simple(vec!["First".into(), "Second".into()]);
            combo.set_text_input_enabled(enabled);
            combo.set_loading(true);
            let mut f = Fixture::new(Box::new(combo), policy);
            f.hover(
                Point::new(20.0, 10.0),
                if enabled {
                    CursorIcon::Text
                } else {
                    CursorIcon::Default
                },
            );
            f.hover(Point::new(299.0, 10.0), CursorIcon::Default);
            f.hover(
                Point::new(
                    300.0 - Theme::dark().geometry.combo_box.affordance_width,
                    10.0,
                ),
                CursorIcon::Default,
            );
            f.assert_no_capture();
            let mut spin = SpinBox::new().with_label("label");
            spin.set_disabled(!enabled);
            let mut f = Fixture::new(Box::new(spin), policy);
            let geom = Theme::dark().geometry.spin_box;
            f.hover(
                Point::new(geom.button_width + 5.0, 10.0),
                if enabled {
                    CursorIcon::Text
                } else {
                    CursorIcon::Default
                },
            );
            f.hover(Point::new(1.0, 10.0), CursorIcon::Default);
            f.hover(Point::new(f.rect().width - 1.0, 10.0), CursorIcon::Default);
            f.assert_no_capture();
            for side in [ValueFieldSide::Left, ValueFieldSide::Right] {
                for style in [TrackDisplayStyle::Track, TrackDisplayStyle::Radial] {
                    let mut slider = Slider::new(0.0, 100.0)
                        .with_value(42.0)
                        .with_value_display()
                        .with_value_field_side(side)
                        .with_display_style(style);
                    slider.set_disabled(!enabled);
                    let mut f = Fixture::new(Box::new(slider), policy);
                    let x = if side == ValueFieldSide::Left {
                        10.0
                    } else {
                        f.rect().width - 10.0
                    };
                    f.hover(
                        Point::new(x, f.rect().height * 0.5),
                        if enabled {
                            CursorIcon::Text
                        } else {
                            CursorIcon::Default
                        },
                    );
                    let track_x = if side == ValueFieldSide::Left {
                        f.rect().width - 5.0
                    } else {
                        5.0
                    };
                    f.hover(
                        Point::new(track_x, f.rect().height * 0.5),
                        CursorIcon::Default,
                    );
                    f.assert_no_capture();
                    assert_eq!(
                        f.tree
                            .node(f.root)
                            .unwrap()
                            .widget
                            .as_any()
                            .downcast_ref::<Slider>()
                            .unwrap()
                            .value(),
                        42.0
                    );
                }
            }
        }
    }
    enum CompositeTestAction {
        ReplaceText(String),
        SetTagItems(Vec<TagItem>),
    }

    struct CompositeActionScreen {
        host: ScreenHost,
        target: crate::utils::id::TreeWidgetId,
        action: Option<CompositeTestAction>,
        receipt: Rc<
            std::cell::RefCell<
                Option<
                    Result<
                        crate::core::composite_text_edit::CompositeEditReply,
                        crate::core::composite_text_edit::CompositeEditOutcome,
                    >,
                >,
            >,
        >,
    }

    impl Screen for CompositeActionScreen {
        fn build<'a>(&'a mut self, _cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            &mut self.host
        }

        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            if self.action.is_none() {
                return;
            }
            let result = cx
                .with_composite_editors(|owners| {
                    let id = owners.resolve(self.target)?;
                    Ok(match self.action.take().expect("one requested operation") {
                        CompositeTestAction::ReplaceText(text) => owners.replace_text(&id, text),
                        CompositeTestAction::SetTagItems(items) => owners.set_tag_items(&id, items),
                    })
                })
                .and_then(|result| result);
            *self.receipt.borrow_mut() = Some(result);
        }
    }

    impl Fixture {
        fn queue_composite_action(
            &mut self,
            action: CompositeTestAction,
        ) -> Rc<
            std::cell::RefCell<
                Option<
                    Result<
                        crate::core::composite_text_edit::CompositeEditReply,
                        crate::core::composite_text_edit::CompositeEditOutcome,
                    >,
                >,
            >,
        > {
            let receipt = Rc::new(std::cell::RefCell::new(None));
            self.app.push_screen(Box::new(CompositeActionScreen {
                host: ScreenHost::new(),
                target: self.tree.widget_id_for_node(self.root).unwrap(),
                action: Some(action),
                receipt: Rc::clone(&receipt),
            }));
            receipt
        }

        fn flush_composite_actions(&mut self) {
            self.app.flush_pending_actions_with_composite_editors(
                &mut self.tree,
                &mut self.router,
                self.domains.primary_state_mut(),
                &mut self.text,
            );
        }
    }

    #[test]
    fn composite_editor_public_owner_scope_is_postroute_and_needs_no_user_capture() {
        use crate::core::composite_text_edit::CompositeEditOutcome;
        let mut f = Fixture::new(
            Box::new(TagInput::new()),
            UiInteractionPolicy::PointerDriven,
        );
        let receipt =
            f.queue_composite_action(CompositeTestAction::ReplaceText("owned draft".into()));
        f.app.flush_pending_actions_all(&mut f.tree);
        assert!(matches!(
            receipt.borrow().as_ref().unwrap(),
            Err(CompositeEditOutcome::WrongPhase)
        ));
        f.assert_no_capture();
        f.flush_composite_actions();
        let receipt = receipt.borrow();
        let reply = receipt.as_ref().unwrap().as_ref().unwrap();
        assert!(reply.applied());
        assert_eq!(reply.snapshot.as_ref().unwrap().text, "owned draft");
        assert_eq!(reply.stage, 1);
        let id = reply.id.as_ref().unwrap();
        assert_eq!(
            f.tree.composite_editor_snapshot(id).unwrap().text,
            "owned draft"
        );
        f.assert_no_capture();
    }

    #[test]
    fn numeric_editor_surface_uses_canonical_textfield_chrome() {
        use crate::core::paint::{TrackDisplayStyle, ZIndex};
        use crate::core::scene::{Color, SceneNode};
        use crate::widgets::{ControlAlignmentGroup, groupbox::GroupBox};

        fn render(f: &mut Fixture, theme: &Theme, constraints: Constraints) {
            // This fixture mounts with the dark theme. Explicit theme replacement
            // must invalidate every local paint fragment, including nested hosts.
            let nodes: Vec<_> = f.tree.iter_nodes().map(|(id, _)| id).collect();
            for node in nodes {
                f.tree.mark_paint_dirty(node);
            }
            f.tree.mark_layout_dirty(f.root);
            f.retained.frame_with_appearance(
                &mut f.tree, f.root, constraints, theme, &mut f.text,
                &crate::core::icon::IconRegistry::new(&[]), &f.domains, WindowId::PRIMARY,
            );
        }
        fn snapped(rect: RectF) -> RectF {
            RectF::new(rect.x.round(), rect.y.round(),
                rect.right().round() - rect.x.round(), rect.bottom().round() - rect.y.round())
        }
        fn surface(f: &Fixture, node: NodeId, rect: RectF) -> Vec<(RectF, Color, f32, ZIndex)> {
            let rect = snapped(rect);
            let owner = f.tree.widget_id_for_node(node).unwrap();
            let local = f.retained.local_fragment(owner).unwrap();
            let result: Vec<_> = local.iter().filter_map(|node| {
                let (bounds, color, radius, z) = match node {
                    SceneNode::RoundedRect(node) => (node.rect, node.color, node.radius, node.z_index),
                    SceneNode::Rect(node) => (node.rect, node.color, 0.0, node.z_index),
                    _ => return None,
                };
                (z >= 2 && z <= 4 && bounds.left() >= rect.left() && bounds.right() <= rect.right()
                    && bounds.top() >= rect.top() && bounds.bottom() <= rect.bottom())
                    .then_some((RectF::new(bounds.x - rect.x, bounds.y - rect.y,
                        bounds.width, bounds.height), color, radius, z))
            }).collect();
            assert!(!result.is_empty(), "region={rect:?}, host={:?}, kinds={:?}, shapes={:?}",
                f.tree.get_absolute_paint_rect(node),
                local.iter().take(16).map(SceneNode::kind).collect::<Vec<_>>(),
                local.iter().take(16).filter_map(|node| match node {
                    SceneNode::Rect(node) => Some((node.rect, node.z_index)),
                    SceneNode::RoundedRect(node) => Some((node.rect, node.z_index)),
                    _ => None,
                }).collect::<Vec<_>>());
            result
        }
        fn click(f: &mut Fixture, rect: RectF) {
            let point = Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
            f.batch(vec![
                button(point, PointerButton::Primary, RawButtonState::Pressed),
                button(point, PointerButton::Primary, RawButtonState::Released),
            ]);
        }
        for dark in [false, true] {
            let theme = if dark { Theme::dark() } else { Theme::light() };
            // Both the Calibration alignment path and direct GroupBox stretch
            // must give the real editor and the host painter the same region.
            let cases: Vec<(Box<dyn Widget>, bool, bool)> = vec![
                (Box::new(SpinBox::new().with_value(7)), false, true),
                (Box::new(Slider::new(0.0, 100.0).with_value(7.0).with_value_display()), true, true),
                (Box::new(Slider::new(0.0, 100.0).with_value(7.0).with_value_display()), false, false),
                (Box::new(Slider::new(0.0, 100.0).with_value(7.0).with_value_display()
                    .with_label("Level")), false, false),
                (Box::new(Slider::new(0.0, 100.0).with_value(7.0).with_value_display()
                    .with_display_style(TrackDisplayStyle::Bar)), false, false),
                (Box::new(Slider::new(0.0, 100.0).with_value(7.0).with_value_display()
                    .with_value_field_side(ValueFieldSide::Left)), false, false),
                (Box::new(Slider::new(0.0, 100.0).with_value(7.0).with_value_display()
                    .with_display_style(TrackDisplayStyle::Radial)), false, false),
            ];
            for (widget, aligned, grouped) in cases {
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(GroupBox::new(NodeId(0), "Numeric")), None, 0);
                let group = if grouped {
                    tree.add_child(root, Box::new(ControlAlignmentGroup::column()), None, 0)
                } else { root };
                let control = tree.add_child(group, widget, None, 0);
                tree.set_control_alignment_member(control, aligned);
                tree.replace_widget_only(root, Box::new(GroupBox::new(
                    if grouped { group } else { control }, "Numeric",
                )));
                let mut f = Fixture::from_tree(tree, root, UiInteractionPolicy::PointerDriven);
                let host = f.tree.widget_id_for_node(control).unwrap();
                let id = f.tree.composite_editor_id(host).unwrap();
                let child = f.tree.find_by_id(id.child()).unwrap();
                let mut constraints = Constraints::loose(Size::new(300.0, 120.0));
                render(&mut f, &theme, constraints);
                let mut field = f.tree.get_absolute_paint_rect(child).unwrap();
                let mut bounds = f.tree.get_absolute_paint_rect(control).unwrap();
                if !grouped {
                    assert_eq!(bounds.width, 300.0 - 2.0 * bounds.x,
                        "GroupBox must pass its final stretched width through child Layout");
                }
                let mut plain = Fixture::new(
                    Box::new(TextField::new().with_text("5")), UiInteractionPolicy::PointerDriven,
                );
                let physical_field = snapped(field);
                let field_constraints = Constraints::tight(Size::new(physical_field.width, physical_field.height));
                render(&mut plain, &theme, field_constraints);
                let reference = plain.rect();
                let baseline = surface(&plain, plain.root, reference);
                assert_eq!(baseline.len(), 3);
                assert!(baseline.first().unwrap().3 > 1, "input stays above GroupBox panel fill");
                assert_eq!(surface(&f, control, field), baseline,
                    "idle numeric region must use the actual ordinary TextField recipe");
                f.retained.frame_with_appearance(
                    &mut f.tree, f.root, constraints, &theme, &mut f.text,
                    &crate::core::icon::IconRegistry::new(&[]), &f.domains, WindowId::PRIMARY,
                );
                assert_eq!(f.tree.get_absolute_paint_rect(child), Some(field));
                assert_eq!(surface(&f, control, field), baseline,
                    "retained reuse cannot move the numeric surface away from its child");

                click(&mut f, field);
                assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(host));
                assert_eq!(f.domains.primary_state().keyboard_mode,
                    crate::core::event::KeyboardAuthorityMode::Capture);
                assert_ne!(id.child(), host);
                render(&mut f, &theme, constraints);
                click(&mut plain, reference);
                render(&mut plain, &theme, field_constraints);
                assert_eq!(surface(&f, control, field), surface(&plain, plain.root, reference),
                    "captured numeric region must keep the canonical surface");
                assert_eq!(f.tree.get_absolute_paint_rect(child), Some(field));
                assert_eq!(f.tree.get_absolute_paint_rect(control), Some(bounds));

                // The shared palette is presentation only: real paired input
                // edits the selected child draft without committing its numeric value.
                let time = Instant::now();
                f.batch(vec![
                    RawInputEvent::Key {
                        window_id: WindowId::PRIMARY, time,
                        key_code: KeyCode::Character('5'), physical_key: PhysicalKeyCode::Digit5,
                        reservation: None, state: KeyState::Down, repeat: false,
                        modifiers: Modifiers::default(),
                    },
                    RawInputEvent::TextInput {
                        window_id: WindowId::PRIMARY, time, text: "5".into(),
                        modifiers: Modifiers::default(),
                    },
                ]);
                assert_eq!(f.tree.composite_editor_snapshot(&id).unwrap().text, "5");
                let widget = f.tree.node(control).unwrap().widget();
                if let Some(spin) = widget.as_any().downcast_ref::<SpinBox>() {
                    assert_eq!(spin.value(), 7);
                } else {
                    assert_eq!(widget.as_any().downcast_ref::<Slider>().unwrap().value(), 7.0);
                }
                constraints = Constraints::loose(Size::new(420.0, 120.0));
                render(&mut f, &theme, constraints);
                let resized = f.tree.get_absolute_paint_rect(child).unwrap();
                assert_eq!(resized.width, field.width);
                assert_eq!(resized.height, field.height);
                field = resized;
                bounds = f.tree.get_absolute_paint_rect(control).unwrap();
                assert!(field.x >= bounds.x && field.right() <= bounds.right());
                assert_eq!(surface(&f, control, field), surface(&plain, plain.root, reference),
                    "resize must update child Layout and host surface together");
                assert_eq!(f.domains.primary_state().keyboard_mode,
                    crate::core::event::KeyboardAuthorityMode::Capture);
                let child_scene = f.retained.local_fragment(id.child()).unwrap();
                let geom = theme.geometry.text_field;
                assert!(child_scene.iter().any(|node| match node {
                    SceneNode::Clip(clip) => clip.rect == RectF::new(
                        field.x + geom.padding_x, field.y + geom.padding_y,
                        field.width - 2.0 * geom.padding_x, field.height - 2.0 * geom.padding_y,
                    ),
                    _ => false,
                }), "the real child's text clip must follow the same current region");
                let text = child_scene.iter().find_map(|node| {
                    let SceneNode::Clip(clip) = node else { return None };
                    clip.children.iter().find_map(|node| match node {
                        SceneNode::Text(text) if text.text == "5" => Some(text),
                        _ => None,
                    })
                }).unwrap();
                assert!(surface(&f, control, field).last().unwrap().3 < text.z_index,
                    "input surface must be strictly below glyphs, including a separate child");
                let caret = text.backgrounds.first().unwrap();
                let expected_caret: Color = theme.input_chrome(
                    crate::core::theme::ControlChromeState::Captured).caret.into();
                assert_eq!(caret.color, expected_caret);
            }
        }
    }

    #[test]
    fn composite_editor_slider_value_has_one_retained_painter() {
        use crate::core::layout::{Alignment, ControlTrailingOrder};
        use crate::core::scene::SceneNode;
        use crate::widgets::slider::SliderLabelSide;
        use crate::widgets::{ControlAlignmentGroup, flex::Flex, range_slider::RangeSlider};
        use crate::widgets::tooltip_host::TooltipHost;

        fn count_text(nodes: &[SceneNode], expected: &str) -> usize {
            nodes.iter().map(|node| match node {
                SceneNode::Text(text) => usize::from(text.text == expected),
                SceneNode::RetainedFragment(fragment) => count_text(&fragment.children, expected),
                SceneNode::Clip(clip) => count_text(&clip.children, expected),
                SceneNode::Layer(layer) => count_text(&layer.children, expected),
                SceneNode::Scroll(scroll) => count_text(&scroll.children, expected),
                _ => 0,
            }).sum()
        }
        fn render(f: &mut Fixture) -> Vec<SceneNode> {
            f.retained.frame_with_appearance(
                &mut f.tree,
                f.root,
                Constraints::loose(Size::new(420.0, 300.0)),
                &Theme::dark(),
                &mut f.text,
                &crate::core::icon::IconRegistry::new(&[]),
                &f.domains,
                WindowId::PRIMARY,
            );
            // A clean frame correctly returns no newly built scene. Inspect
            // its authoritative retained composition, including cache hits.
            let owner = f.tree.widget_id_for_node(f.root).unwrap();
            f.retained.cache.entries.get(&owner).unwrap().composed.to_vec()
        }
        fn assert_values(nodes: &[SceneNode], changed: bool) {
            assert_eq!(count_text(nodes, "42.0"), if changed { 1 } else { 2 });
            assert_eq!(count_text(nodes, "75.0"), 2);
            assert_eq!(count_text(nodes, "13.0"), usize::from(changed));
            assert_eq!(count_text(nodes, "Range"), 1);
        }

        // Match Calibration's two aligned orders and TooltipHost wrappers.
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0,
        );
        let mut sliders = Vec::new();
        for (order, side) in [
            (ControlTrailingOrder::ValueThenLabel, SliderLabelSide::Right),
            (ControlTrailingOrder::LabelThenValue, SliderLabelSide::Left),
        ] {
            let group = tree.add_child(
                root,
                Box::new(ControlAlignmentGroup::column().with_trailing_order(order)),
                None, 0,
            );
            for (label, value) in [("Overlay alpha", 42.0), ("Thermal cap", 75.0)] {
                let tip = tree.add_child(group, Box::new(TooltipHost::new(label)), None, 0);
                let slider = tree.add_child(
                    tip,
                    Box::new(Slider::new(0.0, 100.0)
                        .with_value(value)
                        .with_label(label)
                        .with_label_side(side)
                        .with_value_display()
                        .with_value_field_side(ValueFieldSide::Right)),
                    None, 0,
                );
                tree.set_control_alignment_member(tip, true);
                sliders.push(slider);
            }
        }
        let range = tree.add_child(
            root,
            Box::new(RangeSlider::new(0.0, 100.0, 25.0, 75.0).with_label("Range")),
            None, 0,
        );
        assert!(tree.children(range).is_empty());
        let mut f = Fixture::from_tree(tree, root, UiInteractionPolicy::PointerDriven);
        assert_values(&render(&mut f), false);
        assert_values(&render(&mut f), false);

        // The inactive child's construction-time 42.0 must never overprint a
        // later host value, even while retained fragments can be reused.
        let slider = sliders[0];
        f.tree.node_mut(slider).unwrap().widget_mut().as_any_mut()
            .downcast_mut::<Slider>().unwrap().set_value(13.0);
        f.tree.mark_paint_dirty(slider);
        assert_values(&render(&mut f), true);

        let host = f.tree.widget_id_for_node(slider).unwrap();
        let id = f.tree.composite_editor_id(host).unwrap();
        let child = f.tree.find_by_id(id.child()).unwrap();
        let region = f.tree.get_absolute_paint_rect(child).unwrap();
        let point = Point::new(region.x + region.width * 0.5, region.y + region.height * 0.5);
        f.batch(vec![
            button(point, PointerButton::Primary, RawButtonState::Pressed),
            button(point, PointerButton::Primary, RawButtonState::Released),
        ]);
        assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(host));
        assert_eq!(f.tree.composite_editor_snapshot(&id).unwrap().text, "13.0");
        assert_values(&render(&mut f), true);
        assert!(f.retained.local_fragment(id.child()).is_some());

        f.batch(vec![RawInputEvent::Key {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            key_code: KeyCode::Enter,
            physical_key: PhysicalKeyCode::Enter,
            reservation: None,
            state: KeyState::Down,
            repeat: false,
            modifiers: Modifiers::default(),
        }]);
        assert!(!f.tree.composite_child_presentation_visible(id.child()));
        assert_values(&render(&mut f), true);
        assert_values(&render(&mut f), true);
    }

    #[test]
    fn composite_editor_long_input_keeps_caret_in_retained_text_viewport() {
        use crate::core::layout::Alignment;
        use crate::core::scene::{SceneNode, TextNode};
        use crate::widgets::flex::Flex;

        fn render(f: &mut Fixture, width: f32) {
            f.retained.frame_with_appearance(
                &mut f.tree,
                f.root,
                Constraints::loose(Size::new(width, 120.0)),
                &Theme::dark(),
                &mut f.text,
                &crate::core::icon::IconRegistry::new(&[]),
                &f.domains,
                WindowId::PRIMARY,
            );
        }
        fn matching_text(
            nodes: &[SceneNode],
            expected: &str,
            clips: &mut Vec<RectF>,
            found: &mut Vec<(TextNode, Vec<RectF>)>,
        ) {
            for node in nodes {
                match node {
                    SceneNode::Text(text) if text.text == expected => {
                        found.push((text.clone(), clips.clone()));
                    }
                    SceneNode::RetainedFragment(fragment) => {
                        matching_text(&fragment.children, expected, clips, found);
                    }
                    SceneNode::Clip(clip) => {
                        clips.push(clip.rect);
                        matching_text(&clip.children, expected, clips, found);
                        clips.pop();
                    }
                    SceneNode::Layer(layer) => {
                        matching_text(&layer.children, expected, clips, found);
                    }
                    _ => {}
                }
            }
        }
        fn assert_viewport(f: &Fixture, child: NodeId, expected: &str, at_end: bool, captured: bool) {
            let theme = Theme::dark();
            let rect = f.tree.get_absolute_paint_rect(child).unwrap();
            let geom = theme.geometry.text_field;
            let viewport = RectF::new(
                rect.x + geom.padding_x,
                rect.y + geom.padding_y,
                rect.width - 2.0 * geom.padding_x,
                rect.height - 2.0 * geom.padding_y,
            );
            let field = f.tree.node(child).unwrap().widget().as_any()
                .downcast_ref::<TextField>().unwrap();
            assert_eq!(field.text(), expected);
            assert_eq!(field.cursor_pos(), if at_end { expected.len() } else { 0 });
            assert!(field.scroll_x_for_test().is_finite());
            assert!(field.scroll_x_for_test() >= 0.0);
            if at_end {
                assert!(field.scroll_x_for_test() > 0.0, "long text must scroll");
            } else {
                assert_eq!(field.scroll_x_for_test(), 0.0);
            }
            let owner = f.tree.widget_id_for_node(f.root).unwrap();
            let scene = &f.retained.cache.entries.get(&owner).unwrap().composed;
            let mut found = Vec::new();
            matching_text(scene, expected, &mut Vec::new(), &mut found);
            assert_eq!(found.len(), 1, "one current whole-string painter");
            let (text, clips) = &found[0];
            assert!(clips.iter().any(|clip| *clip == viewport),
                "current text viewport must bound text and caret: {clips:?} / {viewport:?}");
            assert_eq!(text.backgrounds.len(), usize::from(captured),
                "Capture owns caret: source={expected:?}, at_end={at_end}, viewport={viewport:?}, focus={:?}, mode={:?}, selection={}..{}, animation={}",
                f.domains.primary_state().focus_manager.focused(),
                f.domains.primary_state().keyboard_mode,
                field.selection().anchor, field.selection().head, field.needs_animation());
            if captured {
                let caret = &text.backgrounds[0];
                let x = text.position.x + caret.x_offset;
                assert!(x >= viewport.x - 0.5, "caret left edge {x} / {viewport:?}");
                assert!(x + caret.width <= viewport.x + viewport.width + 0.5,
                    "complete caret must remain visible: {x} / {viewport:?}");
            }
            if at_end {
                assert!(text.position.x < viewport.x, "full source is scrolled under clip");
            }
        }
        fn navigation(f: &mut Fixture, code: KeyCode, physical: PhysicalKeyCode, repeat: bool) {
            f.batch(vec![RawInputEvent::Key {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code: code,
                physical_key: physical,
                reservation: None,
                state: KeyState::Down,
                repeat,
                modifiers: Modifiers::default(),
            }]);
        }

        // Actual Connection Profile seeds and Runtime Endpoint options. Input
        // crosses the real physical-key/TextInput seam, never direct child dispatch.
        let cases: Vec<(&str, Box<dyn Widget>, &str)> = vec![
            ("alias", Box::new(TextField::new()
                .with_text("edge-router-07.ops.local")
                .with_placeholder("host or service alias")), "edge-router-07.ops.local"),
            ("endpoint", Box::new(TextField::new()
                .with_text("10.42.18.77:9443")
                .with_placeholder("control endpoint")), "10.42.18.77:9443"),
            ("ComboBox", Box::new(ComboBox::simple(vec![
                "ops-gpu-17".into(), "ops-gpu-18".into(),
                "staging-gpu-03".into(), "local-sim".into(),
            ])), ""),
        ];
        for (name, widget, seed) in cases {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0,
            );
            let control = tree.add_child(root, widget, None, 0);
            let sibling = tree.add_child(root,
                Box::new(TextField::new().with_text("independent")), None, 1);
            let mut f = Fixture::from_tree(tree, root, UiInteractionPolicy::PointerDriven);
            let host = f.tree.widget_id_for_node(control).unwrap();
            let relation = f.tree.composite_editor_id(host).ok();
            let child = relation.as_ref().map_or(control, |id| {
                f.tree.find_by_id(id.child()).unwrap()
            });
            let rect = f.tree.get_absolute_paint_rect(child).unwrap();
            let point = Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
            f.batch(vec![
                button(point, PointerButton::Primary, RawButtonState::Pressed),
                button(point, PointerButton::Primary, RawButtonState::Released),
            ]);
            // Open-popup Home/End belong to ComboBox option navigation, not
            // delegated text editing. Its actual initial draft is already empty.
            if relation.is_none() {
                navigation(&mut f, KeyCode::End, PhysicalKeyCode::End, false);
            }
            render(&mut f, 300.0);
            let mut expected = seed.to_owned();
            for _ in 0..80 {
                let time = Instant::now();
                f.batch(vec![
                    RawInputEvent::Key {
                        window_id: WindowId::PRIMARY, time,
                        key_code: KeyCode::Character('5'),
                        physical_key: PhysicalKeyCode::Digit5,
                        reservation: None, state: KeyState::Down, repeat: false,
                        modifiers: Modifiers::default(),
                    },
                    RawInputEvent::TextInput {
                        window_id: WindowId::PRIMARY, time,
                        text: "5".into(), modifiers: Modifiers::default(),
                    },
                    RawInputEvent::Key {
                        window_id: WindowId::PRIMARY, time: Instant::now(),
                        key_code: KeyCode::Character('5'),
                        physical_key: PhysicalKeyCode::Digit5,
                        reservation: None, state: KeyState::Up, repeat: false,
                        modifiers: Modifiers::default(),
                    },
                ]);
                expected.push('5');
                render(&mut f, 300.0);
                let field = f.tree.node(child).unwrap().widget().as_any()
                    .downcast_ref::<TextField>().unwrap();
                assert_eq!(field.text(), expected, "{name}: each paired input inserts once");
            }
            assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(host));
            assert_eq!(f.domains.primary_state().keyboard_mode,
                crate::core::event::KeyboardAuthorityMode::Capture);
            if let Some(id) = &relation {
                assert_ne!(id.child(), host);
                assert_eq!(f.tree.composite_editor_snapshot(id).unwrap().text, expected);
            }
            assert_viewport(&f, child, &expected, true, true);
            for width in [112.0, 300.0] {
                f.tree.mark_layout_dirty(f.root);
                render(&mut f, width);
                assert_viewport(&f, child, &expected, true, true);
            }
            if relation.is_none() {
                navigation(&mut f, KeyCode::Home, PhysicalKeyCode::Home, false);
                render(&mut f, 300.0);
                assert_viewport(&f, child, &expected, false, true);
                navigation(&mut f, KeyCode::End, PhysicalKeyCode::End, false);
                render(&mut f, 300.0);
                assert_viewport(&f, child, &expected, true, true);
            }
            navigation(&mut f, KeyCode::Backspace, PhysicalKeyCode::Backspace, true);
            expected.pop();
            render(&mut f, 300.0);
            assert_viewport(&f, child, &expected, true, true);

            // Captured blink intentionally repaints under the existing owner.
            // A real sibling click retires this Capture; its clipped long text
            // must then survive actual local-fragment reuse without an old caret.
            if relation.is_some() {
                // Retire the popup through its existing engine Escape owner;
                // its outside-dismiss gesture must not be mistaken for a click-through.
                navigation(&mut f, KeyCode::Escape, PhysicalKeyCode::Escape, false);
                assert_eq!(f.domains.primary_state().keyboard_mode,
                    crate::core::event::KeyboardAuthorityMode::Navigation);
                render(&mut f, 300.0);
            }
            let rect = f.tree.get_absolute_paint_rect(sibling).unwrap();
            let point = Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
            f.batch(vec![
                button(point, PointerButton::Primary, RawButtonState::Pressed),
                button(point, PointerButton::Primary, RawButtonState::Released),
            ]);
            assert_eq!(f.domains.primary_state().focus_manager.focused(),
                f.tree.widget_id_for_node(sibling));
            render(&mut f, 300.0);
            render(&mut f, 300.0);
            let child_owner = f.tree.widget_id_for_node(child).unwrap();
            let local = f.retained.cache.entries.get(&child_owner).unwrap().local.clone();
            render(&mut f, 300.0);
            assert!(Arc::ptr_eq(&local,
                &f.retained.cache.entries.get(&child_owner).unwrap().local));
            assert_viewport(&f, child, &expected, true, false);
        }
    }

    #[test]
    fn composite_editor_default_navigation_reaches_retained_paint() {
        use crate::core::scene::SceneNode;

        fn tick(f: &mut Fixture, time: f64) {
            f.router.set_frame_time_ms((time * 1000.0) as u64);
            f.retained.advance_transition_time(time);
            f.frame();
        }
        fn navigation(f: &mut Fixture, code: KeyCode, physical: PhysicalKeyCode, repeat: bool) {
            let time = Instant::now();
            f.batch(vec![
                RawInputEvent::Key {
                    window_id: WindowId::PRIMARY, time, key_code: code,
                    physical_key: physical, reservation: None, state: KeyState::Down,
                    repeat, modifiers: Modifiers::default(),
                },
                RawInputEvent::Key {
                    window_id: WindowId::PRIMARY, time, key_code: code,
                    physical_key: physical, reservation: None, state: KeyState::Up,
                    repeat: false, modifiers: Modifiers::default(),
                },
            ]);
        }
        fn caret(nodes: &[SceneNode]) -> Option<f32> {
            nodes.iter().find_map(|node| match node {
                SceneNode::Text(text) if text.text == "45" => {
                    assert_eq!(text.backgrounds.len(), 1, "one collapsed, captured caret");
                    Some(text.position.x + text.backgrounds[0].x_offset)
                }
                SceneNode::Clip(clip) => caret(&clip.children),
                SceneNode::RetainedFragment(fragment) => caret(&fragment.children),
                SceneNode::Layer(layer) => caret(&layer.children),
                _ => None,
            })
        }
        let cases: Vec<(&str, Box<dyn Widget>)> = vec![
            ("SpinBox", Box::new(SpinBox::new().with_value(7))),
            ("Slider", Box::new(Slider::new(0.0, 100.0).with_value(7.0).with_value_display())),
            ("ComboBox", Box::new(ComboBox::simple(Vec::new()))),
            ("TagInput", Box::new(TagInput::new().with_tag_creation(TagCreationMode::FreeFormOnly))),
        ];
        for (name, widget) in cases {
            // No opt-in builder or fabricated child Focus/Capture is involved.
            let mut f = Fixture::new(widget, UiInteractionPolicy::PointerDriven);
            let host = f.tree.widget_id_for_node(f.root).unwrap();
            let id = f.tree.composite_editor_id(host).unwrap();
            let child = f.tree.find_by_id(id.child()).unwrap();
            assert!(f.tree.node(child).unwrap().widget().as_any()
                .downcast_ref::<TextField>().unwrap().smooth_caret_prototype_enabled());
            let region = f.tree.get_absolute_paint_rect(child).unwrap();
            let point = Point::new(region.x + region.width * 0.5, region.y + region.height * 0.5);
            f.batch(vec![
                button(point, PointerButton::Primary, RawButtonState::Pressed),
                button(point, PointerButton::Primary, RawButtonState::Released),
            ]);
            tick(&mut f, 0.0);
            for (ch, physical) in [('4', PhysicalKeyCode::Digit4), ('5', PhysicalKeyCode::Digit5)] {
                let time = Instant::now();
                f.batch(vec![
                    RawInputEvent::Key {
                        window_id: WindowId::PRIMARY, time, key_code: KeyCode::Character(ch),
                        physical_key: physical, reservation: None, state: KeyState::Down,
                        repeat: false, modifiers: Modifiers::default(),
                    },
                    RawInputEvent::TextInput {
                        window_id: WindowId::PRIMARY, time, text: ch.to_string(),
                        modifiers: Modifiers::default(),
                    },
                    RawInputEvent::Key {
                        window_id: WindowId::PRIMARY, time, key_code: KeyCode::Character(ch),
                        physical_key: physical, reservation: None, state: KeyState::Up,
                        repeat: false, modifiers: Modifiers::default(),
                    },
                ]);
            }
            tick(&mut f, 0.100); // reconcile content/selection boundaries before navigation
            tick(&mut f, 0.200); // an admitted reveal starts at Update, then settles after 60 ms
            let before = f.tree.composite_editor_snapshot(&id).unwrap();
            assert_eq!(before.text, "45", "{name}");
            assert_eq!(before.selection_anchor, before.selection_focus);
            let x0 = caret(&f.retained.local_fragment(id.child()).unwrap()).unwrap();
            navigation(&mut f, KeyCode::Left, PhysicalKeyCode::ArrowLeft, false);
            let moved = f.tree.composite_editor_snapshot(&id).unwrap();
            assert_eq!(moved.text, before.text);
            assert_eq!(moved.revision, before.revision);
            assert_eq!(moved.selection_focus, 1, "logical cursor moves immediately: {name}");
            tick(&mut f, 0.200);
            let start = caret(&f.retained.local_fragment(id.child()).unwrap()).unwrap();
            tick(&mut f, 0.2325);
            let middle = caret(&f.retained.local_fragment(id.child()).unwrap()).unwrap();
            tick(&mut f, 0.266);
            let end = caret(&f.retained.local_fragment(id.child()).unwrap()).unwrap();
            assert_eq!(start, x0, "start frame preserves current qualified display: {name}");
            assert!(end < middle && middle < start,
                "default navigation must reach Paint through the real child: {name}: {start}/{middle}/{end}");
            assert!((middle - (start + (end - start) * 0.75)).abs() <= 1.0,
                "65 ms EaseOut midpoint: {name}");
            assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(host));
            assert_ne!(host, id.child());
            assert_eq!(f.domains.primary_state().keyboard_mode,
                crate::core::event::KeyboardAuthorityMode::Capture);

            // Verified repeat remains a canonical static boundary, with no old leg replay.
            navigation(&mut f, KeyCode::Right, PhysicalKeyCode::ArrowRight, true);
            tick(&mut f, 0.267);
            assert_eq!(caret(&f.retained.local_fragment(id.child()).unwrap()), Some(x0), "{name}");
            let widget = f.tree.node(f.root).unwrap().widget();
            if let Some(spin) = widget.as_any().downcast_ref::<SpinBox>() {
                assert_eq!(spin.value(), 7);
            } else if let Some(slider) = widget.as_any().downcast_ref::<Slider>() {
                assert_eq!(slider.value(), 7.0);
            }
            if name == "Slider" {
                let previous = f.tree.composite_editor_snapshot(&id).unwrap();
                navigation(&mut f, KeyCode::Escape, PhysicalKeyCode::Escape, false);
                assert_eq!(f.domains.primary_state().keyboard_mode,
                    crate::core::event::KeyboardAuthorityMode::Navigation);
                assert_eq!(f.tree.composite_editor_snapshot(&id).unwrap().text, "45",
                    "engine Escape preserves the uncommitted draft");
                f.batch(vec![
                    button(point, PointerButton::Secondary, RawButtonState::Pressed),
                    button(point, PointerButton::Secondary, RawButtonState::Released),
                ]);
                assert_eq!(f.domains.primary_state().keyboard_mode,
                    crate::core::event::KeyboardAuthorityMode::Navigation,
                    "a secondary press cannot acquire text-entry authority");
                tick(&mut f, 0.280);
                f.batch(vec![
                    button(point, PointerButton::Primary, RawButtonState::Pressed),
                    button(point, PointerButton::Primary, RawButtonState::Released),
                ]);
                assert_eq!(f.domains.primary_state().keyboard_mode,
                    crate::core::event::KeyboardAuthorityMode::Capture);
                let entered = f.tree.composite_editor_snapshot(&id).unwrap();
                assert_eq!(entered.text, "45");
                assert!(entered.session > previous.session,
                    "re-entry is a new qualified session, not an old motion leg");
                let a = entered.selection_anchor.min(entered.selection_focus);
                let b = entered.selection_anchor.max(entered.selection_focus);
                let expected = format!("{}5{}", &entered.text[..a], &entered.text[b..]);
                let time = Instant::now();
                f.batch(vec![
                    RawInputEvent::Key {
                        window_id: WindowId::PRIMARY, time,
                        key_code: KeyCode::Character('5'), physical_key: PhysicalKeyCode::Digit5,
                        reservation: None, state: KeyState::Down, repeat: false,
                        modifiers: Modifiers::default(),
                    },
                    RawInputEvent::TextInput {
                        window_id: WindowId::PRIMARY, time, text: "5".into(),
                        modifiers: Modifiers::default(),
                    },
                    RawInputEvent::Key {
                        window_id: WindowId::PRIMARY, time,
                        key_code: KeyCode::Character('5'), physical_key: PhysicalKeyCode::Digit5,
                        reservation: None, state: KeyState::Up, repeat: false,
                        modifiers: Modifiers::default(),
                    },
                ]);
                assert_eq!(f.tree.composite_editor_snapshot(&id).unwrap().text, expected,
                    "the original re-entry pointer and later paired typing execute once");
                assert_eq!(f.tree.node(f.root).unwrap().widget().as_any()
                    .downcast_ref::<Slider>().unwrap().value(), 7.0);
            }
        }
    }

    #[test]
    fn composite_editor_platform_key_text_pair_preserves_printable_typing() {
        let cases: Vec<(&str, Box<dyn Widget>)> = vec![
            ("ComboBox", Box::new(ComboBox::simple(Vec::new()))),
            ("SpinBox", Box::new(SpinBox::new().with_value(7))),
            (
                "Slider",
                Box::new(Slider::new(0.0, 100.0).with_value(7.0).with_value_display()),
            ),
            (
                "TagInput",
                Box::new(TagInput::new().with_tag_creation(TagCreationMode::FreeFormOnly)),
            ),
            ("TextField", Box::new(TextField::new())),
        ];
        let mut failures = Vec::new();
        for (name, widget) in cases {
            let mut f = Fixture::new(widget, UiInteractionPolicy::PointerDriven);
            let host = f.tree.widget_id_for_node(f.root).unwrap();
            let relation = f.tree.composite_editor_id(host).ok();
            let text_node = relation
                .as_ref()
                .map_or(f.root, |id| f.tree.find_by_id(id.child()).unwrap());
            let region = f.tree.get_absolute_paint_rect(text_node).unwrap();
            let point = Point::new(
                region.x + region.width * 0.5,
                region.y + region.height * 0.5,
            );
            f.batch(vec![
                button(point, PointerButton::Primary, RawButtonState::Pressed),
                button(point, PointerButton::Primary, RawButtonState::Released),
            ]);
            assert_eq!(
                f.domains.primary_state().focus_manager.focused(),
                Some(host),
                "{name}"
            );
            assert_eq!(
                f.domains.primary_state().keyboard_mode,
                crate::core::event::KeyboardAuthorityMode::Capture,
                "{name}"
            );

            // The native adapter gives the physical KeyDown and its TextInput
            // the same timestamp. A child request is not key consumption.
            let time = Instant::now();
            f.batch(vec![
                RawInputEvent::Key {
                    window_id: WindowId::PRIMARY,
                    time,
                    key_code: KeyCode::Character('5'),
                    physical_key: PhysicalKeyCode::Digit5,
                    reservation: None,
                    state: KeyState::Down,
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
                RawInputEvent::TextInput {
                    window_id: WindowId::PRIMARY,
                    time,
                    text: "5".into(),
                    modifiers: Modifiers::default(),
                },
                RawInputEvent::Key {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    key_code: KeyCode::Character('5'),
                    physical_key: PhysicalKeyCode::Digit5,
                    reservation: None,
                    state: KeyState::Up,
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
            ]);
            let text = if let Some(id) = &relation {
                f.tree.composite_editor_snapshot(id).unwrap().text
            } else {
                f.tree
                    .node(text_node)
                    .unwrap()
                    .widget
                    .as_any()
                    .downcast_ref::<TextField>()
                    .unwrap()
                    .text()
                    .to_owned()
            };
            if text != "5" {
                failures.push(format!("{name}: expected 5, got {text:?}"));
            }
            assert_eq!(
                f.domains.primary_state().focus_manager.focused(),
                Some(host),
                "{name}"
            );
            assert_eq!(
                f.domains.primary_state().keyboard_mode,
                crate::core::event::KeyboardAuthorityMode::Capture,
                "{name}"
            );
            if let Some(id) = relation {
                // Space is actually consumed by the child KeyDown. Its paired
                // text must still be suppressed, so it is inserted only once.
                if matches!(name, "ComboBox" | "TagInput") {
                    let time = Instant::now();
                    f.batch(vec![
                        RawInputEvent::Key {
                            window_id: WindowId::PRIMARY,
                            time,
                            key_code: KeyCode::Space,
                            physical_key: PhysicalKeyCode::Space,
                            reservation: None,
                            state: KeyState::Down,
                            repeat: false,
                            modifiers: Modifiers::default(),
                        },
                        RawInputEvent::TextInput {
                            window_id: WindowId::PRIMARY,
                            time,
                            text: " ".into(),
                            modifiers: Modifiers::default(),
                        },
                        RawInputEvent::Key {
                            window_id: WindowId::PRIMARY,
                            time: Instant::now(),
                            key_code: KeyCode::Space,
                            physical_key: PhysicalKeyCode::Space,
                            reservation: None,
                            state: KeyState::Up,
                            repeat: false,
                            modifiers: Modifiers::default(),
                        },
                    ]);
                    assert_eq!(
                        f.tree.composite_editor_snapshot(&id).unwrap().text,
                        "5 ",
                        "{name}"
                    );
                }
                let appearance = FrameworkAppearanceSnapshot::capture(
                    &f.domains,
                    WindowId::PRIMARY,
                    &f.tree,
                )
                .unwrap();
                assert!(!appearance.for_owner(id.child()).focused(), "{name}");
                assert!(!appearance.for_owner(id.child()).keyboard_captured(), "{name}");
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("; "));
    }

    #[test]
    fn composite_editor_first_combo_pointer_activates_host_before_original_input() {
        let mut f = Fixture::new(
            Box::new(ComboBox::simple(Vec::new())),
            UiInteractionPolicy::PointerDriven,
        );
        let host = f.tree.widget_id_for_node(f.root).unwrap();
        let id = f.tree.composite_editor_id(host).unwrap();
        let before = f.tree.composite_editor_snapshot(&id).unwrap();
        let point = Point::new(30.0, 10.0);
        f.batch(vec![
            button(point, PointerButton::Primary, RawButtonState::Pressed),
            button(point, PointerButton::Primary, RawButtonState::Released),
            RawInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                text: "Z".into(),
                modifiers: Modifiers::default(),
            },
        ]);
        let after = f.tree.composite_editor_snapshot(&id).unwrap();
        assert_eq!(after.text, "Z");
        assert_eq!(after.session, before.session + 1);
        let child = f.tree.find_by_id(id.child()).unwrap();
        assert!(!f.tree.node(child).unwrap().widget.needs_animation());
        f.frame();
        let appearance =
            FrameworkAppearanceSnapshot::capture(&f.domains, WindowId::PRIMARY, &f.tree).unwrap();
        let actual_child_facts = appearance.for_owner(id.child());
        assert!(!actual_child_facts.focused());
        assert!(!actual_child_facts.keyboard_captured());
        let delegation = f
            .tree
            .composite_delegation(id.child(), &appearance)
            .unwrap();
        assert_eq!(delegation.host, host);
        assert!(delegation.host_facts.keyboard_captured());
        // The canonical frame's real child Update enabled its blink demand from
        // delegation while the child's actual ownership facts remain false.
        assert!(f.tree.node(child).unwrap().widget.needs_animation());
        assert_eq!(
            f.domains.primary_state().focus_manager.focused(),
            Some(host)
        );
        assert_eq!(
            f.domains.primary_state().keyboard_mode,
            crate::core::event::KeyboardAuthorityMode::Capture
        );
        assert_ne!(
            f.domains.primary_state().focus_manager.focused(),
            Some(id.child())
        );
    }

    #[test]
    fn composite_editor_numeric_router_commits_preserve_callbacks_and_capture_policy() {
        for is_spin_box in [true, false] {
            let changes = Rc::new(Cell::new(0));
            let changed_value = Rc::new(Cell::new(0.0_f64));
            let commits = Rc::new(Cell::new(0));
            let on_change_count = Rc::clone(&changes);
            let on_change_value = Rc::clone(&changed_value);
            let widget: Box<dyn Widget> = if is_spin_box {
                let mut spin = SpinBox::new().with_value(7).on_value_changed(move |value| {
                    on_change_count.set(on_change_count.get() + 1);
                    on_change_value.set(value as f64);
                });
                let on_commit_count = Rc::clone(&commits);
                spin.set_on_commit(move |value| {
                    assert_eq!(value, 42);
                    on_commit_count.set(on_commit_count.get() + 1);
                });
                Box::new(spin)
            } else {
                Box::new(
                    Slider::new(0.0, 100.0)
                        .with_value(7.0)
                        .with_value_display()
                        .on_value_changed(move |value| {
                            on_change_count.set(on_change_count.get() + 1);
                            on_change_value.set(value as f64);
                        }),
                )
            };
            let mut f = Fixture::new(widget, UiInteractionPolicy::PointerDriven);
            let host = f.tree.widget_id_for_node(f.root).unwrap();
            let id = f.tree.composite_editor_id(host).unwrap();
            let child = f.tree.find_by_id(id.child()).unwrap();
            let region = f.tree.get_absolute_paint_rect(child).unwrap();
            let point = Point::new(
                region.x + region.width * 0.5,
                region.y + region.height * 0.5,
            );
            f.batch(vec![
                button(point, PointerButton::Primary, RawButtonState::Pressed),
                button(point, PointerButton::Primary, RawButtonState::Released),
            ]);
            assert_eq!(
                f.domains.primary_state().focus_manager.focused(),
                Some(host)
            );
            assert_eq!(
                f.domains.primary_state().keyboard_mode,
                crate::core::event::KeyboardAuthorityMode::Capture
            );
            let entry = f.tree.composite_editor_snapshot(&id).unwrap();
            assert_eq!(entry.text, if is_spin_box { "7" } else { "7.0" });
            assert_eq!(
                (
                    entry.selection_anchor.min(entry.selection_focus),
                    entry.selection_anchor.max(entry.selection_focus)
                ),
                (0, entry.text.len())
            );
            assert_eq!(changes.get(), 0);
            f.batch(vec![
                RawInputEvent::TextInput {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    text: "42".into(),
                    modifiers: Modifiers::default(),
                },
                RawInputEvent::Key {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    key_code: KeyCode::Enter,
                    physical_key: PhysicalKeyCode::Unknown,
                    reservation: None,
                    state: KeyState::Down,
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
            ]);
            let final_value = if is_spin_box {
                f.tree
                    .node(f.root)
                    .unwrap()
                    .widget
                    .as_any()
                    .downcast_ref::<SpinBox>()
                    .unwrap()
                    .value() as f64
            } else {
                f.tree
                    .node(f.root)
                    .unwrap()
                    .widget
                    .as_any()
                    .downcast_ref::<Slider>()
                    .unwrap()
                    .value() as f64
            };
            assert_eq!(final_value, 42.0);
            assert_eq!(changed_value.get(), 42.0);
            assert_eq!(changes.get(), 1);
            assert_eq!(commits.get(), if is_spin_box { 1 } else { 0 });
            let applied = f.tree.composite_editor_snapshot(&id).unwrap();
            assert_eq!(applied.text, "42");
            assert!(applied.revision > entry.revision);
            assert_eq!(
                f.domains.primary_state().focus_manager.focused(),
                Some(host)
            );
            assert_ne!(
                f.domains.primary_state().focus_manager.focused(),
                Some(id.child())
            );
            assert_eq!(
                f.domains.primary_state().keyboard_mode,
                if is_spin_box {
                    crate::core::event::KeyboardAuthorityMode::Navigation
                } else {
                    crate::core::event::KeyboardAuthorityMode::Capture
                }
            );
            f.frame();
            assert!(!f.tree.node(child).unwrap().widget.needs_animation());
        }
    }

    #[test]
    fn composite_editor_routed_text_then_enter_has_current_result_and_one_callback() {
        let callbacks = Rc::new(Cell::new(0));
        let observed = Rc::clone(&callbacks);
        let tag = TagInput::new()
            .with_tag_creation(TagCreationMode::FreeFormOnly)
            .on_change(move |entries| {
                assert_eq!(entries.len(), 1);
                observed.set(observed.get() + 1);
            });
        let mut f = Fixture::new(Box::new(tag), UiInteractionPolicy::PointerDriven);
        let host = f.tree.widget_id_for_node(f.root).unwrap();
        let id = f.tree.composite_editor_id(host).unwrap();
        let text = |value: &str| RawInputEvent::TextInput {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            text: value.into(),
            modifiers: Modifiers::default(),
        };
        f.batch(vec![text("uncaptured")]);
        assert_eq!(f.tree.composite_editor_snapshot(&id).unwrap().text, "");
        let point = Point::new(100.0, 10.0);
        f.batch(vec![
            button(point, PointerButton::Primary, RawButtonState::Pressed),
            button(point, PointerButton::Primary, RawButtonState::Released),
        ]);
        assert_eq!(
            f.domains.primary_state().focus_manager.focused(),
            Some(host)
        );
        assert_eq!(
            f.domains.primary_state().keyboard_mode,
            crate::core::event::KeyboardAuthorityMode::Capture
        );
        let before = f.tree.composite_editor_snapshot(&id).unwrap();
        f.batch(vec![
            text("newtag"),
            RawInputEvent::Key {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code: KeyCode::Enter,
                physical_key: PhysicalKeyCode::Unknown,
                reservation: None,
                state: KeyState::Down,
                repeat: false,
                modifiers: Modifiers::default(),
            },
        ]);
        let after = f.tree.composite_editor_snapshot(&id).unwrap();
        assert_eq!(callbacks.get(), 1);
        assert_eq!(after.text, "");
        assert!(after.revision > before.revision);
        assert_eq!(
            f.domains.primary_state().focus_manager.focused(),
            Some(host)
        );
        assert_ne!(
            f.domains.primary_state().focus_manager.focused(),
            Some(id.child())
        );
        assert_eq!(
            f.domains.primary_state().keyboard_mode,
            crate::core::event::KeyboardAuthorityMode::Capture
        );
    }

    #[test]
    fn cursor_tag_chip_overflow_preserves_bounded_typing() {
        for first in ["Rust", "A selected tag too wide to fit in the available control"] {
            let tag = TagInput::new()
                .with_items(vec![
                    TagItem { id: 1, label: first.into(), group: None, enabled: true },
                    TagItem { id: 2, label: "Graphics".into(), group: None, enabled: true },
                    TagItem { id: 3, label: "Systems".into(), group: None, enabled: true },
                ])
                .with_selection(&[1, 2, 3])
                .with_tag_creation(TagCreationMode::Hybrid);
            let mut f = Fixture::new(Box::new(tag), UiInteractionPolicy::PointerDriven);
            let host = f.tree.widget_id_for_node(f.root).unwrap();
            let id = f.tree.composite_editor_id(host).unwrap();
            let child = f.tree.find_by_id(id.child()).unwrap();
            let bounds = f.tree.get_absolute_paint_rect(f.root).unwrap();
            let input = f.tree.get_absolute_paint_rect(child).unwrap();
            let text_right = bounds.right() - Theme::dark().geometry.combo_box.affordance_width;
            assert!(input.x >= bounds.x && input.width >= 60.0, "{input:?}");
            assert!(input.right() <= text_right, "child must not overrun its host: {input:?}");
            let point = Point::new(input.x + input.width * 0.5, input.y + input.height * 0.5);
            f.hover(point, CursorIcon::Text);
            let time = Instant::now();
            f.batch(vec![
                button(point, PointerButton::Primary, RawButtonState::Pressed),
                button(point, PointerButton::Primary, RawButtonState::Released),
                RawInputEvent::Key {
                    window_id: WindowId::PRIMARY, time, key_code: KeyCode::Character('q'),
                    physical_key: PhysicalKeyCode::KeyQ, reservation: None, state: KeyState::Down,
                    repeat: false, modifiers: Modifiers::default(),
                },
                RawInputEvent::TextInput {
                    window_id: WindowId::PRIMARY, time, text: "q".into(),
                    modifiers: Modifiers::default(),
                },
                RawInputEvent::Key {
                    window_id: WindowId::PRIMARY, time, key_code: KeyCode::Character('q'),
                    physical_key: PhysicalKeyCode::KeyQ, reservation: None, state: KeyState::Up,
                    repeat: false, modifiers: Modifiers::default(),
                },
            ]);
            assert_eq!(f.tree.composite_editor_snapshot(&id).unwrap().text, "q");
            assert_eq!(f.domains.primary_state().focus_manager.focused(), Some(host));
            assert_eq!(f.domains.primary_state().keyboard_mode,
                crate::core::event::KeyboardAuthorityMode::Capture);
            assert_eq!(f.tree.node(f.root).unwrap().widget().as_any()
                .downcast_ref::<TagInput>().unwrap().committed_entries().len(), 3);
            f.frame();
            let painted_input = f.tree.get_absolute_paint_rect(child).unwrap();
            assert!(painted_input.right() <= text_right && painted_input.width >= 60.0);
            f.hover(Point::new(painted_input.x + painted_input.width * 0.5, point.y), CursorIcon::Text);
        }
    }

    #[test]
    fn cursor_tag_inline_geometry_refreshes_through_layout_and_reuses_settled_retained_output() {
        let item = |label: &str| TagItem {
            id: 1,
            label: label.into(),
            group: None,
            enabled: true,
        };
        for policy in [
            TagInputPolicy::Full,
            TagInputPolicy::ToggleOnly,
            TagInputPolicy::ReadOnly,
            TagInputPolicy::Locked,
        ] {
            let tag = TagInput::new()
                .with_items(vec![item("A")])
                .with_selection(&[1])
                .with_policy(policy)
                .with_tag_creation(TagCreationMode::Hybrid);
            let mut f = Fixture::new(Box::new(tag), UiInteractionPolicy::PointerDriven);
            f.hover(
                Point::new(200.0, 10.0),
                if policy == TagInputPolicy::Full {
                    CursorIcon::Text
                } else {
                    CursorIcon::Default
                },
            );
            f.hover(Point::new(10.0, 10.0), CursorIcon::Default);
            f.hover(Point::new(299.0, 10.0), CursorIcon::Default);
            f.hover(
                Point::new(
                    300.0 - Theme::dark().geometry.combo_box.affordance_width,
                    10.0,
                ),
                CursorIcon::Default,
            );
            f.assert_no_capture();
            f.frame();
            let owner = f.tree.widget_id_for_node(f.root).unwrap();
            let before = f.retained.local_fragment(owner).unwrap();
            f.hover(Point::new(298.0, 10.0), CursorIcon::Default);
            f.frame();
            assert!(Arc::ptr_eq(
                &before,
                &f.retained.local_fragment(owner).unwrap()
            ));
            if policy == TagInputPolicy::Full {
                let receipt =
                    f.queue_composite_action(CompositeTestAction::SetTagItems(vec![item(
                        "A considerably longer chip",
                    )]));
                f.flush_composite_actions();
                assert!(
                    receipt
                        .borrow()
                        .as_ref()
                        .unwrap()
                        .as_ref()
                        .unwrap()
                        .applied()
                );
                f.frame();
                assert!(!Arc::ptr_eq(
                    &before,
                    &f.retained.local_fragment(owner).unwrap()
                ));
                let id = f.tree.composite_editor_id(owner).unwrap();
                let child = f.tree.find_by_id(id.child()).unwrap();
                let input = f.tree.get_absolute_paint_rect(child).unwrap();
                f.hover(Point::new(input.x - 1.0, 10.0), CursorIcon::Default);
                f.hover(Point::new(input.x + input.width * 0.5, 10.0), CursorIcon::Text);
                f.frame();
                let settled = f.retained.local_fragment(owner).unwrap();
                f.frame();
                assert!(Arc::ptr_eq(
                    &settled,
                    &f.retained.local_fragment(owner).unwrap()
                ));
            }
        }
        for display in [TagDisplayMode::CountBadge, TagDisplayMode::Summary] {
            let tag = TagInput::new()
                .with_tag_creation(TagCreationMode::Hybrid)
                .with_display_mode(display);
            let mut f = Fixture::new(Box::new(tag), UiInteractionPolicy::PointerDriven);
            f.hover(Point::new(200.0, 10.0), CursorIcon::Default);
        }
    }
    #[test]
    fn cursor_tag_stretched_inline_preserves_allocated_text_baseline() {
        use crate::core::layout::Alignment;
        use crate::core::scene::{SceneNode, TextNode};
        use crate::widgets::flex::Flex;
        fn collect(nodes: &[SceneNode], glyphs: &mut Vec<TextNode>) {
            for node in nodes {
                match node {
                    SceneNode::Text(text) if text.text == "A" || text.text == "query" => {
                        glyphs.push(text.clone())
                    }
                    SceneNode::RetainedFragment(fragment) => collect(&fragment.children, glyphs),
                    SceneNode::Clip(clip) => collect(&clip.children, glyphs),
                    _ => {}
                }
            }
        }
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(Flex::row().with_align_items(Alignment::Stretch)),
            None,
            0,
        );
        let tag = tree.add_child(
            root,
            Box::new(
                TagInput::new()
                    .with_items(vec![TagItem {
                        id: 1,
                        label: "A".into(),
                        group: None,
                        enabled: true,
                    }])
                    .with_selection(&[1])
                    .with_tag_creation(TagCreationMode::Hybrid),
            ),
            None,
            0,
        );
        tree.add_child(
            root,
            Box::new(TextArea::new().with_fixed_height(80.0)),
            None,
            1,
        );
        tree.set_flex(
            tag,
            crate::core::layout::FlexParams {
                grow: 0.0,
                shrink: 0.0,
                basis: 200.0,
            },
        );
        let mut f = Fixture::from_tree(tree, root, UiInteractionPolicy::PointerDriven);
        let rect = f.tree.get_absolute_paint_rect(tag).unwrap();
        assert_eq!(rect.height, f.rect().height);
        assert!(rect.height > Theme::dark().geometry.text_field.height);
        assert!(
            rect.width.is_finite() && rect.width > 80.0,
            "Tag allocation: {rect:?}"
        );
        let point = Point::new(rect.x + 70.0, rect.y + 10.0);
        f.batch(vec![
            button(point, PointerButton::Primary, RawButtonState::Pressed),
            button(point, PointerButton::Primary, RawButtonState::Released),
            RawInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                text: "query".into(),
                modifiers: Modifiers::default(),
            },
        ]);
        assert_eq!(
            f.domains.primary_state().focus_manager.focused(),
            f.tree.widget_id_for_node(tag),
            "Tag focus after routed edit entry; rect={rect:?}"
        );
        assert_eq!(
            f.domains.primary_state().keyboard_mode,
            crate::core::event::KeyboardAuthorityMode::Capture
        );
        f.frame();
        let owner = f.tree.widget_id_for_node(tag).unwrap();
        let editor = f.tree.composite_editor_id(owner).unwrap();
        assert_eq!(f.tree.composite_editor_snapshot(&editor).unwrap().text, "query");
        let mut glyphs = Vec::new();
        collect(&f.retained.local_fragment(owner).unwrap(), &mut glyphs);
        collect(&f.retained.local_fragment(editor.child()).unwrap(), &mut glyphs);
        assert_eq!(glyphs.len(), 2, "one host chip and one tree-owned editor text run");
        let theme = &f.app.context.theme;
        for (label, font_size) in [
            ("A", theme.typography.font_size),
            ("query", theme.typography.input_font_size),
        ] {
            let glyph = glyphs
                .iter()
                .find(|glyph| glyph.text == label)
                .expect("allocated control text");
            assert_eq!(glyph.font_size, font_size);
            let metrics = f.text.font_metrics(glyph.font_size);
            let actual_baseline = glyph.position.y + metrics.ascent;
            let expected_baseline = rect.y
                + crate::core::text_engine::compute_control_text_baseline_y(
                    rect.height,
                    metrics.ascent,
                    metrics.descent,
                    theme.typography.baseline_offset,
                );
            assert!(
                (actual_baseline - expected_baseline).abs() <= 0.001,
                "{label}: baseline={actual_baseline}, expected={expected_baseline}, rect={rect:?}"
            );
            assert!(
                glyph.position.y >= rect.y - 0.001
                    && actual_baseline + metrics.descent <= rect.bottom() + 0.001,
                "{label}: glyph metrics must fit the allocated control rect {rect:?}"
            );
        }
    }

    struct HideOnCapture {
        id: WidgetInternalId,
    }
    impl WidgetDowncast for HideOnCapture {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }
    impl Widget for HideOnCapture {
        fn id(&self) -> WidgetInternalId {
            self.id
        }
        fn layout(
            &mut self,
            _cx: &mut LayoutContext,
            _constraints: Constraints,
            _children: &[NodeId],
        ) -> crate::core::layout::LayoutResult {
            crate::core::layout::LayoutResult::fit(Size::new(300.0, 120.0))
        }
        fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}
        fn handle_event(
            &mut self,
            cx: &mut EventContext,
            event: &Event,
            phase: EventPhase,
        ) -> bool {
            if phase == EventPhase::Target
                && matches!(event, Event::Pointer(pe) if pe.kind == PointerEventKind::Down && pe.button == Some(PointerButton::Secondary))
            {
                cx.capture_pointer(PointerButton::Secondary);
                cx.request_cursor(CursorIcon::Hidden);
                true
            } else {
                false
            }
        }
    }

    #[test]
    fn dedicated_cursor_real_ui_thread_orders_batches_resize_hidden_and_shutdown() {
        use crate::widgets::split_pane::SplitPane;
        use std::sync::mpsc;
        use winit::window::CursorIcon as NativeCursor;

        fn receive_until(
            output: &mut UiThreadCursorOutput,
            events: &mut Vec<(Option<bool>, Option<NativeCursor>)>,
            ready: impl Fn(&[(Option<bool>, Option<NativeCursor>)]) -> bool,
        ) {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                output.drain_with(false, |visible, icon| events.push((visible, icon)));
                if ready(events) {
                    return;
                }
                assert!(
                    Instant::now() < deadline,
                    "cursor output timeout: {events:?}"
                );
                std::thread::sleep(Duration::from_millis(1));
            }
        }

        let (input_tx, input_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let (start_tx, start_rx) = mpsc::channel();
        let config = UiThreadConfig::new(
            Theme::dark(),
            Box::new(FontManagerTextEngine::new()),
            Constraints::loose(Size::new(300.0, 120.0)),
        )
        .with_ui_interaction_policy(UiInteractionPolicy::PointerDriven);
        let (worker, mut output) = spawn_ui_thread_with_cursor_output(
            config,
            move || {
                let mut tree = WidgetTree::new();
                let root = tree.create_root(
                    Box::new(SplitPane::horizontal(NodeId(0), NodeId(0))),
                    None,
                    0,
                );
                let leading = tree.add_child(root, Box::new(TextField::new()), None, 0);
                let trailing = tree.add_child(
                    root,
                    Box::new(HideOnCapture {
                        id: WidgetInternalId::new(),
                    }),
                    None,
                    1,
                );
                let split = tree
                    .node_mut(root)
                    .unwrap()
                    .widget
                    .as_any_mut()
                    .downcast_mut::<SplitPane>()
                    .unwrap();
                split.leading = leading;
                split.trailing = trailing;
                let fixture = Fixture::from_tree(tree, root, UiInteractionPolicy::PointerDriven);
                let rect = fixture.tree.get_rect(leading).unwrap();
                ready_tx
                    .send(Point::new(rect.x + rect.width + 1.0, 10.0))
                    .unwrap();
                start_rx.recv().unwrap();
                (fixture.tree, root)
            },
            input_rx,
            SceneSwapchain::new(),
        );
        let handle = ready_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let text = Point::new(10.0, 10.0);
        let outside = Point::new(400.0, 10.0);
        let hide = Point::new(290.0, 10.0);
        // Queue the entire sequence before the real loop can drain its first batch.
        // The second Hidden publication witnesses all preceding routed transitions.
        for event in [
            moved(text),
            key(KeyState::Down),
            moved(outside),
            key(KeyState::Up),
            moved(text),
            key(KeyState::Down),
            key(KeyState::Up),
            button(handle, PointerButton::Primary, RawButtonState::Pressed),
            moved(Point::new(250.0, 10.0)),
            key(KeyState::Down),
            button(handle, PointerButton::Secondary, RawButtonState::Pressed),
            key(KeyState::Up),
            button(text, PointerButton::Primary, RawButtonState::Released),
            button(text, PointerButton::Secondary, RawButtonState::Released),
            moved(text),
            button(hide, PointerButton::Secondary, RawButtonState::Pressed),
            key(KeyState::Down),
            key(KeyState::Up),
            moved(Point::new(289.0, 10.0)),
            button(outside, PointerButton::Secondary, RawButtonState::Released),
            // Keep this a new single press, not the double-click policy path.
            button(
                Point::new(280.0, 10.0),
                PointerButton::Secondary,
                RawButtonState::Pressed,
            ),
        ] {
            input_tx.send(event).unwrap();
        }
        start_tx.send(()).unwrap();
        let mut events = Vec::new();
        receive_until(&mut output, &mut events, |events| {
            events
                .iter()
                .filter(|(visible, _)| *visible == Some(false))
                .count()
                == 2
        });
        let icons: Vec<_> = events.iter().filter_map(|(_, icon)| *icon).collect();
        assert_eq!(
            &icons[..3],
            [
                NativeCursor::Text,
                NativeCursor::Default,
                NativeCursor::Text
            ]
        );
        let resize = icons
            .iter()
            .position(|icon| *icon == NativeCursor::ColResize)
            .expect("actual SplitPane resize output");
        let text_after_resize = icons[resize..]
            .iter()
            .position(|icon| *icon == NativeCursor::Text)
            .map(|index| resize + index)
            .expect("text after release");
        assert!(
            icons[resize..text_after_resize]
                .iter()
                .all(|icon| *icon == NativeCursor::ColResize),
            "{events:?}"
        );
        let first_hidden = events
            .iter()
            .position(|(visible, _)| *visible == Some(false))
            .unwrap();
        assert_eq!(
            &events[first_hidden..],
            [
                (Some(false), None),
                (Some(true), Some(NativeCursor::Default)),
                (Some(false), None),
            ],
            "keyboard and captured motion must preserve Hidden until release"
        );
        // Input disconnection retires actual pointer capture and drops the producer.
        drop(input_tx);
        worker.join().expect("dedicated UI thread panicked");
        events.clear();
        output.drain_with(false, |visible, icon| events.push((visible, icon)));
        assert_eq!(events, [(Some(true), Some(NativeCursor::Default))]);
        events.clear();
        output.drain_with(false, |visible, icon| events.push((visible, icon)));
        assert!(
            events.is_empty(),
            "closed output must not restore repeatedly"
        );
    }

    #[test]
    fn dedicated_cursor_destroyed_capture_owner_restores_native_output() {
        use std::sync::mpsc;
        use winit::window::CursorIcon as NativeCursor;
        let (sender, mut output) = cursor_output::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let (remove_tx, remove_rx) = mpsc::channel();
        let (finish_tx, finish_rx) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let mut fixture = Fixture::new(
                Box::new(HideOnCapture {
                    id: WidgetInternalId::new(),
                }),
                UiInteractionPolicy::PointerDriven,
            );
            fixture.cursor_sender = Some(sender);
            fixture.batch(vec![button(
                Point::new(10.0, 10.0),
                PointerButton::Secondary,
                RawButtonState::Pressed,
            )]);
            ready_tx.send(()).unwrap();
            remove_rx.recv().unwrap();
            fixture.tree.remove_node(fixture.root);
            let removed = fixture.tree.drain_pending_removals();
            fixture
                .router
                .on_widgets_destroyed(&removed, fixture.domains.primary_state_mut());
            fixture.settle(false, false);
            assert!(
                !fixture
                    .domains
                    .primary_state()
                    .pointer_capture_manager
                    .is_captured(PointerId::MOUSE)
            );
            ready_tx.send(()).unwrap();
            finish_rx.recv().unwrap();
        });
        ready_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let mut events = Vec::new();
        output.drain_with(false, |visible, icon| events.push((visible, icon)));
        assert_eq!(events, [(Some(false), None)]);
        remove_tx.send(()).unwrap();
        ready_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        events.clear();
        output.drain_with(false, |visible, icon| events.push((visible, icon)));
        assert_eq!(events, [(Some(true), Some(NativeCursor::Default))]);
        finish_tx.send(()).unwrap();
        worker.join().unwrap();
    }

    #[test]
    fn cursor_host_preserves_hidden_restoration_relative_lease_and_resize_producers() {
        let mut f = Fixture::new(
            Box::new(HideOnCapture {
                id: WidgetInternalId::new(),
            }),
            UiInteractionPolicy::PointerDriven,
        );
        f.batch(vec![button(
            Point::new(10.0, 10.0),
            PointerButton::Secondary,
            RawButtonState::Pressed,
        )]);
        assert!(!f.visible && f.router.cursor_hidden_sticky);
        f.output.clear();
        f.batch(vec![
            moved(Point::new(400.0, 10.0)),
            key(KeyState::Down),
            key(KeyState::Up),
        ]);
        assert!(f.output.is_empty() && !f.visible);
        f.router.cancel_all_pointer_sessions(
            crate::core::event::CancellationReason::SystemCancel,
            f.domains.primary_state_mut(),
        );
        f.router.reset_cursor_request();
        f.settle(false, false);
        assert!(f.visible && !f.router.cursor_hidden_sticky);
        assert_eq!(f.icon, CursorIcon::Default);
        f.output.clear();
        f.settle(true, true);
        assert!(f.output.is_empty());

        use crate::widgets::split_pane::SplitPane;
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(SplitPane::horizontal(NodeId(0), NodeId(0))),
            None,
            0,
        );
        let leading = tree.add_child(root, Box::new(TextField::new()), None, 0);
        let trailing = tree.add_child(root, Box::new(TextField::new()), None, 1);
        let split = tree
            .node_mut(root)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<SplitPane>()
            .unwrap();
        split.leading = leading;
        split.trailing = trailing;
        let mut f = Fixture::from_tree(tree, root, UiInteractionPolicy::PointerDriven);
        let leading_rect = f.tree.get_rect(leading).unwrap();
        let handle = Point::new(leading_rect.x + leading_rect.width + 1.0, 10.0);
        f.hover(handle, CursorIcon::ColResize);
        f.batch(vec![
            button(handle, PointerButton::Primary, RawButtonState::Pressed),
            moved(Point::new(250.0, 10.0)),
            key(KeyState::Down),
            button(handle, PointerButton::Secondary, RawButtonState::Pressed),
            key(KeyState::Up),
        ]);
        assert_eq!(f.icon, CursorIcon::ColResize);
        assert_eq!(
            f.domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE),
            f.tree.widget_id_for_node(root),
        );
        f.batch(vec![button(
            Point::new(250.0, 10.0),
            PointerButton::Primary,
            RawButtonState::Released,
        )]);
        assert_eq!(f.icon, CursorIcon::Text);
        assert!(
            !f.domains
                .primary_state()
                .pointer_capture_manager
                .is_captured(PointerId::MOUSE)
        );
        assert!(f.fusion.button_state().secondary);
        f.batch(vec![button(
            Point::new(250.0, 10.0),
            PointerButton::Secondary,
            RawButtonState::Released,
        )]);
        f.hover(Point::new(400.0, 10.0), CursorIcon::Default);
    }
}

#[cfg(test)]
mod concrete_animation_lifetime_tests {
    use super::*;
    use crate::core::animation::{
        Animation, AnimationDescriptor, AnimationSample, Easing, Playback, RepeatCount,
        TransitionHandle,
    };
    use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
    use crate::utils::id::WidgetInternalId;
    use crate::widgets::screen_host::ScreenHost;

    struct AnimatedOwner {
        id: WidgetInternalId,
        handle: Option<TransitionHandle>,
    }

    impl AnimatedOwner {
        fn new() -> Self {
            Self {
                id: WidgetInternalId::new(),
                handle: None,
            }
        }
    }

    impl WidgetDowncast for AnimatedOwner {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl Widget for AnimatedOwner {
        fn id(&self) -> WidgetInternalId {
            self.id
        }
        fn layout(
            &mut self,
            _cx: &mut LayoutContext,
            constraints: Constraints,
            _children: &[NodeId],
        ) -> crate::core::layout::LayoutResult {
            crate::core::layout::LayoutResult::fit(Size::new(
                constraints.max_width,
                constraints.max_height,
            ))
        }
        fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}
        fn hit_testable(&self) -> bool {
            false
        }
        fn update(&mut self, _dt: f32, cx: &mut UpdateContext<'_>) {
            if self.handle.is_none() {
                self.handle = Some(
                    cx.start_animation_descriptor(AnimationDescriptor::new(
                        Animation::new(0.0f32, 1.0, 1.0, Easing::Linear),
                        Playback::Loop(RepeatCount::Infinite),
                    ))
                    .unwrap()
                    .expect("canonical Widget Update receives animation authority"),
                );
            }
        }
    }

    fn handle(tree: &WidgetTree, node: NodeId) -> TransitionHandle {
        tree.node(node)
            .unwrap()
            .widget()
            .as_any()
            .downcast_ref::<AnimatedOwner>()
            .unwrap()
            .handle
            .unwrap()
    }

    #[test]
    fn timeline_contract_retained_replacement_cancels_predecessor_before_successor_update() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let node = tree.add_child(root, Box::new(AnimatedOwner::new()), None, 0);
        let owner = tree.node(node).unwrap().id();
        let theme = Theme::default();
        let icons = crate::core::icon::IconRegistry::new(&[]);
        let mut text = crate::platform::font_manager_text_engine::FontManagerTextEngine::new();
        let mut harness = RetainedSceneTestHarness::new();
        harness.advance_transition_time(0.0);
        harness.frame(
            &mut tree,
            root,
            Constraints::tight(Size::new(128.0, 32.0)),
            &theme,
            &mut text,
            &icons,
        );
        let predecessor = handle(&tree, node);
        assert_eq!(
            harness
                .transition_layer
                .timeline()
                .sample::<f32>(predecessor),
            AnimationSample::Active(0.0)
        );

        tree.replace_widget_only(node, Box::new(AnimatedOwner::new()));
        assert_eq!(tree.node(node).unwrap().id(), owner);
        // No intervening Timeline advance: the shared pre-Update lifetime cut
        // must cancel the dead instance before this successor starts.
        harness.frame(
            &mut tree,
            root,
            Constraints::tight(Size::new(128.0, 32.0)),
            &theme,
            &mut text,
            &icons,
        );
        let successor = handle(&tree, node);
        assert_ne!(predecessor, successor);
        assert_eq!(
            harness
                .transition_layer
                .timeline()
                .sample::<f32>(predecessor),
            AnimationSample::Cancelled
        );
        assert_eq!(
            harness.transition_layer.timeline().sample::<f32>(successor),
            AnimationSample::Active(0.0)
        );
        assert_eq!(harness.transition_layer.timeline().active_count(), 1);
        harness.advance_transition_time(0.25);
        assert_eq!(
            harness
                .transition_layer
                .timeline()
                .sample::<f32>(predecessor),
            AnimationSample::Missing
        );
        assert_eq!(
            harness.transition_layer.timeline().sample::<f32>(successor),
            AnimationSample::Active(0.25)
        );

        tree.remove_node(node);
        harness.frame(
            &mut tree,
            root,
            Constraints::tight(Size::new(128.0, 32.0)),
            &theme,
            &mut text,
            &icons,
        );
        assert_eq!(
            harness.transition_layer.timeline().sample::<f32>(successor),
            AnimationSample::Cancelled
        );
        assert!(!harness.transition_layer.has_active_animations());
        harness.advance_transition_time(0.5);
        assert_eq!(
            harness.transition_layer.timeline().sample::<f32>(successor),
            AnimationSample::Missing
        );
    }
}
