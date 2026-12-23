//! Unix/workstation constructions, sharing genuine related GTK and Motif idioms.

use super::{Recipe, Style, Thumb, Toggle, Visual, border, gradient, palette};
use crate::{geometry::Face, model::Family, painting};
use halcyon::core::{
    math::RectF,
    paint::{Color, ShadowMode},
    widget::PaintContext,
};

pub(super) fn recipe(family: Family) -> Recipe {
    let (style, colors) = match family {
        Family::Warp => (Style::Warp, palette(0xb8c1c6, 0xd5dce0, 0x152631, 0x526975, 0x296284)),
        Family::OpenLook => (Style::OpenLook, palette(0xd8d5be, 0xf7f4df, 0x242522, 0x777764, 0x596147)),
        Family::Cde => (Style::Cde, palette(0xa6a0ad, 0xcac0a6, 0x24232b, 0x68616d, 0x59536f)),
        Family::Athena => (Style::Athena, palette(0xe9e9e9, 0xffffff, 0x000000, 0x555555, 0x202020)),
        Family::Motif => (Style::Motif, palette(0xb6b8bf, 0xc8ccd4, 0x1c2030, 0x5a5f71, 0x4c5c80)),
        Family::Gtk2 => (Style::Clearlooks, palette(0xe5e8e9, 0xf5f7f8, 0x2e3436, 0x77858e, 0x397cad)),
        Family::Gtk3 => (Style::Adwaita, palette(0xf0efed, 0xfaf9f7, 0x343434, 0x8c8a86, 0x347bd6)),
        Family::Libadwaita => (Style::Libadwaita, palette(0xf6f5f4, 0xffffff, 0x242424, 0x777777, 0x3584e4)),
        _ => unreachable!("finite Unix registry dispatch"),
    };

    let mut r = Recipe::new(style, colors);

    match style {
        Style::Warp => {
            r.toggle = Toggle::Rocker;
            r.thumb = Thumb::Slab;
        }
        Style::OpenLook => {
            r.radius = 1000.0;
            r.action_height = 40.0;
            r.thumb = Thumb::Pill;
        }
        Style::Cde | Style::Motif => {
            r.thumb = Thumb::Slab;
        }
        Style::Athena => {
            r.action_height = 34.0;
            r.font_size = 13.0;
        }
        Style::Clearlooks => {
            r.radius = 3.0;
            r.panel_radius = 4.0;
            r.action_height = 40.0;
        }
        Style::Adwaita => {
            r.radius = 5.0;
            r.panel_radius = 8.0;
            r.font_size = 13.0;
            r.action_height = 42.0;
            r.thumb = Thumb::Round;
        }
        Style::Libadwaita => {
            r.radius = 12.0;
            r.panel_radius = 14.0;
            r.font_size = 13.0;
            r.action_height = 46.0;
            r.radio_choices = false;
            r.toggle = Toggle::Slide;
            r.thumb = Thumb::Round;
        }
        _ => unreachable!("Unix style registry"),
    }

    r
}

pub(super) fn face(cx: &mut PaintContext<'_>, face: Face, r: Recipe, v: Visual, z: u32) {
    let c = r.colors;
    let active = v.enabled && (r.style == Style::Libadwaita && v.action || v.selected && !r.radio_choices);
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
        base.lerp(c.accent, 0.12)
    } else {
        base
    };

    match r.style {
        Style::Warp => {
            painting::bevel(cx, face.rect, fill, v.pressed || v.selected, z);

            if z == 1 {
                cx.scene
                    .push_rect(RectF::new(face.rect.x + 4.0, face.rect.y + 5.0, 4.0, (face.rect.height - 10.0).max(0.0)), c.accent, 3, None);
            }
        }
        Style::Cde | Style::Motif => {
            painting::bevel(cx, face.rect, fill, v.pressed || v.selected, z);

            if z == 1 {
                border(cx, Face::new(painting::inset(face.rect, 3.0), 0.0), c.muted, 1.0, 3);
            }
        }
        Style::OpenLook => {
            painting::rounded(cx, face.rect, fill, face.radius, z);
            border(cx, face, c.ink, 1.0, z + 1);
            let inner = Face::new(painting::inset(face.rect, 3.0), (face.radius - 3.0).max(0.0));
            border(cx, inner, if v.pressed { c.ink } else { c.muted }, 1.0, if z == 1 { 3 } else { 4 });
        }
        Style::Athena => {
            cx.scene.push_rect(face.rect, if v.pressed { c.ink } else { fill }, z, None);
            border(cx, face, c.ink, if v.hovered { 2.0 } else { 1.0 }, z + 1);
        }
        Style::Clearlooks => {
            gradient(cx, face, fill.lerp(Color::WHITE, 0.6), fill.lerp(c.muted, 0.18), z);
            border(cx, face, if v.hovered { c.accent } else { c.muted }, 1.0, z + 1);
        }
        Style::Adwaita => {
            gradient(cx, face, fill.lerp(Color::WHITE, 0.35), fill.lerp(c.muted, 0.08), z);
            border(cx, face, if v.hovered { c.accent } else { c.muted.with_alpha(0.6) }, 1.0, z + 1);
        }
        Style::Libadwaita => {
            if z == 1 && !v.pressed {
                cx.scene
                    .push_shadow(face.rect, face.radius, ShadowMode::Drop, (0.0, 1.0), 0.0, 4.0, c.ink.with_alpha(0.12), 0, None);
            }

            painting::rounded(cx, face.rect, fill, face.radius, z);
            border(cx, face, if v.hovered { c.accent } else { c.muted.with_alpha(0.25) }, 1.0, z + 1);
        }
        _ => unreachable!("Unix paint dispatch"),
    }
}
