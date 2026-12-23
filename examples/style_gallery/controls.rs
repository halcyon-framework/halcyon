//! Ordinary custom controls: shared HAL425A/B activation and HAL128 drag arbitration.
//! Only values and reversible previews are local; focus, capture and cancellation stay in Halcyon.

use std::any::Any;

use halcyon::{
    core::{
        event::{CancellationReason, Event, EventPhase, GestureKind, KeyCode, PointerButton, PointerEventKind, PointerId},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{DiscreteActivationState, DiscretePointerTransition, EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast, WidgetEnabledState},
        widget_tree::{NodeId, WidgetInvalidation},
    },
    utils::id::WidgetInternalId,
};

use crate::{
    geometry,
    model::{Family, Intent, PROFILES, ScalarMode, Values},
    painting,
};

/// Each occurrence is one independently mounted ordinary discrete control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Action,
    Toggle,
    Choice(u8),
    Availability,
}

/// Shared activation is embedded by value; the callback only emits an application command.
pub(super) struct Discrete {
    id:         WidgetInternalId,
    family:     Family,
    role:       Role,
    enabled:    WidgetEnabledState,
    activation: DiscreteActivationState,
    values:     Values,
    allocated:  Size,
    hovered:    bool,
    emit:       Box<dyn FnMut(Intent)>,
}

impl Discrete {
    pub fn new(family: Family, role: Role, values: Values, emit: impl FnMut(Intent) + 'static) -> Self {
        Self {
            id: WidgetInternalId::new(),
            family,
            role,
            enabled: WidgetEnabledState::new(role == Role::Availability || values.controls_enabled),
            activation: DiscreteActivationState::new(),
            values,
            allocated: Size::zero(),
            hovered: false,
            emit: Box::new(emit),
        }
    }

    pub fn project(&mut self, values: Values, effects: &mut WidgetInvalidation) {
        if self.values != values {
            self.values = values;
            effects.invalidate_paint();
        }
    }

    pub fn pressed(&self) -> bool {
        self.activation.pointer_eligible() || self.activation.keyboard_armed()
    }

    fn label(&self) -> String {
        match self.role {
            Role::Action => format!(
                "{}  {}",
                match self.family {
                    Family::Classic => "Execute",
                    Family::Soft => "Tap",
                    Family::Web => "Add one",
                    Family::Instrument => "TRIGGER",
                    _ => "Apply",
                },
                self.values.count
            ),
            Role::Toggle => format!("Live output  {}", if self.values.on { "ON" } else { "OFF" }),
            Role::Choice(index) => PROFILES[index as usize].to_owned(),
            Role::Availability => if self.values.controls_enabled { "Controls enabled" } else { "Enable controls" }.to_owned(),
        }
    }

    fn finish(&mut self, activated: bool, cx: &mut EventContext<'_>) {
        if activated {
            (self.emit)(match self.role {
                Role::Action => Intent::Activate,
                Role::Toggle => Intent::Toggle,
                Role::Choice(index) => Intent::Choose(index),
                Role::Availability => Intent::Availability,
            });
        }

        cx.invalidate_paint();
    }
}

impl WidgetDowncast for Discrete {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Widget for Discrete {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn enabled_state(&self) -> Option<&WidgetEnabledState> {
        Some(&self.enabled)
    }

    fn discrete_activation_state(&self) -> Option<&DiscreteActivationState> {
        Some(&self.activation)
    }

    fn discrete_activation_state_mut(&mut self) -> Option<&mut DiscreteActivationState> {
        Some(&mut self.activation)
    }

    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        self.allocated = constraints.constrain(Size::new(220.0, 48.0));
        LayoutResult::fit(self.allocated)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        painting::discrete(cx, rect, self.family, self.role, self.values, self.enabled.is_enabled(), self.pressed(), self.hovered, &self.label());
    }

    fn focusable(&self) -> bool {
        self.enabled.is_enabled()
    }

    fn paints_own_focus_indicator(&self) -> bool {
        true
    }

    fn accepts_keyboard_activation(&self) -> bool {
        self.enabled.is_enabled()
    }

