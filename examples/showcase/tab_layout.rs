// Showcase — Layout tab content.
// One integrated composition demonstrating Flex (row/column),
// SplitPane (horizontal + vertical, nested), ScrollArea, FlowGrid,
// GroupBox, Panel::card, and how layout primitives compose around
// real data widgets (TreeView, List) into an application-shaped UI.
//
// Structure:
//   Flex::column (fills tab content area)
//   ├── Toolbar         — Flex::row, natural height
//   ├── Main area       — SplitPane horizontal, flex:1
//   │   ├── Navigator   — SplitPane vertical
//   │   │   ├── Top     — TreeView (real, ~10-node hierarchy)
//   │   │   └── Bottom  — List (real, 30 items, auto-labeled)
//   │   └── Right side  — SplitPane horizontal
//   │       ├── Workspace — Flex::column with sub-toolbar + ScrollArea ▸ FlowGrid of 4 Panel::card tiles
//   │       └── Inspector — ScrollArea ▸ stacked GroupBoxes of property rows
//   └── Status bar      — Flex::row, natural height

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::FlexParams;
use halcyon::core::ordered_selection::SelectionMode;
use halcyon::core::paint::Color;
use halcyon::core::scroll_container::HorizontalScrollLink;
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::NodeId;
use halcyon::engines::hierarchical::NodeMeta;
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
use halcyon::widgets::list::List;
use halcyon::widgets::list_view::{CellPainter, DefaultCellPainter, ListView};
use halcyon::widgets::panel::Panel;
use halcyon::widgets::progress_bar::ProgressBar;
use halcyon::widgets::scroll_area::ScrollArea;
use halcyon::widgets::sparkline::{Sparkline, SparklineConfig};
use halcyon::widgets::split_pane::SplitPane;
use halcyon::widgets::tab_bar::{TabBar, TabId};
use halcyon::widgets::tabular_view::Column;
use halcyon::widgets::tabular_view::column::{ColumnId, ColumnModel};
use halcyon::widgets::tabular_view::data_adapter::{
    CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode,
    ValueState,
};
use halcyon::widgets::tabular_view::row::RowId;
use halcyon::widgets::tree_view::TreeView;
use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::*;

