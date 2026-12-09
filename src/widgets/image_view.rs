//! Ordinary still-image presentation using existing renderer admission (HAL-416).
use crate::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::{Color, LAYER_CONTENT},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    renderer::image_binding::ImageBinding,
    utils::id::WidgetInternalId,
};

/// A checked intrinsic size and evidence for one exact renderer registration.
/// This value owns no pixels or GPU lifetime; revocation remains independent.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageContent {
    binding:      ImageBinding,
    logical_size: Size,
}
impl ImageContent {
    pub fn new(binding: ImageBinding, logical_size: Size) -> Result<Self, InvalidImageSize> {
        if ![logical_size.width, logical_size.height].into_iter().all(|v| v.is_finite() && v > 0.0) {
            return Err(InvalidImageSize);
        }
        Ok(Self { binding, logical_size })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidImageSize;
impl std::fmt::Display for InvalidImageSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("image logical dimensions must be positive and finite")
    }
}
impl std::error::Error for InvalidImageSize {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageFit {
    #[default]
    Contain,
    Cover,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageAlign {
    Start,
    #[default]
    Center,
    End,
}
impl ImageAlign {
    fn fraction(self) -> f64 {
        match self {
            Self::Start => 0.0,
            Self::Center => 0.5,
            Self::End => 1.0,
        }
    }
}

/// Noninteractive retained image content. Parent composition owns its allocation
/// and any meaningful caption or action. Fit/alignment are construction choices;
/// project content through `WidgetTree::set_image_view_content` after mounting.
pub struct ImageView {
    id:         WidgetInternalId,
    content:    Option<ImageContent>,
    fit:        ImageFit,
    horizontal: ImageAlign,
    vertical:   ImageAlign,
}
impl Default for ImageView {
    fn default() -> Self {
        Self::new()
    }
}
impl ImageView {
    pub fn new() -> Self {
        Self {
            id:         WidgetInternalId::new(),
            content:    None,
            fit:        ImageFit::Contain,
            horizontal: ImageAlign::Center,
            vertical:   ImageAlign::Center,
        }
    }
    pub fn with_content(mut self, content: ImageContent) -> Self {
        self.content = Some(content);
        self
    }
    pub fn with_fit(mut self, fit: ImageFit) -> Self {
        self.fit = fit;
        self
    }
    pub fn with_alignment(mut self, horizontal: ImageAlign, vertical: ImageAlign) -> Self {
        self.horizontal = horizontal;
        self.vertical = vertical;
        self
    }

