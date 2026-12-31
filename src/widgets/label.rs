// SPEC-HAL-011: Label (Text Display)

#[cfg(test)]
mod feedback_tests;
pub(crate) mod form_caption;
pub use form_caption::{FormCaptionError, FormCaptionStyle};

use crate::{
    core::{
        event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::Color,
        text_engine::UiText,
        text_selection::{ReadOnlyTextSelection, TextSelectionPolicy, hit_test_run, selection_spans},
        theme::Theme,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    platform::font_manager::DesktopFont,
    utils::id::WidgetInternalId,
};

/// Theme color used by a [`Label`] without a literal [`Label::color`] override.
///
/// The current theme supplies the foreground on each paint, including selected
/// text. Changing the theme's colors preserves text metrics (SPEC-HAL-011 INV-011-LABEL-COLOR-ROLE).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LabelColorRole {
    /// Ordinary text and values. This is the default.
    #[default]
    Primary,

    /// A field caption or supporting explanation.
    Secondary,

    /// Muted information.
    Muted,
}

/// Read-only text measured and painted through the shared text engine.
///
/// Font size and color follow the theme unless overridden. Use [`Self::with_color_role`]
/// for a caption that follows theme changes. Text selection is
/// absent by default and can be installed with [`Self::with_selection_policy`].
///
/// For text derived from the current model, declare a source with
/// [`ViewBuilder::label`](crate::core::composition::ViewBuilder::label).
/// [`ViewBuilder::text`](crate::core::composition::ViewBuilder::text) declares
/// literal text. Source computation and formatting precede checked equality.
/// Choose [`View::required`](crate::core::composition::View::required) when
/// later input depends on the output.
///
/// For an explicitly composed mount, use
/// [`WidgetTree::set_label_text`](crate::core::widget_tree::WidgetTree::set_label_text)
/// with its exact [`WidgetHandle`](crate::core::widget_tree::WidgetHandle).
/// WidgetTree owns installed controls, and both View and explicit updates use
/// that checked owner. It returns `Result<bool, WidgetAccessError>`.
/// `Ok(true)` changes text, clears prior selection and requests local layout
/// and paint. `Ok(false)` preserves equal text, selection and existing dirtiness.
/// An access refusal returns the original
/// [`WidgetAccessError`](crate::core::widget_tree::WidgetAccessError).
/// Ordinary borrowed text is copied only on change. An owned `String` can move
/// into the label, retaining the setter's existing selection-synchronization costs.
pub struct Label {
    id: WidgetInternalId,

    /// Displayed text. Use [`Self::set_text`] to keep an installed selection in sync.
    pub text: String,

    /// Font-size override in logical units; `None` uses `theme.typography.font_size`.
    /// An explicit style installed with [`Self::with_typography`] takes precedence.
    pub size: Option<f32>,

    /// Literal foreground. With `None`, the current [`LabelColorRole`] supplies the color.
    pub color: Option<Color>,

    color_role:      LabelColorRole,
    feedback_role:   Option<crate::core::theme::FeedbackTextRole>,
    typography:      Option<crate::core::paragraph::TextStyle>,
    paint_disabled:  bool,
    default_font:    DesktopFont,
    form_caption:    bool,
    omit_if_clipped: bool,
    panel_heading:   bool,

    /// Layout's request is also used by selection hit testing, which has no Theme.
    resolved_font: UiText,

    /// SPEC-HAL-315: Optional read-only text selection.
    /// None = no selection (default, zero overhead). Some = opt-in selectable.
    text_selection: Option<ReadOnlyTextSelection>,

    /// Optional ref/for target: when set, clicking the label dispatches a
    /// synthetic primary-button press to the target widget so a Label can
    /// activate a sibling Switch/Checkbox/Button.
    for_widget_id: Option<u64>,
}

impl Label {
    /// Select live semantic ink without changing text, metrics or selection.
    /// A literal color still wins.
    ///
    /// ```
    /// use halcyon::{core::theme::FeedbackTextRole, widgets::label::Label};
    /// let mut label = Label::new("Review the quantity").with_feedback_ink(FeedbackTextRole::Warning);
    /// assert!(!label.set_feedback_ink(Some(FeedbackTextRole::Warning)));
    /// assert!(label.set_feedback_ink(Some(FeedbackTextRole::Success)));
    /// ```
    pub fn with_feedback_ink(mut self, role: crate::core::theme::FeedbackTextRole) -> Self {
        self.feedback_role = Some(role);
        self
    }

