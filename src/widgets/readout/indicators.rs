//! Passive status, explicit priority and measured value presentations (HAL-350 §13).

#[cfg(test)]
mod tests;

use super::*;
use crate::{
    core::{
        text_engine::{GlyphRun, TextMetrics, compute_control_text_baseline_y},
        widget::UpdateContext,
    },
    engines::cell_source::Severity,
    widgets::sparkline::SeriesInk,
};

/// A refused content replacement leaves the retained display unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReadoutContentError {
    /// A single-line display cannot contain control characters or Unicode line separators.
    #[error("readout content must be single-line text")]
    Text,

    /// Authored series ink must contain finite channels.
    #[error("readout series ink must be finite")]
    Ink,
}

fn validate_text(text: &str) -> Result<(), ReadoutContentError> {
    if text
        .chars()
        .any(|character| character.is_control() || matches!(character, '\u{2028}' | '\u{2029}'))
    {
        return Err(ReadoutContentError::Text);
    }

    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum MarkerInk {
    Semantic(Severity),
    Series(SeriesInk),
}

/// Immutable passive marker data shared by a standalone display and List rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StatusMarkerPresentation {
    ink:     MarkerInk,
    outline: bool,
}

impl StatusMarkerPresentation {
    /// A semantic eight-pixel square accompanying separately authored readable text.
    pub fn new(severity: Severity) -> Self {
        Self {
            ink:     MarkerInk::Semantic(severity),
            outline: false,
        }
    }

    /// A six-pixel plot key using exactly the sampled series' ink resolution.
    pub fn for_series(ink: SeriesInk) -> Result<Self, ReadoutContentError> {
        if !ink.valid() {
            return Err(ReadoutContentError::Ink);
        }

        Ok(Self {
            ink:     MarkerInk::Series(ink),
            outline: false,
        })
    }

    /// Use the same mark's outlined treatment; no input or status is inferred.
    pub fn with_outline(mut self, outline: bool) -> Self {
        self.outline = outline;
        self
    }

    pub(crate) fn extent(self) -> f32 {
        if matches!(self.ink, MarkerInk::Series(_)) { 6.0 } else { 8.0 }
    }

    /// Draw within the supplied allocation and ancestor clip, with no hit target.
    pub fn paint(self, cx: &mut PaintContext, rect: RectF, layer: u32) {
        let size = self.extent().min(rect.width).min(rect.height).max(0.0);
        if size <= 0.0 || ![rect.x, rect.y, rect.width, rect.height].into_iter().all(f32::is_finite) {
            return;
        }

        let ink = match self.ink {
            MarkerInk::Series(ink) => ink.resolve(cx.theme),
            MarkerInk::Semantic(severity) => match severity {
                Severity::Success => cx.theme.colors.semantic.success,
                Severity::Warning => cx.theme.colors.semantic.warning,
                Severity::Error => cx.theme.colors.semantic.error,
                Severity::Info => cx.theme.colors.semantic.info,
                Severity::Neutral => cx.theme.colors.typography.muted,
            },
        };
        let mark = RectF::new(rect.center().x - size / 2.0, rect.center().y - size / 2.0, size, size);
        if self.outline {
            cx.scene.push_border_rect(mark, ink, 1.0_f32.min(size / 2.0), layer, None);
        } else {
            cx.scene.push_rect(mark, ink, layer, None);
        }
    }
}

/// One passive semantic or series marker. It owns no product state or input.
///
/// ```
/// use halcyon::{engines::cell_source::Severity, widgets::readout::StatusMarker};
/// let mut marker = StatusMarker::new(Severity::Success);
/// assert!(marker.set_severity(Severity::Warning));
/// assert!(!marker.set_severity(Severity::Warning));
/// ```
pub struct StatusMarker {
    id:            WidgetInternalId,
    presentation:  StatusMarkerPresentation,
    dirty:         bool,
    metrics_dirty: bool,
}

impl StatusMarker {
    /// Create an eight-pixel semantic marker.
    pub fn new(severity: Severity) -> Self {
        Self::from_presentation(StatusMarkerPresentation::new(severity))
    }

    /// Create a six-pixel key for an authored, validated sampled-series ink.
    pub fn for_series(ink: SeriesInk) -> Result<Self, ReadoutContentError> {
        Ok(Self::from_presentation(StatusMarkerPresentation::for_series(ink)?))
    }

    /// Mount the same immutable data that can be used in a List item.
    pub fn from_presentation(presentation: StatusMarkerPresentation) -> Self {
        Self {
            id: WidgetInternalId::new(),
            presentation,
            dirty: false,
            metrics_dirty: false,
        }
    }

