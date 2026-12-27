//! CPU cache for resolved path meshes.
//!
//! The renderer projects contours and tessellates paths before inserting
//! the resulting meshes. Entries store vertices, indices and bounds together
//! with a caller-supplied frame number for age-based eviction.

use std::collections::HashMap;

use super::path::{FillRule, PathMesh};

/// Contour projection mode recorded in a mesh key.
///
/// The renderer applies the mode to contour points before tessellation. Its
/// path resolver chooses `Center` for fills and `Edge` for strokes it
/// tessellates. Supplied meshes bypass cache lookup.
#[derive(Clone, Copy, Hash, Eq, PartialEq, Debug)]
pub enum PixelSnapMode {
    /// Keep the contour coordinates unchanged.
    None,

    /// Round the physical coordinate and convert back to logical space using
    /// `(value * scale).round() / scale`.
    Center,

    /// Use the lower integer physical coordinate plus half a pixel, then
    /// convert to logical space using `((value * scale).floor() + 0.5) / scale`.
    Edge,
}

// SPEC-HAL-264 INV-VMP-004 (proposed) leaves color and theme out of the geometry key.
/// Caller-supplied key for resolved path geometry.
///
/// Equality across all fields selects the stored entry. The caller supplies
/// the path hash and the geometry and projection parameters for the mesh.
#[derive(Clone, Hash, Eq, PartialEq, Debug)]
pub struct MeshCacheKey {
    /// Caller-supplied hash of the path content.
    pub path_hash: u64,

    /// Render width encoded in half-logical-pixel units.
    pub render_width_q: u32,

    /// Render height encoded in half-logical-pixel units.
    pub render_height_q: u32,

    /// Stroke width encoded in quarter-logical-pixel units. The current path
    /// resolver stores zero here and accepts supplied stroke meshes directly.
    pub stroke_width_q: u32,

    /// `true` for a fill and `false` for the legacy stroke classification.
    pub is_fill: bool,

    /// Fill rule for the combined path contours.
    pub fill_rule: FillRule,

    /// Effective projection scale encoded in one-eighth units.
    pub dpr_q: u32,

    /// Exact `f32` bits of the effective projection scale, distinguishing
    /// scales that share the same quantized bucket.
    pub dpr_bits: u32,

    /// Contour projection mode used to build the mesh.
    pub snap_mode: PixelSnapMode,
}

impl MeshCacheKey {
    /// Encodes a logical size in half-pixel units as `(size * 2.0).round() as u32`.
    pub fn quantize_size(size: f32) -> u32 {
        (size * 2.0).round() as u32
    }

    /// Encodes a logical stroke width in quarter-pixel units as
    /// `(width * 4.0).round() as u32`.
    pub fn quantize_stroke(width: f32) -> u32 {
        (width * 4.0).round() as u32
    }

    /// Encodes the effective projection scale in eighths as
    /// `(dpr * 8.0).round() as u32`.
    pub fn quantize_dpr(dpr: f32) -> u32 {
        (dpr * 8.0).round() as u32
    }
}

// ============================================================================
// MeshCacheEntry (internal)
// ============================================================================

/// Internal cache entry storing tessellated mesh and access metadata.
///
/// SPEC-HAL-264 §5: Stores geometry only — no color, tint, or theme data.
struct MeshCacheEntry {
    mesh:            PathMesh,
    last_used_frame: u64,
}

/// Cache of CPU path meshes indexed by [`MeshCacheKey`].
///
/// Lookups and inserts record caller-supplied frame numbers for age-based
/// removal.
pub struct MeshCache {
    entries: HashMap<MeshCacheKey, MeshCacheEntry>,
}

impl MeshCache {
    /// Creates an empty mesh cache.
    pub fn new() -> Self {
        Self { entries: HashMap::new() }
    }

    /// Borrows the mesh for an equal key, or returns `None` if absent.
    ///
    /// A hit replaces the stored last-used frame with `current_frame`.
    pub fn get(&mut self, key: &MeshCacheKey, current_frame: u64) -> Option<&PathMesh> {
        self.entries.get_mut(key).map(|entry| {
            entry.last_used_frame = current_frame;
            &entry.mesh
        })
    }

    /// Stores the caller's resolved mesh and frame number under the supplied
    /// key, replacing any equal-key entry and its timestamp.
    pub fn insert(&mut self, key: MeshCacheKey, mesh: PathMesh, current_frame: u64) {
        self.entries.insert(
            key,
            MeshCacheEntry {
                mesh,
                last_used_frame: current_frame,
            },
        );
    }

    /// Removes entries whose age strictly exceeds `max_age_frames`. Age is
    /// `current_frame.saturating_sub(last_used_frame)`.
    ///
    /// Entries are considered in map traversal order. The cap of
    /// `max_evictions` limits removals. The map can still visit every entry.
    pub fn evict_stale(&mut self, current_frame: u64, max_age_frames: u64, max_evictions: usize) {
        let mut evicted = 0;
        self.entries.retain(|_, entry| {
            // Keep the remaining entries once the removal budget is spent.
            if evicted >= max_evictions {
                return true;
            }

            if current_frame.saturating_sub(entry.last_used_frame) > max_age_frames {
                evicted += 1;
                false
            } else {
                true
            }
        });
    }

    /// Clears all stored mesh entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns the number of stored entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns whether the cache has zero entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
