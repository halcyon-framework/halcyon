//! One retained owner per complete compact surface under HAL350 §§6, 8–10.
//!
//! Applications supply content, severity and selected state independently. The
//! shared private owner measures and paints configured regions, then uses the
//! common qualified discrete activation path only when an action is installed.

#[cfg(test)]
mod tests;

use crate::{
    core::{
        appearance::{AppearanceProblem, AppearanceStroke, ReadoutAppearance, ReadoutMetrics, ReadoutPaintValues, ReadoutRegionPaint, component_paint_case},
        event::{CancellationReason, Event, EventPhase, PointerId},
        icon::IconId,
        layout::{Alignment, Constraints, LayoutResult, Padding},
        math::{RectF, Size, snap_to_physical},
        paint::{Color, RoundedCorners},
        paragraph::TextStyle,
        theme::Theme,
        widget::{DiscreteActivationState, DiscretePointerTransition, EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    engines::cell_source::Severity,
    platform::font_manager::FontWeight,
    utils::id::WidgetInternalId,
};

/// One-region retained status surface with owned text and an optional icon/action.
///
/// Fresh instances are Neutral, enabled, unselected and unhovered, with no icon,
/// action or instance appearance. Theme defaults follow HAL350 §8; explicit
/// appearance survives theme changes. Passive badges retain hover/hit participation
/// but have no action, keyboard focus or capture. The badge adds no implicit
/// status inference, filtering, value mutation or selection toggle.
pub struct StatusBadge {
    /// Shared content, appearance and activation owner for the entire surface.
    inner: CompactReadout,
}

/// Retained label/value surface with one exterior contour and a common baseline.
///
/// Both regions share one identity and optional action, rather than forming two
/// interactive children. Defaults use HAL350 §9's value-first split recipe and
/// §10's metric-owned baseline. An empty region without an icon reserves no
/// phantom content space; an empty but present label still selects the split
/// default recipe. Content, severity and selection remain caller-owned facts.
pub struct LabelValueReadout {
    /// One retained owner shared by both regions and their complete-surface action.
    inner: CompactReadout,
}

impl StatusBadge {
    /// Own the text and allocate a fresh identity with Neutral/enabled defaults,
    /// no selected/hovered state, action, icons or instance appearance.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            inner: CompactReadout::new(None, text.into()),
        }
    }

    /// Borrow the complete owned text, including any bytes hidden by ellipsis.
    pub fn text(&self) -> &str {
        &self.inner.value
    }

    /// Replace owned text and mark existing layout work only when it differs.
    /// This does not fetch/bind data or independently force a frame.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.inner.set_value(text.into());
    }

    /// Store an icon in this badge builder's single content region.
    pub fn with_icon(mut self, icon: IconId) -> Self {
        self.inner.value_icon = Some(icon);
        self
    }

    /// Replace or clear the icon with `None`; an unequal pair marks the existing
    /// layout flag, while equal input remains quiet.
    pub fn set_icon(&mut self, icon: Option<IconId>) {
        self.inner.set_icons(None, icon);
    }
}

impl LabelValueReadout {
    /// Own both strings and allocate a fresh identity, Neutral/enabled/unselected/
    /// unhovered, with no icons, action or explicit instance appearance.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            inner: CompactReadout::new(Some(label.into()), value.into()),
        }
    }

    /// Borrow the stored label text, returning an empty string if absent.
    pub fn label(&self) -> &str {
        self.inner.label.as_deref().unwrap_or("")
    }

    /// Borrow the full stored value text before clipping or ellipsis.
    pub fn value(&self) -> &str {
        &self.inner.value
    }

    /// Own a present label and mark layout work on change; equal input is quiet.
    /// A present empty label still follows the split default recipe.
    pub fn set_label(&mut self, label: impl Into<String>) {
        let label = Some(label.into());

        if self.inner.label != label {
            self.inner.label = label;
            self.inner.layout_changed = true;
        }
    }

    /// Replace the owned value, marking existing layout work only on change.
    /// No data binding or independent frame admission is introduced.
    pub fn set_value(&mut self, value: impl Into<String>) {
        self.inner.set_value(value.into());
    }

    /// Store both region icons in this builder; `None` clears that region's icon.
    /// An unequal pair records ordinary layout work through the shared owner.
    pub fn with_icons(mut self, label: Option<IconId>, value: Option<IconId>) -> Self {
        self.inner.set_icons(label, value);
        self
    }

    /// Replace both icons, using `None` to clear either one. Equal input is quiet;
    /// an actual change marks the existing layout flag.
    pub fn set_icons(&mut self, label: Option<IconId>, value: Option<IconId>) {
        self.inner.set_icons(label, value);
    }
}

