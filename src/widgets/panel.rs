// SPEC-HAL-011: Panel (Framed / Bordered Container)

use crate::core::widget_tree::shared_surfaces::{PanelContact, decoration_regions};
use std::cell::RefCell;

use crate::{
    core::{
        event::{Event, EventPhase},
        layout::{Borders, Constraints, CornerRadius, LayoutResult, Margins, Padding, compute_box_model, shrink_constraints},
        math::RectF,
        paint::{Color, LAYER_CONTENT, ShadowMode, ZIndex},
        style::{BorderStyle, DecorationStack, DecorationState},
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    platform::font_manager::DesktopFont,
    utils::id::WidgetInternalId,
};

const PANEL_TITLE_TEXT_LAYER: ZIndex = LAYER_CONTENT + 3;
const PANEL_SHADOW_BLUR: f32 = 10.0;
const PANEL_SHADOW_Y: f32 = 2.0;

/// Frames one tree-owned child with instance-owned margin, padding, and border insets.
///
/// Layout uses the stored insets. Paint separately resolves the face radius and
/// frame thickness from the theme, and the fill and frame color from the current
/// panel configuration. A title selects the elevated card path and reserves a
/// strip above the child. The panel itself is noninteractive.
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

    /// Stored corner data whose top-left radius is used by the card shadow.
    ///
    /// The painted face and frame use the theme's large radius instead.
    pub radius: CornerRadius,

    /// Explicit fill, or a theme surface when `None`: `surfaces.card` when titled,
    /// `surfaces.base0` for plain panels with zero padding and layout border widths,
    /// and `surfaces.content` for other plain panels.
    pub background: Option<Color>,

    /// Optional title rendered as painted chrome at the top of the content
    /// area, with a 1-logical-unit separator below. Purely visual — not a child widget.
    /// Presence also selects card fill/shadow treatment and reserves a title strip.
    pub title: Option<String>,

    surface_contacts: RefCell<Option<Box<[Option<PanelContact>; 2]>>>,
    theme_border:     bool,
}

impl Panel {
    /// Creates a plain panel around an existing tree-owned child.
    ///
    /// Defaults are zero margin, 8 logical units of padding, a 1-unit transparent
    /// layout border, stored 6-unit corner radii, and no title or explicit fill.
    /// Painted face radius and frame thickness remain theme-resolved.
    pub fn new(child: NodeId) -> Self {
        Self {
            id: WidgetInternalId::new(),
            child,
            margin: Margins::zero(),
            // Instance default; read directly in layout() — NOT theme-synced (INV-GEOM-SYNC-PANEL)
            padding: Padding::all(8.0),
            // Instance default; read directly in layout() — NOT theme-synced (INV-GEOM-SYNC-PANEL)
            border: Borders::new(1.0, Color::TRANSPARENT),
            // Stored shadow radius; paint resolves the face radius from the theme.
            radius: CornerRadius::all(6.0),
            background: None, // Default: resolved dynamically in paint()
            title: None,
            surface_contacts: RefCell::new(None),
            theme_border: false,
        }
    }

    /// Creates a titled card with zero margin and 12 logical units of padding.
    ///
    /// The layout border is 1 unit and transparent. Stored shadow corner radii
    /// start at 4 units. Stock Dark uses a physical rim. Light uses elevation
    /// with a transparent frame. The theme supplies the face radius and fill.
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

    /// Sets equal layout border widths and the explicit plain-frame color.
    ///
    /// This disables theme color selection. Painted frame thickness remains
    /// theme-owned. A titled card keeps its separate surface treatment.
    pub fn with_border(mut self, color: Color, width: f32) -> Self {
        self.border = Borders::new(width, color);
        self.theme_border = false;
        self
    }

    /// Resolve a plain frame's paint color from the current theme's ordinary
    /// border role. This does not change the instance's layout border width.
    pub fn with_theme_border(mut self) -> Self {
        self.theme_border = true;
        self
    }

    fn graphite_card(&self, theme: &crate::core::theme::Theme) -> bool {
        self.title.is_some() && self.background.is_none() && theme.is_dark() && theme.colors.surfaces.card == theme.stock_material_colors().surfaces.card
    }

    pub(crate) fn surface_border(&self, theme: &crate::core::theme::Theme) -> Color {
        if self.title.is_some() {
            // Contact preparation and local decoration must agree on the same
            // exposed rim (SPEC-HAL-012 INV-012-GRAPHITE-RELIEF).
            if self.graphite_card(theme) { theme.colors.borders.strong } else { Color::TRANSPARENT }
        } else if self.theme_border {
            // A plain zero-inset panel may share the canvas color. Keep its
            // upper edge legible at a tab contact (SPEC-HAL-012 INV-012-GRAPHITE-RELIEF).
            if theme.is_dark() && self.background.is_none() && theme.colors.borders.default == theme.stock_material_colors().borders.default {
                return theme.colors.borders.strong;
            }
            theme.colors.borders.default
        } else {
            self.border.color
        }
    }

