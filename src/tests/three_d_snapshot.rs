use std::sync::Arc;

use crate::three_d::{
    AppearanceMode, AppearanceSourceDescriptor, Context3D, Context3DError, DrawPacketDescriptor,
    GeometryIndices, GeometrySemantics, GeometrySourceDescriptor, LocalPoint3, ModelPlacement3,
    ModelRevision, Orientation3, PolicyBudget3D, PolicyLimits3D, PositiveScale3, RasterMode,
    RenderSnapshot3DError, RenderSnapshotChange, RenderSnapshotDescriptor, ResourceKind3D,
    WorldPoint3,
};

fn context_with_policy(policy: PolicyLimits3D) -> Context3D {
    Context3D::new_cpu_only_for_test(policy, u64::MAX).unwrap()
}

fn triangle(offset: f32, with_normal: bool) -> GeometrySourceDescriptor {
    let positions = vec![
        LocalPoint3::try_new(offset, 0.0, 0.0).unwrap(),
        LocalPoint3::try_new(offset + 1.0, 0.0, 0.0).unwrap(),
        LocalPoint3::try_new(offset, 1.0, 0.0).unwrap(),
    ];
    let normals = with_normal.then(|| {
        vec![crate::three_d::LocalVector3::try_new(0.0, 0.0, 1.0).unwrap(); positions.len()]
    });
    GeometrySourceDescriptor::try_new(positions, normals, None, None, GeometryIndices::Unindexed)
        .unwrap()
}

fn appearance(
    required_semantics: GeometrySemantics,
    mode: AppearanceMode,
) -> AppearanceSourceDescriptor {
    AppearanceSourceDescriptor::try_new_with_mode("snapshot source", required_semantics, mode)
        .unwrap()
}

fn placement(x: f64) -> ModelPlacement3 {
    ModelPlacement3::try_new(
        WorldPoint3::try_new(x, 0.0, 0.0).unwrap(),
        Orientation3::identity(),
        PositiveScale3::one(),
    )
    .unwrap()
}

fn packet(
    geometry: &crate::three_d::GeometryHandle,
    appearance: &crate::three_d::AppearanceHandle,
    placement_x: f64,
    raster_mode: RasterMode,
    stable_ordinal: u64,
) -> DrawPacketDescriptor {
    DrawPacketDescriptor::new(
        geometry.clone(),
        appearance.clone(),
        placement(placement_x),
        raster_mode,
        stable_ordinal,
    )
}

#[test]
fn snapshot_admission_is_cpu_only_immutable_and_preserves_packet_order() {
    let context = context_with_policy(PolicyLimits3D::conservative());
    let geometry = context.register_geometry(triangle(0.0, false)).unwrap();
    let opaque = context
        .register_appearance(appearance(GeometrySemantics::NONE, AppearanceMode::Opaque))
        .unwrap();
    let masked = context
        .register_appearance(appearance(
            GeometrySemantics::NONE,
            AppearanceMode::AlphaMask,
        ))
        .unwrap();
    let shared_packets: Arc<[DrawPacketDescriptor]> = vec![
        packet(
            geometry.handle(),
            opaque.handle(),
            3.0,
            RasterMode::SingleSided,
            9,
        ),
        packet(
            geometry.handle(),
            masked.handle(),
            1.0,
            RasterMode::DoubleSided,
            2,
        ),
        packet(
            geometry.handle(),
            opaque.handle(),
            2.0,
            RasterMode::SingleSided,
            7,
        ),
    ]
    .into();
    let descriptor =
        RenderSnapshotDescriptor::from_shared(ModelRevision::new(41), shared_packets.clone());

    let snapshot = context.admit_render_snapshot(descriptor).unwrap();

    assert_eq!(snapshot.model_revision(), ModelRevision::new(41));
    assert_eq!(
        snapshot
            .draw_packets()
            .iter()
            .map(DrawPacketDescriptor::stable_ordinal)
            .collect::<Vec<_>>(),
        vec![9, 2, 7]
    );
    assert!(snapshot.draw_packets()[0].raster_mode().culls_back_faces());
    assert!(!snapshot.draw_packets()[1].raster_mode().culls_back_faces());
    assert_eq!(
        snapshot.committed_packets()[1].appearance_mode(),
        AppearanceMode::AlphaMask
    );
    assert_eq!(Arc::strong_count(&shared_packets), 2);
    assert_eq!(context.geometry_materialization_count_for_test(), 0);
    assert_eq!(context.admitted_shader_module_count_for_test(), 0);
}