macro_rules! compact_widget {
    ($widget:ident) => {
        impl $widget {
            /// Store caller-supplied severity for theme-derived defaults. It is
            /// independent of the text; explicit appearance values stay authored.
            pub fn with_severity(mut self, severity: Severity) -> Self {
                self.inner.severity = severity;
                self
            }

            /// Replace severity and record ordinary paint work only on change.
            /// This does not infer status or alter an explicit palette's values.
            pub fn set_severity(&mut self, severity: Severity) {
                if self.inner.severity != severity {
                    self.inner.severity = severity;
                    self.inner.paint_changed = true;
                }
            }

            /// Validate and install an instance appearance through
            /// [`Self::set_appearance`], returning the configured widget or its
            /// typed [`AppearanceProblem`] without substituting theme defaults.
            pub fn try_with_appearance(mut self, appearance: ReadoutAppearance) -> Result<Self, AppearanceProblem> {
                self.set_appearance(appearance)?;
                Ok(self)
            }

            /// Validate the complete candidate before changing appearance or flags.
            /// An invalid candidate returns [`AppearanceProblem::Invalid`] and
            /// preserves the previous state. An accepted unequal instance marks
            /// paint work and compares metrics to the last resolved option for
            /// layout work; the same accepted instance is quiet.
            ///
            /// Explicit values persist across theme changes. Pending work belongs
            /// to ordinary Update; this is not autonomous frame admission.
            pub fn set_appearance(&mut self, appearance: ReadoutAppearance) -> Result<(), AppearanceProblem> {
                appearance.validate()?;

                if self.inner.appearance.as_ref() != Some(&appearance) {
                    self.inner.layout_changed |= self.inner.resolved_metrics != Some(appearance.metrics);
                    self.inner.appearance = Some(appearance);
                    self.inner.paint_changed = true;
                }

                Ok(())
            }

            /// Remove an explicit appearance, if present, and mark paint plus a
            /// pending theme-metrics comparison for ordinary Update. Future
            /// default resolution uses the current theme and supplied severity.
            pub fn clear_appearance(&mut self) {
                if self.inner.appearance.take().is_some() {
                    self.inner.appearance_metrics_pending = true;
                    self.inner.paint_changed = true;
                }
            }

            /// Store the builder's enabled flag. This does not invoke framework
            /// disable retirement or independently clear focus/capture; the
            /// existing availability and input owners retain that authority.
            pub fn with_enabled(mut self, enabled: bool) -> Self {
                self.inner.enabled = enabled;
                self
            }

            /// Return the stored enabled flag, independent of action presence.
            pub fn is_enabled(&self) -> bool {
                self.inner.enabled
            }

            pub(crate) fn apply_availability_policy(&mut self, enabled: bool) {
                self.inner.enabled = enabled;
                self.inner.paint_changed = true;
            }

            /// Store an explicit application-selected fact in this builder.
            /// Selection is neither keyboard focus nor an implicit action toggle.
            pub fn with_selected(mut self, selected: bool) -> Self {
                self.inner.selected = selected;
                self
            }

            /// Replace the selected fact and mark existing paint work only on
            /// change. Activation does not toggle this value automatically.
            pub fn set_selected(&mut self, selected: bool) {
                if self.inner.selected != selected {
                    self.inner.selected = selected;
                    self.inner.paint_changed = true;
                }
            }

            /// Replace the synchronous callback for the complete surface's
            /// already-admitted discrete activation. Pointer release/cancel and
            /// keyboard qualification remain common-owner policy, not a promise
            /// to call on PrimaryDown. No filtering, content/selected mutation or
            /// separate region action is implied.
            pub fn on_click(mut self, action: impl FnMut() + 'static) -> Self {
                self.inner.action = Some(Box::new(action));
                self
            }
        }

        impl WidgetDowncast for $widget {
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }

            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                self
            }
        }

        impl Widget for $widget {
            fn id(&self) -> WidgetInternalId {
                self.inner.id
            }

            fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
                self.inner.layout(cx, constraints)
            }

            fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
                self.inner.paint(cx, rect);
            }

            fn update(&mut self, _: f32, cx: &mut UpdateContext) {
                if self.inner.appearance_metrics_pending
                    && let Some(theme) = cx.theme()
                {
                    self.inner.layout_changed |= self.inner.resolved_metrics != Some(self.inner.appearance(theme).metrics);
                    self.inner.appearance_metrics_pending = false;
                }

                if std::mem::take(&mut self.inner.layout_changed) {
                    cx.invalidate_layout();
                }

                if std::mem::take(&mut self.inner.paint_changed) {
                    cx.invalidate_paint();
                }
            }

            fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
                self.inner.handle_event(cx, event, phase)
            }

            fn hit_testable(&self) -> bool {
                true
            }

            fn focusable(&self) -> bool {
                self.inner.interactive()
            }

            fn accepts_keyboard_activation(&self) -> bool {
                self.inner.interactive()
            }

            fn paints_own_focus_indicator(&self) -> bool {
                true
            }

            fn accepts_touch_pointer_input(&self) -> bool {
                self.inner.interactive()
            }

            fn has_unfinished_touch_press(&self, pointer: PointerId) -> bool {
                self.inner.interactive() && self.inner.activation.owns_pointer(pointer)
            }

            fn discrete_activation_state(&self) -> Option<&DiscreteActivationState> {
                self.inner.action.is_some().then_some(&self.inner.activation)
            }

            fn discrete_activation_state_mut(&mut self) -> Option<&mut DiscreteActivationState> {
                self.inner.action.is_some().then_some(&mut self.inner.activation)
            }

            fn on_mount(&mut self) {
                self.inner.activation = DiscreteActivationState::new();
            }

            fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
                let eligible = self.inner.interactive();

                if self.inner.activation.arm_keyboard(cx, eligible) {
                    cx.invalidate_paint();
                }
            }

            fn on_blur(&mut self, cx: &mut EventContext) {
                self.inner.activation.retire();
                cx.invalidate_paint();
            }

            fn on_pointer_capture_cancel(&mut self, cx: &mut EventContext, pointer: PointerId, _: CancellationReason) {
                if self.inner.activation.cancel_pointer(pointer).is_some() {
                    cx.invalidate_paint();
                }
            }

            fn on_hover_enter(&mut self, cx: &mut EventContext) {
                if !self.inner.hovered {
                    self.inner.hovered = true;
                    cx.invalidate_paint();
                }
            }

            fn on_hover_leave(&mut self, cx: &mut EventContext) {
                if self.inner.hovered {
                    self.inner.hovered = false;
                    cx.invalidate_paint();
                }
            }

            fn debug_type_name(&self) -> &'static str {
                stringify!($widget)
            }
        }
    };
}

