use crate::renderer::wgpu_renderer::WgpuRenderer;
use crate::three_d::{
    Appearance3DError, AppearanceSourceDescriptor, CANONICAL_VERTEX_STRIDE, Context3D,
    Context3DError, DEFAULT_LINEAR_VERTEX_COLOR, DeviceLimits3D, Geometry3DError, GeometryIndices,
    GeometrySemantics, GeometrySourceDescriptor, HardLimit3D, LimitProfile3D,
    LinearVertexColorRgba8, LocalPoint3, LocalVector3, PolicyBudget3D, PolicyLimits3D,
    ResourceKind3D, Sampler3D, SamplerAddressMode, SamplerFilterMode, Texture3D, Texture3DError,
    TextureCoordinate2, TextureFormat3D,
};

fn local_point(x: f32, y: f32, z: f32) -> LocalPoint3 {
    LocalPoint3::try_new(x, y, z).unwrap()
}

fn local_vector(x: f32, y: f32, z: f32) -> LocalVector3 {
    LocalVector3::try_new(x, y, z).unwrap()
}

fn triangle(offset: f32) -> GeometrySourceDescriptor {
    GeometrySourceDescriptor::try_new(
        vec![
            local_point(offset, 0.0, 0.0),
            local_point(offset + 1.0, 0.0, 0.0),
            local_point(offset, 1.0, 0.0),
        ],
        None,
        None,
        None,
        GeometryIndices::Unindexed,
    )
    .unwrap()
}

fn appearance(source: &str) -> AppearanceSourceDescriptor {
    AppearanceSourceDescriptor::try_new(source, GeometrySemantics::NONE).unwrap()
}

fn cpu_context(policy: PolicyLimits3D, generation_ceiling: u64) -> Context3D {
    Context3D::new_cpu_only_for_test(policy, generation_ceiling).unwrap()
}

#[test]
fn geometry_source_is_canonical_checked_and_keeps_semantic_presence() {
    let descriptor = GeometrySourceDescriptor::try_new(
        vec![
            local_point(0.0, 0.0, 0.0),
            local_point(1.0, 0.0, 0.0),
            local_point(0.0, 1.0, 0.0),
        ],
        Some(vec![local_vector(0.0, 0.0, 2.0); 3]),
        Some(vec![
            TextureCoordinate2::try_new(0.0, 0.0).unwrap(),
            TextureCoordinate2::try_new(1.0, 0.0).unwrap(),
            TextureCoordinate2::try_new(0.0, 1.0).unwrap(),
        ]),
        Some(vec![
            LinearVertexColorRgba8::from_linear_unorm8(255, 0, 0, 255),
            LinearVertexColorRgba8::from_linear_unorm8(0, 255, 0, 255),
            LinearVertexColorRgba8::from_linear_unorm8(0, 0, 255, 255),
        ]),
        GeometryIndices::from_u16(vec![0, 1, 2]),
    )
    .unwrap();

    assert_eq!(descriptor.vertex_count(), 3);
    assert_eq!(descriptor.index_count(), 3);
    assert_eq!(
        descriptor.canonical_vertex_bytes(),
        3 * CANONICAL_VERTEX_STRIDE
    );
    assert_eq!(descriptor.canonical_index_bytes(), 6);
    assert_eq!(descriptor.canonical_total_bytes(), 114);
    assert_eq!(
        descriptor.normals().unwrap()[0],
        local_vector(0.0, 0.0, 1.0)
    );
    assert!(
        descriptor
            .semantics()
            .contains(GeometrySemantics::new(true, true, true))
    );
    assert_eq!(descriptor.uvs().unwrap()[2].v(), 1.0);
    assert_eq!(descriptor.colors().unwrap()[1].to_array(), [0, 255, 0, 255]);
    assert_eq!(DEFAULT_LINEAR_VERTEX_COLOR.to_array(), [255, 255, 255, 255]);
}

