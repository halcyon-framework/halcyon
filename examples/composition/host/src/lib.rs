//! Native consumer of the independent reusable components package.

mod model;
mod transport;

use halcyon::{
    core::{
        app::{AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{build, flex, mount, widget},
        layout::{Alignment, EdgeInsets, FlexParams},
        widget_tree::{WidgetAccessError, WidgetHandle, WidgetTree},
    },
    prelude::{Button, Flex, Label},
    runtime::actions::{
        ActionAvailability, ActionClaim, ActionDefinition, ActionExposure, ActionFacts, ActionId, ActionKey, ActionOutcome, ActionRefusal, ActionRequest,
        ActionSubject, ActionTarget,
    },
    widgets::scroll_area::ScrollArea,
};
use halcyon_composition_components::{
    self as components, DocumentEditor, DocumentId, DocumentPort, Documents, DraftKey, EditorProjection, SessionId, Summary, UnavailableDocuments, VIEW_LIMIT,
};
use model::{Completion, Failure, Ledger, Refusal, Work};
use std::collections::VecDeque;
use transport::{DRAIN_BUDGET, DispatchError, Lease, Transport};

const ADD_A: ActionKey<()> = ActionKey::unit(ActionId(7220));
const ADD_B: ActionKey<()> = ActionKey::unit(ActionId(7221));
const ADD_SUMMARY: ActionKey<()> = ActionKey::unit(ActionId(7222));
const FAIL_OPEN: ActionKey<()> = ActionKey::unit(ActionId(7223));
const REOPEN: ActionKey<()> = ActionKey::unit(ActionId(7224));
const THEME: ActionKey<()> = ActionKey::unit(ActionId(7225));
const HOST_ACTIONS: &[ActionDefinition] = &[
    ADD_A.definition("composition.add-a", "Add A", "Add an independent editor for A", "Composition"),
    ADD_B.definition("composition.add-b", "Add B", "Add an independent editor for B", "Composition"),
    ADD_SUMMARY.definition("composition.add-summary", "Add summary", "Add a passive reusable component", "Composition"),
    FAIL_OPEN.definition("composition.fail-open", "Unavailable service", "Attempt the real constructor through an unavailable port", "Composition"),
    REOPEN.definition("composition.reopen", "Reopen", "Mount a fresh incarnation of the last removed component", "Composition"),
    THEME.definition("composition.theme", "Light / Dark", "Toggle the enclosing application's theme", "Composition"),
];

enum Member {
    Editor(DocumentEditor),
    Readout {
        root:     WidgetHandle<Flex>,
        summary:  Summary,
        session:  SessionId,
        document: DocumentId,
        revision: Option<u64>,
    },
}

impl Member {
    fn session(&self) -> SessionId {
        match self {
            Self::Editor(editor) => editor.session(),
            Self::Readout { session, .. } => *session,
        }
    }
    fn document(&self) -> DocumentId {
        match self {
            Self::Editor(editor) => editor.document(),
            Self::Readout { document, .. } => *document,
        }
    }
    fn root(&self) -> &WidgetHandle<Flex> {
        match self {
            Self::Editor(editor) => editor.root(),
            Self::Readout { root, .. } => root,
        }
    }
    fn revision(&self) -> Option<u64> {
        match self {
            Self::Editor(editor) => editor.last_applied_revision(),
            Self::Readout { revision, .. } => *revision,
        }
    }
}

struct Slot {
    index:  u8,
    member: Member,
}
#[derive(Clone, Copy)]
enum Kind {
    Editor(DocumentId),
    Summary(DocumentId),
}
#[derive(Clone, Copy)]
enum Structural {
    Add(Kind),
    Remove(SessionId),
    Retarget(SessionId),
    Fail,
    Reopen,
}

struct Mounted {
    root:              WidgetHandle<Flex>,
    content:           WidgetHandle<Flex>,
    status:            WidgetHandle<Label>,
    metrics:           WidgetHandle<Label>,
    projected_status:  String,
    projected_metrics: String,
}

/// Application owner. Runtime selection is this host's enum, not a component API.
pub struct CompositionScreen {
    documents:       Documents,
    members:         Vec<Slot>,
    mounted:         Option<Mounted>,
    returning_views: Option<Vec<(u8, Kind)>>,
    definitions:     Vec<ActionDefinition>,
    pending:         VecDeque<Structural>,
    retired:         Option<(u8, Kind)>,
    ledger:          Ledger,
    transport:       Option<Transport>,
    leases:          Vec<Lease>,
    notice:          String,
    actions_dirty:   bool,
}

impl Default for CompositionScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl CompositionScreen {
    pub fn new() -> Self {
        Self {
            documents:       Documents::new(),
            members:         Vec::with_capacity(VIEW_LIMIT),
            mounted:         None,
            returning_views: None,
            definitions:     components::ACTIONS.iter().chain(HOST_ACTIONS).copied().collect(),
            pending:         VecDeque::with_capacity(16),
            retired:         None,
            ledger:          Ledger::new(),
            transport:       None,
            leases:          Vec::with_capacity(model::REQUEST_LIMIT),
            notice:          "Ready".into(),
            actions_dirty:   true,
        }
    }

    fn free_slot(&self) -> Option<u8> {
        (0..VIEW_LIMIT as u8).find(|slot| self.members.iter().all(|member| member.index != *slot))
    }
    fn member(&self, serial: u64) -> Option<&Member> {
        self.members
            .iter()
            .find(|slot| slot.member.session().serial() == serial)
            .map(|slot| &slot.member)
    }

    fn drain_values(&mut self, cx: &ScreenContext<'_>) {
        let output: Vec<_> = self
            .members
            .iter_mut()
            .filter_map(|slot| match &mut slot.member {
                Member::Editor(editor) => editor.drain(cx),
                _ => None,
            })
            .collect();
        for value in output {
            let result = self.documents.accept(value);
            if let Err(error) = result {
                self.notice = format!("Input refused: {error}");
            }
            self.actions_dirty = true;
        }
    }

    fn install(&mut self, cx: &mut ScreenFrameContext<'_>, index: u8, kind: Kind) -> Result<(), String> {
        if self.members.len() >= VIEW_LIMIT || self.members.iter().any(|slot| slot.index == index) {
            return Err("Component capacity reached".into());
        }
        let member = match kind {
            Kind::Editor(document) => {
                let key = DraftKey::new(index).map_err(|error| error.to_string())?;
                let mut editor = DocumentEditor::mount(cx.tree, cx.parent_node, &self.documents, key, document).map_err(|error| error.to_string())?;
                if let Err(error) = editor.bind_actions(cx.app, cx.tree) {
                    return Err(match editor.remove(cx.tree) {
                        Ok(()) | Err(WidgetAccessError::RetiredMount) => {
                            self.documents.retire(editor.session());
                            format!("Action binding refused: {error:?}")
                        }
                        Err(cleanup) => format!("Action binding refused: {error:?}; cleanup refused: {cleanup}"),
                    });
                }
                Member::Editor(editor)
            }
            Kind::Summary(document) => {
                let session = self.documents.open_summary(document).map_err(|error| error.to_string())?;
                let result = (|| {
                    let (root, ()) = mount(cx.tree, cx.parent_node, flex(Flex::column().with_spacing(6.0).with_padding(EdgeInsets::all(10.0)), ()).capture())?;
                    let parent = cx.tree.resolve_widget(&root)?;
                    let summary =
                        match Summary::mount(cx.tree, parent, &format!("Summary {} · {document:?}", session.serial()), "Waiting for committed projection") {
                            Ok(summary) => summary,
                            Err(error) => {
                                cx.tree.remove_node(parent);
                                return Err(components::OpenError::Mount(error));
                            }
                        };
                    let remove = match mount(cx.tree, parent, widget(Button::with_text("Remove summary")).capture()) {
                        Ok(button) => button,
                        Err(error) => {
                            cx.tree.remove_node(parent);
                            return Err(components::OpenError::Mount(error));
                        }
                    };
                    let node = cx.tree.resolve_widget(&remove)?;
                    if let Err(error) =
                        cx.app
                            .bind_action_button(cx.tree, node, ActionExposure::new(components::REMOVE.request(session.serial()), ActionTarget::contextual()))
                    {
                        cx.tree.remove_node(parent);
                        return Err(components::OpenError::Action(error));
                    }
                    Ok(Member::Readout {
                        root,
                        summary,
                        session,
                        document,
                        revision: None,
                    })
                })();
                match result {
                    Ok(member) => member,
                    Err(error) => {
                        self.documents.retire(session);
                        return Err(error.to_string());
                    }
                }
            }
        };
        self.ledger.attach(member.session(), member.document());
        self.members.push(Slot { index, member });
        self.notice = format!("Mounted component in slot {index}; established neighbors retained");
        self.actions_dirty = true;
        Ok(())
    }

    fn remove(&mut self, cx: &mut ScreenContext<'_>, session: SessionId) -> Result<(u8, Kind), String> {
        // All form emissions are consumed before retirement or retargeting.
        self.drain_values(cx);
        let position = self
            .members
            .iter()
            .position(|slot| slot.member.session() == session)
            .ok_or_else(|| "Retired component".to_owned())?;
        let tree = cx.tree.as_deref_mut().ok_or_else(|| "No structural tree is attached".to_owned())?;
        let kind = match &mut self.members[position].member {
            Member::Editor(editor) => {
                let kind = Kind::Editor(editor.document());
                match editor.remove(tree) {
                    Ok(()) | Err(WidgetAccessError::RetiredMount) => (),
                    Err(error) => return Err(error.to_string()),
                }
                kind
            }
            Member::Readout { root, document, .. } => {
                match tree.resolve_widget(root) {
                    Ok(node) => tree.remove_node(node),
                    Err(WidgetAccessError::RetiredMount) => (),
                    Err(error) => return Err(error.to_string()),
                }
                Kind::Summary(*document)
            }
        };
        let slot = self.members.remove(position);
        self.ledger.retire(session);
        self.documents.retire(session);
        self.sync_cancellation();
        self.retired = Some((slot.index, kind));
        self.actions_dirty = true;
        Ok((slot.index, kind))
    }

    fn structural(&mut self, cx: &mut ScreenContext<'_>, intent: Structural) -> Result<(), String> {
        let (index, kind) = match intent {
            Structural::Remove(session) => {
                self.remove(cx, session)?;
                return Ok(());
            }
            Structural::Retarget(session) => {
                let (index, kind) = self.remove(cx, session)?;
                (
                    index,
                    match kind {
                        Kind::Editor(document) => Kind::Editor(document.other()),
                        Kind::Summary(document) => Kind::Summary(document.other()),
                    },
                )
            }
            Structural::Reopen => self.retired.ok_or_else(|| "No retired component".to_owned())?,
            Structural::Add(kind) => (self.free_slot().ok_or_else(|| "Seven components are already mounted".to_owned())?, kind),
            Structural::Fail => {
                let index = self.free_slot().ok_or_else(|| "Seven components are already mounted".to_owned())?;
                let tree = cx.tree.as_deref_mut().ok_or_else(|| "No structural tree".to_owned())?;
                let parent = tree
                    .resolve_widget(&self.mounted.as_ref().ok_or_else(|| "Not mounted".to_owned())?.content)
                    .map_err(|e| e.to_string())?;
                match DocumentEditor::mount(tree, parent, &UnavailableDocuments, DraftKey::new(index).map_err(|e| e.to_string())?, DocumentId::A) {
                    Err(error) => {
                        self.notice = format!("Open refused after candidate installation: {error}");
                        return Ok(());
                    }
                    Ok(mut editor) => {
                        return Err(match editor.remove(tree) {
                            Ok(()) => "Unavailable service unexpectedly admitted an editor".into(),
                            Err(error) => format!("Unavailable service unexpectedly admitted an editor; cleanup refused: {error}"),
                        });
                    }
                }
            }
        };
        let tree = cx.tree.as_deref_mut().ok_or_else(|| "No structural tree".to_owned())?;
        let parent = tree
            .resolve_widget(&self.mounted.as_ref().ok_or_else(|| "Not mounted".to_owned())?.content)
            .map_err(|e| e.to_string())?;
        self.install(
            &mut ScreenFrameContext {
                app: cx.app,
                tree,
                parent_node: parent,
            },
            index,
            kind,
        )
    }

    fn capacity(&self) -> Result<(), Refusal> {
        if self.transport.as_ref().is_none_or(|transport| transport.closed()) {
            return Err(Refusal::RouteClosed);
        }
        if self.leases.len() >= model::REQUEST_LIMIT {
            return Err(Refusal::Busy);
        }
        Ok(())
    }

    fn launch(&mut self, work: Work) {
        let ticket = work.ticket;
        match self.transport.as_ref().ok_or(DispatchError::Closed).and_then(|route| route.submit(work)) {
            Ok(lease) => self.leases.push(lease),
            Err(error) => {
                let failure = match error {
                    DispatchError::Busy => Failure::DispatchBusy,
                    DispatchError::Closed => Failure::RouteClosed,
                };
                self.ledger.admit(Completion { ticket, result: Err(failure) }, &self.documents);
                self.notice = format!("Request {} accepted; dispatch failed: {failure:?}", ticket.serial);
            }
        }
        self.actions_dirty = true;
    }

    fn sync_cancellation(&self) {
        for lease in &self.leases {
            if self.ledger.should_cancel(lease.ticket) {
                lease.cancel();
            }
        }
    }

    fn settle_transport(&mut self) {
        let Some(route) = &self.transport else {
            return;
        };
        let completions = route.drain();
        let changed = !completions.is_empty();
        let mut budget = DRAIN_BUDGET - completions.len();
        for completion in completions {
            let admission = self.ledger.admit(completion, &self.documents);
            self.notice = format!("Request {}: {admission:?}", completion.ticket.serial);
            if let Some(index) = self
                .leases
                .iter()
                .position(|lease| lease.ticket == completion.ticket && lease.terminal_ready() && !self.ledger.is_pending(lease.ticket))
            {
                self.leases.remove(index);
            }
        }
        let mut index = 0;
        while index < self.leases.len() && budget > 0 {
            let lease = &self.leases[index];
            if lease.terminal_ready() && !self.ledger.is_pending(lease.ticket) {
                self.leases.remove(index);
                budget -= 1;
                self.actions_dirty = true;
            } else if let Some(failure) = lease.failure() {
                self.ledger.admit(
                    Completion {
                        ticket: lease.ticket,
                        result: Err(failure),
                    },
                    &self.documents,
                );
                self.leases.remove(index);
                budget -= 1;
                self.actions_dirty = true;
            } else {
                index += 1;
            }
        }
        self.actions_dirty |= changed;
        route.finish_drain(|| {
            self.leases
                .iter()
                .any(|lease| lease.failure().is_some() || (lease.terminal_ready() && !self.ledger.is_pending(lease.ticket)))
        });
    }

    fn project(&mut self, tree: &mut WidgetTree) {
        if let Some(mounted) = &self.mounted
            && let Err(error) = tree.resolve_widget(&mounted.root)
        {
            self.notice = format!("Screen projection refused: {error}");
            return;
        }
        for slot in &mut self.members {
            if let Err(error) = tree.resolve_widget(slot.member.root()) {
                self.notice = format!("Projection refused for session {}: {error}", slot.member.session().serial());
                continue;
            }
            let document = slot.member.document();
            let snapshot = self.documents.snapshot(document);
            let session = slot.member.session();
            let result = match &mut slot.member {
                Member::Editor(editor) => match self.documents.draft(session) {
                    Ok(draft) => {
                        let input_error = self.documents.input_error(session);
                        let conflict = if draft.base_revision != snapshot.revision {
                            format!(" · Conflict: base r{} / committed r{}", draft.base_revision, snapshot.revision)
                        } else {
                            String::new()
                        };
                        let status = self.ledger.describe(session, document);
                        let validation = format!("{}{}", conflict, input_error.map_or_else(String::new, |error| format!(" · Input refused: {error}")));
                        editor.project(
                            tree,
                            &EditorProjection {
                                snapshot,
                                draft,
                                input_error,
                                status,
                                validation,
                            },
                        )
                    }
                    Err(_) => Err(WidgetAccessError::RetiredMount),
                },
                Member::Readout { summary, revision, .. } => {
                    let result = summary.project(
                        tree,
                        &format!("Summary {} · {document:?} · committed r{}", session.serial(), snapshot.revision),
                        &format!("{} bytes · {}", snapshot.text.len(), self.ledger.describe(session, document)),
                    );
                    if result.is_ok() {
                        *revision = Some(snapshot.revision);
                    }
                    result
                }
            };
            if let Err(error) = result {
                self.notice = format!("Projection refused for session {}: {error}", session.serial());
            }
        }
        let text = self.notice.clone();
        if let Some(mounted) = &mut self.mounted
            && mounted.projected_status != text
        {
            if tree
                .update_widget(&mounted.status, |label, effects| {
                    label.set_text(&text);
                    effects.invalidate_layout();
                })
                .is_ok()
            {
                mounted.projected_status = text;
            }
        }
        let current = self
            .members
            .iter()
            .filter(|slot| slot.member.revision() == Some(self.documents.snapshot(slot.member.document()).revision))
            .count();
        let metrics = format!(
            "Views {}/7 · current {} · requests {} · leases {}/8 · results {}/16 · history {}/16 · workers {}/{}",
            self.members.len(),
            current,
            self.ledger.outstanding(),
            self.leases.len(),
            self.transport.as_ref().map_or(0, Transport::pending),
            self.ledger.remembered(),
            self.transport.as_ref().map_or(0, Transport::active_workers),
            self.transport.as_ref().map_or(0, Transport::thread_count)
        );
        if let Some(mounted) = &mut self.mounted
            && mounted.projected_metrics != metrics
        {
            if tree
                .update_widget(&mounted.metrics, |label, effects| {
                    label.set_text(&metrics);
                    effects.invalidate_layout();
                })
                .is_ok()
            {
                mounted.projected_metrics = metrics;
            }
        }
    }

    fn publish_actions(&mut self, cx: &mut ScreenContext<'_>) {
        if std::mem::take(&mut self.actions_dirty) {
            cx.invalidate_actions();
        }
    }

    fn view_argument(request: &ActionRequest) -> Option<u64> {
        [
            components::APPLY,
            components::CANCEL,
            components::PREVIEW,
            components::RETARGET,
            components::REMOVE,
        ]
        .iter()
        .find_map(|key| key.arguments(request).copied())
    }
}

impl Screen for CompositionScreen {
    fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
        self.actions_dirty = true;
        if self.transport.is_some() {
            return;
        }
        let transport = cx.app.ui_waker().map(|waker| Transport::new(move || waker.wake().is_ok()));
        match transport {
            Some(Ok(route)) => self.transport = Some(route),
            Some(Err(error)) => self.notice = format!("Worker startup refused: {error}"),
            None => self.notice = "Native wake unavailable; async commands are refused".into(),
        }
    }

    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let (root, (_, buttons, status, metrics, scroll)) = cx
            .mount(
                flex(
                    Flex::column()
                        .with_padding(EdgeInsets::all(14.0))
                        .with_spacing(10.0)
                        .with_align_items(Alignment::Stretch),
                    (
                        widget(Label::new("Composition · independent components and consumer").with_size(20.0)),
                        flex(
                            Flex::row().with_spacing(6.0).with_wrap(),
                            build(|scope| {
                                let mut buttons = Vec::new();
                                for (caption, key) in [
                                    ("Add A", ADD_A),
                                    ("Add B", ADD_B),
                                    ("Add summary", ADD_SUMMARY),
                                    ("Unavailable service", FAIL_OPEN),
                                    ("Reopen", REOPEN),
                                    ("Light / Dark", THEME),
                                ] {
                                    buttons.push((scope.mount(widget(Button::with_text(caption)).capture())?, key));
                                }
                                Ok(buttons)
                            }),
                        ),
                        widget(Label::new("Ready")).capture(),
                        widget(Label::new("")).capture(),
                        widget(ScrollArea::new_unwired()).with_flex(FlexParams::flexible(1.0)).capture(),
                    ),
                )
                .capture(),
            )
            .expect("authored host root recipes");
        for (button, key) in buttons {
            let node = cx.tree.resolve_widget(&button).expect("new toolbar Button");
            cx.bind_action_button(node, ActionExposure::new(key.request(()), ActionTarget::contextual()))
                .expect("ordinary toolbar action Button");
        }
        let scroll_node = cx.tree.resolve_widget(&scroll).expect("new ScrollArea");
        let (content, ()) = mount(cx.tree, scroll_node, flex(Flex::column().with_spacing(12.0).with_align_items(Alignment::Stretch), ()).capture())
            .expect("authored dynamic parent");
        let content_node = cx.tree.resolve_widget(&content).expect("new dynamic parent");
        cx.tree
            .update_widget(&scroll, |scroll, effects| {
                scroll.wire_content(content_node);
                effects.invalidate_layout();
            })
            .expect("fresh content-role wiring");
        self.mounted = Some(Mounted {
            root,
            content,
            status,
            metrics,
            projected_status: "Ready".into(),
            projected_metrics: String::new(),
        });
        let views = self.returning_views.take().unwrap_or_else(|| {
            vec![
                (0, Kind::Editor(DocumentId::A)),
                (1, Kind::Editor(DocumentId::A)),
                (2, Kind::Summary(DocumentId::B)),
            ]
        });
        for (index, kind) in views {
            let result = self.install(
                &mut ScreenFrameContext {
                    app:         cx.app,
                    tree:        cx.tree,
                    parent_node: content_node,
                },
                index,
                kind,
            );
            if let Err(error) = result {
                self.notice = error;
            }
        }
        self.project(cx.tree);
    }

    fn action_definitions(&self) -> &[ActionDefinition] {
        &self.definitions
    }

    fn evaluate_action(&self, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
        let (current, refusal) = if let Some(serial) = Self::view_argument(request) {
            let Some(member) = self.member(serial) else {
                return ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime);
            };
            let session = member.session();
            if !self.documents.current(session) {
                return ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime);
            }
            if !matches!(member, Member::Editor(_)) && components::REMOVE.arguments(request).is_none() {
                return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
            }
            let refusal = if components::PREVIEW.arguments(request).is_some() {
                self.capacity()
                    .err()
                    .map(|e| format!("{e:?}"))
                    .or_else(|| self.documents.input_error(session).map(|e| e.to_string()))
            } else if components::APPLY.arguments(request).is_some() {
                self.documents.input_error(session).map(|e| e.to_string()).or_else(|| {
                    self.documents.draft(session).ok().and_then(|draft| {
                        (draft.base_revision != self.documents.snapshot(member.document()).revision)
                            .then(|| "Draft revision conflict; Cancel restores current committed text".into())
                    })
                })
            } else if (components::REMOVE.arguments(request).is_some() || components::RETARGET.arguments(request).is_some())
                && (self.pending.len() >= 16
                    || self
                        .pending
                        .iter()
                        .any(|intent| matches!(intent, Structural::Remove(id) | Structural::Retarget(id) if *id == session)))
            {
                Some("A structural request is already pending or its queue is full".into())
            } else {
                None
            };
            (ActionSubject::new(session), refusal)
        } else if let Some(document) = components::ANALYZE.arguments(request) {
            let document = match document {
                0 => DocumentId::A,
                1 => DocumentId::B,
                _ => return ActionClaim::Rejected(ActionRefusal::InvalidRequest),
            };
            let refusal = self
                .capacity()
                .err()
                .map(|e| format!("{e:?}"))
                .or_else(|| (!self.ledger.job_available(document)).then(|| "A document job is already pending".into()));
            (ActionSubject::new(document), refusal)
        } else if HOST_ACTIONS.iter().any(|definition| definition.id == request.id()) {
            let refusal = if THEME.arguments(request).is_some() {
                None
            } else if self.pending.len() >= 16 {
                Some("Structural command capacity reached".into())
            } else if REOPEN.arguments(request).is_some() {
                self.retired.map_or_else(
                    || Some("No retired component".into()),
                    |(index, _)| {
                        self.members
                            .iter()
                            .any(|member| member.index == index)
                            .then(|| "The retired draft slot is occupied".into())
                    },
                )
            } else {
                (self.members.len()
                    + self
                        .pending
                        .iter()
                        .filter(|intent| matches!(intent, Structural::Add(_) | Structural::Reopen))
                        .count()
                    >= VIEW_LIMIT)
                    .then(|| "Seven components are already admitted".into())
            };
            (ActionSubject::new(()), refusal)
        } else {
            return ActionClaim::Absent;
        };
        if subject.is_some_and(|subject| subject != &current) {
            return ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime);
        }
        ActionClaim::present(current, refusal.map_or_else(ActionFacts::enabled, |reason| ActionFacts::disabled(Some(reason))))
    }

    fn execute_action(&mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
        self.drain_values(cx);
        match self.evaluate_action(request, Some(subject)) {
            ActionClaim::Present { facts, .. } if facts.availability == ActionAvailability::Enabled => (),
            ActionClaim::Present { facts, .. } => {
                self.notice = format!("Command refused: {:?}", facts.availability);
                return ActionOutcome::Rejected(ActionRefusal::Disabled(Some(self.notice.clone())));
            }
            ActionClaim::Rejected(error) => return ActionOutcome::Rejected(error),
            ActionClaim::Absent => return ActionOutcome::Rejected(ActionRefusal::Absent),
        }
        let result: Result<(), String> = if let Some(serial) = Self::view_argument(request) {
            let session = self.member(serial).expect("accepted current subject").session();
            if components::APPLY.arguments(request).is_some() {
                self.documents.apply(session).map(|_| ()).map_err(|error| error.to_string())
            } else if components::CANCEL.arguments(request).is_some() {
                self.documents.cancel(session).map_err(|error| error.to_string())
            } else if components::PREVIEW.arguments(request).is_some() {
                let snapshot = self.documents.snapshot(self.member(serial).expect("accepted view").document());
                self.ledger
                    .preview(session, snapshot)
                    .map(|work| {
                        self.sync_cancellation();
                        self.launch(work);
                    })
                    .map_err(|e| format!("{e:?}"))
            } else {
                self.pending.push_back(if components::REMOVE.arguments(request).is_some() {
                    Structural::Remove(session)
                } else {
                    Structural::Retarget(session)
                });
                Ok(())
            }
        } else if let Some(document) = components::ANALYZE.arguments(request) {
            let document = if *document == 0 { DocumentId::A } else { DocumentId::B };
            self.ledger
                .job(self.documents.snapshot(document))
                .map(|work| self.launch(work))
                .map_err(|e| format!("{e:?}"))
        } else if THEME.arguments(request).is_some() {
            cx.toggle_theme();
            Ok(())
        } else {
            self.pending.push_back(if ADD_A.arguments(request).is_some() {
                Structural::Add(Kind::Editor(DocumentId::A))
            } else if ADD_B.arguments(request).is_some() {
                Structural::Add(Kind::Editor(DocumentId::B))
            } else if ADD_SUMMARY.arguments(request).is_some() {
                Structural::Add(Kind::Summary(DocumentId::A))
            } else if FAIL_OPEN.arguments(request).is_some() {
                Structural::Fail
            } else {
                Structural::Reopen
            });
            Ok(())
        };
        self.actions_dirty = true;
        match result {
            Ok(()) => ActionOutcome::Handled,
            Err(error) => {
                self.notice = error;
                ActionOutcome::Rejected(ActionRefusal::Disabled(Some(self.notice.clone())))
            }
        }
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        self.drain_values(cx);
        self.settle_transport();
        while let Some(intent) = self.pending.pop_front() {
            if let Err(error) = self.structural(cx, intent) {
                self.notice = format!("Construction refused: {error}");
            }
            self.actions_dirty = true;
        }
        if let Some(tree) = cx.tree.as_deref_mut() {
            self.project(tree);
        }
        self.publish_actions(cx);
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        self.project(tree);
    }
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }

    fn on_leave(&mut self, cx: &mut ScreenContext<'_>) {
        self.drain_values(cx);
        if self.mounted.is_some() || !self.members.is_empty() {
            self.returning_views = Some(
                self.members
                    .iter()
                    .map(|slot| {
                        let kind = match &slot.member {
                            Member::Editor(editor) => Kind::Editor(editor.document()),
                            Member::Readout { document, .. } => Kind::Summary(*document),
                        };
                        (slot.index, kind)
                    })
                    .collect(),
            );
        }
        // NOTE: AppRoot leaves without a tree and owns the old subtree retirement.
        // These form/session owners end here; document jobs keep the same transport.
        for slot in self.members.drain(..) {
            self.ledger.retire(slot.member.session());
            self.documents.retire(slot.member.session());
        }
        self.sync_cancellation();
        self.pending.clear();
        self.retired = None;
        self.mounted = None;
        self.actions_dirty = true;
    }
}

impl Drop for CompositionScreen {
    fn drop(&mut self) {
        for slot in &self.members {
            self.documents.retire(slot.member.session());
        }
        let transport = self.transport.take();
        for lease in &self.leases {
            lease.cancel();
        }
        drop(transport);
    }
}

pub fn application() -> (AppConfig, CompositionScreen) {
    (AppConfig::new("Composition").with_size(980.0, 760.0), CompositionScreen::new())
}

#[cfg(test)]
mod tests;