compact_widget!(StatusBadge);
compact_widget!(LabelValueReadout);

/// Private retained owner shared by both public compact surfaces.
struct CompactReadout {
    /// One stable identity for the whole badge or split readout.
    id: WidgetInternalId,

    /// Owned label presence also selects the default split recipe.
    label: Option<String>,

    /// Owned displayed value/text, independent of severity and selection.
    value: String,

    /// Optional registered icon in the label region.
    label_icon: Option<IconId>,

    /// Optional registered icon in the value region.
    value_icon: Option<IconId>,

    /// Explicit caller meaning used only for theme-derived defaults.
    severity: Severity,

    /// Validated instance override retained across theme replacement.
    appearance: Option<ReadoutAppearance>,

    /// Local availability flag consumed by ordinary activation/paint owners.
    enabled: bool,

    /// Application-owned selection fact, not a self-toggling input state.
    selected: bool,

    /// Existing hover feedback, including on passive hit-testable surfaces.
    hovered: bool,

    /// Common pointer/keyboard press, release and cancellation custody.
    activation: DiscreteActivationState,

    /// Optional synchronous complete-surface action.
    action: Option<Box<dyn FnMut()>>,

    /// Actual Layout allocation used for the owner's local input bounds.
    allocated: Size,

    /// Metrics last published by Layout, for change-sensitive invalidation.
    resolved_metrics: Option<ReadoutMetrics>,

    /// Ordinary Update must compare newly theme-derived metrics after clearing.
    appearance_metrics_pending: bool,

    /// Pending ordinary layout invalidation after content or metric changes.
    layout_changed: bool,

    /// Pending ordinary paint invalidation after palette/state changes.
    paint_changed: bool,
}

impl CompactReadout {
    fn new(label: Option<String>, value: String) -> Self {
        Self {
            id: WidgetInternalId::new(),
            label,
            value,
            label_icon: None,
            value_icon: None,
            severity: Severity::Neutral,
            appearance: None,
            enabled: true,
            selected: false,
            hovered: false,
            activation: DiscreteActivationState::new(),
            action: None,
            allocated: Size::new(0.0, 0.0),
            resolved_metrics: None,
            appearance_metrics_pending: false,
            layout_changed: false,
            paint_changed: false,
        }
    }

    fn interactive(&self) -> bool {
        self.enabled && self.action.is_some()
    }

    // Equal text is quiet; changed content records work without publishing an allocation.
    fn set_value(&mut self, value: String) {
        if self.value != value {
            self.value = value;
            self.layout_changed = true;
        }
    }

