//! SPEC-HAL-083: Scene Node Identity Types
//!
//! # Identity Contract (FROZEN - SPEC-HAL-083 Phase-2)
//!
//! **This API is structurally frozen. Any extension requires explicit SPEC-HAL-083 Phase-3.**
//!
//! ## Invariants
//!
//! 1. **Identity is WIDGET-OWNED ONLY.** Widgets derive keys from their stable IDs.
//! 2. **SceneBuilder NEVER invents identity.** It only passes through what widgets provide.
//! 3. **`key == None` means ephemeral.** The node is recreated every frame without tracking.
//! 4. **Uniqueness is enforced per frame.** Duplicate keys panic in debug builds.
//!
//! These rules are load-bearing for future diff logic. Do not weaken them.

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
    Shadow = 16,
    GradientRect = 17,
    ColorPickerSv = 18,
    RadialGauge = 19,
    /// SPEC-HAL-354: Engine-owned retained fragment boundary.
    RetainedFragment = 20,
    /// SPEC-HAL-358: Explicit luminous line/polyline contour.
    LuminousContour = 21,
}
