// Shared ListView value host for provider projection, reducer selection and
// retained cell mechanics. Facade/body/footer retain their existing phase,
// input, mounting and invalidation responsibilities.

use std::{
    cell::{Cell as StdCell, Ref},
    collections::{HashMap, HashSet, VecDeque},
    rc::Rc,
};

pub use crate::widgets::tabular_view::row::RowId;
use crate::{
    core::{
        ordered_selection::{OrderedIndex, OrderedSelectionAction, OrderedSelectionState, SelectionMode, reduce_ordered_selection},
        scroll_container::HorizontalScrollLink,
        widget::Widget,
    },
    engines::{
        cell_mechanics::{
            CellMechanicsSubstrate, CompositeChoiceAdmission, CompositeChoiceIdentity, CompositeChoiceManifest, CompositeChoiceMountFacts,
            CompositeChoiceReadiness, CompositeChoiceRoleKey, CompositeChoiceWork, ResidentCellCommit, ResidentCellFamily, ResidentCellSpec,
        },
        cell_source::{Cell as DataCell, ComboBoxCellEditorSpec, PropertyValue},
        hierarchical::{NodeMeta, VisibleRow},
        row_topology::TopologyEngine,
    },
    model::tabular::{
        column::{ColumnModel, ColumnScrollDomain},
        row_heights::RowHeights,
    },
    utils::id::TreeWidgetId,
    widgets::{
        cell_editor_factory::DefaultCellEditorFactory,
        tabular_view::{
            column::{Column, ColumnId},
            column_config::{ColumnConfigurationState, ColumnMetaSnapshot},
            data_adapter::{
                AppliedSortSnapshot, CellValue, DataAdapter, DataSource, Extent, ListViewRowPresentation, OrderRevision, SortCapability, SortKey,
                SortOperation, SortRequestOutcome, ValueState,
            },
            intent_policy::TabularIntentPolicy,
            intents::{
                ActivationIntent, ExpansionIntent, FocusIntent, ReorderIntent, ResizeIntent, SelectionIntent, TabularIntent, VisibilityIntent, WidthIntent,
            },
            row::RowProjection,
            view_config::{self, ViewConfigKey, ViewConfigStore},
        },
    },
};

use super::cell_painter::{CellPainter, DefaultCellPainter};

// Text roles retain their full provider address through every preparation path,
// including a temporarily unresolved observation and a reordered body slot.
pub(super) fn resident_widget_key(
    key: CompositeChoiceRoleKey,
    slot: usize,
    family: Option<crate::engines::cell_mechanics::ResidentCellFamily>,
) -> crate::core::widget_tree::WidgetKey {
    use crate::{core::widget_tree::WidgetKey, engines::cell_mechanics::ResidentCellFamily};

    if family == Some(ResidentCellFamily::Text) {
        WidgetKey::String(format!("text-cell:{}:{}", key.row_id, key.column_id.raw()))
    } else {
        WidgetKey::U64(((key.row_id & 0x0000_FFFF_FFFF_FFFF) << 16) | ((slot as u64 & 0x3FFF) << 2) | 0b10)
    }
}

// Geometry/configuration stamp for the existing Choice window reuse path;
// it qualifies this cache's basis, not global provider freshness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ChoiceWindowBasis {
    order:       OrderRevision,
    base_order:  u64,
    topology:    u64,
    columns:     u64,
    heights:     u64,
    expansion:   u64,
    rows:        usize,
    item_height: u32,
}

/// Stored separator-resize state driven by the ListView facade.
///
/// Carries current delta baselines and the original cancellation width.
/// These values do not themselves acquire pointer capture, change column
/// geometry or invalidate a widget tree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResizeState {
    /// No separator resize is armed.
    Idle,
    /// Separator press recorded, awaiting the first admitted movement.
    Armed {
        /// Column whose trailing separator owns the resize gesture.
        column_id: ColumnId,

        /// Current global logical X baseline for width deltas.
        start_x: f32,

        /// Width at the current pointer baseline; clamping can reset this baseline.
        initial_width: f32,

        /// Original width saved at arming for cancellation through the width authority.
        rollback_width: f32,
    },
    /// Active resize; the facade owns pointer-capture requests and width updates.
    Dragging {
        /// Column whose trailing separator owns the resize gesture.
        column_id: ColumnId,

        /// Current global logical X baseline for width deltas.
        start_x: f32,

        /// Width at the current pointer baseline; clamping can reset this baseline.
        initial_width: f32,

        /// Original width saved at arming for cancellation through the width authority.
        rollback_width: f32,
    },
}

impl Default for ResizeState {
    /// Returns the idle resize state.
    fn default() -> Self {
        Self::Idle
    }
}

// Selection's ephemeral order oracle uses legacy IDs or ready provider lookups.
// An accepted range must make each required key available to key_at.
struct ListViewSelectionIndex<'a, S: DataSource> {
    row_ids:   &'a [RowId],
    adapter:   &'a DataAdapter<S>,
    row_count: usize,
}

impl<S: DataSource> OrderedIndex<RowId> for ListViewSelectionIndex<'_, S> {
    fn len(&self) -> usize {
        self.row_count
    }

    // Fail on a missing accepted member instead of inventing a row identity.
    fn key_at(&self, index: usize) -> RowId {
        if !self.row_ids.is_empty() {
            return self.row_ids[index];
        }
        match self.adapter.row_id_at(index) {
            ValueState::Ready(Some(row_id)) => row_id,
            _ => panic!("order window unavailable for accepted selection range"),
        }
    }

    fn index_of(&self, key: RowId) -> Option<usize> {
        if !self.row_ids.is_empty() {
            return self.row_ids.iter().position(|row_id| *row_id == key);
        }

        match self.adapter.locate_row(key) {
            ValueState::Ready(index) => index,
            _ => None,
        }
    }
}

pub(super) const DEFAULT_ITEM_HEIGHT: f32 = 24.0;

fn bool_editor_enabled(policy: crate::widgets::tabular_view::data_adapter::CellCapabilities) -> bool {
    policy.visible && policy.readable && !policy.redacted && policy.editable && policy.committable
}

/// Shared retained state for the ListView facade, body and footer.
///
/// HAL-192/HAL-193 describe the closed composite; HAL-347 separates row
/// observation from activation and HAL-353 assigns provider order ownership.
///
/// Holds one cell/hierarchical substrate, the provider adapter and the existing
/// ordered-selection state. Provider identities/order, row-axis focus,
/// selection, activation and contextual targets remain separate authorities.
///
/// Public fields expose existing storage, not permission to bypass its owning
/// phase, borrow or lifecycle. Direct mutations do not automatically invalidate
/// a widget tree or invoke consumer callbacks. Coordinate related settings
/// through their owning methods and release shared guards before framework work.
///
/// Range selection requires ready current-order members for every accepted
/// index; the internal order oracle can panic when one is unavailable. Extent
/// counts and row-height queries describe current geometry, not necessarily
/// exact provider cardinality or viewport-bounded total memory/work.
pub struct ListViewCore<S: DataSource> {
    /// Shared cell-mechanics substrate containing the authoritative hierarchical
    /// geometry, columns, rows and expansion state.
    pub cms: CellMechanicsSubstrate,

    /// The data-contract adapter for the supplied provider.
    ///
    /// Provider order, values and capabilities remain with this owner; writable
    /// access does not grant framework event or layout authority.
    pub adapter: DataAdapter<S>,

    /// Owned display titles keyed by column identity.
    pub column_titles: HashMap<ColumnId, String>,

    /// Raw uniform collapsed-strip height used by navigation and geometry.
    ///
    /// Initialized to 24 units; writing this field alone does not update the stored
    /// row-height oracle or invalidate layout.
    pub item_height: f32,

    // Legacy IDs are empty for windowed providers; count is an extent projection.
    // The local height oracle is mirrored into HTS after updates.
    row_ids:                           Vec<RowId>,
    row_count:                         usize,
    row_heights:                       RowHeights,
    // Authored collapsed heights at current source indices. RowHeights holds the
    // resulting allocations, including any mounted expansion.
    pub(super) explicit_row_heights:   HashMap<usize, f32>,
    pub(crate) choice_source_revision: u64,
    realized_preparation:              Option<(u64, ChoiceWindowBasis, f64)>,

    /// The existing reducer-owned row selection, anchor and row-axis focus.
    ///
    /// Direct access does not deliver facade callbacks or grant framework focus.
    pub selection: OrderedSelectionState<RowId>,

    // Continue relative navigation after Escape without restoring live focus.
    navigation_continuation: Option<RowId>,
    focused_column:          Option<ColumnId>,

    /// Stored widget-focus presentation set by the facade's focus lifecycle.
    ///
    /// Writing it does not request or grant framework focus.
    pub focused: bool,

    /// Pending logical scroll offset requested for row-focus reveal.
    ///
    /// The body/scroll owner consumes it through [`Self::take_requested_scroll_y`].
    pub requested_scroll_y: Option<f32>,

    // Mode used by direct navigation, distinct from raw intent_policy writes.
    selection_mode: SelectionMode,

    /// Last body viewport height used for page navigation and reveal calculations.
    pub viewport_height: f32,

    /// Column whose separator currently carries the hover cue.
    pub hovered_separator: Option<ColumnId>,

    /// Column whose separator currently carries the active resize cue.
    pub active_resize_separator: Option<ColumnId>,

    /// Retained body identity used for precise existing layout/paint invalidation.
    ///
    /// This is not a mounted-node or lifetime validation result.
    pub body_widget_id: Option<TreeWidgetId>,

    // Facade Layout supplies concrete cell-edge membership and configured cues.
    pub(crate) cell_edge_declaration:     Option<crate::core::appearance::ListViewCellEdgeDeclaration>,
    pub(crate) leading_cell_edge_at_rest: bool,
    pub(crate) exterior_edges:            bool,

    /// Shared horizontal offset used to align the header and footer with the body.
    pub horizontal_scroll_link: Option<HorizontalScrollLink>,

    /// Shared horizontal-freeze flag used during facade resize and reorder.
    pub horizontal_scroll_freeze: Option<Rc<StdCell<bool>>>,

    /// Current declarative interpretation policy for row input.
    ///
    /// Use [`Self::set_intent_policy`] to synchronize its selection settings.
    /// Writing this field directly performs no reducer synchronization.
    pub intent_policy: TabularIntentPolicy,

    /// Optional view identifier used for preference scoping.
    ///
    /// A missing or empty value disables [`Self::view_config_key`].
    pub view_id: Option<String>,

    /// Optional namespace for preference scoping; absence uses `"default"`.
    pub app_namespace: Option<String>,

    /// Optional backend for view preferences.
    ///
    /// The backend defines persistence semantics, including durability. A store is
    /// used only when the current preference key is available.
    pub config_store: Option<Box<dyn ViewConfigStore>>,

    /// Column baseline captured for the configuration panel's reset operation.
    pub default_column_config: Option<ColumnConfigurationState>,

