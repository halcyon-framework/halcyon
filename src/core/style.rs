//! Explicit value helpers for retained decoration painting.
//!
//! HAL012 appearance and HAL328 cue authority remain with their existing owners.
//! These helpers submit caller-supplied values through [`PaintSink`]; they do not
//! select focus/capture, advance animation, change layout or request frames.
//! [`DecorationStack`] implements its current color-oriented sequence only, not a
//! universal theme resolver or complete global paint-order authority.

use crate::core::{
    math::RectF,
    paint::{Color, LAYER_FOCUS, PaintSink, RoundedCorners, ShadowMode},
};

/// Convenience spread value `1.0` for callers preparing a shadow-ring style; no theme lookup occurs.
pub const FOCUS_RING_SPREAD: f32 = 1.0;

/// Convenience softness value `0.8` for callers preparing a shadow-ring style.
pub const FOCUS_RING_SOFTNESS: f32 = 0.8;

/// Convenience local ring Z value `1`; complete composition order remains caller/engine-owned.
pub const FOCUS_RING_DEFAULT_Z: u32 = 1;

/// A copyable two-rectangle inset-border value.
/// Painting emits the outer border color and an inset fill at the same supplied Z.
/// Metrics are stored raw; this helper does not own layout or infer a transparent outline.
#[derive(Debug, Clone, Copy)]
pub struct BorderStyle {
    /// Raw logical inset applied to the inner rectangle on every side.
    pub thickness: f32,

    /// The outer rectangle's color.
    pub color: Color,

    /// Uniform outer corner radius, forwarded without validation.
    pub radius: f32,

    /// Independent reduction of the inner radius; `new` initializes it to the thickness.
    pub inset_radius_delta: f32,
}

impl BorderStyle {
    /// Stores thickness, color and outer radius, with the same thickness as `inset_radius_delta`.
    /// No range checking, normalization or tree invalidation is performed.
    pub fn new(thickness: f32, color: Color, radius: f32) -> Self {
        Self {
            thickness,
            color,
            radius,
            inset_radius_delta: thickness,
        }
    }

    /// Emits an outer rounded rectangle, then an inset fill, using the supplied `z_index`.
    /// Inner width/height and reduced inner radius use the existing `max(0.0)` arithmetic.
    /// The caller supplies geometry, fill and lawful clip/order; no layout or input state changes.
    pub fn paint(&self, sink: &mut dyn PaintSink, rect: RectF, fill_color: Color, z_index: u32) {
        // The inset fill covers the interior; callers supply the intended fill color.
        sink.push_rounded_rect(rect, self.color, RoundedCorners::uniform(self.radius), z_index, None);

        let inner_rect = RectF::new(
            rect.x + self.thickness,
            rect.y + self.thickness,
            (rect.width - 2.0 * self.thickness).max(0.0),
            (rect.height - 2.0 * self.thickness).max(0.0),
        );
        let inner_radius = (self.radius - self.inset_radius_delta).max(0.0);

        sink.push_rounded_rect(inner_rect, fill_color, RoundedCorners::uniform(inner_radius), z_index, None);
    }
}

/// Three explicit focus-decoration value shapes: stroke, expanded fill and shadow ring.
/// The caller must supply a currently eligible, owner-qualified cue and geometry under
/// HAL012/HAL328. This helper neither discovers focus/capture nor creates animation or
/// an independent framework indicator.
#[derive(Debug, Clone, Copy)]
pub enum FocusStyle {
    /// Emits a rounded-border primitive at its stored local layer.
    StrokeRect {
        /// Raw logical border width passed to the border sink.
        thickness: f32,

        /// Base color whose alpha is multiplied by the supplied paint factor.
        color: Color,

        /// Uniform corner radius passed to the border sink.
        radius: f32,

        /// The explicit scalar layer used by this shape, independent of a DecorationStack base Z.
        layer: u32,
    },

