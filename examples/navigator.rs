// Navigator Demo — bounded browsing over one million provider-owned identities.

#[cfg(any(target_os = "windows", target_os = "linux", test))]
use halcyon::{
    core::event::{BindingKey, KeyCode},
    runtime::binding_registry::{Binding, BindingLayer, BindingPriority, InputPattern},
};
use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{flex, widget},
        event::FusedInputEvent,
        layout::{Alignment, EdgeInsets, FlexParams},
        math::RectF,
        paint::{Color, LAYER_CONTENT, RoundedCorners, ShadowMode},
        widget::PaintContext,
        widget_tree::{WidgetHandle, WidgetTree},
    },
    model::navigation_host::{
        GuardDecision, NavigationControlProjection, NavigationEntry, NavigationGuard, NavigationHost, NavigationIntent, NavigationNodeId, NavigationOutcome,
        NavigationState,
    },
    prelude::{LocalCommandEmitter, LocalCommandProjection, LocalCommandWork, LocalCommands},
    runtime::actions::{
        ActionAvailability, ActionClaim, ActionDefinition, ActionFacts, ActionId, ActionKey, ActionOutcome, ActionRefusal, ActionRequest, ActionSubject,
    },
    widgets::{
        button::Button,
        flex::Flex,
        label::Label,
        navigator::{
            ItemPainter, Navigator, NavigatorConfig, NavigatorDataSource, NavigatorDataSourceHandle, NavigatorLocationProjection, NavigatorNavigation,
            NavigatorNavigationSink, NavigatorPolicy, NavigatorViewMode, navigator_navigation_sink,
        },
        scroll_area::ScrollArea,
        tabular_view::{
            ColumnId, RowId,
            data_adapter::{
                CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, OrderAccess, OrderRevision, OrderWindow, OrderWindowRequest,
                UniverseMode, ValueState,
            },
        },
    },
};
use std::{
    any::Any,
    cell::{OnceCell, RefCell},
    rc::Rc,
};

fn main() {
    tracing_subscriber::fmt().with_max_level(tracing::Level::INFO).init();
    App::new(AppConfig::new("Navigator Demo").with_size(900.0, 700.0)).run(NavigatorScreen::new());
}

fn location(id: u32) -> NavigationEntry {
    NavigationEntry::new(NavigationNodeId(id))
        .with_parameter("collection", if id == 1 { "all" } else { "study" })
        .with_restoration_key(format!("cards-{id}"))
}

#[derive(Clone)]
struct MockGridSource {
    start:           u64,
    count:           usize,
    name_col:        ColumnId,
    selection_order: OnceCell<Vec<RowId>>,
}

impl DataSource for MockGridSource {
    fn order_access(&self) -> OrderAccess {
        OrderAccess::Windowed
    }
    fn order_revision(&self) -> OrderRevision {
        OrderRevision(1)
    }
    fn extent(&self) -> Extent {
        Extent::Exact(self.count)
    }
    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot
    }

    fn order_window(&self, request: OrderWindowRequest) -> ValueState<OrderWindow> {
        if request.revision != self.order_revision() {
            return ValueState::Missing;
        }
        let start = request.start.min(self.count);
        let end = start.saturating_add(request.length).min(self.count);

        ValueState::Ready(OrderWindow {
            revision: request.revision,
            start,
            row_ids: (start..end).map(|index| RowId::from_raw(self.start + index as u64)).collect(),
        })
    }

    fn locate_row(&self, revision: OrderRevision, row: RowId) -> ValueState<Option<usize>> {
        if revision != self.order_revision() {
            return ValueState::Missing;
        }
        ValueState::Ready(
            row.raw()
                .checked_sub(self.start)
                .filter(|index| *index < self.count as u64)
                .map(|index| index as usize),
        )
    }

    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        if column != self.name_col || !matches!(self.locate_row(self.order_revision(), row), ValueState::Ready(Some(_))) {
            return ValueState::Missing;
        }
        let name = match row.raw() {
            1 => "Open collection".into(),
            2 => "Restricted".into(),
            _ => format!("Card {}", row.raw()),
        };
        ValueState::Ready(CellValue::String(name))
    }

    fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        Vec::new()
    }
}

impl NavigatorDataSource for MockGridSource {
    fn navigation_entry(&self, row: RowId) -> Option<NavigationEntry> {
        match row.raw() {
            1 if self.start == 1 => Some(location(2)),
            2 if self.start == 1 => Some(location(3)),
            _ => None,
        }
    }

    fn selection_order(&self) -> Option<&[RowId]> {
        // This fixed Snapshot enumerates its finite order only for explicit Select All.
        Some(
            self.selection_order
                .get_or_init(|| (0..self.count).map(|index| RowId::from_raw(self.start + index as u64)).collect())
                .as_slice(),
        )
    }
}