#[test]
fn snapshot_leases_keep_exact_generations_stable_through_replacement_and_retirement() {
    let context = context_with_policy(PolicyLimits3D::conservative());
    let geometry = context.register_geometry(triangle(0.0, false)).unwrap();
    let geometry_handle = geometry.handle().clone();
    let appearance_lease = context
        .register_appearance(appearance(GeometrySemantics::NONE, AppearanceMode::Opaque))
        .unwrap();
    let appearance_handle = appearance_lease.handle().clone();
    let snapshot = context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            ModelRevision::new(1),
            vec![packet(
                &geometry_handle,
                &appearance_handle,
                0.0,
                RasterMode::SingleSided,
                0,
            )],
        ))
        .unwrap();
    drop(geometry);
    drop(appearance_lease);

    let replacement_geometry = context
        .replace_geometry(&geometry_handle, triangle(10.0, false))
        .unwrap();
    let replacement_appearance = context
        .replace_appearance(
            &appearance_handle,
            appearance(GeometrySemantics::NONE, AppearanceMode::AlphaMask),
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

    assert_eq!(snapshot.draw_packets()[0].geometry().generation(), 1);
    assert_eq!(snapshot.draw_packets()[0].appearance().generation(), 1);
    assert_eq!(
        snapshot.committed_packets()[0]
            .geometry()
            .descriptor()
            .positions()[0],
        LocalPoint3::try_new(0.0, 0.0, 0.0).unwrap()
    );
    assert_eq!(
        snapshot.committed_packets()[0]
            .appearance()
            .descriptor()
            .mode(),
        AppearanceMode::Opaque
    );
    assert_eq!(context.resource_usage().unwrap().retained_generations, 2);

    drop(snapshot);
    assert_eq!(context.resource_usage().unwrap().retained_generations, 0);
}

#[test]
fn snapshot_rejects_cross_context_wrong_kind_and_stale_handles_before_gpu_work() {
    let first = context_with_policy(PolicyLimits3D::conservative());
    let second = context_with_policy(PolicyLimits3D::conservative());
    let geometry = first.register_geometry(triangle(0.0, false)).unwrap();
    let appearance = first
        .register_appearance(appearance(GeometrySemantics::NONE, AppearanceMode::Opaque))
        .unwrap();

    let cross_context = second
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            ModelRevision::new(1),
            vec![packet(
                geometry.handle(),
                appearance.handle(),
                0.0,
                RasterMode::SingleSided,
                0,
            )],
        ))
        .unwrap_err();
    assert_eq!(
        cross_context,
        RenderSnapshot3DError::PacketResource {
            packet_index: 0,
            source: Context3DError::ContextMismatch,
        }
    );

    let wrong_kind = Context3D::wrong_kind_geometry_handle_for_test(appearance.handle());
    assert_eq!(
        first
            .admit_render_snapshot(RenderSnapshotDescriptor::new(
                ModelRevision::new(2),
                vec![packet(
                    &wrong_kind,
                    appearance.handle(),
                    0.0,
                    RasterMode::SingleSided,
                    0,
                )],
            ))
            .unwrap_err(),
        RenderSnapshot3DError::PacketResource {
            packet_index: 0,
            source: Context3DError::WrongResourceKind {
                expected: ResourceKind3D::Geometry,
                actual: ResourceKind3D::Appearance,
            },
        }
    );

    let stale_handle = geometry.handle().clone();
    drop(geometry);
    let replacement = first
        .replace_geometry(&stale_handle, triangle(1.0, false))
        .unwrap();
    assert_eq!(
        first
            .admit_render_snapshot(RenderSnapshotDescriptor::new(
                ModelRevision::new(3),
                vec![packet(
                    &stale_handle,
                    appearance.handle(),
                    0.0,
                    RasterMode::SingleSided,
                    0,
                )],
            ))
            .unwrap_err(),
        RenderSnapshot3DError::PacketResource {
            packet_index: 0,
            source: Context3DError::StaleGeneration {
                slot: stale_handle.slot(),
                requested: 1,
                live: Some(replacement.handle().generation()),
            },
        }
    );
    assert_eq!(first.geometry_materialization_count_for_test(), 0);
    assert_eq!(first.admitted_shader_module_count_for_test(), 0);
    assert_eq!(second.geometry_materialization_count_for_test(), 0);
    assert_eq!(second.admitted_shader_module_count_for_test(), 0);
}

#[test]
fn snapshot_rejects_missing_semantics_and_derives_appearance_mode_from_lease() {
    let context = context_with_policy(PolicyLimits3D::conservative());
    let plain_geometry = context.register_geometry(triangle(0.0, false)).unwrap();
    let normal_appearance = context
        .register_appearance(appearance(
            GeometrySemantics::new(true, false, false),
            AppearanceMode::Opaque,
        ))
        .unwrap();
    assert_eq!(
        context
            .admit_render_snapshot(RenderSnapshotDescriptor::new(
                ModelRevision::new(1),
                vec![packet(
                    plain_geometry.handle(),
                    normal_appearance.handle(),
                    0.0,
                    RasterMode::SingleSided,
                    0,
                )],
            ))
            .unwrap_err(),
        RenderSnapshot3DError::PacketResource {
            packet_index: 0,
            source: Context3DError::MissingGeometrySemantics {
                required: GeometrySemantics::new(true, false, false),
                available: GeometrySemantics::NONE,
            },
        }
    );

    let normal_geometry = context.register_geometry(triangle(1.0, true)).unwrap();
    let masked = context
        .register_appearance(appearance(
            GeometrySemantics::new(true, false, false),
            AppearanceMode::AlphaMask,
        ))
        .unwrap();
    let masked_snapshot = context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            ModelRevision::new(2),
            vec![packet(
                normal_geometry.handle(),
                masked.handle(),
                0.0,
                RasterMode::DoubleSided,
                0,
            )],
        ))
        .unwrap();
    assert_eq!(
        masked_snapshot.committed_packets()[0].appearance_mode(),
        AppearanceMode::AlphaMask
    );
    assert_eq!(context.geometry_materialization_count_for_test(), 0);
    assert_eq!(context.admitted_shader_module_count_for_test(), 0);
}

