use halcyon::core::event::{Event, EventPhase, PointerButton, PointerEventKind};
use halcyon::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::renderer::wgpu_renderer::GpuResources;
use halcyon::renderer::{
    CustomRenderActivity, CustomRenderAdmission, CustomRenderParticipant,
    CustomRenderPreparationOutcome, CustomRenderTargetMetrics,
};
use halcyon::three_d::{
    AppearanceMode, AppearanceSourceDescriptor, Context3D, DrawPacketDescriptor, GeometryIndices,
    GeometrySemantics, GeometrySourceDescriptor, LinearVertexColorRgba8, LocalPoint3,
    ModelPlacement3, ModelRevision, Orientation3, OrthographicProjection, PerspectiveProjection,
    PositiveScale3, RasterMode, RenderSnapshot, RenderSnapshotDescriptor, RigidPose3,
    SampleCount3D, Sampler3D, SamplerAddressMode, SamplerFilterMode, Texture3D, TextureCoordinate2,
    TextureFormat3D, ViewDescriptor3, Viewport3D, Viewport3DViewRevision, WorldPoint3,
};

use super::*;

const FAR_UNLIT_SOURCE: &str = r#"
fn halcyon_appearance(
    position_render_relative: vec3<f32>,
    normal_world_interpolated: vec3<f32>,
    view_direction_world: vec3<f32>,
    uv: vec2<f32>,
    vertex_color_linear: vec4<f32>,
    front_facing: bool,
    color_factor_linear: vec4<f32>,
    appearance_texture: texture_2d<f32>,
    appearance_sampler: sampler,
) -> vec3<f32> {
    return vec3<f32>(0.035, 0.16, 0.27);
}
"#;

const FALLBACK_TEXTURE_VERTEX_COLOR_SOURCE: &str = r#"
fn halcyon_appearance(
    position_render_relative: vec3<f32>,
    normal_world_interpolated: vec3<f32>,
    view_direction_world: vec3<f32>,
    uv: vec2<f32>,
    vertex_color_linear: vec4<f32>,
    front_facing: bool,
    color_factor_linear: vec4<f32>,
    appearance_texture: texture_2d<f32>,
    appearance_sampler: sampler,
) -> vec3<f32> {
    let sampled = textureSample(appearance_texture, appearance_sampler, uv);
    return sampled.rgb * vertex_color_linear.rgb * color_factor_linear.rgb;
}
"#;

const ALPHA_MASK_SOURCE: &str = r#"
fn halcyon_appearance(
    position_render_relative: vec3<f32>,
    normal_world_interpolated: vec3<f32>,
    view_direction_world: vec3<f32>,
    uv: vec2<f32>,
    vertex_color_linear: vec4<f32>,
    front_facing: bool,
    color_factor_linear: vec4<f32>,
    appearance_texture: texture_2d<f32>,
    appearance_sampler: sampler,
) -> vec3<f32> {
    if uv.x + uv.y > 1.0 {
        discard;
    }
    return vec3<f32>(1.0, 0.46, 0.055) * color_factor_linear.rgb;
}
"#;

const BACKFACE_PROBE_SOURCE: &str = r#"
fn halcyon_appearance(
    position_render_relative: vec3<f32>,
    normal_world_interpolated: vec3<f32>,
    view_direction_world: vec3<f32>,
    uv: vec2<f32>,
    vertex_color_linear: vec4<f32>,
    front_facing: bool,
    color_factor_linear: vec4<f32>,
    appearance_texture: texture_2d<f32>,
    appearance_sampler: sampler,
) -> vec3<f32> {
    if front_facing {
        return vec3<f32>(0.1, 0.9, 0.8);
    }
    return vec3<f32>(0.95, 0.08, 0.72);
}
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Viewport3DControlState {
    orthographic: bool,
    msaa_4x: bool,
    double_sided: bool,
}

impl Viewport3DControlState {
    fn sample_count(self) -> SampleCount3D {
        if self.msaa_4x {
            SampleCount3D::FOUR
        } else {
            SampleCount3D::ONE
        }
    }
}

