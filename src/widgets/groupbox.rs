// GroupBox - Framed tree-owned content with a painted inline caption

use std::borrow::Cow;

use crate::{
    core::{
        layout::{Constraints, LayoutResult, Padding},
        math::{RectF, Size, snap_to_physical},
        paint::{Color, LAYER_CONTENT, PathGradient, RoundedCorners, ZIndex},
        paragraph::TextStyle,
        text_engine::compute_control_text_baseline_y,
        theme::{ControlChromeCategory, GroupBoxRecipe, Theme},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    platform::font_manager::{DesktopFont, FontWeight},
    renderer::path::{Path, StrokeParams},
    utils::id::WidgetInternalId,
};

const GROUPBOX_LABEL_TEXT_LAYER: ZIndex = LAYER_CONTENT + 4;
const GROUPBOX_BACKGROUND_LAYER: ZIndex = LAYER_CONTENT - 1;

#[derive(Default)]
struct LegendLayout {
    font_size:      f32,
    caps:           bool,
    style:          Option<TextStyle>,
    width:          f32,
    height:         f32,
    frame_center_y: f32,
    text_top_y:     f32,
    margin_left:    f32,
    gap:            f32,
    radius:         f32,
}

fn frame_clips(frame: RectF, gap_start: f32, gap_end: f32, gap_depth: f32) -> [RectF; 3] {
    [
        RectF::new(frame.x, frame.y, gap_start - frame.x, frame.height),
        RectF::new(gap_end, frame.y, frame.right() - gap_end, frame.height),
        RectF::new(gap_start, frame.y + gap_depth, gap_end - gap_start, frame.height - gap_depth),
    ]
}

fn inset_frame(frame: RectF, inset: f32) -> RectF {
    RectF::new(frame.x + inset, frame.y + inset, frame.width - 2.0 * inset, frame.height - 2.0 * inset)
}

fn paint_recessed_frame(cx: &mut PaintContext, frame: RectF, gap_start: f32, gap_end: f32, recipe: &GroupBoxRecipe) {
    let extent = frame.width.min(frame.height);
    if extent <= 0.0 {
        return;
    }
    let radius = recipe.radius.min(extent * 0.5);
    let px = cx.one_px();
    let bands = usize::from(extent > 2.0 * px) + usize::from(extent > 4.0 * px);
    let depth = bands as f32 * px;
    // The graphite plate must sit below a child's bevel, even across clips
    // (SPEC-PM-007 INV-PAINT-Z-ACROSS-CLIPS, SPEC-HAL-012 INV-012-GRAPHITE-RELIEF).
    let body_layer = 0;
    cx.scene
        .push_rounded_rect(inset_frame(frame, depth), recipe.fill, RoundedCorners::uniform((radius - depth).max(0.0)), body_layer, cx.scene_key);
    for (index, band) in recipe.bands.iter().take(bands).enumerate() {
        let inset = index as f32 * px;
        let band_bounds = inset_frame(frame, inset);
        let centerline = inset_frame(band_bounds, 0.5 * px);
        let path = Path::rounded_rect(centerline.x, centerline.y, centerline.width, centerline.height, (radius - inset - 0.5 * px).max(0.0));
        let Ok(gradient) = PathGradient::new(band_bounds, band.clone()) else {
            continue;
        };
        for clip in frame_clips(frame, gap_start, gap_end, (index as f32 + 1.0) * px) {
            if clip.width > 0.0 && clip.height > 0.0 {
                cx.scene.begin_clip(clip, None);
                if cx
                    .scene
                    .push_gradient_stroked_path(
                        path.clone(),
                        StrokeParams {
                            width: px,
                            ..Default::default()
                        },
                        gradient.clone(),
                        GROUPBOX_BACKGROUND_LAYER,
                        None,
                    )
                    .is_err()
                {
                    cx.scene.push_border_rounded_rect(
                        band_bounds,
                        band.definition().stops[0].color,
                        px,
                        RoundedCorners::uniform((radius - inset).max(0.0)),
                        GROUPBOX_BACKGROUND_LAYER,
                        None,
                    );
                }
                cx.scene.end_clip();
            }
        }
    }
}

/// Frames tree-owned content with a painted caption inline with the top border.
///
/// An explicit [`Self::content`] selects one existing child; without it, actual
/// tree children stack vertically with theme spacing. Layout fills the incoming
/// maximum width and derives height/content extent from the content; it does
/// not guarantee finite geometry under unbounded constraints or clamp that height.
/// The group is not hit-testable, and its children retain their input ownership.
///
/// Layout prepares legend metrics from the configured font size and resolves
/// effective padding, caption inset, and gap. Paint consumes that geometry;
/// its themed/recessed recipe and explicit color overrides remain distinct.
/// Constructors/builders store configuration without mounting children,
/// validation, or automatic mounted invalidation. Public field assignment also
/// requires the existing owner's appropriate invalidation before updated layout.
pub struct GroupBox {
    id: WidgetInternalId,

    /// Existing explicit child, or `None` to stack the owning tree's actual children.
    ///
    /// Storing an ID does not mount, validate, or reparent the child.
    pub content: Option<NodeId>,

    /// Owned caption measured in Layout and painted as legend chrome, not a child control.
    pub label: String,

    /// Retained public padding data; direct assignment alone does not set effective padding.
    ///
    /// Layout uses the override installed by [`Self::with_padding`] or
    /// [`Self::with_edge_padding`]. Otherwise it uses the stock Dark frame
    /// insets or the theme's medium padding.
    pub padding: Padding,

    /// Explicit paint-stroke multiplier, used only when [`Self::border_color`] is `Some`.
    ///
    /// Paint multiplies this by `PaintContext::one_px` and floors the result at
    /// one such pixel. Layout independently reserves the theme's `borders.b1`.
    pub border_thickness: f32,

    /// Explicit frame color; `None` uses the ordinary theme border or recessed recipe.
    ///
    /// `Some` prevents recessed selection and enables the explicit stroke multiplier.
    pub border_color: Option<Color>,

    /// Explicit fill, which prevents the themed recessed recipe when present.
    ///
    /// With `None`, the theme may select recessed paint. On the ordinary path,
    /// light mode uses `surfaces.level1` and dark mode leaves the fill absent.
    pub background: Option<Color>,

    /// Retained public data currently not consulted by Layout or Paint.
    ///
    /// The actual legend inset is prepared from the resolved padding's left side.
    pub label_margin_left: f32,

    /// Retained public data currently not consulted by Layout or Paint.
    ///
    /// The actual legend gap is prepared from the theme's `spacing.s`.
    pub label_gap: f32,

    /// Legend font size in logical units, used directly for measurement and shaping.
    ///
    /// Defaults to 14. The ordinary Dark legend uses its 11-pixel caps role
    /// when the size is left at its default.
    pub label_size: f32,

    /// Explicit legend text color, or the theme's current section ink.
    ///
    /// `Some` also prevents selection of the recessed GroupBox recipe.
    pub label_color: Option<Color>,

    padding_override:    Option<Padding>,
    explicit_label_size: bool,
    legend:              LegendLayout,
}

impl GroupBox {
    /// Creates a captioned group referring to one existing tree-owned content child.
    ///
    /// Uses [`Self::empty`]'s configuration, then stores `content`; it does not
    /// mount, validate, or reparent the node.
    pub fn new(content: NodeId, label: impl Into<String>) -> Self {
        let mut group = Self::empty(label);
        group.content = Some(content);
        group
    }

    /// Creates a group with an owned caption and no explicit content child.
    ///
    /// Actual tree children, when supplied, stack vertically with theme spacing.
    /// No paint color or padding override is installed, so those effective
    /// choices remain theme-resolved. The legend uses the stored 14-unit font size.
    pub fn empty(label: impl Into<String>) -> Self {
        Self {
            id:                WidgetInternalId::new(),
            content:           None,
            label:             label.into(),
            // Stored public value; effective Layout padding uses the override or theme.
            padding:           Padding::all(8.0),
            // Explicit paint multiplier; Layout separately reserves the theme border width.
            border_thickness:  1.0,
            border_color:      None, // Default: use theme.colors.borders.default
            background:        None,
            // Retained public data; the prepared legend uses resolved padding.left.
            label_margin_left: 8.0,
            // Retained public data; the prepared legend uses theme.spacing.s.
            label_gap:         6.0,
            // INV-TYPOGRAPHY-LITERAL: Font size is typography, not geometry
            // See draft SPEC-HAL-096B Section 5.1; the configured size is used directly here.
            label_size:        14.0,
            label_color:       None, // Default: use theme.colors.typography.primary
            padding_override:  None,
            explicit_label_size: false,
            legend:            LegendLayout::default(),
        }
    }

    /// Sets equal logical content padding on all sides and installs the effective override.
    ///
    /// Updates both the retained public value and its override, without validation
    /// or automatic mounted invalidation.
    pub fn with_padding(mut self, padding: f32) -> Self {
        let padding = Padding::all(padding);
        self.padding = padding;
        self.padding_override = Some(padding);
        self
    }

    /// Stores per-side logical padding in both the public value and effective override.
    ///
    /// No validation or automatic mounted invalidation is performed.
    pub fn with_edge_padding(mut self, padding: Padding) -> Self {
        self.padding = padding;
        self.padding_override = Some(padding);
        self
    }

    /// Stores an explicit frame color and paint-stroke multiplier, preventing recessed paint.
    ///
    /// The multiplier is applied to `PaintContext::one_px` with a one-pixel floor;
    /// it does not replace the theme border width reserved by Layout. Values are
    /// stored without validation or automatic mounted invalidation.
    pub fn with_border(mut self, thickness: f32, color: Color) -> Self {
        self.border_thickness = thickness;
        self.border_color = Some(color);
        self
    }

    /// Sets an explicit fill and prevents the themed recessed recipe.
    ///
    /// This stores the override without automatically invalidating a mounted group.
    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Sets the legend text color and prevents the themed recessed recipe.
    ///
    /// This stores the override without automatically invalidating a mounted group.
    pub fn with_label_color(mut self, color: Color) -> Self {
        self.label_color = Some(color);
        self
    }

    /// Sets the effective legend font size without applying an internal scale factor.
    ///
    /// Layout measures and Paint shapes with this logical size. It is not replaced
    /// by theme typography; no validation or automatic mounted invalidation is added.
    pub fn with_label_size(mut self, size: f32) -> Self {
        self.label_size = size;
        self.explicit_label_size = true;
        self
    }

    fn resolved_padding(&self, theme: &Theme) -> Padding {
        self.padding_override.unwrap_or_else(|| {
            if self.uses_recessed_appearance(theme) && theme.stock_dark_pane_padding() {
                Padding::new(12.0, 10.0, 10.0, 10.0)
            } else {
                Padding::all(theme.padding.m)
            }
        })
    }

    fn uses_recessed_appearance(&self, theme: &Theme) -> bool {
        self.background.is_none() && self.border_color.is_none() && self.label_color.is_none() && theme.ordinary_group_box()
    }

    fn legend_caption(&self, caps: bool) -> Cow<'_, str> {
        if caps { Cow::Owned(self.label.to_ascii_uppercase()) } else { Cow::Borrowed(&self.label) }
    }

    fn paint_legend(
        &self,
        cx: &mut PaintContext,
        bounds: RectF,
        gap_start: f32,
        gap_end: f32,
        text_x: f32,
        text_y: f32,
        title_fits: bool,
        panel_fill: Option<Color>,
    ) {
        if self.label.is_empty() || gap_end <= gap_start {
            return;
        }
        if self.legend.style.is_none() {
            let one_px = cx.one_px();
            let chip = RectF::new(gap_start, text_y - 2.0 * one_px, gap_end - gap_start, self.legend.height + 4.0 * one_px);
            let Some(chip) = chip.intersection(&bounds) else { return };
            let corners = RoundedCorners::uniform(self.legend.radius);
            if let Some(panel_fill) = panel_fill {
                cx.scene.push_rounded_rect(chip, panel_fill, corners, 3, cx.scene_key);
            }
            cx.scene
                .push_border_rounded_rect(chip, self.border_color.unwrap_or(cx.theme.colors.borders.subtle), one_px, corners, 5, cx.scene_key);
        }
        let clip_right = if title_fits { gap_end } else { gap_end - self.legend.gap };
        if clip_right <= text_x {
            return;
        }
        cx.scene
            .begin_clip(RectF::new(gap_start, bounds.y, clip_right - gap_start, bounds.height), None);
        let font = if self.legend.caps {
            cx.theme.desktop_section_font(self.legend.font_size)
        } else {
            cx.theme.ui_text(self.legend.font_size, DesktopFont::SemiBold)
        };
        let caption = self.legend_caption(self.legend.caps);
        let run = font.try_shape_desktop(cx.text_engine, &caption).unwrap_or_else(|| {
            cx.text_engine
                .shape_styled(&caption, self.legend.style.as_ref(), self.legend.font_size)
                .unwrap_or_else(|_| cx.text_engine.shape(&caption, self.legend.font_size))
        });
        cx.text_engine
            .draw(&run, text_x, text_y, self.label_color.unwrap_or_else(|| cx.theme.desktop_section_ink()), GROUPBOX_LABEL_TEXT_LAYER, cx.scene);
        cx.scene.end_clip();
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
    fn theme_change_requires_layout(&self, previous: &crate::core::theme::Theme, next: &crate::core::theme::Theme) -> bool {
        !previous.same_control_metrics(next) || self.uses_recessed_appearance(previous) != self.uses_recessed_appearance(next)
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        // INV-GEOM-SYNC-LEGEND: Prepare effective content insets and legend geometry in Layout.
        // Padding uses the explicit override or theme; border reservation remains theme-owned.
        // The configured font size stays live, and Paint consumes the prepared legend geometry.
        let padding = self.resolved_padding(cx.theme);
        let border_thickness = cx.theme.borders.b1;
        let desktop = self.uses_recessed_appearance(cx.theme);

        // 1. Measure the configured legend size; Paint uses these same metrics.
        let caps = desktop && !self.explicit_label_size && self.label_size == 14.0;
        let label_font_size = if caps { 11.0 } else { self.label_size };
        let caption = self.legend_caption(caps);
        let style = self.uses_recessed_appearance(cx.theme).then(|| TextStyle {
            font_size: label_font_size,
            weight: FontWeight::Medium,
            ..TextStyle::default()
        });
        let font = if caps {
            cx.theme.desktop_section_font(label_font_size)
        } else {
            cx.theme.ui_text(label_font_size, DesktopFont::SemiBold)
        };
        let (width, metrics) = if let Some(run) = font.try_shape_desktop(cx.text_engine, &caption) {
            (run.width, run.metrics())
        } else if let Some(run) = style.as_ref().and_then(|style| font.shape_styled(cx.text_engine, &caption, Some(style)).ok()) {
            let metrics = cx
                .text_engine
                .metrics_styled(style.as_ref(), label_font_size)
                .unwrap_or_else(|_| cx.text_engine.font_metrics(label_font_size));
            (run.width, metrics)
        } else {
            (cx.text_engine.measure(&caption, label_font_size).0, cx.text_engine.font_metrics(label_font_size))
        };
        let glyph_height = metrics.ascent + metrics.descent;
        let label_height = metrics
            .line_height
            .max(glyph_height + 2.0 * cx.theme.typography.baseline_offset.abs())
            .max(if caps { 14.0 } else { 0.0 });
        let text_top = compute_control_text_baseline_y(label_height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset) - metrics.ascent;
        let frame_center_y = text_top + glyph_height * 0.5;
        let default_desktop_insets = desktop && self.padding_override.is_none() && cx.theme.stock_dark_pane_padding();
        self.legend = LegendLayout {
            font_size: label_font_size,
            caps,
            style,
            width,
            height: glyph_height,
            frame_center_y,
            text_top_y: text_top,
            margin_left: if default_desktop_insets { 6.0 } else { padding.left },
            gap: if default_desktop_insets { 2.0 } else { cx.theme.spacing.s },
            radius: if desktop || self.border_color.is_some() {
                0.0
            } else {
                cx.theme.chrome_radius(ControlChromeCategory::SectionContainer, cx.theme.radii.xs, false)
            },
        };

        // 2. Content starts below the caption AND the border, plus padding_top.
        // The caption is centered on the border, so its bottom edge sits at
        // `rect.y + label_height`. Earlier we used `extra_above + border +
        // padding.top` (≈ label_height / 2 + half-border + padding), which
        // made the first child crowd the title — content started at roughly
        // the caption baseline. Take the larger of the caption bottom and
        // the border bottom, then add padding.
        let content_y = label_height.max(text_top + glyph_height).max(border_thickness) + padding.top;

        // 4. Derive inner constraints for content
        // CRITICAL: Always give child INFINITY height so it reports true intrinsic size.
        // GroupBox wraps to content - it should never constrain child height.
        // This fixes width-dependent height changes (FlowGrid rewrap during resize).
        let content_width = (constraints.max_width - padding.left - padding.right).max(0.0);
        // The stretched allocation must reach child Layout before it lays out
        // descendants; set_child_rect alone cannot resize their geometry.
        let inner_constraints = Constraints::new(if content_width.is_finite() { content_width } else { 0.0 }, content_width, 0.0, f32::INFINITY);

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
                cx.set_child_rect(child_id, RectF::new(padding.left, content_y + total, content_max_width, child_size.height));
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
        // Keep the neutral section rule thin; an explicit border retains its thickness.
        let scale = cx.scale_factor;
        let one_px = cx.one_px();
        let desktop = self.uses_recessed_appearance(cx.theme);
        let rule_height = if desktop {
            snap_to_physical(1.0, scale).max(one_px)
        } else if self.border_color.is_some() {
            (self.border_thickness * one_px).max(one_px)
        } else {
            one_px
        };
        let border_color = self.border_color.unwrap_or(cx.theme.colors.borders.default);
        let border_y = rect.y + self.legend.frame_center_y - rule_height * 0.5;

        // Snap the frame only; legend placement remains owned by Layout.
        let bx = snap_to_physical(rect.x, scale);
        let by = snap_to_physical(border_y, scale);
        let br = snap_to_physical(rect.right(), scale);
        let bb = snap_to_physical(rect.bottom(), scale);
        let bw = br - bx;
        let bh = bb - by;

        let panel_fill = self.background;

        let frame = RectF::new(bx, by, bw, bh);
        let corners = RoundedCorners::uniform(self.legend.radius);
        // Text keeps its Layout-owned position; only the thin rule snaps to pixels.
        let label_y = rect.y + self.legend.text_top_y;

        // Gap around label on top border (snapped to physical pixel grid)
        let right_limit = (br - rule_height).max(bx);
        let gap_start = crate::core::math::snap_to_physical(rect.x + self.legend.margin_left, scale).clamp(bx, right_limit);
        let full_gap_end = crate::core::math::snap_to_physical(rect.x + self.legend.margin_left + self.legend.width + 2.0 * self.legend.gap, scale);
        let gap_end = full_gap_end.clamp(gap_start, right_limit);
        let title_fits = full_gap_end <= right_limit;
        let label_x = if title_fits {
            (gap_start + gap_end - self.legend.width) * 0.5
        } else {
            gap_start + self.legend.gap
        };

        if self.legend.style.is_some() && !desktop {
            let (start, end) = if self.label.is_empty() { (bx, bx) } else { (gap_start, gap_end) };
            let recipe = cx.theme.recessed_group_box();
            paint_recessed_frame(cx, frame, start, end, &recipe);
        } else {
            if let Some(bg_color) = panel_fill {
                cx.scene.push_rounded_rect(frame, bg_color, corners, GROUPBOX_BACKGROUND_LAYER, cx.scene_key);
            }
            // Retain the caption opening without painting an eraser over the frame.
            let (start, end) = if desktop && self.label.is_empty() { (bx, bx) } else { (gap_start, gap_end) };
            for clip in frame_clips(frame, start, end, rule_height) {
                if clip.width > 0.0 && clip.height > 0.0 {
                    cx.scene.begin_clip(clip, None);
                    cx.scene.push_border_rounded_rect(frame, border_color, rule_height, corners, 4, cx.scene_key);
                    cx.scene.end_clip();
                }
            }
        }
        self.paint_legend(cx, rect, gap_start, gap_end, label_x, label_y, title_fits, panel_fill);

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
    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            icon::IconRegistry,
            scene::{SceneNode, TextNode},
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
    };

    struct PaintBounds {
        rect:       RectF,
        z_index:    ZIndex,
        is_outline: bool,
    }

    fn collect<'a>(nodes: &'a [SceneNode], texts: &mut Vec<&'a TextNode>, rects: &mut Vec<PaintBounds>) {
        for node in nodes {
            match node {
                SceneNode::Text(text) => texts.push(text),
                SceneNode::Rect(rect) => rects.push(PaintBounds {
                    rect:       rect.rect,
                    z_index:    rect.z_index,
                    is_outline: false,
                }),
                SceneNode::RoundedRect(rect) => rects.push(PaintBounds {
                    rect:       rect.rect,
                    z_index:    rect.z_index,
                    is_outline: false,
                }),
                SceneNode::BorderRect(rect) => rects.push(PaintBounds {
                    rect:       rect.rect,
                    z_index:    rect.z_index,
                    is_outline: true,
                }),
                SceneNode::RetainedFragment(fragment) => collect(&fragment.children, texts, rects),
                SceneNode::Clip(clip) => collect(&clip.children, texts, rects),
                SceneNode::Layer(layer) => collect(&layer.children, texts, rects),
                SceneNode::Scroll(scroll) => collect(&scroll.children, texts, rects),
                _ => {}
            }
        }
    }

    #[test]
    fn group_box_caption_is_above_its_opaque_chip() {
        let groupbox = GroupBox::empty("Visible group caption")
            .with_border(1.0, Color::WHITE)
            .with_background(Color::BLACK)
            .with_label_size(18.0);
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(groupbox), None, 0);
        let mut harness = RetainedSceneTestHarness::new();
        let mut text_engine = FontManagerTextEngine::new();
        let frame = harness.frame(&mut tree, root, Constraints::tight(Size::new(320.0, 96.0)), &Theme::dark(), &mut text_engine, &IconRegistry::new(&[]));

        let mut texts = Vec::new();
        let mut rects = Vec::new();
        collect(&frame.scene_root, &mut texts, &mut rects);
        let caption = texts
            .iter()
            .find(|text| text.text == "Visible group caption")
            .expect("groupbox must paint its caption");
        assert_eq!(caption.font_size, 18.0, "configured legend size must be effective");
        assert_eq!(caption.z_index, GROUPBOX_LABEL_TEXT_LAYER);
        let (fill, outline) = rects
            .iter()
            .filter(|rect| !rect.is_outline)
            .filter_map(|fill| {
                rects
                    .iter()
                    .find(|outline| outline.is_outline && outline.rect == fill.rect)
                    .map(|outline| (fill, outline))
            })
            .max_by_key(|(fill, _)| fill.z_index)
            .expect("legend must have an overlapping fill and outline");
        assert!(fill.z_index < outline.z_index && outline.z_index < caption.z_index, "legend fill, outline and caption require strict back-to-front order");
        assert!(rects.iter().all(|rect| rect.z_index < caption.z_index), "every groupbox fill and border must remain below its caption");
    }

    #[test]
    fn group_box_legend_centers_on_top_rule_and_bounds_long_titles() {
        use crate::{
            compositor::SurfaceId,
            core::text_engine::TextEngine,
            renderer::{custom_render_prepare::CustomRenderTargetSnapshot, pixel_coverage::PhysicalExtent},
            widgets::label::Label,
        };
        use std::sync::Arc;

        for theme in [Theme::light(), Theme::dark()] {
            for scale in [1.0, 1.5] {
                for flat in [false, true] {
                    let recessed = !flat;
                    for (title, width, padding) in [
                        ("Calibration", 320.0, None),
                        ("Long acquisition configuration legend", 96.0, None),
                        ("Calibration", 320.0, Some(0.0)),
                        ("Long acquisition configuration legend", 96.0, Some(0.0)),
                    ] {
                        let mut group = GroupBox::empty(title);
                        if let Some(padding) = padding {
                            group = group.with_padding(padding);
                        }
                        if flat {
                            group = group.with_border(3.0, Color::WHITE);
                        }
                        let mut tree = WidgetTree::new();
                        let root = tree.create_root(Box::new(group), None, 0);
                        let child = tree.add_child(root, Box::new(Label::new("Body")), None, 0);
                        let owner = tree.widget_id_for_node(root).unwrap();
                        let child_owner = tree.widget_id_for_node(child).unwrap();
                        let mut harness = RetainedSceneTestHarness::new();
                        let mut text_engine = FontManagerTextEngine::new();
                        let constraints = Constraints::tight(Size::new(width, 96.0));
                        let target = CustomRenderTargetSnapshot::new(
                            SurfaceId::test_id(1),
                            PhysicalExtent {
                                width:  (width * scale) as u32,
                                height: (96.0 * scale) as u32,
                            },
                            scale,
                        )
                        .unwrap();
                        let icons = IconRegistry::new(&[]);
                        let frame = harness.frame_with_custom_render_target(&mut tree, root, constraints, &theme, &mut text_engine, &icons, target);
                        assert!(frame.scene_built);
                        let local = harness.local_fragment(owner).unwrap();
                        let child_local = harness.local_fragment(child_owner).unwrap();
                        let mut texts = Vec::new();
                        let mut rects = Vec::new();
                        collect(&local, &mut texts, &mut rects);
                        let desktop = theme.is_dark() && recessed;
                        let display = if desktop { title.to_ascii_uppercase() } else { title.to_owned() };
                        let caption = texts.iter().find(|text| text.text == display).unwrap();
                        let chip = rects.iter().find(|rect| rect.z_index == 5).map(|rect| rect.rect);
                        let rule_height = if desktop {
                            scale.round() / scale
                        } else if flat {
                            3.0 / scale
                        } else {
                            1.0 / scale
                        };
                        let top = if desktop {
                            assert_eq!(caption.font_size, 11.0);
                            assert_eq!(caption.color, Color::from_hex(0xc3c6c9).into());
                            assert!(chip.is_none());
                            assert!(rects.iter().all(|rect| rect.is_outline && rect.z_index == 4));
                            let borders: Vec<_> = local
                                .iter()
                                .filter_map(|node| {
                                    let SceneNode::Clip(clip) = node else { return None };
                                    let [SceneNode::BorderRect(border)] = clip.children.as_slice() else { return None };
                                    assert_eq!(border.border_width, rule_height);
                                    assert_eq!(border.radius, 0.0);
                                    Some((clip.rect, border.rect))
                                })
                                .collect();
                            assert_eq!(borders.len(), if padding == Some(0.0) { 2 } else { 3 });
                            for (clip, border) in &borders {
                                if clip.x < caption.position.x && clip.right() > caption.position.x {
                                    assert!((clip.y - border.y - rule_height).abs() < 0.001);
                                }
                            }
                            borders[0].1.y
                        } else if recessed {
                            assert!(chip.is_none());
                            assert_eq!(rects.len(), 1, "only the recessed opaque body");
                            assert_eq!(rects[0].z_index, GROUPBOX_BACKGROUND_LAYER);
                            let bands: Vec<_> = local
                                .iter()
                                .filter_map(|node| {
                                    let SceneNode::Clip(clip) = node else { return None };
                                    let [SceneNode::Path(path)] = clip.children.as_slice() else { return None };
                                    let gradient = path.gradient.as_ref().unwrap();
                                    assert_eq!(path.z_index, GROUPBOX_BACKGROUND_LAYER);
                                    Some((clip.rect, gradient.mapping_rect()))
                                })
                                .collect();
                            assert!(bands.len() >= 4);
                            let top = bands.iter().map(|(_, rect)| rect.y).min_by(f32::total_cmp).unwrap();
                            assert!(bands.iter().any(|(_, rect)| (rect.y - top - 1.0 / scale).abs() < 0.001));
                            for (clip, band) in bands {
                                if clip.x < caption.position.x && clip.right() > caption.position.x {
                                    assert!(clip.y + 0.001 >= band.y + 1.0 / scale);
                                }
                            }
                            top
                        } else {
                            rects
                                .iter()
                                .filter(|rect| rect.z_index == 4)
                                .map(|rect| rect.rect.y)
                                .min_by(f32::total_cmp)
                                .unwrap()
                        };
                        let style = TextStyle {
                            font_size: caption.font_size,
                            weight: FontWeight::Medium,
                            ..TextStyle::default()
                        };
                        let (metrics, text_width) = if theme.is_dark() {
                            assert_eq!(caption.binding.as_ref().unwrap().face().weight(), FontWeight::SemiBold);
                            let font = if desktop {
                                theme.desktop_section_font(11.0)
                            } else {
                                theme.ui_text(14.0, DesktopFont::SemiBold)
                            };
                            let run = font.try_shape_desktop(&mut text_engine, &display).unwrap();
                            assert_eq!(run.binding.as_ref(), caption.binding.as_ref());
                            (run.metrics(), run.width)
                        } else {
                            let request = recessed.then_some(&style);
                            let metrics = text_engine.metrics_styled(request, caption.font_size).unwrap();
                            let width = text_engine.shape_styled(title, request, caption.font_size).unwrap().width;
                            (metrics, width)
                        };
                        if recessed && !theme.is_dark() {
                            assert_eq!(caption.binding.as_ref().unwrap().face().weight(), FontWeight::Medium);
                        }
                        let glyph_center = caption.position.y + (metrics.ascent + metrics.descent) * 0.5;
                        assert!((glyph_center - top - rule_height * 0.5).abs() <= 0.5 / scale + 0.001);
                        if let Some(chip) = chip {
                            assert!(chip.y <= glyph_center && chip.bottom() >= glyph_center);
                        }
                        let bounds = tree.get_absolute_paint_rect(root).unwrap();
                        assert!(caption.position.y >= bounds.y - 0.001);
                        if let Some(chip) = chip {
                            assert!(chip.x >= bounds.x && chip.right() <= bounds.right());
                            assert!(chip.y >= bounds.y && chip.bottom() <= bounds.bottom());
                        }
                        let clip = local
                            .iter()
                            .find_map(|node| {
                                let SceneNode::Clip(clip) = node else {
                                    return None;
                                };
                                clip.children
                                    .iter()
                                    .any(|node| matches!(node, SceneNode::Text(text) if text.text == display))
                                    .then_some(clip.rect)
                            })
                            .expect("caption has a local clip");
                        assert!(clip.x >= bounds.x && clip.right() < bounds.right());
                        if title == "Calibration" {
                            assert!(caption.position.x + text_width <= clip.right() + 0.001);
                            let left_gap = caption.position.x - clip.x;
                            let right_gap = clip.right() - caption.position.x - text_width;
                            assert!((left_gap - right_gap).abs() < 0.001);
                            assert!(left_gap > 0.0);
                        } else {
                            assert!(text_width > clip.width);
                            if let Some(chip) = chip {
                                assert!(clip.right() < chip.right());
                                assert!(caption.position.x >= chip.x);
                            }
                        }
                        for border in rects.iter().filter(|rect| rect.z_index == 4) {
                            assert!(border.rect.width >= 0.0 && border.rect.height >= 0.0);
                            assert!(border.rect.x >= bounds.x && border.rect.right() <= bounds.right() + 0.001);
                            assert!((border.rect.y * scale - (border.rect.y * scale).round()).abs() < 0.001);
                        }
                        let body = tree.get_absolute_paint_rect(child).unwrap();
                        assert!(body.y >= caption.position.y + metrics.ascent + metrics.descent);
                        let node = tree.node(root).unwrap();
                        assert!(!node.widget.hit_testable() && !node.widget.focusable());
                        let laid_out = node.widget.as_any().downcast_ref::<GroupBox>().unwrap();
                        assert_eq!(laid_out.label, title);
                        assert!((caption.position.y - bounds.y - laid_out.legend.text_top_y).abs() < 0.001);
                        assert!((glyph_center - bounds.y - laid_out.legend.frame_center_y).abs() < 0.001);
                        let unchanged = harness.frame_with_custom_render_target(&mut tree, root, constraints, &theme, &mut text_engine, &icons, target);
                        assert!(!unchanged.scene_built);
                        assert!(Arc::ptr_eq(&local, &harness.local_fragment(owner).unwrap()));
                        assert!(Arc::ptr_eq(&child_local, &harness.local_fragment(child_owner).unwrap()));
                        assert_eq!(tree.widget_id_for_node(root), Some(owner));
                    }
                }
            }
        }
    }

    #[test]
    fn group_box_title_change_refreshes_legend_and_reuses_unchanged_content() {
        use crate::widgets::label::Label;
        use std::sync::Arc;

        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(GroupBox::empty("Before")), None, 0);
        let child = tree.add_child(root, Box::new(Label::new("Unchanged content")), None, 0);
        let owner = tree.widget_id_for_node(root).unwrap();
        let child_owner = tree.widget_id_for_node(child).unwrap();
        let mut harness = RetainedSceneTestHarness::new();
        let mut text = FontManagerTextEngine::new();
        let theme = Theme::light();
        let icons = IconRegistry::new(&[]);
        let constraints = Constraints::tight(Size::new(320.0, 96.0));
        harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
        let first = harness.local_fragment(owner).unwrap();
        let child_first = harness.local_fragment(child_owner).unwrap();
        let child_rect = tree.get_absolute_paint_rect(child).unwrap();
        tree.node_mut(root).unwrap().widget.as_any_mut().downcast_mut::<GroupBox>().unwrap().label = "After a longer title".into();
        tree.mark_layout_dirty(root);
        let changed = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
        assert!(changed.scene_built);
        let successor = harness.local_fragment(owner).unwrap();
        assert!(!Arc::ptr_eq(&first, &successor));
        let mut texts = Vec::new();
        let mut rects = Vec::new();
        collect(&successor, &mut texts, &mut rects);
        assert!(texts.iter().any(|text| text.text == "After a longer title"));
        assert!(!texts.iter().any(|text| text.text == "Before"));
        assert!(Arc::ptr_eq(&child_first, &harness.local_fragment(child_owner).unwrap()));
        assert_eq!(tree.get_absolute_paint_rect(child), Some(child_rect));
        let unchanged = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
        assert!(!unchanged.scene_built);
        assert!(Arc::ptr_eq(&successor, &harness.local_fragment(owner).unwrap()));
        assert_eq!(tree.widget_id_for_node(root), Some(owner));
        assert_eq!(tree.widget_id_for_node(child), Some(child_owner));
    }

    #[test]
    fn group_box_flow_grid_keeps_fixed_item_height_when_wrapping() {
        use crate::{
            core::event::{InteractionDomains, WindowId},
            widgets::{button::Button, container::Container, flow_grid::FlowGrid, label::Label},
        };

        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(GroupBox::empty("Grid A")), None, 0);
        let grid = tree.add_child(root, Box::new(FlowGrid::new(80.0).with_spacing(4.0)), None, 0);
        let mut items = Vec::new();
        for index in 1..=6 {
            let item = tree.add_child(grid, Box::new(Container::empty()), None, 0);
            let button = tree.add_child(item, Box::new(Label::new("placeholder")), None, 0);
            let label = tree.add_child(button, Box::new(Label::new(format!("A{index}")).with_size(11.0)), None, 0);
            tree.replace_widget_only(button, Box::new(Button::new(label).with_padding(6.0)));
            tree.replace_widget_only(item, Box::new(Container::new(button, 0.0).with_height(32.0)));
            items.push(item);
        }

        let mut harness = RetainedSceneTestHarness::new();
        let mut text = FontManagerTextEngine::new();
        let theme = Theme::dark();
        let icons = IconRegistry::new(&[]);
        let domains = InteractionDomains::new();
        for (width, wraps) in [(600.0, false), (220.0, true)] {
            harness.frame_with_appearance(&mut tree, root, Constraints::loose(Size::new(width, 320.0)), &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            for &item in &items {
                assert!((tree.get_rect(item).unwrap().height - 32.0).abs() <= 0.1);
            }
            let first = tree.get_rect(items[0]).unwrap();
            let last = tree.get_rect(items[items.len() - 1]).unwrap();
            assert_eq!(last.y > first.y, wraps, "grid width {width}");
        }
    }
}
