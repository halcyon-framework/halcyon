//! Stock, inert control illustrations (HAL-012, HAL-142 and HAL-328).
//!
//! These declarations are display content. They cannot be applied as framework
//! appearance facts or acquire an editor, input target, command or controller.
//! Each visual operation remains with the ordinary component's owner.

//!
//! ```
//! use halcyon::widgets::control_preview::{BinaryPreview, ControlPreview, PreviewContent, PreviewState};
//! let illustration = ControlPreview::new(
//!     PreviewContent::Checkbox(BinaryPreview::new(true, Some("Receive notifications".into()))),
//!     PreviewState::Focus,
//! )?;
//! # Ok::<(), halcyon::widgets::control_preview::PreviewError>(())
//! ```

#[cfg(test)]
mod tests;

use crate::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        theme::{DensityMode, Theme},
        widget::{LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
};

pub use super::{
    button::visual::ButtonPreview,
    combo_box::visual::SelectorPreview,
    list::presentation::ListRowPreview,
    section_surfaces::visual::SectionPreview,
    segmented_control::visual::SegmentedPreview,
    slider::visual::SliderPreview,
    spin_box::visual::{SpinBoxPreview, SpinPart},
    tab_bar::visual::TabsPreview,
    text_field::visual::TextPreview,
};

/// Authored illustration aspect, with no interaction authority.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreviewState {
    /// Ordinary enabled appearance.
    #[default]
    Rest,
    /// Pointer-hover appearance, without a pointer target.
    Hover,
    /// Static keyboard-focus illustration, without actual focus or Capture.
    Focus,
    /// Pressed appearance, without a gesture or activation.
    Pressed,
    /// Disabled appearance, without an availability policy.
    Disabled,
}

impl PreviewState {
    fn hovered(self) -> f32 {
        u8::from(matches!(self, Self::Hover | Self::Pressed)) as f32
    }
    fn pressed(self) -> f32 {
        u8::from(self == Self::Pressed) as f32
    }
    fn focused(self) -> bool {
        matches!(self, Self::Focus | Self::Pressed)
    }
    fn disabled(self) -> bool {
        self == Self::Disabled
    }
}

/// Value and optional caption for one independent binary control.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BinaryPreview {
    /// Accepted visual value; independent of the illustrated interaction aspect.
    pub value: bool,

    /// Optional control-owned caption. Absence adds no label reservation.
    pub label: Option<String>,
}

impl BinaryPreview {
    /// Declare one binary value and its optional caption.
    pub fn new(value: bool, label: Option<String>) -> Self {
        Self { value, label }
    }
}

/// Typed stock component content for a [`ControlPreview`].
#[derive(Clone, Debug, PartialEq)]
pub enum PreviewContent {
    /// One ordinary standalone Button with its own optional registered symbol.
    Button(ButtonPreview),
    /// One ordinary segmented strip, with a separate current and active part.
    Segments(SegmentedPreview),
    /// One structural disclosure header without a controller or toggle request.
    Section(SectionPreview),
    /// One prepared List row, without a virtualizer or selection reducer.
    ListRow(ListRowPreview),
    /// One stock Slider track at a normalized position, without a value domain.
    Slider(SliderPreview),
    /// One ordinary standalone tab strip, with current and active identities separate.
    Tabs(TabsPreview),
    /// One integer spinner and its passive unit, without an editor or stepping authority.
    SpinBox(SpinBoxPreview),
    /// One ordinary TextField value or search presentation, without an editing session.
    Text(TextPreview),
    /// One selection-only ComboBox trigger face, without a resolver or popup.
    Selector(SelectorPreview),
    /// One Checkbox, optionally labeled.
    Checkbox(BinaryPreview),
    /// One radio member, optionally labeled; no group or selection owner.
    Radio(BinaryPreview),
    /// One Switch, optionally labeled.
    Switch(BinaryPreview),
}

/// An inadmissible declaration; replacement preserves the previous good content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewError {
    /// A caption or passive label contains a hard line break or a control character.
    InvalidContent,
    /// An authored scalar, domain or display selection is invalid.
    InvalidValue,
    /// An active or current part is absent from the declared component.
    UnknownPart,
}

impl std::fmt::Display for PreviewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidContent => "control preview labels require single-line content",
            Self::InvalidValue => "invalid control preview value",
            Self::UnknownPart => "control preview part is absent",
        })
    }
}
impl std::error::Error for PreviewError {}

