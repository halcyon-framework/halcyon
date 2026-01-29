// =============================================================================
// RFC-HAL-179 through RFC-HAL-182: ListView — Semantic Profile over TabularSubstrate
// RFC-PM-001: Virtualization Identity Law (BINDING)
// =============================================================================
//
// ListView is a SEMANTIC WRAPPER over TabularSubstrate.
//
// It introduces NO NEW MECHANICS.
// It interprets interaction into intents.
// It paints visual affordances only.
//
// BINDING INVARIANTS:
//   INV-LV-179-SEM-1: ListView introduces no new mechanics.
//   INV-LV-179-SEM-2: All interaction meaning is row-oriented.
//   INV-LV-179-SEM-3: ListView owns no persistent state.
//   INV-LV-179-SEM-4: ListView never mutates TabularSubstrate behavior.
//   INV-LV-180-INT-1: ListView emits intents only; it never executes behavior.
//   INV-LV-180-INT-2: All pointer and keyboard semantics reuse existing RFC logic.
//   INV-LV-181-VIS-1: All ListView visuals are paint-only.
//   INV-LV-181-VIS-2: Visuals do not alter geometry, layout, or hit-testing.
//   INV-LV-182-COMP-1: ListView wraps exactly one TabularSubstrate.
//   INV-LV-182-COMP-2: ListView never owns scrolling.
//   PM-001-R1: Selection keyed by RowId only, never by index.
//   PM-001-R2: Visibility is a read-only concern (selection logic never iterates realized rows).
//   PM-001-R5: Selection never derived from projection.
//
// REMOVAL INVARIANT:
//   Removing ListView leaves TabularSubstrate behavior unchanged.
//   Selection, focus, navigation, and editing behave identically.
//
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

// =============================================================================
// RowActivateIntent — Declarative Activation (RFC-HAL-180)
// =============================================================================

/// Row activation intent emitted by ListView.
///
/// RFC-HAL-180: Purely declarative. ListView emits this; it never performs the action.
/// Double-click or Enter emits this intent. Execution is external/host responsibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowActivateIntent {
    /// The activated row, identified by RowId (never index).
    /// PM-001-R1: Identity-based selection only.
    pub row_id: RowId,
}

// =============================================================================
// ContentPaintFn — RFC-HAL-173 Extension Point
// =============================================================================
//
// HARD INVARIANTS (violations are architectural bugs):
//
// 1. PAINT-ONLY: Callback performs rendering operations exclusively.
//    No side effects. No state mutation. No event dispatch.
//
// 2. NO MUTATION: Callback must NOT mutate ListView, TabularSubstrate, or engine state.
//
// 3. NO CACHING: Callback must NOT cache geometry or references across frames.
//    Projections are recomputed each frame; cached values will be stale.
//
// 4. NO ORDERING ASSUMPTIONS: Callback must NOT depend on projection order/stability.
//
// 5. SCOPE: This exists SOLELY for RFC-HAL-173 content rendering.
//    Behavior expansion REQUIRES A NEW RFC.
//
// =============================================================================

