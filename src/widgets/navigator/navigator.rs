//! Configuration, interaction policy, observations and the retained [`Navigator`] container.
//!
//! HAL310 §22 uses a projected location, a dedicated intent sink and one shared source
//! binding. Provider order is consumed through bounded revisioned windows in every mode.
//! Mode presets keep the current grid presentation.

use crate::{
    core::{
        event::{Event, EventPhase, KeyCode},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        ordered_selection::{OrderedSelectionAction, OrderedSelectionState, SelectionInteractionModel, SelectionMode, reduce_ordered_selection},
        paint::LAYER_CONTENT,
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::navigation_host::NavigationIntent,
    utils::id::WidgetInternalId,
    widgets::tabular_view::{
        data_adapter::{DataInvalidationEvent, Extent, OrderRevision},
        intent_policy::{ActivationMode, RangePolicy},
        row::RowId,
    },
};

use super::{
    body::NavigatorBody,
    data_source::NavigatorDataSource,
    item_painter::ItemPainter,
    navigation::{NavigatorLocationProjection, NavigatorNavigation},
    source::SourceBinding,
};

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

    /// Enables semantic intent emission for navigable activation and empty-selection Escape.
    /// Content projection installation is independent of this input policy.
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
    /// A caller-supplied source/painter and optional projection still define the actual content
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

/// Observations from item interaction and mode changes, drained by the consumer.
///
/// Navigation commands use only the binding's dedicated NavigatorNavigationSink.
#[derive(Debug, Clone)]
pub enum NavigatorEvent {
    /// A primary Down selected or toggled an item.
    ItemClicked(RowId),

    /// A second primary Down qualified for the same current item.
    ItemDoubleClicked(RowId),

    /// The focused item was activated. This is not a navigation result.
    ItemActivated(RowId),

    /// The selected identity set changed.
    SelectionChanged,

    /// A different allowed mode was installed.
    ViewModeChanged(NavigatorViewMode),
}

pub(crate) struct NavigatorState {
    pub config:              NavigatorConfig,
    pub policy:              NavigatorPolicy,
    pub view_mode:           NavigatorViewMode,
    pub source:              SourceBinding,
    pub columns:             usize,
    pub available_width:     f32,
    pub viewport_height:     f32,
    pub scroll_y:            f64,
    pub painter:             Rc<dyn ItemPainter>,
    pub selection:           OrderedSelectionState<RowId>,
    pub pending_events:      Vec<NavigatorEvent>,
    pub focused:             bool,
    pub hovered:             Option<RowId>,
    pub last_click:          Option<(RowId, OrderRevision, web_time::Instant)>,
    pub pending_scroll_to:   Option<f64>,
    pub scroll_target:       Option<f64>,
    pub navigation:          Option<NavigatorNavigation>,
    pub paint_changed:       bool,
    pub layout_changed:      bool,
    pub body_layout_changed: bool,
}

impl NavigatorState {
    fn retire_content(&mut self) {
        let mut selection = OrderedSelectionState::new(self.selection.selection_mode);
        selection.set_interaction_model(self.selection.interaction_model);
        selection.disabled = self.selection.disabled;
        if self.selection.is_interaction_model_locked() {
            selection.lock_interaction_model();
        }

        self.selection = selection;
        self.pending_events.clear();
        self.hovered = None;
        self.last_click = None;
        self.scroll_y = 0.0;
        self.scroll_target = None;
        self.pending_scroll_to = Some(0.0);
    }

    pub fn select(&mut self, row: RowId, toggle: bool, extend: bool) -> bool {
        let Some(oracle) = self.source.selection_oracle(&self.selection, row, extend && !toggle) else {
            return false;
        };
        let action = if toggle {
            OrderedSelectionAction::Toggle { key: row }
        } else if extend {
            OrderedSelectionAction::ExtendTo { key: row }
        } else {
            OrderedSelectionAction::Select { key: row }
        };
        // The prepared range already resolved the reducer's no-anchor fallback.
        if let Some(anchor) = oracle.fallback_anchor {
            self.selection.anchor_key = Some(anchor);
        }
        let result = reduce_ordered_selection(&mut self.selection, action, &oracle);
        if oracle.fallback_anchor.is_some() {
            self.selection.anchor_key = None;
        }

        if result.selection_changed {
            self.pending_events.push(NavigatorEvent::SelectionChanged);
        }
        self.paint_changed |= result.selection_changed || result.focus_changed;

        true
    }

    pub fn activate(&mut self, row: RowId, observation: NavigatorEvent) -> bool {
        if self.source.locate(row).is_none() {
            return false;
        }

        let destination = if self.policy.navigation_enabled && self.navigation.is_some() {
            self.source.entry(row)
        } else {
            None
        };
        if !self.source.current() {
            return false;
        }

        if let (Some(binding), Some(entry)) = (&self.navigation, destination) {
            binding.sink.borrow_mut().push_back(NavigationIntent::NavigateTo(entry));
        }
        self.pending_events.push(observation);

        true
    }

    fn move_to(&mut self, ordinal: usize, extend: bool) -> bool {
        let Some(row) = self.source.row_at(ordinal) else {
            return false;
        };
        if !self.select(row, false, extend) {
            return false;
        }

        self.layout_changed |= self.source.confirm_ordinal(ordinal);

        // All provider testimony is complete before either the reducer or reveal changes.
        let height = f64::from(self.item_height());
        let top = (ordinal / self.columns.max(1)) as f64 * self.row_stride();
        let bottom = top + height;
        let scroll = self.scroll_target.unwrap_or(self.scroll_y);
        let viewport_height = f64::from(self.viewport_height);
        let gap = f64::from(self.config.gap_y);
        let target = if bottom > scroll + viewport_height {
            Some((bottom + gap - viewport_height).max(0.0))
        } else if top < scroll {
            Some((top - gap).max(0.0))
        } else {
            None
        };
        if let Some(target) = target {
            self.pending_scroll_to = Some(target);
            self.scroll_target = Some(target);
        }

        true
    }

    pub fn item_height(&self) -> f32 {
        if self.config.item_height > 0.0 { self.config.item_height } else { 24.0 }
    }

    pub fn row_stride(&self) -> f64 {
        (f64::from(self.item_height()) + f64::from(self.config.gap_y)).max(1.0)
    }

    pub fn clear_selected_keys(&mut self) {
        // Clearing working keys does not end a range or selection transaction.
        if !self.selection.selected_keys.is_empty() {
            self.selection.selected_keys.clear();
            self.pending_events.push(NavigatorEvent::SelectionChanged);
            self.paint_changed = true;
        }
    }
}

/// Retained item browser with one identity-based selection and a shared source binding.
///
/// Compose its body under an ordinary ScrollArea with content-owned vertical
/// translation. Every mode consumes bounded provider order windows, while
/// ItemPainter retains all item visual ownership.
/// Optional navigation receives committed testimony and emits intents under HAL310 §22.
pub struct Navigator<S: NavigatorDataSource> {
    id:               WidgetInternalId,
    pub(crate) state: Rc<RefCell<NavigatorState>>,
    marker:           std::marker::PhantomData<S>,
}

impl<S: NavigatorDataSource + 'static> Navigator<S> {
    /// Starts a flat browser over the supplied source without copying its row universe.
    pub fn new(source: S, painter: Rc<dyn ItemPainter>) -> Self {
        let policy = NavigatorPolicy::default();
        let source = SourceBinding::new(Rc::new(RefCell::new(source)));

        Self {
            id:     WidgetInternalId::new(),
            state:  Rc::new(RefCell::new(NavigatorState {
                config: NavigatorConfig::default(),
                policy: policy.clone(),
                view_mode: policy.default_mode,
                source,
                columns: 1,
                available_width: 0.0,
                viewport_height: 0.0,
                scroll_y: 0.0,
                painter,
                selection: OrderedSelectionState::new(policy.selection_mode),
                pending_events: Vec::new(),
                focused: false,
                hovered: None,
                last_click: None,
                pending_scroll_to: None,
                scroll_target: None,
                navigation: None,
                paint_changed: false,
                layout_changed: false,
                body_layout_changed: true,
            })),
            marker: std::marker::PhantomData,
        }
    }

    /// Supplies logical item geometry before mounting.
    pub fn with_config(self, config: NavigatorConfig) -> Self {
        self.state.borrow_mut().config = config;
        self
    }

    /// Installs the existing selection, navigation and allowed-mode policies.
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

    /// Changes to a different allowed mode, preserving selection and source identity.
    ///
    /// The next Update invalidates the existing body layout and paint. Every current
    /// mode retains the grid realization. Scroll and item-local pointer state reset.
    pub fn set_view_mode(&self, mode: NavigatorViewMode) {
        let mut state = self.state.borrow_mut();
        if !state.policy.allowed_modes.contains(&mode) || state.view_mode == mode {
            return;
        }

        state.view_mode = mode;
        state.config = NavigatorConfig::for_mode(mode);
        state.scroll_y = 0.0;
        state.pending_scroll_to = Some(0.0);
        state.scroll_target = None;
        state.hovered = None;
        state.last_click = None;
        state.source.invalidate();
        state.layout_changed = true;
        state.pending_events.push(NavigatorEvent::ViewModeChanged(mode));
    }

    /// Binds caller-projected navigation and a dedicated sink, forcing initial hydration.
    pub fn with_navigation(self, binding: NavigatorNavigation) -> Self {
        self.replace_navigation_binding(binding);
        self
    }

    /// Updates testimony within the current context after a final host commit.
    ///
    /// A changed complete current entry or source closes the shared content gate
    /// synchronously. Update installs the new source and invalidates the body before
    /// the next scene. Equal current/source testimony preserves selection. For a new
    /// context use replace_navigation_binding, which also retires the old sink.
    pub fn set_navigation_projection(&self, projection: NavigatorLocationProjection) {
        let mut state = self.state.borrow_mut();
        let Some(binding) = &state.navigation else {
            return;
        };
        let changed = binding.projection.navigation.current != projection.navigation.current || !Rc::ptr_eq(&binding.projection.source, &projection.source);
        if changed {
            state.source.open = false;
        }
        let binding = state.navigation.as_mut().expect("binding retained under the same borrow");
        binding.projection = projection;
        binding.pending |= changed;
        state.layout_changed |= changed;
    }

    /// Replaces the entire context binding and discards undrained old intents.
    ///
    /// Always closes the gate and hydrates once in Update, including equal values.
    pub fn replace_navigation_binding(&self, mut binding: NavigatorNavigation) {
        let mut state = self.state.borrow_mut();
        if let Some(old) = &state.navigation {
            old.sink.borrow_mut().clear();
        }
        state.source.open = false;
        binding.pending = true;
        state.navigation = Some(binding);
        state.layout_changed = true;
    }

    /// Retires navigation and pending intents, resuming the last installed source flat.
    ///
    /// A pending source is discarded without being installed. Existing row state from
    /// the last completed installation survives, and the next Update dirties its output.
    pub fn clear_navigation_binding(&self) {
        let mut state = self.state.borrow_mut();
        if let Some(old) = state.navigation.take() {
            old.sink.borrow_mut().clear();
            state.source.open = true;
            state.layout_changed = true;
        }
    }

    /// Copies the supplied selection value, including its transaction and range state.
    pub fn with_selection(self, selection: &OrderedSelectionState<RowId>) -> Self {
        self.state.borrow_mut().selection = selection.clone();
        self
    }

    /// Creates a body sharing this browser's exact source, gate and selection.
    /// Its ScrollArea must declare `with_content_owned_vertical_translation()`.
    pub fn create_body(&self) -> NavigatorBody<S> {
        NavigatorBody::new(self.state.clone())
    }

    /// Drains observations, without executing or duplicating navigation commands.
    pub fn take_events(&self) -> Vec<NavigatorEvent> {
        std::mem::take(&mut self.state.borrow_mut().pending_events)
    }
}

