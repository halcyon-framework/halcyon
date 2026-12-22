//! Passive row/column layout with theme-derived separators between direct children.
//!
//! Children receive an unbounded main axis and the incoming cross-axis bounds.
//! They are placed at cross-origin; the group reports the natural sum of main
//! extents plus divider gaps and the maximum child cross extent. Separators use
//! theme thickness/color, span the painted group's cross extent and are inert.

use crate::{
    core::{
        layout::{Axis, Constraints, LayoutResult},
        math::{RectF, Size},
        paint::RoundedCorners,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
};

/// Lays out sibling widgets along one axis and paints only intervening separators.
///
/// This helper adds no selection, focus or interaction semantics to its children.
/// Each child retains its own behavior. Reported size is the natural aggregate,
/// rather than a promise to fill or fit a finite parent main-axis constraint.
pub struct SeparatorGroup {
    /// Stable identity of this passive layout helper.
    id: WidgetInternalId,

    /// Main axis used for child placement and separator orientation.
    axis: Axis,
}

impl SeparatorGroup {
    /// Creates a row with separators between adjacent direct children.
    ///
    /// Child installation remains with the owning tree; this constructor stores only
    /// identity and horizontal orientation.
    pub fn horizontal() -> Self {
        Self {
            id:   WidgetInternalId::new(),
            axis: Axis::Horizontal,
        }
    }

    /// Creates a column with separators between adjacent direct children.
    ///
    /// Child installation remains with the owning tree; this constructor stores only
    /// identity and vertical orientation.
    pub fn vertical() -> Self {
        Self {
            id:   WidgetInternalId::new(),
            axis: Axis::Vertical,
        }
    }
}

impl WidgetDowncast for SeparatorGroup {
    /// Provides immutable downcasting to this layout helper.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Provides mutable downcasting without changing child semantics.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for SeparatorGroup {
    /// Measures children with an unbounded main axis and inherited cross-axis bounds.
    ///
    /// Places them at cross-origin and reserves theme divider thickness only between
    /// neighbors. Returns their natural aggregate without a final parent-size clamp.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        // Theme-driven gap between children. Aliased for clarity: this is the
        // spacing reserved for each separator, sourced from divider geometry.
        let separator_gap = cx.theme.geometry.divider.thickness;
        let child_count = children.len();

        let mut main_cursor = 0.0f32;
        let mut max_cross = 0.0f32;

        for (i, &child) in children.iter().enumerate() {
            let child_constraints = match self.axis {
                Axis::Horizontal => Constraints::new(0.0, f32::INFINITY, constraints.min_height, constraints.max_height),
                Axis::Vertical => Constraints::new(constraints.min_width, constraints.max_width, 0.0, f32::INFINITY),
            };
            let child_size = cx.layout_child(child, child_constraints);

            let rect = match self.axis {
                Axis::Horizontal => RectF::new(main_cursor, 0.0, child_size.width, child_size.height),
                Axis::Vertical => RectF::new(0.0, main_cursor, child_size.width, child_size.height),
            };

            cx.set_child_rect(child, rect);

            let (child_main, child_cross) = match self.axis {
                Axis::Horizontal => (child_size.width, child_size.height),
                Axis::Vertical => (child_size.height, child_size.width),
            };

            main_cursor += child_main;
            max_cross = max_cross.max(child_cross);

            if i + 1 < child_count {
                main_cursor += separator_gap;
            }
        }

        let size = match self.axis {
            Axis::Horizontal => Size::new(main_cursor, max_cross),
            Axis::Vertical => Size::new(max_cross, main_cursor),
        };

        LayoutResult::fit(size)
    }

    /// Paints theme-color, zero-radius separators after adjacent child rectangles.
    ///
    /// Fewer than two children emit nothing; a missing preceding child rect skips
    /// that separator. Each line spans the supplied group's full cross extent.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        if children.len() < 2 {
            return;
        }

        let separator_gap = cx.theme.geometry.divider.thickness;
        let color = cx.theme.colors.borders.default;

        // Paint dividers between adjacent children.
        // Visual matches SPEC-HAL-213 Divider: theme color, theme thickness, zero radius.
        // Dividers span the full group cross-axis extent.
        for i in 0..children.len() - 1 {
            if let Some(child_rect) = cx.tree.get_rect(children[i]) {
                let divider_rect = match self.axis {
                    Axis::Horizontal => RectF::new(rect.x + child_rect.x + child_rect.width, rect.y, separator_gap, rect.height),
                    Axis::Vertical => RectF::new(rect.x, rect.y + child_rect.y + child_rect.height, rect.width, separator_gap),
                };

                cx.scene.push_rounded_rect(divider_rect, color, RoundedCorners::uniform(0.0), 1, None);
            }
        }
    }

    /// Returns the stable identity of this helper.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Keeps the helper itself out of hit testing; children retain their own input.
    fn hit_testable(&self) -> bool {
        false
    }
}
