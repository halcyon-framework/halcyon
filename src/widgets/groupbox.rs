// GroupBox Widget - Fieldset-style group box with inline caption

use crate::core::layout::{Constraints, LayoutResult, Padding};
use crate::core::math::{RectF, Size};
use crate::core::paint::Color;
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;

/// GroupBox widget - fieldset-style container with inline caption
///
/// GroupBox wraps a single content child and displays a caption text
/// inline with the top border (like HTML fieldset/groupbox).
pub struct GroupBox {
    id: WidgetInternalId,
    /// Wrapped content node. `None` when constructed standalone via
    /// `GroupBox::empty` for SPEC-HAL-319 composition; the agent adds
    /// children later via `WidgetTree::add_child`.
    pub content: Option<NodeId>,
    pub label: String,
    pub padding: Padding,
    pub border_thickness: f32,
    /// Border color. None = use theme.colors.borders.default (default).
    pub border_color: Option<Color>,
    pub background: Option<Color>,
    pub label_margin_left: f32,
    pub label_gap: f32,
    pub label_size: f32,
    /// Label text color. None = use theme.colors.typography.primary (default).
    pub label_color: Option<Color>,
}

impl GroupBox {
    pub fn new(content: NodeId, label: impl Into<String>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            content: Some(content),
            label: label.into(),
            // INV-CONSTRUCTOR-FALLBACK: Inert default; synced from theme in layout()
            padding: Padding::all(8.0),
            // INV-CONSTRUCTOR-FALLBACK: Inert default; synced from theme in layout()
            border_thickness: 1.0,
            border_color: None, // Default: use theme.colors.borders.default
            background: None,
            // INV-CONSTRUCTOR-FALLBACK: Inert default; synced from theme in layout()
            label_margin_left: 8.0,
            // INV-CONSTRUCTOR-FALLBACK: Inert default; synced from theme in layout()
            label_gap: 6.0,
            // INV-TYPOGRAPHY-LITERAL: Font size is typography, not geometry
            // SPEC-HAL-096B Section 5.1 forbids typography substitution
            label_size: 14.0,
            label_color: None, // Default: use theme.colors.typography.primary
        }
    }

    /// SPEC-HAL-319: Standalone constructor for runtime composition.
    /// No content child — the agent adds children later via the tree.
    pub fn empty(label: impl Into<String>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            content: None,
            label: label.into(),
            padding: Padding::all(8.0),
            border_thickness: 1.0,
            border_color: None,
            background: None,
            label_margin_left: 8.0,
            label_gap: 6.0,
            label_size: 14.0,
            label_color: None,
        }
    }

    pub fn with_padding(mut self, padding: f32) -> Self {
        self.padding = Padding::all(padding);
        self
    }

    pub fn with_edge_padding(mut self, padding: Padding) -> Self {
        self.padding = padding;
        self
    }

    pub fn with_border(mut self, thickness: f32, color: Color) -> Self {
        self.border_thickness = thickness;
        self.border_color = Some(color);
        self
    }

    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    pub fn with_label_color(mut self, color: Color) -> Self {
        self.label_color = Some(color);
        self
    }

    pub fn with_label_size(mut self, size: f32) -> Self {
        self.label_size = size;
        self
    }
}

impl WidgetDowncast for GroupBox {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for GroupBox {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        // INV-GEOM-SYNC-LEGEND: Theme geometry sync (CANONICAL LOCATION)
        // Theme → local sync MUST happen here in layout(), before paint/event.
        // Paint/event code MUST NOT read theme directly for geometry.
        // Constructor defaults are inert fallbacks only.
        let padding = Padding::all(cx.theme.padding.m);
        let border_thickness = cx.theme.borders.b1;

        // 1. Measure label text (85% of configured size)
        let label_font_size = self.label_size * 0.85;
        let metrics = cx.text_engine.metrics(&self.label, label_font_size);
        let label_height = metrics.line_height;

        // 2. Calculate label protrusion above border
        // Label is centered on the border's vertical midpoint
        // If label_height > border_thickness, label protrudes above
        let extra_above = ((label_height - border_thickness) / 2.0).max(0.0);

