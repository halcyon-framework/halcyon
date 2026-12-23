//! Static, independently authored desktop recipes. These values own no input or state.

mod macos;
mod unix;
mod windows;

use crate::{
    controls::Role,
    geometry::{Face, ScalarGeometry},
    model::Family,
    painting::{self, Colors},
};
use halcyon::core::{
    math::RectF,
    paint::{Color, ColorStop, GradientDef, GradientKind, RoundedCorners},
    widget::PaintContext,
};

/// Shared construction, with explicit related-family variants in the group modules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Style {
    Original,
    Win31,
    ClassicWindows,
    Luna,
    Aero,
    Metro,
    Fluent,
    Warp,
    OpenLook,
    Cde,
    Athena,
    Motif,
    Clearlooks,
    Adwaita,
    Libadwaita,
    Aqua,
    MacModern,
}

/// Parts painted inside one independently mounted on/off control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Toggle {
    Check,
    Slide,
    Rocker,
}

/// Actual visible thumb shape; focus follows the same geometry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Thumb {
    Square,
    Slab,
    Pill,
    Round,
}

/// Finite application recipe data; no global theme or skin runtime.
#[derive(Clone, Copy)]
pub(super) struct Recipe {
    /// Local surface construction.
    pub style: Style,

    /// Body, face, text and accent colors.
    pub colors: Colors,

    /// Selected check/track accent, sometimes distinct from the action accent.
    pub indicator: Color,

    /// Action and non-radio choice radius, clamped to the actual face.
    pub radius: f32,

    /// Passive panel corner radius.
    pub panel_radius: f32,

    /// Actual caption size in logical units.
    pub font_size: f32,

    /// Layout-owned action height in logical units.
    pub action_height: f32,

    /// Individual choices use actual circular radio faces when true.
    pub radio_choices: bool,

    /// The one mounted on/off control's visible construction.
    pub toggle: Toggle,

    /// Scalar thumb construction.
    pub thumb: Thumb,

    /// Small explicit gloss variant shared by related constructions.
    pub gloss: f32,
}

impl Recipe {
    fn new(style: Style, colors: Colors) -> Self {
        Self {
            style,
            indicator: colors.accent,
            colors,
            radius: 0.0,
            panel_radius: 0.0,
            font_size: 12.0,
            action_height: 38.0,
            radio_choices: true,
            toggle: Toggle::Check,
            thumb: Thumb::Square,
            gloss: 0.2,
        }
    }
}

/// Presentation inputs keep control facts, model selection and semantic role distinct.
#[derive(Clone, Copy)]
pub(super) struct Visual {
    /// Settled availability from the mounted WidgetEnabledState.
    pub enabled: bool,

    /// Shared discrete activation, or the scalar's admitted preview.
    pub pressed: bool,

    /// Hover delivered by the ordinary routed owner.
    pub hovered: bool,

    /// On/off or choice selection from the panel's model.
    pub selected: bool,

    /// This occurrence is the real counted command trigger.
    pub action: bool,
}

pub(super) fn palette(body: u32, face: u32, ink: u32, muted: u32, accent: u32) -> Colors {
    Colors {
        body:   Color::from_hex(body),
        face:   Color::from_hex(face),
        ink:    Color::from_hex(ink),
        muted:  Color::from_hex(muted),
        accent: Color::from_hex(accent),
    }
}

