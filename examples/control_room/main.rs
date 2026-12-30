//! Control Room: an independent five-sheet native and browser application.
//! See README.md for navigation, local sample semantics and qualification.

mod charts;
mod clock;
mod commands;
mod data;
mod fold;
mod heading;
mod icons;
mod inspector;
mod layout;
mod master;
mod modal;
mod model;
mod navigation;
mod numeric;
mod point_form;
mod presentation;
mod sheets;
mod signals;
mod specimens;
mod tables;
mod ui;

use commands::{Actions, Command};
use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{button, mount, scroll_area, widget},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetHandle},
    },
    prelude::{LocalCommandProjection, LocalCommandWork, LocalCommands},
    utils::id::WidgetInternalId,
    widgets::{
        button::Button,
        label::{Label, LabelColorRole},
    },
};
use model::{Model, Page, Shared};
use std::rc::Rc;

#[cfg(test)]
use halcyon::widgets::flex::Flex;

struct Header {
    id: WidgetInternalId,
}

impl WidgetDowncast for Header {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Header {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        assert_eq!(children.len(), 3);
        let size = constraints.constrain(Size::new(constraints.max_width, 40.0));
        let palette = 330.0_f32.min(size.width * 0.43);
        let title_limit = (size.width - palette - 24.0).max(0.0);
        let natural_title = cx.layout_child(children[0], Constraints::new(0.0, f32::INFINITY, 0.0, 40.0));
        let title = natural_title.width.min(title_limit);
        let title_x = 16.0 - heading::TRIGGER_INSET_X;
        let descriptor_x = title_x + title + heading::DESCRIPTOR_GAP - heading::TRIGGER_INSET_X;
        for (&child, rect) in children.iter().zip([
            RectF::new(title_x, 0.0, title, 40.0),
            RectF::new(descriptor_x, 0.0, (size.width - palette - 16.0 - descriptor_x).max(0.0), 40.0),
            RectF::new(size.width - palette - 9.0, 0.0, palette, 40.0),
        ]) {
            let mut allocation = rect;
            if child == children[1] {
                let measured = cx.layout_child(child, Constraints::new(rect.width, rect.width, 0.0, 40.0));
                allocation.y = (40.0 - measured.height).max(0.0) * 0.5;
                allocation.height = measured.height;
                if cx.tree.get_content_size(child).is_some_and(|natural| natural.width > rect.width) {
                    allocation.width = 0.0;
                    allocation.height = 0.0;
                }
            } else if child == children[0] {
                allocation.height = 40.0;
                allocation.y = 0.0;
                cx.layout_child(child, Constraints::tight(Size::new(rect.width, allocation.height)));
            } else {
                cx.layout_child(child, Constraints::tight(Size::new(rect.width, rect.height)));
            }

            cx.set_child_rect(child, allocation);
        }

        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        cx.scene.push_rect(rect, cx.theme.colors.surfaces.chrome, 0, None);
        cx.scene
            .push_rect(RectF::new(rect.x, rect.bottom() - 1.0, rect.width, 1.0), cx.theme.colors.borders.subtle, 1, None);
    }

    fn debug_type_name(&self) -> &'static str {
        "ControlRoomTitleStrip"
    }
}

struct Workspace {
    model:           Shared,
    ui:              ui::Ui,
    sheet_menu:      navigation::SheetMenu,
    palette_caption: WidgetHandle<heading::PaletteCaption>,
    footer:          WidgetHandle<Label>,
    clock:           Option<clock::Clock>,
    revision:        u64,
    navigation:      bool,
    snapshot:        Option<Rc<Model>>,
}

