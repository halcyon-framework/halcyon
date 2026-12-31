//! CPU draw-plan construction from surface-scoped scenes.
//!
//! The Build phase (SPEC-HAL-084) consumes scene data for the render pipeline.
//! Use [`DrawPlanBuilder::new`] to create the builder and
//! [`DrawPlanBuilder::build_multi`] to build a [`DrawPlan`] from a compositor
//! snapshot and its per-surface scenes. Each visible surface draws only from
//! its own scene under SPEC-HAL-163.
//!
//! The builder owns the batcher and can run before GPU initialization. The
//! renderer consumes the CPU plan for compilation and rendering.

use crate::{
    compositor::{Contract, MultiSurfaceContract, SceneKey, SurfaceId, SurfaceStackSnapshot},
    core::scene::SceneGraph,
    renderer::{
        batcher::Batcher,
        custom_render_prepare::ImageOccurrenceRecorder,
        draw_plan::{DrawPlan, SurfaceSceneData},
        mesh_cache::MeshCache,
    },
};
use std::{collections::HashMap, marker::PhantomData};

/// Frosted Glass admission refusals for the final composed scene during CPU Build
/// under SPEC-HAL-385.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrostedGlassBuildRefusal {
    /// An inherited clip has non-finite or out-of-domain geometry or corner radii.
    InvalidClip {
        /// One-based position of the invalid clip in the full inherited stack.
        depth: usize,
    },

    /// The inherited stack contains a second clip with positive corner rounding.
    UnsupportedClip {
        /// One-based position of that second rounded clip in the full inherited stack.
        depth: usize,
    },

    /// The selected Frosted Glass geometry or appearance failed Build admission.
    InvalidGeometry,

    /// The Frosted Glass marker shares its effective order with another
    /// executable primitive or a nonempty path.
    AmbiguousOrder,

    /// The accumulated Frosted Glass occurrence count exceeded the full-plan limit.
    OccurrenceLimit {
        /// Frosted Glass occurrence limit for the full plan.
        limit: usize,

        /// Accumulated count observed at refusal across the surfaces processed so far.
        requested: usize,
    },
}

/// A CPU draw-plan refusal and its source context.
///
/// [`DrawPlanBuilder::build_multi`] reports the affected surface and includes
/// the original scene node when available.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrawPlanBuildError {
    /// The surface's Bloom request failed Build admission.
    Bloom {
        /// Surface being built at refusal.
        surface_id: SurfaceId,

        /// Original scene node key, when available.
        node_key: Option<crate::core::scene_identity::SceneNodeKey>,

        /// Typed reason for refusing Bloom at Build.
        reason: crate::renderer::BloomBuildRefusal,
    },

    /// Frosted Glass failed scene or full-plan admission.
    FrostedGlass {
        /// Surface being built at refusal.
        surface_id: SurfaceId,

        /// Original scene node key, when available. The full-plan limit refusal
        /// leaves this unset.
        node_key: Option<crate::core::scene_identity::SceneNodeKey>,

        /// Typed reason for refusing Frosted Glass at Build.
        reason: FrostedGlassBuildRefusal,
    },

    /// Analytic surface admission encountered a second inherited clip with
    /// positive corner rounding.
    UnsupportedAnalyticSurfaceClip {
        /// Surface being built at refusal.
        surface_id: SurfaceId,

        /// Original scene node key, when available.
        node_key: Option<crate::core::scene_identity::SceneNodeKey>,

        /// One-based position of that second rounded clip in the full inherited stack.
        rounded_clip_depth: usize,
    },

    /// An inherited clip selected for analytic surface admission has invalid
    /// geometry or corner radii.
    InvalidAnalyticSurfaceClip {
        /// Surface being built at refusal.
        surface_id: SurfaceId,

        /// Original scene node key, when available.
        node_key: Option<crate::core::scene_identity::SceneNodeKey>,

        /// One-based position of the invalid clip in the full inherited stack,
        /// including entries skipped during validation.
        rounded_clip_depth: usize,
    },

    /// Analytic surface geometry, scale, or projection failed Build admission.
    InvalidAnalyticSurfaceTarget {
        /// Surface being built at refusal.
        surface_id: SurfaceId,

        /// Original scene node key, when available.
        node_key: Option<crate::core::scene_identity::SceneNodeKey>,
    },

    /// The accumulated analytic surface count exceeded the full-plan limit.
    AnalyticSurfaceCapacityExceeded {
        /// Surface being built at refusal.
        surface_id: SurfaceId,

        /// Analytic surface limit for the full plan.
        limit: usize,

        /// Accumulated count observed at refusal across the surfaces processed so far.
        requested: usize,
    },

    /// Local Ambient Glow inherited a clip with positive corner rounding.
    UnsupportedLocalAmbientGlowClip {
        /// Surface being built at refusal.
        surface_id: SurfaceId,

        /// Original scene node key, when available.
        node_key: Option<crate::core::scene_identity::SceneNodeKey>,

        /// One-based position of the first rounded clip in the full inherited stack.
        rounded_clip_depth: usize,
    },
}

