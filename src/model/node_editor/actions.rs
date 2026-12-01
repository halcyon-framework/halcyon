use crate::model::canvas::CanvasEntityId;
use crate::model::node_graph::{GraphEntityId, GraphRevision, NodeGraphDocument};
use crate::runtime::actions::{
    ActionAvailability, ActionClaim, ActionDefinition, ActionFacts, ActionId, ActionKey,
    ActionRefusal, ActionRequest, ActionSubject,
};

use super::{NodeEditorSession, NodeFlowConfig, WireDragOrigin};

const fn command(id: ActionId, name: &'static str, label: &'static str) -> ActionDefinition {
    ActionKey::unit(id).definition(name, label, label, "Node Flow")
}

use ActionId as Id;

pub(super) const DEFINITIONS: [ActionDefinition; 22] = [
    command(Id::NODE_FLOW_DELETE_SELECTED, "node-flow.delete-selected", "Delete selected graph items"),
    command(Id::NODE_FLOW_SELECT_ALL, "node-flow.select-all", "Select all graph items"),
    command(Id::NODE_FLOW_DUPLICATE_SELECTED, "node-flow.duplicate-selected", "Duplicate selected graph items"),
    command(Id::NODE_FLOW_COPY_SELECTED, "node-flow.copy-selected", "Copy selected graph items"),
    command(Id::NODE_FLOW_PASTE, "node-flow.paste", "Paste graph items"),
    command(Id::NODE_FLOW_CUT_SELECTED, "node-flow.cut-selected", "Cut selected graph items"),
    command(Id::NODE_FLOW_UNDO, "node-flow.undo", "Undo graph change"),
    command(Id::NODE_FLOW_REDO, "node-flow.redo", "Redo graph change"),
    command(Id::NODE_FLOW_OPEN_SEARCH, "node-flow.open-search", "Find nodes to add"),
    command(Id::NODE_FLOW_CANCEL, "node-flow.cancel", "Cancel current node editor interaction"),
    command(Id::NODE_FLOW_ZOOM_TO_FIT, "node-flow.zoom-to-fit", "Fit graph to view"),
    command(Id::NODE_FLOW_RESET_VIEW, "node-flow.reset-view", "Reset graph view"),
    command(Id::NODE_FLOW_ZOOM_IN, "node-flow.zoom-in", "Zoom in on graph"),
    command(Id::NODE_FLOW_ZOOM_OUT, "node-flow.zoom-out", "Zoom out of graph"),
    command(Id::NODE_FLOW_NUDGE_LEFT, "node-flow.nudge-left", "Nudge graph selection left"),
    command(Id::NODE_FLOW_NUDGE_RIGHT, "node-flow.nudge-right", "Nudge graph selection right"),
    command(Id::NODE_FLOW_NUDGE_UP, "node-flow.nudge-up", "Nudge graph selection up"),
    command(Id::NODE_FLOW_NUDGE_DOWN, "node-flow.nudge-down", "Nudge graph selection down"),
    command(Id::NODE_FLOW_NUDGE_LEFT_FAST, "node-flow.nudge-left-fast", "Nudge graph selection left by ten units"),
    command(Id::NODE_FLOW_NUDGE_RIGHT_FAST, "node-flow.nudge-right-fast", "Nudge graph selection right by ten units"),
    command(Id::NODE_FLOW_NUDGE_UP_FAST, "node-flow.nudge-up-fast", "Nudge graph selection up by ten units"),
    command(Id::NODE_FLOW_NUDGE_DOWN_FAST, "node-flow.nudge-down-fast", "Nudge graph selection down by ten units"),
];

