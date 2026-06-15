// Showcase - Live Data tab.

use halcyon::core::app::ScreenFrameContext;
use halcyon::core::layout::{Alignment, EdgeInsets, FlexParams};
use halcyon::core::paint::Color;
use halcyon::core::widget_tree::{NodeId, WidgetDirty};
use halcyon::widgets::groupbox::GroupBox;
use halcyon::widgets::scroll_area::ScrollArea;
use halcyon::widgets::section_header::SectionHeader;
use halcyon::widgets::tabular_view::data_adapter::ColumnInvalidationScope;

use super::*;

#[derive(Debug, Clone)]
struct LiveDataRow {
    row_id: RowId,
    lane: &'static str,
    value: String,
    rate: String,
    latency: String,
    state: &'static str,
}

#[derive(Debug, Clone, Copy)]
struct LiveDataColumns {
    lane: ColumnId,
    value: ColumnId,
    rate: ColumnId,
    latency: ColumnId,
    state: ColumnId,
}

struct LiveDataSource {
    rows: Vec<LiveDataRow>,
    row_ids: Vec<RowId>,
    columns: Option<LiveDataColumns>,
    events: Vec<DataInvalidationEvent>,
}

impl LiveDataSource {
    fn new(engine: &DataEngine, frame: u64) -> Self {
        let mut source = Self {
            rows: Vec::new(),
            row_ids: (0..18).map(|i| RowId::from_raw(10_000 + i)).collect(),
            columns: None,
            events: Vec::new(),
        };
        source.recompute(engine, frame);
        source
    }

    fn set_columns(
        &mut self,
        lane: ColumnId,
        value: ColumnId,
        rate: ColumnId,
        latency: ColumnId,
        state: ColumnId,
    ) {
        self.columns = Some(LiveDataColumns {
            lane,
            value,
            rate,
            latency,
            state,
        });
    }

    fn update_from_engine(&mut self, engine: &DataEngine, frame: u64) {
        self.recompute(engine, frame);
        self.events.push(DataInvalidationEvent::CellsInvalidated {
            rows: self.row_ids.clone(),
            columns: ColumnInvalidationScope::All,
        });
    }

    fn recompute(&mut self, engine: &DataEngine, frame: u64) {
        let pulse = (frame % 97) as f64;
        let rows = [
            (
                "market.ingress",
                engine.spark_a.value,
                engine.spark_a.value * 2.0 + pulse,
                engine.spark_b.value * 0.18,
                "live",
            ),
            (
                "orders.router",
                engine.delta.value,
                engine.spark_a.value * 1.4,
                engine.spark_b.value * 0.21,
                "nominal",
            ),
            (
                "matcher.core",
                engine.alpha.value,
                engine.spark_a.value * 1.1,
                engine.spark_b.value * 0.34,
                "active",
            ),
            (
                "risk.window",
                engine.omega.value.abs(),
                engine.spark_a.value * 0.7,
                engine.spark_b.value * 0.42,
                "armed",
            ),
            (
                "journal.writer",
                engine.gamma.value,
                engine.spark_a.value * 0.5,
                engine.spark_b.value * 0.63,
                "bursty",
            ),
            (
                "mdf.ny4.a",
                engine.beta.value,
                engine.spark_a.value * 2.6,
                engine.spark_b.value * 0.16,
                "synced",
            ),
            (
                "mdf.ny4.b",
                (engine.beta.value + 3.0).min(100.0),
                engine.spark_a.value * 2.4,
                engine.spark_b.value * 0.17,
                "synced",
            ),
            (
                "telemetry.eu",
                engine.delta.value * 0.8,
                engine.spark_a.value * 0.3,
                18.4 + pulse * 0.03,
                "delayed",
            ),
            (
                "allocator.pool",
                engine.beta.value * 0.9,
                engine.spark_a.value * 0.4,
                engine.spark_b.value * 0.12,
                "stable",
            ),
            (
                "gpu.queue",
                engine.omega.value.abs(),
                engine.spark_a.value * 0.2,
                engine.spark_b.value * 0.09,
                "active",
            ),
            (
                "replay.shadow",
                engine.gamma.value * 0.6,
                engine.spark_a.value * 0.15,
                2100.0 + pulse * 2.0,
                "replay",
            ),
            (
                "alerts.filter",
                (engine.alpha.value + engine.gamma.value) * 0.5,
                engine.spark_a.value * 0.12,
                engine.spark_b.value * 0.28,
                "watch",
            ),
            (
                "cutover.passive",
                engine.delta.value * 0.35,
                engine.spark_a.value * 0.08,
                engine.spark_b.value * 0.19,
                "armed",
            ),
            (
                "book.delta",
                engine.spark_a.value * 0.1,
                engine.spark_a.value * 1.9,
                engine.spark_b.value * 0.14,
                "live",
            ),
            (
                "sla.guard",
                99.982,
                engine.spark_a.value * 0.05,
                engine.spark_b.value * 0.11,
                "nominal",
            ),
            (
                "burst.bucket",
                4.2 + pulse * 0.01,
                engine.spark_a.value * 0.09,
                engine.spark_b.value * 0.31,
                "spiky",
            ),
            (
                "egress.bridge",
                engine.delta.value,
                engine.spark_a.value * 1.7,
                engine.spark_b.value * 0.23,
                "active",
            ),
            (
                "audit.tail",
                engine.gamma.value * 0.45,
                engine.spark_a.value * 0.2,
                engine.spark_b.value * 0.51,
                "stable",
            ),
        ];

        self.rows = rows
            .iter()
            .enumerate()
            .map(|(index, (lane, value, rate, latency, state))| LiveDataRow {
                row_id: self.row_ids[index],
                lane,
                value: format!("{value:.3}"),
                rate: format!("{rate:.1}/s"),
                latency: if *latency >= 1000.0 {
                    format!("{:.2}s", latency / 1000.0)
                } else {
                    format!("{latency:.2}ms")
                },
                state,
            })
            .collect();
    }
}