    // Compare the icon pair before recording one shared layout request.
    fn set_icons(&mut self, label: Option<IconId>, value: Option<IconId>) {
        if (self.label_icon, self.value_icon) != (label, value) {
            self.label_icon = label;
            self.value_icon = value;
            self.layout_changed = true;
        }
    }

    fn appearance(&self, theme: &Theme) -> ReadoutAppearance {
        self.appearance.clone().unwrap_or_else(|| {
            // Presence selects the split recipe even when the label string is empty.
            let mut a = if self.label.is_some() {
                default_split_appearance(theme, self.severity)
            } else {
                default_appearance(theme, self.severity)
            };

            // A badge reuses the single-region recipe without a split seam.
            if self.label.is_none() {
                for p in [&mut a.resting, &mut a.hovered, &mut a.pressed, &mut a.disabled, &mut a.selected] {
                    p.value = p.label;
                    p.seam = None;
                }
            }

            a
        })
    }

    fn label_present(&self) -> bool {
        self.label.as_ref().is_some_and(|s| !s.is_empty()) || self.label_icon.is_some()
    }

    fn value_present(&self) -> bool {
        !self.value.is_empty() || self.value_icon.is_some()
    }

    fn metrics(&self, cx: &mut LayoutContext, appearance: &ReadoutAppearance) -> (f32, f32, f32) {
        let m = appearance.metrics;

        let region = |cx: &mut LayoutContext, text: &str, icon: Option<IconId>, padding: Padding, size, weight, icon_size: Option<f32>, fixed: Option<f32>| {
            let run = shape_text(cx.text_engine, text, size, weight);
            let metrics = text_metrics(cx.text_engine, size, weight);

            let i = icon.map_or(0.0, |_| icon_size.unwrap_or(size));

            (
                fixed.unwrap_or_else(|| natural_region_width(run.width, i, text, padding)),
                (metrics.ascent + metrics.descent).max(i) + padding.vertical(),
                metrics.ascent,
                metrics.descent,
            )
        };

        // Only present regions contribute width, padding and the shared metric interval.
        let label = if self.label_present() {
            region(
                cx,
                self.label.as_deref().unwrap_or(""),
                self.label_icon,
                m.label_padding,
                m.label_font_size,
                m.label_weight,
                m.label_icon_size,
                m.label_width,
            )
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };

        let value = if self.value_present() {
            region(cx, &self.value, self.value_icon, m.value_padding, m.value_font_size, m.value_weight, m.value_icon_size, m.value_width)
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };

        let top = (if self.label_present() { m.label_padding.top } else { 0.0 }).max(if self.value_present() { m.value_padding.top } else { 0.0 });
        let bottom = (if self.label_present() { m.label_padding.bottom } else { 0.0 }).max(if self.value_present() { m.value_padding.bottom } else { 0.0 });
        let text_height = label.2.max(value.2) + label.3.max(value.3) + top + bottom;

        let content_height = text_height.max(label.1.max(value.1));
        let height = if self.appearance.is_none() {
            m.height.unwrap_or(20.0).max(content_height)
        } else {
            m.height.unwrap_or(20.0_f32.max(content_height))
        };

        (label.0, value.0, height)
    }

    fn layout(&mut self, cx: &mut LayoutContext, c: Constraints) -> LayoutResult {
        let appearance = self.appearance(cx.theme);
        let (label, value, height) = self.metrics(cx, &appearance);

        let size = Size::new((label + value).max(c.min_width).min(c.max_width), height.max(c.min_height).min(c.max_height));

        // Layout owns the allocation/metric basis and consumes these pending facts.
        self.layout_changed = false;
        self.allocated = size;
        self.resolved_metrics = Some(appearance.metrics);
        self.appearance_metrics_pending = false;

        LayoutResult::fit(size)
    }

    fn contains(&self, point: (f32, f32)) -> bool {
        let s = self.allocated;
        point.0 >= 0.0 && point.1 >= 0.0 && point.0 < s.width && point.1 < s.height
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        let eligible = self.interactive();

        // Keyboard release first settles the existing common activation owner.
        if let Event::Key(key) = event
            && let Some(activated) = self.activation.release_keyboard(key, phase, eligible)
        {
            if activated && let Some(action) = &mut self.action {
                action();
            }

            cx.invalidate_paint();
            return true;
        }

        // Ordinary pointer routing requires this surface's current enabled action.
        if !eligible {
            return false;
        }

        let Event::Pointer(pointer) = event else {
            return false;
        };

        let inside = self.contains(pointer.local_pos);

        // The common transition retains press/release/cancellation custody.
        match self.activation.pointer_event(cx, pointer, phase, eligible, inside) {
            DiscretePointerTransition::Armed | DiscretePointerTransition::Disarmed => {
                cx.invalidate_paint();
                true
            }
            DiscretePointerTransition::OwnedMotion | DiscretePointerTransition::DisarmedMotion => true,
            DiscretePointerTransition::Released { activated } => {
                if activated && let Some(action) = &mut self.action {
                    action();
                }

                cx.invalidate_paint();
                true
            }
            DiscretePointerTransition::Unrelated => false,
        }
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }

