//! HAL405 ordinary retained toolbar composition. Controls retain their own owners.
use super::{flex::Flex, scroll_area::ScrollArea};
use crate::core::deferred_wiring::{Deferred, DeferredWiring};
use crate::core::layout::{
    Axis, Borders, Constraints, EdgeInsets, LayoutResult, Margins, shrink_constraints,
};
use crate::core::math::{RectF, Size, snap_to_physical};
use crate::core::paint::Color;
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, WidgetTree};
use crate::utils::id::WidgetInternalId;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolbarOverflow {
    #[default]
    Scroll,
    Wrap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarEdge {
    Top,
    Right,
    Bottom,
    Left,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ToolbarAppearance {
    #[default]
    Default,
    Transparent,
    Solid(Color),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolbarGroupBoundary {
    #[default]
    None,
    Gap,
    Divider,
}

/// Concrete ordinary nodes, never borrowed peers or an independently owned widget list.
#[derive(Clone, Copy, Debug)]
pub struct MountedToolbar {
    pub toolbar: NodeId,
    pub scroll: NodeId,
    pub content: NodeId,
}

pub struct Toolbar {
    id: WidgetInternalId,
    scroll: Deferred<NodeId>,
    sealed: bool,
    axis: Axis,
    overflow: ToolbarOverflow,
    padding: Option<EdgeInsets>,
    group_spacing: Option<f32>,
    appearance: ToolbarAppearance,
    edge: Option<Option<ToolbarEdge>>,
}

impl Default for Toolbar {
    fn default() -> Self {
        Self::new()
    }
}

impl Toolbar {
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            scroll: Deferred::new(),
            sealed: false,
            axis: Axis::Horizontal,
            overflow: ToolbarOverflow::Scroll,
            padding: None,
            group_spacing: None,
            appearance: ToolbarAppearance::Default,
            edge: None,
        }
    }
    pub fn with_axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }
    pub fn with_overflow(mut self, policy: ToolbarOverflow) -> Self {
        self.overflow = policy;
        self
    }
    pub fn with_padding(mut self, padding: EdgeInsets) -> Self {
        self.padding = Some(padding);
        self
    }
    pub fn with_group_spacing(mut self, spacing: f32) -> Self {
        assert!(spacing.is_finite() && spacing >= 0.0);
        self.group_spacing = Some(spacing);
        self
    }
    pub fn with_appearance(mut self, appearance: ToolbarAppearance) -> Self {
        self.appearance = appearance;
        self
    }
    pub fn with_attached_edge(mut self, edge: Option<ToolbarEdge>) -> Self {
        self.edge = Some(edge);
        self
    }

    /// Mount once during ordinary construction. Add controls/groups to `content`.
    pub fn mount(self, tree: &mut WidgetTree, parent: NodeId) -> MountedToolbar {
        let axis = self.axis;
        let wrap = self.overflow == ToolbarOverflow::Wrap;
        let spacing = self.group_spacing;
        let toolbar = tree.add_child(parent, Box::new(self), None, 0);
        let scroll = tree.add_child(
            toolbar,
            Box::new(ScrollArea::new_unwired().with_toolbar_sizing(axis)),
            None,
            0,
        );
        let content = tree.add_child(
            scroll,
            Box::new(ToolbarStrip {
                flex: Flex::toolbar(axis, wrap, 0.0),
                spacing,
            }),
            None,
            0,
        );
        tree.node_mut(scroll)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(content);
        tree.node_mut(toolbar)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<Toolbar>()
            .unwrap()
            .scroll
            .set(scroll);
        MountedToolbar {
            toolbar,
            scroll,
            content,
        }
    }
}

impl DeferredWiring for Toolbar {
    fn is_fully_wired(&self) -> bool {
        self.scroll.is_set()
    }
    fn seal(&mut self) {
        self.scroll.seal();
        self.sealed = true;
    }
    fn is_sealed(&self) -> bool {
        self.sealed
    }
}