pub(super) struct Viewport3DDemo {
    id: WidgetInternalId,
    viewport: Viewport3D,
    context: Arc<Context3D>,
    packet_templates: Vec<DrawPacketDescriptor>,
    snapshot: RenderSnapshot,
    _retained_texture_generation: RenderSnapshot,
    view_revision: Viewport3DViewRevision,
    observed_controls: Viewport3DControlState,
    active_controls: Viewport3DControlState,
    controller_error: Option<String>,
    yaw: f32,
    pitch: f32,
    radius: f64,
    dragging: bool,
    last_pointer: Option<(f32, f32)>,
}

impl Viewport3DDemo {
    fn new(gpu: GpuResources, controls: Viewport3DControlState) -> Result<Self, String> {
        let context = Arc::new(Context3D::new(gpu).map_err(|error| error.to_string())?);
        let scene = build_scene_packets(&context, controls.double_sided)?;
        let packet_templates = scene.packet_templates;
        let snapshot = admit_snapshot(
            &context,
            &packet_templates,
            controls.double_sided,
            ModelRevision::new(2),
        )?;
        let view_revision = Viewport3DViewRevision::new(1);
        let yaw = 0.0;
        let pitch = 0.0;
        let radius = 3.8;
        let view = orbit_view(yaw, pitch, radius, controls.orthographic)?;
        let viewport = Viewport3D::new(
            context.clone(),
            view_revision,
            view,
            snapshot.clone(),
            controls.sample_count(),
        )
        .map_err(|error| error.to_string())?;

        Ok(Self {
            id: WidgetInternalId::new(),
            viewport,
            context,
            packet_templates,
            snapshot,
            _retained_texture_generation: scene.retained_texture_generation,
            view_revision,
            observed_controls: controls,
            active_controls: controls,
            controller_error: None,
            yaw,
            pitch,
            radius,
            dragging: false,
            last_pointer: None,
        })
    }

    fn sync_controls(&mut self, controls: Viewport3DControlState) -> bool {
        if controls == self.observed_controls {
            return false;
        }
        self.observed_controls = controls;

        match self.apply_controls(controls) {
            Ok(()) => self.controller_error = None,
            Err(error) => self.controller_error = Some(error),
        }
        true
    }

    fn apply_controls(&mut self, controls: Viewport3DControlState) -> Result<(), String> {
        let snapshot = if controls.double_sided != self.active_controls.double_sided {
            let revision = self
                .snapshot
                .model_revision()
                .checked_next()
                .map_err(|error| error.to_string())?;
            admit_snapshot(
                &self.context,
                &self.packet_templates,
                controls.double_sided,
                revision,
            )?
        } else {
            self.snapshot.clone()
        };

        let view_revision = if controls.orthographic != self.active_controls.orthographic {
            self.view_revision
                .checked_next()
                .map_err(|error| error.to_string())?
        } else {
            self.view_revision
        };
        let view = orbit_view(self.yaw, self.pitch, self.radius, controls.orthographic)?;

        self.viewport
            .set_request(
                view_revision,
                view,
                snapshot.clone(),
                controls.sample_count(),
            )
            .map_err(|error| error.to_string())?;

        self.snapshot = snapshot;
        self.view_revision = view_revision;
        self.active_controls = controls;
        Ok(())
    }

    fn apply_camera(&mut self) {
        let result = (|| {
            let revision = self
                .view_revision
                .checked_next()
                .map_err(|error| error.to_string())?;
            let view = orbit_view(
                self.yaw,
                self.pitch,
                self.radius,
                self.active_controls.orthographic,
            )?;
            self.viewport
                .set_request(
                    revision,
                    view,
                    self.snapshot.clone(),
                    self.active_controls.sample_count(),
                )
                .map_err(|error| error.to_string())?;
            self.view_revision = revision;
            Ok::<(), String>(())
        })();

        match result {
            Ok(()) => self.controller_error = None,
            Err(error) => self.controller_error = Some(error),
        }
    }

    fn reset_camera(&mut self) {
        self.yaw = 0.0;
        self.pitch = 0.0;
        self.radius = 3.8;
        self.apply_camera();
    }

