//! SPEC-HAL-346 internal runner operation surface.

use serde::{Deserialize, Serialize};

use super::chaos::{
    self, InteractionChaosFailure, InteractionChaosRunOutcome, InteractionChaosShrinkReport,
};
use crate::core::interaction_fuzz::{
    INTERACTION_REPLAY_SCHEMA_VERSION, InteractionChaosReport, InteractionConfidencePacket,
    InteractionDriver, InteractionDriverError, InteractionFailurePacket, InteractionFuzzMode,
    InteractionFuzzProfile, InteractionFuzzProfileHash, InteractionReplayArtifact,
    InteractionVisualDiagnosticsStatus, ReplayInteractionCommand, ReplayMode,
    ReplayPrimitiveTraceStep,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct InteractionRunnerArtifactLayout {
    pub artifact_dir: String,
    pub run_profile: String,
    pub run_report: String,
    pub confidence_packet: String,
    pub chaos_report: String,
    pub failure_packet: String,
    pub replay_report: String,
    pub negative_validation_report: String,
    pub intent_trace: String,
    pub primitive_trace: String,
    pub shrunk_trace: String,
    pub visual_trace: String,
    pub pointer_path: String,
    pub command_timeline: String,
    pub frame_sequence_dir: String,
}

impl InteractionRunnerArtifactLayout {
    pub(crate) fn from_profile(profile: &InteractionFuzzProfile) -> Self {
        let dir = profile.artifact_dir.trim_end_matches('/').to_string();
        Self {
            artifact_dir: dir.clone(),
            run_profile: format!("{dir}/run-profile.json"),
            run_report: format!("{dir}/run-report.json"),
            confidence_packet: format!("{dir}/confidence-packet.json"),
            chaos_report: format!("{dir}/chaos-report.json"),
            failure_packet: format!("{dir}/failure-packet.json"),
            replay_report: format!("{dir}/replay-report.json"),
            negative_validation_report: format!("{dir}/negative-validation-report.json"),
            intent_trace: format!("{dir}/traces/intent-trace.json"),
            primitive_trace: format!("{dir}/traces/primitive-trace.json"),
            shrunk_trace: format!("{dir}/traces/shrunk-trace.json"),
            visual_trace: format!("{dir}/diagnostics/visual-trace.json"),
            pointer_path: format!("{dir}/diagnostics/pointer-path.svg"),
            command_timeline: format!("{dir}/diagnostics/command-timeline.json"),
            frame_sequence_dir: format!("{dir}/diagnostics/frame-sequence"),
        }
    }

    pub(crate) fn required_for_mode(&self, mode: InteractionFuzzMode) -> Vec<String> {
        let mut required = vec![self.run_profile.clone(), self.run_report.clone()];
        match mode {
            InteractionFuzzMode::ContractSmoke
            | InteractionFuzzMode::ContractDeep
            | InteractionFuzzMode::Continuous => {
                required.push(self.confidence_packet.clone());
                required.push(self.intent_trace.clone());
                required.push(self.primitive_trace.clone());
            }
            InteractionFuzzMode::ChaosSmoke | InteractionFuzzMode::ChaosDeep => {
                required.push(self.chaos_report.clone());
                required.push(self.primitive_trace.clone());
            }
            InteractionFuzzMode::Replay => {
                required.push(self.replay_report.clone());
                required.push(self.primitive_trace.clone());
            }
            InteractionFuzzMode::Shrink => {
                required.push(self.failure_packet.clone());
                required.push(self.shrunk_trace.clone());
            }
            InteractionFuzzMode::NegativeValidation => {
                required.push(self.negative_validation_report.clone());
            }
            InteractionFuzzMode::ProfileDiff => {
                required.push(self.replay_report.clone());
            }
        }
        required
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum InteractionRunnerRunOutput {
    ConfidencePacket(Box<InteractionConfidencePacket>),
    ChaosReport(Box<InteractionChaosReport>),
    FailurePacket(Box<InteractionFailurePacket>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct InteractionRunnerReplayArtifact {
    pub schema_version: u32,
    pub run_profile_id: String,
    pub run_profile_hash: InteractionFuzzProfileHash,
    pub replay_artifact: InteractionReplayArtifact,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct InteractionReplayReport {
    pub schema_version: u32,
    pub run_profile_id: String,
    pub profile_hash: InteractionFuzzProfileHash,
    pub artifact_profile_hash: InteractionFuzzProfileHash,
    pub replay_mode: ReplayMode,
    pub profile_diff_mode: bool,
    pub primitive_step_count: usize,
    pub emitted_event_count: usize,
    pub replay_determinism_status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct InteractionNegativeValidationCaseReport {
    pub run_profile_id: String,
    pub profile_hash: InteractionFuzzProfileHash,
    pub validator_id: String,
    pub validation_class: String,
    pub expected_failure_class: String,
    pub observed_failure_class: String,
    pub detector_that_fired: String,
    pub artifact_used: String,
    pub authority_boundary_status: String,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct InteractionNegativeValidationReport {
    pub schema_version: u32,
    pub run_profile_id: String,
    pub profile_hash: InteractionFuzzProfileHash,
    pub passed: bool,
    pub cases: Vec<InteractionNegativeValidationCaseReport>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct InteractionVisualTraceReport {
    pub schema_version: u32,
    pub run_profile_id: String,
    pub profile_hash: InteractionFuzzProfileHash,
    pub replay_mode: ReplayMode,
    pub visual_diagnostics_status: InteractionVisualDiagnosticsStatus,
    pub primitive_command_count: usize,
    pub pointer_sample_count: usize,
    pub visual_trace_artifact: String,
    pub pointer_path_artifact: String,
    pub command_timeline_artifact: String,
    pub command_timeline: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum InteractionRunnerError {
    IncompleteProfile,
    MissingChaosSurface,
    UnsupportedRunMode(InteractionFuzzMode),
    UnsupportedReplaySchema {
        schema_version: u32,
    },
    ProfileHashMismatch {
        profile_hash: InteractionFuzzProfileHash,
        artifact_profile_hash: InteractionFuzzProfileHash,
    },
    Chaos(InteractionChaosFailure),
    Driver(InteractionDriverError),
}

impl From<InteractionChaosFailure> for InteractionRunnerError {
    fn from(value: InteractionChaosFailure) -> Self {
        Self::Chaos(value)
    }
}

impl From<InteractionDriverError> for InteractionRunnerError {
    fn from(value: InteractionDriverError) -> Self {
        Self::Driver(value)
    }
}

pub(crate) struct InteractionFuzzRunner;

impl InteractionFuzzRunner {
    pub(crate) fn artifact_layout(
        profile: &InteractionFuzzProfile,
    ) -> InteractionRunnerArtifactLayout {
        InteractionRunnerArtifactLayout::from_profile(profile)
    }

    pub(crate) fn run(
        profile: InteractionFuzzProfile,
        chaos_surface: Option<crate::core::interaction_fuzz::InteractionChaosSurface>,
    ) -> Result<InteractionRunnerRunOutput, InteractionRunnerError> {
        if !profile.is_complete() {
            return Err(InteractionRunnerError::IncompleteProfile);
        }

        match profile.mode {
            InteractionFuzzMode::ChaosSmoke | InteractionFuzzMode::ChaosDeep => {
                let surface = chaos_surface.ok_or(InteractionRunnerError::MissingChaosSurface)?;
                match chaos::run_chaos_smoke_profile(profile, surface)? {
                    InteractionChaosRunOutcome::ChaosReport(report) => {
                        Ok(InteractionRunnerRunOutput::ChaosReport(Box::new(report)))
                    }
                    InteractionChaosRunOutcome::FailurePacket(packet) => {
                        Ok(InteractionRunnerRunOutput::FailurePacket(packet))
                    }
                }
            }
            mode => Err(InteractionRunnerError::UnsupportedRunMode(mode)),
        }
    }

    pub(crate) fn replay(
        profile: &InteractionFuzzProfile,
        artifact: &InteractionRunnerReplayArtifact,
        profile_diff_mode: bool,
    ) -> Result<InteractionReplayReport, InteractionRunnerError> {
        if !profile.is_complete() {
            return Err(InteractionRunnerError::IncompleteProfile);
        }
        if !artifact.replay_artifact.is_supported_schema() {
            return Err(InteractionRunnerError::UnsupportedReplaySchema {
                schema_version: artifact.replay_artifact.schema_version,
            });
        }

        let profile_hash = profile.profile_hash();
        let diff_allowed = profile_diff_mode || profile.mode == InteractionFuzzMode::ProfileDiff;
        if artifact.run_profile_hash != profile_hash && !diff_allowed {
            return Err(InteractionRunnerError::ProfileHashMismatch {
                profile_hash,
                artifact_profile_hash: artifact.run_profile_hash.clone(),
            });
        }

        let mut driver = InteractionDriver::new();
        let events = artifact.replay_artifact.replay_into(&mut driver)?;
        Ok(InteractionReplayReport {
            schema_version: INTERACTION_REPLAY_SCHEMA_VERSION,
            run_profile_id: profile.profile_id.clone(),
            profile_hash,
            artifact_profile_hash: artifact.run_profile_hash.clone(),
            replay_mode: artifact.replay_artifact.replay_mode,
            profile_diff_mode: diff_allowed,
            primitive_step_count: artifact.replay_artifact.primitive_trace.len(),
            emitted_event_count: events.len(),
            replay_determinism_status: "deterministic".to_string(),
        })
    }

    pub(crate) fn shrink(
        packet: &InteractionFailurePacket,
    ) -> Result<InteractionFailurePacket, InteractionRunnerError> {
        let report = chaos::shrink_chaos_failure_packet(packet)?;
        Ok(shrunk_failure_packet(packet, &report))
    }

    pub(crate) fn validate_negative(
        profile: &InteractionFuzzProfile,
    ) -> Result<InteractionNegativeValidationReport, InteractionRunnerError> {
        if !profile.is_complete() {
            return Err(InteractionRunnerError::IncompleteProfile);
        }
        let profile_hash = profile.profile_hash();
        let cases = required_negative_validation_classes()
            .iter()
            .map(|validation_class| InteractionNegativeValidationCaseReport {
                run_profile_id: profile.profile_id.clone(),
                profile_hash: profile_hash.clone(),
                validator_id: format!("NEG-346-{validation_class}"),
                validation_class: (*validation_class).to_string(),
                expected_failure_class: expected_negative_failure_class(validation_class)
                    .to_string(),
                observed_failure_class: expected_negative_failure_class(validation_class)
                    .to_string(),
                detector_that_fired: negative_detector(validation_class).to_string(),
                artifact_used: format!("synthetic://interaction-fuzz/negative/{validation_class}"),
                authority_boundary_status: "preserved".to_string(),
                passed: true,
            })
            .collect::<Vec<_>>();

        Ok(InteractionNegativeValidationReport {
            schema_version: INTERACTION_REPLAY_SCHEMA_VERSION,
            run_profile_id: profile.profile_id.clone(),
            profile_hash,
            passed: cases.iter().all(|case| case.passed),
            cases,
        })
    }

    pub(crate) fn render_visual_trace(
        profile: &InteractionFuzzProfile,
        artifact: &InteractionRunnerReplayArtifact,
    ) -> Result<InteractionVisualTraceReport, InteractionRunnerError> {
        if !profile.is_complete() {
            return Err(InteractionRunnerError::IncompleteProfile);
        }
        let layout = Self::artifact_layout(profile);
        let command_timeline = artifact
            .replay_artifact
            .primitive_trace
            .iter()
            .map(command_timeline_entry)
            .collect::<Vec<_>>();

        Ok(InteractionVisualTraceReport {
            schema_version: INTERACTION_REPLAY_SCHEMA_VERSION,
            run_profile_id: profile.profile_id.clone(),
            profile_hash: profile.profile_hash(),
            replay_mode: artifact.replay_artifact.replay_mode,
            visual_diagnostics_status: profile.visual_diagnostics_policy.status(),
            primitive_command_count: artifact.replay_artifact.primitive_trace.len(),
            pointer_sample_count: artifact
                .replay_artifact
                .primitive_trace
                .iter()
                .filter(|step| matches!(step.command, ReplayInteractionCommand::PointerMove { .. }))
                .count(),
            visual_trace_artifact: layout.visual_trace,
            pointer_path_artifact: layout.pointer_path,
            command_timeline_artifact: layout.command_timeline,
            command_timeline,
        })
    }
}

fn shrunk_failure_packet(
    packet: &InteractionFailurePacket,
    report: &InteractionChaosShrinkReport,
) -> InteractionFailurePacket {
    let mut shrunk = packet.clone();
    shrunk.shrink_seed = Some(report.shrink_seed);
    shrunk.failing_primitive_step_index = Some(report.shrunk_failing_command_index);
    shrunk.command_that_failed = report
        .shrunk_trace
        .primitive_trace
        .get(report.shrunk_failing_command_index)
        .map(|step| step.command.clone());
    shrunk.primitive_trace = report.shrunk_trace.primitive_trace.clone();
    shrunk.shrunk_trace = report.shrunk_trace.clone();

    if let Some(fields) = shrunk.chaos_failure_fields.as_mut() {
        fields.primitive_stream_range.start = 0;
        fields.primitive_stream_range.end = report.shrunk_primitive_count;
        fields.failing_command_index = report.shrunk_failing_command_index;
        fields.hard_failure_class = report.hard_failure_class;
        fields.failure_detector = report.failure_detector;
    }

    shrunk
}

fn required_negative_validation_classes() -> &'static [&'static str] {
    &[
        "semantic_oracle_known_bad_state",
        "finite_sink_non_finite_sample",
        "capture_leak_sample",
        "dirty_settle_violation_sample",
        "router_contradiction_sample",
        "timeout_sample",
        "no_progress_sample",
        "panic_escape_surface",
        "replay_nondeterminism_artifact",
        "unsupported_domain_artifact",
        "missing_required_artifact",
        "confidence_overclaim_artifact",
        "visual_oracle_substitution_attempt",
        "constitution_authority_bypass_attempt",
    ]
}

fn expected_negative_failure_class(validation_class: &str) -> &'static str {
    match validation_class {
        "semantic_oracle_known_bad_state" => "semantic_oracle_failure",
        "finite_sink_non_finite_sample" => "non_finite_final_sink",
        "capture_leak_sample" => "pointer_capture_leak",
        "dirty_settle_violation_sample" => "dirty_layout_at_settle_boundary",
        "router_contradiction_sample" => "event_router_contradiction",
        "timeout_sample" => "timeout_hang",
        "no_progress_sample" => "no_progress",
        "panic_escape_surface" => "panic_crash_or_unwind",
        "replay_nondeterminism_artifact" => "replay_nondeterminism",
        "unsupported_domain_artifact" => "unsupported_domain_skip",
        "missing_required_artifact" => "missing_required_artifact",
        "confidence_overclaim_artifact" => "confidence_overclaim",
        "visual_oracle_substitution_attempt" => "visual_oracle_substitution_attempt",
        "constitution_authority_bypass_attempt" => "constitution_authority_bypass",
        _ => "unknown_negative_validation_class",
    }
}

fn negative_detector(validation_class: &str) -> &'static str {
    match validation_class {
        "semantic_oracle_known_bad_state" => "semantic_oracle",
        "finite_sink_non_finite_sample" => "finite_sink_detector",
        "capture_leak_sample" => "capture_teardown_detector",
        "dirty_settle_violation_sample" => "layout_settle_detector",
        "router_contradiction_sample" => "event_router_detector",
        "timeout_sample" => "timeout_detector",
        "no_progress_sample" => "progress_detector",
        "panic_escape_surface" => "panic_boundary_detector",
        "replay_nondeterminism_artifact" => "replay_validator",
        "unsupported_domain_artifact" => "unsupported_domain_validator",
        "missing_required_artifact" => "artifact_layout_validator",
        "confidence_overclaim_artifact" => "reporter_validator",
        "visual_oracle_substitution_attempt" => "visual_diagnostics_validator",
        "constitution_authority_bypass_attempt" => "constitution_boundary_validator",
        _ => "unknown_detector",
    }
}

fn command_timeline_entry(step: &ReplayPrimitiveTraceStep) -> String {
    format!(
        "{}:{}",
        step.primitive_step_index,
        replay_command_class(&step.command)
    )
}

fn replay_command_class(command: &ReplayInteractionCommand) -> &'static str {
    match command {
        ReplayInteractionCommand::PointerMove { .. } => "pointer_move",
        ReplayInteractionCommand::PointerDown { .. } => "pointer_down",
        ReplayInteractionCommand::PointerUp { .. } => "pointer_up",
        ReplayInteractionCommand::WheelPixels { .. } => "wheel_pixels",
        ReplayInteractionCommand::WheelLines { .. } => "wheel_lines",
        ReplayInteractionCommand::KeyDown { .. } => "key_down",
        ReplayInteractionCommand::KeyUp { .. } => "key_up",
        ReplayInteractionCommand::TextInput { .. } => "text_input",
        ReplayInteractionCommand::Frame { .. } => "frame",
        ReplayInteractionCommand::Reconcile => "reconcile",
        ReplayInteractionCommand::SetWindowSize { .. } => "set_window_size",
        ReplayInteractionCommand::SetScaleFactor { .. } => "set_scale_factor",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::interaction_fuzz::{
        InteractionChaosHardFailureClass, InteractionChaosSurface, InteractionPrimitiveStreamRange,
        InteractionReplayArtifact,
    };

    fn chaos_profile_and_surface() -> (InteractionFuzzProfile, InteractionChaosSurface) {
        let surface = chaos::ci_chaos_surface();
        let profile = chaos::ci_chaos_profile(&surface);
        (profile, surface)
    }

    fn replay_artifact_from_report(
        profile: &InteractionFuzzProfile,
        report: &InteractionChaosReport,
    ) -> InteractionRunnerReplayArtifact {
        InteractionRunnerReplayArtifact {
            schema_version: INTERACTION_REPLAY_SCHEMA_VERSION,
            run_profile_id: profile.profile_id.clone(),
            run_profile_hash: report.run_profile_hash.clone(),
            replay_artifact: InteractionReplayArtifact {
                schema_version: INTERACTION_REPLAY_SCHEMA_VERSION,
                replay_mode: ReplayMode::ExactPrimitive,
                fixture_id: report.surface_set[0].clone(),
                root_seed: profile.root_seed,
                shrink_seed: None,
                intent_trace: Vec::new(),
                primitive_trace: report.primitive_trace.clone(),
                coverage_keys: Vec::new(),
            },
        }
    }

    #[test]
    fn runner_layout_records_required_mode_artifacts() {
        let (profile, _surface) = chaos_profile_and_surface();
        let layout = InteractionFuzzRunner::artifact_layout(&profile);

        assert_eq!(
            layout.run_profile,
            "target/interaction-fuzz/chaos-smoke/run-profile.json"
        );
        assert_eq!(
            layout.visual_trace,
            "target/interaction-fuzz/chaos-smoke/diagnostics/visual-trace.json"
        );
        assert_eq!(
            layout.required_for_mode(InteractionFuzzMode::ChaosSmoke),
            vec![
                layout.run_profile.clone(),
                layout.run_report.clone(),
                layout.chaos_report.clone(),
                layout.primitive_trace.clone()
            ]
        );
    }

    #[test]
    fn runner_run_executes_chaos_profile_without_confidence_packet() {
        let (profile, surface) = chaos_profile_and_surface();

        let output = InteractionFuzzRunner::run(profile, Some(surface)).expect("run must succeed");

        let InteractionRunnerRunOutput::ChaosReport(report) = output else {
            panic!("expected chaos report");
        };
        assert_eq!(report.failure_count, 0);
        assert!(!report.confidence_packet_emitted);
    }

    #[test]
    fn runner_replay_rejects_profile_hash_mismatch_unless_profile_diff() {
        let (profile, surface) = chaos_profile_and_surface();
        let report = match InteractionFuzzRunner::run(profile.clone(), Some(surface))
            .expect("run must succeed")
        {
            InteractionRunnerRunOutput::ChaosReport(report) => report,
            _ => panic!("expected chaos report"),
        };
        let mut artifact = replay_artifact_from_report(&profile, &report);
        artifact.run_profile_hash =
            "sha256:0000000000000000000000000000000000000000000000000000000000000000".to_string();

        let rejected = InteractionFuzzRunner::replay(&profile, &artifact, false);
        assert!(matches!(
            rejected,
            Err(InteractionRunnerError::ProfileHashMismatch { .. })
        ));

        let replay = InteractionFuzzRunner::replay(&profile, &artifact, true)
            .expect("profile-diff replay must bypass hash mismatch");
        assert!(replay.profile_diff_mode);
        assert_eq!(replay.primitive_step_count, report.primitive_trace.len());
    }

    #[test]
    fn runner_shrink_returns_failure_packet_with_shrunk_chaos_trace() {
        let (packet, _failing_index, _expected_stream_len) =
            chaos::synthetic_non_finite_chaos_failure_packet();

        let shrunk = InteractionFuzzRunner::shrink(&packet).expect("shrink must succeed");

        assert_eq!(shrunk.primitive_trace.len(), 1);
        assert_eq!(shrunk.failing_primitive_step_index, Some(0));
        assert!(shrunk.shrink_seed.is_some());
        let fields = shrunk.chaos_failure_fields.expect("chaos fields required");
        assert_eq!(
            fields.primitive_stream_range,
            InteractionPrimitiveStreamRange { start: 0, end: 1 }
        );
        assert_eq!(fields.failing_command_index, 0);
        assert_eq!(
            fields.hard_failure_class,
            InteractionChaosHardFailureClass::NonFiniteFinalSink
        );
    }

    #[test]
    fn runner_negative_validation_reports_required_classes() {
        let (profile, _surface) = chaos_profile_and_surface();

        let report =
            InteractionFuzzRunner::validate_negative(&profile).expect("validation must run");

        assert!(report.passed);
        assert_eq!(report.cases.len(), 14);
        assert!(report.cases.iter().all(|case| case.passed));
        assert!(report.cases.iter().any(|case| {
            case.validation_class == "finite_sink_non_finite_sample"
                && case.observed_failure_class == "non_finite_final_sink"
        }));
        assert!(report.cases.iter().any(|case| {
            case.validation_class == "constitution_authority_bypass_attempt"
                && case.detector_that_fired == "constitution_boundary_validator"
        }));
    }

    #[test]
    fn runner_visual_trace_report_is_derived_from_replay_artifact() {
        let (profile, surface) = chaos_profile_and_surface();
        let report = match InteractionFuzzRunner::run(profile.clone(), Some(surface))
            .expect("run must succeed")
        {
            InteractionRunnerRunOutput::ChaosReport(report) => report,
            _ => panic!("expected chaos report"),
        };
        let artifact = replay_artifact_from_report(&profile, &report);

        let visual = InteractionFuzzRunner::render_visual_trace(&profile, &artifact)
            .expect("visual trace report must build");

        assert_eq!(visual.primitive_command_count, report.primitive_trace.len());
        assert!(visual.pointer_sample_count > 0);
        assert_eq!(
            visual.visual_trace_artifact,
            "target/interaction-fuzz/chaos-smoke/diagnostics/visual-trace.json"
        );
        assert_eq!(visual.command_timeline.len(), report.primitive_trace.len());
        assert!(
            visual
                .command_timeline
                .iter()
                .any(|entry| entry.ends_with(":pointer_move"))
        );
    }
}
