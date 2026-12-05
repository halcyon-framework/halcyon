//! Native asynchronous analysis with application-owned admission and retained views.
//! Run with `cargo run --locked --example async_analysis`.

#[path = "async_analysis/ingress.rs"]
mod ingress;
#[path = "async_analysis/model.rs"]
mod model;

use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext, WindowCloseDecision, WindowOptions, WindowViewHandle, WindowViewStatus},
        composition::{build, flex, widget},
        layout::EdgeInsets,
        widget_tree::{WidgetHandle, WidgetTree},
    },
    model::form_binder::{FormBinder, ValueSlot},
    prelude::{Button, Flex, Label},
    runtime::actions::{
        ActionClaim, ActionDefinition, ActionExposure, ActionFacts, ActionId, ActionKey, ActionOutcome, ActionProviderId, ActionRefusal, ActionRequest,
        ActionSubject, ActionTarget,
    },
    widgets::text_area::TextArea,
};
use ingress::{DRAIN_BUDGET, DispatchFailure, Ingress, Lease, WorkerPool};
use model::{AnalysisFailure, Completion, Model, Refusal, ViewLifetime, WORKER_LIMIT, Work};
use std::{cell::RefCell, rc::Rc};

const PREVIEW: ActionKey<()> = ActionKey::unit(ActionId(7101));
const CANCEL: ActionKey<()> = ActionKey::unit(ActionId(7102));
const JOBS: ActionKey<()> = ActionKey::unit(ActionId(7103));
const OPEN: ActionKey<()> = ActionKey::unit(ActionId(7104));
const THEME: ActionKey<()> = ActionKey::unit(ActionId(7105));
const CLOSE: ActionKey<()> = ActionKey::unit(ActionId(7106));
const ACTIONS: &[ActionDefinition] = &[
    PREVIEW.definition("analysis.preview", "Analyze latest", "Replace this view's preview request", "Analysis"),
    CANCEL.definition("analysis.cancel-preview", "Cancel preview", "End admission for this view's pending preview", "Analysis"),
    JOBS.definition("analysis.document-jobs", "Start two document jobs", "Analyze two independent immutable document snapshots", "Analysis"),
    OPEN.definition("analysis.open-view", "Open analysis view", "Open a fresh retained native view", "Analysis"),
    THEME.definition("analysis.theme", "Toggle Light / Dark", "Change the enclosing application theme", "Analysis"),
    CLOSE.definition("analysis.close-view", "Close analysis view", "Retire this view's preview, keeping document jobs", "Analysis"),
];

struct Transport {
    ingress: Rc<Ingress>,
    pool:    WorkerPool,
}

impl Transport {
    fn new(wake: impl Fn() -> bool + Send + Sync + 'static) -> std::io::Result<Self> {
        let ingress = Rc::new(Ingress::new(wake));
        let pool = WorkerPool::new(ingress.producer())?;
        Ok(Self { ingress, pool })
    }
}

struct Application {
    model:         Model,
    transport:     Option<Transport>,
    leases:        Vec<Lease>,
    providers:     Vec<(ViewLifetime, ActionProviderId)>,
    actions_dirty: bool,
    notice:        String,
}

impl Application {
    fn new() -> Self {
        Self {
            model:         Model::new(),
            transport:     None,
            leases:        Vec::with_capacity(WORKER_LIMIT),
            providers:     Vec::with_capacity(2),
            actions_dirty: true,
            notice:        "Ready".into(),
        }
    }

    fn sync_cancellation(&mut self) {
        for lease in &mut self.leases {
            if self.model.should_cancel(lease.ticket) {
                lease.cancel();
            }
        }
    }

    fn capacity(&self, count: usize) -> Result<(), Refusal> {
        if self.transport.as_ref().is_none_or(|transport| transport.ingress.closed()) {
            return Err(Refusal::RouteClosed);
        }
        if self.leases.len() + count > WORKER_LIMIT {
            return Err(Refusal::Busy);
        }
        Ok(())
    }

