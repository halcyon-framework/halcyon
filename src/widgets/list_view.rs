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
use crate::widgets::tabular_view::intents::{SelectionIntent, TabularIntent};
use crate::widgets::tabular_view::row::RowId;

/// Row activation intent emitted by ListView.
///
/// RFC-HAL-180: Purely declarative. ListView emits this; it never performs the action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowActivateIntent {
    pub row_id: RowId,
}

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
}

impl ListView {
    pub fn new(inner: TabularView) -> Self {
        Self {
            id: WidgetInternalId::new(),
            inner,
            hovered_row: None,
            on_activate: None,
        }
    }

    pub fn with_on_activate(
        mut self,
        f: impl Fn(RowActivateIntent) + Send + Sync + 'static,
    ) -> Self {
        self.on_activate = Some(Box::new(f));
        self
    }

    pub fn tabular_view(&self) -> &TabularView {
        &self.inner
    }

    pub fn tabular_view_mut(&mut self) -> &mut TabularView {
        &mut self.inner
    }

    /// Hit-test pointer position against realized rows to find the target RowId.
    fn hit_row(&self, local_y: f32) -> Option<RowId> {
        let viewport = self.inner.body().viewport();
        let body_top = viewport.y;
        for row_proj in self.inner.body().realized_rows() {
            let row_y = row_proj.y_offset + body_top;
            if local_y >= row_y && local_y < row_y + row_proj.height {
                return Some(row_proj.row_id);
            }
        }
        None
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
        let selection = self.inner.selection_state();
        let focus = self.inner.focus_state();
        let viewport = self.inner.body().viewport();
        let body_top = viewport.y;
        let row_width = viewport.width;

        for row_proj in self.inner.body().realized_rows() {
            let row_rect = RectF::new(
                0.0,
                row_proj.y_offset + body_top,
                row_width,
                row_proj.height,
            );

            if selection.is_selected(row_proj.row_id) {
                // Selection highlight.
                let color = Color::from_linear(0.2, 0.4, 0.8, 0.3);
                cx.scene.push_rect(row_rect, color, LAYER_CONTENT - 1, None);
            } else if focus.focused().map(|c| c.row_id) == Some(row_proj.row_id) {
                // Focus indication (when not also selected).
                let color = Color::from_linear(0.3, 0.3, 0.3, 0.15);
                cx.scene.push_rect(row_rect, color, LAYER_CONTENT - 1, None);
            } else if self.hovered_row == Some(row_proj.row_id) {
                // Hover highlight.
                let color = Color::from_linear(0.5, 0.5, 0.5, 0.1);
                cx.scene.push_rect(row_rect, color, LAYER_CONTENT - 1, None);
            }
        }

        // Delegate content painting to TabularView.
        self.inner.paint(cx, rect, children);
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down => {
                    if pe.button == Some(PointerButton::Primary) {
                        if let Some(row_id) = self.hit_row(pe.local_pos.1) {
                            // RFC-HAL-180: Pointer click → selection intent via RFC-HAL-178.
                            let intent = if pe.modifiers.shift {
                                SelectionIntent::ExtendToRow { row_id }
                            } else if pe.modifiers.ctrl || pe.modifiers.meta {
                                SelectionIntent::ToggleRow { row_id }
                            } else {
                                SelectionIntent::SelectRow { row_id }
                            };
                            self.inner.handle_intent(&TabularIntent::Selection(intent));
                            return true;
                        }
                    }
                    false
                }
                PointerEventKind::DoubleClick => {
                    if pe.button == Some(PointerButton::Primary) {
                        if let Some(row_id) = self.hit_row(pe.local_pos.1) {
                            // RFC-HAL-180: Double click → RowActivateIntent (emit only).
                            self.emit_activate(row_id);
                            return true;
                        }
                    }
                    false
                }
                PointerEventKind::Move => {
                    // RFC-HAL-181: Hover is paint-only, no intents.
                    self.hovered_row = self.hit_row(pe.local_pos.1);
                    false
                }
                _ => false,
            },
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
