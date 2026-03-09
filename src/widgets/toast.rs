// RFC-HAL-269: Toast Notification System — Widget
//
// Self-rendering overlay widget. No modal. No scrim. No pointer capture.
// All bg fills use TextBackgroundSpan (INV-BG-FILL).
// All timing via cx.frame_time_ms() (INV-ANIM-TIMER).

use std::cell::RefCell;
use std::rc::Rc;

use crate::core::event::{Event, EventPhase, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_OVERLAY, ShadowMode, TextBackgroundSpan};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, OverlayHitRegion};
use crate::model::toast::{DismissState, ToastId, ToastManager};
use crate::utils::id::{TreeWidgetId, WidgetInternalId};

// ============================================================================
// Layer constants
// ============================================================================

const TOAST_SHADOW_LAYER: u32 = LAYER_OVERLAY + 3;
const TOAST_BG_LAYER: u32 = LAYER_OVERLAY + 4;
const TOAST_TEXT_LAYER: u32 = LAYER_OVERLAY + 5;

// ============================================================================
// Layout constants (logical pixels)
// ============================================================================

const TOAST_MARGIN_BOTTOM: f32 = 32.0;
const TOAST_PADDING_H: f32 = 20.0;
const TOAST_PADDING_V: f32 = 12.0;
const TOAST_MAX_WIDTH: f32 = 480.0;
const TOAST_MIN_WIDTH: f32 = 200.0;
const TOAST_ITEM_GAP: f32 = 8.0;
const ACTION_GAP: f32 = 16.0;
const ANIM_ENTRY_MS: f32 = 220.0;
const ANIM_EXIT_MS: f32 = 180.0;
const TOAST_RADIUS: f32 = 6.0;

// ============================================================================
// Easing functions
// ============================================================================

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t) * (1.0 - t)
}

fn ease_in(t: f32) -> f32 {
    t * t
}

// ============================================================================
// ToastWidget
// ============================================================================

pub struct ToastWidget {
    id: WidgetInternalId,
    manager: Rc<RefCell<ToastManager>>,
    /// Per-entry layout cache: (ToastId, toast_rect, action_rect_if_any, toast_height)
    rects: RefCell<Vec<(ToastId, RectF, Option<RectF>, f32)>>,
}

impl ToastWidget {
    pub fn new(manager: Rc<RefCell<ToastManager>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            manager,
            rects: RefCell::new(Vec::new()),
        }
    }
}

impl WidgetDowncast for ToastWidget {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ToastWidget {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let screen_size = Size::new(constraints.max_width, constraints.max_height);
        let font_size = cx.theme.typography.font_size;

        let mgr = self.manager.borrow();
        let entries = mgr.active_entries();
        let mut result_rects = Vec::with_capacity(entries.len());

        // Stack bottom-up: position 0 (newest) at bottom, position 1 above, etc.
        let mut cursor_y = screen_size.height - TOAST_MARGIN_BOTTOM;

        for entry in &entries {
            let (msg_w, msg_h) = cx.text_engine.measure(&entry.message, font_size);

            let mut content_w = msg_w;
            let mut action_rect = None;

            if let Some(ref action) = entry.action {
                let (act_w, _) = cx.text_engine.measure(&action.label, font_size);
                content_w += ACTION_GAP + act_w;
            }

            let toast_w =
                (content_w + TOAST_PADDING_H * 2.0).clamp(TOAST_MIN_WIDTH, TOAST_MAX_WIDTH);
            let toast_h = msg_h + TOAST_PADDING_V * 2.0;
            let toast_x = (screen_size.width - toast_w) / 2.0;
            let toast_y = cursor_y - toast_h;

            let toast_rect = RectF::new(toast_x, toast_y, toast_w, toast_h);

            if let Some(ref action) = entry.action {
                let (act_w, act_h) = cx.text_engine.measure(&action.label, font_size);
                let act_x = toast_x + toast_w - TOAST_PADDING_H - act_w;
                let act_y = toast_y + (toast_h - act_h) / 2.0;
                action_rect = Some(RectF::new(act_x, act_y, act_w, act_h));
            }

            result_rects.push((entry.id, toast_rect, action_rect, toast_h));
            cursor_y = toast_y - TOAST_ITEM_GAP;
        }

