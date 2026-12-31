//! Checkbox semantic reduction, ordinary input and owned label presentation.
//!
//! SPEC-HAL-111 governs the binary value and local transients; SPEC-HAL-208
//! keeps the optional label within this control. Framework focus, capture and
//! qualified activation retain their existing routing owners.

use std::cell::Cell;

mod aggregate;
mod binary;
mod control;
pub(super) mod visual;
pub use aggregate::{AggregateCheckbox, AggregateSummary, AggregateSummaryError};

#[cfg(test)]
use crate::core::paint::LAYER_FOCUS;
use crate::{
    core::{
        animation::{Animation, AnimationSample, Easing, TransitionHandle},
        event::{Event, EventPhase, KeyCode, KeyEvent, PointerButton, PointerEvent, PointerEventKind, PointerType},
        layout::{Constraints, LayoutResult},
        math::{Point, RectF, Size, snap_to_physical},
        paint::{Color, LAYER_CONTENT, LuminousContourAppearance, LuminousContourFronts, RoundedCorners, ZIndex},
        text_engine::compute_control_text_baseline_y,
        theme::InsetSurfaceRecipe,
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::form_binder::{BindingKey, ChangeWriter},
    utils::id::WidgetInternalId,
};

/// Paint the ordinary stock indicator at the caller's existing indicator geometry.
pub(super) fn paint_binary_indicator(cx: &mut PaintContext, rect: RectF, radius: f32, recipe: &InsetSurfaceRecipe, layer: ZIndex) {
    paint_binary_indicator_with_theme(cx.theme, cx, rect, radius, recipe, layer);
}

pub(super) fn paint_binary_indicator_with_theme(
    theme: &crate::core::theme::Theme,
    cx: &mut PaintContext,
    rect: RectF,
    radius: f32,
    recipe: &InsetSurfaceRecipe,
    layer: ZIndex,
) {
    let scale = cx.scale_factor;
    let left = snap_to_physical(rect.x, scale);
    let top = snap_to_physical(rect.y, scale);
    let width = snap_to_physical(rect.right(), scale) - left;
    let height = snap_to_physical(rect.bottom(), scale) - top;
    let extent = width.min(height);

    if extent <= 0.0 {
        return;
    }

    let radius = radius.min(extent * 0.5);
    let pixel = theme.geometry.checkbox.border_thickness;
    cx.scene
        .push_rounded_rect(RectF::new(left, top, width, height), recipe.edge, RoundedCorners::uniform(radius), layer, cx.scene_key);

    for (index, gradient) in [&recipe.inner_edge, &recipe.face].into_iter().enumerate() {
        let inset = pixel * (index as f32 + 1.0);
        if extent > 2.0 * inset {
            cx.scene.push_gradient_rect(
                RectF::new(left + inset, top + inset, width - 2.0 * inset, height - 2.0 * inset),
                (radius - inset).max(0.0),
                gradient,
                layer + index as ZIndex + 1,
                None,
            );
        }
    }
}

/// Paint an accepted data Boolean at its endpoint, without an editor or animation.
pub(crate) fn paint_cell_indicator(cx: &mut PaintContext, rect: RectF, checked: bool, disabled: bool) {
    visual::CheckboxVisual {
        label: None,
        checked,
        disabled,
        check_t: if checked { 1.0 } else { 0.0 },
        hover_t: 0.0,
        press: 0.0,
        focus_cue: false,
        captured: false,
        integrated: true,
    }
    .paint(cx.theme, cx, rect);
}

// ============================================================================
// Core Reducer (SPEC-HAL-111 Stage 7 + Stage 8)
// ============================================================================

/// Writable semantic values for one Checkbox under SPEC-HAL-111.
///
/// Checked is the persistent value; focus and active press are local transients.
/// The default is unchecked, enabled, unfocused and inactive. This data does not
/// own framework domain focus or pointer capture, or validate external assignments.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckboxState {
    /// Persistent binary value, independent of focus and pressed presentation.
    pub checked: bool,

    /// Interaction override; the widget setter clears local focus and active state.
    pub disabled: bool,

    /// Local focus mirror, not authoritative framework FocusManager state.
    pub focused: bool,

    /// Transient armed press, independent of the committed checked value.
    pub active: bool,
}

/// Closed semantic event set reduced under SPEC-HAL-111.
///
/// Disabled state ignores every variant without mutation or emission.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CheckboxEvent {
    /// Toggle checked and clear active state, preserving focused state.
    Activate,

    /// Clear active state without changing checked or focused state.
    Cancel,

    /// Set the local focus mirror without changing checked or active state.
    FocusGain,

    /// Clear local focus and active state without changing checked.
    FocusLoss,
}

/// Apply one Checkbox semantic event synchronously to the borrowed state.
///
/// Returns `Some(new_checked)` when enabled `Activate` toggles the value. `None`
/// can still accompany focus or active changes. Disabled state is a strict no-op,
/// even for externally supplied inconsistent focus/active values; no validation
/// or normalization occurs. This core performs no raw input mapping, callback,
/// binding write, painting or scheduling.
pub fn reduce_checkbox(state: &mut CheckboxState, event: CheckboxEvent) -> Option<bool> {
    if control::reduce_interaction(state.disabled, &mut state.focused, &mut state.active, event) {
        state.checked = !state.checked;
        Some(state.checked)
    } else {
        None
    }
}

// ============================================================================
// Widget Shell (SPEC-HAL-111 + SPEC-HAL-208)
// ============================================================================

impl Default for CheckboxState {
    fn default() -> Self {
        Self {
            checked:  false,
            disabled: false,
            focused:  false,
            active:   false,
        }
    }
}

/// Binary control with an optional owned label and retained presentation.
///
/// Semantic events pass through [`reduce_checkbox`], then synchronously publish
/// actual toggle deltas through the callback and optional FormBinder binding.
/// The label is stored and painted by this widget under SPEC-HAL-208, not by a
/// child or sibling widget. Absent and present-empty labels remain distinct.
///
/// The default is an indicator-only, unchecked, enabled control with fresh widget
/// identity and no local focus or active press. Local state mirrors do not own
/// framework domain focus/capture. Ordinary [`Widget`] routing supplies qualified
/// input and animation access; [`Self::handle_event`] is a separate direct adapter.
pub struct Checkbox {
    control: control::Control<binary::BinaryPolicy>,
}
control::forward_check_widget!(Checkbox);

impl Checkbox {
    pub(crate) fn cell_editor_visual_facts(&self) -> crate::core::appearance::CellEditorVisualFacts {
        crate::core::appearance::CellEditorVisualFacts {
            disabled: self.control.value.state.disabled,
            hovered:  self.control.hover_target != 0.0,
        }
    }

    /// Create an unchecked, enabled indicator-only control with fresh widget identity.
    ///
    /// Uses [`CheckboxState::default`] with no label, callback, binding or playback.
    pub fn new() -> Self {
        Self {
            control: control::Control::new(binary::BinaryPolicy::new(false)),
        }
    }

    /// Create an indicator-only control with the supplied initial checked value.
    ///
    /// All other semantic values use [`CheckboxState::default`]. Widget identity
    /// is fresh, and check presentation starts at the matching settled endpoint
    /// without emitting a callback or binding value.
    pub fn checked(checked: bool) -> Self {
        Self {
            control: control::Control::new(binary::BinaryPolicy::new(checked)),
        }
    }

    /// Store an owned integrated label and return this control for builder chaining.
    ///
    /// Present empty text is distinct from an absent label. The existing managed
    /// hit region includes the measured indicator, gap and label as one control.
    pub fn with_label(mut self, text: impl Into<String>) -> Self {
        self.control.label = Some(text.into());
        self
    }

