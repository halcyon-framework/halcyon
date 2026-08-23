use std::sync::{Arc, Barrier};

use crate::renderer::wgpu_renderer::{GpuResources, WgpuRenderer};
use crate::three_d::{
    AppearanceMode, AppearanceSourceDescriptor, Context3D, DrawPacketDescriptor, GeometryIndices,
    GeometrySemantics, GeometrySourceDescriptor, HeadlessRaster3DError, LocalPoint3, LocalVector3,
    ModelPlacement3, ModelRevision, ModelState, ModelStateDescriptor, Orientation3,
    OrthographicProjection, PerspectiveProjection, PolicyBudget3D, PolicyLimits3D, PositiveScale3,
    RasterMode, RenderSnapshot, RenderSnapshotDescriptor, RigidPose3, Sampler3D,
    StructuralRevision, Texture3D, TextureCoordinate2, TextureFormat3D, ViewDescriptor3,
    WorldPoint3,
};

const EXTENT: [u32; 2] = [64, 64];

fn setup(policy: PolicyLimits3D) -> Option<(WgpuRenderer, GpuResources, Context3D)> {
    let renderer = pollster::block_on(WgpuRenderer::new_headless())?;
    let gpu = renderer.gpu_resources();
    let context = Context3D::with_policy(gpu.clone(), policy).unwrap();
    Some((renderer, gpu, context))
}

fn point(x: f32, y: f32, z: f32) -> LocalPoint3 {
    LocalPoint3::try_new(x, y, z).unwrap()
}

fn uv(u: f32, v: f32) -> TextureCoordinate2 {
    TextureCoordinate2::try_new(u, v).unwrap()
}

fn normal() -> LocalVector3 {
    LocalVector3::try_new(0.0, 0.0, 1.0).unwrap()
}

fn triangle(clockwise: bool, with_uvs: bool, with_normals: bool) -> GeometrySourceDescriptor {
    let mut positions = vec![
        point(-0.78, -0.74, 0.0),
        point(0.82, -0.66, 0.0),
        point(-0.07, 0.79, 0.0),
    ];
    let mut texture_coordinates = vec![uv(0.0, 0.0), uv(1.0, 0.0), uv(0.5, 1.0)];
    if clockwise {
        positions.swap(1, 2);
        texture_coordinates.swap(1, 2);
    }
    GeometrySourceDescriptor::try_new(
        positions,
        with_normals.then(|| vec![normal(); 3]),
        with_uvs.then_some(texture_coordinates),
        None,
        GeometryIndices::Unindexed,
    )
    .unwrap()
}

fn full_quad(with_uvs: bool, with_normals: bool) -> GeometrySourceDescriptor {
    let positions = vec![
        point(-1.2, -1.2, 0.0),
        point(1.2, -1.2, 0.0),
        point(1.2, 1.2, 0.0),
        point(-1.2, -1.2, 0.0),
        point(1.2, 1.2, 0.0),
        point(-1.2, 1.2, 0.0),
    ];
    let texture_coordinates = vec![
        uv(0.0, 0.0),
        uv(1.0, 0.0),
        uv(1.0, 1.0),
        uv(0.0, 0.0),
        uv(1.0, 1.0),
        uv(0.0, 1.0),
    ];
    GeometrySourceDescriptor::try_new(
        positions,
        with_normals.then(|| vec![normal(); 6]),
        with_uvs.then_some(texture_coordinates),
        None,
        GeometryIndices::Unindexed,
    )
    .unwrap()
}

fn constant_source(color: [f32; 3]) -> String {
    format!(
        r#"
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
) -> vec3<f32> {{
    return vec3<f32>({:.8}, {:.8}, {:.8});
}}
"#,
        color[0], color[1], color[2]
    )
}

fn fallback_source() -> &'static str {
    r#"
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
    return textureSample(appearance_texture, appearance_sampler, uv).rgb
        * color_factor_linear.rgb;
}
"#
}

