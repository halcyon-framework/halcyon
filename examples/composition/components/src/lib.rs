//! Ordinary reusable composition objects over the current Halcyon source API.
//! The containing Screen supplies construction/settlement and retires each root.
//!
//! ```
//! use halcyon::core::widget_tree::WidgetTree;
//! use halcyon::prelude::Flex;
//! use halcyon_composition_components::Summary;
//! let mut tree = WidgetTree::new();
//! let parent = tree.create_root(Box::new(Flex::column()), None, 0);
//! let mut summary = Summary::mount(&mut tree, parent, "Document", "Ready")?;
//! summary.project(&mut tree, "Document", "Applied")?;
//! summary.remove(&mut tree)?;
//! assert_eq!(tree.iter_nodes().count(), 1);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod documents;
pub use documents::*;

use halcyon::{
    core::{
        app::{ActionBindingError, AppContext, ScreenContext},
        composition::{MountError, MountScope, ReplaceError, flex, replace_single_child, try_mount_flex, try_mount_flex_under, widget},
        layout::{Alignment, EdgeInsets},
        widget_tree::{NodeId, WidgetAccessError, WidgetHandle, WidgetTree},
    },
    model::form_binder::{FormBinder, ValueSlot, ValueWriter},
    prelude::{Button, Flex, Label, TextField},
    runtime::actions::{ActionDefinition, ActionExposure, ActionId, ActionKey, ActionRefusal, ActionSchema, ActionTarget},
};
use std::fmt;

const SESSION: ActionSchema = ActionSchema {
    name:    "composition.session",
    version: 1,
};
const DOCUMENT: ActionSchema = ActionSchema {
    name:    "composition.document",
    version: 1,
};
pub const APPLY: ActionKey<u64> = ActionKey::parameterized(ActionId(7201), SESSION);
pub const CANCEL: ActionKey<u64> = ActionKey::parameterized(ActionId(7202), SESSION);
pub const PREVIEW: ActionKey<u64> = ActionKey::parameterized(ActionId(7203), SESSION);
pub const ANALYZE: ActionKey<u64> = ActionKey::parameterized(ActionId(7204), DOCUMENT);
pub const RETARGET: ActionKey<u64> = ActionKey::parameterized(ActionId(7205), SESSION);
pub const REMOVE: ActionKey<u64> = ActionKey::parameterized(ActionId(7206), SESSION);
pub const ACTIONS: &[ActionDefinition] = &[
    APPLY.definition("composition.apply", "Apply", "Commit this draft at its captured revision", "Composition"),
    CANCEL.definition("composition.cancel", "Cancel", "Restore this draft from current committed text", "Composition"),
    PREVIEW.definition("composition.preview", "Preview", "Replace this view's preview", "Composition"),
    ANALYZE.definition("composition.analyze", "Analyze document", "Start document-owned analysis", "Composition"),
    RETARGET.definition("composition.retarget", "Retarget", "Preserve this draft and open the other document", "Composition"),
    REMOVE.definition("composition.remove", "Remove", "Settle and retire this component", "Composition"),
];

/// A two-widget readout. It requires no document service, registry or worker.
pub struct Summary {
    root:      WidgetHandle<Flex>,
    title:     WidgetHandle<Label>,
    value:     WidgetHandle<Label>,
    projected: (String, String),
}

impl Summary {
    pub fn mount(tree: &mut WidgetTree, parent: NodeId, title: &str, value: &str) -> Result<Self, MountError> {
        try_mount_flex(tree, parent, Self::layout(), |scope, root| Self::mount_values(scope, root, title, value))
    }

    pub fn mount_in(scope: &mut MountScope<'_>, title: &str, value: &str) -> Result<Self, MountError> {
        scope.try_mount_flex(Self::layout(), |scope, root| Self::mount_values(scope, root, title, value))
    }

    fn layout() -> Flex {
        Flex::column().with_spacing(4.0).with_align_items(Alignment::Stretch)
    }

    fn mount_values(scope: &mut MountScope<'_>, root: WidgetHandle<Flex>, title: &str, value: &str) -> Result<Self, MountError> {
        let heading = scope.mount(widget(Label::new(title)).capture())?;
        let detail = scope.mount(widget(Label::new(value)).capture())?;
        Ok(Self {
            root,
            title: heading,
            value: detail,
            projected: (title.into(), value.into()),
        })
    }

    pub fn root(&self) -> &WidgetHandle<Flex> {
        &self.root
    }