#[test]
fn geometry_source_rejects_every_invalid_cpu_boundary() {
    assert_eq!(
        GeometrySourceDescriptor::try_new(Vec::new(), None, None, None, GeometryIndices::Unindexed,),
        Err(Geometry3DError::EmptyGeometry)
    );
    assert_eq!(
        GeometrySourceDescriptor::try_new(
            vec![local_point(0.0, 0.0, 0.0); 3],
            Some(vec![local_vector(0.0, 0.0, 1.0); 2]),
            None,
            None,
            GeometryIndices::Unindexed,
        ),
        Err(Geometry3DError::SemanticLengthMismatch {
            semantic: "normal",
            positions: 3,
            actual: 2,
        })
    );
    assert_eq!(
        GeometrySourceDescriptor::try_new(
            vec![local_point(0.0, 0.0, 0.0); 3],
            Some(vec![local_vector(0.0, 0.0, 0.0); 3]),
            None,
            None,
            GeometryIndices::Unindexed,
        ),
        Err(Geometry3DError::InvalidNormal { vertex: 0 })
    );
    assert_eq!(
        TextureCoordinate2::try_new(f32::NAN, 0.0),
        Err(Geometry3DError::NonFiniteTextureCoordinate)
    );
    assert_eq!(
        GeometrySourceDescriptor::try_new(
            vec![local_point(0.0, 0.0, 0.0); 4],
            None,
            None,
            None,
            GeometryIndices::Unindexed,
        ),
        Err(Geometry3DError::InvalidTriangleListCount { count: 4 })
    );
    assert_eq!(
        GeometrySourceDescriptor::try_new(
            vec![local_point(0.0, 0.0, 0.0); 3],
            None,
            None,
            None,
            GeometryIndices::from_u32(vec![0, 1, 3]),
        ),
        Err(Geometry3DError::IndexOutOfRange {
            element: 2,
            index: 3,
            vertices: 3,
        })
    );
}

#[test]
fn appearance_source_registration_is_metadata_retention_not_shader_admission() {
    assert_eq!(
        AppearanceSourceDescriptor::try_new("  ", GeometrySemantics::NONE),
        Err(Appearance3DError::EmptySource)
    );
    let descriptor = AppearanceSourceDescriptor::try_new(
        "this is intentionally not admitted WGSL",
        GeometrySemantics::new(true, false, true),
    )
    .unwrap();
    assert_eq!(
        descriptor.source(),
        "this is intentionally not admitted WGSL"
    );
    assert_eq!(descriptor.source_byte_len(), 39);
    assert!(descriptor.required_semantics().has_normal());
    assert!(descriptor.required_semantics().has_color());
}

#[test]
fn context_identity_is_private_isolated_and_bound_to_exact_gpu_arcs() {
    let Some(renderer) = pollster::block_on(WgpuRenderer::new_headless()) else {
        return;
    };
    let gpu = renderer.gpu_resources();
    let registrations_before = gpu.pending_registrations.lock().unwrap().len();
    let unregistrations_before = gpu.pending_unregistrations.lock().unwrap().len();

    let first = Context3D::new(gpu.clone()).unwrap();
    let first_clone = first.clone();
    let isolated_sibling = Context3D::new(gpu.clone()).unwrap();

    assert!(first.same_resource_family(&first_clone));
    assert!(!first.same_resource_family(&isolated_sibling));
    assert!(first.matches_gpu_resources(&gpu));
    assert!(isolated_sibling.matches_gpu_resources(&gpu));
    assert_eq!(first.surface_format(), gpu.format);
    assert_eq!(first.limits().profile, LimitProfile3D::Conservative);
    assert!(first.limits().policy.max_mesh_bytes <= first.limits().hard.max_buffer_size);
    assert!(
        first.limits().policy.max_target_dimension_2d
            <= first.limits().hard.max_texture_dimension_2d
    );
    assert_eq!(
        gpu.pending_registrations.lock().unwrap().len(),
        registrations_before
    );
    assert_eq!(
        gpu.pending_unregistrations.lock().unwrap().len(),
        unregistrations_before
    );
    assert_eq!(first.resource_usage().unwrap().retained_generations, 0);
}