    /// Whether the facade's column-configuration panel is logically open.
    pub config_overlay_open: bool,

    /// Column currently lifted by the facade's active reorder gesture.
    pub dragged_column_id: Option<ColumnId>,

    /// Current per-column slot positions used to paint sliding columns.
    pub drag_visual_offsets: Option<HashMap<ColumnId, f32>>,

    /// Lifted column's occlusion interval in slot/content-space X coordinates.
    pub ghost_occlude_range: Option<(f32, f32)>,

    /// Painter for realized cell contents; initialized to [`DefaultCellPainter`].
    ///
    /// A custom painter must handle all columns or delegate ordinary cases.
    pub cell_painter: Box<dyn CellPainter>,

    /// Whether the owning configuration path installed a custom cell painter.
    pub custom_cell_painter: bool,

    // Inert projections refreshed together at the existing realization boundary.
    realized_cell_values:             HashMap<(u64, ColumnId), ValueState<CellValue>>,
    realized_date_presentations:      HashMap<(u64, ColumnId), crate::engines::cell_source::DateTimeCellPresentation>,
    realized_readonly_dates:          HashSet<(u64, ColumnId)>,
    realized_row_presentations:       HashMap<u64, ListViewRowPresentation>,
    pub(super) realized_text_editors: HashMap<(u64, ColumnId), crate::engines::cell_source::PreparedTextCell>,
    pub(super) pending_text_edits:    VecDeque<(CompositeChoiceRoleKey, crate::core::widget_tree::WidgetMountToken, crate::engines::cell_source::TextCellEdit)>,
    text_initial_window_consumed:     bool,

    /// Per-column `(label, value)` options for inline string ComboBox editors.
    ///
    /// The label is first; values are forwarded unchanged to resident construction.
    pub combo_box_options: HashMap<ColumnId, Vec<(String, String)>>,

    /// Optional callback receiving explicit policy-produced row activation.
    ///
    /// The facade's deferred callback bundle invokes it after core borrows end.
    /// It is separate from selection/focus observation and grants no domain-action
    /// permission; queue application work for a lawful deferred boundary.
    pub activation_callback: Option<Rc<dyn Fn(RowId)>>,

    /// Optional observer of committed row-axis focus changes.
    ///
    /// Receives `Option<RowId>` after dispatch releases internal borrows.
    /// Installation or direct field mutation does not emit a notification.
    pub focused_row_callback: Option<Rc<dyn Fn(Option<RowId>)>>,

    /// Optional secondary-invocation callback with row, global logical point and target snapshot.
    ///
    /// The target slice is borrowed for the callback. Copy needed identities when
    /// queuing deferred work; the decorative context row is not command scope.
    pub row_context_callback: Option<Rc<dyn Fn(RowId, crate::core::math::Point, &[RowId])>>,

    /// Decorative row marking the open context menu's invocation anchor.
    ///
    /// This value does not define selection, focus or the contextual command set.
    pub context_row: Option<RowId>,

    /// Application-owned subject presentation, independent of all interaction state.
    pub subject_row: Option<RowId>,

    /// Stored scale used for physical-pixel snapping.
    pub scale_factor: f32,

    /// Whether the current pointer hit belongs to an expanded-row region.
    pub pointer_in_expansion_region: bool,

    /// Pending expanded-row factory transferred into the body host during Layout.
    ///
    /// Storing it does not mount a widget. A later re-expansion can construct a new
    /// widget after the earlier expansion host was retired.
    pub row_widget_factory: Option<Box<dyn Fn(RowId) -> Box<dyn Widget>>>,
}

impl<S: DataSource> ListViewCore<S> {
    /// Creates the core, adapter and shared cell/hierarchical substrates for `source`.
    ///
    /// Windowed order starts without a full row-ID vector; legacy order copies the
    /// adapter's IDs. The stored count projects the provider extent. Collapsed rows
    /// start at 24 units with `Multi` selection, the multi intent preset and the
    /// default cell painter. No widgets are mounted or tree work scheduled.
    pub fn new(source: S) -> Self {
        let mut adapter = DataAdapter::new(source);
        let row_ids = if adapter.uses_windowed_order() { Vec::new() } else { adapter.fetch_row_ids().to_vec() };
        let row_count = Self::row_count_from_extent(adapter.extent(), row_ids.len());
        let item_height = DEFAULT_ITEM_HEIGHT;
        let row_heights = RowHeights::with_fixed_height_count(item_height, row_count);
        let mut cms = CellMechanicsSubstrate::new(std::rc::Rc::new(std::cell::RefCell::new(crate::engines::hierarchical::HierarchicalTabularSubstrate::new())));
        cms.set_editor_factory(Box::new(DefaultCellEditorFactory::new()));
        cms.hts_mut().set_row_heights(row_heights.clone());
        if !row_ids.is_empty() {
            cms.hts_mut().set_tree_data(Self::flat_nodes_from_row_ids(&row_ids));
        }

        Self {
            cms,
            adapter,
            column_titles: HashMap::new(),
            item_height,
            row_ids,
            row_count,
            row_heights,
            explicit_row_heights: HashMap::new(),
            choice_source_revision: 0,
            selection: OrderedSelectionState::new(SelectionMode::Multi),
            navigation_continuation: None,
            focused_column: None,
            focused: false,
            requested_scroll_y: None,
            selection_mode: SelectionMode::Multi,
            viewport_height: 0.0,
            hovered_separator: None,
            active_resize_separator: None,
            body_widget_id: None,
            cell_edge_declaration: None,
            leading_cell_edge_at_rest: true,
            exterior_edges: false,
            horizontal_scroll_link: None,
            horizontal_scroll_freeze: None,
            intent_policy: TabularIntentPolicy::multi(),
            view_id: None,
            app_namespace: None,
            config_store: None,
            default_column_config: None,
            config_overlay_open: false,
            dragged_column_id: None,
            drag_visual_offsets: None,
            ghost_occlude_range: None,
            cell_painter: Box::new(DefaultCellPainter),
            custom_cell_painter: false,
            realized_cell_values: HashMap::new(),
            realized_preparation: None,
            realized_date_presentations: HashMap::new(),
            realized_readonly_dates: HashSet::new(),
            realized_row_presentations: HashMap::new(),
            realized_text_editors: HashMap::new(),
            pending_text_edits: VecDeque::new(),
            text_initial_window_consumed: false,
            combo_box_options: HashMap::new(),
            activation_callback: None,
            focused_row_callback: None,
            row_context_callback: None,
            context_row: None,
            subject_row: None,
            scale_factor: 1.0,
            pointer_in_expansion_region: false,
            row_widget_factory: None,
        }
    }

    // Extent testimony supplies geometry count without implying exact cardinality.
    fn row_count_from_extent(extent: Extent, legacy_len: usize) -> usize {
        match extent {
            Extent::Exact(count) | Extent::LowerBound(count) | Extent::UpperBound(count) => count,
            Extent::Bounded { lower, .. } => lower,
            Extent::Unknown | Extent::Streaming => legacy_len,
        }
    }

    fn flat_nodes_from_row_ids(row_ids: &[RowId]) -> Vec<NodeMeta> {
        row_ids
            .iter()
            .map(|row_id| NodeMeta {
                node_id:      row_id.raw(),
                parent_index: None,
                depth:        0,
                has_children: false,
                label:        String::new(),
            })
            .collect()
    }

    // Retain the existing legacy topology replacement sequence and height mirror.
    fn rebuild_flat_topology(&mut self) {
        self.cms.hts_mut().set_tree_data(Vec::new());
        self.cms.hts_mut().set_row_heights(self.row_heights.clone());
        self.cms.hts_mut().set_tree_data(Self::flat_nodes_from_row_ids(&self.row_ids));
    }

    /// Adds a titled column with the supplied preferred width.
    ///
    /// Constructs a new column, delegates its insertion to [`Self::add_column_raw`]
    /// and returns the generated [`ColumnId`].
    pub fn add_column(&mut self, title: &str, width: f32) -> ColumnId {
        let column = Column::new(width);
        self.add_column_raw(title, column)
    }

    /// Appends the supplied column and records its title under the existing ID.
    ///
    /// Initializes the focused column only when absent. This path does not validate
    /// ID uniqueness or invalidate a widget tree.
    pub fn add_column_raw(&mut self, title: &str, column: Column) -> ColumnId {
        let column_id = column.id;
        self.cms.hts_mut().add_column(column);

        if self.focused_column.is_none() {
            self.focused_column = Some(column_id);
        }

        self.column_titles.insert(column_id, title.to_string());

        column_id
    }

    /// Stores `(label, value)` options, label first, for the given column.
    ///
    /// Replaces prior options without modifying their order or contents. The body
    /// owns editor realization; this method mounts nothing and schedules no refresh.
    pub fn set_column_combo_options(&mut self, id: ColumnId, options: Vec<(String, String)>) {
        self.combo_box_options.insert(id, options);
    }

    /// Returns the stored extent projection used for row geometry.
    ///
    /// Exact, lower-bound and upper-bound extents use their reported count; bounded
    /// extents use the lower bound. Unknown or streaming extents use the legacy
    /// row-ID length. This need not be exact provider cardinality.
    pub fn row_count(&self) -> usize {
        self.row_count
    }

    /// Copies the mode used by the direct selection/navigation helpers.
    pub fn selection_mode(&self) -> SelectionMode {
        self.selection_mode
    }

    /// Writes the core's selection mode and the reducer's selection mode.
    ///
    /// This direct setter does not check the interaction-model lock or update
    /// `intent_policy`. Use [`Self::set_intent_policy`] for synchronized policy
    /// configuration; neither method schedules tree work.
    pub fn set_selection_mode(&mut self, mode: SelectionMode) {
        self.selection_mode = mode;
        self.selection.selection_mode = mode;
    }

    /// Configures the intent policy, selection mode and interaction model together.
    ///
    /// Before the reducer locks interaction configuration, applies all three.
    /// After locking, an equal policy returns `true`; a different policy returns
    /// `false` without partially applying the request.
    pub fn set_intent_policy(&mut self, policy: TabularIntentPolicy) -> bool {
        if self.selection.is_interaction_model_locked() {
            return self.intent_policy == policy;
        }

        self.set_selection_mode(policy.selection_mode);
        self.selection.set_interaction_model(policy.interaction_model);
        // SPEC-HAL-200 INV-INTENT-SINGLE-1 (draft) updates the consumer's single retained policy.
        self.intent_policy = policy;
        true
    }

    /// Resolves an ephemeral index in the current order to a [`RowId`].
    ///
    /// Uses the legacy vector when present, otherwise the adapter's current
    /// `Ready` lookup. Returns `None` for an unavailable result; an index is not
    /// stable identity across order changes.
    pub fn index_to_row_id(&self, index: usize) -> Option<RowId> {
        if !self.row_ids.is_empty() {
            return self.row_ids.get(index).copied();
        }
        match self.adapter.row_id_at(index) {
            ValueState::Ready(row_id) => row_id,
            _ => None,
        }
    }