struct AvailableLocations;

impl NavigationGuard for AvailableLocations {
    fn evaluate(&self, _: &NavigationIntent, _: &NavigationIntent, _: &NavigationState, to: &NavigationState, _: Option<&dyn Any>) -> GuardDecision {
        if to.current() == &location(1) || to.current() == &location(2) {
            GuardDecision::Allow
        } else {
            GuardDecision::Deny
        }
    }
}

struct Sources {
    root:       NavigatorDataSourceHandle,
    collection: NavigatorDataSourceHandle,
}

impl Sources {
    fn resolve(&self, entry: &NavigationEntry) -> NavigatorDataSourceHandle {
        if entry == &location(1) {
            self.root.clone()
        } else {
            assert_eq!(entry, &location(2), "the guard admits only fully resolved sources");
            self.collection.clone()
        }
    }
}

struct MockPainter {
    name_col: ColumnId,
}

impl ItemPainter for MockPainter {
    fn paint_item(&self, cx: &mut PaintContext, rect: RectF, row_id: RowId, selected: bool, hovered: bool, focused: bool, data: &dyn DataSource) {
        let radius = 6.0;
        let corners = RoundedCorners::uniform(radius);

        // Hover — subtle drop shadow lift
        if hovered && !selected {
            cx.scene
                .push_shadow(rect, radius, ShadowMode::Drop, (0.0, 2.0), 0.0, 6.0, Color::from_srgb(0.0, 0.0, 0.0, 0.15), LAYER_CONTENT - 1, None);
        }

        // Background — very subtle tint on selection
        let base_bg = cx.theme.colors.surfaces.level1;
        let bg = if selected {
            let accent = cx.theme.colors.accents.primary;
            Color::from_srgb(base_bg.r * 0.98 + accent.r * 0.02, base_bg.g * 0.98 + accent.g * 0.02, base_bg.b * 0.98 + accent.b * 0.02, base_bg.a)
        } else {
            base_bg
        };
        cx.scene.push_rounded_rect(rect, bg, corners, LAYER_CONTENT, None);

        // Card border — accent when selected, focus ring, or subtle default
        let (border_color, border_width) = if selected {
            (cx.theme.colors.accents.primary, 1.5)
        } else if focused {
            (cx.theme.colors.borders.focus, 1.0)
        } else {
            (Color::from_srgb(0.3, 0.3, 0.4, 0.5), 1.0)
        };
        cx.scene
            .push_border_rounded_rect(rect, border_color, border_width, corners, LAYER_CONTENT + 1, None);

        // Text label
        let name = match data.read_cell(row_id, self.name_col) {
            ValueState::Ready(CellValue::String(s)) => s,
            _ => "Item".to_string(),
        };
        let run = cx.text_engine.shape(&name, 13.0);
        cx.text_engine
            .draw(&run, rect.x + 8.0, rect.y + 8.0, cx.theme.colors.typography.primary, LAYER_CONTENT + 2, cx.scene);

        // Colored placeholder content
        let color_rect = RectF::new(rect.x + 8.0, rect.y + 28.0, rect.width - 16.0, rect.height - 36.0);
        let hue = (row_id.raw() % 7) as f32 / 7.0;
        let color = Color::from_srgb(hue, 0.4, 0.6, 0.3);
        cx.scene
            .push_rounded_rect(color_rect, color, RoundedCorners::uniform(2.0), LAYER_CONTENT + 2, None);
    }
}

#[derive(Clone)]
enum Command {
    Navigate(NavigationIntent),
    Mode(NavigatorViewMode),
    Palette,
}

fn click(emitter: &LocalCommandEmitter<Command>, command: Command) -> impl FnMut() + 'static {
    let emitter = emitter.clone();
    move || emitter.emit(command.clone())
}

struct View {
    navigator: WidgetHandle<Navigator<MockGridSource>>,
    title:     WidgetHandle<Label>,
    feedback:  WidgetHandle<Label>,
    back:      WidgetHandle<Button>,
    forward:   WidgetHandle<Button>,
    up:        WidgetHandle<Button>,
}

impl View {
    fn project(&self, tree: &mut WidgetTree, projection: NavigationControlProjection, source: NavigatorDataSourceHandle) -> bool {
        let title = if projection.current == location(1) {
            "All cards · 1,000,000 items"
        } else {
            "Study collection · 128 items"
        };
        let availability = (projection.can_history_back, projection.can_history_forward, projection.can_navigate_up);
        if tree
            .update_widget(&self.navigator, |navigator, effects| {
                navigator.set_navigation_projection(NavigatorLocationProjection::new(projection, source));
                effects.invalidate_layout();
            })
            .is_err()
        {
            return false;
        }

        tree.set_label_text(&self.title, title).is_ok()
            && tree.request_widget_enabled_handle(&self.back, availability.0).is_ok()
            && tree.request_widget_enabled_handle(&self.forward, availability.1).is_ok()
            && tree.request_widget_enabled_handle(&self.up, availability.2).is_ok()
    }
}

