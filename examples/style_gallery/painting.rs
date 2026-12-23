//! Pure ordinary scene construction. These recipes own no input or domain state.

use halcyon::core::{
    appearance::InputSurfaceAppearance,
    math::{Point, RectF},
    paint::{Color, ColorStop, GradientDef, GradientKind, InvalidSurfaceGradient, RoundedCorners, ShadowMode, SurfaceGradient},
    text_engine::compute_control_text_baseline_y,
    widget::PaintContext,
};

use crate::{
    geometry::{self, Face, ScalarGeometry},
    model::{Family, PROFILES, Values},
    recipes,
};

/// The body/content/accent colors of one local recipe.
#[derive(Clone, Copy)]
pub(super) struct Colors {
    pub body:   Color,
    pub face:   Color,
    pub ink:    Color,
    pub muted:  Color,
    pub accent: Color,
}

/// Keeps the concrete gradient refusal when bridging its non-Error public value.
#[derive(Debug)]
struct EditorGradientError(InvalidSurfaceGradient);

impl std::fmt::Display for EditorGradientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Editor gradient refused: {:?}", self.0)
    }
}

impl std::error::Error for EditorGradientError {}

pub(super) fn colors(family: Family) -> Colors {
    let (body, face, ink, muted, accent) = match family {
        Family::Classic => (0xd8d6cc, 0xe9e7dd, 0x182338, 0x555d68, 0x214f87),
        Family::Soft => (0xe8f0ed, 0xf8fcfa, 0x173b34, 0x53756b, 0x267963),
        Family::Web => (0xf3f4fa, 0xffffff, 0x252647, 0x666782, 0x6251b7),
        Family::Instrument => (0x222a31, 0x39454c, 0xe0ece3, 0xa2b4ad, 0x8edbb3),
        _ => return recipes::recipe(family).colors,
    };

    Colors {
        body:   Color::from_hex(body),
        face:   Color::from_hex(face),
        ink:    Color::from_hex(ink),
        muted:  Color::from_hex(muted),
        accent: Color::from_hex(accent),
    }
}

pub(super) fn inset(rect: RectF, amount: f32) -> RectF {
    RectF::new(rect.x + amount, rect.y + amount, (rect.width - 2.0 * amount).max(0.0), (rect.height - 2.0 * amount).max(0.0))
}

pub(super) fn rounded(cx: &mut PaintContext<'_>, rect: RectF, color: Color, radius: f32, z: u32) {
    cx.scene.push_rounded_rect(rect, color, RoundedCorners::uniform(radius), z, None);
}

/// Uses the painted run's metrics and the existing signed theme baseline policy.
pub(super) fn text(cx: &mut PaintContext<'_>, rect: RectF, value: &str, size: f32, color: Color, centered: bool, z: u32) {
    let run = cx.text_engine.shape(value, size);
    let x = if centered { rect.x + (rect.width - run.width).max(0.0) * 0.5 } else { rect.x };
    let y = rect.y + compute_control_text_baseline_y(rect.height, run.ascent, run.descent, cx.theme.typography.baseline_offset) - run.ascent;

    cx.text_engine.draw(&run, x, y, color, z, cx.scene);
}

/// Raised/sunken edges are real primitives, not another widget or hit target.
pub(super) fn bevel(cx: &mut PaintContext<'_>, rect: RectF, fill: Color, down: bool, z: u32) {
    cx.scene.push_rect(rect, fill, z, None);
    let (light, dark) = if down { (0x777d7d, 0xffffff) } else { (0xffffff, 0x626969) };
    cx.scene
        .push_rect(RectF::new(rect.x, rect.y, rect.width, 2.0), Color::from_hex(light), z + 1, None);
    cx.scene
        .push_rect(RectF::new(rect.x, rect.y + 2.0, 2.0, (rect.height - 4.0).max(0.0)), Color::from_hex(light), z + 1, None);
    cx.scene
        .push_rect(RectF::new(rect.x, rect.y + rect.height - 2.0, rect.width, 2.0), Color::from_hex(dark), z + 1, None);
    cx.scene
        .push_rect(RectF::new(rect.x + rect.width - 2.0, rect.y + 2.0, 2.0, (rect.height - 4.0).max(0.0)), Color::from_hex(dark), z + 1, None);
}

