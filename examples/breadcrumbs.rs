//! One NavigationHost with distinct history, structural Up and explicit locations.

use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{build, flex, scroll_area, widget},
        event::{BindingKey, KeyCode},
        layout::{Alignment, EdgeInsets, FlexParams},
        widget_tree::{WidgetHandle, WidgetTree},
    },
    model::{
        breadcrumbs::{BreadcrumbsSink, breadcrumbs_sink},
        dropdown_menu::dropdown_menu_handle,
        menu_item::MenuItem,
        navigation_host::{NavigationControlProjection, NavigationEntry, NavigationHost, NavigationIntent, NavigationNodeId, NavigationOutcome},
    },
    prelude::{LocalCommandEmitter, LocalCommandProjection, LocalCommandWork, LocalCommands},
    runtime::{
        actions::{
            ActionAvailability, ActionClaim, ActionDefinition, ActionFacts, ActionId, ActionKey, ActionOutcome, ActionRefusal, ActionRequest, ActionSubject,
        },
        binding_registry::{Binding, BindingLayer, BindingPriority, InputPattern},
    },
    widgets::{
        breadcrumbs::{Breadcrumbs, CrumbId},
        button::Button,
        flex::{Flex, SurfaceEdge, SurfaceRole, SurfaceTreatment},
        label::{Label, LabelColorRole},
        text_block::TextBlock,
    },
};

#[derive(Clone, Copy)]
enum Command {
    Back,
    Forward,
    Up,
    Crumb(CrumbId),
    Deeper,
    Reference,
    LongPath,
    AlarmLog,
    Compressor,
    Palette,
}

struct Location {
    crumb:   CrumbId,
    entry:   NavigationEntry,
    label:   &'static str,
    enabled: bool,
}

struct Locations(Vec<Location>);

impl Locations {
    fn new() -> Self {
        Self(
            [
                (0, "Plant", true),
                (10, "Alarm log", true),
                (11, "Area", true),
                (12, "K-2102", true),
                (1, "Home", true),
                (2, "Library", true),
                (3, "Archived", false),
                (4, "Laptops", true),
                (20, "Specifications", true),
                (21, "Connectivity", true),
                (22, "Network settings", true),
            ]
            .into_iter()
            .map(|(id, label, enabled)| Location {
                crumb: CrumbId(id),
                entry: NavigationEntry::new(NavigationNodeId(id))
                    .with_parameter("view", label)
                    .with_restoration_key(format!("location-{id}")),
                label,
                enabled,
            })
            .collect(),
        )
    }

    fn location(&self, id: u32) -> &Location {
        self.0.iter().find(|location| location.crumb.0 == id).expect("authored location")
    }

    fn path(&self, ids: &[u32]) -> Vec<NavigationEntry> {
        ids.iter().map(|id| self.location(*id).entry.clone()).collect()
    }

    fn from_entry(&self, entry: &NavigationEntry) -> Option<&Location> {
        self.0.iter().find(|location| location.entry == *entry)
    }

    fn prefix(&self, projection: &NavigationControlProjection, id: CrumbId) -> Option<NavigationIntent> {
        let location = self.0.iter().find(|location| location.crumb == id && location.enabled)?;
        let index = projection.path.iter().position(|entry| *entry == location.entry)?;
        Some(NavigationIntent::NavigatePath(projection.path[..=index].to_vec()))
    }

    fn deeper(&self, current: &NavigationEntry) -> Option<NavigationEntry> {
        let id = self.from_entry(current)?.crumb.0;
        let next = match id {
            0 => 1,
            1 => 2,
            2 => 3,
            3 => 4,
            4 => 20,
            20 => 21,
            21 => 22,
            _ => return None,
        };
        Some(self.location(next).entry.clone())
    }

    fn intent(&self, host: &NavigationHost, command: Command) -> Option<NavigationIntent> {
        Some(match command {
            Command::Back => NavigationIntent::HistoryBack,
            Command::Forward => NavigationIntent::HistoryForward,
            Command::Up => NavigationIntent::NavigateUp,
            Command::Crumb(id) => self.prefix(&host.control_projection(), id)?,
            Command::Deeper => NavigationIntent::NavigateTo(self.deeper(&host.control_projection().current)?),
            Command::Reference => NavigationIntent::NavigatePath(self.path(&[0, 1, 2, 3, 4])),
            Command::LongPath => NavigationIntent::NavigatePath(self.path(&[0, 1, 2, 3, 4, 20, 21, 22])),
            Command::AlarmLog => NavigationIntent::NavigatePath(self.path(&[0, 10])),
            Command::Compressor => NavigationIntent::NavigatePath(self.path(&[0, 11, 12])),
            Command::Palette => return None,
        })
    }
}

