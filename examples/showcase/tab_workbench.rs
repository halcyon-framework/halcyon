// Showcase — Workbench tab: dense batch-processing / configuration console.
//
// SCAFFOLD SHELL ONLY. Establishes the region skeleton:
//   command bar  ->  SplitPane(Navigator | Workspace)  ->  console status strip
// Region interiors (source tree, presets, pipeline table, transform-panel
// wall, inspector) are filled by subsequent tasks. Placeholders mark each region.

use halcyon::core::app::ScreenFrameContext;
use halcyon::core::layout::FlexParams;
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::*;
use halcyon::widgets::divider::Divider;
use halcyon::widgets::split_pane::SplitPane;
use halcyon::core::scroll_container::HorizontalScrollLink;
use halcyon::core::widget::Widget;
use halcyon::engines::hierarchical::NodeMeta;
use halcyon::widgets::scroll_area::ScrollArea;
use halcyon::widgets::tabular_view::Column;
use halcyon::widgets::tabular_view::column::ColumnModel;
use halcyon::widgets::tree_view::TreeView;
use halcyon::widgets::list_view::ListView;
use halcyon::widgets::tabular_view::column::ColumnId;
use halcyon::widgets::tabular_view::data_adapter::{
    CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode,
    ValueState,
};
use halcyon::widgets::tabular_view::row::RowId;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use super::*;

/// Mock asset / data-pipeline source hierarchy for the Workbench Navigator.
/// Flat pre-order `Vec<NodeMeta>` (node_id == index) — the same shape TreeView
/// consumes in the Layout tab. Snapshot only; no live filesystem source.
fn workbench_source_tree() -> Vec<NodeMeta> {
    let n = |node_id: u64,
             parent_index: Option<usize>,
             depth: u32,
             has_children: bool,
             label: &str| {
        NodeMeta {
            node_id,
            parent_index,
            depth,
            has_children,
            label: label.to_string(),
        }
    };
    vec![
        n(0, None, 0, true, "project"),
        n(1, Some(0), 1, true, "inbox"),
        n(2, Some(1), 2, true, "batch_2026-06-03"),
        n(3, Some(2), 3, false, "frame_0001.exr"),
        n(4, Some(2), 3, false, "frame_0002.exr"),
        n(5, Some(2), 3, false, "frame_0003.exr"),
        n(6, Some(1), 2, true, "batch_2026-06-02"),
        n(7, Some(6), 3, false, "scan_a.tiff"),
        n(8, Some(6), 3, false, "scan_b.tiff"),
        n(9, Some(0), 1, true, "staging"),
        n(10, Some(9), 2, false, "normalized"),
        n(11, Some(9), 2, false, "proxies"),
        n(12, Some(0), 1, true, "output"),
        n(13, Some(12), 2, false, "delivery"),
        n(14, Some(12), 2, false, "archive"),
    ]
}

/// Saved transform-chain presets for the Workbench Navigator. Single-column,
/// in-memory, snapshot DataSource (SPEC-HAL-188) — the same shape the List View
/// tab uses, narrowed to one "Preset" column.
struct PresetSource {
    rows: Vec<RowId>,
    index_by_id: HashMap<RowId, usize>,
    names: Vec<&'static str>,
    name_col: Option<ColumnId>,
    pending_events: Vec<DataInvalidationEvent>,
}

impl PresetSource {
    fn new() -> Self {
        let names = vec![
            "Resize — 2048px longest edge",
            "Strip EXIF + GPS",
            "Transcode — H.265 / CRF 18",
            "Color — Rec.709 to sRGB",
            "Denoise — NLM (strong)",
            "Sharpen — unsharp 0.8",
            "Watermark — bottom-right",
            "Proxy — quarter-res ProRes",
            "Rename — sequence ####",
            "Archive — tar + zstd-19",
        ];
        let rows: Vec<RowId> = (0..names.len()).map(|_| RowId::new()).collect();
        let index_by_id: HashMap<RowId, usize> =
            rows.iter().enumerate().map(|(i, r)| (*r, i)).collect();
        Self {
            rows,
            index_by_id,
            names,
            name_col: None,
            pending_events: Vec::new(),
        }
    }

    fn set_name_col(&mut self, col: ColumnId) {
        self.name_col = Some(col);
    }
}

impl DataSource for PresetSource {
    fn row_ids(&self) -> &[RowId] {
        &self.rows
    }

    fn extent(&self) -> Extent {
        Extent::Exact(self.rows.len())
    }

    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot
    }

    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        let Some(idx) = self.index_by_id.get(&row).copied() else {
            return ValueState::Missing;
        };
        if Some(column) == self.name_col {
            ValueState::Ready(CellValue::String(self.names[idx].to_string()))
        } else {
            ValueState::Missing
        }
    }

    fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        std::mem::take(&mut self.pending_events)
    }
}

