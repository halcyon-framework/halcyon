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
// R-010B: Added atlas_texel for downsample kernel
struct TextGlobals {
    text_gamma: f32,
    atlas_texel: f32,  // 1.0 / atlas_width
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
// R-010B: 3-sample horizontal downsample for sharp LCD text from 2× oversampled atlas
// CoreText rasterizes high-quality AA glyphs - we apply gamma compensation for weight
@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
    // R-010B: Downsample kernel - sample center and ±0.5 texel horizontally
    // Offset = 0.5 / oversample = 0.5 / 2.0 = 0.25 texels in oversampled space
    // In UV space: offset = 0.25 * atlas_texel
    let offset = text_globals.atlas_texel * 0.25;

    let cov0 = textureSample(atlas_tex, atlas_sampler, in.uv);
    let cov1 = textureSample(atlas_tex, atlas_sampler, in.uv + vec2<f32>(offset, 0.0));
    let cov2 = textureSample(atlas_tex, atlas_sampler, in.uv + vec2<f32>(-offset, 0.0));

    // Average the three samples
    let cov = (cov0 + cov1 + cov2) / 3.0;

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
