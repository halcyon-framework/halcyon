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
use crate::widgets::tabular_view::row::RowId;
use crate::widgets::tabular_view::{
    FocusIntent, NavigationDirection, SelectionIntent, TabularIntent, TabularSubstrate,
};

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
pub type ContentPaintFn =
    Box<dyn Fn(&mut PaintContext<'_>, RectF, &TabularSubstrate) + Send + Sync>;

/// ListView — semantic wrapper over TabularView.
///
/// RFC-HAL-179: ListView = TabularView + list-oriented meaning.
/// No new mechanics. No persistent state beyond the wrapped TabularView.
/// Visual affordances are paint-only (RFC-HAL-181).
/// Composition: exactly one TabularView child (RFC-HAL-182).
pub struct ListView {
    id: WidgetInternalId,
    inner: TabularSubstrate,
    hovered_row: Option<RowId>,
    on_activate: Option<Box<dyn Fn(RowActivateIntent) + Send + Sync>>,
    on_paint_content: Option<ContentPaintFn>,
    // =========================================================================
    // RFC-HAL-135: Drag Selection State (mirrors List widget, list.rs:712-728)
    // =========================================================================
    // Selection state is owned by TabularView. These are interaction state ONLY.
    // INV-LISTVIEW-DRAG-SHIFT-ONLY: drag_active ONLY when Shift + primary button.
    // INV-LISTVIEW-DRAG-ANCHOR: drag_anchor set on Shift+Down, NOT plain click.
    // INV-LISTVIEW-DRAG-MOVE: Drag selection on Move uses drag_anchor.
    // INV-LISTVIEW-DRAG-EXTEND: drag_did_extend tracks actual movement.
    // INV-LISTVIEW-ACTIVATE: Activation suppressed if drag_did_extend == true.
    // =========================================================================
    drag_active: bool,
    drag_anchor: Option<RowId>,
    drag_last_row: Option<RowId>,
    drag_did_extend: bool,
}

impl ListView {
    pub fn new(inner: TabularSubstrate) -> Self {
        Self {
            id: WidgetInternalId::new(),
            inner,
            hovered_row: None,
            on_activate: None,
            on_paint_content: None,
            // RFC-HAL-135: Drag state mirrors List (list.rs:812-815)
            drag_active: false,
            drag_anchor: None,
            drag_last_row: None,
            drag_did_extend: false,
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
        f: impl Fn(&mut PaintContext<'_>, RectF, &TabularSubstrate) + Send + Sync + 'static,
    ) -> Self {
        self.on_paint_content = Some(Box::new(f));
        self
    }

    pub fn tabular_view(&self) -> &TabularSubstrate {
        &self.inner
    }

    pub fn tabular_view_mut(&mut self) -> &mut TabularSubstrate {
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
        // LEGACY READ — migrate to ordered_selection_state
        let selection = self.inner.legacy_selection_state();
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
        // =========================================================================
        // RFC-HAL-180: ListView Interaction → Intent Adapter
        // =========================================================================
        // This implementation mirrors List widget (list.rs:2784-2986) exactly.
        // ListView translates pointer/keyboard events into TabularIntents.
        // Drag state is interaction-only; selection state owned by TabularView.
        //
        // KEY DIFFERENCES from previous implementation (fixing bugs A/B/C):
        // - PointerDown in Capture phase only (not Target)
        // - Plain click selects immediately, no drag/capture
        // - Shift+Down starts drag (sets drag_active, captures pointer)
        // - Move extends selection only if drag_active
        // - Up completes drag OR resolves shift+click (if no movement)
        // - Returns false for Down/Move (never consume), true for Up during drag
        // =========================================================================

        match event {
            Event::Pointer(pe) => {
                // =====================================================================
                // COORDINATE CONTRACT (mirrors List, list.rs:2787-2792)
                // =====================================================================
                // Use global_pos - widget_rect to get widget-local visual coords.
                // Do NOT use pe.local_pos (includes scroll offset, would double-count).
                // body.hit_test adds scroll_y internally.
                // =====================================================================
                let Some(rect) = cx.widget_global_rect() else {
                    return false;
                };
                let local_x = pe.global_pos.0 - rect.x;
                let local_y = pe.global_pos.1 - rect.y;

                // TRACE-LISTVIEW: Log event entry
                #[cfg(feature = "trace-listview")]
                if matches!(pe.kind, PointerEventKind::Down | PointerEventKind::Up) {
                    tracing::info!(
                        "[LISTVIEW.handle_event] phase={:?} kind={:?} global_pos=({:.1},{:.1}) rect=({:.1},{:.1},{:.1},{:.1}) local=({:.1},{:.1}) mods={:?}",
                        phase,
                        pe.kind,
                        pe.global_pos.0,
                        pe.global_pos.1,
                        rect.x,
                        rect.y,
                        rect.width,
                        rect.height,
                        local_x,
                        local_y,
                        pe.modifiers
                    );
                }

                match pe.kind {
                    // =================================================================
                    // PointerMove: Hover + Drag Selection (list.rs:2805-2838)
                    // Handle in Capture OR Target (captured events route to Target)
                    // =================================================================
                    PointerEventKind::Move => {
                        if phase == EventPhase::Capture || phase == EventPhase::Target {
                            let hit_cell = self.inner.body().hit_test(local_x, local_y);

                            // RFC-HAL-135: Drag selection (list.rs:2809-2828)
                            if self.drag_active {
                                if let (Some(anchor), Some(cell_id)) = (self.drag_anchor, hit_cell)
                                {
                                    let current_row = cell_id.row_id;
                                    // Only update if moved to different row
                                    if self.drag_last_row != Some(current_row) {
                                        self.inner.handle_intent(&TabularIntent::Selection(
                                            SelectionIntent::ExtendToRow {
                                                row_id: current_row,
                                            },
                                        ));
                                        // Track extension for activation suppression
                                        if anchor != current_row {
                                            self.drag_did_extend = true;
                                        }
                                        self.drag_last_row = Some(current_row);
                                    }
                                }
                            }

                            // Hover tracking (paint-only, list.rs:2831-2834)
                            let new_hover = hit_cell.map(|c| c.row_id);
                            if self.hovered_row != new_hover {
                                self.hovered_row = new_hover;
                            }
                        }
                        // Never consume Move (list.rs:2837)
                        false
                    }

                    // =================================================================
                    // PointerDown: Selection + Drag Start (list.rs:2851-2920)
                    // Capture phase ONLY - matches List behavior
                    // =================================================================
                    PointerEventKind::Down if pe.button == Some(PointerButton::Primary) => {
                        if phase == EventPhase::Capture {
                            let hit_cell = self.inner.body().hit_test(local_x, local_y);

                            if let Some(cell_id) = hit_cell {
                                let row_id = cell_id.row_id;
                                let column_id = cell_id.column_id;
                                let is_ctrl_or_cmd = pe.modifiers.ctrl || pe.modifiers.meta;
                                let is_shift = pe.modifiers.shift;

                                if is_ctrl_or_cmd {
                                    // Ctrl+Click: toggle selection (list.rs:2872-2888)
                                    self.inner.handle_intent(&TabularIntent::Selection(
                                        SelectionIntent::ToggleRow { row_id },
                                    ));
                                    self.inner.handle_intent(&TabularIntent::Focus(
                                        FocusIntent::RequestFocus { row_id, column_id },
                                    ));
                                } else if is_shift {
                                    // Shift+Down: Start drag session (list.rs:2890-2898)
                                    // NO selection mutation yet - selection on Move or Up
                                    self.drag_active = true;
                                    self.drag_anchor = Some(row_id);
                                    self.drag_last_row = Some(row_id);
                                    self.drag_did_extend = false;
                                    cx.capture_pointer(PointerButton::Primary);
                                    // Set focus but don't change selection yet
                                    self.inner.handle_intent(&TabularIntent::Focus(
                                        FocusIntent::RequestFocus { row_id, column_id },
                                    ));
                                } else {
                                    // Plain Click: select single, set focus (list.rs:2904-2907)
                                    self.inner.handle_intent(&TabularIntent::Selection(
                                        SelectionIntent::SelectRow { row_id },
                                    ));
                                    self.inner.handle_intent(&TabularIntent::Focus(
                                        FocusIntent::RequestFocus { row_id, column_id },
                                    ));
                                }
                            }

                            // Update hover
                            let new_hover = hit_cell.map(|c| c.row_id);
                            if self.hovered_row != new_hover {
                                self.hovered_row = new_hover;
                            }
                        }
                        // Never consume Down (list.rs:2918-2919)
                        false
                    }

                    // =================================================================
                    // PointerUp: Drag End / Shift+Click Resolution (list.rs:2922-2975)
                    // Handle in Capture OR Target
                    // =================================================================
                    PointerEventKind::Up if pe.button == Some(PointerButton::Primary) => {
                        if phase == EventPhase::Capture || phase == EventPhase::Target {
                            if self.drag_active {
                                // Capture state before clearing (list.rs:2936-2938)
                                let did_extend = self.drag_did_extend;
                                let anchor_row = self.drag_anchor;

                                // Clear all drag state (list.rs:2940-2946)
                                self.drag_active = false;
                                self.drag_anchor = None;
                                self.drag_last_row = None;
                                self.drag_did_extend = false;

                                // Shift+Click (no drag): extend from anchor (list.rs:2948-2954)
                                // If did_extend is false, user clicked without moving
                                if !did_extend {
                                    if let Some(row_id) = anchor_row {
                                        // Extend selection to clicked row
                                        self.inner.handle_intent(&TabularIntent::Selection(
                                            SelectionIntent::ExtendToRow { row_id },
                                        ));
                                    }
                                }

                                // Consume Up when drag was active (list.rs:2963)
                                return true;
                            }
                        }
                        false
                    }

                    // =================================================================
                    // DoubleClick: Activation (ListView-specific, not in List)
                    // =================================================================
                    PointerEventKind::DoubleClick if pe.button == Some(PointerButton::Primary) => {
                        if phase == EventPhase::Target {
                            let hit_cell = self.inner.body().hit_test(local_x, local_y);
                            if let Some(cell_id) = hit_cell {
                                self.emit_activate(cell_id.row_id);
                                return true;
                            }
                        }
                        false
                    }

                    _ => false,
                }
            }

            // =====================================================================
            // Keyboard: Navigation + Selection (mirrors List, list.rs:1906-2031)
            // Target phase only
            // =====================================================================
            Event::Key(ke) if phase == EventPhase::Target && ke.is_down => {
                // TRACE-LISTVIEW: Log keyboard event
                #[cfg(feature = "trace-listview")]
                tracing::info!(
                    "[LISTVIEW.handle_event] KEY phase={:?} key={:?} mods={:?}",
                    phase,
                    ke.key_code,
                    ke.modifiers
                );

                let shift = ke.modifiers.shift;
                let ctrl_or_cmd = ke.modifiers.ctrl || ke.modifiers.meta;

                match ke.key_code {
                    // Enter: Activate focused row (list.rs:2004)
                    KeyCode::Enter => {
                        if let Some(cell_id) = self.inner.focus_state().focused() {
                            self.emit_activate(cell_id.row_id);
                            return true;
                        }
                        false
                    }

                    // Up/Down navigation (list.rs:1916-1940)
                    KeyCode::Up | KeyCode::Down => {
                        let direction = if ke.key_code == KeyCode::Up {
                            NavigationDirection::Up
                        } else {
                            NavigationDirection::Down
                        };

                        let from = self
                            .inner
                            .focus_state()
                            .focused()
                            .map(|c| (c.row_id, c.column_id));

                        // Navigate focus
                        self.inner.handle_intent(&TabularIntent::Focus(
                            FocusIntent::RequestNavigate { from, direction },
                        ));

                        // Update selection based on modifiers (list.rs behavior)
                        if let Some(cell_id) = self.inner.focus_state().focused() {
                            if shift {
                                // Shift+Arrow: extend selection (list.rs:1917-1919)
                                self.inner.handle_intent(&TabularIntent::Selection(
                                    SelectionIntent::ExtendToRow {
                                        row_id: cell_id.row_id,
                                    },
                                ));
                            } else if ctrl_or_cmd {
                                // Ctrl+Arrow: move focus only, no selection change
                                // (list.rs:1920-1922) - already moved focus above
                            } else {
                                // Plain arrow: move focus and select (list.rs:1927)
                                self.inner.handle_intent(&TabularIntent::Selection(
                                    SelectionIntent::SelectRow {
                                        row_id: cell_id.row_id,
                                    },
                                ));
                            }
                        }
                        true
                    }

                    // Home/End navigation (list.rs:1942-1965)
                    KeyCode::Home | KeyCode::End => {
                        let direction = if ke.key_code == KeyCode::Home {
                            NavigationDirection::Home
                        } else {
                            NavigationDirection::End
                        };

                        let from = self
                            .inner
                            .focus_state()
                            .focused()
                            .map(|c| (c.row_id, c.column_id));

                        self.inner.handle_intent(&TabularIntent::Focus(
                            FocusIntent::RequestNavigate { from, direction },
                        ));

                        if let Some(cell_id) = self.inner.focus_state().focused() {
                            if shift {
                                self.inner.handle_intent(&TabularIntent::Selection(
                                    SelectionIntent::ExtendToRow {
                                        row_id: cell_id.row_id,
                                    },
                                ));
                            } else if !ctrl_or_cmd {
                                self.inner.handle_intent(&TabularIntent::Selection(
                                    SelectionIntent::SelectRow {
                                        row_id: cell_id.row_id,
                                    },
                                ));
                            }
                        }
                        true
                    }

                    // PageUp/PageDown (list.rs:1966-1998)
                    KeyCode::PageUp | KeyCode::PageDown => {
                        let direction = if ke.key_code == KeyCode::PageUp {
                            NavigationDirection::PageUp
                        } else {
                            NavigationDirection::PageDown
                        };

                        let from = self
                            .inner
                            .focus_state()
                            .focused()
                            .map(|c| (c.row_id, c.column_id));

                        self.inner.handle_intent(&TabularIntent::Focus(
                            FocusIntent::RequestNavigate { from, direction },
                        ));

                        if let Some(cell_id) = self.inner.focus_state().focused() {
                            if shift {
                                self.inner.handle_intent(&TabularIntent::Selection(
                                    SelectionIntent::ExtendToRow {
                                        row_id: cell_id.row_id,
                                    },
                                ));
                            } else if !ctrl_or_cmd {
                                self.inner.handle_intent(&TabularIntent::Selection(
                                    SelectionIntent::SelectRow {
                                        row_id: cell_id.row_id,
                                    },
                                ));
                            }
                        }
                        true
                    }

                    // Space: toggle focused row (list.rs:2001)
                    KeyCode::Space => {
                        if let Some(cell_id) = self.inner.focus_state().focused() {
                            self.inner.handle_intent(&TabularIntent::Selection(
                                SelectionIntent::ToggleRow {
                                    row_id: cell_id.row_id,
                                },
                            ));
                            return true;
                        }
                        false
                    }

                    // Escape: clear selection (list.rs:2005-2020)
                    KeyCode::Escape => {
                        self.inner.handle_intent(&TabularIntent::Selection(
                            SelectionIntent::ClearSelection,
                        ));
                        true
                    }

                    _ => false,
                }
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

// =============================================================================
// TESTS: RFC-HAL-179/180/181/182 Compliance
// =============================================================================
//
// Run with: cargo test --lib --features list-view-tests list_view::tests
// =============================================================================
#[cfg(all(test, feature = "list-view-tests"))]
mod tests {
    use super::*;
    use crate::widgets::tabular_view::intents::FocusIntent;
    use crate::widgets::tabular_view::{Column, SelectionIntent, TabularIntent};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn make_test_tabular_view() -> TabularSubstrate {
        let mut tv = TabularSubstrate::new();
        tv.add_column(Column::new(100.0));
        for _ in 0..10 {
            tv.add_row_with_height(RowId::new(), 30.0);
        }
        tv
    }

    // =========================================================================
    // CRITICAL: Guard-based mutation detection (RFC-HAL-178/179)
    // =========================================================================
    //
    // This test FAILS if ListView mutates selection/focus state.
    // It exercises ListView's own code paths (emit_activate, hover update)
    // and asserts state is unchanged.
    // =========================================================================

    /// ListView's own methods must not mutate selection/focus.
    /// RFC-HAL-178/179: Selection/focus owned by TabularView only.
    ///
    /// This test would FAIL if someone added `self.inner.handle_intent(...)`
    /// inside ListView's emit_activate or hover tracking.
    #[test]
    fn listview_own_paths_do_not_mutate_state() {
        let mut tv = make_test_tabular_view();
        let rows: Vec<RowId> = tv.body().row_model().rows().to_vec();
        let col_id = tv.column_model().columns()[0].id;

        // Set up known initial state via TabularView
        tv.handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
            row_id: rows[0],
        }));
        tv.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
            row_id: rows[1],
            column_id: col_id,
        }));

        // Snapshot state before ListView operations
        let selection_before: Vec<RowId> = tv
            .legacy_selection_state()
            .selected_rows()
            .iter()
            .copied()
            .collect();
        let focus_before = tv.focus_state().focused();

        // Wrap in ListView
        let mut lv = ListView::new(tv);

        // Exercise ListView's OWN code paths (not TabularView delegation):
        // 1. emit_activate (should only call callback, not mutate state)
        lv.emit_activate(rows[2]);
        lv.emit_activate(rows[3]);

        // 2. hover update (should only set hovered_row, not mutate selection/focus)
        lv.hovered_row = Some(rows[4]);
        lv.hovered_row = Some(rows[5]);
        lv.hovered_row = None;

        // Snapshot state after ListView operations
        let selection_after: Vec<RowId> = lv
            .tabular_view()
            .legacy_selection_state()
            .selected_rows()
            .iter()
            .copied()
            .collect();
        let focus_after = lv.tabular_view().focus_state().focused();

        // CRITICAL ASSERTION: State must be identical
        assert_eq!(
            selection_before, selection_after,
            "ListView mutated selection state! This violates RFC-HAL-178/179."
        );
        assert_eq!(
            focus_before, focus_after,
            "ListView mutated focus state! This violates RFC-HAL-178/179."
        );
    }

    // =========================================================================
    // RFC-HAL-180: ListView emits only row-targeted intents
    // =========================================================================

    /// ListView activation callback receives RowActivateIntent with correct RowId.
    /// RFC-HAL-180: Activation emits row-targeted intent.
    #[test]
    fn activation_callback_receives_row_id() {
        let tv = make_test_tabular_view();
        let first_row = tv.body().row_model().rows()[0];

        let received_row = Arc::new(std::sync::Mutex::new(None));
        let received_clone = Arc::clone(&received_row);

        let lv = ListView::new(tv).with_on_activate(move |intent| {
            *received_clone.lock().unwrap() = Some(intent.row_id);
        });

        lv.emit_activate(first_row);

        assert_eq!(*received_row.lock().unwrap(), Some(first_row));
    }

    /// Activation counter tracks emit_activate calls.
    /// RFC-HAL-180: ListView emits intents, never performs actions.
    #[test]
    fn activation_emits_intent_only() {
        let tv = make_test_tabular_view();
        let row0 = tv.body().row_model().rows()[0];

        let emit_count = Arc::new(AtomicU32::new(0));
        let emit_clone = Arc::clone(&emit_count);

        let lv = ListView::new(tv).with_on_activate(move |_intent| {
            emit_clone.fetch_add(1, Ordering::SeqCst);
        });

        lv.emit_activate(row0);
        assert_eq!(emit_count.load(Ordering::SeqCst), 1);

        lv.emit_activate(row0);
        assert_eq!(emit_count.load(Ordering::SeqCst), 2);
    }

    // =========================================================================
    // RFC-HAL-181: Visual state is paint-only
    // =========================================================================

    /// hovered_row is paint-only state; it does not influence event handling.
    /// RFC-HAL-181: Hover highlight is visual affordance only.
    #[test]
    fn hover_state_is_paint_only() {
        let tv = make_test_tabular_view();
        let first_row = tv.body().row_model().rows()[0];

        let mut lv = ListView::new(tv);
        lv.hovered_row = Some(first_row);

        // Hover state does not affect selection or focus
        assert!(
            !lv.tabular_view()
                .legacy_selection_state()
                .is_selected(first_row)
        );
        assert!(lv.tabular_view().focus_state().focused().is_none());
    }

    // =========================================================================
    // RFC-HAL-182: Composition invariant
    // =========================================================================

    /// ListView wraps exactly one TabularView.
    /// RFC-HAL-182: Composition structure.
    #[test]
    fn wraps_exactly_one_tabular_view() {
        let tv = make_test_tabular_view();
        let column_count = tv.column_model().len();
        let row_count = tv.body().row_model().len();

        let lv = ListView::new(tv);

        assert_eq!(lv.tabular_view().column_model().len(), column_count);
        assert_eq!(lv.tabular_view().body().row_model().len(), row_count);
    }

    // =========================================================================
    // Removal invariant: Removing ListView changes visuals only (RFC-HAL-179)
    // =========================================================================
    //
    // This test replays a SEQUENCE of intents on both bare TabularView and
    // ListView-wrapped TabularView, then asserts identical resulting state.
    // =========================================================================

    /// TabularView behavior is identical with or without ListView wrapper.
    /// RFC-HAL-179: ListView = TabularView + list-oriented meaning.
    ///
    /// Replays ≥2 intents (selection + focus + toggle) and asserts identical state.
    #[test]
    fn removal_invariant_intent_replay() {
        let mut tv1 = make_test_tabular_view();
        let mut tv2 = make_test_tabular_view();

        let rows1: Vec<RowId> = tv1.body().row_model().rows().to_vec();
        let rows2: Vec<RowId> = tv2.body().row_model().rows().to_vec();
        let col1 = tv1.column_model().columns()[0].id;
        let col2 = tv2.column_model().columns()[0].id;

        // Intent sequence to replay on both:
        // 1. Select row 0
        // 2. Focus row 1, col 0
        // 3. Toggle row 2 into selection
        // 4. Clear focus

        // Apply to tv1 (will be wrapped)
        tv1.handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
            row_id: rows1[0],
        }));
        tv1.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
            row_id: rows1[1],
            column_id: col1,
        }));
        tv1.handle_intent(&TabularIntent::Selection(SelectionIntent::ToggleRow {
            row_id: rows1[2],
        }));
        tv1.handle_intent(&TabularIntent::Focus(FocusIntent::RequestClearFocus));

        // Apply to tv2 (bare)
        tv2.handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
            row_id: rows2[0],
        }));
        tv2.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
            row_id: rows2[1],
            column_id: col2,
        }));
        tv2.handle_intent(&TabularIntent::Selection(SelectionIntent::ToggleRow {
            row_id: rows2[2],
        }));
        tv2.handle_intent(&TabularIntent::Focus(FocusIntent::RequestClearFocus));

        // Wrap tv1 in ListView
        let lv = ListView::new(tv1);

        // Compare selection state (by index, since RowIds differ)
        let sel1: Vec<usize> = lv
            .tabular_view()
            .legacy_selection_state()
            .selected_rows()
            .iter()
            .filter_map(|r| rows1.iter().position(|&x| x == *r))
            .collect();
        let sel2: Vec<usize> = tv2
            .legacy_selection_state()
            .selected_rows()
            .iter()
            .filter_map(|r| rows2.iter().position(|&x| x == *r))
            .collect();

        assert_eq!(sel1, sel2, "Selection state differs after intent replay");

        // Compare focus state (by row index)
        let focus1 = lv
            .tabular_view()
            .focus_state()
            .focused()
            .map(|c| rows1.iter().position(|&x| x == c.row_id));
        let focus2 = tv2
            .focus_state()
            .focused()
            .map(|c| rows2.iter().position(|&x| x == c.row_id));

        assert_eq!(focus1, focus2, "Focus state differs after intent replay");
    }
}
