use crate::renderer::wgpu_renderer::WgpuRenderer;
use crate::three_d::pbr::{PbrGeometrySource3D, PbrUnitDirection3D, PbrVertexSource3D};
use crate::three_d::{
    CANONICAL_COLOR_OFFSET, CANONICAL_NORMAL_OFFSET, CANONICAL_POSITION_OFFSET,
    CANONICAL_UV_OFFSET, CANONICAL_VERTEX_STRIDE, CanonicalGeometryBytes, CanonicalIndexFormat,
    Context3D, Context3DError, GeometryIndices, GeometrySemantics, GeometrySourceDescriptor,
    LinearVertexColorRgba8, LocalPoint3, LocalVector3, PolicyBudget3D, PolicyLimits3D,
    TextureCoordinate2,
};

fn point(x: f32, y: f32, z: f32) -> LocalPoint3 {
    LocalPoint3::try_new(x, y, z).unwrap()
}

pub(super) fn r024_vertices() -> Vec<PbrVertexSource3D> {
    [[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [0.0, 1.0, 0.0]]
        .into_iter()
        .zip([[0.0, 1.0], [1.0, 1.0], [0.5, 0.0]])
        .map(|(p, uv)| PbrVertexSource3D {
            position: point(p[0], p[1], p[2]),
            normal: PbrUnitDirection3D::try_new([0.0, 0.0, 1.0]).unwrap(),
            uv0: Some(TextureCoordinate2::try_new(uv[0], uv[1]).unwrap()),
            color: None,
            tangent: Some((PbrUnitDirection3D::try_new([1.0, 0.0, 0.0]).unwrap(), 1.0)),
        })
        .collect()
}

#[test]
fn r024_source52_pack_offsets_cones_uv_and_sign_are_distinct_from_legacy36() {
    use crate::three_d::pbr::{PbrMaterialSource3D, PbrRole3D, PbrRoleBinding3D};
    let source = PbrGeometrySource3D::try_new(r024_vertices(), GeometryIndices::Unindexed).unwrap();
    let packed = source.pack().unwrap();
    let b = bytemuck::cast_slice::<_, u8>(&packed);
    assert_eq!(b.len(), 156);
    assert_eq!(f32_at(b, 12), 0.0);
    assert_eq!(f32_at(b, 20), 1.0);
    assert_eq!(f32_at(b, 24), 0.0);
    assert_eq!(&b[32..36], &[255; 4]);
    assert_eq!(f32_at(b, 36), 1.0);
    assert_eq!(f32_at(b, 48), 1.0);
    let mut v = r024_vertices();
    v[0].normal = PbrUnitDirection3D::try_new([1.0, 0.0, 0.0]).unwrap();
    assert!(PbrGeometrySource3D::try_new(v, GeometryIndices::Unindexed).is_err());
    let context =
        Context3D::new_cpu_only_for_test(PolicyLimits3D::conservative(), u64::MAX).unwrap();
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
    let mut m = PbrMaterialSource3D::defaults(1, 1);
    m.roles[PbrRole3D::Normal as usize] = Some(PbrRoleBinding3D::V1 {
        texture: texture.handle().clone(),
        sampler: sampler.handle().clone(),
    });
    source.validate_roles(&m).unwrap();
    let mut v = r024_vertices();
    v[1].tangent.as_mut().unwrap().1 = -1.0;
    assert!(
        PbrGeometrySource3D::try_new(v, GeometryIndices::Unindexed)
            .unwrap()
            .validate_roles(&m)
            .is_err()
    );
    let mut v = r024_vertices();
    for x in &mut v {
        x.uv0 = Some(TextureCoordinate2::try_new(0.0, 0.0).unwrap());
    }
    assert!(
        PbrGeometrySource3D::try_new(v, GeometryIndices::Unindexed)
            .unwrap()
            .validate_roles(&m)
            .is_err()
    );
    let mut v = r024_vertices();
    for x in &mut v {
        x.uv0 = None;
        x.tangent = None;
    }
    let no_map = PbrGeometrySource3D::try_new(v, GeometryIndices::Unindexed).unwrap();
    no_map
        .validate_roles(&PbrMaterialSource3D::defaults(2, 1))
        .unwrap();
    assert!(no_map.validate_roles(&m).is_err());
    assert!(PbrUnitDirection3D::try_new([0.0, 0.0, 0.5]).is_err());
    assert!(PbrUnitDirection3D::try_new([f64::NAN, 0.0, 1.0]).is_err());
    assert_eq!(CANONICAL_VERTEX_STRIDE, 36);
}

fn vector(x: f32, y: f32, z: f32) -> LocalVector3 {
    LocalVector3::try_new(x, y, z).unwrap()
}

#[test]
fn r025_direct_deindex_keeps_original_triangle_faces_and_d0_primary52() {
    let positions = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, -0.5],
    ];
    let vertices = positions
        .into_iter()
        .map(|p| PbrVertexSource3D {
            position: point(p[0], p[1], p[2]),
            normal: PbrUnitDirection3D::try_new([0.0, 0.0, 1.0]).unwrap(),
            uv0: None,
            color: None,
            tangent: None,
        })
        .collect();
    let source =
        PbrGeometrySource3D::try_new(vertices, GeometryIndices::from_u16(vec![0, 1, 2, 1, 0, 3]))
            .unwrap();
    let before = source.pack().unwrap();
    let (primary, faces) = source.pack_direct().unwrap();
    assert_eq!(before.len(), 4);
    assert_eq!(primary.len(), 6);
    assert_eq!(faces.len(), 6);
    for (i, src) in [0, 1, 2, 1, 0, 3].into_iter().enumerate() {
        assert_eq!(
            bytemuck::bytes_of(&primary[i]),
            bytemuck::bytes_of(&before[src])
        );
    }
    assert_eq!(faces[0].0, [0.0, 0.0, 1.0]);
    assert_eq!(faces[0].0, faces[1].0);
    assert_eq!(faces[1].0, faces[2].0);
    assert_eq!(faces[3].0, faces[4].0);
    assert_eq!(faces[4].0, faces[5].0);
    assert_ne!(faces[0].0, faces[3].0);
    assert!((faces[3].0[1] + 0.5 / 1.25f32.sqrt()).abs() < 1e-7);
    assert!((faces[3].0[2] - 1.0 / 1.25f32.sqrt()).abs() < 1e-7);
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&source.pack().unwrap()),
        bytemuck::cast_slice::<_, u8>(&before)
    );
    assert_eq!(bytemuck::cast_slice::<_, u8>(&primary).len(), 6 * 52);
    assert_eq!(bytemuck::cast_slice::<_, u8>(&faces).len(), 6 * 12);
    assert_eq!(CANONICAL_VERTEX_STRIDE, 36);
}

