//! HAL385 §8: current same-surface prefix filtering. Scene/Build own CPU data;
//! the renderer owns bounded backing and completion custody. Passes only encode.
pub(crate) mod backing;
mod graph;
pub(crate) mod parameters;

pub(crate) use backing::{EncodedTargetCommands, FrostPool};
pub(crate) use graph::FrostedSurfacePlan;
pub(crate) use parameters::{FrostedGlassParams, Occurrence};

use crate::compositor::SurfaceId;
use crate::core::scene_identity::SceneNodeKey;
use crate::renderer::render_graph::GraphError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrostedGlassCompileRefusal {
    TargetUnavailable,
    InvalidTarget,
    UnsupportedFormat,
    NonPremultipliedClear,
    KernelLimit {
        required: u32,
        limit: u32,
    },
    ResourceBudget {
        required_bytes: u64,
        limit_bytes: u64,
    },
    IncompletePrefix,
    UnsupportedCompanionGraph,
    Graph(GraphError),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RendererCompileError {
    Surface(wgpu::SurfaceError),
    FrostedGlass {
        surface_id: SurfaceId,
        node_key: Option<SceneNodeKey>,
        reason: FrostedGlassCompileRefusal,
    },
}
impl std::fmt::Display for RendererCompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Surface(e) => write!(f, "Surface Compile: {e}"),
            Self::FrostedGlass {
                surface_id,
                node_key,
                reason,
            } => write!(
                f,
                "HAL385 Compile refused surface={surface_id:?} key={node_key:?}: {reason:?}"
            ),
        }
    }
}
impl std::error::Error for RendererCompileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Surface(e) => Some(e),
            Self::FrostedGlass {
                reason: FrostedGlassCompileRefusal::Graph(e),
                ..
            } => Some(e),
            _ => None,
        }
    }
}
impl From<wgpu::SurfaceError> for RendererCompileError {
    fn from(value: wgpu::SurfaceError) -> Self {
        Self::Surface(value)
    }
}
pub(crate) const PLAN_BUDGET: u64 = 256 * 1024 * 1024;
pub(crate) const RESIDENT_BUDGET: u64 = 768 * 1024 * 1024;

