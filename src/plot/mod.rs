// RFC-HAL-296: Plot — Coordinate-Authority Rendering System
//
// Plot is a coordinate-authority rendering surface. It owns a 2D coordinate
// system (X × Y), renders data series through its own GPU pipeline via an
// offscreen texture, supports pan/zoom/interaction, and can share axes with
// other Plots for synchronized views.
//
// This module is a peer to core/, widgets/, renderer/ — not inside widgets/.

pub mod axis;
pub mod axis_authority;
pub mod probe;
pub mod series;
pub mod transform;
pub mod view_state;

pub use axis::{Axis, AxisKind};
pub use axis_authority::AxisAuthority;
pub use probe::Probe;
pub use series::Series;
pub use transform::Transform;
pub use view_state::ViewState;

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use std::sync::{Arc, Mutex};

/// RFC-HAL-296: Coordinate-authority rendering surface.
///
/// A Plot owns a 2D coordinate system, renders data series to an offscreen
/// texture, and displays the result as an image quad in Halcyon's scene graph.
///
/// Each axis can optionally be shared with other Plots via AxisAuthority.
/// A shared Probe enables cross-widget coordinate feedback (hover chart →
/// order book highlights level).
pub struct Plot {
    id: WidgetInternalId,

    // Coordinate system
    x_axis: Axis,
    y_axis: Axis,
    view_state: ViewState,

    // Shared axis authorities (either, both, or neither)
    shared_x: Option<Arc<Mutex<AxisAuthority>>>,
    shared_y: Option<Arc<Mutex<AxisAuthority>>>,
    cached_x_generation: u64,
    cached_y_generation: u64,

    // Cross-widget coordinate probe
    probe: Option<Arc<Mutex<Probe>>>,
    cached_probe_generation: u64,

    // Data visualization
    series: Vec<Box<dyn Series>>,

    // Widget state
    focused: bool,
    in_capture: bool,
}

impl Plot {
    /// Create a new Plot with default axes (linear X, linear Y).
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            x_axis: Axis::new(AxisKind::Linear),
            y_axis: Axis::new(AxisKind::Linear),
            view_state: ViewState::new(0.0, 1.0, 0.0, 1.0),
            shared_x: None,
            shared_y: None,
            cached_x_generation: 0,
            cached_y_generation: 0,
            probe: None,
            cached_probe_generation: 0,
            series: Vec::new(),
            focused: false,
            in_capture: false,
        }
    }

    /// Set the X axis configuration.
    pub fn x_axis(mut self, axis: Axis) -> Self {
        self.x_axis = axis;
        self
    }

    /// Set the Y axis configuration.
    pub fn y_axis(mut self, axis: Axis) -> Self {
        self.y_axis = axis;
        self
    }

    /// Set the initial view state (coordinate ranges).
    pub fn with_view_state(mut self, view_state: ViewState) -> Self {
        self.view_state = view_state;
        self
    }

    /// Share the X axis with other Plots via an AxisAuthority.
    pub fn with_shared_x(mut self, authority: Arc<Mutex<AxisAuthority>>) -> Self {
        self.shared_x = Some(authority);
        self
    }

    /// Share the Y axis with other Plots via an AxisAuthority.
    pub fn with_shared_y(mut self, authority: Arc<Mutex<AxisAuthority>>) -> Self {
        self.shared_y = Some(authority);
        self
    }

    /// Share a coordinate probe for cross-widget hover feedback.
    pub fn with_probe(mut self, probe: Arc<Mutex<Probe>>) -> Self {
        self.probe = Some(probe);
        self
    }

    /// Add a data visualization series.
    pub fn add_series(mut self, series: Box<dyn Series>) -> Self {
        self.series.push(series);
        self
    }

    /// Get the current view state.
    pub fn view_state(&self) -> &ViewState {
        &self.view_state
    }

    /// Get a mutable reference to the view state.
    pub fn view_state_mut(&mut self) -> &mut ViewState {
        &mut self.view_state
    }

    /// Sync view state from shared axis authorities.
    ///
    /// Called at the start of each frame. If a shared authority has been
    /// updated (generation changed), the corresponding axis range in
    /// ViewState is updated to match.
    fn sync_from_authorities(&mut self) {
        if let Some(ref authority) = self.shared_x {
            if let Ok(auth) = authority.lock() {
                if auth.generation() != self.cached_x_generation {
                    let (min, max) = auth.range();
                    self.view_state.x_min = min;
                    self.view_state.x_max = max;
                    self.cached_x_generation = auth.generation();
                }
            }
        }
        if let Some(ref authority) = self.shared_y {
            if let Ok(auth) = authority.lock() {
                if auth.generation() != self.cached_y_generation {
                    let (min, max) = auth.range();
                    self.view_state.y_min = min;
                    self.view_state.y_max = max;
                    self.cached_y_generation = auth.generation();
                }
            }
        }
    }
}

impl WidgetDowncast for Plot {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Plot {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Sync from shared authorities before layout
        self.sync_from_authorities();

        // Accept whatever size the parent gives
        let size = Size::new(constraints.max_width, constraints.max_height);
        LayoutResult::fit(size)
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        // TODO: push offscreen texture as image quad
        // TODO: paint axis labels via PaintSink
        // TODO: paint probe feedback
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn focusable(&self) -> bool {
        true
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "Plot"
    }

    fn needs_animation(&self) -> bool {
        // Will be true when: live data, pan inertia, crosshair, external probe
        false
    }
}
