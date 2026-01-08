// RFC-R-020 Stage 4+10+12: Uniform definitions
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

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) rect_bounds: vec4<f32>,  // x, y, width, height (logical)
    @location(3) radius: f32,              // corner radius (logical)
}

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) rect_bounds: vec4<f32>,
    @location(2) radius: f32,
}

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    output.position = vec4<f32>(input.position, 0.0, 1.0);
    output.color = input.color;
    output.rect_bounds = input.rect_bounds;
    output.radius = input.radius;
    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    // ========================================================================
    // Per-rect rounded corner rendering via SDF
    // ========================================================================

    // Get rect properties from vertex (interpolated, but constant across quad)
    let rect_x = input.rect_bounds.x;
    let rect_y = input.rect_bounds.y;
    let rect_w = input.rect_bounds.z;
    let rect_h = input.rect_bounds.w;
    let r = input.radius;

    // Clamp radius to valid range: max half of smallest dimension
    let max_radius = min(rect_w, rect_h) * 0.5;
    let radius = clamp(r, 0.0, max_radius);

    // If no rounding, skip SDF computation entirely
    if (radius < 0.5) {
        // Still apply clip masking if enabled
        return apply_clip_mask(input);
    }

    // @builtin(position) is in framebuffer pixel coordinates (physical)
    let frag_physical = input.position.xy;
    let frag_logical = frag_physical / globals.scale_factor;

    // Local position within the rect
    let local = frag_logical - vec2<f32>(rect_x, rect_y);
    let size = vec2<f32>(rect_w, rect_h);

    // Compute signed distance to rounded rectangle
    // Using the standard rounded box SDF formula
    let half_size = size * 0.5;
    let center = half_size;
    let p = local - center;

    // Distance to rounded box (all corners same radius)
    let q = abs(p) - half_size + vec2<f32>(radius, radius);
    let outside_dist = length(max(q, vec2<f32>(0.0, 0.0)));
    let inside_dist = min(max(q.x, q.y), 0.0);
    let dist = outside_dist + inside_dist - radius;

    // AA using fwidth for screen-space derivative
    let aa_width = fwidth(dist) * 1.0;
    let coverage = 1.0 - smoothstep(-aa_width, aa_width, dist);

    // Discard fully transparent fragments
    if (coverage <= 0.001) {
        discard;
    }

    // Apply coverage to alpha (premultiplied)
    let color_with_coverage = vec4<f32>(
        input.color.rgb * coverage,
        input.color.a * coverage
    );

    // Now apply clip mask on top
    return apply_clip_to_color(color_with_coverage, frag_logical);
}

// Helper: Apply clip mask and return final color (for non-rounded rects)
fn apply_clip_mask(input: VertexOutput) -> vec4<f32> {
    let frag_physical = input.position.xy;
    let frag_logical = frag_physical / globals.scale_factor;
    return apply_clip_to_color(input.color, frag_logical);
}

// Helper: Apply rounded clip mask to a color
fn apply_clip_to_color(color: vec4<f32>, frag_logical: vec2<f32>) -> vec4<f32> {
    // RFC-R-020: Global toggle - when disabled, skip all clipping
    if (globals.rounded_clip_enabled < 0.5) {
        return color;
    }

    // Skip all clipping if no rounded corners are active
    let has_rounding = rounded_clip.radii_logical.x > 0.0 ||
                       rounded_clip.radii_logical.y > 0.0 ||
                       rounded_clip.radii_logical.z > 0.0 ||
                       rounded_clip.radii_logical.w > 0.0;

    if (!has_rounding) {
        return color;
    }

    let aa = globals.aa_radius_logical;
    let local = frag_logical - rounded_clip.rect_logical.xy;
    let rect_size = rounded_clip.rect_logical.zw;

    // Outer bounds reject (AA-extended rect)
    if (local.x < rounded_clip.outer_min.x || local.y < rounded_clip.outer_min.y ||
        local.x > rounded_clip.outer_max.x || local.y > rounded_clip.outer_max.y) {
        discard;
    }

    // Inner safe zone accept (AA-aware)
    if (local.x >= rounded_clip.inner_min.x && local.x <= rounded_clip.inner_max.x &&
        local.y >= rounded_clip.inner_min.y && local.y <= rounded_clip.inner_max.y) {
        return color;
    }

    var coverage = 1.0;

    // Top-left corner
    let tl_r = rounded_clip.radii_logical.x;
    if (tl_r > 0.0 && local.x < tl_r && local.y < tl_r) {
        let center = vec2<f32>(tl_r, tl_r);
        let dist = distance(local, center);
        if (dist > tl_r + aa) { discard; }
        coverage = min(coverage, 1.0 - smoothstep(tl_r, tl_r + aa, dist));
    }

    // Top-right corner
    let tr_r = rounded_clip.radii_logical.y;
    if (tr_r > 0.0 && local.x > rect_size.x - tr_r && local.y < tr_r) {
        let center = vec2<f32>(rect_size.x - tr_r, tr_r);
        let dist = distance(local, center);
        if (dist > tr_r + aa) { discard; }
        coverage = min(coverage, 1.0 - smoothstep(tr_r, tr_r + aa, dist));
    }

    // Bottom-left corner
    let bl_r = rounded_clip.radii_logical.z;
    if (bl_r > 0.0 && local.x < bl_r && local.y > rect_size.y - bl_r) {
        let center = vec2<f32>(bl_r, rect_size.y - bl_r);
        let dist = distance(local, center);
        if (dist > bl_r + aa) { discard; }
        coverage = min(coverage, 1.0 - smoothstep(bl_r, bl_r + aa, dist));
    }

    // Bottom-right corner
    let br_r = rounded_clip.radii_logical.w;
    if (br_r > 0.0 && local.x > rect_size.x - br_r && local.y > rect_size.y - br_r) {
        let center = vec2<f32>(rect_size.x - br_r, rect_size.y - br_r);
        let dist = distance(local, center);
        if (dist > br_r + aa) { discard; }
        coverage = min(coverage, 1.0 - smoothstep(br_r, br_r + aa, dist));
    }

    if (coverage <= 0.0) { discard; }

    return vec4<f32>(color.rgb, color.a * coverage);
}