#[test]
fn snapshot_packet_budget_is_checked_before_resource_admission() {
    let mut policy = PolicyLimits3D::conservative();
    policy.max_draw_packets_per_snapshot = 1;
    let context = context_with_policy(policy);
    let geometry = context.register_geometry(triangle(0.0, false)).unwrap();
    let appearance = context
        .register_appearance(appearance(GeometrySemantics::NONE, AppearanceMode::Opaque))
        .unwrap();
    let descriptor = RenderSnapshotDescriptor::new(
        ModelRevision::new(1),
        vec![
            packet(
                geometry.handle(),
                appearance.handle(),
                0.0,
                RasterMode::SingleSided,
                0,
            ),
            packet(
                geometry.handle(),
                appearance.handle(),
                1.0,
                RasterMode::SingleSided,
                1,
            ),
        ],
    );

    assert_eq!(
        context.admit_render_snapshot(descriptor).unwrap_err(),
        RenderSnapshot3DError::Context(Context3DError::PolicyBudgetExceeded {
            budget: PolicyBudget3D::DrawPacketsPerSnapshot,
            requested: 2,
            maximum: 1,
        })
    );
    assert_eq!(context.geometry_materialization_count_for_test(), 0);
    assert_eq!(context.admitted_shader_module_count_for_test(), 0);
}

#[test]
fn snapshot_revision_transitions_require_monotonic_identity_and_never_wrap() {
    let context = context_with_policy(PolicyLimits3D::conservative());
    let geometry = context.register_geometry(triangle(0.0, false)).unwrap();
    let appearance = context
        .register_appearance(appearance(GeometrySemantics::NONE, AppearanceMode::Opaque))
        .unwrap();
    let descriptor = |revision, placement_x| {
        RenderSnapshotDescriptor::new(
            ModelRevision::new(revision),
            vec![packet(
                geometry.handle(),
                appearance.handle(),
                placement_x,
                RasterMode::SingleSided,
                0,
            )],
        )
    };
    let current = context.admit_render_snapshot(descriptor(7, 0.0)).unwrap();
    let same_identity = current.clone();
    let same_content_new_identity = context.admit_render_snapshot(descriptor(7, 0.0)).unwrap();
    let changed_content_same_revision = context.admit_render_snapshot(descriptor(7, 1.0)).unwrap();
    let stale = context.admit_render_snapshot(descriptor(6, 0.0)).unwrap();
    let advanced = context.admit_render_snapshot(descriptor(8, 1.0)).unwrap();

    assert!(current.same_identity(&same_identity));
    assert_eq!(
        current.validate_successor(&same_identity),
        Ok(RenderSnapshotChange::Unchanged)
    );
    assert_eq!(
        current.validate_successor(&same_content_new_identity),
        Err(RenderSnapshot3DError::ReusedModelRevision {
            revision: ModelRevision::new(7),
        })
    );
    assert_eq!(
        current.validate_successor(&changed_content_same_revision),
        Err(RenderSnapshot3DError::ReusedModelRevision {
            revision: ModelRevision::new(7),
        })
    );
    assert_eq!(
        current.validate_successor(&stale),
        Err(RenderSnapshot3DError::StaleModelRevision {
            current: ModelRevision::new(7),
            requested: ModelRevision::new(6),
        })
    );
    assert_eq!(
        current.validate_successor(&advanced),
        Ok(RenderSnapshotChange::Advanced)
    );
    assert_eq!(ModelRevision::new(7).checked_next().unwrap().value(), 8);
    assert_eq!(
        ModelRevision::new(u64::MAX).checked_next(),
        Err(RenderSnapshot3DError::ModelRevisionExhausted {
            revision: ModelRevision::new(u64::MAX),
        })
    );

    let other_context = context_with_policy(PolicyLimits3D::conservative());
    let empty_other = other_context
        .admit_render_snapshot(RenderSnapshotDescriptor::new(
            ModelRevision::new(8),
            Vec::new(),
        ))
        .unwrap();
    assert_eq!(
        current.validate_successor(&empty_other),
        Err(RenderSnapshot3DError::Context(
            Context3DError::ContextMismatch
        ))
    );
}
