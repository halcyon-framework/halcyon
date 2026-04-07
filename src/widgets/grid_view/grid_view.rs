// RFC-HAL-310: GridView — Virtualized Card Grid
//
// INV-310-0: Uses FROZEN DataSource trait.
// INV-310-1: Virtualized — only visible card rows painted.
// INV-310-6: Does NOT use TabularSubstrate.

use crate::core::event::{Event, EventPhase, KeyCode};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::ordered_selection::{
    OrderedIndex, OrderedSelectionAction, OrderedSelectionState, SelectionMode,
    reduce_ordered_selection,
};
use crate::core::paint::{Color, LAYER_CONTENT};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::scroll_area::ScrollArea;
use crate::widgets::tabular_view::data_adapter::DataSource;
use crate::widgets::tabular_view::row::RowId;

use super::body::GridViewBody;
use super::card_painter::CardPainter;

use std::cell::RefCell;
use std::rc::Rc;

// ─── Config ─────────────────────────────────────────────────────────────────

pub struct GridViewConfig {
    pub card_width: f32,
    pub card_height: f32,
    pub gap_x: f32,
    pub gap_y: f32,
    pub alignment: GridAlignment,
    pub card_radius: f32,
    pub card_background: Option<Color>,
    pub card_border: Option<Color>,
    pub card_border_width: f32,
    pub policy: GridViewPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridAlignment {
    Left,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridViewPolicy {
    DisplayOnly,
    SingleSelect,
    MultiSelect,
    Reorderable,
}

impl Default for GridViewConfig {
    fn default() -> Self {
        Self {
            card_width: 200.0,
            card_height: 140.0,
            gap_x: 12.0,
            gap_y: 12.0,
            alignment: GridAlignment::Left,
            card_radius: 4.0,
            card_background: None,
            card_border: None,
            card_border_width: 1.0,
            policy: GridViewPolicy::SingleSelect,
        }
    }
}

// ─── Events ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum GridViewEvent {
    ItemClicked(RowId),
    ItemDoubleClicked(RowId),
    ItemActivated(RowId),
    SelectionChanged,
    ItemReordered {
        item: RowId,
        insert_before: Option<RowId>,
    },
    ItemsReordered {
        items: Vec<RowId>,
        insert_before: Option<RowId>,
    },
}

// ─── OrderedIndex oracle for row_ids ────────────────────────────────────────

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

// ─── Drag State (Phase 5/6) ─────────────────────────────────────────────────

pub(crate) struct DragState {
    /// ALL items being dragged (1 for single, N for multi).
    pub dragged_items: Vec<RowId>,
    /// Source indices (sorted ascending).
    pub source_indices: Vec<usize>,
    /// Current pointer position (relative to body).
    pub pointer: (f32, f32),
    /// Computed insertion index.
    pub insert_index: usize,
    /// Pointer offset from card top-left at drag start.
    pub grab_offset: (f32, f32),
}

// ─── State ──────────────────────────────────────────────────────────────────

pub(crate) struct GridViewState {
    pub config: GridViewConfig,
    /// Cached row IDs from DataSource.
    pub row_ids: Vec<RowId>,
    /// Computed column count for current width.
    pub columns: usize,
    /// Current hovered item index. None = no hover.
    pub hovered_index: Option<usize>,
    /// Available width (set during layout).
    pub available_width: f32,
    /// Viewport height (set during layout).
    pub viewport_height: f32,
    /// Current scroll Y position (read from ScrollArea in layout).
    pub scroll_y: f32,
    /// Shared painter delegate.
    pub painter: Rc<dyn CardPainter>,
    /// Selection state (RFC-HAL-310 §7).
    pub selection: OrderedSelectionState<RowId>,
    /// Pending events for consumer polling.
    pub pending_events: Vec<GridViewEvent>,
    /// Whether the container has keyboard focus (Phase 3).
    pub focused: bool,
    /// Last click for double-click detection (Phase 4).
    pub last_click: Option<(usize, std::time::Instant)>,
    /// Active drag state (Phase 5/6).
    pub drag: Option<DragState>,
    /// Armed drag: index + down position (not yet past threshold).
    pub drag_arm: Option<(usize, (f32, f32))>,
    /// Per-card animated shift offset.
    pub shift_offsets: Vec<f32>,
}

impl GridViewState {
    fn selection_mode_for_policy(policy: GridViewPolicy) -> SelectionMode {
        match policy {
            GridViewPolicy::DisplayOnly => SelectionMode::None,
            GridViewPolicy::SingleSelect => SelectionMode::Single,
            GridViewPolicy::MultiSelect | GridViewPolicy::Reorderable => SelectionMode::Multi,
        }
    }
}

// ─── GridView ───────────────────────────────────────────────────────────────

pub struct GridView<S: DataSource> {
    id: WidgetInternalId,
    state: Rc<RefCell<GridViewState>>,
    source: Rc<RefCell<S>>,
    scroll_area_id: Option<NodeId>,
    /// Pending scroll-into-view target Y.
    pending_scroll_to: Option<f32>,
    /// Last layout viewport height (for page size computation).
    last_body_h: f32,
}

impl<S: DataSource> GridView<S> {
    pub fn new(source: S, painter: Rc<dyn CardPainter>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            state: Rc::new(RefCell::new(GridViewState {
                config: GridViewConfig::default(),
                row_ids: Vec::new(),
                columns: 1,
                hovered_index: None,
                available_width: 0.0,
                viewport_height: 0.0,
                scroll_y: 0.0,
                painter,
                selection: OrderedSelectionState::new(SelectionMode::Single),
                pending_events: Vec::new(),
                focused: false,
                last_click: None,
                drag: None,
                drag_arm: None,
                shift_offsets: Vec::new(),
            })),
            source: Rc::new(RefCell::new(source)),
            scroll_area_id: None,
            pending_scroll_to: None,
            last_body_h: 0.0,
        }
    }

