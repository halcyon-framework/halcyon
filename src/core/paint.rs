//! Paint Abstraction Layer
//!
//! This module defines scene-agnostic types and traits for widget painting.
//! Widgets depend on this module, NOT on `core::scene`. The scene module
//! implements `PaintSink` to bridge widgets to the actual scene graph.
//!
//! # Authority Contract
//!
//! - Widgets import `core::paint` for all painting operations
//! - `core::scene` imports `core::paint` and implements `PaintSink`
//! - Widgets NEVER import `core::scene` directly
//!
//! This creates a one-way dependency: widget → paint ← scene

use crate::{
    core::{
        math::{Point, RectF},
        scene_identity::SceneNodeKey,
        text_engine::GlyphRun,
    },
    renderer::path::{FillRule, PathFillError},
};
use std::{fmt, sync::Arc};

// ============================================================================
// COLOR (owned by paint, not scene)
// ============================================================================

/// Converts one encoded sRGB RGB channel through the existing piecewise transfer.
/// Uses the `0.04045` boundary and runtime `powf` branch; input is not clamped or validated.
/// Alpha is a separate quantity and is not transformed by the Color constructors.
#[inline]
pub fn srgb_to_linear(s: f32) -> f32 {
    if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
}

/// Decodes the low 24 bits of `0xRRGGBB` to encoded sRGB floats in `[0, 1]`.
/// Upper bits are ignored. This returns RGB only, without linearization or alpha decoding.
#[inline]
pub const fn decode_hex_srgb(hex: u32) -> [f32; 3] {
    [
        ((hex >> 16) & 0xFF) as f32 / 255.0,
        ((hex >> 8) & 0xFF) as f32 / 255.0,
        (hex & 0xFF) as f32 / 255.0,
    ]
}

// IEC sRGB's 256 encoded channel values, rounded once to binary32.
// A literal and a runtime `powf` can differ by one ULP on WebAssembly;
// hex-authored colors must retain exact identity for stock material admission.
const SRGB8_LINEAR_BITS: [u32; 256] = [
    0x00000000, 0x399f22b4, 0x3a1f22b4, 0x3a6eb40e, 0x3a9f22b4, 0x3ac6eb61, 0x3aeeb40e, 0x3b0b3e5d, 0x3b1f22b4, 0x3b33070a, 0x3b46eb61, 0x3b5b518e, 0x3b70f18f,
    0x3b83e1c6, 0x3b8fe616, 0x3b9c87fd, 0x3ba9c9b6, 0x3bb7ad6f, 0x3bc6354a, 0x3bd56360, 0x3be539c1, 0x3bf5ba71, 0x3c0373b6, 0x3c0c6153, 0x3c15a705, 0x3c1f45be,
    0x3c293e6b, 0x3c3391f7, 0x3c3e4149, 0x3c494d44, 0x3c54b6c9, 0x3c607eb4, 0x3c6ca5df, 0x3c792d22, 0x3c830aa9, 0x3c89af9f, 0x3c9085dc, 0x3c978dc6, 0x3c9ec7c2,
    0x3ca63433, 0x3cadd37d, 0x3cb5a602, 0x3cbdac21, 0x3cc5e63a, 0x3cce54ac, 0x3cd6f7d5, 0x3cdfd010, 0x3ce8ddba, 0x3cf2212d, 0x3cfb9ac3, 0x3d02a56a, 0x3d0798dd,
    0x3d0ca7e6, 0x3d11d2af, 0x3d171964, 0x3d1c7c30, 0x3d21fb3c, 0x3d2796b2, 0x3d2d4ebb, 0x3d332381, 0x3d39152b, 0x3d3f23e4, 0x3d454fd2, 0x3d4b991d, 0x3d51ffec,
    0x3d588468, 0x3d5f26b6, 0x3d65e6fd, 0x3d6cc563, 0x3d73c20e, 0x3d7add24, 0x3d810b65, 0x3d84b793, 0x3d88732e, 0x3d8c3e48, 0x3d9018f4, 0x3d940344, 0x3d97fd49,
    0x3d9c0715, 0x3da020ba, 0x3da44a4a, 0x3da883d6, 0x3daccd6f, 0x3db12727, 0x3db5910f, 0x3dba0b38, 0x3dbe95b3, 0x3dc33090, 0x3dc7dbe0, 0x3dcc97b4, 0x3dd1641d,
    0x3dd6412b, 0x3ddb2eee, 0x3de02d76, 0x3de53cd4, 0x3dea5d18, 0x3def8e51, 0x3df4d090, 0x3dfa23e5, 0x3dff885e, 0x3e027f06, 0x3e05427f, 0x3e080ea2, 0x3e0ae377,
    0x3e0dc104, 0x3e10a753, 0x3e13966a, 0x3e168e51, 0x3e198f0f, 0x3e1c98ac, 0x3e1fab30, 0x3e22c6a1, 0x3e25eb07, 0x3e29186a, 0x3e2c4ed0, 0x3e2f8e42, 0x3e32d6c5,
    0x3e362862, 0x3e39831f, 0x3e3ce703, 0x3e405417, 0x3e43ca60, 0x3e4749e6, 0x3e4ad2af, 0x3e4e64c3, 0x3e520029, 0x3e55a4e7, 0x3e595305, 0x3e5d0a89, 0x3e60cb7a,
    0x3e6495df, 0x3e6869be, 0x3e6c471f, 0x3e702e07, 0x3e741e7e, 0x3e78188b, 0x3e7c1c33, 0x3e8014bf, 0x3e822039, 0x3e84308b, 0x3e8645b8, 0x3e885fc3, 0x3e8a7eb0,
    0x3e8ca281, 0x3e8ecb3b, 0x3e90f8df, 0x3e932b72, 0x3e9562f6, 0x3e979f6f, 0x3e99e0e0, 0x3e9c274c, 0x3e9e72b6, 0x3ea0c321, 0x3ea31890, 0x3ea57307, 0x3ea7d288,
    0x3eaa3716, 0x3eaca0b6, 0x3eaf0f68, 0x3eb18332, 0x3eb3fc15, 0x3eb67a14, 0x3eb8fd34, 0x3ebb8576, 0x3ebe12de, 0x3ec0a56e, 0x3ec33d2a, 0x3ec5da14, 0x3ec87c30,
    0x3ecb2380, 0x3ecdd008, 0x3ed081ca, 0x3ed338c9, 0x3ed5f508, 0x3ed8b68a, 0x3edb7d52, 0x3ede4963, 0x3ee11abf, 0x3ee3f169, 0x3ee6cd65, 0x3ee9aeb5, 0x3eec955b,
    0x3eef815c, 0x3ef272b8, 0x3ef56974, 0x3ef86593, 0x3efb6716, 0x3efe6e00, 0x3f00bd2b, 0x3f02460c, 0x3f03d1a5, 0x3f055ff7, 0x3f06f104, 0x3f0884cd, 0x3f0a1b54,
    0x3f0bb499, 0x3f0d509f, 0x3f0eef65, 0x3f1090ef, 0x3f12353d, 0x3f13dc50, 0x3f15862a, 0x3f1732cc, 0x3f18e237, 0x3f1a946e, 0x3f1c4970, 0x3f1e0140, 0x3f1fbbde,
    0x3f21794d, 0x3f23398c, 0x3f24fc9f, 0x3f26c285, 0x3f288b41, 0x3f2a56d2, 0x3f2c253c, 0x3f2df67f, 0x3f2fca9c, 0x3f31a194, 0x3f337b6a, 0x3f35581d, 0x3f3737b0,
    0x3f391a24, 0x3f3aff7a, 0x3f3ce7b2, 0x3f3ed2cf, 0x3f40c0d2, 0x3f42b1bc, 0x3f44a58e, 0x3f469c49, 0x3f4895ef, 0x3f4a9280, 0x3f4c91ff, 0x3f4e946c, 0x3f5099c9,
    0x3f52a216, 0x3f54ad56, 0x3f56bb88, 0x3f58ccaf, 0x3f5ae0cc, 0x3f5cf7df, 0x3f5f11ea, 0x3f612eef, 0x3f634eee, 0x3f6571e9, 0x3f6797e0, 0x3f69c0d5, 0x3f6becca,
    0x3f6e1bbf, 0x3f704db5, 0x3f7282ae, 0x3f74baab, 0x3f76f5ae, 0x3f7933b6, 0x3f7b74c6, 0x3f7db8de, 0x3f800000,
];

#[inline]
pub(crate) fn decode_hex_linear(hex: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| f32::from_bits(SRGB8_LINEAR_BITS[((hex >> shift) & 0xff) as usize]))
}

#[cfg(test)]
mod srgb_hex_tests {
    use super::*;

    #[test]
    fn srgb_hex_conversion_preserves_stock_material_identity() {
        // Check every encoded channel against the independent f64 transfer.
        for channel in 0..=255_u32 {
            let s = f64::from(channel) / 255.0;
            let expected = if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) } as f32;
            let hex = channel * 0x010101;
            let paint = Color::from_hex(std::hint::black_box(hex));
            let scene = crate::core::scene::Color::from_hex(std::hint::black_box(hex));
            assert_eq!(paint.r.to_bits(), expected.to_bits(), "encoded channel {channel}");
            assert_eq!([paint.r, paint.g, paint.b, paint.a], [scene.r, scene.g, scene.b, scene.a]);
            assert_eq!([paint.r, paint.g, paint.b, paint.a], [expected, expected, expected, 1.0]);
        }
        for (hex, literal) in [
            (0xfafafa, Color::from_hex(0xfafafa)),
            (0xe9eaeb, Color::from_hex(0xe9eaeb)),
            (0x272829, Color::from_hex(0x272829)),
            (0x343537, Color::from_hex(0x343537)),
        ] {
            assert_eq!(literal, Color::from_hex(std::hint::black_box(hex)));
        }
    }
}

/// Raw RGBA value with RGB interpreted in linear space and alpha stored independently.
/// Encoded RGB enters through explicit sRGB conversion. Public fields and constructors
/// do not enforce unit range, finiteness or straight/premultiplied association;
/// supported rendering domains remain the consuming pipeline's contract.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    /// Raw linear red component.
    pub r: f32,

    /// Raw linear green component.
    pub g: f32,

    /// Raw linear blue component.
    pub b: f32,

    /// Raw alpha component, independent of RGB transfer and not automatically clamped.
    pub a: f32,
}

impl Color {
    /// Converts the low `0xRRGGBB` bytes through the fixed 256-entry linear binary32 table,
    /// ignoring upper bits and storing alpha `1.0`. This is not a call to the runtime
    /// `powf` transfer; identical rounding with `from_srgb` is not promised.
    #[inline]
    pub fn from_hex(hex: u32) -> Self {
        let [r, g, b] = decode_hex_linear(hex);
        Self { r, g, b, a: 1.0 }
    }

    /// Converts the three encoded RGB inputs through `srgb_to_linear` and stores `a` unchanged.
    /// No component is clamped, validated or automatically premultiplied.
    #[inline]
    pub fn from_srgb(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self {
            r: srgb_to_linear(r),
            g: srgb_to_linear(g),
            b: srgb_to_linear(b),
            a,
        }
    }

    /// Stores the supplied linear RGB and alpha components unchanged, with no conversion or validation.
    #[inline]
    pub const fn from_linear(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Zero RGB with alpha `0.0`.
    pub const TRANSPARENT: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };

    /// Unit linear RGB with alpha `1.0`.
    pub const WHITE: Self = Self {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };

    /// Zero linear RGB with alpha `1.0`.
    pub const BLACK: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };

    /// Copies the color with raw replacement alpha, leaving RGB unchanged.
    /// It performs no reassociation, conversion or clamping.
    #[inline]
    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    /// Multiplies each RGB component by the stored alpha and preserves that alpha.
    /// This explicit arithmetic performs no transfer conversion, range validation or implicit undo.
    #[inline]
    pub fn premultiply(self) -> Self {
        Self {
            r: self.r * self.a,
            g: self.g * self.a,
            b: self.b * self.a,
            a: self.a,
        }
    }

    /// Interpolates each stored RGBA component with the raw factor `t`.
    /// The factor is not clamped, so extrapolation is possible; this is component interpolation,
    /// not alpha compositing or a new color-space conversion.
    #[inline]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }

    /// Moves RGB toward linear white using raw `amount`, preserving alpha.
    /// The amount and result are not clamped; values outside `[0, 1]` extrapolate.
    #[inline]
    pub fn lighten(self, amount: f32) -> Self {
        Self {
            r: self.r + (1.0 - self.r) * amount,
            g: self.g + (1.0 - self.g) * amount,
            b: self.b + (1.0 - self.b) * amount,
            a: self.a,
        }
    }

    /// Multiplies RGB by `1.0 - amount`, preserving alpha.
    /// The raw amount and result are not clamped.
    #[inline]
    pub fn darken(self, amount: f32) -> Self {
        Self {
            r: self.r * (1.0 - amount),
            g: self.g * (1.0 - amount),
            b: self.b * (1.0 - amount),
            a: self.a,
        }
    }

    /// Copies stored components as `[r, g, b, a]` without transfer conversion or premultiplication.
    /// Packing and association requirements remain with the actual consumer.
    #[inline]
    pub fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

impl Default for Color {
    /// Returns `TRANSPARENT`, without conversion or allocation.
    fn default() -> Self {
        Self::TRANSPARENT
    }
}

/// Raw per-corner logical radii with independent public storage.
/// Construction does not validate sign, finiteness or fit against a rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundedCorners {
    /// Top-left logical radius.
    pub tl: f32,

    /// Top-right logical radius.
    pub tr: f32,

    /// Bottom-left logical radius.
    pub bl: f32,

    /// Bottom-right logical radius.
    pub br: f32,
}

impl RoundedCorners {
    /// Copies the supplied raw radius to all four corners.
    pub fn uniform(radius: f32) -> Self {
        Self {
            tl: radius,
            tr: radius,
            bl: radius,
            br: radius,
        }
    }

    /// Stores raw radii in argument order `tl`, `tr`, `bl`, `br`, without validation or normalization.
    pub fn new(tl: f32, tr: f32, bl: f32, br: f32) -> Self {
        Self { tl, tr, bl, br }
    }

    /// Tests every radius with numeric `== 0.0`; no tolerance or validity check is applied.
    pub fn is_zero(&self) -> bool {
        self.tl == 0.0 && self.tr == 0.0 && self.bl == 0.0 && self.br == 0.0
    }

    /// Tests adjacent stored radii with numeric equality, without tolerance or finiteness validation.
    pub fn is_uniform(&self) -> bool {
        self.tl == self.tr && self.tr == self.bl && self.bl == self.br
    }

    /// Copies `tl` as `Some` when the existing equality test is uniform, otherwise returns `None`.
    pub fn uniform_radius(&self) -> Option<f32> {
        if self.is_uniform() { Some(self.tl) } else { None }
    }

    /// Subtracts `inset` from each radius using the existing `max(0.0)` arithmetic.
    /// A negative inset can increase radii; this changes no rectangle or layout geometry.
    pub fn inset(&self, inset: f32) -> Self {
        Self {
            tl: (self.tl - inset).max(0.0),
            tr: (self.tr - inset).max(0.0),
            bl: (self.bl - inset).max(0.0),
            br: (self.br - inset).max(0.0),
        }
    }

    /// Returns the existing chained `f32::max` result over the four stored radii.
    pub fn max_radius(&self) -> f32 {
        self.tl.max(self.tr).max(self.bl).max(self.br)
    }

    /// Convert to array [tl, tr, br, bl] for shader upload.
    pub fn to_array(&self) -> [f32; 4] {
        [self.tl, self.tr, self.br, self.bl]
    }
}

impl Default for RoundedCorners {
    /// Returns four zero radii.
    fn default() -> Self {
        Self {
            tl: 0.0,
            tr: 0.0,
            bl: 0.0,
            br: 0.0,
        }
    }
}

/// Raw per-side logical border widths, ordered top/right/bottom/left.
/// This value supplies metrics; it validates no geometry and selects no border-rendering path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BorderWidths {
    /// Raw logical top width.
    pub top: f32,

    /// Raw logical right width.
    pub right: f32,

    /// Raw logical bottom width.
    pub bottom: f32,

    /// Raw logical left width.
    pub left: f32,
}

impl BorderWidths {
    /// Copies raw `w` to all four sides without checking sign or finiteness.
    pub fn uniform(w: f32) -> Self {
        Self {
            top:    w,
            right:  w,
            bottom: w,
            left:   w,
        }
    }

    /// Returns zero widths on all four sides.
    pub fn zero() -> Self {
        Self {
            top:    0.0,
            right:  0.0,
            bottom: 0.0,
            left:   0.0,
        }
    }

    /// Requires each adjacent absolute difference (top/right, right/bottom, bottom/left)
    /// to be strictly less than `0.001`. It does not compare every side directly with top
    /// or normalize widths.
    pub fn is_uniform(&self) -> bool {
        (self.top - self.right).abs() < 0.001 && (self.right - self.bottom).abs() < 0.001 && (self.bottom - self.left).abs() < 0.001
    }

    /// Returns raw `left + right` without clamping.
    pub fn horizontal(&self) -> f32 {
        self.left + self.right
    }

    /// Returns raw `top + bottom` without clamping.
    pub fn vertical(&self) -> f32 {
        self.top + self.bottom
    }
}

/// A raw logical background rectangle relative to a text position, with its supplied color.
/// The data does not create selection, hit geometry, layout ownership or a paint operation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextBackgroundSpan {
    /// Logical horizontal offset from the text position.
    pub x_offset: f32,

    /// Logical vertical offset from the text position.
    pub y_offset: f32,

    /// Raw logical span width; no nonnegative constraint is enforced by this value.
    pub width: f32,

    /// Raw logical span height; no nonnegative constraint is enforced by this value.
    pub height: f32,

    /// The background's supplied Color value.
    pub color: Color,
}

/// Unsigned scalar paint-order component, not complete global ordering authority.
/// The engine's `EffectivePaintOrder` also qualifies surface-local modal/composition
/// membership. A scalar alone grants no clip, subtree or surface escape.
pub type ZIndex = u32;

/// Conventional local scalar layer `2` for ordinary content/background primitives.
pub const LAYER_CONTENT: ZIndex = 2;

/// Conventional local focus-cue layer `5`; cue eligibility and complete order retain their framework owners.
pub const LAYER_FOCUS: ZIndex = 5;

/// Engine-owned closed decorative affordance channel `6`; explicit composition enrollment remains required.
pub const LAYER_MAIN_AFFORDANCE: ZIndex = 6;

/// Conventional local scrollbar scalar layer `7`, within the existing composition scope.
pub const LAYER_SCROLLBAR: ZIndex = 7;

/// Existing overlay-channel scalar threshold `1000`, not a guarantee of global topmost output.
/// Actual modal/subtree/text ordering and clip/surface boundaries remain engine-owned.
pub const LAYER_OVERLAY: ZIndex = 1000;

/// Engine-owned membership of one closed ordinary-control composition interval.
/// This is presentation metadata, never a primitive or widget identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ControlSubtreeMember {
    pub(crate) scope:        crate::utils::id::TreeWidgetId,
    pub(crate) z_index:      ZIndex,
    pub(crate) member_index: usize,
}

/// Closed AppRoot composition prefix. It never changes a producer's local Z.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ModalPaintBand {
    AnchoredPopover,
    Modal(usize),
    WindowForeground,
}

/// Complete per-surface order, including the admitted AppRoot modal prefix.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EffectivePaintOrder {
    modal_band: Option<ModalPaintBand>,
    members:    Option<Arc<[ControlSubtreeMember]>>,
    z_index:    ZIndex,
}

impl EffectivePaintOrder {
    pub(crate) fn new(z_index: ZIndex, members: Option<Arc<[ControlSubtreeMember]>>) -> Self {
        Self {
            modal_band: None,
            members: members.filter(|members| !members.is_empty()),
            z_index,
        }
    }