    pub fn project(&mut self, tree: &mut WidgetTree, title: &str, value: &str) -> Result<(), WidgetAccessError> {
        tree.resolve_widget(&self.root)?;
        for (handle, old, next) in [(&self.title, &mut self.projected.0, title), (&self.value, &mut self.projected.1, value)] {
            if old != next {
                tree.update_widget(handle, |label, effects| {
                    label.set_text(next);
                    effects.invalidate_layout();
                })?;
                *old = next.into();
            }
        }
        Ok(())
    }

    /// A checked refusal preserves this owner so the correct tree can retry.
    pub fn remove(&mut self, tree: &mut WidgetTree) -> Result<(), WidgetAccessError> {
        let root = tree.resolve_widget(&self.root)?;
        tree.remove_node(root);
        Ok(())
    }
}

#[derive(Debug)]
pub enum OpenError {
    Mount(MountError),
    Service(DocumentError),
    Access(WidgetAccessError),
    Action(ActionRefusal),
    InvalidFieldSlot,
}
impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for OpenError {}
impl From<MountError> for OpenError {
    fn from(e: MountError) -> Self {
        Self::Mount(e)
    }
}
impl From<WidgetAccessError> for OpenError {
    fn from(e: WidgetAccessError) -> Self {
        Self::Access(e)
    }
}

impl From<ReplaceError> for OpenError {
    fn from(e: ReplaceError) -> Self {
        match e {
            ReplaceError::Access(e) => Self::Access(e),
            ReplaceError::InvalidSlot => Self::InvalidFieldSlot,
            ReplaceError::Mount(e) => Self::Mount(e),
        }
    }
}

#[derive(Clone)]
pub struct EditorProjection {
    pub snapshot:    Snapshot,
    pub draft:       Draft,
    pub input_error: Option<DocumentError>,
    pub status:      String,
    pub validation:  String,
}

/// Owned text ingress for this exact form incarnation. Widgets and external
/// adapters use the same emission port; only later Screen settlement commits it.
/// Keeping an old port never addresses a newly mounted editor's store.
#[derive(Clone)]
pub struct DraftInput {
    writer: ValueWriter<String>,
}

impl DraftInput {
    pub fn emit(&self, text: String) {
        self.writer.set(text);
    }
}

enum TextPresentation {
    Editable(WidgetHandle<TextField>),
    Published(WidgetHandle<Label>),
}

struct PendingSession<'a, P: DocumentPort> {
    port:    &'a P,
    session: Option<EditorSession>,
}

impl<'a, P: DocumentPort> PendingSession<'a, P> {
    fn new(port: &'a P, session: EditorSession) -> Self {
        Self { port, session: Some(session) }
    }

    fn session(&self) -> &EditorSession {
        self.session.as_ref().expect("admitted session not yet transferred")
    }

    fn into_session(mut self) -> EditorSession {
        self.session.take().expect("admitted session transferred exactly once")
    }
}

impl<P: DocumentPort> Drop for PendingSession<'_, P> {
    fn drop(&mut self) {
        if let Some(session) = self.session.take() {
            self.port.retire(session.id);
        }
    }
}

struct AdmittedSummary<'a, P: DocumentPort> {
    summary: Summary,
    pending: PendingSession<'a, P>,
}

/// A document editor contains a Summary composition object; neither exposes
/// private child handles. The host owns the document port and action provider.
pub struct DocumentEditor {
    root:            WidgetHandle<Flex>,
    summary:         Summary,
    text_slot:       WidgetHandle<Flex>,
    input:           TextPresentation,
    status:          WidgetHandle<Label>,
    validation:      WidgetHandle<Label>,
    buttons:         Vec<(WidgetHandle<Button>, ActionKey<u64>, u64)>,
    session:         EditorSession,
    binder:          FormBinder,
    text:            ValueSlot<String>,
    displayed:       String,
    input_dirty:     bool,
    status_text:     String,
    validation_text: String,
    revision:        Option<u64>,
}

impl DocumentEditor {
    pub fn mount(tree: &mut WidgetTree, parent: NodeId, port: &impl DocumentPort, key: DraftKey, document: DocumentId) -> Result<Self, OpenError> {
        try_mount_flex(tree, parent, Self::layout(), |scope, root| Self::assemble(scope, root, port, key, document))
    }

