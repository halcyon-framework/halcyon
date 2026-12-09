//! Native consumer of the independent reusable components package.

mod model;
mod runtime;
mod transport;

use halcyon::{
    core::{
        app::{
            ActionBindingError, AppConfig, AppContext, Screen, ScreenContext, ScreenFrameContext, UiWakeHandle, WindowOptions, WindowViewHandle,
            WindowViewStatus,
        },
        composition::{build, flex, remove_mounted_flex, scroll_area, try_mount_flex_under, widget},
        layout::{Alignment, EdgeInsets, FlexParams},
        widget_tree::{WidgetAccessError, WidgetHandle, WidgetTree},
    },
    prelude::{Button, Flex, Label},
    runtime::actions::{
        ActionAvailability, ActionClaim, ActionDefinition, ActionExposure, ActionFacts, ActionId, ActionKey, ActionOutcome, ActionRefusal, ActionRequest,
        ActionSubject, ActionTarget,
    },
};
use halcyon_composition_components::{
    self as components, DocumentEditor, DocumentId, DocumentPort, DraftKey, EditorProjection, SessionId, Summary, TextSchema, UnavailableDocuments, VIEW_LIMIT,
};
use model::Refusal;
use runtime::Runtime;
use std::{collections::VecDeque, rc::Rc};

const ADD_A: ActionKey<()> = ActionKey::unit(ActionId(7220));
const ADD_B: ActionKey<()> = ActionKey::unit(ActionId(7221));
const ADD_SUMMARY: ActionKey<()> = ActionKey::unit(ActionId(7222));
const FAIL_OPEN: ActionKey<()> = ActionKey::unit(ActionId(7223));
const REOPEN: ActionKey<()> = ActionKey::unit(ActionId(7224));
const THEME: ActionKey<()> = ActionKey::unit(ActionId(7225));
const OPEN_WINDOW: ActionKey<()> = ActionKey::unit(ActionId(7226));
const CLOSE_WINDOW: ActionKey<()> = ActionKey::unit(ActionId(7227));
const PUBLISH_A: ActionKey<()> = ActionKey::unit(ActionId(7228));
const HOST_ACTIONS: &[ActionDefinition] = &[
    ADD_A.definition("composition.add-a", "Add A", "Add an independent editor for A", "Composition"),
    ADD_B.definition("composition.add-b", "Add B", "Add an independent editor for B", "Composition"),
    ADD_SUMMARY.definition("composition.add-summary", "Add summary", "Add a passive reusable component", "Composition"),
    FAIL_OPEN.definition("composition.fail-open", "Unavailable service", "Attempt the real constructor through an unavailable port", "Composition"),
    REOPEN.definition("composition.reopen", "Reopen", "Mount a fresh incarnation of the last removed component", "Composition"),
    THEME.definition("composition.theme", "Light / Dark", "Toggle the enclosing application's theme", "Composition"),
    OPEN_WINDOW.definition("composition.open-window", "Open window", "Open the retained secondary composition", "Composition"),
    CLOSE_WINDOW.definition("composition.close-window", "Close window", "Close this secondary or the primary's retained secondary", "Composition"),
    PUBLISH_A.definition("composition.publish-a", "Publish A as read-only", "Publish document A's text schema without discarding drafts", "Composition"),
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Single,
    Primary,
    Secondary,
}

impl Role {
    fn slots(self) -> std::ops::Range<u8> {
        match self {
            Self::Single => 0..7,
            Self::Primary => 0..4,
            Self::Secondary => 4..7,
        }
    }
    fn initial(self) -> Vec<(u8, Kind)> {
        match self {
            Self::Single | Self::Primary => vec![
                (0, Kind::Editor(DocumentId::A)),
                (1, Kind::Editor(DocumentId::A)),
                (2, Kind::Summary(DocumentId::B)),
            ],
            Self::Secondary => vec![(4, Kind::Editor(DocumentId::A)), (5, Kind::Summary(DocumentId::B))],
        }
    }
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
    runtime:            Rc<Runtime>,
    role:               Role,
    secondary:          Option<WindowViewHandle>,
    own_window:         Option<WindowViewHandle>,
    observed_secondary: Option<WindowViewStatus>,
    receipt_wake:       Option<UiWakeHandle>,
    members:            Vec<Slot>,
    mounted:            Option<Mounted>,
    definitions:        Vec<ActionDefinition>,
    pending:            VecDeque<Structural>,
    retired:            Option<(u8, Kind)>,
    notice:             String,
    actions_dirty:      bool,
}