    /// Change the semantic role silently. A true result requires local paint;
    /// equality is inert. None restores the existing LabelColorRole.
    pub fn set_feedback_ink(&mut self, role: Option<crate::core::theme::FeedbackTextRole>) -> bool {
        if self.feedback_role == role {
            return false;
        }
        self.feedback_role = role;
        true
    }

    /// The authored optional semantic role, independent of a literal color.
    pub fn feedback_ink(&self) -> Option<crate::core::theme::FeedbackTextRole> {
        self.feedback_role
    }

    /// Install a validated explicit style during construction.
    ///
    /// Its font size takes precedence over [`Self::size`] and the theme default.
    /// Returns a [`crate::core::text_engine::TextInputError`] if validation fails.
    pub fn with_typography(mut self, style: crate::core::paragraph::TextStyle) -> Result<Self, crate::core::text_engine::TextInputError> {
        style.validate()?;

        self.typography = Some(style);
        Ok(self)
    }

    /// Replace the explicit style during a checked mounted update.
    ///
    /// `None` restores size/theme-based typography. Returns `Ok(false)` for an
    /// equal style, or `Ok(true)` after changing it and invalidating layout.
    /// Invalid input returns an error without changing the existing style.
    pub fn set_typography(
        &mut self,
        style: Option<crate::core::paragraph::TextStyle>,
        cx: &mut crate::core::widget::UpdateContext,
    ) -> Result<bool, crate::core::text_engine::TextInputError> {
        if let Some(style) = &style {
            style.validate()?;
        }

        if self.typography == style {
            return Ok(false);
        }

        self.typography = style;
        cx.invalidate_layout();

        Ok(true)
    }

    /// Return the explicit style, or `None` when size/theme defaults are used.
    pub fn typography(&self) -> Option<&crate::core::paragraph::TextStyle> {
        self.typography.as_ref()
    }

    /// The wired Button chooses the default role for the Label it paints as its caption.
    pub(crate) fn set_caption_font(&mut self, font: DesktopFont) -> bool {
        let changed = self.default_font != font;
        self.default_font = font;
        changed && self.typography.is_none()
    }

    pub(crate) fn caption_font(&self, theme: &Theme, size: f32) -> UiText {
        theme.ui_text(size, self.default_font)
    }

    pub(crate) fn with_form_caption(mut self) -> Self {
        self.form_caption = true;
        self
    }

    fn desktop_form_caption(&self, theme: &Theme) -> bool {
        self.form_caption && theme.measured_desktop()
    }

    fn label_size(&self, theme: &Theme) -> f32 {
        if self.panel_heading && self.size.is_none() {
            crate::widgets::panel::heading_size(theme)
        } else {
            form_caption::font_size(theme, self.size, self.form_caption)
        }
    }

