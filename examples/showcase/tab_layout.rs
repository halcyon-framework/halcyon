// Showcase — Layout tab content.
// Demonstrates layout primitives: Flex (column/row/weighted/wrap),
// SplitPane (resizable two-pane), ScrollArea (overflow scrolling),
// FlowGrid (responsive wrap), and GroupBox (nested containers).

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::FlexParams;
use halcyon::core::paint::Color;
use halcyon::core::scroll_container::HorizontalScrollLink;
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::NodeId;
use halcyon::model::breadcrumbs::{BreadcrumbsSink, breadcrumbs_sink};
use halcyon::model::tab_bar::{TabBarSink, tab_bar_sink};
use halcyon::prelude::*;
use halcyon::widgets::breadcrumbs::{Breadcrumbs, CrumbId};
use halcyon::widgets::divider::Divider;
use halcyon::widgets::flow_grid::FlowGrid;
use halcyon::widgets::gauge::{
    Gauge, GaugeConfig, GaugeFillStyle, GaugeMode, GaugeTickMarks, GaugeZone,
};
use halcyon::widgets::groupbox::GroupBox;
use halcyon::widgets::linear_gauge::{
    LinearGauge, LinearGaugeConfig, LinearGaugeOrientation, paint_linear_gauge,
};
use halcyon::widgets::list_view::{CellPainter, DefaultCellPainter, ListView};
use halcyon::widgets::panel::Panel;
use halcyon::widgets::progress_bar::ProgressBar;
use halcyon::widgets::scroll_area::ScrollArea;
use halcyon::widgets::sparkline::{Sparkline, SparklineConfig};
use halcyon::widgets::split_pane::SplitPane;
use halcyon::widgets::tab_bar::{TabBar, TabId};
use halcyon::widgets::tabular_view::Column;
use halcyon::widgets::tabular_view::column::ColumnId;
use halcyon::widgets::tabular_view::data_adapter::{
    CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode,
    ValueState,
};
use halcyon::widgets::tabular_view::row::RowId;
use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::*;