    /// Project semantic status without emitting an event. Changing a six-pixel
    /// series key to this eight-pixel marker requests local layout; another
    /// semantic severity changes paint only. An equal projection is inert.
    pub fn set_severity(&mut self, severity: Severity) -> bool {
        self.set_presentation(StatusMarkerPresentation {
            ink:     MarkerInk::Semantic(severity),
            outline: self.presentation.outline,
        })
    }

    /// Replace the treatment, reporting a genuine difference. An intrinsic extent
    /// change requests local layout; equal-extent changes request paint only.
    /// Repeating the current presentation requests neither.
    pub fn set_presentation(&mut self, next: StatusMarkerPresentation) -> bool {
        if self.presentation == next {
            return false;
        }

        self.metrics_dirty |= self.presentation.extent() != next.extent();
        self.presentation = next;
        self.dirty = true;
        true
    }

    /// Set an outline while preserving the explicit ink.
    pub fn with_outline(mut self, outline: bool) -> Self {
        self.presentation.outline = outline;
        self
    }
}

/// Explicit alarm priority, independent of status, value or item position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    /// Square and numeral 1.
    Critical,

    /// Octagon and numeral 2.
    Warning,

    /// Ring and numeral 3.
    Advisory,
}

/// A passive shape and centered numeral, with no implicit alarm or command.
///
/// ```
/// use halcyon::widgets::readout::{Priority, PriorityBadge};
/// let badge = PriorityBadge::new(Priority::Warning).on_solid();
/// ```
pub struct PriorityBadge {
    id:       WidgetInternalId,
    priority: Priority,
    solid:    bool,
    dirty:    bool,
}

impl PriorityBadge {
    /// Create an ordinary priority presentation.
    pub fn new(priority: Priority) -> Self {
        Self {
            id: WidgetInternalId::new(),
            priority,
            solid: false,
            dirty: false,
        }
    }

    /// Contrast the shape and numeral against an enclosing solid surface in
    /// this priority's semantic color (error, warning or info, respectively).
    pub fn on_solid(mut self) -> Self {
        self.solid = true;
        self
    }

    /// Project a different priority without changing the allocated metrics.
    pub fn set_priority(&mut self, priority: Priority) -> bool {
        if self.priority == priority {
            return false;
        }

        self.priority = priority;
        self.dirty = true;
        true
    }
}

/// Stock value size, relative to the active body typography.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueReadoutSize {
    /// Twenty logical pixels at the regular thirteen-pixel base.
    Summary,

    /// Twenty-four logical pixels at the regular base.
    Intermediate,

    /// Thirty logical pixels at the regular base.
    Large,
}

/// Explicit emphasis of the value alone; this never establishes alarm priority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ValueEmphasis {
    /// Ordinary primary value, secondary unit.
    #[default]
    Neutral,

    /// Solid warning value with contrasting ink.
    Warning,

    /// Solid critical value with contrasting ink.
    Critical,
}

/// One measured value and optional unit sharing a canonical baseline.
///
/// ```
/// use halcyon::widgets::readout::{ValueReadout, ValueReadoutSize};
/// let mut reading = ValueReadout::new("12.8", "kPa").unwrap()
///     .with_size(ValueReadoutSize::Large);
/// assert!(!reading.set_content("12.8", "kPa").unwrap());
/// assert!(reading.set_content("13.2", "kPa").unwrap());
/// ```
pub struct ValueReadout {
    id:            WidgetInternalId,
    value:         String,
    unit:          String,
    size:          ValueReadoutSize,
    emphasis:      ValueEmphasis,
    content_dirty: bool,
    paint_dirty:   bool,
    fixed:         bool,
}

struct ReadoutRun {
    run:     GlyphRun,
    metrics: TextMetrics,
}

impl ReadoutRun {
    fn shape(text: &str, font: UiText, engine: &mut dyn TextEngine) -> Option<Self> {
        if text.is_empty() {
            return None;
        }

        let run = font.shape(engine, text);
        let metrics = font.run_metrics(engine, &run, None).unwrap_or_else(|_| run.metrics());

        Some(Self { run, metrics })
    }
}

struct ValueReadoutRuns {
    value: Option<ReadoutRun>,
    unit:  Option<ReadoutRun>,
}

impl ValueReadoutRuns {
    fn common_metrics(&self) -> (f32, f32) {
        self.value
            .iter()
            .chain(self.unit.iter())
            .fold((0.0_f32, 0.0_f32), |(ascent, descent), region| (ascent.max(region.metrics.ascent), descent.max(region.metrics.descent)))
    }