fn mask_source(color: [f32; 3]) -> String {
    format!(
        r#"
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
) -> vec3<f32> {{
    if uv.x + uv.y > 1.0 {{
        discard;
    }}
    return vec3<f32>({:.8}, {:.8}, {:.8});
}}
"#,
        color[0], color[1], color[2]
    )
}

fn appearance(
    source: impl Into<String>,
    semantics: GeometrySemantics,
    mode: AppearanceMode,
) -> AppearanceSourceDescriptor {
    AppearanceSourceDescriptor::try_new_with_mode(source, semantics, mode).unwrap()
}

fn placement(x: f64, y: f64, z: f64) -> ModelPlacement3 {
    ModelPlacement3::try_new(
        WorldPoint3::try_new(x, y, z).unwrap(),
        Orientation3::identity(),
        PositiveScale3::one(),
    )
    .unwrap()
}

fn view(projection: impl Into<crate::three_d::Projection3>) -> ViewDescriptor3 {
    ViewDescriptor3::new(
        RigidPose3::new(WorldPoint3::origin(), Orientation3::identity()),
        projection.into(),
    )
}

fn finite_view() -> ViewDescriptor3 {
    view(PerspectiveProjection::try_finite(std::f32::consts::FRAC_PI_2, 0.1, 10.0).unwrap())
}

#[derive(Clone)]
struct Scene {
    snapshot: RenderSnapshot,
    model: ModelState,
}

fn snapshot(
    context: &Context3D,
    geometry: GeometrySourceDescriptor,
    appearance: AppearanceSourceDescriptor,
    placements: &[[f64; 3]],
    raster_mode: RasterMode,
    revision: u64,
) -> Scene {
    let geometry = context.register_geometry(geometry).unwrap();
    let appearance = context.register_appearance(appearance).unwrap();
    let packets = placements
        .iter()
        .enumerate()
        .map(|(index, [x, y, z])| {
            DrawPacketDescriptor::new(
                geometry.handle().clone(),
                appearance.handle().clone(),
                raster_mode,
                index as u64,
            )
        })
        .collect();
    let snapshot = context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            StructuralRevision::new(revision),
            packets,
        ))
        .unwrap();
    let model = context
        .admit_model_state(
            &snapshot,
            ModelStateDescriptor::new(
                ModelRevision::new(revision),
                placements
                    .iter()
                    .map(|[x, y, z]| placement(*x, *y, *z))
                    .collect(),
            ),
        )
        .unwrap();
    Scene { snapshot, model }
}

fn center(pixels: &[[u8; 4]]) -> [u8; 4] {
    pixels[(EXTENT[1] as usize / 2) * EXTENT[0] as usize + EXTENT[0] as usize / 2]
}

fn srgb_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_rgba(format: wgpu::TextureFormat, pixel: [u8; 4]) -> [f32; 4] {
    let mut result = [
        pixel[0] as f32 / 255.0,
        pixel[1] as f32 / 255.0,
        pixel[2] as f32 / 255.0,
        pixel[3] as f32 / 255.0,
    ];
    if matches!(
        format,
        wgpu::TextureFormat::Rgba8UnormSrgb | wgpu::TextureFormat::Bgra8UnormSrgb
    ) {
        result[0] = srgb_to_linear(result[0]);
        result[1] = srgb_to_linear(result[1]);
        result[2] = srgb_to_linear(result[2]);
    }
    result
}

fn assert_close(actual: f32, expected: f32, tolerance: f32) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "actual {actual}, expected {expected}, tolerance {tolerance}"
    );
}

