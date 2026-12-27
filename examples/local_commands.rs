//! Ordinary, instance-local commands and an editor with causal Clear/Submit.
//! Run with `cargo run --locked --example local_commands`.

use halcyon::{
    core::composition::widget,
    model::form_binder::{FormBinder, ValueSlot},
    prelude::*,
};

fn main() {
    App::new(AppConfig::new("Halcyon - Local Commands").with_size(620.0, 480.0)).run(LocalCommandsScreen::default());
}

#[derive(Clone, Copy)]
enum CounterCommand {
    Increment,
    Reset,
}

/// The count and visible failure for one independent counter.
#[derive(Default)]
pub(crate) struct CounterState {
    /// The last valid count, preserved on overflow and cleared by Reset.
    pub(crate) count: u64,

    failure: Option<&'static str>,
}

impl CounterState {
    fn reduce(&mut self, command: CounterCommand) {
        match command {
            CounterCommand::Increment => match self.count.checked_add(1) {
                Some(next) => self.count = next,
                None => self.failure = Some("Count limit reached"),
            },
            CounterCommand::Reset => {
                self.count = 0;
                self.failure = None;
            }
        }
    }

    fn text(&self, title: &str) -> String {
        match self.failure {
            Some(message) => format!("{title}: {} — {message}", self.count),
            None => format!("{title}: {}", self.count),
        }
    }
}

#[derive(Default)]
pub struct Counter {
    /// Application state shared by command reduction and label projection.
    pub(crate) state: CounterState,

    commands:      LocalCommands<CounterCommand>,
    pub output:    Option<WidgetHandle<Label>>,
    pub increment: Option<WidgetHandle<Button>>,
    pub reset:     Option<WidgetHandle<Button>>,
}

impl Counter {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>, title: &str) {
        let container = cx
            .mount(widget(Flex::column().with_spacing(8.0)).capture())
            .expect("counter container construction");
        let emitter = cx.bind_local_commands_to(&mut self.commands, &container).expect("counter construction owner");
        let parent_node = cx.tree.resolve_widget(&container).expect("new counter container");
        let mut children = ScreenFrameContext {
            app: cx.app,
            tree: cx.tree,
            parent_node,
        };

        let output = children
            .mount(widget(Label::new(format!("{title}: {}", self.state.count))).capture())
            .expect("counter readout construction");
        let increment = children
            .mount(widget(Button::with_text("Increment").on_click(emitter.callback(CounterCommand::Increment))).capture())
            .expect("counter Increment construction");
        let reset = children
            .mount(widget(Button::with_text("Reset").on_click(emitter.callback(CounterCommand::Reset))).capture())
            .expect("counter Reset construction");

        self.output = Some(output);
        self.increment = Some(increment);
        self.reset = Some(reset);
    }

    fn flush(&mut self, cx: &mut ScreenContext<'_>, title: &str) {
        let Some(output) = self.output.as_ref() else {
            return;
        };

        let project = |state: &mut CounterState, cx: &mut ScreenContext<'_>| {
            LocalCommandProjection::checked(cx, |tree| tree.set_label_text(output, state.text(title)), |error| eprintln!("Counter projection refused: {error}"))
        };

        let result = self.commands.settle_with(cx, &mut self.state, CounterState::reduce, project);

        match result {
            Ok(settlement) => {
                let failed = settlement.report.has_failures();

                if failed {
                    self.state.failure = Some("Counter reported an error");
                }

                if settlement.state == LocalCommandSettlementState::ProjectionRefused {
                    self.state.failure.get_or_insert("Counter view unavailable");

                    return;
                }

                if !failed || settlement.state == LocalCommandSettlementState::Retired {
                    return;
                }
            }
            Err(LocalCommandSettleError::Suspended) => return,
            Err(error) => {
                self.state.failure = Some("Counter unavailable");
                eprintln!("Counter settlement refused: {error}");
            }
        }

        if project(&mut self.state, cx) == LocalCommandProjection::Refused {
            eprintln!("Counter failure presentation unavailable");
        }
    }
}

#[derive(Clone, Copy)]
enum EditorCommand {
    Submit,
    Clear,
}

pub struct Editor {
    pub draft:     String,
    pub submitted: String,
    binder:        FormBinder,
    value:         ValueSlot<String>,
    commands:      LocalCommands<EditorCommand>,
    pub field:     Option<WidgetHandle<TextField>>,
    pub submit:    Option<WidgetHandle<Button>>,
    pub clear:     Option<WidgetHandle<Button>>,
    pub output:    Option<WidgetHandle<Label>>,
    replace_field: bool,
    failure:       Option<&'static str>,
}

impl Default for Editor {
    fn default() -> Self {
        let binder = FormBinder::new();
        let value = binder.slot();

        Self {
            draft: String::new(),
            submitted: String::new(),
            binder,
            value,
            commands: LocalCommands::new(),
            field: None,
            submit: None,
            clear: None,
            output: None,
            replace_field: false,
            failure: None,
        }
    }
}

