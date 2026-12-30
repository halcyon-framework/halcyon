//! Independently composable caller-authored axis captions under HAL-308A.

use super::{SeriesError, *};
use crate::widgets::label::{Label, LabelColorRole};

/// A caption at a caller-authored normalized horizontal position.
#[derive(Debug, Clone, PartialEq)]
pub struct AxisCaption {
    /// Increasing finite position within zero through one.
    pub position: f64,

    /// The caller owns formatting, locale, units and meaning.
    pub text: String,
}

impl AxisCaption {
    /// Creates an input caption; installation validates its position atomically.
    pub fn new(position: f64, text: impl Into<String>) -> Self {
        Self { position, text: text.into() }
    }
}

/// An inert retained horizontal label strip with no chart or sibling dependency.
pub struct AxisLabels {
    id:       WidgetInternalId,
    captions: Vec<AxisCaption>,
    labels:   Vec<Label>,
    bounds:   Vec<Option<RectF>>,
    insets:   (f32, f32),
}

impl AxisLabels {
    /// Validates copied captions independently of any chart.
    pub fn new(captions: Vec<AxisCaption>) -> Result<Self, SeriesError> {
        let mut axis = Self {
            id:       WidgetInternalId::new(),
            captions: Vec::new(),
            labels:   Vec::new(),
            bounds:   Vec::new(),
            insets:   (0.0, 0.0),
        };
        axis.set_captions(captions)?;
        Ok(axis)
    }

    /// Reserves outer space from the same parent column allocation as other content.
    pub fn with_span_insets(mut self, left: f32, right: f32) -> Result<Self, SeriesError> {
        if !left.is_finite() || !right.is_finite() || left < 0.0 || right < 0.0 {
            return Err(SeriesError::Style);
        }
        self.insets = (left, right);
        Ok(self)
    }

    /// Borrows the authored positions and captions.
    pub fn captions(&self) -> &[AxisCaption] {
        &self.captions
    }

    /// Borrows actual retained text allocations; omitted captions have no rectangle.
    pub fn label_bounds(&self) -> &[Option<RectF>] {
        &self.bounds
    }

    /// Atomically replaces captions. False means no layout or paint invalidation.
    pub fn set_captions(&mut self, captions: Vec<AxisCaption>) -> Result<bool, SeriesError> {
        if captions
            .iter()
            .any(|caption| !caption.position.is_finite() || !(0.0..=1.0).contains(&caption.position))
            || captions.windows(2).any(|pair| pair[0].position >= pair[1].position)
        {
            return Err(SeriesError::Axis);
        }

        if self.captions == captions {
            return Ok(false);
        }

        self.labels = captions
            .iter()
            .map(|caption| Label::new(&caption.text).with_size(12.0).with_color_role(LabelColorRole::Secondary))
            .collect();
        self.bounds = vec![None; captions.len()];
        self.captions = captions;
        Ok(true)
    }
}

impl WidgetDowncast for AxisLabels {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for AxisLabels {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let size = constraints.constrain(Size::new(200.0, 24.0));
        self.bounds.fill(None);
        if self.labels.is_empty() || size.width <= 0.0 || size.height <= 0.0 {
            return LayoutResult::fit(size);
        }

        let measured: Vec<_> = self
            .labels
            .iter_mut()
            .map(|label| label.layout(cx, Constraints::new(0.0, f32::INFINITY, 0.0, size.height), &[]).size)
            .collect();
        let first = measured[0].width * 0.5;
        let last = measured[measured.len() - 1].width * 0.5;
        let start = self.insets.0.max(first);
        let end = (size.width - self.insets.1).min(size.width - last);
        if end < start {
            return LayoutResult::fit(size);
        }

        let placements: Vec<_> = measured
            .iter()
            .zip(&self.captions)
            .map(|(measured, caption)| {
                let center = match caption.position {
                    0.0 => start,
                    1.0 => end,
                    position => start + (end - start) * position as f32,
                };
                let left = center - measured.width * 0.5;
                // Outer text keeps its measured origin. Intersecting only its
                // terminal allocation absorbs addition roundoff at the edge.
                let width = if caption.position == 1.0 {
                    measured.width.min((size.width - left).max(0.0))
                } else {
                    measured.width
                };
                RectF::new(left, (size.height - measured.height).max(0.0) * 0.5, width, measured.height)
            })
            .collect();
        let last_index = placements.len() - 1;
        let outer = placements[last_index];
        let mut previous = f32::NEG_INFINITY;
        for (index, rect) in placements.into_iter().enumerate() {
            if rect.x < 0.0 || rect.right() > size.width || rect.height > size.height || rect.x < previous {
                continue;
            }

            if index != last_index && index != 0 && rect.right() + 2.0 > outer.x {
                continue;
            }

            if index == last_index && rect.x < previous {
                continue;
            }
            self.bounds[index] = Some(rect);
            previous = rect.right() + 2.0;
        }

        LayoutResult::fit(size)
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        cx.scene.begin_clip(rect, None);
        for (label, bounds) in self.labels.iter().zip(&self.bounds) {
            if let Some(bounds) = bounds {
                label.paint(cx, bounds.translate(rect.x, rect.y), &[]);
            }
        }
        cx.scene.end_clip();
    }
}
