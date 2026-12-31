//! Action-only dropdown trigger and shared menu host under HAL-218/HAL-223.
//!
//! The mounted trigger opens through HAL-328 Category E Capture. MenuSurface
//! owns path/selection intent and the prepared overlay owns popup geometry;
//! emitted actions remain with the caller or checked action owner, not a value
//! retained or displayed as the trigger's last choice.

use crate::{
    core::{
        event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind},
        icon::{IconId, IconSize},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::{Color, RoundedCorners},
        scene_identity::SceneNodeKey,
        text_engine::{compute_control_line_height, compute_control_text_baseline_y},
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::{
        dropdown_menu::DropdownMenuHandle,
        menu_item::{MenuItem, MenuItemId},
    },
    runtime::actions::ActionProjection,
    utils::id::{TreeWidgetId, WidgetInternalId},
    widgets::{
        button::{ButtonSdfRequestSnapshot, ButtonSdfRequestState},
        menu_surface::MenuSurfaceOverlay,
        trigger_chrome::{TriggerChromeAdornments, TriggerChromeFlags, paint_trigger_chrome, shape_trigger_caption},
    },
};

const POPUP_MIN_WIDTH: f32 = 120.0;

#[cfg(test)]
#[path = "dropdown_menu/text_trigger_tests.rs"]
mod text_trigger_tests;

/// Retained action-menu trigger with an ordinary shared popup.
///
/// The constructor label names the action surface, not a selected value. Pointer
/// or admitted keyboard activation requests genuine Category E Capture; entry
/// opens using the current trigger viewport rectangle. Leave/blur/disable retire
/// local popup state through existing owners. No choice is remembered.
pub struct DropdownMenu {
    /// Stable retained widget identity.
    id: WidgetInternalId,

    /// Shared temporary session, anchor and result coordinator.
    controller: DropdownMenuHandle,

    /// Authored action-surface name and descriptive icon fallback.
    label: String,

    /// Optional Light/Dark icon IDs selected from the actual theme.
    trigger_icons: Option<(IconId, IconId)>,

    /// Caller-authored action/navigation declarations, never a remembered value.
    actions: Vec<MenuItem>,

    /// Managed leaf identities validated by the external enrollment owner.
    action_slots: Vec<MenuItemId>,

    /// Current optional facts published for those managed slots.
    action_projections: Vec<(MenuItemId, Option<ActionProjection>)>,

    /// Local disabled gate applied by ordinary availability.
    disabled: bool,

    /// Revision retiring input-derived activation when the gate changes.
    action_gate_revision: u64,

    /// Local focus notification state, not keyboard authority.
    focused: bool,

    /// Local hover flag for trigger chrome.
    hovered: bool,

    /// Prepared popup geometry and qualified pointer state.
    overlay: MenuSurfaceOverlay,

    /// Existing V3 material presentation choice.
    sdf_trigger: bool,

    /// Ordinary retained V3 request/revision state.
    sdf_request: ButtonSdfRequestState,
}

impl DropdownMenu {
    /// Keep authored command-trigger materials and geometry on their existing path.
    fn stock_text_trigger(&self, theme: &crate::core::theme::Theme) -> bool {
        self.trigger_icons.is_none()
            && theme.desktop_button()
            && theme.desktop_input_colors()
            && theme.ordinary_control_focus()
            && theme.desktop_square_icon_button()
            && theme.radii.s == crate::core::theme::RadiusSpec::default().s
    }

    /// Prepares the dropdown root and cascade from the actual settled trigger/viewport.
    pub(crate) fn prepare_menu_surface(
        &self,
        text: &mut dyn crate::core::text_engine::TextEngine,
        theme: &crate::core::theme::Theme,
        owner: RectF,
        viewport: RectF,
    ) -> bool {
        self.overlay
            .prepare_dropdown(text, theme, self.controller.borrow().surface(), owner.width.max(POPUP_MIN_WIDTH), owner, viewport)
    }

    /// Reports a current open popup with prepared geometry.
    pub(crate) fn window_menu_open(&self) -> bool {
        self.overlay.window_popup_open(self.controller.borrow().surface())
    }

    /// Wraps a controller with a named enabled text/caret trigger.
    ///
    /// Starts with no actions, icons or SDF material request, and clear local hover
    /// and focus flags. Construction does not open or reset the supplied controller.
    pub fn new(controller: DropdownMenuHandle, label: &str) -> Self {
        Self {
            id: WidgetInternalId::new(),
            controller,
            label: label.to_string(),
            trigger_icons: None,
            actions: Vec::new(),
            action_slots: Vec::new(),
            action_projections: Vec::new(),
            disabled: false,
            action_gate_revision: 0,
            focused: false,
            hovered: false,
            overlay: MenuSurfaceOverlay::new(),
            sdf_trigger: false,
            sdf_request: Default::default(),
        }
    }

    /// Uses separate Light/Dark registry icons instead of label/caret artwork.
    ///
    /// The constructor label remains the descriptive name and fitted visible fallback
    /// when the selected icon is absent. Ordinary trigger allocation, input, enabledness
    /// and popup behavior are preserved.
    pub fn with_icon_trigger(mut self, light: IconId, dark: IconId) -> Self {
        self.trigger_icons = Some((light, dark));
        self
    }

    /// Replaces declared actions, closing an open local popup first.
    ///
    /// Clears the previous managed slots/projections and stores the supplied tree.
    /// The caller still owns ordinary retained invalidation and any new enrollment;
    /// this setter does not request framework Capture release.
    pub fn set_actions(&mut self, actions: Vec<MenuItem>) {
        if self.controller.borrow().is_open() {
            self.dismiss();
        }
        self.actions = actions;
        self.action_slots.clear();
        self.action_projections.clear();
    }

    /// Installs owner-validated managed slot identities alongside their declarations.
    pub(crate) fn set_managed_action_slots(&mut self, actions: Vec<MenuItem>, slots: Vec<MenuItemId>) {
        self.set_actions(actions);
        self.action_slots = slots;
    }

    /// Returns the actual shared surface's current session identity.
    pub(crate) fn action_session(&self) -> u64 {
        self.controller.borrow().surface().session()
    }

    /// Reports local controller visibility for action publication.
    pub(crate) fn action_menu_open(&self) -> bool {
        self.controller.borrow().is_open()
    }

    /// Publishes changed owner facts and updates an open effective projection.
    pub(crate) fn publish_actions(&mut self, projections: Vec<(MenuItemId, Option<ActionProjection>)>) -> bool {
        // Equal owner facts are quiescent; an open session receives only changed projection.
        if self.action_projections == projections {
            return false;
        }

        let mut controller = self.controller.borrow_mut();
        let changed = controller.is_open() && controller.surface_mut().publish_actions(projections.clone());
        self.action_projections = projections;

        changed
    }

    /// Stores the local disabled gate and retires popup/press state when disabled.
    ///
    /// A changed gate advances activation qualification. Repeating true still performs
    /// local dismissal; this setter does not request framework Capture release or
    /// schedule layout/paint. Mounted availability remains with its existing owner.
    pub fn set_disabled(&mut self, disabled: bool) {
        if self.disabled != disabled {
            self.action_gate_revision += 1;
        }

        self.disabled = disabled;
        if disabled {
            self.dismiss();
        }
    }

