//! Per-instance PropertyEditor interaction preferences from SPEC-HAL-260A.
//!
//! The current widget reads [`PropertyEditorPolicy::tab_at_row_end`] and
//! [`PropertyEditorPolicy::tab_at_last_cell`] for Tab traversal. The remaining
//! fields are stored configuration; they do not enable their named behavior.
//! In particular, hover updates and cross-cell cancellation follow the existing
//! input paths independently of those stored preferences.

/// Raw per-instance interaction configuration retained by PropertyEditor.
///
/// Only `tab_at_row_end` and `tab_at_last_cell` are consulted by current consumers.
/// Other fields preserve their public configuration values without enforcing the
/// corresponding interaction. Installing a policy does not mutate an active edit,
/// change focus or schedule a frame.
#[derive(Clone, Debug)]
pub struct PropertyEditorPolicy {
    /// Stored row-axis wrap preference; current row navigation does not read it.
    pub wrap_row_axis:               WrapBehavior,
    /// Stored column-axis wrap preference; current column navigation does not read it.
    pub wrap_column_axis:            WrapBehavior,
    /// Behavior at a row's last or first navigable column during forward or reverse Tab traversal.
    pub tab_at_row_end:              TabRowEnd,
    /// Behavior at the overall forward or reverse Tab boundary.
    pub tab_at_last_cell:            TabBoundary,
    /// Stored edit-entry preference; current activation and double-click paths do not read it.
    pub edit_trigger:                EditTrigger,
    /// Stored cell-press preference; current pointer selection does not consult it.
    pub pointer_down_on_cell:        PointerDownAction,
    /// Stored hover preference; current Body updates hover regardless of this value.
    pub hover:                       HoverAction,
    /// Stored edit disposition for blur; current facade blur changes focus state and invalidation only.
    pub blur_disposition:            EditDisposition,
    /// Stored cross-cell edit disposition; current cross-cell input requests cancellation independently.
    pub click_elsewhere_disposition: EditDisposition,
    /// Stored band cursor-column preference; current bands use whole-row focus without consulting it.
    pub section_row_cursor_column:   SectionCursorColumn,
    /// Stored header-click preference; current header handling does not dispatch sorting from it.
    pub header_click:                HeaderClickAction,
    /// Stored empty-area click preference; current input does not consult it.
    pub empty_area_click:            EmptyAreaClickAction,
}

// Interaction vocabulary retained by the policy value.

/// Stored preference for navigation beyond an axis boundary.
#[derive(Copy, Clone, Debug)]
pub enum WrapBehavior {
    /// Keep the cursor at the boundary.
    NoWrap,
    /// Request wrapping to the opposite end of the axis.
    Wrap,
}

/// Tab traversal preference when an adjacent row exists.
#[derive(Copy, Clone, Debug)]
pub enum TabRowEnd {
    /// Attempt the next or previous row, then choose its leading or trailing navigable column.
    WrapToNextRow,
    /// Consume the boundary Tab without moving to another row.
    StayInRow,
}

/// Tab traversal preference at the overall forward or reverse boundary.
#[derive(Copy, Clone, Debug)]
pub enum TabBoundary {
    /// Consume the boundary Tab without movement.
    NoOp,
    /// Attempt the first or last row and the corresponding edge column.
    WrapToFirstCell,
}

/// Stored preference for initiating an edit; current input does not consult it.
#[derive(Copy, Clone, Debug)]
pub enum EditTrigger {
    /// Prefer edit entry from a single click.
    SingleClick,
    /// Prefer edit entry from a double-click.
    DoubleClick,
    /// Prefer edit entry from Enter or the `i` key.
    EnterOrI,
    /// Prefer explicit edit requests without an automatic trigger.
    ManualOnly,
}

/// Stored preference for a cell press; current Body selection uses its fixed path.
#[derive(Copy, Clone, Debug)]
pub enum PointerDownAction {
    /// Request cursor movement without edit entry.
    MoveCursor,
    /// Request cursor movement followed by edit entry.
    MoveCursorAndBeginEdit,
}

/// Stored hover preference; current hover updates are unconditional.
#[derive(Copy, Clone, Debug)]
pub enum HoverAction {
    /// Request no hover highlight.
    None,
    /// Request hover highlighting.
    Highlight,
}

/// Stored preference for ending an edit on blur or another-cell input.
#[derive(Copy, Clone, Debug)]
pub enum EditDisposition {
    /// Request committing the working value.
    Commit,
    /// Request cancelling the active edit.
    Cancel,
}

/// Retained cursor-column preference for bands; current band focus does not read it.
#[derive(Copy, Clone, Debug)]
pub enum SectionCursorColumn {
    /// Request the first structural column.
    FirstNonData,
    /// Request the first column regardless of kind.
    FirstColumn,
}

/// Stored header-click preference; it does not install a sort implementation.
#[derive(Copy, Clone, Debug)]
pub enum HeaderClickAction {
    /// Request no header-click action.
    None,
    /// Request a data-layer sort action.
    Sort,
}

/// Stored preference for clicks below the rows; current input does not read it.
#[derive(Copy, Clone, Debug)]
pub enum EmptyAreaClickAction {
    /// Request focus for the editor.
    FocusEditor,
    /// Request no action.
    NoOp,
}

// Preserve the complete constructor defaults, including stored-only preferences.

impl Default for PropertyEditorPolicy {
    /// Uses `NoWrap` on both axes, `WrapToNextRow` and `NoOp` for Tab boundaries,
    /// `DoubleClick`, `MoveCursor`, `Highlight`, `Commit` for both edit dispositions,
    /// `FirstNonData`, header `None` and `FocusEditor` for empty-area clicks.
    fn default() -> Self {
        Self {
            wrap_row_axis:               WrapBehavior::NoWrap,
            wrap_column_axis:            WrapBehavior::NoWrap,
            tab_at_row_end:              TabRowEnd::WrapToNextRow,
            tab_at_last_cell:            TabBoundary::NoOp,
            edit_trigger:                EditTrigger::DoubleClick,
            pointer_down_on_cell:        PointerDownAction::MoveCursor,
            hover:                       HoverAction::Highlight,
            blur_disposition:            EditDisposition::Commit,
            click_elsewhere_disposition: EditDisposition::Commit,
            section_row_cursor_column:   SectionCursorColumn::FirstNonData,
            header_click:                HeaderClickAction::None,
            empty_area_click:            EmptyAreaClickAction::FocusEditor,
        }
    }
}
