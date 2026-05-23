// Showcase — Layout tab content.
// One integrated composition demonstrating Flex (row/column),
// SplitPane (horizontal + vertical, nested), ScrollArea, FlowGrid,
// GroupBox (nested), Panel::card, and how layout primitives compose
// into a real-world UI assembly. Structural labels only — no
// domain framing.
//
// Structure:
//   Flex::column (fills tab content area)
//   ├── Toolbar         — Flex::row, natural height
//   ├── Main area       — SplitPane horizontal, flex:1
//   │   ├── Navigator   — SplitPane vertical
//   │   │   ├── Tree    — ScrollArea ▸ nested GroupBoxes
//   │   │   └── List    — ScrollArea ▸ Labels
//   │   └── Right side  — SplitPane horizontal
//   │       ├── Workspace — Flex::column with sub-toolbar + ScrollArea ▸ FlowGrid of Panel::card tiles
//   │       └── Inspector — ScrollArea ▸ stacked GroupBoxes of property rows
//   └── Status bar      — Flex::row, natural height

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
        // Outer column fills the tab content area. No outer ScrollArea —
        // Layout tab is fixed-layout so SplitPane children get a real
        // bounded height from above.
        let outer = cx
            .tree
            .add_child(parent, Box::new(Flex::column().with_spacing(0.0)), None, 0);
        cx.tree.set_flex(outer, FlexParams::flexible(1.0));

        // ═══════════════════════════════════════════════════════════
        // TOOLBAR (slot 0) — natural height, Flex::row
        // ═══════════════════════════════════════════════════════════
        let toolbar = cx.tree.add_child(
            outer,
            Box::new(
                Flex::row()
                    .with_spacing(8.0)
                    .with_padding(EdgeInsets::all(8.0)),
            ),
            None,
            0,
        );

        for (i, label) in ["Action", "Edit", "View", "Tools"].iter().enumerate() {
            let b = cx.tree.add_child(
                toolbar,
                Box::new(Button::new(NodeId(0)).with_padding(6.0)),
                None,
                i as i16,
            );
            let lbl = cx.tree.add_child(b, Box::new(Label::new(*label)), None, 0);
            halcyon::replace_widget!(
                cx.tree,
                b,
                Button::new(lbl).with_padding(6.0).on_click(|| {})
            );
        }

        // Flex spacer pushes the right-side content
        let tb_spacer = cx
            .tree
            .add_child(toolbar, Box::new(FlexSpacer::new()), None, 4);
        cx.tree.set_flex(tb_spacer, FlexParams::flexible(1.0));

        let tb_seg = halcyon::widgets::segmented_control::SegmentedControl::new(
            vec![
                halcyon::widgets::segmented_control::Segment::new("View 1"),
                halcyon::widgets::segmented_control::Segment::new("View 2"),
                halcyon::widgets::segmented_control::Segment::new("View 3"),
            ],
            0,
        );
        cx.tree.add_child(toolbar, Box::new(tb_seg), None, 5);

        cx.tree.add_child(
            toolbar,
            Box::new(Label::new("Default Profile").with_size(11.0)),
            None,
            6,
        );

        // Divider below toolbar
        cx.tree
            .add_child(outer, Box::new(Divider::horizontal()), None, 1);

        // ═══════════════════════════════════════════════════════════
        // MAIN AREA (slot 2) — SplitPane horizontal, flex:1
        // Outer split: Navigator | (Workspace | Inspector)
        // ═══════════════════════════════════════════════════════════
        let main_split = cx.tree.add_child(
            outer,
            Box::new(
                SplitPane::horizontal(NodeId(0), NodeId(0))
                    .initial_ratio(0.22)
                    .leading_min(160.0)
                    .trailing_min(360.0),
            ),
            None,
            2,
        );
        cx.tree.set_flex(main_split, FlexParams::flexible(1.0));

        // ── LEFT: Navigator (SplitPane vertical) ──────────────────
        let nav_split = cx.tree.add_child(
            main_split,
            Box::new(
                SplitPane::vertical(NodeId(0), NodeId(0))
                    .initial_ratio(0.55)
                    .leading_min(80.0)
                    .trailing_min(80.0),
            ),
            None,
            0,
        );

        // Navigator top — ScrollArea ▸ nested GroupBoxes (tree-shaped)
        let nav_top_scroll =
            cx.tree
                .add_child(nav_split, Box::new(ScrollArea::new(NodeId(0))), None, 0);
        let nav_top_col = cx.tree.add_child(
            nav_top_scroll,
            Box::new(
                Flex::column()
                    .with_spacing(6.0)
                    .with_padding(EdgeInsets::all(8.0)),
            ),
            None,
            0,
        );
        halcyon::replace_widget!(cx.tree, nav_top_scroll, ScrollArea::new(nav_top_col));

        // Group A — three items, one with two sub-items
        let group_a_box = cx.tree.add_child(
            nav_top_col,
            Box::new(GroupBox::new(NodeId(0), "Group A")),
            None,
            0,
        );
        let group_a_col = cx.tree.add_child(
            group_a_box,
            Box::new(Flex::column().with_spacing(2.0)),
            None,
            0,
        );
        halcyon::replace_widget!(cx.tree, group_a_box, GroupBox::new(group_a_col, "Group A"));
        for (i, label) in ["Item 1", "Item 2", "Item 3"].iter().enumerate() {
            cx.tree
                .add_child(group_a_col, Box::new(Label::new(*label)), None, i as i16);
        }
        // Sub-items under Item 2 (indented via Flex::row with FixedSpacer)
        for (i, sub) in ["Sub 2.a", "Sub 2.b"].iter().enumerate() {
            let row = cx
                .tree
                .add_child(group_a_col, Box::new(Flex::row()), None, (3 + i) as i16);
            cx.tree
                .add_child(row, Box::new(FixedSpacer::horizontal(14.0)), None, 0);
            cx.tree
                .add_child(row, Box::new(Label::new(*sub).with_size(11.0)), None, 1);
        }

        // Group B — three items
        let group_b_box = cx.tree.add_child(
            nav_top_col,
            Box::new(GroupBox::new(NodeId(0), "Group B")),
            None,
            1,
        );
        let group_b_col = cx.tree.add_child(
            group_b_box,
            Box::new(Flex::column().with_spacing(2.0)),
            None,
            0,
        );
        halcyon::replace_widget!(cx.tree, group_b_box, GroupBox::new(group_b_col, "Group B"));
        for (i, label) in ["Item 4", "Item 5", "Item 6"].iter().enumerate() {
            cx.tree
                .add_child(group_b_col, Box::new(Label::new(*label)), None, i as i16);
        }

        // Navigator bottom — ScrollArea ▸ flat list of Labels
        let nav_bot_scroll =
            cx.tree
                .add_child(nav_split, Box::new(ScrollArea::new(NodeId(0))), None, 1);
        let nav_bot_col = cx.tree.add_child(
            nav_bot_scroll,
            Box::new(
                Flex::column()
                    .with_spacing(4.0)
                    .with_padding(EdgeInsets::all(8.0)),
            ),
            None,
            0,
        );
        halcyon::replace_widget!(cx.tree, nav_bot_scroll, ScrollArea::new(nav_bot_col));
        for i in 0..10 {
            cx.tree.add_child(
                nav_bot_col,
                Box::new(Label::new(&format!("List Item {}", i + 1))),
                None,
                i as i16,
            );
        }

        // Close the vertical Navigator split now that both panes exist
        halcyon::replace_widget!(
            cx.tree,
            nav_split,
            SplitPane::vertical(nav_top_scroll, nav_bot_scroll)
                .initial_ratio(0.55)
                .leading_min(80.0)
                .trailing_min(80.0)
        );

        // ── RIGHT: nested SplitPane (Workspace | Inspector) ───────
        let right_split = cx.tree.add_child(
            main_split,
            Box::new(
                SplitPane::horizontal(NodeId(0), NodeId(0))
                    .initial_ratio(0.70)
                    .leading_min(240.0)
                    .trailing_min(180.0),
            ),
            None,
            1,
        );

        // ── CENTER: Workspace ─────────────────────────────────────
        let ws_col = cx.tree.add_child(
            right_split,
            Box::new(Flex::column().with_spacing(0.0)),
            None,
            0,
        );

        // Workspace sub-toolbar
        let ws_subtoolbar = cx.tree.add_child(
            ws_col,
            Box::new(
                Flex::row()
                    .with_spacing(8.0)
                    .with_padding(EdgeInsets::all(8.0)),
            ),
            None,
            0,
        );
        for (i, label) in ["Apply", "Reset"].iter().enumerate() {
            let b = cx.tree.add_child(
                ws_subtoolbar,
                Box::new(Button::new(NodeId(0)).with_padding(6.0)),
                None,
                i as i16,
            );
            let lbl = cx.tree.add_child(b, Box::new(Label::new(*label)), None, 0);
            halcyon::replace_widget!(
                cx.tree,
                b,
                Button::new(lbl).with_padding(6.0).on_click(|| {})
            );
        }
        let ws_seg = halcyon::widgets::segmented_control::SegmentedControl::new(
            vec![
                halcyon::widgets::segmented_control::Segment::new("Overview"),
                halcyon::widgets::segmented_control::Segment::new("Details"),
                halcyon::widgets::segmented_control::Segment::new("History"),
            ],
            0,
        );
        cx.tree.add_child(ws_subtoolbar, Box::new(ws_seg), None, 2);
        let ws_spacer = cx
            .tree
            .add_child(ws_subtoolbar, Box::new(FlexSpacer::new()), None, 3);
        cx.tree.set_flex(ws_spacer, FlexParams::flexible(1.0));
        cx.tree.add_child(
            ws_subtoolbar,
            Box::new(Label::new("12 items").with_size(11.0)),
            None,
            4,
        );

        cx.tree
            .add_child(ws_col, Box::new(Divider::horizontal()), None, 1);

        // Workspace scrollable area with FlowGrid of cards
        let ws_scroll = cx
            .tree
            .add_child(ws_col, Box::new(ScrollArea::new(NodeId(0))), None, 2);
        cx.tree.set_flex(ws_scroll, FlexParams::flexible(1.0));

        let ws_scroll_col = cx.tree.add_child(
            ws_scroll,
            Box::new(
                Flex::column()
                    .with_spacing(8.0)
                    .with_padding(EdgeInsets::all(8.0)),
            ),
            None,
            0,
        );
        halcyon::replace_widget!(cx.tree, ws_scroll, ScrollArea::new(ws_scroll_col));

        let grid = FlowGrid::new(180.0).with_spacing(8.0);
        let card_flex = grid.item_flex_params();
        let grid_id = cx.tree.add_child(ws_scroll_col, Box::new(grid), None, 0);

        // Nine cards, each a Panel::card (title + two content Labels)
        for i in 0..9 {
            let card = cx
                .tree
                .add_child(grid_id, Box::new(Panel::new(NodeId(0))), None, i as i16);
            let card_col =
                cx.tree
                    .add_child(card, Box::new(Flex::column().with_spacing(4.0)), None, 0);
            cx.tree.add_child(
                card_col,
                Box::new(Label::new(&format!("Detail {}", i + 1))),
                None,
                0,
            );
            cx.tree.add_child(
                card_col,
                Box::new(Label::new("Status: nominal").with_size(11.0)),
                None,
                1,
            );
            halcyon::replace_widget!(
                cx.tree,
                card,
                Panel::card(card_col, &format!("Card {}", i + 1))
            );
            cx.tree.set_flex(card, card_flex);
        }

        // ── RIGHT: Inspector ──────────────────────────────────────
        let insp_scroll =
            cx.tree
                .add_child(right_split, Box::new(ScrollArea::new(NodeId(0))), None, 1);
        let insp_col = cx.tree.add_child(
            insp_scroll,
            Box::new(
                Flex::column()
                    .with_spacing(8.0)
                    .with_padding(EdgeInsets::all(8.0)),
            ),
            None,
            0,
        );
        halcyon::replace_widget!(cx.tree, insp_scroll, ScrollArea::new(insp_col));

        // Three inspector GroupBoxes, each with several property rows.
        // Each property row is a Flex::row with a name Label (left) and
        // a value Label (right, right-aligned via FlexSpacer).
        let inspector_sections: &[(&str, &[(&str, &str)])] = &[
            (
                "Properties",
                &[("Name", "Document"), ("Size", "24 px"), ("Format", "RGBA")],
            ),
            (
                "Appearance",
                &[("Theme", "Dark"), ("Tint", "Blue"), ("Opacity", "0.95")],
            ),
            (
                "Behavior",
                &[("Editable", "On"), ("Visible", "On"), ("Locked", "Off")],
            ),
        ];

        for (section_idx, (title, rows)) in inspector_sections.iter().enumerate() {
            let sec_box = cx.tree.add_child(
                insp_col,
                Box::new(GroupBox::new(NodeId(0), *title)),
                None,
                section_idx as i16,
            );
            let sec_col =
                cx.tree
                    .add_child(sec_box, Box::new(Flex::column().with_spacing(2.0)), None, 0);
            halcyon::replace_widget!(
                cx.tree,
                sec_box,
                GroupBox::new(sec_col, *title)
                    .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
            );

            for (row_idx, (name, value)) in rows.iter().enumerate() {
                let row = cx.tree.add_child(
                    sec_col,
                    Box::new(Flex::row().with_spacing(8.0)),
                    None,
                    row_idx as i16,
                );
                cx.tree
                    .add_child(row, Box::new(Label::new(*name).with_size(11.0)), None, 0);
                let row_spacer = cx.tree.add_child(row, Box::new(FlexSpacer::new()), None, 1);
                cx.tree.set_flex(row_spacer, FlexParams::flexible(1.0));
                cx.tree
                    .add_child(row, Box::new(Label::new(*value).with_size(11.0)), None, 2);
            }
        }

        // Close the right horizontal split (Workspace | Inspector)
        halcyon::replace_widget!(
            cx.tree,
            right_split,
            SplitPane::horizontal(ws_col, insp_scroll)
                .initial_ratio(0.70)
                .leading_min(240.0)
                .trailing_min(180.0)
        );

        // Close the outer main split (Navigator | right_split)
        halcyon::replace_widget!(
            cx.tree,
            main_split,
            SplitPane::horizontal(nav_split, right_split)
                .initial_ratio(0.22)
                .leading_min(160.0)
                .trailing_min(360.0)
        );

        // ═══════════════════════════════════════════════════════════
        // Divider above status bar + STATUS BAR (slot 3-4)
        // ═══════════════════════════════════════════════════════════
        cx.tree
            .add_child(outer, Box::new(Divider::horizontal()), None, 3);

        let status_bar = cx.tree.add_child(
            outer,
            Box::new(
                Flex::row()
                    .with_spacing(12.0)
                    .with_padding(EdgeInsets::all(6.0)),
            ),
            None,
            4,
        );
        cx.tree.add_child(
            status_bar,
            Box::new(Label::new("Ready").with_size(11.0)),
            None,
            0,
        );
        let sb_spacer = cx
            .tree
            .add_child(status_bar, Box::new(FlexSpacer::new()), None, 1);
        cx.tree.set_flex(sb_spacer, FlexParams::flexible(1.0));
        cx.tree.add_child(
            status_bar,
            Box::new(Label::new("Items: 12").with_size(11.0)),
            None,
            2,
        );
        cx.tree.add_child(
            status_bar,
            Box::new(Label::new("\u{2502}").with_size(11.0)),
            None,
            3,
        );
        cx.tree.add_child(
            status_bar,
            Box::new(Label::new("Mode: A").with_size(11.0)),
            None,
            4,
        );
        cx.tree.add_child(
            status_bar,
            Box::new(Label::new("\u{2502}").with_size(11.0)),
            None,
            5,
        );
        cx.tree.add_child(
            status_bar,
            Box::new(Label::new("v1.0").with_size(11.0)),
            None,
            6,
        );
    }
}