struct NavigatorScreen {
    host:       NavigationHost,
    sources:    Sources,
    name_col:   ColumnId,
    navigation: NavigatorNavigationSink,
    commands:   LocalCommands<Command>,
    emitter:    Option<LocalCommandEmitter<Command>>,
    view:       Option<View>,
}

impl NavigatorScreen {
    fn new() -> Self {
        let name_col = ColumnId::new();
        let mut host = NavigationHost::new(location(1));
        host.set_guard(Box::new(AvailableLocations));
        Self {
            host,
            sources: Sources {
                root:       Rc::new(RefCell::new(MockGridSource {
                    start: 1,
                    count: 1_000_000,
                    name_col,
                    selection_order: OnceCell::new(),
                })),
                collection: Rc::new(RefCell::new(MockGridSource {
                    start: 1_000_001,
                    count: 128,
                    name_col,
                    selection_order: OnceCell::new(),
                })),
            },
            name_col,
            navigation: navigator_navigation_sink(),
            commands: LocalCommands::with_payload_cost(Default::default(), |command| match command {
                // Only location()'s fixed entries are emitted here. Reserve their owned
                // parameter/restoration storage; this example never queues a path vector.
                Command::Navigate(NavigationIntent::NavigateTo(_)) => Some(1_024),
                Command::Navigate(NavigationIntent::NavigatePath(_)) => None,
                _ => Some(0),
            }),
            emitter: None,
            view: None,
        }
    }
}

const UP: ActionKey<()> = ActionKey::unit(ActionId(31001));
const ACTIONS: &[ActionDefinition] = &[UP.definition("navigator.up", "Up", "Open the parent collection", "Navigation")];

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
        tag:       Some("navigator.sample"),
    }
}

impl Screen for NavigatorScreen {
    fn action_definitions(&self) -> &[ActionDefinition] {
        ACTIONS
    }

    fn evaluate_action(&self, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
        // Other providers retain ownership of their operations.
        if request.id() != UP.id() {
            return ActionClaim::Absent;
        }

        // This owner's Up request and explicit subject must both match.
        if UP.arguments(request).is_none() || subject.is_some_and(|subject| subject.value::<ActionId>() != Some(&UP.id())) {
            return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
        }

        let facts = if self.host.control_projection().can_navigate_up {
            ActionFacts::enabled()
        } else {
            ActionFacts::disabled(None)
        };

        ActionClaim::present(ActionSubject::new(UP.id()), facts)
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

        emitter.emit(Command::Navigate(NavigationIntent::NavigateUp));

        ActionOutcome::Handled
    }

    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        cx.app.registry.binding_registry.remove_by_tag("navigator.sample");
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        cx.app.registry.binding_registry.add(up_binding());

