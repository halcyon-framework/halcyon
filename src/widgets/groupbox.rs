// GroupBox Widget - Fieldset-style group box with inline caption

use crate::core::layout::{Constraints, LayoutResult, Padding};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT, ZIndex};
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;

const GROUPBOX_LABEL_TEXT_LAYER: ZIndex = LAYER_CONTENT + 4;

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
    padding_override: Option<Padding>,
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
            padding_override: None,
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
            padding_override: None,
        }
    }

    pub fn with_padding(mut self, padding: f32) -> Self {
        let padding = Padding::all(padding);
        self.padding = padding;
        self.padding_override = Some(padding);
        self
    }

    pub fn with_edge_padding(mut self, padding: Padding) -> Self {
        self.padding = padding;
        self.padding_override = Some(padding);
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

    fn resolved_padding(&self, theme_padding: f32) -> Padding {
        self.padding_override
            .unwrap_or_else(|| Padding::all(theme_padding))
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
        let padding = self.resolved_padding(cx.theme.padding.m);
        let border_thickness = cx.theme.borders.b1;

        // 1. Measure label text (85% of configured size)
        let label_font_size = self.label_size * 0.85;
        let metrics = cx.text_engine.metrics(&self.label, label_font_size);
        let label_height = metrics.line_height;

        // 2. Content starts below the caption AND the border, plus padding_top.
        // The caption is centered on the border, so its bottom edge sits at
        // `rect.y + label_height`. Earlier we used `extra_above + border +
        // padding.top` (≈ label_height / 2 + half-border + padding), which
        // made the first child crowd the title — content started at roughly
        // the caption baseline. Take the larger of the caption bottom and
        // the border bottom, then add padding.
        let content_y = label_height.max(border_thickness) + padding.top;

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
            // SPEC-HAL-026 §8: descend via cx.layout_child_full. The full
            // variant returns LayoutResult so content_size propagates to
            // ScrollArea for scroll-extent calculation. Engine handles
            // dirty-bit clear, pre_layout, deferred_wiring, current_node,
            // cached_size, last_constraints, layout_epoch. Missing-content
            // structural corruption surfaces as the engine's INV-ZERO-2
            // panic (replaces the prior silent Size::zero return, which
            // violated SPEC-HAL-158 INV-ZERO-2).
            let result = cx.layout_child_full(content_id, inner_constraints);
            let size = result.size;
            let content_size = result.content_size;

            // FIX #4: Position content with FULL available width, not content's natural width
            let content_rect = RectF::new(padding.left, content_y, content_max_width, size.height);
            cx.set_child_rect(content_id, content_rect);

            (size, content_size)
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
        // SPEC-HAL-093 v3: 1-physical-pixel border thickness regardless of DPI.
        let scale = cx.scale_factor;
        let one_px = cx.one_px();
        let border_thickness = one_px;
        let padding = self.resolved_padding(cx.theme.padding.m);
        let label_margin_left = padding.left;
        let label_gap = cx.theme.spacing.s;

        // Resolve theme colors.
        // Dark keeps the etched groove. Light uses a quieter technical rule so
        // section chrome does not overpower editable/command controls.
        let is_dark = cx.theme.is_dark();
        let shadow_color = if is_dark {
            cx.theme.colors.borders.shadow
        } else {
            cx.theme.colors.borders.subtle
        };
        let highlight_color = if is_dark {
            cx.theme.colors.borders.highlight
        } else {
            cx.theme.colors.surfaces.base0
        };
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

        // SPEC-HAL-093 v3: per-coordinate snap to physical pixel grid.
        let bx = crate::core::math::snap_to_physical(rect.x, scale);
        let by = crate::core::math::snap_to_physical(border_y, scale);
        let br = crate::core::math::snap_to_physical(rect.x + rect.width, scale);
        let bb = crate::core::math::snap_to_physical(rect.y + rect.height, scale);
        let bw = br - bx;
        let bh = bb - by;

        let panel_fill = self
            .background
            .or_else(|| (!is_dark).then_some(cx.theme.colors.surfaces.level1));

        // 3. Draw background (inside border area only)
        if let Some(bg_color) = panel_fill {
            cx.scene
                .push_rect(RectF::new(bx, by, bw, bh), bg_color, 1, cx.scene_key);
        }

        // 4. Calculate label position - baseline-correct vertical placement
        let (label_width, _) = cx.text_engine.measure(&self.label, label_font_size);
        let label_x = rect.x + label_margin_left + label_gap;

        // Baseline in logical coordinates - centered on border
        let border_center_y = border_y + border_thickness / 2.0;

        // Text origin = baseline - ascent (since draw expects top-left)
        let label_y = border_center_y - (metrics.line_height / 2.0);

        // 5. Draw etched (groove) border with gap for label.
        // Outer line: shadow_color. Inner line: highlight_color (offset 1 physical px inward).
        let bt = one_px;

        // Gap around label on top border (snapped to physical pixel grid)
        let gap_start = crate::core::math::snap_to_physical(rect.x + label_margin_left, scale);
        let gap_end = crate::core::math::snap_to_physical(label_x + label_width + label_gap, scale);

        if let Some(flat_border_color) = self.border_color {
            let bt = (self.border_thickness * one_px).max(one_px);
            if gap_start > bx {
                cx.scene.push_rect(
                    RectF::new(bx, by, gap_start - bx, bt),
                    flat_border_color,
                    4,
                    cx.scene_key,
                );
            }
            if gap_end < br {
                cx.scene.push_rect(
                    RectF::new(gap_end, by, br - gap_end, bt),
                    flat_border_color,
                    4,
                    cx.scene_key,
                );
            }
            cx.scene.push_rect(
                RectF::new(bx, by, bt, bh),
                flat_border_color,
                4,
                cx.scene_key,
            );
            cx.scene.push_rect(
                RectF::new(bx, bb - bt, bw, bt),
                flat_border_color,
                4,
                cx.scene_key,
            );
            cx.scene.push_rect(
                RectF::new(br - bt, by, bt, bh),
                flat_border_color,
                4,
                cx.scene_key,
            );
            if !self.label.is_empty() && gap_end > gap_start {
                let chip_pad_y = one_px * 2.0;
                let chip_y = label_y - chip_pad_y;
                let chip_h = label_height + chip_pad_y * 2.0;
                let chip_color = panel_fill.unwrap_or(if is_dark {
                    cx.theme.colors.surfaces.card
                } else {
                    cx.theme.colors.surfaces.level1
                });
                cx.scene.push_rect(
                    RectF::new(gap_start, chip_y, gap_end - gap_start, chip_h),
                    chip_color,
                    5,
                    cx.scene_key,
                );
            }
            let run = cx.text_engine.shape(&self.label, label_font_size);
            cx.text_engine.draw(
                &run,
                label_x,
                label_y,
                label_color,
                GROUPBOX_LABEL_TEXT_LAYER,
                cx.scene,
            );
            return;
        }

        // ---- OUTER (shadow) ----

        // Outer top — left segment
        if gap_start > bx {
            cx.scene.push_rect(
                RectF::new(bx, by, gap_start - bx, bt),
                shadow_color,
                4,
                cx.scene_key,
            );
        }
        // Outer top — right segment (after gap)
        if gap_end < br {
            cx.scene.push_rect(
                RectF::new(gap_end, by, br - gap_end, bt),
                shadow_color,
                4,
                cx.scene_key,
            );
        }
        // Outer left
        cx.scene
            .push_rect(RectF::new(bx, by, bt, bh), shadow_color, 4, cx.scene_key);
        // Outer bottom
        cx.scene.push_rect(
            RectF::new(bx, bb - bt, bw, bt),
            shadow_color,
            4,
            cx.scene_key,
        );
        // Outer right
        cx.scene.push_rect(
            RectF::new(br - bt, by, bt, bh),
            shadow_color,
            4,
            cx.scene_key,
        );

        // ---- INNER (highlight) — offset 1 physical px inward ----

        // Inner top — left segment
        if gap_start > bx + one_px {
            cx.scene.push_rect(
                RectF::new(bx + one_px, by + one_px, gap_start - bx - one_px, one_px),
                highlight_color,
                4,
                cx.scene_key,
            );
        }
        // Inner top — right segment (after gap)
        if gap_end + one_px < br {
            cx.scene.push_rect(
                RectF::new(gap_end, by + one_px, br - gap_end - one_px, one_px),
                highlight_color,
                4,
                cx.scene_key,
            );
        }
        // Inner left
        cx.scene.push_rect(
            RectF::new(bx + one_px, by + one_px, one_px, bh - 2.0 * one_px),
            highlight_color,
            4,
            cx.scene_key,
        );
        // Inner bottom
        cx.scene.push_rect(
            RectF::new(bx + one_px, bb - 2.0 * one_px, bw - 2.0 * one_px, one_px),
            highlight_color,
            4,
            cx.scene_key,
        );
        // Inner right
        cx.scene.push_rect(
            RectF::new(br - 2.0 * one_px, by + one_px, one_px, bh - 2.0 * one_px),
            highlight_color,
            4,
            cx.scene_key,
        );

        // 6. Caption chip — HTML fieldset/legend pattern. Fill the gap area
        // in the etched border with the page surface so the caption reads
        // as a deliberate chip rather than text floating in a transparent
        // void. Layered above the border (z=4) and below the text glyphs
        // so any leftover border pixels in the gap are covered.
        if !self.label.is_empty() && gap_end > gap_start {
            let chip_pad_y = one_px * 2.0;
            let chip_y = label_y - chip_pad_y;
            let chip_h = label_height + chip_pad_y * 2.0;
            // Light mode blends the legend cutout into the chassis instead of
            // making it a badge. Dark keeps the higher card contrast.
            let chip_color = panel_fill.unwrap_or(if is_dark {
                cx.theme.colors.surfaces.card
            } else {
                cx.theme.colors.surfaces.level1
            });
            cx.scene.push_rect(
                RectF::new(gap_start, chip_y, gap_end - gap_start, chip_h),
                chip_color,
                5,
                cx.scene_key,
            );
        }

        // 7. Draw label text (on top of chip + border, not clipped)
        let run = cx.text_engine.shape(&self.label, label_font_size);
        cx.text_engine.draw(
            &run,
            label_x,
            label_y,
            label_color,
            GROUPBOX_LABEL_TEXT_LAYER,
            cx.scene,
        );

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

#[cfg(test)]
mod text_z_order_tests {
    use super::*;
    use crate::core::app::RetainedSceneTestHarness;
    use crate::core::icon::IconRegistry;
    use crate::core::scene::{RectNode, SceneNode, TextNode};
    use crate::core::theme::Theme;
    use crate::core::widget_tree::WidgetTree;
    use crate::platform::font_manager_text_engine::FontManagerTextEngine;

    fn collect<'a>(
        nodes: &'a [SceneNode],
        texts: &mut Vec<&'a TextNode>,
        rects: &mut Vec<&'a RectNode>,
    ) {
        for node in nodes {
            match node {
                SceneNode::Text(text) => texts.push(text),
                SceneNode::Rect(rect) => rects.push(rect),
                SceneNode::RetainedFragment(fragment) => collect(&fragment.children, texts, rects),
                SceneNode::Clip(clip) => collect(&clip.children, texts, rects),
                SceneNode::Layer(layer) => collect(&layer.children, texts, rects),
                SceneNode::Scroll(scroll) => collect(&scroll.children, texts, rects),
                _ => {}
            }
        }
    }

    #[test]
    fn explicit_text_z_groupbox_caption_is_above_its_opaque_chip() {
        let groupbox = GroupBox::empty("Visible group caption")
            .with_border(1.0, Color::WHITE)
            .with_background(Color::BLACK);
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(groupbox), None, 0);
        let mut harness = RetainedSceneTestHarness::new();
        let mut text_engine = FontManagerTextEngine::new();
        let frame = harness.frame(
            &mut tree,
            root,
            Constraints::tight(Size::new(320.0, 96.0)),
            &Theme::dark(),
            &mut text_engine,
            &IconRegistry::new(&[]),
        );

        let mut texts = Vec::new();
        let mut rects = Vec::new();
        collect(&frame.scene_root, &mut texts, &mut rects);
        let caption = texts
            .iter()
            .find(|text| text.text == "Visible group caption")
            .expect("groupbox must paint its caption");
        assert_eq!(caption.z_index, GROUPBOX_LABEL_TEXT_LAYER);
        assert!(rects.iter().any(|rect| rect.z_index == 5));
        assert!(
            rects.iter().all(|rect| rect.z_index < caption.z_index),
            "every groupbox fill and border must remain below its caption"
        );
    }
}
