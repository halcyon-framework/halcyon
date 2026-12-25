//! Immutable observations of canonical App render attempts (HAL361).
//!
//! Enable [`AppFrameObserver`] through
//! [`AppConfig::with_frame_realization_observer`](crate::core::app::AppConfig::with_frame_realization_observer).
//! Each latest-only snapshot associates an exact attempt and surface with Compile,
//! text preparation and output/submission/present-call facts. It is not GPU/display
//! completion or continuing resource validity, and reading it requests no frame.
//! Required-text diagnostics remain active independently of optional observation.

use crate::{
    compositor::SurfaceId,
    renderer::{FrameEpoch, MultiTargetDrawPlan, SurfaceTextRealization, TextRealizationFailure, TextRealizationOutcome},
};
use std::{
    collections::HashMap,
    io::{self, Write},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

/// Opaque application-run identity plus a checked, non-wrapping attempt sequence.
///
/// Equality distinguishes application runs. Sequence ordering is meaningful only
/// within the same run; it is neither a renderer epoch nor completion evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AppFrameAttemptId {
    run:      u64,
    sequence: u64,
}

impl AppFrameAttemptId {
    /// Returns the one-based sequence within this application run.
    ///
    /// Gaps can reveal missed observations but do not identify their cause. The
    /// observer retains no intermediate history.
    pub const fn sequence(self) -> u64 {
        self.sequence
    }
}

/// How far this App attempt reached ordinary renderer compilation.
///
/// Skip, pending and failure outcomes do not imply successful text preparation or
/// output. Pending preparation retains its exact opaque identity when resumed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppFrameCompileOutcome {
    /// Ordinary renderer compilation completed; per-surface preparation/output remain separate facts.
    Compiled,

    /// No new compilation was needed for the unchanged scene.
    SceneUnchanged,

    /// Layout was deferred, so this attempt did not compile a new plan.
    LayoutDeferred,

    /// No targets were available for ordinary compilation.
    NoTargets,

    /// Compilation awaits the exact renderer preparation named by the payload.
    Pending(crate::renderer::RendererPreparationIdentity),

    /// Compilation failed with the supplied renderer error.
    Failed(crate::renderer::RendererCompileError),
}

/// Historical preparation and output facts for one exact surface in an App attempt.
///
/// Text preparation can be complete, unavailable or degraded as actually reported.
/// Prepared degraded output is not complete recovery. Output production, submission
/// and a present call are distinct; none certifies physical display completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppSurfaceRealization {
    surface_id:                SurfaceId,
    text_realization:          Option<SurfaceTextRealization>,
    output_produced:           bool,
    submitted:                 bool,
    presented_called:          bool,
    #[cfg(feature = "test-harness")]
    visible_spatial_hud_pairs: Option<u32>,
    #[cfg(feature = "test-harness")]
    ordinary_draw_counts:      (usize, usize, usize),
}

impl AppSurfaceRealization {
    /// Returns the exact surface described by this record.
    pub const fn surface_id(&self) -> SurfaceId {
        self.surface_id
    }

    /// Borrows the copied Compile text result, including its exact renderer `FrameEpoch`.
    ///
    /// Returns `None` when no result was recorded. This historical result grants no
    /// continuing glyph/resource validity.
    pub const fn text_realization(&self) -> Option<&SurfaceTextRealization> {
        self.text_realization.as_ref()
    }

    /// Returns whether rendering produced an actual output for this surface.
    ///
    /// Prepared text alone does not imply output acquisition or encoding succeeded.
    pub const fn output_produced(&self) -> bool {
        self.output_produced
    }

    /// Returns whether Queue submission was issued for this output, without claiming GPU completion.
    pub const fn submitted(&self) -> bool {
        self.submitted
    }

    /// Returns whether the output's present operation was called, without claiming display completion.
    pub const fn presented_called(&self) -> bool {
        self.presented_called
    }

