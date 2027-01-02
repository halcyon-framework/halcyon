//! Docked master/detail, telemetry, inline table and checked shared inspector.

mod assets;

use super::super::{
    charts::{self},
    commands::{Actions, Command, DialogKind, click},
    compose,
    model::{CHANNEL_POINTS, Filter, Group, Shared},
    ui::{self, Fields, Ui},
};
use halcyon::{
    core::{
        layout::{Axis, FlexParams},
        widget_tree::{NodeId, WidgetTree},
    },
    widgets::{button::Button, flex::SurfaceRole, text_field::TextField},
};

pub(super) fn mount(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    use compose::panes::Divider;
    let (main, detail) = ui
        .panes
        .split(tree, parent, Divider::ConsoleInspector, Axis::Horizontal, (1540.0, 380.0), (900.0, 280.0));
    let (top, points) = ui
        .panes
        .split(tree, main, Divider::ConsoleTable, Axis::Vertical, (552.0, 464.0), (380.0, 210.0));
    let (assets, trends) = ui
        .panes
        .split(tree, top, Divider::ConsoleTelemetry, Axis::Horizontal, (888.0, 652.0), (568.0, 320.0));
    assets::mount(tree, assets, shared, actions, ui);
    telemetry(tree, trends, shared, actions, ui);
    table(tree, points, shared, actions, ui);
    inspector(tree, detail, shared, actions, ui);
}