    fn launch(&mut self, work: Work) -> Result<(), DispatchFailure> {
        let ticket = work.ticket;
        let result = self
            .transport
            .as_ref()
            .ok_or(DispatchFailure::Closed)
            .and_then(|transport| transport.pool.submit(work));

        match result {
            Ok(lease) => {
                self.leases.push(lease);
                Ok(())
            }
            Err(error) => {
                let failure = match error {
                    DispatchFailure::Busy => AnalysisFailure::WorkQueueFull,
                    DispatchFailure::Closed => AnalysisFailure::DeliveryClosed,
                };
                self.model.admit(Completion { ticket, result: Err(failure) });
                Err(error)
            }
        }
    }

    fn preview(&mut self, view: ViewLifetime) -> Result<(), Refusal> {
        self.capacity(1)?;
        let work = self.model.preview(view)?;
        self.sync_cancellation();
        let ticket = work.ticket;
        self.actions_dirty = true;
        let dispatch = self.launch(work);

        self.notice = match dispatch {
            Ok(()) => format!("Preview request {} issued for view {} / revision {}", ticket.request.0, view.0, ticket.revision.0),
            Err(error) => format!("Preview request {} accepted; dispatch failed: {error}", ticket.request.0),
        };
        Ok(())
    }

    fn jobs(&mut self) -> Result<(), Refusal> {
        self.capacity(2)?;
        let work = self.model.start_jobs()?;
        self.actions_dirty = true;
        let mut failure = None;
        for work in work {
            if let Err(error) = self.launch(work) {
                failure = Some(error);
            }
        }

        self.notice = match failure {
            Some(error) => format!("Two document jobs accepted; dispatch failure: {error}"),
            None => format!("Two independent document jobs issued at revision {}", self.model.revision.0),
        };
        Ok(())
    }

    /// Envelopes and terminal-only failures share the same four-record settlement budget.
    fn admit(&mut self, completions: Vec<Completion>) -> bool {
        let mut budget = DRAIN_BUDGET - completions.len();
        for completion in completions {
            self.model.admit(completion);
            if let Some(index) = self.leases.iter().position(|lease| lease.ticket == completion.ticket)
                && self.leases[index].terminal_ready()
                && !self.model.is_outstanding(completion.ticket)
            {
                self.leases.remove(index);
            }
            self.actions_dirty = true;
        }

        let mut index = 0;
        while index < self.leases.len() && budget > 0 {
            let ticket = self.leases[index].ticket;
            if self.leases[index].terminal_ready() && !self.model.is_outstanding(ticket) {
                // NOTE: The model already consumed this envelope; late terminal cleanup cannot replay it.
                self.leases.remove(index);
                self.actions_dirty = true;
                budget -= 1;
            } else if let Some(failure) = self.leases[index].terminal_failure() {
                let lease = self.leases.remove(index);
                self.model.admit(Completion {
                    ticket: lease.ticket,
                    result: Err(failure),
                });
                self.actions_dirty = true;
                budget -= 1;
            } else {
                index += 1;
            }
        }
        self.leases
            .iter()
            .any(|lease| lease.terminal_failure().is_some() || (lease.terminal_ready() && !self.model.is_outstanding(lease.ticket)))
    }

    fn retire(&mut self, view: ViewLifetime) {
        if self.model.view(view).is_some() {
            self.model.retire_view(view);
            self.providers.retain(|(owner, _)| *owner != view);
            self.sync_cancellation();
            self.actions_dirty = true;
        }
    }

    fn take_transport(&mut self) -> Option<Transport> {
        for lease in &mut self.leases {
            lease.cancel();
        }
        self.transport.take()
    }
}

struct SourceForm {
    binder: FormBinder,
    source: ValueSlot<String>,
}

impl SourceForm {
    fn new() -> Self {
        let binder = FormBinder::new();
        let source = binder.slot();
        Self { binder, source }
    }

    fn drain(&mut self, cx: &ScreenContext<'_>) -> Option<String> {
        let mut source = None;
        // NOTE: This slot and its writers belong to one mounted source form.
        self.binder
            .bind(cx, |values| source = values.take(&self.source).expect("source slot belongs to this binder"));
        source
    }
}

