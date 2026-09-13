// SPEC-HAL-011: Button (Interactive Control)
// SPEC-HAL-021: Hover animation support

use std::cell::Cell;

use crate::core::animation::{Animation, Easing, TransitionHandle};
use crate::core::event::{Event, EventPhase, PointerButton, PointerEventKind};
use crate::core::layout::{
    Borders, Constraints, LayoutResult, Margins, Padding, compute_box_model, shrink_constraints,
};
use crate::core::math::{RectF, Size, snap_to_physical};
use crate::core::paint::{LAYER_CONTENT, LAYER_FOCUS, RoundedCorners};
use crate::core::scene_identity::SceneNodeKey;
use crate::core::text_engine::{compute_control_text_baseline_y, draw_text_debug_overlay};
use crate::core::theme::{ControlChromeCategory, ControlChromeState, ControlValidationState};
use crate::core::widget::WidgetDowncast;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget};
use crate::core::widget_tree::NodeId;
use crate::model::form_binder::{BindingKey, ChangeWriter};
use crate::utils::id::WidgetInternalId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonState {
    Normal,
    Hovered,
    Pressed,
}

/// Interactive button widget with state machine
pub struct Button {
    id: WidgetInternalId,
    /// Child Label node (canonical pattern). `None` when constructed
    /// standalone via `Button::with_text` for SPEC-HAL-319 composition.
    pub child: Option<NodeId>,
    /// SPEC-HAL-319: Direct label text for standalone construction
    /// (no child node). Used by the agent widget factory which has no
    /// access to a tree to mount a Label child.
    pub text: Option<String>,
    /// Explicit padding override. None = use theme geometry tokens.
    /// Set via `.with_padding()` for per-instance customization.
    pub padding: Option<Padding>,
    pub state: ButtonState,
    pub on_click: Option<Box<dyn FnMut()>>,
    /// SPEC-HAL-141: Layout-computed bounds for hit-testing.
    /// NOT authoritative geometry - WidgetNode owns that.
    /// Written: layout phase only. Read: event handlers.
    pub layout_bounds: Size,
    /// SPEC-HAL-038: Whether this button currently has keyboard focus
    focused: bool,
    /// SPEC-HAL-021: Cached hover animation value [0.0, 1.0]
    /// Uses Cell for interior mutability during paint (SPEC-HAL-021 value consumption)
    /// Exposed for testing.
    pub hover_t: Cell<f32>,
    /// SPEC-HAL-021: Handle to active hover animation (if any)
    /// Uses Cell for interior mutability during paint (to clear finished animations)
    /// Exposed for testing.
    pub hover_anim: Cell<Option<TransitionHandle>>,
    /// SPEC-HAL-021-A: Cached pressed animation value [0.0, 1.0]
    /// Visual-only, no semantic coupling. Exposed for testing.
    pub pressed_t: Cell<f32>,
    /// SPEC-HAL-021-A: Handle to active pressed animation (if any)
    /// Exposed for testing.
    pub pressed_anim: Cell<Option<TransitionHandle>>,
    /// SPEC-HAL-038 Stage 6 / SPEC-HAL-021-A: Active during the keyboard
    /// activation press-pulse window. Drives the unified visual press
    /// feedback (bg_color, gradient stops, sculpting inversion) alongside
    /// `state == ButtonState::Pressed`. `state` itself cannot be mutated
    /// from paint (no Cell, paint has only &self), so this flag captures
    /// the transient press-visual intent and is cleared by paint when
    /// `pressed_anim` completes. Mouse activation does not use this flag —
    /// it engages `state = ButtonState::Pressed` directly.
    pub keyboard_pulse_active: Cell<bool>,
    focus_t: Cell<f32>,
    focus_anim: Cell<Option<TransitionHandle>>,
    /// SPEC-HAL-207: Binding for click emission via ChangeWriter.
    binding: Option<(BindingKey, ChangeWriter)>,
}