    pub(crate) fn with_modal_band(mut self, band: Option<ModalPaintBand>) -> Self {
        self.modal_band = band;
        self
    }

    pub(crate) fn modal_band(&self) -> Option<ModalPaintBand> {
        self.modal_band
    }
    pub(crate) fn in_main_underlay(&self) -> bool {
        self.modal_band.is_none() && self.z_index < LAYER_OVERLAY
    }

    #[cfg(test)]
    pub(crate) fn scalar(z_index: ZIndex) -> Self {
        Self::new(z_index, None)
    }

    #[cfg(test)]
    pub(crate) fn members(&self) -> &[ControlSubtreeMember] {
        self.members.as_deref().unwrap_or(&[])
    }
}

impl Ord for EffectivePaintOrder {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let band = self.modal_band.cmp(&other.modal_band);
        if band != std::cmp::Ordering::Equal {
            return band;
        }
        let a = self.members.as_deref().unwrap_or(&[]);
        let b = other.members.as_deref().unwrap_or(&[]);
        for depth in 0..=a.len().max(b.len()) {
            let left = a.get(depth);
            let right = b.get(depth);
            let order = left.map_or(self.z_index, |m| m.z_index).cmp(&right.map_or(other.z_index, |m| m.z_index));
            if order != std::cmp::Ordering::Equal {
                return order;
            }
            match (left, right) {
                (Some(left), Some(right)) => {
                    // Equal-anchor unrelated scopes remain closed intervals. This
                    // identity tie is deterministic bookkeeping, not paint authority.
                    let order = left.scope.0.cmp(&right.scope.0).then_with(|| left.member_index.cmp(&right.member_index));
                    if order != std::cmp::Ordering::Equal {
                        return order;
                    }
                }
                (None, None) => return std::cmp::Ordering::Equal,
                (None, Some(_)) => return std::cmp::Ordering::Less,
                (Some(_), None) => return std::cmp::Ordering::Greater,
            }
        }
        unreachable!("effective paint order terminates at a primitive")
    }
}

impl PartialOrd for EffectivePaintOrder {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

// LUMINOUS CONTOUR (SPEC-HAL-358)

/// Maximum number of authored points accepted by the ordinary luminous-contour sink.
pub const MAX_LUMINOUS_CONTOUR_POINTS: usize = 16_385;

/// Maximum number of static fronts stored in a [`LuminousContourFronts`] value.
pub const MAX_LUMINOUS_CONTOUR_FRONTS: usize = 8;
const LUMINOUS_CONTOUR_FRONT_KNOT_INTERVALS: usize = 8;
const MAX_LUMINOUS_CONTOUR_SEGMENT_KNOTS: usize = 2 + MAX_LUMINOUS_CONTOUR_FRONTS * (LUMINOUS_CONTOUR_FRONT_KNOT_INTERVALS + 1);

/// Checked core, inner-aura and outer-halo values for a luminous contour.
/// Radii use logical pixels. This value contains no contour geometry, clock or animation;
/// the caller supplies current front positions separately.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LuminousContourAppearance {
    core_luminance_lift:  f32,
    inner_aura_radius:    f32,
    inner_aura_intensity: f32,
    halo_radius:          f32,
    halo_intensity:       f32,
    halo_falloff:         f32,
    front_opacity_boost:  f32,
}

impl LuminousContourAppearance {
    /// Creates an outer halo with zero core lift, inner aura and front opacity boost.
    ///
    /// Returns an error unless all inputs are finite, `halo_radius` is in `0..=8`,
    /// `halo_intensity` is in `0..=0.25` and `halo_falloff` is in `2..=8`.
    pub fn try_new(halo_radius: f32, halo_intensity: f32, halo_falloff: f32) -> Result<Self, LuminousContourError> {
        Self::try_new_zoned(0.0, 0.0, 0.0, halo_radius, halo_intensity, halo_falloff)
    }

    /// Creates independently configured core, inner aura and outer halo zones.
    ///
    /// All inputs must be finite. Core lift and inner intensity accept `0..=0.75`, inner
    /// radius `0..=4`, halo radius `0..=8`, halo intensity `0..=0.25` and falloff `2..=8`.
    /// The inner radius must not exceed the halo radius. Returns the first corresponding
    /// [`LuminousContourError`] on rejection; front opacity boost starts at zero.
    pub fn try_new_zoned(
        core_luminance_lift: f32,
        inner_aura_radius: f32,
        inner_aura_intensity: f32,
        halo_radius: f32,
        halo_intensity: f32,
        halo_falloff: f32,
    ) -> Result<Self, LuminousContourError> {
        // Check finite per-zone bounds independently.
        // Then require the inner radius not to exceed the outer halo radius.
        if !core_luminance_lift.is_finite() || !(0.0..=0.75).contains(&core_luminance_lift) {
            return Err(LuminousContourError::InvalidCoreLuminanceLift);
        }

        if !inner_aura_radius.is_finite() || !(0.0..=4.0).contains(&inner_aura_radius) {
            return Err(LuminousContourError::InvalidInnerAuraRadius);
        }

        if !inner_aura_intensity.is_finite() || !(0.0..=0.75).contains(&inner_aura_intensity) {
            return Err(LuminousContourError::InvalidInnerAuraIntensity);
        }

        if !halo_radius.is_finite() || !(0.0..=8.0).contains(&halo_radius) {
            return Err(LuminousContourError::InvalidHaloRadius);
        }

        if !halo_intensity.is_finite() || !(0.0..=0.25).contains(&halo_intensity) {
            return Err(LuminousContourError::InvalidHaloIntensity);
        }

        if !halo_falloff.is_finite() || !(2.0..=8.0).contains(&halo_falloff) {
            return Err(LuminousContourError::InvalidHaloFalloff);
        }

        if inner_aura_radius > halo_radius {
            return Err(LuminousContourError::InvalidAuraRadiusOrder);
        }

        Ok(Self {
            core_luminance_lift,
            inner_aura_radius,
            inner_aura_intensity,
            halo_radius,
            halo_intensity,
            halo_falloff,
            front_opacity_boost: 0.0,
        })
    }

    /// Returns a copy with localized source-alpha uplift at static fronts.
    ///
    /// Returns [`LuminousContourError::InvalidFrontOpacityBoost`] unless `boost` is finite
    /// and in `0..=1`. Zero is stored as positive zero and preserves the original response;
    /// the source color itself is unchanged.
    pub fn with_front_opacity_boost(self, boost: f32) -> Result<Self, LuminousContourError> {
        if !boost.is_finite() || !(0.0..=1.0).contains(&boost) {
            return Err(LuminousContourError::InvalidFrontOpacityBoost);
        }

        Ok(Self {
            front_opacity_boost: if boost == 0.0 { 0.0 } else { boost },
            ..self
        })
    }

    /// Returns the source-alpha boost at fronts, in `0..=1`.
    pub const fn front_opacity_boost(self) -> f32 {
        self.front_opacity_boost
    }

    /// Returns the core luminance lift, in `0..=0.75`.
    pub const fn core_luminance_lift(self) -> f32 {
        self.core_luminance_lift
    }

    /// Returns the inner-aura radius in logical pixels.
    pub const fn inner_aura_radius(self) -> f32 {
        self.inner_aura_radius
    }

    /// Returns the inner-aura intensity, in `0..=0.75`.
    pub const fn inner_aura_intensity(self) -> f32 {
        self.inner_aura_intensity
    }

    /// Returns the outer-halo radius in logical pixels.
    pub const fn halo_radius(self) -> f32 {
        self.halo_radius
    }

    /// Returns the outer-halo intensity, in `0..=0.25`.
    pub const fn halo_intensity(self) -> f32 {
        self.halo_intensity
    }

    /// Returns the halo falloff exponent, in `2..=8`.
    pub const fn halo_falloff(self) -> f32 {
        self.halo_falloff
    }
}

/// One caller-positioned static energy range along a luminous contour.
/// Distance and half extent use logical arc-length units; the contour sink checks the
/// front against the actual contour length and core width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LuminousContourFront {
    distance:    f32,
    half_extent: f32,
    intensity:   f32,
}

impl LuminousContourFront {
    /// Creates a finite front with nonnegative distance, half extent in `2..=32` logical
    /// pixels and intensity in `0..=1`. Returns the corresponding field error otherwise.
    /// The eventual contour's length and core width are checked when it is emitted.
    pub fn try_new(distance: f32, half_extent: f32, intensity: f32) -> Result<Self, LuminousContourError> {
        // Check the front's own finite distance, extent and intensity bounds.
        // Contour length and core-width constraints are deferred to emission.
        if !distance.is_finite() || distance < 0.0 {
            return Err(LuminousContourError::InvalidFrontDistance);
        }

        if !half_extent.is_finite() || !(2.0..=32.0).contains(&half_extent) {
            return Err(LuminousContourError::InvalidFrontHalfExtent);
        }

        if !intensity.is_finite() || !(0.0..=1.0).contains(&intensity) {
            return Err(LuminousContourError::InvalidFrontIntensity);
        }

        Ok(Self {
            distance,
            half_extent,
            intensity,
        })
    }

    /// Returns the authored distance along the contour.
    pub const fn distance(self) -> f32 {
        self.distance
    }

    /// Returns the authored half extent in logical pixels.
    pub const fn half_extent(self) -> f32 {
        self.half_extent
    }

    /// Returns the front intensity, in `0..=1`.
    pub const fn intensity(self) -> f32 {
        self.intensity
    }
}

/// Inline storage for up to [`MAX_LUMINOUS_CONTOUR_FRONTS`] static fronts.
/// Construction copies values without allocating a heap buffer and retains caller order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LuminousContourFronts {
    entries: [Option<LuminousContourFront>; MAX_LUMINOUS_CONTOUR_FRONTS],
    len:     u8,
}

impl LuminousContourFronts {
    /// Creates an empty front set.
    pub const fn empty() -> Self {
        Self {
            entries: [None; MAX_LUMINOUS_CONTOUR_FRONTS],
            len:     0,
        }
    }

    /// Copies fronts in their supplied order.
    /// Returns [`LuminousContourError::TooManyFronts`] if the slice exceeds the fixed capacity;
    /// contour-relative distance and width checks remain with the paint sink.
    pub fn try_from_slice(fronts: &[LuminousContourFront]) -> Result<Self, LuminousContourError> {
        if fronts.len() > MAX_LUMINOUS_CONTOUR_FRONTS {
            return Err(LuminousContourError::TooManyFronts);
        }

        let mut result = Self::empty();
        for (index, front) in fronts.iter().copied().enumerate() {
            result.entries[index] = Some(front);
        }
        result.len = fronts.len() as u8;

        Ok(result)
    }

    /// Returns the number of stored fronts.
    pub const fn len(self) -> usize {
        self.len as usize
    }

    /// Returns whether the set contains no fronts.
    pub const fn is_empty(self) -> bool {
        self.len == 0
    }

    /// Iterates over copied fronts in their original order.
    pub fn iter(&self) -> impl Iterator<Item = LuminousContourFront> + '_ {
        self.entries[..self.len()].iter().flatten().copied()
    }
}

impl Default for LuminousContourFronts {
    /// Creates the same empty set as [`Self::empty`].
    fn default() -> Self {
        Self::empty()
    }
}

/// Rejection from luminous-contour value construction or ordinary scene emission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LuminousContourError {
    /// Core lift is nonfinite or outside `0..=0.75`.
    InvalidCoreLuminanceLift,

    /// Inner-aura radius is nonfinite or outside `0..=4` logical pixels.
    InvalidInnerAuraRadius,

    /// Inner-aura intensity is nonfinite or outside `0..=0.75`.
    InvalidInnerAuraIntensity,

    /// Inner-aura radius exceeds the outer-halo radius.
    InvalidAuraRadiusOrder,

    /// Halo radius is nonfinite or outside `0..=8` logical pixels.
    InvalidHaloRadius,

    /// Halo intensity is nonfinite or outside `0..=0.25`.
    InvalidHaloIntensity,

    /// Halo falloff is nonfinite or outside `2..=8`.
    InvalidHaloFalloff,

    /// Front opacity boost is nonfinite or outside `0..=1`.
    InvalidFrontOpacityBoost,

    /// Front distance is nonfinite or negative.
    InvalidFrontDistance,

    /// Front half extent is nonfinite or outside `2..=32` logical pixels.
    InvalidFrontHalfExtent,

    /// Front intensity is nonfinite or outside `0..=1`.
    InvalidFrontIntensity,

    /// The supplied set exceeds the inline front capacity.
    TooManyFronts,

    /// The contour does not contain `2..=16385` points.
    InvalidPointCount,

    /// A contour point has a nonfinite coordinate.
    NonFinitePoint,

    /// An adjacent point pair has nonpositive or nonfinite length.
    DegenerateSegment,

    /// The accumulated contour length is not positive and finite.
    NonFiniteTotalLength,

    /// Core width is nonfinite or outside `0.25..=4` logical pixels.
    InvalidCoreWidth,

    /// A straight linear RGBA channel is nonfinite or outside `0..=1`.
    InvalidColor,

    /// A front distance exceeds the complete contour arc length.
    FrontBeyondContour,

    /// A front half extent is smaller than the core width.
    FrontNarrowerThanCore,
}

impl fmt::Display for LuminousContourError {
    /// Writes the concrete validation failure as a human-readable message.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidCoreLuminanceLift => "core luminance lift must be finite and in 0..=0.75",
            Self::InvalidInnerAuraRadius => "inner aura radius must be finite and in 0..=4 logical pixels",
            Self::InvalidInnerAuraIntensity => "inner aura intensity must be finite and in 0..=0.75",
            Self::InvalidAuraRadiusOrder => "inner aura radius must not exceed outer halo radius",
            Self::InvalidHaloRadius => "halo radius must be finite and in 0..=8 logical pixels",
            Self::InvalidHaloIntensity => "halo intensity must be finite and in 0..=0.25",
            Self::InvalidHaloFalloff => "halo falloff must be finite and in 2..=8",
            Self::InvalidFrontOpacityBoost => "front opacity boost must be finite and in 0..=1",
            Self::InvalidFrontDistance => "front distance must be finite and non-negative",
            Self::InvalidFrontHalfExtent => "front half extent must be finite and in 2..=32 logical pixels",
            Self::InvalidFrontIntensity => "front intensity must be finite and in 0..=1",
            Self::TooManyFronts => "a luminous contour admits at most eight fronts",
            Self::InvalidPointCount => "a luminous contour requires 2..=16385 points",
            Self::NonFinitePoint => "all luminous-contour points must be finite",
            Self::DegenerateSegment => "all adjacent luminous-contour points must form positive-length segments",
            Self::NonFiniteTotalLength => "luminous-contour total arc length must be positive and finite",
            Self::InvalidCoreWidth => "luminous-contour core width must be finite and in 0.25..=4 logical pixels",
            Self::InvalidColor => "luminous-contour color must be finite linear RGBA in 0..=1",
            Self::FrontBeyondContour => "front distance exceeds the contour arc length",
            Self::FrontNarrowerThanCore => "front half extent must be at least the contour core width",
        };

        formatter.write_str(message)
    }
}

impl std::error::Error for LuminousContourError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LuminousContourRegion {
    pub start:                  Point,
    pub end:                    Point,
    pub start_ownership_normal: Point,
    pub end_ownership_normal:   Point,
    pub start_gain:             f32,
    pub end_gain:               f32,
}

#[derive(Debug, Clone, Copy)]
struct ResolvedLuminousContourFront {
    start:     f32,
    end:       f32,
    center:    f32,
    intensity: f32,
}

// Resolve fronts against the whole contour before splitting individual segments.
fn resolve_luminous_contour_fronts(total_length: f32, fronts: &LuminousContourFronts) -> [Option<ResolvedLuminousContourFront>; MAX_LUMINOUS_CONTOUR_FRONTS] {
    let mut resolved = [None; MAX_LUMINOUS_CONTOUR_FRONTS];
    for (index, front) in fronts.iter().enumerate() {
        let target_length = (front.half_extent() * 2.0).min(total_length);
        let start = (front.distance() - front.half_extent()).clamp(0.0, total_length - target_length);
        let end = start + target_length;
        resolved[index] = Some(ResolvedLuminousContourFront {
            start,
            end,
            center: (start + end) * 0.5,
            intensity: front.intensity(),
        });
    }

    resolved
}

fn luminous_contour_front_gain(distance: f32, fronts: &[Option<ResolvedLuminousContourFront>; MAX_LUMINOUS_CONTOUR_FRONTS]) -> f32 {
    fronts.iter().flatten().fold(0.0, |gain, front| {
        let half_extent = (front.end - front.start) * 0.5;
        let triangular = (1.0 - (distance - front.center).abs() / half_extent).clamp(0.0, 1.0);
        let smooth = triangular * triangular * (3.0 - 2.0 * triangular);
        gain.max(front.intensity * smooth)
    })
}

fn luminous_contour_unit_direction(a: Point, b: Point) -> Point {
    let inverse_length = 1.0 / a.distance(b);
    Point::new((b.x - a.x) * inverse_length, (b.y - a.y) * inverse_length)
}

fn luminous_contour_join_normal(incoming: Point, outgoing: Point) -> Point {
    let x = incoming.x + outgoing.x;
    let y = incoming.y + outgoing.y;
    let length_squared = x * x + y * y;

    if length_squared <= 1.0e-6 {
        return Point::new(0.0, 0.0);
    }

    let inverse_length = 1.0 / length_squared.sqrt();
    Point::new(x * inverse_length, y * inverse_length)
}

fn luminous_contour_interpolate(a: Point, b: Point, t: f32) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

/// Visit the single-owner analytic regions for a complete luminous contour.
///
/// The return value is the number of emitted regions. Batching and GPU lowering
/// both use this function so their counts cannot diverge.
pub(crate) fn visit_luminous_contour_regions(
    points: &[Point],
    total_length: f32,
    fronts: &LuminousContourFronts,
    mut visitor: impl FnMut(LuminousContourRegion),
) -> u32 {
    let resolved_fronts = resolve_luminous_contour_fronts(total_length, fronts);
    let source_segment_count = points.len() - 1;
    let closed = points[0] == points[points.len() - 1];
    let mut emitted = 0u32;
    let mut source_start_distance = 0.0;

    for source_index in 0..source_segment_count {
        let source_start = points[source_index];
        let source_end = points[source_index + 1];
        let source_length = source_start.distance(source_end);
        let source_end_distance = source_start_distance + source_length;
        let source_direction = luminous_contour_unit_direction(source_start, source_end);

        // Adjacent source segments share ownership normals, including the closing join.
        let source_start_normal = if source_index > 0 {
            luminous_contour_join_normal(luminous_contour_unit_direction(points[source_index - 1], source_start), source_direction)
        } else if closed {
            luminous_contour_join_normal(luminous_contour_unit_direction(points[source_segment_count - 1], points[source_segment_count]), source_direction)
        } else {
            Point::new(0.0, 0.0)
        };

        let source_end_normal = if source_index + 1 < source_segment_count {
            luminous_contour_join_normal(source_direction, luminous_contour_unit_direction(source_end, points[source_index + 2]))
        } else if closed {
            luminous_contour_join_normal(source_direction, luminous_contour_unit_direction(points[0], points[1]))
        } else {
            Point::new(0.0, 0.0)
        };

        // Split at front samples so region endpoints carry the same gain used by lowering.
        let mut knots = [0.0; MAX_LUMINOUS_CONTOUR_SEGMENT_KNOTS];
        knots[0] = source_start_distance;
        knots[1] = source_end_distance;
        let mut knot_count = 2usize;

        for front in resolved_fronts.iter().flatten() {
            for knot_index in 0..=LUMINOUS_CONTOUR_FRONT_KNOT_INTERVALS {
                let t = knot_index as f32 / LUMINOUS_CONTOUR_FRONT_KNOT_INTERVALS as f32;
                let knot = front.start + (front.end - front.start) * t;
                if knot > source_start_distance && knot < source_end_distance {
                    knots[knot_count] = knot;
                    knot_count += 1;
                }
            }
        }

        knots[..knot_count].sort_by(f32::total_cmp);
        let mut unique_count = 1usize;
        for knot_index in 1..knot_count {
            if knots[knot_index] != knots[unique_count - 1] {
                knots[unique_count] = knots[knot_index];
                unique_count += 1;
            }
        }

        for region_index in 0..unique_count - 1 {
            let start_distance = knots[region_index];
            let end_distance = knots[region_index + 1];
            let start_t = (start_distance - source_start_distance) / source_length;
            let end_t = (end_distance - source_start_distance) / source_length;

            visitor(LuminousContourRegion {
                start:                  luminous_contour_interpolate(source_start, source_end, start_t),
                end:                    luminous_contour_interpolate(source_start, source_end, end_t),
                start_ownership_normal: if region_index == 0 { source_start_normal } else { source_direction },
                end_ownership_normal:   if region_index + 1 == unique_count - 1 { source_end_normal } else { source_direction },
                start_gain:             luminous_contour_front_gain(start_distance, &resolved_fronts),
                end_gain:               luminous_contour_front_gain(end_distance, &resolved_fronts),
            });
            emitted += 1;
        }

        source_start_distance = source_end_distance;
    }

    emitted
}

