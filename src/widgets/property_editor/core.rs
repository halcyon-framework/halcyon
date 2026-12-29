//! Shared PropertyEditor state and the existing permission-gated intent dispatcher.
//!
//! The facade, Body and Footer retain one `Rc<RefCell<PropertyEditorCore>>`.
//! HTS supplies topology/geometry, CMS supplies cell focus and editor mechanics,
//! and the data source supplies values and permission decisions. Intent values
//! describe requests; an admitted request can still leave state unchanged.
//! Explicit rebuilds refresh topology, while queued tree toggles settle in Update.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::{
    core::{
        ordered_selection::{OrderedIndex, OrderedSelectionAction, OrderedSelectionState, reduce_ordered_selection},
        scroll_container::HorizontalScrollLink,
    },
    engines::{
        cell_mechanics::{CellMechanicsSubstrate, PeFocus},
        cell_source::PropertyValue,
        hierarchical::NodeMeta,
    },
    utils::id::TreeWidgetId,
    widgets::tabular_view::column::ColumnId,
};

use super::policy::PropertyEditorPolicy;
use crate::engines::cell_source::{PermissionAction, PermissionQuery, PermissionResult};

use super::types::{ColumnKind, PropertyDataSource, PropertyNode, PropertyNodeKind};
use crate::engines::cell_source::AdvanceDirection;

// Public intent vocabulary reexported by the PropertyEditor module.

/// Request vocabulary interpreted by the PropertyEditor core.
///
/// Constructing an intent performs no mutation or permission check. Dispatch first
/// consults the source's permission gate; admitting a request does not guarantee
/// that its branch changes state.
pub enum PEIntent {
    /// Carries a row-selection or focus reducer request over stable row keys.
    Selection(OrderedSelectionAction<u64>),
    /// Carries a cell-focus column request.
    Column(ColumnIntent),
    /// Carries an edit-cycle request; see the individual edit variants for current effects.
    Edit(EditIntent),
    /// Carries a tree request whose current row index is resolved before queuing.
    Tree(TreeIntent),
    /// Requests the current column's activation behavior for the supplied row.
    Activate {
        /// Stable row identity supplied to activation; the intent itself does not validate it.
        row_id: u64,
    },
    /// Carries the currently empty data-layer intent type.
    DataLayer(DataLayerIntent),
}

/// Cell-focus column request carrying an identity rather than a value-column ordinal.
pub enum ColumnIntent {
    /// Requests focus for the supplied column when the current row permits cell focus.
    To {
        /// Registered column identity, not its ordinal in the value-column list.
        column_id: ColumnId,
    },
}

impl ColumnIntent {
    /// Copies the requested column identity without checking registration or navigability.
    pub fn target_column(&self) -> ColumnId {
        match self {
            ColumnIntent::To { column_id } => *column_id,
        }
    }
}

/// Passive edit-cycle request with stable row and column identities.
///
/// The source retains write acceptance and validation ownership. The current core
/// implements Begin, Commit and Cancel; CommitAndAdvance is retained request data
/// whose dispatch branch performs no operation.
pub enum EditIntent {
    /// Requests an eligible on-demand editor session when none is already active.
    Begin {
        /// Stable row identity of the requested editor.
        row_id:    u64,
        /// Column identity of the requested editor.
        column_id: ColumnId,
    },

    /// Requests writing the supplied value. The current core clears validation feedback
    /// and a matching session on acceptance; after rejection it asks the source for
    /// validation feedback. It does not rebuild topology.
    Commit {
        /// Stable row identity receiving the write request.
        row_id:    u64,
        /// Column identity receiving the write request.
        column_id: ColumnId,
        /// Owned value submitted to the source.
        new_value: PropertyValue,
    },

    /// Requests clearing only the matching active session and its validation feedback.
    Cancel {
        /// Stable row identity used to match the active session.
        row_id:    u64,
        /// Column identity used to match the active session.
        column_id: ColumnId,
    },

