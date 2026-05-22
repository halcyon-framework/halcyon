// Showcase — Controls tab content.
// Method body moved from examples/showcase.rs:1092-1568 (HEAD cb61e7e2).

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
    pub(super) fn build_controls(&self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let scroll = cx
            .tree
            .add_child(parent, Box::new(ScrollArea::new(NodeId(0))), None, 0);
        cx.tree.set_flex(scroll, FlexParams::flexible(1.0));

        let col = cx
            .tree
            .add_child(scroll, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(cx.tree, scroll, ScrollArea::new(col));

        // ─── GroupBox: Text Input ───
        let text_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "Text Input")),
            None,
            0,
        );
        let text_col = cx.tree.add_child(
            text_box,
            Box::new(Flex::column().with_spacing(8.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            text_box,
            GroupBox::new(text_col, "Text Input")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // TextField
        let tf =
            halcyon::widgets::text_field::TextField::new().with_placeholder("Enter hostname...");
        cx.tree.add_child(text_col, Box::new(tf), None, 0);

        // TextField with initial value
        let tf2 = halcyon::widgets::text_field::TextField::new()
            .with_text("192.168.1.100")
            .with_placeholder("IP Address");
        cx.tree.add_child(text_col, Box::new(tf2), None, 1);

        // SpinBox
        let sb = halcyon::widgets::spin_box::SpinBox::new()
            .with_label("Port")
            .with_value(8080)
            .with_min(1)
            .with_max(65535)
            .with_step(1);
        cx.tree.add_child(text_col, Box::new(sb), None, 2);

        // TextArea
        let ta = halcyon::widgets::text_area::TextArea::new()
            .with_text("# Server Configuration\nmax_connections = 1024\ntimeout_ms = 5000\nlog_level = info")
            .with_min_height(80.0);
        cx.tree.add_child(text_col, Box::new(ta), None, 3);

        // ─── GroupBox: Selection ───
        let sel_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "Selection")),
            None,
            1,
        );
        let sel_col =
            cx.tree
                .add_child(sel_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            sel_box,
            GroupBox::new(sel_col, "Selection")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Checkbox row
        let check_row = cx.tree.add_child(
            sel_col,
            Box::new(Flex::row().with_spacing(16.0).with_wrap()),
            None,
            0,
        );
        let cb1 = halcyon::widgets::checkbox::Checkbox::checked(true).with_label("Enable logging");
        cx.tree.add_child(check_row, Box::new(cb1), None, 0);
        let cb2 = halcyon::widgets::checkbox::Checkbox::new().with_label("Verbose output");
        cx.tree.add_child(check_row, Box::new(cb2), None, 1);
        let cb3 = halcyon::widgets::checkbox::Checkbox::checked(true).with_label("Auto-restart");
        cx.tree.add_child(check_row, Box::new(cb3), None, 2);

        // Switch row
        let switch_row = cx.tree.add_child(
            sel_col,
            Box::new(Flex::row().with_spacing(16.0).with_wrap()),
            None,
            1,
        );
        let sw1 = halcyon::widgets::switch::Switch::new().with_label("Dark mode");
        cx.tree.add_child(switch_row, Box::new(sw1), None, 0);
        let sw2 = halcyon::widgets::switch::Switch::on(true).with_label("Notifications");
        cx.tree.add_child(switch_row, Box::new(sw2), None, 1);

        // SegmentedControl
        let sc = halcyon::widgets::segmented_control::SegmentedControl::new(
            vec![
                halcyon::widgets::segmented_control::Segment::new("Overview"),
                halcyon::widgets::segmented_control::Segment::new("Details"),
                halcyon::widgets::segmented_control::Segment::new("History"),
                halcyon::widgets::segmented_control::Segment::new("Settings"),
            ],
            0,
        );
        cx.tree.add_child(sel_col, Box::new(sc), None, 2);

        // ─── GroupBox: Range ───
        let range_box =
            cx.tree
                .add_child(col, Box::new(GroupBox::new(NodeId(0), "Range")), None, 2);
        let range_col = cx.tree.add_child(
            range_box,
            Box::new(Flex::column().with_spacing(8.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            range_box,
            GroupBox::new(range_col, "Range")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Slider
        let sl = halcyon::widgets::slider::Slider::new(0.0, 1.0)
            .with_label("Volume")
            .with_value(0.7);
        cx.tree.add_child(range_col, Box::new(sl), None, 0);

        // Slider with different value
        let sl2 = halcyon::widgets::slider::Slider::new(0.0, 1.0)
            .with_label("Brightness")
            .with_value(0.45);
        cx.tree.add_child(range_col, Box::new(sl2), None, 1);

        // RangeSlider
        let rs = halcyon::widgets::range_slider::RangeSlider::new(0.0, 1000.0, 200.0, 800.0)
            .with_label("Price range");
        cx.tree.add_child(range_col, Box::new(rs), None, 2);

        // ─── GroupBox: Buttons & Actions ───
        let btn_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "Buttons & Actions")),
            None,
            3,
        );
        let btn_col =
            cx.tree
                .add_child(btn_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            btn_box,
            GroupBox::new(btn_col, "Buttons & Actions")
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
            .add_child(b1, Box::new(Label::new("Apply")), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            b1,
            Button::new(b1_label).with_padding(8.0).on_click(|| {
                println!("Apply clicked");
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
            .add_child(b2, Box::new(Label::new("Reset")), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            b2,
            Button::new(b2_label).with_padding(8.0).on_click(|| {
                println!("Reset clicked");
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
            .add_child(b3, Box::new(Label::new("Cancel")), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            b3,
            Button::new(b3_label).with_padding(8.0).on_click(|| {
                println!("Cancel clicked");
            })
        );

        // Progress bars in different styles
        let pb_row = cx.tree.add_child(
            btn_col,
            Box::new(Flex::row().with_spacing(16.0).with_wrap()),
            None,
            1,
        );
        let pb2 = ProgressBar::new()
            .with_value(0.45)
            .with_label("Bar")
            .with_display_style(halcyon::core::paint::TrackDisplayStyle::Bar);
        cx.tree.add_child(pb_row, Box::new(pb2), None, 0);

        let pb3 = ProgressBar::new()
            .with_value(0.80)
            .with_label("Pill")
            .with_display_style(halcyon::core::paint::TrackDisplayStyle::Pill);
        cx.tree.add_child(pb_row, Box::new(pb3), None, 1);

        // ─── GroupBox: Dropdowns & Pickers ───
        let dp_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "Dropdowns & Pickers")),
            None,
            4,
        );
        let dp_col = cx
            .tree
            .add_child(dp_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            dp_box,
            GroupBox::new(dp_col, "Dropdowns & Pickers")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Single row: Environment | Start Date | Schedule Time | Theme Color
        let dp_row = cx
            .tree
            .add_child(dp_col, Box::new(Flex::row().with_spacing(12.0)), None, 0);

        // Environment (grow=0)
        let env_col =
            cx.tree
                .add_child(dp_row, Box::new(Flex::column().with_spacing(2.0)), None, 0);
        cx.tree
            .add_child(env_col, Box::new(Label::new("Environment")), None, 0);
        let cb = halcyon::widgets::combo_box::ComboBox::simple(vec![
            "Production".into(),
            "Staging".into(),
            "Development".into(),
            "Testing".into(),
            "Canary".into(),
        ]);
        cx.tree.add_child(env_col, Box::new(cb), None, 1);

        // Start Date (grow=0)
        let sd_col = cx
            .tree
            .add_child(dp_row, Box::new(Flex::column().with_spacing(2.0)), None, 1);
        cx.tree
            .add_child(sd_col, Box::new(Label::new("Start Date")), None, 0);
        let dpf = halcyon::widgets::date_picker_field::DatePickerField::new();
        cx.tree.add_child(sd_col, Box::new(dpf), None, 1);

        // Schedule Time (grow=0)
        let st_col = cx.tree.add_child(
            dp_row,
            Box::new(
                Flex::column()
                    .with_spacing(2.0)
                    .with_align_items(halcyon::core::layout::Alignment::Start),
            ),
            None,
            2,
        );
        cx.tree
            .add_child(st_col, Box::new(Label::new("Schedule Time")), None, 0);
        let tp = halcyon::widgets::time_picker::TimePicker::new(
            halcyon::widgets::time_picker::TimeValue::new(14, 30, None),
        );
        cx.tree.add_child(st_col, Box::new(tp), None, 1);

        // Theme Color (grow=0)
        let tc_col = cx.tree.add_child(
            dp_row,
            Box::new(
                Flex::column()
                    .with_spacing(2.0)
                    .with_align_items(halcyon::core::layout::Alignment::Start),
            ),
            None,
            3,
        );
        cx.tree
            .add_child(tc_col, Box::new(Label::new("Theme Color")), None, 0);
        let cpf = halcyon::widgets::color_picker_field::ColorPickerField::new()
            .with_color(Color::from_hex(0xFF0000));
        cx.tree.add_child(tc_col, Box::new(cpf), None, 1);

        // ─── GroupBox: Radio & Tags ───
        let rt_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "Radio & Tags")),
            None,
            5,
        );
        let rt_col = cx
            .tree
            .add_child(rt_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            rt_box,
            GroupBox::new(rt_col, "Radio & Tags")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // RadioGroup — Size selection
        let rg_options = [
            (halcyon::widgets::radio_group::RadioId(0), "Small"),
            (halcyon::widgets::radio_group::RadioId(1), "Medium"),
            (halcyon::widgets::radio_group::RadioId(2), "Large"),
            (halcyon::widgets::radio_group::RadioId(3), "Custom"),
        ];
        let rg = halcyon::widgets::radio_group_widget::RadioGroup::with_labeled_options(
            halcyon::widgets::radio_group_widget::RadioGroupId(1),
            &rg_options,
        );
        cx.tree.add_child(rt_col, Box::new(rg), None, 0);

        // TagInput — pre-populated with rust/gpu/wgpu
        let tag_items = vec![
            halcyon::widgets::tag_input::TagItem {
                id: 0,
                label: "rust".to_string(),
                group: None,
                enabled: true,
            },
            halcyon::widgets::tag_input::TagItem {
                id: 1,
                label: "gpu".to_string(),
                group: None,
                enabled: true,
            },
            halcyon::widgets::tag_input::TagItem {
                id: 2,
                label: "wgpu".to_string(),
                group: None,
                enabled: true,
            },
            halcyon::widgets::tag_input::TagItem {
                id: 3,
                label: "wgsl".to_string(),
                group: None,
                enabled: true,
            },
            halcyon::widgets::tag_input::TagItem {
                id: 4,
                label: "shaders".to_string(),
                group: None,
                enabled: true,
            },
        ];
        let ti = halcyon::widgets::tag_input::TagInput::new()
            .with_items(tag_items)
            .with_selection(&[0, 1, 2]);
        cx.tree.add_child(rt_col, Box::new(ti), None, 1);

        // ─── GroupBox: Indicators ───
        let ind_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "Indicators")),
            None,
            6,
        );
        let ind_col =
            cx.tree
                .add_child(ind_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            ind_box,
            GroupBox::new(ind_col, "Indicators")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // LinearGauge: Disk Usage
        let lg1 = LinearGauge::new(LinearGaugeConfig {
            min: 0.0,
            max: 100.0,
            label: Some("Disk Usage".to_string()),
            ..Default::default()
        })
        .with_value(72.0);
        cx.tree.add_child(ind_col, Box::new(lg1), None, 0);

        // LinearGauge: Network Load
        let lg2 = LinearGauge::new(LinearGaugeConfig {
            min: 0.0,
            max: 100.0,
            label: Some("Network Load".to_string()),
            ..Default::default()
        })
        .with_value(35.0);
        cx.tree.add_child(ind_col, Box::new(lg2), None, 1);

        // BusyIndicator
        let bi =
            halcyon::widgets::busy_indicator::BusyIndicator::new().with_label("Indexing files...");
        cx.tree.add_child(ind_col, Box::new(bi), None, 2);

        // Divider between sections
        cx.tree
            .add_child(ind_col, Box::new(Divider::horizontal()), None, 3);

        // SectionHeader
        let sh = halcyon::widgets::section_header::SectionHeader::new("Status Overview")
            .with_secondary("All systems operational");
        cx.tree.add_child(ind_col, Box::new(sh), None, 4);

        // ─── GroupBox: Sliders (Advanced) ───
        let sla_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "Sliders (Advanced)")),
            None,
            7,
        );
        let sla_col =
            cx.tree
                .add_child(sla_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            sla_box,
            GroupBox::new(sla_col, "Sliders (Advanced)")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Slider with editable value display (right side, default)
        let sl_val = halcyon::widgets::slider::Slider::new(0.0, 100.0)
            .with_value(42.0)
            .with_label("Opacity")
            .with_value_display();
        cx.tree.add_child(sla_col, Box::new(sl_val), None, 0);

        // Slider with value field on left side
        let sl_left = halcyon::widgets::slider::Slider::new(0.0, 100.0)
            .with_value(75.0)
            .with_label("Temperature")
            .with_value_display()
            .with_value_field_side(halcyon::widgets::slider::ValueFieldSide::Left);
        cx.tree.add_child(sla_col, Box::new(sl_left), None, 1);

        // Bottom padding
        cx.tree
            .add_child(col, Box::new(FixedSpacer::vertical(8.0)), None, 8);
    }
}