        *self.rects.borrow_mut() = result_rects;
        LayoutResult::fit(screen_size)
    }

    fn paint(&self, cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        let now_ms = cx.frame_time_ms();
        let font_size = cx.theme.typography.font_size;
        let mgr = self.manager.borrow();
        let rects = self.rects.borrow();

        for (position, (id, toast_rect, action_rect, toast_h)) in rects.iter().enumerate() {
            let entry = match mgr.entry_by_id(*id) {
                Some(e) => e,
                None => continue,
            };

            let state = entry.dismiss_state.get();
            if state == DismissState::Dismissed {
                continue;
            }

            // Initialize show_at_ms on first visible frame
            if entry.show_at_ms.get().is_none() {
                entry.show_at_ms.set(Some(now_ms));
                if state == DismissState::Pending {
                    entry.dismiss_state.set(DismissState::Visible);
                }
            }

            let show_at = entry.show_at_ms.get().unwrap_or(now_ms);
            let current_state = entry.dismiss_state.get();

            // Check timer expiry
            if current_state == DismissState::Visible
                && entry.duration_ms > 0
                && now_ms.saturating_sub(show_at) >= entry.duration_ms
            {
                entry.dismiss_state.set(DismissState::Exiting);
            }

            let current_state = entry.dismiss_state.get();

            // Compute animation
            let (y_offset, anim_opacity) = match current_state {
                DismissState::Visible => {
                    let elapsed = (now_ms - show_at) as f32;
                    let t_entry = (elapsed / ANIM_ENTRY_MS).min(1.0);
                    if t_entry < 1.0 {
                        let offset = toast_h * (1.0 - ease_out(t_entry));
                        (offset, t_entry)
                    } else {
                        (0.0, 1.0)
                    }
                }
                DismissState::Exiting => {
                    // Set exit_start_ms on first Exiting frame
                    if entry.exit_start_ms.get().is_none() {
                        entry.exit_start_ms.set(Some(now_ms));
                    }
                    let exit_start = entry.exit_start_ms.get().unwrap_or(now_ms);
                    let elapsed = (now_ms - exit_start) as f32;
                    let t_exit = (elapsed / ANIM_EXIT_MS).min(1.0);
                    if t_exit >= 1.0 {
                        entry.dismiss_state.set(DismissState::Dismissed);
                        continue;
                    }
                    let offset = toast_h * ease_in(t_exit);
                    (offset, 1.0 - t_exit)
                }
                _ => continue,
            };

            // Stack position opacity/scale (RFC §6.2)
            let (base_opacity, _scale) = match position {
                0 => (1.0_f32, 1.0_f32),
                1 => (0.85, 0.95),
                2 => (0.65, 0.90),
                _ => continue,
            };
            let final_opacity = base_opacity * anim_opacity;

            // Apply y_offset to draw positions only (visual only, not canonical rect)
            let draw_y = toast_rect.y + y_offset;
            let draw_rect = RectF::new(toast_rect.x, draw_y, toast_rect.width, toast_rect.height);

            // Shadow
            let shadow_alpha = 0.3 * final_opacity;
            cx.scene.push_shadow(
                draw_rect,
                TOAST_RADIUS,
                ShadowMode::Drop,
                (0.0, 2.0),
                0.0,
                8.0,
                Color::from_srgb(0.0, 0.0, 0.0, shadow_alpha),
                TOAST_SHADOW_LAYER,
                None,
            );

            // Background fill via TextBackgroundSpan (INV-BG-FILL)
            let bg_alpha = (230.0 / 255.0) * final_opacity;
            let bg_color = Color::from_srgb(30.0 / 255.0, 30.0 / 255.0, 30.0 / 255.0, bg_alpha);
            let bg_run = cx.text_engine.shape(" ", font_size);
            cx.scene.push_text_with_backgrounds(
                &bg_run,
                draw_rect.x,
                draw_rect.y,
                bg_color,
                vec![TextBackgroundSpan {
                    x_offset: 0.0,
                    y_offset: 0.0,
                    width: draw_rect.width,
                    height: draw_rect.height,
                    color: bg_color,
                }],
                TOAST_BG_LAYER,
                None,
            );

            // Border
            let border_alpha = (25.0 / 255.0) * final_opacity;
            cx.scene.push_border_rect(
                draw_rect,
                Color::from_srgb(1.0, 1.0, 1.0, border_alpha),
                1.0,
                TOAST_BG_LAYER,
                None,
            );

            // Message text
            let msg_run = cx.text_engine.shape(&entry.message, font_size);
            let text_x = draw_rect.x + TOAST_PADDING_H;
            let text_y = draw_rect.y + TOAST_PADDING_V;
            let text_color = Color::from_srgb(1.0, 1.0, 1.0, final_opacity);
            cx.scene.push_text_with_backgrounds(
                &msg_run,
                text_x,
                text_y,
                text_color,
                vec![],
                TOAST_TEXT_LAYER,
                None,
            );

            // Action button (if any)
            if let Some(ref _action) = entry.action {
                if let Some(act_layout_rect) = action_rect {
                    let act_draw_rect = RectF::new(
                        act_layout_rect.x,
                        act_layout_rect.y + y_offset,
                        act_layout_rect.width,
                        act_layout_rect.height,
                    );
                    let action = entry.action.as_ref().unwrap();
                    let act_run = cx.text_engine.shape(&action.label, font_size);
                    let act_text_color = Color::from_srgb(0.4, 0.7, 1.0, final_opacity);
                    cx.scene.push_text_with_backgrounds(
                        &act_run,
                        act_draw_rect.x,
                        act_draw_rect.y,
                        act_text_color,
                        vec![],
                        TOAST_TEXT_LAYER,
                        None,
                    );
                }
            }
        }
    }

