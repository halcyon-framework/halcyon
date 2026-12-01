// Opt-in reference-E V3. V1/V2 remain separate, reproducible material sources.
struct Material {
    half_size: vec2<f32>,
    center: vec2<f32>,
    pixels_per_logical_unit: f32,
    radius: f32,
    hover_progress: f32,
    press_progress: f32,
    base_linear: vec4<f32>,
    light_linear: vec4<f32>,
    shadow: vec4<f32>,
}

@group(0) @binding(0) var<uniform> material: Material;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0),
    );
    return vec4<f32>(positions[index], 0.0, 1.0);
}

fn rounded_distance(p: vec2<f32>) -> f32 {
    let q = abs(p) - material.half_size + vec2<f32>(material.radius);
    return length(max(q, vec2<f32>(0.0)))
        + min(max(q.x, q.y), 0.0) - material.radius;
}

fn outward_normal(p: vec2<f32>) -> vec2<f32> {
    let step = 0.25;
    let gradient = vec2<f32>(
        rounded_distance(p + vec2<f32>(step, 0.0))
            - rounded_distance(p - vec2<f32>(step, 0.0)),
        rounded_distance(p + vec2<f32>(0.0, step))
            - rounded_distance(p - vec2<f32>(0.0, step)),
    ) / (2.0 * step);
    return gradient / max(length(gradient), 0.000001);
}

fn srgb_to_linear(value: f32) -> f32 {
    return select(pow((value + 0.055) / 1.055, 2.4), value / 12.92, value <= 0.04045);
}

fn linear_to_srgb(value: f32) -> f32 {
    return select(1.055 * pow(value, 1.0 / 2.4) - 0.055, 12.92 * value, value <= 0.0031308);
}

// V3's two explicit material bases stay on opposite sides of this sRGB midpoint.
fn is_light_v3() -> bool {
    return material.base_linear.r >= srgb_to_linear(0.5);
}

// HAL-012's normalized face profile, in encoded RGB levels and downward t.
const LIGHT_V3_FACE = array<vec4<f32>, 11>(
    vec4<f32>(198.0, 198.0, 198.0, 0.000),
    vec4<f32>(198.0, 198.0, 198.0, 0.100),
    vec4<f32>(197.0, 198.0, 198.0, 0.150),
    vec4<f32>(195.0, 196.0, 195.0, 0.250),
    vec4<f32>(191.0, 192.0, 191.0, 0.375),
    vec4<f32>(187.0, 189.0, 188.0, 0.500),
    vec4<f32>(185.0, 186.0, 186.0, 0.625),
    vec4<f32>(183.0, 184.0, 184.0, 0.750),
    vec4<f32>(183.0, 183.0, 183.0, 0.875),
    vec4<f32>(182.0, 182.0, 182.0, 0.900),
    vec4<f32>(181.0, 181.0, 181.0, 1.000),
);

fn light_v3_face_levels(t: f32) -> vec3<f32> {
    let position = clamp(t, 0.0, 1.0);
    var before = LIGHT_V3_FACE[0];
    for (var i = 1u; i < 11u; i++) {
        let after = LIGHT_V3_FACE[i];
        if position <= after.w {
            return mix(before.rgb, after.rgb, (position - before.w) / (after.w - before.w));
        }
        before = after;
    }
    return before.rgb;
}