// TRACK DISPLAY STYLE (SPEC-HAL-278)

/// Presentation choice for track-based widgets such as sliders and progress bars.
/// The consuming widget owns value, input and geometry; selecting a style does not
/// supply those behaviors or admit a renderer pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrackDisplayStyle {
    /// Thin track with circular thumb presentation; the default style.
    #[default]
    Track,

    /// Filled rectangular bar presentation, with handles where the widget supplies them.
    Bar,

    /// Thick bar with fully rounded ends.
    Pill,

    /// Circular arc or ring presentation using the radial-gauge path.
    Radial,
}

// SHADOW MODE (owned by paint, not scene)

/// Paint-layer shadow shape requested through [`PaintSink::push_shadow`].
/// A ring request describes paint; it does not acquire focus or decide focus eligibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ShadowMode {
    /// Falloff outside the shape boundary for a drop shadow.
    Drop = 0,

    /// Falloff inside the shape boundary for an inner shadow.
    Inner = 1,

    /// A band at a fixed distance from the shape boundary.
    Ring = 2,
}

// GRADIENT TYPES (owned by paint, not scene)

/// Gradient interpolation shape used by [`GradientDef`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum GradientKind {
    /// Interpolate along the axis from `p0` to `p1`.
    Linear = 0,

    /// Interpolate outward from center `p0` toward edge point `p1`.
    Radial = 1,
}

/// One raw stop in a gradient definition.
/// This record does not validate its offset or color; [`SurfaceGradient::new`] checks
/// values when constructing the bounded immutable surface representation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorStop {
    /// Normalized position along the gradient, conventionally in `0..=1`.
    pub offset: f32,

    /// Straight linear RGBA; the GPU gradient path premultiplies before interpolation.
    pub color: Color,
}

/// Raw gradient shape, stops and normalized rectangle-local coordinates.
/// Fields remain caller-editable and are not validated by this record. Use
/// [`SurfaceGradient::new`] for checked immutable surface storage.
#[derive(Debug, Clone, PartialEq)]
pub struct GradientDef {
    /// Linear or radial interpolation shape.
    pub kind: GradientKind,

    /// Authored stops; checked surface gradients require two to eight in nondecreasing order.
    pub stops: Vec<ColorStop>,

    /// Normalized start point for a linear gradient or center for a radial gradient.
    pub p0: (f32, f32),

    /// Normalized end point for a linear gradient or edge point for a radial gradient.
    pub p1: (f32, f32),
}

/// Shared immutable, bounded linear or radial gradient definition.
/// Construction checks values and allocates shared storage; it does not prepare GPU resources.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceGradient(std::sync::Arc<GradientDef>);

/// Validation failure while constructing a [`SurfaceGradient`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidSurfaceGradient {
    /// The definition has fewer than two or more than eight stops.
    StopCount,

    /// A `p0` or `p1` coordinate is nonfinite or outside `0..=1`.
    Coordinates,

    /// A stop offset or color channel is nonfinite/out of range, or offsets decrease.
    Stops,
}

impl SurfaceGradient {
    /// Checks a raw definition and stores it in shared immutable storage.
    ///
    /// Requires two to eight stops, finite coordinates/offsets/straight RGBA in `0..=1`
    /// and nondecreasing offsets; equal offsets are accepted. Returns [`InvalidSurfaceGradient`]
    /// on failure. This constructor does not reject a degenerate axis.
    pub fn new(definition: GradientDef) -> Result<Self, InvalidSurfaceGradient> {
        let unit = |v: f32| v.is_finite() && (0.0..=1.0).contains(&v);

        // Check stop count and finite unit coordinates, offsets and channels independently.
        // The final stop check also requires nondecreasing offsets; equal offsets remain valid.
        if !(2..=8).contains(&definition.stops.len()) {
            return Err(InvalidSurfaceGradient::StopCount);
        }

        if ![definition.p0.0, definition.p0.1, definition.p1.0, definition.p1.1].into_iter().all(unit) {
            return Err(InvalidSurfaceGradient::Coordinates);
        }

        if !definition
            .stops
            .iter()
            .all(|s| [s.offset, s.color.r, s.color.g, s.color.b, s.color.a].into_iter().all(unit))
            || !definition.stops.windows(2).all(|s| s[0].offset <= s[1].offset)
        {
            return Err(InvalidSurfaceGradient::Stops);
        }

        Ok(Self(std::sync::Arc::new(definition)))
    }

    /// Borrows the validated definition without copying its stop vector.
    pub fn definition(&self) -> &GradientDef {
        &self.0
    }
}

/// A checked linear gradient mapped in the path's authored coordinate space.
/// The mapping remains independent of the path's eventual bounds; construction does
/// not tessellate a stroke or establish paint-sink support.
#[derive(Debug, Clone)]
pub struct PathGradient {
    mapping_rect: RectF,
    gradient:     SurfaceGradient,
}

/// Validation or sink refusal for an authored-coordinate gradient stroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PathGradientError {
    /// The checked surface gradient is radial rather than linear.
    #[error("stroked paths support only linear gradients")]
    UnsupportedGradient,

    /// The mapping rectangle lacks finite, strictly positive representable extents.
    #[error("the gradient mapping rectangle has no finite representable extent")]
    InvalidMappingRect,

    /// The squared normalized axis length is at most `0.0001`.
    #[error("the normalized gradient axis is degenerate")]
    InvalidAxis,

    /// The path cannot produce a valid stroke mesh.
    #[error("the path does not produce a valid stroke mesh")]
    StrokeUnavailable,

    /// The sink has no gradient-stroke implementation.
    #[error("this paint sink does not support gradient strokes")]
    UnsupportedSink,
}

impl PathGradient {
    /// Creates an authored-coordinate linear mapping.
    ///
    /// Returns [`PathGradientError`] for a non-linear gradient, nonfinite rectangle edges,
    /// nonpositive representable extents or normalized axis squared length at most `0.0001`.
    /// Path projection and stroke availability are checked by the consuming paint path.
    pub fn new(mapping_rect: RectF, gradient: SurfaceGradient) -> Result<Self, PathGradientError> {
        let definition = gradient.definition();

        // Admit the linear interpolation kind before considering mapping geometry.
        // Rectangle extents and normalized-axis length are checked separately below.
        if definition.kind != GradientKind::Linear {
            return Err(PathGradientError::UnsupportedGradient);
        }

        let right = mapping_rect.right();
        let bottom = mapping_rect.bottom();

        // Finite edges must retain positive, representable extents.
        if ![mapping_rect.x, mapping_rect.y, right, bottom].into_iter().all(f32::is_finite) || right <= mapping_rect.x || bottom <= mapping_rect.y {
            return Err(PathGradientError::InvalidMappingRect);
        }

        let dx = definition.p1.0 - definition.p0.0;
        let dy = definition.p1.1 - definition.p0.1;

        // The same normalized-axis threshold used by the R-012 shader.
        if dx * dx + dy * dy <= 0.0001 {
            return Err(PathGradientError::InvalidAxis);
        }

        Ok(Self { mapping_rect, gradient })
    }

    /// Returns the rectangle used to map authored path coordinates.
    pub fn mapping_rect(&self) -> RectF {
        self.mapping_rect
    }

    /// Borrows the checked linear gradient.
    pub fn gradient(&self) -> &SurfaceGradient {
        &self.gradient
    }

    pub(crate) fn projects_finitely(&self, points: &[[f32; 2]]) -> bool {
        let def = self.gradient.definition();
        let axis = [def.p1.0 - def.p0.0, def.p1.1 - def.p0.1];
        let length_squared = axis[0] * axis[0] + axis[1] * axis[1];
        let r = self.mapping_rect;
        points.iter().all(|&[x, y]| {
            let u = (x - r.x) / r.width - def.p0.0;
            let v = (y - r.y) / r.height - def.p0.1;
            ((u * axis[0] + v * axis[1]) / length_squared).is_finite()
        })
    }
}

impl PartialEq for PathGradient {
    /// Compares mapping coordinates, gradient axis and every stop by exact floating-point bits.
    /// This includes signed-zero distinctions rather than approximate numeric equality.
    fn eq(&self, other: &Self) -> bool {
        let mapping = |rect: RectF| [rect.x, rect.y, rect.width, rect.height].map(f32::to_bits);
        let axis = |def: &GradientDef| [def.p0.0, def.p0.1, def.p1.0, def.p1.1].map(f32::to_bits);
        let stop = |s: &ColorStop| [s.offset, s.color.r, s.color.g, s.color.b, s.color.a].map(f32::to_bits);
        let a = self.gradient.definition();
        let b = other.gradient.definition();

        mapping(self.mapping_rect) == mapping(other.mapping_rect) && axis(a) == axis(b) && a.stops.iter().map(stop).eq(b.stops.iter().map(stop))
    }
}

/// A finite immutable light basis for analytic faces and optical coatings.
/// Construction checks and normalizes direction/rotation; this value contains no scene
/// light source, resource handle or animation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnalyticSurfaceLight {
    direction: [f32; 3],
    color:     Color,
    strength:  f32,
    center_uv: crate::core::math::Point,
    radii_uv:  crate::core::math::Point,
    rotation:  crate::core::math::Point,
}

/// Validation or sink refusal for an analytic surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalyticSurfaceError {
    /// An input required to be finite is nonfinite.
    NonFiniteInput,

    /// The smoked-glass base does not match the required opaque three-stop linear gradient.
    InvalidBaseGradient,

    /// A light has invalid direction, rotation, color, strength, center or radii.
    InvalidLight,

    /// A smoked-glass parameter or coupled bevel setting is out of range.
    InvalidParameters,

    /// A rim value is invalid or an effective rim has no usable bevel.
    InvalidRim,

    /// The destination rectangle, corner radii or expanded halo bounds are invalid.
    InvalidGeometry,

    /// The paint sink does not implement analytic surfaces.
    UnsupportedPaintSink,

    /// Bloom is selected with unsupported zero body opacity.
    UnsupportedBloomOpacity,
}
impl fmt::Display for AnalyticSurfaceError {
    /// Writes the analytic-surface refusal category.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HAL386 analytic surface refused: {self:?}")
    }
}
impl std::error::Error for AnalyticSurfaceError {}

fn analytic_unit_color(c: Color) -> bool {
    [c.r, c.g, c.b, c.a].into_iter().all(|v| (0.0..=1.0).contains(&v))
}

impl AnalyticSurfaceLight {
    /// Creates a checked light basis and normalizes its direction and rotation.
    ///
    /// All components must be finite. Direction must have positive Z and squared length
    /// within `0.0001` of one; rotation has the same unit-length tolerance. Color must be
    /// opaque linear RGBA in `0..=1`, strength and center coordinates in `0..=1`, and UV
    /// radii in `0.02..=2`. Returns [`AnalyticSurfaceError`] for the first failed check.
    pub fn try_new(
        direction: [f32; 3],
        color: Color,
        strength: f32,
        center_uv: crate::core::math::Point,
        radii_uv: crate::core::math::Point,
        rotation_cos_sin: crate::core::math::Point,
    ) -> Result<Self, AnalyticSurfaceError> {
        let values = [
            direction[0],
            direction[1],
            direction[2],
            color.r,
            color.g,
            color.b,
            color.a,
            strength,
            center_uv.x,
            center_uv.y,
            radii_uv.x,
            radii_uv.y,
            rotation_cos_sin.x,
            rotation_cos_sin.y,
        ];

        // Check finite components before the independent color/lobe bounds.
        // Direction and rotation must meet their unit-length tolerances before normalization.
        if !values.into_iter().all(f32::is_finite) {
            return Err(AnalyticSurfaceError::NonFiniteInput);
        }

        let length2 = direction.iter().map(|v| v * v).sum::<f32>();
        let rotation2 = rotation_cos_sin.x * rotation_cos_sin.x + rotation_cos_sin.y * rotation_cos_sin.y;

        if direction[2] <= 0.0
            || (length2 - 1.0).abs() > 0.0001
            || (rotation2 - 1.0).abs() > 0.0001
            || !length2.is_finite()
            || !rotation2.is_finite()
            || !analytic_unit_color(color)
            || color.a != 1.0
            || !(0.0..=1.0).contains(&strength)
            || ![center_uv.x, center_uv.y].into_iter().all(|v| (0.0..=1.0).contains(&v))
            || ![radii_uv.x, radii_uv.y].into_iter().all(|v| (0.02..=2.0).contains(&v))
        {
            return Err(AnalyticSurfaceError::InvalidLight);
        }

        // Normalize only admitted direction/rotation; retain the authored lobe coordinates.
        let length = length2.sqrt();
        let rotation_length = rotation2.sqrt();

        Ok(Self {
            direction: direction.map(|v| v / length),
            color,
            strength,
            center_uv,
            radii_uv,
            rotation: crate::core::math::Point::new(rotation_cos_sin.x / rotation_length, rotation_cos_sin.y / rotation_length),
        })
    }

    /// Returns the normalized three-dimensional light direction.
    pub const fn direction(self) -> [f32; 3] {
        self.direction
    }

    /// Returns the opaque linear light color.
    pub const fn color(self) -> Color {
        self.color
    }

    /// Returns the light strength, in `0..=1`.
    pub const fn strength(self) -> f32 {
        self.strength
    }

    /// Returns the normalized surface-local lobe center.
    pub const fn center_uv(self) -> crate::core::math::Point {
        self.center_uv
    }

    /// Returns the surface-local lobe radii.
    pub const fn radii_uv(self) -> crate::core::math::Point {
        self.radii_uv
    }

    /// Returns the normalized two-dimensional rotation as cosine and sine.
    pub const fn rotation_cos_sin(self) -> crate::core::math::Point {
        self.rotation
    }
}

/// Raw inputs checked by [`SurfaceAnalytic::try_smoked_glass`].
/// Creating or changing this record alone performs no validation or scene publication.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmokedGlassParameters {
    /// Body opacity, admitted in `0..=1`.
    pub opacity: f32,

    /// Bevel width in logical pixels: zero or `0.5..=4`.
    pub bevel_width: f32,

    /// Bevel slope in `0..=0.9`; must be zero when bevel width is zero.
    pub bevel_slope: f32,

    /// Roughness, admitted in `0.04..=1`.
    pub roughness: f32,

    /// Ambient contribution strength, admitted in `0..=1`.
    pub ambient_strength: f32,

    /// Diffuse contribution strength, admitted in `0..=1`.
    pub diffuse_strength: f32,

    /// Specular contribution strength, admitted in `0..=1`.
    pub specular_strength: f32,

    /// Relative interior luminance uplift cap, admitted in `0..=0.25`.
    pub max_interior_uplift: f32,
}

/// Checked optional legacy rim tint and strength for a smoked-glass surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceRimLight {
    color:    Color,
    strength: f32,
}
impl SurfaceRimLight {
    /// Creates a rim with finite linear RGBA channels in `0..=1` and strength in `0..=0.20`.
    /// Returns [`AnalyticSurfaceError`] on rejection. A visible rim's bevel dependency is
    /// checked when constructing its enclosing smoked-glass material.
    pub fn try_new(color: Color, strength: f32) -> Result<Self, AnalyticSurfaceError> {
        // Check finite inputs before their independent unit-color and bounded strength ranges.
        // The enclosing smoked-glass constructor checks compatibility with its bevel.
        if ![color.r, color.g, color.b, color.a, strength].into_iter().all(f32::is_finite) {
            return Err(AnalyticSurfaceError::NonFiniteInput);
        }

        if !analytic_unit_color(color) || !(0.0..=0.20).contains(&strength) {
            return Err(AnalyticSurfaceError::InvalidRim);
        }

        Ok(Self { color, strength })
    }

    /// Returns the straight linear rim color.
    pub const fn color(self) -> Color {
        self.color
    }

    /// Returns the rim strength, in `0..=0.20`.
    pub const fn strength(self) -> f32 {
        self.strength
    }
}

/// Checked stationary material-local micrograin.
/// Amplitude is expressed in reference encoded luminance; it is an authoring value,
/// not a monitor-calibration or physical-output guarantee.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceMicrograin {
    scale_px:       f32,
    amplitude_srgb: f32,
    seed:           u32,
}

/// Validation failure for a [`SurfaceMicrograin`] value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceMicrograinError {
    /// Scale or amplitude is nonfinite.
    NonFiniteInput,

    /// Scale is outside `0.75..=3` target pixels.
    ScaleOutOfRange,

    /// Reference encoded-luminance amplitude is outside `0..=8/255`.
    AmplitudeOutOfRange,
}

impl std::fmt::Display for SurfaceMicrograinError {
    /// Writes the failed micrograin constraint.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NonFiniteInput => "micrograin inputs must be finite",
            Self::ScaleOutOfRange => "micrograin scale must be within 0.75..=3 target pixels",
            Self::AmplitudeOutOfRange => "micrograin reference amplitude must be within 0..=8/255",
        })
    }
}
impl std::error::Error for SurfaceMicrograinError {}

impl SurfaceMicrograin {
    /// Creates stationary micrograin with a caller-selected seed.
    /// Returns [`SurfaceMicrograinError`] unless scale is finite and in `0.75..=3` target
    /// pixels and amplitude is finite and in `0..=8/255`. The seed is stored unchanged.
    pub fn try_new(scale_px: f32, amplitude_srgb: f32, seed: u32) -> Result<Self, SurfaceMicrograinError> {
        // Check finiteness before the independent target-pixel scale and reference amplitude bounds.
        // The seed is retained unchanged and is not part of those scalar checks.
        if !scale_px.is_finite() || !amplitude_srgb.is_finite() {
            return Err(SurfaceMicrograinError::NonFiniteInput);
        }

        if !(0.75..=3.0).contains(&scale_px) {
            return Err(SurfaceMicrograinError::ScaleOutOfRange);
        }

        if !(0.0..=8.0 / 255.0).contains(&amplitude_srgb) {
            return Err(SurfaceMicrograinError::AmplitudeOutOfRange);
        }

        Ok(Self {
            scale_px,
            amplitude_srgb,
            seed,
        })
    }

    /// Returns the micrograin scale in target pixels.
    pub const fn scale_px(self) -> f32 {
        self.scale_px
    }

    /// Returns the reference encoded-luminance amplitude.
    pub const fn amplitude_srgb(self) -> f32 {
        self.amplitude_srgb
    }

    /// Returns the stored deterministic grain seed.
    pub const fn seed(self) -> u32 {
        self.seed
    }
}

