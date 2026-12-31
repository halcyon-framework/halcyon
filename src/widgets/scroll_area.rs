//! ScrollArea's existing viewport, scroll presentation and qualified input owner.
//!
//! HAL011/086/088/110 define the container and clipping boundary. ScrollState
//! stores the base geometry; ScrollContainer maintains a distinct visual
//! projection. Native direct-user scrolling settles selected axes immediately;
//! other target-setting paths can converge through the existing presentation
//! updater. Touch pan and post-release continuation retain HAL396/399's
//! qualified contact, domain and motion owners.
//!
//! Ordinary fill layout finalizes metrics on a tight allocation pass, with
//! finite measurement for unbounded offers. Toolbar and document-strip profiles
//! use their existing HAL405/420 fit and clearance rules. Container-space
//! scrollbar geometry, child clipping and occlusion-aware scroll-domain extents
//! are separate values and must not be substituted for one another.
//!
//! HAL154 keeps ordinary content wiring single-assignment and engine-sealed.
//! HAL131A/352/366 keep ordinary anchors, transient layout-anchor slack and
//! sequential retained coordinates at their existing settlement boundaries.
//! Horizontal-link projection is published by WidgetTree's synchronization
//! owner, not from paint or this widget's Update callback.
//!
//! The content-owned-Y option suppresses only scene Y translation. Content that
//! selects it remains responsible for its own viewport-relative paint and hit
//! coordinate conversion.
use std::{cell::Cell, collections::VecDeque, rc::Rc};
use web_time::{Duration, Instant};

use crate::{
    core::{
        deferred_wiring::{Deferred, DeferredWiring},
        event::{
            Event, EventPhase, GestureAxis, GestureKind, PointerEvent, PointerEventKind, PointerType, QualifiedTouchMotion, ScrollIntentAdmission,
            TouchPressIdentity, TouchScrollMotion,
        },
        layout::{Constraints, LayoutResult},
        math::{Point, RectF, Size},
        paint::{Color, LAYER_SCROLLBAR},
        scroll_container::{HorizontalScrollLink, ScrollContainer, VerticalScrollLink},
        scroll_link::ScrollAxis,
        scroll_state::{AnchorId, AnchorResolver, ScrollAnchor, ScrollGroupId, ScrollState},
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, OverlayHitRegion},
    },
    utils::id::{TreeWidgetId, WidgetInternalId},
    widgets::scrollbar::{OVERLAY_SCROLLBAR_HIDE_DELAY_SECS, ScrollbarH, ScrollbarLayout, ScrollbarState, ScrollbarV},
};

#[cfg(all(test, not(target_arch = "wasm32")))]
mod native_direct_tests;

/// Duration of the existing overlay scrollbar fade after its hold interval.
const SCROLLBAR_FADE_SECS: f32 = 0.3;

/// Half-width of the retained compatibility separator band in content-logical units.
const SEPARATOR_HIT_HALF_WIDTH: f32 = 3.0;

/// Local displacement-based proximity-scroll state retained by this implementation.
///
/// This records the existing HAL268 path; it does not select a new motion policy.
#[derive(Debug, Clone)]
struct ProximityScrollState {
    /// Whether the local proximity path is active.
    active: bool,

    /// Activation pointer coordinate used as the displacement origin.
    anchor: (f32, f32),

    /// Activation scroll offset to which scaled pointer displacement is added.
    scroll_origin: (f32, f32),

    /// Latest local pointer coordinate observed by the active path.
    cursor_pos: (f32, f32),

    /// Latched activation source used to choose deactivation checks.
    source: ProximityScrollSource,
}

/// Latched source used by the existing proximity-scroll activation and release checks.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ProximityScrollSource {
    /// No local proximity activation is recorded.
    None,

    /// Activation selected by the delivered Ctrl-double-tap fact.
    CtrlDoubleTap,

    /// Activation selected by the current Alt plus Ctrl-or-Meta check.
    ModifierCombo,

    /// Activation selected by an Auxiliary-button press.
    MiddleMouse,
}

impl Default for ProximityScrollState {
    /// Creates inactive local state with zero coordinates and no activation source.
    fn default() -> Self {
        Self {
            active:        false,
            anchor:        (0.0, 0.0),
            scroll_origin: (0.0, 0.0),
            cursor_pos:    (0.0, 0.0),
            source:        ProximityScrollSource::None,
        }
    }
}

/// Vertical intent for one explicit HAL352 layout-change anchor transaction.
///
/// WidgetTree qualifies the transaction and supplies completed geometry; this
/// value alone neither changes scroll offsets nor schedules layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutScrollAnchorIntent {
    /// Preserves the header's viewport Y, allowing local transient tail slack when needed.
    CollapsePreserveHeader,

    /// Preserves the anchor where possible while minimally revealing the affected region.
    ExpandRevealRegion,
}

/// Engine-owned pre-mutation snapshot for one HAL352 layout-change transaction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LayoutScrollAnchorTransaction {
    /// Qualified anchor widget identity retained for post-layout lookup.
    pub anchor: TreeWidgetId,

    /// Qualified affected-region identity whose bottom participates in reveal.
    pub affected_region: TreeWidgetId,

    /// Requested preservation/reveal policy for this transaction.
    pub intent: LayoutScrollAnchorIntent,

    /// Anchor Y observed in the viewport before the mutation.
    pub pre_anchor_viewport_y: f32,

    /// Final scrollport allocation captured before the mutation for later comparison.
    pub scrollport_size: Size,
}

/// Completed post-layout content coordinates supplied by the existing transaction owner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LayoutScrollAnchorResolution {
    /// Current content-space Y of the transaction's anchor widget.
    pub anchor_content_y: f32,

    /// Current content-space bottom of its affected region.
    pub affected_region_bottom_y: f32,
}

/// Owner-local effective Y and temporary slack beyond the true vertical range.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ActiveLayoutAnchorSlack {
    /// Effective vertical coordinate to preserve as current bounds change.
    preserved_effective_y: f32,

    /// Nonnegative local addition to visual Y; never added to true content extent.
    tail_slack_y: f32,
}

/// Reveal policy for this instance's existing overlay scrollbar chrome.
///
/// This policy changes hold/fade/reveal behavior, not scroll-axis or gesture
/// availability. Builders initialize hold and alpha only when the policy changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollAreaScrollbarRevealPolicy {
    /// Retains the existing initially visible, activity/hover hold and fade behavior.
    #[default]
    DefaultLegacy,

    /// Starts hidden and reveals on actual scroll activity or eligible rail proximity.
    AutoHideOnScrollOrRailProximity,
}

/// One qualified direct-touch pan and its cancellation/release history.
struct TouchScroll {
    /// Exact physical-press identity that subsequent motion and cancellation must match.
    press: TouchPressIdentity,

    /// Gesture axis locked by the existing touch owner.
    axis: GestureAxis,

    /// Pregesture axis target retained for cancellation under current bounds.
    original_offset: f32,

    /// Pregesture ordinary anchor intent, restored only by the matching cancel path.
    original_anchor: Option<ScrollAnchor>,

    /// Qualified movement samples used only to estimate accepted release velocity.
    samples: TouchScrollSamples,
}

/// Retained delivered-movement history window for HAL399 release estimation.
const TOUCH_SAMPLE_HISTORY: Duration = Duration::from_millis(80);

/// Minimum first-to-last sample span admitted for release velocity.
const TOUCH_SAMPLE_MIN_SPAN: Duration = Duration::from_millis(8);

/// Maximum last-movement-to-release gap admitted for release velocity.
const TOUCH_RELEASE_MAX_GAP: Duration = Duration::from_millis(100);

/// Elapsed-release exponential decay coefficient; not a per-frame delta factor.
const TOUCH_KINETIC_DECAY: f64 = 4.0;

/// Absolute logical-units-per-second cap applied to estimated release velocity.
const TOUCH_KINETIC_MAX_SPEED: f32 = 4000.0;

/// Minimum absolute release velocity that can start kinetic continuation.
const TOUCH_KINETIC_START_SPEED: f32 = 80.0;

/// Residual logical-units-per-second threshold for kinetic settlement.
const TOUCH_KINETIC_STOP_SPEED: f64 = 8.0;

/// Ordered qualified axis samples for the current direct-touch pan.
#[derive(Default)]
struct TouchScrollSamples(VecDeque<(Instant, f32)>);

impl TouchScrollSamples {
    /// Selects one locked-axis coordinate; Any is an invalid HAL396 internal state.
    fn axis_position(axis: GestureAxis, position: Point) -> f32 {
        match axis {
            GestureAxis::Horizontal => position.x,
            GestureAxis::Vertical => position.y,
            GestureAxis::Any => unreachable!("HAL-396 locks one scroll axis"),
        }
    }

    /// Records finite delivered movement, rejecting backwards time or repeated position.
    ///
    /// A changed position at the same timestamp replaces the last sample. Samples
    /// older than the retained 80 ms window are removed before appending.
    fn record(&mut self, axis: GestureAxis, time: Instant, position: Point) {
        let position = Self::axis_position(axis, position);

        // HAL399: Do not add nonfinite positions to release history.
        if !position.is_finite() {
            return;
        }

        // HAL399: Compare against the latest delivered movement sample.
        if let Some(&(last_time, last_position)) = self.0.back() {
            // Reject backwards timestamps or an unchanged axis position.
            if time < last_time || position == last_position {
                return;
            }

            // Replace a changed position sharing the latest timestamp.
            if time == last_time {
                self.0.pop_back();
            }
        }

        // Retain only the existing 80 ms movement-history window.
        while self.0.front().is_some_and(|&(at, _)| time - at > TOUCH_SAMPLE_HISTORY) {
            self.0.pop_front();
        }

        self.0.push_back((time, position));
    }

    /// Estimates opposite-finger content velocity from the retained first/last samples.
    ///
    /// Rejects too-short spans, backwards/stale release and nonfinite velocity;
    /// clamps to 4000 and admits magnitude at least 80 in logical units per second.
    fn release_velocity(&self, release: Instant) -> Option<f32> {
        let &(start, first) = self.0.front()?;
        let &(end, last) = self.0.back()?;
        let span = end - start;

        // HAL399: Require enough delivered span and a fresh, ordered release.
        if span < TOUCH_SAMPLE_MIN_SPAN || release < end || release - end > TOUCH_RELEASE_MAX_GAP {
            return None;
        }

        let velocity = (first - last) / span.as_secs_f32();

        // Reject a nonfinite derived velocity before applying the existing cap.
        if !velocity.is_finite() {
            return None;
        }

        let velocity = velocity.clamp(-TOUCH_KINETIC_MAX_SPEED, TOUCH_KINETIC_MAX_SPEED);

        (velocity.abs() >= TOUCH_KINETIC_START_SPEED).then_some(velocity)
    }
}

/// Post-release motion tied to the same qualified press and fixed release origin.
struct KineticTouchScroll {
    /// Qualified press whose kinetic lease must still be owned.
    press: TouchPressIdentity,

    /// Locked scroll axis preserved throughout this continuation.
    axis: GestureAxis,

    /// Monotonic release timestamp used for elapsed-time evaluation.
    released_at: Instant,

    /// Visible axis offset at release, not a repeatedly accumulated frame position.
    origin: f32,

    /// Signed admitted release velocity in content logical units per second.
    velocity: f32,
}

impl KineticTouchScroll {
    /// Computes current clamped position from fixed origin and elapsed release time.
    ///
    /// Uses exp(-4t), the existing terminal-tail calculation and current maximum.
    /// Returns whether residual speed is below 8 or travel has reached its bound.
    fn position(&self, now: Instant, maximum: f32) -> (f32, bool) {
        let elapsed = now.saturating_duration_since(self.released_at).as_secs_f64();
        let residual = (-TOUCH_KINETIC_DECAY * elapsed).exp();
        let velocity = f64::from(self.velocity);
        let origin = f64::from(self.origin);

        let terminal = (velocity * residual).abs() < TOUCH_KINETIC_STOP_SPEED;
        let fraction = if terminal { 1.0 } else { 1.0 - residual };

        let position = (origin + (velocity / TOUCH_KINETIC_DECAY) * fraction) as f32;
        let position = position.clamp(0.0, maximum);

        let at_bound = (self.velocity > 0.0 && position >= maximum) || (self.velocity < 0.0 && position <= 0.0);

        (position, terminal || at_bound)
    }
}

/// Retained scrolling container with canonical geometry and separate visual projection.
///
/// HAL011/086/088/110 govern child layout, clipping and container-space scrollbar
/// chrome. Ordinary fill layout needs a final tight pass to settle content,
/// viewport and ranges; an unbounded measurement offer yields finite geometry,
/// not an infinite allocated viewport. Embedders must provide the tight allocation
/// required by HAL088 §15. Toolbar and document-strip fit profiles retain their
/// separate HAL405/420 rules.
///
/// Ordinary content is a HAL154 Deferred NodeId: wire once before engine sealing.
/// The existing empty constructor deliberately leaves that Deferred unset and can
/// stack composed children through its separate layout branch. Scroll presentation
/// is not universally identical to the base logical offset: target convergence,
/// native selected-axis settlement, touch motion and HAL352 tail slack keep their
/// existing owners.
///
/// Sequential retained links and ordinary linked-group intents are distinct.
/// Each surface stores its own group attachment; engine coordination enumerates
/// mounted surfaces. Horizontal-link projection is published by WidgetTree's
/// synchronization pass; vertical continuity has its existing local publication
/// and Drop paths. No setter here supplies a new frame phase or reactive binding.
pub struct ScrollArea {
    /// Per-instance widget identity retained through layout, input and paint.
    id: WidgetInternalId,

    /// Single-assignment ordinary content reference; empty mode leaves it unset.
    content: Deferred<NodeId>,

    /// Existing toolbar fit-viewport profile, when explicitly constructed.
    toolbar_axis: Option<crate::core::layout::Axis>,

    /// Existing document-strip profile, distinct from toolbar sizing.
    document_strip_axis: Option<crate::core::layout::Axis>,

    /// Trailing scrollbar interaction clearance admitted only by the fit profiles.
    toolbar_clearance: Size,

    /// Engine-controlled structural seal state for this host.
    sealed: bool,

    /// Canonical base offsets, extents and ordinary anchor intent for this surface.
    state: ScrollState,

    /// Whether scrollbar chrome participates in paint/hit geometry.
    ///
    /// This raw flag does not disable content scrolling or change gesture eligibility.
    pub show_scrollbars: bool,

    /// Vertical scrollbar/axis configuration, initially enabled.
    enable_scrollbar_v: bool,

    /// Horizontal scrollbar/axis configuration, initially disabled.
    enable_scrollbar_h: bool,

    /// Raw configured viewport preference constrained by the actual parent layout path.
    configured_viewport: Option<Size>,

    /// Existing vertical scrollbar geometry, hover and captured-drag state.
    scrollbar_v: ScrollbarV,

    /// Existing horizontal scrollbar geometry, hover and captured-drag state.
    scrollbar_h: ScrollbarH,

    /// This surface's optional linked-scroll group attachment; not a registry entry.
    scroll_group: Option<ScrollGroupId>,

    /// Stored token compared for linked-offset suppression; not a local frame clock.
    link_frame_token: u64,

    /// Visual projection and targets mirrored from the canonical base geometry.
    smooth: ScrollContainer,

    /// Existing interaction-domain admission shared with qualified scroll owners.
    scroll_intent_admission: ScrollIntentAdmission,

    /// Matching direct-touch pan, if one has been committed.
    touch_scroll: Option<TouchScroll>,

    /// Matching post-release kinetic continuation, if admitted.
    kinetic_touch_scroll: Option<KineticTouchScroll>,

    /// Shared X coordinate read by external alignment consumers; publication is engine-owned.
    horizontal_scroll_link: Option<HorizontalScrollLink>,

    /// Suppresses X publication until tight geometry consumes retained X.
    pending_horizontal_restore: bool,

    /// Sequential-lifetime retained Y coordinate; not live multi-widget synchronization.
    vertical_scroll_link: Option<VerticalScrollLink>,

    /// Suppresses Y publication until tight geometry consumes retained Y.
    pending_vertical_restore: bool,

    /// Debug-only warning latch cleared by a later final allocation.
    #[cfg(debug_assertions)]
    warned_no_tight_constraints: bool,

    /// Full parent allocation used for scrollbar paint and hit geometry.
    container_size: Size,

    /// Child content-origin offset, distinct from clip origin and scroll-domain extent.
    content_offset: f32,

    /// Retained compatibility separator centerlines in content geometry coordinates.
    cached_separator_bands: Vec<f32>,

    /// Shared local X-freeze signal read by the existing captured wheel path.
    ///
    /// This is not a reactive subscription or a universal input/capture fence.
    horizontal_freeze: Option<Rc<Cell<bool>>>,

    /// Current local proximity displacement state and activation source.
    proximity: ProximityScrollState,

    /// Selected existing overlay reveal behavior.
    scrollbar_reveal_policy: ScrollAreaScrollbarRevealPolicy,

    /// Remaining overlay hold interval in seconds.
    scrollbar_hide_timer: f32,

    /// Current overlay fade opacity.
    scrollbar_fade_alpha: f32,

    /// Local scroll/reveal activity consumed by the ordinary Update callback.
    scrollbar_activity: bool,

    /// Existing empty-composition mode, bypassing ordinary Deferred content reads.
    standalone_empty: bool,

    /// Suppresses scene Y translation only; content retains its own paint/hit obligations.
    content_owns_vertical_translation: bool,

    /// One validated layout-change transaction awaiting completed geometry.
    pending_layout_anchor: Option<LayoutScrollAnchorTransaction>,

    /// Effective-Y preservation slack kept outside true content extent.
    active_layout_anchor: Option<ActiveLayoutAnchorSlack>,

    /// Whether the latest layout call finalized tight-pass scroll metrics.
    layout_anchor_metrics_finalized: bool,

    /// Last final container allocation used to qualify layout-anchor transactions.
    layout_anchor_final_container_size: Size,
}

impl ScrollArea {
    /// Creates ordinary content wiring from the supplied NodeId.
    ///
    /// Uses the same defaults as [`new_unwired`](Self::new_unwired), then sets the
    /// Deferred reference once. Construction does not validate tree membership or
    /// seal the host; the existing engine owns first-layout sealing.
    pub fn new(content: NodeId) -> Self {
        let mut s = Self::new_unwired();
        s.content.set(content);
        s
    }

    /// Creates an ordinary ScrollArea whose Deferred content is still unset.
    ///
    /// Wire content once before engine sealing/first layout under HAL154. Defaults
    /// show scrollbar chrome, enable the vertical bar and disable the horizontal
    /// bar; offsets/extents are zero, links/groups/profiles are absent, and the
    /// legacy reveal policy starts with its normal hold and alpha one.
    /// This does not create an empty-composition viewport.
    pub fn new_unwired() -> Self {
        Self {
            id:                                                   WidgetInternalId::new(),
            content:                                              Deferred::new(),
            toolbar_axis:                                         None,
            document_strip_axis:                                  None,
            toolbar_clearance:                                    Size::zero(),
            sealed:                                               false,
            state:                                                ScrollState::new(),
            show_scrollbars:                                      true,
            enable_scrollbar_v:                                   true,
            enable_scrollbar_h:                                   false,
            configured_viewport:                                  None,
            scrollbar_v:                                          ScrollbarV::new(),
            scrollbar_h:                                          ScrollbarH::new(),
            scroll_group:                                         None,
            link_frame_token:                                     0,
            smooth:                                               ScrollContainer::new(),
            scroll_intent_admission:                              ScrollIntentAdmission::default(),
            touch_scroll:                                         None,
            kinetic_touch_scroll:                                 None,
            horizontal_scroll_link:                               None,
            pending_horizontal_restore:                           false,
            vertical_scroll_link:                                 None,
            pending_vertical_restore:                             false,
            #[cfg(debug_assertions)]
            warned_no_tight_constraints:                          false,
            container_size:                                       Size::zero(),
            content_offset:                                       0.0,
            cached_separator_bands:                               Vec::new(),
            horizontal_freeze:                                    None,
            proximity:                                            ProximityScrollState::default(),
            scrollbar_reveal_policy:                              ScrollAreaScrollbarRevealPolicy::default(),
            scrollbar_hide_timer:                                 OVERLAY_SCROLLBAR_HIDE_DELAY_SECS,
            scrollbar_fade_alpha:                                 1.0,
            scrollbar_activity:                                   false,
            standalone_empty:                                     false,
            content_owns_vertical_translation:                    false,
            pending_layout_anchor:                                None,
            active_layout_anchor:                                 None,
            layout_anchor_metrics_finalized:                      false,
            layout_anchor_final_container_size:                   Size::zero(),
        }
    }

    /// Creates the existing empty-composition path with Deferred content left unset.
    ///
    /// Its layout branch uses a finite allocated viewport and can vertically stack
    /// children supplied by composition. It does not read ordinary content wiring
    /// or perform the ordinary final scroll-metric settlement. Calling
    /// [`content`](Self::content) still requires an actually set Deferred value.
    pub fn empty() -> Self {
        let mut s = Self::new_unwired();
        s.standalone_empty = true;
        s
    }

    /// Suppresses scene-node Y translation for content that owns its vertical projection.
    ///
    /// X translation, base/visual scroll state, domains, scrollbars, reveal and
    /// scroll synchronization keep their existing paths. This flag does not implement
    /// content-side high-precision paint/hit subtraction; the content remains
    /// responsible for its own viewport-relative paint and hit coordinates.
    pub fn with_content_owned_vertical_translation(mut self) -> Self {
        self.content_owns_vertical_translation = true;
        self
    }

    /// Sets ordinary content wiring once before sealing, retiring local layout-anchor state.
    ///
    /// # Panics
    /// Panics if already sealed or the Deferred reference was already assigned.
    /// The seal assertion runs first; after it passes, layout-anchor state is cleared
    /// before Deferred assignment, so a failed second assignment has no rollback promise.
    pub fn wire_content(&mut self, content: NodeId) {
        assert!(!self.is_sealed(), "ScrollArea::wire_content called after seal (SPEC-HAL-154: wiring phase violation)");
        self.clear_layout_anchor();
        self.content.set(content);
    }

    /// Selects the existing HAL405 fit-viewport profile and enables both scrollbar axes.
    pub(crate) fn with_toolbar_sizing(mut self, axis: crate::core::layout::Axis) -> Self {
        self.toolbar_axis = Some(axis);
        self.enable_scrollbar_h = true;
        self.enable_scrollbar_v = true;
        self
    }