struct View {
    crumbs:  WidgetHandle<Breadcrumbs>,
    back:    WidgetHandle<Button>,
    forward: WidgetHandle<Button>,
    up:      WidgetHandle<Button>,
    deeper:  WidgetHandle<Button>,
    current: WidgetHandle<Label>,
    outcome: WidgetHandle<Label>,
}

impl View {
    fn mount(
        cx: &mut ScreenFrameContext<'_>,
        locations: &Locations,
        projection: &NavigationControlProjection,
        commands: LocalCommandEmitter<Command>,
        sink: BreadcrumbsSink,
    ) -> Self {
        let crumbs = projected_crumbs(locations, projection, sink);
        let ((back, forward, up, crumbs, ()), (current, deeper, outcome)) = cx.mount(flex(
            Flex::column().with_align_items(Alignment::Stretch),
            (
                flex(
                    Flex::row().with_spacing(6.0).with_align_items(Alignment::Center)
                        .with_padding(EdgeInsets { left: 12.0, right: 12.0, top: 0.0, bottom: 0.0 })
                        .with_surface(SurfaceTreatment::new(SurfaceRole::OuterChrome).with_seam(SurfaceEdge::Bottom)),
                    (
                        widget(Button::with_text("Back").with_enabled(projection.can_history_back).on_click(commands.callback(Command::Back))).capture(),
                        widget(Button::with_text("Forward").with_enabled(projection.can_history_forward).on_click(commands.callback(Command::Forward))).capture(),
                        widget(Button::with_text("Up").with_enabled(projection.can_navigate_up).on_click(commands.callback(Command::Up))).capture(),
                        widget(crumbs).with_flex(FlexParams::new(1.0, 1.0, 1.0)).capture(),
                        widget(Button::with_text("Light / Dark").on_click(commands.callback(Command::Palette))),
                    ),
                ).with_flex(FlexParams::fixed(40.0)),
                scroll_area(flex(
                    Flex::column().with_spacing(12.0).with_padding(EdgeInsets::all(12.0)).with_align_items(Alignment::Stretch),
                    build(|body| {
                        let current = body.mount(widget(Label::new(locations.from_entry(&projection.current).expect("authored current entry").label).with_panel_heading()).capture())?;
                        body.mount(widget(TextBlock::new("Breadcrumbs show the current declared location. Back and Forward follow history. Up opens the preceding location.")))?;
                        body.mount(flex(Flex::row().with_spacing(8.0).with_wrap(), (
                            widget(Button::with_text("Alarm log").on_click(commands.callback(Command::AlarmLog))),
                            widget(Button::with_text("Open K-2102").on_click(commands.callback(Command::Compressor))),
                            widget(Button::with_text("Home / Library sample").on_click(commands.callback(Command::Reference))),
                            widget(Button::with_text("Long path").on_click(commands.callback(Command::LongPath))),
                        )))?;
                        let deeper = body.mount(widget(Button::with_text("Next level · N").with_enabled(locations.deeper(&projection.current).is_some()).on_click(commands.callback(Command::Deeper))).capture())?;
                        body.mount(widget(Label::new("B opens the parent level.").with_color_role(LabelColorRole::Secondary)))?;
                        body.mount(widget(TextBlock::new("Home / Library retains the disabled Archived crumb and Laptops. The current crumb's optional menu lists supplied preceding locations. A separate ellipsis exposes hidden levels when the window narrows.")))?;
                        let outcome = body.mount(widget(Label::new("Current location is committed.").with_color_role(LabelColorRole::Secondary)).capture())?;
                        Ok((current, deeper, outcome))
                    }),
                )).with_flex(FlexParams::new(1.0, 1.0, 1.0)),
            ),
        )).expect("ordinary location example");

        Self {
            crumbs,
            back,
            forward,
            up,
            deeper,
            current,
            outcome,
        }
    }

    fn project(&self, tree: &mut WidgetTree, locations: &Locations, projection: &NavigationControlProjection) -> Result<(), String> {
        let current = locations.from_entry(&projection.current).expect("committed authored destination");
        tree.update_widget(&self.crumbs, |crumbs, effects| {
            configure_path(crumbs, locations, projection);
            effects.invalidate_layout();
        })
        .map_err(|error| error.to_string())?;
        tree.set_label_text(&self.current, current.label).map_err(|error| error.to_string())?;
        for (handle, enabled) in [
            (&self.back, projection.can_history_back),
            (&self.forward, projection.can_history_forward),
            (&self.up, projection.can_navigate_up),
            (&self.deeper, locations.deeper(&projection.current).is_some()),
        ] {
            tree.request_widget_enabled_handle(handle, enabled).map_err(|error| error.to_string())?;
        }
        Ok(())
    }
}

