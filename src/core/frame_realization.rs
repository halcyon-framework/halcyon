//! Immutable observation of canonical application render attempts (SPEC-HAL-361).

use crate::compositor::SurfaceId;
use crate::renderer::{MultiTargetDrawPlan, SurfaceTextRealization};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// An opaque application-run identity and non-wrapping attempt sequence.
///
/// Equality is meaningful across handles; sequence ordering is meaningful only
/// within one application run. This is neither a renderer epoch nor completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AppFrameAttemptId {
    run: u64,
    sequence: u64,
}

impl AppFrameAttemptId {
    /// One-based sequence within this application run. Gaps can indicate missed
    /// observations; the observer retains no intermediate history.
    pub const fn sequence(self) -> u64 {
        self.sequence
    }
}

/// Whether this application attempt reached ordinary renderer compilation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppFrameCompileOutcome {
    Compiled,
    SceneUnchanged,
    LayoutDeferred,
    NoTargets,
    Failed(wgpu::SurfaceError),
}

/// Mechanical preparation and output facts for one exact surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppSurfaceRealization {
    surface_id: SurfaceId,
    text_realization: Option<SurfaceTextRealization>,
    output_produced: bool,
    submitted: bool,
    presented_called: bool,
    #[cfg(feature = "test-harness")]
    visible_spatial_hud_pairs: Option<u32>,
    #[cfg(feature = "test-harness")]
    ordinary_draw_counts: (usize, usize, usize),
}

impl AppSurfaceRealization {
    pub const fn surface_id(&self) -> SurfaceId {
        self.surface_id
    }

    /// Historical Compile evidence, including its exact renderer FrameEpoch.
    pub const fn text_realization(&self) -> Option<&SurfaceTextRealization> {
        self.text_realization.as_ref()
    }

    /// Whether `render_multi` returned an actual output for this surface.
    pub const fn output_produced(&self) -> bool {
        self.output_produced
    }

    /// Whether Queue submission was issued for that output; not GPU completion.
    pub const fn submitted(&self) -> bool {
        self.submitted
    }

    /// Whether `SurfaceTexture::present` was called; not display completion.
    pub const fn presented_called(&self) -> bool {
        self.presented_called
    }

    #[cfg(feature = "test-harness")]
    pub fn visible_spatial_hud_pairs_for_test_harness(&self) -> Option<u32> {
        self.visible_spatial_hud_pairs
    }

    /// Test-only counts of registered Image batches, overlay commands and base graph nodes.
    #[cfg(feature = "test-harness")]
    pub fn ordinary_draw_counts_for_test_harness(&self) -> (usize, usize, usize) {
        self.ordinary_draw_counts
    }
}

/// The immutable result of one application render attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppFrameRealization {
    attempt_id: AppFrameAttemptId,
    compile_outcome: AppFrameCompileOutcome,
    surfaces: Vec<AppSurfaceRealization>,
}

impl AppFrameRealization {
    pub const fn attempt_id(&self) -> AppFrameAttemptId {
        self.attempt_id
    }

    pub const fn compile_outcome(&self) -> &AppFrameCompileOutcome {
        &self.compile_outcome
    }

    /// One record per surface, in the attempt's compositor order.
    pub fn surfaces(&self) -> &[AppSurfaceRealization] {
        &self.surfaces
    }

    pub fn surface(&self, surface_id: SurfaceId) -> Option<&AppSurfaceRealization> {
        self.surfaces
            .iter()
            .find(|surface| surface.surface_id == surface_id)
    }
}

/// Cloneable read-only access to the latest completed application attempt.
///
/// Obtain this through `AppConfig::with_frame_realization_observer` or the
/// configured `AppContext`. Startup returns None. Publication replaces the prior
/// snapshot; there is no queue or history guarantee. Explicitly retained Arc
/// snapshots remain immutable and belong to the retaining consumer.
#[derive(Debug, Clone)]
pub struct AppFrameObserver {
    latest: Arc<Mutex<Option<Arc<AppFrameRealization>>>>,
}

impl AppFrameObserver {
    pub fn latest(&self) -> Option<Arc<AppFrameRealization>> {
        self.latest
            .lock()
            .expect("frame observer lock poisoned")
            .clone()
    }

    pub(crate) fn new() -> Self {
        Self {
            latest: Arc::new(Mutex::new(None)),
        }
    }

