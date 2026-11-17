use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use crate::compositor::{Compositor, MultiSurfaceContract, SceneKey, SurfaceId};
use crate::core::animation::{Animation, AnimationSample, Easing, Timeline};
use crate::core::app::RetainedSceneTestHarness;
use crate::core::icon::IconRegistry;
use crate::core::layout::Constraints;
use crate::core::math::{RectF, Size};
use crate::core::paint::LAYER_CONTENT;
use crate::core::scene::{ImageTextureSource, SceneBuilder, SceneGraph, SceneNode};
use crate::core::theme::Theme;
use crate::core::widget::Widget;
use crate::core::widget_tree::WidgetTree;
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::renderer::CustomRenderParticipant;
use crate::renderer::batcher::{PipelineId, PrimitiveData};
use crate::renderer::custom_render_pass::audit::{
    self as custom_render_audit, CustomRenderAuditEvent,
};
use crate::renderer::custom_render_prepare::{
    CustomRenderActivity, CustomRenderPresentationBindings, CustomRenderTargetMetrics,
    CustomRenderTargetSnapshot,
};
use crate::renderer::mesh_cache::MeshCache;
use crate::renderer::wgpu_renderer::{GpuDeviceFailureReason, WgpuRenderer};
use crate::renderer::{DrawPlan, DrawPlanBuilder, PhysicalExtent, PhysicalRect};
use crate::three_d::pbr::{
    MaterialPacketSource3D, MaterialSceneSource3D, PbrAlphaMode3D, PbrGeometrySource3D,
    PbrMaterialSource3D, PbrRole3D, PbrRoleBinding3D, PbrUnitDirection3D, PbrVertexSource3D,
};
use crate::three_d::{
    AppearanceMode, AppearanceSourceDescriptor, Context3D, Context3DError, DrawPacketDescriptor,
    GeometryIndices, GeometrySemantics, GeometrySourceDescriptor, LocalPoint3, ModelPlacement3,
    ModelRevision, ModelState, ModelStateDescriptor, Orientation3, PerspectiveProjection,
    PolicyBudget3D, PolicyLimits3D, PositiveScale3, RasterMode, RenderSnapshot,
    RenderSnapshotDescriptor, RigidPose3, SampleCount3D, StructuralRevision, ViewDescriptor3,
    Viewport3D, Viewport3DError, Viewport3DLifecycleState, Viewport3DViewRevision, WorldPoint3,
    viewport_audit,
};
use crate::widgets::panel::Panel;

#[cfg(target_os = "macos")]
use crate::three_d;
#[cfg(target_os = "macos")]
#[path = "../../tests/app_frame_realization_native/arch_floor_source.rs"]
mod arch_floor_source;

#[cfg(target_os = "macos")]
#[test]
fn hal_arch_floor_current_path_resource_custody_n1_n4() {
    use crate::three_d::direct_shadow::POOL_BYTES;
    use arch_floor_source::{EXTENT, FloorSource, MOVED_SLOT, OCCURRENCES, bounds, camera};

    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let adapter = renderer.headless_adapter_for_test();
    assert_eq!(adapter.backend, wgpu::Backend::Metal);
    let gpu = renderer.gpu_resources();
    assert!(gpu.device.features().is_empty());
    println!("arch_floor_ledger_adapter {adapter:?}");
    let [width, height] = EXTENT;
    let pixels = u64::from(width) * u64::from(height);

    for samples in [SampleCount3D::ONE, SampleCount3D::FOUR] {
        let n = u64::from(samples.value());
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let mut fixture = FloorSource::admit(&context).unwrap();
        let mut scene = fixture.scene(&context, samples, 1).unwrap();
        let mut viewport = Viewport3D::new_pbr(
            context.clone(),
            scene.clone(),
            Viewport3DViewRevision::new(1),
            camera(false),
        )
        .unwrap();
        let metrics = active_metrics(355_540 + n, width, height, 2.0);
        let surface = metrics.surface_id;
        let steady = pixels * (20 * n + 16) + POOL_BYTES;
        let mut previous_binding = None::<crate::renderer::image_binding::ImageBinding>;
        let mut previous_direct = None;
        let mut previous_groups = None::<Vec<wgpu::BindGroup>>;
        for (step, (view_revision, swaps)) in [(1, 1), (2, 2), (2, 3), (2, 4), (2, 4)]
            .into_iter()
            .enumerate()
        {
            if step == 2 {
                let old = fixture.placements.clone();
                fixture.move_fixture();
                assert_eq!(
                    old.iter()
                        .zip(&fixture.placements)
                        .enumerate()
                        .filter_map(|(slot, (a, b))| (a != b).then_some(slot))
                        .collect::<Vec<_>>(),
                    [MOVED_SLOT],
                );
                assert_eq!(
                    bounds(old[MOVED_SLOT]).1.y,
                    bounds(fixture.placements[MOVED_SLOT]).1.y
                );
                scene = fixture.scene(&context, samples, 2).unwrap();
            }
            if step == 3 {
                scene = fixture.scene(&context, samples, 3).unwrap();
            }
            viewport.set_pbr_timing_for_test(true);
            if step > 0 {
                assert_eq!(
                    viewport
                        .request_pbr_scene(
                            scene.clone(),
                            Viewport3DViewRevision::new(view_revision),
                            camera(true),
                        )
                        .unwrap(),
                    step != 4,
                );
            }
            r024_prepare(&mut viewport, &metrics);
            let charged = context.target_charges_for_test();
            assert_eq!(charged.0, pixels);
            assert!(charged.1 == steady || charged.1 == steady + POOL_BYTES);
            assert_eq!(viewport.hdr_swaps_for_test(surface), swaps);
            let direct = viewport.direct_proof_for_test(surface).unwrap();
            let timing = viewport.pbr_timing_for_test().unwrap().raster;
            let objects = viewport.capacity_objects_for_test(surface).unwrap();
            let groups = &objects.bindings[6..];
            assert_eq!(groups.len(), OCCURRENCES);
            assert_eq!(
                groups
                    .iter()
                    .collect::<std::collections::HashSet<_>>()
                    .len(),
                4
            );
            assert!(groups[2..28].iter().all(|g| g == &groups[2]));
            assert!(groups[28..].iter().all(|g| g == &groups[28]));
            if let Some(prior) = &previous_groups {
                if step == 4 {
                    assert_eq!(prior, groups);
                    assert_eq!(timing.material_group2_creations, 0);
                } else {
                    assert!(groups.iter().zip(prior).all(|(new, old)| new != old));
                    assert_eq!(timing.material_group2_creations, 4);
                }
            }
            let alignment = gpu
                .device
                .limits()
                .min_uniform_buffer_offset_alignment
                .max(16);
            for (offsets, size, arena) in [
                (&objects.material_offsets, 64u32, &objects.buffers[2]),
                (&objects.object_offsets, 112u32, &objects.buffers[1]),
            ] {
                let stride = size.div_ceil(alignment) * alignment;
                assert_eq!(offsets.len(), OCCURRENCES);
                assert!(
                    offsets
                        .iter()
                        .copied()
                        .eq((0..OCCURRENCES as u32).map(|i| i * stride))
                );
                assert_eq!(arena.size(), OCCURRENCES as u64 * u64::from(stride));
            }
            previous_groups = Some(groups.to_vec());
            assert_eq!(
                (timing.direct_slots_reused, timing.direct_slots_rebuilt),
                match step {
                    2 => (OCCURRENCES - 1, 1),
                    3 => (OCCURRENCES, 0),
                    _ => (0, 0),
                }
            );
            if let Some(prior) = previous_direct.as_ref() {
                assert_eq!(direct.same_source_basis(prior), matches!(step, 1 | 4));
                assert_eq!(direct.pool_identity == prior.pool_identity, step == 4);
            }
            if matches!(step, 2 | 3) {
                assert_eq!(
                    viewport.assert_direct_full_parity_for_test(surface),
                    (6_480, 19_440)
                );
            }
            assert_eq!(direct.faces, [0, 1, 2]);
            assert_eq!(direct.passes_encoded, 3);
            assert_eq!(direct.primary_and_face_bytes.len(), OCCURRENCES);
            assert!(
                direct
                    .primary_and_face_bytes
                    .iter()
                    .all(|bytes| *bytes == (36 * 52, 36 * 12))
            );
            let usage = context.resource_usage().unwrap();
            assert_eq!(usage.resident_geometry_bytes, 36 * (52 + 12));
            let dynamic = context.dynamic_state_accounting_for_test().unwrap();
            assert!(dynamic.retained_cpu_bytes > 0);
            assert!(dynamic.retained_cpu_bytes_high_water >= dynamic.retained_cpu_bytes);
            renderer.drain_pending_image_registrations();
            let id = viewport.target_texture_id_for_test(surface).unwrap();
            let binding = renderer.admit_image(id).unwrap();
            let front = viewport
                .status_for(surface)
                .unwrap()
                .pbr_committed()
                .unwrap();
            assert!(front.source().same_identity(&scene));
            if let Some(prior) = &previous_binding {
                assert_eq!(
                    prior.identity().texture_id(),
                    binding.identity().texture_id()
                );
                if step == 4 {
                    assert_eq!(prior.identity(), binding.identity());
                } else {
                    assert!(binding.identity().generation() > prior.identity().generation());
                    assert!(prior.availability().is_err());
                }
            }
            println!(
                "arch_floor_ledger N{n} step={step} view={view_revision} source={:?} serial={} swaps={swaps} registration={:?} geometry={:?} materials={:?} attachments={charged:?} resident_texture_bytes={} descriptor_cpu_bytes={} dynamic={dynamic:?}",
                scene.identity(),
                front.request_serial(),
                binding.identity(),
                fixture.geometry_generation,
                fixture.material_generations,
                usage.resident_texture_bytes,
                usage.retained_cpu_descriptor_bytes,
            );
            println!(
                "r025_floor_slots N{n} step={step} reused={} rebuilt={} incoming_cpu={} seed_cpu={} retained_cpu={} peak_retained_cpu={}",
                timing.direct_slots_reused,
                timing.direct_slots_rebuilt,
                timing.direct_slot_reserved_cpu_bytes,
                timing.direct_slot_seed_cpu_bytes,
                dynamic.retained_cpu_bytes,
                dynamic.retained_cpu_bytes_high_water,
            );
            previous_binding = Some(binding);
            previous_direct = Some(direct);
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), (pixels, steady));
        }
        drop(previous_groups);
        viewport.prepare_custom_render(&inactive_metrics(355_540 + n, width, height));
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 16 * pixels));
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
        assert!(previous_binding.unwrap().availability().is_err());
        drop((viewport, scene));
        let retired = context.dynamic_state_accounting_for_test().unwrap();
        assert_eq!(retired.retained_model_states, 0);
        assert_eq!(retired.retained_cpu_bytes, 0);
        println!(
            "arch_floor_ledger N{n} retirement final_pair={} until renderer unregister, attachments=0 retained_dynamic_cpu=0",
            16 * pixels,
        );
    }
}

#[cfg(target_os = "macos")]
#[test]
fn r025_incremental_optional_seed_denial_preserves_full_path_and_last_good() {
    use crate::three_d::pbr::PbrError3D;
    use arch_floor_source::{EXTENT, FloorSource, camera};

    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let gpu = renderer.gpu_resources();
    let [w, h] = EXTENT;
    let metrics = active_metrics(355_548, w, h, 2.0);
    let surface = metrics.surface_id;
    let new_floor = |context: Arc<Context3D>| {
        let fixture = FloorSource::admit(&context).unwrap();
        let scene = fixture.scene(&context, SampleCount3D::ONE, 1).unwrap();
        let mut viewport = Viewport3D::new_pbr(
            context,
            scene.clone(),
            Viewport3DViewRevision::new(1),
            camera(false),
        )
        .unwrap();
        viewport.set_pbr_timing_for_test(true);
        r024_prepare(&mut viewport, &metrics);
        (fixture, scene, viewport)
    };
    let baseline = Arc::new(Context3D::new(gpu.clone()).unwrap());
    let (_, _, viewport) = new_floor(baseline.clone());
    let seeded = viewport
        .pbr_timing_for_test()
        .unwrap()
        .raster
        .direct_slot_seed_cpu_bytes;
    assert!(seeded > 0);
    let charged = baseline.dynamic_state_accounting_for_test().unwrap();
    // The seed reservation coexists with the fully reserved flat preparation.
    let flat_peak = charged.retained_cpu_bytes_high_water - seeded;
    drop(viewport);
    renderer.drain_pending_image_registrations();
    gpu.device.poll(wgpu::PollType::Wait).unwrap();

    let mut policy = PolicyLimits3D::conservative();
    policy.max_retained_dynamic_cpu_bytes = flat_peak;
    let context = Arc::new(Context3D::with_policy(gpu.clone(), policy).unwrap());
    let (mut fixture, scene, mut viewport) = new_floor(context.clone());
    assert_eq!(
        viewport
            .pbr_timing_for_test()
            .unwrap()
            .raster
            .direct_slot_seed_cpu_bytes,
        0
    );
    assert_eq!(
        viewport.assert_direct_full_parity_for_test(surface),
        (6_480, 19_440)
    );
    renderer.drain_pending_image_registrations();
    let image = viewport.target_texture_id_for_test(surface).unwrap();
    let binding = renderer.admit_image(image).unwrap();
    let swaps = viewport.hdr_swaps_for_test(surface);
    let previous = viewport
        .status_for(surface)
        .unwrap()
        .pbr_committed()
        .unwrap();
    let previous_serial = previous.request_serial();
    assert!(previous.source().same_identity(&scene));

    fixture.move_fixture();
    let next = fixture.scene(&context, SampleCount3D::ONE, 2).unwrap();
    viewport.set_pbr_timing_for_test(true);
    assert!(
        viewport
            .request_pbr_scene(next, Viewport3DViewRevision::new(1), camera(false))
            .unwrap()
    );
    viewport.prepare_custom_render(&metrics);
    assert!(matches!(
        viewport.material_failure_for_test(surface),
        Some(PbrError3D::Context(Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::RetainedDynamicCpuBytes,
            ..
        }))
    ));
    let timing = viewport.pbr_timing_for_test().unwrap().raster;
    assert_eq!(
        (timing.direct_slots_reused, timing.direct_slots_rebuilt),
        (0, 0)
    );
    assert_eq!(viewport.hdr_swaps_for_test(surface), swaps);
    let previous = viewport
        .status_for(surface)
        .unwrap()
        .pbr_committed()
        .unwrap();
    assert_eq!(previous.request_serial(), previous_serial);
    assert!(previous.source().same_identity(&scene));
    assert!(binding.availability().is_ok());
    println!(
        "r025_flat_budget cap={flat_peak} denied_optional_seed={seeded} successor={:?}",
        viewport.material_failure_for_test(surface)
    );
}

#[test]
fn hal375_zero_view_keeps_ordinary_clipped_pixels_and_schedule() {
    use crate::core::layout::FlexParams;
    use crate::core::paint::LAYER_OVERLAY;
    use crate::core::scene::{ClipNode, Color, RoundedCorners};
    use crate::prelude::{Flex, Label};
    use crate::renderer::sdf_frame_custody::SdfFramePlan;

    let mut renderer =
        pollster::block_on(WgpuRenderer::new_headless()).expect("actual Metal renderer");
    let gpu = renderer.gpu_resources();
    let (w, h) = (96, 72);
    let rect = RectF::new(0.0, 0.0, w as f32, h as f32);
    let mut compositor = Compositor::new(rect);
    let surface = compositor.create_surface(0, rect, SceneKey::BASE);
    renderer
        .register_headless_render_target(surface, (w, h), 1.0)
        .unwrap();
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("HAL375 ordinary registered Image"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    gpu.queue.write_texture(
        texture.as_image_copy(),
        &[255, 0, 0, 255],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: None,
            rows_per_image: None,
        },
        texture.size(),
    );
    let texture_id = crate::utils::id::WidgetInternalId::new().raw();
    renderer.register_image_from_view(texture_id, texture.create_view(&Default::default()));

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    tree.add_child(root, Box::new(Label::new("Ordinary Label")), None, 0);
    let mut harness = RetainedSceneTestHarness::new();
    let snapshot =
        CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(w, h), 1.0).unwrap();
    let mut frame = |renderer: &mut WgpuRenderer, tree: &mut WidgetTree| {
        let retained = harness.frame_with_custom_render_target(
            tree,
            root,
            Constraints::tight(rect.size()),
            &Theme::default(),
            renderer.text_engine_mut(),
            &IconRegistry::new(&[]),
            snapshot,
        );
        let mut image = SceneBuilder::new();
        image.push_image(
            RectF::new(8.0, 28.0, 52.0, 32.0),
            texture_id,
            RectF::new(0.0, 0.0, 1.0, 1.0),
            Color::WHITE,
            LAYER_CONTENT,
            None,
        );
        let mut overlay = SceneBuilder::new();
        overlay.push_rect(
            RectF::new(24.0, 36.0, 10.0, 10.0),
            Color::WHITE,
            LAYER_OVERLAY,
            None,
        );
        let mut scene = SceneGraph::new();
        scene.root = retained.scene_root;
        scene.root.push(SceneNode::Clip(ClipNode {
            rect: RectF::new(12.0, 30.0, 46.0, 26.0),
            rounded: Some(RoundedCorners::uniform(6.0)),
            children: image.build().root,
            z_index: LAYER_CONTENT,
            key: None,
        }));
        scene.root.extend(overlay.build().root);
        renderer.advance_frame();
        let frame = renderer.frame_counter();
        let mut occurrences = harness
            .custom_render_presentation_bindings_mut()
            .begin_materialization_for_test(frame);
        let draw_plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
            &std::collections::HashMap::from([(surface, scene)]),
            compositor.snapshot_multi(),
            &mut MeshCache::new(),
            &mut occurrences,
            |_| 1.0,
            frame,
        ).expect("scene must satisfy DrawPlan Build admission");
        renderer
            .compile_sdf_frame_with_presentation_bindings(
                SdfFramePlan::new(draw_plan, Default::default()),
                None,
                occurrences.freeze(),
            )
            .unwrap()
            .expect_ready("native Compile must be ready")
    };
    let plain = frame(&mut renderer, &mut tree);
    let data = plain.plan().surface_compiled_data(surface).unwrap();
    let text = data.text_realization().outcome().clone();
    assert!(text.is_complete());
    assert!(plain.companion_work().next().is_none());
    let commands = data.draw_commands.clone();
    let pixels = read_compiled_surface_pixels(&renderer, plain.plan(), surface, w, h);
    assert_eq!(
        pixels[(40 * w + 28) as usize],
        [255; 4],
        "ordinary overlay draws above Image"
    );
    assert_eq!(
        pixels[(42 * w + 40) as usize],
        [255, 0, 0, 255],
        "ordinary Image draws inside clip"
    );
    assert_ne!(
        pixels[(30 * w + 12) as usize],
        [255, 0, 0, 255],
        "rounded clip masks the corner"
    );

    let context = Arc::new(Context3D::new(gpu).unwrap());
    let source = context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            StructuralRevision::new(1),
            Vec::new(),
        ))
        .unwrap();
    let model = context
        .admit_model_state(
            &source,
            ModelStateDescriptor::new(ModelRevision::new(1), Vec::new()),
        )
        .unwrap();
    let viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        hal374_flat_view(),
        source,
        model,
        SampleCount3D::FOUR,
    )
    .unwrap();
    let inactive = tree.add_child(root, Box::new(viewport), None, 1);
    tree.set_flex(inactive, FlexParams::fixed(0.0));
    let before = custom_render_audit::snapshot();
    let after = frame(&mut renderer, &mut tree);
    assert_eq!(custom_render_audit::snapshot(), before);
    assert_eq!(context.target_charges_for_test(), (0, 0));
    assert_eq!(
        tree_viewport(&tree, inactive)
            .status_for(surface)
            .unwrap()
            .state(),
        Viewport3DLifecycleState::Inactive
    );
    assert!(after.companion_work().next().is_none());
    let data = after.plan().surface_compiled_data(surface).unwrap();
    assert_eq!(data.text_realization().outcome(), &text);
    assert_eq!(data.draw_commands, commands);
    assert_eq!(
        after.plan().render_graph_topology.execution_order().len(),
        2
    );
    assert_eq!(
        read_compiled_surface_pixels(&renderer, after.plan(), surface, w, h),
        pixels
    );
}

#[test]
fn hal375_canonical_depth_sample_usage_n1_n4() {
    let (renderer, _, _) = setup(PolicyLimits3D::conservative()).expect("actual Metal renderer");
    let gpu = renderer.gpu_resources();
    assert!(gpu.device.features().is_empty());
    let usages = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let format = wgpu::TextureFormat::Depth32Float;
    let capabilities = format.guaranteed_format_features(gpu.device.features());
    assert!(capabilities.allowed_usages.contains(usages));
    for n in [1, 4] {
        assert!(capabilities.flags.sample_count_supported(n));
        gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let depth = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("HAL375 exact canonical depth format and usage"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: n,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: usages,
            view_formats: &[],
        });
        let view = depth.create_view(&Default::default());
        let depth_type = if n == 1 {
            "texture_depth_2d"
        } else {
            "texture_depth_multisampled_2d"
        };
        let sample = if n == 1 { "0" } else { "i32(i)" };
        let source = format!(
            r#"
@group(0) @binding(0) var depth: {depth_type};
@group(0) @binding(1) var<storage, read_write> output: array<f32>;
@compute @workgroup_size(1) fn main() {{
    for (var i = 0u; i < {n}u; i += 1u) {{
        output[i] = textureLoad(depth, vec2<i32>(0), {sample});
    }}
}}
"#
        );
        let module = gpu
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("HAL375 actual depth loads"),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
        let pipeline = gpu
            .device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("HAL375 sampled depth feasibility"),
                layout: None,
                module: &module,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            });
        let size = u64::from(n) * 4;
        let output = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let binding = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: output.as_entire_binding(),
                },
            ],
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("HAL375 real depth producer"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.625),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        }));
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &binding, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&output, 0, &readback, 0, size);
        let error = pollster::block_on(gpu.device.pop_error_scope());
        assert!(error.is_none(), "N{n} depth usage/load refused: {error:?}");
        let submission = gpu.queue.submit(Some(encoder.finish()));
        let slice = readback.slice(..);
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        slice.map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
        gpu.device
            .poll(wgpu::PollType::wait_for(submission))
            .unwrap();
        rx.recv().unwrap().unwrap();
        let bytes = slice.get_mapped_range();
        let depths: &[f32] = bytemuck::cast_slice(&bytes);
        assert_eq!(depths, &vec![0.625; n as usize]);
        eprintln!("HAL375 actual Metal Features::empty N{n} Depth32Float loads {depths:?}");
    }
}

#[test]
fn hal374_actual_private_programs_n1_n4() {
    let (_renderer, context, _) =
        setup(PolicyLimits3D::conservative()).expect("actual Metal renderer");
    for samples in [1, 4] {
        crate::three_d::validate_outline_programs_for_test(&context, samples).unwrap();
    }
}

fn hal374_cube_geometry(context: &Context3D) -> crate::three_d::PbrGeometry3D {
    use crate::three_d as a;
    let id = a::PbrOriginalIdentity3D {
        source: 374001,
        revision: 1,
        node: 0,
        mesh: 0,
        primitive: 0,
    };
    let mut original = Vec::new();
    let mut render = Vec::new();
    let mut triangles = Vec::new();
    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        for sign in [-1.0, 1.0] {
            let mut normal = [0.0; 3];
            normal[axis] = sign;
            let mut tangent = [0.0, 0.0, 0.0, 1.0];
            tangent[u] = 1.0;
            let mut corners = [[0.0; 3]; 4];
            for (corner, (x, y)) in
                corners
                    .iter_mut()
                    .zip([(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)])
            {
                corner[axis] = sign * 0.5;
                corner[u] = x;
                corner[v] = y;
            }
            let order = if sign > 0.0 {
                [0, 1, 2, 0, 2, 3]
            } else {
                [0, 2, 1, 0, 3, 2]
            };
            for i in order {
                original.push(a::PbrOriginalVertex3D {
                    position: corners[i],
                    normal,
                    uv0: None,
                    color: None,
                });
                render.push(a::PbrVertex3D {
                    position: corners[i],
                    normal,
                    uv0: [0.0; 2],
                    color: [255; 4],
                    tangent,
                });
            }
            for _ in 0..2 {
                let triangle = triangles.len();
                triangles.push(a::PbrTriangleCertificate3D {
                    original: id,
                    triangle,
                    certificate_identity: 374010 + triangle as u64,
                    certificate_revision: 1,
                    frame: a::PbrFrameCertificate3D::NormalOnly {
                        separator: normal.map(f64::from),
                        lower: [0.5; 3],
                    },
                });
            }
        }
    }
    let mapping = (0..render.len() as u32).collect();
    context
        .admit_pbr_geometry(
            a::PbrGeometryDescriptor3D {
                original: a::PbrOriginalGeometry3D {
                    identity: id,
                    vertices: original.into(),
                    indices: GeometryIndices::Unindexed,
                    signed_tangents: Arc::from([]),
                    tangent_provenance: a::PbrTangentProvenance3D::Authored,
                },
                render: render.into(),
                render_indices: GeometryIndices::Unindexed,
                render_vertex_sources: mapping,
                triangles: triangles.into(),
                mapped: false,
                maximum_certificate_bytes: 65536,
                maximum_verification_items: 10000,
            },
            None,
        )
        .unwrap()
}

fn hal374_scene(context: &Context3D, n: u32) -> crate::three_d::PbrScene3D {
    hal374_scene_control(context, n, false)
}

fn hal374_scene_control(
    context: &Context3D,
    n: u32,
    emission_control: bool,
) -> crate::three_d::PbrScene3D {
    use crate::three_d as a;
    let geometry = hal374_cube_geometry(context);
    let mut packets = Vec::new();
    for (slot, color) in [
        [0.88, 0.27, 0.055, 1.0],
        [0.045, 0.34, 0.88, 1.0],
        [0.3, 0.32, 0.35, 1.0],
    ]
    .into_iter()
    .enumerate()
    {
        let mut material =
            a::PbrMaterialDescriptor3D::new(374100 + slot as u64, 1, a::PbrSamplingFamily3D::V1);
        material.base_rgba = color;
        material.metallic = 0.15;
        material.roughness = 0.65;
        if emission_control {
            material.emissive_rgb = match slot {
                0 => [0.2, 0.0, 0.0],
                1 => [0.0, 0.4, 0.0],
                _ => [0.0, 0.0, 0.6],
            };
        }
        let material = context.admit_pbr_material(material, None).unwrap();
        packets.push(a::PbrDrawPacket3D {
            geometry: geometry.clone(),
            material,
            raster: RasterMode::SingleSided,
            // Deliberately not occurrence order: selection must NEVER use this.
            stable_ordinal: 900 - slot as u64,
        });
    }
    let snapshot = context
        .admit_pbr_snapshot(StructuralRevision::new(1), packets)
        .unwrap();
    let pitch = 0.19f32;
    let yaw = -0.27f32;
    let rotation = Orientation3::try_from_xyzw(pitch.sin(), 0.0, 0.0, pitch.cos())
        .unwrap()
        .compose_local(Orientation3::try_from_xyzw(0.0, yaw.sin(), 0.0, yaw.cos()).unwrap())
        .unwrap();
    let placement = |p: [f64; 3], scale: [f32; 3]| {
        ModelPlacement3::try_new(
            WorldPoint3::try_new(p[0], p[1], p[2]).unwrap(),
            rotation,
            PositiveScale3::try_new(scale[0], scale[1], scale[2]).unwrap(),
        )
        .unwrap()
    };
    let model = context
        .admit_pbr_model(
            &snapshot,
            ModelRevision::new(1),
            vec![
                placement([-0.70, 0.0, 0.0], [1.1, 1.1, 1.1]),
                placement([0.70, 0.0, 0.0], [1.0, 1.0, 1.0]),
                // Its complete source z interval is in front of both selected cubes,
                // giving a non-ambiguous foreground-depth oracle, not a bias change.
                placement([0.0, 0.0, 2.0], [0.35, 1.6, 0.2]),
            ],
        )
        .unwrap();
    let inv = 14.0f64.sqrt().recip();
    let direct = if emission_control {
        None
    } else {
        Some(
            a::PbrDirectSource3D::capture(
                a::PbrDirectDescriptor3D {
                    identity: 374200,
                    revision: 1,
                    meters_per_scene_unit: 1.0,
                    directional: Some(a::PbrDirectionalLight3D {
                        surface_to_source: [-1.0, 2.0, 3.0].map(|v| v * inv),
                        irradiance: [3.0, 2.8, 2.5],
                        shadow_far_m: 24.0,
                    }),
                    points: Arc::from([a::PbrPointLight3D {
                        position: WorldPoint3::try_new(3.0, 1.0, 4.0).unwrap(),
                        intensity: [6.0, 8.0, 10.0],
                        radius_m: 0.5,
                        range_m: 24.0,
                    }]),
                    spots: Arc::from([]),
                },
                &snapshot,
                &model,
            )
            .unwrap(),
        )
    };
    // Same source bound as the accepted true-box native fixture: r=.65,
    // f*cos<3.21 and incident RGB<=3+10/.5²=43, giving RGB<139<256.
    context
        .admit_pbr_scene(a::PbrSceneDescriptor3D {
            snapshot,
            model,
            hdr: a::PbrHdrSource3D {
                identity: 374300 + u64::from(emission_control),
                revision: 1,
                exposure_ev: 0.0,
                maximum_rgb: if emission_control {
                    [0.2, 0.4, 0.6]
                } else {
                    [256.0; 3]
                },
            },
            samples: SampleCount3D::try_new(n).unwrap(),
            direct,
            indirect: None,
        })
        .unwrap()
}

fn hal374_view() -> ViewDescriptor3 {
    ViewDescriptor3::new(
        RigidPose3::new(
            WorldPoint3::try_new(0.0, 0.0, 5.0).unwrap(),
            Orientation3::identity(),
        ),
        PerspectiveProjection::try_finite(45.0f32.to_radians(), 0.1, 20.0)
            .unwrap()
            .into(),
    )
}

fn hal374_half_pixels(
    texture: &wgpu::Texture,
    gpu: &crate::renderer::wgpu_renderer::GpuResources,
) -> Vec<[u16; 4]> {
    let row = (texture.width() * 8).div_ceil(256) * 256;
    let bytes = u64::from(row) * u64::from(texture.height());
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("HAL374 exact full FP16 proof"),
        size: bytes,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(texture.height()),
            },
        },
        wgpu::Extent3d {
            width: texture.width(),
            height: texture.height(),
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    rx.recv().unwrap().unwrap();
    let mapped = buffer.slice(..).get_mapped_range();
    let mut result = Vec::new();
    for y in 0..texture.height() {
        for x in 0..texture.width() {
            let at = (y * row + x * 8) as usize;
            result.push(std::array::from_fn(|c| {
                u16::from_le_bytes(mapped[at + c * 2..at + c * 2 + 2].try_into().unwrap())
            }));
        }
    }
    drop(mapped);
    buffer.unmap();
    result
}

fn hal374_float_samples(
    texture: &wgpu::Texture,
    gpu: &crate::renderer::wgpu_renderer::GpuResources,
) -> Vec<[f32; 4]> {
    let n = texture.sample_count();
    let width = texture.width();
    let height = texture.height();
    let ty = if n == 1 {
        "texture_2d<f32>"
    } else {
        "texture_multisampled_2d<f32>"
    };
    let load = if n == 1 {
        "textureLoad(tex,vec2<i32>(id.xy),0)"
    } else {
        "textureLoad(tex,vec2<i32>(id.xy),i32(s))"
    };
    let source = format!(
        r#"
@group(0) @binding(0) var tex:{ty};
@group(0) @binding(1) var<storage,read_write> values:array<vec4<f32>>;
@compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id:vec3<u32>) {{
 if id.x>={width}u||id.y>={height}u {{return;}}
 for(var s=0u;s<{n}u;s++){{values[(id.y*{width}u+id.x)*{n}u+s]={load};}}
}}
"#
    );
    let module = gpu
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("HAL374 read-only actual sample observation"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
    let layout = gpu
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: n == 4,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
    let pipeline_layout = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
    let pipeline = gpu
        .device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
    let size = u64::from(width) * u64::from(height) * u64::from(n) * 16;
    let output = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let view = texture.create_view(&Default::default());
    let binding = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: output.as_entire_binding(),
            },
        ],
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &binding, &[]);
        pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
    }
    encoder.copy_buffer_to_buffer(&output, 0, &readback, 0, size);
    gpu.queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    rx.recv().unwrap().unwrap();
    let data = readback.slice(..).get_mapped_range();
    let values = data
        .chunks_exact(16)
        .map(|v| {
            std::array::from_fn(|i| f32::from_le_bytes(v[i * 4..i * 4 + 4].try_into().unwrap()))
        })
        .collect();
    drop(data);
    readback.unmap();
    values
}

fn hal374_half(v: u16) -> f32 {
    let e = (v >> 10) & 31;
    let f = v & 1023;
    assert_eq!(v >> 15, 0);
    assert_ne!(e, 31);
    if e == 0 {
        f32::from(f) * 2.0f32.powi(-24)
    } else {
        (1.0 + f32::from(f) / 1024.0) * 2.0f32.powi(i32::from(e) - 15)
    }
}

fn hal374_flat_source(context: &Context3D, n: u32, mask: bool) -> crate::three_d::PbrScene3D {
    flat_pbr_fixture(context, n, mask.then_some((1.0, 0.0, 1.0)), false)
}

fn flat_pbr_fixture(
    context: &Context3D,
    n: u32,
    mask: Option<(f32, f64, f32)>,
    shared_occurrence: bool,
) -> crate::three_d::PbrScene3D {
    use crate::three_d::*;
    let id = PbrOriginalIdentity3D {
        source: 374400,
        revision: 1,
        node: 0,
        mesh: 0,
        primitive: 0,
    };
    let points = [
        [-1., -1., 0.],
        [1., -1., 0.],
        [-1., 1., 0.],
        [1., -1., 0.],
        [1., 1., 0.],
        [-1., 1., 0.],
    ];
    let geometry = context
        .admit_pbr_geometry(
            PbrGeometryDescriptor3D {
                original: PbrOriginalGeometry3D {
                    identity: id,
                    vertices: points
                        .map(|position| PbrOriginalVertex3D {
                            position,
                            normal: [0., 0., 1.],
                            uv0: None,
                            color: None,
                        })
                        .into(),
                    indices: GeometryIndices::Unindexed,
                    signed_tangents: Arc::from([]),
                    tangent_provenance: PbrTangentProvenance3D::Authored,
                },
                render: points
                    .map(|position| PbrVertex3D {
                        position,
                        normal: [0., 0., 1.],
                        uv0: [0.; 2],
                        color: [255; 4],
                        tangent: [1., 0., 0., 1.],
                    })
                    .into(),
                render_indices: GeometryIndices::Unindexed,
                render_vertex_sources: Arc::from([0, 1, 2, 3, 4, 5]),
                triangles: (0..2)
                    .map(|triangle| PbrTriangleCertificate3D {
                        original: id,
                        triangle,
                        certificate_identity: 374401 + triangle as u64,
                        certificate_revision: 1,
                        frame: PbrFrameCertificate3D::NormalOnly {
                            separator: [0., 0., 1.],
                            lower: [0.5; 3],
                        },
                    })
                    .collect(),
                mapped: false,
                maximum_certificate_bytes: 65536,
                maximum_verification_items: 1000,
            },
            None,
        )
        .unwrap();
    let mut material = PbrMaterialDescriptor3D::new(374410, 1, PbrSamplingFamily3D::V1);
    material.emissive_rgb = [0.125, 0.25, 0.5];
    let material = context.admit_pbr_material(material, None).unwrap();
    let mut packets = vec![PbrDrawPacket3D {
        geometry: geometry.clone(),
        material,
        raster: RasterMode::SingleSided,
        stable_ordinal: 999,
    }];
    let mut placements = vec![
        ModelPlacement3::try_new(
            WorldPoint3::origin(),
            Orientation3::identity(),
            PositiveScale3::one(),
        )
        .unwrap(),
    ];
    if shared_occurrence {
        packets.push(PbrDrawPacket3D {
            geometry: geometry.clone(),
            material: packets[0].material.clone(),
            raster: RasterMode::SingleSided,
            stable_ordinal: 727,
        });
        placements.push(
            ModelPlacement3::try_new(
                WorldPoint3::try_new(0.55, 0.0, 0.125).unwrap(),
                Orientation3::identity(),
                PositiveScale3::try_new(0.25, 0.25, 0.25).unwrap(),
            )
            .unwrap(),
        );
    }
    if let Some((opacity, y, height)) = mask {
        let mut descriptor = PbrMaterialDescriptor3D::new(374411, 1, PbrSamplingFamily3D::V1);
        descriptor.alpha_mode = PbrAlphaMode3D::Mask;
        descriptor.base_rgba[3] = opacity;
        let material = context.admit_pbr_material(descriptor, None).unwrap();
        packets.push(PbrDrawPacket3D {
            geometry,
            material,
            raster: RasterMode::SingleSided,
            stable_ordinal: 123,
        });
        placements.push(
            ModelPlacement3::try_new(
                WorldPoint3::try_new(0., y, 1.).unwrap(),
                Orientation3::identity(),
                PositiveScale3::try_new(height, height, height).unwrap(),
            )
            .unwrap(),
        );
    }
    let snapshot = context
        .admit_pbr_snapshot(StructuralRevision::new(1), packets)
        .unwrap();
    let model = context
        .admit_pbr_model(&snapshot, ModelRevision::new(1), placements)
        .unwrap();
    context
        .admit_pbr_scene(PbrSceneDescriptor3D {
            snapshot,
            model,
            hdr: PbrHdrSource3D {
                identity: 374420,
                revision: 1,
                exposure_ev: 0.,
                maximum_rgb: [0.125, 0.25, 0.5],
            },
            samples: SampleCount3D::try_new(n).unwrap(),
            direct: None,
            indirect: None,
        })
        .unwrap()
}

fn hal374_flat_view() -> ViewDescriptor3 {
    ViewDescriptor3::new(
        RigidPose3::new(
            WorldPoint3::try_new(0., 0., 5.).unwrap(),
            Orientation3::identity(),
        ),
        crate::three_d::OrthographicProjection::try_new(4., 1., 9.)
            .unwrap()
            .into(),
    )
}

#[test]
fn hal375_registered_mask_depth_gates_real_surface_text_n1_n4() {
    use crate::core::math::Point;
    use crate::core::scene::{ClipNode, Color, TextNode};
    use crate::renderer::sdf_frame_custody::SdfFramePlan;
    use crate::three_d::PbrSpatialHudAnchor3D;
    use std::num::NonZeroU64;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Occurrence {
        Current,
        Missing,
        Duplicate,
        Clipped,
        WrongScale,
        RetiredRegistration,
        SmallAtlas,
    }

    for (samples, scale, mask, expected) in [
        (1, 1.0, (1.0, 0.0, 1.0), [1, 1, 0, 0, 0]),
        (4, 2.0, (1.0, 0.0, 1.0), [1, 1, 0, 0, 0]),
        (1, 1.0, (0.0, 0.0, 1.0), [1, 1, 1, 1, 1]),
        (4, 1.25, (0.0, 0.0, 1.0), [1, 1, 1, 1, 1]),
        // At 600 logical pixels high and a 4-unit vertical view the thin
        // foreground Mask spans y≈297. Anchor y=300, label ends at y=294.
        (1, 1.0, (1.0, 0.02, 0.009), [1, 1, 0, 1, 1]),
        (4, 1.25, (1.0, 0.02, 0.009), [1, 1, 0, 1, 1]),
    ] {
        let (mut renderer, context, _) = setup(PolicyLimits3D::conservative()).unwrap();
        let gpu = renderer.gpu_resources();
        assert!(gpu.device.features().is_empty());
        let scene = flat_pbr_fixture(&context, samples, Some(mask), true);
        let anchor = |id, packet_slot, x, y, z, text| PbrSpatialHudAnchor3D {
            label_id: NonZeroU64::new(id).unwrap(),
            packet_slot,
            world: WorldPoint3::try_new(x, y, z).unwrap(),
            text: Arc::from(text),
        };
        let anchors = [
            anchor(1, 0, -0.55, 0.2, 2.0, "Original"),
            anchor(2, 1, 0.55, 0.2, 2.0, "Shared mesh"),
            anchor(3, 0, 0.0, 0.0, 0.5, "Blocked"),
            anchor(4, 2, 0.55, -0.40, 1.0, "Depth tie"),
            // Anchor and leader are below the full Mask. Only the label box crosses it.
            anchor(5, 1, -0.55, -1.08, 0.5, "Box blocked"),
        ];
        assert!(
            context
                .admit_pbr_spatial_hud(&scene, &[anchors[0].clone(), anchors[0].clone()])
                .is_err()
        );
        assert!(
            context
                .admit_pbr_spatial_hud(&scene, &[anchor(6, 3, 0.0, 0.0, 2.0, "Bad slot")])
                .is_err()
        );
        assert!(
            context
                .admit_pbr_spatial_hud(&scene, &[anchor(6, 0, 0.0, 0.0, 2.0, "Two\nlines")])
                .is_err()
        );
        let hud = context.admit_pbr_spatial_hud(&scene, &anchors).unwrap();
        let mut viewport = Viewport3D::new_pbr(
            context.clone(),
            scene.clone(),
            Viewport3DViewRevision::new(1),
            hal374_flat_view(),
        )
        .unwrap();
        assert!(viewport.request_pbr_spatial_hud(Some(hud.clone())).unwrap());
        assert!(!viewport.request_pbr_spatial_hud(Some(hud.clone())).unwrap());
        let rect = RectF::new(0.0, 0.0, 800.0, 600.0);
        let mut compositor = Compositor::new(rect);
        let surface = compositor.create_surface(0, rect, SceneKey::BASE);
        let w = (rect.width * scale) as u32;
        let h = (rect.height * scale) as u32;
        renderer
            .register_headless_render_target(surface, (w, h), scale)
            .unwrap();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(viewport), None, 0);
        let mut harness = RetainedSceneTestHarness::new();
        let theme = Theme::default();
        let icons = IconRegistry::new(&[]);
        let mut render = |renderer: &mut WgpuRenderer, tree: &mut WidgetTree, occurrence| {
            tree.mark_paint_dirty(root);
            let frame = harness.frame_with_custom_render_target(
                tree,
                root,
                Constraints::tight(rect.size()),
                &theme,
                renderer.text_engine_mut(),
                &icons,
                CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(w, h), scale).unwrap(),
            );
            renderer.drain_pending_image_registrations();
            let mut data = SceneGraph::new();
            data.root = frame.scene_root;
            match occurrence {
                Occurrence::Missing => data.root.clear(),
                Occurrence::Duplicate => data.root.extend(data.root.clone()),
                Occurrence::Clipped => {
                    let children = std::mem::take(&mut data.root);
                    data.root.push(SceneNode::Clip(ClipNode {
                        rect: RectF::new(-20.0, -20.0, 10.0, 10.0),
                        rounded: None,
                        children,
                        z_index: LAYER_CONTENT,
                        key: None,
                    }));
                }
                Occurrence::RetiredRegistration => {
                    let id = tree_viewport(tree, root)
                        .custom_render_admission()
                        .unwrap()
                        .presentation_id();
                    let prepared = harness
                        .custom_render_presentation_bindings()
                        .prepared_companion_for_test(id, surface)
                        .unwrap();
                    // A new ordinary registration of the very same sampled
                    // view still cannot satisfy the old pin's generation.
                    renderer.register_image_from_view(
                        prepared.texture_id,
                        prepared.front.view().clone(),
                    );
                }
                Occurrence::Current | Occurrence::WrongScale | Occurrence::SmallAtlas => {}
            }
            data.root.push(SceneNode::Text(TextNode {
                binding: None,
                position: Point::new(20.0, 24.0),
                text: if occurrence == Occurrence::SmallAtlas {
                    "A"
                } else {
                    "Ordinary text"
                }
                .into(),
                font_size: 13.0,
                color: Color::WHITE,
                z_index: LAYER_CONTENT + 3,
                backgrounds: Vec::new(),
                key: None,
            }));
            renderer.advance_frame();
            let frame_counter = renderer.frame_counter();
            let mut occurrences = harness
                .custom_render_presentation_bindings_mut()
                .begin_materialization_for_test(frame_counter);
            let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
                &std::collections::HashMap::from([(surface, data)]),
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut occurrences,
                |_| {
                    if occurrence == Occurrence::WrongScale {
                        scale * 0.5
                    } else {
                        scale
                    }
                },
                frame_counter,
            ).expect("scene must satisfy DrawPlan Build admission");
            renderer
                .compile_sdf_frame_with_presentation_bindings(
                    SdfFramePlan::new(plan, Default::default()),
                    None,
                    occurrences.freeze(),
                )
                .unwrap()
                .expect_ready("native Compile must be ready")
        };
        let compiled = render(&mut renderer, &mut tree, Occurrence::Current);
        let data = &compiled.plan().surface_data[&surface];
        assert!(data.text_realization().outcome().is_complete());
        assert!(
            compiled.companion_refusals_for_test().is_empty(),
            "{:?}",
            compiled.companion_refusals_for_test()
        );
        let mut key = data
            .frame_batches
            .batches
            .iter()
            .find(|batch| batch.key.pipeline == PipelineId::Image)
            .unwrap()
            .key
            .clone();
        key.z_layer += 1;
        let leader = key.effective_order();
        key.z_layer += 1;
        assert_eq!(
            compiled.companion_draw_order_for_test(surface),
            [(true, leader), (false, key.effective_order())]
        );
        let decorated = read_surface_pixels(&renderer, w, h, |view| {
            renderer.encode_sdf_target_for_test(&compiled, surface, view)
        });
        let [(work_surface, work)] = compiled
            .companion_work()
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        assert_eq!(work_surface, surface);
        assert_eq!(
            work.read_visibility_for_test(&gpu),
            expected,
            "N{samples} at scale {scale}, Mask {mask:?}"
        );
        let canonical =
            hal374_half_pixels(tree_viewport(&tree, root).hdr_front_for_test(surface), &gpu);
        drop(compiled);
        if mask == (1.0, 0.0, 1.0) {
            for (case, expected_vertices, refused) in [
                (Occurrence::Missing, 0, false),
                (Occurrence::Duplicate, 8, false),
                (Occurrence::Clipped, 4, true),
                (Occurrence::WrongScale, 4, true),
            ] {
                let output = render(&mut renderer, &mut tree, case);
                assert!(output.companion_work().next().is_none(), "{case:?}");
                assert!(output.companion_draw_order_for_test(surface).is_empty());
                assert_eq!(
                    output.companion_refusals_for_test().len(),
                    usize::from(refused)
                );
                let data = output.plan().surface_compiled_data(surface).unwrap();
                assert!(data.text_realization().outcome().is_complete(), "{case:?}");
                assert_eq!(
                    data.frame_batches.total_image_vertices, expected_vertices,
                    "{case:?}"
                );
            }
        }
        assert!(
            tree.node_mut(root)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<Viewport3D>()
                .unwrap()
                .request_pbr_spatial_hud(None)
                .unwrap()
        );
        tree.mark_paint_dirty(root);
        let plain = render(&mut renderer, &mut tree, Occurrence::Current);
        assert!(
            plain
                .plan()
                .text_realization(surface)
                .unwrap()
                .outcome()
                .is_complete()
        );
        assert!(plain.companion_work().next().is_none());
        assert_eq!(
            hal374_half_pixels(tree_viewport(&tree, root).hdr_front_for_test(surface), &gpu),
            canonical
        );
        let original = read_compiled_surface_pixels(&renderer, plain.plan(), surface, w, h);
        let changed: Vec<_> = decorated
            .iter()
            .zip(&original)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| {
                (
                    ((i as u32 % w) as f32 / scale) as u32,
                    ((i as u32 / w) as f32 / scale) as u32,
                )
            })
            .collect();
        assert!(
            changed.len() > 100,
            "both glyph boxes must draw actual surface pixels"
        );
        if mask == (1.0, 0.0, 1.0) {
            assert!(
                changed
                    .iter()
                    .all(|&(x, y)| (260..540).contains(&x) && (205..275).contains(&y))
            );
            for center in [318, 482] {
                assert!(
                    changed
                        .iter()
                        .any(|&(x, y)| x.abs_diff(center) <= 2 && (265..270).contains(&y)),
                    "actual visible leader must reach its own anchor"
                );
            }
            let glyph_colors = decorated
                .iter()
                .zip(&original)
                .enumerate()
                .filter_map(|(i, (a, b))| {
                    let x = (i as u32 % w) as f32 / scale;
                    let y = (i as u32 / w) as f32 / scale;
                    (a != b && (273.0..362.0).contains(&x) && (230.0..263.0).contains(&y))
                        .then_some(a)
                })
                .collect::<std::collections::HashSet<_>>();
            assert!(
                glyph_colors.len() >= 3,
                "glyph ink and antialiasing must contribute actual surface pixels"
            );
        }
        let p = u64::from(w) * u64::from(h);
        assert_eq!(
            context.target_charges_for_test(),
            (p, p * (20 * u64::from(samples) + 16))
        );
        if samples == 1 && mask == (1.0, 0.0, 1.0) {
            use crate::core::{paragraph::TextStyle, text_engine::TextEngine, text_shaper::TextDirection};
            let rtl = "שלום";
            assert_eq!(TextDirection::detect(rtl), TextDirection::RightToLeft);
            let engine = renderer.text_engine_mut();
            let style = engine.resolve_text_style(&TextStyle { font_size: 13.0, ..Default::default() }).unwrap();
            let (_, missing) = engine.shape_bound_with_keys("\u{10ffff}", 13.0, &style.binding).unwrap();
            assert!(missing.iter().any(|key| key.glyph_id == 0));
            let (rtl_run, rtl_keys) = engine.shape_bound_with_keys(rtl, 13.0, &style.binding).unwrap();
            assert!(rtl_run.clusters.iter().all(|cluster| cluster.direction == TextDirection::RightToLeft));
            let rtl_supported = !rtl_keys.is_empty() && rtl_keys.iter().all(|key| key.glyph_id != 0);
            for (label, allowed) in [("m".repeat(65), false), ("\u{10ffff}".into(), false), (rtl.into(), rtl_supported)] {
                let anchor = PbrSpatialHudAnchor3D { text: Arc::from(label), ..anchors[0].clone() };
                let candidate = context.admit_pbr_spatial_hud(&scene, &[anchor]).unwrap();
                assert!(tree.node_mut(root).unwrap().widget.as_any_mut().downcast_mut::<Viewport3D>()
                    .unwrap().request_pbr_spatial_hud(Some(candidate)).unwrap());
                tree.mark_layout_dirty(root);
                let composed = render(&mut renderer, &mut tree, Occurrence::Current);
                let output = &composed.plan().surface_data[&surface];
                assert_eq!(
                    composed.companion_refusals_for_test().len(),
                    usize::from(!allowed)
                );
                assert_eq!(
                    output.text_realization().outcome(),
                    plain.plan().surface_data[&surface]
                        .text_realization()
                        .outcome()
                );
                assert_eq!(
                    read_surface_pixels(&renderer, w, h, |view| {
                        renderer.encode_sdf_target_for_test(&composed, surface, view)
                    }) != original,
                    allowed
                );
            }
            let (original_atlas, _) = renderer.text_atlas_size_for_test();
            // The HAL360 eviction control also uses a fixed 64px atlas.
            renderer.set_text_atlas_limits_for_test(64, 64);
            let candidate = context
                .admit_pbr_spatial_hud(
                    &scene,
                    &[PbrSpatialHudAnchor3D {
                        text: Arc::from("BCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"),
                        ..anchors[0].clone()
                    }],
                )
                .unwrap();
            let mut plain_pixels = None;
            for request in [None, Some(candidate)] {
                let optional = request.is_some();
                tree.node_mut(root)
                    .unwrap()
                    .widget
                    .as_any_mut()
                    .downcast_mut::<Viewport3D>()
                    .unwrap()
                    .request_pbr_spatial_hud(request)
                    .unwrap();
                tree.mark_layout_dirty(root);
                let output = render(&mut renderer, &mut tree, Occurrence::SmallAtlas);
                let required = output.plan().text_realization(surface).unwrap().outcome();
                assert!(required.is_complete(), "{required:?}");
                assert!(output.companion_work().next().is_none());
                let pixels = read_compiled_surface_pixels(&renderer, output.plan(), surface, w, h);
                if optional {
                    assert!(matches!(
                        output.companion_refusals_for_test(),
                        [(
                            _,
                            crate::three_d::PbrSourceError3D::Source {
                                cause: "optional HUD glyph working set exceeds atlas capacity",
                                ..
                            }
                        )]
                    ));
                    assert_eq!(plain_pixels.as_ref().unwrap(), &pixels);
                } else {
                    plain_pixels = Some(pixels);
                }
            }
            renderer.set_text_atlas_limits_for_test(
                original_atlas,
                gpu.device.limits().max_texture_dimension_2d,
            );
        }
        if mask == (1.0, 0.0, 1.0) {
            let mut changed_anchors = anchors[..2].to_vec();
            changed_anchors.extend([
                anchor(7, 0, 0.35, 0.0, 5.25, "Behind camera"),
                anchor(8, 0, 0.35, 0.0, 4.95, "Before near"),
                anchor(9, 0, 0.35, 0.0, -25.0, "After far"),
                anchor(10, 0, 30.0, 0.0, 1.0, "Offscreen"),
            ]);
            let changed_hud = context
                .admit_pbr_spatial_hud(&scene, &changed_anchors)
                .unwrap();
            let perspective = ViewDescriptor3::new(
                RigidPose3::new(
                    WorldPoint3::try_new(0.35, 0.0, 5.0).unwrap(),
                    Orientation3::identity(),
                ),
                PerspectiveProjection::try_finite(50.0f32.to_radians(), 0.1, 20.0)
                    .unwrap()
                    .into(),
            );
            let vp = tree
                .node_mut(root)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<Viewport3D>()
                .unwrap();
            assert!(
                vp.request_pbr_scene(scene.clone(), Viewport3DViewRevision::new(2), perspective)
                    .unwrap()
            );
            assert!(vp.request_pbr_spatial_hud(Some(changed_hud)).unwrap());
            tree.mark_layout_dirty(root);
            let moved = render(&mut renderer, &mut tree, Occurrence::Current);
            let moved_pixels = read_surface_pixels(&renderer, w, h, |view| {
                renderer.encode_sdf_target_for_test(&moved, surface, view)
            });
            assert_ne!(decorated, moved_pixels);
            let visible = moved
                .companion_work()
                .find_map(|(target, work)| {
                    (target == surface).then(|| work.read_visibility_for_test(&gpu))
                })
                .unwrap();
            assert_eq!(
                visible,
                [1, 1, 0, 0, 0, 0],
                "same immutable source with perspective and all rejection planes"
            );
            let stale = render(&mut renderer, &mut tree, Occurrence::RetiredRegistration);
            assert!(stale.companion_work().next().is_none());
            assert_eq!(stale.companion_refusals_for_test().len(), 1);
            let ordinary = stale.plan().surface_compiled_data(surface).unwrap();
            assert!(ordinary.text_realization().outcome().is_complete());
            assert_eq!(ordinary.frame_batches.total_image_vertices, 4);
        }
        eprintln!(
            "HAL375 actual Mask N{samples} DPR {scale} {mask:?}: flags {expected:?}; {} changed surface pixels; canonical FP16 unchanged",
            changed.len()
        );
    }
}

#[test]
fn hal375_attachment_refusal_keeps_original_and_rejects_foreign_source() {
    use crate::three_d::{PbrSourceError3D, PbrSpatialHudAnchor3D};
    use std::num::NonZeroU64;

    for samples in [1, 4] {
        let bytes = 64 * 64 * (20 * u64::from(samples) + 16);
        let policy = PolicyLimits3D {
            max_single_target_attachment_bytes: bytes,
            ..PolicyLimits3D::conservative()
        };
        let (mut renderer, context, _) = setup(policy).unwrap();
        let foreign = Context3D::with_policy(renderer.gpu_resources(), policy).unwrap();
        let scene = hal374_flat_source(&context, samples, false);
        let other = hal374_scene(&context, samples);
        let anchor = PbrSpatialHudAnchor3D {
            label_id: NonZeroU64::MIN,
            packet_slot: 0,
            world: WorldPoint3::try_new(0.0, 0.0, 2.0).unwrap(),
            text: Arc::from("Exterior"),
        };
        let anchors = std::slice::from_ref(&anchor);
        assert!(foreign.admit_pbr_spatial_hud(&scene, anchors).is_err());
        let wrong = context.admit_pbr_spatial_hud(&other, anchors).unwrap();
        let hud = context.admit_pbr_spatial_hud(&scene, anchors).unwrap();
        let view = hal374_flat_view();
        let mut viewport =
            Viewport3D::new_pbr(context.clone(), scene, Viewport3DViewRevision::new(1), view)
                .unwrap();
        assert!(viewport.request_pbr_spatial_hud(Some(wrong)).is_err());
        viewport.request_pbr_spatial_hud(Some(hud.clone())).unwrap();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(viewport), None, 0);
        let surface = SurfaceId::test_id(37501);
        let theme = Theme::default();
        let icons = IconRegistry::new(&[]);
        let mut harness = RetainedSceneTestHarness::new();
        harness.frame_with_custom_render_target(
            &mut tree,
            root,
            Constraints::tight(Size::new(64.0, 64.0)),
            &theme,
            renderer.text_engine_mut(),
            &icons,
            CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(64, 64), 1.0).unwrap(),
        );
        renderer.drain_pending_image_registrations();
        let viewport = tree_viewport(&tree, root);
        assert!(matches!(viewport.spatial_hud_error_for_test(surface),
            Some(PbrSourceError3D::Context(Context3DError::PolicyBudgetExceeded {
                budget: PolicyBudget3D::SingleTargetAttachmentBytes, requested, maximum,
            })) if *requested == bytes + 64 * 64 * 4 * u64::from(samples) && *maximum == bytes));
        assert_eq!(
            viewport.status_for(surface).unwrap().state(),
            Viewport3DLifecycleState::Committed
        );
        assert!(
            hal374_half_pixels(
                viewport.hdr_front_for_test(surface),
                &renderer.gpu_resources()
            )
            .iter()
            .any(|p| p[3] != 0)
        );
        assert_eq!(context.target_charges_for_test(), (64 * 64, bytes));
        assert!(
            harness
                .custom_render_presentation_bindings()
                .prepared_companion_for_test(
                    viewport
                        .custom_render_admission()
                        .unwrap()
                        .presentation_id(),
                    surface,
                )
                .is_none()
        );
        let viewport = tree
            .node_mut(root)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<Viewport3D>()
            .unwrap();
        viewport
            .replace_pbr_scene(other, Viewport3DViewRevision::new(1), view)
            .unwrap();
        assert!(viewport.request_pbr_spatial_hud(Some(hud)).is_err());
    }
}

#[test]
fn hal375_depth_lease_survives_resize_and_device_withdrawal() {
    use crate::three_d::PbrSpatialHudAnchor3D;
    use std::num::NonZeroU64;

    for samples in [1, 4] {
        let (mut renderer, context, _) = setup(PolicyLimits3D::conservative()).unwrap();
        let gpu = renderer.gpu_resources();
        let scene = hal374_flat_source(&context, samples, false);
        let hud = context
            .admit_pbr_spatial_hud(
                &scene,
                &[PbrSpatialHudAnchor3D {
                    label_id: NonZeroU64::MIN,
                    packet_slot: 0,
                    world: WorldPoint3::try_new(0.0, 0.0, 2.0).unwrap(),
                    text: Arc::from("Exterior"),
                }],
            )
            .unwrap();
        let mut viewport = Viewport3D::new_pbr(
            context.clone(),
            scene,
            Viewport3DViewRevision::new(1),
            hal374_flat_view(),
        )
        .unwrap();
        let id = viewport
            .custom_render_admission()
            .unwrap()
            .presentation_id();
        viewport.request_pbr_spatial_hud(Some(hud)).unwrap();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(viewport), None, 0);
        let surface = SurfaceId::test_id(37502);
        let theme = Theme::default();
        let icons = IconRegistry::new(&[]);
        let mut harness = RetainedSceneTestHarness::new();
        let mut prepare = |renderer: &mut WgpuRenderer,
                           tree: &mut WidgetTree,
                           w: u32,
                           h: u32,
                           scale: f32,
                           active: bool| {
            let size = if active {
                Size::new(w as f32 / scale, h as f32 / scale)
            } else {
                Size::new(0.0, 0.0)
            };
            harness.frame_with_custom_render_target(
                tree,
                root,
                Constraints::tight(size),
                &theme,
                renderer.text_engine_mut(),
                &icons,
                CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(w, h), scale).unwrap(),
            );
            renderer.drain_pending_image_registrations();
            harness
                .custom_render_presentation_bindings()
                .prepared_companion_for_test(id, surface)
                .cloned()
        };
        let old = prepare(&mut renderer, &mut tree, 128, 96, 1.0, true).unwrap();
        assert_eq!(old.depth.extent, (128, 96));
        assert!(old.front.registered().unwrap().is_some());
        let current = prepare(&mut renderer, &mut tree, 1200, 900, 1.5, true).unwrap();
        assert_eq!(current.depth.extent, (1200, 900));
        assert_ne!(current.request, old.request);
        assert!(!Arc::ptr_eq(&old.depth, &current.depth));
        assert!(current.front.registered().unwrap().is_some());
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        let p = 1200 * 900;
        let current_bytes = p * (20 * u64::from(samples) + 16);
        let (pixels, resident) = context.target_charges_for_test();
        assert_eq!(pixels, p);
        assert!(
            resident >= current_bytes + 128 * 96 * 4 * u64::from(samples),
            "old depth is still retained and charged"
        );
        drop(old);
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (p, current_bytes));
        let program = Arc::downgrade(&current.program);
        drop(current);
        assert!(prepare(&mut renderer, &mut tree, 1200, 900, 1.5, false).is_none());
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert!(
            program.upgrade().is_none(),
            "inactive target retains no HUD program"
        );
        assert_eq!(context.target_charges_for_test(), (0, 0));
        assert!(prepare(&mut renderer, &mut tree, 1200, 900, 1.5, true).is_some());
        gpu.device.destroy();
        let _ = gpu.device.poll(wgpu::PollType::Wait);
        assert!(prepare(&mut renderer, &mut tree, 1200, 900, 1.5, true).is_none());
        assert_eq!(
            tree_viewport(&tree, root)
                .status_for(surface)
                .unwrap()
                .state(),
            Viewport3DLifecycleState::TerminalDeviceFailure
        );
        assert_eq!(context.target_charges_for_test().0, 0);
    }
}

#[test]
fn hal374_exact_physical_two_pixel_aa_n1_and_n4_sample_stroke() {
    for n in [1, 4] {
        let (mut renderer, context, _) = setup(PolicyLimits3D::conservative()).unwrap();
        let gpu = renderer.gpu_resources();
        let source = hal374_flat_source(&context, n, false);
        let group = context.admit_pbr_outline_selection(&source, &[0]).unwrap();
        let mut viewport = Viewport3D::new_pbr(
            context,
            source,
            Viewport3DViewRevision::new(1),
            hal374_flat_view(),
        )
        .unwrap();
        viewport.on_mount();
        viewport.request_pbr_outline(Some(group)).unwrap();
        assert!(
            viewport.needs_update(),
            "one queued request must enter ordinary Update"
        );
        let metrics = active_metrics(37403, 64, 64, 1.0);
        let mut timeline = Timeline::new();
        hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.);
        let (_, _, stroke) = viewport
            .outline_textures_for_test(metrics.surface_id)
            .unwrap();
        let values = hal374_float_samples(stroke, &gpu);
        // Orthographic source edges are EXACTLY x/y16 and48. N1 centres
        // are half-integers: at14.5 d=1.5 -> a=.5; at15.5 d=.5 ->1.
        // All are binary-exact, so this oracle needs no geometric epsilon.
        for y in 24..40 {
            for s in 0..n as usize {
                assert_eq!(values[(y * 64 + 13) * n as usize + s][3], 0.);
                assert_eq!(
                    values[(y * 64 + 16) * n as usize + s][3],
                    0.,
                    "selected interior is untouched"
                );
                if n == 1 {
                    assert_eq!(values[y * 64 + 14][3], 0.5);
                    assert_eq!(values[y * 64 + 15][3], 1.);
                } else {
                    assert!(
                        values[(y * 64 + 14) * 4 + s][3] > 0.
                            && values[(y * 64 + 14) * 4 + s][3] < 1.
                    );
                    assert_eq!(values[(y * 64 + 15) * 4 + s][3], 1.);
                }
            }
        }
        if n == 4 {
            assert_ne!(
                values[(32 * 64 + 14) * 4][3],
                values[(32 * 64 + 14) * 4 + 1][3],
                "true sample-position AA, not one pixel-centre value copied four times"
            );
        }
        assert!(
            !viewport.needs_update(),
            "static Outline must settle, not demand continuous frames"
        );
        assert!(!viewport.needs_animation());
        let dpr2 = active_metrics(37403, 64, 64, 2.0);
        hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &dpr2, 0.);
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &dpr2, 0.);
        let (_, _, stroke2) = viewport.outline_textures_for_test(dpr2.surface_id).unwrap();
        assert!(
            hal374_float_samples(stroke2, &gpu) == values,
            "same physical extent at DPR2 must preserve the exact physical-width/sample AA output"
        );
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
    }
}

#[test]
fn hal374_membership_refuses_foreign_duplicate_mask_and_source_regression() {
    let (mut renderer, context, _) = setup(PolicyLimits3D::conservative()).unwrap();
    let source = hal374_scene_control(&context, 4, true);
    for slots in [&[][..], &[0, 0], &[3], &[u32::MAX]] {
        assert!(context.admit_pbr_outline_selection(&source, slots).is_err());
    }
    let (_foreign_renderer, foreign, _) = setup(PolicyLimits3D::conservative()).unwrap();
    assert!(foreign.admit_pbr_outline_selection(&source, &[0]).is_err());
    let masked = hal374_flat_source(&context, 4, true);
    assert!(
        context.admit_pbr_outline_selection(&masked, &[0]).is_err(),
        "an UNSELECTED masked occluder must refuse the effect"
    );
    let selected = context
        .admit_pbr_outline_selection(&source, &[0, 1])
        .unwrap();
    let other = hal374_flat_source(&context, 4, false);
    let wrong = context.admit_pbr_outline_selection(&other, &[0]).unwrap();
    let mut viewport = Viewport3D::new_pbr(
        context.clone(),
        source.clone(),
        Viewport3DViewRevision::new(1),
        hal374_view(),
    )
    .unwrap();
    viewport.on_mount();
    viewport.request_pbr_outline(Some(selected)).unwrap();
    assert!(viewport.request_pbr_outline(Some(wrong)).is_err());
    let metrics = active_metrics(37404, 64, 64, 1.);
    let mut timeline = Timeline::new();
    hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.);
    assert!(
        viewport
            .outline_textures_for_test(metrics.surface_id)
            .is_some()
    );
    viewport
        .replace_pbr_scene(other, Viewport3DViewRevision::new(1), hal374_view())
        .unwrap();
    hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.);
    assert!(
        viewport
            .outline_textures_for_test(metrics.surface_id)
            .is_none()
    );
    viewport
        .replace_pbr_scene(
            source.clone(),
            Viewport3DViewRevision::new(1),
            hal374_view(),
        )
        .unwrap();
    hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.);
    assert!(
        viewport
            .outline_textures_for_test(metrics.surface_id)
            .is_none(),
        "A->B->A cannot resurrect retired selection"
    );
    // Settle the preceding source's actual submitted-reader release, then
    // drive the normal image-owner retry. No wait enters production code.
    renderer
        .gpu_resources()
        .device
        .poll(wgpu::PollType::Wait)
        .unwrap();
    renderer.drain_pending_image_registrations();
    renderer
        .gpu_resources()
        .device
        .poll(wgpu::PollType::Wait)
        .unwrap();
    hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.);
    assert!(
        viewport.pbr_failure(metrics.surface_id).is_none(),
        "A retry: {:?}",
        viewport.pbr_failure(metrics.surface_id)
    );
    assert!(Arc::ptr_eq(
        viewport
            .status_for(metrics.surface_id)
            .unwrap()
            .committed_material()
            .unwrap()
            .source(),
        &source.0
    ));
    let before = hal374_half_pixels(
        viewport.hdr_front_for_test(metrics.surface_id),
        &renderer.gpu_resources(),
    );
    let retone = context
        .admit_pbr_scene(crate::three_d::PbrSceneDescriptor3D {
            snapshot: source.snapshot(),
            model: source.model(),
            hdr: crate::three_d::PbrHdrSource3D {
                revision: 2,
                exposure_ev: 1.,
                ..source.hdr()
            },
            samples: SampleCount3D::FOUR,
            direct: None,
            indirect: None,
        })
        .unwrap();
    viewport
        .request_pbr_scene(
            retone.clone(),
            Viewport3DViewRevision::new(1),
            hal374_view(),
        )
        .unwrap();
    hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.);
    renderer
        .gpu_resources()
        .device
        .poll(wgpu::PollType::Wait)
        .unwrap();
    renderer.drain_pending_image_registrations();
    renderer
        .gpu_resources()
        .device
        .poll(wgpu::PollType::Wait)
        .unwrap();
    hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.);
    assert!(
        viewport.pbr_failure(metrics.surface_id).is_none(),
        "re-tone: {:?}",
        viewport.pbr_failure(metrics.surface_id)
    );
    assert!(Arc::ptr_eq(
        viewport
            .status_for(metrics.surface_id)
            .unwrap()
            .committed_material()
            .unwrap()
            .source(),
        &retone.0
    ));
    let after = hal374_half_pixels(
        viewport.hdr_front_for_test(metrics.surface_id),
        &renderer.gpu_resources(),
    );
    assert!(
        after != before,
        "real exposure-only re-tone must change actual covered source pixels"
    );
    let selected = context.admit_pbr_outline_selection(&retone, &[1]).unwrap();
    viewport.request_pbr_outline(Some(selected)).unwrap();
    hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.);
    assert!(
        viewport
            .outline_textures_for_test(metrics.surface_id)
            .is_some(),
        "new actual source generation needs its own selected association"
    );
    viewport.on_unmount();
}

#[test]
fn hal374_combined_original_private_upload_refuses_effect_only_and_safe_retry() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_upload_bytes_per_frame = 10_000;
    let (mut renderer, context, _) = setup(policy).unwrap();
    let source = hal374_scene_control(&context, 4, true);
    let group = context.admit_pbr_outline_selection(&source, &[0]).unwrap();
    let mut viewport = Viewport3D::new_pbr(
        context,
        source,
        Viewport3DViewRevision::new(1),
        hal374_view(),
    )
    .unwrap();
    viewport.on_mount();
    viewport.request_pbr_outline(Some(group.clone())).unwrap();
    let metrics = active_metrics(37405, 64, 64, 1.);
    let mut timeline = Timeline::new();
    hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.);
    assert!(viewport.pbr_failure(metrics.surface_id).is_none());
    assert!(matches!(
        viewport.pbr_outline_error(metrics.surface_id),
        Some(crate::three_d::PbrSourceError3D::Context(
            Context3DError::PolicyBudgetExceeded {
                budget: PolicyBudget3D::UploadBytesPerFrame,
                ..
            }
        ))
    ));
    assert!(
        viewport
            .outline_textures_for_test(metrics.surface_id)
            .is_none()
    );
    assert!(
        viewport
            .status_for(metrics.surface_id)
            .unwrap()
            .committed_material()
            .is_some(),
        "valid original PBR is not refused with Outline"
    );
    // Source geometry/material uploads are now resident; an explicit same-group
    // retry must use their actual warm receipt rather than re-debit cold bytes.
    viewport.request_pbr_outline(Some(group)).unwrap();
    hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.);
    assert!(
        viewport.pbr_outline_error(metrics.surface_id).is_none(),
        "{:?}",
        viewport.pbr_outline_error(metrics.surface_id)
    );
    assert!(
        viewport
            .outline_textures_for_test(metrics.surface_id)
            .is_some()
    );
    viewport.on_unmount();
}

#[test]
fn hal374_union_hidden_orbit_resize_inactive_and_device_lifetimes_n1_n4() {
    use crate::three_d::*;
    for n in [1, 4] {
        let (mut renderer, context, _) = setup(PolicyLimits3D::conservative()).unwrap();
        let gpu = renderer.gpu_resources();
        let source = hal374_scene_control(&context, n, true);
        let group = context
            .admit_pbr_outline_selection(&source, &[0, 1])
            .unwrap();
        let mut viewport = Viewport3D::new_pbr(
            context.clone(),
            source.clone(),
            Viewport3DViewRevision::new(1),
            hal374_view(),
        )
        .unwrap();
        viewport.on_mount();
        viewport.request_pbr_outline(Some(group)).unwrap();
        let small = active_metrics(37406, 96, 80, 1.);
        let mut timeline = Timeline::new();
        hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &small, 0.);
        let (_, tags, stroke) = viewport
            .outline_textures_for_test(small.surface_id)
            .unwrap();
        for (t, s) in hal374_float_samples(tags, &gpu)
            .iter()
            .zip(hal374_float_samples(stroke, &gpu))
        {
            if t[0] == 1. || t[0] == 2. {
                assert_eq!(s[3], 0., "union interiors and seams must stay unchanged");
            }
        }
        let orbit = ViewDescriptor3::new(
            RigidPose3::new(
                WorldPoint3::try_new(0.6, 0., 5.4).unwrap(),
                Orientation3::try_from_xyzw(0., 0.055f32.sin(), 0., 0.055f32.cos()).unwrap(),
            ),
            PerspectiveProjection::try_finite(42.0f32.to_radians(), 0.1, 20.)
                .unwrap()
                .into(),
        );
        viewport
            .request_pbr_scene(source.clone(), Viewport3DViewRevision::new(2), orbit)
            .unwrap();
        let large = active_metrics(37406, 800, 600, 1.);
        hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &large, 0.);
        assert!(
            viewport.pbr_outline_error(large.surface_id).is_none(),
            "{:?}",
            viewport.pbr_outline_error(large.surface_id)
        );
        let (output, _, _) = viewport
            .outline_textures_for_test(large.surface_id)
            .unwrap();
        assert_eq!((output.width(), output.height()), (800, 600));
        assert!(!viewport.needs_update());
        viewport.prepare_custom_render(&inactive_metrics(37406, 800, 600));
        assert!(
            viewport
                .outline_textures_for_test(large.surface_id)
                .is_none()
        );
        hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &large, 0.);
        assert!(
            viewport
                .outline_textures_for_test(large.surface_id)
                .is_some()
        );
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert!(
            viewport
                .outline_textures_for_test(large.surface_id)
                .is_none()
        );
        // Same real original meshes; selected source is wholly behind a wider
        // independently placed foreground. No selected winner may leak a halo.
        let q = Orientation3::try_from_xyzw(0.19f32.sin(), 0., 0., 0.19f32.cos())
            .unwrap()
            .compose_local(
                Orientation3::try_from_xyzw(0., (-0.27f32).sin(), 0., (-0.27f32).cos()).unwrap(),
            )
            .unwrap();
        let place = |x: f64, z: f64, s: [f32; 3]| {
            ModelPlacement3::try_new(
                WorldPoint3::try_new(x, 0., z).unwrap(),
                q,
                PositiveScale3::try_new(s[0], s[1], s[2]).unwrap(),
            )
            .unwrap()
        };
        let model = context
            .admit_pbr_model(
                &source.snapshot(),
                ModelRevision::new(2),
                vec![
                    place(-0.3, 0., [0.2; 3]),
                    place(0.3, 0., [0.2; 3]),
                    place(0., 2., [3., 3., 0.2]),
                ],
            )
            .unwrap();
        let hidden = context
            .admit_pbr_scene(PbrSceneDescriptor3D {
                snapshot: source.snapshot(),
                model,
                hdr: PbrHdrSource3D {
                    identity: 374430,
                    revision: 1,
                    ..source.hdr()
                },
                samples: SampleCount3D::try_new(n).unwrap(),
                direct: None,
                indirect: None,
            })
            .unwrap();
        let group = context
            .admit_pbr_outline_selection(&hidden, &[0, 1])
            .unwrap();
        let mut hidden_view = Viewport3D::new_pbr(
            context.clone(),
            hidden,
            Viewport3DViewRevision::new(1),
            hal374_view(),
        )
        .unwrap();
        hidden_view.on_mount();
        hidden_view.request_pbr_outline(Some(group)).unwrap();
        hal381_resolve_front(&mut hidden_view, &mut renderer, &mut timeline, &small, 0.);
        let (output, tags, stroke) = hidden_view
            .outline_textures_for_test(small.surface_id)
            .unwrap();
        assert!(
            hal374_float_samples(tags, &gpu)
                .iter()
                .all(|v| v[0] != 1. && v[0] != 2.)
        );
        assert!(
            hal374_float_samples(stroke, &gpu)
                .iter()
                .all(|v| v[3] == 0.)
        );
        assert_eq!(
            hal374_half_pixels(output, &gpu),
            hal374_half_pixels(hidden_view.hdr_front_for_test(small.surface_id), &gpu)
        );
        let snapshot = source.snapshot();
        let MaterialPacketSource3D::PbrMaterial { geometry, .. } = &snapshot.0.source_packets()[0]
        else {
            unreachable!()
        };
        context.retire_pbr_geometry(geometry).unwrap();
        assert!(
            context.admit_pbr_outline_selection(&source, &[0]).is_err(),
            "retired source generation cannot admit a new selected association"
        );
        gpu.device.destroy();
        let _ = gpu.device.poll(wgpu::PollType::Wait);
        hidden_view.prepare_custom_render(&small);
        assert!(
            hidden_view
                .outline_textures_for_test(small.surface_id)
                .is_none()
        );
        assert_eq!(
            hidden_view.status_for(small.surface_id).unwrap().state(),
            Viewport3DLifecycleState::TerminalDeviceFailure
        );
        assert!(
            context.admit_pbr_outline_selection(&source, &[0]).is_err(),
            "failed Device cannot admit selection"
        );
        hidden_view.on_unmount();
    }
}

#[test]
fn hal374_same_cap_preflight_denies_only_outline_and_charges_real_overlap() {
    for aggregate in [false, true] {
        let mut policy = PolicyLimits3D::conservative();
        // 64² N4 canonical=393216; private=294912. Each alone fits,
        // combined doesn't. No target-size downgrade or hidden separate cap.
        if aggregate {
            policy.max_total_attachment_bytes = 600_000;
        } else {
            policy.max_single_target_attachment_bytes = 600_000;
        }
        let (mut renderer, context, _) = setup(policy).unwrap();
        let gpu = renderer.gpu_resources();
        let source = hal374_scene_control(&context, 4, true);
        let selection = context.admit_pbr_outline_selection(&source, &[0]).unwrap();
        let mut viewport = Viewport3D::new_pbr(
            context.clone(),
            source,
            Viewport3DViewRevision::new(1),
            hal374_view(),
        )
        .unwrap();
        viewport.on_mount();
        viewport.request_pbr_outline(Some(selection)).unwrap();
        let metrics = active_metrics(37407, 64, 64, 1.);
        let mut timeline = Timeline::new();
        hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.);
        assert!(
            viewport.pbr_failure(metrics.surface_id).is_none(),
            "aggregate={aggregate}: {:?}",
            viewport.pbr_failure(metrics.surface_id)
        );
        assert!(
            matches!(viewport.pbr_outline_error(metrics.surface_id),Some(crate::three_d::PbrSourceError3D::Context(
            Context3DError::PolicyBudgetExceeded{budget,..})) if *budget==if aggregate {PolicyBudget3D::TotalAttachmentBytes}else{PolicyBudget3D::SingleTargetAttachmentBytes})
        );
        assert_eq!(context.target_charges_for_test(), (4096, 393216));
        viewport.on_unmount();
        drop(viewport);
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
    }
}

#[test]
fn hal374_actual_same_sample_canonical_winner_occlusion_max_and_copy_n1_n4() {
    for n in [1, 4] {
        let (mut renderer, context, _) =
            setup(PolicyLimits3D::conservative()).expect("actual Metal renderer");
        let gpu = renderer.gpu_resources();
        let source = hal374_scene_control(&context, n, true);
        let group = context.admit_pbr_outline_selection(&source, &[0]).unwrap();
        let mut viewport = Viewport3D::new_pbr(
            context.clone(),
            source,
            Viewport3DViewRevision::new(1),
            hal374_view(),
        )
        .unwrap();
        viewport.on_mount();
        viewport.request_pbr_outline(Some(group)).unwrap();
        let metrics = active_metrics(37402, 128, 112, 1.0);
        let mut timeline = Timeline::new();
        hal372_update(&mut viewport, &mut timeline, 0.0);
        hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.0);
        viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        assert!(
            viewport.pbr_outline_error(metrics.surface_id).is_none(),
            "{:?}",
            viewport.pbr_outline_error(metrics.surface_id)
        );
        let (output, winners, stroke) = viewport
            .outline_textures_for_test(metrics.surface_id)
            .expect("registered F and actually queued composition");
        let tags = hal374_float_samples(winners, &gpu);
        let strokes = hal374_float_samples(stroke, &gpu);
        let planes = viewport.hdr_scene_planes_for_test(metrics.surface_id);
        let scene: Vec<_> = planes
            .iter()
            .map(|p| hal374_float_samples(p, &gpu))
            .collect();
        let original = hal374_half_pixels(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        let composed = hal374_half_pixels(output, &gpu);
        let mut populations = [0usize; 4];
        let mut feather = 0;
        let mut opaque = 0;
        let mut partial_pixels = 0;
        for (sample, tag) in tags.iter().enumerate() {
            let id = tag[0] as usize;
            assert!(id <= 3);
            assert_eq!(tag[0], id as f32);
            populations[id] += 1;
            let expected: [f32; 3] = match id {
                0 => [0.0, 0.0, 0.0],
                1 => [0.2, 0.0, 0.0],
                2 => [0.0, 0.4, 0.0],
                3 => [0.0, 0.0, 0.6],
                _ => unreachable!(),
            };
            // These are ACTUAL canonical MRT4 values from the winning source
            // fragment, not a second-pass observation overwritten by losers.
            for c in 0..3 {
                assert_eq!(
                    scene[c][sample][0].to_bits(),
                    expected[c].to_bits(),
                    "N{n} canonical source winner sample{sample} tag{id}"
                );
            }
            assert_eq!(scene[3][sample][0], f32::from(id != 0));
            let a = strokes[sample][3];
            assert!(a.is_finite() && (0.0..=1.0).contains(&a));
            if id == 1 || id == 3 {
                assert_eq!(
                    a, 0.0,
                    "selected destination or proved nearer foreground must suppress stroke"
                );
            }
            if a > 0.0 && a < 1.0 {
                feather += 1;
            }
            if a == 1.0 {
                opaque += 1;
            }
            // Finite fixture envelope: one half-storage error in alpha and one
            // in RGB, each<=2^-11 on [0,1], give <=2^-10 premult comparison.
            for c in 0..3 {
                assert!((strokes[sample][c] - [0.24, 0.62, 0.84][c] * a).abs() <= 2.0f32.powi(-10));
            }
        }
        assert!(
            populations.iter().all(|&n| n > 0),
            "all original members and uncovered samples must exist: {populations:?}"
        );
        assert!(
            feather > 0 && opaque > 0,
            "real analytic AA must contain fractional AND opaque stroke: {feather}/{opaque}"
        );
        for p in 0..original.len() {
            let s = &strokes[p * n as usize..(p + 1) * n as usize];
            let covered = tags[p * n as usize..(p + 1) * n as usize]
                .iter()
                .filter(|v| v[0] != 0.0)
                .count();
            assert_eq!(
                hal374_half(original[p][3]),
                covered as f32 / n as f32,
                "N{n} exact source alpha k/N"
            );
            if covered > 0 && covered < n as usize {
                partial_pixels += 1;
            }
            if s.iter().all(|v| v[3] == 0.0) {
                assert_eq!(
                    composed[p], original[p],
                    "outside stroke must copy original half bits"
                );
            }
        }
        if n == 4 {
            assert!(partial_pixels > 0);
        }
        eprintln!(
            "HAL374 N{n}: actual canonical/replay winners={populations:?}; opaque/AA stroke={opaque}/{feather}; mixed source pixels={partial_pixels}"
        );
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
    }
}

#[test]
fn hal374_original_multi_pbr_selection_ab_none_n1_n4() {
    for samples in [1, 4] {
        let (mut renderer, context, _) =
            setup(PolicyLimits3D::conservative()).expect("actual Metal renderer");
        let gpu = renderer.gpu_resources();
        let scene = hal374_scene(&context, samples);
        let selected_a = context.admit_pbr_outline_selection(&scene, &[0]).unwrap();
        let selected_b = context.admit_pbr_outline_selection(&scene, &[1]).unwrap();
        assert_eq!(selected_a.packet_slots(), &[0]);
        assert_eq!(selected_b.packet_slots(), &[1]);
        let mut viewport = Viewport3D::new_pbr(
            context.clone(),
            scene.clone(),
            Viewport3DViewRevision::new(1),
            hal374_view(),
        )
        .unwrap();
        viewport.on_mount();
        let metrics = active_metrics(37401, 96, 80, 1.0);
        let mut timeline = Timeline::new();
        hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.0);
        let original = hal374_half_pixels(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        assert!(
            original.iter().any(|p| p[3] != 0),
            "original 3D source must really cover samples"
        );
        assert!(
            viewport
                .outline_textures_for_test(metrics.surface_id)
                .is_none()
        );
        let mut results = Vec::new();
        for selected in [selected_a.clone(), selected_b.clone()] {
            viewport.request_pbr_outline(Some(selected)).unwrap();
            hal372_update(&mut viewport, &mut timeline, 0.0);
            hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.0);
            viewport.prepare_custom_render(&metrics);
            renderer.drain_pending_image_registrations();
            assert!(
                viewport.pbr_failure(metrics.surface_id).is_none(),
                "{:?}",
                viewport.pbr_failure(metrics.surface_id)
            );
            assert!(
                viewport.pbr_outline_error(metrics.surface_id).is_none(),
                "{:?}",
                viewport.pbr_outline_error(metrics.surface_id)
            );
            let (output, _, _) = viewport
                .outline_textures_for_test(metrics.surface_id)
                .expect("real private source frame");
            let pixels = hal374_half_pixels(output, &gpu);
            assert_eq!(
                hal374_half_pixels(viewport.hdr_front_for_test(metrics.surface_id), &gpu),
                original,
                "Outline must not change canonical F"
            );
            let changed = pixels.iter().zip(&original).filter(|(a, b)| a != b).count();
            assert!(
                changed > 0,
                "N{samples} must actually draw the selected 3D Outline"
            );
            eprintln!(
                "HAL374 actual original multi-PBR N{samples}: changed={changed}, canonical FP16 unchanged"
            );
            results.push(pixels);
        }
        assert_ne!(
            results[0], results[1],
            "actual occurrence A->B must move the outline"
        );
        let front = viewport.target_texture_id_for_test(metrics.surface_id);
        let serial = viewport
            .status_for(metrics.surface_id)
            .unwrap()
            .committed_material()
            .unwrap()
            .request_serial();
        viewport.request_pbr_outline(None).unwrap();
        hal372_update(&mut viewport, &mut timeline, 0.0);
        viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        assert!(
            viewport
                .outline_textures_for_test(metrics.surface_id)
                .is_none()
        );
        assert_eq!(
            viewport.target_texture_id_for_test(metrics.surface_id),
            front
        );
        assert_eq!(
            viewport
                .status_for(metrics.surface_id)
                .unwrap()
                .committed_material()
                .unwrap()
                .request_serial(),
            serial
        );
        assert_eq!(
            hal374_half_pixels(viewport.hdr_front_for_test(metrics.surface_id), &gpu),
            original
        );
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
    }
}

#[test]
fn hal374_exclusive_output_one_rounded_clip_and_real_compiled_retirement_n1_n4() {
    for n in [1, 4] {
        let (mut renderer, context, _) = setup(PolicyLimits3D::conservative()).unwrap();
        let gpu = renderer.gpu_resources();
        let source = hal374_flat_source(&context, n, false);
        let selection = context.admit_pbr_outline_selection(&source, &[0]).unwrap();
        let angle = std::f32::consts::FRAC_PI_8;
        let view = ViewDescriptor3::new(
            RigidPose3::new(
                WorldPoint3::try_new(0., 0., 5.).unwrap(),
                Orientation3::try_from_xyzw(0., 0., angle.sin(), angle.cos()).unwrap(),
            ),
            crate::three_d::OrthographicProjection::try_new(1.75, 1., 9.)
                .unwrap()
                .into(),
        );
        let rect = RectF::new(0., 0., 64., 64.);
        let mut compositor = Compositor::new(rect);
        let surface = compositor.create_surface(0, rect, SceneKey::BASE);
        renderer
            .register_headless_render_target(surface, (64, 64), 1.)
            .unwrap();
        let metrics = active_metrics_for_surface(surface, 64, 64, 1.);
        let mut viewport = Viewport3D::new_pbr(
            context.clone(),
            source,
            Viewport3DViewRevision::new(1),
            view,
        )
        .unwrap();
        viewport.on_mount();
        viewport.request_pbr_outline(Some(selection)).unwrap();
        let mut timeline = Timeline::new();
        hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.);
        let (output, _, _) = viewport.outline_textures_for_test(surface).unwrap();
        let c = hal374_half_pixels(output, &gpu);
        let composed =
            hal381_composed_pixels(&mut renderer, &mut viewport, &metrics, &compositor, false);
        let at = 5 * 64 + 5;
        assert!(
            hal374_half(c[at][3]) > 0.,
            "real stroke must meet the fractional rounded clip"
        );
        let h = ((2.0f32 * 14.5 * 14.5).sqrt() - 20.).clamp(0., 1.);
        let clip = 1. - h * h * (3. - 2. * h);
        assert!(clip > 0. && clip < 1.);
        let encode = |v: f32| {
            if gpu.format.is_srgb() {
                if v <= 0.0031308 {
                    12.92 * v
                } else {
                    1.055 * v.powf(1. / 2.4) - 0.055
                }
            } else {
                v
            }
        };
        let alpha = hal374_half(c[at][3]);
        for channel in 0..3 {
            let rgb = hal374_half(c[at][channel]);
            let expected = clip * rgb + (1. - clip * alpha) * [0.40, 0.05, 0.20][channel];
            let byte = (encode(expected).clamp(0., 1.) * 255.).round() as u8;
            // Same scoped two-code-value UI envelope as the HAL381 endpoint:
            // measured half input plus native8 storage/blending conversion.
            assert!(
                composed[at][channel].abs_diff(byte) <= 2,
                "N{n} channel{channel}: actual{:?} expected{byte}; clip applied once",
                composed[at]
            );
        }
        assert_eq!(composed[at][3], 255);
        let retained =
            hal381_compile_presence(&mut renderer, &mut viewport, &metrics, &compositor, false);
        let original = hal374_half_pixels(viewport.hdr_front_for_test(surface), &gpu);
        viewport.request_pbr_outline(None).unwrap();
        hal372_update(&mut viewport, &mut timeline, 0.);
        viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        assert!(viewport.outline_textures_for_test(surface).is_none());
        assert_eq!(
            hal374_half_pixels(viewport.hdr_front_for_test(surface), &gpu),
            original
        );
        viewport.on_unmount();
        drop(viewport);
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert!(
            context.target_charges_for_test().1 >= 64 * 64 * (16 * n as u64 + 8),
            "compiled old private output still owns its actual allocations"
        );
        drop(retained);
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
    }
}

fn hal381_proxy_fixture(
    context: &Context3D,
) -> (
    crate::three_d::LoadingPresenceProxy3D,
    crate::three_d::LoadingPresenceAssociation3D,
) {
    use crate::three_d::*;
    use sha2::Digest;
    // Same original triangles as consumer_pbr_geometry below, before its mapped
    // shading conversion. This exact CPU derivative is HAL-owned test provenance.
    let positions = [
        [-1.0, -1.0, 0.0],
        [1.0, -1.0, 0.0],
        [-1.0, 1.0, 0.0],
        [1.0, -1.0, 0.0],
        [1.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0],
    ];
    let source = Arc::new(
        GeometrySourceDescriptor::try_new(
            positions
                .iter()
                .map(|p| LocalPoint3::try_new(p[0], p[1], p[2]).unwrap())
                .collect(),
            None,
            None,
            None,
            GeometryIndices::Unindexed,
        )
        .unwrap(),
    );
    let mut digest = sha2::Sha256::new();
    digest.update(97000u64.to_le_bytes());
    digest.update(1u64.to_le_bytes());
    for p in positions {
        for c in p {
            digest.update(c.to_bits().to_le_bytes());
        }
    }
    let original: [u8; 32] = digest.finalize().into();
    let placement = ModelPlacement3::try_new(
        WorldPoint3::try_new(0.0, 0.0, 0.0).unwrap(),
        Orientation3::identity(),
        PositiveScale3::one(),
    )
    .unwrap();
    let claim = LoadingPresenceSource3D {
        original_binding: original,
        source_revision: std::num::NonZeroU64::new(1).unwrap(),
        source_generation: std::num::NonZeroU64::new(1).unwrap(),
        original_root: "HAL381 owned R024 fixture97000".into(),
        original_resource: "original vertices and triangles of consumer_pbr_geometry".into(),
        proxy_hash_algorithm: "SHA256 fixture source identity + LE position bits".into(),
        proxy_byte_hash: Arc::from(original),
        qualification_receipt:
            "exact identity derivative of the HAL-owned original triangle array; not HAC".into(),
        model_frame_origin: placement.translation(),
        source_to_proxy: placement,
    };
    let prepared = std::thread::spawn(move || {
        LoadingPresenceProxyPrepared3D::prepare(
            source,
            claim,
            placement,
            ([-1.0, -1.0, 0.0], [1.0, 1.0, 0.0]),
            1 << 20,
            Arc::new(AtomicBool::new(false)),
        )
    })
    .join()
    .unwrap()
    .unwrap();
    let association = prepared.association();
    (
        context.admit_loading_presence_proxy(&prepared).unwrap(),
        association,
    )
}

#[test]
fn hal381_ready_full_before_first_preview_publishes_only_canonical_n1_n4() {
    use crate::three_d::PresentationMotionPolicy;
    for n in [1, 4] {
        let (mut renderer, context, _) = setup(PolicyLimits3D::conservative()).unwrap();
        let view = hal374_view();
        let (proxy, association) = hal381_proxy_fixture(&context);
        let revision = Viewport3DViewRevision::new(1);
        let mut viewport = Viewport3D::new_loading_presence(
            context.clone(),
            proxy,
            revision,
            view,
            SampleCount3D::try_new(n).unwrap(),
            PresentationMotionPolicy {
                allow_nonessential_motion: true,
            },
        )
        .unwrap();
        viewport.on_mount();
        let mut time = Timeline::new();
        hal372_update(&mut viewport, &mut time, 0.0);
        let request = viewport.loading_presence_request(&association).unwrap();
        let full = consumer_pbr_source(&context, &consumer_pbr_geometry(&context), n, false, 1);
        viewport
            .request_loading_presence_pbr(full.clone(), &request, revision, view)
            .unwrap();
        let metrics = active_metrics(38100, 64, 64, 1.0);
        let surface = metrics.surface_id;
        hal372_update(&mut viewport, &mut time, 0.030);
        let outcome = viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        let status = viewport.status_for(surface).unwrap();
        assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
        let committed = status.committed_material().unwrap();
        assert!(Arc::ptr_eq(committed.source(), &full.0));
        assert_eq!(committed.view_revision(), revision);
        assert_eq!(
            committed.request_serial(),
            status.requested_material().unwrap().request_serial()
        );
        let binding = outcome.presentation_binding().unwrap();
        assert!(!binding.canonical_over_neutral());
        assert_eq!(
            Some(binding.texture_id()),
            viewport.target_texture_id_for_test(surface)
        );
        let pixel = renderer.render_registered_image_pixel_for_test(
            binding.texture_id(),
            [0.5, 0.5],
            [1.0; 4],
            wgpu::Color::TRANSPARENT,
        );
        assert_eq!(pixel[3], 255, "actual registered PBR source at 30ms");
        assert!(
            viewport
                .loading_presence_texture_for_test(surface)
                .is_none()
        );
        assert!(
            viewport
                .loading_presence_target_progress_for_test(surface)
                .is_none()
        );
        assert!(viewport.loading_presence_error().is_none());
        hal372_update(&mut viewport, &mut time, 0.030);
        assert!(
            !viewport.needs_update(),
            "no compulsory preview dwell or Timeline"
        );
    }
}

#[test]
fn hal381_actual_early_proxy_then_registered_full_front_n1_n4() {
    use crate::three_d::{OrthographicProjection, PresentationMotionPolicy};
    for samples in [1, 4] {
        let (mut renderer, context, _) =
            setup(PolicyLimits3D::conservative()).expect("actual Metal renderer");
        let gpu = renderer.gpu_resources();
        assert!(gpu.device.features().is_empty());
        let (proxy, association) = hal381_proxy_fixture(&context);
        let view = ViewDescriptor3::new(
            RigidPose3::new(
                WorldPoint3::try_new(0.0, 0.0, 3.0).unwrap(),
                Orientation3::identity(),
            ),
            OrthographicProjection::try_new(3.0, 0.1, 10.0)
                .unwrap()
                .into(),
        );
        let mut viewport = Viewport3D::new_loading_presence(
            context.clone(),
            proxy,
            Viewport3DViewRevision::new(1),
            view,
            SampleCount3D::try_new(samples).unwrap(),
            PresentationMotionPolicy {
                allow_nonessential_motion: true,
            },
        )
        .unwrap();
        viewport.on_mount();
        let request = viewport.loading_presence_request(&association).unwrap();
        let metrics = active_metrics(38101, 64, 64, 1.0);
        let mut timeline = Timeline::new();
        hal372_update(&mut viewport, &mut timeline, 0.0);
        viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        assert!(
            viewport.loading_presence_error().is_none(),
            "{:?}",
            viewport.loading_presence_error()
        );
        assert!(
            viewport
                .status_for(metrics.surface_id)
                .unwrap()
                .committed_material()
                .is_none(),
            "ghost is not PBR Committed"
        );
        let g = read_r027_fp16(
            viewport
                .loading_presence_texture_for_test(metrics.surface_id)
                .unwrap(),
            &gpu,
        );
        assert_eq!(g[3], 1.0);
        for c in 0..3 {
            // The centered front-facing surface has e=0 and no contour.
            // Its scalar noise may only vary the bounded interior term.
            let b = [0.025, 0.031, 0.040][c];
            let base = [0.10, 0.22, 0.29][c];
            let low = 0.0825 * 0.94 * base + (1.0 - 0.0825) * b;
            let high = 0.1175 * 1.06 * base + (1.0 - 0.1175) * b;
            assert!(
                (low - 0.0001..=high + 0.0001).contains(&g[c]),
                "N{samples}: {g:?}"
            );
        }
        // Unknown wait, including a complete period, has no fabricated progress.
        for time in [1.6, 3.2, 32.0] {
            hal372_update(&mut viewport, &mut timeline, time);
            viewport.prepare_custom_render(&metrics);
            renderer.drain_pending_image_registrations();
            assert_eq!(viewport.loading_presence_weight_for_test(), Some(0.0));
            assert!(
                viewport
                    .status_for(metrics.surface_id)
                    .unwrap()
                    .committed_material()
                    .is_none()
            );
        }
        let geometry = consumer_pbr_geometry(&context);
        let full = consumer_pbr_source(&context, &geometry, samples, false, 1);
        viewport
            .request_loading_presence_pbr(
                full.clone(),
                &request,
                Viewport3DViewRevision::new(1),
                view,
            )
            .unwrap();
        viewport.prepare_custom_render(&metrics);
        assert_eq!(
            viewport.loading_presence_weight_for_test(),
            Some(0.0),
            "CPU/source commit is not registration"
        );
        assert!(
            viewport
                .status_for(metrics.surface_id)
                .unwrap()
                .committed_material()
                .is_some(),
            "real source refusal: {:?}",
            viewport.pbr_failure(metrics.surface_id)
        );
        renderer.drain_pending_image_registrations();
        hal372_update(&mut viewport, &mut timeline, 32.0);
        assert_eq!(
            viewport.loading_presence_weight_for_test(),
            Some(0.0),
            "new immutable-view registration is pending"
        );
        renderer.drain_pending_image_registrations();
        hal372_update(&mut viewport, &mut timeline, 32.0);
        assert!(
            viewport.loading_presence_error().is_none(),
            "{:?}",
            viewport.loading_presence_error()
        );
        viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        let ready_g = read_r027_fp16(
            viewport
                .loading_presence_texture_for_test(metrics.surface_id)
                .unwrap(),
            &gpu,
        );
        let f = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        hal372_update(&mut viewport, &mut timeline, 32.080);
        assert!(
            (viewport.loading_presence_weight_for_test().unwrap() - 0.5).abs() < 0.0001,
            "weight={:?}, PBR={:?}, presence={:?}",
            viewport.loading_presence_weight_for_test(),
            viewport.pbr_failure(metrics.surface_id),
            viewport.loading_presence_error()
        );
        viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        let t = read_r027_fp16(
            viewport
                .loading_presence_texture_for_test(metrics.surface_id)
                .unwrap(),
            &gpu,
        );
        assert_eq!(t[3], 1.0);
        assert_ne!(t, g);
        for c in 0..3 {
            let h = f[c] + (1.0 - f[3]) * [0.025, 0.031, 0.040][c];
            assert!((t[c] - (ready_g[c] + h) * 0.5).abs() <= 2.0_f32.powi(-11));
        }
        hal372_update(&mut viewport, &mut timeline, 32.1601);
        assert!(viewport.loading_presence_terminal_for_test(metrics.surface_id));
        assert_eq!(viewport.loading_presence_weight_for_test(), Some(1.0));
        assert!(
            viewport
                .loading_presence_texture_for_test(metrics.surface_id)
                .is_none(),
            "temporary targets retire at terminal"
        );
        assert!(
            viewport
                .status_for(metrics.surface_id)
                .unwrap()
                .committed_material()
                .is_some()
        );
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
    }
}

fn hal381_compile_presence(
    renderer: &mut WgpuRenderer,
    viewport: &mut Viewport3D,
    metrics: &CustomRenderTargetMetrics,
    compositor: &Compositor,
    terminal: bool,
) -> crate::renderer::compiled_draw_plan::MultiTargetDrawPlan {
    let outcome = viewport.prepare_custom_render(metrics);
    renderer.drain_pending_image_registrations();
    let admission = viewport.custom_render_admission().unwrap();
    let mut bindings = CustomRenderPresentationBindings::default();
    bindings
        .publish_for_target(
            metrics.surface_id,
            admission.presentation_id(),
            outcome.presentation_binding().unwrap(),
        )
        .unwrap();
    let mut image = SceneBuilder::new();
    image.push_target_bound_image(
        metrics.final_logical_rect,
        admission.presentation_id(),
        RectF::new(0.0, 0.0, 1.0, 1.0),
        crate::core::scene::Color::WHITE,
        LAYER_CONTENT,
        None,
    );
    let mut background = SceneBuilder::new();
    background.push_rect(
        metrics.final_logical_rect,
        crate::core::scene::Color::from_linear(0.40, 0.05, 0.20, 1.0),
        0,
        None,
    );
    let mut scene = background.build();
    scene
        .root
        .push(SceneNode::Clip(crate::core::scene::ClipNode {
            rect: metrics.final_logical_rect,
            rounded: Some(crate::core::scene::RoundedCorners::uniform(20.0)),
            children: image.build().root,
            z_index: LAYER_CONTENT,
            key: None,
        }));
    let scenes = std::collections::HashMap::from([(metrics.surface_id, scene)]);
    let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
        &scenes,
        compositor.snapshot_multi(),
        &mut MeshCache::new(),
        &mut bindings.begin_materialization_for_test(0),
        |_| 1.0,
        0,
    ).expect("scene must satisfy DrawPlan Build admission");
    let image_batches = plan
        .surface_scene(metrics.surface_id)
        .unwrap()
        .batches
        .iter()
        .filter(|b| {
            matches!(
                b.key.pipeline,
                PipelineId::Image | PipelineId::CanonicalOverNeutral
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        image_batches.len(),
        1,
        "exactly one visible viewport primitive"
    );
    assert_eq!(
        image_batches[0].key.pipeline,
        if terminal {
            PipelineId::CanonicalOverNeutral
        } else {
            PipelineId::Image
        }
    );
    renderer.advance_frame();
    let compiled = renderer
        .compile_multi(&plan)
        .unwrap()
        .expect_ready("native Compile must be ready");
    assert_eq!(
        compiled.presence.get(&metrics.surface_id).unwrap().len(),
        1,
        "actual generation is retained by Compile"
    );
    compiled
}

fn hal381_composed_pixels(
    renderer: &mut WgpuRenderer,
    viewport: &mut Viewport3D,
    metrics: &CustomRenderTargetMetrics,
    compositor: &Compositor,
    terminal: bool,
) -> Vec<[u8; 4]> {
    let compiled = hal381_compile_presence(renderer, viewport, metrics, compositor, terminal);
    read_compiled_surface_pixels(
        renderer,
        &compiled,
        metrics.surface_id,
        metrics.target_physical_extent.width,
        metrics.target_physical_extent.height,
    )
}

fn read_compiled_surface_pixels(
    renderer: &WgpuRenderer,
    compiled: &crate::renderer::compiled_draw_plan::MultiTargetDrawPlan,
    surface: SurfaceId,
    w: u32,
    h: u32,
) -> Vec<[u8; 4]> {
    read_surface_pixels(renderer, w, h, |view| {
        renderer.encode_compiled_target_for_test(compiled, surface, view)
    })
}

fn read_surface_pixels(
    renderer: &WgpuRenderer,
    w: u32,
    h: u32,
    encode: impl FnOnce(&wgpu::TextureView) -> Option<crate::renderer::frosted_glass::EncodedTargetCommands>,
) -> Vec<[u8; 4]> {
    let gpu = renderer.gpu_resources();
    let output = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("HAL381 production UI endpoint readback"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: gpu.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let render = encode(&output.create_view(&Default::default())).unwrap();
    let pitch = (w * 4).div_ceil(256) * 256;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("HAL381 rounded-edge output bytes"),
        size: u64::from(pitch * h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut copy = gpu.device.create_command_encoder(&Default::default());
    copy.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &output,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(pitch),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    renderer.submit_compiled_target_for_test(render);
    gpu.queue.submit([copy.finish()]);
    let (send, receive) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |r| send.send(r).unwrap());
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    receive.recv().unwrap().unwrap();
    let bytes = buffer.slice(..).get_mapped_range();
    let mut pixels = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let i = (y * pitch + x * 4) as usize;
            let mut p: [u8; 4] = bytes[i..i + 4].try_into().unwrap();
            if matches!(
                gpu.format,
                wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
            ) {
                p.swap(0, 2);
            }
            pixels.push(p);
        }
    }
    drop(bytes);
    buffer.unmap();
    pixels
}

#[test]
fn hal381_one_clip_terminal_matches_true_front_at_fractional_rounded_edge_n1_n4() {
    use crate::three_d::{
        LoadingPresenceTransitionDuration3D as Duration, OrthographicProjection,
        PresentationMotionPolicy,
    };
    for (n, millis) in [(1, 160), (4, 160), (1, 3_000), (4, 3_000)] {
        let (mut renderer, context, _) = setup(PolicyLimits3D::conservative()).unwrap();
        let (proxy, association) = hal381_proxy_fixture(&context);
        let rect = RectF::new(0.0, 0.0, 64.0, 64.0);
        let mut compositor = Compositor::new(rect);
        let surface = compositor.create_surface(0, rect, SceneKey::BASE);
        renderer
            .register_headless_render_target(surface, (64, 64), 1.0)
            .unwrap();
        let metrics = active_metrics_for_surface(surface, 64, 64, 1.0);
        let angle = std::f32::consts::FRAC_PI_8;
        let view = ViewDescriptor3::new(
            RigidPose3::new(
                WorldPoint3::try_new(0.0, 0.0, 3.0).unwrap(),
                Orientation3::try_from_xyzw(0.0, 0.0, angle.sin(), angle.cos()).unwrap(),
            ),
            OrthographicProjection::try_new(1.7, 0.1, 10.0)
                .unwrap()
                .into(),
        );
        let mut viewport = Viewport3D::new_loading_presence(
            context.clone(),
            proxy,
            Viewport3DViewRevision::new(1),
            view,
            SampleCount3D::try_new(n).unwrap(),
            PresentationMotionPolicy {
                allow_nonessential_motion: true,
            },
        )
        .unwrap();
        viewport.on_mount();
        let duration = Duration::try_from_millis(millis).unwrap();
        if duration != Duration::DEFAULT {
            assert!(
                viewport
                    .set_loading_presence_transition_duration(duration)
                    .unwrap()
            );
        }
        let request = viewport.loading_presence_request(&association).unwrap();
        let mut timeline = Timeline::new();
        hal372_update(&mut viewport, &mut timeline, 0.0);
        viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        let geometry = consumer_pbr_geometry(&context);
        let full = consumer_pbr_source(&context, &geometry, n, false, 1);
        viewport
            .request_loading_presence_pbr(full, &request, Viewport3DViewRevision::new(1), view)
            .unwrap();
        viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        hal372_update(&mut viewport, &mut timeline, 0.0);
        renderer.drain_pending_image_registrations();
        hal372_update(&mut viewport, &mut timeline, 0.0);
        let seconds = f64::from(millis) / 1_000.0;
        // The last transition frame can round its smoothstep weight to one
        // before reaching the actual elapsed-time threshold.
        hal372_update(&mut viewport, &mut timeline, seconds - 0.0000001);
        assert!(!viewport.loading_presence_terminal_for_test(surface));
        let transition =
            hal381_composed_pixels(&mut renderer, &mut viewport, &metrics, &compositor, false);
        hal372_update(&mut viewport, &mut timeline, seconds + 0.0001);
        assert!(viewport.loading_presence_terminal_for_test(surface));
        assert!(
            !viewport.needs_update(),
            "no perpetual terminal frame demand"
        );
        let terminal =
            hal381_composed_pixels(&mut renderer, &mut viewport, &metrics, &compositor, true);
        // Fixture-specific 8-bit native-format endpoint envelope, not a claim
        // about universal FP16 rounding or physical display scanout.
        let maximum = transition
            .iter()
            .zip(&terminal)
            .flat_map(|(a, b)| (0..4).map(move |c| a[c].abs_diff(b[c])))
            .max()
            .unwrap();
        assert!(maximum <= 2, "N{n} endpoint channel difference {maximum}");
        let decode = |v: u8| {
            let v = f32::from(v) / 255.0;
            if renderer.gpu_resources().format.is_srgb() {
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            } else {
                v
            }
        };
        let edge = terminal[5 * 64 + 5];
        let full = read_r027_fp16_at(
            viewport.hdr_front_for_test(surface),
            &renderer.gpu_resources(),
            5,
            5,
        );
        if n == 4 {
            assert!(
                full[3] > 0.0 && full[3] < 1.0,
                "actual fractional source coverage at rounded edge: {full:?}"
            );
        }
        let h = (((2.0_f32 * 14.5 * 14.5).sqrt() - 20.0) / 1.0).clamp(0.0, 1.0);
        let coverage = 1.0 - h * h * (3.0 - 2.0 * h);
        assert!(coverage > 0.0 && coverage < 1.0);
        for c in 0..3 {
            let h = full[c] + (1.0 - full[3]) * [0.025, 0.031, 0.040][c];
            let expected = coverage * h + (1.0 - coverage) * [0.40, 0.05, 0.20][c];
            assert!(
                (decode(edge[c]) - expected).abs() < 0.006,
                "one clip, fractional source coverage, U!=B: N{n} edge={edge:?} c={coverage} expected={expected}"
            );
        }
        assert_eq!(edge[3], 255);
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        renderer
            .gpu_resources()
            .device
            .poll(wgpu::PollType::Wait)
            .unwrap();
    }
}

#[test]
fn hal381_scoped_source_completion_refuses_old_selection_mount_view_samples_and_context() {
    use crate::three_d::PresentationMotionPolicy;
    let (_renderer, context, view) = setup(PolicyLimits3D::conservative()).unwrap();
    let (a, association) = hal381_proxy_fixture(&context);
    let (b, _) = hal381_proxy_fixture(&context);
    let motion = PresentationMotionPolicy {
        allow_nonessential_motion: false,
    };
    let mut viewport = Viewport3D::new_loading_presence(
        context.clone(),
        a.clone(),
        Viewport3DViewRevision::new(1),
        view,
        SampleCount3D::ONE,
        motion,
    )
    .unwrap();
    assert!(
        viewport.loading_presence_request(&association).is_err(),
        "no fabricated mount"
    );
    viewport.on_mount();
    let first = viewport.loading_presence_request(&association).unwrap();
    let full = consumer_pbr_source(&context, &consumer_pbr_geometry(&context), 1, false, 1);
    viewport
        .request_loading_presence(
            b,
            Viewport3DViewRevision::new(1),
            view,
            SampleCount3D::ONE,
            motion,
        )
        .unwrap();
    viewport
        .request_loading_presence(
            a.clone(),
            Viewport3DViewRevision::new(1),
            view,
            SampleCount3D::ONE,
            motion,
        )
        .unwrap();
    assert!(
        viewport
            .request_loading_presence_pbr(
                full.clone(),
                &first,
                Viewport3DViewRevision::new(1),
                view
            )
            .is_err(),
        "A/B/A cannot revive the old A ticket"
    );
    let old_view = viewport.loading_presence_request(&association).unwrap();
    viewport
        .request_loading_presence(
            a.clone(),
            Viewport3DViewRevision::new(2),
            view,
            SampleCount3D::ONE,
            motion,
        )
        .unwrap();
    assert!(
        viewport
            .request_loading_presence_pbr(
                full.clone(),
                &old_view,
                Viewport3DViewRevision::new(2),
                view
            )
            .is_err()
    );
    let old_samples = viewport.loading_presence_request(&association).unwrap();
    viewport
        .request_loading_presence(
            a.clone(),
            Viewport3DViewRevision::new(2),
            view,
            SampleCount3D::FOUR,
            motion,
        )
        .unwrap();
    let full4 = consumer_pbr_source(&context, &consumer_pbr_geometry(&context), 4, false, 1);
    assert!(
        viewport
            .request_loading_presence_pbr(
                full4.clone(),
                &old_samples,
                Viewport3DViewRevision::new(2),
                view
            )
            .is_err()
    );
    let old_mount = viewport.loading_presence_request(&association).unwrap();
    viewport.on_unmount();
    viewport.on_mount();
    viewport
        .request_loading_presence(
            a,
            Viewport3DViewRevision::new(2),
            view,
            SampleCount3D::FOUR,
            motion,
        )
        .unwrap();
    assert!(
        viewport
            .request_loading_presence_pbr(full4, &old_mount, Viewport3DViewRevision::new(2), view)
            .is_err()
    );
    let current = viewport.loading_presence_request(&association).unwrap();
    let (_other_renderer, other_context, _) = setup(PolicyLimits3D::conservative()).unwrap();
    let foreign = consumer_pbr_source(
        &other_context,
        &consumer_pbr_geometry(&other_context),
        4,
        false,
        1,
    );
    assert!(
        viewport
            .request_loading_presence_pbr(foreign, &current, Viewport3DViewRevision::new(2), view)
            .is_err()
    );
    assert!(
        viewport.loading_presence_request(&association).is_ok(),
        "refusal preserves the current qualified proxy request"
    );
    assert!(
        viewport.current_prepared_target().is_none(),
        "no rejected source acquired a front"
    );
}

fn hal381_resolve_front(
    viewport: &mut Viewport3D,
    renderer: &mut WgpuRenderer,
    timeline: &mut Timeline,
    metrics: &CustomRenderTargetMetrics,
    time: f64,
) {
    viewport.prepare_custom_render(metrics);
    renderer.drain_pending_image_registrations();
    hal372_update(viewport, timeline, time);
    renderer.drain_pending_image_registrations();
    hal372_update(viewport, timeline, time);
    renderer.drain_pending_image_registrations();
}

#[test]
fn hal381_transition_duration_checks_integer_domain() {
    use crate::three_d::{
        LoadingPresenceError3D as Error, LoadingPresenceTransitionDuration3D as Duration,
    };
    assert_eq!(Duration::DEFAULT.as_millis(), 160);
    for millis in [80, 160, 3_000] {
        assert_eq!(
            Duration::try_from_millis(millis).unwrap().as_millis(),
            millis
        );
    }
    for millis in [79, 3_001] {
        assert!(matches!(
            Duration::try_from_millis(millis),
            Err(Error::Source(_))
        ));
    }
}

#[test]
fn hal381_transition_duration_uses_registered_front_and_freezes_per_occurrence_n1_n4() {
    use crate::three_d::{
        LoadingPresenceError3D as Error, LoadingPresenceTransitionDuration3D as Duration,
        PresentationMotionPolicy,
    };
    for n in [1, 4] {
        let (mut renderer, context, _) = setup(PolicyLimits3D::conservative()).unwrap();
        let gpu = renderer.gpu_resources();
        let (a, association) = hal381_proxy_fixture(&context);
        let (b, _) = hal381_proxy_fixture(&context);
        let full = consumer_pbr_source(&context, &consumer_pbr_geometry(&context), n, false, 1);
        let view = hal374_view();
        let samples = SampleCount3D::try_new(n).unwrap();
        let motion = PresentationMotionPolicy {
            allow_nonessential_motion: true,
        };
        for millis in [80, 160, 3_000] {
            let duration = Duration::try_from_millis(millis).unwrap();
            let other =
                Duration::try_from_millis(if millis == 3_000 { 80 } else { 3_000 }).unwrap();
            let revision = Viewport3DViewRevision::new(1);
            let mut viewport = Viewport3D::new_loading_presence(
                context.clone(),
                a.clone(),
                revision,
                view,
                samples,
                motion,
            )
            .unwrap();
            assert!(matches!(
                viewport.set_loading_presence_transition_duration(duration),
                Err(Error::Association(_))
            ));
            viewport.on_mount();
            let metrics = active_metrics(38140, 64, 64, 1.0);
            let surface = metrics.surface_id;
            let mut time = Timeline::new();
            hal372_update(&mut viewport, &mut time, 0.0);
            let preview = viewport.prepare_custom_render(&metrics);
            renderer.drain_pending_image_registrations();
            let request = viewport.loading_presence_request(&association).unwrap();
            assert_eq!(
                viewport
                    .set_loading_presence_transition_duration(duration)
                    .unwrap(),
                duration != Duration::DEFAULT
            );
            assert!(
                !viewport
                    .set_loading_presence_transition_duration(duration)
                    .unwrap()
            );
            assert!(
                !viewport
                    .request_loading_presence(a.clone(), revision, view, samples, motion)
                    .unwrap()
            );
            let unchanged = viewport.prepare_custom_render(&metrics);
            assert!(!unchanged.front_publication_changed);
            assert_eq!(
                unchanged.presentation_binding(),
                preview.presentation_binding()
            );

            viewport
                .request_loading_presence_pbr(full.clone(), &request, revision, view)
                .unwrap();
            viewport.prepare_custom_render(&metrics);
            let texture = viewport.target_texture_id_for_test(surface).unwrap();
            let swaps = viewport.hdr_swaps_for_test(surface);
            let serial = viewport
                .status_for(surface)
                .unwrap()
                .committed_material()
                .unwrap()
                .request_serial();
            // A committed CPU tuple is insufficient to freeze the setting.
            assert!(
                viewport
                    .set_loading_presence_transition_duration(other)
                    .unwrap()
            );
            assert!(
                viewport
                    .set_loading_presence_transition_duration(duration)
                    .unwrap()
            );
            hal381_resolve_front(&mut viewport, &mut renderer, &mut time, &metrics, 0.0);
            assert_eq!(
                viewport.loading_presence_target_progress_for_test(surface),
                Some((0.0, false))
            );
            assert!(matches!(
                viewport.set_loading_presence_transition_duration(other),
                Err(Error::Association(_))
            ));
            assert!(
                !viewport
                    .set_loading_presence_transition_duration(duration)
                    .unwrap()
            );

            let seconds = f64::from(millis) / 1_000.0;
            for (fraction, weight) in [(0.25, 0.15625), (0.5, 0.5)] {
                hal372_update(&mut viewport, &mut time, seconds * fraction);
                assert_eq!(
                    viewport.loading_presence_target_progress_for_test(surface),
                    Some((weight, false))
                );
            }
            hal372_update(&mut viewport, &mut time, seconds - 0.0001);
            assert!(!viewport.loading_presence_terminal_for_test(surface));
            hal372_update(&mut viewport, &mut time, seconds);
            assert!(viewport.loading_presence_terminal_for_test(surface));
            assert!(!viewport.needs_update());
            assert_eq!(viewport.target_texture_id_for_test(surface), Some(texture));
            assert_eq!(viewport.hdr_swaps_for_test(surface), swaps);
            let committed = viewport
                .status_for(surface)
                .unwrap()
                .committed_material()
                .unwrap();
            assert_eq!(committed.request_serial(), serial);
            assert!(Arc::ptr_eq(committed.source(), &full.0));

            if millis == 3_000 {
                let revision = Viewport3DViewRevision::new(2);
                assert!(
                    viewport
                        .request_loading_presence(a.clone(), revision, view, samples, motion)
                        .unwrap()
                );
                let resized = active_metrics_for_surface(surface, 80, 72, 1.0);
                viewport.prepare_custom_render(&resized);
                renderer.drain_pending_image_registrations();
                assert!(
                    !viewport
                        .set_loading_presence_transition_duration(duration)
                        .unwrap()
                );
                assert!(matches!(
                    viewport.set_loading_presence_transition_duration(other),
                    Err(Error::Association(_))
                ));
                for proxy in [&b, &a] {
                    assert!(
                        viewport
                            .request_loading_presence(
                                proxy.clone(),
                                revision,
                                view,
                                samples,
                                motion
                            )
                            .unwrap()
                    );
                    assert!(
                        !viewport
                            .set_loading_presence_transition_duration(Duration::DEFAULT)
                            .unwrap()
                    );
                    assert!(
                        viewport
                            .set_loading_presence_transition_duration(duration)
                            .unwrap()
                    );
                }
                assert!(viewport.cancel_loading_presence());
                assert!(matches!(
                    viewport.set_loading_presence_transition_duration(duration),
                    Err(Error::Association(_))
                ));
            }
            viewport.on_unmount();
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
        }
    }
}

#[test]
fn hal381_two_targets_have_independent_ready_times_on_one_timeline_n1_n4() {
    use crate::three_d::{
        LoadingPresenceError3D, LoadingPresenceTransitionDuration3D, PresentationMotionPolicy,
    };
    for n in [1, 4] {
        let (mut renderer, context, view) = setup(PolicyLimits3D::conservative()).unwrap();
        let (proxy, association) = hal381_proxy_fixture(&context);
        let mut viewport = Viewport3D::new_loading_presence(
            context.clone(),
            proxy,
            Viewport3DViewRevision::new(1),
            view,
            SampleCount3D::try_new(n).unwrap(),
            PresentationMotionPolicy {
                allow_nonessential_motion: true,
            },
        )
        .unwrap();
        viewport.on_mount();
        let request = viewport.loading_presence_request(&association).unwrap();
        let a = active_metrics(38131, 64, 64, 1.0);
        let b = active_metrics(38132, 80, 60, 1.0);
        let mut time = Timeline::new();
        hal372_update(&mut viewport, &mut time, 0.0);
        viewport.prepare_custom_render(&a);
        viewport.prepare_custom_render(&b);
        renderer.drain_pending_image_registrations();
        let full = consumer_pbr_source(&context, &consumer_pbr_geometry(&context), n, false, 1);
        viewport
            .request_loading_presence_pbr(full, &request, Viewport3DViewRevision::new(1), view)
            .unwrap();
        hal381_resolve_front(&mut viewport, &mut renderer, &mut time, &a, 1.0);
        assert!(matches!(
            viewport.set_loading_presence_transition_duration(
                LoadingPresenceTransitionDuration3D::try_from_millis(80).unwrap()
            ),
            Err(LoadingPresenceError3D::Association(_))
        ));
        hal381_resolve_front(&mut viewport, &mut renderer, &mut time, &b, 1.04);
        hal372_update(&mut viewport, &mut time, 1.08);
        assert!(
            (viewport
                .loading_presence_target_progress_for_test(a.surface_id)
                .unwrap()
                .0
                - 0.5)
                .abs()
                < 0.0001
        );
        assert!(
            (viewport
                .loading_presence_target_progress_for_test(b.surface_id)
                .unwrap()
                .0
                - 0.15625)
                .abs()
                < 0.0001
        );
        hal372_update(&mut viewport, &mut time, 1.1601);
        renderer.drain_pending_image_registrations();
        assert!(viewport.loading_presence_terminal_for_test(a.surface_id));
        assert!(!viewport.loading_presence_terminal_for_test(b.surface_id));
        assert!(viewport.needs_update());
        hal372_update(&mut viewport, &mut time, 1.2001);
        renderer.drain_pending_image_registrations();
        assert!(viewport.loading_presence_terminal_for_test(b.surface_id));
        assert!(!viewport.needs_update());
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        renderer
            .gpu_resources()
            .device
            .poll(wgpu::PollType::Wait)
            .unwrap();
    }
}

#[test]
fn hal381_static_wait_cancel_retone_and_target_retirement_n1_n4() {
    use crate::three_d::{
        LoadingPresenceTransitionDuration3D, OrthographicProjection, PresentationMotionPolicy,
    };
    for n in [1, 4] {
        let (mut renderer, context, _) = setup(PolicyLimits3D::conservative()).unwrap();
        let gpu = renderer.gpu_resources();
        let view = ViewDescriptor3::new(
            RigidPose3::new(
                WorldPoint3::try_new(0.0, 0.0, 3.0).unwrap(),
                Orientation3::identity(),
            ),
            OrthographicProjection::try_new(3.0, 0.1, 10.0)
                .unwrap()
                .into(),
        );
        let (proxy, association) = hal381_proxy_fixture(&context);
        let mut viewport = Viewport3D::new_loading_presence(
            context.clone(),
            proxy.clone(),
            Viewport3DViewRevision::new(1),
            view,
            SampleCount3D::try_new(n).unwrap(),
            PresentationMotionPolicy {
                allow_nonessential_motion: false,
            },
        )
        .unwrap();
        viewport.on_mount();
        assert!(
            viewport
                .set_loading_presence_transition_duration(
                    LoadingPresenceTransitionDuration3D::try_from_millis(3_000).unwrap()
                )
                .unwrap()
        );
        let request = viewport.loading_presence_request(&association).unwrap();
        let metrics = active_metrics(38141, 64, 64, 1.0);
        let mut time = Timeline::new();
        hal372_update(&mut viewport, &mut time, 0.0);
        viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        hal372_update(&mut viewport, &mut time, 100.0);
        assert!(!viewport.needs_update(), "static waiting is not polling");
        assert_eq!(viewport.loading_presence_weight_for_test(), Some(0.0));
        let full = consumer_pbr_source(&context, &consumer_pbr_geometry(&context), n, false, 1);
        viewport
            .request_loading_presence_pbr(
                full.clone(),
                &request,
                Viewport3DViewRevision::new(1),
                view,
            )
            .unwrap();
        hal381_resolve_front(&mut viewport, &mut renderer, &mut time, &metrics, 100.0);
        assert!(viewport.loading_presence_terminal_for_test(metrics.surface_id));
        assert!(!viewport.needs_update());
        let original = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        let mut changed = hal372_copy_scene_members(&full);
        changed.hdr.revision = 2;
        changed.hdr.exposure_ev = 1.0;
        let changed = crate::three_d::PbrScene3D(Arc::new(changed));
        viewport
            .request_loading_presence_pbr(
                changed.clone(),
                &request,
                Viewport3DViewRevision::new(1),
                view,
            )
            .unwrap();
        hal381_resolve_front(&mut viewport, &mut renderer, &mut time, &metrics, 100.0);
        assert!(
            viewport.loading_presence_error().is_none(),
            "{:?}",
            viewport.loading_presence_error()
        );
        assert!(viewport.loading_presence_terminal_for_test(metrics.surface_id));
        let exposed = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        assert!(exposed[0] > original[0]);
        assert_eq!(exposed[3], original[3]);
        assert!(viewport.cancel_loading_presence());
        let ordinary = viewport.prepare_custom_render(&metrics);
        assert!(ordinary.presentation_binding().is_some());
        assert!(
            Arc::ptr_eq(
                viewport
                    .status_for(metrics.surface_id)
                    .unwrap()
                    .committed_material()
                    .unwrap()
                    .source(),
                &changed.0
            ),
            "cancel after full admission retains the genuine new source"
        );
        viewport
            .request_loading_presence(
                proxy.clone(),
                Viewport3DViewRevision::new(1),
                view,
                SampleCount3D::try_new(n).unwrap(),
                PresentationMotionPolicy {
                    allow_nonessential_motion: false,
                },
            )
            .unwrap();
        viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        assert!(viewport.cancel_loading_presence());
        viewport.prepare_custom_render(&metrics);
        assert!(
            Arc::ptr_eq(
                viewport
                    .status_for(metrics.surface_id)
                    .unwrap()
                    .committed_material()
                    .unwrap()
                    .source(),
                &changed.0
            ),
            "cancel before new full admission restores the true backup"
        );
        viewport
            .request_loading_presence(
                proxy,
                Viewport3DViewRevision::new(1),
                view,
                SampleCount3D::try_new(n).unwrap(),
                PresentationMotionPolicy {
                    allow_nonessential_motion: false,
                },
            )
            .unwrap();
        let resized = active_metrics_for_surface(metrics.surface_id, 800, 600, 1.0);
        viewport.prepare_custom_render(&resized);
        renderer.drain_pending_image_registrations();
        assert!(viewport.loading_presence_error().is_none());
        assert_eq!(
            viewport
                .loading_presence_texture_for_test(metrics.surface_id)
                .unwrap()
                .size()
                .width,
            800
        );
        assert_eq!(viewport.loading_presence_weight_for_test(), Some(0.0));
        gpu.device.destroy();
        let _ = gpu.device.poll(wgpu::PollType::Wait);
        let failed = viewport.prepare_custom_render(&resized);
        assert!(
            failed.presentation_binding().is_none(),
            "lost Device cannot publish a proxy or old front"
        );
        viewport.on_unmount();
    }
}

#[test]
fn hal381_preview_budget_refuses_before_allocating_single_and_aggregate() {
    use crate::three_d::PresentationMotionPolicy;
    let (mut renderer, context, view) = setup(PolicyLimits3D::conservative()).unwrap();
    let gpu = renderer.gpu_resources();
    let (proxy, _) = hal381_proxy_fixture(&context);
    let before = context.target_charges_for_test();
    let mut viewport = Viewport3D::new_loading_presence(
        context.clone(),
        proxy.clone(),
        Viewport3DViewRevision::new(1),
        view,
        SampleCount3D::FOUR,
        PresentationMotionPolicy {
            allow_nonessential_motion: false,
        },
    )
    .unwrap();
    viewport.on_mount();
    let oversized = active_metrics(38151, 4097, 2048, 1.0);
    viewport.prepare_custom_render(&oversized);
    assert!(matches!(
        viewport.loading_presence_error(),
        Some(crate::three_d::LoadingPresenceError3D::Capacity)
    ));
    assert_eq!(
        context.target_charges_for_test(),
        before,
        "single-cap refusal precedes GPU target construction"
    );
    drop(viewport);
    let held = context
        .split_hdr_charges_for_test(
            0,
            context.limits().policy.max_total_attachment_bytes - 100,
            0,
        )
        .unwrap();
    let mut viewport = Viewport3D::new_loading_presence(
        context.clone(),
        proxy,
        Viewport3DViewRevision::new(1),
        view,
        SampleCount3D::FOUR,
        PresentationMotionPolicy {
            allow_nonessential_motion: false,
        },
    )
    .unwrap();
    viewport.on_mount();
    let metrics = active_metrics(38152, 64, 64, 1.0);
    viewport.prepare_custom_render(&metrics);
    assert!(matches!(
        viewport.loading_presence_error(),
        Some(crate::three_d::LoadingPresenceError3D::Context(
            Context3DError::PolicyBudgetExceeded {
                budget: PolicyBudget3D::TotalAttachmentBytes,
                ..
            }
        ))
    ));
    assert_eq!(
        context.target_charges_for_test().1,
        context.limits().policy.max_total_attachment_bytes - 100
    );
    drop(held);
    drop(viewport);
    renderer.drain_pending_image_registrations();
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    assert_eq!(context.target_charges_for_test(), before);
}

#[test]
fn hal381_combined_single_cap_refusal_preserves_current_pbr_n1_n4() {
    use crate::three_d::{
        LoadingPresenceError3D, PbrScene3D, PresentationMotionPolicy, direct_shadow::POOL_BYTES,
    };

    for n in [1, 4] {
        let pixels = 64 * 64;
        let canonical_bytes = pixels * (20 * u64::from(n) + 16) + POOL_BYTES;
        let preview_bytes = pixels * (12 * u64::from(n) + 8);
        let combined = canonical_bytes + preview_bytes;
        let mut policy = PolicyLimits3D::conservative();
        policy.max_active_target_pixels = pixels;
        policy.max_single_target_attachment_bytes = combined - 1;
        let (mut renderer, context, _) = setup(policy).unwrap();
        let gpu = renderer.gpu_resources();
        let (proxy, association) = hal381_proxy_fixture(&context);
        let full = PbrScene3D(r025_source(&context, n, 0, 1.0));
        let revision = Viewport3DViewRevision::new(1);
        let view = r025_view();
        let mut viewport = Viewport3D::new_loading_presence(
            context.clone(),
            proxy,
            revision,
            view,
            SampleCount3D::try_new(n).unwrap(),
            PresentationMotionPolicy {
                allow_nonessential_motion: true,
            },
        )
        .unwrap();
        viewport.on_mount();
        let metrics = active_metrics(38153, 64, 64, 1.0);
        let surface = metrics.surface_id;
        let mut timeline = Timeline::new();
        hal372_update(&mut viewport, &mut timeline, 0.0);
        let preview = viewport.prepare_custom_render(&metrics);
        assert!(
            preview.presentation_binding().is_some(),
            "N{n}: {:?}",
            viewport.loading_presence_error()
        );
        renderer.drain_pending_image_registrations();
        assert_eq!(context.target_charges_for_test(), (pixels, preview_bytes));
        hal372_update(&mut viewport, &mut timeline, 0.02);
        assert!(viewport.needs_update());

        let request = viewport.loading_presence_request(&association).unwrap();
        viewport
            .request_loading_presence_pbr(full.clone(), &request, revision, view)
            .unwrap();
        let canonical = viewport.prepare_custom_render(&metrics);
        assert!(
            viewport.pbr_failure(surface).is_none(),
            "N{n}: {:?}",
            viewport.pbr_failure(surface)
        );
        assert!(matches!(
            viewport.loading_presence_error(),
            Some(LoadingPresenceError3D::Context(Context3DError::PolicyBudgetExceeded {
                budget: PolicyBudget3D::SingleTargetAttachmentBytes,
                requested,
                maximum,
            })) if *requested == combined && *maximum == combined - 1
        ));
        let status = viewport.status_for(surface).unwrap();
        assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
        assert!(status.pbr_committed().unwrap().source().same_identity(&full));
        assert!(canonical.presentation_binding().is_some());
        assert_ne!(
            canonical.presentation_binding(),
            preview.presentation_binding()
        );
        assert_eq!(context.target_charges_for_test(), (pixels, combined));

        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (pixels, canonical_bytes));
        assert_eq!(
            read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu)[3],
            1.0
        );
        hal372_update(&mut viewport, &mut timeline, 0.1);
        assert!(!viewport.needs_update());
        let quiet = viewport.prepare_custom_render(&metrics);
        assert!(!quiet.front_publication_changed);
        assert_eq!(quiet.presentation_binding(), canonical.presentation_binding());
        viewport.on_unmount();
        drop(viewport);
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
    }
}

#[test]
fn hal381_compiled_reader_pins_real_old_front_across_retone_and_release_n1_n4() {
    use crate::three_d::{OrthographicProjection, PresentationMotionPolicy};
    for n in [1, 4] {
        let (mut renderer, context, _) = setup(PolicyLimits3D::conservative()).unwrap();
        let gpu = renderer.gpu_resources();
        let rect = RectF::new(0.0, 0.0, 64.0, 64.0);
        let mut compositor = Compositor::new(rect);
        let surface = compositor.create_surface(0, rect, SceneKey::BASE);
        renderer
            .register_headless_render_target(surface, (64, 64), 1.0)
            .unwrap();
        let metrics = active_metrics_for_surface(surface, 64, 64, 1.0);
        let view = ViewDescriptor3::new(
            RigidPose3::new(
                WorldPoint3::try_new(0.0, 0.0, 3.0).unwrap(),
                Orientation3::identity(),
            ),
            OrthographicProjection::try_new(3.0, 0.1, 10.0)
                .unwrap()
                .into(),
        );
        let (proxy, association) = hal381_proxy_fixture(&context);
        let mut viewport = Viewport3D::new_loading_presence(
            context.clone(),
            proxy,
            Viewport3DViewRevision::new(1),
            view,
            SampleCount3D::try_new(n).unwrap(),
            PresentationMotionPolicy {
                allow_nonessential_motion: false,
            },
        )
        .unwrap();
        viewport.on_mount();
        let request = viewport.loading_presence_request(&association).unwrap();
        let mut timeline = Timeline::new();
        hal372_update(&mut viewport, &mut timeline, 0.0);
        viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        let a = consumer_pbr_source(&context, &consumer_pbr_geometry(&context), n, false, 1);
        viewport
            .request_loading_presence_pbr(a.clone(), &request, Viewport3DViewRevision::new(1), view)
            .unwrap();
        hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.0);
        let held =
            hal381_compile_presence(&mut renderer, &mut viewport, &metrics, &compositor, true);
        let mut b = hal372_copy_scene_members(&a);
        b.hdr.revision = 2;
        b.hdr.exposure_ev = 1.0;
        let b = crate::three_d::PbrScene3D(Arc::new(b));
        viewport
            .request_loading_presence_pbr(b.clone(), &request, Viewport3DViewRevision::new(1), view)
            .unwrap();
        #[cfg(feature = "test-harness")]
        assert!(
            !viewport
                .loading_presence_progress_for_test_harness(surface)
                .unwrap()
                .1,
            "the registered A pin must not be reported as a terminal B generation"
        );
        hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.0);
        assert!(Arc::ptr_eq(
            viewport
                .status_for(surface)
                .unwrap()
                .committed_material()
                .unwrap()
                .source(),
            &b.0
        ));
        let mut c = hal372_copy_scene_members(&b);
        c.hdr.revision = 3;
        c.hdr.exposure_ev = 2.0;
        let c = crate::three_d::PbrScene3D(Arc::new(c));
        viewport
            .request_loading_presence_pbr(c.clone(), &request, Viewport3DViewRevision::new(1), view)
            .unwrap();
        viewport.prepare_custom_render(&metrics);
        assert!(
            viewport.pbr_failure(surface).is_some(),
            "old A is now the backbuffer and remains physically pinned"
        );
        assert!(
            Arc::ptr_eq(
                viewport
                    .status_for(surface)
                    .unwrap()
                    .committed_material()
                    .unwrap()
                    .source(),
                &b.0
            ),
            "B remains attributable last-good, never C"
        );
        drop(held);
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.0);
        assert!(
            viewport.pbr_failure(surface).is_none(),
            "{:?}",
            viewport.pbr_failure(surface)
        );
        assert!(Arc::ptr_eq(
            viewport
                .status_for(surface)
                .unwrap()
                .committed_material()
                .unwrap()
                .source(),
            &c.0
        ));
        assert!(viewport.loading_presence_terminal_for_test(surface));
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
    }
}

#[test]
fn hal381_owner_entry_time_survives_view_resize_and_inactive_targets_n1_n4() {
    use crate::three_d::{OrthographicProjection, PresentationMotionPolicy};
    for n in [1, 4] {
        let (mut renderer, context, _) = setup(PolicyLimits3D::conservative()).unwrap();
        let gpu = renderer.gpu_resources();
        let (proxy, _) = hal381_proxy_fixture(&context);
        let view = ViewDescriptor3::new(
            RigidPose3::new(
                WorldPoint3::try_new(0.0, 0.0, 3.0).unwrap(),
                Orientation3::identity(),
            ),
            OrthographicProjection::try_new(3.0, 0.1, 10.0)
                .unwrap()
                .into(),
        );
        let motion = PresentationMotionPolicy {
            allow_nonessential_motion: true,
        };
        let mut viewport = Viewport3D::new_loading_presence(
            context.clone(),
            proxy.clone(),
            Viewport3DViewRevision::new(1),
            view,
            SampleCount3D::try_new(n).unwrap(),
            motion,
        )
        .unwrap();
        viewport.on_mount();
        let mut timeline = Timeline::new();
        let metrics = active_metrics(38161, 64, 64, 1.0);
        hal372_update(&mut viewport, &mut timeline, 0.0);
        viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        let base = read_r027_fp16(
            viewport
                .loading_presence_texture_for_test(metrics.surface_id)
                .unwrap(),
            &gpu,
        );
        hal372_update(&mut viewport, &mut timeline, 0.8);
        viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        let advected = read_r027_fp16(
            viewport
                .loading_presence_texture_for_test(metrics.surface_id)
                .unwrap(),
            &gpu,
        );
        assert_ne!(advected, base);
        let geometry_bytes = context.resource_usage().unwrap().resident_geometry_bytes;
        viewport
            .request_loading_presence(
                proxy,
                Viewport3DViewRevision::new(2),
                view,
                SampleCount3D::try_new(n).unwrap(),
                motion,
            )
            .unwrap();
        hal372_update(&mut viewport, &mut timeline, 0.8);
        viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        assert_eq!(
            read_r027_fp16(
                viewport
                    .loading_presence_texture_for_test(metrics.surface_id)
                    .unwrap(),
                &gpu
            ),
            advected
        );
        assert_eq!(
            context.resource_usage().unwrap().resident_geometry_bytes,
            geometry_bytes,
            "view refresh does not reupload geometry"
        );
        let resized = active_metrics_for_surface(metrics.surface_id, 192, 192, 1.0);
        viewport.prepare_custom_render(&resized);
        renderer.drain_pending_image_registrations();
        hal372_update(&mut viewport, &mut timeline, 0.8);
        viewport.prepare_custom_render(&resized);
        renderer.drain_pending_image_registrations();
        // Match the original (32, 32) center with an odd integer resize ratio.
        assert_eq!(
            read_r027_fp16_at(
                viewport
                    .loading_presence_texture_for_test(metrics.surface_id)
                    .unwrap(),
                &gpu,
                97,
                97,
            ),
            advected,
            "target refresh cannot reset source entry time"
        );
        let mut inactive = resized;
        inactive.activity = CustomRenderActivity::Inactive;
        viewport.prepare_custom_render(&inactive);
        hal372_update(&mut viewport, &mut timeline, 0.9);
        assert!(
            !viewport.needs_update(),
            "unavailable target owns no infinite frame demand"
        );
        hal372_update(&mut viewport, &mut timeline, 3.2);
        viewport.prepare_custom_render(&resized);
        renderer.drain_pending_image_registrations();
        hal372_update(&mut viewport, &mut timeline, 3.2);
        viewport.prepare_custom_render(&resized);
        renderer.drain_pending_image_registrations();
        assert_eq!(
            read_r027_fp16_at(
                viewport
                    .loading_presence_texture_for_test(metrics.surface_id)
                    .unwrap(),
                &gpu,
                97,
                97,
            ),
            base,
            "restore uses the same occurrence's actual owner time"
        );
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
    }
}

#[test]
fn hal381_timeline_refusal_retires_private_targets_without_another_update() {
    use crate::three_d::PresentationMotionPolicy;
    let (mut renderer, context, view) = setup(PolicyLimits3D::conservative()).unwrap();
    let (proxy, _) = hal381_proxy_fixture(&context);
    let mut viewport = Viewport3D::new_loading_presence(
        context.clone(),
        proxy,
        Viewport3DViewRevision::new(1),
        view,
        SampleCount3D::ONE,
        PresentationMotionPolicy {
            allow_nonessential_motion: true,
        },
    )
    .unwrap();
    viewport.on_mount();
    let mut time = Timeline::with_capacity(0);
    let metrics = active_metrics(38171, 64, 64, 1.0);
    hal372_update(&mut viewport, &mut time, 0.0);
    viewport.prepare_custom_render(&metrics);
    renderer.drain_pending_image_registrations();
    assert!(context.target_charges_for_test().1 > 0);
    hal372_update(&mut viewport, &mut time, 0.1);
    assert!(viewport.loading_presence_error().is_some());
    assert!(!viewport.needs_update());
    assert!(
        viewport
            .prepare_custom_render(&metrics)
            .presentation_binding()
            .is_none()
    );
    renderer.drain_pending_image_registrations();
    renderer
        .gpu_resources()
        .device
        .poll(wgpu::PollType::Wait)
        .unwrap();
    assert_eq!(context.target_charges_for_test(), (0, 0));
}
#[test]
fn hal381_shutdown_retention_does_not_form_a_queue_owner_cycle() {
    use crate::three_d::{OrthographicProjection, PresentationMotionPolicy};
    let queue = {
        let (mut renderer, context, _) = setup(PolicyLimits3D::conservative()).unwrap();
        let gpu = renderer.gpu_resources();
        let weak = Arc::downgrade(&gpu.queue);
        let (proxy, association) = hal381_proxy_fixture(&context);
        let view = ViewDescriptor3::new(
            RigidPose3::new(
                WorldPoint3::try_new(0.0, 0.0, 3.0).unwrap(),
                Orientation3::identity(),
            ),
            OrthographicProjection::try_new(3.0, 0.1, 10.0)
                .unwrap()
                .into(),
        );
        let mut viewport = Viewport3D::new_loading_presence(
            context.clone(),
            proxy,
            Viewport3DViewRevision::new(1),
            view,
            SampleCount3D::FOUR,
            PresentationMotionPolicy {
                allow_nonessential_motion: false,
            },
        )
        .unwrap();
        viewport.on_mount();
        let request = viewport.loading_presence_request(&association).unwrap();
        let metrics = active_metrics(38181, 64, 64, 1.0);
        let mut timeline = Timeline::new();
        hal372_update(&mut viewport, &mut timeline, 0.0);
        viewport.prepare_custom_render(&metrics);
        renderer.drain_pending_image_registrations();
        let full = consumer_pbr_source(&context, &consumer_pbr_geometry(&context), 4, false, 1);
        viewport
            .request_loading_presence_pbr(full, &request, Viewport3DViewRevision::new(1), view)
            .unwrap();
        hal381_resolve_front(&mut viewport, &mut renderer, &mut timeline, &metrics, 0.0);
        assert!(viewport.loading_presence_terminal_for_test(metrics.surface_id));
        // Deliberately close without a final Device::poll/extra submit. This
        // exercises the actual renderer registry retirement and queued guards.
        drop(viewport);
        drop(context);
        drop(gpu);
        drop(renderer);
        weak
    };
    assert!(
        queue.upgrade().is_none(),
        "a completed/retiring frame cannot own its Queue through its callback"
    );
}
fn hal372_quad_source(
    context: &Context3D,
    samples: u32,
    occlusion: bool,
) -> crate::three_d::PbrScene3D {
    use crate::three_d::hdr::HdrSource3D;
    let vertices = [
        [-1.0, -1.0, 0.0],
        [1.0, -1.0, 0.0],
        [1.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0],
    ]
    .into_iter()
    .map(|p| PbrVertexSource3D {
        position: LocalPoint3::try_new(p[0], p[1], p[2]).unwrap(),
        normal: PbrUnitDirection3D::try_new([0.0, 0.0, 1.0]).unwrap(),
        uv0: None,
        color: None,
        tangent: None,
    })
    .collect();
    let geometry = context
        .register_pbr_geometry(
            PbrGeometrySource3D::try_new(
                vertices,
                GeometryIndices::from_u16(vec![0, 1, 2, 0, 2, 3]),
            )
            .unwrap(),
            None,
        )
        .unwrap();
    let mut packets = Vec::new();
    let mut placements = Vec::new();
    for i in 0..if occlusion { 2 } else { 1 } {
        let mut material = PbrMaterialSource3D::defaults(372100 + i, 1);
        material.emissive_rgb = if i == 0 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let material = context.register_pbr_material(material, None).unwrap();
        packets.push(MaterialPacketSource3D::PbrMaterial {
            geometry: geometry.clone(),
            material,
            raster: RasterMode::SingleSided,
            stable_ordinal: i,
        });
        placements.push(
            ModelPlacement3::try_new(
                WorldPoint3::try_new(0.0, 0.0, if occlusion && i == 0 { 1.0 } else { 0.0 })
                    .unwrap(),
                Orientation3::identity(),
                PositiveScale3::try_new(1.0, 1.0, 1.0).unwrap(),
            )
            .unwrap(),
        );
    }
    let snapshot = context
        .admit_material_snapshot(StructuralRevision::new(1), packets)
        .unwrap();
    let model = context
        .admit_material_model(snapshot.clone(), ModelRevision::new(1), placements)
        .unwrap();
    let source = MaterialSceneSource3D {
        snapshot,
        model,
        hdr: HdrSource3D {
            identity: 372200,
            revision: 1,
            exposure_ev: 0.0,
            maximum_rgb: [1.0; 3],
        },
        samples,
        direct: None,
        indirect: None,
        observe: false,
    };
    source.validate(context).unwrap();
    crate::three_d::PbrScene3D(Arc::new(source))
}

fn hal372_extent(
    context: &Context3D,
    source: &crate::three_d::PbrScene3D,
) -> crate::three_d::PbrObjectRevealExtent3D {
    let (job, pending) = context
        .begin_pbr_object_reveal_extent(source, 1 << 20)
        .unwrap();
    let result = std::thread::spawn(move || job.verify(Arc::new(AtomicBool::new(false))))
        .join()
        .unwrap()
        .unwrap();
    context
        .finish_pbr_object_reveal_extent(pending, result, source)
        .unwrap()
}

fn hal372_update(viewport: &mut Viewport3D, timeline: &mut Timeline, seconds: f64) {
    timeline.update(seconds).unwrap();
    let mut cx = crate::core::widget::UpdateContext::new(Some(
        crate::core::animation::AnimationContext::new(timeline),
    ));
    viewport.update(0.0, &mut cx);
}

fn hal372_copy_scene_members(source: &crate::three_d::PbrScene3D) -> MaterialSceneSource3D {
    MaterialSceneSource3D {
        snapshot: source.0.snapshot.clone(),
        model: source.0.model.clone(),
        hdr: source.0.hdr.clone(),
        samples: source.0.samples,
        direct: source.0.direct.clone(),
        indirect: source.0.indirect.clone(),
        observe: source.0.observe,
    }
}

fn hal372_independent_source(
    context: &Context3D,
    samples: u32,
    identity: u64,
    ev: f32,
) -> crate::three_d::PbrScene3D {
    let source = hal372_quad_source(context, samples, false);
    let mut independent = hal372_copy_scene_members(&source);
    independent.hdr.identity = identity;
    independent.hdr.exposure_ev = ev;
    independent.validate(context).unwrap();
    crate::three_d::PbrScene3D(Arc::new(independent))
}

#[test]
fn hal372_explicit_independent_scene_replacement_aba_n1_n4() {
    use crate::three_d::{OrthographicProjection, PbrObjectRevealRequest3D};
    use std::time::Duration;
    for samples in [1, 4] {
        let (renderer, context, _) =
            setup(PolicyLimits3D::conservative()).expect("actual PBR backend");
        let gpu = renderer.gpu_resources();
        let sources = [
            hal372_independent_source(&context, samples, 372_301, 0.0),
            hal372_independent_source(&context, samples, 372_302, 1.0),
        ];
        let extents = [
            hal372_extent(&context, &sources[0]),
            hal372_extent(&context, &sources[1]),
        ];
        let view = ViewDescriptor3::new(
            RigidPose3::new(
                WorldPoint3::try_new(0.0, 0.0, 3.0).unwrap(),
                Orientation3::identity(),
            ),
            OrthographicProjection::try_new(2.0, 0.1, 10.0)
                .unwrap()
                .into(),
        );
        let metrics = active_metrics(37230, 32, 32, 1.0);
        let mut reference = Vec::new();
        for source in &sources {
            let mut baseline = Viewport3D::new_pbr(
                context.clone(),
                source.clone(),
                Viewport3DViewRevision::new(1),
                view,
            )
            .unwrap();
            baseline.prepare_custom_render(&metrics);
            assert!(baseline.pbr_failure(metrics.surface_id).is_none());
            reference.push(read_r027_fp16_at(
                baseline.hdr_front_for_test(metrics.surface_id),
                &gpu,
                4,
                24,
            ));
        }
        assert_ne!(
            reference[0].map(f32::to_bits),
            reference[1].map(f32::to_bits)
        );
        let mut viewport = Viewport3D::new_pbr(
            context,
            sources[0].clone(),
            Viewport3DViewRevision::new(1),
            view,
        )
        .unwrap();
        viewport.prepare_custom_render(&metrics);
        let key = viewport
            .status_for(metrics.surface_id)
            .unwrap()
            .pbr_committed()
            .unwrap()
            .target_key();
        let mut serial = viewport
            .status_for(metrics.surface_id)
            .unwrap()
            .pbr_committed()
            .unwrap()
            .request_serial();
        let mut timeline = Timeline::new();
        for (step, selected) in [1usize, 0, 1, 0].into_iter().enumerate() {
            let revision = step as u64 + 1;
            let time = step as f64;
            assert!(
                viewport
                    .replace_pbr_scene(
                        sources[selected].clone(),
                        Viewport3DViewRevision::new(1),
                        view
                    )
                    .unwrap()
            );
            assert_eq!(viewport.reveal_progress_for_test(), None);
            assert!(
                viewport
                    .request_pbr_object_reveal(PbrObjectRevealRequest3D {
                        source: sources[selected].clone(),
                        request_revision: revision,
                        duration: Duration::from_millis(900),
                        enabled: true,
                        extent: Some(extents[1 - selected].clone())
                    })
                    .is_err()
            );
            let request = PbrObjectRevealRequest3D {
                source: sources[selected].clone(),
                request_revision: revision,
                duration: Duration::from_millis(900),
                enabled: true,
                extent: Some(extents[selected].clone()),
            };
            assert!(viewport.request_pbr_object_reveal(request.clone()).unwrap());
            hal372_update(&mut viewport, &mut timeline, time);
            viewport.prepare_custom_render(&metrics);
            assert!(
                viewport.pbr_failure(metrics.surface_id).is_none(),
                "{:?}",
                viewport.pbr_failure(metrics.surface_id)
            );
            assert_eq!(
                read_r027_fp16_at(viewport.hdr_front_for_test(metrics.surface_id), &gpu, 4, 24),
                [0.0; 4]
            );
            let tuple = viewport
                .status_for(metrics.surface_id)
                .unwrap()
                .pbr_committed()
                .unwrap();
            assert!(tuple.source().same_identity(&sources[selected]));
            assert_eq!(tuple.target_key(), key);
            assert!(tuple.request_serial() > serial);
            assert_eq!(tuple.structural_revision(), StructuralRevision::new(1));
            assert_eq!(tuple.model_revision(), ModelRevision::new(1));
            serial = tuple.request_serial();
            hal372_update(&mut viewport, &mut timeline, time);
            hal372_update(&mut viewport, &mut timeline, time + 0.45);
            viewport.prepare_custom_render(&metrics);
            assert_eq!(
                read_r027_fp16_at(viewport.hdr_front_for_test(metrics.surface_id), &gpu, 4, 8),
                [0.0; 4]
            );
            assert_eq!(
                read_r027_fp16_at(viewport.hdr_front_for_test(metrics.surface_id), &gpu, 4, 24)
                    .map(f32::to_bits),
                reference[selected].map(f32::to_bits)
            );
            assert!(!viewport.request_pbr_object_reveal(request).unwrap());
            hal372_update(&mut viewport, &mut timeline, time + 0.9);
            viewport.prepare_custom_render(&metrics);
            assert_eq!(viewport.reveal_progress_for_test(), Some(1.0));
            assert!(!viewport.needs_update());
            assert_eq!(
                read_r027_fp16_at(viewport.hdr_front_for_test(metrics.surface_id), &gpu, 4, 8)
                    .map(f32::to_bits),
                reference[selected].map(f32::to_bits)
            );
            assert!(
                viewport
                    .status_for(metrics.surface_id)
                    .unwrap()
                    .pbr_committed()
                    .unwrap()
                    .source()
                    .same_identity(&sources[selected])
            );
        }
    }
}

#[test]
fn hal372_independent_replacement_refusals_preserve_request_front_and_successor_law() {
    let (renderer, context, view) = setup(PolicyLimits3D::conservative()).unwrap();
    let a = hal372_independent_source(&context, 4, 372_401, 0.0);
    let b = hal372_independent_source(&context, 4, 372_402, 1.0);
    let foreign = Context3D::new(renderer.gpu_resources()).unwrap();
    let foreign = hal372_independent_source(&foreign, 4, 372_403, 0.0);
    let mut viewport = Viewport3D::new_pbr(
        context.clone(),
        a.clone(),
        Viewport3DViewRevision::new(1),
        view,
    )
    .unwrap();
    let metrics = active_metrics(37240, 32, 32, 1.0);
    viewport.prepare_custom_render(&metrics);
    let original = viewport
        .status_for(metrics.surface_id)
        .unwrap()
        .pbr_committed()
        .unwrap();
    let serial = original.request_serial();
    let key = original.target_key();
    let image = viewport.target_texture_id_for_test(metrics.surface_id);
    let unchanged = |viewport: &mut Viewport3D| {
        viewport.prepare_custom_render(&metrics);
        assert!(viewport.pbr_failure(metrics.surface_id).is_none());
        let status = viewport.status_for(metrics.surface_id).unwrap();
        assert_eq!(status.pbr_requested().unwrap().request_serial(), serial);
        assert_eq!(status.pbr_committed().unwrap().request_serial(), serial);
        assert!(status.pbr_requested().unwrap().source().same_identity(&a));
        assert!(status.pbr_committed().unwrap().source().same_identity(&a));
        assert_eq!(status.pbr_committed().unwrap().target_key(), key);
        assert_eq!(
            viewport.target_texture_id_for_test(metrics.surface_id),
            image
        );
    };
    assert!(
        viewport
            .request_pbr_scene(b.clone(), Viewport3DViewRevision::new(1), view)
            .is_err()
    );
    unchanged(&mut viewport);
    let mut same_snapshot_new_hdr = hal372_copy_scene_members(&a);
    same_snapshot_new_hdr.hdr.identity = 372_404;
    assert!(
        viewport
            .request_pbr_scene(
                crate::three_d::PbrScene3D(Arc::new(same_snapshot_new_hdr)),
                Viewport3DViewRevision::new(1),
                view
            )
            .is_err()
    );
    unchanged(&mut viewport);
    assert!(
        viewport
            .replace_pbr_scene(a.clone(), Viewport3DViewRevision::new(1), view)
            .is_err()
    );
    unchanged(&mut viewport);
    let same_domain = crate::three_d::PbrScene3D(Arc::new(hal372_copy_scene_members(&a)));
    assert!(
        viewport
            .replace_pbr_scene(same_domain, Viewport3DViewRevision::new(1), view)
            .is_err()
    );
    unchanged(&mut viewport);
    assert!(
        viewport
            .replace_pbr_scene(foreign, Viewport3DViewRevision::new(1), view)
            .is_err()
    );
    unchanged(&mut viewport);
    let mut invalid = hal372_copy_scene_members(&b);
    invalid.model = a.0.model.clone();
    assert!(
        viewport
            .replace_pbr_scene(
                crate::three_d::PbrScene3D(Arc::new(invalid)),
                Viewport3DViewRevision::new(1),
                view
            )
            .is_err()
    );
    unchanged(&mut viewport);
    assert!(
        viewport
            .replace_pbr_scene(b.clone(), Viewport3DViewRevision::new(1), view_at(1.0))
            .is_err()
    );
    unchanged(&mut viewport);
    let MaterialPacketSource3D::PbrMaterial { geometry, .. } = &b.0.snapshot.source_packets()[0]
    else {
        unreachable!()
    };
    context.retire_pbr_geometry(geometry).unwrap();
    assert!(
        viewport
            .replace_pbr_scene(b, Viewport3DViewRevision::new(1), view)
            .is_err()
    );
    unchanged(&mut viewport);
    let mut successor = hal372_copy_scene_members(&a);
    successor.hdr.revision += 1;
    let successor = crate::three_d::PbrScene3D(Arc::new(successor));
    assert!(
        viewport
            .request_pbr_scene(successor.clone(), Viewport3DViewRevision::new(1), view)
            .unwrap()
    );
    viewport.prepare_custom_render(&metrics);
    assert!(
        viewport
            .status_for(metrics.surface_id)
            .unwrap()
            .pbr_committed()
            .unwrap()
            .source()
            .same_identity(&successor)
    );
    let successor_serial = viewport
        .status_for(metrics.surface_id)
        .unwrap()
        .pbr_committed()
        .unwrap()
        .request_serial();
    assert!(
        viewport
            .replace_pbr_scene(a, Viewport3DViewRevision::new(1), view)
            .is_err(),
        "same-domain regression cannot be called a replacement"
    );
    viewport.prepare_custom_render(&metrics);
    let preserved = viewport.status_for(metrics.surface_id).unwrap();
    assert!(
        preserved
            .pbr_requested()
            .unwrap()
            .source()
            .same_identity(&successor)
    );
    assert!(
        preserved
            .pbr_committed()
            .unwrap()
            .source()
            .same_identity(&successor)
    );
    assert_eq!(
        preserved.pbr_requested().unwrap().request_serial(),
        successor_serial
    );
    let c = hal372_independent_source(&context, 4, 372_405, 0.0);
    renderer.gpu_resources().device.destroy();
    let _ = renderer.gpu_resources().device.poll(wgpu::PollType::Wait);
    assert!(
        viewport
            .replace_pbr_scene(c, Viewport3DViewRevision::new(1), view)
            .is_err()
    );
}

#[test]
fn hal372_independent_replacement_failed_last_good_and_explicit_no_effect() {
    use crate::three_d::PbrObjectRevealRequest3D;
    let mut policy = PolicyLimits3D::conservative();
    policy.max_shader_modules = 2;
    let (_renderer, context, view) = setup(policy).unwrap();
    let a = hal372_independent_source(&context, 4, 372_501, 0.0);
    let b = hal372_independent_source(&context, 4, 372_502, 1.0);
    let extent = hal372_extent(&context, &b);
    let metrics = active_metrics(37250, 32, 32, 1.0);
    let mut viewport =
        Viewport3D::new_pbr(context, a.clone(), Viewport3DViewRevision::new(1), view).unwrap();
    viewport.prepare_custom_render(&metrics);
    let image = viewport.target_texture_id_for_test(metrics.surface_id);
    viewport
        .replace_pbr_scene(b.clone(), Viewport3DViewRevision::new(1), view)
        .unwrap();
    viewport
        .request_pbr_object_reveal(PbrObjectRevealRequest3D {
            source: b.clone(),
            request_revision: 1,
            duration: std::time::Duration::from_millis(900),
            enabled: true,
            extent: Some(extent),
        })
        .unwrap();
    let mut timeline = Timeline::new();
    hal372_update(&mut viewport, &mut timeline, 0.0);
    viewport.prepare_custom_render(&metrics);
    assert!(viewport.pbr_failure(metrics.surface_id).is_some());
    let status = viewport.status_for(metrics.surface_id).unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::FailedWithLastGood);
    assert!(status.pbr_requested().unwrap().source().same_identity(&b));
    assert!(status.pbr_committed().unwrap().source().same_identity(&a));
    assert_eq!(
        viewport.target_texture_id_for_test(metrics.surface_id),
        image
    );
    viewport
        .request_pbr_object_reveal(PbrObjectRevealRequest3D {
            source: b.clone(),
            request_revision: 2,
            duration: std::time::Duration::ZERO,
            enabled: false,
            extent: None,
        })
        .unwrap();
    hal372_update(&mut viewport, &mut timeline, 0.01);
    viewport.prepare_custom_render(&metrics);
    assert!(viewport.pbr_failure(metrics.surface_id).is_none());
    assert!(
        viewport
            .status_for(metrics.surface_id)
            .unwrap()
            .pbr_committed()
            .unwrap()
            .source()
            .same_identity(&b)
    );
    assert!(!viewport.needs_update());
}

#[test]
fn hal372_actual_pbr_planar_coverage_and_terminal_n1_n4() {
    use crate::three_d::{OrthographicProjection, PbrObjectRevealRequest3D};
    use std::time::Duration;
    for samples in [1, 4] {
        let (renderer, context, _) =
            setup(PolicyLimits3D::conservative()).expect("HAL372 requires actual backend output");
        let gpu = renderer.gpu_resources();
        let source = hal372_quad_source(&context, samples, false);
        let view = ViewDescriptor3::new(
            RigidPose3::new(
                WorldPoint3::try_new(0.0, 0.0, 3.0).unwrap(),
                Orientation3::identity(),
            ),
            OrthographicProjection::try_new(2.0, 0.1, 10.0)
                .unwrap()
                .into(),
        );
        let metrics = active_metrics(3721, 32, 32, 1.0);
        let mut baseline = Viewport3D::new_pbr(
            context.clone(),
            source.clone(),
            Viewport3DViewRevision::new(1),
            view,
        )
        .unwrap();
        baseline.prepare_custom_render(&metrics);
        assert!(baseline.pbr_failure(metrics.surface_id).is_none());
        let original =
            read_r027_fp16_at(baseline.hdr_front_for_test(metrics.surface_id), &gpu, 4, 24);
        assert!(original[0] > 0.0 && original[3] == 1.0);
        let extent = hal372_extent(&context, &source);
        let mut viewport = Viewport3D::new_pbr(
            context.clone(),
            source.clone(),
            Viewport3DViewRevision::new(1),
            view,
        )
        .unwrap();
        let request = PbrObjectRevealRequest3D {
            source: source.clone(),
            request_revision: 1,
            duration: Duration::from_millis(160),
            enabled: true,
            extent: Some(extent),
        };
        assert!(viewport.request_pbr_object_reveal(request.clone()).unwrap());
        let mut timeline = Timeline::new();
        hal372_update(&mut viewport, &mut timeline, 0.0);
        viewport.prepare_custom_render(&metrics);
        assert!(
            viewport.pbr_failure(metrics.surface_id).is_none(),
            "{:?}",
            viewport.pbr_failure(metrics.surface_id)
        );
        assert_eq!(
            read_r027_fp16_at(viewport.hdr_front_for_test(metrics.surface_id), &gpu, 4, 24),
            [0.0; 4]
        );
        hal372_update(&mut viewport, &mut timeline, 0.0); // first admitted p0 front starts the sole Timeline
        for (time, p, hidden, kept) in [(0.04, 0.25, 23, 24), (0.08, 0.5, 15, 16)] {
            hal372_update(&mut viewport, &mut timeline, time);
            assert_eq!(viewport.reveal_progress_for_test(), Some(p));
            viewport.prepare_custom_render(&metrics);
            assert!(viewport.pbr_failure(metrics.surface_id).is_none());
            assert_eq!(
                read_r027_fp16_at(
                    viewport.hdr_front_for_test(metrics.surface_id),
                    &gpu,
                    4,
                    hidden
                ),
                [0.0; 4]
            );
            assert_eq!(
                read_r027_fp16_at(
                    viewport.hdr_front_for_test(metrics.surface_id),
                    &gpu,
                    4,
                    kept
                )
                .map(f32::to_bits),
                original.map(f32::to_bits)
            );
        }
        assert!(!viewport.request_pbr_object_reveal(request).unwrap());
        hal372_update(&mut viewport, &mut timeline, 0.16);
        viewport.prepare_custom_render(&metrics);
        assert_eq!(viewport.reveal_progress_for_test(), Some(1.0));
        assert!(!viewport.needs_update());
        for y in [1, 15, 16, 23, 24, 30] {
            assert_eq!(
                read_r027_fp16_at(viewport.hdr_front_for_test(metrics.surface_id), &gpu, 4, y)
                    .map(f32::to_bits),
                read_r027_fp16_at(baseline.hdr_front_for_test(metrics.surface_id), &gpu, 4, y)
                    .map(f32::to_bits)
            );
        }
        viewport
            .request_pbr_object_reveal(PbrObjectRevealRequest3D {
                source,
                request_revision: 2,
                duration: Duration::ZERO,
                enabled: false,
                extent: None,
            })
            .unwrap();
        hal372_update(&mut viewport, &mut timeline, 0.17);
        viewport.prepare_custom_render(&metrics);
        assert!(viewport.pbr_failure(metrics.surface_id).is_none());
        assert!(!viewport.needs_update());
        assert_eq!(
            read_r027_fp16_at(viewport.hdr_front_for_test(metrics.surface_id), &gpu, 4, 1)
                .map(f32::to_bits),
            original.map(f32::to_bits)
        );
    }
}

#[test]
fn hal372_actual_hidden_front_does_not_occlude_background_n1_n4() {
    use crate::three_d::{OrthographicProjection, PbrObjectRevealRequest3D};
    for samples in [1, 4] {
        let (renderer, context, _) =
            setup(PolicyLimits3D::conservative()).expect("HAL372 depth proof requires a Device");
        let gpu = renderer.gpu_resources();
        let source = hal372_quad_source(&context, samples, true);
        let q = glam::Quat::from_rotation_x(-std::f32::consts::FRAC_PI_4);
        let view = ViewDescriptor3::new(
            RigidPose3::new(
                WorldPoint3::try_new(0.0, 3.0, 3.0).unwrap(),
                Orientation3::try_from_xyzw(q.x, q.y, q.z, q.w).unwrap(),
            ),
            OrthographicProjection::try_new(4.0, 0.1, 10.0)
                .unwrap()
                .into(),
        );
        let metrics = active_metrics(3722, 32, 32, 1.0);
        let extent = hal372_extent(&context, &source);
        let mut viewport = Viewport3D::new_pbr(
            context,
            source.clone(),
            Viewport3DViewRevision::new(1),
            view,
        )
        .unwrap();
        viewport.prepare_custom_render(&metrics);
        let front = read_r027_fp16_at(
            viewport.hdr_front_for_test(metrics.surface_id),
            &gpu,
            16,
            18,
        );
        assert!(front[0] > 0.0 && front[1] == 0.0 && front[3] == 1.0);
        viewport
            .request_pbr_object_reveal(PbrObjectRevealRequest3D {
                source,
                request_revision: 1,
                duration: std::time::Duration::from_millis(160),
                enabled: true,
                extent: Some(extent),
            })
            .unwrap();
        let mut timeline = Timeline::new();
        hal372_update(&mut viewport, &mut timeline, 0.0);
        viewport.prepare_custom_render(&metrics);
        hal372_update(&mut viewport, &mut timeline, 0.0);
        hal372_update(&mut viewport, &mut timeline, 0.08);
        viewport.prepare_custom_render(&metrics);
        assert!(viewport.pbr_failure(metrics.surface_id).is_none());
        let background = read_r027_fp16_at(
            viewport.hdr_front_for_test(metrics.surface_id),
            &gpu,
            16,
            18,
        );
        assert!(
            background[0] == 0.0 && background[1] > 0.0 && background[3] == 1.0,
            "hidden front wrote false depth: {background:?}"
        );
    }
}
#[test]
fn hal372_timeline_cadence_retarget_resize_and_source_retirement() {
    use crate::three_d::PbrObjectRevealRequest3D;
    use std::time::Duration;
    let (_renderer, context, _) = setup(PolicyLimits3D::conservative()).unwrap();
    let source = hal372_quad_source(&context, 4, false);
    let extent = hal372_extent(&context, &source);
    let view = r025_view();
    let metrics = active_metrics(3723, 32, 32, 1.0);
    for hz in [60, 120] {
        let mut viewport = Viewport3D::new_pbr(
            context.clone(),
            source.clone(),
            Viewport3DViewRevision::new(1),
            view,
        )
        .unwrap();
        let request = crate::three_d::PbrObjectRevealRequest3D {
            source: source.clone(),
            request_revision: 1,
            duration: Duration::from_millis(160),
            enabled: true,
            extent: Some(extent.clone()),
        };
        viewport.request_pbr_object_reveal(request.clone()).unwrap();
        let mut timeline = Timeline::new();
        hal372_update(&mut viewport, &mut timeline, 0.0);
        viewport.prepare_custom_render(&metrics);
        hal372_update(&mut viewport, &mut timeline, 0.0);
        let mut previous = 0.0;
        for frame in 1..=((hz as f64 * 0.16).ceil() as u32) {
            let time = (f64::from(frame) / f64::from(hz)).min(0.16);
            hal372_update(&mut viewport, &mut timeline, time);
            let p = viewport.reveal_progress_for_test().unwrap();
            assert!(p >= previous && p <= 1.0);
            viewport.prepare_custom_render(&metrics);
            assert!(viewport.pbr_failure(metrics.surface_id).is_none());
            assert!(Arc::ptr_eq(
                viewport
                    .status_for(metrics.surface_id)
                    .unwrap()
                    .committed_material()
                    .unwrap()
                    .source(),
                &source.0
            ));
            assert!(!viewport.request_pbr_object_reveal(request.clone()).unwrap());
            previous = p;
        }
        assert_eq!(previous, 1.0);
        assert!(
            !viewport.needs_update(),
            "terminal N4 occurrence must stop engine demand at {hz}Hz"
        );
        let swaps = viewport.hdr_swaps_for_test(metrics.surface_id);
        viewport.prepare_custom_render(&metrics);
        assert_eq!(swaps, viewport.hdr_swaps_for_test(metrics.surface_id));
    }
    let mut viewport = Viewport3D::new_pbr(
        context.clone(),
        source.clone(),
        Viewport3DViewRevision::new(1),
        view,
    )
    .unwrap();
    let request = PbrObjectRevealRequest3D {
        source: source.clone(),
        request_revision: 1,
        duration: Duration::from_millis(160),
        enabled: true,
        extent: Some(extent.clone()),
    };
    viewport.request_pbr_object_reveal(request.clone()).unwrap();
    let mut timeline = Timeline::new();
    hal372_update(&mut viewport, &mut timeline, 0.0);
    viewport.prepare_custom_render(&metrics);
    hal372_update(&mut viewport, &mut timeline, 0.0);
    hal372_update(&mut viewport, &mut timeline, 0.06);
    viewport.prepare_custom_render(&metrics);
    assert_eq!(viewport.reveal_progress_for_test(), Some(0.375));
    let mut retarget = request.clone();
    retarget.request_revision = 2;
    retarget.duration = Duration::from_millis(80);
    viewport.request_pbr_object_reveal(retarget).unwrap();
    hal372_update(&mut viewport, &mut timeline, 0.06);
    assert_eq!(viewport.reveal_progress_for_test(), Some(0.375));
    hal372_update(&mut viewport, &mut timeline, 0.10);
    assert_eq!(viewport.reveal_progress_for_test(), Some(0.6875));
    viewport
        .request_pbr_scene(source.clone(), Viewport3DViewRevision::new(2), view)
        .unwrap();
    let resized = active_metrics(3723, 48, 24, 1.0);
    viewport.prepare_custom_render(&resized);
    assert!(viewport.pbr_failure(metrics.surface_id).is_none());
    assert_eq!(viewport.reveal_progress_for_test(), Some(0.6875));
    let mut inactive = resized;
    inactive.activity = CustomRenderActivity::Inactive;
    viewport.prepare_custom_render(&inactive);
    hal372_update(&mut viewport, &mut timeline, 0.14);
    assert_eq!(viewport.reveal_progress_for_test(), Some(1.0));
    viewport.prepare_custom_render(&resized);
    assert!(!viewport.needs_update());
    // A new immutable source is a new occurrence, regardless of equal geometry.
    let old = &source.0;
    let successor = crate::three_d::PbrScene3D(Arc::new(MaterialSceneSource3D {
        snapshot: old.snapshot.clone(),
        model: old.model.clone(),
        hdr: crate::three_d::hdr::HdrSource3D {
            identity: old.hdr.identity,
            revision: old.hdr.revision + 1,
            exposure_ev: 0.0,
            maximum_rgb: old.hdr.maximum_rgb,
        },
        samples: old.samples,
        direct: None,
        indirect: None,
        observe: false,
    }));
    viewport
        .request_pbr_scene(successor.clone(), Viewport3DViewRevision::new(3), view)
        .unwrap();
    assert_eq!(viewport.reveal_progress_for_test(), None);
    let mut stale = request;
    stale.request_revision = 3;
    assert!(viewport.request_pbr_object_reveal(stale).is_err());
    viewport
        .request_pbr_object_reveal(PbrObjectRevealRequest3D {
            source: successor.clone(),
            request_revision: 3,
            duration: Duration::from_millis(160),
            enabled: true,
            extent: Some(hal372_extent(&context, &successor)),
        })
        .unwrap();
    assert_eq!(viewport.reveal_progress_for_test(), Some(0.0));
    viewport.on_unmount();
    assert!(!viewport.needs_update());
}

#[test]
fn hal372_original_complete_caster_shadow_survives_visual_discard_n1_n4() {
    use crate::three_d::PbrObjectRevealRequest3D;
    let renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let gpu = renderer.gpu_resources();
    for samples in [1, 4] {
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let q = glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let rotation = Orientation3::try_from_xyzw(q.x, q.y, q.z, q.w).unwrap();
        let (source, view) = r025_occluder_source(&context, samples, 0, 1, rotation, 1);
        let source = crate::three_d::PbrScene3D(source);
        let metrics = active_metrics(3724, 32, 32, 1.0);
        let mut baseline = Viewport3D::new_pbr(
            context.clone(),
            source.clone(),
            Viewport3DViewRevision::new(1),
            view,
        )
        .unwrap();
        baseline.prepare_custom_render(&metrics);
        let shadowed =
            read_r027_fp16_at(baseline.hdr_front_for_test(metrics.surface_id), &gpu, 8, 16);
        let (uncast, _) = r025_occluder_source(&context, samples, 0, 0, rotation, 1);
        let mut uncast = r024_viewport(context.clone(), uncast, view);
        uncast.prepare_custom_render(&metrics);
        let lit = read_r027_fp16_at(uncast.hdr_front_for_test(metrics.surface_id), &gpu, 8, 16);
        assert!(
            lit[0] > shadowed[0],
            "fixture must have a real complete-source shadow: {lit:?}/{shadowed:?}"
        );
        let mut viewport = Viewport3D::new_pbr(
            context.clone(),
            source.clone(),
            Viewport3DViewRevision::new(1),
            view,
        )
        .unwrap();
        viewport
            .request_pbr_object_reveal(PbrObjectRevealRequest3D {
                source: source.clone(),
                request_revision: 1,
                duration: std::time::Duration::from_millis(160),
                enabled: true,
                extent: Some(hal372_extent(&context, &source)),
            })
            .unwrap();
        let mut timeline = Timeline::new();
        hal372_update(&mut viewport, &mut timeline, 0.0);
        viewport.prepare_custom_render(&metrics);
        hal372_update(&mut viewport, &mut timeline, 0.0);
        let before = context.resource_usage().unwrap();
        viewport.set_pbr_timing_for_test(true);
        hal372_update(&mut viewport, &mut timeline, 0.08);
        viewport.prepare_custom_render(&metrics);
        assert!(viewport.pbr_failure(metrics.surface_id).is_none());
        let timing = viewport.pbr_timing_for_test().unwrap().raster;
        assert_eq!(timing.branch, "Dynamic");
        assert_eq!(timing.vertices, 0, "progress cannot rescan source vertices");
        assert_eq!(
            timing.shadow_faces, 0,
            "original complete shadow maps remain reusable"
        );
        let after = context.resource_usage().unwrap();
        assert_eq!(
            after.resident_geometry_bytes,
            before.resident_geometry_bytes
        );
        assert_eq!(after.resident_texture_bytes, before.resident_texture_bytes);
        assert_eq!(
            after.admitted_shader_modules,
            before.admitted_shader_modules
        );
        assert_eq!(
            read_r027_fp16_at(viewport.hdr_front_for_test(metrics.surface_id), &gpu, 8, 16)
                .map(f32::to_bits),
            shadowed.map(f32::to_bits)
        );
        // Rotation makes source-world Y equal local X: the WHOLE off-camera
        // caster at local X=.3..7 is hidden, but its shadow on X<0 survives.
        assert_eq!(
            read_r027_fp16_at(
                viewport.hdr_front_for_test(metrics.surface_id),
                &gpu,
                24,
                16
            ),
            [0.0; 4]
        );
    }
}

#[test]
fn hal372_r028_mask_normal_derivatives_and_coverage_n1_n4() {
    use super::three_d_context::r028_fixture as producer;
    use crate::three_d::mip_sampling::*;
    use crate::three_d::{
        PbrObjectRevealRequest3D, SamplerAddressMode::ClampToEdge, SamplerFilterMode::Linear,
    };
    let renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let gpu = renderer.gpu_resources();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    let raw = (0..64 * 64)
        .flat_map(|i| {
            if i % 64 < 31 {
                [0, 255, 0, 0]
            } else {
                [255, 0, 0, 255]
            }
        })
        .collect();
    let chain = producer::produce(MipRole3D::MaskBase, 64, 64, raw, 372300, 1, true);
    let base = r028_role(
        &context,
        chain,
        372301,
        MipMin3D::LinearMipLinear,
        Linear,
        ClampToEdge,
        ClampToEdge,
    );
    let normal = r028_role(
        &context,
        producer::produce(
            MipRole3D::Normal,
            4,
            4,
            [128, 128, 255, 255].repeat(16),
            372302,
            1,
            true,
        ),
        372303,
        MipMin3D::LinearMipLinear,
        Linear,
        ClampToEdge,
        ClampToEdge,
    );
    for samples in [1, 4] {
        let mut material = PbrMaterialSource3D::defaults(372304, 1);
        material.sampling = SamplingFamily3D::V2;
        material.alpha_mode = PbrAlphaMode3D::Mask;
        material.roles[0] = Some(base.0.clone());
        material.roles[1] = Some(normal.0.clone());
        material.emissive_rgb = [0.25, 0.5, 0.75];
        let mut vertices = r028_quad([1.0; 2], [0.0; 2]);
        for vertex in &mut vertices {
            vertex.tangent = Some((PbrUnitDirection3D::try_new([1.0, 0.0, 0.0]).unwrap(), -1.0));
        }
        let source = crate::three_d::PbrScene3D(r024_source(
            &context,
            vertices,
            material,
            samples,
            false,
            r024_identity(),
            1,
        ));
        let metrics = active_metrics(3725, 32, 32, 1.0);
        let mut baseline = Viewport3D::new_pbr(
            context.clone(),
            source.clone(),
            Viewport3DViewRevision::new(1),
            r024_view(2.0),
        )
        .unwrap();
        baseline.prepare_custom_render(&metrics);
        assert!(baseline.pbr_failure(metrics.surface_id).is_none());
        let mut viewport = Viewport3D::new_pbr(
            context.clone(),
            source.clone(),
            Viewport3DViewRevision::new(1),
            r024_view(2.0),
        )
        .unwrap();
        viewport
            .request_pbr_object_reveal(PbrObjectRevealRequest3D {
                source: source.clone(),
                request_revision: 1,
                duration: std::time::Duration::from_millis(160),
                enabled: true,
                extent: Some(hal372_extent(&context, &source)),
            })
            .unwrap();
        let mut timeline = Timeline::new();
        hal372_update(&mut viewport, &mut timeline, 0.0);
        viewport.prepare_custom_render(&metrics);
        hal372_update(&mut viewport, &mut timeline, 0.0);
        hal372_update(&mut viewport, &mut timeline, 0.08);
        viewport.prepare_custom_render(&metrics);
        assert!(viewport.pbr_failure(metrics.surface_id).is_none());
        // Actual production pbr_fragment, not the independent test observer.
        // The V2 implicit-derivative Mask edge crosses invocation/helper quads.
        for y in [8, 15, 16, 24] {
            for x in [4, 14, 15, 24] {
                let partial =
                    read_r027_fp16_at(viewport.hdr_front_for_test(metrics.surface_id), &gpu, x, y);
                if y < 16 {
                    assert_eq!(partial, [0.0; 4]);
                } else {
                    assert_eq!(
                        partial.map(f32::to_bits),
                        read_r027_fp16_at(
                            baseline.hdr_front_for_test(metrics.surface_id),
                            &gpu,
                            x,
                            y
                        )
                        .map(f32::to_bits),
                        "V2 source sampling/normal/derivatives changed at ({x},{y})"
                    );
                }
            }
        }
        assert_eq!(
            read_r027_fp16_at(viewport.hdr_front_for_test(metrics.surface_id), &gpu, 4, 24),
            [0.0; 4]
        );
        assert_eq!(
            read_r027_fp16_at(viewport.hdr_front_for_test(metrics.surface_id), &gpu, 24, 8),
            [0.0; 4]
        );
        assert_eq!(
            read_r027_fp16_at(
                viewport.hdr_front_for_test(metrics.surface_id),
                &gpu,
                24,
                24
            )
            .map(f32::to_bits),
            read_r027_fp16_at(
                baseline.hdr_front_for_test(metrics.surface_id),
                &gpu,
                24,
                24
            )
            .map(f32::to_bits)
        );
    }
}

#[test]
fn hal372_capacity_last_good_disable_and_terminal_device() {
    use crate::three_d::PbrObjectRevealRequest3D;
    let mut policy = PolicyLimits3D::conservative();
    policy.max_shader_modules = 2; // Existing Tone + Object112 fill the real module quota.
    let (renderer, context, _) = setup(policy).unwrap();
    let gpu = renderer.gpu_resources();
    let source = hal372_quad_source(&context, 4, false);
    let extent = hal372_extent(&context, &source);
    let metrics = active_metrics(3726, 32, 32, 1.0);
    let mut viewport = Viewport3D::new_pbr(
        context.clone(),
        source.clone(),
        Viewport3DViewRevision::new(1),
        r025_view(),
    )
    .unwrap();
    viewport.prepare_custom_render(&metrics);
    let texture = viewport.target_texture_id_for_test(metrics.surface_id);
    let usage = context.resource_usage().unwrap();
    viewport
        .request_pbr_object_reveal(PbrObjectRevealRequest3D {
            source: source.clone(),
            request_revision: 1,
            duration: std::time::Duration::from_millis(160),
            enabled: true,
            extent: Some(extent),
        })
        .unwrap();
    let mut timeline = Timeline::new();
    hal372_update(&mut viewport, &mut timeline, 0.0);
    viewport.prepare_custom_render(&metrics);
    assert!(matches!(
        viewport.pbr_failure(metrics.surface_id),
        Some(crate::three_d::PbrSourceError3D::Context(
            Context3DError::PolicyBudgetExceeded {
                budget: PolicyBudget3D::ShaderModules,
                ..
            }
        ))
    ));
    assert_eq!(
        viewport.status_for(metrics.surface_id).unwrap().state(),
        Viewport3DLifecycleState::FailedWithLastGood
    );
    assert_eq!(
        viewport.target_texture_id_for_test(metrics.surface_id),
        texture
    );
    assert_eq!(
        context.resource_usage().unwrap().admitted_shader_modules,
        usage.admitted_shader_modules
    );
    assert!(
        !viewport.needs_update(),
        "refused cold occurrence must not poll for capacity"
    );
    viewport
        .request_pbr_object_reveal(PbrObjectRevealRequest3D {
            source: source.clone(),
            request_revision: 2,
            duration: std::time::Duration::ZERO,
            enabled: false,
            extent: None,
        })
        .unwrap();
    hal372_update(&mut viewport, &mut timeline, 0.01);
    viewport.prepare_custom_render(&metrics);
    assert!(viewport.pbr_failure(metrics.surface_id).is_none());
    assert_eq!(
        viewport.status_for(metrics.surface_id).unwrap().state(),
        Viewport3DLifecycleState::Committed
    );
    assert_eq!(
        viewport.target_texture_id_for_test(metrics.surface_id),
        texture
    );
    let (job, pending) = context
        .begin_pbr_object_reveal_extent(&source, 1 << 20)
        .unwrap();
    let result = job.verify(Arc::new(AtomicBool::new(false))).unwrap();
    gpu.device.destroy();
    let _ = gpu.device.poll(wgpu::PollType::Wait);
    assert!(
        context
            .finish_pbr_object_reveal_extent(pending, result, &source)
            .is_err()
    );
    hal372_update(&mut viewport, &mut timeline, 0.02);
    viewport.prepare_custom_render(&metrics);
    assert_eq!(
        viewport.status_for(metrics.surface_id).unwrap().state(),
        Viewport3DLifecycleState::TerminalDeviceFailure
    );
    assert!(
        viewport
            .target_texture_id_for_test(metrics.surface_id)
            .is_none()
    );
    assert!(!viewport.needs_update());
}

#[test]
fn hal372_actual_all_eight_profiles_survivor_and_p1_parity_n1_n4() {
    use crate::three_d::PbrObjectRevealRequest3D;
    let renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let gpu = renderer.gpu_resources();
    for samples in [1, 4] {
        for bits in 0..8 {
            let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
            let source = crate::three_d::PbrScene3D(r026_fixture::scene(&context, samples, bits));
            let metrics = active_metrics(3727, 32, 32, 1.0);
            let mut baseline = Viewport3D::new_pbr(
                context.clone(),
                source.clone(),
                Viewport3DViewRevision::new(1),
                r025_view(),
            )
            .unwrap();
            baseline.prepare_custom_render(&metrics);
            assert!(baseline.pbr_failure(metrics.surface_id).is_none());
            let original = read_r027_fp16_at(
                baseline.hdr_front_for_test(metrics.surface_id),
                &gpu,
                16,
                16,
            );
            assert_eq!(original[3], 1.0);
            let mut viewport = Viewport3D::new_pbr(
                context.clone(),
                source.clone(),
                Viewport3DViewRevision::new(1),
                r025_view(),
            )
            .unwrap();
            viewport
                .request_pbr_object_reveal(PbrObjectRevealRequest3D {
                    source: source.clone(),
                    request_revision: 1,
                    duration: std::time::Duration::from_millis(160),
                    enabled: true,
                    extent: Some(hal372_extent(&context, &source)),
                })
                .unwrap();
            let mut timeline = Timeline::new();
            hal372_update(&mut viewport, &mut timeline, 0.0);
            viewport.prepare_custom_render(&metrics);
            assert!(
                viewport.pbr_failure(metrics.surface_id).is_none(),
                "profile{bits} N{samples}: {:?}",
                viewport.pbr_failure(metrics.surface_id)
            );
            assert_eq!(
                read_r027_fp16_at(
                    viewport.hdr_front_for_test(metrics.surface_id),
                    &gpu,
                    16,
                    16
                ),
                [0.0; 4]
            );
            hal372_update(&mut viewport, &mut timeline, 0.0);
            for time in [0.08, 0.16] {
                hal372_update(&mut viewport, &mut timeline, time);
                viewport.prepare_custom_render(&metrics);
                assert!(viewport.pbr_failure(metrics.surface_id).is_none());
                assert_eq!(
                    read_r027_fp16_at(
                        viewport.hdr_front_for_test(metrics.surface_id),
                        &gpu,
                        16,
                        16
                    )
                    .map(f32::to_bits),
                    original.map(f32::to_bits),
                    "original R024/D/E/G radiance changed: profile{bits} N{samples}, time{time}"
                );
            }
            assert!(!viewport.needs_update());
        }
    }
}

fn r028_quad(uv_extent: [f32; 2], offset: [f32; 2]) -> Vec<PbrVertexSource3D> {
    [
        [-1.0, -1.0],
        [1.0, -1.0],
        [1.0, 1.0],
        [-1.0, -1.0],
        [1.0, 1.0],
        [-1.0, 1.0],
    ]
    .into_iter()
    .map(|[x, y]| PbrVertexSource3D {
        position: point(x, y, 0.0),
        normal: PbrUnitDirection3D::try_new([0.0, 0.0, 1.0]).unwrap(),
        uv0: Some(
            crate::three_d::TextureCoordinate2::try_new(
                offset[0] + (x + 1.0) * 0.5 * uv_extent[0],
                offset[1] + (1.0 - y) * 0.5 * uv_extent[1],
            )
            .unwrap(),
        ),
        color: None,
        tangent: Some((PbrUnitDirection3D::try_new([1.0, 0.0, 0.0]).unwrap(), -1.0)),
    })
    .collect()
}

fn r028_role(
    context: &Context3D,
    chain: crate::three_d::mip_sampling::MipChainSource3D,
    id: u64,
    min: crate::three_d::mip_sampling::MipMin3D,
    mag: crate::three_d::SamplerFilterMode,
    u: crate::three_d::SamplerAddressMode,
    v: crate::three_d::SamplerAddressMode,
) -> (
    PbrRoleBinding3D,
    crate::three_d::mip_sampling::MipChainLease3D,
    crate::three_d::mip_sampling::MipSamplerLease3D,
) {
    let sampler = super::three_d_context::r028_fixture::sampler(&chain, id, min, mag, u, v);
    let th = context.register_mip_chain(chain, None).unwrap();
    let sh = context.register_mip_sampler(sampler, None).unwrap();
    let t = context.lease_mip_chain(&th).unwrap();
    let s = context.lease_mip_sampler(&sh).unwrap();
    (
        PbrRoleBinding3D::V2 {
            texture: th,
            sampler: sh,
        },
        t,
        s,
    )
}

fn r028_observations(
    viewport: &Viewport3D,
    surface: SurfaceId,
    gpu: &crate::renderer::wgpu_renderer::GpuResources,
) -> Vec<[[f32; 4]; 11]> {
    let o = viewport
        .material_observation_for_test(surface)
        .expect("actual V2 fragment source-stage values");
    let texture = viewport.hdr_front_for_test(surface);
    let size = u64::from(texture.width()) * u64::from(texture.height()) * 176;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("R028 predeclared source-stage ROI readback"),
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(&o.values, 0, &buffer, 0, size);
    gpu.queue.submit([encoder.finish()]);
    let (send, receive) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |v| send.send(v).unwrap());
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    receive.recv().unwrap().unwrap();
    let data = buffer.slice(..).get_mapped_range();
    let result = data
        .chunks_exact(176)
        .map(bytemuck::pod_read_unaligned)
        .collect();
    drop(data);
    buffer.unmap();
    result
}

#[test]
fn r028_certified_negative_blue_metal_n1_n4() {
    use super::three_d_context::{r028_fixture as producer, r028_normal_fixture as normal};
    use crate::three_d::direct_shadow::{DirectSource3D, Directional3D};
    use crate::three_d::mip_sampling::*;
    use crate::three_d::{SamplerAddressMode as Address, SamplerFilterMode::Linear};
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("R028 certified normal requires actual Metal Device");
    let adapter = renderer.headless_adapter_for_test().clone();
    assert_eq!(adapter.backend, wgpu::Backend::Metal);
    assert_eq!(adapter.name, "Apple M4 Max");
    let gpu = renderer.gpu_resources();
    std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R028 certified normal actual {adapter:?}; wgpu25.0.2/Naga25.0.1; same sample_surface/frame/direct/HDR programs\n")).unwrap();
    let captured = |s: &MaterialSceneSource3D| MaterialSceneSource3D {
        snapshot: s.snapshot.clone(),
        model: s.model.clone(),
        hdr: crate::three_d::hdr::HdrSource3D {
            identity: s.hdr.identity,
            revision: s.hdr.revision,
            exposure_ev: s.hdr.exposure_ev,
            maximum_rgb: s.hdr.maximum_rgb,
        },
        samples: s.samples,
        direct: s.direct.clone(),
        indirect: None,
        observe: s.observe,
    };
    // Frozen32x32 target, center pixel(16,16), complete source/sampler for each
    // fixture, and fixed integer/fractional/MAG cases. A has genuinely negative
    // BLUE. The nonconstant fixture's raw A,-A hull contains0; only its REAL
    // shared-UV domain and its complete finite refinement prove nonzero.
    let cases = [
        (-2.0f32, [0.25, 0.25]),
        (0.0, [0.25, 0.25]),
        (0.5, [0.25, 0.25]),
        (1.0, [0.375, 0.375]),
    ];
    let unit = 2.0f64.powi(-24);
    let gamma = |n: f64| n * unit / (1.0 - n * unit);
    for n in [1, 4] {
        for correlated in [false, true] {
            let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
            let chain = if correlated {
                normal::correlated(89401)
            } else {
                normal::constant(89400, 2, 2)
            };
            assert!(
                chain.validate().is_err(),
                "old uncaptured negative-BLUE route remains closed"
            );
            let policy = producer::sampler(
                &chain,
                89402,
                MipMin3D::LinearMipLinear,
                Linear,
                if correlated {
                    Address::ClampToEdge
                } else {
                    Address::Repeat
                },
                if correlated {
                    Address::ClampToEdge
                } else {
                    Address::MirrorRepeat
                },
            );
            let sh = context.register_mip_sampler(policy, None).unwrap();
            let certificate = if correlated {
                normal::correlated_certificate(&chain, &sh, policy)
            } else {
                normal::certificate(&chain, &sh, policy, 1.0, [1.0, 0.0, 0.0])
            };
            let ch = context
                .register_certified_normal_chain(
                    chain.clone(),
                    &sh,
                    1.0,
                    Arc::new(certificate),
                    None,
                )
                .unwrap();
            let held_chain = context.lease_mip_chain(&ch).unwrap();
            let held_sampler = context.lease_mip_sampler(&sh).unwrap();
            let proof = held_chain.normal_domain_summary().unwrap();
            assert_eq!(proof.cells, 25);
            assert!(proof.minimum_projection > 1.0 / 510.0);
            let rect = RectF::new(0.0, 0.0, 34.0, 34.0);
            let mut compositor = Compositor::new(rect);
            let surface = compositor.create_surface(0, rect, SceneKey::BASE);
            renderer
                .register_headless_render_target(surface, (34, 34), 1.0)
                .unwrap();
            let metrics = active_metrics_for_surface(surface, 32, 32, 1.0);
            let view = r025_view();
            let mut viewport: Option<Viewport3D> = None;
            let mut last_production = None;
            let mut last_pixel = [0.0; 4];
            let mut maximum_sample_error = 0.0f64;
            for (index, (lambda, uv)) in cases.into_iter().enumerate() {
                let span = 16.0 * 2.0f32.powf(lambda);
                let offset = [uv[0] + span * (16.5 / 32.0), uv[1] - span * (16.5 / 32.0)];
                let mut vertices = r028_quad([-span, span], offset);
                for vertex in &mut vertices {
                    // Old valid A frame: N.face=.8, T.Tuv=.8, N.T=0; negative
                    // UV-u makes its authored Tuv=-X and handedness+1 explicit.
                    vertex.normal = PbrUnitDirection3D::try_new([0.6, 0.0, 0.8]).unwrap();
                    vertex.tangent =
                        Some((PbrUnitDirection3D::try_new([-0.8, 0.0, 0.6]).unwrap(), 1.0));
                }
                let mut material = PbrMaterialSource3D::defaults(89403, index as u64 + 1);
                material.sampling = SamplingFamily3D::V2;
                material.base_rgba = [0.5, 0.5, 0.5, 1.0];
                material.metallic = 0.0;
                material.roughness = 1.0;
                material.normal_scale = 1.0;
                material.roles[1] = Some(PbrRoleBinding3D::V2 {
                    texture: ch.clone(),
                    sampler: sh.clone(),
                });
                let revision = 10 * index as u64 + 1;
                let source = r024_source(
                    &context,
                    vertices,
                    material,
                    n,
                    true,
                    r024_identity(),
                    revision,
                );
                if let Some(v) = &mut viewport {
                    v.set_material_source(source.clone(), Viewport3DViewRevision::new(1), view)
                        .unwrap();
                } else {
                    viewport = Some(r024_viewport(context.clone(), source.clone(), view));
                }
                let v = viewport.as_mut().unwrap();
                r024_prepare(v, &metrics);
                let rows = r028_observations(v, surface, &gpu);
                let o = rows[16 * 32 + 16];
                assert!(o.iter().flatten().all(|x| x.is_finite()));
                assert_eq!(o[10][3], 1.0);
                let max_uv = f64::from(span.abs() + offset[0].abs().max(offset[1].abs()));
                let uv_error = gamma(7.0) * max_uv.max(1.0) * 8.0;
                for k in 0..2 {
                    assert!((f64::from(o[10][k]) - f64::from(uv[k])).abs() <= uv_error);
                }
                let actual_dx = glam::DVec2::new(f64::from(o[9][0]), f64::from(o[9][1]));
                let actual_dy = glam::DVec2::new(f64::from(o[9][2]), f64::from(o[9][3]));
                assert!(
                    (actual_dx - glam::DVec2::new(-f64::from(span) / 32.0, 0.0)).length()
                        <= 2.0 * uv_error
                );
                assert!(
                    (actual_dy - glam::DVec2::new(0.0, f64::from(span) / 32.0)).length()
                        <= 2.0 * uv_error
                );
                let footprint = 2.0 * actual_dx.length().max(actual_dy.length());
                let observed_lod = footprint.log2();
                let actual_uv = [o[10][0], o[10][1]];
                let samples = sample_probe_for_test(
                    &context,
                    &held_chain,
                    &held_sampler,
                    &[[[actual_uv[0], actual_uv[1], 0.0, 1.0], o[9]]],
                )
                .unwrap();
                let ideal = super::three_d_raster::r028_reference_sample(
                    &chain,
                    policy,
                    actual_uv,
                    observed_lod as f32,
                );
                let expected_q = glam::DVec3::new(
                    2.0 * ideal[0] - 1.0,
                    2.0 * ideal[1] - 1.0,
                    2.0 * ideal[2] - 1.0,
                );
                let measured_q = glam::DVec3::new(
                    2.0 * f64::from(samples[0][0]) - 1.0,
                    2.0 * f64::from(samples[0][1]) - 1.0,
                    2.0 * f64::from(samples[0][2]) - 1.0,
                );
                // Observed source-stage error is NOT a producer certificate. The
                // independent full-domain certificate above already exists. This
                // pointwise Device observation plus IEEE operation bounds qualifies
                // the frozen test cases; it does not claim a universal Metal filter
                // precision limit or newly admitted public source range.
                let sampling_error = (measured_q - expected_q).length();
                maximum_sample_error = maximum_sample_error.max(sampling_error);
                let decode_error = gamma(3.0) * 3.0f64.sqrt() * 3.0;
                let epsilon = sampling_error + decode_error;
                assert!(
                    epsilon < proof.minimum_projection
                        && measured_q.length() > proof.minimum_projection - epsilon
                );
                let direction_error =
                    2.0 * epsilon / (proof.minimum_projection - epsilon) + gamma(64.0) * 16.0;
                let ns = glam::DVec3::new(0.6, 0.0, 0.8);
                let tangent = glam::DVec3::new(-0.8, 0.0, 0.6);
                let bitangent = ns.cross(tangent);
                let expected =
                    (tangent * expected_q.x + bitangent * expected_q.y + ns * expected_q.z)
                        .normalize();
                let observed =
                    glam::DVec3::new(f64::from(o[2][0]), f64::from(o[2][1]), f64::from(o[2][2]));
                assert!(
                    (observed - expected).length() <= direction_error,
                    "actual material normal{observed:?}, ideal{expected:?}, derived observed-case bound{direction_error}"
                );
                assert!(
                    (f64::from(o[10][2]) - measured_q.z).abs() <= decode_error,
                    "same production signed-Z source stage"
                );
                if index < 2 {
                    assert!(
                        o[10][2] < 0.0,
                        "the original BLUE127 was neither clamped nor dropped"
                    );
                }
                let mut direct = captured(&source);
                direct.hdr.revision += 1;
                direct.hdr.maximum_rgb = [4.0; 3];
                // r=1 has source-independent f*cos<=2, one explicit E=1 and no
                // emission/E/G. Bound4 covers ALL surviving source samples.
                direct.direct = Some(Arc::new(DirectSource3D {
                    identity: 89404,
                    revision,
                    meters_per_scene_unit: 1.0,
                    directional: Some(Directional3D {
                        surface_to_source: [0.0, 0.0, 1.0],
                        irradiance: [1.0; 3],
                        shadow_far_m: 8.0,
                    }),
                    points: Arc::from([]),
                    spots: Arc::from([]),
                    snapshot: direct.snapshot.clone(),
                    model: direct.model.clone(),
                }));
                let direct = Arc::new(direct);
                v.set_material_source(direct.clone(), Viewport3DViewRevision::new(1), view)
                    .unwrap();
                r024_prepare(v, &metrics);
                let d = r025_observation_at(v, surface, &gpu, 16, 16);
                let actual =
                    glam::DVec3::new(f64::from(d[1][0]), f64::from(d[1][1]), f64::from(d[1][2]));
                assert!((actual - expected).length() <= direction_error);
                assert_eq!(d[0], [0.0, 0.0, 1.0, 1.0]);
                assert_eq!(d[6][3], 1.0);
                assert!(
                    d[6][..3]
                        .iter()
                        .all(|c| c.is_finite() && *c > 0.0 && *c < 4.0),
                    "normal-dependent direct material must be lit"
                );
                let mut production = captured(&direct);
                production.observe = false;
                production.hdr.revision += 1;
                let production = Arc::new(production);
                v.set_material_source(production.clone(), Viewport3DViewRevision::new(1), view)
                    .unwrap();
                r024_prepare(v, &metrics);
                assert!(v.material_observation_for_test(surface).is_none());
                let pixel = read_r027_fp16(v.hdr_front_for_test(surface), &gpu);
                // A full binary16 spacing encloses either nearest or directed store
                // rounding at each HDR/final store; f32 tone adds its gamma bound.
                let spacing = |x: f64| {
                    if x == 0.0 {
                        2.0f64.powi(-24)
                    } else {
                        2.0f64
                            .powi(x.abs().log2().floor() as i32 - 10)
                            .max(2.0f64.powi(-24))
                    }
                };
                for k in 0..3 {
                    let rgb = f64::from(d[6][k]);
                    let tone = rgb / (1.0 + rgb);
                    let bound = spacing(rgb) + spacing(tone) + gamma(3.0);
                    assert!(
                        (f64::from(pixel[k]) - tone).abs() <= bound,
                        "FP16 source-derived bound{bound}: {pixel:?} from{:?}",
                        d[6]
                    );
                }
                assert_eq!(pixel[3], 1.0);
                let usage = context.resource_usage().unwrap();
                let swaps = v.hdr_swaps_for_test(surface);
                r024_prepare(v, &metrics);
                assert_eq!(usage, context.resource_usage().unwrap());
                assert_eq!(swaps, v.hdr_swaps_for_test(surface));
                std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R028 certified N{n} correlated{correlated} UV{actual_uv:?} nominalLOD{lambda} observedLOD{observed_lod} footprint{footprint}: sampler={policy:?}, scaleBits={:08x}, proof={proof:?}, idealQ={expected_q:?}, actualSampleQ={measured_q:?}, measuredSampleError={sampling_error}, decodedErrorBound={decode_error}, derivedNormalBound={direction_error}, mappedN={actual:?}, direct={:?}, FP16={pixel:?}\n",1.0f32.to_bits(),d[6])).unwrap();
                last_pixel = pixel;
                last_production = Some(production);
            }
            let mut viewport = viewport.unwrap();
            let production = last_production.unwrap();
            let front = viewport.target_texture_id_for_test(surface).unwrap();
            // Candidate source admission rejects mismatched normal scale BEFORE a
            // material/default publication; the current front remains wholly old.
            let before = context.resource_usage().unwrap();
            let mut bad_material = PbrMaterialSource3D::defaults(89499, 1);
            bad_material.sampling = SamplingFamily3D::V2;
            bad_material.normal_scale = 0.0;
            bad_material.roles[1] = Some(PbrRoleBinding3D::V2 {
                texture: ch.clone(),
                sampler: sh.clone(),
            });
            assert!(context.register_pbr_material(bad_material, None).is_err());
            assert_eq!(context.resource_usage().unwrap(), before);
            assert_eq!(viewport.target_texture_id_for_test(surface), Some(front));
            let mut failed = captured(&production);
            failed.hdr.revision += 1;
            let bad_view = ViewDescriptor3::new(
                RigidPose3::new(
                    WorldPoint3::try_new(1.0e300, 0.0, 2.0).unwrap(),
                    Orientation3::identity(),
                ),
                crate::three_d::OrthographicProjection::try_new(2.0, 0.1, 10.0)
                    .unwrap()
                    .into(),
            );
            viewport
                .set_material_source(Arc::new(failed), Viewport3DViewRevision::new(2), bad_view)
                .unwrap();
            viewport.prepare_custom_render(&metrics);
            let status = viewport.status_for(surface).unwrap();
            assert_eq!(status.state(), Viewport3DLifecycleState::FailedWithLastGood);
            assert!(Arc::ptr_eq(
                status.committed_material().unwrap().source(),
                &production
            ));
            assert_eq!(viewport.target_texture_id_for_test(surface), Some(front));
            let resized = active_metrics_for_surface(surface, 34, 34, 1.0);
            let withdrawal = viewport.prepare_custom_render(&resized);
            assert!(
                withdrawal.front_publication_changed && withdrawal.presentation_binding().is_none()
            );
            assert!(viewport.target_texture_id_for_test(surface).is_none());
            assert_eq!(
                viewport.status_for(surface).unwrap().state(),
                Viewport3DLifecycleState::ReadyWithoutCommit
            );
            let mut restored = captured(&production);
            restored.hdr.revision += 3;
            viewport
                .set_material_source(Arc::new(restored), Viewport3DViewRevision::new(3), view)
                .unwrap();
            r024_prepare(&mut viewport, &metrics);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
                None,
                0,
            );
            let child = tree.add_child(root, Box::new(viewport), None, 0);
            tree.replace_widget_only(
                root,
                Box::new(
                    Panel::new(child)
                        .with_padding(0.0)
                        .with_background(crate::core::paint::Color::WHITE),
                ),
            );
            let frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
                &mut tree,
                root,
                Constraints::tight(Size::new(34.0, 34.0)),
                &Theme::default(),
                &mut FontManagerTextEngine::new(),
                &IconRegistry::new(&[]),
                CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(34, 34), 1.0).unwrap(),
            );
            let viewport = tree_viewport(&tree, child);
            assert_eq!(viewport.hdr_front_for_test(surface).width(), 32);
            let admission = viewport.custom_render_admission().unwrap();
            let mut bindings = CustomRenderPresentationBindings::default();
            bindings
                .publish_for_target(
                    surface,
                    admission.presentation_id(),
                    admission.presentation_binding(
                        viewport.target_texture_id_for_test(surface).unwrap(),
                    ),
                )
                .unwrap();
            let mut scene = SceneGraph::new();
            scene.root = frame.scene_root;
            let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
                &std::collections::HashMap::from([(surface, scene)]),
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut bindings.begin_materialization_for_test(0),
                |_| 1.0,
                0,
            ).expect("scene must satisfy DrawPlan Build admission");
            renderer.drain_pending_image_registrations();
            let compiled = renderer
                .compile_multi(&plan)
                .unwrap()
                .expect_ready("native Compile must be ready");
            let composed = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
            let decode = |b: u8| {
                let x = f64::from(b) / 255.0;
                if x <= 0.04045 {
                    x / 12.92
                } else {
                    ((x + 0.055) / 1.055).powf(2.4)
                }
            };
            for k in 0..3 {
                let low = decode(composed[k].saturating_sub(1));
                let high = decode(composed[k].saturating_add(1));
                assert!(
                    (low..=high).contains(&f64::from(last_pixel[k])),
                    "ordinary Image byte rounding interval [{low},{high}] from{composed:?}, FP16{last_pixel:?}"
                );
            }
            assert_eq!(composed[3], 255);
            std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R028 certified N{n} correlated{correlated}: same production FP16={last_pixel:?} -> ordinary WHITE Image={composed:?}; max observed source error={maximum_sample_error}; warm stable, exact compatible original front retained, incompatible resize withdrawn\n")).unwrap();
            drop(tree);
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), (0, 0));
        }
    }
}

fn consumer_pbr_geometry(context: &Context3D) -> crate::three_d::PbrGeometry3D {
    use crate::three_d as api;
    let id = api::PbrOriginalIdentity3D {
        source: 97000,
        revision: 1,
        node: 0,
        mesh: 0,
        primitive: 0,
    };
    let positions = [
        [-1.0, -1.0, 0.0],
        [1.0, -1.0, 0.0],
        [-1.0, 1.0, 0.0],
        [1.0, -1.0, 0.0],
        [1.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0],
    ];
    let uv = [
        [0.0, 0.0],
        [1.0, 0.0],
        [0.0, 1.0],
        [1.0, 0.0],
        [1.0, 1.0],
        [0.0, 1.0],
    ];
    context
        .admit_pbr_geometry(
            api::PbrGeometryDescriptor3D {
                original: api::PbrOriginalGeometry3D {
                    identity: id,
                    vertices: (0..6)
                        .map(|j| api::PbrOriginalVertex3D {
                            position: positions[j],
                            normal: [0.8, 0.0, 0.6],
                            uv0: Some(uv[j]),
                            color: Some([255; 4]),
                        })
                        .collect(),
                    indices: GeometryIndices::Unindexed,
                    signed_tangents: Arc::from([[-0.6, 0.0, 0.8, 1.0]; 6]),
                    tangent_provenance: api::PbrTangentProvenance3D::Authored,
                },
                render: (0..6)
                    .map(|j| api::PbrVertex3D {
                        position: positions[j],
                        normal: [0.8, 0.0, 0.6],
                        uv0: uv[j],
                        color: [255; 4],
                        tangent: [-0.6, 0.0, 0.8, 1.0],
                    })
                    .collect(),
                render_indices: GeometryIndices::Unindexed,
                render_vertex_sources: Arc::from([0, 1, 2, 3, 4, 5]),
                triangles: (0..2)
                    .map(|triangle| api::PbrTriangleCertificate3D {
                        original: id,
                        triangle,
                        certificate_identity: 97001 + triangle as u64,
                        certificate_revision: 1,
                        frame: api::PbrFrameCertificate3D::AuthoredSmooth {
                            separator: [0.0, -1.0, 0.0],
                            lower: [0.9; 9],
                        },
                    })
                    .collect(),
                mapped: true,
                maximum_certificate_bytes: 65536,
                maximum_verification_items: 1000,
            },
            None,
        )
        .unwrap()
}

fn consumer_pbr_source(
    context: &Context3D,
    geometry: &crate::three_d::PbrGeometry3D,
    n: u32,
    negative: bool,
    revision: u64,
) -> crate::three_d::PbrScene3D {
    use crate::three_d as api;
    let pixel = if negative {
        [255, 128, 127, 255]
    } else {
        [128, 128, 255, 255]
    };
    let original: Arc<[u8]> = pixel.repeat(4).into();
    let mut bytes = original.to_vec();
    bytes.extend(pixel);
    let bytes: Arc<[u8]> = bytes.into();
    let input = Arc::new(api::PbrMipChainDescriptor3D {
        role: api::PbrMipRole3D::Normal,
        format: api::TextureFormat3D::Rgba8Unorm,
        levels: Arc::from([
            api::PbrMipLevel3D {
                width: 2,
                height: 2,
                offset: 0,
                bytes: 16,
            },
            api::PbrMipLevel3D {
                width: 1,
                height: 1,
                offset: 16,
                bytes: 4,
            },
        ]),
        provenance: api::PbrMipProvenance3D {
            image_identity: 97100 + u64::from(negative),
            content_revision: 1,
            producer_identity: 97110,
            producer_revision: 1,
            generator_identity: 97111,
            generator_revision: 1,
            generator: api::PbrMipGenerator3D::RecursiveStoredAreaR028V1,
            origin: api::PbrImageOrigin3D::TopLeft,
            uv_set: 0,
            work: 4,
            error_bound: 0.5,
            original,
            derived: Arc::downgrade(&bytes),
        },
        texels: bytes,
    });
    let policy = api::PbrMipSamplerDescriptor3D {
        identity: 97120,
        revision: 1,
        image_identity: input.provenance.image_identity,
        image_revision: 1,
        u: api::SamplerAddressMode::ClampToEdge,
        v: api::SamplerAddressMode::ClampToEdge,
        mag: api::SamplerFilterMode::Linear,
        min: api::PbrMipMin3D::LinearMipLinear,
        extent: [2, 2],
    };
    let sampler = context.admit_pbr_mip_sampler(policy, None).unwrap();
    let texture = if negative {
        context
            .admit_pbr_certified_normal_chain(
                input.clone(),
                &sampler,
                1.0,
                api::PbrNormalCertificate3D {
                    identity: 97130,
                    revision: 1,
                    source: input,
                    sampler: sampler.clone(),
                    policy,
                    normal_scale_bits: 1.0f32.to_bits(),
                    cells: 25,
                    maximum_work: 1_000_000,
                    maximum_metadata_bytes: 65536,
                    default: api::PbrNormalWitness3D {
                        direction: [1.0, 0.0, 0.0],
                        lower: 0.9,
                    },
                    exceptions: Arc::from([]),
                },
                None,
            )
            .unwrap()
    } else {
        context.admit_pbr_mip_chain(input, None).unwrap()
    };
    let mut material =
        api::PbrMaterialDescriptor3D::new(97200, revision, api::PbrSamplingFamily3D::V2);
    material.base_rgba = [0.5, 0.5, 0.5, 1.0];
    material.metallic = 0.0;
    material.roughness = 1.0;
    material.roles.normal = Some(api::PbrRoleBinding3D::V2 { texture, sampler });
    let material = context.admit_pbr_material(material, None).unwrap();
    let snapshot = context
        .admit_pbr_snapshot(
            StructuralRevision::new(revision),
            vec![api::PbrDrawPacket3D {
                geometry: geometry.clone(),
                material,
                raster: RasterMode::SingleSided,
                stable_ordinal: 0,
            }],
        )
        .unwrap();
    let model = context
        .admit_pbr_model(
            &snapshot,
            ModelRevision::new(revision),
            vec![r024_identity()],
        )
        .unwrap();
    let direct = api::PbrDirectSource3D::capture(
        api::PbrDirectDescriptor3D {
            identity: 97300,
            revision,
            meters_per_scene_unit: 1.0,
            directional: Some(api::PbrDirectionalLight3D {
                surface_to_source: [0.0, 0.0, 1.0],
                irradiance: [1.0; 3],
                shadow_far_m: 8.0,
            }),
            points: Arc::from([]),
            spots: Arc::from([]),
        },
        &snapshot,
        &model,
    )
    .unwrap();
    // r=1 bounds f*cos<=2 for every source shading normal; E=1, emission=G=0.
    context
        .admit_pbr_scene(api::PbrSceneDescriptor3D {
            snapshot,
            model,
            hdr: api::PbrHdrSource3D {
                identity: 97400,
                revision,
                exposure_ev: 0.0,
                maximum_rgb: [4.0; 3],
            },
            samples: SampleCount3D::try_new(n).unwrap(),
            direct: Some(direct),
            indirect: None,
        })
        .unwrap()
}

#[test]
fn pbr_warm_v2_object_intervals_exact_indexed_and_refusal() {
    use crate::three_d::mip_sampling::{
        ObjectRelativePacket3D, UvDomainContext3D, UvDomainTiming3D, capture_uv_object_intervals,
        original_helper_constant_bits_for_test, projection_dot_bits_for_test, qualify_uv_domain,
        qualify_uv_domain_with_objects, qualify_uv_helper_constants_control_for_test,
        qualify_uv_projection_control_for_test,
    };
    let coefficients = [
        0.0,
        -0.0,
        f32::from_bits(1),
        -f32::from_bits(1),
        f32::from_bits(0x007f_ffff),
        -f32::from_bits(0x007f_ffff),
        f32::MIN_POSITIVE,
        -f32::MIN_POSITIVE,
        1.0,
        -1.0,
        3.5,
        f32::MAX,
        -f32::MAX,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::from_bits(0x7fc1_2345),
        f32::from_bits(0xffc5_4321),
    ];
    let inputs = [
        [[0.0, 0.0], [-0.0, -0.0], [-0.0, 0.0], [1.0, 1.0]],
        [[1.0, 1.0], [-2.0, -2.0], [0.75, 0.75], [1.0, 1.0]],
        [[-1.0, 1.0], [0.0, 2.0], [-0.5, -0.25], [1.0, 1.0]],
        [
            [0.0, f64::from(f32::MIN_POSITIVE)],
            [-f64::from(f32::MIN_POSITIVE), 0.0],
            [f64::from_bits(1), f64::from_bits(1)],
            [1.0, 1.0],
        ],
        [[f64::from(f32::MAX); 2]; 4],
        [[f64::MAX; 2]; 4],
        [[f64::INFINITY; 2]; 4],
    ];
    for coefficient in coefficients {
        for row in [
            [coefficient; 4],
            [coefficient, 1.0, -1.0, -0.0],
            [0.0, -coefficient, coefficient, 1.0],
        ] {
            for input in inputs {
                let [original, scalar, prepared] = projection_dot_bits_for_test(row, input);
                assert_eq!(
                    scalar,
                    original,
                    "factored scalar row bits {:?}",
                    row.map(f32::to_bits)
                );
                assert_eq!(
                    prepared,
                    original,
                    "prepared row bits {:?}",
                    row.map(f32::to_bits)
                );
            }
        }
    }
    let renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let gpu = renderer.gpu_resources();
    let context = Context3D::new(gpu).unwrap();
    let at = UvDomainContext3D {
        packet: 2,
        ordinal: 7,
        shadow_face: None,
    };
    let identity = glam::Mat4::IDENTITY.to_cols_array_2d();
    for indices in [
        GeometryIndices::Unindexed,
        GeometryIndices::U16(vec![0, 1, 2, 0, 1, 2].into()),
        GeometryIndices::U32(vec![3, 4, 5, 0, 1, 2].into()),
        GeometryIndices::U32(vec![3, 4, 5, 3, 4, 5].into()),
    ] {
        let geometry = context
            .register_pbr_geometry(
                PbrGeometrySource3D::try_new(r028_quad([1.0; 2], [0.0; 2]), indices).unwrap(),
                None,
            )
            .unwrap();
        let geometry = context.lease_pbr_geometry(&geometry).unwrap();
        let mut memo = ObjectRelativePacket3D::try_new(&geometry, identity, at).unwrap();
        // An allocated but incomplete capture cannot replace any operation.
        let mut record = UvDomainTiming3D::default();
        let expected = qualify_uv_domain(
            &geometry.data.source,
            identity,
            identity,
            (192, 128),
            [1024; 2],
            at,
        );
        assert_eq!(
            qualify_uv_domain_with_objects(
                &geometry,
                identity,
                identity,
                (192, 128),
                [1024; 2],
                at,
                Some(&memo),
                Some(&mut record)
            ),
            expected
        );
        assert_eq!(record.object_dot_calls, 24);
        assert_eq!(record.object_corner_reuses, 0);
        assert_eq!(
            capture_uv_object_intervals(
                &geometry,
                identity,
                identity,
                (192, 128),
                [1024; 2],
                at,
                &mut memo,
                None
            ),
            expected
        );
        assert!(memo.is_complete());
        for extent in [(1, 1), (3, 7), (192, 128), (1024, 1024), (8192, 4096)] {
            let mut old = UvDomainTiming3D::default();
            let mut hoisted = UvDomainTiming3D::default();
            let reference = qualify_uv_helper_constants_control_for_test::<false>(
                &geometry,
                identity,
                identity,
                extent,
                [1024; 2],
                at,
                Some(&memo),
                Some(&mut old),
            );
            assert_eq!(
                qualify_uv_helper_constants_control_for_test::<true>(
                    &geometry,
                    identity,
                    identity,
                    extent,
                    [1024; 2],
                    at,
                    Some(&memo),
                    Some(&mut hoisted)
                ),
                reference
            );
            assert!(reference.is_ok());
            assert_eq!(old.counts, hoisted.counts);
            let bits = original_helper_constant_bits_for_test(extent);
            assert_eq!(hoisted.helper_constant_bits, Some(bits));
            if let Some(old_bits) = old.helper_constant_bits {
                assert_eq!(old_bits, bits);
            }
        }
        let mut outside = identity;
        outside[3][0] = 8.0;
        let mut old = UvDomainTiming3D::default();
        let mut hoisted = UvDomainTiming3D::default();
        let excluded = qualify_uv_helper_constants_control_for_test::<false>(
            &geometry,
            identity,
            outside,
            (192, 128),
            [1024; 2],
            at,
            Some(&memo),
            Some(&mut old),
        );
        assert_eq!(
            qualify_uv_helper_constants_control_for_test::<true>(
                &geometry,
                identity,
                outside,
                (192, 128),
                [1024; 2],
                at,
                Some(&memo),
                Some(&mut hoisted)
            ),
            excluded
        );
        assert_eq!(excluded.unwrap().excluded, 2);
        assert_eq!(old.counts, hoisted.counts);
        assert_eq!(old.counts[4], 0);
        assert_eq!(
            (old.helper_delta_divisions, old.helper_gamma7_evaluations),
            (0, 0)
        );
        assert_eq!(
            (
                hoisted.helper_delta_divisions,
                hoisted.helper_gamma7_evaluations
            ),
            (2, 1)
        );
        for coefficient in [
            0.0,
            -0.0,
            f32::from_bits(1),
            -f32::from_bits(1),
            f32::from_bits(0x007f_ffff),
            -f32::from_bits(0x007f_ffff),
        ] {
            let mut projection = identity;
            projection[3][0] = coefficient;
            let reference = qualify_uv_projection_control_for_test::<false>(
                &geometry,
                identity,
                projection,
                (192, 128),
                [1024; 2],
                at,
                Some(&memo),
                None,
            );
            assert_eq!(
                qualify_uv_projection_control_for_test::<true>(
                    &geometry,
                    identity,
                    projection,
                    (192, 128),
                    [1024; 2],
                    at,
                    Some(&memo),
                    None
                ),
                reference
            );
            assert_eq!(
                qualify_uv_helper_constants_control_for_test::<false>(
                    &geometry,
                    identity,
                    projection,
                    (192, 128),
                    [1024; 2],
                    at,
                    Some(&memo),
                    None
                ),
                reference
            );
        }
        for fov in [52.0_f32, 48.0, 44.0, 48.0] {
            let mut projection = identity;
            projection[0][0] = 1.0 / (0.5 * fov.to_radians()).tan();
            let mut record = UvDomainTiming3D::default();
            let full = qualify_uv_domain(
                &geometry.data.source,
                identity,
                projection,
                (192, 128),
                [1024; 2],
                at,
            );
            let mut original = ObjectRelativePacket3D::try_new(&geometry, identity, at).unwrap();
            assert_eq!(
                capture_uv_object_intervals(
                    &geometry,
                    identity,
                    projection,
                    (192, 128),
                    [1024; 2],
                    at,
                    &mut original,
                    None
                ),
                full
            );
            assert!(memo.same_corner_bits_for_test(&original));
            assert_eq!(
                qualify_uv_domain_with_objects(
                    &geometry,
                    identity,
                    projection,
                    (192, 128),
                    [1024; 2],
                    at,
                    Some(&memo),
                    Some(&mut record)
                ),
                full
            );
            assert!(full.is_ok());
            let mut old_helper = UvDomainTiming3D::default();
            assert_eq!(
                qualify_uv_helper_constants_control_for_test::<false>(
                    &geometry,
                    identity,
                    projection,
                    (192, 128),
                    [1024; 2],
                    at,
                    Some(&memo),
                    Some(&mut old_helper)
                ),
                full
            );
            assert_eq!(record.counts, old_helper.counts);
            assert_eq!(old_helper.helper_constant_bits, record.helper_constant_bits);
            assert_eq!(
                record.helper_constant_bits,
                Some(original_helper_constant_bits_for_test((192, 128)))
            );
            assert_eq!(old_helper.counts[5], 2);
            assert_eq!(
                (
                    old_helper.helper_delta_divisions,
                    old_helper.helper_gamma7_evaluations
                ),
                (4, 2)
            );
            assert_eq!(
                (
                    record.helper_delta_divisions,
                    record.helper_gamma7_evaluations
                ),
                (2, 1)
            );
            let mut helper_samples = [[std::time::Duration::ZERO; 128]; 2];
            for iteration in 0..128 {
                for mode in [iteration & 1, 1 - (iteration & 1)] {
                    let input = std::hint::black_box(&geometry);
                    let projection = std::hint::black_box(projection);
                    let start = std::time::Instant::now();
                    let result = if mode == 0 {
                        qualify_uv_helper_constants_control_for_test::<false>(
                            input,
                            identity,
                            projection,
                            (192, 128),
                            [1024; 2],
                            at,
                            Some(&memo),
                            None,
                        )
                    } else {
                        qualify_uv_helper_constants_control_for_test::<true>(
                            input,
                            identity,
                            projection,
                            (192, 128),
                            [1024; 2],
                            at,
                            Some(&memo),
                            None,
                        )
                    };
                    helper_samples[mode][iteration] = start.elapsed();
                    assert_eq!(result, full);
                }
            }
            for (mode, mut values) in helper_samples.into_iter().enumerate() {
                values.sort_unstable();
                std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                    "R028_HELPER_CONSTANT_CONTROL geometry={:?} fov={fov} mode={} calls=128 triangles_per_call=2 internal_clocks=false min_ns={} median_low_ns={} median_high_ns={} p95_ns={} max_ns={} sum_ns={} helper_delta_divisions={} helper_gamma7_evaluations={} summary_equal=true\n",
                    geometry.handle, if mode == 0 { "per_triangle" } else { "hoisted" },
                    values[0].as_nanos(), values[63].as_nanos(), values[64].as_nanos(),
                    values[121].as_nanos(), values[127].as_nanos(),
                    values.iter().copied().sum::<std::time::Duration>().as_nanos(),
                    if mode == 0 { 4 } else { 2 }, if mode == 0 { 2 } else { 1 })).unwrap();
            }
            let mut scalar_timing = UvDomainTiming3D::default();
            let scalar = qualify_uv_projection_control_for_test::<false>(
                &geometry,
                identity,
                projection,
                (192, 128),
                [1024; 2],
                at,
                Some(&memo),
                Some(&mut scalar_timing),
            );
            assert_eq!(scalar, full);
            assert_eq!(record.counts, scalar_timing.counts);
            assert_eq!(record.projection_coefficient_preparations, 16);
            assert_eq!(scalar_timing.projection_coefficient_preparations, 96);
            assert_eq!(scalar_timing.object_dot_calls, 0);
            // Each mode uses the same six original corners, object capture,
            // projection and qualifier. Only coefficient preparation differs.
            let mut samples = [[std::time::Duration::ZERO; 128]; 2];
            for iteration in 0..128 {
                for mode in [iteration & 1, 1 - (iteration & 1)] {
                    let input = std::hint::black_box(&geometry);
                    let projection = std::hint::black_box(projection);
                    let start = std::time::Instant::now();
                    let result = if mode == 0 {
                        qualify_uv_projection_control_for_test::<false>(
                            input,
                            identity,
                            projection,
                            (192, 128),
                            [1024; 2],
                            at,
                            Some(&memo),
                            None,
                        )
                    } else {
                        qualify_uv_projection_control_for_test::<true>(
                            input,
                            identity,
                            projection,
                            (192, 128),
                            [1024; 2],
                            at,
                            Some(&memo),
                            None,
                        )
                    };
                    samples[mode][iteration] = start.elapsed();
                    assert_eq!(result, full);
                }
            }
            for (mode, mut values) in samples.into_iter().enumerate() {
                values.sort_unstable();
                std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                    "R028_PROJECTION_COEFFICIENT_CONTROL indexed={:?} fov={} mode={} calls=128 triangles_per_call=2 corners_per_call=6 internal_clocks=false min_ns={} median_low_ns={} median_high_ns={} p95_ns={} max_ns={} sum_ns={} coefficient_preparations={} summary_equal=true\n",
                    geometry.handle, fov, if mode == 0 { "scalar" } else { "prepared" },
                    values[0].as_nanos(), values[63].as_nanos(), values[64].as_nanos(),
                    values[121].as_nanos(), values[127].as_nanos(),
                    values.iter().copied().sum::<std::time::Duration>().as_nanos(),
                    if mode == 0 { 96 } else { 16 })).unwrap();
            }
            assert_eq!(
                (
                    record.object_dot_calls,
                    record.object_corner_reuses,
                    record.projection_dot_calls
                ),
                (0, 6, 24)
            );
        }
        for case in 0..6 {
            let mut object = identity;
            let mut projection = identity;
            let mut key = at;
            match case {
                0 => object[0][0] = f32::MAX,
                1 => projection[0][0] = f32::MAX,
                2 => object[3][0] = 0.25,
                3 => object[3][1] = -0.0,
                4 => key.ordinal += 1,
                _ => key.packet += 1,
            }
            let full = qualify_uv_domain(
                &geometry.data.source,
                object,
                projection,
                (192, 128),
                [1024; 2],
                key,
            );
            let mut record = UvDomainTiming3D::default();
            assert_eq!(
                qualify_uv_helper_constants_control_for_test::<false>(
                    &geometry,
                    object,
                    projection,
                    (192, 128),
                    [1024; 2],
                    key,
                    Some(&memo),
                    None
                ),
                full
            );
            assert_eq!(
                qualify_uv_projection_control_for_test::<false>(
                    &geometry,
                    object,
                    projection,
                    (192, 128),
                    [1024; 2],
                    key,
                    Some(&memo),
                    None
                ),
                full
            );
            assert_eq!(
                qualify_uv_domain_with_objects(
                    &geometry,
                    object,
                    projection,
                    (192, 128),
                    [1024; 2],
                    key,
                    Some(&memo),
                    Some(&mut record)
                ),
                full,
                "case{case} typed first failure or summary bits"
            );
            if case < 2 {
                assert!(full.is_err());
            }
            if case >= 2 {
                assert_eq!(record.object_corner_reuses, 0);
            }
        }
        let other = context
            .register_pbr_geometry(
                PbrGeometrySource3D::try_new(
                    r028_quad([1.0; 2], [0.0; 2]),
                    GeometryIndices::Unindexed,
                )
                .unwrap(),
                None,
            )
            .unwrap();
        let other = context.lease_pbr_geometry(&other).unwrap();
        let mut record = UvDomainTiming3D::default();
        let full = qualify_uv_domain(
            &other.data.source,
            identity,
            identity,
            (192, 128),
            [1024; 2],
            at,
        );
        assert_eq!(
            qualify_uv_domain_with_objects(
                &other,
                identity,
                identity,
                (192, 128),
                [1024; 2],
                at,
                Some(&memo),
                Some(&mut record)
            ),
            full
        );
        assert_eq!(record.object_corner_reuses, 0);
        for (extent, role_extent) in [((0, 128), [1024; 2]), ((192, 128), [0, 1024])] {
            let scalar = qualify_uv_projection_control_for_test::<false>(
                &geometry,
                identity,
                identity,
                extent,
                role_extent,
                at,
                Some(&memo),
                None,
            );
            let prepared = qualify_uv_projection_control_for_test::<true>(
                &geometry,
                identity,
                identity,
                extent,
                role_extent,
                at,
                Some(&memo),
                None,
            );
            assert_eq!(scalar, prepared);
            assert!(prepared.is_err());
            let mut before = UvDomainTiming3D::default();
            let mut after = UvDomainTiming3D::default();
            let reference = qualify_uv_helper_constants_control_for_test::<false>(
                &geometry,
                identity,
                identity,
                extent,
                role_extent,
                at,
                Some(&memo),
                Some(&mut before),
            );
            assert_eq!(
                qualify_uv_helper_constants_control_for_test::<true>(
                    &geometry,
                    identity,
                    identity,
                    extent,
                    role_extent,
                    at,
                    Some(&memo),
                    Some(&mut after)
                ),
                reference
            );
            assert!(reference.is_err());
            assert_eq!(before.helper_delta_divisions, 0);
            assert_eq!(after.helper_delta_divisions, 0);
        }
        // A failed capture never turns its partially computed corners into proof.
        let mut invalid = identity;
        invalid[0][0] = f32::MAX;
        assert!(
            capture_uv_object_intervals(
                &geometry,
                identity,
                invalid,
                (192, 128),
                [1024; 2],
                at,
                &mut memo,
                None
            )
            .is_err()
        );
        assert!(!memo.is_complete());
    }
    for index_kind in [16, 32] {
        for missing_uv in [true, false] {
            let mut vertices = r028_quad([1.0; 2], [0.0; 2]);
            let mut projection = identity;
            if missing_uv {
                vertices[5].uv0 = None;
            } else {
                for v in &mut vertices {
                    v.position = point(v.position.x() * 0.25, v.position.y() * 0.25, 0.0);
                }
                vertices[5].position = point(-2.0, 0.25, 0.0);
                projection[0][0] = f32::MAX;
            }
            let indices = if index_kind == 16 {
                GeometryIndices::U16(vec![0, 1, 2, 0, 2, 5].into())
            } else {
                GeometryIndices::U32(vec![0, 1, 2, 0, 2, 5].into())
            };
            let geometry = context
                .register_pbr_geometry(
                    PbrGeometrySource3D::try_new(vertices, indices).unwrap(),
                    None,
                )
                .unwrap();
            let geometry = context.lease_pbr_geometry(&geometry).unwrap();
            let reference = qualify_uv_helper_constants_control_for_test::<false>(
                &geometry,
                identity,
                projection,
                (192, 128),
                [1024; 2],
                at,
                None,
                None,
            );
            let actual = qualify_uv_helper_constants_control_for_test::<true>(
                &geometry,
                identity,
                projection,
                (192, 128),
                [1024; 2],
                at,
                None,
                None,
            );
            assert_eq!(actual, reference);
            assert_eq!(
                qualify_uv_projection_control_for_test::<false>(
                    &geometry,
                    identity,
                    projection,
                    (192, 128),
                    [1024; 2],
                    at,
                    None,
                    None
                ),
                actual
            );
            let Err(crate::three_d::pbr::PbrError3D::UvGradient(failure)) = actual else {
                panic!("expected indexed late typed refusal");
            };
            assert_eq!((failure.triangle, failure.corner), (Some(1), Some(2)));
            assert_eq!(
                failure.operation,
                if missing_uv {
                    "original UV0 available"
                } else {
                    "packed clip dot finite and within f32"
                }
            );
            assert_eq!(failure.axis, if missing_uv { None } else { Some(0) });
        }
    }
}

fn assert_no_runtime_gpu_model(t: &crate::three_d::PbrPreparationTiming3D) {
    assert_eq!((t.vertices, t.main_triangles, t.shadow_triangles), (0, 0, 0));
    assert_eq!(
        (
            t.main_uv_packets,
            t.main_uv_qualified,
            t.main_uv_excluded,
            t.main_uv_conditioned
        ),
        (0, 0, 0, 0)
    );
    assert_eq!(t.main_uv_timed_packets, 0);
    assert_eq!(t.main_uv_substage_counts, [0; 14]);
    assert_eq!(t.main_uv_substages, [std::time::Duration::ZERO; 9]);
    assert_eq!(
        (
            t.main_object_dot_calls,
            t.main_projection_dot_calls,
            t.main_object_corner_reuses
        ),
        (0, 0, 0)
    );
    assert_eq!(t.object_interval_bytes, 0);
    for duration in [
        t.vertex_projection,
        t.uv_main,
        t.uv_main_domain,
        t.uv_shadow,
        t.uv_shadow_domain,
        t.main_uv_substage_wrapper,
        t.main_object_control,
        t.object_population,
    ] {
        assert_eq!(duration, std::time::Duration::ZERO);
    }
}

#[test]
fn pbr_direct_warm_fov_no_gpu_model_or_retained_intervals_n1_n4() {
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    assert_eq!(
        renderer.headless_adapter_for_test().backend,
        wgpu::Backend::Metal
    );
    let gpu = renderer.gpu_resources();
    let view = |fov: f32| {
        ViewDescriptor3::new(
            r025_view().pose(),
            PerspectiveProjection::try_finite(fov.to_radians(), 0.1, 10.0)
                .unwrap()
                .into(),
        )
    };
    for n in [1, 4] {
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let source = r028_presence_scene(&context, n, 1);
        let mut viewport = r024_viewport(context.clone(), source.clone(), view(56.0));
        let metrics = active_metrics(82000 + u64::from(n), 32, 32, 1.0);
        r024_prepare(&mut viewport, &metrics);
        viewport.set_pbr_timing_for_test(true);
        for (i, fov) in [52.0, 48.0, 44.0, 48.0].into_iter().enumerate() {
            viewport.set_pbr_timing_for_test(true);
            viewport
                .set_material_source(
                    source.clone(),
                    Viewport3DViewRevision::new(2 + i as u64),
                    view(fov),
                )
                .unwrap();
            r024_prepare(&mut viewport, &metrics);
            let t = viewport.pbr_timing_for_test().unwrap();
            assert!(t.complete);
            assert_no_runtime_gpu_model(&t.raster);
            assert_eq!(t.raster.shadow_faces, 3);
            if t.raster.capacity_reused {
                assert_eq!(t.raster.gpu_creations, [0; 5]);
            }
        }
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        viewport.set_pbr_timing_for_test(true);
        viewport
            .set_material_source(source.clone(), Viewport3DViewRevision::new(6), view(40.0))
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        let t = viewport.pbr_timing_for_test().unwrap();
        assert!(t.raster.capacity_reused);
        assert_no_runtime_gpu_model(&t.raster);
        let bits =
            read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu).map(f32::to_bits);
        let proof = viewport.direct_proof_for_test(metrics.surface_id).unwrap();
        let mut fresh = r024_viewport(context.clone(), source.clone(), view(40.0));
        let other = active_metrics(82100 + u64::from(n), 32, 32, 1.0);
        r024_prepare(&mut fresh, &other);
        assert_eq!(
            bits,
            read_r027_fp16(fresh.hdr_front_for_test(other.surface_id), &gpu).map(f32::to_bits)
        );
        let fresh_proof = fresh.direct_proof_for_test(other.surface_id).unwrap();
        assert_eq!(proof.packed, fresh_proof.packed);
        assert_eq!(proof.witnesses, fresh_proof.witnesses);
        renderer.drain_pending_image_registrations();
        let image = |v: &Viewport3D, surface| {
            renderer.render_registered_image_pixel_for_test(
                v.target_texture_id_for_test(surface).unwrap(),
                [0.5; 2],
                [1.0; 4],
                wgpu::Color::WHITE,
            )
        };
        assert_eq!(
            image(&viewport, metrics.surface_id),
            image(&fresh, other.surface_id)
        );
        // A genuine placement/source change still needs fresh admission and shadows.
        let model = context
            .admit_material_model(
                source.snapshot.clone(),
                ModelRevision::new(2),
                vec![
                    ModelPlacement3::try_new(
                        WorldPoint3::try_new(0.125, 0.0, 0.0).unwrap(),
                        Orientation3::identity(),
                        PositiveScale3::try_new(1.0, 1.0, 1.0).unwrap(),
                    )
                    .unwrap(),
                ],
            )
            .unwrap();
        let d = source.direct.as_ref().unwrap();
        let changed = Arc::new(MaterialSceneSource3D {
            snapshot: source.snapshot.clone(),
            model: model.clone(),
            samples: n,
            observe: false,
            indirect: None,
            hdr: crate::three_d::hdr::HdrSource3D {
                revision: 2,
                ..source.hdr.clone()
            },
            direct: Some(Arc::new(crate::three_d::direct_shadow::DirectSource3D {
                identity: d.identity,
                revision: 2,
                meters_per_scene_unit: d.meters_per_scene_unit,
                directional: d.directional.clone(),
                points: d.points.clone(),
                spots: d.spots.clone(),
                snapshot: source.snapshot.clone(),
                model,
            })),
        });
        viewport.set_pbr_timing_for_test(true);
        viewport
            .set_material_source(changed, Viewport3DViewRevision::new(7), view(44.0))
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        let changed = viewport.pbr_timing_for_test().unwrap();
        assert_no_runtime_gpu_model(&changed.raster);
        viewport.on_unmount();
        fresh.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(
            context
                .dynamic_state_accounting_for_test()
                .unwrap()
                .retained_cpu_bytes,
            0
        );
    }
}

#[test]
fn pbr_unlinked_material_source_metal_n1_n4() {
    // Cargo.toml's existing self dev-dependency is a separate non-cfg(test)
    // library with test-harness enabled. Type-check the actual external API;
    // the closure is compilation proof, not a second renderer or GPU fixture.
    extern crate halcyon as external_halcyon;
    let _external_api: fn(
        &mut external_halcyon::three_d::Viewport3D,
    ) -> Option<external_halcyon::three_d::PbrViewTiming3D> = |viewport| {
        viewport.set_pbr_timing_for_test(true);
        let receipt = viewport.pbr_timing_for_test();
        if let Some(timing) = receipt {
            let _: external_halcyon::three_d::PbrPreparationTiming3D = timing.raster;
            let _: external_halcyon::three_d::HdrRenderTiming3D = timing.hdr;
            let _: bool = timing.complete;
        }
        viewport.set_pbr_timing_for_test(false);
        receipt
    };
    let _external_coarse_api: fn(
        &mut external_halcyon::three_d::Viewport3D,
    ) -> Option<std::time::Duration> = |viewport| {
        viewport.set_pbr_coarse_timing_for_test(true);
        let receipt = viewport.pbr_coarse_timing_for_test();
        viewport.set_pbr_coarse_timing_for_test(false);
        receipt.map(|timing| {
            let _: bool = timing.complete;
            let _: Option<external_halcyon::three_d::Viewport3DRequestSerial> =
                timing.request_serial;
            timing.raster_total
        })
    };
    // Use the exported test-harness surface, including all copied nested types.
    let enable_timing: fn(&mut Viewport3D, bool) = Viewport3D::set_pbr_timing_for_test;
    let timing_receipt: fn(&Viewport3D) -> Option<crate::three_d::PbrViewTiming3D> =
        Viewport3D::pbr_timing_for_test;
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("public consumer proof requires real Metal");
    let adapter = renderer.headless_adapter_for_test().clone();
    assert_eq!(adapter.backend, wgpu::Backend::Metal);
    assert_eq!(adapter.name, "Apple M4 Max");
    let gpu = renderer.gpu_resources();
    for n in [1, 4] {
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let geometry = consumer_pbr_geometry(&context);
        let rect = RectF::new(0.0, 0.0, 34.0, 34.0);
        let mut compositor = Compositor::new(rect);
        let surface = compositor.create_surface(0, rect, SceneKey::BASE);
        renderer
            .register_headless_render_target(surface, (34, 34), 1.0)
            .unwrap();
        let metrics = active_metrics_for_surface(surface, 32, 32, 1.0);
        let positive = consumer_pbr_source(&context, &geometry, n, false, 1);
        let negative = consumer_pbr_source(&context, &geometry, n, true, 2);
        let mut viewport = Viewport3D::new_pbr(
            context.clone(),
            positive.clone(),
            Viewport3DViewRevision::new(1),
            r025_view(),
        )
        .unwrap();
        assert_eq!(timing_receipt(&viewport), None);
        r024_prepare(&mut viewport, &metrics);
        let positive_pixel = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
        viewport
            .request_pbr_scene(
                negative.clone(),
                Viewport3DViewRevision::new(1),
                r025_view(),
            )
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        let negative_pixel = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
        // Only the original normal role changes. The r=1 diffuse-dominant test
        // frame maps negative-BLUE +X toward +Z, giving more sourced direct light.
        // Finite radiance4 implies tone<=4/5; no image/look golden is used.
        for k in 0..3 {
            assert!(
                positive_pixel[k] > 0.0
                    && negative_pixel[k] > positive_pixel[k]
                    && negative_pixel[k] <= 0.8
            );
        }
        assert_eq!(positive_pixel[3], 1.0);
        assert_eq!(negative_pixel[3], 1.0);
        let status = viewport.status_for(surface).unwrap();
        assert!(status.requested().is_none() && status.committed().is_none());
        let committed = status.pbr_committed().unwrap();
        assert!(committed.source().same_identity(&negative));
        assert_eq!(committed.model_revision(), ModelRevision::new(2));
        assert_eq!(
            committed.target_key().color_format(),
            wgpu::TextureFormat::Rgba16Float
        );
        let front = viewport.target_texture_id_for_test(surface).unwrap();
        let audit = custom_render_audit::snapshot();
        let usage = context.resource_usage().unwrap();
        assert!(
            !viewport
                .request_pbr_scene(
                    negative.clone(),
                    Viewport3DViewRevision::new(1),
                    r025_view()
                )
                .unwrap()
        );
        assert!(
            !viewport
                .prepare_custom_render(&metrics)
                .front_publication_changed
        );
        assert_eq!(custom_render_audit::snapshot(), audit);
        assert_eq!(context.resource_usage().unwrap(), usage);
        assert!(
            viewport
                .request_pbr_scene(positive, Viewport3DViewRevision::new(1), r025_view())
                .is_err()
        );
        assert_eq!(viewport.target_texture_id_for_test(surface), Some(front));
        let bad_view = ViewDescriptor3::new(
            RigidPose3::new(
                WorldPoint3::try_new(1.0e300, 0.0, 2.0).unwrap(),
                Orientation3::identity(),
            ),
            crate::three_d::OrthographicProjection::try_new(2.0, 0.1, 10.0)
                .unwrap()
                .into(),
        );
        viewport
            .request_pbr_scene(negative.clone(), Viewport3DViewRevision::new(2), bad_view)
            .unwrap();
        viewport.prepare_custom_render(&metrics);
        assert_eq!(
            viewport.status_for(surface).unwrap().state(),
            Viewport3DLifecycleState::FailedWithLastGood
        );
        assert!(viewport.pbr_failure(surface).is_some());
        assert!(
            viewport
                .status_for(surface)
                .unwrap()
                .pbr_committed()
                .unwrap()
                .source()
                .same_identity(&negative)
        );
        assert_eq!(viewport.target_texture_id_for_test(surface), Some(front));
        let withdrawal =
            viewport.prepare_custom_render(&active_metrics_for_surface(surface, 34, 34, 1.0));
        assert!(
            withdrawal.front_publication_changed && withdrawal.presentation_binding().is_none()
        );
        assert!(
            viewport
                .status_for(surface)
                .unwrap()
                .pbr_committed()
                .is_none()
        );
        viewport
            .request_pbr_scene(
                negative.clone(),
                Viewport3DViewRevision::new(3),
                r025_view(),
            )
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        // HAL-PBR-VIEW-ONLY-ZOOM-STAGE-ATTRIBUTION-01. The existing immutable
        // six-vertex/two-triangle public B source is reused; this is not the
        // original Vera furniture or its native 2840x1904 viewport workload.
        let zoom_view = |degrees: f32| {
            ViewDescriptor3::new(
                r025_view().pose(),
                crate::three_d::PerspectiveProjection::try_new(
                    degrees.to_radians(),
                    0.1,
                    crate::three_d::PerspectiveFar::Finite(10.0),
                )
                .unwrap()
                .into(),
            )
        };
        viewport
            .request_pbr_scene(
                negative.clone(),
                Viewport3DViewRevision::new(4),
                zoom_view(56.0),
            )
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        let zoom_key = viewport
            .status_for(surface)
            .unwrap()
            .pbr_committed()
            .unwrap()
            .target_key();
        let mut zoom_serial = viewport
            .status_for(surface)
            .unwrap()
            .pbr_committed()
            .unwrap()
            .request_serial();
        assert!(!negative.0.observe);
        {
            let control_view = viewport
                .status_for(surface)
                .unwrap()
                .pbr_committed()
                .unwrap()
                .view();
            let control_image = viewport.target_texture_id_for_test(surface);
            let control_pixel = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
            use crate::three_d::mip_sampling::{
                UvDomainContext3D, UvDomainTiming3D, qualify_uv_domain,
                qualify_uv_domain_with_timing, uv_control_geometry_for_test,
            };
            let geometry = uv_control_geometry_for_test(&negative.0);
            let identity = glam::Mat4::IDENTITY.to_cols_array_2d();
            for shadow_face in [None, Some(0)] {
                for case in 0..3 {
                    let mut object = identity;
                    let mut projection = identity;
                    if case == 1 {
                        object[0][0] = f32::MAX;
                    } else if case == 2 {
                        projection[0][0] = f32::MAX;
                    }
                    let at = UvDomainContext3D {
                        packet: 0,
                        ordinal: 0,
                        shadow_face,
                    };
                    let off_start = std::time::Instant::now();
                    let off = qualify_uv_domain(geometry, object, projection, (32, 32), [2, 2], at);
                    let off_elapsed = off_start.elapsed();
                    let mut detail = UvDomainTiming3D::default();
                    let on_start = std::time::Instant::now();
                    let on = qualify_uv_domain_with_timing(
                        geometry,
                        object,
                        projection,
                        (32, 32),
                        [2, 2],
                        at,
                        Some(&mut detail),
                    );
                    let on_elapsed = on_start.elapsed();
                    assert_eq!(
                        off, on,
                        "timing changed summary bits or typed first refusal"
                    );
                    assert_eq!(on.is_ok(), case == 0, "packed-dot control case{case}");
                    if let Ok(summary) = on {
                        assert!(detail.complete);
                        detail.enclose(on_elapsed);
                        assert_eq!(detail.body() + detail.wrapper, on_elapsed);
                        let c = detail.counts;
                        assert_eq!(c[0], summary.qualified + summary.excluded);
                        assert_eq!(c[1], 3 * c[0]);
                        assert_eq!(c[2] + c[3], summary.qualified);
                        assert_eq!(c[4], summary.qualified);
                        assert!(c[5] <= c[4] && c[6] <= c[5]);
                        assert!(c[8] <= c[7] && c[7] <= c[6]);
                        assert!(c[10] <= c[9] && c[9] <= c[8]);
                        assert_eq!(c[11] + c[12], c[4]);
                        assert!(c[11] <= c[10]);
                        assert_eq!(c[13], c[0]);
                        let _ = std::io::Write::write_fmt(
                            &mut std::io::stderr(),
                            format_args!(
                                "R028_UV_FIXTURE_CONTROL N{n} shadow_face={shadow_face:?} off_ns={} on_ns={} stages={:?} wrapper_ns={} counts={c:?}\n",
                                off_elapsed.as_nanos(),
                                on_elapsed.as_nanos(),
                                detail.stages.map(|v| v.as_nanos()),
                                detail.wrapper.as_nanos(),
                            ),
                        );
                    } else {
                        assert!(!detail.complete);
                        let crate::three_d::pbr::PbrError3D::UvGradient(failure) = on.unwrap_err()
                        else {
                            panic!("expected attributed packed-dot refusal");
                        };
                        assert_eq!(
                            failure.operation,
                            if case == 1 {
                                "packed object dot finite and within f32"
                            } else {
                                "packed clip dot finite and within f32"
                            }
                        );
                    }
                }
            }
            let at = UvDomainContext3D {
                packet: 0,
                ordinal: 0,
                shadow_face: None,
            };
            let expected = qualify_uv_domain(geometry, identity, identity, (32, 32), [2, 2], at);
            let mut control = [[std::time::Duration::ZERO; 128]; 2];
            for enabled in [false, true] {
                for sample in &mut control[usize::from(enabled)] {
                    let mut record = UvDomainTiming3D::default();
                    let input = std::hint::black_box(geometry);
                    let clock = if enabled { Some(&mut record) } else { None };
                    let start = std::time::Instant::now();
                    let result = qualify_uv_domain_with_timing(
                        input,
                        identity,
                        identity,
                        (32, 32),
                        [2, 2],
                        at,
                        clock,
                    );
                    *sample = start.elapsed();
                    assert_eq!(result, expected);
                    assert_eq!(record.complete, enabled);
                    if enabled {
                        record.enclose(*sample);
                        assert_eq!(record.body() + record.wrapper, *sample);
                    }
                    std::hint::black_box(record);
                }
            }
            let unchanged = viewport.status_for(surface).unwrap();
            assert_eq!(unchanged.state(), Viewport3DLifecycleState::Committed);
            let unchanged = unchanged.pbr_committed().unwrap();
            assert!(unchanged.source().same_identity(&negative));
            assert_eq!(unchanged.request_serial(), zoom_serial);
            assert_eq!(unchanged.target_key(), zoom_key);
            assert_eq!(unchanged.view_revision(), Viewport3DViewRevision::new(4));
            assert_eq!(unchanged.view(), control_view);
            assert_eq!(viewport.target_texture_id_for_test(surface), control_image);
            assert_eq!(
                read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu).map(f32::to_bits),
                control_pixel.map(f32::to_bits)
            );
            for (enabled, samples) in control.into_iter().enumerate() {
                let mut ordered = samples;
                ordered.sort_unstable();
                let _ = std::io::Write::write_fmt(
                    &mut std::io::stderr(),
                    format_args!(
                        "R028_UV_FIXTURE_SAMPLES N{n} mode={} repetitions=128 min_ns={} median_low_ns={} median_high_ns={} p95_ns={} max_ns={} total_ns={} identical_results=true current_front_unchanged=true samples_ns={:?}\n",
                        if enabled == 0 { "off" } else { "on" },
                        ordered[0].as_nanos(),
                        ordered[63].as_nanos(),
                        ordered[64].as_nanos(),
                        ordered[121].as_nanos(),
                        ordered[127].as_nanos(),
                        samples.into_iter().sum::<std::time::Duration>().as_nanos(),
                        samples.map(|sample| sample.as_nanos()),
                    ),
                );
            }
        }
        for (step, fov) in [52.0f32, 48.0, 44.0, 48.0].into_iter().enumerate() {
            let revision = Viewport3DViewRevision::new(5 + step as u64);
            let view = zoom_view(fov);
            enable_timing(&mut viewport, true);
            assert_eq!(timing_receipt(&viewport), Some(Default::default()));
            let start = std::time::Instant::now();
            let request_start = std::time::Instant::now();
            assert!(
                viewport
                    .request_pbr_scene(negative.clone(), revision, view)
                    .unwrap()
            );
            let request_wall = request_start.elapsed();
            let prepare_start = std::time::Instant::now();
            let outcome = viewport.prepare_custom_render(&metrics);
            let prepare_wall = prepare_start.elapsed();
            let total = start.elapsed(); // Stops BEFORE any Device wait/readback.
            assert!(outcome.front_publication_changed);
            let timing = timing_receipt(&viewport).unwrap();
            let _: crate::three_d::PbrPreparationTiming3D = timing.raster;
            let _: crate::three_d::HdrRenderTiming3D = timing.hdr;
            assert!(timing.complete && timing.hdr.complete);
            assert_eq!(timing.raster.attempts, 1);
            assert!(timing.raster.same_snapshot && timing.raster.view_changed);
            assert!(timing.raster.direct_present && !timing.raster.direct_reused);
            assert!(timing.raster.direct_source_qualification_reused);
            let direct = timing.raster;
            let internal = direct.direct_source_validation
                + direct.direct_source_basis
                + direct.direct_receiver_clipping
                + direct
                    .direct_cascade_fit
                    .into_iter()
                    .sum::<std::time::Duration>()
                + direct
                    .direct_depth_certification
                    .into_iter()
                    .sum::<std::time::Duration>()
                + direct
                    .direct_xy_pcf
                    .into_iter()
                    .sum::<std::time::Duration>()
                + direct.direct_light_other;
            assert!(direct.direct_projection_partition_complete);
            assert_eq!(direct.direct_projection_body, internal);
            assert_eq!(
                direct.direct_projection,
                internal + direct.direct_projection_wrapper
            );
            assert_eq!(direct.direct_source_triangles, 2);
            assert_eq!(direct.direct_receiver_triangles, 2);
            assert_eq!(direct.direct_cascades, 3);
            assert!(direct.direct_source_validation_reused);
            assert!((3..=75).contains(&direct.direct_candidate_attempts));
            assert!((24..=600).contains(&direct.direct_frustum_corner_tests));
            assert!(
                direct.direct_fast_triangle_visits + direct.direct_fallback_triangle_visits
                    <= direct.direct_candidate_attempts * direct.direct_source_triangles as u64,
                "only inconclusive groups require individual triangle predicates"
            );
            assert_no_runtime_gpu_model(&timing.raster);
            assert_eq!(timing.raster.branch, "New");
            assert!(timing.hdr_reused);
            let status = viewport.status_for(surface).unwrap();
            assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
            let tuple = status.pbr_committed().unwrap();
            assert!(tuple.source().same_identity(&negative));
            assert_eq!(tuple.structural_revision(), StructuralRevision::new(2));
            assert_eq!(tuple.model_revision(), ModelRevision::new(2));
            assert_eq!(tuple.view_revision(), revision);
            assert_eq!(tuple.view(), view);
            assert_eq!(tuple.target_key(), zoom_key);
            assert_eq!(
                tuple.target_key().color_format(),
                wgpu::TextureFormat::Rgba16Float
            );
            let serial = tuple.request_serial();
            assert_ne!(serial, zoom_serial);
            zoom_serial = serial;
            let image_id = viewport.target_texture_id_for_test(surface).unwrap();
            let pixel = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
            assert!(pixel.iter().all(|v| v.is_finite() && *v >= 0.0));
            assert_eq!(pixel[3], 1.0);
            // A fresh participant has no geometry basis to reuse. Its own source
            // admission still precedes identical production FP16 and Image output.
            renderer.drain_pending_image_registrations();
            let cached_image = renderer.render_registered_image_pixel_for_test(
                image_id,
                [16.5 / 32.0; 2],
                [1.0; 4],
                wgpu::Color::WHITE,
            );
            // Compare settled lifecycle boundaries on both sides. The Image
            // readback submits work too and can finish earlier front retirement.
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            let charges_before_reference = context.target_charges_for_test();
            let source_checks = MaterialSceneSource3D::full_validation_count_for_test();
            let direct_checks =
                crate::three_d::direct_shadow::DirectSource3D::full_validation_counts_for_test();
            let mut reference =
                Viewport3D::new_pbr(context.clone(), negative.clone(), revision, view).unwrap();
            assert_eq!(
                MaterialSceneSource3D::full_validation_count_for_test(),
                source_checks + 1
            );
            let admitted_checks =
                crate::three_d::direct_shadow::DirectSource3D::full_validation_counts_for_test();
            assert_eq!(admitted_checks.0, direct_checks.0 + 1);
            enable_timing(&mut reference, true);
            r024_prepare(&mut reference, &metrics);
            assert_eq!(
                MaterialSceneSource3D::full_validation_count_for_test(),
                source_checks + 1
            );
            assert_eq!(
                crate::three_d::direct_shadow::DirectSource3D::full_validation_counts_for_test(),
                admitted_checks
            );
            let reference_timing = timing_receipt(&reference).unwrap();
            assert!(reference_timing.complete && reference_timing.hdr.complete);
            assert!(!reference_timing.raster.direct_source_qualification_reused);
            assert!(reference_timing.raster.direct_source_validation_reused);
            let reference_tuple = reference
                .status_for(surface)
                .unwrap()
                .pbr_committed()
                .unwrap();
            assert!(reference_tuple.source().same_identity(&negative));
            assert_eq!(reference_tuple.view(), view);
            assert_eq!(reference_tuple.view_revision(), revision);
            let reference_key = reference_tuple.target_key();
            assert_ne!(
                reference_key, zoom_key,
                "separate participants own separate keys"
            );
            assert_eq!(reference_key.surface_id(), zoom_key.surface_id());
            assert_eq!(
                reference_key.physical_render_extent(),
                zoom_key.physical_render_extent()
            );
            assert_eq!(reference_key.color_format(), zoom_key.color_format());
            assert_eq!(reference_key.sample_count(), zoom_key.sample_count());
            let reference_committed = (
                reference_tuple.request_serial(),
                reference_tuple.view(),
                reference_tuple.view_revision(),
                reference_tuple.target_key(),
            );
            let reference_pixel = read_r027_fp16(reference.hdr_front_for_test(surface), &gpu);
            assert_eq!(pixel.map(f32::to_bits), reference_pixel.map(f32::to_bits));
            renderer.drain_pending_image_registrations();
            let reference_image = renderer.render_registered_image_pixel_for_test(
                reference.target_texture_id_for_test(surface).unwrap(),
                [16.5 / 32.0; 2],
                [1.0; 4],
                wgpu::Color::WHITE,
            );
            assert_eq!(cached_image, reference_image);
            // Source reuse must not admit a new camera that violates R025 near
            // coverage, and refusal must retain the original complete front.
            let invalid_view = ViewDescriptor3::new(
                view.pose(),
                crate::three_d::OrthographicProjection::try_new(2.0, 0.0, 10.0)
                    .unwrap()
                    .into(),
            );
            let expected_error = negative
                .0
                .direct
                .as_ref()
                .unwrap()
                .prepare_frame(&negative.0, invalid_view, view.pose().translation(), 32, 32)
                .err()
                .expect("directional near-zero is a real coverage refusal");
            enable_timing(&mut reference, true);
            assert!(
                reference
                    .request_pbr_scene(
                        negative.clone(),
                        revision.checked_next().unwrap(),
                        invalid_view,
                    )
                    .unwrap()
            );
            reference.prepare_custom_render(&metrics);
            assert_eq!(
                reference.material_failure_for_test(surface),
                Some(&expected_error)
            );
            assert!(!timing_receipt(&reference).unwrap().complete);
            let retained = reference
                .status_for(surface)
                .unwrap()
                .pbr_committed()
                .unwrap();
            assert_eq!(retained.request_serial(), reference_committed.0);
            assert_eq!(retained.view(), reference_committed.1);
            assert_eq!(retained.view_revision(), reference_committed.2);
            assert_eq!(retained.target_key(), reference_committed.3);
            assert!(retained.source().same_identity(&negative));
            assert_eq!(
                read_r027_fp16(reference.hdr_front_for_test(surface), &gpu).map(f32::to_bits),
                reference_pixel.map(f32::to_bits)
            );
            renderer.drain_pending_image_registrations();
            assert_eq!(
                renderer.render_registered_image_pixel_for_test(
                    reference.target_texture_id_for_test(surface).unwrap(),
                    [16.5 / 32.0; 2],
                    [1.0; 4],
                    wgpu::Color::WHITE,
                ),
                reference_image
            );
            drop(reference);
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), charges_before_reference);
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "PBR RETAINED DIRECT SOURCE {adapter:?} N{n} view={revision:?}: source_basis_reused=true fresh_source_basis_reused=false FP16={pixel:?} fresh_FP16={reference_pixel:?} Image={cached_image:?} fresh_Image={reference_image:?}; exact outputs, current source/view/target/serial and reference retirement checked\n",
            )).unwrap();
            let remainder = |parent: std::time::Duration, children: &[std::time::Duration]| {
                parent
                    .checked_sub(children.iter().copied().sum())
                    .expect("nonoverlapping nested timing")
            };
            let r = timing.raster;
            let exclusive = [
                ("set_validation", timing.request_validation),
                (
                    "request_other",
                    remainder(request_wall, &[timing.request_validation]),
                ),
                ("prepare_validation", timing.prepare_validation),
                ("frame_validation", r.frame_validation),
                ("vertex_projection", r.vertex_projection),
                (
                    "frame_other",
                    remainder(r.frame_total, &[r.frame_validation, r.vertex_projection]),
                ),
                ("main_uv_domain", r.uv_main_domain),
                ("main_uv_other", remainder(r.uv_main, &[r.uv_main_domain])),
                ("direct_projection", r.direct_projection),
                ("shadow_uv_domain", r.uv_shadow_domain),
                (
                    "shadow_uv_other",
                    remainder(r.uv_shadow, &[r.uv_shadow_domain]),
                ),
                (
                    "direct_other",
                    remainder(r.direct_total, &[r.direct_projection, r.uv_shadow]),
                ),
                (
                    "raster_other",
                    remainder(r.total, &[r.frame_total, r.uv_main, r.direct_total]),
                ),
                ("hdr_allocation", timing.hdr_allocation),
                ("hdr_encode", timing.hdr.encode_cpu),
                ("hdr_submit_swap_registration", timing.hdr.submit_swap_cpu),
                (
                    "hdr_other",
                    remainder(
                        timing.hdr_total,
                        &[timing.hdr.encode_cpu, timing.hdr.submit_swap_cpu],
                    ),
                ),
                ("material_commit", timing.material_commit),
                ("front_tuple_publication", timing.publication),
                (
                    "prepare_other",
                    remainder(
                        prepare_wall,
                        &[
                            timing.prepare_validation,
                            r.total,
                            timing.hdr_allocation,
                            timing.hdr_total,
                            timing.material_commit,
                            timing.publication,
                        ],
                    ),
                ),
                (
                    "request_prepare_handoff",
                    remainder(total, &[request_wall, prepare_wall]),
                ),
            ];
            assert_eq!(
                exclusive
                    .iter()
                    .map(|(_, d)| *d)
                    .sum::<std::time::Duration>(),
                total
            );
            let audit = custom_render_audit::snapshot();
            assert!(
                !viewport
                    .prepare_custom_render(&metrics)
                    .front_publication_changed
            );
            assert_eq!(custom_render_audit::snapshot(), audit);
            assert_eq!(timing_receipt(&viewport), Some(timing));
            assert_eq!(viewport.target_texture_id_for_test(surface), Some(image_id));
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "PBR VIEW-ONLY STAGES {adapter:?} N{n} fixture=publicBquad6vertices2triangles/normal2x2 target32x32 view_revision={revision:?} FOVdeg={fov} serial={serial:?} source_structural=2/model=2 image_id={image_id} FP16={pixel:?} observe=false branch={} direct_present={} same_snapshot={} view_changed={} direct_reused={} hdr_reused={} vertices={} main_triangles={} shadow_triangles={} shadow_faces={} uniform_buffers={} geometry_plans={} texture_plans={} mip_plans={} request_ms={:.6} active_prepare_ms={:.6} frame_total_ms={:.6} raster_total_ms={:.6} direct_total_ms={:.6} total_request_to_committed_ms={:.6} exclusive_ms={:?}; CPU wall only; submit/swap/queued registration is not GPU completion or native display; FP16 readback excluded; unchanged prepare=0\n",
                r.branch, r.direct_present, r.same_snapshot, r.view_changed, r.direct_reused, timing.hdr_reused,
                r.vertices, r.main_triangles, r.shadow_triangles, r.shadow_faces, r.uniform_buffers, r.geometry_plans, r.texture_plans, r.mip_plans,
                timing.request_total.as_secs_f64()*1000.0, timing.active_total.as_secs_f64()*1000.0,
                r.frame_total.as_secs_f64()*1000.0, r.total.as_secs_f64()*1000.0, r.direct_total.as_secs_f64()*1000.0, total.as_secs_f64()*1000.0,
                exclusive.map(|(name, d)| (name, d.as_secs_f64()*1000.0)),
            )).unwrap();
        }
        {
            use crate::three_d::pbr::MaterialSceneSource3D;
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            let charges_before = context.target_charges_for_test();
            let source_checks = MaterialSceneSource3D::full_validation_count_for_test();
            let direct_checks =
                crate::three_d::direct_shadow::DirectSource3D::full_validation_counts_for_test();
            let mut control = Viewport3D::new_pbr(
                context.clone(),
                negative.clone(),
                Viewport3DViewRevision::new(1),
                r025_view(),
            )
            .unwrap();
            enable_timing(&mut control, true);
            r024_prepare(&mut control, &metrics);
            assert_eq!(
                MaterialSceneSource3D::full_validation_count_for_test(),
                source_checks + 1
            );
            let admitted_checks =
                crate::three_d::direct_shadow::DirectSource3D::full_validation_counts_for_test();
            assert_eq!(admitted_checks.0, direct_checks.0 + 1);
            let cold = timing_receipt(&control).unwrap();
            assert!(cold.complete && cold.hdr.complete);
            assert!(cold.raster.direct_source_validation_reused);
            assert!(!cold.raster.direct_source_qualification_reused);
            assert_no_runtime_gpu_model(&cold.raster);
            let control_image = control.target_texture_id_for_test(surface).unwrap();
            let control_serial = control
                .status_for(surface)
                .unwrap()
                .pbr_committed()
                .unwrap()
                .request_serial();
            let control_pixel = read_r027_fp16(control.hdr_front_for_test(surface), &gpu);
            renderer.drain_pending_image_registrations();
            let control_rgba = renderer.render_registered_image_pixel_for_test(
                control_image,
                [16.5 / 32.0; 2],
                [1.0; 4],
                wgpu::Color::WHITE,
            );
            let reheader = |hdr| {
                crate::three_d::PbrScene3D(Arc::new(MaterialSceneSource3D {
                    snapshot: negative.0.snapshot.clone(),
                    model: negative.0.model.clone(),
                    hdr,
                    samples: negative.0.samples,
                    direct: negative.0.direct.clone(),
                    indirect: negative.0.indirect.clone(),
                    observe: false,
                }))
            };
            let mut invalid_hdr = negative.0.hdr.clone();
            invalid_hdr.maximum_rgb[1] = 0.0;
            let invalid = reheader(invalid_hdr);
            let expected: crate::three_d::PbrSourceError3D = negative
                .0
                .direct
                .as_ref()
                .unwrap()
                .validate(&invalid.0)
                .unwrap_err()
                .into();
            let audit = custom_render_audit::snapshot();
            assert_eq!(
                control
                    .request_pbr_scene(invalid, Viewport3DViewRevision::new(2), r025_view())
                    .unwrap_err(),
                expected,
            );
            assert_eq!(custom_render_audit::snapshot(), audit);
            assert_eq!(
                control.target_texture_id_for_test(surface),
                Some(control_image)
            );
            assert_eq!(
                control
                    .status_for(surface)
                    .unwrap()
                    .pbr_committed()
                    .unwrap()
                    .request_serial(),
                control_serial
            );
            assert_eq!(
                read_r027_fp16(control.hdr_front_for_test(surface), &gpu).map(f32::to_bits),
                control_pixel.map(f32::to_bits)
            );
            renderer.drain_pending_image_registrations();
            assert_eq!(
                renderer.render_registered_image_pixel_for_test(
                    control_image,
                    [16.5 / 32.0; 2],
                    [1.0; 4],
                    wgpu::Color::WHITE,
                ),
                control_rgba
            );

            let mut corrected_hdr = negative.0.hdr.clone();
            corrected_hdr.revision = 3;
            corrected_hdr.maximum_rgb = [8.0; 3];
            let corrected = reheader(corrected_hdr);
            // This producer creates new material and normal-texture leases,
            // captured by a new complete snapshot/model/direct generation.
            let successor = consumer_pbr_source(&context, &geometry, n, true, 4);
            assert!(!Arc::ptr_eq(&successor.0.snapshot, &negative.0.snapshot));
            for (source, revision, geometry_reused) in
                [(corrected, 2, true), (successor.clone(), 3, false)]
            {
                let changed_view = zoom_view(52.0);
                enable_timing(&mut control, true);
                let source_checks = MaterialSceneSource3D::full_validation_count_for_test();
                let direct_checks =
                    crate::three_d::direct_shadow::DirectSource3D::full_validation_counts_for_test();
                control
                    .request_pbr_scene(
                        source.clone(),
                        Viewport3DViewRevision::new(revision),
                        changed_view,
                    )
                    .unwrap();
                r024_prepare(&mut control, &metrics);
                let timing = timing_receipt(&control).unwrap();
                assert!(timing.complete);
                assert_eq!(
                    timing.raster.direct_source_qualification_reused,
                    geometry_reused
                );
                assert!(timing.raster.direct_source_validation_reused);
                assert_eq!(
                    MaterialSceneSource3D::full_validation_count_for_test(),
                    source_checks + 1
                );
                assert_eq!(
                    crate::three_d::direct_shadow::DirectSource3D::full_validation_counts_for_test().0,
                    direct_checks.0 + 1
                );
                assert_no_runtime_gpu_model(&timing.raster);
                let tuple = control
                    .status_for(surface)
                    .unwrap()
                    .pbr_committed()
                    .unwrap();
                assert!(tuple.source().same_identity(&source));
                assert_eq!(tuple.view_revision(), Viewport3DViewRevision::new(revision));
                assert_eq!(tuple.view(), changed_view);
                let mut fresh = Viewport3D::new_pbr(
                    context.clone(),
                    source.clone(),
                    Viewport3DViewRevision::new(revision),
                    changed_view,
                )
                .unwrap();
                r024_prepare(&mut fresh, &metrics);
                assert_eq!(
                    read_r027_fp16(control.hdr_front_for_test(surface), &gpu).map(f32::to_bits),
                    read_r027_fp16(fresh.hdr_front_for_test(surface), &gpu).map(f32::to_bits)
                );
                renderer.drain_pending_image_registrations();
                assert_eq!(
                    renderer.render_registered_image_pixel_for_test(
                        control.target_texture_id_for_test(surface).unwrap(),
                        [16.5 / 32.0; 2],
                        [1.0; 4],
                        wgpu::Color::WHITE,
                    ),
                    renderer.render_registered_image_pixel_for_test(
                        fresh.target_texture_id_for_test(surface).unwrap(),
                        [16.5 / 32.0; 2],
                        [1.0; 4],
                        wgpu::Color::WHITE,
                    )
                );
                drop(fresh);
                renderer.drain_pending_image_registrations();
                gpu.device.poll(wgpu::PollType::Wait).unwrap();
            }
            enable_timing(&mut control, true);
            control
                .request_pbr_scene(
                    successor.clone(),
                    Viewport3DViewRevision::new(4),
                    zoom_view(48.0),
                )
                .unwrap();
            r024_prepare(&mut control, &metrics);
            let timing = timing_receipt(&control).unwrap();
            assert!(timing.complete && timing.raster.direct_source_validation_reused);
            let tuple = control
                .status_for(surface)
                .unwrap()
                .pbr_committed()
                .unwrap();
            assert!(tuple.source().same_identity(&successor));
            assert_eq!(tuple.view_revision(), Viewport3DViewRevision::new(4));
            drop(control);
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), charges_before);
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "PBR RADIANCE RECEIPT {adapter:?} N{n}: same-ID/revision invalid HDR typed refusal/no writes/old FP16+Image retained; corrected HDR full scan with geometry reuse; new material/texture generation full qualification, then warm validation reuse; complete current tuples and retirement checked\n",
            )).unwrap();
        }
        enable_timing(&mut viewport, false);
        assert_eq!(timing_receipt(&viewport), None);
        viewport
            .request_pbr_scene(
                negative.clone(),
                Viewport3DViewRevision::new(9),
                r025_view(),
            )
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
            None,
            0,
        );
        let child = tree.add_child(root, Box::new(viewport), None, 0);
        tree.replace_widget_only(
            root,
            Box::new(
                Panel::new(child)
                    .with_padding(0.0)
                    .with_background(crate::core::paint::Color::WHITE),
            ),
        );
        let frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
            &mut tree,
            root,
            Constraints::tight(Size::new(34.0, 34.0)),
            &Theme::default(),
            &mut FontManagerTextEngine::new(),
            &IconRegistry::new(&[]),
            CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(34, 34), 1.0).unwrap(),
        );
        let viewport = tree_viewport(&tree, child);
        let admission = viewport.custom_render_admission().unwrap();
        let mut bindings = CustomRenderPresentationBindings::default();
        bindings
            .publish_for_target(
                surface,
                admission.presentation_id(),
                admission
                    .presentation_binding(viewport.target_texture_id_for_test(surface).unwrap()),
            )
            .unwrap();
        let mut scene = SceneGraph::new();
        scene.root = frame.scene_root;
        let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
            &std::collections::HashMap::from([(surface, scene)]),
            compositor.snapshot_multi(),
            &mut MeshCache::new(),
            &mut bindings.begin_materialization_for_test(0),
            |_| 1.0,
            0,
        ).expect("scene must satisfy DrawPlan Build admission");
        renderer.drain_pending_image_registrations();
        let compiled = renderer
            .compile_multi(&plan)
            .unwrap()
            .expect_ready("native Compile must be ready");
        let image = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
        let decode = |b: u8| {
            let x = f64::from(b) / 255.0;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        for k in 0..3 {
            assert!(
                (decode(image[k].saturating_sub(1))..=decode(image[k].saturating_add(1)))
                    .contains(&f64::from(negative_pixel[k]))
            );
        }
        assert_eq!(image[3], 255);
        std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("PUBLIC PBR consumer {adapter:?} N{n}: B/original source, old normal FP16{positive_pixel:?}, certified BLUE127 FP16{negative_pixel:?}, ordinary WHITE Image{image:?}; warm=0, typed source2/2, compatible original-front retention and incompatible withdrawal\n")).unwrap();
        drop(compiled);
        drop(tree);
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));

        // After retirement, the entire existing CPU staging budget is available:
        // no qualified source or old in-flight target charge leaked.
        crate::three_d::direct_shadow::QualifiedDirectSource3D::check_retired_cpu_budget_for_test(
            &context,
        )
        .unwrap();
        // HAL-R024-S2-PUBLIC-PRODUCTION-ABSENT-NORMAL-ROLE-DISCRIMINATOR-01:
        // fixed source and comparator selected before execution. The original
        // quad remains unchanged; absence uses an actual normal-only capture,
        // and presence uses the existing B geometry with a real V2 normal role.
        use crate::three_d as api;
        let original_id = api::PbrOriginalIdentity3D {
            source: 97000,
            revision: 1,
            node: 0,
            mesh: 0,
            primitive: 0,
        };
        let positions = [
            [-1.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [-1.0, 1.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
        ];
        let uv = [
            [0.0, 0.0],
            [1.0, 0.0],
            [0.0, 1.0],
            [1.0, 0.0],
            [1.0, 1.0],
            [0.0, 1.0],
        ];
        let absent_geometry = context
            .admit_pbr_geometry(
                api::PbrGeometryDescriptor3D {
                    original: api::PbrOriginalGeometry3D {
                        identity: original_id,
                        vertices: (0..6)
                            .map(|j| api::PbrOriginalVertex3D {
                                position: positions[j],
                                normal: [0.8, 0.0, 0.6],
                                uv0: Some(uv[j]),
                                color: Some([255; 4]),
                            })
                            .collect(),
                        indices: GeometryIndices::Unindexed,
                        signed_tangents: Arc::from([[-0.6, 0.0, 0.8, 1.0]; 6]),
                        tangent_provenance: api::PbrTangentProvenance3D::Authored,
                    },
                    render: (0..6)
                        .map(|j| api::PbrVertex3D {
                            position: positions[j],
                            normal: [0.8, 0.0, 0.6],
                            uv0: uv[j],
                            color: [255; 4],
                            tangent: [-0.6, 0.0, 0.8, 1.0],
                        })
                        .collect(),
                    render_indices: GeometryIndices::Unindexed,
                    render_vertex_sources: Arc::from([0, 1, 2, 3, 4, 5]),
                    triangles: (0..2)
                        .map(|triangle| api::PbrTriangleCertificate3D {
                            original: original_id,
                            triangle,
                            certificate_identity: 98001 + triangle as u64,
                            certificate_revision: 1,
                            frame: api::PbrFrameCertificate3D::NormalOnly {
                                separator: [0.0, 0.0, 1.0],
                                lower: [0.5; 3],
                            },
                        })
                        .collect(),
                    mapped: false,
                    maximum_certificate_bytes: 65536,
                    maximum_verification_items: 1000,
                },
                None,
            )
            .unwrap();
        let mut role_images = [[0u8; 4]; 2];
        for (index, present) in [false, true].into_iter().enumerate() {
            let revision = 3 + index as u64;
            let p = 2.0 * 128.0 / 255.0 - 1.0f64;
            let predicted_n_dot_l = if present {
                (-0.8 + 0.6 * (0.6 + 0.8 * p)) / (p * p + 2.0).sqrt()
            } else {
                0.36
            };
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "PUBLIC PBR NORMAL ROLE PREDECLARED N{n} present={present}: original tilted quad/identity model; L[0,.8,.6] E1; observe=false; ideal_source_predicted_n_dot_l={predicted_n_dot_l}; target32x32 pixel(16,16); ABSENT normal-only red>=1/64/ImageRed>PRESENT, PRESENT V2[128,255,255,255] FP16/ImageRGB0; opaque alpha1/255\n",
            )).unwrap();
            let mut material =
                api::PbrMaterialDescriptor3D::new(98200, revision, api::PbrSamplingFamily3D::V2);
            material.base_rgba = [0.5, 0.5, 0.5, 1.0];
            material.metallic = 0.0;
            material.roughness = 1.0;
            material.normal_scale = 1.0;
            material.emissive_rgb = [0.0; 3];
            material.alpha_mode = api::PbrAlphaMode3D::Opaque;
            material.double_sided = false;
            assert!(material.roles.normal.is_none());
            assert!(!material.required.normal);
            if present {
                let pixel = [128, 255, 255, 255];
                let original: Arc<[u8]> = pixel.repeat(4).into();
                let mut bytes = original.to_vec();
                bytes.extend(pixel);
                let bytes: Arc<[u8]> = bytes.into();
                let input = Arc::new(api::PbrMipChainDescriptor3D {
                    role: api::PbrMipRole3D::Normal,
                    format: api::TextureFormat3D::Rgba8Unorm,
                    levels: Arc::from([
                        api::PbrMipLevel3D {
                            width: 2,
                            height: 2,
                            offset: 0,
                            bytes: 16,
                        },
                        api::PbrMipLevel3D {
                            width: 1,
                            height: 1,
                            offset: 16,
                            bytes: 4,
                        },
                    ]),
                    provenance: api::PbrMipProvenance3D {
                        image_identity: 98100,
                        content_revision: 1,
                        producer_identity: 98110,
                        producer_revision: 1,
                        generator_identity: 98111,
                        generator_revision: 1,
                        generator: api::PbrMipGenerator3D::RecursiveStoredAreaR028V1,
                        origin: api::PbrImageOrigin3D::TopLeft,
                        uv_set: 0,
                        work: 4,
                        error_bound: 0.5,
                        original,
                        derived: Arc::downgrade(&bytes),
                    },
                    texels: bytes,
                });
                let sampler = context
                    .admit_pbr_mip_sampler(
                        api::PbrMipSamplerDescriptor3D {
                            identity: 98120,
                            revision: 1,
                            image_identity: input.provenance.image_identity,
                            image_revision: 1,
                            u: api::SamplerAddressMode::ClampToEdge,
                            v: api::SamplerAddressMode::ClampToEdge,
                            mag: api::SamplerFilterMode::Linear,
                            min: api::PbrMipMin3D::LinearMipLinear,
                            extent: [2, 2],
                        },
                        None,
                    )
                    .unwrap();
                let texture = context.admit_pbr_mip_chain(input, None).unwrap();
                material.roles.normal = Some(api::PbrRoleBinding3D::V2 { texture, sampler });
            }
            assert_eq!(material.roles.normal.is_some(), present);
            let material = context.admit_pbr_material(material, None).unwrap();
            let snapshot = context
                .admit_pbr_snapshot(
                    StructuralRevision::new(revision),
                    vec![api::PbrDrawPacket3D {
                        geometry: if present {
                            geometry.clone()
                        } else {
                            absent_geometry.clone()
                        },
                        material,
                        raster: RasterMode::SingleSided,
                        stable_ordinal: 0,
                    }],
                )
                .unwrap();
            let model = context
                .admit_pbr_model(
                    &snapshot,
                    ModelRevision::new(revision),
                    vec![r024_identity()],
                )
                .unwrap();
            let direct = api::PbrDirectSource3D::capture(
                api::PbrDirectDescriptor3D {
                    identity: 98300,
                    revision,
                    meters_per_scene_unit: 1.0,
                    directional: Some(api::PbrDirectionalLight3D {
                        surface_to_source: [0.0, 0.8, 0.6],
                        irradiance: [1.0; 3],
                        shadow_far_m: 8.0,
                    }),
                    points: Arc::from([]),
                    spots: Arc::from([]),
                },
                &snapshot,
                &model,
            )
            .unwrap();
            // Same full ideal evaluator bound: r=1, E=1, emission/E/G=0.
            let source = context
                .admit_pbr_scene(api::PbrSceneDescriptor3D {
                    snapshot,
                    model,
                    hdr: api::PbrHdrSource3D {
                        identity: 98400,
                        revision,
                        exposure_ev: 0.0,
                        maximum_rgb: [4.0; 3],
                    },
                    samples: SampleCount3D::try_new(n).unwrap(),
                    direct: Some(direct),
                    indirect: None,
                })
                .unwrap();
            let rect = RectF::new(0.0, 0.0, 34.0, 34.0);
            let mut compositor = Compositor::new(rect);
            let surface = compositor.create_surface(0, rect, SceneKey::BASE);
            renderer
                .register_headless_render_target(surface, (34, 34), 1.0)
                .unwrap();
            let metrics = active_metrics_for_surface(surface, 32, 32, 1.0);
            let mut viewport = Viewport3D::new_pbr(
                context.clone(),
                source.clone(),
                Viewport3DViewRevision::new(1),
                r025_view(),
            )
            .unwrap();
            r024_prepare(&mut viewport, &metrics);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
                None,
                0,
            );
            let child = tree.add_child(root, Box::new(viewport), None, 0);
            tree.replace_widget_only(
                root,
                Box::new(
                    Panel::new(child)
                        .with_padding(0.0)
                        .with_background(crate::core::paint::Color::WHITE),
                ),
            );
            let frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
                &mut tree,
                root,
                Constraints::tight(Size::new(34.0, 34.0)),
                &Theme::default(),
                &mut FontManagerTextEngine::new(),
                &IconRegistry::new(&[]),
                CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(34, 34), 1.0).unwrap(),
            );
            let viewport = tree_viewport(&tree, child);
            assert!(viewport.material_observation_for_test(surface).is_none());
            let status = viewport.status_for(surface).unwrap();
            assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
            assert!(status.requested().is_none() && status.committed().is_none());
            let requested = status.pbr_requested().unwrap();
            let committed = status.pbr_committed().unwrap();
            assert!(requested.source().same_identity(&source));
            assert!(committed.source().same_identity(&source));
            assert_eq!(
                committed.structural_revision(),
                StructuralRevision::new(revision)
            );
            assert_eq!(committed.model_revision(), ModelRevision::new(revision));
            assert_eq!(committed.view(), r025_view());
            assert_eq!(committed.view_revision(), Viewport3DViewRevision::new(1));
            assert_eq!(committed.view_revision(), requested.view_revision());
            assert_eq!(committed.request_serial(), requested.request_serial());
            let request = committed.request_serial().value();
            assert!(request > 0);
            let key = committed.target_key();
            assert_eq!(key, requested.target_key());
            assert_eq!(key.surface_id(), surface);
            assert_eq!(key.physical_render_extent(), PhysicalExtent::new(32, 32));
            assert_eq!(key.color_format(), wgpu::TextureFormat::Rgba16Float);
            assert_eq!(key.sample_count().value(), n);
            let front = viewport.target_texture_id_for_test(surface).unwrap();
            let pixel = read_r027_fp16_at(viewport.hdr_front_for_test(surface), &gpu, 16, 16);
            let admission = viewport.custom_render_admission().unwrap();
            let mut bindings = CustomRenderPresentationBindings::default();
            bindings
                .publish_for_target(
                    surface,
                    admission.presentation_id(),
                    admission.presentation_binding(front),
                )
                .unwrap();
            let mut scene = SceneGraph::new();
            scene.root = frame.scene_root;
            let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
                &std::collections::HashMap::from([(surface, scene)]),
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut bindings.begin_materialization_for_test(0),
                |_| 1.0,
                0,
            ).expect("scene must satisfy DrawPlan Build admission");
            renderer.drain_pending_image_registrations();
            let compiled = renderer
                .compile_multi(&plan)
                .unwrap()
                .expect_ready("native Compile must be ready");
            let image = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "PUBLIC PBR NORMAL ROLE PRODUCTION device={} backend={:?} N{n} present={present}: observe=false original={original_id:?} structural/model/direct/HDRrev{revision} request{request} key={key:?} front#{front}; FP16(16,16)={pixel:?}; ordinary WHITE Image={image:?}\n",
                adapter.name, adapter.backend,
            )).unwrap();
            assert_eq!(
                pixel[3], 1.0,
                "covered opaque normal role N{n} present={present}"
            );
            assert_eq!(
                image[3], 255,
                "opaque ordinary Image N{n} present={present}"
            );
            if present {
                assert_eq!(pixel[..3], [0.0; 3], "present mapped N.L branch N{n}");
                assert_eq!(image[..3], [0; 3], "present mapped ordinary Image N{n}");
            } else {
                assert!(
                    pixel[0] >= 1.0 / 64.0,
                    "preselected absent normal response N{n}"
                );
            }
            assert_eq!(viewport.target_texture_id_for_test(surface), Some(front));
            assert_eq!(
                viewport
                    .status_for(surface)
                    .unwrap()
                    .pbr_committed()
                    .unwrap()
                    .request_serial()
                    .value(),
                request
            );
            role_images[index] = image;
            drop(compiled);
            drop(tree);
            drop(source);
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), (0, 0));
            let usage = context.resource_usage().unwrap();
            assert_eq!((usage.pending_requests, usage.pending_publications), (0, 0));
        }
        assert!(
            role_images[0][0] > role_images[1][0],
            "preselected absent/present ordinary Image separation N{n}: {role_images:?}"
        );
    }
}

#[test]
fn pbr_unlinked_material_source_rejects_domain_owner_before_mutation() {
    use crate::three_d::{
        DomainComposition3Descriptor, DomainContent3Descriptor, DomainContentId3,
        DomainContentPlacement3, DomainEmbedding3, DomainFrame3Descriptor, DomainState3Descriptor,
        DomainStateRevision3, LocalDomain3Descriptor, LocalDomainId3, LocalDomainKind3,
        PbrSourceError3D,
    };
    let renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("domain-writer boundary requires the actual Device");
    let context = Arc::new(Context3D::new(renderer.gpu_resources()).unwrap());
    let geometry = context.register_geometry(geometry(false)).unwrap();
    let appearance = context
        .register_appearance(
            AppearanceSourceDescriptor::try_new_with_mode(
                constant_source([1.0, 0.0, 0.0]),
                GeometrySemantics::NONE,
                AppearanceMode::Opaque,
            )
            .unwrap(),
        )
        .unwrap();
    let domain = LocalDomainId3::new(97600);
    let content = DomainContentId3::new(97601);
    let composition = context
        .admit_domain_composition(DomainComposition3Descriptor::new(
            StructuralRevision::new(1),
            vec![LocalDomain3Descriptor::new(
                domain,
                LocalDomainKind3::Spatial3,
                vec![DomainContent3Descriptor::new(
                    content,
                    vec![DrawPacketDescriptor::new(
                        geometry.handle().clone(),
                        appearance.handle().clone(),
                        RasterMode::SingleSided,
                        1,
                    )],
                )],
            )],
        ))
        .unwrap();
    let state = context
        .admit_domain_state(
            &composition,
            DomainState3Descriptor::new(
                domain,
                DomainStateRevision3::new(1),
                DomainEmbedding3::identity(),
                vec![(content, DomainContentPlacement3::identity())],
            ),
        )
        .unwrap();
    let frame = context
        .admit_domain_frame(
            &composition,
            DomainFrame3Descriptor::new(ModelRevision::new(1), vec![state]),
        )
        .unwrap();
    let mut viewport = Viewport3D::new_domain_composition(
        context.clone(),
        Viewport3DViewRevision::new(1),
        r025_view(),
        frame.clone(),
        SampleCount3D::ONE,
    )
    .unwrap();
    let metrics = active_metrics(97602, 32, 32, 1.0);
    viewport.prepare_custom_render(&metrics);
    let old = viewport.status_for(metrics.surface_id).unwrap().clone();
    assert_eq!(old.state(), Viewport3DLifecycleState::Committed);
    let source_geometry = consumer_pbr_geometry(&context);
    let source = consumer_pbr_source(&context, &source_geometry, 1, true, 1);
    let before = context.resource_usage().unwrap();
    let audit = custom_render_audit::snapshot();
    for _ in 0..2 {
        assert!(matches!(
            viewport
                .request_pbr_scene(source.clone(), Viewport3DViewRevision::new(1), r025_view(),),
            Err(PbrSourceError3D::Association(_))
        ));
    }
    let status = viewport.status_for(metrics.surface_id).unwrap();
    assert_eq!(status.state(), old.state());
    assert!(status.pbr_requested().is_none() && status.pbr_committed().is_none());
    assert_eq!(
        status.requested().unwrap().request_serial(),
        old.requested().unwrap().request_serial(),
    );
    assert_eq!(
        status.committed().unwrap().request_serial(),
        old.committed().unwrap().request_serial(),
    );
    assert!(
        status
            .committed()
            .unwrap()
            .snapshot()
            .same_identity(composition.render_snapshot())
    );
    assert!(
        viewport
            .current_prepared_target()
            .unwrap()
            .committed_domain_ray(domain, 0.5, 0.5)
            .unwrap()
            .is_some()
    );
    assert_eq!(context.resource_usage().unwrap(), before);
    assert_eq!(custom_render_audit::snapshot(), audit);
}

#[test]
fn r028_actual_1024_five_role_gradient8_source_stage_roi_and_fp16_n1_n4() {
    use super::three_d_context::r028_fixture as producer;
    use crate::three_d::mip_sampling::{MipMin3D, MipRole3D, SamplingFamily3D};
    use crate::three_d::{SamplerAddressMode::ClampToEdge, SamplerFilterMode::Linear};
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R028: real Device required");
    let gpu = renderer.gpu_resources();
    let adapter = renderer.headless_adapter_for_test();
    #[cfg(target_os = "macos")]
    assert_eq!(adapter.backend, wgpu::Backend::Metal);
    std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R028 actual {adapter:?}; wgpu25.0.2/Naga25.0.1; source ROI x/y8..24, linear error<=.03\n")).unwrap();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    let solid = |pixel: [u8; 4]| pixel.repeat(1024 * 1024);
    let chains = [
        producer::checker(MipRole3D::OpaqueBase, 1024, 28001),
        producer::produce(
            MipRole3D::Normal,
            1024,
            1024,
            solid([128, 128, 128, 255]),
            28002,
            1,
            true,
        ),
        producer::produce(
            MipRole3D::MetallicRoughness,
            1024,
            1024,
            solid([32, 128, 192, 64]),
            28003,
            1,
            true,
        ),
        producer::produce(
            MipRole3D::Occlusion,
            1024,
            1024,
            solid([191, 17, 61, 29]),
            28004,
            1,
            true,
        ),
        producer::checker(MipRole3D::Emissive, 1024, 28005),
    ];
    let resources = chains
        .into_iter()
        .enumerate()
        .map(|(i, t)| {
            r028_role(
                &context,
                t,
                28100 + i as u64,
                MipMin3D::LinearMipLinear,
                Linear,
                ClampToEdge,
                ClampToEdge,
            )
        })
        .collect::<Vec<_>>();
    for n in [1, 4] {
        let mut material = PbrMaterialSource3D::defaults(28000, 1);
        material.sampling = SamplingFamily3D::V2;
        material.emissive_rgb = [1.0; 3];
        material.occlusion_strength = 0.5;
        for i in 0..5 {
            material.roles[i] = Some(resources[i].0.clone());
        }
        let source = r024_source(
            &context,
            r028_quad([0.25; 2], [0.0; 2]),
            material,
            n,
            true,
            r024_identity(),
            1,
        );
        let mut viewport = r024_viewport(context.clone(), source, r024_view(2.0));
        let metrics = active_metrics(28000 + u64::from(n), 32, 32, 1.0);
        r024_prepare(&mut viewport, &metrics);
        let observations = r028_observations(&viewport, metrics.surface_id, &gpu);
        let expected = producer::decode(188);
        let mut max_error = 0.0f64;
        let mut max_area_error = 0.0f64;
        for y in 8..24 {
            for x in 8..24 {
                let o = observations[y * 32 + x];
                assert!(o.iter().flatten().all(|x| x.is_finite()));
                for c in 0..3 {
                    max_error = max_error.max((f64::from(o[6][c]) - expected).abs());
                    max_area_error = max_area_error.max((f64::from(o[6][c]) - 0.5).abs());
                }
                assert_eq!(o[6][3], 1.0);
                assert!((o[7][0] - 192.0 / 255.0).abs() < 0.0001);
                assert!((o[7][1] - 128.0 / 255.0).abs() < 0.0001);
                assert!((o[7][2] - (1.0 + 0.5 * (191.0 / 255.0 - 1.0))).abs() < 0.0001);
                for (a, b) in o[9].into_iter().zip([1.0 / 128.0, 0.0, 0.0, 1.0 / 128.0]) {
                    assert!(
                        (a - b).abs() < 0.00001,
                        "actual pre-discard derivatives {:?}",
                        o[9]
                    );
                }
                assert!(o[10][2] > 0.0 && (o[10][2] - 1.0 / 255.0).abs() < 0.000001);
            }
        }
        assert!(
            max_error <= 0.03,
            "N{n} source-stage max linear error {max_error}"
        );
        assert!(
            max_area_error <= 0.03,
            "N{n} independent checker area-reference error {max_area_error}"
        );
        let pixel = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        assert_eq!(pixel[3], 1.0);
        for c in 0..3 {
            assert!((f64::from(pixel[c]) - expected / (1.0 + expected)).abs() < 0.001);
        }
        assert!(context.resource_usage().unwrap().resident_texture_bytes >= 27_962_020);
        std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R028 N{n} real gradient8 source error={max_error}, rawBase={:?}, MR/AO={:?}, dq={:?}, FP16={pixel:?}; five chains27962020B\n",observations[16*32+16][6],observations[16*32+16][7],observations[16*32+16][9])).unwrap();
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
    }
}

#[test]
fn r028_actual_nonconstant_multiscale_production_fragment_integer_fractional_gradients_n1_n4() {
    use super::three_d_context::r028_fixture as p;
    use crate::three_d::mip_sampling::*;
    use crate::three_d::{SamplerAddressMode::ClampToEdge, SamplerFilterMode::Linear};
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R028: actual nonconstant fragment Device required");
    let gpu = renderer.gpu_resources();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    let base = p::multiscale();
    let emission = p::produce(
        MipRole3D::Emissive,
        1024,
        1024,
        base.provenance.original.to_vec(),
        28950,
        1,
        true,
    );
    assert_eq!(
        base.texels, emission.texels,
        "the two independently role-qualified producer outputs are byte-equal here"
    );
    let policy = p::sampler(
        &base,
        28951,
        MipMin3D::LinearMipLinear,
        Linear,
        ClampToEdge,
        ClampToEdge,
    );
    let b = r028_role(
        &context,
        base.clone(),
        28951,
        MipMin3D::LinearMipLinear,
        Linear,
        ClampToEdge,
        ClampToEdge,
    );
    let e = r028_role(
        &context,
        emission,
        28952,
        MipMin3D::LinearMipLinear,
        Linear,
        ClampToEdge,
        ClampToEdge,
    );
    // Predeclared physical ROI4..28, source-linear tolerance.01. These are
    // actual dpdx/dpdy in sample_surface, not fixed gradients in a probe shader.
    let mut maximum_error = 0.0f64;
    for n in [1, 4] {
        for lambda in [0.0f32, 1.0, 2.0, 3.0, 3.35, 4.6, 7.0, 8.25] {
            let step = 2.0f32.powf(lambda) / 1024.0;
            let span = 32.0 * step;
            let mut material = PbrMaterialSource3D::defaults(28953, 1);
            material.sampling = SamplingFamily3D::V2;
            material.emissive_rgb = [1.0; 3];
            material.roles[0] = Some(b.0.clone());
            material.roles[4] = Some(e.0.clone());
            let source = r024_source(
                &context,
                r028_quad([span; 2], [101.0 / 1024.0, 307.0 / 1024.0]),
                material,
                n,
                true,
                r024_identity(),
                1,
            );
            let mut viewport = r024_viewport(context.clone(), source, r024_view(2.0));
            let metrics = active_metrics(28950 + u64::from(n), 32, 32, 1.0);
            r024_prepare(&mut viewport, &metrics);
            let values = r028_observations(&viewport, metrics.surface_id, &gpu);
            for y in 4..28 {
                for x in 4..28 {
                    let o = values[y * 32 + x];
                    for (a, b) in o[9].into_iter().zip([step, 0.0, 0.0, step]) {
                        assert!(
                            (a - b).abs() < 0.00001,
                            "source footprint{lambda} actual{:?}",
                            o[9]
                        );
                    }
                    let uv = [o[10][0], o[10][1]];
                    let expected =
                        super::three_d_raster::r028_reference_sample(&base, policy, uv, lambda);
                    for c in 0..3 {
                        let error = (f64::from(o[6][c]) - expected[c]).abs();
                        maximum_error = maximum_error.max(error);
                        assert!(
                            error <= 0.01,
                            "real material N{n} lambda{lambda}, ({x},{y}) {uv:?}: raw{:?}, reference{expected:?}",
                            o[6]
                        );
                    }
                }
            }
            let o = values[16 * 32 + 16];
            let final_pixel = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
            for c in 0..3 {
                assert!((final_pixel[c] - o[6][c] / (1.0 + o[6][c])).abs() < 0.0015);
            }
            assert_eq!(final_pixel[3], 1.0);
            std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R028 actual production sample_surface N{n} lambda{lambda}: dxdy={:?}, rawBase={:?}, FP16={final_pixel:?}\n",o[9],o[6])).unwrap();
            viewport.on_unmount();
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
        }
    }
    std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R028 nonconstant production fragment N1/N4 integer/fractional LOD max source-linear error={maximum_error}\n")).unwrap();
}

/// Independent R028 §12.2 reference: integrate piecewise-constant ORIGINAL
/// sRGB texel cells in linear f64. No mip bytes, mip producer, GPU observations,
/// point quadrature, or material/tone operations enter this reference.
struct R028OriginalAreaReference {
    linear: Vec<[f64; 3]>,
}

impl R028OriginalAreaReference {
    fn new(original_rgba: &[u8]) -> Self {
        assert_eq!(original_rgba.len(), 1024 * 1024 * 4);
        let decode = |byte: u8| {
            let encoded = f64::from(byte) / 255.0;
            if encoded <= 0.04045 {
                encoded / 12.92
            } else {
                ((encoded + 0.055) / 1.055).powf(2.4)
            }
        };
        let linear = original_rgba
            .chunks_exact(4)
            .map(|rgba| {
                assert_eq!(rgba[3], 255);
                [decode(rgba[0]), decode(rgba[1]), decode(rgba[2])]
            })
            .collect();
        Self { linear }
    }

    fn rectangle(&self, bounds: [f64; 4]) -> [f64; 3] {
        let [u0, v0, u1, v1] = bounds;
        assert!(
            bounds
                .into_iter()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
        );
        assert!(u0 < u1 && v0 < v1);
        let [x0, y0, x1, y1] = bounds.map(|v| v * 1024.0);
        let mut integral = [0.0; 3];
        for y in y0.floor() as usize..y1.ceil() as usize {
            let height = y1.min((y + 1) as f64) - y0.max(y as f64);
            for x in x0.floor() as usize..x1.ceil() as usize {
                let width = x1.min((x + 1) as f64) - x0.max(x as f64);
                let area = width * height;
                for (sum, value) in integral.iter_mut().zip(self.linear[y * 1024 + x]) {
                    *sum += area * value;
                }
            }
        }
        integral.map(|sum| sum / ((x1 - x0) * (y1 - y0)))
    }

    fn sixteen_subareas(&self, center: [f64; 2], step: f64) -> [f64; 3] {
        let lower = center.map(|v| v - step / 2.0);
        let mut mean = [0.0; 3];
        for b in 0..4 {
            for a in 0..4 {
                let value = self.rectangle([
                    lower[0] + f64::from(a) * step / 4.0,
                    lower[1] + f64::from(b) * step / 4.0,
                    lower[0] + f64::from(a + 1) * step / 4.0,
                    lower[1] + f64::from(b + 1) * step / 4.0,
                ]);
                for c in 0..3 {
                    mean[c] += value[c] / 16.0;
                }
            }
        }
        let direct = self.rectangle([
            lower[0],
            lower[1],
            center[0] + step / 2.0,
            center[1] + step / 2.0,
        ]);
        for c in 0..3 {
            assert!(
                (mean[c] - direct[c]).abs() <= 1e-9,
                "invalid independent area reference: sixteen={mean:?}, direct={direct:?}"
            );
        }
        mean
    }
}

#[test]
fn r028_actual_120_frame_multiscale_temporal_reprojected_area_reference_n1_n4() {
    use super::three_d_context::r028_fixture as producer;
    use crate::three_d::mip_sampling::{MipMin3D, SamplingFamily3D};
    use crate::three_d::{SamplerAddressMode::ClampToEdge, SamplerFilterMode::Linear};

    // Frozen before execution by HAL-R028-Q12_2-TEMPORAL-120-FRAME-AREA-CONFORMANCE-01:
    // f=0..119; lambda=8f/119; p=2^lambda; step=p/1024; 32² retained target;
    // original quad/camera; ROI x,y=14..=17; sixteen equal-area subrectangles;
    // original linear source-cell integration; 1920 errors/N; nearest-rank
    // p95 at one-based1824; threshold.05. Nothing depends on measured output.
    const FRAMES: usize = 120;
    const PIXELS_PER_FRAME: usize = 16;
    const P95_INDEX: usize = 1823;
    const LIMIT: f64 = 0.05;
    let fingerprint = |bytes: &[u8]| {
        bytes.iter().fold(0xcbf29ce484222325u64, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        })
    };
    let chain = producer::multiscale();
    assert_eq!(chain.levels.len(), 11);
    assert_eq!(chain.texels.len(), 5_592_404);
    assert_eq!(chain.provenance.image_identity, 28011);
    assert_eq!(chain.provenance.content_revision, 1);
    let original = chain.provenance.original.clone();
    let original_fingerprint = fingerprint(&original);
    let chain_fingerprint = fingerprint(&chain.texels);
    let reference = R028OriginalAreaReference::new(&original);
    // Validate fractional boundaries independently of the sixteen-subarea sum.
    let cell = reference.rectangle([
        101.0 / 1024.0,
        307.0 / 1024.0,
        102.0 / 1024.0,
        308.0 / 1024.0,
    ]);
    assert_eq!(cell, reference.linear[307 * 1024 + 101]);
    let fractional = reference.rectangle([
        101.25 / 1024.0,
        307.25 / 1024.0,
        102.25 / 1024.0,
        308.25 / 1024.0,
    ]);
    for c in 0..3 {
        let independently_weighted = 0.5625 * reference.linear[307 * 1024 + 101][c]
            + 0.1875 * reference.linear[307 * 1024 + 102][c]
            + 0.1875 * reference.linear[308 * 1024 + 101][c]
            + 0.0625 * reference.linear[308 * 1024 + 102][c];
        assert!((fractional[c] - independently_weighted).abs() <= 1e-12);
    }
    let mut results = Vec::new();
    for n in [1, 4] {
        let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
            .expect("UNVERIFIED R028 §12.2: real retained-target Device required");
        let adapter = renderer.headless_adapter_for_test();
        assert_eq!(
            adapter.backend,
            wgpu::Backend::Metal,
            "this evidence unit requires Metal"
        );
        assert_eq!(
            adapter.name, "Apple M4 Max",
            "this evidence unit requires the selected adapter"
        );
        let gpu = renderer.gpu_resources();
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let role = r028_role(
            &context,
            chain.clone(),
            29101,
            MipMin3D::LinearMipLinear,
            Linear,
            ClampToEdge,
            ClampToEdge,
        );
        assert!(Arc::ptr_eq(&role.1.source.provenance.original, &original));
        assert!(Arc::ptr_eq(&role.1.source.texels, &chain.texels));
        let mut material = PbrMaterialSource3D::defaults(29102, 1);
        material.sampling = SamplingFamily3D::V2;
        material.roles[0] = Some(role.0.clone());
        let first_step = 1.0f32 / 1024.0;
        let mut source = r024_source(
            &context,
            r028_quad([32.0 * first_step; 2], [0.5 - 16.0 * first_step; 2]),
            material,
            n,
            true,
            r024_identity(),
            1,
        );
        let mut viewport = r024_viewport(context.clone(), source.clone(), r024_view(2.0));
        let metrics = active_metrics(29100 + u64::from(n), 32, 32, 1.0);
        let mut target_id = None;
        let mut previous_request = 0;
        let mut resident_bytes = None;
        let mut errors = Vec::with_capacity(FRAMES * PIXELS_PER_FRAME);
        let mut previous_footprint = 0.0;
        let mut footprint_range = [f64::INFINITY, f64::NEG_INFINITY];
        let mut lod_range = [f64::INFINITY, f64::NEG_INFINITY];
        let mut maximum_uv_delta = 0.0f64;
        let mut maximum_gradient_delta = 0.0f64;
        let mut first_raw = None;
        let mut nonconstant = false;
        let mut crossed = [false; 8];
        std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
            "R028 Q12.2 PREDECLARED N{n} {adapter:?}; wgpu25.0.2/Naga25.0.1; 120frames/ROI14..=17/16subareas/rank1824/limit.05; image28011r1 producer{}r{} generator{}r{}; original_FNV1a64={original_fingerprint:016x}; chain_FNV1a64={chain_fingerprint:016x}; chain5592404B/11levels; LinearMipLinear/Linear/ClampToEdge/anisotropy1\n",
            chain.provenance.producer_identity, chain.provenance.producer_revision,
            chain.provenance.generator_identity, chain.provenance.generator_revision,
        )).unwrap();
        for f in 0..FRAMES {
            let lambda = 8.0 * f as f64 / 119.0;
            let nominal_footprint = 2.0f64.powf(lambda);
            let step = nominal_footprint / 1024.0;
            if f != 0 {
                let previous = source.clone();
                let MaterialPacketSource3D::PbrMaterial {
                    geometry,
                    material,
                    raster,
                    stable_ordinal,
                } = &previous.snapshot.source_packets()[0]
                else {
                    panic!("wrong measured packet")
                };
                let geometry = context
                    .register_pbr_geometry(
                        PbrGeometrySource3D::try_new(
                            r028_quad([(32.0 * step) as f32; 2], [(0.5 - 16.0 * step) as f32; 2]),
                            GeometryIndices::Unindexed,
                        )
                        .unwrap(),
                        Some(geometry),
                    )
                    .unwrap();
                let revision = f as u64 + 1;
                let snapshot = context
                    .admit_material_snapshot(
                        StructuralRevision::new(revision),
                        vec![MaterialPacketSource3D::PbrMaterial {
                            geometry,
                            material: material.clone(),
                            raster: *raster,
                            stable_ordinal: *stable_ordinal,
                        }],
                    )
                    .unwrap();
                let model = context
                    .admit_material_model(
                        snapshot.clone(),
                        ModelRevision::new(revision),
                        vec![r024_identity()],
                    )
                    .unwrap();
                source = Arc::new(MaterialSceneSource3D {
                    snapshot,
                    model,
                    hdr: crate::three_d::hdr::HdrSource3D {
                        revision,
                        ..previous.hdr.clone()
                    },
                    samples: n,
                    direct: None,
                    indirect: None,
                    observe: true,
                });
                assert!(
                    viewport
                        .set_material_source_for_test(
                            source.clone(),
                            Viewport3DViewRevision::new(1),
                            r024_view(2.0),
                        )
                        .unwrap()
                );
                assert!(
                    Arc::ptr_eq(
                        viewport
                            .committed_material_source_for_test(metrics.surface_id)
                            .unwrap(),
                        &previous,
                    ),
                    "request must not relabel the previous front before publication"
                );
                assert_eq!(viewport.hdr_swaps_for_test(metrics.surface_id), f as u64);
            }
            r024_prepare(&mut viewport, &metrics);
            renderer.drain_pending_image_registrations();
            assert!(Arc::ptr_eq(
                viewport
                    .committed_material_source_for_test(metrics.surface_id)
                    .unwrap(),
                &source,
            ));
            assert_eq!(source.hdr.revision, f as u64 + 1);
            assert_eq!(
                viewport.hdr_swaps_for_test(metrics.surface_id),
                f as u64 + 1
            );
            let request = viewport
                .status_for(metrics.surface_id)
                .unwrap()
                .committed_material()
                .unwrap()
                .request_serial()
                .value();
            assert!(request > previous_request);
            previous_request = request;
            let id = viewport.target_texture_id_for_test(metrics.surface_id);
            if let Some(original_id) = target_id {
                assert_eq!(id, original_id);
            } else {
                target_id = Some(id);
            }
            let usage = context.resource_usage().unwrap();
            if let Some(bytes) = resident_bytes {
                assert_eq!(usage.resident_texture_bytes, bytes);
            } else {
                resident_bytes = Some(usage.resident_texture_bytes);
            }
            let values = r028_observations(&viewport, metrics.surface_id, &gpu);
            assert_eq!(values.len(), 32 * 32);
            let mut frame_error = 0.0f64;
            let mut frame_footprints = [f64::INFINITY, f64::NEG_INFINITY];
            let mut frame_lods = [f64::INFINITY, f64::NEG_INFINITY];
            let mut covered = 0;
            for y in 14..=17 {
                for x in 14..=17 {
                    let o = values[y * 32 + x];
                    assert!(
                        o.iter().flatten().all(|value| value.is_finite()),
                        "N{n} frame{f} ({x},{y}) nonfinite observation"
                    );
                    assert_eq!(
                        (o[5][3], o[6][3], o[10][3]),
                        (1.0, 1.0, 1.0),
                        "missing/uncovered source-stage observation N{n} frame{f} ({x},{y})"
                    );
                    let center = [
                        0.5 + (x as f64 + 0.5 - 16.0) * step,
                        0.5 + (y as f64 + 0.5 - 16.0) * step,
                    ];
                    for (observed, expected) in o[10][..2].iter().zip(center) {
                        let delta = (f64::from(*observed) - expected).abs();
                        maximum_uv_delta = maximum_uv_delta.max(delta);
                        assert!(
                            delta <= 1e-5,
                            "N{n} frame{f} ({x},{y}) UV mismatch {:?} vs{center:?}",
                            o[10]
                        );
                    }
                    for (observed, expected) in o[9].into_iter().zip([step, 0.0, 0.0, step]) {
                        let delta = (f64::from(observed) - expected).abs();
                        maximum_gradient_delta = maximum_gradient_delta.max(delta);
                        assert!(
                            delta <= 1e-5,
                            "N{n} frame{f} derivative mismatch {:?} vs step{step}",
                            o[9]
                        );
                    }
                    let dx = f64::from(o[9][0]).hypot(f64::from(o[9][1]));
                    let dy = f64::from(o[9][2]).hypot(f64::from(o[9][3]));
                    let footprint = 1024.0 * dx.max(dy);
                    assert!(footprint.is_finite() && footprint > 0.0);
                    let lod = footprint.log2();
                    frame_footprints[0] = frame_footprints[0].min(footprint);
                    frame_footprints[1] = frame_footprints[1].max(footprint);
                    frame_lods[0] = frame_lods[0].min(lod);
                    frame_lods[1] = frame_lods[1].max(lod);
                    let expected = reference.sixteen_subareas(center, step);
                    let mut error = 0.0f64;
                    for c in 0..3 {
                        assert!((0.0..=1.0).contains(&o[6][c]));
                        error = error.max((f64::from(o[6][c]) - expected[c]).abs());
                    }
                    errors.push(error);
                    frame_error = frame_error.max(error);
                    covered += 1;
                }
            }
            assert_eq!(covered, PIXELS_PER_FRAME);
            assert_eq!(errors.len(), (f + 1) * PIXELS_PER_FRAME);
            assert!(
                frame_footprints[0] > previous_footprint,
                "nonmonotone observed sweep at N{n} frame{f}"
            );
            previous_footprint = frame_footprints[1];
            for (i, observed) in crossed.iter_mut().enumerate() {
                *observed |= frame_lods[0] >= (i + 1) as f64;
            }
            footprint_range[0] = footprint_range[0].min(frame_footprints[0]);
            footprint_range[1] = footprint_range[1].max(frame_footprints[1]);
            lod_range[0] = lod_range[0].min(frame_lods[0]);
            lod_range[1] = lod_range[1].max(frame_lods[1]);
            let raw = values[16 * 32 + 16][6];
            // Compare the SAME pixel across frames, not different ROI pixels
            // within one frame, to require a genuine temporal value change.
            let raw_rgb = [raw[0], raw[1], raw[2]];
            if let Some(first) = first_raw {
                nonconstant |= raw_rgb != first;
            } else {
                first_raw = Some(raw_rgb);
            }
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "R028 Q12.2 N{n} f={f:03} hdr={} request={request} covered={covered}/16 lambda={lambda:.9} measured_p={frame_footprints:.12?} measured_lod={frame_lods:.12?} dxdy={:?} uv={:?} raw={raw:?} max_error={frame_error:.12}\n",
                source.hdr.revision, values[16 * 32 + 16][9], values[16 * 32 + 16][10],
            )).unwrap();
        }
        assert_eq!(errors.len(), 1920);
        assert!(
            crossed.into_iter().all(|value| value),
            "missing observed mip boundary"
        );
        assert!(nonconstant, "constant/fixed-value temporal surrogate");
        assert_eq!(fingerprint(&original), original_fingerprint);
        assert_eq!(fingerprint(&chain.texels), chain_fingerprint);
        assert!(Arc::ptr_eq(&role.1.source.provenance.original, &original));
        assert!(Arc::ptr_eq(&role.1.source.texels, &chain.texels));
        let above_limit = errors.iter().filter(|error| **error > LIMIT).count();
        errors.sort_by(f64::total_cmp);
        let p95 = errors[P95_INDEX];
        let maximum = errors[errors.len() - 1];
        let fp16 = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        assert_eq!(
            fp16,
            [0.0, 0.0, 0.0, 1.0],
            "base-only material has no invented illumination"
        );
        std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
            "R028 Q12.2 RESULT N{n}: frames=120 pixels={} rank=1824 p95={p95:.12} max={maximum:.12} above_limit={above_limit} footprint={footprint_range:.12?} lod={lod_range:.12?} max_uv_delta={maximum_uv_delta:.12} max_gradient_delta={maximum_gradient_delta:.12} nonconstant={nonconstant} target={target_id:?} resident_texture_bytes={resident_bytes:?} FP16={fp16:?} outcome={}\n",
            errors.len(), if p95 <= LIMIT { "PASS" } else { "FAIL" },
        )).unwrap();
        results.push((n, p95, maximum));
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
    }
    assert!(
        results.iter().all(|(_, p95, _)| *p95 <= LIMIT),
        "R028 §12.2 measured FAIL (no source/ROI/reference/sampler change permitted): {results:?}"
    );
}

fn r028_presence_material(context: &Context3D) -> PbrMaterialSource3D {
    use super::three_d_context::r028_fixture as producer;
    use crate::three_d::mip_sampling::{MipMin3D, MipRole3D, SamplingFamily3D};
    use crate::three_d::{SamplerAddressMode::ClampToEdge, SamplerFilterMode::Linear};
    let mut material = PbrMaterialSource3D::defaults(28800, 1);
    material.sampling = SamplingFamily3D::V2;
    material.base_rgba = [0.5, 0.5, 0.5, 1.0];
    material.metallic = 0.0;
    material.normal_scale = 0.0;
    material.emissive_rgb = [0.125; 3];
    let roles = [
        MipRole3D::OpaqueBase,
        MipRole3D::Normal,
        MipRole3D::MetallicRoughness,
        MipRole3D::Occlusion,
        MipRole3D::Emissive,
    ];
    let resources = roles
        .into_iter()
        .enumerate()
        .map(|(i, r)| {
            let p = if r == MipRole3D::Normal {
                [128, 128, 255, 255]
            } else {
                [255; 4]
            };
            r028_role(
                context,
                producer::produce(r, 2, 2, p.repeat(4), 28810 + i as u64, 1, true),
                28820 + i as u64,
                MipMin3D::LinearMipLinear,
                Linear,
                ClampToEdge,
                ClampToEdge,
            )
        })
        .collect::<Vec<_>>();
    for i in 0..5 {
        material.roles[i] = Some(resources[i].0.clone());
    }
    material
}

fn r028_presence_scene(context: &Context3D, n: u32, bits: u8) -> Arc<MaterialSceneSource3D> {
    let material = r028_presence_material(context);
    let mut scene = r024_source(
        context,
        r028_quad([1.0; 2], [0.0; 2]),
        material,
        n,
        false,
        r024_identity(),
        1,
    );
    let s = Arc::get_mut(&mut scene).unwrap();
    // Same whole-domain fixture bound as the accepted R026 source: r=1,
    // directional E<=1, emission=1/8, E<=3pi/4, spec<=3/4,
    // WORLD G<=27/32; the conservative mechanical response is below64.
    s.hdr.maximum_rgb = [64.0; 3];
    if bits & 1 != 0 {
        s.direct = Some(Arc::new(crate::three_d::direct_shadow::DirectSource3D {
            identity: 28830,
            revision: 1,
            meters_per_scene_unit: 1.0,
            directional: Some(crate::three_d::direct_shadow::Directional3D {
                surface_to_source: [0.0, 0.0, 1.0],
                irradiance: [1.0; 3],
                shadow_far_m: 8.0,
            }),
            points: Arc::from([]),
            spots: Arc::from([]),
            snapshot: s.snapshot.clone(),
            model: s.model.clone(),
        }));
    }
    if bits & 6 != 0 {
        let e = (bits & 2 != 0).then(|| {
            r026_fixture::environment(context, 28840, glam::DVec3::X, 0.0, [0.25, 0.5, 0.75])
        });
        s.indirect = Some(r026_fixture::attach(context, s, e, bits & 4 != 0, 1));
    }
    scene
}

#[test]
fn r028_actual_eight_de_g_v2_production_profiles_n1_n4_and_ordinary_white_image() {
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R028: actual Device required");
    let gpu = renderer.gpu_resources();
    let adapter = renderer.headless_adapter_for_test().clone();
    for n in [1, 4] {
        for bits in 0..8 {
            let baseline_context = Arc::new(Context3D::new(gpu.clone()).unwrap());
            let baseline_source = r026_fixture::scene(&baseline_context, n, bits);
            let mut baseline = r024_viewport(baseline_context, baseline_source, r025_view());
            let metrics = active_metrics(28800 + u64::from(bits), 32, 32, 1.0);
            r024_prepare(&mut baseline, &metrics);
            let v1_pixel = read_r027_fp16(baseline.hdr_front_for_test(metrics.surface_id), &gpu);
            baseline.on_unmount();
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            drop(baseline);
            let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
            let source = r028_presence_scene(&context, n, bits);
            source.validate(&context).unwrap();
            let viewport = r024_viewport(context.clone(), source.clone(), r025_view());
            let rect = RectF::new(0.0, 0.0, 34.0, 34.0);
            let mut compositor = Compositor::new(rect);
            let surface = compositor.create_surface(0, rect, SceneKey::BASE);
            renderer
                .register_headless_render_target(surface, (34, 34), 1.0)
                .unwrap();
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
                None,
                0,
            );
            let child = tree.add_child(root, Box::new(viewport), None, 0);
            tree.replace_widget_only(
                root,
                Box::new(
                    Panel::new(child)
                        .with_padding(0.0)
                        .with_background(crate::core::paint::Color::WHITE),
                ),
            );
            let frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
                &mut tree,
                root,
                Constraints::tight(Size::new(34.0, 34.0)),
                &Theme::default(),
                &mut FontManagerTextEngine::new(),
                &IconRegistry::new(&[]),
                CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(34, 34), 1.0).unwrap(),
            );
            let viewport = tree_viewport(&tree, child);
            assert_eq!(
                viewport.status_for(surface).unwrap().state(),
                Viewport3DLifecycleState::Committed,
                "V2 bits{bits} N{n}: {:?}",
                viewport.material_failure_for_test(surface)
            );
            assert!(
                viewport.material_observation_for_test(surface).is_none(),
                "production entry must produce actual output"
            );
            assert!(Arc::ptr_eq(
                &viewport
                    .committed_material_source_for_test(surface)
                    .unwrap(),
                &source
            ));
            let pixel = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
            for c in 0..4 {
                assert!(
                    (pixel[c] - v1_pixel[c]).abs() < 0.001,
                    "same evaluator V1{v1_pixel:?}/V2{pixel:?}"
                );
            }
            let admission = viewport.custom_render_admission().unwrap();
            let mut bindings = CustomRenderPresentationBindings::default();
            bindings
                .publish_for_target(
                    surface,
                    admission.presentation_id(),
                    admission.presentation_binding(
                        viewport.target_texture_id_for_test(surface).unwrap(),
                    ),
                )
                .unwrap();
            let mut scene = SceneGraph::new();
            scene.root = frame.scene_root;
            let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
                &std::collections::HashMap::from([(surface, scene)]),
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut bindings.begin_materialization_for_test(0),
                |_| 1.0,
                0,
            ).expect("scene must satisfy DrawPlan Build admission");
            renderer.drain_pending_image_registrations();
            let compiled = renderer
                .compile_multi(&plan)
                .unwrap()
                .expect_ready("native Compile must be ready");
            let image = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
            for c in 0..3 {
                let linear = super::three_d_context::r028_fixture::decode(image[c]);
                assert!(
                    (linear - f64::from(pixel[c])).abs() < 0.02,
                    "V2 {bits:03b} N{n} FP16{pixel:?} Image{image:?}"
                );
            }
            assert_eq!(image[3], 255);
            std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R028 {adapter:?} V2 DEG={bits:03b} N{n}: V1={v1_pixel:?} FP16={pixel:?} WHITE Image={image:?}\n")).unwrap();
            drop(compiled);
            drop(tree);
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), (0, 0));
        }
    }
}

#[test]
fn r028_actual_retained_chain_capacity_failure_preserves_old_front_and_warm_no_work() {
    use super::three_d_context::r028_fixture as p;
    use crate::three_d::mip_sampling::*;
    use crate::three_d::{SamplerAddressMode::ClampToEdge, SamplerFilterMode::Linear};
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R028: actual retirement Device required");
    let gpu = renderer.gpu_resources();
    let mut policy = PolicyLimits3D::conservative();
    policy.max_resident_texture_bytes = 400;
    let context = Arc::new(Context3D::with_policy(gpu.clone(), policy).unwrap());
    let resource = r028_role(
        &context,
        p::produce(
            MipRole3D::Emissive,
            4,
            4,
            [255, 0, 0, 255].repeat(16),
            28901,
            1,
            true,
        ),
        28902,
        MipMin3D::LinearMipLinear,
        Linear,
        ClampToEdge,
        ClampToEdge,
    );
    let mut material = PbrMaterialSource3D::defaults(28900, 1);
    material.sampling = SamplingFamily3D::V2;
    material.emissive_rgb = [1.0; 3];
    material.roles[4] = Some(resource.0.clone());
    let source = r024_source(
        &context,
        r028_quad([1.0; 2], [0.0; 2]),
        material,
        4,
        false,
        r024_identity(),
        1,
    );
    assert_eq!(
        context.resource_usage().unwrap().resident_texture_bytes,
        0,
        "source admission cannot allocate V2 GPU content"
    );
    let mut viewport = r024_viewport(context.clone(), source.clone(), r024_view(2.0));
    let metrics = active_metrics(28900, 32, 32, 1.0);
    r024_prepare(&mut viewport, &metrics);
    renderer.drain_pending_image_registrations();
    let first = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
    assert_eq!(first, [0.5, 0.0, 0.0, 1.0]);
    let usage = context.resource_usage().unwrap();
    assert_eq!(
        usage.resident_texture_bytes, 104,
        "84B old chain +20B actual material/default raster content"
    );
    let swaps = viewport.hdr_swaps_for_test(metrics.surface_id);
    let id = viewport.target_texture_id_for_test(metrics.surface_id);
    let audit = custom_render_audit::events();
    let events = viewport_audit::snapshot();
    r024_prepare(&mut viewport, &metrics);
    assert_eq!(context.resource_usage().unwrap(), usage);
    assert_eq!(viewport.hdr_swaps_for_test(metrics.surface_id), swaps);
    assert_eq!(custom_render_audit::events(), audit);
    assert_eq!(viewport_audit::snapshot(), events);
    let PbrRoleBinding3D::V2 {
        texture: old_texture,
        sampler: old_sampler,
    } = &resource.0
    else {
        panic!()
    };
    let next_chain = p::produce(
        MipRole3D::Emissive,
        8,
        8,
        [0, 255, 0, 255].repeat(64),
        28901,
        2,
        true,
    );
    let mut next_sampler = p::sampler(
        &next_chain,
        28902,
        MipMin3D::LinearMipLinear,
        Linear,
        ClampToEdge,
        ClampToEdge,
    );
    next_sampler.revision = 2;
    let texture = context
        .register_mip_chain(next_chain, Some(old_texture))
        .unwrap();
    let sampler = context
        .register_mip_sampler(next_sampler, Some(old_sampler))
        .unwrap();
    let mut material = PbrMaterialSource3D::defaults(28903, 1);
    material.sampling = SamplingFamily3D::V2;
    material.emissive_rgb = [1.0; 3];
    material.roles[4] = Some(PbrRoleBinding3D::V2 { texture, sampler });
    let next = r024_source(
        &context,
        r028_quad([1.0; 2], [0.0; 2]),
        material,
        4,
        false,
        r024_identity(),
        2,
    );
    viewport
        .set_material_source_for_test(next, Viewport3DViewRevision::new(1), r024_view(2.0))
        .unwrap();
    viewport.prepare_custom_render(&metrics);
    assert!(matches!(
        viewport.material_failure_for_test(metrics.surface_id),
        Some(crate::three_d::pbr::PbrError3D::Context(
            Context3DError::PolicyBudgetExceeded {
                budget: PolicyBudget3D::ResidentTextureBytes,
                requested: 444,
                maximum: 400
            }
        ))
    ));
    assert_eq!(
        viewport.status_for(metrics.surface_id).unwrap().state(),
        Viewport3DLifecycleState::FailedWithLastGood
    );
    assert_eq!(viewport.hdr_swaps_for_test(metrics.surface_id), swaps);
    assert_eq!(viewport.target_texture_id_for_test(metrics.surface_id), id);
    assert!(Arc::ptr_eq(
        viewport
            .committed_material_source_for_test(metrics.surface_id)
            .unwrap(),
        &source
    ));
    assert_eq!(
        first,
        read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu)
    );
    assert_eq!(
        context.resource_usage().unwrap().resident_texture_bytes,
        104
    );
    viewport.on_unmount();
    renderer.drain_pending_image_registrations();
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    assert_eq!(context.target_charges_for_test(), (0, 0));
    assert_eq!(
        context.resource_usage().unwrap().resident_texture_bytes,
        20,
        "old V2 generation releases only after real last-use completion"
    );
}

#[test]
fn r028_actual_mask_derivatives_precede_discard_and_helper_lanes_n1_n4() {
    use super::three_d_context::r028_fixture as p;
    use crate::three_d::mip_sampling::*;
    use crate::three_d::{SamplerAddressMode::ClampToEdge, SamplerFilterMode::Linear};
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R028: actual Mask Device required");
    let gpu = renderer.gpu_resources();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    // Source edge at496: level5 texel15 stores A128. Thus the even x14
    // invocation discards beside the surviving odd x15 invocation in its quad.
    let raw = (0..1024 * 1024)
        .flat_map(|i| {
            if i % 1024 < 496 {
                [0, 255, 0, 0]
            } else {
                [255, 0, 0, 255]
            }
        })
        .collect();
    let chain = p::produce(MipRole3D::MaskBase, 1024, 1024, raw, 28910, 1, true);
    let policy = p::sampler(
        &chain,
        28911,
        MipMin3D::LinearMipLinear,
        Linear,
        ClampToEdge,
        ClampToEdge,
    );
    let resource = r028_role(
        &context,
        chain.clone(),
        28911,
        MipMin3D::LinearMipLinear,
        Linear,
        ClampToEdge,
        ClampToEdge,
    );
    for n in [1, 4] {
        let mut material = PbrMaterialSource3D::defaults(28912, 1);
        material.sampling = SamplingFamily3D::V2;
        material.alpha_mode = PbrAlphaMode3D::Mask;
        material.cutoff = 0.5;
        material.emissive_rgb = [0.25, 0.5, 0.75];
        material.roles[0] = Some(resource.0.clone());
        let source = r024_source(
            &context,
            r028_quad([1.0; 2], [0.0; 2]),
            material,
            n,
            true,
            r024_identity(),
            1,
        );
        let mut viewport = r024_viewport(context.clone(), source, r024_view(2.0));
        let metrics = active_metrics(28910 + u64::from(n), 32, 32, 1.0);
        r024_prepare(&mut viewport, &metrics);
        let values = r028_observations(&viewport, metrics.surface_id, &gpu);
        for y in 8..24 {
            for x in 8..24 {
                let uv = [(x as f32 + 0.5) / 32.0, (y as f32 + 0.5) / 32.0];
                let expected =
                    super::three_d_raster::r028_reference_sample(&chain, policy, uv, 5.0);
                let covered = expected[3] >= 0.5;
                let o = values[y * 32 + x];
                if covered {
                    for c in 0..4 {
                        assert!((f64::from(o[6][c]) - expected[c]).abs() < 0.01);
                    }
                    for (a, b) in o[9].into_iter().zip([1.0 / 32.0, 0.0, 0.0, 1.0 / 32.0]) {
                        assert!((a - b).abs() < 0.00001);
                    }
                } else {
                    assert_eq!(o, [[0.0; 4]; 11]);
                }
            }
        }
        assert_eq!(
            read_r027_fp16_at(
                viewport.hdr_front_for_test(metrics.surface_id),
                &gpu,
                14,
                16
            ),
            [0.0; 4]
        );
        let surviving = read_r027_fp16_at(
            viewport.hdr_front_for_test(metrics.surface_id),
            &gpu,
            15,
            16,
        );
        assert_eq!(surviving[3], 1.0);
        assert!((surviving[0] - 0.2).abs() < 0.001);
        assert_eq!(
            values[16 * 32 + 15][6][1],
            0.0,
            "transparent green cannot contaminate straight Mask RGB"
        );

        // HAL-R028-S2-MASK-HELPER-EDGE-ORDINARY-IMAGE-PRODUCTION-01:
        // preserve the source-stage observer assertions above, then reuse its
        // exact immutable source capture with observation disabled. These final
        // FP16/Image samples do not directly measure helper-lane execution.
        let adapter = renderer.headless_adapter_for_test().clone();
        assert_eq!(adapter.backend, wgpu::Backend::Metal);
        assert_eq!(adapter.name, "Apple M4 Max");
        let old_status = viewport.status_for(metrics.surface_id).unwrap();
        let old_committed = old_status.committed_material().unwrap();
        let observed_source = old_committed.source().clone();
        let old_serial = old_committed.request_serial().value();
        let structural_revision = old_committed.structural_revision();
        let model_revision = old_committed.model_revision();
        let key = old_committed.target_key();
        let view = old_committed.view();
        let view_revision = old_committed.view_revision();
        assert!(observed_source.observe);
        let production_source = Arc::new(MaterialSceneSource3D {
            snapshot: observed_source.snapshot.clone(),
            model: observed_source.model.clone(),
            hdr: crate::three_d::hdr::HdrSource3D {
                identity: observed_source.hdr.identity,
                revision: observed_source.hdr.revision.checked_add(1).unwrap(),
                exposure_ev: observed_source.hdr.exposure_ev,
                maximum_rgb: observed_source.hdr.maximum_rgb,
            },
            samples: observed_source.samples,
            direct: observed_source.direct.clone(),
            observe: false,
            indirect: observed_source.indirect.clone(),
        });
        assert!(Arc::ptr_eq(
            &production_source.snapshot,
            &observed_source.snapshot
        ));
        assert!(Arc::ptr_eq(
            &production_source.model,
            &observed_source.model
        ));
        assert!(!production_source.observe);
        std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
            "R028 MASK PRODUCTION PREDECLARED {adapter:?} N{n}: SAME snapshot/model/material/1024-square MaskBase chain/LinearMipLinear Clamp/cutoff.5/view32; observe=false HDR#{} rev{}; FP16(14,16)=RGBA0/ImageWHITE, FP16(15,16) alpha1/red(.199,.201), Image alpha255/red(0,255)/distinct from WHITE; independent emission[.25,.5,.75] unchanged, final green/blue are not asserted zero; source-stage green0 remains separate; WHITE tint/background at exact texel-center UVs\n",
            production_source.hdr.identity, production_source.hdr.revision,
        )).unwrap();
        assert!(
            viewport
                .set_material_source_for_test(production_source.clone(), view_revision, view)
                .unwrap()
        );
        r024_prepare(&mut viewport, &metrics);
        assert!(
            viewport
                .material_observation_for_test(metrics.surface_id)
                .is_none()
        );
        let status = viewport.status_for(metrics.surface_id).unwrap();
        assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
        let requested = status.requested_material().unwrap();
        let committed = status.committed_material().unwrap();
        assert!(Arc::ptr_eq(requested.source(), &production_source));
        assert!(Arc::ptr_eq(committed.source(), &production_source));
        assert_eq!(committed.structural_revision(), structural_revision);
        assert_eq!(committed.model_revision(), model_revision);
        assert_eq!(committed.view(), view);
        assert_eq!(committed.view_revision(), view_revision);
        assert_eq!(committed.target_key(), key);
        assert_eq!(requested.target_key(), key);
        assert_eq!(key.surface_id(), metrics.surface_id);
        assert_eq!(key.physical_render_extent(), PhysicalExtent::new(32, 32));
        assert_eq!(key.color_format(), wgpu::TextureFormat::Rgba16Float);
        assert_eq!(key.sample_count().value(), n);
        let serial = committed.request_serial().value();
        assert_eq!(serial, old_serial.checked_add(1).unwrap());
        assert_eq!(requested.request_serial(), committed.request_serial());
        let front = viewport
            .target_texture_id_for_test(metrics.surface_id)
            .unwrap();
        let discarded = read_r027_fp16_at(
            viewport.hdr_front_for_test(metrics.surface_id),
            &gpu,
            14,
            16,
        );
        let surviving = read_r027_fp16_at(
            viewport.hdr_front_for_test(metrics.surface_id),
            &gpu,
            15,
            16,
        );
        renderer.drain_pending_image_registrations();
        let discarded_image = renderer.render_registered_image_pixel_for_test(
            front,
            [14.5 / 32.0, 16.5 / 32.0],
            [1.0; 4],
            wgpu::Color::WHITE,
        );
        let surviving_image = renderer.render_registered_image_pixel_for_test(
            front,
            [15.5 / 32.0, 16.5 / 32.0],
            [1.0; 4],
            wgpu::Color::WHITE,
        );
        std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
            "R028 MASK PRODUCTION device={} backend={:?} N{n}: observe=false SAME snapshot/model {structural_revision:?}/{model_revision:?} HDR#{} rev{} request{serial} key={key:?} front#{front}; x14 FP16={discarded:?}/WHITE Image={discarded_image:?}; x15 FP16={surviving:?}/WHITE Image={surviving_image:?}\n",
            adapter.name, adapter.backend, production_source.hdr.identity, production_source.hdr.revision,
        )).unwrap();
        assert_eq!(discarded, [0.0; 4]);
        assert_eq!(surviving[3], 1.0);
        assert!(surviving[0] > 0.199 && surviving[0] < 0.201);
        assert_eq!(discarded_image, [255; 4]);
        assert_eq!(surviving_image[3], 255);
        assert!(surviving_image[0] > 0 && surviving_image[0] < 255);
        assert_ne!(surviving_image, discarded_image);
        assert_eq!(
            viewport.target_texture_id_for_test(metrics.surface_id),
            Some(front)
        );
        assert_eq!(
            viewport
                .status_for(metrics.surface_id)
                .unwrap()
                .committed_material()
                .unwrap()
                .request_serial()
                .value(),
            serial,
        );
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
        let usage = context.resource_usage().unwrap();
        assert_eq!((usage.pending_requests, usage.pending_publications), (0, 0));
    }
}

#[test]
fn r028_actual_zero_large_uv_prewrite_refusal_and_target_sample_resize_absence_n1_n4() {
    use super::three_d_context::r028_fixture as p;
    use crate::three_d::mip_sampling::*;
    use crate::three_d::{SamplerAddressMode::Repeat, SamplerFilterMode::Linear};
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R028: actual numeric/target Device required");
    let adapter = renderer.headless_adapter_for_test().clone();
    let gpu = renderer.gpu_resources();
    let successor = |context: &Context3D,
                     old: &MaterialSceneSource3D,
                     vertices: Vec<PbrVertexSource3D>,
                     placement: ModelPlacement3,
                     revision: u64| {
        let packets = old.snapshot.source_packets();
        let MaterialPacketSource3D::PbrMaterial {
            geometry,
            material,
            raster,
            stable_ordinal,
        } = &packets[0]
        else {
            panic!()
        };
        let geometry = context
            .register_pbr_geometry(
                PbrGeometrySource3D::try_new(vertices, GeometryIndices::Unindexed).unwrap(),
                Some(geometry),
            )
            .unwrap();
        let snapshot = context
            .admit_material_snapshot(
                StructuralRevision::new(revision),
                vec![MaterialPacketSource3D::PbrMaterial {
                    geometry,
                    material: material.clone(),
                    raster: *raster,
                    stable_ordinal: *stable_ordinal,
                }],
            )
            .unwrap();
        let model = context
            .admit_material_model(
                snapshot.clone(),
                ModelRevision::new(revision),
                vec![placement],
            )
            .unwrap();
        Arc::new(MaterialSceneSource3D {
            snapshot,
            model,
            hdr: crate::three_d::hdr::HdrSource3D {
                revision,
                ..old.hdr.clone()
            },
            samples: old.samples,
            direct: None,
            indirect: None,
            observe: true,
        })
    };
    for n in [1, 4] {
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let resource = r028_role(
            &context,
            p::produce(
                MipRole3D::Emissive,
                2,
                2,
                [64, 128, 192, 255].repeat(4),
                28930,
                1,
                true,
            ),
            28931,
            MipMin3D::LinearMipLinear,
            Linear,
            Repeat,
            Repeat,
        );
        let mut material = PbrMaterialSource3D::defaults(28932, 1);
        material.sampling = SamplingFamily3D::V2;
        material.emissive_rgb = [1.0; 3];
        material.roles[4] = Some(resource.0.clone());
        let zero = r024_source(
            &context,
            r028_quad([0.0; 2], [0.0; 2]),
            material,
            n,
            true,
            r024_identity(),
            1,
        );
        let mut viewport = r024_viewport(context.clone(), zero.clone(), r024_view(2.0));
        let metrics = active_metrics(28930 + u64::from(n), 32, 32, 1.0);
        let mut inactive = metrics.clone();
        inactive.activity = CustomRenderActivity::Inactive;
        let usage = context.resource_usage().unwrap();
        let audit = crate::three_d::audit::snapshot();
        viewport.prepare_custom_render(&inactive);
        assert_eq!(context.resource_usage().unwrap(), usage);
        assert_eq!(crate::three_d::audit::snapshot(), audit);
        assert_eq!(context.target_charges_for_test(), (0, 0));
        r024_prepare(&mut viewport, &metrics);
        let o = r028_observations(&viewport, metrics.surface_id, &gpu);
        assert_eq!(o[16 * 32 + 16][9], [0.0; 4]);
        let initial = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        for (c, byte) in [64, 128, 192].into_iter().enumerate() {
            let v = p::decode(byte);
            assert!((f64::from(initial[c]) - v / (1.0 + v)).abs() < 0.001);
        }
        let large = successor(
            &context,
            &zero,
            r028_quad([4096.0; 2], [0.0; 2]),
            r024_identity(),
            2,
        );
        viewport
            .set_material_source_for_test(
                large.clone(),
                Viewport3DViewRevision::new(1),
                r024_view(2.0),
            )
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        let o = r028_observations(&viewport, metrics.surface_id, &gpu);
        assert_eq!(o[16 * 32 + 16][9], [128.0, 0.0, 0.0, 128.0]);
        assert_eq!(
            read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu),
            initial
        );
        let texture_id = viewport.target_texture_id_for_test(metrics.surface_id);
        let mut next = r026_fixture::successor(&large, 3);
        next.samples = if n == 1 { 4 } else { 1 };
        next.observe = true;
        let next = Arc::new(next);
        viewport
            .set_material_source_for_test(
                next.clone(),
                Viewport3DViewRevision::new(1),
                r024_view(2.0),
            )
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        assert_ne!(
            viewport.target_texture_id_for_test(metrics.surface_id),
            texture_id,
            "sample incompatibility must mint a target-specific identity"
        );
        let texture_id = viewport.target_texture_id_for_test(metrics.surface_id);
        let resized = active_metrics(28930 + u64::from(n), 16, 16, 1.0);
        r024_prepare(&mut viewport, &resized);
        assert_ne!(
            viewport.target_texture_id_for_test(metrics.surface_id),
            texture_id
        );
        assert_eq!(viewport.hdr_front_for_test(metrics.surface_id).width(), 16);
        assert_eq!(
            read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu),
            initial
        );
        let values = r028_observations(&viewport, metrics.surface_id, &gpu);
        assert_eq!(values[8 * 16 + 8][9], [256.0, 0.0, 0.0, 256.0]);
        let before = crate::three_d::audit::snapshot();
        let usage = context.resource_usage().unwrap();
        r024_prepare(&mut viewport, &resized);
        assert_eq!(crate::three_d::audit::snapshot(), before);
        assert_eq!(context.resource_usage().unwrap(), usage);
        // The former vertex*model overflow control predicted GPU arithmetic.
        // Current admission instead checks actual submitted host data. Rebase to
        // this finite camera: the required object translation cannot fit f32.
        let invalid_origin = WorldPoint3::try_new(f64::MAX / 4.0, 0.0, 2.0).unwrap();
        let expected: crate::three_d::pbr::PbrError3D = r024_identity()
            .checked_transform(invalid_origin)
            .unwrap_err()
            .into();
        let invalid_view = ViewDescriptor3::new(
            RigidPose3::new(invalid_origin, Orientation3::identity()),
            r024_view(2.0).projection(),
        );
        let last_good_id = viewport
            .target_texture_id_for_test(metrics.surface_id)
            .unwrap();
        renderer.drain_pending_image_registrations();
        let last_good_image = renderer.render_registered_image_pixel_for_test(
            last_good_id,
            [0.5; 2],
            [1.0; 4],
            wgpu::Color::TRANSPARENT,
        );
        viewport
            .set_material_source_for_test(next.clone(), Viewport3DViewRevision::new(2), invalid_view)
            .unwrap();
        let before = crate::three_d::audit::snapshot();
        let swaps = viewport.hdr_swaps_for_test(metrics.surface_id);
        viewport.prepare_custom_render(&resized);
        let failure = viewport
            .material_failure_for_test(metrics.surface_id)
            .expect("actual host object-translation packing failure");
        assert_eq!(failure, &expected);
        assert_eq!(
            viewport.pbr_failure(metrics.surface_id),
            Some(crate::three_d::PbrSourceError3D::from(failure.clone()))
        );
        assert_eq!(
            viewport.status_for(metrics.surface_id).unwrap().state(),
            Viewport3DLifecycleState::FailedWithLastGood
        );
        assert_eq!(crate::three_d::audit::snapshot().encodes, before.encodes);
        assert_eq!(viewport.hdr_swaps_for_test(metrics.surface_id), swaps);
        assert!(Arc::ptr_eq(
            viewport
                .committed_material_source_for_test(metrics.surface_id)
                .unwrap(),
            &next
        ));
        assert_eq!(
            read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu),
            initial
        );
        assert_eq!(
            viewport.target_texture_id_for_test(metrics.surface_id),
            Some(last_good_id)
        );
        renderer.drain_pending_image_registrations();
        assert_eq!(
            renderer.render_registered_image_pixel_for_test(
                last_good_id,
                [0.5; 2],
                [1.0; 4],
                wgpu::Color::TRANSPARENT,
            ),
            last_good_image,
            "the actual ordinary Image must retain the complete last-good front"
        );
        for value in [f32::NAN, f32::INFINITY] {
            assert!(crate::three_d::TextureCoordinate2::try_new(value, 0.0).is_err());
        }
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
        std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
            "R028 viewport host prewrite/last-good: {adapter:?}; initialN{n} failedTargetN{} at16x16; finite camera requires unrepresentable actual packed object translation; exact {expected:?}; no new encode/HDR swap; retained exact prior source Image#{last_good_id} RGBA8={last_good_image:?} FP16={initial:?}; zero/4096 UV, sample/resize/inactive/retirement checks passed; no original Vera GPU claim\n",
            next.samples,
        )).unwrap();
    }
}

/// Test-owned producer, deliberately separate from runtime source validation.
/// The original HDR field is a+b*dot(axis, direction). Diffuse convolution is
/// analytic; the normalized GGX prefilter is evaluated by finite quadrature.
/// LUT coefficients integrate the SAME regularized Smith/Schlick reference.
/// This is a bounded analytical fixture, not an imported-asset producer claim.
pub(super) mod r026_fixture {
    use super::*;
    use crate::three_d::indirect::*;
    use std::sync::OnceLock;

    pub fn successor(s: &MaterialSceneSource3D, revision: u64) -> MaterialSceneSource3D {
        let mut hdr = s.hdr.clone();
        hdr.revision = revision;
        MaterialSceneSource3D {
            snapshot: s.snapshot.clone(),
            model: s.model.clone(),
            hdr,
            samples: s.samples,
            direct: s.direct.clone(),
            indirect: s.indirect.clone(),
            observe: false,
        }
    }

    pub fn half_down(x: f64) -> u16 {
        assert!(x.is_finite() && (0.0..=65504.0).contains(&x));
        let b = (x as f32).to_bits();
        let exp = ((b >> 23) & 255) as i32 - 127 + 15;
        let mut h = if exp <= 0 {
            if exp < -10 {
                0
            } else {
                (((b & 0x7fffff) | 0x800000) >> (14 - exp)) as u16
            }
        } else {
            ((exp as u16) << 10) | ((b & 0x7fffff) >> 13) as u16
        };
        if f64::from(decode_half(h)) > x {
            h -= 1;
        }
        h
    }
    pub fn evidence(id: u64, derivation: SourceDerivation3D, work: u64) -> Arc<ProducerEvidence3D> {
        Arc::new(ProducerEvidence3D {
            original_identity: id,
            original_revision: 1,
            producer_identity: 26001,
            producer_revision: 1,
            evidence_identity: id,
            world_identity: 26,
            original_handedness: Some(OriginalHandedness3D::Right),
            handedness_correction: None,
            original_to_world: Some(Orientation3::identity()),
            integration_work: work,
            // Deliberately loose: exact source/reference coefficients both lie
            // in [0,1]; no convergence difference is mislabeled a strict error.
            // Pixel-level tolerances below use the actual quantized assets.
            absolute_error_bound: 1.0,
            derivation: Arc::new(derivation),
        })
    }
    pub fn cube_direction(face: usize, x: u32, y: u32, n: u32) -> glam::DVec3 {
        let u = 2.0 * (f64::from(x) + 0.5) / f64::from(n) - 1.0;
        let v = 2.0 * (f64::from(y) + 0.5) / f64::from(n) - 1.0;
        glam::DVec3::from_array(match face {
            0 => [1.0, -v, -u],
            1 => [-1.0, -v, u],
            2 => [u, 1.0, v],
            3 => [u, -1.0, -v],
            4 => [u, -v, 1.0],
            5 => [-u, -v, -1.0],
            _ => panic!(),
        })
        .normalize()
    }
    fn lut_value(nv: f64, r: f64, samples: u32) -> [f64; 2] {
        let r = r.max(0.045);
        let a2 = r.powi(4);
        let vx = (1.0 - nv * nv).sqrt();
        let mut ab = [0.0; 2];
        for i in 0..samples {
            let u = (f64::from(i) + 0.5) / f64::from(samples);
            let v = f64::from(i.reverse_bits()) / 4294967296.0;
            let nh = ((1.0 - v) / (1.0 + (a2 - 1.0) * v)).sqrt();
            let vh = vx * (1.0 - nh * nh).sqrt() * (std::f64::consts::TAU * u).cos() + nv * nh;
            let nl = 2.0 * vh * nh - nv;
            if nl > 0.0 && vh > 0.0 {
                let g1 = |x: f64| 2.0 * x / (x + (a2 + (1.0 - a2) * x * x).sqrt());
                let weight = g1(nl) * g1(nv) * vh / (nh * nv);
                let fc = (1.0 - vh.clamp(0.0, 1.0)).powi(5);
                ab[0] += (1.0 - fc) * weight / f64::from(samples);
                ab[1] += fc * weight / f64::from(samples);
            }
        }
        // Producer numerical approximation: project a quadrature overshoot
        // onto the energy simplex before downward binary16 quantization.
        // This records an approximation to the reference, never a runtime fix.
        let sum = ab[0] + ab[1];
        if sum > 1.0 {
            ab[0] /= sum;
            ab[1] /= sum;
        }
        ab
    }
    fn lut() -> Arc<[u16]> {
        static VALUE: OnceLock<Arc<[u16]>> = OnceLock::new();
        VALUE
            .get_or_init(|| {
                let mut bits = Vec::with_capacity(128 * 128 * 2);
                for y in 0..128 {
                    for x in 0..128 {
                        let ab =
                            lut_value((x as f64 + 0.5) / 128.0, (y as f64 + 0.5) / 128.0, 1024);
                        bits.extend(ab.map(half_down));
                    }
                }
                // Independent smooth endpoint integral: at nv=r=1 the reference
                // total is 1-ln(2), not an arbitrary hand-authored A/B pair.
                let edge = lut_value(1.0, 1.0, 16384);
                assert!((edge[0] + edge[1] - (1.0 - 2.0f64.ln())).abs() < 0.0001);
                bits.into()
            })
            .clone()
    }
    pub fn assets(axis: glam::DVec3, b: f64, a: [f64; 3]) -> [Arc<[u16]>; 3] {
        let mut diffuse = Vec::with_capacity(32 * 32 * 6 * 4);
        for face in 0..6 {
            for y in 0..32 {
                for x in 0..32 {
                    let d = cube_direction(face, x, y, 32);
                    for c in 0..3 {
                        diffuse.push(half_down(
                            std::f64::consts::PI * a[c]
                                + 2.0 * std::f64::consts::PI / 3.0 * b * axis.dot(d),
                        ));
                    }
                    diffuse.push(0); // E alpha is deliberately nonsemantic.
                }
            }
        }
        let mut spec = Vec::with_capacity(128 * 128 * 48 * 4);
        for level in 0..8 {
            let r = 0.045 + 0.955 * level as f64 / 7.0;
            let a2 = r.powi(4);
            let mut numerator = 0.0;
            let mut denominator = 0.0;
            for i in 0..16384 {
                let u = (i as f64 + 0.5) / 16384.0;
                let q = (1.0 - u) / (1.0 + (a2 - 1.0) * u);
                let nl = 2.0 * q - 1.0;
                if nl > 0.0 {
                    numerator += nl * nl;
                    denominator += nl;
                }
            }
            let mu = numerator / denominator;
            if level == 7 {
                assert!((mu - 2.0 / 3.0).abs() < 0.0001);
            }
            for face in 0..6 {
                for y in 0..128 {
                    for x in 0..128 {
                        let d = cube_direction(face, x, y, 128);
                        for c in 0..3 {
                            spec.push(half_down(a[c] + mu * b * axis.dot(d)));
                        }
                        spec.push(0);
                    }
                }
            }
        }
        [diffuse.into(), spec.into(), lut()]
    }
    pub fn environment(
        context: &Context3D,
        id: u64,
        axis: glam::DVec3,
        b: f64,
        a: [f64; 3],
    ) -> Arc<EnvironmentSource3D> {
        environment_mapped(context, id, axis, b, a, Orientation3::identity())
    }
    pub fn environment_mapped(
        context: &Context3D,
        id: u64,
        axis: glam::DVec3,
        b: f64,
        a: [f64; 3],
        mapping: Orientation3,
    ) -> Arc<EnvironmentSource3D> {
        let q = glam::DQuat::from_xyzw(
            f64::from(mapping.x()),
            f64::from(mapping.y()),
            f64::from(mapping.z()),
            f64::from(mapping.w()),
        )
        .normalize();
        let assets = assets(q * axis, b, a);
        let derivation = SourceDerivation3D::Environment {
            method: Arc::from(
                "analytic linear WORLD HDR; exact cosine diffuse; normalized GGX quadrature 16384; regularized Smith/Schlick split-sum 1024 Hammersley; downward binary16",
            ),
            original_field: vec![a[0], a[1], a[2], b, axis.x, axis.y, axis.z].into(),
            reference_observations: vec![
                std::f64::consts::PI,
                2.0 / 3.0,
                1.0 - 2.0f64.ln(),
                1024.0,
                16384.0,
            ]
            .into(),
            derived: assets.each_ref().map(Arc::downgrade),
        };
        let mut evidence = evidence(id, derivation, 128 * 128 * 1024 + 8 * 16384);
        Arc::get_mut(&mut evidence).unwrap().original_to_world = Some(mapping);
        let mut handles = Vec::new();
        for (role, bits) in [
            EnvironmentRole3D::Diffuse,
            EnvironmentRole3D::Specular,
            EnvironmentRole3D::BrdfLut,
        ]
        .into_iter()
        .zip(assets)
        {
            handles.push(Some(
                context
                    .register_environment_asset(
                        id + role as u64,
                        1,
                        role,
                        evidence.clone(),
                        bits,
                        None,
                    )
                    .unwrap(),
            ));
        }
        let sampler = context
            .register_sampler(crate::three_d::Sampler3D::LINEAR_CLAMP)
            .unwrap();
        Arc::new(
            EnvironmentSource3D::from_handles(
                context,
                evidence,
                handles.try_into().ok().unwrap(),
                Some(sampler.handle().clone()),
            )
            .unwrap(),
        )
    }
    pub fn attach(
        context: &Context3D,
        scene: &MaterialSceneSource3D,
        environment: Option<Arc<EnvironmentSource3D>>,
        g: bool,
        revision: u64,
    ) -> Arc<IndirectSource3D> {
        let gi = if g {
            Some(scene.snapshot.source_packets().iter().enumerate().map(|(index,p)| {
            let MaterialPacketSource3D::PbrMaterial{stable_ordinal:ordinal,..}=p else{return None;};
            // Two explicitly specified patches: T=[[0,1/4],[1/4,0]].
            // Independent emitted L0=(a,2a), then L1=(a/2,a/4),
            // L2=(a/16,a/8). Store receiver patch0's L1+L2, not L0.
            let first=std::array::from_fn(|l|[0.5*(l+1+index) as f64/4.0;3]);
            let second=std::array::from_fn(|l|[0.0625*(l+1+index) as f64/4.0;3]);
            for l in 0..6 {let a=(l+1+index)as f64/4.0;
                let t=|v:[f64;2]|[v[1]/4.0,v[0]/4.0];
                let l1=t([a,2.0*a]);let l2=t(l1);
                assert_eq!(first[l],[l1[0];3]);assert_eq!(second[l],[l2[0];3]);
            }
            let lobes=std::array::from_fn(|l|std::array::from_fn(|c|(first[l][c]+second[l][c])as f32));
            let evidence=evidence(29000+index as u64,SourceDerivation3D::StaticTransport {
                method:Arc::from("two unit-area mutually visible diffuse patches, rho*formfactor=1/4; finite two-application analytical transport, six WORLD original directions"),
                original_transport_field:vec![0.0,0.25,0.25,0.0,0.25,0.5,0.75,1.0,1.25,1.5,2.0].into(),first,second,
            },12);
            let handle=context.register_gi_source(GiSource3D {
                identity:30000+index as u64,revision,packet:*ordinal,patch:index as u64+1,evidence,
                dependencies:GiDependencies3D{snapshot:scene.snapshot.clone(),model:scene.model.clone(),direct:scene.direct.clone(),environment:environment.clone(),visibility_revision:1},
                transport_source:1,first_transport:2,second_transport:3,lobes,
            },None).unwrap();
            Some(context.lease_gi_source(&handle).unwrap())
        }).collect::<Vec<_>>().into())
        } else {
            None
        };
        Arc::new(IndirectSource3D {
            identity: 26000,
            revision,
            world_identity: 26,
            environment,
            gi,
            visibility_revision: 1,
        })
    }
    pub fn scene(context: &Context3D, n: u32, bits: u8) -> Arc<MaterialSceneSource3D> {
        let mut material = PbrMaterialSource3D::defaults(26, 1);
        material.base_rgba = [0.5, 0.5, 0.5, 1.0];
        material.metallic = 0.0;
        material.emissive_rgb = [0.125; 3];
        let mut scene = r024_source(
            context,
            super::super::three_d_geometry::r024_vertices(),
            material,
            n,
            false,
            r024_identity(),
            1,
        );
        let s = Arc::get_mut(&mut scene).unwrap();
        // Whole-domain certificate, not sampled pixels: r=1 response*cos<=2,
        // directional E<=1; emission<=1/8; E diffuse<=3pi/4,
        // spec<=3/4, each G lobe<=27/32. Even the looser mechanical
        // f32 component bound is <10, with ample representational slack to64.
        s.hdr.maximum_rgb = [64.0; 3];
        if bits & 1 != 0 {
            s.direct = Some(Arc::new(crate::three_d::direct_shadow::DirectSource3D {
                identity: 7026,
                revision: 1,
                meters_per_scene_unit: 1.0,
                directional: Some(crate::three_d::direct_shadow::Directional3D {
                    surface_to_source: [0.0, 0.0, 1.0],
                    irradiance: [1.0; 3],
                    shadow_far_m: 8.0,
                }),
                points: Arc::from([]),
                spots: Arc::from([]),
                snapshot: s.snapshot.clone(),
                model: s.model.clone(),
            }));
        }
        if bits & 6 != 0 {
            let e = (bits & 2 != 0)
                .then(|| environment(context, 26100, glam::DVec3::X, 0.0, [0.25, 0.5, 0.75]));
            s.indirect = Some(attach(context, s, e, bits & 4 != 0, 1));
        }
        scene
    }
}

#[test]
fn pbr_unlinked_material_source_all_eight_presence_rows_n1_n4() {
    use crate::three_d as api;
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("public eight-row proof requires real Metal");
    let adapter = renderer.headless_adapter_for_test().clone();
    assert_eq!(adapter.backend, wgpu::Backend::Metal);
    assert_eq!(adapter.name, "Apple M4 Max");
    let gpu = renderer.gpu_resources();
    let evidence = |id| api::PbrProducerEvidence3D {
        original_identity: id,
        original_revision: 1,
        producer_identity: 98000,
        producer_revision: 1,
        evidence_identity: id,
        world_identity: 26,
        original_handedness: Some(api::PbrOriginalHandedness3D::Right),
        handedness_correction: None,
        original_to_world: Some(Orientation3::identity()),
        integration_work: 16384,
        absolute_error_bound: 1.0,
    };
    for n in [1, 4] {
        for bits in 0..8u8 {
            let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
            let geometry = consumer_pbr_geometry(&context);
            let seed = consumer_pbr_source(&context, &geometry, n, false, 1);
            let snapshot = seed.snapshot();
            let model = seed.model();
            let direct = if bits & 1 != 0 { seed.direct() } else { None };
            let environment = if bits & 2 != 0 {
                // Existing independently source-tested analytic field L(w)=a+.125X,
                // cosine/GGX preintegration and numerical LUT; no invented assets.
                let assets = r026_fixture::assets(glam::DVec3::X, 0.125, [0.25, 0.5, 0.75]);
                let input = api::PbrEnvironmentInput3D::capture(
                    evidence(98100),
                    Arc::from(
                        "analytic L(w)=a+.125X; existing source-tested cosine/GGX integrations",
                    ),
                    Arc::from([0.25, 0.5, 0.75, 0.125, 1.0, 0.0, 0.0]),
                    Arc::from([2.0 / 3.0, 1.0 - 2.0f64.ln()]),
                    assets,
                );
                let mut handles = Vec::new();
                for (j, role) in [
                    api::PbrEnvironmentRole3D::Diffuse,
                    api::PbrEnvironmentRole3D::Specular,
                    api::PbrEnvironmentRole3D::BrdfLut,
                ]
                .into_iter()
                .enumerate()
                {
                    handles.push(
                        context
                            .admit_pbr_environment_asset(&input, 98110 + j as u64, 1, role, None)
                            .unwrap(),
                    );
                }
                let sampler = context
                    .register_sampler(api::Sampler3D::LINEAR_CLAMP)
                    .unwrap();
                assert!(
                    context
                        .admit_pbr_environment(
                            &input,
                            [Some(handles[0].clone()), None, Some(handles[2].clone())],
                            Some(sampler.handle().clone())
                        )
                        .is_err()
                );
                Some(
                    context
                        .admit_pbr_environment(
                            &input,
                            std::array::from_fn(|j| Some(handles[j].clone())),
                            Some(sampler.handle().clone()),
                        )
                        .unwrap(),
                )
            } else {
                None
            };
            let gi = if bits & 4 != 0 {
                // Six finite independent WORLD patches share the stated toy operator
                // T(x)=x/4: exactly L1=T(L0), L2=T(L1), storedG=L1+L2 (no L0).
                let l0 = [1.0f64, 0.5, 0.25];
                let first = [l0.map(|v| v / 4.0); 6];
                let second = first.map(|v| v.map(|v| v / 4.0));
                let lobes = std::array::from_fn(|j| {
                    std::array::from_fn(|k| (first[j][k] + second[j][k]) as f32)
                });
                let input = api::PbrTransportInput3D::capture(
                    evidence(98200),
                    Arc::from("finite six-WORLD-lobe toy T(x)=x/4 applied twice"),
                    Arc::from([0.25, 1.0, 0.5, 0.25]),
                    first,
                    second,
                );
                let g = context
                    .admit_pbr_gi(
                        api::PbrGiDescriptor3D {
                            identity: 98210,
                            revision: 1,
                            packet: 0,
                            patch: 1,
                            evidence: input,
                            dependencies: api::PbrGiDependencies3D {
                                snapshot: snapshot.clone(),
                                model: model.clone(),
                                direct: direct.clone(),
                                environment: environment.clone(),
                                visibility_revision: 1,
                            },
                            transport_source: 98220,
                            first_transport: 98221,
                            second_transport: 98222,
                            lobes,
                        },
                        None,
                    )
                    .unwrap();
                Some(Arc::from([Some(g)]))
            } else {
                None
            };
            let indirect = if bits & 6 != 0 {
                Some(
                    context
                        .capture_pbr_indirect(api::PbrIndirectDescriptor3D {
                            identity: 98300,
                            revision: 1,
                            world_identity: 26,
                            environment,
                            gi,
                            visibility_revision: 1,
                        })
                        .unwrap(),
                )
            } else {
                None
            };
            // Even the full role maxima with r=1,c=.5 give diffuse<2608, spec<=4096,
            // direct<=2, emission0;60000 is a conservative ALL-sample source bound.
            let source = context
                .admit_pbr_scene(api::PbrSceneDescriptor3D {
                    snapshot,
                    model,
                    hdr: api::PbrHdrSource3D {
                        identity: 98400,
                        revision: 2,
                        exposure_ev: 0.0,
                        maximum_rgb: [60000.0; 3],
                    },
                    samples: SampleCount3D::try_new(n).unwrap(),
                    direct,
                    indirect,
                })
                .unwrap();
            assert_eq!(
                source.presence(),
                (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0)
            );
            let mut viewport = Viewport3D::new_pbr(
                context.clone(),
                source.clone(),
                Viewport3DViewRevision::new(1),
                r025_view(),
            )
            .unwrap();
            let metrics = active_metrics(98400 + u64::from(bits), 16, 16, 1.0);
            r024_prepare(&mut viewport, &metrics);
            let pixel = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
            assert!(pixel.iter().all(|v| v.is_finite()));
            assert_eq!(pixel[3], 1.0);
            if bits == 0 {
                assert_eq!(pixel, [0.0, 0.0, 0.0, 1.0]);
            } else {
                assert!(pixel[..3].iter().all(|v| *v > 0.0 && *v <= 1.0));
            }
            assert!(
                viewport
                    .status_for(metrics.surface_id)
                    .unwrap()
                    .pbr_committed()
                    .unwrap()
                    .source()
                    .same_identity(&source)
            );
            let audit = custom_render_audit::snapshot();
            let usage = context.resource_usage().unwrap();
            viewport.prepare_custom_render(&metrics);
            assert_eq!(custom_render_audit::snapshot(), audit);
            assert_eq!(context.resource_usage().unwrap(), usage);
            std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("PUBLIC PBR D/E/G bits{bits:03b} N{n} {adapter:?}: FP16={pixel:?}; exact world/transport source, warm=0\n")).unwrap();
            viewport.on_unmount();
            drop(viewport);
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), (0, 0));
        }
    }
}

#[test]
fn r026_actual_eight_profiles_n1_n4_production_pbr_fp16_and_ordinary_image() {
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R026: real Device required");
    let gpu = renderer.gpu_resources();
    let counts = || (
        MaterialSceneSource3D::full_validation_count_for_test(),
        MaterialSceneSource3D::full_indirect_validation_count_for_test(),
    );
    let adapter = renderer.headless_adapter_for_test();
    #[cfg(target_os = "macos")]
    assert_eq!(adapter.backend, wgpu::Backend::Metal);
    std::io::Write::write_fmt(
        &mut std::io::stderr(),
        format_args!("R026 actual Device {adapter:?}; wgpu25.0.2/Naga25.0.1\n"),
    )
    .unwrap();
    for n in [1, 4] {
        for bits in 0..8 {
            let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
            let source = r026_fixture::scene(&context, n, bits);
            let before = counts();
            let viewport = Viewport3D::new_pbr(
                context.clone(),
                crate::three_d::PbrScene3D(source.clone()),
                Viewport3DViewRevision::new(1),
                r025_view(),
            ).unwrap();
            let admitted = counts();
            assert_eq!(admitted, (before.0 + 1, before.1 + usize::from(bits & 6 != 0)));
            let rect = RectF::new(0.0, 0.0, 32.0, 32.0);
            let mut compositor = Compositor::new(rect);
            let surface = compositor.create_surface(0, rect, SceneKey::BASE);
            renderer
                .register_headless_render_target(surface, (32, 32), 1.0)
                .unwrap();
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
                None,
                0,
            );
            let child = tree.add_child(root, Box::new(viewport), None, 0);
            tree.replace_widget_only(
                root,
                Box::new(
                    Panel::new(child)
                        .with_padding(0.0)
                        .with_background(crate::core::paint::Color::WHITE),
                ),
            );
            let frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
                &mut tree,
                root,
                Constraints::tight(Size::new(32.0, 32.0)),
                &Theme::default(),
                &mut FontManagerTextEngine::new(),
                &IconRegistry::new(&[]),
                CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(32, 32), 1.0).unwrap(),
            );
            let viewport = tree_viewport(&tree, child);
            assert_eq!(
                viewport.status_for(surface).unwrap().state(),
                Viewport3DLifecycleState::Committed,
                "profile{bits} N{n}: {:?}",
                viewport.material_failure_for_test(surface)
            );
            assert_eq!(counts(), admitted, "cold profile{bits} N{n} repeated source validation");
            assert!(viewport.material_observation_for_test(surface).is_none());
            let final_pixel = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
            assert_eq!(final_pixel[3], 1.0);
            assert!(
                final_pixel[..3]
                    .iter()
                    .all(|v| v.is_finite() && *v >= 0.0 && *v <= 1.0)
            );
            if bits == 0 {
                for c in 0..3 {
                    assert!((final_pixel[c] - 1.0 / 9.0).abs() < 0.0002);
                }
            }
            if bits & 2 != 0 {
                assert!(final_pixel[0] < final_pixel[1] && final_pixel[1] < final_pixel[2]);
            }
            let usage = context.resource_usage().unwrap();
            let pool = if bits & 1 != 0 {
                crate::three_d::direct_shadow::POOL_BYTES
            } else {
                0
            };
            assert!(
                usage.resident_texture_bytes
                    >= pool
                        + if bits & 2 != 0 {
                            crate::three_d::indirect::ENVIRONMENT_BYTES
                        } else {
                            0
                        }
            );
            if bits & 2 == 0 {
                assert!(
                    usage.resident_texture_bytes < pool + 1024,
                    "absent E must allocate no float assets: {usage:?}"
                );
            }
            let admission = viewport.custom_render_admission().unwrap();
            let mut bindings = CustomRenderPresentationBindings::default();
            bindings
                .publish_for_target(
                    surface,
                    admission.presentation_id(),
                    admission.presentation_binding(
                        viewport.target_texture_id_for_test(surface).unwrap(),
                    ),
                )
                .unwrap();
            let mut scene = SceneGraph::new();
            scene.root = frame.scene_root;
            let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
                &std::collections::HashMap::from([(surface, scene)]),
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut bindings.begin_materialization_for_test(0),
                |_| 1.0,
                0,
            ).expect("scene must satisfy DrawPlan Build admission");
            renderer.drain_pending_image_registrations();
            let compiled = renderer
                .compile_multi(&plan)
                .unwrap()
                .expect_ready("native Compile must be ready");
            let composed = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
            for c in 0..3 {
                let v = f32::from(composed[c]) / 255.0;
                let linear = if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                };
                assert!(
                    (linear - final_pixel[c]).abs() < 0.02,
                    "profile{bits} N{n} final{final_pixel:?} Image{composed:?}"
                );
            }
            assert_eq!(composed[3], 255);
            std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R026 actual DEG bits={bits:03b} N{n} FP16={final_pixel:?} WHITE Image={composed:?}; textures={}B\n",usage.resident_texture_bytes)).unwrap();
            drop(compiled);
            {
                let viewport = tree.node_mut(child).unwrap().widget.as_any_mut()
                    .downcast_mut::<Viewport3D>().unwrap();
                let metrics = active_metrics_for_surface(surface, 32, 32, 1.0);
                let view = |degrees: f32| ViewDescriptor3::new(
                    r025_view().pose(),
                    PerspectiveProjection::try_finite(degrees.to_radians(), 0.1, 10.0).unwrap().into(),
                );
                let observe = |viewport: &Viewport3D, renderer: &mut WgpuRenderer| {
                    let pixel = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
                    assert_eq!(pixel[3], 1.0);
                    assert!(pixel.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
                    renderer.drain_pending_image_registrations();
                    let image = renderer.render_registered_image_pixel_for_test(
                        viewport.target_texture_id_for_test(surface).unwrap(),
                        [16.5 / 32.0; 2], [1.0; 4], wgpu::Color::WHITE,
                    );
                    for c in 0..3 {
                        let v = f32::from(image[c]) / 255.0;
                        let linear = if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
                        assert!((linear - pixel[c]).abs() < 0.02);
                    }
                    assert_eq!(image[3], 255);
                    (pixel.map(f32::to_bits), image)
                };
                let mut serial = viewport.status_for(surface).unwrap()
                    .committed_material().unwrap().request_serial().value();
                for (i, fov) in [52.0, 48.0, 44.0, 48.0].into_iter().enumerate() {
                    let before = counts();
                    let textures = crate::three_d::audit::snapshot().gpu_textures;
                    viewport.set_pbr_timing_for_test(true);
                    viewport.request_pbr_scene(
                        crate::three_d::PbrScene3D(source.clone()),
                        Viewport3DViewRevision::new(2 + i as u64), view(fov),
                    ).unwrap();
                    r024_prepare(viewport, &metrics);
                    assert_eq!(counts(), before, "profile{bits} N{n} FOV{fov} repeated source/indirect validation");
                    assert_eq!(crate::three_d::audit::snapshot().gpu_textures, textures,
                        "unchanged source assets were rematerialized");
                    let t = viewport.pbr_timing_for_test().unwrap();
                    assert!(t.complete);
                    assert_no_runtime_gpu_model(&t.raster);
                    assert_eq!((t.raster.geometry_plans, t.raster.mip_plans), (0, 0));
                    let current = viewport.status_for(surface).unwrap().committed_material().unwrap();
                    assert!(Arc::ptr_eq(current.source(), &source));
                    assert_eq!(current.view_revision(), Viewport3DViewRevision::new(2 + i as u64));
                    assert_eq!(current.view(), view(fov));
                    assert_eq!(current.request_serial().value(), serial + 1);
                    serial += 1;
                    assert_eq!(current.target_key().sample_count().value(), n);
                    let shadow = viewport.direct_proof_for_test(surface);
                    assert_eq!(shadow.is_some(), bits & 1 != 0);
                    if let Some(shadow) = shadow {
                        assert_eq!(shadow.faces, [0, 1, 2]);
                        assert!(shadow.passes_encoded >= 3);
                        assert_eq!(t.raster.shadow_faces, 3);
                    }
                    observe(viewport, &mut renderer);
                }
                let old_output = observe(viewport, &mut renderer);
                let mut next = r026_fixture::successor(&source, 2);
                if let Some(indirect) = &source.indirect {
                    next.indirect = Some(Arc::new(crate::three_d::indirect::IndirectSource3D {
                        identity: indirect.identity, revision: indirect.revision + 1,
                        world_identity: indirect.world_identity,
                        environment: indirect.environment.clone(), gi: indirect.gi.clone(),
                        visibility_revision: indirect.visibility_revision,
                    }));
                }
                let next = Arc::new(next);
                assert!(!Arc::ptr_eq(&source, &next));
                let before = counts();
                viewport.request_pbr_scene(
                    crate::three_d::PbrScene3D(next.clone()), Viewport3DViewRevision::new(5), view(48.0),
                ).unwrap();
                let successor_counts = counts();
                assert_eq!(successor_counts, (before.0 + 1, before.1 + usize::from(bits & 6 != 0)));
                r024_prepare(viewport, &metrics);
                assert_eq!(counts(), successor_counts);
                let current = viewport.status_for(surface).unwrap().committed_material().unwrap();
                assert!(Arc::ptr_eq(current.source(), &next));
                assert_eq!(current.source().hdr.revision, 2);
                assert_eq!(current.view_revision(), Viewport3DViewRevision::new(5));
                assert_eq!(current.request_serial().value(), serial + 1);
                assert_eq!(observe(viewport, &mut renderer), old_output,
                    "revision-only source successor changed exact FP16/Image");
                viewport.request_pbr_scene(
                    crate::three_d::PbrScene3D(next.clone()), Viewport3DViewRevision::new(6), view(40.0),
                ).unwrap();
                r024_prepare(viewport, &metrics);
                assert_eq!(counts(), successor_counts, "successor FOV repeated source validation");
                let current = viewport.status_for(surface).unwrap().committed_material().unwrap();
                assert!(Arc::ptr_eq(current.source(), &next));
                assert_eq!(current.view_revision(), Viewport3DViewRevision::new(6));
                assert_eq!(current.view(), view(40.0));
                assert_eq!(current.request_serial().value(), serial + 2);

                if bits == 2 || bits == 7 {
                    let old_output = observe(viewport, &mut renderer);
                    let front = viewport.target_texture_id_for_test(surface);
                    let serial = viewport.status_for(surface).unwrap()
                        .committed_material().unwrap().request_serial();
                    let mut invalid = r026_fixture::successor(&next, 3);
                    let old = next.indirect.as_ref().unwrap();
                    invalid.indirect = Some(Arc::new(crate::three_d::indirect::IndirectSource3D {
                        identity: old.identity, revision: old.revision + 1, world_identity: 0,
                        environment: old.environment.clone(), gi: old.gi.clone(),
                        visibility_revision: old.visibility_revision,
                    }));
                    let invalid = Arc::new(invalid);
                    let expected: crate::three_d::PbrSourceError3D =
                        invalid.validate(&context).unwrap_err().into();
                    let before = counts();
                    let audit = custom_render_audit::snapshot();
                    assert_eq!(viewport.request_pbr_scene(
                        crate::three_d::PbrScene3D(invalid),
                        Viewport3DViewRevision::new(7), view(40.0),
                    ).unwrap_err(), expected);
                    assert_eq!(counts(), (before.0 + 1, before.1 + 1));
                    assert_eq!(custom_render_audit::snapshot(), audit);
                    assert_eq!(viewport.target_texture_id_for_test(surface), front);
                    let committed = viewport.status_for(surface).unwrap().committed_material().unwrap();
                    assert_eq!(committed.request_serial(), serial);
                    assert!(Arc::ptr_eq(committed.source(), &next));
                    assert_eq!(observe(viewport, &mut renderer), old_output);
                }
                std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                    "R026 SOURCE CAPTURE N{n} bits{bits:03b}: initial_scene=1 initial_indirect={} cold_repeats=0 FOV52/48/44/48_scene_indirect_repeats=0/0 successor_scene=1 successor_indirect={} successor_FOV_repeats=0; current_shadow_faces={} actual_FP16_Image=true\n",
                    usize::from(bits & 6 != 0), usize::from(bits & 6 != 0), if bits & 1 != 0 { 3 } else { 0 },
                )).unwrap();
            }
            drop(tree);
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
        }
    }
}

#[test]
fn r026_actual_source_capture_rejects_foreign_and_retired_context_n1_n4() {
    use crate::three_d::pbr::{ValidatedMaterialSceneSource3D, validate_material_scene_source};
    for n in [1, 4] {
        let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
        let gpu = renderer.gpu_resources();
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let source = r026_fixture::scene(&context, n, 7);
        let proof = ValidatedMaterialSceneSource3D::new(&context, source.clone()).unwrap();
        assert!(proof.matches(&context, &source));
        let foreign = Context3D::new(gpu.clone()).unwrap();
        let expected = source.validate(&foreign).unwrap_err();
        assert!(!proof.matches(&foreign, &source));
        let before = MaterialSceneSource3D::full_validation_count_for_test();
        let indirect = MaterialSceneSource3D::full_indirect_validation_count_for_test();
        assert_eq!(validate_material_scene_source(&foreign, &source, Some(&proof)), Err(expected));
        assert_eq!(MaterialSceneSource3D::full_validation_count_for_test(), before + 1);
        assert_eq!(MaterialSceneSource3D::full_indirect_validation_count_for_test(), indirect);

        let mut viewport = Viewport3D::new_pbr(
            context.clone(), crate::three_d::PbrScene3D(source.clone()),
            Viewport3DViewRevision::new(1), r025_view(),
        ).unwrap();
        let metrics = active_metrics(26500 + u64::from(n), 32, 32, 1.0);
        r024_prepare(&mut viewport, &metrics);
        renderer.drain_pending_image_registrations();
        assert!(viewport.target_texture_id_for_test(metrics.surface_id).is_some());
        drop(renderer);
        assert!(!proof.matches(&context, &source), "closed renderer owner authenticated source reuse");
        assert!(viewport.target_texture_id_for_test(metrics.surface_id).is_none());
        let audit = custom_render_audit::snapshot();
        viewport.prepare_custom_render(&metrics);
        assert_eq!(viewport.status_for(metrics.surface_id).unwrap().state(), Viewport3DLifecycleState::Retired);
        let after = custom_render_audit::snapshot();
        assert_eq!(after.custom_submissions, audit.custom_submissions);
        assert_eq!(after.custom_command_encoders, audit.custom_command_encoders);
        viewport.prepare_custom_render(&metrics);
        assert_eq!(custom_render_audit::snapshot(), after);
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
        std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
            "R026 SOURCE CUSTODY N{n}: full actual D/E/G capture; foreign Context on same Device misses and preserves original first refusal; actual renderer shutdown invalidates capture and withdraws front; retired preparation submits/encodes=0\n",
        )).unwrap();
    }
}

#[test]
fn r026_actual_independent_e_exposure_and_d_revisions_reuse_only_current_shadow_maps() {
    use r026_fixture as f;
    let renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R026: actual revision Device required");
    let gpu = renderer.gpu_resources();
    for n in [1, 4] {
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let mut source = f::scene(&context, n, 3);
        Arc::get_mut(Arc::get_mut(&mut source).unwrap().direct.as_mut().unwrap())
            .unwrap()
            .identity = 700;
        let mut viewport = r024_viewport(context.clone(), source.clone(), r025_view());
        let metrics = active_metrics(2601, 32, 32, 1.0);
        r024_prepare(&mut viewport, &metrics);
        let first = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        let proof = viewport.direct_proof_for_test(metrics.surface_id).unwrap();
        let old_front = viewport.target_texture_id_for_test(metrics.surface_id);
        let e = f::environment(&context, 28000, glam::DVec3::X, 0.0, [0.75; 3]);
        let mut next = f::successor(&source, 2);
        next.indirect = Some(f::attach(&context, &next, Some(e), false, 2));
        let next = Arc::new(next);
        assert!(Arc::ptr_eq(
            source.direct.as_ref().unwrap(),
            next.direct.as_ref().unwrap()
        ));
        viewport
            .set_material_source_for_test(next.clone(), Viewport3DViewRevision::new(1), r025_view())
            .unwrap();
        assert_eq!(
            viewport.target_texture_id_for_test(metrics.surface_id),
            old_front,
            "source Update does not relabel/write the old front"
        );
        r024_prepare(&mut viewport, &metrics);
        let second = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        assert!(Arc::ptr_eq(
            viewport
                .committed_material_source_for_test(metrics.surface_id)
                .unwrap(),
            &next
        ));
        assert!(second[0] > first[0]);
        let after = viewport.direct_proof_for_test(metrics.surface_id).unwrap();
        assert_eq!(proof.pool_identity, after.pool_identity);
        assert_eq!(
            proof.passes_encoded, after.passes_encoded,
            "E-only change must not rewrite unchanged D maps"
        );
        let mut exposure = f::successor(&next, 3);
        exposure.hdr.exposure_ev = 1.0;
        let exposure = Arc::new(exposure);
        viewport
            .set_material_source_for_test(
                exposure.clone(),
                Viewport3DViewRevision::new(1),
                r025_view(),
            )
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        let exposed = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        assert!(exposed[0] > second[0]);
        let after_exposure = viewport.direct_proof_for_test(metrics.surface_id).unwrap();
        assert_eq!(proof.pool_identity, after_exposure.pool_identity);
        assert_eq!(proof.passes_encoded, after_exposure.passes_encoded);
        // A distinct complete source with unchanged full revision cannot publish,
        // including E changes and D presence changes.
        let mut same_rev = f::successor(&exposure, 3);
        same_rev.direct = None;
        assert!(
            viewport
                .set_material_source_for_test(
                    Arc::new(same_rev),
                    Viewport3DViewRevision::new(1),
                    r025_view()
                )
                .is_err()
        );
        let mut light = f::successor(&exposure, 4);
        let mut stale_e = f::successor(&exposure, 3);
        stale_e.indirect = Some(f::attach(
            &context,
            &stale_e,
            source.indirect.as_ref().unwrap().environment.clone(),
            false,
            3,
        ));
        assert!(
            viewport
                .set_material_source_for_test(
                    Arc::new(stale_e),
                    Viewport3DViewRevision::new(1),
                    r025_view()
                )
                .is_err()
        );
        let old = light.direct.as_ref().unwrap();
        let mut directional = old.directional.clone().unwrap();
        directional.irradiance = [2.0; 3];
        light.direct = Some(Arc::new(crate::three_d::direct_shadow::DirectSource3D {
            identity: old.identity,
            revision: 2,
            meters_per_scene_unit: old.meters_per_scene_unit,
            directional: Some(directional),
            points: old.points.clone(),
            spots: old.spots.clone(),
            snapshot: old.snapshot.clone(),
            model: old.model.clone(),
        }));
        let light = Arc::new(light);
        viewport
            .set_material_source_for_test(
                light.clone(),
                Viewport3DViewRevision::new(1),
                r025_view(),
            )
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        let changed = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        assert!(changed[0] > exposed[0]);
        let new_proof = viewport.direct_proof_for_test(metrics.surface_id).unwrap();
        assert_ne!(proof.pool_identity, new_proof.pool_identity);
        assert!(new_proof.passes_encoded > 0);
        let usage = context.resource_usage().unwrap();
        let swaps = viewport.hdr_swaps_for_test(metrics.surface_id);
        let audit = custom_render_audit::events();
        let viewport_events = viewport_audit::snapshot();
        r024_prepare(&mut viewport, &metrics);
        assert_eq!(usage, context.resource_usage().unwrap());
        assert_eq!(swaps, viewport.hdr_swaps_for_test(metrics.surface_id));
        assert_eq!(audit, custom_render_audit::events());
        assert_eq!(viewport_events, viewport_audit::snapshot());
        std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R026 N{n} independent E/D/HDR revisions: {first:?}->{second:?}->{exposed:?}->{changed:?}; E/exposure shadow pool={} passes={} unchanged\n",proof.pool_identity,proof.passes_encoded)).unwrap();
        viewport.on_unmount();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
    }
}

#[test]
fn r026_actual_exhausted_e_successor_preserves_original_front_and_inflight_charges() {
    use r026_fixture as f;
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R026: retirement Device required");
    let gpu = renderer.gpu_resources();
    let mut policy = PolicyLimits3D::conservative();
    policy.max_resident_texture_bytes = crate::three_d::indirect::ENVIRONMENT_BYTES + 24;
    let context = Arc::new(Context3D::with_policy(gpu.clone(), policy).unwrap());
    let source = f::scene(&context, 1, 2);
    let mut viewport = r024_viewport(context.clone(), source.clone(), r025_view());
    let metrics = active_metrics(2602, 32, 32, 1.0);
    r024_prepare(&mut viewport, &metrics);
    renderer.drain_pending_image_registrations();
    let first = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
    let swaps = viewport.hdr_swaps_for_test(metrics.surface_id);
    let id = viewport.target_texture_id_for_test(metrics.surface_id);
    let e = f::environment(&context, 28001, glam::DVec3::X, 0.0, [0.75; 3]);
    let mut next = f::successor(&source, 2);
    next.indirect = Some(f::attach(&context, &next, Some(e), false, 2));
    viewport
        .set_material_source_for_test(Arc::new(next), Viewport3DViewRevision::new(1), r025_view())
        .unwrap();
    viewport.prepare_custom_render(&metrics);
    assert!(
        viewport
            .material_failure_for_test(metrics.surface_id)
            .is_some()
    );
    assert_eq!(swaps, viewport.hdr_swaps_for_test(metrics.surface_id));
    assert_eq!(id, viewport.target_texture_id_for_test(metrics.surface_id));
    assert!(Arc::ptr_eq(
        viewport
            .committed_material_source_for_test(metrics.surface_id)
            .unwrap(),
        &source
    ));
    assert_eq!(
        first,
        read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu)
    );
    assert_eq!(
        context.resource_usage().unwrap().resident_texture_bytes,
        policy.max_resident_texture_bytes
    );
    viewport.on_unmount();
    renderer.drain_pending_image_registrations();
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    assert_eq!(
        context.resource_usage().unwrap().resident_texture_bytes,
        24,
        "only unchanged legacy fallback and retained material defaults survive retirement"
    );
}

#[test]
fn r026_actual_per_draw_world_g_slots_material_ao_and_current_bake_provenance_n1_n4() {
    use r026_fixture as f;
    let renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R026: per-patch Device required");
    let gpu = renderer.gpu_resources();
    for n in [1, 4] {
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let base = f::scene(&context, n, 6);
        let MaterialPacketSource3D::PbrMaterial {
            geometry, material, ..
        } = &base.snapshot.source_packets()[0]
        else {
            panic!()
        };
        let texture = context
            .register_texture(
                crate::three_d::Texture3D::try_new(
                    1,
                    1,
                    crate::three_d::TextureFormat3D::Rgba8Unorm,
                    vec![128, 0, 255, 0],
                )
                .unwrap(),
            )
            .unwrap();
        let sampler = context
            .register_sampler(crate::three_d::Sampler3D::LINEAR_CLAMP)
            .unwrap();
        let mut m = PbrMaterialSource3D::defaults(26, 2);
        m.base_rgba = [0.5, 0.5, 0.5, 1.0];
        m.metallic = 0.0;
        m.emissive_rgb = [0.125; 3];
        m.roles[3] = Some(PbrRoleBinding3D::V1 {
            texture: texture.handle().clone(),
            sampler: sampler.handle().clone(),
        });
        let right = context.register_pbr_material(m, Some(material)).unwrap();
        // The retained old material lease is still usable in this captured
        // source; its handle successor is not silently substituted into it.
        // Register a separate current left identity with the same exact factors.
        let mut left = PbrMaterialSource3D::defaults(27, 1);
        left.base_rgba = [0.5, 0.5, 0.5, 1.0];
        left.metallic = 0.0;
        left.emissive_rgb = [0.125; 3];
        let left = context.register_pbr_material(left, None).unwrap();
        let snapshot = context
            .admit_material_snapshot(
                StructuralRevision::new(2),
                vec![
                    MaterialPacketSource3D::PbrMaterial {
                        geometry: geometry.clone(),
                        material: left,
                        raster: RasterMode::SingleSided,
                        stable_ordinal: 10,
                    },
                    MaterialPacketSource3D::PbrMaterial {
                        geometry: geometry.clone(),
                        material: right,
                        raster: RasterMode::SingleSided,
                        stable_ordinal: 20,
                    },
                ],
            )
            .unwrap();
        let placements = [-1.0, 1.0].map(|x| {
            ModelPlacement3::try_new(
                WorldPoint3::try_new(x, 0.0, 0.0).unwrap(),
                Orientation3::identity(),
                PositiveScale3::try_new(0.75, 0.75, 0.75).unwrap(),
            )
            .unwrap()
        });
        let model = context
            .admit_material_model(snapshot.clone(), ModelRevision::new(2), placements.to_vec())
            .unwrap();
        let mut scene = f::successor(&base, 2);
        scene.snapshot = snapshot;
        scene.model = model;
        let old_e = Some(f::environment(
            &context,
            29001,
            glam::DVec3::X,
            0.125,
            [0.25, 0.5, 0.75],
        ));
        scene.indirect = Some(f::attach(&context, &scene, old_e.clone(), true, 2));
        let scene = Arc::new(scene);
        let mut viewport = r024_viewport(context.clone(), scene.clone(), r024_view(4.0));
        let metrics = active_metrics(2603, 32, 32, 1.0);
        r024_prepare(&mut viewport, &metrics);
        let texture = viewport.hdr_front_for_test(metrics.surface_id);
        let pixels = [
            read_r027_fp16_at(texture, &gpu, 8, 16),
            read_r027_fp16_at(texture, &gpu, 24, 16),
        ];
        let assets = f::assets(glam::DVec3::X, 0.125, [0.25, 0.5, 0.75]);
        for (index, x) in [8u32, 24].into_iter().enumerate() {
            let px = (2.0 * (f64::from(x) + 0.5) / 32.0 - 1.0) * 2.0;
            let py = -0.0625;
            let nv = 2.0 / (4.0 + px * px + py * py).sqrt();
            let u = nv * 128.0 - 0.5;
            let lo = u.floor() as i32;
            let frac = u - u.floor();
            let lut = |c: usize| {
                let a = f64::from(crate::three_d::indirect::decode_half(
                    assets[2][(127 * 128 + lo.clamp(0, 127) as usize) * 2 + c],
                ));
                let b = f64::from(crate::three_d::indirect::decode_half(
                    assets[2][(127 * 128 + (lo + 1).clamp(0, 127) as usize) * 2 + c],
                ));
                a * (1.0 - frac) + b * frac
            };
            let fview = 0.04 + 0.96 * (1.0 - nv).powi(5);
            let ao = if index == 0 { 1.0 } else { 128.0 / 255.0 };
            let g = 0.5625 * (5 + index) as f64 / 4.0;
            for c in 0..3 {
                // WORLD N=+Z samples the four face4 center texels at UV(.5,.5),
                // not the first texel of the +X face of this nonconstant field.
                let e = [(15, 15), (16, 15), (15, 16), (16, 16)]
                    .into_iter()
                    .map(|(x, y)| {
                        f64::from(crate::three_d::indirect::decode_half(
                            assets[0][(4 * 32 * 32 + y * 32 + x) * 4 + c],
                        )) / 4.0
                    })
                    .sum::<f64>();
                let spec = ([0.25, 0.5, 0.75][c] + (2.0 / 3.0) * 0.125 * (px * nv / 2.0))
                    * (0.04 * lut(0) + lut(1));
                let hdr = 0.125 + ao * 0.5 * (1.0 - fview) * (e + g) / std::f64::consts::PI + spec;
                assert!(
                    (f64::from(pixels[index][c]) - hdr / (1.0 + hdr)).abs() < 0.001,
                    "N{n} slot{index} channel{c} {:?}",
                    pixels[index]
                );
            }
            assert_eq!(pixels[index][3], 1.0);
        }
        assert!(
            pixels[1][0] < pixels[0][0],
            "AO must attenuate diffuse only, not erase emission/specular"
        );
        let mut stale = f::successor(&scene, 3);
        stale.model = context
            .admit_material_model(
                scene.snapshot.clone(),
                ModelRevision::new(3),
                vec![r024_identity(), r024_identity()],
            )
            .unwrap();
        assert!(
            stale.validate(&context).is_err(),
            "moving furniture must invalidate G, E remains independently retained"
        );
        assert!(Arc::ptr_eq(
            old_e.as_ref().unwrap(),
            scene
                .indirect
                .as_ref()
                .unwrap()
                .environment
                .as_ref()
                .unwrap()
        ));
        assert!(Arc::ptr_eq(
            viewport
                .committed_material_source_for_test(metrics.surface_id)
                .unwrap(),
            &scene
        ));
        let usage = context.resource_usage().unwrap();
        let angle = std::f32::consts::PI / 12.0;
        let yaw = Orientation3::try_from_xyzw(0.0, (angle / 2.0).sin(), 0.0, (angle / 2.0).cos())
            .unwrap();
        let view = ViewDescriptor3::new(
            RigidPose3::new(WorldPoint3::try_new(0.0, 0.0, 2.0).unwrap(), yaw),
            crate::three_d::OrthographicProjection::try_new(4.0, 0.0, 10.0)
                .unwrap()
                .into(),
        );
        viewport
            .set_material_source_for_test(scene.clone(), Viewport3DViewRevision::new(2), view)
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        let current = viewport
            .committed_material_source_for_test(metrics.surface_id)
            .unwrap();
        assert!(Arc::ptr_eq(current, &scene));
        assert!(Arc::ptr_eq(
            current
                .indirect
                .as_ref()
                .unwrap()
                .environment
                .as_ref()
                .unwrap(),
            old_e.as_ref().unwrap()
        ));
        assert_eq!(
            context.resource_usage().unwrap().resident_texture_bytes,
            usage.resident_texture_bytes,
            "view yaw must reuse WORLD assets, not allocate rotated cubes"
        );
        std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R026 N{n} per-draw WORLD G10/G20 and numeric AO.R128: {pixels:?}; original E retained, moved-model G refused\n")).unwrap();
        viewport.on_unmount();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
    }
}

fn r024_view(span: f32) -> ViewDescriptor3 {
    ViewDescriptor3::new(
        RigidPose3::new(
            WorldPoint3::try_new(0.0, 0.0, 2.0).unwrap(),
            Orientation3::identity(),
        ),
        crate::three_d::OrthographicProjection::try_new(span, 0.0, 10.0)
            .unwrap()
            .into(),
    )
}

fn r024_source(
    context: &Context3D,
    vertices: Vec<PbrVertexSource3D>,
    material: PbrMaterialSource3D,
    n: u32,
    observe: bool,
    placement: ModelPlacement3,
    revision: u64,
) -> Arc<MaterialSceneSource3D> {
    let double = material.double_sided;
    let g = context
        .register_pbr_geometry(
            PbrGeometrySource3D::try_new(vertices, GeometryIndices::Unindexed).unwrap(),
            None,
        )
        .unwrap();
    let m = context.register_pbr_material(material, None).unwrap();
    let snapshot = context
        .admit_material_snapshot(
            StructuralRevision::new(revision),
            vec![MaterialPacketSource3D::PbrMaterial {
                geometry: g,
                material: m,
                raster: if double {
                    crate::three_d::RasterMode::DoubleSided
                } else {
                    crate::three_d::RasterMode::SingleSided
                },
                stable_ordinal: 0,
            }],
        )
        .unwrap();
    let model = context
        .admit_material_model(
            snapshot.clone(),
            ModelRevision::new(revision),
            vec![placement],
        )
        .unwrap();
    Arc::new(MaterialSceneSource3D {
        snapshot,
        model,
        hdr: crate::three_d::hdr::HdrSource3D {
            identity: 700,
            revision,
            exposure_ev: 0.0,
            maximum_rgb: [1.0; 3],
        },
        samples: n,
        direct: None,
        observe,
        indirect: None,
    })
}

fn r024_viewport(
    context: Arc<Context3D>,
    source: Arc<MaterialSceneSource3D>,
    view: ViewDescriptor3,
) -> Viewport3D {
    let snapshot = context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            StructuralRevision::new(1),
            vec![],
        ))
        .unwrap();
    let model = context
        .admit_model_state(
            &snapshot,
            ModelStateDescriptor::new(ModelRevision::new(1), vec![]),
        )
        .unwrap();
    let mut viewport = Viewport3D::new(
        context,
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        model,
        SampleCount3D::ONE,
    )
    .unwrap();
    viewport
        .set_material_source(source, Viewport3DViewRevision::new(1), view)
        .unwrap();
    viewport
}

#[test]
fn r024_abc_private_metal_source_frame_n1_n4() {
    use super::three_d_geometry::r024_abc_fixture;
    let captured = |s: &MaterialSceneSource3D| MaterialSceneSource3D {
        snapshot: s.snapshot.clone(),
        model: s.model.clone(),
        hdr: crate::three_d::hdr::HdrSource3D {
            identity: s.hdr.identity,
            revision: s.hdr.revision,
            exposure_ev: s.hdr.exposure_ev,
            maximum_rgb: s.hdr.maximum_rgb,
        },
        samples: s.samples,
        direct: s.direct.clone(),
        observe: s.observe,
        indirect: s.indirect.clone(),
    };
    use crate::three_d::direct_shadow::{DirectSource3D, Directional3D};
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("R024 ABC requires an actual Metal Device");
    let adapter = renderer.headless_adapter_for_test().clone();
    assert_eq!(adapter.backend, wgpu::Backend::Metal);
    assert_eq!(adapter.name, "Apple M4 Max");
    let gpu = renderer.gpu_resources();
    std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R024 ABC actual {adapter:?}; wgpu25.0.2/Naga25.0.1; original fixed frame/direct/HDR programs\n")).unwrap();
    for n in [1, 4] {
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        // The unchanged legal normal fixture already used by the original R025
        // test. It is the SAME immutable numeric texture for every A/B/C case.
        let texture = context
            .register_texture(
                crate::three_d::Texture3D::try_new(
                    1,
                    1,
                    crate::three_d::TextureFormat3D::Rgba8Unorm,
                    vec![128, 128, 255, 255],
                )
                .unwrap(),
            )
            .unwrap();
        let sampler = context
            .register_sampler(crate::three_d::Sampler3D::default())
            .unwrap();
        let mut material = PbrMaterialSource3D::defaults(92001, 1);
        material.base_rgba = [0.5, 0.5, 0.5, 1.0];
        material.metallic = 0.0;
        material.roughness = 1.0;
        material.double_sided = true;
        material.roles[1] = Some(PbrRoleBinding3D::V1 {
            texture: texture.handle().clone(),
            sampler: sampler.handle().clone(),
        });
        let material = context.register_pbr_material(material, None).unwrap();
        let mut responses = [0.0f32; 3];
        for (case, (mode, negative_uv, back, partial)) in [
            (0, false, false, false),
            (1, false, false, false),
            (2, false, false, false),
            (2, true, false, false),
            (2, false, true, false),
            (2, false, false, true),
        ]
        .into_iter()
        .enumerate()
        {
            let (mut render, mut input) = r024_abc_fixture::packet(mode, negative_uv);
            if partial {
                // Same pre-existing covered-domain witness, now with explicit C
                // source provenance. No assumption about Metal sample positions.
                for (i, ([x, y], uv)) in [
                    [0.0, 35.0 / 256.0],
                    [-1.0, 28.0 / 256.0],
                    [1.0, 28.0 / 256.0],
                ]
                .into_iter()
                .zip([[0.5, 1.0], [0.0, 0.0], [1.0, 0.0]])
                .enumerate()
                {
                    render[i].position = [0.5 + x, -0.5 + y, 0.0];
                    render[i].uv0 = uv;
                    let original = &mut Arc::make_mut(&mut input.original.vertices)[i];
                    original.position = render[i].position;
                    original.uv0 = Some(uv);
                }
            }
            let geometry =
                PbrGeometrySource3D::try_new_certified(render, GeometryIndices::Unindexed, input)
                    .unwrap();
            let proof = geometry.certified_frames().unwrap()[0];
            let handle = context.register_pbr_geometry(geometry, None).unwrap();
            let revision = 2 + case as u64 * 4;
            let snapshot = context
                .admit_material_snapshot(
                    StructuralRevision::new(revision),
                    vec![MaterialPacketSource3D::PbrMaterial {
                        geometry: handle,
                        material: material.clone(),
                        raster: RasterMode::DoubleSided,
                        stable_ordinal: 0,
                    }],
                )
                .unwrap();
            let placement = if back {
                ModelPlacement3::try_new(
                    WorldPoint3::origin(),
                    Orientation3::try_from_xyzw(0.0, 1.0, 0.0, 0.0).unwrap(),
                    PositiveScale3::try_new(2.0, 1.0, 4.0).unwrap(),
                )
                .unwrap()
            } else {
                r024_identity()
            };
            let model = context
                .admit_material_model(
                    snapshot.clone(),
                    ModelRevision::new(revision),
                    vec![placement],
                )
                .unwrap();
            let direct = Arc::new(DirectSource3D {
                identity: 92002,
                revision,
                meters_per_scene_unit: 1.0,
                directional: Some(Directional3D {
                    surface_to_source: [0.0, 0.0, 1.0],
                    irradiance: [1.0; 3],
                    shadow_far_m: 8.0,
                }),
                points: Arc::from([]),
                spots: Arc::from([]),
                snapshot: snapshot.clone(),
                model: model.clone(),
            });
            // r=1 gives the existing conservative f*cos<=2 envelope. One
            // directional E=1 and zero emission/indirect make bound4 valid over
            // ALL surviving samples, independently of these readbacks.
            let source = Arc::new(MaterialSceneSource3D {
                snapshot,
                model,
                hdr: crate::three_d::hdr::HdrSource3D {
                    identity: 92003,
                    revision,
                    exposure_ev: 0.0,
                    maximum_rgb: [4.0; 3],
                },
                samples: n,
                direct: Some(direct),
                observe: true,
                indirect: None,
            });
            let view = if partial {
                ViewDescriptor3::new(
                    RigidPose3::new(
                        WorldPoint3::try_new(0.0, 0.0, 2.0).unwrap(),
                        Orientation3::identity(),
                    ),
                    crate::three_d::OrthographicProjection::try_new(32.0, 0.1, 10.0)
                        .unwrap()
                        .into(),
                )
            } else {
                r025_view()
            };
            let size = 32;
            // The ordinary widget's existing one-pixel chrome on each side
            // leaves the SAME32x32 actual render target inside a34x34 surface.
            let window_size = size + 2;
            let rect = RectF::new(0.0, 0.0, window_size as f32, window_size as f32);
            let mut compositor = Compositor::new(rect);
            let surface = compositor.create_surface(0, rect, SceneKey::BASE);
            renderer
                .register_headless_render_target(surface, (window_size, window_size), 1.0)
                .unwrap();
            let metrics = active_metrics_for_surface(surface, size, size, 1.0);
            let mut viewport = r024_viewport(context.clone(), source.clone(), view);
            r024_prepare(&mut viewport, &metrics);
            let observed_pixel = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
            let covered = !partial || n == 4;
            if covered {
                let o = r025_observation_at(&viewport, surface, &gpu, size / 2, size / 2);
                assert!(o[..10].iter().flatten().all(|x| x.is_finite()));
                assert_eq!(o[6][3], 1.0, "actual direct material fragment must survive");
                assert!(o[7][3] as f64 >= proof.normal_lower - 1e-6);
                assert!(o[8][3] as f64 >= proof.local_g_lower - 1e-6);
                // Every fixture supplies constant local T=+X, and local N.x=0.
                // This is an independent source identity, so independent centroid
                // N/T locations cannot change the ideal local GS result g=+X.
                // gamma7 encloses a four-term f32 dot; two further rounded
                // operations cover quotient/product and the GS subtraction.
                let unit = 2.0f64.powi(-24);
                let gamma7 = 7.0 * unit / (1.0 - 7.0 * unit);
                let nn = o[7][..3].iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
                let gs_error = (gamma7 + 2.0 * unit) / (1.0 - gamma7) * nn.sqrt().max(1.0);
                for k in 0..3 {
                    assert!(
                        (f64::from(o[8][k]) - if k == 0 { 1.0 } else { 0.0 }).abs() <= gs_error,
                        "actual local GS {o:?}, arithmetic bound{gs_error}"
                    );
                }
                let q = [2.0 * 128.0 / 255.0 - 1.0, 2.0 * 128.0 / 255.0 - 1.0, 1.0f64];
                let local =
                    glam::DVec3::new(f64::from(o[7][0]), f64::from(o[7][1]), f64::from(o[7][2]));
                let normal = if back {
                    glam::DVec3::new(-local.x / 2.0, local.y, -local.z / 4.0).normalize()
                } else {
                    local.normalize()
                };
                let tangent = if back {
                    -glam::DVec3::X
                } else {
                    glam::DVec3::X
                };
                let sign = if negative_uv { -1.0 } else { 1.0 };
                let bitangent = sign * normal.cross(tangent);
                let mut expected = (tangent * q[0] + bitangent * q[1] + normal * q[2]).normalize();
                if back {
                    expected = -expected;
                }
                let actual =
                    glam::DVec3::new(f64::from(o[1][0]), f64::from(o[1][1]), f64::from(o[1][2]));
                assert!(
                    (actual - expected).length() < 2e-5,
                    "mapped normal actual{actual:?} expected{expected:?}"
                );
                assert!(
                    (actual - normal).length() > 0.002,
                    "normal role must actually affect the frame"
                );
                assert!(o[6][..3].iter().all(|x| *x > 0.0 && *x < 4.0));
                assert_eq!(
                    o[0][..3],
                    [0.0, 0.0, 1.0],
                    "R025 geometric normal stays original winding/receiving side"
                );
                if !partial {
                    for k in 0..3 {
                        let tone = o[6][k] / (1.0 + o[6][k]);
                        assert!((observed_pixel[k] - tone).abs() < 0.001);
                    }
                }
                if case < 3 {
                    responses[case] = o[6][0];
                }
                std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R024 ABC N{n} case{case} mode{mode} H{sign} back{back} partial{partial}: packed certificate={proof:?}, n={:?}, g={:?}, mappedN={:?}, direct={:?}, FP16={observed_pixel:?}, GS error bound={gs_error}\n",o[7],o[8],o[1],o[6])).unwrap();
            } else {
                assert_eq!(observed_pixel, [0.0; 4]);
            }
            if partial && n == 4 {
                assert!(
                    observed_pixel[3] > 0.0 && observed_pixel[3] < 1.0,
                    "observed real partial MSAA coverage"
                );
            }
            let usage = context.resource_usage().unwrap();
            let swaps = viewport.hdr_swaps_for_test(surface);
            r024_prepare(&mut viewport, &metrics);
            assert_eq!(usage, context.resource_usage().unwrap());
            assert_eq!(swaps, viewport.hdr_swaps_for_test(surface));
            // Execute the ORIGINAL production entry too, with no observation
            // binding, preserving the same exact captured geometry/material/D.
            let mut production = captured(&source);
            production.observe = false;
            production.hdr.revision += 1;
            let production = Arc::new(production);
            viewport
                .set_material_source(production.clone(), Viewport3DViewRevision::new(1), view)
                .unwrap();
            r024_prepare(&mut viewport, &metrics);
            assert!(viewport.material_observation_for_test(surface).is_none());
            let final_pixel = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
            for k in 0..4 {
                assert!((final_pixel[k] - observed_pixel[k]).abs() < 0.001);
            }
            let front = viewport.target_texture_id_for_test(surface).unwrap();
            let mut invalid = captured(&production);
            invalid.hdr.revision += 1;
            invalid.hdr.maximum_rgb = [0.0; 3];
            assert!(
                viewport
                    .set_material_source(Arc::new(invalid), Viewport3DViewRevision::new(1), view,)
                    .is_err(),
                "an invalid radiance certificate refuses at admission"
            );
            assert_eq!(viewport.target_texture_id_for_test(surface), Some(front));
            let mut invalid = captured(&production);
            invalid.hdr.revision += 1;
            let unrepresentable_view = ViewDescriptor3::new(
                RigidPose3::new(
                    WorldPoint3::try_new(1.0e300, 0.0, 2.0).unwrap(),
                    Orientation3::identity(),
                ),
                crate::three_d::OrthographicProjection::try_new(
                    if partial { 32.0 } else { 2.0 },
                    0.1,
                    10.0,
                )
                .unwrap()
                .into(),
            );
            viewport
                .set_material_source(
                    Arc::new(invalid),
                    Viewport3DViewRevision::new(2),
                    unrepresentable_view,
                )
                .unwrap();
            viewport.prepare_custom_render(&metrics);
            let status = viewport.status_for(surface).unwrap();
            assert_eq!(status.state(), Viewport3DLifecycleState::FailedWithLastGood);
            assert!(Arc::ptr_eq(
                status.committed_material().unwrap().source(),
                &production
            ));
            assert_eq!(viewport.target_texture_id_for_test(surface), Some(front));
            let resized = active_metrics_for_surface(surface, size + 2, size + 2, 1.0);
            let withdrawal = viewport.prepare_custom_render(&resized);
            assert!(
                withdrawal.front_publication_changed && withdrawal.presentation_binding().is_none()
            );
            assert!(viewport.target_texture_id_for_test(surface).is_none());
            assert_eq!(
                viewport.status_for(surface).unwrap().state(),
                Viewport3DLifecycleState::ReadyWithoutCommit
            );
            let mut restored = captured(&production);
            restored.hdr.revision += 3;
            viewport
                .set_material_source(Arc::new(restored), Viewport3DViewRevision::new(3), view)
                .unwrap();
            r024_prepare(&mut viewport, &metrics);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
                None,
                0,
            );
            let child = tree.add_child(root, Box::new(viewport), None, 0);
            tree.replace_widget_only(
                root,
                Box::new(
                    Panel::new(child)
                        .with_padding(0.0)
                        .with_background(crate::core::paint::Color::WHITE),
                ),
            );
            let frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
                &mut tree,
                root,
                Constraints::tight(Size::new(window_size as f32, window_size as f32)),
                &Theme::default(),
                &mut FontManagerTextEngine::new(),
                &IconRegistry::new(&[]),
                CustomRenderTargetSnapshot::new(
                    surface,
                    PhysicalExtent::new(window_size, window_size),
                    1.0,
                )
                .unwrap(),
            );
            let viewport = tree_viewport(&tree, child);
            assert_eq!(viewport.hdr_front_for_test(surface).width(), size);
            let admission = viewport.custom_render_admission().unwrap();
            let mut bindings = CustomRenderPresentationBindings::default();
            bindings
                .publish_for_target(
                    surface,
                    admission.presentation_id(),
                    admission.presentation_binding(
                        viewport.target_texture_id_for_test(surface).unwrap(),
                    ),
                )
                .unwrap();
            let mut scene = SceneGraph::new();
            scene.root = frame.scene_root;
            let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
                &std::collections::HashMap::from([(surface, scene)]),
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut bindings.begin_materialization_for_test(0),
                |_| 1.0,
                0,
            ).expect("scene must satisfy DrawPlan Build admission");
            renderer.drain_pending_image_registrations();
            let compiled = renderer
                .compile_multi(&plan)
                .unwrap()
                .expect_ready("native Compile must be ready");
            let composed = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
            for k in 0..3 {
                let s = f32::from(composed[k]) / 255.0;
                let linear = if s <= 0.04045 {
                    s / 12.92
                } else {
                    ((s + 0.055) / 1.055).powf(2.4)
                };
                assert!((linear - (final_pixel[k] + 1.0 - final_pixel[3])).abs() < 0.02);
            }
            assert_eq!(composed[3], 255);
            std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R024 ABC N{n} case{case}: original production FP16={final_pixel:?}, ordinary WHITE Image={composed:?}; warm stable, compatible complete old front retained, incompatible resize withdrawn\n")).unwrap();
            drop(tree);
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), (0, 0));
        }
        assert!(
            (responses[0] - responses[1]).abs() > 0.01
                && (responses[1] - responses[2]).abs() > 0.01,
            "normal-dependent direct response must distinguish B smooth from A/C: {responses:?}"
        );

        // HAL-R024-S2-REAL-PRODUCTION-HANDEDNESS-DISCRIMINATOR-01:
        // architect-selected BEFORE execution. This fresh numeric normal and
        // oblique L distinguish authored H through observe=false output only.
        // Criterion1/64 applies solely to this fixed source, not GS precision.
        let handedness_texture = context
            .register_texture(
                crate::three_d::Texture3D::try_new(
                    1,
                    1,
                    crate::three_d::TextureFormat3D::Rgba8Unorm,
                    vec![128, 255, 255, 255],
                )
                .unwrap(),
            )
            .unwrap();
        let mut handedness_material = PbrMaterialSource3D::defaults(93001, 1);
        handedness_material.sampling = crate::three_d::mip_sampling::SamplingFamily3D::V1;
        handedness_material.base_rgba = [0.5, 0.5, 0.5, 1.0];
        handedness_material.metallic = 0.0;
        handedness_material.roughness = 1.0;
        handedness_material.normal_scale = 1.0;
        handedness_material.emissive_rgb = [0.0; 3];
        handedness_material.alpha_mode = PbrAlphaMode3D::Opaque;
        handedness_material.double_sided = true;
        handedness_material.roles[1] = Some(PbrRoleBinding3D::V1 {
            texture: handedness_texture.handle().clone(),
            sampler: sampler.handle().clone(),
        });
        let handedness_material = context
            .register_pbr_material(handedness_material, None)
            .unwrap();
        let mut handedness_images = [[0u8; 4]; 2];
        for (index, negative_uv) in [false, true].into_iter().enumerate() {
            let sign = if negative_uv { -1.0f32 } else { 1.0 };
            let qx = 2.0 * 128.0 / 255.0 - 1.0f64;
            let predicted_n_dot_l = (f64::from(sign) * 0.8 + 0.6) / (qx * qx + 2.0).sqrt();
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "R024 HANDEDNESS PREDECLARED N{n} H{sign}: C packet unchanged; normalRGBA[128,255,255,255] scale1; L[0,.8,.6] E1; observe=false; source_predicted_n_dot_l={predicted_n_dot_l}; target32x32 pixel(16,16); FP16 H+ alpha1/red>=1/64, H- alpha1/RGB0; ordinary Image H+red>H-red, H-RGB0/alpha255\n",
            )).unwrap();
            let (render, input) = r024_abc_fixture::packet(2, negative_uv);
            assert!(
                render
                    .iter()
                    .all(|v| { v.normal == [0.0, 0.0, 1.0] && v.tangent == [1.0, 0.0, 0.0, sign] })
            );
            assert!(input.original.signed_tangents.iter().all(|t| t[3] == sign));
            let geometry =
                PbrGeometrySource3D::try_new_certified(render, GeometryIndices::Unindexed, input)
                    .unwrap();
            let geometry = context.register_pbr_geometry(geometry, None).unwrap();
            let revision = 100 + index as u64;
            let snapshot = context
                .admit_material_snapshot(
                    StructuralRevision::new(revision),
                    vec![MaterialPacketSource3D::PbrMaterial {
                        geometry,
                        material: handedness_material.clone(),
                        raster: RasterMode::DoubleSided,
                        stable_ordinal: 0,
                    }],
                )
                .unwrap();
            let model = context
                .admit_material_model(
                    snapshot.clone(),
                    ModelRevision::new(revision),
                    vec![r024_identity()],
                )
                .unwrap();
            let direct = Arc::new(DirectSource3D {
                identity: 93002,
                revision,
                meters_per_scene_unit: 1.0,
                directional: Some(Directional3D {
                    surface_to_source: [0.0, 0.8, 0.6],
                    irradiance: [1.0; 3],
                    shadow_far_m: 8.0,
                }),
                points: Arc::from([]),
                spots: Arc::from([]),
                snapshot: snapshot.clone(),
                model: model.clone(),
            });
            // Existing full source envelope: r=1 gives response<=2, E=1,
            // emission/E/G absent, hence cap4 bounds ALL ideal covered values.
            let source = Arc::new(MaterialSceneSource3D {
                snapshot,
                model,
                hdr: crate::three_d::hdr::HdrSource3D {
                    identity: 93003,
                    revision,
                    exposure_ev: 0.0,
                    maximum_rgb: [4.0; 3],
                },
                samples: n,
                direct: Some(direct),
                observe: false,
                indirect: None,
            });
            let size = 32;
            let window_size = size + 2;
            let view = r025_view();
            let rect = RectF::new(0.0, 0.0, window_size as f32, window_size as f32);
            let mut compositor = Compositor::new(rect);
            let surface = compositor.create_surface(0, rect, SceneKey::BASE);
            renderer
                .register_headless_render_target(surface, (window_size, window_size), 1.0)
                .unwrap();
            let metrics = active_metrics_for_surface(surface, size, size, 1.0);
            let mut viewport = r024_viewport(context.clone(), source.clone(), view);
            r024_prepare(&mut viewport, &metrics);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
                None,
                0,
            );
            let child = tree.add_child(root, Box::new(viewport), None, 0);
            tree.replace_widget_only(
                root,
                Box::new(
                    Panel::new(child)
                        .with_padding(0.0)
                        .with_background(crate::core::paint::Color::WHITE),
                ),
            );
            let frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
                &mut tree,
                root,
                Constraints::tight(Size::new(window_size as f32, window_size as f32)),
                &Theme::default(),
                &mut FontManagerTextEngine::new(),
                &IconRegistry::new(&[]),
                CustomRenderTargetSnapshot::new(
                    surface,
                    PhysicalExtent::new(window_size, window_size),
                    1.0,
                )
                .unwrap(),
            );
            let viewport = tree_viewport(&tree, child);
            assert!(viewport.material_observation_for_test(surface).is_none());
            let status = viewport.status_for(surface).unwrap();
            assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
            let committed = status.committed_material().unwrap();
            let requested = status.requested_material().unwrap();
            assert!(Arc::ptr_eq(committed.source(), &source));
            assert!(Arc::ptr_eq(requested.source(), &source));
            assert_eq!(
                committed.structural_revision(),
                StructuralRevision::new(revision)
            );
            assert_eq!(committed.model_revision(), ModelRevision::new(revision));
            assert_eq!(committed.view(), view);
            assert_eq!(committed.request_serial(), requested.request_serial());
            let request = committed.request_serial().value();
            assert!(request > 0);
            let key = committed.target_key();
            assert_eq!(key, requested.target_key());
            assert_eq!(key.surface_id(), surface);
            assert_eq!(
                key.physical_render_extent(),
                PhysicalExtent::new(size, size)
            );
            assert_eq!(key.color_format(), wgpu::TextureFormat::Rgba16Float);
            assert_eq!(key.sample_count().value(), n);
            let front = viewport.target_texture_id_for_test(surface).unwrap();
            let pixel = read_r027_fp16_at(viewport.hdr_front_for_test(surface), &gpu, 16, 16);
            let admission = viewport.custom_render_admission().unwrap();
            let mut bindings = CustomRenderPresentationBindings::default();
            bindings
                .publish_for_target(
                    surface,
                    admission.presentation_id(),
                    admission.presentation_binding(front),
                )
                .unwrap();
            let mut scene = SceneGraph::new();
            scene.root = frame.scene_root;
            let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
                &std::collections::HashMap::from([(surface, scene)]),
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut bindings.begin_materialization_for_test(0),
                |_| 1.0,
                0,
            ).expect("scene must satisfy DrawPlan Build admission");
            renderer.drain_pending_image_registrations();
            let compiled = renderer
                .compile_multi(&plan)
                .unwrap()
                .expect_ready("native Compile must be ready");
            let image = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "R024 HANDEDNESS PRODUCTION N{n} H{sign}: observe=false source/model/direct/HDRrev{revision} request{request} key={key:?} front#{front}; FP16(16,16)={pixel:?}; ordinary WHITE Image={image:?}\n",
            )).unwrap();
            assert_eq!(
                pixel[3], 1.0,
                "opaque covered production pixel N{n} H{sign}"
            );
            if negative_uv {
                assert_eq!(pixel[..3], [0.0; 3], "negative-handed N.L branch N{n}");
                assert_eq!(image[..3], [0; 3], "negative-handed ordinary Image N{n}");
            } else {
                assert!(
                    pixel[0] >= 1.0 / 64.0,
                    "preselected production separation N{n}"
                );
            }
            assert_eq!(image[3], 255);
            assert_eq!(viewport.target_texture_id_for_test(surface), Some(front));
            assert_eq!(
                viewport
                    .status_for(surface)
                    .unwrap()
                    .committed_material()
                    .unwrap()
                    .request_serial()
                    .value(),
                request
            );
            handedness_images[index] = image;
            drop(tree);
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), (0, 0));
        }
        assert!(
            handedness_images[0][0] > handedness_images[1][0],
            "preselected ordinary Image handedness separation N{n}: {handedness_images:?}"
        );

        // HAL-R024-S2-BACKFACE-PRODUCTION-NORMAL-SIGN-DISCRIMINATOR-01:
        // same certified LOCAL C packets and normal/material, with the selected
        // proper Y180 rotation and positive nonuniform scale. Only final
        // observe=false production output is tested, not hidden front/GS data.
        let back_placement = ModelPlacement3::try_new(
            WorldPoint3::origin(),
            Orientation3::try_from_xyzw(0.0, 1.0, 0.0, 0.0).unwrap(),
            PositiveScale3::try_new(2.0, 1.0, 4.0).unwrap(),
        )
        .unwrap();
        assert_eq!(back_placement.determinant(), 8.0);
        let mut back_images = [[0u8; 4]; 2];
        for (index, negative_uv) in [false, true].into_iter().enumerate() {
            let sign = if negative_uv { -1.0f32 } else { 1.0 };
            let qx = 2.0 * 128.0 / 255.0 - 1.0f64;
            let predicted_n_dot_l = (-f64::from(sign) * 0.8 + 0.6) / (qx * qx + 2.0).sqrt();
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "R024 BACKFACE PREDECLARED N{n} H{sign}: unchanged C packet; Y180 scale[2,1,4]; same normalRGBA[128,255,255,255] scale1/material/L[0,.8,.6] E1; observe=false; ideal_source_predicted_n_dot_l={predicted_n_dot_l}; target32x32 pixel(16,16); BACK H+ FP16/ImageRGB0, BACK H- FP16red>=1/64/ImageRed>H+; opaque alpha1/255\n",
            )).unwrap();
            let (render, input) = r024_abc_fixture::packet(2, negative_uv);
            assert!(
                render
                    .iter()
                    .all(|v| { v.normal == [0.0, 0.0, 1.0] && v.tangent == [1.0, 0.0, 0.0, sign] })
            );
            assert!(input.original.signed_tangents.iter().all(|t| t[3] == sign));
            let original = format!("{:?}", input.original.identity);
            let geometry =
                PbrGeometrySource3D::try_new_certified(render, GeometryIndices::Unindexed, input)
                    .unwrap();
            let geometry = context.register_pbr_geometry(geometry, None).unwrap();
            let revision = 102 + index as u64;
            let snapshot = context
                .admit_material_snapshot(
                    StructuralRevision::new(revision),
                    vec![MaterialPacketSource3D::PbrMaterial {
                        geometry,
                        material: handedness_material.clone(),
                        raster: RasterMode::DoubleSided,
                        stable_ordinal: 0,
                    }],
                )
                .unwrap();
            let model = context
                .admit_material_model(
                    snapshot.clone(),
                    ModelRevision::new(revision),
                    vec![back_placement],
                )
                .unwrap();
            let direct = Arc::new(DirectSource3D {
                identity: 93002,
                revision,
                meters_per_scene_unit: 1.0,
                directional: Some(Directional3D {
                    surface_to_source: [0.0, 0.8, 0.6],
                    irradiance: [1.0; 3],
                    shadow_far_m: 8.0,
                }),
                points: Arc::from([]),
                spots: Arc::from([]),
                snapshot: snapshot.clone(),
                model: model.clone(),
            });
            let source = Arc::new(MaterialSceneSource3D {
                snapshot,
                model,
                hdr: crate::three_d::hdr::HdrSource3D {
                    identity: 93003,
                    revision,
                    exposure_ev: 0.0,
                    maximum_rgb: [4.0; 3],
                },
                samples: n,
                direct: Some(direct),
                observe: false,
                indirect: None,
            });
            let size = 32;
            let window_size = size + 2;
            let view = r025_view();
            let rect = RectF::new(0.0, 0.0, window_size as f32, window_size as f32);
            let mut compositor = Compositor::new(rect);
            let surface = compositor.create_surface(0, rect, SceneKey::BASE);
            renderer
                .register_headless_render_target(surface, (window_size, window_size), 1.0)
                .unwrap();
            let metrics = active_metrics_for_surface(surface, size, size, 1.0);
            let mut viewport = r024_viewport(context.clone(), source.clone(), view);
            r024_prepare(&mut viewport, &metrics);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
                None,
                0,
            );
            let child = tree.add_child(root, Box::new(viewport), None, 0);
            tree.replace_widget_only(
                root,
                Box::new(
                    Panel::new(child)
                        .with_padding(0.0)
                        .with_background(crate::core::paint::Color::WHITE),
                ),
            );
            let frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
                &mut tree,
                root,
                Constraints::tight(Size::new(window_size as f32, window_size as f32)),
                &Theme::default(),
                &mut FontManagerTextEngine::new(),
                &IconRegistry::new(&[]),
                CustomRenderTargetSnapshot::new(
                    surface,
                    PhysicalExtent::new(window_size, window_size),
                    1.0,
                )
                .unwrap(),
            );
            let viewport = tree_viewport(&tree, child);
            assert!(viewport.material_observation_for_test(surface).is_none());
            let status = viewport.status_for(surface).unwrap();
            assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
            let committed = status.committed_material().unwrap();
            let requested = status.requested_material().unwrap();
            assert!(Arc::ptr_eq(committed.source(), &source));
            assert!(Arc::ptr_eq(requested.source(), &source));
            assert_eq!(
                committed.structural_revision(),
                StructuralRevision::new(revision)
            );
            assert_eq!(committed.model_revision(), ModelRevision::new(revision));
            assert_eq!(committed.view(), view);
            assert_eq!(committed.request_serial(), requested.request_serial());
            let request = committed.request_serial().value();
            assert!(request > 0);
            let key = committed.target_key();
            assert_eq!(key, requested.target_key());
            assert_eq!(key.surface_id(), surface);
            assert_eq!(
                key.physical_render_extent(),
                PhysicalExtent::new(size, size)
            );
            assert_eq!(key.color_format(), wgpu::TextureFormat::Rgba16Float);
            assert_eq!(key.sample_count().value(), n);
            let front = viewport.target_texture_id_for_test(surface).unwrap();
            let pixel = read_r027_fp16_at(viewport.hdr_front_for_test(surface), &gpu, 16, 16);
            let admission = viewport.custom_render_admission().unwrap();
            let mut bindings = CustomRenderPresentationBindings::default();
            bindings
                .publish_for_target(
                    surface,
                    admission.presentation_id(),
                    admission.presentation_binding(front),
                )
                .unwrap();
            let mut scene = SceneGraph::new();
            scene.root = frame.scene_root;
            let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
                &std::collections::HashMap::from([(surface, scene)]),
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut bindings.begin_materialization_for_test(0),
                |_| 1.0,
                0,
            ).expect("scene must satisfy DrawPlan Build admission");
            renderer.drain_pending_image_registrations();
            let compiled = renderer
                .compile_multi(&plan)
                .unwrap()
                .expect_ready("native Compile must be ready");
            let image = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "R024 BACKFACE PRODUCTION device={} backend={:?} N{n} H{sign}: observe=false original={original} structural/model/direct/HDRrev{revision} request{request} model={back_placement:?} key={key:?} front#{front}; FP16(16,16)={pixel:?}; ordinary WHITE Image={image:?}\n",
                adapter.name, adapter.backend,
            )).unwrap();
            assert_eq!(
                pixel[3], 1.0,
                "opaque covered BACK production pixel N{n} H{sign}"
            );
            assert_eq!(image[3], 255, "opaque BACK ordinary Image N{n} H{sign}");
            if negative_uv {
                assert!(
                    pixel[0] >= 1.0 / 64.0,
                    "preselected BACK H- production separation N{n}"
                );
            } else {
                assert_eq!(pixel[..3], [0.0; 3], "BACK H+ N.L branch N{n}");
                assert_eq!(image[..3], [0; 3], "BACK H+ ordinary Image N{n}");
            }
            assert_eq!(viewport.target_texture_id_for_test(surface), Some(front));
            assert_eq!(
                viewport
                    .status_for(surface)
                    .unwrap()
                    .committed_material()
                    .unwrap()
                    .request_serial()
                    .value(),
                request
            );
            back_images[index] = image;
            drop(tree);
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), (0, 0));
        }
        assert!(
            back_images[1][0] > back_images[0][0],
            "preselected BACK ordinary Image handedness separation N{n}: {back_images:?}"
        );

        // HAL-R024-S2-C-SUBPIXEL-PARTIAL-PRODUCTION-NORMAL-SIGN-01:
        // intersect the existing C partial geometry with the selected production
        // H contrast. Preserve the packet's signed UVs in the same cyclic order
        // as the old partial case; never rewrite its original signed tangent.
        let mut partial_pixels = [[0.0f32; 4]; 2];
        let mut partial_images = [[0u8; 4]; 2];
        for (index, negative_uv) in [false, true].into_iter().enumerate() {
            let sign = if negative_uv { -1.0f32 } else { 1.0 };
            let (mut render, mut input) = r024_abc_fixture::packet(2, negative_uv);
            let partial_uv = [render[2].uv0, render[0].uv0, render[1].uv0];
            for (i, ([x, y], uv)) in [
                [0.0, 35.0 / 256.0],
                [-1.0, 28.0 / 256.0],
                [1.0, 28.0 / 256.0],
            ]
            .into_iter()
            .zip(partial_uv)
            .enumerate()
            {
                render[i].position = [0.5 + x, -0.5 + y, 0.0];
                render[i].uv0 = uv;
                let original = &mut Arc::make_mut(&mut input.original.vertices)[i];
                original.position = render[i].position;
                original.uv0 = Some(uv);
            }
            assert!(
                render
                    .iter()
                    .all(|v| { v.normal == [0.0, 0.0, 1.0] && v.tangent == [1.0, 0.0, 0.0, sign] })
            );
            assert!(input.original.signed_tangents.iter().all(|t| t[3] == sign));
            let original = format!("{:?}", input.original.identity);
            let qx = 2.0 * 128.0 / 255.0 - 1.0f64;
            let predicted_n_dot_l = (f64::from(sign) * 0.8 + 0.6) / (qx * qx + 2.0).sqrt();
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "R024 C PARTIAL PREDECLARED N{n} H{sign}: original={original} fixed partial positions/cyclic packetUV{partial_uv:?}; same normalRGBA[128,255,255,255] scale1/material/L[0,.8,.6] E1/HDRcap4; observe=false; ideal_source_predicted_n_dot_l={predicted_n_dot_l}; ortho32 target32x32 pixel(16,16); N1 FP16RGBA0/ImageWHITE, N4 equal partial alpha/H+red>=1/128/H-RGB0/ImageH+red>H-red\n",
            )).unwrap();
            let geometry =
                PbrGeometrySource3D::try_new_certified(render, GeometryIndices::Unindexed, input)
                    .unwrap();
            let geometry = context.register_pbr_geometry(geometry, None).unwrap();
            let revision = 104 + index as u64;
            let snapshot = context
                .admit_material_snapshot(
                    StructuralRevision::new(revision),
                    vec![MaterialPacketSource3D::PbrMaterial {
                        geometry,
                        material: handedness_material.clone(),
                        raster: RasterMode::DoubleSided,
                        stable_ordinal: 0,
                    }],
                )
                .unwrap();
            let model = context
                .admit_material_model(
                    snapshot.clone(),
                    ModelRevision::new(revision),
                    vec![r024_identity()],
                )
                .unwrap();
            let direct = Arc::new(DirectSource3D {
                identity: 93002,
                revision,
                meters_per_scene_unit: 1.0,
                directional: Some(Directional3D {
                    surface_to_source: [0.0, 0.8, 0.6],
                    irradiance: [1.0; 3],
                    shadow_far_m: 8.0,
                }),
                points: Arc::from([]),
                spots: Arc::from([]),
                snapshot: snapshot.clone(),
                model: model.clone(),
            });
            let source = Arc::new(MaterialSceneSource3D {
                snapshot,
                model,
                hdr: crate::three_d::hdr::HdrSource3D {
                    identity: 93003,
                    revision,
                    exposure_ev: 0.0,
                    maximum_rgb: [4.0; 3],
                },
                samples: n,
                direct: Some(direct),
                observe: false,
                indirect: None,
            });
            let size = 32;
            let window_size = size + 2;
            let rect = RectF::new(0.0, 0.0, window_size as f32, window_size as f32);
            let mut compositor = Compositor::new(rect);
            let surface = compositor.create_surface(0, rect, SceneKey::BASE);
            renderer
                .register_headless_render_target(surface, (window_size, window_size), 1.0)
                .unwrap();
            let metrics = active_metrics_for_surface(surface, size, size, 1.0);
            let view = ViewDescriptor3::new(
                RigidPose3::new(
                    WorldPoint3::try_new(0.0, 0.0, 2.0).unwrap(),
                    Orientation3::identity(),
                ),
                crate::three_d::OrthographicProjection::try_new(32.0, 0.1, 10.0)
                    .unwrap()
                    .into(),
            );
            let mut viewport = r024_viewport(context.clone(), source.clone(), view);
            r024_prepare(&mut viewport, &metrics);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
                None,
                0,
            );
            let child = tree.add_child(root, Box::new(viewport), None, 0);
            tree.replace_widget_only(
                root,
                Box::new(
                    Panel::new(child)
                        .with_padding(0.0)
                        .with_background(crate::core::paint::Color::WHITE),
                ),
            );
            let frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
                &mut tree,
                root,
                Constraints::tight(Size::new(window_size as f32, window_size as f32)),
                &Theme::default(),
                &mut FontManagerTextEngine::new(),
                &IconRegistry::new(&[]),
                CustomRenderTargetSnapshot::new(
                    surface,
                    PhysicalExtent::new(window_size, window_size),
                    1.0,
                )
                .unwrap(),
            );
            let viewport = tree_viewport(&tree, child);
            assert!(viewport.material_observation_for_test(surface).is_none());
            let status = viewport.status_for(surface).unwrap();
            assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
            let requested = status.requested_material().unwrap();
            let committed = status.committed_material().unwrap();
            assert!(Arc::ptr_eq(requested.source(), &source));
            assert!(Arc::ptr_eq(committed.source(), &source));
            assert_eq!(
                committed.structural_revision(),
                StructuralRevision::new(revision)
            );
            assert_eq!(committed.model_revision(), ModelRevision::new(revision));
            assert_eq!(committed.view(), view);
            assert_eq!(committed.view_revision(), Viewport3DViewRevision::new(1));
            assert_eq!(committed.request_serial(), requested.request_serial());
            let request = committed.request_serial().value();
            assert!(request > 0);
            let key = committed.target_key();
            assert_eq!(key, requested.target_key());
            assert_eq!(key.surface_id(), surface);
            assert_eq!(
                key.physical_render_extent(),
                PhysicalExtent::new(size, size)
            );
            assert_eq!(key.color_format(), wgpu::TextureFormat::Rgba16Float);
            assert_eq!(key.sample_count().value(), n);
            let front = viewport.target_texture_id_for_test(surface).unwrap();
            let pixel = read_r027_fp16_at(viewport.hdr_front_for_test(surface), &gpu, 16, 16);
            let admission = viewport.custom_render_admission().unwrap();
            let mut bindings = CustomRenderPresentationBindings::default();
            bindings
                .publish_for_target(
                    surface,
                    admission.presentation_id(),
                    admission.presentation_binding(front),
                )
                .unwrap();
            let mut scene = SceneGraph::new();
            scene.root = frame.scene_root;
            let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
                &std::collections::HashMap::from([(surface, scene)]),
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut bindings.begin_materialization_for_test(0),
                |_| 1.0,
                0,
            ).expect("scene must satisfy DrawPlan Build admission");
            renderer.drain_pending_image_registrations();
            let compiled = renderer
                .compile_multi(&plan)
                .unwrap()
                .expect_ready("native Compile must be ready");
            let image = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "R024 C PARTIAL PRODUCTION device={} backend={:?} N{n} H{sign}: observe=false original={original} structural/model/direct/HDRrev{revision} request{request} key={key:?} front#{front}; FP16(16,16)={pixel:?}; ordinary WHITE Image={image:?}\n",
                adapter.name, adapter.backend,
            )).unwrap();
            assert_eq!(image[3], 255);
            if n == 1 {
                assert_eq!(pixel, [0.0; 4], "N1 uncovered C partial H{sign}");
                assert_eq!(image, [255; 4], "N1 uncovered WHITE Image H{sign}");
            } else {
                assert!(
                    pixel[3] > 0.0 && pixel[3] < 1.0,
                    "N4 partial coverage H{sign}"
                );
                if negative_uv {
                    assert_eq!(pixel[..3], [0.0; 3], "N4 C partial H- N.L branch");
                } else {
                    assert!(
                        pixel[0] >= 1.0 / 128.0,
                        "preselected N4 C partial H+ response"
                    );
                }
            }
            assert_eq!(viewport.target_texture_id_for_test(surface), Some(front));
            assert_eq!(
                viewport
                    .status_for(surface)
                    .unwrap()
                    .committed_material()
                    .unwrap()
                    .request_serial()
                    .value(),
                request
            );
            partial_pixels[index] = pixel;
            partial_images[index] = image;
            drop(compiled);
            drop(tree);
            drop(source);
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), (0, 0));
            let usage = context.resource_usage().unwrap();
            assert_eq!((usage.pending_requests, usage.pending_publications), (0, 0));
        }
        assert_eq!(partial_pixels[0][3], partial_pixels[1][3]);
        if n == 4 {
            assert!(
                partial_images[0][0] > partial_images[1][0],
                "preselected N4 partial H Image separation: {partial_images:?}"
            );
        }

        // HAL-R024-S2-C-NEAR-CLIP-PRODUCTION-SIGN-01: the original C packet
        // is immutable across the selected control/near-clipped view successor.
        // Both fixed pixels are captured before applying the predeclared oracle.
        let near_pose = RigidPose3::new(
            WorldPoint3::try_new(0.0, -2.0, 2.0).unwrap(),
            Orientation3::try_from_xyzw(0.38268343, 0.0, 0.0, 0.9238795).unwrap(),
        );
        let near_views = [
            ViewDescriptor3::new(
                near_pose,
                crate::three_d::OrthographicProjection::try_new(2.0, 0.1, 10.0)
                    .unwrap()
                    .into(),
            ),
            ViewDescriptor3::new(
                near_pose,
                crate::three_d::OrthographicProjection::try_new(2.0, 2.65, 10.0)
                    .unwrap()
                    .into(),
            ),
        ];
        let mut near_images = [[[[0u8; 4]; 2]; 2]; 2];
        for (sign_index, negative_uv) in [false, true].into_iter().enumerate() {
            let sign = if negative_uv { -1.0f32 } else { 1.0 };
            let (render, input) = r024_abc_fixture::packet(2, negative_uv);
            assert!(
                render
                    .iter()
                    .all(|v| { v.normal == [0.0, 0.0, 1.0] && v.tangent == [1.0, 0.0, 0.0, sign] })
            );
            assert!(input.original.signed_tangents.iter().all(|t| t[3] == sign));
            let original = format!("{:?}", input.original.identity);
            let geometry = context
                .register_pbr_geometry(
                    PbrGeometrySource3D::try_new_certified(
                        render,
                        GeometryIndices::Unindexed,
                        input,
                    )
                    .unwrap(),
                    None,
                )
                .unwrap();
            let revision = 106 + sign_index as u64;
            let snapshot = context
                .admit_material_snapshot(
                    StructuralRevision::new(revision),
                    vec![MaterialPacketSource3D::PbrMaterial {
                        geometry,
                        material: handedness_material.clone(),
                        raster: RasterMode::DoubleSided,
                        stable_ordinal: 0,
                    }],
                )
                .unwrap();
            let model = context
                .admit_material_model(
                    snapshot.clone(),
                    ModelRevision::new(revision),
                    vec![r024_identity()],
                )
                .unwrap();
            let direct = Arc::new(DirectSource3D {
                identity: 93002,
                revision,
                meters_per_scene_unit: 1.0,
                directional: Some(Directional3D {
                    surface_to_source: [0.0, 0.8, 0.6],
                    irradiance: [1.0; 3],
                    shadow_far_m: 8.0,
                }),
                points: Arc::from([]),
                spots: Arc::from([]),
                snapshot: snapshot.clone(),
                model: model.clone(),
            });
            let source = Arc::new(MaterialSceneSource3D {
                snapshot,
                model,
                hdr: crate::three_d::hdr::HdrSource3D {
                    identity: 93003,
                    revision,
                    exposure_ev: 0.0,
                    maximum_rgb: [4.0; 3],
                },
                samples: n,
                direct: Some(direct),
                observe: false,
                indirect: None,
            });
            let rect = RectF::new(0.0, 0.0, 34.0, 34.0);
            let mut compositor = Compositor::new(rect);
            let surface = compositor.create_surface(0, rect, SceneKey::BASE);
            renderer
                .register_headless_render_target(surface, (34, 34), 1.0)
                .unwrap();
            let metrics = active_metrics_for_surface(surface, 32, 32, 1.0);
            let mut viewport = r024_viewport(context.clone(), source.clone(), near_views[0]);
            r024_prepare(&mut viewport, &metrics);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
                None,
                0,
            );
            let child = tree.add_child(root, Box::new(viewport), None, 0);
            tree.replace_widget_only(
                root,
                Box::new(
                    Panel::new(child)
                        .with_padding(0.0)
                        .with_background(crate::core::paint::Color::WHITE),
                ),
            );
            let mut control_key = None;
            for (view_index, view) in near_views.into_iter().enumerate() {
                let label = if view_index == 0 {
                    "CONTROL"
                } else {
                    "CLIPPED"
                };
                let view_revision = Viewport3DViewRevision::new(1 + view_index as u64);
                let qx = 2.0 * 128.0 / 255.0 - 1.0f64;
                let ideal_view_cosines = [17.5f64, 20.5].map(|y| {
                    let world_x = 1.0 / 32.0;
                    let world_y = (1.0 - 2.0 * y / 32.0) * 2.0f64.sqrt();
                    (2.0 - f64::from(sign) * (world_y + 2.0) - qx * world_x)
                        / ((qx * qx + 2.0).sqrt()
                            * (world_x * world_x + (world_y + 2.0).powi(2) + 4.0).sqrt())
                });
                std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                    "R024 C NEAR PREDECLARED N{n} H{sign} {label}: unchanged original={original}/C/normalRGBA[128,255,255,255]/material/L[0,.8,.6]/HDRcap4; view={view:?}; observe=false; ideal_source_NdotV(top,bottom)={ideal_view_cosines:?} (source calculation, not GPU telemetry); CONTROL both alpha1, CLIPPED top alpha1/bottom alpha0 WHITE; every interior H+red>=1/64 and H-RGB0, ImageH+red>H-red\n",
                )).unwrap();
                if view_index != 0 {
                    let viewport = tree
                        .node_mut(child)
                        .unwrap()
                        .widget
                        .as_any_mut()
                        .downcast_mut::<Viewport3D>()
                        .unwrap();
                    assert!(
                        viewport
                            .set_material_source_for_test(source.clone(), view_revision, view)
                            .unwrap()
                    );
                    r024_prepare(viewport, &metrics);
                }
                let _frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(34.0, 34.0)),
                    &Theme::default(),
                    &mut FontManagerTextEngine::new(),
                    &IconRegistry::new(&[]),
                    CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(34, 34), 1.0)
                        .unwrap(),
                );
                let viewport = tree_viewport(&tree, child);
                assert!(viewport.material_observation_for_test(surface).is_none());
                let status = viewport.status_for(surface).unwrap();
                assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
                let requested = status.requested_material().unwrap();
                let committed = status.committed_material().unwrap();
                assert!(Arc::ptr_eq(requested.source(), &source));
                assert!(Arc::ptr_eq(committed.source(), &source));
                assert_eq!(
                    committed.structural_revision(),
                    StructuralRevision::new(revision)
                );
                assert_eq!(committed.model_revision(), ModelRevision::new(revision));
                assert_eq!(committed.view(), view);
                assert_eq!(committed.view_revision(), view_revision);
                assert_eq!(committed.request_serial(), requested.request_serial());
                let serial = committed.request_serial().value();
                assert_eq!(serial, 1 + view_index as u64);
                let key = committed.target_key();
                assert_eq!(key, requested.target_key());
                assert_eq!(key.surface_id(), surface);
                assert_eq!(key.physical_render_extent(), PhysicalExtent::new(32, 32));
                assert_eq!(key.color_format(), wgpu::TextureFormat::Rgba16Float);
                assert_eq!(key.sample_count().value(), n);
                if let Some(control) = control_key {
                    assert_eq!(key, control);
                } else {
                    control_key = Some(key);
                }
                let front = viewport.target_texture_id_for_test(surface).unwrap();
                let points = [[16u32, 17u32], [16, 20]];
                let pixels = points.map(|[x, y]| {
                    read_r027_fp16_at(viewport.hdr_front_for_test(surface), &gpu, x, y)
                });
                renderer.drain_pending_image_registrations();
                let images = points.map(|[x, y]| {
                    renderer.render_registered_image_pixel_for_test(
                        front,
                        [(x as f32 + 0.5) / 32.0, (y as f32 + 0.5) / 32.0],
                        [1.0; 4],
                        wgpu::Color::WHITE,
                    )
                });
                std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                    "R024 C NEAR PRODUCTION device={} backend={:?} N{n} H{sign} {label}: observe=false original={original} SAME material93001/1 structural/model/direct/HDRrev{revision} viewrev{} request{serial} key={key:?} front#{front}; (16,17) FP16={:?}/WHITE Image={:?}; (16,20) FP16={:?}/WHITE Image={:?}\n",
                    adapter.name, adapter.backend, 1 + view_index, pixels[0], images[0], pixels[1], images[1],
                )).unwrap();
                for point in 0..2 {
                    assert_eq!(images[point][3], 255);
                    if view_index == 1 && point == 1 {
                        assert_eq!(pixels[point], [0.0; 4], "near-rejected N{n} H{sign}");
                        assert_eq!(images[point], [255; 4], "near-rejected WHITE N{n} H{sign}");
                    } else {
                        assert_eq!(
                            pixels[point][3], 1.0,
                            "covered {label} point{point} N{n} H{sign}"
                        );
                        if negative_uv {
                            assert_eq!(
                                pixels[point][..3],
                                [0.0; 3],
                                "interior H- {label} point{point} N{n}"
                            );
                            assert_eq!(
                                images[point][..3],
                                [0; 3],
                                "interior H- Image {label} point{point} N{n}"
                            );
                        } else {
                            assert!(
                                pixels[point][0] >= 1.0 / 64.0,
                                "preselected near H+ {label} point{point} N{n}: FP16={:?} Image={:?}",
                                pixels[point],
                                images[point]
                            );
                        }
                    }
                }
                assert_eq!(viewport.target_texture_id_for_test(surface), Some(front));
                near_images[sign_index][view_index] = images;
                let audit = custom_render_audit::snapshot();
                let usage = context.resource_usage().unwrap();
                let viewport = tree
                    .node_mut(child)
                    .unwrap()
                    .widget
                    .as_any_mut()
                    .downcast_mut::<Viewport3D>()
                    .unwrap();
                assert!(
                    !viewport
                        .set_material_source_for_test(source.clone(), view_revision, view)
                        .unwrap()
                );
                assert!(
                    !viewport
                        .prepare_custom_render(&metrics)
                        .front_publication_changed
                );
                assert_eq!(custom_render_audit::snapshot(), audit);
                assert_eq!(context.resource_usage().unwrap(), usage);
                assert_eq!(viewport.target_texture_id_for_test(surface), Some(front));
                assert_eq!(
                    viewport
                        .status_for(surface)
                        .unwrap()
                        .committed_material()
                        .unwrap()
                        .request_serial()
                        .value(),
                    serial
                );
            }
            drop(tree);
            drop(source);
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), (0, 0));
            let usage = context.resource_usage().unwrap();
            assert_eq!((usage.pending_requests, usage.pending_publications), (0, 0));
        }
        for (view_index, point_count) in [(0, 2), (1, 1)] {
            for point in 0..point_count {
                assert!(
                    near_images[0][view_index][point][0] > near_images[1][view_index][point][0],
                    "preselected near Image sign contrast N{n} view{view_index} point{point}"
                );
            }
        }

        // HAL-R024-S2-B-AUTHORED-SMOOTH-PRODUCTION-HANDEDNESS-01:
        // retain the exact B packets and all preceding A/B/C production cases.
        // This predeclared normal/light pair distinguishes B's original H sign
        // through production FP16/Image, without an observation attachment.
        let b_texture = context
            .register_texture(
                crate::three_d::Texture3D::try_new(
                    1,
                    1,
                    crate::three_d::TextureFormat3D::Rgba8Unorm,
                    vec![128, 191, 255, 255],
                )
                .unwrap(),
            )
            .unwrap();
        let mut b_material = PbrMaterialSource3D::defaults(94001, 1);
        b_material.sampling = crate::three_d::mip_sampling::SamplingFamily3D::V1;
        b_material.base_rgba = [0.5, 0.5, 0.5, 1.0];
        b_material.metallic = 0.0;
        b_material.roughness = 1.0;
        b_material.normal_scale = 1.0;
        b_material.emissive_rgb = [0.0; 3];
        b_material.alpha_mode = PbrAlphaMode3D::Opaque;
        b_material.double_sided = true;
        b_material.roles[1] = Some(PbrRoleBinding3D::V1 {
            texture: b_texture.handle().clone(),
            sampler: sampler.handle().clone(),
        });
        let b_material = context.register_pbr_material(b_material, None).unwrap();
        let mut b_images = [[0u8; 4]; 2];
        for (index, negative_uv) in [false, true].into_iter().enumerate() {
            let sign = if negative_uv { -1.0f32 } else { 1.0 };
            let (render, input) = r024_abc_fixture::packet(1, negative_uv);
            assert!(matches!(
                &input.triangles[0].frame,
                crate::three_d::pbr::PbrFrameCertificate3D::AuthoredSmooth { .. }
            ));
            assert!(
                input
                    .original
                    .signed_tangents
                    .iter()
                    .all(|t| *t == [1.0, 0.0, 0.0, sign])
            );
            for (vertex, original) in render.iter().zip(input.original.vertices.iter()) {
                assert_eq!(vertex.position, original.position);
                assert_eq!(vertex.normal, r024_abc_fixture::unit(original.normal));
                assert_eq!(vertex.tangent, [1.0, 0.0, 0.0, sign]);
                assert_eq!(Some(vertex.uv0), original.uv0);
                assert_eq!(vertex.color, [255; 4]);
            }
            let original = input.original.identity;
            let qx = 1.0 / 255.0f64;
            let qy = 127.0 / 255.0f64;
            let q_length = (qx * qx + qy * qy + 1.0).sqrt();
            let predicted_vertex_n_dot_l = input
                .original
                .vertices
                .iter()
                .map(|v| {
                    let normal = v.normal.map(f64::from);
                    let length = normal.iter().map(|x| x * x).sum::<f64>().sqrt();
                    let ny = normal[1] / length;
                    let nz = normal[2] / length;
                    ((-0.8 - 0.6 * f64::from(sign) * qy) * ny
                        + (0.6 - 0.8 * f64::from(sign) * qy) * nz)
                        / q_length
                })
                .collect::<Vec<_>>();
            if negative_uv {
                assert!(predicted_vertex_n_dot_l.iter().all(|v| *v > 0.12));
            } else {
                assert!(predicted_vertex_n_dot_l.iter().all(|v| *v < 0.0));
            }
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "R024 B HANDEDNESS PREDECLARED N{n} H{sign}: unchanged certified AuthoredSmooth original={original:?}/positions/normals/T+X/signed UV/corners; normalRGBA[128,191,255,255] scale1, q[1/255,127/255,1]; identity model; L[0,-.8,.6] E1; ideal source vertex NdotL={predicted_vertex_n_dot_l:?} (source calculation, not GPU telemetry); H+ negative, H- positive>.12, same sign through positive convex interpolation; observe=false target32x32 pixel(16,16); H+ FP16/ImageRGB0, H- FP16red>=1/128/ImageRed>H+; opaque alpha1/255\n",
            )).unwrap();
            let geometry =
                PbrGeometrySource3D::try_new_certified(render, GeometryIndices::Unindexed, input)
                    .unwrap();
            let geometry = context.register_pbr_geometry(geometry, None).unwrap();
            let revision = 108 + index as u64;
            let snapshot = context
                .admit_material_snapshot(
                    StructuralRevision::new(revision),
                    vec![MaterialPacketSource3D::PbrMaterial {
                        geometry,
                        material: b_material.clone(),
                        raster: RasterMode::DoubleSided,
                        stable_ordinal: 0,
                    }],
                )
                .unwrap();
            let model = context
                .admit_material_model(
                    snapshot.clone(),
                    ModelRevision::new(revision),
                    vec![r024_identity()],
                )
                .unwrap();
            let direct = Arc::new(DirectSource3D {
                identity: 94002,
                revision,
                meters_per_scene_unit: 1.0,
                directional: Some(Directional3D {
                    surface_to_source: [0.0, -0.8, 0.6],
                    irradiance: [1.0; 3],
                    shadow_far_m: 8.0,
                }),
                points: Arc::from([]),
                spots: Arc::from([]),
                snapshot: snapshot.clone(),
                model: model.clone(),
            });
            // r=1 response*cos<=2 and E1, with zero emission and no E/G,
            // retain the existing full ideal covered-output envelope cap4.
            let source = Arc::new(MaterialSceneSource3D {
                snapshot,
                model,
                hdr: crate::three_d::hdr::HdrSource3D {
                    identity: 94003,
                    revision,
                    exposure_ev: 0.0,
                    maximum_rgb: [4.0; 3],
                },
                samples: n,
                direct: Some(direct),
                observe: false,
                indirect: None,
            });
            let size = 32;
            let window_size = size + 2;
            let rect = RectF::new(0.0, 0.0, window_size as f32, window_size as f32);
            let mut compositor = Compositor::new(rect);
            let surface = compositor.create_surface(0, rect, SceneKey::BASE);
            renderer
                .register_headless_render_target(surface, (window_size, window_size), 1.0)
                .unwrap();
            let metrics = active_metrics_for_surface(surface, size, size, 1.0);
            let view = r025_view();
            let mut viewport = r024_viewport(context.clone(), source.clone(), view);
            r024_prepare(&mut viewport, &metrics);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
                None,
                0,
            );
            let child = tree.add_child(root, Box::new(viewport), None, 0);
            tree.replace_widget_only(
                root,
                Box::new(
                    Panel::new(child)
                        .with_padding(0.0)
                        .with_background(crate::core::paint::Color::WHITE),
                ),
            );
            let frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
                &mut tree,
                root,
                Constraints::tight(Size::new(window_size as f32, window_size as f32)),
                &Theme::default(),
                &mut FontManagerTextEngine::new(),
                &IconRegistry::new(&[]),
                CustomRenderTargetSnapshot::new(
                    surface,
                    PhysicalExtent::new(window_size, window_size),
                    1.0,
                )
                .unwrap(),
            );
            let viewport = tree_viewport(&tree, child);
            assert!(viewport.material_observation_for_test(surface).is_none());
            let status = viewport.status_for(surface).unwrap();
            assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
            let requested = status.requested_material().unwrap();
            let committed = status.committed_material().unwrap();
            assert!(Arc::ptr_eq(requested.source(), &source));
            assert!(Arc::ptr_eq(committed.source(), &source));
            assert_eq!(
                committed.structural_revision(),
                StructuralRevision::new(revision)
            );
            assert_eq!(committed.model_revision(), ModelRevision::new(revision));
            assert_eq!(
                committed.source().direct.as_ref().unwrap().revision,
                revision
            );
            assert_eq!(committed.source().hdr.revision, revision);
            assert_eq!(committed.view(), view);
            assert_eq!(committed.view_revision(), Viewport3DViewRevision::new(1));
            assert_eq!(requested.request_serial(), committed.request_serial());
            let request = committed.request_serial().value();
            assert!(request > 0);
            let key = committed.target_key();
            assert_eq!(requested.target_key(), key);
            assert_eq!(key.surface_id(), surface);
            assert_eq!(
                key.physical_render_extent(),
                PhysicalExtent::new(size, size)
            );
            assert_eq!(key.color_format(), wgpu::TextureFormat::Rgba16Float);
            assert_eq!(key.sample_count().value(), n);
            let front = viewport.target_texture_id_for_test(surface).unwrap();
            let pixel = read_r027_fp16_at(viewport.hdr_front_for_test(surface), &gpu, 16, 16);
            let admission = viewport.custom_render_admission().unwrap();
            let mut bindings = CustomRenderPresentationBindings::default();
            bindings
                .publish_for_target(
                    surface,
                    admission.presentation_id(),
                    admission.presentation_binding(front),
                )
                .unwrap();
            let mut scene = SceneGraph::new();
            scene.root = frame.scene_root;
            let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
                &std::collections::HashMap::from([(surface, scene)]),
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut bindings.begin_materialization_for_test(0),
                |_| 1.0,
                0,
            ).expect("scene must satisfy DrawPlan Build admission");
            renderer.drain_pending_image_registrations();
            let compiled = renderer
                .compile_multi(&plan)
                .unwrap()
                .expect_ready("native Compile must be ready");
            let image = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "R024 B HANDEDNESS PRODUCTION device={} backend={:?} wgpu25.0.2/Naga25.0.1 N{n} H{sign}: observe=false original={original:?} certified B; material94001/1 structural/model/direct/HDRrev{revision} request{request} key={key:?} front#{front}; FP16(16,16)={pixel:?}; registered ordinary WHITE Image={image:?}\n",
                adapter.name, adapter.backend,
            )).unwrap();
            assert!(pixel.iter().all(|v| v.is_finite()));
            assert_eq!(pixel[3], 1.0, "opaque covered B production N{n} H{sign}");
            assert_eq!(image[3], 255, "opaque ordinary B Image N{n} H{sign}");
            if negative_uv {
                assert!(
                    pixel[0] >= 1.0 / 128.0,
                    "preselected B H- lit N{n}: FP16={pixel:?} Image={image:?}"
                );
            } else {
                assert_eq!(pixel[..3], [0.0; 3], "B H+ N.L branch N{n}");
                assert_eq!(image, [0, 0, 0, 255], "B H+ ordinary Image N{n}");
            }
            let audit = custom_render_audit::snapshot();
            let usage = context.resource_usage().unwrap();
            let viewport = tree
                .node_mut(child)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<Viewport3D>()
                .unwrap();
            assert!(
                !viewport
                    .set_material_source_for_test(
                        source.clone(),
                        Viewport3DViewRevision::new(1),
                        view
                    )
                    .unwrap()
            );
            assert!(
                !viewport
                    .prepare_custom_render(&metrics)
                    .front_publication_changed
            );
            assert_eq!(custom_render_audit::snapshot(), audit);
            assert_eq!(context.resource_usage().unwrap(), usage);
            assert_eq!(viewport.target_texture_id_for_test(surface), Some(front));
            assert_eq!(
                viewport
                    .status_for(surface)
                    .unwrap()
                    .committed_material()
                    .unwrap()
                    .request_serial()
                    .value(),
                request
            );
            b_images[index] = image;
            drop(compiled);
            drop(tree);
            drop(source);
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), (0, 0));
            let usage = context.resource_usage().unwrap();
            assert_eq!((usage.pending_requests, usage.pending_publications), (0, 0));
        }
        assert!(
            b_images[1][0] > b_images[0][0],
            "preselected B H-/H+ ordinary Image contrast N{n}: {b_images:?}"
        );
    }
}

#[test]
fn material_writer_unlinked_truthful_source_family_fp16_image_n1_n4() {
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("non-test material writer proof requires an actual Device");
    let gpu = renderer.gpu_resources();
    let adapter = renderer.headless_adapter_for_test().clone();
    #[cfg(target_os = "macos")]
    assert_eq!(adapter.backend, wgpu::Backend::Metal);
    for n in [1, 4] {
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        // The old constructor's empty Legacy 1/1 cannot describe this real
        // Material triangle 2/2. The production setter must replace its family.
        let legacy = context
            .admit_render_snapshot(RenderSnapshotDescriptor::new(
                StructuralRevision::new(1),
                vec![],
            ))
            .unwrap();
        let legacy_model = context
            .admit_model_state(
                &legacy,
                ModelStateDescriptor::new(ModelRevision::new(1), vec![]),
            )
            .unwrap();
        let view = r024_view(2.0);
        let mut viewport = Viewport3D::new(
            context.clone(),
            Viewport3DViewRevision::new(1),
            view,
            legacy,
            legacy_model,
            SampleCount3D::ONE,
        )
        .unwrap();
        let mut material = PbrMaterialSource3D::defaults(91001, 1);
        material.emissive_rgb = [1.0, 0.5, 0.25];
        let source = r024_source(
            &context,
            super::three_d_geometry::r024_vertices(),
            material,
            n,
            false,
            r024_identity(),
            2,
        );
        assert!(
            viewport
                .set_material_source(source.clone(), Viewport3DViewRevision::new(1), view,)
                .unwrap()
        );
        assert!(
            !viewport
                .set_material_source(source.clone(), Viewport3DViewRevision::new(1), view,)
                .unwrap()
        );
        let rect = RectF::new(0.0, 0.0, 32.0, 32.0);
        let mut compositor = Compositor::new(rect);
        let surface = compositor.create_surface(0, rect, SceneKey::BASE);
        renderer
            .register_headless_render_target(surface, (32, 32), 1.0)
            .unwrap();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
            None,
            0,
        );
        let child = tree.add_child(root, Box::new(viewport), None, 0);
        tree.replace_widget_only(
            root,
            Box::new(
                Panel::new(child)
                    .with_padding(0.0)
                    .with_background(crate::core::paint::Color::WHITE),
            ),
        );
        let frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
            &mut tree,
            root,
            Constraints::tight(Size::new(32.0, 32.0)),
            &Theme::default(),
            &mut FontManagerTextEngine::new(),
            &IconRegistry::new(&[]),
            CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(32, 32), 1.0).unwrap(),
        );
        let viewport = tree_viewport(&tree, child);
        let status = viewport.status_for(surface).unwrap();
        assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
        assert!(status.requested().is_none() && status.committed().is_none());
        assert!(status.failure().is_none() && status.device_failure().is_none());
        let requested = status.requested_material().unwrap();
        let committed = status.committed_material().unwrap();
        assert_eq!(requested.request_serial(), committed.request_serial());
        assert_eq!(committed.structural_revision(), StructuralRevision::new(2));
        assert_eq!(committed.model_revision(), ModelRevision::new(2));
        assert_eq!(committed.view_revision(), Viewport3DViewRevision::new(1));
        assert_eq!(committed.view(), view);
        assert_eq!(committed.target_key().sample_count().value(), n);
        assert!(Arc::ptr_eq(committed.source(), &source));
        assert!(viewport.material_observation_for_test(surface).is_none());
        assert_eq!(viewport.target_statuses().len(), 1);
        let target = viewport.current_prepared_target().unwrap();
        assert_eq!(target.surface_id(), surface);
        assert_eq!(
            target.committed_ray(0.5, 0.5).unwrap().unwrap().origin(),
            view.pose().translation()
        );
        let domain = crate::three_d::LocalDomainId3::new(1);
        assert!(target.committed_domain(domain).is_none());
        assert!(
            target
                .committed_domain_ray(domain, 0.5, 0.5)
                .unwrap()
                .is_none()
        );
        let final_pixel = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
        for (actual, expected) in final_pixel.into_iter().zip([0.5, 1.0 / 3.0, 0.2, 1.0]) {
            assert!((actual - expected).abs() < 0.0003);
        }
        let admission = viewport.custom_render_admission().unwrap();
        let mut bindings = CustomRenderPresentationBindings::default();
        bindings
            .publish_for_target(
                surface,
                admission.presentation_id(),
                admission
                    .presentation_binding(viewport.target_texture_id_for_test(surface).unwrap()),
            )
            .unwrap();
        let mut scene = SceneGraph::new();
        scene.root = frame.scene_root;
        let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
            &std::collections::HashMap::from([(surface, scene)]),
            compositor.snapshot_multi(),
            &mut MeshCache::new(),
            &mut bindings.begin_materialization_for_test(0),
            |_| 1.0,
            0,
        ).expect("scene must satisfy DrawPlan Build admission");
        renderer.drain_pending_image_registrations();
        let compiled = renderer
            .compile_multi(&plan)
            .unwrap()
            .expect_ready("native Compile must be ready");
        let image = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
        for c in 0..3 {
            let encoded = f32::from(image[c]) / 255.0;
            let linear = if encoded <= 0.04045 {
                encoded / 12.92
            } else {
                ((encoded + 0.055) / 1.055).powf(2.4)
            };
            assert!((linear - final_pixel[c]).abs() < 0.01);
        }
        assert_eq!(image[3], 255);
        drop(compiled);
        let before = custom_render_audit::snapshot();
        let metrics = viewport
            .current_prepared_target()
            .unwrap()
            .metrics()
            .unwrap();
        let viewport = tree
            .node_mut(child)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<Viewport3D>()
            .unwrap();
        assert!(
            !viewport
                .prepare_custom_render(&metrics)
                .front_publication_changed
        );
        assert_eq!(custom_render_audit::snapshot(), before);
        std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
            "UNLINKED non-test owner N{n}: {adapter:?}; Material2/2 HDR700/2; FP16={final_pixel:?} Image={image:?}; public Legacy=None; warm GPU work=0\n",
        )).unwrap();
        drop(tree);
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
    }
}

#[test]
fn material_writer_last_good_families_target_currentness_and_retirement() {
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("material family/last-good proof requires an actual Device");
    let gpu = renderer.gpu_resources();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    let view = r024_view(2.0);
    let legacy = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, true);
    let mut viewport = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        legacy,
        SampleCount3D::ONE,
    )
    .unwrap();
    let rect = RectF::new(0.0, 0.0, 32.0, 32.0);
    let mut compositor = Compositor::new(rect);
    let surface = compositor.create_surface(0, rect, SceneKey::BASE);
    renderer
        .register_headless_render_target(surface, (32, 32), 1.0)
        .unwrap();
    let metrics = active_metrics_for_surface(surface, 32, 32, 1.0);
    viewport.prepare_custom_render(&metrics);
    let original = viewport
        .status_for(surface)
        .unwrap()
        .committed()
        .unwrap()
        .clone();
    let original_id = viewport.target_texture_id_for_test(surface).unwrap();
    assert_eq!(
        original.target_key().color_format(),
        wgpu::TextureFormat::Bgra8UnormSrgb
    );
    let image_scene = |presentation_id| {
        let mut scene = SceneBuilder::new();
        scene.push_target_bound_image(
            rect,
            presentation_id,
            RectF::new(0.0, 0.0, 1.0, 1.0),
            crate::core::scene::Color::WHITE,
            0,
            None,
        );
        scene.build()
    };
    let compose = |v: &Viewport3D, renderer: &mut WgpuRenderer| {
        let admission = v.custom_render_admission().unwrap();
        let mut bindings = CustomRenderPresentationBindings::default();
        bindings
            .publish_for_target(
                surface,
                admission.presentation_id(),
                admission.presentation_binding(v.target_texture_id_for_test(surface).unwrap()),
            )
            .unwrap();
        let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
            &std::collections::HashMap::from([(surface, image_scene(admission.presentation_id()))]),
            compositor.snapshot_multi(),
            &mut MeshCache::new(),
            &mut bindings.begin_materialization_for_test(0),
            |_| 1.0,
            0,
        ).expect("scene must satisfy DrawPlan Build admission");
        renderer.drain_pending_image_registrations();
        let compiled = renderer
            .compile_multi(&plan)
            .unwrap()
            .expect_ready("native Compile must be ready");
        render_compiled_surface_center_pixel(renderer, &compiled, surface)
    };
    let red = compose(&viewport, &mut renderer);
    assert_eq!(red, [255, 0, 0, 255]);
    let mut material = PbrMaterialSource3D::defaults(91002, 1);
    material.emissive_rgb = [0.0, 1.0, 0.0];
    let unrepresentable = ModelPlacement3::try_new(
        WorldPoint3::try_new(1.0e300, 0.0, 0.0).unwrap(),
        Orientation3::identity(),
        PositiveScale3::one(),
    )
    .unwrap();
    let candidate = r024_source(
        &context,
        super::three_d_geometry::r024_vertices(),
        material.clone(),
        1,
        false,
        unrepresentable,
        2,
    );
    viewport
        .set_material_source(candidate.clone(), Viewport3DViewRevision::new(1), view)
        .unwrap();
    let before = custom_render_audit::snapshot();
    let withdrawal = viewport.prepare_custom_render(&metrics);
    assert!(withdrawal.front_publication_changed);
    assert!(withdrawal.presentation_binding().is_none());
    assert_eq!(
        custom_render_audit::snapshot().custom_submissions,
        before.custom_submissions
    );
    let failed = viewport.status_for(surface).unwrap();
    assert_eq!(failed.state(), Viewport3DLifecycleState::ReadyWithoutCommit);
    assert!(failed.requested().is_none() && failed.committed().is_none());
    let requested = failed.requested_material().unwrap();
    assert_eq!(
        requested.target_key().color_format(),
        wgpu::TextureFormat::Rgba16Float
    );
    assert_ne!(requested.target_key(), original.target_key());
    assert_eq!(requested.model_revision(), ModelRevision::new(2));
    let failed_serial = requested.request_serial();
    assert!(Arc::ptr_eq(
        failed.requested_material().unwrap().source(),
        &candidate
    ));
    assert!(failed.committed_material().is_none());
    assert!(
        failed.failure().is_none(),
        "Material math failure has no invented legacy error"
    );
    assert!(matches!(
        viewport.material_failure_for_test(surface),
        Some(crate::three_d::pbr::PbrError3D::Math(_))
    ));
    assert!(viewport.target_texture_id_for_test(surface).is_none());
    assert!(
        viewport
            .current_prepared_target()
            .unwrap()
            .committed_ray(0.5, 0.5)
            .unwrap()
            .is_none()
    );
    // The old red texture may remain under deferred GPU custody, but no
    // current binding can expose it to the ordinary Image draw plan.
    let admission = viewport.custom_render_admission().unwrap();
    let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
        &std::collections::HashMap::from([(surface, image_scene(admission.presentation_id()))]),
        compositor.snapshot_multi(),
        &mut MeshCache::new(),
        &mut CustomRenderPresentationBindings::default().begin_materialization_for_test(0),
        |_| 1.0,
        0,
    ).expect("scene must satisfy DrawPlan Build admission");
    assert!(draw_plan_image_texture(&plan, surface).is_none());
    let failure = viewport.material_failure_for_test(surface).cloned();
    let unchanged_before = custom_render_audit::snapshot();
    let unchanged = viewport.prepare_custom_render(&metrics);
    assert!(!unchanged.front_publication_changed && unchanged.presentation_binding().is_none());
    assert_eq!(custom_render_audit::snapshot(), unchanged_before);
    assert_eq!(
        viewport.material_failure_for_test(surface),
        failure.as_ref()
    );
    assert_eq!(
        viewport
            .status_for(surface)
            .unwrap()
            .requested_material()
            .unwrap()
            .request_serial(),
        failed_serial
    );
    let valid = r024_source(
        &context,
        super::three_d_geometry::r024_vertices(),
        material.clone(),
        1,
        false,
        r024_identity(),
        3,
    );
    viewport
        .set_material_source(valid.clone(), Viewport3DViewRevision::new(1), view)
        .unwrap();
    r024_prepare(&mut viewport, &metrics);
    assert!(viewport.status_for(surface).unwrap().committed().is_none());
    let material_id = viewport.target_texture_id_for_test(surface).unwrap();
    assert_ne!(material_id, original_id);
    let green = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
    assert_eq!(green, [0.0, 0.5, 0.0, 1.0]);
    let committed = viewport
        .status_for(surface)
        .unwrap()
        .committed_material()
        .unwrap();
    assert!(Arc::ptr_eq(committed.source(), &valid));
    assert_eq!(committed.model_revision(), ModelRevision::new(3));
    assert_eq!(
        committed.target_key().color_format(),
        wgpu::TextureFormat::Rgba16Float
    );
    assert_eq!(committed.target_key().sample_count(), SampleCount3D::ONE);
    let green_image = compose(&viewport, &mut renderer);
    assert_eq!(green_image, [0, 188, 0, 255]);
    std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
        "TARGET FORMAT {:?}->{:?}: incompatible Legacy red {red:?} withdrawn, no binding/Image/ray; repeated failure stable; Material700/3 FP16={green:?} Image={green_image:?}\n",
        original.target_key().color_format(), committed.target_key().color_format(),
    )).unwrap();
    let other = active_metrics(91002, 24, 20, 1.0);
    r024_prepare(&mut viewport, &other);
    assert_eq!(viewport.target_statuses().len(), 2);
    let invalid = r024_source(
        &context,
        super::three_d_geometry::r024_vertices(),
        material.clone(),
        1,
        false,
        unrepresentable,
        4,
    );
    let moved_view = r024_view(3.0);
    viewport
        .set_material_source(invalid.clone(), Viewport3DViewRevision::new(2), moved_view)
        .unwrap();
    assert!(
        !viewport
            .prepare_custom_render(&metrics)
            .front_publication_changed
    );
    let failed = viewport.status_for(surface).unwrap();
    assert_eq!(failed.state(), Viewport3DLifecycleState::FailedWithLastGood);
    assert!(failed.requested().is_none() && failed.committed().is_none());
    assert_eq!(
        failed.requested_material().unwrap().target_key(),
        failed.committed_material().unwrap().target_key(),
    );
    assert!(Arc::ptr_eq(
        failed.requested_material().unwrap().source(),
        &invalid
    ));
    assert!(Arc::ptr_eq(
        failed.committed_material().unwrap().source(),
        &valid
    ));
    assert_eq!(
        failed.committed_material().unwrap().model_revision(),
        ModelRevision::new(3)
    );
    assert_eq!(
        failed.requested_material().unwrap().model_revision(),
        ModelRevision::new(4)
    );
    assert_eq!(
        viewport.target_texture_id_for_test(surface),
        Some(material_id)
    );
    assert_eq!(
        read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu),
        green
    );
    let current = viewport.current_prepared_target().unwrap();
    let last_good_ray = current.committed_ray(0.25, 0.75).unwrap().unwrap();
    assert_eq!(
        last_good_ray,
        view.ray_for_committed_extent(32, 32, 0.25, 0.75).unwrap()
    );
    assert_ne!(
        last_good_ray,
        moved_view
            .ray_for_committed_extent(32, 32, 0.25, 0.75)
            .unwrap()
    );
    assert!(Arc::ptr_eq(
        viewport
            .status_for(other.surface_id)
            .unwrap()
            .committed_material()
            .unwrap()
            .source(),
        &valid
    ));
    let mut inactive = metrics;
    inactive.activity = CustomRenderActivity::Inactive;
    assert!(
        viewport
            .prepare_custom_render(&inactive)
            .front_publication_changed
    );
    let status = viewport.status_for(surface).unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::Inactive);
    assert!(status.requested().is_none() && status.committed().is_none());
    assert!(status.requested_material().is_some() && status.committed_material().is_none());
    assert!(
        viewport
            .current_prepared_target()
            .unwrap()
            .committed_ray(0.5, 0.5)
            .unwrap()
            .is_none()
    );
    let restored = r024_source(
        &context,
        super::three_d_geometry::r024_vertices(),
        material,
        1,
        false,
        r024_identity(),
        5,
    );
    viewport
        .set_material_source(restored.clone(), Viewport3DViewRevision::new(2), moved_view)
        .unwrap();
    r024_prepare(&mut viewport, &metrics);
    let restore_id = viewport.target_texture_id_for_test(surface).unwrap();
    assert_ne!(restore_id, material_id);
    let resized = active_metrics_for_surface(surface, 40, 32, 1.0);
    r024_prepare(&mut viewport, &resized);
    assert_ne!(
        viewport.target_texture_id_for_test(surface),
        Some(restore_id)
    );
    assert_eq!(
        viewport
            .status_for(surface)
            .unwrap()
            .committed_material()
            .unwrap()
            .target_key()
            .physical_render_extent(),
        PhysicalExtent::new(40, 32)
    );
    assert!(
        viewport
            .set_material_source(valid, Viewport3DViewRevision::new(2), moved_view)
            .is_err()
    );
    assert!(
        viewport
            .set_material_source(restored.clone(), Viewport3DViewRevision::new(1), view)
            .is_err()
    );
    assert!(
        viewport
            .set_material_source(restored, Viewport3DViewRevision::new(2), view)
            .is_err()
    );
    let before = custom_render_audit::snapshot();
    assert!(
        !viewport
            .prepare_custom_render(&resized)
            .front_publication_changed
    );
    assert_eq!(custom_render_audit::snapshot(), before);
    viewport.on_unmount();
    assert!(
        viewport
            .target_statuses()
            .all(|t| t.status().state() == Viewport3DLifecycleState::Retired
                && t.status().committed_material().is_none()
                && t.status().committed().is_none())
    );
    renderer.drain_pending_image_registrations();
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    assert_eq!(context.target_charges_for_test(), (0, 0));
}

fn r024_identity() -> ModelPlacement3 {
    ModelPlacement3::try_new(
        WorldPoint3::origin(),
        Orientation3::identity(),
        PositiveScale3::try_new(1.0, 1.0, 1.0).unwrap(),
    )
    .unwrap()
}

pub(super) fn r025_view() -> ViewDescriptor3 {
    ViewDescriptor3::new(
        RigidPose3::new(
            WorldPoint3::try_new(0.0, 0.0, 2.0).unwrap(),
            Orientation3::identity(),
        ),
        crate::three_d::OrthographicProjection::try_new(2.0, 0.1, 10.0)
            .unwrap()
            .into(),
    )
}

#[test]
fn pbr_direct_warm_fov_coarse_receipt_n1_n4() {
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    assert_eq!(
        renderer.headless_adapter_for_test().backend,
        wgpu::Backend::Metal
    );
    let gpu = renderer.gpu_resources();
    let view = |degrees: f32| {
        ViewDescriptor3::new(
            r025_view().pose(),
            PerspectiveProjection::try_finite(degrees.to_radians(), 0.1, 10.0)
                .unwrap()
                .into(),
        )
    };
    for (n, mask) in [1, 4]
        .into_iter()
        .flat_map(|n| [false, true].map(move |mask| (n, mask)))
    {
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let source = if mask {
            use super::three_d_context::r028_fixture as producer;
            use crate::three_d::mip_sampling::{MipMin3D, MipRole3D, SamplingFamily3D};
            let base = r028_role(
                &context,
                producer::produce(MipRole3D::MaskBase, 2, 2, vec![255; 16], 28910, 1, true),
                28920,
                MipMin3D::LinearMipLinear,
                crate::three_d::SamplerFilterMode::Linear,
                crate::three_d::SamplerAddressMode::ClampToEdge,
                crate::three_d::SamplerAddressMode::ClampToEdge,
            );
            let mut material = PbrMaterialSource3D::defaults(28900, 1);
            material.sampling = SamplingFamily3D::V2;
            material.alpha_mode = PbrAlphaMode3D::Mask;
            material.roles[0] = Some(base.0);
            material.metallic = 0.0;
            material.roughness = 1.0;
            let mut scene = r024_source(
                &context,
                r028_quad([1.0; 2], [0.0; 2]),
                material,
                n,
                false,
                r024_identity(),
                1,
            );
            let s = Arc::get_mut(&mut scene).unwrap();
            s.hdr.maximum_rgb = [64.0; 3];
            s.direct = Some(Arc::new(crate::three_d::direct_shadow::DirectSource3D {
                identity: 28930,
                revision: 1,
                meters_per_scene_unit: 1.0,
                directional: Some(crate::three_d::direct_shadow::Directional3D {
                    surface_to_source: [0.0, 0.0, 1.0],
                    irradiance: [1.0; 3],
                    shadow_far_m: 8.0,
                }),
                points: Arc::from([]),
                spots: Arc::from([]),
                snapshot: s.snapshot.clone(),
                model: s.model.clone(),
            }));
            scene
        } else {
            r028_presence_scene(&context, n, 1)
        };
        let metrics = active_metrics(82400 + u64::from(n) * 2 + u64::from(mask), 32, 32, 1.0);
        let surface = metrics.surface_id;
        use crate::three_d::direct_shadow::DirectSource3D;
        let validations = || {
            let (direct, mr_scans) = DirectSource3D::full_validation_counts_for_test();
            (
                MaterialSceneSource3D::full_validation_count_for_test(),
                direct,
                mr_scans,
            )
        };
        let initial_counts = validations();
        let mut viewport = Viewport3D::new_pbr(
            context.clone(),
            crate::three_d::PbrScene3D(source.clone()),
            Viewport3DViewRevision::new(1),
            view(56.0),
        )
        .unwrap();
        let admitted = validations();
        assert_eq!(
            admitted,
            (
                initial_counts.0 + 1,
                initial_counts.1 + 1,
                initial_counts.2 + usize::from(!mask)
            )
        );
        assert_eq!(
            std::mem::size_of::<crate::three_d::pbr::ValidatedMaterialSceneSource3D>(),
            std::mem::size_of::<Arc<MaterialSceneSource3D>>()
        );
        assert!(viewport.pbr_timing_for_test().is_none());
        assert!(viewport.pbr_coarse_timing_for_test().is_none());
        viewport.set_pbr_coarse_timing_for_test(true);
        viewport.set_pbr_timing_for_test(false);
        assert!(viewport.pbr_coarse_timing_for_test().is_some());
        r024_prepare(&mut viewport, &metrics);
        assert_eq!(
            validations(),
            admitted,
            "cold producer repeated source admission"
        );
        assert!(!viewport.pbr_coarse_timing_for_test().unwrap().complete);
        viewport.set_pbr_timing_for_test(true);
        viewport.set_pbr_coarse_timing_for_test(false);
        assert!(viewport.pbr_timing_for_test().is_some());
        assert!(viewport.pbr_coarse_timing_for_test().is_none());
        viewport.set_pbr_coarse_timing_for_test(true);
        assert!(viewport.pbr_timing_for_test().is_none());
        assert!(viewport.pbr_coarse_timing_for_test().is_some());
        viewport.set_pbr_timing_for_test(false);
        assert!(viewport.pbr_coarse_timing_for_test().is_some());
        viewport.set_pbr_coarse_timing_for_test(false);

        let mut revision = 1;
        // Test-only completion observation warms two real retained slots. It is
        // outside every measured preparation and is not runtime maintenance.
        for fov in [52.0, 48.0, 44.0, 48.0] {
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            revision += 1;
            viewport
                .set_material_source(
                    source.clone(),
                    Viewport3DViewRevision::new(revision),
                    view(fov),
                )
                .unwrap();
            r024_prepare(&mut viewport, &metrics);
        }
        assert_eq!(viewport.capacity_counts_for_test(surface).0, 2);
        let mut baseline = None;
        let mut detailed = None;
        for mode in ["OFF", "DETAILED", "COARSE"] {
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            match mode {
                "DETAILED" => viewport.set_pbr_timing_for_test(true),
                "COARSE" => viewport.set_pbr_coarse_timing_for_test(true),
                _ => {}
            }
            revision += 1;
            let requested = Viewport3DViewRevision::new(revision);
            viewport
                .set_material_source(source.clone(), requested, view(40.0))
                .unwrap();
            std::io::Write::write_fmt(
                &mut std::io::stderr(),
                format_args!("PBR_COARSE_CONTROL N={n} mask={mask} mode={mode} BEGIN\n"),
            )
            .unwrap();
            r024_prepare(&mut viewport, &metrics);
            std::io::Write::write_fmt(
                &mut std::io::stderr(),
                format_args!("PBR_COARSE_CONTROL N={n} mask={mask} mode={mode} END\n"),
            )
            .unwrap();
            let tuple = viewport
                .status_for(surface)
                .unwrap()
                .committed_material()
                .unwrap();
            assert_eq!(tuple.view_revision(), requested);
            assert!(Arc::ptr_eq(tuple.source(), &source));
            match mode {
                "OFF" => {
                    assert!(viewport.pbr_timing_for_test().is_none());
                    assert!(viewport.pbr_coarse_timing_for_test().is_none());
                }
                "DETAILED" => {
                    let t = viewport.pbr_timing_for_test().unwrap();
                    assert!(t.complete && t.raster.capacity_reused);
                    assert_no_runtime_gpu_model(&t.raster);
                    assert!(t.raster.direct_projection_partition_complete);
                    assert!(viewport.pbr_coarse_timing_for_test().is_none());
                    detailed = Some(t.raster);
                }
                "COARSE" => {
                    let t = viewport.pbr_coarse_timing_for_test().unwrap();
                    assert!(viewport.pbr_timing_for_test().is_none());
                    assert!(t.complete && t.capacity_reused);
                    assert_eq!(t.target_key, Some(tuple.target_key()));
                    assert_eq!(t.view_revision, Some(requested));
                    assert_eq!(t.request_serial, Some(tuple.request_serial()));
                    assert_eq!(
                        t.source_identity,
                        Some((source.hdr.identity, source.hdr.revision))
                    );
                    assert_eq!(t.structural_revision, Some(tuple.structural_revision()));
                    assert_eq!(t.model_revision, Some(tuple.model_revision()));
                    let d = source.direct.as_ref().unwrap();
                    assert_eq!(t.direct_identity, Some((d.identity, d.revision)));
                    let d = detailed.unwrap();
                    assert_eq!(
                        (
                            t.main_uv_packets,
                            t.main_uv_qualified,
                            t.main_uv_excluded,
                            t.main_uv_conditioned,
                            t.shadow_uv_triangles,
                            t.shadow_faces
                        ),
                        (
                            d.main_uv_packets,
                            d.main_uv_qualified,
                            d.main_uv_excluded,
                            d.main_uv_conditioned,
                            d.shadow_triangles,
                            d.shadow_faces
                        )
                    );
                    assert_eq!(t.shadow_faces, 3);
                    assert_eq!(t.shadow_uv_triangles, 0);
                    assert_eq!(
                        (t.packet_vertex_projection, t.uv_main, t.uv_shadow),
                        (
                            std::time::Duration::ZERO,
                            std::time::Duration::ZERO,
                            std::time::Duration::ZERO
                        )
                    );
                    let raster_phases =
                        t.packet_vertex_projection + t.uv_main + t.direct_projection + t.uv_shadow;
                    assert_eq!(
                        raster_phases + t.raster_unattributed.unwrap(),
                        t.raster_total
                    );
                    assert!(
                        t.render_total
                            >= t.prepare_validation
                                + t.raster_total
                                + t.hdr_total
                                + t.material_commit
                    );
                    assert!(t.active_total >= t.render_total + t.publication);
                    assert!(t.preparation_total >= t.active_total);
                    assert!(t.request_total >= t.request_validation);
                    std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                        "PBR_COARSE_RECEIPT N={n} mask={mask} serial={} revision={} vertex_ns={} uv_main_ns={} direct_ns={} shadow_uv_ns={} raster_unattributed_ns={} raster_total_ns={} validation_ns={} hdr_ns={} commit_ns={} render_total_ns={} publication_ns={} active_total_ns={} preparation_total_ns={} request_ns={} request_validation_ns={} packets={} qualified={} excluded={} conditioned={} shadow_triangles={} faces={}\n",
                        tuple.request_serial().value(), revision, t.packet_vertex_projection.as_nanos(), t.uv_main.as_nanos(), t.direct_projection.as_nanos(), t.uv_shadow.as_nanos(), t.raster_unattributed.unwrap().as_nanos(), t.raster_total.as_nanos(), t.prepare_validation.as_nanos(), t.hdr_total.as_nanos(), t.material_commit.as_nanos(), t.render_total.as_nanos(), t.publication.as_nanos(), t.active_total.as_nanos(), t.preparation_total.as_nanos(), t.request_total.as_nanos(), t.request_validation.as_nanos(), t.main_uv_packets, t.main_uv_qualified, t.main_uv_excluded, t.main_uv_conditioned, t.shadow_uv_triangles, t.shadow_faces)).unwrap();
                }
                _ => unreachable!(),
            }
            // Observation is after the receipt, outside its CPU intervals.
            let proof = viewport.direct_proof_for_test(surface).unwrap();
            let pixel =
                read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu).map(f32::to_bits);
            renderer.drain_pending_image_registrations();
            let image = renderer.render_registered_image_pixel_for_test(
                viewport.target_texture_id_for_test(surface).unwrap(),
                [0.5; 2],
                [1.0; 4],
                wgpu::Color::WHITE,
            );
            if let Some((packed, witnesses, fp16, registered)) = &baseline {
                assert_eq!(&proof.packed, packed);
                assert_eq!(&proof.witnesses, witnesses);
                assert_eq!(&pixel, fp16);
                assert_eq!(&image, registered);
            } else {
                baseline = Some((proof.packed, proof.witnesses, pixel, image));
            }
            let audit = custom_render_audit::snapshot();
            r024_prepare(&mut viewport, &metrics);
            assert_eq!(audit, custom_render_audit::snapshot());
            if mode == "COARSE" {
                let t = viewport.pbr_coarse_timing_for_test().unwrap();
                assert!(!t.complete && t.request_serial.is_none());
                assert_eq!(
                    (t.raster_total, t.uv_main, t.hdr_total),
                    (
                        std::time::Duration::ZERO,
                        std::time::Duration::ZERO,
                        std::time::Duration::ZERO
                    )
                );
            }
            viewport.set_pbr_timing_for_test(false);
            viewport.set_pbr_coarse_timing_for_test(false);
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            revision += 1;
            viewport
                .set_material_source(
                    source.clone(),
                    Viewport3DViewRevision::new(revision),
                    view(44.0),
                )
                .unwrap();
            r024_prepare(&mut viewport, &metrics);
        }
        assert_eq!(
            validations(),
            admitted,
            "same-source FOV repeated source admission"
        );
        let original_basis = viewport.direct_proof_for_test(surface).unwrap();
        let successor = |hdr| {
            Arc::new(MaterialSceneSource3D {
                snapshot: source.snapshot.clone(),
                model: source.model.clone(),
                samples: n,
                direct: source.direct.clone(),
                indirect: None,
                observe: false,
                hdr,
            })
        };
        let mut hdr = source.hdr.clone();
        hdr.revision += 1;
        let mut invalid_hdr = hdr.clone();
        invalid_hdr.maximum_rgb[1] = 0.0;
        let invalid_source = successor(invalid_hdr);
        let expected = invalid_source.validate(&context).unwrap_err();
        let before = validations();
        let old_tuple = viewport
            .status_for(surface)
            .unwrap()
            .committed_material()
            .unwrap()
            .clone();
        let old_front = viewport.target_texture_id_for_test(surface);
        assert_eq!(
            viewport
                .set_material_source(
                    invalid_source,
                    Viewport3DViewRevision::new(revision + 1),
                    view(56.0)
                )
                .unwrap_err(),
            expected
        );
        assert_eq!(
            validations(),
            (before.0 + 1, before.1 + 1, before.2 + usize::from(!mask))
        );
        assert_eq!(viewport.target_texture_id_for_test(surface), old_front);
        let audit = custom_render_audit::snapshot();
        r024_prepare(&mut viewport, &metrics);
        assert_eq!(audit, custom_render_audit::snapshot());
        assert_eq!(
            viewport
                .status_for(surface)
                .unwrap()
                .committed_material()
                .unwrap()
                .request_serial(),
            old_tuple.request_serial()
        );
        let next = successor(hdr);
        assert!(!Arc::ptr_eq(&source, &next));
        assert!(Arc::ptr_eq(&source.snapshot, &next.snapshot));
        assert!(Arc::ptr_eq(&source.model, &next.model));
        assert!(Arc::ptr_eq(
            source.direct.as_ref().unwrap(),
            next.direct.as_ref().unwrap()
        ));
        let before = validations();
        revision += 1;
        viewport
            .set_material_source(
                next.clone(),
                Viewport3DViewRevision::new(revision),
                view(56.0),
            )
            .unwrap();
        let next_admitted = validations();
        assert_eq!(
            next_admitted,
            (before.0 + 1, before.1 + 1, before.2 + usize::from(!mask))
        );
        viewport.set_pbr_timing_for_test(true);
        r024_prepare(&mut viewport, &metrics);
        assert_eq!(validations(), next_admitted);
        assert!(
            original_basis.same_source_basis(&viewport.direct_proof_for_test(surface).unwrap())
        );
        let mut counts = next_admitted;
        for fov in [52.0, 48.0, 44.0, 48.0] {
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            revision += 1;
            viewport.set_pbr_timing_for_test(true);
            viewport
                .set_material_source(
                    next.clone(),
                    Viewport3DViewRevision::new(revision),
                    view(fov),
                )
                .unwrap();
            r024_prepare(&mut viewport, &metrics);
            assert_eq!(
                validations(),
                counts,
                "HDR successor repeated a full source/MR scan"
            );
            let tuple = viewport
                .status_for(surface)
                .unwrap()
                .committed_material()
                .unwrap();
            assert!(Arc::ptr_eq(tuple.source(), &next));
            assert_eq!(tuple.source().hdr.revision, 2);
            assert_eq!(tuple.view_revision(), Viewport3DViewRevision::new(revision));
            let receipt = viewport.pbr_timing_for_test().unwrap();
            assert!(receipt.complete && receipt.raster.direct_source_validation_reused);
            assert_eq!(receipt.raster.shadow_faces, 3);
            assert_no_runtime_gpu_model(&receipt.raster);
            if receipt.raster.capacity_reused {
                assert_eq!(receipt.raster.gpu_creations, [0; 5]);
            }
            let current = viewport.direct_proof_for_test(surface).unwrap();
            assert!(original_basis.same_source_basis(&current));
            assert_eq!(current.faces, [0, 1, 2]);
            let actual =
                read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu).map(f32::to_bits);
            renderer.drain_pending_image_registrations();
            let actual_image = renderer.render_registered_image_pixel_for_test(
                viewport.target_texture_id_for_test(surface).unwrap(),
                [0.5; 2],
                [1.0; 4],
                wgpu::Color::WHITE,
            );
            let mut reference = r024_viewport(context.clone(), next.clone(), view(fov));
            r024_prepare(&mut reference, &metrics);
            let expected = reference.direct_proof_for_test(surface).unwrap();
            assert_eq!(current.packed, expected.packed);
            assert_eq!(current.witnesses, expected.witnesses);
            assert_eq!(
                actual,
                read_r027_fp16(reference.hdr_front_for_test(surface), &gpu).map(f32::to_bits)
            );
            renderer.drain_pending_image_registrations();
            assert_eq!(
                actual_image,
                renderer.render_registered_image_pixel_for_test(
                    reference.target_texture_id_for_test(surface).unwrap(),
                    [0.5; 2],
                    [1.0; 4],
                    wgpu::Color::WHITE
                )
            );
            // A separate owner has a separate first source admission; it is
            // outside the source-generation count for this viewport.
            assert_eq!(
                validations(),
                (counts.0 + 1, counts.1 + 1, counts.2 + usize::from(!mask))
            );
            counts = validations();
        }
        let source = next;
        let invalid = Arc::new(MaterialSceneSource3D {
            snapshot: source.snapshot.clone(),
            model: source.model.clone(),
            samples: n,
            direct: source.direct.clone(),
            indirect: None,
            observe: false,
            hdr: crate::three_d::hdr::HdrSource3D {
                exposure_ev: f32::NAN,
                ..source.hdr.clone()
            },
        });
        let old = viewport
            .status_for(surface)
            .unwrap()
            .committed_material()
            .unwrap()
            .request_serial();
        let audit = custom_render_audit::snapshot();
        let off_error = viewport
            .set_material_source(
                invalid.clone(),
                Viewport3DViewRevision::new(revision + 1),
                view(40.0),
            )
            .unwrap_err();
        viewport.set_pbr_coarse_timing_for_test(true);
        assert_eq!(
            viewport
                .set_material_source(
                    invalid,
                    Viewport3DViewRevision::new(revision + 1),
                    view(40.0)
                )
                .unwrap_err(),
            off_error
        );
        assert!(!viewport.pbr_coarse_timing_for_test().unwrap().complete);
        assert!(viewport.pbr_timing_for_test().is_none());
        assert_eq!(
            old,
            viewport
                .status_for(surface)
                .unwrap()
                .committed_material()
                .unwrap()
                .request_serial()
        );
        assert_eq!(audit, custom_render_audit::snapshot());
    }
}

#[test]
fn pbr_direct_warm_fov_retained_capacity_encoder_bound_n1_n4() {
    fn depth_layers(
        gpu: &crate::renderer::wgpu_renderer::GpuResources,
        texture: &wgpu::Texture,
    ) -> Vec<u8> {
        let bytes = 1024u64 * 1024 * 3 * 4;
        let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("current three directional depth faces"),
            size: bytes,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::DepthOnly,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4096),
                    rows_per_image: Some(1024),
                },
            },
            wgpu::Extent3d {
                width: 1024,
                height: 1024,
                depth_or_array_layers: 3,
            },
        );
        gpu.queue.submit([encoder.finish()]);
        let (send, receive) = std::sync::mpsc::channel();
        readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                send.send(result).unwrap();
            });
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        receive.recv().unwrap().unwrap();
        let result = readback.slice(..).get_mapped_range().to_vec();
        readback.unmap();
        result
    }
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    assert_eq!(
        renderer.headless_adapter_for_test().backend,
        wgpu::Backend::Metal
    );
    assert_eq!(renderer.headless_adapter_for_test().name, "Apple M4 Max");
    let gpu = renderer.gpu_resources();
    let view = |degrees: f32| {
        ViewDescriptor3::new(
            r025_view().pose(),
            PerspectiveProjection::try_finite(degrees.to_radians(), 0.1, 10.0)
                .unwrap()
                .into(),
        )
    };
    for n in [1, 4] {
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let source = r025_source(&context, n, 0, 1.0);
        let rect = RectF::new(0.0, 0.0, 32.0, 32.0);
        let mut compositor = Compositor::new(rect);
        let surface = compositor.create_surface(0, rect, SceneKey::BASE);
        renderer
            .register_headless_render_target(surface, (32, 32), 1.0)
            .unwrap();
        let metrics = active_metrics_for_surface(surface, 32, 32, 1.0);
        let mut viewport = r024_viewport(context.clone(), source.clone(), view(56.0));
        r024_prepare(&mut viewport, &metrics);
        let initial = viewport.capacity_objects_for_test(surface).unwrap();
        let mut objects = vec![initial];
        let mut serial = viewport
            .status_for(surface)
            .unwrap()
            .committed_material()
            .unwrap()
            .request_serial();
        // No readback or blocking poll occurs between these overlapping requests.
        for (i, fov) in [52.0, 48.0, 44.0, 48.0].into_iter().enumerate() {
            viewport.set_pbr_timing_for_test(true);
            let revision = Viewport3DViewRevision::new(2 + i as u64);
            viewport
                .set_material_source(source.clone(), revision, view(fov))
                .unwrap();
            r024_prepare(&mut viewport, &metrics);
            let committed = viewport
                .status_for(surface)
                .unwrap()
                .committed_material()
                .unwrap();
            assert_eq!(committed.view_revision(), revision);
            assert!(committed.request_serial() > serial);
            serial = committed.request_serial();
            let current = viewport.capacity_objects_for_test(surface).unwrap();
            assert_ne!(
                current.buffers,
                objects.last().unwrap().buffers,
                "current generation was overwritten"
            );
            assert_ne!(current.textures, objects.last().unwrap().textures);
            let t = viewport.pbr_timing_for_test().unwrap();
            assert!(t.complete);
            assert_eq!(t.raster.shadow_faces, 3);
            assert!(
                current.staging.is_some(),
                "selected path did not own a staging slot"
            );
            if t.raster.capacity_reused {
                assert_eq!(t.raster.gpu_creations, [0; 5]);
            }
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "PBR_CAPACITY_FIXTURE N{n} fov={fov} reused={} creates={:?} slots={} ready={} faces={}\n",
                t.raster.capacity_reused,
                t.raster.gpu_creations,
                t.raster.capacity_slots,
                t.raster.capacity_ready_revision,
                t.raster.shadow_faces
            )).unwrap();
            objects.push(current);
        }
        assert!(viewport.capacity_counts_for_test(surface).0 >= 2);
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        viewport.set_pbr_timing_for_test(true);
        viewport
            .set_material_source(source.clone(), Viewport3DViewRevision::new(6), view(40.0))
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        let reused = viewport.capacity_objects_for_test(surface).unwrap();
        let previous = objects
            .iter()
            .find(|p| p.buffers == reused.buffers)
            .expect("existing capacity handle not reused");
        assert_eq!(previous.bindings, reused.bindings);
        assert_eq!(previous.textures, reused.textures);
        assert_eq!(previous.views, reused.views);
        assert_eq!(previous.sampler, reused.sampler);
        assert_eq!(
            previous.cpu, reused.cpu,
            "immutable packet/role packing was rebuilt"
        );
        if previous.staging.is_some() {
            assert_eq!(previous.staging, reused.staging);
        }
        assert!(
            viewport
                .pbr_timing_for_test()
                .unwrap()
                .raster
                .capacity_reused
        );
        assert_eq!(
            viewport.pbr_timing_for_test().unwrap().raster.gpu_creations,
            [0; 5]
        );
        let proof = viewport.direct_proof_for_test(surface).unwrap();
        let pixel = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
        let mut fresh = r024_viewport(context.clone(), source.clone(), view(40.0));
        let other = compositor.create_surface(1, rect, SceneKey::BASE);
        renderer
            .register_headless_render_target(other, (32, 32), 1.0)
            .unwrap();
        let other_metrics = active_metrics_for_surface(other, 32, 32, 1.0);
        r024_prepare(&mut fresh, &other_metrics);
        let fresh_proof = fresh.direct_proof_for_test(other).unwrap();
        assert_eq!(
            proof.packed, fresh_proof.packed,
            "Light608/Shadow1984 changed"
        );
        assert_eq!(
            proof.witnesses, fresh_proof.witnesses,
            "candidate/depth witnesses changed"
        );
        assert_eq!(
            depth_layers(&gpu, &reused.textures[0]),
            depth_layers(
                &gpu,
                &fresh.capacity_objects_for_test(other).unwrap().textures[0]
            ),
            "all current shadow texels differ from fresh complete rendering"
        );
        assert_eq!(
            pixel.map(f32::to_bits),
            read_r027_fp16(fresh.hdr_front_for_test(other), &gpu).map(f32::to_bits)
        );
        let fresh_objects = fresh.capacity_objects_for_test(other).unwrap();
        assert_ne!(fresh_objects.buffers, reused.buffers);
        assert_ne!(fresh_objects.textures, reused.textures);
        renderer.drain_pending_image_registrations();
        let image = |v: &Viewport3D, surface, renderer: &WgpuRenderer| {
            renderer.render_registered_image_pixel_for_test(
                v.target_texture_id_for_test(surface).unwrap(),
                [16.5 / 32.0; 2],
                [1.0; 4],
                wgpu::Color::WHITE,
            )
        };
        assert_eq!(
            image(&viewport, surface, &renderer),
            image(&fresh, other, &renderer)
        );
        let stable = custom_render_audit::snapshot();
        let usage = context.resource_usage().unwrap();
        r024_prepare(&mut viewport, &metrics);
        assert_eq!(stable, custom_render_audit::snapshot());
        assert_eq!(usage, context.resource_usage().unwrap());
        viewport.set_pbr_timing_for_test(true);
        viewport
            .set_material_source(source.clone(), Viewport3DViewRevision::new(7), view(38.0))
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        let second_reuse = viewport.capacity_objects_for_test(surface).unwrap();
        let original = objects
            .iter()
            .find(|p| p.staging.is_some() && p.buffers == second_reuse.buffers)
            .expect("a previously submitted staging slot was not rearmed");
        assert_eq!(
            original, &second_reuse,
            "real staging/buffer/binding/map identity changed"
        );
        assert_eq!(
            viewport.pbr_timing_for_test().unwrap().raster.gpu_creations,
            [0; 5]
        );
        let pixel = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
        drop(second_reuse);
        // An invalid current view is refused before touching the retained front.
        let old = viewport.target_texture_id_for_test(surface);
        let bad = ViewDescriptor3::new(
            RigidPose3::new(
                WorldPoint3::try_new(1.0e300, 0.0, 2.0).unwrap(),
                Orientation3::identity(),
            ),
            view(40.0).projection(),
        );
        viewport
            .set_material_source(source.clone(), Viewport3DViewRevision::new(8), bad)
            .unwrap();
        viewport.prepare_custom_render(&metrics);
        assert!(viewport.material_failure_for_test(surface).is_some());
        assert_eq!(viewport.target_texture_id_for_test(surface), old);
        assert_eq!(
            viewport
                .status_for(surface)
                .unwrap()
                .committed_material()
                .unwrap()
                .view_revision(),
            Viewport3DViewRevision::new(7)
        );
        assert_eq!(
            pixel.map(f32::to_bits),
            read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu).map(f32::to_bits)
        );
        viewport
            .set_material_source(source.clone(), Viewport3DViewRevision::new(9), view(42.0))
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        let reused_revision = Arc::new(MaterialSceneSource3D {
            hdr: crate::three_d::hdr::HdrSource3D {
                exposure_ev: -0.0,
                ..source.hdr.clone()
            },
            snapshot: source.snapshot.clone(),
            model: source.model.clone(),
            direct: source.direct.clone(),
            samples: n,
            indirect: None,
            observe: false,
        });
        let old = viewport.target_texture_id_for_test(surface);
        assert!(
            viewport
                .set_material_source(reused_revision, Viewport3DViewRevision::new(10), view(44.0))
                .is_err()
        );
        assert_eq!(viewport.target_texture_id_for_test(surface), old);
        let changed_hdr = Arc::new(MaterialSceneSource3D {
            hdr: crate::three_d::hdr::HdrSource3D {
                revision: 2,
                exposure_ev: -0.0,
                ..source.hdr.clone()
            },
            snapshot: source.snapshot.clone(),
            model: source.model.clone(),
            direct: source.direct.clone(),
            samples: n,
            indirect: None,
            observe: false,
        });
        viewport.set_pbr_timing_for_test(true);
        viewport
            .set_material_source(
                changed_hdr.clone(),
                Viewport3DViewRevision::new(10),
                view(44.0),
            )
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        assert!(
            !viewport
                .pbr_timing_for_test()
                .unwrap()
                .raster
                .capacity_reused
        );
        assert_eq!(
            viewport.capacity_counts_for_test(surface),
            (0, 0, 0),
            "HDR bits retained the old capacity family"
        );
        assert!(
            viewport
                .capacity_objects_for_test(surface)
                .unwrap()
                .staging
                .is_none()
        );
        let bad_hdr = Arc::new(MaterialSceneSource3D {
            hdr: crate::three_d::hdr::HdrSource3D {
                maximum_rgb: [0.0; 3],
                ..changed_hdr.hdr.clone()
            },
            snapshot: source.snapshot.clone(),
            model: source.model.clone(),
            direct: source.direct.clone(),
            samples: n,
            indirect: None,
            observe: false,
        });
        let old = viewport.target_texture_id_for_test(surface);
        assert!(
            viewport
                .set_material_source(bad_hdr, Viewport3DViewRevision::new(11), view(48.0))
                .is_err()
        );
        assert_eq!(viewport.target_texture_id_for_test(surface), old);
        viewport
            .set_material_source(
                changed_hdr.clone(),
                Viewport3DViewRevision::new(11),
                view(46.0),
            )
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        assert!(viewport.capacity_counts_for_test(surface).0 >= 2);
        let replacement = r024_source(
            &context,
            super::three_d_geometry::r024_vertices(),
            PbrMaterialSource3D::defaults(1, 2),
            n,
            false,
            r024_identity(),
            2,
        );
        let snapshot = replacement.snapshot.clone();
        let model = replacement.model.clone();
        let direct = source.direct.as_ref().unwrap();
        let next_source = Arc::new(MaterialSceneSource3D {
            snapshot: snapshot.clone(),
            model: model.clone(),
            hdr: crate::three_d::hdr::HdrSource3D {
                revision: 3,
                ..source.hdr.clone()
            },
            samples: n,
            observe: false,
            indirect: None,
            direct: Some(Arc::new(crate::three_d::direct_shadow::DirectSource3D {
                identity: direct.identity,
                revision: 2,
                meters_per_scene_unit: direct.meters_per_scene_unit,
                directional: direct.directional.clone(),
                points: direct.points.clone(),
                spots: direct.spots.clone(),
                snapshot,
                model,
            })),
        });
        viewport.set_pbr_timing_for_test(true);
        viewport
            .set_material_source(
                next_source.clone(),
                Viewport3DViewRevision::new(12),
                view(48.0),
            )
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        assert_eq!(viewport.capacity_counts_for_test(surface), (0, 0, 0));
        assert!(
            !viewport
                .pbr_timing_for_test()
                .unwrap()
                .raster
                .capacity_reused
        );
        assert!(
            viewport
                .capacity_objects_for_test(surface)
                .unwrap()
                .staging
                .is_none()
        );
        fresh.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        r024_prepare(&mut viewport, &other_metrics);
        viewport
            .set_material_source(next_source, Viewport3DViewRevision::new(13), view(44.0))
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        r024_prepare(&mut viewport, &other_metrics);
        let one = viewport.capacity_objects_for_test(surface).unwrap();
        let two = viewport.capacity_objects_for_test(other).unwrap();
        assert_ne!(one.buffers, two.buffers);
        assert_ne!(one.bindings, two.bindings);
        assert_ne!(one.textures, two.textures);
        assert_ne!(one.staging, two.staging);
        assert!(one.staging.is_some() && two.staging.is_some());
        let other_front = viewport.target_texture_id_for_test(other);
        renderer.resize_render_target(surface, (34, 30)).unwrap();
        let resized = active_metrics_for_surface(surface, 34, 30, 1.0);
        r024_prepare(&mut viewport, &resized);
        assert_eq!(viewport.capacity_counts_for_test(surface), (0, 0, 0));
        assert_eq!(viewport.target_texture_id_for_test(other), other_front);
        assert!(viewport.capacity_counts_for_test(other).0 >= 2);
        let mut inactive = other_metrics;
        inactive.activity = CustomRenderActivity::Inactive;
        viewport.prepare_custom_render(&inactive);
        assert_eq!(viewport.capacity_counts_for_test(other), (0, 0, 0));
        assert!(viewport.target_texture_id_for_test(other).is_none());
        drop((objects, reused, fresh_objects, one, two));
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(
            context
                .dynamic_state_accounting_for_test()
                .unwrap()
                .dynamic_storage_bytes,
            0
        );
        assert_eq!(
            context
                .dynamic_state_accounting_for_test()
                .unwrap()
                .dynamic_storage_slots,
            0
        );
        assert_eq!(context.target_charges_for_test(), (0, 0));
        renderer.unregister_render_target(surface).unwrap();
        renderer.unregister_render_target(other).unwrap();
        // A one-destination-slot budget cannot borrow the committed slot to
        // prepare its successor, even when previous GPU work has completed.
        for (slots, bytes, expected) in [
            (4, 67_108_864, PolicyBudget3D::DynamicStorageSlots),
            (64, 30_000, PolicyBudget3D::DynamicStorageBytesPerTarget),
        ] {
            let mut policy = PolicyLimits3D::conservative();
            policy.max_dynamic_storage_slots = slots;
            policy.max_dynamic_storage_bytes_per_target = bytes;
            let bounded = Arc::new(Context3D::with_policy(gpu.clone(), policy).unwrap());
            let bounded_source = r025_source(&bounded, n, 0, 1.0);
            let mut limited = r024_viewport(bounded.clone(), bounded_source.clone(), view(56.0));
            let metrics = active_metrics(9900 + u64::from(n), 32, 32, 1.0);
            r024_prepare(&mut limited, &metrics);
            let old_front = limited.target_texture_id_for_test(metrics.surface_id);
            let old_swaps = limited.hdr_swaps_for_test(metrics.surface_id);
            let before = bounded.dynamic_state_accounting_for_test().unwrap();
            limited
                .set_material_source(bounded_source, Viewport3DViewRevision::new(2), view(52.0))
                .unwrap();
            limited.prepare_custom_render(&metrics);
            assert!(matches!(
                limited.material_failure_for_test(metrics.surface_id),
                Some(crate::three_d::pbr::PbrError3D::Context(
                    Context3DError::PolicyBudgetExceeded {
                        budget,
                        ..
                    }
                )) if *budget == expected
            ));
            assert_eq!(
                limited.target_texture_id_for_test(metrics.surface_id),
                old_front
            );
            assert_eq!(limited.hdr_swaps_for_test(metrics.surface_id), old_swaps);
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            let rolled_back = bounded.dynamic_state_accounting_for_test().unwrap();
            let staging_bytes = limited
                .capacity_objects_for_test(metrics.surface_id)
                .unwrap()
                .staging
                .as_ref()
                .map_or(0, wgpu::Buffer::size);
            assert_eq!(
                before.dynamic_storage_slots + u32::from(staging_bytes != 0),
                rolled_back.dynamic_storage_slots
            );
            assert_eq!(
                before.dynamic_storage_bytes + staging_bytes,
                rolled_back.dynamic_storage_bytes
            );
            limited.on_unmount();
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(
                bounded
                    .dynamic_state_accounting_for_test()
                    .unwrap()
                    .dynamic_storage_slots,
                0
            );
        }
    }
}

#[test]
fn pbr_direct_warm_fov_encoder_abort_submit_custody_n1_n4() {
    use crate::three_d::hdr::{
        HdrOutput3D, HdrSubmissionStage3D as Stage, MaterialScenePreparation3D,
        prepare_material_scene, prepare_material_scene_with_capacity,
    };
    let view = |degrees: f32| {
        ViewDescriptor3::new(
            r025_view().pose(),
            PerspectiveProjection::try_finite(degrees.to_radians(), 0.1, 10.0)
                .unwrap()
                .into(),
        )
    };
    for n in [1, 4] {
        for submitted in [false, true] {
            for observe_completion in [true, false] {
                let renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
                assert_eq!(
                    renderer.headless_adapter_for_test().backend,
                    wgpu::Backend::Metal
                );
                let gpu = renderer.gpu_resources();
                let queue = Arc::downgrade(&gpu.queue);
                let device = Arc::downgrade(&gpu.device);
                let context = Context3D::new(gpu.clone()).unwrap();
                let source = r025_source(&context, n, 0, 1.0);
                let mut output = HdrOutput3D::new(&context, 32, 32, n, &source.hdr).unwrap();
                let mut current = None;
                let mut first = prepare_material_scene(
                    &context,
                    source.clone(),
                    view(56.0),
                    view(56.0).pose().translation(),
                    (32, 32),
                    None,
                    None,
                    None,
                )
                .unwrap();
                output
                    .render(&source.hdr, |encoder, scene, depth| {
                        first.encode(None, encoder, scene, depth)
                    })
                    .unwrap();
                first.commit(&mut current);
                let old_front = output.front_for_test().clone();
                let old_pixel = observe_completion.then(|| read_r027_fp16(&old_front, &gpu));
                let mut capacity = None;
                let mut capacity_budget = None;
                let mut candidate = prepare_material_scene_with_capacity(
                    &context,
                    source.clone(),
                    view(52.0),
                    view(56.0).pose().translation(),
                    (32, 32),
                    &mut current,
                    &mut capacity,
                    &mut capacity_budget,
                    None,
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap();
                let completion = candidate
                    .encoder_completion()
                    .expect("real selected warm writer");
                let before = custom_render_audit::snapshot();
                let mut invalid_hdr = source.hdr.clone();
                invalid_hdr.exposure_ev = f32::NAN;
                let untouched = output.render_encoder_bound(
                    &invalid_hdr,
                    completion.clone(),
                    |_, _, _, _, _| panic!("prewrite error invoked writer"),
                );
                assert!(matches!(untouched, Err((_, Stage::BeforeWrites))));
                assert_eq!(
                    before.custom_submissions,
                    custom_render_audit::snapshot().custom_submissions
                );
                assert!(!completion.submitted());
                let sentinel = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("selected upload abandoned-encoder witness"),
                    size: 64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                });
                let staging = match &candidate {
                    MaterialScenePreparation3D::New(p) => {
                        p.capacity_objects_for_test().unwrap().staging.unwrap()
                    }
                    _ => panic!("selected candidate must own its capacity generation"),
                };
                let owner = std::cell::RefCell::new(Some(renderer));
                let before = custom_render_audit::snapshot();
                let swaps = output.swaps_for_test();
                let result = output.render_encoder_bound_interposed_for_test(
                    &source.hdr,
                    completion.clone(),
                    |encoder, scene, depth, tone, bytes| {
                        candidate.encode_encoder_bound(encoder, scene, depth, tone, bytes);
                        // This test-only copy witnesses the actual staging content
                        // in the same encoder as every selected production upload.
                        encoder.copy_buffer_to_buffer(&staging, 0, &sentinel, 0, 64);
                    },
                    || {
                        if !submitted {
                            drop(owner.borrow_mut().take());
                        }
                    },
                    || {
                        if submitted {
                            drop(owner.borrow_mut().take());
                        }
                    },
                );
                assert!(
                    matches!(result, Err((_, stage)) if stage == if submitted { Stage::SubmittedSwappedUnpublished } else { Stage::WritesQueuedNoFrameSubmit })
                );
                let after = custom_render_audit::snapshot();
                assert_eq!(
                    after.custom_submissions - before.custom_submissions,
                    u64::from(submitted)
                );
                assert_eq!(output.swaps_for_test() - swaps, u64::from(submitted));
                assert_eq!(after.custom_registrations, before.custom_registrations);
                assert_eq!(completion.submitted(), submitted);
                assert!(!output.is_live());
                drop(candidate);
                drop(current);
                drop(capacity);
                drop(capacity_budget);
                drop(output);
                if submitted && !completion.complete() {
                    assert!(
                        context
                            .dynamic_state_accounting_for_test()
                            .unwrap()
                            .dynamic_storage_slots
                            > 0,
                        "uncompleted submitted destination/staging charge released early"
                    );
                }
                if observe_completion {
                    let actual = read_r027_upload_bytes(&gpu, &sentinel);
                    let mut expected = [0u8; 64];
                    if submitted {
                        expected[..16]
                            .copy_from_slice(bytemuck::bytes_of(&[1.0f32, 0.0, 0.0, 0.0]));
                        let vb = crate::three_d::direct_shadow::metric_view(
                            view(52.0),
                            view(56.0).pose().translation(),
                            1.0,
                            32,
                            32,
                        )
                        .unwrap();
                        expected[16..].copy_from_slice(&bytemuck::bytes_of(&vb)[..48]);
                    }
                    assert_eq!(
                        actual, expected,
                        "unrelated submit executed an abandoned candidate"
                    );
                    assert_eq!(
                        read_r027_fp16(&old_front, &gpu).map(f32::to_bits),
                        old_pixel.unwrap().map(f32::to_bits)
                    );
                    assert_eq!(
                        context
                            .dynamic_state_accounting_for_test()
                            .unwrap()
                            .dynamic_storage_slots,
                        0
                    );
                    assert_eq!(context.target_charges_for_test(), (0, 0));
                }
                drop((
                    staging, sentinel, old_front, completion, source, context, gpu,
                ));
                // No completion poll in this control. Callback-held custody may
                // retain native handles, but must not retain Queue/Context Arcs.
                assert!(
                    queue.upgrade().is_none(),
                    "completion payload retained its own Queue"
                );
                assert!(
                    device.upgrade().is_none(),
                    "completion payload retained its Device/Context"
                );
                std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                    "PBR_CAPACITY_CUSTODY N{n} submitted={submitted} observed={observe_completion} submit_delta={} swap_delta={} registration_delta=0 no_arc_cycle=true\n", u64::from(submitted), u64::from(submitted))).unwrap();
            }
        }
    }
}

pub(super) fn r025_source(
    context: &Context3D,
    n: u32,
    kind: u32,
    k: f64,
) -> Arc<MaterialSceneSource3D> {
    use crate::three_d::direct_shadow::{DirectSource3D, Directional3D, PointLight3D, SpotLight3D};
    let mut material = PbrMaterialSource3D::defaults(1, 1);
    material.base_rgba = [1.0; 4];
    let mut scene = r024_source(
        context,
        super::three_d_geometry::r024_vertices(),
        material,
        n,
        false,
        r024_identity(),
        1,
    );
    let source = Arc::get_mut(&mut scene).unwrap();
    // r=1 gives f*cos<=2; this finite source's summed incident envelope is
    // <=4/.5²=16 for point/spot, or1 for directional. Thus64 conservatively
    // covers EVERY sample and the independent zero emission, not readback.
    source.hdr.maximum_rgb = [64.0; 3];
    let point = PointLight3D {
        position: WorldPoint3::try_new(0.0, 0.0, 2.0).unwrap(),
        intensity: [4.0; 3],
        radius_m: 0.5,
        range_m: 10.0,
    };
    source.direct = Some(Arc::new(DirectSource3D {
        identity: 700,
        revision: 1,
        meters_per_scene_unit: k,
        directional: if kind == 0 {
            Some(Directional3D {
                surface_to_source: [0.0, 0.0, 1.0],
                irradiance: [1.0; 3],
                shadow_far_m: 8.0,
            })
        } else {
            None
        },
        points: if kind == 1 {
            vec![point.clone()].into()
        } else {
            Arc::from([])
        },
        spots: if kind == 2 {
            vec![SpotLight3D {
                point,
                emitter_to_scene: [0.0, 0.0, -1.0],
                inner_radians: 0.2,
                outer_radians: 0.7,
            }]
            .into()
        } else {
            Arc::from([])
        },
        snapshot: source.snapshot.clone(),
        model: source.model.clone(),
    }));
    scene
}

#[test]
fn r025_actual_directional_point_spot_material_to_r027_fp16_n1_n4() {
    let renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R025: actual Device required");
    let adapter = renderer.headless_adapter_for_test();
    #[cfg(target_os = "macos")]
    assert_eq!(adapter.backend, wgpu::Backend::Metal);
    let gpu = renderer.gpu_resources();
    std::io::Write::write_fmt(
        &mut std::io::stderr(),
        format_args!("R025 captured actual Device {adapter:?}; wgpu25.0.2/Naga25.0.1\n"),
    )
    .unwrap();
    for n in [1, 4] {
        for kind in 0..3 {
            for k in [1.0, 2.0] {
                let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
                let scene = r025_source(&context, n, kind, k);
                let mut viewport = r024_viewport(context.clone(), scene, r025_view());
                let metrics = active_metrics(910 + u64::from(kind), 32, 32, 1.0);
                r024_prepare(&mut viewport, &metrics);
                assert!(
                    viewport
                        .material_observation_for_test(metrics.surface_id)
                        .is_none(),
                    "actual production direct entry, no observer substitution"
                );
                let pixel = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
                let incident = if kind == 0 {
                    1.0
                } else {
                    let d = 2.0f64 * k;
                    let ratio = d / 10.0;
                    4.0 * (1.0 - ratio.powi(4)).powi(2) / (d * d)
                };
                // The observed center is x=+1/32,y=-1/32 scene units, not exactly
                // the axis. Bound its finite direction/half-vector variation relative
                // to the independently calculated on-axis r=1 reference.
                let radiance = incident / (4.0 * std::f64::consts::PI);
                let expected = radiance / (1.0 + radiance);
                for c in 0..3 {
                    assert!(
                        (f64::from(pixel[c]) - expected).abs() < 0.001,
                        "N{n} kind{kind} k{k} {pixel:?} expected{expected}"
                    );
                }
                assert_eq!(pixel[3], 1.0);
                let usage = context.resource_usage().unwrap();
                assert!(usage.resident_texture_bytes >= crate::three_d::direct_shadow::POOL_BYTES);
                let swaps = viewport.hdr_swaps_for_test(metrics.surface_id);
                r024_prepare(&mut viewport, &metrics);
                assert_eq!(swaps, viewport.hdr_swaps_for_test(metrics.surface_id));
                assert_eq!(usage, context.resource_usage().unwrap());
                std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R025 actual N{n} kind{kind} k{k}: FP16={pixel:?}; source bound64; full depth pool={}B\n",crate::three_d::direct_shadow::POOL_BYTES)).unwrap();
                viewport.on_unmount();
                gpu.device.poll(wgpu::PollType::Wait).unwrap();
            }
        }
    }
}

fn r025_occluder_source(
    context: &Context3D,
    n: u32,
    kind: u32,
    caster: u32,
    rotation: Orientation3,
    revision: u64,
) -> (Arc<MaterialSceneSource3D>, ViewDescriptor3) {
    use crate::three_d::direct_shadow::{DirectSource3D, Directional3D, PointLight3D, SpotLight3D};
    let q = glam::DQuat::from_xyzw(
        f64::from(rotation.x()),
        f64::from(rotation.y()),
        f64::from(rotation.z()),
        f64::from(rotation.w()),
    );
    let placement =
        ModelPlacement3::try_new(WorldPoint3::origin(), rotation, PositiveScale3::one()).unwrap();
    let mut packets = Vec::new();
    let mut placements = Vec::new();
    for object in 0..if caster == 0 { 1 } else { 2 } {
        let (x0, x1, y0, y1, z) = if object == 0 {
            (-1.0, 1.0, -1.0, 1.0, 0.0)
        } else if caster == 4 {
            (2.3, 2.7, -0.2, 0.2, 1.0)
        } else {
            (0.3, 0.7, -0.2, 0.2, 1.0)
        };
        let vertices = [[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]]
            .into_iter()
            .zip([[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]])
            .map(|(p, uv)| PbrVertexSource3D {
                position: point(p[0], p[1], p[2]),
                normal: PbrUnitDirection3D::try_new([0.0, 0.0, 1.0]).unwrap(),
                uv0: Some(crate::three_d::TextureCoordinate2::try_new(uv[0], uv[1]).unwrap()),
                color: if object == 1 && caster == 6 {
                    Some(crate::three_d::LinearVertexColorRgba8::from_linear_unorm8(
                        255, 255, 255, 0,
                    ))
                } else {
                    None
                },
                tangent: None,
            })
            .collect();
        let geometry = context
            .register_pbr_geometry(
                PbrGeometrySource3D::try_new(
                    vertices,
                    GeometryIndices::from_u16(vec![0, 1, 2, 0, 2, 3]),
                )
                .unwrap(),
                None,
            )
            .unwrap();
        let mut material = PbrMaterialSource3D::defaults(100 + object, revision);
        if object == 1 && caster == 1 {
            material.base_rgba[3] = 0.0; // Opaque ignores visibility alpha.
        }
        if object == 1 && matches!(caster, 2 | 3 | 5 | 6) {
            material.alpha_mode = PbrAlphaMode3D::Mask;
            if caster == 3 {
                material.base_rgba[3] = 0.5; // Equality with cutoff survives.
            } else if caster == 5 {
                material.base_rgba[3] = 0.25;
            }
            let tex = context
                .register_texture(
                    crate::three_d::Texture3D::try_new(
                        1,
                        1,
                        crate::three_d::TextureFormat3D::Rgba8UnormSrgb,
                        vec![255, 255, 255, if caster == 2 { 0 } else { 255 }],
                    )
                    .unwrap(),
                )
                .unwrap();
            let sampler = context
                .register_sampler(crate::three_d::Sampler3D::default())
                .unwrap();
            material.roles[0] = Some(PbrRoleBinding3D::V1 {
                texture: tex.handle().clone(),
                sampler: sampler.handle().clone(),
            });
        }
        let material = context.register_pbr_material(material, None).unwrap();
        packets.push(MaterialPacketSource3D::PbrMaterial {
            geometry,
            material,
            raster: RasterMode::SingleSided,
            stable_ordinal: object,
        });
        placements.push(placement);
    }
    let snapshot = context
        .admit_material_snapshot(StructuralRevision::new(revision), packets)
        .unwrap();
    let model = context
        .admit_material_model(snapshot.clone(), ModelRevision::new(revision), placements)
        .unwrap();
    let emitter = q * glam::DVec3::new(1.0, 0.0, 2.0);
    let direction = (q * glam::DVec3::new(1.0, 0.0, 2.0)).normalize();
    let point_light = PointLight3D {
        position: WorldPoint3::try_new(emitter.x, emitter.y, emitter.z).unwrap(),
        intensity: [4.0; 3],
        radius_m: 0.5,
        range_m: 10.0,
    };
    let direct = DirectSource3D {
        identity: 701,
        revision,
        meters_per_scene_unit: 1.0,
        directional: if kind == 0 {
            Some(Directional3D {
                surface_to_source: direction.to_array(),
                irradiance: [1.0; 3],
                shadow_far_m: 8.0,
            })
        } else {
            None
        },
        points: if kind == 1 {
            vec![point_light.clone()].into()
        } else {
            Arc::from([])
        },
        spots: if kind == 2 {
            vec![SpotLight3D {
                point: point_light,
                emitter_to_scene: (-direction).to_array(),
                inner_radians: 0.2,
                outer_radians: 0.7,
            }]
            .into()
        } else {
            Arc::from([])
        },
        snapshot: snapshot.clone(),
        model: model.clone(),
    };
    let source = Arc::new(MaterialSceneSource3D {
        snapshot,
        model,
        hdr: crate::three_d::hdr::HdrSource3D {
            identity: 701,
            revision,
            exposure_ev: 0.0,
            maximum_rgb: [64.0; 3],
        },
        samples: n,
        direct: Some(Arc::new(direct)),
        observe: false,
        indirect: None,
    });
    let camera = q * glam::DVec3::new(0.0, 0.0, 2.0);
    let view = ViewDescriptor3::new(
        RigidPose3::new(
            WorldPoint3::try_new(camera.x, camera.y, camera.z).unwrap(),
            rotation,
        ),
        crate::three_d::OrthographicProjection::try_new(0.4, 0.1, 10.0)
            .unwrap()
            .into(),
    );
    (source, view)
}

#[test]
fn r025_actual_v2_shadow_mask_base_uv_opaque_and_absence_n1_n4() {
    use super::three_d_context::r028_fixture as p;
    use crate::three_d::direct_shadow::{DirectSource3D, Directional3D};
    use crate::three_d::mip_sampling::{MipMin3D, MipRole3D, SamplingFamily3D};
    use crate::three_d::{SamplerAddressMode::ClampToEdge, SamplerFilterMode::Linear};
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let adapter = renderer.headless_adapter_for_test().clone();
    assert_eq!(adapter.backend, wgpu::Backend::Metal);
    assert_eq!(adapter.name, "Apple M4 Max");
    let gpu = renderer.gpu_resources();
    for n in [1, 4] {
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        {
            let geometry = consumer_pbr_geometry(&context);
            let role = |kind, size, pixel: [u8; 4], id| {
                r028_role(
                    &context,
                    p::produce(
                        kind,
                        size,
                        size,
                        pixel.repeat((size * size) as usize),
                        id,
                        1,
                        true,
                    ),
                    id + 1,
                    MipMin3D::LinearMipLinear,
                    Linear,
                    ClampToEdge,
                    ClampToEdge,
                )
            };
            let normal = role(MipRole3D::Normal, 4, [128, 128, 255, 255], 98200);
            let mr = role(MipRole3D::MetallicRoughness, 8, [255, 255, 0, 255], 98210);
            let opaque_base = role(MipRole3D::OpaqueBase, 2, [255, 255, 255, 0], 98220);
            let clear_mask = role(MipRole3D::MaskBase, 2, [255, 255, 255, 0], 98230);
            // Keep the receiver independent of the caster's V2 alpha sources.
            // Its original certified B geometry and constant normal are unchanged.
            let receiver_normal = context
                .register_texture(
                    crate::three_d::Texture3D::try_new(
                        1,
                        1,
                        crate::three_d::TextureFormat3D::Rgba8Unorm,
                        vec![128, 128, 255, 255],
                    )
                    .unwrap(),
                )
                .unwrap();
            let receiver_sampler = context
                .register_sampler(crate::three_d::Sampler3D::default())
                .unwrap();
            let mut receiver = PbrMaterialSource3D::defaults(98102, 1);
            receiver.metallic = 0.0;
            receiver.roughness = 1.0;
            receiver.roles[1] = Some(PbrRoleBinding3D::V1 {
                texture: receiver_normal.handle().clone(),
                sampler: receiver_sampler.handle().clone(),
            });
            let receiver = context.register_pbr_material(receiver, None).unwrap();
            // Reuse the existing off-camera geometry/light arrangement: the
            // caster at x=.5,z=1 lies outside this .4-wide view and shadows its
            // center along L=normalize(1,0,2). No color-pass caster covers it.
            let view = ViewDescriptor3::new(
                r025_view().pose(),
                crate::three_d::OrthographicProjection::try_new(0.4, 0.1, 10.0)
                    .unwrap()
                    .into(),
            );
            let scene_for = |revision,
                             caster: Option<(
                crate::three_d::pbr::PbrMaterialHandle3D,
                RasterMode,
            )>| {
                let mut packets = vec![MaterialPacketSource3D::PbrMaterial {
                    geometry: geometry.0.clone(),
                    material: receiver.clone(),
                    raster: RasterMode::SingleSided,
                    stable_ordinal: 0,
                }];
                let mut placements = vec![r024_identity()];
                if let Some((material, raster)) = caster {
                    let placement = ModelPlacement3::try_new(
                        WorldPoint3::try_new(0.5, 0.0, 1.0).unwrap(),
                        Orientation3::identity(),
                        PositiveScale3::try_new(0.2, 0.2, 1.0).unwrap(),
                    )
                    .unwrap();
                    // Repeat the packet without expanding the complete caster
                    // bounds. The second draw still has its own dynamic offsets.
                    for _ in 0..2 {
                        packets.push(MaterialPacketSource3D::PbrMaterial {
                            geometry: geometry.0.clone(),
                            material: material.clone(),
                            raster,
                            stable_ordinal: placements.len() as u64,
                        });
                        placements.push(placement);
                    }
                }
                let snapshot = context
                    .admit_material_snapshot(StructuralRevision::new(revision), packets)
                    .unwrap();
                let model = context
                    .admit_material_model(
                        snapshot.clone(),
                        ModelRevision::new(revision),
                        placements,
                    )
                    .unwrap();
                Arc::new(MaterialSceneSource3D {
                    direct: Some(Arc::new(DirectSource3D {
                        identity: 98100,
                        revision,
                        meters_per_scene_unit: 1.0,
                        directional: Some(Directional3D {
                            surface_to_source: glam::DVec3::new(1.0, 0.0, 2.0)
                                .normalize()
                                .to_array(),
                            irradiance: [1.0; 3],
                            shadow_far_m: 8.0,
                        }),
                        points: Arc::from([]),
                        spots: Arc::from([]),
                        snapshot: snapshot.clone(),
                        model: model.clone(),
                    })),
                    snapshot,
                    model,
                    hdr: crate::three_d::hdr::HdrSource3D {
                        identity: 98101,
                        revision,
                        exposure_ev: 0.0,
                        // Same conservative r=1 source envelope as the existing
                        // off-camera fixture; no emission or indirect source.
                        maximum_rgb: [64.0; 3],
                    },
                    samples: n,
                    observe: false,
                    indirect: None,
                })
            };
            let control = scene_for(1, None);
            control.validate(&context).unwrap();
            let mut viewport = r024_viewport(context.clone(), control.clone(), view);
            let metrics = active_metrics(98100 + u64::from(n), 32, 32, 1.0);
            viewport.set_pbr_timing_for_test(true);
            r024_prepare(&mut viewport, &metrics);
            let lit = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
            assert!(lit.iter().all(|v| v.is_finite()));
            assert!(lit[0] > 0.0);
            assert_eq!(lit[3], 1.0);
            renderer.drain_pending_image_registrations();
            let lit_image = renderer.render_registered_image_pixel_for_test(
                viewport
                    .target_texture_id_for_test(metrics.surface_id)
                    .unwrap(),
                [16.5 / 32.0; 2],
                [1.0; 4],
                wgpu::Color::WHITE,
            );
            let cases = [
                (
                    "Opaque/base0/factor0",
                    PbrAlphaMode3D::Opaque,
                    Some(opaque_base.0.clone()),
                    0.0,
                    true,
                    false,
                ),
                (
                    "Mask/base0",
                    PbrAlphaMode3D::Mask,
                    Some(clear_mask.0.clone()),
                    1.0,
                    false,
                    false,
                ),
                (
                    "Mask/base1/factor=cutoff",
                    PbrAlphaMode3D::Mask,
                    Some(clear_mask.0.clone()),
                    0.5,
                    true,
                    false,
                ),
                (
                    "Mask/absent-base/factor.25",
                    PbrAlphaMode3D::Mask,
                    None,
                    0.25,
                    false,
                    false,
                ),
                (
                    "Mask/absent-base/factor=cutoff",
                    PbrAlphaMode3D::Mask,
                    None,
                    0.5,
                    true,
                    false,
                ),
                (
                    "Opaque/double-sided/changed-factors",
                    PbrAlphaMode3D::Opaque,
                    Some(opaque_base.0.clone()),
                    0.0,
                    true,
                    true,
                ),
            ];
            let mut view_revision = Viewport3DViewRevision::new(1);
            let mut previous_material = None;
            let mut previous_binding = None;
            for (step, (label, mode, base, alpha, blocked, double_sided)) in
                cases.into_iter().enumerate()
            {
                let revision = step as u64 + 2;
                let base_present = base.is_some();
                let replace_mask_texture = mode == PbrAlphaMode3D::Mask && base_present && blocked;
                let base = if replace_mask_texture {
                    let Some(PbrRoleBinding3D::V2 { texture, sampler }) = base else {
                        unreachable!("V2 Mask successor")
                    };
                    let chain =
                        p::produce(MipRole3D::MaskBase, 2, 2, vec![255; 16], 98230, 2, true);
                    let mut next_sampler = p::sampler(
                        &chain,
                        98231,
                        MipMin3D::LinearMipLinear,
                        Linear,
                        ClampToEdge,
                        ClampToEdge,
                    );
                    next_sampler.revision = 2;
                    let next_texture = context.register_mip_chain(chain, Some(&texture)).unwrap();
                    let next_sampler = context
                        .register_mip_sampler(next_sampler, Some(&sampler))
                        .unwrap();
                    assert!(matches!(
                        context.lease_mip_chain(&texture),
                        Err(crate::three_d::pbr::PbrError3D::Resource(_))
                    ));
                    assert!(matches!(
                        context.lease_mip_sampler(&sampler),
                        Err(crate::three_d::pbr::PbrError3D::Resource(_))
                    ));
                    Some(PbrRoleBinding3D::V2 {
                        texture: next_texture,
                        sampler: next_sampler,
                    })
                } else {
                    base
                };
                let mut material = PbrMaterialSource3D::defaults(98103, revision);
                material.sampling = SamplingFamily3D::V2;
                material.alpha_mode = mode;
                material.base_rgba = [0.5, 0.5, if double_sided { 0.7 } else { 0.5 }, alpha];
                material.metallic = 0.0;
                material.roughness = if double_sided { 0.9 } else { 1.0 };
                material.double_sided = double_sided;
                material.roles[0] = base;
                material.roles[1] = Some(normal.0.clone());
                material.roles[2] = Some(mr.0.clone());
                let admitted = context
                    .register_pbr_material(material.clone(), previous_material.as_ref())
                    .unwrap();
                if let Some(old) = previous_material.replace(admitted.clone()) {
                    assert!(matches!(
                        context.lease_pbr_material(&old),
                        Err(crate::three_d::pbr::PbrError3D::Resource(_))
                    ));
                }
                let raster = if material.double_sided {
                    RasterMode::DoubleSided
                } else {
                    RasterMode::SingleSided
                };
                let source = scene_for(revision, Some((admitted, raster)));
                source.validate(&context).unwrap();
                viewport.set_pbr_timing_for_test(true);
                assert!(
                    viewport
                        .set_material_source_for_test(source.clone(), view_revision, view)
                        .unwrap()
                );
                r024_prepare(&mut viewport, &metrics);
                let timing = viewport.pbr_timing_for_test().unwrap();
                assert!(timing.complete && timing.hdr.complete);
                assert_eq!(timing.raster.material_group2_creations, 2);
                assert_eq!(timing.raster.material_group2_hits, 1);
                let objects = viewport
                    .capacity_objects_for_test(metrics.surface_id)
                    .unwrap();
                let groups = &objects.bindings[6..];
                assert_eq!(groups.len(), 3);
                assert_ne!(groups[0], groups[1]);
                assert_eq!(groups[1], groups[2]);
                assert_ne!(objects.material_offsets[1], objects.material_offsets[2]);
                if let Some(old) = previous_binding.replace(groups[1].clone()) {
                    assert_ne!(old, groups[1]);
                }
                assert_no_runtime_gpu_model(&timing.raster);
                // Only the explicitly invoked offline model below visits UV triangles.
                let offline_shadow_uv = mode == PbrAlphaMode3D::Mask && base_present;
                let proof = viewport.direct_proof_for_test(metrics.surface_id).unwrap();
                assert_eq!(proof.faces, [0, 1, 2]);
                assert_eq!(proof.passes_encoded, 3);
                assert_eq!(proof.depth_format, wgpu::TextureFormat::Depth32Float);
                assert_eq!(proof.depth_samples, 1);
                let committed = viewport
                    .status_for(metrics.surface_id)
                    .unwrap()
                    .committed_material()
                    .unwrap();
                assert!(Arc::ptr_eq(committed.source(), &source));
                assert_eq!(
                    committed.structural_revision(),
                    StructuralRevision::new(revision)
                );
                assert_eq!(committed.model_revision(), ModelRevision::new(revision));
                assert_eq!(committed.view(), view);
                assert_eq!(committed.view_revision(), view_revision);
                assert_eq!(committed.target_key().sample_count().value(), n);
                assert_eq!(
                    committed.target_key().color_format(),
                    wgpu::TextureFormat::Rgba16Float
                );
                let serial = committed.request_serial();
                let key = committed.target_key();
                let front = viewport
                    .target_texture_id_for_test(metrics.surface_id)
                    .unwrap();
                assert!(
                    viewport
                        .material_observation_for_test(metrics.surface_id)
                        .is_none()
                );
                let pixel = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
                renderer.drain_pending_image_registrations();
                let image = renderer.render_registered_image_pixel_for_test(
                    front,
                    [16.5 / 32.0; 2],
                    [1.0; 4],
                    wgpu::Color::WHITE,
                );
                assert_eq!(pixel[3], 1.0);
                if blocked {
                    assert_eq!(&pixel[..3], &[0.0; 3], "off-camera {label} did not cast");
                    assert_eq!(image, [0, 0, 0, 255]);
                } else {
                    assert_eq!(pixel.map(f32::to_bits), lit.map(f32::to_bits), "{label}");
                    assert_eq!(image, lit_image, "{label}");
                }
                // Explicit offline model only: this finite row's modeled packed
                // clip sum overflows. Production admission never calls this model.
                // Keep its role/face attribution as diagnostic evidence.
                let mut overflowing = glam::Mat4::IDENTITY.to_cols_array_2d();
                overflowing[0][0] = f32::MAX * 0.75;
                overflowing[3][0] = f32::MAX * 0.75;
                let main_error = crate::three_d::direct_shadow::qualify_material_uvs_for_test(
                    &context,
                    &source,
                    view,
                    overflowing,
                    None,
                )
                .unwrap_err();
                let crate::three_d::pbr::PbrError3D::UvGradient(main) = main_error else {
                    panic!("expected offline modeled clip overflow")
                };
                assert_eq!(main.packet, 1);
                assert_eq!(main.role_extent, [8, 8]);
                assert_eq!(main.shadow_face, None);
                assert_eq!(main.operation, "packed clip dot finite and within f32");
                let shadow_probe = crate::three_d::direct_shadow::qualify_material_uvs_for_test(
                    &context,
                    &source,
                    view,
                    overflowing,
                    Some(0),
                );
                if offline_shadow_uv {
                    let crate::three_d::pbr::PbrError3D::UvGradient(shadow) =
                        shadow_probe.unwrap_err()
                    else {
                        panic!("offline Mask base model was skipped")
                    };
                    assert_eq!(shadow.packet, 1);
                    assert_eq!(shadow.role_extent, [2, 2]);
                    assert_eq!(shadow.shadow_face, Some(0));
                    assert_eq!(shadow.operation, main.operation);
                } else {
                    shadow_probe.unwrap();
                }
                if mode == PbrAlphaMode3D::Opaque {
                    // Opaque still validates every provided source role before
                    // admission; an unused shadow normal cannot hide a bad role.
                    material.roles[1] = Some(mr.0.clone());
                    assert!(matches!(
                        context.register_pbr_material(material, None),
                        Err(crate::three_d::pbr::PbrError3D::Role { .. })
                    ));
                }
                assert_eq!(
                    viewport.target_texture_id_for_test(metrics.surface_id),
                    Some(front)
                );
                assert_eq!(
                    viewport
                        .status_for(metrics.surface_id)
                        .unwrap()
                        .committed_material()
                        .unwrap()
                        .request_serial(),
                    serial
                );
                std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                    "R025 MASK-ONLY SHADOW {adapter:?} N{n} {label}: source rev{revision} request{serial:?} key={key:?} off-camera caster; depth faces={:?}/encoded{}; main_triangles={} shadow_uv_triangles={} uv_shadow_domain={:?}; FP16={pixel:?} Image={image:?} control_FP16={lit:?} control_Image={lit_image:?}; actual production observe=false\n",
                    proof.faces, proof.passes_encoded, timing.raster.main_triangles, timing.raster.shadow_triangles, timing.raster.uv_shadow_domain,
                )).unwrap();
                if mode == PbrAlphaMode3D::Mask && base_present && blocked {
                    let invalid_view = ViewDescriptor3::new(
                        view.pose(),
                        crate::three_d::OrthographicProjection::try_new(0.4, 0.0, 10.0)
                            .unwrap()
                            .into(),
                    );
                    let error = source
                        .direct
                        .as_ref()
                        .unwrap()
                        .prepare_frame(&source, invalid_view, view.pose().translation(), 32, 32)
                        .err()
                        .unwrap();
                    view_revision = view_revision.checked_next().unwrap();
                    viewport
                        .set_material_source_for_test(source.clone(), view_revision, invalid_view)
                        .unwrap();
                    viewport.prepare_custom_render(&metrics);
                    assert_eq!(
                        viewport.material_failure_for_test(metrics.surface_id),
                        Some(&error)
                    );
                    let old = viewport
                        .status_for(metrics.surface_id)
                        .unwrap()
                        .committed_material()
                        .unwrap();
                    assert_eq!(old.request_serial(), serial);
                    assert_eq!(old.target_key(), key);
                    assert!(Arc::ptr_eq(old.source(), &source));
                    assert_eq!(
                        viewport.target_texture_id_for_test(metrics.surface_id),
                        Some(front)
                    );
                    assert_eq!(
                        read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu)
                            .map(f32::to_bits),
                        pixel.map(f32::to_bits)
                    );
                    view_revision = view_revision.checked_next().unwrap();
                    viewport
                        .set_material_source_for_test(source, view_revision, view)
                        .unwrap();
                    r024_prepare(&mut viewport, &metrics);
                }
            }
            let other = active_metrics(98110 + u64::from(n), 40, 32, 1.0);
            viewport.set_pbr_timing_for_test(true);
            r024_prepare(&mut viewport, &other);
            let timing = viewport.pbr_timing_for_test().unwrap().raster;
            assert_eq!(timing.material_group2_creations, 2);
            assert_eq!(timing.material_group2_hits, 1);
            let objects = viewport
                .capacity_objects_for_test(other.surface_id)
                .unwrap();
            assert_eq!(objects.bindings[7], objects.bindings[8]);
            assert_ne!(previous_binding.unwrap(), objects.bindings[7]);
            drop(objects);
            viewport.on_unmount();
        }
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
        let usage = context.resource_usage().unwrap();
        assert_eq!((usage.pending_requests, usage.pending_publications), (0, 0));
        assert_eq!(usage.resident_geometry_bytes, 0);
    }
}

#[test]
fn r025_actual_off_camera_opaque_mask_movement_and_six_cube_depth_orientations() {
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R025: actual geometric depth Device required");
    let gpu = renderer.gpu_resources();
    let rotations = [
        glam::Quat::IDENTITY,
        glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        glam::Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
        glam::Quat::from_rotation_y(std::f32::consts::PI),
        glam::Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        glam::Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
    ];
    for n in [1, 4] {
        for kind in 0..3 {
            for (r, q) in rotations
                .into_iter()
                .enumerate()
                .take(if kind == 1 { 6 } else { 1 })
            {
                let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
                let rotation = Orientation3::try_from_xyzw(q.x, q.y, q.z, q.w).unwrap();
                let (source, view) = r025_occluder_source(&context, n, kind, 0, rotation, 1);
                let mut viewport = r024_viewport(context.clone(), source, view);
                let metrics = active_metrics(930 + u64::from(kind), 32, 32, 1.0);
                r024_prepare(&mut viewport, &metrics);
                let lit = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
                assert!(lit[0] > 0.005);
                let proof = viewport.direct_proof_for_test(metrics.surface_id).unwrap();
                assert_eq!(
                    proof.depth_2d,
                    wgpu::Extent3d {
                        width: 1024,
                        height: 1024,
                        depth_or_array_layers: 7
                    }
                );
                assert_eq!(
                    proof.depth_cube,
                    wgpu::Extent3d {
                        width: 512,
                        height: 512,
                        depth_or_array_layers: 24
                    }
                );
                assert_eq!(proof.depth_format, wgpu::TextureFormat::Depth32Float);
                assert_eq!(proof.depth_samples, 1);
                assert!(proof.light_bytes >= 608 && proof.transform_bytes >= 1984);
                assert_eq!(proof.primary_and_face_bytes, vec![(6 * 52, 6 * 12)]);
                assert_eq!(proof.faces.len(), [3, 6, 1][kind as usize]);
                assert_eq!(
                    proof.counts,
                    [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0]][kind as usize]
                );
                let modes = if r == 0 {
                    vec![1, 2, 3, 4, 5, 6, 0]
                } else {
                    vec![1, 0]
                };
                let mut results = Vec::new();
                for (step, caster) in modes.into_iter().enumerate() {
                    let (source, view) =
                        r025_occluder_source(&context, n, kind, caster, rotation, step as u64 + 2);
                    viewport.set_pbr_timing_for_test(true);
                    viewport
                        .set_material_source_for_test(source, Viewport3DViewRevision::new(1), view)
                        .unwrap();
                    r024_prepare(&mut viewport, &metrics);
                    let timing = viewport.pbr_timing_for_test().unwrap().raster;
                    assert_eq!(
                        (timing.direct_slots_reused, timing.direct_slots_rebuilt),
                        (0, 0)
                    );
                    let pixel =
                        read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
                    assert_eq!(pixel[3], 1.0);
                    if caster == 1 || caster == 3 {
                        assert_eq!(
                            &pixel[..3],
                            &[0.0; 3],
                            "real occluder failed N{n} kind{kind} rotation{r}: {pixel:?}"
                        );
                    } else {
                        assert!(
                            (pixel[0] - lit[0]).abs() < 0.001,
                            "removed/masked/moved caster did not invalidate real map"
                        );
                    }
                    results.push((caster, pixel));
                }
                std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R025 actual geometry N{n} kind{kind} rotation{r} off-camera caster: lit={lit:?}, successors={results:?}\n")).unwrap();
                viewport.on_unmount();
                gpu.device.poll(wgpu::PollType::Wait).unwrap();
                assert_eq!(
                    context.resource_usage().unwrap().resident_geometry_bytes,
                    0,
                    "D-only expanded geometry outlived its last actual user"
                );
                assert_eq!(
                    context.resource_usage().unwrap().admitted_shader_modules,
                    0,
                    "D/tone modules outlived Queue completion"
                );
                renderer.drain_pending_image_registrations();
                gpu.device.poll(wgpu::PollType::Wait).unwrap();
                assert_eq!(context.target_charges_for_test(), (0, 0));
            }
        }
    }
}

#[test]
fn r025_incremental_local_lights_preserve_mask_and_near_cap_refusal_n1_n4() {
    use crate::three_d::direct_shadow::DirectSource3D;
    use crate::three_d::pbr::{MaterialSnapshot3D, PbrError3D};

    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let gpu = renderer.gpu_resources();
    let foreign_renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let foreign_gpu = foreign_renderer.gpu_resources();
    assert!(!Arc::ptr_eq(&gpu.device, &foreign_gpu.device));
    let foreign = Context3D::new(foreign_gpu).unwrap();
    for n in [1, 4] {
        for kind in [1, 2] {
            let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
            let (base, view) =
                r025_occluder_source(&context, n, kind, 3, Orientation3::identity(), 1);
            let rebind = |old: &MaterialSceneSource3D,
                          snapshot: Arc<MaterialSnapshot3D>,
                          placements: Vec<ModelPlacement3>,
                          revision: u64| {
                let model = context
                    .admit_material_model(
                        snapshot.clone(),
                        ModelRevision::new(revision),
                        placements,
                    )
                    .unwrap();
                let light = old.direct.as_ref().unwrap();
                Arc::new(MaterialSceneSource3D {
                    snapshot: snapshot.clone(),
                    model: model.clone(),
                    hdr: crate::three_d::hdr::HdrSource3D {
                        revision,
                        ..old.hdr.clone()
                    },
                    samples: n,
                    direct: Some(Arc::new(DirectSource3D {
                        identity: light.identity,
                        revision,
                        meters_per_scene_unit: light.meters_per_scene_unit,
                        directional: light.directional.clone(),
                        points: light.points.clone(),
                        spots: light.spots.clone(),
                        snapshot,
                        model,
                    })),
                    indirect: None,
                    observe: false,
                })
            };
            let mut packets = base.snapshot.source_packets().to_vec();
            let MaterialPacketSource3D::PbrMaterial {
                geometry,
                material,
                raster,
                ..
            } = packets[0].clone()
            else {
                unreachable!()
            };
            let translate = |x, z| {
                ModelPlacement3::try_new(
                    WorldPoint3::try_new(x, 0.0, z).unwrap(),
                    Orientation3::identity(),
                    PositiveScale3::one(),
                )
                .unwrap()
            };
            let mut placements = vec![translate(0.0, 0.0); packets.len()];
            // Real repeated occurrences out of view and out of light range.
            // They are still part of every current complete caster sequence.
            for i in 2..8 {
                packets.push(MaterialPacketSource3D::PbrMaterial {
                    geometry: geometry.clone(),
                    material: material.clone(),
                    raster,
                    stable_ordinal: i,
                });
                placements.push(translate(20.0 + i as f64 * 2.0, 0.0));
            }
            let snapshot = context
                .admit_material_snapshot(StructuralRevision::new(1), packets)
                .unwrap();
            let first = rebind(&base, snapshot.clone(), placements.clone(), 1);
            let mut viewport = r024_viewport(context.clone(), first.clone(), view);
            let metrics = active_metrics(938 + u64::from(kind), 32, 32, 1.0);
            let surface = metrics.surface_id;
            r024_prepare(&mut viewport, &metrics);
            let occluded = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
            assert_eq!(occluded, [0.0, 0.0, 0.0, 1.0]);

            placements[1] = translate(2.0, 0.0);
            let moved = rebind(&first, snapshot.clone(), placements.clone(), 2);
            let proof = viewport.direct_proof_for_test(surface).unwrap();
            let origin = view.pose().translation();
            assert!(proof.slot_preflight_for_test(&context, &first, &moved, origin));
            let changed_origin =
                WorldPoint3::try_new(origin.x().next_up(), origin.y(), origin.z()).unwrap();
            assert!(!proof.slot_preflight_for_test(&context, &first, &moved, changed_origin));
            assert!(!proof.slot_preflight_for_test(&foreign, &first, &moved, origin));
            let mut stale = rebind(&first, snapshot.clone(), placements.clone(), 2);
            Arc::get_mut(&mut stale).unwrap().direct = first.direct.clone();
            assert!(matches!(
                viewport.set_material_source_for_test(stale, Viewport3DViewRevision::new(1), view),
                Err(PbrError3D::Direct { .. }) | Err(PbrError3D::Association(_))
            ));

            viewport.set_pbr_timing_for_test(true);
            viewport
                .set_material_source_for_test(moved.clone(), Viewport3DViewRevision::new(1), view)
                .unwrap();
            r024_prepare(&mut viewport, &metrics);
            assert_eq!(
                viewport.assert_direct_full_parity_for_test(surface),
                (16, 0)
            );
            let timing = viewport.pbr_timing_for_test().unwrap().raster;
            assert_eq!(
                (timing.direct_slots_reused, timing.direct_slots_rebuilt),
                (7, 1)
            );
            let lit = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
            assert!(lit[0] > 0.005 && lit[3] == 1.0);
            let serial = viewport
                .status_for(surface)
                .unwrap()
                .committed_material()
                .unwrap()
                .request_serial();
            let swaps = viewport.hdr_swaps_for_test(surface);

            placements[1] = translate(0.5, 1.0);
            let refused = rebind(&moved, snapshot.clone(), placements.clone(), 3);
            let full_error = refused
                .direct
                .as_ref()
                .unwrap()
                .prepare_frame(&refused, view, view.pose().translation(), 32, 32)
                .err()
                .expect("full near-cap refusal");
            assert!(matches!(
                &full_error,
                PbrError3D::Direct {
                    field: "point near cap" | "spot near cap",
                    ..
                }
            ));
            viewport.set_pbr_timing_for_test(true);
            viewport
                .set_material_source_for_test(refused, Viewport3DViewRevision::new(1), view)
                .unwrap();
            viewport.prepare_custom_render(&metrics);
            assert_eq!(
                viewport
                    .material_failure_for_test(surface)
                    .unwrap()
                    .to_string(),
                full_error.to_string()
            );
            let timing = viewport.pbr_timing_for_test().unwrap().raster;
            assert_eq!(
                (timing.direct_slots_reused, timing.direct_slots_rebuilt),
                (7, 1)
            );
            assert_eq!(viewport.hdr_swaps_for_test(surface), swaps);
            assert_eq!(
                viewport
                    .status_for(surface)
                    .unwrap()
                    .committed_material()
                    .unwrap()
                    .request_serial(),
                serial
            );
            assert_eq!(
                read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu),
                lit
            );
            println!(
                "r025_local_slots N{n} kind={kind} shadow={occluded:?} lit={lit:?} refused={full_error}"
            );

            placements[1] = translate(2.0, 0.0);
            let mut current = moved;
            for (case, revision) in [("exposure", 4), ("bound", 5), ("light", 6), ("k", 7)] {
                let mut next = rebind(&current, snapshot.clone(), placements.clone(), revision);
                let next_source = Arc::get_mut(&mut next).unwrap();
                let direct = Arc::get_mut(next_source.direct.as_mut().unwrap()).unwrap();
                match case {
                    "exposure" => next_source.hdr.exposure_ev = 1.0,
                    "bound" => next_source.hdr.maximum_rgb[0] = 65.0,
                    "light" if kind == 1 => Arc::make_mut(&mut direct.points)[0].intensity[0] = 3.5,
                    "light" => Arc::make_mut(&mut direct.spots)[0].point.intensity[0] = 3.5,
                    "k" => direct.meters_per_scene_unit = 1.0f64.next_up(),
                    _ => unreachable!(),
                }
                viewport.set_pbr_timing_for_test(true);
                viewport
                    .set_material_source_for_test(
                        next.clone(),
                        Viewport3DViewRevision::new(1),
                        view,
                    )
                    .unwrap();
                r024_prepare(&mut viewport, &metrics);
                let timing = viewport.pbr_timing_for_test().unwrap().raster;
                assert_eq!(
                    (timing.direct_slots_reused, timing.direct_slots_rebuilt),
                    (0, 0),
                    "{case}"
                );
                assert_eq!(
                    viewport.assert_direct_full_parity_for_test(surface),
                    (16, 0)
                );
                current = next;
            }
            let signed_zero = translate(-0.0, 0.0);
            assert_ne!(
                placements[0].translation().x().to_bits(),
                signed_zero.translation().x().to_bits()
            );
            placements[0] = signed_zero;
            let next = rebind(&current, snapshot.clone(), placements.clone(), 8);
            viewport.set_pbr_timing_for_test(true);
            viewport
                .set_material_source_for_test(next.clone(), Viewport3DViewRevision::new(1), view)
                .unwrap();
            r024_prepare(&mut viewport, &metrics);
            let timing = viewport.pbr_timing_for_test().unwrap().raster;
            assert_eq!(
                (timing.direct_slots_reused, timing.direct_slots_rebuilt),
                (7, 1)
            );
            assert_eq!(
                viewport.assert_direct_full_parity_for_test(surface),
                (16, 0)
            );

            let mut replacement = rebind(&next, snapshot.clone(), placements.clone(), 9);
            Arc::get_mut(&mut replacement).unwrap().hdr.identity += 1;
            viewport.set_pbr_timing_for_test(true);
            viewport
                .replace_pbr_scene(
                    crate::three_d::PbrScene3D(replacement.clone()),
                    Viewport3DViewRevision::new(1),
                    view,
                )
                .unwrap();
            r024_prepare(&mut viewport, &metrics);
            let timing = viewport.pbr_timing_for_test().unwrap().raster;
            assert_eq!(
                (timing.direct_slots_reused, timing.direct_slots_rebuilt),
                (0, 0)
            );

            let mut packets = snapshot.source_packets().to_vec();
            packets.swap(0, 1);
            placements.swap(0, 1);
            let reordered = context
                .admit_material_snapshot(StructuralRevision::new(2), packets)
                .unwrap();
            let next = rebind(&replacement, reordered.clone(), placements.clone(), 10);
            viewport.set_pbr_timing_for_test(true);
            viewport
                .set_material_source_for_test(next.clone(), Viewport3DViewRevision::new(1), view)
                .unwrap();
            r024_prepare(&mut viewport, &metrics);
            let timing = viewport.pbr_timing_for_test().unwrap().raster;
            assert_eq!(
                (timing.direct_slots_reused, timing.direct_slots_rebuilt),
                (0, 0)
            );
            assert_eq!(
                viewport.assert_direct_full_parity_for_test(surface),
                (16, 0)
            );

            let resized = active_metrics(938 + u64::from(kind), 40, 32, 1.0);
            let next = rebind(&next, reordered, placements, 11);
            viewport.set_pbr_timing_for_test(true);
            viewport
                .set_material_source_for_test(next, Viewport3DViewRevision::new(1), view)
                .unwrap();
            r024_prepare(&mut viewport, &resized);
            let timing = viewport.pbr_timing_for_test().unwrap().raster;
            assert_eq!(
                (timing.direct_slots_reused, timing.direct_slots_rebuilt),
                (0, 0)
            );
            viewport.on_unmount();
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
        }
    }
}

#[test]
fn r025_actual_full_nine_sources_and_budget_failure_preserve_old_front_then_zero_d_retires() {
    use crate::three_d::direct_shadow::{DirectSource3D, POOL_BYTES, PointLight3D, SpotLight3D};
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R025: real Device required");
    let gpu = renderer.gpu_resources();
    for n in [1, 4] {
        let mut policy = PolicyLimits3D::conservative();
        policy.max_total_attachment_bytes = POOL_BYTES + (20 * u64::from(n) + 16) * 32 * 32;
        policy.max_single_target_attachment_bytes = policy.max_total_attachment_bytes;
        let context = Arc::new(Context3D::with_policy(gpu.clone(), policy).unwrap());
        let mut source = r025_source(&context, n, 0, 1.0);
        let scene = Arc::get_mut(&mut source).unwrap();
        let d = Arc::get_mut(scene.direct.as_mut().unwrap()).unwrap();
        d.points = (0..4)
            .map(|i| PointLight3D {
                position: WorldPoint3::try_new(0.1 * f64::from(i), 0.0, 2.0).unwrap(),
                intensity: [
                    0.1 * (i + 1) as f32,
                    0.05 * (i + 1) as f32,
                    0.025 * (i + 1) as f32,
                ],
                radius_m: 0.5,
                range_m: 10.0,
            })
            .collect::<Vec<_>>()
            .into();
        d.spots = d
            .points
            .iter()
            .map(|p| SpotLight3D {
                point: p.clone(),
                emitter_to_scene: glam::DVec3::new(-p.position.x(), 0.0, -2.0)
                    .normalize()
                    .to_array(),
                inner_radians: 0.2,
                outer_radians: 0.7,
            })
            .collect::<Vec<_>>()
            .into();
        let mut viewport = r024_viewport(context.clone(), source.clone(), r025_view());
        let metrics = active_metrics(950, 32, 32, 1.0);
        r024_prepare(&mut viewport, &metrics);
        let pixel = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        let proof = viewport.direct_proof_for_test(metrics.surface_id).unwrap();
        assert_eq!(proof.counts, [1, 4, 4, 0]);
        assert_eq!(proof.faces.len(), 31);
        let mut faces = proof.faces.clone();
        faces.sort_unstable();
        assert_eq!(faces, (0..31).collect::<Vec<_>>());
        assert!(pixel[0] > pixel[1] && pixel[1] > pixel[2]);
        let receiver = glam::DVec3::new(1.0 / 32.0, -1.0 / 32.0, 0.0);
        let v = (glam::DVec3::new(0.0, 0.0, 2.0) - receiver).normalize();
        let mut envelope_color = [1.0 / (std::f64::consts::PI * 2.0 * (v.z + 1.0)); 3];
        for p in source.direct.as_ref().unwrap().points.iter() {
            let delta = glam::DVec3::new(p.position.x(), p.position.y(), p.position.z()) - receiver;
            let d = delta.length();
            let nl = delta.z / d;
            let w = (1.0 - (d / p.range_m).powi(4)).powi(2);
            let f_cos = nl / (std::f64::consts::PI * (nl + 1.0) * (v.z + 1.0));
            for c in 0..3 {
                envelope_color[c] += 2.0 * f_cos * f64::from(p.intensity[c]) * w / d.powi(2);
            }
        }
        for c in 0..3 {
            let expected = envelope_color[c] / (1.0 + envelope_color[c]);
            assert!(
                (f64::from(pixel[c]) - expected).abs() < 0.001,
                "all9 actual direct sum {pixel:?} versus r1 closed form {expected}"
            );
        }
        let before = context.target_charges_for_test();
        let swaps = viewport.hdr_swaps_for_test(metrics.surface_id);
        let next_direct = DirectSource3D {
            identity: 700,
            revision: 2,
            meters_per_scene_unit: 1.0,
            directional: source.direct.as_ref().unwrap().directional.clone(),
            points: source.direct.as_ref().unwrap().points.clone(),
            spots: source.direct.as_ref().unwrap().spots.clone(),
            snapshot: source.snapshot.clone(),
            model: source.model.clone(),
        };
        let next = Arc::new(MaterialSceneSource3D {
            snapshot: source.snapshot.clone(),
            model: source.model.clone(),
            hdr: crate::three_d::hdr::HdrSource3D {
                revision: 2,
                ..source.hdr.clone()
            },
            samples: n,
            direct: Some(Arc::new(next_direct)),
            observe: false,
            indirect: None,
        });
        viewport
            .set_material_source_for_test(next, Viewport3DViewRevision::new(1), r025_view())
            .unwrap();
        viewport.prepare_custom_render(&metrics);
        assert!(matches!(
            viewport.material_failure_for_test(metrics.surface_id),
            Some(crate::three_d::pbr::PbrError3D::Context(
                Context3DError::PolicyBudgetExceeded {
                    budget: PolicyBudget3D::TotalAttachmentBytes,
                    ..
                }
            ))
        ));
        assert_eq!(context.target_charges_for_test(), before);
        assert_eq!(swaps, viewport.hdr_swaps_for_test(metrics.surface_id));
        assert_eq!(
            read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu),
            pixel
        );
        assert!(Arc::ptr_eq(
            viewport
                .committed_material_source_for_test(metrics.surface_id)
                .unwrap(),
            &source
        ));
        let absent = Arc::new(MaterialSceneSource3D {
            snapshot: source.snapshot.clone(),
            model: source.model.clone(),
            hdr: crate::three_d::hdr::HdrSource3D {
                revision: 3,
                ..source.hdr.clone()
            },
            samples: n,
            direct: None,
            observe: false,
            indirect: None,
        });
        viewport
            .set_material_source_for_test(absent, Viewport3DViewRevision::new(1), r025_view())
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        assert_eq!(
            read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu),
            [0.0, 0.0, 0.0, 1.0]
        );
        assert!(viewport.direct_proof_for_test(metrics.surface_id).is_none());
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert!(context.resource_usage().unwrap().resident_texture_bytes < POOL_BYTES);
        assert_eq!(
            context.target_charges_for_test().1,
            (20 * u64::from(n) + 16) * 32 * 32
        );
        std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R025 N{n} all9 sources/31 actual faces: {pixel:?}; failed full-pool successor kept original source/front; D=0 covered black and shadow charges retired\n")).unwrap();
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
    }
}

#[test]
fn r025_actual_last_local_slot_light_movement_and_three_directional_cascades() {
    use crate::three_d::direct_shadow::{PointLight3D, SpotLight3D};
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R025: actual slot/cascade Device required");
    let gpu = renderer.gpu_resources();
    for n in [1, 4] {
        for kind in [1, 2] {
            let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
            let mut viewport = None;
            let mut observed = Vec::new();
            let metrics = active_metrics(958, 32, 32, 1.0);
            for (step, caster) in [0, 1, 1].into_iter().enumerate() {
                let (mut source, view) = r025_occluder_source(
                    &context,
                    n,
                    kind,
                    caster,
                    Orientation3::identity(),
                    step as u64 + 1,
                );
                let scene = Arc::get_mut(&mut source).unwrap();
                let d = Arc::get_mut(scene.direct.as_mut().unwrap()).unwrap();
                let mut selected = if kind == 1 {
                    d.points[0].clone()
                } else {
                    d.spots[0].point.clone()
                };
                if step == 2 {
                    selected.position = WorldPoint3::try_new(-1.0, 0.0, 2.0).unwrap();
                }
                let mut points = vec![
                    PointLight3D {
                        position: WorldPoint3::try_new(4.0, 4.0, 2.0).unwrap(),
                        intensity: [0.0; 3],
                        radius_m: 0.5,
                        range_m: 10.0,
                    };
                    3
                ];
                points.push(selected);
                if kind == 1 {
                    d.points = points.into();
                } else {
                    d.spots = points
                        .into_iter()
                        .map(|p| {
                            let axis =
                                -glam::DVec3::new(p.position.x(), p.position.y(), p.position.z())
                                    .normalize();
                            SpotLight3D {
                                point: p,
                                emitter_to_scene: axis.to_array(),
                                inner_radians: 0.2,
                                outer_radians: 0.7,
                            }
                        })
                        .collect::<Vec<_>>()
                        .into();
                }
                if let Some(v) = viewport.as_mut() {
                    Viewport3D::set_material_source_for_test(
                        v,
                        source,
                        Viewport3DViewRevision::new(1),
                        view,
                    )
                    .unwrap();
                } else {
                    viewport = Some(r024_viewport(context.clone(), source, view));
                }
                let v = viewport.as_mut().unwrap();
                r024_prepare(v, &metrics);
                let proof = v.direct_proof_for_test(metrics.surface_id).unwrap();
                assert_eq!(
                    proof.counts,
                    if kind == 1 {
                        [0, 4, 0, 0]
                    } else {
                        [0, 0, 4, 0]
                    }
                );
                observed.push(read_r027_fp16(
                    v.hdr_front_for_test(metrics.surface_id),
                    &gpu,
                ));
            }
            assert!(observed[0][0] > 0.01 && observed[2][0] > 0.01);
            assert_eq!(
                &observed[1][..3],
                &[0.0; 3],
                "slot3 sampled another source map"
            );
            assert!(observed.iter().all(|p| p[3] == 1.0));
            std::io::Write::write_fmt(
                &mut std::io::stderr(),
                format_args!(
                    "R025 actual N{n} kind{kind} slot3 lit/blocked/moved-light={observed:?}\n"
                ),
            )
            .unwrap();
            viewport.as_mut().unwrap().on_unmount();
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), (0, 0));
        }
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let mut results = Vec::new();
        let metrics = active_metrics(959, 32, 32, 1.0);
        for perspective in [false, true] {
            for (cascade, camera_z) in [1.0, 2.0, 6.0].into_iter().enumerate() {
                let mut values = Vec::new();
                for caster in [0, 1] {
                    let (source, _) =
                        r025_occluder_source(&context, n, 0, caster, Orientation3::identity(), 1);
                    let projection = if perspective {
                        PerspectiveProjection::try_finite(0.05, 0.1, 10.0)
                            .unwrap()
                            .into()
                    } else {
                        crate::three_d::OrthographicProjection::try_new(0.4, 0.1, 10.0)
                            .unwrap()
                            .into()
                    };
                    let view = ViewDescriptor3::new(
                        RigidPose3::new(
                            WorldPoint3::try_new(0.0, 0.0, camera_z).unwrap(),
                            Orientation3::identity(),
                        ),
                        projection,
                    );
                    let frame = source
                        .direct
                        .as_ref()
                        .unwrap()
                        .prepare_frame(&source, view, WorldPoint3::origin(), 32, 32)
                        .unwrap();
                    assert_eq!(frame.depth_proofs.len(), 3);
                    for (c, proof) in frame.depth_proofs.iter().enumerate() {
                        assert!(proof.range[0] > 0.0 && proof.range[1] < 1.0);
                        assert!(proof.corners.iter().all(|z| z[0] > 0.0 && z[1] < 1.0));
                        assert_eq!(
                            proof.row,
                            frame.transforms.matrices[c].map(|column| column[2])
                        );
                        assert!(
                            proof.t == 1.0 || (1..=24).any(|k| proof.t == 1.0 - 2.0f64.powi(-k))
                        );
                    }
                    if !perspective && camera_z == 1.0 && caster == 0 {
                        let proof = &frame.depth_proofs[2];
                        assert!(proof.t < 1.0);
                        std::io::Write::write_fmt(&mut std::io::stderr(),format_args!(
                            "R025 corrected N{n} camera1 cascade2: t={:.17}, packed row={:?}, all-source/corner z={:?}, far corners={:?}\n",proof.t,proof.row,proof.range,&proof.corners[4..]
                        )).unwrap();
                    }
                    let mut viewport = r024_viewport(context.clone(), source, view);
                    r024_prepare(&mut viewport, &metrics);
                    values.push(read_r027_fp16(
                        viewport.hdr_front_for_test(metrics.surface_id),
                        &gpu,
                    ));
                    viewport.on_unmount();
                    renderer.drain_pending_image_registrations();
                    gpu.device.poll(wgpu::PollType::Wait).unwrap();
                }
                assert!(values[0][0] > 0.01);
                assert_eq!(
                    &values[1][..3],
                    &[0.0; 3],
                    "directional cascade{cascade} projection{perspective}"
                );
                results.push((perspective, cascade, values));
            }
        }
        std::io::Write::write_fmt(
            &mut std::io::stderr(),
            format_args!(
                "R025 actual N{n} orthographic/perspective three-cascade lit/blocked={results:?}\n"
            ),
        )
        .unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
    }
}

#[test]
fn r025_actual_depth_envelopes_cover_rotated_scaled_origins_and_refuse_extreme_cancellation() {
    use crate::three_d::direct_shadow::{DirectSource3D, Directional3D};
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R025: envelope Device required");
    let gpu = renderer.gpu_resources();
    let configurations = [
        (glam::Quat::IDENTITY, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], 1.0),
        (
            glam::Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            [1032.0, -2048.0, 8.0],
            [2.0, 1.0, 4.0],
            2.0,
        ),
        (
            glam::Quat::from_rotation_y(std::f32::consts::PI),
            [-4096.0, 72.0, -32.0],
            [1.0, 3.0, 2.0],
            1.0,
        ),
    ];
    for n in [1, 4] {
        for (case, (q, translation, scale, k)) in configurations.into_iter().enumerate() {
            let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
            let rotation = Orientation3::try_from_xyzw(q.x, q.y, q.z, q.w).unwrap();
            let (mut source, _) = r025_occluder_source(&context, n, 0, 0, rotation, 1);
            let scene = Arc::get_mut(&mut source).unwrap();
            let origin =
                WorldPoint3::try_new(translation[0], translation[1], translation[2]).unwrap();
            let placement = ModelPlacement3::try_new(
                origin,
                rotation,
                PositiveScale3::try_new(scale[0], scale[1], scale[2]).unwrap(),
            )
            .unwrap();
            scene.model = context
                .admit_material_model(
                    scene.snapshot.clone(),
                    ModelRevision::new(2),
                    vec![placement],
                )
                .unwrap();
            let d = Arc::get_mut(scene.direct.as_mut().unwrap()).unwrap();
            d.model = scene.model.clone();
            d.meters_per_scene_unit = k;
            let dq = glam::DQuat::from_xyzw(
                f64::from(rotation.x()),
                f64::from(rotation.y()),
                f64::from(rotation.z()),
                f64::from(rotation.w()),
            );
            let camera =
                glam::DVec3::from_array(translation) + dq * glam::DVec3::new(0.0, 0.0, 2.0);
            let view = ViewDescriptor3::new(
                RigidPose3::new(
                    WorldPoint3::try_new(camera.x, camera.y, camera.z).unwrap(),
                    rotation,
                ),
                crate::three_d::OrthographicProjection::try_new(0.4, 0.1, 10.0)
                    .unwrap()
                    .into(),
            );
            let frame = source
                .direct
                .as_ref()
                .unwrap()
                .prepare_frame(&source, view, origin, 32, 32)
                .unwrap();
            assert_eq!(frame.depth_proofs.len(), 3);
            for proof in &frame.depth_proofs {
                assert!(proof.range[0] > 0.0 && proof.range[1] < 1.0);
                assert!(proof.corners.iter().all(|z| z[0] > 0.0 && z[1] < 1.0));
            }
            let mut viewport = r024_viewport(context.clone(), source, view);
            let metrics = active_metrics(960, 32, 32, 1.0);
            r024_prepare(&mut viewport, &metrics);
            let pixel = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
            assert!(pixel[0] > 0.0 && pixel[..3].iter().all(|v| v.is_finite()));
            assert_eq!(pixel[3], 1.0);
            std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R025 actual N{n} envelope rotation/origin/scale case{case}: {pixel:?}; three complete strict depth intervals\n")).unwrap();
            viewport.on_unmount();
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), (0, 0));
        }
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let source = r025_source(&context, n, 0, 1.0);
        let mut viewport = r024_viewport(context.clone(), source.clone(), r025_view());
        let metrics = active_metrics(961, 32, 32, 1.0);
        r024_prepare(&mut viewport, &metrics);
        let pixel = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        let swaps = viewport.hdr_swaps_for_test(metrics.surface_id);
        let charges = context.target_charges_for_test();
        // Finite f32 source and exactly representable inverse translation. The
        // source-to-metric cancellation uncertainty is comparable to the entire
        // fitted source span; none of the25 allowed contractions certifies it.
        let center = 1e20f32;
        let step = 2.0f32.powi(44);
        let vertices = [
            [center - step, -1.0, 0.0],
            [center + step, -1.0, 0.0],
            [center, 1.0, 0.0],
        ]
        .map(|p| PbrVertexSource3D {
            position: point(p[0], p[1], p[2]),
            normal: PbrUnitDirection3D::try_new([0.0, 0.0, 1.0]).unwrap(),
            uv0: None,
            color: None,
            tangent: None,
        })
        .to_vec();
        let placement = ModelPlacement3::try_new(
            WorldPoint3::try_new(-f64::from(center), 0.0, 0.0).unwrap(),
            Orientation3::identity(),
            PositiveScale3::one(),
        )
        .unwrap();
        let mut next = r024_source(
            &context,
            vertices,
            PbrMaterialSource3D::defaults(1, 2),
            n,
            false,
            placement,
            2,
        );
        let s = Arc::get_mut(&mut next).unwrap();
        s.hdr.maximum_rgb = [64.0; 3];
        s.direct = Some(Arc::new(DirectSource3D {
            identity: s.hdr.identity,
            revision: s.hdr.revision,
            meters_per_scene_unit: 1.0,
            directional: Some(Directional3D {
                surface_to_source: glam::DVec3::new(1.0, 0.0, 2.0).normalize().to_array(),
                irradiance: [1.0; 3],
                shadow_far_m: 8.0,
            }),
            points: Arc::from([]),
            spots: Arc::from([]),
            snapshot: s.snapshot.clone(),
            model: s.model.clone(),
        }));
        let refusal = next
            .direct
            .as_ref()
            .unwrap()
            .prepare_frame(&next, r025_view(), WorldPoint3::origin(), 32, 32)
            .err()
            .expect("extreme source unexpectedly certified");
        assert!(
            matches!(
                refusal,
                crate::three_d::pbr::PbrError3D::Direct {
                    field: "directional f32 coverage",
                    cause: "no finite certified depth envelope among25 candidates"
                }
            ),
            "{refusal:?}"
        );
        viewport
            .set_material_source_for_test(next, Viewport3DViewRevision::new(1), r025_view())
            .unwrap();
        let audit = custom_render_audit::snapshot();
        viewport.prepare_custom_render(&metrics);
        assert_eq!(
            custom_render_audit::snapshot(),
            audit,
            "refused envelope encoded/submitted or published"
        );
        assert_eq!(
            viewport.material_failure_for_test(metrics.surface_id),
            Some(&refusal)
        );
        assert_eq!(viewport.hdr_swaps_for_test(metrics.surface_id), swaps);
        assert_eq!(context.target_charges_for_test(), charges);
        assert_eq!(
            read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu),
            pixel
        );
        assert!(Arc::ptr_eq(
            viewport
                .committed_material_source_for_test(metrics.surface_id)
                .unwrap(),
            &source
        ));
        std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R025 N{n} extreme cancellation: {refusal:?}; no encode/submit/publication, original source/front/charges preserved\n")).unwrap();
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
    }
}

fn r025_observation_at(
    viewport: &Viewport3D,
    surface: SurfaceId,
    gpu: &crate::renderer::wgpu_renderer::GpuResources,
    x: u32,
    y: u32,
) -> [[f32; 4]; 20] {
    let observation = viewport.material_observation_for_test(surface).unwrap();
    let width = viewport.hdr_front_for_test(surface).width();
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("R025 actual source-flat fragment readback"),
        size: 320,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(
        &observation.values,
        u64::from(y * width + x) * 320,
        &buffer,
        0,
        320,
    );
    gpu.queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    rx.recv().unwrap().unwrap();
    let bytes = buffer.slice(..).get_mapped_range();
    let result = bytemuck::pod_read_unaligned(&bytes);
    drop(bytes);
    buffer.unmap();
    result
}

fn r025_observed_source(
    context: &Context3D,
    n: u32,
    partial: bool,
    back: bool,
) -> (Arc<MaterialSceneSource3D>, ViewDescriptor3) {
    use crate::three_d::direct_shadow::{DirectSource3D, Directional3D};
    let rotation = if back {
        Orientation3::try_from_xyzw(0.0, 1.0, 0.0, 0.0).unwrap()
    } else {
        Orientation3::identity()
    };
    let placement = ModelPlacement3::try_new(
        WorldPoint3::origin(),
        rotation,
        if partial {
            PositiveScale3::one()
        } else {
            PositiveScale3::try_new(2.0, 1.0, 4.0).unwrap()
        },
    )
    .unwrap();
    let mut material = PbrMaterialSource3D::defaults(2, 1);
    material.double_sided = back;
    let (vertices, indices) = if partial {
        let mut v = super::three_d_geometry::r024_vertices();
        for (i, ([x, y], uv)) in [
            [0.0, 35.0 / 256.0],
            [-1.0, 28.0 / 256.0],
            [1.0, 28.0 / 256.0],
        ]
        .into_iter()
        .zip([[0.5, 1.0], [0.0, 0.0], [1.0, 0.0]])
        .enumerate()
        {
            v[i].position = point(0.5 + x, -0.5 + y, 0.0);
            v[i].uv0 = Some(crate::three_d::TextureCoordinate2::try_new(uv[0], uv[1]).unwrap());
            v[i].normal = PbrUnitDirection3D::try_new(
                [[0.0, 0.0, 1.0], [0.6, 0.0, 0.8], [-0.6, 0.0, 0.8]][i],
            )
            .unwrap();
            v[i].tangent = Some((
                PbrUnitDirection3D::try_new(
                    [[1.0, 0.0, 0.0], [0.8, 0.0, -0.6], [0.8, 0.0, 0.6]][i],
                )
                .unwrap(),
                1.0,
            ));
            v[i].color = Some(crate::three_d::LinearVertexColorRgba8::from_linear_unorm8(
                if i == 0 { 255 } else { 0 },
                if i == 0 { 255 } else { 0 },
                if i == 0 { 255 } else { 0 },
                255,
            ));
        }
        let tex = context
            .register_texture(
                crate::three_d::Texture3D::try_new(
                    1,
                    1,
                    crate::three_d::TextureFormat3D::Rgba8Unorm,
                    vec![128, 128, 255, 255],
                )
                .unwrap(),
            )
            .unwrap();
        let sampler = context
            .register_sampler(crate::three_d::Sampler3D::default())
            .unwrap();
        material.roles[1] = Some(PbrRoleBinding3D::V1 {
            texture: tex.handle().clone(),
            sampler: sampler.handle().clone(),
        });
        (v, GeometryIndices::Unindexed)
    } else {
        let v = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, -0.5],
        ]
        .into_iter()
        .map(|p| PbrVertexSource3D {
            position: point(p[0], p[1], p[2]),
            normal: PbrUnitDirection3D::try_new([0.0, 0.0, 1.0]).unwrap(),
            uv0: None,
            color: None,
            tangent: None,
        })
        .collect();
        (v, GeometryIndices::from_u16(vec![0, 1, 2, 1, 0, 3]))
    };
    let geometry = context
        .register_pbr_geometry(
            PbrGeometrySource3D::try_new(vertices, indices).unwrap(),
            None,
        )
        .unwrap();
    let material = context.register_pbr_material(material, None).unwrap();
    let snapshot = context
        .admit_material_snapshot(
            StructuralRevision::new(1),
            vec![MaterialPacketSource3D::PbrMaterial {
                geometry,
                material,
                raster: if back {
                    RasterMode::DoubleSided
                } else {
                    RasterMode::SingleSided
                },
                stable_ordinal: 0,
            }],
        )
        .unwrap();
    let model = context
        .admit_material_model(snapshot.clone(), ModelRevision::new(1), vec![placement])
        .unwrap();
    let direct = DirectSource3D {
        identity: 704,
        revision: 1,
        meters_per_scene_unit: if partial { 1.0 } else { 2.0 },
        directional: Some(Directional3D {
            surface_to_source: [0.0, 0.0, 1.0],
            irradiance: [1.0; 3],
            shadow_far_m: 16.0,
        }),
        points: Arc::from([]),
        spots: Arc::from([]),
        snapshot: snapshot.clone(),
        model: model.clone(),
    };
    let source = Arc::new(MaterialSceneSource3D {
        snapshot,
        model,
        hdr: crate::three_d::hdr::HdrSource3D {
            identity: 704,
            revision: 1,
            exposure_ev: 0.0,
            maximum_rgb: [4.0; 3],
        },
        samples: n,
        direct: Some(Arc::new(direct)),
        observe: true,
        indirect: None,
    });
    let eye = if partial {
        WorldPoint3::try_new(0.0, 0.0, 2.0).unwrap()
    } else {
        WorldPoint3::try_new(if back { -0.5 } else { 0.5 }, 0.0, 4.0).unwrap()
    };
    let view = ViewDescriptor3::new(
        RigidPose3::new(eye, Orientation3::identity()),
        crate::three_d::OrthographicProjection::try_new(
            if partial { 32.0 } else { 2.0 },
            0.1,
            10.0,
        )
        .unwrap()
        .into(),
    );
    (source, view)
}

#[test]
fn r025_actual_flat_shared_faces_nonuniform_backface_clipping_and_partial_centroid_n4() {
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R025: actual flat-interstage Device required");
    let gpu = renderer.gpu_resources();
    for n in [1, 4] {
        for back in [false, true] {
            let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
            let (source, view) = r025_observed_source(&context, n, false, back);
            let mut viewport = r024_viewport(context.clone(), source, view);
            let metrics = active_metrics(970, 32, 32, 1.0);
            r024_prepare(&mut viewport, &metrics);
            let a = r025_observation_at(&viewport, metrics.surface_id, &gpu, 16, 8);
            let b = r025_observation_at(&viewport, metrics.surface_id, &gpu, 16, 24);
            assert_eq!(a[0][3], 1.0);
            assert_eq!(b[0][3], 1.0);
            assert!((a[0][2] - 1.0).abs() < 0.00001);
            let expected = [
                0.0,
                if back {
                    2.0 / 5.0f32.sqrt()
                } else {
                    -2.0 / 5.0f32.sqrt()
                },
                1.0 / 5.0f32.sqrt(),
            ];
            for c in 0..3 {
                assert!(
                    (b[0][c] - expected[c]).abs() < 0.00001,
                    "flat source face after true inverse transpose/backface: {b:?}"
                );
            }
            assert_eq!(a[2][..3], [0.0, 0.0, 1.0]);
            assert!((b[2][1] + 1.0 / 5.0f32.sqrt()).abs() < 0.00001);
            assert_eq!(a[1][3], if back { 0.0 } else { 1.0 });
            assert!(
                (b[0][1] - b[1][1]).abs() > 0.8,
                "geometric face was replaced by smooth shading N"
            );
            std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R025 N{n} actual clipped shared faces k2 scale(2,1,4) back{back}: NgA={:?},NgB={:?},shadeB={:?}\n",a[0],b[0],b[1])).unwrap();
            viewport.on_unmount();
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
        }
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let (source, view) = r025_observed_source(&context, n, true, false);
        let mut viewport = r024_viewport(context.clone(), source, view);
        let metrics = active_metrics(971, 32, 32, 1.0);
        r024_prepare(&mut viewport, &metrics);
        let pixel = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        let row = r025_observation_at(&viewport, metrics.surface_id, &gpu, 16, 16);
        if n == 1 {
            assert_eq!(pixel, [0.0; 4]);
            assert_eq!(row[0], [0.0; 4]);
        } else {
            assert!(
                pixel[3] > 0.0 && pixel[3] < 1.0,
                "actual partial N4 sample coverage must be observed"
            );
            assert_eq!(row[0], [0.0, 0.0, 1.0, 1.0]);
            assert!(row[7][3] >= 0.75 && row[8][3] >= 3.0 / 32.0);
            assert!(row[4].iter().all(|c| (0.0..=1.0).contains(c)));
            let x = row[3][0];
            let y = row[3][1];
            let a = glam::Vec2::new(0.5, -0.5 + 35.0 / 256.0);
            let b = glam::Vec2::new(-0.5, -0.5 + 28.0 / 256.0);
            let c = glam::Vec2::new(1.5, -0.5 + 28.0 / 256.0);
            let p = glam::Vec2::new(x, y);
            let area = (b - a).perp_dot(c - a);
            let wb = (p - a).perp_dot(c - a) / area;
            let wc = (b - a).perp_dot(p - a) / area;
            assert!(wb >= 0.0 && wc >= 0.0 && wb + wc <= 1.0);
            assert!(row[9][1] < 0.0, "UV0 stays center, not silently centroid");
        }
        std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R025 actual center-outside N{n}: FP16={pixel:?}; flatNg={:?}; local bounds={}/{}; color={:?}; receiver={:?}; centerUV={:?}\n",row[0],row[7][3],row[8][3],row[4],row[3],row[9])).unwrap();
        viewport.on_unmount();
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
    }
}

fn r024_observation(
    viewport: &Viewport3D,
    surface: SurfaceId,
    gpu: &crate::renderer::wgpu_renderer::GpuResources,
) -> [[f32; 4]; 11] {
    let o = viewport
        .material_observation_for_test(surface)
        .expect("real material fragment observation");
    let texture = viewport.hdr_front_for_test(surface);
    let index = (texture.height() / 2) * texture.width() + texture.width() / 2;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("actual R024 numeric observation readback"),
        size: 176,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(&o.values, u64::from(index) * 176, &buffer, 0, 176);
    gpu.queue.submit([encoder.finish()]);
    let (s, r) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |v| s.send(v).unwrap());
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    r.recv().unwrap().unwrap();
    let bytes = buffer.slice(..).get_mapped_range();
    let out = bytemuck::pod_read_unaligned(&bytes);
    drop(bytes);
    buffer.unmap();
    out
}

#[test]
fn r025_actual_production_direct_partial_n4_fp16_to_ordinary_white_image() {
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R025: Image-composition Device required");
    let gpu = renderer.gpu_resources();
    for n in [1, 4] {
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let (mut source, view) = r025_observed_source(&context, n, true, false);
        Arc::get_mut(&mut source).unwrap().observe = false;
        let viewport = r024_viewport(context.clone(), source, view);
        let rect = RectF::new(0.0, 0.0, 34.0, 34.0);
        let mut compositor = Compositor::new(rect);
        let surface = compositor.create_surface(0, rect, SceneKey::BASE);
        renderer
            .register_headless_render_target(surface, (34, 34), 1.0)
            .unwrap();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
            None,
            0,
        );
        let child = tree.add_child(root, Box::new(viewport), None, 0);
        tree.replace_widget_only(
            root,
            Box::new(
                Panel::new(child)
                    .with_padding(0.0)
                    .with_background(crate::core::paint::Color::WHITE),
            ),
        );
        let frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
            &mut tree,
            root,
            Constraints::tight(Size::new(34.0, 34.0)),
            &Theme::default(),
            &mut FontManagerTextEngine::new(),
            &IconRegistry::new(&[]),
            CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(34, 34), 1.0).unwrap(),
        );
        let viewport = tree_viewport(&tree, child);
        assert_eq!(
            viewport.status_for(surface).unwrap().state(),
            Viewport3DLifecycleState::Committed,
            "{:?}",
            viewport.material_failure_for_test(surface)
        );
        assert!(viewport.material_observation_for_test(surface).is_none());
        let final_pixel = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
        if n == 1 {
            assert_eq!(final_pixel, [0.0; 4]);
        } else {
            assert!(final_pixel[3] > 0.0 && final_pixel[3] < 1.0);
            assert!(
                final_pixel[..3]
                    .iter()
                    .all(|c| *c >= 0.0 && *c <= final_pixel[3])
            );
        }
        let admission = viewport.custom_render_admission().unwrap();
        let mut bindings = CustomRenderPresentationBindings::default();
        bindings
            .publish_for_target(
                surface,
                admission.presentation_id(),
                admission
                    .presentation_binding(viewport.target_texture_id_for_test(surface).unwrap()),
            )
            .unwrap();
        let mut scene = SceneGraph::new();
        scene.root = frame.scene_root;
        let scenes = std::collections::HashMap::from([(surface, scene)]);
        let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
            &scenes,
            compositor.snapshot_multi(),
            &mut MeshCache::new(),
            &mut bindings.begin_materialization_for_test(0),
            |_| 1.0,
            0,
        ).expect("scene must satisfy DrawPlan Build admission");
        renderer.drain_pending_image_registrations();
        let compiled = renderer
            .compile_multi(&plan)
            .unwrap()
            .expect_ready("native Compile must be ready");
        let composed = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
        for c in 0..3 {
            let encoded = f32::from(composed[c]) / 255.0;
            let linear = if encoded <= 0.04045 {
                encoded / 12.92
            } else {
                ((encoded + 0.055) / 1.055).powf(2.4)
            };
            assert!(
                (linear - (final_pixel[c] + 1.0 - final_pixel[3])).abs() < 0.02,
                "R025 ordinary sampled premultiplied Image {composed:?} from {final_pixel:?}"
            );
        }
        assert_eq!(composed[3], 255);
        std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R025 actual production D N{n} partial coverage: FP16={final_pixel:?} -> ordinary WHITE-tint/white-backdrop Image={composed:?}\n")).unwrap();
    }
}

#[test]
fn r025_explicit_d_on_empty_geometry_still_owns_full_pool_and_zero_d_withdraws_it() {
    use crate::three_d::direct_shadow::{DirectSource3D, Directional3D, POOL_BYTES};
    let mut renderer =
        pollster::block_on(WgpuRenderer::new_headless()).expect("UNVERIFIED R025: Device required");
    let gpu = renderer.gpu_resources();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    let snapshot = context
        .admit_material_snapshot(StructuralRevision::new(1), vec![])
        .unwrap();
    let model = context
        .admit_material_model(snapshot.clone(), ModelRevision::new(1), vec![])
        .unwrap();
    let direct = DirectSource3D {
        identity: 705,
        revision: 1,
        meters_per_scene_unit: 1.0,
        directional: Some(Directional3D {
            surface_to_source: [0.0, 0.0, 1.0],
            irradiance: [1.0; 3],
            shadow_far_m: 8.0,
        }),
        points: Arc::from([]),
        spots: Arc::from([]),
        snapshot: snapshot.clone(),
        model: model.clone(),
    };
    let scene = Arc::new(MaterialSceneSource3D {
        snapshot: snapshot.clone(),
        model: model.clone(),
        hdr: crate::three_d::hdr::HdrSource3D {
            identity: 705,
            revision: 1,
            exposure_ev: 0.0,
            maximum_rgb: [0.0; 3],
        },
        samples: 1,
        direct: Some(Arc::new(direct)),
        observe: false,
        indirect: None,
    });
    let mut viewport = r024_viewport(context.clone(), scene.clone(), r025_view());
    let metrics = active_metrics(975, 32, 32, 1.0);
    r024_prepare(&mut viewport, &metrics);
    assert_eq!(
        read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu),
        [0.0; 4]
    );
    assert_eq!(
        viewport
            .direct_proof_for_test(metrics.surface_id)
            .unwrap()
            .faces
            .len(),
        3
    );
    assert!(context.resource_usage().unwrap().resident_texture_bytes >= POOL_BYTES);
    let absent = Arc::new(MaterialSceneSource3D {
        snapshot,
        model,
        hdr: crate::three_d::hdr::HdrSource3D {
            revision: 2,
            ..scene.hdr.clone()
        },
        samples: 1,
        direct: None,
        observe: false,
        indirect: None,
    });
    viewport
        .set_material_source_for_test(absent, Viewport3DViewRevision::new(1), r025_view())
        .unwrap();
    r024_prepare(&mut viewport, &metrics);
    assert!(viewport.direct_proof_for_test(metrics.surface_id).is_none());
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    assert!(context.resource_usage().unwrap().resident_texture_bytes < POOL_BYTES);
    viewport.on_unmount();
    renderer.drain_pending_image_registrations();
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    assert_eq!(context.target_charges_for_test(), (0, 0));
}

fn r024_prepare(viewport: &mut Viewport3D, metrics: &CustomRenderTargetMetrics) {
    let model_calls = crate::three_d::mip_sampling::uv_model_invocations_for_test();
    viewport.prepare_custom_render(metrics);
    assert_eq!(
        crate::three_d::mip_sampling::uv_model_invocations_for_test(),
        model_calls,
        "production preparation invoked the offline GPU model"
    );
    assert_eq!(
        viewport.status_for(metrics.surface_id).unwrap().state(),
        Viewport3DLifecycleState::Committed,
        "actual material failure: {:?}; status {:?}",
        viewport.material_failure_for_test(metrics.surface_id),
        viewport.status_for(metrics.surface_id)
    );
}

#[test]
fn r024_actual_geometry_material_centroid_n1_n4_frame_color_and_receiver() {
    let renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R024: actual Device required");
    let adapter = renderer.headless_adapter_for_test();
    #[cfg(target_os = "macos")]
    assert_eq!(adapter.backend, wgpu::Backend::Metal);
    std::io::Write::write_fmt(
        &mut std::io::stderr(),
        format_args!("R024 captured Device {adapter:?}; wgpu25.0.2/Naga25.0.1\n"),
    )
    .unwrap();
    let gpu = renderer.gpu_resources();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    for mapped in [false, true] {
        for n in [1, 4] {
            let mut vertices = super::three_d_geometry::r024_vertices();
            let xy = [
                [0.0, 35.0 / 256.0],
                [-1.0, 28.0 / 256.0],
                [1.0, 28.0 / 256.0],
            ];
            let normals = [[0.0, 0.0, 1.0], [0.6, 0.0, 0.8], [-0.6, 0.0, 0.8]];
            let tangents = [[1.0, 0.0, 0.0], [0.8, 0.0, -0.6], [0.8, 0.0, 0.6]];
            for i in 0..3 {
                vertices[i].position = point(0.5 + xy[i][0], -0.5 + xy[i][1], 0.0);
                vertices[i].uv0 = Some(
                    crate::three_d::TextureCoordinate2::try_new(
                        [0.5, 0.0, 1.0][i],
                        [1.0, 0.0, 0.0][i],
                    )
                    .unwrap(),
                );
                vertices[i].normal =
                    PbrUnitDirection3D::try_new(if mapped { normals[i] } else { [0.0, 0.0, 1.0] })
                        .unwrap();
                vertices[i].tangent =
                    mapped.then(|| (PbrUnitDirection3D::try_new(tangents[i]).unwrap(), 1.0));
                vertices[i].color =
                    Some(crate::three_d::LinearVertexColorRgba8::from_linear_unorm8(
                        if i == 0 { 255 } else { 0 },
                        if i == 0 { 255 } else { 0 },
                        if i == 0 { 255 } else { 0 },
                        255,
                    ));
            }
            let mut material = PbrMaterialSource3D::defaults(1, 1);
            material.emissive_rgb = [1.0; 3];
            material.normal_scale = 0.0;
            if mapped {
                let texture = context
                    .register_texture(
                        crate::three_d::Texture3D::try_new(
                            1,
                            1,
                            crate::three_d::TextureFormat3D::Rgba8Unorm,
                            vec![128, 128, 255, 255],
                        )
                        .unwrap(),
                    )
                    .unwrap();
                let sampler = context
                    .register_sampler(crate::three_d::Sampler3D::default())
                    .unwrap();
                material.roles[1] = Some(PbrRoleBinding3D::V1 {
                    texture: texture.handle().clone(),
                    sampler: sampler.handle().clone(),
                });
            }
            let source = r024_source(&context, vertices, material, n, true, r024_identity(), 1);
            let mut viewport = r024_viewport(context.clone(), source, r024_view(32.0));
            let metrics = active_metrics(701 + u64::from(mapped) * 10 + u64::from(n), 32, 32, 1.0);
            r024_prepare(&mut viewport, &metrics);
            let pixel = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
            if n == 1 {
                assert_eq!(pixel, [0.0; 4], "center lies outside the legal triangle");
                continue;
            }
            assert!(
                pixel[3] > 0.0 && pixel[3] < 1.0,
                "actual backend must demonstrate non-center partial coverage, not assume abstract S: {pixel:?}"
            );
            let o = r024_observation(&viewport, metrics.surface_id, &gpu);
            assert!(o.iter().flatten().all(|v| v.is_finite()));
            assert!(o[0][3] >= 0.75);
            if mapped {
                assert!(o[1][3] >= 3.0 / 32.0);
                assert!(o[9][3] >= 0.75);
                assert!(o[3][..3].iter().map(|v| v * v).sum::<f32>() > 0.99);
            }
            assert!(o[4].iter().all(|v| (0.0..=1.0).contains(v)));
            assert_eq!(o[4][3], 1.0);
            assert!(
                (o[10][0] - 0.5).abs() < 0.001 && (o[10][1] + 4.0).abs() < 0.001,
                "UV0 must remain center-evaluated even while other attributes use covered centroid: {:?}",
                o[10]
            );
            assert!(o[8][..3].iter().all(|v| *v >= 0.0));
            let y = o[5][1] + 0.5;
            let wa = (y - 28.0 / 256.0) / (7.0 / 256.0);
            let wc = (1.0 - wa + (o[5][0] - 0.5)) * 0.5;
            let wb = 1.0 - wa - wc;
            // f32 transform/interpolation tolerance, not a source or shader epsilon.
            assert!(
                [wa, wb, wc].iter().all(|v| *v >= -2e-4 && *v <= 1.0 + 2e-4),
                "receiver left source primitive: {:?}",
                o[5]
            );
            for c in 0..3 {
                assert!((pixel[c] - 0.5 * pixel[3]).abs() <= 1.0 / 1024.0);
            }
            std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R024 actual N4 mapped={mapped} center-outside FP16={pixel:?}; localN={:?} g={:?} color={:?} receiver={:?}\n",o[0],o[1],o[4],o[5])).unwrap();
        }
    }
}

#[test]
fn r024_actual_roles_opaque_mask_emission_and_warm_last_good() {
    let renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R024: actual Device required");
    let gpu = renderer.gpu_resources();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    for n in [1, 4] {
        let mut material = PbrMaterialSource3D::defaults(1, 1);
        material.emissive_rgb = [1.0, 0.5, 0.25];
        material.metallic = 0.8;
        material.roughness = 0.4;
        for (role, pixel, format) in [
            (
                PbrRole3D::Base,
                [128, 128, 128, 0],
                crate::three_d::TextureFormat3D::Rgba8UnormSrgb,
            ),
            (
                PbrRole3D::MetallicRoughness,
                [7, 64, 192, 255],
                crate::three_d::TextureFormat3D::Rgba8Unorm,
            ),
            (
                PbrRole3D::Occlusion,
                [0, 250, 251, 255],
                crate::three_d::TextureFormat3D::Rgba8Unorm,
            ),
            (
                PbrRole3D::Emissive,
                [128, 128, 128, 1],
                crate::three_d::TextureFormat3D::Rgba8UnormSrgb,
            ),
        ] {
            let t = context
                .register_texture(
                    crate::three_d::Texture3D::try_new(1, 1, format, pixel.to_vec()).unwrap(),
                )
                .unwrap();
            let s = context
                .register_sampler(crate::three_d::Sampler3D::default())
                .unwrap();
            material.roles[role as usize] = Some(PbrRoleBinding3D::V1 {
                texture: t.handle().clone(),
                sampler: s.handle().clone(),
            });
        }
        let source = r024_source(
            &context,
            super::three_d_geometry::r024_vertices(),
            material.clone(),
            n,
            true,
            r024_identity(),
            1,
        );
        let mut viewport = r024_viewport(context.clone(), source.clone(), r024_view(2.0));
        let metrics = active_metrics(730 + n as u64, 33, 33, 1.0);
        r024_prepare(&mut viewport, &metrics);
        let o = r024_observation(&viewport, metrics.surface_id, &gpu);
        let srgb = ((128.0f32 / 255.0 + 0.055) / 1.055).powf(2.4);
        for c in 0..3 {
            assert!((o[6][c] - srgb).abs() < 0.002);
        }
        assert_eq!(o[6][3], 0.0);
        assert_eq!(o[7][2], 0.0);
        assert!((o[7][0] - 0.8 * 192.0 / 255.0).abs() < 1e-5);
        assert!((o[7][1] - 0.4 * 64.0 / 255.0).abs() < 1e-5);
        let pixel = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
        assert_eq!(pixel[3], 1.0);
        for c in 0..3 {
            let e = srgb * [1.0, 0.5, 0.25][c];
            assert!((pixel[c] - e / (1.0 + e)).abs() < 0.001);
        }
        let swaps = viewport.hdr_swaps_for_test(metrics.surface_id);
        let usage = context.resource_usage().unwrap();
        r024_prepare(&mut viewport, &metrics);
        assert_eq!(viewport.hdr_swaps_for_test(metrics.surface_id), swaps);
        assert_eq!(context.resource_usage().unwrap(), usage);
        // A failed source certificate never replaces the original committed tuple.
        let bad = Arc::new(MaterialSceneSource3D {
            snapshot: source.snapshot.clone(),
            model: source.model.clone(),
            hdr: crate::three_d::hdr::HdrSource3D {
                identity: 700,
                revision: 2,
                exposure_ev: 0.0,
                maximum_rgb: [0.0; 3],
            },
            samples: n,
            direct: None,
            observe: true,
            indirect: None,
        });
        assert!(
            viewport
                .set_material_source_for_test(bad, Viewport3DViewRevision::new(1), r024_view(2.0))
                .is_err()
        );
        assert!(Arc::ptr_eq(
            viewport
                .committed_material_source_for_test(metrics.surface_id)
                .unwrap(),
            &source
        ));
        material.alpha_mode = PbrAlphaMode3D::Mask;
        let mask = r024_source(
            &context,
            super::three_d_geometry::r024_vertices(),
            material,
            n,
            true,
            r024_identity(),
            2,
        );
        viewport
            .set_material_source_for_test(mask, Viewport3DViewRevision::new(1), r024_view(2.0))
            .unwrap();
        r024_prepare(&mut viewport, &metrics);
        assert_eq!(
            read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu),
            [0.0; 4]
        );
        viewport.prepare_custom_render(&inactive_metrics(730 + n as u64, 33, 33));
        assert!(
            viewport
                .target_texture_id_for_test(metrics.surface_id)
                .is_none()
        );
    }
}

#[test]
fn r024_production_entry_to_hdr_and_ordinary_target_bound_image() {
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R024: actual Device required");
    let gpu = renderer.gpu_resources();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    for n in [1, 4] {
        for partial in [false, true] {
            let mut vertices = super::three_d_geometry::r024_vertices();
            if partial {
                for (v, [x, y]) in vertices.iter_mut().zip([
                    [0.0, 35.0 / 256.0],
                    [-1.0, 28.0 / 256.0],
                    [1.0, 28.0 / 256.0],
                ]) {
                    v.position = point(0.5 + x, -0.5 + y, 0.0);
                }
            }
            let mut material = PbrMaterialSource3D::defaults(1, 1);
            material.emissive_rgb = [0.8, 0.4, 0.2];
            let source = r024_source(&context, vertices, material, n, false, r024_identity(), 1);
            let viewport = r024_viewport(
                context.clone(),
                source.clone(),
                r024_view(if partial { 32.0 } else { 2.0 }),
            );
            // The existing Panel contributes one physical pixel on each side.
            // Qualify a 32x32 child target, independently of the 34x34 surface.
            let rect = RectF::new(0.0, 0.0, 34.0, 34.0);
            let mut compositor = Compositor::new(rect);
            let surface = compositor.create_surface(0, rect, SceneKey::BASE);
            renderer
                .register_headless_render_target(surface, (34, 34), 1.0)
                .unwrap();
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
                None,
                0,
            );
            let child = tree.add_child(root, Box::new(viewport), None, 0);
            tree.replace_widget_only(
                root,
                Box::new(
                    Panel::new(child)
                        .with_padding(0.0)
                        .with_background(crate::core::paint::Color::WHITE),
                ),
            );
            let frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
                &mut tree,
                root,
                Constraints::tight(Size::new(34.0, 34.0)),
                &Theme::default(),
                &mut FontManagerTextEngine::new(),
                &IconRegistry::new(&[]),
                CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(34, 34), 1.0).unwrap(),
            );
            let viewport = tree_viewport(&tree, child);
            assert_eq!(
                viewport.status_for(surface).unwrap().state(),
                Viewport3DLifecycleState::Committed,
                "{:?}",
                viewport.material_failure_for_test(surface)
            );
            assert!(
                viewport.material_observation_for_test(surface).is_none(),
                "REAL production material fragment, no diagnostic substitute"
            );
            let final_pixel = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
            assert_eq!(
                (
                    viewport.hdr_front_for_test(surface).width(),
                    viewport.hdr_front_for_test(surface).height()
                ),
                (32, 32)
            );
            let coverage = if partial {
                if n == 4 { 0.25 } else { 0.0 }
            } else {
                1.0
            };
            assert_eq!(final_pixel[3], coverage);
            for c in 0..3 {
                let e = [0.8, 0.4, 0.2][c];
                assert!((final_pixel[c] - coverage * e / (1.0 + e)).abs() < 0.001);
            }
            let admission = viewport.custom_render_admission().unwrap();
            let mut bindings = CustomRenderPresentationBindings::default();
            bindings
                .publish_for_target(
                    surface,
                    admission.presentation_id(),
                    admission.presentation_binding(
                        viewport.target_texture_id_for_test(surface).unwrap(),
                    ),
                )
                .unwrap();
            let mut scene = SceneGraph::new();
            scene.root = frame.scene_root;
            let scenes = std::collections::HashMap::from([(surface, scene)]);
            let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
                &scenes,
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut bindings.begin_materialization_for_test(0),
                |_| 1.0,
                0,
            ).expect("scene must satisfy DrawPlan Build admission");
            renderer.drain_pending_image_registrations();
            let compiled = renderer
                .compile_multi(&plan)
                .unwrap()
                .expect_ready("native Compile must be ready");
            let composed = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
            for c in 0..3 {
                let encoded = f32::from(composed[c]) / 255.0;
                let linear = if encoded <= 0.04045 {
                    encoded / 12.92
                } else {
                    ((encoded + 0.055) / 1.055).powf(2.4)
                };
                assert!(
                    (linear - (final_pixel[c] + 1.0 - coverage)).abs() < 0.02,
                    "unchanged premultiplied-linear Image composition: {composed:?}"
                );
            }
            assert_eq!(composed[3], 255);
            std::io::Write::write_fmt(&mut std::io::stderr(),format_args!("R024 production entry N{n} partial={partial} -> R027 FP16={final_pixel:?} -> ordinary Image={composed:?}\n")).unwrap();
        }
    }
}

#[test]
fn r024_actual_authored_sampler_uv_orientation_and_linear_numeric_roles() {
    use crate::three_d::{
        Sampler3D, SamplerAddressMode as A, SamplerFilterMode as F, Texture3D, TextureCoordinate2,
        TextureFormat3D,
    };
    let renderer =
        pollster::block_on(WgpuRenderer::new_headless()).expect("UNVERIFIED R024 Device");
    let gpu = renderer.gpu_resources();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    let pixels = vec![
        255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
    ];
    let texture = context
        .register_texture(
            Texture3D::try_new(2, 2, TextureFormat3D::Rgba8UnormSrgb, pixels).unwrap(),
        )
        .unwrap();
    let cases = [
        (
            A::ClampToEdge,
            A::ClampToEdge,
            F::Nearest,
            F::Nearest,
            [0.25, 0.25],
            [1.0, 0.0, 0.0],
            false,
        ),
        (
            A::ClampToEdge,
            A::ClampToEdge,
            F::Nearest,
            F::Nearest,
            [0.25, 0.75],
            [0.0, 0.0, 1.0],
            false,
        ),
        (
            A::ClampToEdge,
            A::ClampToEdge,
            F::Nearest,
            F::Nearest,
            [1.25, 0.25],
            [0.0, 1.0, 0.0],
            false,
        ),
        (
            A::Repeat,
            A::Repeat,
            F::Nearest,
            F::Nearest,
            [1.25, 1.25],
            [1.0, 0.0, 0.0],
            false,
        ),
        (
            A::MirrorRepeat,
            A::MirrorRepeat,
            F::Nearest,
            F::Nearest,
            [1.25, 1.25],
            [1.0, 1.0, 1.0],
            false,
        ),
        (
            A::ClampToEdge,
            A::ClampToEdge,
            F::Linear,
            F::Nearest,
            [0.5, 0.5],
            [0.5; 3],
            false,
        ),
        (
            A::Repeat,
            A::Repeat,
            F::Nearest,
            F::Linear,
            [0.5, 0.5],
            [0.5; 3],
            true,
        ),
    ];
    for (u, v, mag, min, uv, expected, large_gradient) in cases {
        let s = context
            .register_sampler(Sampler3D::new(u, v, mag, min))
            .unwrap();
        let mut m = PbrMaterialSource3D::defaults(1, 1);
        m.roles[0] = Some(PbrRoleBinding3D::V1 {
            texture: texture.handle().clone(),
            sampler: s.handle().clone(),
        });
        let mut vertices = super::three_d_geometry::r024_vertices();
        for vertex in &mut vertices {
            vertex.uv0 = Some(
                TextureCoordinate2::try_new(
                    uv[0]
                        + if large_gradient {
                            vertex.position.x() * 264.0
                        } else {
                            0.0
                        },
                    uv[1]
                        + if large_gradient {
                            vertex.position.y() * 264.0
                        } else {
                            0.0
                        },
                )
                .unwrap(),
            );
        }
        let source = r024_source(&context, vertices, m, 4, true, r024_identity(), 1);
        let mut viewport = r024_viewport(context.clone(), source, r024_view(2.0));
        let metrics = active_metrics(790, 33, 33, 1.0);
        r024_prepare(&mut viewport, &metrics);
        let o = r024_observation(&viewport, metrics.surface_id, &gpu);
        for c in 0..3 {
            assert!(
                (o[6][c] - expected[c]).abs() < 0.002,
                "source sampler {u:?}/{v:?} MAG{mag:?} MIN{min:?}, top-left UV {uv:?}: {:?}",
                o[6]
            );
        }
    }
}

#[test]
fn r024_actual_local_first_dual_transform_and_full_backface_normal_flip() {
    use crate::three_d::{Sampler3D, Texture3D, TextureCoordinate2, TextureFormat3D};
    let mut renderer =
        pollster::block_on(WgpuRenderer::new_headless()).expect("UNVERIFIED R024 Device");
    let gpu = renderer.gpu_resources();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    for (pixel, scale, back) in [
        ([255, 128, 255, 255], 1.0, false),
        ([128, 255, 255, 255], 1.0, false),
        ([128, 128, 128, 255], 1024.0, false),
        ([128, 128, 128, 255], -1024.0, false),
        ([255, 128, 255, 255], 1.0, true),
    ] {
        let t = context
            .register_texture(
                Texture3D::try_new(1, 1, TextureFormat3D::Rgba8Unorm, pixel.to_vec()).unwrap(),
            )
            .unwrap();
        let s = context.register_sampler(Sampler3D::default()).unwrap();
        let mut m = PbrMaterialSource3D::defaults(1, 1);
        m.normal_scale = scale;
        m.double_sided = back;
        m.roles[1] = Some(PbrRoleBinding3D::V1 {
            texture: t.handle().clone(),
            sampler: s.handle().clone(),
        });
        let mut vertices = super::three_d_geometry::r024_vertices();
        if back {
            vertices.swap(1, 2);
            for v in &mut vertices {
                v.normal = PbrUnitDirection3D::try_new([0.0, 0.0, -1.0]).unwrap();
            }
        }
        let source = r024_source(&context, vertices, m, 4, true, r024_identity(), 1);
        let mut viewport = r024_viewport(context.clone(), source, r024_view(2.0));
        let metrics = active_metrics(800, 33, 33, 1.0);
        r024_prepare(&mut viewport, &metrics);
        let o = r024_observation(&viewport, metrics.surface_id, &gpu);
        let n = &o[2];
        assert!(n.iter().all(|v| v.is_finite()));
        assert!((n[..3].iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 2e-5);
        assert!(n[2] > 0.0);
        if pixel[0] == 255 {
            assert!(if back { n[0] < -0.7 } else { n[0] > 0.7 });
        } else if pixel[1] == 255 {
            assert!(n[1] > 0.7);
        } else {
            assert!(n[0] * scale > 0.0 && n[1] * scale > 0.0);
        }
    }
    let mut vertices = super::three_d_geometry::r024_vertices();
    let b = 2.0 * 2.0f64.sqrt() / 5.0;
    for i in 0..3 {
        let sign = if i == 1 { -1.0 } else { 1.0 };
        vertices[i].position = point([-1.0, 0.0, 1.0][i], [1.0, -1.0, 1.0][i], 0.0);
        vertices[i].normal = PbrUnitDirection3D::try_new([0.2, sign * b, 0.8]).unwrap();
        vertices[i].tangent = Some((
            PbrUnitDirection3D::try_new([0.8, -sign * b, 0.2]).unwrap(),
            1.0,
        ));
        vertices[i].uv0 =
            Some(TextureCoordinate2::try_new([0.0, 0.5, 1.0][i], [0.0, 1.0, 0.0][i]).unwrap());
    }
    let t = context
        .register_texture(
            Texture3D::try_new(1, 1, TextureFormat3D::Rgba8Unorm, vec![128, 128, 255, 255])
                .unwrap(),
        )
        .unwrap();
    let s = context.register_sampler(Sampler3D::default()).unwrap();
    let mut m = PbrMaterialSource3D::defaults(1, 1);
    m.normal_scale = 0.0;
    m.roles[1] = Some(PbrRoleBinding3D::V1 {
        texture: t.handle().clone(),
        sampler: s.handle().clone(),
    });
    let placement = ModelPlacement3::try_new(
        WorldPoint3::origin(),
        Orientation3::identity(),
        PositiveScale3::try_new(1.0, 1.0, 4.0).unwrap(),
    )
    .unwrap();
    let source = r024_source(&context, vertices, m.clone(), 4, true, placement, 1);
    let mut viewport = r024_viewport(context.clone(), source, r024_view(2.0));
    let metrics = active_metrics(801, 33, 33, 1.0);
    r024_prepare(&mut viewport, &metrics);
    let o = r024_observation(&viewport, metrics.surface_id, &gpu);
    let expected = [12.0 / 17.0, 0.0, -3.0 / 17.0];
    for c in 0..3 {
        assert!((o[1][c] - expected[c]).abs() < 2e-5);
    }
    assert!((0..3).map(|c| o[2][c] * o[3][c]).sum::<f32>().abs() < 2e-5);
    assert!(o[1][3] > 0.7);
    // The admitted source cone boundary and maximum positive scale ratio execute
    // on the same controlled shader, not just the CPU admission path.
    let radial = 7.0f64.sqrt() / 4.0;
    let mut boundary = super::three_d_geometry::r024_vertices();
    for v in &mut boundary {
        v.normal = PbrUnitDirection3D::try_new([radial, 0.0, 0.75]).unwrap();
        v.tangent = Some((
            PbrUnitDirection3D::try_new([0.75, 0.0, -radial]).unwrap(),
            1.0,
        ));
    }
    let placement = ModelPlacement3::try_new(
        WorldPoint3::origin(),
        Orientation3::identity(),
        PositiveScale3::try_new(1.0, 1.0, 64.0).unwrap(),
    )
    .unwrap();
    let boundary = r024_source(&context, boundary, m, 4, true, placement, 2);
    viewport
        .set_material_source_for_test(boundary, Viewport3DViewRevision::new(1), r024_view(2.0))
        .unwrap();
    r024_prepare(&mut viewport, &metrics);
    let o = r024_observation(&viewport, metrics.surface_id, &gpu);
    assert!(o.iter().flatten().all(|v| v.is_finite()));
    assert_eq!(o[0][2], 0.75);
    assert_eq!(o[9][0], 0.75);
    assert!(o[1][3] >= 3.0 / 32.0);
    assert!((0..3).map(|c| o[2][c] * o[3][c]).sum::<f32>().abs() < 2e-5);
    std::io::Write::write_fmt(
        &mut std::io::stderr(),
        format_args!(
            "R024 actual N4 source cones=.75, scale ratio64: N={:?}, T={:?}, g={:?}\n",
            o[2], o[3], o[1]
        ),
    )
    .unwrap();

    // HAL-R024-S2-LOCAL-FIRST-GS-REAL-PRODUCTION-DISCRIMINATOR-01:
    // preserve all observer cases above. This separate, predeclared production
    // pair uses the exact A/B/A counterexample and observes only FP16/Image.
    drop(viewport);
    renderer.drain_pending_image_registrations();
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    assert_eq!(context.target_charges_for_test(), (0, 0));
    let adapter = renderer.headless_adapter_for_test().clone();
    assert_eq!(adapter.backend, wgpu::Backend::Metal);
    assert_eq!(adapter.name, "Apple M4 Max");
    let mut production_vertices = super::three_d_geometry::r024_vertices();
    for (i, v) in production_vertices.iter_mut().enumerate() {
        let sign = if i == 1 { -1.0 } else { 1.0 };
        v.position = point([-1.0, 0.0, 1.0][i], [1.0, -1.0, 1.0][i], 0.0);
        v.normal = PbrUnitDirection3D::try_new([0.2, sign * b, 0.8]).unwrap();
        v.tangent = Some((
            PbrUnitDirection3D::try_new([0.8, -sign * b, 0.2]).unwrap(),
            1.0,
        ));
        v.uv0 = Some(TextureCoordinate2::try_new([0.0, 0.5, 1.0][i], [0.0, 1.0, 0.0][i]).unwrap());
        v.color = Some(crate::three_d::LinearVertexColorRgba8::OPAQUE_WHITE);
    }
    let geometry = context
        .register_pbr_geometry(
            PbrGeometrySource3D::try_new(production_vertices, GeometryIndices::Unindexed).unwrap(),
            None,
        )
        .unwrap();
    let production_placement = ModelPlacement3::try_new(
        WorldPoint3::origin(),
        Orientation3::identity(),
        PositiveScale3::try_new(1.0, 1.0, 4.0).unwrap(),
    )
    .unwrap();
    use crate::three_d::direct_shadow::{DirectSource3D, Directional3D};
    for (sample_index, n) in [1, 4].into_iter().enumerate() {
        let mut images = [[0u8; 4]; 2];
        for (case, normal_pixel) in [[128, 255, 255, 255], [128, 0, 255, 255]]
            .into_iter()
            .enumerate()
        {
            let label = if case == 0 { "POS" } else { "NEG" };
            let qx = 2.0 * 128.0 / 255.0 - 1.0f64;
            let qy = if case == 0 { 1.0 } else { -1.0 };
            let predicted_n_dot_l =
                (0.8 * qy + 0.6 * (1.0 - qx) / 2.0f64.sqrt()) / (qx * qx + 2.0).sqrt();
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "R024 LOCAL GS PREDECLARED N{n} {label}: exact UNIT A/B/A source/H+; ideal center weights[.25,.5,.25], localg[12/17,0,-3/17], rejected world-first g=0 (ideal); modelscale[1,1,4]; normalRGBA{normal_pixel:?} scale1; L[0,.8,.6] E1; observe=false; ideal_source_predicted_n_dot_l={predicted_n_dot_l}; target33x33 pixel(16,16); POS FP16red>=1/64/ImageRed>0, NEG FP16/ImageRGB0; opaque alpha1/255\n",
            )).unwrap();
            let texture = context
                .register_texture(
                    Texture3D::try_new(1, 1, TextureFormat3D::Rgba8Unorm, normal_pixel.to_vec())
                        .unwrap(),
                )
                .unwrap();
            let sampler = context.register_sampler(Sampler3D::default()).unwrap();
            let revision = 100 + sample_index as u64 * 2 + case as u64;
            let mut material = PbrMaterialSource3D::defaults(99001, revision);
            material.base_rgba = [0.5, 0.5, 0.5, 1.0];
            material.metallic = 0.0;
            material.roughness = 1.0;
            material.normal_scale = 1.0;
            material.emissive_rgb = [0.0; 3];
            material.alpha_mode = PbrAlphaMode3D::Opaque;
            material.double_sided = false;
            material.roles[1] = Some(PbrRoleBinding3D::V1 {
                texture: texture.handle().clone(),
                sampler: sampler.handle().clone(),
            });
            let material = context.register_pbr_material(material, None).unwrap();
            let snapshot = context
                .admit_material_snapshot(
                    StructuralRevision::new(revision),
                    vec![MaterialPacketSource3D::PbrMaterial {
                        geometry: geometry.clone(),
                        material,
                        raster: RasterMode::SingleSided,
                        stable_ordinal: 0,
                    }],
                )
                .unwrap();
            let model = context
                .admit_material_model(
                    snapshot.clone(),
                    ModelRevision::new(revision),
                    vec![production_placement],
                )
                .unwrap();
            let direct = Arc::new(DirectSource3D {
                identity: 99002,
                revision,
                meters_per_scene_unit: 1.0,
                directional: Some(Directional3D {
                    surface_to_source: [0.0, 0.8, 0.6],
                    irradiance: [1.0; 3],
                    shadow_far_m: 8.0,
                }),
                points: Arc::from([]),
                spots: Arc::from([]),
                snapshot: snapshot.clone(),
                model: model.clone(),
            });
            // r=1 gives a full ideal response bound<=2; E=1 and emission/E/G=0.
            let source = Arc::new(MaterialSceneSource3D {
                snapshot,
                model,
                hdr: crate::three_d::hdr::HdrSource3D {
                    identity: 99003,
                    revision,
                    exposure_ev: 0.0,
                    maximum_rgb: [4.0; 3],
                },
                samples: n,
                direct: Some(direct),
                observe: false,
                indirect: None,
            });
            let size = 33;
            let window_size = size + 2;
            let rect = RectF::new(0.0, 0.0, window_size as f32, window_size as f32);
            let mut compositor = Compositor::new(rect);
            let surface = compositor.create_surface(0, rect, SceneKey::BASE);
            renderer
                .register_headless_render_target(surface, (window_size, window_size), 1.0)
                .unwrap();
            let metrics = active_metrics_for_surface(surface, size, size, 1.0);
            let view = r025_view();
            let mut viewport = r024_viewport(context.clone(), source.clone(), view);
            r024_prepare(&mut viewport, &metrics);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
                None,
                0,
            );
            let child = tree.add_child(root, Box::new(viewport), None, 0);
            tree.replace_widget_only(
                root,
                Box::new(
                    Panel::new(child)
                        .with_padding(0.0)
                        .with_background(crate::core::paint::Color::WHITE),
                ),
            );
            let frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
                &mut tree,
                root,
                Constraints::tight(Size::new(window_size as f32, window_size as f32)),
                &Theme::default(),
                &mut FontManagerTextEngine::new(),
                &IconRegistry::new(&[]),
                CustomRenderTargetSnapshot::new(
                    surface,
                    PhysicalExtent::new(window_size, window_size),
                    1.0,
                )
                .unwrap(),
            );
            let viewport = tree_viewport(&tree, child);
            assert!(viewport.material_observation_for_test(surface).is_none());
            let status = viewport.status_for(surface).unwrap();
            assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
            let requested = status.requested_material().unwrap();
            let committed = status.committed_material().unwrap();
            assert!(Arc::ptr_eq(requested.source(), &source));
            assert!(Arc::ptr_eq(committed.source(), &source));
            assert_eq!(
                committed.structural_revision(),
                StructuralRevision::new(revision)
            );
            assert_eq!(committed.model_revision(), ModelRevision::new(revision));
            assert_eq!(committed.view(), view);
            assert_eq!(committed.view_revision(), Viewport3DViewRevision::new(1));
            assert_eq!(requested.request_serial(), committed.request_serial());
            let request = committed.request_serial().value();
            assert!(request > 0);
            let key = committed.target_key();
            assert_eq!(requested.target_key(), key);
            assert_eq!(key.surface_id(), surface);
            assert_eq!(
                key.physical_render_extent(),
                PhysicalExtent::new(size, size)
            );
            assert_eq!(key.color_format(), wgpu::TextureFormat::Rgba16Float);
            assert_eq!(key.sample_count().value(), n);
            let front = viewport.target_texture_id_for_test(surface).unwrap();
            let pixel = read_r027_fp16_at(viewport.hdr_front_for_test(surface), &gpu, 16, 16);
            let admission = viewport.custom_render_admission().unwrap();
            let mut bindings = CustomRenderPresentationBindings::default();
            bindings
                .publish_for_target(
                    surface,
                    admission.presentation_id(),
                    admission.presentation_binding(front),
                )
                .unwrap();
            let mut scene = SceneGraph::new();
            scene.root = frame.scene_root;
            let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
                &std::collections::HashMap::from([(surface, scene)]),
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut bindings.begin_materialization_for_test(0),
                |_| 1.0,
                0,
            ).expect("scene must satisfy DrawPlan Build admission");
            renderer.drain_pending_image_registrations();
            let compiled = renderer
                .compile_multi(&plan)
                .unwrap()
                .expect_ready("native Compile must be ready");
            let image = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "R024 LOCAL GS PRODUCTION device={} backend={:?} N{n} {label}: observe=false exact A/B/A source, model={production_placement:?}, material/structural/model/direct/HDRrev{revision} request{request} key={key:?} front#{front}; FP16(16,16)={pixel:?}; ordinary WHITE Image={image:?}\n",
                adapter.name, adapter.backend,
            )).unwrap();
            assert_eq!(pixel[3], 1.0, "covered opaque local-GS N{n} {label}");
            assert!(pixel[..3].iter().all(|v| v.is_finite()));
            assert_eq!(image[3], 255, "opaque ordinary Image local-GS N{n} {label}");
            if case == 0 {
                assert!(pixel[0] >= 1.0 / 64.0, "preselected local-GS POS N{n}");
                assert!(image[0] > 0, "local-GS POS ordinary Image N{n}");
            } else {
                assert_eq!(pixel[..3], [0.0; 3], "local-GS NEG N.L branch N{n}");
                assert_eq!(image, [0, 0, 0, 255], "local-GS NEG ordinary Image N{n}");
            }
            assert_eq!(viewport.target_texture_id_for_test(surface), Some(front));
            assert_eq!(
                viewport
                    .status_for(surface)
                    .unwrap()
                    .committed_material()
                    .unwrap()
                    .request_serial()
                    .value(),
                request
            );
            images[case] = image;
            drop(compiled);
            drop(tree);
            drop(source);
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), (0, 0));
            let usage = context.resource_usage().unwrap();
            assert_eq!((usage.pending_requests, usage.pending_publications), (0, 0));
        }
        assert!(
            images[0][0] > images[1][0],
            "preselected local-GS POS/NEG ordinary Image separation N{n}: {images:?}"
        );
    }

    // HAL-R024-S2-MAX64-REAL-PRODUCTION-FRAME-RESPONSE-01:
    // keep the scale4 production pair and ratio64 observer assertions above.
    // This independently predeclared pair changes only the proper model scale
    // and immutable source generations; FP16/Image remain the observations.
    let maximum_placement = ModelPlacement3::try_new(
        WorldPoint3::origin(),
        Orientation3::identity(),
        PositiveScale3::try_new(1.0, 1.0, 64.0).unwrap(),
    )
    .unwrap();
    for (sample_index, n) in [1, 4].into_iter().enumerate() {
        let mut images = [[0u8; 4]; 2];
        for (case, normal_pixel) in [[128, 255, 255, 255], [128, 0, 255, 255]]
            .into_iter()
            .enumerate()
        {
            let label = if case == 0 { "POS" } else { "NEG" };
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "R024 MAX64 PREDECLARED N{n} {label}: unchanged UNIT A/B/A source/H+/UV/white; ideal center weights[.25,.5,.25], localg[12/17,0,-3/17]; modelscale[1,1,64]; normalRGBA{normal_pixel:?} scale1; L[0,.8,.6] E1; observe=false; ideal source NdotV=.0413403825668, NdotL POS=.590487479625/NEG=-.540879020545, POS toned red~.0865573508 (source predictions, not GPU telemetry); target33x33 pixel(16,16); POS FP16red>=1/32/ImageRed>0, NEG FP16/ImageRGB0; opaque alpha1/255\n",
            )).unwrap();
            let texture = context
                .register_texture(
                    Texture3D::try_new(1, 1, TextureFormat3D::Rgba8Unorm, normal_pixel.to_vec())
                        .unwrap(),
                )
                .unwrap();
            let sampler = context.register_sampler(Sampler3D::default()).unwrap();
            let revision = 104 + sample_index as u64 * 2 + case as u64;
            let mut material = PbrMaterialSource3D::defaults(99001, revision);
            material.base_rgba = [0.5, 0.5, 0.5, 1.0];
            material.metallic = 0.0;
            material.roughness = 1.0;
            material.normal_scale = 1.0;
            material.emissive_rgb = [0.0; 3];
            material.alpha_mode = PbrAlphaMode3D::Opaque;
            material.double_sided = false;
            material.roles[1] = Some(PbrRoleBinding3D::V1 {
                texture: texture.handle().clone(),
                sampler: sampler.handle().clone(),
            });
            let material = context.register_pbr_material(material, None).unwrap();
            let snapshot = context
                .admit_material_snapshot(
                    StructuralRevision::new(revision),
                    vec![MaterialPacketSource3D::PbrMaterial {
                        geometry: geometry.clone(),
                        material,
                        raster: RasterMode::SingleSided,
                        stable_ordinal: 0,
                    }],
                )
                .unwrap();
            let model = context
                .admit_material_model(
                    snapshot.clone(),
                    ModelRevision::new(revision),
                    vec![maximum_placement],
                )
                .unwrap();
            let direct = Arc::new(DirectSource3D {
                identity: 99002,
                revision,
                meters_per_scene_unit: 1.0,
                directional: Some(Directional3D {
                    surface_to_source: [0.0, 0.8, 0.6],
                    irradiance: [1.0; 3],
                    shadow_far_m: 8.0,
                }),
                points: Arc::from([]),
                spots: Arc::from([]),
                snapshot: snapshot.clone(),
                model: model.clone(),
            });
            // The same r=1 full ideal response bound<=2, E=1 and no emission/E/G
            // retain the predeclared conservative complete HDR cap4.
            let source = Arc::new(MaterialSceneSource3D {
                snapshot,
                model,
                hdr: crate::three_d::hdr::HdrSource3D {
                    identity: 99003,
                    revision,
                    exposure_ev: 0.0,
                    maximum_rgb: [4.0; 3],
                },
                samples: n,
                direct: Some(direct),
                observe: false,
                indirect: None,
            });
            let size = 33;
            let window_size = size + 2;
            let rect = RectF::new(0.0, 0.0, window_size as f32, window_size as f32);
            let mut compositor = Compositor::new(rect);
            let surface = compositor.create_surface(0, rect, SceneKey::BASE);
            renderer
                .register_headless_render_target(surface, (window_size, window_size), 1.0)
                .unwrap();
            let metrics = active_metrics_for_surface(surface, size, size, 1.0);
            let view = r025_view();
            let mut viewport = r024_viewport(context.clone(), source.clone(), view);
            r024_prepare(&mut viewport, &metrics);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
                None,
                0,
            );
            let child = tree.add_child(root, Box::new(viewport), None, 0);
            tree.replace_widget_only(
                root,
                Box::new(
                    Panel::new(child)
                        .with_padding(0.0)
                        .with_background(crate::core::paint::Color::WHITE),
                ),
            );
            let frame = RetainedSceneTestHarness::new().frame_with_custom_render_target(
                &mut tree,
                root,
                Constraints::tight(Size::new(window_size as f32, window_size as f32)),
                &Theme::default(),
                &mut FontManagerTextEngine::new(),
                &IconRegistry::new(&[]),
                CustomRenderTargetSnapshot::new(
                    surface,
                    PhysicalExtent::new(window_size, window_size),
                    1.0,
                )
                .unwrap(),
            );
            let viewport = tree_viewport(&tree, child);
            assert!(viewport.material_observation_for_test(surface).is_none());
            let status = viewport.status_for(surface).unwrap();
            assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
            let requested = status.requested_material().unwrap();
            let committed = status.committed_material().unwrap();
            assert!(Arc::ptr_eq(requested.source(), &source));
            assert!(Arc::ptr_eq(committed.source(), &source));
            assert_eq!(
                committed.structural_revision(),
                StructuralRevision::new(revision)
            );
            assert_eq!(committed.model_revision(), ModelRevision::new(revision));
            assert_eq!(
                committed.source().direct.as_ref().unwrap().revision,
                revision
            );
            assert_eq!(committed.source().hdr.revision, revision);
            assert_eq!(committed.view(), view);
            assert_eq!(committed.view_revision(), Viewport3DViewRevision::new(1));
            assert_eq!(requested.request_serial(), committed.request_serial());
            let request = committed.request_serial().value();
            assert!(request > 0);
            let key = committed.target_key();
            assert_eq!(requested.target_key(), key);
            assert_eq!(key.surface_id(), surface);
            assert_eq!(
                key.physical_render_extent(),
                PhysicalExtent::new(size, size)
            );
            assert_eq!(key.color_format(), wgpu::TextureFormat::Rgba16Float);
            assert_eq!(key.sample_count().value(), n);
            let front = viewport.target_texture_id_for_test(surface).unwrap();
            let pixel = read_r027_fp16_at(viewport.hdr_front_for_test(surface), &gpu, 16, 16);
            let admission = viewport.custom_render_admission().unwrap();
            let mut bindings = CustomRenderPresentationBindings::default();
            bindings
                .publish_for_target(
                    surface,
                    admission.presentation_id(),
                    admission.presentation_binding(front),
                )
                .unwrap();
            let mut scene = SceneGraph::new();
            scene.root = frame.scene_root;
            let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
                &std::collections::HashMap::from([(surface, scene)]),
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut bindings.begin_materialization_for_test(0),
                |_| 1.0,
                0,
            ).expect("scene must satisfy DrawPlan Build admission");
            renderer.drain_pending_image_registrations();
            let compiled = renderer
                .compile_multi(&plan)
                .unwrap()
                .expect_ready("native Compile must be ready");
            let image = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
            std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
                "R024 MAX64 PRODUCTION device={} backend={:?} wgpu25.0.2/Naga25.0.1 N{n} {label}: observe=false unchanged A/B/A geometry; model={maximum_placement:?}, material/structural/model/direct/HDRrev{revision} request{request} key={key:?} front#{front}; FP16(16,16)={pixel:?}; registered ordinary WHITE Image={image:?}\n",
                adapter.name, adapter.backend,
            )).unwrap();
            assert_eq!(pixel[3], 1.0, "covered opaque MAX64 N{n} {label}");
            assert!(pixel.iter().all(|v| v.is_finite()));
            assert_eq!(image[3], 255, "opaque ordinary Image MAX64 N{n} {label}");
            if case == 0 {
                assert!(
                    pixel[0] >= 1.0 / 32.0,
                    "preselected MAX64 POS N{n}: FP16={pixel:?} Image={image:?}"
                );
                assert!(image[0] > 0, "MAX64 POS ordinary Image N{n}");
            } else {
                assert_eq!(pixel[..3], [0.0; 3], "MAX64 NEG N.L branch N{n}");
                assert_eq!(image, [0, 0, 0, 255], "MAX64 NEG ordinary Image N{n}");
            }
            let audit = custom_render_audit::snapshot();
            let usage = context.resource_usage().unwrap();
            let viewport = tree
                .node_mut(child)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<Viewport3D>()
                .unwrap();
            assert!(
                !viewport
                    .set_material_source_for_test(
                        source.clone(),
                        Viewport3DViewRevision::new(1),
                        view
                    )
                    .unwrap()
            );
            assert!(
                !viewport
                    .prepare_custom_render(&metrics)
                    .front_publication_changed
            );
            assert_eq!(custom_render_audit::snapshot(), audit);
            assert_eq!(context.resource_usage().unwrap(), usage);
            assert_eq!(viewport.target_texture_id_for_test(surface), Some(front));
            assert_eq!(
                viewport
                    .status_for(surface)
                    .unwrap()
                    .committed_material()
                    .unwrap()
                    .request_serial()
                    .value(),
                request
            );
            images[case] = image;
            drop(compiled);
            drop(tree);
            drop(source);
            renderer.drain_pending_image_registrations();
            gpu.device.poll(wgpu::PollType::Wait).unwrap();
            assert_eq!(context.target_charges_for_test(), (0, 0));
            let usage = context.resource_usage().unwrap();
            assert_eq!((usage.pending_requests, usage.pending_publications), (0, 0));
        }
        assert!(
            images[0][0] > images[1][0],
            "preselected MAX64 POS/NEG ordinary Image separation N{n}: {images:?}"
        );
    }
}

#[test]
fn r024_actual_mask_thresholds_clipping_and_warm_model_view_reuse() {
    let renderer =
        pollster::block_on(WgpuRenderer::new_headless()).expect("UNVERIFIED R024 Device");
    let gpu = renderer.gpu_resources();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    for n in [1, 4] {
        for (alpha, cutoff, coverage) in [(127, 0.5, 0.0), (128, 0.5, 1.0), (255, 2.0, 0.0)] {
            let mut vertices = super::three_d_geometry::r024_vertices();
            for v in &mut vertices {
                v.color = Some(crate::three_d::LinearVertexColorRgba8::from_linear_unorm8(
                    255, 255, 255, alpha,
                ));
            }
            let mut m = PbrMaterialSource3D::defaults(1, 1);
            m.emissive_rgb = [1.0; 3];
            m.alpha_mode = PbrAlphaMode3D::Mask;
            m.cutoff = cutoff;
            let source = r024_source(&context, vertices, m, n, false, r024_identity(), 1);
            let mut viewport = r024_viewport(context.clone(), source, r024_view(2.0));
            let metrics = active_metrics(811, 33, 33, 1.0);
            r024_prepare(&mut viewport, &metrics);
            let pixel = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
            assert_eq!(
                pixel,
                [0.5 * coverage, 0.5 * coverage, 0.5 * coverage, coverage]
            );
        }
    }
    // This actual primitive crosses the clip-volume side planes. Center-UV
    // helpers and centroid position/color/frame still use the same fixed shader.
    let mut vertices = super::three_d_geometry::r024_vertices();
    for v in &mut vertices {
        v.position = point(v.position.x() * 4.0, v.position.y() * 4.0, v.position.z());
    }
    let mut m = PbrMaterialSource3D::defaults(1, 1);
    m.emissive_rgb = [1.0; 3];
    let source = r024_source(&context, vertices, m, 4, true, r024_identity(), 1);
    let mut viewport = r024_viewport(context.clone(), source.clone(), r024_view(2.0));
    let metrics = active_metrics(812, 33, 33, 1.0);
    r024_prepare(&mut viewport, &metrics);
    let o = r024_observation(&viewport, metrics.surface_id, &gpu);
    assert!(o.iter().flatten().all(|v| v.is_finite()));
    assert!(o[0][3] >= 0.75 && o[4].iter().all(|v| (0.0..=1.0).contains(v)));
    assert!(o[5][0].abs() < 0.001 && o[5][1].abs() < 0.001);
    let usage = context.resource_usage().unwrap();
    let state = context.dynamic_state_accounting_for_test().unwrap();
    let model = context
        .admit_material_model(
            source.snapshot.clone(),
            ModelRevision::new(2),
            vec![
                ModelPlacement3::try_new(
                    WorldPoint3::try_new(0.1, 0.0, 0.0).unwrap(),
                    Orientation3::identity(),
                    PositiveScale3::try_new(1.0, 1.0, 1.0).unwrap(),
                )
                .unwrap(),
            ],
        )
        .unwrap();
    let next = Arc::new(MaterialSceneSource3D {
        snapshot: source.snapshot.clone(),
        model,
        hdr: crate::three_d::hdr::HdrSource3D {
            revision: 2,
            ..source.hdr.clone()
        },
        samples: 4,
        direct: None,
        observe: true,
        indirect: None,
    });
    viewport
        .set_material_source_for_test(next.clone(), Viewport3DViewRevision::new(1), r024_view(2.0))
        .unwrap();
    r024_prepare(&mut viewport, &metrics);
    assert_eq!(
        context.resource_usage().unwrap(),
        usage,
        "model-only uses the same resident geometry, roles, modules, pipelines"
    );
    let after = context.dynamic_state_accounting_for_test().unwrap();
    assert_eq!(after.dynamic_storage_bytes, state.dynamic_storage_bytes);
    assert_eq!(after.dynamic_storage_slots, state.dynamic_storage_slots);
    assert_eq!(after.retained_cpu_bytes, state.retained_cpu_bytes);
    let moved = ViewDescriptor3::new(
        RigidPose3::new(
            WorldPoint3::try_new(0.2, 0.0, 2.0).unwrap(),
            Orientation3::identity(),
        ),
        crate::three_d::OrthographicProjection::try_new(2.0, 0.0, 10.0)
            .unwrap()
            .into(),
    );
    viewport
        .set_material_source_for_test(next, Viewport3DViewRevision::new(2), moved)
        .unwrap();
    r024_prepare(&mut viewport, &metrics);
    assert_eq!(context.resource_usage().unwrap(), usage);
    let old_id = viewport
        .target_texture_id_for_test(metrics.surface_id)
        .unwrap();
    let resized = active_metrics(812, 40, 35, 1.0);
    r024_prepare(&mut viewport, &resized);
    assert_ne!(
        viewport
            .target_texture_id_for_test(metrics.surface_id)
            .unwrap(),
        old_id
    );
    assert_eq!(viewport.hdr_front_for_test(metrics.surface_id).width(), 40);
}

#[test]
fn r024_actual_private_shared_pipeline_refusal_preserves_complete_old_front() {
    let mut renderer =
        pollster::block_on(WgpuRenderer::new_headless()).expect("UNVERIFIED R024 Device");
    let gpu = renderer.gpu_resources();
    let mut policy = PolicyLimits3D::conservative();
    policy.max_shader_modules = 2;
    policy.max_pipeline_variants = 2;
    let context = Arc::new(Context3D::with_policy(gpu.clone(), policy).unwrap());
    let initial_device_owners = Arc::strong_count(&gpu.device);
    let mut m = PbrMaterialSource3D::defaults(1, 1);
    m.emissive_rgb = [1.0; 3];
    let source = r024_source(
        &context,
        super::three_d_geometry::r024_vertices(),
        m.clone(),
        1,
        false,
        r024_identity(),
        1,
    );
    let mut viewport = r024_viewport(context.clone(), source.clone(), r024_view(2.0));
    let metrics = active_metrics(820, 33, 33, 1.0);
    r024_prepare(&mut viewport, &metrics);
    let usage = context.resource_usage().unwrap();
    assert_eq!(usage.admitted_shader_modules, 2);
    assert_eq!(usage.resident_pipeline_variants, 2);
    let legacy=context.register_appearance(AppearanceSourceDescriptor::try_new(r#"
fn halcyon_appearance(position_render_relative:vec3<f32>,normal_world_interpolated:vec3<f32>,
 view_direction_world:vec3<f32>,uv:vec2<f32>,vertex_color_linear:vec4<f32>,front_facing:bool,
 color_factor_linear:vec4<f32>,appearance_texture:texture_2d<f32>,appearance_sampler:sampler)->vec3<f32> {return vec3(1.0);}
"#,GeometrySemantics::NONE).unwrap()).unwrap();
    assert!(
        matches!(
            context.admit_appearance_for_test(legacy.handle(), GeometrySemantics::NONE),
            Err(Context3DError::PolicyBudgetExceeded {
                budget: PolicyBudget3D::ShaderModules,
                requested: 4,
                maximum: 2
            })
        ),
        "legacy admission sees BOTH actual private PBR and retained R027 modules"
    );
    context.retire_appearance(legacy.handle()).unwrap();
    drop(legacy);
    assert_eq!(context.resource_usage().unwrap().admitted_shader_modules, 2);
    let id = viewport.target_texture_id_for_test(metrics.surface_id);
    let swaps = viewport.hdr_swaps_for_test(metrics.surface_id);
    m.double_sided = true;
    let candidate = r024_source(
        &context,
        super::three_d_geometry::r024_vertices(),
        m,
        1,
        false,
        r024_identity(),
        2,
    );
    let retire: Vec<_> = source
        .snapshot
        .source_packets()
        .iter()
        .chain(candidate.snapshot.source_packets())
        .map(|p| match p {
            MaterialPacketSource3D::PbrMaterial {
                geometry, material, ..
            } => (geometry.clone(), material.clone()),
            _ => unreachable!(),
        })
        .collect();
    viewport
        .set_material_source_for_test(candidate, Viewport3DViewRevision::new(1), r024_view(2.0))
        .unwrap();
    viewport.prepare_custom_render(&metrics);
    assert_eq!(
        viewport.status_for(metrics.surface_id).unwrap().state(),
        Viewport3DLifecycleState::FailedWithLastGood
    );
    assert!(matches!(
        viewport.material_failure_for_test(metrics.surface_id),
        Some(crate::three_d::pbr::PbrError3D::Context(
            Context3DError::PolicyBudgetExceeded {
                budget: PolicyBudget3D::PipelineVariants,
                requested: 3,
                maximum: 2
            }
        ))
    ));
    assert_eq!(viewport.target_texture_id_for_test(metrics.surface_id), id);
    assert_eq!(viewport.hdr_swaps_for_test(metrics.surface_id), swaps);
    assert!(Arc::ptr_eq(
        viewport
            .committed_material_source_for_test(metrics.surface_id)
            .unwrap(),
        &source
    ));
    assert_eq!(
        read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu),
        [0.5, 0.5, 0.5, 1.0]
    );
    let serial = viewport
        .status_for(metrics.surface_id)
        .unwrap()
        .requested_material()
        .unwrap()
        .request_serial();
    viewport.prepare_custom_render(&metrics);
    assert_eq!(
        viewport
            .status_for(metrics.surface_id)
            .unwrap()
            .requested_material()
            .unwrap()
            .request_serial(),
        serial,
        "candidate's own rollback must not create a retry loop"
    );
    assert_eq!(
        context.resource_usage().unwrap().resident_pipeline_variants,
        2
    );
    for (g, m) in retire {
        context.retire_pbr_material(&m).unwrap();
        context.retire_pbr_geometry(&g).unwrap();
    }
    assert_eq!(
        context.resource_usage().unwrap().admitted_shader_modules,
        2,
        "real old-front/source custody still holds the modules"
    );
    drop(viewport);
    drop(source);
    assert_eq!(
        Arc::strong_count(&gpu.device),
        initial_device_owners + 1,
        "only the context's resident raster owner was added; pending source/resource completion cannot hold a strong Device callback cycle"
    );
    renderer.drain_pending_image_registrations();
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    let retired = context.resource_usage().unwrap();
    assert_eq!(retired.admitted_shader_modules, 0);
    assert_eq!(retired.resident_pipeline_variants, 0);
    assert_eq!(retired.resident_geometry_bytes, 0);
}

fn setup(policy: PolicyLimits3D) -> Option<(WgpuRenderer, Arc<Context3D>, ViewDescriptor3)> {
    let renderer = pollster::block_on(WgpuRenderer::new_headless())?;
    let context = Arc::new(Context3D::with_policy(renderer.gpu_resources(), policy).ok()?);
    Some((renderer, context, view_at(0.0)))
}

// The fixture is an external, test-owned scene producer. It writes actual HDR
// samples and reverse-Z depth; it has no tone/final/Image path of its own.
struct R027SceneFixture {
    source: crate::three_d::hdr::HdrSource3D,
    pipeline: wgpu::RenderPipeline,
    _module: wgpu::ShaderModule,
    gpu: crate::renderer::wgpu_renderer::GpuResources,
    samples: u32,
}

impl R027SceneFixture {
    fn new(
        context: &Context3D,
        samples: u32,
        revision: u64,
        colors: [[f32; 3]; 4],
        covered: u32,
        ev: f32,
    ) -> Arc<Self> {
        Self::at_depth(context, samples, revision, colors, covered, ev, 0.5)
    }

    fn at_depth(
        context: &Context3D,
        samples: u32,
        revision: u64,
        colors: [[f32; 3]; 4],
        covered: u32,
        ev: f32,
        depth: f32,
    ) -> Arc<Self> {
        assert!(matches!(samples, 1 | 4) && covered <= samples);
        assert!(
            colors
                .iter()
                .flatten()
                .all(|c| c.is_finite() && (0.0..=60000.0).contains(c))
        );
        let source = crate::three_d::hdr::HdrSource3D {
            identity: 27,
            revision,
            exposure_ev: ev,
            maximum_rgb: std::array::from_fn(|channel| {
                colors.iter().map(|c| c[channel]).fold(0.0_f32, f32::max)
            }),
        };
        source.exposure().unwrap();
        let values = colors
            .iter()
            .map(|c| {
                format!(
                    "vec3<f32>(bitcast<f32>({}u),bitcast<f32>({}u),bitcast<f32>({}u))",
                    c[0].to_bits(),
                    c[1].to_bits(),
                    c[2].to_bits()
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let sample_arg = if samples == 4 {
            "@builtin(sample_index) sample: u32"
        } else {
            ""
        };
        let sample = if samples == 4 { "sample" } else { "0u" };
        let wgsl = format!(
            r#"
@vertex fn vs(@builtin(vertex_index) i:u32) -> @builtin(position) vec4<f32> {{
 let p=array<vec2<f32>,3>(vec2(-1.0,-1.0),vec2(3.0,-1.0),vec2(-1.0,3.0)); return vec4(p[i],{depth},1.0);
}}
@fragment fn fs({sample_arg}) -> @location(0) vec4<f32> {{
 let i={sample}; if i >= {covered}u {{ discard; }}
 let colors=array<vec3<f32>,4>({values}); return vec4(colors[i],1.0);
}}
"#
        );
        let gpu = context.gpu_resources_for_test();
        gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut ir = naga::front::wgsl::parse_str(&wgsl).unwrap();
        crate::three_d::hdr::scene_fragment_outputs(&mut ir, &["fs"]).unwrap();
        let module = gpu
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("strict R027 test scene producer"),
                source: wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(ir)),
            });
        let layout = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("strict scene producer layout"),
                bind_group_layouts: &[],
                push_constant_ranges: &[],
            });
        let pipeline = gpu
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("strict GPU HDR scene fixture, no resolve"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    targets: &crate::three_d::hdr::scene_color_targets(),
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Greater,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview: None,
                cache: None,
            });
        assert!(
            pollster::block_on(gpu.device.pop_error_scope()).is_none(),
            "actual scene fixture must validate on Device"
        );
        Arc::new(Self {
            source,
            pipeline,
            _module: module,
            gpu,
            samples,
        })
    }

    fn encode_layers(
        layers: &[&Self],
        encoder: &mut wgpu::CommandEncoder,
        scene: &crate::three_d::hdr::HdrScene3D,
        depth: &wgpu::TextureView,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("R027 same-pass source depth/coverage layers"),
            color_attachments: &scene.attachments(),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        for layer in layers {
            pass.set_pipeline(&layer.pipeline);
            pass.draw(0..3, 0..1);
        }
    }
}

impl crate::three_d::hdr::HdrProofSceneWriter3D for R027SceneFixture {
    fn source(&self) -> &crate::three_d::hdr::HdrSource3D {
        &self.source
    }
    fn samples(&self) -> u32 {
        self.samples
    }
    fn gpu_resources(&self) -> &crate::renderer::wgpu_renderer::GpuResources {
        &self.gpu
    }
    fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        scene: &crate::three_d::hdr::HdrScene3D,
        depth: &wgpu::TextureView,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("strict R027 GPU covered/clear scene samples"),
            color_attachments: &scene.attachments(),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.draw(0..3, 0..1);
    }
}

fn r027_viewport(
    context: Arc<Context3D>,
    samples: SampleCount3D,
    fixture: Arc<R027SceneFixture>,
) -> Viewport3D {
    let snapshot = context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            StructuralRevision::new(1),
            vec![],
        ))
        .unwrap();
    let model = context
        .admit_model_state(
            &snapshot,
            ModelStateDescriptor::new(ModelRevision::new(1), vec![]),
        )
        .unwrap();
    let mut viewport = Viewport3D::new(
        context,
        Viewport3DViewRevision::new(1),
        view_at(0.0),
        snapshot,
        model,
        samples,
    )
    .unwrap();
    viewport.set_hdr_fixture_for_test(fixture, samples).unwrap();
    viewport
}

fn read_r027_fp16(
    texture: &wgpu::Texture,
    gpu: &crate::renderer::wgpu_renderer::GpuResources,
) -> [f32; 4] {
    read_r027_fp16_at(texture, gpu, texture.width() / 2, texture.height() / 2)
}
fn read_r027_fp16_at(
    texture: &wgpu::Texture,
    gpu: &crate::renderer::wgpu_renderer::GpuResources,
    x: u32,
    y: u32,
) -> [f32; 4] {
    assert_eq!(texture.format(), wgpu::TextureFormat::Rgba16Float);
    assert_eq!(texture.sample_count(), 1);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("R027 numeric FP16 front readback"),
        size: 256,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d { x, y, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(1),
            },
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([encoder.finish()]);
    let (send, receive) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |r| send.send(r).unwrap());
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    receive.recv().unwrap().unwrap();
    let bytes = buffer.slice(..).get_mapped_range();
    let result = std::array::from_fn(|channel| {
        let bits = u16::from_le_bytes([bytes[channel * 2], bytes[channel * 2 + 1]]);
        let exponent = (bits >> 10) & 31;
        let fraction = bits & 1023;
        assert_eq!(bits >> 15, 0, "nonnegative scene display output");
        assert_ne!(exponent, 31, "finite FP16 front");
        if exponent == 0 {
            f32::from(fraction) * 2.0_f32.powi(-24)
        } else {
            (1.0 + f32::from(fraction) / 1024.0) * 2.0_f32.powi(i32::from(exponent) - 15)
        }
    });
    drop(bytes);
    buffer.unmap();
    result
}

fn r027_encoder_upload_fixture(
    gpu: &crate::renderer::wgpu_renderer::GpuResources,
) -> (wgpu::Buffer, wgpu::Buffer, [u8; 64]) {
    let bytes = std::array::from_fn(|i| 0x80 | i as u8);
    let staging = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("R027 directly mapped encoder-local upload64"),
        size: 64,
        usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: true,
    });
    {
        let mut mapped = staging.slice(..).get_mapped_range_mut();
        mapped.copy_from_slice(&bytes);
    }
    staging.unmap();
    // A fresh unmapped destination has wgpu's ordinary zero initialization.
    let destination = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("R027 encoder-local destination64"),
        size: 64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    (staging, destination, bytes)
}

fn read_r027_upload_bytes(
    gpu: &crate::renderer::wgpu_renderer::GpuResources,
    destination: &wgpu::Buffer,
) -> [u8; 64] {
    let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("R027 independent producer readback64"),
        size: 64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("R027 independent producer after upload outcome"),
        });
    encoder.copy_buffer_to_buffer(destination, 0, &readback, 0, 64);
    gpu.queue.submit([encoder.finish()]);
    let (send, receive) = std::sync::mpsc::channel();
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            send.send(result).unwrap();
        });
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    receive.recv().unwrap().unwrap();
    let bytes = readback
        .slice(..)
        .get_mapped_range()
        .as_ref()
        .try_into()
        .unwrap();
    readback.unmap();
    bytes
}

fn r027_encoder_local_upload_controls(gpu: &crate::renderer::wgpu_renderer::GpuResources, n: u32) {
    for submit in [false, true] {
        let (staging, destination, bytes) = r027_encoder_upload_fixture(gpu);
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("R027 frame-private mapped upload probe"),
            });
        encoder.copy_buffer_to_buffer(&staging, 0, &destination, 0, 64);
        let completion = if submit {
            gpu.queue.submit([encoder.finish()]);
            let (send, receive) = std::sync::mpsc::channel();
            gpu.queue.on_submitted_work_done(move || {
                drop(staging);
                send.send(()).unwrap();
            });
            Some(receive)
        } else {
            drop(encoder);
            drop(staging);
            None
        };
        let actual = read_r027_upload_bytes(gpu, &destination);
        assert_eq!(actual, if submit { bytes } else { [0; 64] });
        if let Some(completion) = completion {
            completion.recv().unwrap();
        }
        std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
            "R027 ENCODER UPLOAD N{n}: submit={submit} staging_bytes=64 destination_bytes=64 readback_bytes=64 candidate_submits={} independent_readback_submits=1 readbacks=1 bytes={actual:?}; no candidate Queue write; submitted staging retained through covering completion\n",
            u32::from(submit),
        )).unwrap();
    }
}

fn r027_reusable_mapped_upload_controls(
    gpu: &crate::renderer::wgpu_renderer::GpuResources,
    n: u32,
) {
    let (staging, first_destination, first_bytes) = r027_encoder_upload_fixture(gpu);
    let identity = staging.clone();
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("R027 retained staging first use"),
        });
    encoder.copy_buffer_to_buffer(&staging, 0, &first_destination, 0, 64);
    gpu.queue.submit([encoder.finish()]);
    let mut copy_submits = 1;
    let (send, receive) = std::sync::mpsc::channel();
    gpu.queue
        .on_submitted_work_done(move || send.send(()).unwrap());
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    receive.recv().unwrap();
    let mut completions = 1;
    assert_eq!(read_r027_upload_bytes(gpu, &first_destination), first_bytes);
    let mut readbacks = 1;
    drop(first_destination);

    let mut previous = first_bytes;
    let mut remaps = 0;
    let mut abandoned = 0;
    for bytes in [std::array::from_fn(|i| 32 + i as u8), first_bytes] {
        assert_eq!(
            staging, identity,
            "the actual wgpu Buffer remains identical"
        );
        let (send, receive) = std::sync::mpsc::channel();
        staging
            .slice(..)
            .map_async(wgpu::MapMode::Write, move |result| {
                send.send(result).unwrap();
            });
        // The previous writer's completion was observed separately above.
        gpu.device.poll(wgpu::PollType::Poll).unwrap();
        receive
            .try_recv()
            .expect("completed source remap must progress without another submit")
            .unwrap();
        remaps += 1;
        {
            let mut mapped = staging.slice(..).get_mapped_range_mut();
            assert_eq!(&mapped[..], &previous);
            mapped.copy_from_slice(&bytes);
        }
        staging.unmap();

        let destination = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("R027 rearmed staging untouched destination64"),
            size: 64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("R027 rearmed staging abandoned copy"),
            });
        encoder.copy_buffer_to_buffer(&staging, 0, &destination, 0, 64);
        drop(encoder);
        abandoned += 1;
        assert_eq!(read_r027_upload_bytes(gpu, &destination), [0; 64]);
        readbacks += 1;

        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("R027 rearmed staging intended copy"),
            });
        encoder.copy_buffer_to_buffer(&staging, 0, &destination, 0, 64);
        gpu.queue.submit([encoder.finish()]);
        copy_submits += 1;
        let (send, receive) = std::sync::mpsc::channel();
        gpu.queue
            .on_submitted_work_done(move || send.send(()).unwrap());
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        receive.recv().unwrap();
        completions += 1;
        let actual = read_r027_upload_bytes(gpu, &destination);
        readbacks += 1;
        assert_eq!(actual, bytes);
        assert_eq!(staging, identity);
        previous = bytes;
        std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
            "R027 STAGING REARM N{n}: rearm={remaps} same_buffer=true completed_writer_before_map=true remap_polls=1/Poll remap_submits=0 abandoned_readback=[0;64] submitted_bytes={actual:?}\n",
        )).unwrap();
    }
    assert_eq!(
        (copy_submits, completions, remaps, abandoned, readbacks),
        (3, 3, 2, 2, 5)
    );
    std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
        "R027 STAGING REARM N{n}: staging_buffers_created=1 staging_bytes=64 same_buffer_for_3_uses=true actual_copy_submits={copy_submits} completion_callbacks={completions} map_callbacks={remaps} abandoned_encoders={abandoned} independent_readback_submits={readbacks} total_submits={} no_staging_Queue_write no_sleep no_extra_remap_submit\n",
        copy_submits + readbacks,
    )).unwrap();
}

fn r027_submission_stage_controls(renderer: &mut WgpuRenderer, context: &Context3D, n: u32) {
    use crate::three_d::hdr::{HdrOutput3D, HdrProofSceneWriter3D, HdrSubmissionStage3D as Stage};
    let gpu = renderer.gpu_resources();
    r027_encoder_local_upload_controls(&gpu, n);
    r027_reusable_mapped_upload_controls(&gpu, n);
    let fixture = R027SceneFixture::new(context, n, 1, [[4.0, 2.0, 1.0]; 4], 1, 0.0);
    let mut output = HdrOutput3D::new(context, 32, 32, n, &fixture.source).unwrap();
    let (staging, destination, bytes) = r027_encoder_upload_fixture(&gpu);
    let id = output.texture_id();
    let before = custom_render_audit::snapshot();
    let event_start = custom_render_audit::events().len();
    assert_eq!(
        output.render_with_submission_stage(&fixture.source, |e, s, d| {
            e.copy_buffer_to_buffer(&staging, 0, &destination, 0, 64);
            fixture.encode(e, s, d);
        }),
        Ok(Stage::Published)
    );
    let published = custom_render_audit::snapshot();
    assert_eq!(published.custom_submissions, before.custom_submissions + 1);
    assert_eq!(
        published.custom_registrations,
        before.custom_registrations + 1
    );
    assert_eq!(
        published.custom_command_encoders,
        before.custom_command_encoders + 1
    );
    assert_eq!(output.swaps_for_test(), 1);
    assert_eq!(
        &custom_render_audit::events()[event_start..],
        &[
            CustomRenderAuditEvent::Submission,
            CustomRenderAuditEvent::Registration
        ]
    );
    assert_eq!(read_r027_upload_bytes(&gpu, &destination), bytes);
    drop(staging);
    let staged_pixel = read_r027_fp16(output.front_for_test(), &gpu);
    renderer.drain_pending_image_registrations();
    let staged_image = renderer.render_registered_image_pixel_for_test(
        id,
        [16.5 / 32.0; 2],
        [1.0; 4],
        wgpu::Color::WHITE,
    );
    let before = custom_render_audit::snapshot();
    output
        .render(&fixture.source, |e, s, d| fixture.encode(e, s, d))
        .unwrap();
    let wrapped = custom_render_audit::snapshot();
    assert_eq!(wrapped.custom_submissions, before.custom_submissions + 1);
    assert_eq!(
        wrapped.custom_registrations,
        before.custom_registrations + 1
    );
    assert_eq!(output.swaps_for_test(), 2);
    assert_eq!(output.texture_id(), id);
    assert_eq!(
        read_r027_fp16(output.front_for_test(), &gpu).map(f32::to_bits),
        staged_pixel.map(f32::to_bits)
    );
    renderer.drain_pending_image_registrations();
    assert_eq!(
        renderer.render_registered_image_pixel_for_test(
            id,
            [16.5 / 32.0; 2],
            [1.0; 4],
            wgpu::Color::WHITE,
        ),
        staged_image
    );
    let mut invalid = fixture.source.clone();
    invalid.exposure_ev = 17.0;
    let expected = invalid.exposure().unwrap_err();
    let before = custom_render_audit::snapshot();
    for _ in 0..2 {
        assert_eq!(
            output.render_with_submission_stage(&invalid, |_, _, _| panic!("invalid source wrote")),
            Err((expected.clone(), Stage::BeforeWrites))
        );
        assert_eq!(
            output.render(&invalid, |_, _, _| panic!("invalid source wrote")),
            Err(expected.clone())
        );
    }
    assert_eq!(custom_render_audit::snapshot(), before);
    assert_eq!(output.swaps_for_test(), 2);
    assert_eq!(
        output.render_with_submission_stage(&fixture.source, |e, s, d| fixture.encode(e, s, d)),
        Ok(Stage::Published)
    );
    assert_eq!(
        output.swaps_for_test(),
        3,
        "valid source recovers under the same live owner"
    );
    std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
        "R027 SUBMISSION STAGES N{n}: PUBLISHED frame submits=1 swaps=1 registrations=1; wrapper FP16={staged_pixel:?} Image={staged_image:?} exact; repeated BEFORE_WRITES source errors unchanged, valid recovery checked\n",
    )).unwrap();
    drop(output);
    renderer.drain_pending_image_registrations();

    for close_after_submit in [false, true] {
        let mut owner = Some(
            pollster::block_on(WgpuRenderer::new_headless()).expect("actual HDR stage Device"),
        );
        let gpu = owner.as_ref().unwrap().gpu_resources();
        let context = Context3D::new(gpu.clone()).unwrap();
        let fixture = R027SceneFixture::new(&context, n, 1, [[4.0, 2.0, 1.0]; 4], 1, 0.0);
        let mut output = HdrOutput3D::new(&context, 32, 32, n, &fixture.source).unwrap();
        let (staging, destination, bytes) = r027_encoder_upload_fixture(&gpu);
        let material = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("R027 stage-control material writes"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let block = PbrMaterialSource3D::defaults(1, 1).block();
        let called = std::cell::Cell::new(false);
        let before = custom_render_audit::snapshot();
        let owner = std::cell::RefCell::new(owner.take());
        let result = output.render_interposed_for_test(
            &fixture.source,
            |e, s, d| {
                called.set(true);
                gpu.queue
                    .write_buffer(&material, 0, bytemuck::bytes_of(&block));
                e.copy_buffer_to_buffer(&staging, 0, &destination, 0, 64);
                fixture.encode(e, s, d);
            },
            || {
                if !close_after_submit {
                    drop(owner.borrow_mut().take());
                }
            },
            || {
                if close_after_submit {
                    drop(owner.borrow_mut().take());
                }
            },
        );
        let stage = if close_after_submit {
            Stage::SubmittedSwappedUnpublished
        } else {
            Stage::WritesQueuedNoFrameSubmit
        };
        assert_eq!(
            result,
            Err((
                crate::three_d::hdr::HdrError3D::Target(
                    "renderer retired before output publication"
                ),
                stage
            ))
        );
        assert!(called.get(), "the actual writer queued its material bytes");
        let after = custom_render_audit::snapshot();
        let submits = u64::from(close_after_submit);
        assert_eq!(
            after.custom_submissions,
            before.custom_submissions + submits
        );
        assert_eq!(after.custom_registrations, before.custom_registrations);
        assert_eq!(
            after.custom_command_encoders,
            before.custom_command_encoders + 1
        );
        assert_eq!(output.swaps_for_test(), submits);
        assert!(!output.is_live(), "closed owner has no sampleable output");
        let staging = if close_after_submit {
            Some(staging)
        } else {
            drop(staging);
            None
        };
        let copied = read_r027_upload_bytes(&gpu, &destination);
        assert_eq!(copied, if close_after_submit { bytes } else { [0; 64] });
        drop(staging);
        let before = custom_render_audit::snapshot();
        let expected = crate::three_d::hdr::HdrError3D::Target("retired renderer/target");
        for _ in 0..2 {
            assert_eq!(
                output.render_with_submission_stage(&fixture.source, |_, _, _| panic!(
                    "closed owner wrote"
                )),
                Err((expected.clone(), Stage::BeforeWrites))
            );
            assert_eq!(
                output.render(&fixture.source, |_, _, _| panic!("closed owner wrote")),
                Err(expected.clone())
            );
        }
        assert_eq!(custom_render_audit::snapshot(), before);
        assert_eq!(output.swaps_for_test(), submits);
        std::io::Write::write_fmt(&mut std::io::stderr(), format_args!(
            "R027 SUBMISSION STAGES N{n}: controlled renderer close stage={stage:?} writer_called=true original Tone16+Material64 queued; actual frame submits={submits} swaps={submits} registrations=0; additional encoder-local64={copied:?} after independent readback submit=1/readback=1; repeated closed-owner errors BEFORE_WRITES; no recycle or recovery claim\n",
        )).unwrap();
    }
}

#[test]
fn r027_mrt4_feature_free_pair_stress_and_late_depth_n1_n4() {
    use crate::three_d::hdr::{HdrOutput3D, HdrProofSceneWriter3D};
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let gpu = renderer.gpu_resources();
    assert_eq!(gpu.device.features(), wgpu::Features::empty());
    let context = Context3D::new(gpu.clone()).unwrap();
    for n in [1, 4] {
        let mut pair: [Vec<[u32; 4]>; 2] = Default::default();
        for (p, (color, ev)) in [(2f32.powi(-26), 16.0), (2f32.powi(-24), 14.0)]
            .into_iter()
            .enumerate()
        {
            for k in 0..=n {
                let fixture = R027SceneFixture::new(&context, n, 1, [[color; 3]; 4], k, ev);
                let mut output = HdrOutput3D::new(&context, 8, 8, n, &fixture.source).unwrap();
                output
                    .render(&fixture.source, |e, s, d| fixture.encode(e, s, d))
                    .unwrap();
                let actual = read_r027_fp16(output.front_for_test(), &gpu);
                let alpha = k as f32 / n as f32;
                assert_eq!(actual[3], alpha);
                for c in &actual[..3] {
                    assert!(c.is_finite() && (0.0..=alpha).contains(c));
                    assert!((f64::from(*c) - f64::from(alpha) / 1025.0).abs() <= 2f64.powi(-20));
                }
                if k == 0 {
                    assert_eq!(actual, [0.0; 4]);
                }
                pair[p].push(actual.map(f32::to_bits));
                std::io::Write::write_fmt(
                    &mut std::io::stderr(),
                    format_args!(
                        "R027_MRT4_PAIR N{n} k{k} EV{ev} source={color:?} final={actual:?}\n"
                    ),
                )
                .unwrap();
            }
        }
        assert_eq!(pair[0], pair[1]);
        for (rgb, ev) in [
            ([60000.0; 3], 16.0),
            ([60000.0; 3], -16.0),
            ([60000.0, 2f32.powi(-26), 0.0], 16.0),
            ([0.0; 3], 16.0),
        ] {
            let fixture = R027SceneFixture::new(&context, n, 1, [rgb; 4], n, ev);
            let mut output = HdrOutput3D::new(&context, 8, 8, n, &fixture.source).unwrap();
            output
                .render(&fixture.source, |e, s, d| fixture.encode(e, s, d))
                .unwrap();
            let actual = read_r027_fp16(output.front_for_test(), &gpu);
            assert_eq!(actual[3], 1.0);
            for c in 0..3 {
                let e = 2f64.powf(f64::from(ev)) * f64::from(rgb[c]);
                assert!((f64::from(actual[c]) - e / (1.0 + e)).abs() <= 2f64.powi(-11));
                assert!(actual[c].is_finite() && (0.0..=1.0).contains(&actual[c]));
            }
        }
        let near_k = if n == 4 { 2 } else { 1 };
        let far = R027SceneFixture::at_depth(&context, n, 1, [[60000.0; 3]; 4], n, 16.0, 0.25);
        let near = R027SceneFixture::at_depth(
            &context,
            n,
            1,
            [[2f32.powi(-26); 3]; 4],
            near_k,
            16.0,
            0.75,
        );
        let late = R027SceneFixture::at_depth(&context, n, 1, [[0.0; 3]; 4], n, 16.0, 0.125);
        let mut output = HdrOutput3D::new(&context, 8, 8, n, &far.source).unwrap();
        output
            .render(&far.source, |e, s, d| {
                R027SceneFixture::encode_layers(&[&far, &near, &late], e, s, d)
            })
            .unwrap();
        let actual = read_r027_fp16(output.front_for_test(), &gpu);
        assert_eq!(actual[3], 1.0);
        let low = 1.0 / 1025.0;
        let high = 3932160000.0 / (1.0 + 3932160000.0);
        let ideal = (f64::from(near_k) * low + f64::from(n - near_k) * high) / f64::from(n);
        for c in &actual[..3] {
            assert!(c.is_finite() && (0.0..=1.0).contains(c));
            assert!((f64::from(*c) - ideal).abs() <= 2f64.powi(-11));
        }
        std::io::Write::write_fmt(
            &mut std::io::stderr(),
            format_args!("R027_MRT4_DEPTH N{n} near={near_k} ideal={ideal:?} final={actual:?}\n"),
        )
        .unwrap();
    }
    renderer.drain_pending_image_registrations();
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    assert_eq!(context.target_charges_for_test(), (0, 0));
}

#[test]
fn r027_mrt4_production_mapped_pbr_emission_and_four_spots_n1_n4() {
    use super::three_d_context::r028_fixture as producer;
    use crate::three_d::direct_shadow::{DirectSource3D, PointLight3D, SpotLight3D};
    use crate::three_d::mip_sampling::{MipMin3D, MipRole3D};
    use crate::three_d::{SamplerAddressMode::ClampToEdge, SamplerFilterMode::Linear};
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let gpu = renderer.gpu_resources();
    assert_eq!(gpu.device.features(), wgpu::Features::empty());
    for n in [1, 4] {
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        for lit in [false, true] {
            let mut pair = Vec::new();
            for (p, ev) in [16.0, 14.0].into_iter().enumerate() {
                let scalar = 2f32.powi(if p == 0 { -26 } else { -24 });
                let mut material = r028_presence_material(&context);
                material.identity = 27_420 + p as u64;
                material.normal_scale = 1.0;
                material.emissive_rgb = if lit { [0.0; 3] } else { [scalar; 3] };
                material.roles[0] = Some(
                    r028_role(
                        &context,
                        producer::produce(
                            MipRole3D::OpaqueBase,
                            2,
                            2,
                            [128, 64, 32, 255].repeat(4),
                            27_430 + p as u64,
                            1,
                            true,
                        ),
                        27_440 + p as u64,
                        MipMin3D::LinearMipLinear,
                        Linear,
                        ClampToEdge,
                        ClampToEdge,
                    )
                    .0,
                );
                assert!(material.roles.iter().all(Option::is_some));
                let mut source = r024_source(
                    &context,
                    r028_quad([1.0; 2], [0.0; 2]),
                    material,
                    n,
                    false,
                    r024_identity(),
                    1,
                );
                let s = Arc::get_mut(&mut source).unwrap();
                s.hdr.exposure_ev = ev;
                s.hdr.maximum_rgb = [64.0; 3];
                if lit {
                    // Four fixed WORLD positions, unchanged between the radiometric pair.
                    // Radius>=.5, four sources and the original r=1 evaluator give
                    // a conservative whole-domain bound below64, independent of pixels.
                    s.direct = Some(Arc::new(DirectSource3D {
                        identity: 27_450,
                        revision: 1,
                        meters_per_scene_unit: 1.0,
                        directional: None,
                        points: Arc::from([]),
                        spots: [[-0.4, -0.3], [0.4, -0.3], [-0.4, 0.3], [0.4, 0.3]]
                            .into_iter()
                            .map(|[x, y]| SpotLight3D {
                                point: PointLight3D {
                                    position: WorldPoint3::try_new(x, y, 2.0).unwrap(),
                                    intensity: [scalar; 3],
                                    radius_m: 0.5,
                                    range_m: 10.0,
                                },
                                emitter_to_scene: [0.0, 0.0, -1.0],
                                inner_radians: 0.2,
                                outer_radians: 0.7,
                            })
                            .collect::<Vec<_>>()
                            .into(),
                        snapshot: s.snapshot.clone(),
                        model: s.model.clone(),
                    }));
                }
                let mut viewport = r024_viewport(context.clone(), source, r024_view(2.0));
                let metrics = active_metrics(27_460, 32, 32, 1.0);
                viewport.prepare_custom_render(&metrics);
                assert!(
                    viewport.pbr_failure(metrics.surface_id).is_none(),
                    "{:?}",
                    viewport.pbr_failure(metrics.surface_id)
                );
                let actual = read_r027_fp16(viewport.hdr_front_for_test(metrics.surface_id), &gpu);
                assert_eq!(actual[3], 1.0);
                assert!(
                    actual[..3]
                        .iter()
                        .all(|c| c.is_finite() && *c > 0.0 && *c <= 1.0)
                );
                if !lit {
                    for c in &actual[..3] {
                        assert!((f64::from(*c) - 1.0 / 1025.0).abs() <= 2f64.powi(-20));
                    }
                }
                pair.push(actual.map(f32::to_bits));
                std::io::Write::write_fmt(&mut std::io::stderr(),format_args!(
                    "R027_MRT4_PRODUCTION N{n} normal=mapped roles=5 spots={} EV{ev} source_scalar={scalar:?} final={actual:?}\n",if lit {4} else {0}
                )).unwrap();
                if !lit && p == 0 {
                    let resized = active_metrics(27_460, 800, 600, 1.0);
                    viewport.prepare_custom_render(&resized);
                    assert!(viewport.pbr_failure(resized.surface_id).is_none());
                    assert_eq!(
                        read_r027_fp16(viewport.hdr_front_for_test(resized.surface_id), &gpu)
                            .map(f32::to_bits),
                        actual.map(f32::to_bits)
                    );
                    assert_eq!(
                        viewport.hdr_front_for_test(resized.surface_id).size(),
                        wgpu::Extent3d {
                            width: 800,
                            height: 600,
                            depth_or_array_layers: 1,
                        }
                    );
                }
                drop(viewport);
                renderer.drain_pending_image_registrations();
                gpu.device.poll(wgpu::PollType::Wait).unwrap();
            }
            assert_eq!(
                pair[0], pair[1],
                "same original material/view/lighting geometry; source energy x4 and EV-2"
            );
        }
        assert_eq!(context.target_charges_for_test(), (0, 0));
    }
}

#[test]
fn r027_mrt4_real_payload_and_oversized_direct_refusal_before_target_allocation() {
    use crate::three_d::hdr::{HdrOutput3D, HdrSource3D};
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let gpu = renderer.gpu_resources();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    let source = HdrSource3D {
        identity: 27_470,
        revision: 1,
        exposure_ev: 0.0,
        maximum_rgb: [1.0; 3],
    };
    for (width, height, n, bytes) in [
        (1920, 1080, 4, 199_065_600),
        (2048, 1024, 4, 201_326_592),
        (800, 600, 1, 17_280_000),
    ] {
        let output = HdrOutput3D::new(&context, width, height, n, &source).unwrap();
        assert_eq!(
            context.target_charges_for_test(),
            (u64::from(width) * u64::from(height), bytes)
        );
        drop(output);
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
    }
    let scene = r025_source(&context, 4, 2, 1.0);
    let mut viewport = r024_viewport(context.clone(), scene, r025_view());
    let metrics = active_metrics(27_471, 4097, 2048, 1.0);
    viewport.prepare_custom_render(&metrics);
    assert!(matches!(
        viewport.material_failure_for_test(metrics.surface_id),
        Some(crate::three_d::pbr::PbrError3D::Context(
            Context3DError::PolicyBudgetExceeded {
                budget: PolicyBudget3D::SingleTargetAttachmentBytes,
                requested: 860_028_928,
                maximum: 536_870_912,
            }
        ))
    ));
    assert!(
        viewport
            .target_texture_id_for_test(metrics.surface_id)
            .is_none()
    );
    assert_eq!(context.target_charges_for_test(), (0, 0));
}

#[test]
fn r027_mrt4_legacy_appearance_keeps_single_target_and_hdr_pipeline_variants_separate() {
    use crate::three_d::hdr::HdrSource3D;
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
    let gpu = renderer.gpu_resources();
    for samples in [SampleCount3D::ONE, SampleCount3D::FOUR] {
        let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
        let geometry = context.register_geometry(geometry(true)).unwrap();
        let appearance = context
            .register_appearance(
                AppearanceSourceDescriptor::try_new_with_mode(
                    constant_source([1.0; 3]),
                    GeometrySemantics::NONE,
                    AppearanceMode::Opaque,
                )
                .unwrap(),
            )
            .unwrap();
        let packet = DrawPacketDescriptor::new(
            geometry.handle().clone(),
            appearance.handle().clone(),
            RasterMode::SingleSided,
            0,
        );
        let snapshot = context
            .admit_render_snapshot(RenderSnapshotDescriptor::new(
                StructuralRevision::new(1),
                vec![packet.clone()],
            ))
            .unwrap();
        let mut baseline = make_viewport(
            context.clone(),
            Viewport3DViewRevision::new(1),
            r024_view(2.0),
            snapshot,
            samples,
        )
        .unwrap();
        let metrics = active_metrics(27_480, 32, 32, 1.0);
        baseline.prepare_custom_render(&metrics);
        let baseline_id = baseline
            .target_texture_id_for_test(metrics.surface_id)
            .unwrap();
        renderer.drain_pending_image_registrations();
        assert_eq!(
            renderer.render_registered_image_pixel_for_test(
                baseline_id,
                [0.5; 2],
                [1.0; 4],
                wgpu::Color::TRANSPARENT
            ),
            [255; 4]
        );
        assert_eq!(context.resource_usage().unwrap().admitted_shader_modules, 2);
        let snapshot = context
            .admit_material_snapshot(
                StructuralRevision::new(1),
                vec![MaterialPacketSource3D::LegacyAppearance(packet)],
            )
            .unwrap();
        let model = context
            .admit_material_model(
                snapshot.clone(),
                ModelRevision::new(1),
                vec![r024_identity()],
            )
            .unwrap();
        let scene = Arc::new(MaterialSceneSource3D {
            snapshot,
            model,
            hdr: HdrSource3D {
                identity: 27_481,
                revision: 1,
                exposure_ev: 0.0,
                maximum_rgb: [1.0; 3],
            },
            samples: samples.value(),
            direct: None,
            indirect: None,
            observe: false,
        });
        let mut hdr = r024_viewport(context.clone(), scene, r024_view(2.0));
        hdr.prepare_custom_render(&active_metrics(27_482, 32, 32, 1.0));
        assert!(
            hdr.material_failure_for_test(SurfaceId::test_id(27_482))
                .is_none()
        );
        assert_eq!(
            read_r027_fp16(hdr.hdr_front_for_test(SurfaceId::test_id(27_482)), &gpu),
            [0.5, 0.5, 0.5, 1.0]
        );
        assert_eq!(context.resource_usage().unwrap().admitted_shader_modules, 4);
        assert_eq!(
            baseline.target_texture_id_for_test(metrics.surface_id),
            Some(baseline_id)
        );
        renderer.drain_pending_image_registrations();
        assert_eq!(
            renderer.render_registered_image_pixel_for_test(
                baseline_id,
                [0.5; 2],
                [1.0; 4],
                wgpu::Color::TRANSPARENT
            ),
            [255; 4]
        );
        drop((baseline, hdr));
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
    }
}

#[test]
fn r027_actual_n1_n4_tone_fp16_and_target_bound_image_composition() {
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("UNVERIFIED R027: actual Device required");
    let adapter = renderer.headless_adapter_for_test();
    #[cfg(target_os = "macos")]
    assert_eq!(adapter.backend, wgpu::Backend::Metal);
    // Direct process stderr keeps successful Device/readback evidence in the
    // ordinary Grip test log; libtest captures println output on passing tests.
    std::io::Write::write_fmt(
        &mut std::io::stderr(),
        format_args!("R027 actual Device: {adapter:?}; pinned wgpu25/Naga25\n"),
    )
    .unwrap();
    let gpu = renderer.gpu_resources();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    let cases = [
        (1, 1, [[4.0, 2.0, 1.0]; 4], 0.0, [0.8, 2.0 / 3.0, 0.5, 1.0]),
        (
            4,
            1,
            [[4.0, 2.0, 1.0]; 4],
            0.0,
            [0.2, 1.0 / 6.0, 0.125, 0.25],
        ),
        (1, 1, [[0.0; 3]; 4], 0.0, [0.0, 0.0, 0.0, 1.0]),
        (1, 0, [[0.0; 3]; 4], 0.0, [0.0; 4]),
        (4, 0, [[0.0; 3]; 4], 0.0, [0.0; 4]),
        (
            4,
            2,
            [[0.0; 3], [4.0, 2.0, 1.0], [0.0; 3], [0.0; 3]],
            0.0,
            [0.2, 1.0 / 6.0, 0.125, 0.5],
        ),
        (4, 2, [[1.0; 3]; 4], 16.0, [0.5, 0.5, 0.5, 0.5]),
        (4, 3, [[1.0; 3]; 4], 16.0, [0.75, 0.75, 0.75, 0.75]),
        (1, 1, [[60000.0; 3]; 4], 16.0, [1.0; 4]),
    ];
    for (case, (n, k, colors, ev, expected)) in cases.into_iter().enumerate() {
        if case < 2 {
            r027_submission_stage_controls(&mut renderer, &context, n);
        }
        let samples = SampleCount3D::try_new(n).unwrap();
        let fixture = R027SceneFixture::new(&context, n, case as u64 + 1, colors, k, ev);
        let viewport = r027_viewport(context.clone(), samples, fixture);
        let rect = RectF::new(0.0, 0.0, 32.0, 32.0);
        let mut compositor = Compositor::new(rect);
        let surface = compositor.create_surface(0, rect, SceneKey::BASE);
        renderer
            .register_headless_render_target(surface, (32, 32), 1.0)
            .unwrap();
        let mut tree = WidgetTree::new();
        let panel = tree.create_root(
            Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
            None,
            0,
        );
        let child = tree.add_child(panel, Box::new(viewport), None, 0);
        tree.replace_widget_only(
            panel,
            Box::new(
                Panel::new(child)
                    .with_padding(0.0)
                    .with_background(crate::core::paint::Color::WHITE),
            ),
        );
        let mut harness = RetainedSceneTestHarness::new();
        let frame = harness.frame_with_custom_render_target(
            &mut tree,
            panel,
            Constraints::tight(Size::new(32.0, 32.0)),
            &Theme::default(),
            &mut FontManagerTextEngine::new(),
            &IconRegistry::new(&[]),
            CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(32, 32), 1.0).unwrap(),
        );
        let viewport = tree_viewport(&tree, child);
        assert_eq!(
            viewport.status_for(surface).unwrap().state(),
            Viewport3DLifecycleState::Committed
        );
        let actual = read_r027_fp16(viewport.hdr_front_for_test(surface), &gpu);
        std::io::Write::write_fmt(
            &mut std::io::stderr(),
            format_args!("R027 N{n} k{k} EV{ev}: FP16={actual:?}\n"),
        )
        .unwrap();
        assert_eq!(actual[3], expected[3]);
        for channel in 0..3 {
            // One FP16 unit at 1.0 bounds storage rounding plus f32 tone error.
            assert!(
                (actual[channel] - expected[channel]).abs() <= 1.0 / 1024.0,
                "N{n} k{k}: {actual:?} != {expected:?}"
            );
            assert!(
                actual[channel] <= actual[3],
                "sampled premultiplied-linear front"
            );
        }
        let admission = viewport.custom_render_admission().unwrap();
        let mut bindings = CustomRenderPresentationBindings::default();
        bindings
            .publish_for_target(
                surface,
                admission.presentation_id(),
                admission
                    .presentation_binding(viewport.target_texture_id_for_test(surface).unwrap()),
            )
            .unwrap();
        let mut scene = SceneGraph::new();
        scene.root = frame.scene_root;
        let scenes = std::collections::HashMap::from([(surface, scene)]);
        let plan = DrawPlanBuilder::new().build_multi_with_presentation_bindings(
            &scenes,
            compositor.snapshot_multi(),
            &mut MeshCache::new(),
            &mut bindings.begin_materialization_for_test(0),
            |_| 1.0,
            0,
        ).expect("scene must satisfy DrawPlan Build admission");
        renderer.drain_pending_image_registrations();
        let compiled = renderer
            .compile_multi(&plan)
            .unwrap()
            .expect_ready("native Compile must be ready");
        let pixel = render_compiled_surface_center_pixel(&renderer, &compiled, surface);
        for channel in 0..3 {
            let stored = f32::from(pixel[channel]) / 255.0;
            let linear = if stored <= 0.04045 {
                stored / 12.92
            } else {
                ((stored + 0.055) / 1.055).powf(2.4)
            };
            let expected_over_white = actual[channel] + 1.0 - actual[3];
            assert!(
                (linear - expected_over_white).abs() < 0.01,
                "actual Image sample/source-over/sRGB: {pixel:?}, expected {expected_over_white}"
            );
        }
        assert_eq!(pixel[3], 255);
        drop(compiled);
        drop(tree);
        renderer.drain_pending_image_registrations();
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        assert_eq!(context.target_charges_for_test(), (0, 0));
        assert_eq!(context.resource_usage().unwrap().admitted_shader_modules, 0);
    }
}

#[test]
fn r027_stable_target_failures_resize_inactive_and_retirement_keep_exact_front_provenance() {
    let mut renderer =
        pollster::block_on(WgpuRenderer::new_headless()).expect("UNVERIFIED R027: Device required");
    let gpu = renderer.gpu_resources();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    let fixture = R027SceneFixture::new(&context, 4, 1, [[4.0, 2.0, 1.0]; 4], 1, 0.0);
    let mut viewport = r027_viewport(context.clone(), SampleCount3D::FOUR, fixture);
    let metrics = active_metrics(27, 32, 32, 1.0);
    viewport.prepare_custom_render(&metrics);
    assert_eq!(
        viewport.status_for(metrics.surface_id).unwrap().state(),
        Viewport3DLifecycleState::Committed
    );
    let original = viewport
        .status_for(metrics.surface_id)
        .unwrap()
        .committed()
        .unwrap()
        .request_serial();
    let id = viewport
        .target_texture_id_for_test(metrics.surface_id)
        .unwrap();
    let before = custom_render_audit::snapshot();
    viewport.prepare_custom_render(&metrics);
    assert_eq!(
        custom_render_audit::snapshot(),
        before,
        "stable source has no encoder/submit/registration/allocation"
    );
    assert_eq!(viewport.hdr_swaps_for_test(metrics.surface_id), 1);
    let valid = R027SceneFixture::new(&context, 4, 2, [[4.0, 2.0, 1.0]; 4], 1, 0.0);
    let invalid = Arc::new(R027SceneFixture {
        source: crate::three_d::hdr::HdrSource3D {
            exposure_ev: 17.0,
            ..valid.source.clone()
        },
        pipeline: valid.pipeline.clone(),
        _module: valid._module.clone(),
        gpu: valid.gpu.clone(),
        samples: valid.samples,
    });
    assert!(
        viewport
            .set_hdr_fixture_for_test(invalid, SampleCount3D::FOUR)
            .is_err()
    );
    assert_eq!(
        viewport
            .status_for(metrics.surface_id)
            .unwrap()
            .committed()
            .unwrap()
            .request_serial(),
        original
    );
    assert_eq!(
        viewport.target_texture_id_for_test(metrics.surface_id),
        Some(id)
    );
    viewport.prepare_custom_render(&active_metrics(27, 40, 32, 1.0));
    let next = viewport
        .target_texture_id_for_test(metrics.surface_id)
        .unwrap();
    assert_ne!(next, id);
    renderer.drain_pending_image_registrations();
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    let one = R027SceneFixture::new(&context, 1, 2, [[1.0; 3]; 4], 1, -16.0);
    viewport
        .set_hdr_fixture_for_test(one, SampleCount3D::ONE)
        .unwrap();
    viewport.prepare_custom_render(&metrics);
    assert_ne!(
        viewport.target_texture_id_for_test(metrics.surface_id),
        Some(next)
    );
    viewport.prepare_custom_render(&inactive_metrics(27, 32, 32));
    assert_eq!(
        viewport.target_texture_id_for_test(metrics.surface_id),
        None
    );
    let before = custom_render_audit::snapshot();
    viewport.prepare_custom_render(&inactive_metrics(27, 32, 32));
    assert_eq!(custom_render_audit::snapshot(), before);
    assert_eq!(context.target_charges_for_test().0, 0);
    renderer.drain_pending_image_registrations();
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    assert_eq!(context.target_charges_for_test(), (0, 0));
}

#[test]
fn r027_actual_old_final_pair_blocks_successor_until_renderer_removal_and_queue_completion() {
    let mut renderer =
        pollster::block_on(WgpuRenderer::new_headless()).expect("UNVERIFIED R027: Device required");
    let gpu = renderer.gpu_resources();
    let mut policy = PolicyLimits3D::conservative();
    // Exactly one target, as before: update the fixture's physical charge, not
    // the production limits. A retained old final pair still blocks its successor.
    policy.max_total_attachment_bytes = 32 * 32 * (20 * 4 + 16);
    policy.max_single_target_attachment_bytes = policy.max_total_attachment_bytes;
    let context = Arc::new(Context3D::with_policy(gpu.clone(), policy).unwrap());
    let fixture = R027SceneFixture::new(&context, 4, 1, [[1.0; 3]; 4], 2, 16.0);
    let mut a = r027_viewport(context.clone(), SampleCount3D::FOUR, fixture.clone());
    let mut b = r027_viewport(context.clone(), SampleCount3D::FOUR, fixture);
    let first = active_metrics(271, 32, 32, 1.0);
    let second = active_metrics(272, 32, 32, 1.0);
    a.prepare_custom_render(&first);
    renderer.drain_pending_image_registrations();
    let actual = read_r027_fp16(a.hdr_front_for_test(first.surface_id), &gpu);
    assert_eq!(actual[3], 0.5);
    assert!(
        actual[..3]
            .iter()
            .all(|rgb| *rgb <= actual[3] && (rgb - 0.5).abs() <= 1.0 / 1024.0)
    );
    a.prepare_custom_render(&inactive_metrics(271, 32, 32));
    gpu.device.poll(wgpu::PollType::Wait).unwrap(); // Completion FIRST cannot release final custody.
    assert_eq!(context.target_charges_for_test(), (0, 16_384));
    b.prepare_custom_render(&second);
    assert!(matches!(
        b.status_for(second.surface_id)
            .unwrap()
            .failure()
            .unwrap()
            .error(),
        Viewport3DError::Context(Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::TotalAttachmentBytes,
            requested: 114_688,
            maximum: 98_304
        })
    ));
    assert!(b.target_texture_id_for_test(second.surface_id).is_none());
    renderer.drain_pending_image_registrations();
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    assert_eq!(context.target_charges_for_test(), (0, 0));
    // Actual capacity release retries the SAME immutable B request; a synthetic
    // source revision is neither needed nor permitted as a retirement signal.
    b.prepare_custom_render(&second);
    assert!(b.target_texture_id_for_test(second.surface_id).is_some());
    assert_eq!(context.target_charges_for_test(), (1024, 98_304));
    drop((a, b));
    renderer.drain_pending_image_registrations();
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    assert_eq!(context.target_charges_for_test(), (0, 0));
}

#[test]
fn r027_renderer_shutdown_withdraws_target_and_blocks_idle_or_first_use_gpu_work() {
    let renderer =
        pollster::block_on(WgpuRenderer::new_headless()).expect("UNVERIFIED R027: Device required");
    let gpu = renderer.gpu_resources();
    let context = Arc::new(Context3D::new(gpu.clone()).unwrap());
    let fixture = R027SceneFixture::new(&context, 1, 1, [[4.0, 2.0, 1.0]; 4], 1, 0.0);
    let mut viewport = r027_viewport(context.clone(), SampleCount3D::ONE, fixture.clone());
    assert!(
        viewport
            .set_hdr_fixture_for_test(fixture, SampleCount3D::FOUR)
            .is_err(),
        "sample-incompatible producer refused before writes"
    );
    let metrics = active_metrics(273, 32, 32, 1.0);
    viewport.prepare_custom_render(&metrics);
    assert!(
        viewport
            .target_texture_id_for_test(metrics.surface_id)
            .is_some()
    );
    drop(renderer);
    assert!(
        viewport
            .target_texture_id_for_test(metrics.surface_id)
            .is_none(),
        "closed registration owner cannot remain sampleable"
    );
    let before = custom_render_audit::snapshot();
    viewport.prepare_custom_render(&metrics);
    assert_eq!(
        viewport.status_for(metrics.surface_id).unwrap().state(),
        Viewport3DLifecycleState::Retired
    );
    let retired = custom_render_audit::snapshot();
    assert_eq!(retired.custom_submissions, before.custom_submissions);
    viewport.prepare_custom_render(&metrics);
    assert_eq!(custom_render_audit::snapshot(), retired);
    gpu.device.poll(wgpu::PollType::Wait).unwrap();
    assert_eq!(context.target_charges_for_test(), (0, 0));
    assert_eq!(context.resource_usage().unwrap().admitted_shader_modules, 0);
    let before = viewport_audit::snapshot();
    assert!(crate::three_d::hdr::ToneProgram3D::new(&context, 1).is_err());
    assert_eq!(
        viewport_audit::snapshot(),
        before,
        "no new controlled module after terminal closure"
    );
}

fn render_compiled_surface_center_pixel(
    renderer: &WgpuRenderer,
    compiled: &crate::renderer::compiled_draw_plan::MultiTargetDrawPlan,
    surface_id: SurfaceId,
) -> [u8; 4] {
    let gpu = renderer.gpu_resources();
    let descriptor = compiled
        .get_target(surface_id)
        .expect("compiled target must exist");
    let (width, height) = descriptor.physical_size;
    let output = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("retained composition output"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: gpu.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let output_view = output.create_view(&wgpu::TextureViewDescriptor::default());
    let render = renderer
        .encode_compiled_target_for_test(compiled, surface_id, &output_view)
        .expect("compiled surface data must exist");

    let unpadded_bytes_per_row = width * 4;
    let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
        * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("retained composition readback"),
        size: u64::from(padded_bytes_per_row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut copy = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("retained composition copy"),
        });
    copy.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &output,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    renderer.submit_compiled_target_for_test(render);
    gpu.queue.submit([copy.finish()]);

    let done = Arc::new(AtomicBool::new(false));
    let succeeded = Arc::new(AtomicBool::new(false));
    let done_for_callback = done.clone();
    let succeeded_for_callback = succeeded.clone();
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, move |result| {
        succeeded_for_callback.store(result.is_ok(), Ordering::Release);
        done_for_callback.store(true, Ordering::Release);
    });
    while !done.load(Ordering::Acquire) {
        let _ = gpu.device.poll(wgpu::PollType::Wait);
    }
    assert!(
        succeeded.load(Ordering::Acquire),
        "retained composition readback failed"
    );
    let data = slice.get_mapped_range();
    let offset = ((height / 2) * padded_bytes_per_row + (width / 2) * 4) as usize;
    let stored = [
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ];
    drop(data);
    readback.unmap();

    match gpu.format {
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
            [stored[2], stored[1], stored[0], stored[3]]
        }
        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => stored,
        format => panic!("unsupported retained composition target format {format:?}"),
    }
}

fn point(x: f32, y: f32, z: f32) -> LocalPoint3 {
    LocalPoint3::try_new(x, y, z).unwrap()
}

fn view_at(x: f64) -> ViewDescriptor3 {
    ViewDescriptor3::new(
        RigidPose3::new(
            WorldPoint3::try_new(x, 0.0, 0.0).unwrap(),
            Orientation3::identity(),
        ),
        PerspectiveProjection::try_finite(std::f32::consts::FRAC_PI_2, 0.1, 10.0)
            .unwrap()
            .into(),
    )
}

fn geometry(full: bool) -> GeometrySourceDescriptor {
    let positions = if full {
        vec![
            point(-1.2, -1.2, 0.0),
            point(1.2, -1.2, 0.0),
            point(1.2, 1.2, 0.0),
            point(-1.2, -1.2, 0.0),
            point(1.2, 1.2, 0.0),
            point(-1.2, 1.2, 0.0),
        ]
    } else {
        vec![
            point(-0.78, -0.74, 0.0),
            point(0.82, -0.66, 0.0),
            point(-0.07, 0.79, 0.0),
        ]
    };
    GeometrySourceDescriptor::try_new(positions, None, None, None, GeometryIndices::Unindexed)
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

fn snapshot(
    context: &Context3D,
    revision: u64,
    color: [f32; 3],
    raster_mode: RasterMode,
    full: bool,
) -> RenderSnapshot {
    let geometry = context.register_geometry(geometry(full)).unwrap();
    let appearance = context
        .register_appearance(
            AppearanceSourceDescriptor::try_new_with_mode(
                constant_source(color),
                GeometrySemantics::NONE,
                AppearanceMode::Opaque,
            )
            .unwrap(),
        )
        .unwrap();
    context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            StructuralRevision::new(revision),
            vec![DrawPacketDescriptor::new(
                geometry.handle().clone(),
                appearance.handle().clone(),
                raster_mode,
                0,
            )],
        ))
        .unwrap()
}

fn model(context: &Context3D, snapshot: &RenderSnapshot, revision: u64) -> ModelState {
    model_at(context, snapshot, revision, 0.0)
}

fn model_at(context: &Context3D, snapshot: &RenderSnapshot, revision: u64, x: f64) -> ModelState {
    context
        .admit_model_state(
            snapshot,
            ModelStateDescriptor::new(
                ModelRevision::new(revision),
                vec![
                    ModelPlacement3::try_new(
                        WorldPoint3::try_new(x, 0.0, -1.0).unwrap(),
                        Orientation3::identity(),
                        PositiveScale3::one(),
                    )
                    .unwrap(),
                ],
            ),
        )
        .unwrap()
}

fn make_viewport(
    context: Arc<Context3D>,
    view_revision: Viewport3DViewRevision,
    view: ViewDescriptor3,
    snapshot: RenderSnapshot,
    sample_count: SampleCount3D,
) -> Result<Viewport3D, Viewport3DError> {
    let model = model(&context, &snapshot, snapshot.structural_revision().value());
    Viewport3D::new(context, view_revision, view, snapshot, model, sample_count)
}

trait ViewportTestExt {
    fn set_scene_request(
        &mut self,
        view_revision: Viewport3DViewRevision,
        view: ViewDescriptor3,
        snapshot: RenderSnapshot,
        sample_count: SampleCount3D,
    ) -> Result<(), Viewport3DError>;
}

impl ViewportTestExt for Viewport3D {
    fn set_scene_request(
        &mut self,
        view_revision: Viewport3DViewRevision,
        view: ViewDescriptor3,
        snapshot: RenderSnapshot,
        sample_count: SampleCount3D,
    ) -> Result<(), Viewport3DError> {
        let model = if self.requested_model_for_test().matches_snapshot(&snapshot) {
            self.requested_model_for_test().clone()
        } else {
            model(
                self.context(),
                &snapshot,
                snapshot.structural_revision().value(),
            )
        };
        self.set_request(view_revision, view, snapshot, model, sample_count)
    }
}

fn active_metrics(
    surface: u64,
    width: u32,
    height: u32,
    scale_factor: f32,
) -> CustomRenderTargetMetrics {
    active_metrics_for_surface(SurfaceId::test_id(surface), width, height, scale_factor)
}

fn active_metrics_for_surface(
    surface_id: SurfaceId,
    width: u32,
    height: u32,
    scale_factor: f32,
) -> CustomRenderTargetMetrics {
    let logical_width = width as f32 / scale_factor;
    let logical_height = height as f32 / scale_factor;
    let logical = RectF::new(0.0, 0.0, logical_width, logical_height);
    CustomRenderTargetMetrics {
        surface_id,
        app_frame_attempt: None,
        final_logical_rect: logical,
        final_logical_viewport: logical,
        target_logical_extent: logical.size(),
        scale_factor,
        target_physical_extent: PhysicalExtent::new(width, height),
        activity: CustomRenderActivity::Active {
            physical_render_extent: PhysicalExtent::new(width, height),
            physical_composition_coverage: PhysicalRect::new(0, 0, width, height),
        },
    }
}

fn inactive_metrics(surface: u64, width: u32, height: u32) -> CustomRenderTargetMetrics {
    let mut metrics = active_metrics(surface, width, height, 1.0);
    metrics.activity = CustomRenderActivity::Inactive;
    metrics
}

fn tree_viewport<'a>(
    tree: &'a WidgetTree,
    root: crate::core::widget_tree::NodeId,
) -> &'a Viewport3D {
    tree.node(root)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<Viewport3D>()
        .unwrap()
}

fn image_node(nodes: &[SceneNode]) -> Option<&crate::core::scene::ImageNode> {
    for node in nodes {
        match node {
            SceneNode::Image(image) => return Some(image),
            SceneNode::RetainedFragment(fragment) => {
                if let Some(image) = image_node(&fragment.children) {
                    return Some(image);
                }
            }
            SceneNode::Clip(clip) => {
                if let Some(image) = image_node(&clip.children) {
                    return Some(image);
                }
            }
            SceneNode::Layer(layer) => {
                if let Some(image) = image_node(&layer.children) {
                    return Some(image);
                }
            }
            SceneNode::Scroll(scroll) => {
                if let Some(image) = image_node(&scroll.children) {
                    return Some(image);
                }
            }
            _ => {}
        }
    }
    None
}

fn target_bound_scene(presentation_id: crate::renderer::CustomRenderPresentationId) -> SceneGraph {
    let mut scene = SceneBuilder::new();
    scene.push_target_bound_image(
        RectF::new(0.0, 0.0, 96.0, 64.0),
        presentation_id,
        RectF::new(0.0, 0.0, 1.0, 1.0),
        crate::core::scene::Color::WHITE,
        0,
        None,
    );
    scene.build()
}

fn draw_plan_image_texture(
    plan: &DrawPlan<MultiSurfaceContract>,
    surface_id: SurfaceId,
) -> Option<u64> {
    plan.surface_scene(surface_id)?
        .primitives
        .iter()
        .find_map(|primitive| match &primitive.data {
            PrimitiveData::Image { texture_id, .. } => Some(*texture_id),
            _ => None,
        })
}

#[test]
fn retained_viewport_prepares_after_layout_paints_one_image_and_reuses_stable_front() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let viewport_widget = make_viewport(
        context,
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(viewport_widget), None, 0);
    assert_eq!(tree.custom_render_participant_count_for_test(), 1);

    let mut harness = RetainedSceneTestHarness::new();
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);
    let target =
        CustomRenderTargetSnapshot::new(SurfaceId::test_id(1), PhysicalExtent::new(96, 64), 1.0)
            .unwrap();
    let events_before = custom_render_audit::events().len();
    let first = harness.frame_with_custom_render_target(
        &mut tree,
        root,
        Constraints::tight(Size::new(96.0, 64.0)),
        &theme,
        &mut text,
        &icons,
        target,
    );
    assert!(first.scene_built);
    assert!(first.visual_changed);
    let image = image_node(&first.scene_root).unwrap();
    assert_eq!(image.uv_rect, RectF::new(0.0, 0.0, 1.0, 1.0));
    assert!(matches!(
        image.texture_source,
        ImageTextureSource::TargetBound(_)
    ));
    assert_eq!(
        image.tint,
        crate::core::scene::Color::from(crate::core::paint::Color::WHITE)
    );
    let status = tree_viewport(&tree, root)
        .status_for(SurfaceId::test_id(1))
        .unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
    assert_eq!(
        status.requested().unwrap().request_serial(),
        status.committed().unwrap().request_serial()
    );
    assert_eq!(
        &custom_render_audit::events()[events_before..],
        &[
            CustomRenderAuditEvent::Submission,
            CustomRenderAuditEvent::Registration,
        ]
    );

    let audit_before = viewport_audit::snapshot();
    let retained = harness.frame_with_custom_render_target(
        &mut tree,
        root,
        Constraints::tight(Size::new(96.0, 64.0)),
        &theme,
        &mut text,
        &icons,
        target,
    );
    assert!(!retained.scene_built);
    assert!(!retained.visual_changed);
    assert_eq!(viewport_audit::snapshot(), audit_before);
}

#[test]
fn retained_viewport_inside_rounded_panel_composes_visible_pixels_at_sample_one_and_four() {
    const WIDTH: u32 = 64;
    const HEIGHT: u32 = 64;

    let Some((mut renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let viewport_rect = RectF::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32);
    let mut compositor = Compositor::new(viewport_rect);
    let surface_one = compositor.create_surface(0, viewport_rect, SceneKey::BASE);
    let surface_four = compositor.create_surface(1, viewport_rect, SceneKey::new(4));
    for surface_id in [surface_one, surface_four] {
        renderer
            .register_headless_render_target(surface_id, (WIDTH, HEIGHT), 1.0)
            .unwrap();
    }

    let mut surface_scenes = std::collections::HashMap::new();
    let mut bindings = CustomRenderPresentationBindings::default();
    let mut retained_viewports = Vec::new();
    for (surface_id, sample_count, revision) in [
        (surface_one, SampleCount3D::ONE, 1),
        (surface_four, SampleCount3D::FOUR, 2),
    ] {
        let viewport = make_viewport(
            context.clone(),
            Viewport3DViewRevision::new(1),
            view,
            snapshot(
                &context,
                revision,
                [1.0, 0.0, 0.0],
                RasterMode::SingleSided,
                true,
            ),
            sample_count,
        )
        .unwrap();
        let mut tree = WidgetTree::new();
        let panel = tree.create_root(
            Box::new(Panel::new(crate::core::widget_tree::NodeId(0))),
            None,
            0,
        );
        let viewport_id = tree.add_child(panel, Box::new(viewport), None, 0);
        tree.replace_widget_only(
            panel,
            Box::new(
                Panel::new(viewport_id)
                    .with_padding(0.0)
                    .with_background(crate::core::paint::Color::from_hex(0x244D63))
                    .with_radius(5.0),
            ),
        );

        let mut harness = RetainedSceneTestHarness::new();
        let theme = Theme::default();
        let mut text = FontManagerTextEngine::new();
        let icons = IconRegistry::new(&[]);
        let frame = harness.frame_with_custom_render_target(
            &mut tree,
            panel,
            Constraints::tight(Size::new(WIDTH as f32, HEIGHT as f32)),
            &theme,
            &mut text,
            &icons,
            CustomRenderTargetSnapshot::new(surface_id, PhysicalExtent::new(WIDTH, HEIGHT), 1.0)
                .unwrap(),
        );
        let image = image_node(&frame.scene_root).expect("Viewport3D image must be retained");
        assert_eq!(image.z_index, LAYER_CONTENT);

        let viewport = tree_viewport(&tree, viewport_id);
        let admission = viewport.custom_render_admission().unwrap();
        let texture_id = viewport
            .target_texture_id_for_test(surface_id)
            .expect("Viewport3D front must be published");
        bindings
            .publish_for_target(
                surface_id,
                admission.presentation_id(),
                admission.presentation_binding(texture_id),
            )
            .unwrap();

        let mut scene = SceneGraph::new();
        scene.root = frame.scene_root;
        surface_scenes.insert(surface_id, scene);
        retained_viewports.push((tree, harness));
    }

    let mut builder = DrawPlanBuilder::new();
    let plan = builder.build_multi_with_presentation_bindings(
        &surface_scenes,
        compositor.snapshot_multi(),
        &mut MeshCache::new(),
        &mut bindings.begin_materialization_for_test(0),
        |_| 1.0,
        0,
    ).expect("scene must satisfy DrawPlan Build admission");
    for surface_id in [surface_one, surface_four] {
        let surface = plan.surface_scene(surface_id).unwrap();
        assert!(
            surface.batches.iter().any(|batch| {
                batch.key.pipeline == PipelineId::SdfRect && batch.key.z_layer == 0
            })
        );
        assert!(surface.batches.iter().any(|batch| {
            batch.key.pipeline == PipelineId::Image && batch.key.z_layer == LAYER_CONTENT
        }));
    }

    renderer.drain_pending_image_registrations();
    let compiled = renderer
        .compile_multi(&plan)
        .unwrap()
        .expect_ready("native Compile must be ready");
    for surface_id in [surface_one, surface_four] {
        let pixel = render_compiled_surface_center_pixel(&renderer, &compiled, surface_id);
        assert!(
            pixel[0] > 240 && pixel[1] < 16 && pixel[2] < 16 && pixel[3] > 240,
            "Viewport3D surface {surface_id:?} was covered by its Panel background: {pixel:?}"
        );
    }
    drop(retained_viewports);
}

#[test]
fn surface_dpr_resize_and_inactive_lifecycles_are_exact_and_isolated() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [0.0, 1.0, 0.0], RasterMode::SingleSided, false);
    let mut viewport = make_viewport(
        context,
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();

    let first_inactive = inactive_metrics(99, 100, 50);
    let first_inactive_surface = first_inactive.surface_id;
    let audit_before_first_inactive = viewport_audit::snapshot();
    assert!(
        !viewport
            .prepare_custom_render(&first_inactive)
            .front_publication_changed
    );
    assert_eq!(viewport_audit::snapshot(), audit_before_first_inactive);
    assert_eq!(
        viewport.status_for(first_inactive_surface).unwrap().state(),
        Viewport3DLifecycleState::Inactive
    );
    assert_eq!(
        viewport.target_metrics_for_test(first_inactive_surface),
        Some(first_inactive)
    );
    assert_eq!(
        viewport.composition_coverage_for_test(first_inactive_surface),
        None
    );
    assert!(
        viewport
            .target_texture_id_for_test(first_inactive_surface)
            .is_none()
    );

    let first = active_metrics(1, 100, 50, 1.0);
    assert!(
        viewport
            .prepare_custom_render(&first)
            .front_publication_changed
    );
    let surface_one = SurfaceId::test_id(1);
    let first_serial = viewport
        .status_for(surface_one)
        .unwrap()
        .committed()
        .unwrap()
        .request_serial();
    let first_texture = viewport.target_texture_id_for_test(surface_one).unwrap();

    let resized = active_metrics(1, 150, 75, 1.5);
    assert!(
        viewport
            .prepare_custom_render(&resized)
            .front_publication_changed
    );
    let resized_status = viewport.status_for(surface_one).unwrap();
    let resized_tuple = resized_status.committed().unwrap();
    assert!(resized_tuple.request_serial() > first_serial);
    assert_eq!(
        resized_tuple.target_key().physical_render_extent(),
        PhysicalExtent::new(150, 75)
    );
    assert_ne!(
        viewport.target_texture_id_for_test(surface_one).unwrap(),
        first_texture
    );
    assert_eq!(viewport.target_metrics_for_test(surface_one), Some(resized));
    assert_eq!(
        viewport.composition_coverage_for_test(surface_one),
        Some(PhysicalRect::new(0, 0, 150, 75))
    );

    let surface_two = SurfaceId::test_id(2);
    let second_surface = active_metrics(2, 200, 100, 2.0);
    viewport.prepare_custom_render(&second_surface);
    assert_ne!(
        viewport.target_texture_id_for_test(surface_one),
        viewport.target_texture_id_for_test(surface_two)
    );
    assert_eq!(
        viewport
            .status_for(surface_one)
            .unwrap()
            .committed()
            .unwrap()
            .target_key()
            .physical_render_extent(),
        PhysicalExtent::new(150, 75)
    );
    assert_eq!(
        viewport
            .status_for(surface_two)
            .unwrap()
            .committed()
            .unwrap()
            .target_key()
            .physical_render_extent(),
        PhysicalExtent::new(200, 100)
    );

    let audit_before = viewport_audit::snapshot();
    assert!(
        viewport
            .prepare_custom_render(&inactive_metrics(2, 200, 100))
            .front_publication_changed
    );
    let audit_after = viewport_audit::snapshot();
    assert_eq!(audit_after.targets, audit_before.targets);
    assert_eq!(audit_after.encodes, audit_before.encodes);
    assert_eq!(
        viewport.status_for(surface_two).unwrap().state(),
        Viewport3DLifecycleState::Inactive
    );
    assert!(viewport.target_texture_id_for_test(surface_two).is_none());
    assert!(viewport.target_texture_id_for_test(surface_one).is_some());
}

#[test]
fn terminal_device_failure_withdraws_every_front_and_preserves_target_truth() {
    let Some((renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(
        &context,
        1,
        [0.25, 0.75, 1.0],
        RasterMode::SingleSided,
        false,
    );
    let mut viewport = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();
    let metrics_a = active_metrics(71, 96, 64, 1.0);
    let metrics_b = active_metrics(72, 144, 96, 1.5);

    assert!(
        viewport
            .prepare_custom_render(&metrics_a)
            .front_publication_changed
    );
    assert!(
        viewport
            .prepare_custom_render(&metrics_b)
            .front_publication_changed
    );
    let surface_a = metrics_a.surface_id;
    let surface_b = metrics_b.surface_id;
    let requested_a = viewport
        .status_for(surface_a)
        .unwrap()
        .requested()
        .unwrap()
        .clone();
    let committed_a = viewport
        .status_for(surface_a)
        .unwrap()
        .committed()
        .unwrap()
        .clone();
    assert_eq!(viewport.target_statuses().len(), 2);
    let current = viewport.current_prepared_target().unwrap();
    assert_eq!(current.surface_id(), surface_b);
    assert_eq!(current.metrics(), Some(metrics_b));

    let gpu = renderer.gpu_resources();
    gpu.device.destroy();
    let _ = gpu.device.poll(wgpu::PollType::Wait);
    let context_failure = context
        .device_failure()
        .expect("destroying the captured device must publish terminal status");
    assert_eq!(context_failure.reason(), GpuDeviceFailureReason::Destroyed);

    let terminal_a = viewport.prepare_custom_render(&metrics_a);
    assert!(terminal_a.front_publication_changed);
    assert!(terminal_a.presentation_binding().is_none());
    let status_a = viewport.status_for(surface_a).unwrap();
    assert_eq!(
        status_a.state(),
        Viewport3DLifecycleState::TerminalDeviceFailure
    );
    assert_eq!(
        status_a.requested().unwrap().request_serial(),
        requested_a.request_serial()
    );
    assert_eq!(
        status_a.committed().unwrap().request_serial(),
        committed_a.request_serial()
    );
    assert_eq!(
        status_a.device_failure().unwrap().reason(),
        GpuDeviceFailureReason::Destroyed
    );
    assert!(viewport.target_texture_id_for_test(surface_a).is_none());

    let terminal_b = viewport.prepare_custom_render(&metrics_b);
    assert!(terminal_b.front_publication_changed);
    assert!(terminal_b.presentation_binding().is_none());
    assert!(
        !viewport
            .prepare_custom_render(&metrics_b)
            .front_publication_changed
    );
    assert!(viewport.target_statuses().all(|target| {
        target.status().state() == Viewport3DLifecycleState::TerminalDeviceFailure
            && target.status().device_failure().is_some()
    }));
    let current = viewport.current_prepared_target().unwrap();
    assert_eq!(current.surface_id(), surface_b);
    assert_eq!(current.metrics(), Some(metrics_b));
}

#[test]
fn three_d_wheel_anchor_committed_target_ray_requires_active_committed_target() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(
        &context,
        1,
        [0.25, 0.75, 1.0],
        RasterMode::SingleSided,
        false,
    );
    let mut viewport = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        SampleCount3D::ONE,
    )
    .unwrap();
    assert!(viewport.current_prepared_target().is_none());

    let metrics = active_metrics(91, 96, 64, 1.0);
    assert!(
        viewport
            .prepare_custom_render(&metrics)
            .front_publication_changed
    );
    let current = viewport.current_prepared_target().unwrap();
    let ray = current.committed_ray(0.5, 0.5).unwrap().unwrap();
    assert_eq!(ray.origin(), view.pose().translation());

    let requested_view = view_at(0.1);
    let invalid_model = model_at(&context, &snapshot, 2, 1.0e300);
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            requested_view,
            snapshot,
            invalid_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    assert!(
        !viewport
            .prepare_custom_render(&metrics)
            .front_publication_changed
    );
    {
        let failed = viewport.current_prepared_target().unwrap();
        assert_eq!(
            failed.status().state(),
            Viewport3DLifecycleState::FailedWithLastGood
        );
        assert_eq!(
            failed.status().requested().unwrap().view_revision(),
            Viewport3DViewRevision::new(2)
        );
        assert_eq!(failed.status().requested().unwrap().view(), requested_view);
        assert_eq!(
            failed.status().committed().unwrap().view_revision(),
            Viewport3DViewRevision::new(1)
        );
        assert_eq!(failed.status().committed().unwrap().view(), view);
        let last_good_ray = failed.committed_ray(0.5, 0.5).unwrap().unwrap();
        assert_eq!(last_good_ray.origin(), view.pose().translation());
        assert_ne!(last_good_ray.origin(), requested_view.pose().translation());
    }

    let inactive = inactive_metrics(91, 96, 64);
    let _ = viewport.prepare_custom_render(&inactive);
    assert_eq!(
        viewport
            .current_prepared_target()
            .unwrap()
            .committed_ray(0.5, 0.5)
            .unwrap(),
        None
    );
}

#[test]
fn renderer_and_gpu_resources_stay_observer_free_until_shared_context_admission() {
    let before = custom_render_audit::snapshot();
    let Some(renderer) = pollster::block_on(WgpuRenderer::new_headless()) else {
        return;
    };
    let after_renderer = custom_render_audit::snapshot();
    assert_eq!(
        after_renderer.device_lifetime_observations,
        before.device_lifetime_observations
    );
    assert_eq!(
        after_renderer.device_lost_callbacks,
        before.device_lost_callbacks
    );

    let gpu = renderer.gpu_resources();
    let sibling_gpu = renderer.gpu_resources();
    let after_gpu_resources = custom_render_audit::snapshot();
    assert_eq!(after_gpu_resources, after_renderer);

    let mut invalid_policy = PolicyLimits3D::conservative();
    invalid_policy.max_live_views = 0;
    assert!(Context3D::with_policy(gpu.clone(), invalid_policy).is_err());
    assert_eq!(custom_render_audit::snapshot(), after_gpu_resources);

    let first = Context3D::new(gpu.clone()).expect("first context admission failed");
    let after_first = custom_render_audit::snapshot();
    assert_eq!(
        after_first.device_lifetime_observations,
        before.device_lifetime_observations + 1
    );
    assert_eq!(
        after_first.device_lost_callbacks,
        before.device_lost_callbacks + 1
    );

    let second = Context3D::new(sibling_gpu).expect("second context admission failed");
    assert_eq!(custom_render_audit::snapshot(), after_first);

    gpu.device.destroy();
    let _ = gpu.device.poll(wgpu::PollType::Wait);
    let first_failure = first
        .device_failure()
        .expect("first context must observe the shared terminal event");
    let second_failure = second
        .device_failure()
        .expect("second context must observe the shared terminal event");
    assert_eq!(first_failure.reason(), GpuDeviceFailureReason::Destroyed);
    assert_eq!(second_failure, first_failure);
}

#[test]
fn viewport_target_bindings_resolve_per_surface_and_serials_order_actual_attempts() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let first_snapshot = snapshot(
        &context,
        1,
        [1.0, 0.25, 0.0],
        RasterMode::SingleSided,
        false,
    );
    let mut viewport = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        first_snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();
    let presentation_id = viewport
        .custom_render_admission()
        .unwrap()
        .presentation_id();
    let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 240.0, 160.0));
    let surface_a = compositor.create_surface(0, RectF::new(0.0, 0.0, 96.0, 64.0), SceneKey::BASE);
    let surface_b =
        compositor.create_surface(1, RectF::new(0.0, 0.0, 144.0, 96.0), SceneKey::new(42));
    let metrics_a = active_metrics_for_surface(surface_a, 96, 64, 1.0);
    let metrics_b = active_metrics_for_surface(surface_b, 144, 96, 1.5);
    let mut surface_scenes = std::collections::HashMap::new();
    surface_scenes.insert(surface_a, target_bound_scene(presentation_id));
    surface_scenes.insert(surface_b, target_bound_scene(presentation_id));
    let mut bindings = CustomRenderPresentationBindings::default();
    let mut builder = DrawPlanBuilder::new();

    let outcome_a = viewport.prepare_custom_render(&metrics_a);
    bindings
        .publish_for_target(
            surface_a,
            presentation_id,
            outcome_a.presentation_binding().unwrap(),
        )
        .unwrap();
    let outcome_b = viewport.prepare_custom_render(&metrics_b);
    bindings
        .publish_for_target(
            surface_b,
            presentation_id,
            outcome_b.presentation_binding().unwrap(),
        )
        .unwrap();
    let first_a_serial = viewport
        .status_for(surface_a)
        .unwrap()
        .committed()
        .unwrap()
        .request_serial();
    let first_b_serial = viewport
        .status_for(surface_b)
        .unwrap()
        .committed()
        .unwrap()
        .request_serial();
    assert!(first_a_serial < first_b_serial);
    let plan = builder.build_multi_with_presentation_bindings(
        &surface_scenes,
        compositor.snapshot_multi(),
        &mut MeshCache::new(),
        &mut bindings.begin_materialization_for_test(0),
        |_| 1.0,
        0,
    ).expect("scene must satisfy DrawPlan Build admission");
    assert_eq!(
        draw_plan_image_texture(&plan, surface_a),
        viewport.target_texture_id_for_test(surface_a)
    );
    assert_eq!(
        draw_plan_image_texture(&plan, surface_b),
        viewport.target_texture_id_for_test(surface_b)
    );

    let second_snapshot = snapshot(
        &context,
        2,
        [0.0, 0.25, 1.0],
        RasterMode::SingleSided,
        false,
    );
    viewport
        .set_scene_request(
            Viewport3DViewRevision::new(2),
            view,
            second_snapshot,
            SampleCount3D::ONE,
        )
        .unwrap();
    bindings.begin_frame();
    let outcome_b = viewport.prepare_custom_render(&metrics_b);
    bindings
        .publish_for_target(
            surface_b,
            presentation_id,
            outcome_b.presentation_binding().unwrap(),
        )
        .unwrap();
    let outcome_a = viewport.prepare_custom_render(&metrics_a);
    bindings
        .publish_for_target(
            surface_a,
            presentation_id,
            outcome_a.presentation_binding().unwrap(),
        )
        .unwrap();
    let second_b_serial = viewport
        .status_for(surface_b)
        .unwrap()
        .committed()
        .unwrap()
        .request_serial();
    let second_a_serial = viewport
        .status_for(surface_a)
        .unwrap()
        .committed()
        .unwrap()
        .request_serial();
    assert!(first_b_serial < second_b_serial);
    assert!(second_b_serial < second_a_serial);
    let plan = builder.build_multi_with_presentation_bindings(
        &surface_scenes,
        compositor.snapshot_multi(),
        &mut MeshCache::new(),
        &mut bindings.begin_materialization_for_test(1),
        |_| 1.0,
        1,
    ).expect("scene must satisfy DrawPlan Build admission");
    assert_eq!(
        draw_plan_image_texture(&plan, surface_a),
        viewport.target_texture_id_for_test(surface_a)
    );
    assert_eq!(
        draw_plan_image_texture(&plan, surface_b),
        viewport.target_texture_id_for_test(surface_b)
    );

    bindings.begin_frame();
    let mut inactive_metrics_b = metrics_b;
    inactive_metrics_b.activity = CustomRenderActivity::Inactive;
    let inactive_b = viewport.prepare_custom_render(&inactive_metrics_b);
    assert!(inactive_b.presentation_binding().is_none());
    let inactive_b_serial = viewport
        .status_for(surface_b)
        .unwrap()
        .requested()
        .unwrap()
        .request_serial();
    assert!(second_a_serial < inactive_b_serial);
    let stable_a = viewport.prepare_custom_render(&metrics_a);
    bindings
        .publish_for_target(
            surface_a,
            presentation_id,
            stable_a.presentation_binding().unwrap(),
        )
        .unwrap();
    let plan = builder.build_multi_with_presentation_bindings(
        &surface_scenes,
        compositor.snapshot_multi(),
        &mut MeshCache::new(),
        &mut bindings.begin_materialization_for_test(2),
        |_| 1.0,
        2,
    ).expect("scene must satisfy DrawPlan Build admission");
    assert_eq!(
        draw_plan_image_texture(&plan, surface_a),
        viewport.target_texture_id_for_test(surface_a)
    );
    assert_eq!(draw_plan_image_texture(&plan, surface_b), None);
}

#[test]
fn failed_newer_request_keeps_compatible_last_good_but_resize_withdraws_it() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_pipeline_variants = 1;
    let Some((_renderer, context, view)) = setup(policy) else {
        return;
    };
    let first_snapshot = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let mut viewport = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        first_snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();
    let metrics = active_metrics(1, 96, 64, 1.0);
    viewport.prepare_custom_render(&metrics);
    let committed_texture = viewport
        .target_texture_id_for_test(SurfaceId::test_id(1))
        .unwrap();

    let failed_snapshot = snapshot(&context, 2, [0.0, 0.0, 1.0], RasterMode::DoubleSided, false);
    viewport
        .set_scene_request(
            Viewport3DViewRevision::new(1),
            view,
            failed_snapshot,
            SampleCount3D::ONE,
        )
        .unwrap();
    let outcome = viewport.prepare_custom_render(&metrics);
    assert!(!outcome.front_publication_changed);
    let status = viewport.status_for(SurfaceId::test_id(1)).unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::FailedWithLastGood);
    assert_eq!(status.requested().unwrap().model_revision().value(), 2);
    assert_eq!(status.committed().unwrap().model_revision().value(), 1);
    assert_eq!(
        status.failure().unwrap().request_serial(),
        status.requested().unwrap().request_serial()
    );
    assert_eq!(
        viewport.target_texture_id_for_test(SurfaceId::test_id(1)),
        Some(committed_texture)
    );

    assert!(
        viewport
            .prepare_custom_render(&active_metrics(1, 120, 80, 1.0))
            .front_publication_changed
    );
    let resized_status = viewport.status_for(SurfaceId::test_id(1)).unwrap();
    assert_eq!(
        resized_status.state(),
        Viewport3DLifecycleState::ReadyWithoutCommit
    );
    assert!(resized_status.committed().is_none());
    assert!(
        viewport
            .target_texture_id_for_test(SurfaceId::test_id(1))
            .is_none()
    );
}

#[test]
fn pending_request_and_publication_exhaustion_preserve_last_good_and_retry_after_release() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_pending_requests = 1;
    policy.max_pending_publications = 1;
    let Some((_renderer, context, view)) = setup(policy) else {
        return;
    };
    let first_snapshot = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let mut viewport = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        first_snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();
    let metrics = active_metrics(1, 96, 64, 1.0);
    viewport.prepare_custom_render(&metrics);

    let second_snapshot = snapshot(&context, 2, [0.0, 1.0, 0.0], RasterMode::SingleSided, false);
    viewport
        .set_scene_request(
            Viewport3DViewRevision::new(1),
            view,
            second_snapshot,
            SampleCount3D::ONE,
        )
        .unwrap();
    let occupied_request = context.reserve_pending_request().unwrap();
    let request_failure = viewport.prepare_custom_render(&metrics);
    assert!(!request_failure.front_publication_changed);
    let status = viewport.status_for(SurfaceId::test_id(1)).unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::FailedWithLastGood);
    assert_eq!(status.committed().unwrap().model_revision().value(), 1);
    assert_eq!(status.requested().unwrap().model_revision().value(), 2);
    assert_eq!(
        status.failure().unwrap().error(),
        &Viewport3DError::Context(Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::PendingRequests,
            requested: 2,
            maximum: 1,
        })
    );
    drop(occupied_request);
    assert!(
        viewport
            .prepare_custom_render(&metrics)
            .front_publication_changed
    );
    assert_eq!(
        viewport
            .status_for(SurfaceId::test_id(1))
            .unwrap()
            .committed()
            .unwrap()
            .model_revision()
            .value(),
        2
    );

    let third_snapshot = snapshot(&context, 3, [0.0, 0.0, 1.0], RasterMode::SingleSided, false);
    viewport
        .set_scene_request(
            Viewport3DViewRevision::new(1),
            view,
            third_snapshot,
            SampleCount3D::ONE,
        )
        .unwrap();
    let occupied_publication = context.reserve_pending_publication().unwrap();
    let before_publication_failure = viewport_audit::snapshot();
    let publication_failure = viewport.prepare_custom_render(&metrics);
    assert!(!publication_failure.front_publication_changed);
    let status = viewport.status_for(SurfaceId::test_id(1)).unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::FailedWithLastGood);
    assert_eq!(status.committed().unwrap().model_revision().value(), 2);
    assert_eq!(status.requested().unwrap().model_revision().value(), 3);
    assert_eq!(
        status.failure().unwrap().error(),
        &Viewport3DError::Context(Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::PendingPublications,
            requested: 2,
            maximum: 1,
        })
    );
    let after_publication_failure = viewport_audit::snapshot();
    assert_eq!(
        after_publication_failure.structural_preparations,
        before_publication_failure.structural_preparations
    );
    assert_eq!(
        after_publication_failure.dynamic_writes,
        before_publication_failure.dynamic_writes
    );
    assert_eq!(
        after_publication_failure.gpu_buffers,
        before_publication_failure.gpu_buffers
    );
    assert_eq!(
        after_publication_failure.encodes,
        before_publication_failure.encodes
    );
    drop(occupied_publication);
    assert!(
        viewport
            .prepare_custom_render(&metrics)
            .front_publication_changed
    );
    let status = viewport.status_for(SurfaceId::test_id(1)).unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
    assert_eq!(status.committed().unwrap().model_revision().value(), 3);
    let usage = context.resource_usage().unwrap();
    assert_eq!(usage.pending_requests, 0);
    assert_eq!(usage.pending_publications, 0);
}

#[test]
fn semantic_revision_identity_is_enforced_and_target_changes_get_new_serials() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let first_snapshot = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let mut viewport = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        first_snapshot.clone(),
        SampleCount3D::ONE,
    )
    .unwrap();
    assert!(matches!(
        viewport.set_scene_request(
            Viewport3DViewRevision::new(1),
            view_at(0.25),
            first_snapshot.clone(),
            SampleCount3D::ONE,
        ),
        Err(Viewport3DError::ReusedViewRevision { .. })
    ));
    let same_revision_new_identity =
        snapshot(&context, 1, [0.0, 1.0, 0.0], RasterMode::SingleSided, false);
    assert!(matches!(
        viewport.set_scene_request(
            Viewport3DViewRevision::new(1),
            view,
            same_revision_new_identity,
            SampleCount3D::ONE,
        ),
        Err(Viewport3DError::Snapshot(
            crate::three_d::RenderSnapshot3DError::ReusedStructuralRevision { .. }
        ))
    ));

    viewport.prepare_custom_render(&active_metrics(1, 80, 60, 1.0));
    let surface = SurfaceId::test_id(1);
    let first_serial = viewport
        .status_for(surface)
        .unwrap()
        .committed()
        .unwrap()
        .request_serial();
    viewport.prepare_custom_render(&active_metrics(1, 100, 75, 1.0));
    assert!(
        viewport
            .status_for(surface)
            .unwrap()
            .committed()
            .unwrap()
            .request_serial()
            > first_serial
    );

    viewport
        .set_scene_request(
            Viewport3DViewRevision::new(1),
            view,
            first_snapshot,
            SampleCount3D::FOUR,
        )
        .unwrap();
    viewport.prepare_custom_render(&active_metrics(1, 100, 75, 1.0));
    assert_eq!(
        viewport
            .status_for(surface)
            .unwrap()
            .committed()
            .unwrap()
            .sample_count(),
        SampleCount3D::FOUR
    );
    assert!(
        viewport
            .status_for(surface)
            .unwrap()
            .committed()
            .unwrap()
            .request_serial()
            > first_serial
    );
}

#[test]
fn two_viewports_share_context_pipeline_cache_but_not_target_publication_identity() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [1.0, 0.5, 0.0], RasterMode::SingleSided, false);
    let mut first = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        SampleCount3D::ONE,
    )
    .unwrap();
    let mut second = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();
    let metrics = active_metrics(1, 64, 64, 1.0);
    first.prepare_custom_render(&metrics);
    second.prepare_custom_render(&metrics);

    assert_ne!(
        first.target_texture_id_for_test(SurfaceId::test_id(1)),
        second.target_texture_id_for_test(SurfaceId::test_id(1))
    );
    assert_ne!(
        first
            .status_for(SurfaceId::test_id(1))
            .unwrap()
            .committed()
            .unwrap()
            .target_key(),
        second
            .status_for(SurfaceId::test_id(1))
            .unwrap()
            .committed()
            .unwrap()
            .target_key()
    );
    assert_eq!(context.resident_pipeline_count_for_test().unwrap(), 1);
}

#[test]
fn viewport_fronts_compose_through_production_image_alpha_at_sample_one_and_four() {
    let Some((mut renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let opaque = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, true);
    let mut sample_one = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        opaque,
        SampleCount3D::ONE,
    )
    .unwrap();
    sample_one.prepare_custom_render(&active_metrics(1, 64, 64, 1.0));

    let partial = snapshot(&context, 2, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let mut sample_four = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        partial.clone(),
        SampleCount3D::FOUR,
    )
    .unwrap();
    sample_four.prepare_custom_render(&active_metrics(2, 64, 64, 1.0));

    let gpu = renderer.gpu_resources();
    let partial_model = model(&context, &partial, partial.structural_revision().value());
    let direct_sample_four = context
        .render_headless_snapshot_for_test(
            &partial,
            &partial_model,
            view,
            view.pose().translation(),
            [64, 64],
            4,
        )
        .unwrap();
    let direct_pixels = direct_sample_four.readback_rgba8(&gpu).unwrap();
    let (partial_index, partial_pixel) = direct_pixels
        .iter()
        .enumerate()
        .find(|(_, pixel)| pixel[3] > 0 && pixel[3] < 255)
        .unwrap();
    let partial_uv = [
        (partial_index % 64) as f32 / 64.0 + 0.5 / 64.0,
        (partial_index / 64) as f32 / 64.0 + 0.5 / 64.0,
    ];
    renderer.drain_pending_image_registrations();

    let opaque_id = sample_one
        .target_texture_id_for_test(SurfaceId::test_id(1))
        .unwrap();
    let sample_four_id = sample_four
        .target_texture_id_for_test(SurfaceId::test_id(2))
        .unwrap();
    let blue = wgpu::Color {
        r: 0.0,
        g: 0.0,
        b: 1.0,
        a: 1.0,
    };
    assert_eq!(
        renderer.render_registered_image_pixel_for_test(opaque_id, [0.5, 0.5], [1.0; 4], blue,),
        [255, 0, 0, 255]
    );
    assert_eq!(
        renderer.render_registered_image_pixel_for_test(
            sample_four_id,
            [0.5 / 64.0, 0.5 / 64.0],
            [1.0; 4],
            blue,
        ),
        [0, 0, 255, 255]
    );
    assert_eq!(
        renderer
            .render_registered_image_pixel_for_test(sample_four_id, [0.5, 0.5], [1.0; 4], blue,),
        [255, 0, 0, 255]
    );

    let composed_partial =
        renderer.render_registered_image_pixel_for_test(sample_four_id, partial_uv, [1.0; 4], blue);
    let alpha = f32::from(partial_pixel[3]) / 255.0;
    assert!(composed_partial[0] > 0 && composed_partial[0] < 255);
    assert_eq!(composed_partial[1], 0);
    assert!(composed_partial[2] > 0 && composed_partial[2] < 255);
    assert!((srgb_u8_to_linear(composed_partial[0]) - alpha).abs() < 0.08);
    assert!((srgb_u8_to_linear(composed_partial[2]) - (1.0 - alpha)).abs() < 0.08);
}

fn srgb_u8_to_linear(value: u8) -> f32 {
    let encoded = f32::from(value) / 255.0;
    if encoded <= 0.04045 {
        encoded / 12.92
    } else {
        ((encoded + 0.055) / 1.055).powf(2.4)
    }
}

#[test]
fn removal_queues_unregistration_retains_front_back_and_releases_live_view_budget() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_live_views = 1;
    let Some((mut renderer, context, view)) = setup(policy) else {
        return;
    };
    let first_snapshot = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let viewport = make_viewport(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        first_snapshot,
        SampleCount3D::ONE,
    )
    .unwrap();
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(viewport), None, 0);
    let mut harness = RetainedSceneTestHarness::new();
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);
    harness.frame_with_custom_render_target(
        &mut tree,
        root,
        Constraints::tight(Size::new(64.0, 64.0)),
        &theme,
        &mut text,
        &icons,
        CustomRenderTargetSnapshot::new(SurfaceId::test_id(1), PhysicalExtent::new(64, 64), 1.0)
            .unwrap(),
    );
    renderer.drain_pending_image_registrations();
    tree.remove_node(root);
    assert_eq!(tree.custom_render_participant_count_for_test(), 0);
    let gpu = renderer.gpu_resources();
    let pending = gpu
        .pending_unregistrations
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].retained_textures.len(), 2);
    drop(pending);

    let replacement_snapshot =
        snapshot(&context, 2, [0.0, 1.0, 0.0], RasterMode::SingleSided, false);
    assert!(
        make_viewport(
            context,
            Viewport3DViewRevision::new(2),
            view,
            replacement_snapshot,
            SampleCount3D::ONE,
        )
        .is_ok()
    );
}

#[test]
fn viewport_construction_admits_identity_without_instantiating_target_raster_resources() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [1.0, 0.0, 0.0], RasterMode::SingleSided, false);
    let viewport_before = viewport_audit::snapshot();
    let custom_before = custom_render_audit::snapshot();
    let _viewport = make_viewport(
        context,
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        SampleCount3D::FOUR,
    )
    .unwrap();
    let viewport_after = viewport_audit::snapshot();
    let custom_after = custom_render_audit::snapshot();

    assert_eq!(viewport_after.viewports, viewport_before.viewports + 1);
    assert_eq!(viewport_after.targets, viewport_before.targets);
    assert_eq!(viewport_after.depth_targets, viewport_before.depth_targets);
    assert_eq!(
        viewport_after.multisample_targets,
        viewport_before.multisample_targets
    );
    assert_eq!(viewport_after.encodes, viewport_before.encodes);
    assert_eq!(viewport_after.publications, viewport_before.publications);
    assert_eq!(
        custom_after.custom_render_passes,
        custom_before.custom_render_passes
    );
    assert_eq!(custom_after.custom_textures, custom_before.custom_textures);
    assert_eq!(
        custom_after.custom_command_encoders,
        custom_before.custom_command_encoders
    );
    assert_eq!(
        custom_after.custom_submissions,
        custom_before.custom_submissions
    );
}

#[test]
fn ordinary_two_d_work_and_context_construction_do_not_enter_viewport_machinery() {
    let before = viewport_audit::snapshot();
    assert_eq!(before, Default::default());
    let Some((_renderer, _context, _view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let mut after_context = before;
    after_context.contexts += 1;
    assert_eq!(viewport_audit::snapshot(), after_context);

    let mut tree = WidgetTree::new();
    let root = tree.create_root(
        Box::new(crate::widgets::divider::Divider::horizontal()),
        None,
        0,
    );
    let mut harness = RetainedSceneTestHarness::new();
    let theme = Theme::default();
    let mut text = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);
    harness.frame(
        &mut tree,
        root,
        Constraints::tight(Size::new(100.0, 1.0)),
        &theme,
        &mut text,
        &icons,
    );
    assert_eq!(viewport_audit::snapshot(), after_context);
}

#[test]
fn viewport_dynamic_model_updates_reuse_warm_structural_resources_for_60_and_120_frames() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [0.2, 0.8, 1.0], RasterMode::SingleSided, false);
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    let metrics = active_metrics(1, 96, 72, 1.0);
    viewport.prepare_custom_render(&metrics);

    let warm = viewport_audit::snapshot();
    #[cfg(feature = "render-audit")]
    let cadence_warm = crate::three_d::viewport_cadence_snapshot();
    let texture = viewport.target_texture_id_for_test(surface).unwrap();
    let dynamic_bytes = viewport
        .target_dynamic_storage_bytes_for_test(surface)
        .unwrap();
    assert!(dynamic_bytes <= context.limits().policy.max_dynamic_storage_bytes_per_target);

    let mut after_sixty = None;
    for revision in 2..=121 {
        let next_model = model_at(
            &context,
            &snapshot,
            revision,
            f64::from(revision as u32) * 0.0005,
        );
        viewport
            .set_request(
                Viewport3DViewRevision::new(1),
                view,
                snapshot.clone(),
                next_model,
                SampleCount3D::ONE,
            )
            .unwrap();
        viewport.prepare_custom_render(&metrics);
        if revision == 61 {
            after_sixty = Some(viewport_audit::snapshot());
        }
    }

    let after_sixty = after_sixty.unwrap();
    let after_one_twenty = viewport_audit::snapshot();
    for observed in [after_sixty, after_one_twenty] {
        assert_eq!(observed.resource_generations, warm.resource_generations);
        assert_eq!(observed.gpu_buffers, warm.gpu_buffers);
        assert_eq!(observed.gpu_textures, warm.gpu_textures);
        assert_eq!(observed.gpu_samplers, warm.gpu_samplers);
        assert_eq!(observed.raster_states, warm.raster_states);
        assert_eq!(observed.shader_modules, warm.shader_modules);
        assert_eq!(observed.pipelines, warm.pipelines);
        assert_eq!(
            observed.structural_preparations,
            warm.structural_preparations
        );
        assert_eq!(observed.dynamic_buffers, warm.dynamic_buffers);
        assert_eq!(observed.dynamic_bind_groups, warm.dynamic_bind_groups);
    }
    assert_eq!(after_sixty.dynamic_writes - warm.dynamic_writes, 60);
    assert_eq!(after_one_twenty.dynamic_writes - warm.dynamic_writes, 120);
    assert_eq!(
        after_one_twenty.dynamic_bytes_written - warm.dynamic_bytes_written,
        context.abi_layout().object_block_size() * 120
    );
    #[cfg(feature = "render-audit")]
    {
        let cadence = crate::three_d::viewport_cadence_snapshot();
        assert_eq!(
            cadence.custom_preparations - cadence_warm.custom_preparations,
            120
        );
        assert_eq!(cadence.encodes - cadence_warm.encodes, 120);
        assert_eq!(cadence.submissions - cadence_warm.submissions, 120);
        assert_eq!(cadence.swaps - cadence_warm.swaps, 120);
        assert_eq!(cadence.publications - cadence_warm.publications, 120);
        assert_eq!(
            cadence.unchanged_preparations,
            cadence_warm.unchanged_preparations
        );
        assert_eq!(
            cadence.failed_preparations,
            cadence_warm.failed_preparations
        );
    }
    assert_eq!(viewport.target_texture_id_for_test(surface), Some(texture));
    assert_eq!(
        viewport.target_dynamic_storage_bytes_for_test(surface),
        Some(dynamic_bytes)
    );
    let committed = viewport.status_for(surface).unwrap().committed().unwrap();
    assert_eq!(committed.structural_revision(), StructuralRevision::new(1));
    assert_eq!(committed.model_revision(), ModelRevision::new(121));
}

#[test]
fn viewport_dynamic_updates_write_only_changed_uniform_blocks() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [0.2, 0.8, 1.0], RasterMode::SingleSided, false);
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        initial_model.clone(),
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    let metrics = active_metrics(1, 96, 72, 1.0);
    viewport.prepare_custom_render(&metrics);
    let warm = viewport_audit::snapshot();

    let moved_view = view_at(0.1);
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            moved_view,
            snapshot.clone(),
            initial_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&metrics);
    let after_view = viewport_audit::snapshot();
    assert_eq!(after_view.dynamic_writes - warm.dynamic_writes, 1);
    assert_eq!(
        after_view.dynamic_bytes_written - warm.dynamic_bytes_written,
        context.abi_layout().view_block_size()
    );

    let moved_model = model_at(&context, &snapshot, 2, 0.1);
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            moved_view,
            snapshot.clone(),
            moved_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&metrics);
    let after_model = viewport_audit::snapshot();
    assert_eq!(after_model.dynamic_writes - after_view.dynamic_writes, 1);
    assert_eq!(
        after_model.dynamic_bytes_written - after_view.dynamic_bytes_written,
        context.abi_layout().object_block_size()
    );

    let equal_model = model_at(&context, &snapshot, 3, 0.1);
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            moved_view,
            snapshot,
            equal_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&metrics);
    let after_equal_model = viewport_audit::snapshot();
    assert_eq!(after_equal_model.dynamic_writes, after_model.dynamic_writes);
    assert_eq!(
        after_equal_model.dynamic_bytes_written,
        after_model.dynamic_bytes_written
    );
    assert_eq!(after_equal_model.encodes - after_model.encodes, 1);
    assert_eq!(after_equal_model.publications - after_model.publications, 1);
    assert_eq!(
        viewport
            .status_for(surface)
            .unwrap()
            .committed()
            .unwrap()
            .model_revision(),
        ModelRevision::new(3)
    );
}

#[test]
fn viewport_dynamic_failure_preserves_last_good_then_commits_camera_and_model_atomically() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [1.0, 0.3, 0.1], RasterMode::SingleSided, false);
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    let metrics = active_metrics(1, 96, 72, 1.0);
    viewport.prepare_custom_render(&metrics);
    let texture = viewport.target_texture_id_for_test(surface).unwrap();
    let warm = viewport_audit::snapshot();
    #[cfg(feature = "render-audit")]
    let cadence_warm = crate::three_d::viewport_cadence_snapshot();

    let invalid_model = model_at(&context, &snapshot, 2, 1.0e300);
    viewport
        .set_request(
            Viewport3DViewRevision::new(1),
            view,
            snapshot.clone(),
            invalid_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&metrics);
    let failed = viewport.status_for(surface).unwrap();
    assert_eq!(failed.state(), Viewport3DLifecycleState::FailedWithLastGood);
    assert_eq!(
        failed.requested().unwrap().model_revision(),
        ModelRevision::new(2)
    );
    assert_eq!(
        failed.committed().unwrap().model_revision(),
        ModelRevision::new(1)
    );
    assert_eq!(viewport.target_texture_id_for_test(surface), Some(texture));
    let after_failure = viewport_audit::snapshot();
    assert_eq!(after_failure.dynamic_writes, warm.dynamic_writes);
    assert_eq!(after_failure.encodes, warm.encodes);
    assert_eq!(
        after_failure.structural_preparations,
        warm.structural_preparations
    );
    assert_eq!(after_failure.gpu_buffers, warm.gpu_buffers);
    #[cfg(feature = "render-audit")]
    {
        let cadence = crate::three_d::viewport_cadence_snapshot();
        assert_eq!(
            cadence.custom_preparations - cadence_warm.custom_preparations,
            1
        );
        assert_eq!(
            cadence.failed_preparations - cadence_warm.failed_preparations,
            1
        );
        assert_eq!(cadence.encodes, cadence_warm.encodes);
        assert_eq!(cadence.publications, cadence_warm.publications);
    }

    let next_view = view_at(0.1);
    let valid_model = model_at(&context, &snapshot, 3, 0.05);
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            next_view,
            snapshot,
            valid_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&metrics);
    let committed = viewport.status_for(surface).unwrap().committed().unwrap();
    assert_eq!(committed.view_revision(), Viewport3DViewRevision::new(2));
    assert_eq!(committed.view(), next_view);
    assert_eq!(committed.model_revision(), ModelRevision::new(3));
    let recovered = viewport_audit::snapshot();
    assert_eq!(recovered.dynamic_writes - warm.dynamic_writes, 1);
    assert_eq!(
        recovered.structural_preparations,
        warm.structural_preparations
    );
    assert_eq!(recovered.gpu_buffers, warm.gpu_buffers);
}

#[test]
fn viewport_dynamic_semantic_failure_preserves_committed_packed_bytes_atomically() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let geometry = context.register_geometry(geometry(false)).unwrap();
    let appearance = context
        .register_appearance(
            AppearanceSourceDescriptor::try_new_with_mode(
                constant_source([0.2, 0.7, 1.0]),
                GeometrySemantics::NONE,
                AppearanceMode::Opaque,
            )
            .unwrap(),
        )
        .unwrap();
    let packets = (0..2)
        .map(|ordinal| {
            DrawPacketDescriptor::new(
                geometry.handle().clone(),
                appearance.handle().clone(),
                RasterMode::SingleSided,
                ordinal,
            )
        })
        .collect();
    let snapshot = context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            StructuralRevision::new(1),
            packets,
        ))
        .unwrap();
    let placement = |x| {
        ModelPlacement3::try_new(
            WorldPoint3::try_new(x, 0.0, -1.0).unwrap(),
            Orientation3::identity(),
            PositiveScale3::one(),
        )
        .unwrap()
    };
    let initial_model = context
        .admit_model_state(
            &snapshot,
            ModelStateDescriptor::new(
                ModelRevision::new(1),
                vec![placement(-0.25), placement(0.25)],
            ),
        )
        .unwrap();
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    let metrics = active_metrics(1, 96, 72, 1.0);
    viewport.prepare_custom_render(&metrics);
    let committed_bytes = viewport.target_dynamic_bytes_for_test(surface).unwrap();
    let warm = viewport_audit::snapshot();

    let invalid_model = context
        .admit_model_state(
            &snapshot,
            ModelStateDescriptor::new(
                ModelRevision::new(2),
                vec![placement(0.4), placement(1.0e300)],
            ),
        )
        .unwrap();
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            view_at(0.2),
            snapshot,
            invalid_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&metrics);

    assert_eq!(
        viewport.target_dynamic_bytes_for_test(surface),
        Some(committed_bytes)
    );
    let after = viewport_audit::snapshot();
    assert_eq!(after.dynamic_writes, warm.dynamic_writes);
    assert_eq!(after.encodes, warm.encodes);
    assert_eq!(after.publications, warm.publications);
    let status = viewport.status_for(surface).unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::FailedWithLastGood);
    assert_eq!(
        status.committed().unwrap().model_revision(),
        ModelRevision::new(1)
    );
}

#[test]
fn viewport_dynamic_updates_are_target_isolated_and_unchanged_targets_do_zero_work() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [0.8, 0.8, 0.2], RasterMode::SingleSided, false);
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let first_surface = SurfaceId::test_id(1);
    let second_surface = SurfaceId::test_id(2);
    let first_metrics = active_metrics(1, 96, 72, 1.0);
    let second_metrics = active_metrics(2, 96, 72, 1.0);
    viewport.prepare_custom_render(&first_metrics);
    viewport.prepare_custom_render(&second_metrics);
    let first_texture = viewport.target_texture_id_for_test(first_surface).unwrap();
    let second_texture = viewport.target_texture_id_for_test(second_surface).unwrap();
    let warm = viewport_audit::snapshot();
    #[cfg(feature = "render-audit")]
    let cadence_warm = crate::three_d::viewport_cadence_snapshot();

    viewport.prepare_custom_render(&first_metrics);
    assert_eq!(viewport_audit::snapshot(), warm);
    #[cfg(feature = "render-audit")]
    {
        let cadence = crate::three_d::viewport_cadence_snapshot();
        assert_eq!(
            cadence.custom_preparations - cadence_warm.custom_preparations,
            1
        );
        assert_eq!(
            cadence.unchanged_preparations - cadence_warm.unchanged_preparations,
            1
        );
        assert_eq!(cadence.encodes, cadence_warm.encodes);
        assert_eq!(cadence.submissions, cadence_warm.submissions);
        assert_eq!(cadence.swaps, cadence_warm.swaps);
        assert_eq!(cadence.publications, cadence_warm.publications);
        assert_eq!(
            cadence.failed_preparations,
            cadence_warm.failed_preparations
        );
    }

    let next_model = model_at(&context, &snapshot, 2, 0.05);
    viewport
        .set_request(
            Viewport3DViewRevision::new(1),
            view,
            snapshot,
            next_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&first_metrics);
    assert_eq!(
        viewport
            .status_for(first_surface)
            .unwrap()
            .committed()
            .unwrap()
            .model_revision(),
        ModelRevision::new(2)
    );
    assert_eq!(
        viewport
            .status_for(second_surface)
            .unwrap()
            .committed()
            .unwrap()
            .model_revision(),
        ModelRevision::new(1)
    );
    viewport.prepare_custom_render(&second_metrics);

    let updated = viewport_audit::snapshot();
    assert_eq!(updated.dynamic_writes - warm.dynamic_writes, 2);
    assert_eq!(
        updated.structural_preparations,
        warm.structural_preparations
    );
    assert_eq!(updated.gpu_buffers, warm.gpu_buffers);
    assert_eq!(updated.dynamic_buffers, warm.dynamic_buffers);
    assert_eq!(updated.dynamic_bind_groups, warm.dynamic_bind_groups);
    assert_eq!(
        viewport.target_texture_id_for_test(first_surface),
        Some(first_texture)
    );
    assert_eq!(
        viewport.target_texture_id_for_test(second_surface),
        Some(second_texture)
    );
}

#[test]
fn viewport_dynamic_timeline_sample_commits_model_state_in_the_same_frame() {
    let Some((_renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [0.3, 0.7, 1.0], RasterMode::SingleSided, false);
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot.clone(),
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    let metrics = active_metrics(1, 96, 72, 1.0);
    viewport.prepare_custom_render(&metrics);
    let warm = viewport_audit::snapshot();

    let mut timeline = Timeline::new();
    timeline.update(0.0).unwrap();
    let handle = timeline
        .start(Animation::new(0.0_f32, 1.0, 1.0, Easing::Linear))
        .unwrap();
    timeline.update(1.0 / 120.0).unwrap();
    let AnimationSample::Active(sample) = timeline.sample::<f32>(handle) else {
        panic!("the admitted frame must expose an active Timeline sample");
    };
    assert!(sample > 0.0);

    let same_frame_model = model_at(&context, &snapshot, 2, f64::from(sample));
    viewport
        .set_request(
            Viewport3DViewRevision::new(1),
            view,
            snapshot,
            same_frame_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    viewport.prepare_custom_render(&metrics);

    let committed = viewport.status_for(surface).unwrap().committed().unwrap();
    assert_eq!(committed.model_revision(), ModelRevision::new(2));
    assert_eq!(
        committed.model().placements()[0].translation().x(),
        f64::from(sample)
    );
    let after = viewport_audit::snapshot();
    assert_eq!(after.dynamic_writes - warm.dynamic_writes, 1);
    assert_eq!(after.structural_preparations, warm.structural_preparations);
    assert_eq!(after.dynamic_buffers, warm.dynamic_buffers);
    assert_eq!(after.dynamic_bind_groups, warm.dynamic_bind_groups);
}

#[test]
fn viewport_dynamic_storage_budget_fails_before_dynamic_resource_creation() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_dynamic_storage_bytes_per_target = 1;
    let Some((_renderer, context, view)) = setup(policy) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [1.0, 0.2, 0.2], RasterMode::SingleSided, false);
    let expected_dynamic_bytes = context
        .abi_layout()
        .view_dynamic_stride()
        .checked_add(context.abi_layout().object_dynamic_stride())
        .unwrap();
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context,
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    let before = viewport_audit::snapshot();

    let outcome = viewport.prepare_custom_render(&active_metrics(1, 96, 72, 1.0));

    assert!(!outcome.front_publication_changed);
    let status = viewport.status_for(surface).unwrap();
    assert_eq!(status.state(), Viewport3DLifecycleState::ReadyWithoutCommit);
    assert_eq!(
        status.failure().unwrap().error(),
        &Viewport3DError::Context(Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::DynamicStorageBytesPerTarget,
            requested: expected_dynamic_bytes,
            maximum: 1,
        })
    );
    assert!(status.committed().is_none());
    assert!(viewport.target_texture_id_for_test(surface).is_none());
    let after = viewport_audit::snapshot();
    assert_eq!(
        after.structural_preparations,
        before.structural_preparations
    );
    assert_eq!(after.dynamic_buffers, before.dynamic_buffers);
    assert_eq!(after.dynamic_bind_groups, before.dynamic_bind_groups);
    assert_eq!(after.dynamic_writes, before.dynamic_writes);
}

#[test]
fn viewport_structural_replacement_tracks_dynamic_high_water_and_releases_every_lease() {
    let Some((renderer, context, view)) = setup(PolicyLimits3D::conservative()) else {
        return;
    };
    let first_snapshot = snapshot(&context, 1, [1.0, 0.2, 0.2], RasterMode::SingleSided, false);
    let first_model = model_at(&context, &first_snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        first_snapshot,
        first_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    assert!(
        viewport
            .prepare_custom_render(&active_metrics(1, 96, 72, 1.0))
            .front_publication_changed
    );

    let warm = context.dynamic_state_accounting_for_test().unwrap();
    assert!(warm.dynamic_storage_bytes > 0);
    assert_eq!(warm.dynamic_object_capacity, 1);
    assert_eq!(warm.dynamic_storage_slots, 1);
    assert!(warm.retained_cpu_bytes > 0);
    assert_eq!(warm.retained_model_states, 1);

    let next_snapshot = snapshot(&context, 2, [0.2, 1.0, 0.2], RasterMode::SingleSided, false);
    let next_model = model_at(&context, &next_snapshot, 2, 0.25);
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            view,
            next_snapshot,
            next_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    assert!(
        viewport
            .prepare_custom_render(&active_metrics(1, 96, 72, 1.0))
            .front_publication_changed
    );

    let in_flight = context.dynamic_state_accounting_for_test().unwrap();
    assert_eq!(
        in_flight.dynamic_storage_bytes,
        warm.dynamic_storage_bytes.checked_mul(2).unwrap()
    );
    assert_eq!(in_flight.dynamic_object_capacity, 2);
    assert_eq!(in_flight.dynamic_storage_slots, 2);
    assert_eq!(
        in_flight.retained_cpu_bytes,
        warm.retained_cpu_bytes.checked_mul(2).unwrap()
    );
    assert_eq!(in_flight.retained_model_states, 1);
    let _ = renderer.gpu_resources().device.poll(wgpu::PollType::Wait);

    let replaced = context.dynamic_state_accounting_for_test().unwrap();
    assert_eq!(replaced.dynamic_storage_bytes, warm.dynamic_storage_bytes);
    assert_eq!(
        replaced.dynamic_storage_bytes_high_water,
        warm.dynamic_storage_bytes.checked_mul(2).unwrap()
    );
    assert_eq!(replaced.dynamic_object_capacity, 1);
    assert_eq!(replaced.dynamic_object_capacity_high_water, 2);
    assert_eq!(replaced.dynamic_storage_slots, 1);
    assert_eq!(replaced.dynamic_storage_slots_high_water, 2);
    assert_eq!(replaced.retained_cpu_bytes, warm.retained_cpu_bytes);
    assert_eq!(
        replaced.retained_cpu_bytes_high_water,
        warm.retained_cpu_bytes.checked_mul(2).unwrap()
    );
    assert_eq!(replaced.retained_model_states, 1);
    assert_eq!(replaced.retained_model_states_high_water, 2);

    drop(viewport);
    let _ = renderer.gpu_resources().device.poll(wgpu::PollType::Wait);
    let released = context.dynamic_state_accounting_for_test().unwrap();
    assert_eq!(released.dynamic_storage_bytes, 0);
    assert_eq!(released.dynamic_object_capacity, 0);
    assert_eq!(released.dynamic_storage_slots, 0);
    assert_eq!(released.retained_cpu_bytes, 0);
    assert_eq!(released.retained_model_states, 0);
    assert_eq!(
        released.dynamic_storage_bytes_high_water,
        replaced.dynamic_storage_bytes_high_water
    );
    assert_eq!(
        released.dynamic_object_capacity_high_water,
        replaced.dynamic_object_capacity_high_water
    );
    assert_eq!(
        released.dynamic_storage_slots_high_water,
        replaced.dynamic_storage_slots_high_water
    );
    assert_eq!(
        released.retained_cpu_bytes_high_water,
        replaced.retained_cpu_bytes_high_water
    );
    assert_eq!(
        released.retained_model_states_high_water,
        replaced.retained_model_states_high_water
    );
}

#[test]
fn viewport_aggregate_object_capacity_failure_preserves_the_prior_surface_and_accounting() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_total_dynamic_object_capacity = 1;
    let Some((renderer, context, view)) = setup(policy) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [1.0, 0.2, 0.2], RasterMode::SingleSided, false);
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let first_surface = SurfaceId::test_id(1);
    let second_surface = SurfaceId::test_id(2);
    viewport.prepare_custom_render(&active_metrics(1, 96, 72, 1.0));
    let first_texture = viewport
        .target_texture_id_for_test(first_surface)
        .expect("the first surface must retain its published front");
    let accounting_before = context.dynamic_state_accounting_for_test().unwrap();
    let audit_before = viewport_audit::snapshot();

    let outcome = viewport.prepare_custom_render(&active_metrics(2, 96, 72, 1.0));

    assert!(!outcome.front_publication_changed);
    assert_eq!(
        viewport.target_texture_id_for_test(first_surface),
        Some(first_texture)
    );
    assert!(
        viewport
            .target_texture_id_for_test(second_surface)
            .is_none()
    );
    let second_status = viewport.status_for(second_surface).unwrap();
    assert!(second_status.committed().is_none());
    assert_eq!(
        second_status.failure().unwrap().error(),
        &Viewport3DError::Context(Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::TotalDynamicObjectCapacity,
            requested: 2,
            maximum: 1,
        })
    );
    assert_eq!(
        context.dynamic_state_accounting_for_test().unwrap(),
        accounting_before
    );
    let audit_after = viewport_audit::snapshot();
    assert_eq!(
        audit_after.structural_preparations,
        audit_before.structural_preparations
    );
    assert_eq!(audit_after.dynamic_buffers, audit_before.dynamic_buffers);
    assert_eq!(
        audit_after.dynamic_bind_groups,
        audit_before.dynamic_bind_groups
    );
    assert_eq!(audit_after.dynamic_writes, audit_before.dynamic_writes);

    assert!(
        viewport
            .prepare_custom_render(&inactive_metrics(1, 96, 72))
            .front_publication_changed
    );
    let _ = renderer.gpu_resources().device.poll(wgpu::PollType::Wait);
    assert!(
        viewport
            .prepare_custom_render(&active_metrics(2, 96, 72, 1.0))
            .front_publication_changed
    );
    assert!(viewport.target_texture_id_for_test(first_surface).is_none());
    assert!(
        viewport
            .target_texture_id_for_test(second_surface)
            .is_some()
    );
    let recovered = viewport.status_for(second_surface).unwrap();
    assert_eq!(recovered.state(), Viewport3DLifecycleState::Committed);
    assert!(recovered.failure().is_none());
}

#[test]
fn viewport_slot_budget_failure_preserves_compatible_last_good_state() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_dynamic_storage_slots = 1;
    let Some((_renderer, context, view)) = setup(policy) else {
        return;
    };
    let first_snapshot = snapshot(&context, 1, [1.0, 0.2, 0.2], RasterMode::SingleSided, false);
    let first_model = model_at(&context, &first_snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        first_snapshot,
        first_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    viewport.prepare_custom_render(&active_metrics(1, 96, 72, 1.0));
    let first_texture = viewport
        .target_texture_id_for_test(surface)
        .expect("the first structural state must publish a front");

    let next_snapshot = snapshot(&context, 2, [0.2, 1.0, 0.2], RasterMode::SingleSided, false);
    let next_model = model_at(&context, &next_snapshot, 2, 0.25);
    viewport
        .set_request(
            Viewport3DViewRevision::new(2),
            view,
            next_snapshot,
            next_model,
            SampleCount3D::ONE,
        )
        .unwrap();
    let accounting_before = context.dynamic_state_accounting_for_test().unwrap();
    assert_eq!(accounting_before.dynamic_storage_slots, 1);
    assert_eq!(accounting_before.retained_model_states, 2);
    let audit_before = viewport_audit::snapshot();

    let outcome = viewport.prepare_custom_render(&active_metrics(1, 96, 72, 1.0));

    assert!(!outcome.front_publication_changed);
    assert_eq!(
        viewport.target_texture_id_for_test(surface),
        Some(first_texture)
    );
    let status = viewport.status_for(surface).unwrap();
    assert_eq!(
        status.committed().unwrap().model_revision(),
        ModelRevision::new(1)
    );
    assert_eq!(
        status.requested().unwrap().model_revision(),
        ModelRevision::new(2)
    );
    assert_eq!(
        status.failure().unwrap().error(),
        &Viewport3DError::Context(Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::DynamicStorageSlots,
            requested: 2,
            maximum: 1,
        })
    );
    assert_eq!(
        context.dynamic_state_accounting_for_test().unwrap(),
        accounting_before
    );
    let audit_after = viewport_audit::snapshot();
    assert_eq!(
        audit_after.structural_preparations,
        audit_before.structural_preparations
    );
    assert_eq!(audit_after.dynamic_buffers, audit_before.dynamic_buffers);
    assert_eq!(
        audit_after.dynamic_bind_groups,
        audit_before.dynamic_bind_groups
    );
    assert_eq!(audit_after.dynamic_writes, audit_before.dynamic_writes);
}

fn assert_initial_dynamic_accounting_budget_failure(
    policy: PolicyLimits3D,
    expected_budget: PolicyBudget3D,
) {
    let Some((_renderer, context, view)) = setup(policy) else {
        return;
    };
    let snapshot = snapshot(&context, 1, [1.0, 0.2, 0.2], RasterMode::SingleSided, false);
    let initial_model = model_at(&context, &snapshot, 1, 0.0);
    let mut viewport = Viewport3D::new(
        context.clone(),
        Viewport3DViewRevision::new(1),
        view,
        snapshot,
        initial_model,
        SampleCount3D::ONE,
    )
    .unwrap();
    let surface = SurfaceId::test_id(1);
    let audit_before = viewport_audit::snapshot();

    let outcome = viewport.prepare_custom_render(&active_metrics(1, 96, 72, 1.0));

    assert!(!outcome.front_publication_changed);
    let status = viewport.status_for(surface).unwrap();
    let Viewport3DError::Context(Context3DError::PolicyBudgetExceeded {
        budget,
        requested,
        maximum,
    }) = status.failure().unwrap().error()
    else {
        panic!("expected a typed dynamic-state policy failure");
    };
    assert_eq!(*budget, expected_budget);
    assert!(*requested > *maximum);
    assert_eq!(*maximum, 1);
    assert!(status.committed().is_none());
    assert!(viewport.target_texture_id_for_test(surface).is_none());
    let accounting = context.dynamic_state_accounting_for_test().unwrap();
    assert_eq!(accounting.dynamic_storage_bytes, 0);
    assert_eq!(accounting.dynamic_object_capacity, 0);
    assert_eq!(accounting.dynamic_storage_slots, 0);
    assert_eq!(accounting.retained_cpu_bytes, 0);
    let audit_after = viewport_audit::snapshot();
    assert_eq!(
        audit_after.structural_preparations,
        audit_before.structural_preparations
    );
    assert_eq!(audit_after.dynamic_buffers, audit_before.dynamic_buffers);
    assert_eq!(
        audit_after.dynamic_bind_groups,
        audit_before.dynamic_bind_groups
    );
    assert_eq!(audit_after.dynamic_writes, audit_before.dynamic_writes);
}

#[test]
fn viewport_aggregate_dynamic_bytes_fail_before_gpu_dynamic_resources() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_total_dynamic_storage_bytes = 1;
    assert_initial_dynamic_accounting_budget_failure(
        policy,
        PolicyBudget3D::TotalDynamicStorageBytes,
    );
}

#[test]
fn viewport_retained_cpu_staging_fails_before_gpu_dynamic_resources() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_retained_dynamic_cpu_bytes = 1;
    assert_initial_dynamic_accounting_budget_failure(
        policy,
        PolicyBudget3D::RetainedDynamicCpuBytes,
    );
}

mod flat_viewport3d_transfer_tests {
    use super::*;
    use std::num::NonZeroUsize;
    use std::sync::Mutex;

    use crate::core::app::{AppContext, AppRoot, Screen, ScreenContext, ScreenFrameContext};
    use crate::core::frame_realization::{AppFrameAttemptId, AppFrameAttempts};
    use crate::core::layout::LayoutResult;
    use crate::core::rect_authority::UpdateAuthorityGuard;
    use crate::core::widget::{LayoutContext, PaintContext, UpdateContext, WidgetDowncast};
    use crate::core::widget_tree::{NodeId, WidgetMountToken};
    use crate::three_d::transfer::FlatViewport3DTransfers;
    use crate::three_d::{
        FlatViewport3DLinkId, FlatViewport3DLinkResult, FlatViewport3DPublicationStatus,
        FlatViewport3DRetirementReason, FlatViewport3DStaleReason, FlatViewport3DTransferError,
        FlatViewport3DTransferOutcome, FlatViewport3DTransferStage, Viewport3DStatus,
    };
    use crate::utils::id::WidgetInternalId;
    use crate::widgets::{label::Label, screen_host::ScreenHost};

    #[test]
    fn pbr_unlinked_material_source_rejects_active_g1_before_mutation() {
        let mut fixture = Fixture::new(1);
        let candidate = fixture.candidate(1, 1, 0.0);
        fixture.plan(candidate);
        fixture.active_frame(0.0);
        let geometry = consumer_pbr_geometry(&fixture.context);
        let source = consumer_pbr_source(&fixture.context, &geometry, 1, true, 1);
        let before = fixture.status();
        let serial = before.requested().unwrap().request_serial();
        let key = before.committed().unwrap().target_key();
        let usage = fixture.context.resource_usage().unwrap();
        let audit = custom_render_audit::snapshot();
        let viewport = fixture
            .tree
            .node_mut(fixture.target)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<Viewport3D>()
            .unwrap();
        for _ in 0..2 {
            assert!(matches!(
                viewport.request_pbr_scene(
                    source.clone(),
                    Viewport3DViewRevision::new(1),
                    view_at(0.0)
                ),
                Err(crate::three_d::PbrSourceError3D::Association(_))
            ));
        }
        let after = fixture.status();
        assert_eq!(after.state(), before.state());
        assert_eq!(after.requested().unwrap().request_serial(), serial);
        assert_eq!(after.committed().unwrap().target_key(), key);
        assert!(
            after
                .requested()
                .unwrap()
                .snapshot()
                .same_identity(before.requested().unwrap().snapshot())
        );
        assert!(after.pbr_requested().is_none() && after.pbr_committed().is_none());
        assert_eq!(fixture.context.resource_usage().unwrap(), usage);
        assert_eq!(custom_render_audit::snapshot(), audit);
    }

    #[derive(Clone)]
    struct Candidate {
        correlation: u64,
        revision: Viewport3DViewRevision,
        view: ViewDescriptor3,
        snapshot: RenderSnapshot,
        model: ModelState,
        derive_view_from_dt: bool,
        duplicate: bool,
    }

    struct Producer {
        id: WidgetInternalId,
        link: Option<FlatViewport3DLinkId>,
        candidate: Option<Candidate>,
        dt: Option<f32>,
        published_view: Option<ViewDescriptor3>,
        admission: Option<Result<FlatViewport3DPublicationStatus, FlatViewport3DTransferError>>,
        duplicate_admission:
            Option<Result<FlatViewport3DPublicationStatus, FlatViewport3DTransferError>>,
    }

    impl Producer {
        fn new() -> Self {
            Self {
                id: WidgetInternalId::new(),
                link: None,
                candidate: None,
                dt: None,
                published_view: None,
                admission: None,
                duplicate_admission: None,
            }
        }
    }

    impl WidgetDowncast for Producer {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl Widget for Producer {
        fn id(&self) -> WidgetInternalId {
            self.id
        }
        fn layout(
            &mut self,
            _cx: &mut LayoutContext,
            constraints: Constraints,
            _children: &[NodeId],
        ) -> LayoutResult {
            LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
        }
        fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}
        fn hit_testable(&self) -> bool {
            false
        }
        fn needs_update(&self) -> bool {
            self.candidate.is_some()
        }
        fn update(&mut self, dt: f32, cx: &mut UpdateContext<'_>) {
            let Some(mut candidate) = self.candidate.take() else {
                return;
            };
            self.dt = Some(dt);
            if candidate.derive_view_from_dt {
                candidate.view = view_at(f64::from(dt));
            }
            self.published_view = Some(candidate.view);
            let link = self
                .link
                .as_ref()
                .expect("application supplies only this source's link");
            self.admission = Some(cx.publish_flat_viewport3d_request(
                link,
                candidate.correlation,
                candidate.revision,
                candidate.view,
                candidate.snapshot.clone(),
                candidate.model.clone(),
                SampleCount3D::ONE,
            ));
            if candidate.duplicate {
                self.duplicate_admission = Some(cx.publish_flat_viewport3d_request(
                    link,
                    candidate.correlation + 1,
                    candidate.revision,
                    candidate.view,
                    candidate.snapshot,
                    candidate.model,
                    SampleCount3D::ONE,
                ));
            }
        }
    }

    struct Fixture {
        renderer: WgpuRenderer,
        context: Arc<Context3D>,
        snapshot: RenderSnapshot,
        model: ModelState,
        tree: WidgetTree,
        root: NodeId,
        source: NodeId,
        target: NodeId,
        app: AppContext,
        link: FlatViewport3DLinkId,
        harness: RetainedSceneTestHarness,
        theme: Theme,
        icons: IconRegistry,
        attempts: AppFrameAttempts,
    }

    impl Fixture {
        fn new(capacity: usize) -> Self {
            let (renderer, context, _) = setup(PolicyLimits3D::conservative())
                .expect("G1 owner proof requires an actual headless GPU adapter and 3D context");
            let snapshot = snapshot(&context, 1, [0.3, 0.7, 1.0], RasterMode::SingleSided, false);
            let model = model_at(&context, &snapshot, 1, 0.0);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
            let source = tree.add_child(root, Box::new(Producer::new()), None, 0);
            let target = tree.add_child(
                root,
                Box::new(
                    Viewport3D::new(
                        context.clone(),
                        Viewport3DViewRevision::new(1),
                        view_at(0.0),
                        snapshot.clone(),
                        model.clone(),
                        SampleCount3D::ONE,
                    )
                    .unwrap(),
                ),
                None,
                0,
            );
            let theme = Theme::default();
            let mut app = AppContext::new_with_flat_viewport3d_transfer_capacity(
                theme.clone(),
                NonZeroUsize::new(capacity).unwrap(),
            )
            .unwrap();
            let source_id = tree.node(source).unwrap().id();
            let target_id = tree.node(target).unwrap().id();
            let link = app
                .admit_flat_viewport3d_link(&mut tree, source_id, target_id)
                .unwrap();
            tree.node_mut(source)
                .unwrap()
                .widget_mut()
                .as_any_mut()
                .downcast_mut::<Producer>()
                .unwrap()
                .link = Some(link.clone());
            Self {
                renderer,
                context,
                snapshot,
                model,
                tree,
                root,
                source,
                target,
                app,
                link,
                harness: RetainedSceneTestHarness::new(),
                theme,
                icons: IconRegistry::new(&[]),
                attempts: AppFrameAttempts::new(),
            }
        }

        fn candidate(&self, correlation: u64, revision: u64, x: f64) -> Candidate {
            Candidate {
                correlation,
                revision: Viewport3DViewRevision::new(revision),
                view: view_at(x),
                snapshot: self.snapshot.clone(),
                model: self.model.clone(),
                derive_view_from_dt: false,
                duplicate: false,
            }
        }

        fn producer(&self) -> &Producer {
            self.tree
                .node(self.source)
                .unwrap()
                .widget()
                .as_any()
                .downcast_ref::<Producer>()
                .unwrap()
        }

        fn plan(&mut self, candidate: Candidate) {
            let producer = self
                .tree
                .node_mut(self.source)
                .unwrap()
                .widget_mut()
                .as_any_mut()
                .downcast_mut::<Producer>()
                .unwrap();
            producer.candidate = Some(candidate);
            producer.admission = None;
            producer.duplicate_admission = None;
        }

        fn frame(&mut self, dt: f32, size: Size) -> AppFrameAttemptId {
            let attempt = self.attempts.next();
            let target = CustomRenderTargetSnapshot::new(
                SurfaceId::test_id(1),
                PhysicalExtent::new(96, 72),
                1.0,
            )
            .unwrap()
            .with_app_frame_attempt(attempt);
            self.harness.frame_with_flat_viewport3d_transfers(
                &mut self.tree,
                &mut self.app,
                self.root,
                Constraints::tight(size),
                &self.theme,
                &mut self.renderer,
                &self.icons,
                dt,
                Some(target),
                Some(attempt),
            );
            attempt
        }

        fn active_frame(&mut self, dt: f32) -> AppFrameAttemptId {
            self.frame(dt, Size::new(96.0, 72.0))
        }

        fn receipt(&mut self) -> FlatViewport3DLinkResult {
            self.app
                .flat_viewport3d_link_result(&self.link)
                .unwrap()
                .expect("publication must remain observable under its exact link")
        }

        fn take(&mut self) -> FlatViewport3DLinkResult {
            self.app
                .take_flat_viewport3d_link_result(&self.link)
                .unwrap()
                .expect("terminal receipt must be explicitly consumed")
        }

        fn status(&self) -> Viewport3DStatus {
            tree_viewport(&self.tree, self.target)
                .status_for(SurfaceId::test_id(1))
                .expect("actual frame preparation establishes this target")
                .clone()
        }

        // Supplementary mechanical lifetime tests enter the owning registry directly;
        // the canonical timed/preparation tests above and below use AppContext.
        fn mechanical_owner(&mut self) -> (FlatViewport3DTransfers, FlatViewport3DLinkId) {
            self.app.retire_flat_viewport3d_link(&self.link).unwrap();
            let mut owner = FlatViewport3DTransfers::new(NonZeroUsize::new(1).unwrap()).unwrap();
            let source = self.tree.node(self.source).unwrap().id();
            let target = self.tree.node(self.target).unwrap().id();
            let link = owner.admit(&mut self.tree, source, target).unwrap();
            (owner, link)
        }

        fn publish_mechanical(
            &self,
            owner: &mut FlatViewport3DTransfers,
            link: &FlatViewport3DLinkId,
            correlation: u64,
        ) -> WidgetMountToken {
            let source = self.tree.concrete_mount(link.source()).unwrap();
            let _update = UpdateAuthorityGuard::enter();
            assert_eq!(
                owner.publish(
                    link.source(),
                    Some(&source),
                    link,
                    correlation,
                    Viewport3DViewRevision::new(2),
                    view_at(0.25),
                    self.snapshot.clone(),
                    self.model.clone(),
                    SampleCount3D::ONE,
                ),
                Ok(FlatViewport3DPublicationStatus::AcceptedForCutoff)
            );
            source
        }
    }

    fn assert_terminal(result: &FlatViewport3DLinkResult, outcome: FlatViewport3DTransferOutcome) {
        assert_eq!(result.stage, FlatViewport3DTransferStage::Settled(outcome));
    }

    #[test]
    fn flat_viewport3d_transfer_timed_owned_publication_reaches_same_frame_preparation() {
        let mut f = Fixture::new(1);
        f.active_frame(0.01);
        let before = viewport_audit::snapshot();
        let mut candidate = f.candidate(201, 2, 0.0);
        candidate.derive_view_from_dt = true;
        f.plan(candidate);
        let dt = 1.0 / 60.0;
        let attempt = f.active_frame(dt);
        assert_eq!(f.producer().dt, Some(dt));
        assert_eq!(
            f.producer().admission,
            Some(Ok(FlatViewport3DPublicationStatus::AcceptedForCutoff))
        );
        let receipt = f.receipt();
        assert_terminal(&receipt, FlatViewport3DTransferOutcome::Transferred);
        assert_eq!(receipt.link, f.link);
        assert_eq!(
            (receipt.source, receipt.target),
            (f.link.source(), f.link.target())
        );
        assert_eq!(receipt.correlation, 201);
        assert_eq!(receipt.cutoff_frame, Some(attempt));
        let prepared = tree_viewport(&f.tree, f.target)
            .current_prepared_target()
            .unwrap();
        assert_eq!(prepared.surface_id(), SurfaceId::test_id(1));
        assert_eq!(prepared.metrics().unwrap().app_frame_attempt, Some(attempt));
        let status = prepared.status().clone();
        assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
        let requested = status.requested().unwrap();
        let committed = status.committed().unwrap();
        assert_eq!(committed.view_revision(), Viewport3DViewRevision::new(2));
        assert_eq!(committed.view(), f.producer().published_view.unwrap());
        assert_eq!(committed.view(), view_at(f64::from(dt)));
        assert_eq!(committed.request_serial(), requested.request_serial());
        assert!(committed.snapshot().same_identity(&f.snapshot));
        assert!(committed.model().same_identity(&f.model));
        let after = viewport_audit::snapshot();
        assert_eq!(after.encodes, before.encodes + 1);
        assert_eq!(after.publications, before.publications + 1);
        assert_eq!(after.dynamic_writes, before.dynamic_writes + 1);
        assert_eq!(
            after.structural_preparations,
            before.structural_preparations
        );
        assert_eq!(after.gpu_buffers, before.gpu_buffers);
        assert_eq!(after.pipelines, before.pipelines);

        // A direct equal request is still a second writer, not an allowed no-op.
        let target = f
            .tree
            .node_mut(f.target)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<Viewport3D>()
            .unwrap();
        assert_eq!(
            target.set_request(
                committed.view_revision(),
                committed.view(),
                committed.snapshot().clone(),
                committed.model().clone(),
                committed.sample_count(),
            ),
            Err(Viewport3DError::LinkedWriterExclusive)
        );
        assert_eq!(viewport_audit::snapshot(), after);
        assert_eq!(f.receipt(), receipt);
    }

    #[test]
    fn flat_viewport3d_transfer_unchanged_is_consumable_without_gpu_work() {
        let mut f = Fixture::new(1);
        f.active_frame(0.01);
        let serial = f.status().committed().unwrap().request_serial();
        let before = viewport_audit::snapshot();
        f.plan(f.candidate(301, 1, 0.0));
        let attempt = f.active_frame(0.02);
        let receipt = f.receipt();
        assert_terminal(&receipt, FlatViewport3DTransferOutcome::Unchanged);
        assert_eq!(receipt.cutoff_frame, Some(attempt));
        assert_eq!(f.status().committed().unwrap().request_serial(), serial);
        assert_eq!(viewport_audit::snapshot(), before);
        assert_eq!(f.take(), receipt);
        assert!(
            f.app
                .flat_viewport3d_link_result(&f.link)
                .unwrap()
                .is_none()
        );
        f.plan(f.candidate(302, 2, 0.2));
        f.active_frame(0.02);
        assert_terminal(&f.take(), FlatViewport3DTransferOutcome::Transferred);
    }

    #[test]
    fn flat_viewport3d_transfer_duplicate_and_unconsumed_candidate_do_not_overwrite_receipt() {
        let mut f = Fixture::new(1);
        f.active_frame(0.01);
        let mut candidate = f.candidate(401, 2, 0.2);
        candidate.duplicate = true;
        f.plan(candidate);
        f.active_frame(0.02);
        assert_eq!(
            f.producer().duplicate_admission,
            Some(Err(FlatViewport3DTransferError::CandidatePending))
        );
        let first = f.receipt();
        let before = viewport_audit::snapshot();
        f.plan(f.candidate(403, 3, 0.3));
        f.active_frame(0.03);
        assert_eq!(
            f.producer().admission,
            Some(Err(FlatViewport3DTransferError::ResultUnconsumed))
        );
        assert_eq!(f.receipt(), first);
        assert_eq!(viewport_audit::snapshot(), before);
        assert_eq!(
            f.status().committed().unwrap().view_revision(),
            Viewport3DViewRevision::new(2)
        );
    }

    #[test]
    fn flat_viewport3d_transfer_wrong_updating_mount_and_outside_update_are_refused() {
        let mut f = Fixture::new(1);
        let mut foreign = Producer::new();
        foreign.link = Some(f.link.clone());
        foreign.candidate = Some(f.candidate(501, 2, 0.2));
        let foreign_node = f.tree.add_child(f.root, Box::new(foreign), None, 0);
        f.active_frame(0.02);
        let foreign = f
            .tree
            .node(foreign_node)
            .unwrap()
            .widget()
            .as_any()
            .downcast_ref::<Producer>()
            .unwrap();
        assert_eq!(
            foreign.admission,
            Some(Err(FlatViewport3DTransferError::WrongSource))
        );
        assert!(
            f.app
                .flat_viewport3d_link_result(&f.link)
                .unwrap()
                .is_none()
        );
        let mut outside = UpdateContext::new(None);
        assert_eq!(
            outside.publish_flat_viewport3d_request(
                &f.link,
                502,
                Viewport3DViewRevision::new(2),
                view_at(0.2),
                f.snapshot.clone(),
                f.model.clone(),
                SampleCount3D::ONE,
            ),
            Err(FlatViewport3DTransferError::NotEngineUpdate)
        );
    }

    #[test]
    fn flat_viewport3d_transfer_admission_is_exclusive_bounded_and_explicitly_reusable() {
        let mut f = Fixture::new(1);
        let other_source = f.tree.add_child(f.root, Box::new(Producer::new()), None, 0);
        let source = f.tree.node(other_source).unwrap().id();
        assert_eq!(
            f.app
                .admit_flat_viewport3d_link(&mut f.tree, source, f.link.target()),
            Err(FlatViewport3DTransferError::WriterConflict)
        );
        let other_target = f.tree.add_child(
            f.root,
            Box::new(
                Viewport3D::new(
                    f.context.clone(),
                    Viewport3DViewRevision::new(1),
                    view_at(0.0),
                    f.snapshot.clone(),
                    f.model.clone(),
                    SampleCount3D::ONE,
                )
                .unwrap(),
            ),
            None,
            0,
        );
        let target = f.tree.node(other_target).unwrap().id();
        assert_eq!(
            f.app
                .admit_flat_viewport3d_link(&mut f.tree, source, target),
            Err(FlatViewport3DTransferError::CapacityExhausted)
        );
        let mut foreign_app = AppContext::new_with_flat_viewport3d_transfer_capacity(
            f.theme.clone(),
            NonZeroUsize::new(1).unwrap(),
        )
        .unwrap();
        assert_eq!(
            foreign_app.flat_viewport3d_link_result(&f.link),
            Err(FlatViewport3DTransferError::ForeignApplication)
        );
        f.app.retire_flat_viewport3d_link(&f.link).unwrap();
        let wrong_target = f.tree.node(f.root).unwrap().id();
        assert_eq!(
            f.app
                .admit_flat_viewport3d_link(&mut f.tree, source, wrong_target),
            Err(FlatViewport3DTransferError::WrongTarget)
        );
        let new_link = f
            .app
            .admit_flat_viewport3d_link(&mut f.tree, source, target)
            .unwrap();
        assert_ne!(new_link, f.link);
        assert_eq!(
            f.app.flat_viewport3d_link_result(&f.link),
            Err(FlatViewport3DTransferError::Retired)
        );
        let old_target = f
            .tree
            .node_mut(f.target)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<Viewport3D>()
            .unwrap();
        assert!(
            old_target
                .set_request(
                    Viewport3DViewRevision::new(2),
                    view_at(0.2),
                    f.snapshot.clone(),
                    f.model.clone(),
                    SampleCount3D::ONE,
                )
                .is_ok()
        );
    }

    fn replacement_settles_original(source_replaced: bool) {
        let mut f = Fixture::new(1);
        let (mut owner, link) = f.mechanical_owner();
        let original_source_mount = f.publish_mechanical(&mut owner, &link, 601);
        let node = if source_replaced { f.source } else { f.target };
        let old_id = f.tree.node(node).unwrap().id();
        let old_mount = f.tree.concrete_mount(old_id).unwrap();
        let replacement: Box<dyn Widget> = if source_replaced {
            Box::new(Producer::new())
        } else {
            Box::new(
                Viewport3D::new(
                    f.context.clone(),
                    Viewport3DViewRevision::new(1),
                    view_at(0.0),
                    f.snapshot.clone(),
                    f.model.clone(),
                    SampleCount3D::ONE,
                )
                .unwrap(),
            )
        };
        f.tree.replace_widget_only(node, replacement);
        assert_eq!(f.tree.node(node).unwrap().id(), old_id);
        assert_ne!(f.tree.concrete_mount(old_id).unwrap(), old_mount);
        assert!(!old_mount.is_live());
        if source_replaced {
            assert!(!original_source_mount.is_live());
        }
        let result = owner.result(&link).unwrap().unwrap();
        assert_eq!(result.correlation, 601);
        assert_eq!(result.link, link);
        assert_terminal(
            &result,
            FlatViewport3DTransferOutcome::Stale(if source_replaced {
                FlatViewport3DStaleReason::SourceMountEnded
            } else {
                FlatViewport3DStaleReason::TargetMountEnded
            }),
        );
        let _update = UpdateAuthorityGuard::enter();
        owner.cutoff(&mut f.tree, None);
        drop(_update);
        assert_eq!(owner.result(&link).unwrap(), Some(result.clone()));
        let successor_id = f.tree.node(node).unwrap().id();
        let (source, target) = if source_replaced {
            (successor_id, link.target())
        } else {
            (link.source(), successor_id)
        };
        assert_eq!(
            owner.admit(&mut f.tree, source, target),
            Err(FlatViewport3DTransferError::CapacityExhausted)
        );
        assert_eq!(owner.take_result(&link).unwrap(), Some(result));
        let successor = owner.admit(&mut f.tree, source, target).unwrap();
        assert_ne!(successor, link);
    }

    #[test]
    fn flat_viewport3d_transfer_source_same_tree_id_replacement_retires_concrete_lineage() {
        replacement_settles_original(true);
    }

    #[test]
    fn flat_viewport3d_transfer_target_same_type_tree_id_replacement_retires_concrete_lineage() {
        replacement_settles_original(false);
    }

    #[test]
    fn flat_viewport3d_transfer_recycled_node_and_tree_teardown_never_retarget_old_receipt() {
        let mut f = Fixture::new(1);
        let (mut owner, link) = f.mechanical_owner();
        f.publish_mechanical(&mut owner, &link, 701);
        f.tree.remove_node(f.target);
        let successor = f.tree.add_child(
            f.root,
            Box::new(
                Viewport3D::new(
                    f.context.clone(),
                    Viewport3DViewRevision::new(1),
                    view_at(0.0),
                    f.snapshot.clone(),
                    f.model.clone(),
                    SampleCount3D::ONE,
                )
                .unwrap(),
            ),
            None,
            0,
        );
        assert_eq!(
            successor, f.target,
            "this proves actual recycled arena-slot reuse"
        );
        let successor_id = f.tree.node(successor).unwrap().id();
        assert_ne!(successor_id, link.target());
        let result = owner.result(&link).unwrap().unwrap();
        assert_terminal(
            &result,
            FlatViewport3DTransferOutcome::Stale(FlatViewport3DStaleReason::TargetMountEnded),
        );
        assert_eq!(result.target, link.target());
        assert_eq!(
            owner.admit(&mut f.tree, link.source(), successor_id),
            Err(FlatViewport3DTransferError::CapacityExhausted)
        );
        f.tree.remove_node(f.root);
        assert!(f.tree.find_by_id(link.source()).is_none());
        assert!(f.tree.find_by_id(link.target()).is_none());
        drop(f.tree);
        assert_eq!(owner.result(&link).unwrap(), Some(result.clone()));
        assert_eq!(owner.take_result(&link).unwrap(), Some(result));
        assert!(!owner.has_active());
    }

    #[test]
    fn flat_viewport3d_transfer_pending_result_is_not_consumed_and_explicit_retirement_is_bounded()
    {
        let mut f = Fixture::new(1);
        let (mut owner, link) = f.mechanical_owner();
        f.publish_mechanical(&mut owner, &link, 801);
        let pending = owner.result(&link).unwrap().unwrap();
        assert_eq!(
            pending.stage,
            FlatViewport3DTransferStage::AcceptedForCutoff
        );
        assert_eq!(pending.cutoff_frame, None);
        assert_eq!(owner.take_result(&link).unwrap(), None);
        owner.retire(&link).unwrap();
        let terminal = owner.result(&link).unwrap().unwrap();
        assert_terminal(
            &terminal,
            FlatViewport3DTransferOutcome::Retired(FlatViewport3DRetirementReason::Explicit),
        );
        assert_eq!(terminal.correlation, pending.correlation);
        assert_eq!(
            owner.admit(&mut f.tree, link.source(), link.target()),
            Err(FlatViewport3DTransferError::CapacityExhausted)
        );
        assert_eq!(owner.take_result(&link).unwrap(), Some(terminal));
        let successor = owner
            .admit(&mut f.tree, link.source(), link.target())
            .unwrap();
        assert_ne!(successor, link);
    }

    #[test]
    fn flat_viewport3d_transfer_shutdown_settles_pending_and_preserves_existing_terminal() {
        let mut f = Fixture::new(1);
        let (mut owner, link) = f.mechanical_owner();
        f.publish_mechanical(&mut owner, &link, 901);
        owner.shutdown();
        let terminal = owner.result(&link).unwrap().unwrap();
        assert_terminal(
            &terminal,
            FlatViewport3DTransferOutcome::Retired(
                FlatViewport3DRetirementReason::ApplicationShutdown,
            ),
        );
        assert_eq!(terminal.correlation, 901);
        owner.shutdown();
        assert_eq!(owner.result(&link).unwrap(), Some(terminal.clone()));
        assert_eq!(
            owner.admit(&mut f.tree, link.source(), link.target()),
            Err(FlatViewport3DTransferError::ApplicationShutdown)
        );
        let mount = f.tree.concrete_mount(link.source()).unwrap();
        assert_eq!(
            owner.publish(
                link.source(),
                Some(&mount),
                &link,
                902,
                Viewport3DViewRevision::new(3),
                view_at(0.3),
                f.snapshot.clone(),
                f.model.clone(),
                SampleCount3D::ONE,
            ),
            Err(FlatViewport3DTransferError::ApplicationShutdown)
        );
        assert_eq!(owner.take_result(&link).unwrap(), Some(terminal));

        let mut g = Fixture::new(1);
        let (mut other, other_link) = g.mechanical_owner();
        g.publish_mechanical(&mut other, &other_link, 903);
        let _update = UpdateAuthorityGuard::enter();
        other.cutoff(&mut g.tree, None);
        drop(_update);
        let transferred = other.result(&other_link).unwrap().unwrap();
        assert_terminal(&transferred, FlatViewport3DTransferOutcome::Transferred);
        other.shutdown();
        assert_eq!(other.result(&other_link).unwrap(), Some(transferred));
    }

    #[test]
    fn flat_viewport3d_transfer_known_setter_error_is_rejected_without_false_commit() {
        let mut f = Fixture::new(1);
        f.active_frame(0.01);
        let old = f.status().committed().unwrap().clone();
        let before = viewport_audit::snapshot();
        f.plan(f.candidate(1001, 1, 0.5));
        f.active_frame(0.02);
        assert_eq!(
            f.producer().admission,
            Some(Ok(FlatViewport3DPublicationStatus::AcceptedForCutoff))
        );
        assert_terminal(
            &f.receipt(),
            FlatViewport3DTransferOutcome::Rejected(Viewport3DError::ReusedViewRevision {
                revision: Viewport3DViewRevision::new(1),
            }),
        );
        let status = f.status();
        assert_eq!(
            status.committed().unwrap().request_serial(),
            old.request_serial()
        );
        assert_eq!(status.committed().unwrap().view(), old.view());
        assert_eq!(viewport_audit::snapshot(), before);
    }

    #[test]
    fn flat_viewport3d_transfer_inactive_target_and_last_good_are_distinct_from_transfer() {
        let mut f = Fixture::new(1);
        let before = viewport_audit::snapshot();
        f.plan(f.candidate(1101, 2, 0.2));
        f.frame(0.02, Size::new(0.0, 0.0));
        assert_terminal(&f.receipt(), FlatViewport3DTransferOutcome::Transferred);
        let status = f.status();
        assert_eq!(status.state(), Viewport3DLifecycleState::Inactive);
        assert!(status.committed().is_none());
        assert_eq!(viewport_audit::snapshot().encodes, before.encodes);
        assert_eq!(viewport_audit::snapshot().publications, before.publications);

        let mut g = Fixture::new(1);
        g.active_frame(0.01);
        let original = g.status().committed().unwrap().clone();
        let texture = tree_viewport(&g.tree, g.target)
            .target_texture_id_for_test(SurfaceId::test_id(1))
            .unwrap();
        let mut candidate = g.candidate(1102, 2, 0.2);
        candidate.model = model_at(&g.context, &g.snapshot, 2, 1.0e300);
        let before = viewport_audit::snapshot();
        g.plan(candidate);
        g.active_frame(0.02);
        assert_terminal(&g.receipt(), FlatViewport3DTransferOutcome::Transferred);
        let status = g.status();
        assert_eq!(status.state(), Viewport3DLifecycleState::FailedWithLastGood);
        assert_eq!(
            status.requested().unwrap().view_revision(),
            Viewport3DViewRevision::new(2)
        );
        let old = status.committed().unwrap();
        assert_eq!(old.request_serial(), original.request_serial());
        assert_eq!(old.view_revision(), original.view_revision());
        assert!(old.model().same_identity(original.model()));
        assert!(status.failure().is_some());
        assert_eq!(
            tree_viewport(&g.tree, g.target).target_texture_id_for_test(SurfaceId::test_id(1)),
            Some(texture)
        );
        let after = viewport_audit::snapshot();
        assert_eq!(after.encodes, before.encodes);
        assert_eq!(after.publications, before.publications);
        assert_eq!(after.dynamic_writes, before.dynamic_writes);
    }

    struct MountedScreen {
        stub: ScreenHost,
        context: Arc<Context3D>,
        snapshot: RenderSnapshot,
        model: ModelState,
        binding: Arc<Mutex<Option<(NodeId, NodeId, FlatViewport3DLinkId)>>>,
        dropped: Arc<AtomicBool>,
    }

    impl Drop for MountedScreen {
        fn drop(&mut self) {
            self.dropped.store(true, Ordering::SeqCst);
        }
    }

    impl Screen for MountedScreen {
        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            let root = cx.mount_child(Box::new(ScreenHost::new()));
            let mut producer = Producer::new();
            producer.candidate = Some(Candidate {
                correlation: 1201,
                revision: Viewport3DViewRevision::new(2),
                view: view_at(0.25),
                snapshot: self.snapshot.clone(),
                model: self.model.clone(),
                derive_view_from_dt: false,
                duplicate: false,
            });
            let source = cx.tree.add_child(root, Box::new(producer), None, 0);
            let target = cx.tree.add_child(
                root,
                Box::new(
                    Viewport3D::new(
                        self.context.clone(),
                        Viewport3DViewRevision::new(1),
                        view_at(0.0),
                        self.snapshot.clone(),
                        self.model.clone(),
                        SampleCount3D::ONE,
                    )
                    .unwrap(),
                ),
                None,
                0,
            );
            let source_id = cx.tree.node(source).unwrap().id();
            let target_id = cx.tree.node(target).unwrap().id();
            let link = cx
                .app
                .admit_flat_viewport3d_link(cx.tree, source_id, target_id)
                .unwrap();
            cx.tree
                .node_mut(source)
                .unwrap()
                .widget_mut()
                .as_any_mut()
                .downcast_mut::<Producer>()
                .unwrap()
                .link = Some(link.clone());
            *self.binding.lock().unwrap() = Some((source, target, link));
            &mut self.stub
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
    }

    struct SuccessorScreen {
        stub: ScreenHost,
        link: FlatViewport3DLinkId,
        observed: Arc<Mutex<Option<FlatViewport3DLinkResult>>>,
    }

    impl Screen for SuccessorScreen {
        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            cx.mount_child(Box::new(ScreenHost::new()));
            &mut self.stub
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            *self.observed.lock().unwrap() =
                cx.app.flat_viewport3d_link_result(&self.link).unwrap();
        }
    }

    #[test]
    fn flat_viewport3d_transfer_app_receipt_survives_origin_screen_and_both_mounts() {
        let (mut renderer, context, _) = setup(PolicyLimits3D::conservative())
            .expect("G1 Screen lifetime proof requires an actual GPU adapter");
        let snapshot = snapshot(&context, 1, [0.4, 0.6, 0.8], RasterMode::SingleSided, false);
        let model = model_at(&context, &snapshot, 1, 0.0);
        let theme = Theme::default();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let app = AppContext::new_with_flat_viewport3d_transfer_capacity(
            theme.clone(),
            NonZeroUsize::new(1).unwrap(),
        )
        .unwrap();
        let mut app_root = AppRoot::new(app, root);
        let binding = Arc::new(Mutex::new(None));
        let dropped = Arc::new(AtomicBool::new(false));
        app_root.push_screen(Box::new(MountedScreen {
            stub: ScreenHost::new(),
            context,
            snapshot,
            model,
            binding: binding.clone(),
            dropped: dropped.clone(),
        }));
        app_root.rebuild_active_view(&mut tree);
        let (_, _, link) = binding.lock().unwrap().clone().unwrap();
        let mut harness = RetainedSceneTestHarness::new();
        let icons = IconRegistry::new(&[]);
        let mut attempts = AppFrameAttempts::new();
        let attempt = attempts.next();
        let target = CustomRenderTargetSnapshot::new(
            SurfaceId::test_id(1),
            PhysicalExtent::new(96, 72),
            1.0,
        )
        .unwrap()
        .with_app_frame_attempt(attempt);
        harness.frame_with_flat_viewport3d_transfers(
            &mut tree,
            &mut app_root.context,
            root,
            Constraints::tight(Size::new(96.0, 72.0)),
            &theme,
            &mut renderer,
            &icons,
            0.02,
            Some(target),
            Some(attempt),
        );
        let receipt = app_root
            .context
            .flat_viewport3d_link_result(&link)
            .unwrap()
            .unwrap();
        assert_terminal(&receipt, FlatViewport3DTransferOutcome::Transferred);
        let observed = Arc::new(Mutex::new(None));
        drop(app_root.replace_screen(Box::new(SuccessorScreen {
            stub: ScreenHost::new(),
            link: link.clone(),
            observed: observed.clone(),
        })));
        assert!(dropped.load(Ordering::SeqCst));
        app_root.rebuild_active_view(&mut tree);
        assert!(tree.find_by_id(link.source()).is_none());
        assert!(tree.find_by_id(link.target()).is_none());
        app_root.flush_pending_actions_all(&mut tree);
        assert_eq!(*observed.lock().unwrap(), Some(receipt.clone()));
        assert_eq!(
            app_root
                .context
                .take_flat_viewport3d_link_result(&link)
                .unwrap(),
            Some(receipt)
        );
    }

    #[test]
    fn material_writer_linked_refusal_precedes_source_validation_and_mutation() {
        let mut f = Fixture::new(1);
        f.active_frame(0.01);
        let original = f.status().committed().unwrap().clone();
        let mut material = PbrMaterialSource3D::defaults(91003, 1);
        material.emissive_rgb = [1.0; 3];
        let source = r024_source(
            &f.context,
            super::super::three_d_geometry::r024_vertices(),
            material,
            1,
            false,
            r024_identity(),
            2,
        );
        let invalid = Arc::new(MaterialSceneSource3D {
            snapshot: source.snapshot.clone(),
            model: source.model.clone(),
            hdr: crate::three_d::hdr::HdrSource3D {
                exposure_ev: 17.0,
                ..source.hdr.clone()
            },
            samples: 1,
            direct: None,
            indirect: None,
            observe: false,
        });
        let before = viewport_audit::snapshot();
        let custom_before = custom_render_audit::snapshot();
        for source in [source.clone(), source, invalid] {
            let viewport = f
                .tree
                .node_mut(f.target)
                .unwrap()
                .widget_mut()
                .as_any_mut()
                .downcast_mut::<Viewport3D>()
                .unwrap();
            assert_eq!(
                viewport.set_material_source(source, original.view_revision(), original.view()),
                Err(crate::three_d::pbr::PbrError3D::Association(
                    "private material source requires an unlinked ordinary flat viewport",
                ))
            );
        }
        assert_eq!(
            f.status().committed().unwrap().request_serial(),
            original.request_serial()
        );
        assert!(f.status().requested_material().is_none());
        assert_eq!(viewport_audit::snapshot(), before);
        assert_eq!(custom_render_audit::snapshot(), custom_before);
        f.plan(f.candidate(91003, 2, 0.1));
        f.active_frame(0.02);
        assert_terminal(&f.receipt(), FlatViewport3DTransferOutcome::Transferred);
        assert_eq!(
            f.status().committed().unwrap().view_revision(),
            Viewport3DViewRevision::new(2)
        );
    }

    #[test]
    fn flat_viewport3d_transfer_disabled_and_zero_link_two_d_frames_have_no_three_d_work() {
        let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
            .expect("zero-link canonical-frame proof requires a headless adapter");
        let theme = Theme::default();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let panel = tree.add_child(root, Box::new(Panel::new(root)), None, 0);
        let label = tree.add_child(panel, Box::new(Label::new("ordinary 2D")), None, 0);
        tree.node_mut(panel)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<Panel>()
            .unwrap()
            .child = label;
        let source = tree.node(label).unwrap().id();
        let target = tree.node(panel).unwrap().id();
        let mut disabled = AppContext::new(theme.clone());
        assert_eq!(
            disabled.admit_flat_viewport3d_link(&mut tree, source, target),
            Err(FlatViewport3DTransferError::Disabled)
        );
        let mut enabled = AppContext::new_with_flat_viewport3d_transfer_capacity(
            theme.clone(),
            NonZeroUsize::new(1).unwrap(),
        )
        .unwrap();
        let before = viewport_audit::snapshot();
        let custom_before = custom_render_audit::snapshot();
        let icons = IconRegistry::new(&[]);
        let mut harness = RetainedSceneTestHarness::new();
        let mut attempts = AppFrameAttempts::new();
        for app in [&mut disabled, &mut enabled] {
            let attempt = attempts.next();
            harness.frame_with_flat_viewport3d_transfers(
                &mut tree,
                app,
                root,
                Constraints::tight(Size::new(96.0, 72.0)),
                &theme,
                &mut renderer,
                &icons,
                0.02,
                None,
                Some(attempt),
            );
            assert_eq!(
                viewport_audit::snapshot(),
                before,
                "disabled and configured-but-unlinked 2D work must allocate no Context3D/resources"
            );
            assert_eq!(custom_render_audit::snapshot(), custom_before);
        }
        assert_eq!(tree.custom_render_participant_count_for_test(), 0);
    }
}