fn positions() -> Vec<LocalPoint3> {
    vec![
        point(1.25, -2.5, 3.75),
        point(-4.0, 5.5, -6.25),
        point(7.0, 8.5, 9.25),
    ]
}

fn indexed_u16(offset: f32) -> GeometrySourceDescriptor {
    GeometrySourceDescriptor::try_new(
        vec![
            point(offset, 0.0, 0.0),
            point(offset + 1.0, 0.0, 0.0),
            point(offset, 1.0, 0.0),
        ],
        None,
        None,
        None,
        GeometryIndices::from_u16(vec![0, 1, 2]),
    )
    .unwrap()
}

fn f32_at(bytes: &[u8], offset: u64) -> f32 {
    let offset = usize::try_from(offset).unwrap();
    f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

#[test]
fn canonical_vertex_packing_is_byte_exact_at_every_fixed_offset() {
    let descriptor = GeometrySourceDescriptor::try_new(
        positions(),
        Some(vec![vector(0.0, 2.0, 0.0); 3]),
        Some(vec![TextureCoordinate2::try_new(0.25, 0.75).unwrap(); 3]),
        Some(vec![
            LinearVertexColorRgba8::from_linear_unorm8(1, 2, 3, 4),
            LinearVertexColorRgba8::from_linear_unorm8(5, 6, 7, 8),
            LinearVertexColorRgba8::from_linear_unorm8(9, 10, 11, 12),
        ]),
        GeometryIndices::Unindexed,
    )
    .unwrap();
    let packed = CanonicalGeometryBytes::pack(&descriptor).unwrap();
    let bytes = packed.vertex_bytes();

    assert_eq!(CANONICAL_POSITION_OFFSET, 0);
    assert_eq!(CANONICAL_NORMAL_OFFSET, 12);
    assert_eq!(CANONICAL_UV_OFFSET, 24);
    assert_eq!(CANONICAL_COLOR_OFFSET, 32);
    assert_eq!(CANONICAL_VERTEX_STRIDE, 36);
    assert_eq!(bytes.len(), 3 * 36);
    assert_eq!(f32_at(bytes, CANONICAL_POSITION_OFFSET), 1.25);
    assert_eq!(f32_at(bytes, CANONICAL_POSITION_OFFSET + 4), -2.5);
    assert_eq!(f32_at(bytes, CANONICAL_POSITION_OFFSET + 8), 3.75);
    assert_eq!(f32_at(bytes, CANONICAL_NORMAL_OFFSET), 0.0);
    assert_eq!(f32_at(bytes, CANONICAL_NORMAL_OFFSET + 4), 1.0);
    assert_eq!(f32_at(bytes, CANONICAL_NORMAL_OFFSET + 8), 0.0);
    assert_eq!(f32_at(bytes, CANONICAL_UV_OFFSET), 0.25);
    assert_eq!(f32_at(bytes, CANONICAL_UV_OFFSET + 4), 0.75);
    assert_eq!(
        &bytes[usize::try_from(CANONICAL_COLOR_OFFSET).unwrap()..36],
        &[1, 2, 3, 4]
    );
    assert_eq!(packed.vertex_count(), 3);
    assert_eq!(packed.index_count(), 0);
    assert_eq!(packed.index_format(), CanonicalIndexFormat::Unindexed);
    assert!(
        descriptor
            .semantics()
            .contains(GeometrySemantics::new(true, true, true))
    );
}

#[test]
fn canonical_vertex_packing_materializes_exact_optional_defaults() {
    let descriptor = GeometrySourceDescriptor::try_new(
        positions(),
        None,
        None,
        None,
        GeometryIndices::Unindexed,
    )
    .unwrap();
    let packed = CanonicalGeometryBytes::pack(&descriptor).unwrap();
    let bytes = packed.vertex_bytes();

    for vertex in 0..3_u64 {
        let base = vertex * CANONICAL_VERTEX_STRIDE;
        assert_eq!(f32_at(bytes, base + CANONICAL_NORMAL_OFFSET), 0.0);
        assert_eq!(f32_at(bytes, base + CANONICAL_NORMAL_OFFSET + 4), 0.0);
        assert_eq!(f32_at(bytes, base + CANONICAL_NORMAL_OFFSET + 8), 1.0);
        assert_eq!(f32_at(bytes, base + CANONICAL_UV_OFFSET), 0.0);
        assert_eq!(f32_at(bytes, base + CANONICAL_UV_OFFSET + 4), 0.0);
        let color = usize::try_from(base + CANONICAL_COLOR_OFFSET).unwrap();
        assert_eq!(&bytes[color..color + 4], &[255, 255, 255, 255]);
    }
    assert_eq!(descriptor.semantics(), GeometrySemantics::NONE);
}

#[test]
fn canonical_index_packing_distinguishes_unindexed_u16_and_u32_exactly() {
    let unindexed = GeometrySourceDescriptor::try_new(
        positions(),
        None,
        None,
        None,
        GeometryIndices::Unindexed,
    )
    .unwrap();
    let packed_unindexed = CanonicalGeometryBytes::pack(&unindexed).unwrap();
    assert_eq!(
        packed_unindexed.index_format(),
        CanonicalIndexFormat::Unindexed
    );
    assert!(packed_unindexed.index_bytes().is_empty());
    assert_eq!(packed_unindexed.index_buffer_size(), 0);
    assert_eq!(packed_unindexed.upload_bytes().unwrap(), 108);
    assert_eq!(packed_unindexed.gpu_resident_bytes().unwrap(), 108);

    let indexed_u16 = GeometrySourceDescriptor::try_new(
        positions(),
        None,
        None,
        None,
        GeometryIndices::from_u16(vec![2, 0, 1]),
    )
    .unwrap();
    let packed_u16 = CanonicalGeometryBytes::pack(&indexed_u16).unwrap();
    assert_eq!(packed_u16.index_format(), CanonicalIndexFormat::Uint16);
    assert_eq!(packed_u16.index_bytes(), &[2, 0, 0, 0, 1, 0]);
    assert_eq!(packed_u16.index_count(), 3);
    assert_eq!(packed_u16.index_buffer_size(), 8);
    assert_eq!(packed_u16.upload_bytes().unwrap(), 114);
    assert_eq!(packed_u16.gpu_resident_bytes().unwrap(), 116);

    let indexed_u32 = GeometrySourceDescriptor::try_new(
        positions(),
        None,
        None,
        None,
        GeometryIndices::from_u32(vec![2, 0, 1]),
    )
    .unwrap();
    let packed_u32 = CanonicalGeometryBytes::pack(&indexed_u32).unwrap();
    assert_eq!(packed_u32.index_format(), CanonicalIndexFormat::Uint32);
    assert_eq!(
        packed_u32.index_bytes(),
        &[2, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]
    );
    assert_eq!(packed_u32.index_count(), 3);
    assert_eq!(packed_u32.index_buffer_size(), 12);
    assert_eq!(packed_u32.upload_bytes().unwrap(), 120);
    assert_eq!(packed_u32.gpu_resident_bytes().unwrap(), 120);
}

#[test]
fn gpu_materialization_is_lazy_device_bound_and_reuses_one_generation() {
    let Some(renderer) = pollster::block_on(WgpuRenderer::new_headless()) else {
        return;
    };
    let gpu = renderer.gpu_resources();
    let context = Context3D::new(gpu.clone()).unwrap();
    assert_eq!(context.geometry_materialization_count_for_test(), 0);
    assert_eq!(context.gpu_resident_geometry_bytes_for_test(), 0);

    let geometry = context.register_geometry(indexed_u16(0.0)).unwrap();
    let handle = geometry.handle().clone();
    assert_eq!(context.geometry_materialization_count_for_test(), 0);
    assert_eq!(context.resource_usage().unwrap().resident_geometry_bytes, 0);

    let first = context.materialize_geometry_for_test(&handle, 114).unwrap();
    assert_eq!(first.handle(), &handle);
    assert_eq!(first.vertex_buffer_size(), 108);
    assert_eq!(first.index_buffer_size(), Some(8));
    assert_eq!(first.vertex_count(), 3);
    assert_eq!(first.index_count(), 3);
    assert_eq!(first.index_format(), CanonicalIndexFormat::Uint16);
    assert_eq!(first.upload_bytes(), 114);
    assert_eq!(first.resident_bytes(), 116);
    assert!(first.matches_device(&gpu));
    assert_eq!(context.geometry_materialization_count_for_test(), 1);
    assert_eq!(
        context.resource_usage().unwrap().resident_geometry_bytes,
        116
    );

    let reused = context.materialize_geometry_for_test(&handle, 0).unwrap();
    assert!(first.same_buffers(&reused));
    assert_eq!(context.geometry_materialization_count_for_test(), 1);
    assert_eq!(context.gpu_resident_geometry_bytes_for_test(), 116);

    let second_geometry = context.register_geometry(indexed_u16(2.0)).unwrap();
    let third_geometry = context.register_geometry(indexed_u16(4.0)).unwrap();
    let mut preparation_budget = context.preparation_upload_budget_for_test(114);
    let cached_without_charge = context
        .materialize_geometry_with_budget_for_test(&handle, &mut preparation_budget)
        .unwrap();
    assert!(first.same_buffers(&cached_without_charge));
    assert_eq!(preparation_budget.remaining_bytes(), 114);
    context
        .materialize_geometry_with_budget_for_test(
            second_geometry.handle(),
            &mut preparation_budget,
        )
        .unwrap();
    assert_eq!(preparation_budget.remaining_bytes(), 0);
    assert_eq!(
        context
            .materialize_geometry_with_budget_for_test(
                third_geometry.handle(),
                &mut preparation_budget,
            )
            .unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::UploadBytesPerFrame,
            requested: 114,
            maximum: 0,
        }
    );
    assert_eq!(preparation_budget.remaining_bytes(), 0);
    assert_eq!(context.geometry_materialization_count_for_test(), 2);
}