    fn diagnostics(&self) -> [String; 3] {
        let target_count = self.viewport.target_statuses().len();
        let Some(current) = self.viewport.current_prepared_target() else {
            return [
                "target: waiting for first custom-render preparation".to_string(),
                "requested: —  |  committed: —".to_string(),
                self.controller_status("lifecycle: uninitialized"),
            ];
        };
        let Some(metrics) = current.metrics() else {
            return [
                format!(
                    "target: SurfaceId({}) · metrics unavailable",
                    current.surface_id().raw()
                ),
                "requested: —  |  committed: —".to_string(),
                self.controller_status("lifecycle: target has no prepared metrics"),
            ];
        };

        let (extent, activity) = match metrics.activity {
            CustomRenderActivity::Active {
                physical_render_extent,
                ..
            } => (physical_render_extent, "active"),
            CustomRenderActivity::Inactive => {
                (halcyon::renderer::PhysicalExtent::new(0, 0), "inactive")
            }
        };
        let target = format!(
            "target: SurfaceId({}) · {}x{} px · DPR {:.2} · {} · targets {}",
            current.surface_id().raw(),
            extent.width,
            extent.height,
            metrics.scale_factor,
            activity,
            target_count,
        );

        let status = current.status();

        let requested = status
            .requested()
            .map(tuple_diagnostic)
            .unwrap_or_else(|| "—".to_string());
        let committed = status
            .committed()
            .map(tuple_diagnostic)
            .unwrap_or_else(|| "—".to_string());
        let revisions = format!("requested: {requested}  |  committed: {committed}");
        let lifecycle = if let Some(failure) = status.failure() {
            format!(
                "lifecycle: {:?} · request #{} · {}",
                status.state(),
                failure.request_serial().value(),
                failure.error(),
            )
        } else {
            format!("lifecycle: {:?} · error: none", status.state())
        };

        [target, revisions, self.controller_status(&lifecycle)]
    }

    fn controller_status(&self, lifecycle: &str) -> String {
        match &self.controller_error {
            Some(error) => format!("{lifecycle} · controller: {error}"),
            None => format!("{lifecycle} · controller: ok"),
        }
    }
}

impl WidgetDowncast for Viewport3DDemo {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl CustomRenderParticipant for Viewport3DDemo {
    fn prepare_custom_render(
        &mut self,
        metrics: &CustomRenderTargetMetrics,
    ) -> CustomRenderPreparationOutcome {
        CustomRenderParticipant::prepare_custom_render(&mut self.viewport, metrics)
    }
}

impl Widget for Viewport3DDemo {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        self.viewport.layout(cx, constraints, children)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        self.viewport.paint(cx, rect, children);
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }
        let Event::Pointer(pointer) = event else {
            return false;
        };

        match pointer.kind {
            PointerEventKind::Down if pointer.button == Some(PointerButton::Primary) => {
                self.dragging = true;
                self.last_pointer = Some(pointer.local_pos);
                cx.request_focus();
                cx.capture_pointer(PointerButton::Primary);
                true
            }
            PointerEventKind::DragStart if self.dragging => true,
            PointerEventKind::Move if self.dragging => {
                if let Some(previous) = self.last_pointer.replace(pointer.local_pos) {
                    let dx = pointer.local_pos.0 - previous.0;
                    let dy = pointer.local_pos.1 - previous.1;
                    self.yaw -= dx * 0.008;
                    self.pitch = (self.pitch - dy * 0.008).clamp(-1.2, 1.2);
                    self.apply_camera();
                    cx.invalidate_paint();
                }
                true
            }
            PointerEventKind::Up if pointer.button == Some(PointerButton::Primary) => {
                let was_dragging = self.dragging;
                self.dragging = false;
                self.last_pointer = None;
                cx.release_pointer();
                was_dragging
            }
            PointerEventKind::Scroll { delta_y, .. } if delta_y != 0.0 => {
                let factor = if delta_y > 0.0 { 0.87 } else { 1.15 };
                self.radius = (self.radius * factor).clamp(1.8, 9.0);
                self.apply_camera();
                cx.invalidate_paint();
                true
            }
            PointerEventKind::DoubleClick => {
                self.reset_camera();
                cx.invalidate_paint();
                true
            }
            _ => false,
        }
    }

    fn custom_render_admission(&self) -> Option<&CustomRenderAdmission> {
        self.viewport.custom_render_admission()
    }

    fn custom_render_participant_mut(&mut self) -> Option<&mut dyn CustomRenderParticipant> {
        Some(self)
    }

    fn on_unmount(&mut self) {
        self.dragging = false;
        self.last_pointer = None;
        self.viewport.on_unmount();
    }

    fn on_capture_leave(&mut self, _cx: &mut EventContext) {
        self.dragging = false;
        self.last_pointer = None;
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn focusable(&self) -> bool {
        true
    }

    fn capture_eligible(&self) -> bool {
        true
    }

    fn wants_scroll(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "Viewport3DDemo"
    }
}