/// Content paint callback signature for ListView.
///
/// Called after ListView paints row backgrounds (selection/hover/focus)
/// but before TabularSubstrate structural painting. Use this to render cell content
/// (text, icons, etc.) based on `content_projections`.
///
/// # Arguments
/// - `cx`: Paint context with scene, theme, text engine (append-only rendering)
/// - `rect`: Widget rect in parent coordinates
/// - `tabular`: Immutable reference to inner TabularSubstrate for reading projections
///
/// # Invariants
/// See INVARIANTS block above. This is paint-only, RFC-HAL-173 scoped.
pub type ContentPaintFn =
    Box<dyn Fn(&mut PaintContext<'_>, RectF, &TabularSubstrate) + Send + Sync>;

// =============================================================================
// ListView — Semantic Wrapper over TabularSubstrate
// =============================================================================

/// ListView — semantic wrapper over TabularSubstrate for list-style UX.
///
/// RFC-HAL-179: ListView = TabularSubstrate + list-oriented meaning.
/// No new mechanics. No persistent state beyond the wrapped TabularSubstrate.
/// Visual affordances are paint-only (RFC-HAL-181).
/// Composition: exactly one TabularSubstrate child (RFC-HAL-182).
///
/// # Identity Law (PM-001 BINDING)
///
/// All row targeting uses RowId exclusively. Index-based identity is forbidden.
/// Selection survives scroll/collapse/filter/sort (invisibility ≠ deletion).
pub struct ListView {
    /// Widget identity.
    id: WidgetInternalId,

    /// The wrapped TabularSubstrate — single child, authoritative for all mechanics.
    /// INV-LV-182-COMP-1: ListView wraps exactly one TabularSubstrate.
    inner: TabularSubstrate,

    /// Ephemeral hover state for paint-only visual affordance.
    /// INV-LV-181-VIS-1: This is paint-only; it does not affect interaction.
    /// PM-001-R1: Keyed by RowId, not index.
    hovered_row: Option<RowId>,

    /// Activation callback (double-click / Enter).
    /// INV-LV-180-INT-1: ListView emits intent only; callback performs action.
    on_activate: Option<Box<dyn Fn(RowActivateIntent) + Send + Sync>>,

    /// Content paint callback (RFC-HAL-173).
    on_paint_content: Option<ContentPaintFn>,
}

impl ListView {
    /// Create a new ListView wrapping the given TabularSubstrate.
    ///
    /// INV-LV-182-COMP-1: ListView wraps exactly one TabularSubstrate.
    pub fn new(inner: TabularSubstrate) -> Self {
        Self {
            id: WidgetInternalId::new(),
            inner,
            hovered_row: None,
            on_activate: None,
            on_paint_content: None,
        }
    }

    /// Set the activation callback (double-click / Enter).
    ///
    /// INV-LV-180-INT-1: ListView emits intent only; it never executes behavior.
    /// The callback receives RowActivateIntent with RowId (PM-001-R1).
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
    /// but before TabularSubstrate structural elements. Use this to render text,
    /// icons, or other content based on `TabularSubstrate::body().content_projections()`.
    ///
    /// # Invariants (BINDING)
    ///
    /// This is a **narrowly-scoped RFC-HAL-173 extension point**:
    /// - **Must be paint-only** — no side effects, no state mutation
    /// - **Must not cache** geometry or references across frames
    /// - **Must not trigger** layout invalidation or event dispatch
    pub fn with_on_paint_content(
        mut self,
        f: impl Fn(&mut PaintContext<'_>, RectF, &TabularSubstrate) + Send + Sync + 'static,
    ) -> Self {
        self.on_paint_content = Some(Box::new(f));
        self
    }

    /// Access the wrapped TabularSubstrate (immutable).
    pub fn tabular_view(&self) -> &TabularSubstrate {
        &self.inner
    }

    /// Access the wrapped TabularSubstrate (mutable).
    pub fn tabular_view_mut(&mut self) -> &mut TabularSubstrate {
        &mut self.inner
    }

    /// Emit activation intent for a row.
    ///
    /// INV-LV-180-INT-1: This emits intent only; it never performs action.
    /// PM-001-R1: Takes RowId, not index.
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
    // =========================================================================
    // Layout — Delegated to TabularSubstrate (INV-LV-179-SEM-4)
    // =========================================================================

    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        // INV-LV-182-COMP-3: ListView never acts as a layout container.
        // All layout is delegated to the wrapped TabularSubstrate.
        self.inner.layout(cx, constraints, children)
    }

    // =========================================================================
    // Paint — Row Backgrounds + Content + TabularSubstrate Structure
    // =========================================================================
    //
    // INV-LV-181-VIS-1: All visuals are paint-only.
    // INV-LV-181-VIS-2: Visuals do not alter geometry, layout, or hit-testing.
    //
    // Visual state sources (INV-LV-181-VIS read invariants):
    // - Selection: ordered_selection() (authoritative)
    // - Focus: focus_state() (via TabularSubstrate)
    // - Hover: hovered_row (ephemeral, local)
    //
    // PM-001-R1: All visual state lookup by RowId, never index.
    // PM-001-R2: Iterates realized_rows() for painting only, not for selection logic.
    // =========================================================================

    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        // Read authoritative selection state (not deprecated legacy_selection_state).
        let selection = self.inner.ordered_selection();
        let focus = self.inner.focus_state();
        let viewport = self.inner.body().viewport();

        // Paint row backgrounds for realized rows only.
        // PM-001-R2: This iterates realized rows for PAINTING only.
        // Selection lookup is by RowId (PM-001-R1), not by position in iteration.
        for row_proj in self.inner.body().realized_rows() {
            let row_rect = RectF::new(
                rect.x + viewport.x,
                rect.y + viewport.y + row_proj.y_offset,
                viewport.width,
                row_proj.height,
            );

            // PM-001-R1: Selection check by RowId, not index.
            if selection.is_selected(row_proj.row_id) {
                let color = Color::from_linear(0.2, 0.4, 0.8, 0.3);
                cx.scene.push_rect(row_rect, color, LAYER_CONTENT - 1, None);
            } else if focus.focused().map(|c| c.row_id) == Some(row_proj.row_id) {
                let color = Color::from_linear(0.3, 0.3, 0.3, 0.15);
                cx.scene.push_rect(row_rect, color, LAYER_CONTENT - 1, None);
            } else if self.hovered_row == Some(row_proj.row_id) {
                // INV-LV-181: Hover is paint-only visual affordance.
                let color = Color::from_linear(0.5, 0.5, 0.5, 0.1);
                cx.scene.push_rect(row_rect, color, LAYER_CONTENT - 1, None);
            }
        }

        // Content paint callback (RFC-HAL-173).
        if let Some(ref paint_content) = self.on_paint_content {
            paint_content(cx, rect, &self.inner);
        }

        // Delegate structural painting to TabularSubstrate.
        self.inner.paint(cx, rect, children);
    }

    // =========================================================================
    // Event Handling — Intent Interpretation (RFC-HAL-180)
    // =========================================================================
    //
    // INV-LV-180-INT-1: ListView emits intents only; it never executes behavior.
    // INV-LV-180-INT-2: All semantics reuse existing RFC-defined logic.
    // INV-LV-180-INT-3: No interaction meaning is cell-specific (row-oriented).
    //
    // Interaction mapping:
    // - Primary click → SelectRow intent (RFC-HAL-178)
    // - Shift+click → ExtendToRow intent (RFC-HAL-178)
    // - Ctrl/Cmd+click → ToggleRow intent (RFC-HAL-178)
    // - Double-click → RowActivateIntent (declarative only)
    // - Hover → Paint-only (INV-LV-181)
    // - Arrow keys → Navigation (RFC-HAL-175/176) + Selection (RFC-HAL-178)
    // - Enter → RowActivateIntent (declarative only)
    //
    // PM-001-R1: All row targeting by RowId, never index.
    // =========================================================================

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        match event {
            Event::Pointer(pe) => {
                // Compute widget-local coordinates.
                // Use global_pos - widget_rect (not pe.local_pos which includes scroll offset).
                let Some(rect) = cx.widget_global_rect() else {
                    return false;
                };
                let local_x = pe.global_pos.0 - rect.x;
                let local_y = pe.global_pos.1 - rect.y;

                match pe.kind {
                    // =============================================================
                    // Hover: Paint-only (INV-LV-181-VIS, RFC-HAL-180 §3.4)
                    // =============================================================
                    // Hover MAY be used for visual affordance only.
                    // Hover MUST NOT change selection/focus or emit intents.
                    // =============================================================
                    PointerEventKind::Move => {
                        if phase == EventPhase::Capture || phase == EventPhase::Target {
                            let hit_cell = self.inner.body().hit_test(local_x, local_y);
                            let new_hover = hit_cell.map(|c| c.row_id); // PM-001-R1: RowId
                            if self.hovered_row != new_hover {
                                self.hovered_row = new_hover;
                            }
                        }
                        // INV-LV-180-INT: Never consume Move.
                        false
                    }

                    // =============================================================
                    // Primary Click: Selection Intent (RFC-HAL-180 §3.1, §3.2)
                    // =============================================================
                    // - Plain click: SelectRow (RFC-HAL-178)
                    // - Shift+click: ExtendToRow (RFC-HAL-178)
                    // - Ctrl/Cmd+click: ToggleRow (RFC-HAL-178)
                    //
                    // RFC-HAL-180: "Modifier keys are passed through unchanged.
                    // Interpretation is delegated entirely to RFC-HAL-178."
                    // =============================================================
                    PointerEventKind::Down if pe.button == Some(PointerButton::Primary) => {
                        if phase == EventPhase::Capture {
                            let hit_cell = self.inner.body().hit_test(local_x, local_y);

                            if let Some(cell_id) = hit_cell {
                                let row_id = cell_id.row_id; // PM-001-R1: RowId
                                let column_id = cell_id.column_id;
                                let is_ctrl_or_cmd = pe.modifiers.ctrl || pe.modifiers.meta;
                                let is_shift = pe.modifiers.shift;

                                if is_ctrl_or_cmd {
                                    // Ctrl/Cmd+Click: Toggle selection (RFC-HAL-178)
                                    self.inner.handle_intent(&TabularIntent::Selection(
                                        SelectionIntent::ToggleRow { row_id },
                                    ));
                                } else if is_shift {
                                    // Shift+Click: Extend selection to row (RFC-HAL-178)
                                    self.inner.handle_intent(&TabularIntent::Selection(
                                        SelectionIntent::ExtendToRow { row_id },
                                    ));
                                } else {
                                    // Plain Click: Select single row (RFC-HAL-178)
                                    self.inner.handle_intent(&TabularIntent::Selection(
                                        SelectionIntent::SelectRow { row_id },
                                    ));
                                }

                                // Set focus (RFC-HAL-175)
                                self.inner.handle_intent(&TabularIntent::Focus(
                                    FocusIntent::RequestFocus { row_id, column_id },
                                ));
                            }

                            // Update hover
                            let new_hover = hit_cell.map(|c| c.row_id);
                            if self.hovered_row != new_hover {
                                self.hovered_row = new_hover;
                            }
                        }
                        // INV-LV-180-INT: Never consume Down.
                        false
                    }

                    // =============================================================
                    // Double-Click: Activation (RFC-HAL-180 §3.3)
                    // =============================================================
                    // Emits RowActivateIntent (purely declarative).
                    // ListView MUST NOT perform activation or mutate state.
                    // =============================================================
                    PointerEventKind::DoubleClick if pe.button == Some(PointerButton::Primary) => {
                        if phase == EventPhase::Target {
                            let hit_cell = self.inner.body().hit_test(local_x, local_y);
                            if let Some(cell_id) = hit_cell {
                                // PM-001-R1: Activation by RowId
                                self.emit_activate(cell_id.row_id);
                                return true;
                            }
                        }
                        false
                    }

                    _ => false,
                }
            }

            // =================================================================
            // Keyboard: Navigation + Selection + Activation (RFC-HAL-180 §4)
            // =================================================================
            // - Arrow keys: RFC-HAL-175 navigation + RFC-HAL-178 selection
            // - Enter: RowActivateIntent (declarative only)
            // - Space: ToggleRow (RFC-HAL-178)
            // - Escape: ClearSelection (RFC-HAL-178)
            //
            // RFC-HAL-180: "ListView does not define new key bindings."
            // All keyboard semantics reuse RFC-HAL-175/176/178.
            // =================================================================
            Event::Key(ke) if phase == EventPhase::Target && ke.is_down => {
                let shift = ke.modifiers.shift;
                let ctrl_or_cmd = ke.modifiers.ctrl || ke.modifiers.meta;

                match ke.key_code {
                    // Enter: Activate focused row (RFC-HAL-180 §4.3)
                    KeyCode::Enter => {
                        if let Some(cell_id) = self.inner.focus_state().focused() {
                            // PM-001-R1: Activation by RowId
                            self.emit_activate(cell_id.row_id);
                            return true;
                        }
                        false
                    }

                    // Arrow navigation (RFC-HAL-175) + selection (RFC-HAL-178)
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

                        // Navigate focus (RFC-HAL-175)
                        self.inner.handle_intent(&TabularIntent::Focus(
                            FocusIntent::RequestNavigate { from, direction },
                        ));

                        // Update selection based on modifiers (RFC-HAL-178)
                        if let Some(cell_id) = self.inner.focus_state().focused() {
                            if shift {
                                // Shift+Arrow: Extend selection
                                self.inner.handle_intent(&TabularIntent::Selection(
                                    SelectionIntent::ExtendToRow {
                                        row_id: cell_id.row_id,
                                    },
                                ));
                            } else if !ctrl_or_cmd {
                                // Plain arrow: Move focus and select
                                self.inner.handle_intent(&TabularIntent::Selection(
                                    SelectionIntent::SelectRow {
                                        row_id: cell_id.row_id,
                                    },
                                ));
                            }
                            // Ctrl+Arrow: Move focus only, no selection change
                        }
                        true
                    }

                    // Home/End navigation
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

                    // PageUp/PageDown navigation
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

                    // Space: Toggle focused row (RFC-HAL-178)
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

                    // Escape: Clear selection (RFC-HAL-178)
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
// Tests: RFC Compliance (run with cargo test --lib --features list-view-tests)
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
    // INV-LV-179-SEM-3: ListView owns no persistent state
    // =========================================================================

    #[test]
    fn listview_own_paths_do_not_mutate_state() {
        let mut tv = make_test_tabular_view();
        let rows: Vec<RowId> = tv.body().row_model().rows().to_vec();
        let col_id = tv.column_model().columns()[0].id;

        // Set up known initial state
        tv.handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
            row_id: rows[0],
        }));
        tv.handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
            row_id: rows[1],
            column_id: col_id,
        }));

        // Snapshot before
        let selection_before: Vec<RowId> = tv
            .ordered_selection()
            .selected_keys_iter()
            .copied()
            .collect();
        let focus_before = tv.focus_state().focused();

        let mut lv = ListView::new(tv);

        // Exercise ListView's own code paths (emit_activate, hover)
        lv.emit_activate(rows[2]);
        lv.emit_activate(rows[3]);
        lv.hovered_row = Some(rows[4]);
        lv.hovered_row = Some(rows[5]);
        lv.hovered_row = None;

        // Snapshot after
        let selection_after: Vec<RowId> = lv
            .tabular_view()
            .ordered_selection()
            .selected_keys_iter()
            .copied()
            .collect();
        let focus_after = lv.tabular_view().focus_state().focused();

        // State must be identical
        assert_eq!(
            selection_before, selection_after,
            "ListView mutated selection state!"
        );
        assert_eq!(focus_before, focus_after, "ListView mutated focus state!");
    }

    // =========================================================================
    // INV-LV-180-INT-1: ListView emits intents only
    // =========================================================================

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
    // INV-LV-181-VIS: Hover is paint-only
    // =========================================================================

    #[test]
    fn hover_state_is_paint_only() {
        let tv = make_test_tabular_view();
        let first_row = tv.body().row_model().rows()[0];

        let mut lv = ListView::new(tv);
        lv.hovered_row = Some(first_row);

        // Hover does not affect selection or focus
        assert!(!lv.tabular_view().ordered_selection().is_selected(first_row));
        assert!(lv.tabular_view().focus_state().focused().is_none());
    }

    // =========================================================================
    // INV-LV-182-COMP-1: ListView wraps exactly one TabularSubstrate
    // =========================================================================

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
    // Removal Invariant: TabularSubstrate behavior identical with/without ListView
    // =========================================================================

    #[test]
    fn removal_invariant_intent_replay() {
        let mut tv1 = make_test_tabular_view();
        let mut tv2 = make_test_tabular_view();

        let rows1: Vec<RowId> = tv1.body().row_model().rows().to_vec();
        let rows2: Vec<RowId> = tv2.body().row_model().rows().to_vec();
        let col1 = tv1.column_model().columns()[0].id;
        let col2 = tv2.column_model().columns()[0].id;

        // Apply intents to tv1 (will be wrapped)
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

        // Apply intents to tv2 (bare)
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

        // Compare selection state (by index)
        let sel1: Vec<usize> = lv
            .tabular_view()
            .ordered_selection()
            .selected_keys_iter()
            .filter_map(|r| rows1.iter().position(|&x| x == *r))
            .collect();
        let sel2: Vec<usize> = tv2
            .ordered_selection()
            .selected_keys_iter()
            .filter_map(|r| rows2.iter().position(|&x| x == *r))
            .collect();

        assert_eq!(sel1, sel2, "Selection state differs after intent replay");

        // Compare focus state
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
