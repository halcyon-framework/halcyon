//! Control Room: an independent five-sheet native and browser application.
//! See README.md for navigation, local sample semantics and qualification.

#[cfg(target_arch = "wasm32")]
mod browser_host;
mod charts;
mod clock;
mod commands;
mod compose;
mod data;
mod fold;
mod heading;
mod inspector;
mod master;
mod modal;
mod model;
mod navigation;
mod numeric;
mod presentation;
mod screen_rate;
mod sheets;
mod specimens;
mod tables;
mod theme_menu;
mod ui;

#[cfg(target_arch = "wasm32")]
pub(crate) use browser_host::{report_error as report_browser_error, run_web, screen_for_host};

#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use sheets::assert_sheet03_numeric_rows;

#[cfg(all(test, feature = "test-harness"))]
#[allow(unused_imports)]
pub(crate) use tests::assert_square_command_symbol;

#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use specimens::tests::assert_preview_consumer_inputs;

#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use tests::assert_variant_aggregate_requests;

use commands::{Actions, Command};
use halcyon::{
    core::{
        app::{AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{mount, scroll_area, widget},
        widget_tree::WidgetHandle,
    },
    prelude::{LocalCommandProjection, LocalCommandWork, LocalCommands},
    widgets::label::{Label, LabelColorRole},
};
use model::{Model, Page, Shared};
use std::rc::Rc;

#[cfg(test)]
use halcyon::{
    core::{
        layout::Constraints,
        math::{RectF, Size},
        widget::Widget,
        widget_tree::NodeId,
    },
    widgets::{button::Button, flex::Flex},
};

struct Workspace {
    model:         Shared,
    ui:            ui::Ui,
    sheet_menu:    navigation::SheetMenu,
    sheet_tabs:    halcyon::model::tab_bar::TabBarSink,
    theme_menu:    theme_menu::ThemeMenu,
    theme_trigger: WidgetHandle<halcyon::widgets::dropdown_menu::DropdownMenu>,
    footer:        WidgetHandle<Label>,
    rate_label:    WidgetHandle<Label>,
    clock:         Option<clock::Clock>,
    revision:      u64,
    navigation:    bool,
    snapshot:      Option<Rc<Model>>,
}

impl Workspace {
    fn mount(
        cx: &mut ScreenFrameContext<'_>,
        model: Shared,
        actions: &Actions,
        root: &WidgetHandle<halcyon::widgets::flex::Flex>,
        rate_text: &str,
        panes: compose::panes::Preferences,
    ) -> Self {
        let parent = cx.tree.resolve_widget(root).expect("new application root");
        let page = model.lock().expect("application model").page;
        let heading = heading::mount_workspace(cx.tree, parent, page, actions);
        let sheet_menu = navigation::SheetMenu::new(heading.trigger);
        let sheet_tabs = heading.selection;
        let mut theme_menu = heading.theme_menu;
        let theme_trigger = heading.theme;
        if let Some(items) = theme_menu.prepare(theme_menu::ThemeChoice::selected(cx.app)) {
            cx.tree
                .update_widget(&theme_trigger, |menu, effects| {
                    menu.set_actions(items);
                    effects.invalidate_paint();
                })
                .expect("initial theme offer");
        }

        let content = mount(
            cx.tree,
            parent,
            scroll_area(
                halcyon::core::composition::viewport_content(
                    halcyon::core::math::Size::new(1200.0, 768.0),
                    widget(halcyon::widgets::flex::Flex::row().with_align_items(halcyon::core::layout::Alignment::Stretch)).capture(),
                )
                .expect("board minimum"),
            )
            .with_horizontal_scrollbar(true)
            .with_flex(halcyon::core::layout::FlexParams::new(1.0, 1.0, 1.0)),
        )
        .expect("board viewport");
        let ui = sheets::mount_board_with_preferences(cx.tree, content, &model, actions, panes);
        let (footer, rate_label, ()) = mount(
            cx.tree,
            parent,
            halcyon::core::composition::flex(
                halcyon::widgets::flex::Flex::row()
                    .with_spacing(12.0)
                    .with_align_items(halcyon::core::layout::Alignment::Center)
                    .with_padding(halcyon::core::layout::EdgeInsets {
                        left:   16.0,
                        right:  16.0,
                        top:    0.0,
                        bottom: 0.0,
                    })
                    .with_surface(
                        halcyon::widgets::flex::SurfaceTreatment::new(halcyon::widgets::flex::SurfaceRole::OuterChrome)
                            .with_seam(halcyon::widgets::flex::SurfaceEdge::Top),
                    ),
                (
                    widget(Label::new("").with_size(12.0).with_color_role(LabelColorRole::Secondary))
                        .with_flex(halcyon::core::layout::FlexParams::new(1.0, 1.0, 1.0))
                        .capture(),
                    widget(Label::new(rate_text).with_size(12.0).with_color_role(LabelColorRole::Secondary))
                        .with_flex(halcyon::core::layout::FlexParams::fixed(180.0))
                        .capture(),
                    widget(Label::new("Sample data").with_size(12.0).with_color_role(LabelColorRole::Secondary))
                        .with_flex(halcyon::core::layout::FlexParams::new(0.0, 0.0, 0.0)),
                ),
            )
            .with_flex(halcyon::core::layout::FlexParams::fixed(24.0)),
        )
        .expect("ordinary application footer");
        let clock = if {
            let state = model.lock().expect("application model");
            state.telemetry_visible() && !state.telemetry.paused
        } {
            cx.app.ui_waker().map(clock::Clock::new)
        } else {
            None
        };
        Self {
            model,
            ui,
            sheet_menu,
            sheet_tabs,
            theme_menu,
            theme_trigger,
            footer,
            rate_label,
            clock,
            revision: 0,
            navigation: false,
            snapshot: None,
        }
    }

    fn dispatch(&mut self, command: Command, cx: &mut ScreenContext<'_>) {
        // Resolve an absolute menu choice against the actual theme at settlement.
        let command = match command {
            Command::Theme(choice) if choice.needs_palette_toggle(cx.app) => Command::Palette,
            command => command,
        };

        match command {
            Command::ChooseSheet => {
                let page = self.model.lock().expect("sheet invocation context").page;
                if let Err(error) = self.sheet_menu.show(cx, page) {
                    let mut model = self.model.lock().expect("sheet invocation refusal");
                    model.error = Some(error);
                    model.changed();
                }

                return;
            }

            Command::Palette => {
                cx.toggle_theme();
                return;
            }

            Command::Theme(choice) => {
                choice.apply(cx.app);
                return;
            }

            #[cfg(target_arch = "wasm32")]
            Command::BrowserPalette { dark } => {
                if cx.app.theme.is_dark() != dark {
                    cx.toggle_theme();
                }

                return;
            }

            Command::Density(density) => {
                let mut theme = cx.app.theme.clone();
                theme.set_density(density);
                cx.set_theme(theme);
                return;
            }

            Command::ToggleColumn(column) => {
                let Some(tree) = cx.tree.as_deref_mut() else { return };
                if let Some(table) = &self.ui.point_table {
                    let changed = tree
                        .update_widget(table.handle(), |list, effects| {
                            let changed = list.toggle_column_visible(column);
                            if changed {
                                effects.invalidate_layout();
                            }
                            changed
                        })
                        .expect("ordinary point column visibility");
                    if changed {
                        let body = table.body_node(tree).expect("current point column body");
                        tree.mark_layout_dirty(body);
                    }
                    if let Some(menu) = &self.ui.column_menu {
                        let items = tree
                            .read_widget(table.handle(), |list| {
                                self.ui
                                    .columns
                                    .iter()
                                    .enumerate()
                                    .map(|(index, (id, label))| halcyon::model::menu_item::MenuItem::ActionRow {
                                        id:       index as u32 + 1,
                                        label:    label.clone(),
                                        icon:     list.is_column_visible(*id).then_some(halcyon::core::icon::IconId::CHECK),
                                        shortcut: None,
                                        disabled: false,
                                        submenu:  None,
                                    })
                                    .collect()
                            })
                            .expect("actual point column state");
                        tree.update_widget(menu, |menu, effects| {
                            menu.set_actions(items);
                            effects.invalidate_paint();
                        })
                        .expect("point table column choices");
                    }
                    return;
                }

                let mut model = self.model.lock().expect("column invocation refusal");
                model.error = Some("Point columns are unavailable on this sheet".into());
                model.changed();
                return;
            }

            Command::Dialog(kind) => {
                cx.nav_open_modal(Box::new(modal::Modal::new(self.model.clone(), kind)));
                return;
            }

            _ => {}
        }

        let mut model = self.model.lock().expect("application model");
        let result: Result<(), String> = match command {
            Command::Page(page) => {
                if model.page != page {
                    if let Some(tree) = cx.tree.as_deref() {
                        self.ui.panes.remember(tree);
                    }
                    model.page = page;
                    model.changed();
                    self.navigation = true;
                    self.clock = None;
                }

                Ok(())
            }

            Command::Text(key, value) => model.edit_text(key, value).map(|_| ()),
            Command::Toggle(key) => {
                let value = !model.fields[&key].value.flag();
                model.set_value(key, model::Value::Flag(value)).map(|_| ())
            }

            Command::Value(key, value) => {
                let alarm_tab = key == model::FieldKey("workbench.tab") && value == model::Value::Choice(1);
                model.set_value(key, value).map(|_| {
                    if alarm_tab && model.point_filter != model::Filter::Alarms {
                        model.point_filter = model::Filter::Alarms;
                        model.data_changed();
                    }
                })
            }

            Command::EquipmentGroup(included) => match model.set_equipment_group(included) {
                Ok(_) => return,
                Err(error) => Err(error),
            },
            Command::EquipmentInclusion(id, included) => model.set_equipment_included(id, included).map(|_| ()),
            Command::Step(key, delta) => match model.fields.get(&key).map(|field| field.value.clone()) {
                Some(model::Value::Number(current)) => model.set_value(key, model::Value::Number(current + delta)).map(|_| ()),
                _ => Err("This numeric field is no longer available".into()),
            },
            Command::Template(group) => {
                model.load_template(group);
                Ok(())
            }

            Command::Apply(group) => model.apply_group(group).map(|_| ()),
            Command::Revert(group) => {
                model.revert_group(group);
                Ok(())
            }

            Command::SelectPoint(id) => model.select_point(id),
            Command::PointFilter(filter) => {
                model.point_filter = filter;
                model.data_changed();
                Ok(())
            }

            Command::PointSearch(query) => {
                model.point_search = query;
                model.data_changed();
                Ok(())
            }

            Command::AddPoint(duplicate) => model.add_point(duplicate).map(|_| ()),
            Command::RemovePoint => match model.selected_point {
                Some(id) => model.remove_point(id),
                None => Err("Select a point to remove".into()),
            },
            Command::ApplyPoints => model.apply_points().map(|_| ()),
            Command::InspectorValue(subject, property, value) => model.edit_inspector_value(subject, property, value),
            Command::NumericInput(key, origin, raw) => model.input_numeric(key, origin, raw),
            Command::NumericSubmit(key, origin, raw) => model.submit_numeric(key, origin, raw),
            Command::NumericCancel(key, origin) => model.cancel_numeric(key, origin),

            Command::RevertPoints => {
                model.revert_points();
                Ok(())
            }

            Command::SelectAsset(index) => {
                if index < model.assets.len() {
                    model.selected_asset = index;
                    model.changed();
                    Ok(())
                } else {
                    Err("The asset is no longer available".into())
                }
            }

            Command::AssetSearch(query) => {
                model.asset_search = query;
                model.changed();
                Ok(())
            }

            Command::Acknowledge => {
                if model.asset_alarm().is_some() {
                    model.acknowledge();
                }

                Ok(())
            }

            Command::AcknowledgeAll => {
                model.acknowledge_all();
                Ok(())
            }

            Command::Shelve => {
                model.shelved_until = Some(model.telemetry.samples.back().expect("sample clock").seconds + 3600.0);
                model.log("Notifications", "Shelved local alarm notifications for one sample hour; conditions remain visible");
                Ok(())
            }

            Command::Inhibit => {
                model.inhibited = !model.inhibited;
                let message = if model.inhibited {
                    "Local output simulation inhibited"
                } else {
                    "Local output simulation enabled"
                };
                model.log("Simulation", message);
                Ok(())
            }

            Command::Pause => {
                model.telemetry.paused = !model.telemetry.paused;
                model.changed();
                Ok(())
            }

            Command::Window(seconds) => {
                if [300.0, 1800.0, 7200.0].contains(&seconds) {
                    model.telemetry.window_seconds = seconds;
                    model.changed();
                    Ok(())
                } else {
                    Err("Unsupported sample time window".into())
                }
            }

            Command::ShowTrends => {
                if let Some(tree) = cx.tree.as_deref() {
                    self.ui.panes.remember(tree);
                }
                model.register(model::FieldKey("workbench.tab"), model::Group::Session, model::Value::Choice(0), model::Rule::Choice(4));
                model
                    .set_value(model::FieldKey("workbench.tab"), model::Value::Choice(2))
                    .expect("declared workbench choice");
                model.page = Page::Anatomy;
                model.changed();
                self.navigation = true;
                self.clock = None;
                Ok(())
            }

            Command::DateWindow(value) => match value.validate() {
                Ok(()) if matches!(value, halcyon::model::date_time::DateTimeSelection::DateTimeRange { .. }) => {
                    model.date_window = value;
                    model.changed();
                    Ok(())
                }

                _ => Err("Choose a valid, ordered date/time window".into()),
            },
            Command::Dwell(value) => match halcyon::model::date_time::DateTimeSelection::Time(value).validate() {
                Ok(()) => {
                    model.dwell = value;
                    model.changed();
                    Ok(())
                }

                Err(error) => Err(error.to_string()),
            },
            Command::PressureRange(low, high) => model.pressure_range(low, high),
            Command::TestGateway => {
                model.test_gateway();
                Ok(())
            }

            Command::UndoDraft => model.undo_draft(),
            Command::Sequence => {
                if model.inhibited {
                    model.error = Some("Release the local inhibit before starting the sample sequence".into());
                    model.changed();
                    return;
                }

                model.sequence_running = !model.sequence_running;
                let message = if model.sequence_running {
                    "Local sample sequence started"
                } else {
                    "Local sample sequence stopped"
                };
                model.log("Sequence", message);
                Ok(())
            }

            Command::Notice(message) => {
                model.log("Control Room", message);
                Ok(())
            }

            _ => Err("This command belongs to an active dialog".into()),
        };
        if let Err(error) = result {
            model.error = Some(error);
            model.changed();
        } else if model.error.take().is_some() {
            model.changed();
        }
    }

    fn project(&mut self, cx: &mut ScreenContext<'_>) -> LocalCommandProjection {
        let Some(tree) = cx.tree.as_deref_mut() else {
            return LocalCommandProjection::Refused;
        };
        let snapshot = {
            let model = self.model.lock().expect("application model");
            if self.snapshot.as_ref().is_none_or(|snapshot| snapshot.revision != model.revision) {
                self.snapshot = Some(Rc::new(model.clone()));
            }
            self.snapshot.as_ref().expect("current immutable projection").clone()
        };
        // Only the visible live sheet owns a producer; projection retains its
        // mounted controls independently of whether that producer is running.
        if snapshot.telemetry_visible() && !snapshot.telemetry.paused {
            if self.clock.is_none() {
                self.clock = cx.app.ui_waker().map(clock::Clock::new);
            }
        } else {
            self.clock = None;
        }

        if snapshot.revision != self.revision {
            self.ui.project(tree, &snapshot);
            self.revision = snapshot.revision;
        }

        self.ui.project_theme(tree, &cx.app.theme, &snapshot);
        if let Some(items) = self.theme_menu.prepare(theme_menu::ThemeChoice::selected(cx.app)) {
            tree.update_widget(&self.theme_trigger, |menu, effects| {
                menu.set_actions(items);
                effects.invalidate_paint();
            })
            .expect("current closed theme offer");
        }

        let theme = &cx.app.theme;
        let text = snapshot.error.clone().unwrap_or_else(|| {
            format!(
                "Control {:.0} px     Table row {:.0} px     Radius {:.0} px     Text {:.0} px, tabular figures",
                theme.geometry.text_field.height, theme.list_geom.row_height, theme.geometry.button.radius, theme.typography.font_size
            )
        });
        tree.set_label_text(&self.footer, text).expect("retained footer");
        let requests = self.ui.choice_requests(tree, &snapshot);
        let selections = self.ui.choice_selection_requests(tree, &snapshot);
        if !requests.is_empty() || !selections.is_empty() {
            let result = cx.with_composite_editors(|owner| -> Result<(), String> {
                for (handle, spec) in requests {
                    let reply = owner.sync_combo_box_handle(&handle, spec).map_err(|error| error.to_string())?;
                    if !reply.applied() {
                        return Err(format!("Choice synchronization refused: {:?}", reply.outcome));
                    }
                }

                for (handle, selected) in selections {
                    let reply = owner.sync_combo_box_selection_handle(&handle, selected).map_err(|error| error.to_string())?;
                    if !reply.applied() {
                        return Err(format!("Menu selection synchronization refused: {:?}", reply.outcome));
                    }
                }

                Ok(())
            });
            if !matches!(result, Ok(Ok(()))) {
                tracing::error!(?result, "Control Room Choice projection remains outstanding");
                return LocalCommandProjection::Refused;
            }
        }

        if let Some(tree) = cx.tree.as_deref_mut() {
            self.ui.observe_presentations(tree);
        }
        LocalCommandProjection::Complete
    }
}

struct ControlRoom {
    model:       Shared,
    commands:    LocalCommands<Command>,
    actions:     Option<Actions>,
    workspace:   Option<Workspace>,
    rebuild:     bool,
    screen_rate: screen_rate::ScreenRate,
    panes:       compose::panes::Preferences,
    #[cfg(target_arch = "wasm32")]
    browser:     Option<browser_host::Host>,
}

impl ControlRoom {
    fn new(page: Page) -> Self {
        Self {
            model:                                  Model::shared(page),
            commands:                               commands::inbox(),
            actions:                                None,
            workspace:                              None,
            rebuild:                                false,
            screen_rate:                            screen_rate::ScreenRate::new(),
            panes:                                  Default::default(),
            #[cfg(target_arch = "wasm32")]
            browser:                                None,
        }
    }
}

impl Screen for ControlRoom {
    fn action_definitions(&self) -> &[halcyon::runtime::actions::ActionDefinition] {
        navigation::DEFINITIONS
    }

    fn evaluate_action(
        &self,
        request: &halcyon::runtime::actions::ActionRequest,
        subject: Option<&halcyon::runtime::actions::ActionSubject>,
    ) -> halcyon::runtime::actions::ActionClaim {
        navigation::claim(request, subject)
    }

    fn execute_action(
        &mut self,
        cx: &mut ScreenContext<'_>,
        request: &halcyon::runtime::actions::ActionRequest,
        subject: &halcyon::runtime::actions::ActionSubject,
    ) -> halcyon::runtime::actions::ActionOutcome {
        use halcyon::runtime::actions::{ActionClaim, ActionOutcome, ActionRefusal};
        if !matches!(navigation::claim(request, Some(subject)), ActionClaim::Present { .. }) {
            return ActionOutcome::Rejected(ActionRefusal::InvalidRequest);
        }

        let Some(page) = navigation::page(request) else {
            return ActionOutcome::Rejected(ActionRefusal::Absent);
        };
        let Some(workspace) = self.workspace.as_mut() else {
            return ActionOutcome::Rejected(ActionRefusal::BlockedContext);
        };
        workspace.dispatch(Command::Page(page), cx);
        workspace.project(cx);
        self.rebuild |= workspace.navigation;
        ActionOutcome::Handled
    }

    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        navigation::install(cx.app);
        self.commands = commands::inbox();
        let root = cx.mount(widget(heading::workspace_column()).capture()).expect("Control Room root");
        let emitter = cx.bind_local_commands_to(&mut self.commands, &root).expect("Control Room local scope");
        let actions: Actions = Rc::new(move |command| emitter.emit(command));
        self.workspace = Some(Workspace::mount(cx, self.model.clone(), &actions, &root, self.screen_rate.caption(), self.panes.clone()));
        #[cfg(target_arch = "wasm32")]
        if let Some(browser) = &mut self.browser {
            browser.bind_palette(&actions);
            let page = self.model.lock().expect("initial browser sheet").page;
            browser.publish_page(page);
        }
        self.actions = Some(actions);

        #[cfg(target_arch = "wasm32")]
        if let Some(browser) = &self.browser {
            browser.arm_presentation();
        }
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(workspace) = self.workspace.as_mut() else { return };
        let actions = self.actions.as_ref().expect("mounted local scope");
        if let Some(elapsed) = workspace.clock.as_mut().and_then(clock::Clock::take) {
            workspace.model.lock().expect("application model").tick(elapsed);
        }

        if let Some(page) = navigation::take_tab_page(&workspace.sheet_tabs) {
            actions(Command::Page(page));
        }

        if let Some(page) = workspace.sheet_menu.take_page(workspace.model.lock().expect("current sheet context").page) {
            actions(Command::Page(page));
        }

        if let Some(choice) = workspace.theme_menu.take_choice() {
            actions(Command::Theme(choice));
        }

        for command in workspace.ui.take_menu_commands().into_iter().chain(workspace.ui.take_tab_commands()) {
            actions(command);
        }

        let report = self.commands.settle(cx, |work, cx| {
            if let LocalCommandWork::Command(command) = work {
                workspace.dispatch(command, cx);
            }

            workspace.project(cx)
        });
        if let Err(error) = report {
            tracing::error!("Control Room local settlement refused: {error}");
        }

        workspace.project(cx);
        self.rebuild |= workspace.navigation;
        #[cfg(target_arch = "wasm32")]
        if let Some(browser) = &mut self.browser {
            browser.publish_palette(cx.app.theme.is_dark());
            let page = workspace.model.lock().expect("settled browser sheet").page;
            browser.publish_page(page);
        }
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn update(&mut self, tree: &mut halcyon::core::widget_tree::WidgetTree) {
        #[cfg(target_arch = "wasm32")]
        if let Some(browser) = &self.browser {
            browser.observe_presentation();
        }

        let rate_changed = self.screen_rate.record_update();
        if let Some(workspace) = self.workspace.as_mut() {
            if rate_changed {
                tree.set_label_text(&workspace.rate_label, self.screen_rate.caption())
                    .expect("retained screen update rate");
            }
            // Presentation retirement also settles on animation-only frames;
            // no model revision, command, timer or remount is required.
            workspace.ui.observe_presentations(tree);
        }
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}

fn config() -> AppConfig {
    AppConfig::new("Halcyon Control Room").with_size(1920.0, 1080.0)
}

fn parse_page(args: impl IntoIterator<Item = String>) -> Result<Page, String> {
    let mut args = args.into_iter();
    let mut page = Page::Console;
    while let Some(argument) = args.next() {
        if argument != "--page" {
            return Err("Usage: control_room [--page 1|2|3|4|5]".into());
        }

        page = args
            .next()
            .and_then(|value| value.parse().ok())
            .and_then(Page::from_number)
            .ok_or("--page requires a number from 1 through 5")?;
    }

    Ok(page)
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let page = match parse_page(std::env::args().skip(1)) {
        Ok(page) => page,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    halcyon::core::app::App::new(config()).run(ControlRoom::new(page));
}

#[cfg(test)]
mod tests;
