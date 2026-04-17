// SPEC-HAL-296: Plot Transform
//
// Bidirectional mapping between world-space and screen-space.
// Created fresh each frame from ViewState. Never mutated directly.
// All coordinate math stays in f64 until the final f32 pixel cast.

use super::view_state::ViewState;

/// SPEC-HAL-296: Ephemeral world ↔ screen transform.
///
/// INV-296-TR1: Normalizes relative distances, not absolute values.
/// INV-296-TR2: Created from ViewState each frame. Never stored across frames.
#[derive(Debug, Clone, PartialEq)]
pub struct Transform {
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
    pub width_px: f32,
    pub height_px: f32,
}

impl Transform {
    /// Create Transform from ViewState and viewport dimensions (physical pixels).
    pub fn from_view_state(vs: &ViewState, width_px: f32, height_px: f32) -> Self {
        Self {
            x_min: vs.x_min,
            x_max: vs.x_max,
            y_min: vs.y_min,
            y_max: vs.y_max,
            width_px,
            height_px,
        }
    }

    /// World X → screen pixel. f64 math until final f32 cast.
    #[inline]
    pub fn x_to_px(&self, x: f64) -> f32 {
        let span = self.x_max - self.x_min;
        let normalized = (x - self.x_min) / span;
        (normalized * self.width_px as f64) as f32
    }

    /// World Y → screen pixel. Inverted (Y=0 at top). f64 math until f32.
    ///
    /// INV-296-TR1: (y - y_min) / (y_max - y_min) in f64, then * height, then f32.
    #[inline]
    pub fn y_to_px(&self, y: f64) -> f32 {
        let span = self.y_max - self.y_min;
        let normalized = (y - self.y_min) / span;
        ((1.0 - normalized) * self.height_px as f64) as f32
    }

    /// Screen pixel → world X. Returns f64.
    #[inline]
    pub fn px_to_x(&self, px: f32) -> f64 {
        let normalized = (px / self.width_px) as f64;
        let span = self.x_max - self.x_min;
        self.x_min + normalized * span
    }

    /// Screen pixel → world Y. Returns f64. Inverted (Y=0 at top).
    #[inline]
    pub fn px_to_y(&self, py: f32) -> f64 {
        let normalized = 1.0 - (py / self.height_px) as f64;
        let span = self.y_max - self.y_min;
        self.y_min + normalized * span
    }

    /// X-axis span in world units.
    #[inline]
    pub fn x_span(&self) -> f64 {
        self.x_max - self.x_min
    }

    /// Y-axis span in world units.
    #[inline]
    pub fn y_span(&self) -> f64 {
        self.y_max - self.y_min
    }
}
