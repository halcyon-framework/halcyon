//! Ordinary inline allocation for the same frame and chrome, HAL-137 §M.10.

use super::*;

impl ModalFrame {
    pub(super) fn layout_inline(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId], has_action: bool) -> LayoutResult {
        assert_eq!(children.len(), if has_action { 2 } else { 1 }, "HAL-408: complete inline frame membership");
        let body = children[0];
        let width = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            CARD_WIDTH.max(constraints.min_width)
        };
        if width <= 0.0 || constraints.max_height <= 0.0 {
            for &child in children {
                cx.layout_child(child, Constraints::tight(Size::zero()));
                cx.set_child_rect(child, RectF::zero());
            }
            let size = constraints.constrain(Size::zero());
            *self.geometry.borrow_mut() = (RectF::new(0.0, 0.0, size.width, size.height), HeadingLayout::default());
            return LayoutResult::fit(size);
        }

        let inset = DESKTOP_CHROME_INSET.min(width * 0.5);
        let inner_width = (width - 2.0 * inset).max(0.0);
        let action = has_action.then(|| cx.layout_child(children[1], Constraints::new(0.0, inner_width, 0.0, constraints.max_height)));
        let action_width = action.map_or(0.0, |size| size.width.min(inner_width));
        let gap = if has_action { 8.0_f32.min((inner_width - action_width).max(0.0)) } else { 0.0 };
        let heading = measure_heading_in_width(cx.text_engine, cx.theme, &self.title, (inner_width - action_width - gap).max(0.0), self.icon.is_some());
        let header_height = heading.height.max(action.map_or(0.0, |size| size.height)).min(constraints.max_height);
        let remaining = (constraints.max_height - header_height).max(0.0);
        let vertical = 8.0_f32.min(remaining * 0.5);
        let body_result = cx.layout_child_full(body, Constraints::new(inner_width, inner_width, 0.0, (remaining - 2.0 * vertical).max(0.0)));
        let natural = Size::new(width, header_height + 2.0 * vertical + body_result.size.height);
        let size = constraints.constrain(natural);
        let body_height = body_result.size.height.min((size.height - header_height - 2.0 * vertical).max(0.0));
        cx.set_child_rect(body, RectF::new(inset, header_height + vertical, inner_width, body_height));

        if let Some(action) = action {
            let height = action.height.min(header_height);
            cx.layout_child(children[1], Constraints::tight(Size::new(action_width, height)));
            cx.set_child_rect(children[1], RectF::new(width - inset - action_width, (header_height - height) * 0.5, action_width, height));
        }
        *self.geometry.borrow_mut() = (RectF::new(0.0, 0.0, size.width, size.height), heading);
        LayoutResult::new(size, Size::new(size.width.max(body_result.content_size.width + 2.0 * inset), size.height))
    }
}
