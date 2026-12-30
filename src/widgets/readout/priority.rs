//! One immutable priority presenter for ordinary displays and prepared cells.

use super::*;
use crate::core::text_engine::compute_control_text_baseline_y;

/// Stock passive priority geometry and numeral (HAL-350 §13), with no hit owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriorityPresentation {
    priority: Priority,
    solid:    bool,
}

impl PriorityPresentation {
    /// Choose the authored priority without inferring an alarm or availability.
    pub fn new(priority: Priority) -> Self {
        Self { priority, solid: false }
    }

    /// Contrast against an enclosing surface in this priority's semantic material.
    pub fn on_solid(mut self) -> Self {
        self.solid = true;
        self
    }

    /// Draw the same clipped stock mark used by PriorityBadge, at the supplied layer.
    pub fn paint(self, cx: &mut PaintContext, rect: RectF, layer: u32) {
        let size = 16.0_f32.min(rect.width).min(rect.height).max(0.0);
        if size <= 0.0 || ![rect.x, rect.y, rect.right(), rect.bottom()].into_iter().all(f32::is_finite) {
            return;
        }

        let area = RectF::new(rect.center().x - size / 2.0, rect.center().y - size / 2.0, size, size);
        let (figure, tone) = match self.priority {
            Priority::Critical => ("1", cx.theme.colors.semantic.error),
            Priority::Warning => ("2", cx.theme.colors.semantic.warning),
            Priority::Advisory => ("3", cx.theme.colors.semantic.info),
        };
        let fill = if self.solid {
            crate::core::appearance::contrasted_color(Color::WHITE, tone, cx.theme.is_dark())
        } else {
            tone
        };
        cx.scene.begin_clip(rect, None);
        let icon = match self.priority {
            Priority::Critical => crate::core::icon::IconId::PRIORITY_CRITICAL,
            Priority::Warning => crate::core::icon::IconId::PRIORITY_WARNING,
            Priority::Advisory => crate::core::icon::IconId::PRIORITY_ADVISORY,
        };
        if let Some(definition) = cx.icon_registry.get_for_size(icon, size) {
            cx.scene.push_icon(definition, area.x, area.y, size, fill, layer);
        }

        let ink = if self.solid && self.priority == Priority::Advisory {
            fill
        } else if self.solid {
            crate::core::appearance::contrasted_color(tone, fill, cx.theme.is_dark())
        } else {
            match self.priority {
                Priority::Critical => Color::WHITE,
                Priority::Warning => Color::BLACK,
                Priority::Advisory => tone,
            }
        };
        let font = UiText::new((cx.theme.typography.font_size - 2.0).max(9.0), Some(DesktopFont::Bold));
        let run = font.shape(cx.text_engine, figure);
        let metrics = font.run_metrics(cx.text_engine, &run, None).unwrap_or_else(|_| run.metrics());
        let baseline = area.y + compute_control_text_baseline_y(area.height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset);
        cx.scene
            .push_text_with_backgrounds(&run, area.center().x - run.width / 2.0, baseline - run.ascent, ink, vec![], layer.saturating_add(1), None);
        cx.scene.end_clip();
    }
}