    pub fn with_config(self, config: GridViewConfig) -> Self {
        let mut state = self.state.borrow_mut();
        let mode = GridViewState::selection_mode_for_policy(config.policy);
        state.selection.selection_mode = mode;
        state.config = config;
        drop(state);
        self
    }

    /// Share selection state with another widget (e.g., ListView).
    pub fn with_selection(self, selection: &OrderedSelectionState<RowId>) -> Self {
        self.state.borrow_mut().selection = selection.clone();
        self
    }

    /// Create the body widget. Shares state and data source with this container via Rc.
    pub fn create_body(&self) -> GridViewBody<S> {
        GridViewBody::new(self.state.clone(), self.source.clone())
    }

    pub fn set_scroll_area(&mut self, id: NodeId) {
        self.scroll_area_id = Some(id);
    }

    /// Take pending events for consumer polling.
    pub fn take_events(&self) -> Vec<GridViewEvent> {
        std::mem::take(&mut self.state.borrow_mut().pending_events)
    }
}

/// Navigate focus to a new index, update selection, ensure-visible scroll.
/// Free function to avoid borrow conflicts with RefCell<GridViewState>.
fn navigate_to_index(
    state: &mut GridViewState,
    pending_scroll_to: &mut Option<f32>,
    new_index: usize,
    extend: bool,
    cx: &mut EventContext,
) {
    let count = state.row_ids.len();
    let cols = state.columns.max(1);
    if new_index >= count {
        return;
    }

    let row_id = state.row_ids[new_index];
    let row_ids_snapshot = state.row_ids.clone();
    let oracle = RowIdOracle {
        row_ids: &row_ids_snapshot,
    };

    let action = if extend {
        OrderedSelectionAction::ExtendTo { key: row_id }
    } else {
        OrderedSelectionAction::Select { key: row_id }
    };

    let result = reduce_ordered_selection(&mut state.selection, action, &oracle);

    if result.selection_changed {
        state.pending_events.push(GridViewEvent::SelectionChanged);
    }

    // Ensure-visible: only scroll if card is outside viewport
    let cfg = &state.config;
    let card_row = new_index / cols;
    let row_stride = cfg.card_height + cfg.gap_y;
    let card_top = card_row as f32 * row_stride;
    let card_bottom = card_top + cfg.card_height;
    let scroll_y = state.scroll_y;
    let viewport_h = state.viewport_height;

    if card_top < scroll_y {
        *pending_scroll_to = Some(card_top);
        cx.invalidate_layout();
    } else if card_bottom > scroll_y + viewport_h {
        *pending_scroll_to = Some(card_bottom - viewport_h);
        cx.invalidate_layout();
    }
}