#[test]
fn gpu_layout_fallback_uniform_offsets_and_pipeline_cache_identity_are_exact() {
    let Some((_renderer, gpu, context)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let required = GeometrySemantics::new(false, true, false);
    let initial_usage = context.resource_usage().unwrap();
    assert_eq!(initial_usage.resident_texture_bytes, 0);
    assert_eq!(initial_usage.resident_pipeline_variants, 0);
    let first = snapshot(
        &context,
        triangle(false, true, true),
        appearance(fallback_source(), required, AppearanceMode::Opaque),
        &[[-0.25, 0.0, -1.0], [0.25, 0.0, -1.0]],
        RasterMode::SingleSided,
        1,
    );
    let admitted_usage = context.resource_usage().unwrap();
    assert_eq!(admitted_usage.resident_texture_bytes, 0);
    assert_eq!(admitted_usage.resident_pipeline_variants, 0);
    let render_origin = WorldPoint3::try_new(-10.0, -20.0, -30.0).unwrap();
    assert!(matches!(
        context.render_headless_snapshot_for_test(
            &first.snapshot,
            &first.model,
            finite_view(),
            render_origin,
            EXTENT,
            2,
        ),
        Err(HeadlessRaster3DError::UnsupportedSampleCount { requested: 2 })
    ));
    let rejected_usage = context.resource_usage().unwrap();
    assert_eq!(rejected_usage.resident_texture_bytes, 0);
    assert_eq!(rejected_usage.resident_pipeline_variants, 0);
    let output = context
        .render_headless_snapshot_for_test(
            &first.snapshot,
            &first.model,
            finite_view(),
            render_origin,
            EXTENT,
            1,
        )
        .unwrap();
    let pixel = linear_rgba(
        output.format(),
        center(&output.readback_rgba8(&gpu).unwrap()),
    );
    for component in pixel {
        assert_close(component, 1.0, 0.015);
    }

    let contract = output.layout_contract();
    assert_eq!(contract.view_min_size(), 80);
    assert_eq!(contract.object_min_size(), 112);
    assert_eq!(contract.appearance_min_size(), 16);
    assert_eq!(contract.exact_bind_group_count(), 3);
    assert!(contract.all_uniforms_use_dynamic_offsets());
    assert_eq!(
        contract.dynamic_strides(),
        [
            context.abi_layout().view_dynamic_stride(),
            context.abi_layout().object_dynamic_stride(),
            context.abi_layout().appearance_dynamic_stride(),
        ]
    );
    assert_eq!(
        output.object_offsets(),
        &[0, contract.dynamic_strides()[1] as u32]
    );
    assert_eq!(
        output.appearance_offsets(),
        &[0, contract.dynamic_strides()[2] as u32]
    );
    assert_eq!(output.view_block().camera_relative(), [10.0, 20.0, 30.0]);
    assert!(
        output
            .view_block()
            .view_projection()
            .iter()
            .flatten()
            .all(|component| component.is_finite())
    );
    assert_eq!(
        output.object_blocks()[0].model_relative()[3],
        [9.75, 20.0, 29.0, 1.0]
    );
    assert_eq!(
        output.object_blocks()[0].normal_to_world(),
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ]
    );
    assert_eq!(output.appearance_blocks()[0].color_factor(), [1.0; 4]);
    assert_eq!(context.resident_pipeline_count_for_test().unwrap(), 1);
    let usage = context.resource_usage().unwrap();
    assert_eq!(usage.resident_texture_bytes, 4);
    assert_eq!(usage.resident_pipeline_variants, 1);

    context
        .render_headless_snapshot_for_test(
            &first.snapshot,
            &first.model,
            finite_view(),
            render_origin,
            EXTENT,
            1,
        )
        .unwrap();
    assert_eq!(context.resident_pipeline_count_for_test().unwrap(), 1);

    let broader_semantics = GeometrySemantics::new(true, true, false);
    let second = snapshot(
        &context,
        triangle(false, true, true),
        appearance(fallback_source(), broader_semantics, AppearanceMode::Opaque),
        &[[0.0, 0.0, -1.0]],
        RasterMode::SingleSided,
        2,
    );
    context
        .render_headless_snapshot_for_test(
            &second.snapshot,
            &second.model,
            finite_view(),
            WorldPoint3::origin(),
            EXTENT,
            1,
        )
        .unwrap();
    assert_eq!(context.resident_pipeline_count_for_test().unwrap(), 1);
    context
        .render_headless_snapshot_for_test(
            &second.snapshot,
            &second.model,
            finite_view(),
            WorldPoint3::origin(),
            EXTENT,
            4,
        )
        .unwrap();
    assert_eq!(context.resident_pipeline_count_for_test().unwrap(), 2);

    let masked_classification = snapshot(
        &context,
        triangle(false, true, true),
        appearance(fallback_source(), required, AppearanceMode::AlphaMask),
        &[[0.0, 0.0, -1.0]],
        RasterMode::SingleSided,
        3,
    );
    context
        .render_headless_snapshot_for_test(
            &masked_classification.snapshot,
            &masked_classification.model,
            finite_view(),
            WorldPoint3::origin(),
            EXTENT,
            1,
        )
        .unwrap();
    assert_eq!(context.resident_pipeline_count_for_test().unwrap(), 3);

    let mut one_pipeline = PolicyLimits3D::conservative();
    one_pipeline.max_pipeline_variants = 1;
    let Some((_renderer, _gpu, bounded)) = setup(one_pipeline) else {
        return;
    };
    let single = snapshot(
        &bounded,
        triangle(false, false, false),
        appearance(
            constant_source([1.0, 0.0, 0.0]),
            GeometrySemantics::NONE,
            AppearanceMode::Opaque,
        ),
        &[[0.0, 0.0, -1.0]],
        RasterMode::SingleSided,
        1,
    );
    bounded
        .render_headless_snapshot_for_test(
            &single.snapshot,
            &single.model,
            finite_view(),
            WorldPoint3::origin(),
            EXTENT,
            1,
        )
        .unwrap();
    let double = snapshot(
        &bounded,
        triangle(false, false, false),
        appearance(
            constant_source([1.0, 0.0, 0.0]),
            GeometrySemantics::NONE,
            AppearanceMode::Opaque,
        ),
        &[[0.0, 0.0, -1.0]],
        RasterMode::DoubleSided,
        2,
    );
    let error = match bounded.render_headless_snapshot_for_test(
        &double.snapshot,
        &double.model,
        finite_view(),
        WorldPoint3::origin(),
        EXTENT,
        1,
    ) {
        Err(error) => error,
        Ok(_) => panic!("second pipeline variant unexpectedly bypassed its finite budget"),
    };
    assert!(matches!(
        error,
        HeadlessRaster3DError::Context(crate::three_d::Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::PipelineVariants,
            requested: 2,
            maximum: 1,
        })
    ));
    assert_eq!(bounded.resident_pipeline_count_for_test().unwrap(), 1);
}