    /// Carries a write and traversal request; the current core dispatcher performs no operation for it.
    CommitAndAdvance {
        /// Stable row identity carried by the unimplemented request.
        row_id:    u64,
        /// Column identity carried by the unimplemented request.
        column_id: ColumnId,
        /// Owned value carried by the unimplemented request.
        new_value: PropertyValue,
        /// Requested traversal direction; current dispatch does not apply it.
        direction: AdvanceDirection,
    },
}

impl EditIntent {
    /// Copies the carried row identity without checking that the row still exists.
    pub fn row_id(&self) -> u64 {
        match self {
            EditIntent::Begin { row_id, .. }
            | EditIntent::Commit { row_id, .. }
            | EditIntent::Cancel { row_id, .. }
            | EditIntent::CommitAndAdvance { row_id, .. } => *row_id,
        }
    }

    /// Copies the carried column identity without checking its current registration.
    pub fn column_id(&self) -> ColumnId {
        match self {
            EditIntent::Begin { column_id, .. }
            | EditIntent::Commit { column_id, .. }
            | EditIntent::Cancel { column_id, .. }
            | EditIntent::CommitAndAdvance { column_id, .. } => *column_id,
        }
    }
}

/// Tree request using a current HTS row index, resolved to a stable identity at dispatch.
pub enum TreeIntent {
    /// Requests a deferred expansion toggle; an out-of-range current index is a no-op.
    ToggleExpand {
        /// Current HTS row index, not a stable node identity or a layout-window offset.
        row_index: usize,
    },
}

impl TreeIntent {
    /// Copies the carried row index without resolving it to a node or validating its bounds.
    pub fn row_index(&self) -> usize {
        match self {
            TreeIntent::ToggleExpand { row_index } => *row_index,
        }
    }
}

/// Reserved data-layer request type with no constructible variants.
pub enum DataLayerIntent {}

// Shared retained state; private to this widget family.

// Shared facade/body/footer state; HTS and CMS retain their respective topology and cell owners.
pub(crate) struct PropertyEditorCore {
    // --- Topology + geometry (HTS owned by CMS) ---
    pub(crate) cms:              CellMechanicsSubstrate,
    pub(crate) column_kinds:     HashMap<ColumnId, ColumnKind>,
    pub(crate) name_column_id:   Option<ColumnId>,
    pub(crate) tree_column_id:   Option<ColumnId>,
    pub(crate) value_column_ids: Vec<ColumnId>,
    pub(crate) column_titles:    HashMap<ColumnId, String>,

    // --- Property data (consumer-provided) ---
    pub(crate) data_source:    Option<Rc<RefCell<dyn PropertyDataSource>>>,
    pub(crate) property_nodes: HashMap<u64, PropertyNode>,
    pub(crate) data_revision:  u64,

    // --- Row-axis selection / focus (reducer-managed) ---
    pub(crate) selection: OrderedSelectionState<u64>,

    // Range-extension state; the last row avoids repeat dispatch during a drag.
    pub(crate) selection_drag_anchor: Option<u64>,
    pub(crate) selection_drag_active: bool,
    pub(crate) selection_drag_last:   Option<u64>,

    // --- Column resize (outer-managed; TreeView pattern) ---
    pub(crate) hovered_separator:       Option<ColumnId>,
    pub(crate) active_resize_separator: Option<ColumnId>,

    // Pointer movement keeps the Data-cell and whole-band hover signals mutually exclusive.
    pub(crate) hovered_cell: Option<(u64, ColumnId)>,
    pub(crate) hovered_row:  Option<u64>,

    // --- Body ↔ outer signaling ---
    pub(crate) body_widget_id:         Option<TreeWidgetId>,
    pub(crate) indent_step:            f32,
    pub(crate) requested_scroll_y:     Option<f32>,
    pub(crate) focused:                bool,
    pub(crate) scale_factor:           f32,
    pub(crate) horizontal_scroll_link: Option<HorizontalScrollLink>,

    // --- Interaction policy ---
    pub(crate) policy: PropertyEditorPolicy,

    // --- Validation feedback (display cache only; §3.5 FORBID-DLS-1) ---
    pub(crate) validation_error: Option<String>,

    // Stable IDs queued for Update; dispatch resolves indices before queuing.
    pub(crate) pending_topology_toggles: Vec<u64>,
}

