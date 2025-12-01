use crate::core::event::RawInputEvent;
use crate::core::event_router::EventRouter;
use crate::core::input_fusion::InputFusion;
use crate::core::layout::Constraints;
use crate::core::scene::{SceneBuilder, SceneFrame, SceneGraph, SceneSwapchain};
use crate::core::scheduler::HighFreqScheduler;
use crate::core::text_engine::TextEngine;
use crate::core::theme::Theme;
use crate::core::widget::{LayoutContext, PaintCtx};
use crate::core::widget_tree::{NodeId, WidgetDirty, WidgetTree};
use crate::renderer::wgpu_renderer::WgpuRenderer;
use crate::utils::math::{Point, RectF, Size};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

// ============================================================================
// RFC-HAL-042: Frame Loop & Engine Ticker
// RFC-HAL-043: Frame Timers, Throttling, Idle Frames (Phase 1: API surface)
// ============================================================================

/// RFC-HAL-043: Reason why the current frame was triggered.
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

/// RFC-HAL-043 Phase 2: Engine activity state for idle detection.
/// Tracks whether the engine has meaningful work or is idle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EngineActivity {
    /// Engine has active input, animations, or timers
    #[default]
    Active,
    /// Engine is idle (consecutive Forced frames, no activity)
    Idle,
}

/// RFC-HAL-043 Phase 3: Target frame interval when idle (~30 FPS).
/// Render is throttled to this rate when engine is idle to save CPU/GPU.
const IDLE_FRAME_INTERVAL: Duration = Duration::from_millis(33);

/// Per-frame time snapshot used by all engine subsystems.
/// RFC-HAL-042: Single source of truth for frame timing.
/// RFC-HAL-043: Extended with frame reason.
#[derive(Debug, Clone, Copy)]
pub struct FrameTime {
    /// Current frame timestamp
    pub now: Instant,
    /// Time since previous frame (clamped to 0 if negative)
    pub dt: Duration,
    /// Monotonic frame counter
    pub frame_index: u64,
    /// RFC-HAL-043: Why this frame was triggered
    pub reason: FrameReason,
}

/// RFC-HAL-042: Centralized frame timing for the engine.
/// RFC-HAL-043: Extended with frame reason, activity, and throttling.
/// Ensures all subsystems use the same `now` and `dt`.
pub struct EngineTicker {
    last_frame_time: Instant,
    frame_index: u64,
    /// RFC-HAL-043: Pending reason for the next frame
    pending_reason: FrameReason,
    /// RFC-HAL-043 Phase 2: Previous frame's reason (for Forced→Forced detection)
    last_frame_reason: FrameReason,
    /// RFC-HAL-043 Phase 2: Current engine activity state
    activity: EngineActivity,
    /// RFC-HAL-043 Phase 3: Last time we actually rendered (for throttling)
    last_render_time: Instant,
}

impl EngineTicker {
    /// Create a new ticker with the given start time.
    /// Note: last_render_time is initialized in the past so the first frame always renders.
    pub fn new(start: Instant) -> Self {
        Self {
            last_frame_time: start,
            frame_index: 0,
            pending_reason: FrameReason::Forced,
            last_frame_reason: FrameReason::Forced,
            activity: EngineActivity::Active, // Start active, settle to idle if no work
            last_render_time: start - IDLE_FRAME_INTERVAL, // Ensure first frame renders
        }
    }

    /// RFC-HAL-043: Notify the ticker of why the next frame should run.
    /// Sets the reason that will be attached to the next FrameTime.
    /// Multiple calls before begin_frame() will overwrite; last reason wins.
    /// RFC-HAL-043 Phase 2: Non-Tick reasons immediately mark engine as Active.
    pub fn notify_reason(&mut self, reason: FrameReason) {
        self.pending_reason = reason;
        // Any explicit reason (Input/Animation/Timer/Forced) marks us active
        // Only Tick (default platform tick) can lead to idle
        if reason != FrameReason::Tick {
            self.activity = EngineActivity::Active;
        }
    }

    /// RFC-HAL-043 Phase 2: Returns true if the engine is currently idle.
    /// Idle means consecutive Tick frames with no input/animation/timer/forced activity.
    pub fn is_idle(&self) -> bool {
        self.activity == EngineActivity::Idle
    }

    /// RFC-HAL-043 Phase 2: Returns the current engine activity state.
    pub fn activity(&self) -> EngineActivity {
        self.activity
    }

