struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) screen_uv: vec2<f32>,
    @location(4) downsample_u: f32,     // R-010B FIX: Per-glyph downsample offset
}

struct VSOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) screen_uv: vec2<f32>,
    @location(3) downsample_u: f32,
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
    output.screen_uv = input.screen_uv;
    output.downsample_u = input.downsample_u;
    return output;
}

// R-010: LCD-AA compositing with background sampling and gamma compensation
// R-010B FIX: Per-glyph downsample offset eliminates baseline drift
@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
    // R-010B FIX: Use per-glyph offset instead of global atlas_texel
    let offset = in.downsample_u;

    let cov0 = textureSample(atlas_tex, atlas_sampler, in.uv);
    let cov1 = textureSample(atlas_tex, atlas_sampler, in.uv + vec2<f32>(offset, 0.0));
    let cov2 = textureSample(atlas_tex, atlas_sampler, in.uv - vec2<f32>(offset, 0.0));

    // Average the three samples
    let cov = (cov0 + cov1 + cov2) / 3.0;

    // R-010: Apply gamma compensation for weight
    let gamma_inv = 1.0 / text_globals.text_gamma;
    let cov_shaped = pow(cov.rgb, vec3<f32>(gamma_inv, gamma_inv, gamma_inv));

    // Sample background from prepass texture
    let bg = textureSample(bg_tex, bg_sampler, in.screen_uv).rgb;

    // Foreground color from vertex
    let fg = in.color.rgb;

    // Per-channel LCD compositing
    let out_rgb = mix(bg, fg, cov_shaped);

    // Alpha = max coverage channel
    let alpha = max(max(cov_shaped.r, cov_shaped.g), cov_shaped.b);

    // Output premultiplied RGBA
    return vec4(out_rgb * alpha, alpha);
}
