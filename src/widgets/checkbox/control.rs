//! One ordinary indicator/label/input owner for binary and projected aggregate values.

use super::*;

pub(super) trait ControlValue {
    const TYPE_NAME: &'static str;
    fn presentation(&self, _labelled: bool, _cx: &PaintContext) -> IndicatorPresentation {
        IndicatorPresentation::default()
    }
    fn pointer_inside(&self, _cx: &EventContext, event: &PointerEvent, bounds: Size, content_width: f32, _labelled: bool) -> bool {
        ordinary_pointer_inside(event, bounds, content_width)
    }
    fn disabled(&self) -> bool;
    fn active(&self) -> bool;
    fn set_active(&mut self, active: bool);
    fn mark(&self) -> visual::CheckMark;
    fn apply(&mut self, event: CheckboxEvent) -> Option<bool>;
    fn begin_keyboard_press(&mut self, _cx: &EventContext) -> bool {
        true
    }
    fn keyboard_press_active(&self) -> bool {
        false
    }
    fn release_keyboard_press(&mut self, key: &KeyEvent) -> bool {
        matches!(key.key_code, KeyCode::Enter | KeyCode::Space)
    }
    fn retire_keyboard_press(&mut self) {}

    fn marked(&self) -> bool {
        self.mark() != visual::CheckMark::Empty
    }
}

/// Reduce only the existing common focus/press transitions, without a value policy.
pub(super) fn reduce_interaction(disabled: bool, focused: &mut bool, active: &mut bool, event: CheckboxEvent) -> bool {
    if disabled {
        return false;
    }
    match event {
        CheckboxEvent::Activate => {
            *active = false;
            true
        }
        CheckboxEvent::Cancel => {
            *active = false;
            false
        }
        CheckboxEvent::FocusGain => {
            *focused = true;
            false
        }
        CheckboxEvent::FocusLoss => {
            *focused = false;
            *active = false;
            false
        }
    }
}

#[derive(Default)]
pub(super) struct IndicatorPresentation {
    pub(super) integrated:   bool,
    pub(super) full_surface: bool,
}

pub(super) fn ordinary_pointer_inside(event: &PointerEvent, bounds: Size, content_width: f32) -> bool {
    let (x, y) = event.local_pos;
    x >= 0.0 && y >= 0.0 && x <= content_width && y <= bounds.height
}

pub(super) struct Control<P> {
    pub(super) id:                   WidgetInternalId,
    pub(super) value:                P,
    pub(super) label:                Option<String>,
    pub(super) layout_bounds:        Size,
    pub(super) cached_content_width: f32,
    pub(super) paint_dirty:          bool,
    pub(super) hover_t:              f32,
    pub(super) hover_target:         f32,
    pub(super) hover_anim:           Option<TransitionHandle>,
    pub(super) hover_retiring:       Option<TransitionHandle>,
    pub(super) press_t:              Cell<f32>,
    pub(super) press_anim:           Cell<Option<TransitionHandle>>,
    pub(super) press_retiring:       Option<TransitionHandle>,
    pub(super) check_t:              f32,
    pub(super) check_target:         f32,
    pub(super) check_anim:           Option<TransitionHandle>,
    pub(super) check_retiring:       Option<TransitionHandle>,
}

impl<P: ControlValue> Control<P> {
    pub(super) fn new(value: P) -> Self {
        let checked = if value.marked() { 1.0 } else { 0.0 };
        Self {
            id: WidgetInternalId::new(),
            value,
            label: None,
            layout_bounds: Size::zero(),
            cached_content_width: 0.0,
            paint_dirty: false,
            hover_t: 0.0,
            hover_target: 0.0,
            hover_anim: None,
            hover_retiring: None,
            press_t: Cell::new(0.0),
            press_anim: Cell::new(None),
            press_retiring: None,
            check_t: checked,
            check_target: checked,
            check_anim: None,
            check_retiring: None,
        }
    }

    pub(super) fn project_mark(&mut self) {
        if let Some(handle) = self.check_anim.take() {
            self.check_retiring = Some(handle);
        }
        self.check_t = if self.value.marked() { 1.0 } else { 0.0 };
        self.check_target = self.check_t;
        self.paint_dirty = true;
    }

    pub(super) fn retire_unavailable_presentation(&mut self) {
        if let Some(handle) = self.press_anim.take() {
            self.press_retiring = Some(handle);
        }
        if let Some(handle) = self.hover_anim.take() {
            self.hover_retiring = Some(handle);
        }
        self.press_t.set(0.0);
        self.hover_t = 0.0;
        self.hover_target = 0.0;
    }

