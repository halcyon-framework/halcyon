//! Explicit three-step procedure beside an ordinary retained counter.

use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{flex, scroll_area, viewport_content, widget},
        event::{BindingKey, KeyCode},
        layout::{Alignment, EdgeInsets, FlexParams},
        math::{Point, Size},
        widget_tree::{WidgetHandle, WidgetTree},
    },
    model::{
        tooltip::TooltipPayload,
        tutorial::{TutorialCommand, TutorialController, TutorialDefinition, TutorialStep, TutorialStepId},
    },
    prelude::{LocalCommandEmitter, LocalCommandProjection, LocalCommandWork, LocalCommands},
    runtime::{
        actions::{ActionClaim, ActionDefinition, ActionFacts, ActionId, ActionKey, ActionOutcome, ActionRefusal, ActionRequest, ActionSubject},
        binding_registry::{Binding, BindingLayer, BindingPriority, InputPattern},
    },
    widgets::{
        button::Button,
        flex::{Flex, SurfaceEdge, SurfaceRole, SurfaceTreatment},
        label::{Label, LabelColorRole},
        text_block::TextBlock,
        tooltip_surface::TooltipSurface,
    },
};

#[derive(Clone, Copy)]
enum Command {
    Start,
    Next,
    Acknowledge,
    Dismiss,
    Increment,
    Palette,
}

fn definition() -> TutorialDefinition {
    TutorialDefinition::new(
        [
            (1, "Use Next to continue.", "next"),
            (2, "Increase the counter once.", "counter.incremented"),
            (3, "Acknowledge the completed task.", "ack"),
        ]
        .into_iter()
        .map(|(id, instruction, signal)| TutorialStep {
            id:              TutorialStepId(id),
            payload:         TooltipPayload::Text(instruction.into()),
            anchor:          Point::zero(),
            advance_signals: vec![signal.into()],
        })
        .collect(),
    )
}

struct Procedure {
    controller:  TutorialController,
    instruction: Option<TooltipPayload>,
    counter:     u32,
    status:      &'static str,
}

impl Procedure {
    fn new() -> Self {
        Self {
            controller:  TutorialController::new(definition()),
            instruction: None,
            counter:     0,
            status:      "Start when you are ready.",
        }
    }

    fn available(&self, command: Command) -> bool {
        match command {
            Command::Start | Command::Palette => true,
            Command::Next => self.controller.current_step_id() == Some(TutorialStepId(1)),
            Command::Acknowledge => self.controller.current_step_id() == Some(TutorialStepId(3)),
            Command::Dismiss => self.controller.is_active(),
            Command::Increment => self.counter < u32::MAX,
        }
    }

    fn apply(&mut self, command: Command) {
        let next = match command {
            Command::Start => {
                self.status = "Procedure started.";
                self.controller.start()
            }
            Command::Next => self.controller.signal("next"),
            Command::Acknowledge => {
                let next = self.controller.signal("ack");
                if next.is_some() {
                    self.status = "Procedure complete.";
                }
                next
            }
            Command::Dismiss => {
                let next = self.controller.dismiss();
                if next.is_some() {
                    self.status = "Procedure dismissed.";
                }
                next
            }
            Command::Increment => {
                let Some(value) = self.counter.checked_add(1) else {
                    self.status = "The counter has reached its limit.";
                    return;
                };
                self.counter = value;
                self.status = "Counter increased.";
                // Only this counter's committed change publishes its success.
                self.controller.signal("counter.incremented")
            }
            Command::Palette => None,
        };
        if let Some(command) = next {
            self.instruction = match command {
                TutorialCommand::Show { payload, .. } => Some(payload),
                TutorialCommand::Hide => None,
            };
        }
    }

    fn instruction(&self) -> &str {
        match &self.instruction {
            Some(TooltipPayload::Text(text)) => text,
            None => self.status,
        }
    }
}

struct View {
    workspace:   WidgetHandle<Flex>,
    header:      WidgetHandle<Flex>,
    bar:         WidgetHandle<Flex>,
    surface:     WidgetHandle<TooltipSurface>,
    counter:     WidgetHandle<Label>,
    explanation: WidgetHandle<TextBlock>,
    step:        WidgetHandle<Label>,
    instruction: WidgetHandle<Label>,
    status:      WidgetHandle<Label>,
    increase:    WidgetHandle<Button>,
    next:        WidgetHandle<Button>,
    acknowledge: WidgetHandle<Button>,
    dismiss:     WidgetHandle<Button>,
}