    /// Selects the distinct HAL420 document-strip profile and enables both scrollbar axes.
    pub(crate) fn with_document_strip_sizing(mut self, axis: crate::core::layout::Axis) -> Self {
        self.document_strip_axis = Some(axis);
        self.enable_scrollbar_h = true;
        self.enable_scrollbar_v = true;
        self
    }

    /// Returns the configured document-strip axis without inferring a toolbar profile.
    pub(crate) fn document_strip_axis(&self) -> Option<crate::core::layout::Axis> {
        self.document_strip_axis
    }

    /// Measures the actual strip, settles bounded clearance and arranges its final allocation.
    ///
    /// Only a tight pass commits scroll metrics/restoration; parent constraints remain authoritative.
    fn layout_document_strip(&mut self, cx: &mut LayoutContext, constraints: Constraints, content: NodeId, axis: crate::core::layout::Axis) -> LayoutResult {
        use crate::core::layout::Axis;

        let natural = cx.layout_child_full(content, Constraints::unbounded()).content_size;

        // HAL420: Natural strip extent must be finite before allocation.
        assert!(natural.width.is_finite() && natural.height.is_finite(), "HAL420: finite natural strip");

        let axes = |main, cross| if axis == Axis::Horizontal { Size::new(main, cross) } else { Size::new(cross, main) };
        let main = |size: Size| if axis == Axis::Horizontal { size.width } else { size.height };
        let cross = |size: Size| if axis == Axis::Horizontal { size.height } else { size.width };

        let maximum = Size::new(constraints.max_width, constraints.max_height);
        let main_extent = if main(maximum).is_finite() { main(maximum) } else { main(natural) };
        let mut size = constraints.constrain(axes(main_extent, cross(natural)));
        let mut required = self.scrollbar_axes_for(natural, size);
        let mut clearance = Size::zero();

        for _ in 0..=2 {
            clearance = Size::new(
                if required.0 {
                    self.scrollbar_v.config.thickness + self.scrollbar_v.config.hit_expansion
                } else {
                    0.0
                },
                if required.1 {
                    self.scrollbar_h.config.thickness + self.scrollbar_h.config.hit_expansion
                } else {
                    0.0
                },
            );
            let extent = if main(maximum).is_finite() { main_extent } else { main(natural) + main(clearance) };
            size = constraints.constrain(axes(extent, cross(natural) + cross(clearance)));
            let usable = Size::new((size.width - clearance.width).max(0.0), (size.height - clearance.height).max(0.0));
            let actual = self.scrollbar_axes_for(natural, usable);
            let expanded = (required.0 || actual.0, required.1 || actual.1);

            // Stop when the bounded clearance admission has reached the same axis pair.
            if expanded == required {
                break;
            }

            required = expanded;
        }

        let usable = Size::new((size.width - clearance.width).max(0.0), (size.height - clearance.height).max(0.0));
        let allocation = Size::new(natural.width.max(usable.width), natural.height.max(usable.height));

        cx.layout_child_full(content, Constraints::tight(allocation));
        cx.set_child_rect(content, RectF::new(0.0, 0.0, allocation.width, allocation.height));

        self.container_size = size;
        self.toolbar_clearance = clearance;
        self.content_offset = 0.0;

        let final_pass = constraints.min_width == constraints.max_width && constraints.min_height == constraints.max_height;
        self.layout_anchor_metrics_finalized = final_pass;

        if final_pass {
            let old_content = self.state.content_extent;
            let mut domain = size;
            self.finalize_scroll_geometry(size, natural, &mut domain, self.pending_retained_horizontal_offset(), self.pending_retained_vertical_offset());
            self.retire_scrollbar_drags_after_shrink(old_content, natural);
        }

        LayoutResult {
            size,
            content_size: natural,
            viewport_size: Some(usable),
            scroll_offset: self.scroll_offset(),
        }
    }

    /// Settles the HAL405 natural toolbar viewport and required scrollbar interaction clearance.
    ///
    /// Uses bounded local admission of the two axes and the actual final child layout,
    /// without a later-frame overflow feedback loop.
    fn layout_toolbar_viewport(&mut self, cx: &mut LayoutContext, constraints: Constraints, content: NodeId, axis: crate::core::layout::Axis) -> LayoutResult {
        use crate::core::layout::Axis;

        let probe = cx.layout_child_full(content, Constraints::new(0.0, constraints.max_width, 0.0, constraints.max_height));
        let natural = probe.content_size;

        // HAL405: Natural toolbar measurement must be finite.
        assert!(natural.width.is_finite() && natural.height.is_finite(), "HAL405: toolbar natural extent must be finite");

        let main = |size: Size| if axis == Axis::Horizontal { size.width } else { size.height };
        let cross = |size: Size| if axis == Axis::Horizontal { size.height } else { size.width };
        let axes = |main, cross| if axis == Axis::Horizontal { Size::new(main, cross) } else { Size::new(cross, main) };
        let maximum = Size::new(constraints.max_width, constraints.max_height);
        let main_max = main(maximum);
        let main_extent = if main_max.is_finite() { main_max } else { main(natural) };

        let horizontal_coverage = self.scrollbar_h.config.thickness + self.scrollbar_h.config.hit_expansion;
        let vertical_coverage = self.scrollbar_v.config.thickness + self.scrollbar_v.config.hit_expansion;

        let offer = |usable: Size| match axis {
            Axis::Horizontal => Constraints::new(usable.width, usable.width, 0.0, usable.height),
            Axis::Vertical => Constraints::new(0.0, usable.width, usable.height, usable.height),
        };

        let no_clearance = constraints.constrain(axes(main_extent, cross(natural)));
        let mut required = self.scrollbar_axes_for(natural, no_clearance);

        let (size, usable, clearance, result) = 'settled: {
            // Each of the two axes can be admitted once. Resolve the opposing
            // clearance against the actual final strip, within this layout;
            // never use a separate overflow tolerance or a later frame.
            for _ in 0..=2 {
                let clearance = Size::new(if required.0 { vertical_coverage } else { 0.0 }, if required.1 { horizontal_coverage } else { 0.0 });
                let requested_main = if main_max.is_finite() { main_extent } else { main(natural) + main(clearance) };
                let size = constraints.constrain(axes(requested_main, cross(natural) + cross(clearance)));
                let usable = Size::new((size.width - clearance.width).max(0.0), (size.height - clearance.height).max(0.0));
                let result = cx.layout_child_full(content, offer(usable));
                let actual = self.scrollbar_axes_for(result.content_size, usable);

                if actual == required {
                    break 'settled (size, usable, clearance, result);
                }

                // HAL405: A continuing iteration must admit a new axis, never loop unchanged.
                let expanded = (required.0 || actual.0, required.1 || actual.1);
                assert_ne!(expanded, required, "HAL405: toolbar scrollbar admission must match settled content");
                required = expanded;
            }

            unreachable!("HAL405: two scrollbar axes must settle within this layout")
        };

        let content_size = result.content_size;

        cx.set_child_rect(content, RectF::new(0.0, 0.0, result.content_size.width.max(usable.width), result.content_size.height.max(usable.height)));
        self.container_size = size;
        self.toolbar_clearance = clearance;
        self.content_offset = 0.0;

        let final_pass = constraints.min_width == constraints.max_width && constraints.min_height == constraints.max_height;
        self.layout_anchor_metrics_finalized = final_pass;

        if final_pass {
            let old_content = self.state.content_extent;
            let mut domain = size;
            self.finalize_scroll_geometry(size, content_size, &mut domain, self.pending_retained_horizontal_offset(), self.pending_retained_vertical_offset());
            self.retire_scrollbar_drags_after_shrink(old_content, content_size);
        }

