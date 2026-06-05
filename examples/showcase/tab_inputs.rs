// Showcase — Inputs tab content.
// Widgets: button, checkbox, switch, slider, range slider, segmented control,
// combobox, spinbox, radio. Text widgets, pickers, tag input, divider, and
// section header live in tab_text_forms.rs. Live progress bars and gauges
// live in tab_display.rs.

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
    pub(super) fn build_inputs(&self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let scroll = cx
            .tree
            .add_child(parent, Box::new(ScrollArea::new(NodeId(0))), None, 0);
        cx.tree.set_flex(scroll, FlexParams::flexible(1.0));

        let col = cx
            .tree
            .add_child(scroll, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(cx.tree, scroll, ScrollArea::new(col));

        let control_row = cx
            .tree
            .add_child(col, Box::new(Flex::row().with_spacing(8.0)), None, 0);
        let routing_row = cx
            .tree
            .add_child(col, Box::new(Flex::row().with_spacing(8.0)), None, 1);

        // ─── GroupBox: Runtime Endpoint ───
        let num_box = cx.tree.add_child(
            control_row,
            Box::new(GroupBox::new(NodeId(0), "Runtime Endpoint")),
            None,
            0,
        );
        cx.tree.set_flex(num_box, FlexParams::fixed(260.0));
        let num_col =
            cx.tree
                .add_child(num_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            num_box,
            GroupBox::new(num_col, "Runtime Endpoint")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // SpinBox
        let sb = halcyon::widgets::spin_box::SpinBox::new()
            .with_label("Control port")
            .with_value(9443)
            .with_min(1)
            .with_max(65535)
            .with_step(1);
        cx.tree.add_child(num_col, Box::new(sb), None, 0);

        let node_col =
            cx.tree
                .add_child(num_col, Box::new(Flex::column().with_spacing(2.0)), None, 1);
        cx.tree
            .add_child(node_col, Box::new(Label::new("Target node")), None, 0);
        let node_cb = halcyon::widgets::combo_box::ComboBox::simple(vec![
            "ops-gpu-17".into(),
            "ops-gpu-18".into(),
            "staging-gpu-03".into(),
            "local-sim".into(),
        ]);
        cx.tree.add_child(node_col, Box::new(node_cb), None, 1);

        // ─── GroupBox: Execution Flags ───
        let sel_box = cx.tree.add_child(
            control_row,
            Box::new(GroupBox::new(NodeId(0), "Execution Flags")),
            None,
            1,
        );
        cx.tree.set_flex(sel_box, FlexParams::flexible(1.0));
        let sel_col =
            cx.tree
                .add_child(sel_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            sel_box,
            GroupBox::new(sel_col, "Execution Flags")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Checkbox row
        let check_row = cx.tree.add_child(
            sel_col,
            Box::new(Flex::row().with_spacing(16.0).with_wrap()),
            None,
            0,
        );
        let cb1 = halcyon::widgets::checkbox::Checkbox::checked(true).with_label("Audit trail");
        cx.tree.add_child(check_row, Box::new(cb1), None, 0);
        let cb2 = halcyon::widgets::checkbox::Checkbox::new().with_label("Verbose trace");
        cx.tree.add_child(check_row, Box::new(cb2), None, 1);
        let cb3 = halcyon::widgets::checkbox::Checkbox::checked(true).with_label("Auto-retry");
        cx.tree.add_child(check_row, Box::new(cb3), None, 2);

        // Switch row
        let switch_row = cx.tree.add_child(
            sel_col,
            Box::new(Flex::row().with_spacing(16.0).with_wrap()),
            None,
            1,
        );
        let sw1 = halcyon::widgets::switch::Switch::new().with_label("Safe mode");
        cx.tree.add_child(switch_row, Box::new(sw1), None, 0);
        let sw2 = halcyon::widgets::switch::Switch::on(true).with_label("Operator alerts");
        cx.tree.add_child(switch_row, Box::new(sw2), None, 1);

        // SegmentedControl
        let sc = halcyon::widgets::segmented_control::SegmentedControl::new(
            vec![
                halcyon::widgets::segmented_control::Segment::new("Live"),
                halcyon::widgets::segmented_control::Segment::new("Replay"),
                halcyon::widgets::segmented_control::Segment::new("Canary"),
                halcyon::widgets::segmented_control::Segment::new("Locked"),
            ],
            0,
        );
        cx.tree.add_child(sel_col, Box::new(sc), None, 2);

        // ─── GroupBox: Envelope ───
        let range_box = cx.tree.add_child(
            control_row,
            Box::new(GroupBox::new(NodeId(0), "Envelope")),
            None,
            2,
        );
        cx.tree.set_flex(range_box, FlexParams::flexible(1.0));
        let range_col = cx.tree.add_child(
            range_box,
            Box::new(Flex::column().with_spacing(8.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            range_box,
            GroupBox::new(range_col, "Envelope")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Slider
        let sl = halcyon::widgets::slider::Slider::new(0.0, 1.0)
            .with_label("Throttle")
            .with_value(0.7);
        cx.tree.add_child(range_col, Box::new(sl), None, 0);

        // Slider with different value
        let sl2 = halcyon::widgets::slider::Slider::new(0.0, 1.0)
            .with_label("GPU budget")
            .with_value(0.45);
        cx.tree.add_child(range_col, Box::new(sl2), None, 1);

        // RangeSlider
        let rs = halcyon::widgets::range_slider::RangeSlider::new(0.0, 1000.0, 200.0, 800.0)
            .with_label("Latency band");
        cx.tree.add_child(range_col, Box::new(rs), None, 2);

        // ─── GroupBox: Commands ───
        let btn_box = cx.tree.add_child(
            routing_row,
            Box::new(GroupBox::new(NodeId(0), "Commands")),
            None,
            0,
        );
        cx.tree.set_flex(btn_box, FlexParams::fixed(320.0));
        let btn_col =
            cx.tree
                .add_child(btn_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            btn_box,
            GroupBox::new(btn_col, "Commands")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Button row
        let btn_row = cx.tree.add_child(
            btn_col,
            Box::new(Flex::row().with_spacing(8.0).with_wrap()),
            None,
            0,
        );

        let b1 = cx.tree.add_child(
            btn_row,
            Box::new(Button::new(NodeId(0)).with_padding(8.0)),
            None,
            0,
        );
        let b1_label = cx
            .tree
            .add_child(b1, Box::new(Label::new("Stage")), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            b1,
            Button::new(b1_label).with_padding(8.0).on_click(|| {
                println!("Stage clicked");
            })
        );

        let b2 = cx.tree.add_child(
            btn_row,
            Box::new(Button::new(NodeId(0)).with_padding(8.0)),
            None,
            1,
        );
        let b2_label = cx
            .tree
            .add_child(b2, Box::new(Label::new("Apply")), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            b2,
            Button::new(b2_label).with_padding(8.0).on_click(|| {
                println!("Apply clicked");
            })
        );

        let b3 = cx.tree.add_child(
            btn_row,
            Box::new(Button::new(NodeId(0)).with_padding(8.0)),
            None,
            2,
        );
        let b3_label = cx
            .tree
            .add_child(b3, Box::new(Label::new("Rollback")), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            b3,
            Button::new(b3_label).with_padding(8.0).on_click(|| {
                println!("Rollback clicked");
            })
        );

        // ─── GroupBox: Routing ───
        let dp_box = cx.tree.add_child(
            routing_row,
            Box::new(GroupBox::new(NodeId(0), "Routing")),
            None,
            1,
        );
        cx.tree.set_flex(dp_box, FlexParams::flexible(1.0));
        let dp_col = cx
            .tree
            .add_child(dp_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            dp_box,
            GroupBox::new(dp_col, "Routing")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Environment (Label + ComboBox in a column)
        let env_col =
            cx.tree
                .add_child(dp_col, Box::new(Flex::column().with_spacing(2.0)), None, 0);
        cx.tree
            .add_child(env_col, Box::new(Label::new("Target fleet")), None, 0);
        let cb = halcyon::widgets::combo_box::ComboBox::simple(vec![
            "prod-eu-west-gpu".into(),
            "prod-us-east-gpu".into(),
            "staging-hil".into(),
            "bench-lab".into(),
            "local-sim".into(),
        ]);
        cx.tree.add_child(env_col, Box::new(cb), None, 1);

        // ─── GroupBox: Priority ───
        let rt_box = cx.tree.add_child(
            routing_row,
            Box::new(GroupBox::new(NodeId(0), "Priority")),
            None,
            2,
        );
        cx.tree.set_flex(rt_box, FlexParams::fixed(220.0));
        let rt_col = cx
            .tree
            .add_child(rt_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            rt_box,
            GroupBox::new(rt_col, "Priority")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // RadioGroup — Size selection
        let rg_options = [
            (halcyon::widgets::radio_group::RadioId(0), "Low"),
            (halcyon::widgets::radio_group::RadioId(1), "Normal"),
            (halcyon::widgets::radio_group::RadioId(2), "High"),
            (halcyon::widgets::radio_group::RadioId(3), "Critical"),
        ];
        let rg = halcyon::widgets::radio_group_widget::RadioGroup::with_labeled_options(
            halcyon::widgets::radio_group_widget::RadioGroupId(1),
            &rg_options,
        );
        cx.tree.add_child(rt_col, Box::new(rg), None, 0);

        // ─── GroupBox: Calibration ───
        let sla_box = cx.tree.add_child(
            routing_row,
            Box::new(GroupBox::new(NodeId(0), "Calibration")),
            None,
            3,
        );
        cx.tree.set_flex(sla_box, FlexParams::flexible(1.0));
        let sla_col =
            cx.tree
                .add_child(sla_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            sla_box,
            GroupBox::new(sla_col, "Calibration")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Slider with editable value display (right side, default)
        let sl_val = halcyon::widgets::slider::Slider::new(0.0, 100.0)
            .with_value(42.0)
            .with_label("Overlay alpha")
            .with_value_display();
        cx.tree.add_child(sla_col, Box::new(sl_val), None, 0);

        // Slider with value field on left side
        let sl_left = halcyon::widgets::slider::Slider::new(0.0, 100.0)
            .with_value(75.0)
            .with_label("Thermal cap")
            .with_value_display()
            .with_value_field_side(halcyon::widgets::slider::ValueFieldSide::Left);
        cx.tree.add_child(sla_col, Box::new(sl_left), None, 1);

        // Bottom padding
        cx.tree
            .add_child(col, Box::new(FixedSpacer::vertical(8.0)), None, 2);
    }
}