impl<S: DataSource + 'static> WidgetDowncast for GridView<S> {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl<S: DataSource + 'static> Widget for GridView<S> {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        let w = constraints.max_width;
        let h = constraints.max_height;

        self.last_body_h = h;

        {
            let mut state = self.state.borrow_mut();
            state.available_width = w;
            state.viewport_height = h;

            // Compute column count (INV-310-3)
            let cfg = &state.config;
            let cols = ((w + cfg.gap_x) / (cfg.card_width + cfg.gap_x))
                .floor()
                .max(1.0) as usize;
            state.columns = cols;

            // Refresh row IDs from data source (skip during drag to avoid flicker)
            if state.drag.is_none() {
                let source = self.source.borrow();
                state.row_ids = source.row_ids().to_vec();
            }
        }

        // ScrollArea gets full area
        if !children.is_empty() {
            _cx.layout_child(children[0], Constraints::new(w, w, h, h));
            _cx.set_child_rect(children[0], RectF::new(0.0, 0.0, w, h));
        }

        // Read current scroll position from ScrollArea
        if let Some(sa_id) = self.scroll_area_id {
            if let Some(node) = _cx.tree.node(sa_id) {
                if let Some(sa) = node.widget.as_any().downcast_ref::<ScrollArea>() {
                    self.state.borrow_mut().scroll_y = sa.visual_scroll_y();
                }
            }
        }

