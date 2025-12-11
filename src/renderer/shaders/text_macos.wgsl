struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) screen_uv: vec2<f32>,  // Unused on macOS but kept for vertex layout compatibility
}

struct VSOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

// R-010: Text globals uniform for gamma-aware rendering
struct TextGlobals {
    text_gamma: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
}

@group(0) @binding(0)
var atlas_tex: texture_2d<f32>;

@group(0) @binding(1)
var atlas_sampler: sampler;

// Bindings 2-3 declared but unused on macOS (kept for bind group compatibility)
@group(0) @binding(2)
var bg_tex: texture_2d<f32>;

@group(0) @binding(3)
var bg_sampler: sampler;

@group(0) @binding(4)
var<uniform> text_globals: TextGlobals;

@vertex
fn vs_main(input: VertexInput) -> VSOut {
    var output: VSOut;
    output.pos = vec4<f32>(input.position, 0.0, 1.0);
    output.uv = input.uv;
    output.color = input.color;
    return output;
}

// R-010: Gamma-aware grayscale mask shader for macOS
// CoreText rasterizes high-quality AA glyphs - we apply gamma compensation for weight
@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
    // Sample coverage from atlas (RGB channels contain coverage)
    let cov = textureSample(atlas_tex, atlas_sampler, in.uv);

    // Average RGB to get grayscale coverage
    // (CoreText LCD glyphs have per-channel values, averaging gives smooth AA)
    let cov_raw = (cov.r + cov.g + cov.b) / 3.0;

    // R-010: Gamma compensation to thicken strokes slightly
    // Convert coverage to approximate linear for proper blending
    let cov_lin = pow(cov_raw, 1.0 / text_globals.text_gamma);

    // Foreground color from vertex
    let fg = in.color.rgb;

    // Simple mask: fg * coverage, with premultiplied output
    return vec4(fg * cov_lin, cov_lin);
}
