//! An independently authored ordinary drag control (HAL-425A).
//!
//! The domain value is settled on release of a committed drag. Until then,
//! rendering shows a reversible preview. A secondary press requests disable
//! through the ordinary self-only availability lane. The host can enable or
//! disable the mounted control through its checked handle.

use halcyon::{
    core::{
        event::{CancellationReason, Event, EventPhase, GestureKind, PointerButton, PointerEventKind, PointerId},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::Color,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast, WidgetEnabledState},
        widget_tree::{NodeId, WidgetAvailabilityError},
    },
    utils::id::WidgetInternalId,
};
use std::any::Any;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragObservation {
    pub enabled:              bool,
    pub value:                f32,
    pub preview:              Option<f32>,
    pub tentative:            bool,
    pub hovered:              bool,
    pub completed:            usize,
    pub cancelled:            usize,
    pub last_cancel_enabled:  Option<bool>,
    pub last_self_request:    Option<Result<(), WidgetAvailabilityError>>,
    pub self_request_enabled: Option<bool>,
}

struct DragInteraction {
    pointer:   PointerId,
    origin:    f32,
    position:  f32,
    initial:   f32,
    committed: bool,
}

impl DragInteraction {
    fn preview(&self) -> f32 {
        (self.initial + self.position - self.origin).clamp(0.0, 100.0)
    }
}

pub struct AvailabilityDrag {
    id:                   WidgetInternalId,
    enabled:              WidgetEnabledState,
    value:                f32,
    interaction:          Option<DragInteraction>,
    hovered:              bool,
    completed:            usize,
    cancelled:            usize,
    last_cancel_enabled:  Option<bool>,
    last_self_request:    Option<Result<(), WidgetAvailabilityError>>,
    self_request_enabled: Option<bool>,
}

impl AvailabilityDrag {
    pub fn new(value: f32, enabled: bool) -> Self {
        assert!((0.0..=100.0).contains(&value));
        Self {
            id: WidgetInternalId::new(),
            enabled: WidgetEnabledState::new(enabled),
            value,
            interaction: None,
            hovered: false,
            completed: 0,
            cancelled: 0,
            last_cancel_enabled: None,
            last_self_request: None,
            self_request_enabled: None,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.is_enabled()
    }

    pub fn observation(&self) -> DragObservation {
        DragObservation {
            enabled:              self.is_enabled(),
            value:                self.value,
            preview:              self.interaction.as_ref().filter(|drag| drag.committed).map(DragInteraction::preview),
            tentative:            self.interaction.as_ref().is_some_and(|drag| !drag.committed),
            hovered:              self.hovered,
            completed:            self.completed,
            cancelled:            self.cancelled,
            last_cancel_enabled:  self.last_cancel_enabled,
            last_self_request:    self.last_self_request,
            self_request_enabled: self.self_request_enabled,
        }
    }

    pub fn surface_color(&self) -> Color {
        if self.is_enabled() { Color::from_hex(0x244D70) } else { Color::from_hex(0x59636F) }
    }

    fn retire_drag(&mut self, cx: &mut EventContext<'_>) {
        if self.interaction.take().is_some() {
            self.cancelled += 1;
            self.last_cancel_enabled = Some(self.is_enabled());
            cx.invalidate_paint();
        }
    }
}

impl WidgetDowncast for AvailabilityDrag {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Widget for AvailabilityDrag {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn enabled_state(&self) -> Option<&WidgetEnabledState> {
        Some(&self.enabled)
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        // An optional ordinary child has its own allocation and input owner.
        // Its unhandled pointer events may bubble to this surface.
        assert!(children.len() <= 1);
        let preferred_height = if children.is_empty() { 56.0 } else { 84.0 };
        let size = constraints.constrain(Size::new(240.0, preferred_height));
        if let Some(&child) = children.first() {
            let x = 8.0_f32.min(size.width * 0.5);
            let y = 36.0_f32.min(size.height);
            let child_size = Size::new((size.width - 2.0 * x).max(0.0), (size.height - y - 4.0).max(0.0));
            cx.layout_child(child, Constraints::tight(child_size));
            cx.set_child_rect(child, RectF::new(x, y, child_size.width, child_size.height));
        }
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene.begin_clip(rect, None);
        cx.scene.push_rect(rect, self.surface_color(), 0, None);
        let value = self
            .interaction
            .as_ref()
            .filter(|drag| drag.committed)
            .map_or(self.value, DragInteraction::preview);
        let pad = 8.0_f32.min(rect.width * 0.5);
        let track = RectF::new(rect.x + pad, rect.y + 26.0, (rect.width - 2.0 * pad).max(0.0), 6.0);
        cx.scene.push_rect(track, Color::from_hex(0x182A3A), 1, None);
        cx.scene.push_rect(
            RectF::new(track.x, track.y, track.width * value / 100.0, track.height),
            if self.is_enabled() { Color::from_hex(0x84CEF5) } else { Color::from_hex(0xBBC2C9) },
            2,
            None,
        );
        let caption = if self.is_enabled() {
            format!("Value {value:.0}  ·  {}", if self.interaction.as_ref().is_some_and(|drag| drag.committed) { "Dragging" } else { "Ready" })
        } else {
            format!("Value {value:.0}  ·  Disabled")
        };
        let run = cx.text_engine.shape(&caption, 12.0);
        cx.text_engine.draw(&run, rect.x + pad, rect.y + 5.0, Color::WHITE, 3, cx.scene);
        if self.is_enabled() && cx.appearance_facts().is_some_and(|facts| facts.focus_cue_visible()) {
            cx.scene.push_border_rect(rect, Color::from_hex(0xA5DAFF), 2.0, 4, None);
        } else if self.is_enabled() && self.hovered {
            cx.scene.push_border_rect(rect, Color::from_hex(0x84CEF5), 1.0, 4, None);
        }
        cx.scene.end_clip();
    }