// Permission qualification precedes the existing dispatch branches.

impl PropertyEditorCore {
    // Consult the source's permission gate, then lower the request.
    //
    // Only an explicit Deny returns false here. Other branches return true even if
    // their helper has no effect; this boolean is not a change or domain-success receipt.
    pub(crate) fn dispatch_intent(&mut self, intent: PEIntent) -> bool {
        // Qualify the request before any branch, retaining the existing source borrow.
        if let Some(ds) = &self.data_source {
            let query = self.build_permission_query(&intent);
            if matches!(ds.borrow().permission_check(query), PermissionResult::Deny) {
                return false;
            }
        }

        match intent {
            PEIntent::Selection(action) => {
                // Selection-only changes must not rewrite the cached last Data column.
                // Reproject cell/band focus only when the reducer moved the focus key.
                let prev_focus_key = self.selection.focus_key;
                let _ = reduce_ordered_selection(&mut self.selection, action, &*self.cms.hts());

                if self.selection.focus_key != prev_focus_key {
                    self.set_focus_row(self.selection.focus_key);
                }
            }
            PEIntent::Column(c) => self.apply_column_intent(c),
            PEIntent::Edit(e) => self.apply_edit_intent(e),
            PEIntent::Tree(t) => self.enqueue_tree_intent(t),
            PEIntent::Activate { row_id } => self.activate_row(row_id),
            PEIntent::DataLayer(d) => self.forward_to_data_layer(d),
        }

        true
    }

    // Build source permission addresses with the existing row-0 and value-ordinal sentinels.
    fn build_permission_query(&self, intent: &PEIntent) -> PermissionQuery {
        match intent {
            PEIntent::Selection(action) => PermissionQuery {
                row_id:       extract_row_from_action(action).unwrap_or(0),
                column_index: None,
                action:       match action {
                    OrderedSelectionAction::DragSelect { .. } => PermissionAction::DragExtend,
                    _ => PermissionAction::Select,
                },
            },
            PEIntent::Column(c) => PermissionQuery {
                row_id:       self.selection.focus_key.unwrap_or(0),
                column_index: Some(self.column_index_of(c.target_column())),
                action:       PermissionAction::Focus,
            },
            PEIntent::Edit(e) => PermissionQuery {
                row_id:       e.row_id(),
                column_index: Some(self.column_index_of(e.column_id())),
                action:       PermissionAction::Edit,
            },
            PEIntent::Tree(t) => PermissionQuery {
                row_id:       self.node_id_for_index(t.row_index()),
                column_index: None,
                action:       PermissionAction::Tree,
            },
            PEIntent::Activate { row_id } => PermissionQuery {
                row_id:       *row_id,
                column_index: None,
                action:       PermissionAction::Activate,
            },
            PEIntent::DataLayer(_) => PermissionQuery {
                // The data-layer intent is currently uninhabited.
                row_id:       0,
                column_index: None,
                action:       PermissionAction::Select,
            },
        }
    }

    // Row, column, focus and edit lowering.

    // Value-column ordinal for permission queries; NonData or unregistered IDs retain usize::MAX.
    fn column_index_of(&self, column_id: ColumnId) -> usize {
        self.value_column_ids.iter().position(|&id| id == column_id).unwrap_or(usize::MAX)
    }

    // Resolve a current HTS index, or retain the row-0 sentinel without calling key_at out of bounds.
    fn node_id_for_index(&self, row_index: usize) -> u64 {
        if row_index < self.cms.hts().len() { self.cms.hts().key_at(row_index) } else { 0 }
    }

    // Known Section/SubSection metadata selects a band; an unknown identity returns false.
    pub(crate) fn is_section_row(&self, row_id: u64) -> bool {
        self.property_nodes
            .get(&row_id)
            .map_or(false, |n| matches!(n.kind, PropertyNodeKind::Section | PropertyNodeKind::SubSection))
    }

    pub(crate) fn property_node_kind(&self, row_id: u64) -> Option<PropertyNodeKind> {
        self.property_nodes.get(&row_id).map(|n| n.kind)
    }