impl ShowcaseScreen {
    pub(super) fn build_viewport_3d(&mut self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let outer = cx.tree.add_child(
            parent,
            Box::new(
                Flex::column()
                    .with_spacing(6.0)
                    .with_padding(EdgeInsets::all(8.0)),
            ),
            None,
            0,
        );
        cx.tree.set_flex(outer, FlexParams::flexible(1.0));

        cx.tree.add_child(
            outer,
            Box::new(Label::new(
                "Public Viewport3D pressure test — near mask → vertex color → far unlit plane",
            )),
            None,
            0,
        );
        cx.tree.add_child(
            outer,
            Box::new(
                Label::new("Drag to orbit · wheel to zoom · double-click to reset").with_size(11.0),
            ),
            None,
            1,
        );

        let controls = cx.tree.add_child(
            outer,
            Box::new(
                Flex::row()
                    .with_spacing(18.0)
                    .with_align_items(Alignment::Center),
            ),
            None,
            2,
        );
        let writer = self.binder.writer();
        let mut projection = Switch::on(self.viewport_3d_orthographic).with_label("Orthographic");
        projection.set_binding("viewport_3d_orthographic", writer.clone());
        cx.tree.add_child(controls, Box::new(projection), None, 0);

        let mut msaa = Switch::on(self.viewport_3d_msaa_4x).with_label("4x MSAA");
        msaa.set_binding("viewport_3d_msaa_4x", writer.clone());
        cx.tree.add_child(controls, Box::new(msaa), None, 1);

        let mut double_sided =
            Switch::on(self.viewport_3d_double_sided).with_label("Double-sided probe");
        double_sided.set_binding("viewport_3d_double_sided", writer);
        cx.tree.add_child(controls, Box::new(double_sided), None, 2);

        let underlay = cx
            .tree
            .add_child(outer, Box::new(Panel::new(NodeId(0))), None, 3);
        cx.tree.set_flex(underlay, FlexParams::flexible(1.0));

        let controls = self.viewport_3d_controls();
        let viewport = cx
            .app
            .gpu_resources()
            .cloned()
            .ok_or_else(|| "GpuResources not available".to_string())
            .and_then(|gpu| Viewport3DDemo::new(gpu, controls));

        match viewport {
            Ok(viewport) => {
                let viewport_id = cx.tree.add_child(underlay, Box::new(viewport), None, 0);
                self.viewport_3d_id = Some(viewport_id);
                halcyon::replace_widget!(
                    cx.tree,
                    underlay,
                    Panel::new(viewport_id)
                        .with_padding(0.0)
                        .with_background(Color::from_hex(0x244D63))
                        .with_border(Color::from_hex(0x5C91AC), 1.0)
                        .with_radius(5.0)
                );
            }
            Err(error) => {
                let error_id = cx.tree.add_child(
                    underlay,
                    Box::new(Label::new(format!(
                        "Viewport3D initialization failed: {error}"
                    ))),
                    None,
                    0,
                );
                halcyon::replace_widget!(
                    cx.tree,
                    underlay,
                    Panel::new(error_id)
                        .with_padding(12.0)
                        .with_background(Color::from_hex(0x3C1D24))
                        .with_border(Color::from_hex(0xA9515F), 1.0)
                );
            }
        }

        cx.tree.add_child(
            outer,
            Box::new(
                Label::new(
                    "Public Texture/Sampler generations: live sRGB checker + retained pre-replacement snapshot.",
                )
                .with_size(11.0),
            ),
            None,
            4,
        );
        self.viewport_3d_target_label_id = Some(cx.tree.add_child(
            outer,
            Box::new(
                Label::new("target: waiting for first custom-render preparation").with_size(11.0),
            ),
            None,
            5,
        ));
        self.viewport_3d_revision_label_id = Some(cx.tree.add_child(
            outer,
            Box::new(Label::new("requested: —  |  committed: —").with_size(11.0)),
            None,
            6,
        ));
        self.viewport_3d_lifecycle_label_id = Some(cx.tree.add_child(
            outer,
            Box::new(Label::new("lifecycle: uninitialized · controller: ok").with_size(11.0)),
            None,
            7,
        ));
    }