    /// Emits a filled rectangle expanded on every side at its stored local Z.
    FillExpandedRect {
        /// Raw logical growth on each side; negative values reduce the rectangle.
        expansion: f32,

        /// Base fill color whose alpha is multiplied by the supplied paint factor.
        color: Color,

        /// Uniform radius passed for the expanded rectangle.
        radius: f32,

        /// Explicit local Z used for the fill.
        z: u32,
    },

    /// Emits a zero-offset Ring-mode shadow through the existing paint sink.
    ShadowRing {
        /// Raw spread parameter forwarded to the shadow sink.
        spread: f32,

        /// Raw softness/blur-radius parameter forwarded to the shadow sink.
        softness: f32,

        /// Base ring color whose alpha is multiplied by the supplied paint factor.
        color: Color,

        /// Radius of the shape supplied to the ring shadow.
        radius: f32,

        /// Explicit local Z used for the shadow.
        z: u32,
    },
}

impl FocusStyle {
    /// Stores a stroke shape with the supplied raw metrics/color and `LAYER_FOCUS`.
    pub fn stroke_rect(thickness: f32, color: Color, radius: f32) -> Self {
        Self::StrokeRect {
            thickness,
            color,
            radius,
            layer: LAYER_FOCUS,
        }
    }

    /// Stores an expanded-fill shape with the supplied raw metrics/color and explicit Z.
    pub fn fill_expanded(expansion: f32, color: Color, radius: f32, z: u32) -> Self {
        Self::FillExpandedRect { expansion, color, radius, z }
    }

    /// Stores a ring shadow with the supplied metrics/color and literal local Z `1`.
    /// This constructs no resource and makes no global front/back-order guarantee.
    pub fn shadow_ring(spread: f32, softness: f32, color: Color, radius: f32) -> Self {
        Self::ShadowRing {
            spread,
            softness,
            color,
            radius,
            z: 1,
        }
    }

    /// Stores a ring shadow with the supplied metrics/color and explicit local Z.
    pub fn shadow_ring_z(spread: f32, softness: f32, color: Color, radius: f32, z: u32) -> Self {
        Self::ShadowRing {
            spread,
            softness,
            color,
            radius,
            z,
        }
    }

    /// Multiplies the stored color's alpha by `alpha_mul`, without clamping, and emits
    /// this shape's existing border, expanded-fill or Ring-shadow primitive. RGB is unchanged.
    /// The style selects its own layer/Z; the caller retains focus eligibility, complete
    /// composition, clip and lifetime authority. No focus or animation state is changed.
    pub fn paint(&self, sink: &mut dyn PaintSink, rect: RectF, alpha_mul: f32) {
        match self {
            Self::StrokeRect {
                thickness,
                color,
                radius,
                layer,
            } => {
                let modulated = color.with_alpha(color.a * alpha_mul);
                sink.push_border_rounded_rect(rect, modulated, *thickness, RoundedCorners::uniform(*radius), *layer, None);
            }
            Self::FillExpandedRect { expansion, color, radius, z } => {
                let expanded = RectF::new(rect.x - expansion, rect.y - expansion, rect.width + expansion + expansion, rect.height + expansion + expansion);
                let modulated = color.with_alpha(color.a * alpha_mul);
                sink.push_rounded_rect(expanded, modulated, RoundedCorners::uniform(*radius), *z, None);
            }
            Self::ShadowRing {
                spread,
                softness,
                color,
                radius,
                z,
            } => {
                let modulated = color.with_alpha(color.a * alpha_mul);
                sink.push_shadow(rect, *radius, ShadowMode::Ring, (0.0, 0.0), *spread, *softness, modulated, *z, None);
            }
        }
    }
}

/// A white straight-alpha overlay driven by a caller-supplied factor.
/// It uses the quadratic product of that factor and its stored maximum alpha; this
/// value owns no hover detection, interpolation clock or frame demand.
#[derive(Debug, Clone, Copy)]
pub struct HoverStyle {
    /// Raw alpha multiplier at factor `1.0`; values are not clamped to a unit range.
    pub max_alpha: f32,

