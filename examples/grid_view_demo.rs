// Grid View Demo — 100 mock items in a card grid layout

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::math::RectF;
use halcyon::core::paint::{Color, LAYER_CONTENT, RoundedCorners};
use halcyon::core::widget::{PaintContext, Widget};
use halcyon::prelude::*;
use halcyon::widgets::grid_view::card_painter::CardPainter;
use halcyon::widgets::grid_view::grid_view::{GridAlignment, GridView, GridViewConfig};
use halcyon::widgets::scroll_area::ScrollArea;
use halcyon::widgets::tabular_view::data_adapter::{
    CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode,
    ValueState,
};
use halcyon::widgets::tabular_view::{ColumnId, RowId};
use std::rc::Rc;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let app = App::new(AppConfig::new("Grid View Demo").with_size(900.0, 700.0));
    app.run(GridViewScreen::new());
}

// ─── Mock DataSource ────────────────────────────────────────────────────────

struct MockGridSource {
    row_ids: Vec<RowId>,
    name_col: ColumnId,
}

impl MockGridSource {
    fn new(count: usize) -> Self {
        let row_ids: Vec<RowId> = (0..count).map(|_| RowId::new()).collect();
        Self {
            row_ids,
            name_col: ColumnId::new(),
        }
    }
}

impl DataSource for MockGridSource {
    fn row_ids(&self) -> &[RowId] {
        &self.row_ids
    }

    fn extent(&self) -> Extent {
        Extent::Exact(self.row_ids.len())
    }

    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot
    }

    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        if column == self.name_col {
            // Find index of this row
            if let Some(idx) = self.row_ids.iter().position(|r| *r == row) {
                ValueState::Ready(CellValue::String(format!("Card {}", idx)))
            } else {
                ValueState::Missing
            }
        } else {
            ValueState::Missing
        }
    }

    fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        Vec::new()
    }
}

// ─── Mock CardPainter ───────────────────────────────────────────────────────

struct MockPainter {
    name_col: ColumnId,
}

impl CardPainter for MockPainter {
    fn paint_card(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        row_id: RowId,
        _selected: bool,
        _hovered: bool,
        data: &dyn DataSource,
    ) {
        // Read name from data source
        let name = match data.read_cell(row_id, self.name_col) {
            ValueState::Ready(CellValue::String(s)) => s,
            _ => "Item".to_string(),
        };

        // Paint name label
        let run = cx.text_engine.shape(&name, 13.0);
        cx.text_engine.draw(
            &run,
            rect.x + 4.0,
            rect.y + 4.0,
            cx.theme.colors.typography.primary,
            cx.scene,
        );

        // Paint a colored rect as placeholder content
        let color_rect = RectF::new(
            rect.x + 4.0,
            rect.y + 24.0,
            rect.width - 8.0,
            rect.height - 32.0,
        );
        // Color based on row_id for variety
        let hue = (row_id.raw() % 7) as f32 / 7.0;
        let color = Color::from_srgb(hue, 0.4, 0.6, 0.3);
        cx.scene.push_rounded_rect(
            color_rect,
            color,
            RoundedCorners::uniform(2.0),
            LAYER_CONTENT + 2,
            None,
        );
    }
}

// ─── Screen ─────────────────────────────────────────────────────────────────

struct GridViewScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl GridViewScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for GridViewScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let name_col = ColumnId::new();
        let source = MockGridSource {
            row_ids: (0..100).map(|_| RowId::new()).collect(),
            name_col,
        };
        let painter: Rc<dyn CardPainter> = Rc::new(MockPainter { name_col });

        let config = GridViewConfig {
            card_width: 180.0,
            card_height: 120.0,
            gap_x: 12.0,
            gap_y: 12.0,
            alignment: GridAlignment::Center,
            card_radius: 6.0,
            card_background: None,
            policy: halcyon::widgets::grid_view::grid_view::GridViewPolicy::SingleSelect,
            card_border: Some(Color::from_srgb(0.3, 0.3, 0.4, 1.0)),
            card_border_width: 1.0,
        };

        let grid_view = GridView::new(source, painter).with_config(config);
        let body = grid_view.create_body();

        // Wire tree: GridView -> ScrollArea -> GridViewBody
        let gv_id = cx.mount_child(Box::new(grid_view));

        let scroll_area = ScrollArea::new_unwired()
            .with_scrollbars(false)
            .with_vertical_inset(false);
        let sa_id = cx.tree.add_child(gv_id, Box::new(scroll_area), None, 0);

        let body_id = cx.tree.add_child(sa_id, Box::new(body), None, 0);

        // Wire ScrollArea content
        if let Some(node) = cx.tree.node_mut(sa_id) {
            if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                sa.wire_content(body_id);
            }
        }

        // Tell GridView about ScrollArea
        if let Some(node) = cx.tree.node_mut(gv_id) {
            if let Some(gv) = node
                .widget
                .as_any_mut()
                .downcast_mut::<GridView<MockGridSource>>()
            {
                gv.set_scroll_area(sa_id);
            }
        }

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
