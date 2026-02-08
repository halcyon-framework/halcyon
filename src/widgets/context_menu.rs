// RFC-HAL-217: ContextMenu Overlay Widget
// Transient overlay rendered via paint_overlay + OverlayHitRegion.
// Anchored to explicit position. No layout impact. Flat list rendering.
// Dismisses on selection, outside click, or Escape.

use std::cell::Cell;

use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{LAYER_OVERLAY, TextBackgroundSpan};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, OverlayHitRegion};
use crate::model::context_menu::ContextMenuHandle;
use crate::model::menu_item::{MenuItem, MenuItemId};
use crate::utils::id::{TreeWidgetId, WidgetInternalId};

const SEPARATOR_HEIGHT: f32 = 7.0;
const POPUP_MIN_WIDTH: f32 = 120.0;
const POPUP_TEXT_LAYER: u32 = LAYER_OVERLAY + 2;

pub struct ContextMenu {
    id: WidgetInternalId,
    controller: ContextMenuHandle,
    hovered_id: Option<MenuItemId>,
    /// Cached geometry from last paint (Cell for interior mutability in paint_overlay).
    cached_popup_width: Cell<f32>,
    cached_popup_height: Cell<f32>,
    cached_row_height: Cell<f32>,
    cached_padding_x: Cell<f32>,
    /// Offset from widget layout rect to popup anchor (anchor - widget_rect origin).
    /// The event router computes local_pos relative to the widget's absolute_paint_rect,
    /// NOT the overlay's owner_abs_rect. This offset converts widget-local to popup-local.
    cached_offset_x: Cell<f32>,
    cached_offset_y: Cell<f32>,
}

impl ContextMenu {
    pub fn new(controller: ContextMenuHandle) -> Self {
        Self {
            id: WidgetInternalId::new(),
            controller,
            hovered_id: None,
            cached_popup_width: Cell::new(0.0),
            cached_popup_height: Cell::new(0.0),
            cached_row_height: Cell::new(20.0),
            cached_padding_x: Cell::new(6.0),
            cached_offset_x: Cell::new(0.0),
            cached_offset_y: Cell::new(0.0),
        }
    }

    fn compute_popup_height(items: &[MenuItem], row_height: f32) -> f32 {
        items
            .iter()
            .map(|item| match item {
                MenuItem::ActionRow { .. } => row_height,
                MenuItem::Separator => SEPARATOR_HEIGHT,
            })
            .sum()
    }

    fn item_at_y(items: &[MenuItem], y: f32, row_height: f32) -> Option<u32> {
        let mut cursor = 0.0;
        for item in items {
            let h = match item {
                MenuItem::ActionRow { .. } => row_height,
                MenuItem::Separator => SEPARATOR_HEIGHT,
            };
            if y >= cursor && y < cursor + h {
                return match item {
                    MenuItem::ActionRow { id, .. } => Some(*id),
                    MenuItem::Separator => None,
                };
            }
            cursor += h;
        }
        None
    }
}

impl WidgetDowncast for ContextMenu {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ContextMenu {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        _constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(Size::new(0.0, 0.0))
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        let ctrl = self.controller.borrow();
        if !ctrl.is_open() {
            return;
        }
        let items = ctrl.items();
        if items.is_empty() {
            return;
        }
        let anchor = match ctrl.anchor() {
            Some(a) => a,
            None => return,
        };
        let (anchor_x, anchor_y) = anchor.origin();

        // Cache offset from widget layout rect to popup anchor.
        // The event router computes local_pos relative to widget's absolute_paint_rect,
        // not the overlay owner_abs_rect. This offset converts widget-local → popup-local.
        self.cached_offset_x.set(anchor_x - rect.x);
        self.cached_offset_y.set(anchor_y - rect.y);

        let font_size = cx.theme.typography.font_size;
        let list_colors = &cx.theme.colors.list;
        let row_height = cx.theme.list_geom.row_height_min;
        let padding_x = cx.theme.list_geom.padding_x;

        // Cache geometry for handle_event (no theme access there)
        self.cached_row_height.set(row_height);
        self.cached_padding_x.set(padding_x);

        // Compute popup width from widest item label
        let mut max_label_width: f32 = 0.0;
        for item in items {
            if let MenuItem::ActionRow { label, .. } = item {
                let (w, _) = cx.text_engine.measure(label, font_size);
                max_label_width = max_label_width.max(w);
            }
        }
        let popup_width = (max_label_width + padding_x * 2.0).max(POPUP_MIN_WIDTH);
        let popup_height = Self::compute_popup_height(items, row_height);

        self.cached_popup_width.set(popup_width);
        self.cached_popup_height.set(popup_height);

        let popup_rect = RectF {
            x: anchor_x,
            y: anchor_y,
            width: popup_width,
            height: popup_height,
        };

        // owner_abs_rect at anchor position for correct local_pos in handle_event
        let anchor_rect = RectF::new(anchor_x, anchor_y, popup_width, popup_height);

