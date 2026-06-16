use crate::core::layout::Constraints;
use crate::core::widget::{LayoutContext, Widget};
use crate::core::widget_tree::WidgetTree;
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::widgets::{
    KeyValueItem, KeyValueStrip, ReadoutCell, ReadoutColumn, ReadoutTable, StatusGrid,
    StatusGridCell, StatusGridMetric, StatusGridWideRow,
};

fn unbounded_constraints() -> Constraints {
    Constraints {
        min_width: 0.0,
        max_width: f32::INFINITY,
        min_height: 0.0,
        max_height: f32::INFINITY,
    }
}

fn assert_finite_layout(widget: &mut dyn Widget) {
    let theme = crate::core::theme::Theme::dark();
    let mut tree = WidgetTree::new();
    let mut text_engine = FontManagerTextEngine::new();
    let mut cx = LayoutContext::new(&mut tree, &mut text_engine, &theme);
    let result = widget.layout(&mut cx, unbounded_constraints(), &[]);

    assert!(result.size.width.is_finite());
    assert!(result.size.height.is_finite());
    assert!(result.content_size.width.is_finite());
    assert!(result.content_size.height.is_finite());
}

#[test]
fn readout_widgets_report_finite_size_under_unbounded_measurement() {
    let mut table = ReadoutTable::new(
        vec![
            ReadoutColumn::new("PATH", 170.0),
            ReadoutColumn::new("STATE", 150.0),
        ],
        vec![vec![
            ReadoutCell::new("Parent -> Child", false),
            ReadoutCell::new("closed", true),
        ]],
    );

    let mut grid = StatusGrid::new(vec![
        StatusGridCell::new("MENU", "closed"),
        StatusGridCell::new("DIALOG", "closed"),
        StatusGridCell::new("TOAST", "idle"),
    ])
    .with_columns(3)
    .with_wide_rows(vec![StatusGridWideRow::new("LAST ACTION", "ready")])
    .with_metrics(vec![StatusGridMetric::new("ACTIVE", "0")]);

    let mut strip = KeyValueStrip::new(vec![
        KeyValueItem::new("NORMAL MODAL", "outside dismiss consumes click"),
        KeyValueItem::new("STRICT MODAL", "outside input blocked"),
    ])
    .with_columns(2);

    assert_finite_layout(&mut table);
    assert_finite_layout(&mut grid);
    assert_finite_layout(&mut strip);
}
