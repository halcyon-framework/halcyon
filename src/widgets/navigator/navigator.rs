//! Configuration, interaction policy, observations and the retained [`Navigator`] container.
//!
//! The existing HAL310 grid implementation caches full source RowIds, keeps selection
//! locally and can bind a caller-supplied navigation host. Mode presets change grid
//! geometry; they do not install another widget implementation.

use crate::{
    core::{
        event::{Event, EventPhase, KeyCode},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        ordered_selection::{OrderedIndex, OrderedSelectionAction, OrderedSelectionState, SelectionInteractionModel, SelectionMode, reduce_ordered_selection},
        paint::LAYER_CONTENT,
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::navigation_host::{NavigationHost, NavigationIntent, NavigationNodeId},
    utils::id::WidgetInternalId,
    widgets::tabular_view::{
        intent_policy::{ActivationMode, RangePolicy},
        row::RowId,
    },
};

use super::{body::NavigatorBody, data_source::NavigatorDataSource, item_painter::ItemPainter};

use std::{cell::RefCell, rc::Rc};

// ─── Config ─────────────────────────────────────────────────────────────────

/// Raw logical grid geometry, without item chrome or value validation.
///
/// [`ItemPainter`] supplies item visuals. Callers must provide usable dimensions and
/// gaps for the current column, stride, hit and reveal calculations. Presets configure
/// the existing grid; they do not create ListView/List children. Default geometry is
/// 100 by 96 with 12-unit gaps, Left alignment and no width fill.
pub struct NavigatorConfig {
    /// Configured logical item width; default 100. Positive values determine columns;
    /// nonpositive values use one column and full-width painted items.
    pub item_width: f32,

    /// Configured logical item height; default 96. Body extent/paint use a 24-unit fallback
    /// when nonpositive, without normalizing the stored value or every stride/hit calculation.
    pub item_height: f32,

    /// Raw horizontal logical gap between items; default 12.
    pub gap_x: f32,

    /// Raw vertical logical gap between item rows; default 12.
    pub gap_y: f32,

    /// Alignment of fixed-width row slack; default Left. Filled paint geometry supersedes it.
    pub alignment: GridAlignment,

    /// Opt-in stretched paint/item-rect/insertion width, never below positive `item_width`;
    /// default false. Hit testing still uses configured width/alignment rather than this stretch.
    pub fill_width: bool,
}

/// Horizontal placement of unused fixed-width grid-row space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridAlignment {
    /// Starts fixed-width items at the row's left edge.
    Left,

    /// Centres fixed-width items in nonnegative available row slack.
    Center,
}

/// Mode identifiers selecting the current grid configuration presets.
///
/// The painter controls content appearance. Details and List currently map to the icon
/// preset through [`NavigatorConfig::for_mode`]; selecting them does not create headers,
/// a ListView or a different flow widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NavigatorViewMode {
    /// Details identifier; current mode mapping uses the 100-by-96 icon grid.
    Details,

    /// List identifier; current mode mapping uses the icon grid, not column-first flow.
    List,

    /// Selects 80-by-80 item geometry with 8-unit gaps.
    SmallIcon,

    /// Selects default 100-by-96 item geometry with 12-unit gaps.
    Icon,

    /// Selects 128-by-120 item geometry with 12-unit gaps.
    LargeIcon,

    /// Selects 256-by-220 item geometry with 16-unit gaps.
    ExtraLargeIcon,

    /// Selects 240-by-60 item geometry with horizontal/vertical gaps 8 and 4.
    Tile,

    /// Selects width 0, height 64 and gaps 0 and 2; paint resolves nonpositive width to the row.
    Content,
}

/// Explicit policy values installed into one Navigator's local state.
///
/// Selection cardinality/interaction model are forwarded to the existing reducer;
/// mode membership gates runtime mode changes. `activation_mode` and `range_selection`
/// are retained declarations that current input handlers do not consult. Clone copies
/// this value, including its allowed-mode vector; it does not bind selection or widgets.
#[derive(Debug, Clone)]
pub struct NavigatorPolicy {
    /// Membership gate used by [`Navigator::set_view_mode`]. Installing a policy does not
    /// validate that `default_mode` belongs to this vector.
    pub allowed_modes: Vec<NavigatorViewMode>,

    /// Mode assigned by [`Navigator::with_policy`] together with its preset geometry,
    /// without checking allowed-mode membership.
    pub default_mode: NavigatorViewMode,

    /// Cardinality forwarded to ordered selection. None gates ordinary item selection and
    /// navigation; Escape handling precedes that gate and body hover can still update.
    pub selection_mode: SelectionMode,

    /// Interaction model assigned to local ordered selection; its reducer owns transaction
    /// semantics. Installing the policy does not clear or commit existing selection.
    pub interaction_model: SelectionInteractionModel,

    /// Stored activation declaration; current handlers use their existing Enter/text/pointer
    /// paths without consulting this field.
    pub activation_mode: ActivationMode,