impl PreviewContent {
    fn validate(&self) -> Result<(), PreviewError> {
        let label = match self {
            Self::Button(content) => {
                if (content.icon.is_some() || content.presentation == super::button::ButtonPresentation::Icon) && content.text.trim().is_empty() {
                    return Err(PreviewError::InvalidContent);
                }
                Some(content.text.as_str())
            }
            Self::Segments(content) => {
                if content.segments.is_empty()
                    || content.selected >= content.segments.len()
                    || content.active_part.is_some_and(|part| part >= content.segments.len())
                {
                    return Err(PreviewError::UnknownPart);
                }
                if content.segments.iter().any(|part| !single_line(&part.label)) {
                    return Err(PreviewError::InvalidContent);
                }
                None
            }
            Self::Section(content) => Some(content.label.as_str()),
            Self::Selector(content) => {
                let mut identities = std::collections::HashSet::with_capacity(content.items.len());
                for (id, label) in &content.items {
                    if !identities.insert(*id) {
                        return Err(PreviewError::UnknownPart);
                    }
                    if !single_line(label) {
                        return Err(PreviewError::InvalidContent);
                    }
                }
                if content.current.is_some_and(|id| !identities.contains(&id)) {
                    return Err(PreviewError::UnknownPart);
                }
                None
            }
            Self::Text(content) => {
                if !content.valid_positions() {
                    return Err(PreviewError::InvalidValue);
                }
                if content.placeholder.as_deref().is_some_and(|text| !single_line(text)) || content.affixes.validate().is_err() {
                    return Err(PreviewError::InvalidContent);
                }
                None
            }
            Self::SpinBox(content) => {
                if content.min.zip(content.max).is_some_and(|(lo, hi)| lo > hi)
                    || content.min.is_some_and(|lo| content.value < lo)
                    || content.max.is_some_and(|hi| content.value > hi)
                {
                    return Err(PreviewError::InvalidValue);
                }
                let digits = content.value.unsigned_abs().checked_ilog10().map_or(1, |power| power as usize + 1) + usize::from(content.value < 0);
                if content.selection.as_ref().is_some_and(|range| range.start > range.end || range.end > digits) {
                    return Err(PreviewError::InvalidValue);
                }
                if content.unit.as_deref().is_some_and(|text| !single_line(text)) {
                    return Err(PreviewError::InvalidContent);
                }
                content.label.as_deref()
            }
            Self::ListRow(content) => {
                if !content.row_height.is_finite() || content.row_height <= 0.0 {
                    return Err(PreviewError::InvalidValue);
                }
                if !single_line(&content.item.primary)
                    || content.item.secondary.as_deref().is_some_and(|text| !single_line(text))
                    || content.item.trailing.as_deref().is_some_and(|text| !single_line(text))
                {
                    return Err(PreviewError::InvalidContent);
                }
                None
            }
            Self::Slider(content) => {
                if !content.position.is_finite() || !(0.0..=1.0).contains(&content.position) {
                    return Err(PreviewError::InvalidValue);
                }
                None
            }
            Self::Tabs(content) => {
                let entries = content.tabs.entries();
                if content.current.is_some_and(|id| !entries.iter().any(|entry| entry.id == id))
                    || content.active_part.is_some_and(|id| !entries.iter().any(|entry| entry.id == id))
                {
                    return Err(PreviewError::UnknownPart);
                }
                if !content.scroll_offset.is_finite() || content.scroll_offset < 0.0 {
                    return Err(PreviewError::InvalidValue);
                }
                if entries.iter().any(|entry| !single_line(&entry.label)) {
                    return Err(PreviewError::InvalidContent);
                }
                None
            }
            Self::Checkbox(content) | Self::Radio(content) | Self::Switch(content) => content.label.as_deref(),
        };
        if label.is_some_and(|text| !single_line(text)) {
            return Err(PreviewError::InvalidContent);
        }

        Ok(())
    }

