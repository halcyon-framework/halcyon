//! HAL-048 scoped foreground presentation of a complete, non-editing text run.

use super::{GlyphRun, TextEngine, glyph_source_ranges};
use crate::core::math::{Point, RectF};
use crate::core::paint::Color;
use crate::platform::font_manager::{CatalogFace, FontFaceCatalog};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Weak;
use ttf_parser::{Face, GlyphId, OutlineBuilder};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SourceInkError {
    #[error("the text engine does not support source ink")]
    UnsupportedEngine,
    #[error("the supplied run cannot be reproduced with its admitted face and metrics")]
    UnqualifiedRun,
    #[error("the range must be nonempty and inside the run at UTF-8 boundaries")]
    InvalidRange,
    #[error("the range splits an extended grapheme or a shaped source cluster")]
    SplitCluster,
    #[error("the run contains a missing glyph")]
    MissingGlyph,
    #[error("the selected glyph ink has no supported outline")]
    UnsupportedInk,
    #[error("the range has no visible ink")]
    NoInk,
    #[error("the ink geometry is not finite")]
    InvalidGeometry,
    #[error("the ink color must have finite RGBA components in 0..=1")]
    InvalidColor,
    #[error("the ink scale must be finite and in 1..=1.10")]
    InvalidScale,
    #[error("the effect does not belong to this run and current font catalog")]
    StaleGeometry,
    #[error("source ink effects must have disjoint ranges")]
    OverlappingRanges,
}

/// Local glyph outline boxes in visual order, qualified for one supplied run.
///
/// Use these unscaled boxes for hit-testing, relative to the text's top-left
/// origin. Reacquire them after reshaping or replacing the font catalog.
pub struct SourceInkGeometry<'run> {
    run: &'run GlyphRun,
    catalog: Weak<HashMap<u64, CatalogFace>>,
    range: Range<usize>,
    boxes: Vec<RectF>,
}

impl std::fmt::Debug for SourceInkGeometry<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SourceInkGeometry")
            .field("range", &self.range)
            .field("boxes", &self.boxes)
            .finish_non_exhaustive()
    }
}

impl<'run> SourceInkGeometry<'run> {
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    pub fn ink_boxes(&self) -> &[RectF] {
        &self.boxes
    }

    pub(crate) fn qualify(
        engine: &mut dyn TextEngine,
        run: &'run GlyphRun,
        range: Range<usize>,
        scale: f32,
    ) -> Result<Self, SourceInkError> {
        let catalog = engine
            .font_face_catalog()
            .ok_or(SourceInkError::UnsupportedEngine)?;
        let binding = run.binding.as_ref().ok_or(SourceInkError::UnqualifiedRun)?;
        let metrics = engine
            .metrics_bound_text(run.font_size, binding)
            .map_err(|_| SourceInkError::UnqualifiedRun)?;
        if (metrics.ascent, metrics.descent, metrics.line_height)
            != (run.ascent, run.descent, run.height)
        {
            return Err(SourceInkError::UnqualifiedRun);
        }
        let qualified = QualifiedRun::new(run, &catalog, scale)?;
        qualified.check_range(&range)?;
        let mut boxes = Vec::new();
        for (index, source) in qualified.sources.iter().enumerate() {
            if range.contains(&source.start)
                && let Some(ink) = qualified.glyph_ink(index, false)?
            {
                boxes.push(ink.bounds);
            }
        }
        if boxes.is_empty() {
            return Err(SourceInkError::NoInk);
        }
        Ok(Self {
            run,
            catalog: catalog.weak_faces(),
            range,
            boxes,
        })
    }
}

/// A foreground effect borrowed from a checked geometry on the same run.
#[derive(Debug)]
pub struct SourceInkEffect<'run> {
    geometry: &'run SourceInkGeometry<'run>,
    color: Color,
    scale: f32,
}

impl<'run> SourceInkEffect<'run> {
    pub fn try_new(
        geometry: &'run SourceInkGeometry<'run>,
        color: Color,
        scale: f32,
    ) -> Result<Self, SourceInkError> {
        if ![color.r, color.g, color.b, color.a]
            .into_iter()
            .all(|value| (0.0..=1.0).contains(&value))
        {
            return Err(SourceInkError::InvalidColor);
        }
        if !(1.0..=1.10).contains(&scale) {
            return Err(SourceInkError::InvalidScale);
        }
        Ok(Self {
            geometry,
            color,
            scale,
        })
    }
}

