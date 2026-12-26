//! SPEC-HAL-265: IconBuilder — high-level icon authoring API.
//!
//! Constructs `IconDefinition` values from geometric primitives
//! instead of raw path commands.

use crate::{
    core::icon::{FillRule, IconDefinition, IconId, IconLayer, IconRenderMode, IconRole, LayerRole},
    renderer::path::Path,
};

// Cubic control offset for a quarter circle: 4 * (sqrt(2) - 1) / 3.
const KAPPA: f32 = 0.5522847498;

/// Builds icon definition data from filled primitives in authored viewbox units.
///
/// Drawing methods consume and return the builder for chaining. Use
/// [`Self::layer`] to switch roles and [`Self::build`] to finish the definition.
pub struct IconBuilder {
    viewbox:              f32,
    layers:               Vec<(LayerRole, Path, bool)>,
    current_role:         LayerRole,
    current_path:         Path,
    current_has_computed: bool,
}

impl IconBuilder {
    /// Starts an empty builder with a square viewbox and [`LayerRole::Base`] as
    /// the current role.
    pub fn new(viewbox: f32) -> Self {
        Self {
            viewbox,
            layers: Vec::new(),
            current_role: LayerRole::Base,
            current_path: Path::new(),
            current_has_computed: false,
        }
    }

    /// Start a new layer with the given role.
    /// Finalizes the current layer's path and begins accumulating into a new one.
    /// If the current path is empty, just switches the role without creating an empty layer.
    pub fn layer(mut self, role: LayerRole) -> Self {
        if !self.current_path.commands.is_empty() {
            self.layers
                .push((self.current_role, std::mem::replace(&mut self.current_path, Path::new()), self.current_has_computed));
        }

        self.current_role = role;
        self.current_has_computed = false;
        self
    }

    /// Appends a closed, filled quad of the given width centered on the segment.
    ///
    /// Segments shorter than `0.001` viewbox units leave the path unchanged.
    /// The layer is marked as computed even when a segment is skipped.
    pub fn line(mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32) -> Self {
        self.current_has_computed = true;
        let hsw = width / 2.0;
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 0.001 {
            return self;
        }

        let px = -dy / len * hsw;
        let py = dx / len * hsw;
        self.current_path.move_to(x0 + px, y0 + py);
        self.current_path.line_to(x1 + px, y1 + py);
        self.current_path.line_to(x1 - px, y1 - py);
        self.current_path.line_to(x0 - px, y0 - py);
        self.current_path.close();
        self
    }

    /// Appends an independent filled quad for each adjacent pair of points.
    ///
    /// Each quad is centered on its segment with the supplied width. Pairs
    /// shorter than `0.001` viewbox units are skipped. The layer is marked
    /// as computed even if the path stays unchanged.
    pub fn polyline(mut self, points: &[(f32, f32)], width: f32) -> Self {
        self.current_has_computed = true;
        let hsw = width / 2.0;

        for pair in points.windows(2) {
            let (x0, y0) = pair[0];
            let (x1, y1) = pair[1];
            let dx = x1 - x0;
            let dy = y1 - y0;
            let len = (dx * dx + dy * dy).sqrt();
            if len < 0.001 {
                continue;
            }

            let px = -dy / len * hsw;
            let py = dx / len * hsw;
            self.current_path.move_to(x0 + px, y0 + py);
            self.current_path.line_to(x1 + px, y1 + py);
            self.current_path.line_to(x1 - px, y1 - py);
            self.current_path.line_to(x0 - px, y0 - py);
            self.current_path.close();
        }
        self
    }

    /// Appends a closed polygon through the supplied points in order.
    ///
    /// An empty slice leaves the path unchanged.
    pub fn polygon(mut self, points: &[(f32, f32)]) -> Self {
        if points.is_empty() {
            return self;
        }
        self.current_path.move_to(points[0].0, points[0].1);
        for &(x, y) in &points[1..] {
            self.current_path.line_to(x, y);
        }
        self.current_path.close();
        self
    }