fn grain_hash(cell: vec2<f32>) -> f32 {
    return fract(sin(dot(cell, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn grain_noise(uv: vec2<f32>) -> f32 {
    let cell = floor(uv);
    let f = fract(uv);
    let blend = f * f * (vec2<f32>(3.0) - 2.0 * f);
    return mix(
        mix(grain_hash(cell), grain_hash(cell + vec2<f32>(1.0, 0.0)), blend.x),
        mix(grain_hash(cell + vec2<f32>(0.0, 1.0)),
            grain_hash(cell + vec2<f32>(1.0, 1.0)), blend.x), blend.y,
    ) - 0.5;
}

fn face_grain(p: vec2<f32>) -> f32 {
    // Material-local UVs are independent of screen location and frame/time.
    // Attenuate the fine octave by its actual pixel footprint at both scales.
    let material_uv = (p + material.half_size) / (2.0 * material.half_size);
    let material_position = material_uv * (2.0 * material.half_size);
    let fine_uv = material_position * vec2<f32>(0.42, 1.7);
    let footprint = max(fwidth(fine_uv.x), fwidth(fine_uv.y));
    let fine_weight = 1.0 - smoothstep(0.5, 1.25, footprint);
    return 2.0 * (0.80 * grain_noise(material_position * vec2<f32>(0.20, 0.65))
        + 0.20 * fine_weight * grain_noise(fine_uv));
}

@fragment
fn fs_shadow(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let p = pixel.xy / material.pixels_per_logical_unit - material.center;
    let shifted = p - material.shadow.xy;
    let outside = max(rounded_distance(shifted), 0.0);
    if is_light_v3() {
        // The falloff is shortest above and beside the face. Both extents fit
        // the existing finite E, including its smallest admitted top outset.
        let below = max(outward_normal(shifted).y, 0.0);
        let distance = outside / material.shadow.z;
        let reach = 2.8 + 0.5 * below;
        let tail = 1.0 - smoothstep(reach - 0.9, reach, distance);
        let alpha = material.shadow.w * mix(1.0, 0.45, material.press_progress)
            * mix(0.20, 1.0, below) * exp(-distance) * tail;
        return vec4<f32>(0.0, 0.0, 0.0, alpha);
    }
    let tail = 1.0 - smoothstep(2.5 * material.shadow.z, 3.0 * material.shadow.z, outside);
    // Direction changes opacity, never the admitted finite shadow support.
    let direction = 0.75 + 0.25
        * max(dot(outward_normal(shifted), normalize(vec2<f32>(0.65, 0.76))), 0.0);
    let alpha = material.shadow.w * mix(1.0, 0.45, material.press_progress) * direction
        * exp(-0.5 * outside * outside / (material.shadow.z * material.shadow.z)) * tail;
    return vec4<f32>(0.0, 0.0, 0.0, alpha);
}

fn light_v3_face(p: vec2<f32>, d: f32, normal: vec2<f32>, coverage: f32, grain: f32) -> vec3<f32> {
    let press = material.press_progress;
    let t = (p.y + material.half_size.y) / (2.0 * material.half_size.y);
    let up = max(-normal.y, 0.0);
    let down = max(normal.y, 0.0);
    let side = 1.0 - up - down;
    let inward = -d;

    let top_glint = smoothstep(0.78, 1.12, inward) * (1.0 - smoothstep(1.45, 2.4, inward));
    let side_glint = smoothstep(1.18, 1.63, inward) * (1.0 - smoothstep(2.0, 2.8, inward));
    let levels = light_v3_face_levels(mix(t, 1.0 - t, press)) - 7.0 * press;
    let lifted = mix(levels, vec3<f32>(225.0 - 7.0 * press), top_glint * mix(up, down, press));
    let highlighted = mix(lifted, vec3<f32>(192.0 - 7.0 * press), side_glint * side);
    // Leave room for 8-bit encoding while keeping the material-local grain.
    let encoded = (highlighted + 0.9 * grain) / 255.0;
    let face = vec3<f32>(srgb_to_linear(encoded.r), srgb_to_linear(encoded.g), srgb_to_linear(encoded.b));

    // Calibrated pre-composite rim values. Compensate for the uncovered
    // fraction at the existing AA boundary without changing that coverage.
    let uncovered = 1.0 - coverage;
    let upper_edge = max(0.0, srgb_to_linear(160.0 / 255.0) - 0.35 * uncovered);
    let side_edge = max(0.0, srgb_to_linear(140.0 / 255.0) - 1.3 * uncovered * uncovered);
    let lower_edge = max(0.0, srgb_to_linear(126.0 / 255.0) - 0.045 * uncovered);
    let edge = mix(upper_edge, lower_edge, press) * up + side_edge * side
        + mix(lower_edge, upper_edge, press) * down;
    let core = 0.64 * up + 0.92 * side + 0.82 * down;
    let shoulder = 0.94 * up + 1.24 * side + 1.27 * down;
    let contact = (1.0 - smoothstep(core, shoulder, inward))
        * (1.0 - down * smoothstep(0.0, 0.22, d));
    return mix(face, vec3<f32>(edge), contact);
}

@fragment
fn fs_face(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let p = pixel.xy / material.pixels_per_logical_unit - material.center;
    let d = rounded_distance(p);
    let aa = max(fwidth(d), 0.5 / material.pixels_per_logical_unit);
    let coverage = 1.0 - smoothstep(-aa, aa, d);
    let normal = outward_normal(p);
    let grain = face_grain(p);
    if is_light_v3() {
        let face = light_v3_face(p, d, normal, coverage, grain);
        return vec4<f32>(face * coverage, coverage);
    }

    let upper = 1.0 - smoothstep(-material.half_size.y, 0.0, p.y);
    let lower = smoothstep(0.0, material.half_size.y, p.y);
    let relief = 1.0 - smoothstep(0.65, 2.0, max(-d, 0.0));
    let bright_rim = relief * max(dot(normal, normalize(vec2<f32>(-0.25, -0.97))), 0.0);
    let dark_rim = relief * max(dot(normal, normalize(vec2<f32>(0.20, 0.98))), 0.0);
    let raised = material.light_linear.x * upper - material.light_linear.y * lower
        + material.light_linear.z * bright_rim - material.light_linear.w * dark_rim;
    let concave = -1.25 * material.light_linear.x * upper
        + 0.70 * material.light_linear.y * lower
        - material.light_linear.w * bright_rim + material.light_linear.z * dark_rim
        - (0.06 * material.base_linear.r + 0.004);

    let base_srgb = linear_to_srgb(material.base_linear.r);
    let grain_linear = srgb_to_linear(clamp(base_srgb + grain * (1.35 / 255.0), 0.0, 1.0))
        - material.base_linear.r;
    let lighting = mix(raised, concave, material.press_progress) + grain_linear;
    let bulk = clamp(material.base_linear.rgb + vec3<f32>(lighting), vec3<f32>(0.0), vec3<f32>(1.0));

    // A thin material perimeter inside the SAME SDF face; no FocusCue/stroke node.
    let inner = 1.0 - smoothstep(-aa, aa, d + mix(0.65, 0.75, material.press_progress));
    let perimeter = clamp((coverage - inner) / max(coverage, 0.000001), 0.0, 1.0);
    let edge_srgb = select(134.0 / 255.0, 32.0 / 255.0, base_srgb < 0.5);
    let edge = vec3<f32>(srgb_to_linear(edge_srgb));
    let face = mix(bulk, edge, perimeter);
    return vec4<f32>(face * coverage, coverage);
}
