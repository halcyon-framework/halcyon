//! Passive civil-tier header over the shared [`TemporalSubstrate`] (HAL335/336).
//!
//! Reads the caller-prepared per-frame resolution without writing time geometry or
//! resolving it independently. Compose with TimelineCanvas over the same shared handle;
//! shared ownership is not a reactive subscription or an automatic refresh source.

use std::{cell::RefCell, rc::Rc};

use crate::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::LAYER_CONTENT,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    engines::temporal::TemporalSubstrate,
    utils::id::WidgetInternalId,
};

/// Retained noninteractive projection of the shared engine's prepared civil tiers.
///
/// Stores a shared substrate handle and widget identity only. It never writes geometry,
/// resolves a frame, handles viewport gestures or emits temporal intents. Hit testing
/// is disabled and ordinary default nonfocusability remains in force.
pub struct TimelineHeader {
    id:        WidgetInternalId,
    substrate: Rc<RefCell<TemporalSubstrate>>,
}

impl TimelineHeader {
    /// Retains `substrate` with fresh widget identity, without preparing or subscribing to engine state.
    pub fn new(substrate: Rc<RefCell<TemporalSubstrate>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            substrate,
        }
    }
}

impl WidgetDowncast for TimelineHeader {
    /// Borrows the concrete header for checked immutable widget downcasting.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Borrows the concrete header for checked mutable widget downcasting.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TimelineHeader {
    /// Reports at least one theme-height tier row, clamped to supplied height bounds.
    ///
    /// Uses finite maximum width or minimum-width fallback. Reads tier count only; it
    /// writes no engine viewport width and performs no independent resolution refresh.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let tier_h = cx.theme.list_geom.row_height;
        let tier_count = self.substrate.borrow().resolution().tiers.len().max(1) as f32;
        let height = (tier_count * tier_h).clamp(constraints.min_height, constraints.max_height);
        let width = if constraints.max_width.is_finite() { constraints.max_width } else { constraints.min_width };
        LayoutResult::fit(Size::new(width, height))
    }

    /// Paints current civil cells, cell-start ticks and tier rules inside the supplied clip.
    ///
    /// Labels use actual shaped-run height for vertical placement and current theme text.
    /// The shared engine supplies tier/cell data; this callback does not prepare it anew.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let substrate = self.substrate.borrow();
        let resolution = substrate.resolution();

        let tier_h = cx.theme.list_geom.row_height;
        let pad = cx.theme.list_geom.padding_x;
        let font_size = cx.theme.typography.font_size;
        let bg = cx.theme.colors.list.header_background;
        let separator = cx.theme.colors.borders.subtle;
        let text_color = cx.theme.colors.typography.secondary;

        cx.scene.push_rect(rect, bg, LAYER_CONTENT, None);
        cx.scene.begin_clip(rect, None);

        for (tier_index, tier) in resolution.tiers.iter().enumerate() {
            let row_y = rect.y + tier_index as f32 * tier_h;

            for cell in &tier.cells {
                let cell_x = rect.x + cell.x;

                // Cell boundary tick at the cell start, when inside the viewport.
                if cell.x >= 0.0 && cell.x <= rect.width {
                    cx.scene.push_rect(RectF::new(cell_x, row_y, 1.0, tier_h), separator, LAYER_CONTENT, None);
                }

                let run = cx.theme.ui_value(font_size).shape(cx.text_engine, &cell.label);
                let text_x = cell_x + pad;
                let text_y = row_y + (tier_h - run.height) / 2.0;
                cx.text_engine.draw(&run, text_x, text_y, text_color, LAYER_CONTENT + 1, cx.scene);
            }

            // Tier separator under the row.
            cx.scene
                .push_rect(RectF::new(rect.x, row_y + tier_h - 1.0, rect.width, 1.0), separator, LAYER_CONTENT, None);
        }

        cx.scene.end_clip();
    }

    /// Returns the header's stable internal widget identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Returns false for this purely visual header; it supplies no pointer input owner.
    fn hit_testable(&self) -> bool {
        false
    }

    /// Returns `TimelineHeader` for widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "TimelineHeader"
    }
}
