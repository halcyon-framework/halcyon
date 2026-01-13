// RFC-HAL-011: Divider (Thin Line)

use crate::core::event::{Event, EventPhase};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::scene::Color;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

/// Thin line divider
pub struct Divider {
    id: WidgetInternalId,
    pub orientation: Orientation,
    pub thickness: f32,
    /// Divider color. None = use theme.colors.borders.default (default).
    pub color: Option<Color>,
}

impl Divider {
    pub fn horizontal(thickness: f32) -> Self {
        Self {
            id: WidgetInternalId::new(),
            orientation: Orientation::Horizontal,
            thickness,
            color: None, // Default: use theme.colors.borders.default
        }
    }

    pub fn vertical(thickness: f32) -> Self {
        Self {
            id: WidgetInternalId::new(),
            orientation: Orientation::Vertical,
            thickness,
            color: None, // Default: use theme.colors.borders.default
        }
    }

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
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // RFC-HAL-011 Section 3.8: Layout based on orientation
        let size = match self.orientation {
            Orientation::Horizontal => {
                // height = thickness, width = max constraint
                Size::new(
                    constraints.max_width,
                    self.thickness
                        .clamp(constraints.min_height, constraints.max_height),
                )
            }
            Orientation::Vertical => {
                // width = thickness, height = max constraint
                Size::new(
                    self.thickness
                        .clamp(constraints.min_width, constraints.max_width),
                    constraints.max_height,
                )
            }
        };
        // RFC-HAL-086 Stage 2: Return LayoutResult (no overflow)
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // RFC-HAL-011 Section 3.8: Draw single rect
        let color = self.color.unwrap_or(cx.theme.colors.borders.default);
        cx.scene.push_rect(rect, color, 1, cx.scene_key);
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        // RFC-HAL-011: No events
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }
}
