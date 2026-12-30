// Retained ListView facade: fixed header, ScrollArea body and separate footer.
// Shared data/selection/cell state remains in ListViewCore; the facade owns
// header input, configuration, resize/reorder presentation and band layout.

use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
};

#[cfg(test)]
use crate::widgets::tabular_view::row::RowProjection;
use crate::{
    core::{
        animation::{Animation, Easing, TransitionHandle},
        event::{Event, EventPhase, KeyCode, KeyEvent, PointerButton, PointerEventKind},
        icon::{IconId, IconSize},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size, snap_to_physical},
        paint::{LAYER_OVERLAY, LAYER_SCROLLBAR, RoundedCorners, ZIndex},
        scroll_container::HorizontalScrollLink,
        text_engine::{GlyphRun, TextEngine, UiText, compute_control_text_baseline_y},
        theme::{ControlChromeCategory, ControlChromeState, ControlValidationState},
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::tabular::row_expansion::{ExpandedHeightPolicy, ExpansionPolicy},
    platform::font_manager::DesktopFont,
    utils::id::WidgetInternalId,
    widgets::{
        scroll_area::ScrollArea,
        tabular_view::{
            column::{ColumnId, ColumnScrollDomain},
            data_adapter::{CellValue, DataSource, SortOperation, ValueState},
            header::shape_stock_data_caption,
            intent_policy::{IntentContext, IntentInput, TabularIntentPolicy},
            intents::{ReorderIntent, TabularIntent},
            row::RowId,
        },
    },
};

use super::{
    body::ListViewBody,
    cell_painter::CellPainter,
    column_config_overlay::{ColumnConfigAction, ColumnConfigOverlayPanel},
    core::{ListViewCore, ResizeState},
    footer::ListViewFooter,
};

use crate::widgets::tabular_view::{
    column_config::{ColumnConfigurationState, ColumnMetaSnapshot},
    view_config,
};