        let a = self.appearance(cx.theme);
        let case = component_paint_case(self.enabled, self.activation.pointer_eligible() || self.activation.keyboard_armed(), self.hovered, self.selected);
        let p = a.paint(case);
        let m = a.metrics;

        // Establish one snapped exterior before deriving its interior regions.
        let scale = cx.scale_factor;
        let x = snap_to_physical(rect.x, scale);
        let y = snap_to_physical(rect.y, scale);
        let outer = RectF::new(x, y, (snap_to_physical(rect.x + rect.width, scale) - x).max(0.0), (snap_to_physical(rect.y + rect.height, scale) - y).max(0.0));

        // The label's measured/fixed width leaves the remaining allocation to the value.
        let label_run = shape_text(cx.text_engine, self.label.as_deref().unwrap_or(""), m.label_font_size, m.label_weight);

        let label_width = if self.label_present() {
            m.label_width.unwrap_or_else(|| {
                let icon = self.label_icon.map_or(0.0, |_| m.label_icon_size.unwrap_or(m.label_font_size));
                natural_region_width(label_run.width, icon, self.label.as_deref().unwrap_or(""), m.label_padding)
            })
        } else {
            0.0
        };

        let seam_x = snap_to_physical((outer.x + label_width).min(outer.x + outer.width), scale);
        let label = RectF::new(outer.x, outer.y, (seam_x - outer.x).max(0.0), outer.height);
        let value = RectF::new(seam_x, outer.y, (outer.x + outer.width - seam_x).max(0.0), outer.height);

        // Fractional scale can shorten a snapped fill by a physical pixel.
        // Fit the text in the completed logical allocation, using snapped
        // geometry only for the shared chrome and vertical placement.
        let text_label_width = label_width.min(rect.width);
        let label_content = RectF::new(rect.x, outer.y, text_label_width, outer.height);
        let value_content = RectF::new(rect.x + text_label_width, outer.y, rect.width - text_label_width, outer.height);

        // Present regions share metric ascent/descent; glyph content never sets the baseline.
        let label_metrics = self.label_present().then(|| text_metrics(cx.text_engine, m.label_font_size, m.label_weight));
        let value_metrics = self.value_present().then(|| text_metrics(cx.text_engine, m.value_font_size, m.value_weight));
        let baseline_ascent = label_metrics.map_or(0.0, |m| m.ascent).max(value_metrics.map_or(0.0, |m| m.ascent));
        let baseline_descent = label_metrics.map_or(0.0, |m| m.descent).max(value_metrics.map_or(0.0, |m| m.descent));
        let top = (if self.label_present() { m.label_padding.top } else { 0.0 }).max(if self.value_present() { m.value_padding.top } else { 0.0 });
        let bottom = (if self.label_present() { m.label_padding.bottom } else { 0.0 }).max(if self.value_present() { m.value_padding.bottom } else { 0.0 });

        let baseline = outer.y
            + top
            + crate::core::text_engine::compute_control_text_baseline_y(
                (outer.height - top - bottom).max(0.0),
                baseline_ascent,
                baseline_descent,
                cx.theme.typography.baseline_offset,
            );

        // Fills/content share one contour; a seam requires both actual regions.
        cx.scene.begin_clip(outer, Some(RoundedCorners::uniform(p.radius)));

        if self.label_present() {
            cx.scene.push_rect(label, p.label.fill, 0, None);
        }

        if self.value_present() {
            cx.scene.push_rect(value, p.value.fill, 0, None);
        }

        if let Some(stroke) = p.seam.filter(|_| self.label_present() && self.value_present()) {
            let inset = p.border.map_or(0.0, |border| border.width).min(outer.height * 0.5);
            cx.scene
                .push_rect(RectF::new(seam_x, outer.y + inset, stroke.width, (outer.height - 2.0 * inset).max(0.0)), stroke.color, 4, None);
        }

        paint_region(
            cx,
            label_content,
            self.label.as_deref().unwrap_or(""),
            self.label_icon,
            m.label_icon_size,
            m.label_padding,
            m.label_font_size,
            m.label_weight,
            m.label_alignment,
            baseline,
            p.label.content,
        );
        paint_region(
            cx,
            value_content,
            &self.value,
            self.value_icon,
            m.value_icon_size,
            m.value_padding,
            m.value_font_size,
            m.value_weight,
            m.value_alignment,
            baseline,
            p.value.content,
        );
        cx.scene.end_clip();