impl std::fmt::Display for DrawPlanBuildError {
    /// Writes the Build refusal prefix followed by this error's debug representation.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DrawPlan Build refused: {self:?}")
    }
}

impl std::error::Error for DrawPlanBuildError {}

/// Builds CPU draw plans using its own batcher.
///
/// `P` identifies the compositor contract. The default [`MultiSurfaceContract`]
/// provides [`build_multi`](DrawPlanBuilder::build_multi) for one or more
/// surfaces as well as an empty stack.
pub struct DrawPlanBuilder<P: Contract = MultiSurfaceContract> {
    batcher: Batcher,
    _phase:  PhantomData<P>,
}

impl<P: Contract> DrawPlanBuilder<P> {
    /// Creates a builder with a fresh batcher for the selected compositor contract.
    pub fn new() -> Self {
        Self {
            batcher: Batcher::new(),
            _phase:  PhantomData,
        }
    }
}

impl DrawPlanBuilder<MultiSurfaceContract> {
    /// Builds a CPU draw plan for the visible surfaces in a compositor snapshot.
    ///
    /// Takes ownership of `surface_stack` and looks up each visible surface in
    /// `surface_scenes`. A visible surface without a scene gets empty draw data
    /// and a black clear color. An empty stack produces an empty plan.
    ///
    /// For each scene it builds, `scale_factor_for_surface` supplies the scale
    /// sent to the batcher. The build forwards `current_frame` for use with the
    /// caller's [`MeshCache`].
    ///
    /// The plan retains the snapshot and per-surface CPU primitives, paths,
    /// clips, batches and counts, along with clear colors and any admitted Bloom.
    ///
    /// # Errors
    ///
    /// Returns [`DrawPlanBuildError`] if effect or analytic admission fails.
    /// Earlier batching and cache work can remain after an error.
    ///
    /// # Panics
    ///
    /// Panics if a visible surface descriptor has a zero `scene_key`.
    pub fn build_multi<F>(
        &mut self,
        surface_scenes: &HashMap<SurfaceId, SceneGraph>,
        surface_stack: SurfaceStackSnapshot<MultiSurfaceContract>,
        mesh_cache: &mut MeshCache,
        scale_factor_for_surface: F,
        current_frame: u64,
    ) -> Result<DrawPlan<MultiSurfaceContract>, DrawPlanBuildError>
    where
        F: Fn(SurfaceId) -> f32,
    {
        self.build_multi_impl(surface_scenes, surface_stack, mesh_cache, None, scale_factor_for_surface, current_frame)
    }

    pub(crate) fn build_multi_with_presentation_bindings<F>(
        &mut self,
        surface_scenes: &HashMap<SurfaceId, SceneGraph>,
        surface_stack: SurfaceStackSnapshot<MultiSurfaceContract>,
        mesh_cache: &mut MeshCache,
        recorder: &mut ImageOccurrenceRecorder<'_>,
        scale_factor_for_surface: F,
        current_frame: u64,
    ) -> Result<DrawPlan<MultiSurfaceContract>, DrawPlanBuildError>
    where
        F: Fn(SurfaceId) -> f32,
    {
        self.build_multi_impl(surface_scenes, surface_stack, mesh_cache, Some(recorder), scale_factor_for_surface, current_frame)
    }

