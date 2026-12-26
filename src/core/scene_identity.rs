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

/// Opaque key for authored scene identity.
///
/// The paint owner chooses a stable value for the node it authors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SceneNodeKey {
    leaf:       u64,
    occurrence: u64,
    anonymous:  bool,
}

impl SceneNodeKey {
    /// Uses any supplied `u64` as the authored key value.
    pub const fn new(value: u64) -> Self {
        Self {
            leaf:       value,
            occurrence: 0,
            anonymous:  false,
        }
    }

    pub(crate) fn for_occurrence(self, occurrence: u64) -> Self {
        debug_assert_ne!(occurrence, 0);
        Self { occurrence, ..self }
    }

    pub(crate) fn anonymous_occurrence(occurrence: u64, ordinal: u64) -> Self {
        debug_assert_ne!(occurrence, 0);
        Self {
            leaf: ordinal,
            occurrence,
            anonymous: true,
        }
    }
}

impl From<u64> for SceneNodeKey {
    fn from(value: u64) -> Self {
        Self::new(value)
    }
}

/// The type tag returned by [`SceneNode::kind`](super::scene::SceneNode::kind).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SceneNodeKind {
    /// Solid-filled rectangle.
    Rect = 1,

    /// Bordered rectangle, including the per-corner `BorderRectCorners` form.
    BorderRect = 2,

    /// Rounded fill, including the per-corner `RoundedRectCorners` form.
    RoundedRect = 3,

    /// Text run with positioned glyphs.
    Text = 4,

    /// Textured image quad.
    Image = 5,

    /// Clip region for child nodes.
    Clip = 6,

    /// Scene layer grouping children for compositing.
    Layer = 7,

    /// Scroll transform that translates child nodes by the negative offset.
    Scroll = 8,

    /// Circular shape.
    Circle = 9,

    /// Elliptical shape.
    Ellipse = 10,

    /// Single line segment.
    Line = 11,

    /// Sequence of connected line segments.
    Polyline = 12,

    /// Vector path node.
    Path = 13,

    /// Vertical scrollbar track overlay.
    ScrollbarV = 14,

    /// Horizontal scrollbar track overlay.
    ScrollbarH = 15,

    /// Drop shadow, inner shadow, or focus ring.
    Shadow = 16,

    /// Rectangle with a gradient fill.
    GradientRect = 17,

    /// Saturation/value field of a color picker.
    ColorPickerSv = 18,

    /// Arc or ring gauge.
    RadialGauge = 19,

    /// SPEC-HAL-354: Engine-owned retained fragment boundary.
    RetainedFragment = 20,

    /// SPEC-HAL-358: Explicit luminous line/polyline contour.
    LuminousContour = 21,

    /// HAL-388: finite local ambient glow.
    LocalAmbientGlow = 22,

    /// HAL386/389: checked direct analytic face.
    AnalyticSurface = 23,

    /// Frosted-glass node with a backdrop from the same surface.
    FrostedGlass = 24,
}