    fn focusable(&self) -> bool {
        self.is_enabled()
    }

    fn paints_own_focus_indicator(&self) -> bool {
        true
    }

    fn gesture_surface(&self) -> &'static [GestureKind] {
        &[GestureKind::Drag]
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if !self.is_enabled() || !matches!(phase, EventPhase::Target | EventPhase::Bubble) {
            return false;
        }
        let Event::Pointer(pointer) = event else {
            return false;
        };
        match pointer.kind {
            PointerEventKind::Down if pointer.button == Some(PointerButton::Secondary) && phase == EventPhase::Target => {
                let result = cx.request_enabled(false);
                self.last_self_request = Some(result);
                self.self_request_enabled = Some(self.is_enabled());
                result.is_ok()
            }
            PointerEventKind::Down if pointer.button == Some(PointerButton::Primary) && !self.interaction.as_ref().is_some_and(|drag| drag.committed) => {
                self.interaction = Some(DragInteraction {
                    pointer:   pointer.id,
                    origin:    pointer.global_pos.0,
                    position:  pointer.global_pos.0,
                    initial:   self.value,
                    committed: false,
                });
                cx.request_focus();
                true
            }
            PointerEventKind::DragStart if pointer.button == Some(PointerButton::Primary) => {
                if self.interaction.as_ref().is_some_and(|drag| drag.pointer == pointer.id && !drag.committed) {
                    // The shared input fusion has already established the drag
                    // threshold. DragStart carries the original Down position.
                    cx.request_gesture_commit();
                    true
                } else {
                    false
                }
            }
            PointerEventKind::Move => {
                let Some(drag) = self.interaction.as_mut().filter(|drag| drag.pointer == pointer.id && drag.committed) else {
                    return false;
                };
                if !cx.has_pointer_capture() {
                    return false;
                }
                if drag.position != pointer.global_pos.0 {
                    drag.position = pointer.global_pos.0;
                    cx.invalidate_paint();
                }
                true
            }
            PointerEventKind::Up if pointer.button == Some(PointerButton::Primary) => {
                if !self.interaction.as_ref().is_some_and(|drag| drag.pointer == pointer.id) {
                    return false;
                }
                let mut drag = self.interaction.take().expect("current interaction");
                if drag.committed && cx.has_pointer_capture() {
                    drag.position = pointer.global_pos.0;
                    self.value = drag.preview();
                    self.completed += 1;
                    cx.invalidate_paint();
                }
                true
            }
            _ => false,
        }
    }

    fn on_gesture_commit(&mut self, cx: &mut EventContext, kind: GestureKind) {
        if kind == GestureKind::Drag {
            let drag = self.interaction.as_mut().expect("commit of the local requested drag");
            drag.committed = true;
            cx.invalidate_paint();
        }
    }

    fn on_gesture_cancel(&mut self, cx: &mut EventContext, kind: GestureKind) {
        if kind == GestureKind::Drag {
            self.retire_drag(cx);
        }
    }

    fn on_pointer_capture_cancel(&mut self, cx: &mut EventContext, pointer: PointerId, _: CancellationReason) {
        if self.interaction.as_ref().is_some_and(|drag| drag.pointer == pointer) {
            self.retire_drag(cx);
        }
    }

    fn on_hover_enter(&mut self, _cx: &mut EventContext) {
        self.hovered = true;
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        self.hovered = false;
        if self.interaction.as_ref().is_some_and(|drag| !drag.committed) {
            self.retire_drag(cx);
        }
    }
}
