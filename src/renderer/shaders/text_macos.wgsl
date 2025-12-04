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

@group(0) @binding(0)
var atlas_tex: texture_2d<f32>;

@group(0) @binding(1)
var atlas_sampler: sampler;

// Bindings 2-3 declared but unused on macOS (kept for bind group compatibility)
@group(0) @binding(2)
var bg_tex: texture_2d<f32>;

@group(0) @binding(3)
var bg_sampler: sampler;

@vertex
fn vs_main(input: VertexInput) -> VSOut {
    var output: VSOut;
    output.pos = vec4<f32>(input.position, 0.0, 1.0);
    output.uv = input.uv;
    output.color = input.color;
    return output;
}

// Simple grayscale mask shader for macOS
// CoreText rasterizes high-quality AA glyphs - we just apply as mask
@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
    // Sample coverage from atlas (RGB channels contain coverage)
    let cov = textureSample(atlas_tex, atlas_sampler, in.uv);

    // Average RGB to get grayscale coverage
    // (CoreText LCD glyphs have per-channel values, averaging gives smooth AA)
    let alpha = (cov.r + cov.g + cov.b) / 3.0;

    // Foreground color from vertex
    let fg = in.color.rgb;

    // Simple mask: fg * alpha, with premultiplied output
    return vec4(fg * alpha, alpha);
}