/// Raw inputs to the checked optical coating in [`GlassSurfaceOptics::try_new`].
/// These public fields do not validate or publish themselves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassSurfaceOpticsParameters {
    /// Bevel width in logical pixels: zero or `0.25..=32`.
    pub bevel_width: f32,

    /// Bevel slope in `0..=0.98`; zero is required when bevel width is zero.
    pub bevel_slope: f32,

    /// Roughness in `0.04..=1`.
    pub roughness: f32,

    /// Normal-incidence reflectance in `0..=1`.
    pub normal_reflectance: f32,

    /// Reflection strength in `0..=1`.
    pub reflection_strength: f32,

    /// Rim strength in `0..=1`; positive values require positive bevel width and slope.
    pub rim_strength: f32,

    /// Rim falloff exponent in `1..=8`.
    pub rim_falloff: f32,
}

/// Validation failure for optical coating or thin-film inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassSurfaceOpticsError {
    /// A coating, tint or thin-film input is nonfinite.
    NonFiniteInput,

    /// A parameter or coupled bevel/rim constraint is out of range.
    InvalidParameters,

    /// A reflection or rim tint channel is outside `0..=1`.
    InvalidColor,
}
impl fmt::Display for GlassSurfaceOpticsError {
    /// Writes the optical-coating refusal category.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HAL386 glass surface optics refused: {self:?}")
    }
}
impl std::error::Error for GlassSurfaceOpticsError {}

/// Checked local HDR extraction and SDR bloom selection.
/// These values select a material response; they do not allocate targets, schedule work
/// or establish that the current render graph can admit the selection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceBloom {
    gain:          f32,
    sigma_logical: f32,
    mix:           f32,
}

/// Validation failure for a [`SurfaceBloom`] selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceBloomError {
    /// Gain, sigma or mix is nonfinite.
    NonFiniteInput,

    /// Gain, sigma or mix is outside its supported range.
    InvalidParameters,
}

impl fmt::Display for SurfaceBloomError {
    /// Writes the bloom refusal category.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HAL395 surface Bloom refused: {self:?}")
    }
}

impl std::error::Error for SurfaceBloomError {}

impl SurfaceBloom {
    /// Creates a finite bloom selection: gain in `0..=8`, sigma zero or `1..=16` logical
    /// pixels, and mix in `0..=1`. Returns [`SurfaceBloomError`] otherwise. Zero gain, sigma
    /// or mix is accepted here and removed by [`GlassSurfaceOptics::with_bloom`].
    pub fn try_new(gain: f32, sigma_logical: f32, mix: f32) -> Result<Self, SurfaceBloomError> {
        // Exclude nonfinite scalars before the separate gain and mix bounds.
        // Sigma admits exactly zero or a value within the active logical-pixel blur range.
        if ![gain, sigma_logical, mix].into_iter().all(f32::is_finite) {
            return Err(SurfaceBloomError::NonFiniteInput);
        }

        if !(0.0..=8.0).contains(&gain) || !(sigma_logical == 0.0 || (1.0..=16.0).contains(&sigma_logical)) || !(0.0..=1.0).contains(&mix) {
            return Err(SurfaceBloomError::InvalidParameters);
        }

        Ok(Self { gain, sigma_logical, mix })
    }

    /// Returns the extraction gain.
    pub const fn gain(&self) -> f32 {
        self.gain
    }

    /// Returns the blur sigma in logical pixels; zero disables the selection when attached.
    pub const fn sigma_logical(&self) -> f32 {
        self.sigma_logical
    }

    /// Returns the bloom mix.
    pub const fn mix(&self) -> f32 {
        self.mix
    }

    fn is_effective(&self) -> bool {
        self.gain > 0.0 && self.sigma_logical > 0.0 && self.mix > 0.0
    }
}

/// Checked angular thin-film parameters for the three-wavelength RGB surrogate.
/// This value is a bounded visual coating, not a spectral-accuracy claim.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThinFilmParams {
    strength:     f32,
    thickness_nm: f32,
    film_ior:     f32,
}

impl ThinFilmParams {
    /// Creates a finite film with strength in `0..=1`, thickness in `100..=900` nanometers
    /// and refractive index in `1.2..=1.7`. Returns [`GlassSurfaceOpticsError`] on rejection.
    pub fn try_new(strength: f32, thickness_nm: f32, film_ior: f32) -> Result<Self, GlassSurfaceOpticsError> {
        // Reject nonfinite scalars before their independent material-authoring ranges.
        // Thickness and refractive index retain their own units and bounds.
        if ![strength, thickness_nm, film_ior].into_iter().all(f32::is_finite) {
            return Err(GlassSurfaceOpticsError::NonFiniteInput);
        }

        if !(0.0..=1.0).contains(&strength) || !(100.0..=900.0).contains(&thickness_nm) || !(1.2..=1.7).contains(&film_ior) {
            return Err(GlassSurfaceOpticsError::InvalidParameters);
        }

        Ok(Self {
            strength,
            thickness_nm,
            film_ior,
        })
    }

    /// Returns the film strength.
    pub const fn strength(&self) -> f32 {
        self.strength
    }

    /// Returns the film thickness in nanometers.
    pub const fn thickness_nm(&self) -> f32 {
        self.thickness_nm
    }

    /// Returns the film refractive index.
    pub const fn film_ior(&self) -> f32 {
        self.film_ior
    }
}

/// Immutable reflection, directional rim and optional thin-film/bloom selection.
/// The coating holds two checked lights and tints; it owns no backdrop, target or GPU resource.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassSurfaceOptics {
    parameters:      GlassSurfaceOpticsParameters,
    lights:          [AnalyticSurfaceLight; 2],
    reflection_tint: Color,
    rim_tint:        Color,
    thin_film:       Option<ThinFilmParams>,
    bloom:           Option<SurfaceBloom>,
}
impl GlassSurfaceOptics {
    /// Checks a coating's parameters and straight linear reflection/rim tints.
    ///
    /// All inputs inspected here must be finite, and tint channels must be in `0..=1`.
    /// Bevel width is zero or `0.25..=32`, slope `0..=0.98`, roughness `0.04..=1`, the
    /// normal reflectance and reflection/rim strengths `0..=1`, and rim falloff `1..=8`. Zero width requires
    /// zero slope; positive rim strength requires both positive width and slope. Returns
    /// [`GlassSurfaceOpticsError`] on failure. Thin film and bloom initially are absent.
    pub fn try_new(
        parameters: GlassSurfaceOpticsParameters,
        lights: [AnalyticSurfaceLight; 2],
        reflection_tint: Color,
        rim_tint: Color,
    ) -> Result<Self, GlassSurfaceOpticsError> {
        let p = parameters;

        // Check finite parameters and tints before their independent color/coefficient bounds.
        // Coupled bevel constraints then ensure that any positive rim has a usable bevel.
        if ![
            p.bevel_width,
            p.bevel_slope,
            p.roughness,
            p.normal_reflectance,
            p.reflection_strength,
            p.rim_strength,
            p.rim_falloff,
            reflection_tint.r,
            reflection_tint.g,
            reflection_tint.b,
            reflection_tint.a,
            rim_tint.r,
            rim_tint.g,
            rim_tint.b,
            rim_tint.a,
        ]
        .into_iter()
        .all(f32::is_finite)
        {
            return Err(GlassSurfaceOpticsError::NonFiniteInput);
        }

        if !analytic_unit_color(reflection_tint) || !analytic_unit_color(rim_tint) {
            return Err(GlassSurfaceOpticsError::InvalidColor);
        }

        // Bound coefficients, then require an actual bevel for a positive rim response.
        if !(p.bevel_width == 0.0 || (0.25..=32.0).contains(&p.bevel_width))
            || !(0.0..=0.98).contains(&p.bevel_slope)
            || (p.bevel_width == 0.0 && p.bevel_slope != 0.0)
            || !(0.04..=1.0).contains(&p.roughness)
            || ![p.normal_reflectance, p.reflection_strength, p.rim_strength]
                .into_iter()
                .all(|v| (0.0..=1.0).contains(&v))
            || !(1.0..=8.0).contains(&p.rim_falloff)
            || (p.rim_strength > 0.0 && (p.bevel_width == 0.0 || p.bevel_slope == 0.0))
        {
            return Err(GlassSurfaceOpticsError::InvalidParameters);
        }

        Ok(Self {
            parameters,
            lights,
            reflection_tint,
            rim_tint,
            thin_film: None,
            bloom: None,
        })
    }

    /// Selects an optional checked thin film, removing zero-strength selections.
    /// The current implementation always returns `Ok`; it does not perform render admission.
    pub fn try_with_thin_film(mut self, thin_film: Option<ThinFilmParams>) -> Result<Self, GlassSurfaceOpticsError> {
        self.thin_film = thin_film.filter(|film| film.strength() > 0.0);
        Ok(self)
    }

    /// Returns the checked coating parameter record.
    pub const fn parameters(&self) -> GlassSurfaceOpticsParameters {
        self.parameters
    }

    /// Returns the two checked lights in their supplied order.
    pub const fn lights(&self) -> [AnalyticSurfaceLight; 2] {
        self.lights
    }

    /// Returns the straight linear reflection tint.
    pub const fn reflection_tint(&self) -> Color {
        self.reflection_tint
    }

    /// Returns the straight linear rim tint.
    pub const fn rim_tint(&self) -> Color {
        self.rim_tint
    }

    /// Returns the selected nonzero-strength thin film, if any.
    pub const fn thin_film(&self) -> Option<ThinFilmParams> {
        self.thin_film
    }

    /// Selects optional bloom, removing any selection with zero gain, sigma or mix.
    /// This replaces only the stored selection and performs no render-graph work.
    pub fn with_bloom(mut self, bloom: Option<SurfaceBloom>) -> Self {
        self.bloom = bloom.filter(SurfaceBloom::is_effective);
        self
    }

    /// Returns the effective bloom selection, if any.
    pub const fn bloom(&self) -> Option<SurfaceBloom> {
        self.bloom
    }

    pub(crate) fn is_effective(&self) -> bool {
        let p = self.parameters;
        self.lights.iter().any(|light| {
            let c = light.color();
            let radiance = light.strength() > 0.0 && c.r.max(c.g).max(c.b) > 0.0;
            let reflection = p.reflection_strength > 0.0 && self.reflection_tint.a > 0.0 && (p.normal_reflectance > 0.0 || p.bevel_slope > 0.0);
            let d = light.direction();
            let rim = p.rim_strength > 0.0 && self.rim_tint.a > 0.0 && (d[0] != 0.0 || d[1] != 0.0);
            radiance && (reflection || rim)
        })
    }
}

/// Raw face, edge and halo inputs checked by [`SurfaceEmission::try_new`].
/// All strengths share one separately supplied source color; geometry and clipping stay
/// with the material's eventual paint owner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceEmissionParameters {
    /// Face contribution strength in `0..=1`.
    pub face_strength: f32,

    /// Edge contribution strength in `0..=1`.
    pub edge_strength: f32,

    /// Halo contribution strength in `0..=1`.
    pub halo_strength: f32,

    /// Edge width in `0.25..=32` logical pixels.
    pub edge_width: f32,

    /// Halo radius in `0..=96` logical pixels; must be positive for positive halo strength.
    pub halo_radius: f32,

    /// Falloff exponent in `1..=8`.
    pub falloff: f32,

    /// Directional response strength in `0..=1`.
    pub directionality: f32,

    /// Finite unit direction, checked with squared-length tolerance `0.0001` then normalized.
    pub direction: crate::core::math::Point,
}

/// Validation failure for a checked local emission value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceEmissionError {
    /// A color or emission parameter is nonfinite.
    NonFiniteInput,

    /// A strength, width, radius, falloff or direction constraint is invalid.
    InvalidParameters,

    /// A straight linear RGBA channel is outside `0..=1`.
    InvalidColor,
}
impl fmt::Display for SurfaceEmissionError {
    /// Writes the surface-emission refusal category.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HAL388 surface emission refused: {self:?}")
    }
}
impl std::error::Error for SurfaceEmissionError {}

/// Checked static local emission sharing one straight linear source color.
/// The value does not determine inherited clips or allocate a lighting/animation system.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceEmission {
    color:      Color,
    parameters: SurfaceEmissionParameters,
}
impl SurfaceEmission {
    /// Checks source color and emission parameters, then normalizes the direction.
    ///
    /// Requires finite inputs, color channels and all strengths in `0..=1`, edge width
    /// `0.25..=32`, halo radius `0..=96`, falloff `1..=8`, and unit direction within squared
    /// length tolerance `0.0001`. Positive halo strength requires positive radius. Returns
    /// [`SurfaceEmissionError`] otherwise; ineffective zero-color/strength values are accepted.
    pub fn try_new(color: Color, mut parameters: SurfaceEmissionParameters) -> Result<Self, SurfaceEmissionError> {
        let p = parameters;

        // Reject nonfinite components before the independent unit-color check.
        // Parameter bounds then cover the halo/radius and unit-direction constraints.
        if ![
            color.r,
            color.g,
            color.b,
            color.a,
            p.face_strength,
            p.edge_strength,
            p.halo_strength,
            p.edge_width,
            p.halo_radius,
            p.falloff,
            p.directionality,
            p.direction.x,
            p.direction.y,
        ]
        .into_iter()
        .all(f32::is_finite)
        {
            return Err(SurfaceEmissionError::NonFiniteInput);
        }

        if !analytic_unit_color(color) {
            return Err(SurfaceEmissionError::InvalidColor);
        }

        let length2 = p.direction.x * p.direction.x + p.direction.y * p.direction.y;

        // Check independent scalar bounds together with the material's geometry constraints.
        // A positive halo needs positive radius; the direction must meet the unit-length tolerance.
        if ![p.face_strength, p.edge_strength, p.halo_strength, p.directionality]
            .into_iter()
            .all(|v| (0.0..=1.0).contains(&v))
            || !(0.25..=32.0).contains(&p.edge_width)
            || !(0.0..=96.0).contains(&p.halo_radius)
            || (p.halo_strength > 0.0 && p.halo_radius == 0.0)
            || !(1.0..=8.0).contains(&p.falloff)
            || !length2.is_finite()
            || (length2 - 1.0).abs() > 0.0001
        {
            return Err(SurfaceEmissionError::InvalidParameters);
        }

        let length = length2.sqrt();
        parameters.direction.x /= length;
        parameters.direction.y /= length;

        Ok(Self { color, parameters })
    }

    /// Returns the straight linear emission color.
    pub const fn color(&self) -> Color {
        self.color
    }

    /// Returns the checked parameters, including the normalized direction.
    pub const fn parameters(&self) -> SurfaceEmissionParameters {
        self.parameters
    }
    pub(crate) fn is_effective(&self) -> bool {
        let p = self.parameters;
        self.color.a > 0.0
            && self.color.r.max(self.color.g).max(self.color.b) > 0.0
            && (p.face_strength > 0.0 || p.edge_strength > 0.0 || p.halo_strength > 0.0)
    }
    pub(crate) fn halo_extent(&self) -> f32 {
        if self.parameters.halo_strength > 0.0 { self.parameters.halo_radius } else { 0.0 }
    }
}

/// Checked immutable direct smoked-glass material and optional local coatings.
/// This material stores no backdrop, target, inherited clip or scheduling state; local
/// geometry and subsequent scene/render admission are separate.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceAnalytic {
    base:             SurfaceGradient,
    lights:           [AnalyticSurfaceLight; 2],
    parameters:       SmokedGlassParameters,
    rim:              Option<SurfaceRimLight>,
    micrograin:       Option<SurfaceMicrograin>,
    glass_optics:     Option<GlassSurfaceOptics>,
    surface_emission: Option<SurfaceEmission>,
}
impl SurfaceAnalytic {
    /// Checks an opaque three-stop linear base and smoked-glass parameters.
    ///
    /// The base must have offsets exactly `0`, `0.30` and `1`, opaque unit-range colors and
    /// axis squared length greater than `0.0001`. Parameters must be finite and meet the
    /// ranges documented on [`SmokedGlassParameters`]. A visible legacy rim also requires
    /// positive bevel width and slope. Returns [`AnalyticSurfaceError`] on rejection.
    /// Micrograin, glass optics and surface emission start absent; no scene is emitted.
    pub fn try_smoked_glass(
        base: SurfaceGradient,
        lights: [AnalyticSurfaceLight; 2],
        parameters: SmokedGlassParameters,
        rim: Option<SurfaceRimLight>,
    ) -> Result<Self, AnalyticSurfaceError> {
        let d = base.definition();

        // This direct material requires an opaque, ordered three-stop linear base.
        // Validate that structure and its axis before admitting the scalar parameters.
        if d.kind != GradientKind::Linear
            || d.stops.len() != 3
            || d.stops
                .iter()
                .zip([0.0, 0.30_f32, 1.0])
                .any(|(s, t)| s.offset != t || s.color.a != 1.0 || !analytic_unit_color(s.color))
            || (d.p1.0 - d.p0.0).powi(2) + (d.p1.1 - d.p0.1).powi(2) <= 0.0001
        {
            return Err(AnalyticSurfaceError::InvalidBaseGradient);
        }

        let p = parameters;

        // Validate finite coefficients and their independent ranges first.
        // Zero bevel width requires zero slope; a visible rim requires an actual bevel.
        if ![
            p.opacity,
            p.bevel_width,
            p.bevel_slope,
            p.roughness,
            p.ambient_strength,
            p.diffuse_strength,
            p.specular_strength,
            p.max_interior_uplift,
        ]
        .into_iter()
        .all(f32::is_finite)
        {
            return Err(AnalyticSurfaceError::NonFiniteInput);
        }

        if !(0.0..=1.0).contains(&p.opacity)
            || !(p.bevel_width == 0.0 || (0.5..=4.0).contains(&p.bevel_width))
            || !(0.0..=0.9).contains(&p.bevel_slope)
            || !(0.04..=1.0).contains(&p.roughness)
            || ![p.ambient_strength, p.diffuse_strength, p.specular_strength]
                .into_iter()
                .all(|v| (0.0..=1.0).contains(&v))
            || !(0.0..=0.25).contains(&p.max_interior_uplift)
            || (p.bevel_width == 0.0 && p.bevel_slope != 0.0)
        {
            return Err(AnalyticSurfaceError::InvalidParameters);
        }

        if rim.is_some_and(|r| r.strength > 0.0 && r.color.a > 0.0) && (p.bevel_width == 0.0 || p.bevel_slope == 0.0) {
            return Err(AnalyticSurfaceError::InvalidRim);
        }

        Ok(Self {
            base,
            lights,
            parameters,
            rim,
            micrograin: None,
            glass_optics: None,
            surface_emission: None,
        })
    }

    /// Borrows the checked opaque base gradient.
    pub fn base(&self) -> &SurfaceGradient {
        &self.base
    }

    /// Returns the two supplied checked lights.
    pub const fn lights(&self) -> [AnalyticSurfaceLight; 2] {
        self.lights
    }

    /// Returns the checked smoked-glass parameters.
    pub const fn parameters(&self) -> SmokedGlassParameters {
        self.parameters
    }

    /// Returns the optional legacy rim selection.
    pub const fn rim(&self) -> Option<SurfaceRimLight> {
        self.rim
    }

    /// Replaces micrograin, treating zero amplitude as absence for retained material identity.
    pub fn with_micrograin(mut self, grain: Option<SurfaceMicrograin>) -> Self {
        self.micrograin = grain.filter(|grain| grain.amplitude_srgb() > 0.0);
        self
    }

    /// Returns the selected positive-amplitude micrograin, if any.
    pub const fn micrograin(&self) -> Option<SurfaceMicrograin> {
        self.micrograin
    }

    /// Replaces the optional checked optical coating without filtering its contents.
    pub fn with_glass_optics(mut self, optics: Option<GlassSurfaceOptics>) -> Self {
        self.glass_optics = optics;
        self
    }

    /// Borrows the stored optical coating, if any.
    pub const fn glass_optics(&self) -> Option<&GlassSurfaceOptics> {
        self.glass_optics.as_ref()
    }

