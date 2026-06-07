// Showcase - Live Data tab.

use halcyon::core::app::ScreenFrameContext;
use halcyon::core::layout::{EdgeInsets, FlexParams};
use halcyon::core::paint::Color;
use halcyon::widgets::groupbox::GroupBox;
use halcyon::widgets::linear_gauge::{LinearGauge, LinearGaugeConfig, LinearGaugeOrientation};
use halcyon::widgets::scroll_area::ScrollArea;
use halcyon::widgets::sparkline::{Sparkline, SparklineConfig};

use super::*;

impl ShowcaseScreen {
    pub(super) fn build_live_data(&mut self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let scroll = cx
            .tree
            .add_child(parent, Box::new(ScrollArea::new(NodeId(0))), None, 0);
        cx.tree.set_flex(scroll, FlexParams::flexible(1.0));

        let root = cx.tree.add_child(
            scroll,
            Box::new(
                Flex::column()
                    .with_spacing(8.0)
                    .with_padding(EdgeInsets::all(8.0)),
            ),
            None,
            0,
        );
        halcyon::replace_widget!(cx.tree, scroll, ScrollArea::new(root));

        let summary_row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(8.0)), None, 0);
        for (i, &(title, value)) in [
            ("Ingress", "42.8k msg/s"),
            ("Backlog", "1,284 pending"),
            ("Workers", "38 / 44 active"),
            ("SLA", "99.982% inside target"),
        ]
        .iter()
        .enumerate()
        {
            let box_id = cx.tree.add_child(
                summary_row,
                Box::new(GroupBox::empty(title)),
                None,
                i as i16,
            );
            cx.tree.set_flex(box_id, FlexParams::flexible(1.0));
            cx.tree
                .add_child(box_id, Box::new(Label::new(value)), None, 0);
        }

        let stream_box = cx.tree.add_child(
            root,
            Box::new(GroupBox::empty("Streaming Metrics")),
            None,
            1,
        );
        let stream_col = cx.tree.add_child(
            stream_box,
            Box::new(Flex::column().with_spacing(6.0)),
            None,
            0,
        );

        let metrics: &[(&str, &Metric, Color, f64, &str)] = &[
            (
                "CPU load",
                &self.engine.alpha,
                Color::from_hex(0x2ECC71),
                100.0,
                "nominal",
            ),
            (
                "Memory pool",
                &self.engine.beta,
                Color::from_hex(0x3498DB),
                100.0,
                "stable",
            ),
            (
                "Disk I/O",
                &self.engine.gamma,
                Color::from_hex(0x00BCD4),
                100.0,
                "bursty",
            ),
            (
                "Network",
                &self.engine.delta,
                Color::from_hex(0xF39C12),
                100.0,
                "spiky",
            ),
            (
                "GPU queue",
                &self.engine.omega,
                Color::from_hex(0x1ABC9C),
                100.0,
                "active",
            ),
            (
                "Requests/s",
                &self.engine.spark_a,
                Color::from_hex(0x9B59B6),
                1000.0,
                "live",
            ),
            (
                "Latency",
                &self.engine.spark_b,
                Color::from_hex(0xE74C3C),
                500.0,
                "watch",
            ),
        ];

        for (i, &(name, metric, color, max, state)) in metrics.iter().enumerate() {
            let row = cx.tree.add_child(
                stream_col,
                Box::new(Flex::row().with_spacing(10.0)),
                None,
                i as i16,
            );

            let name_id =
                cx.tree
                    .add_child(row, Box::new(Label::new(name).with_size(11.0)), None, 0);
            cx.tree.set_flex(name_id, FlexParams::fixed(96.0));

            let gauge = LinearGauge::new(LinearGaugeConfig {
                min: 0.0,
                max,
                orientation: LinearGaugeOrientation::Horizontal,
                fill_color: Some(color),
                bar_height: 7.0,
                corner_radius: 0.0,
                show_value: false,
                live: true,
                ..Default::default()
            })
            .with_value(metric.value);
            let gauge_id = cx.tree.add_child(row, Box::new(gauge), None, 1);
            cx.tree.set_flex(gauge_id, FlexParams::flexible(1.0));
            self.core_ids.push(gauge_id);

            let value_label = cx.tree.add_child(
                row,
                Box::new(Label::new(&format!("{:.1}", metric.value)).with_size(11.0)),
                None,
                2,
            );
            cx.tree.set_flex(value_label, FlexParams::fixed(54.0));
            self.spark_value_label_ids.push(value_label);

            let data = metric
                .history
                .as_ref()
                .map(|h| h.iter().copied().collect())
                .unwrap_or_default();
            let spark = Sparkline::new()
                .with_config(SparklineConfig {
                    width: 132.0,
                    height: 20.0,
                    color: Some(color),
                    fill: true,
                    live: true,
                })
                .with_data(data);
            let spark_id = cx.tree.add_child(row, Box::new(spark), None, 3);
            self.sparkline_ids.push(spark_id);

            let state_id =
                cx.tree
                    .add_child(row, Box::new(Label::new(state).with_size(11.0)), None, 4);
            cx.tree.set_flex(state_id, FlexParams::fixed(72.0));
        }

        let feeds_box = cx
            .tree
            .add_child(root, Box::new(GroupBox::empty("Feed Health")), None, 2);
        let feeds_col = cx.tree.add_child(
            feeds_box,
            Box::new(Flex::column().with_spacing(4.0)),
            None,
            0,
        );
        for (i, &(feed, status, metric, gap)) in [
            ("market-feed-a", "synced", "seq=8842109", "gap=0"),
            ("market-feed-b", "synced", "seq=8842098", "gap=0"),
            ("telemetry-eu", "delayed", "p99=18.4ms", "gap=3"),
            ("orders-shadow", "replaying", "lag=2.1s", "gap=0"),
            ("risk-sim", "hot", "batches=128", "gap=0"),
        ]
        .iter()
        .enumerate()
        {
            let line = cx.tree.add_child(
                feeds_col,
                Box::new(Flex::row().with_spacing(12.0)),
                None,
                i as i16,
            );
            let feed_id = cx.tree.add_child(line, Box::new(Label::new(feed)), None, 0);
            cx.tree.set_flex(feed_id, FlexParams::fixed(124.0));
            let status_id = cx
                .tree
                .add_child(line, Box::new(Label::new(status)), None, 1);
            cx.tree.set_flex(status_id, FlexParams::fixed(88.0));
            let metric_id = cx
                .tree
                .add_child(line, Box::new(Label::new(metric)), None, 2);
            cx.tree.set_flex(metric_id, FlexParams::fixed(120.0));
            cx.tree.add_child(line, Box::new(Label::new(gap)), None, 3);
        }
    }
}