pub(super) fn focus(cx: &mut PaintContext<'_>, face: Face, enabled: bool) {
    if enabled && cx.appearance_facts().is_some_and(|facts| facts.focus_cue_visible()) {
        let contour = face.focus_geometry();
        cx.paint_focus_ring(contour.rect, 1.0, contour.radius);
    }
}

pub(super) fn panel(cx: &mut PaintContext<'_>, rect: RectF, family: Family, values: Values, failure: Option<&str>) {
    let c = colors(family);
    let radius = match family {
        Family::Classic => 0.0,
        Family::Soft => 20.0,
        Family::Web => 10.0,
        Family::Instrument => 5.0,
        _ => recipes::recipe(family).panel_radius,
    };

    rounded(cx, rect, c.body, radius, 1);
    if family == Family::Classic {
        bevel(cx, inset(rect, 1.0), c.body, false, 1);
        cx.scene
            .push_rect(RectF::new(rect.x + 8.0, rect.y + 8.0, rect.width - 16.0, 36.0), c.accent, 3, None);
    }

    let title_color = if family == Family::Classic {
        Color::WHITE
    } else if family.historical() {
        recipes::panel_header(cx, rect, family)
    } else {
        c.ink
    };
    text(cx, RectF::new(rect.x + 18.0, rect.y + 12.0, rect.width - 36.0, 28.0), family.title(), 20.0, title_color, false, 4);
    text(cx, RectF::new(rect.x + 18.0, rect.y + 47.0, rect.width - 36.0, 22.0), family.subtitle(), 11.0, c.muted, false, 4);
    cx.scene
        .push_rect(RectF::new(rect.x + 18.0, rect.y + 77.0, rect.width - 36.0, 1.0), c.muted.with_alpha(0.25), 3, None);
    text(cx, RectF::new(rect.x + 18.0, rect.y + 373.0, rect.width - 36.0, 22.0), "OUTPUT PROFILE", 10.0, c.muted, false, 4);
    text(cx, RectF::new(rect.x + 18.0, rect.y + 520.0, rect.width - 36.0, 24.0), "PANEL NOTE", 10.0, c.muted, false, 4);

    let status = failure
        .map(str::to_owned)
        .unwrap_or_else(|| format!("Level {:.0} / 100  ·  {}", values.level, PROFILES[values.choice as usize]));
    text(cx, RectF::new(rect.x + 18.0, rect.y + 660.0, rect.width - 36.0, 22.0), &status, 11.0, c.muted, false, 4);
}

/// A local appearance value for the real stock editor; no editing implementation is copied.
pub(super) fn editor(family: Family) -> Result<InputSurfaceAppearance, Box<dyn std::error::Error>> {
    let c = colors(family);
    let surface = if family == Family::Instrument { Color::from_hex(0xdce9d5) } else { Color::WHITE };
    let gradient = SurfaceGradient::new(GradientDef {
        kind:  GradientKind::Linear,
        stops: vec![ColorStop { offset: 0.0, color: surface }, ColorStop { offset: 1.0, color: surface }],
        p0:    (0.0, 0.0),
        p1:    (0.0, 1.0),
    })
    .map_err(EditorGradientError)?;
    let radius = match family {
        Family::Classic => 0.0,
        Family::Soft => 12.0,
        Family::Web => 4.0,
        Family::Instrument => 2.0,
        _ => recipes::recipe(family).radius.min(6.0),
    };
    let value = InputSurfaceAppearance::try_new(gradient, c.muted, surface, c.accent, surface, c.accent, radius)?;

    Ok(value)
}

/// Three real numeric digits, formed from passive rectangular LED segments.
pub(super) fn digits(cx: &mut PaintContext<'_>, rect: RectF, value: f32, color: Color) {
    const MASKS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
    let number = value.round_ties_even() as u32;
    let width = rect.width / 3.0;

    for (index, digit) in [number / 100, number / 10 % 10, number % 10].into_iter().enumerate() {
        let x = rect.x + index as f32 * width;
        let w = width - 5.0;
        let h = rect.height;
        let t = 3.0;
        let segments = [
            RectF::new(x + t, rect.y, w - 2.0 * t, t),
            RectF::new(x + w - t, rect.y + t, t, h * 0.5 - t),
            RectF::new(x + w - t, rect.y + h * 0.5, t, h * 0.5 - t),
            RectF::new(x + t, rect.y + h - t, w - 2.0 * t, t),
            RectF::new(x, rect.y + h * 0.5, t, h * 0.5 - t),
            RectF::new(x, rect.y + t, t, h * 0.5 - t),
            RectF::new(x + t, rect.y + h * 0.5 - t * 0.5, w - 2.0 * t, t),
        ];

        for (bit, segment) in segments.into_iter().enumerate() {
            cx.scene
                .push_rect(segment, if MASKS[digit as usize] & (1 << bit) != 0 { color } else { color.with_alpha(0.08) }, 4, None);
        }
    }
}