    /// Replaces local emission, removing values with zero alpha, no RGB energy or no
    /// positive face/edge/halo strength. It does not emit paint or request a frame.
    pub fn with_surface_emission(mut self, emission: Option<SurfaceEmission>) -> Self {
        self.surface_emission = emission.filter(SurfaceEmission::is_effective);
        self
    }

    /// Borrows the effective local emission selection, if any.
    pub const fn surface_emission(&self) -> Option<&SurfaceEmission> {
        self.surface_emission.as_ref()
    }
    pub(crate) fn halo_extent(&self) -> f32 {
        self.surface_emission.as_ref().map_or(0.0, SurfaceEmission::halo_extent)
    }

    pub(crate) fn validate_geometry(&self, rect: RectF, corners: RoundedCorners) -> Result<bool, AnalyticSurfaceError> {
        // Bloom refusal precedes the ordinary empty/transparent-body no-op.
        let has_bloom = self.glass_optics.as_ref().and_then(GlassSurfaceOptics::bloom).is_some();
        if has_bloom && self.parameters.opacity == 0.0 {
            return Err(AnalyticSurfaceError::UnsupportedBloomOpacity);
        }

        let values = [
            rect.x,
            rect.y,
            rect.width,
            rect.height,
            rect.x + rect.width,
            rect.y + rect.height,
            corners.tl,
            corners.tr,
            corners.bl,
            corners.br,
        ];
        if !values.into_iter().all(f32::is_finite) {
            return Err(AnalyticSurfaceError::NonFiniteInput);
        }

        if values[..6].iter().any(|v| v.abs() > 1048576.0) || [corners.tl, corners.tr, corners.bl, corners.br].into_iter().any(|v| v < 0.0) {
            return Err(AnalyticSurfaceError::InvalidGeometry);
        }

        if rect.width <= 0.0 || rect.height <= 0.0 || (self.parameters.opacity == 0.0 && self.surface_emission.is_none()) {
            return if has_bloom { Err(AnalyticSurfaceError::InvalidGeometry) } else { Ok(false) };
        }

        let half = rect.width.min(rect.height) * 0.5;
        if rect.width < 1.0
            || rect.height < 1.0
            || self.parameters.bevel_width > half
            || self.glass_optics.as_ref().is_some_and(|v| v.parameters.bevel_width > half)
            || self.surface_emission.as_ref().is_some_and(|v| v.parameters.edge_width > half)
            || [corners.tl, corners.tr, corners.bl, corners.br].into_iter().any(|v| v > half)
        {
            return Err(AnalyticSurfaceError::InvalidGeometry);
        }

        // Expanded emission coverage must fit the same finite coordinate domain.
        let halo = self.halo_extent();
        if [rect.x - halo, rect.y - halo, rect.x + rect.width + halo, rect.y + rect.height + halo]
            .into_iter()
            .any(|v| !v.is_finite() || v.abs() > 1_048_576.0)
        {
            return Err(AnalyticSurfaceError::InvalidGeometry);
        }

        Ok(true)
    }
}

/// Raw rectangular image fill with an explicit source identity.
/// The generic source preserves its author/resource-owner boundary. A registration number
/// alone does not establish a live renderer resource; constructing this record performs no lookup.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceImage<Source = u64> {
    /// Caller/resource-owned image source; `u64` is the legacy registration identifier.
    pub source: Source,

    /// Selected source UV rectangle; this raw record performs no bounds validation.
    pub uv_rect: RectF,

    /// Straight linear tint; the existing Image path owns premultiplication.
    pub tint: Color,
}

/// Raw normalized source splits relative to a nine-patch's selected UV rectangle.
/// Values are validated by [`SurfaceNinePatch::new`], not by these record constructors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NinePatchSourceInsets {
    /// Fraction of the selected UV height reserved for the top border.
    pub top: f32,

    /// Fraction of the selected UV width reserved for the right border.
    pub right: f32,

    /// Fraction of the selected UV height reserved for the bottom border.
    pub bottom: f32,

    /// Fraction of the selected UV width reserved for the left border.
    pub left: f32,
}

impl NinePatchSourceInsets {
    /// Stores top, right, bottom and left source fractions unchanged, without validation.
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self { top, right, bottom, left }
    }

    /// Stores the same unchecked source fraction on every side.
    pub const fn all(value: f32) -> Self {
        Self::new(value, value, value, value)
    }
}

/// Raw logical destination border extents for stretch nine-patch painting.
/// These values supply no layout padding or intrinsic size. Validation belongs to
/// [`SurfaceNinePatch::new`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NinePatchDestinationInsets {
    /// Top destination border extent in logical pixels.
    pub top: f32,

    /// Right destination border extent in logical pixels.
    pub right: f32,

    /// Bottom destination border extent in logical pixels.
    pub bottom: f32,

    /// Left destination border extent in logical pixels.
    pub left: f32,
}

impl NinePatchDestinationInsets {
    /// Stores top, right, bottom and left extents unchanged, without validation.
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self { top, right, bottom, left }
    }

    /// Stores the same unchecked logical extent on every side.
    pub const fn all(value: f32) -> Self {
        Self::new(value, value, value, value)
    }
}

/// Validation failure for a checked stretch nine-patch material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidSurfaceNinePatch {
    /// The selected UV rectangle is nonfinite, empty or outside the unit source domain.
    UvRect,

    /// A source split is nonfinite/negative, or opposite fractions sum to at least one.
    SourceSplits,

    /// A destination border extent is nonfinite or negative.
    DestinationInsets,

    /// A straight linear tint channel is nonfinite or outside `0..=1`.
    Tint,
}

/// Immutable checked stretch nine-patch using the existing Image material.
/// Source admission and lifetime remain with the Image owner; construction performs no
/// resource lookup. Oversized destination borders are proportionally reduced at emission.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceNinePatch<Source = u64> {
    source:             Source,
    uv_rect:            RectF,
    source_splits:      NinePatchSourceInsets,
    destination_insets: NinePatchDestinationInsets,
    tint:               Color,
}

impl<Source> SurfaceNinePatch<Source> {
    /// Checks UV bounds, source splits, destination extents and straight linear tint.
    ///
    /// The UV rectangle must have positive finite extent entirely within `0..=1`. Each
    /// source split must be finite and nonnegative, with each opposite pair summing to less
    /// than one. Destination extents must be finite and nonnegative; tint channels finite
    /// and in `0..=1`. Returns [`InvalidSurfaceNinePatch`] on failure. The source is stored
    /// unchanged and is neither loaded nor admitted by this constructor.
    pub fn new(
        source: Source,
        uv_rect: RectF,
        source_splits: NinePatchSourceInsets,
        destination_insets: NinePatchDestinationInsets,
        tint: Color,
    ) -> Result<Self, InvalidSurfaceNinePatch> {
        let unit = |value: f32| value.is_finite() && (0.0..=1.0).contains(&value);
        let nonnegative = |value: f32| value.is_finite() && value >= 0.0;

        // Validate the positive, contained UV domain before the relative source-border constraints.
        // Destination extents need finite nonnegative values; tint has an independent unit range.
        if !unit(uv_rect.x)
            || !unit(uv_rect.y)
            || !uv_rect.width.is_finite()
            || !uv_rect.height.is_finite()
            || uv_rect.width <= 0.0
            || uv_rect.height <= 0.0
            || f64::from(uv_rect.width) > 1.0 - f64::from(uv_rect.x)
            || f64::from(uv_rect.height) > 1.0 - f64::from(uv_rect.y)
        {
            return Err(InvalidSurfaceNinePatch::UvRect);
        }

        // Opposite source borders must leave a positive source center.
        // A destination too small for its borders may collapse its destination center at emission.
        if ![source_splits.top, source_splits.right, source_splits.bottom, source_splits.left]
            .into_iter()
            .all(nonnegative)
            || f64::from(source_splits.left) + f64::from(source_splits.right) >= 1.0
            || f64::from(source_splits.top) + f64::from(source_splits.bottom) >= 1.0
        {
            return Err(InvalidSurfaceNinePatch::SourceSplits);
        }

        if ![
            destination_insets.top,
            destination_insets.right,
            destination_insets.bottom,
            destination_insets.left,
        ]
        .into_iter()
        .all(nonnegative)
        {
            return Err(InvalidSurfaceNinePatch::DestinationInsets);
        }

        if ![tint.r, tint.g, tint.b, tint.a].into_iter().all(unit) {
            return Err(InvalidSurfaceNinePatch::Tint);
        }

        Ok(Self {
            source,
            uv_rect,
            source_splits,
            destination_insets,
            tint,
        })
    }

    /// Borrows the stored image source identity.
    pub const fn source(&self) -> &Source {
        &self.source
    }

    /// Returns the selected source UV rectangle.
    pub const fn uv_rect(&self) -> RectF {
        self.uv_rect
    }

    /// Returns the validated normalized source splits.
    pub const fn source_splits(&self) -> NinePatchSourceInsets {
        self.source_splits
    }

    /// Returns the validated destination border extents in logical pixels.
    pub const fn destination_insets(&self) -> NinePatchDestinationInsets {
        self.destination_insets
    }

    /// Returns the straight linear tint.
    pub const fn tint(&self) -> Color {
        self.tint
    }

    pub(crate) fn with_source<Other>(&self, source: Other) -> SurfaceNinePatch<Other> {
        SurfaceNinePatch {
            source,
            uv_rect: self.uv_rect,
            source_splits: self.source_splits,
            destination_insets: self.destination_insets,
            tint: self.tint,
        }
    }

    fn for_each_cell(&self, rect: RectF, mut emit: impl FnMut(RectF, RectF)) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }

        // Source splits stay normalized; destination borders shrink together when necessary.
        let x = nine_patch_destination_axis(rect.x, rect.width, self.destination_insets.left, self.destination_insets.right);
        let y = nine_patch_destination_axis(rect.y, rect.height, self.destination_insets.top, self.destination_insets.bottom);
        let u = nine_patch_source_axis(self.uv_rect.x, self.uv_rect.width, self.source_splits.left, self.source_splits.right);
        let v = nine_patch_source_axis(self.uv_rect.y, self.uv_rect.height, self.source_splits.top, self.source_splits.bottom);

        for row in 0..3 {
            for column in 0..3 {
                let destination = RectF::new(x[column], y[row], x[column + 1] - x[column], y[row + 1] - y[row]);
                let source = RectF::new(u[column], v[row], u[column + 1] - u[column], v[row + 1] - v[row]);

                if destination.width > 0.0 && destination.height > 0.0 && source.width > 0.0 && source.height > 0.0 {
                    emit(destination, source);
                }
            }
        }
    }
}

fn nine_patch_destination_axis(origin: f32, length: f32, leading: f32, trailing: f32) -> [f32; 4] {
    // Wide intermediates keep finite border sums/products from overflowing.
    let p = f64::from(origin);
    let length = f64::from(length);
    let leading = f64::from(leading);
    let trailing = f64::from(trailing);
    let sum = leading + trailing;
    let end = (p + length) as f32;

    if length <= sum {
        let border = if length == sum { leading } else { length * (leading / sum) };
        let shared = (p + border) as f32;
        [origin, shared, shared, end]
    } else {
        [origin, (p + leading) as f32, (p + length - trailing) as f32, end]
    }
}

fn nine_patch_source_axis(origin: f32, length: f32, leading: f32, trailing: f32) -> [f32; 4] {
    let p = f64::from(origin);
    let length = f64::from(length);
    [
        origin,
        (p + length * f64::from(leading)) as f32,
        (p + length * (1.0 - f64::from(trailing))) as f32,
        (p + length) as f32,
    ]
}

/// Rectangular fill choice independent of destination geometry, theme and resource loading.
/// Only the selected variant stores material data; the sink chooses its supported emission path.
#[derive(Debug, Clone, PartialEq)]
pub enum SurfaceFill<Source = u64> {
    /// A solid color passed directly to the sink.
    Solid(Color),

    /// A checked shared linear or radial gradient.
    Gradient(SurfaceGradient),

    /// A raw image source, UV selection and tint.
    Image(SurfaceImage<Source>),

    /// A checked stretch nine-patch emitted through the ordinary Image path.
    NinePatch(SurfaceNinePatch<Source>),
}

// LOCAL AMBIENT GLOW (HAL-388)

/// Checked static elliptical glow lobe with an owner-local UV center and logical radii.
/// It describes local paint, not a scene light, layout contribution or temporal effect.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LocalGlowLobe {
    center_uv:        Point,
    radii:            Point,
    rotation_cos_sin: Point,
    color:            Color,
    intensity:        f32,
}

/// Validation or sink refusal for local ambient glow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalAmbientGlowError {
    /// More than two lobes were supplied.
    TooManyLobes,

    /// A lobe input is nonfinite.
    NonFiniteInput,

    /// A normalized center coordinate is outside `0..=1`.
    CenterOutOfRange,

    /// A logical radius is outside `0.5..=48`.
    RadiusOutOfRange,

    /// The rotation squared length is outside `0.9999..=1.0001`.
    NonUnitRotation,

    /// A straight linear RGBA channel is outside `0..=1`.
    ColorOutOfRange,

    /// Intensity is outside `0..=1`.
    IntensityOutOfRange,

    /// The owner rectangle is outside the finite coordinate domain.
    InvalidRect,

    /// The paint sink does not implement local ambient glow.
    UnsupportedPaintSink,
}

impl fmt::Display for LocalAmbientGlowError {
    /// Writes the local ambient glow refusal category.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HAL-388 local ambient glow: {self:?}")
    }
}
impl std::error::Error for LocalAmbientGlowError {}

impl LocalGlowLobe {
    /// Creates a finite lobe with center coordinates in `0..=1`, logical radii `0.5..=48`,
    /// straight linear RGBA and intensity in `0..=1`, and rotation squared length in
    /// `0.9999..=1.0001`. Returns [`LocalAmbientGlowError`] otherwise. Rotation is stored
    /// as supplied; it is checked rather than normalized by this constructor.
    pub fn try_new(center_uv: Point, radii: Point, rotation_cos_sin: Point, color: Color, intensity: f32) -> Result<Self, LocalAmbientGlowError> {
        let values = [
            center_uv.x,
            center_uv.y,
            radii.x,
            radii.y,
            rotation_cos_sin.x,
            rotation_cos_sin.y,
            color.r,
            color.g,
            color.b,
            color.a,
            intensity,
        ];

        // Check finite authored components before independent center/radius and color/intensity bounds.
        // Rotation must meet its unit-length tolerance without normalization.
        if !values.into_iter().all(f32::is_finite) {
            return Err(LocalAmbientGlowError::NonFiniteInput);
        }

        if ![center_uv.x, center_uv.y].into_iter().all(|v| (0.0..=1.0).contains(&v)) {
            return Err(LocalAmbientGlowError::CenterOutOfRange);
        }

        if ![radii.x, radii.y].into_iter().all(|v| (0.5..=48.0).contains(&v)) {
            return Err(LocalAmbientGlowError::RadiusOutOfRange);
        }

        // Check the supplied rotation without normalizing it.
        let norm = rotation_cos_sin.x * rotation_cos_sin.x + rotation_cos_sin.y * rotation_cos_sin.y;

        if !(0.9999..=1.0001).contains(&norm) {
            return Err(LocalAmbientGlowError::NonUnitRotation);
        }

        // Color channels and intensity have independent unit ranges.
        if ![color.r, color.g, color.b, color.a].into_iter().all(|v| (0.0..=1.0).contains(&v)) {
            return Err(LocalAmbientGlowError::ColorOutOfRange);
        }

        if !(0.0..=1.0).contains(&intensity) {
            return Err(LocalAmbientGlowError::IntensityOutOfRange);
        }

        Ok(Self {
            center_uv,
            radii,
            rotation_cos_sin,
            color,
            intensity,
        })
    }

    /// Returns the owner-local normalized lobe center.
    pub const fn center_uv(self) -> Point {
        self.center_uv
    }

    /// Returns the lobe's logical radii.
    pub const fn radii(self) -> Point {
        self.radii
    }

    /// Returns the checked rotation as supplied cosine and sine.
    pub const fn rotation_cos_sin(self) -> Point {
        self.rotation_cos_sin
    }

    /// Returns the straight linear lobe color.
    pub const fn color(self) -> Color {
        self.color
    }

    /// Returns the lobe intensity.
    pub const fn intensity(self) -> f32 {
        self.intensity
    }
    pub(crate) fn visible(self) -> bool {
        self.color.a > 0.0 && self.intensity > 0.0
    }
}

/// Zero, one or two inline-owned static glow lobes, independent of widget skin.
/// The supplied order and even invisible lobes are retained; visibility and paint coverage
/// are evaluated separately without creating layout or input authority.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LocalAmbientGlowAppearance {
    lobes: [LocalGlowLobe; 2],
    count: u8,
}

impl LocalAmbientGlowAppearance {
    /// Copies and rechecks at most two supplied lobes without heap allocation.
    /// Returns [`LocalAmbientGlowError::TooManyLobes`] on capacity overflow or propagates
    /// a lobe validation error. An empty slice creates an invisible appearance.
    pub fn try_new(lobes: &[LocalGlowLobe]) -> Result<Self, LocalAmbientGlowError> {
        if lobes.len() > 2 {
            return Err(LocalAmbientGlowError::TooManyLobes);
        }

        let empty = LocalGlowLobe {
            center_uv:        Point::new(0.0, 0.0),
            radii:            Point::new(1.0, 1.0),
            rotation_cos_sin: Point::new(1.0, 0.0),
            color:            Color::TRANSPARENT,
            intensity:        0.0,
        };
        let mut result = Self {
            lobes: [empty; 2],
            count: lobes.len() as u8,
        };

        for (index, lobe) in lobes.iter().copied().enumerate() {
            result.lobes[index] = LocalGlowLobe::try_new(lobe.center_uv, lobe.radii, lobe.rotation_cos_sin, lobe.color, lobe.intensity)?;
        }

        Ok(result)
    }

    /// Borrows stored lobes in supplied order, including invisible ones.
    pub fn lobes(&self) -> &[LocalGlowLobe] {
        &self.lobes[..usize::from(self.count)]
    }

    /// Returns whether any stored lobe has both positive color alpha and positive intensity.
    /// This does not test final clipping, visibility on a target or resource admission.
    pub fn is_visible(self) -> bool {
        self.lobes().iter().any(|l| l.visible())
    }

    /// Validates the owner rect and derives only paint coverage, never layout.
    pub(crate) fn bounds(self, rect: RectF) -> Result<Option<RectF>, LocalAmbientGlowError> {
        let coordinates = [rect.x, rect.y, rect.x + rect.width, rect.y + rect.height];
        if !coordinates.into_iter().all(|v| v.is_finite() && v.abs() <= 1_048_576.0) {
            return Err(LocalAmbientGlowError::InvalidRect);
        }

        if rect.width <= 0.0 || rect.height <= 0.0 {
            return Ok(None);
        }

        let mut bounds: Option<RectF> = None;
        for lobe in self.lobes().iter().copied().filter(|l| l.visible()) {
            let center = Point::new(rect.x + rect.width * lobe.center_uv.x, rect.y + rect.height * lobe.center_uv.y);
            let c = lobe.rotation_cos_sin.x;
            let s = lobe.rotation_cos_sin.y;
            let hx = ((lobe.radii.x * c).powi(2) + (lobe.radii.y * s).powi(2)).sqrt();
            let hy = ((lobe.radii.x * s).powi(2) + (lobe.radii.y * c).powi(2)).sqrt();
            let next = RectF::new(center.x - hx, center.y - hy, 2.0 * hx, 2.0 * hy);
            bounds = Some(match bounds {
                None => next,
                Some(old) => {
                    let x = old.x.min(next.x);
                    let y = old.y.min(next.y);
                    RectF::new(x, y, (old.x + old.width).max(next.x + next.width) - x, (old.y + old.height).max(next.y + next.height) - y)
                }
            });
        }

        Ok(bounds)
    }
}

