//! HAL-308A: immutable sampled lines shared by ordinary widgets and cell paint.

use super::*;
use crate::core::{layout::Padding, math::Point, theme::Theme};
use std::sync::Arc;

/// A refused sampled-line or axis replacement; the retained value stays intact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SeriesError {
    /// Samples must be finite and strictly ordered by increasing x.
    #[error("samples must be finite with strictly increasing x")]
    Samples,

    /// Domains and minimum vertical extents must be finite and increasing.
    #[error("series bounds must be finite and increasing")]
    Bounds,

    /// Widths, insets, colors and reference geometry must be finite and valid.
    #[error("invalid series style geometry")]
    Style,

    /// Axis positions must be finite, increasing and within the normalized span.
    #[error("axis positions must increase within zero through one")]
    Axis,
}

/// Validated, immutable samples. Clones share their owned buffer.
#[derive(Debug, Clone)]
pub struct LineSeries(Arc<[(f64, f64)]>);

impl PartialEq for LineSeries {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

impl LineSeries {
    /// Copies or takes an owned buffer without sorting, filling or resampling.
    pub fn new(samples: impl Into<Arc<[(f64, f64)]>>) -> Result<Self, SeriesError> {
        let samples = samples.into();
        if samples.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) || samples.windows(2).any(|pair| pair[0].0 >= pair[1].0) {
            return Err(SeriesError::Samples);
        }

        Ok(Self(samples))
    }

    /// An empty, valid offer with no stroke.
    pub fn empty() -> Self {
        Self(Arc::from([]))
    }

    /// Borrows the original finite, ordered samples at their original precision.
    pub fn samples(&self) -> &[(f64, f64)] {
        &self.0
    }
}

/// Theme ink or an explicitly authored color treatment; geometry is unaffected.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SeriesInk {
    /// Ordinary primary text ink.
    Primary,

    /// Quiet secondary text ink.
    Secondary,

    /// The caller explicitly requests the warning role.
    Warning,

    /// One authored color in either palette.
    Explicit(Color),

    /// Authored inks for the same series in the two stock palettes.
    Palette { dark: Color, light: Color },
}

impl SeriesInk {
    pub(crate) fn resolve(self, theme: &Theme) -> Color {
        match self {
            Self::Primary => theme.colors.typography.primary,
            Self::Secondary => theme.colors.typography.secondary,
            Self::Warning => theme.colors.semantic.warning,
            Self::Explicit(color) => color,
            Self::Palette { dark, light } => {
                if theme.is_dark() {
                    dark
                } else {
                    light
                }
            }
        }
    }

    pub(crate) fn valid(self) -> bool {
        let finite = |color: Color| [color.r, color.g, color.b, color.a].into_iter().all(f32::is_finite);
        match self {
            Self::Explicit(color) => finite(color),
            Self::Palette { dark, light } => finite(dark) && finite(light),
            _ => true,
        }
    }
}

/// One caller-authored horizontal reference, using the series data transform.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesReference {
    /// Data-space y; an out-of-view value produces no edge mark.
    pub value: f64,

    /// Finite positive logical stroke thickness.
    pub width: f32,

    /// Explicit stock role or authored ink.
    pub ink: SeriesInk,

    /// Optional finite positive dash and gap lengths in logical pixels.
    pub dash: Option<(f32, f32)>,
}

/// Presentation inputs validated together when installed in a presenter.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesStyle {
    /// Explicit horizontal window, or the full sample span.
    pub domain: Option<(f64, f64)>,

    /// Optional minimum vertical extent, expanded to contain visible values.
    pub vertical_extent: Option<(f64, f64)>,

    /// Finite positive logical stroke width; default one.
    pub width: f32,

    /// Stock secondary ink by default.
    pub ink: SeriesInk,

    /// Minimum content clearance; the half stroke is reserved where necessary.
    pub insets: Padding,

    /// Paint the neutral data-well surface when true.
    pub surface: bool,

    /// Vertical and horizontal subdivisions; zero suppresses that grid axis.
    pub grid: Option<(u16, u16)>,

    /// Immutable presentation references, independent of application semantics.
    pub references: Vec<SeriesReference>,
}

