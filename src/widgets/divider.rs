// SPEC-HAL-213: Divider Primitive
// Visual-only separation element. Zero interaction, zero state, zero semantics.

use crate::{
    core::{
        event::{Event, EventPhase},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::{Color, LAYER_CONTENT},
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
};

/// Axis along which a [`Divider`] spans the available layout space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    /// Spans the width, with theme thickness constrained by the available height.
    Horizontal,

    /// Spans the height, with theme thickness constrained by the available width.
    Vertical,
}

/// A visual separator with theme-driven thickness and an explicit orientation.
///
/// The span uses the finite maximum constraint on its axis, or the minimum when
/// that maximum is unbounded. Thickness is clamped to the other axis's constraints.
/// Color defaults to the theme's ordinary border color unless overridden. The line
/// is input-transparent: it receives no focus and supplies no navigation or commands.
pub struct Divider {
    id:          WidgetInternalId,
    orientation: Orientation,

    /// Optional color override. `None` uses `theme.colors.borders.default`.
    color: Option<Color>,
}

impl Divider {
    /// Creates a horizontal line using the current theme's thickness and border color.
    pub fn horizontal() -> Self {
        Self {
            id:          WidgetInternalId::new(),
            orientation: Orientation::Horizontal,
            color:       None,
        }
    }

    /// Creates a vertical line using the current theme's thickness and border color.
    pub fn vertical() -> Self {
        Self {
            id:          WidgetInternalId::new(),
            orientation: Orientation::Vertical,
            color:       None,
        }
    }

    /// Overrides the painted line color without changing its layout or input behavior.
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

impl WidgetDowncast for Divider {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Divider {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let thickness = cx.theme.geometry.divider.thickness;
        let span_width = if constraints.max_width.is_finite() { constraints.max_width } else { constraints.min_width };
        let span_height = if constraints.max_height.is_finite() { constraints.max_height } else { constraints.min_height };
        let size = match self.orientation {
            Orientation::Horizontal => Size::new(span_width, thickness.clamp(constraints.min_height, constraints.max_height)),
            Orientation::Vertical => Size::new(thickness.clamp(constraints.min_width, constraints.max_width), span_height),
        };
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let color = self.color.unwrap_or(cx.theme.colors.borders.default);
        paint_divider(cx, rect, color);
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "Divider"
    }
}

pub(crate) fn paint_divider(cx: &mut PaintContext, rect: RectF, color: Color) {
    let scale = cx.scale_factor;
    let bx = crate::core::math::snap_to_physical(rect.x, scale);
    let by = crate::core::math::snap_to_physical(rect.y, scale);
    let br = crate::core::math::snap_to_physical(rect.x + rect.width, scale);
    let bb = crate::core::math::snap_to_physical(rect.y + rect.height, scale);
    cx.scene.push_rect(RectF::new(bx, by, br - bx, bb - by), color, LAYER_CONTENT, cx.scene_key);
}
