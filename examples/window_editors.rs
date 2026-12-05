//! Two retained native Screens sharing committed values, not editing sessions.
//! Run with `cargo run --locked --example window_editors`.

use halcyon::core::app::{
    App, AppConfig, Screen, ScreenContext, ScreenFrameContext, WindowCloseDecision, WindowOptions,
    WindowViewHandle, WindowViewStatus,
};
use halcyon::core::composition::{build, flex, widget};
use halcyon::core::layout::{EdgeInsets, FlexParams};
use halcyon::core::widget_tree::{WidgetHandle, WidgetTree};
use halcyon::engines::cell_source::ComboBoxCellEditorSpec;
use halcyon::model::dialog::DialogHandle;
use halcyon::model::form_binder::{FormBinder, ValueSlot};
use halcyon::model::selection_resolver::{CommittedValue, OptionId};
use halcyon::prelude::{Button, Flex, Label, TextField};
use halcyon::runtime::actions::{
    ActionClaim, ActionDefinition, ActionExposure, ActionFacts, ActionId, ActionKey, ActionOutcome,
    ActionRefusal, ActionRequest, ActionSubject, ActionTarget,
};
use halcyon::widgets::combo_box::ComboBox;
use halcyon::widgets::dialog::{Dialog, DialogButton, DialogConfig};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const APPLY: ActionKey<()> = ActionKey::unit(ActionId(7001));
const RELOAD: ActionKey<()> = ActionKey::unit(ActionId(7002));
const OPEN: ActionKey<()> = ActionKey::unit(ActionId(7003));
const ACTIONS: &[ActionDefinition] = &[
    APPLY.definition(
        "experiment.apply",
        "Apply",
        "Commit this editor's draft",
        "Experiment",
    ),
    RELOAD.definition(
        "experiment.reload",
        "Reload",
        "Reload the committed experiment",
        "Experiment",
    ),
    OPEN.definition(
        "experiment.open-editor",
        "Open second editor",
        "Open an independent editor",
        "Experiment",
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Survey,
    Detailed,
}
impl Mode {
    const ALL: [Self; 2] = [Self::Survey, Self::Detailed];
    fn caption(self) -> &'static str {
        match self {
            Self::Survey => "Survey",
            Self::Detailed => "Detailed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Experiment {
    name: String,
    mode: Mode,
    revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Editor {
    A,
    B,
}

struct Values {
    binder: FormBinder,
    name: ValueSlot<String>,
    mode: ValueSlot<Mode>,
}
impl Values {
    fn new() -> Self {
        let binder = FormBinder::new();
        Self {
            name: binder.slot(),
            mode: binder.slot(),
            binder,
        }
    }
    fn drain(&mut self, cx: &ScreenContext<'_>) -> (Option<String>, Option<Mode>) {
        let mut batch = (None, None);
        self.binder.bind(cx, |values| {
            batch.0 = values
                .take(&self.name)
                .expect("editor name belongs to this form");
            batch.1 = values
                .take(&self.mode)
                .expect("editor mode belongs to this form");
        });
        batch
    }
}

struct Mounted {
    name: WidgetHandle<TextField>,
    mode: WidgetHandle<ComboBox>,
    committed: WidgetHandle<Label>,
    status: WidgetHandle<Label>,
    window: WidgetHandle<Label>,
}

struct ExperimentEditor {
    editor: Editor,
    shared: Rc<RefCell<Experiment>>,
    draft: Experiment,
    base: Experiment,
    values: Values,
    mounted: Option<Mounted>,
    second: Option<WindowViewHandle>,
    observed_second: Option<WindowViewStatus>,
    status: String,
    close_answer: Rc<Cell<Option<bool>>>,
    close_dialog: bool,
    discard_close: bool,
    rebuild: bool,
}

impl ExperimentEditor {
    fn new(editor: Editor, shared: Rc<RefCell<Experiment>>) -> Self {
        let draft = shared.borrow().clone();
        Self {
            editor,
            shared,
            base: draft.clone(),
            draft,
            values: Values::new(),
            mounted: None,
            second: None,
            observed_second: None,
            status: "Ready".into(),
            close_answer: Rc::new(Cell::new(None)),
            close_dialog: false,
            discard_close: false,
            rebuild: true,
        }
    }
    fn can_open(&self) -> bool {
        self.editor == Editor::A
            && self.second.as_ref().is_none_or(|handle| {
                matches!(
                    handle.status(),
                    WindowViewStatus::Closed | WindowViewStatus::Failed(_)
                )
            })
    }
    fn dirty(&self) -> bool {
        self.draft.name != self.base.name || self.draft.mode != self.base.mode
    }
    fn drain(&mut self, cx: &ScreenContext<'_>) {
        let (name, mode) = self.values.drain(cx);
        if let Some(name) = name {
            self.draft.name = name;
        }
        if let Some(mode) = mode {
            self.draft.mode = mode;
        }
    }
    fn apply(&mut self) {
        let mut committed = self.shared.borrow_mut();
        if self.draft.revision != committed.revision {
            self.status = format!(
                "Conflict: draft revision {}, committed {}. Reload explicitly.",
                self.draft.revision, committed.revision
            );
            return;
        }
        if self.draft.name != committed.name || self.draft.mode != committed.mode {
            committed.name = self.draft.name.clone();
            committed.mode = self.draft.mode;
            committed.revision = committed
                .revision
                .checked_add(1)
                .expect("experiment revision exhausted");
        }
        self.draft.revision = committed.revision;
        self.base = self.draft.clone();
        self.status = format!("Applied revision {}", committed.revision);
    }
    fn sync_mode(&self, cx: &mut ScreenContext<'_>) {
        let Some(mounted) = &self.mounted else {
            return;
        };
        let caption = self.draft.mode.caption();
        let host = cx.tree.as_ref().and_then(|tree| {
            let node = tree.resolve_widget(&mounted.mode).ok()?;
            if tree
                .read_widget(&mounted.mode, |choice| choice.input_text() == caption)
                .ok()?
            {
                return None;
            }
            tree.widget_id_for_node(node)
        });
        if let Some(host) = host {
            let spec = ComboBoxCellEditorSpec {
                current_value: caption.into(),
                options: Mode::ALL
                    .iter()
                    .map(|mode| (mode.caption().into(), mode.caption().into()))
                    .collect(),
            };
            // A legal post-route owner context settles the sealed inner editor.
            // If absent, the pending projection is retried at ordinary settlement.
            let _ = cx.with_composite_editors(|owner| {
                let id = owner.resolve(host)?;
                let reply = owner.sync_combo_box(&id, spec);
                if reply.applied() {
                    Ok(())
                } else {
                    Err(reply.outcome)
                }
            });
        }
    }
}

impl Screen for ExperimentEditor {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let writer = self.values.name.writer();
        let mut name = TextField::new().with_text(self.draft.name.clone());
        name.set_on_change(move |text| writer.set(text.to_owned()));
        let writer = self.values.mode.writer();
        let mut mode = ComboBox::simple(
            Mode::ALL
                .iter()
                .map(|mode| mode.caption().to_owned())
                .collect(),
        );
        mode.set_text_input_enabled(false);
        mode.set_display_selection(
            Some(OptionId::from_raw(if self.draft.mode == Mode::Survey {
                0
            } else {
                1
            })),
            self.draft.mode.caption().into(),
        )
        .expect("authored acquisition mode");
        mode.set_on_committed(move |value| {
            if let CommittedValue::ExistingOption(id) = value
                && let Some(mode) = Mode::ALL.get(id.raw() as usize)
            {
                writer.set(*mode);
            }
        });
        let title = format!("Experiment editor {:?}", self.editor);
        let (mounted, commands) = cx
            .mount(flex(
                Flex::column()
                    .with_spacing(12.0)
                    .with_padding(EdgeInsets::all(20.0)),
                build(|scope| {
                    scope.mount(widget(Label::new(title)))?;
                    scope.mount(widget(Label::new("Experiment name")))?;
                    let name =
                        scope.mount(widget(name).with_flex(FlexParams::fixed(34.0)).capture())?;
                    scope.mount(widget(Label::new("Acquisition mode")))?;
                    let mode =
                        scope.mount(widget(mode).with_flex(FlexParams::fixed(34.0)).capture())?;
                    let commands = scope.mount(flex(
                        Flex::row().with_spacing(8.0).with_wrap(),
                        (
                            widget(Button::with_text("Apply")).capture(),
                            widget(Button::with_text("Reload")).capture(),
                            widget(Button::with_text("Open second editor")).capture(),
                        ),
                    ))?;
                    let committed = scope.mount(widget(Label::new("")).capture())?;
                    let status = scope.mount(widget(Label::new("")).capture())?;
                    let window = scope.mount(widget(Label::new("")).capture())?;
                    Ok((
                        Mounted {
                            name,
                            mode,
                            committed,
                            status,
                            window,
                        },
                        commands,
                    ))
                }),
            ))
            .expect("ordinary retained experiment editor composition");
        for (button, key) in [
            (&commands.0, APPLY),
            (&commands.1, RELOAD),
            (&commands.2, OPEN),
        ] {
            let node = cx.tree.resolve_widget(button).expect("new command mount");
            cx.bind_action_button(
                node,
                ActionExposure::new(key.request(()), ActionTarget::contextual()),
            )
            .expect("authored editor action");
        }
        self.mounted = Some(mounted);
    }

    fn action_definitions(&self) -> &[ActionDefinition] {
        ACTIONS
    }
    fn evaluate_action(
        &self,
        request: &ActionRequest,
        subject: Option<&ActionSubject>,
    ) -> ActionClaim {
        if ![APPLY, RELOAD, OPEN]
            .iter()
            .any(|key| key.arguments(request).is_some())
        {
            return ActionClaim::Absent;
        }
        let actual = ActionSubject::new(self.editor);
        if subject.is_some_and(|subject| subject != &actual) {
            return ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime);
        }
        let facts = if OPEN.arguments(request).is_some() && !self.can_open() {
            ActionFacts::disabled(Some("The second editor is already open".into()))
        } else {
            ActionFacts::enabled()
        };
        ActionClaim::present(actual, facts)
    }
    fn execute_action(
        &mut self,
        cx: &mut ScreenContext<'_>,
        request: &ActionRequest,
        subject: &ActionSubject,
    ) -> ActionOutcome {
        if subject != &ActionSubject::new(self.editor) {
            return ActionOutcome::Rejected(ActionRefusal::ObsoleteLifetime);
        }
        self.drain(cx);
        if APPLY.arguments(request).is_some() {
            self.apply();
        } else if RELOAD.arguments(request).is_some() {
            self.draft = self.shared.borrow().clone();
            self.base = self.draft.clone();
            self.status = format!("Reloaded revision {}", self.draft.revision);
            self.sync_mode(cx);
        } else if OPEN.arguments(request).is_some() && self.can_open() {
            let editor = Self::new(Editor::B, Rc::clone(&self.shared));
            match cx.open_window(
                WindowOptions::new("Halcyon - Experiment editor B", 660, 480),
                editor,
            ) {
                Ok(handle) => {
                    self.second = Some(handle);
                    self.status = "Second editor requested".into();
                }
                Err(error) => {
                    self.status = format!("Open refused: {:?}", error.kind());
                }
            }
        } else {
            return ActionOutcome::Rejected(ActionRefusal::Absent);
        }
        cx.invalidate_actions();
        ActionOutcome::Handled
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        self.drain(cx);
        if let Some(discard) = self.close_answer.take() {
            self.close_dialog = false;
            if discard {
                self.discard_close = true;
                if let Some(window) = cx.window() {
                    if let Err(error) = cx.request_window_close(&window) {
                        self.status = error.to_string();
                    }
                }
            }
        }
        self.sync_mode(cx);
        let status = self.second.as_ref().map(WindowViewHandle::status);
        if status != self.observed_second {
            self.observed_second = status;
            cx.invalidate_actions();
        }
    }
    fn update(&mut self, tree: &mut WidgetTree) {
        let Some(mounted) = &self.mounted else {
            return;
        };
        let committed = self.shared.borrow().clone();
        let summary = format!(
            "Committed: {} · {} · revision {}",
            committed.name,
            committed.mode.caption(),
            committed.revision
        );
        let status = format!("Draft revision {} · {}", self.draft.revision, self.status);
        let window = self.second.as_ref().map_or_else(
            || "Second editor: not requested".into(),
            |handle| {
                format!(
                    "Second editor {}: {:?}",
                    handle.window_id().0,
                    handle.status()
                )
            },
        );
        tree.update_widget(&mounted.name, |field, effects| {
            if field.text() != self.draft.name {
                field.set_text(&self.draft.name);
                effects.invalidate_layout();
            }
        })
        .expect("current editor name mount");
        for (handle, text) in [
            (&mounted.committed, summary),
            (&mounted.status, status),
            (&mounted.window, window),
        ] {
            tree.update_widget(handle, |label, effects| {
                if label.text != text {
                    label.set_text(text);
                    effects.invalidate_layout();
                }
            })
            .expect("current editor readout mount");
        }
    }
    fn window_close_requested(&mut self, cx: &mut ScreenContext<'_>) -> WindowCloseDecision {
        self.drain(cx);
        if self.editor == Editor::A || self.discard_close || !self.dirty() {
            return WindowCloseDecision::Close;
        }
        if !self.close_dialog {
            self.close_dialog = true;
            cx.nav_open_modal(Box::new(CloseDraft::new(Rc::clone(&self.close_answer))));
        }
        WindowCloseDecision::KeepOpen
    }
    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }
    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}