        LayoutResult {
            size,
            content_size,
            viewport_size: Some(usable),
            scroll_offset: self.scroll_offset(),
        }
    }

    /// Ends an active scrollbar drag only when its matching content extent shrinks by more than 0.5.
    fn retire_scrollbar_drags_after_shrink(&mut self, old_content: Size, content: Size) {
        // HAL086: Retire vertical captured-track state only after actual vertical shrink.
        if self.scrollbar_v.dragging && content.height < old_content.height - 0.5 {
            self.scrollbar_v.end_drag();
            self.smooth.end_drag();
        }

        // HAL086: Apply the same independent shrink rule to the horizontal drag.
        if self.scrollbar_h.dragging && content.width < old_content.width - 0.5 {
            self.scrollbar_h.end_drag();
            self.smooth.end_drag();
        }
    }

    /// Reads the ordinary wired content NodeId without validating tree membership.
    ///
    /// # Panics
    /// Panics when the Deferred reference is unset, including a fresh empty-mode host.
    pub fn content(&self) -> NodeId {
        self.content.get()
    }

    /// Returns ordinary content only when the host is sealed and its Deferred reference is set.
    pub(crate) fn sealed_wired_content(&self) -> Option<NodeId> {
        (self.is_sealed() && self.content.is_set()).then(|| self.content())
    }

    /// Adds active HAL352 tail slack to visual Y without changing true content extent.
    pub(crate) fn effective_visual_scroll_y(&self) -> f32 {
        self.smooth.visual_offset().1 + self.active_layout_anchor.map_or(0.0, |anchor| anchor.tail_slack_y)
    }

    /// Supplies a finite positive composite-choice window only after local geometry has settled.
    ///
    /// Unsealed wiring, pending transactions/restores or dirty ordinary anchors refuse the snapshot.
    pub(crate) fn composite_choice_window(&self) -> Option<crate::engines::cell_mechanics::CompositeChoiceWindow> {
        // Unsealed or unsettled local geometry cannot supply a choice window.
        if !self.sealed
            || self.pending_layout_anchor.is_some()
            || self.pending_horizontal_restore
            || self.pending_vertical_restore
            || self.has_pending_anchor_resolution()
        {
            return None;
        }

        let viewport = self.container_size;
        let visual_y = self.visual_scroll_y();

        [viewport.width, viewport.height]
            .into_iter()
            .all(|v| v.is_finite() && v > 0.0)
            .then_some(crate::engines::cell_mechanics::CompositeChoiceWindow { viewport, visual_y })
            .filter(|window| window.visual_y.is_finite())
    }

    /// Snapshots effective offsets and the last final scrollport for an admitted HAL352 mutation.
    ///
    /// Refuses scrollbar/proximity/presentation/competing work and unusable final geometry.
    pub(crate) fn layout_anchor_request_snapshot(&self) -> Option<(f32, f32, Size)> {
        let blocked = self.scrollbar_v.dragging
            || self.scrollbar_h.dragging
            || self.proximity.active
            || self.smooth.needs_animation()
            || self.scroll_intent_admission.blocks_competing_scroll();
        let size = self.layout_anchor_final_container_size;

        // HAL352: Snapshot only idle state with finite positive final geometry.
        if blocked || !size.width.is_finite() || !size.height.is_finite() || size.width <= 0.0 || size.height <= 0.0 {
            return None;
        }

        Some((self.smooth.visual_offset().0, self.effective_visual_scroll_y(), size))
    }

    /// Retires retained/ordinary anchor intent and installs one already-qualified layout transaction.
    pub(crate) fn begin_layout_anchor_transaction(&mut self, transaction: LayoutScrollAnchorTransaction) {
        self.cancel_pending_retained_restore();
        self.state.clear_anchor();
        self.active_layout_anchor = None;
        self.pending_layout_anchor = Some(transaction);
    }

    /// Reads the pending layout transaction without resolving or consuming it.
    pub(crate) fn pending_layout_anchor(&self) -> Option<LayoutScrollAnchorTransaction> {
        self.pending_layout_anchor
    }

    /// Cancels pending layout transaction and active slack, without changing base geometry.
    pub(crate) fn cancel_pending_layout_anchor(&mut self) {
        self.pending_layout_anchor = None;
        self.active_layout_anchor = None;
    }

    /// Clears local layout transaction/slack state without resolving ordinary anchors.
    fn clear_layout_anchor(&mut self) {
        self.pending_layout_anchor = None;
        self.active_layout_anchor = None;
    }

    /// Notifies scroll admission, then retires local layout-anchor/retained intent.
    ///
    /// This helper does not branch on the admission result; callers retain qualification.
    fn retire_layout_anchor_for_scroll_intent(&mut self) {
        self.scroll_intent_admission.admit_scroll_intent();
        self.clear_layout_anchor();
        self.cancel_pending_retained_restore();
    }

    /// Stores the existing domain admission handle; does not create a new scroll owner.
    pub(crate) fn bind_scroll_intent_admission(&mut self, admission: ScrollIntentAdmission) {
        self.scroll_intent_admission = admission;
    }

    /// Settles the winning touch axis against current bounds and invalidates actual projection changes.
    ///
    /// Y changes additionally invalidate scroll-dependent ancestor layout.
    fn jump_touch_scroll(&mut self, cx: &mut EventContext, axis: GestureAxis, position: f32, previous: Point) {
        self.set_touch_scroll_offset(axis, position);

        let current = self.touch_scroll_visual_offset();

        // Invalidate only an actual change in effective touch projection.
        if current != previous {
            self.scrollbar_activity = true;
            self.publish_vertical_scroll_position();
            cx.invalidate_scroll_projection();

            // Vertical projection changes also affect scroll-dependent ancestor layout.
            if current.y != previous.y {
                cx.invalidate_scroll_dependent_ancestor_layout();
            }
        }
    }

    /// Clamps and immediately settles one locked touch axis while preserving orthogonal convergence.
    fn set_touch_scroll_offset(&mut self, axis: GestureAxis, position: f32) {
        match axis {
            GestureAxis::Horizontal => {
                self.state.set_offset_x(position);
                self.smooth.jump_to_offset_x(self.state.logical_offset.x);
            }
            GestureAxis::Vertical => {
                self.state.set_offset_y(position);
                self.smooth.jump_to_offset_y(self.state.logical_offset.y);
            }
            GestureAxis::Any => unreachable!("HAL-396 locks the selected axis"),
        }
    }

    /// Advances only the still-owned kinetic lease from its fixed release origin.
    ///
    /// A settled motion finishes that lease; a continuing motion is retained. Returns
    /// an axis only when effective position changed, without scheduling a new phase.
    pub(crate) fn advance_kinetic_scroll(&mut self, now: Instant) -> Option<GestureAxis> {
        let motion = self.kinetic_touch_scroll.take()?;

        // HAL399: A motion without its current qualified lease cannot advance.
        if !self.scroll_intent_admission.owns_kinetic_scroll(motion.press) {
            return None;
        }

        let maximum = TouchScrollSamples::axis_position(motion.axis, self.state.max_scroll());
        let (position, settled) = motion.position(now, maximum);
        let previous = self.touch_scroll_visual_offset();

        self.set_touch_scroll_offset(motion.axis, position);

        let changed = previous != self.touch_scroll_visual_offset();

        if changed {
            self.scrollbar_activity = true;
            self.publish_vertical_scroll_position();
        }

        let axis = motion.axis;

        if settled {
            self.scroll_intent_admission.finish_kinetic_scroll(motion.press);
        } else {
            self.kinetic_touch_scroll = Some(motion);
        }

        changed.then_some(axis)
    }

    /// Reads effective visible touch coordinates, including local vertical tail slack.
    fn touch_scroll_visual_offset(&self) -> Point {
        Point::new(self.smooth.visual_offset().0, self.effective_visual_scroll_y())
    }

    /// Subtracts qualified finger movement from the previous visible axis offset and rejects nonfinite results.
    fn apply_touch_scroll_motion(&mut self, cx: &mut EventContext, motion: TouchScrollMotion, previous: Point) {
        let position = match motion.axis {
            GestureAxis::Horizontal => previous.x - motion.delta.x,
            GestureAxis::Vertical => previous.y - motion.delta.y,
            GestureAxis::Any => unreachable!("HAL-396 locks the selected axis"),
        };

        // HAL396: Ignore a nonfinite displacement result without changing offsets.
        if position.is_finite() {
            self.jump_touch_scroll(cx, motion.axis, position, previous);
        }
    }

    /// Cancels both pending continuity restores without changing the links or current offsets.
    fn cancel_pending_retained_restore(&mut self) {
        self.pending_horizontal_restore = false;
        self.pending_vertical_restore = false;
    }

    /// Reads retained X only while its first-tight restoration remains pending.
    fn pending_retained_horizontal_offset(&self) -> Option<f32> {
        if self.pending_horizontal_restore {
            self.horizontal_scroll_link.as_ref().map(HorizontalScrollLink::get)
        } else {
            None
        }
    }

    /// Reads retained Y only while its first-tight restoration remains pending.
    fn pending_retained_vertical_offset(&self) -> Option<f32> {
        if self.pending_vertical_restore {
            self.vertical_scroll_link.as_ref().map(VerticalScrollLink::retained_offset)
        } else {
            None
        }
    }

    /// Publishes effective Y to its retained link unless Y restoration is still pending.
    fn publish_vertical_scroll_position(&self) {
        // Do not overwrite retained Y before the first-tight restore consumes it.
        if self.pending_vertical_restore {
            return;
        }

        // Publish only when this instance actually has a retained Y link.
        if let Some(link) = &self.vertical_scroll_link {
            link.publish(self.effective_visual_scroll_y());
        }
    }

    /// Invalidates actual canonical offset changes through the existing input context.
    ///
    /// Paint uses the existing 0.001 threshold; vertical changes also invalidate
    /// scroll-dependent ancestor layout. Auto-hide activity tracks any changed point.
    fn notify_scroll_input(&mut self, cx: &mut EventContext, previous: Point) {
        let current = self.state.logical_offset;

        // Auto-hide activity follows any changed canonical point, independently of paint tolerance.
        if self.auto_hides_scrollbars() && current != previous {
            self.scrollbar_activity = true;
        }

        let horizontal_changed = (current.x - previous.x).abs() > 0.001;
        let vertical_changed = (current.y - previous.y).abs() > 0.001;

        // Invalidate paint only when an axis passes the existing change threshold.
        if horizontal_changed || vertical_changed {
            cx.invalidate_paint();
        }

        // Only changed Y additionally invalidates scroll-dependent ancestor layout.
        if vertical_changed {
            cx.invalidate_scroll_dependent_ancestor_layout();
        }
    }

    /// Publishes current visual X through the existing WidgetTree projection-sync owner.
    ///
    /// Pending X restoration, an absent link or bit-identical X returns false. This
    /// method does not run from ScrollArea Update or mid-paint traversal.
    pub(crate) fn publish_horizontal_scroll_position(&self) -> bool {
        // HAL366: Pending restoration cannot publish a stale visual X.
        if self.pending_horizontal_restore {
            return false;
        }

        // An absent X attachment has no projection destination.
        let Some(link) = &self.horizontal_scroll_link else {
            return false;
        };
        let presented_x = self.smooth.visual_offset().0;

        // Keep bit-identical X publication quiet, including signed/NaN bit patterns.
        if link.get().to_bits() == presented_x.to_bits() {
            return false;
        }

        link.set(presented_x);

        true
    }

    /// Commits final scroll metrics and consumes only the supplied retained-axis coordinates.
    ///
    /// Keeps container geometry distinct from occlusion-aware domains and fit-profile
    /// clearance, clamps current state/presentation, reconciles local tail slack and
    /// publishes Y. It returns visual Y for the existing realization-settlement hook.
    fn finalize_scroll_geometry(
        &mut self,
        container_size: Size,
        content_size: Size,
        domain_viewport: &mut Size,
        retained_horizontal_offset: Option<f32>,
        retained_vertical_offset: Option<f32>,
    ) -> f32 {
        self.record_final_layout_anchor_container_size(container_size);

        // Opposing overlays extend genuine overflow, not a fitting axis.
        // Fit profiles instead use their admitted trailing interaction clearances.
        let bar_thickness = self.scrollbar_v.config.thickness;
        // SPEC-HAL-110 INV-SCROLLBAR-GUTTER ties ordinary overlay allowance to actual overflow, per §18.2.
        let vbar_occludes = self.enable_scrollbar_v && content_size.height > container_size.height + 0.5;
        let hbar_occludes = self.enable_scrollbar_h && content_size.width > container_size.width + 0.5;
        *domain_viewport = if self.toolbar_axis.is_some() || self.document_strip_axis.is_some() {
            Size::new((container_size.width - self.toolbar_clearance.width).max(0.0), (container_size.height - self.toolbar_clearance.height).max(0.0))
        } else {
            Size::new(
                (container_size.width - if vbar_occludes && content_size.width > container_size.width { bar_thickness } else { 0.0 }).max(0.0),
                (container_size.height - if hbar_occludes && content_size.height > container_size.height { bar_thickness } else { 0.0 }).max(0.0),
            )
        };

        // INV-SCROLL-DOMAIN-CLOSED: Commit the range extent, keeping child clipping separate.
        self.state.set_viewport_extent(*domain_viewport);

        // INV-SCROLL-FINITE-MEASURE: Child-reported content extents must be finite.
        debug_assert!(
            content_size.width.is_finite() && content_size.height.is_finite(),
            "Child returned INFINITY content_size; non-virtualizing children with finite \
             sub-widgets should return finite content_size even with unbounded constraints"
        );

        self.state.set_content_extent(content_size);

        self.state.clamp_offset_on_resize();

        // HAL366: Restore only the supplied retained X coordinate.
        if let Some(retained_x) = retained_horizontal_offset {
            self.state.set_offset_x(retained_x);
        }

        // HAL131A: Restore retained Y independently from pending X.
        if let Some(retained_y) = retained_vertical_offset {
            self.state.set_offset_y(retained_y);
        }

        // Mirror the same extents so the presentation container clamps against current geometry.
        self.smooth.set_viewport_size(*domain_viewport);
        self.smooth.set_content_size(content_size);

        self.smooth.clamp_offsets_on_resize();

        // Settle restored X and retire only its pending flag.
        if retained_horizontal_offset.is_some() {
            self.smooth.jump_to_offset_x(self.state.logical_offset.x);
            self.pending_horizontal_restore = false;
        }

        // Settle restored Y independently and retire only its pending flag.
        if retained_vertical_offset.is_some() {
            self.smooth.jump_to_offset_y(self.state.logical_offset.y);
            self.pending_vertical_restore = false;
        }

        // HAL352: Current true bounds absorb or release only local effective-Y slack.
        self.reconcile_active_layout_anchor();

        // Sync target offset: state.logical_offset is authoritative (input target).
        let offset = self.state.logical_offset;

        // Synchronize the canonical target after restoration and slack reconciliation.
        self.smooth.set_target_offset((offset.x, offset.y));
        self.publish_vertical_scroll_position();

        self.smooth.visual_offset().1
    }

    /// Copies canonical extents into the presentation container without changing offsets.
    fn sync_smooth_geometry_for_layout_anchor(&mut self) {
        self.smooth.set_viewport_size(self.state.viewport_extent);
        self.smooth.set_content_size(self.state.content_extent);
    }

    /// Records final container size and retires layout-anchor state on a meaningful resize.
    fn record_final_layout_anchor_container_size(&mut self, container_size: Size) {
        let previous = self.layout_anchor_final_container_size;
        let resized = previous.width > 0.0
            && previous.height > 0.0
            && ((previous.width - container_size.width).abs() > 0.01 || (previous.height - container_size.height).abs() > 0.01);

        self.layout_anchor_final_container_size = container_size;

        // HAL352: Only a meaningful final-allocation resize retires local transactions.
        if resized {
            self.clear_layout_anchor();
        }
    }

    /// Keeps a preserved effective Y within current base bounds plus local positive tail slack.
    fn reconcile_active_layout_anchor(&mut self) {
        // No active layout-anchor preservation needs reconciliation.
        let Some(mut active) = self.active_layout_anchor else {
            return;
        };

        // Discard nonfinite preserved geometry before deriving base and slack.
        if !active.preserved_effective_y.is_finite() {
            self.active_layout_anchor = None;
            return;
        }

        active.preserved_effective_y = active.preserved_effective_y.max(0.0);
        let base_y = active.preserved_effective_y.min(self.state.max_scroll().y);
        self.state.set_offset_y(base_y);
        self.smooth.jump_to_offset_y(base_y);
        active.tail_slack_y = (active.preserved_effective_y - base_y).max(0.0);

        self.active_layout_anchor = if active.tail_slack_y > 0.01 { Some(active) } else { None };
    }

    /// Consumes one validated HAL352 transaction using completed post-layout geometry.
    ///
    /// Nonfinal/mismatched/nonfinite geometry drops active slack and clamps current
    /// bounds. Collapse can retain tail slack; expansion minimizes reveal without it.
    pub(crate) fn resolve_layout_anchor_transaction(&mut self, resolution: LayoutScrollAnchorResolution) {
        // Consume at most the one pending transaction; absence has no effect.
        let Some(transaction) = self.pending_layout_anchor.take() else {
            return;
        };

        let size_matches = (transaction.scrollport_size.width - self.layout_anchor_final_container_size.width).abs() <= 0.01
            && (transaction.scrollport_size.height - self.layout_anchor_final_container_size.height).abs() <= 0.01;
        let finite =
            resolution.anchor_content_y.is_finite() && resolution.affected_region_bottom_y.is_finite() && self.state.viewport_extent.height.is_finite();

        // HAL352: Resolve only matching final geometry with finite coordinates.
        if !self.layout_anchor_metrics_finalized || !size_matches || !finite {
            self.active_layout_anchor = None;
            self.state.clamp_offset_on_resize();
            self.smooth.clamp_offsets_on_resize();
            return;
        }

        let preserve_y = resolution.anchor_content_y - transaction.pre_anchor_viewport_y;
        let desired_y = match transaction.intent {
            LayoutScrollAnchorIntent::CollapsePreserveHeader => preserve_y.max(0.0),
            LayoutScrollAnchorIntent::ExpandRevealRegion => {
                let reveal_bottom_y = resolution.affected_region_bottom_y - self.state.viewport_extent.height;
                preserve_y.max(reveal_bottom_y).min(resolution.anchor_content_y).max(0.0)
            }
        };

        let base_y = desired_y.min(self.state.max_scroll().y);
        self.state.set_offset_y(base_y);
        self.smooth.jump_to_offset_y(base_y);

        let tail_slack_y = match transaction.intent {
            LayoutScrollAnchorIntent::CollapsePreserveHeader => (desired_y - base_y).max(0.0),
            LayoutScrollAnchorIntent::ExpandRevealRegion => 0.0,
        };

        self.active_layout_anchor = if tail_slack_y > 0.01 {
            Some(ActiveLayoutAnchorSlack {
                preserved_effective_y: desired_y,
                tail_slack_y,
            })
        } else {
            None
        };
    }

    #[cfg(test)]
    pub(crate) fn test_set_final_layout_anchor_metrics(&mut self, container_size: Size, viewport_extent: Size, content_extent: Size) {
        self.container_size = container_size;
        self.record_final_layout_anchor_container_size(container_size);
        self.state.set_viewport_extent(viewport_extent);
        self.state.set_content_extent(content_extent);
        self.state.clamp_offset_on_resize();
        self.sync_smooth_geometry_for_layout_anchor();
        self.smooth.clamp_offsets_on_resize();
        self.layout_anchor_metrics_finalized = true;
        self.reconcile_active_layout_anchor();
    }

    #[cfg(test)]
    pub(crate) fn test_tail_slack_y(&self) -> f32 {
        self.active_layout_anchor.map_or(0.0, |anchor| anchor.tail_slack_y)
    }

    #[cfg(test)]
    pub(crate) fn test_max_scroll_y(&self) -> f32 {
        self.state.max_scroll().y
    }

    #[cfg(test)]
    pub(crate) fn test_has_pending_layout_anchor(&self) -> bool {
        self.pending_layout_anchor.is_some()
    }

    #[cfg(test)]
    pub(crate) fn test_has_ordinary_anchor(&self) -> bool {
        self.state.anchor.is_some()
    }

    /// Stores a raw configured viewport preference for the ordinary layout path.
    ///
    /// The actual parent offer still constrains allocation; this is not an
    /// unconditionally fixed size. This builder does not validate dimensions,
    /// finalize scroll metrics or request layout.
    pub fn with_viewport_size(mut self, width: f32, height: f32) -> Self {
        self.configured_viewport = Some(Size::new(width, height));
        self
    }

    /// Selects whether scrollbar chrome participates in this instance's presentation.
    ///
    /// This does not disable content scrolling, qualified gestures or the configured
    /// axis flags, and performs no layout/invalidation by itself.
    pub fn with_scrollbars(mut self, show: bool) -> Self {
        self.show_scrollbars = show;
        self
    }

    /// Selects the existing overlay reveal policy for this instance.
    ///
    /// Only an actual policy change resets hold/alpha: auto-hide starts both at zero;
    /// legacy starts the normal hold and alpha one. Equal policy leaves those values
    /// intact. This builder does not change scroll geometry or input availability.
    pub fn with_scrollbar_reveal_policy(mut self, policy: ScrollAreaScrollbarRevealPolicy) -> Self {
        if self.scrollbar_reveal_policy != policy {
            self.scrollbar_reveal_policy = policy;
            (self.scrollbar_hide_timer, self.scrollbar_fade_alpha) =
                if self.auto_hides_scrollbars() { (0.0, 0.0) } else { (OVERLAY_SCROLLBAR_HIDE_DELAY_SECS, 1.0) };
        }

        self
    }

    /// Tests the existing auto-hide policy without changing reveal timers or alpha.
    pub(crate) fn auto_hides_scrollbars(&self) -> bool {
        self.scrollbar_reveal_policy == ScrollAreaScrollbarRevealPolicy::AutoHideOnScrollOrRailProximity
    }

    /// Configures the vertical scrollbar flag, initially true.
    ///
    /// The flag participates in existing layout/overflow/axis checks; it is not a
    /// universal disable switch for every scroll-input path.
    pub fn enable_vertical_scrollbar(mut self, enable: bool) -> Self {
        self.enable_scrollbar_v = enable;
        self
    }

    /// Configures the horizontal scrollbar flag, initially false.
    ///
    /// The flag participates in existing layout/overflow/axis checks; enabling it alone
    /// does not admit ordinary horizontal focus reveal or a new input policy.
    pub fn enable_horizontal_scrollbar(mut self, enable: bool) -> Self {
        self.enable_scrollbar_h = enable;
        self
    }

    /// Attaches a live-only shared X projection and cancels pending retained X.
    ///
    /// Delegates to [`set_horizontal_scroll_link`](Self::set_horizontal_scroll_link).
    /// It leaves Y continuity and existing anchors untouched; no layout or publication
    /// runs here. WidgetTree's projection-sync owner publishes actual visual X.
    pub fn with_horizontal_scroll_link(mut self, link: HorizontalScrollLink) -> Self {
        self.set_horizontal_scroll_link(link);
        self
    }

    /// Stores a live X link and clears only this host's pending retained-X flag.
    ///
    /// This does not restore X, cancel Y continuity, clear anchors or publish a value.
    /// The link remains a shared scalar, not a reactive subscription.
    pub fn set_horizontal_scroll_link(&mut self, link: HorizontalScrollLink) {
        self.horizontal_scroll_link = Some(link);
        self.pending_horizontal_restore = false;
    }

    /// Attaches sequential retained X through the existing HAL366 owner.
    ///
    /// Delegates to [`set_retained_horizontal_scroll_link`](Self::set_retained_horizontal_scroll_link).
    /// The first tight geometry clamps and settles X before its projection is published.
    /// Destroy the prior publisher before its replacement; independent Y pending state
    /// and convergence are preserved. This builder does not run layout.
    pub fn with_retained_horizontal_scroll_link(mut self, link: HorizontalScrollLink) -> Self {
        self.set_retained_horizontal_scroll_link(link);
        self
    }

    /// Replaces the X link with pending retained continuity and clears anchor intents.
    ///
    /// Clears the ordinary anchor/dirty state and local layout-anchor transaction/slack,
    /// then marks X restoration pending. Y's pending flag is preserved; first tight
    /// geometry owns restoration. Schedule layout through the existing owner.
    pub fn set_retained_horizontal_scroll_link(&mut self, link: HorizontalScrollLink) {
        self.state.clear_anchor();
        self.clear_layout_anchor();
        self.horizontal_scroll_link = Some(link);
        self.pending_horizontal_restore = true;
    }

    /// Attaches a retained Y coordinate for sequential ScrollArea lifetimes.
    ///
    /// Clears ordinary and layout-anchor state, stores the link and marks Y restoration
    /// pending without changing pending X. First tight geometry clamps and settles Y;
    /// a newer admitted scroll intent can cancel restoration. This is continuity,
    /// not live multi-surface synchronization or an automatic layout request.
    pub fn with_vertical_scroll_link(mut self, link: VerticalScrollLink) -> Self {
        self.state.clear_anchor();
        self.clear_layout_anchor();
        self.vertical_scroll_link = Some(link);
        self.pending_vertical_restore = true;
        self
    }

    /// Stores retained Y continuity after construction and retires anchor intents.
    ///
    /// Clears ordinary and local layout anchors, marks Y restoration pending and
    /// preserves pending X. The usual layout owner must supply final geometry;
    /// publication remains suppressed while Y restoration is pending.
    pub fn set_vertical_scroll_link(&mut self, link: VerticalScrollLink) {
        self.state.clear_anchor();
        self.clear_layout_anchor();
        self.vertical_scroll_link = Some(link);
        self.pending_vertical_restore = true;
    }

    /// Stores a shared local signal used to freeze X in the existing captured wheel path.
    ///
    /// Reading this Cell is not a reactive subscription or an all-input fence; it does
    /// not itself cancel gestures, change capture or schedule an update.
    pub fn with_horizontal_freeze(mut self, flag: Rc<Cell<bool>>) -> Self {
        self.horizontal_freeze = Some(flag);
        self
    }

    /// Returns current visual X from the presentation container.
    ///
    /// This does not substitute a pending retained-X coordinate or confirm publication.
    pub fn horizontal_scroll_offset(&self) -> f32 {
        self.smooth.visual_offset().0
    }

    /// Replaces cached separator centerlines in content-geometry coordinates.
    ///
    /// The post-layout compatibility projection supplies these values. This setter
    /// does not validate them or establish a pointer-routing owner.
    pub fn set_separator_hit_bands(&mut self, bands: Vec<f32>) {
        self.cached_separator_bands = bands;
    }

    /// Checks the retained compatibility separator band in content-geometry coordinates.
    ///
    /// This is not the canonical pointer-routing owner; conversion uses content offset
    /// and current visual X before the existing inclusive band test.
    #[allow(dead_code, reason = "Retained legacy separator-band geometry query; not part of pointer routing")]
    fn is_in_separator_hit_band(&self, local_x: f32) -> bool {
        // Convert from ScrollArea-local to geometry-origin.
        // Bands are in geometry-origin space (body-local). Subtract content_offset
        // to remove the child positioning offset, then add scroll to get content coords.
        let content_x = local_x - self.content_offset + self.horizontal_scroll_offset();

        self.cached_separator_bands
            .iter()
            .any(|&sep_x| (content_x - sep_x).abs() <= SEPARATOR_HIT_HALF_WIDTH)
    }

    /// Stores a group attachment on this surface for engine-owned linked coordination.
    ///
    /// Matching groups are enumerated by the engine; this builder neither registers
    /// membership elsewhere nor propagates or synchronizes offsets by itself.
    pub fn with_scroll_group(mut self, group: ScrollGroupId) -> Self {
        self.scroll_group = Some(group);
        self
    }

    /// Assigns or clears this surface's stored group attachment only.
    ///
    /// It does not reset the stored link token, clear anchors or publish an intent.
    pub fn set_scroll_group(&mut self, group: Option<ScrollGroupId>) {
        self.scroll_group = group;
    }

    /// Returns this surface's group attachment, without querying any registry.
    pub fn scroll_group(&self) -> Option<ScrollGroupId> {
        self.scroll_group
    }

    /// Receives a linked point unless its token is stored or competing scroll is blocked.
    ///
    /// Token equality is against this instance's stored value; there is no local frame
    /// clock/reset. After admission the token is stored and layout-anchor/retained
    /// intent is retired before ScrollState compares clamped coordinates. Ordinary
    /// anchor handling remains ScrollState's linked-offset behavior.
    ///
    /// Only a changed result synchronizes the presentation target and publishes Y.
    /// False therefore need not mean every local side effect was skipped; no intent
    /// is emitted or other surface mutated here.
    pub fn receive_linked_offset(&mut self, offset: Point, frame_token: u64) -> bool {
        // INV-LINK-LOOP-1: Refuse the stored token or currently blocked competing scroll.
        if self.link_frame_token == frame_token || self.scroll_intent_admission.blocks_competing_scroll() {
            return false;
        }

        self.link_frame_token = frame_token;
        self.retire_layout_anchor_for_scroll_intent();

        // Apply the linked point only after token storage and local-intent retirement.
        let changed = self.state.receive_linked_offset(offset);

        // Only a changed canonical result needs target synchronization and Y publication.
        if changed {
            // Sync target for frame-driven convergence
            let new_offset = self.state.logical_offset;
            self.smooth.set_target_offset((new_offset.x, new_offset.y));
            self.publish_vertical_scroll_position();
        }

        changed
    }

    /// Stores a supplied leader token without emitting an intent or consulting a clock.
    ///
    /// An equal token is subsequently suppressed by this instance's linked-offset receiver.
    pub fn mark_as_link_leader(&mut self, frame_token: u64) {
        self.link_frame_token = frame_token;
    }

    /// Returns the stored link token, not an observed engine frame number.
    pub fn link_frame_token(&self) -> u64 {
        self.link_frame_token
    }

    /// Stores an initial content-extent hint in canonical ScrollState only.
    ///
    /// The state setter can dirty an existing ordinary anchor when the extent changes,
    /// but does not clamp or finalize smooth geometry. Final layout uses the child's
    /// reported full logical extent, which can differ from realized bounds.
    pub fn with_content_size(mut self, width: f32, height: f32) -> Self {
        self.state.set_content_extent(Size::new(width, height));
        self
    }

    /// Set viewport size (test-only).
    ///
    /// SPEC-HAL-131A: Required for tests that configure ScrollArea after construction.
    ///
    /// SPEC-HAL-158B INV-DIRTY-SCROLL-1: This is a test-only API.
    /// Production code MUST NOT call this method.
    /// This method does NOT propagate dirty to the widget tree.
    #[cfg(any(test, feature = "test-harness"))]
    pub fn set_viewport_size(&mut self, size: Size) {
        self.state.set_viewport_extent(size);
    }

    /// Set content size (test-only).
    ///
    /// SPEC-HAL-131A: Required for tests that configure ScrollArea after construction.
    ///
    /// SPEC-HAL-158B INV-DIRTY-SCROLL-1: This is a test-only API.
    /// Production code MUST NOT call this method.
    /// This method does NOT propagate dirty to the widget tree.
    #[cfg(any(test, feature = "test-harness"))]
    pub fn set_content_size(&mut self, size: Size) {
        self.state.set_content_extent(size);
    }

    /// Extends content height through ScrollState, then reconciles any active tail slack.
    ///
    /// Forwards the original delta. After its debug assertion, the state adds
    /// `delta.max(0.0)`; with assertions disabled, negative and `NaN` inputs use
    /// that zero replacement. There is no all-build finite-value validation.
    /// Without active layout-anchor slack no smooth-geometry reconciliation runs;
    /// with it, geometry is resynchronized and reconciled. No tree layout is requested.
    ///
    /// # Panics
    /// A negative or `NaN` original delta panics in ScrollState when debug assertions
    /// are enabled.
    pub fn extend_content_height(&mut self, delta: f32) {
        self.state.extend_content_height(delta);

        // HAL352: Reconcile smooth geometry only while local tail slack is active.
        if self.active_layout_anchor.is_some() {
            self.sync_smooth_geometry_for_layout_anchor();
            self.reconcile_active_layout_anchor();
        }
    }

    /// Prepends height with the existing offset and active-preservation compensation.
    ///
    /// Applies delta.max(0.0) before updating active preserved effective Y and forwarding
    /// to ScrollState, then resynchronizes/reconciles active tail slack when present.
    /// It performs no automatic realization or resolver call.
    pub fn prepend_content_height(&mut self, delta: f32) {
        let delta = delta.max(0.0);

        // HAL352: Compensate the preserved effective coordinate before prepending content.
        if let Some(active) = &mut self.active_layout_anchor {
            active.preserved_effective_y += delta;
        }

        self.state.prepend_content_height(delta);

        // HAL352: Reconcile preserved Y against the new true extent after prepend.
        if self.active_layout_anchor.is_some() {
            self.sync_smooth_geometry_for_layout_anchor();
            self.reconcile_active_layout_anchor();
        }
    }

    /// Trims top content and compensates active preserved Y by the actually capped removal.
    ///
    /// First adjusts active preserved Y using `delta.max(0.0).min(current content
    /// height)`, then forwards the original delta to ScrollState. The state applies
    /// its existing `max(0.0)` and content-height cap after its debug assertion;
    /// no all-build finite-value validation is performed. Active slack is then
    /// resynchronized and reconciled. Anchor-target invalidation remains with the caller.
    ///
    /// # Panics
    /// A negative or `NaN` original delta panics when debug assertions are enabled.
    /// The active-preservation adjustment occurs before that assertion.
    pub fn trim_content_top(&mut self, delta: f32) {
        let applied = delta.max(0.0).min(self.state.content_extent.height);

        // HAL352: Subtract the actually removable amount from preserved effective Y.
        if let Some(active) = &mut self.active_layout_anchor {
            active.preserved_effective_y = (active.preserved_effective_y - applied).max(0.0);
        }

        self.state.trim_content_top(delta);

        // HAL352: Reconcile active slack after the state's existing trim operation.
        if self.active_layout_anchor.is_some() {
            self.sync_smooth_geometry_for_layout_anchor();
            self.reconcile_active_layout_anchor();
        }
    }

    /// Trims bottom content through ScrollState and reconciles active tail slack if present.
    ///
    /// Forwards the original delta. After its debug assertion, the state uses
    /// `delta.max(0.0).min(current content height)` and the existing selected-axis
    /// clamp; no all-build finite-value validation is performed. On return, active
    /// slack is resynchronized and reconciled when present. No ordinary-anchor
    /// resolution or realization/layout is scheduled.
    ///
    /// # Panics
    /// A negative or `NaN` original delta panics in ScrollState when debug assertions
    /// are enabled.
    pub fn trim_content_bottom(&mut self, delta: f32) {
        self.state.trim_content_bottom(delta);

        // HAL352: Reconcile active slack after bottom-range reduction.
        if self.active_layout_anchor.is_some() {
            self.sync_smooth_geometry_for_layout_anchor();
            self.reconcile_active_layout_anchor();
        }
    }

    /// Admits an absolute Y request and synchronizes its clamped presentation target.
    ///
    /// Refusal leaves this path unchanged. Admission cancels pending retained restores;
    /// a difference above 0.001 retires local layout-anchor intent. The state Y setter
    /// clears the ordinary anchor even for an equal numeric target. Visual position
    /// is not jumped here; equal targets are not a blanket no-op.
    pub fn scroll_to_y(&mut self, y: f32) {
        // Let the existing interaction-domain owner admit the request before local mutation.
        if !self.scroll_intent_admission.admit_scroll_intent() {
            return;
        }

        self.cancel_pending_retained_restore();
        let clamped = y.clamp(0.0, self.state.max_scroll().y);

        // Retire layout-anchor intent only for a meaningful clamped Y change.
        if (clamped - self.state.logical_offset.y).abs() > 0.001 {
            self.retire_layout_anchor_for_scroll_intent();
        }

        self.state.set_offset_y(y);

        // Sync target for frame-driven convergence
        let offset = self.state.logical_offset;
        self.smooth.set_target_offset((offset.x, offset.y));
        self.publish_vertical_scroll_position();
    }

    /// Admits absolute X/Y targets and immediately jumps visual projection to the clamped point.
    ///
    /// Admission cancels pending restores; a clamped difference above 0.001 on either
    /// axis retires layout-anchor intent. The state setter clears the ordinary anchor,
    /// and current Y is published. Even equal coordinates retain these admitted
    /// side effects; this method does not request tree layout or paint itself.
    pub fn scroll_to(&mut self, x: f32, y: f32) {
        // Let the existing interaction-domain owner admit the request first.
        if !self.scroll_intent_admission.admit_scroll_intent() {
            return;
        }

        self.cancel_pending_retained_restore();
        let max = self.state.max_scroll();
        let clamped = Point::new(x.clamp(0.0, max.x), y.clamp(0.0, max.y));

        // Retire layout-anchor intent only when either clamped axis changes beyond tolerance.
        if (clamped.x - self.state.logical_offset.x).abs() > 0.001 || (clamped.y - self.state.logical_offset.y).abs() > 0.001 {
            self.retire_layout_anchor_for_scroll_intent();
        }

        self.state.set_offset(Point::new(x, y));

        let offset = self.state.logical_offset;
        self.smooth.set_target_offset((offset.x, offset.y));
        self.smooth.jump_to_offset((offset.x, offset.y));
        self.publish_vertical_scroll_position();
    }

    /// Admits Y and jumps the full visual pair to the current canonical X/Y point.
    ///
    /// This uses the current base X as well as clamped Y. Admission cancels pending
    /// restores; a Y difference above 0.001 retires layout-anchor intent, and the state
    /// Y setter clears the ordinary anchor. This differs from target-only
    /// [`scroll_to_y`](Self::scroll_to_y), including for equal numeric Y.
    pub fn jump_to_y(&mut self, y: f32) {
        // Let the existing interaction-domain owner admit the request first.
        if !self.scroll_intent_admission.admit_scroll_intent() {
            return;
        }

        self.cancel_pending_retained_restore();
        let clamped = y.clamp(0.0, self.state.max_scroll().y);

        // Retire layout-anchor intent only for the existing meaningful-Y test.
        if (clamped - self.state.logical_offset.y).abs() > 0.001 {
            self.retire_layout_anchor_for_scroll_intent();
        }

        self.state.set_offset_y(y);

        let offset = self.state.logical_offset;
        self.smooth.jump_to_offset((offset.x, offset.y));
        self.publish_vertical_scroll_position();
    }

    /// Returns canonical base target X, without substituting pending retained X.
    pub fn target_scroll_x(&self) -> f32 {
        self.state.logical_offset.x
    }

    /// Returns pending retained Y when present, otherwise canonical base target Y.
    ///
    /// A pending value is not clamped until its final-geometry restoration owner runs.
    pub fn target_scroll_y(&self) -> f32 {
        self.pending_retained_vertical_offset().unwrap_or(self.state.logical_offset.y)
    }

    /// Returns pending retained Y, otherwise current effective visual Y including active tail slack.
    ///
    /// This can differ from canonical base Y and the presentation target.
    pub fn visual_scroll_y(&self) -> f32 {
        self.pending_retained_vertical_offset().unwrap_or_else(|| self.effective_visual_scroll_y())
    }

    /// Reads canonical content height without adding transient layout-anchor tail slack.
    ///
    /// This query neither reconciles extents nor requests relayout.
    pub fn content_extent_height(&self) -> f32 {
        self.state.content_extent.height
    }

    /// Resolves and applies a content-rectangle reveal request through the existing owner.
    ///
    /// Ordinary viewports consider Y only; toolbar/document-strip profiles also consider
    /// X. Competing scroll admission, empty viewports and targets at least viewport
    /// extent minus 0.5 retain their existing refusal rules. Nearest uses a 4-unit margin;
    /// Start/End/Center use the existing alignment formula and scroll-domain clamp.
    ///
    /// If neither axis yields a target, nothing is retired. Otherwise anchor/retained
    /// intent is retired and the resulting presentation target is synchronized; this
    /// is not an unconditional visual jump or a guarantee of change on every request.
    pub fn resolve_reveal_rect(&mut self, rect: crate::core::math::RectF, align: crate::core::event::ScrollAlign) {
        let targets = self.reveal_targets(rect, align, false);
        self.apply_reveal_targets(targets);
    }

    /// Reveal a focus allocation relative to this nearest scroll owner's origin.
    /// Content-owned Y is already viewport-local; explicit content reveals keep
    /// their separate public contract above.
    pub(crate) fn resolve_focus_allocation(&mut self, rect: crate::core::math::RectF, align: crate::core::event::ScrollAlign) {
        let targets = self.reveal_targets(rect, align, true);
        self.apply_reveal_targets(targets);
    }

    fn reveal_targets(&self, rect: crate::core::math::RectF, align: crate::core::event::ScrollAlign, focus_allocation: bool) -> (Option<f32>, Option<f32>) {
        let target_y = self.reveal_scroll_target_on_axis(rect, align, false, focus_allocation && self.content_owns_vertical_translation);
        let target_x = (self.toolbar_axis.is_some() || self.document_strip_axis.is_some())
            .then(|| self.reveal_scroll_target_on_axis(rect, align, true, false))
            .flatten();
        (target_x, target_y)
    }

    fn apply_reveal_targets(&mut self, (target_x, target_y): (Option<f32>, Option<f32>)) {
        // No candidate on either admitted axis means no intent retirement.
        if target_x.is_none() && target_y.is_none() {
            return;
        }

        self.retire_layout_anchor_for_scroll_intent();

        // Apply a yielded Y target independently of X.
        if let Some(target) = target_y {
            self.state.set_offset_y(target);
        }

        // Only explicitly profiled viewports can yield a horizontal reveal target.
        if let Some(target) = target_x {
            self.state.set_offset_x(target);
        }

        let offset = self.state.logical_offset;
        self.smooth.set_target_offset((offset.x, offset.y));
        self.publish_vertical_scroll_position();
    }

    /// Reports pending restore/anchor or target-versus-visual geometry effects, not global idleness.
    pub(crate) fn has_geometry_scroll_effect(&self) -> bool {
        self.pending_horizontal_restore
            || self.pending_vertical_restore
            || self.pending_layout_anchor.is_some()
            || self.is_anchor_dirty()
            || self.smooth.visual_offset() != self.smooth.target_offset()
    }

    /// Predict the same allocated-focus target used by resolve_focus_allocation.
    pub(crate) fn focus_allocation_would_change_geometry(&self, rect: crate::core::math::RectF, align: crate::core::event::ScrollAlign) -> bool {
        let (target_x, target_y) = self.reveal_targets(rect, align, true);
        target_y.is_some_and(|target| target != self.effective_visual_scroll_y()) || target_x.is_some_and(|target| target != self.smooth.visual_offset().0)
    }

    /// Computes one admitted reveal target from current visible/domain geometry.
    ///
    /// Preserves empty/large-target refusal, nearest margin, profile axis selection
    /// and final range clamp; it performs no mutation.
    fn reveal_scroll_target_on_axis(
        &self,
        rect: crate::core::math::RectF,
        align: crate::core::event::ScrollAlign,
        horizontal: bool,
        viewport_relative: bool,
    ) -> Option<f32> {
        // Do not compute a competing reveal while the current scroll owner blocks it.
        if self.scroll_intent_admission.blocks_competing_scroll() {
            return None;
        }

        use crate::core::event::ScrollAlign;

        // The visible span excludes content-origin insets from the current scroll domain.
        // Ordinary reveal stays vertical; fit profiles explicitly request the other axis.
        let (start, extent, viewport, content_extent, current_scroll, max_scroll) = if horizontal {
            (rect.x, rect.width, self.state.viewport_extent.width, self.state.content_extent.width, self.smooth.visual_offset().0, self.state.max_scroll().x)
        } else {
            (
                rect.y,
                rect.height,
                self.state.viewport_extent.height,
                self.state.content_extent.height,
                self.effective_visual_scroll_y(),
                self.state.max_scroll().y,
            )
        };
        let visible_viewport_height = (viewport - 2.0 * self.content_offset).max(0.0);

        // Empty visible span or content has no reveal target.
        if visible_viewport_height <= 0.0 || content_extent <= 0.0 {
            return None;
        }

        // INV-REVEAL-FIT: Preserve position for a target at least the visible span
        // minus the existing 0.5 tolerance, rather than pinning a host-sized target to an edge.
        if extent >= visible_viewport_height - 0.5 {
            return None;
        }

        // Choose the existing alignment formula before applying the separate range clamp.
        let target_scroll = match align {
            ScrollAlign::Nearest => {
                // Reveal margin: breathing room so the focused widget doesn't
                // sit flush against the viewport edge after auto-scroll.
                let reveal_margin = 4.0;

                // Decide visibility locally for content-owned allocations. Do
                // not reconstruct a deep content Y only to subtract it again.
                let view_top = if viewport_relative { 0.0 } else { current_scroll };
                let view_bottom = view_top + visible_viewport_height;

                if start < view_top {
                    // Rect is above viewport: align top with margin
                    start - reveal_margin
                } else if start + extent > view_bottom {
                    // Rect is below viewport: align bottom with margin
                    start + extent - visible_viewport_height + reveal_margin
                } else {
                    // Already visible: no change
                    return None;
                }
            }
            ScrollAlign::Start => {
                // Use the leading content coordinate before the separate range clamp.
                start
            }
            ScrollAlign::End => {
                // Place the trailing edge against the visible span on this axis.
                start + extent - visible_viewport_height
            }
            ScrollAlign::Center => {
                // Center within the visible span before clamping to the scroll domain.
                start + (extent - visible_viewport_height) / 2.0
            }
        };

        // Clamp against the scroll domain, which is distinct from the visible reveal span.
        let clamped_scroll = if viewport_relative {
            // Only a necessary local delta becomes a target, against current
            // effective visual Y rather than an unfinished smooth-scroll target.
            (f64::from(current_scroll) + f64::from(target_scroll)).clamp(0.0, f64::from(max_scroll)) as f32
        } else {
            target_scroll.clamp(0.0, max_scroll)
        };
        Some(clamped_scroll)
    }

    /// Stores an admitted ordinary anchor with zero target offset and supplied viewport Y.
    ///
    /// Blocked competing scroll leaves it unchanged. Otherwise this retires local
    /// layout-anchor/retained intent, stores the caller's raw target identity/viewport Y
    /// and marks the ordinary anchor dirty. It does not resolve or validate that target;
    /// the post-layout owner later attempts placement. A later call replaces the intent.
    pub fn set_anchor_at_viewport_y(&mut self, target_id: u64, viewport_y: f32) {
        // Competing scroll ownership refuses anchor replacement before any retirement.
        if self.scroll_intent_admission.blocks_competing_scroll() {
            return;
        }

        self.retire_layout_anchor_for_scroll_intent();

        let anchor = ScrollAnchor::new(AnchorId::new(target_id), Point::new(0.0, 0.0), Point::new(0.0, viewport_y));
        self.state.set_anchor(anchor);
    }

    /// Hidden compatibility wrapper forwarding to set_anchor_at_viewport_y.
    ///
    /// Retains the same admission and replacement behavior; no resolution or new
    /// visibility is supplied by this wrapper.
    #[doc(hidden)]
    pub fn set_anchor_row(&mut self, row_id: u64, viewport_offset_y: f32) {
        self.set_anchor_at_viewport_y(row_id, viewport_offset_y);
    }

    /// Stores a group-attached linked anchor after current admission and axis checks.
    ///
    /// An attached group is required, but this method does not compare a passed group
    /// ID; the engine owns matching. Vertical/Horizontal intents zero the orthogonal
    /// anchor components; Both requires dual-axis support. Accepted input retires local
    /// layout-anchor/retained intent and sets the ordinary anchor dirty for later resolution.
    /// Missing target geometry remains with that resolver, not this setter.
    ///
    /// # Panics
    /// With debug assertions enabled, a missing group or incompatible axis panics;
    /// otherwise those paths return without applying the anchor. Competing scroll
    /// is refused first.
    pub fn set_linked_anchor(&mut self, anchor: ScrollAnchor, intent_axis: ScrollAxis) {
        // Current domain admission precedes group and axis qualification.
        if self.scroll_intent_admission.blocks_competing_scroll() {
            return;
        }

        // INV-LINK-CONTRACT-1: An anchor cannot be applied without a local group attachment.
        if self.scroll_group.is_none() {
            debug_assert!(false, "SPEC-HAL-133 Phase 2: set_linked_anchor called on ScrollArea without scroll_group");
            return;
        }

        // INV-LINK-CONTRACT-2: Check axis compatibility
        let supported_axis = self.supported_scroll_axis();
        let axis_compatible = match intent_axis {
            ScrollAxis::Vertical => {
                matches!(supported_axis, ScrollAxis::Vertical | ScrollAxis::Both)
            }
            ScrollAxis::Horizontal => {
                matches!(supported_axis, ScrollAxis::Horizontal | ScrollAxis::Both)
            }
            ScrollAxis::Both => matches!(supported_axis, ScrollAxis::Both),
        };

        // INV-LINK-CONTRACT-2: Refuse incompatible axes before retiring existing intent.
        if !axis_compatible {
            debug_assert!(false, "SPEC-HAL-133 Phase 2: set_linked_anchor axis mismatch: intent={:?}, supported={:?}", intent_axis, supported_axis);
            return;
        }

        self.retire_layout_anchor_for_scroll_intent();

        // Filter only the selected axis components; keep the caller's target identity.
        let filtered_anchor = match intent_axis {
            ScrollAxis::Vertical => ScrollAnchor::new(anchor.target_id, Point::new(0.0, anchor.target_offset.y), Point::new(0.0, anchor.viewport_offset.y)),
            ScrollAxis::Horizontal => ScrollAnchor::new(anchor.target_id, Point::new(anchor.target_offset.x, 0.0), Point::new(anchor.viewport_offset.x, 0.0)),
            ScrollAxis::Both => anchor,
        };

        // Linked and ordinary anchors enter the same existing dirty-anchor path.
        self.state.set_anchor(filtered_anchor);
        self.state.mark_anchor_dirty();
    }

    /// Classifies axis support from the two scrollbar flags, not current range or chrome visibility.
    ///
    /// Both flags yield Both; one enabled flag yields its axis. When both are disabled,
    /// the existing fallback is Vertical. This query does not qualify a gesture.
    pub fn supported_scroll_axis(&self) -> ScrollAxis {
        match (self.enable_scrollbar_v, self.enable_scrollbar_h) {
            (true, true) => ScrollAxis::Both,
            (true, false) => ScrollAxis::Vertical,
            (false, true) => ScrollAxis::Horizontal,
            (false, false) => ScrollAxis::Vertical, // Preserve the existing Vertical fallback.
        }
    }

    /// Clears the ordinary anchor and its dirty flag, preserving base offset and extents.
    ///
    /// Local layout-anchor transactions/slack and pending retained flags are not cleared here.
    pub fn clear_anchor(&mut self) {
        self.state.clear_anchor();
    }

    /// Tests only whether an ordinary ScrollState anchor is stored.
    ///
    /// This does not report local layout-anchor slack or pending retained continuity.
    pub fn has_anchor(&self) -> bool {
        self.state.anchor.is_some()
    }

    /// Forwards one raw ordinary-anchor jump to ScrollState and returns its success.
    ///
    /// The resolver is called once only when an anchor exists; failure preserves state.
    /// This wrapper does not synchronize visual projection, clear dirty demand or
    /// acquire phase authority. Engine placement retains its post-layout/pre-paint owner.
    pub fn jump_to_anchor(&mut self, resolver: &dyn AnchorResolver) -> bool {
        self.state.jump_to_anchor(resolver)
    }

    /// Hidden compatibility forwarder for an ordinary-anchor jump with optional clearing.
    ///
    /// Successful clear_after removes only the ordinary anchor, not its dirty flag.
    /// This does not synchronize visual projection or schedule a frame.
    #[doc(hidden)]
    pub fn resolve_and_jump_anchor(&mut self, resolver: &dyn AnchorResolver, clear_after: bool) -> bool {
        self.state.resolve_and_jump_anchor(resolver, clear_after)
    }

    /// Hidden intent-named wrapper retaining the ordinary anchor after a successful jump.
    ///
    /// Does not synchronize visual projection or clear the dirty flag by itself.
    #[doc(hidden)]
    pub fn jump_to_anchor_and_keep(&mut self, resolver: &dyn AnchorResolver) -> bool {
        self.resolve_and_jump_anchor(resolver, false)
    }

    /// Hidden intent-named wrapper clearing the ordinary anchor only after a successful jump.
    ///
    /// Failed resolution preserves it; visual synchronization and scheduling are not added.
    #[doc(hidden)]
    pub fn jump_to_anchor_and_clear(&mut self, resolver: &dyn AnchorResolver) -> bool {
        self.resolve_and_jump_anchor(resolver, true)
    }

    /// Resolves an ordinary anchor only when it exists and is dirty.
    ///
    /// Success retains the anchor, updates the scroll target and clears the dirty
    /// flag. Failure keeps the previous target and leaves the anchor dirty for
    /// another attempt. The visual offset advances separately during Update.
    pub fn resolve_anchor_if_needed(&mut self, resolver: &dyn AnchorResolver) {
        // Skip clean or absent anchors (SPEC-HAL-131A Stage 14, local INV-ANCHOR-RESOLVE-SCHED-2).
        if !self.state.is_anchor_dirty() {
            return;
        }

        // Only success retires this dirty cycle (SPEC-HAL-131A Stage 14, local INV-ANCHOR-RESOLVE-SCHED-2).
        if self.jump_to_anchor_and_keep(resolver) {
            // Layout already published the old target. Update needs the resolved one even if layout stays clean.
            // SPEC-HAL-131A INV-ANCHOR-RESOLVE-2 leaves the visual offset to the normal scroll update.
            let offset = self.state.logical_offset;
            self.smooth.set_target_offset((offset.x, offset.y));
            self.state.clear_anchor_dirty();
        }
    }

    /// Marks an existing ordinary anchor dirty without resolving or scheduling it.
    ///
    /// No anchor leaves the stored state helper's flag unchanged.
    pub fn mark_anchor_dirty(&mut self) {
        self.state.mark_anchor_dirty();
    }

    /// Returns whether the ordinary anchor exists and its dirty flag is set.
    pub fn is_anchor_dirty(&self) -> bool {
        self.state.is_anchor_dirty()
    }

    /// Explicitly dirties an existing ordinary anchor after item insertion.
    ///
    /// Does not resolve, clear the anchor, realize content or request layout by itself.
    pub fn on_items_inserted(&mut self) {
        self.state.mark_anchor_dirty();
    }

    /// Explicitly dirties an existing ordinary anchor after item removal.
    ///
    /// Does not infer target invalidation, clear it or invoke a resolver/layout cycle.
    pub fn on_items_removed(&mut self) {
        self.state.mark_anchor_dirty();
    }

    /// Explicitly dirties an existing ordinary anchor after item resizing.
    ///
    /// Does not resolve or schedule geometry; callers retain the mutation lifecycle.
    pub fn on_items_resized(&mut self) {
        self.state.mark_anchor_dirty();
    }

    /// Runs the engine's ordinary anchor hook after layout and before paint.
    ///
    /// Delegates to [`resolve_anchor_if_needed`](Self::resolve_anchor_if_needed).
    /// The hook updates the target on success without advancing the visual
    /// offset, scheduling itself or running another layout pass.
    pub fn post_layout_resolve_anchors(&mut self, resolver: &dyn AnchorResolver) {
        // The frame hands off after realization and before paint (SPEC-HAL-131A Stage 14, local INV-ANCHOR-PIPELINE-1).
        // Keep the dirty check in resolve_anchor_if_needed so a clean anchor never queries the resolver.
        self.resolve_anchor_if_needed(resolver);
    }

    /// Returns canonical base logical offset as stored.
    ///
    /// This excludes pending retained coordinates and active tail slack, and does not
    /// assert that ordinary-anchor resolution or visual convergence has completed.
    pub fn logical_offset(&self) -> Point {
        self.state.logical_offset
    }
}