    /// Create a label with the supplied text and theme-driven size and color.
    ///
    /// No explicit typography, text selection or forwarded activation target is installed.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id:              WidgetInternalId::new(),
            text:            text.into(),
            size:            None, // Default: use theme.typography.font_size
            color:           None,
            color_role:      LabelColorRole::Primary,
            feedback_role:   None,
            default_font:    DesktopFont::Regular,
            form_caption:    false,
            omit_if_clipped: false,
            panel_heading:   false,
            typography:      None,
            paint_disabled:  false,
            resolved_font:   crate::core::text_engine::UiText::new(13.0, None),
            text_selection:  None,
            for_widget_id:   None,
        }
    }

    /// Set the target ID for primary-press forwarding when no selection is installed.
    ///
    /// The ID is stored without a target lookup or validation at configuration time.
    pub fn set_for_widget(&mut self, widget_id: u64) {
        self.for_widget_id = Some(widget_id);
    }

    /// Store a construction-time font-size override in logical units.
    ///
    /// This builder does not validate the value or request mounted invalidation.
    /// Explicit typography still takes precedence over this size.
    pub fn with_size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    /// Omit a complete passive explanatory run when its actual advance does not
    /// fit. Selectable and associated labels retain ordinary drawing and input.
    pub fn with_omit_if_clipped(mut self, omit: bool) -> Self {
        self.omit_if_clipped = omit;
        self
    }

    /// Use the ordinary Panel heading's live font size and bound face. Explicit
    /// size and typography retain precedence. This remains a passive Label.
    pub fn with_panel_heading(mut self) -> Self {
        self.panel_heading = true;
        self.default_font = DesktopFont::SemiBold;
        self
    }

    /// Change passive omission without changing measurement or semantic text.
    /// A true result requires local paint; an equal echo is inert.
    pub fn set_omit_if_clipped(&mut self, omit: bool) -> bool {
        if self.omit_if_clipped == omit {
            return false;
        }
        self.omit_if_clipped = omit;
        true
    }

    /// Select a theme-relative foreground without changing the text or its metrics.
    ///
    /// The role follows theme changes. A literal [`Self::with_color`] override
    /// takes precedence in either builder order.
    pub fn with_color_role(mut self, role: LabelColorRole) -> Self {
        self.color_role = role;
        self
    }

    /// Store a construction-time text-color override without requesting mounted invalidation.
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Replace the text and synchronize an installed read-only selection.
    ///
    /// The selection owner preserves its range and ongoing drag for identical
    /// bytes, or clears both on replacement. An installed selection receives a
    /// text clone on every call, including identical input.
    ///
    /// This method does not request layout or paint invalidation itself. For a
    /// mounted label, use [`WidgetTree::set_label_text`](crate::core::widget_tree::WidgetTree::set_label_text).
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();

        // SPEC-HAL-315 INV-315-4: Delegate the source-byte comparison to selection.
        // Clearing stale offsets on change protects UTF-8 safety (SPEC-HAL-315 INV-315-1).
        if let Some(ref mut sel) = self.text_selection {
            sel.set_text(self.text.clone());
        }
    }

    /// Install fresh read-only selection storage for a non-disabled policy.
    ///
    /// Selection defaults to absent. Passing [`TextSelectionPolicy::Disabled`]
    /// to this consuming builder leaves any existing selection unchanged; use
    /// [`Self::set_selection_policy`] to remove it. See SPEC-HAL-315's selection model.
    pub fn with_selection_policy(mut self, policy: TextSelectionPolicy) -> Self {
        if policy != TextSelectionPolicy::Disabled {
            self.text_selection = Some(ReadOnlyTextSelection::new(policy, self.text.clone()));
        }

        self
    }

    /// Change the installed read-only selection policy without editing the text.
    ///
    /// [`TextSelectionPolicy::Disabled`] removes the existing selection. Other
    /// policies update it or create storage for the current text if absent.
    /// This setter does not request mounted layout or paint invalidation itself.
    pub fn set_selection_policy(&mut self, policy: TextSelectionPolicy) {
        if policy == TextSelectionPolicy::Disabled {
            self.text_selection = None;
        } else {
            match &mut self.text_selection {
                Some(sel) => sel.set_policy(policy),
                None => {
                    self.text_selection = Some(ReadOnlyTextSelection::new(policy, self.text.clone()));
                }
            }
        }
    }

    /// Whether this label has selectable text.
    fn is_selectable(&self) -> bool {
        self.text_selection.is_some()
    }
}