struct CloseDraft {
    answer: Rc<Cell<Option<bool>>>,
    dialog: Dialog,
    handle: DialogHandle,
}
impl CloseDraft {
    fn new(answer: Rc<Cell<Option<bool>>>) -> Self {
        let handle = DialogHandle::new();
        let dialog = Dialog::new(DialogConfig {
            title: "Discard this editor's draft?".into(),
            body: "This editor has uncommitted changes. The shared experiment will remain unchanged.".into(),
            buttons: vec![
                DialogButton { label: "Keep editing".into(), key: "keep".into(), is_default: true, is_cancel: true },
                DialogButton { label: "Discard and close".into(), key: "discard".into(), is_default: false, is_cancel: false },
            ],
            dismiss_on_escape: true,
            dismiss_on_outside_click: true,
        }, handle.clone());
        Self {
            answer,
            dialog,
            handle,
        }
    }
}
impl Screen for CloseDraft {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        self.dialog.mount(cx);
    }
    fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
        self.dialog.on_enter(cx);
    }
    fn handle_input(
        &mut self,
        event: &halcyon::core::event::FusedInputEvent,
        cx: &mut ScreenContext<'_>,
    ) -> bool {
        self.dialog.handle_input(event, cx)
    }
    fn dismiss_policy(&self) -> halcyon::core::overlay_root::DismissPolicy {
        self.dialog.dismiss_policy()
    }
    fn covers_point(&self, point: halcyon::core::math::Point) -> bool {
        self.dialog.covers_point(point)
    }
    fn update(&mut self, tree: &mut WidgetTree) {
        self.dialog.update(tree);
    }
    fn mark_rebuild(&mut self) {
        self.dialog.mark_rebuild();
    }
    fn take_rebuild_flag(&mut self) -> bool {
        self.dialog.take_rebuild_flag()
    }
    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        self.dialog.flush_pending_actions(cx);
        if !self.handle.is_open() {
            self.answer.set(Some(
                self.handle.pressed_key().as_deref() == Some("discard"),
            ));
        }
    }
    fn on_leave(&mut self, cx: &mut ScreenContext<'_>) {
        self.dialog.on_leave(cx);
        if self.answer.get().is_none() {
            self.answer.set(Some(false));
        }
    }
}

/// Build the ordinary entry without starting an event loop. Consumers may
/// configure the returned AppConfig using its existing public APIs.
pub fn application() -> (AppConfig, impl Screen) {
    let experiment = Rc::new(RefCell::new(Experiment {
        name: "Optical survey".into(),
        mode: Mode::Survey,
        revision: 1,
    }));
    (
        AppConfig::new("Halcyon - Experiment editor A").with_size(700.0, 500.0),
        ExperimentEditor::new(Editor::A, experiment),
    )
}

fn main() {
    let (config, screen) = application();
    App::new(config).run(screen);
}

#[cfg(test)]
#[path = "window_editors/tests.rs"]
mod tests;