impl Drop for ScrollArea {
    /// Publishes effective retained Y on destruction unless Y restoration is still pending.
    ///
    /// This neither publishes X nor revives an unconsumed retained coordinate.
    fn drop(&mut self) {
        self.publish_vertical_scroll_position();
    }
}

impl WidgetDowncast for ScrollArea {
    /// Returns this same instance for immutable type-erased widget access.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Returns this same instance for mutable type-erased widget access.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl DeferredWiring for ScrollArea {
    /// Reports empty-mode construction or an actually assigned ordinary Deferred reference.
    fn is_fully_wired(&self) -> bool {
        // Empty composition bypasses ordinary Deferred reads; normal content must be assigned.
        self.standalone_empty || self.content.is_set()
    }

    /// Seals structural wiring through the existing engine-controlled HAL154 lifecycle.
    ///
    /// Requires fully wired construction; empty mode deliberately skips sealing its
    /// unset Deferred reference. Normal mode retains Deferred's hard failure rules.
    /// This does not wire content or roll back a failed seal.
    fn seal(&mut self) {
        assert!(self.is_fully_wired(), "ScrollArea::seal called before fully wired (SPEC-HAL-154: wiring incomplete)");

        // Empty mode intentionally leaves Deferred unset; normal wiring retains its seal checks.
        if !self.standalone_empty {
            self.content.seal();
        }

        self.sealed = true;
    }

    /// Reads the host's structural seal flag without changing Deferred state.
    fn is_sealed(&self) -> bool {
        self.sealed
    }
}

// SPEC-HAL-268: Proximity scroll helpers
impl ScrollArea {
    /// Selects the existing Ctrl-double-tap or Alt-plus-Ctrl/Meta activation fact in precedence order.
    fn check_proximity_activation(&self, modifiers: &crate::core::event::Modifiers, ctrl_double_tap: bool) -> ProximityScrollSource {
        if ctrl_double_tap {
            return ProximityScrollSource::CtrlDoubleTap;
        }

        // The existing modifier path checks Alt plus Ctrl-or-Meta after double-tap precedence.
        if modifiers.alt && (modifiers.ctrl || modifiers.meta) {
            return ProximityScrollSource::ModifierCombo;
        }

        ProximityScrollSource::None
    }

    /// Applies the current activation-relative displacement with per-axis content/viewport ratios capped at 8.
    ///
    /// Stores clamped canonical targets and synchronizes presentation targets; it is
    /// not a newly adopted velocity/timing model for HAL268.
    fn apply_proximity_offset(&mut self) {
        let dx = self.proximity.cursor_pos.0 - self.proximity.anchor.0;
        let dy = self.proximity.cursor_pos.1 - self.proximity.anchor.1;

        let vw = self.state.viewport_extent.width;
        let vh = self.state.viewport_extent.height;
        let cw = self.state.content_extent.width;
        let ch = self.state.content_extent.height;

        // Cap ratio so large content doesn't cause teleportation.
        // Max ratio 8: 100px mouse displacement = 800px content scroll (~1.5 viewports).
        const MAX_RATIO: f32 = 8.0;
        let ratio_x = if vw > 0.0 { (cw / vw).min(MAX_RATIO) } else { 0.0 };
        let ratio_y = if vh > 0.0 { (ch / vh).min(MAX_RATIO) } else { 0.0 };

        let new_x = self.proximity.scroll_origin.0 + dx * ratio_x;
        let new_y = self.proximity.scroll_origin.1 + dy * ratio_y;

        let max_x = (cw - vw).max(0.0);
        let max_y = (ch - vh).max(0.0);
        let clamped_x = new_x.clamp(0.0, max_x);
        let clamped_y = new_y.clamp(0.0, max_y);

        self.state.logical_offset.x = clamped_x;
        self.state.logical_offset.y = clamped_y;

        // Synchronize the existing presentation target after canonical displacement.
        self.smooth.set_target_offset((clamped_x, clamped_y));
        self.publish_vertical_scroll_position();
    }