fn configure_current_menu(crumbs: &mut Breadcrumbs, locations: &[&Location]) {
    let (controller, sink) = dropdown_menu_handle();
    let items = locations[..locations.len().saturating_sub(1)]
        .iter()
        .map(|location| MenuItem::ActionRow {
            id:       location.crumb.0,
            label:    location.label.into(),
            icon:     None,
            shortcut: None,
            disabled: !location.enabled,
            submenu:  None,
        })
        .collect();
    crumbs.enable_dropdown(controller, sink, items);
}

fn projected_crumbs(locations: &Locations, projection: &NavigationControlProjection, sink: BreadcrumbsSink) -> Breadcrumbs {
    let mut crumbs = Breadcrumbs::new(sink);
    configure_path(&mut crumbs, locations, projection);
    crumbs
}

fn configure_path(crumbs: &mut Breadcrumbs, locations: &Locations, projection: &NavigationControlProjection) {
    let offered = projection
        .path
        .iter()
        .map(|entry| locations.from_entry(entry).expect("authored entry"))
        .collect::<Vec<_>>();
    crumbs.set_crumbs(
        &offered
            .iter()
            .map(|location| (location.crumb, location.label, location.enabled))
            .collect::<Vec<_>>(),
    );
    crumbs.set_current_crumb(Some(locations.from_entry(&projection.current).unwrap().crumb));
    configure_current_menu(crumbs, &offered);
}

const NEXT: ActionKey<()> = ActionKey::unit(ActionId(22001));
const UP: ActionKey<()> = ActionKey::unit(ActionId(22002));
const ACTIONS: &[ActionDefinition] = &[
    NEXT.definition("breadcrumbs.next", "Next level", "Open the next declared sample level", "Navigation"),
    UP.definition("breadcrumbs.up", "Up", "Open the preceding declared level", "Navigation"),
];

#[cfg(any(target_os = "windows", target_os = "linux", test))]
fn up_binding() -> Binding {
    Binding {
        pattern:   InputPattern {
            key:   BindingKey::Logical(KeyCode::Up),
            ctrl:  false,
            alt:   true,
            shift: false,
            meta:  false,
        },
        action_id: UP.id(),
        layer:     BindingLayer::App,
        priority:  BindingPriority::Normal,
        tag:       Some("breadcrumbs.sample"),
    }
}

struct BreadcrumbsExample {
    locations: Locations,
    host:      NavigationHost,
    sink:      BreadcrumbsSink,
    commands:  LocalCommands<Command>,
    emitter:   Option<LocalCommandEmitter<Command>>,
    view:      Option<View>,
}

impl BreadcrumbsExample {
    fn new() -> Self {
        let locations = Locations::new();
        let host = NavigationHost::new(locations.location(0).entry.clone());
        assert!(matches!(host.execute(NavigationIntent::NavigatePath(locations.path(&[0, 10])), None, None), Ok(NavigationOutcome::Committed { .. })));
        Self {
            locations,
            host,
            sink: breadcrumbs_sink(),
            commands: LocalCommands::new(),
            emitter: None,
            view: None,
        }
    }

    fn action(&self, request: &ActionRequest) -> Option<Command> {
        if NEXT.arguments(request).is_some() {
            Some(Command::Deeper)
        } else if UP.arguments(request).is_some() {
            Some(Command::Up)
        } else {
            None
        }
    }
}

impl Screen for BreadcrumbsExample {
    fn action_definitions(&self) -> &[ActionDefinition] {
        ACTIONS
    }

    fn evaluate_action(&self, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
        // Separate this owner's malformed requests from another provider's action.
        let Some(command) = self.action(request) else {
            return if request.id() == NEXT.id() || request.id() == UP.id() {
                ActionClaim::Rejected(ActionRefusal::InvalidRequest)
            } else {
                ActionClaim::Absent
            };
        };

        // An explicit subject must identify the action claimed above.
        if subject.is_some_and(|subject| subject.value::<ActionId>() != Some(&request.id())) {
            return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
        }

        let available = match command {
            Command::Up => self.host.control_projection().can_navigate_up,
            Command::Deeper => self.locations.deeper(&self.host.control_projection().current).is_some(),
            _ => unreachable!("only managed sample commands are parsed"),
        };

        if !available && matches!(command, Command::Deeper) {
            return ActionClaim::Absent;
        }

        let facts = if available { ActionFacts::enabled() } else { ActionFacts::disabled(None) };

        ActionClaim::present(ActionSubject::new(request.id()), facts)
    }