#[test]
fn pre_wgpu_budget_rejections_publish_nothing_and_allow_retry() {
    let Some(renderer) = pollster::block_on(WgpuRenderer::new_headless()) else {
        return;
    };
    let gpu = renderer.gpu_resources();

    let mut mesh_policy = PolicyLimits3D::conservative();
    mesh_policy.max_mesh_bytes = 114;
    let mesh_context = Context3D::with_policy(gpu.clone(), mesh_policy).unwrap();
    let mesh_geometry = mesh_context.register_geometry(indexed_u16(0.0)).unwrap();
    assert_eq!(
        mesh_context
            .materialize_geometry_for_test(mesh_geometry.handle(), 114)
            .unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::MeshBytes,
            requested: 116,
            maximum: 114,
        }
    );
    assert_eq!(mesh_context.geometry_materialization_count_for_test(), 0);
    assert_eq!(mesh_context.gpu_resident_geometry_bytes_for_test(), 0);
    assert_eq!(
        mesh_context
            .lease_geometry(mesh_geometry.handle())
            .unwrap()
            .handle(),
        mesh_geometry.handle()
    );

    let upload_context = Context3D::new(gpu.clone()).unwrap();
    let upload_geometry = upload_context.register_geometry(indexed_u16(0.0)).unwrap();
    let upload_handle = upload_geometry.handle().clone();
    assert_eq!(
        upload_context
            .materialize_geometry_for_test(&upload_handle, 113)
            .unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::UploadBytesPerFrame,
            requested: 114,
            maximum: 113,
        }
    );
    assert_eq!(upload_context.geometry_materialization_count_for_test(), 0);
    assert_eq!(upload_context.gpu_resident_geometry_bytes_for_test(), 0);
    assert_eq!(
        upload_context
            .lease_geometry(&upload_handle)
            .unwrap()
            .descriptor(),
        upload_geometry.descriptor()
    );
    let retried = upload_context
        .materialize_geometry_for_test(&upload_handle, 114)
        .unwrap();
    assert_eq!(retried.resident_bytes(), 116);
    assert_eq!(upload_context.geometry_materialization_count_for_test(), 1);

    let mut resident_policy = PolicyLimits3D::conservative();
    resident_policy.max_resident_geometry_bytes = 116;
    let resident_context = Context3D::with_policy(gpu.clone(), resident_policy).unwrap();
    let first = resident_context
        .register_geometry(indexed_u16(0.0))
        .unwrap();
    let first_handle = first.handle().clone();
    let second = resident_context
        .register_geometry(indexed_u16(2.0))
        .unwrap();
    let second_handle = second.handle().clone();
    let first_gpu = resident_context
        .materialize_geometry_for_test(&first_handle, 114)
        .unwrap();
    assert_eq!(
        resident_context
            .materialize_geometry_for_test(&second_handle, 114)
            .unwrap_err(),
        Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::ResidentGeometryBytes,
            requested: 232,
            maximum: 116,
        }
    );
    assert_eq!(
        resident_context.geometry_materialization_count_for_test(),
        1
    );
    assert_eq!(resident_context.gpu_resident_geometry_bytes_for_test(), 116);
    assert_eq!(
        resident_context
            .lease_geometry(&second_handle)
            .unwrap()
            .handle(),
        &second_handle
    );

    assert!(
        !resident_context
            .evict_unleased_geometry_cache_for_test(&first_handle)
            .unwrap()
    );
    drop(first_gpu);
    assert!(
        !resident_context
            .evict_unleased_geometry_cache_for_test(&first_handle)
            .unwrap()
    );
    drop(first);
    assert!(
        resident_context
            .evict_unleased_geometry_cache_for_test(&first_handle)
            .unwrap()
    );
    assert_eq!(resident_context.gpu_resident_geometry_bytes_for_test(), 0);
    let second_gpu = resident_context
        .materialize_geometry_for_test(&second_handle, 114)
        .unwrap();
    assert_eq!(second_gpu.resident_bytes(), 116);
    assert_eq!(
        resident_context.geometry_materialization_count_for_test(),
        2
    );
    resident_context.retire_geometry(&second_handle).unwrap();
    assert_eq!(resident_context.gpu_resident_geometry_bytes_for_test(), 116);
    drop(second_gpu);
    assert_eq!(resident_context.gpu_resident_geometry_bytes_for_test(), 116);
    drop(second);
    assert_eq!(resident_context.gpu_resident_geometry_bytes_for_test(), 0);
}