impl View {
    fn mount(cx: &mut ScreenFrameContext<'_>, commands: LocalCommandEmitter<Command>) -> Self {
        let (workspace, ((header, _), (counter, increase, explanation, status), (bar, (step, instruction, _, next, acknowledge, dismiss)), surface)) = cx
            .mount(scroll_area(viewport_content(
                Size::new(320.0, 240.0),
                flex(
                    Flex::column().with_align_items(Alignment::Stretch).without_self_hit(),
                    (
                        flex(
                            Flex::row()
                                .with_align_items(Alignment::Center)
                                .with_spacing(12.0)
                                .with_padding(EdgeInsets { left: 12.0, right: 12.0, top: 0.0, bottom: 0.0 })
                                .with_surface(SurfaceTreatment::new(SurfaceRole::OuterChrome).with_seam(SurfaceEdge::Bottom))
                                .without_self_hit(),
                            (
                                widget(Label::new("Guided counter").with_panel_heading()).with_flex(FlexParams::new(1.0, 1.0, 1.0)),
                                widget(Button::with_text("Light / Dark").on_click(commands.callback(Command::Palette))),
                            ),
                        )
                        .capture()
                        .with_flex(FlexParams::fixed(40.0)),
                        scroll_area(flex(
                            Flex::column()
                                .with_spacing(12.0)
                                .with_padding(EdgeInsets::all(12.0))
                                .with_align_items(Alignment::Start)
                                .without_self_hit(),
                            (
                                widget(Label::new("Counter · 0").with_panel_heading()).capture(),
                                widget(Button::with_text("Increase counter · Space").on_click(commands.callback(Command::Increment))).capture(),
                                widget(TextBlock::new("The counter works before, during and after the procedure. Start explicitly. The second step waits for a successful increase.")).capture(),
                                widget(Label::new("Start when you are ready.").with_color_role(LabelColorRole::Secondary)).capture(),
                            ),
                        ))
                        .with_flex(FlexParams::new(1.0, 1.0, 1.0)),
                        flex(
                            Flex::row()
                                .with_wrap()
                                .with_spacing(8.0)
                                .with_padding(EdgeInsets { left: 12.0, right: 12.0, top: 7.0, bottom: 7.0 })
                                .with_align_items(Alignment::Center)
                                .with_surface(SurfaceTreatment::new(SurfaceRole::SectionBand).with_seam(SurfaceEdge::Top))
                                .without_self_hit(),
                            (
                                widget(Label::new("Ready").with_color_role(LabelColorRole::Secondary)).capture(),
                                widget(Label::new("Start when you are ready.")).capture(),
                                widget(Button::with_text("Start / restart · S").on_click(commands.callback(Command::Start))),
                                widget(Button::with_text("Next · N").with_enabled(false).on_click(commands.callback(Command::Next))).capture(),
                                widget(Button::with_text("Acknowledge · A").with_enabled(false).on_click(commands.callback(Command::Acknowledge))).capture(),
                                widget(Button::with_text("Dismiss · D").with_enabled(false).on_click(commands.callback(Command::Dismiss))).capture(),
                            ),
                        )
                        .capture()
                        .with_flex(FlexParams::new(0.0, 0.0, 0.0)),
                        widget(TooltipSurface::new()).capture().with_flex(FlexParams::fixed(0.0)),
                    ),
                )
                .capture(),
            ).expect("finite procedure workspace minimum")))
            .expect("ordinary procedure composition");
        Self {
            workspace,
            header,
            bar,
            surface,
            counter,
            explanation,
            step,
            instruction,
            status,
            increase,
            next,
            acknowledge,
            dismiss,
        }
    }

    fn project(&self, tree: &mut WidgetTree, procedure: &Procedure) -> Result<(), String> {
        tree.set_label_text(&self.counter, format!("Counter · {}", procedure.counter))
            .map_err(|error| error.to_string())?;
        let step = procedure.controller.current_step_id();
        tree.set_label_text(&self.step, step.map_or_else(|| "Ready".into(), |step| format!("Step {} of 3", step.0)))
            .map_err(|error| error.to_string())?;
        tree.set_label_text(&self.instruction, procedure.instruction())
            .map_err(|error| error.to_string())?;
        tree.set_label_text(&self.status, procedure.status).map_err(|error| error.to_string())?;
        for (handle, command) in [
            (&self.increase, Command::Increment),
            (&self.next, Command::Next),
            (&self.acknowledge, Command::Acknowledge),
            (&self.dismiss, Command::Dismiss),
        ] {
            tree.request_widget_enabled_handle(handle, procedure.available(command))
                .map_err(|error| error.to_string())?;
        }
        let target = match step {
            Some(TutorialStepId(1)) => Some(&self.next),
            Some(TutorialStepId(2)) => Some(&self.increase),
            Some(TutorialStepId(3)) => Some(&self.acknowledge),
            _ => None,
        };
        if let Some((target, payload)) = target.zip(procedure.instruction.as_ref()) {
            tree.place_passive_hint(
                &self.surface,
                &self.workspace,
                target,
                payload.clone(),
                &[
                    self.header.erase(),
                    self.bar.erase(),
                    self.counter.erase(),
                    self.explanation.erase(),
                    self.status.erase(),
                ],
            )
            .map_err(|error| error.to_string())?;
        } else {
            tree.clear_passive_hint(&self.surface).map_err(|error| error.to_string())?;
        }
        Ok(())
    }
}

