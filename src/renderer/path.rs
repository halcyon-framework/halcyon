//! CPU path geometry and draw data (SPEC-R-004).
//!
//! Paths store commands in logical coordinates. CPU geometry preparation
//! flattens curves, tessellates compound fills and expands strokes. Path
//! draw records carry this geometry into rendering.

use crate::{
    compositor::SceneKey,
    core::math::RectF,
    renderer::{mesh_cache::PixelSnapMode, pipelines::path_pipeline::PathInstance},
};

mod fill;
pub(super) use fill::FillContours;

/// Fill rule applied to all contours of a compound path (SPEC-R-004 §13).
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash)]
pub enum FillRule {
    /// Fill where the sum of signed contour crossings is nonzero. This is
    /// the default rule.
    #[default]
    NonZero,

    /// Fill where the combined contours have an odd number of crossings.
    EvenOdd,
}

/// A refusal during fill preparation or scene emission (SPEC-R-004 §13).
#[derive(Copy, Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum PathFillError {
    /// The path commands are invalid or cannot be represented as fill geometry.
    #[error("invalid path commands or unrepresentable path geometry")]
    InvalidSource,

    /// The scale is invalid or the projected geometry cannot be represented.
    #[error("invalid device scale or unrepresentable pixel projection")]
    InvalidScale,

    /// Tessellation failed for the filled contours.
    #[error("path fill tessellation failed")]
    TessellationFailed,

    /// Tessellation produced an invalid fill mesh.
    #[error("invalid tessellated path mesh")]
    InvalidMesh,

    /// The paint sink cannot emit the requested fill rule.
    #[error("paint sink does not support the requested path fill rule")]
    UnsupportedSink,
}

/// Selects a diagnostic overlay for path geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathDebugMode {
    /// Leave path diagnostics off.
    None,

    /// Mark path vertices.
    Vertices,

    /// Display the path edges.
    Edges,

    /// Outline the tessellated triangles.
    Triangles,
}

impl Default for PathDebugMode {
    /// Leaves the diagnostic overlay off by selecting [`Self::None`].
    fn default() -> Self {
        Self::None
    }
}

/// Flattening tolerance in logical pixels.
/// Curves are subdivided until the deviation from the true curve is less than this value.
const FLATTEN_TOLERANCE: f32 = 0.25;

/// An authored path command in logical coordinates.
///
/// Filling closes each contour implicitly. An explicit [`Self::Close`] also
/// records the closing connection for stroke expansion.
#[derive(Debug, Clone)]
pub enum PathCommand {
    /// Begins a separate subpath at `(x, y)`, in that argument order.
    MoveTo(f32, f32),

    /// Draws a line from the current point to the endpoint `(x, y)`.
    LineTo(f32, f32),

    /// Draws a quadratic Bézier from the current point. Arguments are the
    /// control point `(cx, cy)` followed by the endpoint `(x, y)`.
    QuadTo(f32, f32, f32, f32),

    /// Draws a cubic Bézier from the current point. Arguments are the first
    /// control point `(c1x, c1y)`, the second control point `(c2x, c2y)`,
    /// then the endpoint `(x, y)`.
    CubicTo(f32, f32, f32, f32, f32, f32),

    /// Closes the current subpath with a segment to its starting point.
    Close,
}

/// A list of path commands in authored logical coordinates.
///
/// Begin each subpath with [`Self::move_to`] and append its segments in order.
/// The construction methods store commands for later geometry preparation.
#[derive(Debug, Clone)]
pub struct Path {
    /// Authored commands in order, including subpath starts and explicit closes.
    pub commands: Vec<PathCommand>,
}

impl Path {
    /// Creates a path with an empty command list.
    pub fn new() -> Self {
        Self { commands: Vec::new() }
    }

    /// Appends a move to `(x, y)` to begin a subpath.
    pub fn move_to(&mut self, x: f32, y: f32) {
        self.commands.push(PathCommand::MoveTo(x, y));
    }

    /// Appends a line from the current point to `(x, y)`.
    pub fn line_to(&mut self, x: f32, y: f32) {
        self.commands.push(PathCommand::LineTo(x, y));
    }

    /// Appends a quadratic Bézier with control point `(cx, cy)` and endpoint
    /// `(x, y)`.
    pub fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.commands.push(PathCommand::QuadTo(cx, cy, x, y));
    }

    /// Appends a cubic Bézier with control points `(c1x, c1y)` and
    /// `(c2x, c2y)`, followed by endpoint `(x, y)`.
    pub fn cubic_to(&mut self, c1x: f32, c1y: f32, c2x: f32, c2y: f32, x: f32, y: f32) {
        self.commands.push(PathCommand::CubicTo(c1x, c1y, c2x, c2y, x, y));
    }

    /// Appends an explicit close back to the current subpath's start.
    pub fn close(&mut self) {
        self.commands.push(PathCommand::Close);
    }

    /// Returns the flat point list used by compatibility callers.
    ///
    /// The list concatenates the points of each subpath without contour
    /// boundaries. Curves use a tolerance of 0.25 logical pixels. A close
    /// adds the start point if needed.
    ///
    /// A flattening refusal logs a diagnostic and returns an empty list.
    pub fn flatten(&self) -> Vec<[f32; 2]> {
        match self.flatten_points() {
            Ok(points) => points,
            Err(error) => {
                tracing::error!(%error, "path flattening refused");
                Vec::new()
            }
        }
    }

    // Concatenate subpaths for legacy callers that expect a flat point list.
    fn flatten_points(&self) -> Result<Vec<[f32; 2]>, PathFillError> {
        let mut result = Vec::new();
        let mut current = [0.0f32, 0.0];
        let mut subpath_start = [0.0f32, 0.0];

        for cmd in &self.commands {
            match *cmd {
                PathCommand::MoveTo(x, y) => {
                    current = [x, y];
                    subpath_start = current;
                    result.push(current);
                }
                PathCommand::LineTo(x, y) => {
                    current = [x, y];
                    result.push(current);
                }
                PathCommand::QuadTo(cx, cy, x, y) => {
                    adaptive_flatten(&mut result, [current, [cx, cy], [x, y]], 0)?;
                    current = [x, y];
                }
                PathCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                    adaptive_flatten(&mut result, [current, [c1x, c1y], [c2x, c2y], [x, y]], 0)?;
                    current = [x, y];
                }
                PathCommand::Close => {
                    if current != subpath_start {
                        result.push(subpath_start);
                        current = subpath_start;
                    }
                }
            }
        }

        Ok(result)
    }

    /// Tessellates the combined contours under [`FillRule::NonZero`].
    ///
    /// A refusal logs a diagnostic and returns empty vertex and index lists
    /// with zero bounds. Use [`Self::try_to_mesh_with_fill_rule`] to distinguish
    /// a refusal from a valid empty fill.
    pub fn to_mesh(&self) -> PathMesh {
        mesh_or_report(self.try_to_mesh_with_fill_rule(FillRule::NonZero))
    }

    /// Checks and tessellates the combined contours under the requested fill rule.
    ///
    /// Each contour closes implicitly. The mesh uses authored logical
    /// coordinates with snapping disabled. An empty filled region succeeds
    /// with an empty mesh. A refusal returns [`PathFillError`].
    pub fn try_to_mesh_with_fill_rule(&self, rule: FillRule) -> Result<PathMesh, PathFillError> {
        self.flatten_fill()?.tessellate(rule, PixelSnapMode::None, 1.0)
    }

    // Keep authored contour boundaries for checked fills.
    pub(super) fn flatten_fill(&self) -> Result<FillContours, PathFillError> {
        FillContours::new(self)
    }

    /// Hashes the ordered commands for cache lookup.
    ///
    /// The current implementation feeds `DefaultHasher` a variant tag and
    /// the exact `f32::to_bits` of each coordinate. A close contributes its
    /// tag alone.
    pub fn content_hash(&self) -> u64 {
        use std::{
            collections::hash_map::DefaultHasher,
            hash::{Hash, Hasher},
        };

        let mut hasher = DefaultHasher::new();

        for cmd in &self.commands {
            match cmd {
                PathCommand::MoveTo(x, y) => {
                    0u8.hash(&mut hasher);
                    x.to_bits().hash(&mut hasher);
                    y.to_bits().hash(&mut hasher);
                }
                PathCommand::LineTo(x, y) => {
                    1u8.hash(&mut hasher);
                    x.to_bits().hash(&mut hasher);
                    y.to_bits().hash(&mut hasher);
                }
                PathCommand::QuadTo(cx, cy, x, y) => {
                    2u8.hash(&mut hasher);
                    cx.to_bits().hash(&mut hasher);
                    cy.to_bits().hash(&mut hasher);
                    x.to_bits().hash(&mut hasher);
                    y.to_bits().hash(&mut hasher);
                }
                PathCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                    3u8.hash(&mut hasher);
                    c1x.to_bits().hash(&mut hasher);
                    c1y.to_bits().hash(&mut hasher);
                    c2x.to_bits().hash(&mut hasher);
                    c2y.to_bits().hash(&mut hasher);
                    x.to_bits().hash(&mut hasher);
                    y.to_bits().hash(&mut hasher);
                }
                PathCommand::Close => {
                    4u8.hash(&mut hasher);
                }
            }
        }

        hasher.finish()
    }

    /// Returns axis-aligned logical bounds over the samples from [`Self::flatten`].
    ///
    /// This is a flattened approximation. An empty point list yields zero bounds.
    pub fn bounds(&self) -> RectF {
        compute_bounds(&self.flatten())
    }

    /// Returns a new path with uniformly scaled and translated points.
    ///
    /// Endpoints and control points map to `x * scale + translate_x` and
    /// `y * scale + translate_y`. The new path carries through `Close` commands
    /// in their original order.
    pub fn transformed(&self, scale: f32, translate_x: f32, translate_y: f32) -> Path {
        let commands = self
            .commands
            .iter()
            .map(|cmd| match *cmd {
                PathCommand::MoveTo(x, y) => PathCommand::MoveTo(x * scale + translate_x, y * scale + translate_y),
                PathCommand::LineTo(x, y) => PathCommand::LineTo(x * scale + translate_x, y * scale + translate_y),
                PathCommand::QuadTo(cx, cy, x, y) => {
                    PathCommand::QuadTo(cx * scale + translate_x, cy * scale + translate_y, x * scale + translate_x, y * scale + translate_y)
                }
                PathCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => PathCommand::CubicTo(
                    c1x * scale + translate_x,
                    c1y * scale + translate_y,
                    c2x * scale + translate_x,
                    c2y * scale + translate_y,
                    x * scale + translate_x,
                    y * scale + translate_y,
                ),
                PathCommand::Close => PathCommand::Close,
            })
            .collect();

        Path { commands }
    }
}