    pub(super) fn update_viewport_3d(&mut self, tree: &mut halcyon::core::widget_tree::WidgetTree) {
        let controls = self.viewport_3d_controls();
        let Some(viewport_id) = self.viewport_3d_id else {
            return;
        };

        let result = tree.node_mut(viewport_id).and_then(|node| {
            node.widget
                .as_any_mut()
                .downcast_mut::<Viewport3DDemo>()
                .map(|viewport| {
                    let request_changed = viewport.sync_controls(controls);
                    (request_changed, viewport.diagnostics())
                })
        });
        let Some((request_changed, diagnostics)) = result else {
            return;
        };

        if request_changed {
            tree.mark_paint_dirty(viewport_id);
        }
        update_label(
            tree,
            self.viewport_3d_target_label_id,
            diagnostics[0].as_str(),
        );
        update_label(
            tree,
            self.viewport_3d_revision_label_id,
            diagnostics[1].as_str(),
        );
        update_label(
            tree,
            self.viewport_3d_lifecycle_label_id,
            diagnostics[2].as_str(),
        );
    }

    fn viewport_3d_controls(&self) -> Viewport3DControlState {
        Viewport3DControlState {
            orthographic: self.viewport_3d_orthographic,
            msaa_4x: self.viewport_3d_msaa_4x,
            double_sided: self.viewport_3d_double_sided,
        }
    }
}

fn update_label(tree: &mut halcyon::core::widget_tree::WidgetTree, id: Option<NodeId>, text: &str) {
    let Some(id) = id else {
        return;
    };
    let updated = tree.node_mut(id).is_some_and(|node| {
        node.widget
            .as_any_mut()
            .downcast_mut::<Label>()
            .is_some_and(|label| {
                if label.text == text {
                    false
                } else {
                    label.set_text(text);
                    true
                }
            })
    });
    if updated {
        tree.mark_paint_dirty(id);
    }
}

fn tuple_diagnostic(tuple: &halcyon::three_d::Viewport3DTuple) -> String {
    format!(
        "#{} v{} m{} {}x",
        tuple.request_serial().value(),
        tuple.view_revision().value(),
        tuple.model_revision().value(),
        tuple.sample_count().value(),
    )
}

fn admit_snapshot(
    context: &Context3D,
    packet_templates: &[DrawPacketDescriptor],
    double_sided: bool,
    revision: ModelRevision,
) -> Result<RenderSnapshot, String> {
    let packets = packet_templates
        .iter()
        .map(|packet| {
            let raster_mode = if packet.stable_ordinal() == 3 {
                if double_sided {
                    RasterMode::DoubleSided
                } else {
                    RasterMode::SingleSided
                }
            } else {
                packet.raster_mode()
            };
            DrawPacketDescriptor::new(
                packet.geometry().clone(),
                packet.appearance().clone(),
                packet.placement(),
                raster_mode,
                packet.stable_ordinal(),
            )
        })
        .collect();
    context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(revision, packets))
        .map_err(|error| error.to_string())
}

struct SceneBuild {
    packet_templates: Vec<DrawPacketDescriptor>,
    retained_texture_generation: RenderSnapshot,
}