impl Default for CompositionScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl CompositionScreen {
    pub fn new() -> Self {
        Self::with_runtime(Rc::new(Runtime::new()), Role::Single)
    }

    fn with_runtime(runtime: Rc<Runtime>, role: Role) -> Self {
        Self {
            runtime,
            role,
            secondary: None,
            own_window: None,
            observed_secondary: None,
            receipt_wake: None,
            members: Vec::with_capacity(VIEW_LIMIT),
            mounted: None,
            definitions: components::ACTIONS.iter().chain(HOST_ACTIONS).copied().collect(),
            pending: VecDeque::with_capacity(16),
            retired: None,
            notice: "Ready".into(),
            actions_dirty: true,
        }
    }

    fn free_slot(&self) -> Option<u8> {
        self.role.slots().find(|slot| self.members.iter().all(|member| member.index != *slot))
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
            let result = self.runtime.documents.accept(value);
            if let Err(error) = result {
                self.notice = format!("Input refused: {error}");
            }
            self.actions_dirty = true;
        }
    }

    fn install(&mut self, app: &mut AppContext, tree: &mut WidgetTree, parent: &WidgetHandle<Flex>, index: u8, kind: Kind) -> Result<(), String> {
        if !self.role.slots().contains(&index) || self.members.iter().any(|slot| slot.index == index) {
            return Err("Component capacity reached".into());
        }
        let member = match kind {
            Kind::Editor(document) => {
                let key = DraftKey::new(index).map_err(|error| error.to_string())?;
                Member::Editor(Self::construct_editor(app, tree, parent, &self.runtime.documents, key, document)?)
            }
            Kind::Summary(document) => {
                let mut admitted = None;
                let result = (|| {
                    let (root, summary, remove, session) =
                        try_mount_flex_under(tree, parent, Flex::column().with_spacing(6.0).with_padding(EdgeInsets::all(10.0)), |scope, root| {
                            let session = self.runtime.documents.open_summary(document).map_err(components::OpenError::Service)?;
                            admitted = Some(session);
                            let summary =
                                Summary::mount_in(scope, &format!("Summary {} · {document:?}", session.serial()), "Waiting for committed projection")?;
                            let remove = scope.mount(widget(Button::with_text("Remove summary")).capture())?;
                            Ok::<_, components::OpenError>((root, summary, remove, session))
                        })?;

                    if let Err(error) = app.bind_action_button_handle(
                        tree,
                        &remove,
                        ActionExposure::new(components::REMOVE.request(session.serial()), ActionTarget::contextual()),
                    ) {
                        remove_mounted_flex(tree, &root)?;
                        return Err(match error {
                            ActionBindingError::Access(error) => components::OpenError::Access(error),
                            ActionBindingError::Refused(error) => components::OpenError::Action(error),
                        });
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
                        if let Some(session) = admitted {
                            self.runtime.documents.retire(session);
                        }
                        return Err(error.to_string());
                    }
                }
            }
        };
        self.publish_member(index, member);
        Ok(())
    }

    fn construct_editor(
        app: &mut AppContext,
        tree: &mut WidgetTree,
        parent: &WidgetHandle<Flex>,
        port: &impl DocumentPort,
        key: DraftKey,
        document: DocumentId,
    ) -> Result<DocumentEditor, String> {
        let mut editor = DocumentEditor::mount_under(tree, parent, port, key, document).map_err(|error| error.to_string())?;
        if let Err(error) = editor.bind_actions(app, tree) {
            return Err(match editor.remove(tree) {
                Ok(()) | Err(WidgetAccessError::RetiredMount) => {
                    port.retire(editor.session());
                    format!("Action binding refused: {error:?}")
                }
                Err(cleanup) => format!("Action binding refused: {error:?}; cleanup refused: {cleanup}"),
            });
        }
        Ok(editor)
    }

    fn publish_member(&mut self, index: u8, member: Member) {
        self.runtime.attach(member.session(), member.document());
        self.members.push(Slot { index, member });
        self.save_selection();
        self.notice = format!("Mounted component in slot {index}; established neighbors retained");
        self.actions_dirty = true;
    }

    fn retarget(&mut self, cx: &mut ScreenContext<'_>, session: SessionId) -> Result<(), String> {
        self.drain_values(cx);
        let (index, key, document, previous) = self
            .members
            .iter()
            .find_map(|slot| match &slot.member {
                Member::Editor(editor) if editor.session() == session => {
                    Some((slot.index, editor.draft_key(), editor.document().other(), editor.root().clone()))
                }
                _ => None,
            })
            .ok_or_else(|| "Retired editor".to_owned())?;
        let documents = self.runtime.documents.clone();
        let port = documents.retarget(session, key, document);
        let parent = self.mounted.as_ref().ok_or_else(|| "Not mounted".to_owned())?.content.clone();
        let mut candidate = {
            let tree = cx.tree.as_deref_mut().ok_or_else(|| "No structural tree".to_owned())?;
            Self::construct_editor(cx.app, tree, &parent, &port, key, document)?
        };
        let result: Result<(), String> = (|| {
            let tree = cx.tree.as_deref().ok_or_else(|| "No structural tree".to_owned())?;
            tree.resolve_widget(&previous).map_err(|error| error.to_string())?;
            tree.resolve_widget(candidate.root()).map_err(|error| error.to_string())?;
            let prepared = port.ready(candidate.session()).map_err(|error| error.to_string())?;
            self.remove(cx, session)?;
            prepared.publish();
            Ok(())
        })();
        if let Err(error) = result {
            let tree = cx.tree.as_deref_mut().ok_or_else(|| "No structural tree for candidate cleanup".to_owned())?;
            return Err(match candidate.remove(tree) {
                Ok(()) | Err(WidgetAccessError::RetiredMount) => error,
                Err(cleanup) => format!("{error}; candidate cleanup refused: {cleanup}"),
            });
        }
        self.publish_member(index, Member::Editor(candidate));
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
                match remove_mounted_flex(tree, root) {
                    Ok(()) | Err(WidgetAccessError::RetiredMount) => (),
                    Err(error) => return Err(error.to_string()),
                }
                Kind::Summary(*document)
            }
        };
        let slot = self.members.remove(position);
        self.runtime.retire(session);
        self.sync_cancellation();
        self.retired = Some((slot.index, kind));
        self.save_selection();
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
                return self.retarget(cx, session);
            }
            Structural::Reopen => self.retired.ok_or_else(|| "No retired component".to_owned())?,
            Structural::Add(kind) => (self.free_slot().ok_or_else(|| "Seven components are already mounted".to_owned())?, kind),
            Structural::Fail => {
                let index = self.free_slot().ok_or_else(|| "Seven components are already mounted".to_owned())?;
                let tree = cx.tree.as_deref_mut().ok_or_else(|| "No structural tree".to_owned())?;
                let parent = self.mounted.as_ref().ok_or_else(|| "Not mounted".to_owned())?.content.clone();
                match DocumentEditor::mount_under(tree, &parent, &UnavailableDocuments, DraftKey::new(index).map_err(|e| e.to_string())?, DocumentId::A) {
                    Err(error) => {
                        self.notice = match error {
                            components::OpenError::Service(_) => format!("Open refused after candidate installation: {error}"),
                            _ => format!("Open refused: {error}"),
                        };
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
        let parent = self.mounted.as_ref().ok_or_else(|| "Not mounted".to_owned())?.content.clone();
        self.install(cx.app, tree, &parent, index, kind)
    }

    fn capacity(&self) -> Result<(), Refusal> {
        self.runtime.capacity()
    }

    fn sync_cancellation(&self) {
        self.runtime.sync_cancellation();
    }

    fn settle_transport(&mut self) {
        if let Some(notice) = self.runtime.settle() {
            self.notice = notice;
        }
        self.actions_dirty |= self.runtime.take_change(self.role);
    }

    fn save_selection(&self) {
        self.runtime.save_selection(
            self.role,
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

    fn can_open(status: Option<&WindowViewStatus>) -> bool {
        status.is_none_or(|status| matches!(status, WindowViewStatus::Closed | WindowViewStatus::Failed(_)))
    }

    fn observe_windows(&mut self) -> bool {
        let status = self.secondary.as_ref().map(WindowViewHandle::status);
        if status == self.observed_secondary {
            return false;
        }
        self.notice = format!("Secondary: {status:?}");
        self.observed_secondary = status;
        self.actions_dirty = true;
        true
    }

    fn reconcile_fields(&mut self, tree: &mut WidgetTree) {
        for slot in &mut self.members {
            if let Member::Editor(editor) = &mut slot.member {
                let schema = self.runtime.documents.text_schema(editor.document());
                let snapshot = self.runtime.documents.snapshot(editor.document());
                match editor.reconcile_text_schema(tree, schema, &snapshot) {
                    Ok(changed) => self.actions_dirty |= changed,
                    Err(error) => self.notice = format!("Field reconciliation refused for session {}: {error}", editor.session().serial()),
                }
            }
        }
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
            if let Member::Editor(editor) = &slot.member
                && editor.text_schema() != self.runtime.documents.text_schema(document)
            {
                continue;
            }
            let snapshot = self.runtime.documents.snapshot(document);
            let session = slot.member.session();
            let result = match &mut slot.member {
                Member::Editor(editor) => match self.runtime.documents.draft(session) {
                    Ok(draft) => {
                        let input_error = self.runtime.documents.input_error(session);
                        let conflict = if draft.base_revision != snapshot.revision {
                            format!(" · Conflict: base r{} / committed r{}", draft.base_revision, snapshot.revision)
                        } else {
                            String::new()
                        };
                        let status = self.runtime.ledger.borrow().describe(session, document);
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
                    let analysis = self.runtime.ledger.borrow().describe(session, document);
                    let result = summary.project(
                        tree,
                        &format!("Summary {} · {document:?} · committed r{}", session.serial(), snapshot.revision),
                        &format!("{} bytes · {analysis}", snapshot.text.len()),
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
            .filter(|slot| slot.member.revision() == Some(self.runtime.documents.snapshot(slot.member.document()).revision))
            .count();
        let metrics = self.runtime.metrics(self.members.len(), self.role.slots().len(), current);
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
        self.own_window = cx.window();
        self.receipt_wake = cx.app.ui_waker();
        if let Some(notice) = self.runtime.ensure_transport(self.receipt_wake.clone()) {
            self.notice = notice;
        }
    }

    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let (root, (_, buttons, status, metrics, (content, ()))) = cx
            .mount(
                flex(
                    Flex::column()
                        .with_padding(EdgeInsets::all(14.0))
                        .with_spacing(10.0)
                        .with_align_items(Alignment::Stretch),
                    (
                        widget(
                            Label::new(match self.role {
                                Role::Single => "Composition · independent components and consumer",
                                Role::Primary => "Window composition · primary",
                                Role::Secondary => "Composition · secondary",
                            })
                            .with_size(20.0),
                        ),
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
                                if self.role == Role::Primary {
                                    buttons.push((scope.mount(widget(Button::with_text("Open window")).capture())?, OPEN_WINDOW));
                                }
                                if self.role == Role::Secondary {
                                    buttons.push((scope.mount(widget(Button::with_text("Publish A as read-only")).capture())?, PUBLISH_A));
                                }
                                if self.role != Role::Single {
                                    buttons.push((scope.mount(widget(Button::with_text("Close window")).capture())?, CLOSE_WINDOW));
                                }
                                Ok(buttons)
                            }),
                        ),
                        widget(Label::new("Ready")).capture(),
                        widget(Label::new("")).capture(),
                        scroll_area(flex(Flex::column().with_spacing(12.0).with_align_items(Alignment::Stretch), ()).capture())
                            .with_flex(FlexParams::flexible(1.0)),
                    ),
                )
                .capture(),
            )
            .expect("authored host root recipes");
        for (button, key) in buttons {
            cx.app
                .bind_action_button_handle(cx.tree, &button, ActionExposure::new(key.request(()), ActionTarget::contextual()))
                .expect("ordinary toolbar action Button");
        }
        self.mounted = Some(Mounted {
            root,
            content: content.clone(),
            status,
            metrics,
            projected_status: "Ready".into(),
            projected_metrics: String::new(),
        });
        let views = self.runtime.selection(self.role);
        for (index, kind) in views {
            let result = self.install(cx.app, cx.tree, &content, index, kind);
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
            if !self.runtime.documents.current(session) {
                return ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime);
            }
            if !matches!(member, Member::Editor(_)) && components::REMOVE.arguments(request).is_none() {
                return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
            }
            let refusal = if components::PREVIEW.arguments(request).is_some() {
                self.capacity().err().map(|e| format!("{e:?}")).or_else(|| {
                    (self.runtime.documents.text_schema(member.document()) == TextSchema::Editable)
                        .then(|| self.runtime.documents.input_error(session).map(|e| e.to_string()))
                        .flatten()
                })
            } else if components::APPLY.arguments(request).is_some() {
                if self.runtime.documents.text_schema(member.document()) == TextSchema::Published {
                    Some("Published text is read-only; Apply cannot commit this draft".into())
                } else {
                    self.runtime.documents.input_error(session).map(|e| e.to_string()).or_else(|| {
                        self.runtime.documents.draft(session).ok().and_then(|draft| {
                            (draft.base_revision != self.runtime.documents.snapshot(member.document()).revision)
                                .then(|| "Draft revision conflict; Cancel restores current committed text".into())
                        })
                    })
                }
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
                .or_else(|| (!self.runtime.ledger.borrow().job_available(document)).then(|| "A document job is already pending".into()));
            (ActionSubject::new(document), refusal)
        } else if PUBLISH_A.arguments(request).is_some() {
            if self.role != Role::Secondary {
                return ActionClaim::Absent;
            }

            (
                ActionSubject::new(DocumentId::A),
                (self.runtime.documents.text_schema(DocumentId::A) == TextSchema::Published).then(|| "A's text schema is already published".into()),
            )
        } else if HOST_ACTIONS.iter().any(|definition| definition.id == request.id()) {
            let refusal = if OPEN_WINDOW.arguments(request).is_some() {
                if self.role != Role::Primary {
                    return ActionClaim::Absent;
                }
                (!Self::can_open(self.secondary.as_ref().map(WindowViewHandle::status).as_ref())).then(|| "The secondary is queued, mounted or closing".into())
            } else if CLOSE_WINDOW.arguments(request).is_some() {
                let target = if self.role == Role::Primary { self.secondary.as_ref() } else { self.own_window.as_ref() };
                if self.role == Role::Single {
                    return ActionClaim::Absent;
                }
                target
                    .filter(|window| matches!(window.status(), WindowViewStatus::Queued | WindowViewStatus::Mounted | WindowViewStatus::Closing { .. }))
                    .is_none()
                    .then(|| "No live secondary window".into())
            } else if THEME.arguments(request).is_some() {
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
                    >= self.role.slots().len())
                .then(|| "This window's component slots are already admitted".into())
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
                self.runtime.documents.apply(session).map(|_| ()).map_err(|error| error.to_string())
            } else if components::CANCEL.arguments(request).is_some() {
                self.runtime.documents.cancel(session).map_err(|error| error.to_string())
            } else if components::PREVIEW.arguments(request).is_some() {
                let document = self.member(serial).expect("accepted view").document();
                self.runtime
                    .preview(session, document)
                    .map(|notice| {
                        if let Some(notice) = notice {
                            self.notice = notice;
                        }
                    })
                    .map_err(|error| format!("{error:?}"))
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
            self.runtime
                .job(document)
                .map(|notice| {
                    if let Some(notice) = notice {
                        self.notice = notice;
                    }
                })
                .map_err(|error| format!("{error:?}"))
        } else if PUBLISH_A.arguments(request).is_some() {
            self.runtime
                .documents
                .publish_text_schema(DocumentId::A)
                .map(|snapshot| self.notice = format!("Published A text as read-only at r{}; local fields reconcile at settlement", snapshot.revision))
                .map_err(|error| error.to_string())
        } else if OPEN_WINDOW.arguments(request).is_some() {
            let screen = Self::with_runtime(Rc::clone(&self.runtime), Role::Secondary);
            match cx.open_window(WindowOptions::new("Composition - secondary", 820, 640), screen) {
                Ok(window) => {
                    self.secondary = Some(window);
                    self.observe_windows();
                    Ok(())
                }
                Err(error) => {
                    let reason = format!("Window open refused: {:?}", error.kind());
                    let (_, returned_screen) = error.into_parts();
                    drop(returned_screen);
                    Err(reason)
                }
            }
        } else if CLOSE_WINDOW.arguments(request).is_some() {
            let target = if self.role == Role::Primary { self.secondary.clone() } else { self.own_window.clone() };
            match target {
                Some(target) => cx.request_window_close(&target).map_err(|error| format!("Window close refused: {error:?}")),
                None => Err("No bound secondary window".into()),
            }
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
        self.runtime.changed();
        if PUBLISH_A.arguments(request).is_some() && result.is_ok() {
            match self.receipt_wake.as_ref().map(UiWakeHandle::wake) {
                Some(Ok(())) => (),
                Some(Err(error)) => self.notice.push_str(&format!("; peer wake refused: {error}")),
                None => self.notice.push_str("; peer wake unavailable"),
            }
        }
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
        self.observe_windows();
        while let Some(intent) = self.pending.pop_front() {
            if let Err(error) = self.structural(cx, intent) {
                self.notice = format!("Construction refused: {error}");
            }
            self.actions_dirty = true;
        }
        if let Some(tree) = cx.tree.as_deref_mut() {
            self.reconcile_fields(tree);
            self.project(tree);
        }
        self.publish_actions(cx);
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        if self.observe_windows()
            && let Some(wake) = self.receipt_wake.as_ref()
            && let Err(error) = wake.wake()
        {
            self.notice = format!("Receipt action refresh refused: {error}");
            self.receipt_wake = None;
        }
        self.project(tree);
    }
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }

    fn on_leave(&mut self, cx: &mut ScreenContext<'_>) {
        self.receipt_wake = None;
        self.drain_values(cx);
        if self.mounted.is_some() || !self.members.is_empty() {
            self.save_selection();
        }
        // NOTE: AppRoot can leave without a tree; it owns subtree retirement.
        for slot in self.members.drain(..) {
            self.runtime.retire(slot.member.session());
        }
        self.pending.clear();
        self.retired = None;
        self.mounted = None;
        self.actions_dirty = true;
    }
}

impl Drop for CompositionScreen {
    fn drop(&mut self) {
        for slot in &self.members {
            self.runtime.retire(slot.member.session());
        }
    }
}

pub fn application() -> (AppConfig, CompositionScreen) {
    (AppConfig::new("Composition").with_size(980.0, 760.0), CompositionScreen::new())
}

/// Two retained native windows sharing one document/job owner.
pub fn window_application() -> (AppConfig, CompositionScreen) {
    (AppConfig::new("Window composition").with_size(980.0, 760.0), CompositionScreen::with_runtime(Rc::new(Runtime::new()), Role::Primary))
}

#[cfg(test)]
mod tests;