impl Default for Path {
    /// Creates the empty command list returned by [`Path::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// Projects the checked contours and tessellates a compound NonZero fill.
///
/// Pass the finite positive logical-to-physical scale as `dpr`. The requested
/// mode applies to authored contour points before tessellation. Intersections
/// keep the positions computed from the projected edges (SPEC-R-004 §13.2).
///
/// The mesh uses logical coordinates. A refusal logs a diagnostic and
/// returns an empty mesh with zero bounds.
pub fn tessellate_and_snap(path: &Path, snap_mode: PixelSnapMode, dpr: f32) -> PathMesh {
    mesh_or_report(path.flatten_fill().and_then(|contours| contours.tessellate(FillRule::NonZero, snap_mode, dpr)))
}

// Report fill refusals for callers that use an empty mesh as the fallback.
fn mesh_or_report(result: Result<PathMesh, PathFillError>) -> PathMesh {
    match result {
        Ok(mesh) => mesh,
        Err(error) => {
            tracing::error!(%error, "path fill refused");

            PathMesh {
                vertices: Vec::new(),
                indices:  Vec::new(),
                bounds:   RectF::zero(),
            }
        }
    }
}

impl Path {
    /// Builds a closed rectangle path at logical top-left `(x, y)` with the
    /// supplied width and height.
    ///
    /// The radius is clamped between zero and the nonnegative half of the
    /// smaller dimension. A clamped radius below `0.001` uses straight corners.
    /// Otherwise, four cubic Béziers approximate the rounded corners.
    pub fn rounded_rect(x: f32, y: f32, width: f32, height: f32, radius: f32) -> Self {
        let mut path = Path::new();
        let max_radius = (width.min(height) / 2.0).max(0.0);
        let r = radius.clamp(0.0, max_radius);

        if r < 0.001 {
            path.move_to(x, y);
            path.line_to(x + width, y);
            path.line_to(x + width, y + height);
            path.line_to(x, y + height);
            path.close();

            return path;
        }

        // Tangent offset factor for each cubic quarter-circle approximation.
        const K: f32 = 0.5522847498;
        let rk = r * K;

        // Start on the top edge and round the top-right corner.
        path.move_to(x + r, y);
        path.line_to(x + width - r, y);
        path.cubic_to(
            x + width - r + rk,
            y, // c1: along top edge
            x + width,
            y + r - rk, // c2: along right edge
            x + width,
            y + r, // end: start of right edge
        );

        // Right edge → bottom-right corner
        path.line_to(x + width, y + height - r);
        path.cubic_to(
            x + width,
            y + height - r + rk, // c1: along right edge
            x + width - r + rk,
            y + height, // c2: along bottom edge
            x + width - r,
            y + height, // end: start of bottom edge
        );

        // Bottom edge → bottom-left corner
        path.line_to(x + r, y + height);
        path.cubic_to(
            x + r - rk,
            y + height, // c1: along bottom edge
            x,
            y + height - r + rk, // c2: along left edge
            x,
            y + height - r, // end: start of left edge
        );

        // Left edge → top-left corner
        path.line_to(x, y + r);
        path.cubic_to(
            x,
            y + r - rk, // c1: along left edge
            x + r - rk,
            y, // c2: along top edge
            x + r,
            y, // end: back to start
        );

        path.close();

        path
    }

    // Retained mesh for an inset rounded-rectangle border. Both contours share
    // corner order and samples so corresponding pairs form a strip.
    #[allow(dead_code, reason = "Retained rounded-rectangle ring mesh construction")]
    pub(crate) fn build_ring_mesh(rect: RectF, radius: f32, border_width: f32) -> Option<PathMesh> {
        if border_width <= 0.0 || rect.width <= 0.0 || rect.height <= 0.0 {
            return None;
        }

        let max_r = (rect.width.min(rect.height) / 2.0).max(0.0);
        let r_out = radius.clamp(0.0, max_r);

        let bw = border_width;
        let inner_w = rect.width - 2.0 * bw;
        let inner_h = rect.height - 2.0 * bw;

        // Fill the outer rounded rectangle when the inset collapses.
        if inner_w <= 0.0 || inner_h <= 0.0 {
            let p = Path::rounded_rect(rect.x, rect.y, rect.width, rect.height, r_out);
            return Some(p.to_mesh());
        }

        let r_in = (r_out - bw).max(0.0);

        // Use one sample count for both contours.
        let seg = ((r_out * 2.0).ceil() as usize).clamp(4, 16);

        fn cubic_eval(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2], t: f32) -> [f32; 2] {
            let u = 1.0 - t;
            let uu = u * u;
            let tt = t * t;
            [
                uu * u * p0[0] + 3.0 * uu * t * p1[0] + 3.0 * u * tt * p2[0] + tt * t * p3[0],
                uu * u * p0[1] + 3.0 * uu * t * p1[1] + 3.0 * u * tt * p2[1] + tt * t * p3[1],
            ]
        }

        // Cubic control-point factor for a quarter arc.
        const K: f32 = 0.5522847498;

        let ox = rect.x;
        let oy = rect.y;
        let ow = rect.width;
        let oh = rect.height;
        let ix = rect.x + bw;
        let iy = rect.y + bw;

        let rko = r_out * K;
        let rki = r_in * K;

        // Both contours follow top-right, bottom-right, bottom-left, top-left order.
        let corners: [[[f32; 2]; 4]; 4] = [
            [
                [ox + ow - r_out, oy],
                [ox + ow - r_out + rko, oy],
                [ox + ow, oy + r_out - rko],
                [ox + ow, oy + r_out],
            ],
            [
                [ox + ow, oy + oh - r_out],
                [ox + ow, oy + oh - r_out + rko],
                [ox + ow - r_out + rko, oy + oh],
                [ox + ow - r_out, oy + oh],
            ],
            [
                [ox + r_out, oy + oh],
                [ox + r_out - rko, oy + oh],
                [ox, oy + oh - r_out + rko],
                [ox, oy + oh - r_out],
            ],
            [[ox, oy + r_out], [ox, oy + r_out - rko], [ox + r_out - rko, oy], [ox + r_out, oy]],
        ];

        let corners_inner: [[[f32; 2]; 4]; 4] = [
            [
                [ix + inner_w - r_in, iy],
                [ix + inner_w - r_in + rki, iy],
                [ix + inner_w, iy + r_in - rki],
                [ix + inner_w, iy + r_in],
            ],
            [
                [ix + inner_w, iy + inner_h - r_in],
                [ix + inner_w, iy + inner_h - r_in + rki],
                [ix + inner_w - r_in + rki, iy + inner_h],
                [ix + inner_w - r_in, iy + inner_h],
            ],
            [
                [ix + r_in, iy + inner_h],
                [ix + r_in - rki, iy + inner_h],
                [ix, iy + inner_h - r_in + rki],
                [ix, iy + inner_h - r_in],
            ],
            [[ix, iy + r_in], [ix, iy + r_in - rki], [ix + r_in - rki, iy], [ix + r_in, iy]],
        ];