    /// Ends local proximity activity and its Drag/force-animation demand without restoring old geometry.
    fn deactivate_proximity_scroll(&mut self) {
        self.proximity.active = false;
        self.proximity.source = ProximityScrollSource::None;
        self.smooth.end_drag();
        self.smooth.set_force_animate(false);
    }
}

impl Widget for ScrollArea {
    /// Synchronizes theme scrollbar geometry and lays out the current ordinary or fit profile.
    ///
    /// Empty mode uses its existing finite child-stack branch. Ordinary fill passes
    /// finite measurement geometry to viewport-constrained content, records container
    /// allocation and finalizes canonical/presentation metrics only when both
    /// min/max differences are below 0.01. Fit profiles retain their exact tight check.
    /// Child allocation, clipping and occlusion-aware domains remain distinct; ordinary
    /// anchors resolve later at the post-layout/pre-paint owner.
    ///
    /// # Panics
    /// Ordinary unwired content and existing finite-geometry assertions retain their
    /// current failure behavior. The engine owns Deferred sealing before live layout.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        // INV-SCROLLBAR-GEOM-1: Resolve theme geometry here before input/paint
        // read the retained scrollbar configs.
        self.scrollbar_v.config.thickness = cx.theme.scrollbar_geom.thickness;
        self.scrollbar_v.config.corner_radius = cx.theme.scrollbar_geom.corner_radius;
        self.scrollbar_v.config.min_thumb_size = cx.theme.scrollbar_geom.min_thumb_size;
        // SPEC-HAL-096D INV-SCROLLBAR-HIT-1 (draft) describes the theme value copied into both hit configurations.
        self.scrollbar_v.config.hit_expansion = cx.theme.scrollbar_geom.hit_expansion;
        self.scrollbar_h.config.thickness = cx.theme.scrollbar_geom.thickness;
        self.scrollbar_h.config.corner_radius = cx.theme.scrollbar_geom.corner_radius;
        self.scrollbar_h.config.min_thumb_size = cx.theme.scrollbar_geom.min_thumb_size;
        self.scrollbar_h.config.hit_expansion = cx.theme.scrollbar_geom.hit_expansion;

        // INV-SCROLL-FINITE-MEASURE: An unbounded maximum is measurement
        // capability, not an allocated viewport extent. ScrollArea has no
        // intrinsic size on that axis, so retain the finite incoming minimum
        // until a bounded allocation pass arrives.
        let finite_extent = |min: f32, max: f32| {
            if max.is_finite() {
                max.max(0.0)
            } else if min.is_finite() {
                min.max(0.0)
            } else {
                0.0
            }
        };

        // Existing empty composition uses finite container geometry and stacks supplied children.
        if self.standalone_empty {
            let size = Size::new(finite_extent(constraints.min_width, constraints.max_width), finite_extent(constraints.min_height, constraints.max_height));
            self.container_size = size;

            if !children.is_empty() {
                let inner = Constraints::new(0.0, size.width, 0.0, f32::INFINITY);
                let mut total = 0.0_f32;

                for &child_id in children {
                    let child_size = cx.layout_child(child_id, inner);
                    cx.set_child_rect(child_id, RectF::new(0.0, total, size.width, child_size.height));
                    total += child_size.height;
                }

                let content = Size::new(size.width, total.max(size.height));
                return LayoutResult::new(size, content);
            }

            return LayoutResult::new(size, size);
        }

        // Read ordinary content only through its existing Deferred contract.
        let content = self.content.get();

        // HAL405: The explicitly selected toolbar profile owns its fit calculation.
        if let Some(axis) = self.toolbar_axis {
            return self.layout_toolbar_viewport(cx, constraints, content, axis);
        }

        // HAL420: Document-strip sizing remains a distinct profile.
        if let Some(axis) = self.document_strip_axis {
            return self.layout_document_strip(cx, constraints, content, axis);
        }

        // Ordinary final geometry uses the existing per-axis tightness tolerance.
        let is_tight_w = (constraints.min_width - constraints.max_width).abs() < 0.01;
        let is_tight_h = (constraints.min_height - constraints.max_height).abs() < 0.01;
        let is_final_pass = is_tight_w && is_tight_h;
        self.layout_anchor_metrics_finalized = is_final_pass;

        // Configured extents are preferences within this parent's actual offer.
        let requested_container = if let Some(config) = self.configured_viewport {
            Size::new(config.width.min(constraints.max_width), config.height.min(constraints.max_height))
        } else {
            Size::new(constraints.max_width, constraints.max_height)
        };
        let container_size =
            Size::new(finite_extent(constraints.min_width, requested_container.width), finite_extent(constraints.min_height, requested_container.height));

        // Child measurement uses the full container, independently of scrollbar occlusion.
        let content_viewport_size = container_size;

        // The provisional domain starts from retained overflow. Final settlement recomputes
        // current overflow without changing the child's ordinary layout offer.
        let bar_thickness = self.scrollbar_v.config.thickness;
        let hbar_occludes = self.enable_scrollbar_h && self.state.content_extent.width > container_size.width + 0.5;
        let vbar_occludes = self.enable_scrollbar_v && self.state.content_extent.height > container_size.height + 0.5;
        let mut domain_viewport = Size::new(
            container_size.width - if vbar_occludes { bar_thickness } else { 0.0 },
            container_size.height - if hbar_occludes { bar_thickness } else { 0.0 },
        );

        self.container_size = container_size;
        self.content_offset = 0.0;

        // Track old extents for drag cancellation check
        let old_content = self.state.content_extent;

        // Keep width finite and use the content owner's declared viewport-height requirement.
        // Nonvirtualizing vertical content may measure unbounded height; constrained content may not.
        // SPEC-HAL-131B INV-LAYOUT-AUTHORITY-1 passes the assigned viewport constraint to virtualizing content.
        let needs_bounded = cx.tree.needs_viewport_constraint(content);
        let max_h = if self.enable_scrollbar_v && !needs_bounded {
            f32::INFINITY
        } else if needs_bounded && !content_viewport_size.height.is_finite() {
            // INV-LIST-VIEWPORT-1: A child that declared needs_viewport_constraint = true
            // MUST NOT receive INFINITY as max_height. When our own incoming constraints
            // are unbounded (parent is measuring us — typical Flex measurement pass for a
            // flexible child), there is no viewport to give. Passing 0.0 yields a
            // degenerate viewport: virtualization returns zero visible rows, the body
            // performs no per-row materialization, and content_size is still computed
            // from total_count × row_height. The subsequent tight/final pass arrives
            // with proper constraints and the child lays out normally.
            //
            // Without this branch, virtualization is bypassed: at NODE_COUNT=100k the
            // body would materialize 10k+ disclosure widgets per measurement pass.
            0.0
        } else {
            content_viewport_size.height
        };

        let content_constraints = Constraints::new(0.0, content_viewport_size.width, 0.0, max_h);

        // HAL131A: Keep realization in normal child layout and anchor resolution after layout.
        // Pending retained axes can settle geometry through the existing child-layout hook.
        let retained_horizontal_offset = if is_final_pass { self.pending_retained_horizontal_offset() } else { None };
        let retained_vertical_offset = if is_final_pass { self.pending_retained_vertical_offset() } else { None };
        let content_owned_layout = is_final_pass && self.content_owns_vertical_translation;
        let mut settled_before_realization = false;

        let mut layout_content = |cx: &mut LayoutContext| {
            if retained_horizontal_offset.is_some() || retained_vertical_offset.is_some() {
                cx.layout_child_full_with_scroll_settlement(content, content_constraints, |extent| {
                    settled_before_realization = true;
                    self.finalize_scroll_geometry(container_size, extent, &mut domain_viewport, retained_horizontal_offset, retained_vertical_offset)
                })
            } else {
                cx.layout_child_full(content, content_constraints)
            }
        };

        let result = if content_owned_layout {
            cx.with_content_owned_vertical_translation(content, layout_content)
        } else {
            layout_content(cx)
        };

        // Use the child's full logical content extent, not only its realized allocation.
        let content_size = result.content_size;

        // INV-SA-GEOM-1: Content allocation must cover the finite child-facing viewport.
        let child_rect_height = result.size.height.max(content_viewport_size.height);
        let child_rect_width = result.size.width.max(content_viewport_size.width);

        debug_assert!(
            child_rect_height >= content_viewport_size.height - 0.01,
            "INV-SA-GEOM-1 VIOLATION: child_rect_height ({}) < content_viewport_size.height ({})",
            child_rect_height,
            content_viewport_size.height
        );

        cx.set_child_rect(content, RectF::new(0.0, 0.0, child_rect_width, child_rect_height));

        // Final range/offset/restoration commit waits for the tight pass.
        // Measurement still records its finite container and child allocation.
        if is_final_pass {
            if !settled_before_realization {
                self.finalize_scroll_geometry(container_size, content_size, &mut domain_viewport, retained_horizontal_offset, retained_vertical_offset);
            }

            // HAL086: Shrinking content retires stale captured-track state; growth retains the drag.
            self.retire_scrollbar_drags_after_shrink(old_content, content_size);
        }

        // A bounded parent allocation remains authoritative. During an
        // unbounded measurement pass, return the finite retained viewport
        // extent rather than leaking measurement capability into tree geometry.
        // If horizontal scrolling is enabled, only content width may overflow.
        let assigned_width = if constraints.max_width.is_finite() { constraints.max_width } else { container_size.width };
        let assigned_height = if constraints.max_height.is_finite() { constraints.max_height } else { container_size.height };

        // Verify that a bounded parent allocation remains the ordinary returned allocation.
        debug_assert!(
            !constraints.max_width.is_finite() || (assigned_width - constraints.max_width).abs() < 0.1,
            "ScrollArea: returned width ({}) must equal constraints.max_width ({})",
            assigned_width,
            constraints.max_width
        );

        // INV-SCROLL-DOMAIN-CLOSED: Check the final content-minus-domain range formula.
        #[cfg(debug_assertions)]
        if is_final_pass && content_viewport_size.height > 1.0 {
            let max_scroll = self.state.max_scroll();

            // Verify max_scroll formula: max_scroll_y = child_content - content_viewport_size
            // This equals (content_extent - viewport_extent) with expanded extents.
            let expected_max_y = (content_size.height - domain_viewport.height).max(0.0);

            debug_assert!(
                (max_scroll.y - expected_max_y).abs() < 0.01,
                "INV-SCROLL-DOMAIN-CLOSED VIOLATION: max_scroll.y ({}) != child_content ({}) - domain_viewport ({}).  \
                 Formula mismatch.",
                max_scroll.y,
                content_size.height,
                domain_viewport.height
            );
        }

        // Existing debug-only scroll-metric diagnostics.
        #[cfg(debug_assertions)]
        {
            if std::env::var_os("HAL_DEBUG_SCROLL").is_some() {
                let max_scroll = self.state.max_scroll();
                let logical_y = self.state.logical_offset.y;
                let vis_offset = self.smooth.visual_offset();
                let tgt_offset = self.smooth.target_offset();
                eprintln!(
                    "[HAL_DEBUG_SCROLL] ScrollArea layout: final={} c_min_h={:.1} c_max_h={:.1} viewport_h={:.1} content_h={:.1} max_y={:.1} logical_y={:.1} vis_y={:.1} tgt_y={:.1}",
                    if is_final_pass { 1 } else { 0 },
                    constraints.min_height,
                    constraints.max_height,
                    content_viewport_size.height,
                    content_size.height,
                    max_scroll.y,
                    logical_y,
                    vis_offset.1,
                    tgt_offset.1,
                );
            }
        }

        // INV-SCROLL-TIGHT-CONSTRAINTS: Keep the existing once-until-final warning latch
        // and its unchanged diagnostic emission condition.
        #[cfg(debug_assertions)]
        {
            // On final pass, clear the warning flag (state has been updated correctly)
            if is_final_pass {
                self.warned_no_tight_constraints = false;
            } else {
                // Check if content exceeds viewport and we haven't warned yet
                let content_exceeds_v = content_size.height > content_viewport_size.height + 0.5;
                let content_exceeds_h = self.enable_scrollbar_h && content_size.width > content_viewport_size.width + 0.5;

                if (content_exceeds_v || content_exceeds_h) && !self.warned_no_tight_constraints {
                    // Only warn if env var is set
                    if std::env::var_os("HAL_WARN_SCROLL_TIGHT_CONSTRAINTS").is_some() {
                        tracing::warn!(
                            "[INV-SCROLL-TIGHT-CONSTRAINTS] ScrollArea content exceeds viewport but no tight pass received. \
                             Scrolling will NOT work. Fix: Wrap ScrollArea in Flex/other parent that gives tight constraints. \
                             viewport_h={:.1} content_h={:.1} c_min_h={:.1} c_max_h={:.1} final={}",
                            content_viewport_size.height,
                            content_size.height,
                            constraints.min_height,
                            constraints.max_height,
                            if is_final_pass { 1 } else { 0 }
                        );
                    }
                    self.warned_no_tight_constraints = true;
                }
            }
        }

        // Return base logical scroll metadata; visual scene translation is queried separately.
        let offset = self.state.logical_offset;