    /// Returns the local availability gate.
    pub(crate) fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Returns the revision used to retire input-derived activation after gate changes.
    pub(crate) fn action_gate_revision(&self) -> u64 {
        self.action_gate_revision
    }

    /// Selects the existing theme-following V3 command-trigger material.
    ///
    /// This changes trigger presentation only; action, input and popup ownership stay
    /// with the ordinary control.
    pub fn with_sdf_trigger(mut self) -> Self {
        self.sdf_trigger = true;
        self
    }

    /// Returns a material-request snapshot only for an SDF trigger.
    pub(crate) fn sdf_request_snapshot(&self) -> Option<ButtonSdfRequestSnapshot> {
        self.sdf_trigger.then(|| self.sdf_request.snapshot()).flatten()
    }

    /// Applies the existing availability owner's gate through the ordinary setter.
    pub(crate) fn apply_availability_policy(&mut self, enabled: bool) {
        self.set_disabled(!enabled);
    }

    /// Retires local Capture presentation while preserving an already emitted result.
    fn dismiss(&mut self) {
        self.controller.borrow_mut().retire_capture();
        self.overlay.reset_press();
    }

    /// Paints the actual-theme icon or fitted descriptive fallback inside its allocation.
    fn paint_icon_trigger_content(&self, cx: &mut PaintContext, rect: RectF, color: Color, z: u32) {
        // The icon variant must exist and have positive actual content extent.
        let Some((light, dark)) = self.trigger_icons else { return };

        let available = (rect.width.min(rect.height) - 4.0).max(0.0);
        if available == 0.0 {
            return;
        }

        cx.scene.begin_clip(rect, None);

        let id = if cx.theme.is_dark() { dark } else { light };

        if let Some(icon) = cx.icon_registry.get(id) {
            let size = IconSize::M.logical_px().min(available);
            cx.scene
                .push_icon(cx.icon_registry.presentation(icon, size), rect.x + (rect.width - size) * 0.5, rect.y + (rect.height - size) * 0.5, size, color, z);
        } else {
            let mut font = cx.theme.ui_value(cx.theme.typography.font_size);
            let mut run = font.shape(cx.text_engine, &self.label);
            let width = (rect.width - 4.0).max(0.0);

            if run.width > width && run.width > 0.0 {
                font.size *= width / run.width;
                run = font.shape(cx.text_engine, &self.label);
            }

            let metrics = font.run_metrics(cx.text_engine, &run, None).expect("trigger icon fallback metrics");
            let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset);

            cx.text_engine
                .draw(&run, rect.x + (rect.width - run.width) * 0.5, baseline_y - metrics.ascent, color, z, cx.scene);
        }

        cx.scene.end_clip();
    }

    /// Consumes an admitted V3 material or the ordinary pending/disabled fallback.
    fn paint_sdf_trigger(&self, cx: &mut PaintContext, rect: RectF) {
        let request = self.sdf_request_snapshot();
        let material = request
            .and_then(|request| cx.button_sdf_material(request.revision))
            .filter(|input| input.key.metrics().final_logical_rect == rect)
            .and_then(|input| input.image.as_ref())
            .cloned();

        let scale = cx.scale_factor;
        let open = self.controller.borrow().is_open();
        let enabled = !self.disabled;
        let content = if enabled { cx.theme.colors.controls.text } else { cx.theme.colors.typography.muted };
        let key = SceneNodeKey::from(self.id.0);

        if let Some(image) = &material {
            cx.scene
                .push_admitted_image(image.coverage, &image.binding, image.uv, Color::from_hex(0xffffff), 0, Some(key));
        } else {
            // Ordinary pending/disabled presentation is never claimed as V3 Ready.
            cx.scene
                .push_rounded_rect(rect, cx.theme.colors.controls.background, RoundedCorners::uniform(3.0), 0, Some(key));
        }

        if self.trigger_icons.is_some() {
            self.paint_icon_trigger_content(cx, rect, content, 3);
        } else {
            let trailing = rect.width.min(22.0).max(0.0);
            let seam = crate::core::math::snap_to_physical(rect.x + rect.width - trailing, scale);
            cx.scene.begin_clip(rect, Some(RoundedCorners::uniform(3.0)));

            if rect.width > trailing && rect.height > 12.0 {
                cx.scene
                    .push_rect(RectF::new(seam, rect.y + 6.0, 1.0 / scale, rect.height - 12.0), cx.theme.colors.borders.subtle, 1, None);
            }

            let label_rect = RectF::new(rect.x, rect.y, (seam - rect.x).max(0.0), rect.height);
            cx.scene.begin_clip(label_rect, None);
            let (run, metrics) = shape_trigger_caption(cx, &self.label);
            let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset);

            cx.text_engine
                .draw(&run, label_rect.x + (label_rect.width - run.width) * 0.5, baseline_y - metrics.ascent, content, 2, cx.scene);
            cx.scene.end_clip();

            let caret_rect = RectF::new(seam, rect.y, (rect.x + rect.width - seam).max(0.0), rect.height);
            cx.scene.begin_clip(caret_rect, None);

            if let Some(icon) = cx.icon_registry.get(IconId::CHEVRON_DOWN) {
                let size = IconSize::S.logical_px();
                let color = if enabled && open { cx.theme.colors.accents.primary } else { content };
                cx.scene
                    .push_icon(cx.icon_registry.presentation(icon, size), caret_rect.x + (caret_rect.width - size) * 0.5, rect.y + (rect.height - size) * 0.5, size, color, 3);
            }
            cx.scene.end_clip();
            cx.scene.end_clip();
        }

        let border = if enabled && open {
            Some(cx.theme.colors.accents.primary)
        } else if enabled && self.hovered {
            Some(cx.theme.colors.controls.border_hover)
        } else if material.is_none() {
            Some(cx.theme.colors.controls.border)
        } else {
            None
        };

        if let Some(color) = border {
            cx.scene
                .push_border_rounded_rect(rect, color, 1.0 / scale, RoundedCorners::uniform(3.0), 4, None);
        }

        if enabled && cx.has_focus_cue() {
            let (color, width) = cx.theme.control_border(true, false, false);
            cx.scene.push_border_rounded_rect(rect, color, width, RoundedCorners::uniform(3.0), 5, None);
        }
    }
}

impl WidgetDowncast for DropdownMenu {
    /// Exposes this concrete trigger for immutable widget downcasting.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Exposes this concrete trigger for mutable widget downcasting.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for DropdownMenu {
    /// Retires local popup and pending pointer-press state on unmount.
    fn on_unmount(&mut self) {
        self.dismiss();
    }

    /// Clears local hover on mount without opening the menu.
    fn on_mount(&mut self) {
        self.hovered = false;
    }

    /// Resolves trigger height using the same text metrics and vertical fit as Button.
    ///
    /// Text triggers fill finite maximum width or use the existing popup minimum;
    /// icon triggers prefer the resolved height as width, bounded by constraints.
    /// Popup measurement does not change this trigger allocation.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let font_size = cx.theme.typography.font_size;
        let font = cx.theme.ui_value(font_size);
        let run = font.shape(cx.text_engine, &self.label);
        let metrics = font.run_metrics(cx.text_engine, &run, None).expect("dropdown trigger metrics");
        let content_height = compute_control_line_height(cx.theme.typography.line_height, &metrics, cx.theme.typography.baseline_offset);
        let natural_height = cx
            .theme
            .button_control_fit()
            .map_or(content_height + 2.0 * cx.theme.geometry.button.padding_y, |fit| fit.natural_height(content_height));
        let height = natural_height.min(constraints.max_height).max(constraints.min_height);

