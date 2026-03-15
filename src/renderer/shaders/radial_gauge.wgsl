// RFC-HAL-278: Radial gauge shader — circular arc/ring display
//
// Draws a circular arc on a single quad. The fill parameter drives arc extent
// from 0.0 (empty) to 1.0 (full circle). Arc starts at top (12 o'clock),
// goes clockwise. Anti-aliased ring edges via smoothstep.

struct Globals {
    view_proj:    mat4x4<f32>,
    surface_size: vec2<f32>,
    time_seconds: f32,
    flags:        u32,
};

struct RadialGaugeParams {
    track_color:  vec4<f32>,
    fill_color:   vec4<f32>,
    rect_origin:  vec2<f32>,
    rect_size:    vec2<f32>,
    fill:         f32,
    thickness:    f32,
    _pad:         vec2<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> params: RadialGaugeParams;

struct VertexInput {
    @location(0) position: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0)       uv:           vec2<f32>,
};

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    let world_pos = params.rect_origin + in.position * params.rect_size;
    out.clip_position = globals.view_proj * vec4<f32>(world_pos, 0.0, 1.0);
    out.uv = in.position;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Center UV at (0.5, 0.5), remap to [-1, 1]
    let centered = (in.uv - vec2<f32>(0.5)) * 2.0;
    let dist = length(centered);

    // Angle: top-center = 0, clockwise
    let angle = atan2(-centered.x, centered.y);
    // Normalize angle to [0, 1] (0 = top, 1 = full circle)
    let norm_angle = (angle + 3.14159265) / (2.0 * 3.14159265);

    // Ring mask: outer radius = 1.0, inner radius = 1.0 - thickness*2
    let outer = 1.0;
    let inner = outer - params.thickness * 2.0;

    // Anti-alias edges
    let aa = 0.02;
    let ring_aa = smoothstep(inner - aa, inner + aa, dist) * (1.0 - smoothstep(outer - aa, outer + aa, dist));

    if (ring_aa < 0.001) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    // Fill arc vs track
    let is_filled = step(norm_angle, params.fill);
    let color = mix(params.track_color, params.fill_color, is_filled);

    return vec4<f32>(color.rgb, color.a * ring_aa);
}