    /// Locates a [`RowId`] in the current legacy projection or ready provider order.
    ///
    /// Returns `None` for a missing or unavailable lookup. The resulting ordinal is
    /// a current observation, not a persistent row identity.
    pub fn row_id_to_index(&self, row_id: RowId) -> Option<usize> {
        if !self.row_ids.is_empty() {
            return self.row_ids.iter().position(|&id| id == row_id);
        }
        match self.adapter.locate_row(row_id) {
            ValueState::Ready(index) => index,
            _ => None,
        }
    }

    /// Returns the first model column's ID, regardless of its visibility.
    pub fn first_column_id(&self) -> Option<ColumnId> {
        self.cms.hts().column_model().columns().first().map(|c| c.id)
    }

    /// Returns the reducer's current row-axis focus, if present.
    ///
    /// This is distinct from widget focus, selection membership and activation.
    pub fn focused_row(&self) -> Option<RowId> {
        self.selection.focus_key
    }

    /// Locates the focused row in the current order.
    ///
    /// Returns `None` without row focus or an available identity lookup.
    pub fn focused_index(&self) -> Option<usize> {
        self.selection.focus_key.and_then(|row_id| self.row_id_to_index(row_id))
    }

    // Live reducer focus takes precedence over the post-Escape continuation.
    fn relative_navigation_index(&self) -> Option<usize> {
        if self.focused_row().is_some() {
            return self.focused_index();
        }

        self.navigation_continuation
            .and_then(|row| self.row_id_to_index(row))
            .filter(|&index| index < self.row_count)
    }

    pub(super) fn clear_navigation_continuation(&mut self) {
        self.navigation_continuation = None;
    }

    /// Tests whether `row_id` is the reducer's current row-axis focus.
    pub fn is_row_focused(&self, row_id: RowId) -> bool {
        self.selection.focus_key == Some(row_id)
    }

    /// Queries current reducer-owned selection membership for `row_id`.
    pub fn is_selected(&self, row_id: RowId) -> bool {
        self.selection.is_selected(row_id)
    }

    /// Resolves `index` and dispatches row-focus movement through the reducer.
    ///
    /// An unavailable identity lookup is a no-op. A reported focus queues reveal
    /// and retires the navigation continuation; this does not assign framework
    /// widget focus or invoke consumer callbacks.
    pub fn set_focus(&mut self, index: usize) {
        if let Some(row_id) = self.index_to_row_id(index) {
            self.dispatch_selection_action(OrderedSelectionAction::FocusTo { key: row_id });
        }
    }

    /// Dispatches row-focus movement for the supplied identity through the reducer.
    ///
    /// A reported focus retires continuation and requests scroll reveal. This
    /// method neither grants framework focus nor invokes consumer callbacks.
    pub fn set_focus_by_row_id(&mut self, row_id: RowId) {
        self.dispatch_selection_action(OrderedSelectionAction::FocusTo { key: row_id });
    }

    /// Resolves the current index and applies the ordinary row-select action.
    ///
    /// An unavailable lookup is a no-op. Selection remains reducer-owned; no input
    /// event, activation callback or tree invalidation is synthesized.
    pub fn action_click(&mut self, index: usize) {
        if let Some(row_id) = self.index_to_row_id(index) {
            self.action_select_row(row_id);
        }
    }

    /// Resolves the current index and dispatches the row-toggle selection action.
    ///
    /// An unavailable lookup is a no-op. This helper does not inspect a live
    /// modifier state or invoke callbacks.
    pub fn action_ctrl_click(&mut self, index: usize) {
        if let Some(row_id) = self.index_to_row_id(index) {
            self.action_toggle_row(row_id);
        }
    }

    /// Selects in `Single` mode, otherwise extends selection to the resolved row.
    ///
    /// An unavailable index lookup is a no-op. The reducer owns anchor and focus.
    ///
    /// # Panics
    ///
    /// A range accepted by the reducer can panic if a required provider order
    /// member is unavailable.
    pub fn action_shift_click(&mut self, index: usize) {
        if self.selection_mode == SelectionMode::Single {
            self.action_click(index);
            return;
        }

        if let Some(row_id) = self.index_to_row_id(index) {
            self.action_extend_to_row(row_id);
        }
    }

    /// Extends selection to the resolved row only in `Multi` mode.
    ///
    /// Other modes and unavailable index lookups are no-ops. This helper does not
    /// acquire pointer capture or route a drag event.
    ///
    /// # Panics
    ///
    /// An accepted range can panic if a required provider order member is unavailable.
    pub fn action_drag_select(&mut self, index: usize) {
        if self.selection_mode != SelectionMode::Multi {
            return;
        }

        if let Some(row_id) = self.index_to_row_id(index) {
            self.action_extend_to_row(row_id);
        }
    }

    /// Dispatches the reducer's select action for `row_id`.
    ///
    /// Any reported focus change requests reveal. No activation or callback is
    /// delivered by this direct helper.
    pub fn action_select_row(&mut self, row_id: RowId) {
        self.dispatch_selection_action(OrderedSelectionAction::Select { key: row_id });
    }

    /// Extends selection to `row_id`, using ordinary selection in `Single` mode.
    ///
    /// The reducer owns anchor, membership and focus; no callback is delivered here.
    ///
    /// # Panics
    ///
    /// An accepted range can panic if a required provider order member is unavailable.
    pub fn action_extend_to_row(&mut self, row_id: RowId) {
        if self.selection_mode == SelectionMode::Single {
            self.action_select_row(row_id);
            return;
        }

        self.dispatch_selection_action(OrderedSelectionAction::ExtendTo { key: row_id });
    }

    /// Dispatches the reducer's toggle action for `row_id`.
    ///
    /// Any reported focus change requests reveal; this does not emit activation or
    /// invoke callbacks.
    pub fn action_toggle_row(&mut self, row_id: RowId) {
        self.dispatch_selection_action(OrderedSelectionAction::Toggle { key: row_id });
    }

    /// Returns the current navigation step in rows, always at least one.
    ///
    /// Uses `floor(viewport_height / item_height)` when both stored values are
    /// positive, otherwise ten. These raw values are not normalized here.
    pub fn page_size(&self) -> usize {
        if self.item_height > 0.0 && self.viewport_height > 0.0 {
            (self.viewport_height / self.item_height).floor() as usize
        } else {
            10
        }
        .max(1)
    }

    /// Computes a relative target index without mutating focus.
    ///
    /// Uses the live row focus or the retained post-Escape navigation origin.
    /// Without either, a negative delta targets the last projected index and a
    /// nonnegative delta targets zero. Existing arithmetic bounds the normal target
    /// against the stored row count; the identity must still be resolved separately.
    pub fn compute_new_focus(&self, delta: isize) -> usize {
        let last = self.row_count().saturating_sub(1);
        match self.relative_navigation_index() {
            Some(idx) => {
                if delta < 0 {
                    idx.saturating_sub((-delta) as usize)
                } else {
                    (idx + delta as usize).min(last)
                }
            }
            None => {
                if delta < 0 {
                    last
                } else {
                    0
                }
            }
        }
    }

    // Page navigation uses the same retained origin with its existing edge fallback.
    pub(super) fn page_navigation_target(&self, up: bool) -> usize {
        let last = self.row_count().saturating_sub(1);
        let page = self.page_size();
        if up {
            self.relative_navigation_index().unwrap_or(last).saturating_sub(page)
        } else {
            self.relative_navigation_index().unwrap_or(0).saturating_add(page).min(last)
        }
    }

    /// Applies navigation one row upward from the current or retained origin.
    ///
    /// Shift in `Multi` mode extends selection before Ctrl is considered. Otherwise
    /// Ctrl moves only row focus; ordinary navigation selects, except that `None`
    /// selection mode moves focus only. Does not invoke consumer callbacks.
    ///
    /// # Panics
    ///
    /// Shift-range reduction can panic if a required provider order member is unavailable.
    pub fn handle_nav_up(&mut self, shift: bool, ctrl: bool) {
        if shift && self.selection_mode == SelectionMode::Multi {
            self.handle_extend_direction(-1);
        } else if ctrl {
            self.handle_move_focus_direction(-1);
        } else {
            self.handle_focus_direction(-1);
        }
    }

    /// Applies navigation one row downward from the current or retained origin.
    ///
    /// Shift in `Multi` mode extends selection before Ctrl is considered. Otherwise
    /// Ctrl moves only row focus; ordinary navigation selects, except that `None`
    /// selection mode moves focus only. Does not invoke consumer callbacks.
    ///
    /// # Panics
    ///
    /// Shift-range reduction can panic if a required provider order member is unavailable.
    pub fn handle_nav_down(&mut self, shift: bool, ctrl: bool) {
        if shift && self.selection_mode == SelectionMode::Multi {
            self.handle_extend_direction(1);
        } else if ctrl {
            self.handle_move_focus_direction(1);
        } else {
            self.handle_focus_direction(1);
        }
    }

    /// Navigates toward index zero using the current selection mode.
    ///
    /// Shift in `Multi` mode extends selection and takes precedence over Ctrl.
    /// Otherwise Ctrl moves focus only; ordinary navigation selects unless the mode
    /// is `None`. The target still requires an available row identity.
    ///
    /// # Panics
    ///
    /// Shift-range reduction can panic if a required provider order member is unavailable.
    pub fn handle_nav_home(&mut self, shift: bool, ctrl: bool) {
        if shift && self.selection_mode == SelectionMode::Multi {
            self.handle_extend_to(0);
        } else if ctrl {
            self.handle_move_focus_to(0);
        } else {
            self.handle_focus_to(0);
        }
    }

    /// Navigates toward the last projected row index.
    ///
    /// Shift in `Multi` mode extends selection and takes precedence over Ctrl.
    /// Otherwise Ctrl moves focus only; ordinary navigation selects unless the mode
    /// is `None`. The target still requires an available row identity.
    ///
    /// # Panics
    ///
    /// Shift-range reduction can panic if a required provider order member is unavailable.
    pub fn handle_nav_end(&mut self, shift: bool, ctrl: bool) {
        let last = self.row_count().saturating_sub(1);
        if shift && self.selection_mode == SelectionMode::Multi {
            self.handle_extend_to(last);
        } else if ctrl {
            self.handle_move_focus_to(last);
        } else {
            self.handle_focus_to(last);
        }
    }

    /// Navigates upward by [`Self::page_size`] from the current or retained origin.
    ///
    /// Without an origin, starts from the last projected index before subtracting
    /// the page step. Shift in `Multi` mode extends before Ctrl is considered;
    /// otherwise Ctrl moves focus only, and ordinary navigation selects unless
    /// selection mode is `None`.
    ///
    /// # Panics
    ///
    /// Shift-range reduction can panic if a required provider order member is unavailable.
    pub fn handle_nav_page_up(&mut self, shift: bool, ctrl: bool) {
        let target = self.page_navigation_target(true);
        if shift && self.selection_mode == SelectionMode::Multi {
            self.handle_extend_to(target);
        } else if ctrl {
            self.handle_move_focus_to(target);
        } else {
            self.handle_focus_to(target);
        }
    }