        if let Some(s) = p.border {
            cx.scene
                .push_border_rounded_rect(outer, s.color, s.width, RoundedCorners::uniform(p.radius), 4, None);
        }

        let cue = cx.appearance_facts().map_or_else(|| cx.has_focus_cue(), |facts| facts.focus_cue_visible());

        if self.interactive() && cue {
            if let Some(s) = a.focus {
                cx.scene
                    .push_border_rounded_rect(outer, s.color, s.width, RoundedCorners::uniform(p.radius), 5, None);
            }
        }
    }
}

fn text_style(size: f32, weight: FontWeight) -> TextStyle {
    TextStyle {
        font_size: size,
        weight,
        ..TextStyle::default()
    }
}

fn text_font(size: f32, weight: FontWeight) -> Option<crate::core::text_engine::UiText> {
    use crate::platform::font_manager::DesktopFont;
    let role = match weight {
        FontWeight::Regular => DesktopFont::Regular,
        FontWeight::Medium => DesktopFont::Medium,
        FontWeight::SemiBold => DesktopFont::SemiBold,
        FontWeight::Bold => DesktopFont::Bold,
        _ => return None,
    };

    Some(crate::core::text_engine::UiText::new(size, Some(role)))
}

fn shape_text(engine: &mut dyn crate::core::text_engine::TextEngine, text: &str, size: f32, weight: FontWeight) -> crate::core::text_engine::GlyphRun {
    if let Some(run) = text_font(size, weight).and_then(|font| font.try_shape_desktop(engine, text)) {
        return run;
    }

    // Unavailable faces and explicit weights outside the admitted set retain
    // the engine's existing styled fallback rather than a synthetic weight.
    engine
        .shape_styled(text, Some(&text_style(size, weight)), size)
        .expect("UI-TYPOGRAPHY-INPUT: Readout shaping failed")
}

fn text_metrics(engine: &mut dyn crate::core::text_engine::TextEngine, size: f32, weight: FontWeight) -> crate::core::text_engine::TextMetrics {
    if let Some(font) = text_font(size, weight)
        && let Some(binding) = engine.font_face_catalog().and_then(|catalog| font.binding(&catalog))
        && let Ok(metrics) = engine.metrics_bound_text(size, &binding)
    {
        return metrics;
    }

    engine
        .metrics_styled(Some(&text_style(size, weight)), size)
        .expect("UI-TYPOGRAPHY-INPUT: Readout metrics failed")
}

fn natural_region_width(text_width: f32, icon_width: f32, text: &str, padding: Padding) -> f32 {
    let gap = if icon_width > 0.0 && !text.is_empty() { 4.0 } else { 0.0 };
    (text_width + icon_width + gap + padding.horizontal()).ceil()
}