        LayoutResult::scroll(Size::new(assigned_width, assigned_height), content_size, (offset.x, offset.y))
    }

    /// Emits no main-pass primitives.
    ///
    /// Tree traversal owns child painting, clipping and scroll translation. Scrollbar
    /// primitives belong to [`paint_overlay`](Self::paint_overlay), not this callback.
    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        // Main paint is intentionally empty; traversal and the overlay callback own output.
    }

    /// Paints existing scrollbar overlays when chrome and the selected reveal policy permit it.
    ///
    /// The shared bar painter derives geometry and registers its existing hit regions;
    /// this callback adds no child traversal or scroll-state mutation.
    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        // Paint scrollbars AFTER children so they render on top
        if self.show_scrollbars && (!self.auto_hides_scrollbars() || self.scrollbar_fade_alpha > 0.0) {
            self.paint_scrollbars(cx, rect, tree_widget_id);
        }
    }

    /// Handles the existing ordinary pointer, scrollbar and proximity routes.
    ///
    /// Preserves competing-scroll admission, overlay/phase shielding, captured drag
    /// continuation, local wheel/capture checks and hover behavior. Qualified direct
    /// Touch pan belongs to the separate gesture callbacks and existing engine routing;
    /// this method adds no substitute touch recognizer or capture authority.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        match event {
            Event::Pointer(pe) => {
                let competing_scroll = self.scroll_intent_admission.blocks_competing_scroll();

                // Existing domain admission precedes new presses or wheel work.
                if competing_scroll && matches!(pe.kind, PointerEventKind::Down | PointerEventKind::Scroll { .. }) {
                    return false;
                }

                // A descendant overlay is logically parented through this
                // ScrollArea, but it is not part of the covered scroll surface.
                // ScrollArea-owned scrollbar overlays arrive in Target phase.
                if cx.pointer_route_is_overlay() && phase != EventPhase::Target {
                    if phase == EventPhase::Capture
                        && pe.kind == PointerEventKind::Move
                        && pe.pointer_type != PointerType::Touch
                        && self.clear_scrollbar_rail_hover()
                    {
                        cx.invalidate_paint();
                    }
                    return false;
                }

                // DEBUG: Trace scrollbar interaction
                #[cfg(debug_assertions)]
                {
                    let v_drag = self.scrollbar_v.dragging;
                    let h_drag = self.scrollbar_h.dragging;
                    if v_drag || h_drag || matches!(pe.kind, PointerEventKind::Down) {
                        tracing::debug!(
                            "[SCROLLAREA] handle_event: phase={:?} kind={:?} v_drag={} h_drag={} local_pos=({:.1}, {:.1})",
                            phase,
                            pe.kind,
                            v_drag,
                            h_drag,
                            pe.local_pos.0,
                            pe.local_pos.1
                        );
                    }
                }

                // Continue local drag state before phase-based new-press routing.
                if self.scrollbar_v.dragging || self.scrollbar_h.dragging {
                    match pe.kind {
                        PointerEventKind::Move => {
                            #[cfg(debug_assertions)]
                            tracing::debug!("[SCROLLAREA] Drag continuation: handling Move");
                            return self.handle_scrollbar_drag(cx, pe);
                        }
                        PointerEventKind::Up => {
                            // SPEC-HAL-131A: End drag mode
                            #[cfg(debug_assertions)]
                            tracing::debug!("[SCROLLAREA] Drag continuation: handling Up");
                            self.finish_scrollbar_drag();
                            if self.auto_hides_scrollbars() {
                                self.observe_scrollbar_rail(cx, pe);
                            } else {
                                cx.invalidate_paint();
                            }

                            return true;
                        }
                        _ => {}
                    }
                }

                // Existing proximity movement runs before ordinary bubble refusal.
                if let PointerEventKind::Move = pe.kind {
                    // Active proximity scroll: update position and check deactivation
                    if self.proximity.active {
                        let previous = self.state.logical_offset;
                        self.proximity.cursor_pos = (pe.local_pos.0, pe.local_pos.1);
                        self.apply_proximity_offset();
                        self.notify_scroll_input(cx, previous);
                        cx.request_cursor(crate::core::event::CursorIcon::Hidden);

                        // Check modifier release for modifier-activated modes
                        if matches!(self.proximity.source, ProximityScrollSource::CtrlDoubleTap | ProximityScrollSource::ModifierCombo) {
                            let source = self.check_proximity_activation(&pe.modifiers, cx.ctrl_double_tap_active());
                            if source == ProximityScrollSource::None {
                                // Modifiers released — deactivate
                                cx.request_cursor(crate::core::event::CursorIcon::Default);
                                cx.release_pointer();
                                self.deactivate_proximity_scroll();
                            }
                        }
                    }
                    // Not active: check for new activation (only when no capture held)
                    else if !cx.has_pointer_capture() && !competing_scroll {
                        let source = self.check_proximity_activation(&pe.modifiers, cx.ctrl_double_tap_active());
                        if source != ProximityScrollSource::None {
                            self.retire_layout_anchor_for_scroll_intent();
                            self.proximity.active = true;
                            self.proximity.source = source;
                            self.proximity.anchor = (pe.local_pos.0, pe.local_pos.1);
                            self.proximity.scroll_origin = (self.state.logical_offset.x, self.state.logical_offset.y);
                            self.proximity.cursor_pos = (pe.local_pos.0, pe.local_pos.1);
                            self.smooth.begin_drag();
                            self.smooth.set_force_animate(true);
                            cx.capture_pointer(crate::core::event::PointerButton::Auxiliary);
                            cx.request_cursor(crate::core::event::CursorIcon::Hidden);
                        }
                    }
                }

                // Activate only the existing Auxiliary-button proximity path.
                if let PointerEventKind::Down = pe.kind {
                    if pe.button == Some(crate::core::event::PointerButton::Auxiliary) && !cx.has_pointer_capture() && !self.proximity.active {
                        self.retire_layout_anchor_for_scroll_intent();
                        self.proximity.active = true;
                        self.proximity.source = ProximityScrollSource::MiddleMouse;
                        self.proximity.anchor = (pe.local_pos.0, pe.local_pos.1);
                        self.proximity.scroll_origin = (self.state.logical_offset.x, self.state.logical_offset.y);
                        self.proximity.cursor_pos = (pe.local_pos.0, pe.local_pos.1);
                        self.smooth.begin_drag();
                        self.smooth.set_force_animate(true);
                        cx.capture_pointer(crate::core::event::PointerButton::Auxiliary);
                        return true;
                    }
                }

                // Finish only the matching Auxiliary-button local proximity mode.
                if let PointerEventKind::Up = pe.kind {
                    if pe.button == Some(crate::core::event::PointerButton::Auxiliary)
                        && self.proximity.active
                        && self.proximity.source == ProximityScrollSource::MiddleMouse
                    {
                        cx.request_cursor(crate::core::event::CursorIcon::Default);
                        cx.release_pointer();
                        self.deactivate_proximity_scroll();
                        return true;
                    }
                }

                // Ordinary scrollbar presses enter through the existing Target-phase route.
                // (SceneNode::ScrollbarV/H makes ScrollArea the hit target when clicking scrollbars)
                if phase == EventPhase::Target {
                    if let PointerEventKind::Down = pe.kind {
                        #[cfg(debug_assertions)]
                        tracing::debug!("[SCROLLAREA] Target phase Down: calling handle_scrollbar_down");
                        if self.handle_scrollbar_down(cx, pe) {
                            if !self.auto_hides_scrollbars() {
                                cx.invalidate_paint();
                            }
                            #[cfg(debug_assertions)]
                            tracing::debug!("[SCROLLAREA] handle_scrollbar_down returned true, v_drag={}", self.scrollbar_v.dragging);

                            return true;
                        }
                    }
                }

                // Scrollbar interactions are handled above. At this point ScrollArea
                // leaves bubbled pointer events unconsumed. Ancestors decide hover and
                // resize admission with their own geometry and existing capture, phase
                // and button checks.
                if phase == EventPhase::Bubble {
                    match pe.kind {
                        // Ancestors can inspect movement for hover.
                        PointerEventKind::Move => {
                            return false;
                        }
                        // Ancestors qualify presses for resize.
                        PointerEventKind::Down => {
                            return false;
                        }
                        _ => {
                            return false;
                        }
                    }
                }

                match pe.kind {
                    PointerEventKind::Scroll { delta_x, delta_y } => {
                        // This existing local wheel branch requires pointer capture.
                        if !cx.has_pointer_capture() {
                            return false;
                        }

                        // SHIFT+scroll: swap axes for horizontal scrolling.
                        // Standard platform behavior (Windows, macOS).
                        // Only swap when delta_x is zero (pure vertical input).
                        let (delta_x, delta_y) = if pe.modifiers.shift && delta_x == 0.0 { (delta_y, 0.0) } else { (delta_x, delta_y) };

                        // INV-RESIZE-HSCROLL-2: Zero delta_x when horizontal scroll is frozen
                        // (e.g., during column resize drag).
                        let frozen = self.horizontal_freeze.as_ref().map_or(false, |f| f.get());
                        let effective_delta_x = if frozen { 0.0 } else { delta_x };

                        // SPEC-HAL-131A: Use scroll_by for incremental scroll
                        self.retire_layout_anchor_for_scroll_intent();

                        let previous = self.state.logical_offset;
                        self.state.scroll_by(Point::new(-effective_delta_x, -delta_y));

                        // Mirror canonical target before the existing platform-specific selected-axis settlement.
                        let offset = self.state.logical_offset;
                        self.smooth.set_target_offset((offset.x, offset.y));
                        self.settle_native_user_scroll_input(cx, effective_delta_x != 0.0, delta_y != 0.0);
                        self.publish_vertical_scroll_position();
                        self.notify_scroll_input(cx, previous);

                        if !self.auto_hides_scrollbars() {
                            self.scrollbar_activity = true;
                        }

                        true
                    }
                    PointerEventKind::Move => {
                        // INV-HOVER-FORWARD-NO-CAPTURE: Do not forward during capture.
                        // Scrollbar drag is checked above (line 1335); this checks child capture.
                        if self.auto_hides_scrollbars() {
                            if matches!(phase, EventPhase::Capture | EventPhase::Target) {
                                self.observe_scrollbar_rail(cx, pe);
                            }
                        } else if self.show_scrollbars && self.update_scrollbar_hover(Point::new(pe.local_pos.0, pe.local_pos.1), self.container_size) {
                            cx.invalidate_paint();
                        }

                        if cx.has_pointer_capture() {
                            return true; // Keep captured movement local after updating scrollbar hover.
                        }

                        false // Leave uncaptured movement available to ancestors.
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// Returns the same per-instance widget identity used by the retained tree.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Clears eligible rail hover and ends local proximity mode on hover leave.
    ///
    /// This path does not request a cursor or release pointer capture; their existing
    /// lifecycle owners remain separate.
    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        // Invalidate paint only when eligible local rail hover actually changes.
        if self.clear_scrollbar_rail_hover() {
            cx.invalidate_paint();
        }

        // End active proximity mode here without requesting cursor or capture changes.
        if self.proximity.active {
            self.deactivate_proximity_scroll();
        }
    }

    /// Ends local scrollbar/proximity state after the existing qualified capture cancellation.
    ///
    /// Invalidates paint only when those local modes were active. The caller retains
    /// pointer/reason custody; this body does not replace direct-touch pan cancellation.
    fn on_pointer_capture_cancel(&mut self, cx: &mut EventContext, _pointer: crate::core::event::PointerId, _reason: crate::core::event::CancellationReason) {
        let thumb_dragging = self.scrollbar_v.dragging || self.scrollbar_h.dragging;
        let proximity_active = self.proximity.active;

        // End any local scrollbar drag through its existing terminal helper.
        if thumb_dragging {
            self.finish_scrollbar_drag();
        }

        // End local proximity activity independently of scrollbar state.
        if proximity_active {
            self.deactivate_proximity_scroll();
        }

        // Invalidate only when at least one interrupted local mode was active.
        if thumb_dragging || proximity_active {
            cx.invalidate_paint();
        }
    }

    /// Declares the container hit-testable; actual clipping, availability and routing remain external.
    fn hit_testable(&self) -> bool {
        true
    }

    /// Publishes retained Y and advances existing scrollbar hold/fade state.
    ///
    /// Auto-hide delegates to its local reveal updater. Legacy activity/hover/drag
    /// holds alpha one; subsequent time decrements hold then fade. Only the existing
    /// changed-alpha path invalidates paint. Visual-offset advancement and X publication
    /// remain with their separate tree owners.
    fn update(&mut self, dt: f32, cx: &mut UpdateContext) {
        self.publish_vertical_scroll_position();

        if self.auto_hides_scrollbars() {
            self.update_scrollbar_reveal(dt, cx);
            return;
        }

        let previous_alpha = self.scrollbar_fade_alpha;

        // Keep the existing timing while the scrollbar is revealed, hovered or dragged.
        if std::mem::take(&mut self.scrollbar_activity)
            || self.scrollbar_v.state != ScrollbarState::Normal
            || self.scrollbar_h.state != ScrollbarState::Normal
            || self.scrollbar_v.dragging
            || self.scrollbar_h.dragging
        {
            self.scrollbar_hide_timer = OVERLAY_SCROLLBAR_HIDE_DELAY_SECS;
            self.scrollbar_fade_alpha = 1.0;
        } else if self.scrollbar_hide_timer > 0.0 {
            self.scrollbar_hide_timer -= dt;
        } else if self.scrollbar_fade_alpha > 0.0 {
            self.scrollbar_fade_alpha = (self.scrollbar_fade_alpha - dt / SCROLLBAR_FADE_SECS).max(0.0);
        }

        // Only an actual alpha change can invalidate this legacy fade projection.
        if self.scrollbar_fade_alpha != previous_alpha {
            let (vertical, horizontal) = self.overflowing_scrollbar_axes();
            if vertical || horizontal {
                cx.invalidate_paint();
            }
        }
    }

    /// Reports local scrollbar activity/hold/fade Update demand under the selected policy.
    ///
    /// This is not a complete global idle, anchor-resolution, smooth-scroll or kinetic
    /// work predicate, and it does not schedule an update itself.
    fn needs_update(&self) -> bool {
        if !self.auto_hides_scrollbars() {
            // An unchanged hold still counts down without invalidating the scene.
            return self.scrollbar_activity || self.scrollbar_hide_timer > 0.0 || self.scrollbar_fade_alpha > 0.0;
        }

        let axes = self.overflowing_scrollbar_axes();
        (axes.0 || axes.1) && (self.scrollbar_activity || (self.scrollbar_fade_alpha > 0.0 && !self.scrollbar_engaged(axes)))
    }

    /// Names this concrete widget for existing diagnostics without changing its identity.
    fn debug_type_name(&self) -> &'static str {
        "ScrollArea"
    }

    /// Returns the origin-zero local child clip, subtracting only fit-profile clearance.
    ///
    /// Uses container geometry rather than the occlusion-reduced scroll-domain extent.
    /// Ordinary content-origin offsets therefore do not create a frozen clip gutter.
    fn clip_bounds(&self) -> Option<RectF> {
        // INV-VIEWPORT-ORIGIN-ZERO: Child clipping excludes only fit-profile clearance.
        Some(RectF::new(
            0.0,
            0.0,
            (self.container_size.width - self.toolbar_clearance.width).max(0.0),
            (self.container_size.height - self.toolbar_clearance.height).max(0.0),
        ))
    }

    /// Declares no additional rounded child clip; the rectangular boundary remains.
    fn clip_bounds_rounded(&self) -> Option<crate::core::paint::RoundedCorners> {
        None
    }

    /// Returns visual scene translation, with active tail slack added to ordinary Y.
    ///
    /// Content-owned vertical translation returns visual X and zero Y instead. This
    /// flag does not implement the content's own subtraction. The callback publishes no
    /// link value; WidgetTree's projection-sync owner publishes X outside this query.
    fn scroll_offset(&self) -> Option<(f32, f32)> {
        // Read the current visual projection; effective Y can additionally carry local tail slack.
        let offset = self.smooth.visual_offset();

        // WidgetTree publishes shared X outside this query.
        // Content-owned Y suppresses only the scene component, not the content's own obligations.
        if self.content_owns_vertical_translation {
            return Some((offset.0, 0.0));
        }

        Some((offset.0, self.effective_visual_scroll_y()))
    }

    /// Declares scroll participation without deciding an event's actual admission or axis.
    fn wants_scroll(&self) -> bool {
        true
    }

    /// Declares the existing Scroll gesture candidate family for engine arbitration.
    fn gesture_surface(&self) -> &'static [GestureKind] {
        &[GestureKind::Scroll]
    }

    /// Declares gesture-only direct-touch scroll participation under HAL396's engine qualification.
    fn accepts_touch_scroll_gesture(&self) -> bool {
        true
    }

    /// Tests only locked-axis support and strictly positive current range for a touch request.
    ///
    /// Horizontal requires its enabled flag; vertical uses the existing supported-axis
    /// classification, including its fallback. Any is refused. The supplied qualified
    /// motion is not independently revalidated here.
    fn touch_scroll_intent(&self, _motion: QualifiedTouchMotion, axis: GestureAxis) -> bool {
        let max = self.state.max_scroll();
        match axis {
            GestureAxis::Horizontal => self.enable_scrollbar_h && max.x > 0.0,
            GestureAxis::Vertical => self.supported_scroll_axis() != ScrollAxis::Horizontal && max.y > 0.0,
            GestureAxis::Any => false,
        }
    }

    /// Starts local pan state only for a Scroll commit carrying qualified touch motion.
    ///
    /// Snapshots cancellation intent and movement samples, reads effective visible
    /// position before retiring the affected retained/layout intent, clears the ordinary
    /// anchor and applies the acquiring displacement once. Existing engine owners
    /// retain winner, capture and interaction-domain qualification.
    fn on_gesture_commit(&mut self, cx: &mut EventContext, kind: GestureKind) {
        // HAL396: Only the committed Scroll kind can start this local pan.
        if kind != GestureKind::Scroll {
            return;
        }

        // Require the existing qualified touch-motion payload before recording state.
        let Some(motion) = cx.touch_scroll_motion() else {
            return;
        };

        let original_offset = match motion.axis {
            GestureAxis::Horizontal => self.state.logical_offset.x,
            GestureAxis::Vertical => self.target_scroll_y(),
            GestureAxis::Any => unreachable!("HAL-396 locks the selected axis"),
        };

        self.touch_scroll = Some(TouchScroll {
            press: motion.press,
            axis: motion.axis,
            original_offset,
            original_anchor: self.state.anchor,
            samples: {
                let mut samples = TouchScrollSamples::default();
                samples.record(motion.axis, motion.sample.origin_time, motion.sample.origin);
                samples.record(motion.axis, motion.sample.previous_time, motion.sample.previous);
                samples.record(motion.axis, motion.sample.time, motion.sample.position);
                samples
            },
        });
        // Sample the effective visible offset before retiring anchor tail slack.
        let previous = self.touch_scroll_visual_offset();
        if motion.axis == GestureAxis::Vertical {
            self.clear_layout_anchor();
            self.pending_vertical_restore = false;
        } else {
            self.pending_horizontal_restore = false;
        }
        self.state.clear_anchor();

        self.apply_touch_scroll_motion(cx, motion, previous);
    }

    /// Applies only motion matching the stored touch press and locked axis.
    ///
    /// Records the delivered sample and settles its movement. A matching release can
    /// request kinetic continuation from the existing velocity/bounds checks; creating
    /// local motion does not itself grant the domain lease, which later advancement checks.
    fn on_touch_scroll_motion(&mut self, cx: &mut EventContext) {
        let Some(motion) = cx.touch_scroll_motion() else {
            return;
        };

        // HAL396: A delivered sample must match the stored press and locked axis.
        // SPEC-HAL-128 INV-GA6 keeps delivered Touch pan motion on its committed axis under SPEC-HAL-396.
        let Some(pan) = self.touch_scroll.as_mut().filter(|pan| pan.press == motion.press && pan.axis == motion.axis) else {
            return;
        };

        pan.samples.record(motion.axis, motion.sample.time, motion.sample.position);
        self.apply_touch_scroll_motion(cx, motion, self.touch_scroll_visual_offset());

        // HAL399: Only the matching release can request kinetic continuation.
        if motion.is_release {
            let pan = self.touch_scroll.take().expect("matching direct pan");

            if let Some(velocity) = pan.samples.release_velocity(motion.sample.time) {
                let origin = TouchScrollSamples::axis_position(motion.axis, self.touch_scroll_visual_offset());
                let maximum = TouchScrollSamples::axis_position(motion.axis, self.state.max_scroll());

                // Continue only when current bounds permit travel in the release direction.
                if (velocity < 0.0 && origin > 0.0) || (velocity > 0.0 && origin < maximum) {
                    self.kinetic_touch_scroll = Some(KineticTouchScroll {
                        press: motion.press,
                        axis: motion.axis,
                        released_at: motion.sample.time,
                        origin,
                        velocity,
                    });
                    cx.request_kinetic_scroll();
                }
            }
        }
    }

    /// Restores cancellation intent only for the matching qualified Scroll pan.
    ///
    /// Clamps the snapshotted axis intent against current geometry and restores a saved
    /// ordinary anchor when present. Does not restore obsolete extents, start inertia
    /// or cancel another contact.
    fn on_gesture_cancel(&mut self, cx: &mut EventContext, kind: GestureKind) {
        if kind == GestureKind::Scroll && self.touch_scroll.as_ref().is_some_and(|pan| Some(pan.press) == cx.touch_gesture_press()) {
            // SPEC-HAL-128 INV-GS7 restores the cancelled pan's saved scroll intent.
            let pan = self.touch_scroll.take().expect("same qualified pan");
            self.jump_touch_scroll(cx, pan.axis, pan.original_offset, self.touch_scroll_visual_offset());

            // Restore only a saved ordinary-anchor intent; retain current geometry.
            if let Some(anchor) = pan.original_anchor {
                self.state.set_anchor(anchor);
            }
        }
    }

    /// Exposes the existing presentation container immutably to the owning tree updater.
    fn scroll_container(&self) -> Option<&ScrollContainer> {
        Some(&self.smooth)
    }

    /// Exposes the same presentation container mutably to the existing tree owner.
    fn scroll_container_mut(&mut self) -> Option<&mut ScrollContainer> {
        Some(&mut self.smooth)
    }

    /// Reports dirty ordinary-anchor demand for HAL078B's existing transition conflict check.
    ///
    /// This is the ScrollState predicate, not an inventory of every local layout-anchor
    /// or retained-restore effect.
    fn has_pending_anchor_resolution(&self) -> bool {
        self.state.is_anchor_dirty()
    }

    /// Exposes this host's DeferredWiring interface to engine-controlled sealing.
    fn deferred_wiring_mut(&mut self) -> Option<&mut dyn crate::core::deferred_wiring::DeferredWiring> {
        Some(self)
    }

    /// Exposes the same wiring state immutably for existing lifecycle guard checks.
    fn deferred_wiring(&self) -> Option<&dyn crate::core::deferred_wiring::DeferredWiring> {
        Some(self)
    }
}

impl ScrollArea {
    /// Derives visible overflow axes from chrome/axis flags and current scrollbar owner tests.
    fn scrollbar_axes_for(&self, content: Size, viewport: Size) -> (bool, bool) {
        (
            self.show_scrollbars && self.enable_scrollbar_v && self.scrollbar_v.is_visible(content.height, viewport.height),
            self.show_scrollbars && self.enable_scrollbar_h && self.scrollbar_h.is_visible(content.width, viewport.width),
        )
    }

    /// Queries overflow against canonical content and scroll-domain viewport extents.
    fn overflowing_scrollbar_axes(&self) -> (bool, bool) {
        self.scrollbar_axes_for(self.state.content_extent, self.state.viewport_extent)
    }

    /// The admitted vertical track, independent of its current fade opacity.
    pub(crate) fn prepared_content_trailing_clearance(&self, container: Size) -> f32 {
        self.scrollbar_layouts(container)
            .0
            .map_or(0.0, |layout| layout.track.width.max(0.0).min(container.width.max(0.0)))
    }

    /// Tests engagement only for bars admitted by the supplied overflow-axis pair.
    fn scrollbar_engaged(&self, (vertical, horizontal): (bool, bool)) -> bool {
        (vertical && self.scrollbar_v.state != ScrollbarState::Normal) || (horizontal && self.scrollbar_h.state != ScrollbarState::Normal)
    }

    /// Updates auto-hide hold/fade and clears stale non-drag hover on absent bars.
    ///
    /// Activity/engagement refreshes the existing hold; elapsed remainder drives fade.
    /// Only an alpha change invalidates paint.
    fn update_scrollbar_reveal(&mut self, dt: f32, cx: &mut UpdateContext) {
        let previous_alpha = self.scrollbar_fade_alpha;
        let (vertical, horizontal) = self.overflowing_scrollbar_axes();
        let activity = std::mem::take(&mut self.scrollbar_activity);

        // Clear absent vertical-bar hover only when it is not dragging.
        if !vertical && !self.scrollbar_v.dragging {
            self.scrollbar_v.state = ScrollbarState::Normal;
        }

        // Apply the same independent absence check to horizontal-bar hover.
        if !horizontal && !self.scrollbar_h.dragging {
            self.scrollbar_h.state = ScrollbarState::Normal;
        }

        // No overflowing bar means no visible hold/fade demand.
        if !vertical && !horizontal {
            self.scrollbar_hide_timer = 0.0;
            self.scrollbar_fade_alpha = 0.0;
        } else if activity || self.scrollbar_engaged((vertical, horizontal)) {
            self.scrollbar_hide_timer = OVERLAY_SCROLLBAR_HIDE_DELAY_SECS;
            self.scrollbar_fade_alpha = 1.0;
        } else if previous_alpha > 0.0 {
            let fade_dt = (dt - self.scrollbar_hide_timer).max(0.0);
            self.scrollbar_hide_timer = (self.scrollbar_hide_timer - dt).max(0.0);
            self.scrollbar_fade_alpha = (previous_alpha - fade_dt / SCROLLBAR_FADE_SECS).max(0.0);
        }

        // Only changed alpha invalidates the auto-hide projection.
        if self.scrollbar_fade_alpha != previous_alpha {
            cx.invalidate_paint();
        }
    }

    /// Reports positive-alpha chrome only when a configured axis currently overflows.
    pub(crate) fn scrollbar_overlay_visible(&self) -> bool {
        let (vertical, horizontal) = self.overflowing_scrollbar_axes();
        self.scrollbar_fade_alpha > 0.0 && (vertical || horizontal)
    }

    /// Builds container-space bar geometry from the shared base visual offset and current extents.
    ///
    /// Fit-profile track/thumb/hit geometry is bounded by the actual container. Ordinary
    /// child clipping and active effective-Y tail slack remain separate owners.
    fn scrollbar_layouts(&self, container: Size) -> (Option<ScrollbarLayout>, Option<ScrollbarLayout>) {
        let (vertical_overflow, horizontal_overflow) = self.overflowing_scrollbar_axes();
        let viewport = self.state.viewport_extent;
        let content = self.state.content_extent;
        let (scroll_x, scroll_y) = self.smooth.visual_offset();
        let height = container.height.max(0.0);
        let inset_width = (container.width - 2.0 * self.content_offset).max(0.0);
        let toolbar = self.toolbar_axis.is_some() || self.document_strip_axis.is_some();
        let bounds = RectF::new(0.0, 0.0, container.width.max(0.0), height);

        let bound_layout = |layout: ScrollbarLayout| -> Option<ScrollbarLayout> {
            if !toolbar {
                return Some(layout);
            }

            Some(ScrollbarLayout {
                track:    layout.track.intersection(&bounds)?,
                thumb:    layout.thumb.intersection(&bounds)?,
                hit_rect: layout.hit_rect.intersection(&bounds)?,
            })
        };

        let vertical = vertical_overflow
            .then(|| {
                let track_limit = if horizontal_overflow { height - self.scrollbar_h.config.thickness } else { height };
                let track_limit = if toolbar { track_limit.clamp(0.0, height) } else { track_limit };

                // HAL405/420: A usable bounded vertical track must fit this profile's container.
                if toolbar && (track_limit <= 0.0 || bounds.width < self.scrollbar_v.config.thickness) {
                    return None;
                }

                bound_layout(
                    self.scrollbar_v
                        .layout(RectF::new(0.0, 0.0, container.width, height), track_limit, content.height, viewport.height, scroll_y),
                )
            })
            .flatten();

        let horizontal = horizontal_overflow
            .then(|| {
                let track_limit = if vertical_overflow { inset_width - self.scrollbar_v.config.thickness } else { inset_width };
                let track_limit = if toolbar { track_limit.clamp(0.0, inset_width) } else { track_limit };

                // HAL405/420: A usable bounded horizontal track must fit this profile's container.
                if toolbar && (track_limit <= 0.0 || height < self.scrollbar_h.config.thickness) {
                    return None;
                }

                bound_layout(
                    self.scrollbar_h
                        .layout(RectF::new(0.0, 0.0, inset_width, height), track_limit, content.width, viewport.width, scroll_x),
                )
            })
            .flatten();

        (vertical, horizontal)
    }