    /// RFC-HAL-043 Phase 3: Check if rendering should be throttled this frame.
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
    /// Call this once at the start of each frame.
    /// RFC-HAL-043: Includes the pending reason and resets it to Tick.
    /// RFC-HAL-043 Phase 2: Updates activity state based on Tick→Tick detection.
    /// NOTE: Does NOT update last_render_time; caller must call mark_rendered().
    pub fn begin_frame(&mut self, now: Instant) -> FrameTime {
        let dt = now.saturating_duration_since(self.last_frame_time);
        self.last_frame_time = now;
        let prev_index = self.frame_index;
        self.frame_index = prev_index + 1;
        let reason = self.pending_reason;

        // RFC-HAL-043 Phase 2: Update activity state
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

    /// RFC-HAL-043 Phase 3: Must be called after a successful render.
    /// Updates last_render_time for throttling decisions.
    pub fn mark_rendered(&mut self, now: Instant) {
        self.last_render_time = now;
    }
}

// ============================================================================
// RFC-HAL-042 Phase-2: Engine Frame Context
// ============================================================================

/// RFC-HAL-042 Phase-2: Per-frame context for timing coordination.
/// Kept minimal to avoid borrow conflicts with renderer-owned text_engine.
/// Future RFCs (043-046) will extend with timers, throttling, etc.
#[derive(Debug, Clone, Copy)]
pub struct EngineFrameContext {
    pub time: FrameTime,
}

// ============================================================================
// RFC-HAL-044: Build Scene (CPU-only, no GPU)
// ============================================================================

/// RFC-HAL-044: Builds a scene graph without rendering.
///
/// This is a pure CPU operation that:
/// 1. Performs layout pass (computes widget sizes and positions)
/// 2. Performs paint pass (builds scene graph from widget tree)
///
/// Returns the completed SceneGraph ready for rendering on another thread.
///
/// Note: Input processing must be done BEFORE calling this function.
pub fn build_scene(
    widget_tree: &mut WidgetTree,
    root: NodeId,
    constraints: Constraints,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
) -> SceneGraph {
    // 1. Layout
    layout_tree(widget_tree, root, constraints, theme, text_engine);

    // 2. Build and return scene
    paint_tree(widget_tree, root, theme, text_engine)
}

/// RFC-HAL-042 Phase-2: Executes a full engine frame.
///
/// Canonical frame order:
/// 1. Layout (computes widget sizes and positions)
/// 2. Paint (builds scene graph from widget tree)
/// 3. Render (submits scene to GPU)
///
/// Note: Input processing (InputFusion::process_frame + event routing) must be
/// called BEFORE this function. This function handles layout → paint → render only.
///
/// RFC-HAL-044: Now delegates to build_scene for layout/paint, then renders.
pub fn run_single_frame(
    widget_tree: &mut WidgetTree,
    root: NodeId,
    constraints: Constraints,
    theme: &Theme,
    renderer: &mut WgpuRenderer,
) {
    // Build scene (layout + paint)
    let scene = {
        let text_engine = renderer.text_engine_mut();
        build_scene(widget_tree, root, constraints, theme, text_engine)
    };

    // Render
    if let Err(e) = renderer.render(&scene) {
        tracing::error!("Render error: {:?}", e);
    }
}

/// Perform layout on the entire widget tree
/// RFC-HAL-024: Layout computes ONLY relative coordinates
/// RFC-HAL-024 Stage 2: Also computes absolute_xy for each node after layout
/// RFC-HAL-024 Stage 3: Also computes absolute_paint_rect for each node after layout
/// RFC-HAL-026: Honors dirty flags for incremental layout
pub fn layout_tree(
    tree: &mut WidgetTree,
    root: NodeId,
    constraints: Constraints,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
) -> Size {
    let size = layout_node(tree, root, constraints, theme, text_engine);

    // RFC-HAL-024 Stage 2: absolute_xy (layout-only, no scroll)
    compute_absolute_positions(tree, root, Point::zero());

    // RFC-HAL-024 Stage 3B: absolute_paint_rect (visual position + scroll)
    compute_absolute_paint_rects(tree, root, Point::zero());

    size
}

/// RFC-HAL-024: Layout computes ONLY relative coordinates, no absolutes
/// RFC-HAL-026: Skips layout for clean widgets with unchanged constraints
fn layout_node(
    tree: &mut WidgetTree,
    node_id: NodeId,
    constraints: Constraints,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
) -> Size {
    // RFC-HAL-026: Check if we can skip layout (clean widget with same constraints)
    {
        if let Some(node) = tree.node(node_id) {
            if !node.dirty_layout {
                if let Some(last) = node.last_constraints {
                    if constraints == last {
                        return node.cached_size;
                    }
                }
            }
        }
    }

    // RFC-HAL-026: Remember size before layout for change detection
    let size_before = tree
        .node(node_id)
        .map(|n| n.cached_size)
        .unwrap_or(Size::zero());
    let parent_id = tree.node(node_id).and_then(|n| n.parent);

    // Take/restore pattern: temporarily extract widget from tree
    let (mut widget, children, rect) = match tree.take_widget(node_id) {
        Some(data) => data,
        None => return Size::zero(),
    };

    // Create context with mutable tree reference
    let mut cx = LayoutContext::new(tree, text_engine, theme);

    // Call layout with children slice
    let size = widget.layout(&mut cx, constraints, &children);

    // Update rect with new size (relative to parent)
    let new_rect = RectF::new(rect.x, rect.y, size.width, size.height);

    // Restore widget back into tree
    tree.restore_widget(node_id, widget, new_rect);

    // RFC-HAL-026: Update cached values and clear dirty flag
    if let Some(node) = tree.node_mut(node_id) {
        node.cached_size = size;
        node.last_constraints = Some(constraints);
        node.dirty_layout = false;
    }

    // RFC-HAL-026: Size change propagation - mark parent dirty if size changed
    if size != size_before {
        if let Some(pid) = parent_id {
            tree.mark_layout_dirty(pid);
        }
    }

    size
}

/// RFC-HAL-024 Stage 2: Compute absolute_xy for all nodes in the tree.
///
/// This is called after layout completes, traversing the tree to compute
/// each node's absolute position from parent.absolute_xy + node.rect.(x, y).
///
/// Note: This field is "written, never read" in Stage 2 - it's pure plumbing
/// for future stages that will use it for hit-testing and rendering.
pub fn compute_absolute_positions(tree: &mut WidgetTree, node_id: NodeId, parent_abs: Point) {
    // Get the node's relative rect and compute its absolute position
    let (abs_xy, children) = {
        let node = match tree.node(node_id) {
            Some(n) => n,
            None => return,
        };
        let abs_xy = Point::new(parent_abs.x + node.rect.x, parent_abs.y + node.rect.y);
        (abs_xy, tree.children(node_id))
    };

    // Store the absolute position
    if let Some(node) = tree.node_mut(node_id) {
        node.absolute_xy = abs_xy;
    }

    // Recurse into children with this node's absolute position as their parent_abs
    for child_id in children {
        compute_absolute_positions(tree, child_id, abs_xy);
    }
}

/// RFC-HAL-024 Stage 3B: Compute `absolute_paint_rect` for all nodes.
///
/// This function mirrors paint traversal semantics:
/// - Uses layout-relative `rect` plus a propagated `parent_abs` position.
/// - Applies `widget.scroll_offset()` to determine the visual position of children.
/// - `absolute_paint_rect` is the **visual** rect used by paint and hit-test;
///   scroll containers shift children by `-scroll_offset`.
///
/// Note: Does NOT use `absolute_xy`. This function is independent of `compute_absolute_positions`.
pub fn compute_absolute_paint_rects(tree: &mut WidgetTree, node_id: NodeId, parent_abs: Point) {
    // Get this node's rect, scroll_offset, and children in a single immutable borrow.
    let (rect, scroll_offset, children) = {
        let node = match tree.node(node_id) {
            Some(n) => n,
            None => return,
        };

        let rect = node.rect;
        let scroll_offset = node.widget.scroll_offset();
        let children = tree.children(node_id);

        (rect, scroll_offset, children)
    };

    // Compute this node's absolute paint rect from parent_abs + relative rect.
    let abs_rect = RectF::new(
        parent_abs.x + rect.x,
        parent_abs.y + rect.y,
        rect.width,
        rect.height,
    );

    // Write absolute_paint_rect in a separate mutable borrow.
    if let Some(node) = tree.node_mut(node_id) {
        node.absolute_paint_rect = abs_rect;
    }

    // Compute the parent absolute for children, applying scroll offset.
    // Scroll moves content: children are visually shifted by -scroll_offset.
    let child_parent_abs = if let Some((scroll_x, scroll_y)) = scroll_offset {
        Point::new(abs_rect.x - scroll_x, abs_rect.y - scroll_y)
    } else {
        Point::new(abs_rect.x, abs_rect.y)
    };

    // Recurse into children with the computed parent_abs.
    for child_id in children {
        compute_absolute_paint_rects(tree, child_id, child_parent_abs);
    }
}

/// Paint the entire widget tree into a scene graph
///
/// RFC-HAL-035: Caller MUST invoke `tree.recompute_dirty_flags()` before calling
/// this function to enable the widget diff optimization. If not called, all nodes
/// will be treated as dirty (safe but suboptimal).
pub fn paint_tree(
    tree: &WidgetTree,
    root: NodeId,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
) -> SceneGraph {
    let mut scene_builder = SceneBuilder::new();
    let mut ctx = PaintCtx::new(tree, &mut scene_builder, theme, text_engine);

    // RFC-HAL-024: Paint traversal computes absolute coordinates starting from (0,0)
    // RFC-HAL-035: Start with ancestor_dirty=false; root determines its own dirtiness
    let root_abs_x = 0.0;
    let root_abs_y = 0.0;
    paint_node(root, &mut ctx, root_abs_x, root_abs_y, false);

    scene_builder.build()
}

/// THE HALCYON COORDINATE MODEL - RFC-HAL-024
/// Paint traversal: computes absolute coordinates from relative rect + parent absolute
/// This is the ONLY place (along with hit-test) where absolute coordinates are computed
///
/// RFC-HAL-035: ancestor_dirty indicates whether any ancestor is dirty.
/// If this node AND all ancestors are Unchanged, we can skip painting entirely.
fn paint_node(
    node_id: NodeId,
    ctx: &mut PaintCtx,
    parent_abs_x: f32,
    parent_abs_y: f32,
    ancestor_dirty: bool,
) {
    // Get node
    let node = match ctx.tree.node(node_id) {
        Some(n) => n,
        None => return,
    };

    // RFC-HAL-035: Check dirty flags for skip optimization
    let dirty_flags = node.dirty_flags;
    let this_dirty = dirty_flags != WidgetDirty::Unchanged;
    let subtree_dirty = ancestor_dirty || this_dirty;

    // RFC-HAL-035: If neither this node nor any ancestor is dirty, skip entirely
    // This is a conservative check - we only skip when we're certain nothing changed
    if !subtree_dirty {
        return;
    }

    // RFC-HAL-024: Compute absolute rect from parent_abs + relative rect during traversal
    let rect = node.rect;
    let abs_rect = RectF::new(
        parent_abs_x + rect.x,
        parent_abs_y + rect.y,
        rect.width,
        rect.height,
    );

    // Get children before calling widget.paint (to avoid borrow conflicts)
    let children = ctx.tree.children(node_id);

    // Check if widget needs clipping for its children
    let clip_bounds = if let Some(node) = ctx.tree.node(node_id) {
        node.widget.clip_bounds()
    } else {
        None
    };

    // SPEC Section 6: Call widget.paint with ABSOLUTE rect
    // Widget must paint ONLY itself, NOT its children
    if let Some(node) = ctx.tree.node(node_id) {
        node.widget.paint(ctx, abs_rect, &children);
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
        ctx.scene.begin_clip(abs_clip);
    }

    // RFC-HAL-024: Apply scroll offset for children coordinate space
    let (child_parent_abs_x, child_parent_abs_y) = if let Some(node) = ctx.tree.node(node_id) {
        if let Some((scroll_x, scroll_y)) = node.widget.scroll_offset() {
            // Scroll moves content: subtract scroll offset from absolute position
            (abs_rect.x - scroll_x, abs_rect.y - scroll_y)
        } else {
            (abs_rect.x, abs_rect.y)
        }
    } else {
        (abs_rect.x, abs_rect.y)
    };

    // SPEC Section 3: Recursively paint children with computed parent absolute
    // RFC-HAL-035: Propagate subtree_dirty to children
    for child_id in children {
        paint_node(
            child_id,
            ctx,
            child_parent_abs_x,
            child_parent_abs_y,
            subtree_dirty,
        );
    }

    // End clipping if we started it
    if clip_bounds.is_some() {
        ctx.scene.end_clip();
    }

    // Paint overlay elements (e.g., scrollbars) after children
    if let Some(node) = ctx.tree.node(node_id) {
        node.widget.paint_overlay(ctx, abs_rect);
    }
}

// ============================================================================
// RFC-HAL-044: UI Engine - Dedicated UI Thread Abstraction
// ============================================================================

/// RFC-HAL-044: Configuration for spawning a UI thread.
///
/// Contains only Send-able configuration. The widget tree is built inside
/// the UI thread via a builder closure, so widgets don't need to be Send.
pub struct UiThreadConfig {
    /// Theme for widget rendering
    pub theme: Theme,
    /// Text engine for layout/paint (must be Send)
    pub text_engine: Box<dyn TextEngine + Send>,
    /// Initial layout constraints
    pub initial_constraints: Constraints,
}

/// RFC-HAL-044/045: Spawn a UI thread that runs the engine loop.
///
/// The widget tree is built inside the UI thread via the `builder` closure,
/// so widgets don't need to implement Send. Only the configuration and
/// swapchain cross the thread boundary.
///
/// # Arguments
/// - `config`: Send-able configuration (theme, text engine, constraints)
/// - `builder`: Closure that builds the widget tree inside the UI thread
/// - `input_rx`: Receiver for raw input events from platform thread
/// - `scene_swapchain`: Triple-buffer swapchain for scene frames (RFC-HAL-045)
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

/// RFC-HAL-044/045: Run the UI thread loop (called from within the UI thread).
///
/// This is an infinite loop that:
/// 1. Drains all available `RawInputEvent` from `input_rx`
/// 2. Determines `FrameReason` based on input
/// 3. Processes frame timing via ticker
/// 4. Processes input fusion and routes events
/// 5. Builds scene if not throttled
/// 6. Publishes `SceneFrame` to triple-buffer swapchain (RFC-HAL-045)
///
/// The loop exits when the input channel is disconnected.
pub fn run_ui_loop<F>(
    config: UiThreadConfig,
    builder: F,
    input_rx: Receiver<RawInputEvent>,
    scene_swapchain: Arc<SceneSwapchain>,
) where
    F: FnOnce() -> (WidgetTree, NodeId),
{
    // Build widget tree inside the UI thread - widgets don't need to be Send
    let (mut widget_tree, root) = builder();

    let theme = config.theme.clone();
    let mut text_engine = config.text_engine;
    let mut constraints = config.initial_constraints;

    let mut ticker = EngineTicker::new(Instant::now());
    let mut input_fusion = InputFusion::new();
    let mut event_router = EventRouter::new();
    // RFC-HAL-046: High-frequency scheduler for animations/charts
    let mut scheduler = HighFreqScheduler::default_120hz();
    let mut frame_id: u64 = 0;
    let mut fused_events = Vec::new();

    loop {
        let now = Instant::now();

        // 1. Drain all available RawInputEvents, handle resize
        let mut had_input = false;
        loop {
            match input_rx.try_recv() {
                Ok(raw_event) => {
                    had_input = true;
                    // RFC-HAL-044: Handle resize events to update constraints
                    if let RawInputEvent::Resize { width, height } = &raw_event {
                        constraints = Constraints::loose(Size::new(*width, *height));
                    }
                    input_fusion.process_raw(raw_event, &mut fused_events);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    tracing::info!("UI thread: input channel disconnected, exiting");
                    return;
                }
            }
        }

        // 2. Determine frame reason
        if had_input {
            ticker.notify_reason(FrameReason::Input);
        }
        // Note: Animation reason is set by input_fusion.process_frame when momentum is active

        // 3. Begin frame timing
        let frame_time = ticker.begin_frame(now);

        // 4. RFC-HAL-046: Run high-frequency scheduler (animations, charts)
        scheduler.run(&frame_time);

        // 5. Process input fusion (momentum, flush coalesced events)
        input_fusion.process_frame(&frame_time, &mut ticker, &mut fused_events);

        // 6. Route fused events to widgets
        for event in fused_events.drain(..) {
            event_router.route_input_event(&mut widget_tree, event);
        }

        // 7. Check throttling - just continue, ticker handles pacing
        if ticker.should_throttle(now) {
            continue;
        }

        // 8. Build scene
        let scene = build_scene(
            &mut widget_tree,
            root,
            constraints,
            &theme,
            text_engine.as_mut(),
        );

        // 9. Create and publish SceneFrame to swapchain (RFC-HAL-045)
        let frame = SceneFrame::new(now, frame_id, scene);
        frame_id += 1;

        // RFC-HAL-045: Publish to triple-buffer swapchain
        // Non-blocking - always succeeds, overwrites oldest slot
        scene_swapchain.publish(frame);

        // 10. Mark rendered
        ticker.mark_rendered(now);

        // Brief yield to avoid busy-spinning
        std::thread::yield_now();
    }
}