    /// Appends a closed rectangle with the supplied origin, width, and height.
    ///
    /// Moves to the first corner, adds three line segments, and closes the path.
    pub fn rect(mut self, x: f32, y: f32, w: f32, h: f32) -> Self {
        self.current_path.move_to(x, y);
        self.current_path.line_to(x + w, y);
        self.current_path.line_to(x + w, y + h);
        self.current_path.line_to(x, y + h);
        self.current_path.close();
        self
    }

    /// Appends a rounded rectangle with straight edges and four cubic
    /// quarter-circle approximations using the supplied radius.
    pub fn rounded_rect(mut self, x: f32, y: f32, w: f32, h: f32, radius: f32) -> Self {
        self.current_has_computed = true;
        let r = radius;
        let k = KAPPA * r;

        // Trace clockwise from the top edge, rounding each corner.
        self.current_path.move_to(x + r, y);
        self.current_path.line_to(x + w - r, y);
        self.current_path.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
        self.current_path.line_to(x + w, y + h - r);
        self.current_path.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
        self.current_path.line_to(x + r, y + h);
        self.current_path.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
        self.current_path.line_to(x, y + r);
        self.current_path.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
        self.current_path.close();
        self
    }

    /// Appends a closed circle approximation using four cubic curves.
    pub fn circle(mut self, cx: f32, cy: f32, r: f32) -> Self {
        self.current_has_computed = true;
        let k = KAPPA * r;
        self.current_path.move_to(cx + r, cy);
        self.current_path.cubic_to(cx + r, cy + k, cx + k, cy + r, cx, cy + r);
        self.current_path.cubic_to(cx - k, cy + r, cx - r, cy + k, cx - r, cy);
        self.current_path.cubic_to(cx - r, cy - k, cx - k, cy - r, cx, cy - r);
        self.current_path.cubic_to(cx + k, cy - r, cx + r, cy - k, cx + r, cy);
        self.current_path.close();
        self
    }

    /// Appends two closed cubic contours for a filled annulus.
    ///
    /// The outer contour winds clockwise and the inner counterclockwise in
    /// y-down coordinates, creating a cutout with nonzero fill.
    pub fn ring(mut self, cx: f32, cy: f32, r_inner: f32, r_outer: f32) -> Self {
        self.current_has_computed = true;

        // Clockwise outer contour.
        let ko = KAPPA * r_outer;
        self.current_path.move_to(cx + r_outer, cy);
        self.current_path.cubic_to(cx + r_outer, cy + ko, cx + ko, cy + r_outer, cx, cy + r_outer);
        self.current_path.cubic_to(cx - ko, cy + r_outer, cx - r_outer, cy + ko, cx - r_outer, cy);
        self.current_path.cubic_to(cx - r_outer, cy - ko, cx - ko, cy - r_outer, cx, cy - r_outer);
        self.current_path.cubic_to(cx + ko, cy - r_outer, cx + r_outer, cy - ko, cx + r_outer, cy);
        self.current_path.close();

        // Reverse the inner winding to open the cutout.
        let ki = KAPPA * r_inner;
        self.current_path.move_to(cx + r_inner, cy);
        self.current_path.cubic_to(cx + r_inner, cy - ki, cx + ki, cy - r_inner, cx, cy - r_inner);
        self.current_path.cubic_to(cx - ki, cy - r_inner, cx - r_inner, cy - ki, cx - r_inner, cy);
        self.current_path.cubic_to(cx - r_inner, cy + ki, cx - ki, cy + r_inner, cx, cy + r_inner);
        self.current_path.cubic_to(cx + ki, cy + r_inner, cx + r_inner, cy + ki, cx + r_inner, cy);
        self.current_path.close();
        self
    }