#[test]
fn concurrent_pipeline_reservations_publish_once_and_keep_the_budget_exact() {
    let Some((_renderer, _gpu, context)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let shared = snapshot(
        &context,
        triangle(false, false, false),
        appearance(
            constant_source([1.0, 0.0, 0.0]),
            GeometrySemantics::NONE,
            AppearanceMode::Opaque,
        ),
        &[[0.0, 0.0, -1.0]],
        RasterMode::SingleSided,
        1,
    );
    let start = Arc::new(Barrier::new(5));
    let mut workers = Vec::new();
    for _ in 0..4 {
        let context = context.clone();
        let snapshot = shared.clone();
        let start = start.clone();
        workers.push(std::thread::spawn(move || {
            start.wait();
            context
                .render_headless_snapshot_for_test(
                    &snapshot.snapshot,
                    &snapshot.model,
                    finite_view(),
                    WorldPoint3::origin(),
                    EXTENT,
                    1,
                )
                .map(|_| ())
        }));
    }
    start.wait();
    for worker in workers {
        worker.join().unwrap().unwrap();
    }
    assert_eq!(context.resident_pipeline_count_for_test().unwrap(), 1);

    let mut one_pipeline = PolicyLimits3D::conservative();
    one_pipeline.max_pipeline_variants = 1;
    let Some((_bounded_renderer, _bounded_gpu, bounded)) = setup(one_pipeline) else {
        return;
    };
    let single = snapshot(
        &bounded,
        triangle(false, false, false),
        appearance(
            constant_source([1.0, 0.0, 0.0]),
            GeometrySemantics::NONE,
            AppearanceMode::Opaque,
        ),
        &[[0.0, 0.0, -1.0]],
        RasterMode::SingleSided,
        2,
    );
    let double = snapshot(
        &bounded,
        triangle(false, false, false),
        appearance(
            constant_source([0.0, 0.0, 1.0]),
            GeometrySemantics::NONE,
            AppearanceMode::Opaque,
        ),
        &[[0.0, 0.0, -1.0]],
        RasterMode::DoubleSided,
        3,
    );
    let start = Arc::new(Barrier::new(3));
    let mut workers = Vec::new();
    for snapshot in [single, double] {
        let context = bounded.clone();
        let start = start.clone();
        workers.push(std::thread::spawn(move || {
            start.wait();
            context
                .render_headless_snapshot_for_test(
                    &snapshot.snapshot,
                    &snapshot.model,
                    finite_view(),
                    WorldPoint3::origin(),
                    EXTENT,
                    1,
                )
                .map(|_| ())
        }));
    }
    start.wait();
    let outcomes: Vec<_> = workers
        .into_iter()
        .map(|worker| worker.join().unwrap())
        .collect();
    assert_eq!(outcomes.iter().filter(|outcome| outcome.is_ok()).count(), 1);
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome| {
                matches!(
                    outcome,
                    Err(HeadlessRaster3DError::Context(
                        crate::three_d::Context3DError::PolicyBudgetExceeded {
                            budget: PolicyBudget3D::PipelineVariants,
                            requested: 2,
                            maximum: 1,
                        }
                    ))
                )
            })
            .count(),
        1
    );
    assert_eq!(bounded.resident_pipeline_count_for_test().unwrap(), 1);
}