impl ShowcaseScreen {
    pub(super) fn build_workbench(&mut self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        // Outer column fills the tab content area. Fixed layout (no outer
        // ScrollArea) so the SplitPane gets a bounded height from above.
        let outer = cx
            .tree
            .add_child(parent, Box::new(Flex::column().with_spacing(0.0)), None, 0);
        cx.tree.set_flex(outer, FlexParams::flexible(1.0));

        // -- Command bar (slot 0) — natural height ------------------
        let cmd_bar = cx.tree.add_child(
            outer,
            Box::new(
                Flex::row()
                    .with_spacing(8.0)
                    .with_padding(EdgeInsets::all(8.0)),
            ),
            None,
            0,
        );
        for (i, &label) in ["File", "Edit", "View", "Process", "Help"].iter().enumerate() {
            let b = cx.tree.add_child(
                cmd_bar,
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
        let cmd_spacer = cx
            .tree
            .add_child(cmd_bar, Box::new(FlexSpacer::new()), None, 5);
        cx.tree.set_flex(cmd_spacer, FlexParams::flexible(1.0));
        cx.tree.add_child(
            cmd_bar,
            Box::new(Label::new("Profile: Default").with_size(11.0)),
            None,
            6,
        );

        cx.tree
            .add_child(outer, Box::new(Divider::horizontal()), None, 1);

        // -- Main area (slot 2) — SplitPane: Navigator | Workspace --
        let main_split = cx.tree.add_child(
            outer,
            Box::new(
                SplitPane::horizontal(NodeId(0), NodeId(0))
                    .initial_ratio(0.20)
                    .leading_min(180.0)
                    .trailing_min(360.0),
            ),
            None,
            2,
        );
        cx.tree.set_flex(main_split, FlexParams::flexible(1.0));

        // ── LEFT: Navigator — SplitPane vertical (source tree / presets) ──
        let nav_split = cx.tree.add_child(
            main_split,
            Box::new(
                SplitPane::vertical(NodeId(0), NodeId(0))
                    .initial_ratio(0.6)
                    .leading_min(120.0)
                    .trailing_min(80.0),
            ),
            None,
            0,
        );

        // Navigator top — real TreeView over the mock source hierarchy.
        // Capture body + footer + scroll-link BEFORE moving TreeView into a
        // Box (standard pattern from the Layout tab). TreeView mounts directly
        // under nav_split — a single-child Panel wrap breaks the SPEC-HAL-154
        // seal path.
        let mut tree_view = TreeView::new();
        tree_view.set_tree_data(workbench_source_tree());

        let mut col_model = ColumnModel::new();
        let tree_col = Column::new(180.0).with_flex(1.0).with_min_width(180.0);
        let tree_col_id = tree_col.id;
        col_model.push(tree_col);
        tree_view.set_columns(col_model);
        tree_view.set_tree_column(tree_col_id);
        tree_view.set_column_title(tree_col_id, "Source");
        tree_view.set_footer_height(0.0);

        let hscroll_link = tree_view.horizontal_scroll_link();
        let tree_body = tree_view.create_body_widget();
        let tree_footer = tree_view.create_footer_widget();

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

        // Navigator bottom — real ListView of saved presets (single "Preset"
        // column, virtualized, selectable). Same mount pattern as the List View
        // tab: ListView -> ScrollArea(body) -> footer, content wired explicitly.
        let mut presets = ListView::new(PresetSource::new());
        let preset_col = presets.add_column_raw(
            "Preset",
            Column::new(180.0).with_flex(1.0).with_min_width(160.0),
        );
        presets.adapter_mut().source_mut().set_name_col(preset_col);
        presets.set_footer_height(0.0);

        let preset_hscroll_link = HorizontalScrollLink::new();
        let preset_hscroll_freeze = Rc::new(Cell::new(false));
        presets.set_horizontal_scroll_link(
            preset_hscroll_link.clone(),
            preset_hscroll_freeze.clone(),
        );

        let preset_body = presets.create_body_widget();
        let preset_footer = presets.create_footer_widget();

        let presets_id = cx.tree.add_child(nav_split, Box::new(presets), None, 1);

        let preset_scroll = ScrollArea::new_unwired()
            .enable_horizontal_scrollbar(true)
            .with_horizontal_scroll_link(preset_hscroll_link)
            .with_horizontal_freeze(preset_hscroll_freeze);
        let preset_scroll_id = cx
            .tree
            .add_child(presets_id, Box::new(preset_scroll), None, 0);

        let preset_body_id = cx
            .tree
            .add_child(preset_scroll_id, Box::new(preset_body), None, 0);

        if let Some(node) = cx.tree.node_mut(preset_scroll_id) {
            if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                sa.wire_content(preset_body_id);
            }
        }

        cx.tree
            .add_child(presets_id, Box::new(preset_footer), None, 1);

        // Close the vertical Navigator split now that both panes exist.
        halcyon::replace_widget!(
            cx.tree,
            nav_split,
            SplitPane::vertical(tv_id, presets_id)
                .initial_ratio(0.6)
                .leading_min(120.0)
                .trailing_min(80.0)
        );

        // Right region placeholder.
        let work_region = cx.tree.add_child(
            main_split,
            Box::new(Flex::column().with_padding(EdgeInsets::all(8.0))),
            None,
            1,
        );
        cx.tree.add_child(
            work_region,
            Box::new(Label::new(
                "Workspace — pipeline table + transform panels + inspector",
            )),
            None,
            0,
        );

        // Bind the real child node ids into the split.
        halcyon::replace_widget!(
            cx.tree,
            main_split,
            SplitPane::horizontal(nav_split, work_region)
                .initial_ratio(0.20)
                .leading_min(180.0)
                .trailing_min(360.0)
        );

        cx.tree
            .add_child(outer, Box::new(Divider::horizontal()), None, 3);

        // -- Console status strip (slot 4) — natural height --------
        let status = cx.tree.add_child(
            outer,
            Box::new(
                Flex::row()
                    .with_spacing(16.0)
                    .with_padding(EdgeInsets::all(6.0)),
            ),
            None,
            4,
        );
        cx.tree
            .add_child(status, Box::new(Label::new("0 objects")), None, 0);
        cx.tree
            .add_child(status, Box::new(Label::new("\u{2502}")), None, 1);
        cx.tree
            .add_child(status, Box::new(Label::new("Ready")), None, 2);
        let status_spacer = cx
            .tree
            .add_child(status, Box::new(FlexSpacer::new()), None, 3);
        cx.tree.set_flex(status_spacer, FlexParams::flexible(1.0));
    }
}
