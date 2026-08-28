//! SPEC-HAL-357 domain-neutral visible proof.
//!
//! A Planar2 arrow and a Spatial3 cube share one Viewport3D depth world. The
//! camera and cube remain fixed while only the plane domain's embedding moves
//! and rotates.

use std::f64::consts::TAU;
use std::sync::Arc;

use halcyon::core::app::{App, AppConfig, Screen, ScreenFrameContext};
use halcyon::core::layout::{Constraints, EdgeInsets, FlexParams, LayoutResult};
use halcyon::core::math::RectF;
use halcyon::core::widget::{LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::*;
use halcyon::renderer::wgpu_renderer::GpuResources;
use halcyon::renderer::{
    CustomRenderAdmission, CustomRenderParticipant, CustomRenderPreparationOutcome,
    CustomRenderTargetMetrics,
};
use halcyon::three_d::{
    AppearanceSourceDescriptor, CameraState3, Context3D, DomainComposition3,
    DomainComposition3Descriptor, DomainContent3Descriptor, DomainContentId3,
    DomainContentPlacement3, DomainEmbedding3, DomainFrame3Descriptor, DomainState3,
    DomainState3Descriptor, DomainStateRevision3, DrawPacketDescriptor, GeometryIndices,
    GeometrySemantics, GeometrySourceDescriptor, LinearVertexColorRgba8, LocalDomain3Descriptor,
    LocalDomainId3, LocalDomainKind3, LocalPoint3, LocalVector3, ModelRevision, Orientation3,
    PerspectiveProjection, RasterMode, SampleCount3D, StructuralRevision, ViewDescriptor3,
    Viewport3D, Viewport3DViewRevision, WorldPoint3,
};
use halcyon::utils::id::WidgetInternalId;

const PLANAR_DOMAIN: LocalDomainId3 = LocalDomainId3::new(1);
const SPATIAL_DOMAIN: LocalDomainId3 = LocalDomainId3::new(2);
const PLANAR_CONTENT: DomainContentId3 = DomainContentId3::new(11);
const SPATIAL_CONTENT: DomainContentId3 = DomainContentId3::new(22);

const PLANAR_APPEARANCE: &str = r#"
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
    let side = select(0.48, 1.0, front_facing);
    return vertex_color_linear.rgb * color_factor_linear.rgb * side;
}
"#;

const SPATIAL_APPEARANCE: &str = r#"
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
    let normal = normalize(normal_world_interpolated);
    let key_light = normalize(vec3<f32>(-0.42, 0.68, 0.58));
    let diffuse = 0.28 + 0.72 * max(dot(normal, key_light), 0.0);
    return vertex_color_linear.rgb * color_factor_linear.rgb * diffuse;
}
"#;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let app = App::new(AppConfig::new("Shared 3D Spatial Domains").with_size(1100.0, 760.0));
    app.run(SharedSpatialDomainsScreen::new());
}

struct SharedSpatialDomainsDemo {
    id: WidgetInternalId,
    viewport: Viewport3D,
    context: Arc<Context3D>,
    composition: DomainComposition3,
    fixed_spatial_state: DomainState3,
    view: ViewDescriptor3,
    planar_revision: DomainStateRevision3,
    model_revision: ModelRevision,
    phase: f64,
    running: bool,
}

impl SharedSpatialDomainsDemo {
    fn new(gpu: GpuResources) -> Result<Self, String> {
        let context = Arc::new(Context3D::new(gpu).map_err(|error| error.to_string())?);
        let composition = build_composition(&context)?;
        let planar_revision = DomainStateRevision3::new(1);
        let model_revision = ModelRevision::new(1);
        let planar_state = admit_state(
            &context,
            &composition,
            PLANAR_DOMAIN,
            PLANAR_CONTENT,
            planar_revision,
            moving_planar_embedding(0.0)?,
        )?;
        let fixed_spatial_state = admit_state(
            &context,
            &composition,
            SPATIAL_DOMAIN,
            SPATIAL_CONTENT,
            DomainStateRevision3::new(1),
            fixed_spatial_embedding()?,
        )?;
        let frame = context
            .admit_domain_frame(
                &composition,
                DomainFrame3Descriptor::new(
                    model_revision,
                    vec![planar_state, fixed_spatial_state.clone()],
                ),
            )
            .map_err(|error| error.to_string())?;
        let view = fixed_view()?;
        let viewport = Viewport3D::new_domain_composition(
            context.clone(),
            Viewport3DViewRevision::new(1),
            view,
            frame,
            SampleCount3D::FOUR,
        )
        .map_err(|error| error.to_string())?;

        Ok(Self {
            id: WidgetInternalId::new(),
            viewport,
            context,
            composition,
            fixed_spatial_state,
            view,
            planar_revision,
            model_revision,
            phase: 0.0,
            running: true,
        })
    }

