//! The compact immutable range presenter and its ordinary retained host.

use super::*;
use crate::core::{layout::Padding, theme::Theme};

/// Refuses invalid replacement before changing a retained range presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("range domain, interval, reading or inset is invalid")]
pub struct RangeIndicatorError;

/// An explicit presentation choice, never inferred from an application value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RangeMarkerInk {
    /// Ordinary primary ink.
    Primary,

    /// Caller-authored warning indication.
    Warning,

    /// Caller-authored critical indication.
    Critical,

    /// A caller-authored color.
    Explicit(Color),
}

impl RangeMarkerInk {
    fn resolve(self, theme: &Theme) -> Color {
        match self {
            Self::Primary => theme.colors.typography.primary,
            Self::Warning => theme.colors.semantic.warning,
            Self::Critical => theme.colors.semantic.error,
            Self::Explicit(color) => color,
        }
    }
}

/// One validated, immutable transform and presenter shared by a cell and a widget.
#[derive(Debug, Clone, PartialEq)]
pub struct RangePresentation {
    domain:   (f64, f64),
    interval: Option<(f64, f64)>,
    value:    Option<f64>,
    ink:      RangeMarkerInk,
    insets:   Padding,
}

impl RangePresentation {
    /// Validates finite increasing domain, optional ordered interval and reading.
    /// An interval can extend outside the domain; only its intersection is drawn.
    pub fn new(domain: (f64, f64), interval: Option<(f64, f64)>, value: Option<f64>) -> Result<Self, RangeIndicatorError> {
        if !domain.0.is_finite()
            || !domain.1.is_finite()
            || domain.0 >= domain.1
            || interval.is_some_and(|(low, high)| !low.is_finite() || !high.is_finite() || low > high)
            || value.is_some_and(|value| !value.is_finite())
        {
            return Err(RangeIndicatorError);
        }

        Ok(Self {
            domain,
            interval,
            value,
            ink: RangeMarkerInk::Primary,
            insets: Padding::all(0.0),
        })
    }

    /// Adds finite nonnegative content insets without changing actual data.
    pub fn with_insets(mut self, insets: Padding) -> Result<Self, RangeIndicatorError> {
        if [insets.left, insets.right, insets.top, insets.bottom]
            .into_iter()
            .any(|value| !value.is_finite() || value < 0.0)
        {
            return Err(RangeIndicatorError);
        }
        self.insets = insets;
        Ok(self)
    }

    /// Sets an explicit marker role or finite authored color.
    pub fn with_marker_ink(mut self, ink: RangeMarkerInk) -> Result<Self, RangeIndicatorError> {
        if let RangeMarkerInk::Explicit(color) = ink
            && [color.r, color.g, color.b, color.a].into_iter().any(|value| !value.is_finite())
        {
            return Err(RangeIndicatorError);
        }
        self.ink = ink;
        Ok(self)
    }

    /// Returns the original reading, including an out-of-domain actual value.
    pub fn value(&self) -> Option<f64> {
        self.value
    }

    /// Returns the caller's original domain.
    pub fn domain(&self) -> (f64, f64) {
        self.domain
    }

    /// Returns the caller's original optional interval.
    pub fn interval(&self) -> Option<(f64, f64)> {
        self.interval
    }

