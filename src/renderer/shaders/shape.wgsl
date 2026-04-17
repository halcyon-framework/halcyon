// SPEC-R-003: GPU Path Rendering Shader (Stage 1 Placeholder)
//
// This shader will implement SDF-based shape rendering in future stages.
// Stage 1 provides compilable stubs only - no actual rendering logic.
//
// Future stages will add:
// - Circle SDF: length(p - center) - radius
// - Ellipse SDF: scaled circle distance
// - Line SDF: point-to-segment distance
// - Anti-aliased edge smoothing

// Placeholder vertex input (will be expanded in Stage 2+)
struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
}

// Placeholder vertex output
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
}

// Placeholder vertex shader
@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    output.position = vec4<f32>(input.position, 0.0, 1.0);
    output.color = input.color;
    return output;
}

// Placeholder fragment shader
@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    // Stage 1: Return transparent (no rendering)
    // TODO (Stage 2+): Implement SDF evaluation and anti-aliasing
    return vec4<f32>(0.0, 0.0, 0.0, 0.0);
}
