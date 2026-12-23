//! Shared Windows-era constructions; related releases deliberately share relief.

use super::{Recipe, Style, Thumb, Toggle, Visual, border, gradient, palette};
use crate::{geometry::Face, model::Family, painting};
use halcyon::core::{
    math::RectF,
    paint::{Color, ShadowMode},
    widget::PaintContext,
};

pub(super) fn recipe(family: Family) -> Recipe {
    let (style, colors) = match family {
        Family::Windows31 => (Style::Win31, palette(0xc4c4c4, 0xd7d7d7, 0x080808, 0x616161, 0x000080)),
        Family::Windows95 => (Style::ClassicWindows, palette(0xc0c0c0, 0xd4d0c8, 0x151515, 0x686868, 0x000080)),
        Family::Windows98 => (Style::ClassicWindows, palette(0xc5c5c5, 0xdad7d0, 0x181818, 0x6a6a6a, 0x174986)),
        Family::WindowsNt4 => (Style::ClassicWindows, palette(0xb9c0c0, 0xd0d0c8, 0x111515, 0x586365, 0x26366f)),
        Family::Windows2000 => (Style::ClassicWindows, palette(0xd0cec5, 0xdedbd2, 0x202020, 0x77766f, 0x255e95)),
        Family::WindowsXp => (Style::Luna, palette(0xece9d8, 0xf6f5ea, 0x182b4f, 0x6b7891, 0x245edb)),
        Family::WindowsVista => (Style::Aero, palette(0xd9e6ef, 0xeaf4fb, 0x1e3549, 0x6b889e, 0x3586bc)),
        Family::Windows7 => (Style::Aero, palette(0xe8f0f7, 0xf5fbff, 0x203649, 0x7994a9, 0x428fbe)),
        Family::Windows8 => (Style::Metro, palette(0xf4f4f4, 0xffffff, 0x202020, 0x777777, 0x7030a0)),
        Family::Windows10 => (Style::Fluent, palette(0xf0f0f0, 0xffffff, 0x1b1b1b, 0x747474, 0x006fbe)),
        Family::Windows11 => (Style::Fluent, palette(0xf1f3f8, 0xffffff, 0x1e2630, 0x76808c, 0x0067c0)),
        _ => unreachable!("finite Windows registry dispatch"),
    };

    let mut r = Recipe::new(style, colors);

    match style {
        Style::Win31 => {
            r.action_height = 36.0;
        }
        Style::ClassicWindows => {
            r.action_height = 36.0;
        }
        Style::Luna => {
            r.radius = 8.0;
            r.panel_radius = 8.0;
            r.action_height = 42.0;
            r.indicator = Color::from_hex(0x5e982f);
            r.thumb = Thumb::Pill;
        }
        Style::Aero => {
            r.radius = 4.0;
            r.panel_radius = 10.0;
            r.action_height = 40.0;
            r.thumb = Thumb::Round;
            r.gloss = if family == Family::Windows7 { 0.48 } else { 0.36 };
        }
        Style::Metro => {
            r.font_size = 13.0;
            r.action_height = 44.0;
            r.radio_choices = false;
            r.toggle = Toggle::Slide;
        }
        Style::Fluent => {
            r.radius = if family == Family::Windows11 { 8.0 } else { 0.0 };
            r.panel_radius = r.radius;
            r.font_size = 13.0;
            r.action_height = 42.0;
            r.radio_choices = false;
            r.toggle = Toggle::Slide;
            r.thumb = Thumb::Round;
        }
        _ => unreachable!("Windows style registry"),
    }

    r
}

pub(super) fn face(cx: &mut PaintContext<'_>, face: Face, r: Recipe, v: Visual, z: u32) {
    let c = r.colors;
    let active = v.enabled && (v.action && matches!(r.style, Style::Luna | Style::Metro | Style::Fluent) || v.selected && !r.radio_choices);
    let base = if !v.enabled {
        c.body
    } else if active {
        c.accent
    } else {
        c.face
    };

    let fill = if v.pressed {
        base.lerp(c.ink, 0.22)
    } else if v.hovered {
        base.lerp(c.accent, 0.14)
    } else {
        base
    };

    match r.style {
        Style::Win31 | Style::ClassicWindows => {
            painting::bevel(cx, face.rect, fill, v.pressed || v.selected, z);

            if r.style == Style::Win31 && z == 1 {
                border(cx, Face::new(painting::inset(face.rect, 3.0), 0.0), c.ink, 1.0, 3);
            }
        }
        Style::Luna => {
            let fill = if z == 2 && v.enabled { r.indicator } else { fill };

            gradient(cx, face, fill.lerp(Color::WHITE, 0.28), fill.lerp(c.ink, 0.12), z);
            border(cx, face, if v.hovered { Color::from_hex(0xdf9a37) } else { c.accent }, if v.pressed { 2.0 } else { 1.0 }, z + 1);

            if z == 1 {
                let glow = Face::new(RectF::new(face.rect.x + 3.0, face.rect.y + 2.0, face.rect.width - 6.0, 4.0), 2.0);
                painting::rounded(cx, glow.rect, Color::WHITE.with_alpha(0.35), glow.radius, 3);
            }
        }
        Style::Aero => {
            gradient(cx, face, Color::WHITE.lerp(fill, 0.2), fill.lerp(c.accent, 0.14), z);
            border(cx, face, if v.hovered { c.accent } else { c.muted }, 1.0, z + 1);

            if z == 1 {
                let gloss = painting::inset(face.rect, 2.0);
                painting::rounded(cx, RectF::new(gloss.x, gloss.y, gloss.width, gloss.height * r.gloss), Color::WHITE.with_alpha(0.55), 2.0, 3);
            }
        }
        Style::Metro => {
            cx.scene.push_rect(face.rect, fill, z, None);
            border(cx, face, if v.pressed { c.ink } else { c.accent }, if v.hovered { 3.0 } else { 1.0 }, z + 1);
        }
        Style::Fluent => {
            if z == 1 && r.radius > 0.0 && !v.pressed {
                cx.scene
                    .push_shadow(face.rect, face.radius, ShadowMode::Drop, (0.0, 2.0), 0.0, 4.0, c.ink.with_alpha(0.12), 0, None);
            }

            painting::rounded(cx, face.rect, fill, face.radius, z);
            border(cx, face, if v.hovered { c.accent } else { c.muted.with_alpha(0.45) }, if v.pressed { 2.0 } else { 1.0 }, z + 1);
        }
        _ => unreachable!("Windows paint dispatch"),
    }
}