    /// Stored range declaration; current handlers pass Shift extension actions to the reducer
    /// without consulting this field.
    pub range_selection: RangePolicy,

    /// Enables direct bound-host actions for navigable item activation and empty-selection
    /// Escape. Bound-host location observation in Update is independent of this flag.
    pub navigation_enabled: bool,
}

impl NavigatorPolicy {
    /// Returns Icon-only, None/Immediate selection, ExplicitOnly activation, Disabled range
    /// and navigation disabled.
    ///
    /// Does not disable framework focus or the body's hover observation. Escape retains
    /// its earlier handling precedence.
    pub fn display_only() -> Self {
        Self {
            allowed_modes:      vec![NavigatorViewMode::Icon],
            default_mode:       NavigatorViewMode::Icon,
            selection_mode:     SelectionMode::None,
            interaction_model:  SelectionInteractionModel::Immediate,
            activation_mode:    ActivationMode::ExplicitOnly,
            range_selection:    RangePolicy::Disabled,
            navigation_enabled: false,
        }
    }

    /// Returns Details/Icon/Tile with Details default, Single/Immediate selection,
    /// OnDoubleClick activation declaration, Disabled range declaration and navigation off.
    ///
    /// The stored activation/range declarations do not change current handler dispatch.
    pub fn single_select() -> Self {
        Self {
            allowed_modes:      vec![NavigatorViewMode::Details, NavigatorViewMode::Icon, NavigatorViewMode::Tile],
            default_mode:       NavigatorViewMode::Details,
            selection_mode:     SelectionMode::Single,
            interaction_model:  SelectionInteractionModel::Immediate,
            activation_mode:    ActivationMode::OnDoubleClick,
            range_selection:    RangePolicy::Disabled,
            navigation_enabled: false,
        }
    }

    /// Returns all eight modes with Details default, Multi/Immediate selection,
    /// OnDoubleClick and ShiftRange declarations, and navigation off.
    pub fn multi_select() -> Self {
        Self {
            allowed_modes:      vec![
                NavigatorViewMode::Details,
                NavigatorViewMode::List,
                NavigatorViewMode::SmallIcon,
                NavigatorViewMode::Icon,
                NavigatorViewMode::LargeIcon,
                NavigatorViewMode::ExtraLargeIcon,
                NavigatorViewMode::Tile,
                NavigatorViewMode::Content,
            ],
            default_mode:       NavigatorViewMode::Details,
            selection_mode:     SelectionMode::Multi,
            interaction_model:  SelectionInteractionModel::Immediate,
            activation_mode:    ActivationMode::OnDoubleClick,
            range_selection:    RangePolicy::ShiftRange,
            navigation_enabled: false,
        }
    }

    /// Returns all eight modes with Details default, Multi/Immediate selection,
    /// OnDoubleClick and ShiftRange declarations, and navigation enabled.
    ///
    /// A caller-supplied source/painter and optional host still define the actual content
    /// and hierarchy; this preset supplies no storage or navigation binding.
    pub fn file_browser() -> Self {
        Self {
            allowed_modes:      vec![
                NavigatorViewMode::Details,
                NavigatorViewMode::List,
                NavigatorViewMode::SmallIcon,
                NavigatorViewMode::Icon,
                NavigatorViewMode::LargeIcon,
                NavigatorViewMode::ExtraLargeIcon,
                NavigatorViewMode::Tile,
                NavigatorViewMode::Content,
            ],
            default_mode:       NavigatorViewMode::Details,
            selection_mode:     SelectionMode::Multi,
            interaction_model:  SelectionInteractionModel::Immediate,
            activation_mode:    ActivationMode::OnDoubleClick,
            range_selection:    RangePolicy::ShiftRange,
            navigation_enabled: true,
        }
    }

    /// Returns Details/Icon/Tile with Icon default, Multi/Transactional selection,
    /// ExplicitOnly and ShiftRange declarations, and navigation enabled.
    ///
    /// Sets policy data only; it creates no chooser, commit control or transaction boundary.
    pub fn asset_picker() -> Self {
        Self {
            allowed_modes:      vec![NavigatorViewMode::Details, NavigatorViewMode::Icon, NavigatorViewMode::Tile],
            default_mode:       NavigatorViewMode::Icon,
            selection_mode:     SelectionMode::Multi,
            interaction_model:  SelectionInteractionModel::Transactional,
            activation_mode:    ActivationMode::ExplicitOnly,
            range_selection:    RangePolicy::ShiftRange,
            navigation_enabled: true,
        }
    }
}

impl Default for NavigatorPolicy {
    /// Returns [`Self::single_select`], including its Details default and navigation-off policy.
    fn default() -> Self {
        Self::single_select()
    }
}

impl Default for NavigatorConfig {
    /// Returns 100-by-96 items, 12-unit horizontal/vertical gaps, Left alignment and `fill_width` false.
    fn default() -> Self {
        Self {
            item_width:  100.0,
            item_height: 96.0,
            gap_x:       12.0,
            gap_y:       12.0,
            alignment:   GridAlignment::Left,
            fill_width:  false,
        }
    }
}