#[test]
fn every_context_limit_is_finite_nonzero_and_custom_hard_limits_fail_distinctly() {
    let context = cpu_context(PolicyLimits3D::conservative(), u64::MAX);
    assert_eq!(context.limits().profile, LimitProfile3D::Custom);
    assert!(context.limits().policy.max_live_views > 0);
    assert!(context.limits().policy.max_active_target_pixels > 0);
    assert!(context.limits().policy.max_resource_slots > 0);
    assert!(context.limits().policy.max_retained_generations > 0);
    assert!(context.limits().policy.max_cache_residency_bytes > 0);

    let mut invalid = PolicyLimits3D::conservative();
    invalid.max_resource_slots = 0;
    assert_eq!(
        Context3D::new_cpu_only_for_test(invalid, u64::MAX).unwrap_err(),
        Context3DError::InvalidConfiguration {
            field: "max_resource_slots",
        }
    );

    let hard = context.limits().hard;
    let mut above_hard = PolicyLimits3D::conservative();
    above_hard.max_mesh_bytes = hard.max_buffer_size + 1;
    assert_eq!(
        Context3D::new_cpu_only_for_test(above_hard, u64::MAX).unwrap_err(),
        Context3DError::HardDeviceLimitExceeded {
            limit: HardLimit3D::BufferSize,
            requested: hard.max_buffer_size + 1,
            maximum: hard.max_buffer_size,
        }
    );
}

#[test]
fn typed_handles_reject_cross_context_wrong_kind_and_missing_slot() {
    let first = cpu_context(PolicyLimits3D::conservative(), u64::MAX);
    let second = cpu_context(PolicyLimits3D::conservative(), u64::MAX);
    let geometry = first.register_geometry(triangle(0.0)).unwrap();
    let appearance = first
        .register_appearance(appearance("appearance source"))
        .unwrap();

    assert_eq!(
        second.lease_geometry(geometry.handle()).unwrap_err(),
        Context3DError::ContextMismatch
    );
    let wrong_kind = Context3D::wrong_kind_geometry_handle_for_test(appearance.handle());
    assert_eq!(
        first.lease_geometry(&wrong_kind).unwrap_err(),
        Context3DError::WrongResourceKind {
            expected: ResourceKind3D::Geometry,
            actual: ResourceKind3D::Appearance,
        }
    );
    let missing = Context3D::geometry_handle_with_slot_for_test(geometry.handle(), u32::MAX);
    assert_eq!(
        first.lease_geometry(&missing).unwrap_err(),
        Context3DError::SlotOutOfRange { slot: u32::MAX }
    );
}

#[test]
fn texture_and_sampler_descriptors_are_exact_immutable_cpu_values() {
    assert_eq!(
        Texture3D::try_new(0, 1, TextureFormat3D::Rgba8Unorm, Vec::new()),
        Err(Texture3DError::EmptyExtent {
            width: 0,
            height: 1,
        })
    );
    assert_eq!(
        Texture3D::try_new(2, 1, TextureFormat3D::Rgba8UnormSrgb, vec![0; 7]),
        Err(Texture3DError::TexelByteLengthMismatch {
            expected: 8,
            actual: 7,
        })
    );
    let texture = Texture3D::try_new(2, 1, TextureFormat3D::Rgba8UnormSrgb, vec![1; 8]).unwrap();
    assert_eq!((texture.width(), texture.height()), (2, 1));
    assert_eq!(texture.format(), TextureFormat3D::Rgba8UnormSrgb);
    assert_eq!(texture.texel_byte_len(), 8);
    assert_eq!(texture.texels(), &[1; 8]);

    let sampler = Sampler3D::new(
        SamplerAddressMode::Repeat,
        SamplerAddressMode::MirrorRepeat,
        SamplerFilterMode::Nearest,
        SamplerFilterMode::Linear,
    );
    assert_eq!(sampler.address_mode_u(), SamplerAddressMode::Repeat);
    assert_eq!(sampler.address_mode_v(), SamplerAddressMode::MirrorRepeat);
    assert_eq!(sampler.mag_filter(), SamplerFilterMode::Nearest);
    assert_eq!(sampler.min_filter(), SamplerFilterMode::Linear);
    assert_eq!(Sampler3D::default(), Sampler3D::LINEAR_CLAMP);
}

