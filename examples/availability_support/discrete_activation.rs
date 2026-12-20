//! Public-contract consumer of the HAL-425B ordinary activation state.
//! The count and its presentation belong to this component.

use halcyon::{
    core::{
        event::{CancellationReason, Event, EventPhase, KeyCode, PhysicalKeyCode, PointerId},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::Color,
        widget::{
            DiscreteActivationRetirement, DiscreteActivationState, DiscretePointerTransition, EventContext, LayoutContext, PaintContext, Widget,
            WidgetDowncast, WidgetEnabledState,
        },
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
};
use std::any::Any;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CounterObservation {
    pub enabled:              bool,
    pub pointer:              Option<PointerId>,
    pub pointer_eligible:     bool,
    pub keyboard_armed:       bool,
    pub count:                u64,
    pub hovered:              bool,
    pub last_activation_key:  Option<(KeyCode, PhysicalKeyCode)>,
    pub retirements:          usize,
    pub last_retired_enabled: Option<bool>,
}

pub struct ActivationCounter {
    id:                   WidgetInternalId,
    enabled:              WidgetEnabledState,
    activation:           DiscreteActivationState,
    count:                u64,
    allocated:            Size,
    hovered:              bool,
    last_activation_key:  Option<(KeyCode, PhysicalKeyCode)>,
    retirements:          usize,
    last_retired_enabled: Option<bool>,
}

impl ActivationCounter {
    pub fn new(count: u64, enabled: bool) -> Self {
        Self {
            id: WidgetInternalId::new(),
            enabled: WidgetEnabledState::new(enabled),
            activation: DiscreteActivationState::new(),
            count,
            allocated: Size::zero(),
            hovered: false,
            last_activation_key: None,
            retirements: 0,
            last_retired_enabled: None,
        }
    }

    pub fn observation(&self) -> CounterObservation {
        CounterObservation {
            enabled:              self.enabled.is_enabled(),
            pointer:              self.activation.unfinished_pointer(),
            pointer_eligible:     self.activation.pointer_eligible(),
            keyboard_armed:       self.activation.keyboard_armed(),
            count:                self.count,
            hovered:              self.hovered,
            last_activation_key:  self.last_activation_key,
            retirements:          self.retirements,
            last_retired_enabled: self.last_retired_enabled,
        }
    }

    pub fn surface_color(&self) -> Color {
        if !self.enabled.is_enabled() {
            Color::from_hex(0x59636F)
        } else if self.activation.pointer_eligible() || self.activation.keyboard_armed() {
            Color::from_hex(0x316B55)
        } else {
            Color::from_hex(0x244D70)
        }
    }

    fn contains(&self, (x, y): (f32, f32)) -> bool {
        x >= 0.0 && y >= 0.0 && x < self.allocated.width && y < self.allocated.height
    }

    fn record_retirement(&mut self) {
        self.retirements += 1;
        self.last_retired_enabled = Some(self.enabled.is_enabled());
    }

    fn settle(&mut self, activated: bool, cx: &mut EventContext<'_>) {
        if activated {
            self.count = self.count.saturating_add(1);
        }
        cx.invalidate_paint();
    }
}

impl WidgetDowncast for ActivationCounter {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Widget for ActivationCounter {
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

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        assert!(children.len() <= 1);
        self.allocated = constraints.constrain(Size::new(220.0, if children.is_empty() { 40.0 } else { 72.0 }));
        // An optional ordinary child has its own hit target. Its routed
        // input must not arm this enclosing control in a foreign phase.
        if let Some(&child) = children.first() {
            let x = 8.0_f32.min(self.allocated.width * 0.5);
            let y = 40.0_f32.min(self.allocated.height);
            let size = Size::new((self.allocated.width - 2.0 * x).max(0.0), (self.allocated.height - y).max(0.0));
            cx.layout_child(child, Constraints::tight(size));
            cx.set_child_rect(child, RectF::new(x, y, size.width, size.height));
        }
        LayoutResult::fit(self.allocated)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        cx.scene.begin_clip(rect, None);
        cx.scene.push_rect(rect, self.surface_color(), 0, None);
        let status = if !self.enabled.is_enabled() {
            "Disabled"
        } else if self.activation.pointer_eligible() || self.activation.keyboard_armed() {
            "Pressed"
        } else if self.activation.unfinished_pointer().is_some() {
            "Disarmed"
        } else {
            "Ready"
        };
        let run = cx.text_engine.shape(&format!("Count {} · {status}", self.count), 13.0);
        cx.text_engine.draw(&run, rect.x + 8.0, rect.y + 8.0, Color::WHITE, 1, cx.scene);
        if self.enabled.is_enabled() && cx.appearance_facts().is_some_and(|facts| facts.focus_cue_visible()) {
            cx.scene.push_border_rect(rect, Color::from_hex(0xA5DAFF), 2.0, 2, None);
        } else if self.enabled.is_enabled() && self.hovered {
            cx.scene.push_border_rect(rect, Color::from_hex(0x84CEF5), 1.0, 2, None);
        }
        cx.scene.end_clip();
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
                let inside = self.contains(pointer.local_pos);
                match self.activation.pointer_event(cx, pointer, phase, enabled, inside) {
                    DiscretePointerTransition::Armed | DiscretePointerTransition::Disarmed => {
                        cx.invalidate_paint();
                        true
                    }
                    DiscretePointerTransition::OwnedMotion | DiscretePointerTransition::DisarmedMotion => true,
                    DiscretePointerTransition::Released { activated } => {
                        self.settle(activated, cx);
                        true
                    }
                    DiscretePointerTransition::Unrelated => false,
                }
            }
            Event::Key(key) => {
                if let Some(activated) = self.activation.release_keyboard(key, phase, enabled) {
                    self.settle(activated, cx);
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
            self.last_activation_key = cx.keyboard_activation_key().map(|key| (key.key_code, key.physical_key));
            cx.invalidate_paint();
        }
    }

    fn on_pointer_capture_cancel(&mut self, cx: &mut EventContext, pointer: PointerId, _: CancellationReason) {
        if self.activation.cancel_pointer(pointer).is_some() {
            self.record_retirement();
            cx.invalidate_paint();
        }
    }

    fn on_blur(&mut self, cx: &mut EventContext) {
        if self.activation.retire().changed() {
            self.record_retirement();
            cx.invalidate_paint();
        }
    }

    fn on_discrete_activation_retired(&mut self, retired: DiscreteActivationRetirement) {
        if retired.changed() {
            self.record_retirement();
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
