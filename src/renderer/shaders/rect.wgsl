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
}

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    output.position = vec4<f32>(input.position, 0.0, 1.0);
    output.color = input.color;
    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    // RFC-R-020 Stage 4+7+9+10+12+13: GPU rounded clip with AA in logical coordinates
    // Stage 9: Uses CPU-precomputed corner zone bounds for optimization
    // Stage 10: Global toggle for GPU rounded clipping
    // Stage 12: Parameterized AA radius from CPU
    // Stage 13: Inner bounds are AA-aware (computed with radius+aa per corner)

    // RFC-R-020 Stage 10: Global toggle - when disabled, skip all clipping and AA
    if (globals.rounded_clip_enabled < 0.5) {
        return input.color;
    }

    // Skip all clipping if no rounded corners are active
    let has_rounding = rounded_clip.radii_logical.x > 0.0 ||
                       rounded_clip.radii_logical.y > 0.0 ||
                       rounded_clip.radii_logical.z > 0.0 ||
                       rounded_clip.radii_logical.w > 0.0;

    if (!has_rounding) {
        return input.color;
    }

    // RFC-R-020 Stage 12: AA band width in logical pixels (from CPU)
    let aa = globals.aa_radius_logical;

    // @builtin(position) is already in framebuffer pixel coordinates (physical)
    let frag_physical = input.position.xy;
    let frag_logical = frag_physical / globals.scale_factor;
    let local = frag_logical - rounded_clip.rect_logical.xy;
    let rect_size = rounded_clip.rect_logical.zw;

    // RFC-R-020 Stage 9+13: Outer bounds reject (AA-extended rect)
    // Points outside are guaranteed fully outside radius+AA for all corners
    if (local.x < rounded_clip.outer_min.x || local.y < rounded_clip.outer_min.y ||
        local.x > rounded_clip.outer_max.x || local.y > rounded_clip.outer_max.y) {
        discard;
    }

    // RFC-R-020 Stage 9+13: Inner safe zone accept (AA-aware)
    // Points inside are guaranteed full coverage (distance <= radius for all corners)
    // Bounds computed with (radius+aa) per corner to ensure consistency with smoothstep
    if (local.x >= rounded_clip.inner_min.x && local.x <= rounded_clip.inner_max.x &&
        local.y >= rounded_clip.inner_min.y && local.y <= rounded_clip.inner_max.y) {
        return input.color;
    }

    // Start with full coverage
    var coverage = 1.0;

    // Top-left corner
    let tl_r = rounded_clip.radii_logical.x;
    if (tl_r > 0.0 && local.x < tl_r && local.y < tl_r) {
        let center = vec2<f32>(tl_r, tl_r);
        let dist = distance(local, center);
        if (dist > tl_r + aa) {
            discard;
        }
        coverage = min(coverage, 1.0 - smoothstep(tl_r, tl_r + aa, dist));
    }

    // Top-right corner
    let tr_r = rounded_clip.radii_logical.y;
    if (tr_r > 0.0 && local.x > rect_size.x - tr_r && local.y < tr_r) {
        let center = vec2<f32>(rect_size.x - tr_r, tr_r);
        let dist = distance(local, center);
        if (dist > tr_r + aa) {
            discard;
        }
        coverage = min(coverage, 1.0 - smoothstep(tr_r, tr_r + aa, dist));
    }

    // Bottom-left corner
    let bl_r = rounded_clip.radii_logical.z;
    if (bl_r > 0.0 && local.x < bl_r && local.y > rect_size.y - bl_r) {
        let center = vec2<f32>(bl_r, rect_size.y - bl_r);
        let dist = distance(local, center);
        if (dist > bl_r + aa) {
            discard;
        }
        coverage = min(coverage, 1.0 - smoothstep(bl_r, bl_r + aa, dist));
    }

    // Bottom-right corner
    let br_r = rounded_clip.radii_logical.w;
    if (br_r > 0.0 && local.x > rect_size.x - br_r && local.y > rect_size.y - br_r) {
        let center = vec2<f32>(rect_size.x - br_r, rect_size.y - br_r);
        let dist = distance(local, center);
        if (dist > br_r + aa) {
            discard;
        }
        coverage = min(coverage, 1.0 - smoothstep(br_r, br_r + aa, dist));
    }

    // Discard fully transparent fragments
    if (coverage <= 0.0) {
        discard;
    }

    // Modulate alpha only, preserve RGB
    return vec4<f32>(input.color.rgb, input.color.a * coverage);
}