        // Sample both contours at matching parameters, including corner endpoints.
        let total_pairs = 4 * (seg + 1);
        let mut outer_verts = Vec::with_capacity(total_pairs);
        let mut inner_verts = Vec::with_capacity(total_pairs);

        for c in 0..4 {
            let [p0, c1, c2, p3] = corners[c];
            let [ip0, ic1, ic2, ip3] = corners_inner[c];
            for s in 0..=seg {
                let t = s as f32 / seg as f32;
                outer_verts.push(cubic_eval(p0, c1, c2, p3, t));
                inner_verts.push(cubic_eval(ip0, ic1, ic2, ip3, t));
            }
        }

        // Pack the outer vertices before the inner vertices for the strip indices below.
        let n = outer_verts.len();
        let inner_offset = n as u32;
        let mut vertices = Vec::with_capacity(n * 2);
        vertices.extend_from_slice(&outer_verts);
        vertices.extend_from_slice(&inner_verts);

        // Connect each pair to its successor, wrapping at the final sample.
        let mut indices = Vec::with_capacity(n * 6);
        for i in 0..n {
            let i0 = i as u32;
            let i1 = ((i + 1) % n) as u32;
            let j0 = inner_offset + i0;
            let j1 = inner_offset + i1;

            indices.push(i0);
            indices.push(i1);
            indices.push(j0);

            indices.push(j0);
            indices.push(i1);
            indices.push(j1);
        }

        let bounds = compute_bounds(&vertices);
        Some(PathMesh { vertices, indices, bounds })
    }
}

/// CPU geometry for a triangulated path fill.
#[derive(Debug, Clone)]
pub struct PathMesh {
    /// Vertex positions as `[x, y]` pairs in logical path coordinates.
    pub vertices: Vec<[f32; 2]>,

    /// Vertex indices in groups of three, one group per triangle.
    pub indices: Vec<u32>,

    /// Axis-aligned bounds of the vertices in logical coordinates.
    pub bounds: RectF,
}

/// A resolved path mesh and its per-draw data for CPU-side batching.
///
/// Supply geometry in unscrolled authored logical coordinates. The batcher
/// applies scroll and paint translation, resolves the current clip, and uses
/// effective paint order and per-draw metadata to prepare vertex and instance data.
///
/// Path geometry and scroll follow SPEC-R-004 and SPEC-PM-004. Compositor scene
/// routing follows SPEC-HAL-081A.
#[derive(Debug, Clone)]
pub struct PathDraw {
    pub(crate) modal_band: Option<crate::core::paint::ModalPaintBand>,

    /// Optional shared control-subtree membership path for effective paint order.
    pub control_subtree_order: Option<std::sync::Arc<[crate::core::paint::ControlSubtreeMember]>>,

    /// Resolved CPU mesh with unscrolled vertices in authored logical coordinates.
    pub mesh: PathMesh,

    /// Straight linear RGBA `[r, g, b, a]` for a solid path.
    /// The solid fragment shader premultiplies RGB by alpha for output.
    pub color: [f32; 4],

    pub(crate) gradient: Option<crate::core::paint::PathGradient>,

    /// Logical-space affine coefficients `[m00, m01, m02, m10, m11, m12]`.
    ///
    /// Before conversion to NDC, the shader computes `x' = m00*x + m01*y + m02`
    /// and `y' = m10*x + m11*y + m12`. The batcher subtracts scroll and adds
    /// paint translation through `m02` and `m12`.
    pub transform: [f32; 6],

    /// Index into the prepared path clip buffer. Zero denotes the full target.
    /// The ordinary batcher assigns this index from the current clip state.
    pub clip_id: u32,

    /// Classification of the resolved mesh as a fill (`0`) or a stroke (`1`).
    pub stroke_flag: u32,

    /// Optional path visualization mode. `None` and `Some(PathDebugMode::None)`
    /// both disable overlays and use sort ordinal zero.
    pub debug: Option<PathDebugMode>,

    /// Scalar Z index used with modal and control-subtree order.
    /// The ordinary batcher assigns it when adding the draw.
    pub z_index: u32,

    /// Relative sort bias for draws with the same effective paint order and Z index.
    /// The sort key compares it before grouping by clip index.
    pub sort_bias: u32,

    /// Sequence number assigned by the batcher for the final sort tiebreaker.
    pub insertion_order: u32,

    /// Axis-aligned mesh bounds copied at construction. The ordinary batcher
    /// replaces them with the scroll-adjusted mesh bounds.
    pub bounds: RectF,

    /// Nonzero scene key from the compositor snapshot, used for surface routing
    /// under SPEC-HAL-081A. The compositor owns snapshot membership.
    pub scene_key: SceneKey,
}

impl PathDraw {
    pub(crate) fn is_drawable(&self) -> bool {
        !self.mesh.vertices.is_empty() && !self.mesh.indices.is_empty()
    }

    pub(crate) fn effective_order(&self) -> crate::core::paint::EffectivePaintOrder {
        crate::core::paint::EffectivePaintOrder::new(self.z_index, self.control_subtree_order.clone()).with_modal_band(self.modal_band)
    }

    /// Stores a resolved mesh, solid color, fill or stroke flag, and scene key.
    ///
    /// Copies the mesh bounds and starts with an identity transform, clip index
    /// zero, and no debug mode. Z index, sort bias, and insertion order start at
    /// zero, with no control-subtree order or modal band. The caller supplies
    /// the key from the compositor snapshot.
    pub fn new(mesh: PathMesh, color: [f32; 4], stroke_flag: u32, scene_key: SceneKey) -> Self {
        let bounds = mesh.bounds;

        Self {
            mesh,
            control_subtree_order: None,
            modal_band: None,
            color,
            gradient: None,
            transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            clip_id: 0,
            stroke_flag,
            debug: None,
            z_index: 0,
            sort_bias: 0,
            insertion_order: 0,
            bounds,
            scene_key,
        }
    }

    /// Wraps an already tessellated fill mesh with stroke flag `0`.
    pub fn fill(mesh: PathMesh, color: [f32; 4], scene_key: SceneKey) -> Self {
        Self::new(mesh, color, 0, scene_key)
    }

    /// Wraps an already tessellated stroke mesh with stroke flag `1`.
    pub fn stroke(mesh: PathMesh, color: [f32; 4], scene_key: SceneKey) -> Self {
        Self::new(mesh, color, 1, scene_key)
    }

    /// Stores the affine matrix without transforming mesh vertices or recomputing
    /// bounds. Leave scroll translation to the batcher under SPEC-PM-004.
    pub fn with_transform(mut self, transform: [f32; 6]) -> Self {
        self.transform = transform;
        self
    }

    /// Stores a caller-supplied clip index. The ordinary batcher replaces it
    /// with the index for its current clip state.
    pub fn with_clip_id(mut self, clip_id: u32) -> Self {
        self.clip_id = clip_id;
        self
    }

    /// Stores `Some(mode)` for the batcher's debug visualization.
    pub fn with_debug(mut self, mode: PathDebugMode) -> Self {
        self.debug = Some(mode);
        self
    }

    /// Stores a Z index. `Batcher::add_path` replaces this value with its
    /// Z-index argument when adding the draw.
    pub fn with_z_index(mut self, z_index: u32) -> Self {
        self.z_index = z_index;
        self
    }

    /// Stores the relative bias used before clip grouping within the same
    /// effective paint order and Z index.
    pub fn with_sort_bias(mut self, sort_bias: u32) -> Self {
        self.sort_bias = sort_bias;
        self
    }

    /// Copies the color, affine transform, clip index, and stroke flag into a
    /// [`PathInstance`] payload for later upload.
    ///
    /// The mesh, bounds, scene key, debug selection, and ordering metadata stay
    /// in the CPU draw record. Gradient material is prepared separately.
    pub fn to_instance(&self) -> PathInstance {
        PathInstance {
            color:       self.color,
            transform:   self.transform,
            clip_id:     self.clip_id,
            stroke_flag: self.stroke_flag,
        }
    }
}

/// Corner treatment used when expanding a path stroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrokeJoin {
    /// Use a pointed miter. A miter-length ratio above the limit falls back
    /// to a bevel.
    Miter,

    /// Round join selection. The current CPU expansion uses symmetric
    /// miter offsets for this variant.
    Round,

    /// Bevel the corner using offsets from the adjacent segment normals.
    Bevel,
}