    /// Paints existing rectangular scrollbar thumbs and tonal ridges above child content.
    ///
    /// Uses the same container-space layouts as input and registers overlay hit regions
    /// under the existing interaction/alpha policy. It does not derive geometry from theme
    /// or change scroll offsets during paint.
    fn paint_scrollbars(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        // HAL110: Bar paint/hit geometry is container-based; domain extents supply
        // scroll range and thumb math, not a substitute container or child clip.

        let viewport = self.state.viewport_extent;

        // INV-SCROLLBAR-CONTAINER-SPACE: Paint allocation must cover the domain width.
        debug_assert!(rect.width >= viewport.width - 0.1, "ScrollArea paint: rect.width ({}) must be >= viewport.width ({})", rect.width, viewport.width);

        // SPEC-HAL-110 INV-VIEWPORT-CONTENT-ONLY keeps container bounds as the source for scrollbar placement.
        let (vertical, horizontal) = self.scrollbar_layouts(Size::new(rect.width, rect.height));
        let interactive = self.auto_hides_scrollbars() || self.scrollbar_fade_alpha > 0.01;
        // SPEC-HAL-012 INV-012-GRAPHITE-PIXELS. Preserve the existing custom
        // thumb recipe and fade. A stock ridge pair occupies two physical pixels.
        let graphite = cx.theme.colors.scrollbars.thumb == cx.theme.stock_material_colors().scrollbars.thumb
            && cx.theme.colors.scrollbars.thumb_hover == cx.theme.stock_material_colors().scrollbars.thumb_hover;
        let ridge = if graphite { cx.one_px() } else { 1.0 };
        let ridge_colors = |thumb_color: Color| {
            if graphite {
                return (cx.theme.colors.borders.subtle.with_alpha(thumb_color.a), cx.theme.colors.controls.border_hover.with_alpha(thumb_color.a));
            }
            let grip_color_dark =
                Color::from_linear((thumb_color.r - 0.06).max(0.0), (thumb_color.g - 0.06).max(0.0), (thumb_color.b - 0.06).max(0.0), thumb_color.a);
            let grip_color_light =
                Color::from_linear((thumb_color.r + 0.06).min(1.0), (thumb_color.g + 0.06).min(1.0), (thumb_color.b + 0.06).min(1.0), thumb_color.a);
            (grip_color_dark, grip_color_light)
        };

        if let Some(layout) = vertical {
            let layout = layout.translated(rect.x, rect.y);

            if interactive {
                cx.register_overlay_hit_region(OverlayHitRegion {
                    abs_rect:       layout.hit_rect,
                    owner_abs_rect: rect,
                    widget_id:      tree_widget_id,
                });
            }

            let abs_thumb = layout.thumb;
            let thumb_color = self.scrollbar_v.thumb_color(&cx.theme.colors).with_alpha(self.scrollbar_fade_alpha);

            // INV-PAINT-LAYERS-FOCUS: The rectangular thumb uses LAYER_SCROLLBAR above focus.
            cx.scene.push_rect(abs_thumb, thumb_color, LAYER_SCROLLBAR, cx.scene_key);

            // Use the existing size-dependent ridge count and straight-linear tonal recipe.
            let grip_count: u32 = if abs_thumb.height > 40.0 {
                3
            } else if abs_thumb.height > 25.0 {
                2
            } else {
                0
            };

            // Only a positive count emits the prepared vertical ridge pairs.
            if grip_count > 0 {
                let grip_spacing = 2.0 * ridge;
                let grip_total_height = (grip_count as f32 - 1.0) * grip_spacing;
                let grip_width = 6.0_f32.min(abs_thumb.width * 0.5);
                let thumb_center_x = abs_thumb.x + abs_thumb.width / 2.0;
                let thumb_center_y = abs_thumb.y + abs_thumb.height / 2.0;
                let grip_start_y = thumb_center_y - grip_total_height / 2.0;
                let grip_x = thumb_center_x - grip_width / 2.0;

                let (grip_color_dark, grip_color_light) = ridge_colors(thumb_color);

                for i in 0..grip_count {
                    let y = grip_start_y + i as f32 * grip_spacing;
                    cx.scene
                        .push_rect(RectF::new(grip_x, y, grip_width, ridge), grip_color_dark, LAYER_SCROLLBAR, cx.scene_key);
                    cx.scene
                        .push_rect(RectF::new(grip_x, y + ridge, grip_width, ridge), grip_color_light, LAYER_SCROLLBAR, cx.scene_key);
                }
            }
        }

        if let Some(layout) = horizontal {
            let layout = layout.translated(rect.x + self.content_offset, rect.y);

            if interactive {
                cx.register_overlay_hit_region(OverlayHitRegion {
                    abs_rect:       layout.hit_rect,
                    owner_abs_rect: rect,
                    widget_id:      tree_widget_id,
                });
            }

            let abs_thumb = layout.thumb;
            let thumb_color = self.scrollbar_h.thumb_color(&cx.theme.colors).with_alpha(self.scrollbar_fade_alpha);

            // INV-PAINT-LAYERS-FOCUS: The rectangular thumb uses LAYER_SCROLLBAR above focus.
            cx.scene.push_rect(abs_thumb, thumb_color, LAYER_SCROLLBAR, cx.scene_key);

            // Use the same existing tonal recipe with vertical ridges on the horizontal thumb.
            let grip_count: u32 = if abs_thumb.width > 40.0 {
                3
            } else if abs_thumb.width > 25.0 {
                2
            } else {
                0
            };

            // Only a positive count emits the prepared horizontal ridge pairs.
            if grip_count > 0 {
                let grip_spacing = 2.0 * ridge;
                let grip_total_width = (grip_count as f32 - 1.0) * grip_spacing;
                let grip_height = 6.0_f32.min(abs_thumb.height * 0.5);
                let thumb_center_x = abs_thumb.x + abs_thumb.width / 2.0;
                let thumb_center_y = abs_thumb.y + abs_thumb.height / 2.0;
                let grip_start_x = thumb_center_x - grip_total_width / 2.0;
                let grip_y = thumb_center_y - grip_height / 2.0;

                let (grip_color_dark, grip_color_light) = ridge_colors(thumb_color);

                for i in 0..grip_count {
                    let x = grip_start_x + i as f32 * grip_spacing;
                    cx.scene
                        .push_rect(RectF::new(x, grip_y, ridge, grip_height), grip_color_dark, LAYER_SCROLLBAR, cx.scene_key);
                    cx.scene
                        .push_rect(RectF::new(x + ridge, grip_y, ridge, grip_height), grip_color_light, LAYER_SCROLLBAR, cx.scene_key);
                }
            }
        }
    }

    /// Handles a delivered Target-phase scrollbar press using current container-space geometry.
    ///
    /// Requires chrome, the existing auto-hide overlay gate and a canonical global rect.
    /// Thumb hits start captured-track drag state; track hits first apply the existing
    /// jump and then start a drag. Capture is requested only when a button is supplied.
    fn handle_scrollbar_down(&mut self, cx: &mut EventContext, pe: &crate::core::event::PointerEvent) -> bool {
        if !self.show_scrollbars {
            #[cfg(debug_assertions)]
            tracing::debug!("[SCROLLAREA] handle_scrollbar_down: show_scrollbars=false, returning false");
            return false;
        }

        let (local_x, local_y) = pe.local_pos;
        let (global_x, global_y) = pe.global_pos;

        // Auto-hide presses require positive alpha and the existing owned overlay route.
        if self.auto_hides_scrollbars() && (self.scrollbar_fade_alpha <= 0.0 || !cx.pointer_route_is_overlay()) {
            return false;
        }

        #[cfg(debug_assertions)]
        let viewport = self.state.viewport_extent; // Diagnostic domain extent, not the hit rectangle.
        #[cfg(debug_assertions)]
        let content = self.state.content_extent;
        // PM-002: Hit-test geometry MUST match painted geometry.
        // Scrollbar painted at visual_offset → hit-test at visual_offset.
        let visual = self.smooth.visual_offset();
        let scroll_x = visual.0;
        let scroll_y = visual.1;
        let max_scroll = self.state.max_scroll();
        let max_x = max_scroll.x;
        let max_y = max_scroll.y;

        // Use the canonical global widget rectangle for captured-track geometry.
        let global_rect = match cx.widget_global_rect() {
            Some(rect) => rect,
            None => {
                eprintln!("[SCROLLBAR ERROR] Could not get widget global rect");
                return false;
            }
        };

        let auto_hide = self.auto_hides_scrollbars();
        let container = if auto_hide { global_rect.size() } else { self.container_size };
        let inset = self.content_offset;
        let (vertical, horizontal) = self.scrollbar_layouts(container);
        let point = Point::new(local_x, local_y);

        #[cfg(debug_assertions)]
        tracing::debug!(
            "[SCROLLAREA] handle_scrollbar_down: local=({:.1},{:.1}) container=({:.1}x{:.1}) viewport=({:.1}x{:.1}) content=({:.1}x{:.1}) v_visible={} h_visible={}",
            local_x,
            local_y,
            container.width,
            container.height,
            viewport.width,
            viewport.height,
            content.width,
            content.height,
            vertical.is_some(),
            horizontal.is_some()
        );

        if let Some(layout) = vertical {
            let thumb_hit = layout.thumb.contains(point);
            let hit_area_contains = layout.hit_rect.contains(point);

            #[cfg(debug_assertions)]
            tracing::debug!(
                "[SCROLLAREA] V scrollbar hit check: point=({:.1},{:.1}) thumb={:?} hit_rect={:?} thumb_hit={} hit_area={}",
                point.x,
                point.y,
                layout.thumb,
                layout.hit_rect,
                thumb_hit,
                hit_area_contains
            );

            // Record the existing global captured-track geometry.
            let origin_y = if auto_hide {
                // Routing already projected local_y through the ancestor scrolls.
                global_y - local_y
            } else {
                global_rect.y + inset
            };
            let track_top = origin_y + layout.track.y;
            let track_bottom = track_top + layout.track.height;
            let thumb_len = layout.thumb.height;

            if thumb_hit {
                #[cfg(debug_assertions)]
                tracing::debug!("[SCROLLAREA] V thumb HIT! Calling begin_drag and capture_pointer");
                self.retire_layout_anchor_for_scroll_intent();
                self.scrollbar_v.begin_drag(global_y, scroll_y, track_top, track_bottom, thumb_len, max_y);
                self.smooth.begin_drag(); // Keep the existing Drag presentation mode.
                self.scrollbar_activity = true;

                if let Some(button) = pe.button {
                    cx.capture_pointer(button);
                    #[cfg(debug_assertions)]
                    tracing::debug!("[SCROLLAREA] capture_pointer called with button={:?}, v_dragging={}", button, self.scrollbar_v.dragging);
                }

                return true;
            } else if hit_area_contains {
                // Click in track area (not on thumb) - jump to position AND start drag
                let click_ratio = (point.y - layout.track.y) / layout.track.height;
                let new_scroll = click_ratio * max_y;

                self.retire_layout_anchor_for_scroll_intent();
                let previous = self.state.logical_offset;
                self.state.set_offset(Point::new(scroll_x, new_scroll));

                // Mirror target before the existing platform-specific settlement.
                let offset = self.state.logical_offset;
                self.smooth.set_target_offset((offset.x, offset.y));
                self.settle_native_user_scroll_input(cx, false, true);
                self.notify_scroll_input(cx, previous);
                self.scrollbar_activity = true;

                // Record this request's baseline for the existing track drag.
                self.scrollbar_v.begin_drag(global_y, new_scroll, track_top, track_bottom, thumb_len, max_y);
                self.smooth.begin_drag(); // Keep the existing Drag presentation mode.
                if let Some(button) = pe.button {
                    cx.capture_pointer(button);
                }

                return true;
            }
        }

        if let Some(layout) = horizontal {
            let point_h = Point::new(local_x - inset, local_y);
            let thumb_hit = layout.thumb.contains(point_h);
            let hit_area_contains = layout.hit_rect.contains(point_h);

            // Record the existing global captured-track geometry.
            let origin_x = if auto_hide { global_x - local_x } else { global_rect.x };
            let track_left = origin_x + inset + layout.track.x;
            let track_right = track_left + layout.track.width;
            let thumb_len = layout.thumb.width;

            if thumb_hit {
                self.retire_layout_anchor_for_scroll_intent();
                self.scrollbar_h.begin_drag(global_x, scroll_x, track_left, track_right, thumb_len, max_x);
                self.smooth.begin_drag(); // Keep the existing Drag presentation mode.
                self.scrollbar_activity = true;

                if let Some(button) = pe.button {
                    cx.capture_pointer(button);
                }

                return true;
            } else if hit_area_contains {
                // Click in track area (not on thumb) - jump to position AND start drag
                // point_h.x is already inset-relative
                let click_ratio = (point_h.x - layout.track.x) / layout.track.width;
                let new_scroll = click_ratio * max_x;

                self.retire_layout_anchor_for_scroll_intent();
                let previous = self.state.logical_offset;

                // Apply the requested point before mirroring its presentation target.
                self.state.set_offset(Point::new(new_scroll, scroll_y));
                // Sync target for jump
                let offset = self.state.logical_offset;

                // Mirror target before the existing platform-specific settlement.
                self.smooth.set_target_offset((offset.x, offset.y));
                self.settle_native_user_scroll_input(cx, true, false);
                self.notify_scroll_input(cx, previous);
                self.scrollbar_activity = true;

                // Record this request's baseline for the existing track drag.
                self.scrollbar_h.begin_drag(global_x, new_scroll, track_left, track_right, thumb_len, max_x);
                self.smooth.begin_drag(); // Keep the existing Drag presentation mode.
                if let Some(button) = pe.button {
                    cx.capture_pointer(button);
                }

                return true;
            }
        }

        false
    }

    /// Continues a local bar drag using its captured global track and current state bounds.
    ///
    /// Native selected axes settle immediately through the existing helper; other target
    /// paths keep their presentation mode. This is not a universal smoothing promise.
    fn handle_scrollbar_drag(&mut self, cx: &mut EventContext, pe: &crate::core::event::PointerEvent) -> bool {
        let (global_x, global_y) = pe.global_pos;

        // Continue vertical captured-track state first when it is active.
        if self.scrollbar_v.dragging {
            let raw_scroll = self.scrollbar_v.update_drag(global_y);
            let previous = self.state.logical_offset;

            self.state.set_offset_y(raw_scroll);

            // Mirror target before settling the selected native axis.
            let offset = self.state.logical_offset;
            self.smooth.set_target_offset((offset.x, offset.y));
            self.settle_native_user_scroll_input(cx, false, true);
            self.publish_vertical_scroll_position();
            self.notify_scroll_input(cx, previous);
            self.scrollbar_activity = true;

            return true;
        }

        // Otherwise continue the active horizontal captured-track state.
        if self.scrollbar_h.dragging {
            let raw_scroll = self.scrollbar_h.update_drag(global_x);
            let previous = self.state.logical_offset;

            self.state.set_offset_x(raw_scroll);

            // Mirror target before settling the selected native axis.
            let offset = self.state.logical_offset;
            self.smooth.set_target_offset((offset.x, offset.y));
            self.settle_native_user_scroll_input(cx, true, false);
            self.notify_scroll_input(cx, previous);
            self.scrollbar_activity = true;

            return true;
        }

        false
    }

    /// Derives hover from current bar layouts: rail hit coverage for auto-hide, thumb otherwise.
    fn update_scrollbar_hover(&mut self, point: Point, container: Size) -> bool {
        let (vertical, horizontal) = self.scrollbar_layouts(container);
        let auto_hide = self.auto_hides_scrollbars();
        let hover_region = |layout: ScrollbarLayout| {
            if auto_hide { layout.hit_rect } else { layout.thumb }
        };

        let vertical = vertical.is_some_and(|layout| hover_region(layout).contains(point));
        let horizontal = horizontal.is_some_and(|layout| hover_region(layout).contains(Point::new(point.x - self.content_offset, point.y)));

        self.set_scrollbar_hover(vertical, horizontal)
    }

    /// Updates the local hover pair and records auto-hide activity only when that pair changes.
    fn set_scrollbar_hover(&mut self, vertical: bool, horizontal: bool) -> bool {
        let state = |hovered| {
            if hovered { ScrollbarState::Hovered } else { ScrollbarState::Normal }
        };
        let next = (state(vertical), state(horizontal));
        let changed = (self.scrollbar_v.state, self.scrollbar_h.state) != next;

        (self.scrollbar_v.state, self.scrollbar_h.state) = next;
        self.scrollbar_activity |= changed && self.auto_hides_scrollbars();

        changed
    }

    /// Clears auto-hide rail hover only when neither scrollbar is dragging.
    pub(crate) fn clear_scrollbar_rail_hover(&mut self) -> bool {
        self.auto_hides_scrollbars() && !self.scrollbar_v.dragging && !self.scrollbar_h.dragging && self.set_scrollbar_hover(false, false)
    }

    /// Observes non-Touch, non-drag rail hover through the tree's clipped pointer projection.
    fn observe_scrollbar_rail(&mut self, cx: &mut EventContext, pe: &PointerEvent) {
        if pe.pointer_type == PointerType::Touch || self.scrollbar_v.dragging || self.scrollbar_h.dragging {
            return;
        }

        // Use the tree's clipped pointer projection, not Capture local coordinates.
        let changed = match (cx.scrollbar_rail_point(), cx.widget_global_rect()) {
            (Some(point), Some(rect)) => self.update_scrollbar_hover(point, rect.size()),
            _ => self.clear_scrollbar_rail_hover(),
        };

        // Only a changed hover pair invalidates paint.
        if changed {
            cx.invalidate_paint();
        }
    }

    /// Settles selected native axes, ends the existing local drag and clears Drag presentation mode.
    ///
    /// The surrounding input/capture owner retains terminal release authority.
    fn finish_scrollbar_drag(&mut self) {
        self.settle_native_user_scroll_axes(self.scrollbar_h.dragging, self.scrollbar_v.dragging);

        if self.scrollbar_v.dragging {
            self.scrollbar_v.end_drag();
        } else {
            self.scrollbar_h.end_drag();
        }

        self.smooth.end_drag();
        self.scrollbar_activity |= self.auto_hides_scrollbars();
    }

    /// Invalidates actual native selected-axis settlement, including dependent layout for Y.
    fn settle_native_user_scroll_input(&mut self, cx: &mut EventContext, horizontal: bool, vertical: bool) {
        if self.settle_native_user_scroll_axes(horizontal, vertical) {
            cx.invalidate_paint();
            if vertical {
                cx.invalidate_scroll_dependent_ancestor_layout();
            }
        }
    }

    /// Immediately settles requested native axes while preserving the other axis.
    ///
    /// The existing wasm32 branch returns false without changing projection; this is a
    /// platform implementation distinction, not a new opt-in behavior.
    fn settle_native_user_scroll_axes(&mut self, horizontal: bool, vertical: bool) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let before = self.smooth.visual_offset();
            let offset = self.state.logical_offset;

            // HAL086: Settle only requested horizontal native motion.
            if horizontal {
                self.smooth.jump_to_offset_x(offset.x);
            }

            // HAL086: Settle requested vertical native motion independently.
            if vertical {
                self.smooth.jump_to_offset_y(offset.y);
            }