const START: ActionKey<()> = ActionKey::unit(ActionId(22701));
const NEXT: ActionKey<()> = ActionKey::unit(ActionId(22702));
const ACK: ActionKey<()> = ActionKey::unit(ActionId(22703));
const DISMISS: ActionKey<()> = ActionKey::unit(ActionId(22704));
const INCREMENT: ActionKey<()> = ActionKey::unit(ActionId(22705));
const ACTIONS: &[ActionDefinition] = &[
    START.definition("tutorial.start", "Start procedure", "Start or restart the three-step procedure", "Procedure"),
    NEXT.definition("tutorial.next", "Next step", "Acknowledge the introductory step", "Procedure"),
    ACK.definition("tutorial.acknowledge", "Acknowledge completion", "Acknowledge the completed task", "Procedure"),
    DISMISS.definition("tutorial.dismiss", "Dismiss procedure", "Dismiss without completing", "Procedure"),
    INCREMENT.definition("tutorial.increment", "Increase counter", "Increase the actual counter once", "Counter"),
];

struct TutorialDemo {
    procedure: Procedure,
    commands:  LocalCommands<Command>,
    emitter:   Option<LocalCommandEmitter<Command>>,
    view:      Option<View>,
}

impl TutorialDemo {
    fn new() -> Self {
        Self {
            procedure: Procedure::new(),
            commands:  LocalCommands::new(),
            emitter:   None,
            view:      None,
        }
    }

    fn action(&self, request: &ActionRequest) -> Option<Command> {
        let command = if START.arguments(request).is_some() {
            Command::Start
        } else if NEXT.arguments(request).is_some() {
            Command::Next
        } else if ACK.arguments(request).is_some() {
            Command::Acknowledge
        } else if DISMISS.arguments(request).is_some() {
            Command::Dismiss
        } else if INCREMENT.arguments(request).is_some() {
            Command::Increment
        } else {
            return None;
        };
        self.procedure.available(command).then_some(command)
    }
}

impl Screen for TutorialDemo {
    fn action_definitions(&self) -> &[ActionDefinition] {
        ACTIONS
    }

    fn evaluate_action(&self, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
        if subject.is_some_and(|subject| subject.value::<ActionId>() != Some(&request.id())) {
            return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
        }
        if self.action(request).is_some() {
            ActionClaim::present(ActionSubject::new(request.id()), ActionFacts::enabled())
        } else {
            ActionClaim::Absent
        }
    }

    fn execute_action(&mut self, _: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
        let Some(command) = self.action(request) else {
            return ActionOutcome::Rejected(ActionRefusal::Absent);
        };
        if subject.value::<ActionId>() != Some(&request.id()) {
            return ActionOutcome::Rejected(ActionRefusal::InvalidRequest);
        }
        let Some(emitter) = &self.emitter else {
            return ActionOutcome::Rejected(ActionRefusal::BlockedContext);
        };
        emitter.emit(command);
        ActionOutcome::Handled
    }

    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        cx.app.registry.binding_registry.remove_by_tag("tutorial.procedure");
        for (key, action) in [('s', START), ('n', NEXT), ('a', ACK), ('d', DISMISS)] {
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
                    tag:       Some("tutorial.procedure"),
                });
            }
        }
        cx.app.registry.binding_registry.add(Binding {
            pattern:   InputPattern {
                key:   BindingKey::Logical(KeyCode::Space),
                ctrl:  false,
                shift: false,
                alt:   false,
                meta:  false,
            },
            action_id: INCREMENT.id(),
            layer:     BindingLayer::App,
            priority:  BindingPriority::Normal,
            tag:       Some("tutorial.procedure"),
        });
        let emitter = cx.bind_local_commands(&mut self.commands).expect("procedure commands");
        self.view = Some(View::mount(cx, emitter.clone()));
        self.emitter = Some(emitter);
        self.view
            .as_ref()
            .unwrap()
            .project(cx.tree, &self.procedure)
            .expect("initial procedure projection");
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(view) = &self.view else { return };
        let procedure = &mut self.procedure;
        let result = self.commands.settle(cx, |work, cx| {
            if let LocalCommandWork::Command(command) = work {
                if matches!(command, Command::Palette) {
                    cx.toggle_theme();
                    return LocalCommandProjection::Complete;
                }
                procedure.apply(command);
            }
            let Some(tree) = cx.tree.as_deref_mut() else {
                return LocalCommandProjection::Refused;
            };
            match view.project(tree, procedure) {
                Ok(()) => LocalCommandProjection::Complete,
                Err(error) => {
                    tracing::error!(?error, "Procedure projection refused");
                    LocalCommandProjection::Refused
                }
            }
        });
        if let Err(error) = result {
            tracing::error!(?error, "Procedure settlement refused");
        }
    }

    fn on_leave(&mut self, cx: &mut ScreenContext<'_>) {
        if let (Some(view), Some(tree)) = (&self.view, cx.tree.as_deref_mut()) {
            let _ = tree.clear_passive_hint(&view.surface);
        }
        self.procedure.apply(Command::Dismiss);
    }
}

fn main() {
    tracing_subscriber::fmt().with_max_level(tracing::Level::INFO).init();
    App::new(AppConfig::new("Guided counter").with_size(680.0, 440.0)).run(TutorialDemo::new());
}

#[cfg(test)]
#[path = "tutorial/tests.rs"]
mod tests;