impl Workspace {
    fn mount(cx: &mut ScreenFrameContext<'_>, model: Shared, actions: &Actions, root: &WidgetHandle<layout::Shell>) -> Self {
        let parent = cx.tree.resolve_widget(root).expect("new application root");
        let header = mount(cx.tree, parent, widget(Header { id: WidgetInternalId::new() }).capture()).expect("title strip");
        let header_node = cx.tree.resolve_widget(&header).expect("title identity");
        let page = model.lock().expect("application model").page;
        let page_tip = mount(cx.tree, header_node, widget(halcyon::widgets::tooltip_host::TooltipHost::new("Choose sheet · Ctrl+Shift+1–5")).capture())
            .expect("sheet chooser tooltip");
        let page_parent = cx.tree.resolve_widget(&page_tip).expect("chooser tooltip identity");
        let caption =
            mount(cx.tree, page_parent, button(widget(heading::Caption::new(page)).capture()).on_click(commands::click(actions, Command::ChooseSheet)))
                .expect("ordinary sheet chooser Button");
        let caption_node = cx.tree.resolve_widget(&caption).expect("sheet heading identity");
        let trigger = cx
            .tree
            .widget_handle::<Button>(cx.tree.parent(caption_node).expect("sheet heading Button"))
            .expect("sheet chooser type");
        cx.tree
            .update_widget(&trigger, |button, effects| {
                button.padding = Some(halcyon::core::layout::Padding::all(0.0));
                button.set_toolbar_chrome(halcyon::core::appearance::ToolbarButtonTone::Neutral, None);
                effects.invalidate_layout();
            })
            .expect("sheet chooser content allocation");
        let sheet_menu = navigation::SheetMenu::new(trigger);
        mount(cx.tree, header_node, widget(Label::new(page.descriptor()).with_color_role(LabelColorRole::Secondary).with_size(12.0)))
            .expect("sheet descriptor");
        let palette_tip = mount(
            cx.tree,
            header_node,
            widget(halcyon::widgets::tooltip_host::TooltipHost::new("Switch Light / Dark · keep the current sheet and drafts")).capture(),
        )
        .expect("palette tooltip");
        let palette_parent = cx.tree.resolve_widget(&palette_tip).expect("palette tooltip identity");
        let palette_caption =
            mount(cx.tree, palette_parent, button(widget(heading::PaletteCaption::new()).capture()).on_click(commands::click(actions, Command::Palette)))
                .expect("palette action");
        let caption_node = cx.tree.resolve_widget(&palette_caption).expect("palette caption");
        let palette_button = cx
            .tree
            .widget_handle::<Button>(cx.tree.parent(caption_node).expect("ordinary caption owner"))
            .expect("palette Button");
        cx.tree
            .update_widget(&palette_button, |button, effects| {
                button.set_toolbar_chrome(halcyon::core::appearance::ToolbarButtonTone::Neutral, None);
                button.padding = Some(halcyon::core::layout::Padding::all(0.0));
                effects.invalidate_layout();
            })
            .expect("quiet palette action");
        let content = mount(cx.tree, parent, scroll_area(widget(layout::Grid::board()).capture()).with_horizontal_scrollbar(true)).expect("board viewport");
        let ui = sheets::mount_board(cx.tree, content, &model, actions);
        let mut footer_grid = layout::GridBuilder::new(cx.tree, parent, 1920.0, 24.0, layout::Surface::Chrome);
        let footer = ui::muted(&mut footer_grid, ui::rect(16.0, 0.0, 1600.0, 24.0), "");
        ui::muted(&mut footer_grid, ui::rect(1800.0, 0.0, 104.0, 24.0), "Sample data");
        footer_grid.seam(0.0, 0.0, 1920.0, 1.0);
        footer_grid.finish();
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
            palette_caption,
            footer,
            clock,
            revision: 0,
            navigation: false,
            snapshot: None,
        }
    }

    fn dispatch(&mut self, command: Command, cx: &mut ScreenContext<'_>) {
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

            Command::NumericInputBoundary => return,
            Command::Palette => {
                cx.toggle_theme();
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
                if let Some(form) = self.ui.point_form.as_mut() {
                    form.toggle(column);
                    if let Some(menu) = &self.ui.column_menu {
                        let items = self
                            .ui
                            .columns
                            .iter()
                            .enumerate()
                            .map(|(index, (id, label))| halcyon::model::menu_item::MenuItem::ActionRow {
                                id:       index as u32 + 1,
                                label:    label.clone(),
                                icon:     form.visible(*id).then_some(halcyon::core::icon::IconId::CHECK),
                                shortcut: None,
                                disabled: false,
                                submenu:  None,
                            })
                            .collect();
                        tree.update_widget(menu, |menu, effects| {
                            menu.set_actions(items);
                            effects.invalidate_paint();
                        })
                        .expect("point form column choices");
                    }

                    let snapshot = self.model.lock().expect("point column projection").clone();
                    form.project(tree, &snapshot);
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
            Command::PointMode(id, index) => match model::MODES.get(index) {
                Some(mode) => model.edit_point(id, model::PointField::Mode, model::Edit::Choice((*mode).into())).map(|_| ()),
                None => Err("Choose an offered mode".into()),
            },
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
            Command::NumericLeave(key, origin, owner) => {
                if self.ui.normal_numeric_leave || cx.tree.as_deref().is_none_or(|tree| numeric::leave_preserves_draft(tree, &owner)) {
                    Ok(())
                } else {
                    model.cancel_numeric(key, origin)
                }
            }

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
        let dark = cx.app.theme.is_dark();
        tree.update_widget(&self.palette_caption, |caption, effects| {
            if caption.set_dark(dark) {
                effects.invalidate_layout();
            }
        })
        .expect("retained palette caption");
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
    model:     Shared,
    commands:  LocalCommands<Command>,
    actions:   Option<Actions>,
    workspace: Option<Workspace>,
    rebuild:   bool,
}

impl ControlRoom {
    fn new(page: Page) -> Self {
        Self {
            model:     Model::shared(page),
            commands:  commands::inbox(),
            actions:   None,
            workspace: None,
            rebuild:   false,
        }
    }
}

impl Screen for ControlRoom {
    fn handle_input(&mut self, event: &halcyon::core::event::FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        if let Some(workspace) = self.workspace.as_mut() {
            if matches!(
                event,
                halcyon::core::event::FusedInputEvent::KeyDown {
                    key_code: halcyon::core::event::KeyCode::Escape,
                    ..
                }
            ) {
                workspace.ui.normal_numeric_leave = false;
            } else if matches!(
                event,
                halcyon::core::event::FusedInputEvent::KeyDown { .. }
                    | halcyon::core::event::FusedInputEvent::PointerDown { .. }
                    | halcyon::core::event::FusedInputEvent::TouchDown { .. }
                    | halcyon::core::event::FusedInputEvent::FocusChanged { .. }
            ) && let Some(send) = &self.actions
            {
                workspace.ui.normal_numeric_leave = true;
                // Force the existing post-route cut even when this envelope does
                // not leave an editor. The cause cannot leak to a later Escape.
                send(Command::NumericInputBoundary);
            }
        }

        // Structural Escape is consumed by the framework before Screen input.
        // Pointer, Tab and window-focus blur retain their uncommitted text.
        // This observation consumes no input or focus/Capture authority.
        false
    }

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
        workspace.ui.normal_numeric_leave = false;
        self.rebuild |= workspace.navigation;
        ActionOutcome::Handled
    }

    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        navigation::install(cx.app);
        self.commands = commands::inbox();
        let root = cx.mount(widget(layout::Shell::new()).capture()).expect("Control Room root");
        let emitter = cx.bind_local_commands_to(&mut self.commands, &root).expect("Control Room local scope");
        let actions: Actions = Rc::new(move |command| emitter.emit(command));
        self.workspace = Some(Workspace::mount(cx, self.model.clone(), &actions, &root));
        self.actions = Some(actions);
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(workspace) = self.workspace.as_mut() else { return };
        let actions = self.actions.as_ref().expect("mounted local scope");
        if let Some(elapsed) = workspace.clock.as_mut().and_then(clock::Clock::take) {
            workspace.model.lock().expect("application model").tick(elapsed);
        }

        if let Some(page) = workspace.sheet_menu.take_page(workspace.model.lock().expect("current sheet context").page) {
            actions(Command::Page(page));
        }

        for command in workspace.ui.take_menu_commands() {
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
        workspace.ui.normal_numeric_leave = false;
        self.rebuild |= workspace.navigation;
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn update(&mut self, tree: &mut halcyon::core::widget_tree::WidgetTree) {
        if let Some(workspace) = self.workspace.as_mut() {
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
    App::new(config()).run(ControlRoom::new(page));
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn run_web(on_error: impl FnOnce(halcyon::renderer::wgpu_renderer::RendererInitError) + 'static) {
    let window = web_sys::window().expect("browser window");
    let width = window.inner_width().expect("browser host width").as_f64().expect("numeric host width") as f32;
    let height = window.inner_height().expect("browser host height").as_f64().expect("numeric host height") as f32;
    App::new(config().with_size(width, height)).run_with_gpu_init_error_handler(ControlRoom::new(Page::Console), on_error);
}

#[cfg(test)]
mod tests;