    /// Returns the optional spatial-HUD visibility count recorded by the test harness.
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

/// An immutable snapshot of one exact application render attempt.
///
/// Pending and resumed observations can share an attempt identity while remaining
/// separate immutable snapshots. Match both attempt and surface to application-owned
/// candidate state; another attempt cannot certify that candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppFrameRealization {
    attempt_id:      AppFrameAttemptId,
    compile_outcome: AppFrameCompileOutcome,
    surfaces:        Vec<AppSurfaceRealization>,
}

impl AppFrameRealization {
    /// Copies this snapshot's application-run-qualified attempt identity.
    pub const fn attempt_id(&self) -> AppFrameAttemptId {
        self.attempt_id
    }

    /// Borrows this attempt's Compile, skip, pending or failure outcome.
    pub const fn compile_outcome(&self) -> &AppFrameCompileOutcome {
        &self.compile_outcome
    }

    /// Borrows surface records in the attempt's compositor order.
    pub fn surfaces(&self) -> &[AppSurfaceRealization] {
        &self.surfaces
    }

    /// Finds the record for the exact supplied surface, or returns `None`.
    ///
    /// Does not substitute another target or refresh the historical snapshot.
    pub fn surface(&self, surface_id: SurfaceId) -> Option<&AppSurfaceRealization> {
        self.surfaces.iter().find(|surface| surface.surface_id == surface_id)
    }
}

/// Cloneable read-only access to the latest published canonical App snapshot.
///
/// Obtain through
/// [`AppConfig::with_frame_realization_observer`](crate::core::app::AppConfig::with_frame_realization_observer)
/// or the configured [`AppContext`](crate::core::app::AppContext). Startup has no
/// snapshot. Publication replaces the latest value, including explicit pending
/// preparation; there is no queue or intermediate-delivery guarantee. Consumer-held
/// [`Arc`] snapshots remain immutable after replacement. Observation does not
/// schedule frames or gate the independent required-text diagnostic guard.
#[derive(Debug, Clone)]
pub struct AppFrameObserver {
    latest: Arc<Mutex<Option<Arc<AppFrameRealization>>>>,
}

impl AppFrameObserver {
    /// Clones the latest immutable snapshot's [`Arc`], or returns `None` before publication.
    ///
    /// Cloned observer handles share the same latest slot. Holding a snapshot keeps
    /// that value alive after later publication, without making its facts current.
    ///
    /// # Panics
    ///
    /// Panics if the shared observation mutex has been poisoned.
    pub fn latest(&self) -> Option<Arc<AppFrameRealization>> {
        self.latest.lock().expect("frame observer lock poisoned").clone()
    }

    pub(crate) fn new() -> Self {
        Self {
            latest: Arc::new(Mutex::new(None)),
        }
    }

    pub(crate) fn publish(&self, receipt: AppFrameRealization) {
        assert!(!crate::core::app::in_frame_critical_section(), "SPEC-HAL-361: receipt publication must follow the frame critical section");

        // Diagnostics and immutable publication occur after the frame critical section.
        if tracing::enabled!(target: "halcyon::native_geometry", tracing::Level::DEBUG) {
            for surface in receipt.surfaces() {
                tracing::debug!(target: "halcyon::native_geometry",
                    attempt = receipt.attempt_id().sequence(), surface = surface.surface_id().raw(),
                    compile = ?receipt.compile_outcome(), output = surface.output_produced(),
                    submitted = surface.submitted(), present_called = surface.presented_called(),
                    host_tick = ?crate::platform::window::native_geometry_host_tick(),
                    "ordinary frame observation after output settlement");
            }
        }

        let snapshot = Arc::new(receipt);
        *self.latest.lock().expect("frame observer lock poisoned") = Some(snapshot);
    }
}

// Only one unresolved required-text fault is retained per live surface.
#[derive(Clone, Copy)]
enum TextFaultNotice {
    First,
    Changed,
    Recovered(AppFrameAttemptId, FrameEpoch),
}