    fn advance(&mut self, dt: f32) -> Result<bool, String> {
        if !dt.is_finite() || dt <= 0.0 {
            return Ok(false);
        }
        let next_phase = (self.phase + f64::from(dt.min(0.05)) * 0.62).rem_euclid(TAU);
        let next_planar_revision = self
            .planar_revision
            .checked_next()
            .map_err(|error| error.to_string())?;
        let next_model_revision = self
            .model_revision
            .checked_next()
            .map_err(|error| error.to_string())?;
        let moving_planar_state = admit_state(
            &self.context,
            &self.composition,
            PLANAR_DOMAIN,
            PLANAR_CONTENT,
            next_planar_revision,
            moving_planar_embedding(next_phase)?,
        )?;
        let frame = self
            .context
            .admit_domain_frame(
                &self.composition,
                DomainFrame3Descriptor::new(
                    next_model_revision,
                    vec![moving_planar_state, self.fixed_spatial_state.clone()],
                ),
            )
            .map_err(|error| error.to_string())?;
        self.viewport
            .set_domain_composition_request(
                Viewport3DViewRevision::new(1),
                self.view,
                frame,
                SampleCount3D::FOUR,
            )
            .map_err(|error| error.to_string())?;
        self.phase = next_phase;
        self.planar_revision = next_planar_revision;
        self.model_revision = next_model_revision;
        Ok(true)
    }
}

impl WidgetDowncast for SharedSpatialDomainsDemo {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl CustomRenderParticipant for SharedSpatialDomainsDemo {
    fn prepare_custom_render(
        &mut self,
        metrics: &CustomRenderTargetMetrics,
    ) -> CustomRenderPreparationOutcome {
        CustomRenderParticipant::prepare_custom_render(&mut self.viewport, metrics)
    }
}

impl Widget for SharedSpatialDomainsDemo {
    fn update(&mut self, dt: f32, cx: &mut UpdateContext) {
        if !self.running {
            return;
        }
        match self.advance(dt) {
            Ok(true) => cx.invalidate_paint(),
            Ok(false) => {}
            Err(error) => {
                tracing::error!(%error, "shared spatial-domain animation stopped");
                self.running = false;
            }
        }
    }

    fn needs_update(&self) -> bool {
        self.running
    }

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

    fn custom_render_admission(&self) -> Option<&CustomRenderAdmission> {
        self.viewport.custom_render_admission()
    }

    fn custom_render_participant_mut(&mut self) -> Option<&mut dyn CustomRenderParticipant> {
        Some(self)
    }

    fn on_unmount(&mut self) {
        self.running = false;
        self.viewport.on_unmount();
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn debug_type_name(&self) -> &'static str {
        "SharedSpatialDomainsDemo"
    }
}

struct SharedSpatialDomainsScreen {
    needs_rebuild: bool,
    built: bool,
    placeholder: Label,
}

impl SharedSpatialDomainsScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            built: false,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for SharedSpatialDomainsScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if self.built {
            return &mut self.placeholder;
        }
        self.built = true;

        let root = cx.mount_child(Box::new(
            Flex::column()
                .with_spacing(8.0)
                .with_padding(EdgeInsets::all(16.0))
                .with_background(cx.app.theme.colors.surfaces.base0),
        ));
        cx.tree.add_child(
            root,
            Box::new(Label::new("Shared 3D spatial domains").with_size(22.0)),
            None,
            0,
        );
        cx.tree.add_child(
            root,
            Box::new(
                Label::new(
                    "One world and one depth buffer: an amber Planar2 carrier passes through a fixed blue Spatial3 cube.",
                )
                .with_size(12.0),
            ),
            None,
            1,
        );

        let demo = cx
            .app
            .gpu_resources()
            .cloned()
            .ok_or_else(|| "GpuResources not available".to_string())
            .and_then(SharedSpatialDomainsDemo::new);
        let demo_node = match demo {
            Ok(demo) => cx.tree.add_child(root, Box::new(demo), None, 2),
            Err(error) => cx.tree.add_child(
                root,
                Box::new(Label::new(format!(
                    "Shared spatial-domain initialization failed: {error}"
                ))),
                None,
                2,
            ),
        };
        cx.tree.set_flex(demo_node, FlexParams::flexible(1.0));

