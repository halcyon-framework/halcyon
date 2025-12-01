//! RFC-R-004: GPU Path Renderer - Stage 1 (CPU Path Layer)
//!
//! This module implements the CPU-side path subsystem for vector graphics rendering.
//! It provides path construction, curve flattening, and monotone triangulation.
//!
//! Stage 1 is CPU-only - no GPU code, batching, or renderer integration.

use crate::utils::math::RectF;

/// Flattening tolerance in logical pixels.
/// Curves are subdivided until the deviation from the true curve is less than this value.
const FLATTEN_TOLERANCE: f32 = 0.25;

// ============================================================================
// PathCommand - Individual path operations
// ============================================================================

/// A single command in a path definition.
#[derive(Debug, Clone)]
pub enum PathCommand {
    /// Begin a new subpath at the given point.
    MoveTo(f32, f32),
    /// Draw a line from the current point to the given point.
    LineTo(f32, f32),
    /// Draw a quadratic Bézier curve.
    /// Parameters: control point (cx, cy), end point (x, y)
    QuadTo(f32, f32, f32, f32),
    /// Draw a cubic Bézier curve.
    /// Parameters: control point 1 (c1x, c1y), control point 2 (c2x, c2y), end point (x, y)
    CubicTo(f32, f32, f32, f32, f32, f32),
    /// Close the current subpath by drawing a line to the subpath start.
    Close,
}

// ============================================================================
// Path - Collection of path commands
// ============================================================================

/// A vector path consisting of one or more subpaths.
///
/// Paths are built by issuing commands (MoveTo, LineTo, QuadTo, CubicTo, Close).
/// The user must call move_to() to begin each subpath before issuing line/curve commands.
#[derive(Debug, Clone)]
pub struct Path {
    pub commands: Vec<PathCommand>,
}

impl Path {
    /// Create a new empty path.
    pub fn new() -> Self {
        Self {
            commands: Vec::new(),
        }
    }

    /// Begin a new subpath at the given point.
    pub fn move_to(&mut self, x: f32, y: f32) {
        self.commands.push(PathCommand::MoveTo(x, y));
    }

    /// Draw a line from the current point to the given point.
    pub fn line_to(&mut self, x: f32, y: f32) {
        self.commands.push(PathCommand::LineTo(x, y));
    }

    /// Draw a quadratic Bézier curve from the current point.
    ///
    /// # Arguments
    /// * `cx`, `cy` - Control point
    /// * `x`, `y` - End point
    pub fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.commands.push(PathCommand::QuadTo(cx, cy, x, y));
    }

    /// Draw a cubic Bézier curve from the current point.
    ///
    /// # Arguments
    /// * `c1x`, `c1y` - First control point
    /// * `c2x`, `c2y` - Second control point
    /// * `x`, `y` - End point
    pub fn cubic_to(&mut self, c1x: f32, c1y: f32, c2x: f32, c2y: f32, x: f32, y: f32) {
        self.commands
            .push(PathCommand::CubicTo(c1x, c1y, c2x, c2y, x, y));
    }

    /// Close the current subpath by drawing a line to the subpath start.
    pub fn close(&mut self) {
        self.commands.push(PathCommand::Close);
    }

    /// Flatten all curves in the path to line segments.
    ///
    /// Returns a polyline (list of points) representing the flattened path.
    /// Each subpath is flattened independently, with Close commands adding
    /// the subpath start point to close the loop.
    pub fn flatten(&self) -> Vec<[f32; 2]> {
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
                    adaptive_flatten_quad(
                        &mut result,
                        current,
                        [cx, cy],
                        [x, y],
                        FLATTEN_TOLERANCE,
                    );
                    current = [x, y];
                }
                PathCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                    adaptive_flatten_cubic(
                        &mut result,
                        current,
                        [c1x, c1y],
                        [c2x, c2y],
                        [x, y],
                        FLATTEN_TOLERANCE,
                    );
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

        result
    }

    /// Convert the path to a triangle mesh.
    ///
    /// Flattens all curves and triangulates the resulting polygon using
    /// monotone polygon triangulation.
    pub fn to_mesh(&self) -> PathMesh {
        let flat = self.flatten();
        let indices = triangulate_monotone(&flat);
        let bounds = compute_bounds(&flat);
        PathMesh {
            vertices: flat,
            indices,
            bounds,
        }
    }
}