// Horizontal separator hit allowance in local logical coordinates.
const SEPARATOR_HIT_HALF_WIDTH: f32 = 3.0;
const DEFAULT_HEADER_HEIGHT: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ResizeSeparatorHit {
    column_id: ColumnId,
}
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ListViewColumnProbeEntry {
    pub column_id:            ColumnId,
    pub display_index:        usize,
    pub visible:              bool,
    pub resizable:            bool,
    pub reorderable:          bool,
    pub scroll_domain:        ColumnScrollDomain,
    pub preferred_width:      f32,
    pub resolved_x_offset:    Option<f32>,
    pub resolved_width:       Option<f32>,
    pub min_width:            f32,
    pub max_width:            Option<f32>,
    pub separator_x_content:  Option<f32>,
    pub separator_x_viewport: Option<f32>,
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListViewRealizedCellProbeEntry {
    pub row_id:        RowId,
    pub column_id:     ColumnId,
    pub rect:          RectF,
    pub content_state: ValueState<CellValue>,
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListViewStructuralProbeEntry {
    pub widget_id:                   u64,
    pub root_rect:                   RectF,
    pub header_rect:                 RectF,
    pub body_rect:                   RectF,
    pub footer_rect:                 RectF,
    pub horizontal_scroll_offset:    f32,
    pub vertical_scroll_offset:      f32,
    pub resize_state:                &'static str,
    pub active_resize_separator:     Option<ColumnId>,
    pub hovered_separator:           Option<ColumnId>,
    pub pointer_in_expansion_region: bool,
    pub selected_rows:               Vec<u64>,
    pub focused_row:                 Option<u64>,
}

// Reorder retains capture while Armed; Active additionally lifts the column.
enum ColumnDragState {
    Idle,
    Armed {
        column_id:      ColumnId,
        start_global_x: f32,
        reorderable:    bool,
        additive_sort:  bool,
        /// Snapshot of column order at arm time for revert.
        order_snapshot: Vec<ColumnId>,
    },
    Active {
        column_id:        ColumnId,
        start_global_x:   f32,
        /// Current pointer global X for ghost positioning.
        current_global_x: f32,
        /// Snapshot of column order at arm time for revert.
        order_snapshot:   Vec<ColumnId>,
    },
}

struct ColumnDragCandidate {
    order:         Vec<ColumnId>,
    slide_targets: HashMap<ColumnId, f32>,
}

struct HeaderCellVisualState {
    hover_t:      f32,
    hover_anim:   Option<TransitionHandle>,
    pressed_t:    f32,
    pressed_anim: Option<TransitionHandle>,
}

impl Default for HeaderCellVisualState {
    fn default() -> Self {
        Self {
            hover_t:      0.0,
            hover_anim:   None,
            pressed_t:    0.0,
            pressed_anim: None,
        }
    }
}

const DRAG_GHOST_SHADOW_LAYER: ZIndex = LAYER_OVERLAY;
const DRAG_GHOST_SURFACE_LAYER: ZIndex = LAYER_OVERLAY + 1;
const DRAG_GHOST_ROW_LAYER: ZIndex = LAYER_OVERLAY + 2;
const DRAG_GHOST_CHROME_LAYER: ZIndex = LAYER_OVERLAY + 3;
const DRAG_GHOST_TEXT_LAYER: ZIndex = LAYER_OVERLAY + 4;
const DRAG_GHOST_BORDER_LAYER: ZIndex = LAYER_OVERLAY + 5;
const HEADER_CHROME_LAYER: ZIndex = LAYER_SCROLLBAR + 1;
const HEADER_HIGHLIGHT_LAYER: ZIndex = HEADER_CHROME_LAYER + 1;
const HEADER_TINT_LAYER: ZIndex = HEADER_HIGHLIGHT_LAYER + 1;
const HEADER_FEEDBACK_LAYER: ZIndex = HEADER_TINT_LAYER + 1;
const HEADER_TEXT_LAYER: ZIndex = HEADER_FEEDBACK_LAYER + 1;
const HEADER_SEPARATOR_LAYER: ZIndex = HEADER_TEXT_LAYER + 1;
const HEADER_INTERACTION_LAYER: ZIndex = HEADER_SEPARATOR_LAYER + 1;

/// Closed retained list with a fixed header, scrollable body and separate footer.
///
/// Shares one core, cell-mechanics substrate and hierarchical substrate with its
/// body and footer. The data source owns row identity and ordering; selection,
/// row-axis focus, activation and contextual targets remain separate concepts.
///
/// Configure an unassembled value and use
/// [`list_view`](crate::core::composition::list_view) for ordinary mounting, or
/// wire the existing parts directly. Configuration setters do not automatically
/// invalidate a mounted tree. Consumer callbacks enqueue deferred work rather
/// than mutating application or tree state during routing.
///
/// Ordinary composition installs a `ScrollArea` as the first direct child,
/// a `ListViewBody` as its wired content and a `ListViewFooter` as the second
/// direct child, even at zero footer height. The facade paints the fixed header;
/// the separate footer child paints its own band. Both remain outside the
/// body's ScrollArea.
pub struct ListView<S: DataSource> {
    // One retained identity and core shared with the body and footer.
    id:   WidgetInternalId,
    core: Rc<RefCell<ListViewCore<S>>>,

    // Fixed bands, current body geometry and one-shot part construction.
    header_height:         f32,
    visible_header_height: f32,
    header_visible:        bool,
    footer_height:         f32,
    body_rect:             RectF,
    body_taken:            bool,
    footer_taken:          bool,

    // Layout-cached metrics for header shaping and event-time auto-size.
    body_font:              UiText,
    header_title_style:     Option<UiText>,
    header_baseline_offset: f32,
    text_padding:           f32,

    // Resize and reorder have separate capture lifetimes.
    // INV-RESIZE-OWNERSHIP: The facade drives resize state and width requests.
    // INV-RESIZE-CAPTURE: Resize captures on Armed movement; reorder arms separately.
    // INV-RESIZE-EXCLUSIVE: Active resize suppresses ordinary row interaction.
    // INV-RESIZE-DETERMINISTIC: Pointer displacement supplies width deltas.
    // INV-RESIZE-CLEAN-EXIT: Resize finalization retires its state and cues.
    resize_state:             ResizeState,
    drag_state:               ColumnDragState,
    pending_drag_value_paint: bool,

    // Header mouse presence is independent of per-column hit results.
    header_hovered_column:  Option<ColumnId>,
    header_pointer_present: bool,
    header_cell_visuals:    RefCell<HashMap<ColumnId, HeaderCellVisualState>>,

    // Event-time targets/handles; Update publishes samples used for retargeting.
    drag_slide_handles: RefCell<HashMap<ColumnId, TransitionHandle>>,
    drag_slide_values:  RefCell<HashMap<ColumnId, f32>>,
    drag_slide_targets: HashMap<ColumnId, f32>,

    // A facade-local metadata copy avoids holding core borrows in panel input.
    config_overlay:  ColumnConfigOverlayPanel,
    config_snapshot: Vec<ColumnMetaSnapshot>,

    // SPEC-HAL-176: Set only by the existing keyboard Capture callbacks.
    in_capture: bool,
}

impl<S: DataSource> ListView<S> {
    /// Creates a retained list and its shared core from `source`.
    ///
    /// Starts with Multi selection, 24-unit rows and header, a zero-height footer,
    /// the default cell painter, leading cell edges enabled and exterior edges
    /// disabled. Configure columns before supplying the unassembled value to
    /// [`list_view`](crate::core::composition::list_view). That recipe wires the
    /// existing parts; it does not call [`Self::finalize_config`] implicitly.
    ///
    /// Configuration and direct data mutation do not automatically invalidate a
    /// mounted tree. The caller retains ordinary scheduling and invalidation duties.
    pub fn new(source: S) -> Self {
        let core = Rc::new(RefCell::new(ListViewCore::new(source)));

        Self {
            id: WidgetInternalId::new(),
            core,
            header_height: DEFAULT_HEADER_HEIGHT,
            visible_header_height: DEFAULT_HEADER_HEIGHT,
            header_visible: true,
            footer_height: 0.0,
            body_rect: RectF::zero(),
            body_taken: false,
            footer_taken: false,
            body_font: UiText::new(14.0, None), // Default; updated from theme in layout
            header_title_style: None,
            header_baseline_offset: 0.0,
            text_padding: 6.0, // Default; updated from theme in layout
            resize_state: ResizeState::Idle,
            drag_state: ColumnDragState::Idle,
            pending_drag_value_paint: false,
            header_hovered_column: None,
            header_pointer_present: false,
            header_cell_visuals: RefCell::new(HashMap::new()),
            drag_slide_handles: RefCell::new(HashMap::new()),
            drag_slide_values: RefCell::new(HashMap::new()),
            drag_slide_targets: HashMap::new(),
            config_overlay: ColumnConfigOverlayPanel::new(),
            config_snapshot: Vec::new(),
            in_capture: false,
        }
    }

    /// Sets whether the body's idle leading exterior cell edge is shown.
    ///
    /// Enabled by default. Active cell cues and interior edges are unchanged; this
    /// builder stores the option without scheduling paint.
    pub fn with_leading_cell_edge_at_rest(self, visible: bool) -> Self {
        self.core.borrow_mut().leading_cell_edge_at_rest = visible;
        self
    }

    /// Sets whether the viewport's left and right exterior edges are shown.
    ///
    /// Disabled by default. Coincident cell and row cues own their portions of the
    /// body boundary. This builder stores the option without scheduling paint.
    pub fn with_exterior_edges(self, visible: bool) -> Self {
        self.core.borrow_mut().exterior_edges = visible;
        self
    }

    /// Adds a titled column with the supplied preferred width and returns its [`ColumnId`].
    ///
    /// Delegates column construction and geometry bookkeeping to the shared core.
    /// It does not invalidate a mounted tree.
    pub fn add_column(&mut self, title: &str, width: f32) -> ColumnId {
        self.core.borrow_mut().add_column(title, width)
    }

    /// Appends the supplied column and title, returning its existing [`ColumnId`].
    ///
    /// The caller must supply a suitable unique ID; this path adds no duplicate-ID
    /// check. It does not invalidate a mounted tree.
    pub fn add_column_raw(&mut self, title: &str, column: crate::widgets::tabular_view::column::Column) -> ColumnId {
        self.core.borrow_mut().add_column_raw(title, column)
    }

    /// Stores `(label, value)` options, label first, for inline string ComboBox editors in `id`.
    ///
    /// Replaces any prior options for that column. Body realization owns creating
    /// the actual editors; this setter neither mounts them nor schedules refresh.
    pub fn set_column_combo_options(&mut self, id: ColumnId, options: Vec<(String, String)>) {
        self.core.borrow_mut().set_column_combo_options(id, options);
    }

    fn cell_uses_combo_box_drag_proxy(core: &ListViewCore<S>, column_id: ColumnId, cell_value: &ValueState<CellValue>) -> bool {
        core.combo_box_options.contains_key(&column_id) && matches!(cell_value, ValueState::Ready(CellValue::String(_)))
    }

    fn drag_cell_presentation<'a>(core: &ListViewCore<S>, column_id: ColumnId, cell_value: &'a ValueState<CellValue>) -> (bool, Cow<'a, str>) {
        let use_combo_box_proxy = Self::cell_uses_combo_box_drag_proxy(core, column_id, cell_value);
        let text = match cell_value {
            ValueState::Ready(CellValue::String(text)) => Cow::Borrowed(text.as_str()),
            ValueState::Ready(CellValue::Int(n)) => Cow::Owned(n.to_string()),
            ValueState::Ready(CellValue::Float(f)) => Cow::Owned(format!("{f:.2}")),
            ValueState::Ready(CellValue::Bool(b)) => Cow::Owned(b.to_string()),
            ValueState::Ready(CellValue::DateTime(value)) => Cow::Owned(crate::widgets::tabular_view::data_adapter::date_time_cell_text(*value)),
            ValueState::Ready(CellValue::Null) => Cow::Borrowed("\u{2014}"),
            ValueState::Pending => Cow::Borrowed("..."),
            ValueState::Missing => Cow::Borrowed(""),
            ValueState::Denied { .. } => Cow::Borrowed("[denied]"),
            ValueState::Error { .. } => Cow::Borrowed("[error]"),
        };

        (use_combo_box_proxy, text)
    }

    #[cfg(test)]
    pub(crate) fn test_cell_uses_combo_box_drag_proxy(&self, column_id: ColumnId, cell_value: &ValueState<CellValue>) -> bool {
        let core = self.core.borrow();
        Self::cell_uses_combo_box_drag_proxy(&core, column_id, cell_value)
    }

    /// Sets column visibility, returning whether the model changed.
    ///
    /// A missing column or equal value returns `false`. A change invalidates shared
    /// column geometry and advances its revision, without invalidating the tree.
    /// Unlike the configuration overlay, this direct setter does not protect the
    /// last visible column.
    pub fn set_column_visible(&mut self, id: ColumnId, visible: bool) -> bool {
        self.core.borrow_mut().set_column_visible(id, visible)
    }

    /// Toggles column visibility, returning `false` for a missing column.
    ///
    /// A change invalidates shared column geometry and advances its revision.
    /// There is no last-visible-column guard or automatic tree invalidation.
    pub fn toggle_column_visible(&mut self, id: ColumnId) -> bool {
        self.core.borrow_mut().toggle_column_visible(id)
    }

    /// Returns whether the column exists and is currently visible.
    ///
    /// A missing [`ColumnId`] returns `false`.
    pub fn is_column_visible(&self, id: ColumnId) -> bool {
        self.core.borrow().is_column_visible(id)
    }

    /// Borrows the shared data adapter mutably.
    ///
    /// Release the guard before an incompatible core borrow or framework work.
    /// Adapter mutation alone does not schedule tree invalidation.
    ///
    /// # Panics
    ///
    /// Panics while the shared core has an outstanding incompatible borrow.
    pub fn adapter_mut(&mut self) -> std::cell::RefMut<'_, crate::widgets::tabular_view::data_adapter::DataAdapter<S>> {
        std::cell::RefMut::map(self.core.borrow_mut(), |c| &mut c.adapter)
    }

    /// Copies the provider-confirmed applied sort snapshot, if available.
    ///
    /// This is an observation of confirmed sorting, not a requested target or a
    /// subscription to later provider changes.
    pub fn applied_sort(&self) -> Option<crate::widgets::tabular_view::data_adapter::AppliedSortSnapshot> {
        self.core.borrow().applied_sort()
    }

    /// Submits a semantic sort operation through the data adapter.
    ///
    /// Processes current source invalidation after submission. An immediate
    /// `Applied` outcome saves its sort specification when a persistence key and
    /// store exist. Other outcomes do not take that immediate save path. The
    /// provider owns acceptance and row order; the caller owns tree invalidation.
    pub fn request_sort(&mut self, operation: SortOperation) -> crate::widgets::tabular_view::data_adapter::SortRequestOutcome {
        self.core.borrow_mut().request_sort(operation)
    }

    /// Requests the current provider baseline through [`Self::request_sort`].
    ///
    /// Returns `None` without a confirmed applied snapshot. This does not restore a
    /// cached startup row sequence or declare the requested baseline applied.
    pub fn clear_sort(&mut self) -> Option<crate::widgets::tabular_view::data_adapter::SortRequestOutcome> {
        let baseline = self.applied_sort()?.spec.baseline;
        Some(self.core.borrow_mut().request_sort(SortOperation::ClearToBaseline(baseline)))
    }

    /// Removes the stored sort preference and requests the provider baseline.
    ///
    /// Returns `None` without a confirmed applied snapshot. With a configured key
    /// and store, clears that preference before submitting directly to the adapter,
    /// then processes source invalidation. The direct submission avoids saving the
    /// reset as a new empty preference; no tree invalidation is scheduled.
    pub fn reset_sort_preference(&mut self) -> Option<crate::widgets::tabular_view::data_adapter::SortRequestOutcome> {
        self.core.borrow_mut().reset_sort_preference()
    }

    /// Synchronizes source invalidation and refreshes the realized viewport values.
    ///
    /// Returns early while column layout is unresolved. The current visible window
    /// can include overscan. During a lifted-column drag, only changed presentation
    /// of cells overlapping the body viewport sets the pending drag-paint flag.
    /// Other geometry and source effects remain those of the shared core; callers
    /// retain responsibility for lawful tree invalidation.
    pub fn refresh_visible_cells(&mut self) {
        let mut core = self.core.borrow_mut();
        core.sync_data_source();

        let lifted_column = {
            let hts = core.cms.hts();
            let Some(layout) = hts.try_column_layout() else {
                return;
            };

            match self.drag_state {
                ColumnDragState::Active { column_id, .. }
                    if !self.pending_drag_value_paint
                        && self.header_visible()
                        && self.body_rect.height > 0.0
                        && layout.header_slots().any(|slot| slot.column_id == column_id) =>
                {
                    Some(column_id)
                }
                _ => None,
            }
        };
        let viewport_height = core.viewport_height;
        let visible = core.visible_rows_for_viewport(viewport_height);
        let previous_lifted_values = lifted_column.map(|column_id| {
            // The realized window can include overscan. Only the lifted cells
            // overlapping the body viewport contribute visible paint.
            let scroll_y = core.cms.hts().scroll_offset() as f32;
            let viewport_bottom = scroll_y + self.body_rect.height;

            let values: Vec<_> = core
                .project_visible_rows(&visible)
                .into_iter()
                .filter(|row| row.y_offset + row.height > scroll_y && row.y_offset < viewport_bottom)
                .map(|row| {
                    let row_id = row.row_id.raw();
                    (row_id, core.realized_cell_value_state(row_id, column_id))
                })
                .collect();
            (column_id, values)
        });

        core.realize_visible_cells(&visible);
        if let Some((column_id, values)) = previous_lifted_values {
            self.pending_drag_value_paint = values.into_iter().any(|(row_id, previous)| {
                let current = core.realized_cell_value_state(row_id, column_id);
                Self::drag_cell_presentation(&core, column_id, &previous) != Self::drag_cell_presentation(&core, column_id, &current)
            });
        }
    }

    /// Replaces the cell painter and marks it as custom.
    ///
    /// The painter must handle every column, delegating ordinary text where needed
    /// to [`DefaultCellPainter`](super::cell_painter::DefaultCellPainter).
    /// This method does not schedule paint.
    pub fn set_cell_painter(&mut self, painter: Box<dyn CellPainter>) {
        let mut core = self.core.borrow_mut();
        core.cell_painter = painter;
        core.custom_cell_painter = true;
    }

    /// Configures the existing intent policy and ordered-selection settings.
    ///
    /// Before interaction locks the configuration, applies the policy's selection
    /// mode and interaction model. After locking, an equal policy returns `true`;
    /// a different policy returns `false` without partial application.
    pub fn set_intent_policy(&mut self, policy: TabularIntentPolicy) -> bool {
        self.core.borrow_mut().set_intent_policy(policy)
    }

    /// Copies the currently configured [`TabularIntentPolicy`].
    pub fn intent_policy(&self) -> TabularIntentPolicy {
        self.core.borrow().intent_policy
    }

    /// Returns the reducer-owned row-axis focus as a [`RowId`], if present.
    ///
    /// This is distinct from widget focus, selection membership and activation.
    pub fn focused_row(&self) -> Option<RowId> {
        self.core.borrow().focused_row()
    }

    /// Returns the current selected-key count.
    ///
    /// Includes the working selection during a transactional selection; it is not
    /// a count of focused, visible or realized rows.
    pub fn selection_count(&self) -> usize {
        self.core.borrow().selection.selection_count()
    }

    /// Replaces the callback observing committed row-axis focus changes.
    ///
    /// Receives `Option<RowId>` after pointer or keyboard dispatch changes focus
    /// and after internal core borrows end. Installation does not invoke it.
    /// Focus observation alone implies neither selection nor activation.
    ///
    /// Queue application work for a lawful deferred boundary. Do not mutate the
    /// widget tree, application state, layout, navigation or other widgets during
    /// event routing.
    pub fn set_focused_row_callback<F>(&mut self, callback: F)
    where
        F: Fn(Option<RowId>) + 'static,
    {
        self.core.borrow_mut().focused_row_callback = Some(Rc::new(callback));
    }

    /// Replaces the callback for an admitted secondary row press.
    ///
    /// Receives the invoked [`RowId`], canonical global logical point and borrowed
    /// target snapshot. A selected hit retains the full selection and focus;
    /// an unselected hit first becomes the sole selected target. The snapshot
    /// includes selected identities beyond the visible window.
    ///
    /// Runs after internal borrows and ordinary focus notifications. Copy any
    /// needed target identities before queuing deferred work: the slice lasts only
    /// for the callback. Neither row activation nor domain-command permission is
    /// implied, and the decorative context row does not define the target set.
    pub fn set_row_context_callback<F>(&mut self, callback: F)
    where
        F: Fn(RowId, crate::core::math::Point, &[RowId]) + 'static,
    {
        self.core.borrow_mut().row_context_callback = Some(Rc::new(callback));
    }

    /// Sets the decorative invocation row for an open context menu.
    ///
    /// Returns `false` for an equal value. Does not change selection or focus or
    /// emit a callback. On change, the caller invalidates the mounted body's paint;
    /// this projection does not define the menu's command targets.
    pub fn set_context_row(&mut self, row: Option<RowId>) -> bool {
        let mut core = self.core.borrow_mut();
        if core.context_row == row {
            return false;
        }

        core.context_row = row;
        true
    }

    /// Projects one application subject without changing selection, focus or reveal
    /// (HAL-347 §13). An equal projection is inert. On change, invalidate only the
    /// mounted body's paint through the ordinary composition owner.
    ///
    /// ```
    /// use halcyon::widgets::{list_view::ListView, tabular_view::data_adapter::DataSource};
    /// use halcyon::widgets::tabular_view::row::RowId;
    /// fn project_subject<S: DataSource>(table: &mut ListView<S>, subject: Option<RowId>) {
    ///     let _changed = table.set_subject_row(subject);
    /// }
    /// ```
    pub fn set_subject_row(&mut self, row: Option<RowId>) -> bool {
        let mut core = self.core.borrow_mut();
        if core.subject_row == row {
            return false;
        }

        core.subject_row = row;
        true
    }

    /// Replaces the callback for policy-produced row activation.
    ///
    /// Receives the activated [`RowId`] after dispatch releases internal borrows;
    /// installation does not invoke it. Activation is separate from row focus and
    /// selection and does not grant permission to execute a domain action.
    ///
    /// Queue the identity for deferred application validation and work. Ending a
    /// core borrow does not authorize tree or application mutation during routing.
    pub fn set_activation_callback<F: Fn(RowId) + 'static>(&mut self, callback: F) {
        self.core.borrow_mut().activation_callback = Some(std::rc::Rc::new(callback));
    }

    /// Stores the factory used to construct expanded-row widgets.
    ///
    /// Body Layout takes the factory into its existing expansion host. A mounted
    /// expanded widget is removed when its expansion is retired; a later expansion
    /// can call the factory again. This is not a once-per-[`RowId`]-lifetime cache.
    ///
    /// The factory is `Fn`; keep application effects out of construction. This
    /// setter does not enable expansion, mount a child or schedule layout.
    pub fn set_row_widget_factory(&mut self, f: impl Fn(RowId) -> Box<dyn Widget> + 'static) {
        self.core.borrow_mut().row_widget_factory = Some(Box::new(f));
    }

    /// Sets the substrate's row expansion policy.
    ///
    /// Also sets `intent_policy.expansion_enabled` according to whether the policy
    /// is disabled. Factory construction, input routing and layout remain with
    /// their existing owners; this setter does not invalidate the tree.
    pub fn set_expansion_policy(&mut self, policy: ExpansionPolicy) {
        let mut core = self.core.borrow_mut();
        let enabled = !matches!(policy, ExpansionPolicy::Disabled);
        core.cms.hts_mut().set_expansion_policy(policy);
        core.intent_policy.expansion_enabled = enabled;
    }

    /// Stores how expanded-row height is allocated.
    ///
    /// The existing host uses fixed, capped or natural child height according to
    /// [`ExpandedHeightPolicy`]. Its initial natural-height allocation uses the
    /// current 200-unit fallback before child measurement. This setter performs no
    /// tree invalidation.
    pub fn set_expanded_height_policy(&mut self, policy: ExpandedHeightPolicy) {
        self.core.borrow_mut().cms.hts_mut().set_expanded_height_policy(policy);
    }

    /// Creates and takes the body's unwired [`ScrollArea`] once.
    ///
    /// The ordinary [`list_view`](crate::core::composition::list_view) recipe owns
    /// this call. Direct assembly must mount it as the first child, install a body
    /// as its content and wire the actual nodes; this method mounts nothing.
    ///
    /// # Panics
    ///
    /// Panics if called more than once for this list.
    pub fn take_body_scroll_area(&mut self) -> ScrollArea {
        if self.body_taken {
            panic!("ListView::take_body_scroll_area() called more than once");
        }
        self.body_taken = true;

        // Create ScrollArea (unwired - will be wired when added to tree).
        // The body widget will be added as ScrollArea's content child.
        ScrollArea::new_unwired()
    }

    /// Creates a [`ListViewBody`] sharing this list's core.
    ///
    /// This constructs a value without mounting or wiring it and has no one-shot
    /// check. Ordinary composition installs it as the body's ScrollArea content.
    pub fn create_body_widget(&self) -> ListViewBody<S> {
        ListViewBody::new(self.core.clone())
    }

    /// Creates the shared [`ListViewFooter`] once.
    ///
    /// The footer remains the second structural child even with zero height.
    /// Ordinary composition installs `children[0]` as the body ScrollArea and
    /// `children[1]` as the footer. This method does not mount either child.
    ///
    /// # Panics
    ///
    /// Panics if called more than once for this list.
    pub fn create_footer_widget(&mut self) -> ListViewFooter<S> {
        if self.footer_taken {
            panic!("ListView::create_footer_widget() called more than once");
        }
        self.footer_taken = true;

        ListViewFooter::new(self.core.clone())
    }

    /// Stores the raw footer height.
    ///
    /// The default is zero; the footer still exists structurally. Positive height
    /// exposes its separator band. This setter performs no validation or tree
    /// invalidation.
    pub fn set_footer_height(&mut self, height: f32) {
        self.footer_height = height;
    }

    /// Shows or omits the fixed header band.
    ///
    /// Uses the last resolved extent (initially 24 units) when visible and zero
    /// when hidden. Hiding also closes the configuration overlay.
    /// The body then starts at the top of the list and the
    /// footer remains structural. Configure before mounting or arrange the
    /// necessary tree invalidation after a change.
    pub fn set_header_visible(&mut self, visible: bool) {
        self.header_visible = visible;
        self.header_height = if visible { self.visible_header_height } else { 0.0 };
        if !visible {
            self.core.borrow_mut().config_overlay_open = false;
        }
    }

    /// Returns whether the header is shown.
    pub fn header_visible(&self) -> bool {
        self.header_visible
    }

    /// Stores the view identifier used to form a persistence key.
    ///
    /// An empty identifier disables the key. This builder does not load or save
    /// preferences; use [`Self::finalize_config`] for initial restoration.
    pub fn with_view_id(self, view_id: &str) -> Self {
        self.core.borrow_mut().view_id = Some(view_id.to_string());
        self
    }

    /// Stores the application namespace used in the persistence key.
    ///
    /// When absent, key construction uses `"default"`. This builder does not load
    /// or save preferences.
    pub fn with_app_namespace(self, ns: &str) -> Self {
        self.core.borrow_mut().app_namespace = Some(ns.to_string());
        self
    }

    /// Stores the backend for optional view preferences.
    ///
    /// Replaces any previous store without loading or saving. The backend defines
    /// persistence semantics, including durability. [`Self::finalize_config`]
    /// performs initial restoration when a key is available.
    pub fn with_config_store(self, store: Box<dyn view_config::ViewConfigStore>) -> Self {
        self.core.borrow_mut().config_store = Some(store);
        self
    }

    /// Stores a custom painter, as [`Self::set_cell_painter`] does.
    ///
    /// It must handle every column or delegate to the default painter. This
    /// builder does not schedule paint.
    pub fn with_cell_painter(self, painter: Box<dyn super::cell_painter::CellPainter>) -> Self {
        let mut core = self.core.borrow_mut();
        core.cell_painter = painter;
        core.custom_cell_painter = true;
        drop(core);
        self
    }

    /// Captures the column baseline, restores optional preferences and snapshots the header configuration.
    ///
    /// Call after adding columns and before initial presentation. When a key and
    /// store provide JSON, applies the current column-configuration path and submits
    /// any restored sort specification to the provider. Restoration is a request,
    /// not confirmation of applied sorting.
    ///
    /// There is no one-shot guard. Ordinary composition does not call this method
    /// implicitly, and this method does not schedule tree invalidation.
    pub fn finalize_config(&mut self) {
        let mut core = self.core.borrow_mut();

        // Capture baseline.
        let default_config = ColumnConfigurationState::default_from_model(&*core.column_model());
        core.default_column_config = Some(default_config);

        // Load persisted config if available.
        // Load raw JSON first, then apply (avoids borrow conflict between store and substrate).
        if let Some(key) = core.view_config_key() {
            let raw_json = core.config_store.as_ref().and_then(|s| s.load(&key));
            if let Some(raw) = raw_json {
                // Guard discipline (SPEC-HAL-337 INV-337-A1): bind the parse
                // result in its own statement so the column-model guard drops
                // here — an if-let scrutinee's temporaries live through the
                // block and would hold `core` immutably across the mutable
                // call below (E0502).
                let config = view_config::column_config_from_raw_json(&key, raw.clone(), &*core.column_model());
                if let Some(config) = config {
                    core.apply_column_configuration(&config);
                }

                if let Some(spec) = view_config::sort_preference_from_raw_json(&key, &raw) {
                    core.request_sort(SortOperation::ApplySpec(spec));
                }
            }
        }

        // Build initial snapshot.
        drop(core);
        self.config_snapshot = self.core.borrow().build_column_snapshot();
    }

    /// Stores the shared horizontal offset and freeze flag for direct assembly.
    ///
    /// Header, body and footer use the same link; resize and reorder use the flag
    /// to freeze horizontal scrolling. The caller must connect the same values to
    /// the actual ScrollArea. Ordinary composition wires this relationship; this
    /// setter mounts and invalidates nothing.
    pub fn set_horizontal_scroll_link(&mut self, link: HorizontalScrollLink, freeze: Rc<Cell<bool>>) {
        let mut core = self.core.borrow_mut();
        core.horizontal_scroll_link = Some(link);
        core.horizontal_scroll_freeze = Some(freeze);
    }

    /// Returns the core's current extent projection.
    ///
    /// Exact, lower-bound and upper-bound extents use their reported count; a
    /// bounded extent uses its lower bound. Unknown or streaming extents use the
    /// legacy row-ID length. The result is not necessarily exact provider
    /// cardinality and does not imply full row materialization.
    pub fn row_count(&self) -> usize {
        self.core.borrow().row_count()
    }

    /// Returns current content height plus the stored header and footer heights.
    ///
    /// This geometry query does not allocate the list: Layout still uses the
    /// parent's constraints. After source invalidation, synchronize through
    /// [`Self::refresh_visible_cells`] before reading updated content geometry.
    pub fn natural_height(&self) -> f32 {
        self.header_height + self.core.borrow().content_height() + self.footer_height
    }

    #[cfg(test)]
    pub(crate) fn test_core_weak(&self) -> std::rc::Weak<RefCell<ListViewCore<S>>> {
        Rc::downgrade(&self.core)
    }

    #[cfg(test)]
    pub(crate) fn test_column_width(&self, column_id: ColumnId) -> Option<f32> {
        self.get_column_width(column_id)
    }

    #[cfg(test)]
    pub(crate) fn test_column_preferred_width(&self, column_id: ColumnId) -> Option<f32> {
        self.core.borrow().column_model().get(column_id).map(|column| column.preferred_width)
    }

    #[cfg(test)]
    pub(crate) fn test_commit_column_resize(&mut self, column_id: ColumnId, width: f32) -> Option<f32> {
        let applied = self.apply_column_width(column_id, width);
        if applied.is_some() {
            self.commit_resize();
        }
        applied
    }

    #[cfg(test)]
    pub(crate) fn test_column_probe_entries(&self) -> Vec<ListViewColumnProbeEntry> {
        let core = self.core.borrow();
        let columns: Vec<_> = core.column_model().columns().iter().cloned().collect();
        let slots: Vec<_> = core.cms.hts().column_layout().body_slots().collect();
        let horizontal_scroll = core.horizontal_scroll_link.as_ref().map_or(0.0, |link| link.get());

        columns
            .into_iter()
            .enumerate()
            .map(|(display_index, column)| {
                let slot = slots.iter().find(|slot| slot.column_id == column.id).copied();
                let separator_x_content = slot.map(|slot| slot.x + slot.width - 1.0);
                let separator_x_viewport = slot.map(|slot| {
                    if slot.scroll_domain == ColumnScrollDomain::Scrollable {
                        slot.x + slot.width - horizontal_scroll - 1.0
                    } else {
                        slot.x + slot.width - 1.0
                    }
                });

                ListViewColumnProbeEntry {
                    column_id: column.id,
                    display_index,
                    visible: column.visible,
                    resizable: column.resizable,
                    reorderable: column.reorderable,
                    scroll_domain: column.scroll_domain,
                    preferred_width: column.preferred_width,
                    resolved_x_offset: slot.map(|slot| slot.x),
                    resolved_width: slot.map(|slot| slot.width),
                    min_width: column.min_width,
                    max_width: column.max_width.is_finite().then_some(column.max_width),
                    separator_x_content,
                    separator_x_viewport,
                }
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn test_realized_row_projections(&self) -> Vec<RowProjection> {
        self.core.borrow().visible_row_projections()
    }

    #[cfg(test)]
    pub(crate) fn test_realized_cell_probe_entries(&self) -> Vec<ListViewRealizedCellProbeEntry> {
        let core = self.core.borrow();
        let rows = core.visible_row_projections();
        let slots: Vec<_> = core.cms.hts().column_layout().body_slots().collect();
        let mut entries = Vec::new();

        for row in rows {
            for slot in &slots {
                entries.push(ListViewRealizedCellProbeEntry {
                    row_id:        row.row_id,
                    column_id:     slot.column_id,
                    rect:          RectF::new(slot.x, row.y_offset, slot.width, row.height),
                    content_state: core.realized_cell_value_state(row.row_id.raw(), slot.column_id),
                });
            }
        }

        entries
    }

    #[cfg(test)]
    pub(crate) fn test_structural_probe_entry(&self) -> ListViewStructuralProbeEntry {
        let core = self.core.borrow();
        let horizontal_scroll_offset = core.horizontal_scroll_link.as_ref().map_or(0.0, |link| link.get());
        let vertical_scroll_offset = core.cms.hts().scroll_offset() as f32;
        let root_rect = RectF::new(0.0, 0.0, self.body_rect.width, self.header_height + self.body_rect.height + self.footer_height);
        let header_rect = RectF::new(0.0, 0.0, self.body_rect.width, self.header_height);
        let footer_rect = RectF::new(0.0, self.header_height + self.body_rect.height, self.body_rect.width, self.footer_height);
        let mut selected_rows: Vec<u64> = core.selection.selected_keys.iter().map(|row_id| row_id.raw()).collect();
        selected_rows.sort_unstable();

        ListViewStructuralProbeEntry {
            widget_id: self.id.0,
            root_rect,
            header_rect,
            body_rect: self.body_rect,
            footer_rect,
            horizontal_scroll_offset,
            vertical_scroll_offset,
            resize_state: match self.resize_state {
                ResizeState::Idle => "idle",
                ResizeState::Armed { .. } => "armed",
                ResizeState::Dragging { .. } => "dragging",
            },
            active_resize_separator: core.active_resize_separator,
            hovered_separator: core.hovered_separator,
            pointer_in_expansion_region: false,
            selected_rows,
            focused_row: core.focused_row().map(|row_id| row_id.raw()),
        }
    }

    // Keyboard policy dispatch releases core borrows before consumer callbacks.

    fn invalidate_body_paint(&self, cx: &mut EventContext) {
        if let Some(body_id) = self.core.borrow().body_widget_id {
            cx.invalidate_paint_by_id(body_id);
        }
    }

    fn handle_keyboard(&mut self, cx: &mut EventContext, event: &KeyEvent) -> bool {
        if !event.is_down {
            return false;
        }

        // INV-RESIZE-CLEAN-EXIT: Escape rolls back through the width authority.
        if event.key_code == KeyCode::Escape {
            if self.is_resize_active() {
                if matches!(self.resize_state, ResizeState::Dragging { .. }) {
                    cx.release_pointer();
                }
                self.cancel_resize();
                return true;
            }

            if !matches!(self.drag_state, ColumnDragState::Idle) {
                cx.release_pointer();
                self.cancel_drag_reorder(cx);
                return true;
            }

            // HAL-328 §21 owns residual row dismissal through the semantic
            // method below. Raw keys retain only resize/reorder cancellation.
            return false;
        }

        // SPEC-HAL-200: Resolve the navigation target before policy interpretation.
        let target_index = {
            let core = self.core.borrow();
            match event.key_code {
                KeyCode::Up => Some(core.compute_new_focus(-1)),
                KeyCode::Down => Some(core.compute_new_focus(1)),
                KeyCode::Home => Some(0usize),
                KeyCode::End => Some(core.row_count().saturating_sub(1)),
                KeyCode::PageUp => Some(core.page_navigation_target(true)),
                KeyCode::PageDown => Some(core.page_navigation_target(false)),
                // SPEC-HAL-313: Interpret delivered j/k keys as row navigation.
                KeyCode::Character('j') => Some(core.compute_new_focus(1)),
                KeyCode::Character('k') => Some(core.compute_new_focus(-1)),
                _ => None,
            }
        };

        if let Some(target_index) = target_index {
            // Extract policy (Copy) and build context with pre-resolved target.
            let (policy, target_row_id, focused) = {
                let core = self.core.borrow();
                let policy = core.intent_policy;
                let target_row_id = core.index_to_row_id(target_index);
                let focused = core.focused;
                (policy, target_row_id, focused)
            };

            if let Some(target_row_id) = target_row_id {
                // Interpret key through policy with pre-resolved target as focused_row.
                let context = IntentContext {
                    focused,
                    has_anchor: false,
                    is_editing: false,
                    focused_row: Some(target_row_id),
                    focused_row_expanded: false,
                };
                let input = IntentInput::KeyPress {
                    key:       event.key_code,
                    modifiers: event.modifiers,
                };
                let intents = policy.interpret(&input, &context);

                let callbacks = self.core.borrow_mut().dispatch_intents_and_focus(&intents, Some(target_row_id));
                if callbacks.presentation_changed() {
                    self.invalidate_body_paint(cx);
                }

                callbacks.invoke();
            } else {
                // No valid target (empty list). set_focus is a no-op but preserves behavior.
                self.core.borrow_mut().set_focus(target_index);
            }

            return true;
        }

        // SPEC-HAL-313: Other keys use the current focused row and expansion state.
        // FORBID-313-DIRECT-KEYCODE-1: Interpretation remains with IntentPolicy.
        // INV-313-FALLTHROUGH-1: Empty intents leave the event unconsumed.
        let (policy, focused_row, widget_focused, focused_row_expanded) = {
            let core = self.core.borrow();
            let focused_row = core.focused_row();
            let focused_row_expanded = focused_row.map(|r| core.cms.hts().expansion().is_expanded(r)).unwrap_or(false);
            (core.intent_policy, focused_row, core.focused, focused_row_expanded)
        };

        let context = IntentContext {
            focused: widget_focused,
            has_anchor: false,
            is_editing: false,
            focused_row,
            focused_row_expanded,
        };
        let input = IntentInput::KeyPress {
            key:       event.key_code,
            modifiers: event.modifiers,
        };
        let intents = policy.interpret(&input, &context);

        // INV-313-FALLTHROUGH-1: Empty intents → not consumed → Action System fallback.
        if intents.is_empty() {
            return false;
        }

        let callbacks = self.core.borrow_mut().dispatch_intents_and_focus(&intents, None);
        if callbacks.presentation_changed() {
            self.invalidate_body_paint(cx);
        }

        callbacks.invoke();

        // Post-dispatch: check for Activation and Expansion intents.
        let mut needs_invalidation = false;

        if intents.iter().any(|intent| matches!(intent, TabularIntent::Activation(_))) {
            needs_invalidation = true;
        }

        // Expansion intents require subtree invalidation for body re-layout.
        for intent in &intents {
            if matches!(intent, TabularIntent::Expansion(_)) {
                needs_invalidation = true;
                break;
            }
        }

        if needs_invalidation {
            cx.invalidate_subtree();
        }

        true
    }

    // Configuration-panel actions persist changes after their model guards.
    fn apply_config_action(&mut self, action: ColumnConfigAction, cx: &mut EventContext) {
        match action {
            ColumnConfigAction::ToggleVisibility(id) => {
                let mut core = self.core.borrow_mut();

                // Guard: don't hide last visible column.
                let visible_count = core.column_model().visible_columns().count();
                let currently_visible = core.is_column_visible(id);
                if currently_visible && visible_count <= 1 {
                    return;
                }

                core.set_column_visible(id, !currently_visible);

                // Save if persistence enabled.
                if let Some(key) = core.view_config_key() {
                    if let Some(ref store) = core.config_store {
                        view_config::save_column_config(&*core.column_model(), &key, store.as_ref());
                    }
                }

                if let Some(body_id) = core.body_widget_id {
                    drop(core);
                    cx.invalidate_layout_by_id(body_id);
                }
            }
            ColumnConfigAction::MoveUp(id) | ColumnConfigAction::MoveDown(id) => {
                let mut core = self.core.borrow_mut();
                let step = if matches!(action, ColumnConfigAction::MoveUp(_)) { -1 } else { 1 };
                let new_order = {
                    let model = core.column_model();
                    let Some((from, to)) = model.adjacent_reorder_indices(id, step) else {
                        return;
                    };

                    let mut order: Vec<_> = model.columns().iter().map(|column| column.id).collect();
                    order.swap(from, to);
                    order
                };

                if !core.reorder_columns(&new_order) {
                    return;
                }

                if let (Some(key), Some(store)) = (core.view_config_key(), &core.config_store) {
                    view_config::save_column_config(&core.column_model(), &key, store.as_ref());
                }

                if let Some(body_id) = core.body_widget_id {
                    drop(core);
                    cx.invalidate_layout_by_id(body_id);
                }
            }
            // The overlay owns the click even when its move is unavailable.
            ColumnConfigAction::BlockedMove => return,
            ColumnConfigAction::PinLeft(id) => {
                let mut core = self.core.borrow_mut();
                core.set_column_scroll_domain(id, ColumnScrollDomain::PinnedLeft);

                if let Some(key) = core.view_config_key() {
                    if let Some(ref store) = core.config_store {
                        view_config::save_column_config(&*core.column_model(), &key, store.as_ref());
                    }
                }

                if let Some(body_id) = core.body_widget_id {
                    drop(core);
                    cx.invalidate_layout_by_id(body_id);
                }
            }
            ColumnConfigAction::PinRight(id) => {
                let mut core = self.core.borrow_mut();
                core.set_column_scroll_domain(id, ColumnScrollDomain::PinnedRight);

                if let Some(key) = core.view_config_key() {
                    if let Some(ref store) = core.config_store {
                        view_config::save_column_config(&*core.column_model(), &key, store.as_ref());
                    }
                }

                if let Some(body_id) = core.body_widget_id {
                    drop(core);
                    cx.invalidate_layout_by_id(body_id);
                }
            }
            ColumnConfigAction::Unpin(id) => {
                let mut core = self.core.borrow_mut();
                core.set_column_scroll_domain(id, ColumnScrollDomain::Scrollable);

                if let Some(key) = core.view_config_key() {
                    if let Some(ref store) = core.config_store {
                        view_config::save_column_config(&*core.column_model(), &key, store.as_ref());
                    }
                }

                if let Some(body_id) = core.body_widget_id {
                    drop(core);
                    cx.invalidate_layout_by_id(body_id);
                }
            }
            ColumnConfigAction::ResetAll => {
                let mut core = self.core.borrow_mut();
                let baseline = core.applied_sort().map(|snapshot| snapshot.spec.baseline);

                if let Some(default_config) = core.default_column_config.clone() {
                    if !core.column_model().preserves_reorder_locks(&default_config.column_order) {
                        return;
                    }

                    core.apply_column_configuration(&default_config);
                }

                if let Some(key) = core.view_config_key() {
                    if let Some(ref store) = core.config_store {
                        store.clear(&key);
                    }
                }

                if let Some(baseline) = baseline {
                    core.adapter.request_sort(SortOperation::ClearToBaseline(baseline));
                    core.sync_data_source();
                }

                if let Some(body_id) = core.body_widget_id {
                    drop(core);
                    cx.invalidate_layout_by_id(body_id);
                }
            }
            ColumnConfigAction::Close => {
                let was_open = self.core.borrow().config_overlay_open;
                if was_open {
                    self.core.borrow_mut().config_overlay_open = false;
                    cx.invalidate_paint();
                }
            }
        }

        // Refresh the facade-local panel snapshot after a completed action.
        self.config_snapshot = self.core.borrow().build_column_snapshot();
    }

    // Hit detection only: no arm or capture, and no vertical restriction.
    // INV-HOVER-NO-CAPTURE / INV-HOVER-NO-DRAG: Resolve the adjacent separator
    // in the column's own pinned or scrollable coordinate domain.
    fn hit_test_separator(&self, local_x: f32) -> Option<ResizeSeparatorHit> {
        let core = self.core.borrow();

        // INV-RESIZE-HSCROLL-3: Convert viewport-local to content-local by adding scroll_x.
        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());

        // INV-SEPARATOR-PLACEMENT: Column resize separators are rendered and hit-tested
        // only between adjacent columns, never after the last column.
        let hts = core.cms.hts();
        let Some(column_layout) = hts.try_column_layout() else {
            return None;
        };

        let all_slots: Vec<_> = column_layout.header_slots().collect();
        for pair in all_slots.windows(2) {
            let left = pair[0];
            let sep_x = left.x + left.width - 1.0;

            // Pinned columns: test in viewport-local space (no scroll adjustment).
            // Scrollable columns: convert to content-local by adding scroll_x.
            let test_x = if left.scroll_domain != ColumnScrollDomain::Scrollable {
                local_x // pinned (left or right): viewport-local
            } else {
                local_x + scroll_x // scrollable: viewport → content
            };

            if (test_x - sep_x).abs() <= SEPARATOR_HIT_HALF_WIDTH {
                return Some(ResizeSeparatorHit { column_id: left.column_id });
            }
        }

        None
    }

    fn separator_target_resizable(&self, hit: ResizeSeparatorHit) -> bool {
        let core = self.core.borrow();
        let model = core.column_model();
        model.get(hit.column_id).map_or(true, |c| c.resizable)
    }

    /// Hit-test which column cell a local X coordinate falls within.
    fn hit_test_column(&self, local_x: f32) -> Option<ColumnId> {
        let core = self.core.borrow();
        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());
        let hts = core.cms.hts();
        let Some(column_layout) = hts.try_column_layout() else {
            return None;
        };

        for slot in column_layout.header_slots() {
            let slot_left = slot.x;
            let slot_right = slot_left + slot.width;
            let test_x = if slot.scroll_domain != ColumnScrollDomain::Scrollable { local_x } else { local_x + scroll_x };
            if test_x >= slot_left && test_x < slot_right {
                return Some(slot.column_id);
            }
        }
        None
    }

    /// Check if the platform-specific pin modifier is active (CMD on macOS, CTRL elsewhere).
    fn is_platform_pin_modifier(modifiers: &crate::core::event::Modifiers) -> bool {
        #[cfg(target_os = "macos")]
        {
            modifiers.meta && !modifiers.ctrl && !modifiers.alt && !modifiers.shift
        }
        #[cfg(not(target_os = "macos"))]
        {
            modifiers.ctrl && !modifiers.meta && !modifiers.alt && !modifiers.shift
        }
    }

    // Resize delegates width constraints to the substrate and persists on commit.

    /// Get the current width of a column.
    fn get_column_width(&self, column_id: ColumnId) -> Option<f32> {
        let core = self.core.borrow();
        let hts = core.cms.hts();
        hts.try_column_layout().and_then(|layout| layout.get(column_id).map(|slot| slot.width))
    }

    // INV-RESIZE-CLEAN-EXIT: Retire resize state and shared separator cues.
    // INV-HOVER-CLEAR-ON-FINALIZE: Do not keep hover after an outside release.
    fn finalize_resize(&mut self) {
        self.resize_state = ResizeState::Idle;
        let mut core = self.core.borrow_mut();
        core.active_resize_separator = None;
        core.hovered_separator = None;

        // INV-RESIZE-HSCROLL-2: Unfreeze horizontal scroll when resize ends.
        if let Some(ref freeze) = core.horizontal_scroll_freeze {
            freeze.set(false);
        }
    }

    fn commit_resize(&mut self) {
        self.finalize_resize();

        let core = self.core.borrow();
        let Some(key) = core.view_config_key() else {
            return;
        };

        let Some(store) = core.config_store.as_ref() else {
            return;
        };

        view_config::save_column_config(&*core.column_model(), &key, store.as_ref());
    }

    // INV-RESIZE-DETERMINISTIC: Submit the saved width through the same authority.
    // INV-RESIZE-CLEAN-EXIT: Finalize even when no dragging rollback is needed.
    fn cancel_resize(&mut self) {
        // Rollback widths if we were dragging.
        if let ResizeState::Dragging { column_id, rollback_width, .. } = self.resize_state {
            self.apply_column_width(column_id, rollback_width);
        }

        self.finalize_resize();
    }

    // INV-RESIZE-EXCLUSIVE: Armed and Dragging suppress ordinary row interaction.
    fn is_resize_active(&self) -> bool {
        !matches!(self.resize_state, ResizeState::Idle)
    }

    // INV-RESIZE-OWNERSHIP / SPEC-HAL-169 INVARIANT-5:
    // The substrate decides whether and how to constrain the proposed width.
    fn apply_column_width(&mut self, column_id: ColumnId, width: f32) -> Option<f32> {
        let mut core = self.core.borrow_mut();
        core.commit_user_resize(column_id, width)
    }

    // Reset the pointer origin after clamping so reversal responds immediately.
    fn apply_resize_delta(&mut self, column_id: ColumnId, start_x: f32, initial_width: f32, pointer_x: f32) -> (f32, f32) {
        let proposed_width = initial_width + (pointer_x - start_x);
        let Some(applied_width) = self.apply_column_width(column_id, proposed_width) else {
            return (start_x, initial_width);
        };

        if (applied_width - proposed_width).abs() > 0.001 {
            (pointer_x, applied_width)
        } else {
            (start_x, initial_width)
        }
    }

    // INV-AUTOSIZE-VISIBLE: Read only current visible row projections.
    // INV-AUTOSIZE-HEADER: Include shaped header width, then both text paddings.
    fn compute_auto_size_width(&self, column_id: ColumnId, text_engine: &mut dyn crate::core::text_engine::TextEngine) -> f32 {
        let core = self.core.borrow();

        // Start with header text width.
        let mut max_width: f32 = 0.0;
        if let Some(title) = core.column_titles.get(&column_id) {
            let (run, _) = self.shape_header_title(text_engine, title);
            max_width = run.width;
        }

        let visible_rows = core.visible_row_projections();
        for row_projection in visible_rows {
            let cell_value = core.adapter.read_cell(row_projection.row_id, column_id);
            let font = if matches!(cell_value, ValueState::Ready(CellValue::Int(_) | CellValue::Float(_))) {
                UiText::new(self.body_font.size, self.body_font.font.map(|_| DesktopFont::Medium))
            } else {
                self.body_font
            };
            let text = match cell_value {
                crate::widgets::tabular_view::data_adapter::ValueState::Ready(crate::widgets::tabular_view::data_adapter::CellValue::String(s)) => s,
                crate::widgets::tabular_view::data_adapter::ValueState::Ready(crate::widgets::tabular_view::data_adapter::CellValue::Int(n)) => {
                    format!("{}", n)
                }
                crate::widgets::tabular_view::data_adapter::ValueState::Ready(crate::widgets::tabular_view::data_adapter::CellValue::Float(f)) => {
                    format!("{:.2}", f)
                }
                crate::widgets::tabular_view::data_adapter::ValueState::Ready(crate::widgets::tabular_view::data_adapter::CellValue::Bool(b)) => {
                    format!("{}", b)
                }
                _ => String::new(),
            };

            if !text.is_empty() {
                let run = font.shape(text_engine, &text);
                max_width = max_width.max(run.width);
            }
        }

        // Add padding on both sides.
        max_width + self.text_padding * 2.0
    }

    fn shape_header_title(&self, text_engine: &mut dyn TextEngine, title: &str) -> (GlyphRun, f32) {
        let styled = shape_stock_data_caption(text_engine, title, self.header_title_style.as_ref());
        if self.body_font.font.is_some()
            && let Some(run) = styled
        {
            let y = compute_control_text_baseline_y(self.header_height, run.ascent, run.descent, self.header_baseline_offset) - run.ascent;
            return (run, y);
        }
        let regular = self.body_font.shape(text_engine, title);
        let text_y = (self.header_height - regular.height) * 0.5;

        if let Some(run) = styled {
            let baseline_offset = regular.ascent - run.ascent;
            return (run, text_y + baseline_offset);
        }

        (regular, text_y)
    }

    // Reorder candidates drive both visual sliding and the committed intent.

    /// Use the same admitted insertion for visual sliding and the full reorder intent.
    fn drag_reorder_candidate(&self, dragged_id: ColumnId, pointer_global_x: f32, rect: &RectF) -> Option<ColumnDragCandidate> {
        let core = self.core.borrow();
        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());
        let hts = core.cms.hts();
        let column_layout = hts.try_column_layout()?;
        let model = hts.column_model();
        let has_locks = model.columns().iter().any(|column| !column.reorderable);
        let mut slots: Vec<_> = column_layout.header_slots().collect();
        let dragged = *slots.iter().find(|slot| slot.column_id == dragged_id)?;
        let (fixed_start, scrollable_start) = if has_locks {
            // Each scroll domain projects model order independently. Only its
            // own visible slots can change the dragged column's insertion.
            slots.retain(|slot| slot.scroll_domain == dragged.scroll_domain);
            let start = slots.first()?.x;
            (start, start)
        } else {
            (0.0, column_layout.pinned_width())
        };
        let remaining = slots.iter().filter(|slot| slot.column_id != dragged_id);
        let base_x = rect.x.floor();

        // Locate the pointer in the closed-up geometry with the dragged slot removed.
        let mut fixed_x = fixed_start;
        let mut scrollable_x = scrollable_start;
        let mut proposed_index = 0;
        for slot in remaining.clone() {
            let viewport_x = if slot.scroll_domain == ColumnScrollDomain::Scrollable {
                let x = base_x + scrollable_x - scroll_x;
                scrollable_x += slot.width;
                x
            } else {
                let x = base_x + fixed_x;
                fixed_x += slot.width;
                x
            };

            if pointer_global_x < viewport_x + slot.width / 2.0 {
                break;
            }

            proposed_index += 1;
        }

        let (order, insertion) = if has_locks {
            let admitted: Vec<_> = slots.iter().map(|slot| slot.column_id).collect();
            model.locked_drag_candidate(dragged_id, &admitted, proposed_index)?
        } else {
            let mut order: Vec<_> = remaining.clone().map(|slot| slot.column_id).collect();
            order.insert(proposed_index, dragged_id);

            // Preserve the existing reconstruction for all-reorderable models.
            if order.len() < model.len() {
                let visible: HashSet<_> = order.iter().copied().collect();
                order.extend(model.columns().iter().map(|column| column.id).filter(|id| !visible.contains(id)));
            }
            (order, proposed_index)
        };

        let mut slide_targets = HashMap::with_capacity(slots.len() - 1);
        let mut fixed_x = fixed_start;
        let mut scrollable_x = scrollable_start;
        for (index, slot) in remaining.enumerate() {
            let x = if slot.scroll_domain == ColumnScrollDomain::Scrollable { &mut scrollable_x } else { &mut fixed_x };
            if index == insertion {
                *x += dragged.width;
            }
            slide_targets.insert(slot.column_id, *x);
            *x += slot.width;
        }

        Some(ColumnDragCandidate { order, slide_targets })
    }

    // Commit a changed admitted order, then restore parked editors.
    fn commit_drag_reorder(&mut self, cx: &mut EventContext) {
        if let ColumnDragState::Active {
            column_id, current_global_x, ..
        } = self.drag_state
            && let Some(rect) = cx.widget_global_rect()
            && let Some(candidate) = self.drag_reorder_candidate(column_id, current_global_x, &rect)
        {
            let mut core = self.core.borrow_mut();
            let unchanged = core.column_model().columns().iter().map(|column| column.id).eq(candidate.order.iter().copied());
            if !unchanged {
                core.dispatch_intent(&TabularIntent::Reorder(ReorderIntent::Apply { new_order: candidate.order }));
            }
        }

        // Restore editors parked for the drag even when the order did not change.
        self.finalize_drag_and_invalidate_body(cx);
    }

    // Rebuild the saved order with any newly present columns before finalizing.
    fn cancel_drag_reorder(&mut self, cx: &mut EventContext) {
        if let ColumnDragState::Active { ref order_snapshot, .. } | ColumnDragState::Armed { ref order_snapshot, .. } = self.drag_state {
            let snapshot = order_snapshot.clone();
            // Keep the full current column set required by ColumnModel::reorder.
            let mut core = self.core.borrow_mut();
            let mut restore_order = snapshot;
            for col in core.column_model().columns() {
                if !restore_order.contains(&col.id) {
                    restore_order.push(col.id);
                }
            }

            core.dispatch_intent(&TabularIntent::Reorder(ReorderIntent::Apply { new_order: restore_order }));
            drop(core);

            if let Some(body_id) = self.core.borrow().body_widget_id {
                cx.invalidate_layout_by_id(body_id);
            }
        }

        self.finalize_drag_and_invalidate_body(cx);
    }

    // Retire shared drag presentation, animation state and horizontal freeze.
    fn finalize_drag(&mut self) {
        self.drag_state = ColumnDragState::Idle;
        self.pending_drag_value_paint = false;
        self.drag_slide_handles.get_mut().clear();
        self.drag_slide_values.get_mut().clear();
        self.drag_slide_targets.clear();

        let mut core = self.core.borrow_mut();
        core.dragged_column_id = None;
        core.drag_visual_offsets = None;
        core.ghost_occlude_range = None;

        if let Some(ref freeze) = core.horizontal_scroll_freeze {
            freeze.set(false);
        }
    }

    fn finalize_drag_and_invalidate_body(&mut self, cx: &mut EventContext) {
        if let Some(column_id) = match &self.drag_state {
            ColumnDragState::Armed { column_id, .. } | ColumnDragState::Active { column_id, .. } => Some(*column_id),
            ColumnDragState::Idle => None,
        } {
            self.animate_header_pressed(cx, column_id, false);
        }

        let body_id = self.core.borrow().body_widget_id;
        self.finalize_drag();

        if let Some(body_id) = body_id {
            cx.invalidate_layout_by_id(body_id);
        }
    }

    fn animate_header_hovered(&self, cx: &mut EventContext, column_id: ColumnId, hovered: bool) {
        let mut visuals = self.header_cell_visuals.borrow_mut();
        let visual = visuals.entry(column_id).or_default();
        let target = if hovered { 1.0 } else { 0.0 };
        let animation = Animation {
            from:     visual.hover_t,
            to:       target,
            duration: if hovered { 0.12 } else { 0.08 },
            easing:   if hovered { Easing::EaseOut } else { Easing::EaseIn },
        };

        if let Some(handle) = cx.start_animation(animation) {
            visual.hover_anim = Some(handle);
        } else {
            visual.hover_t = target;
            visual.hover_anim = None;
        }
    }

    fn animate_header_pressed(&self, cx: &mut EventContext, column_id: ColumnId, pressed: bool) {
        let mut visuals = self.header_cell_visuals.borrow_mut();
        let visual = visuals.entry(column_id).or_default();
        let target = if pressed { 1.0 } else { 0.0 };
        let animation = Animation {
            from:     visual.pressed_t,
            to:       target,
            duration: if pressed { 0.035 } else { 0.08 },
            easing:   if pressed { Easing::EaseOut } else { Easing::EaseIn },
        };

        if let Some(handle) = cx.start_animation(animation) {
            visual.pressed_anim = Some(handle);
        } else {
            visual.pressed_t = target;
            visual.pressed_anim = None;
        }
    }

    fn header_settings_rect(&self, rect: RectF) -> RectF {
        let size = 24.0;
        RectF::new(rect.right() - size - 4.0, rect.y + (self.header_height - size) / 2.0, size, size)
    }

    // Header columns share HTS geometry with the body, but their presentation
    // ends at the fixed settings region, including its trailing margin.
    fn header_columns_rect(&self, rect: RectF) -> RectF {
        RectF::new(rect.x, rect.y, (self.header_settings_rect(rect).x - rect.x).max(0.0), self.header_height)
    }

    fn in_header_settings_region(&self, rect: RectF, global_pos: (f32, f32)) -> bool {
        global_pos.1 >= rect.y && global_pos.1 < rect.y + self.header_height && global_pos.0 >= self.header_columns_rect(rect).right()
    }

    fn hit_test_separator_at(&self, rect: RectF, global_pos: (f32, f32)) -> Option<ResizeSeparatorHit> {
        if self.in_header_settings_region(rect, global_pos) {
            return None;
        }

        // Body/footer separators keep their existing full-height hit path.
        self.hit_test_separator(global_pos.0 - rect.x)
    }

    fn update_header_hover(&mut self, cx: &mut EventContext, global_pos: (f32, f32)) {
        let next = cx.widget_global_rect().and_then(|rect| {
            let in_header =
                global_pos.1 >= rect.y && global_pos.1 < rect.y + self.header_height && global_pos.0 >= rect.x && global_pos.0 < rect.x + rect.width;
            if !in_header {
                return None;
            }

            if self.in_header_settings_region(rect, global_pos) {
                return None;
            }

            let local_x = global_pos.0 - rect.x;
            if self.hit_test_separator(local_x).is_some() {
                return None;
            }

            self.hit_test_column(local_x)
        });

        if next == self.header_hovered_column {
            return;
        }

        if let Some(previous) = self.header_hovered_column {
            self.animate_header_hovered(cx, previous, false);
        }
        if let Some(column_id) = next {
            self.animate_header_hovered(cx, column_id, true);
        }

        self.header_hovered_column = next;
    }

    fn update_header_pointer_presence(&mut self, cx: &mut EventContext, global_pos: Option<(f32, f32)>) {
        let present = global_pos.is_some_and(|pos| {
            cx.widget_global_rect()
                .is_some_and(|rect| pos.0 >= rect.x && pos.0 < rect.right() && pos.1 >= rect.y && pos.1 < rect.y + self.header_height)
        });

        if self.header_pointer_present != present {
            self.header_pointer_present = present;
            cx.invalidate_paint();
        }
    }

    fn clear_header_hover(&mut self, cx: &mut EventContext) {
        if let Some(column_id) = self.header_hovered_column.take() {
            self.animate_header_hovered(cx, column_id, false);
        }
    }

    // Header hover/press samples remain an existing Paint-local cache mutation;
    // drag-slide samples are separately published by Update.
    fn header_visual_snapshot(&self, cx: &mut PaintContext) -> HashMap<ColumnId, (f32, f32)> {
        let _allow = crate::core::rect_authority::AllowPaintMutationGuard::enter();
        let mut visuals = self.header_cell_visuals.borrow_mut();
        for visual in visuals.values_mut() {
            if let Some(handle) = visual.hover_anim {
                if let Some(value) = cx.get_animation::<f32>(handle) {
                    visual.hover_t = value;
                } else {
                    visual.hover_anim = None;
                }
            }
            if let Some(handle) = visual.pressed_anim {
                if let Some(value) = cx.get_animation::<f32>(handle) {
                    visual.pressed_t = value;
                } else {
                    visual.pressed_anim = None;
                }
            }
        }

        visuals.retain(|_, visual| visual.hover_anim.is_some() || visual.pressed_anim.is_some() || visual.hover_t > 0.001 || visual.pressed_t > 0.001);

        visuals
            .iter()
            .map(|(column_id, visual)| (*column_id, (visual.hover_t, visual.pressed_t)))
            .collect()
    }

    fn paint_combo_box_drag_proxy(cx: &mut PaintContext, rect: RectF, text: &str, padding_x: f32) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }

        let t = cx.theme;
        let scale = cx.scale_factor;
        let one_px = cx.one_px();
        let bx = snap_to_physical(rect.x, scale);
        let by = snap_to_physical(rect.y, scale);
        let br = snap_to_physical(rect.x + rect.width, scale);
        let bb = snap_to_physical(rect.y + rect.height, scale);
        let bw = (br - bx).max(0.0);
        let bh = (bb - by).max(0.0);
        let snapped = RectF::new(bx, by, bw, bh);
        let radius = t.chrome_radius(ControlChromeCategory::RecessedEditable, t.geometry.combo_box.radius, false);
        let chrome = t.control_chrome(ControlChromeCategory::RecessedEditable, ControlChromeState::Idle, ControlValidationState::Neutral);
        let edge_thick = one_px;
        let affordance_width = t.geometry.combo_box.affordance_width.min(snapped.width);

        cx.scene
            .push_rounded_rect(snapped, chrome.border_color, RoundedCorners::uniform(radius), DRAG_GHOST_CHROME_LAYER, None);
        let inset_rect = RectF::new(bx + edge_thick, by + edge_thick, (bw - edge_thick * 2.0).max(0.0), (bh - edge_thick * 2.0).max(0.0));
        cx.scene.push_rounded_rect(
            inset_rect,
            chrome.fill.unwrap_or(t.colors.surfaces.content),
            RoundedCorners::uniform((radius - edge_thick).max(0.0)),
            DRAG_GHOST_CHROME_LAYER,
            None,
        );

        let text_width = (snapped.width - affordance_width).max(0.0);
        let text_viewport = RectF::new(snapped.x + padding_x, snapped.y, (text_width - padding_x * 2.0).max(0.0), snapped.height);
        cx.scene.begin_clip(text_viewport, None);
        if !text.is_empty() {
            let font = t.ui_body(t.typography.font_size);
            let run = font.shape(cx.text_engine, text);
            let metrics = font.run_metrics(cx.text_engine, &run, None).expect("ComboBox drag caption metrics");
            let baseline_y = snapped.y + compute_control_text_baseline_y(snapped.height, metrics.ascent, metrics.descent, t.typography.baseline_offset);
            let text_y = baseline_y - metrics.ascent;
            cx.text_engine
                .draw(&run, text_viewport.x, text_y, t.colors.typography.primary, DRAG_GHOST_TEXT_LAYER, cx.scene);
        }
        cx.scene.end_clip();

        let sep_x = snap_to_physical(snapped.x + snapped.width - affordance_width, scale);
        let sep_inset = edge_thick + 2.0 * one_px;
        let sep_top = by + sep_inset;
        let sep_bottom = bb - sep_inset;
        cx.scene.push_rounded_rect(
            RectF::new(sep_x, sep_top, one_px, (sep_bottom - sep_top).max(0.0)),
            t.colors.borders.subtle,
            RoundedCorners::uniform(0.5),
            DRAG_GHOST_BORDER_LAYER,
            None,
        );

        let aff_rect = RectF::new(snapped.x + snapped.width - affordance_width, snapped.y, affordance_width, snapped.height);
        let bar_width = (affordance_width * 0.45).round();
        let bar_height = 1.5;
        let gap = 3.0;
        let total_h = bar_height * 2.0 + gap;
        let bar_x = aff_rect.x + (aff_rect.width - bar_width) / 2.0;
        let top_y = aff_rect.y + (aff_rect.height - total_h) / 2.0;
        let bar_radius = RoundedCorners::uniform(0.5);
        cx.scene
            .push_rounded_rect(RectF::new(bar_x, top_y, bar_width, bar_height), t.colors.typography.primary, bar_radius, DRAG_GHOST_BORDER_LAYER, None);
        cx.scene.push_rounded_rect(
            RectF::new(bar_x, top_y + bar_height + gap, bar_width, bar_height),
            t.colors.typography.primary,
            bar_radius,
            DRAG_GHOST_BORDER_LAYER,
            None,
        );
    }

    // Compute admitted offsets and retarget changed columns from their current
    // Update-published sample. Without animation capability, keep the target.
    fn update_drag_slide_targets(&mut self, cx: &mut EventContext) {
        let ColumnDragState::Active {
            column_id: dragged_id,
            current_global_x,
            ..
        } = &self.drag_state
        else {
            return;
        };

        let dragged_id = *dragged_id;
        let current_global_x = *current_global_x;

        let Some(rect) = cx.widget_global_rect() else {
            return;
        };

        let target_map = self
            .drag_reorder_candidate(dragged_id, current_global_x, &rect)
            .map_or_else(HashMap::new, |candidate| candidate.slide_targets);

        // Retarget animations where target changed materially.
        let epsilon = 0.5;
        let handles = self.drag_slide_handles.get_mut();
        let values = self.drag_slide_values.get_mut();
        for (col_id, new_target) in &target_map {
            let old_target = self.drag_slide_targets.get(col_id).copied();
            if old_target.map_or(true, |old| (old - new_target).abs() > epsilon) {
                // Target changed — start new animation from current to new target.
                let current = values.get(col_id).copied().unwrap_or(*new_target);
                let anim = Animation {
                    from:     current,
                    to:       *new_target,
                    duration: 0.22,
                    easing:   Easing::EaseOut,
                };

                if let Some(handle) = cx.start_animation(anim) {
                    handles.insert(*col_id, handle);
                } else {
                    // No animation capability — snap to target.
                    values.insert(*col_id, *new_target);
                }
            }
        }

        // Remove handles for columns no longer in target map.
        handles.retain(|id, _| target_map.contains_key(id));
        self.drag_slide_targets = target_map;
    }

    // Paint scrollable and pinned column domains separately inside the fixed
    // settings boundary, then hand the shared cell edge to the paint owner.
    fn paint_header_chrome(&self, cx: &mut PaintContext, rect: RectF, core: &ListViewCore<S>) {
        let header_visuals = self.header_visual_snapshot(cx);
        let (pinned_width, all_header_slots, scrollable_slots, pinned_slots) = {
            let hts = core.cms.hts();
            let Some(column_layout) = hts.try_column_layout() else {
                return;
            };

            (
                column_layout.pinned_width(),
                column_layout.header_slots().collect::<Vec<_>>(),
                column_layout.scrollable_slots().collect::<Vec<_>>(),
                column_layout.pinned_slots().collect::<Vec<_>>(),
            )
        };

        let font_size = cx.theme.typography.font_size;
        let text_padding = self.text_padding;
        let header_background = cx.theme.colors.list.header_background;
        let pinned_tint = cx.theme.data_view_pinned_tint();
        let bands = cx.theme.data_view_band_recipe();
        let mechanical = bands.is_some();

        let header_y = rect.y;
        let header_rect = RectF::new(rect.x, header_y, rect.width, self.header_height);

        if let Some(recipe) = &bands {
            cx.scene.push_gradient_rect(header_rect, 0.0, &recipe.header, HEADER_CHROME_LAYER, None);
            crate::widgets::section_surfaces::paint_header_rim(cx, header_rect, recipe.header_highlight, HEADER_HIGHLIGHT_LAYER);
        } else {
            cx.scene.push_rect(header_rect, header_background, HEADER_CHROME_LAYER, None);
        }

        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());

        let column_viewport = self.header_columns_rect(rect);
        cx.scene.begin_clip(column_viewport, None);

        let sf = cx.scene.scale_factor();
        let phys_px = 1.0 / sf;
        let base_x = snap_to_physical(rect.x, sf);
        let inter_column_slots = &all_header_slots[..all_header_slots.len().saturating_sub(1)];

        let boundary_left_column_id = inter_column_slots
            .iter()
            .rev()
            .find(|s| s.scroll_domain == ColumnScrollDomain::PinnedLeft)
            .map(|s| s.column_id);
        let boundary_right_column_id = inter_column_slots
            .iter()
            .find(|s| s.scroll_domain == ColumnScrollDomain::PinnedRight)
            .and_then(|_| {
                inter_column_slots
                    .iter()
                    .rev()
                    .find(|s| s.scroll_domain == ColumnScrollDomain::Scrollable)
                    .map(|s| s.column_id)
            });

        let drag_visual_offsets = &core.drag_visual_offsets;
        let ghost_occlude = core.ghost_occlude_range;

        // Scrollable titles and ordinary separators share this clipped domain.
        {
            let scrollable_clip_x = base_x + pinned_width;
            let scrollable_clip_w = (rect.x + rect.width - scrollable_clip_x).max(0.0);
            let scrollable_clip = RectF::new(scrollable_clip_x, header_y, scrollable_clip_w, self.header_height);
            let scrollable_viewport = column_viewport.intersection(&scrollable_clip);
            cx.scene.begin_clip(scrollable_clip, None);

            for slot in scrollable_slots {
                if let ColumnDragState::Active { column_id, .. } = &self.drag_state {
                    if slot.column_id == *column_id {
                        continue;
                    }
                }

                let visual_x = if let Some(offsets) = drag_visual_offsets {
                    offsets.get(&slot.column_id).copied().unwrap_or(slot.x)
                } else {
                    slot.x
                };
                let cell_x = base_x + visual_x - scroll_x;
                let cell_rect = RectF::new(cell_x, header_y, slot.width, self.header_height);
                self.paint_header_cell_feedback(cx, cell_rect, header_visuals.get(&slot.column_id).copied(), header_background, mechanical);

                let text_clip = if let Some((gs, ge)) = ghost_occlude {
                    let cs = visual_x;
                    let ce = visual_x + slot.width;
                    if cs >= ge || ce <= gs {
                        Some(cell_rect)
                    } else if cs >= gs && ce <= ge {
                        None
                    } else if cs < gs {
                        Some(RectF::new(cell_x, header_y, gs - cs, self.header_height))
                    } else {
                        Some(RectF::new(cell_x + (ge - cs), header_y, ce - ge, self.header_height))
                    }
                } else {
                    Some(cell_rect)
                };

                if let Some(clip) = text_clip {
                    self.paint_header_cell_content(
                        cx,
                        core,
                        slot.column_id,
                        cell_rect,
                        clip,
                        scrollable_viewport,
                        header_visuals.get(&slot.column_id).copied(),
                        font_size,
                        text_padding,
                    );
                }
            }

            for slot in inter_column_slots.iter().filter(|s| s.scroll_domain == ColumnScrollDomain::Scrollable) {
                let is_active = core.active_resize_separator == Some(slot.column_id);
                let is_hovered = core.hovered_separator == Some(slot.column_id);
                if is_active || is_hovered {
                    continue;
                }

                let sep_x = if let Some(offsets) = drag_visual_offsets {
                    let visual_x = offsets.get(&slot.column_id).copied().unwrap_or(slot.x);
                    snap_to_physical(base_x + visual_x + slot.width, sf) - phys_px - scroll_x
                } else {
                    snap_to_physical(base_x + slot.x + slot.width, sf) - phys_px - scroll_x
                };
                let sep_rect = RectF::new(sep_x, rect.y, phys_px, self.header_height);
                cx.scene.push_rect(sep_rect, cx.theme.colors.borders.default, HEADER_SEPARATOR_LAYER, None);
            }

            cx.scene.end_clip();
        }

        // Pinned cells remain in viewport coordinates with their own tint.
        {
            if pinned_width > 0.0 {
                let pinned_bg = RectF::new(rect.x, header_y, pinned_width, self.header_height);
                let layer = if mechanical { HEADER_TINT_LAYER } else { HEADER_CHROME_LAYER };
                cx.scene.push_rect(pinned_bg, pinned_tint, layer, None);
            }

            for slot in pinned_slots {
                if let ColumnDragState::Active { column_id, .. } = &self.drag_state {
                    if slot.column_id == *column_id {
                        continue;
                    }
                }

                let visual_x = if let Some(offsets) = drag_visual_offsets {
                    offsets.get(&slot.column_id).copied().unwrap_or(slot.x)
                } else {
                    slot.x
                };
                let cell_x = base_x + visual_x;
                let cell_rect = RectF::new(cell_x, header_y, slot.width, self.header_height);
                self.paint_header_cell_feedback(cx, cell_rect, header_visuals.get(&slot.column_id).copied(), pinned_tint, mechanical);

                let text_clip = if let Some((gs, ge)) = ghost_occlude {
                    let cs = visual_x;
                    let ce = visual_x + slot.width;
                    if cs >= ge || ce <= gs {
                        Some(cell_rect)
                    } else if cs >= gs && ce <= ge {
                        None
                    } else if cs < gs {
                        Some(RectF::new(cell_x, header_y, gs - cs, self.header_height))
                    } else {
                        Some(RectF::new(cell_x + (ge - cs), header_y, ce - ge, self.header_height))
                    }
                } else {
                    Some(cell_rect)
                };

                if let Some(clip) = text_clip {
                    self.paint_header_cell_content(
                        cx,
                        core,
                        slot.column_id,
                        cell_rect,
                        clip,
                        Some(column_viewport),
                        header_visuals.get(&slot.column_id).copied(),
                        font_size,
                        text_padding,
                    );
                }
            }

            for slot in inter_column_slots.iter().filter(|s| s.scroll_domain != ColumnScrollDomain::Scrollable) {
                let is_active = core.active_resize_separator == Some(slot.column_id);
                let is_hovered = core.hovered_separator == Some(slot.column_id);
                if is_active || is_hovered {
                    continue;
                }

                let sep_x = if let Some(offsets) = drag_visual_offsets {
                    let visual_x = offsets.get(&slot.column_id).copied().unwrap_or(slot.x);
                    snap_to_physical(base_x + visual_x + slot.width, sf) - phys_px
                } else {
                    snap_to_physical(base_x + slot.x + slot.width, sf) - phys_px
                };
                let is_boundary = boundary_left_column_id == Some(slot.column_id) || boundary_right_column_id == Some(slot.column_id);
                let sep_color = if is_boundary { cx.theme.colors.borders.strong } else { cx.theme.colors.borders.default };
                let sep_rect = RectF::new(sep_x, rect.y, phys_px, self.header_height);
                cx.scene.push_rect(sep_rect, sep_color, HEADER_SEPARATOR_LAYER, None);
            }
        }

        cx.scene.end_clip(); // Column chrome cannot enter the fixed settings region.
        cx.scene.begin_clip(header_rect, None);

        if self.header_pointer_present || core.config_overlay_open {
            let btn_rect = self.header_settings_rect(rect);
            cx.scene
                .push_rect(btn_rect, cx.theme.colors.surfaces.level3, if mechanical { HEADER_FEEDBACK_LAYER } else { HEADER_CHROME_LAYER }, None);
            cx.scene
                .push_border_rect(btn_rect, cx.theme.colors.borders.default, 1.0, HEADER_SEPARATOR_LAYER, None);

            if let Some(icon) = cx.icon_registry.get(IconId::SETTINGS) {
                let icon_size = IconSize::L.logical_px();
                let icon = cx.icon_registry.presentation(icon, icon_size);
                cx.scene.push_icon(
                    icon,
                    btn_rect.x + (btn_rect.width - icon_size) / 2.0,
                    btn_rect.y + (btn_rect.height - icon_size) / 2.0,
                    icon_size,
                    cx.theme.colors.typography.primary,
                    HEADER_TEXT_LAYER,
                );
            }
        }

        cx.paint_list_view_header_boundary(core.body_widget_id, header_rect, HEADER_SEPARATOR_LAYER, core.exterior_edges);

        cx.scene.end_clip();
    }

    // Skip absent/idle feedback before resolving the theme's hover/press faces.
    fn paint_header_cell_feedback(&self, cx: &mut PaintContext, rect: RectF, visual: Option<(f32, f32)>, base: crate::core::paint::Color, mechanical: bool) {
        let Some((hover_t, pressed_t)) = visual else {
            return;
        };

        if hover_t <= 0.001 && pressed_t <= 0.001 {
            return;
        }

        let hovered = cx
            .theme
            .control_chrome(ControlChromeCategory::RaisedClickable, ControlChromeState::Hovered, ControlValidationState::Neutral);
        let pressed = cx
            .theme
            .control_chrome(ControlChromeCategory::RaisedClickable, ControlChromeState::Pressed, ControlValidationState::Neutral);
        let hover_fill = hovered.fill.unwrap_or(base);
        let pressed_fill = pressed.fill.unwrap_or(hover_fill);

        if mechanical {
            let pressed = pressed_t.clamp(0.0, 1.0) * 0.8 * pressed_fill.a;
            let hover = hover_t.clamp(0.0, 1.0) * 0.55 * hover_fill.a * (1.0 - pressed);
            let alpha = hover + pressed;
            if alpha > 0.0 {
                let overlay = hover_fill.lerp(pressed_fill, pressed / alpha).with_alpha(alpha);
                cx.scene.push_rect(rect, overlay, HEADER_FEEDBACK_LAYER, None);
            }
            return;
        }

        let fill = base
            .lerp(hover_fill, hover_t.clamp(0.0, 1.0) * 0.55)
            .lerp(pressed_fill, pressed_t.clamp(0.0, 1.0) * 0.8);
        cx.scene.push_rect(rect, fill, HEADER_CHROME_LAYER, None);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_header_cell_content(
        &self,
        cx: &mut PaintContext,
        core: &ListViewCore<S>,
        column_id: ColumnId,
        cell_rect: RectF,
        clip: RectF,
        viewport: Option<RectF>,
        visual: Option<(f32, f32)>,
        font_size: f32,
        text_padding: f32,
    ) {
        let Some(title) = self.projected_header_title(core, column_id) else {
            return;
        };

        let indicator = self.projected_sort_indicator(core, column_id);
        let indicator_run = indicator.as_ref().map(|(text, _)| cx.text_engine.shape(text, font_size * 0.9));
        let indicator_x = indicator_run.as_ref().map(|run| cell_rect.x + cell_rect.width - text_padding - run.width);
        let clip_right = clip.x + clip.width;
        let title_right = indicator_x.map(|x| x - text_padding).unwrap_or(clip_right).min(clip_right);
        let title_clip = RectF::new(clip.x, clip.y, (title_right - clip.x).max(0.0), clip.height);

        cx.scene.begin_clip(clip, None);
        let visible_slot = viewport.and_then(|viewport| cell_rect.intersection(&viewport));
        if let Some(visible_slot) = visible_slot.filter(|_| title_clip.width > 0.0) {
            let (run, text_y) = self.shape_header_title(cx.text_engine, &title);
            let title_x = cell_rect.x + text_padding;

            // Preserve the cell's own clipping, including sort and drag-ghost
            // occlusion. Suppress the title only if the viewport crops its span.
            let cut_left = visible_slot.x > cell_rect.x && title_x.max(title_clip.x) < visible_slot.x;
            let cut_right = visible_slot.right() < cell_rect.right() && (title_x + run.width).min(title_clip.right()) > visible_slot.right();
            if !cut_left && !cut_right {
                let color = if self.header_title_style.is_some() {
                    cx.theme.data_view_title_ink()
                } else {
                    cx.theme.colors.typography.secondary
                };
                cx.scene.begin_clip(title_clip, None);
                cx.scene
                    .push_text_with_backgrounds(&run, title_x, cell_rect.y + text_y, color, Vec::new(), HEADER_TEXT_LAYER, None);
                cx.scene.end_clip();
            }
        }

        if let (Some((_, active)), Some(run), Some(x)) = (indicator, indicator_run.as_ref(), indicator_x) {
            let (hover_t, pressed_t) = visual.unwrap_or((0.0, 0.0));
            let color = if active {
                cx.theme.colors.typography.primary
            } else {
                let alpha = (0.32 + hover_t * 0.3 + pressed_t * 0.12).min(0.76);
                cx.theme.colors.typography.muted.with_alpha(alpha)
            };
            let text_y = cell_rect.y + (self.header_height - run.height) / 2.0;
            cx.scene.push_text_with_backgrounds(run, x, text_y, color, Vec::new(), HEADER_TEXT_LAYER, None);
        }
        cx.scene.end_clip();
    }

    fn projected_header_title(&self, core: &ListViewCore<S>, column_id: ColumnId) -> Option<String> {
        core.column_titles.get(&column_id).cloned()
    }

    // Capabilities gate the cue; confirmed terms supply direction and priority.
    fn projected_sort_indicator(&self, core: &ListViewCore<S>, column_id: ColumnId) -> Option<(String, bool)> {
        if !core.sort_capability_for_column(column_id).is_allowed() {
            return None;
        }

        let key = core.sort_key_for_column(column_id)?;
        let active = core.applied_sort().and_then(|snapshot| {
            snapshot
                .spec
                .terms
                .iter()
                .enumerate()
                .find(|(_, term)| term.key == key)
                .map(|(priority, term)| (priority, term.direction))
        });

        if let Some((priority, direction)) = active {
            let arrow = match direction {
                crate::widgets::tabular_view::intents::SortDirection::Ascending => '↑',
                crate::widgets::tabular_view::intents::SortDirection::Descending => '↓',
            };
            return Some((format!("{arrow}{}", priority + 1), true));
        }

        Some(("↑↓".to_string(), false))
    }
}