fn telemetry(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let trend = compose::surface(tree, parent, FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::DataWell, None);
    use halcyon::{
        core::{
            composition::{flex, mount, widget},
            layout::Alignment,
        },
        engines::cell_source::Severity,
        widgets::{fixed_spacer::FixedSpacer, flex::Flex, readout::StatusMarker, tooltip_host::TooltipHost},
    };
    let interval = |caption: &str, window| Button::with_text(caption).on_click(click(actions, Command::Window(window)));
    let (_, ((state, tip), five, thirty, two)) = ui::header_with_controls(
        tree,
        trend,
        "Live telemetry",
        "",
        (
            flex(
                Flex::row().with_spacing(6.0).with_align_items(Alignment::Center),
                (
                    widget(StatusMarker::new(Severity::Success)).with_flex(FlexParams::fixed(8.0)).capture(),
                    widget(TooltipHost::new("Pause / resume live telemetry"))
                        .with_flex(FlexParams::fixed(76.0))
                        .capture(),
                ),
            )
            .with_flex(FlexParams::fixed(90.0)),
            widget(interval("5m", 300.0)).with_flex(FlexParams::fixed(50.0)).capture(),
            widget(interval("30m", 1800.0)).with_flex(FlexParams::fixed(50.0)).capture(),
            widget(interval("2h", 7200.0)).with_flex(FlexParams::fixed(50.0)).capture(),
        ),
    );
    let tip = tree.resolve_widget(&tip).expect("telemetry toggle tooltip");
    let pause = mount(
        tree,
        tip,
        widget(
            Button::with_text("Live")
                .with_toolbar_chrome(halcyon::core::appearance::ToolbarButtonTone::Neutral)
                .on_click(click(actions, Command::Pause)),
        )
        .capture(),
    )
    .expect("ordinary live toggle");
    for (button, window) in [(five, 300.0), (thirty, 1800.0), (two, 7200.0)] {
        ui.projections.push(Box::new(move |tree, model| {
            tree.update_widget(&button, |button, effects| {
                if button.set_toolbar_chrome(
                    halcyon::core::appearance::ToolbarButtonTone::Neutral,
                    Some(halcyon::core::appearance::ProductSelectionFact {
                        owner:    halcyon::core::appearance::ProductAppearanceOwner(0x435254),
                        selected: model.telemetry.window_seconds == window,
                    }),
                ) {
                    effects.invalidate_paint();
                }
            })
            .expect("selected telemetry interval");
        }));
    }
    ui.projections.push(Box::new(move |tree, model| {
        tree.update_widget(&pause, |button, effects| {
            let text = if model.telemetry.paused { "Paused" } else { "Live" };
            if button.text.as_deref() != Some(text) {
                button.text = Some(text.into());
                effects.invalidate_layout();
            }
        })
        .expect("live clock action");
        tree.update_widget(&state, |state, effects| {
            if state.set_severity(if model.telemetry.paused { Severity::Neutral } else { Severity::Success }) {
                effects.invalidate_paint();
            }
        })
        .expect("live status square");
    }));
    let data = compose::column(tree, trend, FlexParams::new(1.0, 1.0, 1.0), 0.0);
    compose::put(tree, data, FixedSpacer::vertical(13.0), FlexParams::new(0.0, 1.0, 13.0));
    for (channel, (caption, code, unit)) in [
        ("Bearing temp.", "TI-2102B · H85", "°C"),
        ("Discharge", "PT-2102 · 40–68", "bar"),
        ("Flow", "FI-2102 · 300–480", "m³/h"),
        ("Vibration DE", "VI-2102A · H4.5", "mm/s"),
    ]
    .into_iter()
    .enumerate()
    {
        if channel > 0 {
            compose::put(tree, data, FixedSpacer::vertical(26.0), FlexParams::new(0.0, 1.0, 26.0));
        }
        let line = compose::flow(
            tree,
            data,
            Flex::row()
                .with_align_items(Alignment::Stretch)
                .with_padding(halcyon::core::layout::EdgeInsets {
                    left:   0.0,
                    right:  charts::TRAILING_INSET,
                    top:    0.0,
                    bottom: 0.0,
                }),
            FlexParams::new(1.0, 0.0, 76.0),
        );
        let readout = compose::padded(
            tree,
            line,
            FlexParams::fixed(charts::READOUT_WIDTH),
            halcyon::core::layout::EdgeInsets {
                left:   12.0,
                right:  12.0,
                top:    0.0,
                bottom: 0.0,
            },
            0.0,
        );
        let caption_line = compose::row(tree, readout, FlexParams::fixed(18.0), 7.0);
        compose::put(
            tree,
            caption_line,
            halcyon::widgets::readout::StatusMarker::for_series(charts::series_ink(channel)).expect("authored series ink"),
            FlexParams::fixed(6.0),
        );
        let heading = compose::put(tree, caption_line, halcyon::widgets::label::Label::new(caption).with_size(12.0), FlexParams::new(1.0, 1.0, 1.0));
        ui.theme.push(Box::new(move |tree, theme, _| {
            tree.update_widget(&heading, |label, effects| {
                let ink = charts::series_color(theme, channel);
                if label.color != Some(ink) {
                    label.color = Some(ink);
                    effects.invalidate_paint();
                }
            })
            .expect("series label ink");
        }));
        if channel == 0 {
            let present = std::rc::Rc::new(std::cell::Cell::new(true));
            let read = present.clone();
            let slot = compose::put(
                tree,
                caption_line,
                halcyon::widgets::retained_slot::RetainedSlot::new().with_visibility(move || read.get()),
                FlexParams::fixed(16.0),
            );
            let slot_node = tree.resolve_widget(&slot).expect("priority slot");
            compose::put(tree, slot_node, halcyon::widgets::readout::PriorityBadge::new(halcyon::widgets::readout::Priority::Warning), FlexParams::default());
            ui.projections.push(Box::new(move |tree, model| {
                let next = model.point(CHANNEL_POINTS[0]).is_some_and(|point| point.alarm());
                if present.replace(next) != next {
                    tree.update_widget(&slot, |_, effects| effects.invalidate_layout())
                        .expect("live warning priority");
                }
            }));
        }
        let code_label = compose::put(
            tree,
            readout,
            halcyon::widgets::label::Label::new(code)
                .with_size(12.0)
                .with_color_role(halcyon::widgets::label::LabelColorRole::Secondary),
            FlexParams::fixed(18.0),
        );
        ui.dynamic(code_label, move |model| {
            model
                .point(CHANNEL_POINTS[channel])
                .map(|point| match channel {
                    0 | 3 => format!("{} · H{}", point.tag, point.high),
                    _ => format!("{} · {}–{}", point.tag, point.low, point.high),
                })
                .unwrap_or_else(|| "Removed point".into())
        });
        let value = compose::put(
            tree,
            readout,
            halcyon::widgets::readout::ValueReadout::new("", unit)
                .expect("channel text")
                .with_size(halcyon::widgets::readout::ValueReadoutSize::Large),
            FlexParams::fixed(40.0),
        );
        ui.projections.push(Box::new(move |tree, model| {
            let point = model.point(CHANNEL_POINTS[channel]);
            let text = point
                .map(|point| match channel {
                    3 => format!("{:.2}", point.value),
                    2 => format!("{:.0}", point.value),
                    _ => format!("{:.1}", point.value),
                })
                .unwrap_or_else(|| "—".into());
            let alarm = channel == 0 && point.is_some_and(|point| point.alarm());
            tree.update_widget(&value, |value, effects| {
                let content = value.set_content(text, unit).expect("channel text");
                let emphasis = value.set_emphasis(if alarm {
                    halcyon::widgets::readout::ValueEmphasis::Warning
                } else {
                    halcyon::widgets::readout::ValueEmphasis::Neutral
                });
                if content || emphasis {
                    effects.invalidate_paint();
                }
            })
            .expect("live channel value");
        }));

        let presentation = {
            let model = shared.lock().expect("telemetry model");
            charts::presentation(&model, channel, model.telemetry.window_seconds)
        };
        let chart = compose::put(tree, line, halcyon::widgets::sparkline::LineChart::new(presentation), FlexParams::new(1.0, 1.0, 1.0));
        charts::bind(ui, chart, channel, |model| model.telemetry_visible());
    }

    compose::put(tree, data, FixedSpacer::vertical(27.0), FlexParams::new(0.0, 1.0, 27.0));
    let captions = {
        let model = shared.lock().expect("axis model");
        charts::axis_captions(model.telemetry.samples.back().expect("seeded history").seconds, model.telemetry.window_seconds)
    };
    let axis = compose::put(
        tree,
        data,
        halcyon::widgets::sparkline::AxisLabels::new(captions)
            .expect("local axis captions")
            .with_span_insets(charts::READOUT_WIDTH, charts::TRAILING_INSET)
            .expect("shared chart column bounds"),
        FlexParams::fixed(24.0),
    );
    charts::bind_axis(ui, axis);
    compose::put(tree, data, FixedSpacer::vertical(40.0), FlexParams::new(0.0, 1.0, 40.0));
}