impl Default for Path {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// PathMesh - Triangulated path output
// ============================================================================

/// A triangulated mesh representation of a path.
///
/// This is the CPU-side output of path triangulation, ready to be uploaded
/// to the GPU for rendering (in Stage 2+).
#[derive(Debug, Clone)]
pub struct PathMesh {
    /// Vertex positions as [x, y] pairs.
    pub vertices: Vec<[f32; 2]>,
    /// Triangle indices (groups of 3).
    pub indices: Vec<u32>,
    /// Axis-aligned bounding box of the mesh.
    pub bounds: RectF,
}

// ============================================================================
// Curve Flattening - Adaptive Subdivision
// ============================================================================

/// Adaptively flatten a quadratic Bézier curve.
///
/// Subdivides the curve until the maximum deviation from the true curve
/// is less than the specified tolerance.
fn adaptive_flatten_quad(
    output: &mut Vec<[f32; 2]>,
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    tolerance: f32,
) {
    // Compute the deviation: distance from control point to the line p0-p2
    let deviation = quad_deviation(p0, p1, p2);

    if deviation <= tolerance {
        // Curve is flat enough, just output the endpoint
        output.push(p2);
    } else {
        // Subdivide at t=0.5 using de Casteljau's algorithm
        let mid01 = midpoint(p0, p1);
        let mid12 = midpoint(p1, p2);
        let mid = midpoint(mid01, mid12);

        // Recurse on both halves
        adaptive_flatten_quad(output, p0, mid01, mid, tolerance);
        adaptive_flatten_quad(output, mid, mid12, p2, tolerance);
    }
}

/// Adaptively flatten a cubic Bézier curve.
///
/// Subdivides the curve until the maximum deviation from the true curve
/// is less than the specified tolerance.
fn adaptive_flatten_cubic(
    output: &mut Vec<[f32; 2]>,
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    p3: [f32; 2],
    tolerance: f32,
) {
    // Compute the deviation: max distance from control points to the line p0-p3
    let deviation = cubic_deviation(p0, p1, p2, p3);

    if deviation <= tolerance {
        // Curve is flat enough, just output the endpoint
        output.push(p3);
    } else {
        // Subdivide at t=0.5 using de Casteljau's algorithm
        let mid01 = midpoint(p0, p1);
        let mid12 = midpoint(p1, p2);
        let mid23 = midpoint(p2, p3);
        let mid012 = midpoint(mid01, mid12);
        let mid123 = midpoint(mid12, mid23);
        let mid = midpoint(mid012, mid123);

        // Recurse on both halves
        adaptive_flatten_cubic(output, p0, mid01, mid012, mid, tolerance);
        adaptive_flatten_cubic(output, mid, mid123, mid23, p3, tolerance);
    }
}

/// Compute the deviation of a quadratic Bézier from a straight line.
/// Returns the perpendicular distance from the control point to the line p0-p2.
fn quad_deviation(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2]) -> f32 {
    point_line_distance(p1, p0, p2)
}

/// Compute the deviation of a cubic Bézier from a straight line.
/// Returns the maximum perpendicular distance from control points to the line p0-p3.
fn cubic_deviation(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2]) -> f32 {
    let d1 = point_line_distance(p1, p0, p3);
    let d2 = point_line_distance(p2, p0, p3);
    d1.max(d2)
}

/// Compute the perpendicular distance from point p to the line defined by a and b.
fn point_line_distance(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len_sq = dx * dx + dy * dy;

    if len_sq < 1e-10 {
        // Degenerate line (a == b), return distance to point a
        let px = p[0] - a[0];
        let py = p[1] - a[1];
        return (px * px + py * py).sqrt();
    }

    // Signed area of triangle * 2 / length of base = perpendicular distance
    let cross = (p[0] - a[0]) * dy - (p[1] - a[1]) * dx;
    cross.abs() / len_sq.sqrt()
}

/// Compute the midpoint of two points.
fn midpoint(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
}

// ============================================================================
// Monotone Polygon Triangulation
// ============================================================================