struct RequiredTextFault {
    first_attempt:         AppFrameAttemptId,
    first_epoch:           FrameEpoch,
    failed_attempt:        AppFrameAttemptId,
    failed_epoch:          FrameEpoch,
    failure:               TextRealizationFailure,
    missing_cluster_count: usize,
    degraded_prepared:     bool,
    complete:              Option<(AppFrameAttemptId, FrameEpoch)>,
    notice:                Option<TextFaultNotice>,
}

// Bounded ordinary-path refusal state, independent of optional observation.
// Entries retain failure metadata, not text or rendering resources.
#[derive(Default)]
pub(crate) struct RequiredTextFaultGuard {
    faults: HashMap<SurfaceId, RequiredTextFault>,
}

impl RequiredTextFaultGuard {
    pub(crate) fn compiled(&mut self, attempt: AppFrameAttemptId, plan: &MultiTargetDrawPlan) {
        for target in plan.targets() {
            if let Some(text) = plan.text_realization(target.surface_id) {
                self.prepared(attempt, *text);
            }
        }
    }

    fn prepared(&mut self, attempt: AppFrameAttemptId, text: SurfaceTextRealization) {
        match *text.outcome() {
            outcome @ (TextRealizationOutcome::Unavailable(_) | TextRealizationOutcome::Degraded { .. }) => {
                let (failure, missing_cluster_count) = match outcome {
                    TextRealizationOutcome::Unavailable(failure) => (failure, 0),
                    TextRealizationOutcome::Degraded {
                        first_failure,
                        missing_cluster_count,
                        ..
                    } => (first_failure, missing_cluster_count),
                    _ => unreachable!(),
                };

                // Degraded preparation can allow output while retaining the unresolved fault.
                let degraded_prepared = text.is_prepared_for_output();
                // INV-361-TEXT-FAULT-EXPLICIT: first allocation follows an actual refusal.
                let fault = self.faults.entry(text.surface_id()).or_insert(RequiredTextFault {
                    first_attempt: attempt,
                    first_epoch: text.frame_epoch(),
                    failed_attempt: attempt,
                    failed_epoch: text.frame_epoch(),
                    failure,
                    missing_cluster_count,
                    degraded_prepared,
                    complete: None,
                    notice: Some(TextFaultNotice::First),
                });

                // Only changed signatures create another notice; repeated failures retain the first identity.
                if fault.failure != failure || fault.missing_cluster_count != missing_cluster_count || fault.degraded_prepared != degraded_prepared {
                    fault.failure = failure;
                    fault.missing_cluster_count = missing_cluster_count;
                    fault.degraded_prepared = degraded_prepared;
                    fault.notice = Some(TextFaultNotice::Changed);
                }

                fault.failed_attempt = attempt;
                fault.failed_epoch = text.frame_epoch();
                fault.complete = None;
            }
            TextRealizationOutcome::Complete { .. } => {
                if let Some(fault) = self.faults.get_mut(&text.surface_id()) {
                    // INV-361-TEXT-FAULT-RETAINED: Compile alone is not recovery.
                    fault.complete = Some((attempt, text.frame_epoch()));
                }
            }
        }
    }

    pub(crate) fn assert_output_allowed(&self, attempt: AppFrameAttemptId, surface: SurfaceId) {
        assert!(!self.refused(attempt, surface), "INV-361-TEXT-FAULT-NO-FALSE-OUTPUT: same-Compile refused surface cannot produce or submit output");
    }

    pub(crate) fn refused(&self, attempt: AppFrameAttemptId, surface: SurfaceId) -> bool {
        self.faults
            .get(&surface)
            .is_some_and(|fault| fault.failed_attempt == attempt && !fault.degraded_prepared)
    }

    pub(crate) fn submitted_and_presented(&mut self, attempt: AppFrameAttemptId, surface: SurfaceId) {
        self.assert_output_allowed(attempt, surface);

        if let Some(fault) = self.faults.get_mut(&surface) {
            if let Some((complete_attempt, epoch)) = fault.complete.filter(|(id, _)| *id == attempt) {
                fault.notice = Some(TextFaultNotice::Recovered(complete_attempt, epoch));
            }
        }
    }