impl Button {
    pub fn new(child: NodeId) -> Self {
        Self {
            id: WidgetInternalId::new(),
            child: Some(child),
            text: None,
            // None = use theme.geometry.button.padding_x/padding_y
            padding: None,
            state: ButtonState::Normal,
            on_click: None,
            layout_bounds: Size::zero(),
            focused: false,
            hover_t: Cell::new(0.0),
            hover_anim: Cell::new(None),
            pressed_t: Cell::new(0.0),
            pressed_anim: Cell::new(None),
            keyboard_pulse_active: Cell::new(false),
            focus_t: Cell::new(0.0),
            focus_anim: Cell::new(None),
            binding: None,
        }
    }

    /// SPEC-HAL-319: Standalone constructor for runtime composition.
    /// No child node — text is rendered directly from the stored String.
    pub fn with_text(text: impl Into<String>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            child: None,
            text: Some(text.into()),
            padding: None,
            state: ButtonState::Normal,
            on_click: None,
            layout_bounds: Size::zero(),
            focused: false,
            hover_t: Cell::new(0.0),
            hover_anim: Cell::new(None),
            pressed_t: Cell::new(0.0),
            pressed_anim: Cell::new(None),
            keyboard_pulse_active: Cell::new(false),
            focus_t: Cell::new(0.0),
            focus_anim: Cell::new(None),
            binding: None,
        }
    }

    pub fn with_padding(mut self, padding: f32) -> Self {
        self.padding = Some(Padding::all(padding));
        self
    }

    pub fn on_click<F>(mut self, callback: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_click = Some(Box::new(callback));
        self
    }

    /// SPEC-HAL-207: Configure binding for click emission.
    /// On each click, emits `true` via ChangeWriter::set_bool.
    pub fn set_binding(&mut self, key: &str, writer: ChangeWriter) -> &mut Self {
        let binding_key = writer.intern(key);
        self.binding = Some((binding_key, writer));
        self
    }

    pub fn with_binding(mut self, key: &str, writer: ChangeWriter) -> Self {
        self.set_binding(key, writer);
        self
    }
}

impl WidgetDowncast for Button {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Button {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // INV-GEOM-SYNC-BUTTON: Theme geometry sync (CANONICAL LOCATION)
        // Use explicit padding override if set, otherwise consume theme geometry tokens.
        let padding = self.padding.unwrap_or_else(|| {
            Padding::symmetric(
                cx.theme.geometry.button.padding_x,
                cx.theme.geometry.button.padding_y,
            )
        });

        // SPEC-HAL-010: Use canonical box model
        let child_constraints =
            shrink_constraints(constraints, Margins::zero(), Borders::none(), padding);

        let child_size = if let Some(child_id) = self.child {
            // SPEC-HAL-026 §8: descend via cx.layout_child. Engine handles
            // dirty-bit clear, pre_layout, deferred_wiring, current_node,
            // cached_size, last_constraints, layout_epoch. Missing-child
            // structural corruption surfaces as the engine's INV-ZERO-2 panic.
            let size = cx.layout_child(child_id, child_constraints);

            // Disable child Label painting — Button handles text rendering
            // with centering. Mutates the restored widget through the tree.
            if let Some(node) = cx.tree.node_mut(child_id) {
                node.widget.set_paint_disabled(true);
            }

            // SPEC-HAL-010: Compute box model and position child
            let box_model = compute_box_model(size, Margins::zero(), Borders::none(), padding);
            let new_rect = RectF::new(
                box_model.content_offset.0,
                box_model.content_offset.1,
                size.width,
                size.height,
            );
            cx.set_child_rect(child_id, new_rect);

            size
        } else {
            // SPEC-HAL-319: Standalone button (no child) — size from stored text.
            let font_size = cx.theme.typography.font_size;
            let line_height = cx.theme.typography.line_height;
            if let Some(ref text) = self.text {
                let run = cx.text_engine.shape(text, font_size);
                Size::new(run.width.max(40.0), line_height)
            } else {
                Size::new(40.0, line_height)
            }
        };