    pub(super) fn reduce_event(&mut self, event: CheckboxEvent) -> Option<bool> {
        self.value.apply(event)
    }

    pub(super) fn retire_press(&mut self, cx: &mut EventContext) {
        if cx.has_animation() {
            for handle in [self.press_retiring.take(), self.press_anim.take()].into_iter().flatten() {
                cx.cancel_animation(handle);
            }
        } else if let Some(handle) = self.press_anim.take() {
            self.press_retiring = Some(handle);
        }
    }

    pub(super) fn settle_active_press(&mut self, cx: &mut EventContext) {
        if !self.value.active() && !self.value.keyboard_press_active() {
            return;
        }

        self.value.retire_keyboard_press();
        self.reduce_event(CheckboxEvent::Cancel);
        // Disabled input cannot activate, but cancellation still retires its transient press.
        self.value.set_active(false);
        self.retire_press(cx);
        self.press_t.set(0.0);
        self.snap_check_to(cx, if self.value.marked() { 1.0 } else { 0.0 });
        cx.invalidate_paint();
    }

    pub(super) fn animate_check_to(&mut self, cx: &mut EventContext, target: f32, duration: f32, easing: Easing) {
        self.check_target = target;

        if cx.has_animation() {
            for handle in [self.check_retiring.take(), self.check_anim.take()].into_iter().flatten() {
                cx.cancel_animation(handle);
            }

            self.check_anim = cx.start_animation(Animation {
                from: self.check_t,
                to: target,
                duration,
                easing,
            });
        } else if let Some(handle) = self.check_anim.take() {
            self.check_retiring = Some(handle);
        }

        if self.check_anim.is_none() && self.check_t != target {
            self.check_t = target;
            cx.invalidate_paint();
        }
    }

    pub(super) fn snap_check_to(&mut self, cx: &mut EventContext, target: f32) {
        self.check_target = target;

        if cx.has_animation() {
            for handle in [self.check_retiring.take(), self.check_anim.take()].into_iter().flatten() {
                cx.cancel_animation(handle);
            }
        } else if let Some(handle) = self.check_anim.take() {
            self.check_retiring = Some(handle);
        }

        if self.check_t != target {
            self.check_t = target;
            cx.invalidate_paint();
        }
    }

    pub(super) fn animate_hover(&mut self, cx: &mut EventContext, target: f32, easing: Easing) {
        self.hover_target = target;

        if cx.has_animation() {
            for handle in [self.hover_retiring.take(), self.hover_anim.take()].into_iter().flatten() {
                cx.cancel_animation(handle);
            }

            self.hover_anim = cx.start_animation(Animation {
                from: self.hover_t,
                to: target,
                duration: 0.08,
                easing,
            });
        } else if let Some(handle) = self.hover_anim.take() {
            self.hover_retiring = Some(handle);
        }

        if self.hover_anim.is_none() && self.hover_t != target {
            self.hover_t = target;
            cx.invalidate_paint();
        }
    }

    pub(super) fn pin_hover_visual(&mut self, cx: &mut EventContext) {
        self.hover_target = 1.0;

        if cx.has_animation() {
            for handle in [self.hover_retiring.take(), self.hover_anim.take()].into_iter().flatten() {
                cx.cancel_animation(handle);
            }
        } else if let Some(handle) = self.hover_anim.take() {
            self.hover_retiring = Some(handle);
        }

        if self.hover_t != 1.0 {
            self.hover_t = 1.0;
            cx.invalidate_paint();
        }
    }

    pub(super) fn theme_change_requires_layout(&self, previous: &crate::core::theme::Theme, next: &crate::core::theme::Theme) -> bool {
        !previous.same_control_metrics(next)
    }

    pub(super) fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let (size, width) = visual::measure(cx.theme, cx.text_engine, self.label.as_deref(), constraints);
        self.cached_content_width = width;
        self.layout_bounds = size;