impl WidgetDowncast for Label {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Label {
    fn theme_change_requires_layout(&self, previous: &crate::core::theme::Theme, next: &crate::core::theme::Theme) -> bool {
        self.typography.is_none()
            && (self.caption_font(previous, self.label_size(previous)) != self.caption_font(next, self.label_size(next))
                || (self.form_caption && self.size.is_none() && previous.measured_desktop() != next.measured_desktop()))
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        // Resolve font size: explicit override or theme default
        let font_size = self.typography.as_ref().map_or_else(|| self.label_size(cx.theme), |style| style.font_size);
        self.resolved_font = self.caption_font(cx.theme, font_size);

        // SPEC-HAL-011 Section 3.5: Use LayoutContext text metrics to measure text
        let size = self.size.or_else(|| self.panel_heading.then(|| crate::widgets::panel::heading_size(cx.theme)));
        let natural = form_caption::measure(&self.text, cx.theme, cx.text_engine, size, self.default_font, self.form_caption, self.typography.as_ref());
        let (width, height) = (natural.width, natural.height);

        // Constrain to bounds
        let final_width = width.clamp(constraints.min_width, constraints.max_width);
        let final_height = height.clamp(constraints.min_height, constraints.max_height);

        // PM-005: Report natural text extent as content_size so ScrollArea
        // can detect horizontal overflow even when rendered size is clamped.
        let constrained = Size::new(final_width, final_height);
        let natural = Size::new(width, height);
        LayoutResult::new(constrained, natural)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if self.paint_disabled {
            return;
        }

        let font_size = self.label_size(cx.theme);
        let run = self
            .caption_font(cx.theme, font_size)
            .shape_styled(cx.text_engine, &self.text, self.typography.as_ref())
            .expect("UI-TYPOGRAPHY-INPUT: Label paint input failed");
        // SPEC-HAL-011 INV-011-LABEL-COLOR-ROLE. Both drawing paths use the same live foreground.
        let ink = &cx.theme.colors.typography;
        let color = self.color.unwrap_or_else(|| {
            self.feedback_role.map_or_else(
                || match self.color_role {
                    LabelColorRole::Primary if self.desktop_form_caption(cx.theme) => ink.secondary,
                    LabelColorRole::Primary => ink.primary,
                    LabelColorRole::Secondary => ink.secondary,
                    LabelColorRole::Muted => ink.muted,
                },
                |role| cx.theme.feedback_ink(role),
            )
        });

        // SPEC-HAL-078B §7: Interpolated geometry positions text; completed
        // layout owns clipping. An unbound caller supplies its own bounds.
        let clip_rect = cx.authoritative_rect_for_paint().unwrap_or(rect);
        if self.omit_if_clipped && self.text_selection.is_none() && self.for_widget_id.is_none() && run.width > clip_rect.width {
            return;
        }
        let needs_clip = run.width > clip_rect.width + 0.5;

        if needs_clip {
            cx.scene.begin_clip(clip_rect, None);
        }

        // SPEC-HAL-315: Draw with selection highlight if active.
        if let Some(ref sel) = self.text_selection {
            if sel.has_selection() {
                let (start, end) = sel.range();
                let highlight_color = cx.theme.text_selection_color();
                let spans = selection_spans(&run, start, end, run.height, 0.0, highlight_color);
                cx.text_engine
                    .draw_with_backgrounds(&run, rect.x, rect.y, color, spans, crate::core::paint::LAYER_CONTENT, cx.scene);
                if needs_clip {
                    cx.scene.end_clip();
                }
                return;
            }
        }

        cx.text_engine.draw(&run, rect.x, rect.y, color, crate::core::paint::LAYER_CONTENT, cx.scene);

        if needs_clip {
            cx.scene.end_clip();
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // ref/for: if no text selection but a for_widget_id is set, forward
        // primary-button presses to the target widget. Switch/Checkbox toggle
        // on PointerDown so a synthetic Down with local_pos inside the
        // target's bounds is enough.
        if self.text_selection.is_none() {
            if let Some(target_raw) = self.for_widget_id {
                if let Event::Pointer(pe) = event {
                    if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                        && pe.kind == PointerEventKind::Down
                        && pe.button == Some(PointerButton::Primary)
                    {
                        let target = crate::utils::id::TreeWidgetId(target_raw);
                        let synthetic = Event::Pointer(crate::core::event::PointerEvent {
                            id:           crate::core::event::PointerId::MOUSE,
                            global_pos:   pe.global_pos,
                            local_pos:    (1.0, 1.0),
                            kind:         PointerEventKind::Down,
                            button:       Some(PointerButton::Primary),
                            modifiers:    pe.modifiers,
                            pointer_type: crate::core::event::PointerType::Mouse,
                        });
                        cx.dispatch_to_child(target, &synthetic, EventPhase::Target);
                        return true;
                    }
                }
            }
            return false;
        }
        let sel = self.text_selection.as_mut().unwrap();

        let shape = |engine: &mut dyn crate::core::text_engine::TextEngine| {
            self.resolved_font
                .shape_styled(engine, &self.text, self.typography.as_ref())
                .expect("UI-TYPOGRAPHY-INPUT: Label selection failed")
        };

        match event {
            // ── PointerDown: start selection ──
            Event::Pointer(pe)
                if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                    && pe.kind == PointerEventKind::Down
                    && pe.button == Some(PointerButton::Primary) =>
            {
                let click_count = cx.click_count();
                let in_capture = cx.has_pointer_capture();
                let run = shape(cx.text_engine());
                let offset = hit_test_run(&run, pe.local_pos.0);
                let shift = pe.modifiers.shift;
                if sel.pointer_down(offset, click_count, shift, in_capture, shift) {
                    cx.capture_pointer(PointerButton::Primary);
                    return true;
                }
                false
            }

            // ── DoubleClick: word selection ──
            Event::Pointer(pe)
                if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                    && pe.kind == PointerEventKind::DoubleClick
                    && pe.button == Some(PointerButton::Primary) =>
            {
                let in_capture = cx.has_pointer_capture();
                let run = shape(cx.text_engine());
                let offset = hit_test_run(&run, pe.local_pos.0);
                if sel.pointer_down(offset, 2, false, in_capture, false) {
                    return true;
                }
                false
            }

            // ── TripleClick: select all ──
            Event::Pointer(pe)
                if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                    && pe.kind == PointerEventKind::TripleClick
                    && pe.button == Some(PointerButton::Primary) =>
            {
                let in_capture = cx.has_pointer_capture();
                let run = shape(cx.text_engine());
                let offset = hit_test_run(&run, pe.local_pos.0);
                if sel.pointer_down(offset, 3, false, in_capture, false) {
                    return true;
                }
                false
            }

            // ── PointerMove: extend drag selection ──
            Event::Pointer(pe) if (phase == EventPhase::Target || phase == EventPhase::Bubble) && pe.kind == PointerEventKind::Move && sel.is_dragging() => {
                let run = shape(cx.text_engine());
                let offset = hit_test_run(&run, pe.local_pos.0);
                sel.pointer_move(offset);
                true
            }

            // ── PointerUp: end drag ──
            Event::Pointer(pe)
                if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                    && pe.kind == PointerEventKind::Up
                    && pe.button == Some(PointerButton::Primary) =>
            {
                if sel.is_dragging() {
                    sel.pointer_up();
                    cx.release_pointer();
                    return true;
                }
                false
            }

            // ── Keyboard: Escape clears selection ──
            Event::Key(ke) if phase == EventPhase::Target && ke.is_down && ke.key_code == KeyCode::Escape => {
                if sel.has_selection() {
                    sel.clear();
                    return true;
                }
                false
            }

            // ── Text: Ctrl/Cmd+C copy, Ctrl/Cmd+A select all ──
            Event::Text(te) if phase == EventPhase::Target => {
                #[cfg(target_os = "macos")]
                let shortcut_mod = te.modifiers.meta;
                #[cfg(not(target_os = "macos"))]
                let shortcut_mod = te.modifiers.ctrl;

                if !shortcut_mod {
                    return false;
                }

                match te.text.as_str() {
                    "c" | "C" => {
                        if let Some(text) = sel.copy_to_clipboard() {
                            cx.clipboard_set_text(&text);
                            return true;
                        }
                        false
                    }
                    "a" | "A" => {
                        sel.select_all();
                        true
                    }
                    _ => false,
                }
            }

            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        self.is_selectable() || self.for_widget_id.is_some()
    }

    fn focusable(&self) -> bool {
        self.is_selectable()
    }

    fn capture_eligible(&self) -> bool {
        self.is_selectable()
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.clear_read_only_text_selection();
    }

    fn on_capture_leave(&mut self, _cx: &mut EventContext) {
        // SPEC-HAL-315: Clear selection when leaving capture mode,
        // but only if selection is gated on capture (OnCapture policy).
        // For Enabled policy, selection persists across capture transitions.
        if let Some(ref mut sel) = self.text_selection {
            if sel.policy() == TextSelectionPolicy::OnCapture {
                sel.clear();
            }
        }
    }

    fn on_pointer_capture_cancel(
        &mut self,
        _cx: &mut EventContext,
        _pointer_id: crate::core::event::PointerId,
        _reason: crate::core::event::CancellationReason,
    ) {
        if let Some(selection) = self.text_selection.as_mut() {
            selection.pointer_up();
        }
    }

    fn clear_read_only_text_selection(&mut self) -> bool {
        let Some(sel) = self.text_selection.as_mut() else {
            return false;
        };
        if !sel.has_selection() && !sel.is_dragging() {
            return false;
        }
        sel.clear();
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "Label"
    }

    fn text_info(&self) -> Option<(&str, f32, Color)> {
        // Returns resolved font size from last layout (theme-aware)
        Some((&self.text, self.resolved_font.size, self.color.unwrap_or(Color::WHITE)))
    }

    fn set_paint_disabled(&mut self, disabled: bool) {
        self.paint_disabled = disabled;
    }

    fn text_presentation(&self) -> Option<crate::core::widget::WidgetTextPresentation<'_>> {
        Some(crate::core::widget::WidgetTextPresentation {
            text:       &self.text,
            font_size:  self.resolved_font.size,
            color:      self.color.unwrap_or(Color::WHITE),
            typography: self.typography.as_ref(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            event::{CancellationReason, FusedInputEvent, InteractionDomainState, PointerButtonsState, PointerDevice, PointerId, WindowId},
            event_router::EventRouter,
            icon::IconRegistry,
            math::Point,
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::binding_registry::BindingRegistry,
    };
    use std::time::Instant;

    fn selection(tree: &WidgetTree, node: NodeId) -> &ReadOnlyTextSelection {
        tree.node(node)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<Label>()
            .unwrap()
            .text_selection
            .as_ref()
            .unwrap()
    }

    #[test]
    fn hal407_label_text_retains_equal_unicode_selection_and_ends_drag_on_change() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(
                Label::new("λ café selection")
                    .with_size(20.0)
                    .with_selection_policy(TextSelectionPolicy::Enabled),
            ),
            None,
            0,
        );
        let handle = tree.widget_handle::<Label>(root).unwrap();
        let mut text = FontManagerTextEngine::new();
        let mut harness = RetainedSceneTestHarness::new();
        harness.frame(&mut tree, root, Constraints::loose(Size::new(400.0, 100.0)), &Theme::light(), &mut text, &IconRegistry::new(&[]));
        let mut router = EventRouter::new();
        let mut state = InteractionDomainState::new();
        let mut bindings = BindingRegistry::new();
        for event in [
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        Instant::now(),
                pos:         Point::new(1.0, 5.0),
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            },
            FusedInputEvent::PointerMove {
                window_id: WindowId::PRIMARY,
                time:      Instant::now(),
                pos:       Point::new(80.0, 5.0),
                delta:     (79.0, 0.0),
                device:    PointerDevice::Mouse,
                buttons:   PointerButtonsState::new(),
            },
        ] {
            router.route_input_event(&mut tree, event, Some(root), &mut text, None, &mut state, &mut bindings);
        }
        assert!(selection(&tree, root).is_dragging() && selection(&tree, root).has_selection());
        let selected = selection(&tree, root).range();
        let capture = state.pointer_capture_manager.current_capture(PointerId::MOUSE);
        let focused = state.focus_manager.focused();
        harness.frame(&mut tree, root, Constraints::loose(Size::new(400.0, 100.0)), &Theme::light(), &mut text, &IconRegistry::new(&[]));
        let buffer = tree.read_widget(&handle, |label| label.text.as_ptr() as usize).unwrap();
        assert_eq!(tree.set_label_text(&handle, "λ café selection"), Ok(false));
        assert_eq!(tree.read_widget(&handle, |label| label.text.as_ptr() as usize).unwrap(), buffer);
        assert_eq!(selection(&tree, root).range(), selected);
        assert!(selection(&tree, root).is_dragging());
        assert!(!tree.node(root).unwrap().dirty_layout && !tree.node(root).unwrap().dirty_paint);
        assert_eq!(tree.set_label_text(&handle, String::from("é changed source")), Ok(true));
        assert!(!selection(&tree, root).has_selection());
        assert!(!selection(&tree, root).is_dragging());
        assert_eq!(selection(&tree, root).policy(), TextSelectionPolicy::Enabled);
        assert_eq!(tree.widget_handle::<Label>(root).unwrap(), handle);
        assert_eq!(state.pointer_capture_manager.current_capture(PointerId::MOUSE), capture);
        assert_eq!(state.focus_manager.focused(), focused);
        assert!(tree.node(root).unwrap().dirty_layout && tree.node(root).unwrap().dirty_paint);
        router.cancel_pointer_session_with_tree(&mut tree, PointerId::MOUSE, CancellationReason::OverlayTakeover, &mut state);
        assert_eq!(state.pointer_capture_manager.current_capture(PointerId::MOUSE), None);
    }

    #[test]
    fn text_selection_palette_label_paints_selected_characters() {
        use crate::tests::_support::{assert_painted_text_backgrounds, text_selection_palette_cases};

        for (theme, expected) in text_selection_palette_cases() {
            for (role, ink) in [
                (LabelColorRole::Primary, theme.colors.typography.primary),
                (LabelColorRole::Secondary, theme.colors.typography.secondary),
            ] {
                let mut label = Label::new("selected label")
                    .with_color_role(role)
                    .with_selection_policy(TextSelectionPolicy::Enabled);
                label.text_selection.as_mut().unwrap().select_all();
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(label), None, 0);
                let mut retained = RetainedSceneTestHarness::new();
                let frame = retained.frame(
                    &mut tree,
                    root,
                    Constraints::loose(Size::new(300.0, 100.0)),
                    &theme,
                    &mut FontManagerTextEngine::new(),
                    &IconRegistry::new(&[]),
                );
                assert_painted_text_backgrounds(&frame.scene_root, "selected label", &[expected]);
                let owner = tree.widget_id_for_node(root).unwrap();
                let fragment = retained.local_fragment(owner).unwrap();
                assert!(
                    fragment
                        .iter()
                        .any(|node| matches!(node, crate::core::scene::SceneNode::Text(text) if text.color == ink.into()))
                );
            }
        }
    }