struct Mounted {
    readouts: Vec<WidgetHandle<Label>>,
}

struct AnalysisScreen {
    shared:           Rc<RefCell<Application>>,
    lifetime:         ViewLifetime,
    primary:          bool,
    source_form:      SourceForm,
    mounted:          Option<Mounted>,
    auxiliary:        Option<WindowViewHandle>,
    observed_window:  Option<WindowViewStatus>,
    projection_error: Option<String>,
    rebuild:          bool,
}

impl AnalysisScreen {
    fn new(shared: Rc<RefCell<Application>>, lifetime: ViewLifetime, primary: bool) -> Self {
        Self {
            shared,
            lifetime,
            primary,
            source_form: SourceForm::new(),
            mounted: None,
            auxiliary: None,
            observed_window: None,
            projection_error: None,
            rebuild: true,
        }
    }

    fn can_open(&self) -> bool {
        self.primary
            && self
                .auxiliary
                .as_ref()
                .is_none_or(|handle| matches!(handle.status(), WindowViewStatus::Closed | WindowViewStatus::Failed(_)))
    }

    fn drain_source(&mut self, cx: &ScreenContext<'_>) {
        if let Some(source) = self.source_form.drain(cx) {
            let mut app = self.shared.borrow_mut();
            let was_invalid = app.model.input_error.is_some();
            match app.model.edit_source(source) {
                Ok(true) => app.notice = format!("Source committed at revision {}", app.model.revision.0),
                Ok(false) if was_invalid => app.notice = "Input accepted; document revision is unchanged".into(),
                Ok(false) => {}
                Err(error) => app.notice = error.to_string(),
            }
            app.sync_cancellation();
            app.actions_dirty = true;
        }
    }

    fn open(&mut self, cx: &mut ScreenContext<'_>) -> Result<(), String> {
        // NOTE: End the allocation borrow before matching a refusal or entering the native window owner.
        let opened = { self.shared.borrow_mut().model.open_view() };
        let lifetime = match opened {
            Ok(lifetime) => lifetime,
            Err(error) => {
                self.shared.borrow_mut().notice = error.to_string();
                return Err(error.to_string());
            }
        };
        let view = Self::new(Rc::clone(&self.shared), lifetime, false);

        match cx.open_window(WindowOptions::new("Async Analysis - retained view", 760, 500), view) {
            Ok(handle) => {
                self.auxiliary = Some(handle);
                let mut app = self.shared.borrow_mut();
                app.notice = format!("Opened fresh analysis view {}", lifetime.0);
                app.actions_dirty = true;
                Ok(())
            }
            Err(error) => {
                let mut app = self.shared.borrow_mut();
                app.retire(lifetime);
                app.notice = error.to_string();
                Err(error.to_string())
            }
        }
    }

    fn settle(&mut self) {
        let ingress = self.shared.borrow().transport.as_ref().map(|transport| Rc::clone(&transport.ingress));
        let Some(ingress) = ingress else { return };
        let completions = ingress.drain();
        let pending_terminals = { self.shared.borrow_mut().admit(completions) };

        // NOTE: Wake/rearm and transport disposal never run inside the application RefCell borrow.
        ingress.finish_drain(pending_terminals);
        if ingress.closed() {
            let mut app = self.shared.borrow_mut();
            let notice = Refusal::RouteClosed.to_string();
            if app.notice != notice {
                app.notice = notice;
                app.actions_dirty = true;
            }
        }
    }

    fn publish_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let current = cx.action_provider();
        let providers = {
            let mut app = self.shared.borrow_mut();
            if let Some(current) = &current
                && !app.providers.iter().any(|(owner, provider)| *owner == self.lifetime && provider == current)
                && app.model.view(self.lifetime).is_some()
            {
                app.providers.retain(|(owner, _)| *owner != self.lifetime);
                app.providers.push((self.lifetime, current.clone()));
            }
            if !std::mem::take(&mut app.actions_dirty) {
                return;
            }
            app.providers.iter().map(|(_, provider)| provider.clone()).collect::<Vec<_>>()
        };