    pub(crate) fn publish(&self, receipt: AppFrameRealization) {
        assert!(
            !crate::core::app::in_frame_critical_section(),
            "SPEC-HAL-361: receipt publication must follow the frame critical section"
        );
        let snapshot = Arc::new(receipt);
        *self.latest.lock().expect("frame observer lock poisoned") = Some(snapshot);
    }
}

pub(crate) struct AppFrameAttempts {
    run: u64,
    sequence: u64,
}

impl AppFrameAttempts {
    pub(crate) fn new() -> Self {
        static NEXT_RUN: AtomicU64 = AtomicU64::new(1);
        let run = NEXT_RUN
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |next| {
                next.checked_add(1)
            })
            .expect("SPEC-HAL-361: application run identity exhausted");
        Self { run, sequence: 0 }
    }

    pub(crate) fn next(&mut self) -> AppFrameAttemptId {
        self.sequence = self
            .sequence
            .checked_add(1)
            .expect("SPEC-HAL-361: application frame attempt identity exhausted");
        AppFrameAttemptId {
            run: self.run,
            sequence: self.sequence,
        }
    }
}

/// Exists only while an opted-in canonical attempt is being observed.
pub(crate) struct AppFrameRecorder {
    receipt: AppFrameRealization,
    #[cfg(feature = "test-harness")]
    spatial_hud: Vec<(
        SurfaceId,
        Arc<crate::renderer::wgpu_renderer::spatial_hud::SpatialHudWork>,
    )>,
}

impl AppFrameRecorder {
    pub(crate) fn new(
        attempt_id: AppFrameAttemptId,
        surfaces: impl Iterator<Item = SurfaceId>,
    ) -> Self {
        Self {
            #[cfg(feature = "test-harness")]
            spatial_hud: Vec::new(),
            receipt: AppFrameRealization {
                attempt_id,
                compile_outcome: AppFrameCompileOutcome::SceneUnchanged,
                surfaces: surfaces
                    .map(|surface_id| AppSurfaceRealization {
                        surface_id,
                        text_realization: None,
                        output_produced: false,
                        submitted: false,
                        presented_called: false,
                        #[cfg(feature = "test-harness")]
                        visible_spatial_hud_pairs: None,
                        #[cfg(feature = "test-harness")]
                        ordinary_draw_counts: (0, 0, 0),
                    })
                    .collect(),
            },
        }
    }

    pub(crate) fn compiled(&mut self, compiled: &MultiTargetDrawPlan) {
        self.receipt.compile_outcome = AppFrameCompileOutcome::Compiled;
        for surface in &mut self.receipt.surfaces {
            surface.text_realization = compiled.text_realization(surface.surface_id).copied();
            #[cfg(feature = "test-harness")]
            if let Some(data) = compiled.surface_compiled_data(surface.surface_id) {
                surface.ordinary_draw_counts = (
                    data.frame_batches
                        .batches
                        .iter()
                        .filter(|batch| {
                            batch.key.pipeline == crate::renderer::batcher::PipelineId::Image
                        })
                        .count(),
                    data.draw_commands
                        .iter()
                        .filter(|command| command.z_index() >= crate::core::paint::LAYER_OVERLAY)
                        .count(),
                    compiled.render_graph_topology.execution_order().len(),
                );
            }
        }
    }

    pub(crate) fn compiled_frame(
        &mut self,
        frame: &crate::renderer::sdf_frame_custody::SdfCompiledFrame,
    ) {
        self.compiled(frame.plan());
        #[cfg(feature = "test-harness")]
        self.spatial_hud.extend(
            frame
                .companion_work()
                .map(|(surface, work)| (surface, work.clone())),
        );
    }

    #[cfg(feature = "test-harness")]
    pub(crate) fn observe_submitted_hud_for_test_harness(
        &mut self,
        renderer: &crate::renderer::wgpu_renderer::WgpuRenderer,
    ) {
        if self.spatial_hud.is_empty() {
            return;
        }
        let gpu = renderer.gpu_resources();
        for (id, work) in self.spatial_hud.drain(..) {
            let surface = self
                .receipt
                .surfaces
                .iter_mut()
                .find(|surface| surface.surface_id == id)
                .unwrap();
            if surface.submitted && surface.presented_called {
                let visible = work.read_visibility_for_test(&gpu).into_iter().sum::<u32>();
                *surface.visible_spatial_hud_pairs.get_or_insert(0) += visible;
            }
        }
    }