    /// Navigates downward by [`Self::page_size`] from the current or retained origin.
    ///
    /// Without an origin, starts from zero before adding the page step. Shift in
    /// `Multi` mode extends before Ctrl is considered; otherwise Ctrl moves focus
    /// only, and ordinary navigation selects unless selection mode is `None`.
    ///
    /// # Panics
    ///
    /// Shift-range reduction can panic if a required provider order member is unavailable.
    pub fn handle_nav_page_down(&mut self, shift: bool, ctrl: bool) {
        let target = self.page_navigation_target(false);
        if shift && self.selection_mode == SelectionMode::Multi {
            self.handle_extend_to(target);
        } else if ctrl {
            self.handle_move_focus_to(target);
        } else {
            self.handle_focus_to(target);
        }
    }

    fn handle_focus_direction(&mut self, delta: isize) {
        let new_focus = self.compute_new_focus(delta);
        if let Some(row_id) = self.index_to_row_id(new_focus) {
            if self.selection_mode == SelectionMode::None {
                self.dispatch_selection_action(OrderedSelectionAction::FocusTo { key: row_id });
            } else {
                self.dispatch_selection_action(OrderedSelectionAction::Select { key: row_id });
            }
        }
    }

    fn handle_move_focus_direction(&mut self, delta: isize) {
        let new_focus = self.compute_new_focus(delta);
        self.set_focus(new_focus);
    }

    fn handle_focus_to(&mut self, target: usize) {
        let target = target.min(self.row_count().saturating_sub(1));
        if let Some(row_id) = self.index_to_row_id(target) {
            if self.selection_mode == SelectionMode::None {
                self.dispatch_selection_action(OrderedSelectionAction::FocusTo { key: row_id });
            } else {
                self.dispatch_selection_action(OrderedSelectionAction::Select { key: row_id });
            }
        }
    }

    fn handle_move_focus_to(&mut self, target: usize) {
        let target = target.min(self.row_count().saturating_sub(1));
        self.set_focus(target);
    }

    // Range helpers reject an empty extent before consulting the order oracle.
    fn handle_extend_direction(&mut self, delta: isize) {
        if self.row_count() == 0 {
            return;
        }

        let new_focus = self.compute_new_focus(delta);
        if let Some(row_id) = self.index_to_row_id(new_focus) {
            self.dispatch_selection_action(OrderedSelectionAction::ExtendTo { key: row_id });
        }
    }

    fn handle_extend_to(&mut self, target: usize) {
        if self.row_count() == 0 {
            return;
        }

        let target = target.min(self.row_count().saturating_sub(1));
        if let Some(row_id) = self.index_to_row_id(target) {
            self.dispatch_selection_action(OrderedSelectionAction::ExtendTo { key: row_id });
        }
    }

    /// Takes and clears the pending focus-reveal offset.
    ///
    /// This transfers the request to the scroll owner; it neither changes the
    /// actual scroll position nor clears row focus.
    pub fn take_requested_scroll_y(&mut self) -> Option<f32> {
        self.requested_scroll_y.take()
    }

    /// Copies current model columns and titles into panel metadata.
    ///
    /// Includes hidden columns in model order with visibility, scroll domain and
    /// order index. A missing title becomes an empty string.
    pub fn build_column_snapshot(&self) -> Vec<ColumnMetaSnapshot> {
        self.cms
            .hts()
            .column_model()
            .columns()
            .iter()
            .enumerate()
            .map(|(i, col)| ColumnMetaSnapshot {
                id:          col.id,
                title:       self.column_titles.get(&col.id).cloned().unwrap_or_default(),
                visible:     col.visible,
                domain:      col.scroll_domain,
                order_index: i,
            })
            .collect()
    }

    /// Builds the current preference key when a nonempty `view_id` exists.
    ///
    /// Returns `None` for a missing or empty view ID. An absent application
    /// namespace uses `"default"`; the widget-type component is `"list_view"`.
    /// This query performs no storage access.
    pub fn view_config_key(&self) -> Option<ViewConfigKey> {
        let view_id = self.view_id.as_ref()?;
        if view_id.is_empty() {
            return None;
        }

        Some(ViewConfigKey {
            app_namespace: self.app_namespace.clone().unwrap_or_else(|| "default".to_string()),
            widget_type:   "list_view".to_string(),
            view_id:       view_id.clone(),
        })
    }