impl NavigatorConfig {
    /// Returns raw zero dimensions/gaps, Left alignment and no fill.
    ///
    /// This value does not install table headers or a ListView. Runtime Details mode
    /// mapping instead uses [`Self::icon`].
    pub fn details() -> Self {
        Self {
            item_width:  0.0,
            item_height: 0.0,
            gap_x:       0.0,
            gap_y:       0.0,
            alignment:   GridAlignment::Left,
            fill_width:  false,
        }
    }

    /// Returns raw zero dimensions/gaps, Left alignment and no fill.
    ///
    /// This value does not install a list widget or column-first flow. Runtime List mode
    /// mapping instead uses [`Self::icon`].
    pub fn list() -> Self {
        Self {
            item_width:  0.0,
            item_height: 0.0,
            gap_x:       0.0,
            gap_y:       0.0,
            alignment:   GridAlignment::Left,
            fill_width:  false,
        }
    }

    /// Returns 80-by-80 geometry, 8-unit gaps, Left alignment and no fill.
    pub fn small_icon() -> Self {
        Self {
            item_width:  80.0,
            item_height: 80.0,
            gap_x:       8.0,
            gap_y:       8.0,
            alignment:   GridAlignment::Left,
            fill_width:  false,
        }
    }

    /// Returns [`Self::default`]: 100-by-96 geometry, 12-unit gaps, Left alignment and no fill.
    pub fn icon() -> Self {
        Self::default()
    }

    /// Returns 128-by-120 geometry, 12-unit gaps, Left alignment and no fill.
    pub fn large_icon() -> Self {
        Self {
            item_width:  128.0,
            item_height: 120.0,
            gap_x:       12.0,
            gap_y:       12.0,
            alignment:   GridAlignment::Left,
            fill_width:  false,
        }
    }

    /// Returns 256-by-220 geometry, 16-unit gaps, Left alignment and no fill.
    pub fn extra_large_icon() -> Self {
        Self {
            item_width:  256.0,
            item_height: 220.0,
            gap_x:       16.0,
            gap_y:       16.0,
            alignment:   GridAlignment::Left,
            fill_width:  false,
        }
    }

    /// Returns 240-by-60 geometry, gaps 8 and 4, Left alignment and no fill.
    pub fn tile() -> Self {
        Self {
            item_width:  240.0,
            item_height: 60.0,
            gap_x:       8.0,
            gap_y:       4.0,
            alignment:   GridAlignment::Left,
            fill_width:  false,
        }
    }

    /// Returns width 0, height 64, gaps 0 and 2, Left alignment and no fill.
    ///
    /// Nonpositive configured width resolves to one full-width painted column.
    pub fn content() -> Self {
        Self {
            item_width:  0.0,
            item_height: 64.0,
            gap_x:       0.0,
            gap_y:       2.0,
            alignment:   GridAlignment::Left,
            fill_width:  false,
        }
    }

    /// Returns the existing grid preset for `mode`.
    ///
    /// Details and List both return [`Self::icon`]. This mapping changes configuration
    /// only; it creates no child, header or alternate widget implementation.
    pub fn for_mode(mode: NavigatorViewMode) -> Self {
        match mode {
            NavigatorViewMode::SmallIcon => Self::small_icon(),
            NavigatorViewMode::Icon => Self::icon(),
            NavigatorViewMode::LargeIcon => Self::large_icon(),
            NavigatorViewMode::ExtraLargeIcon => Self::extra_large_icon(),
            NavigatorViewMode::Tile => Self::tile(),
            NavigatorViewMode::Content => Self::content(),
            // Details/List identifiers keep the existing icon-grid implementation.
            NavigatorViewMode::Details | NavigatorViewMode::List => Self::icon(),
        }
    }
}

// ─── Events ─────────────────────────────────────────────────────────────────

/// Queued local observations taken explicitly through [`Navigator::take_events`].
///
/// They are not autonomous callbacks or navigation commands. In particular Navigated
/// records a direct host call, not its acceptance or completed domain work.
#[derive(Debug, Clone)]
pub enum NavigatorEvent {
    /// A normal primary Down hit a row and ran its selection path; not a pointer-Up activation.
    ItemClicked(RowId),

    /// A second primary Down hit the same cached ordinal within 400 ms.
    ///
    /// That path does not generically also emit ItemActivated.
    ItemDoubleClicked(RowId),

    /// Enter or text i/I without Ctrl/Meta/Alt requested activation without taking the
    /// mapped bound-host path.
    ///
    /// This observation does not itself mutate selection or prove successful domain execution.
    ItemActivated(RowId),

    /// A selection-update observation. Some paths queue it unconditionally; it does not
    /// prove that the selected set differed or that a transaction committed.
    SelectionChanged,

    /// An allowed, different mode was installed with its preset and a zero-scroll request.
    ViewModeChanged(NavigatorViewMode),

    /// The contained node was passed to direct host application before this observation.
    ///
    /// The host call's returned current state is not an acceptance result; this event
    /// does not certify that the requested navigation committed.
    Navigated(NavigationNodeId),
}

