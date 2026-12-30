//! Narrow comparative presentations for simultaneous states and density samples.
//!
//! These display-only specimens never request focus, Capture or activation. The
//! adjacent ordinary controls own real input and feed the same authored values.

#[cfg(test)]
mod tests;

use halcyon::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{Point, RectF, Size},
        paint::Color,
        theme::{ControlChromeCategory, ControlChromeState, ControlValidationState, DensityMode, Theme},
        widget::{LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
    widgets::label::Label,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Button,
    Primary,
    Destructive,
    Icons,
    Text,
    Number,
    Dropdown,
    Search,
    Slider,
    Segments,
    Check,
    Radio,
    Switch,
    Tabs,
    List,
    Section,
}

/// Comparative states share their face and caption resolution. Ordinary normal
/// controls alongside these illustrations keep their public appearance owner.
#[derive(Clone, Copy, Debug, PartialEq)]
struct StatePaint {
    face: Color,
    edge: Color,
    ink:  Color,
}

impl StatePaint {
    fn resolve(theme: &Theme, kind: Kind, state: ControlChromeState) -> Self {
        let category = if matches!(kind, Kind::Text | Kind::Number | Kind::Dropdown | Kind::Search) {
            ControlChromeCategory::RecessedEditable
        } else {
            ControlChromeCategory::RaisedClickable
        };
        let chrome = theme.control_chrome(category, state, ControlValidationState::Neutral);
        let ordinary = Self {
            face: chrome.fill.unwrap_or(theme.colors.controls.background),
            edge: chrome.border_color,
            ink:  chrome.content_color,
        };
        if kind == Kind::Dropdown {
            // These simultaneous state illustrations use the selector's flat
            // compartment, not the editor face. The adjacent ComboBox owns input.
            let disabled = state == ControlChromeState::Disabled;
            return Self {
                face: Color::from_hex(match (theme.is_dark(), disabled) {
                    (true, false) => 0x34363a,
                    (false, false) => 0xefefef,
                    (true, true) => 0x242527,
                    (false, true) => 0xeaeaea,
                }),
                edge: if disabled { theme.colors.borders.subtle } else { ordinary.edge },
                ink:  if disabled { ordinary.ink } else { theme.colors.typography.primary },
            };
        }

        if state == ControlChromeState::Disabled || !matches!(kind, Kind::Primary | Kind::Destructive) {
            return ordinary;
        }

        let index = match state {
            ControlChromeState::Hovered => 0,
            ControlChromeState::Pressed => 2,
            _ => 1,
        };
        if theme.is_dark() {
            let (faces, edges, ink) = match kind {
                Kind::Primary => ([0xd3d7da, 0xb9bec2, 0x9a9fa3], [0xcfd3d6; 3], 0x121314),
                _ => ([0x5e2c29, 0x4a2624, 0x2a1c1c], [0xd65a50, 0xb8483f, 0xb8483f], 0xf4a59f),
            };
            return Self {
                face: Color::from_hex(faces[index]),
                edge: Color::from_hex(edges[index]),
                ink:  Color::from_hex(ink),
            };
        }

        let colors = &theme.colors;
        match kind {
            Kind::Primary => Self {
                face: [
                    colors.accents.hover,
                    colors.accents.primary,
                    colors.accents.primary.lerp(colors.typography.primary, 0.18),
                ][index],
                edge: colors.accents.primary,
                ink:  Color::WHITE,
            },
            _ => Self {
                face: [
                    colors.controls.background_hover.lerp(colors.semantic.error, 0.18),
                    colors.controls.background.lerp(colors.semantic.error, 0.10),
                    colors.controls.background_pressed.lerp(colors.semantic.error, 0.24),
                ][index],
                edge: colors.semantic.error,
                ink:  super::presentation::Tone::Error.text_color(theme),
            },
        }
    }
}

/// A read-only report of the current role, rather than a palette copy in the app.
pub(super) struct RoleCaption {
    id:      WidgetInternalId,
    name:    &'static str,
    surface: super::layout::Surface,
    label:   Label,
}

