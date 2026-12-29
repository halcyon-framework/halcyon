//! Setup-only outlines for the existing built-in symbol centerlines.
//!
//! HAL-265 keeps IconBuilder's public primitives and raw definitions intact.
//! Only builtin_registry requests this private builder's standard-size variant.

use crate::core::{icon::*, icon_builder::IconBuilder};

type Point = (f32, f32);

pub(super) struct BuiltinBuilder {
    inner:   IconBuilder,
    width:   Option<f32>,
    viewbox: f32,
    pending: Vec<Point>,
}

impl BuiltinBuilder {
    pub(super) fn new(viewbox: f32, width: Option<f32>) -> Self {
        Self {
            inner: IconBuilder::new(viewbox),
            width,
            viewbox,
            pending: Vec::new(),
        }
    }

    fn flush(mut self) -> Self {
        if let Some(width) = self.width {
            let points = bounded_outline(&self.pending, width, self.viewbox);
            self.inner = self.inner.polygon(&points);
            self.pending.clear();
        }

        self
    }

    pub(super) fn line(mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32) -> Self {
        if self.width.is_none() {
            self.inner = self.inner.line(x0, y0, x1, y1, width);
            return self;
        }

        let (a, b) = ((x0, y0), (x1, y1));
        if distance(a, b) < 0.001 {
            return self;
        }

        // Consecutive authored segments share one joined outline, including
        // arrow arms supplied from their common tip in opposite directions.
        if self.pending.last() == Some(&a) {
            self.pending.push(b);
        } else if self.pending.last() == Some(&b) {
            self.pending.push(a);
        } else if self.pending.first() == Some(&a) {
            self.pending.insert(0, b);
        } else if self.pending.first() == Some(&b) {
            self.pending.insert(0, a);
        } else {
            self = self.flush();
            self.pending.extend([a, b]);
        }

        self
    }

    pub(super) fn polyline(mut self, points: &[Point], width: f32) -> Self {
        self = self.flush();
        self.inner = if let Some(width) = self.width {
            self.inner.polygon(&bounded_outline(points, width, self.viewbox))
        } else {
            self.inner.polyline(points, width)
        };

        self
    }

    pub(super) fn layer(mut self, role: LayerRole) -> Self {
        self = self.flush();
        self.inner = self.inner.layer(role);

        self
    }

    pub(super) fn polygon(mut self, points: &[Point]) -> Self {
        self = self.flush();
        self.inner = self.inner.polygon(points);

        self
    }

    pub(super) fn rect(mut self, x: f32, y: f32, width: f32, height: f32) -> Self {
        self = self.flush();
        self.inner = self.inner.rect(x, y, width, height);

        self
    }

    /// The PLUS/MINUS authored rectangles explicitly represent centerline bars.
    pub(super) fn line_rect(self, x: f32, y: f32, width: f32, height: f32) -> Self {
        if self.width.is_none() {
            return self.rect(x, y, width, height);
        }

        if width >= height {
            self.line(x, y + height * 0.5, x + width, y + height * 0.5, height)
        } else {
            self.line(x + width * 0.5, y, x + width * 0.5, y + height, width)
        }
    }

    pub(super) fn rounded_rect(mut self, x: f32, y: f32, width: f32, height: f32, radius: f32) -> Self {
        self = self.flush();
        self.inner = self.inner.rounded_rect(x, y, width, height, radius);

        self
    }

    pub(super) fn circle(mut self, x: f32, y: f32, radius: f32) -> Self {
        self = self.flush();
        self.inner = self.inner.circle(x, y, radius);

        self
    }

    pub(super) fn ring(mut self, x: f32, y: f32, inner: f32, outer: f32) -> Self {
        self = self.flush();
        let (inner, outer) = if let Some(width) = self.width {
            let center = (inner + outer) * 0.5;
            ((center - width * 0.5).max(0.0), center + width * 0.5)
        } else {
            (inner, outer)
        };
        self.inner = self.inner.ring(x, y, inner, outer);

        self
    }

    pub(super) fn arc_stroke(mut self, x: f32, y: f32, radius: f32, start: f32, end: f32, width: f32) -> Self {
        self = self.flush();
        self.inner = self.inner.arc_stroke(x, y, radius, start, end, self.width.unwrap_or(width));

        self
    }

    pub(super) fn build(self, id: IconId, name: &'static str, role: IconRole, mode: IconRenderMode) -> IconDefinition {
        let computed = self.width.is_some();
        let mut definition = self.flush().inner.build(id, name, role, mode);
        if computed {
            for layer in &mut definition.layers {
                layer.skip_precision = true;
            }
        }

        definition
    }
}

fn distance(a: Point, b: Point) -> f32 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