#[test]
fn actual_gpu_winding_oracle_accepts_ccw_and_culls_cw() {
    let Some((_renderer, gpu, context)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let source = constant_source([1.0, 0.0, 0.0]);
    let ccw = snapshot(
        &context,
        triangle(false, false, false),
        appearance(
            source.clone(),
            GeometrySemantics::NONE,
            AppearanceMode::Opaque,
        ),
        &[[0.0, 0.0, -1.0]],
        RasterMode::SingleSided,
        1,
    );
    let cw = snapshot(
        &context,
        triangle(true, false, false),
        appearance(
            source.clone(),
            GeometrySemantics::NONE,
            AppearanceMode::Opaque,
        ),
        &[[0.0, 0.0, -1.0]],
        RasterMode::SingleSided,
        2,
    );
    let cw_double_sided = snapshot(
        &context,
        triangle(true, false, false),
        appearance(source, GeometrySemantics::NONE, AppearanceMode::Opaque),
        &[[0.0, 0.0, -1.0]],
        RasterMode::DoubleSided,
        3,
    );

    let render = |scene: &Scene| {
        context
            .render_headless_snapshot_for_test(
                &scene.snapshot,
                &scene.model,
                finite_view(),
                WorldPoint3::origin(),
                EXTENT,
                1,
            )
            .unwrap()
    };
    let ccw_output = render(&ccw);
    let cw_output = render(&cw);
    let double_output = render(&cw_double_sided);
    let ccw_pixel = linear_rgba(
        ccw_output.format(),
        center(&ccw_output.readback_rgba8(&gpu).unwrap()),
    );
    let cw_pixel = linear_rgba(
        cw_output.format(),
        center(&cw_output.readback_rgba8(&gpu).unwrap()),
    );
    let double_pixel = linear_rgba(
        double_output.format(),
        center(&double_output.readback_rgba8(&gpu).unwrap()),
    );
    assert!(ccw_pixel[0] > 0.98 && ccw_pixel[3] > 0.98);
    assert!(cw_pixel.iter().all(|component| *component < 0.01));
    assert!(double_pixel[0] > 0.98 && double_pixel[3] > 0.98);
}

#[test]
fn headless_raster_materializes_the_snapshot_exact_generations_after_replacement() {
    let Some((_renderer, gpu, context)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let geometry = context
        .register_geometry(triangle(false, false, false))
        .unwrap();
    let appearance_lease = context
        .register_appearance(appearance(
            constant_source([1.0, 0.0, 0.0]),
            GeometrySemantics::NONE,
            AppearanceMode::Opaque,
        ))
        .unwrap();
    let geometry_handle = geometry.handle().clone();
    let appearance_handle = appearance_lease.handle().clone();
    let snapshot = context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            StructuralRevision::new(1),
            vec![DrawPacketDescriptor::new(
                geometry_handle.clone(),
                appearance_handle.clone(),
                RasterMode::SingleSided,
                0,
            )],
        ))
        .unwrap();
    let model = context
        .admit_model_state(
            &snapshot,
            ModelStateDescriptor::new(ModelRevision::new(1), vec![placement(0.0, 0.0, -1.0)]),
        )
        .unwrap();
    drop(geometry);
    drop(appearance_lease);

    let replacement_geometry = context
        .replace_geometry(&geometry_handle, triangle(true, false, false))
        .unwrap();
    let replacement_appearance = context
        .replace_appearance(
            &appearance_handle,
            appearance(
                constant_source([0.0, 0.0, 1.0]),
                GeometrySemantics::NONE,
                AppearanceMode::Opaque,
            ),
        )
        .unwrap();
    context
        .retire_geometry(replacement_geometry.handle())
        .unwrap();
    context
        .retire_appearance(replacement_appearance.handle())
        .unwrap();
    drop(replacement_geometry);
    drop(replacement_appearance);

    let output = context
        .render_headless_snapshot_for_test(
            &snapshot,
            &model,
            finite_view(),
            WorldPoint3::origin(),
            EXTENT,
            1,
        )
        .unwrap();
    let pixel = linear_rgba(
        output.format(),
        center(&output.readback_rgba8(&gpu).unwrap()),
    );
    assert!(pixel[0] > 0.98 && pixel[2] < 0.02 && pixel[3] > 0.98);
    assert_eq!(context.gpu_resident_geometry_bytes_for_test(), 108);
}