// The reducer oracle borrows one stable full-row snapshot for this operation.

pub(crate) struct RowIdOracle<'a> {
    pub row_ids: &'a [RowId],
}

impl<'a> OrderedIndex<RowId> for RowIdOracle<'a> {
    fn len(&self) -> usize {
        self.row_ids.len()
    }

    fn key_at(&self, index: usize) -> RowId {
        self.row_ids[index]
    }

    fn index_of(&self, key: RowId) -> Option<usize> {
        self.row_ids.iter().position(|r| *r == key)
    }
}

// Retained drag bookkeeping; ordinary input keeps reorder arming disabled.

pub(crate) struct DragState {
    // Full dragged IDs and ascending source ordinals; pointer/grab offsets are body-local.
    pub dragged_items:  Vec<RowId>,
    pub source_indices: Vec<usize>,
    pub pointer:        (f32, f32),
    pub insert_index:   usize,
    pub grab_offset:    (f32, f32),
}

// ─── Navigation ────────────────────────────────────────────────────────────

// The caller's host and last observed location. Initial equality skips an immediate query.
pub(crate) struct NavigatorNavigation {
    pub host:              Rc<RefCell<NavigationHost>>,
    pub observed_location: NavigationNodeId,
}

// ─── State ──────────────────────────────────────────────────────────────────

pub(crate) struct NavigatorState {
    // Configuration/policy values are local; no reactive application binding is installed.
    pub config:    NavigatorConfig,
    pub policy:    NavigatorPolicy,
    pub view_mode: NavigatorViewMode,

    // Full source order and current grid/viewport geometry; the body observes actual scroll Y.
    pub row_ids:         Vec<RowId>,
    pub columns:         usize,
    pub hovered_index:   Option<usize>,
    pub available_width: f32,
    pub viewport_height: f32,
    pub scroll_y:        f32,

    // Container and body share the painter, local selection, observations and focus/click facts.
    pub painter:        Rc<dyn ItemPainter>,
    pub selection:      OrderedSelectionState<RowId>,
    pub pending_events: Vec<NavigatorEvent>,
    pub focused:        bool,
    pub last_click:     Option<(usize, web_time::Instant)>,

    // Dormant reorder state is retained without enabling its input path.
    pub drag:          Option<DragState>,
    pub drag_arm:      Option<(usize, (f32, f32))>,
    pub shift_offsets: Vec<f32>,

    // The one-shot scroll request is distinct from the reveal target kept until convergence.
    pub pending_scroll_to: Option<f32>,
    pub scroll_target:     Option<f32>,
    pub navigation:        Option<NavigatorNavigation>,
}

// ─── Navigator ───────────────────────────────────────────────────────────────

/// Retained container for a caller-supplied item source, painter and local selection.
///
/// Owns shared source/state handles used by [`NavigatorBody`]; WidgetTree retains the
/// mounted widget values. Ordinary composition places ScrollArea between container
/// and body. Items are painted delegates, not item widget children.
///
/// Source order is cached as full RowId vectors during Layout/invalidation. Selection
/// supplied through [`Self::with_selection`] is copied, not bound reactively. Optional
/// navigation uses the caller's explicitly supplied host; no host is discovered.
pub struct Navigator<S: NavigatorDataSource> {
    id:     WidgetInternalId,
    state:  Rc<RefCell<NavigatorState>>,
    source: Rc<RefCell<S>>,

    // The last maximum viewport height supplies page and drag-edge calculations.
    last_body_h: f32,
}

impl<S: NavigatorDataSource> Navigator<S> {
    /// Owns `source` in a shared local handle and retains `painter` with fresh widget identity.
    ///
    /// Starts with empty cached IDs/events, one column, no hover/drag/navigation/scroll
    /// request and zero observed geometry. Uses the single-select policy's Details mode
    /// but raw default 100-by-96 grid config. Source enumeration begins in Layout; this
    /// constructor neither mounts nor hydrates a bound location.
    pub fn new(source: S, painter: Rc<dyn ItemPainter>) -> Self {
        let policy = NavigatorPolicy::default();

        Self {
            id:          WidgetInternalId::new(),
            state:       Rc::new(RefCell::new(NavigatorState {
                config: NavigatorConfig::default(),
                policy: policy.clone(),
                view_mode: policy.default_mode,
                row_ids: Vec::new(),
                columns: 1,
                hovered_index: None,
                available_width: 0.0,
                viewport_height: 0.0,
                scroll_y: 0.0,
                painter,
                selection: OrderedSelectionState::new(policy.selection_mode),
                pending_events: Vec::new(),
                focused: false,
                last_click: None,
                drag: None,
                drag_arm: None,
                shift_offsets: Vec::new(),
                pending_scroll_to: None,
                scroll_target: None,
                navigation: None,
            })),
            source:      Rc::new(RefCell::new(source)),
            last_body_h: 0.0,
        }
    }