    /// Paints the ten-pixel stock track, interval and three-pixel actual marker.
    pub fn paint(&self, cx: &mut PaintContext, rect: RectF, layer: u32) {
        if rect.width <= 0.0 || rect.height <= 0.0 || ![rect.x, rect.y, rect.right(), rect.bottom()].into_iter().all(f32::is_finite) {
            return;
        }

        let visible = if let Some(geometry) = cx.own_presentation_geometry() {
            geometry
                .clip
                .translate(geometry.cumulative_scroll.0, geometry.cumulative_scroll.1)
                .intersection(&rect)
        } else {
            let (width, height) = cx.viewport_size();
            RectF::new(0.0, 0.0, width, height).intersection(&rect)
        };
        let Some(visible) = visible.filter(|visible| visible.width > 0.0 && visible.height > 0.0) else {
            return;
        };
        let layer = layer.min(u32::MAX - 2);
        let width = (rect.width - self.insets.left - self.insets.right).max(0.0);
        let height = (rect.height - self.insets.top - self.insets.bottom).clamp(0.0, 10.0);
        if width <= 0.0 || height <= 0.0 {
            return;
        }

        let track = RectF::new(
            rect.x + self.insets.left,
            rect.y + self.insets.top + (rect.height - self.insets.top - self.insets.bottom - height).max(0.0) * 0.5,
            width,
            height,
        );
        if ![track.x, track.y, track.right(), track.bottom()].into_iter().all(f32::is_finite) {
            return;
        }

        let border = 1.0_f32.min(width * 0.5).min(height * 0.5);
        let inner = RectF::new(track.x + border, track.y + border, (width - border * 2.0).max(0.0), (height - border * 2.0).max(0.0));
        let fraction = |value: f64| {
            let span = self.domain.1 - self.domain.0;
            if span.is_finite() {
                ((value - self.domain.0) / span).clamp(0.0, 1.0) as f32
            } else {
                ((value * 0.5 - self.domain.0 * 0.5) / (self.domain.1 * 0.5 - self.domain.0 * 0.5)).clamp(0.0, 1.0) as f32
            }
        };
        cx.scene.begin_clip(rect, None);
        if let Some(fill) = track.intersection(&visible) {
            cx.scene.push_rect(fill, cx.theme.colors.surfaces.content, layer, None);
        }

        for edge in [
            RectF::new(track.x, track.y, width, border),
            RectF::new(track.x, track.bottom() - border, width, border),
            RectF::new(track.x, track.y, border, height),
            RectF::new(track.right() - border, track.y, border, height),
        ] {
            if let Some(edge) = edge.intersection(&visible) {
                cx.scene.push_rect(edge, cx.theme.colors.borders.subtle, layer + 1, None);
            }
        }

        if let Some((low, high)) = self.interval {
            let (low, high) = (low.max(self.domain.0), high.min(self.domain.1));
            if low < high {
                let x = inner.x + fraction(low) * inner.width;
                let zone = RectF::new(x, inner.y + border, (fraction(high) - fraction(low)) * inner.width, (inner.height - border * 2.0).max(0.0));
                if let Some(zone) = zone.intersection(&visible) {
                    cx.scene.push_rect(zone, cx.theme.colors.typography.muted.with_alpha(0.35), layer + 1, None);
                }
            }
        }

        if let Some(value) = self.value {
            let mark_width = 3.0_f32.min(inner.width);
            if mark_width > 0.0 && inner.height > 0.0 {
                let x = (inner.x + fraction(value) * inner.width - mark_width * 0.5).clamp(inner.x, (inner.right() - mark_width).max(inner.x));
                if let Some(mark) = RectF::new(x, inner.y, mark_width, inner.height).intersection(&visible) {
                    cx.scene.push_rect(mark, self.ink.resolve(cx.theme), layer + 2, None);
                }
            }
        }
        cx.scene.end_clip();
    }
}

/// A noninteractive retained host for the exact shared compact range presentation.
pub struct RangeIndicator {
    id:           WidgetInternalId,
    presentation: RangePresentation,
}

impl RangeIndicator {
    /// Installs a validated presentation with a stable identity.
    pub fn new(presentation: RangePresentation) -> Self {
        Self {
            id: WidgetInternalId::new(),
            presentation,
        }
    }

    /// Borrows the current immutable presentation.
    pub fn presentation(&self) -> &RangePresentation {
        &self.presentation
    }

    /// Changes only real presentation input; true requests ordinary Paint invalidation.
    pub fn set_presentation(&mut self, presentation: RangePresentation) -> bool {
        if self.presentation == presentation {
            return false;
        }
        self.presentation = presentation;
        true
    }
}

impl WidgetDowncast for RangeIndicator {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for RangeIndicator {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[crate::core::widget_tree::NodeId]) -> LayoutResult {
        LayoutResult::fit(constraints.constrain(Size::new(132.0, 10.0)))
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[crate::core::widget_tree::NodeId]) {
        self.presentation.paint(cx, rect, LAYER_CONTENT);
    }
}