    /// Sets equal stored corner radii, including the radius used by the card shadow.
    ///
    /// The painted face and frame continue to use the theme's large radius.
    pub fn with_radius(mut self, radius: f32) -> Self {
        self.radius = CornerRadius::all(radius);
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
    pub(crate) fn shadow_reach(&self) -> f32 {
        if self.title.is_some() { 3.0 * PANEL_SHADOW_BLUR + 2.0 * PANEL_SHADOW_Y.abs() } else { 0.0 }
    }
    pub(crate) fn surface_fill(&self, theme: &crate::core::theme::Theme) -> Color {
        self.background.unwrap_or_else(|| {
            if self.title.is_some() {
                theme.colors.surfaces.card
            } else if self.padding.horizontal() == 0.0
                && self.padding.vertical() == 0.0
                && self.border.width.horizontal() == 0.0
                && self.border.width.vertical() == 0.0
            {
                theme.colors.surfaces.base0
            } else {
                theme.colors.surfaces.content
            }
        })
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
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        // INV-GEOM-SYNC-PANEL: Panel padding and border are instance-owned —
        // set via with_padding / with_border (constructor defaults below) and
        // read directly here, NOT theme-synced. A consumer must be able to zero
        // the container inset (e.g. full-bleed root). See SPEC-HAL-096B §4.4.
        let padding = self.padding;
        let border = self.border;

        // Title occupies vertical space at the top of the content area when present.
        let title_height = if self.title.is_some() { cx.theme.typography.font_size + 8.0 } else { 0.0 };

        // SPEC-HAL-010: Use canonical box model
        let mut child_constraints = shrink_constraints(constraints, self.margin, border, padding);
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
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Geometry precedence: theme token (if available) → constructor default
        // SPEC-HAL-090 / SPEC-HAL-096C
        let border_width = cx.theme.borders.b1;
        let radius = cx.theme.radii.l;

        // SPEC-HAL-010: Paint uses rect from traversal
        // Apply margin inset to get visual panel rect
        let panel_rect =
            RectF::new(rect.x + self.margin.left, rect.y + self.margin.top, rect.width - self.margin.horizontal(), rect.height - self.margin.vertical());

        // Plain Panels have two roles:
        // - full-bleed root/chassis panels (zero padding + zero border) use
        //   `surfaces.base0`, so the application window background is visible
        //   and theme-reactive;
        // - ordinary content panels use `surfaces.content`, preserving the
        //   data/editor surface continuity expected by list/property widgets.
        // Card mode uses `surfaces.card` — a dedicated elevation token,
        // calibrated per theme.
        let bg_color = self.surface_fill(cx.theme);

        // Stock Dark cards use a bounded rim instead of the Light elevation
        // shadow (SPEC-HAL-012 INV-012-GRAPHITE-RELIEF). Preserve custom cards.
        let graphite_card = self.graphite_card(cx.theme);
        if self.title.is_some() && !graphite_card && self.surface_contacts.borrow().is_none() {
            cx.scene.push_shadow(
                panel_rect,
                self.radius.top_left,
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

        // Build decoration stack with background and optional border
        let stack = if graphite_card {
            DecorationStack::background(bg_color, radius).with_border(BorderStyle::new(cx.one_px(), border_color, radius))
        } else if border_width > 0.0 {
            DecorationStack::background(bg_color, radius).with_border(BorderStyle::new(border_width, border_color, radius))
        } else {
            DecorationStack::background(bg_color, radius)
        };

        // No focus, no hover for Panel (pure chrome)
        let state = DecorationState::default();

        // base_z=0 is the background/fill layer. Child content that must appear
        // above it paints at LAYER_CONTENT or higher. SPEC-PM-007 forbids using
        // traversal order as cross-batch layering authority at equal z.
        if let Some(contacts) = self.surface_contacts.borrow().as_ref() {
            // A declared cut omits the original commands; it is not a later
            // colored cover over already sealed border or shadow pixels.
            let reach = self.shadow_reach();
            let bounds = RectF::new(panel_rect.x - reach, panel_rect.y - reach, panel_rect.width + 2.0 * reach, panel_rect.height + 2.0 * reach);
            let (allowed, omitted) = decoration_regions(bounds, contacts);
            for region in allowed.iter() {
                cx.scene.begin_clip(region, None);
                if self.title.is_some() && !graphite_card {
                    cx.scene.push_shadow(
                        panel_rect,
                        self.radius.top_left,
                        ShadowMode::Drop,
                        (0.0, PANEL_SHADOW_Y),
                        0.0,
                        PANEL_SHADOW_BLUR,
                        Color::from_linear(0.0, 0.0, 0.0, 0.10),
                        0,
                        None,
                    );
                }
                stack.paint(cx.scene, panel_rect, state, 0);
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
            stack.paint(cx.scene, panel_rect, state, 0);
        }

        // Title chrome: text top-left inside the panel content area, with a
        // 1px subtle separator below it spanning the full content width.
        // Layout reserved `title_height = font_size + 8.0` at the top.
        if let Some(ref title) = self.title {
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