    /// Appends a filled band along the signed sweep from `start_deg` to `end_deg`.
    ///
    /// Joins the outer arc at `r + width / 2` to the reversed inner arc at
    /// `r - width / 2`, using cubic segments of at most a quarter turn.
    /// A sweep with magnitude below `0.001` radians leaves the path unchanged
    /// and still marks the layer as computed.
    pub fn arc_stroke(mut self, cx: f32, cy: f32, r: f32, start_deg: f32, end_deg: f32, width: f32) -> Self {
        self.current_has_computed = true;
        let hw = width / 2.0;
        let r_outer = r + hw;
        let r_inner = r - hw;

        let start = start_deg.to_radians();
        let end = end_deg.to_radians();
        let sweep = end - start;
        if sweep.abs() < 0.001 {
            return self;
        }

        // Divide the signed sweep into equal spans of at most a quarter turn.
        let max_segment = std::f32::consts::FRAC_PI_2;
        let num_segments = (sweep.abs() / max_segment).ceil() as usize;
        let segment_sweep = sweep / num_segments as f32;

        let mut outer_segs = Vec::new();
        let mut inner_segs = Vec::new();
        for i in 0..num_segments {
            let a0 = start + i as f32 * segment_sweep;
            let a1 = a0 + segment_sweep;
            outer_segs.push(arc_cubic_segment(cx, cy, r_outer, a0, a1));
            inner_segs.push(arc_cubic_segment(cx, cy, r_inner, a0, a1));
        }

        // Follow the outer arc in sweep order.
        let first = outer_segs[0];
        self.current_path.move_to(first.0, first.1);
        for seg in &outer_segs {
            self.current_path.cubic_to(seg.2, seg.3, seg.4, seg.5, seg.6, seg.7);
        }

        // Connect the outer end to the inner end.
        let last_inner = inner_segs.last().unwrap();
        self.current_path.line_to(last_inner.6, last_inner.7);

        // Reverse the inner arc by reversing segment order and swapping cubic controls.
        for seg in inner_segs.iter().rev() {
            self.current_path.cubic_to(seg.4, seg.5, seg.2, seg.3, seg.0, seg.1);
        }
        self.current_path.close();
        self
    }

    /// Produces an [`IconDefinition`] using the supplied ID, name, role, and mode.
    ///
    /// Finishes a nonempty current layer and preserves layer order. Each
    /// layer uses [`FillRule::NonZero`], and computed layers set `skip_precision`.
    /// Both viewbox dimensions use the builder's viewbox size. The definition
    /// stores an ordered hash of the paths and layer roles.
    pub fn build(mut self, id: IconId, name: &'static str, role: IconRole, mode: IconRenderMode) -> IconDefinition {
        // Flush the final layer if it contains path commands.
        if !self.current_path.commands.is_empty() {
            self.layers.push((self.current_role, self.current_path, self.current_has_computed));
        }

        // Fold the path hashes and roles in layer order.
        let mut hash: u64 = 0;
        let layers: Vec<IconLayer> = self
            .layers
            .into_iter()
            .map(|(lr, path, has_computed)| {
                let layer_hash = path.content_hash();
                hash = hash.wrapping_mul(31).wrapping_add(layer_hash ^ (lr as u64));
                IconLayer {
                    role: lr,
                    path,
                    fill_rule: FillRule::NonZero,
                    skip_precision: has_computed,
                }
            })
            .collect();

        IconDefinition {
            id,
            name,
            layers,
            viewbox_width: self.viewbox,
            viewbox_height: self.viewbox,
            default_mode: mode,
            role,
            path_hash: hash,
        }
    }
}

// Approximate one circular arc with a cubic. Return its start, two
// controls, and end in that order.
fn arc_cubic_segment(cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> (f32, f32, f32, f32, f32, f32, f32, f32) {
    let sweep = a1 - a0;
    let k = (4.0 / 3.0) * (sweep / 4.0).tan();

    let cos0 = a0.cos();
    let sin0 = a0.sin();
    let cos1 = a1.cos();
    let sin1 = a1.sin();

    let p0x = cx + r * cos0;
    let p0y = cy + r * sin0;
    let p3x = cx + r * cos1;
    let p3y = cy + r * sin1;

    // Offset the controls along the endpoint tangents.
    let p1x = p0x - k * r * sin0;
    let p1y = p0y + k * r * cos0;
    let p2x = p3x + k * r * sin1;
    let p2y = p3y - k * r * cos1;

    (p0x, p0y, p1x, p1y, p2x, p2y, p3x, p3y)
}