    fn same_metrics(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Button(a), Self::Button(b)) => {
                a.text == b.text
                    && a.tone == b.tone
                    && a.presentation == b.presentation
                    && a.icon == b.icon
                    && (a.mark == crate::runtime::actions::ActionMark::None) == (b.mark == crate::runtime::actions::ActionMark::None)
            }
            (Self::Segments(a), Self::Segments(b)) => a.segments == b.segments && a.equal_width == b.equal_width && a.fill_width == b.fill_width,
            (Self::Section(a), Self::Section(b)) => a.label == b.label && a.inline == b.inline,
            (Self::ListRow(a), Self::ListRow(b)) => super::list::presentation::same_row_metrics(a, b),
            (Self::Slider(_), Self::Slider(_)) => true,
            (Self::Selector(a), Self::Selector(b)) => a.items == b.items && a.leading_icon == b.leading_icon,
            (Self::Text(a), Self::Text(b)) => a.text == b.text && a.placeholder == b.placeholder && a.leading_icon == b.leading_icon && a.affixes == b.affixes,
            (Self::SpinBox(a), Self::SpinBox(b)) => {
                a.min == b.min
                    && a.max == b.max
                    && a.label == b.label
                    && a.unit == b.unit
                    && a.selection.is_some() == b.selection.is_some()
                    && ((a.min.is_some() || a.max.is_some()) && a.selection.is_none() || a.value == b.value)
            }
            (Self::Tabs(a), Self::Tabs(b)) => super::tab_bar::visual::same_metrics(a, b),
            (Self::Checkbox(a), Self::Checkbox(b)) | (Self::Radio(a), Self::Radio(b)) | (Self::Switch(a), Self::Switch(b)) => a.label == b.label,
            _ => false,
        }
    }

    fn validate_state(&self, state: PreviewState) -> Result<(), PreviewError> {
        if matches!(state, PreviewState::Hover | PreviewState::Focus | PreviewState::Pressed) {
            let missing = match self {
                Self::Segments(value) => value.active_part.is_none(),
                Self::Tabs(value) => value.active_part.is_none(),
                Self::SpinBox(value) => state != PreviewState::Focus && value.active_part.is_none(),
                _ => false,
            };
            if missing {
                return Err(PreviewError::UnknownPart);
            }
        }

        Ok(())
    }
}

fn single_line(text: &str) -> bool {
    !text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
}

/// A retained read-only stock presentation with no underlying interactive widget.
pub struct ControlPreview {
    id:           WidgetInternalId,
    content:      PreviewContent,
    state:        PreviewState,
    density:      Option<DensityMode>,
    local_theme:  Option<Box<Theme>>,
    prepared:     PreparedPreview,
    size:         Size,
    layout_dirty: bool,
    paint_dirty:  bool,
}

enum PreparedPreview {
    None,
    Button {
        visual: super::button::visual::PreparedButtonVisual,
        inset:  Option<f32>,
    },
    Segments(super::segmented_control::visual::SegmentLayout),
    Section(super::section_surfaces::visual::SectionGeometry),
    Slider(RectF),
    Radio(Size),
    Tabs(super::tab_bar::visual::TabsLayout),
    SpinBox(super::spin_box::visual::PreparedSpinBox),
    Text(Box<super::text_field::visual::PreparedText>),
    Selector(super::combo_box::visual::SelectorGeometry),
}

impl ControlPreview {
    /// Validate and own a component declaration without mounting a live control.
    pub fn new(content: PreviewContent, state: PreviewState) -> Result<Self, PreviewError> {
        content.validate()?;
        content.validate_state(state)?;

        Ok(Self {
            id: WidgetInternalId::new(),
            content,
            state,
            density: None,
            local_theme: None,
            prepared: PreparedPreview::None,
            size: Size::zero(),
            layout_dirty: true,
            paint_dirty: true,
        })
    }

    /// Current component content.
    pub fn content(&self) -> &PreviewContent {
        &self.content
    }

    /// Current static illustration aspect.
    pub fn state(&self) -> PreviewState {
        self.state
    }

    /// Local density, or `None` to inherit the active theme.
    pub fn density(&self) -> Option<DensityMode> {
        self.density
    }

    /// Atomically replace valid content; equal echoes request no work.
    pub fn set_content(&mut self, content: PreviewContent) -> Result<bool, PreviewError> {
        if self.content == content {
            return Ok(false);
        }
        content.validate()?;
        content.validate_state(self.state)?;

        self.layout_dirty |= !self.content.same_metrics(&content);
        if std::mem::discriminant(&self.content) != std::mem::discriminant(&content) {
            self.prepared = PreparedPreview::None;
        }

        if let PreviewContent::SpinBox(next) = &content
            && let PreparedPreview::SpinBox(prepared) = &mut self.prepared
        {
            prepared.set_value(next.value, next.selection.clone());
        }
        self.content = content;
        self.paint_dirty = true;

        Ok(true)
    }