impl<S: DataSource + 'static> WidgetDowncast for ListView<S> {
    /// Exposes this list through immutable type erasure.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Exposes this list through mutable type erasure.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl<S: DataSource + 'static> Widget for ListView<S> {
    /// Returns this retained list's stable internal widget identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Publishes active column-drag presentation from current animation samples.
    ///
    /// Consumes the pending lifted-value paint flag. During an active drag, updates
    /// shared offsets and ghost occlusion and invalidates the subtree's paint only
    /// when those projections change. This callback does not poll the data source.
    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        if std::mem::take(&mut self.pending_drag_value_paint) {
            cx.invalidate_paint();
        }

        if let ColumnDragState::Active {
            column_id: dragged_id,
            start_global_x,
            current_global_x,
            ..
        } = &self.drag_state
        {
            let handles = self.drag_slide_handles.borrow();
            let mut values = self.drag_slide_values.borrow_mut();
            let mut offsets = HashMap::with_capacity(self.drag_slide_targets.len());
            for (column, target) in &self.drag_slide_targets {
                let visual = handles
                    .get(column)
                    .and_then(|handle| cx.sample_animation::<f32>(*handle).and_then(|sample| sample.into_value()))
                    .unwrap_or(*target);
                values.insert(*column, visual);
                offsets.insert(*column, visual);
            }

            let delta = current_global_x - start_global_x;
            let mut core = self.core.borrow_mut();
            let ghost = core.cms.hts().try_column_layout().and_then(|layout| {
                layout
                    .header_slots()
                    .find(|s| s.column_id == *dragged_id)
                    .map(|s| (s.x + delta, s.x + delta + s.width))
            });

            if core.drag_visual_offsets.as_ref() != Some(&offsets) || core.ghost_occlude_range != ghost {
                core.drag_visual_offsets = Some(offsets);
                core.ghost_occlude_range = ghost;
                cx.invalidate_paint_subtree();
            }
        }
    }

    /// Requests a finite viewport constraint for this self-virtualizing composite.
    fn needs_viewport_constraint(&self) -> bool {
        true
    }

    /// Lays out the fixed header, first ScrollArea child and second footer child.
    ///
    /// Caches theme metrics and the current geometry scale. A finite allocation
    /// sets the body viewport; a loose incoming height remains loose for the
    /// ScrollArea, while a tight height supplies its final body allocation.
    ///
    /// An unbounded height skips viewport publication, measures the body at zero
    /// height and the footer at its stored height, and returns the incoming
    /// unbounded size. The current concrete parent relationships qualify shared
    /// cell edges.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let available_width = constraints.max_width;
        let available_height = constraints.max_height;

        self.visible_header_height = cx.theme.data_view_header_height(DEFAULT_HEADER_HEIGHT);
        self.header_height = if self.header_visible { self.visible_header_height } else { 0.0 };
        self.core
            .borrow_mut()
            .resolve_inherited_item_height(cx.theme.data_view_row_height(super::core::DEFAULT_ITEM_HEIGHT));

        // Cache theme values for event handling (auto-size uses these).
        self.body_font = cx.theme.ui_body(cx.theme.typography.font_size);
        self.header_title_style = cx.theme.data_view_title_style();
        self.header_baseline_offset = cx.theme.typography.baseline_offset;
        self.text_padding = cx.theme.data_view_text_padding();

        // Geometry uses the engine's current allocation scale before body
        // layout and edge preparation, never a previous Paint's cached DPR.
        if let Some(scale) = cx.current_node().and_then(|node| cx.tree.geometry_scale_for(node)) {
            self.core.borrow_mut().scale_factor = scale;
        }

        // INV-LIST-VIEWPORT-1: An unbounded measurement must not publish an
        // infinite body viewport. Resolve structural children degenerately,
        // but retain the incoming allocation in this branch's LayoutResult.
        if !available_height.is_finite() {
            let fallback_width = if available_width.is_finite() { available_width } else { 0.0 };
            if !children.is_empty() {
                let body_constraints = Constraints::new(fallback_width, fallback_width, 0.0, 0.0);
                cx.layout_child(children[0], body_constraints);
                cx.set_child_rect(children[0], RectF::new(0.0, self.header_height, fallback_width, 0.0));
            }

            if children.len() > 1 {
                let footer_constraints = Constraints::new(fallback_width, fallback_width, self.footer_height, self.footer_height);
                cx.layout_child(children[1], footer_constraints);
                cx.set_child_rect(children[1], RectF::new(0.0, self.header_height, fallback_width, self.footer_height));
            }

            let size = Size::new(available_width, available_height);
            return LayoutResult::new(size, Size::new(available_width, 0.0));
        }

        // Body height: remaining space after header and footer.
        let body_height = (available_height - self.header_height - self.footer_height).max(0.0);
        self.body_rect = RectF::new(0.0, self.header_height, available_width, body_height);

        // Cache viewport height for keyboard page navigation.
        {
            let mut core = self.core.borrow_mut();
            core.viewport_height = body_height;
            core.cms.hts_mut().set_viewport_height(body_height);
        }

        // INV-FINALITY-PROPAGATION: Keep loose measurement height loose.
        // Only a tight incoming allocation supplies a tight body height to the
        // first ScrollArea child; the second structural child is the footer.
        if !children.is_empty() {
            let height_is_tight = (constraints.min_height - constraints.max_height).abs() < 0.01;
            let body_min_height = if height_is_tight { body_height } else { 0.0 };
            let body_constraints = Constraints::new(available_width, available_width, body_min_height, body_height);
            cx.layout_child(children[0], body_constraints);

            // Position child at body region (y = header_height).
            let child_rect = RectF::new(0.0, self.header_height, available_width, body_height);
            cx.set_child_rect(children[0], child_rect);
        }

        // Layout footer child (if present).
        // Footer is positioned below body, fixed at bottom.
        if children.len() > 1 {
            let footer_y = self.header_height + body_height;
            let footer_constraints = Constraints::new(available_width, available_width, self.footer_height, self.footer_height);
            cx.layout_child(children[1], footer_constraints);

            let footer_rect = RectF::new(0.0, footer_y, available_width, self.footer_height);
            cx.set_child_rect(children[1], footer_rect);
        }

        // Qualify shared cell edges from these actual concrete parent mounts.
        let cell_edge_declaration = (|| {
            let header = cx.current_node()?;
            let scroll = *children.first()?;
            let body = cx.tree.find_by_id(self.core.borrow().body_widget_id?)?;
            if cx.tree.node(scroll)?.parent != Some(header) || cx.tree.node(body)?.parent != Some(scroll) {
                return None;
            }
            Some(crate::core::appearance::ListViewCellEdgeDeclaration {
                header:                    cx.tree.concrete_mount(cx.tree.node(header)?.id)?,
                scroll:                    cx.tree.concrete_mount(cx.tree.node(scroll)?.id)?,
                body:                      cx.tree.concrete_mount(cx.tree.node(body)?.id)?,
                header_height:             self.header_height,
                leading_cell_edge_at_rest: self.core.borrow().leading_cell_edge_at_rest,
                exterior_edges:            self.core.borrow().exterior_edges,
            })
        })();
        self.core.borrow_mut().cell_edge_declaration = cell_edge_declaration;

        let size = Size::new(available_width, available_height);
        LayoutResult::new(size, size)
    }

    /// Emits no facade geometry in the ordinary paint pass.
    ///
    /// Tree traversal paints the actual children; [`Self::paint_overlay`] draws the
    /// fixed header after the body.
    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, children: &[NodeId]) {
        // Children are painted by tree traversal. The fixed header is visual
        // chrome and is painted in paint_overlay() after the ScrollArea body.
        let _ = children;
    }

    /// Paints the fixed header, configuration panel and active drag/resize feedback.
    ///
    /// A hidden header returns immediately. Uses current column domains, clips,
    /// theme metrics and scene scale; sort badges reflect confirmed provider state.
    /// Header animation sampling uses its existing local paint mutation guard, and
    /// the drag ghost reads current cell values through the adapter.
    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, _tree_widget_id: crate::utils::id::TreeWidgetId) {
        if !self.header_visible() {
            return;
        }

        let sf = cx.scene.scale_factor();
        let phys_px = 1.0 / sf;
        let config_overlay_open = {
            let core = self.core.borrow();
            self.paint_header_chrome(cx, rect, &core);
            core.config_overlay_open
        };

        // Column config overlay (if open).
        if config_overlay_open && !self.config_snapshot.is_empty() {
            // Anchor below config button at right edge of header.
            let anchor_x = (rect.x + rect.width - 180.0).max(rect.x);
            let anchor_y = rect.y + self.header_height;
            self.config_overlay
                .paint(cx, &self.config_snapshot, &self.core.borrow().column_model(), (anchor_x, anchor_y), _tree_widget_id, rect);
        }

        // Drag-reorder: full-height ghost column (elevated, opaque, shadowed)
        if let ColumnDragState::Active {
            column_id,
            start_global_x,
            current_global_x,
            ..
        } = &self.drag_state
        {
            let core = self.core.borrow();
            let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());
            // SPEC-PM-017: f32 shim — rung 2.
            let scroll_y = core.cms.hts().scroll_offset() as f32;

            let base_x = rect.x.floor();
            let font_size = cx.theme.typography.font_size;
            let text_padding = self.text_padding;

            // Find dragged column slot for width and original position.
            let dragged_slot = {
                let hts = core.cms.hts();
                let Some(column_layout) = hts.try_column_layout() else {
                    return;
                };
                column_layout
                    .header_slots()
                    .find(|s| s.column_id == *column_id)
                    .map(|slot| (slot.width, slot.scroll_domain, slot.x))
            };

            if let Some((ghost_width, scroll_domain, slot_x)) = dragged_slot {
                // Ghost X: original painted position + drag delta.
                let original_painted_x = if scroll_domain != ColumnScrollDomain::Scrollable {
                    base_x + slot_x
                } else {
                    base_x + slot_x - scroll_x
                };
                let delta = current_global_x - start_global_x;
                let ghost_x = original_painted_x + delta;

                // Full height: header + body + footer.
                let body_height = self.body_rect.height;
                let total_height = self.header_height + body_height + self.footer_height;
                let ghost_y = rect.y;
                let ghost_full_rect = RectF::new(ghost_x, ghost_y, ghost_width, total_height);

                // Drop shadow: offset dark rect behind the ghost.
                // Main pass, below ghost surface/background layers.
                let shadow_offset_y = 3.0;
                let shadow_spread = 4.0;
                let shadow_color = cx.theme.colors.surfaces.base0.with_alpha(0.35);
                let shadow_rect =
                    RectF::new(ghost_x - shadow_spread * 0.5, ghost_y + shadow_offset_y, ghost_width + shadow_spread, total_height + shadow_spread * 0.5);
                // Only the header band reserves settings. Keep the full existing
                // ghost/shadow geometry below it, without clipping the body column.
                let frame_clips = [
                    self.header_columns_rect(rect),
                    RectF::new(shadow_rect.x, rect.y + self.header_height, shadow_rect.width, (shadow_rect.bottom() - rect.y - self.header_height).max(0.0)),
                ];
                let ghost_bg_color = cx.theme.colors.surfaces.level3;
                for clip in frame_clips {
                    cx.scene.begin_clip(clip, None);
                    cx.scene.push_rect(shadow_rect, shadow_color, DRAG_GHOST_SHADOW_LAYER, None);
                    cx.scene.push_rect(ghost_full_rect, ghost_bg_color, DRAG_GHOST_SURFACE_LAYER, None);
                    cx.scene.end_clip();
                }

                // Ghost header region: slightly brighter tint.
                cx.scene.begin_clip(self.header_columns_rect(rect), None);
                let ghost_header_rect = RectF::new(ghost_x, ghost_y, ghost_width, self.header_height);
                let mut bands = cx.theme.data_view_band_recipe();
                let pinned_tint = (bands.is_some() && scroll_domain != ColumnScrollDomain::Scrollable).then(|| cx.theme.data_view_pinned_tint());
                if let Some(recipe) = &mut bands {
                    if let Some(tint) = pinned_tint {
                        for gradient in [&mut recipe.header, &mut recipe.footer] {
                            for stop in &mut gradient.stops {
                                stop.color = stop.color.lerp(tint.with_alpha(1.0), tint.a);
                            }
                        }
                    }
                    cx.scene.push_gradient_rect(ghost_header_rect, 0.0, &recipe.header, DRAG_GHOST_ROW_LAYER, None);
                    let px = cx.one_px();
                    if ghost_header_rect.height > px {
                        let highlight = pinned_tint.map_or(recipe.header_highlight, |tint| recipe.header_highlight.lerp(tint.with_alpha(1.0), tint.a));
                        cx.scene
                            .push_rect(RectF::new(ghost_x, ghost_y, ghost_width, px), highlight, DRAG_GHOST_CHROME_LAYER, None);
                    }
                } else {
                    cx.scene
                        .push_rect(ghost_header_rect, cx.theme.colors.surfaces.level2, DRAG_GHOST_ROW_LAYER, None);
                }

                // Ghost header text.
                if let Some(title) = core.column_titles.get(column_id) {
                    cx.scene.begin_clip(ghost_header_rect, None);
                    let (run, text_y) = self.shape_header_title(cx.text_engine, title);
                    cx.text_engine
                        .draw(&run, ghost_x + text_padding, ghost_y + text_y, cx.theme.data_view_title_ink(), DRAG_GHOST_TEXT_LAYER, cx.scene);
                    cx.scene.end_clip();
                }
                cx.scene.end_clip(); // End fixed header column clip.

                // Ghost body: row backgrounds + cell text (same pipeline as ListViewBody).
                let body_global_y = rect.y + self.header_height;
                if self.footer_height > 0.0
                    && let Some(recipe) = &bands
                {
                    let footer = RectF::new(ghost_x, body_global_y + body_height, ghost_width, self.footer_height);
                    cx.scene.push_gradient_rect(footer, 0.0, &recipe.footer, DRAG_GHOST_ROW_LAYER, None);
                }
                let body_clip = RectF::new(ghost_x, body_global_y, ghost_width, body_height);
                cx.scene.begin_clip(body_clip, None);

                let realized_rows = core
                    .body_widget_id
                    .and_then(|id| cx.tree.find_by_id(id))
                    .and_then(|node| cx.tree.node(node))
                    .and_then(|node| node.widget.as_any().downcast_ref::<ListViewBody<S>>())
                    .map_or(&[][..], ListViewBody::realized_rows);
                let list_colors = &cx.theme.colors.list;
                let alternate_background = cx.theme.list_view_alternate_background();
                let list_focused = core.focused;
                for row_projection in realized_rows {
                    let row_viewport_y = body_global_y + row_projection.y_offset - scroll_y;
                    let row_height = core.collapsed_height_at(row_projection.row_index).min(row_projection.height);

                    // Skip rows outside body viewport.
                    if row_viewport_y + row_height < body_global_y || row_viewport_y > body_global_y + body_height {
                        continue;
                    }

                    let is_selected = core.is_selected(row_projection.row_id);
                    let is_focused_row = core.is_row_focused(row_projection.row_id);

                    // Row background: selection > zebra > normal (mirrors ListViewBody).
                    let bg_color = if is_selected {
                        if list_focused { list_colors.row_selected } else { list_colors.row_selected_inactive }
                    } else if row_projection.row_index % 2 == 1 {
                        alternate_background
                    } else {
                        list_colors.row_background
                    };
                    let bg_color = pinned_tint.map_or(bg_color, |tint| bg_color.lerp(tint.with_alpha(1.0), tint.a));
                    let row_rect = RectF::new(ghost_x, row_viewport_y, ghost_width, row_height);
                    cx.scene.push_rect(row_rect, bg_color, DRAG_GHOST_ROW_LAYER, None);

                    // Focus border on focused row (overlay pass, above text).
                    if is_focused_row {
                        cx.scene
                            .push_border_rect(row_rect, cx.theme.colors.borders.focus, 1.0, DRAG_GHOST_BORDER_LAYER, None);
                    }

                    let text_color = if is_selected { list_colors.text_selected } else { list_colors.text };

                    let cell_value = core.realized_cell_value_state(row_projection.row_id.raw(), *column_id);
                    let (use_combo_box_proxy, text) = Self::drag_cell_presentation(&core, *column_id, &cell_value);

                    if use_combo_box_proxy {
                        // The proxy owns the editor inset within the full cell.
                        Self::paint_combo_box_drag_proxy(cx, row_rect, &text, text_padding);
                    } else if !text.is_empty() {
                        let cell_clip = RectF::new(ghost_x, row_viewport_y, ghost_width, row_height);
                        cx.scene.begin_clip(cell_clip, None);
                        let numeric = matches!(cell_value, ValueState::Ready(CellValue::Int(_) | CellValue::Float(_)));
                        let font = if numeric {
                            cx.theme.ui_value(font_size)
                        } else {
                            cx.theme.ui_body(font_size)
                        };
                        let run = font.shape(cx.text_engine, &text);
                        let text_y = row_viewport_y + (row_height - run.height) / 2.0;
                        let text_x = cx.theme.data_view_value_x(row_rect, text_padding, run.width, numeric);
                        cx.text_engine.draw(&run, text_x, text_y, text_color, DRAG_GHOST_TEXT_LAYER, cx.scene);
                        cx.scene.end_clip();
                    }
                }

                cx.scene.end_clip(); // End body clip

                // Ghost border: strong accent (overlay pass, above text).
                for clip in frame_clips {
                    cx.scene.begin_clip(clip, None);
                    cx.scene
                        .push_border_rect(ghost_full_rect, cx.theme.colors.accents.primary, 2.0, DRAG_GHOST_BORDER_LAYER, None);
                    cx.scene.end_clip();
                }
            }
            drop(core);
        }

        let core = self.core.borrow();

        // INV-PAINT-HSCROLL-1: Read scroll_x for overlay separator alignment.
        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());

        // PIXEL-SNAP: Floor the column base X so geometry-snapped column positions
        // land on pixel boundaries. Prevents sub-pixel jitter during window resize.
        let base_x = snap_to_physical(rect.x, sf);

        // INV-SEP-Z-PRIORITY: Hovered/active separators paint above the border.
        //
        // Normal separators and border are painted by paint_header_chrome().
        // This overlay paints only hovered/active separators on top of everything.

        let (pinned_width, sep_slots) = {
            let hts = core.cms.hts();
            let Some(column_layout) = hts.try_column_layout() else {
                return;
            };
            (column_layout.pinned_width(), column_layout.header_slots().collect::<Vec<_>>())
        };

        // INV-PAINT-HSCROLL-2: Clip header region in overlay to prevent overflow.
        cx.scene.begin_clip(self.header_columns_rect(rect), None);

        // INV-SEPARATOR-PLACEMENT: Only between adjacent columns, not after last.
        let inter_column_slots = &sep_slots[..sep_slots.len().saturating_sub(1)];

        // Helper: paint a hovered/active separator.
        let paint_overlay_sep = |cx: &mut PaintContext, slot: &crate::widgets::tabular_view::geometry::ColumnSlot| {
            let is_active = core.active_resize_separator == Some(slot.column_id);
            let is_hovered = core.hovered_separator == Some(slot.column_id);
            if !is_active && !is_hovered {
                return;
            }
            let sep_x = if slot.scroll_domain != ColumnScrollDomain::Scrollable {
                snap_to_physical(base_x + slot.x + slot.width, sf) - phys_px
            } else {
                snap_to_physical(base_x + slot.x + slot.width, sf) - phys_px - scroll_x
            };
            let (sep_width, sep_color) = if is_active {
                (2.0 * phys_px, cx.theme.colors.borders.focus)
            } else {
                (2.0 * phys_px, cx.theme.colors.borders.default)
            };
            let sep_rect = RectF::new(sep_x, rect.y, sep_width, self.header_height);
            cx.scene.push_rect(sep_rect, sep_color, HEADER_INTERACTION_LAYER, None);
        };

        // Scrollable overlay separators: clip to scrollable area.
        {
            let scrollable_clip_x = base_x + pinned_width;
            let scrollable_clip_w = (rect.x + rect.width - scrollable_clip_x).max(0.0);
            let scrollable_clip = RectF::new(scrollable_clip_x, rect.y, scrollable_clip_w, self.header_height);
            cx.scene.begin_clip(scrollable_clip, None);
            for slot in inter_column_slots.iter().filter(|s| s.scroll_domain == ColumnScrollDomain::Scrollable) {
                paint_overlay_sep(cx, slot);
            }
            cx.scene.end_clip();
        }

        // Pinned overlay separators: paint in pinned area.
        for slot in inter_column_slots.iter().filter(|s| s.scroll_domain != ColumnScrollDomain::Scrollable) {
            paint_overlay_sep(cx, slot);
        }

        cx.scene.end_clip();
    }

    /// Routes admitted input through header configuration, reorder, resize and row policy.
    ///
    /// Descendant-overlay input is excluded first, then the open configuration panel
    /// receives input before ordinary branches. Target key-down handling uses the
    /// existing intent policy. Pointer phases, modifiers and capture checks differ
    /// between idle, armed and active resize/reorder states.
    ///
    /// Handled operations request their existing layout, paint, cursor, capture and
    /// continuous-frame effects. Policy callbacks run after internal core borrows
    /// end; this method does not grant application-domain execution authority.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Preserve logical capture/bubble routing for descendant overlays without
        // treating their coordinates as ListView header or separator interaction.
        // ListView-owned overlay chrome still arrives here in Target phase.
        if let Event::Pointer(pe) = event {
            if cx.pointer_route_is_overlay() && phase != EventPhase::Target {
                if matches!(pe.kind, PointerEventKind::Move) {
                    self.update_header_pointer_presence(cx, None);
                    self.clear_header_hover(cx);

                    if self.core.borrow().hovered_separator.is_some() {
                        self.core.borrow_mut().hovered_separator = None;
                        cx.invalidate_paint();
                    }
                }

                return false;
            }

            if pe.pointer_type == crate::core::event::PointerType::Mouse && matches!(phase, EventPhase::Target | EventPhase::Bubble) {
                self.update_header_pointer_presence(cx, Some(pe.global_pos));
            }
        }

        // Route events to config overlay if open.
        let config_action = {
            let core = self.core.borrow();
            if core.config_overlay_open {
                self.config_overlay.handle_event(event, &self.config_snapshot, &core.column_model())
            } else {
                None
            }
        };

        if let Some(action) = config_action {
            self.apply_config_action(action, cx);
            return true;
        }

        match event {
            Event::Key(ke) => {
                // Keyboard only in Target phase.
                if phase != EventPhase::Target {
                    return false;
                }

                // Body scroll reveal settles through the existing post-layout owner.
                self.handle_keyboard(cx, ke)
            }
            Event::Pointer(pe) => {
                if matches!(pe.kind, PointerEventKind::Move)
                    && matches!(self.drag_state, ColumnDragState::Idle)
                    && matches!(self.resize_state, ResizeState::Idle)
                {
                    self.update_header_hover(cx, pe.global_pos);
                }
                // Reorder and resize keep distinct arm/capture admission.
                // Their state-specific branches precede ordinary header hover.
                match pe.kind {
                    // Movement updates reorder before the resize state machine.
                    PointerEventKind::Move | PointerEventKind::DragStart => {
                        // Reorder arms only while resize is Idle.
                        match &self.drag_state {
                            ColumnDragState::Active {
                                column_id,
                                start_global_x,
                                order_snapshot,
                                ..
                            } => {
                                self.drag_state = ColumnDragState::Active {
                                    column_id:        *column_id,
                                    start_global_x:   *start_global_x,
                                    current_global_x: pe.global_pos.0,
                                    order_snapshot:   order_snapshot.clone(),
                                };
                                // Retarget slide animation from the updated pointer.
                                self.update_drag_slide_targets(cx);
                                cx.request_cursor(crate::core::event::CursorIcon::Move);
                                return true;
                            }
                            ColumnDragState::Armed {
                                column_id,
                                start_global_x,
                                reorderable,
                                order_snapshot,
                                ..
                            } => {
                                let delta = (pe.global_pos.0 - start_global_x).abs();
                                if delta >= 4.0 {
                                    if !*reorderable {
                                        self.animate_header_pressed(cx, *column_id, false);
                                        cx.release_pointer();
                                        self.drag_state = ColumnDragState::Idle;
                                        return true;
                                    }

                                    let col_id = *column_id;
                                    self.drag_state = ColumnDragState::Active {
                                        column_id:        col_id,
                                        start_global_x:   *start_global_x,
                                        current_global_x: pe.global_pos.0,
                                        order_snapshot:   order_snapshot.clone(),
                                    };
                                    self.animate_header_pressed(cx, col_id, false);

                                    // Set shared dragged column so body suppresses it during paint.
                                    {
                                        let mut core = self.core.borrow_mut();
                                        core.dragged_column_id = Some(col_id);
                                        // Freeze horizontal scroll during drag
                                        if let Some(ref freeze) = core.horizontal_scroll_freeze {
                                            freeze.set(true);
                                        }
                                    }

                                    if let Some(body_id) = self.core.borrow().body_widget_id {
                                        cx.invalidate_layout_by_id(body_id);
                                    }

                                    // Compute initial slide targets and start animations.
                                    self.update_drag_slide_targets(cx);
                                    cx.request_cursor(crate::core::event::CursorIcon::Move);
                                    return true;
                                }
                                // Armed owns the gesture below its movement threshold.
                                return true;
                            }
                            ColumnDragState::Idle => {} // Fall through to resize state machine
                        }

                        // Resize retains its own phase-specific movement guards.
                        match self.resize_state {
                            // INV-RESIZE-CAPTURE-ROUTING: Captured delivery can reach
                            // this branch in Target; the branch also admits Capture.
                            ResizeState::Dragging {
                                column_id,
                                start_x,
                                initial_width,
                                rollback_width,
                            } => {
                                if phase == EventPhase::Capture || phase == EventPhase::Target {
                                    let (start_x, initial_width) = self.apply_resize_delta(column_id, start_x, initial_width, pe.global_pos.0);
                                    self.resize_state = ResizeState::Dragging {
                                        column_id,
                                        start_x,
                                        initial_width,
                                        rollback_width,
                                    };
                                    cx.invalidate_layout();

                                    // Mark Body dirty so it re-resolves geometry with new column width.
                                    // INV-RESIZE-LAYOUT: Body.layout() calls resolve_layout_geometry
                                    // which re-resolves column geometry from preferred_width.
                                    if let Some(body_id) = self.core.borrow().body_widget_id {
                                        cx.invalidate_layout_by_id(body_id);
                                    }

                                    // INV-42G-3: Re-request continuous frames each frame while dragging.
                                    // Framework resets flag at frame start; widgets must re-request.
                                    cx.request_continuous_frames();

                                    // Maintain cursor during drag.
                                    cx.request_cursor(crate::core::event::CursorIcon::ColResize);
                                    return true; // Consume during resize.
                                }

                                false
                            }

                            // INV-LV-RESIZE-ACTIVATION: Armed accepts DragStart and Move.
                            // INV-RESIZE-TRANSITION: This transition has no phase gate;
                            // idle hover admission below is intentionally different.
                            ResizeState::Armed {
                                column_id,
                                start_x,
                                initial_width,
                                rollback_width,
                            } => {
                                // Transition to Dragging and capture pointer.
                                // INV-RESIZE-CAPTURE: Capture only in Dragging state.
                                cx.capture_pointer(PointerButton::Primary);

                                // Apply the displacement accumulated since arming.
                                let (start_x, initial_width) = self.apply_resize_delta(column_id, start_x, initial_width, pe.global_pos.0);
                                self.resize_state = ResizeState::Dragging {
                                    column_id,
                                    start_x,
                                    initial_width,
                                    rollback_width,
                                };
                                cx.invalidate_layout();

                                // Mark Body dirty so it re-resolves geometry with new column width.
                                if let Some(body_id) = self.core.borrow().body_widget_id {
                                    cx.invalidate_layout_by_id(body_id);
                                }

                                // INV-42I-SMOOTH-1: Request continuous frames for smooth drag.
                                cx.request_continuous_frames();

                                cx.request_cursor(crate::core::event::CursorIcon::ColResize);
                                true
                            }

                            // --- IDLE: Separator hover detection ---
                            ResizeState::Idle => {
                                if matches!(pe.kind, PointerEventKind::DragStart) {
                                    return false;
                                }

                                if phase != EventPhase::Target && phase != EventPhase::Bubble {
                                    return false;
                                }

                                // INV-HOVER-NO-CAPTURE: Skip hover during any capture.
                                if cx.has_pointer_capture() {
                                    return false;
                                }

                                // Suppress separator hover in expansion regions.
                                if self.core.borrow().pointer_in_expansion_region {
                                    self.core.borrow_mut().hovered_separator = None;
                                    return false;
                                }

                                let Some(rect) = cx.widget_global_rect() else {
                                    return false;
                                };

                                // Hit-test separator.
                                let hit_sep = self.hit_test_separator_at(rect, pe.global_pos);

                                // Filter out non-resizable columns from hover.
                                let hit_sep = hit_sep.filter(|hit| self.separator_target_resizable(*hit));

                                // Update hover state in shared core.
                                self.core.borrow_mut().hovered_separator = hit_sep.map(|hit| hit.column_id);

                                // Request cursor if hovering separator.
                                if hit_sep.is_some() {
                                    cx.request_cursor(crate::core::event::CursorIcon::ColResize);
                                }

                                false // Don't consume - allow other handlers.
                            }
                        }
                    }

                    // INV-RESIZE-ARM-FORWARDING: Primary Down can bubble from the
                    // body/footer, so separator arming admits Target and Bubble.
                    PointerEventKind::Down if pe.button == Some(PointerButton::Primary) => {
                        // Only arm from Idle state.
                        if !matches!(self.resize_state, ResizeState::Idle) {
                            return false;
                        }

                        // Target + Bubble phases (mirrors hover detection pattern).
                        if phase != EventPhase::Target && phase != EventPhase::Bubble {
                            return false;
                        }

                        // INV-RESIZE-NO-ARM-DURING-CAPTURE: Cannot arm while capture exists.
                        if cx.has_pointer_capture() {
                            return false;
                        }

                        let Some(rect) = cx.widget_global_rect() else {
                            return false;
                        };

                        // The fixed settings region wins over column modifiers,
                        // separators and sort/reorder arming underneath it.
                        if self.in_header_settings_region(rect, pe.global_pos) {
                            let button = self.header_settings_rect(rect);
                            if pe.global_pos.0 <= button.right() && pe.global_pos.1 >= button.y && pe.global_pos.1 <= button.bottom() {
                                let mut core = self.core.borrow_mut();
                                core.config_overlay_open = !core.config_overlay_open;
                                drop(core);
                                self.config_snapshot = self.core.borrow().build_column_snapshot();
                                cx.invalidate_paint();
                                return true;
                            }

                            return false;
                        }

                        // Pin toggle: CMD+Click (macOS) / CTRL+Click on header/footer cell.
                        if Self::is_platform_pin_modifier(&pe.modifiers) {
                            let global_y = pe.global_pos.1;
                            let header_bottom = rect.y + self.header_height;
                            let footer_top = rect.y + rect.height - self.footer_height;
                            let in_header = global_y >= rect.y && global_y < header_bottom;
                            let in_footer = self.footer_height > 0.0 && global_y >= footer_top;

                            if in_header || in_footer {
                                let local_x = pe.global_pos.0 - rect.x;
                                if let Some(column_id) = self.hit_test_column(local_x) {
                                    let action = super::actions::ListViewAction::ToggleColumnPin { column_id };
                                    let body_id = {
                                        let mut core = self.core.borrow_mut();
                                        super::actions::resolve(&action, &mut core);
                                        core.body_widget_id
                                    };

                                    if let Some(body_id) = body_id {
                                        cx.invalidate_layout_by_id(body_id);
                                    }

                                    return true;
                                }
                            }
                        }

                        if !self.core.borrow().pointer_in_expansion_region {
                            let hit_sep = self.hit_test_separator_at(rect, pe.global_pos);

                            if let Some(hit) = hit_sep {
                                if self.separator_target_resizable(hit) {
                                    // Get resolved initial width for delta calculation.
                                    let Some(initial_width) = self.get_column_width(hit.column_id) else {
                                        return false;
                                    };

                                    // Transition to Armed state.
                                    // INV-RESIZE-CAPTURE: No capture yet - only in Dragging.
                                    self.resize_state = ResizeState::Armed {
                                        column_id: hit.column_id,
                                        start_x: pe.global_pos.0,
                                        initial_width,
                                        rollback_width: initial_width,
                                    };

                                    // Set shared visual state for separator highlight.
                                    // INV-RESIZE-HSCROLL-2: Freeze horizontal scroll during resize.
                                    {
                                        let mut core = self.core.borrow_mut();
                                        core.active_resize_separator = Some(hit.column_id);
                                        if let Some(ref freeze) = core.horizontal_scroll_freeze {
                                            freeze.set(true);
                                        }
                                    }

                                    // Maintain cursor.
                                    cx.request_cursor(crate::core::event::CursorIcon::ColResize);

                                    return true; // Consume - prevent row selection.
                                }
                            }
                        }

                        // Header cell action dispatch via input mapping layer.
                        // Modifier → action mapping is centralized in actions::map_header_click().
                        {
                            let global_y = pe.global_pos.1;
                            let header_bottom = rect.y + self.header_height;
                            let in_header = global_y >= rect.y && global_y < header_bottom;

                            if in_header {
                                let local_x = pe.global_pos.0 - rect.x;
                                if let Some(column_id) = self.hit_test_column(local_x) {
                                    if let Some(action) = super::actions::map_header_click(&pe.modifiers, column_id) {
                                        match action {
                                            super::actions::ListViewAction::BeginColumnReorder { column_id } => {
                                                let (is_reorderable, is_sortable) = self
                                                    .core
                                                    .borrow()
                                                    .column_model()
                                                    .get(column_id)
                                                    .map_or((true, true), |column| (column.reorderable, column.sortable));
                                                let provider_sortable = self.core.borrow().sort_capability_for_column(column_id).is_allowed();

                                                if !is_reorderable && !(is_sortable && provider_sortable) {
                                                    return false;
                                                }

                                                let order_snapshot: Vec<ColumnId> = self.core.borrow().column_model().columns().iter().map(|c| c.id).collect();
                                                self.drag_state = ColumnDragState::Armed {
                                                    column_id,
                                                    start_global_x: pe.global_pos.0,
                                                    reorderable: is_reorderable,
                                                    additive_sort: pe.modifiers.shift,
                                                    order_snapshot,
                                                };
                                                self.animate_header_pressed(cx, column_id, true);
                                                // Reorder holds capture throughout Armed and Active.
                                                cx.capture_pointer(PointerButton::Primary);
                                                return true;
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                            }
                        }

                        false
                    }

                    // INV-AUTOSIZE-VISIBLE: Read current visible rows and the header.
                    // INV-AUTOSIZE-SAME-PATH: Apply through the resize width authority.
                    PointerEventKind::DoubleClick if pe.button == Some(PointerButton::Primary) => {
                        // Only auto-size from Idle or Armed state (not during drag).
                        if matches!(self.resize_state, ResizeState::Dragging { .. }) {
                            return false;
                        }

                        // Target + Bubble phases (same as Down handler).
                        if phase != EventPhase::Target && phase != EventPhase::Bubble {
                            return false;
                        }

                        let Some(rect) = cx.widget_global_rect() else {
                            return false;
                        };

                        let hit_sep = self.hit_test_separator_at(rect, pe.global_pos);

                        if let Some(hit) = hit_sep {
                            let column_id = hit.column_id;

                            // Per-column resizable guard.
                            let is_resizable = self.core.borrow().column_model().get(column_id).map_or(true, |c| c.resizable);

                            if !is_resizable {
                                return false;
                            }

                            // Compute auto-size width from visible content.
                            let auto_width = self.compute_auto_size_width(column_id, cx.text_engine());

                            // Apply via same path as drag resize.
                            self.apply_column_width(column_id, auto_width);
                            cx.invalidate_layout();

                            // Clear any armed state (double-click may arrive after single-click armed).
                            self.commit_resize();

                            // Mark Body dirty for layout update.
                            if let Some(body_id) = self.core.borrow().body_widget_id {
                                cx.invalidate_layout_by_id(body_id);
                            }

                            return true; // Consume.
                        }

                        false
                    }

                    // Reorder completion precedes resize completion on Primary Up.
                    PointerEventKind::Up if pe.button == Some(PointerButton::Primary) => {
                        // Check drag-reorder state first
                        if let ColumnDragState::Active { .. } = &self.drag_state {
                            if phase == EventPhase::Capture || phase == EventPhase::Target {
                                cx.release_pointer();
                                self.commit_drag_reorder(cx);
                                return true;
                            }
                        }

                        if let ColumnDragState::Armed { column_id, additive_sort, .. } = &self.drag_state {
                            let column_id = *column_id;
                            let additive_sort = *additive_sort;

                            self.animate_header_pressed(cx, column_id, false);
                            cx.release_pointer();
                            self.drag_state = ColumnDragState::Idle;

                            let body_id = {
                                let mut core = self.core.borrow_mut();
                                core.request_sort_for_column(column_id, additive_sort);
                                core.body_widget_id
                            };

                            if let Some(body_id) = body_id {
                                cx.invalidate_layout_by_id(body_id);
                            }
                            cx.invalidate_layout();
                            return true;
                        }

                        match self.resize_state {
                            ResizeState::Dragging { .. } => {
                                // INV-RESIZE-CAPTURE-ROUTING: Captured events arrive in Target phase.
                                if phase == EventPhase::Capture || phase == EventPhase::Target {
                                    // Release capture and commit (width already applied).
                                    cx.release_pointer();
                                    self.commit_resize();
                                    return true;
                                }
                                false
                            }
                            ResizeState::Armed { .. } => {
                                // Up before any move: no-op click on separator.
                                // No capture to release, just return to Idle.
                                if phase == EventPhase::Target || phase == EventPhase::Bubble {
                                    self.finalize_resize();
                                    return true;
                                }
                                false
                            }
                            ResizeState::Idle => false,
                        }
                    }

                    _ => {
                        // Other pointer events: only Target phase, no special handling.
                        if phase != EventPhase::Target {
                            return false;
                        }
                        false
                    }
                }
            }
            Event::Text(_) => {
                // SPEC-HAL-176: This branch ignores delivered text; it neither
                // reconstructs keys nor suppresses their paired delivery.
                false
            }
            _ => false,
        }
    }

    /// Reports that the list can receive ordinary framework focus.
    ///
    /// This answer does not itself assign focus or enter keyboard Capture.
    fn focusable(&self) -> bool {
        true
    }

    /// Performs residual row dismissal after higher-priority Escape handling.
    ///
    /// Returns `false` while the configuration panel, resize or reorder owns Escape,
    /// or when no row dismissal is available. Otherwise dispatches selection/focus
    /// clearing, invalidates changed body presentation and invokes callbacks after
    /// the core borrow ends.
    fn clear_row_selection_on_escape(&mut self, cx: &mut EventContext<'_>) -> bool {
        if self.core.borrow().config_overlay_open || !matches!(self.resize_state, ResizeState::Idle) || !matches!(self.drag_state, ColumnDragState::Idle) {
            return false;
        }

        let callbacks = self.core.borrow_mut().dismiss_rows_on_escape();
        let Some(callbacks) = callbacks else {
            return false;
        };

        if callbacks.presentation_changed() {
            self.invalidate_body_paint(cx);
        }
        callbacks.invoke();

        true
    }

    /// Marks the shared row presentation focused.
    ///
    /// Invalidates the body paint only when that stored focus presentation changes.
    fn on_focus(&mut self, cx: &mut EventContext) {
        let changed = {
            let mut core = self.core.borrow_mut();
            let changed = !core.focused;
            core.focused = true;
            changed
        };

        if changed {
            self.invalidate_body_paint(cx);
        }
    }

    /// Clears focused presentation and the row-navigation continuation.
    ///
    /// Requests changed body paint, rolls back active resize and cancels armed or
    /// active reorder through their existing cleanup paths. Pointer release remains
    /// a request handled by the framework.
    fn on_blur(&mut self, cx: &mut EventContext) {
        let changed = {
            let mut core = self.core.borrow_mut();
            let changed = core.focused;
            core.focused = false;
            core.clear_navigation_continuation();
            changed
        };

        if changed {
            self.invalidate_body_paint(cx);
        }

        // INV-RESIZE-CLEAN-EXIT: Focus loss cancels resize.
        if self.is_resize_active() {
            if matches!(self.resize_state, ResizeState::Dragging { .. }) {
                cx.release_pointer();
            }
            self.cancel_resize();
        }

        // Cancel drag-reorder on focus loss.
        // Both Armed and Active hold pointer capture.
        if !matches!(self.drag_state, ColumnDragState::Idle) {
            cx.release_pointer();
            self.cancel_drag_reorder(cx);
        }
    }

    /// Retires the stored row-navigation continuation on unmount.
    fn on_unmount(&mut self) {
        self.core.borrow_mut().clear_navigation_continuation();
    }

    /// Clears header pointer presence and hovered-cell animation.
    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        self.update_header_pointer_presence(cx, None);
        self.clear_header_hover(cx);
    }

    /// Returns the configured expansion-enabled flag for keyboard Capture eligibility.
    ///
    /// The framework retains admission and Capture ownership.
    fn capture_eligible(&self) -> bool {
        self.core.borrow().intent_policy.expansion_enabled
    }

    /// Records entry into framework-owned keyboard Capture.
    fn on_capture_enter(&mut self, _cx: &mut EventContext) {
        self.in_capture = true;
    }

    /// Records Capture exit and dispatches the existing row-selection clear intent.
    fn on_capture_leave(&mut self, _cx: &mut EventContext) {
        self.in_capture = false;
        // Retire the local Capture flag before the existing selection clear.
        let mut core = self.core.borrow_mut();
        core.dispatch_intent(&TabularIntent::Selection(crate::widgets::tabular_view::intents::SelectionIntent::ClearSelection));
    }

    /// Returns `"ListView"` for widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "ListView"
    }
}