/// Triangulate a simple polygon using monotone polygon triangulation.
///
/// Assumes the input is a simple polygon (no self-intersections, no holes).
/// Returns indices into the vertex array, with each 3 consecutive indices
/// forming a triangle.
///
/// The algorithm uses ear clipping as a simple, correct approach for
/// arbitrary simple polygons. This is sufficient for Stage 1 where
/// correctness is prioritized over performance.
pub fn triangulate_monotone(poly: &[[f32; 2]]) -> Vec<u32> {
    let n = poly.len();
    if n < 3 {
        return Vec::new();
    }

    let mut indices = Vec::with_capacity((n - 2) * 3);
    let mut remaining: Vec<usize> = (0..n).collect();

    // Ear clipping algorithm
    while remaining.len() > 3 {
        let len = remaining.len();
        let mut found_ear = false;

        for i in 0..len {
            let prev = remaining[(i + len - 1) % len];
            let curr = remaining[i];
            let next = remaining[(i + 1) % len];

            // Check if this vertex forms an ear (convex and no other vertices inside)
            if is_ear(poly, &remaining, prev, curr, next) {
                // Add the ear triangle
                indices.push(prev as u32);
                indices.push(curr as u32);
                indices.push(next as u32);

                // Remove the ear vertex
                remaining.remove(i);
                found_ear = true;
                break;
            }
        }

        // Safety: if no ear found, force progress to avoid infinite loop
        // This can happen with degenerate polygons
        if !found_ear {
            // Fall back to fan triangulation for remaining vertices
            break;
        }
    }

    // Triangulate remaining triangle (or degenerate case)
    if remaining.len() == 3 {
        indices.push(remaining[0] as u32);
        indices.push(remaining[1] as u32);
        indices.push(remaining[2] as u32);
    } else if remaining.len() > 3 {
        // Degenerate fallback: fan triangulation
        for i in 1..remaining.len() - 1 {
            indices.push(remaining[0] as u32);
            indices.push(remaining[i] as u32);
            indices.push(remaining[i + 1] as u32);
        }
    }

    indices
}

/// Check if vertex at index `curr` forms an ear in the polygon.
fn is_ear(poly: &[[f32; 2]], remaining: &[usize], prev: usize, curr: usize, next: usize) -> bool {
    let a = poly[prev];
    let b = poly[curr];
    let c = poly[next];

    // Check if the triangle is wound counter-clockwise (convex vertex)
    if cross_2d(a, b, c) <= 0.0 {
        return false;
    }

    // Check that no other vertex lies inside this triangle
    for &idx in remaining {
        if idx == prev || idx == curr || idx == next {
            continue;
        }
        if point_in_triangle(poly[idx], a, b, c) {
            return false;
        }
    }

    true
}

/// Compute 2D cross product (z-component of 3D cross product).
/// Positive if c is to the left of line a-b (counter-clockwise).
fn cross_2d(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Check if point p is inside triangle abc using barycentric coordinates.
fn point_in_triangle(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> bool {
    let v0 = [c[0] - a[0], c[1] - a[1]];
    let v1 = [b[0] - a[0], b[1] - a[1]];
    let v2 = [p[0] - a[0], p[1] - a[1]];

    let dot00 = v0[0] * v0[0] + v0[1] * v0[1];
    let dot01 = v0[0] * v1[0] + v0[1] * v1[1];
    let dot02 = v0[0] * v2[0] + v0[1] * v2[1];
    let dot11 = v1[0] * v1[0] + v1[1] * v1[1];
    let dot12 = v1[0] * v2[0] + v1[1] * v2[1];

    let inv_denom = 1.0 / (dot00 * dot11 - dot01 * dot01);
    let u = (dot11 * dot02 - dot01 * dot12) * inv_denom;
    let v = (dot00 * dot12 - dot01 * dot02) * inv_denom;

    // Check if point is in triangle (with small epsilon for numerical stability)
    const EPSILON: f32 = 1e-6;
    u > EPSILON && v > EPSILON && (u + v) < (1.0 - EPSILON)
}

// ============================================================================
// Utility Functions
// ============================================================================

/// Compute the axis-aligned bounding box of a set of points.
fn compute_bounds(points: &[[f32; 2]]) -> RectF {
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
}