    pub(crate) fn is_data_column(&self, column_id: ColumnId) -> bool {
        self.column_kinds.get(&column_id) == Some(&ColumnKind::Data)
    }

    // Classify Y already in body content coordinates using current row height and HTS enumeration.
    // Nonpositive row height, negative Y and an out-of-range row return false.
    pub(crate) fn is_section_at_body_y(&self, body_content_y: f32) -> bool {
        let row_height = self.cms.hts().row_height();
        if row_height <= 0.0 || body_content_y < 0.0 {
            return false;
        }

        let row_index = (body_content_y / row_height) as usize;
        if row_index >= self.cms.hts().len() {
            return false;
        }

        let node_id = self.cms.hts().key_at(row_index);
        self.is_section_row(node_id)
    }

    // Bands have no cell-column targets; other rows use current display slot order.
    pub(crate) fn navigable_columns_for_row(&self, row_id: u64) -> Vec<ColumnId> {
        if self.is_section_row(row_id) {
            return Vec::new();
        }

        // Retain the geometry view while its slot iterator is borrowed.
        let hts = self.cms.hts();
        let layout = hts.column_layout();
        layout.header_slots().map(|s| s.column_id).collect()
    }

    // Apply only a navigable target to Cell focus, caching the last Data column when appropriate.
    fn apply_column_intent(&mut self, intent: ColumnIntent) {
        match intent {
            ColumnIntent::To { column_id } => {
                // A column target requires existing Cell focus.
                let PeFocus::Cell { row_id, .. } = self.cms.focus() else {
                    return;
                };

                // Recheck the target against this row's current navigable set.
                // SPEC-HAL-260A INV-CELL-FOCUS-WELLFORMED checks column changes against the focused row's navigable set.
                if !self.navigable_columns_for_row(row_id).contains(&column_id) {
                    return;
                }

                self.cms.set_focus(PeFocus::Cell { row_id, col_id: column_id });
                if self.is_data_column(column_id) {
                    self.cms.set_last_data_column(Some(column_id));
                }
            }
        }
    }

    // Project row focus into None, whole-band focus or an eligible cell column.
    // Remember a prior Data column before entering a band.
    fn set_focus_row(&mut self, new_focus_key: Option<u64>) {
        let prior = self.cms.focus();
        let next = match new_focus_key {
            None => PeFocus::None,
            Some(row_id) => match self.property_node_kind(row_id) {
                None => PeFocus::None,
                Some(PropertyNodeKind::Section) | Some(PropertyNodeKind::SubSection) => {
                    // Cache out the prior Data column before transitioning
                    // into a band (§10.2's column-preservation rule).
                    if let PeFocus::Cell { col_id, .. } = prior {
                        if self.is_data_column(col_id) {
                            self.cms.set_last_data_column(Some(col_id));
                        }
                    }
                    // SPEC-HAL-260A INV-BAND-FOCUS-WELLFORMED constructs Band focus from the Section or SubSection branch.
                    PeFocus::Band { row_id }
                }
                // SPEC-HAL-260A INV-CELL-FOCUS-WELLFORMED limits cell-column resolution to Data rows.
                Some(PropertyNodeKind::Data) => match self.resolve_cell_focus_column(row_id, prior) {
                    Some(col_id) => PeFocus::Cell { row_id, col_id },
                    None => PeFocus::None,
                },
            },
        };

        self.cms.set_focus(next);
    }

    // Prefer the prior navigable column, then the cached Data column, then the first
    // registered value column or tree column.
    fn resolve_cell_focus_column(&self, row_id: u64, prior: PeFocus) -> Option<ColumnId> {
        let navigable = self.navigable_columns_for_row(row_id);
        if let PeFocus::Cell { col_id, .. } = prior {
            if navigable.contains(&col_id) {
                return Some(col_id);
            }
        }

        if let Some(cc) = self.cms.last_data_column() {
            if navigable.contains(&cc) {
                return Some(cc);
            }
        }

        self.value_column_ids.first().copied().or(self.tree_column_id)
    }