#[test]
fn replacement_and_typed_handle_errors_never_alias_or_touch_the_wrong_cache() {
    let Some(renderer) = pollster::block_on(WgpuRenderer::new_headless()) else {
        return;
    };
    let gpu = renderer.gpu_resources();
    let first_context = Context3D::new(gpu.clone()).unwrap();
    let second_context = Context3D::new(gpu.clone()).unwrap();

    let old = first_context.register_geometry(indexed_u16(0.0)).unwrap();
    let old_handle = old.handle().clone();
    let old_gpu = first_context
        .materialize_geometry_for_test(&old_handle, 114)
        .unwrap();
    assert_eq!(
        second_context
            .materialize_geometry_for_test(&old_handle, 114)
            .unwrap_err(),
        Context3DError::ContextMismatch
    );
    assert_eq!(second_context.geometry_materialization_count_for_test(), 0);

    let appearance = first_context
        .register_appearance(
            crate::three_d::AppearanceSourceDescriptor::try_new(
                "appearance",
                GeometrySemantics::NONE,
            )
            .unwrap(),
        )
        .unwrap();
    let wrong_kind = Context3D::wrong_kind_geometry_handle_for_test(appearance.handle());
    assert_eq!(
        first_context
            .materialize_geometry_for_test(&wrong_kind, 114)
            .unwrap_err(),
        Context3DError::WrongResourceKind {
            expected: crate::three_d::ResourceKind3D::Geometry,
            actual: crate::three_d::ResourceKind3D::Appearance,
        }
    );
    assert_eq!(first_context.geometry_materialization_count_for_test(), 1);

    let new = first_context
        .replace_geometry(&old_handle, indexed_u16(2.0))
        .unwrap();
    let new_handle = new.handle().clone();
    let new_gpu = first_context
        .materialize_geometry_for_test(&new_handle, 114)
        .unwrap();
    assert!(!old_gpu.same_buffers(&new_gpu));
    assert_eq!(old_gpu.handle().generation(), 1);
    assert_eq!(new_gpu.handle().generation(), 2);
    assert_eq!(first_context.gpu_resident_geometry_bytes_for_test(), 232);
    assert_eq!(
        first_context
            .materialize_geometry_for_test(&old_handle, 114)
            .unwrap_err(),
        Context3DError::StaleGeneration {
            slot: old_handle.slot(),
            requested: 1,
            live: Some(2),
        }
    );
    assert_eq!(first_context.geometry_materialization_count_for_test(), 2);

    drop(old);
    assert_eq!(first_context.gpu_resident_geometry_bytes_for_test(), 232);
    drop(old_gpu);
    assert_eq!(first_context.gpu_resident_geometry_bytes_for_test(), 116);

    let isolated = second_context.register_geometry(indexed_u16(0.0)).unwrap();
    let mut foreign_budget = first_context.preparation_upload_budget_for_test(114);
    assert_eq!(
        second_context
            .materialize_geometry_with_budget_for_test(isolated.handle(), &mut foreign_budget,)
            .unwrap_err(),
        Context3DError::ContextMismatch
    );
    assert_eq!(second_context.geometry_materialization_count_for_test(), 0);
    assert_eq!(foreign_budget.remaining_bytes(), 114);
    let isolated_gpu = second_context
        .materialize_geometry_for_test(isolated.handle(), 114)
        .unwrap();
    assert!(isolated_gpu.matches_device(&gpu));
    assert!(!new_gpu.same_buffers(&isolated_gpu));
}
