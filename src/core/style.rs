// RFC-HAL-096A: Style Primitives & Decoration Stack
//
// Formalizes existing visual decoration patterns:
// - BorderStyle: 2-rect inset technique
// - FocusStyle: expanded rect at LAYER_FOCUS
// - HoverStyle: premultiplied alpha overlay
// - DecorationStack: ordered application of style primitives

use crate::core::math::RectF;
use crate::core::scene::{Color, LAYER_FOCUS, SceneBuilder};

// ============================================================================
// BorderStyle: 2-rect inset border technique
// ============================================================================

/// Border decoration using the established 2-rect inset pattern.
///
/// Rendering: outer rect (border color) + inner rect inset (fill color).
/// Inner radius = max(0, outer_radius - inset_radius_delta).
#[derive(Debug, Clone, Copy)]
pub struct BorderStyle {
    /// Border thickness in logical pixels
    pub thickness: f32,
    /// Border color
    pub color: Color,
    /// Corner radius for outer rect
    pub radius: f32,
    /// Radius reduction for inner rect (usually equals thickness)
    pub inset_radius_delta: f32,
}

impl BorderStyle {
    /// Create a border style with uniform radius delta
    pub fn new(thickness: f32, color: Color, radius: f32) -> Self {
        Self {
            thickness,
            color,
            radius,
            inset_radius_delta: thickness,
        }
    }

    /// Render border using 2-rect inset technique.
    ///
    /// Draws outer rect with `border_color`, inner rect with `fill_color`.
    pub fn paint(&self, scene: &mut SceneBuilder, rect: RectF, fill_color: Color, z_index: u32) {
        // Outer rect (border)
        scene.push_rounded_rect(rect, self.color, self.radius, z_index);

        // Inner rect (fill) - inset by thickness
        let inner_rect = RectF::new(
            rect.x + self.thickness,
            rect.y + self.thickness,
            (rect.width - 2.0 * self.thickness).max(0.0),
            (rect.height - 2.0 * self.thickness).max(0.0),
        );
        let inner_radius = (self.radius - self.inset_radius_delta).max(0.0);
        scene.push_rounded_rect(inner_rect, fill_color, inner_radius, z_index + 1);
    }
}

// ============================================================================
// FocusStyle: Keyboard focus indicator
// ============================================================================

/// Focus ring decoration at LAYER_FOCUS.
///
/// Rendering: stroke-only border rect at z=LAYER_FOCUS.
/// Must render above content but below scrollbars.
#[derive(Debug, Clone, Copy)]
pub struct FocusStyle {
    /// Focus ring thickness
    pub thickness: f32,
    /// Focus ring color
    pub color: Color,
    /// Corner radius (matches widget radius)
    pub radius: f32,
}

impl FocusStyle {
    pub fn new(thickness: f32, color: Color, radius: f32) -> Self {
        Self {
            thickness,
            color,
            radius,
        }
    }

    /// Render focus ring using stroke-only border rect.
    ///
    /// Always renders at LAYER_FOCUS regardless of caller's z-index.
    pub fn paint(&self, scene: &mut SceneBuilder, rect: RectF) {
        scene.push_border_rect(
            rect,
            Color::TRANSPARENT,
            self.color,
            self.thickness,
            LAYER_FOCUS,
        );
    }
}

// ============================================================================
// HoverStyle: Animated hover overlay
// ============================================================================

/// Hover overlay decoration using premultiplied alpha.
///
/// Rendering: white overlay with alpha derived from animation value.
/// Uses quadratic ramp: `alpha = t² × max_alpha`.
#[derive(Debug, Clone, Copy)]
pub struct HoverStyle {
    /// Maximum alpha at full hover (0.0-1.0)
    pub max_alpha: f32,
    /// Corner radius (matches widget radius)
    pub radius: f32,
}

impl HoverStyle {
    pub fn new(max_alpha: f32, radius: f32) -> Self {
        Self { max_alpha, radius }
    }

    /// Render hover overlay with given animation value.
    ///
    /// `hover_t`: Animation value [0.0, 1.0] from hover animation.
    /// Uses quadratic ramp and premultiplied white.
    pub fn paint(&self, scene: &mut SceneBuilder, rect: RectF, hover_t: f32, z_index: u32) {
        if hover_t <= 0.001 {
            return;
        }

        // Quadratic ramp for faster visual response
        let a = hover_t * hover_t * self.max_alpha;
        // Premultiplied white overlay
        let overlay_color = Color::premul(a, a, a, a);

        scene.push_rounded_rect(rect, overlay_color, self.radius, z_index);
    }
}

// ============================================================================
// DecorationStack: Ordered application of style primitives
// ============================================================================

