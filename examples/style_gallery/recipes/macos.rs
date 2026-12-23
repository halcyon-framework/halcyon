//! Shared Aqua and modern rounded constructions; no native controls or vendor assets.

use super::{Recipe, Style, Thumb, Toggle, Visual, border, gradient, palette};
use crate::{geometry::Face, model::Family, painting};
use halcyon::core::{
    math::RectF,
    paint::{Color, ShadowMode},
    widget::PaintContext,
};

pub(super) fn recipe(family: Family) -> Recipe {
    let (style, colors) = match family {
        Family::Leopard => (Style::Aqua, palette(0xd8d9dc, 0xf0f1f3, 0x24262b, 0x7d838c, 0x3d81c9)),
        Family::SnowLeopard => (Style::Aqua, palette(0xe5e6e8, 0xfafbfc, 0x25272a, 0x8d939b, 0x458dd3)),
        Family::BigSur => (Style::MacModern, palette(0xeeeeef, 0xffffff, 0x26262a, 0x8b8b92, 0x0a79e8)),
        Family::ModernMac => (Style::MacModern, palette(0xf5f5f7, 0xffffff, 0x1d1d1f, 0x89898e, 0x147efb)),
        _ => unreachable!("finite macOS registry dispatch"),
    };

    let mut r = Recipe::new(style, colors);
    r.font_size = 13.0;
    r.thumb = if style == Style::Aqua { Thumb::Pill } else { Thumb::Round };
    r.radius = if style == Style::Aqua {
        1000.0
    } else if family == Family::BigSur {
        10.0
    } else {
        7.0
    };
    r.panel_radius = if style == Style::Aqua { 6.0 } else { 14.0 };
    r.action_height = if style == Style::Aqua { 36.0 } else { 42.0 };
    r.radio_choices = false;
    r.toggle = if style == Style::MacModern { Toggle::Slide } else { Toggle::Check };
    r.gloss = if family == Family::SnowLeopard { 0.55 } else { 0.42 };

    r
}

pub(super) fn face(cx: &mut PaintContext<'_>, face: Face, r: Recipe, v: Visual, z: u32) {
    let c = r.colors;
    let active = v.enabled && (v.action || v.selected);
    let base = if !v.enabled {
        c.body
    } else if active || z == 2 && r.style == Style::Aqua {
        c.accent
    } else {
        c.face
    };

    let fill = if v.pressed {
        base.lerp(c.ink, 0.22)
    } else if v.hovered {
        base.lerp(c.accent, 0.1)
    } else {
        base
    };

    match r.style {
        Style::Aqua => {
            gradient(cx, face, fill.lerp(Color::WHITE, 0.50), fill.lerp(c.muted, 0.14), z);
            border(cx, face, c.muted, 1.0, z + 1);

            if z == 1 {
                let inner = painting::inset(face.rect, 2.0);
                painting::rounded(cx, RectF::new(inner.x, inner.y, inner.width, inner.height * r.gloss), Color::WHITE.with_alpha(0.5), inner.height * 0.5, 3);
            }
        }
        Style::MacModern => {
            if z == 1 && !v.pressed {
                cx.scene
                    .push_shadow(face.rect, face.radius, ShadowMode::Drop, (0.0, 2.0), 0.0, 5.0, c.ink.with_alpha(0.12), 0, None);
            }

            painting::rounded(cx, face.rect, fill, face.radius, z);
            border(cx, face, if v.hovered { c.accent } else { c.muted.with_alpha(0.4) }, 1.0, z + 1);
        }
        _ => unreachable!("macOS paint dispatch"),
    }
}