impl Default for SeriesStyle {
    fn default() -> Self {
        Self {
            domain:          None,
            vertical_extent: None,
            width:           1.0,
            ink:             SeriesInk::Secondary,
            insets:          Padding::all(0.0),
            surface:         false,
            grid:            None,
            references:      Vec::new(),
        }
    }
}

fn bounds_valid(bounds: (f64, f64)) -> bool {
    bounds.0.is_finite() && bounds.1.is_finite() && bounds.0 < bounds.1
}

fn style_valid(style: &SeriesStyle) -> bool {
    style.domain.is_none_or(bounds_valid)
        && style.vertical_extent.is_none_or(bounds_valid)
        && style.width.is_finite()
        && style.width > 0.0
        && style.ink.valid()
        && [style.insets.left, style.insets.right, style.insets.top, style.insets.bottom]
            .into_iter()
            .all(|v| v.is_finite() && v >= 0.0)
        && style.references.iter().all(|reference| {
            reference.value.is_finite()
                && reference.width.is_finite()
                && reference.width > 0.0
                && reference.ink.valid()
                && reference
                    .dash
                    .is_none_or(|(on, off)| on.is_finite() && off.is_finite() && on > 0.0 && off > 0.0 && (on + off).is_finite())
        })
}

// Subtract the origin before normalization. Halving is needed only for a span
// whose difference overflows despite finite endpoints.
fn fraction(value: f64, start: f64, end: f64) -> f64 {
    if start == end {
        return 0.5;
    }

    let span = end - start;
    if span.is_finite() {
        (value - start) / span
    } else {
        (value * 0.5 - start * 0.5) / (end * 0.5 - start * 0.5)
    }
}

fn clipped_segment(a: (f64, f64), b: (f64, f64), clip: RectF) -> Option<(Point, Point)> {
    let delta = (b.0 - a.0, b.1 - a.1);
    let mut enter = 0.0_f64;
    let mut leave = 1.0_f64;
    for (p, q) in [
        (-delta.0, a.0 - f64::from(clip.x)),
        (delta.0, f64::from(clip.right()) - a.0),
        (-delta.1, a.1 - f64::from(clip.y)),
        (delta.1, f64::from(clip.bottom()) - a.1),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                enter = enter.max(t);
            } else {
                leave = leave.min(t);
            }

            if enter > leave {
                return None;
            }
        }
    }

    let point = |t: f64| {
        Point::new(
            (a.0 + delta.0 * t).clamp(f64::from(clip.x), f64::from(clip.right())) as f32,
            (a.1 + delta.1 * t).clamp(f64::from(clip.y), f64::from(clip.bottom())) as f32,
        )
    };
    Some((point(enter), point(leave)))
}

/// A validated immutable line presenter, usable directly from a real cell painter.
#[derive(Debug, Clone)]
pub struct LinePresentation {
    series:     LineSeries,
    style:      SeriesStyle,
    normalized: Arc<[(f64, f64)]>,
    extent:     Option<(f64, f64)>,
}

impl PartialEq for LinePresentation {
    fn eq(&self, other: &Self) -> bool {
        self.series == other.series && self.style == other.style
    }
}

impl LinePresentation {
    /// Validates and clips the data window once, preserving nonuniform spacing.
    pub fn new(series: LineSeries, style: SeriesStyle) -> Result<Self, SeriesError> {
        if !style_valid(&style) {
            return Err(SeriesError::Style);
        }

        let data = series.samples();
        let domain = style.domain.or_else(|| Some((data.first()?.0, data.last()?.0)));
        let mut visible = Vec::new();
        if let Some((start, end)) = domain {
            if data.len() == 1 && data[0].0 >= start && data[0].0 <= end {
                visible.push(data[0]);
            }

            for pair in data.windows(2) {
                let left = pair[0].0.max(start);
                let right = pair[1].0.min(end);
                if left > right {
                    continue;
                }

                for x in [left, right] {
                    let t = fraction(x, pair[0].0, pair[1].0);
                    let y = pair[0].1 * (1.0 - t) + pair[1].1 * t;
                    if !y.is_finite() {
                        return Err(SeriesError::Samples);
                    }

                    if visible.last().is_none_or(|point: &(f64, f64)| point.0 != x) {
                        visible.push((x, y));
                    }
                }
            }
        }

        let extent = visible
            .first()
            .map(|point| {
                visible
                    .iter()
                    .fold(style.vertical_extent.unwrap_or((point.1, point.1)), |(low, high), point| (low.min(point.1), high.max(point.1)))
            })
            .or(style.vertical_extent);
        let normalized = if let (Some((start, end)), Some((low, high))) = (domain, extent) {
            visible
                .into_iter()
                .map(|(x, y)| (fraction(x, start, end), fraction(y, low, high)))
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        if normalized.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
            return Err(SeriesError::Samples);
        }

        Ok(Self {
            series,
            style,
            normalized: normalized.into(),
            extent,
        })
    }