    #[test]
    fn gesture_audit_label_pointer_cancel_ends_drag_preserves_selection() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Label::new("hello world").with_size(20.0).with_selection_policy(TextSelectionPolicy::Enabled)), None, 0);
        let mut text = FontManagerTextEngine::new();
        RetainedSceneTestHarness::new().frame(&mut tree, root, Constraints::loose(Size::new(300.0, 100.0)), &Theme::dark(), &mut text, &IconRegistry::new(&[]));
        let mut router = EventRouter::new();
        let mut state = InteractionDomainState::new();
        let mut bindings = BindingRegistry::new();
        let mut route = |tree: &mut WidgetTree, state: &mut InteractionDomainState, event| {
            router.route_input_event(tree, event, Some(root), &mut text, None, state, &mut bindings);
        };
        route(
            &mut tree,
            &mut state,
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        Instant::now(),
                pos:         Point::new(1.0, 5.0),
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            },
        );
        route(
            &mut tree,
            &mut state,
            FusedInputEvent::PointerMove {
                window_id: WindowId::PRIMARY,
                time:      Instant::now(),
                pos:       Point::new(40.0, 5.0),
                delta:     (39.0, 0.0),
                device:    PointerDevice::Mouse,
                buttons:   PointerButtonsState::new(),
            },
        );
        drop(route);
        let owner = tree.widget_id_for_node(root).unwrap();
        assert_eq!(state.pointer_capture_manager.current_capture(PointerId::MOUSE), Some(owner));
        assert!(selection(&tree, root).is_dragging());
        assert!(selection(&tree, root).has_selection());
        let selected = selection(&tree, root).range();
        let focused = state.focus_manager.focused();
        let keyboard_mode = state.keyboard_mode;

        router.cancel_pointer_session_with_tree(&mut tree, PointerId::MOUSE, CancellationReason::OverlayTakeover, &mut state);
        assert_eq!(state.pointer_capture_manager.current_capture(PointerId::MOUSE), None);
        assert!(!selection(&tree, root).is_dragging());
        assert_eq!(selection(&tree, root).range(), selected);
        assert_eq!(state.focus_manager.focused(), focused);
        assert_eq!(state.keyboard_mode, keyboard_mode);

        router.cancel_pointer_session_with_tree(&mut tree, PointerId::MOUSE, CancellationReason::OverlayTakeover, &mut state);
        router.route_input_event(
            &mut tree,
            FusedInputEvent::PointerMove {
                window_id: WindowId::PRIMARY,
                time:      Instant::now(),
                pos:       Point::new(85.0, 5.0),
                delta:     (45.0, 0.0),
                device:    PointerDevice::Mouse,
                buttons:   PointerButtonsState::new(),
            },
            Some(root),
            &mut text,
            None,
            &mut state,
            &mut bindings,
        );
        assert!(!selection(&tree, root).is_dragging());
        assert_eq!(selection(&tree, root).range(), selected);
        assert_eq!(selection(&tree, root).policy(), TextSelectionPolicy::Enabled);
    }
}