fn table(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let table = compose::surface(tree, parent, FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
    let descriptor = ui::header(tree, table, "Data table with inline editing", "");
    ui.theme.push(Box::new(move |tree, theme, _| {
        tree.set_label_text(&descriptor, if theme.is_dark() { "Darker cells are editable" } else { "Lighter cells are editable" })
            .expect("palette-specific editing hint");
    }));
    use halcyon::{
        core::{
            appearance::ToolbarButtonTone,
            composition::{build, toolbar_group, widget},
        },
        widgets::toolbar::ToolbarGroup,
    };
    let mut filter = TextField::new()
        .with_text(&shared.lock().expect("point search").point_search)
        .with_placeholder("Filter points")
        .with_leading_icon(halcyon::core::icon::IconId::SEARCH)
        .with_max_len(Some(4096));
    let sender = actions.clone();
    filter.set_on_change(move |text| sender(Command::PointSearch(text.to_owned())));
    let list = super::super::data::point_table(shared, actions, ui);
    let (controller, sink) = halcyon::model::dropdown_menu::dropdown_menu_handle();
    let mut column_menu = halcyon::widgets::dropdown_menu::DropdownMenu::new(controller, "Columns");
    column_menu.set_actions(
        ui.columns
            .iter()
            .enumerate()
            .map(|(index, (_, label))| halcyon::model::menu_item::MenuItem::ActionRow {
                id:       index as u32 + 1,
                label:    label.clone(),
                icon:     Some(halcyon::core::icon::IconId::CHECK),
                shortcut: None,
                disabled: false,
                submenu:  None,
            })
            .collect(),
    );
    ui.menus.push((sink, ui.columns.iter().map(|(id, _)| Command::ToggleColumn(*id)).collect()));
    let (columns, selectors) = ui::toolbar(
        tree,
        table,
        build(|scope| {
            scope.mount(toolbar_group(
                ToolbarGroup::new(),
                build(|group| {
                    for (text, icon, command, width) in [
                        ("Add point", halcyon::core::icon::IconId::PLUS, Command::AddPoint(false), 114.0),
                        ("Duplicate", halcyon::core::icon::IconId::DUPLICATE, Command::AddPoint(true), 114.0),
                        ("Remove", halcyon::core::icon::IconId::TRASH, Command::RemovePoint, 102.0),
                    ] {
                        let button = Button::with_text(text)
                            .try_with_icon(icon, halcyon::core::icon::IconSize::L)
                            .expect("registered toolbar symbol")
                            .try_with_presentation(halcyon::widgets::button::ButtonPresentation::TextAndIcon)
                            .expect("named toolbar content")
                            .with_toolbar_chrome(ToolbarButtonTone::Neutral)
                            .on_click(click(actions, command));
                        group.mount(widget(button).with_flex(FlexParams::fixed(width)))?;
                    }

                    Ok(())
                }),
            ))?;
            let selectors = scope.mount(toolbar_group(
                ToolbarGroup::new().with_boundary(halcyon::widgets::toolbar::ToolbarGroupBoundary::Divider),
                build(|scope| {
                    let mut selectors = Vec::new();
                    for (caption, filter) in [("All", Filter::All), ("Alarms", Filter::Alarms), ("Edited", Filter::Edited)] {
                        selectors.push(
                            scope.mount(
                                widget(
                                    Button::with_text(caption)
                                        .with_toolbar_chrome(ToolbarButtonTone::Neutral)
                                        .on_click(click(actions, Command::PointFilter(filter))),
                                )
                                .capture()
                                .with_flex(FlexParams::fixed(78.0)),
                            )?,
                        );
                    }
                    Ok(selectors)
                }),
            ))?;
            scope.mount(widget(halcyon::widgets::flex_spacer::FlexSpacer::new()).with_flex(FlexParams::flexible(1.0)))?;
            scope.mount(widget(filter).with_flex(FlexParams::fixed(220.0)))?;
            let columns = scope.mount(widget(column_menu).capture().with_flex(FlexParams::fixed(127.0)))?;
            Ok((columns, selectors))
        }),
    );

    ui.column_menu = Some(columns);
    let handle = halcyon::core::composition::mount(
        tree,
        table,
        halcyon::core::composition::list_view(list)
            .with_horizontal_scrollbar(true)
            .with_flex(FlexParams::new(1.0, 1.0, 1.0))
            .capture(),
    )
    .expect("ordinary virtualized point table");
    super::super::data::bind_point_table(ui, handle);
    ui.projections.push(Box::new(move |tree, model| {
        for (index, (filter, caption, count)) in [
            (Filter::All, "All", model.points.len()),
            (Filter::Alarms, "Alarms", model.points.iter().filter(|point| point.alarm()).count()),
            (Filter::Edited, "Edited", model.pending_points()),
        ]
        .into_iter()
        .enumerate()
        {
            tree.update_widget(&selectors[index], |button, effects| {
                let text = format!("{caption} {count}");
                if button.text.as_ref() != Some(&text) {
                    button.text = Some(text);
                    effects.invalidate_layout();
                }

                if button.set_toolbar_chrome(
                    ToolbarButtonTone::Neutral,
                    Some(halcyon::core::appearance::ProductSelectionFact {
                        owner:    halcyon::core::appearance::ProductAppearanceOwner(0x435246),
                        selected: model.point_filter == filter,
                    }),
                ) {
                    effects.invalidate_paint();
                }
            })
            .expect("live point filter count");
        }
    }));
    let footer = compose::commands(tree, table, 12.0);
    let pending = compose::put(tree, footer, halcyon::widgets::label::Label::new("").with_size(12.0), FlexParams::new(1.0, 1.0, 1.0));
    ui.dynamic(pending, |model| {
        format!(
            "{} of {} selected       {} pending{}",
            usize::from(model.selected_point.is_some()),
            model.points.len(),
            model.pending_points(),
            model.error.as_ref().map(|error| format!(" · {error}")).unwrap_or_default()
        )
    });
    ui::button(tree, footer, "Revert", actions, Command::RevertPoints);
    ui::tone(tree, footer, "Apply changes", halcyon::core::appearance::ButtonTone::Primary, actions, Command::ApplyPoints);
}

fn inspector(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let pane = compose::surface(tree, parent, FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
    ui::header(tree, pane, "Inspector", "");
    let caption = compose::padded(
        tree,
        pane,
        FlexParams::fixed(46.0),
        halcyon::core::layout::EdgeInsets {
            left:   12.0,
            right:  12.0,
            top:    6.0,
            bottom: 12.0,
        },
        0.0,
    );
    let title = compose::put(tree, caption, halcyon::widgets::label::Label::new(""), FlexParams::fixed(28.0));
    ui.dynamic(title, |model| {
        model
            .selected_point
            .and_then(|id| model.point(id))
            .map(|point| format!("{} · {}", point.tag, point.description))
            .unwrap_or_else(|| "No point selected".into())
    });
    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Console,
    };
    fields.tabs(tree, pane, "inspector.tab", &["Properties", "Alarms", "History"], 0, Group::Session);
    let filter_line = compose::padded(
        tree,
        pane,
        FlexParams::default(),
        halcyon::core::layout::EdgeInsets {
            left:   12.0,
            right:  12.0,
            top:    6.0,
            bottom: 6.0,
        },
        0.0,
    );
    let filter = fields.search_with("inspector.filter", "", |field| compose::put(tree, filter_line, field, FlexParams::default()));
    tree.update_widget(&filter, |field, effects| {
        field.set_placeholder("Filter properties");
        effects.invalidate_paint();
    })
    .expect("inspector filter hint");
    super::super::inspector::mount_body(tree, pane, shared, actions, fields.ui);
    let footer = compose::commands(tree, pane, 12.0);
    ui::button(tree, footer, "Reset", actions, Command::RevertPoints);
    ui::tone(tree, footer, "Apply", halcyon::core::appearance::ButtonTone::Primary, actions, Command::ApplyPoints);
}
