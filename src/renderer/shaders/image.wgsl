// RFC-HAL-085: Image Pipeline Shader
// Alpha model: PREMULTIPLIED - all outputs are (r*a, g*a, b*a, a)
// Blend state: One / OneMinusSrcAlpha (premultiplied alpha blending)

// RFC-HAL-085 Section 6.1: Canonical Global Uniforms
struct Globals {
    view_proj: mat4x4<f32>,     // Absolute Logical → NDC
    surface_size: vec2<f32>,    // physical pixels
    time_seconds: f32,          // RFC-HAL-041
    flags: u32,                 // global debug toggles
}

// RFC-HAL-085 INV-SHADER-BIND-0: group(0)=Globals binding(0) ONLY
@group(0) @binding(0)
var<uniform> globals: Globals;

// RFC-HAL-085 Section 7.2: Image pipeline resources at group(1)
@group(1) @binding(0)
var image_tex: texture_2d<f32>;

@group(1) @binding(1)
var image_sampler: sampler;

// RFC-HAL-085: Vertex input for image quads
struct VertexInput {
    @location(0) position: vec2<f32>,  // Absolute Logical coords
    @location(1) uv: vec2<f32>,        // Texture coordinates
    @location(2) color: vec4<f32>,     // Tint color (premultiplied RGBA)
}

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    output.position = globals.view_proj * vec4<f32>(input.position, 0.0, 1.0);
    output.uv = input.uv;
    output.color = input.color;
    return output;
}

// RFC-HAL-085 INV-SHADER-IMG-1: Sampled texel treated as premultiplied RGBA at output
@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let tex_color = textureSample(image_tex, image_sampler, input.uv);

    // Apply tint color (both are premultiplied)
    // Result: tint.rgb * tex.a * tint.a, tint.a * tex.a
    let final_color = vec4<f32>(
        input.color.rgb * tex_color.a,
        input.color.a * tex_color.a
    ) * tex_color;

    return final_color;
}