        // SPEC-HAL-010: Final size from box model
        let box_model = compute_box_model(child_size, Margins::zero(), Borders::none(), padding);
        self.layout_bounds = box_model.size;
        // SPEC-HAL-086 Stage 2: Return LayoutResult (no overflow)
        LayoutResult::fit(box_model.size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // SPEC-HAL-083 Phase-1: Derive stable scene key from widget ID.
        // Button opts in to identity plumbing for demonstration.
        let key = SceneNodeKey::from(self.id.0);
        cx.with_scene_key(key, |cx| {
            // SPEC-HAL-146: Open paint-mutation allow window for animation state updates
            {
                let _allow = crate::core::rect_authority::AllowPaintMutationGuard::enter();
                crate::core::rect_authority::assert_paint_mutation_authorized(
                    "Button::paint: hover_t/pressed_t",
                );

                // SPEC-HAL-021: Consume animation value and update cached hover_t
                if let Some(handle) = self.hover_anim.get() {
                    if let Some(value) = cx.get_animation::<f32>(handle) {
                        // Animation in progress: update cached value
                        self.hover_t.set(value);
                    } else {
                        // Animation completed: clear handle, keep final hover_t
                        self.hover_anim.set(None);
                    }
                }

                // SPEC-HAL-021-A: Consume pressed animation value.
                // Mouse and keyboard paths use identical animation
                // mechanics — the only difference is which event handler
                // owns keyboard_pulse_active. Paint does NOT clear the
                // flag; on_keyboard_activate (KeyDown) sets it, KeyUp
                // (handle_event) and on_blur (cancellation) clear it.
                if let Some(handle) = self.pressed_anim.get() {
                    if let Some(value) = cx.get_animation::<f32>(handle) {
                        self.pressed_t.set(value);
                    } else {
                        self.pressed_anim.set(None);
                    }
                }

                // Consume focus animation
                if let Some(handle) = self.focus_anim.get() {
                    if let Some(value) = cx.get_animation::<f32>(handle) {
                        self.focus_t.set(value);
                    } else {
                        self.focus_anim.set(None);
                    }
                }
            }

            // SPEC-HAL-011 Section 3.6 + SPEC-HAL-038 Stage 6: Unified visual
            // press selector. Mouse engages state==Pressed; keyboard engages
            // keyboard_pulse_active. Either contributes the same visual.
            let visual_pressed =
                self.state == ButtonState::Pressed || self.keyboard_pulse_active.get();

            {
                let chrome_state = if visual_pressed {
                    ControlChromeState::Pressed
                } else if self.state == ButtonState::Hovered {
                    ControlChromeState::Hovered
                } else {
                    ControlChromeState::Idle
                };
                let chrome = cx.theme.control_chrome(
                    ControlChromeCategory::RaisedClickable,
                    chrome_state,
                    ControlValidationState::Neutral,
                );
                let bg_color = chrome.fill.unwrap_or(cx.theme.colors.controls.background);
                let radius = cx.theme.chrome_radius(
                    ControlChromeCategory::RaisedClickable,
                    cx.theme.geometry.button.radius,
                    false,
                );

                // SPEC-HAL-332: raised controls use solid tonal fills and a
                // token hairline border. No gradient, glow, or sculpted bevel.
                let scale = cx.scale_factor;
                let one_px = cx.one_px();
                let bx = snap_to_physical(rect.x, scale);
                let by = snap_to_physical(rect.y, scale);
                let br = snap_to_physical(rect.x + rect.width, scale);
                let bb = snap_to_physical(rect.y + rect.height, scale);
                let bw = br - bx;
                let bh = bb - by;
                let snapped_rect = RectF::new(bx, by, bw, bh);

                cx.scene.push_rounded_rect(
                    snapped_rect,
                    bg_color,
                    RoundedCorners::uniform(radius),
                    2,
                    cx.scene_key,
                );
                cx.scene.push_border_rounded_rect(
                    snapped_rect,
                    chrome.border_color,
                    one_px,
                    RoundedCorners::uniform(radius),
                    3,
                    None,
                );

                // Focus = shared hairline ring, no glow.
                let focus_alpha = self.focus_t.get();
                if focus_alpha > 0.001 {
                    let focus_chrome = cx.theme.control_chrome(
                        ControlChromeCategory::RaisedClickable,
                        if visual_pressed {
                            ControlChromeState::Captured
                        } else {
                            ControlChromeState::Focused
                        },
                        ControlValidationState::Neutral,
                    );
                    cx.scene.push_border_rounded_rect(
                        snapped_rect,
                        focus_chrome.focus_color.with_alpha(focus_alpha),
                        focus_chrome.focus_width,
                        RoundedCorners::uniform(radius),
                        LAYER_FOCUS,
                        None,
                    );
                }
            }

            // Paint text with proper vertical centering
            // Source priority: standalone text → child Label's text_info
            let label_text: Option<(String, f32)> = if let Some(ref text) = self.text {
                Some((text.clone(), cx.theme.typography.font_size))
            } else if let Some(child_id) = self.child {
                cx.tree.node(child_id).and_then(|node| {
                    node.widget
                        .text_info()
                        .map(|(t, fs, _)| (t.to_string(), fs))
                })
            } else {
                None
            };

            if let Some((text, font_size)) = label_text {
                // Shape text first to get accurate dimensions
                let run = cx.text_engine.shape(&text, font_size);

                // Horizontal centering
                let horizontal_offset = (rect.width - run.width) * 0.5;
                let label_x = rect.x + horizontal_offset;

                // SPEC-HAL-092 Section 8A: Use baseline-anchored text placement
                // INV-TYPO-CTRL-1: Control text uses actual font metrics, not line_height
                // INV-TYPO-CTRL-2: Glyphs must be fully contained within control bounds
                let metrics = cx.text_engine.font_metrics(font_size);
                let baseline_y = rect.y
                    + compute_control_text_baseline_y(
                        rect.height,
                        metrics.ascent,
                        metrics.descent,
                        cx.theme.typography.baseline_offset,
                    );
                // draw() takes top-of-text-box, so subtract ascent from baseline
                let label_y = baseline_y - metrics.ascent;

                // Use controls.text for proper contrast (ignores label's color)
                let text_color = cx.theme.colors.controls.text;
                cx.text_engine.draw(
                    &run,
                    label_x,
                    label_y,
                    text_color,
                    LAYER_CONTENT + 2,
                    cx.scene,
                );

                // Visual truth probe: draw debug overlay when HALCYON_TEXT_DEBUG=1
                draw_text_debug_overlay(cx.scene, rect, label_y, baseline_y, &metrics, 100);
            }
            // Note: Child Label traversal paint will be skipped since we painted it here
        });
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // SPEC-HAL-011 Section 3.6: Full state machine with pointer capture
        // Cancellation semantics: click fires only if pointer is inside on Up

        // Only handle events in Target phase
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Pointer(pe) => match pe.kind {
                // Treat DoubleClick/TripleClick same as Down for buttons.
                // Multi-click semantics are only relevant for text selection, not button activation.
                PointerEventKind::Down
                | PointerEventKind::DoubleClick
                | PointerEventKind::TripleClick => {
                    // Only react to primary (left) button
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }

                    // SPEC-HAL-011: On PointerDown inside rect → Pressed + capture
                    tracing::info!("Button {:?}: PointerDown at {:?}", self.id.0, pe.global_pos);
                    self.state = ButtonState::Pressed;
                    if let Some(button) = pe.button {
                        cx.capture_pointer(button);
                    }

                    // SPEC-HAL-021-A: Start pressed-in visual transition (visual only)
                    let anim = Animation {
                        from: self.pressed_t.get(),
                        to: 1.0,
                        duration: 0.035, // ~35ms for snappy tactile response
                        easing: Easing::EaseOut,
                    };
                    // PRE-STAGE-8 FIX: When animation unavailable, set value directly.
                    if let Some(handle) = cx.start_animation(anim) {
                        self.pressed_anim.set(Some(handle));
                    } else {
                        self.pressed_t.set(1.0);
                        self.pressed_anim.set(None);
                    }

                    true
                }
                PointerEventKind::Move => {
                    // SPEC-HAL-038 Stage 7: Hover state now handled by on_hover_enter/leave
                    // During pointer capture: update visual state based on position (for feedback)
                    if self.state == ButtonState::Pressed {
                        let (local_x, local_y) = pe.local_pos;
                        let inside = local_x >= 0.0
                            && local_x <= self.layout_bounds.width
                            && local_y >= 0.0
                            && local_y <= self.layout_bounds.height;

                        tracing::debug!(
                            "Button {:?}: Move during press, local=({:.1}, {:.1}), inside={}",
                            self.id.0,
                            local_x,
                            local_y,
                            inside
                        );

                        // Visual feedback: show pressed state only when inside
                        if inside {
                            self.state = ButtonState::Pressed;
                        } else {
                            self.state = ButtonState::Normal;
                            // SPEC-HAL-021-A: Clear pressed visual when leaving bounds
                            let anim = Animation {
                                from: self.pressed_t.get(),
                                to: 0.0,
                                duration: 0.06, // Quick fade, ≤100ms
                                easing: Easing::EaseIn,
                            };
                            // PRE-STAGE-8 FIX: When animation unavailable, set value directly.
                            if let Some(handle) = cx.start_animation(anim) {
                                self.pressed_anim.set(Some(handle));
                            } else {
                                self.pressed_t.set(0.0);
                                self.pressed_anim.set(None);
                            }
                        }

                        return true; // Consume while captured
                    }
                    false // Not captured, let hover lifecycle handle it
                }
                PointerEventKind::Up => {
                    // Only react to primary (left) button
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }

                    // SPEC-HAL-011: On PointerUp → check if inside for click
                    // Router auto-releases capture after Up, so we don't call release_pointer()

                    // Check if pointer is inside bounds at release time
                    let (local_x, local_y) = pe.local_pos;
                    let inside = local_x >= 0.0
                        && local_x <= self.layout_bounds.width
                        && local_y >= 0.0
                        && local_y <= self.layout_bounds.height;

                    tracing::info!(
                        "Button {:?}: PointerUp at local=({:.1}, {:.1}), inside={}, was_pressed={}",
                        self.id.0,
                        local_x,
                        local_y,
                        inside,
                        self.state == ButtonState::Pressed
                    );

                    // Fire callback only if released inside (cancellation semantics)
                    if inside {
                        tracing::info!("Button {:?}: Firing click callback", self.id.0);
                        if let Some(callback) = &mut self.on_click {
                            callback();
                        }
                        // SPEC-HAL-207: Emit via FormBinder binding
                        if let Some((key, writer)) = &self.binding {
                            writer.set_bool(*key, true);
                        }
                    } else {
                        tracing::info!(
                            "Button {:?}: Click cancelled (released outside)",
                            self.id.0
                        );
                    }

                    // Always reset to Normal on Up
                    self.state = ButtonState::Normal;

                    // SPEC-HAL-021-A: Start pressed-out visual transition
                    let anim = Animation {
                        from: self.pressed_t.get(),
                        to: 0.0,
                        duration: 0.08, // ≤100ms per spec
                        easing: Easing::EaseIn,
                    };
                    // PRE-STAGE-8 FIX: When animation unavailable, set value directly.
                    if let Some(handle) = cx.start_animation(anim) {
                        self.pressed_anim.set(Some(handle));
                    } else {
                        self.pressed_t.set(0.0);
                        self.pressed_anim.set(None);
                    }

                    true
                }
                _ => false,
            },
            // SPEC-HAL-038 Stage 6 + SPEC-HAL-021-A: Paired keyboard release
            // matching mouse PointerUp. KeyUp clears the press visual,
            // animates pressed_t 1→0 in 80ms (identical to mouse Up), and
            // fires on_click — identical semantics to PointerUp inside.
            Event::Key(ke) if !ke.is_down => {
                use crate::core::event::KeyCode;
                // Match all activation keys: hard Enter/Space plus the
                // Navigation-mode Enter alias 'i'. The framework's
                // KeyDown 'i'→Enter translation in route_input_event
                // does NOT apply to KeyUp (the KeyUp handler dispatches
                // raw key_code), so we accept KeyCode::Character('i')
                // here directly.
                let is_activation_key = matches!(
                    ke.key_code,
                    KeyCode::Enter | KeyCode::Space | KeyCode::Character('i')
                );
                if !is_activation_key {
                    return false;
                }
                // Only release if we engaged the press in on_keyboard_activate.
                // Without this guard, an unrelated KeyUp for the focused
                // widget (e.g., Tab release after focus moved here) could
                // fire on_click spuriously.
                if !self.keyboard_pulse_active.get() {
                    return false;
                }
                self.keyboard_pulse_active.set(false);

                // SPEC-HAL-021-A: Mirror mouse PointerUp press-out animation
                // (80ms EaseIn, pressed_t 1→0).
                let anim = Animation {
                    from: self.pressed_t.get(),
                    to: 0.0,
                    duration: 0.08,
                    easing: Easing::EaseIn,
                };
                if let Some(handle) = cx.start_animation(anim) {
                    self.pressed_anim.set(Some(handle));
                } else {
                    self.pressed_t.set(0.0);
                    self.pressed_anim.set(None);
                }

                // SPEC-HAL-011: Fire on_click — matches mouse PointerUp inside.
                tracing::info!("Button {:?}: keyboard release -> firing click", self.id.0);
                if let Some(callback) = &mut self.on_click {
                    callback();
                }
                // SPEC-HAL-207: Emit via FormBinder binding.
                if let Some((key, writer)) = &self.binding {
                    writer.set_bool(*key, true);
                }
                true
            }
            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    // ========================================================================
    // SPEC-HAL-038: Focus System
    // ========================================================================