    pub(crate) fn project_content(&mut self, content: Option<ImageContent>) -> ContentChange {
        if self.content == content {
            return ContentChange::Unchanged;
        }
        let changed_size = self.content.as_ref().map(|c| c.logical_size) != content.as_ref().map(|c| c.logical_size);
        self.content = content;
        if changed_size { ContentChange::Layout } else { ContentChange::Paint }
    }
}
pub(crate) enum ContentChange {
    Unchanged,
    Paint,
    Layout,
}

fn preferred_size(intrinsic: Option<Size>, constraints: Constraints) -> Size {
    let Some(size) = intrinsic else {
        return constraints.constrain(Size::zero());
    };
    // INV-416-SIZE: f64 ratios cover the entire positive finite f32 domain.
    // Representability bounds are not an extra parent constraint or density.
    let (w, h) = (f64::from(size.width), f64::from(size.height));
    let lower = (f64::from(constraints.min_width) / w).max(f64::from(constraints.min_height) / h);
    let upper = (f64::from(constraints.max_width) / w)
        .min(f64::from(constraints.max_height) / h)
        .min(f64::from(f32::MAX) / w)
        .min(f64::from(f32::MAX) / h);
    let scale = 1.0_f64.max(lower).min(upper);
    constraints.constrain(Size::new((w * scale).min(f64::from(f32::MAX)) as f32, (h * scale).min(f64::from(f32::MAX)) as f32))
}

fn contain_origin(origin: f32, extent: f32, start: f32, end: f32) -> f32 {
    if origin + extent > end {
        // Preserve the quantized extent. Round its latest fitting origin inward
        // rather than discarding an ordinary image after far-edge rounding.
        let latest = f64::from(end) - f64::from(extent);
        let packed = latest as f32;
        let inward = if f64::from(packed) > latest { packed.next_down() } else { packed };
        inward.max(start)
    } else {
        origin
    }
}

fn projection(size: Size, rect: RectF, fit: ImageFit, horizontal: ImageAlign, vertical: ImageAlign) -> Option<(RectF, RectF)> {
    if ![rect.x, rect.y, rect.width, rect.height].into_iter().all(f32::is_finite) || rect.width <= 0.0 || rect.height <= 0.0 {
        return None;
    }
    let (w, h, rw, rh) = (f64::from(size.width), f64::from(size.height), f64::from(rect.width), f64::from(rect.height));
    let (target, uv) = match fit {
        ImageFit::Contain => {
            let scale = (rw / w).min(rh / h);
            let (width, height) = (w * scale, h * scale);
            (
                RectF::new(
                    contain_origin((f64::from(rect.x) + (rw - width) * horizontal.fraction()) as f32, width as f32, rect.x, rect.right()),
                    contain_origin((f64::from(rect.y) + (rh - height) * vertical.fraction()) as f32, height as f32, rect.y, rect.bottom()),
                    width as f32,
                    height as f32,
                ),
                RectF::new(0.0, 0.0, 1.0, 1.0),
            )
        }
        ImageFit::Cover => {
            let scale = (rw / w).max(rh / h);
            let (u, v) = ((rw / (w * scale)).min(1.0), (rh / (h * scale)).min(1.0));
            (rect, RectF::new(((1.0 - u) * horizontal.fraction()) as f32, ((1.0 - v) * vertical.fraction()) as f32, u as f32, v as f32))
        }
    };
    // INV-416-FIT: normalized UVs and the allocated rectangle are the complete
    // domain. Skip an unrepresentable result; never stretch or invent a pixel.
    if [
        target.x,
        target.y,
        target.width,
        target.height,
        target.right(),
        target.bottom(),
        uv.x,
        uv.y,
        uv.width,
        uv.height,
    ]
    .into_iter()
    .all(f32::is_finite)
        && target.width > 0.0
        && target.height > 0.0
        && target.right() > target.x
        && target.bottom() > target.y
        && target.x >= rect.x
        && target.y >= rect.y
        && target.right() <= rect.right()
        && target.bottom() <= rect.bottom()
        && uv.x >= 0.0
        && uv.y >= 0.0
        && uv.width > 0.0
        && uv.height > 0.0
        && uv.right() <= 1.0
        && uv.bottom() <= 1.0
        && uv.right() > uv.x
        && uv.bottom() > uv.y
    {
        Some((target, uv))
    } else {
        None
    }
}
impl WidgetDowncast for ImageView {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
impl Widget for ImageView {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn debug_type_name(&self) -> &'static str {
        "ImageView"
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(preferred_size(self.content.as_ref().map(|c| c.logical_size), constraints))
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        let Some(content) = &self.content else { return };
        if content.binding.availability().is_err() {
            return;
        }
        if let Some((target, uv)) = projection(content.logical_size, rect, self.fit, self.horizontal, self.vertical) {
            cx.scene.push_admitted_image(target, &content.binding, uv, Color::WHITE, LAYER_CONTENT, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_view_uniform_preference_obeys_parent_and_extreme_bounds() {
        let image = Some(Size::new(200.0, 100.0));
        assert_eq!(preferred_size(image, Constraints::unbounded()), Size::new(200.0, 100.0));
        assert_eq!(preferred_size(image, Constraints::loose(Size::new(80.0, 80.0))), Size::new(80.0, 40.0));
        assert_eq!(preferred_size(image, Constraints::new(300.0, 500.0, 0.0, 500.0)), Size::new(300.0, 150.0));
        assert_eq!(preferred_size(image, Constraints::tight(Size::new(80.0, 80.0))), Size::new(80.0, 80.0));
        assert_eq!(preferred_size(None, Constraints::unbounded()), Size::zero());
        assert_eq!(preferred_size(None, Constraints::tight(Size::new(31.0, 17.0))), Size::new(31.0, 17.0));
        for size in [Size::new(f32::MAX, f32::from_bits(1)), Size::new(f32::from_bits(1), f32::MAX)] {
            for bounds in [
                Constraints::unbounded(),
                Constraints::tight(Size::new(123.0, 97.0)),
                Constraints::new(f32::MAX, f32::INFINITY, f32::MAX, f32::INFINITY),
            ] {
                let result = preferred_size(Some(size), bounds);
                assert!(result.width.is_finite() && result.height.is_finite());
                assert!(bounds.satisfies(result));
            }
        }
    }

    #[test]
    fn image_view_contain_and_cover_preserve_both_alignment_axes_and_local_origin() {
        let rect = RectF::new(11.0, 17.0, 100.0, 100.0);
        for (align, offset) in [(ImageAlign::Start, 0.0), (ImageAlign::Center, 25.0), (ImageAlign::End, 50.0)] {
            let (wide, full) = projection(Size::new(200.0, 100.0), rect, ImageFit::Contain, align, align).unwrap();
            assert_eq!(wide, RectF::new(11.0, 17.0 + offset, 100.0, 50.0));
            assert_eq!(full, RectF::new(0.0, 0.0, 1.0, 1.0));
            let (tall, _) = projection(Size::new(100.0, 200.0), rect, ImageFit::Contain, align, align).unwrap();
            assert_eq!(tall, RectF::new(11.0 + offset, 17.0, 50.0, 100.0));
            let (target, crop) = projection(Size::new(200.0, 100.0), rect, ImageFit::Cover, align, align).unwrap();
            assert_eq!(target, rect);
            assert_eq!(crop, RectF::new(offset / 100.0, 0.0, 0.5, 1.0));
            let (_, crop) = projection(Size::new(100.0, 200.0), rect, ImageFit::Cover, align, align).unwrap();
            assert_eq!(crop, RectF::new(0.0, offset / 100.0, 1.0, 0.5));
        }
        for rect in [
            RectF::new(0.0, 0.0, 0.0, 100.0),
            RectF::new(f32::NAN, 0.0, 100.0, 100.0),
            RectF::new(f32::MAX, 0.0, f32::MAX, 10.0),
        ] {
            assert!(projection(Size::new(2.0, 1.0), rect, ImageFit::Cover, ImageAlign::Center, ImageAlign::Center).is_none());
        }
        assert!(!ImageView::new().hit_testable() && !ImageView::new().focusable());
    }

    #[test]
    fn image_view_contain_end_keeps_fractional_geometry_visible() {
        let rect = RectF::new(0.0, 0.0, 1.6, 2.0);
        let (target, uv) = projection(Size::new(3.0, 5.0), rect, ImageFit::Contain, ImageAlign::End, ImageAlign::Center)
            .expect("ordinary fractional Contain/End must remain visible");
        assert_eq!(target.width, 1.2);
        assert_eq!(target.height, 2.0);
        assert!(target.x >= rect.x && target.y >= rect.y);
        assert_eq!(target.right(), rect.right());
        assert_eq!(target.bottom(), rect.bottom());
        assert_eq!(uv, RectF::new(0.0, 0.0, 1.0, 1.0));

        // The same correction applies vertically, without changing either extent.
        let rect = RectF::new(0.0, 0.0, 2.0, 1.6);
        let (target, uv) = projection(Size::new(5.0, 3.0), rect, ImageFit::Contain, ImageAlign::Center, ImageAlign::End).unwrap();
        assert_eq!(target.width, 2.0);
        assert_eq!(target.height, 1.2);
        assert!(target.x >= rect.x && target.y >= rect.y);
        assert_eq!(target.right(), rect.right());
        assert_eq!(target.bottom(), rect.bottom());
        assert_eq!(uv, RectF::new(0.0, 0.0, 1.0, 1.0));

        // Here end minus the quantized extent itself rounds upward to f32.
        let rect = RectF::new(0.0, 0.0, 1.6, 2.0);
        let (target, uv) = projection(Size::new(1.0, 10.0), rect, ImageFit::Contain, ImageAlign::End, ImageAlign::Center).unwrap();
        assert_eq!(target.width, 0.2);
        assert_eq!(target.height, 2.0);
        assert!(target.x >= rect.x && target.y >= rect.y);
        assert!(f64::from(target.x) <= f64::from(rect.right()) - f64::from(target.width));
        assert!(target.right() <= rect.right() && target.bottom() <= rect.bottom());
        assert_eq!(uv, RectF::new(0.0, 0.0, 1.0, 1.0));
    }
}