    /// Uniform radius passed for the overlay rectangle.
    pub radius: f32,
}

impl HoverStyle {
    /// Stores the raw maximum alpha and radius without validation or animation setup.
    pub fn new(max_alpha: f32, radius: f32) -> Self {
        Self { max_alpha, radius }
    }

    /// Returns without emission when `hover_t <= 0.001`; otherwise emits white RGB with
    /// alpha `hover_t * hover_t * max_alpha` at the supplied local Z. The helper passes
    /// straight-alpha color and performs no premultiplication or factor clamping.
    /// Geometry, eligibility and downstream alpha handling remain with their existing owners.
    pub fn paint(&self, sink: &mut dyn PaintSink, rect: RectF, hover_t: f32, z_index: u32) {
        if hover_t <= 0.001 {
            return;
        }

        // Emit straight white; premultiplication belongs to the consuming path.
        let alpha = hover_t * hover_t * self.max_alpha;
        let overlay_color = Color::from_srgb(1.0, 1.0, 1.0, alpha);

        sink.push_rounded_rect(rect, overlay_color, RoundedCorners::uniform(self.radius), z_index, None);
    }
}

/// A small explicit helper for the current color-oriented decoration sequence.
/// It emits either border-plus-fill or a background, then optional hover, then optional
/// focus. It holds values, not style references, and is not a universal appearance resolver.
/// The caller retains state precedence, cue truth, clips and complete engine-supported order.
#[derive(Debug, Clone, Copy)]
pub struct DecorationStack {
    /// Fill used alone or as the inner fill of the optional border.
    pub background: Color,

    /// Uniform background radius used when there is no border; a border uses its own radii.
    pub radius: f32,

    /// Optional inset-border value replacing the single-background branch.
    pub border: Option<BorderStyle>,

    /// Optional focus value, with its own local layer/Z and no focus admission authority.
    pub focus: Option<FocusStyle>,

    /// Optional hover overlay value, gated by the supplied DecorationState.
    pub hover: Option<HoverStyle>,
}

/// Caller-supplied decoration inputs, with false flags and zero factors by default.
/// These are derived presentation inputs, not semantic focus/capture or hover ownership.
/// The helper neither validates framework facts nor advances their animations.
#[derive(Debug, Clone, Copy, Default)]
pub struct DecorationState {
    /// Boolean fallback used only when `focus_t` is not greater than `0.001`.
    pub focused: bool,

    /// Supplied focus factor; values greater than `0.001` take precedence over the boolean fallback.
    pub focus_t: f32,

    /// Supplied hover factor passed unchanged to the optional HoverStyle.
    pub hover_t: f32,

    /// Caller-selected hover-emission gate; the helper does not infer it from pressed state.
    pub draw_hover: bool,
}

impl DecorationStack {
    /// Stores a background/radius and leaves border, focus and hover absent.
    pub fn background(color: Color, radius: f32) -> Self {
        Self {
            background: color,
            radius,
            border: None,
            focus: None,
            hover: None,
        }
    }

    /// Replaces the optional border value; no layout, state or frame request is produced.
    pub fn with_border(mut self, border: BorderStyle) -> Self {
        self.border = Some(border);
        self
    }

    /// Replaces the optional focus value without granting cue eligibility or focus ownership.
    pub fn with_focus(mut self, focus: FocusStyle) -> Self {
        self.focus = Some(focus);
        self
    }

    /// Replaces the optional hover value without starting an animation or observing input.
    pub fn with_hover(mut self, hover: HoverStyle) -> Self {
        self.hover = Some(hover);
        self
    }