        // 3. Content starts below: extra_above + border + padding_top
        // Content is NOT affected by label height - only by border and padding
        let content_y = extra_above + border_thickness + padding.top;

        // 4. Derive inner constraints for content
        // CRITICAL: Always give child INFINITY height so it reports true intrinsic size.
        // GroupBox wraps to content - it should never constrain child height.
        // This fixes width-dependent height changes (FlowGrid rewrap during resize).
        let inner_constraints = Constraints::new(
            0.0,
            (constraints.max_width - padding.left - padding.right).max(0.0),
            0.0,
            f32::INFINITY,
        );

        // FIX #4: GroupBox MUST NOT shrink content width
        // Content width = inner_constraints.max_width (full available)
        // Self width = constraints.max_width (parent-assigned)
        let content_max_width = inner_constraints.max_width;

        // 5. Layout content
        // SPEC-HAL-086 Stage 2: Extract size and content_size from LayoutResult
        let (child_size, child_content_size) = if let Some(content_id) = self.content {
            if let Some((mut content_widget, content_children, _)) = cx.tree.take_widget(content_id)
            {
                let result = content_widget.layout(cx, inner_constraints, &content_children);
                let size = result.size;
                let content_size = result.content_size;

                // FIX #4: Position content with FULL available width, not content's natural width
                let content_rect =
                    RectF::new(padding.left, content_y, content_max_width, size.height);
                cx.tree
                    .restore_widget(content_id, content_widget, content_rect);

                // DEBUG: Stamp layout epoch (GroupBox bypasses layout_child, must stamp manually)
                #[cfg(debug_assertions)]
                if let Some(node) = cx.tree.node_mut(content_id) {
                    node.layout_epoch = crate::core::app::current_layout_epoch();
                }

                (size, content_size)
            } else {
                (Size::zero(), Size::zero())
            }
        } else if !children.is_empty() {
            // SPEC-HAL-319: Standalone GroupBox composed at runtime — no
            // single content child. Stack the live tree's children
            // vertically inside the padded content area with theme spacing.
            let spacing = cx.theme.spacing.s;
            let mut total = 0.0_f32;
            for (i, &child_id) in children.iter().enumerate() {
                if i > 0 {
                    total += spacing;
                }
                let child_size = cx.layout_child(child_id, inner_constraints);
                cx.set_child_rect(
                    child_id,
                    RectF::new(
                        padding.left,
                        content_y + total,
                        content_max_width,
                        child_size.height,
                    ),
                );
                total += child_size.height;
            }
            let stacked = Size::new(content_max_width, total);
            (stacked, stacked)
        } else {
            // SPEC-HAL-319: Standalone GroupBox with no children yet.
            (Size::zero(), Size::zero())
        };

        // 7. Compute final size
        let height = content_y + child_size.height + padding.bottom;

        // Width: fill parent (constraints.max_width)
        // Height: actual content height (NOT constrained - parent needs true size for positioning)
        let size = Size::new(constraints.max_width, height);

        // Propagate child's content_size for scroll extent calculation
        let full_content_height = content_y + child_content_size.height + padding.bottom;
        let full_content_size = Size::new(constraints.max_width, full_content_height);