        // Backdrop: full-window overlay so any click outside popup routes here for dismiss.
        // Registered BEFORE popup region — overlay regions checked in reverse order.
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect: RectF::new(0.0, 0.0, 100_000.0, 100_000.0),
            owner_abs_rect: anchor_rect,
            widget_id: tree_widget_id,
        });

        // Popup region: clicks inside popup route here with correct local coords.
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect: popup_rect,
            owner_abs_rect: anchor_rect,
            widget_id: tree_widget_id,
        });

        // Popup border (push_border_rect, not push_rect — overlay rects at z >= LAYER_OVERLAY
        // are rendered AFTER text in the overlay pass and would occlude popup text).
        cx.scene.push_border_rect(
            popup_rect,
            cx.theme.colors.borders.default,
            1.0,
            LAYER_OVERLAY,
            None,
        );

        // Full popup background (TextBackgroundSpan in text pass — INV-BG-TEXT-COHERENCE safe)
        let bg_run = cx.text_engine.shape(" ", font_size);
        cx.scene.push_text_with_backgrounds(
            &bg_run,
            popup_rect.x,
            popup_rect.y,
            list_colors.row_background,
            vec![TextBackgroundSpan {
                x_offset: 0.0,
                y_offset: 0.0,
                width: popup_rect.width,
                height: popup_height,
                color: list_colors.row_background,
            }],
            POPUP_TEXT_LAYER - 1,
            None,
        );

        // Render items
        let mut cursor_y = popup_rect.y;
        for item in items {
            match item {
                MenuItem::ActionRow { id, label } => {
                    let run = cx.text_engine.shape(label, font_size);
                    let text_x = popup_rect.x + padding_x;
                    let text_y = cursor_y + (row_height - run.height) / 2.0;

                    let bg_color = if self.hovered_id == Some(*id) {
                        list_colors.row_hover
                    } else {
                        list_colors.row_background
                    };

                    cx.scene.push_text_with_backgrounds(
                        &run,
                        text_x,
                        text_y,
                        list_colors.text,
                        vec![TextBackgroundSpan {
                            x_offset: -padding_x,
                            y_offset: -(text_y - cursor_y),
                            width: popup_rect.width,
                            height: row_height,
                            color: bg_color,
                        }],
                        POPUP_TEXT_LAYER,
                        None,
                    );
                    cursor_y += row_height;
                }
                MenuItem::Separator => {
                    let line_y = cursor_y + (SEPARATOR_HEIGHT / 2.0).round();
                    cx.scene.push_rect(
                        RectF::new(popup_rect.x + 4.0, line_y, popup_rect.width - 8.0, 1.0),
                        cx.theme.colors.borders.default,
                        LAYER_OVERLAY + 1,
                        None,
                    );
                    cursor_y += SEPARATOR_HEIGHT;
                }
            }
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        if !self.controller.borrow().is_open() {
            self.hovered_id = None;
            return false;
        }

        let row_height = self.cached_row_height.get();
        let popup_width = self.cached_popup_width.get();
        let popup_height = self.cached_popup_height.get();
        // The event router computes local_pos relative to the widget's absolute_paint_rect,
        // not the overlay's owner_abs_rect. Convert widget-local → popup-local.
        let offset_x = self.cached_offset_x.get();
        let offset_y = self.cached_offset_y.get();

        match event {
            Event::Pointer(pe) if pe.kind == PointerEventKind::Down => {
                let popup_x = pe.local_pos.0 - offset_x;
                let popup_y = pe.local_pos.1 - offset_y;

                let in_popup = popup_x >= 0.0
                    && popup_x < popup_width
                    && popup_y >= 0.0
                    && popup_y < popup_height;

                if !in_popup {
                    // Any button outside popup → dismiss (RFC-HAL-217 INV-C2)
                    self.controller.borrow_mut().dismiss();
                    return true;
                }

                // Inside popup: only Primary selects
                if pe.button != Some(PointerButton::Primary) {
                    return true;
                }

                let hit_id = {
                    let ctrl = self.controller.borrow();
                    Self::item_at_y(ctrl.items(), popup_y, row_height)
                };

                if let Some(id) = hit_id {
                    self.controller.borrow_mut().select(id);
                }
                true
            }
            Event::Pointer(pe) if pe.kind == PointerEventKind::Move => {
                let popup_x = pe.local_pos.0 - offset_x;
                let popup_y = pe.local_pos.1 - offset_y;

                let in_popup = popup_x >= 0.0
                    && popup_x < popup_width
                    && popup_y >= 0.0
                    && popup_y < popup_height;
                if in_popup {
                    let ctrl = self.controller.borrow();
                    let new_id = Self::item_at_y(ctrl.items(), popup_y, row_height);
                    if new_id != self.hovered_id {
                        self.hovered_id = new_id;
                    }
                } else {
                    self.hovered_id = None;
                }
                true
            }
            Event::Key(ke) if ke.is_down && ke.key_code == KeyCode::Escape => {
                self.controller.borrow_mut().dismiss();
                true
            }
            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }
}
