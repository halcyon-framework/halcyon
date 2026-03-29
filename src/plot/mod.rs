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

pub use axis::{Axis, AxisKind, ScalePolicy};
pub use axis_authority::AxisAuthority;
pub use probe::Probe;
pub use series::Series;
pub use series::candle::{CandleSeries, RenderCandle};
pub use transform::Transform;
pub use view_state::ViewState;

use crate::core::event::{Event, EventPhase, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::renderer::wgpu_renderer::GpuResources;
use crate::utils::id::WidgetInternalId;
use series::PhysicalRect;
use std::sync::{Arc, Mutex};

/// RFC-HAL-296: Optional bounds that constrain panning and zooming.
///
/// Prevents scrolling into empty space beyond the data range.
/// Each bound is optional — None means unconstrained on that edge.
#[derive(Debug, Clone, Default)]
pub struct DataBounds {
    /// Minimum X the viewport can reach. None = unconstrained.
    pub x_min: Option<f64>,
    /// Maximum X the viewport can reach. None = unconstrained.
    pub x_max: Option<f64>,
    /// Minimum Y the viewport can reach (e.g., 0.0 for prices). None = unconstrained.
    pub y_min: Option<f64>,
    /// Maximum Y the viewport can reach. None = unconstrained.
    pub y_max: Option<f64>,
}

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

    // Pan/zoom constraints
    data_bounds: DataBounds,

    // Data visualization
    series: Vec<Box<dyn Series>>,

    // Widget state
    focused: bool,
    in_capture: bool,

    // Interaction state
    is_dragging: bool,
    drag_prev_pos: Option<(f32, f32)>,
    layout_rect: RectF,

    // GPU resources (set via with_gpu_resources)
    gpu: Option<GpuResources>,

    // Offscreen texture (single — shared queue serializes GPU work)
    texture_id: u64,
    offscreen_texture: Option<wgpu::Texture>,
    texture_width: u32,
    texture_height: u32,
    gpu_initialized: bool,
}

impl Plot {
    /// Create a new Plot with default axes (linear X, linear Y).
    pub fn new() -> Self {
        let id = WidgetInternalId::new();
        Self {
            id,
            x_axis: Axis::new(AxisKind::Linear),
            y_axis: Axis::new(AxisKind::Linear),
            view_state: ViewState::new(0.0, 1.0, 0.0, 1.0),
            shared_x: None,
            shared_y: None,
            cached_x_generation: 0,
            cached_y_generation: 0,
            probe: None,
            cached_probe_generation: 0,
            data_bounds: DataBounds::default(),
            series: Vec::new(),
            focused: false,
            in_capture: false,
            is_dragging: false,
            drag_prev_pos: None,
            layout_rect: RectF::new(0.0, 0.0, 0.0, 0.0),
            gpu: None,
            texture_id: id.raw(),
            offscreen_texture: None,
            texture_width: 0,
            texture_height: 0,
            gpu_initialized: false,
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

    pub fn with_gpu_resources(mut self, gpu: GpuResources) -> Self {
        self.gpu = Some(gpu);
        self
    }

    /// Get the texture ID for this Plot. The consumer must register
    /// the offscreen texture with WgpuRenderer using this ID.
    pub fn texture_id(&self) -> u64 {
        self.texture_id
    }

    /// Get a reference to the offscreen texture for registration.
    pub fn offscreen_texture(&self) -> Option<&wgpu::Texture> {
        self.offscreen_texture.as_ref()
    }

    /// Initialize GPU resources manually.
    ///
    /// Called automatically by layout() in the Widget framework.
    /// Call manually for low-level (non-Widget) usage.
    /// `width` and `height` are in physical pixels.
    pub fn init_rendering(&mut self, width: u32, height: u32) {
        self.init_gpu(width, height);
    }

    /// Render all series to the offscreen texture.
    ///
    /// Called automatically by update() in the Widget framework.
    /// Call manually for low-level (non-Widget) usage.
    pub fn render(&mut self) {
        self.render_to_texture();
    }

    /// Register this Plot's offscreen texture with a WgpuRenderer.
    ///
    /// Must be called after init_rendering(). Creates a TextureView
    /// from the offscreen texture and registers it for image display.
    /// The Plot retains ownership of the texture.
    pub fn register_texture(&self, renderer: &mut crate::renderer::wgpu_renderer::WgpuRenderer) {
        if let Some(tex) = &self.offscreen_texture {
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            renderer.register_image_from_view(self.texture_id, view);
        }
    }

    /// Set data bounds to constrain panning.
    ///
    /// Prevents scrolling past the edge of data into empty space.
    pub fn with_data_bounds(mut self, bounds: DataBounds) -> Self {
        self.data_bounds = bounds;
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

    fn init_gpu(&mut self, width: u32, height: u32) {
        let gpu = match &self.gpu {
            Some(g) => g,
            None => return,
        };

        let create_tex = |label| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: gpu.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };

        self.offscreen_texture = Some(create_tex("Plot Offscreen Texture"));
        self.texture_width = width;
        self.texture_height = height;

        for series in &mut self.series {
            series.init(&gpu.device, &gpu.queue, gpu.format);
        }

        self.gpu_initialized = true;
    }

    fn render_to_texture(&mut self) {
        let gpu = match &self.gpu {
            Some(g) => g.clone(),
            None => return,
        };
        let tex = match &self.offscreen_texture {
            Some(t) => t,
            None => return,
        };

        let viewport = PhysicalRect {
            x: 0,
            y: 0,
            width: self.texture_width,
            height: self.texture_height,
        };

        let transform = Transform::from_view_state(
            &self.view_state,
            self.texture_width as f32,
            self.texture_height as f32,
        );

        // Prepare all series
        for series in &mut self.series {
            series.prepare(&gpu.device, &gpu.queue, &transform, viewport);
        }

        // Collect indices sorted by z_order
        let mut order: Vec<usize> = (0..self.series.len()).collect();
        order.sort_by_key(|&i| self.series[i].z_order());

        // Create render pass on offscreen texture
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Plot Encoder"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Plot Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.1,
                            g: 0.1,
                            b: 0.12,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });

            for &idx in &order {
                self.series[idx].render(&mut pass, viewport);
            }
        }