    fn build_multi_impl<F>(
        &mut self,
        surface_scenes: &HashMap<SurfaceId, SceneGraph>,
        surface_stack: SurfaceStackSnapshot<MultiSurfaceContract>,
        mesh_cache: &mut MeshCache,
        mut recorder: Option<&mut ImageOccurrenceRecorder<'_>>,
        scale_factor_for_surface: F,
        current_frame: u64,
    ) -> Result<DrawPlan<MultiSurfaceContract>, DrawPlanBuildError>
    where
        F: Fn(SurfaceId) -> f32,
    {
        let mut surface_data = HashMap::new();
        let mut analytic_count = 0usize;
        let mut frost_count = 0usize;

        // SPEC-HAL-163: Process each surface's scene independently
        // INV-SCENE-001: Each surface has exactly one SceneGraph
        // INV-SCENE-002: No cross-surface dependency
        for surface_desc in surface_stack.iter() {
            if !surface_desc.is_visible() {
                continue;
            }

            let surface_id = surface_desc.id;
            let scene_key = SceneKey::try_new(surface_desc.scene_key).expect("SPEC-HAL-081B violation: compositor provided scene_key = 0");

            // Get the scene for this surface, or use empty scene
            // INV-SCENE-005: Empty surfaces are valid
            let scene = surface_scenes.get(&surface_id);

            // SPEC-HAL-163: Debug validation for missing surface scenes
            // A visible surface with no scene entry is legal (INV-SCENE-005) but suspicious.
            // This helps catch bugs where scene setup is incomplete.
            #[cfg(debug_assertions)]
            if scene.is_none() {
                tracing::debug!(
                    surface_id = ?surface_id.raw(),
                    "SPEC-HAL-163: Visible surface has no scene entry (INV-SCENE-005 allows this, but may indicate incomplete setup)"
                );
            }

            if let Some(scene) = scene {
                let scale_factor = scale_factor_for_surface(surface_id);

                // Flatten this surface, resolving target-bound occurrences when supplied.
                self.batcher.begin_frame(scene_key);

                if let Some(recorder) = recorder.as_deref_mut() {
                    self.batcher
                        .flatten_scene_for_surface(&scene.root, mesh_cache, scale_factor, current_frame, surface_id, recorder);
                } else {
                    self.batcher.flatten_scene(&scene.root, mesh_cache, scale_factor, current_frame);
                }

                // Admit Bloom against the complete composed surface.
                let bloom = self
                    .batcher
                    .bloom_admission(surface_id, scale_factor)
                    .map_err(|(node_key, reason)| DrawPlanBuildError::Bloom { surface_id, node_key, reason })?;

                // Refuse unsupported Local Ambient Glow clipping before recording this surface.
                if let Some(refusal) = self.batcher.local_ambient_glow_refusal() {
                    return Err(DrawPlanBuildError::UnsupportedLocalAmbientGlowClip {
                        surface_id,
                        node_key: refusal.node_key,
                        rounded_clip_depth: refusal.rounded_clip_depth,
                    });
                }

                // Preserve the analytic refusal and its original source context.
                if let Some(refusal) = self.batcher.analytic_surface_refusal() {
                    use crate::renderer::batcher::AnalyticSurfaceRefusal;

                    return Err(match refusal {
                        AnalyticSurfaceRefusal::UnsupportedClip { node_key, depth } => DrawPlanBuildError::UnsupportedAnalyticSurfaceClip {
                            surface_id,
                            node_key,
                            rounded_clip_depth: depth,
                        },
                        AnalyticSurfaceRefusal::InvalidClip { node_key, depth } => DrawPlanBuildError::InvalidAnalyticSurfaceClip {
                            surface_id,
                            node_key,
                            rounded_clip_depth: depth,
                        },
                        AnalyticSurfaceRefusal::InvalidTarget { node_key } => DrawPlanBuildError::InvalidAnalyticSurfaceTarget { surface_id, node_key },
                    });
                }

                // The analytic occurrence limit covers all surfaces processed so far.
                analytic_count += self.batcher.analytic_surface_count();

                if analytic_count > 512 {
                    return Err(DrawPlanBuildError::AnalyticSurfaceCapacityExceeded {
                        surface_id,
                        limit: 512,
                        requested: analytic_count,
                    });
                }

                // Admit Frosted Glass and bound its accumulated full-plan occurrences.
                frost_count += self
                    .batcher
                    .frosted_glass_admission()
                    .map_err(|(node_key, reason)| DrawPlanBuildError::FrostedGlass { surface_id, node_key, reason })?;

                if frost_count > 16 {
                    return Err(DrawPlanBuildError::FrostedGlass {
                        surface_id,
                        node_key: None,
                        reason: FrostedGlassBuildRefusal::OccurrenceLimit {
                            limit:     16,
                            requested: frost_count,
                        },
                    });
                }

                // Snapshot the admitted batches and CPU primitives for this surface together.
                let frame_batches = self.batcher.build_batches();
                let primitives = self.batcher.primitives().to_vec();

                surface_data.insert(
                    surface_id,
                    SurfaceSceneData {
                        bloom,
                        primitives,
                        path_draws: frame_batches.paths.clone(),
                        path_clips: frame_batches.path_clips.clone(),
                        batches: frame_batches.batches.clone(),
                        total_vertices: frame_batches.total_vertices,
                        total_indices: frame_batches.total_indices,
                        total_image_vertices: frame_batches.total_image_vertices,
                        total_image_indices: frame_batches.total_image_indices,
                        clear_color: scene.clear_color,
                    },
                );
            } else {
                // INV-SCENE-005: Empty surface is valid, just use default clear color
                surface_data.insert(
                    surface_id,
                    SurfaceSceneData {
                        bloom:                None,
                        primitives:           Vec::new(),
                        path_draws:           Vec::new(),
                        path_clips:           Vec::new(),
                        batches:              Vec::new(),
                        total_vertices:       0,
                        total_indices:        0,
                        total_image_vertices: 0,
                        total_image_indices:  0,
                        clear_color:          crate::core::scene::Color::BLACK,
                    },
                );
            }
        }

        Ok(DrawPlan { surface_data, surface_stack })
    }
}