    pub(crate) fn unavailable(&mut self, outcome: AppFrameCompileOutcome) {
        self.receipt.compile_outcome = outcome;
    }

    pub(crate) fn output_produced(&mut self, surface_id: SurfaceId) {
        let surface = self
            .receipt
            .surfaces
            .iter_mut()
            .find(|surface| surface.surface_id == surface_id)
            .expect("SPEC-HAL-361: output surface absent from attempt");
        assert!(
            surface
                .text_realization
                .is_some_and(|text| text.outcome().is_complete()),
            "SPEC-HAL-361: output requires complete surface text preparation"
        );
        surface.output_produced = true;
    }

    pub(crate) fn submitted_and_presented(&mut self, surface_id: SurfaceId) {
        let surface = self
            .receipt
            .surfaces
            .iter_mut()
            .find(|surface| surface.surface_id == surface_id)
            .expect("SPEC-HAL-361: submitted surface absent from attempt");
        assert!(
            surface.output_produced,
            "SPEC-HAL-361: submission requires an actual output"
        );
        surface.submitted = true;
        surface.presented_called = true;
    }

    pub(crate) fn finish(self) -> AppFrameRealization {
        self.receipt
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::app::{AppConfig, AppContext};
    use crate::core::theme::Theme;

    #[test]
    fn frame_realization_opt_in_starts_without_a_receipt() {
        let context = AppContext::new(Theme::default());
        assert!(context.frame_realization_observer().is_none());
        let (config, observer) = AppConfig::default().with_frame_realization_observer();
        assert!(observer.latest().is_none());
        assert!(observer.clone().latest().is_none());
        assert!(config.agent_tx.is_none());
        assert!(config.agent_action_rx.is_none());
    }

    #[test]
    fn frame_realization_latest_overwrite_preserves_identity_and_immutable_copies() {
        let observer = AppFrameObserver::new();
        let reader = observer.clone();
        let mut attempts = AppFrameAttempts::new();
        let surface = SurfaceId::test_id(361);
        let first = attempts.next();
        observer.publish(AppFrameRecorder::new(first, [surface].into_iter()).finish());
        let held = reader.latest().unwrap();
        let weak = Arc::downgrade(&held);
        let skipped = attempts.next();
        observer.publish(AppFrameRecorder::new(skipped, [surface].into_iter()).finish());
        let latest = attempts.next();
        let mut recorder = AppFrameRecorder::new(latest, [surface].into_iter());
        recorder.unavailable(AppFrameCompileOutcome::LayoutDeferred);
        observer.publish(recorder.finish());
        assert_eq!(held.attempt_id(), first);
        assert_eq!(
            held.compile_outcome(),
            &AppFrameCompileOutcome::SceneUnchanged
        );
        assert_eq!(reader.latest().unwrap().attempt_id(), latest);
        assert_eq!(latest.sequence() - first.sequence(), 2);
        assert_ne!(first, skipped);
        assert_ne!(first, latest);
        let other_run = AppFrameAttempts::new().next();
        assert_eq!(other_run.sequence(), first.sequence());
        assert_ne!(other_run, first);
        drop(held);
        assert!(
            weak.upgrade().is_none(),
            "observer must not retain overwritten history"
        );
    }

    #[test]
    fn frame_realization_unavailable_compile_never_claims_text_or_output() {
        let mut attempts = AppFrameAttempts::new();
        for outcome in [
            AppFrameCompileOutcome::SceneUnchanged,
            AppFrameCompileOutcome::LayoutDeferred,
            AppFrameCompileOutcome::NoTargets,
            AppFrameCompileOutcome::Failed(wgpu::SurfaceError::Timeout),
        ] {
            let mut recorder =
                AppFrameRecorder::new(attempts.next(), [SurfaceId::test_id(361)].into_iter());
            recorder.unavailable(outcome.clone());
            let receipt = recorder.finish();
            assert_eq!(receipt.compile_outcome(), &outcome);
            let surface = &receipt.surfaces()[0];
            assert!(surface.text_realization().is_none());
            assert!(!surface.output_produced());
            assert!(!surface.submitted());
            assert!(!surface.presented_called());
        }
    }
}