    // Lower the existing edit branches without a topology rebuild.
    // Commit writes before validation feedback; CommitAndAdvance remains empty.
    fn apply_edit_intent(&mut self, intent: EditIntent) {
        match intent {
            EditIntent::Commit { row_id, column_id, new_value } => {
                if let Some(ds) = &self.data_source {
                    let mut ds_mut = ds.borrow_mut();
                    let accepted = ds_mut.commit_cell(row_id, column_id, new_value.clone());

                    if accepted {
                        // Clear validation error and the edit session if
                        // this commit ended one. Bool's always-mounted
                        // Checkbox does not open a session, so the check
                        // is a no-op for Bool but active for inline-editor
                        // commits.
                        self.validation_error = None;
                        if self.cms.edit_session().map(|s| (s.row_id, s.column_id)) == Some((row_id, column_id)) {
                            self.cms.set_edit_session(None);
                        }
                    } else {
                        // Commit rejected per SPEC §5.3 — capture the
                        // `validate` error message.
                        self.validation_error = ds_mut.validate(row_id, column_id, &new_value).err();
                    }
                }
            }
            // CMS admits eligible on-demand editors and rejects a second active session.
            // Permission was checked by dispatch; successful entry clears old feedback.
            EditIntent::Begin { row_id, column_id } => {
                let cell = {
                    let ds = self.data_source.clone();
                    ds.as_ref().and_then(|ds| ds.borrow().cell(row_id, column_id))
                };

                if let Some(cell) = cell {
                    if self.cms.try_enter_edit(row_id, column_id, &cell.value, cell.editable) {
                        self.validation_error = None;
                    }
                }
            }
            // Clear the session only if it matches the cell. Stale Cancel
            // intents (already-ended or different-cell session) are
            // silent no-ops.
            EditIntent::Cancel { row_id, column_id } => {
                if self.cms.edit_session().map(|s| (s.row_id, s.column_id)) == Some((row_id, column_id)) {
                    self.cms.set_edit_session(None);
                    self.validation_error = None;
                }
            }
            // Retained request data; this dispatcher has no advancement implementation.
            EditIntent::CommitAndAdvance { .. } => {}
        }
    }

    // Bounds-check the current index and queue its stable ID for Update.
    // Internal activation reaches this helper under its existing outer permission gate.
    fn enqueue_tree_intent(&mut self, intent: TreeIntent) {
        match intent {
            TreeIntent::ToggleExpand { row_index } => {
                // Resolve before queuing so later projection shifts do not change the target.
                if row_index < self.cms.hts().len() {
                    let node_id = self.cms.hts().key_at(row_index);
                    self.pending_topology_toggles.push(node_id);
                }
            }
        }
    }

    // Use the current CMS focus column for activation: structural children toggle,
    // editable Data Bool values commit, and eligible other values begin an edit.
    // The outer Activate gate has already run; these substeps add no Edit gate.
    fn activate_row(&mut self, row_id: u64) {
        let Some(column_id) = self.cms.focus().col_id() else {
            return;
        };

        let column_kind = self.column_kinds.get(&column_id).copied();
        match column_kind {
            Some(ColumnKind::NonData) => {
                // Release topology borrows before queuing the resolved stable target.
                let row_index_opt = self.cms.hts().index_of(row_id);
                let has_children = row_index_opt.map(|idx| self.cms.hts().topology().has_children(idx)).unwrap_or(false);

                if !has_children {
                    return;
                }

                if let Some(row_index) = row_index_opt {
                    // This remains a substep of the already-qualified Activate request.
                    self.enqueue_tree_intent(TreeIntent::ToggleExpand { row_index });
                }
            }
            Some(ColumnKind::Data) => {
                let cell = {
                    let ds = self.data_source.clone();
                    ds.as_ref().and_then(|ds| ds.borrow().cell(row_id, column_id))
                };

                let Some(cell) = cell else {
                    return;
                };

                if !cell.editable {
                    return;
                }

                match cell.value {
                    PropertyValue::Bool(b) => {
                        self.apply_edit_intent(EditIntent::Commit {
                            row_id,
                            column_id,
                            new_value: PropertyValue::Bool(!b),
                        });
                    }
                    PropertyValue::ReadOnly(_) => {
                        // Structurally non-editable.
                    }
                    _ => {
                        self.apply_edit_intent(EditIntent::Begin { row_id, column_id });
                    }
                }
            }
            None => {
                // Unregistered column.
            }
        }
    }