    /// Mount beneath the exact live Flex, qualifying phase and parent before
    /// service admission. Shares ordinary construction and app-owned session cleanup.
    pub fn mount_under(
        tree: &mut WidgetTree,
        parent: &WidgetHandle<Flex>,
        port: &impl DocumentPort,
        key: DraftKey,
        document: DocumentId,
    ) -> Result<Self, OpenError> {
        try_mount_flex_under(tree, parent, Self::layout(), |scope, root| Self::assemble(scope, root, port, key, document))
    }

    fn layout() -> Flex {
        Flex::column()
            .with_spacing(7.0)
            .with_padding(EdgeInsets::all(10.0))
            .with_align_items(Alignment::Stretch)
    }

    fn assemble(
        scope: &mut MountScope<'_>,
        root: WidgetHandle<Flex>,
        port: &impl DocumentPort,
        key: DraftKey,
        document: DocumentId,
    ) -> Result<Self, OpenError> {
        let AdmittedSummary { summary, pending } = scope.try_mount_flex(Summary::layout(), |summary_scope, summary_root| {
            let pending = PendingSession::new(port, port.open(key, document).map_err(OpenError::Service)?);
            let session = pending.session();
            let summary = Summary::mount_values(
                summary_scope,
                summary_root,
                &format!("Editor {} · {:?} · draft {}", session.id.serial(), session.document, session.key.slot()),
                &format!("Committed revision {}", session.snapshot.revision),
            )?;
            Ok::<_, OpenError>(AdmittedSummary { summary, pending })
        })?;
        let session = pending.session();
        let schema = port.text_schema(document);
        let binder = FormBinder::new();
        let text = binder.slot();
        let (text_slot, (input, displayed)) = scope.mount(
            flex(
                Flex::column().with_align_items(Alignment::Stretch),
                halcyon::core::composition::build(|text_scope| match schema {
                    TextSchema::Editable => {
                        let input_port = DraftInput { writer: text.writer() };
                        let mut input = TextField::new().with_text(&session.draft.text);
                        input.set_on_change(move |value| input_port.emit(value.to_owned()));
                        Ok((TextPresentation::Editable(text_scope.mount(widget(input).capture())?), session.draft.text.clone()))
                    }
                    TextSchema::Published => {
                        let caption = format!("Published text: {}", session.snapshot.text);
                        Ok((TextPresentation::Published(text_scope.mount(widget(Label::new(&caption)).capture())?), caption))
                    }
                }),
            )
            .capture(),
        )?;
        let (_, buttons) = scope.mount(
            flex(
                Flex::row().with_spacing(6.0).with_wrap(),
                halcyon::core::composition::build(|buttons_scope| {
                    let mut buttons = Vec::new();
                    for (caption, key) in [
                        ("Apply", APPLY),
                        ("Cancel", CANCEL),
                        ("Preview", PREVIEW),
                        ("Analyze document", ANALYZE),
                        ("Retarget", RETARGET),
                        ("Remove", REMOVE),
                    ] {
                        let argument = if key.id() == ANALYZE.id() { session.document as u64 } else { session.id.serial() };
                        buttons.push((buttons_scope.mount(widget(Button::with_text(caption)).capture())?, key, argument));
                    }
                    Ok(buttons)
                }),
            )
            .capture(),
        )?;
        let status_text = "Ready · independent local draft".to_owned();
        let status = scope.mount(widget(Label::new(&status_text)).capture())?;
        let validation = scope.mount(widget(Label::new("")).capture())?;

        Ok(Self {
            root,
            summary,
            text_slot,
            input,
            status,
            validation,
            buttons,
            session: pending.into_session(),
            binder,
            text,
            displayed,
            input_dirty: false,
            status_text,
            validation_text: String::new(),
            revision: None,
        })
    }

    /// Bind the ordinary component commands before publishing its construction.
    pub fn bind_actions(&self, app: &mut AppContext, tree: &mut WidgetTree) -> Result<(), ActionRefusal> {
        for (handle, key, argument) in &self.buttons {
            app.bind_action_button_handle(tree, handle, ActionExposure::new(key.request(*argument), ActionTarget::contextual()))
                .map_err(|error| match error {
                    ActionBindingError::Access(_) => ActionRefusal::ObsoleteLifetime,
                    ActionBindingError::Refused(error) => error,
                })?;
        }
        Ok(())
    }