#[cfg(test)]
pub(crate) fn local_ambient_glow_reference(appearance: LocalAmbientGlowAppearance, rect: RectF, p: Point) -> [f32; 4] {
    let mut sum = 0.0;
    let mut remaining = 1.0;
    let mut rgb = [0.0; 3];
    for lobe in appearance.lobes().iter().copied().filter(|l| l.visible()) {
        let dx = p.x - (rect.x + rect.width * lobe.center_uv.x);
        let dy = p.y - (rect.y + rect.height * lobe.center_uv.y);
        let x = (dx * lobe.rotation_cos_sin.x + dy * lobe.rotation_cos_sin.y) / lobe.radii.x;
        let y = (-dx * lobe.rotation_cos_sin.y + dy * lobe.rotation_cos_sin.x) / lobe.radii.y;
        let u = (1.0 - (x * x + y * y).sqrt()).clamp(0.0, 1.0);
        let w = lobe.color.a * lobe.intensity * u * u * (3.0 - 2.0 * u);
        sum += w;
        remaining *= 1.0 - w;
        for (channel, value) in rgb.iter_mut().zip([lobe.color.r, lobe.color.g, lobe.color.b]) {
            *channel += w * value;
        }
    }
    if sum == 0.0 {
        return [0.0; 4];
    }
    let a = 1.0 - remaining;
    [rgb[0] / sum * a, rgb[1] / sum * a, rgb[2] / sum * a, a]
}

#[cfg(test)]
mod local_ambient_glow_tests {
    use super::*;
    fn lobe() -> LocalGlowLobe {
        LocalGlowLobe::try_new(Point::new(0.5, 0.5), Point::new(10.0, 10.0), Point::new(1.0, 0.0), Color::WHITE, 0.5).unwrap()
    }
    #[test]
    fn local_ambient_glow_checked_values_and_zero() {
        let a = lobe();
        assert_eq!(LocalAmbientGlowAppearance::try_new(&[a; 3]), Err(LocalAmbientGlowError::TooManyLobes));
        for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(LocalGlowLobe::try_new(Point::new(invalid, 0.0), a.radii, a.rotation_cos_sin, a.color, 0.5), Err(LocalAmbientGlowError::NonFiniteInput));
        }
        for value in [-0.01, 1.01] {
            assert_eq!(LocalGlowLobe::try_new(Point::new(value, 0.0), a.radii, a.rotation_cos_sin, a.color, 0.5), Err(LocalAmbientGlowError::CenterOutOfRange));
            assert_eq!(LocalGlowLobe::try_new(a.center_uv, a.radii, a.rotation_cos_sin, a.color, value), Err(LocalAmbientGlowError::IntensityOutOfRange));
            assert_eq!(
                LocalGlowLobe::try_new(a.center_uv, a.radii, a.rotation_cos_sin, Color::from_linear(value, 0.0, 0.0, 1.0), 0.5),
                Err(LocalAmbientGlowError::ColorOutOfRange)
            );
        }
        for radius in [0.0, 0.49, 48.01] {
            assert_eq!(
                LocalGlowLobe::try_new(a.center_uv, Point::new(radius, 1.0), a.rotation_cos_sin, a.color, 0.5),
                Err(LocalAmbientGlowError::RadiusOutOfRange)
            );
        }
        assert_eq!(LocalGlowLobe::try_new(a.center_uv, a.radii, Point::new(0.0, 0.0), a.color, 0.5), Err(LocalAmbientGlowError::NonUnitRotation));
        let empty = LocalAmbientGlowAppearance::try_new(&[]).unwrap();
        assert!(!empty.is_visible());
        assert_eq!(empty.bounds(RectF::new(0.0, 0.0, 10.0, 10.0)), Ok(None));
        assert_eq!(empty.bounds(RectF::new(f32::NAN, 0.0, 1.0, 1.0)), Err(LocalAmbientGlowError::InvalidRect));
        assert_eq!(LocalAmbientGlowAppearance::try_new(&[a]).unwrap().bounds(RectF::new(0.0, 0.0, 0.0, 2.0)), Ok(None));
    }
    #[test]
    fn local_ambient_glow_reference_compact_commutative_premultiplied() {
        let a = lobe();
        let rect = RectF::new(0.0, 0.0, 20.0, 20.0);
        let one = LocalAmbientGlowAppearance::try_new(&[a]).unwrap();
        assert_eq!(local_ambient_glow_reference(one, rect, Point::new(10.0, 10.0)), [0.5; 4]);
        assert_eq!(local_ambient_glow_reference(one, rect, Point::new(20.0, 10.0)), [0.0; 4]);
        assert_eq!(local_ambient_glow_reference(one, rect, Point::new(30.0, 10.0)), [0.0; 4]);
        let b = LocalGlowLobe::try_new(a.center_uv, a.radii, a.rotation_cos_sin, Color::from_linear(0.0, 0.0, 1.0, 1.0), 0.75).unwrap();
        let ab = LocalAmbientGlowAppearance::try_new(&[a, b]).unwrap();
        let ba = LocalAmbientGlowAppearance::try_new(&[b, a]).unwrap();
        let center = local_ambient_glow_reference(ab, rect, Point::new(10.0, 10.0));
        assert_eq!(center[3], 0.875);
        for y in -5..26 {
            for x in -5..26 {
                let p = Point::new(x as f32, y as f32);
                let v = local_ambient_glow_reference(ab, rect, p);
                assert_eq!(v, local_ambient_glow_reference(ba, rect, p));
                assert!(v.into_iter().all(|c| c.is_finite() && (0.0..=1.0).contains(&c)));
                assert!(v[..3].iter().all(|c| *c <= v[3]));
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod analytic_surface_tests {
    use super::*;
    use crate::core::math::Point;

    pub(crate) fn coating_parameters() -> GlassSurfaceOpticsParameters {
        GlassSurfaceOpticsParameters {
            bevel_width:         8.0,
            bevel_slope:         0.9,
            roughness:           0.35,
            normal_reflectance:  0.1,
            reflection_strength: 0.55,
            rim_strength:        0.7,
            rim_falloff:         1.5,
        }
    }
    pub(crate) fn coating(direction_x: f32) -> GlassSurfaceOptics {
        GlassSurfaceOptics::try_new(coating_parameters(), fixture(1.0, 0.0, direction_x).lights(), Color::WHITE, Color::from_linear(0.8, 0.9, 1.0, 1.0))
            .unwrap()
    }
    pub(crate) fn emission_parameters() -> SurfaceEmissionParameters {
        SurfaceEmissionParameters {
            face_strength:  0.025,
            edge_strength:  0.2,
            halo_strength:  0.1,
            edge_width:     2.0,
            halo_radius:    18.0,
            falloff:        2.0,
            directionality: 0.6,
            direction:      Point::new(0.0, 1.0),
        }
    }
    pub(crate) fn emission() -> SurfaceEmission {
        SurfaceEmission::try_new(Color::from_srgb(0.82, 0.74, 0.56, 1.0), emission_parameters()).unwrap()
    }

    #[test]
    fn analytic_surface_thin_film_is_checked_and_zero_is_absent() {
        use GlassSurfaceOpticsError::{InvalidParameters, NonFiniteInput};

        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(ThinFilmParams::try_new(bad, 320.0, 1.4), Err(NonFiniteInput));
            assert_eq!(ThinFilmParams::try_new(0.0, bad, 1.4), Err(NonFiniteInput));
            assert_eq!(ThinFilmParams::try_new(0.0, 320.0, bad), Err(NonFiniteInput));
        }
        for [strength, nm, ior] in [
            [-0.01, 320.0, 1.4],
            [1.01, 320.0, 1.4],
            [0.0, 99.0, 1.4],
            [1.0, 901.0, 1.4],
            [0.0, 320.0, 1.19],
            [1.0, 320.0, 1.71],
        ] {
            assert_eq!(ThinFilmParams::try_new(strength, nm, ior), Err(InvalidParameters));
        }
        let bare = coating(0.6);
        for (strength, nm, ior) in [(0.0, 100.0, 1.2), (-0.0, 900.0, 1.7)] {
            let zero = ThinFilmParams::try_new(strength, nm, ior).unwrap();
            assert_eq!(bare.try_with_thin_film(Some(zero)).unwrap(), bare);
        }
        let film = ThinFilmParams::try_new(1.0, 900.0, 1.7).unwrap();
        let coated = bare.try_with_thin_film(Some(film)).unwrap();
        assert_eq!(coated.thin_film(), Some(film));
        assert_eq!(coated.try_with_thin_film(None).unwrap(), bare);
    }

    #[test]
    fn analytic_surface_s2_checked_coating_and_independent_emission() {
        let lights = fixture(1.0, 0.0, 0.6).lights();
        let make = |p| GlassSurfaceOptics::try_new(p, lights, Color::WHITE, Color::WHITE);
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for field in 0..7 {
                let mut p = coating_parameters();
                match field {
                    0 => p.bevel_width = value,
                    1 => p.bevel_slope = value,
                    2 => p.roughness = value,
                    3 => p.normal_reflectance = value,
                    4 => p.reflection_strength = value,
                    5 => p.rim_strength = value,
                    _ => p.rim_falloff = value,
                }
                assert_eq!(make(p), Err(GlassSurfaceOpticsError::NonFiniteInput));
            }
        }
        for (width, slope, roughness, rim, falloff) in [
            (-1.0, 0.9, 0.35, 0.7, 1.5),
            (0.1, 0.9, 0.35, 0.7, 1.5),
            (32.01, 0.9, 0.35, 0.7, 1.5),
            (0.0, 0.1, 0.35, 0.0, 1.5),
            (8.0, 0.0, 0.35, 0.7, 1.5),
            (8.0, 0.981, 0.35, 0.7, 1.5),
            (8.0, 0.9, 0.039, 0.7, 1.5),
            (8.0, 0.9, 1.01, 0.7, 1.5),
            (8.0, 0.9, 0.35, 1.01, 1.5),
            (8.0, 0.9, 0.35, 0.7, 8.01),
        ] {
            let mut p = coating_parameters();
            p.bevel_width = width;
            p.bevel_slope = slope;
            p.roughness = roughness;
            p.rim_strength = rim;
            p.rim_falloff = falloff;
            assert_eq!(make(p), Err(GlassSurfaceOpticsError::InvalidParameters));
        }
        assert_eq!(
            GlassSurfaceOptics::try_new(coating_parameters(), lights, Color::from_linear(-0.1, 0.0, 0.0, 1.0), Color::WHITE),
            Err(GlassSurfaceOpticsError::InvalidColor)
        );
        let original = fixture(0.0, 0.0, 0.6);
        let emitting = original.clone().with_glass_optics(Some(coating(0.6))).with_surface_emission(Some(emission()));
        let rect = RectF::new(30.0, 30.0, 80.0, 60.0);
        assert_eq!(original.validate_geometry(rect, RoundedCorners::uniform(4.0)), Ok(false));
        assert_eq!(emitting.validate_geometry(rect, RoundedCorners::uniform(4.0)), Ok(true));
        assert_eq!(emitting.base(), original.base());
        assert_eq!(emitting.parameters(), original.parameters());
        assert_eq!(emitting.lights(), original.lights());
        assert_eq!(emitting.rim(), original.rim());
        assert_eq!(emitting.halo_extent(), 18.0);
        assert_eq!(emitting.clone().with_surface_emission(None).with_glass_optics(None), original);
        assert_eq!(emitting.validate_geometry(RectF::new(0.0, 0.0, 10.0, 10.0), RoundedCorners::uniform(0.0)), Err(AnalyticSurfaceError::InvalidGeometry));
        assert_eq!(
            emitting.validate_geometry(RectF::new(1_048_560.0, 0.0, 16.0, 60.0), RoundedCorners::uniform(0.0)),
            Err(AnalyticSurfaceError::InvalidGeometry)
        );
        for color in [Color::TRANSPARENT, Color::BLACK] {
            let zero = SurfaceEmission::try_new(color, emission_parameters()).unwrap();
            assert_eq!(original.clone().with_surface_emission(Some(zero)), original);
        }
        let mut p = emission_parameters();
        p.face_strength = 0.0;
        p.edge_strength = 0.0;
        p.halo_strength = 0.0;
        assert_eq!(original.clone().with_surface_emission(Some(SurfaceEmission::try_new(Color::WHITE, p).unwrap())), original);
        for radius in [-0.1, 96.01, f32::NAN, f32::INFINITY] {
            let mut p = emission_parameters();
            p.halo_radius = radius;
            assert!(SurfaceEmission::try_new(Color::WHITE, p).is_err());
        }
        let mut p = emission_parameters();
        p.halo_radius = 0.0;
        assert_eq!(SurfaceEmission::try_new(Color::WHITE, p), Err(SurfaceEmissionError::InvalidParameters));
        p.halo_strength = 0.0;
        p.direction = Point::new(0.0, 0.0);
        assert_eq!(SurfaceEmission::try_new(Color::WHITE, p), Err(SurfaceEmissionError::InvalidParameters));
        p.direction = Point::new(0.0, 1.00001);
        let accepted = SurfaceEmission::try_new(Color::WHITE, p).unwrap();
        assert_eq!(accepted.parameters().direction, Point::new(0.0, 1.0));
        assert!(SurfaceMicrograin::try_new(1.5, 8.0 / 255.0, 387).is_ok());
    }
    #[test]
    fn analytic_surface_micrograin_checked_value_and_zero_identity() {
        use SurfaceMicrograinError::*;
        for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(SurfaceMicrograin::try_new(x, 0.0, 0), Err(NonFiniteInput));
            assert_eq!(SurfaceMicrograin::try_new(1.0, x, 0), Err(NonFiniteInput));
        }
        for x in [-0.0, 0.749, 3.001] {
            assert_eq!(SurfaceMicrograin::try_new(x, 0.0, 0), Err(ScaleOutOfRange));
        }
        for x in [-0.001, 8.0 / 255.0 + 0.00001] {
            assert_eq!(SurfaceMicrograin::try_new(1.0, x, 0), Err(AmplitudeOutOfRange));
        }
        let material = fixture(0.5, 0.2, 0.6);
        for scale in [0.75, 3.0] {
            for amplitude in [0.0, -0.0] {
                let zero = SurfaceMicrograin::try_new(scale, amplitude, u32::MAX).unwrap();
                assert_eq!(material.clone().with_micrograin(Some(zero)), material);
                assert_eq!(material.micrograin(), None);
            }
        }
        let grain = SurfaceMicrograin::try_new(0.75, 2.0 / 255.0, u32::MAX).unwrap();
        assert_eq!((grain.scale_px(), grain.amplitude_srgb(), grain.seed()), (0.75, 2.0 / 255.0, u32::MAX));
        let textured = material.clone().with_micrograin(Some(grain));
        assert_eq!(textured.micrograin(), Some(grain));
        assert_eq!(textured.parameters(), material.parameters());
        assert_eq!(textured.lights(), material.lights());
        assert_eq!(textured.rim(), material.rim());
        assert_eq!(textured.with_micrograin(None), material);
    }

    pub(crate) fn fixture(opacity: f32, rim: f32, direction_x: f32) -> SurfaceAnalytic {
        let base = SurfaceGradient::new(GradientDef {
            kind:  GradientKind::Linear,
            p0:    (0.0, 0.0),
            p1:    (0.0, 1.0),
            stops: vec![
                ColorStop {
                    offset: 0.0,
                    color:  Color::from_linear(0.025, 0.040, 0.065, 1.0),
                },
                ColorStop {
                    offset: 0.30,
                    color:  Color::from_linear(0.010, 0.020, 0.035, 1.0),
                },
                ColorStop {
                    offset: 1.0,
                    color:  Color::from_linear(0.004, 0.008, 0.014, 1.0),
                },
            ],
        })
        .unwrap();
        let light =
            |x, color| AnalyticSurfaceLight::try_new([x, 0.0, 0.8], color, 1.0, Point::new(0.5, 0.5), Point::new(0.8, 0.8), Point::new(1.0, 0.0)).unwrap();
        SurfaceAnalytic::try_smoked_glass(
            base,
            [
                light(direction_x, Color::from_linear(1.0, 0.65, 0.35, 1.0)),
                light(-direction_x, Color::from_linear(0.20, 0.50, 1.0, 1.0)),
            ],
            SmokedGlassParameters {
                opacity,
                bevel_width: 3.0,
                bevel_slope: 0.85,
                roughness: 0.25,
                ambient_strength: 0.05,
                diffuse_strength: 0.8,
                specular_strength: 1.0,
                max_interior_uplift: 0.25,
            },
            Some(SurfaceRimLight::try_new(Color::from_linear(0.75, 0.83, 1.0, 1.0), rim).unwrap()),
        )
        .unwrap()
    }
    #[test]
    fn smoked_glass_checked_values_and_geometry() {
        let m = fixture(1.0, 0.2, 0.6);
        let rect = RectF::new(2.0, 4.0, 100.0, 60.0);
        assert_eq!(m.validate_geometry(rect, RoundedCorners::uniform(12.0)), Ok(true));
        assert_eq!(fixture(0.0, 0.2, 0.6).validate_geometry(rect, RoundedCorners::uniform(12.0)), Ok(false));
        assert_eq!(m.validate_geometry(RectF::new(0.0, 0.0, 0.0, 60.0), RoundedCorners::uniform(0.0)), Ok(false));
        for r in [RectF::new(f32::NAN, 0.0, 100.0, 60.0), RectF::new(0.0, 0.0, f32::INFINITY, 60.0)] {
            assert_eq!(m.validate_geometry(r, RoundedCorners::uniform(0.0)), Err(AnalyticSurfaceError::NonFiniteInput));
        }
        for r in [RectF::new(0.0, 0.0, 0.5, 10.0), RectF::new(1048576.0, 0.0, 10.0, 10.0)] {
            assert_eq!(m.validate_geometry(r, RoundedCorners::uniform(0.0)), Err(AnalyticSurfaceError::InvalidGeometry));
        }
        assert_eq!(m.validate_geometry(rect, RoundedCorners::uniform(31.0)), Err(AnalyticSurfaceError::InvalidGeometry));
        for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut p = m.parameters();
            p.roughness = v;
            assert!(matches!(SurfaceAnalytic::try_smoked_glass(m.base().clone(), m.lights(), p, None), Err(AnalyticSurfaceError::NonFiniteInput)));
        }
        for (field, value) in [
            (0, -0.1),
            (0, 1.1),
            (1, 0.4),
            (1, 4.1),
            (2, 0.91),
            (3, 0.039),
            (3, 1.1),
            (4, 1.1),
            (5, -0.1),
            (6, 1.1),
            (7, 0.26),
        ] {
            let mut p = m.parameters();
            match field {
                0 => p.opacity = value,
                1 => p.bevel_width = value,
                2 => p.bevel_slope = value,
                3 => p.roughness = value,
                4 => p.ambient_strength = value,
                5 => p.diffuse_strength = value,
                6 => p.specular_strength = value,
                _ => p.max_interior_uplift = value,
            }
            assert!(matches!(SurfaceAnalytic::try_smoked_glass(m.base().clone(), m.lights(), p, None), Err(AnalyticSurfaceError::InvalidParameters)));
        }
        for mutate in 0..5 {
            let mut base = m.base().definition().clone();
            match mutate {
                0 => base.kind = GradientKind::Radial,
                1 => base.stops[1].offset = 0.31,
                2 => base.stops[1].color.a = 0.5,
                3 => base.p1 = base.p0,
                _ => {
                    base.stops.pop();
                }
            }
            assert!(matches!(
                SurfaceAnalytic::try_smoked_glass(SurfaceGradient::new(base).unwrap(), m.lights(), m.parameters(), None),
                Err(AnalyticSurfaceError::InvalidBaseGradient)
            ));
        }
    }
    #[test]
    fn smoked_glass_light_admission_is_not_normalization_repair() {
        let make = |direction, color, strength, center, radii, rotation| AnalyticSurfaceLight::try_new(direction, color, strength, center, radii, rotation);
        let p = Point::new(0.5, 0.5);
        let radii = Point::new(0.5, 0.5);
        let rotation = Point::new(1.0, 0.0);
        for d in [[0.0, 0.0, 0.0], [0.0, 0.0, -1.0], [2.0, 0.0, 1.0], [f32::MAX, 0.0, 1.0]] {
            assert_eq!(make(d, Color::WHITE, 1.0, p, radii, rotation), Err(AnalyticSurfaceError::InvalidLight));
        }
        assert_eq!(make([0.0, 0.0, 1.0], Color::WHITE, 1.0, p, Point::new(0.0, 0.5), rotation), Err(AnalyticSurfaceError::InvalidLight));
        assert_eq!(make([0.0, 0.0, 1.0], Color::WHITE, 1.0, p, radii, Point::new(0.9, 0.0)), Err(AnalyticSurfaceError::InvalidLight));
        assert_eq!(make([f32::NAN, 0.0, 1.0], Color::WHITE, 1.0, p, radii, rotation), Err(AnalyticSurfaceError::NonFiniteInput));
        let light = make([0.0, 0.0, 1.00001], Color::WHITE, 0.0, p, radii, rotation).unwrap();
        assert_eq!(light.direction(), [0.0, 0.0, 1.0]);
    }
    #[test]
    fn reflective_rim_light_admission_and_zero_controls() {
        for v in [-0.01, 0.201] {
            assert_eq!(SurfaceRimLight::try_new(Color::WHITE, v), Err(AnalyticSurfaceError::InvalidRim));
        }
        for v in [f32::NAN, f32::INFINITY] {
            assert_eq!(SurfaceRimLight::try_new(Color::WHITE, v), Err(AnalyticSurfaceError::NonFiniteInput));
        }
        let m = fixture(1.0, 0.0, 0.6);
        let mut p = m.parameters();
        p.bevel_width = 0.0;
        p.bevel_slope = 0.0;
        assert!(SurfaceAnalytic::try_smoked_glass(m.base().clone(), m.lights(), p, m.rim()).is_ok());
        assert!(matches!(
            SurfaceAnalytic::try_smoked_glass(m.base().clone(), m.lights(), p, Some(SurfaceRimLight::try_new(Color::WHITE, 0.2).unwrap())),
            Err(AnalyticSurfaceError::InvalidRim)
        ));
        let mut leaf = crate::core::scene::SceneBuilder::new();
        leaf.push_analytic_surface(RectF::new(0.0, 0.0, 100.0, 60.0), RoundedCorners::uniform(12.0), &fixture(0.0, 0.2, 0.6), 1, None)
            .unwrap();
        assert!(leaf.build().root.is_empty(), "zero opacity emits no SceneNode");
    }
}

