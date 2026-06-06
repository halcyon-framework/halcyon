// Showcase — Inputs tab content.
// Widgets: button, checkbox, switch, slider, range slider, segmented control,
// combobox, spinbox, radio. Text widgets, pickers, tag input, divider, and
// section header live in tab_text_forms.rs. Live progress bars and gauges
// live in tab_display.rs.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::{Alignment, EdgeInsets, FlexParams};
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
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::*;

impl ShowcaseScreen {
    pub(super) fn build_inputs_and_controls(&self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let scroll = cx
            .tree
            .add_child(parent, Box::new(ScrollArea::new(NodeId(0))), None, 0);
        cx.tree.set_flex(scroll, FlexParams::flexible(1.0));

        let col = cx.tree.add_child(
            scroll,
            Box::new(
                Flex::column()
                    .with_spacing(8.0)
                    .with_padding(EdgeInsets::new(14.0, 14.0, 14.0, 14.0)),
            ),
            None,
            0,
        );
        halcyon::replace_widget!(cx.tree, scroll, ScrollArea::new(col));

        let row1 = cx.tree.add_child(
            col,
            Box::new(Flex::row().with_spacing(11.0).with_align_items(Alignment::Stretch)),
            None,
            0,
        );
        let row2 = cx.tree.add_child(
            col,
            Box::new(Flex::row().with_spacing(11.0).with_align_items(Alignment::Stretch)),
            None,
            1,
        );
        let row3 = cx.tree.add_child(
            col,
            Box::new(Flex::row().with_spacing(11.0).with_align_items(Alignment::Stretch)),
            None,
            2,
        );
        let row4 = cx.tree.add_child(
            col,
            Box::new(Flex::row().with_spacing(11.0).with_align_items(Alignment::Stretch)),
            None,
            3,
        );
        let row5 = cx.tree.add_child(
            col,
            Box::new(Flex::row().with_spacing(11.0).with_align_items(Alignment::Stretch)),
            None,
            4,
        );

        // ─── GroupBox: Runtime Endpoint ───
        let num_box = cx.tree.add_child(
            row1,
            Box::new(GroupBox::new(NodeId(0), "Runtime Endpoint")),
            None,
            0,
        );
        cx.tree.set_flex(num_box, FlexParams { grow: 1.0, shrink: 1.0, basis: 0.0 });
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
            row1,
            Box::new(GroupBox::new(NodeId(0), "Execution Flags")),
            None,
            1,
        );
        cx.tree.set_flex(sel_box, FlexParams { grow: 1.0, shrink: 1.0, basis: 0.0 });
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
            row2,
            Box::new(GroupBox::new(NodeId(0), "Envelope")),
            None,
            0,
        );
        cx.tree.set_flex(range_box, FlexParams { grow: 1.0, shrink: 1.0, basis: 0.0 });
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
            row3,
            Box::new(GroupBox::new(NodeId(0), "Commands")),
            None,
            1,
        );
        cx.tree.set_flex(btn_box, FlexParams { grow: 1.0, shrink: 1.0, basis: 0.0 });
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
            row4,
            Box::new(GroupBox::new(NodeId(0), "Routing")),
            None,
            0,
        );
        cx.tree.set_flex(dp_box, FlexParams { grow: 1.0, shrink: 1.0, basis: 0.0 });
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
            row4,
            Box::new(GroupBox::new(NodeId(0), "Priority")),
            None,
            1,
        );
        cx.tree.set_flex(rt_box, FlexParams { grow: 1.0, shrink: 1.0, basis: 0.0 });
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
            row2,
            Box::new(GroupBox::new(NodeId(0), "Calibration")),
            None,
            1,
        );
        cx.tree.set_flex(sla_box, FlexParams { grow: 1.0, shrink: 1.0, basis: 0.0 });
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

        // ─── GroupBox: Connection Profile ───
        let text_box = cx.tree.add_child(
            row3,
            Box::new(GroupBox::new(NodeId(0), "Connection Profile")),
            None,
            0,
        );
        cx.tree.set_flex(text_box, FlexParams { grow: 1.0, shrink: 1.0, basis: 0.0 });
        let text_col = cx.tree.add_child(
            text_box,
            Box::new(Flex::column().with_spacing(8.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            text_box,
            GroupBox::new(text_col, "Connection Profile")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        let tf = halcyon::widgets::text_field::TextField::new()
            .with_text("edge-router-07.ops.local")
            .with_placeholder("host or service alias");
        cx.tree.add_child(text_col, Box::new(tf), None, 0);

        let tf2 = halcyon::widgets::text_field::TextField::new()
            .with_text("10.42.18.77:9443")
            .with_placeholder("control endpoint");
        cx.tree.add_child(text_col, Box::new(tf2), None, 1);

        let ta = halcyon::widgets::text_area::TextArea::new()
            .with_text("[session]\nprofile = \"canary\"\nmax_inflight = 128\ntimeout_ms = 2500\ntrace_sample = 0.10\nrollback_on_error = true")
            .with_min_height(104.0);
        cx.tree.add_child(text_col, Box::new(ta), None, 2);

        // ─── GroupBox: Schedule & Identity ───
        let pickers_box = cx.tree.add_child(
            row5,
            Box::new(GroupBox::new(NodeId(0), "Schedule & Identity")),
            None,
            0,
        );
        cx.tree.set_flex(pickers_box, FlexParams { grow: 1.0, shrink: 1.0, basis: 0.0 });
        let pickers_col = cx.tree.add_child(
            pickers_box,
            Box::new(Flex::column().with_spacing(8.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            pickers_box,
            GroupBox::new(pickers_col, "Schedule & Identity")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Single row: Start Date | Schedule Time | Theme Color
        // (Environment ComboBox column dropped — ComboBox stays in Inputs.)
        let pickers_row = cx.tree.add_child(
            pickers_col,
            Box::new(Flex::row().with_spacing(12.0)),
            None,
            0,
        );

        // Start Date — copy of tab_inputs.rs:324-331
        let sd_col = cx.tree.add_child(
            pickers_row,
            Box::new(Flex::column().with_spacing(2.0)),
            None,
            0,
        );
        cx.tree
            .add_child(sd_col, Box::new(Label::new("Deploy date")), None, 0);
        let dpf = halcyon::widgets::date_picker_field::DatePickerField::new();
        cx.tree.add_child(sd_col, Box::new(dpf), None, 1);

        // Schedule Time — copy of tab_inputs.rs:333-349
        let st_col = cx.tree.add_child(
            pickers_row,
            Box::new(
                Flex::column()
                    .with_spacing(2.0)
                    .with_align_items(halcyon::core::layout::Alignment::Start),
            ),
            None,
            1,
        );
        cx.tree
            .add_child(st_col, Box::new(Label::new("Cutover time")), None, 0);
        let tp = halcyon::widgets::time_picker::TimePicker::new(
            halcyon::widgets::time_picker::TimeValue::new(14, 30, None),
        );
        cx.tree.add_child(st_col, Box::new(tp), None, 1);

        // Theme Color — copy of tab_inputs.rs:351-366
        let tc_col = cx.tree.add_child(
            pickers_row,
            Box::new(
                Flex::column()
                    .with_spacing(2.0)
                    .with_align_items(halcyon::core::layout::Alignment::Start),
            ),
            None,
            2,
        );
        cx.tree
            .add_child(tc_col, Box::new(Label::new("Severity color")), None, 0);
        let cpf = halcyon::widgets::color_picker_field::ColorPickerField::new()
            .with_color(Color::from_hex(0xE3A322));
        cx.tree.add_child(tc_col, Box::new(cpf), None, 1);

        // ─── GroupBox: Classification ───
        let tags_box = cx.tree.add_child(
            row4,
            Box::new(GroupBox::new(NodeId(0), "Classification")),
            None,
            2,
        );
        cx.tree.set_flex(tags_box, FlexParams { grow: 1.0, shrink: 1.0, basis: 0.0 });
        let tags_col = cx.tree.add_child(
            tags_box,
            Box::new(Flex::column().with_spacing(8.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            tags_box,
            GroupBox::new(tags_col, "Classification")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // TagInput — copy of tab_inputs.rs:399-434
        let tag_items = vec![
            halcyon::widgets::tag_input::TagItem {
                id: 0,
                label: "gpu".to_string(),
                group: None,
                enabled: true,
            },
            halcyon::widgets::tag_input::TagItem {
                id: 1,
                label: "release".to_string(),
                group: None,
                enabled: true,
            },
            halcyon::widgets::tag_input::TagItem {
                id: 2,
                label: "safety".to_string(),
                group: None,
                enabled: true,
            },
            halcyon::widgets::tag_input::TagItem {
                id: 3,
                label: "telemetry".to_string(),
                group: None,
                enabled: true,
            },
            halcyon::widgets::tag_input::TagItem {
                id: 4,
                label: "audit".to_string(),
                group: None,
                enabled: true,
            },
        ];
        let ti = halcyon::widgets::tag_input::TagInput::new()
            .with_items(tag_items)
            .with_selection(&[0, 1, 2]);
        cx.tree.add_child(tags_col, Box::new(ti), None, 0);

        // ─── GroupBox: Validation ───
        let hs_box = cx.tree.add_child(
            row5,
            Box::new(GroupBox::new(NodeId(0), "Validation")),
            None,
            1,
        );
        cx.tree.set_flex(hs_box, FlexParams { grow: 1.0, shrink: 1.0, basis: 0.0 });
        let hs_col = cx
            .tree
            .add_child(hs_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            hs_box,
            GroupBox::new(hs_col, "Validation")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // SectionHeader — copy of tab_inputs.rs:483-485
        let sh = halcyon::widgets::section_header::SectionHeader::new("Ready for dry run")
            .with_secondary("3 checks passed, 1 warning acknowledged");
        cx.tree.add_child(hs_col, Box::new(sh), None, 0);

        // Divider — copy of tab_inputs.rs:479-480
        cx.tree
            .add_child(hs_col, Box::new(Divider::horizontal()), None, 1);

        // Bottom padding
        cx.tree
            .add_child(col, Box::new(FixedSpacer::vertical(8.0)), None, 5);
    }
}