    fn gap(&self) -> f32 {
        if self.value.is_some() && self.unit.is_some() { 6.0 } else { 0.0 }
    }
}

impl ValueReadout {
    /// Copy validated single-line content without interpreting either string.
    pub fn new(value: impl Into<String>, unit: impl Into<String>) -> Result<Self, ReadoutContentError> {
        let (value, unit) = (value.into(), unit.into());
        validate_text(&value)?;
        validate_text(&unit)?;

        Ok(Self {
            id: WidgetInternalId::new(),
            value,
            unit,
            size: ValueReadoutSize::Summary,
            emphasis: ValueEmphasis::Neutral,
            content_dirty: false,
            paint_dirty: false,
            fixed: false,
        })
    }

    /// Borrow the authored value before clipping.
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Borrow the authored unit, which may be empty.
    pub fn unit(&self) -> &str {
        &self.unit
    }

    /// Select a stock typographic role without a raw consumer font knob.
    pub fn with_size(mut self, size: ValueReadoutSize) -> Self {
        self.size = size;
        self
    }

    /// Atomically replace content; equal text preserves all retained storage.
    pub fn set_content(&mut self, value: impl Into<String>, unit: impl Into<String>) -> Result<bool, ReadoutContentError> {
        let (value, unit) = (value.into(), unit.into());
        validate_text(&value)?;
        validate_text(&unit)?;
        if self.value == value && self.unit == unit {
            return Ok(false);
        }

        self.value = value;
        self.unit = unit;
        self.content_dirty = true;
        Ok(true)
    }

    /// Project only the value's explicit emphasis, without changing metrics.
    pub fn set_emphasis(&mut self, emphasis: ValueEmphasis) -> bool {
        if self.emphasis == emphasis {
            return false;
        }

        self.emphasis = emphasis;
        self.paint_dirty = true;
        true
    }

    fn fonts(&self, theme: &Theme) -> (UiText, UiText) {
        let extra = match self.size {
            ValueReadoutSize::Summary => 7.0,
            ValueReadoutSize::Intermediate => 11.0,
            ValueReadoutSize::Large => 17.0,
        };
        (UiText::new(theme.typography.font_size + extra, Some(DesktopFont::Medium)), theme.ui_body((theme.typography.font_size - 1.0).max(10.0)))
    }

    fn runs(&self, theme: &Theme, engine: &mut dyn TextEngine) -> ValueReadoutRuns {
        let (value_font, unit_font) = self.fonts(theme);

        ValueReadoutRuns {
            value: ReadoutRun::shape(&self.value, value_font, engine),
            unit:  ReadoutRun::shape(&self.unit, unit_font, engine),
        }
    }
}

macro_rules! passive_widget {
    ($name:ident) => {
        impl WidgetDowncast for $name {
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }
            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                self
            }
        }
    };
}
passive_widget!(StatusMarker);
passive_widget!(PriorityBadge);
passive_widget!(ValueReadout);

impl Widget for StatusMarker {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(constraints.constrain(Size::new(self.presentation.extent(), self.presentation.extent())))
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        self.presentation.paint(cx, rect, 2);
    }
    fn update(&mut self, _: f32, cx: &mut UpdateContext) {
        if std::mem::take(&mut self.metrics_dirty) {
            cx.invalidate_layout();
        }

        if std::mem::take(&mut self.dirty) {
            cx.invalidate_paint();
        }
    }
}