impl RoleCaption {
    pub fn new(name: &'static str, surface: super::layout::Surface) -> Self {
        Self {
            id: WidgetInternalId::new(),
            name,
            surface,
            label: Label::new(name)
                .with_size(12.0)
                .with_color_role(halcyon::widgets::label::LabelColorRole::Secondary),
        }
    }
}

impl WidgetDowncast for RoleCaption {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for RoleCaption {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn update(&mut self, _: f32, cx: &mut UpdateContext) {
        let Some(theme) = cx.theme() else { return };
        let color = self.surface.color(theme).expect("painted stock role");
        let encode = |v: f32| {
            ((if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        // The edit swatch is an actual ordinary TextField, whose resting face
        // is not exposed by the generic control-chrome adapter. This is stock
        // recipe metadata only; it never supplies a control's paint colors.
        let text = if matches!(self.surface, super::layout::Surface::Field) {
            format!("{}  {}", self.name, if theme.is_dark() { "#1b1c1e" } else { "#fcfcfc" })
        } else {
            format!("{}  #{:02x}{:02x}{:02x}", self.name, encode(color.r), encode(color.g), encode(color.b))
        };
        if self.label.text != text {
            self.label.set_text(text);
            cx.invalidate_layout();
        }
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        self.label.layout(cx, constraints, &[])
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        self.label.paint(cx, rect, &[]);
    }
}

pub(super) struct Specimen {
    id:           WidgetInternalId,
    pub kind:     Kind,
    pub state:    ControlChromeState,
    pub text:     String,
    pub value:    f32,
    pub density:  Option<DensityMode>,
    caption:      Label,
    caption_size: Size,
    icons:        Option<[halcyon::core::icon::IconDefinition; 3]>,
    arrows:       Option<[halcyon::core::icon::IconDefinition; 2]>,
    parts:        Vec<(Label, Size)>,
}

/// A comparative column uses real input when its preset is active. The other
/// columns retain their typed, display-only specimen and never claim input.
pub(super) struct DensitySlot {
    id:      WidgetInternalId,
    density: DensityMode,
    size:    Size,
}

impl WidgetDowncast for DensitySlot {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for DensitySlot {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        assert_eq!(children.len(), 2);
        let active = usize::from(cx.theme.density != self.density);
        self.size = constraints.constrain(Size::new(constraints.max_width, constraints.max_height));
        for (index, &child) in children.iter().enumerate() {
            let size = if index == active { self.size } else { Size::zero() };
            cx.layout_child(child, Constraints::tight(size));
            cx.set_child_rect(child, RectF::new(0.0, 0.0, size.width, size.height));
        }

        LayoutResult::fit(self.size)
    }

    fn clip_bounds(&self) -> Option<RectF> {
        Some(RectF::new(0.0, 0.0, self.size.width, self.size.height))
    }
}

pub(super) fn density_pair(grid: &mut super::layout::GridBuilder<'_>, bounds: RectF, density: DensityMode) -> [NodeId; 2] {
    use halcyon::core::composition::{mount, widget};
    let slot = grid.add(
        bounds,
        super::layout::Fit::Density(density),
        DensitySlot {
            id: WidgetInternalId::new(),
            density,
            size: Size::zero(),
        },
    );
    let root = grid.tree.resolve_widget(&slot).expect("comparative slot");
    std::array::from_fn(|_| {
        let page = mount(grid.tree, root, widget(halcyon::widgets::flex::Flex::column()).capture()).expect("comparison child");
        grid.tree.resolve_widget(&page).expect("comparison child identity")
    })
}

impl Specimen {
    pub fn with_number_unit(mut self, unit: &str) -> Self {
        assert!(matches!(self.kind, Kind::Number));
        self.parts[0].0.set_text(unit);
        self
    }

    pub fn new(kind: Kind, state: ControlChromeState, text: &str) -> Self {
        Self {
            id: WidgetInternalId::new(),
            kind,
            state,
            text: text.into(),
            value: 0.62,
            density: None,
            caption: Label::new(text),
            caption_size: Size::zero(),
            icons: matches!(kind, Kind::Icons).then(|| {
                [
                    super::icons::CommandIcon::Refresh,
                    super::icons::CommandIcon::Filter,
                    super::icons::CommandIcon::Pause,
                ]
                .map(super::icons::definition)
            }),
            arrows: matches!(kind, Kind::Number).then(|| {
                let triangles = [[(0.5, 6.0), (4.0, 2.0), (7.5, 6.0)], [(0.5, 2.0), (7.5, 2.0), (4.0, 6.0)]];
                std::array::from_fn(|index| {
                    halcyon::core::icon_builder::IconBuilder::new(8.0).polygon(&triangles[index]).build(
                        halcyon::core::icon::IconId(21320 + index as u32),
                        "control-room-numeric-arrow",
                        halcyon::core::icon::IconRole::Action,
                        halcyon::core::icon::IconRenderMode::Fill,
                    )
                })
            }),
            parts: match kind {
                Kind::Segments => vec!["Auto", "Man", "Off"],
                Kind::Tabs => vec!["Trends", "Log"],
                Kind::Number => vec!["rpm"],
                _ => Vec::new(),
            }
            .into_iter()
            .map(|text| (Label::new(text).with_size(12.0), Size::zero()))
            .collect(),
        }
    }
}

fn inset(rect: RectF, value: f32) -> RectF {
    RectF::new(rect.x + value, rect.y + value, (rect.width - value * 2.0).max(0.0), (rect.height - value * 2.0).max(0.0))
}

fn symbol(cx: &mut PaintContext<'_>, id: halcyon::core::icon::IconId, bounds: RectF, ink: halcyon::core::paint::Color) {
    if let Some(definition) = cx.icon_registry.get(id) {
        let size = bounds.height.min(bounds.width).min(14.0);
        cx.scene
            .push_icon(definition, bounds.center().x - size * 0.5, bounds.center().y - size * 0.5, size, ink, 5);
    }
}

impl WidgetDowncast for Specimen {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Specimen {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let size = constraints.constrain(Size::new(150.0, 26.0));
        self.caption.set_text(&self.text);
        self.caption_size = self.caption.layout(cx, Constraints::new(0.0, size.width, 0.0, size.height), &[]).size;
        for (part, measured) in &mut self.parts {
            *measured = part.layout(cx, Constraints::new(0.0, size.width, 0.0, size.height), &[]).size;
        }

        LayoutResult::fit(size)
    }

    fn update(&mut self, _: f32, cx: &mut UpdateContext) {
        let Some(theme) = cx.theme() else { return };
        let color = StatePaint::resolve(theme, self.kind, self.state).ink;
        let part_ink = if self.state == ControlChromeState::Disabled { color } else { theme.colors.typography.primary };
        let size = self.density.map(|density| Theme::dark_with_density(density).typography.font_size);
        if self.caption.color != Some(color) {
            self.caption.color = Some(color);
            cx.invalidate_paint();
        }

        if self.caption.size != size {
            self.caption.size = size;
            cx.invalidate_layout();
        }

        if self.caption.text != self.text {
            self.caption.set_text(&self.text);
            cx.invalidate_layout();
        }

        for (part, _) in &mut self.parts {
            if part.color != Some(part_ink) {
                part.color = Some(part_ink);
                cx.invalidate_paint();
            }
        }
    }

    fn theme_change_requires_layout(&self, previous: &Theme, next: &Theme) -> bool {
        self.caption.theme_change_requires_layout(previous, next)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        let local;
        let theme = if let Some(density) = self.density {
            local = if cx.theme.is_dark() {
                Theme::dark_with_density(density)
            } else {
                Theme::light_with_density(density)
            };
            &local
        } else {
            cx.theme
        };
        let category = if matches!(self.kind, Kind::Text | Kind::Number | Kind::Dropdown | Kind::Search) {
            ControlChromeCategory::RecessedEditable
        } else {
            ControlChromeCategory::RaisedClickable
        };
        let chrome = theme.control_chrome(category, self.state, ControlValidationState::Neutral);
        let appearance = StatePaint::resolve(theme, self.kind, self.state);
        let focused = self.state == ControlChromeState::Focused;
        let selected = self.state == ControlChromeState::Pressed;
        let ink = appearance.ink;
        let mut caption = inset(rect, 7.0);
        let number_tail = if self.parts.first().is_some_and(|(unit, _)| !unit.text.is_empty()) { 44.0 } else { 17.0 };
        let centered = matches!(self.kind, Kind::Button | Kind::Primary | Kind::Destructive | Kind::Icons | Kind::Segments | Kind::Tabs);
        match self.kind {
            Kind::Check | Kind::Radio | Kind::Switch => {
                for (index, on) in [false, true].into_iter().enumerate() {
                    let x = rect.x + index as f32 * 36.0;
                    let height = if matches!(self.kind, Kind::Switch) { 16.0 } else { 14.0 };
                    let control = RectF::new(x, rect.y + (rect.height - height) * 0.5, if matches!(self.kind, Kind::Switch) { 30.0 } else { 14.0 }, height);
                    let fill = if on {
                        if self.state == ControlChromeState::Disabled { ink } else { theme.colors.typography.primary }
                    } else {
                        theme.colors.controls.background
                    };
                    if matches!(self.kind, Kind::Radio) {
                        cx.scene
                            .push_ellipse(Point::new(control.x + 7.0, control.y + 7.0), Point::new(7.0, 7.0), chrome.border_color, 1, None);
                        cx.scene
                            .push_ellipse(Point::new(control.x + 7.0, control.y + 7.0), Point::new(6.0, 6.0), theme.colors.controls.background, 2, None);
                        if on {
                            cx.scene
                                .push_ellipse(Point::new(control.x + 7.0, control.y + 7.0), Point::new(4.0, 4.0), ink, 3, None);
                        }
                    } else {
                        cx.scene
                            .push_rounded_rect(control, chrome.border_color, halcyon::core::paint::RoundedCorners::uniform(1.0), 1, None);
                        cx.scene
                            .push_rounded_rect(inset(control, 1.0), fill, halcyon::core::paint::RoundedCorners::uniform(1.0), 2, None);
                        if matches!(self.kind, Kind::Switch) {
                            cx.scene.push_rect(
                                RectF::new(control.x + if on { 18.0 } else { 2.0 }, control.y + 2.0, 10.0, 10.0),
                                if on { theme.colors.surfaces.content } else { ink },
                                3,
                                None,
                            );
                        } else if on {
                            symbol(cx, halcyon::core::icon::IconId::CHECK, control, theme.colors.surfaces.content);
                        }
                    }

                    if focused {
                        let cue = inset(control, -2.0);
                        cx.scene.push_border_rect(cue, theme.colors.borders.focus, 2.0, 4, None);
                    }
                }

                caption.x += 74.0;
                caption.width = (rect.right() - caption.x).max(0.0);
            }

            Kind::Slider => {
                let track = RectF::new(rect.x, rect.y + (rect.height - 4.0) * 0.5, (rect.width - 43.0).max(0.0), 4.0);
                cx.scene.push_rect(track, theme.colors.surfaces.content, 1, None);
                cx.scene
                    .push_rect(RectF::new(track.x, track.y, track.width * self.value, 4.0), theme.colors.typography.secondary, 2, None);
                let thumb = RectF::new(track.x + track.width * self.value - 4.0, rect.y + (rect.height - 16.0) * 0.5, 8.0, 16.0);
                cx.scene.push_rect(thumb, ink, 3, None);
                if focused {
                    cx.scene.push_border_rect(inset(thumb, -2.0), theme.colors.borders.focus, 2.0, 4, None);
                }

                self.caption
                    .paint(cx, RectF::new(rect.right() - 37.0, rect.center().y - self.caption_size.height * 0.5, 37.0, self.caption_size.height), &[]);
                return;
            }

            Kind::Segments | Kind::Tabs => {
                let count = self.parts.len();
                let active = usize::from(selected).min(count - 1);
                let width = rect.width / count as f32;
                for (index, (part, measured)) in self.parts.iter().enumerate() {
                    let cell = RectF::new(rect.x + index as f32 * width, rect.y, width, rect.height);
                    let fill = if index == active {
                        if matches!(self.kind, Kind::Tabs) {
                            theme.colors.surfaces.level1
                        } else {
                            theme.colors.list.row_selected
                        }
                    } else {
                        chrome.fill.unwrap_or(theme.colors.surfaces.chrome)
                    };
                    cx.scene.push_rect(cell, fill, 1, None);
                    cx.scene.push_border_rect(cell, theme.colors.borders.subtle, 1.0, 2, None);
                    if index == active {
                        cx.scene.push_rect(
                            RectF::new(cell.x, if matches!(self.kind, Kind::Tabs) { cell.y } else { cell.bottom() - 2.0 }, cell.width, 2.0),
                            if self.state == ControlChromeState::Disabled { ink } else { theme.colors.typography.primary },
                            4,
                            None,
                        );
                    }

                    part.paint(
                        cx,
                        RectF::new(cell.center().x - measured.width * 0.5, cell.center().y - measured.height * 0.5, measured.width, measured.height),
                        &[],
                    );
                }

                if focused {
                    cx.scene.push_border_rect(inset(rect, 1.0), theme.colors.borders.focus, 2.0, 4, None);
                }

                return;
            }

            Kind::Icons => {
                if let Some(icons) = &self.icons {
                    for (index, icon) in icons.iter().enumerate() {
                        let button = RectF::new(rect.x + index as f32 * 32.0, rect.y, 26.0, rect.height);
                        cx.scene
                            .push_rounded_rect(button, chrome.border_color, halcyon::core::paint::RoundedCorners::uniform(2.0), 1, None);
                        cx.scene.push_rounded_rect(
                            inset(button, 1.0),
                            chrome.fill.unwrap_or(theme.colors.controls.background),
                            halcyon::core::paint::RoundedCorners::uniform(1.0),
                            2,
                            None,
                        );
                        cx.scene.push_icon(icon, button.center().x - 8.0, button.center().y - 8.0, 16.0, ink, 5);
                        if focused {
                            cx.scene.push_border_rect(inset(button, 1.0), theme.colors.borders.focus, 2.0, 4, None);
                        }
                    }
                }

                return;
            }

            Kind::Section => {
                cx.scene.push_rect(rect, theme.colors.surfaces.level2, 1, None);
                symbol(cx, halcyon::core::icon::IconId::CHEVRON_DOWN, RectF::new(rect.x, rect.y, 16.0, rect.height), ink);
                caption.x = rect.x + 22.0;
                caption.width = (rect.width - 22.0).max(0.0);
            }

            Kind::List => {
                if selected {
                    cx.scene.push_rect(rect, theme.colors.accents.background, 1, None);
                    cx.scene
                        .push_rect(RectF::new(rect.x, rect.y, 3.0, rect.height), theme.colors.typography.primary, 2, None);
                }

                symbol(cx, halcyon::core::icon::IconId::CHEVRON_RIGHT, RectF::new(rect.x + 3.0, rect.y, 14.0, rect.height), ink);
                caption.x = rect.x + 22.0;
                caption.width = (rect.right() - caption.x).max(0.0);
            }

            _ => {
                cx.scene
                    .push_rounded_rect(rect, appearance.edge, halcyon::core::paint::RoundedCorners::uniform(2.0), 1, None);
                let fill = appearance.face;
                let face = inset(rect, chrome.border_width.max(1.0));
                if focused && matches!(self.kind, Kind::Number | Kind::Text) {
                    let width = self
                        .caption_size
                        .width
                        .min(caption.width - if matches!(self.kind, Kind::Number) { 44.0 } else { 0.0 });
                    let x = if matches!(self.kind, Kind::Number) { caption.right() - number_tail - width } else { caption.x };
                    let mark = RectF::new(x, rect.center().y - 7.5, width, 15.0);
                    // This comparative face and its mark are disjoint content,
                    // so equal-layer batching cannot cover the selection.
                    for region in [
                        RectF::new(face.x, face.y, face.width, mark.y - face.y),
                        RectF::new(face.x, mark.bottom(), face.width, face.bottom() - mark.bottom()),
                        RectF::new(face.x, mark.y, mark.x - face.x, mark.height),
                        RectF::new(mark.right(), mark.y, face.right() - mark.right(), mark.height),
                    ] {
                        if region.width > 0.0 && region.height > 0.0 {
                            cx.scene.push_rect(region, fill, 2, None);
                        }
                    }
                } else {
                    cx.scene
                        .push_rounded_rect(face, fill, halcyon::core::paint::RoundedCorners::uniform(1.0), 2, None);
                }

                if matches!(self.kind, Kind::Number) {
                    let x = rect.right() - 16.0;
                    cx.scene.push_rect(RectF::new(x, rect.y, 1.0, rect.height), chrome.border_color, 3, None);
                    cx.scene
                        .push_rect(RectF::new(x, rect.y + rect.height * 0.5, 16.0, 1.0), chrome.border_color, 3, None);
                    if let Some(arrows) = &self.arrows {
                        for (index, arrow) in arrows.iter().enumerate() {
                            let center_y = rect.y + rect.height * (0.25 + index as f32 * 0.5);
                            cx.scene.push_icon(arrow, x + 4.0, center_y - 4.0, 8.0, ink, 5);
                        }
                    }
                    caption.width -= number_tail;
                    if let Some((unit, measured)) = self.parts.first() {
                        unit.paint(cx, RectF::new(rect.right() - 43.0, rect.center().y - measured.height * 0.5, 24.0, measured.height), &[]);
                    }
                }

                if matches!(self.kind, Kind::Dropdown) {
                    let width = theme.geometry.combo_box.affordance_width.min(rect.width);
                    let edge = rect.right() - width;
                    let one = cx.one_px();
                    cx.scene.push_rect(
                        RectF::new(edge, rect.y + 2.0 * one + 1.0, one, (rect.height - 4.0 * one - 2.0).max(0.0)),
                        theme.colors.borders.subtle,
                        4,
                        None,
                    );
                    let x = edge + width * 0.5;
                    let y = rect.center().y;
                    let mut chevron = halcyon::renderer::path::Path::new();
                    chevron.move_to(x - 3.0, y - 1.5);
                    chevron.line_to(x, y + 1.5);
                    chevron.line_to(x + 3.0, y - 1.5);
                    cx.scene.push_stroked_path(
                        chevron,
                        halcyon::renderer::path::StrokeParams {
                            width: 1.25,
                            ..Default::default()
                        },
                        ink,
                        5,
                        None,
                    );
                    caption.width = (rect.right() - width - caption.x - 7.0).max(0.0);
                }

                if matches!(self.kind, Kind::Search) {
                    symbol(cx, halcyon::core::icon::IconId::SEARCH, RectF::new(rect.right() - 24.0, rect.y, 20.0, rect.height), ink);
                    caption.width -= 24.0;
                }

                if focused {
                    cx.scene.push_border_rounded_rect(
                        inset(rect, 1.0),
                        theme.colors.borders.focus,
                        2.0,
                        halcyon::core::paint::RoundedCorners::uniform(1.0),
                        4,
                        None,
                    );
                }
            }
        }

        if focused && matches!(self.kind, Kind::Number | Kind::Text) {
            let width = self.caption_size.width.min(caption.width);
            let x = if matches!(self.kind, Kind::Number) { caption.right() - width } else { caption.x };
            let highlight = RectF::new(x, rect.y + (rect.height - 15.0) * 0.5, width, 15.0);
            // Label glyphs use content layer 2. Equal-layer insertion keeps
            // the continuous mark behind that actual bound run.
            cx.scene.push_rect(highlight, theme.colors.accents.muted, 2, None);
            cx.scene
                .push_rect(RectF::new(highlight.right(), highlight.y, 1.0, highlight.height), theme.colors.typography.primary, 4, None);
        }

        let x = if centered {
            caption.x + (caption.width - self.caption_size.width).max(0.0) * 0.5
        } else if matches!(self.kind, Kind::Number) {
            (caption.right() - self.caption_size.width).max(caption.x)
        } else {
            caption.x
        };
        self.caption.paint(
            cx,
            RectF::new(x, rect.y + (rect.height - self.caption_size.height) * 0.5, self.caption_size.width.min(caption.width), self.caption_size.height),
            &[],
        );
    }

    fn debug_type_name(&self) -> &'static str {
        "ControlRoomComparativeSpecimen"
    }
}