    /// Replace a valid illustration aspect, rejecting invalid parts without changing the prior presentation.
    /// Segmented and tab part illustrations require an explicit offered active part.
    pub fn set_state(&mut self, state: PreviewState) -> Result<bool, PreviewError> {
        self.content.validate_state(state)?;
        if self.state == state {
            return Ok(false);
        }
        self.layout_dirty |= matches!(self.content, PreviewContent::Segments(_)) && self.state.disabled() != state.disabled();
        self.state = state;
        self.paint_dirty = true;
        Ok(true)
    }

    /// Choose a local stock density, retaining the current palette and theme inputs.
    pub fn with_density(mut self, density: DensityMode) -> Self {
        self.set_density(Some(density));
        self
    }

    /// Change or clear the local density. Changed metrics require local Layout.
    pub fn set_density(&mut self, density: Option<DensityMode>) -> bool {
        if self.density == density {
            return false;
        }
        self.density = density;
        self.layout_dirty = true;
        self.paint_dirty = true;
        true
    }

    fn prepare_local_theme(&mut self, theme: &Theme) {
        self.local_theme = self.density.map(|density| {
            let mut local = match self.local_theme.take() {
                Some(mut local) => {
                    local.as_mut().clone_from(theme);
                    local
                }
                None => Box::new(theme.clone()),
            };
            local.set_density(density);
            local
        });
    }

    fn prepare_button(&mut self, theme: &Theme) {
        let PreviewContent::Button(content) = &self.content else {
            return;
        };
        use crate::core::appearance::ButtonPaintCase;
        let case = match self.state {
            PreviewState::Disabled => ButtonPaintCase::Disabled,
            PreviewState::Pressed => ButtonPaintCase::Pressed,
            PreviewState::Hover => ButtonPaintCase::Hovered,
            _ => ButtonPaintCase::Resting,
        };
        let inset = if let PreparedPreview::Button { inset, .. } = &self.prepared { *inset } else { None };
        self.prepared = super::button::visual::PreparedButtonVisual::prepare(theme, content.tone, case, self.state.focused())
            .map_err(|error| tracing::error!(?error, "ControlPreview Button material is unresolved"))
            .map_or(PreparedPreview::None, |visual| PreparedPreview::Button { visual, inset });
    }
}

impl WidgetDowncast for ControlPreview {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ControlPreview {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn focusable(&self) -> bool {
        false
    }
    fn focus_branch_visible(&self) -> bool {
        false
    }
    fn needs_update(&self) -> bool {
        self.layout_dirty || self.paint_dirty
    }

    fn update(&mut self, _: f32, cx: &mut UpdateContext) {
        if !self.layout_dirty && !self.paint_dirty {
            return;
        }

        if self.paint_dirty && !self.layout_dirty && matches!(self.content, PreviewContent::Button(_)) {
            if let Some(theme) = cx.theme() {
                if let Some(local) = self.local_theme.take() {
                    self.prepare_button(&local);
                    self.local_theme = Some(local);
                } else {
                    self.prepare_button(theme);
                }
            }
        }
        if self.layout_dirty {
            cx.invalidate_layout();
        }
        if self.paint_dirty {
            cx.invalidate_paint();
        }
        self.layout_dirty = false;
        self.paint_dirty = false;
    }