/// Only logical values cross Scene. The source identity prevents reusing the
/// paint binding with text or a size other than the qualified input.
#[derive(Debug, PartialEq, Eq, Hash)]
pub(crate) struct SourceInkPaint {
    source: [u8; 32],
    font_size: u32,
    effects: Vec<LogicalEffect>,
}

#[derive(Debug, PartialEq, Eq, Hash)]
struct LogicalEffect {
    range: Range<usize>,
    rgba: [u32; 4],
    scale: u32,
}

impl SourceInkPaint {
    pub(super) fn new(
        run: &GlyphRun,
        catalog: &FontFaceCatalog,
        effects: &[SourceInkEffect<'_>],
    ) -> Result<Self, SourceInkError> {
        let catalog = catalog.weak_faces();
        let mut values = Vec::with_capacity(effects.len());
        for effect in effects {
            let geometry = effect.geometry;
            if !std::ptr::eq(run, geometry.run) || !catalog.ptr_eq(&geometry.catalog) {
                return Err(SourceInkError::StaleGeometry);
            }
            let Color { r, g, b, a } = effect.color;
            values.push(LogicalEffect {
                range: geometry.range.clone(),
                rgba: [r, g, b, a].map(f32::to_bits),
                scale: effect.scale.to_bits(),
            });
        }
        values.sort_unstable_by_key(|effect| effect.range.start);
        if values
            .windows(2)
            .any(|pair| pair[0].range.end > pair[1].range.start)
        {
            return Err(SourceInkError::OverlappingRanges);
        }
        Ok(Self {
            source: Sha256::digest(run.text.as_bytes()).into(),
            font_size: run.font_size.to_bits(),
            effects: values,
        })
    }

    /// Reproduce attribution from current whole-run shaping during Compile.
    pub(crate) fn realize(
        &self,
        run: &GlyphRun,
        catalog: &FontFaceCatalog,
        scale: f32,
    ) -> Result<Vec<Option<GlyphInk>>, SourceInkError> {
        let source: [u8; 32] = Sha256::digest(run.text.as_bytes()).into();
        if self.source != source || self.font_size != run.font_size.to_bits() {
            return Err(SourceInkError::StaleGeometry);
        }
        let qualified = QualifiedRun::new(run, catalog, scale)?;
        let mut centroids = vec![InkCentroid::default(); self.effects.len()];
        for effect in &self.effects {
            qualified.check_range(&effect.range)?;
        }
        let mut selected = vec![None; run.glyphs.len()];
        for (glyph, source) in qualified.sources.iter().enumerate() {
            let index = self
                .effects
                .partition_point(|effect| effect.range.end <= source.start);
            if let Some(effect) = self.effects.get(index)
                && effect.range.contains(&source.start)
                && let Some(ink) =
                    qualified.glyph_ink(glyph, f32::from_bits(effect.scale) != 1.0)?
            {
                centroids[index].include(ink);
                selected[glyph] = Some(index);
            }
        }
        let paints = self
            .effects
            .iter()
            .zip(centroids)
            .map(|(effect, centroid)| {
                let [r, g, b, a] = effect.rgba.map(f32::from_bits);
                let scale = f32::from_bits(effect.scale);
                Ok(GlyphInk {
                    color: Color { r, g, b, a },
                    center: centroid.center(scale)?,
                    scale,
                })
            })
            .collect::<Result<Vec<_>, SourceInkError>>()?;
        Ok(selected
            .into_iter()
            .map(|index| index.map(|i| paints[i]))
            .collect())
    }
}

/// Prepared foreground projection for a glyph in this Compile only.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GlyphInk {
    pub color: Color,
    center: Point,
    scale: f32,
}

impl GlyphInk {
    /// Reuse the native 2x coverage raster. Scaling the display quad keeps one
    /// atlas key at every sample and leaves unselected quads unchanged.
    pub(crate) fn project(self, rect: RectF, origin: Point) -> Option<RectF> {
        if self.scale == 1.0 {
            return Some(rect);
        }
        let x = origin.x + self.center.x;
        let y = origin.y + self.center.y;
        let rect = RectF::new(
            x + (rect.x - x) * self.scale,
            y + (rect.y - y) * self.scale,
            rect.width * self.scale,
            rect.height * self.scale,
        );
        [rect.x, rect.y, rect.x + rect.width, rect.y + rect.height]
            .into_iter()
            .all(f32::is_finite)
            .then_some(rect)
    }
}