        cx.invalidate_actions();
        for provider in providers {
            if Some(&provider) != current.as_ref() {
                cx.app.invalidate_action_provider(&provider);
            }
        }
    }

    fn dispose(&mut self) {
        let transport = {
            let mut app = self.shared.borrow_mut();
            app.retire(self.lifetime);
            if self.primary { app.take_transport() } else { None }
        };
        drop(transport);
    }

    fn readouts(&self) -> Vec<String> {
        let app = self.shared.borrow();
        let model = &app.model;
        let revision = format!("Document {} · revision {} · {} bytes (limit 65536)", model.document.0, model.revision.0, model.source.len());
        let view = model.view(self.lifetime);
        let preview = match view.and_then(|view| view.preview) {
            Some(result) => format!("Preview r{} / request {}: {}", result.ticket.revision.0, result.ticket.request.0, result.stats),
            None => "Preview: no current result".into(),
        };
        let pending = view.map_or_else(
            || "Preview owner retired".into(),
            |view| {
                view.pending.map_or_else(
                    || format!("View {} · {:?}", self.lifetime.0, view.last),
                    |ticket| format!("View {} · pending preview request {}", self.lifetime.0, ticket.request.0),
                )
            },
        );
        let mut output = vec![revision, preview, pending];

        for (index, slot) in model.jobs.iter().enumerate() {
            let text = if let Some(ticket) = slot.pending {
                format!("Job slot {}: {:?} running at r{}", index + 1, ticket.owner, ticket.revision.0)
            } else if let Some(completion) = slot.last {
                match completion.result {
                    Ok(stats) => format!("{:?} r{}: {}", completion.ticket.owner, completion.ticket.revision.0, stats),
                    Err(error) => format!("{:?}: {error:?}", completion.ticket.owner),
                }
            } else {
                format!("Job slot {}: not started", index + 1)
            };
            output.push(text);
        }

        let status = model.input_error.map_or_else(|| app.notice.clone(), |error| error.to_string());
        output.push(status);
        output.push(
            model
                .last_admission
                .map_or_else(|| "Admission: no completion yet".into(), |(ticket, result)| format!("Admission request {}: {result:?}", ticket.request.0)),
        );
        output.push(format!(
            "{} workers · leases {}/8 · pending {} · queue {}/16 · views {} · recent {}",
            app.transport.as_ref().map_or(0, |transport| transport.pool.thread_count()),
            app.leases.len(),
            model.outstanding(),
            app.transport.as_ref().map_or(0, |transport| transport.ingress.pending()),
            model.live_views(),
            model.remembered()
        ));

        if self.primary {
            output.push(
                self.auxiliary
                    .as_ref()
                    .map_or_else(|| "Analysis view: not opened".into(), |handle| format!("Analysis window {}: {:?}", handle.window_id().0, handle.status())),
            );
        } else {
            let excerpt: String = model
                .source
                .chars()
                .take(72)
                .map(|character| if character.is_whitespace() { ' ' } else { character })
                .collect();
            output.push(format!("Snapshot excerpt: {excerpt}{}", if model.source.chars().count() > 72 { "…" } else { "" }));
        }
        output
    }
}

