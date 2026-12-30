//! Miniature display of caller-supplied samples through an ordinary filled Path.
//!
//! The path enters the parent's scene; this owner creates no dedicated Sparkline
//! GPU pipeline or offscreen surface. Normal scene rendering can still allocate,
//! tessellate and execute on the GPU. SPEC-HAL-308 remains Draft design context:
//! its line-only, single-sample and centered-constant-data proposals are not
//! implemented by this source. The widget has no input, focus or event behavior.
//! The separate LineChart, LinePresentation and AxisLabels implement adopted
//! HAL-308A without changing that legacy Sparkline contract.
//!
//! Sampled lines and axes compose independently of an application or clock:
//!
//! ```
//! use halcyon::widgets::sparkline::{AxisCaption, AxisLabels, LineChart, LinePresentation, LineSeries, SeriesStyle};
//! let samples = LineSeries::new(vec![(1000.0, 4.0), (1000.2, 6.0), (1002.0, 5.0)])?;
//! let presentation = LinePresentation::new(samples, SeriesStyle::default())?;
//! let chart = LineChart::new(presentation.clone());
//! let axis = AxisLabels::new(vec![AxisCaption::new(0.0, "Begin"), AxisCaption::new(1.0, "End")])?;
//! // A CellPainter uses the same presentation.paint(cx, allocated_cell, layer).
//! # let _ = (chart, axis);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::Color,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    renderer::path::Path,
    utils::id::WidgetInternalId,
};

mod axis;
mod sampled;

#[cfg(test)]
mod tests;

pub use axis::{AxisCaption, AxisLabels};
pub use sampled::{LineChart, LinePresentation, LineSeries, SeriesError, SeriesInk, SeriesReference, SeriesStyle};

/// Raw display inputs owned by a [`Sparkline`], without validation.
///
/// Defaults are 60×16 logical units, neutral theme progress ink, `fill = true` and
/// `live = false`. Layout returns the configured dimensions directly rather
/// than enforcing the parent's constraints.
pub struct SparklineConfig {
    /// Raw configured width in logical units; defaults to 60.
    pub width: f32,

    /// Raw configured height in logical units; defaults to 16.
    pub height: f32,

    /// Filled-path color override. `None`, the default, resolves the theme's
    /// neutral progress extent at paint time, retaining an authored primary
    /// accent. Gauge color overrides do not affect this series.
    pub color: Option<Color>,

    /// Stored fill preference, defaulting to true. Paint currently does not read
    /// this field: either value produces the same filled-area path, not a
    /// line-only rendering mode.
    pub fill: bool,

    /// Request ordinary continuous frames through `needs_animation`; defaults
    /// to false. This does not sample, subscribe to or update application data.
    pub live: bool,
}

impl Default for SparklineConfig {
    fn default() -> Self {
        Self {
            width:  60.0,
            height: 16.0,
            color:  None,
            fill:   true,
            live:   false,
        }
    }
}

/// Noninteractive miniature chart owning its samples in their supplied order.
///
/// Fewer than two samples paint nothing. Ordinary finite data is scaled over its
/// min/max range; constant finite data maps to the bottom baseline under the
/// current unit-denominator fallback. Samples are not validated or filtered for
/// nonfinite values. Paint always submits a filled path, irrespective of
/// [`SparklineConfig::fill`], and the widget is neither focusable nor hit-testable.
pub struct Sparkline {
    /// Stable identity allocated by construction, including `Default`.
    id: WidgetInternalId,

    /// Owned raw dimensions, color and stored display preferences.
    config: SparklineConfig,

    /// Owned samples moved in by the caller, without sorting or resampling.
    data: Vec<f64>,
}

impl Sparkline {
    /// Create a fresh identity, default configuration and an empty sample vector.
    pub fn new() -> Self {
        Self {
            id:     WidgetInternalId::new(),
            config: SparklineConfig::default(),
            data:   Vec::new(),
        }
    }

    /// Replace the raw configuration while preserving all current samples.
    /// This does not independently invalidate layout or schedule a frame.
    pub fn with_config(mut self, config: SparklineConfig) -> Self {
        self.config = config;
        self
    }

    /// Replace the owned sample vector as supplied, without sorting, validation,
    /// sampling or callbacks. This does not independently schedule a frame.
    pub fn with_data(mut self, data: Vec<f64>) -> Self {
        self.data = data;
        self
    }

    /// Replace the owned samples in their supplied order. No validation,
    /// resampling, callbacks or independent tree/frame scheduling is performed.
    pub fn set_data(&mut self, data: Vec<f64>) {
        self.data = data;
    }
}

impl Default for Sparkline {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for Sparkline {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Sparkline {
    fn layout(&mut self, _cx: &mut LayoutContext, _constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(Size::new(self.config.width, self.config.height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if self.data.len() < 2 {
            return; // The current path requires at least two samples.
        }

        let w = rect.width;
        let h = rect.height;
        let count = self.data.len();

        // Auto-scale Y (INV-308-1)
        let min = self.data.iter().cloned().fold(f64::INFINITY, f64::min);
        let max = self.data.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let range = if (max - min).abs() < f64::EPSILON {
            1.0 // Constant finite samples remain at the bottom baseline.
        } else {
            max - min
        };

        // Larger finite values map to smaller Y; X preserves sample order.
        let to_y = |v: f64| -> f32 { rect.y + h - ((v - min) / range) as f32 * h };
        let to_x = |i: usize| -> f32 { rect.x + (i as f32 / (count - 1) as f32) * w };

        // Build filled path: bottom-left → data points → bottom-right → close
        let mut path = Path::new();
        path.move_to(rect.x, rect.y + h); // bottom-left

        for i in 0..count {
            path.line_to(to_x(i), to_y(self.data[i]));
        }

        path.line_to(rect.x + w, rect.y + h); // bottom-right
        path.close();

        // INV-012-INSTRUMENTS: authored series color wins over the quiet stock extent.
        let color = self.config.color.unwrap_or(cx.theme.progress_colors().0);

        // SPEC-HAL-308 INV-308-3 (draft) emits a path into the parent's scene.
        cx.scene.push_path(path, color, 2, None);
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn focusable(&self) -> bool {
        false // INV-308-0
    }

    fn hit_testable(&self) -> bool {
        false // INV-308-0
    }

    fn needs_animation(&self) -> bool {
        self.config.live
    }

    fn debug_type_name(&self) -> &'static str {
        "Sparkline"
    }
}
