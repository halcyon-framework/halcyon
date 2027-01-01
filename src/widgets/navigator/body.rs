//! Retained grid geometry and bounded item projection for every current Navigator mode.

use std::{cell::RefCell, marker::PhantomData, rc::Rc};

use crate::{
    core::{
        event::{Event, EventPhase, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{EventContext, LayoutContext, PaintContext, ScrollSyncInvalidation, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
    widgets::tabular_view::row::RowId,
};

use super::{
    data_source::NavigatorDataSource,
    navigator::{GridAlignment, NavigatorEvent, NavigatorState},
};

/// Grid body created by Navigator, sharing its exact source gate and selection.
///
/// Mount it under the browser's ordinary ScrollArea with content-owned vertical
/// translation. Only the current bounded viewport window reaches ItemPainter,
/// using viewport-relative geometry after one f64 scroll subtraction. A pending
/// projection suppresses old rows immediately, including direct Paint and input
/// before the installing Update.
pub struct NavigatorBody<S: NavigatorDataSource> {
    id:               WidgetInternalId,
    pub(crate) state: Rc<RefCell<NavigatorState>>,
    marker:           PhantomData<S>,
}

impl<S: NavigatorDataSource> NavigatorBody<S> {
    pub(crate) fn new(state: Rc<RefCell<NavigatorState>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            state,
            marker: PhantomData,
        }
    }

    fn horizontal(state: &NavigatorState) -> (f32, f32) {
        let config = &state.config;
        if config.item_width <= 0.0 {
            return (state.available_width, 0.0);
        }

        let columns = state.columns.max(1);
        let gaps = columns.saturating_sub(1) as f32 * config.gap_x;
        if config.fill_width {
            return (((state.available_width - gaps) / columns as f32).max(config.item_width), 0.0);
        }

        let width = columns as f32 * config.item_width + gaps;
        let inset = match config.alignment {
            GridAlignment::Left => 0.0,
            GridAlignment::Center => ((state.available_width - width) / 2.0).max(0.0),
        };
        (config.item_width, inset)
    }

    // Input is viewport-local under the declared ScrollArea contract. Resolve the
    // content ordinal in f64, then compare against its small viewport-local row.
    fn hit_item(state: &NavigatorState, x: f32, y: f32) -> Result<Option<RowId>, ()> {
        if !state.source.current() {
            return Err(());
        }

        if x < 0.0 || y < 0.0 || y >= state.viewport_height {
            return Ok(None);
        }

        let (width, inset) = Self::horizontal(state);
        let stride = width + state.config.gap_x;
        if x < inset || stride <= 0.0 {
            return Ok(None);
        }
        let column = ((x - inset) / stride).floor() as usize;
        let content_y = f64::from(y) + state.scroll_y;
        let row = (content_y / state.row_stride()).floor() as usize;
        let row_y = (row as f64 * state.row_stride() - state.scroll_y) as f32;
        if column >= state.columns || x > inset + column as f32 * stride + width || y > row_y + state.item_height() {
            return Ok(None);
        }

        let ordinal = row.checked_mul(state.columns).and_then(|row| row.checked_add(column)).ok_or(())?;
        if matches!(state.source.extent, crate::widgets::tabular_view::data_adapter::Extent::Exact(count) if ordinal >= count) {
            return Ok(None);
        }
        let window = state.source.window.as_ref().ok_or(())?;
        let offset = ordinal.checked_sub(window.start).ok_or(())?;
        window.row_ids.get(offset).copied().map(Some).ok_or(())
    }
}

impl<S: NavigatorDataSource + 'static> WidgetDowncast for NavigatorBody<S> {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl<S: NavigatorDataSource + 'static> Widget for NavigatorBody<S> {
    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        if std::mem::take(&mut self.state.borrow_mut().body_layout_changed) {
            cx.invalidate_layout();
            cx.invalidate_paint();
        }
    }

    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let mut state = self.state.borrow_mut();
        let width = constraints.max_width;
        let viewport_height = constraints.max_height;
        state.available_width = width;
        state.viewport_height = viewport_height;
        let config = &state.config;
        state.columns = if config.item_width > 0.0 {
            ((width + config.gap_x) / (config.item_width + config.gap_x)).floor().max(1.0) as usize
        } else {
            1
        };
        let columns = state.columns;
        let first = (state.scroll_y.max(0.0) / state.row_stride()).floor() as usize;
        let visible = (f64::from(viewport_height) / state.row_stride()).ceil().max(0.0) as usize;
        let length = if width > 0.0 && viewport_height > 0.0 {
            visible.saturating_add(2).saturating_mul(columns)
        } else {
            0
        };
        state.source.prepare(first.saturating_mul(columns), length);
        let rows = state.source.count().div_ceil(columns);
        let content_height = if rows == 0 { 0.0 } else { rows as f64 * state.row_stride() - f64::from(state.config.gap_y) };

        // The existing parent extent transport is f32 (PM-017 rung 3).
        LayoutResult::new(Size::new(width, viewport_height), Size::new(width, content_height as f32))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let state = self.state.borrow();
        if !state.source.current() {
            return;
        }
        let Some(window) = state.source.window.as_ref() else {
            return;
        };
        // Prepare only viewport-local facts, releasing shared interaction state before
        // invoking the caller's painter. The complete selection stays with its owner.
        let focused = state.focused.then_some(state.selection.focus_key).flatten();
        let rows: Vec<_> = window
            .row_ids
            .iter()
            .copied()
            .map(|row| (row, state.selection.is_selected(row), state.hovered == Some(row), focused == Some(row)))
            .collect();
        let start = window.start;
        let columns = state.columns.max(1);
        let (width, inset) = Self::horizontal(&state);
        let height = state.item_height();
        let gap_x = state.config.gap_x;
        let row_stride = state.row_stride();
        let scroll_y = state.scroll_y;
        let painter = state.painter.clone();
        let source = state.source.source.clone();
        drop(state);

        let scale = cx.scene.scale_factor();
        let snap = |value: f32| (value * scale).round() / scale;
        let column_stride = snap(width + gap_x);
        let origin_x = snap(rect.x);
        let origin_y = snap(rect.y);
        let source = source.borrow();
        for (offset, (row, selected, hovered, focused)) in rows.into_iter().enumerate() {
            let ordinal = start + offset;
            let content_y = (ordinal / columns) as f64 * row_stride;
            let item = RectF::new(
                origin_x + snap(inset) + (ordinal % columns) as f32 * column_stride,
                origin_y + (content_y - scroll_y) as f32,
                snap(width),
                snap(height),
            );
            painter.paint_item(cx, item, row, selected, hovered, focused, &*source);
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }
        let Event::Pointer(pointer) = event else {
            return false;
        };
        let mut state = self.state.borrow_mut();
        if !state.source.current() {
            return false;
        }
        let Ok(hit) = Self::hit_item(&state, pointer.local_pos.0, pointer.local_pos.1) else {
            return false;
        };
        if pointer.kind == PointerEventKind::Move {
            if state.hovered != hit {
                state.hovered = hit;
                state.paint_changed = true;
            }
            return false;
        }

        if !matches!(pointer.kind, PointerEventKind::Down | PointerEventKind::DoubleClick)
            || pointer.button != Some(PointerButton::Primary)
            || state.policy.selection_mode == crate::core::ordered_selection::SelectionMode::None
        {
            return false;
        }

        let Some(row) = hit else {
            state.paint_changed |= state.hovered.take().is_some();
            state.paint_changed |= state.selection.focus_key.take().is_some();
            state.last_click = None;
            state.clear_selected_keys();
            return true;
        };

        let now = web_time::Instant::now();
        // The recognized kind owns timing; both routes retain the row/source witness.
        let double = state.last_click.is_some_and(|(previous, revision, instant)| {
            previous == row
                && revision == state.source.revision
                && (pointer.kind == PointerEventKind::DoubleClick || now.duration_since(instant).as_millis() < 400)
        });

        if double {
            if !state.activate(row, NavigatorEvent::ItemDoubleClicked(row)) {
                return false;
            }
            state.last_click = None;
            return true;
        }

        if !state.select(row, pointer.modifiers.ctrl || pointer.modifiers.meta, pointer.modifiers.shift) {
            return false;
        }
        state.last_click = Some((row, state.source.revision, now));
        state.pending_events.push(NavigatorEvent::ItemClicked(row));

        true
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn on_hover_leave(&mut self, _cx: &mut EventContext) {
        let mut state = self.state.borrow_mut();
        state.paint_changed |= state.hovered.take().is_some();
    }

    fn take_requested_scroll_y(&mut self) -> Option<f32> {
        // Narrow only at the existing parent's f32 request boundary (PM-017 rung 3).
        self.state.borrow_mut().pending_scroll_to.take().map(|target| target as f32)
    }

    fn sync_scroll(&mut self, scroll_y: f32) -> bool {
        // As in TreeViewBody, the parent's inbound f32 offset remains a rung-3
        // limitation. Widen it here; all subsequent content arithmetic is f64.
        let scroll_y = f64::from(scroll_y);
        let mut state = self.state.borrow_mut();
        let changed = (state.scroll_y - scroll_y).abs() > 0.01;
        if state.scroll_target.is_some_and(|target| (scroll_y - target).abs() < 1.0) {
            state.scroll_target = None;
        }
        state.scroll_y = scroll_y;
        changed
    }

    fn scroll_sync_invalidation(&self) -> ScrollSyncInvalidation {
        ScrollSyncInvalidation::Layout
    }
    fn needs_viewport_constraint(&self) -> bool {
        true
    }
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn debug_type_name(&self) -> &'static str {
        "NavigatorBody"
    }
}
