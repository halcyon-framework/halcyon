//! Passive requests for tabular resize, sort, editing, focus, selection and expansion.
//!
//! These values carry caller-supplied identities and proposals; constructing or converting
//! one does not mutate a model, validate a target, grant input authority or execute a
//! domain action. The receiving widget or substrate applies its own policy and guards.
//! Column interaction requests follow HAL169/171/174/175; row-detail requests remain
//! distinct from hierarchical expansion under HAL313.

use super::{column::ColumnId, row::RowId};
use serde::{Deserialize, Serialize};

// Column resize proposals.

/// A column-resize lifecycle proposal.
///
/// Widths are raw snapshots/proposals. The receiver decides admission, clamping,
/// geometry changes and invalidation; creating an intent performs none of them.
#[derive(Debug, Clone, PartialEq)]
pub enum ResizeIntent {
    /// Begins a resize using the caller's width snapshot.
    Begin {
        /// Column whose resize is requested.
        column_id:     ColumnId,
        /// Raw width captured when the resize began.
        initial_width: f32,
    },

    /// Proposes an intermediate width for the same column.
    Update {
        /// Column whose resize is in progress.
        column_id:      ColumnId,
        /// Raw proposed width, typically derived from the initial width and pointer delta.
        proposed_width: f32,
    },

    /// Requests final application of a proposed width under the receiver's rules.
    Commit {
        /// Column whose resize should be committed.
        column_id:      ColumnId,
        /// Raw final proposal; this value does not itself clamp or update geometry.
        proposed_width: f32,
    },

    /// Requests cancellation of the column's resize.
    Cancel {
        /// Column whose pending resize should be cancelled.
        column_id: ColumnId,
    },
}

impl ResizeIntent {
    /// Copies the targeted column identity from any resize phase.
    pub fn column_id(&self) -> ColumnId {
        match self {
            ResizeIntent::Begin { column_id, .. } => *column_id,
            ResizeIntent::Update { column_id, .. } => *column_id,
            ResizeIntent::Commit { column_id, .. } => *column_id,
            ResizeIntent::Cancel { column_id } => *column_id,
        }
    }
}

// Column visibility requests.

/// A request to change column visibility; the receiver owns admission and model mutation.
#[derive(Debug, Clone, PartialEq)]
pub enum VisibilityIntent {
    /// Requests an explicit visibility value.
    SetVisible {
        /// Column to address.
        column_id: ColumnId,
        /// Requested visibility, without immediate model mutation.
        visible:   bool,
    },
}

// Programmatic preferred-width requests.

/// A preferred-width request with no built-in validation or geometry effect.
#[derive(Debug, Clone, PartialEq)]
pub enum WidthIntent {
    /// Requests storage/application of a raw preferred width.
    SetWidth {
        /// Column to address.
        column_id: ColumnId,
        /// Raw requested preferred width; receiver-side rules determine its use.
        width:     f32,
    },
}

// Column sort requests.

/// A requested or applied ordering direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortDirection {
    /// Orders values in the provider's ascending direction.
    Ascending,
    /// Orders values in the provider's descending direction.
    Descending,
}

impl SortDirection {
    /// Returns the opposite direction.
    pub fn toggle(self) -> Self {
        match self {
            SortDirection::Ascending => SortDirection::Descending,
            SortDirection::Descending => SortDirection::Ascending,
        }
    }
}

/// A column sort request, not an applied data-order result.
///
/// The receiver/provider resolves direction, multiple terms, ordering and persistence.
#[derive(Debug, Clone, PartialEq)]
pub enum SortIntent {
    /// Requests a direction or the receiver's existing sort cycle for one column.
    RequestSort {
        /// Column whose sort mapping is requested.
        column_id: ColumnId,
        /// Explicit direction, or `None` to request the receiver's cycle/toggle behavior.
        direction: Option<SortDirection>,
    },

    /// Requests removal of this column's sort term.
    RequestClearSort {
        /// Column whose sort term should be cleared.
        column_id: ColumnId,
    },
}

impl SortIntent {
    /// Copies the column identity carried by either request.
    pub fn column_id(&self) -> ColumnId {
        match self {
            SortIntent::RequestSort { column_id, .. } => *column_id,
            SortIntent::RequestClearSort { column_id } => *column_id,
        }
    }
}

// Edit payloads are interpreted by the receiving editor/data owner; these values own no session.

/// A request to begin, commit or cancel cell editing.
///
/// It carries cell identity and an optional opaque payload, without owning an edit
/// session, focus, capture, validation or persistence.
#[derive(Debug, Clone, PartialEq)]
pub enum EditIntent {
    /// Requests entry into editing for a cell.
    RequestBeginEdit {
        /// Row identity to edit.
        row_id:    RowId,
        /// Column identity to edit.
        column_id: ColumnId,
    },

    /// Requests commit of a payload interpreted by the receiving edit/data owner.
    RequestCommitEdit {
        /// Row identity associated with the edit.
        row_id:    RowId,
        /// Column identity associated with the edit.
        column_id: ColumnId,
        /// Opaque proposed value; this enum neither validates nor persists it.
        payload:   EditPayload,
    },