#[test]
fn textured_snapshots_bind_exact_texture_and_sampler_generations_after_replacement() {
    let Some((_renderer, gpu, context)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let geometry = context.register_geometry(full_quad(true, false)).unwrap();
    let sampler = context.register_sampler(Sampler3D::LINEAR_CLAMP).unwrap();
    let first_texture = context
        .register_texture(
            Texture3D::try_new(1, 1, TextureFormat3D::Rgba8Unorm, vec![255, 0, 0, 255]).unwrap(),
        )
        .unwrap();
    let first_appearance = context
        .register_appearance(
            appearance(
                fallback_source(),
                GeometrySemantics::new(false, true, false),
                AppearanceMode::Opaque,
            )
            .with_texture(first_texture.handle().clone(), sampler.handle().clone()),
        )
        .unwrap();
    let texture_handle = first_texture.handle().clone();
    let sampler_handle = sampler.handle().clone();
    let appearance_handle = first_appearance.handle().clone();
    let first_snapshot = context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            StructuralRevision::new(1),
            vec![DrawPacketDescriptor::new(
                geometry.handle().clone(),
                appearance_handle.clone(),
                RasterMode::SingleSided,
                0,
            )],
        ))
        .unwrap();
    let first_model = context
        .admit_model_state(
            &first_snapshot,
            ModelStateDescriptor::new(ModelRevision::new(1), vec![placement(0.0, 0.0, -1.0)]),
        )
        .unwrap();
    drop(first_texture);
    drop(first_appearance);
    drop(sampler);

    let second_texture = context
        .replace_texture(
            &texture_handle,
            Texture3D::try_new(1, 1, TextureFormat3D::Rgba8Unorm, vec![0, 0, 255, 255]).unwrap(),
        )
        .unwrap();
    let second_sampler = context
        .replace_sampler(&sampler_handle, Sampler3D::default())
        .unwrap();
    let second_appearance = context
        .replace_appearance(
            &appearance_handle,
            appearance(
                fallback_source(),
                GeometrySemantics::new(false, true, false),
                AppearanceMode::Opaque,
            )
            .with_texture(
                second_texture.handle().clone(),
                second_sampler.handle().clone(),
            ),
        )
        .unwrap();
    let second_snapshot = context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            StructuralRevision::new(2),
            vec![DrawPacketDescriptor::new(
                geometry.handle().clone(),
                second_appearance.handle().clone(),
                RasterMode::SingleSided,
                0,
            )],
        ))
        .unwrap();
    let second_model = context
        .admit_model_state(
            &second_snapshot,
            ModelStateDescriptor::new(ModelRevision::new(2), vec![placement(0.0, 0.0, -1.0)]),
        )
        .unwrap();
    context.retire_texture(second_texture.handle()).unwrap();
    context.retire_sampler(second_sampler.handle()).unwrap();
    context
        .retire_appearance(second_appearance.handle())
        .unwrap();
    drop(second_texture);
    drop(second_sampler);
    drop(second_appearance);

    let render_center = |snapshot: &RenderSnapshot, model: &ModelState| {
        let output = context
            .render_headless_snapshot_for_test(
                snapshot,
                model,
                finite_view(),
                WorldPoint3::origin(),
                EXTENT,
                1,
            )
            .unwrap();
        linear_rgba(
            output.format(),
            center(&output.readback_rgba8(&gpu).unwrap()),
        )
    };
    let first_pixel = render_center(&first_snapshot, &first_model);
    let second_pixel = render_center(&second_snapshot, &second_model);
    assert!(
        first_pixel[0] > 0.98 && first_pixel[2] < 0.02,
        "old snapshot did not retain its red texture generation: {first_pixel:?}"
    );
    assert!(
        second_pixel[2] > 0.98 && second_pixel[0] < 0.02,
        "new snapshot did not bind its blue texture generation: {second_pixel:?}"
    );
    assert_eq!(context.resource_usage().unwrap().resident_texture_bytes, 12);
}