impl DataSource for LiveDataSource {
    fn row_ids(&self) -> &[RowId] {
        &self.row_ids
    }

    fn extent(&self) -> Extent {
        Extent::Exact(self.rows.len())
    }

    fn mode(&self) -> UniverseMode {
        UniverseMode::Live
    }

    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        let Some(columns) = self.columns else {
            return ValueState::Pending;
        };
        let Some(row) = self.rows.iter().find(|entry| entry.row_id == row) else {
            return ValueState::Missing;
        };
        let value = if column == columns.lane {
            row.lane.to_string()
        } else if column == columns.value {
            row.value.clone()
        } else if column == columns.rate {
            row.rate.clone()
        } else if column == columns.latency {
            row.latency.clone()
        } else if column == columns.state {
            row.state.to_string()
        } else {
            return ValueState::Missing;
        };
        ValueState::Ready(CellValue::String(value))
    }

    fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        std::mem::take(&mut self.events)
    }
}

fn add_group_row(
    cx: &mut ScreenFrameContext<'_>,
    parent: NodeId,
    order: i16,
    title: &str,
    spacing: f32,
) -> (NodeId, NodeId) {
    let group = cx.tree.add_child(
        parent,
        Box::new(GroupBox::new(NodeId(0), title)),
        None,
        order,
    );
    let body = cx.tree.add_child(
        group,
        Box::new(
            Flex::row()
                .with_spacing(spacing)
                .with_align_items(Alignment::Center),
        ),
        None,
        0,
    );
    halcyon::replace_widget!(
        cx.tree,
        group,
        GroupBox::new(body, title).with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
    );
    (group, body)
}

fn add_status_cell(
    cx: &mut ScreenFrameContext<'_>,
    parent: NodeId,
    order: i16,
    label: &str,
    value: &str,
    detail: &str,
    value_color: Color,
) {
    let cell = cx.tree.add_child(
        parent,
        Box::new(Flex::column().with_spacing(2.0)),
        None,
        order,
    );
    cx.tree.set_flex(cell, FlexParams::flexible(1.0));
    cx.tree
        .add_child(cell, Box::new(Label::new(label).with_size(10.0)), None, 0);
    cx.tree.add_child(
        cell,
        Box::new(Label::new(value).with_size(13.0).with_color(value_color)),
        None,
        1,
    );
    cx.tree
        .add_child(cell, Box::new(Label::new(detail).with_size(10.0)), None, 2);
}