pub(crate) fn error(
    surface_id: SurfaceId,
    node_key: Option<SceneNodeKey>,
    reason: FrostedGlassCompileRefusal,
) -> RendererCompileError {
    RendererCompileError::FrostedGlass {
        surface_id,
        node_key,
        reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compositor::{Compositor, SceneKey};
    use crate::core::{
        math::RectF,
        paint::{
            Color, FrostedGlassAppearance as Appearance, FrostedGlassError as Error,
            RoundedCorners, SurfaceMicrograin,
        },
        scene::{SceneBuilder, SceneNode},
    };
    use crate::renderer::{
        batcher::PrimitiveData,
        draw_plan_builder::{DrawPlanBuildError, DrawPlanBuilder, FrostedGlassBuildRefusal},
        mesh_cache::MeshCache,
    };
    use std::{collections::HashMap, sync::Arc};
    fn material() -> Appearance {
        Appearance::try_new(24.0, Color::from_linear(0.1, 0.2, 0.3, 0.5), 0.8).unwrap()
    }
    #[test]
    fn frosted_glass_all_shader_abis_validate_as_1040_bytes() {
        let shared = include_str!("../shaders/micrograin.wgsl");
        for source in [
            include_str!("../shaders/frosted_glass_horizontal.wgsl").to_owned(),
            include_str!("../shaders/frosted_glass_vertical.wgsl").to_owned(),
            format!(
                "{shared}\n{}",
                include_str!("../shaders/frosted_glass_replace.wgsl")
            ),
            include_str!("../shaders/frosted_glass_terminal.wgsl").to_owned(),
        ] {
            let module = naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap();
            let (_, ty) = module
                .types
                .iter()
                .find(|(_, t)| t.name.as_deref() == Some("FrostedGlassParams"))
                .unwrap();
            let naga::TypeInner::Struct { members, span } = &ty.inner else {
                panic!("uniform struct")
            };
            assert_eq!(*span, 1040);
            assert_eq!(
                members.iter().map(|m| m.offset).collect::<Vec<_>>(),
                [0, 16, 32, 48, 64, 80, 96, 112, 128, 144, 160, 240, 256]
            );
        }
    }
    #[test]
    fn frosted_glass_checked_optics_geometry_and_identity() {
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(
                Appearance::try_new(value, Color::WHITE, 0.5),
                Err(Error::NonFiniteInput)
            );
        }
        assert_eq!(
            Appearance::try_new(-0.1, Color::WHITE, 0.5),
            Err(Error::InvalidSigma)
        );
        assert_eq!(
            Appearance::try_new(24.1, Color::WHITE, 0.5),
            Err(Error::InvalidSigma)
        );
        assert_eq!(
            Appearance::try_new(1.0, Color::from_linear(-0.1, 0.0, 0.0, 1.0), 0.5),
            Err(Error::InvalidTint)
        );
        assert_eq!(
            Appearance::try_new(1.0, Color::WHITE, 1.1),
            Err(Error::InvalidTransmission)
        );
        let m = material();
        let zero = m
            .clone()
            .with_micrograin(Some(SurfaceMicrograin::try_new(1.0, 0.0, 1).unwrap()));
        assert_eq!(m, zero);
        assert_eq!(m.micrograin(), None);
        let mut s = SceneBuilder::new();
        let r = RectF::new(0.0, 0.0, 40.0, 30.0);
        assert_eq!(
            s.push_frosted_glass(r, RoundedCorners::uniform(16.0), &m, 1, None),
            Err(Error::InvalidGeometry)
        );
        assert_eq!(
            s.push_frosted_glass(
                RectF::new(f32::NAN, 0.0, 1.0, 1.0),
                RoundedCorners::uniform(0.0),
                &m,
                1,
                None
            ),
            Err(Error::InvalidGeometry)
        );
        s.push_frosted_glass(
            r,
            RoundedCorners::uniform(4.0),
            &Appearance::try_new(0.0, Color::WHITE, 1.0)
                .unwrap()
                .with_micrograin(Some(
                    SurfaceMicrograin::try_new(1.0, 2.0 / 255.0, 5).unwrap(),
                )),
            1,
            None,
        )
        .unwrap();
        s.push_frosted_glass(
            RectF::new(0.0, 0.0, 0.0, 8.0),
            RoundedCorners::uniform(0.0),
            &m,
            1,
            None,
        )
        .unwrap();
        assert!(s.build().root.is_empty());
        let mut s = SceneBuilder::new();
        s.push_frosted_glass(
            r,
            RoundedCorners::uniform(4.0),
            &Appearance::try_new(1.0, Color::TRANSPARENT, 1.0).unwrap(),
            1,
            None,
        )
        .unwrap();
        assert_eq!(
            s.build().root.len(),
            1,
            "alpha-zero tint does not cancel genuine filtering"
        );
    }
    #[test]
    fn frosted_glass_abi_kernel_support_and_typed_target_refusal() {
        use std::mem::{offset_of, size_of};
        assert_eq!(size_of::<FrostedGlassParams>(), 1040);
        assert_eq!(offset_of!(FrostedGlassParams, rect), 0);
        assert_eq!(offset_of!(FrostedGlassParams, tint), 32);
        assert_eq!(offset_of!(FrostedGlassParams, target), 64);
        assert_eq!(offset_of!(FrostedGlassParams, control), 112);
        assert_eq!(offset_of!(FrostedGlassParams, ancestor), 160);
        assert_eq!(offset_of!(FrostedGlassParams, weights), 256);
        let mut s = SceneBuilder::new();
        s.push_frosted_glass(
            RectF::new(20.25, 19.5, 40.0, 32.0),
            RoundedCorners::uniform(4.0),
            &material(),
            10,
            None,
        )
        .unwrap();
        let mut b = crate::renderer::batcher::Batcher::new();
        b.begin_frame(SceneKey::BASE);
        b.flatten_scene(&s.build().root, &mut MeshCache::new(), 2.0, 0);
        let target = crate::renderer::render_target::TargetDescriptor {
            surface_id: SurfaceId::test_id(1),
            physical_size: (200, 160),
            logical_size: (100.0, 80.0),
            scale_factor: 2.0,
            globals_offset: 0,
            path_clips_offset: 0,
        };
        let o = parameters::occurrence(&b.primitives()[0], &target, 1.0)
            .unwrap()
            .unwrap();
        assert_eq!(o.params.radius(), 144);
        assert_eq!(o.params.snapshot, [0, 0, 200, 160]);
        assert_eq!(o.params.weight(0), 1.0);
        assert!(o.params.weight(144) > 0.0);
        for k in 145..196 {
            assert_eq!(o.params.weights[k / 4][k % 4], 0.0);
        }
        let mut high = target;
        high.scale_factor = 8.0;
        assert!(matches!(
            parameters::occurrence(&b.primitives()[0], &high, 1.0),
            Err(FrostedGlassCompileRefusal::KernelLimit {
                required: 576,
                limit: 192
            })
        ));
    }
    #[test]
    fn frosted_glass_retained_full_clip_order_capacity_and_recovery() {
        let mut leaf = SceneBuilder::new();
        let key = Some(SceneNodeKey::new(385));
        leaf.push_frosted_glass(
            RectF::new(10.0, 12.0, 70.0, 60.0),
            RoundedCorners::uniform(7.0),
            &material(),
            10,
            key,
        )
        .unwrap();
        let local: Arc<[SceneNode]> = Arc::from(leaf.build().root);
        let original = local.clone();
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 100.0, 100.0));
        let id = compositor.create_surface(0, RectF::new(0.0, 0.0, 100.0, 100.0), SceneKey::BASE);
        let mut build = DrawPlanBuilder::new();
        let mut cache = MeshCache::new();
        for (outer, inner) in [(0.0, 0.0), (12.0, 0.0), (12.0, 4.0), (0.0, 0.0)] {
            let mut scene = SceneBuilder::new();
            scene.begin_clip(
                RectF::new(0.0, 0.0, 100.0, 100.0),
                Some(crate::core::scene::RoundedCorners::uniform(outer)),
            );
            scene.begin_clip(
                RectF::new(7.0, 9.0, 80.0, 70.0),
                Some(crate::core::scene::RoundedCorners::uniform(inner)),
            );
            scene.push_retained_fragment(local.clone());
            scene.end_clip();
            scene.end_clip();
            let result = build.build_multi(
                &HashMap::from([(id, scene.build())]),
                compositor.snapshot_multi(),
                &mut cache,
                |_| 1.0,
                0,
            );
            if inner > 0.0 {
                assert!(
                    matches!(result,Err(DrawPlanBuildError::FrostedGlass{surface_id,node_key,reason:FrostedGlassBuildRefusal::UnsupportedClip{depth:2}})if surface_id==id && node_key==key)
                );
            } else {
                let plan = result.unwrap();
                let p = &plan.surface_data[&id].primitives[0];
                let PrimitiveData::FrostedGlass {
                    ancestor, ordinal, ..
                } = &p.data
                else {
                    panic!("marker")
                };
                assert_eq!(*ordinal, 1);
                assert_eq!(p.clip_state.rect, RectF::new(7.0, 9.0, 80.0, 70.0));
                assert_eq!(
                    *ancestor,
                    if outer > 0.0 {
                        Some((RectF::new(0.0, 0.0, 100.0, 100.0), [outer; 4]))
                    } else {
                        None
                    }
                );
                assert_eq!(
                    plan.surface_data[&id].batches.len(),
                    1,
                    "zero-vertex marker survives Build"
                );
            }
            assert!(Arc::ptr_eq(&local, &original));
        }
        let mut scene = SceneBuilder::new();
        scene.push_retained_fragment(local.clone());
        scene.push_rect(
            RectF::new(0.0, 0.0, 1.0, 1.0),
            Color::WHITE.into(),
            10,
            None,
        );
        assert!(matches!(
            build.build_multi(
                &HashMap::from([(id, scene.build())]),
                compositor.snapshot_multi(),
                &mut cache,
                |_| 1.0,
                0
            ),
            Err(DrawPlanBuildError::FrostedGlass {
                reason: FrostedGlassBuildRefusal::AmbiguousOrder,
                ..
            })
        ));
        for count in [0, 16, 17] {
            let mut s = SceneBuilder::new();
            for n in 0..count {
                s.push_frosted_glass(
                    RectF::new(1.0, 1.0, 20.0, 20.0),
                    RoundedCorners::uniform(1.0),
                    &material(),
                    n + 1,
                    None,
                )
                .unwrap();
            }
            let result = build.build_multi(
                &HashMap::from([(id, s.build())]),
                compositor.snapshot_multi(),
                &mut cache,
                |_| 1.0,
                0,
            );
            assert_eq!(result.is_ok(), count <= 16);
            if count == 17 {
                assert!(matches!(
                    result,
                    Err(DrawPlanBuildError::FrostedGlass {
                        reason: FrostedGlassBuildRefusal::OccurrenceLimit {
                            limit: 16,
                            requested: 17
                        },
                        ..
                    })
                ));
            }
        }
    }
}