struct QualifiedRun<'run> {
    run: &'run GlyphRun,
    face: Face<'run>,
    sources: Vec<Range<usize>>,
    cluster_starts: Vec<usize>,
    grapheme_starts: Vec<usize>,
}

impl<'run> QualifiedRun<'run> {
    fn new(
        run: &'run GlyphRun,
        catalog: &FontFaceCatalog,
        scale: f32,
    ) -> Result<Self, SourceInkError> {
        let binding = run.binding.as_ref().ok_or(SourceInkError::UnqualifiedRun)?;
        let admitted = catalog
            .get(binding.face().font_id())
            .filter(|face| &face.binding == binding.face() && binding.source_ink().is_none())
            .ok_or(SourceInkError::UnqualifiedRun)?;
        let sources = glyph_source_ranges(run, Some(&admitted.shaper), scale)
            .ok_or(SourceInkError::UnqualifiedRun)?;
        if run.glyphs.iter().any(|glyph| glyph.id == 0) {
            return Err(SourceInkError::MissingGlyph);
        }
        let face =
            Face::parse(binding.face().data(), 0).map_err(|_| SourceInkError::UnqualifiedRun)?;
        let mut cluster_starts: Vec<_> = run
            .clusters
            .iter()
            .map(|cluster| cluster.source.start)
            .collect();
        cluster_starts.sort_unstable();
        cluster_starts.push(run.text.len());
        let mut grapheme_starts: Vec<_> = run.text.grapheme_indices(true).map(|(i, _)| i).collect();
        grapheme_starts.push(run.text.len());
        Ok(Self {
            run,
            face,
            sources,
            cluster_starts,
            grapheme_starts,
        })
    }

    fn check_range(&self, range: &Range<usize>) -> Result<(), SourceInkError> {
        if range.is_empty() || self.run.text.get(range.clone()).is_none() {
            return Err(SourceInkError::InvalidRange);
        }
        if [range.start, range.end].into_iter().any(|boundary| {
            self.cluster_starts.binary_search(&boundary).is_err()
                || self.grapheme_starts.binary_search(&boundary).is_err()
        }) {
            return Err(SourceInkError::SplitCluster);
        }
        Ok(())
    }

    fn glyph_ink(
        &self,
        index: usize,
        with_centroid: bool,
    ) -> Result<Option<OutlineInk>, SourceInkError> {
        let glyph = &self.run.glyphs[index];
        let id = GlyphId(u16::try_from(glyph.id).map_err(|_| SourceInkError::UnqualifiedRun)?);
        if self.face.is_color_glyph(id)
            || self.face.glyph_svg_image(id).is_some()
            || self.face.glyph_raster_image(id, u16::MAX).is_some()
        {
            return Err(SourceInkError::UnsupportedInk);
        }
        let mut moments = OutlineMoments::default();
        let bounds = if with_centroid {
            self.face.outline_glyph(id, &mut moments)
        } else {
            self.face.glyph_bounding_box(id)
        };
        let Some(bounds) = bounds else {
            let text = &self.run.text[self.sources[index].clone()];
            return if self.face.glyph_index(' ') == Some(id)
                || text.chars().all(char::is_whitespace)
            {
                Ok(None)
            } else {
                Err(SourceInkError::UnsupportedInk)
            };
        };
        let unit = self.run.font_size / f32::from(self.face.units_per_em());
        let gx = glyph.x;
        let gy = self.run.ascent + glyph.y;
        let rect = RectF::new(
            gx + f32::from(bounds.x_min) * unit,
            gy - f32::from(bounds.y_max) * unit,
            (f32::from(bounds.x_max) - f32::from(bounds.x_min)) * unit,
            (f32::from(bounds.y_max) - f32::from(bounds.y_min)) * unit,
        );
        if ![rect.x, rect.y, rect.x + rect.width, rect.y + rect.height]
            .into_iter()
            .all(f32::is_finite)
            || rect.width <= 0.0
            || rect.height <= 0.0
        {
            return Err(SourceInkError::InvalidGeometry);
        }
        let mut center = [0.0; 2];
        let area = moments.area_twice.abs();
        if with_centroid {
            if area == 0.0 {
                return Err(SourceInkError::UnsupportedInk);
            }
            let unit = f64::from(unit);
            center = [
                f64::from(gx) + unit * moments.first[0] / moments.area_twice,
                f64::from(gy) - unit * moments.first[1] / moments.area_twice,
            ];
        }
        Ok(Some(OutlineInk {
            bounds: rect,
            area,
            center,
        }))
    }
}

