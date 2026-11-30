// R-012 premultiplied-linear color stops, padded to 32 bytes.
struct GradientStop {
    color: vec4<f32>,
    offset: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
}

fn sample_gradient_stops(stops: array<GradientStop, 8>, stop_count: u32, t: f32) -> vec4<f32> {
    let tc = clamp(t, 0.0, 1.0);
    var lower_idx = 0u;
    for (var i = 1u; i < stop_count; i = i + 1u) {
        if stops[i].offset <= tc {
            lower_idx = i;
        }
    }
    let upper_idx = min(lower_idx + 1u, stop_count - 1u);
    let lower = stops[lower_idx];
    let upper = stops[upper_idx];
    let range = upper.offset - lower.offset;
    var factor: f32;
    if range > 0.0 {
        factor = clamp((tc - lower.offset) / range, 0.0, 1.0);
    } else {
        factor = 0.0;
    }
    return mix(lower.color, upper.color, factor);
}