/// Endpoint treatment for open stroked subpaths. Closed subpaths join
/// back to their start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrokeCap {
    /// End the stroke at the path endpoint.
    Butt,

    /// Add a triangulated semicircle centered at the endpoint.
    Round,

    /// Extend the stroke by half its width along the outward tangent.
    Square,
}

/// Parameters used to build a CPU stroke mesh.
#[derive(Debug, Clone, Copy)]
pub struct StrokeParams {
    /// Stroke width in logical pixels.
    pub width: f32,

    /// Corner treatment where segments join.
    pub join: StrokeJoin,

    /// Endpoint treatment for open subpaths.
    pub cap: StrokeCap,

    /// Limit on miter length as a multiple of half the stroke width.
    /// [`StrokeJoin::Miter`] uses a bevel when the ratio exceeds this limit.
    pub miter_limit: f32,
}

impl Default for StrokeParams {
    /// Uses a width of 1.0 logical pixel, miter joins, butt caps and a miter
    /// limit of 4.0 half-widths.
    fn default() -> Self {
        Self {
            width:       1.0,
            join:        StrokeJoin::Miter,
            cap:         StrokeCap::Butt,
            miter_limit: 4.0,
        }
    }
}

/// CPU triangle geometry expanded from a path stroke.
#[derive(Debug, Clone)]
pub struct StrokeMesh {
    /// Expanded vertex positions as `[x, y]` pairs in logical coordinates.
    pub vertices: Vec<[f32; 2]>,

    /// Vertex indices in groups of three, one group per triangle.
    pub indices: Vec<u32>,

    /// Axis-aligned bounds of the emitted stroke vertices, including the
    /// expansion at joins and caps.
    pub bounds: RectF,
}

// ============================================================================
// Curve Flattening - Adaptive Subdivision
// ============================================================================

// Subdivide at the midpoint until the controls fit within the chord tolerance.
fn adaptive_flatten<const N: usize>(output: &mut Vec<[f32; 2]>, curve: [[f32; 2]; N], depth: u32) -> Result<(), PathFillError> {
    // Reject invalid controls before distance or subdivision arithmetic.
    if !curve.iter().copied().all(finite_point) {
        return Err(PathFillError::InvalidSource);
    }

    let start = curve[0];
    let end = curve[N - 1];
    let mut deviation = 0.0_f32;

    for &control in &curve[1..N - 1] {
        deviation = deviation.max(point_line_distance(control, start, end)?);
    }

    if deviation <= FLATTEN_TOLERANCE {
        output.push(end);
        return Ok(());
    }

    // Bound recursion by the number of significant binary digits in f64.
    if depth >= f64::MANTISSA_DIGITS {
        return Err(PathFillError::InvalidSource);
    }

    // De Casteljau subdivision builds each half from the same midpoint levels.
    let mut left = curve;
    let mut right = curve;
    let mut controls = curve;

    for level in 1..N {
        for i in 0..N - level {
            controls[i] = midpoint(controls[i], controls[i + 1]);
            if !finite_point(controls[i]) {
                return Err(PathFillError::InvalidSource);
            }
        }

        left[level] = controls[0];
        right[N - level - 1] = controls[N - level - 1];
    }

    // A half identical to the input cannot make progress.
    if left == curve || right == curve {
        return Err(PathFillError::InvalidSource);
    }

    adaptive_flatten(output, left, depth + 1)?;
    adaptive_flatten(output, right, depth + 1)
}

