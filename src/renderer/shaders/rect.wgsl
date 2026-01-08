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

    // Outer bounds reject (AA-extended rect) - valid performance optimization
    if (local.x < rounded_clip.outer_min.x || local.y < rounded_clip.outer_min.y ||
        local.x > rounded_clip.outer_max.x || local.y > rounded_clip.outer_max.y) {
        discard;
    }

    // Inner safe zone accept - valid: proves coverage=1.0 (>= aa from all boundaries)
    if (local.x >= rounded_clip.inner_min.x && local.x <= rounded_clip.inner_max.x &&
        local.y >= rounded_clip.inner_min.y && local.y <= rounded_clip.inner_max.y) {
        return vec4<f32>(c.rgb * c.a, c.a);
    }

    // RFC-R-020 AA-CLIP-INV-01: Per-corner + straight edge AA
    // No has_rounding fast-path - all clip edges get AA regardless of radii
    let tl_r = rounded_clip.radii_logical.x;
    let tr_r = rounded_clip.radii_logical.y;
    let bl_r = rounded_clip.radii_logical.z;
    let br_r = rounded_clip.radii_logical.w;

    var coverage = 1.0;

    // Top-left corner zone
    if (local.x < tl_r && local.y < tl_r) {
        if (tl_r > 0.0) {
            // Rounded corner: circular distance
            let center = vec2<f32>(tl_r, tl_r);
            let dist = distance(local, center);
            if (dist > tl_r + aa) { discard; }
            coverage = min(coverage, 1.0 - smoothstep(tl_r, tl_r + aa, dist));
        } else {
            // Sharp corner (radius=0): use max of edge distances
            let edge_dist = max(-local.x, -local.y);
            coverage = min(coverage, 1.0 - smoothstep(0.0, aa, edge_dist));
        }
    }
    // Top-right corner zone
    else if (local.x > rect_size.x - tr_r && local.y < tr_r) {
        if (tr_r > 0.0) {
            let center = vec2<f32>(rect_size.x - tr_r, tr_r);
            let dist = distance(local, center);
            if (dist > tr_r + aa) { discard; }
            coverage = min(coverage, 1.0 - smoothstep(tr_r, tr_r + aa, dist));
        } else {
            let edge_dist = max(local.x - rect_size.x, -local.y);
            coverage = min(coverage, 1.0 - smoothstep(0.0, aa, edge_dist));
        }
    }
    // Bottom-left corner zone
    else if (local.x < bl_r && local.y > rect_size.y - bl_r) {
        if (bl_r > 0.0) {
            let center = vec2<f32>(bl_r, rect_size.y - bl_r);
            let dist = distance(local, center);
            if (dist > bl_r + aa) { discard; }
            coverage = min(coverage, 1.0 - smoothstep(bl_r, bl_r + aa, dist));
        } else {
            let edge_dist = max(-local.x, local.y - rect_size.y);
            coverage = min(coverage, 1.0 - smoothstep(0.0, aa, edge_dist));
        }
    }
    // Bottom-right corner zone
    else if (local.x > rect_size.x - br_r && local.y > rect_size.y - br_r) {
        if (br_r > 0.0) {
            let center = vec2<f32>(rect_size.x - br_r, rect_size.y - br_r);
            let dist = distance(local, center);
            if (dist > br_r + aa) { discard; }
            coverage = min(coverage, 1.0 - smoothstep(br_r, br_r + aa, dist));
        } else {
            let edge_dist = max(local.x - rect_size.x, local.y - rect_size.y);
            coverage = min(coverage, 1.0 - smoothstep(0.0, aa, edge_dist));
        }
    }
    // Straight edge zones (between corners)
    else {
        // Left edge
        if (local.x < aa) {
            coverage = min(coverage, smoothstep(0.0, aa, local.x));
        }
        // Right edge
        if (local.x > rect_size.x - aa) {
            coverage = min(coverage, smoothstep(0.0, aa, rect_size.x - local.x));
        }
        // Top edge
        if (local.y < aa) {
            coverage = min(coverage, smoothstep(0.0, aa, local.y));
        }
        // Bottom edge
        if (local.y > rect_size.y - aa) {
            coverage = min(coverage, smoothstep(0.0, aa, rect_size.y - local.y));
        }
    }

    if (coverage <= 0.0) { discard; }

    // Premultiplied alpha with coverage: (r*a*cov, g*a*cov, b*a*cov, a*cov)
    let final_alpha = c.a * coverage;
    return vec4<f32>(c.rgb * final_alpha, final_alpha);
}