impl ShowcaseScreen {
    pub(super) fn refresh_live_data_table(
        &mut self,
        tree: &mut halcyon::core::widget_tree::WidgetTree,
    ) {
        let Some(list_id) = self.live_data_list_id else {
            return;
        };
        if let Some(node) = tree.node_mut(list_id) {
            if let Some(list_view) = node
                .widget
                .as_any_mut()
                .downcast_mut::<ListView<LiveDataSource>>()
            {
                list_view
                    .adapter_mut()
                    .source_mut()
                    .update_from_engine(&self.engine, self.frame_count);
                list_view.refresh_visible_cells();
            }
        }
        if let Some(body_id) = self.live_data_body_id {
            if let Some(node) = tree.node_mut(body_id) {
                node.dirty_flags = WidgetDirty::PaintOnly;
            }
        }
    }

    pub(super) fn build_live_data(&mut self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let root = cx.tree.add_child(
            parent,
            Box::new(
                Flex::column()
                    .with_spacing(8.0)
                    .with_padding(EdgeInsets::all(8.0)),
            ),
            None,
            0,
        );
        cx.tree.set_flex(root, FlexParams::flexible(1.0));

        cx.tree.add_child(
            root,
            Box::new(SectionHeader::new("Live Data").with_secondary(
                "Venue pressure, execution latency, and risk state under continuous updates.",
            )),
            None,
            0,
        );

        let (state_box, state_row) = add_group_row(cx, root, 1, "Session State", 12.0);
        cx.tree.set_flex(state_box, FlexParams::fixed(78.0));
        add_status_cell(
            cx,
            state_row,
            0,
            "INGRESS",
            "live",
            "adapter pressure",
            Color::from_hex(0x3498DB),
        );
        add_status_cell(
            cx,
            state_row,
            1,
            "TABLE",
            "18 lanes",
            "visible cells",
            Color::from_hex(0x2ECC71),
        );
        add_status_cell(
            cx,
            state_row,
            2,
            "WORKERS",
            "38 / 44",
            "risk pool",
            Color::from_hex(0x2ECC71),
        );
        add_status_cell(
            cx,
            state_row,
            3,
            "SLA",
            "99.982%",
            "inside target",
            Color::from_hex(0x2ECC71),
        );
        add_status_cell(
            cx,
            state_row,
            4,
            "MODE",
            "paced",
            "paint refresh",
            Color::from_hex(0xF39C12),
        );

        let mut list_view = ListView::new(LiveDataSource::new(&self.engine, self.frame_count));
        let col_lane = list_view.add_column_raw("Lane", Column::new(150.0).with_flex(1.0));
        let col_value = list_view.add_column("Value", 88.0);
        let col_rate = list_view.add_column("Rate", 92.0);
        let col_latency = list_view.add_column("Latency", 86.0);
        let col_state = list_view.add_column("State", 78.0);
        list_view.adapter_mut().source_mut().set_columns(
            col_lane,
            col_value,
            col_rate,
            col_latency,
            col_state,
        );

        let hscroll_link = HorizontalScrollLink::new();
        let hscroll_freeze = Rc::new(Cell::new(false));
        list_view.set_horizontal_scroll_link(hscroll_link.clone(), hscroll_freeze.clone());

        let body_widget = list_view.create_body_widget();
        let footer_widget = list_view.create_footer_widget();
        let list_id = cx.tree.add_child(root, Box::new(list_view), None, 2);
        cx.tree.set_flex(list_id, FlexParams::flexible(1.0));
        self.live_data_list_id = Some(list_id);

        let scroll_area = ScrollArea::new_unwired()
            .enable_horizontal_scrollbar(true)
            .with_horizontal_scroll_link(hscroll_link)
            .with_horizontal_freeze(hscroll_freeze);
        let sa_id = cx.tree.add_child(list_id, Box::new(scroll_area), None, 0);
        let body_id = cx.tree.add_child(sa_id, Box::new(body_widget), None, 0);
        self.live_data_body_id = Some(body_id);
        if let Some(node) = cx.tree.node_mut(sa_id) {
            if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                sa.wire_content(body_id);
            }
        }
        cx.tree.add_child(list_id, Box::new(footer_widget), None, 0);
    }
}
