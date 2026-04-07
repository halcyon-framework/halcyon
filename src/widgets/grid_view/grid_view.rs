// RFC-HAL-310: GridView — Virtualized Card Grid
//
// INV-310-0: Uses FROZEN DataSource trait.
// INV-310-1: Virtualized — only visible card rows painted.
// INV-310-6: Does NOT use TabularSubstrate.

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::ordered_selection::{OrderedIndex, OrderedSelectionState, SelectionMode};
use crate::core::paint::{Color, LAYER_CONTENT};
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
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
    Reorderable, // Phase 5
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
    SelectionChanged,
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
    /// Shared painter delegate.
    pub painter: Rc<dyn CardPainter>,
    /// Selection state (RFC-HAL-310 §7).
    pub selection: OrderedSelectionState<RowId>,
    /// Pending events for consumer polling.
    pub pending_events: Vec<GridViewEvent>,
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
                painter,
                selection: OrderedSelectionState::new(SelectionMode::Single),
                pending_events: Vec::new(),
            })),
            source: Rc::new(RefCell::new(source)),
            scroll_area_id: None,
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
    /// Enables List/Grid mode switching with preserved selection.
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

        {
            let mut state = self.state.borrow_mut();
            state.available_width = w;

            // Compute column count (INV-310-3)
            let cfg = &state.config;
            let cols = ((w + cfg.gap_x) / (cfg.card_width + cfg.gap_x))
                .floor()
                .max(1.0) as usize;
            state.columns = cols;

            // Refresh row IDs from data source
            let source = self.source.borrow();
            state.row_ids = source.row_ids().to_vec();
        }

        // ScrollArea gets full area
        if !children.is_empty() {
            _cx.layout_child(children[0], Constraints::new(w, w, h, h));
            _cx.set_child_rect(children[0], RectF::new(0.0, 0.0, w, h));
        }

        LayoutResult::fit(Size::new(w, h))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene
            .push_rect(rect, cx.theme.colors.surfaces.content, LAYER_CONTENT, None);
    }

    fn update(&mut self, _dt: f32) {
        // Drain invalidation events from DataSource
        let events = self.source.borrow_mut().drain_invalidation_events();
        if !events.is_empty() {
            let source = self.source.borrow();
            let mut state = self.state.borrow_mut();
            state.row_ids = source.row_ids().to_vec();
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn debug_type_name(&self) -> &'static str {
        "GridView"
    }
}