#[cfg(test)]
#[path = "header_settings_tests.rs"]
mod header_settings_tests;

#[cfg(test)]
mod drag_proxy_tests {
    use super::*;
    use crate::widgets::tabular_view::data_adapter::{CellCapabilities, DataInvalidationEvent, Extent, UniverseMode};

    struct ComboDragProxySource {
        rows: Vec<RowId>,
    }

    impl ComboDragProxySource {
        fn new() -> Self {
            Self { rows: vec![RowId::new()] }
        }
    }

    impl DataSource for ComboDragProxySource {
        fn row_ids(&self) -> &[RowId] {
            &self.rows
        }

        fn extent(&self) -> Extent {
            Extent::Exact(self.rows.len())
        }

        fn mode(&self) -> UniverseMode {
            UniverseMode::Live
        }

        fn read_cell(&self, _row: RowId, _column: ColumnId) -> ValueState<CellValue> {
            ValueState::Ready(CellValue::String("Alpha".to_string()))
        }

        fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
            CellCapabilities::default()
        }

        fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
            Vec::new()
        }
    }

    #[test]
    fn drag_ghost_internal_layers_are_strictly_ordered() {
        assert!(DRAG_GHOST_SHADOW_LAYER < DRAG_GHOST_SURFACE_LAYER);
        assert!(DRAG_GHOST_SURFACE_LAYER < DRAG_GHOST_ROW_LAYER);
        assert!(DRAG_GHOST_ROW_LAYER < DRAG_GHOST_CHROME_LAYER);
        assert!(DRAG_GHOST_CHROME_LAYER < DRAG_GHOST_TEXT_LAYER);
        assert!(DRAG_GHOST_TEXT_LAYER < DRAG_GHOST_BORDER_LAYER);
        assert_eq!(DRAG_GHOST_SHADOW_LAYER, LAYER_OVERLAY);
    }

    #[test]
    fn combo_backed_string_cells_use_combo_box_drag_proxy() {
        let mut list_view = ListView::new(ComboDragProxySource::new());
        let choice_col = list_view.add_column("Choice", 120.0);
        let plain_col = list_view.add_column("Plain", 120.0);
        list_view.set_column_combo_options(choice_col, vec![("Alpha".to_string(), "Alpha".to_string()), ("Beta".to_string(), "Beta".to_string())]);

        let string_value = ValueState::Ready(CellValue::String("Alpha".to_string()));
        assert!(list_view.test_cell_uses_combo_box_drag_proxy(choice_col, &string_value));
        assert!(!list_view.test_cell_uses_combo_box_drag_proxy(plain_col, &string_value));

        let bool_value = ValueState::Ready(CellValue::Bool(true));
        assert!(!list_view.test_cell_uses_combo_box_drag_proxy(choice_col, &bool_value));
    }
}
