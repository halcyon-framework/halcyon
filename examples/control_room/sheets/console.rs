//! Docked master/detail, telemetry, inline table and checked shared inspector.

mod assets;

use super::{
    super::{
        charts::{self},
        commands::{Actions, Command, DialogKind, click},
        layout::{Fit, GridBuilder, Surface},
        model::{CHANNEL_POINTS, Filter, Group, Shared},
        ui::{self, Fields, Ui, rect},
    },
    pane,
};
use halcyon::{
    core::layout::FlexParams,
    widgets::{button::Button, text_field::TextField},
};

pub(super) fn mount(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    assets::mount(grid, shared, actions, ui);
    telemetry(grid, shared, actions, ui);
    table(grid, shared, actions, ui);
    inspector(grid, shared, actions, ui);
    for x in [249.0, 888.0, 1540.0] {
        let y = if x == 249.0 { 30.0 } else { 0.0 };
        grid.seam(x, y, 1.0, if x == 1540.0 { 1016.0 } else { 552.0 - y });
    }

    grid.seam(0.0, 552.0, 1540.0, 1.0);
}

fn telemetry(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let mut trend = pane(grid, rect(888.0, 0.0, 652.0, 552.0), Surface::Well);
    use halcyon::{
        core::{
            composition::{flex, mount, widget},
            layout::Alignment,
        },
        engines::cell_source::Severity,
        widgets::{flex::Flex, readout::StatusMarker, tooltip_host::TooltipHost},
    };
    let interval = |caption: &str, window| Button::with_text(caption).on_click(click(actions, Command::Window(window)));
    let (_, ((state, tip), five, thirty, two)) = ui::header_with_controls(
        &mut trend,
        0.0,
        652.0,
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
    let tip = trend.tree.resolve_widget(&tip).expect("telemetry toggle tooltip");
    let pause = mount(
        trend.tree,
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
    for (channel, (caption, code, unit)) in [
        ("Bearing temp.", "TI-2102B · H85", "°C"),
        ("Discharge", "PT-2102 · 40–68", "bar"),
        ("Flow", "FI-2102 · 300–480", "m³/h"),
        ("Vibration DE", "VI-2102A · H4.5", "mm/s"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 43.0 + channel as f32 * 111.0;
        let row_parent = trend.reserve(rect(0.0, y, 652.0, 85.0), Fit::Fill);
        let columns = halcyon::core::composition::mount(
            trend.tree,
            row_parent,
            halcyon::core::composition::widget(
                halcyon::widgets::flex::Flex::row()
                    .with_spacing(0.0)
                    .with_align_items(halcyon::core::layout::Alignment::Stretch),
            )
            .capture(),
        )
        .expect("shared telemetry columns");
        let columns_node = trend.tree.resolve_widget(&columns).expect("telemetry column identity");
        let mut readout = GridBuilder::new(trend.tree, columns_node, charts::READOUT_WIDTH, 85.0, Surface::Well);
        let heading = ui::muted(&mut readout, rect(25.0, 0.0, 160.0, 18.0), caption);
        readout.add(
            rect(12.0, 0.0 + 6.0, 6.0, 6.0),
            Fit::Fill,
            halcyon::widgets::readout::StatusMarker::for_series(charts::series_ink(channel)).expect("authored series ink"),
        );
        ui.theme.push(Box::new(move |tree, theme, _| {
            tree.update_widget(&heading, |label, effects| {
                let ink = super::super::charts::series_color(theme, channel);
                if label.color != Some(ink) {
                    label.color = Some(ink);
                    effects.invalidate_paint();
                }
            })
            .expect("series label ink");
        }));
        let code_label = ui::muted(&mut readout, rect(12.0, 0.0 + 18.0, 173.0, 18.0), code);
        ui.dynamic(code_label, move |model| {
            model
                .point(CHANNEL_POINTS[channel])
                .map(|point| match channel {
                    0 | 3 => format!("{} · H{}", point.tag, point.high),
                    _ => format!("{} · {}–{}", point.tag, point.low, point.high),
                })
                .unwrap_or_else(|| "Removed point".into())
        });
        let value = readout.add(
            rect(12.0, 0.0 + 39.0, 173.0, 40.0),
            Fit::Fill,
            halcyon::widgets::readout::ValueReadout::new("", unit)
                .expect("channel text")
                .with_size(halcyon::widgets::readout::ValueReadoutSize::Large),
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
        if channel == 0 {
            let mut badge = pane(&mut readout, rect(157.0, 0.0 + 1.0, 22.0, 22.0), Surface::None);
            badge.add(rect(0.0, 0.0, 22.0, 22.0), Fit::Fill, halcyon::widgets::readout::PriorityBadge::new(halcyon::widgets::readout::Priority::Warning));
            let badge = badge.finish();
            ui.projections.push(Box::new(move |tree, model| {
                let visible = model.point(CHANNEL_POINTS[0]).is_some_and(|point| point.alarm());
                tree.update_widget(&badge, |badge, effects| {
                    if badge.visible != visible {
                        badge.visible = visible;
                        effects.invalidate_layout();
                    }
                })
                .expect("live warning priority");
            }));
        }

        let readout = readout.finish();
        let readout_node = trend.tree.resolve_widget(&readout).expect("shared readout column");
        trend.tree.set_flex(readout_node, FlexParams::fixed(charts::READOUT_WIDTH));
        let presentation = {
            let model = shared.lock().expect("telemetry model");
            charts::presentation(&model, channel, model.telemetry.window_seconds)
        };
        let chart = halcyon::core::composition::mount(
            trend.tree,
            columns_node,
            halcyon::core::composition::widget(halcyon::widgets::sparkline::LineChart::new(presentation))
                .with_flex(FlexParams::flexible(1.0))
                .capture(),
        )
        .expect("stock telemetry chart");
        halcyon::core::composition::mount(
            trend.tree,
            columns_node,
            halcyon::core::composition::widget(halcyon::widgets::fixed_spacer::FixedSpacer::new(charts::TRAILING_INSET, 0.0))
                .with_flex(FlexParams::fixed(charts::TRAILING_INSET)),
        )
        .expect("telemetry trailing inset");
        charts::bind(ui, chart, channel, |model| model.telemetry_visible());
    }

    let captions = {
        let model = shared.lock().expect("axis model");
        charts::axis_captions(model.telemetry.samples.back().expect("seeded history").seconds, model.telemetry.window_seconds)
    };
    let axis = trend.add(
        rect(0.0, 488.0, 652.0, 24.0),
        Fit::Fill,
        halcyon::widgets::sparkline::AxisLabels::new(captions)
            .expect("local axis captions")
            .with_span_insets(charts::READOUT_WIDTH, charts::TRAILING_INSET)
            .expect("shared chart column bounds"),
    );
    charts::bind_axis(ui, axis);

    trend.finish();
}

fn table(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let mut table = pane(grid, rect(0.0, 552.0, 1540.0, 464.0), Surface::Pane);
    let descriptor = ui::header(&mut table, 0.0, 1540.0, "Data table with inline editing", "");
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
    let parent = table.reserve(rect(0.0, 66.0, 1540.0, 358.0), Fit::Fill);
    let list = super::super::data::point_table(shared, actions, ui);
    let handle = halcyon::core::composition::mount(
        table.tree,
        parent,
        halcyon::core::composition::list_view(list)
            .with_horizontal_scrollbar(true)
            .with_flex(FlexParams::flexible(1.0))
            .capture(),
    )
    .expect("ordinary virtualized point table");
    super::super::data::bind_point_table(ui, handle);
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
        &mut table,
        rect(0.0, 30.0, 1540.0, 36.0),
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
    let pending = ui::muted(&mut table, rect(12.0, 428.0, 940.0, 30.0), "");
    ui.dynamic(pending, |model| {
        format!(
            "{} of {} selected       {} pending{}",
            usize::from(model.selected_point.is_some()),
            model.points.len(),
            model.pending_points(),
            model.error.as_ref().map(|error| format!(" · {error}")).unwrap_or_default()
        )
    });
    ui::button(&mut table, rect(1240.0, 431.0, 110.0, 26.0), "Revert", actions, Command::RevertPoints);
    ui::tone(&mut table, rect(1360.0, 431.0, 168.0, 26.0), "Apply changes", halcyon::core::appearance::ButtonTone::Primary, actions, Command::ApplyPoints);
    table.finish();
}

fn inspector(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let mut pane = pane(grid, rect(1540.0, 0.0, 380.0, 1016.0), Surface::Pane);
    ui::header(&mut pane, 0.0, 380.0, "Inspector", "");
    let title = ui::label(&mut pane, rect(12.0, 36.0, 356.0, 28.0), "");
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
    fields.tabs(&mut pane, rect(0.0, 76.0, 380.0, 28.0), "inspector.tab", &["Properties", "Alarms", "History"], 0, Group::Session);
    let filter = fields.search(&mut pane, rect(12.0, 110.0, 356.0, 26.0), "inspector.filter", "");
    pane.tree
        .update_widget(&filter, |field, effects| {
            field.set_placeholder("Filter properties");
            effects.invalidate_paint();
        })
        .expect("inspector filter hint");
    super::super::inspector::mount_body(&mut pane, shared, actions, fields.ui);
    ui::button(&mut pane, rect(12.0, 982.0, 100.0, 26.0), "Reset", actions, Command::RevertPoints);
    ui::tone(&mut pane, rect(250.0, 982.0, 118.0, 26.0), "Apply", halcyon::core::appearance::ButtonTone::Primary, actions, Command::ApplyPoints);
    pane.finish();
}