#[test]
fn texture_sampler_handles_enforce_context_kind_generation_and_finite_source_budgets() {
    let context = cpu_context(PolicyLimits3D::conservative(), u64::MAX);
    let other = cpu_context(PolicyLimits3D::conservative(), u64::MAX);
    let texture = context
        .register_texture(
            Texture3D::try_new(1, 1, TextureFormat3D::Rgba8Unorm, vec![255, 0, 0, 255]).unwrap(),
        )
        .unwrap();
    let sampler = context.register_sampler(Sampler3D::LINEAR_CLAMP).unwrap();

    assert_eq!(
        other.lease_texture(texture.handle()).unwrap_err(),
        Context3DError::ContextMismatch
    );
    assert_eq!(
        context
            .lease_texture(&Context3D::wrong_kind_texture_handle_for_test(
                sampler.handle()
            ))
            .unwrap_err(),
        Context3DError::WrongResourceKind {
            expected: ResourceKind3D::Texture,
            actual: ResourceKind3D::Sampler,
        }
    );
    assert_eq!(
        context
            .lease_sampler(&Context3D::wrong_kind_sampler_handle_for_test(
                texture.handle()
            ))
            .unwrap_err(),
        Context3DError::WrongResourceKind {
            expected: ResourceKind3D::Sampler,
            actual: ResourceKind3D::Texture,
        }
    );

    let texture_handle = texture.handle().clone();
    let replacement = context
        .replace_texture(
            &texture_handle,
            Texture3D::try_new(1, 1, TextureFormat3D::Rgba8Unorm, vec![0, 0, 255, 255]).unwrap(),
        )
        .unwrap();
    assert_eq!(replacement.handle().generation(), 2);
    assert_eq!(
        context.lease_texture(&texture_handle).unwrap_err(),
        Context3DError::StaleGeneration {
            slot: texture_handle.slot(),
            requested: 1,
            live: Some(2),
        }
    );

    let mut dimension_policy = PolicyLimits3D::conservative();
    dimension_policy.max_texture_dimension_2d = 1;
    let dimension_context = cpu_context(dimension_policy, u64::MAX);
    assert_eq!(
        dimension_context
            .register_texture(
                Texture3D::try_new(2, 1, TextureFormat3D::Rgba8Unorm, vec![0; 8],).unwrap()
            )
            .unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::TextureDimension2D,
            requested: 2,
            maximum: 1,
        }
    );

    let mut byte_policy = PolicyLimits3D::conservative();
    byte_policy.max_texture_bytes = 3;
    let byte_context = cpu_context(byte_policy, u64::MAX);
    assert_eq!(
        byte_context
            .register_texture(
                Texture3D::try_new(1, 1, TextureFormat3D::Rgba8Unorm, vec![0; 4],).unwrap()
            )
            .unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::TextureBytes,
            requested: 4,
            maximum: 3,
        }
    );
}

#[test]
fn pending_request_and_publication_budgets_reserve_and_release_transactionally() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_pending_requests = 1;
    policy.max_pending_publications = 1;
    let context = cpu_context(policy, u64::MAX);

    let request = context.reserve_pending_request().unwrap();
    assert_eq!(context.resource_usage().unwrap().pending_requests, 1);
    let request_error = match context.reserve_pending_request() {
        Ok(_) => panic!("second pending request reservation exceeded its finite budget"),
        Err(error) => error,
    };
    assert_eq!(
        request_error,
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::PendingRequests,
            requested: 2,
            maximum: 1,
        }
    );
    assert_eq!(context.resource_usage().unwrap().pending_requests, 1);

    let publication = context.reserve_pending_publication().unwrap();
    assert_eq!(context.resource_usage().unwrap().pending_publications, 1);
    let publication_error = match context.reserve_pending_publication() {
        Ok(_) => panic!("second pending publication reservation exceeded its finite budget"),
        Err(error) => error,
    };
    assert_eq!(
        publication_error,
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::PendingPublications,
            requested: 2,
            maximum: 1,
        }
    );
    assert_eq!(context.resource_usage().unwrap().pending_publications, 1);

    drop(publication);
    drop(request);
    let usage = context.resource_usage().unwrap();
    assert_eq!(usage.pending_requests, 0);
    assert_eq!(usage.pending_publications, 0);
}