        LayoutResult::fit(size)
    }

    pub(super) fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Consume the legacy press animation; check and hover publish in Update.
        {
            let _allow = crate::core::rect_authority::AllowPaintMutationGuard::enter();
            if let Some(handle) = self.press_anim.get() {
                if let Some(value) = cx.get_animation::<f32>(handle) {
                    self.press_t.set(value);
                } else {
                    self.press_anim.set(None);
                    self.press_t.set(0.0);
                }
            }
        }

        let presentation = self.value.presentation(self.label.is_some(), cx);
        visual::CheckboxVisual {
            label:        self.label.as_deref(),
            checked:      self.value.marked(),
            disabled:     self.value.disabled(),
            check_t:      self.check_t,
            hover_t:      self.hover_t,
            press:        self.press_t.get(),
            focus_cue:    cx.has_focus_cue(),
            captured:     cx.has_capture(),
            integrated:   presentation.integrated,
            full_surface: presentation.full_surface,
        }
        .paint_mark(cx.theme, cx, rect, self.value.mark());
    }

    pub(super) fn id(&self) -> WidgetInternalId {
        self.id
    }

    pub(super) fn hit_testable(&self) -> bool {
        // Checkbox is hit-testable for input mapping
        true
    }

    pub(super) fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Only handle events in Target phase
        if phase != EventPhase::Target {
            return false;
        }

        if self.value.disabled() {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                if !matches!(pe.pointer_type, PointerType::Mouse | PointerType::Pen) {
                    return false;
                }

                let inside = self
                    .value
                    .pointer_inside(cx, pe, self.layout_bounds, self.cached_content_width, self.label.is_some());

                match pe.kind {
                    PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }

                        if self.value.active() || cx.has_pointer_capture() {
                            return true;
                        }

                        if inside {
                            self.reduce_event(CheckboxEvent::FocusGain);
                            self.reduce_event(CheckboxEvent::Activate);
                            self.value.set_active(true);
                            cx.capture_pointer(PointerButton::Primary);
                            self.pin_hover_visual(cx);

                            // Press animation: depress visual
                            self.retire_press(cx);
                            let anim = Animation {
                                from:     self.press_t.get(),
                                to:       1.0,
                                duration: 0.035,
                                easing:   Easing::EaseOut,
                            };
                            if let Some(handle) = cx.start_animation(anim) {
                                self.press_anim.set(Some(handle));
                            } else {
                                self.press_t.set(1.0);
                                self.press_anim.set(None);
                            }

                            self.snap_check_to(cx, if self.value.marked() { 1.0 } else { 0.0 });
                            true
                        } else {
                            false
                        }
                    }
                    PointerEventKind::Up => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }

                        let pressed = self.value.active() || cx.has_pointer_capture();
                        if pressed && inside {
                            self.reduce_event(CheckboxEvent::Cancel);
                            self.animate_check_to(cx, if self.value.marked() { 1.0 } else { 0.0 }, 0.12, Easing::EaseOut);

                            // Release press with overshoot (back-easing) for "click landed" flash.
                            self.retire_press(cx);
                            let press_anim = Animation {
                                from:     -0.35_f32,
                                to:       0.0,
                                duration: 0.15,
                                easing:   Easing::EaseOut,
                            };
                            if let Some(handle) = cx.start_animation(press_anim) {
                                self.press_anim.set(Some(handle));
                            } else {
                                self.press_t.set(0.0);
                                self.press_anim.set(None);
                            }
                            true
                        } else if pressed {
                            self.reduce_event(CheckboxEvent::Cancel);
                            self.animate_check_to(cx, if self.value.marked() { 1.0 } else { 0.0 }, 0.06, Easing::EaseIn);

                            // Release press
                            self.retire_press(cx);
                            let press_anim = Animation {
                                from:     self.press_t.get(),
                                to:       0.0,
                                duration: 0.04,
                                easing:   Easing::EaseIn,
                            };
                            if let Some(handle) = cx.start_animation(press_anim) {
                                self.press_anim.set(Some(handle));
                            } else {
                                self.press_t.set(0.0);
                                self.press_anim.set(None);
                            }
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                }
            }
            Event::Key(ke) if !ke.is_down => {
                if self.value.release_keyboard_press(ke) {
                    if self.press_t.get() > 0.001 {
                        self.retire_press(cx);
                        self.press_t.set(0.0);
                        self.press_anim.set(None);
                        return true;
                    }
                }

                false
            }
            _ => false,
        }
    }

    pub(super) fn focusable(&self) -> bool {
        !self.value.disabled()
    }

    pub(super) fn touch_target(&self, hit: crate::core::event::TouchHit) -> Option<crate::core::event::TouchTarget> {
        (!self.value.disabled() && RectF::new(0.0, 0.0, self.cached_content_width, self.layout_bounds.height).contains(hit.local_position))
            .then_some(crate::core::event::TouchTarget::Control)
    }

    pub(super) fn on_touch_tap(&mut self, cx: &mut EventContext, _tap: crate::core::event::TouchTap) -> bool {
        let changed = self.reduce_event(CheckboxEvent::Activate).is_some();
        self.animate_check_to(cx, if self.value.marked() { 1.0 } else { 0.0 }, 0.12, Easing::EaseOut);

        if changed {
            cx.invalidate_paint();
        }

        true
    }

    pub(super) fn needs_animation(&self) -> bool {
        self.press_anim.get().is_some()
    }

    pub(super) fn needs_update(&self) -> bool {
        self.paint_dirty
            || self.hover_anim.is_some()
            || self.hover_retiring.is_some()
            || self.check_anim.is_some()
            || self.check_retiring.is_some()
            || self.press_retiring.is_some()
            || (!self.value.active() && self.check_t != if self.value.marked() { 1.0 } else { 0.0 })
    }

    pub(super) fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        if std::mem::take(&mut self.paint_dirty) {
            cx.invalidate_paint();
        }

        if let Some(handle) = self.press_retiring {
            match cx.sample_animation::<f32>(handle) {
                Some(AnimationSample::TypeMismatch) => {
                    panic!("Checkbox press handle must contain f32");
                }
                Some(_) => {
                    cx.cancel_animation(handle);
                    self.press_retiring = None;
                }
                None => {}
            }
        }

        if let Some(handle) = self.hover_retiring {
            match cx.sample_animation::<f32>(handle) {
                Some(AnimationSample::TypeMismatch) => {
                    panic!("Checkbox hover handle must contain f32");
                }
                Some(_) => {
                    cx.cancel_animation(handle);
                    self.hover_retiring = None;
                }
                None => {}
            }
        }

        let previous = self.hover_t;

        if let Some(handle) = self.hover_anim {
            self.hover_t = match cx.sample_animation::<f32>(handle) {
                Some(AnimationSample::Active(value)) => value,
                Some(AnimationSample::Completed(value)) => {
                    self.hover_anim = None;
                    value
                }
                Some(AnimationSample::Cancelled) => {
                    self.hover_anim = None;
                    self.hover_t
                }
                Some(AnimationSample::Missing) => {
                    self.hover_anim = None;
                    self.hover_target
                }
                None => {
                    self.hover_anim = None;
                    self.hover_retiring = Some(handle);
                    self.hover_target
                }
                Some(AnimationSample::TypeMismatch) => {
                    panic!("Checkbox hover handle must contain f32");
                }
            };
        }

        if self.hover_t != previous {
            cx.invalidate_paint();
        }

        if let Some(handle) = self.check_retiring {
            match cx.sample_animation::<f32>(handle) {
                Some(AnimationSample::TypeMismatch) => {
                    panic!("Checkbox check handle must contain f32");
                }
                Some(_) => {
                    cx.cancel_animation(handle);
                    self.check_retiring = None;
                }
                None => {}
            }
        }

        let endpoint = if self.value.active() {
            self.check_target
        } else if self.value.marked() {
            1.0
        } else {
            0.0
        };

        let previous = self.check_t;

        if let Some(handle) = self.check_anim {
            self.check_t = match cx.sample_animation::<f32>(handle) {
                Some(AnimationSample::Active(value)) => value,
                Some(AnimationSample::Completed(value)) => {
                    self.check_anim = None;
                    value
                }
                Some(AnimationSample::Cancelled) => {
                    self.check_anim = None;
                    endpoint
                }
                Some(AnimationSample::Missing) => {
                    self.check_anim = None;
                    endpoint
                }
                None => {
                    self.check_anim = None;
                    self.check_retiring = Some(handle);
                    endpoint
                }
                Some(AnimationSample::TypeMismatch) => {
                    panic!("Checkbox check handle must contain f32");
                }
            };
        }

        if self.check_anim.is_none() && !self.value.active() {
            self.check_target = endpoint;
            self.check_t = endpoint;
        }

        if self.check_t != previous {
            cx.invalidate_paint();
        }
    }

    pub(super) fn on_focus(&mut self, _cx: &mut EventContext) {
        self.reduce_event(CheckboxEvent::FocusGain);
    }

    pub(super) fn on_blur(&mut self, cx: &mut EventContext) {
        self.settle_active_press(cx);
        self.reduce_event(CheckboxEvent::FocusLoss);
    }

    pub(super) fn on_pointer_capture_cancel(
        &mut self,
        cx: &mut EventContext,
        _pointer: crate::core::event::PointerId,
        _reason: crate::core::event::CancellationReason,
    ) {
        self.settle_active_press(cx);
    }

    pub(super) fn accepts_keyboard_activation(&self) -> bool {
        !self.value.disabled()
    }

    pub(super) fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
        // The routing owner supplies activation admission. Aggregate press pairing
        // only consumes that admitted identity; it never emits on release.
        if !self.value.begin_keyboard_press(cx) {
            return;
        }
        let result = self.reduce_event(CheckboxEvent::Activate);

        // Snap press visual (KeyUp handler will clear it)
        self.retire_press(cx);
        self.press_t.set(1.0);
        self.press_anim.set(None);

        // Snap check visual to match new state
        let target = if self.value.marked() { 1.0 } else { 0.0 };
        self.snap_check_to(cx, target);

        if result.is_some() {
            cx.invalidate_paint();
        }
    }

    pub(super) fn on_hover_enter(&mut self, cx: &mut EventContext) {
        if self.value.disabled() {
            return;
        }

        self.animate_hover(cx, 1.0, Easing::EaseOut);
    }

    pub(super) fn on_hover_leave(&mut self, cx: &mut EventContext) {
        if self.value.active() {
            self.pin_hover_visual(cx);
            return;
        }

        self.animate_hover(cx, 0.0, Easing::EaseIn);
    }

    pub(super) fn on_mount(&mut self) {
        self.value.retire_keyboard_press();
        self.paint_dirty = false;
        self.hover_t = 0.0;
        self.hover_target = 0.0;
        self.hover_anim = None;
        self.hover_retiring = None;
        self.press_t.set(0.0);
        self.press_anim.set(None);
        self.press_retiring = None;
        self.check_t = if self.value.marked() { 1.0 } else { 0.0 };
        self.check_target = self.check_t;
        self.check_anim = None;
        self.check_retiring = None;
    }

    pub(super) fn debug_type_name(&self) -> &'static str {
        P::TYPE_NAME
    }
}