    /// Requests cancellation of editing for the addressed cell.
    RequestCancelEdit {
        /// Row identity whose edit is addressed.
        row_id:    RowId,
        /// Column identity whose edit is addressed.
        column_id: ColumnId,
    },
}

impl EditIntent {
    /// Copies the row identity carried by any edit request.
    pub fn row_id(&self) -> RowId {
        match self {
            EditIntent::RequestBeginEdit { row_id, .. } => *row_id,
            EditIntent::RequestCommitEdit { row_id, .. } => *row_id,
            EditIntent::RequestCancelEdit { row_id, .. } => *row_id,
        }
    }

    /// Copies the column identity carried by any edit request.
    pub fn column_id(&self) -> ColumnId {
        match self {
            EditIntent::RequestBeginEdit { column_id, .. } => *column_id,
            EditIntent::RequestCommitEdit { column_id, .. } => *column_id,
            EditIntent::RequestCancelEdit { column_id, .. } => *column_id,
        }
    }
}

/// An opaque edit value; interpretation and validation belong to its receiver.
#[derive(Debug, Clone, PartialEq)]
pub enum EditPayload {
    /// An owned text value.
    String(String),
    /// A raw floating-point value, without finite/range validation.
    Number(f64),
    /// A Boolean value.
    Bool(bool),
    /// No supplied value, also used by the default payload.
    None,
}

impl Default for EditPayload {
    /// Returns [`Self::None`].
    fn default() -> Self {
        EditPayload::None
    }
}

// Focus targets and unresolved navigation directions.

/// An unresolved navigation direction interpreted by the receiving widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationDirection {
    /// Requests the preceding column.
    Left,
    /// Requests the following column.
    Right,
    /// Requests the preceding row.
    Up,
    /// Requests the following row.
    Down,
    /// Requests the first cell of the row.
    Home,
    /// Requests the last cell of the row.
    End,
    /// Requests an upward page move using the receiver's viewport rules.
    PageUp,
    /// Requests a downward page move using the receiver's viewport rules.
    PageDown,
}

/// A focus/navigation request; the receiver resolves eligibility, wrapping and selection effects.
#[derive(Debug, Clone, PartialEq)]
pub enum FocusIntent {
    /// Requests focus at a specific cell identity.
    RequestFocus {
        /// Target row identity.
        row_id:    RowId,
        /// Target column identity.
        column_id: ColumnId,
    },

    /// Requests navigation from an optional current cell.
    RequestNavigate {
        /// Current cell identity, or `None` when no starting cell is supplied.
        from:      Option<(RowId, ColumnId)>,
        /// Direction to resolve; no target or geometry is computed here.
        direction: NavigationDirection,
    },

    /// Requests removal of the receiver's current cell focus.
    RequestClearFocus,
}

// Hierarchical expansion uses physical row-model indices.

/// A hierarchical expansion request using a physical row-model index.
///
/// The index is neither a stable [`RowId`] nor a visible-row index. Constructing a
/// request does not mutate topology or ensure the indexed node exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeIntent {
    /// Requests inversion of the indexed node's child visibility.
    Toggle {
        /// Physical source row-model index to address.
        row_index: usize,
    },
    /// Requests expansion of the indexed node.
    Expand {
        /// Physical source row-model index to address.
        row_index: usize,
    },
    /// Requests collapse of the indexed node.
    Collapse {
        /// Physical source row-model index to address.
        row_index: usize,
    },
}

impl TreeIntent {
    /// Copies the physical row-model index carried by this request.
    pub fn row_index(&self) -> usize {
        match self {
            TreeIntent::Toggle { row_index } => *row_index,
            TreeIntent::Expand { row_index } => *row_index,
            TreeIntent::Collapse { row_index } => *row_index,
        }
    }
}

// Selection requests carry row identities, independently of focus.

// SPEC-HAL-178 INV-178-1 names selection targets by RowId.
/// Row-identity selection requests, separate from focus and activation.
///
/// The receiving selection owner resolves current order, policy and revision effects;
/// this passive value does not validate membership or mutate selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectionIntent {
    /// Requests replacement by one row and its corresponding anchor.
    SelectRow {
        /// Row identity to select.
        row_id: RowId,
    },
    /// Requests extension from the current anchor, using the target as anchor when absent.
    ExtendToRow {
        /// Range target in the receiver's current order.
        row_id: RowId,
    },
    /// Requests toggling one row, establishing an anchor when absent.
    ToggleRow {
        /// Row identity whose selection should be toggled.
        row_id: RowId,
    },
    /// Requests clearing selection and its anchor.
    ClearSelection,
    /// Supplies a replacement selection and explicit anchor.
    ///
    /// Membership, ordering, deduplication and revision effects are determined by the
    /// receiving selection implementation; this variant supplies no universal guarantee.
    SetSelection {
        /// Caller-supplied replacement row identities.
        rows:   Vec<RowId>,
        /// Requested anchor, or `None` to clear it.
        anchor: Option<RowId>,
    },
}

// Activation requests remain distinct from selection.