#[test]
fn replacement_is_immutable_and_old_generation_remains_only_through_its_lease() {
    let context = cpu_context(PolicyLimits3D::conservative(), u64::MAX);
    let first = context.register_geometry(triangle(0.0)).unwrap();
    let first_handle = first.handle().clone();
    let second = context
        .replace_geometry(&first_handle, triangle(10.0))
        .unwrap();

    assert_eq!(first.handle().slot(), second.handle().slot());
    assert_eq!(first.handle().generation(), 1);
    assert_eq!(second.handle().generation(), 2);
    assert_eq!(
        first.descriptor().positions()[0],
        local_point(0.0, 0.0, 0.0)
    );
    assert_eq!(
        second.descriptor().positions()[0],
        local_point(10.0, 0.0, 0.0)
    );
    assert_eq!(
        context.lease_geometry(&first_handle).unwrap_err(),
        Context3DError::StaleGeneration {
            slot: first_handle.slot(),
            requested: 1,
            live: Some(2),
        }
    );
    assert_eq!(context.resource_usage().unwrap().retained_generations, 2);
    drop(first);
    assert_eq!(context.resource_usage().unwrap().retained_generations, 1);
}

#[test]
fn retirement_blocks_reuse_until_final_lease_then_reuses_with_next_generation() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_resource_slots = 1;
    let context = cpu_context(policy, u64::MAX);
    let first = context.register_geometry(triangle(0.0)).unwrap();
    let first_handle = first.handle().clone();
    context.retire_geometry(&first_handle).unwrap();

    assert_eq!(
        context.lease_geometry(&first_handle).unwrap_err(),
        Context3DError::FreedSlot {
            slot: 0,
            generation: 1,
        }
    );
    assert_eq!(
        context.register_geometry(triangle(1.0)).unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::ResourceSlots,
            requested: 2,
            maximum: 1,
        }
    );
    drop(first);

    let second = context.register_geometry(triangle(2.0)).unwrap();
    assert_eq!(second.handle().slot(), 0);
    assert_eq!(second.handle().generation(), 2);
    assert_eq!(
        context.lease_geometry(&first_handle).unwrap_err(),
        Context3DError::StaleGeneration {
            slot: 0,
            requested: 1,
            live: Some(2),
        }
    );
}

#[test]
fn non_wrapping_generation_exhaustion_permanently_removes_the_slot() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_resource_slots = 1;
    let context = cpu_context(policy, 2);

    let first = context.register_geometry(triangle(0.0)).unwrap();
    let first_handle = first.handle().clone();
    context.retire_geometry(&first_handle).unwrap();
    drop(first);

    let second = context.register_geometry(triangle(1.0)).unwrap();
    assert_eq!(second.handle().generation(), 2);
    let second_handle = second.handle().clone();
    context.retire_geometry(&second_handle).unwrap();
    drop(second);

    assert_eq!(
        context.register_geometry(triangle(2.0)).unwrap_err(),
        Context3DError::GenerationExhausted { slot: 0 }
    );
    assert_eq!(context.resource_usage().unwrap().live_resource_slots, 0);
}

#[test]
fn replacement_generation_budget_tracks_explicit_leases_and_is_atomic() {
    let mut retained_policy = PolicyLimits3D::conservative();
    retained_policy.max_retained_generations = 1;
    let retained_context = cpu_context(retained_policy, u64::MAX);
    let first = retained_context.register_geometry(triangle(0.0)).unwrap();
    let first_handle = first.handle().clone();
    let second_lease = retained_context.lease_geometry(&first_handle).unwrap();

    assert_eq!(
        retained_context
            .replace_geometry(&first_handle, triangle(1.0))
            .unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::RetainedGenerations,
            requested: 2,
            maximum: 1,
        }
    );
    assert_eq!(
        retained_context
            .resource_usage()
            .unwrap()
            .retained_generations,
        1
    );
    assert_eq!(
        retained_context
            .lease_geometry(&first_handle)
            .unwrap()
            .descriptor()
            .positions()[0],
        local_point(0.0, 0.0, 0.0)
    );

    drop(second_lease);
    assert_eq!(
        retained_context
            .replace_geometry(&first_handle, triangle(2.0))
            .unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::RetainedGenerations,
            requested: 2,
            maximum: 1,
        }
    );
    drop(first);
    let replacement = retained_context
        .replace_geometry(&first_handle, triangle(3.0))
        .unwrap();
    assert_eq!(replacement.handle().generation(), 2);
    assert_eq!(
        replacement.descriptor().positions()[0],
        local_point(3.0, 0.0, 0.0)
    );
    assert_eq!(
        retained_context
            .resource_usage()
            .unwrap()
            .retained_generations,
        1
    );
}