    fn execute_action(&mut self, _: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
        let facts = match self.evaluate_action(request, Some(subject)) {
            ActionClaim::Present { facts, .. } => facts,
            ActionClaim::Absent => return ActionOutcome::Rejected(ActionRefusal::Absent),
            ActionClaim::Rejected(reason) => return ActionOutcome::Rejected(reason),
        };

        match facts.availability {
            ActionAvailability::Enabled => {}
            ActionAvailability::Disabled(reason) => return ActionOutcome::Rejected(ActionRefusal::Disabled(reason)),
            ActionAvailability::Hidden => return ActionOutcome::Rejected(ActionRefusal::Hidden),
        }

        let Some(emitter) = &self.emitter else {
            return ActionOutcome::Rejected(ActionRefusal::BlockedContext);
        };

        emitter.emit(if request.id() == UP.id() { Command::Up } else { Command::Deeper });

        ActionOutcome::Handled
    }

    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        cx.app.registry.binding_registry.remove_by_tag("breadcrumbs.sample");
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        cx.app.registry.binding_registry.add(up_binding());
        for (key, action) in [('n', NEXT), ('b', UP)] {
            for (key, shift) in [(key, false), (key.to_ascii_uppercase(), true)] {
                cx.app.registry.binding_registry.add(Binding {
                    pattern:   InputPattern {
                        key: BindingKey::Logical(KeyCode::Character(key)),
                        ctrl: false,
                        shift,
                        alt: false,
                        meta: false,
                    },
                    action_id: action.id(),
                    layer:     BindingLayer::App,
                    priority:  BindingPriority::Normal,
                    tag:       Some("breadcrumbs.sample"),
                });
            }
        }
        let emitter = cx.bind_local_commands(&mut self.commands).expect("location commands");
        self.view = Some(View::mount(cx, &self.locations, &self.host.control_projection(), emitter.clone(), self.sink.clone()));
        self.emitter = Some(emitter);
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(view) = &self.view else { return };

        if let Some(id) = self.sink.take()
            && let Some(emitter) = &self.emitter
        {
            emitter.emit(Command::Crumb(id));
        }

        let host = &self.host;
        let locations = &self.locations;
        let commands = &mut self.commands;
        let mut navigation_committed = false;
        let report = commands.settle(cx, |work, cx| {
            let (project, message) = match work {
                LocalCommandWork::ProjectOnly => (true, "Current location is committed."),
                LocalCommandWork::Command(Command::Palette) => {
                    cx.toggle_theme();
                    return LocalCommandProjection::Complete;
                }
                LocalCommandWork::Command(command) => {
                    let Some(intent) = locations.intent(host, command) else {
                        return LocalCommandProjection::Complete;
                    };

                    match host.execute(intent, None, None) {
                        Ok(NavigationOutcome::Committed { redirected }) => {
                            navigation_committed = true;
                            (true, if redirected { "Opened the available location." } else { "Location updated." })
                        }
                        Ok(NavigationOutcome::Denied) => (false, "This navigation was not allowed."),
                        Ok(NavigationOutcome::Unavailable) => (false, "That location is unavailable."),
                        Ok(NavigationOutcome::NoOp) => (false, "Already at this location."),
                        Err(_) => (false, "The location could not be opened. Try again."),
                    }
                }
            };

            let Some(tree) = cx.tree.as_deref_mut() else {
                return LocalCommandProjection::Refused;
            };

            let result = if project { view.project(tree, locations, &host.control_projection()) } else { Ok(()) }
                .and_then(|_| tree.set_label_text(&view.outcome, message).map(|_| ()).map_err(|error| error.to_string()));

            match result {
                Ok(()) => LocalCommandProjection::Complete,
                Err(error) => {
                    tracing::error!(?error, "Location projection refused");
                    LocalCommandProjection::Refused
                }
            }
        });

        if navigation_committed {
            cx.invalidate_actions();
        }

        if let Err(error) = report {
            tracing::error!(?error, "Location command refused");
        }
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

fn main() {
    tracing_subscriber::fmt().with_max_level(tracing::Level::INFO).init();
    App::new(AppConfig::new("Location and history").with_size(920.0, 420.0)).run(BreadcrumbsExample::new());
}

#[cfg(test)]
#[path = "breadcrumbs/tests.rs"]
mod tests;
