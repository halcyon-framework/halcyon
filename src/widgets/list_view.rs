// =============================================================================
// RFC-HAL-179 through RFC-HAL-182: ListView
// =============================================================================
//
// ListView is a semantic wrapper over TabularView.
// It introduces no new mechanics. It interprets interaction and paints visuals.
//
// Removing ListView leaves TabularView behavior identical.
// =============================================================================

use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::RectF;
use crate::core::paint::{Color, LAYER_CONTENT};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::tabular_view::TabularView;
use crate::widgets::tabular_view::row::RowId;

/// Row activation intent emitted by ListView.
///
/// RFC-HAL-180: Purely declarative. ListView emits this; it never performs the action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowActivateIntent {
    pub row_id: RowId,
}

// =============================================================================
// INVARIANTS: ContentPaintFn (RFC-HAL-173 Content Rendering Extension Point)
// =============================================================================
//
// This callback is a NARROWLY-SCOPED extension point for RFC-HAL-173 content
// rendering ONLY. It is NOT a general-purpose render hook.
//
// HARD INVARIANTS (violations are architectural bugs):
//
// 1. PAINT-ONLY: Callback must perform rendering operations exclusively.
//    No side effects. No state mutation. No event dispatch.
//
// 2. NO MUTATION: Callback must NOT mutate:
//    - ListView state
//    - TabularView state (received as &TabularView, immutable by construction)
//    - Any engine state (LayoutContext, EventContext are not exposed)
//    - PaintContext.scene is append-only for rendering; no widget state access
//
// 3. NO CACHING: Callback must NOT cache or retain:
//    - Geometry values (projections, rects, offsets)
//    - References to TabularView or its internals
//    - Any data across frames
//    Projections are recomputed each frame; cached values will be stale.
//
// 4. NO ORDERING ASSUMPTIONS: Callback must NOT depend on:
//    - Projection iteration order
//    - Projection stability across frames
//    - Specific projection count (virtualization changes visible set)
//
// 5. NO LAYOUT/EVENT INTERFERENCE: Callback must NOT:
//    - Trigger layout invalidation
//    - Dispatch or consume events
//    - Modify hit-test behavior
//    - Affect scroll state
//
// 6. SCOPE: This extension point exists SOLELY to implement RFC-HAL-173
//    content rendering (text, icons, images in cells). Any behavior expansion
//    REQUIRES A NEW RFC.
//
// WHY THESE INVARIANTS EXIST:
// - ListView must remain a pure semantic wrapper over TabularView
// - Geometry/content separation (RFC-HAL-173) must be preserved
// - Scroll sync and virtualization depend on predictable state
// - Future maintainers must not abuse this as a general hook
//
// =============================================================================

