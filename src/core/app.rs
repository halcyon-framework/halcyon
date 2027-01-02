#[cfg(any(target_arch = "wasm32", test))]
use crate::core::event_router::browser_text::{BrowserTextAction, BrowserTextReport, BrowserTextSession, BrowserTextSource};
#[cfg(test)]
use crate::core::layout_transition::compute_interpolated_visual_rects;
#[cfg(test)]
use crate::core::overlay_root::DismissPolicy;
#[cfg(debug_assertions)]
use crate::core::scene_diff::{assert_identity_stability, trace_identity_changes};
use crate::{
    compositor::{Compositor, SceneKey, SurfaceId},
    core::{
        appearance::FrameworkAppearanceSnapshot,
        event::{FusedInputEvent, InteractionDomains, KeyboardAuthorityMode, RawInputEvent, SessionQualifiedInput, WindowId},
        event_router::{EventRouter, RelativePointerWindowFacts},
        focus_authority::FocusResolver,
        frame_projection_binding_registry::{
            FrameProjectionAuthorityAccess, FrameProjectionBinding, FrameProjectionBindingRegistry, FrameProjectionRuntimeAccess, FrameProjectionWindowAccess,
            NavigationProjectionSource, ScreenHostProjectionKey, pull_navigation_frame_projection,
        },
        frame_realization::{AppFrameAttempts, AppFrameCompileOutcome, AppFrameObserver, AppFrameRecorder, RequiredTextFaultGuard},
        input_fusion::InputFusion,
        layout::Constraints,
        layout_transition::{
            ActiveLayoutTransitions, AuthorizationContext, InterpolatedVisualRects, compute_current_layout_interpolated_visual_rects,
            resolve_layout_transition_candidates,
        },
        math::{Point, RectF, Size},
        navigation_orchestrator::{IncrementalSceneKeyAllocator, NavigationSurfaceOrchestrator, SceneKeyAllocator},
        overlay_domain_coordinator::OverlayDomainCoordinator,
        overlay_root::OverlayRoot,
        paint::PaintSink,
        rect_authority::{LayoutAuthorityGuard, PaintAuthorityGuard, TransitionAuthorityGuard, UpdateAuthorityGuard},
        relative_pointer::RelativePointerCancellationReason,
        scene::{RecycledSceneStorage, SceneBuilder, SceneFrame, SceneGraph, SceneNode, SceneSwapchain},
        scene_diff::{BasicCacheConsumer, CacheConsumers, SceneCache, SceneCacheExecutionMode, compute_scene_diff_for_cache, dispatch_cache_operations},
        scene_identity::SceneNodeKey,
        scheduler::HighFreqScheduler,
        scroll_link::ScrollLinkCoordinator,
        text_engine::TextEngine,
        theme::Theme,
        transition::TransitionLayer,
        widget::{LayoutContext, OverlayHitOutput, PaintContext, ScrollSyncInvalidation, UpdateContext},
        widget_tree::{NodeId, OverflowMode, OverlayHitEntry, WidgetDirty, WidgetTree},
    },
    model::{
        navigation_host::{NavigationHost, NavigationNodeId},
        notification::{NotificationAction, NotificationHandle, NotificationLevel, NotificationManager},
        signal_store::SignalStore,
        toast::{ToastAction, ToastHandle, ToastManager},
    },
    prelude::ScrollArea,
    renderer::{
        custom_render_prepare::{CustomRenderPresentationBindings, CustomRenderTargetSnapshot},
        image_binding::{ImageBinding, ImageBindingIdentity, ImageBindingInvalidations},
        sdf_frame_custody::{SdfFramePlan, SdfSceneCustody},
        sdf_material_status::SdfMaterialPublication,
        wgpu_renderer::WgpuRenderer,
    },
    runtime::ActionRegistry,
};
pub(crate) mod local_commands;
mod semantic_actions;
use crate::{
    platform::window::AppLoopEvent,
    utils::id::TreeWidgetId,
    widgets::{screen_host::ScreenHost, toast::ToastWidget},
};
use semantic_actions::SemanticActions;
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet, VecDeque},
    rc::Rc,
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError},
    },
};
use web_time::{Duration, Instant};

mod cursor_output;
#[cfg(test)]
mod hal425e_theme_tests;
mod screen;
mod ui_scale;
#[cfg(target_arch = "wasm32")]
mod web_navigation;
#[cfg(test)]
mod web_navigation_tests;
pub use cursor_output::UiThreadCursorOutput;
pub(crate) use screen::ScreenEntry;
pub use screen::{ModalStack, Screen, ScreenStack};
pub use semantic_actions::ActionBindingError;
use ui_scale::UiScaleState;
pub use ui_scale::{
    UiScale, UiScaleEffectiveSnapshot, UiScaleReceipt, UiScaleRejection, UiScaleRequestOutcome, UiScaleRequestStatus, UiScaleStatus, UiScaleTargetFailure,
    UiScaleTargetOutput, UiScaleTargetStatus, UiScaleValueError,
};
#[cfg(target_arch = "wasm32")]
pub use web_navigation::{WebContextMenuPolicyError, WebNavigation, WebNavigationIntentSink, WebNavigationRequestError, WebRouteError};

// The post-layout pass reads realized geometry without triggering realization
// (SPEC-HAL-131A INV-REALIZE-ORDER-2) or marking virtualization dirty
// (SPEC-HAL-131A Stage 16, INV-SCROLL-DIRTY-3). This flag only records the interval.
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
#[path = "../tests/app/shared_scene_key_allocator_tests.rs"]
mod shared_scene_key_allocator_tests;

// ============================================================================
// DEBUG: Layout Epoch Tracking for Paint-Without-Layout Detection
// ============================================================================
//
// INV-PAINT-REQUIRES-LAYOUT-EPOCH: A node may not be painted unless laid out
// in the current layout epoch.
//
// Incremented at start of layout_tree(). Stamped on nodes in layout_node().
// Asserted in paint_node() to catch paint-without-layout violations.

#[cfg(any(debug_assertions, test))]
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

fn apply_window_cursor(window: &winit::window::Window, event_router: &mut EventRouter, apply_default: bool, relative_locked: bool) {
    apply_event_router_cursor(event_router, apply_default, relative_locked, |visible, icon| {
        if let Some(visible) = visible {
            window.set_cursor_visible(visible);
        }
        if let Some(icon) = icon {
            window.set_cursor(crate::core::event::cursor_to_winit(icon));
        }
    });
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

fn publish_ui_cursor(output: Option<&cursor_output::CursorOutputSender>, event_router: &mut EventRouter, apply_default: bool, relative_locked: bool) {
    if let Some(output) = output {
        apply_event_router_cursor(event_router, apply_default, relative_locked, |visible, icon| {
            output.publish(visible, icon);
        });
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
#[cfg(any(debug_assertions, test))]
#[inline]
pub fn current_layout_epoch() -> u64 {
    LAYOUT_EPOCH.with(|e| e.get())
}

/// DEBUG: Increment layout epoch at start of layout pass.
#[cfg(any(debug_assertions, test))]
#[inline]
fn increment_layout_epoch() {
    LAYOUT_EPOCH.with(|e| e.set(e.get().wrapping_add(1)));
}

/// Returns the calling thread's diagnostic flag for the engine's anchor pass.
///
/// The engine sets this flag before collecting scroll requests and clears it on
/// normal return after processing layout anchors. All trees on the thread share
/// the flag. Nested calls or a caught panic can leave it out of sync with the pass.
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
        pub resize_events:              u32,
        pub mouse_move_events:          u32,
        pub layout_passes:              u32,
        pub layout_wrap_calls:          u32,
        pub layout_child_calls:         u32,
        pub relayout_child_calls:       u32,
        pub text_measure_calls:         u32,
        pub layout_time_us:             u64,
        pub text_time_us:               u64,
        pub frames:                     u32,
        pub local_paints:               u32,
        /// HAL_AUDIT_INVALIDATION: count of mark_layout_dirty calls
        pub invalidation_count:         u32,
        /// HAL_AUDIT_INVALIDATION: count of invalidations while LayoutAuthorityGuard held
        pub invalidation_during_layout: u32,
        /// Pipeline stage: build_scene (layout + paint)
        pub build_scene_time_us:        u64,
        /// Pipeline stage: draw_plan_builder.build_multi
        pub draw_plan_time_us:          u64,
        /// Pipeline stage: renderer.compile_multi (GPU buffer build)
        pub compile_time_us:            u64,
        /// Pipeline stage: renderer.render_multi (command encoding)
        pub render_time_us:             u64,
        /// Pipeline stage: queue.submit + present
        pub submit_time_us:             u64,
        last_report:                    Option<Instant>,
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
    add_build_scene_time_us as profiler_add_build_scene_time_us, add_compile_time_us as profiler_add_compile_time_us,
    add_draw_plan_time_us as profiler_add_draw_plan_time_us, add_layout_time_us as profiler_add_layout_time_us,
    add_render_time_us as profiler_add_render_time_us, add_submit_time_us as profiler_add_submit_time_us, add_text_time_us as profiler_add_text_time_us,
    inc_invalidation as profiler_inc_invalidation, inc_layout_child_call as profiler_inc_layout_child_call, inc_layout_pass as profiler_inc_layout_pass,
    inc_layout_wrap_call as profiler_inc_layout_wrap_call, inc_mouse_move_event as profiler_inc_mouse_move_event,
    inc_relayout_child_call as profiler_inc_relayout_child_call, inc_resize_event as profiler_inc_resize_event,
    inc_text_measure_call as profiler_inc_text_measure_call,
};

// Each diagnostic caches its own environment check on first use.
fn is_dump_layout_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("HAL_DUMP_LAYOUT").is_some())
}

fn is_assert_containment_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("HAL_ASSERT_CONTAINMENT").is_some())
}

/// Writes an indented layout dump of the supplied subtree to stderr.
///
/// The main frame calls this after layout. The presence of `HAL_DUMP_LAYOUT`
/// enables the dump at first use, regardless of its value, including `0`.
/// That result is cached. When disabled, the function returns immediately.
///
/// Starting at `root`, it follows child links and prints each node's widget
/// debug type, `NodeId`, parent-relative logical rectangle and stored
/// absolute paint rectangle. Unavailable absolute geometry is shown as a
/// zero rectangle.
///
/// One shared timestamp throttles dump starts across all roots to about
/// one per second. The timestamp lock is released before writing.
///
/// # Panics
///
/// Panics if the timestamp mutex is poisoned or writing to stderr fails.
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
            let abs_rect = tree.get_absolute_paint_rect(node_id).unwrap_or(RectF::zero());
            eprintln!(
                "[HAL_DUMP_LAYOUT] {}{} {:?} rect=({:.1},{:.1},{:.1},{:.1}) abs=({:.1},{:.1},{:.1},{:.1})",
                indent, type_name, node_id, rect.x, rect.y, rect.width, rect.height, abs_rect.x, abs_rect.y, abs_rect.width, abs_rect.height
            );
        }
    }

    for child_id in tree.children(node_id) {
        dump_node_recursive(tree, child_id, depth + 1);
    }
}

/// Reports child rectangles that extend beyond their parent to stderr.
///
/// The main frame calls this after layout. The presence of
/// `HAL_ASSERT_CONTAINMENT` enables the check at first use, regardless of its
/// value, including `0`. That result is cached. When disabled, the function
/// returns immediately.
///
/// For each direct child, the check compares its parent-relative rectangle
/// with the parent's width and height from local origin `(0, 0)`. It checks
/// left, top, right and bottom in that order. An edge must extend more than
/// 0.5 logical units to be reported.
///
/// The first offending edge for a parent is printed with both widgets'
/// debug types, node IDs and rectangles. The report ends that recursive
/// call. Its caller can continue other branches. Missing parent geometry
/// ends that branch. Intentional overflow can appear in the report, and
/// clipping is handled separately.
///
/// # Panics
///
/// Panics if writing the diagnostic to stderr fails.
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

    let parent_type = tree.node(node_id).map(|n| n.widget.debug_type_name()).unwrap_or("Unknown");

    const EPSILON: f32 = 0.5;

    for child_id in tree.children(node_id) {
        if let Some(child_rect) = tree.get_rect(child_id) {
            let child_type = tree.node(child_id).map(|n| n.widget.debug_type_name()).unwrap_or("Unknown");

            // Child coordinates start at the parent's local origin.
            let violations = [
                (child_rect.x < -EPSILON, "left"),
                (child_rect.y < -EPSILON, "top"),
                (child_rect.x + child_rect.width > parent_rect.width + EPSILON, "right"),
                (child_rect.y + child_rect.height > parent_rect.height + EPSILON, "bottom"),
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
                    // This return ends the current parent check. Ancestors can continue.
                    return;
                }
            }
        }

        check_containment_recursive(tree, child_id);
    }
}

// ============================================================================
// SPEC-HAL-042: Frame Loop & Engine Ticker
// SPEC-HAL-043: Frame Timers, Throttling, Idle Frames (Phase 1: API surface)
// ============================================================================

/// The reason recorded in [`FrameTime::reason`] when the ticker starts a frame.
///
/// The ticker starts with `Forced` pending. Each call to
/// [`EngineTicker::notify_reason`] replaces the pending reason. At frame start,
/// the ticker records that reason and resets the pending value to `Tick`,
/// the default. Rendering and presentation have separate frame decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrameReason {
    /// Input was reported to the ticker.
    Input,

    /// Animation or ongoing update work was reported to the ticker.
    Animation,

    /// A timer notification was reported to the ticker.
    Timer,

    /// An explicit frame request that keeps the ticker active.
    Forced,

    /// The default reason restored after a frame begins.
    #[default]
    Tick,
}

// SPEC-HAL-043 section 10 is draft timing context. This ticker enters Idle
// at frame start when the current and previous reasons are both Tick.
/// The ticker's activity state for [`EngineTicker::should_throttle`].
///
/// The ticker starts active. A non-`Tick` notification immediately sets
/// the state to [`Self::Active`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EngineActivity {
    /// The ticker's idle throttle is off.
    #[default]
    Active,

    /// Set at frame start when the current and previous reasons are both
    /// `Tick`. The idle throttle uses time since the last recorded render.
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

/// HAL-411 §4.5: one App admission cutoff for a native event batch.
#[derive(Default)]
pub(crate) struct NativeRedrawAdmission {
    consumed_in_batch: bool,
    work_after_cutoff: bool,
}

impl NativeRedrawAdmission {
    pub(crate) fn new_events(&mut self) {
        self.consumed_in_batch = false;
    }

    pub(crate) fn request_work(&mut self) {
        self.work_after_cutoff = true;
    }

    #[cfg(any(test, target_os = "linux"))]
    pub(crate) fn has_pending_work(&self) -> bool {
        self.work_after_cutoff
    }

    pub(crate) fn can_enter(&self, live_origin: bool) -> bool {
        live_origin && (!self.consumed_in_batch || self.work_after_cutoff)
    }

    pub(crate) fn consume(&mut self) {
        self.consumed_in_batch = true;
        self.work_after_cutoff = false;
    }
}

/// Owns the stable platform deadline for continuous engine work.
///
/// A deadline persists across event-loop callbacks. Recomputing `now + interval`
/// at callback entry and then immediately requesting redraw from `AboutToWait`
/// bypasses `WaitUntil` and permits an update-only widget to spin the loop.
#[derive(Debug)]
pub(crate) struct ContinuousFramePacer {
    next_tick:      Option<Instant>,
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
            next_tick:      None,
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
        let periods = elapsed.as_nanos().checked_div(self.frame_interval.as_nanos()).unwrap_or(0).saturating_add(1);
        self.next_tick = u32::try_from(periods)
            .ok()
            .and_then(|periods| self.frame_interval.checked_mul(periods))
            .and_then(|advance| deadline.checked_add(advance))
            .or_else(|| now.checked_add(self.frame_interval));
        true
    }
}

/// The shared timing sample and scheduling reason for a begun frame.
#[derive(Debug, Clone, Copy)]
pub struct FrameTime {
    /// Timestamp sampled or supplied at frame entry.
    pub now:         Instant,
    /// Elapsed time since the previous sample, or since ticker start for the
    /// first frame. An earlier sample yields zero.
    pub dt:          Duration,
    /// Zero-based index assigned to this frame.
    pub frame_index: u64,
    /// The reason pending when this frame began.
    pub reason:      FrameReason,
}

/// Tracks the frame clock, activity and render reference for idle throttling.
pub struct EngineTicker {
    start_time:        Instant,
    last_frame_time:   Instant,
    frame_index:       u64,
    pending_reason:    FrameReason,
    last_frame_reason: FrameReason,
    activity:          EngineActivity,
    // Throttling uses a caller-supplied reference separate from the frame sample.
    last_render_time:  Instant,
}

impl EngineTicker {
    /// Creates an active ticker with `start` as its first delta baseline and
    /// [`FrameReason::Forced`] as both the pending and previous reason.
    ///
    /// The render reference starts one idle interval before `start`, so the
    /// initial interval has already elapsed.
    pub fn new(start: Instant) -> Self {
        Self {
            start_time:        start,
            last_frame_time:   start,
            frame_index:       0,
            pending_reason:    FrameReason::Forced,
            last_frame_reason: FrameReason::Forced,
            activity:          EngineActivity::Active,
            last_render_time:  start - IDLE_FRAME_INTERVAL,
        }
    }

    /// Returns elapsed whole milliseconds from ticker start to `now`.
    /// A sample before the start yields zero.
    ///
    /// Pass `now` from the shared [`FrameTime`] for widget timing.
    pub fn frame_time_ms(&self, now: Instant) -> u64 {
        // SPEC-HAL-101 Stage-4 caret blinking uses these elapsed milliseconds.
        now.duration_since(self.start_time).as_millis() as u64
    }

    // Timeline evaluation uses the captured time in fractional seconds.
    pub(crate) fn timeline_time_secs(&self, now: Instant) -> f64 {
        now.duration_since(self.start_time).as_secs_f64()
    }

    /// Replaces the reason pending for the next frame.
    ///
    /// A [`FrameReason::Tick`] leaves activity as it is. Any other reason
    /// immediately sets activity to [`EngineActivity::Active`].
    pub fn notify_reason(&mut self, reason: FrameReason) {
        self.pending_reason = reason;
        if reason != FrameReason::Tick {
            self.activity = EngineActivity::Active;
        }
    }

    /// Reports whether the stored activity is [`EngineActivity::Idle`].
    pub fn is_idle(&self) -> bool {
        self.activity == EngineActivity::Idle
    }

    /// Returns the activity recorded by reason notifications and frame entry.
    pub fn activity(&self) -> EngineActivity {
        self.activity
    }

    /// Returns `true` when the ticker is idle and the elapsed time from the
    /// render reference to `now` is strictly below 33 ms.
    /// [`Self::mark_rendered`] updates that reference.
    pub fn should_throttle(&self, now: Instant) -> bool {
        // SPEC-HAL-043 §8 is draft background for this idle-only interval check.
        if self.activity != EngineActivity::Idle {
            return false;
        }
        now.duration_since(self.last_render_time) < IDLE_FRAME_INTERVAL
    }

    /// Begins a frame with one clock sample. Call once per distinct frame
    /// before executing its phases, and pass the returned timing to frame consumers.
    ///
    /// See [`Self::begin_frame_at`] for the shared layout reset and reason transition.
    ///
    /// # Panics
    ///
    /// In debug builds, panics under the same phase guard as [`Self::begin_frame_at`].
    pub fn begin_frame(&mut self) -> FrameTime {
        // SPEC-HAL-041 §12 is draft timing context for taking one sample for the frame.
        let now = Instant::now();
        self.begin_frame_at(now)
    }

    /// Begins a frame with the caller's `now` and resets layout-call accounting.
    ///
    /// Call once per distinct frame before executing its phases. The first delta
    /// uses the ticker start. Later deltas use the previous frame sample. An
    /// earlier `now` yields zero delta and becomes the next baseline.
    ///
    /// Records the pending reason and resets it to [`FrameReason::Tick`].
    /// Activity becomes idle when the previous and current reasons are both
    /// `Tick`, and active otherwise.
    ///
    /// # Panics
    ///
    /// In debug builds, panics if a frame critical section or update, layout,
    /// transition, or paint authority is active. This guard runs before the
    /// accounting reset or any ticker state changes.
    pub fn begin_frame_at(&mut self, now: Instant) -> FrameTime {
        // SPEC-HAL-042 §6.2 HAL-FRAME-BEGIN-ACCOUNTING-2026-10-08-A1 checks phase before the layout-accounting reset.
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

        // SPEC-HAL-043 §§6, 9–10 are draft timing context. Idle here requires two successive Tick reasons.
        if reason == FrameReason::Tick && self.last_frame_reason == FrameReason::Tick {
            self.activity = EngineActivity::Idle;
        } else {
            self.activity = EngineActivity::Active;
        }

        self.last_frame_reason = reason;
        self.pending_reason = FrameReason::Tick;

        FrameTime {
            now,
            dt,
            frame_index: prev_index,
            reason,
        }
    }

    /// Stores the caller's `now` as the render reference for
    /// [`Self::should_throttle`].
    pub fn mark_rendered(&mut self, now: Instant) {
        self.last_render_time = now;
    }
}

fn should_throttle_native_frame(ticker: &EngineTicker, now: Instant, tree: &WidgetTree, root: NodeId) -> bool {
    // HAL354: a settled paint/composition dependency is work for this already
    // delivered frame. Only authoritative Paint clears it. Do not require a
    // second wake, queue a future reason, or relax throttling for a clean Tick.
    ticker.should_throttle(now) && !tree.node(root).is_some_and(|node| node.dirty_composition)
}

// ============================================================================
// SPEC-HAL-042 Phase-2: Engine Frame Context
// ============================================================================

// SPEC-HAL-042 §5.4 provides the shared frame sample carried here.
/// Carries the shared [`FrameTime`] for a frame.
///
/// Keeping timing in this value lets callers pass the sample without borrowing
/// the renderer-owned text engine.
#[derive(Debug, Clone, Copy)]
pub struct EngineFrameContext {
    /// Timing and scheduling metadata captured at frame entry.
    pub time: FrameTime,
}

// ============================================================================
// SPEC-HAL-044: Build Scene (CPU-only, no GPU)
// ============================================================================

// ============================================================================
// SPEC-HAL-133: Pre-Layout Linked Scroll Processing
// ============================================================================

pub(crate) fn process_linked_scroll_intents(coordinator: &mut ScrollLinkCoordinator, tree: &mut WidgetTree) {
    // SPEC-HAL-133 INV-LINK-ORDER-1 and INV-LINK-ORDER-3 stage linked anchors before layout for post-layout resolution.
    let intents = coordinator.drain_intents();

    if intents.is_empty() {
        return;
    }

    // Snapshot stable node order before borrowing any targets mutably.
    let mut all_nodes = Vec::new();
    tree.for_each_node_in_stable_order(|node_id| {
        all_nodes.push(node_id);
    });

    for (group_id, intent) in intents {
        // A missing payload skips all targets in this SPEC-HAL-133 handoff (local INV-LINK-ANCHOR-2).
        // SPEC-HAL-133 INV-LINK-MODE-ANCHOR-1 forwards anchor identity and leaves offset resolution to each surface.
        let Some(anchor) = intent.anchor else {
            continue;
        };
        let intent_axis = intent.axis;

        for &node_id in &all_nodes {
            if let Some(scroll_area) = tree
                .node_mut(node_id)
                .and_then(|node| node.widget_mut().as_any_mut().downcast_mut::<ScrollArea>())
            {
                if scroll_area.scroll_group() == Some(group_id) {
                    // SPEC-HAL-133 INV-LINK-ORDER-2 mutates the mounted widget in place.
                    // Temporarily taking or replacing it would retire the concrete mount and every qualified G1 link.
                    // The target handles admission and axis checks. Missing content targets stay with the later resolver.
                    scroll_area.set_linked_anchor(anchor, intent_axis);
                }
            }
        }
    }
}

// ============================================================================
// SPEC-HAL-131A Stage 14: Post-Layout Anchor Resolution
// ============================================================================

/// Runs the engine's anchor pass for participating entries in the tree's
/// scroll-area index. Call after layout and realization, before reveal,
/// scroll synchronization and paint.
///
/// Takes direct List Y requests first and then generic content widget Y
/// requests. It applies the requests to their scroll owners before invoking
/// available ordinary anchor resolvers. Failed ordinary resolution retains
/// its dirty demand.
///
/// Each explicit layout-change transaction gets one attempt against the
/// completed geometry. A missing or invalid target cancels that transaction.
///
/// # Panics
///
/// Panics if a participating indexed scroll area is missing or stale, or if
/// its content is unwired, missing, or no longer its child. It also panics
/// if the tree cannot borrow the content and its owner as distinct nodes.
///
/// In debug builds, panics if a content rectangle is absent, or if content
/// with an anchor resolver has neither a positive width nor a positive height.
pub fn post_layout_resolve_scroll_anchors(tree: &mut WidgetTree) {
    post_layout_resolve_scroll_anchors_in_roots(tree, None);
}

fn frame_node_admitted(tree: &WidgetTree, node: NodeId, roots: Option<&[NodeId]>) -> bool {
    roots.is_none_or(|roots| roots.iter().any(|root| tree.is_descendant_or_same(node, *root)))
}

fn post_layout_resolve_scroll_anchors_in_roots(tree: &mut WidgetTree, roots: Option<&[NodeId]>) {
    use crate::widgets::{list::List, scroll_area::LayoutScrollAnchorResolution};

    // Mark the anchor-resolution interval through the normal exit below.
    ANCHOR_RESOLUTION_ACTIVE.with(|f| f.set(true));

    // Qualify the indexed owner and wired child pairs before taking requests.
    let mut work = Vec::new();

    for &scroll_id in tree.scroll_anchor_nodes() {
        if !frame_node_admitted(tree, scroll_id, roots) || !tree.participates_in_frame(scroll_id) {
            continue;
        }
        let scroll = tree
            .node(scroll_id)
            .and_then(|node| node.widget.as_any().downcast_ref::<ScrollArea>())
            .expect("post-layout anchors: indexed ScrollArea is missing or stale");
        let content_id = scroll.content();
        let content = tree.node(content_id).expect("post-layout anchors: invalid ScrollArea content pair");
        assert_eq!(content.parent(), Some(scroll_id), "post-layout anchors: wired content is not a child of its ScrollArea");
        work.push((scroll_id, content_id));
    }

    // Take List's direct Y requests for focus reveal before asking the generic hook.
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

    // The widget hook also supplies direct Y requests, including for ListViewBody.
    for &(scroll_id, content_id) in &work {
        if let Some(content_node) = tree.node_mut(content_id) {
            if let Some(scroll_y) = content_node.widget.take_requested_scroll_y() {
                direct_scroll_requests.push((scroll_id, scroll_y));
            }
        }
    }

    // The scroll owner applies the collected requests before ordinary anchors are resolved.
    for (scroll_id, scroll_y) in direct_scroll_requests {
        if let Some(scroll_node) = tree.node_mut(scroll_id) {
            if let Some(scroll) = scroll_node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                scroll.scroll_to_y(scroll_y);
            }
        }
    }

    // Split the borrows so content can provide the resolver while its ScrollArea updates in place.
    for (scroll_id, content_id) in work {
        // Read the rectangle for the debug check before taking the split borrow.
        #[cfg(debug_assertions)]
        let content_rect = tree.get_rect(content_id).expect("post-layout anchors: invalid ScrollArea content pair");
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

        // SPEC-HAL-131A INV-REALIZE-ORDER-1 requires completed realization. The debug check only tests for a positive dimension.
        #[cfg(debug_assertions)]
        debug_assert!(
            content_rect.width > 0.0 || content_rect.height > 0.0,
            "INV-REALIZE-ORDER-1 VIOLATION: Content node {:?} with anchor resolver not realized",
            content_id
        );

        // SPEC-HAL-131A INV-REALIZE-ORDER-2 resolves against existing geometry and leaves realization to layout.
        // SPEC-HAL-131A INV-SCROLL-DIRTY-3 allows scroll-state changes here and forbids marking virtualization dirty.
        scroll.post_layout_resolve_anchors(resolver);
    }

    // SPEC-HAL-352 INV-352-PIPELINE-3 reads completed geometry for explicit transactions. Only the owning ScrollArea mutates scroll state.
    let mut layout_anchor_work: Vec<(NodeId, Option<LayoutScrollAnchorResolution>)> = Vec::new();
    for &scroll_id in tree.scroll_anchor_nodes() {
        if !frame_node_admitted(tree, scroll_id, roots) || !tree.participates_in_frame(scroll_id) {
            continue;
        }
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
                    anchor_content_y:         anchor_rect.y,
                    affected_region_bottom_y: region_rect.y + region_rect.height,
                })
            });
        layout_anchor_work.push((scroll_id, resolution));
    }

    for (scroll_id, resolution) in layout_anchor_work {
        let Some(scroll) = tree.node_mut(scroll_id).and_then(|node| node.widget.as_any_mut().downcast_mut::<ScrollArea>()) else {
            continue;
        };
        // SPEC-HAL-352 INV-352-PIPELINE-5 gives explicit requests one attempt, including cancellation for a missing or invalid target.
        if let Some(resolution) = resolution {
            scroll.resolve_layout_anchor_transaction(resolution);
        } else {
            scroll.cancel_pending_layout_anchor();
        }
    }

    ANCHOR_RESOLUTION_ACTIVE.with(|f| f.set(false));
}

/// Synchronizes scroll-dependent content before layout. Using the current
/// position helps virtualized content prepare its visible window without lag
/// or gaps from a stale range.
///
/// Samples eligible indexed [`ScrollArea`]s through
/// [`ScrollArea::visual_scroll_y`]. This uses pending retained Y when present
/// and otherwise the effective visual Y including active slack. The walk
/// calls [`Widget::sync_scroll`](crate::core::widget::Widget::sync_scroll)
/// in the content subtree, skipping collapsed split branches and stopping
/// at nested scroll areas.
///
/// When the hook returns `true`, the pass marks the widget dirty for Layout
/// or Paint according to
/// [`Widget::scroll_sync_invalidation`](crate::core::widget::Widget::scroll_sync_invalidation).
pub fn pre_layout_sync_scroll_to_lists(tree: &mut WidgetTree) {
    pre_layout_sync_scroll_to_lists_in_roots(tree, None);
}

fn pre_layout_sync_scroll_to_lists_in_roots(tree: &mut WidgetTree, roots: Option<&[NodeId]>) {
    // SPEC-HAL-131A INV-PRE-SYNC-1 observes current scroll before the upcoming layout.
    let mut work: Vec<(NodeId, f32, NodeId)> = Vec::new();

    for &node_id in tree.scroll_anchor_nodes() {
        if !frame_node_admitted(tree, node_id, roots) || !tree.participates_in_frame(node_id) {
            continue;
        }
        if let Some(node) = tree.node(node_id) {
            if let Some(scroll) = node.widget.as_any().downcast_ref::<ScrollArea>() {
                // SPEC-HAL-352 INV-352-VIRT-1 uses visual Y to align realization with paint (local INV-LIST-VISUAL-SYNC-1).
                let scroll_y = scroll.visual_scroll_y();
                work.push((node_id, scroll_y, scroll.content()));
            }
        }
    }

    for (_scroll_id, scroll_y, content_id) in work {
        let mut to_visit = vec![content_id];
        while let Some(current_id) = to_visit.pop() {
            if tree.is_collapsed_split_child(current_id) {
                continue;
            }
            let invalidation = if let Some(node) = tree.node_mut(current_id) {
                // SPEC-HAL-131A L.5 INV-SCROLL-SYNC-SCOPE-1 keeps the parent sample out of nested scroll areas.
                if node.widget.as_any().downcast_ref::<ScrollArea>().is_some() {
                    continue;
                }
                // SPEC-HAL-131A INV-PRE-SYNC-2 makes ScrollCompute a List precondition for this call.
                if node.widget.sync_scroll(scroll_y) { Some(node.widget.scroll_sync_invalidation()) } else { None }
            } else {
                None
            };

            if let Some(invalidation) = invalidation {
                match invalidation {
                    // SPEC-HAL-131A INV-PRE-SYNC-3 propagates the Layout response to the upcoming layout.
                    ScrollSyncInvalidation::Layout => tree.mark_layout_dirty(current_id),
                    ScrollSyncInvalidation::Paint => tree.mark_paint_dirty(current_id),
                }
            }

            for child_id in tree.children(current_id) {
                to_visit.push(child_id);
            }
        }
    }
}

/// Reports the layout invalidation requested during
/// [`post_layout_sync_scroll_to_lists`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PostLayoutScrollSyncResult {
    /// `true` when this pass marks a widget layout-dirty after a Layout response.
    ///
    /// Only Layout responses from this pass count toward the flag. It records
    /// a request for a later layout cycle.
    pub layout_deferred: bool,
}

/// Reconciles scroll-dependent content after layout and the current anchor
/// and reveal work.
///
/// Resamples the vertical positions and visits content using the same rules
/// as [`pre_layout_sync_scroll_to_lists`]. Layout responses mark layout
/// dirty for a later cycle and set the result's `layout_deferred` flag.
/// Paint responses mark paint dirty.
///
/// Updates the scroll area's compatibility cache only when its content
/// widget supplies separator bands.
pub fn post_layout_sync_scroll_to_lists(tree: &mut WidgetTree) -> PostLayoutScrollSyncResult {
    post_layout_sync_scroll_to_lists_in_roots(tree, None)
}