/// Immutable optical inputs for current-prefix frosted backdrop glass.
/// The value owns no source image or GPU handle. Capturing the scene prefix, validating
/// inherited clips and qualifying the actual backing target remain separate render work.
#[derive(Debug, Clone, PartialEq)]
pub struct FrostedGlassAppearance {
    sigma_logical:        f32,
    tint:                 Color,
    transmission:         f32,
    micrograin:           Option<SurfaceMicrograin>,
    glass_optics:         Option<GlassSurfaceOptics>,
    refraction_logical:   f32,
    coverage_opacity:     f32,
    edge_feather_logical: f32,
    surface_emission:     Option<SurfaceEmission>,
}

/// Validation or paint-sink refusal for frosted backdrop glass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrostedGlassError {
    /// A required scalar or tint component is nonfinite.
    NonFiniteInput,

    /// Blur sigma is outside `0..=24` logical pixels.
    InvalidSigma,

    /// A straight linear tint channel is outside `0..=1`.
    InvalidTint,

    /// Transmission is outside `0..=1`.
    InvalidTransmission,

    /// Nonzero refraction has no optical coating with positive bevel width.
    InvalidOptics,

    /// Refraction is outside `-32..=32` logical pixels.
    InvalidRefraction,

    /// Coverage opacity is outside `0..=1`.
    InvalidOpacity,

    /// Destination geometry, corner radii or expanded halo bounds are invalid.
    InvalidGeometry,

    /// The paint sink does not implement frosted glass.
    UnsupportedPaintSink,

    /// Bloom is selected with unsupported zero coverage opacity.
    UnsupportedBloomOpacity,

    /// The inward feather width is outside `0..=32` logical pixels.
    InvalidEdgeFeather,
}
impl std::fmt::Display for FrostedGlassError {
    /// Writes the frosted-glass refusal category.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HAL385 Frosted Glass refused: {self:?}")
    }
}
impl std::error::Error for FrostedGlassError {}
impl FrostedGlassAppearance {
    /// Checks finite sigma in `0..=24` logical pixels, straight linear tint channels in
    /// `0..=1`, and transmission in `0..=1`, returning [`FrostedGlassError`] on rejection.
    ///
    /// Starts with full coverage, zero refraction/edge feather, and no micrograin, optics
    /// or emission. This constructs optical data without capturing a scene prefix.
    pub fn try_new(sigma_logical: f32, tint: Color, transmission: f32) -> Result<Self, FrostedGlassError> {
        // Check finite optical inputs before the independent sigma, tint and transmission bounds.
        // Only then install the default coverage and absent optional selections.
        if ![sigma_logical, tint.r, tint.g, tint.b, tint.a, transmission].into_iter().all(f32::is_finite) {
            return Err(FrostedGlassError::NonFiniteInput);
        }

        if !(0.0..=24.0).contains(&sigma_logical) {
            return Err(FrostedGlassError::InvalidSigma);
        }

        if ![tint.r, tint.g, tint.b, tint.a].into_iter().all(|v| (0.0..=1.0).contains(&v)) {
            return Err(FrostedGlassError::InvalidTint);
        }

        if !(0.0..=1.0).contains(&transmission) {
            return Err(FrostedGlassError::InvalidTransmission);
        }

        Ok(Self {
            sigma_logical,
            tint,
            transmission,
            micrograin: None,
            glass_optics: None,
            refraction_logical: 0.0,
            coverage_opacity: 1.0,
            edge_feather_logical: 0.0,
            surface_emission: None,
        })
    }

    /// Returns blur sigma in logical pixels.
    pub const fn sigma_logical(&self) -> f32 {
        self.sigma_logical
    }

    /// Returns the straight linear tint.
    pub const fn tint(&self) -> Color {
        self.tint
    }

    /// Returns the transmission factor.
    pub const fn transmission(&self) -> f32 {
        self.transmission
    }

    /// Returns selected positive-amplitude micrograin, if any.
    pub const fn micrograin(&self) -> Option<SurfaceMicrograin> {
        self.micrograin
    }

    /// Replaces micrograin, treating zero amplitude as absence.
    pub fn with_micrograin(mut self, grain: Option<SurfaceMicrograin>) -> Self {
        self.micrograin = grain.filter(|g| g.amplitude_srgb() > 0.0);
        self
    }

    /// Replaces optics, refraction and coverage together after checking their coupled inputs.
    ///
    /// Refraction must be finite and in `-32..=32` logical pixels; coverage must be finite
    /// and in `0..=1`. Zero coverage with selected bloom is refused. Nonzero refraction
    /// requires a coating with positive bevel width. Returns [`FrostedGlassError`] before
    /// assigning fields on failure; this does not establish render admission.
    pub fn try_with_optics(mut self, optics: Option<GlassSurfaceOptics>, refraction_logical: f32, coverage_opacity: f32) -> Result<Self, FrostedGlassError> {
        // Check finite refraction/coverage scalars and their independent ranges first.
        // Then reject bloom with zero coverage and nonzero refraction without a positive bevel.
        if !refraction_logical.is_finite() || !coverage_opacity.is_finite() {
            return Err(FrostedGlassError::NonFiniteInput);
        }

        if !(-32.0..=32.0).contains(&refraction_logical) {
            return Err(FrostedGlassError::InvalidRefraction);
        }

        if !(0.0..=1.0).contains(&coverage_opacity) {
            return Err(FrostedGlassError::InvalidOpacity);
        }

        if coverage_opacity == 0.0 && optics.as_ref().and_then(GlassSurfaceOptics::bloom).is_some() {
            return Err(FrostedGlassError::UnsupportedBloomOpacity);
        }

        if refraction_logical != 0.0 && !optics.as_ref().is_some_and(|v| v.parameters.bevel_width > 0.0) {
            return Err(FrostedGlassError::InvalidOptics);
        }

        self.glass_optics = optics;
        self.refraction_logical = refraction_logical;
        self.coverage_opacity = coverage_opacity;

        Ok(self)
    }

    /// Borrows the selected checked optical coating, if any.
    pub const fn glass_optics(&self) -> Option<&GlassSurfaceOptics> {
        self.glass_optics.as_ref()
    }

    /// Returns the refraction displacement in logical pixels.
    pub const fn refraction_logical(&self) -> f32 {
        self.refraction_logical
    }

    /// Returns coverage opacity.
    pub const fn coverage_opacity(&self) -> f32 {
        self.coverage_opacity
    }

    /// Replaces the inward body feather with a finite width in `0..=32` logical pixels.
    /// Returns [`FrostedGlassError`] on rejection. Zero is stored as positive zero and selects
    /// the unfeathered material.
    pub fn try_with_edge_feather(mut self, edge_feather_logical: f32) -> Result<Self, FrostedGlassError> {
        // Check finite logical widths and their allowed range before modifying the value.
        // Canonicalize zero only after admission, then return the updated material.
        if !edge_feather_logical.is_finite() {
            return Err(FrostedGlassError::NonFiniteInput);
        }

        if !(0.0..=32.0).contains(&edge_feather_logical) {
            return Err(FrostedGlassError::InvalidEdgeFeather);
        }

        self.edge_feather_logical = if edge_feather_logical == 0.0 { 0.0 } else { edge_feather_logical };

        Ok(self)
    }

    /// Returns the inward body feather width in logical pixels.
    pub const fn edge_feather_logical(&self) -> f32 {
        self.edge_feather_logical
    }

    /// Replaces local emission, removing values with zero alpha, no RGB energy or no
    /// positive face/edge/halo strength. It does not emit paint or request a frame.
    pub fn with_surface_emission(mut self, emission: Option<SurfaceEmission>) -> Self {
        self.surface_emission = emission.filter(SurfaceEmission::is_effective);
        self
    }

    /// Borrows the effective local emission selection, if any.
    pub const fn surface_emission(&self) -> Option<&SurfaceEmission> {
        self.surface_emission.as_ref()
    }
    pub(crate) fn halo_extent(&self) -> f32 {
        self.surface_emission.as_ref().map_or(0.0, SurfaceEmission::halo_extent)
    }
    pub(crate) fn validate_geometry(&self, rect: RectF, c: RoundedCorners) -> Result<bool, FrostedGlassError> {
        // Keep bloom admission distinct from an otherwise invisible glass body.
        let has_bloom = self.glass_optics.as_ref().and_then(GlassSurfaceOptics::bloom).is_some();
        if has_bloom && self.coverage_opacity == 0.0 {
            return Err(FrostedGlassError::UnsupportedBloomOpacity);
        }

        let fields = [rect.x, rect.y, rect.width, rect.height, rect.x + rect.width, rect.y + rect.height];
        if !fields.into_iter().all(|v| v.is_finite() && v.abs() <= 1_048_576.0) || ![c.tl, c.tr, c.bl, c.br].into_iter().all(|v| v.is_finite() && v >= 0.0) {
            return Err(FrostedGlassError::InvalidGeometry);
        }

        if rect.width <= 0.0 || rect.height <= 0.0 {
            return if has_bloom { Err(FrostedGlassError::InvalidGeometry) } else { Ok(false) };
        }

        let half = rect.width.min(rect.height) * 0.5;
        if rect.width < 1.0
            || rect.height < 1.0
            || self.glass_optics.as_ref().is_some_and(|v| v.parameters.bevel_width > half)
            || self.surface_emission.as_ref().is_some_and(|v| v.parameters.edge_width > half)
            || [c.tl, c.tr, c.bl, c.br].into_iter().any(|v| v > rect.width.min(rect.height) * 0.5)
        {
            return Err(FrostedGlassError::InvalidGeometry);
        }

        // Validate halo coverage as well as the frosted body.
        let halo = self.halo_extent();
        if [rect.x - halo, rect.y - halo, rect.x + rect.width + halo, rect.y + rect.height + halo]
            .into_iter()
            .any(|v| !v.is_finite() || v.abs() > 1_048_576.0)
        {
            return Err(FrostedGlassError::InvalidGeometry);
        }

        if self.coverage_opacity == 0.0 && self.surface_emission.is_none() {
            return Ok(false);
        }

        Ok(has_bloom
            || self.sigma_logical != 0.0
            || self.transmission != 1.0
            || self.refraction_logical != 0.0
            || self.glass_optics.as_ref().is_some_and(GlassSurfaceOptics::is_effective)
            || self.surface_emission.is_some())
    }
}

/// Scene-agnostic boundary through which widgets emit paint values and local geometry.
/// The ordinary scene builder implements this interface. Layout, input, GPU resources
/// and final presentation retain their existing owners; emitting paint transfers none
/// of those authorities.
///
/// Required primitives are implemented by each sink. Optional methods document their
/// default fallback, typed refusal or panic, so consumers must not infer support merely
/// from the availability of the trait method. Clip and scroll scopes must be balanced.
pub trait PaintSink {
    /// Requests current-prefix frosted backdrop glass without supplying a captured image.
    /// Local geometry, inherited clips/order and actual target/backing are qualified by the
    /// supporting scene/render stages. The default returns [`FrostedGlassError::UnsupportedPaintSink`]
    /// without emitting fallback paint.
    fn push_frosted_glass(
        &mut self,
        _rect: RectF,
        _corners: RoundedCorners,
        _appearance: &FrostedGlassAppearance,
        _z_index: ZIndex,
        _key: Option<SceneNodeKey>,
    ) -> Result<(), FrostedGlassError> {
        Err(FrostedGlassError::UnsupportedPaintSink)
    }

    /// Emits a checked analytic material at caller-supplied local geometry.
    /// Supporting implementations perform local admission; final inherited clips remain
    /// with scene building. The default returns [`AnalyticSurfaceError::UnsupportedPaintSink`]
    /// without substituting another material.
    fn push_analytic_surface(
        &mut self,
        _rect: RectF,
        _corners: RoundedCorners,
        _material: &SurfaceAnalytic,
        _z_index: ZIndex,
        _key: Option<SceneNodeKey>,
    ) -> Result<(), AnalyticSurfaceError> {
        Err(AnalyticSurfaceError::UnsupportedPaintSink)
    }

    /// Emits static local ambient glow; derived coverage does not change layout.
    /// Final inherited-clip admission remains with scene building. The default returns
    /// [`LocalAmbientGlowError::UnsupportedPaintSink`] without emitting paint.
    fn push_local_ambient_glow(
        &mut self,
        _rect: RectF,
        _appearance: LocalAmbientGlowAppearance,
        _z_index: ZIndex,
        _key: Option<SceneNodeKey>,
    ) -> Result<(), LocalAmbientGlowError> {
        Err(LocalAmbientGlowError::UnsupportedPaintSink)
    }
    /// Engine traversal only: wrap a member without changing its local primitives.
    #[doc(hidden)]
    fn begin_control_subtree_member(&mut self, _member: ControlSubtreeMember) {
        panic!("SPEC-HAL-359: paint sink does not support closed control composition")
    }

    #[doc(hidden)]
    fn end_control_subtree_member(&mut self) {
        panic!("SPEC-HAL-359: paint sink does not support closed control composition")
    }

    // Device Pixel Ratio (SPEC-HAL-266)

    /// Returns the current render target's device pixel ratio for paint snapping.
    /// This is target scale, not a density-mode selection or a request to change layout.
    fn scale_factor(&self) -> f32;

    // Clip/Scroll Stack Management

    /// Begins an optionally rounded clip scope in the current paint coordinate space.
    /// The caller must pair each scope with [`Self::end_clip`]; clipping does not allocate layout.
    fn begin_clip(&mut self, rect: RectF, rounded: Option<RoundedCorners>);

    /// Ends the most recent clip scope begun by [`Self::begin_clip`].
    fn end_clip(&mut self);

    /// Begins a scroll-offset scope for subsequent paint.
    /// The caller must pair it with [`Self::end_scroll`] and avoid applying the same offset twice.
    fn begin_scroll(&mut self, offset: (f32, f32));

    /// Ends the most recent scroll-offset scope begun by [`Self::begin_scroll`].
    fn end_scroll(&mut self);

    // Primitive Drawing

    /// Emits a solid rectangle with caller-prepared geometry, color, layer and optional key.
    fn push_rect(&mut self, rect: RectF, color: Color, z_index: ZIndex, key: Option<SceneNodeKey>);

    /// Dispatches a rectangular fill through existing primitive methods.
    /// Geometry and clips belong to the caller; legacy Image registrations must already be
    /// admitted by their resource owner. No lookup or resource preparation is performed.
    ///
    /// The default sends solid/gradient/image variants directly to their respective methods
    /// (gradient radius zero). Nine-patch emits only positive-size cells, proportionally
    /// reducing oversized destination borders and assigning the key to the first emitted cell.
    fn push_surface_fill(&mut self, rect: RectF, fill: &SurfaceFill, z_index: ZIndex, key: Option<SceneNodeKey>) {
        match fill {
            SurfaceFill::Solid(color) => self.push_rect(rect, *color, z_index, key),
            SurfaceFill::Gradient(gradient) => {
                self.push_gradient_rect(rect, 0.0, gradient.definition(), z_index, key);
            }
            SurfaceFill::Image(image) => {
                self.push_image(rect, image.source, image.uv_rect, image.tint, z_index, key);
            }
            SurfaceFill::NinePatch(material) => {
                let mut key = key;
                material.for_each_cell(rect, |destination, uv_rect| {
                    self.push_image(destination, material.source, uv_rect, material.tint, z_index, key.take());
                });
            }
        }
    }

    /// Emits a rectangular outline with the supplied border width, color, layer and key.
    fn push_border_rect(&mut self, rect: RectF, color: Color, border_width: f32, z_index: ZIndex, key: Option<SceneNodeKey>);

    /// Emits a solid rectangle with independently supplied corner radii.
    fn push_rounded_rect(&mut self, rect: RectF, color: Color, corners: RoundedCorners, z_index: ZIndex, key: Option<SceneNodeKey>);

    /// Emits a rounded rectangular outline with caller-supplied border width and corners.
    /// The sink owns lowering; this method does not choose focus policy or change hit geometry.
    fn push_border_rounded_rect(&mut self, rect: RectF, color: Color, border_width: f32, corners: RoundedCorners, z_index: ZIndex, key: Option<SceneNodeKey>);

    /// Emits an analytic shadow request with explicit shape, mode, offset, spread and blur.
    /// Color, layer and optional identity are supplied by the caller; a ring mode alone
    /// does not establish framework focus eligibility.
    fn push_shadow(
        &mut self,
        shape_rect: RectF,
        shape_radius: f32,
        mode: ShadowMode,
        offset: (f32, f32),
        spread: f32,
        blur_radius: f32,
        color: Color,
        z_index: ZIndex,
        key: Option<SceneNodeKey>,
    );

    /// Emits a gradient-filled rectangle with one corner radius.
    /// The raw definition is borrowed as supplied; this trait method adds no validation or
    /// resource-preparation wrapper around the sink implementation.
    fn push_gradient_rect(&mut self, rect: RectF, radius: f32, gradient: &GradientDef, z_index: ZIndex, key: Option<SceneNodeKey>);

    /// Emits a color-picker saturation/value area for the supplied hue and corner radius.
    /// The caller supplies geometry and owns the selected color and input behavior.
    fn push_color_picker_sv(&mut self, rect: RectF, hue: f32, radius: f32, z_index: ZIndex, key: Option<SceneNodeKey>);