        // Apply pending scroll-into-view (same pattern as OrderBook)
        if let Some(target_y) = self.pending_scroll_to.take() {
            if let Some(sa_id) = self.scroll_area_id {
                if let Some(node) = _cx.tree.node_mut(sa_id) {
                    if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                        sa.scroll_to_y(target_y);
                    }
                }
            }
        }

        LayoutResult::fit(Size::new(w, h))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene
            .push_rect(rect, cx.theme.colors.surfaces.content, LAYER_CONTENT, None);
    }

    fn update(&mut self, dt: f32) {
        // Drain invalidation events from DataSource
        let events = self.source.borrow_mut().drain_invalidation_events();
        if !events.is_empty() {
            let source = self.source.borrow();
            let mut state = self.state.borrow_mut();
            state.row_ids = source.row_ids().to_vec();
        }

        // Animate shift offsets during drag (Phase 5/6)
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

            // Auto-scroll near edges
            let margin = 40.0;
            let speed = 200.0;
            let viewport_h = self.last_body_h;
            drop(state);
            if py < margin && py > 0.0 {
                let intensity = 1.0 - py / margin;
                let delta = -speed * intensity * dt;
                self.pending_scroll_to = Some(self.pending_scroll_to.unwrap_or(0.0) + delta);
            } else if py > viewport_h - margin && viewport_h > 0.0 {
                let intensity = 1.0 - (viewport_h - py) / margin;
                let delta = speed * intensity * dt;
                self.pending_scroll_to = Some(self.pending_scroll_to.unwrap_or(0.0) + delta);
            }
        }
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        let mut state = self.state.borrow_mut();
        state.focused = true;
        if state.selection.focus_key.is_none() && !state.row_ids.is_empty() {
            let first = state.row_ids[0];
            state.selection.focus_key = Some(first);
            state.selection.anchor_key = Some(first);
        }
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.state.borrow_mut().focused = false;
    }

    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Key(ke) if ke.is_down => {
                // Escape cancels drag
                if ke.key_code == KeyCode::Escape {
                    let mut state = self.state.borrow_mut();
                    if state.drag.is_some() {
                        state.drag = None;
                        state.drag_arm = None;
                        state.shift_offsets.clear();
                        drop(state);
                        _cx.release_pointer();
                        return true;
                    }
                    return false;
                }

                let mut state = self.state.borrow_mut();
                if matches!(state.config.policy, GridViewPolicy::DisplayOnly) {
                    return false;
                }
                let cols = state.columns.max(1);
                let count = state.row_ids.len();
                if count == 0 {
                    return false;
                }

                let current = state
                    .selection
                    .focus_key
                    .and_then(|k| state.row_ids.iter().position(|r| *r == k))
                    .unwrap_or(0);

                let page_rows = {
                    let cfg = &state.config;
                    let row_stride = cfg.card_height + cfg.gap_y;
                    (self.last_body_h / row_stride).floor().max(1.0) as usize
                };

                // Early-return actions (control keys only — Event::Key path)
                match ke.key_code {
                    KeyCode::Enter => {
                        if current < count {
                            let row_id = state.row_ids[current];
                            state
                                .pending_events
                                .push(GridViewEvent::ItemActivated(row_id));
                        }
                        return true;
                    }
                    KeyCode::Space => {
                        let row_ids_snapshot = state.row_ids.clone();
                        let oracle = RowIdOracle {
                            row_ids: &row_ids_snapshot,
                        };
                        let result = reduce_ordered_selection(
                            &mut state.selection,
                            OrderedSelectionAction::ToggleFocused,
                            &oracle,
                        );
                        if result.selection_changed {
                            state.pending_events.push(GridViewEvent::SelectionChanged);
                        }
                        return true;
                    }
                    _ => {}
                }

                // Arrow/Home/End/Page navigation (control keys — Event::Key path)
                let new_index = match ke.key_code {
                    KeyCode::Left => {
                        if current == 0 {
                            count.saturating_sub(1)
                        } else {
                            current - 1
                        }
                    }
                    KeyCode::Right => {
                        if current >= count.saturating_sub(1) {
                            0
                        } else {
                            current + 1
                        }
                    }
                    KeyCode::Up => current.saturating_sub(cols),
                    KeyCode::Down => (current + cols).min(count.saturating_sub(1)),
                    KeyCode::Home => 0,
                    KeyCode::End => count.saturating_sub(1),
                    KeyCode::PageUp => current.saturating_sub(cols * page_rows),
                    KeyCode::PageDown => (current + cols * page_rows).min(count.saturating_sub(1)),
                    _ => return false,
                };

                navigate_to_index(
                    &mut state,
                    &mut self.pending_scroll_to,
                    new_index,
                    ke.modifiers.shift,
                    _cx,
                );
                true
            }

            // Character keys arrive via Event::Text, not Event::Key.
            // Platform sends letter keys as TextInput, not KeyDown.
            Event::Text(te) => {
                let mut state = self.state.borrow_mut();
                if matches!(state.config.policy, GridViewPolicy::DisplayOnly) {
                    return false;
                }
                let cols = state.columns.max(1);
                let count = state.row_ids.len();
                if count == 0 {
                    return false;
                }

                let shortcut_mod = te.modifiers.ctrl || te.modifiers.meta;

                // Ctrl+A / Cmd+A: select all
                if shortcut_mod && (te.text == "a" || te.text == "A") {
                    if matches!(
                        state.config.policy,
                        GridViewPolicy::MultiSelect | GridViewPolicy::Reorderable
                    ) {
                        let row_ids_snapshot = state.row_ids.clone();
                        let oracle = RowIdOracle {
                            row_ids: &row_ids_snapshot,
                        };
                        reduce_ordered_selection(
                            &mut state.selection,
                            OrderedSelectionAction::SelectAll,
                            &oracle,
                        );
                        state.pending_events.push(GridViewEvent::SelectionChanged);
                    }
                    return true;
                }

                // Don't handle character keys when modifiers are held
                if shortcut_mod || te.modifiers.alt {
                    return false;
                }

                let current = state
                    .selection
                    .focus_key
                    .and_then(|k| state.row_ids.iter().position(|r| *r == k))
                    .unwrap_or(0);

                // hjkl vim navigation
                let new_index = match te.text.as_str() {
                    "h" => {
                        if current == 0 {
                            count.saturating_sub(1)
                        } else {
                            current - 1
                        }
                    }
                    "l" => {
                        if current >= count.saturating_sub(1) {
                            0
                        } else {
                            current + 1
                        }
                    }
                    "k" => current.saturating_sub(cols),
                    "j" => (current + cols).min(count.saturating_sub(1)),
                    _ => return false,
                };

                navigate_to_index(
                    &mut state,
                    &mut self.pending_scroll_to,
                    new_index,
                    te.modifiers.shift,
                    _cx,
                );
                true
            }

            _ => false,
        }
    }

    // Fix 1: hit_testable
    fn hit_testable(&self) -> bool {
        true
    }

    // Fix 3: needs_animation
    fn needs_animation(&self) -> bool {
        let state = self.state.borrow();
        state.drag.is_some() || state.shift_offsets.iter().any(|s| s.abs() > 0.01)
    }

    // Fix 4: wants_scroll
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
        "GridView"
    }
}