    // The empty intent type supplies no data-layer work.
    fn forward_to_data_layer(&mut self, _intent: DataLayerIntent) {
        // Empty enum has no variants; matched here for completeness.
    }

    // Explicitly read nodes/revision and replace topology plus the node cache.
    // No source means no work. Equal revisions still rebuild; this is not a watcher
    // and does not reset an edit session. Nodes must satisfy the caller's preorder contract.
    pub(crate) fn rebuild_hts_data(&mut self) {
        let Some(source) = self.data_source.clone() else {
            return;
        };

        // SPEC-HAL-260A INV-DLS-1 reads topology and revision from the data source.
        let (nodes, revision) = {
            let ds = source.borrow();
            (ds.nodes(), ds.revision())
        };

        let node_metas = build_node_metas(&nodes);
        self.cms.hts_mut().set_tree_data(node_metas);

        self.property_nodes.clear();
        self.property_nodes.reserve(nodes.len());
        for node in nodes {
            self.property_nodes.insert(node.node_id, node);
        }

        self.data_revision = revision;
    }
}

// Topology conversion and permission-address extraction.

// Preserve caller preorder while deriving parent indices, depth and child flags.
// The caller supplies unique IDs and valid parent/kind relationships.
fn build_node_metas(props: &[PropertyNode]) -> Vec<NodeMeta> {
    // Collect the set of parent_ids referenced — gives has_children
    // for each node in O(N) after the scan.
    let referenced_parents: HashSet<u64> = props.iter().filter_map(|p| p.parent_id).collect();

    // Map node_id -> index in the input vec. Lets parent_index resolve
    // in O(1) per node.
    let id_to_index: HashMap<u64, usize> = props.iter().enumerate().map(|(i, p)| (p.node_id, i)).collect();

    // Debug builds check the SubSection-to-Section parent contract.
    // These checks do not replace the caller's full preorder/identity obligations.
    #[cfg(debug_assertions)]
    for prop in props {
        if prop.kind == PropertyNodeKind::SubSection {
            let parent_id = prop
                .parent_id
                .unwrap_or_else(|| panic!("INV-ARCHETYPE-HIERARCHY: SubSection node {} has no parent (would be at root)", prop.node_id));
            let parent_index = id_to_index.get(&parent_id).copied().unwrap_or_else(|| {
                panic!("INV-ARCHETYPE-HIERARCHY: SubSection node {} parent_id {} does not resolve in the nodes() vector", prop.node_id, parent_id)
            });
            assert_eq!(
                props[parent_index].kind,
                PropertyNodeKind::Section,
                "INV-ARCHETYPE-HIERARCHY: SubSection node {} parent (node {}) has kind {:?}, expected Section",
                prop.node_id,
                parent_id,
                props[parent_index].kind,
            );
        }
    }

    let mut metas: Vec<NodeMeta> = Vec::with_capacity(props.len());
    for prop in props {
        let parent_index = prop.parent_id.and_then(|pid| id_to_index.get(&pid).copied());
        let depth = parent_index.map_or(0, |pi| metas[pi].depth + 1);
        let has_children = referenced_parents.contains(&prop.node_id);

        metas.push(NodeMeta {
            node_id: prop.node_id,
            parent_index,
            depth,
            has_children,
            label: prop.label.clone(),
        });
    }

    metas
}

// Only actions carrying explicit row keys identify a row; others leave the gate's row-0 sentinel.
fn extract_row_from_action(action: &OrderedSelectionAction<u64>) -> Option<u64> {
    use OrderedSelectionAction::*;
    match action {
        Select { key } | Toggle { key } | ExtendTo { key } | FocusTo { key } => Some(*key),
        DragSelect { current, .. } => Some(*current),
        // Focus*, Extend*, MoveFocus*, ToggleFocused, ClearSelection,
        // SelectAll, DragEnd, FocusPage, ExtendPage, MoveFocusPage —
        // no row key carried in the action; the gate sees row 0.
        _ => None,
    }
}
