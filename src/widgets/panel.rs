// SPEC-HAL-011: Panel (Framed / Bordered Container)

use crate::core::widget_tree::shared_surfaces::{PanelContact, decoration_regions};
use std::cell::RefCell;

use crate::{
    core::{
        event::{Event, EventPhase},
        layout::{Borders, Constraints, CornerRadius, LayoutResult, Margins, Padding, compute_box_model, shrink_constraints},
        math::{RectF, Size},
        paint::{Color, LAYER_CONTENT, RoundedCorners, ShadowMode, ZIndex},
        text_engine::UiText,
        theme::{RadiusSpec, Theme},
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    platform::font_manager::DesktopFont,
    utils::id::WidgetInternalId,
};

const PANEL_TITLE_TEXT_LAYER: ZIndex = LAYER_CONTENT + 3;
const PANEL_SHADOW_BLUR: f32 = 10.0;
const PANEL_SHADOW_Y: f32 = 2.0;
const TITLE_INSET: f32 = 12.0;

pub(crate) fn heading_size(theme: &Theme) -> f32 {
    theme.typography.font_size + 2.0
}

struct PanelHeading {
    font:        UiText,
    lines:       Vec<String>,
    line_height: f32,
    height:      f32,
}

/// Frames one tree-owned child with instance-owned margin, padding, and border insets.
///
/// Layout uses the stored insets. A title reserves space above the child for
/// a measured desktop heading band. The panel itself
/// is noninteractive.
pub struct Panel {
    id: WidgetInternalId,

    /// Existing child in the owning tree; construction does not mount it.
    pub child: NodeId,

    /// Logical outer insets, also excluded from the painted panel surface.
    pub margin: Margins,

    /// Instance-owned logical padding between the border and child content.
    pub padding: Padding,

    /// Instance-owned layout border widths and explicit plain-frame color.
    ///
    /// Painted frame thickness comes from the theme, not these layout widths.
    pub border: Borders,

    /// Optional authored face corners. The stock surface is square in both palettes.
    /// Uniform corners also define the optional decorative drop shadow; unequal
    /// legacy corners retain their face without a shadow.
    pub radius: CornerRadius,

    /// Explicit fill, or a theme surface when `None`: `surfaces.card` when titled,
    /// `surfaces.base0` for unframed flush panels, and `surfaces.level1` for
    /// ordinary stock panels in both palettes. A customized `surfaces.content`
    /// replaces that last stock surface.
    pub background: Option<Color>,

    /// Optional visual title. It reserves a heading and separator above the child.
    pub title: Option<String>,

    surface_contacts: RefCell<Option<Box<[Option<PanelContact>; 2]>>>,
    theme_border:     bool,
    explicit_border:  bool,
    explicit_radius:  bool,
    drop_shadow:      bool,
    default_radius:   f32,
    heading:          Option<PanelHeading>,
}

impl Panel {
    /// Creates a plain panel around an existing tree-owned child.
    ///
    /// Defaults are zero margin, 8 logical units of padding, a 1-unit transparent
    /// layout border, stored 6-unit corner radii, and no title or explicit fill.
    /// Painted face radius and frame thickness remain theme-resolved. Both
    /// palettes are flat unless a drop shadow is explicitly enabled.
    pub fn new(child: NodeId) -> Self {
        Self {
            id: WidgetInternalId::new(),
            child,
            margin: Margins::zero(),
            // Instance default; read directly in layout() — NOT theme-synced (INV-GEOM-SYNC-PANEL)
            padding: Padding::all(8.0),
            // Instance default; read directly in layout() — NOT theme-synced (INV-GEOM-SYNC-PANEL)
            border: Borders::new(1.0, Color::TRANSPARENT),
            // Stored corners; stock defaults resolve through the live theme.
            radius: CornerRadius::all(6.0),
            background: None, // Default: resolved dynamically in paint()
            title: None,
            surface_contacts: RefCell::new(None),
            theme_border: false,
            explicit_border: false,
            explicit_radius: false,
            drop_shadow: false,
            default_radius: 6.0,
            heading: None,
        }
    }

    /// Creates a titled card with zero margin and 12 logical units of padding.
    ///
    /// The layout border is 1 unit. Both stock palettes keep the flat surface
    /// and heading band unless decorative relief is explicitly requested.
    pub fn card(child: NodeId, title: &str) -> Self {
        Self {
            id: WidgetInternalId::new(),
            child,
            margin: Margins::zero(),
            padding: Padding::all(12.0),
            border: Borders::new(1.0, Color::TRANSPARENT),
            radius: CornerRadius::all(4.0),
            background: None,
            title: Some(title.to_string()),
            surface_contacts: RefCell::new(None),
            theme_border: false,
            explicit_border: false,
            explicit_radius: false,
            drop_shadow: false,
            default_radius: 4.0,
            heading: None,
        }
    }

    /// Sets equal logical outer insets for layout and the painted surface.
    pub fn with_margin(mut self, margin: f32) -> Self {
        self.margin = Margins::all(margin);
        self
    }

    /// Sets equal instance-owned logical padding around the child content.
    pub fn with_padding(mut self, padding: f32) -> Self {
        self.padding = Padding::all(padding);
        self
    }

    /// Sets equal layout border widths and an explicit frame color.
    ///
    /// This disables theme color selection. The theme supplies the stroke
    /// thickness for a visible frame.
    pub fn with_border(mut self, color: Color, width: f32) -> Self {
        self.border = Borders::new(width, color);
        self.theme_border = false;
        self.explicit_border = true;
        self
    }

    /// Resolve a plain frame's paint color from the current theme's ordinary
    /// border role. This does not change the instance's layout border width.
    pub fn with_theme_border(mut self) -> Self {
        self.theme_border = true;
        self
    }

    pub(crate) fn surface_border(&self, theme: &Theme) -> Color {
        if self.theme_border {
            if self.background.is_none() && theme.colors.borders.default == theme.stock_material_colors().borders.default {
                return theme.colors.borders.strong;
            }
            return theme.colors.borders.default;
        }
        if self.border.width.horizontal() == 0.0 && self.border.width.vertical() == 0.0 {
            return Color::TRANSPARENT;
        }
        if self.title.is_some() && !self.explicit_border && self.border == Borders::new(1.0, Color::TRANSPARENT) {
            return theme.colors.borders.strong;
        }
        self.border.color
    }

    /// Sets equal authored corners for the face and optional drop shadow.
    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = CornerRadius::all(radius);
        self.explicit_radius = true;
        self
    }

    /// Enables or disables the existing decorative drop shadow at construction.
    ///
    /// Panels are flat by default. This changes only decoration, retaining the
    /// resolved uniform surface corners, shared contact cuts and ordinary parent
    /// clip. The existing shadow path supports one radius; unequal legacy face
    /// corners keep their shape and do not receive an approximated shadow.
    pub fn with_drop_shadow(mut self, enabled: bool) -> Self {
        self.drop_shadow = enabled;
        self
    }

    /// Overrides the theme-selected surface fill for either plain or card mode.
    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Sets painted title chrome and selects card treatment, reserving its title strip.
    ///
    /// The title is not a child control and has no independent input behavior.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub(crate) fn set_surface_contact(&self, slot: usize, contact: Option<PanelContact>) -> bool {
        let mut current = self.surface_contacts.borrow_mut();
        if current.as_ref().and_then(|c| c[slot]) == contact {
            return false;
        }
        current.get_or_insert_with(|| Box::new([None; 2]))[slot] = contact;
        if current.as_ref().unwrap().iter().all(Option::is_none) {
            *current = None
        }
        true
    }
    pub(crate) fn surface_rect(&self, rect: RectF) -> RectF {
        RectF::new(rect.x + self.margin.left, rect.y + self.margin.top, rect.width - self.margin.horizontal(), rect.height - self.margin.vertical())
    }
    pub(crate) fn shadow_reach(&self, theme: &Theme) -> f32 {
        if self.drop_shadow_radius(self.desktop_corners(theme)).is_some() {
            PANEL_SHADOW_BLUR + PANEL_SHADOW_Y
        } else {
            0.0
        }
    }

    fn drop_shadow_radius(&self, corners: RoundedCorners) -> Option<f32> {
        if self.drop_shadow { corners.uniform_radius() } else { None }
    }

    pub(crate) fn top_contact_fill(&self, theme: &Theme) -> Color {
        if self.heading.is_some() { theme.colors.surfaces.level3 } else { self.surface_fill(theme) }
    }

    pub(crate) fn surface_fill(&self, theme: &Theme) -> Color {
        self.background.unwrap_or_else(|| {
            if self.title.is_some() {
                theme.colors.surfaces.card
            } else if self.padding.horizontal() == 0.0
                && self.padding.vertical() == 0.0
                && self.border.width.horizontal() == 0.0
                && self.border.width.vertical() == 0.0
                && !self.theme_border
            {
                theme.colors.surfaces.base0
            } else if theme.colors.surfaces.content == theme.stock_material_colors().surfaces.content {
                theme.colors.surfaces.level1
            } else {
                theme.colors.surfaces.content
            }
        })
    }

    fn desktop_corners(&self, theme: &Theme) -> RoundedCorners {
        if self.explicit_radius || self.radius != CornerRadius::all(self.default_radius) {
            let r = self.radius;
            RoundedCorners::new(r.top_left, r.top_right, r.bottom_left, r.bottom_right)
        } else {
            let radius = theme.radii.l;
            RoundedCorners::uniform(if radius == RadiusSpec::default().l { 0.0 } else { radius })
        }
    }

    fn paint_desktop_heading(&self, cx: &mut PaintContext, panel: RectF, heading: &PanelHeading, corners: RoundedCorners, frame_width: f32) {
        let edge = frame_width.max(0.0).min(panel.width.min(panel.height) * 0.5);
        let band = RectF::new(panel.x + edge, panel.y + edge, panel.width - 2.0 * edge, (heading.height - edge).min(panel.height - 2.0 * edge));
        if band.width <= 0.0 || band.height <= 0.0 {
            return;
        }
        cx.scene.begin_clip(panel, Some(corners));
        cx.scene.push_rect(band, cx.theme.colors.surfaces.level3, 3, None);
        let rule = cx.one_px().min(band.height);
        cx.scene
            .push_rect(RectF::new(band.x, band.bottom() - rule, band.width, rule), cx.theme.colors.borders.default, 4, None);
        let inset = TITLE_INSET.min(band.width * 0.5);
        let top = panel.y + ((heading.height - heading.lines.len() as f32 * heading.line_height) * 0.5).max(0.0);
        cx.scene
            .begin_clip(RectF::new(band.x + inset, band.y, (band.width - 2.0 * inset).max(0.0), band.height - rule), None);
        for (index, line) in heading.lines.iter().enumerate() {
            let run = heading.font.shape(cx.text_engine, line);
            cx.text_engine.draw(
                &run,
                band.x + inset,
                top + index as f32 * heading.line_height,
                cx.theme.colors.typography.primary,
                PANEL_TITLE_TEXT_LAYER,
                cx.scene,
            );
        }
        cx.scene.end_clip();
        cx.scene.end_clip();
    }
}