    fn theme_change_requires_layout(&self, _: &Theme, _: &Theme) -> bool {
        // Owner-prepared material, font/viewport geometry and stock recipe
        // eligibility are not completely covered by a metric-only comparison.
        // HAL-425E calls this only for an actual published Theme transition.
        true
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        self.prepare_local_theme(cx.theme);
        if let Some(local) = self.local_theme.take() {
            self.prepare_button(&local);
            self.local_theme = Some(local);
        } else {
            self.prepare_button(cx.theme);
        }
        let theme = self.local_theme.as_deref().unwrap_or(cx.theme);
        let mut content_extent = None;
        self.size = match &self.content {
            PreviewContent::Selector(value) => {
                let geometry = super::combo_box::visual::measure(theme, cx.text_engine, constraints, value);
                let size = geometry.size;
                self.prepared = PreparedPreview::Selector(geometry);
                size
            }
            PreviewContent::Text(value) => {
                let prepared = super::text_field::visual::PreparedText::new(theme, cx.text_engine, constraints, value);
                let size = prepared.size;
                self.prepared = PreparedPreview::Text(Box::new(prepared));
                size
            }
            PreviewContent::SpinBox(value) => {
                let prepared = super::spin_box::visual::PreparedSpinBox::new(theme, cx.text_engine, constraints, value);
                let size = prepared.geometry.size;
                self.prepared = PreparedPreview::SpinBox(prepared);
                size
            }
            PreviewContent::Tabs(value) => {
                let entries = value.tabs.entries();
                let geometry =
                    super::tab_bar::visual::measure(theme, cx.text_engine, entries, value.axis, false, std::iter::repeat_n(None, entries.len()), constraints);
                let size = geometry.size;
                self.prepared = PreparedPreview::Tabs(geometry);
                size
            }
            PreviewContent::Slider(_) => {
                let geometry = super::slider::visual::plain_layout(theme, constraints, crate::core::paint::TrackDisplayStyle::Track, None);
                self.prepared = PreparedPreview::Slider(geometry.parts.body);
                content_extent = Some(geometry.layout.content_size);
                geometry.layout.size
            }
            PreviewContent::ListRow(value) => {
                self.prepared = PreparedPreview::None;
                let geometry = super::list::presentation::measure_row(theme, cx.text_engine, value, constraints);
                content_extent = Some(geometry.content_size);
                geometry.size
            }
            PreviewContent::Section(value) => {
                let geometry = super::section_surfaces::visual::measure(theme, cx.text_engine, constraints, &value.label, value.inline);
                let size = geometry.size;
                self.prepared = PreparedPreview::Section(geometry);
                size
            }
            PreviewContent::Segments(value) => {
                let geometry = super::segmented_control::visual::measure(
                    theme,
                    cx.text_engine,
                    constraints,
                    &value.segments,
                    value.equal_width,
                    value.fill_width,
                    self.state.disabled(),
                );
                let size = geometry.layout.size;
                content_extent = Some(geometry.layout.content_size);
                self.prepared = PreparedPreview::Segments(geometry);
                size
            }
            PreviewContent::Button(value) => {
                use super::button::{Button, ButtonPresentation, visual};
                let PreparedPreview::Button { visual: prepared, .. } = &self.prepared else {
                    self.size = Size::zero();
                    return LayoutResult::fit(self.size);
                };
                let padding = prepared.metrics.padding;
                let stock_fit = theme.button_control_fit().is_some();
                let font = theme.ui_text(theme.typography.font_size, Button::caption_role(value.tone));
                let child_size = visual::caption_size(theme, cx.text_engine, font, Some(&value.text), None, stock_fit);
                let icon = if value.presentation == ButtonPresentation::Text { None } else { value.icon };
                let geometry = visual::measure_box(
                    theme,
                    constraints,
                    visual::ButtonMeasure {
                        padding,
                        layout_padding: visual::layout_padding(padding, stock_fit),
                        stock_fit,
                        square: theme.desktop_square_icon_button(),
                        icon_only: value.presentation == ButtonPresentation::Icon,
                        child_size,
                        caption_width: child_size.width,
                        mark: value.mark,
                        icon: icon.map(|(_, size)| size),
                        icon_size: value.icon.map_or(crate::core::icon::IconSize::S, |(_, size)| size),
                    },
                );
                if let PreparedPreview::Button { inset, .. } = &mut self.prepared {
                    *inset = geometry.icon_inset;
                }
                geometry.size
            }
            PreviewContent::Checkbox(value) => {
                self.prepared = PreparedPreview::None;
                super::checkbox::visual::measure(theme, cx.text_engine, value.label.as_deref(), constraints).0
            }
            PreviewContent::Radio(value) => {
                let member = super::radio_button::visual::member_size(theme, cx.text_engine, value.label.as_deref().filter(|label| !label.is_empty()));
                self.prepared = PreparedPreview::Radio(member);
                constraints.constrain(member)
            }
            PreviewContent::Switch(value) => {
                self.prepared = PreparedPreview::None;
                super::switch::visual::measure(theme, cx.text_engine, value.label.as_deref(), constraints).0
            }
        };

        self.layout_dirty = false;
        self.paint_dirty = false;

        LayoutResult::new(self.size, content_extent.unwrap_or(self.size))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        let theme = self.local_theme.as_deref().unwrap_or(cx.theme);
        match &self.content {
            PreviewContent::Selector(value) => {
                if let PreparedPreview::Selector(geometry) = &self.prepared {
                    geometry.paint(
                        theme,
                        cx,
                        rect,
                        value,
                        self.state.disabled(),
                        self.state.hovered() > 0.0,
                        self.state == PreviewState::Pressed,
                        self.state.focused(),
                    );
                }
            }
            PreviewContent::Text(value) => {
                if let PreparedPreview::Text(prepared) = &self.prepared {
                    prepared.paint(
                        theme,
                        cx,
                        rect,
                        value,
                        self.state.disabled(),
                        self.state.hovered() > 0.0,
                        self.state == PreviewState::Pressed,
                        self.state.focused(),
                    );
                }
            }
            PreviewContent::SpinBox(value) => {
                if let PreparedPreview::SpinBox(prepared) = &self.prepared {
                    prepared.paint(
                        theme,
                        cx,
                        rect,
                        value,
                        self.state.disabled(),
                        self.state.hovered(),
                        self.state == PreviewState::Pressed,
                        self.state.focused(),
                    );
                }
            }
            PreviewContent::Tabs(value) => {
                if let PreparedPreview::Tabs(geometry) = &self.prepared {
                    let entries = value.tabs.entries();
                    let active = value.active_part.and_then(|id| entries.iter().position(|entry| entry.id == id));
                    let offset = super::tab_bar::visual::clamp_scroll(value.scroll_offset, geometry.cursor, geometry.viewport);
                    super::tab_bar::visual::paint_static(
                        theme,
                        cx,
                        rect,
                        &super::tab_bar::visual::TabsVisual {
                            tabs:          entries,
                            tab_rects:     &geometry.tabs,
                            primary_rects: &geometry.primary,
                            axis:          value.axis,
                            scroll_x:      if value.axis == crate::core::layout::Axis::Horizontal { offset } else { 0.0 },
                            scroll_y:      if value.axis == crate::core::layout::Axis::Vertical { offset } else { 0.0 },
                            active_tab:    value.current,
                            disabled:      self.state.disabled(),
                            focus_index:   active.unwrap_or(usize::MAX),
                            hovered_index: if self.state.hovered() > 0.0 { active } else { None },
                            composed:      false,
                            reordering:    false,
                            focus_cue:     self.state.focused(),
                            captured:      false,
                        },
                    );
                }
            }
            PreviewContent::Slider(value) => {
                if let PreparedPreview::Slider(body) = &self.prepared {
                    let geometry = super::slider::visual::track_geometry(theme, rect, *body, false, value.position, cx.scale_factor, cx.one_px());
                    super::slider::visual::paint_track(theme, cx, &geometry, self.state.disabled(), self.state.hovered());
                    super::slider::visual::paint_focus(
                        theme,
                        cx,
                        geometry.thumb,
                        rect,
                        super::slider::visual::SliderFocus {
                            style:         crate::core::paint::TrackDisplayStyle::Track,
                            disabled:      self.state.disabled(),
                            value_editing: false,
                            active:        false,
                            captured:      self.state == PreviewState::Pressed,
                            focused:       self.state.focused(),
                        },
                    );
                }
            }
            PreviewContent::ListRow(value) => {
                super::list::presentation::paint_background(theme, cx, rect);
                let row = super::list::presentation::row_rect(rect, 0.0, value.row_height);
                let ink = super::list::presentation::paint_row(
                    theme,
                    cx,
                    row,
                    super::list::presentation::RowVisual {
                        selected:  value.selected,
                        active:    self.state.focused(),
                        hovered:   self.state.hovered() > 0.0,
                        pressed:   false,
                        focused:   self.state.focused(),
                        disabled:  self.state.disabled(),
                        alternate: value.alternate,
                        prepared:  true,
                    },
                );
                super::list::presentation::paint_item(theme, cx, row, &value.item, ink, self.state.disabled());
            }
            PreviewContent::Section(value) => {
                if let PreparedPreview::Section(geometry) = &self.prepared {
                    geometry.paint(cx, rect, &value.label, value.expanded, value.inline, value.marker, self.state.hovered(), self.state.pressed());
                    if self.state.focused() {
                        let focus = super::section_surfaces::visual::focus_geometry(rect, value.inline);
                        crate::core::appearance::paint_focus_geometry(
                            cx.scene,
                            focus.rect,
                            focus.radius,
                            theme.focus_ring.focused_width,
                            theme.colors.borders.focus,
                        );
                    }
                }
            }
            PreviewContent::Segments(value) => {
                if let PreparedPreview::Segments(geometry) = &self.prepared {
                    super::segmented_control::visual::SegmentVisual {
                        segments:          &value.segments,
                        selected:          value.selected,
                        segment_widths:    &geometry.widths,
                        segment_x_offsets: &geometry.offsets,
                        total_width:       geometry.total,
                        fill_width:        value.fill_width,
                        hovered_index:     (self.state.hovered() > 0.0).then_some(value.active_part).flatten(),
                        hover_t:           self.state.hovered(),
                        focused_index:     value.active_part,
                        focus_cue:         self.state.focused(),
                        disabled:          self.state.disabled(),
                    }
                    .paint(theme, cx, rect);
                }
            }
            PreviewContent::Button(value) => {
                use super::button::{Button, ButtonPresentation, visual};
                if let PreparedPreview::Button { visual: prepared, inset } = &self.prepared {
                    let key = crate::core::scene_identity::SceneNodeKey::from(self.id.0);
                    let icon = if value.presentation == ButtonPresentation::Text { None } else { value.icon };
                    cx.with_scene_key(key, |cx| {
                        visual::paint_material(
                            theme,
                            cx,
                            rect,
                            key,
                            prepared.material(),
                            visual::ButtonFacePolicy {
                                ordinary:       true,
                                desktop:        theme.desktop_button() || value.tone.is_some(),
                                champagne:      false,
                                skip_surface:   false,
                                material_image: None,
                                outline_radius: None,
                            },
                        );
                        visual::ButtonContent {
                            text:              &value.text,
                            font:              theme.ui_text(theme.typography.font_size, Button::caption_role(value.tone)),
                            typography:        None,
                            mark:              value.mark,
                            icon:              icon.map(|(id, _)| id),
                            icon_size:         value.icon.map_or(crate::core::icon::IconSize::S, |(_, size)| size),
                            icon_only:         value.presentation == ButtonPresentation::Icon,
                            square_icon:       theme.desktop_square_icon_button(),
                            stock_icon_inset:  *inset,
                            caption_alignment: crate::core::paragraph::TextAlign::Center,
                            text_offset_y:     0.0,
                        }
                        .paint(theme, cx, rect, prepared.material(), prepared.visual.paint_values.content_color);
                    });
                }
            }
            PreviewContent::Checkbox(value) => super::checkbox::visual::CheckboxVisual {
                label:        value.label.as_deref(),
                checked:      value.value,
                disabled:     self.state.disabled(),
                check_t:      u8::from(value.value) as f32,
                hover_t:      self.state.hovered(),
                press:        0.0,
                focus_cue:    self.state.focused(),
                captured:     false,
                integrated:   false,
                full_surface: false,
            }
            .paint(theme, cx, rect),
            PreviewContent::Radio(value) => {
                if let PreparedPreview::Radio(size) = &self.prepared {
                    let member = RectF::new(rect.x, rect.y + ((rect.height - size.height) * 0.5).max(0.0), size.width, size.height);
                    super::radio_button::visual::paint_member(
                        theme,
                        cx,
                        rect,
                        member,
                        &super::radio_button::visual::RadioVisual {
                            label:    value.label.as_deref(),
                            checked:  value.value,
                            disabled: self.state.disabled(),
                            focused:  self.state.focused(),
                            active:   self.state == PreviewState::Pressed,
                            hover_t:  self.state.hovered(),
                            captured: false,
                        },
                        true,
                    );
                }
            }
            PreviewContent::Switch(value) => super::switch::visual::SwitchVisual {
                label:      value.label.as_deref(),
                label_side: super::switch::LabelSide::Trailing,
                on:         value.value,
                disabled:   self.state.disabled(),
                hover_t:    self.state.hovered(),
                toggle_t:   u8::from(value.value) as f32,
                appearance: None,
                focus_cue:  self.state.focused(),
                captured:   false,
            }
            .paint(theme, cx, rect),
        }
    }

    fn debug_type_name(&self) -> &'static str {
        "ControlPreview"
    }
}
