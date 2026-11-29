use crate::core::paint::Color;

fn luminance(color: Color) -> f32 {
    0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
}

pub(crate) fn contrast_ratio(a: Color, b: Color) -> f32 {
    let a = luminance(a);
    let b = luminance(b);
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn display_sample(color: Color) -> Color {
    let channel = |linear: f32| {
        let srgb = if linear <= 0.0031308 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        };
        (srgb.clamp(0.0, 1.0) * 255.0).round() / 255.0
    };
    Color::from_srgb(
        channel(color.r),
        channel(color.g),
        channel(color.b),
        color.a,
    )
}

fn legible(source: Color, fill: Color) -> bool {
    // Keep the same threshold after ordinary sRGB pixel rounding. Otherwise
    // an exact floating-point threshold can produce a sub-threshold real pixel.
    contrast_ratio(source, fill) >= 4.5
        && contrast_ratio(display_sample(source), display_sample(fill)) >= 4.5
}

/// Minimal bounded linear-light adjustment, shared only by the admitted
/// compact readout and full-cell Bool color dispositions.
pub(crate) fn contrasted_color(source: Color, fill: Color, dark: bool) -> Color {
    if legible(source, fill) {
        return source;
    }
    let preferred = if dark { Color::WHITE } else { Color::BLACK };
    let other = if dark { Color::BLACK } else { Color::WHITE };
    let endpoint = if legible(preferred, fill)
        || contrast_ratio(preferred, fill) >= contrast_ratio(other, fill)
    {
        preferred
    } else {
        other
    };
    let mut low = 0.0;
    let mut high = 1.0;
    for _ in 0..24 {
        let mid = (low + high) * 0.5;
        if legible(source.lerp(endpoint, mid), fill) {
            high = mid;
        } else {
            low = mid;
        }
    }
    let mut resolved = source.lerp(endpoint, high);
    resolved.a = source.a;
    resolved
}