    pub(crate) fn retire(&mut self, surface: SurfaceId) {
        self.faults.remove(&surface);
    }

    pub(crate) fn retain_live_surfaces(&mut self, mut is_live: impl FnMut(SurfaceId) -> bool) {
        self.faults.retain(|surface, _| is_live(*surface));
    }

    pub(crate) fn emit_diagnostics(&mut self) {
        if self.faults.values().any(|fault| fault.notice.is_some()) {
            if let Err(error) = self.write_diagnostics(&mut io::stderr().lock()) {
                tracing::error!(?error, "INV-361-TEXT-FAULT-EXPLICIT: stderr diagnostic write failed");
            }
        }
    }

    pub(crate) fn write_diagnostics(&mut self, writer: &mut impl Write) -> io::Result<()> {
        assert!(!crate::core::app::in_frame_critical_section(), "INV-361-TEXT-FAULT-EXPLICIT: diagnostic must follow the frame critical section");

        // Consume each notice once; recovery removes its fault after the write attempt.
        let mut result = Ok(());
        self.faults.retain(|surface, fault| {
            let Some(notice) = fault.notice.take() else { return true; };

            let (event, attempt, epoch) = match notice {
                TextFaultNotice::First => ("first", fault.failed_attempt, fault.failed_epoch),
                TextFaultNotice::Changed => ("changed", fault.failed_attempt, fault.failed_epoch),
                TextFaultNotice::Recovered(attempt, epoch) => ("recovered", attempt, epoch),
            };

            // No formatted history or per-frame buffer; even a closed stderr cannot cause retries.
            let written = writeln!(writer,
                "INV-361-TEXT-FAULT-EXPLICIT event={event} attempt={attempt:?} surface={surface:?} epoch={epoch:?} first_attempt={:?} first_epoch={:?} primitive={} glyph={:?} reason={:?} disposition={} missing_clusters={}",
                fault.first_attempt, fault.first_epoch, fault.failure.primitive_index,
                fault.failure.glyph_index, fault.failure.reason,
                if fault.degraded_prepared {"Degraded"} else {"Unavailable"}, fault.missing_cluster_count);
            if result.is_ok() { result = written; }

            !matches!(notice, TextFaultNotice::Recovered(..))
        });

        result
    }
}

pub(crate) struct AppFrameAttempts {
    run:      u64,
    sequence: u64,
}

impl AppFrameAttempts {
    pub(crate) fn new() -> Self {
        static NEXT_RUN: AtomicU64 = AtomicU64::new(1);
        let run = NEXT_RUN
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |next| next.checked_add(1))
            .expect("SPEC-HAL-361: application run identity exhausted");

        Self { run, sequence: 0 }
    }

    pub(crate) fn next(&mut self) -> AppFrameAttemptId {
        self.sequence = self
            .sequence
            .checked_add(1)
            .expect("SPEC-HAL-361: application frame attempt identity exhausted");

        AppFrameAttemptId {
            run:      self.run,
            sequence: self.sequence,
        }
    }
}

// Allocated only for opted-in canonical observation; required faults have their own guard.
pub(crate) struct AppFrameRecorder {
    receipt:     AppFrameRealization,
    #[cfg(feature = "test-harness")]
    spatial_hud: Vec<(SurfaceId, Arc<crate::renderer::wgpu_renderer::spatial_hud::SpatialHudWork>)>,
}

impl AppFrameRecorder {
    pub(crate) fn snapshot(&self) -> AppFrameRealization {
        self.receipt.clone()
    }