#[test]
fn actual_gpu_reverse_z_near_over_far_holds_for_all_baseline_projections() {
    let Some((_renderer, gpu, context)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let geometry = context
        .register_geometry(triangle(false, false, false))
        .unwrap();
    let near = context
        .register_appearance(appearance(
            constant_source([1.0, 0.0, 0.0]),
            GeometrySemantics::NONE,
            AppearanceMode::Opaque,
        ))
        .unwrap();
    let far = context
        .register_appearance(appearance(
            constant_source([0.0, 0.0, 1.0]),
            GeometrySemantics::NONE,
            AppearanceMode::Opaque,
        ))
        .unwrap();
    let packets = vec![
        DrawPacketDescriptor::new(
            geometry.handle().clone(),
            near.handle().clone(),
            RasterMode::SingleSided,
            0,
        ),
        DrawPacketDescriptor::new(
            geometry.handle().clone(),
            far.handle().clone(),
            RasterMode::SingleSided,
            1,
        ),
    ];
    let snapshot = context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            StructuralRevision::new(1),
            packets,
        ))
        .unwrap();
    let model = context
        .admit_model_state(
            &snapshot,
            ModelStateDescriptor::new(
                ModelRevision::new(1),
                vec![placement(0.0, 0.0, -1.0), placement(0.0, 0.0, -3.0)],
            ),
        )
        .unwrap();
    let views = [
        finite_view(),
        view(PerspectiveProjection::try_infinite(std::f32::consts::FRAC_PI_2, 0.1).unwrap()),
        view(OrthographicProjection::try_new(2.0, 0.0, 10.0).unwrap()),
    ];
    for view in views {
        let output = context
            .render_headless_snapshot_for_test(
                &snapshot,
                &model,
                view,
                WorldPoint3::origin(),
                EXTENT,
                1,
            )
            .unwrap();
        let pixel = linear_rgba(
            output.format(),
            center(&output.readback_rgba8(&gpu).unwrap()),
        );
        assert!(pixel[0] > 0.98, "near red did not win: {pixel:?}");
        assert!(pixel[2] < 0.02, "far blue leaked through: {pixel:?}");
        assert!(pixel[3] > 0.98);
    }
    assert_eq!(context.resident_pipeline_count_for_test().unwrap(), 2);
}