/// A request to activate a row, distinct from marking it selected.
///
/// It is not a domain-action permission or proof of completed work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivationIntent {
    /// Requests the receiver's activation behavior for a row.
    Activate {
        /// Row identity to qualify and activate.
        row_id: RowId,
    },
}

// Detail-row expansion is independent of tree-node expansion.

/// Requests visibility of a row's detail subtree under HAL313.
///
/// Detail expansion is independent of [`TreeIntent`] hierarchy expansion; one row
/// can have both states. The receiver owns mutation and any focus/capture effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpansionIntent {
    /// Requests showing the row's detail subtree.
    Expand {
        /// Row identity whose detail expansion is addressed.
        row_id: RowId,
    },
    /// Requests hiding the row's detail subtree.
    Collapse {
        /// Row identity whose detail expansion is addressed.
        row_id: RowId,
    },
    /// Requests toggling the row's detail subtree.
    Toggle {
        /// Row identity whose detail expansion is addressed.
        row_id: RowId,
    },
    /// Carries a toggle-with-capture request.
    ///
    /// Current consumers handle the toggle without granting Capture merely from this
    /// variant; actual input-domain ownership remains external.
    ToggleWithCapture {
        /// Row identity whose detail expansion is addressed.
        row_id: RowId,
    },
}

// Column-order proposals.

/// A column-order proposal applied only by a receiving owner.
#[derive(Debug, Clone, PartialEq)]
pub enum ReorderIntent {
    /// Supplies a proposed column identity sequence.
    Apply {
        /// Raw proposed order; this value neither validates nor reorders a model.
        new_order: Vec<ColumnId>,
    },
}

// A single routing envelope preserves each concrete request.

/// A routing envelope for concrete tabular requests.
///
/// Wrapping a request preserves its payload without applying it or adding authority.
#[derive(Debug, Clone, PartialEq)]
pub enum TabularIntent {
    /// A column resize lifecycle proposal.
    Resize(ResizeIntent),
    /// A column sort request.
    Sort(SortIntent),
    /// A cell edit request.
    Edit(EditIntent),
    /// A focus or navigation request.
    Focus(FocusIntent),
    /// A physical-index hierarchical expansion request.
    Tree(TreeIntent),
    /// A row-identity selection request.
    Selection(SelectionIntent),
    /// A row activation request.
    Activation(ActivationIntent),
    /// A column visibility request.
    Visibility(VisibilityIntent),
    /// A raw preferred-width request.
    Width(WidthIntent),
    /// A column-order proposal.
    Reorder(ReorderIntent),
    /// A row-detail expansion request.
    Expansion(ExpansionIntent),
}

impl From<ResizeIntent> for TabularIntent {
    /// Wraps a [`ResizeIntent`] without inspecting or applying its payload.
    fn from(intent: ResizeIntent) -> Self {
        TabularIntent::Resize(intent)
    }
}

impl From<SortIntent> for TabularIntent {
    /// Wraps a [`SortIntent`] without inspecting or applying its payload.
    fn from(intent: SortIntent) -> Self {
        TabularIntent::Sort(intent)
    }
}

impl From<EditIntent> for TabularIntent {
    /// Wraps an [`EditIntent`] without inspecting or applying its payload.
    fn from(intent: EditIntent) -> Self {
        TabularIntent::Edit(intent)
    }
}

impl From<FocusIntent> for TabularIntent {
    /// Wraps a [`FocusIntent`] without inspecting or applying its payload.
    fn from(intent: FocusIntent) -> Self {
        TabularIntent::Focus(intent)
    }
}

impl From<TreeIntent> for TabularIntent {
    /// Wraps a [`TreeIntent`] without inspecting or applying its payload.
    fn from(intent: TreeIntent) -> Self {
        TabularIntent::Tree(intent)
    }
}

impl From<SelectionIntent> for TabularIntent {
    /// Wraps a [`SelectionIntent`] without inspecting or applying its payload.
    fn from(intent: SelectionIntent) -> Self {
        TabularIntent::Selection(intent)
    }
}

impl From<ActivationIntent> for TabularIntent {
    /// Wraps an [`ActivationIntent`] without inspecting or applying its payload.
    fn from(intent: ActivationIntent) -> Self {
        TabularIntent::Activation(intent)
    }
}

impl From<VisibilityIntent> for TabularIntent {
    /// Wraps a [`VisibilityIntent`] without inspecting or applying its payload.
    fn from(intent: VisibilityIntent) -> Self {
        TabularIntent::Visibility(intent)
    }
}

impl From<WidthIntent> for TabularIntent {
    /// Wraps a [`WidthIntent`] without inspecting or applying its payload.
    fn from(intent: WidthIntent) -> Self {
        TabularIntent::Width(intent)
    }
}

impl From<ReorderIntent> for TabularIntent {
    /// Wraps a [`ReorderIntent`] without inspecting or applying its payload.
    fn from(intent: ReorderIntent) -> Self {
        TabularIntent::Reorder(intent)
    }
}

impl From<ExpansionIntent> for TabularIntent {
    /// Wraps a [`ExpansionIntent`] without inspecting or applying its payload.
    fn from(intent: ExpansionIntent) -> Self {
        TabularIntent::Expansion(intent)
    }
}
