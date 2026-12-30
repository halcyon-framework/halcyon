//! Opt-in form columns: measured captions and one editor transform per group.

use super::*;
use std::{cell::Cell, rc::Rc};

pub(super) struct CaptionSeed {
    pub labels: Vec<halcyon::widgets::label::Label>,
    pub width:  Rc<Cell<f32>>,
}

pub(super) struct CaptionGroup {
    pub columns: Vec<(RectF, f32)>,
    pub shared:  Option<Rc<Cell<f32>>>,
    pub width:   f32,
}

impl CaptionGroup {
    fn column(&self, cell: &Placement) -> Option<(RectF, f32, bool)> {
        self.columns.iter().find_map(|&(bounds, split)| {
            let r = cell.rect;
            if r.y < bounds.y - 0.01 || r.bottom() > bounds.bottom() + 0.01 || r.x < bounds.x - 0.01 || r.right() > bounds.right() + 0.01 {
                return None;
            }

            let caption = matches!(cell.fit, Fit::Caption) && r.x < split && r.right() <= split + 0.01;
            (caption || r.x >= split - 0.01).then_some((bounds, split, caption))
        })
    }

    pub fn contains(&self, cell: &Placement) -> bool {
        self.column(cell).is_some()
    }

    pub fn measure(&mut self, cx: &mut LayoutContext, children: &[NodeId], cells: &[Placement]) {
        if let Some(width) = &self.shared {
            self.width = width.get();
            return;
        }

        self.width = 0.0;
        for (&child, cell) in children.iter().zip(cells) {
            if self.column(cell).is_some_and(|(_, _, caption)| caption) {
                let size = cx.layout_child(child, Constraints::new(0.0, f32::INFINITY, 0.0, cell.rect.height));
                self.width = self.width.max(size.width);
            }
        }
    }

    pub fn fixed_spans(&self, extent: f32, output: &mut Vec<(f32, f32)>) {
        let mut columns: Vec<_> = self.columns.iter().map(|(bounds, _)| (bounds.x, bounds.right())).collect();
        columns.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut end = 0.0_f32;
        for (left, right) in columns {
            if left > end {
                output.push((end, left));
            }
            end = end.max(right);
        }
        if end < extent {
            output.push((end, extent));
        }
    }

    pub fn resolve(&self, cell: &Placement, axis: &AxisSpace) -> Option<(f32, f32)> {
        let (bounds, split, caption) = self.column(cell)?;
        let left = axis.position(bounds.x);
        let right = axis.position(bounds.right());
        if caption {
            return Some((left, self.width.min((right - left).max(0.0))));
        }
        let editor = (left + self.width + 10.0).min(right);
        let scale = (right - editor).max(0.0) / (bounds.right() - split).max(1.0);
        let x = editor + (cell.rect.x - split) * scale;
        Some((x, cell.rect.width * scale))
    }
}