struct OutlineInk {
    bounds: RectF,
    area: f64,
    center: [f64; 2],
}

#[derive(Default, Clone)]
struct InkCentroid {
    has_ink: bool,
    area: f64,
    first: [f64; 2],
}

impl InkCentroid {
    fn include(&mut self, ink: OutlineInk) {
        self.has_ink = true;
        self.area += ink.area;
        self.first[0] += ink.center[0] * ink.area;
        self.first[1] += ink.center[1] * ink.area;
    }

    fn center(self, scale: f32) -> Result<Point, SourceInkError> {
        if !self.has_ink {
            return Err(SourceInkError::NoInk);
        }
        if scale == 1.0 {
            return Ok(Point::new(0.0, 0.0));
        }
        let center = Point::new(
            (self.first[0] / self.area) as f32,
            (self.first[1] / self.area) as f32,
        );
        if !center.x.is_finite() || !center.y.is_finite() {
            return Err(SourceInkError::InvalidGeometry);
        }
        Ok(center)
    }
}

#[derive(Default)]
struct OutlineMoments {
    start: [f64; 2],
    pen: [f64; 2],
    area_twice: f64,
    first: [f64; 2],
}

impl OutlineMoments {
    fn cubic(&mut self, b: [f64; 2], c: [f64; 2], d: [f64; 2]) {
        let a = self.pen;
        // Green's theorem. Five-point Gauss-Legendre quadrature integrates
        // x*dy-y*dx, x²*dy and -y²*dx exactly for cubic Bézier segments.
        const SAMPLES: [(f64, f64); 5] = [
            (0.046_910_077_030_668, 0.118_463_442_528_095),
            (0.230_765_344_947_158, 0.239_314_335_249_683),
            (0.5, 0.284_444_444_444_444),
            (0.769_234_655_052_842, 0.239_314_335_249_683),
            (0.953_089_922_969_332, 0.118_463_442_528_095),
        ];
        for (t, weight) in SAMPLES {
            let u = 1.0 - t;
            let point = |i| {
                u * u * u * a[i]
                    + 3.0 * u * u * t * b[i]
                    + 3.0 * u * t * t * c[i]
                    + t * t * t * d[i]
            };
            let derivative = |i| {
                3.0 * u * u * (b[i] - a[i])
                    + 6.0 * u * t * (c[i] - b[i])
                    + 3.0 * t * t * (d[i] - c[i])
            };
            let (x, y, dx, dy) = (point(0), point(1), derivative(0), derivative(1));
            self.area_twice += weight * (x * dy - y * dx);
            self.first[0] += weight * x * x * dy;
            self.first[1] -= weight * y * y * dx;
        }
        self.pen = d;
    }
}

impl OutlineBuilder for OutlineMoments {
    fn move_to(&mut self, x: f32, y: f32) {
        self.start = [f64::from(x), f64::from(y)];
        self.pen = self.start;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let [x, y] = [f64::from(x), f64::from(y)];
        let [a, b] = self.pen;
        self.cubic(
            [a + (x - a) / 3.0, b + (y - b) / 3.0],
            [x + (a - x) / 3.0, y + (b - y) / 3.0],
            [x, y],
        );
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let [x1, y1, x, y] = [x1, y1, x, y].map(f64::from);
        let [a, b] = self.pen;
        self.cubic(
            [a + 2.0 * (x1 - a) / 3.0, b + 2.0 * (y1 - b) / 3.0],
            [x + 2.0 * (x1 - x) / 3.0, y + 2.0 * (y1 - y) / 3.0],
            [x, y],
        );
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.cubic(
            [f64::from(x1), f64::from(y1)],
            [f64::from(x2), f64::from(y2)],
            [f64::from(x), f64::from(y)],
        );
    }

    fn close(&mut self) {
        if self.pen != self.start {
            self.line_to(self.start[0] as f32, self.start[1] as f32);
        }
    }
}