impl<P: Contract> Default for DrawPlanBuilder<P> {
    /// Creates a builder with a fresh batcher, as [`Self::new`] does.
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod analytic_surface_tests {
    use super::*;
    use crate::{
        compositor::Compositor,
        core::{
            math::RectF,
            paint::{RoundedCorners as PaintCorners, analytic_surface_tests::fixture},
            scene::{RoundedCorners, SceneBuilder, SceneNode},
            scene_identity::SceneNodeKey,
        },
        renderer::batcher::PrimitiveData,
    };
    use std::sync::Arc;

    #[test]
    fn analytic_surface_retained_raw_clip_refusal_and_recovery() {
        let key = Some(SceneNodeKey::new(386));
        let mut leaf = SceneBuilder::new();
        leaf.push_analytic_surface(RectF::new(0.0, 0.0, 90.0, 80.0), PaintCorners::uniform(12.0), &fixture(1.0, 0.2, 0.6), 10, key)
            .unwrap();
        let local: Arc<[SceneNode]> = Arc::from(leaf.build().root);
        let original = local.clone();
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 100.0, 100.0));
        let id = compositor.create_surface(0, RectF::new(0.0, 0.0, 100.0, 100.0), SceneKey::BASE);
        let mut build = DrawPlanBuilder::new();
        let mut cache = MeshCache::new();
        for (inner_radius, outer_radius) in [(0.0, 12.0), (4.0, 12.0), (0.0, 0.0), (0.0, 12.0)] {
            let mut scene = SceneBuilder::new();
            scene.begin_clip(RectF::new(0.0, 0.0, 100.0, 100.0), Some(RoundedCorners::uniform(outer_radius)));
            scene.begin_clip(RectF::new(7.0, 9.0, 80.0, 70.0), Some(RoundedCorners::uniform(inner_radius)));
            scene.push_retained_fragment(local.clone());
            scene.end_clip();
            scene.end_clip();
            let result = build.build_multi(&HashMap::from([(id, scene.build())]), compositor.snapshot_multi(), &mut cache, |_| 1.0, 0);
            if inner_radius > 0.0 {
                assert!(
                    matches!(result,Err(DrawPlanBuildError::UnsupportedAnalyticSurfaceClip { surface_id,node_key,rounded_clip_depth:2 }) if surface_id==id && node_key==key)
                );
            } else {
                let plan = result.unwrap();
                let primitive = &plan.surface_scene(id).unwrap().primitives[0];
                let PrimitiveData::AnalyticSurface { ancestor, ordinal, .. } = &primitive.data else {
                    panic!("analytic primitive")
                };
                assert_eq!(*ordinal, 1);
                assert_eq!(primitive.clip_state.rect, RectF::new(7.0, 9.0, 80.0, 70.0));
                assert_eq!(*ancestor, if outer_radius > 0.0 { Some((RectF::new(0.0, 0.0, 100.0, 100.0), [12.0; 4])) } else { None });
            }
            assert!(Arc::ptr_eq(&local, &original));
        }
        for radius in [-1.0, f32::NAN, f32::INFINITY, 51.0] {
            let mut scene = SceneBuilder::new();
            scene.begin_clip(RectF::new(0.0, 0.0, 100.0, 100.0), Some(RoundedCorners::uniform(radius)));
            scene.push_retained_fragment(local.clone());
            scene.end_clip();
            assert!(matches!(
                build.build_multi(&HashMap::from([(id, scene.build())]), compositor.snapshot_multi(), &mut cache, |_| 1.0, 0),
                Err(DrawPlanBuildError::InvalidAnalyticSurfaceClip { rounded_clip_depth: 1, .. })
            ));
        }
        for raw in [RectF::new(f32::NAN, 0.0, 100.0, 100.0), RectF::new(0.0, 0.0, f32::INFINITY, 100.0)] {
            // Exercise the final composed boundary directly. SceneBuilder's
            // earlier finite-input programming guard remains independently intact.
            let mut scene = crate::core::scene::SceneGraph::new();
            scene.root.push(SceneNode::Clip(crate::core::scene::ClipNode {
                rect:     raw,
                rounded:  Some(RoundedCorners::uniform(12.0)),
                children: local.to_vec(),
                z_index:  0,
                key:      None,
            }));
            assert!(matches!(
                build.build_multi(&HashMap::from([(id, scene)]), compositor.snapshot_multi(), &mut cache, |_| 1.0, 0),
                Err(DrawPlanBuildError::InvalidAnalyticSurfaceClip { rounded_clip_depth: 1, .. })
            ));
        }
        let mut scene = SceneBuilder::new();
        scene.push_retained_fragment(local.clone());
        let scenes = HashMap::from([(id, scene.build())]);
        for scale in [f32::NAN, 0.0, 0.249, 8.01, f32::INFINITY] {
            assert!(matches!(
                build.build_multi(&scenes, compositor.snapshot_multi(), &mut cache, |_| scale, 0),
                Err(DrawPlanBuildError::InvalidAnalyticSurfaceTarget { .. })
            ));
        }
        for scale in [0.25, 1.0, 8.0] {
            assert!(build.build_multi(&scenes, compositor.snapshot_multi(), &mut cache, |_| scale, 0).is_ok());
        }
    }

    #[test]
    fn analytic_surface_capacity_and_surface_local_identity() {
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 100.0, 100.0));
        let first = compositor.create_surface(0, RectF::new(0.0, 0.0, 100.0, 100.0), SceneKey::BASE);
        let second = compositor.create_surface(1, RectF::new(0.0, 0.0, 100.0, 100.0), SceneKey::BASE);
        let material = fixture(1.0, 0.2, 0.6);
        let scene = |count| {
            let mut b = SceneBuilder::new();
            for i in 0..count {
                b.push_analytic_surface(RectF::new(10.0, 10.0, 50.0, 40.0), PaintCorners::uniform(8.0), &material, i, None)
                    .unwrap();
            }
            b.build()
        };
        let mut build = DrawPlanBuilder::new();
        let mut cache = MeshCache::new();
        let plan = build
            .build_multi(&HashMap::from([(first, scene(256)), (second, scene(256))]), compositor.snapshot_multi(), &mut cache, |_| 1.0, 0)
            .unwrap();
        for id in [first, second] {
            let data = plan.surface_scene(id).unwrap();
            assert_eq!(data.primitives.len(), 256);
            for (i, p) in data.primitives.iter().enumerate() {
                assert_eq!(p.key.texture_id, Some(i as u64 + 1));
                assert_eq!(p.key.image_generation, None);
                assert_eq!(p.key.shape_type_id, None);
            }
        }
        assert!(matches!(
            build.build_multi(&HashMap::from([(first, scene(256)), (second, scene(257))]), compositor.snapshot_multi(), &mut cache, |_| 1.0, 0),
            Err(DrawPlanBuildError::AnalyticSurfaceCapacityExceeded {
                limit: 512,
                requested: 513,
                ..
            })
        ));
        assert!(matches!(
            build.build_multi(&HashMap::from([(first, scene(513))]), compositor.snapshot_multi(), &mut cache, |_| 1.0, 0),
            Err(DrawPlanBuildError::AnalyticSurfaceCapacityExceeded {
                limit: 512,
                requested: 513,
                ..
            })
        ));
        assert!(
            build
                .build_multi(&HashMap::from([(first, scene(0))]), compositor.snapshot_multi(), &mut cache, |_| 1.0, 0)
                .unwrap()
                .surface_scene(first)
                .unwrap()
                .primitives
                .is_empty()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_ambient_glow_retained_clip_only_build_refusal_and_recovery() {
        use crate::core::{
            math::Point,
            paint::{Color as PaintColor, LocalAmbientGlowAppearance, LocalGlowLobe},
            scene::{RoundedCorners, SceneNode},
            scene_identity::SceneNodeKey,
        };
        use std::sync::Arc;
        let key = Some(SceneNodeKey::new(388));
        let appearance = LocalAmbientGlowAppearance::try_new(&[LocalGlowLobe::try_new(
            Point::new(0.5, 0.5),
            Point::new(20.0, 15.0),
            Point::new(1.0, 0.0),
            PaintColor::WHITE,
            0.8,
        )
        .unwrap()])
        .unwrap();
        let mut leaf = SceneBuilder::new();
        leaf.push_local_ambient_glow(RectF::new(20.0, 20.0, 40.0, 30.0), appearance, 1, key).unwrap();
        let local: Arc<[SceneNode]> = Arc::from(leaf.build().root);
        let original = local.clone();
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 100.0, 100.0));
        let id = compositor.create_surface(0, RectF::new(0.0, 0.0, 100.0, 100.0), SceneKey::BASE);
        let mut build = DrawPlanBuilder::new();
        let mut cache = MeshCache::new();
        for (radius, expected_depth) in [(0.0, None), (12.0, Some(1)), (0.0, None)] {
            let mut parent = SceneBuilder::new();
            parent.begin_clip(RectF::new(0.0, 0.0, 100.0, 100.0), Some(RoundedCorners::uniform(radius)));
            parent.begin_clip(RectF::new(5.0, 5.0, 80.0, 80.0), None);
            parent.push_retained_fragment(local.clone());
            parent.end_clip();
            parent.end_clip();
            let scenes = HashMap::from([(id, parent.build())]);
            let result = build.build_multi(&scenes, compositor.snapshot_multi(), &mut cache, |_| 1.0, 0);
            match expected_depth {
                Some(depth) => assert!(
                    matches!(result,Err(DrawPlanBuildError::UnsupportedLocalAmbientGlowClip { surface_id,node_key,rounded_clip_depth }) if surface_id==id && node_key==key && rounded_clip_depth==depth)
                ),
                None => assert_eq!(result.unwrap().surface_scene(id).unwrap().primitives.len(), 1),
            }
            assert!(Arc::ptr_eq(&local, &original), "leaf local paint was retained, not rebuilt");
        }
        let mut parent = SceneBuilder::new();
        parent.begin_clip(RectF::new(0.0, 0.0, 100.0, 100.0), None);
        parent.begin_clip(RectF::new(5.0, 5.0, 80.0, 80.0), Some(RoundedCorners::uniform(4.0)));
        parent.push_retained_fragment(local);
        parent.end_clip();
        parent.end_clip();
        assert!(matches!(
            build.build_multi(&HashMap::from([(id, parent.build())]), compositor.snapshot_multi(), &mut cache, |_| 1.0, 0),
            Err(DrawPlanBuildError::UnsupportedLocalAmbientGlowClip { rounded_clip_depth: 2, .. })
        ));
        for appearance in [
            LocalAmbientGlowAppearance::try_new(&[]).unwrap(),
            LocalAmbientGlowAppearance::try_new(&[LocalGlowLobe::try_new(
                Point::new(0.5, 0.5),
                Point::new(20.0, 15.0),
                Point::new(1.0, 0.0),
                PaintColor::WHITE,
                0.0,
            )
            .unwrap()])
            .unwrap(),
            LocalAmbientGlowAppearance::try_new(&[LocalGlowLobe::try_new(
                Point::new(0.5, 0.5),
                Point::new(20.0, 15.0),
                Point::new(1.0, 0.0),
                PaintColor::TRANSPARENT,
                1.0,
            )
            .unwrap()])
            .unwrap(),
        ] {
            let mut parent = SceneBuilder::new();
            parent.begin_clip(RectF::new(0.0, 0.0, 100.0, 100.0), Some(RoundedCorners::uniform(12.0)));
            parent.push_local_ambient_glow(RectF::new(20.0, 20.0, 40.0, 30.0), appearance, 1, key).unwrap();
            parent.end_clip();
            let scenes = HashMap::from([(id, parent.build())]);
            assert!(
                build
                    .build_multi(&scenes, compositor.snapshot_multi(), &mut cache, |_| 1.0, 0)
                    .unwrap()
                    .surface_scene(id)
                    .unwrap()
                    .primitives
                    .is_empty()
            );
        }
    }
    use crate::{
        compositor::{Compositor, SceneKey},
        core::{
            math::RectF,
            scene::{Color, SceneBuilder},
        },
        renderer::{
            batcher::PrimitiveData,
            custom_render_pass::CustomRenderAdmission,
            custom_render_prepare::{CustomRenderPresentationBindings, audit as preparation_audit},
        },
    };
    use std::cell::RefCell;

    fn target_bound_scene(presentation_id: crate::renderer::CustomRenderPresentationId) -> SceneGraph {
        let mut scene = SceneBuilder::new();
        scene.push_target_bound_image(RectF::new(2.0, 3.0, 20.0, 12.0), presentation_id, RectF::new(0.0, 0.0, 1.0, 1.0), Color::WHITE, 4, None);
        scene.build()
    }

    fn image_texture_id(plan: &DrawPlan<MultiSurfaceContract>, surface_id: SurfaceId) -> Option<u64> {
        plan.surface_scene(surface_id)?.primitives.iter().find_map(|primitive| match &primitive.data {
            PrimitiveData::Image { texture_id, .. } => Some(*texture_id),
            _ => None,
        })
    }

    #[test]
    fn build_multi_requests_scale_per_surface() {
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 800.0, 600.0));
        let base_id = compositor.create_surface(0, RectF::new(0.0, 0.0, 800.0, 600.0), SceneKey::BASE);
        let child_id = compositor.create_surface(1, RectF::new(0.0, 0.0, 320.0, 200.0), SceneKey::new(42));

        let snapshot = compositor.snapshot_multi();
        let mut surface_scenes = HashMap::new();
        surface_scenes.insert(base_id, SceneGraph::new());
        surface_scenes.insert(child_id, SceneGraph::new());

        let seen = RefCell::new(Vec::new());
        let mut builder = DrawPlanBuilder::new();
        let _ = builder
            .build_multi(
                &surface_scenes,
                snapshot,
                &mut MeshCache::new(),
                |surface_id| {
                    seen.borrow_mut().push(surface_id);
                    1.0
                },
                0,
            )
            .expect("scene must satisfy DrawPlan Build admission");

        let seen = seen.into_inner();
        assert!(seen.contains(&base_id));
        assert!(seen.contains(&child_id));
    }

    #[test]
    fn target_bound_images_resolve_only_for_the_exact_surface_in_both_publication_orders() {
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 800.0, 600.0));
        let surface_a = compositor.create_surface(0, RectF::new(0.0, 0.0, 800.0, 600.0), SceneKey::BASE);
        let surface_b = compositor.create_surface(1, RectF::new(0.0, 0.0, 320.0, 200.0), SceneKey::new(42));
        let admission = CustomRenderAdmission::for_test();
        let presentation_id = admission.presentation_id();
        let mut surface_scenes = HashMap::new();
        surface_scenes.insert(surface_a, target_bound_scene(presentation_id));
        surface_scenes.insert(surface_b, target_bound_scene(presentation_id));
        let mut bindings = CustomRenderPresentationBindings::default();
        let mut builder = DrawPlanBuilder::new();

        for publications in [[(surface_a, 10_001), (surface_b, 20_002)], [(surface_b, 20_002), (surface_a, 10_001)]] {
            bindings.begin_frame();
            for (surface_id, texture_id) in publications {
                bindings
                    .publish_for_target(surface_id, presentation_id, admission.presentation_binding(texture_id))
                    .unwrap();
            }
            let plan = builder
                .build_multi_with_presentation_bindings(
                    &surface_scenes,
                    compositor.snapshot_multi(),
                    &mut MeshCache::new(),
                    &mut bindings.begin_materialization_for_test(0),
                    |_| 1.0,
                    0,
                )
                .expect("scene must satisfy DrawPlan Build admission");
            assert_eq!(image_texture_id(&plan, surface_a), Some(10_001));
            assert_eq!(image_texture_id(&plan, surface_b), Some(20_002));
        }

        bindings.begin_frame();
        bindings
            .publish_for_target(surface_a, presentation_id, admission.presentation_binding(30_003))
            .unwrap();
        let plan = builder
            .build_multi_with_presentation_bindings(
                &surface_scenes,
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut bindings.begin_materialization_for_test(1),
                |_| 1.0,
                1,
            )
            .expect("scene must satisfy DrawPlan Build admission");
        assert_eq!(image_texture_id(&plan, surface_a), Some(30_003));
        assert_eq!(image_texture_id(&plan, surface_b), None);

        bindings.begin_frame();
        let plan = builder
            .build_multi_with_presentation_bindings(
                &surface_scenes,
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut bindings.begin_materialization_for_test(2),
                |_| 1.0,
                2,
            )
            .expect("scene must satisfy DrawPlan Build admission");
        assert_eq!(image_texture_id(&plan, surface_a), None);
        assert_eq!(image_texture_id(&plan, surface_b), None);
    }

    #[test]
    fn registered_images_keep_the_same_flattened_and_batched_path_without_binding_lookup() {
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 800.0, 600.0));
        let surface = compositor.create_surface(0, RectF::new(0.0, 0.0, 800.0, 600.0), SceneKey::BASE);
        let mut scene = SceneBuilder::new();
        scene.push_image(RectF::new(2.0, 3.0, 20.0, 12.0), 77_007, RectF::new(0.0, 0.0, 1.0, 1.0), Color::WHITE, 4, None);
        let mut surface_scenes = HashMap::new();
        surface_scenes.insert(surface, scene.build());

        let mut direct_builder = DrawPlanBuilder::new();
        let direct = direct_builder
            .build_multi(&surface_scenes, compositor.snapshot_multi(), &mut MeshCache::new(), |_| 1.0, 0)
            .expect("scene must satisfy DrawPlan Build admission");
        let mut bindings = CustomRenderPresentationBindings::default();
        preparation_audit::reset();
        let mut bound_builder = DrawPlanBuilder::new();
        let bound = bound_builder
            .build_multi_with_presentation_bindings(
                &surface_scenes,
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &mut bindings.begin_materialization_for_test(0),
                |_| 1.0,
                0,
            )
            .expect("scene must satisfy DrawPlan Build admission");
        assert_eq!(preparation_audit::presentation_lookups(), 0);
        assert_eq!(image_texture_id(&direct, surface), Some(77_007));
        assert_eq!(image_texture_id(&bound, surface), Some(77_007));

        let direct = direct.surface_scene(surface).unwrap();
        let bound = bound.surface_scene(surface).unwrap();
        assert_eq!(direct.primitives.len(), bound.primitives.len());
        assert_eq!(direct.batches.len(), bound.batches.len());
        assert_eq!(direct.total_image_vertices, bound.total_image_vertices);
        assert_eq!(direct.total_image_indices, bound.total_image_indices);
        assert_eq!(direct.primitives[0].key, bound.primitives[0].key);
        assert_eq!(direct.primitives[0].order_key, bound.primitives[0].order_key);
        assert_eq!(direct.batches[0].key, bound.batches[0].key);
        assert_eq!(direct.batches[0].vertex_range.start, bound.batches[0].vertex_range.start);
        assert_eq!(direct.batches[0].vertex_range.count, bound.batches[0].vertex_range.count);
        assert_eq!(direct.batches[0].index_range.start, bound.batches[0].index_range.start);
        assert_eq!(direct.batches[0].index_range.count, bound.batches[0].index_range.count);
    }
}
