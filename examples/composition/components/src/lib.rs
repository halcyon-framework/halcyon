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
        app::{AppContext, ScreenContext},
        composition::{MountError, flex, mount, widget},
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
        let (root, (heading, detail)) = mount(
            tree,
            parent,
            flex(
                Flex::column().with_spacing(4.0).with_align_items(Alignment::Stretch),
                (widget(Label::new(title)).capture(), widget(Label::new(value)).capture()),
            )
            .capture(),
        )?;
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

struct Candidate {
    root:    WidgetHandle<Flex>,
    opening: WidgetHandle<Label>,
}

enum TextPresentation {
    Editable(WidgetHandle<TextField>),
    Published(WidgetHandle<Label>),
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
        let candidate = Self::begin(tree, parent)?;
        Self::finish(tree, port, key, document, candidate)
    }

    fn begin(tree: &mut WidgetTree, parent: NodeId) -> Result<Candidate, OpenError> {
        let (root, ()) = mount(
            tree,
            parent,
            flex(
                Flex::column()
                    .with_spacing(7.0)
                    .with_padding(EdgeInsets::all(10.0))
                    .with_align_items(Alignment::Stretch),
                (),
            )
            .capture(),
        )?;
        let node = tree.resolve_widget(&root)?;
        let opening = match mount(tree, node, widget(Label::new("Document editor")).capture()) {
            Ok(opening) => opening,
            Err(error) => {
                tree.remove_node(node);
                return Err(error.into());
            }
        };
        Ok(Candidate { root, opening })
    }

    fn finish(tree: &mut WidgetTree, port: &impl DocumentPort, key: DraftKey, document: DocumentId, candidate: Candidate) -> Result<Self, OpenError> {
        let Candidate { root, opening } = candidate;
        let node = tree.resolve_widget(&root)?;

        // NOTE: Service admission is fallible after the candidate really exists.
        let session = match port.open(key, document) {
            Ok(session) => session,
            Err(error) => {
                tree.remove_node(node);
                return Err(OpenError::Service(error));
            }
        };
        let heading = tree.resolve_widget(&opening)?;
        tree.remove_node(heading);
        let schema = port.text_schema(document);
        let result = Self::install(tree, node, root, session.clone(), schema);
        if result.is_err() {
            port.retire(session.id);
            tree.remove_node(node);
        }
        result
    }

    fn install(tree: &mut WidgetTree, node: NodeId, root: WidgetHandle<Flex>, session: EditorSession, schema: TextSchema) -> Result<Self, OpenError> {
        let summary = Summary::mount(
            tree,
            node,
            &format!("Editor {} · {:?} · draft {}", session.id.serial(), session.document, session.key.slot()),
            &format!("Committed revision {}", session.snapshot.revision),
        )?;
        let binder = FormBinder::new();
        let text = binder.slot();
        let (text_slot, ()) = mount(tree, node, flex(Flex::column().with_align_items(Alignment::Stretch), ()).capture())?;
        let slot = tree.resolve_widget(&text_slot)?;
        let (input, displayed) = match schema {
            TextSchema::Editable => {
                let input_port = DraftInput { writer: text.writer() };
                let mut input = TextField::new().with_text(&session.draft.text);
                input.set_on_change(move |value| input_port.emit(value.to_owned()));
                (TextPresentation::Editable(mount(tree, slot, widget(input).capture())?), session.draft.text.clone())
            }
            TextSchema::Published => {
                let caption = format!("Published text: {}", session.snapshot.text);
                (TextPresentation::Published(mount(tree, slot, widget(Label::new(&caption)).capture())?), caption)
            }
        };
        let (_, buttons) = mount(
            tree,
            node,
            flex(
                Flex::row().with_spacing(6.0).with_wrap(),
                halcyon::core::composition::build(|scope| {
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
                        buttons.push((scope.mount(widget(Button::with_text(caption)).capture())?, key, argument));
                    }
                    Ok(buttons)
                }),
            )
            .capture(),
        )?;
        let status_text = "Ready · independent local draft".to_owned();
        let status = mount(tree, node, widget(Label::new(&status_text)).capture())?;
        let validation = mount(tree, node, widget(Label::new("")).capture())?;

        Ok(Self {
            root,
            summary,
            text_slot,
            input,
            status,
            validation,
            buttons,
            session,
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
            let node = tree.resolve_widget(handle).map_err(|_| ActionRefusal::ObsoleteLifetime)?;
            app.bind_action_button(tree, node, ActionExposure::new(key.request(*argument), ActionTarget::contextual()))?;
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
        let root = tree.resolve_widget(&self.root)?;
        let slot = tree.resolve_widget(&self.text_slot)?;
        let old = tree.resolve_widget(previous)?;
        if tree.parent(slot) != Some(root) || tree.parent(old) != Some(slot) || tree.children(slot) != [old] {
            return Err(OpenError::InvalidFieldSlot);
        }

        let caption = format!("Published text: {}", snapshot.text);
        let candidate = mount(tree, slot, widget(Label::new(&caption)).capture())?;
        let commit = (|| {
            let root = tree.resolve_widget(&self.root)?;
            let slot = tree.resolve_widget(&self.text_slot)?;
            let old = tree.resolve_widget(previous)?;
            let next = tree.resolve_widget(&candidate)?;
            if tree.parent(slot) != Some(root) || tree.parent(old) != Some(slot) || tree.parent(next) != Some(slot) || tree.children(slot) != [old, next] {
                return Err(OpenError::InvalidFieldSlot);
            }

            tree.remove_node(old);
            Ok(())
        })();
        if let Err(error) = commit {
            let next = tree.resolve_widget(&candidate)?;
            tree.remove_node(next);
            return Err(error);
        }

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