    fn paint_overlay(&self, cx: &mut PaintContext, _rect: RectF, tree_widget_id: TreeWidgetId) {
        let mgr = self.manager.borrow();
        let rects = self.rects.borrow();

        for (id, toast_rect, _, _) in rects.iter() {
            let entry = match mgr.entry_by_id(*id) {
                Some(e) => e,
                None => continue,
            };

            // INV-ANIM-EXIT-HIT: Hit region only for Visible, not Exiting
            if entry.dismiss_state.get() != DismissState::Visible {
                continue;
            }

            // INV-INPUT-NO-CAPTURE: Non-capturing hit region (blocks_background not available
            // on OverlayHitRegion — toast uses its own rect for hit testing in handle_event)
            cx.register_overlay_hit_region(OverlayHitRegion {
                abs_rect: *toast_rect,
                owner_abs_rect: *toast_rect,
                widget_id: tree_widget_id,
            });
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, _phase: EventPhase) -> bool {
        match event {
            Event::Pointer(pe) => {
                if pe.kind != PointerEventKind::Down || pe.button != Some(PointerButton::Primary) {
                    return false;
                }
                let (px, py) = pe.local_pos;
                let mgr = self.manager.borrow();
                let rects = self.rects.borrow();

                for (id, toast_rect, action_rect, _) in rects.iter() {
                    let entry = match mgr.entry_by_id(*id) {
                        Some(e) => e,
                        None => continue,
                    };
                    if entry.dismiss_state.get() != DismissState::Visible {
                        continue;
                    }

                    // Check action rect first
                    if let Some(act_rect) = action_rect {
                        if px >= act_rect.x
                            && px < act_rect.x + act_rect.width
                            && py >= act_rect.y
                            && py < act_rect.y + act_rect.height
                        {
                            // Action clicked — transition to Exiting
                            // (Action callback is not wired — ToastAction has no callback field
                            //  per the simplified model. The label-only action serves as visual.)
                            entry.dismiss_state.set(DismissState::Exiting);
                            return true;
                        }
                    }

                    // Click on body → dismiss
                    if px >= toast_rect.x
                        && px < toast_rect.x + toast_rect.width
                        && py >= toast_rect.y
                        && py < toast_rect.y + toast_rect.height
                    {
                        entry.dismiss_state.set(DismissState::Exiting);
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn needs_animation(&self) -> bool {
        self.manager.borrow().has_active()
    }

    fn debug_type_name(&self) -> &'static str {
        "ToastWidget"
    }

    fn hit_testable(&self) -> bool {
        true
    }
}