    pub(crate) fn new(attempt_id: AppFrameAttemptId, surfaces: impl Iterator<Item = SurfaceId>) -> Self {
        Self {
            #[cfg(feature = "test-harness")]
            spatial_hud:                                  Vec::new(),
            receipt:                                      AppFrameRealization {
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

        // Copy each surface's exact Compile result before output consumes the plan.
        for surface in &mut self.receipt.surfaces {
            surface.text_realization = compiled.text_realization(surface.surface_id).copied();
            #[cfg(feature = "test-harness")]
            if let Some(data) = compiled.surface_compiled_data(surface.surface_id) {
                surface.ordinary_draw_counts = (
                    data.frame_batches
                        .batches
                        .iter()
                        .filter(|batch| batch.key.pipeline == crate::renderer::batcher::PipelineId::Image)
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

    pub(crate) fn compiled_frame(&mut self, frame: &crate::renderer::sdf_frame_custody::SdfCompiledFrame) {
        self.compiled(frame.plan());
        #[cfg(feature = "test-harness")]
        self.spatial_hud.extend(frame.companion_work().map(|(surface, work)| (surface, work.clone())));
    }

    #[cfg(feature = "test-harness")]
    pub(crate) fn observe_submitted_hud_for_test_harness(&mut self, renderer: &crate::renderer::wgpu_renderer::WgpuRenderer) {
        if self.spatial_hud.is_empty() {
            return;
        }

        let gpu = renderer.gpu_resources();
        for (id, work) in self.spatial_hud.drain(..) {
            let surface = self.receipt.surfaces.iter_mut().find(|surface| surface.surface_id == id).unwrap();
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

        assert!(surface.text_realization.is_some_and(|text| text.is_prepared_for_output()), "SPEC-HAL-361: output requires qualified surface text preparation");

        surface.output_produced = true;
    }

    pub(crate) fn submitted_and_presented(&mut self, surface_id: SurfaceId) {
        let surface = self
            .receipt
            .surfaces
            .iter_mut()
            .find(|surface| surface.surface_id == surface_id)
            .expect("SPEC-HAL-361: submitted surface absent from attempt");

        assert!(surface.output_produced, "SPEC-HAL-361: submission requires an actual output");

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
    use crate::core::{
        app::{AppConfig, AppContext},
        theme::Theme,
    };
    #[test]
    fn frosted_compile_pending_receipt_is_distinct_and_has_no_output() {
        let identity = crate::renderer::RendererPreparationIdentity::new(Arc::new(()));
        identity.add_scope();
        let surface = SurfaceId::test_id(385);
        let mut attempts = AppFrameAttempts::new();
        let mut recorder = AppFrameRecorder::new(attempts.next(), [surface].into_iter());
        recorder.unavailable(AppFrameCompileOutcome::Pending(identity.clone()));
        let pending = recorder.snapshot();
        assert_eq!(pending.compile_outcome(), &AppFrameCompileOutcome::Pending(identity.clone()));
        let record = pending.surface(surface).unwrap();
        assert!(record.text_realization().is_none());
        assert!(!record.output_produced() && !record.submitted() && !record.presented_called());
        identity.finish_scope(false);
        assert_eq!(pending.compile_outcome(), &AppFrameCompileOutcome::Pending(identity));
        assert_ne!(pending.compile_outcome(), &AppFrameCompileOutcome::NoTargets);
        assert_ne!(pending.compile_outcome(), &AppFrameCompileOutcome::Failed(crate::renderer::RendererSurfaceError::OutOfMemory.into()));
    }

    fn failed_text(surface: SurfaceId, epoch: u64, primitive: usize) -> SurfaceTextRealization {
        SurfaceTextRealization::new(
            surface,
            FrameEpoch(epoch),
            TextRealizationOutcome::Unavailable(TextRealizationFailure {
                primitive_index: primitive,
                glyph_index:     Some(0),
                reason:          crate::renderer::TextRealizationFailureReason::MissingGlyph,
            }),
        )
    }

    fn complete_text(surface: SurfaceId, epoch: u64) -> SurfaceTextRealization {
        SurfaceTextRealization::new(
            surface,
            FrameEpoch(epoch),
            TextRealizationOutcome::Complete {
                primitive_count:    1,
                glyph_count:        1,
                no_ink_glyph_count: 0,
            },
        )
    }

    #[test]
    fn frame_realization_required_fault_without_observer_retains_and_deduplicates() {
        let context = AppContext::new(Theme::default());
        assert!(context.frame_realization_observer().is_none());
        let mut guard = RequiredTextFaultGuard::default();
        let mut attempts = AppFrameAttempts::new();
        let surface = SurfaceId::test_id(361);
        let first = attempts.next();
        guard.prepared(first, failed_text(surface, 7, 14));
        let mut output = Vec::new();
        guard.write_diagnostics(&mut output).unwrap();
        assert_eq!(String::from_utf8(output).unwrap().lines().count(), 1);
        for epoch in 8..1008 {
            // An unchanged/deferred attempt has no compiled evidence and leaves the guard alone.
            let _skipped = attempts.next();
            guard.prepared(attempts.next(), failed_text(surface, epoch, 14));
            let mut output = Vec::new();
            guard.write_diagnostics(&mut output).unwrap();
            assert!(output.is_empty());
        }
        let fault = &guard.faults[&surface];
        assert_eq!(fault.first_attempt, first);
        assert_eq!(fault.first_epoch, FrameEpoch(7));
        assert_eq!(guard.faults.len(), 1);
    }

    #[test]
    fn frame_realization_required_fault_change_and_submit_only_recovery() {
        let mut guard = RequiredTextFaultGuard::default();
        let mut attempts = AppFrameAttempts::new();
        let surface = SurfaceId::test_id(361);
        let first = attempts.next();
        guard.prepared(first, failed_text(surface, 1, 14));
        guard.write_diagnostics(&mut Vec::new()).unwrap();
        let changed = attempts.next();
        guard.prepared(changed, failed_text(surface, 2, 17));
        let mut output = Vec::new();
        guard.write_diagnostics(&mut output).unwrap();
        assert!(String::from_utf8(output).unwrap().contains("event=changed"));
        assert_eq!(guard.faults[&surface].first_attempt, first);
        let complete = attempts.next();
        guard.prepared(complete, complete_text(surface, 3));
        guard.assert_output_allowed(complete, surface);
        let mut output = Vec::new();
        guard.write_diagnostics(&mut output).unwrap();
        assert!(output.is_empty());
        assert_eq!(guard.faults.len(), 1, "Complete without submit is not recovery");
        let _skipped = attempts.next();
        guard.write_diagnostics(&mut output).unwrap();
        assert!(output.is_empty());
        guard.submitted_and_presented(complete, surface);
        guard.write_diagnostics(&mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert_eq!(output.lines().count(), 1);
        assert!(output.contains("event=recovered"));
        assert!(output.contains("primitive=17"));
        assert!(guard.faults.is_empty());
    }

    #[test]
    fn frame_realization_required_fault_surfaces_and_retirement_are_independent() {
        let mut guard = RequiredTextFaultGuard::default();
        let attempt = AppFrameAttempts::new().next();
        let failed = SurfaceId::test_id(361);
        let healthy = SurfaceId::test_id(362);
        guard.prepared(attempt, failed_text(failed, 1, 14));
        guard.prepared(attempt, complete_text(healthy, 1));
        assert!(guard.refused(attempt, failed));
        assert!(!guard.refused(attempt, healthy));
        guard.assert_output_allowed(attempt, healthy);
        guard.submitted_and_presented(attempt, healthy);
        assert_eq!(guard.faults.len(), 1);
        guard.write_diagnostics(&mut Vec::new()).unwrap();
        guard.retire(failed);
        let mut output = Vec::new();
        guard.write_diagnostics(&mut output).unwrap();
        assert!(output.is_empty());
        assert!(guard.faults.is_empty());
        guard.prepared(attempt, failed_text(failed, 1, 14));
        guard.retain_live_surfaces(|surface| surface == healthy);
        assert!(guard.faults.is_empty(), "retirement through any compositor owner removes custody");
    }

    #[test]
    fn frame_realization_required_fault_healthy_frames_have_no_guard_history() {
        let mut guard = RequiredTextFaultGuard::default();
        let mut attempts = AppFrameAttempts::new();
        let surface = SurfaceId::test_id(361);
        for epoch in 0..1000 {
            let attempt = attempts.next();
            guard.prepared(attempt, complete_text(surface, epoch));
            guard.assert_output_allowed(attempt, surface);
            guard.submitted_and_presented(attempt, surface);
        }
        assert!(guard.faults.is_empty());
        assert_eq!(guard.faults.capacity(), 0);
    }

    #[test]
    #[should_panic(expected = "INV-361-TEXT-FAULT-NO-FALSE-OUTPUT")]
    fn frame_realization_required_fault_contradictory_output_panics_without_observer() {
        let mut guard = RequiredTextFaultGuard::default();
        let attempt = AppFrameAttempts::new().next();
        let surface = SurfaceId::test_id(361);
        guard.prepared(attempt, failed_text(surface, 1, 14));
        guard.assert_output_allowed(attempt, surface);
    }

    #[test]
    #[should_panic(expected = "INV-361-TEXT-FAULT-NO-FALSE-OUTPUT")]
    fn frame_realization_required_fault_contradictory_submit_panics_without_observer() {
        let mut guard = RequiredTextFaultGuard::default();
        let attempt = AppFrameAttempts::new().next();
        let surface = SurfaceId::test_id(361);
        guard.prepared(attempt, failed_text(surface, 1, 14));
        guard.submitted_and_presented(attempt, surface);
    }

    #[test]
    #[should_panic(expected = "INV-361-TEXT-FAULT-NO-FALSE-OUTPUT")]
    fn frame_realization_unprepared_degraded_claim_cannot_produce_output() {
        let mut guard = RequiredTextFaultGuard::default();
        let attempt = AppFrameAttempts::new().next();
        let surface = SurfaceId::test_id(361);
        guard.prepared(
            attempt,
            SurfaceTextRealization::new(
                surface,
                FrameEpoch(1),
                TextRealizationOutcome::Degraded {
                    primitive_count:       1,
                    glyph_count:           2,
                    no_ink_glyph_count:    0,
                    missing_cluster_count: 1,
                    first_failure:         TextRealizationFailure {
                        primitive_index: 0,
                        glyph_index:     Some(0),
                        reason:          crate::renderer::TextRealizationFailureReason::MissingGlyph,
                    },
                },
            ),
        );
        guard.assert_output_allowed(attempt, surface);
    }

    #[test]
    fn frame_realization_opt_in_starts_without_a_receipt() {
        let context = AppContext::new(Theme::default());
        assert!(context.frame_realization_observer().is_none());
        let (_, observer) = AppConfig::default().with_frame_realization_observer();
        assert!(observer.latest().is_none());
        assert!(observer.clone().latest().is_none());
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
        assert_eq!(held.compile_outcome(), &AppFrameCompileOutcome::SceneUnchanged);
        assert_eq!(reader.latest().unwrap().attempt_id(), latest);
        assert_eq!(latest.sequence() - first.sequence(), 2);
        assert_ne!(first, skipped);
        assert_ne!(first, latest);
        let other_run = AppFrameAttempts::new().next();
        assert_eq!(other_run.sequence(), first.sequence());
        assert_ne!(other_run, first);
        drop(held);
        assert!(weak.upgrade().is_none(), "observer must not retain overwritten history");
    }

    #[test]
    fn frame_realization_unavailable_compile_never_claims_text_or_output() {
        let mut attempts = AppFrameAttempts::new();
        for outcome in [
            AppFrameCompileOutcome::SceneUnchanged,
            AppFrameCompileOutcome::LayoutDeferred,
            AppFrameCompileOutcome::NoTargets,
            AppFrameCompileOutcome::Failed(crate::renderer::RendererSurfaceError::Timeout.into()),
        ] {
            let mut recorder = AppFrameRecorder::new(attempts.next(), [SurfaceId::test_id(361)].into_iter());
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