impl Widget for PriorityBadge {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(constraints.constrain(Size::new(16.0, 16.0)))
    }
    fn update(&mut self, _: f32, cx: &mut UpdateContext) {
        if std::mem::take(&mut self.dirty) {
            cx.invalidate_paint();
        }
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        let size = 16.0_f32.min(rect.width).min(rect.height).max(0.0);
        if size <= 0.0 {
            return;
        }

        let area = RectF::new(rect.center().x - size / 2.0, rect.center().y - size / 2.0, size, size);
        let (figure, tone) = match self.priority {
            Priority::Critical => ("1", cx.theme.colors.semantic.error),
            Priority::Warning => ("2", cx.theme.colors.semantic.warning),
            Priority::Advisory => ("3", cx.theme.colors.semantic.info),
        };
        let fill = if self.solid {
            crate::core::appearance::contrasted_color(Color::WHITE, tone, cx.theme.is_dark())
        } else {
            tone
        };
        cx.scene.begin_clip(rect, None);
        let icon = match self.priority {
            Priority::Critical => crate::core::icon::IconId::PRIORITY_CRITICAL,
            Priority::Warning => crate::core::icon::IconId::PRIORITY_WARNING,
            Priority::Advisory => crate::core::icon::IconId::PRIORITY_ADVISORY,
        };
        if let Some(definition) = cx.icon_registry.get_for_size(icon, size) {
            cx.scene.push_icon(definition, area.x, area.y, size, fill, 1);
        }

        let ink = if self.solid && self.priority == Priority::Advisory {
            // The ring is open: its numeral sits on the enclosing solid tone.
            fill
        } else if self.solid {
            crate::core::appearance::contrasted_color(tone, fill, cx.theme.is_dark())
        } else {
            match self.priority {
                Priority::Critical => Color::WHITE,
                Priority::Warning => Color::BLACK,
                Priority::Advisory => tone,
            }
        };
        let font = UiText::new((cx.theme.typography.font_size - 2.0).max(9.0), Some(DesktopFont::Bold));
        let run = font.shape(cx.text_engine, figure);
        let metrics = font.run_metrics(cx.text_engine, &run, None).unwrap_or_else(|_| run.metrics());
        let baseline = area.y + compute_control_text_baseline_y(area.height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset);
        cx.scene
            .push_text_with_backgrounds(&run, area.center().x - run.width / 2.0, baseline - run.ascent, ink, vec![], 2, None);
        cx.scene.end_clip();
    }
}

impl Widget for ValueReadout {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let runs = self.runs(cx.theme, cx.text_engine);
        let (ascent, descent) = runs.common_metrics();
        let value_width = runs.value.as_ref().map_or(0.0, |region| region.run.width);
        let unit_width = runs.unit.as_ref().map_or(0.0, |region| region.run.width);
        let height = if runs.value.is_none() && runs.unit.is_none() {
            0.0
        } else {
            ascent + descent + 2.0 * cx.theme.typography.baseline_offset.abs()
        };
        self.fixed = constraints.min_width == constraints.max_width && constraints.min_height == constraints.max_height;
        self.content_dirty = false;

        LayoutResult::fit(constraints.constrain(Size::new(value_width + runs.gap() + unit_width, height)))
    }
    fn update(&mut self, _: f32, cx: &mut UpdateContext) {
        if std::mem::take(&mut self.content_dirty) {
            if self.fixed {
                cx.invalidate_paint();
            } else {
                cx.invalidate_layout();
            }
        }

        if std::mem::take(&mut self.paint_dirty) {
            cx.invalidate_paint();
        }
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }

        let runs = self.runs(cx.theme, cx.text_engine);
        let (ascent, descent) = runs.common_metrics();
        let gap = runs.gap().min(rect.width);
        let unit_width = runs.unit.as_ref().map_or(0.0, |region| region.run.width.min(rect.width));
        let value_width = runs
            .value
            .as_ref()
            .map_or(0.0, |region| region.run.width.min((rect.width - gap - unit_width).max(0.0)));
        let baseline = rect.y + compute_control_text_baseline_y(rect.height, ascent, descent, cx.theme.typography.baseline_offset);
        let value_rect = RectF::new(rect.x, rect.y, value_width, rect.height);
        let unit_x = (value_rect.right() + gap).min(rect.right());
        let unit_rect = RectF::new(unit_x, rect.y, unit_width.min((rect.right() - unit_x).max(0.0)), rect.height);

        // Keep the fill and both text regions in one ordinary component clip.
        cx.scene.begin_clip(rect, None);
        let content_layer = crate::core::paint::LAYER_CONTENT;
        let ink = match self.emphasis {
            ValueEmphasis::Neutral => cx.theme.colors.typography.primary,
            ValueEmphasis::Warning => {
                cx.scene
                    .push_rect(value_rect, cx.theme.colors.semantic.warning, content_layer.saturating_sub(1), None);
                Color::BLACK
            }
            ValueEmphasis::Critical => {
                cx.scene
                    .push_rect(value_rect, cx.theme.colors.semantic.error, content_layer.saturating_sub(1), None);
                Color::WHITE
            }
        };
        if let Some(value) = runs.value {
            cx.scene.begin_clip(value_rect, None);
            cx.scene
                .push_text_with_backgrounds(&value.run, value_rect.x, baseline - value.run.ascent, ink, vec![], content_layer, None);
            cx.scene.end_clip();
        }

        if let Some(unit) = runs.unit {
            cx.scene.begin_clip(unit_rect, None);
            cx.scene.push_text_with_backgrounds(
                &unit.run,
                unit_rect.x,
                baseline - unit.run.ascent,
                cx.theme.colors.typography.secondary,
                vec![],
                content_layer,
                None,
            );
            cx.scene.end_clip();
        }

        cx.scene.end_clip();
    }
}