impl WidgetDowncast for Panel {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Panel {
    fn theme_change_requires_layout(&self, previous: &crate::core::theme::Theme, next: &crate::core::theme::Theme) -> bool {
        !previous.same_control_metrics(next)
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        // INV-GEOM-SYNC-PANEL: Panel padding and border are instance-owned —
        // set via with_padding / with_border (constructor defaults below) and
        // read directly here, NOT theme-synced. A consumer must be able to zero
        // the container inset (e.g. full-bleed root). See SPEC-HAL-096B §4.4.
        let padding = self.padding;
        let border = self.border;

        let mut heading_width = 0.0_f32;
        self.heading = self.title.as_deref().map(|title| {
            let font = cx.theme.ui_text(heading_size(cx.theme), DesktopFont::SemiBold);
            let width = (constraints.max_width - self.margin.horizontal() - border.width.horizontal() - 2.0 * TITLE_INSET).max(0.0);
            let lines = font.wrap(cx.text_engine, title, width);
            for line in &lines {
                heading_width = heading_width.max(font.measure(cx.text_engine, line).0);
            }
            heading_width += 2.0 * TITLE_INSET + self.margin.horizontal() + border.width.horizontal();
            let line_height = font.measure(cx.text_engine, "Ag").1;
            let height = (lines.len() as f32 * line_height + 6.0).max(30.0);
            PanelHeading {
                font,
                lines,
                line_height,
                height,
            }
        });

        // SPEC-HAL-010: Use canonical box model and reserve the actual heading.
        let mut child_constraints = shrink_constraints(constraints, self.margin, border, padding);
        let title_height = self.heading.as_ref().map_or_else(
            || if self.title.is_some() { cx.theme.typography.font_size + 8.0 } else { 0.0 },
            |heading| heading.height.min(child_constraints.max_height),
        );
        if let Some(heading) = self.heading.as_mut() {
            heading.height = title_height;
        }
        // Reduce vertical room available to the child by the title strip.
        child_constraints.max_height = (child_constraints.max_height - title_height).max(0.0);
        child_constraints.min_height = (child_constraints.min_height - title_height).max(0.0);

        // SPEC-HAL-026 §8: descend via cx.layout_child. Engine handles
        // dirty-bit clear, pre_layout, deferred_wiring, current_node,
        // cached_size, last_constraints, layout_epoch. Missing-child
        // structural corruption surfaces as the engine's INV-ZERO-2 panic.
        let child_size = cx.layout_child(self.child, child_constraints);

        // SPEC-HAL-010: Compute box model and position child
        let box_model = compute_box_model(child_size, self.margin, border, padding);
        let new_rect = RectF::new(box_model.content_offset.0, box_model.content_offset.1 + title_height, child_size.width, child_size.height);
        cx.set_child_rect(self.child, new_rect);

        // SPEC-HAL-010: Final size from box model
        // SPEC-HAL-086 Stage 2: Return LayoutResult (no overflow)
        let mut size = compute_box_model(child_size, self.margin, border, padding).size;
        // Title strip lives inside the content rect; add it back to the total.
        size.height += title_height;
        if self.heading.is_some() {
            size = constraints.constrain(Size::new(size.width.max(heading_width), size.height));
        }
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Explicit corners take precedence over the live theme's stock geometry.
        let border_width = cx.theme.borders.b1;

        // SPEC-HAL-010: Paint uses rect from traversal
        // Apply margin inset to get visual panel rect
        let panel_rect =
            RectF::new(rect.x + self.margin.left, rect.y + self.margin.top, rect.width - self.margin.horizontal(), rect.height - self.margin.vertical());

        let bg_color = self.surface_fill(cx.theme);
        let corners = self.desktop_corners(cx.theme);
        let shadow_radius = self.drop_shadow_radius(corners);
        let shadow = shadow_radius.is_some();
        if let Some(radius) = shadow_radius.filter(|_| self.surface_contacts.borrow().is_none()) {
            cx.scene.push_shadow(
                panel_rect,
                radius,
                ShadowMode::Drop,
                (0.0, PANEL_SHADOW_Y),
                0.0,
                PANEL_SHADOW_BLUR,
                Color::from_linear(0.0, 0.0, 0.0, 0.10),
                0,
                None,
            );
        }

        // Plain Panels honor the constructor-set border color.
        let border_color = self.surface_border(cx.theme);

        // No focus, no hover for Panel (pure chrome)
        let desktop_edge = if border_color.a > 0.0 && (self.theme_border || self.border.width.horizontal() > 0.0 || self.border.width.vertical() > 0.0) {
            border_width
        } else {
            0.0
        };
        let paint_surface = |cx: &mut PaintContext| {
            cx.scene.push_rounded_rect(panel_rect, bg_color, corners, u32::from(shadow), None);
            if desktop_edge > 0.0 {
                cx.scene
                    .push_border_rounded_rect(panel_rect, border_color, desktop_edge, corners, 1 + u32::from(shadow), None);
            }
        };

        // Flat fill/edge use 0/1. Explicit relief uses shadow/fill/edge at 0/1/2.
        // The recipe's closed child order and inset allocation keep content above
        // the face and disjoint from the edge. PM-007 never relies on batch ties.
        if let Some(contacts) = self.surface_contacts.borrow().as_ref() {
            // A declared cut omits the original commands; it is not a later
            // colored cover over already sealed border or shadow pixels.
            let reach = self.shadow_reach(cx.theme);
            let bounds = RectF::new(panel_rect.x - reach, panel_rect.y - reach, panel_rect.width + 2.0 * reach, panel_rect.height + 2.0 * reach);
            let (allowed, omitted) = decoration_regions(bounds, contacts);
            for region in allowed.iter() {
                cx.scene.begin_clip(region, None);
                if let Some(radius) = shadow_radius {
                    cx.scene.push_shadow(
                        panel_rect,
                        radius,
                        ShadowMode::Drop,
                        (0.0, PANEL_SHADOW_Y),
                        0.0,
                        PANEL_SHADOW_BLUR,
                        Color::from_linear(0.0, 0.0, 0.0, 0.10),
                        0,
                        None,
                    );
                }
                paint_surface(cx);
                cx.scene.end_clip();
            }
            for region in omitted.iter().filter_map(|r| r.intersection(&panel_rect)) {
                let mut remaining = crate::core::widget_tree::shared_surfaces::Rects::default();
                remaining.add(region);
                for contact in contacts.iter().rev().flatten() {
                    for cut in contact.cuts.iter() {
                        for part in remaining.iter().filter_map(|r| r.intersection(&cut)) {
                            cx.scene.push_rect(part, contact.fill, 0, None);
                        }
                        remaining.subtract(cut);
                    }
                }
            }
            for contact in contacts.iter().flatten() {
                for r in contact.gutter.iter() {
                    cx.scene.push_rect(r, contact.fill, 0, None);
                }
                for r in contact.separators.iter() {
                    cx.scene.push_rect(r, contact.separator_color, 1, None);
                }
            }
        } else {
            paint_surface(cx);
        }

        if let Some(heading) = &self.heading {
            self.paint_desktop_heading(cx, panel_rect, heading, corners, desktop_edge);
        } else if let Some(ref title) = self.title {
            let font_size = cx.theme.typography.font_size;
            let title_height = font_size + 8.0;
            let title_x = panel_rect.x + border_width + self.padding.left;
            let title_y = panel_rect.y + border_width + 4.0;
            let title_run = cx.theme.ui_text(font_size, DesktopFont::SemiBold).shape(cx.text_engine, title);
            cx.text_engine
                .draw(&title_run, title_x, title_y, cx.theme.colors.typography.primary, PANEL_TITLE_TEXT_LAYER, cx.scene);

            let sep_x = panel_rect.x + border_width;
            let sep_y = panel_rect.y + border_width + title_height;
            let sep_w = (panel_rect.width - 2.0 * border_width).max(0.0);
            cx.scene
                .push_rect(RectF::new(sep_x, sep_y, sep_w, 1.0), cx.theme.colors.borders.subtle, 4, None);
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        // SPEC-HAL-011: Transparent, does not intercept events
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "Panel"
    }
}
