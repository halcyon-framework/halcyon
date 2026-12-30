//! The selected equipment owns its header, alarm and measured readouts.

use super::{super::super::model::PointId, Actions, Command, DialogKind, Fields, Fit, GridBuilder, Group, Shared, Surface, Ui, rect, ui};
use halcyon::{
    core::{
        composition::{mount as install, widget},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    engines::cell_source::Severity,
    utils::id::WidgetInternalId,
    widgets::{
        button::Button,
        label::{Label, LabelColorRole},
        readout::StatusBadge,
        text_field::TextField,
    },
};
use std::{cell::Cell, rc::Rc};

/// Only free label space and gaps absorb width; every run is measured in its
/// actual role before the state and command widths are assigned.
struct AssetHeading {
    id:      WidgetInternalId,
    running: Rc<Cell<bool>>,
    size:    Size,
}

impl WidgetDowncast for AssetHeading {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for AssetHeading {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        assert_eq!(children.len(), 6);
        let size = constraints.constrain(Size::new(constraints.max_width, 44.0));
        if size.width <= 0.0 || size.height <= 0.0 {
            for &child in children {
                cx.layout_child(child, Constraints::tight(Size::zero()));
                cx.set_child_rect(child, RectF::zero());
            }
            self.size = Size::zero();
            return LayoutResult::fit(self.size);
        }

        let state = if self.running.get() { 2 } else { 3 };
        let order = [0, 1, state, 4, 5];
        let natural: Vec<_> = order
            .iter()
            .map(|&index| cx.layout_child(children[index], Constraints::new(0.0, f32::INFINITY, 0.0, 26.0)))
            .collect();
        let width: f32 = natural.iter().map(|size| size.width).sum();
        let gap = ((size.width - width) / 4.0).clamp(2.0, 8.0);
        let split = width + gap * 4.0 > size.width;
        for (start, end, top, height) in if split {
            vec![(0, 3, 0.0, 18.0), (3, 5, 18.0, 26.0)]
        } else {
            vec![(0, 5, (size.height - 26.0) * 0.5, 26.0)]
        } {
            let used: f32 = natural[start..end].iter().map(|size| size.width).sum();
            let gap = ((size.width - used) / (end - start - 1) as f32).clamp(0.0, 8.0);
            let extra = (size.width - used - gap * (end - start - 1) as f32).max(0.0);
            let mut x = if start == 3 { extra } else { 0.0 };
            for index in start..end {
                let width = natural[index].width + if index == 1 { extra } else { 0.0 };
                let measured = cx.layout_child(children[order[index]], Constraints::new(width, width, 0.0, height));
                cx.set_child_rect(children[order[index]], rect(x, top + (height - measured.height) * 0.5, width, measured.height));
                x += width + gap;
            }
        }

        let hidden = children[if self.running.get() { 3 } else { 2 }];
        cx.layout_child(hidden, Constraints::tight(Size::zero()));
        cx.set_child_rect(hidden, RectF::zero());
        self.size = size;
        LayoutResult::fit(size)
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
    fn clip_bounds(&self) -> Option<RectF> {
        Some(rect(0.0, 0.0, self.size.width, self.size.height))
    }
    fn debug_type_name(&self) -> &'static str {
        "ControlRoomAssetHeading"
    }
}

pub(super) fn mount(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    ui::header(grid, 0.0, 888.0, "Master–detail", "");
    let mut master = super::super::pane(grid, rect(0.0, 30.0, 249.0, 522.0), Surface::Well);
    let sender = actions.clone();
    let mut search = TextField::new()
        .with_placeholder("Find asset")
        .with_leading_icon(halcyon::core::icon::IconId::SEARCH);
    search.set_on_change(move |text| sender(Command::AssetSearch(text.to_owned())));
    master.add(rect(12.0, 8.0, 225.0, 26.0), Fit::Control, search);
    super::super::super::master::mount_rows(&mut master, shared, actions, ui);
    master.finish();

    let mut detail = super::super::pane(grid, rect(249.0, 30.0, 639.0, 522.0), Surface::Pane);
    let running = Rc::new(Cell::new(true));
    let heading = detail.add(
        rect(12.0, 0.0, 615.0, 44.0),
        Fit::FixedHeight,
        AssetHeading {
            id:      WidgetInternalId::new(),
            running: running.clone(),
            size:    Size::zero(),
        },
    );
    let parent = detail.tree.resolve_widget(&heading).expect("selected asset heading");
    let tag = install(detail.tree, parent, widget(Label::new("")).capture()).expect("asset tag");
    ui.dynamic(tag, |model| model.assets[model.selected_asset].tag.into());
    let description =
        install(detail.tree, parent, widget(Label::new("").with_size(12.0).with_color_role(LabelColorRole::Secondary)).capture()).expect("asset description");
    ui.dynamic(description, |model| {
        let asset = &model.assets[model.selected_asset];
        format!("{} · {}", asset.title, asset.train)
    });
    install(detail.tree, parent, widget(StatusBadge::new("RUNNING").with_severity(Severity::Success))).expect("asset state");
    install(detail.tree, parent, widget(Label::new("STOPPED").with_size(12.0).with_color_role(LabelColorRole::Secondary))).expect("stopped state");
    let trend = install(
        detail.tree,
        parent,
        widget(Button::with_text("Open trend").on_click(super::super::super::commands::click(actions, Command::ShowTrends))).capture(),
    )
    .expect("asset trend command");
    let stop = install(
        detail.tree,
        parent,
        widget(Button::with_text("Stop").on_click(super::super::super::commands::click(actions, Command::Dialog(DialogKind::Stop)))).capture(),
    )
    .expect("asset stop command");
    detail
        .tree
        .update_widget(&stop, |button, effects| {
            button.set_tone(halcyon::core::appearance::ButtonTone::Destructive);
            effects.invalidate_paint();
        })
        .expect("explicit stop tone");
    ui.projections.push(Box::new(move |tree, model| {
        let live = model.assets[model.selected_asset].running;
        if running.replace(live) != live {
            tree.update_widget(&heading, |_, effects| effects.invalidate_layout())
                .expect("asset running tag");
        }
        for (handle, enabled) in [(&stop, live), (&trend, true)] {
            tree.request_widget_enabled_handle(handle, enabled).expect("asset command availability");
        }
    }));

    let mut alarm = super::super::pane(&mut detail, rect(0.0, 46.0, 639.0, 34.0), Surface::Warning);
    alarm.add(rect(8.0, 6.0, 22.0, 22.0), Fit::Fill, halcyon::widgets::readout::PriorityBadge::new(halcyon::widgets::readout::Priority::Warning));
    let message = ui::label(&mut alarm, rect(38.0, 3.0, 454.0, 28.0), "");
    ui.dynamic(message.clone(), |model| {
        model
            .asset_alarm()
            .map(|point| {
                format!(
                    "Bearing temperature high · {} · {:.1} °C  H{:.0}{}",
                    point.tag,
                    point.value,
                    point.high,
                    if point.acknowledged { " · ACK" } else { "" }
                )
            })
            .unwrap_or_default()
    });
    super::super::super::presentation::line_tone(ui, message, |_| super::super::super::presentation::Tone::Warning);
    let ack = ui::button(&mut alarm, rect(507.0, 4.0, 120.0, 26.0), "Acknowledge", actions, Command::Acknowledge);
    let alarm = alarm.finish();
    ui.projections.push(Box::new(move |tree, model| {
        let condition = model.asset_alarm();
        tree.update_widget(&alarm, |grid, effects| {
            if grid.visible != condition.is_some() {
                grid.visible = condition.is_some();
                effects.invalidate_layout();
            }
        })
        .expect("selected asset alarm visibility");
        tree.request_widget_enabled_handle(&ack, condition.is_some_and(|point| !point.acknowledged))
            .expect("alarm acknowledgement availability");
    }));

    let mut summary = super::super::pane(&mut detail, rect(12.0, 80.0, 615.0, 59.0), Surface::Well);
    for (index, (caption, unit)) in [("SPEED", "rpm"), ("DISCHARGE", "bar"), ("FLOW", "m³/h"), ("SURGE MARGIN", "%")]
        .into_iter()
        .enumerate()
    {
        let x = index as f32 * 153.75;
        ui::muted(&mut summary, rect(x + 10.0, 2.0, 140.0, 18.0), caption);
        let metric = summary.add(rect(x + 10.0, 21.0, 140.0, 34.0), Fit::Fill, halcyon::widgets::readout::ValueReadout::new("", unit).expect("summary text"));
        ui.projections.push(Box::new(move |tree, model| {
            let values = model.asset_readings();
            let value = match index {
                0 => format!("{:.0}", values[7]),
                1 => format!("{:.1}", values[1]),
                2 => format!("{:.0}", values[3]),
                _ => format!("{:.1}", 14.2 + model.selected_asset as f64 - 1.0),
            };
            tree.update_widget(&metric, |metric, effects| {
                if metric.set_content(value, unit).expect("summary text") {
                    effects.invalidate_paint();
                }
            })
            .expect("selected equipment summary");
        }));
        if index > 0 {
            summary.seam(x, 8.0, 1.0, 43.0);
        }
    }

    summary.finish();

    for (column, title, labels) in [
        (
            0,
            "OPERATING POINT",
            [
                "Suction pressure",
                "Suction temp.",
                "Discharge temp.",
                "Pressure ratio",
                "Shaft power",
                "Anti-surge valve",
                "Polytropic eff.",
            ],
        ),
        (
            1,
            "MACHINE",
            [
                "Type",
                "Run hours",
                "Starts",
                "Lube oil pressure",
                "Seal gas ΔP",
                "Next overhaul",
                "Serial number",
            ],
        ),
    ] {
        let mut group = super::super::pane(&mut detail, rect(column as f32 * 319.5, 139.0, 319.5, 195.0), Surface::None);
        ui::rule(&mut group, 6.0, 319.5, title);
        for (row, label) in labels.into_iter().enumerate() {
            let y = 30.0 + row as f32 * 22.0;
            ui::muted(&mut group, rect(12.0, y, 157.0, 22.0), label);
            let handle = ui::label(&mut group, rect(173.0, y, 134.0, 22.0), "");
            ui.dynamic(handle, move |model| {
                let values = model.asset_readings();
                if column == 0 {
                    match row {
                        0 => format!("{:.2} bar", values[0]),
                        1 => format!("{:.1} °C", 31.6 + model.selected_asset as f64 - 1.0),
                        2 => format!(
                            "{:.1} °C",
                            if model.selected_asset == 1 {
                                model.point(PointId(5)).map_or(112.4, |point| point.value)
                            } else {
                                107.0 + model.selected_asset as f64
                            }
                        ),
                        3 => format!("{:.2}", values[2]),
                        4 => format!("{:.2} MW", values[5]),
                        5 => "0.0 %".into(),
                        _ => format!("{:.1} %", values[6]),
                    }
                } else {
                    match row {
                        0 => format!("GT-{}", model.assets[model.selected_asset].tag.trim_start_matches("K-")),
                        1 => format!("{} h", 18420 + model.selected_asset as u64 * 70 - 70),
                        2 => format!("{}", 211 + model.selected_asset),
                        3 => format!("{:.2} bar", values[12]),
                        4 => format!("{:.2} bar", values[13]),
                        5 => "2027-04".into(),
                        _ => format!("K21-{:06}", 4416 + model.selected_asset),
                    }
                }
            });
            group.seam(12.0, y + 21.0, 295.5, 1.0);
        }

        group.finish();
    }

    ui::rule(&mut detail, 334.0, 639.0, "LOAD SHARING");
    detail.caption_columns(&[(rect(12.0, 358.0, 615.0, 58.0), 142.0)]);
    detail.caption_columns(&[
        (rect(12.0, 422.0, 599.0 / 3.0, 26.0), 85.0),
        (rect(12.0 + 623.0 / 3.0, 422.0, 599.0 / 3.0, 26.0), 85.0 + 623.0 / 3.0),
        (rect(12.0 + 1246.0 / 3.0, 422.0, 599.0 / 3.0, 26.0), 85.0 + 1246.0 / 3.0),
    ]);
    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Console,
    };
    super::super::row_caption(&mut detail, 358.0, "Strategy");
    fields.segments(&mut detail, rect(142.0, 358.0, 485.0, 26.0), "console.strategy", &["Equal margin", "Equal flow", "Fixed"], 0);
    super::super::row_caption(&mut detail, 390.0, "Bias");
    fields.slider(&mut detail, rect(142.0, 390.0, 347.0, 26.0), "console.bias", 5.0, -100.0, 100.0, 1);
    fields.number(&mut detail, rect(499.0, 390.0, 96.0, 26.0), "console.bias", 5.0, -100.0, 100.0, 1);
    ui::muted(&mut detail, rect(601.0, 390.0, 26.0, 26.0), "%");
    for (index, (caption, key, initial, unit, decimals)) in [
        ("Max step", "console.step", 25.0, "rpm/min", 0),
        ("Hold-off", "console.hold", 60.0, "s", 0),
        ("Deadband", "console.deadband", 0.8, "%", 1),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 12.0 + index as f32 * 623.0 / 3.0;
        ui::caption(&mut detail, rect(x, 422.0, 70.0, 26.0), caption);
        fields.unit_number(&mut detail, rect(x + 73.0, 422.0, 599.0 / 3.0 - 73.0, 26.0), key, initial, 0.0, 600.0, decimals, "", unit);
    }

    fields.check(&mut detail, rect(12.0, 458.0, 330.0, 26.0), "console.include", "Include in performance controller", true);
    fields.check(&mut detail, rect(350.0, 458.0, 277.0, 26.0), "console.unload", "Allow automatic unload", false);
    detail.finish();
}
