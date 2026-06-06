// Showcase — Text & Forms tab content.
// Widgets lifted from examples/showcase/tab_inputs.rs (HEAD 460e723a):
//   Text widgets:  tab_inputs.rs:78-101
//   Pickers row:   tab_inputs.rs:305-366 (Environment ComboBox column dropped)
//   TagInput:      tab_inputs.rs:399-434
//   Headers:       tab_inputs.rs:479-485
// Widget construction is copy-verbatim from tab_inputs.rs; only the parent
// container ids and slot indices differ.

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
use halcyon::widgets::property_editor_v2::PropertyEditor;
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
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::conn_profile_source::ConnProfileSource;
use super::*;

impl ShowcaseScreen {
    pub(super) fn build_text_forms(&self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let scroll = cx
            .tree
            .add_child(parent, Box::new(ScrollArea::new(NodeId(0))), None, 0);
        cx.tree.set_flex(scroll, FlexParams::flexible(1.0));

        let col = cx
            .tree
            .add_child(scroll, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(cx.tree, scroll, ScrollArea::new(col));

        let top_row = cx
            .tree
            .add_child(col, Box::new(Flex::row().with_spacing(8.0)), None, 0);
        let bottom_row = cx
            .tree
            .add_child(col, Box::new(Flex::row().with_spacing(8.0)), None, 1);

        // ─── GroupBox: Connection Profile ───
        let text_box = cx.tree.add_child(
            top_row,
            Box::new(GroupBox::new(NodeId(0), "Connection Profile")),
            None,
            0,
        );
        cx.tree.set_flex(text_box, FlexParams::flexible(1.0));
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

        // Connection Profile rendered as PropertyEditor v2 (SPEC-HAL-260A).
        // Mount mirrors tab_property_editor.rs::build_property_editor. The
        // editor is fixed-height here because it sits inside a group box cell,
        // not a full tab.
        let mut editor = PropertyEditor::new();
        editor.add_name_column("Setting");
        let value_col_id = editor.add_value_column("Value");
        let source = Rc::new(RefCell::new(ConnProfileSource::new(value_col_id)));
        editor.set_data_source(source);
        let body_widget = editor.create_body_widget();
        let editor_id = cx.tree.add_child(text_col, Box::new(editor), None, 0);
        cx.tree.set_flex(editor_id, FlexParams::fixed(260.0));
        let scroll_area = ScrollArea::new_unwired().enable_horizontal_scrollbar(true);
        let scroll_area_id = cx.tree.add_child(editor_id, Box::new(scroll_area), None, 0);
        let body_id = cx
            .tree
            .add_child(scroll_area_id, Box::new(body_widget), None, 0);
        if let Some(node) = cx.tree.node_mut(scroll_area_id) {
            if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                sa.wire_content(body_id);
            }
        }

        // ─── GroupBox: Schedule & Identity ───
        let pickers_box = cx.tree.add_child(
            top_row,
            Box::new(GroupBox::new(NodeId(0), "Schedule & Identity")),
            None,
            1,
        );
        cx.tree.set_flex(pickers_box, FlexParams::fixed(420.0));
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
            bottom_row,
            Box::new(GroupBox::new(NodeId(0), "Classification")),
            None,
            0,
        );
        cx.tree.set_flex(tags_box, FlexParams::flexible(1.0));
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
            bottom_row,
            Box::new(GroupBox::new(NodeId(0), "Validation")),
            None,
            1,
        );
        cx.tree.set_flex(hs_box, FlexParams::flexible(1.0));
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
            .add_child(col, Box::new(FixedSpacer::vertical(8.0)), None, 2);
    }
}