// Measure distance to the infinite chord line.
fn point_line_distance(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> Result<f32, PathFillError> {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len_sq = dx * dx + dy * dy;

    if !len_sq.is_finite() {
        return Err(PathFillError::InvalidSource);
    }

    let px = p[0] - a[0];
    let py = p[1] - a[1];
    let distance = if len_sq < 1e-10 {
        // A nearly collapsed chord uses distance to its start.
        (px * px + py * py).sqrt()
    } else {
        (px * dy - py * dx).abs() / len_sq.sqrt()
    };

    distance.is_finite().then_some(distance).ok_or(PathFillError::InvalidSource)
}

fn midpoint(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
}

fn finite_point([x, y]: [f32; 2]) -> bool {
    x.is_finite() && y.is_finite()
}

// ============================================================================
// Simple Polygon Triangulation
// ============================================================================

/// Triangulate a simple polygon with ear clipping.
///
/// Either input orientation is accepted. Indices refer to the original points
/// in groups of three forming nondegenerate counter-clockwise triangles. Exact
/// consecutive duplicates, a repeated closing point, and collinear intermediate
/// points on a segment can be omitted.
///
/// Returns no indices for nonfinite, degenerate, or nonsimple input, or if a
/// complete triangulation cannot be established.
pub fn triangulate_monotone(poly: &[[f32; 2]]) -> Vec<u32> {
    // Qualify finite input and the index range before collecting source indices.
    if poly.len() < 3 || u32::try_from(poly.len()).is_err() || !poly.iter().copied().all(finite_point) {
        return Vec::new();
    }

    // Preserve source indices while removing duplicate endpoints and redundant corners.
    let mut remaining: Vec<usize> = (0..poly.len()).collect();
    remaining.dedup_by(|a, b| poly[*a] == poly[*b]);

    if remaining.len() > 1 && poly[remaining[0]] == poly[*remaining.last().unwrap()] {
        remaining.pop();
    }

    loop {
        if remaining.len() < 3 {
            return Vec::new();
        }

        let redundant = (0..remaining.len()).find(|&i| {
            let [a, b, c] = polygon_corner(&remaining, i).map(|index| poly[index]);
            orientation(a, b, c) == 0.0 && within_segment_bounds(a, c, b)
        });

        let Some(redundant) = redundant else {
            break;
        };

        remaining.remove(redundant);
    }

    // Confirm simple-polygon admission before selecting its winding.
    if !is_simple_polygon(poly, &remaining) {
        return Vec::new();
    }

    // A corner at the left supporting line of a simple polygon is convex.
    // Its turn gives the traversal direction without summing a polygon's area.
    let leftmost = (0..remaining.len())
        .min_by(|&a, &b| {
            let [ax, ay] = poly[remaining[a]];
            let [bx, by] = poly[remaining[b]];
            ax.total_cmp(&bx).then_with(|| ay.total_cmp(&by))
        })
        .expect("at least three remaining corners");
    let [a, b, c] = polygon_corner(&remaining, leftmost).map(|index| poly[index]);

    if orientation(a, b, c) < 0.0 {
        remaining.reverse();
    }

    let mut indices = Vec::with_capacity((remaining.len() - 2) * 3);

    // Emit admitted ears; a failed search discards the incomplete index list.
    while remaining.len() > 3 {
        let ear = (0..remaining.len()).find_map(|i| {
            let triangle = polygon_corner(&remaining, i);
            is_ear(poly, &remaining, triangle).then_some((i, triangle))
        });

        let Some((i, triangle)) = ear else {
            return Vec::new();
        };

        indices.extend(triangle.map(|index| index as u32));
        remaining.remove(i);
    }

    // Qualify the final triangle before publishing its indices.
    let [a, b, c] = [remaining[0], remaining[1], remaining[2]];

    if orientation(poly[a], poly[b], poly[c]) <= 0.0 {
        return Vec::new();
    }

    indices.extend([a as u32, b as u32, c as u32]);

    indices
}

fn polygon_corner(order: &[usize], i: usize) -> [usize; 3] {
    let len = order.len();
    [order[(i + len - 1) % len], order[i], order[(i + 1) % len]]
}

fn is_ear(poly: &[[f32; 2]], remaining: &[usize], triangle: [usize; 3]) -> bool {
    let [a, b, c] = triangle.map(|index| poly[index]);
    orientation(a, b, c) > 0.0
        && remaining.iter().all(|&index| {
            if triangle.contains(&index) {
                return true;
            }

            // A remaining point on or inside this triangle blocks the ear.
            let point = poly[index];
            orientation(a, b, point) < 0.0 || orientation(b, c, point) < 0.0 || orientation(c, a, point) < 0.0
        })
}

fn is_simple_polygon(poly: &[[f32; 2]], order: &[usize]) -> bool {
    let len = order.len();

    for i in 0..len {
        let a = poly[order[i]];
        let b = poly[order[(i + 1) % len]];
        let next = poly[order[(i + 2) % len]];

        // Reject collinear triples left after the caller's cleanup.
        if orientation(a, b, next) == 0.0 {
            return false;
        }

        // Check other edges, skipping the shared endpoint at the wrap.
        for j in i + 2..len {
            if i == 0 && j == len - 1 {
                continue; // First and last edges share their endpoint.
            }

            let c = poly[order[j]];
            let d = poly[order[(j + 1) % len]];

            if segments_intersect(a, b, c, d) {
                return false;
            }
        }
    }

    true
}

fn segments_intersect(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> bool {
    let abc = orientation(a, b, c);
    let abd = orientation(a, b, d);
    let cda = orientation(c, d, a);
    let cdb = orientation(c, d, b);
    let opposite = |x, y| (x > 0.0 && y < 0.0) || (x < 0.0 && y > 0.0);

    // Strict crossings use opposite signs. Collinear contacts use inclusive bounds.
    (opposite(abc, abd) && opposite(cda, cdb))
        || (abc == 0.0 && within_segment_bounds(a, b, c))
        || (abd == 0.0 && within_segment_bounds(a, b, d))
        || (cda == 0.0 && within_segment_bounds(c, d, a))
        || (cdb == 0.0 && within_segment_bounds(c, d, b))
}

fn within_segment_bounds(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> bool {
    (a[0].min(b[0])..=a[0].max(b[0])).contains(&p[0]) && (a[1].min(b[1])..=a[1].max(b[1])).contains(&p[1])
}

// Widen the coordinates before arithmetic to avoid f32 intermediate range loss.
fn orientation(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f64 {
    let [ax, ay] = a.map(f64::from);
    let [bx, by] = b.map(f64::from);
    let [cx, cy] = c.map(f64::from);
    (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
}

// ============================================================================
// Utility Functions
// ============================================================================

// Use coordinate extrema for the bounds and a zero rectangle for an empty slice.
pub(crate) fn compute_bounds(points: &[[f32; 2]]) -> RectF {
    if points.is_empty() {
        return RectF::zero();
    }

    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;

    for p in points {
        min_x = min_x.min(p[0]);
        min_y = min_y.min(p[1]);
        max_x = max_x.max(p[0]);
        max_y = max_y.max(p[1]);
    }

    RectF::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

// ============================================================================
// Stage 2: Stroke Mesh Generation
// ============================================================================

impl Path {
    /// Expands the path into a CPU stroke mesh in logical coordinates.
    ///
    /// After flattening, each subpath is expanded separately. Explicitly
    /// closed subpaths join back to their start. Open subpaths use endpoint
    /// caps. The bounds come from the emitted vertices.
    ///
    /// Returns `None` if flattening is refused or no stroke triangles are
    /// emitted.
    pub fn build_stroke_mesh(&self, params: StrokeParams) -> Option<StrokeMesh> {
        let subpaths = split_into_subpaths(&self.commands).ok()?;

        if subpaths.is_empty() {
            return None;
        }

        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        for subpath in &subpaths {
            if subpath.points.len() < 2 {
                continue;
            }

            let base = vertices.len() as u32;
            build_stroke_for_subpath(&subpath.points, subpath.closed, params, &mut vertices, &mut indices, base);
        }

        if vertices.is_empty() || indices.is_empty() {
            return None;
        }

        let bounds = compute_bounds(&vertices);

        Some(StrokeMesh { vertices, indices, bounds })
    }
}

// Squared distance threshold for merging adjacent points.
const POINT_EPSILON_SQ: f32 = 1e-10;

struct Subpath {
    points: Vec<[f32; 2]>,
    closed: bool,
}

#[inline]
fn points_equal(a: [f32; 2], b: [f32; 2]) -> bool {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    dx * dx + dy * dy < POINT_EPSILON_SQ
}

// Flatten each stroke subpath, keeping its closed flag and any needed closing point.
fn split_into_subpaths(commands: &[PathCommand]) -> Result<Vec<Subpath>, PathFillError> {
    let mut subpaths = Vec::new();
    let mut current_points = Vec::new();
    let mut current = [0.0f32, 0.0];
    let mut subpath_start = [0.0f32, 0.0];
    let mut is_closed = false;

    for cmd in commands {
        match *cmd {
            PathCommand::MoveTo(x, y) => {
                if current_points.len() >= 2 {
                    subpaths.push(Subpath {
                        points: current_points,
                        closed: is_closed,
                    });
                }

                current_points = Vec::new();
                is_closed = false;
                current = [x, y];
                subpath_start = current;
                current_points.push(current);
            }
            PathCommand::LineTo(x, y) => {
                let new_point = [x, y];
                if current_points.is_empty() || !points_equal(*current_points.last().unwrap(), new_point) {
                    current_points.push(new_point);
                }

                // Advance the authored point even when it merges with the last retained point.
                current = new_point;
            }
            PathCommand::QuadTo(cx, cy, x, y) => {
                adaptive_flatten(&mut current_points, [current, [cx, cy], [x, y]], 0)?;
                current = [x, y];
            }
            PathCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                adaptive_flatten(&mut current_points, [current, [c1x, c1y], [c2x, c2y], [x, y]], 0)?;
                current = [x, y];
            }
            PathCommand::Close => {
                is_closed = true;
                // Close may append the start when it differs from both the current
                // point and the last retained point.
                if !current_points.is_empty() && !points_equal(current, subpath_start) {
                    if !points_equal(*current_points.last().unwrap(), subpath_start) {
                        current_points.push(subpath_start);
                    }
                    current = subpath_start;
                }
            }
        }
    }

    if current_points.len() >= 2 {
        subpaths.push(Subpath {
            points: current_points,
            closed: is_closed,
        });
    }

    // Merge consecutive points before enforcing the minimum length.
    for subpath in &mut subpaths {
        remove_consecutive_duplicates(&mut subpath.points);
    }

    subpaths.retain(|s| s.points.len() >= 2);

    Ok(subpaths)
}

// Compact against the last retained point so skipped points take up no slot.
fn remove_consecutive_duplicates(points: &mut Vec<[f32; 2]>) {
    if points.len() < 2 {
        return;
    }

    let mut write = 1;
    for read in 1..points.len() {
        if !points_equal(points[read], points[write - 1]) {
            points[write] = points[read];
            write += 1;
        }
    }

    points.truncate(write);
}

// Length cutoff for retaining stroke segments.
const SEGMENT_EPSILON: f32 = 1e-5;
const SEGMENT_EPSILON_SQ: f32 = SEGMENT_EPSILON * SEGMENT_EPSILON;

// Filter segments and build their normals before expanding the stroke strip.
fn build_stroke_for_subpath(points: &[[f32; 2]], closed: bool, params: StrokeParams, vertices: &mut Vec<[f32; 2]>, indices: &mut Vec<u32>, base: u32) {
    let n = points.len();
    if n < 2 {
        return;
    }

    // Measure each step from the last retained point so short steps can accumulate.
    let mut filtered: Vec<[f32; 2]> = Vec::with_capacity(n);
    filtered.push(points[0]);
    for i in 1..n {
        let last = filtered.last().unwrap();
        let dx = points[i][0] - last[0];
        let dy = points[i][1] - last[1];
        if dx * dx + dy * dy > SEGMENT_EPSILON_SQ {
            filtered.push(points[i]);
        }
    }

    if filtered.len() < 2 {
        return;
    }

    let half_width = params.width * 0.5;

    // Prepare one normal per segment. Short lengths reuse the prior normal or [0, 1].
    let seg_count = filtered.len() - 1;
    let mut normals: Vec<[f32; 2]> = Vec::with_capacity(seg_count);
    let mut prev_normal: Option<[f32; 2]> = None;

    for i in 0..seg_count {
        let dx = filtered[i + 1][0] - filtered[i][0];
        let dy = filtered[i + 1][1] - filtered[i][1];
        let len_sq = dx * dx + dy * dy;

        let normal = if len_sq > SEGMENT_EPSILON_SQ {
            let len = len_sq.sqrt();
            [-dy / len, dx / len]
        } else {
            prev_normal.unwrap_or([0.0, 1.0])
        };

        normals.push(normal);
        prev_normal = Some(normal);
    }

    if normals.len() != seg_count {
        return;
    }

    if closed {
        build_closed_stroke(&filtered, &normals, half_width, params, vertices, indices, base);
    } else {
        build_open_stroke(&filtered, &normals, half_width, params, vertices, indices, base);
    }
}

// Emit any start cap before the strip so local indices account for its vertices.
fn build_open_stroke(
    points: &[[f32; 2]],
    normals: &[[f32; 2]],
    half_width: f32,
    params: StrokeParams,
    vertices: &mut Vec<[f32; 2]>,
    indices: &mut Vec<u32>,
    base: u32,
) {
    let n = points.len();

    let cap_verts = add_cap(points[0], normals[0], half_width, params.cap, true, vertices, indices, base);
    let mut local_idx = cap_verts;

    let p0 = points[0];
    vertices.push([p0[0] + normals[0][0] * half_width, p0[1] + normals[0][1] * half_width]); // left
    vertices.push([p0[0] - normals[0][0] * half_width, p0[1] - normals[0][1] * half_width]); // right
    let mut left_idx = base + local_idx;
    let mut right_idx = base + local_idx + 1;
    local_idx += 2;

    // Join each interior point and extend the strip from the previous pair.
    for i in 1..n - 1 {
        let prev_normal = normals[i - 1];
        let curr_normal = normals[i];

        let (new_left, new_right, added) =
            add_join_and_segment(points[i], prev_normal, curr_normal, half_width, params, vertices, indices, left_idx, right_idx, base + local_idx);

        left_idx = new_left;
        right_idx = new_right;
        local_idx += added;
    }

    // Append the endpoint pair and connect it before adding the end cap.
    let last = n - 1;
    let last_normal = normals[last - 1];
    let p_last = points[last];
    let new_left = base + local_idx;
    let new_right = base + local_idx + 1;
    vertices.push([p_last[0] + last_normal[0] * half_width, p_last[1] + last_normal[1] * half_width]);
    vertices.push([p_last[0] - last_normal[0] * half_width, p_last[1] - last_normal[1] * half_width]);

    indices.extend_from_slice(&[left_idx, new_left, right_idx]);
    indices.extend_from_slice(&[right_idx, new_left, new_right]);

    add_cap(p_last, last_normal, half_width, params.cap, false, vertices, indices, new_left);
}

// Build the closed strip with a join across the last and first segments.
fn build_closed_stroke(
    points: &[[f32; 2]],
    normals: &[[f32; 2]],
    half_width: f32,
    params: StrokeParams,
    vertices: &mut Vec<[f32; 2]>,
    indices: &mut Vec<u32>,
    base: u32,
) {
    let n = points.len();
    let seg_count = normals.len();

    // A short closing edge reuses the final segment's normal.
    let dx = points[0][0] - points[n - 1][0];
    let dy = points[0][1] - points[n - 1][1];
    let len_sq = dx * dx + dy * dy;
    let close_normal = if len_sq > SEGMENT_EPSILON_SQ {
        let len = len_sq.sqrt();
        [-dy / len, dx / len]
    } else {
        normals[seg_count - 1]
    };

    // The first pair joins the closing and first segments.
    let p0 = points[0];
    let (left0, right0) = compute_join_offsets(close_normal, normals[0], half_width, params);

    let first_left = base;
    let first_right = base + 1;
    vertices.push([p0[0] + left0[0], p0[1] + left0[1]]);
    vertices.push([p0[0] + right0[0], p0[1] + right0[1]]);

    let mut left_idx = first_left;
    let mut right_idx = first_right;
    let mut local_idx: u32 = 2;

    // The last point uses the closing normal for its outgoing direction.
    for i in 1..n {
        let prev_normal = normals[i - 1];
        let curr_normal = if i < seg_count { normals[i] } else { close_normal };

        let (new_left, new_right, added) =
            add_join_and_segment(points[i], prev_normal, curr_normal, half_width, params, vertices, indices, left_idx, right_idx, base + local_idx);

        left_idx = new_left;
        right_idx = new_right;
        local_idx += added;
    }

    // Connect the final pair back to the first.
    indices.extend_from_slice(&[left_idx, first_left, right_idx]);
    indices.extend_from_slice(&[right_idx, first_left, first_right]);
}

// Append one join pair and two triangles connecting the incoming segment.
fn add_join_and_segment(
    point: [f32; 2],
    prev_normal: [f32; 2],
    curr_normal: [f32; 2],
    half_width: f32,
    params: StrokeParams,
    vertices: &mut Vec<[f32; 2]>,
    indices: &mut Vec<u32>,
    left_idx: u32,
    right_idx: u32,
    next_idx: u32,
) -> (u32, u32, u32) {
    let (left_offset, right_offset) = compute_join_offsets(prev_normal, curr_normal, half_width, params);
    let new_left = next_idx;
    let new_right = next_idx + 1;

    vertices.push([point[0] + left_offset[0], point[1] + left_offset[1]]);
    vertices.push([point[0] + right_offset[0], point[1] + right_offset[1]]);

    indices.extend_from_slice(&[left_idx, new_left, right_idx]);
    indices.extend_from_slice(&[right_idx, new_left, new_right]);

    (new_left, new_right, 2)
}

// Compute the offsets on both sides from the two segment normals.
fn compute_join_offsets(prev_normal: [f32; 2], curr_normal: [f32; 2], half_width: f32, params: StrokeParams) -> ([f32; 2], [f32; 2]) {
    let avg_x = prev_normal[0] + curr_normal[0];
    let avg_y = prev_normal[1] + curr_normal[1];
    let avg_len_sq = avg_x * avg_x + avg_y * avg_y;
    let dot = prev_normal[0] * curr_normal[0] + prev_normal[1] * curr_normal[1];
    let cross = prev_normal[0] * curr_normal[1] - prev_normal[1] * curr_normal[0];

    // Use the previous normal for a near-zero sum or nearly parallel normals.
    if avg_len_sq < 1e-10 || dot > 0.9999 {
        let offset = [prev_normal[0] * half_width, prev_normal[1] * half_width];
        return (offset, [-offset[0], -offset[1]]);
    }

    let avg_len = avg_len_sq.sqrt();
    let miter_dir = [avg_x / avg_len, avg_y / avg_len];

    // The bevel limit compares the miter distance in units of half-width.
    let cos_half = ((1.0 + dot) * 0.5).clamp(0.0, 1.0).sqrt();
    let miter_factor = if cos_half > 1e-6 { 1.0 / cos_half } else { f32::MAX };

    let use_bevel = params.join == StrokeJoin::Bevel || (params.join == StrokeJoin::Miter && miter_factor > params.miter_limit);

    if use_bevel {
        // The cross sign selects which side uses the incoming normal.
        if cross > 0.0 {
            ([prev_normal[0] * half_width, prev_normal[1] * half_width], [-curr_normal[0] * half_width, -curr_normal[1] * half_width])
        } else {
            ([curr_normal[0] * half_width, curr_normal[1] * half_width], [-prev_normal[0] * half_width, -prev_normal[1] * half_width])
        }
    } else {
        // Miter and Round both use symmetric CPU offsets along the miter direction.
        let miter_length = half_width * miter_factor;
        let offset = [miter_dir[0] * miter_length, miter_dir[1] * miter_length];
        (offset, [-offset[0], -offset[1]])
    }
}

// Append an open-stroke cap and return how many vertices it adds.
fn add_cap(
    point: [f32; 2],
    normal: [f32; 2],
    half_width: f32,
    cap: StrokeCap,
    is_start: bool,
    vertices: &mut Vec<[f32; 2]>,
    indices: &mut Vec<u32>,
    connect_idx: u32,
) -> u32 {
    // The tangent points away from the polyline at the selected endpoint.
    let dir = if is_start { [-normal[1], normal[0]] } else { [normal[1], -normal[0]] };

    match cap {
        StrokeCap::Butt => {
            // The strip's endpoint pair already forms a flat end.
            0
        }
        StrokeCap::Square => {
            let ext = [point[0] + dir[0] * half_width, point[1] + dir[1] * half_width];
            let idx = vertices.len() as u32;

            vertices.push([ext[0] + normal[0] * half_width, ext[1] + normal[1] * half_width]); // cap_left
            vertices.push([ext[0] - normal[0] * half_width, ext[1] - normal[1] * half_width]); // cap_right

            if is_start {
                // The first strip pair will follow these cap vertices.
                let main_left = idx + 2;
                let main_right = idx + 3;
                indices.extend_from_slice(&[idx, main_left, idx + 1]);
                indices.extend_from_slice(&[idx + 1, main_left, main_right]);
            } else {
                // The end cap connects to the existing endpoint pair.
                let last_left = connect_idx;
                let last_right = connect_idx + 1;
                indices.extend_from_slice(&[last_left, idx, last_right]);
                indices.extend_from_slice(&[last_right, idx, idx + 1]);
            }

            2
        }
        StrokeCap::Round => {
            // Emit a semicircle as a triangle fan around the endpoint.
            let segments = 8;
            let center_idx = vertices.len() as u32;
            vertices.push(point); // Fan center = path endpoint

            // Use the normal for the start angle and its opposite at the other end.
            let start_angle = if is_start { normal[1].atan2(normal[0]) } else { (-normal[1]).atan2(-normal[0]) };

            // The start and end arcs sweep in opposite directions.
            let mut prev_idx = center_idx;
            for i in 0..=segments {
                let t = i as f32 / segments as f32;
                let angle = start_angle + std::f32::consts::PI * t * if is_start { 1.0 } else { -1.0 };

                let arc_idx = vertices.len() as u32;
                vertices.push([point[0] + angle.cos() * half_width, point[1] + angle.sin() * half_width]);

                if i > 0 {
                    indices.extend_from_slice(&[center_idx, prev_idx, arc_idx]);
                }
                prev_idx = arc_idx;
            }

            // One center and nine arc samples.
            10
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_path_construction() {
        let mut path = Path::new();
        path.move_to(0.0, 0.0);
        path.line_to(100.0, 0.0);
        path.line_to(100.0, 100.0);
        path.close();

        assert_eq!(path.commands.len(), 4);
    }

    #[test]
    fn test_flatten_lines_only() {
        let mut path = Path::new();
        path.move_to(0.0, 0.0);
        path.line_to(100.0, 0.0);
        path.line_to(100.0, 100.0);
        path.close();

        let flat = path.flatten();
        assert_eq!(flat.len(), 4);
        assert_eq!(flat[0], [0.0, 0.0]);
        assert_eq!(flat[1], [100.0, 0.0]);
        assert_eq!(flat[2], [100.0, 100.0]);
        assert_eq!(flat[3], [0.0, 0.0]);
    }

    #[test]
    fn test_flatten_quadratic() {
        let mut path = Path::new();
        path.move_to(0.0, 0.0);
        path.quad_to(50.0, 100.0, 100.0, 0.0);

        let flat = path.flatten();
        // Should have more than 2 points due to curve subdivision
        assert!(flat.len() >= 2);
        // First point is the move_to
        assert_eq!(flat[0], [0.0, 0.0]);
        // Last point is the curve endpoint
        assert_eq!(flat[flat.len() - 1], [100.0, 0.0]);
    }

    #[test]
    fn test_flatten_cubic() {
        let mut path = Path::new();
        path.move_to(0.0, 0.0);
        path.cubic_to(33.0, 100.0, 66.0, 100.0, 100.0, 0.0);

        let flat = path.flatten();
        // Should have more than 2 points due to curve subdivision
        assert!(flat.len() >= 2);
        // First point is the move_to
        assert_eq!(flat[0], [0.0, 0.0]);
        // Last point is the curve endpoint
        assert_eq!(flat[flat.len() - 1], [100.0, 0.0]);
    }

    #[test]
    fn test_triangulate_triangle() {
        let poly = [[0.0, 0.0], [100.0, 0.0], [50.0, 100.0]];
        let indices = triangulate_monotone(&poly);
        assert_eq!(indices.len(), 3);
    }

    #[test]
    fn test_triangulate_square() {
        // Counter-clockwise square
        let poly = [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]];
        let indices = triangulate_monotone(&poly);
        // Square should produce 2 triangles = 6 indices
        assert_eq!(indices.len(), 6);
    }

    fn assert_simple_triangulation(poly: &[[f32; 2]], triangle_count: usize) -> Vec<u32> {
        let signed_area_twice = |points: &[[f32; 2]]| {
            points
                .iter()
                .zip(points.iter().cycle().skip(1))
                .map(|(&[ax, ay], &[bx, by])| f64::from(ax) * f64::from(by) - f64::from(ay) * f64::from(bx))
                .sum::<f64>()
        };
        let indices = triangulate_monotone(poly);
        assert_eq!(indices.len(), triangle_count * 3);
        let triangle_area_twice = indices
            .chunks_exact(3)
            .map(|triangle| {
                let points = [poly[triangle[0] as usize], poly[triangle[1] as usize], poly[triangle[2] as usize]];
                let area = signed_area_twice(&points);
                assert!(area > 0.0, "non-CCW or degenerate triangle: {points:?}");
                area
            })
            .sum::<f64>();
        assert_eq!(triangle_area_twice, signed_area_twice(poly).abs());
        indices
    }

    #[test]
    fn test_triangulate_convex_and_concave_in_both_orientations() {
        let tiny = 1e-24_f32;
        let mut convex = [[0.0, 0.0], [tiny, 0.0], [tiny, tiny], [0.0, tiny]];
        // The inward corner blocks the proposed diagonal from [0, 6] to [6, 0].
        let mut concave = [[0.0, 0.0], [6.0, 0.0], [6.0, 6.0], [3.0, 3.0], [0.0, 6.0]];
        for _ in 0..2 {
            assert_simple_triangulation(&convex, 2);
            assert_simple_triangulation(&concave, 3);
            convex.reverse();
            concave.reverse();
        }
    }

    #[test]
    fn test_triangulate_omits_redundant_vertices_and_keeps_original_indices() {
        let polygon = [[0.0, 0.0], [2.0, 0.0], [2.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0], [0.0, 0.0]];
        let indices = assert_simple_triangulation(&polygon, 2);
        for corner in [0, 3, 4, 5] {
            assert!(indices.contains(&corner));
        }
        assert!(indices.iter().all(|i| ![1, 2, 6].contains(i)));
    }

    #[test]
    fn test_triangulate_refuses_invalid_polygons_without_partial_indices() {
        let collinear = [[0.0, 0.0], [5.0, 0.0], [7.0, 0.0], [9.0, 0.0]];
        let backtracking = [[0.0, 0.0], [6.0, 0.0], [3.0, 0.0], [3.0, 4.0], [0.0, 4.0]];
        let crossing = [[0.0, 0.0], [6.0, 0.0], [6.0, 5.0], [3.0, -1.0], [0.0, 5.0]];
        let touching = [[0.0, 0.0], [6.0, 0.0], [6.0, 5.0], [3.0, 0.0], [0.0, 5.0]];
        let nonfinite = [[0.0, 0.0], [6.0, f32::NAN], [6.0, 5.0]];
        for invalid in [collinear.as_slice(), &backtracking, &crossing, &touching, &nonfinite] {
            assert!(triangulate_monotone(invalid).is_empty(), "{invalid:?}");
        }
    }

    #[test]
    fn test_to_mesh() {
        let mut path = Path::new();
        path.move_to(0.0, 0.0);
        path.line_to(100.0, 0.0);
        path.line_to(100.0, 100.0);
        path.line_to(0.0, 100.0);
        path.close();

        let mesh = path.to_mesh();
        assert!(!mesh.vertices.is_empty());
        assert!(!mesh.indices.is_empty());
        assert_eq!(mesh.bounds.x, 0.0);
        assert_eq!(mesh.bounds.y, 0.0);
        assert_eq!(mesh.bounds.width, 100.0);
        assert_eq!(mesh.bounds.height, 100.0);
    }

    #[test]
    fn test_bounds_computation() {
        let points = [[10.0, 20.0], [30.0, 40.0], [5.0, 60.0]];
        let bounds = compute_bounds(&points);
        assert_eq!(bounds.x, 5.0);
        assert_eq!(bounds.y, 20.0);
        assert_eq!(bounds.width, 25.0);
        assert_eq!(bounds.height, 40.0);
    }

    #[test]
    fn test_empty_bounds() {
        let bounds = compute_bounds(&[]);
        assert_eq!(bounds, RectF::zero());
    }

    // ========================================================================
    // Stage 2: Stroke Tests (SPEC-R-004 compliant)
    // ========================================================================

    #[test]
    fn test_stroke_params_default() {
        let params = StrokeParams::default();
        assert_eq!(params.width, 1.0);
        assert_eq!(params.join, StrokeJoin::Miter);
        assert_eq!(params.cap, StrokeCap::Butt);
        assert_eq!(params.miter_limit, 4.0);
    }

    #[test]
    fn test_stroke_horizontal_line_basic() {
        // Simple horizontal line from (0,0) to (100,0) with width 2.0
        let mut path = Path::new();
        path.move_to(0.0, 0.0);
        path.line_to(100.0, 0.0);

        let params = StrokeParams {
            width: 2.0,
            ..Default::default()
        };
        let mesh = path.build_stroke_mesh(params).expect("should produce mesh");

        assert!(!mesh.vertices.is_empty());
        assert!(!mesh.indices.is_empty());

        // Bounds = exact vertex bounds, no inflation
        // Height should be exactly stroke width (2.0)
        let height = mesh.bounds.height;
        assert!((height - 2.0).abs() < 0.01, "height {} should be exactly 2.0", height);

        // Width should be exactly line length (100.0)
        let width = mesh.bounds.width;
        assert!((width - 100.0).abs() < 0.01, "width {} should be exactly 100.0", width);
    }

    #[test]
    fn test_stroke_cap_butt() {
        let mut path = Path::new();
        path.move_to(10.0, 10.0);
        path.line_to(90.0, 10.0);

        let params = StrokeParams {
            width: 4.0,
            cap: StrokeCap::Butt,
            ..Default::default()
        };
        let mesh = path.build_stroke_mesh(params).expect("should produce mesh");

        // With butt cap, bounds should match stroke endpoints exactly
        assert!((mesh.bounds.x - 10.0).abs() < 0.01, "butt cap x should be 10.0: {}", mesh.bounds.x);
        assert!(((mesh.bounds.x + mesh.bounds.width) - 90.0).abs() < 0.01, "butt cap right should be 90.0: {}", mesh.bounds.x + mesh.bounds.width);
    }

    #[test]
    fn test_stroke_cap_square() {
        let mut path = Path::new();
        path.move_to(10.0, 10.0);
        path.line_to(90.0, 10.0);

        let params = StrokeParams {
            width: 4.0,
            cap: StrokeCap::Square,
            ..Default::default()
        };
        let mesh = path.build_stroke_mesh(params).expect("should produce mesh");

        // Square cap extends by half_width (2.0) beyond each endpoint
        assert!((mesh.bounds.x - 8.0).abs() < 0.01, "square cap should extend left to 8.0: {}", mesh.bounds.x);
        assert!(((mesh.bounds.x + mesh.bounds.width) - 92.0).abs() < 0.01, "square cap should extend right to 92.0: {}", mesh.bounds.x + mesh.bounds.width);
    }

    #[test]
    fn test_stroke_cap_round_extends_bounds() {
        let mut path = Path::new();
        path.move_to(10.0, 10.0);
        path.line_to(90.0, 10.0);

        let butt_params = StrokeParams {
            width: 4.0,
            cap: StrokeCap::Butt,
            ..Default::default()
        };
        let round_params = StrokeParams {
            width: 4.0,
            cap: StrokeCap::Round,
            ..Default::default()
        };

        let butt_mesh = path.build_stroke_mesh(butt_params).expect("butt mesh");
        let round_mesh = path.build_stroke_mesh(round_params).expect("round mesh");

        // Round caps add vertices for semicircle
        assert!(
            round_mesh.vertices.len() > butt_mesh.vertices.len(),
            "round cap ({}) should have more vertices than butt ({})",
            round_mesh.vertices.len(),
            butt_mesh.vertices.len()
        );

        // Round cap bounds should extend by half_width
        assert!(round_mesh.bounds.x < butt_mesh.bounds.x, "round cap should extend left");
    }

    #[test]
    fn test_stroke_join_produces_two_vertices_per_join() {
        // L-shaped path with 90° corner - each join produces exactly 2 vertices
        let mut path = Path::new();
        path.move_to(0.0, 0.0);
        path.line_to(50.0, 0.0);
        path.line_to(50.0, 50.0);

        let miter_params = StrokeParams {
            width: 4.0,
            join: StrokeJoin::Miter,
            miter_limit: 10.0,
            ..Default::default()
        };
        let bevel_params = StrokeParams {
            width: 4.0,
            join: StrokeJoin::Bevel,
            ..Default::default()
        };
        let round_params = StrokeParams {
            width: 4.0,
            join: StrokeJoin::Round,
            ..Default::default()
        };

        let miter_mesh = path.build_stroke_mesh(miter_params).expect("miter mesh");
        let bevel_mesh = path.build_stroke_mesh(bevel_params).expect("bevel mesh");
        let round_mesh = path.build_stroke_mesh(round_params).expect("round mesh");

        // All join types produce same vertex count (2 per join, no fan triangles)
        assert_eq!(miter_mesh.vertices.len(), bevel_mesh.vertices.len(), "miter and bevel should have same vertex count");
        assert_eq!(miter_mesh.vertices.len(), round_mesh.vertices.len(), "miter and round should have same vertex count (no fans in Stage 2)");
    }

    #[test]
    fn test_stroke_miter_limit_clamp() {
        // Sharp acute angle that would create a huge miter
        let mut path = Path::new();
        path.move_to(0.0, 0.0);
        path.line_to(50.0, 0.0);
        path.line_to(45.0, 5.0); // Very sharp angle back

        let params = StrokeParams {
            width: 4.0,
            join: StrokeJoin::Miter,
            miter_limit: 4.0,
            ..Default::default()
        };

        let mesh = path.build_stroke_mesh(params).expect("should produce mesh");

        // The miter should be clamped - no vertex should be too far from the corner
        let corner = [50.0, 0.0];
        let max_allowed_dist = params.miter_limit * params.width;

        for v in &mesh.vertices {
            let dx = v[0] - corner[0];
            let dy = v[1] - corner[1];
            let dist = (dx * dx + dy * dy).sqrt();
            // Only check vertices near the corner
            if dist < 20.0 {
                assert!(dist <= max_allowed_dist, "vertex {:?} is {} from corner, max allowed {}", v, dist, max_allowed_dist);
            }
        }
    }

    #[test]
    fn test_stroke_closed_rectangle_bounds() {
        let mut path = Path::new();
        path.move_to(0.0, 0.0);
        path.line_to(100.0, 0.0);
        path.line_to(100.0, 50.0);
        path.line_to(0.0, 50.0);
        path.close();

        let params = StrokeParams {
            width: 4.0,
            ..Default::default()
        };
        let mesh = path.build_stroke_mesh(params).expect("should produce mesh");

        assert!(!mesh.vertices.is_empty());
        assert!(!mesh.indices.is_empty());

        // Closed stroke bounds should expand by half stroke width from geometry
        // Miter joins at 90° expand by half_width * sqrt(2) ≈ 2.83 for width 4
        assert!(mesh.bounds.x < 0.0, "closed stroke should expand left");
        assert!(mesh.bounds.y < 0.0, "closed stroke should expand top");
        assert!(mesh.bounds.x + mesh.bounds.width > 100.0, "closed stroke should expand right");
        assert!(mesh.bounds.y + mesh.bounds.height > 50.0, "closed stroke should expand bottom");
    }

    #[test]
    fn test_stroke_closed_vs_open_path() {
        // Closed path
        let mut closed_path = Path::new();
        closed_path.move_to(0.0, 0.0);
        closed_path.line_to(100.0, 0.0);
        closed_path.line_to(100.0, 100.0);
        closed_path.close();

        // Open path (no caps since using butt)
        let mut open_path = Path::new();
        open_path.move_to(0.0, 0.0);
        open_path.line_to(100.0, 0.0);
        open_path.line_to(100.0, 100.0);
        open_path.line_to(0.0, 0.0);

        let params = StrokeParams {
            width: 2.0,
            cap: StrokeCap::Butt,
            ..Default::default()
        };

        let closed_mesh = closed_path.build_stroke_mesh(params).expect("closed mesh");
        let open_mesh = open_path.build_stroke_mesh(params).expect("open mesh");

        // Both should produce geometry
        assert!(!closed_mesh.vertices.is_empty());
        assert!(!open_mesh.vertices.is_empty());
    }

    #[test]
    fn test_stroke_degenerate_single_point() {
        let mut path = Path::new();
        path.move_to(50.0, 50.0);

        let params = StrokeParams::default();
        let result = path.build_stroke_mesh(params);

        assert!(result.is_none(), "single point path should return None");
    }

    #[test]
    fn test_stroke_degenerate_repeated_points() {
        let mut path = Path::new();
        path.move_to(50.0, 50.0);
        path.line_to(50.0, 50.0);
        path.line_to(50.0, 50.0);

        let params = StrokeParams::default();
        let result = path.build_stroke_mesh(params);

        assert!(result.is_none(), "repeated points path should return None");
    }

    #[test]
    fn test_stroke_empty_path() {
        let path = Path::new();
        let params = StrokeParams::default();
        let result = path.build_stroke_mesh(params);

        assert!(result.is_none(), "empty path should return None");
    }

    #[test]
    fn test_stroke_with_curves() {
        // Path with a quadratic curve - should be flattened and stroked
        let mut path = Path::new();
        path.move_to(0.0, 0.0);
        path.quad_to(50.0, 50.0, 100.0, 0.0);

        let params = StrokeParams {
            width: 2.0,
            ..Default::default()
        };
        let mesh = path.build_stroke_mesh(params).expect("should produce mesh");

        assert!(!mesh.vertices.is_empty());
        assert!(!mesh.indices.is_empty());

        // The curve should produce more vertices than a simple line
        assert!(mesh.vertices.len() > 4, "curved stroke should have multiple segments");
    }

    #[test]
    fn test_stroke_index_count_predictable() {
        // Simple 2-segment open path with butt caps
        let mut path = Path::new();
        path.move_to(0.0, 0.0);
        path.line_to(50.0, 0.0);
        path.line_to(100.0, 0.0);

        let params = StrokeParams {
            width: 2.0,
            cap: StrokeCap::Butt,
            ..Default::default()
        };
        let mesh = path.build_stroke_mesh(params).expect("should produce mesh");

        // 2 segments = 2 quads = 4 triangles = 12 indices
        // Plus join produces 1 quad = 2 triangles = 6 indices
        // But we share vertices at joins, so: 6 vertices, 12 indices for 2 quads
        assert!(mesh.indices.len() > 0);
        assert_eq!(mesh.indices.len() % 3, 0, "indices should be multiple of 3");
    }
}
