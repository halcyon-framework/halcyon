// SPEC-HAL-085A: Grayscale text pipeline (non-macOS)
// Alpha model: PREMULTIPLIED - all outputs are (r*a, g*a, b*a, a)
// Blend state: One / OneMinusSrcAlpha (premultiplied alpha blending)

// SPEC-HAL-085A Section 5: Canonical Global Uniforms (shared across ALL pipelines)
struct Globals {
    view_proj: mat4x4<f32>,     // Absolute Logical → NDC
    surface_size: vec2<f32>,    // physical pixels
    time_seconds: f32,          // SPEC-HAL-041
    flags: u32,                 // global debug toggles
}

// HAL-085A: Existing text-parameter ABI. Grayscale contrast uses gamma_g.
// The other lanes remain in place for buffer-layout compatibility.
struct TextParams {
    gamma_r: f32,
    gamma_g: f32,
    gamma_b: f32,
    _pad: f32,
}

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) screen_uv: vec2<f32>,
    @location(4) downsample_u: f32,     // Negative selects solid text backgrounds.
}

struct VSOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) screen_uv: vec2<f32>,
    @location(3) downsample_u: f32,
}

// SPEC-HAL-085A Section 5.1: group(0)=Globals binding(0) ONLY
@group(0) @binding(0)
var<uniform> globals: Globals;

// SPEC-HAL-085A Section 6.3: group(1)=pipeline-specific resources
@group(1) @binding(0)
var atlas_tex: texture_2d<f32>;

@group(1) @binding(1)
var atlas_sampler: sampler;

@group(1) @binding(2)
var<uniform> text_params: TextParams;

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

// HAL-085A section 6.3: The atlas contains scalar grayscale coverage.
// Apply one coverage value to foreground RGB and alpha. Spatially separated
// RGB taps would invent color fringes from a monochrome mask.
// The existing negative control value selects solid selection/caret geometry.
@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
    if (in.downsample_u < 0.0) {
        let c = in.color;
        return vec4<f32>(c.rgb * c.a, c.a);
    }

    let coverage = textureSampleLevel(atlas_tex, atlas_sampler, in.uv, 0.0).r;
    let alpha = in.color.a * pow(coverage, 1.0 / text_params.gamma_g);
    return vec4<f32>(in.color.rgb * alpha, alpha);
}