#[test]
fn replacement_cache_budget_tracks_explicit_leases_and_is_atomic() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_cache_residency_bytes = 108;
    let context = cpu_context(policy, u64::MAX);
    let first = context.register_geometry(triangle(0.0)).unwrap();
    let first_handle = first.handle().clone();
    let second_lease = context.lease_geometry(&first_handle).unwrap();

    assert_eq!(
        context
            .replace_geometry(&first_handle, triangle(1.0))
            .unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::CacheResidencyBytes,
            requested: 216,
            maximum: 108,
        }
    );
    assert_eq!(
        context
            .lease_geometry(&first_handle)
            .unwrap()
            .descriptor()
            .positions()[0],
        local_point(0.0, 0.0, 0.0)
    );
    drop(second_lease);
    assert_eq!(
        context
            .replace_geometry(&first_handle, triangle(2.0))
            .unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::CacheResidencyBytes,
            requested: 216,
            maximum: 108,
        }
    );
    drop(first);
    let replacement = context
        .replace_geometry(&first_handle, triangle(3.0))
        .unwrap();
    assert_eq!(replacement.handle().generation(), 2);
    assert_eq!(
        context
            .resource_usage()
            .unwrap()
            .retained_cpu_descriptor_bytes,
        108
    );
}

#[test]
fn cpu_geometry_generations_do_not_claim_gpu_residency() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_resident_geometry_bytes = 1;
    let context = cpu_context(policy, u64::MAX);
    let first = context.register_geometry(triangle(0.0)).unwrap();
    let first_handle = first.handle().clone();
    drop(first);
    let replacement = context
        .replace_geometry(&first_handle, triangle(1.0))
        .unwrap();
    assert_eq!(replacement.handle().generation(), 2);
    assert_eq!(context.resource_usage().unwrap().resident_geometry_bytes, 0);
}

#[test]
fn resource_payload_budgets_fail_without_partial_commit() {
    let mut mesh_policy = PolicyLimits3D::conservative();
    mesh_policy.max_mesh_bytes = 100;
    let mesh_context = cpu_context(mesh_policy, u64::MAX);
    assert_eq!(
        mesh_context.register_geometry(triangle(0.0)).unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::MeshBytes,
            requested: 108,
            maximum: 100,
        }
    );
    assert_eq!(
        mesh_context.resource_usage().unwrap().retained_generations,
        0
    );

    let mut appearance_policy = PolicyLimits3D::conservative();
    appearance_policy.max_appearance_source_bytes = 4;
    let appearance_context = cpu_context(appearance_policy, u64::MAX);
    assert_eq!(
        appearance_context
            .register_appearance(appearance("12345"))
            .unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::AppearanceSourceBytes,
            requested: 5,
            maximum: 4,
        }
    );
}

#[test]
fn registration_distinguishes_hard_buffer_ceiling_from_policy_budgets() {
    let mut hard = DeviceLimits3D::baseline_for_test();
    hard.max_buffer_size = 100;
    let mut policy = PolicyLimits3D::conservative();
    policy.max_mesh_bytes = 100;
    policy.max_vertices_per_mesh = 2;
    policy.max_indices_per_mesh = 2;
    let context = Context3D::new_cpu_only_with_hard_for_test(policy, hard, u64::MAX).unwrap();

    assert_eq!(
        context.register_geometry(triangle(0.0)).unwrap_err(),
        Context3DError::HardDeviceLimitExceeded {
            limit: HardLimit3D::BufferSize,
            requested: 108,
            maximum: 100,
        }
    );
    assert_eq!(context.resource_usage().unwrap().retained_generations, 0);
}