    /// Store or replace the owned label, including a present empty string.
    ///
    /// Stores text only; does not itself request layout or schedule a frame.
    pub fn set_label(&mut self, text: impl Into<String>) {
        self.control.label = Some(text.into());
    }

    /// Synchronize the checked value silently from an external value owner.
    ///
    /// Equal values are a no-op; no callback or binding output is emitted. During
    /// an active press the existing check target is preserved. Otherwise the new
    /// target is settled through ordinary Update, retaining displaced playback
    /// until cancellation is available. User toggles retain [`Self::on_semantic_event`].
    pub fn set_checked(&mut self, checked: bool) {
        if self.control.value.state.checked == checked {
            return;
        }

        self.control.value.state.checked = checked;

        if !self.control.value.state.active {
            self.control.check_target = if checked { 1.0 } else { 0.0 };
            if let Some(handle) = self.control.check_anim.take() {
                self.control.check_retiring = Some(handle);
            }
        }
    }

    /// Change disabled state without changing checked or emitting a toggle delta.
    ///
    /// An actual disable immediately clears only local focused/active state under
    /// SPEC-HAL-111 INV-F3/F5 and INV-D1–D4. Enabling does not restore it. Every real
    /// change queues ordinary Update paint invalidation; an equal request is a no-op.
    /// Framework focus/capture and existing animation custody remain unchanged.
    pub fn set_disabled(&mut self, disabled: bool) {
        if self.control.value.state.disabled == disabled {
            return;
        }

        self.control.value.state.disabled = disabled;

        if disabled {
            self.control.value.state.focused = false;
            self.control.value.state.active = false;
        }

        self.control.paint_dirty = true;
    }

    /// Return the current persistent checked value.
    pub fn is_checked(&self) -> bool {
        self.control.value.state.checked
    }

    #[cfg(test)]
    pub(crate) fn check_visual_progress_for_test(&self) -> f32 {
        self.control.check_t
    }

    #[cfg(test)]
    pub(crate) fn hover_visual_progress_for_test(&self) -> f32 {
        self.control.hover_t
    }

    #[cfg(test)]
    pub(crate) fn press_visual_progress_for_test(&self) -> f32 {
        self.control.press_t.get()
    }

    /// Return the current local disabled flag.
    pub fn is_disabled(&self) -> bool {
        self.control.value.state.disabled
    }

    /// Return the local focus mirror, not framework FocusManager authority.
    pub fn is_focused(&self) -> bool {
        self.control.value.state.focused
    }

    /// Replace the synchronous toggle callback and return this control.
    ///
    /// Enabled semantic activation invokes it with the new checked value before
    /// optional binding output. Silent setters and focus/cancel events do not.
    pub fn on_toggle_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(bool) + 'static,
    {
        self.control.value.on_toggle_changed = Some(Box::new(callback));
        self
    }

    /// Replace the callback used for synchronous semantic toggle deltas.
    ///
    /// Uses the same timing and value as [`Self::on_toggle_changed`].
    pub fn set_on_toggle_changed<F>(&mut self, callback: F)
    where
        F: FnMut(bool) + 'static,
    {
        self.control.value.on_toggle_changed = Some(Box::new(callback));
    }

    /// Replace the optional checked-value binding using the existing change writer.
    ///
    /// Interns `key` with `writer`; a semantic toggle writes the new bool after the
    /// callback. Installing the binding does not emit the currently checked value.
    pub fn set_binding(&mut self, key: &str, writer: ChangeWriter) {
        let binding_key = writer.intern(key);
        self.control.value.binding = Some((binding_key, writer));
    }

    /// Reduce one semantic event, then publish an actual checked-value delta.
    ///
    /// Enabled `Activate` returns `Some(new_checked)` and invokes the callback
    /// synchronously before optional binding output. `None` can still accompany
    /// transient state changes; disabled events are ignored. This method does
    /// not itself start an animation or invalidate retained paint.
    pub fn on_semantic_event(&mut self, event: CheckboxEvent) -> Option<bool> {
        self.control.reduce_event(event)
    }

    // ========================================================================
    // Input Mapping
    // ========================================================================

    /// Map direct pointer or key input into this control's semantic events.
    ///
    /// Mouse/pen primary Down inside `rect` focuses, toggles and arms once; Up
    /// cancels the active press without another toggle. Key Down Space/Enter
    /// activates when locally focused, and Escape cancels a local active press.
    /// Disabled controls return `false`; otherwise the result reports handling.
    ///
    /// This inherent adapter has no [`EventContext`]. It supplies no managed
    /// capture, touch qualification, framework keyboard activation or animation
    /// access. Those remain with the ordinary [`Widget`] routing implementation.
    pub fn handle_event(&mut self, event: &Event, rect: RectF) -> bool {
        if self.control.value.state.disabled {
            return false;
        }

        match event {
            Event::Pointer(ptr) => self.handle_pointer(ptr, rect),
            Event::Key(key) => self.handle_keyboard(key),
            _ => false,
        }
    }