    /// Emits the current helper sequence: border/fill or background at `base_z`, optional
    /// hover at `base_z + 1`, then optional focus at that style's own layer/Z. The hover
    /// addition is ordinary `u32` arithmetic, not checked or saturating.
    ///
    /// Focus uses `focus_t` when greater than `0.001`, otherwise `1.0` for `focused`, else
    /// `0.0`, and emits only for an effective factor greater than `0.001`. No factor is
    /// clamped. Call sequence alone does not establish cross-pipeline or complete subtree
    /// order; the actual composition owner must supply the admitted ordering and cue projection.
    pub fn paint(&self, sink: &mut dyn PaintSink, rect: RectF, state: DecorationState, base_z: u32) {
        // The base is a fill or a border's outer/inner fill pair.
        if let Some(border) = &self.border {
            border.paint(sink, rect, self.background, base_z);
        } else {
            sink.push_rounded_rect(rect, self.background, RoundedCorners::uniform(self.radius), base_z, None);
        }

        // Hover uses the caller's independent gate and local base offset.
        if state.draw_hover {
            if let Some(hover) = &self.hover {
                hover.paint(sink, rect, state.hover_t, base_z + 1);
            }
        }

        // The supplied factor wins above threshold; otherwise keep the boolean fallback.
        let effective_focus_t = if state.focus_t > 0.001 {
            state.focus_t
        } else if state.focused {
            1.0
        } else {
            0.0
        };

        if effective_focus_t > 0.001 {
            if let Some(focus) = &self.focus {
                focus.paint(sink, rect, effective_focus_t);
            }
        }
    }
}

/// A copyable bundle of explicit focus/hover/pressed default values.
/// Construction reads no live theme and configures no widget. Consumers choose and
/// project these values through their existing appearance owners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StyleSpec {
    /// Defaults suited to a stroke-shaped focus recipe; no Button integration is installed by this field.
    pub focus_button: FocusButtonDefaults,

    /// Defaults suited to an expanded-fill focus recipe, independent of current cue eligibility.
    pub focus_checkbox: FocusCheckboxDefaults,

    /// Default hover-overlay alpha value.
    pub hover: HoverStyleDefaults,

    /// Default pressed-overlay alpha value; DecorationStack does not itself implement a pressed branch.
    pub pressed: PressedStyleDefaults,
}

/// Stored thickness/layer defaults for an explicitly chosen stroke-focus recipe.
/// Color and owner-qualified cue eligibility are supplied separately.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocusButtonDefaults {
    /// Raw logical focus-border thickness.
    pub thickness: f32,

    /// Scalar local layer passed by the consuming recipe.
    pub layer: u32,
}

/// Stored expansion/Z defaults for an explicitly chosen filled-focus recipe.
/// The value does not choose the focused owner or current control state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocusCheckboxDefaults {
    /// Raw logical growth on each side of the supplied rectangle.
    pub expansion: f32,

    /// Scalar local Z passed by the consuming recipe.
    pub z: u32,
}

/// Stored alpha default for a caller-selected hover projection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoverStyleDefaults {
    /// Raw maximum overlay-alpha multiplier.
    pub max_alpha: f32,
}

/// Stored alpha default for a caller-selected pressed projection, not a pressed-state owner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PressedStyleDefaults {
    /// Raw maximum pressed-overlay alpha multiplier.
    pub max_alpha: f32,
}

impl Default for StyleSpec {
    /// Returns fixed defaults: focus thickness `1.5` at `LAYER_FOCUS`, filled-focus
    /// expansion `2.0` at Z `1`, hover alpha `0.20` and pressed alpha `0.18`.
    /// It performs no theme lookup, widget mutation or animation initialization.
    fn default() -> Self {
        Self {
            focus_button:   FocusButtonDefaults {
                thickness: 1.5,
                layer:     LAYER_FOCUS,
            },
            focus_checkbox: FocusCheckboxDefaults {
                expansion: 2.0, // A literal default, not a live theme-geometry lookup.
                z:         1,
            },
            hover:          HoverStyleDefaults {
                max_alpha: 0.20, // Independent of any Button's current paint settings.
            },
            pressed:        PressedStyleDefaults {
                max_alpha: 0.18, // Stored for consumers; the stack has no automatic pressed branch.
            },
        }
    }
}