impl<S: NavigatorDataSource + 'static> WidgetDowncast for Navigator<S> {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl<S: NavigatorDataSource> Drop for Navigator<S> {
    fn drop(&mut self) {
        let mut state = self.state.borrow_mut();
        if let Some(binding) = state.navigation.take() {
            binding.sink.borrow_mut().clear();
        }
        state.source.open = false;
    }
}

impl<S: NavigatorDataSource + 'static> Widget for Navigator<S> {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let w = constraints.max_width;
        let h = constraints.max_height;
        {
            let mut state = self.state.borrow_mut();
            state.available_width = w;
            state.viewport_height = h;
            let cfg = &state.config;
            state.columns = if cfg.item_width > 0.0 {
                ((w + cfg.gap_x) / (cfg.item_width + cfg.gap_x)).floor().max(1.0) as usize
            } else {
                1
            };
        }

        if let Some(child) = children.first() {
            cx.layout_child(*child, Constraints::tight(Size::new(w, h)));
            cx.set_child_rect(*child, RectF::new(0.0, 0.0, w, h));
        }

        LayoutResult::fit(Size::new(w, h))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene.push_rect(rect, cx.theme.colors.surfaces.content, LAYER_CONTENT, None);
    }

    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        let mut state = self.state.borrow_mut();
        let install = state.navigation.as_mut().and_then(|binding| {
            if binding.pending {
                binding.pending = false;
                Some(binding.projection.source.clone())
            } else {
                None
            }
        });
        if let Some(source) = install {
            state.source.install(source);
            state.retire_content();
            state.source.open = true;
            state.layout_changed = true;
        }

        let changed_order = state.source.refresh();
        let events = state.source.poll();
        if changed_order || !events.is_empty() {
            // Absence from the current order is not semantic death.
            let removed = events
                .iter()
                .filter_map(|event| match event {
                    DataInvalidationEvent::RowsRemoved { rows } => Some(rows),
                    _ => None,
                })
                .flatten()
                .copied()
                .collect();
            state.selection.retire_confirmed(&removed);
            state.hovered = None;
            state.last_click = None;
            state.layout_changed = true;
        }

        if std::mem::take(&mut state.layout_changed) {
            state.body_layout_changed = true;
            cx.invalidate_layout();
            cx.invalidate_paint_subtree();
            state.paint_changed = false;
        } else if std::mem::take(&mut state.paint_changed) {
            cx.invalidate_paint_subtree();
        }
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        let mut state = self.state.borrow_mut();
        state.focused = true;
        state.paint_changed = true;
        if state.selection.focus_key.is_none() {
            if let Some(row) = state.source.row_at(0) {
                if let Some(oracle) = state.source.selection_oracle(&state.selection, row, false) {
                    reduce_ordered_selection(&mut state.selection, OrderedSelectionAction::FocusTo { key: row }, &oracle);
                }
            }
        }
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        let mut state = self.state.borrow_mut();
        state.focused = false;
        state.paint_changed = true;
    }

    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        if matches!(event, Event::Key(key) if key.is_down && key.key_code == KeyCode::Up
            && key.modifiers.alt && !key.modifiers.ctrl && !key.modifiers.meta && !key.modifiers.shift)
        {
            return false;
        }

        let mut state = self.state.borrow_mut();

        if !state.source.current() {
            return false;
        }

        if matches!(event, Event::Key(key) if key.is_down && key.key_code == KeyCode::Escape) {
            if !state.selection.is_selection_empty() {
                state.clear_selected_keys();
                return true;
            }

            if state.policy.navigation_enabled {
                if let Some(binding) = &state.navigation {
                    if binding.projection.navigation.can_navigate_up {
                        binding.sink.borrow_mut().push_back(NavigationIntent::NavigateUp);
                        return true;
                    }
                }
            }
            return false;
        }

        if state.policy.selection_mode == SelectionMode::None {
            return false;
        }

        let (key, shift) = match event {
            Event::Key(key) if key.is_down => (key.key_code, key.modifiers.shift),
            Event::Text(text) => {
                let shortcut = text.modifiers.ctrl || text.modifiers.meta;
                if shortcut && matches!(text.text.as_str(), "a" | "A") {
                    if state.policy.selection_mode != SelectionMode::Multi {
                        return false;
                    }
                    let Some(oracle) = state.source.select_all_oracle() else {
                        return false;
                    };
                    let result = reduce_ordered_selection(&mut state.selection, OrderedSelectionAction::SelectAll, &oracle);
                    if result.selection_changed {
                        state.pending_events.push(NavigatorEvent::SelectionChanged);
                        state.paint_changed = true;
                    }
                    return true;
                }

                if shortcut || text.modifiers.alt {
                    return false;
                }
                let key = match text.text.as_str() {
                    "i" | "I" => KeyCode::Enter,
                    "h" | "H" => KeyCode::Left,
                    "j" | "J" => KeyCode::Down,
                    "k" | "K" => KeyCode::Up,
                    "l" | "L" => KeyCode::Right,
                    _ => return false,
                };
                (key, text.modifiers.shift)
            }
            _ => return false,
        };

        if key == KeyCode::Space {
            let Some(row) = state.selection.focus_key else {
                return true;
            };
            return state.select(row, true, false);
        }

        let current = match state.selection.focus_key {
            Some(row) => match state.source.locate(row) {
                Some(ordinal) => ordinal,
                None => return false,
            },
            None => 0,
        };
        if key == KeyCode::Enter {
            let Some(row) = state.source.row_at(current) else {
                return false;
            };
            return state.activate(row, NavigatorEvent::ItemActivated(row));
        }

        let columns = state.columns.max(1);
        let page = ((f64::from(state.viewport_height) / state.row_stride()).floor().max(1.0) as usize).saturating_mul(columns);
        let target = match key {
            KeyCode::Left => current.saturating_sub(1),
            KeyCode::Right => current.saturating_add(1),
            KeyCode::Up => current.saturating_sub(columns),
            KeyCode::Down => current.saturating_add(columns),
            KeyCode::Home => 0,
            KeyCode::End => match state.source.extent {
                Extent::Exact(count) if count > 0 => count - 1,
                _ => return false,
            },
            KeyCode::PageUp => current.saturating_sub(page),
            KeyCode::PageDown => current.saturating_add(page),
            _ => return false,
        };
        let target = match state.source.extent {
            Extent::Exact(count) => target.min(count.saturating_sub(1)),
            _ => target,
        };
        if target == current {
            return true;
        }

        state.move_to(target, shift)
    }

    fn hit_testable(&self) -> bool {
        true
    }
    fn wants_scroll(&self) -> bool {
        true
    }
    fn focusable(&self) -> bool {
        true
    }
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn debug_type_name(&self) -> &'static str {
        "Navigator"
    }
}
