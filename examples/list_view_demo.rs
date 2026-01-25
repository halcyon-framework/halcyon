// RFC-HAL-179–182: ListView Demo
//
// Demonstrates ListView as a semantic wrapper over TabularView.
// Shows: row hover highlight, selection highlight, activation callback.
// Removing ListView leaves TabularView behavior identical (minus overlay visuals).
//
// =============================================================================
// CONTENT RENDERING PATTERN (RFC-HAL-173)
// =============================================================================
// TabularView   = geometry (columns, rows, content_projections)
// External code = content (reads projections, renders text/widgets)
// ListView      = interaction + overlays (selection/hover/focus backgrounds)
//
// TabularView computes WHERE content goes (content_projections).
// External code decides WHAT content is and how to render it.
// ListView adds VISUAL AFFORDANCES on top (paint-only overlays).
// =============================================================================

use halcyon::core::event::{Event, EventPhase, FusedInputEvent, KeyCode};
use halcyon::core::math::RectF;
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::*;
use halcyon::utils::id::WidgetInternalId;
use halcyon::widgets::label::Label;
use halcyon::widgets::list_view::{ListView, RowActivateIntent};
use halcyon::widgets::tabular_view::{Column, RowId, SelectionIntent, TabularIntent, TabularView};

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== ListView Demo (RFC-HAL-179–182) ===");
    println!("  - Hover rows for highlight");
    println!("  - Click rows for selection (TabularView-owned)");
    println!("  - Double-click or Enter for activation callback");
    println!("  - Escape to exit");
    println!("========================================\n");

    let app = App::new(AppConfig::new("ListView Demo").with_size(400.0, 600.0));
    app.run(ListViewDemoScreen::new());
}

struct ListViewDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
    row_ids: Vec<RowId>,
}

impl ListViewDemoScreen {
    fn new() -> Self {
        let row_ids: Vec<RowId> = (0..50).map(|_| RowId::new()).collect();
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
            row_ids,
        }
    }
}

impl Screen for ListViewDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // Build TabularView with one column and rows.
        let mut tv = TabularView::new();
        tv.add_column(Column::new(380.0));
        for &id in &self.row_ids {
            tv.add_row_with_height(id, 30.0);
        }

        // Pre-select first row to show selection highlight works.
        tv.handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
            row_id: self.row_ids[0],
        }));

        // Wrap in ListView with activation callback.
        let list_view = ListView::new(tv).with_on_activate(|intent: RowActivateIntent| {
            println!("[ACTIVATE] RowId = {:?}", intent.row_id.raw());
        });

        // Build cell text labels from row_ids (index-based).
        let cell_labels: Vec<(RowId, String)> = self
            .row_ids
            .iter()
            .enumerate()
            .map(|(i, &id)| (id, format!("Item {}", i)))
            .collect();

        // Wrap in content projector widget.
        let widget = CellTextProjectorWidget::new(list_view, cell_labels);
        cx.mount_child(Box::new(widget));

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            if matches!(key_code, KeyCode::Escape) {
                cx.request_exit();
                return true;
            }
        }
        false
    }

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}

// =============================================================================
// CellTextProjectorWidget — demo-only content projector
// =============================================================================
//
// Reads TabularView's content_projections (RFC-HAL-173) and renders text
// into each cell using the text engine. This is the correct production pattern:
// TabularView owns geometry, external code owns content rendering.
//
// Removing ListView from inside this widget leaves text rendering unchanged.
// =============================================================================

struct CellTextProjectorWidget {
    id: WidgetInternalId,
    inner: ListView,
    cell_labels: Vec<(RowId, String)>,
}

impl CellTextProjectorWidget {
    fn new(inner: ListView, cell_labels: Vec<(RowId, String)>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            inner,
            cell_labels,
        }
    }

    fn label_for_row(&self, row_id: RowId) -> Option<&str> {
        self.cell_labels
            .iter()
            .find(|(id, _)| *id == row_id)
            .map(|(_, s)| s.as_str())
    }
}

impl WidgetDowncast for CellTextProjectorWidget {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for CellTextProjectorWidget {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        self.inner.layout(cx, constraints, children)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        // 1. Delegate to ListView for row background overlays (selection/hover/focus)
        //    and TabularView structural painting (separators, tree guides).
        self.inner.paint(cx, rect, children);

        // 2. Read content projections from TabularView (RFC-HAL-173).
        //    These rects define where cell content belongs.
        let projections = self.inner.tabular_view().body().content_projections();

        // 3. Render text into each realized cell using the text engine.
        let font_size = cx.theme.typography.font_size;
        let color = cx.theme.colors.typography.primary;
        let left_padding = 8.0;

        for proj in projections {
            if let Some(label) = self.label_for_row(proj.cell_id.row_id) {
                let run = cx.text_engine.shape(label, font_size);
                let text_x = rect.x + proj.content_rect.x + left_padding;
                let text_y =
                    rect.y + proj.content_rect.y + (proj.content_rect.height - run.height) / 2.0;
                cx.text_engine.draw(&run, text_x, text_y, color, cx.scene);
            }
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        self.inner.handle_event(cx, event, phase)
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "CellTextProjectorWidget"
    }
}