pub(super) fn recipe(family: Family) -> Recipe {
    match family {
        Family::Classic => Recipe::new(Style::Original, palette(0xd8d6cc, 0xe9e7dd, 0x182338, 0x555d68, 0x214f87)),
        Family::Soft => Recipe::new(Style::Original, palette(0xe8f0ed, 0xf8fcfa, 0x173b34, 0x53756b, 0x267963)),
        Family::Web => Recipe::new(Style::Original, palette(0xf3f4fa, 0xffffff, 0x252647, 0x666782, 0x6251b7)),
        Family::Instrument => Recipe::new(Style::Original, palette(0x222a31, 0x39454c, 0xe0ece3, 0xa2b4ad, 0x8edbb3)),
        Family::Windows31
        | Family::Windows95
        | Family::Windows98
        | Family::WindowsNt4
        | Family::Windows2000
        | Family::WindowsXp
        | Family::WindowsVista
        | Family::Windows7
        | Family::Windows8
        | Family::Windows10
        | Family::Windows11 => windows::recipe(family),
        Family::Warp | Family::OpenLook | Family::Cde | Family::Athena | Family::Motif | Family::Gtk2 | Family::Gtk3 | Family::Libadwaita => {
            unix::recipe(family)
        }
        Family::Leopard | Family::SnowLeopard | Family::BigSur | Family::ModernMac => macos::recipe(family),
    }
}

/// Both the fill and its focus cue use this exact current face.
pub(super) fn discrete_face(family: Family, role: Role, rect: RectF, pressed: bool) -> Face {
    let r = recipe(family);

    // Part faces own their contour: toggle gets the switch/check face,
    // radio gets its circle, and labels remain outside both targets.
    if role == Role::Toggle {
        let (width, height, radius, right) = match r.toggle {
            Toggle::Check => (
                18.0,
                18.0,
                if matches!(r.style, Style::Aqua | Style::Adwaita | Style::Libadwaita | Style::MacModern) {
                    3.0
                } else {
                    0.0
                },
                false,
            ),
            Toggle::Slide => (50.0, 26.0, 13.0, true),
            Toggle::Rocker => (38.0, 26.0, 2.0, false),
        };

        return Face::new(
            RectF::new(if right { rect.x + rect.width - width - 8.0 } else { rect.x + 8.0 }, rect.y + (rect.height - height) * 0.5, width, height),
            radius,
        );
    }

    if matches!(role, Role::Choice(_)) && r.radio_choices {
        return Face::new(RectF::new(rect.x + 6.0, rect.y + (rect.height - 16.0) * 0.5, 16.0, 16.0), 8.0);
    }

    let mut face = painting::inset(rect, 3.0);
    if pressed {
        face.y += 1.0;
        face.height = (face.height - 1.0).max(0.0);
    }

    Face::new(face, r.radius)
}

pub(super) fn scalar_geometry(family: Family, rect: RectF, value: f32) -> ScalarGeometry {
    let r = recipe(family);
    let track = crate::geometry::rail_track(family, rect);
    let x = track.x + track.width * value / 100.0;
    let (w, h, radius) = match r.thumb {
        Thumb::Square => (15.0, 28.0, 0.0),
        Thumb::Slab => (24.0, 26.0, 1.0),
        Thumb::Pill => (24.0, 18.0, 9.0),
        Thumb::Round => (22.0, 22.0, 11.0),
    };

    ScalarGeometry::Rail {
        track,
        thumb: Face::new(RectF::new(x - w * 0.5, track.y + (track.height - h) * 0.5, w, h), radius),
    }
}

/// Each caller supplies its explicit local layer to the ordinary gradient primitive.
pub(super) fn gradient(cx: &mut PaintContext<'_>, face: Face, top: Color, bottom: Color, z: u32) {
    cx.scene.push_gradient_rect(
        face.rect,
        face.radius,
        &GradientDef {
            kind:  GradientKind::Linear,
            stops: vec![ColorStop { offset: 0.0, color: top }, ColorStop { offset: 1.0, color: bottom }],
            p0:    (0.0, 0.0),
            p1:    (0.0, 1.0),
        },
        z,
        None,
    );
}

pub(super) fn border(cx: &mut PaintContext<'_>, face: Face, color: Color, width: f32, z: u32) {
    cx.scene
        .push_border_rounded_rect(face.rect, color, width, RoundedCorners::uniform(face.radius), z, None);
}

