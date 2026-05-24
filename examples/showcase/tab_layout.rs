// Showcase — Layout tab content.
// One integrated composition demonstrating Flex (row/column),
// SplitPane (horizontal + vertical, nested), ScrollArea, and how layout
// primitives compose around real data widgets (TreeView, List,
// PropertyEditor v2) into an application-shaped UI.
//
// Structure:
//   Flex::column (fills tab content area)
//   ├── Toolbar         — Flex::row, natural height
//   ├── Main area       — SplitPane horizontal, flex:1
//   │   ├── Navigator   — SplitPane vertical
//   │   │   ├── Top     — TreeView (real, 10-node hierarchy)
//   │   │   └── Bottom  — List (real, 30 items)
//   │   └── Right side  — SplitPane horizontal
//   │       ├── Workspace — Flex::column with sub-toolbar + empty-state placeholder
//   │       └── Inspector — PropertyEditor v2 (3 sections × 3 editable String rows)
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
use halcyon::widgets::property_editor_v2::{
    Cell as PeCell, CellSource, PropertyDataSource, PropertyEditor, PropertyNode, PropertyNodeKind,
    PropertyValue, RowArchetype,
};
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
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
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

/// In-memory PropertyDataSource backing the Layout-tab Inspector.
///
/// Three Section rows (Properties / Appearance / Behavior), three Data rows
/// per section. Each row carries a typed `PropertyValue` matching its
/// semantic kind — String, Integer, Float, Bool, Choice, Color — so PE v2
/// mounts the correct editor per cell (SPEC-HAL-260A §6.2). Mirrors the
/// pattern in `examples/property_editor_v2.rs` adapted to a single Value
/// column. Edits commit through `commit_cell`, which inserts the new
/// value and bumps `revision` so the next paint reads it back.
struct InspectorSource {
    nodes: Vec<PropertyNode>,
    cells: HashMap<(u64, ColumnId), PeCell>,
    value_col_id: ColumnId,
    revision: u64,
    next_id: u64,
}

impl InspectorSource {
    fn new(value_col_id: ColumnId) -> Self {
        let mut s = Self {
            nodes: Vec::new(),
            cells: HashMap::new(),
            value_col_id,
            revision: 1,
            next_id: 1,
        };
        s.populate();
        s
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn add_section(&mut self, label: &str) -> u64 {
        let id = self.alloc_id();
        self.nodes.push(PropertyNode {
            node_id: id,
            label: label.into(),
            parent_id: None,
            kind: PropertyNodeKind::Section,
        });
        id
    }

    /// Add a Data row carrying a typed `PropertyValue`. PE v2 dispatches
    /// to the correct editor per variant (SPEC-HAL-260A §6.2): String →
    /// TextField, Integer/Float → SpinBox, Bool → always-mounted Checkbox,
    /// Choice → ComboBox, Color → ColorPickerField. Mirrors the pattern
    /// in `examples/property_editor_v2.rs` `DemoSource::add_property`,
    /// adapted to the showcase's single Value column.
    fn add_property(&mut self, label: &str, parent_id: u64, value: PropertyValue) {
        let id = self.alloc_id();
        self.nodes.push(PropertyNode {
            node_id: id,
            label: label.into(),
            parent_id: Some(parent_id),
            kind: PropertyNodeKind::Data,
        });
        let editable = value.is_editable();
        self.cells
            .insert((id, self.value_col_id), PeCell::new(value, editable));
    }

    fn populate(&mut self) {
        let properties = self.add_section("Properties");
        self.add_property("Name", properties, PropertyValue::String("Document".into()));
        self.add_property("Size", properties, PropertyValue::Integer(24));
        self.add_property(
            "Format",
            properties,
            PropertyValue::Choice {
                selected: 1,
                options: vec!["RGB".into(), "RGBA".into(), "HSL".into(), "CMYK".into()],
            },
        );

        let appearance = self.add_section("Appearance");
        self.add_property(
            "Theme",
            appearance,
            PropertyValue::Choice {
                selected: 1,
                options: vec!["Light".into(), "Dark".into(), "System".into()],
            },
        );
        self.add_property(
            "Tint",
            appearance,
            PropertyValue::Color(Color::from_hex(0x4888C8)),
        );
        self.add_property("Opacity", appearance, PropertyValue::Float(0.95));

        let behavior = self.add_section("Behavior");
        self.add_property("Editable", behavior, PropertyValue::Bool(true));
        self.add_property("Visible", behavior, PropertyValue::Bool(true));
        self.add_property("Locked", behavior, PropertyValue::Bool(false));
    }
}

impl CellSource for InspectorSource {
    fn cell(&self, row_id: u64, column_id: ColumnId) -> Option<PeCell> {
        self.cells.get(&(row_id, column_id)).cloned()
    }