/// Content paint callback signature for ListView.
///
/// Called after ListView paints row backgrounds (selection/hover/focus)
/// but before TabularView structural painting. Use this to render cell content
/// (text, icons, etc.) based on `content_projections`.
///
/// # Arguments
/// - `cx`: Paint context with scene, theme, text engine (append-only rendering)
/// - `rect`: Widget rect in parent coordinates
/// - `tabular`: Immutable reference to inner TabularView for reading projections
///
/// # Invariants
/// See INVARIANTS block above. This is paint-only, RFC-HAL-173 scoped.
/// Mutation, caching, and side effects are prohibited.
pub type ContentPaintFn = Box<dyn Fn(&mut PaintContext<'_>, RectF, &TabularView) + Send + Sync>;

/// ListView — semantic wrapper over TabularView.
///
/// RFC-HAL-179: ListView = TabularView + list-oriented meaning.
/// No new mechanics. No persistent state beyond the wrapped TabularView.
/// Visual affordances are paint-only (RFC-HAL-181).
/// Composition: exactly one TabularView child (RFC-HAL-182).
pub struct ListView {
    id: WidgetInternalId,
    inner: TabularView,
    hovered_row: Option<RowId>,
    on_activate: Option<Box<dyn Fn(RowActivateIntent) + Send + Sync>>,
    on_paint_content: Option<ContentPaintFn>,
}

impl ListView {
    pub fn new(inner: TabularView) -> Self {
        Self {
            id: WidgetInternalId::new(),
            inner,
            hovered_row: None,
            on_activate: None,
            on_paint_content: None,
        }
    }

    pub fn with_on_activate(
        mut self,
        f: impl Fn(RowActivateIntent) + Send + Sync + 'static,
    ) -> Self {
        self.on_activate = Some(Box::new(f));
        self
    }

    /// Set a callback for painting cell content (RFC-HAL-173).
    ///
    /// The callback is invoked during `paint()` after row backgrounds are drawn
    /// but before TabularView structural elements. Use this to render text,
    /// icons, or other content based on `TabularView::body().content_projections()`.
    ///
    /// This allows ListView to be used directly in the widget tree while
    /// external code controls content rendering.
    ///
    /// # Invariants (BINDING)
    ///
    /// This is a **narrowly-scoped RFC-HAL-173 extension point**, not a general
    /// render hook. The callback:
    ///
    /// - **Must be paint-only** — no side effects, no state mutation
    /// - **Must not mutate** ListView, TabularView, or engine state
    /// - **Must not cache** geometry or references across frames
    /// - **Must not depend** on projection ordering or stability
    /// - **Must not trigger** layout invalidation or event dispatch
    ///
    /// See `ContentPaintFn` invariants block for full rationale.
    /// Behavior expansion requires a new RFC.
    pub fn with_on_paint_content(
        mut self,
        f: impl Fn(&mut PaintContext<'_>, RectF, &TabularView) + Send + Sync + 'static,
    ) -> Self {
        self.on_paint_content = Some(Box::new(f));
        self
    }

    pub fn tabular_view(&self) -> &TabularView {
        &self.inner
    }

    pub fn tabular_view_mut(&mut self) -> &mut TabularView {
        &mut self.inner
    }

    fn emit_activate(&self, row_id: RowId) {
        if let Some(ref cb) = self.on_activate {
            cb(RowActivateIntent { row_id });
        }
    }
}

impl WidgetDowncast for ListView {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ListView {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        self.inner.layout(cx, constraints, children)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        // RFC-HAL-181: Paint row backgrounds (selection, focus, hover) before content.
        // Uses RowProjection geometry offset by rect (body region only).
        let selection = self.inner.selection_state();
        let focus = self.inner.focus_state();
        let viewport = self.inner.body().viewport();

        for row_proj in self.inner.body().realized_rows() {
            let row_rect = RectF::new(
                rect.x + viewport.x,
                rect.y + viewport.y + row_proj.y_offset,
                viewport.width,
                row_proj.height,
            );

            if selection.is_selected(row_proj.row_id) {
                let color = Color::from_linear(0.2, 0.4, 0.8, 0.3);
                cx.scene.push_rect(row_rect, color, LAYER_CONTENT - 1, None);
            } else if focus.focused().map(|c| c.row_id) == Some(row_proj.row_id) {
                let color = Color::from_linear(0.3, 0.3, 0.3, 0.15);
                cx.scene.push_rect(row_rect, color, LAYER_CONTENT - 1, None);
            } else if self.hovered_row == Some(row_proj.row_id) {
                let color = Color::from_linear(0.5, 0.5, 0.5, 0.1);
                cx.scene.push_rect(row_rect, color, LAYER_CONTENT - 1, None);
            }
        }

        // =========================================================================
        // PAINT-ONLY ZONE: Content callback invocation (RFC-HAL-173)
        // =========================================================================
        // INVARIANT: Callback must NOT mutate state, cache geometry, or dispatch
        // events. TabularView is passed as &immutable. PaintContext.scene is
        // append-only for rendering. Any violation breaks scroll sync and
        // virtualization guarantees. See ContentPaintFn invariants.
        // =========================================================================
        if let Some(ref paint_content) = self.on_paint_content {
            #[cfg(debug_assertions)]
            {
                // Debug marker: entering paint-only callback zone.
                // If you're debugging state corruption, check callback implementation.
            }
            paint_content(cx, rect, &self.inner);
        }

        // Delegate structural painting to TabularView.
        self.inner.paint(cx, rect, children);
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Delegate to inner first. If TabularView handles the event, respect that.
        if self.inner.handle_event(cx, event, phase) {
            return true;
        }

        // ListView adds only: activation emission and hover tracking.
        match event {
            Event::Pointer(pe) => {
                // =====================================================================
                // COORDINATE FIX: Compute visual-local coords from global_pos
                // =====================================================================
                // Do NOT use pe.local_pos - in Target phase it has scroll baked in
                // (see event_router.rs:734-738), but body.hit_test expects visual-local
                // coords and adds scroll_y internally. Using local_pos would double-count.
                //
                // This mirrors the List widget pattern (list.rs:2788-2792).
                // =====================================================================
                let Some(rect) = cx.widget_global_rect() else {
                    return false;
                };
                let visual_local_x = pe.global_pos.0 - rect.x;
                let visual_local_y = pe.global_pos.1 - rect.y;

                match pe.kind {
                    PointerEventKind::DoubleClick => {
                        if pe.button == Some(PointerButton::Primary) {
                            // RFC-HAL-180: Double click → RowActivateIntent (emit only).
                            // Use TabularView body hit-test for row derivation.
                            if let Some(cell_id) =
                                self.inner.body().hit_test(visual_local_x, visual_local_y)
                            {
                                self.emit_activate(cell_id.row_id);
                                return true;
                            }
                        }
                        false
                    }
                    PointerEventKind::Move => {
                        // RFC-HAL-181: Hover is paint-only, does not consume event.
                        self.hovered_row = self
                            .inner
                            .body()
                            .hit_test(visual_local_x, visual_local_y)
                            .map(|c| c.row_id);
                        false
                    }
                    _ => false,
                }
            }
            Event::Key(ke) if ke.is_down && !ke.is_repeat => {
                if ke.key_code == KeyCode::Enter {
                    // RFC-HAL-180: Enter → RowActivateIntent for focused row.
                    if let Some(cell_id) = self.inner.focus_state().focused() {
                        self.emit_activate(cell_id.row_id);
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "ListView"
    }
}