fn post_layout_sync_scroll_to_lists_in_roots(tree: &mut WidgetTree, roots: Option<&[NodeId]>) -> PostLayoutScrollSyncResult {
    // SPEC-HAL-131A INV-PIPELINE-POST-SYNC and SPEC-HAL-134 §21.4 place this pass after anchors (local INV-SCROLL-SYNC-3).
    let mut result = PostLayoutScrollSyncResult::default();

    let mut work: Vec<(NodeId, f32, NodeId)> = Vec::new();

    for &node_id in tree.scroll_anchor_nodes() {
        if !frame_node_admitted(tree, node_id, roots) || !tree.participates_in_frame(node_id) {
            continue;
        }
        if let Some(node) = tree.node(node_id) {
            if let Some(scroll) = node.widget.as_any().downcast_ref::<ScrollArea>() {
                // SPEC-HAL-352 INV-352-VIRT-1 uses visual Y to align realization with paint (local INV-LIST-VISUAL-SYNC-1).
                let scroll_y = scroll.visual_scroll_y();
                work.push((node_id, scroll_y, scroll.content()));
            }
        }
    }

    // The engine delivers samples to content in the SPEC-HAL-134 §21.4 pipeline (local INV-SCROLL-SYNC-1).
    for (scroll_id, scroll_y, content_id) in work {
        let mut to_visit = vec![content_id];
        while let Some(current_id) = to_visit.pop() {
            if tree.is_collapsed_split_child(current_id) {
                continue;
            }
            let invalidation = if let Some(node) = tree.node_mut(current_id) {
                // SPEC-HAL-131A L.5 INV-SCROLL-SYNC-SCOPE-1 prunes nested scroll areas (local INV-SCROLL-SYNC-5).
                if node.widget.as_any().downcast_ref::<ScrollArea>().is_some() {
                    continue;
                }
                // Forward the owner sample to this widget under SPEC-HAL-134 §21.4 (local INV-SCROLL-SYNC-2).
                // The caller supplies the phase order in SPEC-HAL-131A L.4 (local INV-SCROLL-SYNC-4).
                if node.widget.sync_scroll(scroll_y) { Some(node.widget.scroll_sync_invalidation()) } else { None }
            } else {
                None
            };

            if let Some(invalidation) = invalidation {
                match invalidation {
                    ScrollSyncInvalidation::Layout => {
                        // SPEC-HAL-352 INV-352-VIRT-3 records layout demand for a later realization cycle.
                        tree.mark_layout_dirty(current_id);
                        result.layout_deferred = true;
                    }
                    ScrollSyncInvalidation::Paint => tree.mark_paint_dirty(current_id),
                }
            }

            for child_id in tree.children(current_id) {
                to_visit.push(child_id);
            }
        }

        // Keep the compatibility bands in content coordinates.
        // Ancestors decide resize admission using their current geometry.
        let separator_bands: Option<Vec<f32>> = tree.node(content_id).and_then(|node| node.widget.separator_hit_bands());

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

// Optional 3D transfer collector with an optional frame-attempt ID.
type FlatViewport3DFrameTransfer<'a> =
    Option<(&'a mut crate::three_d::transfer::FlatViewport3DTransfers, Option<crate::core::frame_realization::AppFrameAttemptId>)>;

#[cfg(test)]
fn pre_layout_update_widgets(
    tree: &mut WidgetTree,
    root: NodeId,
    dt: f32,
    transition_layer: &mut TransitionLayer,
    theme: &Theme,
    appearance: Option<&FrameworkAppearanceSnapshot>,
    flat_viewport3d: FlatViewport3DFrameTransfer<'_>,
) {
    pre_layout_update_widgets_with_geometry(tree, root, dt, transition_layer, theme, appearance, flat_viewport3d, None, 1.0);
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
    pre_layout_update_widgets_for_allocations(tree, root, dt, transition_layer, theme, appearance, flat_viewport3d, layout_transitions, scale_factor, &[]);
}

#[allow(clippy::too_many_arguments)]
fn pre_layout_update_widgets_for_allocations(
    tree: &mut WidgetTree,
    root: NodeId,
    dt: f32,
    transition_layer: &mut TransitionLayer,
    theme: &Theme,
    appearance: Option<&FrameworkAppearanceSnapshot>,
    flat_viewport3d: FlatViewport3DFrameTransfer<'_>,
    layout_transitions: Option<&ActiveLayoutTransitions>,
    scale_factor: f32,
    allocations: &[(NodeId, Option<FrameworkAppearanceSnapshot>, f32)],
) {
    if allocations.is_empty() {
        tree.sync_linked_horizontal_scroll_projections();
    } else {
        let roots: Vec<_> = allocations.iter().map(|(root, _, _)| *root).collect();
        tree.sync_linked_horizontal_scroll_projections_in_roots(Some(&roots));
    }
    let (mut transfers, cutoff_frame) = match flat_viewport3d {
        Some((transfers, frame)) => (Some(transfers), frame),
        None => (None, None),
    };
    // SPEC-HAL-021 §5.2 cancels playback for retired mounts before successors update and keeps cancellation observable this frame.
    // The caller's single Timeline advance owns time and retirement of terminal observations.
    transition_layer.animation_context().cancel_retired_widget_owners();
    let mut cx = UpdateContext::with_theme(Some(transition_layer.animation_context()), theme);
    cx.set_flat_viewport3d_transfers(transfers.as_deref_mut());
    // SPEC-HAL-411 §4.1 shares one timed Update traversal across admitted allocations before Layout (local INV-UPDATE-1).
    update_widget_recursive(tree, root, dt, &mut cx, appearance, layout_transitions, scale_factor, allocations);

    // At most one eligible owner transfer runs under the caller's Update authority, before Layout.
    // SPEC-HAL-354 INV-354-G1-CUTOFF ends producer borrows here after the sole traversal (FORBID-354-G1-SECOND-PASS).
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
    allocations: &[(NodeId, Option<FrameworkAppearanceSnapshot>, f32)],
) {
    let allocation = allocations.iter().find(|(host, _, _)| *host == node_id);
    // Multi-target Update prunes omitted allocated host subtrees. SPEC-HAL-162 §17.1 governs Closing at admission.
    if !allocations.is_empty() && tree.allocated_host(node_id) == Some(node_id) && allocation.is_none() {
        return;
    }
    let appearance = allocation.map_or(appearance, |(_, snapshot, _)| snapshot.as_ref());
    let scale_factor = allocation.map_or(scale_factor, |(_, _, scale)| *scale);
    let children: Vec<NodeId> = tree.children(node_id);
    let owner = tree.node(node_id).map(|node| node.id);
    let mut invalidations = (false, false, false);
    let mut needs_animation = false;
    if let Some(owner) = owner {
        cx.begin_widget_update_for_owner(owner);
        cx.prepare_flat_viewport3d_source(tree, owner);
        cx.set_appearance_facts(appearance.map(|snapshot| snapshot.for_owner(owner)));
        cx.set_composite_delegation(appearance.and_then(|snapshot| tree.composite_delegation(owner, snapshot)));
        let mut geometry = tree.own_presentation_geometry(node_id, scale_factor);
        // Withhold own geometry while an active transition on this node or an ancestor leaves its bounds unsettled.
        if let Some(transitions) = layout_transitions.filter(|transitions| transitions.has_active()) {
            let mut ancestor = Some(node_id);
            while let Some(id) = ancestor {
                let Some(node) = tree.node(id) else {
                    geometry = None;
                    break;
                };
                if transitions.get(node.id).is_some_and(|state| cx.animation_is_active(state.handle)) {
                    geometry = None;
                    break;
                }
                ancestor = node.parent;
            }
        }
        cx.set_own_presentation_geometry(geometry);
        if let Some((widget, mount)) = tree.widget_with_animation_mount_mut(node_id) {
            // SPEC-HAL-101 INV-101-CT-UPDATE gives composite children their own concrete-mount Update context.
            let mut own_cx = cx.for_widget_update(owner, mount);
            // SPEC-HAL-042 §5.4 forwards the caller's delta in seconds unchanged (local INV-UPDATE-2).
            // SPEC-HAL-042 §3.2 places widget-owned timed work here, including TextArea drag autoscroll (local INV-UPDATE-3).
            // Engine-owned scroll visuals advance before routing.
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
        update_widget_recursive(tree, child_id, dt, cx, appearance, layout_transitions, scale_factor, allocations);
    }
}

// ============================================================================
// SPEC-HAL-190: Deferred Mutation Phase
// ============================================================================

// SPEC-HAL-190 (draft) §15.1 describes this dispatch after event routing and before Layout.
fn run_deferred_mutation_phase_in_roots(tree: &mut WidgetTree, roots: Option<&[NodeId]>) {
    // SPEC-HAL-190 INV-INTENT-PROCESS-2 (draft) drains every nonempty batch before any owner call.
    let pending_intents = tree.drain_intent_buffers();

    for (owner_id, intents) in pending_intents {
        // SPEC-HAL-190 INV-INTENT-BEST-EFFORT (draft) drops a batch when its owner cannot be resolved.
        if let Some(node_id) = tree.find_by_id(owner_id) {
            // SPEC-HAL-162 §17.1 retains Closing widgets for orderly cleanup.
            // Drained batches outside the admitted roots are discarded without retry.
            if !tree.node_is_in_frame_roots(node_id, roots) {
                continue;
            }

            if let Some(node) = tree.node_mut(node_id) {
                // SPEC-HAL-190 (draft) owner retrieval uses direct widget exposure here (local INV-AUTH-OWNER-MECHANICAL).
                // Missing exposure for a buffered owner is a wiring mismatch. Its batch is discarded.
                if let Some(owner) = node.widget.as_authority_owner() {
                    // SPEC-HAL-190 INV-INTENT-PROCESS-1 (draft) calls the admitted owner once for its nonempty batch.
                    owner.process_intents(intents);
                }
            }
        }
    }
}

pub(crate) fn next_qualified_widget_input(
    tree: &WidgetTree,
    intake: &mut std::vec::IntoIter<crate::core::event::SessionQualifiedInput>,
    deferred: &mut Vec<crate::core::event::SessionQualifiedInput>,
) -> Option<crate::core::event::SessionQualifiedInput> {
    next_qualified_widget_input_in_root(tree, intake, deferred, None)
}

fn next_qualified_widget_input_in_root(
    tree: &WidgetTree,
    intake: &mut std::vec::IntoIter<crate::core::event::SessionQualifiedInput>,
    deferred: &mut Vec<crate::core::event::SessionQualifiedInput>,
    root: Option<NodeId>,
) -> Option<crate::core::event::SessionQualifiedInput> {
    let next = intake.next()?;
    if root.map_or_else(|| tree.has_pending_widget_availability(), |root| tree.has_pending_widget_availability_in_root(root)) {
        deferred.push(next);
        deferred.extend(intake.by_ref());
        None
    } else {
        Some(next)
    }
}

/// Rebuilds the tree's input projection snapshots after layout.
///
/// Clears all installed snapshots, then visits eligible nodes. Nodes without
/// an [`InputProjectionProvider`](crate::core::input_projection::InputProjectionProvider)
/// and providers with zero logical items are skipped. Ordinary providers publish
/// every available logical entry. A complete checked uniform offer shares its
/// frozen order and materializes only the unchanged authoritative realized range.
/// Only that range can supply realized widget hints in either path.
///
/// The installed snapshots supply read-only input lookups.
///
/// # Panics
///
/// With debug assertions enabled, panics if a nonempty provider supplies a
/// realized range whose start exceeds its end or whose end exceeds the item count.
pub fn post_layout_populate_input_projections(tree: &mut WidgetTree) {
    post_layout_populate_input_projections_in_roots(tree, None);
}

fn post_layout_populate_input_projections_in_roots(tree: &mut WidgetTree, roots: Option<&[NodeId]>) {
    use crate::core::input_projection::{InputProjection, InputProjectionEntry};

    // A rebuild for selected roots keeps snapshots outside those subtrees.
    if let Some(roots) = roots {
        tree.clear_input_projections_in_roots(roots);
    } else {
        tree.clear_input_projections();
    }

    // Save node keys before publishing snapshots back into the tree.
    let mut all_nodes = Vec::new();
    tree.for_each_node_in_stable_order(|node_id| {
        all_nodes.push(node_id);
    });

    for node_id in all_nodes {
        if !frame_node_admitted(tree, node_id, roots) {
            continue;
        }

        let Some(node) = tree.node(node_id) else {
            continue;
        };

        let Some(provider) = node.widget.as_input_projection_provider() else {
            continue;
        };

        let item_count = provider.logical_item_count();
        if item_count == 0 {
            continue;
        }

        let mut projection = InputProjection::new();
        let abs_rect = tree.get_absolute_paint_rect(node_id).unwrap_or(RectF::zero());
        projection.set_container(node.id, abs_rect);
        let uniform = provider.uniform_projection().filter(|snapshot| snapshot.order().len() == item_count);
        projection.set_content_extent(provider.content_width(), {
            // Use the last index's bottom for height, or zero if it has no bounds.
            let last_bounds = uniform
                .as_ref()
                .map_or_else(|| provider.logical_item_bounds(item_count - 1), |snapshot| snapshot.bounds(item_count - 1));
            if let Some(last_bounds) = last_bounds { last_bounds.y + last_bounds.height } else { 0.0 }
        });

        // Read the sole authoritative range once for both population policies.
        let realized_range = provider.realized_range();

        // The provider derives its range from visible range, item count and prefetch under SPEC-HAL-131B INV-VIRT-DECOUPLE-1.
        // Use the supplied range unchanged under SPEC-HAL-134 §16.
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

        let materialized = if uniform.is_some() { realized_range.clone() } else { 0..item_count };
        for i in materialized {
            let item = if let Some(snapshot) = &uniform {
                snapshot.bounds(i).zip(snapshot.order().id_at(i))
            } else {
                provider.logical_item_bounds(i).zip(provider.logical_item_id(i))
            };
            if let Some((bounds, id)) = item {
                // SPEC-HAL-131C INV-PROJECTION-CONSUMER-1 bounds widget lookup by the provider's unchanged range.
                let realized_widget = if realized_range.contains(&i) { provider.realized_widget_for_item(i) } else { None };

                // Logical entries can participate in projected input without a realized widget.
                projection.add_entry(InputProjectionEntry {
                    logical_id: id,
                    content_bounds: bounds,
                    realized_widget,
                    logical_index: i,
                });
            }
        }

        projection.set_logical_coverage(item_count, uniform);

        // Publish the completed snapshot under the provider node's key.
        // SPEC-HAL-131C INV-PROJECTION-SNAPSHOT-1 publishes the finished snapshot at the post-layout step.
        tree.install_engine_input_projection(node_id, projection);
    }
}

/// Requests a reveal for `focus_widget_id` after layout. The caller owns
/// focus selection, mount qualification and frame admission.
///
/// A missing target, geometry or ancestor scroll area ends the request.
/// Drag mode and a dirty ordinary anchor take precedence. The nearest
/// owner receives the allocation relative to its origin, interpreting content-owned
/// Y as viewport-local. Its shared `Nearest` reveal and competing-scroll rules
/// determine whether to move; explicit content-rectangle reveal remains separate.
///
/// A composed TabBar requires navigation to be enabled. It uses the current
/// enabled roving tab's primary rectangle, excluding its Close suffix.
/// A focused Close button uses its own widget allocation.
pub fn post_layout_reveal_focused_widget(tree: &mut WidgetTree, focus_widget_id: TreeWidgetId) {
    use crate::core::{event::ScrollAlign, scroll_container::ScrollInputMode};

    let Some(focus_node_id) = tree.find_node_by_widget_id(focus_widget_id) else {
        return;
    };

    let Some((scroll_node_id, allocation)) = focus_scroll_allocation(tree, focus_node_id) else {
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

    // Drag takes precedence here under SPEC-HAL-131A INV-SCROLL-ARBITRATION-1. The owner checks competing input below.
    if in_drag_mode {
        return;
    }

    // A dirty ordinary anchor retains precedence over a focus reveal.
    if has_pending_anchor {
        return;
    }

    if let Some(scroll_node) = tree.node_mut(scroll_node_id) {
        if let Some(scroll) = scroll_node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
            scroll.resolve_focus_allocation(allocation, ScrollAlign::Nearest);
        }
    }
}

// Application and prediction use the same focused region and nearest owner.
// ScrollArea alone interprets the allocation's vertical translation contract.
fn focus_scroll_allocation(tree: &WidgetTree, focus: NodeId) -> Option<(NodeId, RectF)> {
    let mut rect = tree.get_absolute_paint_rect(focus)?;

    // A composed tab strip reveals its roving tab's primary region.
    if let Some(bar) = tree
        .node(focus)
        .and_then(|node| node.widget.as_any().downcast_ref::<crate::widgets::tab_bar::TabBar>())
        .filter(|bar| bar.is_composed())
    {
        if !bar.navigation_enabled() {
            return None;
        }

        let primary = bar.roving_target().and_then(|id| bar.primary_rect(id))?;
        rect = primary.translate(rect.x, rect.y);
    }

    // Use the nearest ScrollArea's paint origin for the reveal allocation.
    let mut current = tree.parent(focus);
    while let Some(id) = current {
        let node = tree.node(id)?;
        if node.widget.as_any().is::<ScrollArea>() {
            let origin = tree.get_absolute_paint_rect(id)?;
            return Some((id, RectF::new(rect.x - origin.x, rect.y - origin.y, rect.width, rect.height)));
        }

        current = node.parent;
    }

    None
}

struct TabStripRevealContext<'a> {
    domains:    &'a InteractionDomains,
    window:     WindowId,
    input_root: &'a crate::core::widget_tree::WidgetMountToken,
}

fn tab_strip_input_root(app: &AppRoot, tree: &WidgetTree) -> Option<crate::core::widget_tree::WidgetMountToken> {
    tree.widget_id_for_node(app.active_input_root_node())
        .and_then(|owner| tree.concrete_mount(owner))
}

fn qualify_tab_strip_reveal(
    tree: &WidgetTree,
    allocation_root: NodeId,
    request: &crate::core::event_router::TabStripReveal,
    context: TabStripRevealContext<'_>,
) -> Option<TreeWidgetId> {
    // SPEC-HAL-420 rechecks deferred strip reveal in the current window, input domain and admitted layout.
    if context.domains.active_window() != Some(context.window) {
        return None;
    }
    let domain = context.domains.domain_for_window(context.window)?;
    let state = context.domains.state(domain)?;
    if state.keyboard_mode != KeyboardAuthorityMode::Navigation
        || state.ui_interaction_policy() != crate::core::event::UiInteractionPolicy::NavigationAndCapture
        || !context.input_root.is_live()
        || tree.concrete_mount(context.input_root.owner()).as_ref() != Some(context.input_root)
    {
        return None;
    }
    let input_root = tree.find_by_id(context.input_root.owner())?;
    let owner = request.mount.owner();
    // A real Close can now own focus, which makes the old strip request stale.
    if !request.mount.is_live() || state.focus_manager.focused_mount(tree).as_ref() != Some(&request.mount) {
        return None;
    }
    let node = tree.find_by_id(owner).filter(|node| {
        tree.is_descendant_or_same(*node, allocation_root) && tree.is_descendant_or_same(*node, input_root) && tree.participates_in_frame(*node)
    })?;
    // SPEC-HAL-420 requires completed layout. The cached constraints are available in every profile.
    let stored = tree.node(node).filter(|node| node.last_constraints.is_some() && !node.dirty_layout)?;
    let bar = stored.widget.as_any().downcast_ref::<crate::widgets::tab_bar::TabBar>()?;
    if !bar.is_composed() || !bar.navigation_enabled() || bar.roving_target() != Some(request.tab) || bar.primary_rect(request.tab).is_none() {
        return None;
    }
    // The bar must still be the viewport's immediate content on the matching axis.
    let viewport = tree.parent(node)?;
    tree.node(viewport)
        .and_then(|node| node.widget.as_any().downcast_ref::<ScrollArea>())
        .filter(|area| area.content() == node && area.document_strip_axis() == Some(bar.axis()))?;
    Some(owner)
}

fn post_layout_reveal_requests(
    tree: &mut WidgetTree,
    root: NodeId,
    focus: Option<TreeWidgetId>,
    strip: Option<crate::core::event_router::TabStripReveal>,
    state: Option<&crate::core::event::InteractionDomainState>,
    strip_context: Option<TabStripRevealContext<'_>>,
) {
    // SPEC-HAL-420 checks applicability before coalescing. A stale strip request has no fallback and leaves ordinary focus available.
    let strip_owner = strip
        .as_ref()
        .zip(strip_context)
        .and_then(|(request, context)| qualify_tab_strip_reveal(tree, root, request, context));
    // Coincident qualified requests share a single reveal.
    let coincident = strip_owner.is_some() && focus == strip_owner;
    if let Some(owner) = focus.filter(|owner| !coincident && state.is_none_or(|state| state.focus_manager.focused() == Some(*owner))) {
        if tree.find_by_id(owner).is_some_and(|node| tree.is_descendant_or_same(node, root)) {
            post_layout_reveal_focused_widget(tree, owner);
        }
    }
    if let Some(owner) = strip_owner {
        post_layout_reveal_focused_widget(tree, owner);
    }
}

/// Content and top-left position for one tooltip, ready to paint.
///
/// Pass this snapshot as `tooltip_render` to [`build_scene`] or its variants.
/// The caller decides when the tooltip is visible and where it belongs. The
/// snapshot carries no timer, widget identity or window association. A root
/// with modal composition suppresses this unowned tooltip.
#[derive(Clone, PartialEq)]
pub struct TooltipRenderState {
    /// Top-left position of the tooltip in the coordinate space used by paint.
    pub anchor: crate::core::math::Point,

    /// Informational content to draw at that position.
    pub content: crate::model::tooltip::TooltipPayload,
}

#[derive(Clone, Copy)]
enum TooltipSceneInput<'a> {
    Explicit(Option<&'a TooltipRenderState>),
    Managed {
        visible_target: Option<&'a crate::model::tooltip::TooltipTrigger>,
        pointer:        Point,
        viewport:       RectF,
    },
}

impl TooltipSceneInput<'_> {
    fn owner(self) -> Option<TreeWidgetId> {
        match self {
            Self::Managed { visible_target, .. } => visible_target.map(|target| target.widget_id),
            Self::Explicit(_) => None,
        }
    }

    fn resolve(self, triggers: &[crate::model::tooltip::TooltipTrigger], theme: &Theme, text_engine: &mut dyn TextEngine) -> Option<TooltipRenderState> {
        let (visible_target, pointer, viewport) = match self {
            Self::Explicit(explicit) => return explicit.cloned(),
            Self::Managed {
                visible_target,
                pointer,
                viewport,
            } => (visible_target, pointer, viewport),
        };
        let target = visible_target?;
        let current = triggers.iter().find(|trigger| trigger.trigger_rect.contains(pointer))?;
        // Two regions of one widget can have different tips. Keep the manager's
        // dwell only for the same widget and rectangle, then use the current text
        // and placement. A different target must wait for the next Update.
        if current.widget_id != target.widget_id || current.trigger_rect != target.trigger_rect {
            return None;
        }
        let crate::model::tooltip::TooltipPayload::Text(text) = &current.content;
        let size = crate::widgets::tooltip_surface::measure_text(text_engine, theme, text);
        Some(TooltipRenderState {
            anchor:  crate::model::tooltip::compute_tooltip_anchor(current.trigger_rect, size, viewport, theme.tooltip.gap, current.placement),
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
    manager.is_visible().then(|| manager.hover_target_snapshot()).flatten()
}

fn publish_tooltip_triggers(manager: &mut crate::model::tooltip::TooltipManager, triggers: Vec<crate::model::tooltip::TooltipTrigger>, pointer: Point) -> bool {
    let previous = manager.hover_target_snapshot();
    // Even a reused scene contributes its tooltip regions (SPEC-HAL-354 §3).
    // Replace the entire set, including an empty one, so removed regions cannot
    // survive. The next Update reconciles hover. A change in content or placement
    // alone requests that check without making this a different dwell target.
    *manager.triggers_mut() = triggers;
    match (previous.as_ref(), manager.find_trigger_at(pointer.x, pointer.y)) {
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

fn should_suppress_tooltips(widget_tree: &WidgetTree, keyboard_mode: KeyboardAuthorityMode, any_pointer_captured: bool, active_drag: bool) -> bool {
    keyboard_mode == KeyboardAuthorityMode::Capture || any_pointer_captured || active_drag || widget_tree.has_blocking_overlay_hit_region()
}

/// Builds a scene without a window's interaction domains.
///
/// Use [`build_scene_with_appearance`] when controls such as buttons need the
/// window's focus and capture state to resolve their appearance.
///
/// Pass an empty `tooltip_triggers` vector to collect this scene's hover regions.
/// The builder appends regions even when `tooltip_render` is `None`. Supply a
/// [`TooltipRenderState`] separately to request a visible tooltip.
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
    )
    .scene
    .expect("fresh build_scene must produce a scene")
}

struct SceneBuildOutcome {
    scene:            Option<SceneGraph>,
    visual_changed:   bool,
    needs_next_frame: bool,
    material_pending: bool,
    plot_evidence:    Vec<crate::plot::PlotPreparationEvidence>,
}

#[must_use]
enum SceneBuildContinuation {
    Deferred(SceneBuildOutcome),
    Paint(ScenePaintContinuation),
}

/// Same-attempt owned paint inputs; no Widget, tree or text-engine borrow escapes.
struct ScenePaintContinuation {
    tree_lifetime:             crate::core::widget_tree::WidgetTreeLifetimeToken,
    root:                      NodeId,
    root_owner:                Option<TreeWidgetId>,
    frame_time_ms:             u64,
    scale_factor:              f32,
    custom_render_target:      Option<CustomRenderTargetSnapshot>,
    appearance:                Option<FrameworkAppearanceSnapshot>,
    focused_widget:            Option<TreeWidgetId>,
    keyboard_mode:             KeyboardAuthorityMode,
    active_drag:               Option<RetainedDragState>,
    interpolated_rects:        InterpolatedVisualRects,
    front_publication_changed: bool,
    plot_evidence:             Vec<crate::plot::PlotPreparationEvidence>,
    force_scene:               bool,
}

// Resource-only engine hook. It cannot mutate the tree or rerun Widget Update.
type CanonicalPrePaintHook = fn(&mut WgpuRenderer, &WidgetTree, &mut RetainedSceneCache);

fn prepare_canonical_sdf_materials(renderer: &mut WgpuRenderer, tree: &WidgetTree, cache: &mut RetainedSceneCache) {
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
    let staging = cache.sdf_material_staging.get_or_insert_with(Default::default);
    if eligible.is_empty() {
        staging.prepare_before_paint(renderer, &current, &selected);
    } else {
        staging.prepare_with_active_size_replacements(renderer, &current, &selected, &eligible);
    }
    if current.is_empty() && staging.is_empty() {
        cache.sdf_material_staging = None;
    }
}

/// Builds a scene using the window's interaction domains for control appearance.
///
/// Unlike [`build_scene`], this entry point supplies the window and domain state
/// needed to paint controls such as buttons. Begin each frame once through
/// `EngineTicker` and pass the returned timing here. This call does not reset
/// layout accounting or start another frame.
///
/// As in [`build_scene`], `tooltip_triggers` collects hover regions and
/// `tooltip_render` supplies an independently positioned tooltip.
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
    )
    .scene
    .expect("fresh build_scene_with_appearance must produce a scene")
}

mod transient_presentation;
use transient_presentation::PresentationRuntime;

struct GestureSceneAccess<'a> {
    domains:          &'a mut InteractionDomains,
    window:           WindowId,
    router:           &'a mut EventRouter,
    fusion:           &'a mut InputFusion,
    strip_input_root: Option<crate::core::widget_tree::WidgetMountToken>,
}

struct SessionInputDelivery<'a>(&'a crate::core::event::SessionQualifiedInput);

enum DeferredAppInput {
    Raw(RawInputEvent),
    NativeRaw(DeferredNativePointer),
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

/// Preserve physical client facts until the receiving attachment's geometry
/// is ready. This is the original ordinary event, not another input stream.
struct DeferredNativePointer {
    window:                   WindowId,
    event:                    winit::event::WindowEvent,
    previous_physical_cursor: (f64, f64),
    modifiers:                crate::core::event::Modifiers,
    time:                     Instant,
    source:                   Option<crate::core::event::native_geometry::NativePointerSample>,
}

impl DeferredAppInput {
    fn native(
        raw: RawInputEvent,
        source: Option<crate::core::event::native_geometry::NativePointerSample>,
        event: &winit::event::WindowEvent,
        previous_physical_cursor: Option<(f64, f64)>,
        modifiers: crate::core::event::Modifiers,
    ) -> Self {
        if !cfg!(target_arch = "wasm32") {
            let time = match &raw {
                RawInputEvent::PointerMoved { time, .. }
                | RawInputEvent::PointerButton { time, .. }
                | RawInputEvent::PointerWheel { time, .. }
                | RawInputEvent::Touch { time, .. } => Some(*time),
                _ => None,
            };
            if let Some(time) = time {
                return Self::NativeRaw(DeferredNativePointer {
                    window: raw.window_id(),
                    event: event.clone(),
                    previous_physical_cursor: previous_physical_cursor.unwrap_or((0.0, 0.0)),
                    modifiers,
                    time,
                    source,
                });
            }
        }
        Self::Raw(raw)
    }
}

/// Geometry deferral must preserve the existing captured owner's final
/// physical sample and forced loss, without admitting ordinary new hits.
fn native_raw_bypasses_geometry(raw: &RawInputEvent, state: &crate::core::event::InteractionDomainState) -> bool {
    matches!(raw, RawInputEvent::FocusChanged { .. })
        || state.native_geometry.as_ref().is_some_and(|owner| {
            owner.committed(crate::core::event::PointerId::MOUSE)
                && matches!(
                    raw,
                    RawInputEvent::PointerMoved { .. }
                        | RawInputEvent::PointerButton {
                            button: crate::core::event::PointerButton::Primary,
                            state: crate::core::event::RawButtonState::Released,
                            ..
                        }
                )
        })
}

fn native_input_bypasses_geometry(input: &SessionQualifiedInput, state: &crate::core::event::InteractionDomainState) -> bool {
    matches!(input.event(), FusedInputEvent::FocusChanged { .. })
        || state.native_geometry.as_ref().is_some_and(|owner| {
            owner.belongs_to_input(input)
                && matches!(
                    input.event(),
                    FusedInputEvent::PointerMove { .. }
                        | FusedInputEvent::DragUpdate { .. }
                        | FusedInputEvent::DragEnd { .. }
                        | FusedInputEvent::PointerUp { .. }
                )
        })
}

/// The raw prefix has already reached App ingress. Stop at a browser report,
/// which needs to see the results of every preceding qualified event.
fn fuse_deferred_raw_prefix(
    deferred: &mut VecDeque<DeferredAppInput>,
    fused: &mut Vec<SessionQualifiedInput>,
    fusion: &mut InputFusion,
    tree: &WidgetTree,
    domains: &mut InteractionDomains,
    admitted_scale: f32,
) {
    while matches!(deferred.front(), Some(DeferredAppInput::Raw(_) | DeferredAppInput::NativeRaw(_))) {
        let (raw, native) = match deferred.pop_front() {
            Some(DeferredAppInput::Raw(raw)) => (raw, None),
            Some(DeferredAppInput::NativeRaw(input)) => {
                let (x, y) = input.previous_physical_cursor;
                let previous = crate::utils::coords::physical_xy_to_logical_point(x, y, admitted_scale.into());
                let Some(raw) = crate::platform::window::convert_window_event_at(
                    &input.event,
                    input.window,
                    admitted_scale,
                    (previous.x, previous.y),
                    input.modifiers,
                    input.time,
                )
                .into_iter()
                .find_map(|event| if let crate::platform::window::HalcyonEvent::RawInput(raw) = event { Some(raw) } else { None }) else {
                    continue;
                };
                (raw, input.source)
            }
            _ => unreachable!("the raw prefix was just checked"),
        };
        let Some(domain) = domains.domain_for_window(raw.window_id()) else { continue };
        let Some(state) = domains.state_mut(domain) else { continue };
        let gate = EventRouter::relative_ingress_gate(state);
        fusion.process_raw_with_native_geometry(raw, domain, &mut state.gesture_registry, tree, gate.as_ref(), native, fused);
    }
}

// App-owned browser session, pending paste and viewport/focus continuation state.
#[cfg(any(target_arch = "wasm32", test))]
#[derive(Default)]
struct AppBrowserEditor {
    session:       Option<BrowserTextSession>,
    pending_paste: Option<crate::core::event_router::browser_paste::BrowserPaste>,

    // Viewport observations reenter the existing geometry path.
    visible_size:     Option<Size>,
    geometry_pending: bool,

    // Records whether retirement should restore focus from the proxy to the canvas.
    restore_canvas_focus: bool,
}

#[cfg(any(target_arch = "wasm32", test))]
impl AppBrowserEditor {
    fn retire_session(&mut self, #[cfg(target_arch = "wasm32")] browser_text: Option<&crate::platform::web::BrowserTextBridge>) {
        #[cfg(target_arch = "wasm32")]
        if let Some(text) = browser_text {
            // Remember proxy focus before retirement removes its DOM element.
            let restore_focus = self.restore_canvas_focus && text.has_proxy_focus();
            text.retire();

            if restore_focus {
                text.restore_canvas_focus();
            }
        }

        // Clear App ownership and retain the geometry update after viewport removal.
        self.session = None;
        self.geometry_pending |= self.visible_size.take().is_some();
        self.restore_canvas_focus = false;
    }

    fn record_proxy_paste(&self, deferred: &mut VecDeque<DeferredAppInput>) {
        if self.session.is_some() {
            deferred.push_back(DeferredAppInput::ProxyPaste);
        }
    }

    fn proxy_paste_pending(deferred: &VecDeque<DeferredAppInput>) -> bool {
        deferred.iter().any(|input| matches!(input, DeferredAppInput::ProxyPaste))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppInputDrain {
    LocalCommandsPending,
    Drained,
    AvailabilityPending,
    #[cfg(any(target_arch = "wasm32", test))]
    GeometryPending,
}

struct AppInputDelivery<'a> {
    app_root:                  &'a mut AppRoot,
    widget_tree:               &'a mut WidgetTree,
    event_router:              &'a mut EventRouter,
    interaction_domains:       &'a mut InteractionDomains,
    input_fusion:              &'a mut InputFusion,
    text_engine:               &'a mut dyn TextEngine,
    transition_layer:          &'a mut TransitionLayer,
    active_layout_transitions: &'a ActiveLayoutTransitions,
    tooltip_manager:           &'a mut crate::model::tooltip::TooltipManager,
    last_pointer_pos:          &'a mut Point,
    window:                    Option<&'a winit::window::Window>,
    viewport:                  RectF,
    #[cfg(any(target_arch = "wasm32", test))]
    browser:                   &'a mut AppBrowserEditor,
    #[cfg(target_arch = "wasm32")]
    browser_text:              Option<&'a crate::platform::web::BrowserTextBridge>,
    #[cfg(target_os = "ios")]
    ios_choice:                &'a mut crate::platform::native_choice_ios::NativeChoiceHost,
    #[cfg(all(target_os = "macos", debug_assertions))]
    engine_conformance:        Option<&'a crate::platform::relative_pointer_macos_conformance::EngineRecorder>,
}

impl AppInputDelivery<'_> {
    #[cfg(any(target_arch = "wasm32", test))]
    fn drain_frame_input(
        &mut self,
        fused: &mut Vec<SessionQualifiedInput>,
        _deferred: &mut VecDeque<DeferredAppInput>,
        _geometry_pending: bool,
        default_cursor_event: &mut bool,
    ) -> AppInputDrain {
        let status = self.drain_ready(fused, default_cursor_event);
        if status == AppInputDrain::Drained {
            return self.drain_browser_input(fused, _deferred, _geometry_pending, default_cursor_event);
        }
        status
    }

    #[cfg(any(target_os = "ios", test))]
    fn settle_native_host_choice(&mut self, deferred: &mut VecDeque<DeferredAppInput>, geometry_pending: bool) -> bool {
        if geometry_pending
            || self.app_root.context.ui_scale.pending().is_some()
            || self.widget_tree.has_pending_widget_availability_in_root(self.app_root.active_root_node())
        {
            return false;
        }
        let Some(DeferredAppInput::HostChoice(reply)) = deferred.front() else {
            return false;
        };
        if reply.lease.press.window != self.app_root.composition_window {
            return false;
        }
        let Some(DeferredAppInput::HostChoice(reply)) = deferred.pop_front() else {
            unreachable!("the admitted host reply was just checked");
        };
        self.apply_host_choice(reply);
        true
    }

    /// Settle the ordinary qualified input lane. Taking the batch gives each
    /// event one terminal delivery and preserves its unread suffix at a cutoff.
    fn drain_ready(&mut self, fused_events: &mut Vec<SessionQualifiedInput>, default_cursor_event: &mut bool) -> AppInputDrain {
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
        let target_window = app_root.composition_window;
        let Some(target_domain) = interaction_domains.domain_for_window(target_window) else {
            return AppInputDrain::Drained;
        };

        // Observe genuine input for this composition before taking its qualified batch.
        if fused_events
            .iter()
            .any(|input| input.event().window_id() == target_window && !input.is_replayed())
        {
            app_root.observe_local_command_input();
        }

        let mut availability_intake = std::mem::take(fused_events).into_iter();
        loop {
            // Settle eligible actions and their navigation before selecting the next input.
            app_root.observe_action_window(interaction_domains.active_window());
            if app_root.has_pending_semantic_actions(widget_tree)
                || app_root.has_pending_local_commands()
                || (!availability_intake.as_slice().is_empty() && app_root.local_command_input_fence() != local_commands::InputFence::Ready)
            {
                app_root.flush_pending_actions_with_composite_editors(
                    widget_tree,
                    event_router,
                    interaction_domains.state_mut(target_domain).expect("admitted input domain"),
                    text_engine,
                );
                app_root.process_nav_queue_with_actions(
                    widget_tree,
                    event_router,
                    interaction_domains.state_mut(target_domain).expect("admitted input domain"),
                    text_engine,
                );
            }

            // Settle the native chrome owner before refreshing geometry admission.
            if let Some(window) = *window {
                let active = interaction_domains.active_window();
                app_root.settle_chrome_commands(
                    widget_tree,
                    event_router,
                    interaction_domains.state_mut(target_domain).expect("admitted input domain"),
                    active,
                    window,
                );
            }

            let active = interaction_domains.active_window();
            app_root.refresh_geometry_admission(
                widget_tree,
                event_router,
                interaction_domains.state_mut(target_domain).expect("admitted input domain"),
                active,
            );
            app_root.observe_action_route(widget_tree, interaction_domains.state(target_domain).expect("admitted input domain"));
            app_root.publish_action_exposures(widget_tree);

            // Preserve the availability tail while admitting native geometry bypass input.
            let state = interaction_domains.state(target_domain).expect("admitted input domain");
            let qualified = if state
                .native_geometry
                .as_ref()
                .is_some_and(|owner| owner.committed(crate::core::event::PointerId::MOUSE))
                && widget_tree.has_pending_widget_availability_in_root(app_root.active_root_node())
            {
                let mut ready = None;
                for input in availability_intake.by_ref() {
                    if native_input_bypasses_geometry(&input, state) {
                        ready = Some(input);
                        break;
                    }
                    fused_events.push(input);
                }
                ready
            } else {
                next_qualified_widget_input_in_root(widget_tree, &mut availability_intake, fused_events, Some(app_root.active_root_node()))
            };
            let Some(qualified) = qualified else {
                break;
            };

            // Derive relative routing facts from this envelope's original window.
            let event_window_id = qualified.event().window_id();
            let relative_facts = interaction_domains
                .domain_for_window(event_window_id)
                .map(|interaction_domain_id| RelativePointerWindowFacts {
                    window_id: event_window_id,
                    interaction_domain_id,
                    focused_window_id: interaction_domains.active_window(),
                    client_bounds: *viewport,
                });

            // Keep independent chrome eligible at an otherwise blocked local-command fence.
            let independent_chrome = app_root.local_command_input_fence() != local_commands::InputFence::Ready
                && app_root.independent_chrome_input(
                    widget_tree,
                    interaction_domains.state(target_domain).expect("admitted input domain"),
                    &qualified,
                    interaction_domains.active_window(),
                );

            // The admission owner preserves or cancels dependent input at its existing fence.
            match local_command_admit_input(
                app_root,
                widget_tree,
                event_router,
                interaction_domains.state_mut(target_domain).expect("admitted input domain"),
                text_engine,
                input_fusion,
                relative_facts,
                &qualified,
                fused_events,
                independent_chrome,
            ) {
                local_commands::InputFence::Ready => {}
                local_commands::InputFence::BudgetPending => continue,
                local_commands::InputFence::ProjectionRefused => continue,
            }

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
                    EventRouter::relative_ingress_gate(interaction_domains.state(target_domain).expect("admitted input domain")).is_some(),
                );
            }
            *default_cursor_event = false;

            // Keep terminal delivery guarded across every exit from this iteration.
            let _delivery = SessionInputDelivery(&qualified);
            let event = qualified.event().clone();

            // Offer host choice from this original touch terminal.
            #[cfg(target_arch = "wasm32")]
            event_router.set_host_choice_offer(
                if let (Some(text), Some(window), Some(motion)) = (*browser_text, *window, qualified.touch_motion())
                    && matches!(&event, FusedInputEvent::TouchUp { .. })
                {
                    text.choice().map(|choice| {
                        choice
                            .offer(window.id(), motion.native_contact)
                            .unwrap_or(crate::core::event_router::host_choice::HostOffer::MissingTrustedSelect)
                    })
                } else {
                    None
                },
            );

            #[cfg(target_os = "ios")]
            event_router.set_host_choice_offer(
                window
                    .as_ref()
                    .filter(|_| matches!(&event, FusedInputEvent::TouchUp { .. }))
                    .filter(|window| ios_choice.available(window))
                    .map(|_| crate::core::event_router::host_choice::HostOffer::Native(event.window_id())),
            );

            // SPEC-HAL-226A: Track pointer position for tooltip hover detection
            match &event {
                FusedInputEvent::PointerMove { pos, .. } | FusedInputEvent::PointerDown { pos, .. } | FusedInputEvent::PointerUp { pos, .. } => {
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

            // Capture the blueprint shortcut before ordinary active-window routing.
            if !independent_chrome
                && let Some(snapshot) = app_root.capture_blueprint_shortcut(&event, widget_tree, interaction_domains, event_router, text_engine)
            {
                write_blueprint_shortcut_snapshot(&snapshot);
                qualified.finish_delivery(true);
                continue;
            }

            // SPEC-HAL-151: Active-window gate - drop events from non-active windows
            // except FocusChanged, Resize, and Tick which are always routed
            if !interaction_domains.should_route_event(&event) {
                tracing::debug!("SPEC-HAL-151: Dropped event from non-active window {:?}", event.window_id().0);
                continue;
            }

            if matches!(&event, FusedInputEvent::FocusChanged { focused: true, .. }) {
                // Native App menus are installed by the selected composition's
                // existing host, rather than whichever window was created last.
                app_root.context.menu_model_installed = false;
            }

            // Cancel the losing window's relative lease and queued relative motion.
            if let FusedInputEvent::FocusChanged { window_id, focused: false, .. } = &event {
                if let Some(state) = interaction_domains.resolve_window_mut(*window_id) {
                    #[cfg(all(target_os = "macos", debug_assertions))]
                    if let Some(recorder) = engine_conformance {
                        recorder.record("engine_trigger", serde_json::json!({"trigger": "focus_loss"}));
                    }
                    event_router.cancel_active_relative_with_tree(widget_tree, state, RelativePointerCancellationReason::FocusLost, None);
                    input_fusion.discard_pending_relative_pointer();
                    #[cfg(all(target_os = "macos", debug_assertions))]
                    if let Some(recorder) = engine_conformance {
                        recorder.record_state("focus_loss", state);
                    }
                }
            }

            // SPEC-HAL-151: Handle FocusChanged specially for domain teardown
            let domain_state = if let FusedInputEvent::FocusChanged { window_id, focused, .. } = &event {
                match handle_window_focus_changed(interaction_domains, event_router, widget_tree, *window_id, *focused, text_engine) {
                    Some(state) => state,
                    None => {
                        tracing::debug!("SPEC-HAL-151: No domain for window {:?}, dropping FocusChanged", window_id.0);
                        continue;
                    }
                }
            } else {
                // SPEC-HAL-151: Resolve domain from window_id
                let window_id = event.window_id();
                match interaction_domains.resolve_window_mut(window_id) {
                    Some(state) => state,
                    None => {
                        tracing::debug!("SPEC-HAL-151: No domain for window {:?}, dropping event", window_id.0);
                        continue;
                    }
                }
            };

            // Reconcile popover lifetime before admitting the current App input session.
            app_root.reconcile_anchored_popover(widget_tree, event_router, domain_state, text_engine);
            if anchored_popover::consume_sequence_tail(widget_tree, event_router, domain_state, &qualified) {
                continue;
            }

            if !prepare_session_input_for_app(widget_tree, event_router, domain_state, &qualified) {
                continue;
            }

            *default_cursor_event = cursor_default_event(&event, domain_state.pointer_capture_manager.is_captured(crate::core::event::PointerId::MOUSE));

            // Escape cancels the active relative lease before normal dispatch.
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

            // Reconcile overlay takeover before routing a claimed relative sequence.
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

            // Refuse reserved fullscreen while an issued native geometry effect is unresolved.
            let unresolved_geometry = domain_state.native_geometry.as_ref().is_some_and(|owner| owner.has_unresolved_effect());
            let mut native_state_transition = false;
            let mut reserved_action = |reservation| {
                if reservation == crate::core::event::KeyboardKeyReservation::Fullscreen
                    && let Some(window) = *window
                {
                    if unresolved_geometry {
                        tracing::warn!("HAL424 fullscreen command refused while an issued geometry effect is unresolved");
                        return;
                    }

                    native_state_transition = true;
                    if window.fullscreen().is_some() {
                        window.set_fullscreen(None);
                    } else {
                        window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
                    }
                    window.request_redraw();
                }
            };

            // Independent chrome bypasses App interception and keeps its session route.
            let app_dispatch = if independent_chrome {
                false.into()
            } else {
                dispatch_session_input_to_app_root_with_captured_routing(
                    app_root,
                    widget_tree,
                    event_router,
                    domain_state,
                    &qualified,
                    text_engine,
                    Some(&mut reserved_action),
                    Some(transition_layer.animation_context()),
                    relative_facts,
                )
            };

            // A native state transition cancels the existing geometry interaction.
            if native_state_transition && domain_state.native_geometry.as_ref().is_some_and(|owner| owner.has_interaction_intent()) {
                if let Some(owner) = domain_state.native_geometry.as_mut() {
                    owner.cancel(None);
                }
                event_router.cancel_pointer_session_with_tree(
                    widget_tree,
                    crate::core::event::PointerId::MOUSE,
                    crate::core::event::CancellationReason::SystemCancel,
                    domain_state,
                );
            }

            cancel_relative_overlay_takeover(app_root, widget_tree, event_router, domain_state);
            #[cfg(any(target_arch = "wasm32", test))]
            if app_dispatch.blocks_browser_paste(&qualified, domain_state) {
                browser.pending_paste = None;
            }

            // Captured App keys settle their geometry before ending this envelope.
            if app_dispatch.handled {
                if app_dispatch.captured_key != crate::core::event_router::CapturedAppKeyOutcome::NotEligible {
                    let pending_focus = event_router.geometry_pending_focus_reveal();
                    geometry_effect_checkpoint(widget_tree, event_router, domain_state, Some((active_layout_transitions, transition_layer)), pending_focus);
                    let gate = EventRouter::relative_ingress_gate(domain_state);
                    input_fusion.reconcile_relative_ingress(gate.as_ref());
                }

                continue;
            }

            // Enforce the modal boundary before engine actions or ordinary widget routing.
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

            // Reconcile routed geometry and relative ingress before publishing host UI.
            let pending_focus = event_router.geometry_pending_focus_reveal();
            geometry_effect_checkpoint(widget_tree, event_router, domain_state, Some((active_layout_transitions, transition_layer)), pending_focus);
            let gate = EventRouter::relative_ingress_gate(domain_state);
            input_fusion.reconcile_relative_ingress(gate.as_ref());

            // Keep browser choice presentation bound to the engine's current lease.
            #[cfg(target_arch = "wasm32")]
            if let Some(choice) = browser_text.and_then(|text| text.choice()) {
                if let Some(request) = event_router.take_host_choice_request()
                    && (event_router.current_host_choice(widget_tree, input_root, domain_state, event.window_id()) != Some(&request.lease)
                        || !choice.arm(&request))
                {
                    event_router.retire_host_choice(&request.lease);
                }
                choice.retain(event_router.current_host_choice(widget_tree, input_root, domain_state, event.window_id()));
            }

            // The iOS presenter rechecks that same current-choice lease before presentation.
            #[cfg(target_os = "ios")]
            if let Some(window) = *window {
                if let Some(request) = event_router.take_host_choice_request() {
                    let lease = request.lease.clone();
                    if event_router.current_host_choice(widget_tree, input_root, domain_state, event.window_id()) != Some(&lease)
                        || !ios_choice.present(window, request)
                    {
                        event_router.retire_host_choice(&lease);
                    }
                }
                ios_choice.retain(event_router.current_host_choice(widget_tree, input_root, domain_state, event.window_id()));
            }

            // Keyboard activation retains the original trusted contact and accepted editor owner.
            #[cfg(target_arch = "wasm32")]
            if let (Some(text), Some(window)) = (*browser_text, *window)
                && let Some((motion, owner)) = event_router.take_touch_keyboard_activation()
                && text.trusted_touch_up(window.id(), motion.native_contact)
                && let Some(root) = app_root.browser_paste_root()
                && let Some((target, projection)) =
                    crate::core::event_router::browser_text::BrowserTextTarget::qualify(widget_tree, interaction_domains, WindowId::PRIMARY, root)
                && target.owner() == owner
                && text.activate(window.id(), motion.native_contact, &projection)
            {
                browser.session = Some(crate::core::event_router::browser_text::BrowserTextSession::new(target, projection));
            }

            #[cfg(all(target_os = "macos", debug_assertions))]
            if let Some(recorder) = engine_conformance {
                recorder.record_state("route", domain_state);
            }
        }

        // Finish this composition's managed geometry after the admitted batch.
        if let Some(window) = *window {
            let active = interaction_domains.active_window();
            app_root.settle_managed_geometry(
                widget_tree,
                event_router,
                interaction_domains.state_mut(target_domain).expect("admitted input domain"),
                active,
                window,
            );
        }

        // Distinguish remaining owner work from a fully drained input lane.
        if widget_tree.has_pending_widget_availability_in_root(app_root.active_root_node()) {
            AppInputDrain::AvailabilityPending
        } else if !fused_events.is_empty() {
            AppInputDrain::LocalCommandsPending
        } else {
            AppInputDrain::Drained
        }
    }

    #[cfg(any(target_arch = "wasm32", target_os = "ios", test))]
    fn apply_host_choice(&mut self, reply: crate::core::event_router::host_choice::ChoiceReply) {
        // Resolve the original request window before routing its lease reply.
        let Some(state) = self.interaction_domains.resolve_window_mut(reply.lease.press.window) else {
            return;
        };

        let root = self.app_root.active_input_root_node();
        self.event_router
            .route_host_choice(self.widget_tree, root, state, reply, self.text_engine, Some(self.transition_layer.animation_context()));

        // Reconcile reply effects through the existing geometry checkpoint.
        let pending_focus = self.event_router.geometry_pending_focus_reveal();
        geometry_effect_checkpoint(self.widget_tree, self.event_router, state, Some((self.active_layout_transitions, self.transition_layer)), pending_focus);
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
        // Bind the report to this session before entering the ordered deferred-input lane.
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
            // Geometry and UI-scale admission must settle before another browser delivery.
            if geometry_pending || self.browser.geometry_pending || self.app_root.context.ui_scale.pending().is_some() {
                return AppInputDrain::GeometryPending;
            }

            // Settle older fused input before consuming the next deferred host report.
            self.input_fusion.flush_with_gesture_sessions(fused);
            let status = self.drain_ready(fused, default_cursor_event);
            if status != AppInputDrain::Drained {
                return status;
            }

            // Recheck UI scale after fused delivery before continuing the host queue.
            if self.app_root.context.ui_scale.pending().is_some() {
                return AppInputDrain::GeometryPending;
            }

            // A canvas paste keeps the ordinary frame intake. A proxy paste
            // also waits for earlier browser reports, including its shortcut.
            if self.browser.pending_paste.is_some() && !AppBrowserEditor::proxy_paste_pending(deferred) {
                self.settle_browser_paste();

                // Honor the existing availability cutoff after paste settlement.
                if self.widget_tree.has_pending_widget_availability() {
                    return AppInputDrain::AvailabilityPending;
                }
            }

            // Preserve a consecutive raw-input prefix before the next host-specific item.
            if matches!(deferred.front(), Some(DeferredAppInput::Raw(_) | DeferredAppInput::NativeRaw(_))) {
                let scale = self.widget_tree.geometry_scale_for(self.app_root.active_root_node()).unwrap_or(1.0);
                fuse_deferred_raw_prefix(deferred, fused, self.input_fusion, self.widget_tree, self.interaction_domains, scale);
                continue;
            }

            match deferred.pop_front() {
                Some(DeferredAppInput::Browser { source, report }) => {
                    self.apply_browser_report(source, report, fused);
                }
                Some(DeferredAppInput::ProxyPaste) => self.settle_browser_paste(),
                Some(DeferredAppInput::HostChoice(reply)) => self.apply_host_choice(reply),
                Some(DeferredAppInput::Raw(_) | DeferredAppInput::NativeRaw(_)) => unreachable!("the raw prefix was just drained"),
                None => {
                    // Refresh only after the ordered deferred queue is empty.
                    self.refresh_browser_projection();
                    return if self.browser.geometry_pending { AppInputDrain::GeometryPending } else { AppInputDrain::Drained };
                }
            }
        }
    }

    fn settle_browser_paste(&mut self) {
        // Consume this paste once; routing revalidates its owner and source.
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

    fn current_browser_projection(&self) -> Option<(NodeId, crate::core::event_router::browser_text::BrowserTextProjection)> {
        let session = self.browser.session.as_ref()?;
        let root = self.app_root.browser_paste_root()?;
        let projection = session.target.current_projection(self.widget_tree, self.interaction_domains, root)?;
        Some((root, projection))
    }

    fn publish_browser_projection(&mut self, projection: crate::core::event_router::browser_text::BrowserTextProjection) {
        if let Some(session) = self.browser.session.as_mut() {
            #[cfg(target_arch = "wasm32")]
            if let Some(text) = self.browser_text {
                text.project(&projection);
            }

            // Retain the engine projection even when no host transport is present.
            session.projection = projection;
        }
    }

    fn refresh_browser_projection(&mut self) {
        if self.browser.session.is_none() {
            return;
        }

        // Publish the current projection or retire its matching browser session.
        if let Some((_, projection)) = self.current_browser_projection() {
            self.publish_browser_projection(projection);
            self.browser.restore_canvas_focus = false;
        } else {
            self.retire_browser_session();
        }
    }

    fn retire_browser_session(&mut self) {
        self.browser.retire_session(
            #[cfg(target_arch = "wasm32")]
            self.browser_text,
        );
    }

    fn apply_browser_report(&mut self, source: BrowserTextSource, report: BrowserTextReport, fused: &mut Vec<SessionQualifiedInput>) {
        // Ignore an old lease without retiring the current editor session.
        if !self.browser.session.as_ref().is_some_and(|session| session.owns_source(&source)) {
            return;
        }

        // A matching lease still needs a current engine-qualified projection.
        let Some((root, current)) = self.current_browser_projection() else {
            self.retire_browser_session();
            return;
        };

        let session = self.browser.session.as_mut().expect("qualified editor lease");
        match report {
            BrowserTextReport::Key { mut key, shortcut_text } => {
                use crate::core::event::{KeyCode, KeyState, KeyboardKeyReservation};
                // Preserve observed reservation and Escape/Tab restoration facts before fusion.
                if let RawInputEvent::Key {
                    key_code,
                    modifiers,
                    state,
                    repeat,
                    reservation,
                    ..
                } = &mut key
                {
                    *reservation = KeyboardKeyReservation::from_observed_key(*key_code, *modifiers, *state == KeyState::Down, *repeat);
                    self.browser.restore_canvas_focus |= matches!(key_code, KeyCode::Escape | KeyCode::Tab);
                }

                // Feed the key and its shortcut Text half through the original session ingress.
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
                self.event_router.request_browser_caret_reveal(&session.target);
            }
            BrowserTextReport::Blur => {
                // Cancel active composition before leaving Capture and retiring the proxy.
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
                self.event_router.notify_capture_leave(self.widget_tree, state, self.text_engine);
                self.retire_browser_session();
            }
            edit => {
                // Resynchronize to the engine projection before reconciling this observation.
                let source_is_current = source.matches_projection(&current);
                session.projection = current;

                // Stale Commit cancels active composition; other stale edits produce no action.
                let action = match edit {
                    BrowserTextReport::Commit(_) if !source_is_current => session.end_composition(String::new()),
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
                    BrowserTextReport::Select(anchor, head) => session.projection.select(anchor, head),
                    _ => unreachable!("non-edit reports were already handled"),
                };

                // Deliver only a reconciled action through the current editor owner.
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

fn observe_raw_geometry_allocation(tree: &mut WidgetTree, root: NodeId, raw: &RawInputEvent, scale: f32) {
    // Resize forwards the observed allocation with the supplied scale to the tree.
    if let RawInputEvent::Resize { width, height, .. } = raw {
        tree.observe_geometry_allocation(root, Constraints::loose(Size::new(*width, *height)), scale);
    }

    // Scale-factor observations update the same root's geometry scale.
    if let RawInputEvent::ScaleFactorChanged { scale_factor, .. } = raw {
        tree.observe_geometry_scale(root, *scale_factor);
    }
}

impl Drop for SessionInputDelivery<'_> {
    fn drop(&mut self) {
        self.0.finish_delivery(true);
    }
}

fn touch_contact_identity(event: &FusedInputEvent) -> Option<(WindowId, crate::core::event::PointerId)> {
    match event {
        FusedInputEvent::TouchDown { window_id, pointer_id, .. }
        | FusedInputEvent::TouchMove { window_id, pointer_id, .. }
        | FusedInputEvent::TouchUp { window_id, pointer_id, .. }
        | FusedInputEvent::TouchCancel { window_id, pointer_id, .. } => Some((*window_id, *pointer_id)),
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
            .filter(|pointer| state.gesture_registry.session_pointer_type(*pointer) == Some(crate::core::event::PointerType::Touch)),
    );
    pointers.sort_unstable_by_key(|pointer| pointer.0);
    pointers.dedup();
    for pointer in pointers {
        router.cancel_pointer_session_with_tree(tree, pointer, crate::core::event::CancellationReason::SystemCancel, state);
    }
    deferred.retain(|input| {
        !matches!(input, DeferredAppInput::NativeRaw(input) if input.window == window_id && matches!(input.event, winit::event::WindowEvent::Touch(_)))
            && !matches!(
                input,
                DeferredAppInput::Raw(RawInputEvent::Touch { window_id: window, .. })
                    if *window == window_id
            )
    });
    app.modal_dismiss_touch_sequences.retain(|(window, _)| *window != window_id);
}

fn local_command_admit_input(
    root: &AppRoot,
    tree: &mut WidgetTree,
    router: &mut EventRouter,
    domain: &mut crate::core::event::InteractionDomainState,
    text: &mut dyn TextEngine,
    fusion: &mut InputFusion,
    relative_facts: Option<RelativePointerWindowFacts>,
    input: &SessionQualifiedInput,
    deferred: &mut Vec<SessionQualifiedInput>,
    independent_chrome: bool,
) -> local_commands::InputFence {
    use local_commands::InputFence;

    let fence = root.local_command_input_fence();
    let cancellation = |event: &FusedInputEvent| matches!(event, FusedInputEvent::FocusChanged { .. } | FusedInputEvent::TouchCancel { .. });

    // Cancellation and independent chrome keep their existing route across the command fence.
    if fence == InputFence::Ready || cancellation(input.event()) || independent_chrome {
        return InputFence::Ready;
    }

    // Preserve budget-deferred input without admitting ordinary delivery past the fence.
    if fence == InputFence::BudgetPending {
        cancel_fenced_relative_input(tree, router, domain, fusion, input, relative_facts);
        deferred.push(input.clone());
    } else {
        // INV-425F-CAUSAL: cancel dependent delivery through its session owner.
        // Continue the existing intake in order so focus/cancellation owners
        // settle before the next envelope's current relative-pointer facts.
        cancel_fenced_relative_input(tree, router, domain, fusion, input, relative_facts);

        if let Some(press) = &input.press {
            router.cancel_pointer_session_with_tree(tree, press.pointer, crate::core::event::CancellationReason::SystemCancel, domain);
        }

        crate::core::widget_availability::observe_keyboard_boundary(tree, domain, input.event(), true);
        input.finish_delivery(true);

        // Interrupt only Capture still contained in the affected active input root.
        let input_root = root.active_input_root_node();
        if EventRouter::physical_keyboard_capture_owner(tree, domain)
            .and_then(|owner| tree.find_node_by_widget_id(owner))
            .is_some_and(|node| tree.is_descendant_or_same(node, input_root))
        {
            router.interrupt_physical_keyboard_capture(
                tree,
                domain,
                crate::core::event::KeyboardCaptureInterruption {
                    reason: crate::core::event::KeyboardCaptureInterruptionReason::AppConsumed,
                    key:    None,
                },
                text,
            );
        }
    }

    fence
}

fn cancel_fenced_relative_input(
    tree: &mut WidgetTree,
    router: &mut EventRouter,
    domain: &mut crate::core::event::InteractionDomainState,
    fusion: &mut InputFusion,
    input: &SessionQualifiedInput,
    facts: Option<RelativePointerWindowFacts>,
) {
    // Only qualified Escape can cancel relative state across the blocked command fence.
    if !matches!(
        input.event(),
        FusedInputEvent::KeyDown {
            key_code: crate::core::event::KeyCode::Escape,
            ..
        }
    ) {
        return;
    }

    // Match the envelope's window, focus, domain and active relative owner.
    let Some(facts) = facts.filter(|facts| {
        facts.window_id == input.event().window_id()
            && facts.focused_window_id == Some(facts.window_id)
            && facts.interaction_domain_id == domain.focus_manager.interaction_domain_id
            && EventRouter::relative_ingress_gate(domain).is_some_and(|gate| gate.window_id() == facts.window_id)
    }) else {
        return;
    };

    // The existing relative owner may cancel its current lease. That effect
    // grants no ordinary key delivery across INV-425F-CAUSAL's blocked view.
    if !prepare_session_input_for_app(tree, router, domain, input) {
        return;
    }

    if router.cancel_active_relative_with_tree(tree, domain, RelativePointerCancellationReason::ExplicitSemanticCancel, Some(facts)) {
        fusion.discard_pending_relative_pointer();
    }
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

#[cfg(test)]
pub(crate) fn dispatch_session_input_to_app_root(
    app: &mut AppRoot,
    tree: &mut WidgetTree,
    router: &mut EventRouter,
    state: &mut crate::core::event::InteractionDomainState,
    input: &crate::core::event::SessionQualifiedInput,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
) -> bool {
    dispatch_session_input_to_app_root_with_reserved_action(app, tree, router, state, input, text_engine, None)
}

struct SessionAppInputDispatch {
    handled:      bool,
    captured_key: crate::core::event_router::CapturedAppKeyOutcome,
}

#[cfg(any(target_arch = "wasm32", test))]
impl SessionAppInputDispatch {
    fn blocks_browser_paste(&self, input: &crate::core::event::SessionQualifiedInput, state: &crate::core::event::InteractionDomainState) -> bool {
        use crate::core::event_router::CapturedAppKeyOutcome;

        // A registered global shortcut owns this paste before ordinary widget routing.
        if input.registered_global_shortcut().is_some() {
            return true;
        }

        // Unhandled input leaves the pending paste with its existing editor.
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

#[cfg(test)]
fn dispatch_session_input_to_app_root_with_reserved_action(
    app: &mut AppRoot,
    tree: &mut WidgetTree,
    router: &mut EventRouter,
    state: &mut crate::core::event::InteractionDomainState,
    input: &crate::core::event::SessionQualifiedInput,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
    reserved_action: Option<&mut dyn FnMut(crate::core::event::KeyboardKeyReservation)>,
) -> bool {
    dispatch_session_input_to_app_root_with_captured_routing(app, tree, router, state, input, text_engine, reserved_action, None, None).handled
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
    // Preserve popover sequence custody and session qualification before App interception.
    app.reconcile_anchored_popover(tree, router, state, text_engine);
    if anchored_popover::consume_sequence_tail(tree, router, state, input) {
        return true.into();
    }

    if !prepare_session_input_for_app(tree, router, state, input) {
        return true.into();
    }

    // A cancelled touch finishes through the ordinary router before App handling.
    if matches!(input.event(), FusedInputEvent::TouchCancel { .. }) {
        if let Some(identity) = touch_contact_identity(input.event()) {
            app.modal_dismiss_touch_sequences.remove(&identity);
        }

        let input_root = app.active_input_root_node();
        router.route_session_input_event(tree, input.clone(), Some(input_root), text_engine, None, state, &mut app.context.registry.binding_registry);
        return true.into();
    }

    // A claimed touch-scroll sequence stays with its qualified capture owner.
    if matches!(input.event(), FusedInputEvent::TouchMove { .. } | FusedInputEvent::TouchUp { .. })
        && state
            .touch_scroll_source()
            .is_some_and(|source| input.touch_motion().is_some_and(|motion| motion.press == source.press))
    {
        // HAL-396: subsequent samples and final Up belong to the qualified
        // capture. The ordinary router still checks the current input root.
        return false.into();
    }

    // Consume the Text half only when it matches the previously recorded key timestamp.
    if let FusedInputEvent::TextInput { time, .. } = input.event() {
        if state.swallow_text_at.take() == Some(*time) {
            input.finish_delivery(true);
            return true.into();
        }
    }

    use crate::core::event::{KeyboardCaptureInterruption, KeyboardCaptureInterruptionReason, KeyboardKeyReservation};

    let physical_owner = EventRouter::physical_keyboard_capture_owner(tree, state);

    // Resolve platform reservations before physical Capture or ordinary App keys.
    if let Some(key) = input.event().key_event() {
        let reservation = match input.event() {
            FusedInputEvent::KeyDown { reservation, .. } | FusedInputEvent::KeyUp { reservation, .. } => *reservation,
            _ => None,
        };
        if let Some(reservation) = reservation {
            if reservation == KeyboardKeyReservation::Clipboard && physical_owner.is_some() {
                if let FusedInputEvent::KeyDown { time, .. } = input.event() {
                    state.swallow_text_at = Some(*time);
                }
                return false.into();
            }

            // Reserved keys do not reach engine dispatch or ordinary routing.
            crate::core::widget_availability::observe_keyboard_boundary(tree, state, input.event(), true);
            if key.is_down {
                router.interrupt_physical_keyboard_capture(
                    tree,
                    state,
                    KeyboardCaptureInterruption {
                        reason: KeyboardCaptureInterruptionReason::Reserved(reservation),
                        key:    Some(key),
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

        // Physical Capture keeps unreserved keys and Text with the original widget owner.
        if physical_owner.is_some() {
            if key.is_down && key.key_code == crate::core::event::KeyCode::Escape {
                router.interrupt_physical_keyboard_capture(
                    tree,
                    state,
                    KeyboardCaptureInterruption {
                        reason: KeyboardCaptureInterruptionReason::Escape,
                        key:    Some(key),
                    },
                    text_engine,
                );
                input.finish_delivery(true);
                return true.into();
            }

            if !key.is_down {
                return false.into();
            }

            let app_reserved = app.reserves_key(tree, &key);
            let registered_global = input.registered_global_shortcut().is_some();
            if !app_reserved && !registered_global {
                return false.into();
            }

            // App or global reservations interrupt Capture before App consumption.
            router.interrupt_physical_keyboard_capture(
                tree,
                state,
                KeyboardCaptureInterruption {
                    reason: KeyboardCaptureInterruptionReason::AppConsumed,
                    key:    Some(key),
                },
                text_engine,
            );

            // A global-only reservation ends here; an App reservation continues below.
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
    } else if physical_owner.is_some() && matches!(input.event(), FusedInputEvent::TextInput { .. }) {
        return false.into();
    }

    // Resolve Escape structurally before popover, focused residual or Screen/App fallback.
    if matches!(
        input.event(),
        FusedInputEvent::KeyDown {
            key_code: crate::core::event::KeyCode::Escape,
            ..
        }
    ) {
        let active_capture = state.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture
            && app
                .active_modal_input_root_node()
                .is_none_or(|modal_root| state.focus_manager.focused().is_some_and(|owner| tree.is_descendant_of_node(owner, modal_root)));

        let action = if active_capture {
            Some(crate::runtime::actions::ActionId::RELEASE_CAPTURE)
        } else if app.overlay_root.is_empty() {
            Some(crate::runtime::actions::ActionId::EXIT_SCOPE)
        } else {
            None
        };

        let structural = action.is_some_and(|action| {
            if action == crate::runtime::actions::ActionId::RELEASE_CAPTURE {
                router.handle_structural_capture_escape(tree, Some(app.active_input_root_node()), state, text_engine, None)
            } else {
                router.handle_engine_action(tree, action, Some(app.active_input_root_node()), state, text_engine, None)
            }
        });

        let popover_dismissed = !structural && anchored_popover::escape(tree, router, state, input, text_engine);
        let focused_dismissed = !structural
            && !popover_dismissed
            && app.modals.is_empty()
            && app.overlay_root.is_empty()
            && router.settle_focused_residual_escape(tree, input, app.active_input_root_node(), state, text_engine, animation, relative_facts);

        if !structural && !popover_dismissed && !focused_dismissed {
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
    if let Some(consumed) = anchored_popover::pointer_input(app, tree, state, input) {
        if consumed {
            input.finish_delivery(true);
        }
        return consumed.into();
    }

    // Route a qualified normal captured key once before its checked App fallback.
    if app.modals.is_empty() && app.overlay_root.is_empty() {
        let root = app.active_input_root_node();
        if let Some(target) = crate::core::event_router::CapturedAppKeyTarget::qualify(tree, state, input, root) {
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
            finish_captured_app_key(app, tree, router, state, input, &target, outcome);
            // Both-decline and stale qualification drop here, never replay.
            return SessionAppInputDispatch {
                handled:      true,
                captured_key: outcome,
            };
        }
    }

    // Inspector tail handling follows captured-key and overlay ownership.
    #[cfg(feature = "inspector")]
    if physical_owner.is_none()
        && crate::core::inspector::InspectorInput::consumes_tail(tree, input.event(), || {
            inspector_input_root(app, tree, state, input, relative_facts).is_some() && !inspector_key_claimed(app, tree, input)
        })
    {
        finish_inspector_key(tree, state, input);
        return true.into();
    }

    // Snapshot key focus before Screen/App handling, then revalidate the session.
    let key_focus = matches!(input.event(), FusedInputEvent::KeyDown { .. } | FusedInputEvent::KeyUp { .. })
        .then(|| state.focus_manager.focused_mount(tree))
        .flatten();
    let consumed = app.handle_fused_input_modal_first(input.event(), tree);

    if consumed && key_focus.is_some() && state.focus_manager.focused_mount(tree) == key_focus {
        // A Screen/App-consumed raw key cannot deliver a later ordinary
        // terminal to the original focused participant or to its successor.
        crate::core::widget_availability::observe_keyboard_boundary(tree, state, input.event(), true);
    }

    let current = prepare_session_input_for_app(tree, router, state, input);

    // Inspector commands follow Screen/App consumption and current-session checks.
    #[cfg(feature = "inspector")]
    if !consumed
        && current
        && physical_owner.is_none()
        && crate::core::inspector::InspectorInput::is_command(input.event())
        && let Some(root) = inspector_input_root(app, tree, state, input, relative_facts)
        && !inspector_key_claimed(app, tree, input)
        && crate::core::inspector::InspectorInput::handle(tree, input.event(), root, router.hovered(state), state.focus_manager.focused())
    {
        finish_inspector_key(tree, state, input);
        return true.into();
    }

    if consumed || !current {
        input.finish_delivery(true);
    }

    (consumed || !current).into()
}

#[cfg(feature = "inspector")]
fn inspector_input_root(
    app: &AppRoot,
    tree: &WidgetTree,
    state: &crate::core::event::InteractionDomainState,
    input: &crate::core::event::SessionQualifiedInput,
    window_facts: Option<crate::core::event_router::RelativePointerWindowFacts>,
) -> Option<NodeId> {
    // SPEC-HAL-426 INV-426-INPUT leaves qualified Capture, modal and overlay input with their owners.
    let window = input.event().window_id();
    let root = app.active_input_root_node();
    (state.keyboard_mode == KeyboardAuthorityMode::Navigation
        && window == app.composition_window
        && window_facts.is_some_and(|facts| facts.focused_window_id == Some(window))
        && app.modals.is_empty()
        && app.overlay_root.is_empty()
        && !anchored_popover::admitted(tree)
        && !anchored_popover::pending_publication(tree, root)
        && tree.participates_in_frame(root))
    .then_some(root)
}

#[cfg(feature = "inspector")]
fn inspector_key_claimed(app: &AppRoot, tree: &WidgetTree, input: &crate::core::event::SessionQualifiedInput) -> bool {
    input.registered_global_shortcut().is_some()
        || input.event().key_event().is_some_and(|key| {
            app.reserves_key(tree, &key)
                || app
                    .context
                    .registry
                    .binding_registry
                    .lookup_key(key.key_code, key.physical_key, key.modifiers)
                    .is_some()
        })
}

#[cfg(feature = "inspector")]
fn finish_inspector_key(tree: &mut WidgetTree, state: &mut crate::core::event::InteractionDomainState, input: &crate::core::event::SessionQualifiedInput) {
    crate::core::widget_availability::observe_keyboard_boundary(tree, state, input.event(), true);
    if let FusedInputEvent::KeyDown { time, .. } = input.event() {
        state.swallow_text_at = Some(*time);
    }
    input.finish_delivery(true);
}

fn finish_captured_app_key(
    app: &mut AppRoot,
    tree: &mut WidgetTree,
    router: &mut EventRouter,
    state: &mut crate::core::event::InteractionDomainState,
    input: &crate::core::event::SessionQualifiedInput,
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
    // Prepare all target metrics before changing normalization or admitting the request.
    let pending = context.ui_scale.pending();

    if pending.is_none() && !refresh_metrics {
        return Ok(None);
    }

    // An explicit metrics refresh reuses the admitted scale when no request is pending.
    let requested = pending.unwrap_or_else(|| context.ui_scale.admitted());
    let mut prepared = Vec::with_capacity(targets.len());
    for &(surface, density, (width, height)) in targets {
        let metrics = crate::utils::coords::effective_scale_factor(density, requested.get()).and_then(|scale| {
            if width == 0 || height == 0 {
                Ok((scale, RectF::new(0.0, 0.0, 0.0, 0.0)))
            } else {
                crate::utils::coords::checked_logical_viewport(width, height, scale).map(|viewport| (scale, viewport))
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
    router.cancel_active_relative_with_tree(tree, state, RelativePointerCancellationReason::NormalizationChanged, None);
    fusion.discard_pending_relative_pointer();

    // Publish the first prepared allocation before admitting the scale.
    if let Some((_, scale, viewport)) = prepared.first() {
        let constraints = Constraints::loose(Size::new(viewport.width, viewport.height));
        tree.observe_geometry_allocation(root, constraints, *scale);
        router.retire_invalid_absolute_geometry(tree, state);

        if *scale != current_shaping_scale {
            // Layout's root and child caches can both still have equal constraints.
            tree.mark_subtree_dirty(root);
        } else if tree.node(root).is_some_and(|node| node.last_constraints != Some(constraints)) {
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
    // Retire stale gesture and native owners before inspecting the remaining watches.
    router.retire_stale_touch_scroll(tree, state);
    router.retire_invalid_native_geometry(tree, state);

    let watches = state.gesture_registry.geometry_watches();
    if watches.is_empty() {
        return;
    }

    // Collect pending scroll effects along the current gesture watch paths.
    let mut effects = std::collections::HashSet::new();
    for (_, _, watch) in &watches {
        for (id, _) in &watch.path {
            if let Some(node) = tree.node(*id) {
                if let Some(scroll) = node.widget.as_any().downcast_ref::<ScrollArea>() {
                    if scroll.has_geometry_scroll_effect() || tree.node(scroll.content()).is_some_and(|content| content.widget.has_requested_scroll()) {
                        effects.insert(*id);
                    }
                }
            }
        }
    }

    // Active layout transitions contribute their current widget origins.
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

    // Predict focus-reveal geometry only outside drag and anchor-dirty scrolling.
    if let Some((id, allocation)) = pending_focus
        .and_then(|owner| tree.find_node_by_widget_id(owner))
        .and_then(|focus| focus_scroll_allocation(tree, focus))
    {
        if let Some(node) = tree.node(id) {
            if let Some(scroll) = node.widget.as_any().downcast_ref::<ScrollArea>() {
                let in_drag = node
                    .widget
                    .scroll_container()
                    .is_some_and(|container| container.input_mode() == crate::core::scroll_container::ScrollInputMode::Drag);

                if !in_drag && !scroll.is_anchor_dirty() && scroll.focus_allocation_would_change_geometry(allocation, crate::core::event::ScrollAlign::Nearest)
                {
                    effects.insert(id);
                }
            }
        }
    }

    // Record affected origins before the final absolute-geometry revalidation.
    for id in effects {
        tree.record_geometry_origin(id);
    }

    router.retire_invalid_absolute_geometry(tree, state);
}

/// Builds a scene with gesture session retirement after Update and before Layout.
///
/// Pass timing from a frame already begun through `EngineTicker`. As in
/// [`build_scene`], the builder appends hover regions to `tooltip_triggers`
/// and takes the optional tooltip to paint from `tooltip_render`.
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
            // This legacy resource-only entry has no App-owned input-root
            // capability. Ordinary reveal retains its existing semantics.
            strip_input_root: None,
        }),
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

#[cfg(test)]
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
    );
    finish_canonical_scene(
        continuation,
        widget_tree,
        theme,
        renderer,
        icon_registry,
        transition_layer,
        tooltip_triggers,
        tooltip_render,
        recycled_scene,
        retained_cache,
        pre_paint,
    )
}

#[allow(clippy::too_many_arguments)]
fn finish_canonical_scene(
    continuation: SceneBuildContinuation,
    widget_tree: &mut WidgetTree,
    theme: &Theme,
    renderer: &mut WgpuRenderer,
    icon_registry: &crate::core::icon::IconRegistry,
    transition_layer: &TransitionLayer,
    tooltip_triggers: &mut Vec<crate::model::tooltip::TooltipTrigger>,
    tooltip_render: TooltipSceneInput<'_>,
    recycled_scene: &mut Option<RecycledSceneStorage>,
    retained_cache: &mut RetainedSceneCache,
    pre_paint: Option<CanonicalPrePaintHook>,
) -> SceneBuildOutcome {
    match continuation {
        SceneBuildContinuation::Deferred(outcome) => outcome,
        SceneBuildContinuation::Paint(continuation) => {
            // Segment 1 returned owned data, so the text-engine borrow has ended.
            if let Some(prepare_resources) = pre_paint {
                // Qualify current replacements before the renderer resource callback.
                let current = retained_cache.current_sdf_frame_inputs(widget_tree);
                let eligible = retained_cache.active_sdf_size_replacement_keys(&current);
                retained_cache.cancel_obsolete_sdf_composition(widget_tree, &eligible);

                prepare_resources(renderer, widget_tree, retained_cache);

                // Preserve the continuation evidence while size replacements remain pending.
                if let Some(staging) = retained_cache.sdf_material_staging.as_mut() {
                    staging.admit_active_size_replacements_before_paint(renderer, &current, &eligible);
                    if current.iter().any(|input| staging.active_size_replacement_pending(renderer, input, &eligible)) {
                        return SceneBuildOutcome {
                            scene:            None,
                            visual_changed:   false,
                            // Resource readiness is not deferred geometry. The
                            // App host separately schedules current role work.
                            needs_next_frame: false,
                            material_pending: true,
                            plot_evidence:    continuation.plot_evidence,
                        };
                    }
                }

                // Commit prepared materials before exposing current SDF paint inputs.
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
) -> SceneBuildContinuation {
    // Keep pending availability outside this scene's Update, Layout and Paint work.
    if widget_tree.has_pending_widget_availability() {
        return SceneBuildContinuation::Deferred(SceneBuildOutcome {
            scene:            None,
            visual_changed:   false,
            needs_next_frame: true,
            material_pending: false,
            plot_evidence:    Vec::new(),
        });
    }

    // Observe the allocation, then reconcile geometry under the supplied window owner.
    widget_tree.observe_geometry_allocation(root, constraints, scale_factor);
    if let Some(access) = gesture_source.as_mut() {
        if let Some(state) = access.domains.resolve_window_mut(access.window) {
            geometry_effect_checkpoint(widget_tree, access.router, state, Some((&*active_layout_transitions, &*transition_layer)), pending_focus_reveal);
        }
    } else {
        assert!(widget_tree.geometry_protected_owners.is_empty(), "INV-ABSOLUTE-GEOMETRY-QUALIFIED-SCENE-HOST");
    }

    // Recheck availability after geometry retirement before advancing phases.
    if widget_tree.has_pending_widget_availability() {
        return SceneBuildContinuation::Deferred(SceneBuildOutcome {
            scene:            None,
            visual_changed:   false,
            needs_next_frame: true,
            material_pending: false,
            plot_evidence:    Vec::new(),
        });
    }

    // Prefer live gesture-window appearance and retain the explicit-host fallback.
    let mut appearance = gesture_source
        .as_ref()
        .and_then(|access| FrameworkAppearanceSnapshot::capture(access.domains, access.window, widget_tree))
        .or_else(|| appearance_source.and_then(|(domains, window)| FrameworkAppearanceSnapshot::capture(domains, window, widget_tree)));
    let mut any_pointer_captured = any_pointer_captured;
    publish_framework_appearance(widget_tree, retained_cache, appearance.as_ref());
    let (focused_widget, keyboard_mode) = match (appearance_source, appearance.as_ref()) {
        (_, Some(snapshot)) => (snapshot.active_focused_owner(), snapshot.keyboard_mode()),
        (Some(_), None) => (None, KeyboardAuthorityMode::Navigation),
        (None, None) => (focused_widget, keyboard_mode),
    };
    #[cfg(test)]
    custom_render_presentation_bindings.reset_for_test();

    // Sample current scroll after input so layout can avoid gaps from a stale visible window (SPEC-HAL-131A §L.4).
    pre_layout_sync_scroll_to_lists(widget_tree);

    // Timed widget Update precedes Layout under SPEC-HAL-042 §3.2.
    // SPEC-HAL-146 §G governs geometry order from layout through presentation.
    let mut presentation = retained_cache.presentation.take();
    if presentation.is_none() && widget_tree.presentation_inbox.is_some() {
        presentation = Some(Box::new(PresentationRuntime::default()));
    }

    // Timed widget and presentation updates share the existing Update authority.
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

        // Reconcile Update geometry before recapturing appearance or entering Layout.
        if let Some(access) = gesture_source.as_mut() {
            if let Some(state) = access.domains.resolve_window_mut(access.window) {
                geometry_effect_checkpoint(widget_tree, access.router, state, Some((&*active_layout_transitions, &*transition_layer)), pending_focus_reveal);
                let gate = EventRouter::relative_ingress_gate(state);
                access.fusion.reconcile_relative_ingress(gate.as_ref());
                any_pointer_captured = state.pointer_capture_manager.is_any_captured();
            }

            // Retain presentation state when availability defers this continuation.
            if widget_tree.has_pending_widget_availability() {
                retained_cache.qualified_sdf_requests = None;
                if let Some(runtime) = &mut presentation {
                    runtime.expire_frame();
                }

                retained_cache.presentation = presentation;
                return SceneBuildContinuation::Deferred(SceneBuildOutcome {
                    scene:            None,
                    visual_changed:   false,
                    needs_next_frame: true,
                    material_pending: false,
                    plot_evidence:    Vec::new(),
                });
            }

            // Recapture current appearance after geometry capture changes.
            appearance = FrameworkAppearanceSnapshot::capture(access.domains, access.window, widget_tree);
            for owner in access.router.take_geometry_capture_changes(widget_tree) {
                if let (Some(snapshot), Some(node_id)) = (appearance.as_ref(), widget_tree.find_node_by_widget_id(owner)) {
                    if let Some(node) = widget_tree.node_mut(node_id) {
                        if node.widget.absolute_drag_geometry_dependency().is_some() {
                            node.widget.settle_absolute_drag_geometry_appearance(snapshot.for_owner(owner));
                        }
                    }
                    widget_tree.mark_paint_dirty(node_id);
                }
            }

            publish_framework_appearance(widget_tree, retained_cache, appearance.as_ref());
        }

        // Presentation uses the same window activity and pointer/overlay eligibility.
        if let Some(runtime) = &mut presentation {
            let window_active = widget_tree.presentation_inbox.as_ref().is_some_and(|inbox| {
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
                !any_pointer_captured && window_active && !widget_tree.has_blocking_overlay_hit_region(),
            );
        }
    }

    // Snapshot live drag data before entering Layout.
    let active_drag = gesture_source
        .as_ref()
        .and_then(|access| access.domains.state(access.domains.domain_for_window(access.window)?)?.drag_drop.session())
        .or(active_drag)
        .map(RetainedDragState::capture);

    // SPEC-HAL-021: Mark layout phase started (debug invariant ANIM-INV-4).
    // Timeline mutations remain forbidden until the layout end marker below.
    #[cfg(debug_assertions)]
    crate::core::animation::debug_mark_layout_started();

    // SPEC-HAL-141: Enter layout authority scope.
    // All rect mutations must happen within this scope.
    let _layout_authority = LayoutAuthorityGuard::enter();

    // Layout with profiling.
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

    // SPEC-HAL-131B INV-PROJECTION-SNAPSHOT-1 refers to the layout-time virtualization snapshot.
    // Publish the completed input snapshot after layout under SPEC-HAL-131C §F INV-PROJECTION-SNAPSHOT-1.
    // Projected hit tests read this snapshot under SPEC-HAL-131C INV-INPUT-PROJECTION-1.
    post_layout_populate_input_projections(widget_tree);

    // The target may have acquired its geometry only in this layout (SPEC-HAL-131A INV-ANCHOR-RESOLVE-1).
    // Stages 14–15 and §L.4 leave paint to consume the resolved offset (SPEC-HAL-131A INV-ANCHOR-RESOLVE-2).
    post_layout_resolve_scroll_anchors(widget_tree);

    // Carry the tab-strip reveal's existing input-root capability into the reveal pass.
    let strip = gesture_source.as_mut().and_then(|access| access.router.take_pending_tab_strip_reveal());
    let state = gesture_source
        .as_ref()
        .and_then(|access| access.domains.state(access.domains.domain_for_window(access.window)?));
    let strip_context = gesture_source.as_ref().and_then(|access| {
        Some(TabStripRevealContext {
            domains:    access.domains,
            window:     access.window,
            input_root: access.strip_input_root.as_ref()?,
        })
    });

    // The reveal pass follows layout-change anchoring under SPEC-HAL-352 INV-352-FOCUS-2.
    post_layout_reveal_requests(widget_tree, root, pending_focus_reveal, strip, state, strip_context);

    // Resample after anchors and reveal so changed offsets can feed the next realization cycle (SPEC-HAL-134 §21.4).
    let post_layout_scroll_sync = post_layout_sync_scroll_to_lists(widget_tree);

    // Assert watched absolute geometry after anchors and reveal have settled.
    if let Some(access) = gesture_source.as_ref() {
        if let Some(state) = access
            .domains
            .state(access.domains.domain_for_window(access.window).expect("registered geometry scene window"))
        {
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
    // This marker ends the debug-only layout interval after LayoutAuthority drops.
    // Transition binding (below) legally starts animations post-layout.
    #[cfg(debug_assertions)]
    crate::core::animation::debug_mark_layout_ended();

    // Deferred realization retains presentation and skips transition binding and Paint.
    if post_layout_scroll_sync.layout_deferred || widget_tree.has_pending_widget_availability() {
        retained_cache.qualified_sdf_requests = None;
        if let Some(runtime) = &mut presentation {
            runtime.expire_frame();
        }

        retained_cache.presentation = presentation;
        return SceneBuildContinuation::Deferred(SceneBuildOutcome {
            scene:            None,
            visual_changed:   false,
            needs_next_frame: true,
            material_pending: false,
            plot_evidence:    Vec::new(),
        });
    }

    // Bind transitions only after Layout authority has ended.
    let interpolated_rects =
        prepare_layout_transition_projection(widget_tree, root, active_layout_transitions, transition_layer, any_pointer_captured, presentation.as_deref());
    retained_cache.presentation = presentation;

    finish_scene_preparation(
        widget_tree,
        root,
        theme,
        transition_layer.timeline(),
        text_engine,
        frame_time_ms,
        scale_factor,
        custom_render_target,
        custom_render_presentation_bindings,
        retained_cache,
        appearance,
        focused_widget,
        keyboard_mode,
        active_drag,
        interpolated_rects,
        force_scene,
    )
}

#[allow(clippy::too_many_arguments)]
fn prepare_layout_transition_projection(
    widget_tree: &mut WidgetTree,
    root: NodeId,
    active_layout_transitions: &mut ActiveLayoutTransitions,
    transition_layer: &mut TransitionLayer,
    any_pointer_captured: bool,
    presentation: Option<&PresentationRuntime>,
) -> InterpolatedVisualRects {
    prepare_layout_transition_projection_scoped(widget_tree, root, active_layout_transitions, transition_layer, any_pointer_captured, presentation, &[], None)
}

fn prepare_layout_transition_projection_scoped(
    widget_tree: &mut WidgetTree,
    root: NodeId,
    active_layout_transitions: &mut ActiveLayoutTransitions,
    transition_layer: &mut TransitionLayer,
    any_pointer_captured: bool,
    presentation: Option<&PresentationRuntime>,
    captured_hosts: &[NodeId],
    admitted_roots: Option<&[NodeId]>,
) -> InterpolatedVisualRects {
    let completed = if let Some(roots) = admitted_roots {
        widget_tree.complete_layout_transition_allocations(root, roots)
    } else {
        widget_tree.complete_layout_transition_layout(root)
    };
    if !completed {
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
        let resolved_candidates =
            resolve_layout_transition_candidates(layout_transition_candidates, &auth_ctx, widget_tree, &conflict_flags, current_layout_epoch());
        #[cfg(not(debug_assertions))]
        let resolved_candidates = resolve_layout_transition_candidates(layout_transition_candidates, &auth_ctx, widget_tree, &conflict_flags);

        // FIX 3: Reflow safety gate - filter out candidates whose widgets have dirty_layout
        // SPEC-HAL-145/146: If a widget participated in reflow, don't bind transition.
        // dirty_layout == true after layout means widget was skipped or has stale geometry.
        let safe_candidates: Vec<_> = resolved_candidates
            .candidates()
            .iter()
            .filter(|c| {
                if presentation.is_some_and(|runtime| runtime.claimed.contains(&c.id)) {
                    return false;
                }
                if let Some(node_id) = widget_tree.find_by_id(c.id) {
                    if captured_hosts.iter().any(|host| widget_tree.is_descendant_or_same(node_id, *host)) {
                        return false;
                    }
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
        if let Err(error) = active_layout_transitions.bind_candidates_mounted(&safe_candidates, transition_layer, widget_tree) {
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
    {
        let _transition_authority = TransitionAuthorityGuard::enter();
        compute_current_layout_interpolated_visual_rects(active_layout_transitions, transition_layer.timeline(), widget_tree)
        // TransitionAuthorityGuard drops here - before paint begins
    }
}

#[allow(clippy::too_many_arguments)]
fn finish_scene_preparation(
    widget_tree: &mut WidgetTree,
    root: NodeId,
    theme: &Theme,
    timeline: &crate::core::animation::Timeline,
    text_engine: &mut dyn TextEngine,
    frame_time_ms: u64,
    scale_factor: f32,
    custom_render_target: Option<CustomRenderTargetSnapshot>,
    custom_render_presentation_bindings: &mut CustomRenderPresentationBindings,
    retained_cache: &mut RetainedSceneCache,
    appearance: Option<FrameworkAppearanceSnapshot>,
    focused_widget: Option<TreeWidgetId>,
    keyboard_mode: KeyboardAuthorityMode,
    active_drag: Option<RetainedDragState>,
    interpolated_rects: InterpolatedVisualRects,
    force_scene: bool,
) -> SceneBuildContinuation {
    // Prepare resources and widget projections from completed layout.
    retained_cache.qualify_sdf_requests_after_layout(widget_tree, root, custom_render_target);
    widget_tree.prepare_menu_surface_projections(root, theme, text_engine, &interpolated_rects);
    widget_tree.prepare_passive_hints(root, theme, text_engine, scale_factor, &interpolated_rects);
    widget_tree.prepare_cell_edges(root, appearance.as_ref());
    widget_tree.prepare_shared_surfaces(root, theme, scale_factor, timeline, &interpolated_rects);

    // Resolve custom-render participants against the supplied target before freezing frame data.
    let custom_render_outcome = custom_render_target
        .map_or_else(
            || Ok(Default::default()),
            |target| widget_tree.prepare_custom_render_participants_in_root(Some(root), target, custom_render_presentation_bindings),
        )
        .unwrap_or_else(|error| panic!("SPEC-HAL-266A: custom render preparation failed: {error}"));

    // Freeze owned frame data and identities for the later Paint continuation.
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
        active_drag,
        interpolated_rects,
        front_publication_changed,
        plot_evidence,
        force_scene,
    } = continuation;

    // The continuation must still name this exact tree lifetime and root.
    assert_eq!(widget_tree.snapshot_tree_lifetime(), tree_lifetime, "scene continuation changed tree");
    assert_eq!(widget_tree.node(root).map(|node| node.id), root_owner, "scene continuation changed root");

    // Pending plot surfaces leave the continuation's evidence with the App host.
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

    // Build the paint scene.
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
            force_scene || front_publication_changed || presentation.as_ref().is_some_and(|runtime| runtime.changed),
            recycled_scene,
            retained_cache,
            presentation.as_deref_mut(),
            custom_render_target,
        )
    };

    retained_cache.finish_sdf_scene_paint(paint_outcome.scene.as_ref());

    // SPEC-HAL-086 Stage 8: Set overlay hit regions from paint-collected data
    widget_tree.publish_overlay_hit_entries_for_root(root, paint_outcome.overlay_hit_regions);

    let presentation_changed = presentation.as_ref().is_some_and(|runtime| runtime.changed);
    retained_cache.presentation = presentation;

    // SPEC-HAL-087 Stage 2: Verify tree consistency after scene build
    #[cfg(debug_assertions)]
    widget_tree.verify_all_nodes_consistent();

    SceneBuildOutcome {
        scene: paint_outcome.scene,
        visual_changed: paint_outcome.visual_changed || front_publication_changed || presentation_changed,
        needs_next_frame: false,
        material_pending: false,
        plot_evidence,
    }
}

#[cfg(test)]
pub(crate) use crate::core::widget_availability::{
    apply_pending_widget_availability as settle_test_widget_availability, apply_pending_widget_availability_in_root as settle_test_widget_availability_in_root,
};

#[cfg(test)]
pub(crate) struct RetainedSceneTestHarness {
    cache:                               RetainedSceneCache,
    recycled_scene:                      Option<RecycledSceneStorage>,
    transition_layer:                    TransitionLayer,
    active_layout_transitions:           ActiveLayoutTransitions,
    custom_render_presentation_bindings: CustomRenderPresentationBindings,
    frame_time_ms:                       u64,
    scale_factor:                        f32,
}

#[cfg(test)]
impl RetainedSceneTestHarness {
    pub(crate) fn new_at_scale(scale_factor: f32) -> Self {
        assert!(scale_factor.is_finite() && scale_factor > 0.0);
        Self { scale_factor, ..Self::new() }
    }
    pub(crate) fn new() -> Self {
        Self {
            cache:                               RetainedSceneCache::default(),
            recycled_scene:                      None,
            transition_layer:                    TransitionLayer::default(),
            active_layout_transitions:           ActiveLayoutTransitions::default(),
            custom_render_presentation_bindings: CustomRenderPresentationBindings::default(),
            frame_time_ms:                       0,
            scale_factor:                        1.0,
        }
    }

    pub(crate) fn advance_transition_time(&mut self, now_secs: f64) {
        self.transition_layer.advance(now_secs);
        self.frame_time_ms = (now_secs * 1000.0) as u64;
    }

    pub(crate) fn checkpoint_gesture_geometry(&self, tree: &mut WidgetTree, router: &mut EventRouter, state: &mut crate::core::event::InteractionDomainState) {
        geometry_effect_checkpoint(tree, router, state, Some((&self.active_layout_transitions, &self.transition_layer)), None);
    }

    pub(crate) fn animation_context(&mut self) -> crate::core::animation::AnimationContext<'_> {
        self.transition_layer.animation_context()
    }

    pub(crate) fn interpolated_rect(&self, widget_id: TreeWidgetId) -> Option<RectF> {
        let _guard = crate::core::rect_authority::TransitionAuthorityGuard::enter();
        compute_interpolated_visual_rects(&self.active_layout_transitions, self.transition_layer.timeline())
            .get(&widget_id)
            .copied()
    }

    pub(crate) fn custom_render_presentation_binding_stats(&self) -> (usize, usize) {
        (self.custom_render_presentation_bindings.len(), self.custom_render_presentation_bindings.capacity())
    }

    pub(crate) fn custom_render_presentation_bindings(&self) -> &CustomRenderPresentationBindings {
        &self.custom_render_presentation_bindings
    }

    pub(crate) fn custom_render_presentation_bindings_mut(&mut self) -> &mut CustomRenderPresentationBindings {
        &mut self.custom_render_presentation_bindings
    }

    pub(crate) fn image_dependency_counts(&self) -> Option<(usize, usize)> {
        self.cache
            .image_dependencies
            .as_ref()
            .map(|dependencies| (dependencies.by_owner.len(), dependencies.by_identity.len()))
    }

    pub(crate) fn overlay_fragment(&self, owner: TreeWidgetId) -> Option<Arc<[SceneNode]>> {
        self.cache.entries.get(&owner).map(|entry| entry.overlay.clone())
    }

    pub(crate) fn local_fragment(&self, owner: TreeWidgetId) -> Option<Arc<[SceneNode]>> {
        self.cache.entries.get(&owner).map(|entry| Arc::clone(&entry.local))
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
        self.frame_with_optional_custom_render_target(widget_tree, root, constraints, theme, text_engine, icon_registry, None, None)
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
        self.frame_with_optional_custom_render_target(widget_tree, root, constraints, theme, text_engine, icon_registry, Some(custom_render_target), None)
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
        self.frame_with_optional_custom_render_target(widget_tree, root, constraints, theme, text_engine, icon_registry, None, Some((domains, window)))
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
        self.frame_with_gesture_sessions_in_input_root(
            widget_tree,
            root,
            constraints,
            theme,
            text_engine,
            icon_registry,
            frame_time,
            pending_focus_reveal,
            None,
            domains,
            window,
            router,
            fusion,
        )
    }

    pub(crate) fn frame_with_gesture_sessions_in_input_root(
        &mut self,
        widget_tree: &mut WidgetTree,
        root: NodeId,
        constraints: Constraints,
        theme: &Theme,
        text_engine: &mut dyn TextEngine,
        icon_registry: &crate::core::icon::IconRegistry,
        frame_time: &FrameTime,
        pending_focus_reveal: Option<TreeWidgetId>,
        strip_input_root: Option<crate::core::widget_tree::WidgetMountToken>,
        domains: &mut InteractionDomains,
        window: WindowId,
        router: &mut EventRouter,
        fusion: &mut InputFusion,
    ) -> RetainedSceneTestFrame {
        self.frame_time_ms += frame_time.dt.as_millis() as u64;
        self.transition_layer.advance(self.frame_time_ms as f64 / 1000.0);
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
                strip_input_root,
            }),
        );
        let scene_built = outcome.scene.is_some();
        let scene_root = outcome.scene.as_ref().map(|scene| scene.root.clone()).unwrap_or_default();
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
    ) -> RetainedSceneTestFrame {
        test_begin_frame_layout_tracking();
        let mut tooltip_triggers = Vec::new();
        let scale_factor = custom_render_target.map(CustomRenderTargetSnapshot::scale_factor).unwrap_or(self.scale_factor);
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
        );
        let scene_built = outcome.scene.is_some();
        let scene_root = outcome.scene.as_ref().map(|scene| scene.root.clone()).unwrap_or_default();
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
        self.transition_layer.advance(self.frame_time_ms as f64 / 1000.0);
        let mut tooltip_triggers = Vec::new();
        let scale = custom_render_target.map_or(1.0, CustomRenderTargetSnapshot::scale_factor);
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
            app.flat_viewport3d_transfers.as_deref_mut().map(|owner| (owner, frame)),
        );
        let scene_built = outcome.scene.is_some();
        let scene_root = outcome.scene.as_ref().map(|scene| scene.root.clone()).unwrap_or_default();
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
    pub scene_built:          bool,
    pub visual_changed:       bool,
    pub needs_next_frame:     bool,
    pub cache_entries:        usize,
    pub scene_root:           Vec<SceneNode>,
    pub tooltip_triggers:     Vec<crate::model::tooltip::TooltipTrigger>,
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
        let surface_scene = scene_slot.take().unwrap_or_else(crate::core::scene::SceneGraph::new);
        surface_scenes.insert(surface_desc.id, surface_scene);
    }

    // SPEC-HAL-081B + SPEC-HAL-163: Build phase — consume scenes to produce DrawPlan
    let frame_counter = renderer.frame_counter();
    let surface_scale_factors: std::collections::HashMap<_, _> = surface_stack.iter().map(|desc| (desc.id, renderer.scale_factor(desc.id))).collect();
    let draw_plan = match draw_plan_builder.build_multi(
        &surface_scenes,
        surface_stack,
        renderer.mesh_cache(),
        |surface_id| surface_scale_factors.get(&surface_id).copied().unwrap_or(1.0),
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
            tracing::warn!(?identity, "Compile pending; no frame encoded by this native single-frame driver");
        }
        Err(e) => {
            tracing::error!("Multi-surface compile error: {:?}", e);
        }
    }
}

// ============================================================================
// SPEC-HAL-161: Signal Delivery Phase
// ============================================================================

/// Delivers the pending cross-window signals in FIFO order (SPEC-HAL-161 and SPEC-HAL-162).
///
/// # Phase Placement (BINDING)
///
/// Call after `input_fusion.process_frame()`, the `event_router.route_input_event()`
/// loop and teardown, before [`run_single_frame`] starts layout, scene building and paint.
///
/// # Invariants Enforced
///
/// - INV-XWIN-003 requires that phase. A debug assertion rejects delivery inside the frame critical section.
/// - INV-XWIN-004 forbids re-entry. [`SignalBus::drain_pending`](crate::core::signal_bus::SignalBus::drain_pending)
///   checks its own drain flag in debug builds and clears it before the first callback.
/// - INV-XWIN-005 preserves enqueue order among the envelopes that reach the handler.
/// - INV-LIFE-002, INV-LIFE-003 and INV-LIFE-004 protect direct window and domain
///   targets. Those failing [`LifecycleRegistry::is_target_alive`](crate::core::lifecycle::LifecycleRegistry::is_target_alive)
///   at delivery are skipped without a callback. Debug builds can log the drop.
///
/// A broadcast reaches the handler once as a marker. The handler must select live
/// recipients individually. This function does not expand the broadcast.
///
/// # Example Wiring (in RedrawRequested handler)
/// One window starts closing after enqueue. Its skipped signal does not count as queue overflow.
///
/// ```
/// use halcyon::core::{
///     app::deliver_signals, event::WindowId, lifecycle::LifecycleRegistry,
///     signal_bus::{SignalBus, SignalEnvelope, SignalPayload},
/// };
///
/// let mut bus = SignalBus::new();
/// let mut lifecycle = LifecycleRegistry::new();
/// let [primary, secondary] = [WindowId::PRIMARY, WindowId(1)];
///
/// for window in [primary, secondary] {
///     assert!(lifecycle.register_window(window));
///     assert!(lifecycle.activate_window(window));
/// }
///
/// assert!(bus.enqueue(SignalEnvelope::system_to_window(primary, SignalPayload::SettingsChanged)));
/// assert!(bus.enqueue(SignalEnvelope::system_to_window(secondary, SignalPayload::DialogCancel)));
/// assert!(bus.enqueue(SignalEnvelope::system_to_window(primary, SignalPayload::Empty)));
/// assert!(lifecycle.begin_window_teardown(secondary));
///
/// let mut seen = Vec::new();
/// deliver_signals(&mut bus, &lifecycle, |signal| seen.push(signal.payload));
///
/// assert_eq!(seen, [SignalPayload::SettingsChanged, SignalPayload::Empty]);
/// assert!(bus.is_empty());
/// assert_eq!(bus.dropped_count(), 0);
/// ```
///
/// # Handler Contract
/// Keep the handler outside routing, hit testing, layout, scene building, paint
/// and compositor operations. It may update nonvisual application state or queue
/// deferred work. Collect replies separately and enqueue them on the same bus
/// after this call returns. The bus is mutably borrowed throughout delivery.
pub fn deliver_signals<F>(signal_bus: &mut crate::core::signal_bus::SignalBus, lifecycle: &crate::core::lifecycle::LifecycleRegistry, mut handler: F)
where
    F: FnMut(crate::core::signal_bus::SignalEnvelope),
{
    // INV-XWIN-003: Phase correctness — must not be in layout/scene/paint.
    debug_assert!(
        !in_frame_critical_section(),
        "INV-XWIN-003 VIOLATION: deliver_signals() called during layout/scene/paint. \
         Signal delivery must occur BEFORE run_single_frame()."
    );

    // INV-XWIN-004: the debug flag guards collection only. Handlers must still avoid re-entry.
    let signals = signal_bus.drain_pending();

    // INV-XWIN-005: Deliver in FIFO order (Vec maintains enqueue order).
    // INV-LIFE-002/003: Validate target at delivery time, drop if not alive.
    for envelope in signals {
        // INV-LIFE-003: Check validity at delivery time, not enqueue time.
        if !lifecycle.is_target_alive(&envelope.target) {
            // INV-LIFE-002: No post-mortem delivery.
            // INV-LIFE-004: Silent drop in release, log in debug.
            #[cfg(debug_assertions)]
            tracing::debug!("SPEC-HAL-162: Signal dropped — target {:?} not alive (source: {:?})", envelope.target, envelope.source);
            // SPEC-HAL-162 INV-LIFE-006 drops the dead target's envelope without rerouting it.
            continue;
        }
        handler(envelope);
    }
}

/// Lays out the subtree at `root` and returns its size under `constraints`.
///
/// A clean root with matching constraints and a cached size returns immediately
/// (SPEC-HAL-026). Otherwise the caller must hold layout authority. The engine
/// checks and seals deferred wiring before the first widget layout (SPEC-HAL-154).
///
/// Widgets produce relative geometry. The engine then computes absolute positions
/// and logical paint rectangles (SPEC-HAL-024), followed by viewport propagation
/// (SPEC-HAL-088 Stage 2). The frame resolves scroll anchors separately after layout.
///
/// # Panics
///
/// Panics if required wiring is incomplete or geometry is written without layout
/// authority. In debug builds, a second uncached pass in the same frame also panics.
pub fn layout_tree(
    tree: &mut WidgetTree,
    root: NodeId,
    constraints: Constraints,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
    signals: Option<&mut SignalStore>,
) -> Size {
    let can_reuse_root_geometry = tree
        .node(root)
        .is_some_and(|node| !node.dirty_layout && node.last_constraints == Some(constraints) && tree.get_cached_size(root).is_some());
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
        debug_assert!(call_count == 1, "SINGLE-LAYOUT-PER-FRAME INVARIANT VIOLATED: layout_tree called {} times", call_count);
    }

    // DEBUG: Increment layout epoch for paint-without-layout detection
    #[cfg(any(debug_assertions, test))]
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

    // SPEC-HAL-024 Stage 3B records logical paint rectangles. SPEC-HAL-086 Stage 7 applies scroll in the scene.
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
            debug_assert!(false, "INV-ZERO-2 VIOLATION: layout_node() failed to take widget for NodeId {:?}", node_id);
            tracing::error!("INV-ZERO-2: layout_node() returning zero for missing NodeId {:?}", node_id);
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

    // A layout root has no parent dispatcher to seal it (SPEC-HAL-154 INV-SEAL-1).
    if let Some(dw) = widget.deferred_wiring_mut() {
        crate::core::deferred_wiring::enforce_deferred_wiring(dw);
    }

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
        #[cfg(any(debug_assertions, test))]
        {
            node.layout_epoch = current_layout_epoch();
        }
    }
    tree.set_layout_scroll_offset(node_id, result.scroll_offset);
    tree.mark_paint_dirty(node_id);
    #[cfg(feature = "inspector")]
    tree.observe_inspector_layout(node_id, constraints, result);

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
    if tree.is_collapsed_split_child(node_id) {
        return;
    }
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
    if tree.is_collapsed_split_child(node_id) {
        return;
    }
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
    let abs_rect = RectF::new(parent_abs.x + rect.x, parent_abs.y + rect.y, rect.width, rect.height);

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
    paint_tree_with_snapshot(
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
        None,
    )
}

/// Paint already-updated, layout-complete widgets using their current window/domain appearance.
///
/// This paint-only entry captures the existing root-qualified publication from
/// `domains` and `window`. It returns `None` before painting or appending tooltip
/// output when that publication or root is absent. A valid inactive domain is
/// preserved as inactive, not replaced with default facts.
///
/// Callers must have completed ordinary Update and Layout against the same
/// current framework state. This function performs neither phase nor repairs
/// stale appearance; the existing Update/Paint coherence assertion still applies.
/// It does not supply or admit Button SDF resources. The legacy [`paint_tree`]
/// entry retains its signature and unbound behavior.
pub fn paint_tree_with_appearance(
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
    domains: &InteractionDomains,
    window: WindowId,
) -> Option<(SceneGraph, Vec<crate::core::widget_tree::OverlayHitRegion>)> {
    let appearance = FrameworkAppearanceSnapshot::capture_for_root(domains, window, tree, root)?;
    let focused_widget = appearance.active_focused_owner();
    let keyboard_mode = appearance.keyboard_mode();
    Some(paint_tree_with_snapshot(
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
        Some(&appearance),
    ))
}

fn paint_tree_with_snapshot(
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
    appearance: Option<&FrameworkAppearanceSnapshot>,
) -> (SceneGraph, Vec<crate::core::widget_tree::OverlayHitRegion>) {
    let mut scene_builder = SceneBuilder::with_scale_factor(scale_factor);

    // Set clear color from theme (fixes black background issue)
    scene_builder.set_clear_color(theme.colors.surfaces.base0.into());

    // Collect overlay hit regions during paint (scrollbars, etc.)
    let mut overlay_hit_regions = Vec::new();

    let retained_composition = tree.has_control_subtree_main_affordances() || subtree_has_window_popup(tree, root) || tree.has_modal_composition_for(root);
    tree.assert_modal_composition_current();
    if retained_composition {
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
            appearance,
            cache: &mut cache,
            cleaned_nodes: Vec::new(),
            recomposed_fragments: 0,
        };
        let mut fragment = environment.build_fragment(root).unwrap_or_default();
        assert!(fragment.main_affordances.is_empty(), "INV-359-MAIN-AFFORDANCE-ONCE: unconsumed export at scene root");
        scene_builder.push_retained_fragment(fragment.composed);
        append_window_popups(&mut scene_builder, tree, &fragment.window_popups);
        order_window_popup_hits(tree, &fragment.window_popups, &mut fragment.overlay_hit_regions);
        overlay_hit_regions.extend(fragment.overlay_hit_regions.into_iter().map(|entry| entry.region));
        tooltip_triggers.extend(fragment.tooltip_triggers);
        #[cfg(debug_assertions)]
        scene_builder.extend_retained_key_widget_map(&fragment.key_widget_map);
    }

    {
        let output = std::cell::RefCell::new(&mut scene_builder);
        let mut sink = document_tab_paint::CurrentSceneSink(&output);
        let mut cx = PaintContext::new(
            tree,
            &mut sink,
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
        if !retained_composition {
            cx.set_appearance_snapshot(appearance);
            tree.assert_control_subtree_orders_current();
            paint_node(root, &mut cx, tree.any_widget_needs_animation(), &output);
        }
    }
    let mut transient_hits = Vec::new();
    for transient in active_drag
        .map(RetainedDragState::capture)
        .as_ref()
        .map(RootTransient::Drag)
        .into_iter()
        .chain(tooltip_render.map(|tooltip| RootTransient::Tooltip(tooltip, None)))
    {
        append_root_transient(
            &mut scene_builder,
            tree,
            root,
            theme,
            text_engine,
            icon_registry,
            frame_time_ms,
            timeline,
            interpolated_rects,
            scale_factor,
            focused_widget,
            keyboard_mode,
            &mut transient_hits,
            tooltip_triggers,
            transient,
        );
    }
    overlay_hit_regions.extend(transient_hits.into_iter().map(|entry| entry.region));

    (scene_builder.build(), overlay_hit_regions)
}

#[derive(Clone, Default)]
struct RetainedWidgetScene {
    local:                   Arc<[SceneNode]>,
    overlay:                 Arc<[SceneNode]>,
    overlay_eligibility:     MainAffordanceEligibility,
    own_overlay_hit_regions: Vec<OverlayHitEntry>,
    own_tooltip_triggers:    Vec<crate::model::tooltip::TooltipTrigger>,
    composed:                Arc<[SceneNode]>,
    main_affordances:        Vec<MainAffordanceExport>,
    window_popups:           Vec<WindowPopup>,
    overlay_hit_regions:     Vec<OverlayHitEntry>,
    tooltip_triggers:        Vec<crate::model::tooltip::TooltipTrigger>,
    #[cfg(debug_assertions)]
    own_key_widget_map:      HashMap<SceneNodeKey, u64>,
    #[cfg(debug_assertions)]
    key_widget_map:          HashMap<SceneNodeKey, u64>,
}

// Closed stock popup family, including the ordinary standalone ComboBox profile.
// This is not a generic unclipped overlay or a MAIN-affordance export.
#[derive(Clone)]
struct WindowPopup {
    owner: TreeWidgetId,
    nodes: Arc<[SceneNode]>,
}

pub(crate) fn date_time_window_popup_open(widget: &dyn crate::core::widget::Widget) -> bool {
    crate::widgets::menu_surface::window_popup_open(widget)
        || widget
            .as_any()
            .downcast_ref::<crate::widgets::color_picker_field::ColorPickerField>()
            .is_some_and(|picker| picker.window_popup_open())
        || widget
            .as_any()
            .downcast_ref::<crate::widgets::date_time_picker::DateTimePicker>()
            .is_some_and(|picker| picker.window_popup_open())
}

fn standalone_combo_window_popup_visible(node: &crate::core::widget_tree::WidgetNode) -> bool {
    node.cell_editor_presentation == crate::core::appearance::CellEditorPresentation::Standalone
        && node
            .widget
            .as_any()
            .downcast_ref::<crate::widgets::combo_box::ComboBox>()
            .is_some_and(|combo| combo.window_popup_visible())
}

fn window_popup_visible(node: &crate::core::widget_tree::WidgetNode) -> bool {
    date_time_window_popup_open(node.widget.as_ref()) || standalone_combo_window_popup_visible(node)
}

fn subtree_has_window_popup(tree: &WidgetTree, node_id: NodeId) -> bool {
    let Some(node) = tree.node(node_id) else {
        return false;
    };
    !tree.is_collapsed_split_child(node_id)
        && tree.composite_presentation_visible(node_id)
        && (window_popup_visible(node) || tree.children(node_id).into_iter().any(|child| subtree_has_window_popup(tree, child)))
}

fn append_window_popups(builder: &mut SceneBuilder, tree: &WidgetTree, popups: &[WindowPopup]) {
    for popup in popups {
        // Resolve current owner and visibility before selecting the standalone-combo
        // or ordinary window-contribution path.
        let Some(id) = tree.find_by_id(popup.owner) else {
            continue;
        };

        let Some(node) = tree.node(id).filter(|node| window_popup_visible(node)) else {
            continue;
        };

        if standalone_combo_window_popup_visible(node) {
            if !tree.participates_in_frame(id) || !anchored_popover::branch_visible(tree, id) || !tree.composite_presentation_visible(id) {
                continue;
            }

            let Some(viewport) = tree.allocated_host(id).or(tree.root).and_then(|host| tree.get_rect(host)) else {
                continue;
            };

            // ComboBox paints in the pre-scroll basis used by its retained
            // scrollbar layout. Its popup hit region uses this same offset.
            let mut window = SceneBuilder::with_scale_factor(builder.scale_factor());
            window.begin_clip(RectF::new(0.0, 0.0, viewport.width, viewport.height), None);
            window.begin_scroll(tree.cumulative_scroll_offset(id));
            window.push_retained_fragment(popup.nodes.clone());
            window.end_scroll();
            window.end_clip();
            builder.push_modal_fragment(Arc::from(window.build().root), tree.modal_band(popup.owner));
        } else {
            builder.push_modal_fragment(popup.nodes.clone(), tree.modal_band(popup.owner));
        }
    }
}

fn order_window_popup_hits(tree: &WidgetTree, popups: &[WindowPopup], hits: &mut [OverlayHitEntry]) {
    if !hits.iter().any(|entry| popups.iter().any(|popup| popup.owner == entry.region.widget_id)) {
        return;
    }

    // Match the existing per-window paint contribution order within each
    // modal band. Hit and outside-dismiss both consume this publication in reverse.
    hits.sort_by_key(|entry| {
        let owner = entry.region.widget_id;
        (tree.modal_band(owner), popups.iter().position(|popup| popup.owner == owner))
    });
}

struct PaintedLocalFragments {
    local:               Arc<[SceneNode]>,
    overlay:             Arc<[SceneNode]>,
    overlay_eligibility: MainAffordanceEligibility,
    overlay_hit_regions: Vec<OverlayHitEntry>,
    tooltip_triggers:    Vec<crate::model::tooltip::TooltipTrigger>,
    #[cfg(debug_assertions)]
    key_widget_map:      HashMap<SceneNodeKey, u64>,
}

#[derive(Clone)]
struct MainAffordanceExport {
    member: crate::core::paint::ControlSubtreeMember,
    nodes:  Arc<[SceneNode]>,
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
                    if n.control_subtree_member.is_some() || n.modal_band.is_some() || n.paint_translation != (0.0, 0.0) {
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
                SceneNode::BorderRectCorners(n) => n.z_index,
                SceneNode::RoundedRect(n) => n.z_index,
                SceneNode::RoundedRectCorners(n) => n.z_index,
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
        assert!(self.violation.is_none(), "INV-359-MAIN-AFFORDANCE-OUTPUT: complete current overlay must be decorative main output ({:?})", self.violation);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct RetainedPaintContextKey {
    scale_factor_bits: u32,
    focused_widget:    Option<TreeWidgetId>,
    keyboard_mode:     KeyboardAuthorityMode,
}

struct SdfOutputMaterialBasis {
    input:   crate::renderer::wgpu_renderer::SdfMaterialFrameInput,
    pending: bool,
}

#[derive(Default)]
struct RetainedSceneCache {
    #[cfg(feature = "inspector")]
    inspector_panel:        Option<Box<crate::core::inspector::PanelSnapshot>>,
    entries:                HashMap<TreeWidgetId, RetainedWidgetScene>,
    paint_root:             Option<crate::core::widget_tree::WidgetMountToken>,
    context_key:            Option<RetainedPaintContextKey>,
    structure_generation:   u64,
    transient_state:        Option<RetainedTransientState>,
    appearance:             Option<FrameworkAppearanceSnapshot>,
    presentation:           Option<Box<PresentationRuntime>>,
    interpolated_rects:     InterpolatedVisualRects,
    image_dependencies:     Option<Box<RetainedImageDependencies>>,
    image_wake:             Option<crate::platform::window::AppWakeProxy>,
    qualified_sdf_requests: Option<Box<Vec<TargetQualifiedButtonSdfRequest>>>,
    sdf_material_staging:   Option<Box<crate::renderer::wgpu_renderer::SdfMaterialStaging>>,
    selected_sdf_materials: Option<Box<HashMap<TreeWidgetId, Option<SdfMaterialPublication>>>>,
    // P13 must populate this from genuine first Image references, before emission.
    // Reused retained scenes keep these references until their old E is removed.
    sdf_scene_custody:      SdfSceneCustody,
    sdf_paint_inputs:       Option<Box<HashMap<TreeWidgetId, crate::core::widget::ButtonSdfPaintInput>>>,
    sdf_scene_images:       Option<Box<HashSet<ImageBindingIdentity>>>,
    sdf_output_bases:       Option<Box<HashMap<TreeWidgetId, SdfOutputMaterialBasis>>>,
}

#[derive(Debug, Clone, PartialEq)]
struct TargetQualifiedButtonSdfRequest {
    request: crate::core::widget_tree::CapturedButtonSdfRequest,
    key:     crate::renderer::sdf_material_status::SdfMaterialKey,
    // Keep current frame provenance even when the resource key remains equal.
    metrics: crate::renderer::custom_render_prepare::CustomRenderTargetMetrics,
}

/// Read the same enclosing scopes as retained composition, starting at the
/// subtree being painted. The Button's own child clip and scroll do not apply
/// to its local face. Both returned rects are in composed logical coordinates.
fn button_sdf_composition_placement(tree: &WidgetTree, root: NodeId, owner: NodeId, face: RectF) -> Option<(RectF, RectF)> {
    let mut ancestors = Vec::new();
    let mut id = owner;
    loop {
        let node = tree.node(id)?;

        if tree.is_collapsed_split_child(id) || !tree.composite_presentation_visible(id) {
            return None;
        }

        if id == root {
            break;
        }

        id = node.parent?;
        ancestors.push(id);
    }

    // Accumulate enclosing clips before applying each ancestor's scroll offset.
    let mut clip: Option<RectF> = None;
    let mut scroll = (0.0, 0.0);
    for id in ancestors.into_iter().rev() {
        let node = tree.node(id)?;
        let allocation = tree.get_absolute_paint_rect(id)?;
        let widget_clip = node.widget.clip_bounds().map(|local| local.translate(allocation.x, allocation.y));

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
        use crate::renderer::{custom_render_prepare::CustomRenderActivity, sdf_material_status::SdfMaterialStatus};

        let Some(bases) = self.sdf_output_bases.as_mut() else {
            return Vec::new();
        };

        let by_owner: HashMap<_, _> = current.iter().map(|input| (input.key.owner(), input)).collect();
        let mut eligible = Vec::new();

        // Revalidate the original request basis before carrying a replacement forward.
        bases.retain(|owner, basis| {
            let Some(input) = by_owner.get(owner).copied() else {
                return false;
            };

            // Preserve pressed-cell source, tree, surface, revision, scale and active-target identity.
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
                .is_some_and(|publication| matches!(publication.status(), SdfMaterialStatus::Unavailable { .. }));

            if !same_request || failed {
                return false;
            }

            // A replacement already pending remains eligible even when its size now matches.
            if basis.pending || metrics.final_logical_rect.size() != old.key.metrics().final_logical_rect.size() {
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

    fn cancel_obsolete_sdf_composition(&mut self, tree: &mut WidgetTree, eligible: &[crate::renderer::sdf_material_status::SdfMaterialKey]) {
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

            // Release only references from this owner's original tree and surface.
            for (old, identity) in self.sdf_scene_custody.references() {
                if old.owner() == owner && old.tree_lifetime() == key.tree_lifetime() && old.metrics().surface_id == key.metrics().surface_id {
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
        // Keep output bases only for current request/revision images actually present
        // in this surface's scene.
        for qualified in self.qualified_sdf_requests.iter().flat_map(|requests| requests.iter()) {
            if qualified.key.metrics().surface_id != surface {
                continue;
            }

            let request = qualified.request.request();
            let Some(input) = self
                .sdf_paint_inputs
                .as_ref()
                .and_then(|inputs| inputs.get(&qualified.key.owner()))
                .filter(|input| input.key == qualified.key && input.requested_revision == request.revision)
            else {
                continue;
            };

            let Some(_) = input.image.as_ref().filter(|image| {
                image.binding.availability().is_ok() && self.sdf_scene_images.as_ref().is_some_and(|images| images.contains(&image.binding.identity()))
            }) else {
                continue;
            };

            output.push(crate::renderer::wgpu_renderer::SdfMaterialFrameInput {
                key:              qualified.key.clone(),
                request_revision: request.revision,
                source:           request.source,
                pressed:          request.pressed,
                hovered:          request.hovered,
            });
        }

        if output.is_empty() {
            return;
        }

        let bases = self.sdf_output_bases.get_or_insert_with(Default::default);
        for input in output {
            bases.insert(input.key.owner(), SdfOutputMaterialBasis { input, pending: false });
        }
    }

    fn prepare_sdf_paint_inputs(&mut self, tree: &mut WidgetTree) {
        use crate::{
            core::widget::{ButtonSdfPaintImage, ButtonSdfPaintInput},
            renderer::sdf_material_status::{SdfMaterialSource, SdfMaterialStatus},
        };

        if self.selected_sdf_materials.is_none() && self.sdf_paint_inputs.is_none() {
            return;
        }

        let previous = self.sdf_paint_inputs.take().unwrap_or_default();
        let mut next = HashMap::new();
        // Build current Paint inputs with only staging-approved publication continuation.
        for current in self.current_sdf_frame_inputs(tree) {
            let owner = current.key.owner();
            let publication = self
                .selected_sdf_materials
                .as_ref()
                .and_then(|selected| selected.get(&owner))
                .and_then(Option::as_ref)
                .filter(|publication| {
                    publication.key() == &current.key
                        || self
                            .sdf_material_staging
                            .as_ref()
                            .is_some_and(|staging| staging.can_continue_selection(&current, publication.key()))
                });
            let prior = previous.get(&owner).filter(|input| input.key.tree_lifetime() == current.key.tree_lifetime());

            // An admitted request still needs current evidence. Keep its missing
            // publication visible to Paint without reusing an obsolete image.
            if publication.is_none() && prior.is_none() {
                continue;
            }

            // A LightV3/DarkV3 change can still be preparing a new basis while
            // ordinary Theme paint is already current. This carries only that
            // pending fact. Terminal unavailability and active-size gates stay
            // with their material owners.
            let palette_pending = publication.is_none()
                && prior.is_some_and(|prior| match (prior.source, current.source) {
                    (SdfMaterialSource::V3 { dark: old }, SdfMaterialSource::V3 { dark: new }) => old != new || prior.palette_pending,
                    _ => false,
                });

            let mut input = ButtonSdfPaintInput {
                requested_revision: current.request_revision,
                key: publication.map(|publication| publication.key().clone()).unwrap_or(current.key),
                source: current.source,
                palette_pending,
                image: None,
            };

            if let Some(SdfMaterialStatus::Ready { binding }) = publication.map(|p| p.status()) {
                let identity = binding.identity();
                if let Some(staging) = &self.sdf_material_staging {
                    // Scene custody precedes image projection: acquire a missing reference,
                    // then map only a reference held under this same key.
                    if !self.sdf_scene_custody.has_reference(&input.key, identity) {
                        match staging.retain_image_reference(&input.key, identity) {
                            Ok(reference) => self.sdf_scene_custody.retain_reference(reference),
                            Err(error) => tracing::error!(?error, ?owner, "SDF Image acquisition rejected before Paint"),
                        }
                    }

                    if self.sdf_scene_custody.has_reference(&input.key, identity) {
                        if let Some((coverage, uv)) = staging.paint_mapping(&input.key, identity, current.pressed, current.hovered) {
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

        // Retire missing local inputs while preserving old composed-scene protection.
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

        // Refresh scene image identities only when a new scene was actually produced.
        if let Some(scene) = scene {
            fn collect(nodes: &[SceneNode], identities: &mut HashSet<ImageBindingIdentity>) {
                for node in nodes {
                    match node {
                        SceneNode::Image(image) => {
                            if let crate::core::scene::ImageTextureSource::Admitted(identity) = image.texture_source {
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

        // Release absent references or superseded keys whose replacement holds the same image.
        for (key, identity) in self.sdf_scene_custody.references() {
            let owner = key.owner();
            let retained = self.entries.contains_key(&owner)
                && self
                    .image_dependencies
                    .as_ref()
                    .and_then(|dependencies| dependencies.by_owner.get(&owner))
                    .is_some_and(|bindings| bindings.iter().any(|binding| binding.identity() == identity));
            let in_scene = self.sdf_scene_images.as_ref().is_some_and(|identities| identities.contains(&identity));
            let replaced_eligibility = self.sdf_paint_inputs.as_ref().and_then(|inputs| inputs.get(&owner)).is_some_and(|input| {
                input.key != key
                    && input
                        .image
                        .as_ref()
                        .is_some_and(|image| image.binding.identity() == identity && self.sdf_scene_custody.has_reference(&input.key, identity))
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

    fn commit_sdf_materials_before_paint(&mut self, renderer: &mut WgpuRenderer, tree: &mut WidgetTree) {
        if self.sdf_material_staging.is_none() && self.selected_sdf_materials.is_none() {
            return;
        }

        let current = self.current_sdf_frame_inputs(tree);
        let publications = self
            .sdf_material_staging
            .as_ref()
            .map(|staging| staging.publications_before_paint(renderer, &current))
            .unwrap_or_default();

        // Drop stale selections after querying current pre-Paint publications.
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

        // Prefer an exact current publication, then staging's lawful continuation.
        for input in &current {
            let owner = input.key.owner();
            let next = publications
                .iter()
                .find(|(publication, _)| publication.key() == &input.key)
                .cloned()
                .or_else(|| {
                    let old = selected.get(&owner)?.as_ref()?;
                    self.sdf_material_staging.as_ref()?.continuing_publication(renderer, input, old.key())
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

            if let Err(error) = tree.publish_sdf_material(slot, &committed_key, identity, publication) {
                tracing::error!(?error, ?owner, "SDF pre-Paint material commit rejected");
            }
        }

        selected.retain(|_, publication| publication.is_some());
        if !selected.is_empty() {
            self.selected_sdf_materials = Some(selected);
        }
    }

    fn current_sdf_frame_inputs(&self, tree: &WidgetTree) -> Vec<crate::renderer::wgpu_renderer::SdfMaterialFrameInput> {
        self.qualified_sdf_requests
            .iter()
            .flat_map(|requests| requests.iter())
            .filter(|qualified| tree.is_current_button_sdf_request(&qualified.request))
            .map(|qualified| {
                let request = qualified.request.request();
                crate::renderer::wgpu_renderer::SdfMaterialFrameInput {
                    key:              qualified.key.clone(),
                    request_revision: request.revision,
                    source:           request.source,
                    pressed:          request.pressed,
                    hovered:          request.hovered,
                }
            })
            .collect()
    }

    fn admit_sdf_materials_after_paint(&mut self, renderer: &mut WgpuRenderer, tree: &WidgetTree) -> bool {
        if self.sdf_material_staging.is_none() {
            return false;
        }

        // Active-size replacements use pre-Paint; admit only the remaining cold inputs here.
        let current = self.current_sdf_frame_inputs(tree);
        let eligible = self.active_sdf_size_replacement_keys(&current);
        let cold: Vec<_> = current.into_iter().filter(|input| !eligible.iter().any(|key| key == &input.key)).collect();

        let staging = self.sdf_material_staging.as_mut().expect("existing Frame A owner");
        let changed = staging.admit_after_paint(renderer, &cold);
        changed || staging.needs_followup()
    }

    /// Only the final-layout, pre-preparation boundary supplies these inputs.
    /// This freezes target metadata; it neither prepares nor admits a material.
    fn qualify_sdf_requests_after_layout(&mut self, tree: &WidgetTree, root: NodeId, target: Option<CustomRenderTargetSnapshot>) {
        let Some(target) = target else {
            self.qualified_sdf_requests = None;
            return;
        };

        let mut qualified = Vec::new();
        // Qualify request, mount and layout identity, then composed visibility and
        // target metrics, before freezing this frame's key and provenance.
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

            let (Some(rect), Some(viewport)) = (tree.get_absolute_paint_rect(node_id), tree.get_viewport(node_id)) else {
                continue;
            };

            let Some((composed, visible)) = button_sdf_composition_placement(tree, root, node_id, rect) else {
                continue;
            };

            let Ok(metrics) = target.metrics_for_visible_rect(rect, viewport, Some(visible)) else {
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
#[path = "../tests/app/sdf_target_qualification_tests.rs"]
mod sdf_target_qualification_tests;

struct RetainedImageDependencies {
    invalidations: Arc<ImageBindingInvalidations>,
    by_identity:   HashMap<ImageBindingIdentity, HashSet<TreeWidgetId>>,
    by_owner:      HashMap<TreeWidgetId, Vec<ImageBinding>>,
}

impl RetainedImageDependencies {
    fn new(wake: Option<&crate::platform::window::AppWakeProxy>) -> Self {
        let wake = wake.cloned().map(|proxy| {
            Box::new(move || {
                let _ = proxy.send_event(());
            }) as Box<crate::renderer::gpu_custody::GpuNotify>
        });

        Self {
            invalidations: Arc::new(ImageBindingInvalidations::new(wake)),
            by_identity:   HashMap::new(),
            by_owner:      HashMap::new(),
        }
    }

    fn replace(&mut self, owner: TreeWidgetId, bindings: Vec<ImageBinding>) {
        // Remove this owner's old reverse-index entries before installing current bindings.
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

        // Observe each unique binding once and update both retained indices for this owner.
        let mut unique = Vec::new();
        for binding in bindings {
            if unique.contains(&binding) {
                continue;
            }

            self.by_identity.entry(binding.identity()).or_default().insert(owner);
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

        let dependencies = self
            .image_dependencies
            .get_or_insert_with(|| Box::new(RetainedImageDependencies::new(self.image_wake.as_ref())));

        dependencies.replace(owner, bindings);

        if dependencies.by_owner.is_empty() {
            self.image_dependencies = None;
        }
    }
}

#[cfg(test)]
pub(crate) fn drain_requested_images_for_reused_scene(renderer: &mut WgpuRenderer) {
    if renderer.has_pending_image_admissions() || renderer.has_pending_image_unregistrations() {
        renderer.drain_pending_image_registrations();
    }
}

struct NativeStartupOutput {
    required:   bool,
    attempt_id: crate::core::frame_realization::AppFrameAttemptId,
    primary:    SurfaceId,
}

impl NativeStartupOutput {
    fn new(
        attempt_id: crate::core::frame_realization::AppFrameAttemptId,
        primary: SurfaceId,
        primary_startup_complete: bool,
        startup_ready: bool,
        primary_output_ready: bool,
    ) -> Self {
        Self {
            required: cfg!(not(target_arch = "wasm32")) && !primary_startup_complete && startup_ready && primary_output_ready,
            attempt_id,
            primary,
        }
    }

    fn reject(&self, cause: std::fmt::Arguments<'_>) {
        if self.required {
            panic!("SPEC-HAL-018 §16: native startup attempt {:?}, expected primary {:?}: {cause}", self.attempt_id, self.primary);
        }
    }

    fn require_success<T, E: std::fmt::Debug>(&self, operation: &str, result: Result<T, E>) -> Result<T, E> {
        result.inspect_err(|cause| self.reject(format_args!("{operation}: {cause:?}")))
    }

    fn require_primary(&self, mut outputs: impl Iterator<Item = SurfaceId>) {
        if self.required && !outputs.any(|surface| surface == self.primary) {
            self.reject(format_args!("Render produced no primary output"));
        }
    }
}

struct CompiledAppAttempt {
    id:                   crate::core::frame_realization::AppFrameAttemptId,
    plots:                Vec<crate::plot::PlotPreparationEvidence>,
    recorder:             Option<AppFrameRecorder>,
    primary_output_ready: bool,
    startup_ready:        bool,
    should_present:       bool,
    render_time:          Instant,
    build_scene_started:  Instant,
    compile_started:      Instant,
    draw_plan_us:         u128,
    #[cfg(not(target_arch = "wasm32"))]
    native_bases:         Vec<window_views::NativeFrameBasis>,
}

impl CompiledAppAttempt {
    fn native_startup_output(&self, primary_startup_complete: bool, base_surface_id: SurfaceId) -> NativeStartupOutput {
        NativeStartupOutput::new(self.id, base_surface_id, primary_startup_complete, self.startup_ready, self.primary_output_ready)
    }

    fn check_compile_outcome<T>(
        &mut self,
        result: &Result<crate::renderer::RendererCompileOutcome<T>, crate::renderer::RendererCompileError>,
        primary_startup_complete: bool,
        base_surface_id: SurfaceId,
    ) {
        let startup = self.native_startup_output(primary_startup_complete, base_surface_id);
        match result {
            Ok(crate::renderer::RendererCompileOutcome::NoTargets) => {
                if let Some(recorder) = &mut self.recorder {
                    recorder.unavailable(AppFrameCompileOutcome::NoTargets);
                }
                startup.reject(format_args!("Compile returned NoTargets"));
            }
            Err(error) => {
                if let Some(recorder) = &mut self.recorder {
                    recorder.unavailable(AppFrameCompileOutcome::Failed(error.clone()));
                }
                startup.reject(format_args!("Compile failed: {error:?}"));
            }
            _ => {}
        }
    }
}

struct SuspendedAppCompile {
    identity: crate::renderer::RendererPreparationIdentity,
    attempt:  CompiledAppAttempt,
}

fn cancel_suspended_app_compile(renderer: &mut WgpuRenderer, suspended: &mut Option<SuspendedAppCompile>) {
    if let Some(waiting) = suspended.take() {
        renderer.cancel_pending_preparation(&waiting.identity);
    }
}

#[cfg(target_arch = "wasm32")]
fn browser_input_constraints(physical: winit::dpi::PhysicalSize<u32>, platform_density: f32, scale: f32, visible: Option<Size>) -> Constraints {
    let logical = Size::new(physical.width as f32 / scale, physical.height as f32 / scale);
    Constraints::loose(visible.map_or(logical, |visible| {
        Size::new(logical.width.min(visible.width * platform_density / scale), logical.height.min(visible.height * platform_density / scale))
    }))
}

// Both immediate and asynchronously qualified frames use this same Encode and
// sealed submission path. No requested scene is rebuilt to settle a Promise.
fn finish_compiled_app_attempt(
    renderer: &mut WgpuRenderer,
    compiled: crate::renderer::sdf_frame_custody::SdfCompiledFrame,
    attempt: &mut CompiledAppAttempt,
    #[cfg_attr(target_arch = "wasm32", allow(unused_variables))] window: &winit::window::Window,
    base_surface_id: SurfaceId,
    primary_startup_complete: &mut bool,
    required_text_faults: &mut RequiredTextFaultGuard,
    retained_scene_cache: &mut RetainedSceneCache,
    context: &mut AppContext,
    #[cfg_attr(target_arch = "wasm32", allow(unused_variables))] child_windows: &mut HashMap<winit::window::WindowId, window_views::RuntimeChildWindow>,
) -> bool {
    // Keep compile diagnostics and target submission bound to this original attempt.
    let startup = attempt.native_startup_output(*primary_startup_complete, base_surface_id);
    let compile_us = attempt.compile_started.elapsed().as_micros();
    resize_profiler::add_compile_time_us(compile_us as u64);
    required_text_faults.compiled(attempt.id, compiled.plan());

    // Snapshot primary Plot bindings before consuming the compiled frame.
    let plot_images: Vec<_> = if attempt.primary_output_ready {
        attempt
            .plots
            .iter()
            .filter_map(|plot| {
                let front = plot.front.as_ref()?;
                let binding = renderer.compiled_plot_image(compiled.plan(), base_surface_id, front.texture_id());
                Some((front.clone(), binding))
            })
            .collect()
    } else {
        Vec::new()
    };

    if let Some(recorder) = &mut attempt.recorder {
        recorder.compiled_frame(&compiled);
    }

    // Consume the compiled frame through its existing rendering and custody owner.
    let render_start = Instant::now();
    let outputs = startup
        .require_success("Render failed", renderer.render_sdf_frame(compiled))
        .unwrap_or_else(|error| {
            tracing::error!(?error, "SDF output custody failed; frame cancelled before submission");
            Vec::new()
        });

    startup.require_primary(outputs.iter().map(|output| output.surface_id()));
    let no_outputs = outputs.is_empty();
    let render_us = render_start.elapsed().as_micros();
    resize_profiler::add_render_time_us(render_us as u64);

    // Submit only outputs whose current resource evidence still permits presentation.
    let submit_start = Instant::now();
    let mut submitted_output = false;
    for output in outputs {
        let surface_id = output.surface_id();
        required_text_faults.assert_output_allowed(attempt.id, surface_id);

        if surface_id == base_surface_id {
            // Primary Plot fronts must still match their required compiled image bindings.
            let mut first_refusal = None;
            for (front, binding) in &plot_images {
                let Some(required) = front.required_binding() else {
                    continue;
                };

                let expected = required.identity();
                let availability = (Some(expected) == *binding).then(|| required.availability());

                if availability != Some(Ok(())) {
                    first_refusal.get_or_insert((front.texture_id(), expected, *binding, availability));
                    front.withdraw();
                    tracing::warn!(texture_id = front.texture_id(), "Current Plot image refused before target submission");
                }
            }

            // Report a refused primary Plot binding before any target submission.
            if let Some((texture_id, expected, compiled, availability)) = first_refusal {
                renderer.gpu_resources().image_admission.notify();
                startup.reject(format_args!(
                    "Plot texture {texture_id} refused: required binding {expected:?}, compiled binding {compiled:?}, availability check {availability:?}"
                ));
                continue;
            }
        }

        // Output production and successful submission have separate recorder events.
        if let Some(recorder) = &mut attempt.recorder {
            recorder.output_produced(surface_id);
        }

        // Preserve the primary-startup, retained-child and ordinary submission paths.
        let completes_primary_startup = !*primary_startup_complete && attempt.startup_ready && surface_id == base_surface_id;
        #[cfg(not(target_arch = "wasm32"))]
        let ordinary_output = if completes_primary_startup {
            // The first primary output reveals its window through the startup callback.
            crate::platform::window::prepare_startup_visibility(window);

            if let Err(error) = startup.require_success(
                "Startup submission failed",
                renderer.submit_sdf_output_startup(output, || {
                    #[cfg(target_os = "macos")]
                    tracing::debug!(target: "halcyon::native_startup", event = "primary_gpu_completed",
                        attempt = attempt.id.sequence(), surface = surface_id.raw());
                    window.set_visible(true);
                    #[cfg(target_os = "macos")]
                    tracing::debug!(target: "halcyon::native_startup", event = "primary_revealed",
                        attempt = attempt.id.sequence(), surface = surface_id.raw());
                }),
            ) {
                tracing::error!(?error, "Startup Image custody validation failed; target not presented");
                continue;
            }

            crate::platform::window::finish_startup_visibility(window);
            #[cfg(target_os = "macos")]
            tracing::debug!(target: "halcyon::native_startup", event = "primary_present_called",
                attempt = attempt.id.sequence(), surface = surface_id.raw());

            None
        } else if let Some(child) = child_windows
            .values_mut()
            .find(|child| child.surface_id == surface_id && child.retained.is_some())
        {
            let view = child.retained.as_mut().expect("retained output owner");

            if view.closing.is_some() {
                continue;
            }

            // A retained child submits once through startup or its already-visible path.
            let result = if !view.startup_complete {
                crate::platform::window::prepare_startup_visibility(child.window.as_ref());
                renderer.submit_sdf_output_startup(output, || {
                    #[cfg(not(target_os = "macos"))]
                    child.window.set_visible(true);
                })
            } else {
                renderer.submit_sdf_output(output)
            };

            if let Err(error) = result {
                window_views::begin_window_retirement(
                    context,
                    child.window_id,
                    view,
                    Some(WindowViewFailure {
                        kind:    WindowViewFailureKind::ContentStartup,
                        message: format!("output submission: {error:?}"),
                    }),
                );
                continue;
            }

            // Complete child startup only after its submission was accepted.
            if !view.startup_complete {
                crate::platform::window::finish_startup_visibility(child.window.as_ref());
                #[cfg(target_os = "macos")]
                drop(view.startup_presentation.take());
                view.startup_complete = true;
            }

            view.cache.note_sdf_target_output(surface_id);
            if let Some(runtime) = &mut view.cache.presentation {
                runtime.submitted(attempt.id, surface_id, renderer.frame_epoch());
            }

            None
        } else {
            Some(output)
        };

        #[cfg(target_arch = "wasm32")]
        let ordinary_output = Some(output);

        // Ordinary output reaches its submission owner exactly once.
        if let Some(output) = ordinary_output
            && let Err(error) = renderer.submit_sdf_output(output)
        {
            tracing::error!(?error, ?surface_id, "SDF submission rejected; target not presented");
            continue;
        }

        // Publish target success only after its submission path returned without refusal.
        if completes_primary_startup {
            *primary_startup_complete = true;
        }
        submitted_output = true;
        required_text_faults.submitted_and_presented(attempt.id, surface_id);

        // Successful primary output publishes both Plot receipts and its retained
        // SDF output basis; other targets retain their existing bookkeeping.
        if surface_id == base_surface_id {
            for (front, binding) in &plot_images {
                if let Some(binding) = binding {
                    front.record_submitted(*binding);
                }
            }
        }

        if surface_id == base_surface_id {
            retained_scene_cache.note_sdf_target_output(surface_id);
        }

        context.ui_scale.set_output(surface_id, UiScaleTargetOutput::Submitted);
        if let Some(runtime) = &mut retained_scene_cache.presentation {
            runtime.submitted(attempt.id, surface_id, renderer.frame_epoch());
        }

        if let Some(recorder) = &mut attempt.recorder {
            recorder.submitted_and_presented(surface_id);
        }
    }

    let submit_us = submit_start.elapsed().as_micros();
    resize_profiler::add_submit_time_us(submit_us as u64);

    // Advance only for empty output or at least one successful submission.
    let completed_frame = no_outputs || submitted_output;
    if completed_frame {
        renderer.advance_frame();
    }

    tracing::debug!(
        build_scene_us = attempt.build_scene_started.elapsed().as_micros(),
        draw_plan_us = attempt.draw_plan_us,
        compile_us,
        render_us,
        submit_us,
        "frame: pipeline stages"
    );

    // Flush the existing Metal transaction only after an output was submitted.
    #[cfg(target_os = "macos")]
    if submitted_output && renderer.uses_metal_backend() {
        unsafe {
            let _: () = objc2::msg_send![objc2::class!(CATransaction), flush];
        }
    }

    completed_frame
}

fn publish_framework_appearance(tree: &mut WidgetTree, cache: &mut RetainedSceneCache, next: Option<&FrameworkAppearanceSnapshot>) {
    let previous = cache.appearance.as_ref();
    if previous == next {
        return;
    }

    // Invalidate only owners whose appearance differs between the two snapshots.
    let mut owners: Vec<_> = previous.into_iter().chain(next).flat_map(FrameworkAppearanceSnapshot::owners).collect();
    owners.sort_unstable_by_key(|owner| owner.0);
    owners.dedup();
    for owner in owners {
        if previous.map(|snapshot| snapshot.for_owner(owner)) != next.map(|snapshot| snapshot.for_owner(owner)) {
            if let Some(node) = tree.find_by_id(owner) {
                tree.mark_paint_dirty(node);
            }
        }
    }

    cache.appearance = next.cloned();
}

#[derive(Clone, PartialEq)]
struct RetainedTransientState {
    drag:          Option<RetainedDragState>,
    tooltip:       Option<TooltipRenderState>,
    tooltip_owner: Option<TreeWidgetId>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct RetainedDragState {
    source_widget:  TreeWidgetId,
    display_x_bits: u32,
    display_y_bits: u32,
    width_bits:     u32,
    height_bits:    u32,
    alpha_bits:     u32,
}

enum RootTransient<'a> {
    Drag(&'a RetainedDragState),
    Tooltip(&'a TooltipRenderState, Option<TreeWidgetId>),
}

#[allow(clippy::too_many_arguments)]
fn append_root_transient(
    builder: &mut SceneBuilder,
    tree: &WidgetTree,
    root: NodeId,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
    icon_registry: &crate::core::icon::IconRegistry,
    frame_time_ms: u64,
    timeline: &crate::core::animation::Timeline,
    interpolated_rects: &InterpolatedVisualRects,
    scale_factor: f32,
    focused_widget: Option<TreeWidgetId>,
    keyboard_mode: KeyboardAuthorityMode,
    hits: &mut Vec<OverlayHitEntry>,
    triggers: &mut Vec<crate::model::tooltip::TooltipTrigger>,
    transient: RootTransient<'_>,
) {
    let owner = match transient {
        RootTransient::Drag(drag) => Some(drag.source_widget),
        RootTransient::Tooltip(_, owner) => owner,
    };

    // Reject stale owners and keep ownerless transients outside modal composition.
    if owner.is_some_and(|owner| tree.find_by_id(owner).is_none()) || tree.has_modal_composition_for(root) && owner.is_none() {
        return;
    }

    // Paint locally before assigning the fragment's existing modal band.
    let mut local = SceneBuilder::with_scale_factor(scale_factor);
    {
        let mut cx = PaintContext::new_with_overlay_output(
            tree,
            &mut local,
            theme,
            text_engine,
            icon_registry,
            frame_time_ms,
            timeline,
            interpolated_rects,
            OverlayHitOutput::Retained(hits),
            triggers,
            scale_factor,
            focused_widget,
            keyboard_mode,
        );
        match transient {
            RootTransient::Drag(drag) => {
                let alpha = f32::from_bits(drag.alpha_bits);
                if alpha > 0.001 {
                    if let Some(node) = tree.find_by_id(drag.source_widget).and_then(|id| tree.node(id)) {
                        node.widget.paint_drag_proxy(
                            &mut cx,
                            RectF::new(
                                f32::from_bits(drag.display_x_bits) + 8.0,
                                f32::from_bits(drag.display_y_bits) + 8.0,
                                f32::from_bits(drag.width_bits),
                                f32::from_bits(drag.height_bits),
                            ),
                            alpha,
                        );
                    }
                }
            }
            RootTransient::Tooltip(tooltip, _) => crate::widgets::tooltip_surface::TooltipSurface::paint_standalone(&mut cx, tooltip.anchor, &tooltip.content),
        }
    }

    builder.push_modal_fragment(Arc::from(local.build().root), owner.and_then(|owner| tree.modal_band(owner)));
}

impl RetainedDragState {
    fn capture(drag: &crate::core::drag_drop::DragSession) -> Self {
        Self {
            source_widget:  drag.source_widget,
            display_x_bits: drag.display_pos.x.to_bits(),
            display_y_bits: drag.display_pos.y.to_bits(),
            width_bits:     drag.source_size.width.to_bits(),
            height_bits:    drag.source_size.height.to_bits(),
            alpha_bits:     drag.ghost_alpha.to_bits(),
        }
    }
}

struct RetainedPaintOutcome {
    scene:               Option<SceneGraph>,
    overlay_hit_regions: Vec<OverlayHitEntry>,
    visual_changed:      bool,
}

struct RetainedPaintEnvironment<'a> {
    tree:                 &'a WidgetTree,
    theme:                &'a Theme,
    text_engine:          &'a mut dyn TextEngine,
    icon_registry:        &'a crate::core::icon::IconRegistry,
    frame_time_ms:        u64,
    timeline:             &'a crate::core::animation::Timeline,
    interpolated_rects:   &'a InterpolatedVisualRects,
    scale_factor:         f32,
    focused_widget:       Option<TreeWidgetId>,
    keyboard_mode:        KeyboardAuthorityMode,
    appearance:           Option<&'a FrameworkAppearanceSnapshot>,
    cache:                &'a mut RetainedSceneCache,
    cleaned_nodes:        Vec<NodeId>,
    recomposed_fragments: usize,
}

impl RetainedPaintEnvironment<'_> {
    fn build_fragment(&mut self, node_id: NodeId) -> Option<RetainedWidgetScene> {
        let node = self.tree.node(node_id)?;

        if !self.tree.participates_in_frame(node_id)
            || !anchored_popover::branch_visible(self.tree, node_id)
            || !self.tree.composite_presentation_visible(node_id)
        {
            return None;
        }

        #[cfg(debug_assertions)]
        debug_assert!(node.layout_epoch > 0 && !node.dirty_layout, "SPEC-HAL-354: retained paint requires valid completed geometry for {:?}", node_id);

        let widget_id = node.id;
        let window_popup = window_popup_visible(node);
        let empty_combo_popup = window_popup && standalone_combo_window_popup_visible(node);
        let cached = self.cache.entries.get(&widget_id).cloned();

        // Reuse cached composition only while this node has no composition dirtiness.
        if !node.dirty_composition {
            if let Some(cached) = cached {
                return Some(cached);
            }
        }

        // Keep local paint when only descendant composition needs rebuilding.
        let repaint_local = node.dirty_paint || cached.is_none();
        let painted = if repaint_local {
            self.paint_local_fragments(node_id)?
        } else {
            let cached = cached.as_ref()?;
            PaintedLocalFragments {
                local:                                   cached.local.clone(),
                overlay:                                 cached.overlay.clone(),
                overlay_eligibility:                     cached.overlay_eligibility,
                overlay_hit_regions:                     cached.own_overlay_hit_regions.clone(),
                tooltip_triggers:                        cached.own_tooltip_triggers.clone(),
                #[cfg(debug_assertions)]
                key_widget_map:                          cached.own_key_widget_map.clone(),
            }
        };

        let local = painted.local;
        let overlay = painted.overlay;
        let overlay_eligibility = painted.overlay_eligibility;
        let own_overlay_hit_regions = painted.overlay_hit_regions;
        let own_tooltip_triggers = painted.tooltip_triggers;
        #[cfg(debug_assertions)]
        let own_key_widget_map = painted.key_widget_map;

        // Snapshot child scopes before recursively composing their fragments.
        let (abs_rect, children, spec088_clip, clip_bounds, clip_rounded, scroll_offset) = {
            let node = self.tree.node(node_id)?;
            (
                self.tree.get_absolute_paint_rect(node_id).unwrap_or(RectF::zero()),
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
        let mut window_popups = Vec::new();
        let mut overlay_hit_regions = own_overlay_hit_regions.clone();
        let mut tooltip_triggers = own_tooltip_triggers.clone();
        #[cfg(debug_assertions)]
        let mut key_widget_map = own_key_widget_map.clone();

        // Child content receives structural clip, widget clip and scroll scopes
        // after this owner's local face has already entered the builder.
        if let Some(source) = spec088_clip {
            builder.begin_clip(source, None);
        }

        let absolute_clip = clip_bounds.map(|clip_rect| RectF::new(abs_rect.x + clip_rect.x, abs_rect.y + clip_rect.y, clip_rect.width, clip_rect.height));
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

        // Recompose children with their original tab-preview, modal-band and subtree membership.
        for (child_id, member) in children {
            if let Some(child_rect) = self.tree.get_absolute_paint_rect(child_id) {
                if child_rect.width <= 0.0 && child_rect.height <= 0.0 {
                    continue;
                }
            }

            if let Some(child) = self.build_fragment(child_id) {
                // HAL110: preserve explicit child intervals inside the owner's content band.
                let content_member = self.tree.scroll_area_content_member(node_id, child_id);
                if let Some(member) = content_member {
                    builder.begin_control_subtree_member(member);
                }

                let preview = self.tree.document_tab_close_pose(child_id);
                let band = self.tree.node(child_id).and_then(|node| self.tree.modal_root_band(node.id));

                if let Some((translation, lifted)) = preview {
                    debug_assert!(band.is_none() && child.main_affordances.is_empty() && child.window_popups.is_empty());
                    builder.push_document_tab_fragment(child.composed.clone(), member, translation, lifted);
                } else if band.is_some() {
                    let fragment = SceneNode::RetainedFragment(crate::core::scene::RetainedFragmentNode {
                        children:               child.composed.clone(),
                        control_subtree_member: member,
                        modal_band:             band,
                        paint_translation:      (0.0, 0.0),
                    });
                    builder.push_retained_fragment(Arc::from([fragment]));
                } else {
                    builder.push_control_subtree_fragment(child.composed.clone(), member);
                }

                // Affordances retain their declaring scope or carry the enclosing scopes outward.
                for export in child.main_affordances {
                    if export.member.scope == widget_id {
                        builder.push_control_subtree_fragment(export.nodes, Some(export.member));
                    } else {
                        let mut scoped = SceneBuilder::with_scale_factor(self.scale_factor);
                        // Escaped affordances carry structural clip, widget clip and scroll
                        // in the same order as ordinary descendant composition.
                        if let Some(source) = spec088_clip {
                            scoped.begin_clip(source, None);
                        }

                        if let Some(clip) = absolute_clip {
                            scoped.begin_clip(clip, clip_rounded.map(Into::into));
                        }

                        if let Some(offset) = scroll_offset {
                            scoped.begin_scroll(offset);
                        }

                        if let Some(member) = content_member {
                            scoped.begin_control_subtree_member(member);
                        }

                        scoped.push_retained_fragment(export.nodes);

                        if content_member.is_some() {
                            scoped.end_control_subtree_member();
                        }

                        // Reverse the opened scopes before freezing this escaped fragment;
                        // the built fragment carries those scopes explicitly.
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
                            nodes:  Arc::from(scoped.build().root),
                        });
                    }
                }

                // A tab-close preview omits the child's ordinary hit and tooltip data.
                if preview.is_none() {
                    overlay_hit_regions.extend(child.overlay_hit_regions);
                    tooltip_triggers.extend(child.tooltip_triggers.iter().cloned());
                }

                // A window contribution never inherits content clip/scroll scopes.
                window_popups.extend(child.window_popups);
                if content_member.is_some() {
                    builder.end_control_subtree_member();
                }

                #[cfg(debug_assertions)]
                merge_retained_key_widget_map(&mut key_widget_map, &child.key_widget_map);
            }
        }

        // Close descendant scopes in reverse order before exporting this owner's overlay:
        // scroll, widget clip, then structural clip.
        if scroll_offset.is_some() {
            builder.end_scroll();
        }

        if clip_bounds.is_some() {
            builder.end_clip();
        }

        if spec088_clip.is_some() {
            builder.end_clip();
        }

        // Route the overlay to its window, declared affordance or ordinary local scope.
        if window_popup && (!overlay.is_empty() || empty_combo_popup) {
            window_popups.push(WindowPopup {
                owner: widget_id,
                nodes: overlay.clone(),
            });
        } else if let Some(member) = self.tree.control_subtree_main_affordance(node_id) {
            overlay_eligibility.assert_exportable();
            main_affordances.push(MainAffordanceExport {
                member,
                nodes: overlay.clone(),
            });
        } else {
            let member = self.tree.compact_split_affordance_member(node_id);
            if member.is_some() {
                overlay_eligibility.assert_exportable();
            }
            builder.push_control_subtree_fragment(overlay.clone(), member);
        }

        // Cache composed content and its original overlay, hit and tooltip ownership together.
        let composed = Arc::<[SceneNode]>::from(builder.build().root);
        let retained = RetainedWidgetScene {
            local,
            overlay,
            overlay_eligibility,
            own_overlay_hit_regions,
            own_tooltip_triggers,
            composed,
            main_affordances,
            window_popups,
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

    fn paint_local_fragments(&mut self, node_id: NodeId) -> Option<PaintedLocalFragments> {
        // Read layout geometry and the current visual projection separately.
        let node = self.tree.node(node_id)?;
        let widget_id = node.id;
        let abs_rect = self.tree.get_absolute_paint_rect(node_id).unwrap_or(RectF::zero());
        let visual_rect = self.interpolated_rects.get(&widget_id).copied().unwrap_or(abs_rect);
        let children = self.tree.children(node_id);

        // Local Paint collects its own hits, tooltip triggers and admitted-image dependencies.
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
            cx.set_button_sdf_material(self.cache.sdf_paint_inputs.as_ref().and_then(|inputs| inputs.get(&widget_id)));
            cx.scene.set_current_painting_widget(widget_id.0);

            resize_profiler::inc_local_paint();
            node.widget.paint(&mut cx, visual_rect, &children);
            cx.paint_focus_indicator_for(widget_id, visual_rect);
            cx.scene.clear_current_painting_widget();
        }

        #[cfg(feature = "inspector")]
        // SPEC-HAL-426 INV-426-REALIZATION sees completed local paint only.
        self.tree
            .observe_inspector_node(node_id, || crate::core::inspector::InspectorObservation::LocalPaint { rect: visual_rect });

        // With the local PaintContext borrow ended, freeze its scene and image dependencies.
        let mut image_dependencies = local_builder.take_admitted_image_dependencies();
        let local_scene = local_builder.build();
        #[cfg(debug_assertions)]
        let mut own_key_widget_map = local_scene.key_widget_map().clone();
        let local = Arc::<[SceneNode]>::from(local_scene.root);

        // Overlay Paint keeps absolute geometry and separate transient-output collectors.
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

        // Collect both image-dependency sets before replacing this owner's retained index.
        image_dependencies.extend(overlay_builder.take_admitted_image_dependencies());
        self.cache.replace_image_dependencies(widget_id, image_dependencies);

        let overlay_scene = overlay_builder.build();
        #[cfg(debug_assertions)]
        merge_retained_key_widget_map(&mut own_key_widget_map, overlay_scene.key_widget_map());
        let overlay = Arc::<[SceneNode]>::from(overlay_scene.root);
        let overlay_eligibility = MainAffordanceEligibility::capture(&overlay, !overlay_hit_regions.is_empty(), !overlay_tooltip_triggers.is_empty());

        // Preserve both local and overlay input-side metadata in the retained result.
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
fn merge_retained_key_widget_map(destination: &mut HashMap<SceneNodeKey, u64>, source: &HashMap<SceneNodeKey, u64>) {
    for (key, widget_id) in source {
        let previous = destination.insert(*key, *widget_id);
        debug_assert!(previous.is_none(), "SPEC-HAL-083: retained SceneNodeKey {:?} was emitted more than once", key);
    }
}

#[cfg(debug_assertions)]
fn paint_clip_debug_outline(builder: &mut SceneBuilder, rect: RectF) {
    let color = crate::core::paint::Color::from_srgb(1.0, 0.0, 1.0, 0.8).into();
    let width = 2.0;
    builder.push_rect(RectF::new(rect.x, rect.y, rect.width, width), color, 100, None);
    builder.push_rect(RectF::new(rect.x, rect.y + rect.height - width, rect.width, width), color, 100, None);
    builder.push_rect(RectF::new(rect.x, rect.y, width, rect.height), color, 100, None);
    builder.push_rect(RectF::new(rect.x + rect.width - width, rect.y, width, rect.height), color, 100, None);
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
) -> RetainedPaintOutcome {
    tree.assert_control_subtree_orders_current();
    tree.assert_modal_composition_current();

    // Retire cached entries and image indices when this root's concrete mount changes.
    let paint_root = tree.node(root).and_then(|node| tree.concrete_mount(node.id));
    if retained_cache.paint_root != paint_root {
        retained_cache.entries.clear();
        retained_cache.image_dependencies = None;
        retained_cache.paint_root = paint_root;
    }

    let structure_generation = tree.structure_generation();
    if retained_cache.structure_generation != structure_generation {
        // A common tree revision validates this cache's own concrete host; a
        // foreign attachment does not invalidate its unchanged fragments.
        let mut removed = Vec::new();
        retained_cache.entries.retain(|owner, _| {
            let live = tree.find_by_id(*owner).is_some_and(|node| tree.is_descendant_or_same(node, root));
            if !live {
                removed.push(*owner);
            }
            live
        });

        for owner in removed {
            retained_cache.replace_image_dependencies(owner, Vec::new());
        }
        retained_cache.structure_generation = structure_generation;
    }

    // Consume dependency invalidations before considering clean-root reuse.
    if let Some(dependencies) = &retained_cache.image_dependencies {
        dependencies.invalidate(tree);
    }

    // Compare context and invalidate affected owners before reusing local paint.
    let context_key = RetainedPaintContextKey {
        scale_factor_bits: scale_factor.to_bits(),
        focused_widget,
        keyboard_mode,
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

    if retained_cache.context_key.map(|key| key.scale_factor_bits) != Some(context_key.scale_factor_bits)
        || cfg!(debug_assertions) && std::env::var("HALCYON_DEBUG_CLIPS").is_ok()
    {
        tree.mark_subtree_paint_dirty(root);
    }

    retained_cache.context_key = Some(context_key);

    // Reconcile both old and current interpolated owners: removed transitions
    // must invalidate their former paint just as changed projections do.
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

    retained_cache.interpolated_rects.clone_from(interpolated_rects);
    tree.invalidate_changed_popup_hits_in_root(Some(root), scale_factor, interpolated_rects);

    let drag_state = active_drag.cloned();

    // Reuse a clean root only when its resolved transient output is unchanged.
    let root_widget_id = tree.node(root).map(|node| node.id);
    let root_is_clean = tree.node(root).is_some_and(|node| !node.dirty_composition);
    if !force_scene && root_is_clean {
        if let Some(root_scene) = root_widget_id.and_then(|widget_id| retained_cache.entries.get(&widget_id)) {
            let transient_state = RetainedTransientState {
                drag:          drag_state,
                tooltip:       tooltip_render
                    .resolve(&root_scene.tooltip_triggers, theme, text_engine)
                    .filter(|_| !tree.has_modal_composition_for(root) || tooltip_render.owner().is_some()),
                tooltip_owner: tooltip_render.owner(),
            };
            let transients_unchanged = retained_cache.transient_state.as_ref() == Some(&transient_state);
            #[cfg(feature = "inspector")]
            let transients_unchanged = transients_unchanged && {
                // SPEC-HAL-426 INV-426-PANEL allows clean reuse when inspector output is stable.
                let panel = root_scene
                    .window_popups
                    .is_empty()
                    .then(|| crate::core::inspector::snapshot_panel(tree, root, scale_factor, interpolated_rects))
                    .flatten();
                retained_cache.inspector_panel.as_deref() == panel.as_ref()
            };

            if transients_unchanged {
                tooltip_triggers.extend(root_scene.tooltip_triggers.iter().cloned());
                return RetainedPaintOutcome {
                    scene:               None,
                    overlay_hit_regions: root_scene.overlay_hit_regions.clone(),
                    visual_changed:      false,
                };
            }
        }
    }

    // Build through the existing retained environment and return owned results
    // before mutating this tree's dirty flags.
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
            cache: retained_cache,
            cleaned_nodes: Vec::new(),
            recomposed_fragments: 0,
        };

        let root_scene = environment.build_fragment(root).unwrap_or_default();
        assert!(root_scene.main_affordances.is_empty(), "INV-359-MAIN-AFFORDANCE-ONCE: unconsumed export at scene root");
        (root_scene, environment.cleaned_nodes, environment.recomposed_fragments)
    };

    // Clear only nodes recorded as cleaned during the actual recomposition.
    for node_id in cleaned_nodes {
        if let Some(node) = tree.node_mut(node_id) {
            node.dirty_paint = false;
            node.dirty_composition = false;
            node.dirty_flags = WidgetDirty::Unchanged;
        }
    }

    // Compose presentation before resolving current tooltip and transient output.
    let root_scene = match presentation.as_deref_mut() {
        Some(runtime) => {
            runtime.compose(tree, retained_cache, root, &root_scene, text_engine, scale_factor, presentation_target, interpolated_rects, appearance)
        }
        None => root_scene,
    };

    tooltip_triggers.extend(root_scene.tooltip_triggers.iter().cloned());
    let tooltip_owner = tooltip_render.owner();
    let tooltip_render = tooltip_render
        .resolve(tooltip_triggers, theme, text_engine)
        .filter(|_| !tree.has_modal_composition_for(root) || tooltip_owner.is_some());

    let transient_state = RetainedTransientState {
        drag: drag_state,
        tooltip: tooltip_render.clone(),
        tooltip_owner,
    };

    let transient_changed = retained_cache.transient_state.as_ref() != Some(&transient_state);
    retained_cache.transient_state = Some(transient_state);

    // Match popup hit order to window contributions before appending root transients.
    let mut overlay_hit_regions = root_scene.overlay_hit_regions;
    order_window_popup_hits(tree, &root_scene.window_popups, &mut overlay_hit_regions);

    let mut scene_builder = recycled_scene
        .take()
        .map_or_else(|| SceneBuilder::with_scale_factor(scale_factor), |storage| SceneBuilder::with_recycled_storage(scale_factor, storage));
    scene_builder.set_clear_color(theme.colors.surfaces.base0.into());
    scene_builder.push_retained_fragment(root_scene.composed);
    append_window_popups(&mut scene_builder, tree, &root_scene.window_popups);
    #[cfg(debug_assertions)]
    scene_builder.extend_retained_key_widget_map(&root_scene.key_widget_map);

    // Drag and tooltip fragments retain their existing owner and modal-band checks.
    for transient in active_drag
        .map(RootTransient::Drag)
        .into_iter()
        .chain(tooltip_render.as_ref().map(|tooltip| RootTransient::Tooltip(tooltip, tooltip_owner)))
    {
        append_root_transient(
            &mut scene_builder,
            tree,
            root,
            theme,
            text_engine,
            icon_registry,
            frame_time_ms,
            timeline,
            interpolated_rects,
            scale_factor,
            focused_widget,
            keyboard_mode,
            &mut overlay_hit_regions,
            tooltip_triggers,
            transient,
        );
    }

    // Inspector output joins the same transient-change decision after fresh local paint.
    #[cfg(feature = "inspector")]
    let transient_changed = {
        // Fresh local paint can complete the visible facts after the clean-frame check.
        let panel = root_scene
            .window_popups
            .is_empty()
            .then(|| crate::core::inspector::snapshot_panel(tree, root, scale_factor, interpolated_rects))
            .flatten();
        let changed = retained_cache.inspector_panel.as_deref() != panel.as_ref();

        if changed {
            retained_cache.inspector_panel = panel.map(Box::new);
        }

        if let Some(panel) = retained_cache.inspector_panel.as_deref() {
            crate::core::inspector::paint_panel(&mut scene_builder, text_engine, theme, panel);
        }
        transient_changed || changed
    };

    RetainedPaintOutcome {
        scene: Some(scene_builder.build()),
        overlay_hit_regions,
        visual_changed: recomposed_fragments > 0 || transient_changed,
    }
}

// Fresh traversal keeps its current PaintContext; only the engine redirects
// the existing SceneBuilder while capturing a declared passive Close subtree.
mod document_tab_paint {
    use crate::{
        core::{
            math::{Point, RectF},
            paint::*,
            scene::SceneBuilder,
            scene_identity::SceneNodeKey,
            text_engine::GlyphRun,
        },
        renderer::path::{FillRule, PathFillError},
    };
    use std::{cell::RefCell, sync::Arc};

    pub(super) struct CurrentSceneSink<'a, 'b>(pub(super) &'a RefCell<&'b mut SceneBuilder>);

    impl PaintSink for CurrentSceneSink<'_, '_> {
        fn push_frosted_glass(
            &mut self,
            _rect: RectF,
            _corners: RoundedCorners,
            _appearance: &FrostedGlassAppearance,
            _z_index: ZIndex,
            _key: Option<SceneNodeKey>,
        ) -> Result<(), FrostedGlassError> {
            PaintSink::push_frosted_glass(&mut **self.0.borrow_mut(), _rect, _corners, _appearance, _z_index, _key)
        }

        fn push_analytic_surface(
            &mut self,
            _rect: RectF,
            _corners: RoundedCorners,
            _material: &SurfaceAnalytic,
            _z_index: ZIndex,
            _key: Option<SceneNodeKey>,
        ) -> Result<(), AnalyticSurfaceError> {
            PaintSink::push_analytic_surface(&mut **self.0.borrow_mut(), _rect, _corners, _material, _z_index, _key)
        }

        fn push_local_ambient_glow(
            &mut self,
            _rect: RectF,
            _appearance: LocalAmbientGlowAppearance,
            _z_index: ZIndex,
            _key: Option<SceneNodeKey>,
        ) -> Result<(), LocalAmbientGlowError> {
            PaintSink::push_local_ambient_glow(&mut **self.0.borrow_mut(), _rect, _appearance, _z_index, _key)
        }

        fn begin_control_subtree_member(&mut self, _member: ControlSubtreeMember) {
            PaintSink::begin_control_subtree_member(&mut **self.0.borrow_mut(), _member)
        }

        fn end_control_subtree_member(&mut self) {
            PaintSink::end_control_subtree_member(&mut **self.0.borrow_mut())
        }

        fn scale_factor(&self) -> f32 {
            PaintSink::scale_factor(&**self.0.borrow())
        }

        fn begin_clip(&mut self, rect: RectF, rounded: Option<RoundedCorners>) {
            PaintSink::begin_clip(&mut **self.0.borrow_mut(), rect, rounded)
        }

        fn end_clip(&mut self) {
            PaintSink::end_clip(&mut **self.0.borrow_mut())
        }

        fn begin_scroll(&mut self, offset: (f32, f32)) {
            PaintSink::begin_scroll(&mut **self.0.borrow_mut(), offset)
        }

        fn end_scroll(&mut self) {
            PaintSink::end_scroll(&mut **self.0.borrow_mut())
        }

        fn push_rect(&mut self, rect: RectF, color: Color, z_index: ZIndex, key: Option<SceneNodeKey>) {
            PaintSink::push_rect(&mut **self.0.borrow_mut(), rect, color, z_index, key)
        }

        fn push_surface_fill(&mut self, rect: RectF, fill: &SurfaceFill, z_index: ZIndex, key: Option<SceneNodeKey>) {
            PaintSink::push_surface_fill(&mut **self.0.borrow_mut(), rect, fill, z_index, key)
        }

        fn push_border_rect(&mut self, rect: RectF, color: Color, border_width: f32, z_index: ZIndex, key: Option<SceneNodeKey>) {
            PaintSink::push_border_rect(&mut **self.0.borrow_mut(), rect, color, border_width, z_index, key)
        }

        fn push_rounded_rect(&mut self, rect: RectF, color: Color, corners: RoundedCorners, z_index: ZIndex, key: Option<SceneNodeKey>) {
            PaintSink::push_rounded_rect(&mut **self.0.borrow_mut(), rect, color, corners, z_index, key)
        }

        fn push_border_rounded_rect(
            &mut self,
            rect: RectF,
            color: Color,
            border_width: f32,
            corners: RoundedCorners,
            z_index: ZIndex,
            key: Option<SceneNodeKey>,
        ) {
            PaintSink::push_border_rounded_rect(&mut **self.0.borrow_mut(), rect, color, border_width, corners, z_index, key)
        }

        fn push_shadow(
            &mut self,
            shape_rect: RectF,
            shape_radius: f32,
            mode: ShadowMode,
            offset: (f32, f32),
            spread: f32,
            blur_radius: f32,
            color: Color,
            z_index: ZIndex,
            key: Option<SceneNodeKey>,
        ) {
            PaintSink::push_shadow(&mut **self.0.borrow_mut(), shape_rect, shape_radius, mode, offset, spread, blur_radius, color, z_index, key)
        }

        fn push_gradient_rect(&mut self, rect: RectF, radius: f32, gradient: &GradientDef, z_index: ZIndex, key: Option<SceneNodeKey>) {
            PaintSink::push_gradient_rect(&mut **self.0.borrow_mut(), rect, radius, gradient, z_index, key)
        }

        fn push_color_picker_sv(&mut self, rect: RectF, hue: f32, radius: f32, z_index: ZIndex, key: Option<SceneNodeKey>) {
            PaintSink::push_color_picker_sv(&mut **self.0.borrow_mut(), rect, hue, radius, z_index, key)
        }

        fn push_radial_gauge(
            &mut self,
            rect: RectF,
            fill: f32,
            thickness: f32,
            track_color: Color,
            fill_color: Color,
            fill_color_negative: Color,
            start_angle: f32,
            sweep_angle: f32,
            origin_fill: f32,
            mode: u32,
            fill_style: u32,
            zone_count: u32,
            zones: [(f32, f32, [f32; 4]); 4],
            major_divisions: u32,
            minor_per_major: u32,
            tick_length_major: f32,
            tick_length_minor: f32,
            tick_color: [f32; 4],
            z_index: ZIndex,
            key: Option<SceneNodeKey>,
        ) {
            PaintSink::push_radial_gauge(
                &mut **self.0.borrow_mut(),
                rect,
                fill,
                thickness,
                track_color,
                fill_color,
                fill_color_negative,
                start_angle,
                sweep_angle,
                origin_fill,
                mode,
                fill_style,
                zone_count,
                zones,
                major_divisions,
                minor_per_major,
                tick_length_major,
                tick_length_minor,
                tick_color,
                z_index,
                key,
            )
        }

        fn push_circle(&mut self, center: crate::core::math::Point, radius: f32, color: Color, z_index: ZIndex, key: Option<SceneNodeKey>) {
            PaintSink::push_circle(&mut **self.0.borrow_mut(), center, radius, color, z_index, key)
        }

        fn push_ellipse(
            &mut self,
            center: crate::core::math::Point,
            radii: crate::core::math::Point,
            color: Color,
            z_index: ZIndex,
            key: Option<SceneNodeKey>,
        ) {
            PaintSink::push_ellipse(&mut **self.0.borrow_mut(), center, radii, color, z_index, key)
        }

        fn push_path(&mut self, path: crate::renderer::path::Path, color: Color, z_index: ZIndex, key: Option<SceneNodeKey>) {
            PaintSink::push_path(&mut **self.0.borrow_mut(), path, color, z_index, key)
        }

        fn push_path_with_fill_rule(
            &mut self,
            path: crate::renderer::path::Path,
            rule: FillRule,
            color: Color,
            z_index: ZIndex,
            key: Option<SceneNodeKey>,
        ) -> Result<(), PathFillError> {
            PaintSink::push_path_with_fill_rule(&mut **self.0.borrow_mut(), path, rule, color, z_index, key)
        }

        fn push_stroked_path(
            &mut self,
            _path: crate::renderer::path::Path,
            _stroke: crate::renderer::path::StrokeParams,
            _color: Color,
            _z_index: ZIndex,
            _key: Option<SceneNodeKey>,
        ) {
            PaintSink::push_stroked_path(&mut **self.0.borrow_mut(), _path, _stroke, _color, _z_index, _key)
        }

        fn push_gradient_stroked_path(
            &mut self,
            _path: crate::renderer::path::Path,
            _stroke: crate::renderer::path::StrokeParams,
            _gradient: PathGradient,
            _z_index: ZIndex,
            _key: Option<SceneNodeKey>,
        ) -> Result<(), PathGradientError> {
            PaintSink::push_gradient_stroked_path(&mut **self.0.borrow_mut(), _path, _stroke, _gradient, _z_index, _key)
        }

        fn push_icon(&mut self, definition: &crate::core::icon::IconDefinition, x: f32, y: f32, size: f32, color: Color, z_index: ZIndex) {
            PaintSink::push_icon(&mut **self.0.borrow_mut(), definition, x, y, size, color, z_index)
        }

        fn push_rect_mesh(&mut self, rects: &[RectF], color: Color, z_index: ZIndex) {
            PaintSink::push_rect_mesh(&mut **self.0.borrow_mut(), rects, color, z_index)
        }

        fn push_text_with_backgrounds(
            &mut self,
            run: &GlyphRun,
            x: f32,
            y: f32,
            color: Color,
            backgrounds: Vec<TextBackgroundSpan>,
            z_index: ZIndex,
            key: Option<SceneNodeKey>,
        ) {
            PaintSink::push_text_with_backgrounds(&mut **self.0.borrow_mut(), run, x, y, color, backgrounds, z_index, key)
        }

        fn push_image(&mut self, rect: RectF, texture_id: u64, uv_rect: RectF, tint: Color, z_index: ZIndex, key: Option<SceneNodeKey>) {
            PaintSink::push_image(&mut **self.0.borrow_mut(), rect, texture_id, uv_rect, tint, z_index, key)
        }

        fn push_admitted_image(
            &mut self,
            _rect: RectF,
            _binding: &crate::renderer::image_binding::ImageBinding,
            _uv_rect: RectF,
            _tint: Color,
            _z_index: ZIndex,
            _key: Option<SceneNodeKey>,
        ) {
            PaintSink::push_admitted_image(&mut **self.0.borrow_mut(), _rect, _binding, _uv_rect, _tint, _z_index, _key)
        }

        fn push_admitted_surface_fill(
            &mut self,
            rect: RectF,
            fill: &SurfaceFill<crate::renderer::image_binding::ImageBinding>,
            z_index: ZIndex,
            key: Option<SceneNodeKey>,
        ) {
            PaintSink::push_admitted_surface_fill(&mut **self.0.borrow_mut(), rect, fill, z_index, key)
        }

        fn push_target_bound_image(
            &mut self,
            _rect: RectF,
            _presentation_id: crate::renderer::CustomRenderPresentationId,
            _uv_rect: RectF,
            _tint: Color,
            _z_index: ZIndex,
            _key: Option<SceneNodeKey>,
        ) {
            PaintSink::push_target_bound_image(&mut **self.0.borrow_mut(), _rect, _presentation_id, _uv_rect, _tint, _z_index, _key)
        }

        fn push_line(
            &mut self,
            a: crate::core::math::Point,
            b: crate::core::math::Point,
            width: f32,
            color: Color,
            z_index: ZIndex,
            key: Option<SceneNodeKey>,
        ) {
            PaintSink::push_line(&mut **self.0.borrow_mut(), a, b, width, color, z_index, key)
        }

        fn push_polyline(&mut self, points: Vec<crate::core::math::Point>, width: f32, color: Color, z_index: ZIndex, key: Option<SceneNodeKey>) {
            PaintSink::push_polyline(&mut **self.0.borrow_mut(), points, width, color, z_index, key)
        }

        fn push_luminous_contour(
            &mut self,
            points: Arc<[Point]>,
            core_width: f32,
            color: Color,
            appearance: LuminousContourAppearance,
            fronts: LuminousContourFronts,
            z_index: ZIndex,
            key: Option<SceneNodeKey>,
        ) -> Result<(), LuminousContourError> {
            PaintSink::push_luminous_contour(&mut **self.0.borrow_mut(), points, core_width, color, appearance, fronts, z_index, key)
        }

        fn set_current_painting_widget(&mut self, widget_id: u64) {
            PaintSink::set_current_painting_widget(&mut **self.0.borrow_mut(), widget_id)
        }

        fn clear_current_painting_widget(&mut self) {
            PaintSink::clear_current_painting_widget(&mut **self.0.borrow_mut())
        }

        #[cfg(debug_assertions)]
        fn push_text_probe(&mut self, position: (f32, f32), text: &str, font_size: f32, color: Color, z_index: ZIndex, key: Option<SceneNodeKey>) {
            PaintSink::push_text_probe(&mut **self.0.borrow_mut(), position, text, font_size, color, z_index, key)
        }
    }
}

fn paint_node(node_id: NodeId, cx: &mut PaintContext, ancestor_dirty: bool, output: &std::cell::RefCell<&mut SceneBuilder>) {
    // Get node
    let node = match cx.tree.node(node_id) {
        Some(n) => n,
        None => return,
    };

    if cx.tree.is_collapsed_split_child(node_id) || !cx.tree.composite_presentation_visible(node_id) {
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
    let abs_rect = cx.tree.get_absolute_paint_rect(node_id).unwrap_or(RectF::zero());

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
        let rounded = if bounds.is_some() { node.widget.clip_bounds_rounded() } else { None };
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

    // This child boundary precedes this owner's ScrollNode.
    if let Some(source) = spec088_clip {
        cx.scene.begin_clip(source, None);
    }

    // SPEC Section 5: Paint traversal applies clipping, not widgets
    // If widget needs clipping, wrap children in a clip node
    if let Some(clip_rect) = clip_bounds {
        // Convert relative clip bounds to absolute coordinates
        let abs_clip = RectF::new(abs_rect.x + clip_rect.x, abs_rect.y + clip_rect.y, clip_rect.width, clip_rect.height);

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
            cx.scene
                .push_rect(RectF::new(abs_clip.x, abs_clip.y, abs_clip.width, bw), outline_color, 100, cx.scene_key);
            // Bottom edge
            cx.scene
                .push_rect(RectF::new(abs_clip.x, abs_clip.y + abs_clip.height - bw, abs_clip.width, bw), outline_color, 100, cx.scene_key);
            // Left edge
            cx.scene
                .push_rect(RectF::new(abs_clip.x, abs_clip.y, bw, abs_clip.height), outline_color, 100, cx.scene_key);
            // Right edge
            cx.scene
                .push_rect(RectF::new(abs_clip.x + abs_clip.width - bw, abs_clip.y, bw, abs_clip.height), outline_color, 100, cx.scene_key);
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

        // HAL110: this outer prefix leaves every explicit child declaration intact.
        let content_member = cx.tree.scroll_area_content_member(node_id, child_id);
        if let Some(member) = content_member {
            cx.scene.begin_control_subtree_member(member);
        }

        // Capture the closing tab through the same sink in a temporary scene.
        if let Some((translation, lifted)) = cx.tree.document_tab_close_pose(child_id) {
            let enclosing = std::mem::replace(&mut **output.borrow_mut(), SceneBuilder::with_scale_factor(cx.scale_factor));
            paint_node(child_id, cx, subtree_dirty, output);

            // Restore the enclosing builder before publishing the captured fragment.
            let current = std::mem::replace(&mut **output.borrow_mut(), enclosing).build();
            #[cfg(debug_assertions)]
            output.borrow_mut().extend_retained_key_widget_map(current.key_widget_map());
            output.borrow_mut().push_document_tab_fragment(current.root.into(), member, translation, lifted);
        } else {
            if let Some(member) = member {
                cx.scene.begin_control_subtree_member(member);
            }
            paint_node(child_id, cx, subtree_dirty, output);
            if member.is_some() {
                cx.scene.end_control_subtree_member();
            }
        }

        if content_member.is_some() {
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
        let member = cx.tree.compact_split_affordance_member(node_id);
        if let Some(member) = member {
            cx.scene.begin_control_subtree_member(member);
            cx.set_current_node(node_id);
        }
        node.widget.paint_overlay(cx, abs_rect, tree_widget_id);
        if member.is_some() {
            cx.scene.end_control_subtree_member();
        }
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
    /// Create UI-thread configuration from its initial rendering inputs.
    ///
    /// Uses the default [`UiInteractionPolicy`](crate::core::event::UiInteractionPolicy),
    /// no initial screen builder, and an initial scale factor of `1.0`.
    /// Pass the configuration to [`spawn_ui_thread`] or
    /// [`spawn_ui_thread_with_cursor_output`] to start the UI loop.
    pub fn new(theme: Theme, text_engine: Box<dyn TextEngine + Send>, initial_constraints: Constraints) -> Self {
        Self {
            ui_interaction_policy: Default::default(),
            theme,
            text_engine,
            initial_constraints,
            initial_screen: None,
            initial_scale_factor: 1.0,
        }
    }

    /// Select the interaction policy installed when the UI loop starts.
    ///
    /// The policy initializes the loop's interaction domains before its first
    /// input processing and paint. This builder only changes the configuration.
    pub fn with_ui_interaction_policy(mut self, policy: crate::core::event::UiInteractionPolicy) -> Self {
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
    let root = widget_tree.root();
    if let Some(root) = root {
        apply_deferred_focus_requests_in_root(widget_tree, event_router, domain_state, text_engine, root);
    }
}

fn apply_deferred_focus_requests_in_root(
    widget_tree: &mut WidgetTree,
    event_router: &mut EventRouter,
    domain_state: &mut crate::core::event::InteractionDomainState,
    text_engine: &mut dyn TextEngine,
    root: NodeId,
) {
    // A retired menu can leave layout without an input event. Settle only that
    // explicit request through the ordinary interaction owner before new focus.
    if domain_state.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture
        && let Some(node) = domain_state.focus_manager.focused().and_then(|owner| widget_tree.find_node_by_widget_id(owner))
        && widget_tree.is_descendant_or_same(node, root)
        && widget_tree
            .node(node)
            .is_some_and(|node| crate::widgets::menu_surface::take_capture_retirement(node.widget.as_ref()))
    {
        event_router.handle_engine_action(widget_tree, crate::runtime::actions::ActionId::RELEASE_CAPTURE, Some(root), domain_state, text_engine, None);
    }

    for focus_node in widget_tree.take_deferred_focus_requests_in_root(root) {
        let Some(widget_id) = widget_tree.widget_id_for_node(focus_node) else {
            continue;
        };

        event_router.request_focus_with_text_engine(widget_tree, widget_id, domain_state, Some(&mut *text_engine));

        // Check Capture eligibility after submitting the focus request.
        let is_capture_eligible = widget_tree.node(focus_node).is_some_and(|node| node.widget.capture_eligible());
        if is_capture_eligible {
            event_router.enter_capture_with_text_engine(widget_tree, widget_id, focus_node, domain_state, Some(&mut *text_engine));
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

            // Cancel pointer work before interrupting keyboard Capture.
            event_router.cancel_all_pointer_sessions_with_tree(widget_tree, crate::core::event::CancellationReason::SystemCancel, state);
            event_router.clear_hover(widget_tree, state);

            // Interrupt physical keyboard Capture before its fallback leave.
            if state.keyboard_mode == crate::core::event::KeyboardAuthorityMode::Capture {
                event_router.interrupt_physical_keyboard_capture(
                    widget_tree,
                    state,
                    crate::core::event::KeyboardCaptureInterruption {
                        reason: crate::core::event::KeyboardCaptureInterruptionReason::FocusLost,
                        key:    None,
                    },
                    text_engine,
                );
            }

            // Complete Capture leave if interruption kept the keyboard mode active.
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

    crate::core::widget_availability::observe_keyboard_boundary(widget_tree, domain_state, event, false);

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
                    event_router.handle_structural_capture_escape(widget_tree, Some(active_root), domain_state, text_engine, animation)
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
                let action_id = if *key_code == crate::core::event::KeyCode::Tab && !modifiers.ctrl && !modifiers.alt && !modifiers.meta {
                    Some(if modifiers.shift {
                        crate::runtime::actions::ActionId::FOCUS_PREV
                    } else {
                        crate::runtime::actions::ActionId::FOCUS_NEXT
                    })
                } else {
                    binding_registry.lookup_key(*key_code, *physical_key, *modifiers)
                };

                // Leave these keyboard actions unconsumed under pointer-driven policy.
                if domain_state.ui_interaction_policy() == crate::core::event::UiInteractionPolicy::PointerDriven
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
                    // INV-425B-K2: a held key cannot arm a focus successor in
                    // the shared ordinary discrete activation role.
                    Some(id)
                        if *repeat
                            && matches!(id, crate::runtime::actions::ActionId::ACTIVATE | crate::runtime::actions::ActionId::ENTER_WIDGET)
                            && domain_state
                                .focus_manager
                                .focused()
                                .and_then(|owner| widget_tree.find_node_by_widget_id(owner))
                                .and_then(|node| widget_tree.node(node))
                                .is_some_and(|node| node.widget.discrete_activation_state().is_some()) =>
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

                        // Capture activation provenance before the action can change focus.
                        let activating = !*repeat && matches!(id, ActionId::ACTIVATE | ActionId::ENTER_WIDGET);
                        let activation_mount = if activating { domain_state.focus_manager.focused_mount(widget_tree) } else { None };
                        let activation_key = if activating { event.key_event() } else { None };

                        let handled = event_router.handle_engine_action_with_key(
                            widget_tree,
                            id,
                            Some(active_root),
                            domain_state,
                            text_engine,
                            animation,
                            activation_key.as_ref(),
                        );

                        // Tab navigation uses the resulting focus; activation uses its original mount.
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

// Retire relative capture when an overlay takes over outside its owner's input scope.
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

    // SPEC-HAL-128 INV-PC7 retires relative capture outside the overlay input scope.
    if !owner_in_modal {
        event_router.cancel_active_relative_with_tree(tree, domain_state, RelativePointerCancellationReason::CaptureLost, None);
    }
}

mod ui_loop;
pub use self::ui_loop::run_ui_loop;
use self::ui_loop::run_ui_loop_with_cursor_output;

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

/// Deferred screen-stack and modal-stack requests handled by [`AppRoot`].
///
/// [`AppContext::queue_nav`] targets the legacy primary composition; bound
/// [`ScreenContext`] helpers retain their originating attachment for local settlement.
/// Constructing a command does not execute navigation inline.
/// With Web route navigation installed, AppRoot refuses the screen-stack variants;
/// route screens must submit typed navigation intents instead.
pub enum NavCommand {
    /// Request a push of the supplied screen onto the owning screen stack.
    PushScreen(Box<dyn Screen>),

    /// Request a pop of the current screen from the owning screen stack.
    PopScreen,

    /// Request replacement of the current screen with the supplied screen.
    ReplaceScreen(Box<dyn Screen>),

    /// Request clearing the owning screen stack.
    ClearScreens,

    /// Request opening the supplied screen on the owning modal stack.
    OpenModal(Box<dyn Screen>),

    /// Request closure of the current modal.
    CloseModal,

    /// Request closure of every modal on the owning modal stack.
    CloseAllModals,
}

/// Deferred native child-window request queued by [`AppContext::request_child_window`].
///
/// Receiving or constructing this descriptor does not create an OS window.
/// The native runtime consumes it through [`AppContext::take_child_window_requests`].
#[derive(Debug, Clone)]
pub struct ChildWindowRequest {
    /// Allocated runtime ID carried by this request.
    pub id: WindowId,

    /// Requested parent window identity.
    pub parent: WindowId,

    /// Requested native window title.
    pub title: String,

    /// Requested raw width forwarded to the native runtime.
    pub width: u32,

    /// Requested raw height forwarded to the native runtime.
    pub height: u32,

    /// Initial value carried by this request.
    pub initial_value: String,
}

/// Current state supplied to [`Screen::paint_child_window_scene`].
///
/// This describes a legacy scene-only child window without a separate widget tree.
/// Use [`ScreenContext::open_window`] for a retained screen in its own native window.
#[derive(Debug, Clone)]
pub struct ChildWindowSceneState {
    /// Runtime identity of the child window being painted.
    pub window_id: WindowId,

    /// Runtime identity of this child window's parent.
    pub parent_window_id: WindowId,

    /// Current title associated with the child window.
    pub title: String,

    /// Current child-scene bounds supplied to the paint callback.
    pub bounds: RectF,

    /// Current child-window edit buffer, available to the paint callback.
    pub edit_buffer: String,

    /// Action currently hovered in this child window, if any.
    pub hovered_action: Option<ChildWindowAction>,

    /// Action currently armed in this child window, if any.
    pub armed_action: Option<ChildWindowAction>,
}

/// Hit-region action in a legacy scene-only child window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChildWindowAction {
    /// Confirmation action selected by a child-window hit region.
    Confirm,

    /// Cancellation action selected by a child-window hit region.
    Cancel,
}

/// A child-window scene rectangle associated with one [`ChildWindowAction`].
#[derive(Debug, Clone, Copy)]
pub struct ChildWindowActionRegion {
    /// Action reported when this region is activated.
    pub action: ChildWindowAction,

    /// Scene-space rectangle used for child-window hit testing.
    pub rect: RectF,
}

/// Borrowed paint inputs and candidate outputs for [`Screen::paint_child_window_scene`].
///
/// The scene and action regions are accepted together only when the callback
/// returns `true`; a `false` return discards both candidate outputs.
/// Text-engine caches and other callback effects are not rolled back.
pub struct ChildWindowPaintContext<'a> {
    /// Theme borrowed for this child-window scene.
    pub theme: &'a Theme,

    /// Text engine borrowed for this callback; cache effects are retained.
    pub text_engine: &'a mut dyn TextEngine,

    /// Candidate scene primitives produced by this invocation.
    pub scene: &'a mut dyn crate::core::paint::PaintSink,

    /// Candidate hit regions accepted or discarded with the scene.
    pub action_regions: &'a mut Vec<ChildWindowActionRegion>,
}

/// A cloneable, send-only notification handle for one canonical native App loop.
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
    proxy: Arc<crate::platform::window::AppWakeProxy>,
}

/// Failure to enqueue a native App wake notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum UiWakeError {
    /// The native event loop no longer accepts wake notifications.
    #[error("the native UI event loop is closed")]
    EventLoopClosed,
}

impl UiWakeHandle {
    /// Queues a wake notification on this App's native event loop.
    ///
    /// `Ok(())` reports enqueueing, without certifying a frame, completion installation
    /// or presentation. Publish completion state first and revalidate source/mount
    /// eligibility when consuming it on UI. Hidden-window retention and redraw remain
    /// with the native runtime.
    ///
    /// # Errors
    ///
    /// Returns [`UiWakeError::EventLoopClosed`] when the native loop no longer accepts
    /// the notification.
    pub fn wake(&self) -> Result<(), UiWakeError> {
        self.proxy.send_event(()).map_err(|_| UiWakeError::EventLoopClosed)
    }
}

/// A light/dark appearance fact observed from the primary platform window.
///
/// This selects between application-authored themes only when System following is
/// enabled; it is not itself a complete [`Theme`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemColorScheme {
    /// The platform reports its light appearance.
    Light,

    /// The platform reports its dark appearance.
    Dark,
}

impl From<winit::window::Theme> for SystemColorScheme {
    /// Converts the platform's light/dark enum without selecting or publishing a theme.
    fn from(theme: winit::window::Theme) -> Self {
        match theme {
            winit::window::Theme::Light => Self::Light,
            winit::window::Theme::Dark => Self::Dark,
        }
    }
}

/// Application-local services, selected theme and deferred runtime requests.
///
/// Unqualified navigation and Screen invalidation on this context target the
/// legacy primary composition. Bound [`ScreenContext`] helpers retain their
/// originating attachment for local navigation and rebuild requests. Other services
/// keep their existing application/runtime owners. Manually constructing a context
/// creates neither an App loop nor a native wake sender. Screens retain their
/// ordinary model owners. Use [`Self::set_theme`] or [`Self::follow_system_theme`]
/// for live theme requests; writing the public theme field alone does not set the
/// publication flag.
pub struct AppContext {
    /// The selected complete theme. Use [`Self::set_theme`] for live publication;
    /// direct field assignment does not set the pending-theme flag.
    pub theme:                   Theme,
    observed_color_scheme:       Option<SystemColorScheme>,
    system_themes:               Option<(Theme, Theme)>,
    developer_shortcuts_enabled: bool,
    ui_waker:                    Option<UiWakeHandle>,
    pub(crate) local_commands:   Rc<local_commands::CommandRegistry>,
    ui_scale:                    UiScaleState,
    ui_scale_runtime:            bool,
    // Deferred commands drained at the existing AppRoot navigation boundary.
    nav_queue:                   Vec<NavCommand>,
    #[cfg(target_arch = "wasm32")]
    web_navigation:              Option<web_navigation::WebNavigationBinding>,

    /// Application action definitions used by the existing action-resolution path.
    /// A raw action ID does not substitute for context-qualified activation.
    pub registry:                         ActionRegistry,
    semantic_actions:                     SemanticActions,
    pub(crate) action_palette_projection: Vec<crate::runtime::actions::ActionProjection>,

    /// Application-local signal values used by the existing targeted invalidation path.
    pub signals: SignalStore,

    /// Main-loop-owned delivery bus for cross-window and domain signals.
    pub signal_bus: crate::core::signal_bus::SignalBus,

    /// Shared manager for ephemeral toasts; clones share this same `RefCell`.
    pub toast_manager: Rc<RefCell<ToastManager>>,

    /// Shared persistent notification log; clones share this same `RefCell`.
    pub notification_manager: Rc<RefCell<NotificationManager>>,
    // Application-owned menu state; replacement requires a fresh host install.
    menu_model:               Option<crate::model::menu_model::MenuModel>,
    menu_model_installed:     bool,

    /// Exit request flag - when true, App::run will exit the event loop.
    exit_requested: bool,

    /// Theme changed flag - when true, engine syncs theme and marks tree dirty.
    theme_changed: bool,

    /// Screen invalidation requested during handle_input/flush (deferred because entry is popped).
    screen_invalidate_requested: bool,

    /// Runtime child OS windows requested by screens. App::run owns creation.
    pending_child_windows: Vec<ChildWindowRequest>,

    /// Monotonic runtime window ID allocator. WindowId::PRIMARY remains 0.
    next_runtime_window_id:                   u64,
    window_views:                             window_views::WindowViews,
    // Installed GPU resources are separate from optional frame observation.
    gpu_resources:                            Option<crate::renderer::wgpu_renderer::GpuResources>,
    frame_realization_observer:               Option<AppFrameObserver>,
    // INV-354-G1-RESULT-OWNER: only the application owns link/result reservations.
    flat_viewport3d_transfers:                Option<Box<crate::three_d::transfer::FlatViewport3DTransfers>>,
    flat_viewport3d_transfer_admission_error: Option<crate::three_d::FlatViewport3DTransferError>,
}

impl Drop for AppContext {
    /// Shuts down this context's admitted flat-viewport transfer owner, if present.
    /// Final in-process shutdown ends its pending/result lifetime.
    fn drop(&mut self) {
        if let Some(owner) = self.flat_viewport3d_transfers.as_deref_mut() {
            owner.shutdown();
        }
    }
}

impl AppContext {
    /// Creates application-local services with the supplied theme and empty requests.
    ///
    /// Starts at [`UiScale::ONE`] without native scale admission, a wake sender, GPU
    /// resources, frame observation or flat-viewport transfer reservations. It does not
    /// start an event loop or mount a Screen.
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            observed_color_scheme: None,
            system_themes: None,
            developer_shortcuts_enabled: false,
            ui_waker: None,
            local_commands: local_commands::CommandRegistry::new(),
            ui_scale: UiScaleState::initial(UiScale::ONE),
            ui_scale_runtime: false,
            nav_queue: Vec::new(),
            #[cfg(target_arch = "wasm32")]
            web_navigation: None,
            registry: ActionRegistry::new(),
            semantic_actions: SemanticActions::new(),
            action_palette_projection: Vec::new(),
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
            window_views: window_views::WindowViews::new(),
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

    /// Clones the canonical native App's send-only wake handle, when attached.
    ///
    /// Manually constructed contexts and AppRoots return `None`; cloning a handle does
    /// not create another event loop or transfer UI mutation authority.
    pub fn ui_waker(&self) -> Option<UiWakeHandle> {
        self.ui_waker.clone()
    }

    /// Creates a manual context with an explicit finite flat-viewport transfer bound.
    ///
    /// The nonzero capacity reserves application-owned slots for pending publications
    /// and unconsumed results. Ordinary [`Self::new`] disables these reservations;
    /// canonical App startup uses [`AppConfig::with_flat_viewport3d_transfer_capacity`].
    /// This constructor does not start a native runtime.
    ///
    /// # Errors
    ///
    /// Returns the transfer owner's allocation/admission error if storage cannot be reserved.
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
    ) -> Result<&mut crate::three_d::transfer::FlatViewport3DTransfers, crate::three_d::FlatViewport3DTransferError> {
        if let Some(error) = &self.flat_viewport3d_transfer_admission_error {
            return Err(error.clone());
        }

        self.flat_viewport3d_transfers
            .as_deref_mut()
            .ok_or(crate::three_d::FlatViewport3DTransferError::Disabled)
    }

    /// Admits an explicit producer-to-flat-viewport relation in the supplied tree.
    ///
    /// Resolves the current concrete mounts, claims the target's exclusive request
    /// writer and reserves one application-owned link/result slot. Neither endpoint
    /// borrows its peer, and successful admission is not a request transfer or output.
    /// Call at the existing mutation-legal tree boundary.
    ///
    /// # Errors
    ///
    /// Returns a typed refusal when transfers are disabled, capacity/identity is
    /// exhausted, an endpoint is missing or incompatible, or target writer ownership
    /// conflicts.
    pub fn admit_flat_viewport3d_link(
        &mut self,
        tree: &mut WidgetTree,
        source: TreeWidgetId,
        target: TreeWidgetId,
    ) -> Result<crate::three_d::FlatViewport3DLinkId, crate::three_d::FlatViewport3DTransferError> {
        self.flat_viewport3d_transfer_owner()?.admit(tree, source, target)
    }

    /// Retires the exact admitted link without erasing its unconsumed terminal result.
    ///
    /// Pending work settles with the retirement cause. A retired result keeps its
    /// reservation until consumed; a successor mount needs a new admission.
    ///
    /// # Errors
    ///
    /// Returns the existing disabled, foreign, unknown, stale or already-retired link
    /// refusal when the supplied identity cannot be retired.
    pub fn retire_flat_viewport3d_link(&mut self, link: &crate::three_d::FlatViewport3DLinkId) -> Result<(), crate::three_d::FlatViewport3DTransferError> {
        self.flat_viewport3d_transfer_owner()?.retire(link)
    }

    /// Clones the current mechanical result for this exact link without consuming it.
    ///
    /// Returns `None` when no candidate/result exists. Pending work is reported as
    /// `AcceptedForCutoff`, not transfer success. Terminal results survive endpoint and
    /// Screen removal until consumed. Prepared renderer status remains a separate
    /// historical observation through ordinary scoped tree access.
    ///
    /// # Errors
    ///
    /// Returns the existing transfer-owner or link-identity refusal.
    pub fn flat_viewport3d_link_result(
        &mut self,
        link: &crate::three_d::FlatViewport3DLinkId,
    ) -> Result<Option<crate::three_d::FlatViewport3DLinkResult>, crate::three_d::FlatViewport3DTransferError> {
        self.flat_viewport3d_transfer_owner()?.result(link)
    }

    /// Consumes this link's terminal result, freeing its result slot for lawful reuse.
    ///
    /// A live link can then accept another candidate; a retired reservation can be
    /// released. Returns `None` when no terminal result exists and does not consume an
    /// `AcceptedForCutoff` candidate.
    ///
    /// # Errors
    ///
    /// Returns the existing transfer-owner or link-identity refusal.
    pub fn take_flat_viewport3d_link_result(
        &mut self,
        link: &crate::three_d::FlatViewport3DLinkId,
    ) -> Result<Option<crate::three_d::FlatViewport3DLinkResult>, crate::three_d::FlatViewport3DTransferError> {
        self.flat_viewport3d_transfer_owner()?.take_result(link)
    }

    /// Borrows the configured latest-attempt observer, or returns `None` when disabled.
    ///
    /// Enable it through [`AppConfig::with_frame_realization_observer`]. Reading it
    /// does not request a frame or certify current resource/display validity.
    pub fn frame_realization_observer(&self) -> Option<&AppFrameObserver> {
        self.frame_realization_observer.as_ref()
    }

    /// Queues an App-local logical scale request for the post-input runtime checkpoint.
    ///
    /// A queued receipt does not apply the scale inline or certify target output.
    /// Without a pending request, an equal value is an unchanged no-op. Canonical
    /// `App::run` owns non-default admission; manual contexts and dedicated UI loops
    /// reject non-default requests.
    ///
    /// # Errors
    ///
    /// Returns [`UiScaleRejection::UnsupportedRuntime`] without runtime support, or the
    /// existing pending-request/identity refusal. Deferred target-metrics rejection is
    /// reported on [`Self::ui_scale_status`].
    pub fn request_ui_scale(&mut self, scale: UiScale) -> Result<UiScaleReceipt, UiScaleRejection> {
        if !self.ui_scale_runtime && scale != UiScale::ONE {
            return Err(UiScaleRejection::UnsupportedRuntime);
        }

        self.ui_scale.request(scale)
    }

    /// Copies the latest request/outcome, admitted scale and optional target readback.
    ///
    /// `None` omits target lookup. An unknown surface returns explicit unavailable
    /// status. Effective metrics, submission and physical presentation are distinct;
    /// `Submitted` does not promise GPU completion or synchronized scanout.
    pub fn ui_scale_status(&self, surface: Option<SurfaceId>) -> UiScaleStatus {
        self.ui_scale.status(surface)
    }

    /// Selects an explicit complete theme and leaves System following.
    ///
    /// Sets the pending-theme flag and attempts an attached native wake. The ordinary
    /// pre-layout publication boundary compares the final value with the published
    /// theme and invalidates actual changes while retaining mounts. Wake failure is
    /// not returned by this setter.
    pub fn set_theme(&mut self, theme: Theme) {
        self.system_themes = None;
        self.theme = theme;
        self.theme_changed = true;

        if let Some(wake) = &self.ui_waker {
            let _ = wake.wake();
        }
    }

    /// Enables System following using the two supplied complete authored themes.
    ///
    /// Uses the latest primary-window appearance observation, or the current theme's
    /// light/dark class when no observation exists. Selects that slot, sets the pending
    /// flag and attempts an attached native wake. Publication remains deferred to the
    /// ordinary pre-layout boundary.
    pub fn follow_system_theme(&mut self, light: Theme, dark: Theme) {
        let scheme = self
            .observed_color_scheme
            .unwrap_or(if self.theme.is_dark() { SystemColorScheme::Dark } else { SystemColorScheme::Light });

        self.theme = match scheme {
            SystemColorScheme::Light => light.clone(),
            SystemColorScheme::Dark => dark.clone(),
        };

        self.system_themes = Some((light, dark));
        self.theme_changed = true;

        if let Some(wake) = &self.ui_waker {
            let _ = wake.wake();
        }
    }

    /// Returns whether System following is enabled, independently of the selected palette.
    pub fn is_system_theme(&self) -> bool {
        self.system_themes.is_some()
    }

    /// Copies the latest primary-window appearance observation.
    ///
    /// `None` means no observation, rather than a light-appearance fact.
    pub fn system_color_scheme(&self) -> Option<SystemColorScheme> {
        self.observed_color_scheme
    }

    fn observe_system_color_scheme(&mut self, scheme: SystemColorScheme) -> bool {
        if self.observed_color_scheme == Some(scheme) {
            return false;
        }

        // Record new platform facts even while explicit theme selection is active.
        self.observed_color_scheme = Some(scheme);
        let Some((light, dark)) = &self.system_themes else { return false };

        let next = match scheme {
            SystemColorScheme::Light => light.clone(),
            SystemColorScheme::Dark => dark.clone(),
        };

        if self.theme == next {
            return false;
        }

        self.theme = next;
        self.theme_changed = true;

        true
    }

    /// Takes and clears the pending theme-selection flag.
    ///
    /// A pending selection can still equal the last published value. This flag alone
    /// is not proof of visual change; the runtime's publication boundary owns comparison.
    pub fn take_theme_changed(&mut self) -> bool {
        std::mem::take(&mut self.theme_changed)
    }

    // Settle the final requested value at the existing pre-layout cutoff.
    // INV-425E-EQUIVALENCE: policy changes and request churn are not visual changes.
    fn publish_pending_theme(&mut self, published: &mut Theme, tree: &mut WidgetTree, root: NodeId) -> bool {
        // SPEC-HAL-425E INV-425E-EQUIVALENCE compares the complete Theme before publishing visual work.
        if !self.take_theme_changed() || *published == self.theme {
            return false;
        }

        let previous = std::mem::replace(published, self.theme.clone());
        tree.invalidate_theme(root, &previous, published);
        self.local_commands.dependency_recovered(None);

        true
    }

    /// Borrows the installed GPU-resource bundle, or returns `None` before installation.
    ///
    /// Canonical startup installs it after renderer creation; a manual context can
    /// remain without a bundle.
    pub fn gpu_resources(&self) -> Option<&crate::renderer::wgpu_renderer::GpuResources> {
        self.gpu_resources.as_ref()
    }

    /// Replaces the stored GPU-resource bundle.
    ///
    /// Canonical App startup calls this after renderer creation. Storing a bundle does
    /// not itself create a renderer, request a frame or publish widget resources.
    pub fn set_gpu_resources(&mut self, gpu: crate::renderer::wgpu_renderer::GpuResources) {
        self.gpu_resources = Some(gpu);
    }

    /// Sets the legacy primary-composition deferred Screen invalidation flag.
    ///
    /// Works while an entry is temporarily borrowed out; the primary AppRoot consumes
    /// it at the existing Screen boundary without rebuilding inline. For a retained
    /// attachment's local rebuild, use its bound [`ScreenContext`] helpers.
    pub fn request_invalidate(&mut self) {
        self.screen_invalidate_requested = true;
    }

    /// Takes and clears the legacy primary-composition Screen invalidation flag.
    ///
    /// Ordinary runtime consumption belongs to the primary AppRoot. Bound
    /// [`ScreenContext`] rebuild requests retain their own attachment locality.
    pub fn take_invalidate_requested(&mut self) -> bool {
        std::mem::take(&mut self.screen_invalidate_requested)
    }

    /// Queues a native child-window request and returns its new runtime window ID.
    ///
    /// Stores the supplied parent, title, raw dimensions and initial value. App runtime
    /// owns actual creation; returning an ID is not a created-window guarantee.
    ///
    /// # Panics
    ///
    /// Panics if the checked runtime window-ID allocator is exhausted.
    pub fn request_child_window(&mut self, parent: WindowId, title: impl Into<String>, width: u32, height: u32, initial_value: impl Into<String>) -> WindowId {
        let id = WindowId(self.next_runtime_window_id);
        self.next_runtime_window_id = self
            .next_runtime_window_id
            .checked_add(1)
            .expect("INV-411-ID: native window identity exhausted");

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

    /// Takes all queued child-window requests in insertion order.
    ///
    /// Draining does not create windows; the native runtime owns their realization.
    pub fn take_child_window_requests(&mut self) -> Vec<ChildWindowRequest> {
        std::mem::take(&mut self.pending_child_windows)
    }

    /// Appends an unqualified navigation command for primary application composition.
    ///
    /// The primary AppRoot processes this legacy queue at its ordinary boundary.
    /// Bound [`ScreenContext`] helpers instead retain their originating attachment for
    /// local navigation. Does not navigate inline or grant action/domain execution permission.
    pub fn queue_nav(&mut self, cmd: NavCommand) {
        self.nav_queue.push(cmd);
    }

    /// Takes the legacy primary-composition navigation queue in insertion order.
    ///
    /// The primary AppRoot drains this queue; bound [`ScreenContext`] local requests
    /// retain their separate attachment-qualified settlement.
    pub fn take_nav_queue(&mut self) -> Vec<NavCommand> {
        std::mem::take(&mut self.nav_queue)
    }

    /// Sets the application-exit request flag for the runtime to consume.
    ///
    /// Does not synchronously close windows or terminate the process.
    pub fn request_exit(&mut self) {
        self.exit_requested = true;
    }

    /// Returns the application-exit request flag without clearing it.
    pub fn exit_requested(&self) -> bool {
        self.exit_requested
    }

    /// Adds a message, duration and optional action to the shared toast manager.
    ///
    /// Returns that manager's handle; UI observation and lifecycle updates remain with
    /// the existing runtime/widget path.
    ///
    /// # Panics
    ///
    /// Panics if the manager is already borrowed incompatibly through its `RefCell`.
    pub fn push_toast(&mut self, message: impl Into<String>, duration_ms: u64, action: Option<ToastAction>) -> ToastHandle {
        self.toast_manager.borrow_mut().push(message, duration_ms, action)
    }

    /// Adds a persistent notification with the supplied passive metadata and action.
    ///
    /// Delegates storage and handle identity to the shared notification manager; it
    /// does not execute the action or invent a timestamp.
    ///
    /// # Panics
    ///
    /// Panics if the manager is already borrowed incompatibly through its `RefCell`.
    pub fn push_notification(
        &mut self,
        level: NotificationLevel,
        message: impl Into<String>,
        title: Option<impl Into<String>>,
        action: Option<NotificationAction>,
        timestamp_ms: u64,
    ) -> NotificationHandle {
        // SPEC-HAL-270 INV-NL-OWNER keeps notification insertion with the application manager.
        self.notification_manager.borrow_mut().push(level, message, title, action, timestamp_ms)
    }

    /// Replaces the application menu model and resets its semantic-action bindings.
    ///
    /// Clears the install-once flag so AppRoot installs the model on the active host
    /// at its ordinary flush boundary. The setter does not mount a bar or dispatch an action.
    pub fn set_menu_model(&mut self, model: crate::model::menu_model::MenuModel) {
        self.menu_model = Some(model);
        self.menu_model_installed = false;
        self.reset_menu_actions();
    }

    /// Borrows the stored application menu model for runtime state edits, if present.
    ///
    /// Model mutation methods accumulate dirty item IDs for AppRoot to mirror to the
    /// host at its ordinary flush boundary. No host/tree access is granted.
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

        // Snapshot stored, canonical and painted geometry for this owner.
        let current = tree.layout_transition_store().get_current(*owner);
        let canonical = tree.find_by_id(*owner).and_then(|node| tree.get_absolute_paint_rect(node));
        let painted = painted_rects.and_then(|rects| rects.get(owner).copied().or(canonical));
        let finite = [
            state.from.x,
            state.from.y,
            state.from.width,
            state.from.height,
            state.to.x,
            state.to.y,
            state.to.width,
            state.to.height,
        ]
        .iter()
        .all(|value| value.is_finite());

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
#[path = "../tests/app/ui_wake_tests.rs"]
mod ui_wake_tests;

#[cfg(test)]
#[path = "../tests/app/local_commands_tests.rs"]
mod local_commands_tests;

#[cfg(all(test, feature = "inspector"))]
mod inspector_tests;

// Engine-owned resources lent only to the synchronous post-route editor operation.
struct CompositeEditorScreenResources<'a> {
    router:        &'a mut EventRouter,
    domain:        &'a mut crate::core::event::InteractionDomainState,
    text_engine:   &'a mut dyn crate::core::text_engine::TextEngine,
    frame_time_ms: u64,
}

impl CompositeEditorScreenResources<'_> {
    fn reborrow(&mut self) -> CompositeEditorScreenResources<'_> {
        CompositeEditorScreenResources {
            router:        &mut *self.router,
            domain:        &mut *self.domain,
            text_engine:   &mut *self.text_engine,
            frame_time_ms: self.frame_time_ms,
        }
    }
}

/// Borrowed application, stack and optional tree access for screen callbacks.
///
/// AppRoot supplies this context for lifecycle, input and post-route settlement.
/// The widget tree owns mounted widgets; screen state stays with the screen.
/// Use navigation helpers to queue lifecycle work instead of directly editing the
/// public raw stacks.
///
/// A context can carry a current window binding and, only at qualified settlement,
/// composite-editor resources. [`new`](Self::new) supplies neither capability.
/// Tree presence alone does not grant those capabilities or bypass ordinary
/// widget access and phase checks.
pub struct ScreenContext<'a> {
    /// Application services borrowed for this callback.
    pub app: &'a mut AppContext,

    /// Raw navigation-stack storage; ordinary lifecycle work uses the navigation helpers.
    pub screens: &'a mut ScreenStack,

    /// Raw modal-stack storage; ordinary overlay work uses the navigation helpers.
    pub modals: &'a mut ModalStack,

    /// Live tree access when supplied for input handling or post-route settlement.
    ///
    /// Lifecycle callbacks can receive `None`. Presence does not change legal
    /// mutation phases or grant the composite-editor capability.
    pub tree: Option<&'a mut WidgetTree>,

    composite_editors: Option<CompositeEditorScreenResources<'a>>,
    window_binding:    Option<window_views::WindowContextBinding>,
}

impl ScreenContext<'_> {
    /// Runs a synchronous composite-editor operation at the qualified post-route cut.
    ///
    /// Returns `WrongPhase` without invoking `apply` when engine resources are absent,
    /// or `Unavailable` when the tree is absent. During `apply`, this context's tree
    /// access is suspended and the editor owner borrows the tree, router, domain and
    /// text engine. Normal return restores tree access and wraps the closure result
    /// in `Ok`; the closure's own result remains unchanged.
    pub fn with_composite_editors<R>(
        &mut self,
        apply: impl FnOnce(&mut crate::core::composite_text_edit::CompositeEditorOwnerContext<'_>) -> R,
    ) -> Result<R, crate::core::composite_text_edit::CompositeEditOutcome> {
        use crate::core::composite_text_edit::{CompositeEditOutcome, CompositeEditorOwnerContext};

        // Require the engine's settlement resources before lending the tree.
        let resources = self.composite_editors.as_mut().ok_or(CompositeEditOutcome::WrongPhase)?;
        let tree = self.tree.take().ok_or(CompositeEditOutcome::Unavailable)?;

        let mut owner = CompositeEditorOwnerContext {
            tree:          &mut *tree,
            router:        &mut *resources.router,
            domain:        &mut *resources.domain,
            text_engine:   &mut *resources.text_engine,
            frame_time_ms: resources.frame_time_ms,
        };

        let result = apply(&mut owner);

        drop(owner);
        self.tree = Some(tree);

        Ok(result)
    }

    /// Queues an enabled-state request for the current mounted target in the supplied tree.
    ///
    /// Returns `TreeUnavailable` when no tree is present; otherwise forwards the
    /// tree's availability result. Effective policy changes at the engine cutoff,
    /// with existing mount and participation checks.
    pub fn request_widget_enabled(&mut self, node: NodeId, enabled: bool) -> Result<(), crate::core::widget_tree::WidgetAvailabilityError> {
        self.tree
            .as_deref_mut()
            .ok_or(crate::core::widget_tree::WidgetAvailabilityError::TreeUnavailable)?
            .request_widget_enabled(node, enabled)
    }

    /// Queues a read-only request for the current mounted target in the supplied tree.
    ///
    /// Returns `TreeUnavailable` when no tree is present; otherwise forwards the
    /// tree's availability result. Existing target participation and engine-cutoff
    /// rules determine settlement.
    pub fn request_widget_read_only(&mut self, node: NodeId, read_only: bool) -> Result<(), crate::core::widget_tree::WidgetAvailabilityError> {
        self.tree
            .as_deref_mut()
            .ok_or(crate::core::widget_tree::WidgetAvailabilityError::TreeUnavailable)?
            .request_widget_read_only(node, read_only)
    }
}

// Deferred navigation and application-service forwarding for screen callbacks.
impl<'a> ScreenContext<'a> {
    /// Borrows the supplied application, stacks and optional tree as an ordinary context.
    ///
    /// No window binding or post-route composite-editor resources are installed.
    /// The constructor does not mount screens, run lifecycle hooks or grant a phase.
    pub fn new(app: &'a mut AppContext, screens: &'a mut ScreenStack, modals: &'a mut ModalStack, tree: Option<&'a mut WidgetTree>) -> Self {
        Self {
            app,
            screens,
            modals,
            tree,
            composite_editors: None,
            window_binding: None,
        }
    }

    /// Queues a new screen on this context's navigation route.
    ///
    /// A bound context uses its existing window-qualified command route; an unbound
    /// context uses the application's navigation queue. Ordinary settlement owns
    /// lifecycle and mounting. This call does not push the raw stack immediately.
    pub fn nav_push_screen(&mut self, screen: Box<dyn Screen>) {
        self.queue_local_navigation(NavCommand::PushScreen(screen));
    }

    /// Queues removal of the top screen on this context's navigation route.
    ///
    /// Window-bound commands retain their existing qualification; AppRoot performs
    /// the actual stack, lifecycle and widget cleanup during settlement.
    pub fn nav_pop_screen(&mut self) {
        self.queue_local_navigation(NavCommand::PopScreen);
    }

    /// Queues replacement of the top screen on this context's navigation route.
    ///
    /// The supplied screen moves into the command. Ordinary settlement retains
    /// window qualification, lifecycle and widget construction.
    pub fn nav_replace_screen(&mut self, screen: Box<dyn Screen>) {
        self.queue_local_navigation(NavCommand::ReplaceScreen(screen));
    }

    /// Queues clearing of the screen stack on this context's navigation route.
    ///
    /// The call does not drain the public stack directly; lifecycle and widget
    /// cleanup remain with ordinary navigation settlement.
    pub fn nav_clear_screens(&mut self) {
        self.queue_local_navigation(NavCommand::ClearScreens);
    }

    /// Queues a modal on this context's navigation route.
    ///
    /// AppRoot and OverlayRoot retain qualified installation, lifecycle and focus
    /// settlement; this call does not open or mount the modal immediately.
    pub fn nav_open_modal(&mut self, modal: Box<dyn Screen>) {
        self.queue_local_navigation(NavCommand::OpenModal(modal));
    }

    /// Queues closure of the top modal on this context's navigation route.
    ///
    /// Ordinary settlement performs the actual removal, lifecycle and overlay cleanup.
    pub fn nav_close_modal(&mut self) {
        self.queue_local_navigation(NavCommand::CloseModal);
    }

    /// Queues closure of all modals on this context's navigation route.
    ///
    /// Ordinary settlement performs top-to-bottom lifecycle and widget cleanup;
    /// this helper does not drain the raw stack immediately.
    pub fn nav_close_all_modals(&mut self) {
        self.queue_local_navigation(NavCommand::CloseAllModals);
    }

    /// Requests structural reconstruction of the current base screen.
    ///
    /// A window-bound context queues the qualified base-entry rebuild, if a target
    /// exists. An unbound context requests application invalidation and marks the
    /// top screen entry. Construction occurs at the existing rebuild boundary.
    pub fn request_screen_rebuild(&mut self) {
        if let Some(binding) = self.window_binding.clone() {
            let target = if binding.is_modal() {
                self.screens.stack.last().map(|entry| binding.for_entry(&entry.action_lifetime, false))
            } else {
                Some(binding)
            };

            if let Some(target) = target {
                self.queue_window_command(window_views::WindowLocalCommand::Rebuild(target, false));
            }

            return;
        }

        self.app.request_invalidate();
        self.screens.mark_top_rebuild();
    }

    /// Delegates to [`request_screen_rebuild`](Self::request_screen_rebuild).
    pub fn invalidate(&mut self) {
        self.request_screen_rebuild();
    }

    /// Requests structural reconstruction of the top modal.
    ///
    /// A window-bound context queues the qualified modal-entry rebuild, if a target
    /// exists. An unbound context only marks the raw top modal entry; this method
    /// does not independently request application invalidation in that branch.
    pub fn request_modal_rebuild(&mut self) {
        if let Some(binding) = self.window_binding.clone() {
            let target = if binding.is_modal() {
                Some(binding)
            } else {
                self.modals.stack.last().map(|entry| binding.for_entry(&entry.action_lifetime, true))
            };

            if let Some(target) = target {
                self.queue_window_command(window_views::WindowLocalCommand::Rebuild(target, true));
            }

            return;
        }

        self.modals.mark_top_rebuild();
    }

    /// Sets the application's exit request for ordinary runtime handling.
    pub fn request_exit(&mut self) {
        self.app.request_exit();
    }

    /// Queues a legacy scene-only child window and returns its request ID.
    ///
    /// Uses the bound window as parent, or `WindowId::PRIMARY` when unbound.
    /// The ID does not certify native creation; retained screen windows use
    /// [`open_window`](Self::open_window).
    ///
    /// # Panics
    ///
    /// Panics if the application's runtime window-ID counter is exhausted.
    pub fn request_child_window(&mut self, title: impl Into<String>, width: u32, height: u32, initial_value: impl Into<String>) -> WindowId {
        let parent = self.window().map_or(WindowId::PRIMARY, |window| window.window_id());
        self.app.request_child_window(parent, title, width, height, initial_value)
    }

    /// Delegates application-theme replacement to the application context.
    pub fn set_theme(&mut self, theme: Theme) {
        self.app.set_theme(theme);
    }

    /// Toggles a clone of the current theme and submits it to the application.
    ///
    /// The existing density and Button material policy are preserved.
    pub fn toggle_theme(&mut self) {
        let mut theme = self.app.theme.clone();
        theme.toggle();
        self.app.set_theme(theme);
    }

    /// Pushes a transient toast through the application's shared manager.
    ///
    /// Returns its existing manager-local handle; duration, action and retained
    /// paint lifecycle keep the toast manager's semantics.
    ///
    /// # Panics
    ///
    /// Panics if the toast manager is already incompatibly borrowed.
    pub fn push_toast(&mut self, message: impl Into<String>, duration_ms: u64, action: Option<ToastAction>) -> ToastHandle {
        self.app.push_toast(message, duration_ms, action)
    }

    /// Pushes an entry into the application's persistent notification log.
    ///
    /// The message, optional title/action and caller-supplied timestamp are passed
    /// to the existing manager. The returned handle does not mount a log widget.
    ///
    /// # Panics
    ///
    /// Panics if the notification manager is already borrowed.
    pub fn push_notification(
        &mut self,
        level: NotificationLevel,
        message: impl Into<String>,
        title: Option<impl Into<String>>,
        action: Option<NotificationAction>,
        timestamp_ms: u64,
    ) -> NotificationHandle {
        self.app.push_notification(level, message, title, action, timestamp_ms)
    }

    /// Borrows the application's notification manager for reading.
    ///
    /// Release the guard before operations requiring a mutable manager borrow.
    ///
    /// # Panics
    ///
    /// Panics if the manager is already mutably borrowed.
    pub fn notification_manager(&self) -> std::cell::Ref<'_, NotificationManager> {
        self.app.notification_manager.borrow()
    }
}

/// Construction-time access for [`Screen::mount`] and the legacy build bridge.
///
/// Recipes and raw children install under `parent_node` in the existing tree.
/// The tree owns the resulting widgets. This context omits screen/modal stacks;
/// navigation belongs in lifecycle or input callbacks, not construction.
pub struct ScreenFrameContext<'a> {
    /// Application services borrowed during screen construction.
    pub app: &'a mut AppContext,

    /// The existing widget tree receiving the screen's constructed widgets.
    pub tree: &'a mut WidgetTree,

    /// Current construction parent for the screen's root widget or recipe.
    pub parent_node: NodeId,
}

impl<'a> ScreenFrameContext<'a> {
    /// Queues an enabled-state request through the construction tree.
    ///
    /// Forwards existing mount/participation errors. Effective policy changes at the
    /// engine cutoff; the helper does not apply the requested state immediately.
    pub fn request_widget_enabled(&mut self, node: NodeId, enabled: bool) -> Result<(), crate::core::widget_tree::WidgetAvailabilityError> {
        self.tree.request_widget_enabled(node, enabled)
    }

    /// Queues a read-only request through the construction tree.
    ///
    /// Forwards existing target-participation errors and retains ordinary cutoff
    /// settlement; this is not a new availability capability.
    pub fn request_widget_read_only(&mut self, node: NodeId, read_only: bool) -> Result<(), crate::core::widget_tree::WidgetAvailabilityError> {
        self.tree.request_widget_read_only(node, read_only)
    }

    /// Adds a raw widget under the construction parent and returns its node ID.
    ///
    /// Marks local-command state as reconstructed after insertion. The caller retains
    /// the screen construction contract of installing one root; ordinary component
    /// recipes use [`mount`](Self::mount) for their composition and checked captures.
    pub fn mount_child(&mut self, widget: Box<dyn crate::core::widget::Widget>) -> NodeId {
        let node = self.tree.add_child(self.parent_node, widget, None, 0);
        self.app.local_commands.reconstructed();

        node
    }

    /// Consumes an ordinary composition recipe under the construction parent.
    ///
    /// Returns its typed output or the composition owner's `MountError`. After
    /// success, marks local-command state as reconstructed. Installation, checked
    /// captures and any refusal effects remain with the existing composition owner.
    pub fn mount<R: crate::core::composition::Mount>(&mut self, recipe: R) -> Result<R::Output, crate::core::composition::MountError> {
        let output = crate::core::composition::mount(self.tree, self.parent_node, recipe)?;
        self.app.local_commands.reconstructed();

        Ok(output)
    }
}

/// SPEC-HAL-018: Keyboard shortcut (key + modifier state).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub key:       crate::core::event::BindingKey,
    pub modifiers: crate::core::event::Modifiers,
}

impl Shortcut {
    pub fn new(key: crate::core::event::KeyCode, modifiers: crate::core::event::Modifiers) -> Self {
        Self { key: key.into(), modifiers }
    }

    /// Convenience: shortcut with no modifiers.
    pub fn key(key: crate::core::event::KeyCode) -> Self {
        Self {
            key:       key.into(),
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
        self.bindings
            .iter()
            .any(|(shortcut, _)| shortcut.key.matches(event.key_code, event.physical_key) && shortcut.modifiers == event.modifiers)
    }
    pub fn new() -> Self {
        Self { bindings: Vec::new() }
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
    pub fn try_handle(&self, key: crate::core::event::KeyCode, modifiers: crate::core::event::Modifiers, cx: &mut ScreenContext<'_>) -> bool {
        self.try_handle_key(key, crate::core::event::PhysicalKeyCode::Unknown, modifiers, cx)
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
    pub context:                           AppContext,
    pub screens:                           ScreenStack,
    pub modals:                            ModalStack,
    pub shortcuts:                         GlobalShortcuts,
    /// SPEC-HAL-127: The single authoritative overlay stack.
    ///
    /// Stage 1: Structure only. Not wired to input routing yet.
    /// ModalStack remains the storage of modal screens.
    /// OverlayRoot will eventually become the authority for overlay ordering
    /// and input capture semantics.
    pub overlay_root:                      OverlayRoot,
    root_node:                             NodeId,
    // The base root slot and its tree-qualified identity witness move together.
    base_screen_node:                      Option<NodeId>,
    base_screen_mount:                     Option<crate::core::widget_tree::WidgetMountToken>,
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
    pending_widget_teardowns:              Vec<NodeId>,
    /// SPEC-HAL-137 INV-OVL-INPUT-1: when PointerDown outside a modal dismisses
    /// it, the rest of that physical pointer sequence is still owned by the
    /// dismissed modal boundary and must not click through to base content.
    modal_dismiss_pointer_sequence_active: bool,
    modal_dismiss_touch_sequences:         std::collections::HashSet<(WindowId, crate::core::event::PointerId)>,
    /// SPEC-HAL-269: Mounted toast widget node (non-modal overlay).
    toast_widget_node:                     Option<NodeId>,
    /// SPEC-HAL-333 Rev 4 INV-G1: the menu host projection. None
    /// until App::run constructs it after window creation.
    menu_host:                             Option<Box<dyn crate::platform::menu_host::MenuHost>>,
    /// SPEC-HAL-333 Rev 4 INV-G2: the mounted in-window bar node.
    menu_bar_node:                         Option<NodeId>,
    /// Explicit callback scope selected by the native attachment owner. It is
    /// never inferred from the OS-active window.
    composition_window:                    WindowId,
    window_compositions:                   std::collections::BTreeMap<u64, window_views::WindowComposition>,
    window_chrome:                         Option<window_chrome::MountedWindowChrome>,
}

mod app_root;
pub(crate) mod window_chrome;
mod window_views;
pub use window_chrome::{WindowChrome, WindowChromeContext, WindowChromeError, WindowChromeSlot, WindowCommand, WindowGeometry, WindowResizeDirection};
pub use window_views::{
    WindowAccessError, WindowCloseDecision, WindowOpenError, WindowOpenErrorKind, WindowOptions, WindowViewFailure, WindowViewFailureKind, WindowViewHandle,
    WindowViewStatus,
};
mod modal_composition;
pub(crate) use modal_composition::ModalCompositionDeclaration;
pub(crate) mod anchored_popover;

#[cfg(test)]
#[path = "../tests/app/app_root_toast_tests.rs"]
mod app_root_toast_tests;

#[cfg(test)]
#[path = "../tests/app/app_menu_host_tests.rs"]
mod app_menu_host_tests;

#[cfg(test)]
#[path = "../tests/app/app_root_overlay_input_tests.rs"]
pub(crate) mod app_root_overlay_input_tests;

#[cfg(test)]
#[path = "../tests/app/app_signal_tests.rs"]
mod app_signal_tests;

#[cfg(test)]
#[path = "../tests/app/child_window_paint_tests.rs"]
mod child_window_paint_tests;

#[cfg(test)]
#[path = "../tests/app/screen_mount_tests.rs"]
mod screen_mount_tests;

#[cfg(test)]
#[path = "../tests/app/window_attachment_tests.rs"]
mod window_attachment_tests;

// ============================================================================
// SPEC-HAL-018 Stage 16: App Facade for Simplified Example Setup
// ============================================================================

/// Startup values for the ordinary App facade.
///
/// Public fields and consuming builders store configuration; editing them does not
/// reconfigure an already running App. Defaults select an 800-by-600 windowed
/// `Halcyon App`, native chrome/geometry, unit UI scale and the default theme.
/// Optional observation and flat-viewport transfer storage require explicit opt-in.
///
/// Custom `window_chrome` and framework-managed `window_geometry` declarations
/// retain the bounded HAL424 investigation scope. These declarations do not
/// establish production adoption or platform parity.
pub struct AppConfig {
    #[cfg(target_arch = "wasm32")]
    web_navigation:           Option<WebNavigation>,
    #[cfg(target_arch = "wasm32")]
    web_context_menu_enabled: bool,

    /// Application input policy; the default retains keyboard navigation and Capture.
    pub ui_interaction_policy:   crate::core::event::UiInteractionPolicy,
    developer_shortcuts_enabled: bool,

    /// Initial App-local logical scale, independent of platform density and requested OS window size.
    pub ui_scale: UiScale,

    /// Application font assets to admit before the initial Screen is entered or measured.
    pub font_assets: Vec<crate::platform::font_manager::FontAsset>,

    /// Requested primary-window title.
    pub title: String,

    /// Requested windowed width in OS-logical units, stored without validation here.
    pub width: f32,

    /// Requested windowed height in OS-logical units, stored without validation here.
    pub height: f32,

    /// Whether initial native window creation requests fullscreen; default is `false`.
    pub fullscreen: bool,

    /// Explicit window-decoration declaration for the bounded HAL424 investigation,
    /// stored independently of geometry policy.
    pub window_chrome: WindowChrome,

    /// Native or framework-managed geometry declaration in the bounded HAL424
    /// investigation, independent of the chrome declaration.
    pub window_geometry: WindowGeometry,

    /// Initial complete theme used to construct the application context.
    pub theme:                           Theme,
    #[cfg(target_os = "ios")]
    ios_window_binding:                  Option<fn(&winit::window::Window)>,
    frame_realization_observer:          Option<AppFrameObserver>,
    flat_viewport3d_transfer_capacity:   Option<std::num::NonZeroUsize>,
    #[cfg(all(target_os = "macos", debug_assertions))]
    relative_pointer_engine_conformance: Option<crate::platform::relative_pointer_macos_conformance::EngineRecorder>,
}

impl Default for AppConfig {
    /// Creates the default windowed configuration with native chrome/geometry,
    /// unit scale, default input policy/theme, no extra fonts, no frame observer and
    /// no flat-viewport transfer reservations.
    fn default() -> Self {
        Self {
            title:                                                                                  "Halcyon App".to_string(),
            #[cfg(target_arch = "wasm32")]
            web_navigation:                                                                         None,
            #[cfg(target_arch = "wasm32")]
            web_context_menu_enabled:                                                               false,
            ui_interaction_policy:                                                                  crate::core::event::UiInteractionPolicy::default(),
            developer_shortcuts_enabled:                                                            false,
            ui_scale:                                                                               UiScale::ONE,
            font_assets:                                                                            Vec::new(),
            width:                                                                                  800.0,
            height:                                                                                 600.0,
            fullscreen:                                                                             false,
            window_chrome:                                                                          WindowChrome::Native,
            window_geometry:                                                                        WindowGeometry::Native,
            theme:                                                                                  Theme::default(),
            #[cfg(target_os = "ios")]
            ios_window_binding:                                                                     None,
            frame_realization_observer:                                                             None,
            flat_viewport3d_transfer_capacity:                                                      None,
            #[cfg(all(target_os = "macos", debug_assertions))]
            relative_pointer_engine_conformance:                                                    None,
        }
    }
}

impl AppConfig {
    /// Stores the window-decoration declaration without changing geometry selection.
    pub fn with_window_chrome(mut self, chrome: WindowChrome) -> Self {
        self.window_chrome = chrome;
        self
    }

    /// Stores the window-geometry policy without changing the chrome declaration.
    pub fn with_window_geometry(mut self, geometry: WindowGeometry) -> Self {
        self.window_geometry = geometry;
        self
    }

    /// Bind public paths to the ordinary App's root. Its Screen renders from
    /// the committed projection and submits intents instead of stacking base
    /// screens. Applications without a route declaration retain their screen API.
    #[cfg(target_arch = "wasm32")]
    pub fn with_web_navigation(mut self, navigation: WebNavigation) -> Self {
        self.web_navigation = Some(navigation);
        self
    }

    /// Permit the browser's context menu on the app canvas. Disabled by default.
    #[cfg(target_arch = "wasm32")]
    pub fn with_web_context_menu_enabled(mut self, enabled: bool) -> Self {
        self.web_context_menu_enabled = enabled;
        self
    }

    pub(crate) fn interaction_domains(&self) -> InteractionDomains {
        InteractionDomains::with_ui_interaction_policy(self.ui_interaction_policy)
    }

    /// Opts into a finite application-wide flat-viewport link/result reservation bound.
    ///
    /// The default admits no links. Startup creates the bounded owner; allocation
    /// failure remains its typed admission error, rather than a builder-time allocation.
    pub fn with_flat_viewport3d_transfer_capacity(mut self, capacity: std::num::NonZeroUsize) -> Self {
        self.flat_viewport3d_transfer_capacity = Some(capacity);
        self
    }

    /// Stores the application input policy for startup interaction-domain construction.
    pub fn with_ui_interaction_policy(mut self, policy: crate::core::event::UiInteractionPolicy) -> Self {
        self.ui_interaction_policy = policy;
        self
    }

    /// Enables the F9 Blueprint snapshot shortcut when `enabled` is `true`.
    ///
    /// By default F9 follows ordinary application input routing.
    pub fn with_developer_shortcuts_enabled(mut self, enabled: bool) -> Self {
        self.developer_shortcuts_enabled = enabled;
        self
    }

    /// Stores the initial App-local logical scale for canonical App startup.
    ///
    /// Does not change platform density or multiply the requested windowed size.
    pub fn with_ui_scale(mut self, scale: UiScale) -> Self {
        self.ui_scale = scale;
        self
    }

    /// Stores application fonts for admission before the initial Screen is entered or mounted.
    ///
    /// The catalog is published only if every asset is admitted. Admission failure
    /// refuses startup; [`App::run_with_startup_error_handler`] exposes the original
    /// [`crate::core::text_engine::TextInputError`], while [`App::run`] uses its default
    /// diagnostic.
    pub fn with_font_assets(mut self, assets: Vec<crate::platform::font_manager::FontAsset>) -> Self {
        self.font_assets = assets;
        self
    }

    #[cfg(all(target_os = "macos", debug_assertions))]
    pub(crate) fn with_relative_pointer_engine_conformance(mut self, recorder: crate::platform::relative_pointer_macos_conformance::EngineRecorder) -> Self {
        self.relative_pointer_engine_conformance = Some(recorder);
        self
    }

    /// Creates a default configuration with the supplied title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Default::default()
        }
    }

    /// Stores the requested windowed width and height in OS-logical units.
    ///
    /// Values are stored raw; this builder neither validates them nor resizes a live window.
    pub fn with_size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Stores the initial native fullscreen request, preserving the windowed size.
    pub fn with_fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = fullscreen;
        self
    }

    /// Stores the initial complete theme; it does not select a live runtime theme.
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

    /// Enables latest-only observation of canonical App render attempts.
    ///
    /// Returns the configuration and a clone of its new observer. Replaces any prior
    /// configured observer; existing handles keep their own shared storage. Does not
    /// request frames or create an event queue, and startup has no snapshot.
    pub fn with_frame_realization_observer(mut self) -> (Self, AppFrameObserver) {
        let observer = AppFrameObserver::new();
        self.frame_realization_observer = Some(observer.clone());
        (self, observer)
    }
}

fn startup_viewport_rect(physical_size: winit::dpi::PhysicalSize<u32>, scale_factor: f32) -> RectF {
    crate::utils::coords::checked_logical_viewport(physical_size.width, physical_size.height, scale_factor)
        .expect("initial App viewport cannot represent its UI scale")
}

#[cfg(test)]
#[path = "../tests/app/startup_fullscreen_tests.rs"]
mod startup_fullscreen_tests;

/// Widget information recorded by the local F9 blueprint export.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
struct WidgetSnapshot {
    id:          u64,
    type_name:   String,
    label:       Option<String>,
    hint:        Option<String>,
    grow:        Option<f32>,
    spacing:     Option<f32>,
    placeholder: Option<String>,
    value:       Option<f32>,
    style:       Option<String>,
    parent_id:   Option<u64>,
}

#[derive(serde::Serialize)]
struct TreeSnapshot {
    widgets: std::collections::HashMap<u64, WidgetSnapshot>,
}

fn capture_tree_snapshot(tree: &WidgetTree) -> TreeSnapshot {
    let mut widgets: std::collections::HashMap<u64, WidgetSnapshot> = std::collections::HashMap::new();

    for (node_id, node) in tree.iter_nodes() {
        let id = match tree.widget_id_for_node(node_id) {
            Some(id) => id.0,
            None => continue,
        };
        let type_name = node.widget.debug_type_name().to_string();
        let label = node.widget.text_info().map(|(t, _, _)| t.to_string());
        let hint = if node.diagnostic_hint.is_empty() { None } else { Some(node.diagnostic_hint.clone()) };
        let grow = Some(node.flex.grow);

        let mut spacing: Option<f32> = None;
        let mut placeholder: Option<String> = None;
        let mut value: Option<f32> = None;
        let mut style: Option<String> = None;

        if let Some(flex) = node.widget.as_any().downcast_ref::<crate::widgets::flex::Flex>() {
            spacing = Some(flex.spacing());
        }
        if let Some(tf) = node.widget.as_any().downcast_ref::<crate::widgets::text_field::TextField>() {
            placeholder = tf.placeholder().map(|s| s.to_string());
        }
        if let Some(slider) = node.widget.as_any().downcast_ref::<crate::widgets::slider::Slider>() {
            value = Some(slider.value());
            style = Some(format!("{:?}", slider.display_style()));
        }
        if let Some(pb) = node.widget.as_any().downcast_ref::<crate::widgets::progress_bar::ProgressBar>() {
            value = Some(pb.value());
        }

        let parent_id = node.parent.and_then(|pn| tree.widget_id_for_node(pn).map(|id| id.0));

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

/// A returned refusal before Screen activation, delivered by [`App::run_with_startup_error_handler`].
///
/// Covers incompatible window configuration before loop creation, GPU or initial surface creation,
/// application-font admission, and later retained chrome installation.
/// The contained error is the original cause, also available through [`std::error::Error::source`].
/// Arbitrary runtime and invariant failures are outside this boundary.
#[derive(Debug)]
pub enum AppStartupError {
    /// Renderer creation or initial surface creation was refused.
    GpuInitialization(crate::renderer::wgpu_renderer::RendererInitError),
    /// The existing application-font catalog admission was refused.
    FontAdmission(crate::core::text_engine::TextInputError),
    /// The chrome and geometry settings were incompatible with this runtime, or custom chrome installation failed.
    WindowChrome(WindowChromeError),
}

impl std::fmt::Display for AppStartupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::GpuInitialization(error) => write!(f, "GPU initialization failed: {error}"),
            Self::FontAdmission(error) => write!(f, "application font admission failed: {error}"),
            Self::WindowChrome(error) => write!(f, "window chrome admission failed: {error}"),
        }
    }
}

impl std::error::Error for AppStartupError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(match self {
            Self::GpuInitialization(error) => error,
            Self::FontAdmission(error) => error,
            Self::WindowChrome(error) => error,
        })
    }
}

/// Runs a Halcyon application with an initial [`Screen`] (SPEC-HAL-018 Stage 16).
///
/// Pass a [`View`](crate::core::composition::View) directly or implement [`Screen::mount`] for custom construction.
/// This example lets App set up the native window and layout constraints for a single greeting.
///
/// ```no_run
/// use halcyon::prelude::{App, AppConfig, View};
///
/// fn main() {
///     let greeting = View::new((), |view| view.text("Hello, world!"));
///
///     App::new(AppConfig::new("Greeting")).run(greeting);
/// }
/// ```
///
/// Use [`Self::run_with_startup_error_handler`] to handle a returned [`AppStartupError`] yourself.
pub struct App {
    config: AppConfig,
}

mod run;

#[cfg(debug_assertions)]
pub(crate) mod hal_pass_probe {
    use std::{cell::RefCell, collections::HashMap};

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
            let mut rows: Vec<(&'static str, u32, u64)> = m.iter().map(|(k, v)| (*k, v.0, v.1)).collect();
            // Sort by call count descending.
            rows.sort_by(|x, y| y.1.cmp(&x.1));
            let total_calls: u32 = rows.iter().map(|r| r.1).sum();
            eprintln!("[HAL-PASS] layout_phase={:.1}ms total_layout_child_calls={}", total_layout_us as f64 / 1000.0, total_calls);
            for (name, count, incl_us) in rows.iter().take(8) {
                eprintln!("[HAL-PASS]   {:<30} calls={:<6} inclusive={:.1}ms", name, count, *incl_us as f64 / 1000.0);
            }
        });
    }
}

#[cfg(test)]
#[path = "../tests/app/cursor_application_tests.rs"]
mod cursor_application_tests;

#[cfg(test)]
#[path = "../tests/app/concrete_animation_lifetime_tests.rs"]
mod concrete_animation_lifetime_tests;