impl ShowcaseScreen {
    pub(super) fn build_layout(&self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let scroll = cx
            .tree
            .add_child(parent, Box::new(ScrollArea::new(NodeId(0))), None, 0);
        cx.tree.set_flex(scroll, FlexParams::flexible(1.0));

        let col = cx
            .tree
            .add_child(scroll, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(cx.tree, scroll, ScrollArea::new(col));

        // ─── GroupBox: Flex ───
        let flex_box = cx
            .tree
            .add_child(col, Box::new(GroupBox::new(NodeId(0), "Flex")), None, 0);
        let flex_col = cx.tree.add_child(
            flex_box,
            Box::new(Flex::column().with_spacing(12.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            flex_box,
            GroupBox::new(flex_col, "Flex").with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Flex::row — equal natural sizes
        cx.tree.add_child(
            flex_col,
            Box::new(Label::new("Flex::row").with_size(11.0)),
            None,
            0,
        );
        let row_equal =
            cx.tree
                .add_child(flex_col, Box::new(Flex::row().with_spacing(8.0)), None, 1);
        for (i, &label) in ["Item A", "Item B", "Item C"].iter().enumerate() {
            let p = cx
                .tree
                .add_child(row_equal, Box::new(Panel::new(NodeId(0))), None, i as i16);
            let inner = cx.tree.add_child(p, Box::new(Label::new(label)), None, 0);
            halcyon::replace_widget!(
                cx.tree,
                p,
                Panel::new(inner)
                    .with_padding(8.0)
                    .with_background(Color::from_srgb(0.25, 0.45, 0.75, 0.18))
            );
        }

        // Flex::row — weighted (1 : 2 : 1)
        cx.tree.add_child(
            flex_col,
            Box::new(Label::new("Flex::row weighted (1 : 2 : 1)").with_size(11.0)),
            None,
            2,
        );
        let row_weighted =
            cx.tree
                .add_child(flex_col, Box::new(Flex::row().with_spacing(8.0)), None, 3);
        let weighted_items: &[(&str, f32)] = &[("grow 1", 1.0), ("grow 2", 2.0), ("grow 1", 1.0)];
        for (i, &(label, weight)) in weighted_items.iter().enumerate() {
            let p = cx.tree.add_child(
                row_weighted,
                Box::new(Panel::new(NodeId(0))),
                None,
                i as i16,
            );
            let inner = cx.tree.add_child(p, Box::new(Label::new(label)), None, 0);
            halcyon::replace_widget!(
                cx.tree,
                p,
                Panel::new(inner)
                    .with_padding(8.0)
                    .with_background(Color::from_srgb(0.25, 0.45, 0.75, 0.18))
            );
            cx.tree.set_flex(p, FlexParams::flexible(weight));
        }

        // Flex::row — wrap (eight tiles wrap to multiple rows when narrow)
        cx.tree.add_child(
            flex_col,
            Box::new(Label::new("Flex::row with wrap").with_size(11.0)),
            None,
            4,
        );
        let row_wrap = cx.tree.add_child(
            flex_col,
            Box::new(Flex::row().with_spacing(8.0).with_wrap()),
            None,
            5,
        );
        for i in 0..8 {
            let p = cx
                .tree
                .add_child(row_wrap, Box::new(Panel::new(NodeId(0))), None, i as i16);
            let inner =
                cx.tree
                    .add_child(p, Box::new(Label::new(&format!("Tile {}", i + 1))), None, 0);
            halcyon::replace_widget!(
                cx.tree,
                p,
                Panel::new(inner)
                    .with_padding(8.0)
                    .with_background(Color::from_srgb(0.25, 0.45, 0.75, 0.18))
            );
        }

        // ─── GroupBox: SplitPane ───
        let sp_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "SplitPane")),
            None,
            1,
        );
        let sp_col = cx
            .tree
            .add_child(sp_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            sp_box,
            GroupBox::new(sp_col, "SplitPane")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        cx.tree.add_child(
            sp_col,
            Box::new(
                Label::new("Drag the handle to resize. Tab to focus, arrow keys to adjust.")
                    .with_size(11.0),
            ),
            None,
            0,
        );

        // SplitPane needs explicit height inside a content-sized column;
        // basis on FlexParams sets the preferred height of this child.
        let split = cx.tree.add_child(
            sp_col,
            Box::new(
                SplitPane::horizontal(NodeId(0), NodeId(0))
                    .initial_ratio(0.5)
                    .leading_min(80.0)
                    .trailing_min(80.0),
            ),
            None,
            1,
        );
        cx.tree.set_flex(split, FlexParams::new(0.0, 0.0, 200.0));

        let left = cx
            .tree
            .add_child(split, Box::new(Panel::new(NodeId(0))), None, 0);
        let left_inner = cx
            .tree
            .add_child(left, Box::new(Label::new("Leading")), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            left,
            Panel::new(left_inner)
                .with_padding(12.0)
                .with_background(Color::from_srgb(0.30, 0.55, 0.75, 0.20))
        );

        let right = cx
            .tree
            .add_child(split, Box::new(Panel::new(NodeId(0))), None, 1);
        let right_inner = cx
            .tree
            .add_child(right, Box::new(Label::new("Trailing")), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            right,
            Panel::new(right_inner)
                .with_padding(12.0)
                .with_background(Color::from_srgb(0.75, 0.55, 0.30, 0.20))
        );

        halcyon::replace_widget!(
            cx.tree,
            split,
            SplitPane::horizontal(left, right)
                .initial_ratio(0.5)
                .leading_min(80.0)
                .trailing_min(80.0)
        );

        // ─── GroupBox: ScrollArea ───
        let sa_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "ScrollArea")),
            None,
            2,
        );
        let sa_col = cx
            .tree
            .add_child(sa_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            sa_box,
            GroupBox::new(sa_col, "ScrollArea")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        cx.tree.add_child(
            sa_col,
            Box::new(
                Label::new("Scrollable region with 30 items. Wheel inside the box to scroll.")
                    .with_size(11.0),
            ),
            None,
            0,
        );

        // Fixed-height scroll container so it doesn't expand to fit all 30 items.
        let inner_scroll = cx
            .tree
            .add_child(sa_col, Box::new(ScrollArea::new(NodeId(0))), None, 1);
        cx.tree
            .set_flex(inner_scroll, FlexParams::new(0.0, 0.0, 180.0));

        let inner_scroll_col = cx.tree.add_child(
            inner_scroll,
            Box::new(Flex::column().with_spacing(4.0)),
            None,
            0,
        );
        for i in 0..30 {
            cx.tree.add_child(
                inner_scroll_col,
                Box::new(Label::new(&format!("Scrolling item {:02}", i + 1))),
                None,
                i as i16,
            );
        }
        halcyon::replace_widget!(cx.tree, inner_scroll, ScrollArea::new(inner_scroll_col));

        // ─── GroupBox: FlowGrid ───
        let fg_box =
            cx.tree
                .add_child(col, Box::new(GroupBox::new(NodeId(0), "FlowGrid")), None, 3);
        let fg_col = cx
            .tree
            .add_child(fg_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            fg_box,
            GroupBox::new(fg_col, "FlowGrid")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        cx.tree.add_child(
            fg_col,
            Box::new(
                Label::new(
                    "Responsive grid: tiles grow to fill width, wrap to next row when narrow.",
                )
                .with_size(11.0),
            ),
            None,
            0,
        );

        let grid = FlowGrid::new(140.0).with_spacing(8.0);
        let item_flex = grid.item_flex_params();
        let grid_id = cx.tree.add_child(fg_col, Box::new(grid), None, 1);
        for i in 0..8 {
            let p = cx
                .tree
                .add_child(grid_id, Box::new(Panel::new(NodeId(0))), None, i as i16);
            let inner =
                cx.tree
                    .add_child(p, Box::new(Label::new(&format!("Card {}", i + 1))), None, 0);
            halcyon::replace_widget!(
                cx.tree,
                p,
                Panel::new(inner)
                    .with_padding(12.0)
                    .with_background(Color::from_srgb(0.25, 0.65, 0.45, 0.20))
            );
            cx.tree.set_flex(p, item_flex);
        }

        // ─── GroupBox: GroupBox (nested) ───
        let nb_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "GroupBox (nested)")),
            None,
            4,
        );
        let nb_col = cx
            .tree
            .add_child(nb_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            nb_box,
            GroupBox::new(nb_col, "GroupBox (nested)")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        cx.tree.add_child(
            nb_col,
            Box::new(
                Label::new("GroupBoxes can be nested. Two siblings in a row below.")
                    .with_size(11.0),
            ),
            None,
            0,
        );

        let nested_row =
            cx.tree
                .add_child(nb_col, Box::new(Flex::row().with_spacing(8.0)), None, 1);

        // Nested A
        let a_box = cx.tree.add_child(
            nested_row,
            Box::new(GroupBox::new(NodeId(0), "Nested A")),
            None,
            0,
        );
        let a_col = cx
            .tree
            .add_child(a_box, Box::new(Flex::column().with_spacing(4.0)), None, 0);
        halcyon::replace_widget!(cx.tree, a_box, GroupBox::new(a_col, "Nested A"));
        cx.tree
            .add_child(a_col, Box::new(Label::new("Inside A")), None, 0);
        cx.tree.set_flex(a_box, FlexParams::flexible(1.0));

        // Nested B
        let b_box = cx.tree.add_child(
            nested_row,
            Box::new(GroupBox::new(NodeId(0), "Nested B")),
            None,
            1,
        );
        let b_col = cx
            .tree
            .add_child(b_box, Box::new(Flex::column().with_spacing(4.0)), None, 0);
        halcyon::replace_widget!(cx.tree, b_box, GroupBox::new(b_col, "Nested B"));
        cx.tree
            .add_child(b_col, Box::new(Label::new("Inside B")), None, 0);
        cx.tree.set_flex(b_box, FlexParams::flexible(1.0));

        // Bottom padding
        cx.tree
            .add_child(col, Box::new(FixedSpacer::vertical(8.0)), None, 5);
    }
}