    /// Borrows the original immutable sample offer.
    pub fn series(&self) -> &LineSeries {
        &self.series
    }

    /// Borrows the validated style.
    pub fn style(&self) -> &SeriesStyle {
        &self.style
    }

    /// Replaces style atomically, sharing normalized geometry for ink-only changes.
    pub fn restyled(&self, style: SeriesStyle) -> Result<Self, SeriesError> {
        if !style_valid(&style) {
            return Err(SeriesError::Style);
        }

        if style.domain != self.style.domain || style.vertical_extent != self.style.vertical_extent {
            return Self::new(self.series.clone(), style);
        }

        Ok(Self { style, ..self.clone() })
    }

    /// Paints the same ordinary vector scene as LineChart, in this allocated cell.
    pub fn paint(&self, cx: &mut PaintContext, rect: RectF, layer: u32) {
        if rect.width <= 0.0 || rect.height <= 0.0 || ![rect.x, rect.y, rect.right(), rect.bottom()].into_iter().all(f32::is_finite) {
            return;
        }

        let layer = layer.min(u32::MAX - 3);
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
        let half = self.style.width * 0.5;
        let left = self.style.insets.left.max(half);
        let top = self.style.insets.top.max(half);
        let area = RectF::new(
            rect.x + left,
            rect.y + top,
            (rect.width - left - self.style.insets.right.max(half)).max(0.0),
            (rect.height - top - self.style.insets.bottom.max(half)).max(0.0),
        );
        if ![area.x, area.y, area.right(), area.bottom()].into_iter().all(f32::is_finite) {
            return;
        }
        cx.scene.begin_clip(rect, None);
        if self.style.surface {
            cx.scene.push_rect(rect, cx.theme.colors.surfaces.content, layer, None);
        }

        if area.width > 0.0 && area.height > 0.0 {
            if let Some((vertical, horizontal)) = self.style.grid {
                for (count, vertical) in [
                    (vertical.min(area.width.floor().max(0.0) as u16), true),
                    (horizontal.min(area.height.floor().max(0.0) as u16), false),
                ] {
                    if count == 0 {
                        continue;
                    }

                    for index in 0..=count {
                        let t = f32::from(index) / f32::from(count);
                        let (a, b) = if vertical {
                            let x = f64::from(area.x) + f64::from(area.width) * f64::from(t);
                            ((x, f64::from(area.y)), (x, f64::from(area.bottom())))
                        } else {
                            let y = f64::from(area.y) + f64::from(area.height) * f64::from(t);
                            ((f64::from(area.x), y), (f64::from(area.right()), y))
                        };
                        if let Some((a, b)) = clipped_segment(a, b, visible) {
                            cx.scene
                                .push_polyline(vec![a, b], 1.0, cx.theme.colors.borders.subtle.with_alpha(0.5), layer + 1, None);
                        }
                    }
                }
            }

            if let Some((low, high)) = self.extent {
                for reference in &self.style.references {
                    if reference.value < low || reference.value > high {
                        continue;
                    }

                    let y = (f64::from(area.bottom()) - fraction(reference.value, low, high) * f64::from(area.height)) as f32;
                    if !y.is_finite() {
                        continue;
                    }

                    let ink = reference.ink.resolve(cx.theme);
                    if let Some((on, off)) = reference.dash {
                        if let Some(clip) = visible.intersection(&area) {
                            let period = f64::from(on) + f64::from(off);
                            let pixel = 1.0 / f64::from(cx.scale_factor);
                            // Resolve only representable, visible decoration. This
                            // bound follows the actual target, never sample count.
                            if !pixel.is_finite() || period < pixel {
                                continue;
                            }

                            let start = ((f64::from(clip.x) - f64::from(area.x)) / period).floor();
                            let count = (f64::from(clip.width) / period).ceil() + 2.0;
                            if !count.is_finite() || count > f64::from(u32::MAX) {
                                continue;
                            }

                            let mut dashes = Vec::new();
                            if dashes.try_reserve_exact(count as usize).is_err() {
                                continue;
                            }

                            for index in 0..count as usize {
                                let x = f64::from(area.x) + (start + index as f64) * period;
                                let left = x.max(f64::from(clip.x));
                                let right = (x + f64::from(on)).min(f64::from(clip.right()));
                                let top = (f64::from(y) - f64::from(reference.width) * 0.5).max(f64::from(clip.y));
                                let bottom = (f64::from(y) + f64::from(reference.width) * 0.5).min(f64::from(clip.bottom()));
                                if right > left && bottom > top {
                                    dashes.push(RectF::new(left as f32, top as f32, (right - left) as f32, (bottom - top) as f32));
                                }
                            }
                            cx.scene.push_rect_mesh(&dashes, ink, layer + 2);
                        }
                    } else {
                        if let Some((a, b)) = clipped_segment((f64::from(area.x), f64::from(y)), (f64::from(area.right()), f64::from(y)), visible) {
                            cx.scene.push_polyline(vec![a, b], reference.width.min(visible.height), ink, layer + 2, None);
                        }
                    }
                }
            }

            if self.normalized.len() >= 2 {
                let position =
                    |point: (f64, f64)| (f64::from(area.x) + point.0 * f64::from(area.width), f64::from(area.bottom()) - point.1 * f64::from(area.height));
                let mut run = Vec::new();
                let ink = self.style.ink.resolve(cx.theme);
                for pair in self.normalized.windows(2) {
                    let segment = clipped_segment(position(pair[0]), position(pair[1]), visible);
                    if let Some((a, b)) = segment {
                        if run.last().is_some_and(|last| *last != a) {
                            cx.scene.push_polyline(std::mem::take(&mut run), self.style.width, ink, layer + 3, None);
                        }

                        if run.is_empty() {
                            run.push(a);
                        }
                        run.push(b);
                    } else if !run.is_empty() {
                        cx.scene.push_polyline(std::mem::take(&mut run), self.style.width, ink, layer + 3, None);
                    }
                }

                if !run.is_empty() {
                    cx.scene.push_polyline(run, self.style.width, ink, layer + 3, None);
                }
            }
        }
        cx.scene.end_clip();
    }
}

