// SPEC-HAL-214: SectionHeader Primitive
// Visual label for grouped content. Descriptive only — not operative.
// No interaction, no children, no hierarchy, no navigation.
// No divider rendering — separation is handled by Divider (SPEC-HAL-213).
// INV-E3: Primary text emphasized (larger size), secondary regular.

use crate::core::event::{Event, EventPhase};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;

/// Visual section label. Owns primary text and optional secondary text directly.
/// No children, no interaction, no hierarchy, no dividers.
/// Theme-driven typography and colors.
pub struct SectionHeader {
    id: WidgetInternalId,
    primary: String,
    secondary: Option<String>,
}

impl SectionHeader {
    pub fn new(primary: impl Into<String>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            primary: primary.into(),
            secondary: None,
        }
    }

    pub fn with_secondary(mut self, secondary: impl Into<String>) -> Self {
        self.secondary = Some(secondary.into());
        self
    }

    /// INV-E3: Primary text font size — emphasized, theme-proportional.
    fn primary_font_size(base: f32) -> f32 {
        (base * 1.25).round()
    }

    /// Gap between primary and secondary text — theme-proportional.
    fn text_gap(line_height: f32) -> f32 {
        (line_height * 0.15).round()
    }
}

impl WidgetDowncast for SectionHeader {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for SectionHeader {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let base_font_size = cx.theme.typography.font_size;
        let primary_font_size = Self::primary_font_size(base_font_size);

        // Measure primary text (emphasized size)
        let (primary_w, _) = cx.text_engine.measure(&self.primary, primary_font_size);
        let primary_metrics = cx.text_engine.metrics(&self.primary, primary_font_size);

        let top_margin = if constraints.min_height > 0.0 {
            0.0 // Don't add margin if constrained
        } else {
            8.0 // Breathing room above section header
        };

        let mut total_height = top_margin + primary_metrics.line_height;
        let mut max_width = primary_w;

        // Measure optional secondary text (regular size)
        if let Some(ref secondary) = self.secondary {
            let (secondary_w, _) = cx.text_engine.measure(secondary, base_font_size);
            let secondary_metrics = cx.text_engine.metrics(secondary, base_font_size);
            let gap = Self::text_gap(primary_metrics.line_height);
            total_height += gap + secondary_metrics.line_height;
            if secondary_w > max_width {
                max_width = secondary_w;
            }
        }

        let final_width = max_width.clamp(constraints.min_width, constraints.max_width);
        let final_height = total_height.clamp(constraints.min_height, constraints.max_height);

        LayoutResult::fit(Size::new(final_width, final_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let base_font_size = cx.theme.typography.font_size;
        let primary_font_size = Self::primary_font_size(base_font_size);
        let top_margin = 8.0;

        // INV-E3: Primary text — emphasized size, muted color (structural marker)
        let primary_run = cx.text_engine.shape(&self.primary, primary_font_size);
        let primary_color = cx.theme.colors.typography.muted;
        cx.text_engine.draw(
            &primary_run,
            rect.x,
            rect.y + top_margin,
            primary_color,
            cx.scene,
        );

        // INV-E3: Secondary text — regular size, secondary color
        if let Some(ref secondary) = self.secondary {
            let primary_metrics = cx.text_engine.metrics(&self.primary, primary_font_size);
            let gap = Self::text_gap(primary_metrics.line_height);
            let secondary_y = rect.y + top_margin + primary_metrics.line_height + gap;

            let secondary_run = cx.text_engine.shape(secondary, base_font_size);
            let secondary_color = cx.theme.colors.typography.secondary;
            cx.text_engine.draw(
                &secondary_run,
                rect.x,
                secondary_y,
                secondary_color,
                cx.scene,
            );
        }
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
}