impl Editor {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let container = cx
            .mount(widget(Flex::column().with_spacing(8.0)).capture())
            .expect("editor container construction");
        let emitter = cx.bind_local_commands_to(&mut self.commands, &container).expect("editor construction owner");
        let writer = self.value.writer();
        let submit = emitter.clone();
        let mut field = TextField::new().with_text(&self.draft).with_placeholder("Write a message");
        field.set_on_change(move |text| writer.set(text.to_owned()));
        field.set_on_submit(move |_| submit.emit(EditorCommand::Submit));

        let parent_node = cx.tree.resolve_widget(&container).expect("new editor container");
        let mut children = ScreenFrameContext {
            app: cx.app,
            tree: cx.tree,
            parent_node,
        };

        let field = children.mount(widget(field).capture()).expect("editor field construction");
        let submit = children
            .mount(widget(Button::with_text("Submit").on_click(emitter.callback(EditorCommand::Submit))).capture())
            .expect("editor Submit construction");
        let clear = children
            .mount(widget(Button::with_text("Clear").on_click(emitter.callback(EditorCommand::Clear))).capture())
            .expect("editor Clear construction");
        let output = children
            .mount(widget(Label::new("Draft: \nSubmitted: ")).capture())
            .expect("editor readout construction");

        self.field = Some(field);
        self.submit = Some(submit);
        self.clear = Some(clear);
        self.output = Some(output);
    }

    fn flush(&mut self, cx: &mut ScreenContext<'_>) {
        if self.field.is_none() {
            return;
        }

        let mut value = Ok(None);
        self.binder.bind(cx, |values| value = values.take(&self.value));

        match value {
            Ok(Some(value)) => self.draft = value,
            Ok(None) => {}
            Err(error) => {
                self.failure = Some("Editor value unavailable");
                eprintln!("Editor value refused: {error}");

                return;
            }
        }

        let Self {
            draft,
            submitted,
            commands,
            field,
            output,
            replace_field,
            failure,
            ..
        } = self;

        let mut projected = false;
        let result = commands.settle(cx, |work, cx| {
            match work {
                LocalCommandWork::Command(EditorCommand::Submit) => submitted.clone_from(draft),
                LocalCommandWork::Command(EditorCommand::Clear) => {
                    draft.clear();
                    *replace_field = true;
                }
                LocalCommandWork::ProjectOnly => {}
            }

            projected = true;
            project_editor(cx, field.as_ref(), output.as_ref(), draft, submitted, replace_field, *failure)
        });

        let report_failed = match result {
            Ok(settlement) => {
                let report_failed = settlement.report.has_failures();
                if report_failed {
                    *failure = Some("Editor reported an error");
                }

                if settlement.state == LocalCommandSettlementState::ProjectionRefused {
                    failure.get_or_insert("Editor view unavailable");

                    return;
                }

                if settlement.state == LocalCommandSettlementState::Retired {
                    return;
                }

                report_failed
            }
            Err(LocalCommandSettleError::Suspended) => return,
            Err(error) => {
                *failure = Some("Editor unavailable");
                eprintln!("Editor settlement refused: {error}");

                return;
            }
        };

        // The callback already wrote the output unless a new receipt changed it.
        if projected && !report_failed {
            return;
        }

        // Value-only changes also reach the retained setters.
        if project_editor(cx, field.as_ref(), output.as_ref(), draft, submitted, replace_field, *failure) == LocalCommandProjection::Refused {
            failure.get_or_insert("Editor view unavailable");
        }
    }
}

fn project_editor(
    cx: &mut ScreenContext<'_>,
    field: Option<&WidgetHandle<TextField>>,
    output: Option<&WidgetHandle<Label>>,
    draft: &str,
    submitted: &str,
    replace_field: &mut bool,
    failure: Option<&str>,
) -> LocalCommandProjection {
    if *replace_field {
        let Some(field) = field else {
            return LocalCommandProjection::Refused;
        };

        let replacement =
            LocalCommandProjection::checked(cx, |tree| tree.set_text_field_text(field, draft), |error| eprintln!("Editor replacement refused: {error}"));

        if replacement == LocalCommandProjection::Refused {
            return replacement;
        }

        // Clear this progress marker even if the required readout later refuses.
        *replace_field = false;
    }

    let Some(output) = output else {
        return LocalCommandProjection::Refused;
    };

    LocalCommandProjection::checked(
        cx,
        |tree| {
            let text = failure
                .map_or_else(|| format!("Draft: {draft}\nSubmitted: {submitted}"), |message| format!("Draft: {draft}\nSubmitted: {submitted}\n{message}"));
            tree.set_label_text(output, text)
        },
        |error| eprintln!("Editor readout refused: {error}"),
    )
}

#[derive(Default)]
pub struct LocalCommandsScreen {
    pub counters: [Counter; 2],
    pub editor:   Editor,
}

impl Screen for LocalCommandsScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let root = cx
            .mount(widget(Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(16.0)).capture())
            .expect("local commands Screen root");
        let parent_node = cx.tree.resolve_widget(&root).expect("new Screen root");
        let mut children = ScreenFrameContext {
            app: cx.app,
            tree: cx.tree,
            parent_node,
        };

        self.counters[0].mount(&mut children, "First counter");
        self.counters[1].mount(&mut children, "Second counter");
        self.editor.mount(&mut children);
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        self.counters[0].flush(cx, "First counter");
        self.counters[1].flush(cx, "Second counter");
        self.editor.flush(cx);
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}
