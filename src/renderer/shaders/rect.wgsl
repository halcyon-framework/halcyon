// RFC-R-020 Stage 4+10+12: Uniform definitions
// Alpha model: PREMULTIPLIED - all outputs are (r*a, g*a, b*a, a)
// Blend state: One / OneMinusSrcAlpha (premultiplied alpha blending)
// Note: Struct size must be multiple of 8 (vec2 alignment) = 24 bytes
struct RectGlobals {
    viewport_size: vec2<f32>,   // physical
    scale_factor: f32,          // logical→physical
    rounded_clip_enabled: f32,  // 1.0 = enabled, 0.0 = disabled
    aa_radius_logical: f32,     // RFC-R-020 Stage 12: AA radius in logical pixels
    _padding: f32,              // Alignment padding to 24 bytes
}

struct RoundedClip {
    rect_logical: vec4<f32>,   // x, y, w, h (logical)
    radii_logical: vec4<f32>,  // tl, tr, bl, br (logical)
    // RFC-R-020 Stage 9: CPU-precomputed corner zone bounds
    inner_min: vec2<f32>,      // safe zone start (local coords)
    inner_max: vec2<f32>,      // safe zone end (local coords)
    outer_min: vec2<f32>,      // AA-expanded rect start (local coords)
    outer_max: vec2<f32>,      // AA-expanded rect end (local coords)
}

@group(0) @binding(0) var<uniform> globals: RectGlobals;
@group(1) @binding(0) var<uniform> rounded_clip: RoundedClip;

// Rect pipeline is a dumb, batchable quad renderer - NO shape semantics.
// Shape (silhouette) must be owned elsewhere (clip/mask or path primitive).
struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) color: vec4<f32>,
}

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;

    let logical_pos = input.position;
    let physical_pos = logical_pos * globals.scale_factor;
    let ndc = vec2<f32>(
        (physical_pos.x / globals.viewport_size.x) * 2.0 - 1.0,
        1.0 - (physical_pos.y / globals.viewport_size.y) * 2.0
    );

    output.position = vec4<f32>(ndc, 0.0, 1.0);
    output.color = input.color;
    return output;
}

// RFC-R-020 AA-RECT-INV-01: Rounded box signed distance field
// Handles all corner radii including radius=0 (degenerate to box SDF)
// p = position relative to box center
// b = half-size of box
// r = corner radius for the current quadrant
fn rounded_box_sdf(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + r;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    // RFC-R-020: Global toggle - when disabled, skip all clipping
    // All outputs use premultiplied alpha: (r*a, g*a, b*a, a)
    let c = input.color;
    if (globals.rounded_clip_enabled < 0.5) {
        // No rounded clipping - output premultiplied color directly
        return vec4<f32>(c.rgb * c.a, c.a);
    }

    let frag_physical = input.position.xy;
    let frag_logical = frag_physical / globals.scale_factor;
    let aa = globals.aa_radius_logical;
    let local = frag_logical - rounded_clip.rect_logical.xy;
    let rect_size = rounded_clip.rect_logical.zw;

    // Outer bounds reject (AA-extended rect) - performance optimization only
    if (local.x < rounded_clip.outer_min.x || local.y < rounded_clip.outer_min.y ||
        local.x > rounded_clip.outer_max.x || local.y > rounded_clip.outer_max.y) {
        discard;
    }

    // RFC-R-020 AA-RECT-INV-01: Unified SDF-based AA for all edges
    // No has_rounding fast-path - radius=0 is handled naturally by SDF
    let half_size = rect_size * 0.5;
    let p = local - half_size;  // Center-relative position

    // Select corner radius based on quadrant
    let radii = rounded_clip.radii_logical;
    var r: f32;
    if (p.x < 0.0) {
        if (p.y < 0.0) {
            r = radii.x; // top-left
        } else {
            r = radii.z; // bottom-left
        }
    } else {
        if (p.y < 0.0) {
            r = radii.y; // top-right
        } else {
            r = radii.w; // bottom-right
        }
    }

    // Compute signed distance (negative inside, positive outside)
    let d = rounded_box_sdf(p, half_size, r);

    // Coverage: smoothstep from -aa to +aa around the boundary (d=0)
    // Inside (d < -aa): coverage = 1.0
    // Outside (d > aa): coverage = 0.0
    // Boundary: smooth transition
    let coverage = 1.0 - smoothstep(-aa, aa, d);

    if (coverage <= 0.0) { discard; }

    // Premultiplied alpha with coverage: (r*a*cov, g*a*cov, b*a*cov, a*cov)
    let final_alpha = c.a * coverage;
    return vec4<f32>(c.rgb * final_alpha, final_alpha);
}
