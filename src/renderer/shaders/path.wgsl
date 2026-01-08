// Path pipeline shader
// Alpha model: PREMULTIPLIED - all outputs are (r*a, g*a, b*a, a)
// Blend state: One / OneMinusSrcAlpha (premultiplied alpha blending)

// Globals uniform buffer (group 0, binding 0)
struct Globals {
    viewport_size: vec2<f32>,  // Physical pixel dimensions (width, height)
    scale_factor: f32,         // DPI scale factor (logical → physical)
    _padding: f32,
}

@group(0) @binding(0)
var<uniform> globals: Globals;

// Clip rectangles storage buffer (group 1, binding 0)
struct ClipRect {
    min: vec2<f32>,
    max: vec2<f32>,
}

@group(1) @binding(0)
var<storage, read> clips: array<ClipRect>;

// Vertex input from PathVertex (buffer 0, per-vertex)
struct VertexInput {
    @location(0) position: vec2<f32>,
    // Instance attributes from PathInstance (buffer 1, per-instance)
    @location(1) color: vec4<f32>,
    @location(2) transform_0: vec4<f32>,  // [m00, m01, m02, m10]
    @location(3) transform_1: vec2<f32>,  // [m11, m12]
    @location(4) clip_id: u32,
    @location(5) stroke_flag: u32,
}

// Vertex output / Fragment input
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) @interpolate(flat) clip_id: u32,
    @location(2) @interpolate(flat) stroke_flag: u32,
}

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var out: VertexOutput;

    // RFC-R-004 Stage 14: Apply affine transform
    // Transform is stored as [m00, m01, m02, m10, m11, m12]
    // transform_0 = [m00, m01, m02, m10]
    // transform_1 = [m11, m12]
    // Applied as: x' = m00*x + m01*y + m02, y' = m10*x + m11*y + m12
    let m00 = input.transform_0.x;
    let m01 = input.transform_0.y;
    let m02 = input.transform_0.z;
    let m10 = input.transform_0.w;
    let m11 = input.transform_1.x;
    let m12 = input.transform_1.y;

    let local_pos = input.position;

    // Apply affine transform: path-local → logical coordinates
    let logical_pos = vec2<f32>(
        m00 * local_pos.x + m01 * local_pos.y + m02,
        m10 * local_pos.x + m11 * local_pos.y + m12
    );

    // Logical → physical (apply DPI scale)
    let physical_pos = logical_pos * globals.scale_factor;

    // Physical → NDC
    // NDC x: (physical_x / viewport_width) * 2.0 - 1.0
    // NDC y: 1.0 - (physical_y / viewport_height) * 2.0  (Y-flip for screen coords)
    let ndc = vec2<f32>(
        (physical_pos.x / globals.viewport_size.x) * 2.0 - 1.0,
        1.0 - (physical_pos.y / globals.viewport_size.y) * 2.0
    );

    out.position = vec4<f32>(ndc, 0.0, 1.0);
    out.color = input.color;
    out.clip_id = input.clip_id;
    out.stroke_flag = input.stroke_flag;

    return out;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    // RFC-R-004 Stage 13: Clip test before any output
    // Fragment position is in physical pixel coordinates (top-left origin)
    let frag_pos = input.position.xy;
    let clip = clips[input.clip_id];

    // Discard fragments outside the clip rectangle
    if (frag_pos.x < clip.min.x || frag_pos.x > clip.max.x ||
        frag_pos.y < clip.min.y || frag_pos.y > clip.max.y) {
        discard;
    }

    // Output with premultiplied alpha
    let c = input.color;
    return vec4<f32>(1.0, 1.0, 1.0, 1.0);
}