fn face_paint(cx: &mut PaintContext<'_>, face: Face, r: Recipe, v: Visual, z: u32) {
    match r.style {
        Style::Win31 | Style::ClassicWindows | Style::Luna | Style::Aero | Style::Metro | Style::Fluent => windows::face(cx, face, r, v, z),
        Style::Warp | Style::OpenLook | Style::Cde | Style::Athena | Style::Motif | Style::Clearlooks | Style::Adwaita | Style::Libadwaita => {
            unix::face(cx, face, r, v, z)
        }
        Style::Aqua | Style::MacModern => macos::face(cx, face, r, v, z),
        Style::Original => unreachable!("original recipes keep their explicit facade construction"),
    }
}

pub(super) fn discrete(cx: &mut PaintContext<'_>, family: Family, role: Role, rect: RectF, face: Face, v: Visual, label: &str) {
    let r = recipe(family);
    let ink = if v.enabled { r.colors.ink } else { r.colors.muted };
    let selected = if v.enabled { r.indicator } else { r.colors.muted };

    if role == Role::Toggle {
        match r.toggle {
            Toggle::Check => {
                if matches!(r.style, Style::Win31 | Style::ClassicWindows | Style::Cde | Style::Motif | Style::Warp) {
                    painting::bevel(cx, face.rect, Color::WHITE, !v.pressed, 1);
                } else {
                    gradient(cx, face, Color::WHITE, r.colors.face, 1);
                    border(cx, face, if v.hovered { r.colors.accent } else { r.colors.muted }, 1.0, 2);
                }

                if v.selected {
                    painting::text(cx, face.rect, "✓", 14.0, selected, true, 4);
                }
            }
            Toggle::Slide => {
                painting::rounded(cx, face.rect, if v.selected { selected } else { r.colors.muted }, face.radius, 1);
                let x = face.rect.x + if v.selected { face.rect.width - 13.0 } else { 13.0 };
                painting::dot(cx, x, face.rect.y + 13.0, 10.0, Color::WHITE, 3);
            }
            Toggle::Rocker => {
                painting::bevel(cx, face.rect, r.colors.face, v.pressed, 1);
                let half = RectF::new(face.rect.x + 3.0 + if v.selected { 0.0 } else { 16.0 }, face.rect.y + 3.0, 16.0, 20.0);
                cx.scene.push_rect(half, selected, 3, None);
            }
        }

        let label_rect = if r.toggle == Toggle::Slide {
            RectF::new(rect.x + 8.0, rect.y, (rect.width - 72.0).max(0.0), rect.height)
        } else {
            RectF::new(face.rect.x + face.rect.width + 10.0, rect.y, (rect.width - face.rect.width - 26.0).max(0.0), rect.height)
        };
        painting::text(cx, label_rect, label, r.font_size, ink, false, 4);
    } else if matches!(role, Role::Choice(_)) && r.radio_choices {
        painting::rounded(cx, face.rect, r.colors.face, face.radius, 1);
        border(cx, face, if v.hovered { r.colors.accent } else { r.colors.muted }, if v.pressed { 2.0 } else { 1.0 }, 2);

        if v.selected {
            painting::dot(cx, face.rect.x + 8.0, face.rect.y + 8.0, 4.0, selected, 3);
        }
        painting::text(cx, RectF::new(rect.x + 28.0, rect.y, (rect.width - 30.0).max(0.0), rect.height), label, r.font_size, ink, false, 4);
    } else {
        face_paint(cx, face, r, v, 1);
        let text_ink = if v.enabled
            && ((matches!(r.style, Style::Luna | Style::Metro | Style::Fluent | Style::Libadwaita | Style::MacModern) && role == Role::Action)
                || v.selected && !r.radio_choices && r.style != Style::Aqua
                || r.style == Style::Athena && v.pressed)
        {
            Color::WHITE
        } else {
            ink
        };
        painting::text(cx, face.rect, label, r.font_size, text_ink, true, 4);
    }
}