    fn focusable(&self) -> bool {
        true
    }

    fn on_focus(&mut self, cx: &mut EventContext) {
        self.focused = true;
        tracing::debug!("Button {:?}: gained focus", self.id.0);
        let anim = Animation {
            from: self.focus_t.get(),
            to: 1.0,
            duration: 0.08,
            easing: Easing::EaseOut,
        };
        if let Some(handle) = cx.start_animation(anim) {
            self.focus_anim.set(Some(handle));
        } else {
            self.focus_t.set(1.0);
            self.focus_anim.set(None);
        }
    }

    fn on_blur(&mut self, cx: &mut EventContext) {
        self.focused = false;
        tracing::debug!("Button {:?}: lost focus", self.id.0);

        // SPEC-HAL-038 Stage 6: Cancel keyboard press if focus is lost
        // while a key is held. Mirrors mouse "release outside" semantics
        // — no click fires, visual returns to normal. Without this,
        // keyboard_pulse_active and pressed_t would remain at 1.0
        // forever once focus moved away mid-press.
        if self.keyboard_pulse_active.get() {
            self.keyboard_pulse_active.set(false);
            let release_anim = Animation {
                from: self.pressed_t.get(),
                to: 0.0,
                duration: 0.08,
                easing: Easing::EaseIn,
            };
            if let Some(handle) = cx.start_animation(release_anim) {
                self.pressed_anim.set(Some(handle));
            } else {
                self.pressed_t.set(0.0);
                self.pressed_anim.set(None);
            }
        }

        let anim = Animation {
            from: self.focus_t.get(),
            to: 0.0,
            duration: 0.08,
            easing: Easing::EaseIn,
        };
        if let Some(handle) = cx.start_animation(anim) {
            self.focus_anim.set(Some(handle));
        } else {
            self.focus_t.set(0.0);
            self.focus_anim.set(None);
        }
    }