#[test]
fn actual_gpu_sample1_and_sample4_resolve_premultiplied_edges_and_mask_discard() {
    let Some((_renderer, gpu, context)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let color = [0.25, 0.5, 0.75];
    let edge = snapshot(
        &context,
        triangle(false, false, false),
        appearance(
            constant_source(color),
            GeometrySemantics::NONE,
            AppearanceMode::Opaque,
        ),
        &[[0.0, 0.0, -1.0]],
        RasterMode::SingleSided,
        1,
    );
    let sample1 = context
        .render_headless_snapshot_for_test(
            &edge.snapshot,
            &edge.model,
            finite_view(),
            WorldPoint3::origin(),
            EXTENT,
            1,
        )
        .unwrap();
    let sample4 = context
        .render_headless_snapshot_for_test(
            &edge.snapshot,
            &edge.model,
            finite_view(),
            WorldPoint3::origin(),
            EXTENT,
            4,
        )
        .unwrap();
    assert_eq!(sample1.extent(), EXTENT);
    assert_eq!(sample1.sample_count(), 1);
    assert_eq!(sample4.sample_count(), 4);
    let sample1_pixels = sample1.readback_rgba8(&gpu).unwrap();
    let sample4_pixels = sample4.readback_rgba8(&gpu).unwrap();
    let sample1_center = linear_rgba(sample1.format(), center(&sample1_pixels));
    let sample4_center = linear_rgba(sample4.format(), center(&sample4_pixels));
    for channel in 0..3 {
        assert_close(sample1_center[channel], color[channel], 0.02);
        assert_close(sample4_center[channel], color[channel], 0.02);
    }
    assert_close(sample1_center[3], 1.0, 0.005);
    assert_close(sample4_center[3], 1.0, 0.005);
    let clear = linear_rgba(sample4.format(), sample4_pixels[0]);
    assert!(clear.iter().all(|component| *component < 0.005));

    let mut partial_edges = 0;
    for pixel in sample4_pixels {
        let linear = linear_rgba(sample4.format(), pixel);
        if linear[3] > 0.05 && linear[3] < 0.95 {
            partial_edges += 1;
            for channel in 0..3 {
                assert_close(linear[channel], color[channel] * linear[3], 0.035);
            }
        }
    }
    assert!(
        partial_edges > 0,
        "4x MSAA produced no partial geometry-edge pixels"
    );

    let mask = snapshot(
        &context,
        full_quad(true, false),
        appearance(
            mask_source(color),
            GeometrySemantics::new(false, true, false),
            AppearanceMode::AlphaMask,
        ),
        &[[0.0, 0.0, -1.0]],
        RasterMode::SingleSided,
        2,
    );
    let masked_sample1 = context
        .render_headless_snapshot_for_test(
            &mask.snapshot,
            &mask.model,
            finite_view(),
            WorldPoint3::origin(),
            EXTENT,
            1,
        )
        .unwrap();
    let masked_sample4 = context
        .render_headless_snapshot_for_test(
            &mask.snapshot,
            &mask.model,
            finite_view(),
            WorldPoint3::origin(),
            EXTENT,
            4,
        )
        .unwrap();
    let masked1 = masked_sample1.readback_rgba8(&gpu).unwrap();
    let masked4 = masked_sample4.readback_rgba8(&gpu).unwrap();
    let central = |pixels: &[[u8; 4]], x: usize, y: usize| {
        linear_rgba(masked_sample4.format(), pixels[y * EXTENT[0] as usize + x])
    };
    let central1 = &masked1;
    let mut saw_discarded = false;
    let mut saw_survivor = false;
    for y in 12..52 {
        for x in 12..52 {
            let pixel = central(central1, x, y);
            saw_discarded |= pixel[3] < 0.01;
            saw_survivor |= pixel[3] > 0.99;
        }
    }
    assert!(saw_discarded && saw_survivor);
    for pixel in masked4 {
        let linear = linear_rgba(masked_sample4.format(), pixel);
        if linear[3] > 0.01 {
            for channel in 0..3 {
                assert_close(linear[channel], color[channel] * linear[3], 0.04);
            }
        } else {
            assert!(linear[0..3].iter().all(|component| *component < 0.01));
        }
    }
}