        gpu.queue.submit(std::iter::once(encoder.finish()));
    }

    /// Constrain view state to data bounds.
    ///
    /// Called after pan/zoom operations. Clamps viewport ranges to
    /// prevent scrolling past data boundaries.
    fn constrain_to_bounds(&mut self) {
        let vs = &mut self.view_state;
        let bounds = &self.data_bounds;

        if let Some(x_min) = bounds.x_min {
            if vs.x_min < x_min {
                let shift = x_min - vs.x_min;
                vs.x_min += shift;
                vs.x_max += shift;
            }
        }
        if let Some(x_max) = bounds.x_max {
            if vs.x_max > x_max {
                let shift = vs.x_max - x_max;
                vs.x_min -= shift;
                vs.x_max -= shift;
            }
        }
        if let Some(y_min) = bounds.y_min {
            if vs.y_min < y_min {
                let shift = y_min - vs.y_min;
                vs.y_min += shift;
                vs.y_max += shift;
            }
        }
        if let Some(y_max) = bounds.y_max {
            if vs.y_max > y_max {
                let shift = vs.y_max - y_max;
                vs.y_min -= shift;
                vs.y_max -= shift;
            }
        }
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

    /// Push current view state to shared axis authorities.
    ///
    /// Called after pan/zoom. Updates the shared authority so other
    /// Plots reading the same authority see the change.
    fn push_to_authorities(&self) {
        if let Some(ref authority) = self.shared_x {
            if let Ok(mut auth) = authority.lock() {
                auth.set_range(self.view_state.x_min, self.view_state.x_max);
            }
        }
        if let Some(ref authority) = self.shared_y {
            if let Ok(mut auth) = authority.lock() {
                auth.set_range(self.view_state.y_min, self.view_state.y_max);
            }
        }
    }

    /// Update the shared Probe with world coordinates from a local pixel position.
    fn update_probe(&self, local_x: f32, local_y: f32) {
        if let Some(ref probe) = self.probe {
            let w = self.layout_rect.width;
            let h = self.layout_rect.height;
            if w > 0.0 && h > 0.0 {
                let transform = Transform::from_view_state(&self.view_state, w, h);
                let world_x = transform.px_to_x(local_x);
                let world_y = transform.px_to_y(local_y);
                if let Ok(mut p) = probe.lock() {
                    p.set(Some(world_x), Some(world_y), self.id);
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
    fn update(&mut self, _dt: f32) {
        if self.gpu_initialized {
            self.render_to_texture();
        }
    }

    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        self.sync_from_authorities();

        let size = Size::new(constraints.max_width, constraints.max_height);
        self.layout_rect = RectF::new(0.0, 0.0, size.width, size.height);

        // Use 1.0 as default scale factor — proper DPR plumbing is a future task
        let scale = 1.0_f32;
        let pw = (size.width * scale) as u32;
        let ph = (size.height * scale) as u32;

        if !self.gpu_initialized && self.gpu.is_some() && pw > 0 && ph > 0 {
            self.init_gpu(pw, ph);
        } else if self.gpu_initialized
            && (pw != self.texture_width || ph != self.texture_height)
            && pw > 0
            && ph > 0
        {
            self.init_gpu(pw, ph);
        }

        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if self.offscreen_texture.is_some() {
            cx.scene.push_image(
                rect,
                self.texture_id,
                RectF::new(0.0, 0.0, 1.0, 1.0),
                crate::core::paint::Color::WHITE,
                crate::core::paint::LAYER_CONTENT,
                None,
            );
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                let (lx, ly) = pe.local_pos;
                let inside = lx >= 0.0
                    && lx <= self.layout_rect.width
                    && ly >= 0.0
                    && ly <= self.layout_rect.height;

                match pe.kind {
                    PointerEventKind::Down => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        if inside {
                            self.is_dragging = true;
                            self.drag_prev_pos = Some((lx, ly));
                            self.in_capture = true;
                            cx.capture_pointer(PointerButton::Primary);
                            cx.request_focus();
                            true
                        } else {
                            false
                        }
                    }

                    PointerEventKind::Move => {
                        if self.is_dragging {
                            if let Some((prev_x, prev_y)) = self.drag_prev_pos {
                                let w = self.layout_rect.width;
                                let h = self.layout_rect.height;
                                if w > 0.0 && h > 0.0 {
                                    let dx = lx - prev_x;
                                    let dy = ly - prev_y;

                                    let world_dx =
                                        -(dx as f64 / w as f64) * self.view_state.x_span();
                                    let world_dy =
                                        (dy as f64 / h as f64) * self.view_state.y_span();

                                    self.view_state.pan(world_dx, world_dy);
                                    self.constrain_to_bounds();
                                    self.push_to_authorities();
                                }
                            }
                            self.drag_prev_pos = Some((lx, ly));
                            true
                        } else if inside {
                            self.update_probe(lx, ly);
                            true
                        } else {
                            false
                        }
                    }

                    PointerEventKind::Up => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        if self.is_dragging {
                            self.is_dragging = false;
                            self.drag_prev_pos = None;
                            self.in_capture = false;
                            true
                        } else {
                            false
                        }
                    }

                    PointerEventKind::Scroll {
                        delta_x: _,
                        delta_y,
                    } => {
                        if !inside {
                            return false;
                        }

                        let w = self.layout_rect.width;
                        let h = self.layout_rect.height;
                        if w <= 0.0 || h <= 0.0 {
                            return false;
                        }

                        let transform = Transform::from_view_state(&self.view_state, w, h);
                        let center_x = transform.px_to_x(lx);
                        let center_y = transform.px_to_y(ly);

                        let factor = if delta_y > 0.0 { 1.2 } else { 0.8 };
                        self.view_state.zoom(factor, center_x, center_y);
                        self.constrain_to_bounds();
                        self.push_to_authorities();
                        true
                    }

                    _ => false,
                }
            }
            _ => false,
        }
    }

    fn wants_scroll(&self) -> bool {
        true
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
        if let Some(ref probe) = self.probe {
            if let Ok(mut p) = probe.lock() {
                p.clear();
            }
        }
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
        self.gpu_initialized && !self.series.is_empty()
    }
}