    // ========================================================================
    // SPEC-HAL-038 Stage 6: Keyboard Activation
    // ========================================================================

    fn accepts_keyboard_activation(&self) -> bool {
        true
    }

    fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
        // SPEC-HAL-038 Stage 6 + SPEC-HAL-021-A: Paired keyboard press matching
        // mouse Down/Up. KeyDown engages the press visual (held); the paired
        // KeyUp event in handle_event releases the press and fires on_click.
        // Identical semantics to PointerDown→PointerUp.
        //
        // Autorepeat guard: the framework fires on_keyboard_activate repeatedly
        // while the key is held (KeyDown autorepeat for Enter/Space, TextInput
        // autorepeat for 'i'). Subsequent invocations while the press is
        // already engaged are no-ops — the visual stays held without
        // re-triggering the press-in animation.
        if self.keyboard_pulse_active.get() {
            return;
        }
        tracing::info!("Button {:?}: keyboard press-down", self.id.0);
        self.keyboard_pulse_active.set(true);

        // SPEC-HAL-021-A: Mirror mouse PointerDown press-in animation
        // (35ms EaseOut, pressed_t 0→1). After completion pressed_t stays
        // at 1.0 (held) — paint's pressed_anim consumption no longer
        // auto-clears keyboard_pulse_active.
        let anim = Animation {
            from: self.pressed_t.get(),
            to: 1.0,
            duration: 0.035,
            easing: Easing::EaseOut,
        };
        if let Some(handle) = cx.start_animation(anim) {
            self.pressed_anim.set(Some(handle));
        } else {
            self.pressed_t.set(1.0);
            self.pressed_anim.set(None);
        }
    }

    // ========================================================================
    // SPEC-HAL-038 Stage 7: Hover Lifecycle
    // SPEC-HAL-021: Hover animation integration
    // ========================================================================

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        // Only enter hover if not currently pressed (pressed state takes priority)
        if self.state != ButtonState::Pressed {
            tracing::debug!("Button {:?}: hover enter", self.id.0);
            self.state = ButtonState::Hovered;

            // SPEC-HAL-021 Stage 2.5: Start hover fade-in animation
            // start_animation returns Option - may be None if animation unavailable
            let anim = Animation {
                from: self.hover_t.get(),
                to: 1.0,
                duration: 0.12,
                easing: Easing::EaseOut,
            };
            // PRE-STAGE-8 FIX: When animation unavailable, set value directly.
            // Without this, hover_t could stay at 0 forever if capability is None.
            if let Some(handle) = cx.start_animation(anim) {
                self.hover_anim.set(Some(handle));
            } else {
                // No animation capability - snap to target immediately
                self.hover_t.set(1.0);
                self.hover_anim.set(None);
            }
        }
    }

    fn on_hover_leave(&mut self, _cx: &mut EventContext) {
        if self.state != ButtonState::Pressed {
            self.state = ButtonState::Normal;
            self.hover_t.set(0.0);
            self.hover_anim.set(None);
        }
    }

    // ========================================================================
    // SPEC-HAL-021 Stage 7: Mount-Time Animation Reset
    // ANIM-INV-10: All animation-backed visual state MUST be initialized
    // to neutral values at widget mount time.
    // ========================================================================

    fn on_mount(&mut self) {
        // Reset all animation caches to neutral (zero) values.
        // This ensures no visual contamination from prior state or
        // uninitialized memory on first paint.
        self.hover_t.set(0.0);
        self.hover_anim.set(None);
        self.pressed_t.set(0.0);
        self.pressed_anim.set(None);
        self.keyboard_pulse_active.set(false);
        self.focus_t.set(0.0);
        self.focus_anim.set(None);
    }

    fn debug_type_name(&self) -> &'static str {
        "Button"
    }
}