    /// Emits a radial gauge using the supplied normalized fill/origin, angular span,
    /// track/positive/negative colors, zone entries and major/minor tick settings.
    /// The caller supplies the raw mode/style selectors and counts for the consuming gauge
    /// pipeline; this paint request does not update a widget's value or interaction state.
    fn push_radial_gauge(
        &mut self,
        rect: RectF,
        fill: f32,
        thickness: f32,
        track_color: Color,
        fill_color: Color,
        fill_color_negative: Color,
        start_angle: f32,
        sweep_angle: f32,
        origin_fill: f32,
        mode: u32,
        fill_style: u32,
        zone_count: u32,
        zones: [(f32, f32, [f32; 4]); 4],
        major_divisions: u32,
        minor_per_major: u32,
        tick_length_major: f32,
        tick_length_minor: f32,
        tick_color: [f32; 4],
        z_index: ZIndex,
        key: Option<SceneNodeKey>,
    );

    /// Emits a solid circle at the supplied center and radius.
    fn push_circle(&mut self, center: crate::core::math::Point, radius: f32, color: Color, z_index: ZIndex, key: Option<SceneNodeKey>);

    /// Emits a solid ellipse with independently supplied horizontal and vertical radii.
    fn push_ellipse(&mut self, center: crate::core::math::Point, radii: crate::core::math::Point, color: Color, z_index: ZIndex, key: Option<SceneNodeKey>);

    // Path / Icon Drawing

    /// Emits a filled path through the sink's ordinary fill behavior.
    /// Use [`Self::push_path_with_fill_rule`] when a specific fill rule is required.
    fn push_path(&mut self, path: crate::renderer::path::Path, color: Color, z_index: ZIndex, key: Option<SceneNodeKey>);

    /// Requests a path with an explicit fill rule.
    /// The default delegates `NonZero` to [`Self::push_path`] and returns `Ok(())`;
    /// `EvenOdd` returns `PathFillError::UnsupportedSink` without emission. Success means
    /// acceptance by this sink, not final rasterization or presentation.
    fn push_path_with_fill_rule(
        &mut self,
        path: crate::renderer::path::Path,
        rule: FillRule,
        color: Color,
        z_index: ZIndex,
        key: Option<SceneNodeKey>,
    ) -> Result<(), PathFillError> {
        match rule {
            FillRule::NonZero => {
                self.push_path(path, color, z_index, key);
                Ok(())
            }
            FillRule::EvenOdd => Err(PathFillError::UnsupportedSink),
        }
    }

    /// Emits a stroke with explicit width, joins and caps.
    /// `PathCommand::Close` remains distinct from an open path whose last point repeats its
    /// first: closed contours use joins rather than endpoint caps. Tessellation stays
    /// behind the paint boundary.
    ///
    /// # Panics
    /// The default panics because the sink has no stroked-path implementation.
    fn push_stroked_path(
        &mut self,
        _path: crate::renderer::path::Path,
        _stroke: crate::renderer::path::StrokeParams,
        _color: Color,
        _z_index: ZIndex,
        _key: Option<SceneNodeKey>,
    ) {
        panic!("SPEC-R-004: this PaintSink does not support stroked paths")
    }

    /// Requests a stroke with a checked linear gradient in authored path coordinates.
    /// The default returns [`PathGradientError::UnsupportedSink`] without emission.
    /// Supporting implementations qualify projection and stroke mesh availability separately.
    fn push_gradient_stroked_path(
        &mut self,
        _path: crate::renderer::path::Path,
        _stroke: crate::renderer::path::StrokeParams,
        _gradient: PathGradient,
        _z_index: ZIndex,
        _key: Option<SceneNodeKey>,
    ) -> Result<(), PathGradientError> {
        Err(PathGradientError::UnsupportedSink)
    }

    /// Emits an icon definition scaled to `size` logical pixels and translated to `(x, y)`.
    /// The caller supplies the color and layer; this does not create an input target.
    fn push_icon(&mut self, definition: &crate::core::icon::IconDefinition, x: f32, y: f32, size: f32, color: Color, z_index: ZIndex);

    // Batched Drawing

    /// Emits a collection of same-color rectangles.
    /// The default calls [`Self::push_rect`] once per rectangle with no scene key. An
    /// implementation may batch them; this interface does not guarantee one draw call.
    fn push_rect_mesh(&mut self, rects: &[RectF], color: Color, z_index: ZIndex) {
        for r in rects {
            self.push_rect(*r, color, z_index, None);
        }
    }

    // Text Drawing

    /// Emits an already-shaped glyph run and supplied background spans at `(x, y)`.
    /// Spans may represent selection, caret or highlights; shaping and editor/input state
    /// remain with their existing owners rather than being inferred by the paint sink.
    fn push_text_with_backgrounds(
        &mut self,
        run: &GlyphRun,
        x: f32,
        y: f32,
        color: Color,
        backgrounds: Vec<TextBackgroundSpan>,
        z_index: ZIndex,
        key: Option<SceneNodeKey>,
    );

    // Image Drawing

    /// Emits an image quad for an existing legacy texture registration, selected UVs and tint.
    /// The resource owner must register and keep the texture valid before use; this method
    /// does not load an asset or turn an arbitrary number into a live resource.
    fn push_image(&mut self, rect: RectF, texture_id: u64, uv_rect: RectF, tint: Color, z_index: ZIndex, key: Option<SceneNodeKey>);

    /// Emits an image while preserving its exact CPU admission binding.
    /// The binding's resource lifetime remains with its owner; no legacy-ID fallback is implied.
    ///
    /// # Panics
    /// The default panics because the sink does not support admitted Image identities.
    fn push_admitted_image(
        &mut self,
        _rect: RectF,
        _binding: &crate::renderer::image_binding::ImageBinding,
        _uv_rect: RectF,
        _tint: Color,
        _z_index: ZIndex,
        _key: Option<SceneNodeKey>,
    ) {
        panic!("this PaintSink does not support admitted Image identities")
    }

    /// Dispatches a fill whose image sources carry exact CPU admission bindings.
    /// The default sends solid and gradient values through their ordinary methods and image
    /// values through [`Self::push_admitted_image`]. Nine-patch uses that same admitted path
    /// for positive-size cells, assigning the key only to the first emitted cell.
    ///
    /// # Panics
    /// Image/nine-patch emission inherits the default admitted-image panic unless overridden.
    fn push_admitted_surface_fill(
        &mut self,
        rect: RectF,
        fill: &SurfaceFill<crate::renderer::image_binding::ImageBinding>,
        z_index: ZIndex,
        key: Option<SceneNodeKey>,
    ) {
        match fill {
            SurfaceFill::Solid(color) => self.push_rect(rect, *color, z_index, key),
            SurfaceFill::Gradient(gradient) => self.push_gradient_rect(rect, 0.0, gradient.definition(), z_index, key),
            SurfaceFill::Image(image) => self.push_admitted_image(rect, &image.source, image.uv_rect, image.tint, z_index, key),
            SurfaceFill::NinePatch(material) => {
                let mut key = key;
                material.for_each_cell(rect, |destination, uv_rect| {
                    self.push_admitted_image(destination, &material.source, uv_rect, material.tint, z_index, key.take());
                });
            }
        }
    }

    /// Emits a per-target Image presentation identity, resolved later for the renderer-owned
    /// surface. Admission and resource lifetime remain with the existing resource owner.
    ///
    /// # Panics
    /// The default panics because the sink does not support target-bound Image identities.
    fn push_target_bound_image(
        &mut self,
        _rect: RectF,
        _presentation_id: crate::renderer::CustomRenderPresentationId,
        _uv_rect: RectF,
        _tint: Color,
        _z_index: ZIndex,
        _key: Option<SceneNodeKey>,
    ) {
        panic!("SPEC-HAL-266A: this PaintSink does not support target-bound Image identities")
    }

    // Line Drawing

    /// Emits a line segment between `a` and `b` with the supplied logical width and color.
    fn push_line(&mut self, a: crate::core::math::Point, b: crate::core::math::Point, width: f32, color: Color, z_index: ZIndex, key: Option<SceneNodeKey>);

    /// Emits connected line segments through the owned point vector.
    /// The caller supplies width, color, layer and optional key; this request does not create input geometry.
    fn push_polyline(&mut self, points: Vec<crate::core::math::Point>, width: f32, color: Color, z_index: ZIndex, key: Option<SceneNodeKey>);

    /// Emits a static luminous contour with checked appearance and caller-positioned fronts.
    /// The ordinary scene sink requires `2..=MAX_LUMINOUS_CONTOUR_POINTS` finite points,
    /// positive finite adjacent lengths and total arc length, core width `0.25..=4`, and
    /// finite straight linear RGBA in `0..=1`. Each front must lie within the total length
    /// and have half extent at least the core width. Returns [`LuminousContourError`] on
    /// rejection. The caller owns any time evolution; success is not presentation evidence.
    fn push_luminous_contour(
        &mut self,
        points: Arc<[Point]>,
        core_width: f32,
        color: Color,
        appearance: LuminousContourAppearance,
        fronts: LuminousContourFronts,
        z_index: ZIndex,
        key: Option<SceneNodeKey>,
    ) -> Result<(), LuminousContourError>;

    // Debug/Identity Hooks

    /// Sets the current painting-widget identity used for attribution and debug tracking.
    fn set_current_painting_widget(&mut self, widget_id: u64);

    /// Clears painting-widget attribution after the caller's paint scope.
    fn clear_current_painting_widget(&mut self);

    // Debug / Probe Drawing (debug-only)

    /// Emits debug instrumentation text at a supplied logical position and font size.
    /// Available only with `debug_assertions`; this is a paint probe, not an ordinary editor
    /// or a source of input/focus authority.
    #[cfg(debug_assertions)]
    fn push_text_probe(&mut self, position: (f32, f32), text: &str, font_size: f32, color: Color, z_index: ZIndex, key: Option<SceneNodeKey>);
}

#[cfg(test)]
mod luminous_contour_tests {
    use super::*;

    fn front(distance: f32, half_extent: f32) -> LuminousContourFront {
        LuminousContourFront::try_new(distance, half_extent, 0.75).unwrap()
    }

    fn assert_close(actual: f32, expected: f32) {
        assert!((actual - expected).abs() < 0.0001, "{actual} != {expected}");
    }

    #[test]
    fn luminous_contour_appearance_and_fronts_reject_out_of_range_values() {
        let compatible = LuminousContourAppearance::try_new(0.0, 0.0, 2.0).unwrap();
        assert_eq!(compatible.core_luminance_lift(), 0.0);
        assert_eq!(compatible.inner_aura_radius(), 0.0);
        assert_eq!(compatible.inner_aura_intensity(), 0.0);
        assert_eq!(compatible.front_opacity_boost().to_bits(), 0.0f32.to_bits());
        assert!(LuminousContourAppearance::try_new(8.0, 0.25, 8.0).is_ok());
        assert_eq!(LuminousContourAppearance::try_new(-0.1, 0.2, 2.0), Err(LuminousContourError::InvalidHaloRadius));
        assert_eq!(LuminousContourAppearance::try_new(8.1, 0.2, 2.0), Err(LuminousContourError::InvalidHaloRadius));
        assert_eq!(LuminousContourAppearance::try_new(8.0, f32::NAN, 2.0), Err(LuminousContourError::InvalidHaloIntensity));
        assert_eq!(LuminousContourAppearance::try_new(8.0, -0.1, 2.0), Err(LuminousContourError::InvalidHaloIntensity));
        assert_eq!(LuminousContourAppearance::try_new(8.0, 0.26, 2.0), Err(LuminousContourError::InvalidHaloIntensity));
        assert_eq!(LuminousContourAppearance::try_new(8.0, 0.2, 1.9), Err(LuminousContourError::InvalidHaloFalloff));
        assert_eq!(LuminousContourAppearance::try_new(8.0, 0.2, 8.1), Err(LuminousContourError::InvalidHaloFalloff));
        assert_eq!(LuminousContourAppearance::try_new(8.0, 0.2, f32::INFINITY), Err(LuminousContourError::InvalidHaloFalloff));

        assert!(LuminousContourFront::try_new(0.0, 2.0, 0.0).is_ok());
        assert!(LuminousContourFront::try_new(12.0, 32.0, 1.0).is_ok());
        assert_eq!(LuminousContourFront::try_new(-1.0, 4.0, 1.0), Err(LuminousContourError::InvalidFrontDistance));
        assert_eq!(LuminousContourFront::try_new(f32::NAN, 4.0, 1.0), Err(LuminousContourError::InvalidFrontDistance));
        assert_eq!(LuminousContourFront::try_new(1.0, 1.9, 1.0), Err(LuminousContourError::InvalidFrontHalfExtent));
        assert_eq!(LuminousContourFront::try_new(1.0, 32.1, 1.0), Err(LuminousContourError::InvalidFrontHalfExtent));
        assert_eq!(LuminousContourFront::try_new(1.0, 4.0, -0.1), Err(LuminousContourError::InvalidFrontIntensity));
        assert_eq!(LuminousContourFront::try_new(1.0, 4.0, 1.1), Err(LuminousContourError::InvalidFrontIntensity));
        assert_eq!(LuminousContourFront::try_new(1.0, 4.0, f32::INFINITY), Err(LuminousContourError::InvalidFrontIntensity));

        let eight = [front(0.0, 2.0); 8];
        assert_eq!(LuminousContourFronts::try_from_slice(&eight).unwrap().len(), 8);
        let nine = [front(0.0, 2.0); 9];
        assert_eq!(LuminousContourFronts::try_from_slice(&nine), Err(LuminousContourError::TooManyFronts));
    }

    #[test]
    fn luminous_contour_front_opacity_boost_is_checked_and_immutable() {
        for original in [
            LuminousContourAppearance::try_new(4.0, 0.1, 2.0).unwrap(),
            LuminousContourAppearance::try_new_zoned(0.4, 1.5, 0.6, 5.0, 0.1, 4.0).unwrap(),
        ] {
            assert_eq!(original.front_opacity_boost().to_bits(), 0.0f32.to_bits());
            for zero in [0.0, -0.0] {
                let unchanged = original.with_front_opacity_boost(zero).unwrap();
                assert_eq!(unchanged, original);
                assert_eq!(unchanged.front_opacity_boost().to_bits(), 0.0f32.to_bits());
            }
            for invalid in [-0.01, 1.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                assert_eq!(original.with_front_opacity_boost(invalid), Err(LuminousContourError::InvalidFrontOpacityBoost));
                assert_eq!(original.front_opacity_boost().to_bits(), 0.0f32.to_bits());
            }
            for boost in [0.0, 0.5, 1.0] {
                let boosted = original.with_front_opacity_boost(boost).unwrap();
                assert_eq!(boosted.front_opacity_boost(), boost);
                assert_eq!(boosted.with_front_opacity_boost(0.0).unwrap(), original);
            }
        }
        assert_eq!(LuminousContourError::InvalidFrontOpacityBoost.to_string(), "front opacity boost must be finite and in 0..=1");
    }

    #[test]
    fn luminous_contour_zoned_appearance_checks_each_region_and_zone_order() {
        let appearance = LuminousContourAppearance::try_new_zoned(0.75, 4.0, 0.75, 8.0, 0.25, 8.0).unwrap();
        assert_eq!(appearance.core_luminance_lift(), 0.75);
        assert_eq!(appearance.inner_aura_radius(), 4.0);
        assert_eq!(appearance.inner_aura_intensity(), 0.75);
        assert_eq!(appearance.halo_radius(), 8.0);

        assert_eq!(LuminousContourAppearance::try_new_zoned(f32::NAN, 1.0, 0.5, 2.0, 0.1, 3.0,), Err(LuminousContourError::InvalidCoreLuminanceLift));
        assert_eq!(LuminousContourAppearance::try_new_zoned(-0.01, 1.0, 0.5, 2.0, 0.1, 3.0), Err(LuminousContourError::InvalidCoreLuminanceLift));
        assert_eq!(LuminousContourAppearance::try_new_zoned(0.2, 4.1, 0.5, 5.0, 0.1, 3.0), Err(LuminousContourError::InvalidInnerAuraRadius));
        assert_eq!(LuminousContourAppearance::try_new_zoned(0.2, f32::INFINITY, 0.5, 5.0, 0.1, 3.0,), Err(LuminousContourError::InvalidInnerAuraRadius));
        assert_eq!(LuminousContourAppearance::try_new_zoned(0.2, 1.0, 0.76, 5.0, 0.1, 3.0), Err(LuminousContourError::InvalidInnerAuraIntensity));
        assert_eq!(LuminousContourAppearance::try_new_zoned(0.2, 1.0, f32::NAN, 5.0, 0.1, 3.0,), Err(LuminousContourError::InvalidInnerAuraIntensity));
        assert_eq!(LuminousContourAppearance::try_new_zoned(0.2, 3.0, 0.5, 2.0, 0.1, 3.0), Err(LuminousContourError::InvalidAuraRadiusOrder));
    }

    #[test]
    fn luminous_contour_endpoint_front_shifts_inward_to_keep_its_length() {
        let points = [Point::new(0.0, 0.0), Point::new(20.0, 0.0)];
        let fronts = LuminousContourFronts::try_from_slice(&[front(20.0, 4.0)]).unwrap();
        let mut regions = Vec::new();
        let count = visit_luminous_contour_regions(&points, 20.0, &fronts, |region| regions.push(region));

        assert_eq!(count, 9);
        assert_eq!(regions[0].start, Point::new(0.0, 0.0));
        assert_eq!(regions[0].end, Point::new(12.0, 0.0));
        assert_eq!(regions.last().unwrap().end, Point::new(20.0, 0.0));
        assert_eq!(regions[0].start_ownership_normal, Point::new(0.0, 0.0));
        assert_eq!(regions.last().unwrap().end_ownership_normal, Point::new(0.0, 0.0));
        assert_close(regions[4].end_gain, 0.75);
        assert_close(regions.last().unwrap().end_gain, 0.0);
        for pair in regions.windows(2) {
            assert_eq!(pair[0].end, pair[1].start);
            assert_close(pair[0].end_gain, pair[1].start_gain);
            assert_eq!(pair[0].end_ownership_normal, pair[1].start_ownership_normal);
        }
    }

    #[test]
    fn luminous_contour_corner_and_close_joints_have_one_shared_ownership_plane() {
        let points = [
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
            Point::new(0.0, 10.0),
            Point::new(0.0, 0.0),
        ];
        let mut regions = Vec::new();
        let count = visit_luminous_contour_regions(&points, 40.0, &LuminousContourFronts::empty(), |region| regions.push(region));

        assert_eq!(count, 4);
        for index in 0..regions.len() {
            let next = (index + 1) % regions.len();
            assert_eq!(regions[index].end_ownership_normal, regions[next].start_ownership_normal);
            assert_ne!(regions[index].end_ownership_normal, Point::new(0.0, 0.0));
        }
        let diagonal = 0.5_f32.sqrt();
        assert_close(regions[0].end_ownership_normal.x, diagonal);
        assert_close(regions[0].end_ownership_normal.y, diagonal);
    }

    #[test]
    fn luminous_contour_overlapping_fronts_combine_by_max_with_continuous_gain() {
        let points = [Point::new(0.0, 0.0), Point::new(20.0, 0.0)];
        let fronts = LuminousContourFronts::try_from_slice(&[
            LuminousContourFront::try_new(10.0, 4.0, 0.6).unwrap(),
            LuminousContourFront::try_new(10.0, 4.0, 0.8).unwrap(),
        ])
        .unwrap();
        let mut regions = Vec::new();
        visit_luminous_contour_regions(&points, 20.0, &fronts, |region| regions.push(region));

        let centre = regions.iter().find(|region| region.end == Point::new(10.0, 0.0)).expect("front centre knot");
        assert_close(centre.end_gain, 0.8);
        for pair in regions.windows(2) {
            assert_eq!(pair[0].end, pair[1].start);
            assert_close(pair[0].end_gain, pair[1].start_gain);
        }
    }
}