        LayoutResult::new(size, full_content_size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Geometry precedence: theme token (if available) → constructor default
        // SPEC-HAL-090 / SPEC-HAL-096C
        let border_thickness = cx.theme.borders.b1;
        let label_margin_left = cx.theme.padding.m;
        let label_gap = cx.theme.spacing.s;

        // Resolve theme colors
        // SPEC-HAL-093 v3: etched (groove) border — shadow outer, highlight inner.
        let shadow_color = cx.theme.colors.borders.shadow;
        let highlight_color = cx.theme.colors.borders.highlight;
        let label_color = self
            .label_color
            .unwrap_or(cx.theme.colors.typography.primary);

        // 1. Calculate label geometry (must match layout exactly)
        let label_font_size = self.label_size * 0.85;
        let metrics = cx.text_engine.metrics(&self.label, label_font_size);
        let label_height = metrics.line_height;
        let extra_above = ((label_height - border_thickness) / 2.0).max(0.0);

        // 2. Border starts at extra_above offset
        let border_y = rect.y + extra_above;
        let border_rect_height = rect.height - extra_above;

        // 3. Draw background (inside border area only)
        if let Some(bg_color) = self.background {
            cx.scene.push_rect(
                RectF::new(rect.x, border_y, rect.width, border_rect_height),
                bg_color,
                1,
                cx.scene_key,
            );
        }

        // 4. Calculate label position - baseline-correct vertical placement
        let (label_width, _) = cx.text_engine.measure(&self.label, label_font_size);
        let label_x = rect.x + label_margin_left + label_gap;

        // Baseline in logical coordinates - centered on border
        let border_center_y = border_y + border_thickness / 2.0;

        // Text origin = baseline - ascent (since draw expects top-left)
        let label_y = border_center_y - (metrics.line_height / 2.0);

        // 5. Draw etched (groove) border with gap for label.
        // Outer line: shadow_color. Inner line: highlight_color (offset 1px inward).
        let bt = border_thickness;

        // Gap around label on top border
        let gap_start = rect.x + label_margin_left;
        let gap_end = label_x + label_width + label_gap;

        // ---- OUTER (shadow) ----

        // Outer top — left segment
        if gap_start > rect.x {
            cx.scene.push_rect(
                RectF::new(rect.x, border_y, gap_start - rect.x, bt),
                shadow_color,
                4,
                cx.scene_key,
            );
        }
        // Outer top — right segment (after gap)
        if gap_end < rect.x + rect.width {
            cx.scene.push_rect(
                RectF::new(gap_end, border_y, rect.x + rect.width - gap_end, bt),
                shadow_color,
                4,
                cx.scene_key,
            );
        }
        // Outer left
        cx.scene.push_rect(
            RectF::new(rect.x, border_y, bt, border_rect_height),
            shadow_color,
            4,
            cx.scene_key,
        );
        // Outer bottom
        cx.scene.push_rect(
            RectF::new(rect.x, rect.y + rect.height - bt, rect.width, bt),
            shadow_color,
            4,
            cx.scene_key,
        );
        // Outer right
        cx.scene.push_rect(
            RectF::new(rect.x + rect.width - bt, border_y, bt, border_rect_height),
            shadow_color,
            4,
            cx.scene_key,
        );

        // ---- INNER (highlight) — offset 1px inward ----

        // Inner top — left segment
        if gap_start > rect.x + 1.0 {
            cx.scene.push_rect(
                RectF::new(
                    rect.x + 1.0,
                    border_y + 1.0,
                    gap_start - rect.x - 1.0,
                    1.0,
                ),
                highlight_color,
                4,
                cx.scene_key,
            );
        }
        // Inner top — right segment (after gap)
        if gap_end + 1.0 < rect.x + rect.width {
            cx.scene.push_rect(
                RectF::new(
                    gap_end,
                    border_y + 1.0,
                    rect.x + rect.width - gap_end - 1.0,
                    1.0,
                ),
                highlight_color,
                4,
                cx.scene_key,
            );
        }
        // Inner left
        cx.scene.push_rect(
            RectF::new(rect.x + 1.0, border_y + 1.0, 1.0, border_rect_height - 2.0),
            highlight_color,
            4,
            cx.scene_key,
        );
        // Inner bottom
        cx.scene.push_rect(
            RectF::new(
                rect.x + 1.0,
                rect.y + rect.height - 2.0,
                rect.width - 2.0,
                1.0,
            ),
            highlight_color,
            4,
            cx.scene_key,
        );
        // Inner right
        cx.scene.push_rect(
            RectF::new(
                rect.x + rect.width - 2.0,
                border_y + 1.0,
                1.0,
                border_rect_height - 2.0,
            ),
            highlight_color,
            4,
            cx.scene_key,
        );

        // 6. Draw label text (on top of border, not clipped)
        let run = cx.text_engine.shape(&self.label, label_font_size);
        cx.text_engine
            .draw(&run, label_x, label_y, label_color, cx.scene);

        // Children are painted by tree traversal
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "GroupBox"
    }
}