impl WidgetDowncast for Toolbar {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Toolbar {
    fn hit_testable(&self) -> bool {
        false
    }
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _: &[NodeId],
    ) -> LayoutResult {
        let main = cx.theme.padding.m;
        let cross = cx.theme.padding.s;
        let padding = self.padding.unwrap_or_else(|| {
            if self.axis == Axis::Horizontal {
                EdgeInsets {
                    left: main,
                    right: main,
                    top: cross,
                    bottom: cross,
                }
            } else {
                EdgeInsets {
                    left: cross,
                    right: cross,
                    top: main,
                    bottom: main,
                }
            }
        });
        let offer = shrink_constraints(constraints, Margins::zero(), Borders::none(), padding);
        let result = cx.layout_child_full(self.scroll.get(), offer);
        cx.set_child_rect(
            self.scroll.get(),
            RectF::new(
                padding.left,
                padding.top,
                result.size.width,
                result.size.height,
            ),
        );
        LayoutResult::fit(constraints.constrain(Size::new(
            result.size.width + padding.left + padding.right,
            result.size.height + padding.top + padding.bottom,
        )))
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        match self.appearance {
            ToolbarAppearance::Default => cx.scene.push_gradient_rect(
                rect,
                0.0,
                &cx.theme.toolbar_band_gradient(self.axis == Axis::Vertical),
                0,
                cx.scene_key,
            ),
            ToolbarAppearance::Solid(color) => cx.scene.push_rect(rect, color, 0, cx.scene_key),
            ToolbarAppearance::Transparent => {}
        }
        let edge = self.edge.unwrap_or(Some(if self.axis == Axis::Horizontal {
            ToolbarEdge::Bottom
        } else {
            ToolbarEdge::Right
        }));
        if let Some(edge) = edge {
            let px = cx.one_px();
            let x = snap_to_physical(rect.x, cx.scale_factor);
            let y = snap_to_physical(rect.y, cx.scale_factor);
            let r = snap_to_physical(rect.right(), cx.scale_factor);
            let b = snap_to_physical(rect.bottom(), cx.scale_factor);
            let band = match edge {
                ToolbarEdge::Top => RectF::new(x, y, (r - x).max(0.0), px.min((b - y).max(0.0))),
                ToolbarEdge::Bottom => RectF::new(
                    x,
                    (b - px).max(y),
                    (r - x).max(0.0),
                    px.min((b - y).max(0.0)),
                ),
                ToolbarEdge::Left => RectF::new(x, y, px.min((r - x).max(0.0)), (b - y).max(0.0)),
                ToolbarEdge::Right => RectF::new(
                    (r - px).max(x),
                    y,
                    px.min((r - x).max(0.0)),
                    (b - y).max(0.0),
                ),
            };
            cx.scene
                .push_rect(band, cx.theme.colors.borders.subtle, 1, None);
        }
    }
    fn deferred_wiring(&self) -> Option<&dyn DeferredWiring> {
        Some(self)
    }
    fn deferred_wiring_mut(&mut self) -> Option<&mut dyn DeferredWiring> {
        Some(self)
    }
}

struct ToolbarStrip {
    flex: Flex,
    spacing: Option<f32>,
}
impl WidgetDowncast for ToolbarStrip {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
impl Widget for ToolbarStrip {
    fn hit_testable(&self) -> bool {
        false
    }
    fn id(&self) -> WidgetInternalId {
        self.flex.id()
    }
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        self.flex
            .set_spacing(self.spacing.unwrap_or(cx.theme.spacing.m));
        self.flex.layout(cx, constraints, children)
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        self.flex.paint(cx, rect, children);
    }
}

pub struct ToolbarGroup {
    flex: Flex,
    spacing: Option<f32>,
    boundary: ToolbarGroupBoundary,
}
impl Default for ToolbarGroup {
    fn default() -> Self {
        Self::new()
    }
}
impl ToolbarGroup {
    pub fn new() -> Self {
        Self::with_axis(Axis::Horizontal)
    }
    pub fn with_axis(axis: Axis) -> Self {
        Self {
            flex: Flex::toolbar(axis, false, 0.0),
            spacing: None,
            boundary: ToolbarGroupBoundary::None,
        }
    }
    pub fn with_spacing(mut self, spacing: f32) -> Self {
        assert!(spacing.is_finite() && spacing >= 0.0);
        self.spacing = Some(spacing);
        self
    }
    pub fn with_boundary(mut self, boundary: ToolbarGroupBoundary) -> Self {
        self.boundary = boundary;
        self
    }
    pub(crate) fn has_divider(&self) -> bool {
        self.boundary == ToolbarGroupBoundary::Divider
    }
}
impl WidgetDowncast for ToolbarGroup {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
impl Widget for ToolbarGroup {
    fn hit_testable(&self) -> bool {
        false
    }
    fn id(&self) -> WidgetInternalId {
        self.flex.id()
    }
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        self.flex
            .set_spacing(self.spacing.unwrap_or(cx.theme.spacing.s));
        self.flex.layout(cx, constraints, children)
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        self.flex.paint(cx, rect, children);
    }
}