/// Build the small mock hierarchy used by the Navigator TreeView.
///
/// Nodes are ordered such that parents precede children; `parent_index`
/// points at the parent's position in the returned Vec.
fn build_navigator_tree() -> Vec<NodeMeta> {
    vec![
        NodeMeta {
            node_id: 0,
            parent_index: None,
            depth: 0,
            has_children: true,
            label: "Root".to_string(),
        },
        NodeMeta {
            node_id: 1,
            parent_index: Some(0),
            depth: 1,
            has_children: true,
            label: "Branch A".to_string(),
        },
        NodeMeta {
            node_id: 2,
            parent_index: Some(1),
            depth: 2,
            has_children: false,
            label: "Leaf 1".to_string(),
        },
        NodeMeta {
            node_id: 3,
            parent_index: Some(1),
            depth: 2,
            has_children: false,
            label: "Leaf 2".to_string(),
        },
        NodeMeta {
            node_id: 4,
            parent_index: Some(1),
            depth: 2,
            has_children: true,
            label: "Sub-branch".to_string(),
        },
        NodeMeta {
            node_id: 5,
            parent_index: Some(4),
            depth: 3,
            has_children: false,
            label: "Leaf A".to_string(),
        },
        NodeMeta {
            node_id: 6,
            parent_index: Some(4),
            depth: 3,
            has_children: false,
            label: "Leaf B".to_string(),
        },
        NodeMeta {
            node_id: 7,
            parent_index: Some(0),
            depth: 1,
            has_children: true,
            label: "Branch B".to_string(),
        },
        NodeMeta {
            node_id: 8,
            parent_index: Some(7),
            depth: 2,
            has_children: false,
            label: "Leaf 3".to_string(),
        },
        NodeMeta {
            node_id: 9,
            parent_index: Some(7),
            depth: 2,
            has_children: false,
            label: "Leaf 4".to_string(),
        },
    ]
}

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
        // TOOLBAR (slot 0) — natural height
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

        for (i, &label) in ["Action", "Edit", "View", "Tools"].iter().enumerate() {
            let b = cx.tree.add_child(
                toolbar,
                Box::new(Button::new(NodeId(0)).with_padding(6.0)),
                None,
                i as i16,
            );
            let lbl = cx.tree.add_child(b, Box::new(Label::new(label)), None, 0);
            halcyon::replace_widget!(
                cx.tree,
                b,
                Button::new(lbl).with_padding(6.0).on_click(|| {})
            );
        }

        let tb_spacer = cx
            .tree
            .add_child(toolbar, Box::new(FlexSpacer::new()), None, 4);
        cx.tree.set_flex(tb_spacer, FlexParams::flexible(1.0));

        cx.tree.add_child(
            toolbar,
            Box::new(Label::new("Default Profile").with_size(11.0)),
            None,
            5,
        );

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
                    .leading_min(180.0)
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

        // Navigator top — real TreeView with mock 10-node hierarchy.
        // Build TreeView via the standard pattern from examples/treeview.rs:
        // capture body + footer + scroll-link BEFORE moving TreeView into a Box.
        let mut tree_view = TreeView::new();
        tree_view.set_tree_data(build_navigator_tree());

        let mut col_model = ColumnModel::new();
        let tree_col = Column::new(180.0);
        let tree_col_id = tree_col.id;
        col_model.push(tree_col);
        tree_view.set_columns(col_model);
        tree_view.set_tree_column(tree_col_id);
        tree_view.set_column_title(tree_col_id, "Name");
        tree_view.set_footer_height(0.0); // no footer in this compact form

        let hscroll_link = tree_view.horizontal_scroll_link();
        let tree_body = tree_view.create_body_widget();
        let tree_footer = tree_view.create_footer_widget();

        // Wrap the entire TreeView (with its internal scroll + body + footer) in
        // a Panel that paints surfaces.content as background. Without this seal,
        // the window's base0 colour bleeds through the scrollbar gutter and the
        // viewport area when the visible row stack does not fill the pane.
        let tree_panel = cx
            .tree
            .add_child(nav_split, Box::new(Panel::new(NodeId(0))), None, 0);

        let tv_id = cx.tree.add_child(tree_panel, Box::new(tree_view), None, 0);

        let tv_scroll = ScrollArea::new_unwired()
            .enable_horizontal_scrollbar(true)
            .with_horizontal_scroll_link(hscroll_link);
        let tv_scroll_id = cx.tree.add_child(tv_id, Box::new(tv_scroll), None, 0);

        let tv_body_id = cx
            .tree
            .add_child(tv_scroll_id, Box::new(tree_body), None, 0);

        if let Some(node) = cx.tree.node_mut(tv_scroll_id) {
            if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                sa.wire_content(tv_body_id);
            }
        }

        cx.tree.add_child(tv_id, Box::new(tree_footer), None, 1);

        halcyon::replace_widget!(
            cx.tree,
            tree_panel,
            Panel::new(tv_id).with_background(Color::from_srgb(0.96, 0.96, 0.96, 1.0))
        );

        // Navigator bottom — real List with 30 auto-labeled items.
        // List paints "Item N" rows internally (SPEC-HAL-094); no custom
        // label hook without ListView+DataSource machinery, which is
        // heavier than this layout demo needs.
        let mut list = List::new(SelectionMode::Multi);
        list.set_item_count(30);

        let list_panel = cx
            .tree
            .add_child(nav_split, Box::new(Panel::new(NodeId(0))), None, 1);

        let list_scroll = ScrollArea::new_unwired().with_content_size(180.0, 30.0 * 24.0);
        let list_scroll_id = cx
            .tree
            .add_child(list_panel, Box::new(list_scroll), None, 0);

        let list_id = cx.tree.add_child(list_scroll_id, Box::new(list), None, 0);

        if let Some(node) = cx.tree.node_mut(list_scroll_id) {
            if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                sa.wire_content(list_id);
            }
        }

        halcyon::replace_widget!(
            cx.tree,
            list_panel,
            Panel::new(list_scroll_id).with_background(Color::from_srgb(0.96, 0.96, 0.96, 1.0))
        );

        // Close the vertical Navigator split now that both panes exist.
        halcyon::replace_widget!(
            cx.tree,
            nav_split,
            SplitPane::vertical(tree_panel, list_panel)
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
                    .trailing_min(200.0),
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
        for (i, &label) in ["Apply", "Reset"].iter().enumerate() {
            let b = cx.tree.add_child(
                ws_subtoolbar,
                Box::new(Button::new(NodeId(0)).with_padding(6.0)),
                None,
                i as i16,
            );
            let lbl = cx.tree.add_child(b, Box::new(Label::new(label)), None, 0);
            halcyon::replace_widget!(
                cx.tree,
                b,
                Button::new(lbl).with_padding(6.0).on_click(|| {})
            );
        }
        let ws_spacer = cx
            .tree
            .add_child(ws_subtoolbar, Box::new(FlexSpacer::new()), None, 2);
        cx.tree.set_flex(ws_spacer, FlexParams::flexible(1.0));
        cx.tree.add_child(
            ws_subtoolbar,
            Box::new(Label::new("Workspace").with_size(11.0)),
            None,
            3,
        );

        cx.tree
            .add_child(ws_col, Box::new(Divider::horizontal()), None, 1);

        // Workspace scrollable area with FlowGrid of cards.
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

        // Empty workspace placeholder. A professional tool shows an empty work
        // surface when nothing is open — not decorative card tiles. Substantive
        // Workspace content (real Plot / TabularView / TextArea) is a separate
        // task; this is the honest empty state.
        let ws_spacer_top = cx
            .tree
            .add_child(ws_scroll_col, Box::new(FlexSpacer::new()), None, 0);
        cx.tree.set_flex(ws_spacer_top, FlexParams::flexible(1.0));

        cx.tree.add_child(
            ws_scroll_col,
            Box::new(Label::new("Empty workspace").with_size(11.0)),
            None,
            1,
        );

        let ws_spacer_bot = cx
            .tree
            .add_child(ws_scroll_col, Box::new(FlexSpacer::new()), None, 2);
        cx.tree.set_flex(ws_spacer_bot, FlexParams::flexible(1.0));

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

        // Three inspector GroupBoxes, each with property rows (Flex::row +
        // FlexSpacer for right-alignment). These are honest layout demos —
        // a Label-Spacer-Label row arrangement, not a fake widget.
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

        for (section_idx, &(title, rows)) in inspector_sections.iter().enumerate() {
            let sec_box = cx.tree.add_child(
                insp_col,
                Box::new(GroupBox::new(NodeId(0), title)),
                None,
                section_idx as i16,
            );
            let sec_col =
                cx.tree
                    .add_child(sec_box, Box::new(Flex::column().with_spacing(2.0)), None, 0);
            halcyon::replace_widget!(
                cx.tree,
                sec_box,
                GroupBox::new(sec_col, title)
                    .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
            );

            for (row_idx, &(name, value)) in rows.iter().enumerate() {
                let row = cx.tree.add_child(
                    sec_col,
                    Box::new(Flex::row().with_spacing(8.0)),
                    None,
                    row_idx as i16,
                );
                cx.tree
                    .add_child(row, Box::new(Label::new(name).with_size(11.0)), None, 0);
                let row_spacer = cx.tree.add_child(row, Box::new(FlexSpacer::new()), None, 1);
                cx.tree.set_flex(row_spacer, FlexParams::flexible(1.0));
                cx.tree
                    .add_child(row, Box::new(Label::new(value).with_size(11.0)), None, 2);
            }
        }

        // Close the right horizontal split (Workspace | Inspector).
        halcyon::replace_widget!(
            cx.tree,
            right_split,
            SplitPane::horizontal(ws_col, insp_scroll)
                .initial_ratio(0.70)
                .leading_min(240.0)
                .trailing_min(200.0)
        );

        // Close the outer main split (Navigator | right_split).
        halcyon::replace_widget!(
            cx.tree,
            main_split,
            SplitPane::horizontal(nav_split, right_split)
                .initial_ratio(0.22)
                .leading_min(180.0)
                .trailing_min(360.0)
        );

        // ═══════════════════════════════════════════════════════════
        // Divider above status bar + STATUS BAR (slots 3-4)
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
            Box::new(Label::new("Items: 30").with_size(11.0)),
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