            before != self.smooth.visual_offset()
        }

        #[cfg(target_arch = "wasm32")]
        {
            let _ = (horizontal, vertical);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            event::{FusedInputEvent, InteractionDomains, ScrollSource, WindowId},
            event_router::EventRouter,
            icon::IconRegistry,
            layout::FlexParams,
            rect_authority::UpdateAuthorityGuard,
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::{
            flex::Flex,
            gauge::{Gauge, GaugeConfig},
            groupbox::GroupBox,
        },
    };
    use std::time::Instant;

    #[test]
    fn toolbar_fractional_overflow_and_degenerate_rails_match_final_geometry() {
        use crate::{
            core::{
                layout::{Alignment, Axis, EdgeInsets},
                scene::SceneNode,
            },
            widgets::{Toolbar, button::Button},
        };

        fn painted_rails(nodes: &[SceneNode], out: &mut Vec<RectF>) {
            for node in nodes {
                match node {
                    SceneNode::Rect(rect) if rect.z_index == crate::core::paint::LAYER_SCROLLBAR => out.push(rect.rect),
                    SceneNode::RetainedFragment(node) => painted_rails(&node.children, out),
                    SceneNode::Clip(node) => painted_rails(&node.children, out),
                    SceneNode::Scroll(node) => painted_rails(&node.children, out),
                    SceneNode::Layer(node) => painted_rails(&node.children, out),
                    _ => {}
                }
            }
        }
        let contained = |rect: RectF, bounds: RectF| {
            assert!(rect.x.is_finite() && rect.y.is_finite() && rect.width.is_finite() && rect.height.is_finite());
            assert!(rect.width > 0.0 && rect.height > 0.0, "no degenerate rail is emitted: {rect:?}");
            assert!(
                rect.x >= bounds.x && rect.y >= bounds.y && rect.right() <= bounds.right() && rect.bottom() <= bounds.bottom(),
                "rail {rect:?} escapes its allocation {bounds:?}"
            );
        };
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let axes = |main, cross| if axis == Axis::Horizontal { Size::new(main, cross) } else { Size::new(cross, main) };
            let main = |size: Size| if axis == Axis::Horizontal { size.width } else { size.height };
            let cross = |size: Size| if axis == Axis::Horizontal { size.height } else { size.width };
            let mut tree = WidgetTree::new();
            let parent = if axis == Axis::Horizontal { Flex::column() } else { Flex::row() };
            let root = tree.create_root(Box::new(parent.with_align_items(Alignment::Stretch)), None, 0);
            let bar = Toolbar::new().with_axis(axis).with_padding(EdgeInsets::zero()).mount(&mut tree, root);
            let button = tree.add_child(bar.content, Box::new(Button::with_text("Target")), None, 0);
            let button_owner = tree.widget_id_for_node(button).unwrap();
            let scroll_owner = tree.widget_id_for_node(bar.scroll).unwrap();
            let theme = Theme::light();
            let mut frames = RetainedSceneTestHarness::new();
            let mut text = FontManagerTextEngine::new();
            tree.set_flex(bar.toolbar, FlexParams::fixed(300.0));
            frames.frame(&mut tree, root, Constraints::tight(Size::new(300.0, 300.0)), &theme, &mut text, &IconRegistry::new(&[]));
            let natural = tree.get_rect(button).unwrap().size();
            let coverage = theme.scrollbar_geom.thickness + theme.scrollbar_geom.hit_expansion;
            let tiny = theme.scrollbar_geom.thickness * 0.5;
            for (allocation, expected) in [
                (natural, (false, false)),
                (axes(main(natural) - 0.25, cross(natural) + coverage), if axis == Axis::Horizontal { (false, true) } else { (true, false) }),
                (axes(main(natural) + coverage, cross(natural) - 0.25), if axis == Axis::Horizontal { (true, false) } else { (false, true) }),
                (axes(main(natural) + 0.25, cross(natural) - 0.25), (true, true)),
                (Size::new(tiny, tiny), (true, true)),
                (Size::zero(), (true, true)),
                (natural, (false, false)),
            ] {
                // Admit the parent's exact final offer at the real toolbar,
                // including zero (Flex's zero basis means natural sizing).
                let frame = frames.frame(&mut tree, bar.toolbar, Constraints::tight(allocation), &theme, &mut text, &IconRegistry::new(&[]));
                let container = tree.get_rect(bar.scroll).unwrap();
                assert_eq!((container.width, container.height), (allocation.width, allocation.height));
                let area = tree.node(bar.scroll).unwrap().widget.as_any().downcast_ref::<ScrollArea>().unwrap();
                assert_eq!(area.overflowing_scrollbar_axes(), expected, "axis={axis:?}, allocation={allocation:?}");
                assert_eq!(area.scrollbar_axes_for(area.state.content_extent, area.state.viewport_extent), expected);
                let clearance = Size::new(if expected.0 { coverage } else { 0.0 }, if expected.1 { coverage } else { 0.0 });
                assert_eq!(area.toolbar_clearance, clearance);
                let usable = Size::new((allocation.width - clearance.width).max(0.0), (allocation.height - clearance.height).max(0.0));
                assert_eq!(area.state.viewport_extent, usable);
                assert_eq!(area.clip_bounds(), Some(RectF::new(0.0, 0.0, usable.width, usable.height)));
                let (vertical, horizontal) = area.scrollbar_layouts(allocation);
                let bounds = RectF::new(0.0, 0.0, allocation.width, allocation.height);
                for layout in vertical.iter().chain(horizontal.iter()) {
                    for rect in [layout.track, layout.thumb, layout.hit_rect] {
                        contained(rect, bounds);
                    }
                    let point = layout.thumb.center();
                    assert_eq!(tree.hit_test(point.x, point.y).unwrap().widget_id, scroll_owner);
                }
                let mut ink = Vec::new();
                painted_rails(&frame.scene_root, &mut ink);
                for rect in &ink {
                    contained(*rect, bounds);
                }
                if allocation.width <= tiny && allocation.height <= tiny {
                    assert!(vertical.is_none() && horizontal.is_none());
                    assert!(ink.is_empty(), "a physically absent rail produces no paint");
                    assert!(tree.hit_test(tiny * 0.5, tiny * 0.5).is_none_or(|hit| hit.widget_id != button_owner));
                } else {
                    assert_eq!(!ink.is_empty(), expected.0 || expected.1);
                    let point = tree.get_absolute_paint_rect(button).unwrap().center();
                    if point.x < usable.width && point.y < usable.height {
                        assert_eq!(tree.hit_test(point.x, point.y).unwrap().widget_id, button_owner);
                    }
                }
                for point in [
                    Point::new(-0.25, allocation.height * 0.5),
                    Point::new(allocation.width + 0.25, allocation.height * 0.5),
                    Point::new(allocation.width * 0.5, -0.25),
                    Point::new(allocation.width * 0.5, allocation.height + 0.25),
                ] {
                    assert!(tree.hit_test(point.x, point.y).is_none_or(|hit| hit.widget_id != scroll_owner), "rail hit escaped {bounds:?}");
                }
                let area = tree.node_mut(bar.scroll).unwrap().widget.as_any_mut().downcast_mut::<ScrollArea>().unwrap();
                if expected == (false, false) {
                    assert_eq!((area.target_scroll_x(), area.target_scroll_y()), (0.0, 0.0));
                }
                area.scroll_to(10_000.0, 10_000.0);
            }
        }
    }

    #[test]
    fn scroll_area_scrollbar_reveal_policy_preserves_retained_paint_and_input() {
        use crate::{
            core::{
                app::{FrameReason, FrameTime, test_begin_frame_layout_tracking},
                event::{CancellationReason, PointerButton, PointerButtonsState, PointerDevice, PointerId, PointerRouteOrigin},
                input_fusion::InputFusion,
                layout::EdgeInsets,
                scene::{RectNode, SceneNode},
            },
            runtime::binding_registry::BindingRegistry,
            widgets::container::Container,
        };
        use std::{sync::Arc, time::Duration};

        struct RailContent {
            id:      WidgetInternalId,
            height:  f32,
            moves:   usize,
            presses: usize,
        }
        impl WidgetDowncast for RailContent {
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }

            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                self
            }
        }
        impl Widget for RailContent {
            fn id(&self) -> WidgetInternalId {
                self.id
            }

            fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
                LayoutResult::fit(constraints.constrain(Size::new(220.0, self.height)))
            }

            fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
                cx.scene.push_rect(rect, Color::WHITE, 0, None);
            }

            fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
                let Event::Pointer(pointer) = event else {
                    return false;
                };
                if phase != EventPhase::Target {
                    return false;
                }
                match pointer.kind {
                    PointerEventKind::Move => {
                        self.moves += 1;
                        true
                    }
                    PointerEventKind::Down => {
                        self.presses += 1;
                        cx.capture_pointer(PointerButton::Primary);
                        true
                    }
                    PointerEventKind::Up => true,
                    _ => false,
                }
            }
        }

        fn bars(nodes: &[SceneNode]) -> Vec<RectNode> {
            let mut rects = Vec::new();
            for node in nodes {
                match node {
                    SceneNode::Rect(rect) if rect.z_index == LAYER_SCROLLBAR => rects.push(rect.clone()),
                    SceneNode::Clip(clip) => rects.extend(bars(&clip.children)),
                    SceneNode::Layer(layer) => rects.extend(bars(&layer.children)),
                    SceneNode::Scroll(scroll) => rects.extend(bars(&scroll.children)),
                    SceneNode::RetainedFragment(fragment) => rects.extend(bars(&fragment.children)),
                    _ => {}
                }
            }
            rects
        }

        use ScrollAreaScrollbarRevealPolicy::{AutoHideOnScrollOrRailProximity, DefaultLegacy};
        for (policy, nested) in [
            (DefaultLegacy, false),
            (AutoHideOnScrollOrRailProximity, false),
            (AutoHideOnScrollOrRailProximity, true),
        ] {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::column().with_padding(EdgeInsets::all(12.0))), None, 0);
            let (parent, outer) = if nested {
                let outer = tree.add_child(root, Box::new(ScrollArea::new_unwired().with_viewport_size(220.0, 200.0).with_scrollbars(false)), None, 0);
                let body = tree.add_child(outer, Box::new(Flex::column()), None, 0);
                tree.add_child(body, Box::new(Container::empty().with_height(70.0)), None, 0);
                tree.node_mut(outer)
                    .unwrap()
                    .widget
                    .as_any_mut()
                    .downcast_mut::<ScrollArea>()
                    .unwrap()
                    .wire_content(body);
                (body, Some(outer))
            } else {
                (root, None)
            };
            let bounded = nested || policy == DefaultLegacy;
            let area_parent = if bounded {
                tree.add_child(parent, Box::new(Container::empty().with_width(220.0).with_height(150.0)), None, 0)
            } else {
                parent
            };
            let mut scroller = ScrollArea::new_unwired()
                .enable_horizontal_scrollbar(false)
                .with_scrollbar_reveal_policy(policy);
            if policy != DefaultLegacy {
                scroller = scroller.with_viewport_size(220.0, 150.0);
            }
            let area = tree.add_child(area_parent, Box::new(scroller), None, 0);
            if bounded {
                // Give the non-configured legacy viewport and the nested
                // reveal fixture the tight allocation their input uses.
                crate::replace_widget!(tree, area_parent, Container::new(area, 0.0).with_width(220.0).with_height(150.0));
                if nested {
                    tree.add_child(parent, Box::new(Container::empty().with_height(260.0)), None, 0);
                }
            }
            let content = tree.add_child(
                area,
                Box::new(RailContent {
                    id:      WidgetInternalId::new(),
                    height:  480.0,
                    moves:   0,
                    presses: 0,
                }),
                None,
                0,
            );
            tree.node_mut(area)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<ScrollArea>()
                .unwrap()
                .wire_content(content);

            let owner = tree.node(area).unwrap().id;
            let content_owner = tree.node(content).unwrap().id;
            let theme = Theme::default();
            let icons = IconRegistry::new(&[]);
            let mut text = FontManagerTextEngine::new();
            let mut harness = RetainedSceneTestHarness::new();
            let mut router = EventRouter::new();
            let mut fusion = InputFusion::new();
            let mut domains = InteractionDomains::new();
            let mut bindings = BindingRegistry::new();
            let mut time = FrameTime {
                now:         Instant::now(),
                dt:          Duration::ZERO,
                frame_index: 0,
                reason:      FrameReason::Animation,
            };
            macro_rules! scroll_area {
                () => {
                    tree.node(area).unwrap().widget.as_any().downcast_ref::<ScrollArea>().unwrap()
                };
            }
            macro_rules! frame {
                ($dt:expr) => {{
                    time.dt = Duration::from_secs_f32($dt);
                    time.now += time.dt;
                    time.frame_index += 1;
                    {
                        let _update = UpdateAuthorityGuard::enter();
                        tree.update_scroll_animations(time.dt.as_secs_f32());
                    }
                    test_begin_frame_layout_tracking();
                    harness.frame_with_gesture_sessions(
                        &mut tree,
                        root,
                        Constraints::tight(Size::new(256.0, 238.0)),
                        &theme,
                        &mut text,
                        &icons,
                        &time,
                        None,
                        &mut domains,
                        WindowId::PRIMARY,
                        &mut router,
                        &mut fusion,
                    )
                }};
            }
            macro_rules! route {
                ($event:expr) => {
                    router.route_input_event(
                        &mut tree,
                        $event,
                        Some(root),
                        &mut text,
                        Some(harness.animation_context()),
                        domains.primary_state_mut(),
                        &mut bindings,
                    )
                };
            }
            let move_pointer = |pos, primary| FusedInputEvent::PointerMove {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos,
                delta: (0.0, 0.0),
                device: PointerDevice::Mouse,
                buttons: PointerButtonsState { primary, ..Default::default() },
            };
            let down = |pos| FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            };
            let up = |pos| FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
            };
            let wheel = |pos, delta, source| FusedInputEvent::Scroll {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos,
                delta: (0.0, delta),
                source,
            };
            let overlay = |harness: &RetainedSceneTestHarness| harness.overlay_fragment(owner).unwrap();
            let assert_paint = |harness: &RetainedSceneTestHarness, layout: ScrollbarLayout, alpha: f32| {
                let painted = bars(&overlay(harness));
                assert_eq!(painted.first().unwrap().rect, layout.thumb);
                assert!(painted.len() > 1, "thumb and grip");
                assert!(painted.iter().all(|rect| (rect.color.a - alpha).abs() < 0.0001));
            };
            let jump_outer = |tree: &mut WidgetTree, outer, y| {
                tree.node_mut(outer)
                    .unwrap()
                    .widget
                    .as_any_mut()
                    .downcast_mut::<ScrollArea>()
                    .unwrap()
                    .jump_to_y(y);
                tree.mark_paint_dirty(outer);
            };

            frame!(0.0);
            if let Some(outer) = outer {
                jump_outer(&mut tree, outer, 55.0);
                frame!(0.0);
            }
            let unscrolled = tree.get_absolute_paint_rect(area).unwrap();
            let (sx, sy) = tree.cumulative_scroll_offset(area);
            let rect = unscrolled.translate(-sx, -sy);
            macro_rules! local_layout {
                () => {{
                    let (vertical, horizontal) = scroll_area!().scrollbar_layouts(unscrolled.size());
                    assert!(horizontal.is_none());
                    vertical.unwrap()
                }};
            }
            let initial = local_layout!();
            let rail_x = rect.x + initial.hit_rect.x + 1.0;
            let outside = Point::new(rect.x + 2.0, rect.y - 2.0);
            let gutter = Point::new(rail_x, rect.y + initial.track.height - 1.0);
            let center = Point::new(rect.x + 60.0, rect.y + 40.0);

            if policy == DefaultLegacy {
                assert_paint(&harness, initial.translated(rect.x, rect.y), 1.0_f32);
                assert_eq!(tree.hit_test(gutter.x, gutter.y).unwrap().widget_id, owner);
                let thumb = initial.thumb.translate(rect.x, rect.y).center();
                assert_eq!(rect.size(), scroll_area!().container_size);
                assert_eq!(tree.hit_test(thumb.x, thumb.y).unwrap().widget_id, owner);
                route!(move_pointer(thumb, false));
                frame!(0.0);
                assert_eq!(bars(&overlay(&harness))[0].color, theme.colors.scrollbars.thumb_hover.into());
                assert!(!frame!(0.5).scene_built, "an unchanged hover should reuse the scene");
                route!(down(thumb));
                frame!(0.0);
                assert!(scroll_area!().scrollbar_v.dragging);
                assert_eq!(bars(&overlay(&harness))[0].color, theme.colors.scrollbars.thumb_hover.into());
                route!(up(thumb));
                frame!(0.0);
                assert!(!scroll_area!().scrollbar_v.dragging);
                assert_eq!(bars(&overlay(&harness))[0].color, theme.colors.scrollbars.thumb.into());

                let held = overlay(&harness);
                assert!(scroll_area!().needs_update());
                assert!(!scroll_area!().needs_animation());
                assert!(!frame!(1.5).scene_built, "the visibility hold should reuse the scene");
                assert!(Arc::ptr_eq(&held, &overlay(&harness)));
                assert_paint(&harness, initial.translated(rect.x, rect.y), 1.0_f32);
                assert!(frame!(0.15).scene_built);
                assert_paint(&harness, initial.translated(rect.x, rect.y), 0.5_f32);
                assert!(frame!(0.15).scene_built, "the end of the fade must remove the hit region");
                assert_paint(&harness, initial.translated(rect.x, rect.y), 0.0_f32);
                assert_eq!(tree.hit_test(gutter.x, gutter.y).unwrap().widget_id, content_owner);
                assert!(!scroll_area!().needs_update());
                assert!(!frame!(0.2).scene_built);
                continue;
            }
            assert!(bars(&overlay(&harness)).is_empty());
            assert!(!scroll_area!().needs_update());
            assert_eq!(tree.hit_test(gutter.x, gutter.y).unwrap().widget_id, content_owner);
            route!(down(gutter));
            let capture = |domains: &InteractionDomains| domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE);
            assert_eq!(capture(&domains), Some(content_owner));
            assert!(!scroll_area!().scrollbar_v.dragging);
            route!(up(gutter));
            assert_eq!(capture(&domains), None);
            assert_eq!(tree.node(content).unwrap().widget.as_any().downcast_ref::<RailContent>().unwrap().presses, 1);
            frame!(0.0);
            assert!(bars(&overlay(&harness)).is_empty());

            route!(wheel(center, -70.0, ScrollSource::Wheel));
            frame!(0.0);
            assert!(scroll_area!().target_scroll_y() > 0.0);
            let half_body = tree.get_viewport(area).unwrap();
            assert_paint(&harness, local_layout!().translated(unscrolled.x, unscrolled.y), 1.0_f32);
            assert_eq!(tree.hit_test(gutter.x, gutter.y).unwrap().widget_id, owner);
            // Scroll interpolation advances per frame. Let it settle before
            // asserting that the scrollbar lifetime alone leaves paint clean.
            for _ in 0..20 {
                if !scroll_area!().smooth.needs_animation() {
                    break;
                }
                frame!(0.0);
            }
            assert!(!scroll_area!().smooth.needs_animation());
            frame!(1.5);
            assert_paint(&harness, local_layout!().translated(unscrolled.x, unscrolled.y), 1.0_f32);
            frame!(0.15);
            assert_paint(&harness, local_layout!().translated(unscrolled.x, unscrolled.y), 0.5_f32);
            let settled = frame!(0.15);
            assert!(settled.scene_built && bars(&settled.scene_root).is_empty());
            assert!(bars(&overlay(&harness)).is_empty());
            assert!(!scroll_area!().needs_update());
            assert_eq!(tree.get_viewport(area).unwrap(), half_body);
            assert_eq!(tree.hit_test(gutter.x, gutter.y).unwrap().widget_id, content_owner);
            let hidden = overlay(&harness);
            frame!(2.0);
            assert!(Arc::ptr_eq(&hidden, &overlay(&harness)));

            for y in [1.0, initial.track.height * 0.5, initial.track.height - 1.0] {
                let rail = Point::new(rail_x, rect.y + y);
                let bar = local_layout!();
                assert!(!bar.thumb.contains(Point::new(rail.x - rect.x, y)));
                let moves = tree.node(content).unwrap().widget.as_any().downcast_ref::<RailContent>().unwrap().moves;
                route!(move_pointer(rail, false));
                assert_eq!(tree.node(content).unwrap().widget.as_any().downcast_ref::<RailContent>().unwrap().moves, moves + 1,);
                assert_eq!(tree.hit_test(rail.x, rail.y).unwrap().widget_id, content_owner);
                frame!(0.0);
                assert_paint(&harness, local_layout!().translated(unscrolled.x, unscrolled.y), 1.0_f32);
                assert_eq!(tree.hit_test(rail.x, rail.y).unwrap().widget_id, owner);
                let held = overlay(&harness);
                frame!(2.0);
                assert!(Arc::ptr_eq(&held, &overlay(&harness)));
                // The routed hover owner is still the child that saw the Move.
                route!(move_pointer(outside, false));
                frame!(0.0);
                frame!(1.5);
                frame!(0.3);
                assert!(bars(&overlay(&harness)).is_empty());
            }

            route!(move_pointer(gutter, false));
            route!(move_pointer(outside, false));
            frame!(0.0);
            frame!(1.5);
            frame!(0.15);
            assert_paint(&harness, local_layout!().translated(unscrolled.x, unscrolled.y), 0.5_f32);
            route!(move_pointer(gutter, false));
            frame!(0.0);
            assert_paint(&harness, local_layout!().translated(unscrolled.x, unscrolled.y), 1.0_f32);

            if let Some(outer) = outer {
                let before = overlay(&harness);
                jump_outer(&mut tree, outer, 65.0);
                frame!(0.0);
                assert!(Arc::ptr_eq(&before, &overlay(&harness)));
                let shifted = Point::new(rail_x, rect.y - 9.0);
                assert!(shifted.y < unscrolled.y);
                assert_eq!(tree.hit_test(shifted.x, shifted.y).unwrap().widget_id, owner);
                assert_eq!(tree.get_absolute_paint_rect(area).unwrap(), unscrolled);
                continue;
            }

            let bar = local_layout!().translated(rect.x, rect.y);
            let thumb = Point::new(bar.thumb.x + 2.0, bar.thumb.y + bar.thumb.height * 0.5);
            assert_eq!(
                tree.hit_test_for_routing(thumb.x, thumb.y).map(|(hit, origin)| (hit.widget_id, origin)),
                Some((owner, PointerRouteOrigin::Overlay)),
                "painted thumb {bar:?} and mounted container {rect:?}"
            );
            route!(down(thumb));
            assert_eq!(capture(&domains), Some(owner), "scrollbar drag started: {}", scroll_area!().scrollbar_v.dragging);
            let below = Point::new(thumb.x, rect.bottom() + 100.0);
            route!(move_pointer(below, true));
            frame!(2.0);
            assert!(scroll_area!().scrollbar_v.dragging);
            assert_paint(&harness, local_layout!().translated(rect.x, rect.y), 1.0_f32);
            assert_eq!(scroll_area!().target_scroll_y(), scroll_area!().state.max_scroll().y);
            route!(up(below));
            assert_eq!(capture(&domains), None);
            assert!(!scroll_area!().scrollbar_v.dragging);
            frame!(0.0);
            frame!(1.5);
            frame!(0.3);
            assert!(bars(&overlay(&harness)).is_empty());

            route!(wheel(center, -40.0, ScrollSource::Touchpad));
            frame!(0.0);
            assert!(bars(&overlay(&harness)).is_empty(), "a clamped scroll does not wake");
            route!(wheel(center, 40.0, ScrollSource::Touchpad));
            frame!(0.0);
            assert_paint(&harness, local_layout!().translated(rect.x, rect.y), 1.0_f32);
            let track = Point::new(rail_x, rect.y + 1.0);
            let previous = scroll_area!().target_scroll_y();
            route!(down(track));
            assert_eq!(capture(&domains), Some(owner));
            assert!(scroll_area!().target_scroll_y() < previous);
            router.cancel_pointer_session_with_tree(&mut tree, PointerId::MOUSE, CancellationReason::SystemCancel, domains.primary_state_mut());
            assert!(!scroll_area!().scrollbar_v.dragging && capture(&domains).is_none());
            frame!(0.0);

            tree.node_mut(content)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<RailContent>()
                .unwrap()
                .height = 90.0;
            tree.mark_layout_dirty(content);
            frame!(0.0);
            route!(move_pointer(gutter, false));
            frame!(0.0);
            assert!(bars(&overlay(&harness)).is_empty());
            assert!(!scroll_area!().needs_update());
        }
    }

    #[test]
    fn scroll_area_vertical_overflow_does_not_invent_horizontal_range() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let scroll = tree.add_child(root, Box::new(ScrollArea::new_unwired()), None, 0);
        tree.set_flex(scroll, FlexParams::flexible(1.0));
        let dashboard = tree.add_child(scroll, Box::new(Flex::column()), None, 0);
        let group = tree.add_child(dashboard, Box::new(GroupBox::new(NodeId(0), "System Gauges")), None, 0);
        let content = tree.add_child(group, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        crate::replace_widget!(tree, group, GroupBox::new(content, "System Gauges"));
        let mut first_gauge = None;
        for (row, labels) in [&["CPU", "MEMORY", "DISK I/O"][..], &["NETWORK", "GPU"][..]].into_iter().enumerate() {
            let row = tree.add_child(content, Box::new(Flex::row().with_spacing(8.0)), None, row as i16);
            for (index, label) in labels.iter().enumerate() {
                let gauge = tree.add_child(
                    row,
                    Box::new(Gauge::new().with_config(GaugeConfig {
                        label: Some((*label).to_owned()),
                        ..Default::default()
                    })),
                    None,
                    index as i16,
                );
                tree.set_flex(gauge, FlexParams::flexible(1.0));
                first_gauge.get_or_insert(gauge);
            }
        }
        tree.node_mut(scroll)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(dashboard);

        let theme = Theme::default();
        let icons = IconRegistry::new(&[]);
        let mut text = FontManagerTextEngine::new();
        let mut harness = RetainedSceneTestHarness::new();
        // A real resize gives the scroll owner prior vertical-overflow metrics.
        for width in [806.0, 800.0] {
            harness.frame(&mut tree, root, Constraints::tight(Size::new(width, 600.0)), &theme, &mut text, &icons);
        }
        let bounds = tree.get_rect(scroll).unwrap();
        let content_size = tree.get_content_size(dashboard).unwrap();
        assert!(content_size.width <= bounds.width);
        assert!(content_size.height > bounds.height);
        let gauge = tree.get_absolute_paint_rect(first_gauge.unwrap()).unwrap();
        let mut router = EventRouter::new();
        let mut domains = InteractionDomains::new();
        let mut bindings = crate::runtime::binding_registry::BindingRegistry::new();
        router.route_input_event(
            &mut tree,
            FusedInputEvent::Scroll {
                window_id: WindowId::PRIMARY,
                time:      Instant::now(),
                pos:       Point::new(gauge.x + gauge.width / 2.0, gauge.y + gauge.height / 2.0),
                delta:     (-40.0, -40.0),
                source:    ScrollSource::Wheel,
            },
            Some(root),
            &mut text,
            None,
            domains.primary_state_mut(),
            &mut bindings,
        );
        {
            let _update = UpdateAuthorityGuard::enter();
            tree.update_scroll_animations(1.0 / 60.0);
        }
        let area = tree.node(scroll).unwrap().widget.as_any().downcast_ref::<ScrollArea>().unwrap();
        let scroll = area.scroll_container().unwrap();
        eprintln!(
            "Gauges allocation={bounds:?}, content={content_size:?}, domain={:?}, max={:?}, target=({}, {}), visual={:?}",
            scroll.viewport_size,
            scroll.max_scroll(),
            area.target_scroll_x(),
            area.target_scroll_y(),
            area.scroll_offset(),
        );
        assert!(area.target_scroll_y() > 0.0 && area.visual_scroll_y() > 0.0);
        assert_eq!(area.target_scroll_x(), 0.0, "fitting content must not acquire X movement");
        assert_eq!(area.horizontal_scroll_offset(), 0.0);
        assert_eq!(scroll.max_scroll().0, 0.0);
    }
}