fn offset(point: Point, delta: Point, amount: f32) -> Point {
    (point.0 + delta.0 * amount, point.1 + delta.1 * amount)
}

/// Intersect the prepared filled outline with its authored allocation. Small
/// standard sizes can put a square cap beyond the viewbox; the centerline is
/// unchanged. This work runs once at registry construction, never during Paint.
fn bounded_outline(points: &[Point], width: f32, viewbox: f32) -> Vec<Point> {
    let mut polygon = outline(points, width);
    for (axis, boundary, lower) in [(0, 0.0, true), (0, viewbox, false), (1, 0.0, true), (1, viewbox, false)] {
        let coordinate = |point: Point| if axis == 0 { point.0 } else { point.1 };
        let inside = |point| if lower { coordinate(point) >= boundary } else { coordinate(point) <= boundary };
        let Some(&last) = polygon.last() else { break };
        let mut previous = last;
        let mut clipped = Vec::new();
        for &current in &polygon {
            if inside(previous) != inside(current) {
                let t = (boundary - coordinate(previous)) / (coordinate(current) - coordinate(previous));
                let intersection = if axis == 0 {
                    (boundary, previous.1 + t * (current.1 - previous.1))
                } else {
                    (previous.0 + t * (current.0 - previous.0), boundary)
                };
                clipped.push(intersection);
            }
            if inside(current) {
                clipped.push(current);
            }
            previous = current;
        }
        polygon = clipped;
    }
    polygon
}

/// Open centerline outline with square caps and bounded miters, prepared at setup.
/// Rings and arcs use IconBuilder directly; no closed contour is combined here.
fn outline(points: &[Point], width: f32) -> Vec<Point> {
    let mut clean = Vec::new();
    for &point in points {
        if clean.last().is_none_or(|&previous| distance(previous, point) >= 0.001) {
            clean.push(point);
        }
    }

    if clean.len() < 2 {
        return Vec::new();
    }

    let segments: Vec<_> = clean
        .windows(2)
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let length = distance(a, b);
            let tangent = ((b.0 - a.0) / length, (b.1 - a.1) / length);
            (tangent, (-tangent.1, tangent.0))
        })
        .collect();
    let half = width * 0.5;
    let mut sides = [Vec::new(), Vec::new()];
    for (side, sign) in sides.iter_mut().zip([1.0, -1.0]) {
        for (index, &point) in clean.iter().enumerate() {
            if index == 0 {
                side.push(offset(offset(point, segments[0].0, -half), segments[0].1, sign * half));
            } else if index == clean.len() - 1 {
                let &(tangent, normal) = segments.last().unwrap();
                side.push(offset(offset(point, tangent, half), normal, sign * half));
            } else {
                let previous = segments[(index + segments.len() - 1) % segments.len()].1;
                let next = segments[index % segments.len()].1;
                let denominator = 1.0 + previous.0 * next.0 + previous.1 * next.1;
                // INV-265-BUILTIN-LEGIBILITY: a reversal or acute join becomes
                // a bevel rather than an unbounded spike outside its allocation.
                if denominator <= 0.0001 {
                    side.extend([offset(point, previous, sign * half), offset(point, next, sign * half)]);
                    continue;
                }
                let miter = ((previous.0 + next.0) / denominator, (previous.1 + next.1) / denominator);
                if miter.0.hypot(miter.1) <= 4.0 {
                    side.push(offset(point, miter, sign * half));
                } else {
                    side.extend([offset(point, previous, sign * half), offset(point, next, sign * half)]);
                }
            }
        }
    }

    let [mut left, right] = sides;
    left.extend(right.into_iter().rev());

    left
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_instrument_open_line_caps_and_reversals() {
        let line = [(4.0, 8.0), (20.0, 8.0)];
        assert_eq!(outline(&line, 4.0), [(2.0, 10.0), (22.0, 10.0), (22.0, 6.0), (2.0, 6.0)]);
        assert_eq!(outline(&[(4.0, 8.0), (4.0, 8.0), (20.0, 8.0), (20.0, 8.0)], 4.0), outline(&line, 4.0));
        assert!(outline(&[(4.0, 8.0), (4.0, 8.0)], 4.0).is_empty());

        for points in [&[(2.0, 12.0), (12.0, 12.0), (2.0, 12.0)][..], &[(4.0, 4.0), (12.0, 12.0), (4.001, 4.0)][..]] {
            let bevel = outline(points, 4.32);
            assert!(!bevel.is_empty());
            assert!(bevel.iter().all(|&(x, y)| x.is_finite() && y.is_finite()));
            let bounded = bounded_outline(points, 4.32, 24.0);
            assert!(!bounded.is_empty());
            assert!(bounded.iter().all(|&(x, y)| (0.0..=24.0).contains(&x) && (0.0..=24.0).contains(&y)));
        }
    }
}