        let width = if self.trigger_icons.is_some() {
            height.min(constraints.max_width).max(constraints.min_width)
        } else if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            POPUP_MIN_WIDTH
        };

        LayoutResult::fit(Size::new(width, height))
    }

    /// Paints the ordinary or selected V3 trigger from current theme/state.
    ///
    /// Icon artwork or descriptive fallback remains clipped to the actual trigger;
    /// this callback does not prepare popup geometry or mutate application state.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if self.sdf_trigger {
            self.paint_sdf_trigger(cx, rect);
            return;
        }

        if self.stock_text_trigger(cx.theme) {
            super::combo_box::visual::paint_command_trigger(
                cx.theme,
                cx,
                rect,
                &self.label,
                !self.disabled,
                !self.disabled && self.hovered,
                self.controller.borrow().is_open(),
                0,
            );
            return;
        }

        paint_trigger_chrome(
            cx,
            rect,
            if self.trigger_icons.is_some() { "" } else { &self.label },
            &TriggerChromeFlags {
                enabled: !self.disabled,
                hovered: !self.disabled && self.hovered,
                pressed: false,
                // SPEC-HAL-012/328: current framework owner and cue eligibility.
                focused: !self.disabled && cx.has_focus_cue(),
                open:    self.controller.borrow().is_open(),
            },
            &TriggerChromeAdornments {
                caret: self.trigger_icons.is_none(),
            },
        );

        if self.trigger_icons.is_some() {
            let color = if self.disabled { cx.theme.disabled_control_ink() } else { cx.theme.colors.list.text };
            self.paint_icon_trigger_content(cx, rect, color, crate::core::paint::LAYER_CONTENT + 3);
        }
    }

    /// Publishes changed V3 material demand during ordinary Update.
    ///
    /// A refused publication retains the prior request and emits its existing
    /// diagnostic. Paint is invalidated only when the request snapshot changes.
    fn update(&mut self, _: f32, cx: &mut UpdateContext) {
        if self.sdf_trigger
            && let Some(theme) = cx.theme()
        {
            let before = self.sdf_request.snapshot();

            if let Err(error) = self.sdf_request.publish_v3(!self.disabled, theme.is_dark()) {
                tracing::error!(?error, "DropdownMenu V3 request refused; prior publication retained");
            }

            if self.sdf_request.snapshot() != before {
                cx.invalidate_paint();
            }
        }
    }

    /// Paints an open controller using finalized popup geometry and sidecars.
    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        let ctrl = self.controller.borrow();

        if !ctrl.is_open() {
            return;
        }

        // Paint consumes finalized geometry; these legacy arguments do not prepare it.
        let min_width = rect.width.max(POPUP_MIN_WIDTH);
        self.overlay
            .paint(cx, ctrl.surface(), (rect.x, rect.y + rect.height), min_width, tree_widget_id, Some(rect), rect);
    }

    /// Handles target-phase enabled trigger or current popup input.
    ///
    /// Open-popup events delegate to the shared overlay. A terminal popup requests
    /// Capture release and emits any qualified managed token through the existing
    /// owner. Closed primary Down or admitted Enter/Space/Down requests Capture;
    /// opening itself executes no menu action.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Admission remains Target-only and enabled; popup routing grants no wider gate.
        if phase != EventPhase::Target {
            return false;
        }

        if self.disabled {
            return false;
        }

        let is_open = self.controller.borrow().is_open();

        if is_open {
            // Popup open: delegate all events to overlay (with keyboard navigation enabled).
            let mut ctrl = self.controller.borrow_mut();
            let (reply, changed) = self.overlay.handle_event_observed(cx, ctrl.surface_mut(), event, true);

            if let Some(consumed) = reply {
                if changed {
                    cx.invalidate_paint();
                }

                if !ctrl.is_open() {
                    cx.release_keyboard_capture();
                    if let Some(activation) = ctrl.surface_mut().take_action_activation() {
                        cx.emit_action_menu_activation(activation, ctrl.surface().session());
                    }
                }

                return consumed;
            }
            // Event not handled by overlay — fall through.
        }

        // Popup closed (or event not handled by overlay): handle trigger interactions.
        match event {
            Event::Pointer(pe) if pe.kind == PointerEventKind::Down && !is_open => {
                if pe.button == Some(PointerButton::Primary) {
                    cx.request_keyboard_capture();
                    return true;
                }
            }
            Event::Key(ke) if ke.is_down && !is_open => match ke.key_code {
                KeyCode::Enter | KeyCode::Space | KeyCode::Down => {
                    cx.request_keyboard_capture();
                    return true;
                }
                _ => {}
            },
            _ => {}
        }

        false
    }

    /// Returns the retained trigger identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Declares the trigger focusable while locally enabled.
    fn focusable(&self) -> bool {
        !self.disabled
    }

    /// Sets enabled hover and invalidates paint only on an actual hover change.
    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        if !self.disabled && !self.hovered {
            self.hovered = true;
            cx.invalidate_paint();
        }
    }

    /// Clears local hover and invalidates paint only when it was set.
    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        if self.hovered {
            self.hovered = false;
            cx.invalidate_paint();
        }
    }

    /// Records local focus without changing menu visibility.
    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
    }

    /// Clears local focus, cancels the real pointer press and retires the popup.
    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
        self.overlay.cancel_pointer_press(_cx);
        self.dismiss();
        _cx.invalidate_paint();
    }

    /// Declares Category E Capture eligibility while locally enabled.
    fn capture_eligible(&self) -> bool {
        !self.disabled
    }

    /// Opens the menu on actual framework Capture entry.
    ///
    /// A disabled trigger or missing current viewport rectangle requests release and
    /// opens nothing. Otherwise the current anchor, declarations and published action
    /// facts initialize the session before paint invalidation.
    fn on_capture_enter(&mut self, cx: &mut EventContext) {
        // Capture entry needs both the current enabled trigger and its canonical anchor.
        if self.disabled {
            cx.release_keyboard_capture();
            return;
        }

        let Some(anchor) = cx.widget_viewport_rect() else {
            cx.release_keyboard_capture();
            return;
        };

        let mut controller = self.controller.borrow_mut();
        controller.show_actions(anchor, self.actions.clone(), &self.action_slots);
        controller.surface_mut().publish_actions(self.action_projections.clone());
        cx.invalidate_paint();
    }

    /// Cancels pointer qualification and retires local popup state on Capture leave.
    fn on_capture_leave(&mut self, cx: &mut EventContext) {
        self.overlay.cancel_pointer_press(cx);
        self.dismiss();
        cx.invalidate_paint();
    }

    /// Declares enabled trigger activation eligibility for the existing Category E route.
    fn accepts_keyboard_activation(&self) -> bool {
        !self.disabled
    }

    /// Requests the same ordinary Capture entry when an enabled activation is admitted.
    fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
        // Category-E entry is the sole opening authority (including Space).
        if !self.disabled {
            cx.request_keyboard_capture();
        }
    }

    /// Keeps the trigger in ordinary hit testing; availability/input owners retain gating.
    fn hit_testable(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropdown_menu_focus_cue_follows_framework_owner_and_policy() {
        use crate::{
            core::{
                app::{RetainedSceneTestFrame, RetainedSceneTestHarness},
                event::{FusedInputEvent, InteractionDomains, PointerButtonsState, PointerDevice, PointerId, UiInteractionPolicy, WindowId},
                event_router::EventRouter,
                icons::builtin_registry,
                paint::{Color, LAYER_CONTENT},
                scene::SceneNode,
                text_engine::TextEngine,
                theme::Theme,
                widget_tree::WidgetTree,
            },
            model::dropdown_menu::dropdown_menu_handle,
            platform::font_manager_text_engine::FontManagerTextEngine,
            runtime::binding_registry::BindingRegistry,
            widgets::{flex::Flex, label::Label},
        };
        use std::{rc::Rc, sync::Arc};
        use web_time::Instant;

        fn menu(tree: &WidgetTree, node: NodeId) -> &DropdownMenu {
            tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
        }
        fn composition(frame: &RetainedSceneTestFrame) -> Arc<[SceneNode]> {
            let [SceneNode::RetainedFragment(root)] = frame.scene_root.as_slice() else {
                panic!()
            };
            root.children.clone()
        }
        let (controller, sink) = dropdown_menu_handle();
        let mut trigger = DropdownMenu::new(controller.clone(), "Actions");
        trigger.set_actions(vec![MenuItem::ActionRow {
            id:       7,
            label:    "Run action".into(),
            icon:     None,
            shortcut: None,
            disabled: false,
            submenu:  None,
        }]);
        let (disabled_controller, disabled_sink) = dropdown_menu_handle();
        let mut disabled_trigger = DropdownMenu::new(disabled_controller.clone(), "Actions");
        disabled_trigger.set_actions(trigger.actions.clone());
        disabled_trigger.set_disabled(true);
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_spacing(12.0)), None, 0);
        let node = tree.add_child(root, Box::new(trigger), None, 0);
        let peer = tree.add_child(root, Box::new(Label::new("Stable peer")), None, 1);
        let disabled_node = tree.add_child(root, Box::new(disabled_trigger), None, 2);
        let [root_id, owner, peer_id, disabled_owner] = [root, node, peer, disabled_node].map(|id| tree.node(id).unwrap().id);
        let geometry = |tree: &WidgetTree| {
            [root, node, peer, disabled_node].map(|id| {
                let entry = tree.node(id).unwrap();
                (entry.id, entry.widget.id(), tree.get_absolute_paint_rect(id).unwrap(), entry.layout_epoch)
            })
        };
        let mut theme = Theme::default();
        theme.focus_ring.focused_width = 3.0;
        let icons = builtin_registry();
        let mut text = FontManagerTextEngine::new();
        let mut router = EventRouter::new();
        let mut harness = RetainedSceneTestHarness::new();
        let mut pointer_domains = InteractionDomains::with_ui_interaction_policy(UiInteractionPolicy::PointerDriven);
        macro_rules! frame {
            ($domains:expr) => {
                harness.frame_with_appearance(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(300.0, 140.0)),
                    &theme,
                    &mut text,
                    &icons,
                    $domains,
                    WindowId::PRIMARY,
                )
            };
        }
        let initial = frame!(&pointer_domains);
        let bounds = geometry(&tree);
        let rect = bounds[1].2;
        let disabled_rect = bounds[3].2;
        let snapped = |rect: RectF| RectF::new(rect.x.round(), rect.y.round(), rect.right().round() - rect.x.round(), rect.bottom().round() - rect.y.round());
        let face = snapped(rect);
        let disabled_face = snapped(disabled_rect);
        let hit = |tree: &WidgetTree| {
            let result = tree.hit_test(rect.x + 2.0, rect.y + rect.height * 0.5).unwrap();
            (result.widget_id, result.local_pos, result.absolute_bounds)
        };
        let original_hit = hit(&tree);
        let ordinary = |nodes: &[SceneNode]| {
            let fills = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::RoundedRect(face) => Some((face.rect, face.color, face.radius, face.z_index)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let borders = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::BorderRect(border) if border.z_index != LAYER_CONTENT + 4 => {
                        Some((border.rect, border.fill_color, border.border_color, border.border_width, border.radius, border.z_index))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let labels = nodes
                .iter()
                .flat_map(|node| match node {
                    SceneNode::Clip(clip) => clip.children.iter(),
                    _ => std::slice::from_ref(node).iter(),
                })
                .filter_map(|node| match node {
                    SceneNode::Text(text) => Some((text.text.clone(), text.position, text.font_size, text.color, text.z_index)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            (fills, borders, labels)
        };
        let mut previous = harness.local_fragment(owner).unwrap();
        let resting = ordinary(&previous);
        assert_eq!(resting.0, vec![(face, Color::from_hex(0x3b3d40).into(), 2.0, LAYER_CONTENT)]);
        assert_eq!(resting.1.len(), 1);
        assert_eq!(resting.1[0].0, face);
        assert_eq!(resting.1[0].2, Color::from_hex(0x56595d).into());
        assert_eq!((resting.1[0].3, resting.1[0].4, resting.1[0].5), (1.0, 2.0, LAYER_CONTENT + 1));
        assert_eq!(resting.1[0].1.a, 0.0);
        assert_eq!(resting.2.iter().map(|text| text.0.to_string()).collect::<Vec<_>>(), vec!["Actions".to_string()]);
        assert!(
            previous.iter().any(|node| matches!(node,
                SceneNode::Clip(clip) if clip.children.iter().any(|child| matches!(child, SceneNode::Path(_)))
            )),
            "registered vector caret inside its clip, no shaped glyph"
        );
        let peer_fragment = harness.local_fragment(peer_id).unwrap();
        let root_fragment = harness.local_fragment(root_id).unwrap();
        let disabled_fragment = harness.local_fragment(disabled_owner).unwrap();
        let disabled_snapshot = ordinary(&disabled_fragment);
        let disabled_value = menu(&tree, disabled_node);
        assert!(disabled_value.disabled);
        assert!(!disabled_value.focusable() && !disabled_value.accepts_keyboard_activation());
        assert!(!disabled_value.focused);
        assert!(
            disabled_fragment
                .iter()
                .all(|node| !matches!(node, SceneNode::BorderRect(border) if border.z_index == LAYER_CONTENT + 4))
        );
        assert_eq!(
            disabled_snapshot.0,
            resting
                .0
                .iter()
                .map(|(_, _, radius, z)| (disabled_face, Color::from_hex(0x2d2f31).into(), *radius, *z))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            disabled_snapshot.1,
            resting
                .1
                .iter()
                .map(|(_, fill, _, width, radius, z)| (disabled_face, *fill, Color::from_hex(0x3a3c3f).into(), *width, *radius, *z))
                .collect::<Vec<_>>()
        );
        assert_eq!(disabled_snapshot.2.len(), 1);
        for (disabled, enabled) in disabled_snapshot.2.iter().zip(&resting.2) {
            assert_eq!(disabled.0, enabled.0);
            assert_eq!(disabled.1, crate::core::math::Point::new(enabled.1.x + disabled_rect.x - rect.x, enabled.1.y + disabled_rect.y - rect.y,));
            assert_eq!((disabled.2, disabled.4), (enabled.2, enabled.4));
            let enabled_metrics = text.font_metrics(enabled.2);
            let disabled_metrics = text.font_metrics(disabled.2);
            assert_eq!((disabled_metrics.ascent, disabled_metrics.descent), (enabled_metrics.ascent, enabled_metrics.descent));
            let enabled_run = text.shape(&enabled.0, enabled.2);
            let disabled_run = text.shape(&disabled.0, disabled.2);
            assert_eq!((disabled_run.width, disabled_run.height), (enabled_run.width, enabled_run.height));
            assert_eq!(enabled.3, theme.colors.controls.text.into());
            assert_eq!(disabled.3, Color::from_hex(0x5c5f62).into(), "disabled trigger ink for {}", disabled.0);
        }
        let mut composed = composition(&initial);
        let check_projection = |nodes: &[SceneNode], focused: bool, phase: &str| {
            let rings = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::BorderRect(border) if border.z_index == LAYER_CONTENT + 4 => Some(border),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(rings.len(), usize::from(focused), "{phase}: trigger cue must follow current framework owner and construction-time policy");
            if focused {
                let ring = rings[0];
                assert_eq!(ring.rect, face);
                assert_eq!(ring.border_color, theme.colors.borders.focus.into());
                assert_eq!(ring.border_width, theme.focus_ring.focused_width);
                assert_eq!(ring.radius, 2.0);
                assert_eq!((ring.fill_color.r, ring.fill_color.g, ring.fill_color.b, ring.fill_color.a), (0.0, 0.0, 0.0, 0.0));
                assert_eq!(ring.z_index, LAYER_CONTENT + 4);
            }
            assert_eq!(ordinary(nodes), resting);
        };
        let check_stable = |tree: &WidgetTree, harness: &RetainedSceneTestHarness| {
            assert_eq!(geometry(tree), bounds);
            assert_eq!(hit(tree), original_hit);
            assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(peer_id).unwrap()));
            assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(root_id).unwrap()));
            assert!(Arc::ptr_eq(&disabled_fragment, &harness.local_fragment(disabled_owner).unwrap()));
            assert_eq!(ordinary(&harness.local_fragment(disabled_owner).unwrap()), disabled_snapshot);
            let disabled = menu(tree, disabled_node);
            assert!(disabled.disabled && !disabled.focused);
            assert!(!disabled.focusable() && !disabled.accepts_keyboard_activation());
            assert!(!disabled.needs_update() && !disabled.needs_animation());
            assert_eq!(tree.get_absolute_paint_rect(disabled_node), Some(disabled_rect));
            assert_eq!(disabled.label, "Actions");
            assert!(Rc::ptr_eq(&disabled.controller, &disabled_controller));
            let [
                MenuItem::ActionRow {
                    id,
                    label,
                    icon,
                    shortcut,
                    disabled,
                    submenu,
                },
            ] = disabled.actions.as_slice()
            else {
                panic!()
            };
            assert_eq!((*id, label.as_str(), *disabled), (7, "Run action", false));
            assert!(icon.is_none() && shortcut.is_none() && submenu.is_none());
            let disabled_ctrl = disabled_controller.borrow();
            assert!(!disabled_ctrl.is_open() && disabled_ctrl.items().is_empty());
            assert_eq!(disabled_ctrl.anchor_rect(), None);
            assert_eq!(disabled_sink.get(), None);
            let value = menu(tree, node);
            assert_eq!(value.label, "Actions");
            assert!(!value.disabled);
            assert_eq!(tree.get_absolute_paint_rect(node), Some(rect));
            assert!(Rc::ptr_eq(&value.controller, &controller));
            assert!(value.capture_eligible());
            assert!(value.paints_own_focus_indicator());
            assert!(!value.needs_update() && !value.needs_animation());
            let [
                MenuItem::ActionRow {
                    id,
                    label,
                    icon,
                    shortcut,
                    disabled,
                    submenu,
                },
            ] = value.actions.as_slice()
            else {
                panic!()
            };
            assert_eq!((*id, label.as_str(), *disabled), (7, "Run action", false));
            assert!(icon.is_none() && shortcut.is_none() && submenu.is_none());
            let ctrl = controller.borrow();
            assert!(!ctrl.is_open() && ctrl.items().is_empty());
            assert_eq!(ctrl.anchor_rect(), None);
            assert_eq!(sink.get(), None);
            assert!(!tree.node(node).unwrap().dirty_layout);
        };
        let changed = |result: &RetainedSceneTestFrame, harness: &RetainedSceneTestHarness, previous: &Arc<[SceneNode]>, composed: &Arc<[SceneNode]>| {
            assert!(result.scene_built && !result.needs_next_frame);
            assert!(!Arc::ptr_eq(previous, &harness.local_fragment(owner).unwrap()));
            let next = composition(result);
            assert!(!Arc::ptr_eq(composed, &next));
            assert!(Arc::ptr_eq(&disabled_fragment, &harness.local_fragment(disabled_owner).unwrap()));
            next
        };
        macro_rules! idle {
            ($domains:expr) => {{
                let local = harness.local_fragment(owner).unwrap();
                let idle = frame!($domains);
                assert!(!idle.scene_built && !idle.visual_changed && !idle.needs_next_frame);
                assert!(Arc::ptr_eq(&local, &harness.local_fragment(owner).unwrap()));
                assert!(!router.continuous_frames_requested());
                check_stable(&tree, &harness);
            }};
        }
        assert!(!menu(&tree, node).focused);
        check_projection(&previous, false, "unfocused PointerDriven");
        router.request_focus_for_widget(&mut tree, owner, pointer_domains.primary_state_mut());
        assert_eq!(pointer_domains.primary_state().focus_manager.focused(), Some(owner));
        assert!(menu(&tree, node).focused);
        let pointer = frame!(&pointer_domains);
        let fragment = harness.local_fragment(owner).unwrap();
        check_projection(&fragment, false, "first focused PointerDriven frame");
        assert!(menu(&tree, node).focused);
        composed = changed(&pointer, &harness, &previous, &composed);
        previous = fragment;
        assert!(router.continuous_frames_requested());
        router.reset_continuous_frames_request();
        idle!(&pointer_domains);

        let mut navigation_domains = InteractionDomains::new();
        router.request_focus_for_widget(&mut tree, owner, navigation_domains.primary_state_mut());
        assert_eq!(navigation_domains.primary_state().focus_manager.focused(), Some(owner));
        let navigation = frame!(&navigation_domains);
        let fragment = harness.local_fragment(owner).unwrap();
        check_projection(&fragment, true, "first focused NavigationAndCapture frame");
        assert!(menu(&tree, node).focused);
        composed = changed(&navigation, &harness, &previous, &composed);
        previous = fragment;
        assert!(router.continuous_frames_requested());
        router.reset_continuous_frames_request();
        idle!(&navigation_domains);

        navigation_domains.primary_state_mut().focus_manager.set_focus(None);
        assert!(menu(&tree, node).focused);
        assert!(!tree.node(node).unwrap().dirty_paint);
        assert!(!tree.node(root).unwrap().dirty_composition);
        let lost = frame!(&navigation_domains);
        let fragment = harness.local_fragment(owner).unwrap();
        check_projection(&fragment, false, "owner None without widget callback");
        assert!(menu(&tree, node).focused);
        composed = changed(&lost, &harness, &previous, &composed);
        previous = fragment;
        idle!(&navigation_domains);

        navigation_domains.primary_state_mut().focus_manager.set_focus(Some(owner));
        assert!(menu(&tree, node).focused);
        assert!(!tree.node(node).unwrap().dirty_paint);
        assert!(!tree.node(root).unwrap().dirty_composition);
        let restored = frame!(&navigation_domains);
        let fragment = harness.local_fragment(owner).unwrap();
        check_projection(&fragment, true, "owner restored without widget callback");
        assert!(menu(&tree, node).focused);
        changed(&restored, &harness, &previous, &composed);
        idle!(&navigation_domains);
        assert_eq!(navigation_domains.primary_state().focus_manager.focused(), Some(owner));
        assert!(
            navigation_domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE)
                .is_none()
        );
        assert!(
            pointer_domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE)
                .is_none()
        );
        assert_eq!(sink.get(), None);

        let focus_borders = |nodes: &[SceneNode]| {
            nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::BorderRect(border) if border.z_index == LAYER_CONTENT + 4 => {
                        Some((border.rect, border.fill_color, border.border_color, border.border_width, border.radius, border.z_index))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let focused_fragment = harness.local_fragment(owner).unwrap();
        let focused_borders = focus_borders(&focused_fragment);
        let hover_composed = composition(&restored);
        let mut bindings = BindingRegistry::new();
        let time = Instant::now();
        let pointer_move = |rect: RectF, x: f32| FusedInputEvent::PointerMove {
            window_id: WindowId::PRIMARY,
            time,
            pos: crate::core::math::Point::new(rect.x + x, rect.y + rect.height * 0.5),
            delta: (0.0, 0.0),
            device: PointerDevice::Mouse,
            buttons: PointerButtonsState {
                primary:   false,
                secondary: false,
                auxiliary: false,
            },
        };
        assert_ne!(theme.colors.controls.background_hover, theme.colors.controls.background);
        router.route_input_event(&mut tree, pointer_move(rect, 2.0), Some(root), &mut text, None, navigation_domains.primary_state_mut(), &mut bindings);
        assert_eq!(navigation_domains.primary_state().hovered_widget, Some(owner));
        let hovered = frame!(&navigation_domains);
        let hover_fragment = harness.local_fragment(owner).unwrap();
        assert_eq!(
            ordinary(&hover_fragment).0,
            vec![(face, Color::from_hex(0x474a4d).into(), 2.0, LAYER_CONTENT)],
            "routed enabled hover uses the raised-control hover face"
        );
        let mut hover_ordinary = resting.clone();
        hover_ordinary.0[0].1 = Color::from_hex(0x474a4d).into();
        hover_ordinary.1[0].2 = Color::from_hex(0x6c7074).into();
        assert_eq!(ordinary(&hover_fragment), hover_ordinary);
        assert_eq!(focus_borders(&hover_fragment), focused_borders);
        let hover_composed = changed(&hovered, &harness, &focused_fragment, &hover_composed);
        check_stable(&tree, &harness);
        assert!(!router.continuous_frames_requested());
        idle!(&navigation_domains);

        router.route_input_event(&mut tree, pointer_move(rect, 4.0), Some(root), &mut text, None, navigation_domains.primary_state_mut(), &mut bindings);
        assert_eq!(navigation_domains.primary_state().hovered_widget, Some(owner));
        assert!(!tree.node(node).unwrap().dirty_paint);
        idle!(&navigation_domains);
        assert!(Arc::ptr_eq(&hover_fragment, &harness.local_fragment(owner).unwrap()));

        router.clear_hover(&mut tree, navigation_domains.primary_state_mut());
        assert_eq!(navigation_domains.primary_state().hovered_widget, None);
        let cleared = frame!(&navigation_domains);
        let cleared_fragment = harness.local_fragment(owner).unwrap();
        check_projection(&cleared_fragment, true, "clear_hover retains framework focus");
        assert_eq!(focus_borders(&cleared_fragment), focused_borders);
        changed(&cleared, &harness, &hover_fragment, &hover_composed);
        check_stable(&tree, &harness);
        idle!(&navigation_domains);

        router.route_input_event(
            &mut tree,
            pointer_move(disabled_rect, 2.0),
            Some(root),
            &mut text,
            None,
            navigation_domains.primary_state_mut(),
            &mut bindings,
        );
        assert_eq!(navigation_domains.primary_state().hovered_widget, None);
        let disabled_enter = frame!(&navigation_domains);
        assert!(!disabled_enter.scene_built && !disabled_enter.visual_changed && !disabled_enter.needs_next_frame);
        let disabled_enter_fragment = harness.local_fragment(disabled_owner).unwrap();
        assert!(Arc::ptr_eq(&disabled_fragment, &disabled_enter_fragment));
        assert_eq!(ordinary(&disabled_enter_fragment), disabled_snapshot);
        assert!(focus_borders(&disabled_enter_fragment).is_empty());
        assert!(Arc::ptr_eq(&cleared_fragment, &harness.local_fragment(owner).unwrap()));
        assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(peer_id).unwrap()));
        assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(root_id).unwrap()));
        assert_eq!(geometry(&tree), bounds);
        assert_eq!(hit(&tree), original_hit);
        let disabled_hit = tree.hit_test(disabled_rect.x + 2.0, disabled_rect.y + disabled_rect.height * 0.5).unwrap();
        assert_eq!(disabled_hit.widget_id, disabled_owner);
        assert_eq!(disabled_hit.absolute_bounds, (disabled_rect.x, disabled_rect.y, disabled_rect.width, disabled_rect.height));
        for (node, expected_disabled, controller, sink) in [(node, false, &controller, &sink), (disabled_node, true, &disabled_controller, &disabled_sink)] {
            let value = menu(&tree, node);
            assert_eq!(value.disabled, expected_disabled);
            assert_eq!(value.label, "Actions");
            assert_eq!(value.actions.len(), 1);
            assert!(!value.needs_update() && !value.needs_animation());
            assert!(!tree.node(node).unwrap().dirty_layout);
            assert!(Rc::ptr_eq(&value.controller, controller));
            let ctrl = controller.borrow();
            assert!(!ctrl.is_open() && ctrl.items().is_empty());
            assert_eq!(ctrl.anchor_rect(), None);
            assert_eq!(sink.get(), None);
        }
        assert_eq!(navigation_domains.primary_state().focus_manager.focused(), Some(owner));
        assert!(menu(&tree, node).focused && !menu(&tree, disabled_node).focused);
        assert!(
            navigation_domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE)
                .is_none()
        );
        assert!(!router.continuous_frames_requested());
        let disabled_idle = frame!(&navigation_domains);
        assert!(!disabled_idle.scene_built && !disabled_idle.visual_changed && !disabled_idle.needs_next_frame);
        assert!(Arc::ptr_eq(&disabled_enter_fragment, &harness.local_fragment(disabled_owner).unwrap()));
        assert!(Arc::ptr_eq(&cleared_fragment, &harness.local_fragment(owner).unwrap()));
        assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(peer_id).unwrap()));
        assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(root_id).unwrap()));
        assert_eq!(geometry(&tree), bounds);
        assert_eq!(hit(&tree), original_hit);
        assert!(!router.continuous_frames_requested());

        theme.focus_ring = Theme::dark().focus_ring;
        tree.mark_subtree_dirty(root);
        frame!(&navigation_domains);
        fn stock_nodes(nodes: &[SceneNode]) -> Vec<&SceneNode> {
            nodes
                .iter()
                .flat_map(|node| match node {
                    SceneNode::Clip(clip) => stock_nodes(&clip.children),
                    SceneNode::RetainedFragment(fragment) => stock_nodes(&fragment.children),
                    _ => vec![node],
                })
                .collect()
        }
        let stock_edges = |nodes: &[SceneNode]| {
            stock_nodes(nodes)
                .into_iter()
                .filter_map(|node| match node {
                    SceneNode::BorderRect(edge) => Some((edge.rect, edge.fill_color, edge.border_color, edge.border_width, edge.radius, edge.z_index)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let focus = Color::from_hex(0x86c1dc).into();
        let clear = Color::TRANSPARENT.into();
        assert_eq!(
            stock_edges(&harness.local_fragment(owner).unwrap()),
            [
                (face, clear, focus, 1.0, 2.0, crate::core::paint::LAYER_FOCUS + 1),
                (face.expand(-1.0), clear, focus, 1.0, 1.0, crate::core::paint::LAYER_FOCUS + 2),
            ],
            "one actual selector edge and one inner cue band"
        );

        router.route_input_event(
            &mut tree,
            FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time,
                pos: rect.center(),
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            },
            Some(root),
            &mut text,
            None,
            navigation_domains.primary_state_mut(),
            &mut bindings,
        );
        frame!(&navigation_domains);
        assert!(controller.borrow().is_open());
        let open = harness.local_fragment(owner).unwrap();
        let nodes = stock_nodes(&open);
        let faces: Vec<_> = nodes
            .iter()
            .filter_map(|node| match node {
                SceneNode::RoundedRect(value) if value.rect == face => Some((value.rect, value.color, value.radius, value.z_index)),
                _ => None,
            })
            .collect();
        assert_eq!(faces, [(face, Color::from_hex(0x34363a).into(), 2.0, LAYER_CONTENT + 3)]);
        assert_eq!(
            stock_edges(&open),
            [
                (face, clear, Color::from_hex(0xd5d8da).into(), 1.0, 2.0, crate::core::paint::LAYER_FOCUS + 1),
                (face.expand(-1.0), clear, focus, 1.0, 1.0, crate::core::paint::LAYER_FOCUS + 2),
            ]
        );
        let arrows: Vec<_> = nodes
            .iter()
            .filter_map(|node| match node {
                SceneNode::Path(path) => Some(path),
                _ => None,
            })
            .collect();
        assert_eq!(arrows.len(), 1);
        assert!(arrows[0].is_stroke);
        let (x, y) = (rect.right() - theme.geometry.combo_box.affordance_width * 0.5, rect.center().y);
        let mut expected = crate::renderer::path::Path::new();
        expected.move_to(x - 3.0, y + 1.5);
        expected.line_to(x, y - 1.5);
        expected.line_to(x + 3.0, y + 1.5);
        let stroke = expected
            .build_stroke_mesh(crate::renderer::path::StrokeParams {
                width: 1.25,
                ..Default::default()
            })
            .unwrap();
        let actual = arrows[0].mesh.as_ref().unwrap();
        assert_eq!(actual.vertices, stroke.vertices);
        assert_eq!(actual.indices, stroke.indices);
        assert_eq!(tree.get_absolute_paint_rect(node), Some(rect));
    }

    #[test]
    fn trigger_heights_follow_real_button_metrics_constraints_and_centered_toolbar_bounds() {
        use crate::{
            core::{
                app::{EngineTicker, layout_tree},
                layout::{Alignment, FlexParams},
                rect_authority::LayoutAuthorityGuard,
                theme::{DensityMode, Theme},
                widget_tree::WidgetTree,
            },
            model::dropdown_menu::dropdown_menu_handle,
            platform::font_manager_text_engine::FontManagerTextEngine,
            widgets::{button::Button, flex::Flex},
        };

        fn layout(tree: &mut WidgetTree, root: NodeId, constraints: Constraints, theme: &Theme, text: &mut FontManagerTextEngine) -> Size {
            let now = std::time::Instant::now();
            let mut ticker = EngineTicker::new(now);
            ticker.begin_frame_at(now);

            let _layout = LayoutAuthorityGuard::enter();
            layout_tree(tree, root, constraints, theme, text, None)
        }

        fn trigger(label: &str, icon: bool, sdf: bool, enabled: bool) -> DropdownMenu {
            let (controller, _) = dropdown_menu_handle();
            let mut trigger = DropdownMenu::new(controller, label);
            if icon {
                trigger = trigger.with_icon_trigger(IconId::SUN, IconId::MOON);
            }
            if sdf {
                trigger = trigger.with_sdf_trigger();
            }
            trigger.set_disabled(!enabled);
            trigger
        }

        for density in [
            DensityMode::Compact,
            DensityMode::Regular,
            DensityMode::Comfortable,
            DensityMode::Intermediate30,
        ] {
            for dark in [false, true] {
                for changed_metrics in [false, true] {
                    let mut theme = if dark { Theme::dark_with_density(density) } else { Theme::light_with_density(density) };
                    if changed_metrics {
                        theme.typography.font_size += 7.0;
                        theme.typography.line_height += 5.0;
                        theme.typography.baseline_offset = 3.25;
                    }
                    let mut text = FontManagerTextEngine::new();

                    for sdf in [false, true] {
                        for enabled in [false, true] {
                            let mut tree = WidgetTree::new();
                            let root = tree.create_root(Box::new(Flex::row().with_align_items(Alignment::Center).with_spacing(8.0)), None, 0);
                            let button = tree.add_child(root, Box::new(Button::with_text("New task").with_enabled(enabled)), None, 0);
                            let actions = tree.add_child(root, Box::new(trigger("Actions", false, sdf, enabled)), None, 0);
                            let sort = tree.add_child(root, Box::new(trigger("Sort", false, sdf, enabled)), None, 0);
                            let icon = tree.add_child(root, Box::new(trigger("Theme", true, sdf, enabled)), None, 0);
                            tree.node_mut(actions).unwrap().flex = FlexParams::fixed(140.0);
                            tree.node_mut(sort).unwrap().flex = FlexParams::fixed(100.0);
                            layout(&mut tree, root, Constraints::tight(Size::new(800.0, 100.0)), &theme, &mut text);

                            let [button, actions, sort, icon] = [button, actions, sort, icon].map(|node| tree.get_absolute_paint_rect(node).unwrap());
                            if dark && !changed_metrics {
                                let expected = match density {
                                    DensityMode::Compact => Some(22.0),
                                    DensityMode::Regular => Some(26.0),
                                    DensityMode::Comfortable => Some(30.0),
                                    DensityMode::Intermediate30 => None,
                                };
                                if let Some(expected) = expected {
                                    assert_eq!(button.height, expected);
                                }
                            }
                            for rect in [actions, sort, icon] {
                                assert_eq!(
                                    (rect.y, rect.bottom()),
                                    (button.y, button.bottom()),
                                    "same centered toolbar bounds: {density:?}, dark={dark}, sdf={sdf}, enabled={enabled}, changed_metrics={changed_metrics}"
                                );
                            }
                            assert_eq!(icon.width, icon.height);

                            for constraints in [
                                Constraints::unbounded(),
                                Constraints::new(0.0, 200.0, 0.0, 18.0),
                                Constraints::new(0.0, 200.0, 45.0, 80.0),
                                Constraints::new(0.0, 200.0, 31.0, 31.0),
                                Constraints::new(0.0, 12.0, 0.0, 80.0),
                                Constraints::new(50.0, 80.0, 0.0, 80.0),
                            ] {
                                let mut reference_tree = WidgetTree::new();
                                let reference = reference_tree.create_root(Box::new(Button::with_text("New task").with_enabled(enabled)), None, 0);
                                let button_size = layout(&mut reference_tree, reference, constraints, &theme, &mut text);

                                for icon in [false, true] {
                                    let mut tree = WidgetTree::new();
                                    let root = tree.create_root(Box::new(trigger("Actions", icon, sdf, enabled)), None, 0);
                                    let actual = layout(&mut tree, root, constraints, &theme, &mut text);
                                    assert_eq!(actual.height, button_size.height, "same actual constrained Button height: {constraints:?}");
                                    assert!(actual.height >= constraints.min_height && actual.height <= constraints.max_height);
                                    let expected_width = if icon {
                                        actual.height.min(constraints.max_width).max(constraints.min_width)
                                    } else if constraints.max_width.is_finite() {
                                        constraints.max_width
                                    } else {
                                        POPUP_MIN_WIDTH
                                    };
                                    assert_eq!(actual.width, expected_width);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn trigger_captions_share_real_button_baseline_and_preserve_caret_geometry() {
        use crate::{
            core::{
                app::RetainedSceneTestHarness,
                event::{InteractionDomains, WindowId},
                scene::SceneNode,
                text_engine::TextEngine,
                theme::Theme,
                widget_tree::WidgetTree,
            },
            model::dropdown_menu::dropdown_menu_handle,
            platform::{font_manager::DesktopFont, font_manager_text_engine::FontManagerTextEngine},
            widgets::{button::Button, screen_host::ScreenHost},
        };

        fn paint(widget: Box<dyn Widget>, theme: &Theme, size: Size) -> Vec<SceneNode> {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
            let node = tree.add_child(root, widget, None, 0);
            let owner = tree.widget_id_for_node(node).unwrap();
            let mut harness = RetainedSceneTestHarness::new();
            let mut text = FontManagerTextEngine::new();
            let domains = InteractionDomains::new();
            harness.frame_with_appearance(
                &mut tree,
                root,
                Constraints::tight(size),
                theme,
                &mut text,
                &crate::core::icons::builtin_registry(),
                &domains,
                WindowId::PRIMARY,
            );
            assert_eq!(tree.get_absolute_paint_rect(node).unwrap().size(), size);
            harness.local_fragment(owner).unwrap().to_vec()
        }

        fn caption(nodes: &[SceneNode]) -> Option<(f32, f32)> {
            nodes.iter().find_map(|node| match node {
                SceneNode::Text(text) if text.text == "Actions" => Some((text.position.y, text.font_size)),
                SceneNode::Clip(clip) => caption(&clip.children),
                SceneNode::RetainedFragment(fragment) => caption(&fragment.children),
                _ => None,
            })
        }

        fn caption_binding(nodes: &[SceneNode]) -> Option<crate::core::text_engine::TextBinding> {
            nodes.iter().find_map(|node| match node {
                SceneNode::Text(text) if text.text == "Actions" => text.binding.clone(),
                SceneNode::Clip(clip) => caption_binding(&clip.children),
                SceneNode::RetainedFragment(fragment) => caption_binding(&fragment.children),
                _ => None,
            })
        }

        fn caret(nodes: &[SceneNode], output: &mut Vec<RectF>) {
            for node in nodes {
                match node {
                    SceneNode::Path(path) => output.push(path.path.bounds()),
                    SceneNode::Clip(clip) => caret(&clip.children, output),
                    SceneNode::RetainedFragment(fragment) => caret(&fragment.children, output),
                    _ => {}
                }
            }
        }

        for sdf in [false, true] {
            let mut reference_caret: [Option<Vec<RectF>>; 2] = [None, None];
            for (dark, offset) in [(false, 3.25), (false, 0.0), (true, Theme::dark().typography.baseline_offset), (true, 3.25)] {
                for enabled in [true, false] {
                    let mut theme = if dark { Theme::dark() } else { Theme::light() };
                    theme.typography.baseline_offset = offset;
                    let size = Size::new(120.0, 30.0);
                    let (controller, _) = dropdown_menu_handle();
                    let mut menu = DropdownMenu::new(controller, "Actions");
                    if sdf {
                        menu = menu.with_sdf_trigger();
                    }
                    menu.set_disabled(!enabled);
                    let menu = paint(Box::new(menu), &theme, size);
                    let button = paint(Box::new(Button::with_text("Actions").with_enabled(enabled)), &theme, size);
                    assert_eq!(caption(&menu), caption(&button), "same ordinary Button baseline: sdf={sdf}, enabled={enabled}, offset={offset}");

                    let mut geometry = Vec::new();
                    caret(&menu, &mut geometry);
                    assert!(!geometry.is_empty());
                    let reference_caret = &mut reference_caret[usize::from(dark)];
                    if let Some(reference) = reference_caret {
                        assert_eq!(geometry.as_slice(), reference.as_slice());
                    } else {
                        *reference_caret = Some(geometry);
                    }

                    let narrow = Size::new(30.0, 30.0);
                    let (controller, _) = dropdown_menu_handle();
                    let mut fallback = DropdownMenu::new(controller, "Actions").with_icon_trigger(IconId(u32::MAX), IconId(u32::MAX));
                    if sdf {
                        fallback = fallback.with_sdf_trigger();
                    }
                    fallback.set_disabled(!enabled);
                    let fallback = paint(Box::new(fallback), &theme, narrow);
                    let (actual_y, fitted_size) = caption(&fallback).unwrap();
                    assert!(fitted_size < theme.typography.font_size, "the actual descriptive fallback must fit this narrow trigger");
                    let mut text = FontManagerTextEngine::new();
                    let catalog = text.font_face_catalog().unwrap();
                    let expected = catalog.desktop_binding(DesktopFont::Medium, Default::default()).unwrap();
                    assert_eq!(caption_binding(&fallback), Some(expected.clone()), "actual Medium fallback binding in either palette");
                    let metrics = text.metrics_bound_text(fitted_size, &expected).unwrap();
                    let expected_y =
                        crate::core::text_engine::compute_control_text_baseline_y(narrow.height, metrics.ascent, metrics.descent, offset) - metrics.ascent;
                    assert!(
                        (actual_y - expected_y).abs() < 0.001,
                        "fallback uses its displayed font's metrics: dark={dark}, sdf={sdf}, enabled={enabled}, offset={offset}, size={fitted_size}, actual={actual_y}, expected={expected_y}"
                    );
                    let mut paths = Vec::new();
                    caret(&fallback, &mut paths);
                    assert!(paths.is_empty(), "the missing-icon fallback does not manufacture a vector icon");
                }
            }
        }
    }
}
