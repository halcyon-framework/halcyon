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
pub mod grid;
pub mod probe;
pub mod series;
pub mod transform;
pub mod view_state;

pub use axis::{Axis, AxisKind, ScalePolicy};
pub use axis_authority::AxisAuthority;
pub use probe::Probe;
pub use series::Series;
pub use series::SeriesInteraction;
pub use series::bar::{BarPoint, BarSeries, BarStyle};
pub use series::candle::{CandleSeries, RenderCandle};
pub use series::line::{LinePoint, LineSeries, LineStyle};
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

/// Configuration for axis label rendering.
#[derive(Clone)]
pub struct LabelConfig {
    /// Font size for labels (logical pixels). Default 11.0.
    pub font_size: f32,
    /// Target tick count for Y axis. Default 4.
    pub y_tick_count: usize,
    /// Target tick count for X axis. Default 6.
    pub x_tick_count: usize,
    /// Custom formatter for Y axis values. None = default format_value.
    pub y_formatter: Option<Arc<dyn Fn(f64) -> String + Send + Sync>>,
    /// Custom formatter for X axis values. None = default format_value.
    pub x_formatter: Option<Arc<dyn Fn(f64) -> String + Send + Sync>>,
    /// Label text color.
    pub color: crate::core::paint::Color,
    /// Label background color.
    pub bg_color: crate::core::paint::Color,
}

impl Default for LabelConfig {
    fn default() -> Self {
        Self {
            font_size: 11.0,
            y_tick_count: 4,
            x_tick_count: 6,
            y_formatter: None,
            x_formatter: None,
            color: crate::core::paint::Color::from_linear(0.8, 0.8, 0.8, 0.9),
            bg_color: crate::core::paint::Color::from_linear(0.1, 0.1, 0.1, 0.7),
        }
    }
}

/// RFC-HAL-296 §7.1.1: World-coordinate range from a drag-select gesture.
#[derive(Debug, Clone)]
pub struct RangeSelection {
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
}

/// RFC-HAL-296 §7.1.2: Hit on a specific data point within a Series.
pub struct ObjectHit {
    /// Index of the series in the Plot's series list.
    pub series_index: usize,
    /// Series-specific hit data (candle index, point index, etc.).
    pub hit: Box<dyn std::any::Any>,
    /// World coordinates of the hit point.
    pub world_x: f64,
    pub world_y: f64,
}

/// RFC-HAL-296 §7.3: Selection/interaction event emitted by Plot.
pub enum PlotSelectionEvent {
    /// Object clicked/selected.
    ObjectSelected(ObjectHit),
    /// Range selection completed.
    RangeSelected(RangeSelection),
    /// All selections cleared.
    SelectionCleared,
    /// Series point drag in progress. Emitted on each Move during drag.
    SeriesDrag {
        series_index: usize,
        point_data: Box<dyn std::any::Any>,
        world_x: f64,
        world_y: f64,
    },
    /// Series point drag completed. Emitted on Up.
    SeriesDragEnd {
        series_index: usize,
        point_data: Box<dyn std::any::Any>,
        world_x: f64,
        world_y: f64,
    },
}

/// Active series drag tracking.
struct SeriesDragState {
    series_index: usize,
    _initial_hit_x: f32,
    _initial_hit_y: f32,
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

    // Box zoom (right-click drag)
    box_zoom_active: bool,
    box_zoom_start: Option<(f32, f32)>,

    // Initial X span for double-click reset
    initial_x_span: f64,

    // Selection
    pending_events: Vec<PlotSelectionEvent>,
    object_selection: Vec<ObjectHit>,
    /// Anchor position for click-vs-drag disambiguation.
    primary_down_pos: Option<(f32, f32)>,
    /// Whether Shift was held on Primary Down.
    primary_down_shift: bool,
    /// True once pointer has moved > 5px from primary_down_pos.
    drag_threshold_exceeded: bool,
    /// Active series drag state.
    series_drag: Option<SeriesDragState>,

    // GPU resources (set via with_gpu_resources)
    gpu: Option<GpuResources>,

    // Crosshair + box selection
    crosshair_pos: Option<(f32, f32)>,
    box_selection: Option<(f32, f32, f32, f32)>,
    crosshair_pipeline: Option<wgpu::RenderPipeline>,
    crosshair_uniform_buffer: Option<wgpu::Buffer>,
    crosshair_bind_group: Option<wgpu::BindGroup>,
    crosshair_buffer: Option<wgpu::Buffer>,

    // Offscreen texture (single — shared queue serializes GPU work)
    texture_id: u64,
    offscreen_texture: Option<wgpu::Texture>,
    texture_width: u32,
    texture_height: u32,
    gpu_initialized: bool,