    fn row_archetype(&self, row_id: u64) -> RowArchetype {
        self.nodes
            .iter()
            .find(|n| n.node_id == row_id)
            .map_or(RowArchetype::Data, |n| match n.kind {
                PropertyNodeKind::Data => RowArchetype::Data,
                PropertyNodeKind::Section | PropertyNodeKind::SubSection => RowArchetype::Band,
            })
    }

    fn commit_cell(&mut self, row_id: u64, column_id: ColumnId, new_value: PropertyValue) -> bool {
        let editable = new_value.is_editable();
        self.cells
            .insert((row_id, column_id), PeCell::new(new_value, editable));
        self.revision += 1;
        true
    }

    fn revision(&self) -> u64 {
        self.revision
    }
}

impl PropertyDataSource for InspectorSource {
    fn nodes(&self) -> Vec<PropertyNode> {
        self.nodes
            .iter()
            .map(|n| PropertyNode {
                node_id: n.node_id,
                label: n.label.clone(),
                parent_id: n.parent_id,
                kind: n.kind,
            })
            .collect()
    }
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

        // TreeView mounted directly under nav_split. SplitPane.layout routes
        // child layout via cx.layout_child(children[0]) which invokes the
        // dispatcher that seals ScrollArea's DeferredWiring (SPEC-HAL-154).
        // Wrapping TreeView in a single-child Panel (B1D) broke that call path.
        let tv_id = cx.tree.add_child(nav_split, Box::new(tree_view), None, 0);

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

        // Navigator bottom — real List with 30 auto-labeled items.
        // List paints "Item N" rows internally (SPEC-HAL-094); no custom
        // label hook without ListView+DataSource machinery, which is
        // heavier than this layout demo needs.
        let mut list = List::new(SelectionMode::Multi);
        list.set_item_count(30);

        // List + ScrollArea mounted directly under nav_split (same reasoning
        // as TreeView above — Panel-wrap broke the SPEC-HAL-154 seal path).
        let list_scroll = ScrollArea::new_unwired().with_content_size(180.0, 30.0 * 24.0);
        let list_scroll_id = cx.tree.add_child(nav_split, Box::new(list_scroll), None, 1);

        let list_id = cx.tree.add_child(list_scroll_id, Box::new(list), None, 0);

        if let Some(node) = cx.tree.node_mut(list_scroll_id) {
            if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                sa.wire_content(list_id);
            }
        }

        // Close the vertical Navigator split now that both panes exist.
        halcyon::replace_widget!(
            cx.tree,
            nav_split,
            SplitPane::vertical(tv_id, list_scroll_id)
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
        // Inspector is a real PropertyEditor v2 (SPEC-HAL-260A). Three
        // Section rows (Properties / Appearance / Behavior) with three
        // editable String rows each. PE is mounted directly under
        // right_split (matching TreeView's mount under nav_split at line
        // 375 of this file). The canonical PE mount per
        // examples/property_editor_v2.rs:669-685 is
        //   PropertyEditor → ScrollArea → body
        // with PE as the direct child of a parent that supplies a
        // bounded max_height. SplitPane supplies that bounded constraint
        // by slot. Wrapping PE in an outer ScrollArea (B1F's prior
        // shape) gave PE an unbounded max_height; PE::layout then
        // computed body_h against ∞ and the body never received a
        // paintable allocation — Inspector painted only the column
        // header strip, body was empty.
        let mut editor = PropertyEditor::new();
        editor.add_name_column("Property");
        let value_col_id = editor.add_value_column("Value");

        let source = Rc::new(RefCell::new(InspectorSource::new(value_col_id)));
        editor.set_data_source(source);

        let pe_body = editor.create_body_widget();

        let pe_id = cx.tree.add_child(right_split, Box::new(editor), None, 1);

        let pe_scroll = ScrollArea::new_unwired();
        let pe_scroll_id = cx.tree.add_child(pe_id, Box::new(pe_scroll), None, 0);

        let pe_body_id = cx.tree.add_child(pe_scroll_id, Box::new(pe_body), None, 0);

        if let Some(node) = cx.tree.node_mut(pe_scroll_id) {
            if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                sa.wire_content(pe_body_id);
            }
        }

        // Close the right horizontal split (Workspace | Inspector).
        halcyon::replace_widget!(
            cx.tree,
            right_split,
            SplitPane::horizontal(ws_col, pe_id)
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