        let emitter = cx.bind_local_commands(&mut self.commands).expect("Navigator commands");
        let projection = self.host.control_projection();
        let binding =
            NavigatorNavigation::new(NavigatorLocationProjection::new(projection.clone(), self.sources.resolve(&projection.current)), self.navigation.clone());
        let navigator = Navigator::new(
            MockGridSource {
                start:           1,
                count:           1_000_000,
                name_col:        self.name_col,
                selection_order: OnceCell::new(),
            },
            Rc::new(MockPainter { name_col: self.name_col }),
        )
        .with_policy(NavigatorPolicy::file_browser())
        .with_config(NavigatorConfig::icon())
        .with_navigation(binding);
        let body = navigator.create_body();
        let ((back, forward, up, title, ()), navigator, feedback) = cx
            .mount(flex(
                Flex::column().with_align_items(Alignment::Stretch),
                (
                    flex(
                        Flex::row().with_spacing(8.0).with_align_items(Alignment::Center).with_padding(EdgeInsets {
                            left:   12.0,
                            right:  12.0,
                            top:    0.0,
                            bottom: 0.0,
                        }),
                        (
                            widget(
                                Button::with_text("Back")
                                    .with_enabled(projection.can_history_back)
                                    .on_click(click(&emitter, Command::Navigate(NavigationIntent::HistoryBack))),
                            )
                            .capture(),
                            widget(
                                Button::with_text("Forward")
                                    .with_enabled(projection.can_history_forward)
                                    .on_click(click(&emitter, Command::Navigate(NavigationIntent::HistoryForward))),
                            )
                            .capture(),
                            widget(
                                Button::with_text("Up")
                                    .with_enabled(projection.can_navigate_up)
                                    .on_click(click(&emitter, Command::Navigate(NavigationIntent::NavigateUp))),
                            )
                            .capture(),
                            widget(Label::new("All cards · 1,000,000 items"))
                                .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                                .capture(),
                            widget(Button::with_text("Light / Dark").on_click(click(&emitter, Command::Palette))),
                        ),
                    )
                    .with_flex(FlexParams::fixed(40.0)),
                    widget(navigator).with_flex(FlexParams::new(1.0, 1.0, 1.0)).capture(),
                    widget(Label::new("Open collection · Enter or double-click. 1–6 change the view. Restricted collection demonstrates guard denial."))
                        .with_flex(FlexParams::fixed(28.0))
                        .capture(),
                ),
            ))
            .expect("Navigator example");
        let parent = cx.tree.resolve_widget(&navigator).expect("mounted Navigator");
        let scroll = cx
            .tree
            .add_child(parent, Box::new(ScrollArea::new_unwired().with_content_owned_vertical_translation()), None, 0);
        let body = cx.tree.add_child(scroll, Box::new(body), None, 0);
        cx.tree
            .node_mut(scroll)
            .expect("mounted Navigator ScrollArea")
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .expect("Navigator ScrollArea type")
            .wire_content(body);
        self.view = Some(View {
            navigator,
            title,
            feedback,
            back,
            forward,
            up,
        });
        self.emitter = Some(emitter);
    }

    fn handle_input(&mut self, event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        let FusedInputEvent::TextInput { text, .. } = event else { return false };
        let mode = match text.as_str() {
            "1" => NavigatorViewMode::SmallIcon,
            "2" => NavigatorViewMode::Icon,
            "3" => NavigatorViewMode::LargeIcon,
            "4" => NavigatorViewMode::ExtraLargeIcon,
            "5" => NavigatorViewMode::Tile,
            "6" => NavigatorViewMode::Content,
            _ => return false,
        };
        if let Some(emitter) = &self.emitter {
            emitter.emit(Command::Mode(mode));
            return true;
        }
        false
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let (Some(view), Some(emitter)) = (&self.view, &self.emitter) else { return };

        while let Some(intent) = self.navigation.borrow_mut().pop_front() {
            emitter.emit(Command::Navigate(intent));
        }

        let host = &self.host;
        let sources = &self.sources;
        let mut navigation_committed = false;
        let report = self.commands.settle(cx, |work, cx| {
            // Projection needs the active tree supplied by this Screen.
            let Some(tree) = cx.tree.as_deref_mut() else {
                return LocalCommandProjection::Refused;
            };

            // The retained Navigator must still resolve in that tree.
            if tree.read_widget(&view.navigator, |_| ()).is_err() {
                return LocalCommandProjection::Refused;
            }

            let (project, message) = match work {
                LocalCommandWork::ProjectOnly => (true, "Current collection is committed."),
                LocalCommandWork::Command(Command::Palette) => {
                    cx.toggle_theme();
                    return LocalCommandProjection::Complete;
                }
                LocalCommandWork::Command(Command::Mode(mode)) => {
                    return if tree
                        .update_widget(&view.navigator, |navigator, effects| {
                            navigator.set_view_mode(mode);
                            effects.invalidate_layout();
                        })
                        .is_ok()
                    {
                        LocalCommandProjection::Complete
                    } else {
                        LocalCommandProjection::Refused
                    };
                }
                LocalCommandWork::Command(Command::Navigate(intent)) => match host.execute(intent.clone(), None, None) {
                    Ok(NavigationOutcome::Committed { .. }) => {
                        navigation_committed = true;
                        (true, "Collection opened.")
                    }
                    Ok(NavigationOutcome::Denied) => (false, "The guard refused this collection. Your selection is retained."),
                    Ok(NavigationOutcome::Unavailable) => (false, "Navigation is unavailable here."),
                    Ok(NavigationOutcome::NoOp) => (false, "Already at this collection."),
                    Err(_) => (false, "Navigation could not complete. Try again."),
                },
            };

            let projection = host.control_projection();

            if project && !view.project(tree, projection.clone(), sources.resolve(&projection.current)) {
                return LocalCommandProjection::Refused;
            }

            if tree.set_label_text(&view.feedback, message).is_ok() {
                LocalCommandProjection::Complete
            } else {
                LocalCommandProjection::Refused
            }
        });

        if navigation_committed {
            cx.invalidate_actions();
        }

        if let Err(error) = report {
            tracing::error!(?error, "Navigator command settlement refused");
        }
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

#[cfg(test)]
#[path = "navigator/tests.rs"]
mod tests;
