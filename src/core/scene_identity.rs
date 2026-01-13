//! RFC-HAL-083 Phase-0: Scene Node Identity Types
//!
//! Identity is WIDGET-OWNED ONLY. SceneBuilder does not generate identity.
//! Uniqueness enforced per frame in debug builds.

/// Widget-owned stable token for scene node identity.
/// Uniqueness is enforced per frame in debug builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SceneNodeKey(u64);

impl SceneNodeKey {
    /// Create a key from a u64 value.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
}

impl From<u64> for SceneNodeKey {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

/// Classification of scene node types for future diffing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SceneNodeKind {
    Rect = 1,
    BorderRect = 2,
    RoundedRect = 3,
    Text = 4,
    Image = 5,
    Clip = 6,
    Layer = 7,
    Scroll = 8,
    Circle = 9,
    Ellipse = 10,
    Line = 11,
    Polyline = 12,
    Path = 13,
    ScrollbarV = 14,
    ScrollbarH = 15,
}