// Only mechanical forwarding: the common storage is not another Widget.
macro_rules! forward_check_widget {
    ($name:ident) => {
        impl WidgetDowncast for $name {
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }
            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                self
            }
        }
        impl Widget for $name {
            fn theme_change_requires_layout(&self, previous: &crate::core::theme::Theme, next: &crate::core::theme::Theme) -> bool {
                self.control.theme_change_requires_layout(previous, next)
            }

            fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
                self.control.layout(cx, constraints, _children)
            }

            fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
                self.control.paint(cx, rect, _children)
            }

            fn id(&self) -> WidgetInternalId {
                self.control.id()
            }

            fn hit_testable(&self) -> bool {
                self.control.hit_testable()
            }

            fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
                self.control.handle_event(cx, event, phase)
            }

            fn focusable(&self) -> bool {
                self.control.focusable()
            }

            fn touch_target(&self, hit: crate::core::event::TouchHit) -> Option<crate::core::event::TouchTarget> {
                self.control.touch_target(hit)
            }

            fn on_touch_tap(&mut self, cx: &mut EventContext, _tap: crate::core::event::TouchTap) -> bool {
                self.control.on_touch_tap(cx, _tap)
            }

            fn needs_animation(&self) -> bool {
                self.control.needs_animation()
            }

            fn needs_update(&self) -> bool {
                self.control.needs_update()
            }

            fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
                self.control.update(_dt, cx)
            }

            fn on_focus(&mut self, _cx: &mut EventContext) {
                self.control.on_focus(_cx)
            }

            fn on_blur(&mut self, cx: &mut EventContext) {
                self.control.on_blur(cx)
            }

            fn on_pointer_capture_cancel(
                &mut self,
                cx: &mut EventContext,
                _pointer: crate::core::event::PointerId,
                _reason: crate::core::event::CancellationReason,
            ) {
                self.control.on_pointer_capture_cancel(cx, _pointer, _reason)
            }

            fn accepts_keyboard_activation(&self) -> bool {
                self.control.accepts_keyboard_activation()
            }

            fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
                self.control.on_keyboard_activate(cx)
            }

            fn on_hover_enter(&mut self, cx: &mut EventContext) {
                self.control.on_hover_enter(cx)
            }

            fn on_hover_leave(&mut self, cx: &mut EventContext) {
                self.control.on_hover_leave(cx)
            }

            fn on_mount(&mut self) {
                self.control.on_mount()
            }

            fn debug_type_name(&self) -> &'static str {
                self.control.debug_type_name()
            }
        }
    };
}
pub(super) use forward_check_widget;