impl Screen for AnalysisScreen {
    fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
        if self.primary && self.shared.borrow().transport.is_none() {
            let transport = cx.app.ui_waker().map(|waker| Transport::new(move || waker.wake().is_ok()));
            let mut app = self.shared.borrow_mut();
            match transport {
                Some(Ok(transport)) => app.transport = Some(transport),
                Some(Err(error)) => app.notice = format!("Worker pool start refused: {error}"),
                None => app.notice = "Native UiWakeHandle unavailable; analysis requests are refused".into(),
            }
            app.actions_dirty = true;
        }
    }

    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        self.source_form = SourceForm::new();
        let writer = self.source_form.source.writer();
        let source = self.shared.borrow().model.source.to_string();
        let mut editor = TextArea::new().with_text(source).with_fixed_height(170.0);
        editor.set_on_change(move |text| writer.set(text.to_owned()));
        let readouts = self.readouts();
        let primary = self.primary;
        let (mounted, commands) = cx
            .mount(flex(
                Flex::column().with_spacing(12.0).with_padding(EdgeInsets::all(20.0)),
                build(|scope| {
                    scope.mount(widget(Label::new(if primary { "Async Analysis" } else { "Retained analysis view" }).with_size(20.0)))?;
                    if primary {
                        scope.mount(widget(Label::new("Source document (UTF-8; edits commit before commands)")))?;
                        scope.mount(widget(editor))?;
                    } else {
                        scope.mount(widget(Label::new("Document jobs survive this window; its preview does not.")))?;
                    }
                    let commands = scope.mount(flex(
                        Flex::row().with_spacing(8.0).with_wrap(),
                        build(|scope| {
                            let mut commands = Vec::new();
                            for (label, key) in [("Analyze latest", PREVIEW), ("Cancel preview", CANCEL), ("Start two document jobs", JOBS)] {
                                commands.push((scope.mount(widget(Button::with_text(label)).capture())?, key));
                            }
                            Ok(commands)
                        }),
                    ))?;
                    let extra = scope.mount(flex(
                        Flex::row().with_spacing(8.0).with_wrap(),
                        build(|scope| {
                            let mut commands = Vec::new();
                            if primary {
                                commands.push((scope.mount(widget(Button::with_text("Open analysis view")).capture())?, OPEN));
                                commands.push((scope.mount(widget(Button::with_text("Toggle Light / Dark")).capture())?, THEME));
                            } else {
                                commands.push((scope.mount(widget(Button::with_text("Close analysis view")).capture())?, CLOSE));
                            }
                            Ok(commands)
                        }),
                    ))?;
                    let mut labels = Vec::with_capacity(readouts.len());
                    for text in readouts {
                        labels.push(scope.mount(widget(Label::new(text)).capture())?);
                    }
                    Ok((Mounted { readouts: labels }, commands.into_iter().chain(extra).collect::<Vec<_>>()))
                }),
            ))
            .expect("authored analysis screen composition");

        // NOTE: Command handles were captured by this fresh tree installation.
        for (button, key) in commands {
            let node = cx.tree.resolve_widget(&button).expect("new analysis command mount");
            cx.bind_action_button(node, ActionExposure::new(key.request(()), ActionTarget::contextual()))
                .expect("declared analysis action");
        }
        self.mounted = Some(mounted);
    }

    fn action_definitions(&self) -> &[ActionDefinition] {
        ACTIONS
    }

    fn evaluate_action(&self, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
        let present = [PREVIEW, CANCEL, JOBS].iter().any(|key| key.arguments(request).is_some())
            || (self.primary && [OPEN, THEME].iter().any(|key| key.arguments(request).is_some()))
            || (!self.primary && CLOSE.arguments(request).is_some());
        if !present {
            return ActionClaim::Absent;
        }
        let app = self.shared.borrow();
        let current = if JOBS.arguments(request).is_some() {
            ActionSubject::new(app.model.document)
        } else {
            ActionSubject::new(self.lifetime)
        };
        if subject.is_some_and(|subject| subject != &current) || app.model.view(self.lifetime).is_none() {
            return ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime);
        }

        let refusal = if PREVIEW.arguments(request).is_some() {
            app.capacity(1)
                .and_then(|()| app.model.preview_available(self.lifetime))
                .err()
                .map(|error| error.to_string())
        } else if JOBS.arguments(request).is_some() {
            app.capacity(2).and_then(|()| app.model.jobs_available()).err().map(|error| error.to_string())
        } else if CANCEL.arguments(request).is_some() && app.model.view(self.lifetime).is_none_or(|view| view.pending.is_none()) {
            Some("No preview is pending".into())
        } else if OPEN.arguments(request).is_some() && !self.can_open() {
            Some("The analysis window is already open or closing".into())
        } else {
            None
        };
        let facts = refusal.map_or_else(ActionFacts::enabled, |reason| ActionFacts::disabled(Some(reason)));
        ActionClaim::present(current, facts)
    }

    fn execute_action(&mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
        self.drain_source(cx);
        let claim = self.evaluate_action(request, Some(subject));
        let refusal = match claim {
            ActionClaim::Absent => Some(ActionRefusal::Absent),
            ActionClaim::Rejected(error) => Some(error),
            ActionClaim::Present { facts, .. } => match facts.availability {
                halcyon::runtime::actions::ActionAvailability::Disabled(reason) => Some(ActionRefusal::Disabled(reason)),
                halcyon::runtime::actions::ActionAvailability::Hidden => Some(ActionRefusal::Hidden),
                halcyon::runtime::actions::ActionAvailability::Enabled => None,
            },
        };
        if let Some(refusal) = refusal {
            if let ActionRefusal::Disabled(Some(reason)) = &refusal {
                self.shared.borrow_mut().notice = reason.clone();
            }
            self.publish_actions(cx);
            return ActionOutcome::Rejected(refusal);
        }

        let result = if PREVIEW.arguments(request).is_some() {
            self.shared.borrow_mut().preview(self.lifetime).map_err(|error| error.to_string())
        } else if CANCEL.arguments(request).is_some() {
            let mut app = self.shared.borrow_mut();
            app.model.cancel_preview(self.lifetime);
            app.sync_cancellation();
            app.notice = "Preview canceled; late delivery still requires admission".into();
            app.actions_dirty = true;
            Ok(())
        } else if JOBS.arguments(request).is_some() {
            self.shared.borrow_mut().jobs().map_err(|error| error.to_string())
        } else if OPEN.arguments(request).is_some() {
            self.open(cx)
        } else if THEME.arguments(request).is_some() {
            cx.toggle_theme();
            Ok(())
        } else {
            cx.window()
                .ok_or_else(|| "No native window is attached".to_owned())
                .and_then(|window| cx.request_window_close(&window).map_err(|error| error.to_string()))
        };

        let outcome = match result {
            Ok(()) => ActionOutcome::Handled,
            Err(error) => {
                self.shared.borrow_mut().notice = error.clone();
                ActionOutcome::Rejected(ActionRefusal::Disabled(Some(error)))
            }
        };
        self.publish_actions(cx);
        outcome
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        self.drain_source(cx);
        if self.primary {
            self.settle();
            let status = self.auxiliary.as_ref().map(WindowViewHandle::status);
            if status != self.observed_window {
                self.observed_window = status;
                self.shared.borrow_mut().actions_dirty = true;
            }
        }
        self.publish_actions(cx);
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        let values = self.readouts();
        let Some(mounted) = &self.mounted else {
            return;
        };
        for (handle, value) in mounted.readouts.iter().zip(values) {
            if let Err(error) = tree.update_widget(handle, |label, effects| {
                if label.text != value {
                    label.set_text(value);
                    effects.invalidate_layout();
                }
            }) {
                // A retired projection does not roll back admission or replay its siblings.
                let error = error.to_string();
                if self.projection_error.as_ref() != Some(&error) {
                    eprintln!("Analysis projection refused: {error}");
                    self.projection_error = Some(error);
                }
            }
        }
    }

    fn window_close_requested(&mut self, cx: &mut ScreenContext<'_>) -> WindowCloseDecision {
        self.shared.borrow_mut().retire(self.lifetime);
        self.publish_actions(cx);
        WindowCloseDecision::Close
    }

    fn on_leave(&mut self, cx: &mut ScreenContext<'_>) {
        self.dispose();
        self.publish_actions(cx);
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}

impl Drop for AnalysisScreen {
    fn drop(&mut self) {
        self.dispose();
    }
}

/// Configure the ordinary native entry without substituting another Screen.
pub fn application() -> (AppConfig, impl Screen) {
    let shared = Rc::new(RefCell::new(Application::new()));
    let lifetime = shared.borrow_mut().model.open_view().expect("first instance-owned view identity");
    (AppConfig::new("Async Analysis").with_size(820.0, 680.0), AnalysisScreen::new(shared, lifetime, true))
}

fn main() {
    let (config, screen) = application();
    App::new(config).run(screen);
}

#[cfg(test)]
#[path = "async_analysis/tests.rs"]
mod tests;