#[allow(clippy::too_many_arguments)]
fn paint_region(
    cx: &mut PaintContext,
    rect: RectF,
    text: &str,
    icon: Option<IconId>,
    icon_size: Option<f32>,
    padding: Padding,
    font_size: f32,
    weight: FontWeight,
    alignment: Alignment,
    baseline: f32,
    color: Color,
) {
    // An empty padded clip emits neither icon nor text.
    let inner =
        RectF::new(rect.x + padding.left, rect.y + padding.top, (rect.width - padding.horizontal()).max(0.0), (rect.height - padding.vertical()).max(0.0));

    if inner.width <= 0.0 || inner.height <= 0.0 {
        return;
    }

    // Reserve the icon/gap before fitting text at UTF-8 boundaries.
    let icon_size = icon.map_or(0.0, |_| icon_size.unwrap_or(font_size));
    let gap = if icon_size > 0.0 && !text.is_empty() { 4.0 } else { 0.0 };
    let available = (inner.width - icon_size - gap).max(0.0);
    let display = text;
    let mut run = shape_text(cx.text_engine, display, font_size, weight);

    // Fit within the text remainder, retaining an empty fallback if ellipsis cannot fit.
    if run.width > available {
        let mut end = display.len();

        while end > 0 {
            end = display[..end].char_indices().next_back().map_or(0, |(i, _)| i);
            let candidate = format!("{}...", &display[..end]);
            run = shape_text(cx.text_engine, &candidate, font_size, weight);

            if run.width <= available {
                break;
            }
        }

        if run.width > available {
            run = shape_text(cx.text_engine, "", font_size, weight);
        }
    }

    let content_width = icon_size + gap + run.width;
    let offset = match alignment {
        Alignment::Center => (inner.width - content_width) * 0.5,
        Alignment::End => inner.width - content_width,
        _ => 0.0,
    };
    let x = inner.x + offset.max(0.0);

    // Text keeps the shared baseline; the icon retains independent vertical centering.
    cx.scene.begin_clip(inner, None);

    if let Some(def) = icon.and_then(|id| cx.icon_registry.get_for_size(id, icon_size)) {
        cx.scene
            .push_icon(def, x, inner.y + ((inner.height - icon_size) * 0.5).max(0.0), icon_size, color, 3);
    }

    cx.text_engine.draw(&run, x + icon_size + gap, baseline - run.ascent, color, 3, cx.scene);
    cx.scene.end_clip();
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}
fn default_appearance(theme: &Theme, severity: Severity) -> ReadoutAppearance {
    let base = theme.colors.surfaces.base0;
    let primary = theme.colors.typography.primary;
    let semantic = match severity {
        Severity::Neutral => theme.colors.typography.secondary,
        Severity::Info => theme.colors.semantic.info,
        Severity::Success => theme.colors.semantic.success,
        Severity::Warning => theme.colors.semantic.warning,
        Severity::Error => theme.colors.semantic.error,
    };
    let border = AppearanceStroke {
        color: mix(base, semantic, if severity == Severity::Neutral { 0.32 } else { 0.45 }),
        width: 1.0,
    };
    let resting = ReadoutPaintValues {
        label:  ReadoutRegionPaint {
            fill:    if severity == Severity::Neutral {
                mix(base, semantic, if theme.is_dark() { 0.14 } else { 0.10 })
            } else {
                mix(base, semantic, if theme.is_dark() { 0.18 } else { 0.38 })
            },
            content: if severity == Severity::Neutral {
                mix(primary, semantic, 0.38)
            } else {
                crate::core::appearance::contrasted_color(semantic, mix(base, semantic, if theme.is_dark() { 0.18 } else { 0.38 }), theme.is_dark())
            },
        },
        value:  ReadoutRegionPaint {
            fill:    base,
            content: primary,
        },
        radius: 1.0,
        border: Some(border),
        seam:   Some(border),
    };
    let mut hovered = resting;
    hovered.label.fill =
        mix(resting.label.fill, if severity == Severity::Neutral { primary } else { semantic }, if severity == Severity::Neutral { 0.04 } else { 0.08 });
    if severity != Severity::Neutral {
        hovered.label.content = crate::core::appearance::contrasted_color(semantic, hovered.label.fill, theme.is_dark());
    }
    hovered.value.fill = mix(base, primary, 0.03);
    let mut pressed = resting;
    pressed.label.fill = if severity == Severity::Neutral {
        mix(resting.label.fill, semantic, 0.12)
    } else {
        mix(resting.label.fill, semantic, 0.18)
    };
    if severity != Severity::Neutral {
        pressed.label.content = crate::core::appearance::contrasted_color(semantic, pressed.label.fill, theme.is_dark());
    }
    pressed.value.fill = mix(base, semantic, 0.08);
    let mut disabled = resting;
    disabled.label.fill = base;
    disabled.label.content = theme.colors.typography.muted;
    disabled.value.content = theme.colors.typography.muted;
    let mut selected = resting;
    selected.border = Some(AppearanceStroke { color: semantic, width: 1.0 });
    selected.value.fill = mix(base, semantic, 0.12);
    let font_size = 11.0;
    ReadoutAppearance {
        metrics: ReadoutMetrics {
            label_font_size: font_size,
            value_font_size: font_size,
            label_weight: FontWeight::SemiBold,
            value_weight: FontWeight::SemiBold,
            label_padding: Padding { top: 1.0, right: 6.0, bottom: 1.0, left: 6.0 },
            value_padding: Padding { top: 1.0, right: 6.0, bottom: 1.0, left: 6.0 },
            label_icon_size: Some(12.0),
            value_icon_size: Some(12.0),
            height: Some(18.0),
            ..Default::default()
        },
        resting,
        hovered,
        pressed,
        disabled,
        selected,
        focus: Some(AppearanceStroke {
            color: theme.colors.borders.focus,
            width: 1.0,
        }),
    }
}