    /// Stores raw geometry without validation, normalization or tree invalidation.
    ///
    /// Callers supply usable dimensions/gaps and retain lawful scheduling ownership.
    pub fn with_config(self, config: NavigatorConfig) -> Self {
        self.state.borrow_mut().config = config;
        self
    }

    /// Assigns selection cardinality/interaction model, default mode, its preset and policy.
    ///
    /// Does not validate default-mode membership, clear existing selection or create a
    /// transaction. It replaces any previously supplied custom geometry.
    pub fn with_policy(self, policy: NavigatorPolicy) -> Self {
        let mut state = self.state.borrow_mut();

        state.selection.selection_mode = policy.selection_mode;
        state.selection.interaction_model = policy.interaction_model;
        state.view_mode = policy.default_mode;
        state.config = NavigatorConfig::for_mode(policy.default_mode);
        state.policy = policy;

        drop(state);
        self
    }

    /// Ignores unlisted or equal modes; otherwise installs `mode` and its grid preset.
    ///
    /// Resets local observed scroll to zero, queues a zero-scroll request and ViewModeChanged.
    /// Retains selection/focus and the current committed reveal target. It does not rebuild
    /// a child or itself request Layout/invalidation.
    pub fn set_view_mode(&self, mode: NavigatorViewMode) {
        let mut state = self.state.borrow_mut();

        // Mode membership is checked before any configuration or scroll mutation.
        if !state.policy.allowed_modes.contains(&mode) {
            return; // INV-310-12: mode not allowed
        }

        // An equal mode preserves custom geometry and pending state.
        if state.view_mode == mode {
            return; // no-op
        }

        state.view_mode = mode;
        state.config = NavigatorConfig::for_mode(mode);

        // Reset observed scroll/request; the committed reveal target is retained.
        // SPEC-HAL-310 INV-310-9 (draft) resets scroll on a mode change without replacing selection.
        state.scroll_y = 0.0;
        state.pending_scroll_to = Some(0.0);

        // Queue the mode observation after installing its geometry and scroll request.
        state.pending_events.push(NavigatorEvent::ViewModeChanged(mode));
    }

    /// Stores the caller's host and its current location as the initial observation.
    ///
    /// Does not force an initial `items_at` query. Update observes later location changes
    /// even when navigation actions are disabled; that flag gates input-driven host calls.
    pub fn with_navigation(self, host: Rc<RefCell<NavigationHost>>) -> Self {
        let current = host.borrow().current();
        self.state.borrow_mut().navigation = Some(NavigatorNavigation {
            host,
            observed_location: current,
        });
        self
    }

    /// Copies the complete supplied ordered-selection value, including session/transaction data.
    ///
    /// Later mutations of the caller's value are independent. The container/body still
    /// share their own internal local state; this is not a live selection binding.
    pub fn with_selection(self, selection: &OrderedSelectionState<RowId>) -> Self {
        self.state.borrow_mut().selection = selection.clone();
        self
    }

    /// Returns a fresh [`NavigatorBody`] identity sharing this container's state and source.
    ///
    /// Does not mount or wire a scroll owner; ordinary composition supplies the existing
    /// container → ScrollArea → body relationship.
    pub fn create_body(&self) -> NavigatorBody<S> {
        NavigatorBody::new(self.state.clone(), self.source.clone())
    }

    /// Takes and clears the whole current local event vector for explicit consumer polling.
    ///
    /// Reading events schedules no work and dispatches no domain or navigation command.
    pub fn take_events(&self) -> Vec<NavigatorEvent> {
        std::mem::take(&mut self.state.borrow_mut().pending_events)
    }
}

// Applies focus/selection movement and queues reveal only when the target is off-screen.
// A separate function keeps the reducer work inside one explicit shared-state borrow.
fn navigate_to_index(state: &mut NavigatorState, new_index: usize, extend: bool) {
    let count = state.row_ids.len();
    let cols = state.columns.max(1);

    if new_index >= count {
        return;
    }

    // Auto-reveal: if target item is not fully visible, scroll to show it.
    let cfg = &state.config;
    let item_row = new_index / cols;
    let row_stride = cfg.item_height + cfg.gap_y;
    let item_top = item_row as f32 * row_stride;
    let item_bottom = item_top + cfg.item_height;
    let reveal_margin = cfg.gap_y;
    let scroll_y = state.scroll_target.unwrap_or(state.scroll_y);
    let viewport_h = state.viewport_height;

    if item_bottom > scroll_y + viewport_h {
        let target = (item_bottom + reveal_margin - viewport_h).max(0.0);
        state.pending_scroll_to = Some(target);
        state.scroll_target = Some(target);
    } else if item_top < scroll_y {
        let target = (item_top - reveal_margin).max(0.0);
        state.pending_scroll_to = Some(target);
        state.scroll_target = Some(target);
    }

    // The reducer sees a stable full-order snapshot; emit only its reported selection change.
    let row_id = state.row_ids[new_index];
    let row_ids_snapshot = state.row_ids.clone();
    let oracle = RowIdOracle { row_ids: &row_ids_snapshot };

    let action = if extend {
        OrderedSelectionAction::ExtendTo { key: row_id }
    } else {
        OrderedSelectionAction::Select { key: row_id }
    };

    let result = reduce_ordered_selection(&mut state.selection, action, &oracle);

    if result.selection_changed {
        state.pending_events.push(NavigatorEvent::SelectionChanged);
    }
}