    fn accepts_touch_pointer_input(&self) -> bool {
        true
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        let enabled = self.enabled.is_enabled();
        match event {
            Event::Pointer(pointer) => {
                let (x, y) = pointer.local_pos;
                let inside = x >= 0.0 && y >= 0.0 && x < self.allocated.width && y < self.allocated.height;
                match self.activation.pointer_event(cx, pointer, phase, enabled, inside) {
                    DiscretePointerTransition::Armed | DiscretePointerTransition::Disarmed => {
                        cx.invalidate_paint();
                        true
                    }
                    DiscretePointerTransition::OwnedMotion | DiscretePointerTransition::DisarmedMotion => true,
                    DiscretePointerTransition::Released { activated } => {
                        self.finish(activated, cx);
                        true
                    }
                    DiscretePointerTransition::Unrelated => false,
                }
            }
            Event::Key(key) => {
                if let Some(activated) = self.activation.release_keyboard(key, phase, enabled) {
                    self.finish(activated, cx);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
        if self.activation.arm_keyboard(cx, self.enabled.is_enabled()) {
            cx.invalidate_paint();
        }
    }

    fn on_pointer_capture_cancel(&mut self, cx: &mut EventContext, pointer: PointerId, _reason: CancellationReason) {
        if self.activation.cancel_pointer(pointer).is_some() {
            cx.invalidate_paint();
        }
    }

    fn on_blur(&mut self, cx: &mut EventContext) {
        if self.activation.retire().changed() {
            cx.invalidate_paint();
        }
    }

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        self.hovered = true;
        cx.invalidate_paint();
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        self.hovered = false;
        cx.invalidate_paint();
    }
}

/// Tentative value data only; the engine owns threshold, agreement, capture and termination.
struct Drag {
    pointer:   PointerId,
    origin:    (f32, f32),
    position:  (f32, f32),
    initial:   f32,
    committed: bool,
}

/// A linear, capsule, stepped or rotary scalar using the same static Drag declaration.
pub(super) struct Scalar {
    id:        WidgetInternalId,
    family:    Family,
    enabled:   WidgetEnabledState,
    value:     f32,
    allocated: Size,
    drag:      Option<Drag>,
    emit:      Box<dyn FnMut(Intent)>,
}

impl Scalar {
    pub fn new(family: Family, values: Values, emit: impl FnMut(Intent) + 'static) -> Self {
        Self {
            id: WidgetInternalId::new(),
            family,
            enabled: WidgetEnabledState::new(values.controls_enabled),
            value: values.level,
            allocated: Size::zero(),
            drag: None,
            emit: Box::new(emit),
        }
    }

    pub fn project(&mut self, value: f32, effects: &mut WidgetInvalidation) {
        if self.value != value {
            self.value = value;
            effects.invalidate_paint();
        }
    }

    fn proposal(&self, drag: &Drag) -> f32 {
        match self.family.scalar_mode() {
            ScalarMode::Absolute => {
                let track = geometry::rail_track(self.family, RectF::new(0.0, 0.0, self.allocated.width, self.allocated.height));
                ((drag.position.0 - track.x) / track.width.max(1.0) * 100.0).clamp(0.0, 100.0)
            }
            ScalarMode::Relative => (drag.initial + (drag.position.0 - drag.origin.0) * 0.5).clamp(0.0, 100.0),
            ScalarMode::Stepped => {
                (((drag.position.0 - 14.0) / (self.allocated.width - 28.0).max(1.0) * 100.0) / 5.0)
                    .round()
                    .clamp(0.0, 20.0)
                    * 5.0
            }
            ScalarMode::Rotary => (drag.initial + (drag.origin.1 - drag.position.1) * 0.8).clamp(0.0, 100.0),
        }
    }

    pub fn displayed_level(&self) -> f32 {
        self.drag.as_ref().filter(|drag| drag.committed).map_or(self.value, |drag| self.proposal(drag))
    }

    pub fn previewing(&self) -> bool {
        self.drag.as_ref().is_some_and(|drag| drag.committed)
    }

    fn cancel(&mut self, cx: &mut EventContext<'_>) {
        if self.drag.take().is_some() {
            cx.invalidate_paint();
        }
    }
}

impl WidgetDowncast for Scalar {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Widget for Scalar {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn enabled_state(&self) -> Option<&WidgetEnabledState> {
        Some(&self.enabled)
    }

    fn focusable(&self) -> bool {
        self.enabled.is_enabled()
    }

    fn paints_own_focus_indicator(&self) -> bool {
        true
    }

    fn gesture_surface(&self) -> &'static [GestureKind] {
        &[GestureKind::Drag]
    }

    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        self.allocated = constraints.constrain(Size::new(260.0, 148.0));
        LayoutResult::fit(self.allocated)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        painting::scalar(cx, rect, self.family, self.displayed_level(), self.enabled.is_enabled(), self.previewing());
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Only this effectively enabled target may edit its local scalar.
        if !self.enabled.is_enabled() || phase != EventPhase::Target {
            return false;
        }

        if let Event::Key(key) = event {
            // Keyboard edits must not replace the basis of a live pointer preview.
            if !key.is_down || self.drag.is_some() {
                return false;
            }

            let step = if self.family.scalar_mode() == ScalarMode::Stepped { 5.0 } else { 1.0 };
            let value = match key.key_code {
                KeyCode::Left | KeyCode::Down => self.value - step,
                KeyCode::Right | KeyCode::Up => self.value + step,
                KeyCode::Home => 0.0,
                KeyCode::End => 100.0,
                _ => return false,
            };

            (self.emit)(Intent::Level(value.clamp(0.0, 100.0)));
            return true;
        }

        let Event::Pointer(pointer) = event else {
            return false;
        };

        match pointer.kind {
            PointerEventKind::Down if pointer.button == Some(PointerButton::Primary) && self.drag.is_none() => {
                self.drag = Some(Drag {
                    pointer:   pointer.id,
                    origin:    pointer.local_pos,
                    position:  pointer.local_pos,
                    initial:   self.value,
                    committed: false,
                });
                cx.request_focus();
                true
            }
            PointerEventKind::DragStart if pointer.button == Some(PointerButton::Primary) => {
                if self.drag.as_ref().is_some_and(|drag| drag.pointer == pointer.id && !drag.committed) {
                    cx.request_gesture_commit();
                    true
                } else {
                    false
                }
            }
            PointerEventKind::Move => {
                let captured = cx.has_pointer_capture();
                let Some(drag) = self.drag.as_mut().filter(|drag| drag.pointer == pointer.id && drag.committed && captured) else {
                    return false;
                };

                if drag.position != pointer.local_pos {
                    drag.position = pointer.local_pos;
                    cx.invalidate_paint();
                }

                true
            }
            PointerEventKind::Up if pointer.button == Some(PointerButton::Primary) => {
                // Consume only this matching local lifetime, without retiring another pointer.
                let Some(mut drag) = self.drag.take_if(|drag| drag.pointer == pointer.id) else {
                    return false;
                };

                if drag.committed && cx.has_pointer_capture() {
                    drag.position = pointer.local_pos;
                    let value = self.proposal(&drag);
                    (self.emit)(Intent::Level(value));
                }

                cx.invalidate_paint();
                true
            }
            _ => false,
        }
    }

    fn on_gesture_commit(&mut self, cx: &mut EventContext, kind: GestureKind) {
        if kind == GestureKind::Drag
            && let Some(drag) = self.drag.as_mut()
        {
            drag.committed = true;
            cx.invalidate_paint();
        }
    }

    fn on_gesture_cancel(&mut self, cx: &mut EventContext, kind: GestureKind) {
        if kind == GestureKind::Drag {
            self.cancel(cx);
        }
    }

    fn on_pointer_capture_cancel(&mut self, cx: &mut EventContext, pointer: PointerId, _reason: CancellationReason) {
        if self.drag.as_ref().is_some_and(|drag| drag.pointer == pointer) {
            self.cancel(cx);
        }
    }

    fn on_blur(&mut self, cx: &mut EventContext) {
        self.cancel(cx);
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        if self.drag.as_ref().is_some_and(|drag| !drag.committed) {
            self.cancel(cx);
        }
    }
}