    pub fn root(&self) -> &WidgetHandle<Flex> {
        &self.root
    }
    pub fn session(&self) -> SessionId {
        self.session.id
    }
    pub fn document(&self) -> DocumentId {
        self.session.document
    }
    pub fn draft_key(&self) -> DraftKey {
        self.session.key
    }
    pub fn last_applied_revision(&self) -> Option<u64> {
        self.revision
    }
    pub fn input(&self) -> DraftInput {
        DraftInput { writer: self.text.writer() }
    }

    pub fn text_schema(&self) -> TextSchema {
        match self.input {
            TextPresentation::Editable(_) => TextSchema::Editable,
            TextPresentation::Published(_) => TextSchema::Published,
        }
    }

    pub fn reconcile_text_schema(&mut self, tree: &mut WidgetTree, schema: TextSchema, snapshot: &Snapshot) -> Result<bool, OpenError> {
        if snapshot.document != self.document() {
            return Err(OpenError::Service(DocumentError::WrongSubject));
        }
        if schema == self.text_schema() {
            return Ok(false);
        }

        let TextPresentation::Editable(previous) = &self.input else {
            return Err(OpenError::Service(DocumentError::SchemaReadOnly));
        };
        let caption = format!("Published text: {}", snapshot.text);
        let candidate = replace_single_child(tree, &self.root, &self.text_slot, previous, widget(Label::new(&caption)).capture())?;

        self.input = TextPresentation::Published(candidate);
        self.displayed = caption;
        self.input_dirty = false;
        Ok(true)
    }

    pub fn drain(&mut self, cx: &ScreenContext<'_>) -> Option<DraftOutput> {
        let mut pending = None;
        // NOTE: The slot and writer belong to this incarnation's own binder.
        self.binder.bind(cx, |values| pending = values.take(&self.text).expect("same editor form"));
        self.input_dirty |= pending.is_some();
        pending.map(|text| DraftOutput {
            session: self.session.id,
            document: self.session.document,
            key: self.session.key,
            text,
        })
    }

    pub fn project(&mut self, tree: &mut WidgetTree, value: &EditorProjection) -> Result<(), WidgetAccessError> {
        tree.resolve_widget(&self.root)?;
        let title = format!("Editor {} · {:?} · draft {}", self.session.id.serial(), self.session.document, self.session.key.slot());
        self.summary
            .project(tree, &title, &format!("Committed r{} · draft base r{}", value.snapshot.revision, value.draft.base_revision))?;
        if let TextPresentation::Editable(input) = &self.input
            && value.input_error.is_none()
            && (self.input_dirty || self.displayed != value.draft.text)
        {
            tree.update_widget(input, |input, effects| {
                if input.text() != value.draft.text {
                    input.set_text(&value.draft.text);
                    effects.invalidate_layout();
                }
            })?;
            self.displayed = value.draft.text.clone();
            self.input_dirty = false;
        }
        if let TextPresentation::Published(label) = &self.input {
            let caption = format!("Published text: {}", value.snapshot.text);
            if self.displayed != caption {
                tree.update_widget(label, |label, effects| {
                    label.set_text(&caption);
                    effects.invalidate_layout();
                })?;
                self.displayed = caption;
            }
            self.input_dirty = false;
        }
        if self.status_text != value.status {
            tree.update_widget(&self.status, |label, effects| {
                label.set_text(&value.status);
                effects.invalidate_layout();
            })?;
            self.status_text = value.status.clone();
        }
        let validation = if self.text_schema() == TextSchema::Published && value.draft.text != value.snapshot.text.as_ref() {
            let mut chars = value.draft.text.chars();
            let preview: String = chars.by_ref().take(120).collect();
            let ellipsis = if chars.next().is_some() { "…" } else { "" };
            format!("Unsaved draft (base r{}): {preview}{ellipsis}{}", value.draft.base_revision, value.validation)
        } else {
            value.validation.clone()
        };
        if self.validation_text != validation {
            tree.update_widget(&self.validation, |label, effects| {
                label.set_text(&validation);
                effects.invalidate_layout();
            })?;
            self.validation_text = validation;
        }
        self.revision = Some(value.snapshot.revision);
        Ok(())
    }

    /// Settle output at the Screen boundary first; this removes only its UI subtree.
    /// The caller retires the service session and its view-owned work separately.
    /// A checked refusal keeps this object and all of its cleanup ownership.
    pub fn remove(&mut self, tree: &mut WidgetTree) -> Result<(), WidgetAccessError> {
        let root = tree.resolve_widget(&self.root)?;
        tree.remove_node(root);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