pub(super) fn dot(cx: &mut PaintContext<'_>, x: f32, y: f32, radius: f32, color: Color, z: u32) {
    cx.scene.push_circle(Point::new(x, y), radius, color, z, None);
}

/// Paints one mounted discrete control without creating child hit regions.
pub(super) fn discrete(
    cx: &mut PaintContext<'_>,
    rect: RectF,
    family: Family,
    role: crate::controls::Role,
    values: Values,
    enabled: bool,
    pressed: bool,
    hovered: bool,
    label: &str,
) {
    use crate::controls::Role;
    let c = colors(family);
    let actual_face = geometry::discrete(family, role, rect, enabled, pressed);
    let selected = match role {
        Role::Action => false,
        Role::Toggle => values.on,
        Role::Choice(index) => values.choice == index,
        Role::Availability => values.controls_enabled,
    };
    let ink = if enabled { c.ink } else { c.muted };
    let face = if !enabled {
        c.body
    } else if pressed {
        c.accent.lerp(c.face, 0.65)
    } else if hovered {
        c.face.lerp(c.accent, 0.12)
    } else {
        c.face
    };

    cx.scene.begin_clip(rect, None);
    if family.historical() {
        recipes::discrete(
            cx,
            family,
            role,
            rect,
            actual_face,
            recipes::Visual {
                enabled,
                pressed: pressed && enabled,
                hovered: hovered && enabled,
                selected,
                action: role == Role::Action,
            },
            label,
        );
        cx.scene.end_clip();
        focus(cx, actual_face, enabled);
        return;
    }

    match family {
        Family::Classic => {
            bevel(cx, actual_face.rect, face, pressed || selected, 0);
            if matches!(role, Role::Toggle | Role::Availability) {
                let box_rect = RectF::new(rect.x + 10.0, rect.y + (rect.height - 18.0) * 0.5, 18.0, 18.0);
                bevel(cx, box_rect, Color::WHITE, true, 2);
                if selected {
                    text(cx, box_rect, "✓", 14.0, c.accent, true, 3);
                }
                text(cx, RectF::new(rect.x + 36.0, rect.y, rect.width - 42.0, rect.height), label, 12.0, ink, false, 4);
            } else {
                if selected {
                    cx.scene
                        .push_rect(RectF::new(rect.x + 7.0, rect.y + rect.height - 6.0, rect.width - 14.0, 3.0), c.accent, 3, None);
                }
                text(cx, rect, label, 12.0, ink, true, 4);
            }
        }
        Family::Soft => {
            if !pressed {
                cx.scene
                    .push_shadow(inset(rect, 3.0), rect.height * 0.5, ShadowMode::Drop, (0.0, 2.0), 0.0, 5.0, c.ink.with_alpha(0.13), 0, None);
            }
            rounded(cx, actual_face.rect, if selected { c.accent.lerp(c.face, 0.75) } else { face }, actual_face.radius, 1);
            if role == Role::Toggle {
                let track = RectF::new(rect.x + rect.width - 65.0, rect.y + 13.0, 50.0, 24.0);
                rounded(cx, track, if selected { c.accent } else { c.muted.with_alpha(0.30) }, 12.0, 2);
                dot(cx, track.x + if selected { 37.0 } else { 13.0 }, track.y + 12.0, 9.0, Color::WHITE, 3);
                text(
                    cx,
                    RectF::new(rect.x + 17.0, rect.y, rect.width - 86.0, rect.height),
                    if selected { "Live output · on" } else { "Live output · off" },
                    12.0,
                    ink,
                    false,
                    4,
                );
            } else {
                text(cx, rect, label, 12.0, ink, true, 4);
            }
        }
        Family::Web => {
            let action = role == Role::Action && enabled;
            let surface = if action {
                if pressed {
                    c.accent.lerp(c.ink, 0.60)
                } else if hovered {
                    c.accent.lerp(c.ink, 0.25)
                } else {
                    c.accent
                }
            } else {
                face
            };
            let surface_rect = actual_face.rect;

            rounded(cx, surface_rect, surface, actual_face.radius, 0);
            cx.scene.push_border_rounded_rect(
                surface_rect,
                if action && pressed {
                    c.ink
                } else if selected || action && hovered {
                    c.accent
                } else {
                    c.muted.with_alpha(0.35)
                },
                if selected || action && (hovered || pressed) { 2.0 } else { 1.0 },
                halcyon::core::paint::RoundedCorners::uniform(actual_face.radius),
                1,
                None,
            );
            let choice = matches!(role, Role::Choice(_));
            if choice || role == Role::Toggle {
                let mark = RectF::new(rect.x + 12.0, rect.y + (rect.height - 18.0) * 0.5, 18.0, 18.0);
                rounded(cx, mark, if selected { c.accent } else { c.body }, 4.0, 2);
                if selected {
                    text(cx, mark, "✓", 13.0, Color::WHITE, true, 3);
                }
                text(cx, RectF::new(rect.x + 42.0, rect.y, rect.width - 52.0, rect.height), label, 12.0, ink, false, 4);
            } else {
                let text_rect = if action && pressed { RectF::new(rect.x, rect.y + 1.0, rect.width, rect.height) } else { rect };
                text(cx, text_rect, label, 13.0, if action { Color::WHITE } else { ink }, true, 4);
            }
        }
        Family::Instrument => {
            rounded(cx, actual_face.rect, Color::from_hex(0x12191e), actual_face.radius, 0);
            let rocker = matches!(role, Role::Toggle | Role::Availability);
            if rocker {
                let half = (rect.width - 8.0) * 0.5;
                rounded(
                    cx,
                    RectF::new(rect.x + 4.0, rect.y + if selected { 5.0 } else { 9.0 }, half, rect.height - 13.0),
                    if selected { c.accent } else { face },
                    2.0,
                    1,
                );
                rounded(
                    cx,
                    RectF::new(rect.x + 4.0 + half, rect.y + if selected { 9.0 } else { 5.0 }, half, rect.height - 13.0),
                    if selected { face } else { c.muted },
                    2.0,
                    1,
                );
                text(
                    cx,
                    RectF::new(rect.x + 4.0, rect.y, half, rect.height),
                    if role == Role::Availability { "ENABLE" } else { "ON" },
                    11.0,
                    if selected { Color::from_hex(0x173b2c) } else { ink },
                    true,
                    4,
                );
                text(cx, RectF::new(rect.x + 4.0 + half, rect.y, half, rect.height), "OFF", 11.0, ink, true, 4);
            } else {
                rounded(cx, inset(rect, if pressed { 5.0 } else { 3.0 }), face, 3.0, 1);
                dot(cx, rect.x + 13.0, rect.y + 11.0, 3.0, if selected || pressed { c.accent } else { c.muted.with_alpha(0.25) }, 3);
                text(cx, rect, label, 11.0, ink, true, 4);
            }
        }
        _ => unreachable!("historical discrete recipes returned above"),
    }

    cx.scene.end_clip();
    focus(cx, actual_face, enabled);
}

