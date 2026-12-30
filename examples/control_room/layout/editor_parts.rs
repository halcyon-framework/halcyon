//! A bounded example row keeps passive suffixes beside real retained editors.

use super::*;

pub(super) struct EditorParts {
    id:     WidgetInternalId,
    widths: Vec<Option<f32>>,
    size:   Size,
}

impl EditorParts {
    pub fn new(widths: &[Option<f32>]) -> Self {
        Self {
            id:     WidgetInternalId::new(),
            widths: widths.to_vec(),
            size:   Size::zero(),
        }
    }
}

impl WidgetDowncast for EditorParts {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for EditorParts {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        assert_eq!(children.len(), self.widths.len() + 1);
        self.size = Size::new(constraints.max_width, constraints.max_height);
        if self.size.width <= 0.0 || self.size.height <= 0.0 {
            self.size = Size::zero();
            for &child in children {
                cx.layout_child(child, Constraints::tight(Size::zero()));
                cx.set_child_rect(child, RectF::new(0.0, 0.0, 0.0, 0.0));
            }
            return LayoutResult::fit(self.size);
        }

        let suffix = *children.last().unwrap();
        let natural = cx.layout_child(suffix, Constraints::new(0.0, f32::INFINITY, 0.0, self.size.height));
        let suffix_width = natural.width.min(self.size.width);
        let gaps = 8.0 * self.widths.len() as f32;
        let available = (self.size.width - suffix_width - gaps).max(0.0);
        let fixed: f32 = self.widths.iter().flatten().sum();
        let factor = if fixed > 0.0 { (available / fixed).min(1.0) } else { 1.0 };
        let flexible = self.widths.iter().filter(|width| width.is_none()).count().max(1) as f32;
        let extra = (available - fixed * factor).max(0.0) / flexible;
        let mut x = 0.0;
        for (&child, width) in children.iter().zip(&self.widths) {
            let width = width.map_or(extra, |width| width * factor);
            cx.layout_child(child, Constraints::tight(Size::new(width, self.size.height)));
            cx.set_child_rect(child, RectF::new(x, 0.0, width, self.size.height));
            x += width + 8.0;
        }
        cx.layout_child(suffix, Constraints::tight(Size::new(suffix_width, self.size.height)));
        cx.set_child_rect(suffix, RectF::new((self.size.width - suffix_width).max(0.0), 0.0, suffix_width, self.size.height));
        LayoutResult::fit(self.size)
    }

    fn clip_bounds(&self) -> Option<RectF> {
        Some(RectF::new(0.0, 0.0, self.size.width, self.size.height))
    }
}