#[derive(Clone, Debug, Default, PartialEq)]
struct OperationFacts {
    document: u64,
    history_revision: GraphRevision,
    selection: Vec<GraphEntityId>,
    clipboard: Vec<GraphEntityId>,
    cancellation: Option<NodeFlowCancellation>,
    editable: bool,
    selection_live: bool,
    movable_selection: bool,
    pasteable: bool,
    has_items: bool,
    can_undo: bool,
    can_redo: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum NodeFlowCancellation {
    Search(super::WorldPoint, Option<super::DanglingWireContext>),
    InlineEdit(CanvasEntityId),
    Wire(WireDragOrigin),
    RubberBand(super::WorldPoint),
    Drag(CanvasEntityId, super::WorldPoint),
    FrameResize(u64),
    Selection,
}

pub(super) fn cancellation(session: &NodeEditorSession) -> Option<NodeFlowCancellation> {
    use NodeFlowCancellation as Cancel;
    if let Some(search) = &session.search {
        Some(Cancel::Search(search.position, search.dangling_wire))
    } else if let Some(edit) = &session.inline_edit {
        Some(Cancel::InlineEdit(edit.entity))
    } else if let Some(wire) = &session.wire_drag {
        Some(Cancel::Wire(wire.origin.clone()))
    } else if let Some(band) = &session.rubber_band {
        Some(Cancel::RubberBand(band.start))
    } else if let Some(drag) = &session.drag {
        Some(Cancel::Drag(drag.primary, drag.anchor))
    } else if let Some(resize) = &session.frame_resize {
        Some(Cancel::FrameResize(resize.frame_id))
    } else if !session.selection.entities.is_empty() {
        Some(Cancel::Selection)
    } else {
        None
    }
}

impl OperationFacts {
    fn from_owner(
        config: &NodeFlowConfig,
        document: &NodeGraphDocument,
        session: &NodeEditorSession,
    ) -> Self {
        let selection = session.selection.graph_entities();
        let clipboard = session.clipboard.as_ref().map_or_else(Vec::new, |clipboard| {
            clipboard.entities.clone()
        });
        let exists = |entity: &GraphEntityId| match *entity {
            GraphEntityId::Node(id) => document.node(id).is_some(),
            GraphEntityId::Frame(id) => document.frame(id).is_some(),
            GraphEntityId::Connection(id) => document.connection(id).is_some(),
        };
        let can_move = |entity: &GraphEntityId| {
            matches!(entity, GraphEntityId::Node(_) | GraphEntityId::Frame(_))
        };
        Self {
            document: document.lifetime(),
            history_revision: document.revision(),
            selection_live: !selection.is_empty() && selection.iter().all(exists),
            movable_selection: selection.iter().any(can_move),
            pasteable: clipboard.iter().any(can_move) && clipboard.iter().all(exists),
            has_items: document.nodes().next().is_some() || document.frames().next().is_some(),
            cancellation: cancellation(session),
            editable: !config.read_only,
            can_undo: document.can_undo(),
            can_redo: document.can_redo(),
            selection,
            clipboard,
        }
    }

    fn availability(&self, id: ActionId) -> bool {
        match id {
            Id::NODE_FLOW_DELETE_SELECTED | Id::NODE_FLOW_COPY_SELECTED | Id::NODE_FLOW_CUT_SELECTED => {
                self.editable && self.selection_live
            }
            Id::NODE_FLOW_DUPLICATE_SELECTED
            | Id::NODE_FLOW_NUDGE_LEFT
            | Id::NODE_FLOW_NUDGE_RIGHT
            | Id::NODE_FLOW_NUDGE_UP
            | Id::NODE_FLOW_NUDGE_DOWN
            | Id::NODE_FLOW_NUDGE_LEFT_FAST
            | Id::NODE_FLOW_NUDGE_RIGHT_FAST
            | Id::NODE_FLOW_NUDGE_UP_FAST
            | Id::NODE_FLOW_NUDGE_DOWN_FAST => {
                self.editable && self.selection_live && self.movable_selection
            }
            Id::NODE_FLOW_PASTE => self.editable && self.pasteable,
            Id::NODE_FLOW_UNDO => self.editable && self.can_undo,
            Id::NODE_FLOW_REDO => self.editable && self.can_redo,
            Id::NODE_FLOW_OPEN_SEARCH => self.editable,
            Id::NODE_FLOW_SELECT_ALL | Id::NODE_FLOW_ZOOM_TO_FIT => self.has_items,
            Id::NODE_FLOW_CANCEL => self.cancellation.is_some(),
            Id::NODE_FLOW_RESET_VIEW | Id::NODE_FLOW_ZOOM_IN | Id::NODE_FLOW_ZOOM_OUT => true,
            _ => false,
        }
    }