pub(super) fn scalar(cx: &mut PaintContext<'_>, family: Family, rect: RectF, track: RectF, thumb: Face, value: f32, enabled: bool, previewing: bool) {
    let r = recipe(family);
    let ink = if enabled { r.colors.ink } else { r.colors.muted };
    let accent = if enabled { r.indicator } else { r.colors.muted };

    if matches!(r.style, Style::Win31 | Style::ClassicWindows | Style::Warp | Style::Cde | Style::Motif) {
        painting::bevel(cx, painting::inset(track, -3.0), r.colors.face, true, 0);
        for i in 0..=10 {
            cx.scene.push_rect(
                RectF::new(track.x + track.width * i as f32 / 10.0, track.y + 15.0, 1.0, if i % 5 == 0 { 13.0 } else { 6.0 }),
                r.colors.muted,
                1,
                None,
            );
        }
    } else {
        painting::rounded(cx, track, r.colors.muted.with_alpha(0.25), track.height * 0.5, 0);
        painting::rounded(cx, RectF::new(track.x, track.y, track.width * value / 100.0, track.height), accent, track.height * 0.5, 1);
    }

    face_paint(
        cx,
        thumb,
        r,
        Visual {
            enabled,
            pressed: previewing,
            hovered: false,
            selected: false,
            action: false,
        },
        2,
    );

    if matches!(r.thumb, Thumb::Square | Thumb::Slab) {
        for offset in [-3.0, 0.0, 3.0] {
            cx.scene.push_rect(
                RectF::new(thumb.rect.x + thumb.rect.width * 0.5 + offset, thumb.rect.y + 7.0, 1.0, (thumb.rect.height - 14.0).max(0.0)),
                r.colors.muted,
                4,
                None,
            );
        }
    } else if matches!(r.style, Style::Fluent | Style::Libadwaita | Style::MacModern) {
        painting::dot(cx, thumb.rect.x + thumb.radius, thumb.rect.y + thumb.radius, 4.0, accent, 4);
    }

    painting::text(
        cx,
        RectF::new(rect.x + 4.0, rect.y, rect.width - 8.0, 25.0),
        &format!("{}LEVEL  {:.0} / 100", if previewing { "PREVIEW · " } else { "" }, value),
        11.0,
        ink,
        false,
        4,
    );
    painting::text(cx, RectF::new(rect.x + 8.0, rect.y + 119.0, rect.width - 16.0, 22.0), "Drag the thumb · Arrow keys: 1", 10.0, r.colors.muted, true, 4);
}

pub(super) fn panel_header(cx: &mut PaintContext<'_>, rect: RectF, family: Family) -> Color {
    let r = recipe(family);
    let frame = Face::new(RectF::new(rect.x + 8.0, rect.y + 8.0, rect.width - 16.0, 36.0), r.panel_radius.min(6.0));

    match r.style {
        Style::Win31 | Style::ClassicWindows | Style::Warp | Style::Cde | Style::Motif => {
            painting::rounded(cx, frame.rect, r.colors.accent, frame.radius, 3);
            Color::WHITE
        }
        Style::Luna => {
            gradient(cx, frame, r.colors.accent.lerp(Color::WHITE, 0.18), r.colors.accent, 3);
            Color::WHITE
        }
        Style::Aero | Style::Aqua | Style::Clearlooks => {
            gradient(cx, frame, Color::WHITE, r.colors.face.lerp(r.colors.muted, 0.12), 3);
            r.colors.ink
        }
        Style::OpenLook | Style::Athena => {
            border(cx, Face::new(frame.rect, if r.style == Style::OpenLook { 18.0 } else { 0.0 }), r.colors.ink, 1.0, 3);
            r.colors.ink
        }
        _ => {
            cx.scene
                .push_rect(RectF::new(frame.rect.x, frame.rect.y + 34.0, frame.rect.width, 2.0), r.colors.accent, 3, None);
            r.colors.ink
        }
    }
}