#[test]
fn each_live_registry_budget_is_checked_and_failure_is_atomic() {
    let mut vertex_policy = PolicyLimits3D::conservative();
    vertex_policy.max_vertices_per_mesh = 2;
    let vertex_context = cpu_context(vertex_policy, u64::MAX);
    assert_eq!(
        vertex_context.register_geometry(triangle(0.0)).unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::MeshVertices,
            requested: 3,
            maximum: 2,
        }
    );

    let indexed = GeometrySourceDescriptor::try_new(
        vec![
            local_point(0.0, 0.0, 0.0),
            local_point(1.0, 0.0, 0.0),
            local_point(0.0, 1.0, 0.0),
        ],
        None,
        None,
        None,
        GeometryIndices::from_u16(vec![0, 1, 2]),
    )
    .unwrap();
    let mut index_policy = PolicyLimits3D::conservative();
    index_policy.max_indices_per_mesh = 2;
    let index_context = cpu_context(index_policy, u64::MAX);
    assert_eq!(
        index_context.register_geometry(indexed).unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::MeshIndices,
            requested: 3,
            maximum: 2,
        }
    );

    let mut descriptor_cache_policy = PolicyLimits3D::conservative();
    descriptor_cache_policy.max_cache_residency_bytes = 150;
    let descriptor_cache_context = cpu_context(descriptor_cache_policy, u64::MAX);
    let retained_descriptor = descriptor_cache_context
        .register_geometry(triangle(0.0))
        .unwrap();
    assert_eq!(
        descriptor_cache_context
            .register_geometry(triangle(1.0))
            .unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::CacheResidencyBytes,
            requested: 216,
            maximum: 150,
        }
    );
    assert_eq!(
        descriptor_cache_context
            .resource_usage()
            .unwrap()
            .retained_cpu_descriptor_bytes,
        108
    );
    drop(retained_descriptor);

    let mut count_policy = PolicyLimits3D::conservative();
    count_policy.max_registered_appearances = 1;
    let count_context = cpu_context(count_policy, u64::MAX);
    let registered = count_context.register_appearance(appearance("a")).unwrap();
    assert_eq!(
        count_context
            .register_appearance(appearance("b"))
            .unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::RegisteredAppearances,
            requested: 2,
            maximum: 1,
        }
    );
    assert_eq!(
        count_context
            .resource_usage()
            .unwrap()
            .registered_appearances,
        1
    );
    drop(registered);

    let mut cache_policy = PolicyLimits3D::conservative();
    cache_policy.max_cache_residency_bytes = 110;
    let cache_context = cpu_context(cache_policy, u64::MAX);
    let geometry = cache_context.register_geometry(triangle(0.0)).unwrap();
    assert_eq!(
        cache_context
            .register_appearance(appearance("12345"))
            .unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::CacheResidencyBytes,
            requested: 113,
            maximum: 110,
        }
    );
    assert_eq!(
        cache_context
            .resource_usage()
            .unwrap()
            .retained_cpu_descriptor_bytes,
        108
    );
    drop(geometry);
}

#[test]
fn registered_appearance_budget_counts_only_current_lookup_generations() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_registered_appearances = 1;
    let context = cpu_context(policy, u64::MAX);
    let first = context.register_appearance(appearance("a")).unwrap();
    let first_handle = first.handle().clone();

    let second = context
        .replace_appearance(&first_handle, appearance("bb"))
        .unwrap();
    let second_handle = second.handle().clone();
    let usage = context.resource_usage().unwrap();
    assert_eq!(usage.registered_appearances, 1);
    assert_eq!(usage.retained_generations, 2);
    assert_eq!(usage.retained_appearance_source_bytes, 3);

    context.retire_appearance(&second_handle).unwrap();
    let retiring_usage = context.resource_usage().unwrap();
    assert_eq!(retiring_usage.registered_appearances, 0);
    assert_eq!(retiring_usage.retained_generations, 2);
    assert_eq!(retiring_usage.retained_appearance_source_bytes, 3);

    let third = context.register_appearance(appearance("ccc")).unwrap();
    let renewed_usage = context.resource_usage().unwrap();
    assert_eq!(renewed_usage.registered_appearances, 1);
    assert_eq!(renewed_usage.retained_generations, 3);
    assert_eq!(renewed_usage.retained_appearance_source_bytes, 6);

    drop(first);
    drop(second);
    drop(third);
}