    /// Borrows the authoritative column model through the shared substrate.
    ///
    /// Release this mapped guard before any incompatible substrate borrow or
    /// framework work. This query does not copy or independently own the model.
    ///
    /// # Panics
    ///
    /// Panics while the shared substrate has an outstanding incompatible borrow.
    pub fn column_model(&self) -> Ref<'_, ColumnModel> {
        Ref::map(self.cms.hts(), |h| h.column_model())
    }

    /// Sets model visibility and returns whether it changed.
    ///
    /// Missing columns and equal values return `false`. A change invalidates shared
    /// column geometry and advances its revision, without tree invalidation.
    /// This direct path does not guard the last visible column.
    pub fn set_column_visible(&mut self, id: ColumnId, visible: bool) -> bool {
        self.cms.hts_mut().set_column_visible(id, visible)
    }

    /// Toggles model visibility, returning `false` for a missing column.
    ///
    /// Delegates geometry/revision changes to the substrate. There is no
    /// last-visible-column guard or automatic tree invalidation.
    pub fn toggle_column_visible(&mut self, id: ColumnId) -> bool {
        self.cms.hts_mut().toggle_column_visible(id)
    }

    /// Returns whether the column exists and is visible in the model.
    pub fn is_column_visible(&self, id: ColumnId) -> bool {
        self.cms.hts().is_column_visible(id)
    }

    /// Sets the column's pinned or scrollable domain through the substrate.
    ///
    /// Returns its changed flag and preserves the existing model checks and
    /// geometry invalidation. It does not schedule widget-tree work.
    pub fn set_column_scroll_domain(&mut self, id: ColumnId, domain: ColumnScrollDomain) -> bool {
        self.cms.hts_mut().set_column_scroll_domain(id, domain)
    }

    /// Attempts the supplied column-ID order through the substrate.
    ///
    /// Returns the model's changed flag under its existing ordering constraints.
    /// This reorders column presentation, not provider rows, and schedules no
    /// widget-tree invalidation.
    pub fn reorder_columns(&mut self, new_order: &[ColumnId]) -> bool {
        self.cms.hts_mut().reorder_columns(new_order)
    }

    /// Passes a preferred column width to the authoritative substrate.
    ///
    /// Retains its existing width/geometry behavior without an additional core
    /// validator or widget-tree invalidation.
    pub fn set_column_width(&mut self, id: ColumnId, width: f32) {
        self.cms.hts_mut().set_column_width(id, width);
    }

    /// Submits a user-resize proposal to the substrate's width authority.
    ///
    /// Returns the optional accepted width, including any owner-applied constraint.
    /// This method does not persist preferences, own pointer capture or invalidate
    /// a widget tree.
    pub fn commit_user_resize(&mut self, id: ColumnId, proposed_width: f32) -> Option<f32> {
        self.cms.hts_mut().commit_user_resize(id, proposed_width)
    }

    /// Applies the independently usable parts of a column configuration.
    ///
    /// Attempts order replacement only when length and membership match the current
    /// columns. Then, for each live ID, applies finite positive preferred widths
    /// through the existing min/max constraints, visibility and scroll domain.
    /// Returns whether any delegated change occurred.
    ///
    /// This is a partial application path, not an atomic whole-configuration
    /// transaction. It does not schedule widget-tree invalidation.
    pub fn apply_column_configuration(&mut self, config: &ColumnConfigurationState) -> bool {
        let live_ids: Vec<ColumnId> = self.cms.hts().column_model().columns().iter().map(|c| c.id).collect();
        let live_set: HashSet<ColumnId> = live_ids.iter().copied().collect();
        let order_valid = config.column_order.len() == live_ids.len() && config.column_order.iter().all(|id| live_set.contains(id));
        let mut changed = false;

        if order_valid {
            changed |= self.reorder_columns(&config.column_order);
        }

        // Width, visibility and domain remain independent even if order was rejected.
        for id in live_ids {
            if let Some(width) = config.preferred_width_for(id)
                && width.is_finite()
                && width > 0.0
            {
                let target = self.column_model().get(id).map(|column| {
                    width
                        .max(column.min_width.max(crate::model::tabular::column::MIN_COL_WIDTH))
                        .min(column.max_width)
                });
                if let Some(target) = target {
                    let current = self.column_model().get(id).map(|column| column.preferred_width);
                    if current != Some(target) {
                        self.set_column_width(id, target);
                        changed = true;
                    }
                }
            }

            changed |= self.set_column_visible(id, config.is_visible(id));
            changed |= self.set_column_scroll_domain(id, config.domain_for(id));
        }

        changed
    }

    /// Returns total width from the current column layout.
    ///
    /// Requires resolved column layout; this query does not resolve it.
    pub fn content_width(&self) -> f32 {
        self.cms.hts().column_layout().total_width()
    }

    /// Returns current row geometry height over the stored extent projection.
    ///
    /// Fixed height uses `height * row_count`; variable height sums every projected
    /// row. The result is not an exact provider-cardinality or viewport-bounded
    /// work guarantee.
    pub fn content_height(&self) -> f32 {
        if let Some(h) = self.row_heights.fixed_height() {
            h * self.row_count as f32
        } else {
            (0..self.row_count).map(|index| self.row_heights.height_at(index)).sum()
        }
    }

    /// Reads the current row-height oracle at `index`.
    ///
    /// Fixed-height mode returns its height without checking index bounds.
    /// Variable-height mode returns zero for a missing index.
    pub fn row_height_at_index(&self, index: usize) -> f32 {
        self.row_heights.height_at(index)
    }

    /// Computes the top coordinate of an index from the row-height oracle.
    ///
    /// Fixed height multiplies the index by the height; variable height sums the
    /// preceding heights. This query neither validates row identity nor bounds
    /// work to the visible window.
    pub fn row_top_at_index(&self, index: usize) -> f32 {
        if let Some(h) = self.row_heights.fixed_height() {
            index as f32 * h
        } else {
            (0..index).map(|i| self.row_heights.height_at(i)).sum()
        }
    }

    /// Stores a raw height for the row's currently resolved index.
    ///
    /// An unavailable identity lookup is a no-op. Fixed-height storage is promoted
    /// to a full-count variable vector before writing, then cloned into the
    /// substrate. No finite-value validation or tree invalidation is added here.
    pub fn set_row_height_at(&mut self, row_id: RowId, height: f32) {
        let Some(index) = self.row_id_to_index(row_id) else {
            return;
        };

        self.explicit_row_heights.insert(index, height);
        self.set_effective_row_height(index, height);
    }

    pub(super) fn resolve_inherited_item_height(&mut self, height: f32) {
        let previous = self.item_height;
        if height == previous {
            return;
        }

        self.item_height = height;
        if self.row_heights.fixed_height().is_some() {
            self.row_heights.set_fixed_height(height);
        } else {
            let explicit = &self.explicit_row_heights;
            self.row_heights
                .offset_variable_heights(height - previous, |index| !explicit.contains_key(&index));
        }
        self.cms.hts_mut().set_row_heights(self.row_heights.clone());
    }

    pub(super) fn collapsed_height_at(&self, index: usize) -> f32 {
        self.explicit_row_heights.get(&index).copied().unwrap_or(self.item_height)
    }

    pub(super) fn set_row_expansion_height(&mut self, row_id: RowId, extra: f32) {
        if let Some(index) = self.row_id_to_index(row_id) {
            let height = self.collapsed_height_at(index) + extra;
            if self.row_heights.height_at(index) != height {
                self.set_effective_row_height(index, height);
            }
        }
    }

    fn set_effective_row_height(&mut self, index: usize, height: f32) {
        // Promotion allocates the existing full-count height vector.
        if self.row_heights.fixed_height().is_some() {
            self.row_heights.promote_to_variable();
        }

        self.row_heights.set_height(index, height);
        self.cms.hts_mut().set_row_heights(self.row_heights.clone());
    }

    /// Copies visible identities and indices into current row geometry projections.
    ///
    /// Uses each supplied node ID and row index with the core's height oracle.
    /// The caller supplies the visible window; this method does not fetch order,
    /// validate its revision or change scroll state.
    pub fn project_visible_rows(&self, visible_rows: &[VisibleRow]) -> Vec<RowProjection> {
        visible_rows
            .iter()
            .map(|vr| {
                let row_id = RowId::from_raw(vr.node_id);
                RowProjection::new(row_id, vr.row_index, self.row_top_at_index(vr.row_index), self.row_height_at_index(vr.row_index))
            })
            .collect()
    }

    /// Projects candidates intersecting the current stored viewport.
    ///
    /// Legacy mode first collects the full row-ID sequence; windowed mode uses the
    /// adapter's cached order window. Filters with the current scroll/height
    /// arithmetic and returns row identities, indices, tops and heights. This query
    /// does not fetch an unavailable window or promise viewport-bounded total work.
    pub fn visible_row_projections(&self) -> Vec<RowProjection> {
        // SPEC-PM-017: f32 shim — rung 2.
        let scroll_y = self.cms.hts().scroll_offset() as f32;
        let viewport_bottom = scroll_y + self.viewport_height;
        let mut projections = Vec::new();

        // Legacy order collects all candidates; windowed order uses its cached window.
        let candidates: Vec<(usize, RowId)> = if !self.row_ids.is_empty() {
            self.row_ids.iter().copied().enumerate().collect()
        } else {
            self.adapter
                .cached_order_window()
                .map(|window| {
                    window
                        .row_ids
                        .iter()
                        .copied()
                        .enumerate()
                        .map(|(offset, row_id)| (window.start + offset, row_id))
                        .collect()
                })
                .unwrap_or_default()
        };

        for (index, row_id) in candidates {
            let y_offset = self.row_top_at_index(index);
            let height = self.row_height_at_index(index);
            if y_offset + height < scroll_y {
                continue;
            }

            if y_offset > viewport_bottom {
                break;
            }

            projections.push(RowProjection::new(row_id, index, y_offset, height));
        }

        projections
    }

    /// Resolves a visible identity window using the existing order path.
    ///
    /// Legacy mode delegates to the substrate's current viewport and ignores the
    /// supplied height. Windowed mode uses that height, row geometry and current
    /// overscan to request a provider window. A non-ready window becomes an empty
    /// vector; this method does not schedule an automatic retry.
    pub fn visible_rows_for_viewport(&mut self, viewport_height: f32) -> Vec<VisibleRow> {
        self.try_visible_rows_for_viewport(viewport_height).unwrap_or_default()
    }

    // None represents a non-ready provider window; the public wrapper returns empty.
    pub(crate) fn try_visible_rows_for_viewport(&mut self, viewport_height: f32) -> Option<Vec<VisibleRow>> {
        if !self.adapter.uses_windowed_order() {
            let (visible, _, _) = self.cms.hts_mut().visible_rows_with_total();
            return Some(visible);
        }

        if self.row_count == 0 || viewport_height <= 0.0 {
            return Some(Vec::new());
        }

        let scroll_y = self.cms.hts().scroll_offset().max(0.0);

        // Fixed-height lookup uses arithmetic overscan; variable height scans from zero.
        let (start, end) = if let Some(height) = self.row_heights.fixed_height() {
            let first = (scroll_y / height as f64).floor() as usize;
            let visible_count = (viewport_height / height).ceil() as usize;
            let start = first.saturating_sub(2).min(self.row_count);
            let end = first.saturating_add(visible_count).saturating_add(3).min(self.row_count);
            (start, end)
        } else {
            let mut y = 0.0f64;
            let mut start = 0usize;
            while start < self.row_count && y + self.row_heights.height_at(start) as f64 <= scroll_y {
                y += self.row_heights.height_at(start) as f64;
                start += 1;
            }

            let mut end = start;
            let viewport_bottom = scroll_y + viewport_height as f64;
            while end < self.row_count && y < viewport_bottom {
                y += self.row_heights.height_at(end) as f64;
                end += 1;
            }

            (start.saturating_sub(2), end.saturating_add(2).min(self.row_count))
        };

        let length = end.saturating_sub(start);
        let ValueState::Ready(window) = self.adapter.fetch_order_window(start, length) else {
            return None;
        };

        Some(
            window
                .row_ids
                .into_iter()
                .enumerate()
                .map(|(offset, row_id)| VisibleRow {
                    node_id:      row_id.raw(),
                    row_index:    window.start + offset,
                    depth:        0,
                    expanded:     false,
                    has_children: false,
                    guide_mask:   0,
                    stem_down:    false,
                    label:        String::new(),
                })
                .collect(),
        )
    }

    // Reuse is unavailable while reveal, resize/reorder, expansion or geometry
    // changes prevent an unchanged current window basis.
    pub(crate) fn choice_window_basis(&self) -> Option<ChoiceWindowBasis> {
        if self.cms.hts().expansion().expanded_count() != 0 {
            return None;
        }

        self.resident_layout_basis()
    }

    // Current resident data can use an unchanged expanded layout; accelerated
    // scrolling keeps its separate, stricter admission above.
    pub(crate) fn resident_layout_basis(&self) -> Option<ChoiceWindowBasis> {
        let hts = self.cms.hts();
        if self.requested_scroll_y.is_some()
            || self.dragged_column_id.is_some()
            || self.active_resize_separator.is_some()
            || !hts.geometry().is_resolved()
            || hts.geometry().model_version() != hts.column_model().version()
        {
            return None;
        }

        Some(ChoiceWindowBasis {
            order:       self.adapter.order_revision(),
            base_order:  hts.base_row_order_epoch(),
            topology:    hts.topology().topology_version(),
            columns:     hts.column_model().version(),
            heights:     self.row_heights.height_version(),
            expansion:   hts.expansion().version(),
            rows:        self.row_count,
            item_height: self.item_height.to_bits(),
        })
    }

    /// Copies the provider-confirmed applied sort snapshot, if available.
    ///
    /// A requested operation is not confirmation of the resulting sort.
    pub fn applied_sort(&self) -> Option<AppliedSortSnapshot> {
        self.adapter.applied_sort()
    }

    /// Asks the adapter for the provider's sort key for `column_id`.
    pub fn sort_key_for_column(&self, column_id: ColumnId) -> Option<SortKey> {
        self.adapter.sort_key_for_column(column_id)
    }

    /// Returns the intersection of column exposure and provider sort capability.
    ///
    /// A missing or non-sortable column returns `Unsupported`. Otherwise the
    /// adapter resolves the provider key and current capability.
    pub fn sort_capability_for_column(&self, column_id: ColumnId) -> SortCapability {
        let exposed = self.column_model().get(column_id).map(|column| column.sortable).unwrap_or(false);
        if !exposed {
            return SortCapability::Unsupported;
        }

        self.adapter
            .sort_key_for_column(column_id)
            .map(|key| self.adapter.sort_capability(&key))
            .unwrap_or(SortCapability::Unsupported)
    }

    /// Submits a replace or additive cycle when the column's sort capability allows it.
    ///
    /// Returns `None` when capability is unavailable or no provider key exists.
    /// Uses [`Self::request_sort`] for the actual submission and current sync/save
    /// effects; it does not calculate a local row permutation.
    pub fn request_sort_for_column(&mut self, column_id: ColumnId, additive: bool) -> Option<SortRequestOutcome> {
        if !self.sort_capability_for_column(column_id).is_allowed() {
            return None;
        }

        let key = self.adapter.sort_key_for_column(column_id)?;
        let operation = if additive { SortOperation::CycleAdditive(key) } else { SortOperation::CycleReplace(key) };

        Some(self.request_sort(operation))
    }

    /// Submits an operation to the adapter, then processes source invalidation.
    ///
    /// Returns the provider's actual outcome. An immediate `Applied` result saves
    /// its sort specification when both a preference key and store exist.
    /// Other outcomes do not take that immediate save path. No tree invalidation
    /// or consumer callback is scheduled here.
    pub fn request_sort(&mut self, operation: SortOperation) -> SortRequestOutcome {
        let outcome = self.adapter.request_sort(operation);
        self.sync_data_source();

        // Only this immediate Applied path writes a requested preference here.
        if let SortRequestOutcome::Applied { snapshot, .. } = &outcome
            && let Some(key) = self.view_config_key()
            && let Some(store) = self.config_store.as_ref()
        {
            view_config::save_sort_preference(&self.column_model(), &snapshot.spec, &key, store.as_ref());
        }

        outcome
    }

    /// Clears the optional stored preference and requests the provider baseline.
    ///
    /// Returns `None` without a confirmed snapshot. Submits directly to the adapter,
    /// then synchronizes source invalidation, avoiding the ordinary immediate save
    /// path for this reset. No cached startup row order is restored.
    pub fn reset_sort_preference(&mut self) -> Option<SortRequestOutcome> {
        let baseline = self.applied_sort()?.spec.baseline;

        if let Some(key) = self.view_config_key()
            && let Some(store) = self.config_store.as_ref()
        {
            view_config::clear_sort_preference(&self.column_model(), &key, store.as_ref());
        }

        let outcome = self.adapter.request_sort(SortOperation::ClearToBaseline(baseline));
        self.sync_data_source();

        Some(outcome)
    }

    /// Refreshes the core's inert projections and CMS cells for the supplied rows.
    ///
    /// Clears the previous value, date-presentation, read-only-date and row-style
    /// maps, then reads current columns and visible rows. All values receive the
    /// visible/readable/redacted gate before lowering; admitted dates may carry
    /// prepared presentation and a read-only marker.
    ///
    /// Stores the actual value state separately from CMS placeholder text. The
    /// caller owns the realization boundary and tree scheduling.
    ///
    /// Requires the current column layout to be resolved.
    pub fn realize_visible_cells(&mut self, visible_rows: &[VisibleRow]) {
        self.realized_cell_values.clear();
        self.realized_date_presentations.clear();
        self.realized_readonly_dates.clear();
        self.realized_row_presentations.clear();
        self.realized_text_editors.clear();

        let column_ids: Vec<ColumnId> = self.cms.hts().column_layout().body_slots().map(|slot| slot.column_id).collect();
        let mut cells: HashMap<(u64, ColumnId), Option<DataCell>> = HashMap::new();
        for row in visible_rows {
            let row_id = RowId::from_raw(row.node_id);
            if let Some(presentation) = self.adapter.prepare_row_presentation(row_id) {
                self.realized_row_presentations.insert(row.node_id, presentation);
            }

            for column_id in &column_ids {
                let value = self.adapter.read_cell(row_id, *column_id);

                // A refused editor must not expose denied source content through
                // the cached fallback. Apply policy before CMS lowering as well.
                let text_value = !self.combo_box_options.contains_key(column_id)
                    && matches!(&value, ValueState::Ready(CellValue::String(_) | CellValue::Int(_) | CellValue::Float(_)));
                let policy = self.adapter.capabilities(row_id, *column_id);
                let value = if !policy.visible {
                    ValueState::Missing
                } else if !policy.readable || policy.redacted {
                    ValueState::Denied { reason: None }
                } else {
                    value
                };

                if text_value
                    && let Some(spec) = self.adapter.prepare_observed_text_cell(row_id, *column_id, self.adapter.order_revision(), policy, &value)
                {
                    self.realized_text_editors.insert((row.node_id, *column_id), spec);
                }

                if let ValueState::Ready(CellValue::DateTime(date)) = &value
                    && let Some(presentation) = self
                        .adapter
                        .prepare_date_time_cell(row_id, *column_id, *date)
                        .and_then(|spec| spec.presentation)
                {
                    self.realized_date_presentations.insert((row.node_id, *column_id), presentation);
                    if !policy.editable || !policy.committable {
                        self.realized_readonly_dates.insert((row.node_id, *column_id));
                    }
                }

                self.realized_cell_values.insert((row.node_id, *column_id), value.clone());
                let mut cell = self.cell_from_value_state(value);
                if let Some(cell) = &mut cell
                    && matches!(cell.value, PropertyValue::Bool(_))
                {
                    cell.editable = bool_editor_enabled(policy);
                }
                cells.insert((row.node_id, *column_id), cell);
            }
        }

        self.cms
            .realize_cell_values_with(visible_rows, |row_id, column_id| cells.remove(&(row_id, column_id)).unwrap_or(None));
        self.realized_preparation = (self.adapter.source().order_revision() == self.adapter.order_revision())
            .then(|| {
                self.resident_layout_basis()
                    .map(|basis| (self.choice_source_revision, basis, self.cms.hts().scroll_offset()))
            })
            .flatten();
    }

    // Reuse the shared prepared cell maps after source refresh, including a
    // refresh already consumed by the facade. Only existing Bool mounts are visited.
    pub(crate) fn collect_current_bool_work(&mut self, layout: Option<(ChoiceWindowBasis, f64)>) -> Vec<CompositeChoiceWork> {
        let revision = self.choice_source_revision;
        let current = self.resident_layout_basis().map(|basis| (basis, self.cms.hts().scroll_offset()));
        let current_basis = layout.is_some() && layout == current;
        let refresh = !current_basis || current.map(|(basis, y)| (revision, basis, y)) != self.realized_preparation;
        let order = self.adapter.order_revision();
        let adapter = &self.adapter;
        let values = &mut self.realized_cell_values;
        self.cms.collect_bool_sync_work(revision, refresh, |row, column| {
            if !current_basis || adapter.source().order_revision() != order {
                return Err(CompositeChoiceReadiness::Stale);
            }

            let id = RowId::from_raw(row);
            let policy = adapter.capabilities(id, column);
            if adapter.source().order_revision() != order {
                return Err(CompositeChoiceReadiness::Stale);
            }

            let value = if !policy.visible {
                ValueState::Missing
            } else if !policy.readable || policy.redacted {
                ValueState::Denied { reason: None }
            } else {
                adapter.read_cell(id, column)
            };
            if adapter.source().order_revision() != order {
                return Err(CompositeChoiceReadiness::Stale);
            }

            let cell = match &value {
                ValueState::Ready(CellValue::Bool(checked)) => Some(DataCell::new(PropertyValue::Bool(*checked), bool_editor_enabled(policy))),
                _ => None,
            };
            values.insert((row, column), value);

            Ok(cell)
        })
    }

    // Prepare owned resident work at the existing deferred boundary before Layout.
    // Read provider values directly; display placeholders are not editor values.
    pub(crate) fn collect_composite_choice_work_for_rows(
        &mut self,
        manifest: Option<CompositeChoiceManifest>,
        mounts: &HashMap<CompositeChoiceRoleKey, CompositeChoiceMountFacts>,
        on_commit: Rc<dyn Fn(CompositeChoiceRoleKey, ResidentCellCommit)>,
        current_rows: Option<&[VisibleRow]>,
        viewport: Option<crate::core::math::Size>,
    ) -> Vec<CompositeChoiceWork> {
        let revision = self.adapter.order_revision();
        let confirmed_empty =
            self.row_count() == 0 && matches!(self.adapter.extent(), Extent::Exact(0) | Extent::UpperBound(0) | Extent::Bounded { lower: 0, upper: 0 });
        let qualified_window = viewport
            .is_some_and(|viewport| viewport.width.is_finite() && viewport.height.is_finite() && viewport.width > 0.0 && viewport.height > 0.0)
            && self.cms.hts().try_column_layout().is_some()
            && self.adapter.source().order_revision() == revision
            && (!self.adapter.uses_windowed_order() || self.adapter.cached_order_window().is_some() || confirmed_empty)
            && (current_rows.is_some() || manifest.as_ref().is_some_and(|manifest| manifest.provider_revision == revision));
        if manifest.as_ref().is_none_or(|manifest| manifest.roles.is_empty()) && !self.cms.has_composite_choice_roles() {
            if current_rows.is_none() {
                self.text_initial_window_consumed |= qualified_window;
                return Vec::new();
            }
        }

        let columns: HashMap<_, _> = self
            .cms
            .hts()
            .column_model()
            .columns()
            .iter()
            .map(|column| (column.id, column.visible))
            .collect();
        let adapter = &self.adapter;
        let options = &self.combo_box_options;
        let read_current = |role: CompositeChoiceRoleKey, realized: bool| {
            use CompositeChoiceAdmission::{NonReady, Ready, Retired};

            // Unknown columns retire; off-window identities need a current lookup.
            let Some(&visible_column) = columns.get(&role.column_id) else {
                return Retired;
            };

            let row = RowId::from_raw(role.row_id);
            if !realized {
                match adapter.locate_row(row) {
                    ValueState::Ready(Some(_)) => {}
                    ValueState::Ready(None) => return Retired,
                    ValueState::Pending => return NonReady(CompositeChoiceReadiness::Pending),
                    ValueState::Denied { .. } => return NonReady(CompositeChoiceReadiness::Denied),
                    ValueState::Error { .. } => return NonReady(CompositeChoiceReadiness::Error),
                    ValueState::Missing => return NonReady(CompositeChoiceReadiness::Missing),
                }
            }

            // Current visibility/readability and editable/committable facts qualify a family.
            let capabilities = adapter.capabilities(row, role.column_id);
            if !(visible_column && capabilities.visible && capabilities.readable && !capabilities.redacted) {
                return NonReady(CompositeChoiceReadiness::PolicyDenied);
            }

            let value = adapter.read_cell(row, role.column_id);
            match &value {
                _ if !(capabilities.editable && capabilities.committable) => NonReady(CompositeChoiceReadiness::PolicyDenied),
                ValueState::Ready(CellValue::String(current_value)) => {
                    if let Some(options) = options.get(&role.column_id) {
                        Ready(ResidentCellSpec::Choice(ComboBoxCellEditorSpec { current_value: current_value.clone(), options: options.clone() }))
                    } else if let Some(spec) = adapter.prepare_observed_text_cell(row, role.column_id, revision, capabilities, &value) {
                        Ready(ResidentCellSpec::Text(spec))
                    } else {
                        Retired
                    }
                }
                ValueState::Ready(CellValue::Int(_) | CellValue::Float(_)) if !options.contains_key(&role.column_id) => {
                    adapter.prepare_observed_text_cell(row, role.column_id, revision, capabilities, &value).map(|spec| Ready(ResidentCellSpec::Text(spec))).unwrap_or(Retired)
                }
                ValueState::Ready(CellValue::DateTime(value)) => {
                    if capabilities.redacted {
                        return NonReady(CompositeChoiceReadiness::PolicyDenied);
                    }
                    match adapter.prepare_date_time_cell(row, role.column_id, *value) {
                        Some(spec) => Ready(ResidentCellSpec::DateTime(spec)),
                        None => NonReady(CompositeChoiceReadiness::Error),
                    }
                }
                ValueState::Ready(_) => Retired,
                ValueState::Pending => NonReady(CompositeChoiceReadiness::Pending),
                ValueState::Denied { .. } => NonReady(CompositeChoiceReadiness::Denied),
                ValueState::Error { .. } => NonReady(CompositeChoiceReadiness::Error),
                ValueState::Missing => NonReady(CompositeChoiceReadiness::Missing),
            }
        };

        let mut prepared = HashMap::new();
        let initial_window = !self.text_initial_window_consumed && qualified_window;
        let mut reading_order = Vec::new();
        let visible_y = self.cms.hts().scroll_offset() as f32;
        let scroll_x = self.horizontal_scroll_link.as_ref().map_or(0.0, |link| link.get());
        let initial_geometry = initial_window
            .then(|| {
                let hts = self.cms.hts();
                hts.try_column_layout()
                    .map(|layout| (layout.pinned_slots().map(|slot| slot.column_id).collect::<HashSet<_>>(), layout.pinned_width()))
            })
            .flatten();
        let initial_visible = |key: CompositeChoiceRoleKey, rect: crate::core::math::RectF| {
            if rect.width <= 0.0 || rect.height <= 0.0 {
                return false;
            }
            initial_geometry.as_ref().zip(viewport).is_some_and(|((pinned, pinned_width), viewport)| {
                let (x, left, right) = if pinned.contains(&key.column_id) {
                    (rect.x, 0.0, pinned_width.min(viewport.width))
                } else {
                    (rect.x - scroll_x, *pinned_width, viewport.width)
                };
                crate::core::math::RectF::new(x, rect.y, rect.width, rect.height)
                    .intersection(&crate::core::math::RectF::new(left, visible_y, (right - left).max(0.0), viewport.height))
                    .is_some()
            })
        };
        let identities = if let Some(rows) = current_rows {
            // Cover configured Choice columns and every already known resident
            // family. A new family in an unknown column remains Layout discovery.
            let mut covered: HashSet<_> = options.keys().copied().collect();
            covered.extend(self.cms.composite_choice_identities().map(|role| role.key.column_id));
            if let Some(manifest) = &manifest {
                covered.extend(manifest.roles.iter().map(|role| role.key.column_id));
            }

            let slots: Vec<_> = self
                .cms
                .hts()
                .column_layout()
                .body_slots()
                .enumerate()
                .filter_map(|(i, slot)| covered.contains(&slot.column_id).then_some((i, slot)))
                .collect();

            // This complete current-window set becomes CMS's desired map in
            // the same operation. Do not materialize an intermediate role Vec.
            let capacity = rows.len().saturating_mul(slots.len());
            let mut roles = HashMap::new();
            for (row, projection) in rows.iter().zip(self.project_visible_rows(rows)) {
                for &(slot, geometry) in &slots {
                    let column_id = geometry.column_id;
                    let key = CompositeChoiceRoleKey {
                        row_id: row.node_id,
                        column_id,
                    };
                    let mut admission = read_current(key, true);
                    if let CompositeChoiceAdmission::Ready(ResidentCellSpec::Text(spec)) = &mut admission {
                        let rect = crate::core::math::RectF::new(geometry.x, projection.y_offset, geometry.width, self.collapsed_height_at(projection.row_index));
                        spec.editor.initial_focus &= initial_visible(key, rect);
                    }
                    if !matches!(admission, CompositeChoiceAdmission::Retired) {
                        if roles.is_empty() {
                            roles.reserve(capacity);
                            prepared.reserve(capacity);
                        }

                        let family = match &admission { CompositeChoiceAdmission::Ready(spec) => Some(spec.family()), _ => self.cms.resident_family(key) };
                        let widget_key = resident_widget_key(key, slot, family);
                        roles.insert(key, CompositeChoiceIdentity { key, widget_key });
                        prepared.insert(key, admission);
                        reading_order.push(key);
                    }
                }
            }

            Some((revision, roles))
        } else {
            manifest.map(|manifest| {
                let realized = manifest.provider_revision == revision;
                for role in &manifest.roles {
                    let mut admission = read_current(role.key, realized);
                    if let CompositeChoiceAdmission::Ready(ResidentCellSpec::Text(spec)) = &mut admission {
                        spec.editor.initial_focus &= initial_visible(role.key, role.rect);
                    }
                    prepared.insert(role.key, admission);
                    reading_order.push(role.key);
                }

                (
                    manifest.provider_revision,
                    manifest
                        .roles
                        .into_iter()
                        .map(|role| {
                            (
                                role.key,
                                CompositeChoiceIdentity {
                                    key:        role.key,
                                    widget_key: role.widget_key,
                                },
                            )
                        })
                        .collect(),
                )
            })
        };

        let initial = initial_window
            .then(|| {
                reading_order
                    .iter()
                    .find(|key| matches!(prepared.get(key), Some(CompositeChoiceAdmission::Ready(ResidentCellSpec::Text(spec))) if spec.editor.initial_focus))
                    .copied()
            })
            .flatten();
        for (key, admission) in &mut prepared {
            if let CompositeChoiceAdmission::Ready(ResidentCellSpec::Text(spec)) = admission {
                spec.editor.initial_focus = Some(*key) == initial;
            }
        }

        if qualified_window {
            self.text_initial_window_consumed = true;
        }

        self.cms.collect_composite_choice_identities(
            identities,
            revision,
            mounts,
            |role, realized| prepared.remove(&role).unwrap_or_else(|| read_current(role, realized)),
            on_commit,
        )
    }

    pub(super) fn deliver_resident_text_edits(&mut self, mounts: &HashMap<CompositeChoiceRoleKey, CompositeChoiceMountFacts>) {
        while let Some((role, mount, edit)) = self.pending_text_edits.pop_front() {
            self.sync_data_source();
            let current_mount = mounts
                .get(&role)
                .is_some_and(|facts| facts.target == crate::engines::cell_mechanics::ResidentCellTarget::Text(mount.clone()));
            let visible = self
                .cms
                .hts()
                .column_model()
                .columns()
                .iter()
                .any(|column| column.id == role.column_id && column.visible);
            if !current_mount || !visible || self.combo_box_options.contains_key(&role.column_id) || !self.cms.resident_text_target_current(role, &mount) {
                continue;
            }

            // The adapter requalifies current membership, policy, Ready value
            // and the live offer for every ordered proposal, including refusal.
            self.adapter.edit_text_cell(RowId::from_raw(role.row_id), role.column_id, edit);
            self.sync_data_source();
        }
    }

    // Revalidate the exact resident date role against current source/column/value
    // facts before attempting its existing provider commit.
    pub(crate) fn commit_resident_date(&mut self, role: CompositeChoiceRoleKey, value: crate::model::date_time::DateTimeSelection) {
        self.sync_data_source();
        let row = RowId::from_raw(role.row_id);
        let revision = self.adapter.order_revision();
        let visible = self
            .cms
            .hts()
            .column_model()
            .columns()
            .iter()
            .any(|column| column.id == role.column_id && column.visible);

        // First qualify column, selection validity, resident identity and live row.
        if !visible
            || value.validate().is_err()
            || !self.cms.resident_commit_is_current(role, ResidentCellFamily::DateTime, revision)
            || !matches!(self.adapter.locate_row(row), ValueState::Ready(Some(_)))
        {
            return;
        }

        // Permission and typed current-value checks precede the commit.
        let caps = self.adapter.capabilities(row, role.column_id);
        if !(caps.visible && caps.readable && caps.editable && caps.committable && !caps.redacted) {
            return;
        }

        let ValueState::Ready(CellValue::DateTime(current)) = self.adapter.read_cell(row, role.column_id) else {
            return;
        };

        // A matching typed mode and unchanged revision are still required.
        if current.validate().is_err() || current.mode() != value.mode() || self.adapter.order_revision() != revision {
            return;
        }

        if self.adapter.commit_cell(row, role.column_id, CellValue::DateTime(value)) {
            self.sync_data_source();
        }
    }

    /// Clones the realized value state for the raw row ID and column.
    ///
    /// Returns `ValueState::Missing` when the current realized map has no entry.
    /// Does not read the provider; placeholders and permission states remain
    /// distinguishable from ready values.
    pub fn realized_cell_value_state(&self, node_id: u64, column_id: ColumnId) -> ValueState<CellValue> {
        self.realized_cell_values.get(&(node_id, column_id)).cloned().unwrap_or(ValueState::Missing)
    }

    pub(crate) fn realized_date_presentation(&self, row: u64, column: ColumnId) -> Option<&crate::engines::cell_source::DateTimeCellPresentation> {
        self.realized_date_presentations.get(&(row, column))
    }

    pub(crate) fn realized_readonly_date(&self, row: u64, column: ColumnId) -> bool {
        self.realized_readonly_dates.contains(&(row, column))
    }

    pub(crate) fn realized_row_presentation(&self, row: RowId) -> Option<ListViewRowPresentation> {
        self.realized_row_presentations.get(&row.raw()).copied()
    }

    /// Dispatches supported primitive intents without delivering consumer callbacks.
    ///
    /// Handles selection, focus, expansion, committed resize, visibility, width and
    /// column reorder. Ignores activation, sort, edit, tree and non-commit resize
    /// intents. No widget-tree invalidation or business action is performed.
    ///
    /// # Panics
    ///
    /// Selection-range reduction can panic if a required provider order member is
    /// unavailable; substrate borrow and layout preconditions still apply.
    pub fn dispatch_intent(&mut self, intent: &TabularIntent) {
        let _ = self.dispatch_intent_with_selection_change(intent);
    }

    // Keep only a current navigation origin while dismissing live row selection/focus.
    pub(super) fn dismiss_rows_on_escape(&mut self) -> Option<ListViewDispatchCallbacks> {
        let focused = self.focused_row();
        if focused.is_none() && self.selection.is_selection_empty() {
            return None;
        }

        let origin = focused.filter(|&row| self.row_id_to_index(row).is_some_and(|index| index < self.row_count));
        let callbacks = self.dispatch_intents_and_focus(
            &[
                TabularIntent::Selection(SelectionIntent::ClearSelection),
                TabularIntent::Focus(FocusIntent::RequestClearFocus),
            ],
            None,
        );
        self.navigation_continuation = origin;
        Some(callbacks)
    }

    // Capture callback facts under the core borrow; the caller invokes the bundle
    // only after releasing that borrow. Focus notification precedes activation.
    pub(crate) fn dispatch_intents_and_focus(&mut self, intents: &[TabularIntent], focus_row: Option<RowId>) -> ListViewDispatchCallbacks {
        if !intents.is_empty() || focus_row.is_some() {
            self.selection.lock_interaction_model();
        }

        let previous_focused_row = self.focused_row();
        let mut selection_changed = false;
        let selection_sets_focus = intents.iter().any(|intent| {
            matches!(
                intent,
                TabularIntent::Selection(
                    SelectionIntent::SelectRow { .. }
                        | SelectionIntent::ExtendToRow { .. }
                        | SelectionIntent::ToggleRow { .. }
                        | SelectionIntent::SetSelection { .. }
                )
            )
        });

        for intent in intents {
            selection_changed |= self.dispatch_intent_with_selection_change(intent);
        }

        if let Some(row_id) = focus_row
            && !selection_sets_focus
        {
            self.set_focus_by_row_id(row_id);
        }

        let focused_row = self.focused_row();
        let focused_row_change = (previous_focused_row != focused_row).then_some(focused_row);
        let activation_rows = intents
            .iter()
            .filter_map(|intent| match intent {
                TabularIntent::Activation(ActivationIntent::Activate { row_id }) => Some(*row_id),
                _ => None,
            })
            .collect();

        // Return effects/observers without executing them inside dispatch.
        ListViewDispatchCallbacks {
            presentation_changed: selection_changed || previous_focused_row != focused_row,
            focused_row_callback: focused_row_change.and(self.focused_row_callback.clone()),
            focused_row_change,
            activation_callback: self.activation_callback.clone(),
            activation_rows,
        }
    }

    // Primitive dispatch mutates existing owners; unsupported intent families stay inert.
    fn dispatch_intent_with_selection_change(&mut self, intent: &TabularIntent) -> bool {
        match intent {
            TabularIntent::Selection(selection) => self.dispatch_selection_intent(selection),
            TabularIntent::Focus(focus) => {
                self.dispatch_focus_intent(focus);
                false
            }
            TabularIntent::Expansion(expansion) => {
                self.dispatch_expansion_intent(expansion);
                false
            }
            TabularIntent::Resize(ResizeIntent::Commit { column_id, proposed_width }) => {
                self.commit_user_resize(*column_id, *proposed_width);
                false
            }
            TabularIntent::Resize(ResizeIntent::Begin { .. })
            | TabularIntent::Resize(ResizeIntent::Update { .. })
            | TabularIntent::Resize(ResizeIntent::Cancel { .. }) => false,
            TabularIntent::Visibility(VisibilityIntent::SetVisible { column_id, visible }) => {
                self.set_column_visible(*column_id, *visible);
                false
            }
            TabularIntent::Width(WidthIntent::SetWidth { column_id, width }) => {
                self.set_column_width(*column_id, *width);
                false
            }
            TabularIntent::Reorder(ReorderIntent::Apply { new_order }) => {
                self.reorder_columns(new_order);
                false
            }
            TabularIntent::Sort(_) | TabularIntent::Edit(_) | TabularIntent::Tree(_) | TabularIntent::Activation(_) => false,
        }
    }

    /// Processes adapter invalidation into the core's current projections.
    ///
    /// On changes, advances the checked source revision, retires confirmed removed
    /// selection identities and uses the provider's removal neighbor for focus.
    /// Replaces order/extent geometry through the existing legacy or windowed path,
    /// retires invalid navigation continuation and applies specific height changes.
    /// It does not invoke consumer callbacks or invalidate a widget tree.
    ///
    /// # Panics
    ///
    /// Panics if the checked source-change revision is exhausted.
    pub fn sync_data_source(&mut self) {
        let result = self.adapter.process_invalidation();
        if !result.has_changes() {
            return;
        }

        // Source changes qualify resident revisions before updating projections.
        self.choice_source_revision = self.choice_source_revision.checked_add(1).expect("ListView source revision overflow");

        // Retire confirmed identities and use only a provider-supplied focus neighbor.
        let dead: HashSet<_> = result.removed_rows.iter().copied().collect();
        let removed_focus = self.selection.focus_key.filter(|row| dead.contains(row));
        self.selection.retire_confirmed(&dead);
        if let Some(removed) = removed_focus
            && let Some(neighbor) = self.adapter.removal_neighbor(removed, &dead)
        {
            self.selection.restore_focus_after_retirement(neighbor);
        }

        // Order replacement rebuilds current geometry using the existing extent path.
        if result.base_order_replaced {
            if self.adapter.uses_windowed_order() {
                self.row_ids.clear();
            } else {
                self.row_ids = self.adapter.cached_row_ids().to_vec();
            }
            self.row_count = Self::row_count_from_extent(self.adapter.extent(), self.row_ids.len());
            self.row_heights = RowHeights::with_fixed_height_count(self.item_height, self.row_count);
            self.explicit_row_heights.clear();
            self.cms.hts_mut().replace_base_order_revision();
            if self.adapter.uses_windowed_order() {
                self.cms.hts_mut().set_tree_data(Vec::new());
                self.cms.hts_mut().set_row_heights(self.row_heights.clone());
            } else {
                self.rebuild_flat_topology();
            }
        }

        if result.extent_changed && !result.base_order_replaced {
            self.row_count = Self::row_count_from_extent(self.adapter.extent(), self.row_ids.len());
            self.row_heights = RowHeights::with_fixed_height_count(self.item_height, self.row_count);
            self.explicit_row_heights.clear();
            self.cms.hts_mut().set_row_heights(self.row_heights.clone());
        }

        if let Some(row) = self.navigation_continuation
            && (result.removed_rows.contains(&row) || ((result.base_order_replaced || result.extent_changed) && self.origin_absent_from_current_order(row)))
        {
            self.clear_navigation_continuation();
        }

        if result.row_heights_changed {
            for (row_id, new_height) in &result.height_changes {
                self.set_row_height_at(*row_id, *new_height);
            }
        }
    }

    // Pending lookup cannot prove retirement of a retained navigation origin.
    fn origin_absent_from_current_order(&self, row: RowId) -> bool {
        if self.adapter.uses_windowed_order() {
            // An unavailable lookup does not establish removal.
            matches!(self.adapter.locate_row(row), ValueState::Ready(None))
        } else {
            !self.row_ids.contains(&row)
        }
    }

    fn dispatch_selection_intent(&mut self, intent: &SelectionIntent) -> bool {
        match intent {
            SelectionIntent::SelectRow { row_id } => self.dispatch_selection_action(OrderedSelectionAction::Select { key: *row_id }),
            SelectionIntent::ExtendToRow { row_id } => self.dispatch_selection_action(OrderedSelectionAction::ExtendTo { key: *row_id }),
            SelectionIntent::ToggleRow { row_id } => self.dispatch_selection_action(OrderedSelectionAction::Toggle { key: *row_id }),
            SelectionIntent::ClearSelection => self.dispatch_selection_action(OrderedSelectionAction::ClearSelection),
            SelectionIntent::SetSelection { rows, anchor } => {
                self.clear_navigation_continuation();
                let selection_changed =
                    self.selection.selected_keys.len() != rows.len() || rows.iter().any(|row_id| !self.selection.selected_keys.contains(row_id));

                self.selection.selected_keys.clear();
                self.selection.selected_keys.extend(rows.iter().copied());
                self.selection.anchor_key = *anchor;
                self.selection.focus_key = *anchor;

                if let Some(row_id) = anchor {
                    self.request_scroll_to_reveal_row(*row_id);
                }

                selection_changed
            }
        }
    }

    fn dispatch_focus_intent(&mut self, intent: &FocusIntent) {
        match intent {
            FocusIntent::RequestFocus { row_id, column_id } => {
                self.focused_column = Some(*column_id);
                self.dispatch_selection_action(OrderedSelectionAction::FocusTo { key: *row_id });
            }
            FocusIntent::RequestClearFocus => {
                self.clear_navigation_continuation();
                self.selection.focus_key = None;
            }
            FocusIntent::RequestNavigate { .. } => {}
        }
    }

    // SPEC-HAL-313 INV-313-PHASE-SEP-1 puts the expansion membership change on the intent path.
    fn dispatch_expansion_intent(&mut self, intent: &ExpansionIntent) {
        let mut hts = self.cms.hts_mut();
        let expansion = hts.expansion_mut();
        match intent {
            ExpansionIntent::Expand { row_id } => {
                expansion.expand(*row_id);
            }
            ExpansionIntent::Collapse { row_id } => {
                expansion.collapse(*row_id);
            }
            ExpansionIntent::Toggle { row_id } | ExpansionIntent::ToggleWithCapture { row_id } => {
                expansion.toggle(*row_id);
            }
        }
    }

    // One reducer owns selection/focus; consume its result into reveal bookkeeping.
    fn dispatch_selection_action(&mut self, action: OrderedSelectionAction<RowId>) -> bool {
        let index = ListViewSelectionIndex {
            row_ids:   &self.row_ids,
            adapter:   &self.adapter,
            row_count: self.row_count,
        };
        let result = reduce_ordered_selection(&mut self.selection, action, &index);

        if let Some(row_id) = result.new_focus {
            self.clear_navigation_continuation();
            if self.focused_column.is_none() {
                self.focused_column = self.first_column_id();
            }
            self.request_scroll_to_reveal_row(row_id);
        }

        result.selection_changed
    }

    // Queue a reveal request; the existing scroll owner applies it later.
    fn request_scroll_to_reveal_row(&mut self, row_id: RowId) {
        let Some(index) = self.row_id_to_index(row_id) else {
            return;
        };

        if let Some(scroll_y) = self.compute_scroll_to_reveal_index(index) {
            self.requested_scroll_y = Some(scroll_y);
        }
    }

    fn compute_scroll_to_reveal_index(&self, index: usize) -> Option<f32> {
        let row_top = self.row_top_at_index(index);
        let row_height = self.row_height_at_index(index);
        let row_bottom = row_top + row_height;
        // SPEC-PM-017: f32 shim — rung 2.
        let scroll_y = self.cms.hts().scroll_offset() as f32;
        let viewport_bottom = scroll_y + self.cms.hts().viewport_height().max(self.viewport_height);

        if row_top < scroll_y {
            Some(row_top.max(0.0))
        } else if row_bottom > viewport_bottom {
            Some((row_bottom - self.viewport_height).max(0.0))
        } else {
            None
        }
    }

    // Lower inert CMS values while retaining actual ValueState separately for paint.
    fn cell_from_value_state(&self, value: ValueState<CellValue>) -> Option<DataCell> {
        match value {
            ValueState::Ready(CellValue::String(s)) => Some(DataCell::new(PropertyValue::String(s), true)),
            ValueState::Ready(CellValue::Int(n)) => Some(DataCell::new(PropertyValue::Integer(n), true)),
            ValueState::Ready(CellValue::Float(f)) => Some(DataCell::new(PropertyValue::Float(f), true)),
            ValueState::Ready(CellValue::Bool(b)) => Some(DataCell::new(PropertyValue::Bool(b), true)),
            ValueState::Ready(CellValue::DateTime(value)) => Some(DataCell::new(
                PropertyValue::ReadOnly(Box::new(PropertyValue::String(crate::widgets::tabular_view::data_adapter::date_time_cell_text(value)))),
                true,
            )),
            ValueState::Ready(CellValue::Null) => Some(DataCell::new(PropertyValue::String("\u{2014}".to_string()), true)),
            ValueState::Pending => Some(DataCell::new(PropertyValue::String("...".to_string()), true)),
            ValueState::Denied { .. } => Some(DataCell::new(PropertyValue::String("[denied]".to_string()), true)),
            ValueState::Error { .. } => Some(DataCell::new(PropertyValue::String("[error]".to_string()), true)),
            ValueState::Missing => None,
        }
    }
}

// Owned dispatch facts cross the core borrow boundary before callback invocation.
pub(crate) struct ListViewDispatchCallbacks {
    presentation_changed: bool,
    focused_row_callback: Option<Rc<dyn Fn(Option<RowId>)>>,
    focused_row_change:   Option<Option<RowId>>,
    activation_callback:  Option<Rc<dyn Fn(RowId)>>,
    activation_rows:      Vec<RowId>,
}

impl ListViewDispatchCallbacks {
    pub(crate) fn presentation_changed(&self) -> bool {
        self.presentation_changed
    }

    pub(crate) fn invoke(self) {
        if let (Some(callback), Some(focused_row)) = (self.focused_row_callback, self.focused_row_change) {
            callback(focused_row);
        }

        if let Some(callback) = self.activation_callback {
            for row_id in self.activation_rows {
                callback(row_id);
            }
        }
    }
}