        cx.tree.add_child(
            root,
            Box::new(
                Label::new(
                    "Only the Planar2 embedding changes. Camera, Spatial3 embedding, cube content, and consumer semantics do not.",
                )
                .with_size(11.0),
            ),
            None,
            3,
        );
        &mut self.placeholder
    }

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}

fn build_composition(context: &Context3D) -> Result<DomainComposition3, String> {
    let planar_geometry = context
        .register_geometry(planar_arrow_geometry())
        .map_err(|error| error.to_string())?;
    let spatial_geometry = context
        .register_geometry(cube_geometry())
        .map_err(|error| error.to_string())?;
    let planar_appearance = context
        .register_appearance(
            AppearanceSourceDescriptor::try_new(
                PLANAR_APPEARANCE,
                GeometrySemantics::new(false, false, true),
            )
            .map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
    let spatial_appearance = context
        .register_appearance(
            AppearanceSourceDescriptor::try_new(
                SPATIAL_APPEARANCE,
                GeometrySemantics::new(true, false, true),
            )
            .map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;

    context
        .admit_domain_composition(DomainComposition3Descriptor::new(
            StructuralRevision::new(1),
            vec![
                LocalDomain3Descriptor::new(
                    PLANAR_DOMAIN,
                    LocalDomainKind3::Planar2,
                    vec![DomainContent3Descriptor::new(
                        PLANAR_CONTENT,
                        vec![DrawPacketDescriptor::new(
                            planar_geometry.handle().clone(),
                            planar_appearance.handle().clone(),
                            RasterMode::DoubleSided,
                            10,
                        )],
                    )],
                ),
                LocalDomain3Descriptor::new(
                    SPATIAL_DOMAIN,
                    LocalDomainKind3::Spatial3,
                    vec![DomainContent3Descriptor::new(
                        SPATIAL_CONTENT,
                        vec![DrawPacketDescriptor::new(
                            spatial_geometry.handle().clone(),
                            spatial_appearance.handle().clone(),
                            RasterMode::SingleSided,
                            20,
                        )],
                    )],
                ),
            ],
        ))
        .map_err(|error| error.to_string())
}

fn admit_state(
    context: &Context3D,
    composition: &DomainComposition3,
    domain_id: LocalDomainId3,
    content_id: DomainContentId3,
    revision: DomainStateRevision3,
    embedding: DomainEmbedding3,
) -> Result<DomainState3, String> {
    context
        .admit_domain_state(
            composition,
            DomainState3Descriptor::new(
                domain_id,
                revision,
                embedding,
                vec![(content_id, DomainContentPlacement3::identity())],
            ),
        )
        .map_err(|error| error.to_string())
}

fn moving_planar_embedding(phase: f64) -> Result<DomainEmbedding3, String> {
    let origin = WorldPoint3::try_new(
        -0.35 + phase.cos() * 0.75,
        phase.mul_add(0.7, 0.4).sin() * 0.22,
        -3.25 + phase.sin() * 1.15,
    )
    .map_err(|error| error.to_string())?;
    let yaw = orientation_y((phase * 0.72) as f32)?;
    let roll = orientation_z((phase * 1.08) as f32)?;
    let orientation = yaw.compose_local(roll).map_err(|error| error.to_string())?;
    DomainEmbedding3::try_new(origin, orientation, 0.92).map_err(|error| error.to_string())
}

fn fixed_spatial_embedding() -> Result<DomainEmbedding3, String> {
    let yaw = orientation_y(-0.52)?;
    let pitch = orientation_x(0.34)?;
    let orientation = yaw
        .compose_local(pitch)
        .map_err(|error| error.to_string())?;
    DomainEmbedding3::try_new(
        WorldPoint3::try_new(0.30, 0.0, -3.25).map_err(|error| error.to_string())?,
        orientation,
        1.22,
    )
    .map_err(|error| error.to_string())
}

fn fixed_view() -> Result<ViewDescriptor3, String> {
    CameraState3::try_orbit(
        WorldPoint3::try_new(0.0, 0.0, -3.25).map_err(|error| error.to_string())?,
        0.0,
        -0.08,
        6.0,
        PerspectiveProjection::try_finite(52.0_f32.to_radians(), 0.1, 100.0)
            .map_err(|error| error.to_string())?
            .into(),
    )
    .map(CameraState3::view_descriptor)
    .map_err(|error| error.to_string())
}

fn orientation_x(angle: f32) -> Result<Orientation3, String> {
    let half = angle * 0.5;
    Orientation3::try_from_xyzw(half.sin(), 0.0, 0.0, half.cos()).map_err(|error| error.to_string())
}

fn orientation_y(angle: f32) -> Result<Orientation3, String> {
    let half = angle * 0.5;
    Orientation3::try_from_xyzw(0.0, half.sin(), 0.0, half.cos()).map_err(|error| error.to_string())
}

fn orientation_z(angle: f32) -> Result<Orientation3, String> {
    let half = angle * 0.5;
    Orientation3::try_from_xyzw(0.0, 0.0, half.sin(), half.cos()).map_err(|error| error.to_string())
}

fn planar_arrow_geometry() -> GeometrySourceDescriptor {
    GeometrySourceDescriptor::try_new(
        vec![
            point(-1.00, -0.62, 0.0),
            point(0.48, -0.62, 0.0),
            point(0.48, 0.62, 0.0),
            point(-1.00, -0.62, 0.0),
            point(0.48, 0.62, 0.0),
            point(-1.00, 0.62, 0.0),
            point(0.48, -0.62, 0.0),
            point(1.18, 0.0, 0.0),
            point(0.48, 0.62, 0.0),
        ],
        None,
        None,
        Some(vec![
            color(255, 136, 42),
            color(255, 192, 64),
            color(255, 104, 40),
            color(255, 136, 42),
            color(255, 104, 40),
            color(255, 224, 92),
            color(255, 192, 64),
            color(255, 238, 118),
            color(255, 104, 40),
        ]),
        GeometryIndices::Unindexed,
    )
    .expect("valid Planar2 arrow geometry")
}

fn cube_geometry() -> GeometrySourceDescriptor {
    let positions = vec![
        point(-0.5, -0.5, 0.5),
        point(0.5, -0.5, 0.5),
        point(0.5, 0.5, 0.5),
        point(-0.5, 0.5, 0.5),
        point(0.5, -0.5, -0.5),
        point(-0.5, -0.5, -0.5),
        point(-0.5, 0.5, -0.5),
        point(0.5, 0.5, -0.5),
        point(0.5, -0.5, 0.5),
        point(0.5, -0.5, -0.5),
        point(0.5, 0.5, -0.5),
        point(0.5, 0.5, 0.5),
        point(-0.5, -0.5, -0.5),
        point(-0.5, -0.5, 0.5),
        point(-0.5, 0.5, 0.5),
        point(-0.5, 0.5, -0.5),
        point(-0.5, 0.5, 0.5),
        point(0.5, 0.5, 0.5),
        point(0.5, 0.5, -0.5),
        point(-0.5, 0.5, -0.5),
        point(-0.5, -0.5, -0.5),
        point(0.5, -0.5, -0.5),
        point(0.5, -0.5, 0.5),
        point(-0.5, -0.5, 0.5),
    ];
    let mut normals = Vec::with_capacity(24);
    for normal in [
        vector(0.0, 0.0, 1.0),
        vector(0.0, 0.0, -1.0),
        vector(1.0, 0.0, 0.0),
        vector(-1.0, 0.0, 0.0),
        vector(0.0, 1.0, 0.0),
        vector(0.0, -1.0, 0.0),
    ] {
        normals.extend([normal; 4]);
    }
    let mut colors = Vec::with_capacity(24);
    for face_color in [
        color(62, 160, 255),
        color(32, 78, 170),
        color(82, 216, 210),
        color(42, 124, 145),
        color(126, 188, 255),
        color(57, 96, 202),
    ] {
        colors.extend([face_color; 4]);
    }
    GeometrySourceDescriptor::try_new(
        positions,
        Some(normals),
        None,
        Some(colors),
        GeometryIndices::from_u16(vec![
            0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7, 8, 9, 10, 8, 10, 11, 12, 13, 14, 12, 14, 15, 16,
            17, 18, 16, 18, 19, 20, 21, 22, 20, 22, 23,
        ]),
    )
    .expect("valid Spatial3 cube geometry")
}

fn point(x: f32, y: f32, z: f32) -> LocalPoint3 {
    LocalPoint3::try_new(x, y, z).expect("finite example point")
}

fn vector(x: f32, y: f32, z: f32) -> LocalVector3 {
    LocalVector3::try_new(x, y, z).expect("finite example vector")
}

fn color(red: u8, green: u8, blue: u8) -> LinearVertexColorRgba8 {
    LinearVertexColorRgba8::from_linear_unorm8(red, green, blue, 255)
}