    fn same_subject(&self, next: &Self, id: ActionId) -> bool {
        if self.document != next.document || self.availability(id) != next.availability(id) {
            return false;
        }
        match id {
            Id::NODE_FLOW_DELETE_SELECTED
            | Id::NODE_FLOW_DUPLICATE_SELECTED
            | Id::NODE_FLOW_COPY_SELECTED
            | Id::NODE_FLOW_CUT_SELECTED
            | Id::NODE_FLOW_NUDGE_LEFT
            | Id::NODE_FLOW_NUDGE_RIGHT
            | Id::NODE_FLOW_NUDGE_UP
            | Id::NODE_FLOW_NUDGE_DOWN
            | Id::NODE_FLOW_NUDGE_LEFT_FAST
            | Id::NODE_FLOW_NUDGE_RIGHT_FAST
            | Id::NODE_FLOW_NUDGE_UP_FAST
            | Id::NODE_FLOW_NUDGE_DOWN_FAST => self.selection == next.selection,
            Id::NODE_FLOW_PASTE => self.clipboard == next.clipboard,
            Id::NODE_FLOW_UNDO | Id::NODE_FLOW_REDO => self.history_revision == next.history_revision,
            Id::NODE_FLOW_CANCEL => {
                self.cancellation == next.cancellation
                    && (self.cancellation != Some(NodeFlowCancellation::Selection)
                        || self.selection == next.selection)
            }
            _ => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct NodeFlowSubject {
    document: u64,
    command: ActionId,
    publication: u64,
}

/// Immutable, derived command facts published by the NodeFlow document/session owner.
///
/// The real reducers still use the owner snapshot or model. The subject changes
/// when its target or eligibility changes, even if a later publication restores
/// the same selection or availability.
#[derive(Clone, Debug, Default)]
pub struct NodeFlowActionPublication {
    facts: OperationFacts,
    subjects: [ActionSubject; DEFINITIONS.len()],
    revision: u64,
}

impl NodeFlowActionPublication {
    /// Publish at the same owner boundary as the document and session snapshot.
    pub fn publish(
        &mut self,
        config: &NodeFlowConfig,
        document: &NodeGraphDocument,
        session: &NodeEditorSession,
    ) -> bool {
        let next = OperationFacts::from_owner(config, document, session);
        if self.facts == next {
            return false;
        }
        let revision = self.revision.checked_add(1).expect("node command revision exhausted");
        let mut changed = false;
        for (index, definition) in DEFINITIONS.iter().enumerate() {
            if !self.facts.same_subject(&next, definition.id) {
                self.subjects[index] = ActionSubject::new(NodeFlowSubject {
                    document: next.document,
                    command: definition.id,
                    publication: revision,
                });
                changed = true;
            }
        }
        self.facts = next;
        if changed {
            self.revision = revision;
        }
        changed
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn evaluate(&self, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
        let Some(index) = DEFINITIONS.iter().position(|definition| definition.id == request.id()) else {
            return ActionClaim::Absent;
        };
        if !DEFINITIONS[index].accepts(request) {
            return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
        }
        if self.facts.document == 0 || subject.is_some_and(|subject| subject != &self.subjects[index]) {
            return ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime);
        }
        let facts = if self.facts.availability(request.id()) {
            ActionFacts::enabled()
        } else {
            ActionFacts::disabled(None)
        };
        ActionClaim::present(self.subjects[index].clone(), facts)
    }

    pub fn authorize(&self, request: &ActionRequest, subject: &ActionSubject) -> Result<(), ActionRefusal> {
        match self.evaluate(request, Some(subject)) {
            ActionClaim::Absent => Err(ActionRefusal::Absent),
            ActionClaim::Rejected(reason) => Err(reason),
            ActionClaim::Present { facts, .. } => match facts.availability {
                ActionAvailability::Enabled => Ok(()),
                ActionAvailability::Disabled(reason) => Err(ActionRefusal::Disabled(reason)),
                ActionAvailability::Hidden => Err(ActionRefusal::Hidden),
            },
        }
    }
}
