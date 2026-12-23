//! Constraint-owned panel layout and passive backgrounds; scrolling remains ordinary ScrollArea.

use std::any::Any;

use halcyon::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::Color,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetInvalidation},
    },
    utils::id::WidgetInternalId,
};

use crate::{
    model::{Family, Values},
    painting, recipes,
};

/// Four columns on a wide window, then two or one; all children retain their mounts.
pub(super) struct GalleryLayout {
    id: WidgetInternalId,
}

impl GalleryLayout {
    pub fn new() -> Self {
        Self { id: WidgetInternalId::new() }
    }

    pub fn columns(width: f32) -> usize {
        if width >= 1200.0 {
            4
        } else if width >= 660.0 {
            2
        } else {
            1
        }
    }
}

impl WidgetDowncast for GalleryLayout {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Widget for GalleryLayout {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let width = if constraints.max_width.is_finite() { constraints.max_width } else { 1360.0 };
        let columns = Self::columns(width);
        let margin = 20.0_f32.min(width * 0.1);
        let gap = 16.0;
        let panel_width = ((width - 2.0 * margin - gap * (columns - 1) as f32) / columns as f32).max(0.0);

        for (index, &child) in children.iter().enumerate() {
            let size = cx.layout_child(child, Constraints::tight(Size::new(panel_width, 688.0)));
            cx.set_child_rect(
                child,
                RectF::new(
                    margin + (index % columns) as f32 * (panel_width + gap),
                    78.0 + (index / columns) as f32 * (size.height + gap),
                    size.width,
                    size.height,
                ),
            );
        }

        let rows = children.len().div_ceil(columns);
        let height = 78.0 + rows as f32 * (688.0 + gap) + 4.0;
        LayoutResult::fit(constraints.constrain(Size::new(width, height)))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene.push_rect(rect, Color::from_hex(0xfafaf8), 0, None);
        painting::text(
            cx,
            RectF::new(rect.x + 22.0, rect.y + 13.0, rect.width - 44.0, 29.0),
            if rect.width < 660.0 {
                "27 desktop control languages"
            } else {
                "One toolkit. 27 desktop control languages."
            },
            23.0,
            Color::from_hex(0x26323b),
            false,
            1,
        );
        painting::text(
            cx,
            RectF::new(rect.x + 22.0, rect.y + 45.0, rect.width - 44.0, 22.0),
            if rect.width < 660.0 {
                "Independent panels · scroll to explore"
            } else {
                "Independent values · real text editing · Tab then Space / Enter · drag levels"
            },
            12.0,
            Color::from_hex(0x626e77),
            false,
            1,
        );
    }
}

/// Allocates real children and paints only the family's passive frame and truthful status.
pub(super) struct FamilyPanel {
    id:      WidgetInternalId,
    family:  Family,
    values:  Values,
    failure: Option<&'static str>,
}

impl FamilyPanel {
    pub fn new(family: Family, values: Values) -> Self {
        Self {
            id: WidgetInternalId::new(),
            family,
            values,
            failure: None,
        }
    }

    pub fn project(&mut self, values: Values, failure: Option<&'static str>, effects: &mut WidgetInvalidation) {
        if self.values != values || self.failure != failure {
            self.values = values;
            self.failure = failure;
            effects.invalidate_paint();
        }
    }

    pub fn values(&self) -> Values {
        self.values
    }
}

impl WidgetDowncast for FamilyPanel {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Widget for FamilyPanel {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        assert_eq!(children.len(), 8, "gallery panel owns action, toggle, scalar, three choices, editor and availability");

        let size = constraints.constrain(Size::new(300.0, 688.0));
        let padding = 18.0_f32.min(size.width * 0.1);
        let width = (size.width - 2.0 * padding).max(0.0);
        let choice_width = ((width - 12.0) / 3.0).max(0.0);
        let action_height = if self.family.historical() { recipes::recipe(self.family).action_height } else { 48.0 };
        let choice_height = if self.family.historical() { action_height.min(42.0) } else { 46.0 };

        for (index, &child) in children.iter().enumerate() {
            let allocation = match index {
                0 => RectF::new(padding, 94.0 + (48.0 - action_height) * 0.5, width, action_height),
                1 => RectF::new(padding, 158.0, width, 48.0),
                2 => RectF::new(padding, 221.0, width, 148.0),
                3..=5 if self.family == Family::Web => RectF::new(padding, 400.0 + (index - 3) as f32 * 38.0, width, 32.0),
                3..=5 => RectF::new(padding + (index - 3) as f32 * (choice_width + 6.0), 408.0 + (46.0 - choice_height) * 0.5, choice_width, choice_height),
                6 => RectF::new(padding, 552.0, width, 36.0),
                7 => RectF::new(padding, 610.0, width, 40.0),
                _ => unreachable!("checked complete panel membership"),
            };
            cx.layout_child(child, Constraints::tight(Size::new(allocation.width, allocation.height)));
            cx.set_child_rect(child, allocation);
        }

        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        painting::panel(cx, rect, self.family, self.values(), self.failure);
    }
}