impl<S: NavigatorDataSource + 'static> WidgetDowncast for Navigator<S> {
    /// Borrows the concrete container for checked immutable widget downcasting.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Borrows the concrete container for checked mutable widget downcasting.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl<S: NavigatorDataSource + 'static> Widget for Navigator<S> {
    /// Caches the supplied maximum width/height and computes at least one grid column.
    ///
    /// Refreshes complete source IDs unless dragging, then lays out only the first child
    /// at the full viewport bounds. Returns the maximum-sized allocation. Configuration
    /// and finite usable constraints remain caller obligations; ScrollArea owns scrolling.
    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let w = constraints.max_width;
        let h = constraints.max_height;

        self.last_body_h = h;

        {
            let mut state = self.state.borrow_mut();
            state.available_width = w;
            state.viewport_height = h;

            // SPEC-HAL-310 INV-310-6 (draft) keeps grid geometry with Navigator.
            // Columns use raw configured width/stride and never fall below one.
            let cfg = &state.config;
            // SPEC-HAL-310 INV-310-3 (draft) derives the grid column count from available width.
            let cols = if cfg.item_width > 0.0 {
                ((w + cfg.gap_x) / (cfg.item_width + cfg.gap_x)).floor().max(1.0) as usize
            } else {
                1 // Full-width mode (Content, Details, List)
            };
            state.columns = cols;

            // Refresh full source order except while retained drag geometry is in use.
            if state.drag.is_none() {
                let source = self.source.borrow();
                state.row_ids = source.row_ids().to_vec();
            }
        }

        // The existing first-child ScrollArea receives the entire viewport.
        if !children.is_empty() {
            _cx.layout_child(children[0], Constraints::new(w, w, h, h));
            _cx.set_child_rect(children[0], RectF::new(0.0, 0.0, w, h));
        }

        LayoutResult::fit(Size::new(w, h))
    }

    /// Fills the container's content surface; item visuals remain owned by [`ItemPainter`].
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene.push_rect(rect, cx.theme.colors.surfaces.content, LAYER_CONTENT, None);
    }

    /// Observes bound-host location changes, drains source invalidation and advances existing drag state.
    ///
    /// A different observed location queries `items_at`, clears selected keys/focus/anchor
    /// and queues scroll zero even when navigation actions are disabled. Invalidation
    /// replaces IDs from full `row_ids`; ordinary Layout does likewise. Existing dt-based
    /// shift/edge-scroll calculations remain local; this callback creates no reactive binding.
    fn update(&mut self, dt: f32, _cx: &mut UpdateContext) {
        // Observe the explicitly bound host even when input-driven navigation is disabled.
        {
            let mut state = self.state.borrow_mut();
            let location_changed = if let Some(ref mut nav) = state.navigation {
                let host = nav.host.borrow();
                if host.current() != nav.observed_location {
                    nav.observed_location = host.current();
                    true
                } else {
                    false
                }
            } else {
                false
            };

            if location_changed {
                let location = state.navigation.as_ref().unwrap().observed_location;
                let source = self.source.borrow();
                state.row_ids = source.items_at(location);

                // Location changes clear these local selection fields, without replacing the whole reducer state.
                state.selection.selected_keys.clear();
                state.selection.focus_key = None;
                state.selection.anchor_key = None;

                // Queue a zero-scroll request for the changed observed location.
                state.pending_scroll_to = Some(0.0);
            }
        }

        // Drain invalidation events from DataSource
        let events = self.source.borrow_mut().drain_invalidation_events();
        if !events.is_empty() {
            let source = self.source.borrow();
            let mut state = self.state.borrow_mut();
            state.row_ids = source.row_ids().to_vec();
        }

        // Advance retained shift/edge-scroll state; ordinary input does not arm a new reorder.
        let mut state = self.state.borrow_mut();
        if let Some(ref drag) = state.drag {
            let insert = drag.insert_index;
            let group_size = drag.dragged_items.len();
            let source_indices = drag.source_indices.clone();
            let py = drag.pointer.1;

            let alpha = 1.0 - (-12.0 * dt).exp();
            let len = state.shift_offsets.len();
            for i in 0..len {
                let target = if source_indices.contains(&i) {
                    0.0
                } else if i >= insert {
                    group_size as f32
                } else {
                    0.0
                };
                state.shift_offsets[i] += (target - state.shift_offsets[i]) * alpha;
            }

            // Auto-scroll near edges during drag
            let margin = 40.0;
            let speed = 200.0;
            let viewport_h = self.last_body_h;
            let scroll_y = state.scroll_y;
            let drag_scroll = if py < margin && py > 0.0 {
                let intensity = 1.0 - py / margin;
                let delta = -speed * intensity * dt;
                Some((scroll_y + delta).max(0.0))
            } else if py > viewport_h - margin && viewport_h > 0.0 {
                let intensity = 1.0 - (viewport_h - py) / margin;
                let delta = speed * intensity * dt;
                Some(scroll_y + delta)
            } else {
                None
            };

            drop(state);

            if let Some(y) = drag_scroll {
                self.state.borrow_mut().pending_scroll_to = Some(y);
            }
        }
    }

    /// Records container focus and initializes missing row focus/anchor from the first cached ID.
    ///
    /// Does not select that row or acquire framework focus itself.
    fn on_focus(&mut self, _cx: &mut EventContext) {
        let mut state = self.state.borrow_mut();
        state.focused = true;

        // Seed missing row focus/anchor without selecting the first cached item.
        if state.selection.focus_key.is_none() && !state.row_ids.is_empty() {
            let first = state.row_ids[0];
            state.selection.focus_key = Some(first);
            state.selection.anchor_key = Some(first);
        }
    }

    /// Clears only the container's focused flag; it does not clear the selection.
    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.state.borrow_mut().focused = false;
    }

    /// Handles only Target-phase input using the current cached row order.
    ///
    /// Key Down Escape first cancels a present drag, then clears nonempty selection while
    /// keeping row focus, then may apply structural Up to a bound host. Other controls
    /// require selection enabled and nonempty IDs: Enter activates/navigates, Space toggles,
    /// and arrows/Home/End/Page use bounded reducer movement with Shift extension.
    /// Text handles Ctrl/Meta+A, i/I without Ctrl/Meta/Alt, and h/j/k/l movement.
    ///
    /// Mapped navigation calls the supplied host directly; fallback activation and local
    /// selection changes queue observations. Stored activation/range declarations are not
    /// consulted. Framework routing retains focus/capture and event-delivery authority.
    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Key(ke) if ke.is_down => {
                // Escape precedes the ordinary selection-mode and empty-row gates.
                if ke.key_code == KeyCode::Escape {
                    let mut state = self.state.borrow_mut();
                    // Retire an existing drag before selection clearing or structural navigation.
                    if state.drag.is_some() {
                        state.drag = None;
                        state.drag_arm = None;
                        state.shift_offsets.clear();
                        drop(state);
                        _cx.release_pointer();
                        return true;
                    }

                    // Clear selection if non-empty (keep focus_key for arrow continuity)
                    if !state.selection.selected_keys.is_empty() {
                        state.selection.selected_keys.clear();
                        state.pending_events.push(NavigatorEvent::SelectionChanged);
                        return true;
                    }

                    // Navigate back if selection already empty and nav enabled
                    if state.policy.navigation_enabled {
                        if let Some(ref nav) = state.navigation {
                            let host_rc = nav.host.clone();
                            let path_len = host_rc.borrow().path().len();
                            if path_len > 1 {
                                drop(state);
                                host_rc.borrow_mut().apply(NavigationIntent::NavigateUp);
                                return true;
                            }
                        }
                    }

                    // Nothing to do — let framework handle Escape (e.g. clear focus).
                    return false;
                }

                let mut state = self.state.borrow_mut();

                // Ordinary control handling requires an enabled selection policy.
                if state.policy.selection_mode == SelectionMode::None {
                    return false;
                }

                let cols = state.columns.max(1);
                let count = state.row_ids.len();

                // Without cached rows there is no control-navigation target.
                if count == 0 {
                    return false;
                }

                let current = state.selection.focus_key.and_then(|k| state.row_ids.iter().position(|r| *r == k)).unwrap_or(0);

                let page_rows = {
                    let cfg = &state.config;
                    let row_stride = cfg.item_height + cfg.gap_y;
                    (self.last_body_h / row_stride).floor().max(1.0) as usize
                };

                // Early-return actions (control keys only — Event::Key path)
                match ke.key_code {
                    KeyCode::Enter => {
                        if current < count {
                            let row_id = state.row_ids[current];

                            // Check if item is navigable and navigation enabled
                            if state.policy.navigation_enabled {
                                if let Some(ref nav) = state.navigation {
                                    let host_rc = nav.host.clone();
                                    let source = self.source.borrow();
                                    if let Some(node_id) = source.navigation_node(row_id) {
                                        drop(source);
                                        drop(state);

                                        host_rc.borrow_mut().apply(NavigationIntent::NavigateTo(node_id.into()));

                                        // Queue the requested-node observation after the host call, without deciding its outcome.
                                        let mut state = self.state.borrow_mut();
                                        state.pending_events.push(NavigatorEvent::Navigated(node_id));
                                        return true;
                                    }
                                }
                            }

                            // Non-navigable or navigation disabled: activate
                            state.pending_events.push(NavigatorEvent::ItemActivated(row_id));
                        }

                        return true;
                    }
                    KeyCode::Space => {
                        let row_ids_snapshot = state.row_ids.clone();
                        let oracle = RowIdOracle { row_ids: &row_ids_snapshot };
                        let result = reduce_ordered_selection(&mut state.selection, OrderedSelectionAction::ToggleFocused, &oracle);

                        if result.selection_changed {
                            state.pending_events.push(NavigatorEvent::SelectionChanged);
                        }
                        return true;
                    }
                    _ => {}
                }

                // Arrow/Home/End/Page navigation (control keys — Event::Key path)
                let new_index = match ke.key_code {
                    KeyCode::Left => current.saturating_sub(1),
                    KeyCode::Right => (current + 1).min(count.saturating_sub(1)),
                    KeyCode::Up => current.saturating_sub(cols),
                    KeyCode::Down => (current + cols).min(count.saturating_sub(1)),
                    KeyCode::Home => 0,
                    KeyCode::End => count.saturating_sub(1),
                    KeyCode::PageUp => current.saturating_sub(cols * page_rows),
                    KeyCode::PageDown => (current + cols * page_rows).min(count.saturating_sub(1)),
                    _ => return false,
                };
                let new_index = new_index.min(count.saturating_sub(1));

                if new_index != current {
                    navigate_to_index(&mut state, new_index, ke.modifiers.shift);
                }

                true
            }

            // Text shortcuts consume the delivered text payload directly;
            // this branch does not reconstruct or suppress paired Key delivery.
            Event::Text(te) => {
                let mut state = self.state.borrow_mut();

                // Ordinary text shortcuts require an enabled selection policy.
                if state.policy.selection_mode == SelectionMode::None {
                    return false;
                }

                let cols = state.columns.max(1);
                let count = state.row_ids.len();

                // Without cached rows there is no text-navigation target.
                if count == 0 {
                    return false;
                }

                let shortcut_mod = te.modifiers.ctrl || te.modifiers.meta;

                // Ctrl+A / Cmd+A: select all
                if shortcut_mod && (te.text == "a" || te.text == "A") {
                    if state.policy.selection_mode == SelectionMode::Multi {
                        let row_ids_snapshot = state.row_ids.clone();
                        let oracle = RowIdOracle { row_ids: &row_ids_snapshot };
                        reduce_ordered_selection(&mut state.selection, OrderedSelectionAction::SelectAll, &oracle);
                        state.pending_events.push(NavigatorEvent::SelectionChanged);
                    }
                    return true;
                }

                // Don't handle character keys when modifiers are held
                if shortcut_mod || te.modifiers.alt {
                    return false;
                }

                // `i` = interact: activate focused item (same as Enter)
                if te.text == "i" || te.text == "I" {
                    let current = state.selection.focus_key.and_then(|k| state.row_ids.iter().position(|r| *r == k)).unwrap_or(0);
                    let count = state.row_ids.len();
                    if current < count {
                        let row_id = state.row_ids[current];

                        if state.policy.navigation_enabled {
                            if let Some(ref nav) = state.navigation {
                                let host_rc = nav.host.clone();
                                let source = self.source.borrow();
                                if let Some(node_id) = source.navigation_node(row_id) {
                                    drop(source);
                                    drop(state);

                                    host_rc.borrow_mut().apply(NavigationIntent::NavigateTo(node_id.into()));

                                    // Queue the requested-node observation after the host call, without deciding its outcome.
                                    let mut state = self.state.borrow_mut();
                                    state.pending_events.push(NavigatorEvent::Navigated(node_id));
                                    return true;
                                }
                            }
                        }

                        state.pending_events.push(NavigatorEvent::ItemActivated(row_id));
                    }

                    return true;
                }

                let current = state.selection.focus_key.and_then(|k| state.row_ids.iter().position(|r| *r == k)).unwrap_or(0);

                // hjkl vim navigation
                let new_index = match te.text.as_str() {
                    "h" | "H" => current.saturating_sub(1),
                    "l" | "L" => (current + 1).min(count.saturating_sub(1)),
                    "k" | "K" => current.saturating_sub(cols),
                    "j" | "J" => (current + cols).min(count.saturating_sub(1)),
                    _ => return false,
                };
                let new_index = new_index.min(count.saturating_sub(1));

                if new_index != current {
                    navigate_to_index(&mut state, new_index, te.modifiers.shift);
                }

                true
            }

            _ => false,
        }
    }

    /// Offers container hit testing; does not assign framework focus or capture.
    fn hit_testable(&self) -> bool {
        true
    }

    /// Requests animation while a drag exists or any shift offset exceeds 0.01 in magnitude.
    fn needs_animation(&self) -> bool {
        let state = self.state.borrow();
        state.drag.is_some() || state.shift_offsets.iter().any(|s| s.abs() > 0.01)
    }

    /// Declares scroll interest for the existing framework routing owner.
    fn wants_scroll(&self) -> bool {
        true
    }

    /// Offers container focus eligibility independently of the selection policy.
    fn focusable(&self) -> bool {
        true
    }

    /// Returns the container's stable internal widget identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Returns `Navigator` for widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "Navigator"
    }
}