fn build_scene_packets(context: &Context3D, double_sided: bool) -> Result<SceneBuild, String> {
    let quad = context
        .register_geometry(quad_geometry())
        .map_err(|error| error.to_string())?;
    let triangle = context
        .register_geometry(triangle_geometry(false))
        .map_err(|error| error.to_string())?;
    let backface = context
        .register_geometry(triangle_geometry(true))
        .map_err(|error| error.to_string())?;

    let far_unlit = context
        .register_appearance(
            AppearanceSourceDescriptor::try_new(FAR_UNLIT_SOURCE, GeometrySemantics::NONE)
                .map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
    let first_texture = context
        .register_texture(checker_texture(false)?)
        .map_err(|error| error.to_string())?;
    let first_sampler = context
        .register_sampler(Sampler3D::LINEAR_CLAMP)
        .map_err(|error| error.to_string())?;
    let textured_vertex_color = context
        .register_appearance(
            AppearanceSourceDescriptor::try_new(
                FALLBACK_TEXTURE_VERTEX_COLOR_SOURCE,
                GeometrySemantics::new(false, true, true),
            )
            .map_err(|error| error.to_string())?
            .with_texture(
                first_texture.handle().clone(),
                first_sampler.handle().clone(),
            ),
        )
        .map_err(|error| error.to_string())?;
    let alpha_mask = context
        .register_appearance(
            AppearanceSourceDescriptor::try_new_with_mode(
                ALPHA_MASK_SOURCE,
                GeometrySemantics::new(false, true, false),
                AppearanceMode::AlphaMask,
            )
            .map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
    let backface_probe = context
        .register_appearance(
            AppearanceSourceDescriptor::try_new(BACKFACE_PROBE_SOURCE, GeometrySemantics::NONE)
                .map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;

    let mut packet_templates = vec![
        DrawPacketDescriptor::new(
            quad.handle().clone(),
            far_unlit.handle().clone(),
            placement(-0.15, 0.0, -4.3, 0.0, (1.8, 1.15))?,
            RasterMode::SingleSided,
            0,
        ),
        DrawPacketDescriptor::new(
            triangle.handle().clone(),
            textured_vertex_color.handle().clone(),
            placement(-0.35, -0.08, -2.85, -0.12, (1.25, 1.25))?,
            RasterMode::SingleSided,
            1,
        ),
        DrawPacketDescriptor::new(
            quad.handle().clone(),
            alpha_mask.handle().clone(),
            placement(0.42, 0.12, -2.05, 0.18, (0.78, 0.78))?,
            RasterMode::DoubleSided,
            2,
        ),
        DrawPacketDescriptor::new(
            backface.handle().clone(),
            backface_probe.handle().clone(),
            placement(1.14, -0.68, -2.35, 0.0, (0.54, 0.54))?,
            RasterMode::SingleSided,
            3,
        ),
    ];
    let retained_texture_generation = admit_snapshot(
        context,
        &packet_templates,
        double_sided,
        ModelRevision::new(1),
    )?;

    let replacement_texture = context
        .replace_texture(first_texture.handle(), checker_texture(true)?)
        .map_err(|error| error.to_string())?;
    let replacement_sampler = context
        .replace_sampler(
            first_sampler.handle(),
            Sampler3D::new(
                SamplerAddressMode::Repeat,
                SamplerAddressMode::Repeat,
                SamplerFilterMode::Nearest,
                SamplerFilterMode::Nearest,
            ),
        )
        .map_err(|error| error.to_string())?;
    let replacement_appearance = context
        .replace_appearance(
            textured_vertex_color.handle(),
            AppearanceSourceDescriptor::try_new(
                FALLBACK_TEXTURE_VERTEX_COLOR_SOURCE,
                GeometrySemantics::new(false, true, true),
            )
            .map_err(|error| error.to_string())?
            .with_texture(
                replacement_texture.handle().clone(),
                replacement_sampler.handle().clone(),
            ),
        )
        .map_err(|error| error.to_string())?;
    let textured_packet = &packet_templates[1];
    packet_templates[1] = DrawPacketDescriptor::new(
        textured_packet.geometry().clone(),
        replacement_appearance.handle().clone(),
        textured_packet.placement(),
        textured_packet.raster_mode(),
        textured_packet.stable_ordinal(),
    );

    Ok(SceneBuild {
        packet_templates,
        retained_texture_generation,
    })
}

fn checker_texture(replacement: bool) -> Result<Texture3D, String> {
    const EXTENT: u32 = 8;
    let mut texels = Vec::with_capacity((EXTENT * EXTENT * 4) as usize);
    for y in 0..EXTENT {
        for x in 0..EXTENT {
            let even = (x + y) % 2 == 0;
            let rgba = match (replacement, even) {
                (false, true) => [255, 50, 82, 255],
                (false, false) => [38, 92, 255, 255],
                (true, true) => [255, 214, 64, 255],
                (true, false) => [25, 229, 190, 255],
            };
            texels.extend_from_slice(&rgba);
        }
    }
    Texture3D::try_new(EXTENT, EXTENT, TextureFormat3D::Rgba8UnormSrgb, texels)
        .map_err(|error| error.to_string())
}

fn quad_geometry() -> GeometrySourceDescriptor {
    let positions = vec![
        point(-1.0, -1.0),
        point(1.0, -1.0),
        point(1.0, 1.0),
        point(-1.0, -1.0),
        point(1.0, 1.0),
        point(-1.0, 1.0),
    ];
    let uvs = vec![
        uv(0.0, 0.0),
        uv(1.0, 0.0),
        uv(1.0, 1.0),
        uv(0.0, 0.0),
        uv(1.0, 1.0),
        uv(0.0, 1.0),
    ];
    let colors = vec![
        color(34, 122, 178),
        color(35, 204, 156),
        color(122, 86, 224),
        color(34, 122, 178),
        color(122, 86, 224),
        color(35, 204, 156),
    ];
    GeometrySourceDescriptor::try_new(
        positions,
        None,
        Some(uvs),
        Some(colors),
        GeometryIndices::Unindexed,
    )
    .expect("valid Showcase quad geometry")
}

fn triangle_geometry(clockwise: bool) -> GeometrySourceDescriptor {
    let mut positions = vec![point(-0.9, -0.72), point(0.9, -0.72), point(0.0, 0.96)];
    let mut uvs = vec![uv(0.0, 0.0), uv(1.0, 0.0), uv(0.5, 1.0)];
    let mut colors = vec![color(255, 45, 88), color(30, 225, 135), color(55, 120, 255)];
    if clockwise {
        positions.swap(1, 2);
        uvs.swap(1, 2);
        colors.swap(1, 2);
    }
    GeometrySourceDescriptor::try_new(
        positions,
        None,
        Some(uvs),
        Some(colors),
        GeometryIndices::Unindexed,
    )
    .expect("valid Showcase triangle geometry")
}

fn point(x: f32, y: f32) -> LocalPoint3 {
    LocalPoint3::try_new(x, y, 0.0).expect("finite Showcase point")
}

fn uv(u: f32, v: f32) -> TextureCoordinate2 {
    TextureCoordinate2::try_new(u, v).expect("finite Showcase texture coordinate")
}

fn color(red: u8, green: u8, blue: u8) -> LinearVertexColorRgba8 {
    LinearVertexColorRgba8::from_linear_unorm8(red, green, blue, 255)
}

fn placement(
    x: f64,
    y: f64,
    z: f64,
    rotation_z: f32,
    scale: (f32, f32),
) -> Result<ModelPlacement3, String> {
    let half = rotation_z * 0.5;
    let orientation = Orientation3::try_from_xyzw(0.0, 0.0, half.sin(), half.cos())
        .map_err(|error| error.to_string())?;
    ModelPlacement3::try_new(
        WorldPoint3::try_new(x, y, z).map_err(|error| error.to_string())?,
        orientation,
        PositiveScale3::try_new(scale.0, scale.1, 1.0).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())
}

fn orbit_view(
    yaw: f32,
    pitch: f32,
    radius: f64,
    orthographic: bool,
) -> Result<ViewDescriptor3, String> {
    const TARGET_Z: f64 = -3.0;

    let cos_pitch = pitch.cos() as f64;
    let camera = WorldPoint3::try_new(
        radius * yaw.sin() as f64 * cos_pitch,
        radius * pitch.sin() as f64,
        TARGET_Z + radius * yaw.cos() as f64 * cos_pitch,
    )
    .map_err(|error| error.to_string())?;

    let half_yaw = yaw * 0.5;
    let half_negative_pitch = -pitch * 0.5;
    let sin_yaw = half_yaw.sin();
    let cos_yaw = half_yaw.cos();
    let sin_pitch = half_negative_pitch.sin();
    let cos_pitch = half_negative_pitch.cos();
    let orientation = Orientation3::try_from_xyzw(
        cos_yaw * sin_pitch,
        sin_yaw * cos_pitch,
        -sin_yaw * sin_pitch,
        cos_yaw * cos_pitch,
    )
    .map_err(|error| error.to_string())?;

    let projection = if orthographic {
        OrthographicProjection::try_new(5.0, 0.1, 100.0)
            .map_err(|error| error.to_string())?
            .into()
    } else {
        PerspectiveProjection::try_finite(55.0_f32.to_radians(), 0.1, 100.0)
            .map_err(|error| error.to_string())?
            .into()
    };
    Ok(ViewDescriptor3::new(
        RigidPose3::new(camera, orientation),
        projection,
    ))
}