/// Paints a scalar's committed value or explicitly labelled reversible preview.
pub(super) fn scalar(cx: &mut PaintContext<'_>, rect: RectF, family: Family, value: f32, enabled: bool, previewing: bool) {
    let c = colors(family);
    let accent = if enabled { c.accent } else { c.muted };
    let shape = geometry::scalar(family, rect, value);

    if family.historical() {
        let ScalarGeometry::Rail { track, thumb } = shape else {
            unreachable!("historical recipes declare a rail");
        };
        cx.scene.begin_clip(rect, None);
        recipes::scalar(cx, family, rect, track, thumb, value, enabled, previewing);
        cx.scene.end_clip();
        focus(cx, shape.focus_face(), enabled);
        return;
    }

    cx.scene.begin_clip(rect, None);
    let caption = format!("{}LEVEL  {:.0} / 100", if previewing { "PREVIEW · " } else { "" }, value);
    text(cx, RectF::new(rect.x + 4.0, rect.y, rect.width - 8.0, 25.0), &caption, 11.0, c.ink, false, 4);

    match shape {
        ScalarGeometry::Rotary { knob } => {
            let center = (knob.rect.x + knob.radius, knob.rect.y + knob.radius);
            for tick in 0..=10 {
                let angle = std::f32::consts::PI * (0.75 + tick as f32 * 0.15);
                dot(cx, center.0 + angle.cos() * 48.0, center.1 + angle.sin() * 48.0, 2.0, c.muted, 1);
            }
            dot(cx, center.0, center.1, knob.radius, Color::from_hex(0x0d151a), 1);
            dot(cx, center.0, center.1 - 2.0, 31.0, c.face, 2);
            let angle = std::f32::consts::PI * (0.75 + value / 100.0 * 1.5);
            for step in 1..=8 {
                dot(cx, center.0 + angle.cos() * step as f32 * 3.0, center.1 + angle.sin() * step as f32 * 3.0, 1.6, accent, 3);
            }

            let readout = RectF::new(rect.x + 130.0, rect.y + 37.0, (rect.width - 140.0).max(40.0), 48.0);
            rounded(cx, inset(readout, -5.0), Color::from_hex(0x0d1712), 3.0, 1);
            digits(cx, inset(readout, 3.0), value, accent);
            for index in 0..12 {
                let x = readout.x + index as f32 * readout.width / 12.0;
                cx.scene.push_rect(
                    RectF::new(x, rect.y + 102.0, (readout.width / 12.0 - 2.0).max(1.0), 11.0),
                    if (index as f32) < value / 100.0 * 12.0 { accent } else { accent.with_alpha(0.12) },
                    3,
                    None,
                );
            }
            text(cx, RectF::new(rect.x, rect.y + 128.0, rect.width, 18.0), "Drag up / down  ·  Arrow keys", 10.0, c.muted, true, 4);
        }
        ScalarGeometry::Rail { track, thumb } => {
            match family {
                Family::Classic => {
                    bevel(cx, inset(track, -3.0), c.face, true, 0);
                    for i in 0..=10 {
                        cx.scene.push_rect(
                            RectF::new(track.x + track.width * i as f32 / 10.0, track.y + 15.0, 1.0, if i % 5 == 0 { 14.0 } else { 7.0 }),
                            c.muted,
                            1,
                            None,
                        );
                    }
                    bevel(cx, thumb.rect, c.face, previewing, 2);
                }
                Family::Soft => {
                    rounded(cx, track, c.muted.with_alpha(0.18), 9.0, 0);
                    rounded(cx, RectF::new(track.x, track.y, (track.width * value / 100.0).max(1.0), track.height), accent.with_alpha(0.65), 9.0, 1);
                    dot(cx, thumb.rect.x + thumb.radius, thumb.rect.y + thumb.radius, thumb.radius, c.face, 2);
                    dot(cx, thumb.rect.x + thumb.radius, thumb.rect.y + thumb.radius, 6.0, accent, 3);
                }
                Family::Web => {
                    for i in 0..20 {
                        let x = track.x + track.width * i as f32 / 20.0;
                        rounded(
                            cx,
                            RectF::new(x, track.y, track.width / 20.0 - 3.0, 17.0),
                            if i as f32 * 5.0 < value { accent } else { c.muted.with_alpha(0.16) },
                            2.0,
                            1,
                        );
                    }
                    dot(cx, thumb.rect.x + thumb.radius, thumb.rect.y + thumb.radius, thumb.radius, accent, 2);
                }
                Family::Instrument => {}
                _ => unreachable!("historical scalar recipes returned above"),
            }
            text(
                cx,
                RectF::new(rect.x + 12.0, rect.y + 111.0, rect.width - 24.0, 23.0),
                match family {
                    Family::Classic => "Drag ruler  ·  Arrow keys: 1",
                    Family::Soft => "Drag relative  ·  Arrow keys: 1",
                    Family::Web => "Drag steps  ·  Arrow keys: 5",
                    Family::Instrument => "",
                    _ => unreachable!("historical scalar hint returned above"),
                },
                10.0,
                c.muted,
                true,
                4,
            );
        }
    }

    cx.scene.end_clip();
    focus(cx, shape.focus_face(), enabled);
}