/// An inert retained host for a shared immutable line presenter. No clock or input.
pub struct LineChart {
    id:           WidgetInternalId,
    presentation: LinePresentation,
}

impl LineChart {
    /// Installs a validated presentation with a fresh stable mount identity.
    pub fn new(presentation: LinePresentation) -> Self {
        Self {
            id: WidgetInternalId::new(),
            presentation,
        }
    }

    /// Reads the current immutable presentation.
    pub fn presentation(&self) -> &LinePresentation {
        &self.presentation
    }

    /// Returns true only for a changed presentation; callers invalidate Paint then.
    pub fn set_presentation(&mut self, presentation: LinePresentation) -> bool {
        if self.presentation == presentation {
            return false;
        }
        self.presentation = presentation;
        true
    }

    /// Validates a replacement data offer without changing identity or style.
    pub fn set_series(&mut self, series: LineSeries) -> Result<bool, SeriesError> {
        if self.presentation.series == series {
            return Ok(false);
        }

        let next = LinePresentation::new(series, self.presentation.style.clone())?;
        Ok(self.set_presentation(next))
    }

    /// Validates a replacement style without changing identity or original data.
    pub fn set_style(&mut self, style: SeriesStyle) -> Result<bool, SeriesError> {
        if self.presentation.style == style {
            return Ok(false);
        }

        let next = self.presentation.restyled(style)?;
        Ok(self.set_presentation(next))
    }
}

impl WidgetDowncast for LineChart {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for LineChart {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(constraints.constrain(Size::new(200.0, 85.0)))
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        self.presentation.paint(cx, rect, 0);
    }
}