    /// Axis label configuration. None = labels disabled.
    label_config: Option<LabelConfig>,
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
            box_zoom_active: false,
            box_zoom_start: None,
            initial_x_span: 0.0,
            pending_events: Vec::new(),
            object_selection: Vec::new(),
            primary_down_pos: None,
            primary_down_shift: false,
            drag_threshold_exceeded: false,
            series_drag: None,
            crosshair_pos: None,
            box_selection: None,
            crosshair_pipeline: None,
            crosshair_uniform_buffer: None,
            crosshair_bind_group: None,
            crosshair_buffer: None,
            gpu: None,
            texture_id: id.raw(),
            offscreen_texture: None,
            texture_width: 0,
            texture_height: 0,
            gpu_initialized: false,
            label_config: Some(LabelConfig::default()),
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
        self.initial_x_span = view_state.x_span();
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
            renderer.register_image_from_view_nearest(self.texture_id, view);
        }
    }

    /// Set crosshair position in screen-space pixels (within the
    /// offscreen texture). None = crosshair hidden.
    pub fn set_crosshair(&mut self, pos: Option<(f32, f32)>) {
        self.crosshair_pos = pos;
    }

    /// Set box selection rectangle in screen-space pixels.
    /// None = no box selection visible.
    pub fn set_box_selection(&mut self, sel: Option<(f32, f32, f32, f32)>) {
        self.box_selection = sel;
    }

    /// Set axis label configuration. None disables labels entirely.
    pub fn with_label_config(mut self, config: Option<LabelConfig>) -> Self {
        self.label_config = config;
        self
    }

    /// Disable axis labels.
    pub fn without_labels(mut self) -> Self {
        self.label_config = None;
        self
    }

    /// Auto-scale Y axis to fit visible data across all series.
    ///
    /// Queries each series for its Y range in the current X viewport,
    /// takes the union, and fits ViewState Y to that range.
    pub fn auto_scale_y(&mut self, padding: f64) {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        let mut found = false;

        for series in &self.series {
            if !series.contributes_to_y_autoscale() {
                continue;
            }
            if let Some((s_lo, s_hi)) =
                series.data_y_range(self.view_state.x_min, self.view_state.x_max)
            {
                lo = lo.min(s_lo);
                hi = hi.max(s_hi);
                found = true;
            }
        }

        if found {
            self.view_state.fit_y_to_range(lo, hi, padding);
        }
    }

    /// RFC-HAL-296 §7.3: Take pending selection events (drains queue).
    pub fn take_selection_events(&mut self) -> Vec<PlotSelectionEvent> {
        std::mem::take(&mut self.pending_events)
    }

    /// RFC-HAL-296 §7.3: Current object selection set.
    pub fn selection(&self) -> &[ObjectHit] {
        &self.object_selection
    }

    /// RFC-HAL-296 §7.3: Clear all selections.
    pub fn clear_selection(&mut self) {
        if !self.object_selection.is_empty() {
            self.object_selection.clear();
            self.pending_events
                .push(PlotSelectionEvent::SelectionCleared);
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

        // Crosshair overlay pipeline
        let crosshair_shader = gpu
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Plot Crosshair Shader"),
                source: wgpu::ShaderSource::Wgsl(
                    crate::plot::series::candle::OVERLAY_SHADER.into(),
                ),
            });

        use wgpu::util::DeviceExt;

        let ch_uniform_data = [width as f32, height as f32];
        let ch_uniform_buffer = gpu
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Plot Crosshair Uniforms"),
                contents: bytemuck::cast_slice(&ch_uniform_data),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });

        let ch_bgl = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Plot Crosshair BGL"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let ch_bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Plot Crosshair BG"),
            layout: &ch_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: ch_uniform_buffer.as_entire_binding(),
            }],
        });

        let ch_pipeline_layout =
            gpu.device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("Plot Crosshair Pipeline Layout"),
                    bind_group_layouts: &[&ch_bgl],
                    push_constant_ranges: &[],
                });

        use crate::plot::series::candle::Vertex as OverlayVertex;

        let ch_pipeline = gpu
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Plot Crosshair Pipeline"),
                layout: Some(&ch_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &crosshair_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[OverlayVertex::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &crosshair_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: gpu.format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

        self.crosshair_pipeline = Some(ch_pipeline);
        self.crosshair_uniform_buffer = Some(ch_uniform_buffer);
        self.crosshair_bind_group = Some(ch_bind_group);

        // Clone Arc before gpu borrow ends
        let pending = gpu.pending_registrations.clone();

        self.gpu_initialized = true;

        // Queue texture registration for the frame loop to drain
        if let Some(tex) = &self.offscreen_texture {
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            if let Ok(mut queue) = pending.lock() {
                queue.push(crate::renderer::wgpu_renderer::PendingImageRegistration {
                    texture_id: self.texture_id,
                    view,
                    nearest: true,
                });
            }
        }

        // Render first frame so texture isn't blank
        self.render_to_texture();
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

        // Suppress stale local crosshair if another Plot owns the probe
        let local_crosshair_suppressed = if let Some(ref probe_arc) = self.probe {
            if let Ok(probe) = probe_arc.lock() {
                probe.is_active() && !probe.is_from(self.id)
            } else {
                false
            }
        } else {
            false
        };

        // Build crosshair vertices and upload buffer BEFORE render pass
        let crosshair_vertex_count = if !local_crosshair_suppressed {
            if let Some((cx, cy)) = self.crosshair_pos {
                let sf = self.gpu.as_ref().map(|g| g.scale_factor).unwrap_or(1.0);
                let cx = cx * sf;
                let cy = cy * sf;
                if self.crosshair_pipeline.is_some() {
                    use crate::plot::series::candle::Vertex as OV;
                    let w = self.texture_width as f32;
                    let h = self.texture_height as f32;
                    let lw = 1.0_f32;
                    let color = [0.8_f32, 0.8, 0.8, 0.7];

                    let verts = [
                        // Horizontal line
                        OV {
                            position: [0.0, cy - lw * 0.5],
                            color,
                        },
                        OV {
                            position: [w, cy - lw * 0.5],
                            color,
                        },
                        OV {
                            position: [0.0, cy + lw * 0.5],
                            color,
                        },
                        OV {
                            position: [0.0, cy + lw * 0.5],
                            color,
                        },
                        OV {
                            position: [w, cy - lw * 0.5],
                            color,
                        },
                        OV {
                            position: [w, cy + lw * 0.5],
                            color,
                        },
                        // Vertical line
                        OV {
                            position: [cx - lw * 0.5, 0.0],
                            color,
                        },
                        OV {
                            position: [cx + lw * 0.5, 0.0],
                            color,
                        },
                        OV {
                            position: [cx - lw * 0.5, h],
                            color,
                        },
                        OV {
                            position: [cx - lw * 0.5, h],
                            color,
                        },
                        OV {
                            position: [cx + lw * 0.5, 0.0],
                            color,
                        },
                        OV {
                            position: [cx + lw * 0.5, h],
                            color,
                        },
                    ];

                    let ch_data = bytemuck::cast_slice(&verts);
                    let needed = ch_data.len() as u64;
                    match &self.crosshair_buffer {
                        Some(buf) if buf.size() >= needed => {
                            gpu.queue.write_buffer(buf, 0, ch_data);
                        }
                        _ => {
                            use wgpu::util::DeviceExt;
                            self.crosshair_buffer = Some(gpu.device.create_buffer_init(
                                &wgpu::util::BufferInitDescriptor {
                                    label: Some("Plot Crosshair Buffer"),
                                    contents: ch_data,
                                    usage: wgpu::BufferUsages::VERTEX
                                        | wgpu::BufferUsages::COPY_DST,
                                },
                            ));
                        }
                    }

                    // Update crosshair uniforms
                    if let Some(ref buf) = self.crosshair_uniform_buffer {
                        let data = [w, h];
                        gpu.queue.write_buffer(buf, 0, bytemuck::cast_slice(&data));
                    }

                    12u32
                } else {
                    0
                }
            } else {
                0
            }
        } else {
            0
        };

        // Synced crosshair from shared Probe (other Plots)
        // Only draws vertical line at the Probe's world X position.
        // Self-suppressed: if this Plot is the source, skip.
        let synced_crosshair_count = if let Some(ref probe_arc) = self.probe {
            if let Ok(probe) = probe_arc.lock() {
                if probe.is_active() && !probe.is_from(self.id) {
                    if let Some(world_x) = probe.x {
                        let w = self.texture_width as f32;
                        let h = self.texture_height as f32;
                        let transform = Transform::from_view_state(&self.view_state, w, h);
                        let px = transform.x_to_px(world_x);

                        if px >= 0.0 && px <= w {
                            use crate::plot::series::candle::Vertex as OV;
                            let lw = 1.0_f32;
                            let color = [0.5_f32, 0.5, 0.5, 0.5];

                            let verts = [
                                OV {
                                    position: [px - lw * 0.5, 0.0],
                                    color,
                                },
                                OV {
                                    position: [px + lw * 0.5, 0.0],
                                    color,
                                },
                                OV {
                                    position: [px - lw * 0.5, h],
                                    color,
                                },
                                OV {
                                    position: [px - lw * 0.5, h],
                                    color,
                                },
                                OV {
                                    position: [px + lw * 0.5, 0.0],
                                    color,
                                },
                                OV {
                                    position: [px + lw * 0.5, h],
                                    color,
                                },
                            ];

                            let data = bytemuck::cast_slice(&verts);
                            use wgpu::util::DeviceExt;
                            Some((
                                gpu.device
                                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                                        label: Some("Plot Synced Crosshair"),
                                        contents: data,
                                        usage: wgpu::BufferUsages::VERTEX,
                                    }),
                                6u32,
                            ))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        // Build box selection vertices (4 edges × 6 vertices = 24)
        let box_vertex_count = if let Some((bx1, by1, bx2, by2)) = self.box_selection {
            let sf = self.gpu.as_ref().map(|g| g.scale_factor).unwrap_or(1.0);
            let bx1 = bx1 * sf;
            let by1 = by1 * sf;
            let bx2 = bx2 * sf;
            let by2 = by2 * sf;
            if self.crosshair_pipeline.is_some() {
                use crate::plot::series::candle::Vertex as OV;
                let lw = 2.0_f32;
                let color = [0.2_f32, 0.5, 1.0, 0.5];

                let left = bx1.min(bx2);
                let right = bx1.max(bx2);
                let top = by1.min(by2);
                let bottom = by1.max(by2);

                let mut verts = Vec::with_capacity(24);
                // Top edge (horizontal)
                verts.push(OV {
                    position: [left, top - lw * 0.5],
                    color,
                });
                verts.push(OV {
                    position: [right, top - lw * 0.5],
                    color,
                });
                verts.push(OV {
                    position: [left, top + lw * 0.5],
                    color,
                });
                verts.push(OV {
                    position: [left, top + lw * 0.5],
                    color,
                });
                verts.push(OV {
                    position: [right, top - lw * 0.5],
                    color,
                });
                verts.push(OV {
                    position: [right, top + lw * 0.5],
                    color,
                });
                // Bottom edge (horizontal)
                verts.push(OV {
                    position: [left, bottom - lw * 0.5],
                    color,
                });
                verts.push(OV {
                    position: [right, bottom - lw * 0.5],
                    color,
                });
                verts.push(OV {
                    position: [left, bottom + lw * 0.5],
                    color,
                });
                verts.push(OV {
                    position: [left, bottom + lw * 0.5],
                    color,
                });
                verts.push(OV {
                    position: [right, bottom - lw * 0.5],
                    color,
                });
                verts.push(OV {
                    position: [right, bottom + lw * 0.5],
                    color,
                });
                // Left edge (vertical)
                verts.push(OV {
                    position: [left - lw * 0.5, top],
                    color,
                });
                verts.push(OV {
                    position: [left + lw * 0.5, top],
                    color,
                });
                verts.push(OV {
                    position: [left - lw * 0.5, bottom],
                    color,
                });
                verts.push(OV {
                    position: [left - lw * 0.5, bottom],
                    color,
                });
                verts.push(OV {
                    position: [left + lw * 0.5, top],
                    color,
                });
                verts.push(OV {
                    position: [left + lw * 0.5, bottom],
                    color,
                });
                // Right edge (vertical)
                verts.push(OV {
                    position: [right - lw * 0.5, top],
                    color,
                });
                verts.push(OV {
                    position: [right + lw * 0.5, top],
                    color,
                });
                verts.push(OV {
                    position: [right - lw * 0.5, bottom],
                    color,
                });
                verts.push(OV {
                    position: [right - lw * 0.5, bottom],
                    color,
                });
                verts.push(OV {
                    position: [right + lw * 0.5, top],
                    color,
                });
                verts.push(OV {
                    position: [right + lw * 0.5, bottom],
                    color,
                });

                // Reuse crosshair buffer logic — append after crosshair data
                // For simplicity, use a separate buffer path via the crosshair buffer
                // by building combined vertices
                let ch_data = bytemuck::cast_slice(&verts);
                let needed = ch_data.len() as u64;

                // Use a dedicated section of the crosshair buffer or create new
                // For now, write box verts right after crosshair verts in the same buffer
                // Actually, simpler: just extend crosshair buffer approach
                // We'll draw box selection in a separate draw call after crosshair

                // Store box verts temporarily — we'll use the crosshair pipeline
                // Just need the buffer. Reuse crosshair_buffer by making it larger.
                // Simplest: grow the crosshair buffer to hold both.

                // Actually, let's just append to the existing crosshair buffer approach.
                // The crosshair buffer already has 12 verts. We'll make it hold 12+24=36.
                // But the crosshair_buffer was already written above. Let's use a second
                // small buffer allocation via queue. Given we already have the pipeline,
                // just create a temp buffer for box selection.
                // Cleanest: store in crosshair_buffer with offset.

                // Simplest pragmatic approach: overwrite crosshair_buffer with combined data
                // since both use the same pipeline and bind group.
                // But that would break the crosshair draw. Let's just do two draws.

                // Actually: just queue.write_buffer the box verts into a portion of
                // crosshair_buffer after the crosshair verts. But the buffer may not
                // be big enough. Let's just use a simple approach: build one combined
                // vertex array for all overlay draws (crosshair + box) and upload once.

                // This is getting complex. Simplest: create the buffer fresh each frame
                // (box selection is transient, not worth optimizing).
                use wgpu::util::DeviceExt;
                let box_buf = gpu
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("Plot Box Selection Buffer"),
                        contents: ch_data,
                        usage: wgpu::BufferUsages::VERTEX,
                    });
                // Store temporarily — we can't store on self because of borrow issues.
                // Instead, return the buffer from this block.
                // Actually... let's just store it and draw it.
                // We need to pass it to the render pass. Use a local variable.

                // Return the buffer + count from this block
                Some((box_buf, 24u32))
            } else {
                None
            }
        } else {
            None
        };

        // Build selection highlight overlay vertices
        let selection_highlight =
            if !self.object_selection.is_empty() && self.crosshair_pipeline.is_some() {
                use crate::plot::series::candle::Vertex as OV;

                let sf = self.gpu.as_ref().map(|g| g.scale_factor).unwrap_or(1.0);
                let w = self.texture_width as f32;
                let h = self.texture_height as f32;
                let phys_transform = Transform::from_view_state(&self.view_state, w, h);

                let mut verts: Vec<OV> = Vec::new();

                for sel in &self.object_selection {
                    if sel.series_index >= self.series.len() {
                        continue;
                    }
                    if let Some(rect) = self.series[sel.series_index]
                        .selection_rect(sel.hit.as_ref(), &phys_transform)
                    {
                        let (x1, y1, x2, y2) = (rect[0], rect[1], rect[2], rect[3]);

                        // Outer glow: 4px wide, dim amber, low alpha
                        let glow_w = 4.0_f32;
                        let glow_color = [1.0_f32, 0.85, 0.3, 0.15];
                        // Top
                        verts.push(OV {
                            position: [x1 - glow_w, y1 - glow_w],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x2 + glow_w, y1 - glow_w],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x1 - glow_w, y1],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x1 - glow_w, y1],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x2 + glow_w, y1 - glow_w],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x2 + glow_w, y1],
                            color: glow_color,
                        });
                        // Bottom
                        verts.push(OV {
                            position: [x1 - glow_w, y2],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x2 + glow_w, y2],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x1 - glow_w, y2 + glow_w],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x1 - glow_w, y2 + glow_w],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x2 + glow_w, y2],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x2 + glow_w, y2 + glow_w],
                            color: glow_color,
                        });
                        // Left
                        verts.push(OV {
                            position: [x1 - glow_w, y1],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x1, y1],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x1 - glow_w, y2],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x1 - glow_w, y2],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x1, y1],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x1, y2],
                            color: glow_color,
                        });
                        // Right
                        verts.push(OV {
                            position: [x2, y1],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x2 + glow_w, y1],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x2, y2],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x2, y2],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x2 + glow_w, y1],
                            color: glow_color,
                        });
                        verts.push(OV {
                            position: [x2 + glow_w, y2],
                            color: glow_color,
                        });

                        // Inner border: 1.5px wide, brighter amber
                        let bw = 1.5_f32;
                        let border_color = [1.0_f32, 0.85, 0.3, 0.6];
                        // Top
                        verts.push(OV {
                            position: [x1, y1],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x2, y1],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x1, y1 + bw],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x1, y1 + bw],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x2, y1],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x2, y1 + bw],
                            color: border_color,
                        });
                        // Bottom
                        verts.push(OV {
                            position: [x1, y2 - bw],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x2, y2 - bw],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x1, y2],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x1, y2],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x2, y2 - bw],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x2, y2],
                            color: border_color,
                        });
                        // Left
                        verts.push(OV {
                            position: [x1, y1 + bw],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x1 + bw, y1 + bw],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x1, y2 - bw],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x1, y2 - bw],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x1 + bw, y1 + bw],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x1 + bw, y2 - bw],
                            color: border_color,
                        });
                        // Right
                        verts.push(OV {
                            position: [x2 - bw, y1 + bw],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x2, y1 + bw],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x2 - bw, y2 - bw],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x2 - bw, y2 - bw],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x2, y1 + bw],
                            color: border_color,
                        });
                        verts.push(OV {
                            position: [x2, y2 - bw],
                            color: border_color,
                        });
                    }
                }

                if !verts.is_empty() {
                    let data = bytemuck::cast_slice(&verts);
                    use wgpu::util::DeviceExt;
                    Some((
                        gpu.device
                            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                                label: Some("Plot Selection Highlight"),
                                contents: data,
                                usage: wgpu::BufferUsages::VERTEX,
                            }),
                        verts.len() as u32,
                    ))
                } else {
                    None
                }
            } else {
                None
            };

        // Build grid line vertices
        let grid_buffer = {
            let grid_verts = grid::build_grid_vertices(
                &transform,
                self.texture_width as f32,
                self.texture_height as f32,
                6,
                4,
            );
            if !grid_verts.is_empty() {
                let data = bytemuck::cast_slice(&grid_verts);
                use wgpu::util::DeviceExt;
                Some((
                    gpu.device
                        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("Plot Grid Buffer"),
                            contents: data,
                            usage: wgpu::BufferUsages::VERTEX,
                        }),
                    grid_verts.len() as u32,
                ))
            } else {
                None
            }
        };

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
                            r: 0.0,
                            g: 0.0,
                            b: 0.0,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });

            // Draw grid lines behind data
            if let Some((ref buf, count)) = grid_buffer {
                if let (Some(pipeline), Some(bind_group)) =
                    (&self.crosshair_pipeline, &self.crosshair_bind_group)
                {
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, bind_group, &[]);
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..count, 0..1);
                }
            }

            for &idx in &order {
                self.series[idx].render(&mut pass, viewport);
            }

            // Draw selection highlight
            if let Some((ref sel_buf, sel_count)) = selection_highlight {
                if let (Some(pipeline), Some(bind_group)) =
                    (&self.crosshair_pipeline, &self.crosshair_bind_group)
                {
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, bind_group, &[]);
                    pass.set_vertex_buffer(0, sel_buf.slice(..));
                    pass.draw(0..sel_count, 0..1);
                }
            }

            // Render crosshair on top of series
            if crosshair_vertex_count > 0 {
                if let (Some(pipeline), Some(bind_group), Some(buf)) = (
                    &self.crosshair_pipeline,
                    &self.crosshair_bind_group,
                    &self.crosshair_buffer,
                ) {
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, bind_group, &[]);
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..crosshair_vertex_count, 0..1);
                }
            }

            // Draw synced crosshair (from shared Probe)
            if let Some((ref sync_buf, sync_count)) = synced_crosshair_count {
                if let (Some(pipeline), Some(bind_group)) =
                    (&self.crosshair_pipeline, &self.crosshair_bind_group)
                {
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, bind_group, &[]);
                    pass.set_vertex_buffer(0, sync_buf.slice(..));
                    pass.draw(0..sync_count, 0..1);
                }
            }

            // Render box selection outline
            if let Some((ref box_buf, box_count)) = box_vertex_count {
                if let (Some(pipeline), Some(bind_group)) =
                    (&self.crosshair_pipeline, &self.crosshair_bind_group)
                {
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, bind_group, &[]);
                    pass.set_vertex_buffer(0, box_buf.slice(..));
                    pass.draw(0..box_count, 0..1);
                }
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
        let x_changed = if let Some(ref authority) = self.shared_x {
            if let Ok(auth) = authority.lock() {
                if auth.generation() != self.cached_x_generation {
                    let (min, max) = auth.range();
                    self.view_state.x_min = min;
                    self.view_state.x_max = max;
                    self.cached_x_generation = auth.generation();
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };
        if x_changed {
            self.auto_scale_y(0.05);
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
    fn paint_axis_labels(&self, cx: &mut PaintContext, rect: RectF) {
        use crate::core::paint::LAYER_CONTENT;
        use crate::plot::grid::{calculate_ticks, format_value};

        let config = match &self.label_config {
            Some(c) => c,
            None => return,
        };

        let font_size = config.font_size;
        let label_color = config.color;
        let bg_color = config.bg_color;
        let padding = 4.0_f32;
        let bg_layer: u32 = LAYER_CONTENT + 1;

        let transform = Transform::from_view_state(&self.view_state, rect.width, rect.height);

        // Y-axis labels (right edge)
        let y_ticks = calculate_ticks(
            self.view_state.y_min,
            self.view_state.y_max,
            config.y_tick_count,
        );
        for &tick in &y_ticks {
            let py = transform.y_to_px(tick);

            let text = match &config.y_formatter {
                Some(f) => f(tick),
                None => format_value(tick),
            };
            let (text_w, _) = cx.text_engine.measure(&text, font_size);
            let metrics = cx.text_engine.metrics(&text, font_size);
            let text_h = metrics.line_height;

            // Vertically centered on tick, clamped to rect bounds
            let label_y = (rect.y + py - text_h * 0.5)
                .max(rect.y)
                .min(rect.y + rect.height - text_h);

            if label_y < rect.y || label_y + text_h > rect.y + rect.height {
                continue;
            }

            let label_x = rect.x + rect.width - text_w - padding;

            cx.scene.push_rect(
                RectF::new(label_x - padding * 0.5, label_y, text_w + padding, text_h),
                bg_color,
                bg_layer,
                None,
            );

            let run = cx.text_engine.shape(&text, font_size);
            cx.text_engine
                .draw(&run, label_x, label_y, label_color, cx.scene);
        }

        // X-axis labels (bottom edge)
        let x_ticks = calculate_ticks(
            self.view_state.x_min,
            self.view_state.x_max,
            config.x_tick_count,
        );
        for &tick in &x_ticks {
            let px = transform.x_to_px(tick);

            let text = match &config.x_formatter {
                Some(f) => f(tick),
                None => format_value(tick),
            };
            let (text_w, _) = cx.text_engine.measure(&text, font_size);
            let metrics = cx.text_engine.metrics(&text, font_size);
            let text_h = metrics.line_height;

            // Centered on tick, clamped to rect bounds
            let label_x = (rect.x + px - text_w * 0.5)
                .max(rect.x)
                .min(rect.x + rect.width - text_w);

            if label_x < rect.x || label_x + text_w > rect.x + rect.width {
                continue;
            }

            let label_y = rect.y + rect.height - text_h - padding;

            cx.scene.push_rect(
                RectF::new(label_x - padding * 0.5, label_y, text_w + padding, text_h),
                bg_color,
                bg_layer,
                None,
            );

            let run = cx.text_engine.shape(&text, font_size);
            cx.text_engine
                .draw(&run, label_x, label_y, label_color, cx.scene);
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
        // Sync shared axis authorities every frame (receives pushes from other Plots)
        self.sync_from_authorities();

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

        let scale = self.gpu.as_ref().map(|g| g.scale_factor).unwrap_or(1.0);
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

        if self.label_config.is_some() && rect.width > 0.0 && rect.height > 0.0 {
            self.paint_axis_labels(cx, rect);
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
                        if !inside {
                            return false;
                        }

                        match pe.button {
                            Some(PointerButton::Primary) => {
                                // Record anchor — don't commit to any mode yet.
                                // Move decides: pan or range-select (if Shift).
                                // Up without movement = click → hit-test.
                                self.primary_down_pos = Some((lx, ly));
                                self.primary_down_shift = pe.modifiers.shift;
                                self.drag_threshold_exceeded = false;
                                self.in_capture = true;
                                cx.capture_pointer(PointerButton::Primary);
                                cx.request_focus();
                                true
                            }
                            Some(PointerButton::Secondary) => {
                                // Start box zoom — capture to receive
                                // Move/Up events during right-drag
                                self.box_zoom_active = true;
                                self.box_zoom_start = Some((lx, ly));
                                cx.capture_pointer(PointerButton::Secondary);
                                true
                            }
                            _ => false,
                        }
                    }

                    PointerEventKind::Move => {
                        // Update crosshair
                        if inside {
                            self.crosshair_pos = Some((lx, ly));
                        } else if !self.is_dragging && !self.box_zoom_active {
                            self.crosshair_pos = None;
                        }

                        // Update box selection visual
                        if self.box_zoom_active {
                            if let Some((sx, sy)) = self.box_zoom_start {
                                self.box_selection = Some((sx, sy, lx, ly));
                            }
                        }

                        // Primary drag: click-vs-drag disambiguation
                        if let Some((ax, ay)) = self.primary_down_pos {
                            if !self.drag_threshold_exceeded {
                                let dist = ((lx - ax).powi(2) + (ly - ay).powi(2)).sqrt();
                                if dist >= 5.0 {
                                    self.drag_threshold_exceeded = true;
                                    if self.primary_down_shift {
                                        self.box_selection = Some((ax, ay, lx, ly));
                                    } else {
                                        // Check if down is on a selected Draggable point
                                        let mut started_series_drag = false;
                                        if !self.object_selection.is_empty() {
                                            let w = self.layout_rect.width;
                                            let h = self.layout_rect.height;
                                            if w > 0.0 && h > 0.0 {
                                                let transform = Transform::from_view_state(
                                                    &self.view_state,
                                                    w,
                                                    h,
                                                );
                                                let sel = &self.object_selection[0];
                                                let idx = sel.series_index;
                                                if idx < self.series.len()
                                                    && self.series[idx].interaction()
                                                        == series::SeriesInteraction::Draggable
                                                {
                                                    if self.series[idx]
                                                        .hit_test(ax, ay, &transform)
                                                        .is_some()
                                                    {
                                                        self.series_drag = Some(SeriesDragState {
                                                            series_index: idx,
                                                            _initial_hit_x: ax,
                                                            _initial_hit_y: ay,
                                                        });
                                                        started_series_drag = true;
                                                    }
                                                }
                                            }
                                        }
                                        if !started_series_drag {
                                            self.is_dragging = true;
                                            self.drag_prev_pos = Some((ax, ay));
                                        }
                                    }
                                }
                            }

                            if self.drag_threshold_exceeded {
                                if self.primary_down_shift {
                                    self.box_selection = Some((ax, ay, lx, ly));
                                } else if let Some(ref drag) = self.series_drag {
                                    // Series drag: emit world coordinates
                                    let w = self.layout_rect.width;
                                    let h = self.layout_rect.height;
                                    if w > 0.0 && h > 0.0 {
                                        let transform =
                                            Transform::from_view_state(&self.view_state, w, h);
                                        let world_x = transform.px_to_x(lx);
                                        let world_y = transform.px_to_y(ly);
                                        let idx = drag.series_index;
                                        if let Some(point_data) = self.series[idx].hit_test(
                                            drag._initial_hit_x,
                                            drag._initial_hit_y,
                                            &transform,
                                        ) {
                                            self.pending_events.push(
                                                PlotSelectionEvent::SeriesDrag {
                                                    series_index: idx,
                                                    point_data,
                                                    world_x,
                                                    world_y,
                                                },
                                            );
                                        }
                                    }
                                } else if self.is_dragging {
                                    if let Some((prev_x, _)) = self.drag_prev_pos {
                                        let w = self.layout_rect.width;
                                        if w > 0.0 {
                                            let dx = lx - prev_x;
                                            if dx.abs() > 0.0 {
                                                let prev_x_min = self.view_state.x_min;
                                                let world_dx = -(dx as f64 / w as f64)
                                                    * self.view_state.x_span();
                                                self.view_state.pan(world_dx, 0.0);
                                                self.constrain_to_bounds();
                                                if self.view_state.x_min != prev_x_min {
                                                    self.auto_scale_y(0.05);
                                                }
                                                self.push_to_authorities();
                                            }
                                        }
                                    }
                                    self.drag_prev_pos = Some((lx, ly));
                                }
                            }

                            true
                        } else if self.box_zoom_active {
                            true
                        } else if inside {
                            self.update_probe(lx, ly);
                            true
                        } else {
                            false
                        }
                    }

                    PointerEventKind::Up => match pe.button {
                        Some(PointerButton::Primary) => {
                            if self.primary_down_pos.is_some() {
                                let mut handled_as_drag = false;

                                if self.drag_threshold_exceeded {
                                    if self.primary_down_shift {
                                        // Shift+drag: emit range selection if box large enough
                                        if let Some((bx1, by1, bx2, by2)) = self.box_selection {
                                            let bw = (bx2 - bx1).abs();
                                            let bh = (by2 - by1).abs();
                                            if bw >= 20.0 && bh >= 20.0 {
                                                let w = self.layout_rect.width;
                                                let h = self.layout_rect.height;
                                                let transform = Transform::from_view_state(
                                                    &self.view_state,
                                                    w,
                                                    h,
                                                );
                                                let x1 = transform.px_to_x(bx1.min(bx2));
                                                let x2 = transform.px_to_x(bx1.max(bx2));
                                                let y_top = transform.px_to_y(by1.min(by2));
                                                let y_bot = transform.px_to_y(by1.max(by2));
                                                self.pending_events.push(
                                                    PlotSelectionEvent::RangeSelected(
                                                        RangeSelection {
                                                            x_min: x1,
                                                            x_max: x2,
                                                            y_min: y_bot,
                                                            y_max: y_top,
                                                        },
                                                    ),
                                                );
                                                handled_as_drag = true;
                                            }
                                            // else: box too small → fall through to click
                                        }
                                        self.box_selection = None;
                                    } else if let Some(drag) = self.series_drag.take() {
                                        // Series drag completed
                                        let w = self.layout_rect.width;
                                        let h = self.layout_rect.height;
                                        if w > 0.0 && h > 0.0 {
                                            let transform =
                                                Transform::from_view_state(&self.view_state, w, h);
                                            let world_x = transform.px_to_x(lx);
                                            let world_y = transform.px_to_y(ly);
                                            if let Some(point_data) = self.series[drag.series_index]
                                                .hit_test(
                                                    drag._initial_hit_x,
                                                    drag._initial_hit_y,
                                                    &transform,
                                                )
                                            {
                                                self.pending_events.push(
                                                    PlotSelectionEvent::SeriesDragEnd {
                                                        series_index: drag.series_index,
                                                        point_data,
                                                        world_x,
                                                        world_y,
                                                    },
                                                );
                                            }
                                        }
                                        handled_as_drag = true;
                                    } else {
                                        // Pan completed
                                        self.is_dragging = false;
                                        self.drag_prev_pos = None;
                                        handled_as_drag = true;
                                    }
                                }

                                // Click handler: no drag, OR Shift+drag with box too small
                                if !handled_as_drag {
                                    let (cx_pos, cy_pos) = self.primary_down_pos.unwrap();
                                    let w = self.layout_rect.width;
                                    let h = self.layout_rect.height;
                                    let mut clicked = false;

                                    if w > 0.0 && h > 0.0 {
                                        let transform =
                                            Transform::from_view_state(&self.view_state, w, h);

                                        let mut indices: Vec<usize> =
                                            (0..self.series.len()).collect();
                                        indices.sort_by(|&a, &b| {
                                            self.series[b].z_order().cmp(&self.series[a].z_order())
                                        });

                                        for &idx in &indices {
                                            if self.series[idx].interaction()
                                                == series::SeriesInteraction::None
                                            {
                                                continue;
                                            }
                                            if let Some(hit) = self.series[idx]
                                                .hit_test(cx_pos, cy_pos, &transform)
                                            {
                                                let world_x = transform.px_to_x(cx_pos);
                                                let world_y = transform.px_to_y(cy_pos);

                                                if !self.primary_down_shift {
                                                    self.object_selection.clear();
                                                }

                                                if let Some(hit2) = self.series[idx]
                                                    .hit_test(cx_pos, cy_pos, &transform)
                                                {
                                                    self.object_selection.push(ObjectHit {
                                                        series_index: idx,
                                                        hit: hit2,
                                                        world_x,
                                                        world_y,
                                                    });
                                                }

                                                self.pending_events.push(
                                                    PlotSelectionEvent::ObjectSelected(ObjectHit {
                                                        series_index: idx,
                                                        hit,
                                                        world_x,
                                                        world_y,
                                                    }),
                                                );

                                                clicked = true;
                                                break;
                                            }
                                        }
                                    }

                                    if !clicked
                                        && !self.primary_down_shift
                                        && !self.object_selection.is_empty()
                                    {
                                        self.object_selection.clear();
                                        self.pending_events
                                            .push(PlotSelectionEvent::SelectionCleared);
                                    }
                                }

                                // Reset all primary state
                                self.primary_down_pos = None;
                                self.primary_down_shift = false;
                                self.drag_threshold_exceeded = false;
                                self.in_capture = false;
                                cx.release_pointer();
                                true
                            } else {
                                false
                            }
                        }
                        Some(PointerButton::Secondary) => {
                            if self.box_zoom_active {
                                if let Some((sx, sy)) = self.box_zoom_start {
                                    let bw = (lx - sx).abs();
                                    let bh = (ly - sy).abs();

                                    if bw >= 10.0 && bh >= 10.0 {
                                        let tw = self.layout_rect.width;
                                        let th = self.layout_rect.height;
                                        let transform =
                                            Transform::from_view_state(&self.view_state, tw, th);
                                        let x1 = transform.px_to_x(sx.min(lx));
                                        let x2 = transform.px_to_x(sx.max(lx));
                                        let y_top = transform.px_to_y(sy.min(ly));
                                        let y_bot = transform.px_to_y(sy.max(ly));

                                        self.view_state.x_min = x1;
                                        self.view_state.x_max = x2;
                                        self.view_state.y_min = y_bot;
                                        self.view_state.y_max = y_top;
                                        self.constrain_to_bounds();
                                        self.push_to_authorities();
                                    }
                                }
                                self.box_zoom_active = false;
                                self.box_zoom_start = None;
                                self.box_selection = None;
                                cx.release_pointer();
                                true
                            } else {
                                false
                            }
                        }
                        _ => false,
                    },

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
                        self.auto_scale_y(0.05);
                        self.push_to_authorities();
                        true
                    }

                    PointerEventKind::DoubleClick => {
                        if !inside {
                            return false;
                        }

                        // Reset to LATEST candles (tail of dataset)
                        if let Some(x_max) = self.data_bounds.x_max {
                            let span = self.initial_x_span;
                            self.view_state.x_min = x_max - span;
                            self.view_state.x_max = x_max;
                            self.auto_scale_y(0.05);
                            self.constrain_to_bounds();
                            self.push_to_authorities();
                        }
                        true
                    }

                    _ => false,
                }
            }
            Event::Key(ke) => {
                if ke.key_code == crate::core::event::KeyCode::Escape && ke.is_down {
                    if !self.object_selection.is_empty() {
                        self.object_selection.clear();
                        self.pending_events
                            .push(PlotSelectionEvent::SelectionCleared);
                        return true;
                    }
                    false
                } else {
                    false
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
        self.crosshair_pos = None;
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