fn default_split_appearance(theme: &Theme, severity: Severity) -> ReadoutAppearance {
    use crate::core::appearance::contrasted_color;
    let base = theme.colors.surfaces.base0;
    let secondary = theme.colors.typography.secondary;
    let semantic = match severity {
        Severity::Neutral => secondary,
        Severity::Info => theme.colors.semantic.info,
        Severity::Success => theme.colors.semantic.success,
        Severity::Warning => theme.colors.semantic.warning,
        Severity::Error => theme.colors.semantic.error,
    };
    let source = if severity == Severity::Neutral { theme.colors.typography.primary } else { semantic };
    let label_fill = mix(base, secondary, if theme.is_dark() { 0.08 } else { 0.06 });
    let value_fill = mix(base, semantic, if theme.is_dark() { 0.16 } else { 0.24 });
    let border = AppearanceStroke {
        color: mix(base, secondary, 0.28),
        width: 1.0,
    };
    let resting = ReadoutPaintValues {
        label:  ReadoutRegionPaint {
            fill:    label_fill,
            content: contrasted_color(secondary, label_fill, theme.is_dark()),
        },
        value:  ReadoutRegionPaint {
            fill:    value_fill,
            content: contrasted_color(source, value_fill, theme.is_dark()),
        },
        radius: 2.0,
        border: Some(border),
        seam:   Some(border),
    };
    let mut hovered = resting;
    hovered.value.fill = mix(value_fill, semantic, 0.08);
    hovered.value.content = contrasted_color(source, hovered.value.fill, theme.is_dark());
    let mut pressed = resting;
    pressed.value.fill = mix(value_fill, semantic, 0.18);
    pressed.value.content = contrasted_color(source, pressed.value.fill, theme.is_dark());
    let mut disabled = resting;
    disabled.label = ReadoutRegionPaint {
        fill:    base,
        content: theme.colors.typography.muted,
    };
    disabled.value = disabled.label;
    let mut selected = resting;
    selected.border = Some(AppearanceStroke { color: semantic, width: 1.0 });
    selected.value.fill = mix(base, semantic, 0.12);
    selected.value.content = contrasted_color(source, selected.value.fill, theme.is_dark());
    ReadoutAppearance {
        metrics: ReadoutMetrics {
            label_font_size: (theme.typography.font_size - 1.0).max(11.0),
            value_font_size: theme.typography.font_size + 1.0,
            label_weight: FontWeight::Regular,
            value_weight: FontWeight::SemiBold,
            value_padding: Padding {
                left: 7.0,
                right: 7.0,
                ..ReadoutMetrics::default().value_padding
            },
            value_alignment: Alignment::Center,
            height: Some(24.0),
            ..Default::default()
        },
        resting,
        hovered,
        pressed,
        disabled,
        selected,
        focus: Some(AppearanceStroke {
            color: theme.colors.borders.focus,
            width: 1.0,
        }),
    }
}

#[cfg(test)]
mod palette_tests {
    use super::*;

    #[test]
    fn compact_readout_semantic_regions_keep_hue_and_contrast_in_both_themes() {
        for theme in [Theme::light(), Theme::dark()] {
            for (severity, semantic) in [
                (Severity::Info, theme.colors.semantic.info),
                (Severity::Success, theme.colors.semantic.success),
                (Severity::Warning, theme.colors.semantic.warning),
                (Severity::Error, theme.colors.semantic.error),
            ] {
                let appearance = default_appearance(&theme, severity);
                assert_eq!(appearance.resting.label.fill, mix(theme.colors.surfaces.base0, semantic, if theme.is_dark() { 0.18 } else { 0.38 }));
                assert_eq!(appearance.resting.value.fill, theme.colors.surfaces.base0);
                for paint in [appearance.resting, appearance.hovered, appearance.pressed, appearance.selected] {
                    assert!(crate::core::appearance::contrast_ratio(paint.label.content, paint.label.fill) >= 4.5);
                }
                assert_eq!(appearance.disabled.label.fill, theme.colors.surfaces.base0);
                assert_eq!(appearance.disabled.label.content, theme.colors.typography.muted);
            }
        }
    }

    #[test]
    fn compact_readout_split_defaults_emphasize_natural_width_values_at_row_height() {
        for theme in [Theme::light(), Theme::dark()] {
            for severity in [Severity::Neutral, Severity::Info, Severity::Success, Severity::Warning, Severity::Error] {
                let a = default_split_appearance(&theme, severity);
                assert_eq!(a.metrics.height, Some(24.0));
                assert_eq!(a.metrics.value_width, None);
                assert_eq!(a.metrics.value_weight, FontWeight::SemiBold);
                assert!(a.metrics.value_font_size > a.metrics.label_font_size);
                for p in [a.resting, a.hovered, a.pressed, a.selected] {
                    assert!(crate::core::appearance::contrast_ratio(p.label.content, p.label.fill) >= 4.5);
                    assert!(crate::core::appearance::contrast_ratio(p.value.content, p.value.fill) >= 4.5);
                }
            }
        }
    }
}