    /// Handle pointer events.
    fn handle_pointer(&mut self, event: &PointerEvent, rect: RectF) -> bool {
        if !matches!(event.pointer_type, PointerType::Mouse | PointerType::Pen) || event.button != Some(PointerButton::Primary) {
            return false;
        }

        // Hit test: check if pointer is within bounds
        let x = event.local_pos.0;
        let y = event.local_pos.1;
        let in_bounds = x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height;

        match event.kind {
            PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick => {
                if self.control.value.state.active {
                    return true;
                }

                if in_bounds {
                    self.control.reduce_event(CheckboxEvent::FocusGain);
                    self.control.reduce_event(CheckboxEvent::Activate);
                    self.control.value.state.active = true; // Set active for visual feedback
                    true
                } else {
                    false
                }
            }
            PointerEventKind::Up => {
                if self.control.value.state.active {
                    self.control.reduce_event(CheckboxEvent::Cancel);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// Handle keyboard events.
    fn handle_keyboard(&mut self, event: &KeyEvent) -> bool {
        if !event.is_down {
            return false;
        }

        match event.key_code {
            KeyCode::Space | KeyCode::Enter => {
                if self.control.value.state.focused {
                    self.control.reduce_event(CheckboxEvent::Activate);
                    true
                } else {
                    false
                }
            }
            KeyCode::Escape => {
                if self.control.value.state.active {
                    self.control.reduce_event(CheckboxEvent::Cancel);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// Borrow the current semantic values, including the control's local focus mirror.
    pub fn state(&self) -> &CheckboxState {
        &self.control.value.state
    }
}

impl Default for Checkbox {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{
            animation::{AnimationContext, Timeline},
            app::{AppContext, ModalStack, RetainedSceneTestHarness, ScreenContext, ScreenStack},
            event::{InteractionDomains, KeyboardAuthorityMode, WindowId},
            event_router::EventRouter,
            icon::IconRegistry,
            rect_authority::{PaintAuthorityGuard, UpdateAuthorityGuard},
            scene::{SceneBuilder, SceneNode},
            theme::Theme,
            widget_tree::WidgetTree,
        },
        model::form_binder::FormBinder,
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::{flex::Flex, label::Label},
    };
    use std::{rc::Rc, sync::Arc};

    #[test]
    fn checkbox_press_handle_custody_survives_keyboard_and_capability_changes() {
        use crate::{
            core::{
                event::{FusedInputEvent, Modifiers, PhysicalKeyCode, PointerDevice, PointerId},
                math::Point,
            },
            runtime::binding_registry::BindingRegistry,
        };
        use std::time::Instant;

        fn checkbox(tree: &WidgetTree, node: NodeId) -> &Checkbox {
            tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
        }
        fn publish(tree: &mut WidgetTree, node: NodeId, animation: Option<AnimationContext<'_>>) -> bool {
            let _update = UpdateAuthorityGuard::enter();
            let mut cx = UpdateContext::new(animation);
            cx.begin_widget_update_for_owner(tree.node(node).unwrap().id);
            tree.node_mut(node).unwrap().widget.update(0.0, &mut cx);
            let (paint, subtree, layout) = cx.take_widget_invalidations();
            assert!(!subtree && !layout);
            if paint {
                tree.mark_paint_dirty(node);
            }
            paint
        }
        let theme = Theme::default();
        let mut binder = FormBinder::new();
        let calls = Rc::new(Cell::new(0));
        let observed = calls.clone();
        let mut control = Checkbox::new()
            .with_label("Owned press label")
            .on_toggle_changed(move |_| observed.set(observed.get() + 1));
        control.set_binding("checked", binder.writer());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_spacing(12.0)), None, 0);
        let node = tree.add_child(root, Box::new(control), None, 0);
        let peer = tree.add_child(root, Box::new(Label::new("Stable peer")), None, 1);
        let [root_id, owner, peer_id] = [root, node, peer].map(|id| tree.node(id).unwrap().id);
        let bounds = |tree: &WidgetTree| {
            [root, node, peer].map(|id| {
                let entry = tree.node(id).unwrap();
                (entry.id, entry.widget.id(), tree.get_absolute_paint_rect(id).unwrap(), entry.layout_epoch)
            })
        };
        let mut app = AppContext::new(theme.clone());
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        let screen = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
        let take_binding = |binder: &mut FormBinder| {
            let mut value = None;
            binder.bind(&screen, |binding| value = binding.bool("checked").take());
            value
        };
        let mut text = FontManagerTextEngine::new();
        let icons = IconRegistry::new(&[]);
        let mut harness = RetainedSceneTestHarness::new();
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        macro_rules! frame {
            () => {
                harness.frame_with_appearance(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(300.0, 100.0)),
                    &theme,
                    &mut text,
                    &icons,
                    &domains,
                    WindowId::PRIMARY,
                )
            };
        }
        macro_rules! pointer {
            ($down:expr, $pos:expr, $capable:expr) => {{
                let pos = $pos;
                let event = if $down {
                    FusedInputEvent::PointerDown {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        pos,
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                        click_count: 1,
                    }
                } else {
                    FusedInputEvent::PointerUp {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        pos,
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                    }
                };
                let animation = if $capable { Some(harness.animation_context()) } else { None };
                router.route_input_event(&mut tree, event, Some(root), &mut text, animation, domains.primary_state_mut(), &mut bindings);
            }};
        }
        macro_rules! key_up {
            ($capable:expr) => {{
                let event = FusedInputEvent::KeyUp {
                    window_id:    WindowId::PRIMARY,
                    time:         Instant::now(),
                    key_code:     KeyCode::Space,
                    physical_key: PhysicalKeyCode::Space,
                    reservation:  None,
                    modifiers:    Modifiers::default(),
                };
                let animation = if $capable { Some(harness.animation_context()) } else { None };
                router.route_input_event(&mut tree, event, Some(root), &mut text, animation, domains.primary_state_mut(), &mut bindings);
            }};
        }
        harness.advance_transition_time(0.0);
        frame!();
        router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
        frame!();
        router.reset_continuous_frames_request();
        let original_bounds = bounds(&tree);
        let rect = original_bounds[1].2;
        let inside = Point::new(rect.x + 2.0, rect.y + rect.height * 0.5);
        let outside = Point::new(rect.x + rect.width + 10.0, inside.y);
        let hit = |tree: &WidgetTree| {
            let hit = tree.hit_test(inside.x, inside.y).unwrap();
            (hit.widget_id, hit.local_pos, hit.absolute_bounds)
        };
        let original_hit = hit(&tree);
        let ordinary = |nodes: &[SceneNode]| {
            let edges = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::RoundedRect(rect) if rect.z_index == LAYER_CONTENT + 1 => Some((rect.rect, rect.z_index)),
                    SceneNode::GradientRect(rect) => Some((rect.rect, rect.z_index)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let text = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::Text(text) => Some((text.text.clone(), text.position, text.font_size, text.color, text.z_index)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let focus = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::BorderRect(border) => {
                        Some((border.rect, border.fill_color, border.border_color, border.border_width, border.radius, border.z_index))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            (edges, text, focus)
        };
        let initial = harness.local_fragment(owner).unwrap();
        let geometry = ordinary(&initial);
        assert_eq!(geometry.0.len(), 3);
        assert!(geometry.2.is_empty(), "ordinary Checkbox retains its focus cue exception");
        let peer_fragment = harness.local_fragment(peer_id).unwrap();
        let root_fragment = harness.local_fragment(root_id).unwrap();
        let stable = |tree: &WidgetTree, harness: &RetainedSceneTestHarness| {
            assert_eq!(bounds(tree), original_bounds);
            assert_eq!(hit(tree), original_hit);
            assert_eq!(ordinary(&harness.local_fragment(owner).unwrap()), geometry);
            assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(peer_id).unwrap()));
            assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(root_id).unwrap()));
            assert!(!tree.node(node).unwrap().dirty_layout);
        };

        pointer!(true, inside, true);
        assert_eq!(domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(owner));
        frame!();
        harness.advance_transition_time(0.02);
        frame!();
        let progress = checkbox(&tree, node).control.press_t.get();
        assert!(progress > 0.0 && progress < 1.0);
        pointer!(false, outside, true);
        assert!(checkbox(&tree, node).is_checked());
        assert_eq!(calls.get(), 1);
        assert_eq!(take_binding(&mut binder), Some(true));
        let displaced = checkbox(&tree, node).control.press_anim.get().unwrap();
        assert_eq!(harness.animation_context().sample::<f32>(displaced), AnimationSample::Active(progress));
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), Some(harness.animation_context())));
        assert!(!checkbox(&tree, node).is_checked());
        assert_eq!(calls.get(), 2);
        assert_eq!(take_binding(&mut binder), Some(false));
        let old_sample = harness.animation_context().sample::<f32>(displaced);
        eprintln!("press after capable keyboard snap: old_sample={old_sample:?} current={:?}", checkbox(&tree, node).control.press_anim.get());
        assert_eq!(old_sample, AnimationSample::Cancelled, "capable keyboard activation must cancel displaced admitted press playback before clearing its ID");
        assert_eq!(checkbox(&tree, node).control.press_t.get(), 1.0);
        assert!(checkbox(&tree, node).control.press_anim.get().is_none());
        frame!();
        stable(&tree, &harness);

        pointer!(true, inside, true);
        let pending = checkbox(&tree, node).control.press_anim.get().unwrap();
        pointer!(false, inside, false);
        assert!(checkbox(&tree, node).is_checked());
        assert_eq!(calls.get(), 3);
        assert_eq!(take_binding(&mut binder), Some(true));
        assert_eq!(checkbox(&tree, node).control.press_t.get(), 0.0);
        assert!(checkbox(&tree, node).control.press_anim.get().is_none());
        assert!(matches!(harness.animation_context().sample::<f32>(pending), AnimationSample::Active(_)));
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), None));
        assert_eq!(calls.get(), 4);
        assert_eq!(take_binding(&mut binder), Some(false));
        key_up!(false);
        assert_eq!(checkbox(&tree, node).control.press_t.get(), 0.0);
        key_up!(false);
        let value = checkbox(&tree, node);
        assert!(value.control.hover_anim.is_none() && value.control.hover_retiring.is_none());
        assert!(value.control.check_anim.is_none() && value.control.check_retiring.is_none());
        assert_eq!(value.control.check_t, 0.0);
        assert!(value.needs_update());
        assert!(!value.needs_animation());
        assert!(!publish(&mut tree, node, None));
        assert!(!publish(&mut tree, node, None));
        assert!(matches!(harness.animation_context().sample::<f32>(pending), AnimationSample::Active(_)));
        assert!(checkbox(&tree, node).needs_update());
        assert!(!publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(harness.animation_context().sample::<f32>(pending), AnimationSample::Cancelled);
        assert!(!checkbox(&tree, node).needs_update());
        assert_eq!(calls.get(), 4);
        assert_eq!(take_binding(&mut binder), None);
        frame!();
        stable(&tree, &harness);
        let settled = harness.local_fragment(owner).unwrap();
        let idle = frame!();
        assert!(!idle.scene_built && !idle.needs_next_frame);
        assert!(Arc::ptr_eq(&settled, &harness.local_fragment(owner).unwrap()));

        pointer!(true, inside, true);
        let event_retiring = checkbox(&tree, node).control.press_anim.get().unwrap();
        pointer!(false, outside, false);
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), None));
        assert_eq!(calls.get(), 6);
        assert_eq!(take_binding(&mut binder), Some(false));
        assert!(matches!(harness.animation_context().sample::<f32>(event_retiring), AnimationSample::Active(_)));
        pointer!(true, inside, true);
        assert_eq!(harness.animation_context().sample::<f32>(event_retiring), AnimationSample::Cancelled);
        let replacement = checkbox(&tree, node).control.press_anim.get().unwrap();
        assert_ne!(replacement, event_retiring);
        assert_eq!(harness.animation_context().sample::<f32>(replacement), AnimationSample::Active(1.0));
        pointer!(false, outside, true);
        assert_eq!(harness.animation_context().sample::<f32>(replacement), AnimationSample::Cancelled);
        let released = checkbox(&tree, node).control.press_anim.get().unwrap();
        assert_ne!(released, replacement);
        assert_eq!(harness.animation_context().sample::<f32>(released), AnimationSample::Active(1.0));
        key_up!(true);
        assert_eq!(harness.animation_context().sample::<f32>(released), AnimationSample::Cancelled);
        assert_eq!(checkbox(&tree, node).control.press_t.get(), 0.0);
        assert!(checkbox(&tree, node).control.press_anim.get().is_none());
        key_up!(true);
        assert_eq!(calls.get(), 7);
        assert_eq!(take_binding(&mut binder), Some(true));
        harness.advance_transition_time(0.20);
        frame!();
        harness.advance_transition_time(0.21);
        frame!();
        stable(&tree, &harness);
        assert!(checkbox(&tree, node).is_checked());
        assert!(!checkbox(&tree, node).control.value.state.active);
        assert!(!checkbox(&tree, node).needs_update() && !checkbox(&tree, node).needs_animation());
        let settled = harness.local_fragment(owner).unwrap();
        let idle = frame!();
        assert!(!idle.scene_built && !idle.visual_changed && !idle.needs_next_frame);
        assert!(Arc::ptr_eq(&settled, &harness.local_fragment(owner).unwrap()));
        assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
        assert!(domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE).is_none());
        assert!(!router.continuous_frames_requested());
        assert_eq!(calls.get(), 7);
        assert_eq!(take_binding(&mut binder), None);
    }

    #[test]
    fn checkbox_check_presentation_updates_before_retained_paint() {
        let pointer_changes = Cell::new(0);
        use crate::{
            core::{
                event::{FusedInputEvent, PointerDevice, PointerId},
                math::Point,
            },
            runtime::binding_registry::BindingRegistry,
        };
        use std::time::Instant;

        fn checkbox(tree: &WidgetTree, node: NodeId) -> &Checkbox {
            tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
        }
        fn checkbox_mut(tree: &mut WidgetTree, node: NodeId) -> &mut Checkbox {
            tree.node_mut(node).unwrap().widget.as_any_mut().downcast_mut().unwrap()
        }
        fn published(tree: &WidgetTree, node: NodeId) -> (f32, Option<TransitionHandle>) {
            let value = checkbox(tree, node);
            (value.check_visual_progress_for_test(), value.control.check_anim)
        }
        fn publish(tree: &mut WidgetTree, node: NodeId, animation: Option<AnimationContext<'_>>) -> bool {
            let _update = UpdateAuthorityGuard::enter();
            let mut cx = UpdateContext::new(animation);
            cx.begin_widget_update_for_owner(tree.node(node).unwrap().id);
            tree.node_mut(node).unwrap().widget.update(0.0, &mut cx);
            let (paint, subtree, layout) = cx.take_widget_invalidations();
            assert!(!subtree && !layout);
            if paint {
                tree.mark_paint_dirty(node);
            }
            paint
        }
        let theme = Theme::default();
        let mut binder = FormBinder::new();
        let calls = Rc::new(Cell::new(0));
        let observed = calls.clone();
        let mut control = Checkbox::new()
            .with_label("Owned check label")
            .on_toggle_changed(move |_| observed.set(observed.get() + 1));
        control.set_binding("checked", binder.writer());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_spacing(12.0)), None, 0);
        let node = tree.add_child(root, Box::new(control), None, 0);
        let peer = tree.add_child(root, Box::new(Label::new("Stable peer")), None, 1);
        let [root_id, owner, peer_id] = [root, node, peer].map(|id| tree.node(id).unwrap().id);
        let bounds = |tree: &WidgetTree| {
            [root, node, peer].map(|id| {
                let entry = tree.node(id).unwrap();
                (entry.id, entry.widget.id(), tree.get_absolute_paint_rect(id).unwrap(), entry.layout_epoch)
            })
        };
        let mut app = AppContext::new(theme.clone());
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        let screen = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
        let take_binding = |binder: &mut FormBinder| {
            let mut value = None;
            binder.bind(&screen, |binding| value = binding.bool("checked").take());
            value
        };
        let mut text = FontManagerTextEngine::new();
        let icons = IconRegistry::new(&[]);
        let mut harness = RetainedSceneTestHarness::new();
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        macro_rules! frame {
            () => {
                harness.frame_with_appearance(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(300.0, 100.0)),
                    &theme,
                    &mut text,
                    &icons,
                    &domains,
                    WindowId::PRIMARY,
                )
            };
        }
        macro_rules! pointer {
            ($down:expr, $pos:expr, $capable:expr) => {{
                let pos = $pos;
                let event = if $down {
                    FusedInputEvent::PointerDown {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        pos,
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                        click_count: 1,
                    }
                } else {
                    FusedInputEvent::PointerUp {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        pos,
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                    }
                };
                let before = checkbox(&tree, node).is_checked();
                let animation = if $capable { Some(harness.animation_context()) } else { None };
                router.route_input_event(&mut tree, event, Some(root), &mut text, animation, domains.primary_state_mut(), &mut bindings);
                if $down {
                    assert_eq!(checkbox(&tree, node).is_checked(), !before);
                    assert_eq!(take_binding(&mut binder), Some(!before));
                    pointer_changes.set(pointer_changes.get() + 1);
                    // The old release-preview witness now uses a real external value sync
                    // during the committed press. Keep its nonconstant check animation and
                    // displaced-handle custody assertions through the ordinary setter.
                    checkbox_mut(&mut tree, node).set_checked(before);
                }
            }};
        }
        harness.advance_transition_time(0.0);
        frame!();
        router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
        frame!();
        router.reset_continuous_frames_request();
        let original_bounds = bounds(&tree);
        let rect = original_bounds[1].2;
        let inside = Point::new(rect.x + 2.0, rect.y + rect.height * 0.5);
        let outside = Point::new(rect.x + rect.width + 10.0, inside.y);
        let hit = |tree: &WidgetTree| {
            let result = tree.hit_test(inside.x, inside.y).unwrap();
            (result.widget_id, result.local_pos, result.absolute_bounds)
        };
        let original_hit = hit(&tree);
        let ordinary = |nodes: &[SceneNode]| {
            let edges = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::RoundedRect(rect) if rect.z_index == LAYER_CONTENT + 1 => Some((rect.rect, rect.z_index)),
                    SceneNode::GradientRect(rect) => Some((rect.rect, rect.z_index)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let labels = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::Text(text) => Some((text.text.clone(), text.position, text.font_size, text.color, text.z_index)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let focus = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::BorderRect(border) => {
                        Some((border.rect, border.fill_color, border.border_color, border.border_width, border.radius, border.z_index))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            (edges, labels, focus)
        };
        let original = harness.local_fragment(owner).unwrap();
        let geometry = ordinary(&original);
        assert_eq!(geometry.0.len(), 3);
        assert!(geometry.2.is_empty(), "ordinary Checkbox retains its focus cue exception");
        let peer_fragment = harness.local_fragment(peer_id).unwrap();
        let root_fragment = harness.local_fragment(root_id).unwrap();
        let check_scene = |nodes: &[SceneNode], progress: f32, hover: f32| {
            assert_eq!(theme.geometry.checkbox.radius, 1.0, "stock desktop checkbox geometry");
            let recipe = theme.checkbox_recipe(progress, hover, 0.0, false);
            assert!(nodes.iter().any(|node| matches!(node, SceneNode::RoundedRect(edge)
                if edge.z_index == LAYER_CONTENT + 1
                    && edge.color == recipe.edge.into() && edge.radius == theme.geometry.checkbox.radius)));
            assert!(nodes.iter().any(|node| matches!(node, SceneNode::GradientRect(body)
                if body.z_index == LAYER_CONTENT + 3 && body.gradient.stops.len() == 2)));
            let marks = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::LuminousContour(mark) => Some(mark),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(marks.len(), usize::from(progress > 0.001));
            assert!(!nodes.iter().any(|node| matches!(node, SceneNode::Line(_))));
            if let Some(mark) = marks.first() {
                let geom = &theme.geometry.checkbox;
                let x = rect.x + geom.checkmark_inset;
                let right = rect.x + geom.size - geom.checkmark_inset;
                let top = rect.y + (rect.height - geom.size) * 0.5 + geom.checkmark_inset;
                let bottom = rect.y + (rect.height + geom.size) * 0.5 - geom.checkmark_inset;
                let middle = Point::new(x + (right - x) * geom.checkmark_leg_ratio, bottom);
                assert_eq!(mark.points().as_ref(), &[Point::new(x, top + (bottom - top) * 0.4), middle, Point::new(right, top)]);
                assert_eq!(mark.core_width(), geom.checkmark_thickness);
                assert_eq!(theme.desktop_selector_mark(), Color::from_hex(0x151617));
                assert_eq!(mark.color(), theme.desktop_selector_mark().with_alpha(progress).into());
                assert_eq!(mark.z_index(), LAYER_CONTENT + 5);
                assert_eq!(mark.appearance().halo_intensity(), 0.0);
                assert_eq!(mark.fronts().len(), 0);
            }
        };
        let stable = |tree: &WidgetTree, harness: &RetainedSceneTestHarness| {
            assert_eq!(bounds(tree), original_bounds);
            assert_eq!(hit(tree), original_hit);
            assert_eq!(ordinary(&harness.local_fragment(owner).unwrap()), geometry);
            assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(peer_id).unwrap()));
            assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(root_id).unwrap()));
            assert!(!tree.node(node).unwrap().dirty_layout);
        };

        pointer!(true, inside, true);
        assert!(!checkbox(&tree, node).is_checked());
        assert!(checkbox(&tree, node).control.value.state.active);
        assert_eq!(published(&tree, node).0, 1.0);
        assert_eq!(domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(owner));
        assert_eq!(calls.get(), pointer_changes.get() + 0);
        assert_eq!(take_binding(&mut binder), None);
        frame!();
        harness.advance_transition_time(0.04);
        frame!();
        pointer!(false, outside, true);
        assert!(!checkbox(&tree, node).control.value.state.active && !checkbox(&tree, node).is_checked());
        assert!(domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE).is_none());
        let cancel_preview = published(&tree, node).1.unwrap();
        assert_eq!(harness.animation_context().sample::<f32>(cancel_preview), AnimationSample::Active(1.0));
        frame!();
        let before_update = harness.local_fragment(owner).unwrap();
        harness.advance_transition_time(0.07);
        let AnimationSample::Active(sample) = harness.animation_context().sample::<f32>(cancel_preview) else {
            panic!()
        };
        assert!(sample > 0.0 && sample < 1.0);
        let dirty = publish(&mut tree, node, Some(harness.animation_context()));
        eprintln!("check before Paint: typed_sample={sample} published={} paint_invalidated={dirty}", published(&tree, node).0);
        assert_eq!(published(&tree, node).0, sample, "ordinary Widget Update must publish the admitted check sample before retained Paint");
        assert!(dirty);
        assert!(Arc::ptr_eq(&before_update, &harness.local_fragment(owner).unwrap()));
        assert!(!publish(&mut tree, node, Some(harness.animation_context())));
        frame!();
        let progressed = harness.local_fragment(owner).unwrap();
        assert!(!Arc::ptr_eq(&before_update, &progressed));
        check_scene(&progressed, sample, checkbox(&tree, node).control.hover_t);
        stable(&tree, &harness);
        harness.advance_transition_time(0.09);
        frame!();
        let AnimationSample::Active(later) = harness.animation_context().sample::<f32>(cancel_preview) else {
            panic!()
        };
        assert_eq!(published(&tree, node).0, later);
        assert!(later < sample);
        check_scene(&harness.local_fragment(owner).unwrap(), later, checkbox(&tree, node).control.hover_t);
        harness.advance_transition_time(0.11);
        assert_eq!(harness.animation_context().sample::<f32>(cancel_preview), AnimationSample::Completed(0.0));
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(published(&tree, node), (0.0, None));
        frame!();
        assert!(!checkbox(&tree, node).needs_update() && !checkbox(&tree, node).needs_animation());
        let idle = frame!();
        assert!(!idle.scene_built && !idle.needs_next_frame);

        pointer!(true, inside, true);
        pointer!(false, outside, true);
        let cancelled = published(&tree, node).1.unwrap();
        harness.advance_transition_time(0.155);
        frame!();
        harness.advance_transition_time(0.16);
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        frame!();
        assert!(checkbox(&tree, node).control.press_anim.get().is_none());
        let before_paint = published(&tree, node);
        for _ in 0..2 {
            let mut scene = SceneBuilder::new();
            let timeline = Timeline::new();
            let rects = Default::default();
            let mut hits = Vec::new();
            let mut tooltips = Vec::new();
            {
                let mut cx = PaintContext::new(
                    &tree,
                    &mut scene,
                    &theme,
                    &mut text,
                    &icons,
                    0,
                    &timeline,
                    &rects,
                    &mut hits,
                    &mut tooltips,
                    1.0,
                    None,
                    KeyboardAuthorityMode::Navigation,
                );
                let _paint = PaintAuthorityGuard::enter();
                checkbox(&tree, node).paint(&mut cx, rect, &[]);
            }
            assert_eq!(published(&tree, node), before_paint);
            check_scene(&scene.build().root, before_paint.0, checkbox(&tree, node).control.hover_t);
        }
        harness.animation_context().cancel(cancelled);
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(published(&tree, node), (0.0, None));
        assert_eq!(harness.animation_context().sample::<f32>(cancelled), AnimationSample::Cancelled);
        frame!();

        pointer!(true, inside, true);
        pointer!(false, outside, true);
        let missed = published(&tree, node).1.unwrap();
        harness.advance_transition_time(0.24);
        harness.advance_transition_time(0.25);
        assert_eq!(harness.animation_context().sample::<f32>(missed), AnimationSample::Missing);
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(published(&tree, node), (0.0, None));
        frame!();

        pointer!(true, inside, true);
        pointer!(false, outside, true);
        let event_retiring = published(&tree, node).1.unwrap();
        pointer!(true, inside, false);
        pointer!(false, outside, false);
        pointer!(true, inside, false);
        assert_eq!(published(&tree, node), (1.0, None));
        checkbox_mut(&mut tree, node).set_checked(true);
        assert!(!publish(&mut tree, node, None));
        checkbox_mut(&mut tree, node).set_checked(false);
        assert!(!publish(&mut tree, node, None));
        assert_eq!(published(&tree, node).0, 1.0);
        assert!(checkbox(&tree, node).control.value.state.active);
        pointer!(false, outside, false);
        assert_eq!(published(&tree, node), (0.0, None));
        assert!(checkbox(&tree, node).needs_update());
        assert!(!publish(&mut tree, node, None));
        assert_eq!(harness.animation_context().sample::<f32>(event_retiring), AnimationSample::Active(1.0));
        assert!(!publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(harness.animation_context().sample::<f32>(event_retiring), AnimationSample::Cancelled);

        pointer!(true, inside, true);
        pointer!(false, outside, true);
        let update_retiring = published(&tree, node).1.unwrap();
        assert!(publish(&mut tree, node, None));
        assert_eq!(published(&tree, node), (0.0, None));
        assert!(!publish(&mut tree, node, None));
        assert_eq!(harness.animation_context().sample::<f32>(update_retiring), AnimationSample::Active(1.0));
        assert!(checkbox(&tree, node).needs_update());
        assert!(!publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(harness.animation_context().sample::<f32>(update_retiring), AnimationSample::Cancelled);

        pointer!(true, inside, true);
        pointer!(false, outside, true);
        let setter_retiring = published(&tree, node).1.unwrap();
        checkbox_mut(&mut tree, node).set_checked(true);
        assert!(checkbox(&tree, node).needs_update());
        assert!(!publish(&mut tree, node, None));
        checkbox_mut(&mut tree, node).set_checked(false);
        checkbox_mut(&mut tree, node).set_checked(true);
        assert!(!publish(&mut tree, node, None));
        assert_eq!(harness.animation_context().sample::<f32>(setter_retiring), AnimationSample::Active(1.0));
        assert!(!publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(harness.animation_context().sample::<f32>(setter_retiring), AnimationSample::Cancelled);
        checkbox_mut(&mut tree, node).set_checked(false);
        assert!(checkbox(&tree, node).needs_update());
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(published(&tree, node), (0.0, None));
        assert_eq!(calls.get(), pointer_changes.get() + 0);
        assert_eq!(take_binding(&mut binder), None);

        pointer!(true, inside, true);
        pointer!(false, outside, true);
        let keyboard_retiring = published(&tree, node).1.unwrap();
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), None));
        assert_eq!(published(&tree, node), (1.0, None));
        assert!(checkbox(&tree, node).is_checked());
        assert_eq!(calls.get(), pointer_changes.get() + 1);
        assert_eq!(take_binding(&mut binder), Some(true));
        assert!(!publish(&mut tree, node, None));
        assert_eq!(harness.animation_context().sample::<f32>(keyboard_retiring), AnimationSample::Active(1.0));
        assert!(!publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(harness.animation_context().sample::<f32>(keyboard_retiring), AnimationSample::Cancelled);
        pointer!(true, inside, true);
        pointer!(false, outside, true);
        let keyboard_cancelled = published(&tree, node).1.unwrap();
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), Some(harness.animation_context())));
        assert_eq!(harness.animation_context().sample::<f32>(keyboard_cancelled), AnimationSample::Cancelled);
        assert_eq!(published(&tree, node), (0.0, None));
        assert!(!checkbox(&tree, node).is_checked());
        assert_eq!(calls.get(), pointer_changes.get() + 2);
        assert_eq!(take_binding(&mut binder), Some(false));
        harness.advance_transition_time(0.50);
        frame!();
        let settled = harness.local_fragment(owner).unwrap();
        check_scene(&settled, 0.0, checkbox(&tree, node).control.hover_t);
        stable(&tree, &harness);
        let idle = frame!();
        assert!(!idle.scene_built && !idle.visual_changed && !idle.needs_next_frame);
        assert!(Arc::ptr_eq(&settled, &harness.local_fragment(owner).unwrap()));
        assert!(!checkbox(&tree, node).needs_update() && !checkbox(&tree, node).needs_animation());
        assert_eq!(calls.get(), pointer_changes.get() + 2);
        assert_eq!(take_binding(&mut binder), None);
        assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
        assert!(domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE).is_none());
        assert!(!router.continuous_frames_requested());
    }

    #[test]
    fn checkbox_hover_update_and_retained_settlement() {
        fn checkbox(tree: &WidgetTree, node: NodeId) -> &Checkbox {
            tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
        }
        fn publish(tree: &mut WidgetTree, node: NodeId, animation: Option<AnimationContext<'_>>) -> bool {
            let _update = UpdateAuthorityGuard::enter();
            let mut cx = UpdateContext::new(animation);
            cx.begin_widget_update_for_owner(tree.node(node).unwrap().id);
            tree.node_mut(node).unwrap().widget.update(0.0, &mut cx);
            let (paint, subtree, layout) = cx.take_widget_invalidations();
            assert!(!subtree && !layout);
            if paint {
                tree.mark_paint_dirty(node);
            }
            paint
        }
        fn geometry(nodes: &[SceneNode]) -> Vec<String> {
            nodes
                .iter()
                .map(|node| match node {
                    SceneNode::Rect(rect) => format!("rect {:?} {}", rect.rect, rect.z_index),
                    SceneNode::Line(line) => format!("line {:?} {:?} {} {:?} {}", line.a, line.b, line.width, line.color, line.z_index),
                    SceneNode::Text(text) => format!("text {:?} {:?} {} {:?} {}", text.text, text.position, text.font_size, text.color, text.z_index),
                    SceneNode::BorderRect(border) => format!(
                        "focus {:?} {:?} {:?} {} {} {}",
                        border.rect, border.fill_color, border.border_color, border.border_width, border.radius, border.z_index
                    ),
                    other => panic!("unexpected Checkbox primitive: {other:?}"),
                })
                .collect()
        }
        // Keep checking the explicitly customized flat palette.
        let mut theme = Theme::dark();
        theme.colors.controls.background = theme.colors.controls.background.lighten(0.1);
        assert_eq!(theme.disabled_control_ink(), Color::from_hex(0x5c5f62));
        let mut binder = FormBinder::new();
        let calls = Rc::new(Cell::new(0));
        let observed = calls.clone();
        let mut control = Checkbox::checked(true)
            .with_label("Owned label")
            .on_toggle_changed(move |_| observed.set(observed.get() + 1));
        control.set_binding("checked", binder.writer());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_spacing(12.0)), None, 0);
        let node = tree.add_child(root, Box::new(control), None, 0);
        let peer = tree.add_child(root, Box::new(Label::new("Stable peer")), None, 1);
        let [root_id, owner, peer_id] = [root, node, peer].map(|id| tree.node(id).unwrap().id);
        let bounds = |tree: &WidgetTree| {
            [root, node, peer].map(|id| {
                let entry = tree.node(id).unwrap();
                (entry.id, entry.widget.id(), tree.get_absolute_paint_rect(id).unwrap(), entry.layout_epoch)
            })
        };
        let presentation = |tree: &WidgetTree| {
            let value = checkbox(tree, node);
            (value.control.hover_t, value.control.hover_target, value.control.hover_anim, value.control.hover_retiring)
        };
        let other_state = |tree: &WidgetTree| {
            let value = checkbox(tree, node);
            (
                value.control.value.state.clone(),
                value.control.label.clone(),
                value.control.layout_bounds,
                value.control.cached_content_width,
                value.control.press_t.get(),
                value.control.press_anim.get(),
                value.control.check_t,
                value.control.check_anim,
            )
        };
        let mut app = AppContext::new(theme.clone());
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        let screen = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
        let take_binding = |binder: &mut FormBinder| {
            let mut value = None;
            binder.bind(&screen, |binding| value = binding.bool("checked").take());
            value
        };
        let mut text = FontManagerTextEngine::new();
        let icons = IconRegistry::new(&[]);
        let mut harness = RetainedSceneTestHarness::new();
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let frame = |tree: &mut WidgetTree, harness: &mut RetainedSceneTestHarness, text: &mut FontManagerTextEngine, domains: &InteractionDomains| {
            harness.frame_with_appearance(tree, root, Constraints::tight(Size::new(300.0, 100.0)), &theme, text, &icons, domains, WindowId::PRIMARY)
        };
        let check_colors = |nodes: &[SceneNode], hover: f32| {
            let checked_fill = theme.colors.accents.primary.lerp(theme.colors.accents.hover, hover);
            let fill = theme.colors.surfaces.content.lerp(theme.colors.surfaces.level2, hover).lerp(checked_fill, 1.0);
            let border = theme.colors.borders.default.lerp(theme.colors.controls.border_hover, hover);
            let fills = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::Rect(rect) if rect.z_index == 2 => Some((rect.color.r, rect.color.g, rect.color.b, rect.color.a)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(fills, vec![(fill.r, fill.g, fill.b, fill.a)]);
            let borders = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::Rect(rect) if rect.z_index == 3 => Some((rect.color.r, rect.color.g, rect.color.b, rect.color.a)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(borders, vec![(border.r, border.g, border.b, border.a); 4]);
        };

        harness.advance_transition_time(0.0);
        frame(&mut tree, &mut harness, &mut text, &domains);
        router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
        router.reset_continuous_frames_request();
        frame(&mut tree, &mut harness, &mut text, &domains);
        let original_bounds = bounds(&tree);
        let semantic = other_state(&tree);
        let original = harness.local_fragment(owner).unwrap();
        let original_geometry = geometry(&original);
        assert_eq!(original.iter().filter(|n| matches!(n, SceneNode::Line(_))).count(), 2);
        assert_eq!(
            original
                .iter()
                .filter(|n| matches!(n, SceneNode::BorderRect(b) if b.z_index == LAYER_FOCUS))
                .count(),
            0,
            "default checkbox emits no enclosing rectangle"
        );
        check_colors(&original, 0.0);
        let peer_fragment = harness.local_fragment(peer_id).unwrap();
        let root_fragment = harness.local_fragment(root_id).unwrap();
        let hit = tree.hit_test(original_bounds[1].2.x + 1.0, original_bounds[1].2.y + 1.0).unwrap();

        router.update_hover(&mut tree, Some(owner), Some(harness.animation_context()), domains.primary_state_mut());
        let entering = checkbox(&tree, node).control.hover_anim.unwrap();
        assert_eq!(harness.animation_context().sample::<f32>(entering), AnimationSample::Active(0.0));
        frame(&mut tree, &mut harness, &mut text, &domains);
        assert_eq!(checkbox(&tree, node).control.hover_t, 0.0);
        assert!(checkbox(&tree, node).needs_update());
        assert!(!checkbox(&tree, node).needs_animation());
        let starting_fragment = harness.local_fragment(owner).unwrap();
        harness.advance_transition_time(0.04);
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        let intermediate = presentation(&tree);
        assert!(intermediate.0 > 0.0 && intermediate.0 < 1.0);
        assert!(!publish(&mut tree, node, Some(harness.animation_context())));

        // Direct Paint only checks hover immutability; real ownership is observed in retained frames.
        for _ in 0..2 {
            let mut scene = SceneBuilder::new();
            let mut hits = Vec::new();
            let mut tooltips = Vec::new();
            let rects = Default::default();
            let timeline = Timeline::new();
            {
                let mut cx = PaintContext::new(
                    &tree,
                    &mut scene,
                    &theme,
                    &mut text,
                    &icons,
                    0,
                    &timeline,
                    &rects,
                    &mut hits,
                    &mut tooltips,
                    1.0,
                    None,
                    KeyboardAuthorityMode::Navigation,
                );
                let _paint = PaintAuthorityGuard::enter();
                checkbox(&tree, node).paint(&mut cx, original_bounds[1].2, &[]);
            }
            check_colors(&scene.build().root, intermediate.0);
            assert_eq!(presentation(&tree), intermediate);
            assert_eq!(other_state(&tree), semantic);
        }
        assert!(frame(&mut tree, &mut harness, &mut text, &domains).scene_built);
        let changed = harness.local_fragment(owner).unwrap();
        assert!(!Arc::ptr_eq(&starting_fragment, &changed));
        assert_eq!(geometry(&changed), original_geometry);
        check_colors(&changed, intermediate.0);
        assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(peer_id).unwrap()));
        assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(root_id).unwrap()));

        router.update_hover(&mut tree, None, Some(harness.animation_context()), domains.primary_state_mut());
        assert_eq!(harness.animation_context().sample::<f32>(entering), AnimationSample::Cancelled);
        let leaving = checkbox(&tree, node).control.hover_anim.unwrap();
        assert_eq!(harness.animation_context().sample::<f32>(leaving), AnimationSample::Active(intermediate.0));
        harness.advance_transition_time(0.20);
        assert_eq!(harness.animation_context().sample::<f32>(leaving), AnimationSample::Completed(0.0));
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(checkbox(&tree, node).control.hover_t, 0.0);
        assert!(!checkbox(&tree, node).needs_update());
        let completed = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(completed.scene_built && !completed.needs_next_frame);
        let settled = harness.local_fragment(owner).unwrap();
        check_colors(&settled, 0.0);
        let idle = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!idle.scene_built && !idle.needs_next_frame);
        assert!(Arc::ptr_eq(&settled, &harness.local_fragment(owner).unwrap()));

        router.update_hover(&mut tree, Some(owner), Some(harness.animation_context()), domains.primary_state_mut());
        harness.advance_transition_time(0.24);
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        let cancelled_value = checkbox(&tree, node).control.hover_t;
        let cancelled = checkbox(&tree, node).control.hover_anim.unwrap();
        harness.animation_context().cancel(cancelled);
        assert_eq!(harness.animation_context().sample::<f32>(cancelled), AnimationSample::Cancelled);
        assert!(!publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(checkbox(&tree, node).control.hover_t, cancelled_value);
        assert!(!checkbox(&tree, node).needs_update());
        frame(&mut tree, &mut harness, &mut text, &domains);
        check_colors(&harness.local_fragment(owner).unwrap(), cancelled_value);

        router.update_hover(&mut tree, None, Some(harness.animation_context()), domains.primary_state_mut());
        let missed = checkbox(&tree, node).control.hover_anim.unwrap();
        harness.advance_transition_time(0.50);
        harness.advance_transition_time(0.51);
        assert_eq!(harness.animation_context().sample::<f32>(missed), AnimationSample::Missing);
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(checkbox(&tree, node).control.hover_t, 0.0);
        assert!(!checkbox(&tree, node).needs_update());
        frame(&mut tree, &mut harness, &mut text, &domains);

        router.update_hover(&mut tree, Some(owner), None, domains.primary_state_mut());
        assert_eq!(checkbox(&tree, node).control.hover_t, 1.0);
        assert!(!checkbox(&tree, node).needs_update());
        frame(&mut tree, &mut harness, &mut text, &domains);
        check_colors(&harness.local_fragment(owner).unwrap(), 1.0);
        router.update_hover(&mut tree, None, Some(harness.animation_context()), domains.primary_state_mut());
        let retiring = checkbox(&tree, node).control.hover_anim.unwrap();
        router.update_hover(&mut tree, Some(owner), None, domains.primary_state_mut());
        router.update_hover(&mut tree, None, None, domains.primary_state_mut());
        router.update_hover(&mut tree, Some(owner), None, domains.primary_state_mut());
        assert_eq!(presentation(&tree), (1.0, 1.0, None, Some(retiring)));
        assert!(!publish(&mut tree, node, None));
        assert_eq!(checkbox(&tree, node).control.hover_retiring, Some(retiring));
        assert!(matches!(harness.animation_context().sample::<f32>(retiring), AnimationSample::Active(_)));
        assert!(checkbox(&tree, node).needs_update());
        // Event capability cancels retirement before admitting the next effect.
        router.update_hover(&mut tree, None, Some(harness.animation_context()), domains.primary_state_mut());
        assert_eq!(harness.animation_context().sample::<f32>(retiring), AnimationSample::Cancelled);
        assert!(checkbox(&tree, node).control.hover_retiring.is_none());
        let unavailable = checkbox(&tree, node).control.hover_anim.unwrap();
        assert!(publish(&mut tree, node, None));
        assert_eq!(presentation(&tree), (0.0, 0.0, None, Some(unavailable)));
        assert!(!publish(&mut tree, node, None));
        assert!(matches!(harness.animation_context().sample::<f32>(unavailable), AnimationSample::Active(_)));
        assert!(!publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(harness.animation_context().sample::<f32>(unavailable), AnimationSample::Cancelled);
        assert!(!checkbox(&tree, node).needs_update());
        assert!(!checkbox(&tree, node).needs_animation());
        frame(&mut tree, &mut harness, &mut text, &domains);
        let final_owner = harness.local_fragment(owner).unwrap();
        check_colors(&final_owner, 0.0);
        assert_eq!(geometry(&final_owner), original_geometry);
        let idle = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!idle.scene_built && !idle.needs_next_frame);
        assert!(Arc::ptr_eq(&final_owner, &harness.local_fragment(owner).unwrap()));
        assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(peer_id).unwrap()));
        assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(root_id).unwrap()));
        assert_eq!(bounds(&tree), original_bounds);
        let final_hit = tree.hit_test(original_bounds[1].2.x + 1.0, original_bounds[1].2.y + 1.0).unwrap();
        assert_eq!((final_hit.widget_id, final_hit.local_pos, final_hit.absolute_bounds), (hit.widget_id, hit.local_pos, hit.absolute_bounds));
        assert_eq!(other_state(&tree), semantic);
        assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
        assert_eq!(calls.get(), 0);
        assert_eq!(take_binding(&mut binder), None);
        assert!(!router.continuous_frames_requested());

        // Disable settles local state immediately; Update republishes only retained paint.
        for (disabled, ink) in [(true, theme.disabled_control_ink()), (false, theme.colors.typography.secondary)] {
            let before = harness.local_fragment(owner).unwrap();
            tree.node_mut(node)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<Checkbox>()
                .unwrap()
                .set_disabled(disabled);

            let mut expected = semantic.clone();
            expected.0.disabled = disabled;
            expected.0.focused = false;
            expected.0.active = false;
            assert_eq!(other_state(&tree), expected);
            assert_eq!(presentation(&tree), (0.0, 0.0, None, None));
            assert!(checkbox(&tree, node).needs_update());
            assert!(!checkbox(&tree, node).needs_animation());
            assert!(!tree.node(node).unwrap().dirty_paint);

            let changed = frame(&mut tree, &mut harness, &mut text, &domains);
            assert!(changed.scene_built && changed.visual_changed && !changed.needs_next_frame);
            assert!(!checkbox(&tree, node).needs_update() && !checkbox(&tree, node).needs_animation());
            let fragment = harness.local_fragment(owner).unwrap();
            assert!(!Arc::ptr_eq(&before, &fragment));
            assert_eq!(fragment.len(), final_owner.len());
            let mut labels = 0;

            for (original, current) in final_owner.iter().zip(fragment.iter()) {
                match (original, current) {
                    (SceneNode::Rect(a), SceneNode::Rect(b)) => assert_eq!((a.rect, a.z_index), (b.rect, b.z_index)),
                    (SceneNode::Line(a), SceneNode::Line(b)) => assert_eq!((a.a, a.b, a.width, a.z_index), (b.a, b.b, b.width, b.z_index)),
                    (SceneNode::Text(a), SceneNode::Text(b)) => {
                        assert_eq!((&a.text, a.position, a.font_size, a.z_index), (&b.text, b.position, b.font_size, b.z_index));
                        assert_eq!(b.color, crate::core::scene::Color::from(ink));
                        labels += 1;
                    }
                    (SceneNode::BorderRect(a), SceneNode::BorderRect(b)) => {
                        assert_eq!((a.rect, a.border_width, a.radius, a.z_index), (b.rect, b.border_width, b.radius, b.z_index));
                    }
                    _ => panic!("enabled-state change replaced Checkbox primitive geometry"),
                }
            }

            assert_eq!(labels, 1);
            assert_eq!(bounds(&tree), original_bounds);
            let current_hit = tree.hit_test(original_bounds[1].2.x + 1.0, original_bounds[1].2.y + 1.0).unwrap();
            assert_eq!((current_hit.widget_id, current_hit.local_pos, current_hit.absolute_bounds), (hit.widget_id, hit.local_pos, hit.absolute_bounds));
            assert_eq!(other_state(&tree), expected);
            assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
            assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(peer_id).unwrap()));
            assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(root_id).unwrap()));
            assert!(!tree.node(node).unwrap().dirty_layout);
            assert_eq!(calls.get(), 0);
            assert_eq!(take_binding(&mut binder), None);
            assert!(!router.continuous_frames_requested());

            tree.node_mut(node)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<Checkbox>()
                .unwrap()
                .set_disabled(disabled);

            assert!(!checkbox(&tree, node).needs_update());
            assert_eq!(other_state(&tree), expected);
            let quiet = frame(&mut tree, &mut harness, &mut text, &domains);
            assert!(!quiet.scene_built && !quiet.visual_changed && !quiet.needs_next_frame);
            assert!(Arc::ptr_eq(&fragment, &harness.local_fragment(owner).unwrap()));
            assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(peer_id).unwrap()));
            assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(root_id).unwrap()));
            assert_eq!(calls.get(), 0);
            assert_eq!(take_binding(&mut binder), None);
        }
    }
}
