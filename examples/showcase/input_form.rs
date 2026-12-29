use halcyon::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
    widgets::flex::Flex,
};

/// One named section of the form. Ordinary Flex owns its direct children.
pub(super) struct InputSection {
    body:             Flex,
    pub(super) title: &'static str,
}

impl InputSection {
    pub(super) fn new(title: &'static str, body: Flex) -> Self {
        Self { body, title }
    }
}

impl WidgetDowncast for InputSection {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for InputSection {
    fn id(&self) -> WidgetInternalId {
        self.body.id()
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        self.body.layout(cx, constraints, children)
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        self.title
    }
}

/// Continues the shared pane seam through unused space in the real scroll viewport.
pub(super) struct InputViewport {
    body: Flex,
}

impl InputViewport {
    pub(super) fn new() -> Self {
        Self { body: Flex::column() }
    }
}

impl WidgetDowncast for InputViewport {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for InputViewport {
    fn id(&self) -> WidgetInternalId {
        self.body.id()
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        self.body.layout(cx, constraints, children)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        let [scroll] = *children else { return };
        let Some(scroll) = cx
            .tree
            .node(scroll)
            .and_then(|node| node.widget().as_any().downcast_ref::<halcyon::widgets::scroll_area::ScrollArea>())
        else {
            return;
        };
        let content_children = cx.tree.children(scroll.content());
        let [columns] = content_children.as_slice() else { return };
        let Some(columns) = cx.tree.get_absolute_paint_rect(*columns) else { return };
        if columns.width >= 640.0 && columns.bottom() < rect.bottom() {
            let top = columns.bottom().max(rect.y);
            let seam = RectF::new(columns.x + (columns.width - 1.0) * 0.5, top, 1.0, rect.bottom() - top);
            cx.scene.push_rect(seam, cx.theme.colors.borders.default, 1, cx.scene_key);
        }
    }

    fn hit_testable(&self) -> bool {
        false
    }
}

pub(super) enum SectionStyle {
    Band,
    Rule,
    Frame,
}

/// A real Label and its tree-owned control share one form row.
pub(super) struct InputRow {
    id:              WidgetInternalId,
    intrinsic_width: bool,
    fill_control:    bool,
}

impl InputRow {
    pub(super) fn new() -> Self {
        Self {
            id:              WidgetInternalId::new(),
            intrinsic_width: false,
            fill_control:    true,
        }
    }

    /// Keep a swatch-sized control at its ordinary natural width.
    pub(super) fn with_compact_control(mut self) -> Self {
        self.fill_control = false;
        self
    }

    /// Opt in a fixed-format control whose ordinary measurement is read-only.
    pub(super) fn with_intrinsic_width(mut self) -> Self {
        self.intrinsic_width = true;
        self
    }
}

impl WidgetDowncast for InputRow {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for InputRow {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let [caption, control] = *children else {
            panic!("a form row has a Label and a control");
        };
        let width = constraints.max_width;
        let label_width = 130.0;
        let gap = 10.0;
        // Editable text receives only its final allocation. The fixed-format
        // picker can opt into ordinary intrinsic measurement for its full value.
        let natural = if self.intrinsic_width {
            cx.layout_child_full(control, Constraints::unbounded()).size.width
        } else {
            180.0
        };
        let minimum = if natural.is_finite() { natural.max(180.0) } else { 180.0 };
        let stacked = width < label_width + gap + minimum;
        let caption_width = if stacked { width } else { label_width };
        let caption_size = cx.layout_child(caption, Constraints::new(0.0, caption_width, 16.0, f32::INFINITY));
        let control_width = if stacked { width } else { (width - label_width - gap).max(0.0) };
        let control_result =
            cx.layout_child_full(control, Constraints::new(if self.fill_control { control_width } else { 0.0 }, control_width, 0.0, f32::INFINITY));
        let control_y = if stacked { caption_size.height + 4.0 } else { 0.0 };
        let height = (control_y + control_result.size.height).max(caption_size.height);
        let caption_y = if stacked || control_result.size.height > 32.0 {
            0.0
        } else {
            (height - caption_size.height) * 0.5
        };
        cx.set_child_rect(caption, RectF::new(0.0, caption_y, caption_width, caption_size.height));
        cx.set_child_rect(control, RectF::new(if stacked { 0.0 } else { label_width + gap }, control_y, control_result.size.width, control_result.size.height));
        let size = constraints.constrain(Size::new(width, height));
        LayoutResult::new(
            size,
            Size::new(
                width.max(if stacked { 0.0 } else { label_width + gap } + control_result.content_size.width),
                height.max(control_y + control_result.content_size.height),
            ),
        )
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn hit_testable(&self) -> bool {
        false
    }
}
