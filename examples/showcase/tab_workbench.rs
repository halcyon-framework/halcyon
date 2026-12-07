// Showcase — Workbench tab: dense batch-processing / configuration console.
//
// The Navigator and Workspace split panes host the source tree, saved presets,
// pipeline table, transform controls and inspector. The Navigator, Pipeline
// and Inspector use the shared TreeView, ListView and PropertyEditor recipes.

use halcyon::{
    core::{
        app::ScreenFrameContext,
        composition::{flex, group_box, list_view, mount, property_editor, scroll_area, tree_view},
        layout::FlexParams,
        math::RectF,
        paint::Color,
        text_engine::GlyphRun,
        widget::PaintContext,
        widget_tree::NodeId,
    },
    engines::hierarchical::NodeMeta,
    prelude::*,
    widgets::{
        divider::Divider,
        list_view::{CellPainter, DefaultCellPainter, ListView},
        property_editor::{Cell as PeCell, CellSource, PropertyDataSource, PropertyEditor, PropertyNode, PropertyNodeKind, PropertyValue, RowArchetype},
        split_pane::{SplitPane, SplitPaneDividerVisibility, SplitPaneInteractionPolicy},
        tabular_view::{
            Column,
            column::{ColumnId, ColumnModel},
            data_adapter::{CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode, ValueState},
            row::RowId,
        },
        tree_view::TreeView,
    },
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

use super::*;

/// Mock asset / data-pipeline source hierarchy for the Workbench Navigator.
/// Flat pre-order `Vec<NodeMeta>` (node_id == index) — the same shape TreeView
/// consumes in the Layout tab. Snapshot only; no live filesystem source.
fn workbench_source_tree() -> Vec<NodeMeta> {
    let n = |node_id: u64, parent_index: Option<usize>, depth: u32, has_children: bool, label: &str| NodeMeta {
        node_id,
        parent_index,
        depth,
        has_children,
        label: label.to_string(),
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
    rows:           Vec<RowId>,
    index_by_id:    HashMap<RowId, usize>,
    names:          Vec<&'static str>,
    name_col:       Option<ColumnId>,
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
        let index_by_id: HashMap<RowId, usize> = rows.iter().enumerate().map(|(i, r)| (*r, i)).collect();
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

/// One row of the Workbench pipeline table.
struct PipelineRow {
    source:   &'static str,
    stage:    &'static str,
    progress: f64,
    status:   &'static str,
    size:     &'static str,
    eta:      &'static str,
}

/// Mock asset-pipeline job table. Six columns, in-memory, snapshot
/// DataSource (SPEC-HAL-188). Progress is a fraction in [0,1]; the painter
/// renders it as a bar. Status is one of Running/Done/Queued/Failed/Paused;
/// the painter renders it as a colored pill.
struct PipelineSource {
    rows:           Vec<RowId>,
    index_by_id:    HashMap<RowId, usize>,
    data:           Vec<PipelineRow>,
    col_source:     Option<ColumnId>,
    col_stage:      Option<ColumnId>,
    col_progress:   Option<ColumnId>,
    col_status:     Option<ColumnId>,
    col_size:       Option<ColumnId>,
    col_eta:        Option<ColumnId>,
    pending_events: Vec<DataInvalidationEvent>,
}

impl PipelineSource {
    fn new() -> Self {
        let data = vec![
            PipelineRow {
                source:   "plate_A_0001.exr",
                stage:    "Color",
                progress: 1.00,
                status:   "Done",
                size:     "61.4 MB",
                eta:      "\u{2014}",
            },
            PipelineRow {
                source:   "plate_A_0002.exr",
                stage:    "Color",
                progress: 1.00,
                status:   "Done",
                size:     "60.9 MB",
                eta:      "\u{2014}",
            },
            PipelineRow {
                source:   "plate_A_0003.exr",
                stage:    "Transcode",
                progress: 0.82,
                status:   "Running",
                size:     "58.2 MB",
                eta:      "00:07",
            },
            PipelineRow {
                source:   "plate_A_0004.exr",
                stage:    "Transcode",
                progress: 0.64,
                status:   "Running",
                size:     "59.1 MB",
                eta:      "00:11",
            },
            PipelineRow {
                source:   "plate_A_0005.exr",
                stage:    "Denoise",
                progress: 0.41,
                status:   "Running",
                size:     "62.0 MB",
                eta:      "00:18",
            },
            PipelineRow {
                source:   "plate_A_0006.exr",
                stage:    "Denoise",
                progress: 0.00,
                status:   "Queued",
                size:     "61.7 MB",
                eta:      "\u{2014}",
            },
            PipelineRow {
                source:   "scan_014.tiff",
                stage:    "Normalize",
                progress: 0.00,
                status:   "Queued",
                size:     "12.8 MB",
                eta:      "\u{2014}",
            },
            PipelineRow {
                source:   "scan_015.tiff",
                stage:    "Normalize",
                progress: 0.00,
                status:   "Queued",
                size:     "12.6 MB",
                eta:      "\u{2014}",
            },
            PipelineRow {
                source:   "scan_016.tiff",
                stage:    "Ingest",
                progress: 0.97,
                status:   "Running",
                size:     "12.9 MB",
                eta:      "00:01",
            },
            PipelineRow {
                source:   "frame_0001.exr",
                stage:    "Color",
                progress: 1.00,
                status:   "Done",
                size:     "47.3 MB",
                eta:      "\u{2014}",
            },
            PipelineRow {
                source:   "frame_0002.exr",
                stage:    "Color",
                progress: 1.00,
                status:   "Done",
                size:     "47.1 MB",
                eta:      "\u{2014}",
            },
            PipelineRow {
                source:   "frame_0003.exr",
                stage:    "Proxy",
                progress: 0.55,
                status:   "Running",
                size:     "47.6 MB",
                eta:      "00:09",
            },
            PipelineRow {
                source:   "frame_0004.exr",
                stage:    "Proxy",
                progress: 0.00,
                status:   "Paused",
                size:     "47.4 MB",
                eta:      "\u{2014}",
            },
            PipelineRow {
                source:   "frame_0005.exr",
                stage:    "Watermark",
                progress: 0.00,
                status:   "Queued",
                size:     "47.8 MB",
                eta:      "\u{2014}",
            },
            PipelineRow {
                source:   "take_22_master.mov",
                stage:    "Transcode",
                progress: 0.33,
                status:   "Running",
                size:     "1.21 GB",
                eta:      "02:14",
            },
            PipelineRow {
                source:   "take_23_master.mov",
                stage:    "Transcode",
                progress: 0.00,
                status:   "Queued",
                size:     "1.18 GB",
                eta:      "\u{2014}",
            },
            PipelineRow {
                source:   "take_19_master.mov",
                stage:    "Transcode",
                progress: 0.00,
                status:   "Failed",
                size:     "1.24 GB",
                eta:      "\u{2014}",
            },
            PipelineRow {
                source:   "hdr_pano_01.exr",
                stage:    "Normalize",
                progress: 0.00,
                status:   "Failed",
                size:     "184 MB",
                eta:      "\u{2014}",
            },
            PipelineRow {
                source:   "hdr_pano_02.exr",
                stage:    "Normalize",
                progress: 0.71,
                status:   "Running",
                size:     "181 MB",
                eta:      "00:05",
            },
            PipelineRow {
                source:   "delivery_v3.mp4",
                stage:    "Archive",
                progress: 0.88,
                status:   "Running",
                size:     "742 MB",
                eta:      "00:04",
            },
            PipelineRow {
                source:   "delivery_v2.mp4",
                stage:    "Archive",
                progress: 1.00,
                status:   "Done",
                size:     "731 MB",
                eta:      "\u{2014}",
            },
            PipelineRow {
                source:   "proxy_set_0007.mov",
                stage:    "Proxy",
                progress: 0.00,
                status:   "Queued",
                size:     "96.0 MB",
                eta:      "\u{2014}",
            },
        ];
        let rows: Vec<RowId> = (0..data.len()).map(|_| RowId::new()).collect();
        let index_by_id: HashMap<RowId, usize> = rows.iter().enumerate().map(|(i, r)| (*r, i)).collect();
        Self {
            rows,
            index_by_id,
            data,
            col_source: None,
            col_stage: None,
            col_progress: None,
            col_status: None,
            col_size: None,
            col_eta: None,
            pending_events: Vec::new(),
        }
    }

    fn set_columns(&mut self, source: ColumnId, stage: ColumnId, progress: ColumnId, status: ColumnId, size: ColumnId, eta: ColumnId) {
        self.col_source = Some(source);
        self.col_stage = Some(stage);
        self.col_progress = Some(progress);
        self.col_status = Some(status);
        self.col_size = Some(size);
        self.col_eta = Some(eta);
    }

    /// Aggregate status counts for the toolbar summary, computed from the
    /// in-memory rows so the line can never drift from the table contents.
    fn summary_line(&self) -> String {
        let total = self.data.len();
        let mut running = 0usize;
        let mut queued = 0usize;
        let mut failed = 0usize;
        for r in &self.data {
            match r.status {
                "Running" => running += 1,
                "Queued" => queued += 1,
                "Failed" => failed += 1,
                _ => {}
            }
        }
        format!("{} jobs \u{00B7} {} running \u{00B7} {} queued \u{00B7} {} failed", total, running, queued, failed)
    }
}

impl DataSource for PipelineSource {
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
        let r = &self.data[idx];
        if Some(column) == self.col_source {
            ValueState::Ready(CellValue::String(r.source.to_string()))
        } else if Some(column) == self.col_stage {
            ValueState::Ready(CellValue::String(r.stage.to_string()))
        } else if Some(column) == self.col_progress {
            ValueState::Ready(CellValue::Float(r.progress))
        } else if Some(column) == self.col_status {
            ValueState::Ready(CellValue::String(r.status.to_string()))
        } else if Some(column) == self.col_size {
            ValueState::Ready(CellValue::String(r.size.to_string()))
        } else if Some(column) == self.col_eta {
            ValueState::Ready(CellValue::String(r.eta.to_string()))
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

/// Pipeline-table cell painter. Progress column -> inline bar + percent label.
/// Status column -> tinted rounded pill with a same-hue label. Every other
/// column falls through to `DefaultCellPainter` (text). All colors are
/// theme-resolved (semantic / accents / surfaces).
struct WorkbenchPipelinePainter {
    progress_col: ColumnId,
    status_col:   ColumnId,
}

impl CellPainter for WorkbenchPipelinePainter {
    fn paint_cell(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        row_id: RowId,
        column_id: ColumnId,
        value: ValueState<CellValue>,
        shaped: Option<&GlyphRun>,
        selected: bool,
        font_size: f32,
        text_padding: f32,
    ) {
        // Progress — inline bar + right-aligned percent.
        if column_id == self.progress_col {
            let frac = match &value {
                ValueState::Ready(CellValue::Float(f)) => (*f as f32).clamp(0.0, 1.0),
                ValueState::Ready(CellValue::Int(n)) => (*n as f32 / 100.0).clamp(0.0, 1.0),
                _ => 0.0,
            };
            let label = format!("{}%", (frac * 100.0).round() as i32);
            let run = cx.text_engine.shape(&label, font_size);
            let label_gap = 8.0;
            let bar_h = 6.0;
            let bar_x = rect.x + text_padding;
            let bar_y = rect.y + (rect.height - bar_h) / 2.0;
            let bar_w = (rect.width - text_padding * 2.0 - run.width - label_gap).max(0.0);
            cx.scene.push_rect(
                RectF {
                    x:      bar_x,
                    y:      bar_y,
                    width:  bar_w,
                    height: bar_h,
                },
                cx.theme.colors.surfaces.level2,
                3,
                None,
            );
            if frac > 0.0 && bar_w > 0.0 {
                cx.scene.push_rect(
                    RectF {
                        x:      bar_x,
                        y:      bar_y,
                        width:  bar_w * frac,
                        height: bar_h,
                    },
                    cx.theme.colors.accents.primary,
                    4,
                    None,
                );
            }
            let text_color = if selected { cx.theme.colors.list.text_selected } else { cx.theme.colors.list.text };
            let tx = rect.x + rect.width - text_padding - run.width;
            let ty = rect.y + (rect.height - run.height) / 2.0;
            cx.scene.push_text_with_backgrounds(&run, tx, ty, text_color, Vec::new(), 5, None);
            return;
        }

        // Status — colored pill (tinted background + same-hue label).
        if column_id == self.status_col {
            let label = match &value {
                ValueState::Ready(CellValue::String(s)) => s.clone(),
                _ => String::new(),
            };
            let hue = match label.as_str() {
                "Running" => cx.theme.colors.semantic.info,
                "Done" => cx.theme.colors.semantic.success,
                "Failed" => cx.theme.colors.semantic.error,
                "Queued" => cx.theme.colors.semantic.warning,
                "Paused" => cx.theme.colors.typography.secondary,
                _ => cx.theme.colors.typography.muted,
            };
            let run = cx.text_engine.shape(&label, font_size);
            let pill_h = (run.height + 6.0).min((rect.height - 4.0).max(0.0));
            let pill_w = run.width + 16.0;
            let pill_x = rect.x + text_padding;
            let pill_y = rect.y + (rect.height - pill_h) / 2.0;
            cx.scene.push_rect(
                RectF {
                    x:      pill_x,
                    y:      pill_y,
                    width:  pill_w,
                    height: pill_h,
                },
                hue.with_alpha(0.18),
                3,
                None,
            );
            let tx = pill_x + 8.0;
            let ty = rect.y + (rect.height - run.height) / 2.0;
            cx.scene.push_text_with_backgrounds(&run, tx, ty, hue, Vec::new(), 4, None);
            return;
        }

        // All other columns — default text rendering.
        DefaultCellPainter.paint_cell(cx, rect, row_id, column_id, value, shaped, selected, font_size, text_padding);
    }
}

/// In-memory PropertyDataSource backing the Workbench Inspector. Four Section
/// rows (Source / Pipeline / Image / Output) with typed `PropertyValue` data
/// rows. Each variant mounts the correct PE v2 editor (SPEC-HAL-260A §6.2):
/// String → TextField, Integer/Float → SpinBox, Bool → Checkbox, Choice →
/// ComboBox, Color → ColorPickerField.
struct WorkbenchInspectorSource {
    nodes:        Vec<PropertyNode>,
    cells:        HashMap<(u64, ColumnId), PeCell>,
    value_col_id: ColumnId,
    revision:     u64,
    next_id:      u64,
}

impl WorkbenchInspectorSource {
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
            node_id:   id,
            label:     label.into(),
            parent_id: None,
            kind:      PropertyNodeKind::Section,
        });
        id
    }

    fn add_property(&mut self, label: &str, parent_id: u64, value: PropertyValue) {
        let id = self.alloc_id();
        self.nodes.push(PropertyNode {
            node_id:   id,
            label:     label.into(),
            parent_id: Some(parent_id),
            kind:      PropertyNodeKind::Data,
        });
        let editable = value.is_editable();
        self.cells.insert((id, self.value_col_id), PeCell::new(value, editable));
    }

    fn populate(&mut self) {
        let source = self.add_section("Source");
        self.add_property("Name", source, PropertyValue::String("frame_0003.exr".into()));
        self.add_property("Size", source, PropertyValue::String("47.6 MB".into()));
        self.add_property("Frames", source, PropertyValue::Integer(240));

        let pipeline = self.add_section("Pipeline");
        self.add_property(
            "Stage",
            pipeline,
            PropertyValue::Choice {
                selected: 4,
                options:  vec![
                    "Ingest".into(),
                    "Normalize".into(),
                    "Denoise".into(),
                    "Color".into(),
                    "Proxy".into(),
                    "Transcode".into(),
                    "Watermark".into(),
                    "Archive".into(),
                ],
            },
        );
        self.add_property(
            "Status",
            pipeline,
            PropertyValue::Choice {
                selected: 1,
                options:  vec!["Queued".into(), "Running".into(), "Done".into(), "Failed".into(), "Paused".into()],
            },
        );
        self.add_property("Progress", pipeline, PropertyValue::Float(0.55));

        let image = self.add_section("Image");
        self.add_property(
            "Color space",
            image,
            PropertyValue::Choice {
                selected: 0,
                options:  vec!["Rec.709".into(), "sRGB".into(), "Linear".into(), "ACEScg".into()],
            },
        );
        self.add_property("Dimensions", image, PropertyValue::String("4096x2160".into()));
        self.add_property("Tint", image, PropertyValue::Color(Color::from_hex(0x4888C8)));

        let output = self.add_section("Output");
        self.add_property(
            "Codec",
            output,
            PropertyValue::Choice {
                selected: 2,
                options:  vec!["H.265".into(), "H.264".into(), "ProRes".into(), "PNG".into(), "EXR".into()],
            },
        );
        self.add_property("CRF", output, PropertyValue::Integer(18));
        self.add_property("Faststart", output, PropertyValue::Bool(true));
    }
}

impl CellSource for WorkbenchInspectorSource {
    fn cell(&self, row_id: u64, column_id: ColumnId) -> Option<PeCell> {
        self.cells.get(&(row_id, column_id)).cloned()
    }

    fn row_archetype(&self, row_id: u64) -> RowArchetype {
        self.nodes.iter().find(|n| n.node_id == row_id).map_or(RowArchetype::Data, |n| match n.kind {
            PropertyNodeKind::Data => RowArchetype::Data,
            PropertyNodeKind::Section | PropertyNodeKind::SubSection => RowArchetype::Band,
        })
    }

    fn commit_cell(&mut self, row_id: u64, column_id: ColumnId, new_value: PropertyValue) -> bool {
        let editable = new_value.is_editable();
        self.cells.insert((row_id, column_id), PeCell::new(new_value, editable));
        self.revision += 1;
        true
    }

    fn revision(&self) -> u64 {
        self.revision
    }
}

impl PropertyDataSource for WorkbenchInspectorSource {
    fn nodes(&self) -> Vec<PropertyNode> {
        self.nodes
            .iter()
            .map(|n| PropertyNode {
                node_id:   n.node_id,
                label:     n.label.clone(),
                parent_id: n.parent_id,
                kind:      n.kind,
            })
            .collect()
    }
}

impl ShowcaseScreen {
    pub(super) fn build_workbench(&mut self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let divider_policy = SplitPaneInteractionPolicy {
            divider_visibility: SplitPaneDividerVisibility::Always,
        };

        // Outer column fills the tab content area. Fixed layout (no outer
        // ScrollArea) so the SplitPane gets a bounded height from above.
        let outer = cx.tree.add_child(parent, Box::new(Flex::column().with_spacing(0.0)), None, 0);
        cx.tree.set_flex(outer, FlexParams::flexible(1.0));

        // -- Profile strip (slot 0) — natural height ------------------
        let profile_bar = cx
            .tree
            .add_child(outer, Box::new(Flex::row().with_spacing(8.0).with_padding(EdgeInsets::all(8.0))), None, 0);
        let profile_spacer = cx.tree.add_child(profile_bar, Box::new(FlexSpacer::new()), None, 0);
        cx.tree.set_flex(profile_spacer, FlexParams::flexible(1.0));
        cx.tree
            .add_child(profile_bar, Box::new(Label::new("Profile: Default").with_size(11.0)), None, 1);

        cx.tree.add_child(outer, Box::new(Divider::horizontal()), None, 1);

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

        // The mock source hierarchy fills the top Navigator pane.
        let mut source = TreeView::new();
        source.set_tree_data(workbench_source_tree());

        let mut col_model = ColumnModel::new();
        let tree_col = Column::new(180.0).with_flex(1.0).with_min_width(180.0);
        let tree_col_id = tree_col.id;
        col_model.push(tree_col);
        source.set_columns(col_model);
        source.set_tree_column(tree_col_id);
        source.set_column_title(tree_col_id, "Source");
        source.set_footer_height(0.0);

        let source = mount(cx.tree, nav_split, tree_view(source).with_horizontal_scrollbar(true).capture()).expect("Showcase Workbench source tree");

        // The bottom Navigator pane lists the saved presets.
        let mut presets = ListView::new(PresetSource::new());
        let preset_col = presets.add_column_raw("Preset", Column::new(180.0).with_flex(1.0).with_min_width(160.0));
        presets.adapter_mut().source_mut().set_name_col(preset_col);
        presets.set_footer_height(0.0);

        let presets =
            mount(cx.tree, nav_split, list_view(presets).with_horizontal_scrollbar(true).with_z_order(1).capture()).expect("Showcase Workbench preset list");

        // Resolve the two installed hosts for the Navigator split's binding.
        let source_id = cx.tree.resolve_widget(&source).expect("Showcase Workbench source host");
        let presets_id = cx.tree.resolve_widget(presets.handle()).expect("Showcase Workbench preset host");
        halcyon::replace_widget!(
            cx.tree,
            nav_split,
            SplitPane::vertical(source_id, presets_id)
                .with_interaction_policy(divider_policy)
                .initial_ratio(0.6)
                .leading_min(120.0)
                .trailing_min(80.0)
        );

        // ── RIGHT: Workspace — SplitPane horizontal (center | inspector) ──
        let work_region = cx.tree.add_child(
            main_split,
            Box::new(
                SplitPane::horizontal(NodeId(0), NodeId(0))
                    .initial_ratio(0.74)
                    .leading_min(420.0)
                    .trailing_min(220.0),
            ),
            None,
            1,
        );

        // Center — SplitPane vertical (pipeline table / transform-panel wall).
        let center_split = cx.tree.add_child(
            work_region,
            Box::new(
                SplitPane::vertical(NodeId(0), NodeId(0))
                    .initial_ratio(0.62)
                    .leading_min(160.0)
                    .trailing_min(120.0),
            ),
            None,
            0,
        );

        // The pipeline table uses six columns with custom Progress bars and Status pills.
        let pipe_source = PipelineSource::new();
        let pipe_summary = pipe_source.summary_line();
        let mut pipeline = ListView::new(pipe_source);
        let col_source = pipeline.add_column_raw("Source", Column::new(240.0).with_flex(1.0).with_min_width(200.0));
        let col_stage = pipeline.add_column_raw("Stage", Column::new(150.0).with_min_width(120.0));
        let col_progress = pipeline.add_column_raw("Progress", Column::new(160.0).with_min_width(140.0));
        let col_status = pipeline.add_column_raw("Status", Column::new(120.0).with_min_width(110.0));
        let col_size = pipeline.add_column_raw("Size", Column::new(96.0).with_min_width(80.0));
        let col_eta = pipeline.add_column_raw("ETA", Column::new(80.0).with_min_width(72.0));
        pipeline
            .adapter_mut()
            .source_mut()
            .set_columns(col_source, col_stage, col_progress, col_status, col_size, col_eta);
        pipeline.set_cell_painter(Box::new(WorkbenchPipelinePainter {
            progress_col: col_progress,
            status_col:   col_status,
        }));
        pipeline.set_footer_height(0.0);

        let pipe_pane = cx.tree.add_child(center_split, Box::new(Flex::column().with_spacing(0.0)), None, 0);
        // Filter + summary toolbar over the table, so the pane reads as an
        // operable job console rather than a bare grid. The toolbar is natural
        // height; a divider separates it; the table takes the remaining space.
        let pipe_toolbar = halcyon::widgets::Toolbar::new()
            .with_overflow(halcyon::widgets::ToolbarOverflow::Wrap)
            .with_padding(EdgeInsets::all(6.0))
            .with_attached_edge(None)
            .mount(cx.tree, pipe_pane);
        // The table receives the remaining height; its natural measurement
        // must not compress the toolbar's fitted control/readout lines.
        cx.tree.set_flex(pipe_toolbar.toolbar, FlexParams::new(0.0, 0.0, 0.0));
        let pipe_toolbar = pipe_toolbar.content;
        let filter_tip =
            cx.tree
                .add_child(pipe_toolbar, Box::new(super::tip::Tip::new("Filter the job list by status: all, active, queued, or failed")), None, 0);
        cx.tree.add_child(
            filter_tip,
            Box::new(halcyon::widgets::segmented_control::SegmentedControl::new(
                vec![
                    halcyon::widgets::segmented_control::Segment::new("All"),
                    halcyon::widgets::segmented_control::Segment::new("Active"),
                    halcyon::widgets::segmented_control::Segment::new("Queued"),
                    halcyon::widgets::segmented_control::Segment::new("Failed"),
                ],
                0,
            )),
            None,
            0,
        );
        let pipe_toolbar_spacer = cx.tree.add_child(pipe_toolbar, Box::new(FlexSpacer::new()), None, 1);
        cx.tree.set_flex(pipe_toolbar_spacer, FlexParams::flexible(1.0));
        cx.tree.add_child(pipe_toolbar, Box::new(Label::new(pipe_summary).with_size(11.0)), None, 2);
        cx.tree.add_child(pipe_pane, Box::new(Divider::horizontal()), None, 1);
        mount(
            cx.tree,
            pipe_pane,
            list_view(pipeline)
                .with_horizontal_scrollbar(true)
                .with_z_order(2)
                .with_flex(FlexParams::flexible(1.0)),
        )
        .expect("Showcase Workbench pipeline table");

        // Center bottom — transform-panel wall: a dense grid of image-pipeline
        // stage panels. The first three cards reflow within the vertical
        // ScrollArea when their controls need more than a third of the width.
        let body = Flex::column().with_spacing(8.0).with_padding(EdgeInsets::all(8.0));
        let (wall_body, ()) =
            mount(cx.tree, center_split, scroll_area(flex(body, ()).capture()).with_z_order(1)).expect("Showcase Workbench transform wall scroll area");

        let wall_col = cx.tree.resolve_widget(&wall_body).expect("Showcase Workbench transform wall");
        let group_background = Color::from_srgb(0.0, 0.0, 0.0, 0.015);

        // ── Row 1 ──
        // Reserve room for the Denoise selector's three natural segments and
        // the GroupBox padding before placing another card beside it.
        let wall_row1 = cx.tree.add_child(wall_col, Box::new(FlowGrid::new(224.0).with_spacing(8.0)), None, 0);

        // GroupBox: Resize
        let (resize, ()) =
            mount(cx.tree, wall_row1, group_box("Resize", flex(Flex::column().with_spacing(8.0), ()).capture()).with_background(group_background))
                .expect("Workbench Resize group");

        let resize_col = cx.tree.resolve_widget(&resize).expect("Workbench Resize content");
        let resize_fit = cx.tree.add_child(resize_col, Box::new(Flex::column().with_spacing(2.0)), None, 0);
        cx.tree.add_child(resize_fit, Box::new(Label::new("Fit mode").with_size(11.0)), None, 0);
        cx.tree.add_child(
            resize_fit,
            Box::new(halcyon::widgets::combo_box::ComboBox::simple(vec!["Longest edge".into(), "Width".into(), "Height".into(), "Exact".into()])),
            None,
            1,
        );
        cx.tree.add_child(
            resize_col,
            Box::new(
                halcyon::widgets::spin_box::SpinBox::new()
                    .with_label("Target px")
                    .with_value(2048)
                    .with_min(16)
                    .with_max(16384)
                    .with_step(1),
            ),
            None,
            1,
        );
        cx.tree
            .add_child(resize_col, Box::new(halcyon::widgets::slider::Slider::new(0.0, 200.0).with_label("Scale %").with_value(100.0)), None, 2);
        let upscale_tip = cx
            .tree
            .add_child(resize_col, Box::new(super::tip::Tip::new("Permit enlarging images past their source resolution")), None, 3);
        cx.tree
            .add_child(upscale_tip, Box::new(halcyon::widgets::checkbox::Checkbox::new().with_label("Allow upscaling")), None, 0);
        let aspect_tip = cx
            .tree
            .add_child(resize_col, Box::new(super::tip::Tip::new("Keep the original width-to-height ratio when resizing")), None, 4);
        cx.tree
            .add_child(aspect_tip, Box::new(halcyon::widgets::checkbox::Checkbox::checked(true).with_label("Preserve aspect")), None, 0);

        // GroupBox: Color
        let (color, ()) = mount(
            cx.tree,
            wall_row1,
            group_box("Color", flex(Flex::column().with_spacing(8.0), ()).capture())
                .with_background(group_background)
                .with_z_order(1),
        )
        .expect("Workbench Color group");

        let color_col = cx.tree.resolve_widget(&color).expect("Workbench Color content");
        let color_in = cx.tree.add_child(color_col, Box::new(Flex::column().with_spacing(2.0)), None, 0);
        cx.tree.add_child(color_in, Box::new(Label::new("Input space").with_size(11.0)), None, 0);
        cx.tree.add_child(
            color_in,
            Box::new(halcyon::widgets::combo_box::ComboBox::simple(vec!["Rec.709".into(), "sRGB".into(), "Linear".into(), "ACEScg".into()])),
            None,
            1,
        );
        let color_out = cx.tree.add_child(color_col, Box::new(Flex::column().with_spacing(2.0)), None, 1);
        cx.tree.add_child(color_out, Box::new(Label::new("Output space").with_size(11.0)), None, 0);
        cx.tree.add_child(
            color_out,
            Box::new(halcyon::widgets::combo_box::ComboBox::simple(vec!["sRGB".into(), "Rec.709".into(), "Display P3".into()])),
            None,
            1,
        );
        cx.tree
            .add_child(color_col, Box::new(halcyon::widgets::slider::Slider::new(-2.0, 2.0).with_label("Exposure").with_value(0.0)), None, 2);
        cx.tree
            .add_child(color_col, Box::new(halcyon::widgets::slider::Slider::new(0.0, 2.0).with_label("Saturation").with_value(1.0)), None, 3);
        cx.tree
            .add_child(color_col, Box::new(halcyon::widgets::checkbox::Checkbox::checked(true).with_label("Tone map")), None, 4);

        // GroupBox: Denoise
        let (denoise, ()) = mount(
            cx.tree,
            wall_row1,
            group_box("Denoise", flex(Flex::column().with_spacing(8.0), ()).capture())
                .with_background(group_background)
                .with_z_order(2),
        )
        .expect("Workbench Denoise group");

        let denoise_col = cx.tree.resolve_widget(&denoise).expect("Workbench Denoise content");
        cx.tree.add_child(
            denoise_col,
            Box::new(halcyon::widgets::segmented_control::SegmentedControl::new(
                vec![
                    halcyon::widgets::segmented_control::Segment::new("NLM"),
                    halcyon::widgets::segmented_control::Segment::new("Bilateral"),
                    halcyon::widgets::segmented_control::Segment::new("Wavelet"),
                ],
                0,
            )),
            None,
            0,
        );
        cx.tree
            .add_child(denoise_col, Box::new(halcyon::widgets::slider::Slider::new(0.0, 1.0).with_label("Strength").with_value(0.5)), None, 1);
        cx.tree
            .add_child(denoise_col, Box::new(halcyon::widgets::slider::Slider::new(0.0, 1.0).with_label("Detail").with_value(0.7)), None, 2);
        cx.tree.add_child(
            denoise_col,
            Box::new(
                halcyon::widgets::spin_box::SpinBox::new()
                    .with_label("Radius")
                    .with_value(4)
                    .with_min(1)
                    .with_max(16)
                    .with_step(1),
            ),
            None,
            3,
        );
        cx.tree
            .add_child(denoise_col, Box::new(halcyon::widgets::checkbox::Checkbox::new().with_label("Chroma only")), None, 4);

        // ── Full-width band — Output naming. A single GroupBox spanning the
        // whole wall width with a horizontal control row, for layout
        // diversity against the three-column stage panels above and below.
        let wall_band = cx.tree.add_child(wall_col, Box::new(Flex::row().with_spacing(8.0)), None, 1);
        let (naming, ()) = mount(
            cx.tree,
            wall_band,
            group_box("Output naming", flex(Flex::row().with_spacing(16.0), ()).capture())
                .with_background(group_background)
                .with_flex(FlexParams::flexible(1.0)),
        )
        .expect("Workbench Output naming group");

        let naming_row = cx.tree.resolve_widget(&naming).expect("Workbench Output naming content");
        // Five equal-width fields, each a label above its control, every field
        // taking an equal share (flex 1.0) of the full band width. Uniform
        // structure, evenly distributed, no trailing void.
        let nf_pattern = cx.tree.add_child(naming_row, Box::new(Flex::column().with_spacing(2.0)), None, 0);
        cx.tree.set_flex(nf_pattern, FlexParams::flexible(1.0));
        cx.tree.add_child(nf_pattern, Box::new(Label::new("Pattern").with_size(11.0)), None, 0);
        cx.tree.add_child(
            nf_pattern,
            Box::new(halcyon::widgets::combo_box::ComboBox::simple(vec![
                "{name}_{seq}".into(),
                "{date}_{name}".into(),
                "{project}_{seq}".into(),
                "{name}".into(),
            ])),
            None,
            1,
        );

        let nf_start = cx.tree.add_child(naming_row, Box::new(Flex::column().with_spacing(2.0)), None, 1);
        cx.tree.set_flex(nf_start, FlexParams::flexible(1.0));
        cx.tree.add_child(nf_start, Box::new(Label::new("Start #").with_size(11.0)), None, 0);
        cx.tree
            .add_child(nf_start, Box::new(halcyon::widgets::spin_box::SpinBox::new().with_value(1).with_min(0).with_max(9999).with_step(1)), None, 1);

        let nf_pad = cx.tree.add_child(naming_row, Box::new(Flex::column().with_spacing(2.0)), None, 2);
        cx.tree.set_flex(nf_pad, FlexParams::flexible(1.0));
        cx.tree.add_child(nf_pad, Box::new(Label::new("Padding").with_size(11.0)), None, 0);
        cx.tree
            .add_child(nf_pad, Box::new(halcyon::widgets::spin_box::SpinBox::new().with_value(4).with_min(1).with_max(8).with_step(1)), None, 1);

        let nf_case = cx.tree.add_child(naming_row, Box::new(Flex::column().with_spacing(2.0)), None, 3);
        cx.tree.set_flex(nf_case, FlexParams::flexible(1.0));
        cx.tree.add_child(nf_case, Box::new(Label::new("Case").with_size(11.0)), None, 0);
        cx.tree.add_child(
            nf_case,
            Box::new(halcyon::widgets::combo_box::ComboBox::simple(vec!["Keep".into(), "lower".into(), "UPPER".into(), "Title".into()])),
            None,
            1,
        );

        let nf_over = cx.tree.add_child(naming_row, Box::new(Flex::column().with_spacing(2.0)), None, 4);
        cx.tree.set_flex(nf_over, FlexParams::flexible(1.0));
        cx.tree.add_child(nf_over, Box::new(Label::new("Overwrite").with_size(11.0)), None, 0);
        cx.tree.add_child(nf_over, Box::new(halcyon::widgets::checkbox::Checkbox::new()), None, 1);

        // ── Row 2 ──
        let wall_row2 = cx.tree.add_child(wall_col, Box::new(Flex::row().with_spacing(8.0)), None, 2);

        // GroupBox: Sharpen
        let (sharpen, ()) = mount(
            cx.tree,
            wall_row2,
            group_box("Sharpen", flex(Flex::column().with_spacing(8.0), ()).capture())
                .with_background(group_background)
                .with_flex(FlexParams::flexible(1.0)),
        )
        .expect("Workbench Sharpen group");

        let sharpen_col = cx.tree.resolve_widget(&sharpen).expect("Workbench Sharpen content");
        cx.tree
            .add_child(sharpen_col, Box::new(halcyon::widgets::slider::Slider::new(0.0, 2.0).with_label("Amount").with_value(0.8)), None, 0);
        cx.tree
            .add_child(sharpen_col, Box::new(halcyon::widgets::slider::Slider::new(0.0, 5.0).with_label("Radius").with_value(1.2)), None, 1);
        cx.tree.add_child(
            sharpen_col,
            Box::new(
                halcyon::widgets::spin_box::SpinBox::new()
                    .with_label("Threshold")
                    .with_value(3)
                    .with_min(0)
                    .with_max(255)
                    .with_step(1),
            ),
            None,
            2,
        );
        cx.tree
            .add_child(sharpen_col, Box::new(halcyon::widgets::checkbox::Checkbox::checked(true).with_label("Edge-aware")), None, 3);

        // GroupBox: Watermark
        let (watermark, ()) = mount(
            cx.tree,
            wall_row2,
            group_box("Watermark", flex(Flex::column().with_spacing(8.0), ()).capture())
                .with_background(group_background)
                .with_flex(FlexParams::flexible(1.0))
                .with_z_order(1),
        )
        .expect("Workbench Watermark group");

        let watermark_col = cx.tree.resolve_widget(&watermark).expect("Workbench Watermark content");
        let watermark_pos = cx.tree.add_child(watermark_col, Box::new(Flex::column().with_spacing(2.0)), None, 0);
        cx.tree.add_child(watermark_pos, Box::new(Label::new("Position").with_size(11.0)), None, 0);
        cx.tree.add_child(
            watermark_pos,
            Box::new(halcyon::widgets::combo_box::ComboBox::simple(vec![
                "Bottom-right".into(),
                "Bottom-left".into(),
                "Top-right".into(),
                "Top-left".into(),
                "Center".into(),
            ])),
            None,
            1,
        );
        cx.tree
            .add_child(watermark_col, Box::new(halcyon::widgets::slider::Slider::new(0.0, 1.0).with_label("Opacity").with_value(0.35)), None, 1);
        cx.tree.add_child(
            watermark_col,
            Box::new(
                halcyon::widgets::spin_box::SpinBox::new()
                    .with_label("Margin px")
                    .with_value(24)
                    .with_min(0)
                    .with_max(256)
                    .with_step(1),
            ),
            None,
            2,
        );
        cx.tree
            .add_child(watermark_col, Box::new(halcyon::widgets::checkbox::Checkbox::new().with_label("Tile")), None, 3);

        // GroupBox: Output
        let (output, ()) = mount(
            cx.tree,
            wall_row2,
            group_box("Output", flex(Flex::column().with_spacing(8.0), ()).capture())
                .with_background(group_background)
                .with_flex(FlexParams::flexible(1.0))
                .with_z_order(2),
        )
        .expect("Workbench Output group");

        let output_col = cx.tree.resolve_widget(&output).expect("Workbench Output content");
        let output_codec = cx.tree.add_child(output_col, Box::new(Flex::column().with_spacing(2.0)), None, 0);
        cx.tree.add_child(output_codec, Box::new(Label::new("Codec").with_size(11.0)), None, 0);
        cx.tree.add_child(
            output_codec,
            Box::new(halcyon::widgets::combo_box::ComboBox::simple(vec!["H.265".into(), "H.264".into(), "ProRes".into(), "PNG".into(), "EXR".into()])),
            None,
            1,
        );
        cx.tree.add_child(
            output_col,
            Box::new(
                halcyon::widgets::spin_box::SpinBox::new()
                    .with_label("CRF")
                    .with_value(18)
                    .with_min(0)
                    .with_max(51)
                    .with_step(1),
            ),
            None,
            1,
        );
        let output_container = cx.tree.add_child(output_col, Box::new(Flex::column().with_spacing(2.0)), None, 2);
        cx.tree.add_child(output_container, Box::new(Label::new("Container").with_size(11.0)), None, 0);
        cx.tree
            .add_child(output_container, Box::new(halcyon::widgets::combo_box::ComboBox::simple(vec!["mp4".into(), "mov".into(), "mkv".into()])), None, 1);
        cx.tree
            .add_child(output_col, Box::new(halcyon::widgets::checkbox::Checkbox::checked(true).with_label("Faststart")), None, 3);
        cx.tree
            .add_child(output_col, Box::new(halcyon::widgets::checkbox::Checkbox::checked(true).with_label("Strip metadata")), None, 4);

        // Close the center vertical split now that both panes exist.
        let panel_wall = cx.tree.parent(wall_col).expect("Showcase Workbench transform wall scroll host");
        halcyon::replace_widget!(
            cx.tree,
            center_split,
            SplitPane::vertical(pipe_pane, panel_wall)
                .with_interaction_policy(divider_policy)
                .initial_ratio(0.62)
                .leading_min(160.0)
                .trailing_min(120.0)
        );

        // Mount the asset/job inspector directly in the workspace split's
        // trailing slot so the editor receives a bounded height.
        let mut editor = PropertyEditor::new();
        editor.add_name_column("Property");
        let pe_value_col = editor.add_value_column("Value");

        let pe_source = Rc::new(RefCell::new(WorkbenchInspectorSource::new(pe_value_col)));
        editor.set_data_source(pe_source);

        let inspector = mount(cx.tree, work_region, property_editor(editor).with_z_order(1).capture()).expect("Showcase Workbench Inspector");

        // Close the workspace horizontal split.
        let inspector = cx.tree.resolve_widget(&inspector).expect("Showcase Workbench Inspector host");
        halcyon::replace_widget!(
            cx.tree,
            work_region,
            SplitPane::horizontal(center_split, inspector)
                .with_interaction_policy(divider_policy)
                .initial_ratio(0.74)
                .leading_min(420.0)
                .trailing_min(220.0)
        );

        // Bind the real child node ids into the split.
        halcyon::replace_widget!(
            cx.tree,
            main_split,
            SplitPane::horizontal(nav_split, work_region)
                .with_interaction_policy(divider_policy)
                .initial_ratio(0.20)
                .leading_min(180.0)
                .trailing_min(360.0)
        );

        cx.tree.add_child(outer, Box::new(Divider::horizontal()), None, 3);

        // -- Console status strip (slot 4) — natural height --------
        let status = cx
            .tree
            .add_child(outer, Box::new(Flex::row().with_spacing(16.0).with_padding(EdgeInsets::all(6.0))), None, 4);
        cx.tree.add_child(status, Box::new(Label::new("0 objects")), None, 0);
        cx.tree.add_child(status, Box::new(Divider::vertical()), None, 1);
        cx.tree.add_child(status, Box::new(Label::new("Ready")), None, 2);
        let status_spacer = cx.tree.add_child(status, Box::new(FlexSpacer::new()), None, 3);
        cx.tree.set_flex(status_spacer, FlexParams::flexible(1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halcyon::{
        core::{
            app::{AppContext, EngineTicker, build_scene},
            event::KeyboardAuthorityMode,
            layout::Axis,
            layout_transition::ActiveLayoutTransitions,
            scroll_link::ScrollAxis,
            transition::TransitionLayer,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::{groupbox::GroupBox, screen_host::ScreenHost, scroll_area::ScrollArea, split_pane::SplitPaneSide},
    };

    #[test]
    fn workbench_transform_wall_mounts_as_the_trailing_scroll_pane() {
        let theme = Theme::light();
        let mut app = AppContext::new(theme.clone());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut screen = ShowcaseScreen::new();
        screen.current_section = Section::Workbench;
        Screen::mount(
            &mut screen,
            &mut ScreenFrameContext {
                app:         &mut app,
                tree:        &mut tree,
                parent_node: root,
            },
        );

        let shell = tree.children(root)[0];
        let outer = tree.children(shell)[0];
        let section = tree
            .children(outer)
            .iter()
            .copied()
            .find(|&node| tree.node(node).unwrap().z_order == 6)
            .expect("Showcase tab content");
        let layout = tree.children(section)[0];
        let main_split = tree
            .children(layout)
            .iter()
            .copied()
            .find(|&node| tree.node(node).unwrap().widget().as_any().is::<SplitPane>())
            .expect("Workbench Navigator and Workspace split");
        let workspace = tree.children(main_split)[1];
        let &[center, inspector] = tree.children(workspace).as_slice() else {
            panic!("expected Workbench center and Inspector panes");
        };
        assert!(tree.node(inspector).unwrap().widget().as_any().is::<PropertyEditor>());
        let split = tree.node(center).unwrap().widget().as_any().downcast_ref::<SplitPane>().unwrap();
        assert_eq!(split.placement().side, SplitPaneSide::Bottom);
        let &[pipeline, wall] = tree.children(center).as_slice() else {
            panic!("expected Pipeline and transform wall panes");
        };
        assert!(
            tree.children(pipeline)
                .iter()
                .any(|&node| tree.node(node).unwrap().widget().as_any().is::<ListView<PipelineSource>>())
        );

        let wall_node = tree.node(wall).unwrap();
        let scroll = wall_node.widget().as_any().downcast_ref::<ScrollArea>().unwrap();
        assert_eq!(scroll.supported_scroll_axis(), ScrollAxis::Vertical);
        assert_eq!(wall_node.flex, FlexParams::default());
        assert_eq!(wall_node.z_order, 1);
        let body = scroll.content();
        assert_eq!(tree.children(wall), [body]);
        assert_eq!(tree.parent(body), Some(wall));
        let body_node = tree.node(body).unwrap();
        let column = body_node.widget().as_any().downcast_ref::<Flex>().unwrap();
        assert_eq!(column.axis(), Axis::Vertical);
        assert_eq!(column.spacing(), 8.0);
        assert_eq!(body_node.flex, FlexParams::default());
        assert_eq!(body_node.z_order, 0);

        let [first_row, naming_band, last_row] = <[NodeId; 3]>::try_from(tree.children(body)).unwrap();
        let background = Some(Color::from_srgb(0.0, 0.0, 0.0, 0.015));
        for (row, groups, axis, spacing, placement) in [
            (first_row, [("Resize", 5), ("Color", 5), ("Denoise", 5)].as_slice(), Axis::Vertical, 8.0, FlexParams::default()),
            (naming_band, [("Output naming", 5)].as_slice(), Axis::Horizontal, 16.0, FlexParams::flexible(1.0)),
            (last_row, [("Sharpen", 4), ("Watermark", 4), ("Output", 5)].as_slice(), Axis::Vertical, 8.0, FlexParams::flexible(1.0)),
        ] {
            let children = tree.children(row);
            assert_eq!(children.len(), groups.len());
            for (z, (&node, &(title, control_count))) in children.iter().zip(groups).enumerate() {
                let entry = tree.node(node).unwrap();
                let group = entry.widget().as_any().downcast_ref::<GroupBox>().unwrap();
                assert_eq!(group.label, title);
                assert_eq!(group.background, background, "{title} background");
                assert_eq!(entry.flex, placement);
                assert_eq!(entry.z_order, z as i16);
                let [content] = <[NodeId; 1]>::try_from(tree.children(node)).unwrap();
                assert_eq!(group.content, Some(content));
                let body = tree.node(content).unwrap();
                let flex = body.widget().as_any().downcast_ref::<Flex>().unwrap();
                assert_eq!(flex.axis(), axis);
                assert_eq!(flex.spacing(), spacing);
                assert_eq!(body.flex, FlexParams::default());
                assert_eq!(body.z_order, 0);
                assert_eq!(tree.children(content).len(), control_count, "{title} controls");
            }
        }

        EngineTicker::new(Instant::now()).begin_frame();
        build_scene(
            &mut tree,
            root,
            Constraints::tight(Size::new(1480.0, 900.0)),
            &theme,
            &mut FontManagerTextEngine::new_with_system_ui(),
            &halcyon::core::icons::builtin_registry(),
            0,
            0.0,
            &mut TransitionLayer::default(),
            &mut ActiveLayoutTransitions::default(),
            None,
            1.0,
            None,
            None,
            false,
            &mut Vec::new(),
            None,
            None,
            KeyboardAuthorityMode::Navigation,
        );
        let pipeline_rect = tree.get_rect(pipeline).unwrap();
        let wall_rect = tree.get_rect(wall).unwrap();
        assert!(pipeline_rect.height > 0.0 && wall_rect.height > 0.0);
        assert_eq!((wall_rect.x, wall_rect.width), (pipeline_rect.x, pipeline_rect.width));
        assert!(wall_rect.y > pipeline_rect.bottom());
        assert!((wall_rect.bottom() - tree.get_rect(center).unwrap().height).abs() < 0.5);

        let first_row_rect = tree.get_rect(first_row).unwrap();
        assert_eq!((first_row_rect.x, first_row_rect.y), (8.0, 8.0));
        assert!(tree.get_rect(body).unwrap().height > wall_rect.height);

        let resize = tree.children(first_row)[0];
        assert!(tree.node(resize).unwrap().widget().as_any().is::<GroupBox>());
        let resize_col = tree.children(resize)[0];
        let fit_controls = tree.children(resize_col)[0];
        let fit_label = tree.children(fit_controls)[0];
        let label = tree.node(fit_label).unwrap().widget().as_any().downcast_ref::<Label>().unwrap();
        assert_eq!(label.text, "Fit mode");
        let fit_rect = tree.get_absolute_paint_rect(fit_label).unwrap();
        let viewport = tree.get_absolute_paint_rect(wall).unwrap();
        assert!(fit_rect.width > 0.0 && fit_rect.height > 0.0);
        assert!(fit_rect.x >= viewport.x && fit_rect.right() <= viewport.right());
        assert!(fit_rect.y >= viewport.y && fit_rect.bottom() <= viewport.bottom());
    }
}