/// Ordered decoration application.
///
/// Fixed order (widgets may omit but not reorder):
/// 1. Background
/// 2. BorderStyle
/// 3. HoverStyle
/// 4. FocusStyle
///
/// This struct holds optional style references; widgets call `paint()` with
/// runtime state flags to apply decorations in correct order.
#[derive(Debug, Clone, Copy)]
pub struct DecorationStack {
    /// Background color
    pub background: Color,
    /// Background corner radius
    pub radius: f32,
    /// Optional border style
    pub border: Option<BorderStyle>,
    /// Optional focus style
    pub focus: Option<FocusStyle>,
    /// Optional hover style
    pub hover: Option<HoverStyle>,
}

/// Runtime state flags for decoration painting
#[derive(Debug, Clone, Copy, Default)]
pub struct DecorationState {
    /// Whether widget has keyboard focus
    pub focused: bool,
    /// Hover animation value [0.0, 1.0]
    pub hover_t: f32,
    /// Whether hover overlay should be drawn (false when pressed)
    pub draw_hover: bool,
}

impl DecorationStack {
    /// Create a minimal decoration stack with just background
    pub fn background(color: Color, radius: f32) -> Self {
        Self {
            background: color,
            radius,
            border: None,
            focus: None,
            hover: None,
        }
    }

    /// Add border style
    pub fn with_border(mut self, border: BorderStyle) -> Self {
        self.border = Some(border);
        self
    }

    /// Add focus style
    pub fn with_focus(mut self, focus: FocusStyle) -> Self {
        self.focus = Some(focus);
        self
    }

    /// Add hover style
    pub fn with_hover(mut self, hover: HoverStyle) -> Self {
        self.hover = Some(hover);
        self
    }

    /// Paint all decorations in correct order.
    ///
    /// Order: Background (z) → Border (z) → Hover (z+1) → Focus (LAYER_FOCUS)
    ///
    /// INVARIANT: This ordering is FIXED. Widgets may omit layers but CANNOT
    /// reorder them. Any violation breaks visual equivalence guarantees.
    pub fn paint(
        &self,
        scene: &mut SceneBuilder,
        rect: RectF,
        state: DecorationState,
        base_z: u32,
    ) {
        // ORDERING INVARIANT: These steps MUST execute in this exact sequence.
        // Do NOT add conditional reordering logic.

        // 1. Background
        if let Some(border) = &self.border {
            // Use border's 2-rect technique
            border.paint(scene, rect, self.background, base_z);
        } else {
            // Simple background rect
            scene.push_rounded_rect(rect, self.background, self.radius, base_z);
        }

        // 2. Hover overlay (above background, below focus)
        if state.draw_hover {
            if let Some(hover) = &self.hover {
                hover.paint(scene, rect, state.hover_t, base_z + 1);
            }
        }

        // 3. Focus ring (always at LAYER_FOCUS)
        if state.focused {
            if let Some(focus) = &self.focus {
                focus.paint(scene, rect);
            }
        }
    }
}

// ============================================================================
// StyleSpec: Theme-level style defaults
// ============================================================================

/// Theme-level style defaults.
///
/// Holds default BorderStyle, FocusStyle, HoverStyle values derived from
/// current hardcoded widget values. Widgets can use these directly or
/// override per-instance.
///
/// INTENTIONALLY INCOMPLETE (RFC-HAL-096A scope lock):
/// - No shadows
/// - No gradients
/// - No strokes beyond rect primitives
/// - Depth is color-only, per RFC
///
/// Do NOT add new knobs (elevation, shadow, multi-layer borders) until
/// this system proves itself on Button → Checkbox → TextField → List.
#[derive(Debug, Clone, Copy)]
pub struct StyleSpec {
    /// Default focus ring style (extracted from Button: 1.5px, borders.focus)
    pub focus: FocusStyleDefaults,
    /// Default hover overlay style (extracted from Button: 0.20 max alpha)
    pub hover: HoverStyleDefaults,
}

/// Focus style defaults (color comes from theme.colors.borders.focus at runtime)
#[derive(Debug, Clone, Copy)]
pub struct FocusStyleDefaults {
    /// Focus ring thickness (Button: 1.5)
    pub thickness: f32,
}

/// Hover style defaults
#[derive(Debug, Clone, Copy)]
pub struct HoverStyleDefaults {
    /// Maximum hover overlay alpha (Button: 0.20)
    pub max_alpha: f32,
}

impl Default for StyleSpec {
    fn default() -> Self {
        Self {
            focus: FocusStyleDefaults {
                thickness: 1.5, // From Button paint()
            },
            hover: HoverStyleDefaults {
                max_alpha: 0.20, // From Button paint(): hover_alpha * hover_alpha * 0.20
            },
        }
    }
}
