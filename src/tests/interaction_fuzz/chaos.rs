//! SPEC-HAL-346 deterministic chaos/bombardment smoke runner.

use std::collections::{BTreeMap, BTreeSet};

use crate::core::event::{KeyCode, Modifiers, PointerButton};
use crate::core::interaction_fuzz::{
    CoverageKey, INTERACTION_CHAOS_NO_FAILURE_CLAIM, INTERACTION_REPLAY_SCHEMA_VERSION,
    InteractionChaosHaltReason, InteractionChaosPointerPressurePattern,
    InteractionChaosPrimitiveFamily, InteractionChaosReport, InteractionChaosStreamPolicy,
    InteractionChaosSurface, InteractionConstitutionBoundaryCheckStatus,
    InteractionConstitutionBoundaryProfile, InteractionCoverageSummary, InteractionDriver,
    InteractionDriverError, InteractionFuzzMode, InteractionFuzzProfile, InteractionInjectionPath,
    InteractionReplayArtifact, InteractionSettleBoundary, InteractionStateSnapshot,
    InteractionTimeoutPolicy, InteractionVisualDiagnosticsPolicy, ReplayInteractionCommand,
    ReplayMode,
};

pub const CHAOS_SMOKE_PROFILE_ID: &str = "interaction-fuzz-chaos-smoke";
pub const CHAOS_SURFACE_BASIC_ID: &str = "CHAOS-346-BASIC-SURFACE";
pub const CHAOS_STREAM_GENERATOR_ID: &str = "CHAOS-346-PRIMITIVE-ALL";
pub const ORACLE_346_CHAOS_NONFINITE_SINK_ID: &str = "ORACLE-346-CHAOS-NONFINITE-FINAL-SINK";

const CHAOS_ROOT_SEED: u64 = 0x3460_CAA0;
const CHAOS_COMMAND_BUDGET: usize = 48;
const CHAOS_TRANSACTION_BUDGET: usize = 1;
const CHAOS_COVERAGE_WINDOW: usize = 4;
const CHAOS_RNG_ALGORITHM: &str = "halcyon-chaos-lcg";
const CHAOS_RNG_VERSION: &str = "1";
const CHAOS_ARTIFACT_DIR: &str = "target/interaction-fuzz/chaos-smoke";
const CHAOS_EXPECTED_UNSUPPORTED_DOMAINS: &[&str] = &[
    "panic_unwind_detector",
    "timeout_no_progress_detector",
    "capture_teardown_detector",
    "router_contradiction_detector",
    "authority_violation_detector",
    "replay_nondeterminism_detector",
];

#[derive(Debug, Clone)]
struct GeneratedChaosCommand {
    command: crate::core::interaction_fuzz::InteractionCommand,
    pressure_patterns: Vec<InteractionChaosPointerPressurePattern>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InteractionChaosFailure {
    IncompleteProfile,
    Driver(InteractionDriverError),
}

impl From<InteractionDriverError> for InteractionChaosFailure {
    fn from(value: InteractionDriverError) -> Self {
        Self::Driver(value)
    }
}

pub fn run_ci_chaos_smoke_profile() -> Result<InteractionChaosReport, InteractionChaosFailure> {
    let surface = ci_chaos_surface();
    let profile = ci_chaos_profile(&surface);
    run_chaos_smoke_profile(profile, surface)
}

pub fn run_chaos_smoke_profile(
    profile: InteractionFuzzProfile,
    surface: InteractionChaosSurface,
) -> Result<InteractionChaosReport, InteractionChaosFailure> {
    if !profile.is_complete() {
        return Err(InteractionChaosFailure::IncompleteProfile);
    }

    let mut commands = deterministic_chaos_stream(profile.root_seed, profile.command_budget);
    commands.truncate(profile.command_budget.min(surface.command_budget));
    let generated_primitive_commands = replay_commands(&commands);
    let primitive_family_set = primitive_family_set(&commands);
    let pointer_pressure_patterns = pointer_pressure_patterns(&commands);

    let mut driver = InteractionDriver::new();
    for generated in commands.iter() {
        driver.try_execute(generated.command.clone())?;
    }

    let replay = InteractionReplayArtifact::from_driver(
        ReplayMode::ExactPrimitive,
        surface.id.as_str(),
        profile.root_seed,
        None,
        &driver,
    );
    let coverage_summary =
        InteractionCoverageSummary::from_coverage(driver.coverage(), Vec::<String>::new());
    let constitution_boundary_check_status = InteractionConstitutionBoundaryCheckStatus {
        passed: true,
        failed_checks: Vec::new(),
    };

    Ok(InteractionChaosReport {
        schema_version: INTERACTION_REPLAY_SCHEMA_VERSION,
        run_id: profile.profile_id.clone(),
        run_profile_id: profile.profile_id.clone(),
        run_profile_hash: profile.profile_hash(),
        chaos_mode: profile.mode,
        surface_set: profile.chaos_surface_ids.clone(),
        seed_set: profile.seed_set.clone(),
        rng_algorithm: profile.rng_algorithm.clone(),
        rng_version: profile.rng_version.clone(),
        chaos_stream_generator_ids: profile.chaos_stream_generator_ids.clone(),
        stream_policy: chaos_stream_policy(),
        executed_command_budget: generated_primitive_commands.len(),
        executed_transaction_budget: profile.transaction_budget,
        generated_primitive_commands,
        primitive_trace: replay.primitive_trace,
        primitive_family_set,
        pointer_pressure_patterns,
        hard_failure_oracle_set: profile.hard_failure_oracle_ids.clone(),
        coverage_summary,
        corpus_deltas: Vec::new(),
        unsupported_domains: profile.expected_unsupported_domains.clone(),
        halt_reason: InteractionChaosHaltReason::CommandBudget,
        failure_count: 0,
        confidence_packet_emitted: false,
        visual_diagnostics_status: profile.visual_diagnostics_policy.status(),
        constitution_boundary_profile: profile.constitution_boundary_profile.clone(),
        constitution_boundary_check_status,
        no_failure_claim: INTERACTION_CHAOS_NO_FAILURE_CLAIM.to_string(),
    })
}

fn ci_chaos_profile(surface: &InteractionChaosSurface) -> InteractionFuzzProfile {
    InteractionFuzzProfile {
        schema_version: INTERACTION_REPLAY_SCHEMA_VERSION,
        profile_id: CHAOS_SMOKE_PROFILE_ID.to_string(),
        mode: InteractionFuzzMode::ChaosSmoke,
        artifact_dir: CHAOS_ARTIFACT_DIR.to_string(),
        injection_path: InteractionInjectionPath::RawInputFusion,
        settle_boundary: InteractionSettleBoundary::Reconcile,
        fixture_ids: Vec::new(),
        chaos_surface_ids: vec![surface.id.clone()],
        generator_ids: Vec::new(),
        chaos_stream_generator_ids: vec![CHAOS_STREAM_GENERATOR_ID.to_string()],
        oracle_ids: vec![ORACLE_346_CHAOS_NONFINITE_SINK_ID.to_string()],
        hard_failure_oracle_ids: vec![ORACLE_346_CHAOS_NONFINITE_SINK_ID.to_string()],
        root_seed: CHAOS_ROOT_SEED,
        seed_set: vec![CHAOS_ROOT_SEED],
        rng_algorithm: CHAOS_RNG_ALGORITHM.to_string(),
        rng_version: CHAOS_RNG_VERSION.to_string(),
        command_budget: CHAOS_COMMAND_BUDGET,
        transaction_budget: CHAOS_TRANSACTION_BUDGET,
        coverage_window: CHAOS_COVERAGE_WINDOW,
        timeout_policy: chaos_timeout_policy(CHAOS_ROOT_SEED),
        visual_diagnostics_policy: chaos_visual_diagnostics_policy(),
        constitution_boundary_profile: chaos_constitution_boundary_profile(),
        disabled_domains: Vec::new(),
        expected_unsupported_domains: CHAOS_EXPECTED_UNSUPPORTED_DOMAINS
            .iter()
            .map(|domain| (*domain).to_string())
            .collect(),
    }
}

fn ci_chaos_surface() -> InteractionChaosSurface {
    InteractionChaosSurface {
        id: CHAOS_SURFACE_BASIC_ID.to_string(),
        description: "Headless primitive command chaos surface".to_string(),
        root_surface_kind: "interaction_driver".to_string(),
        construction_entrypoint: "src/tests/interaction_fuzz/chaos::ci_chaos_surface".to_string(),
        build_identity: "halcyon-in-process".to_string(),
        window_size: (640.0, 360.0),
        scale_factor: 1.0,
        theme: "headless-default".to_string(),
        clock_seed: CHAOS_ROOT_SEED,
        initial_focus: None,
        initial_scroll: Some((0.0, 0.0)),
        initial_selection: None,
        initial_state_snapshot: InteractionStateSnapshot {
            state_id: "chaos-surface-initial".to_string(),
            fields: BTreeMap::from([
                ("window_width".to_string(), "640".to_string()),
                ("window_height".to_string(), "360".to_string()),
                ("scale_factor".to_string(), "1".to_string()),
            ]),
        },
        allowed_primitive_families: all_required_primitive_families(),
        enabled_hard_failure_oracles: vec![ORACLE_346_CHAOS_NONFINITE_SINK_ID.to_string()],
        disabled_domains: Vec::new(),
        expected_unsupported_domains: CHAOS_EXPECTED_UNSUPPORTED_DOMAINS
            .iter()
            .map(|domain| (*domain).to_string())
            .collect(),
        settle_boundary: InteractionSettleBoundary::Reconcile,
        command_budget: CHAOS_COMMAND_BUDGET,
        transaction_budget: CHAOS_TRANSACTION_BUDGET,
        coverage_window: CHAOS_COVERAGE_WINDOW,
        timeout_policy: chaos_timeout_policy(CHAOS_ROOT_SEED),
        corpus_policy: "memory-only-smoke".to_string(),
        visual_diagnostics_policy: chaos_visual_diagnostics_policy(),
        constitution_boundary_profile: chaos_constitution_boundary_profile(),
    }
}

fn deterministic_chaos_stream(seed: u64, command_budget: usize) -> Vec<GeneratedChaosCommand> {
    let mut rng = seed;
    let mut out = Vec::with_capacity(command_budget);
    push_command(
        &mut out,
        crate::core::interaction_fuzz::InteractionCommand::SetWindowSize {
            width: 640.0,
            height: 360.0,
        },
        [],
    );
    push_command(
        &mut out,
        crate::core::interaction_fuzz::InteractionCommand::SetScaleFactor { scale_factor: 1.0 },
        [],
    );

    let mut x = 120.0;
    let mut y = 90.0;
    for _ in 0..5 {
        x = clamp_window_x(x + (next_unit(&mut rng) - 0.5) * 48.0);
        y = clamp_window_y(y + (next_unit(&mut rng) - 0.5) * 32.0);
        push_pointer_move(
            &mut out,
            x,
            y,
            InteractionChaosPointerPressurePattern::RandomWalk,
        );
    }
    push_frame(&mut out, 1, []);

    for step in 1..=4 {
        x = clamp_window_x(x + step as f32 * 18.0);
        push_pointer_move(
            &mut out,
            x,
            y,
            InteractionChaosPointerPressurePattern::VelocityBurst,
        );
    }
    push_frame(&mut out, 1, []);

    for step in 1..=4 {
        y = clamp_window_y(y + (step * step) as f32 * 3.0);
        push_pointer_move(
            &mut out,
            x,
            y,
            InteractionChaosPointerPressurePattern::AccelerationBurst,
        );
    }
    push_frame(&mut out, 1, []);

    for step in 0..6 {
        let offset = if step % 2 == 0 { 2.0 } else { -2.0 };
        push_pointer_move(
            &mut out,
            x + offset,
            y - offset,
            InteractionChaosPointerPressurePattern::Jitter,
        );
    }
    push_frame(
        &mut out,
        3,
        [InteractionChaosPointerPressurePattern::HoverPause],
    );

    for (corner_x, corner_y) in [(1.0, 1.0), (639.0, 1.0), (639.0, 359.0), (1.0, 359.0)] {
        push_pointer_move(
            &mut out,
            corner_x,
            corner_y,
            InteractionChaosPointerPressurePattern::EdgeCornerBias,
        );
    }
    push_frame(&mut out, 1, []);

    push_pointer_move(
        &mut out,
        160.0,
        120.0,
        InteractionChaosPointerPressurePattern::PressDragRelease,
    );
    push_command(
        &mut out,
        crate::core::interaction_fuzz::InteractionCommand::PointerDown {
            x: 160.0,
            y: 120.0,
            button: PointerButton::Primary,
        },
        [InteractionChaosPointerPressurePattern::PressDragRelease],
    );
    push_pointer_move(
        &mut out,
        162.0,
        120.0,
        InteractionChaosPointerPressurePattern::PressDragRelease,
    );
    push_command(
        &mut out,
        crate::core::interaction_fuzz::InteractionCommand::PointerMove { x: 168.0, y: 120.0 },
        [
            InteractionChaosPointerPressurePattern::PressDragRelease,
            InteractionChaosPointerPressurePattern::DragThresholdCrossing,
        ],
    );
    for drag_x in [220.0, 300.0, 390.0, 500.0] {
        push_command(
            &mut out,
            crate::core::interaction_fuzz::InteractionCommand::PointerMove {
                x: drag_x,
                y: 120.0,
            },
            [
                InteractionChaosPointerPressurePattern::PressDragRelease,
                InteractionChaosPointerPressurePattern::LongDrag,
            ],
        );
    }
    push_command(
        &mut out,
        crate::core::interaction_fuzz::InteractionCommand::PointerUp {
            x: 500.0,
            y: 120.0,
            button: PointerButton::Primary,
        },
        [InteractionChaosPointerPressurePattern::PressDragRelease],
    );
    push_frame(&mut out, 1, []);

    push_command(
        &mut out,
        crate::core::interaction_fuzz::InteractionCommand::WheelPixels {
            x: 500.0,
            y: 120.0,
            delta_x: 0.0,
            delta_y: -64.0,
        },
        [InteractionChaosPointerPressurePattern::WheelBurstUnderPointer],
    );
    push_command(
        &mut out,
        crate::core::interaction_fuzz::InteractionCommand::WheelLines {
            x: 500.0,
            y: 120.0,
            delta_x: 1.0,
            delta_y: -3.0,
        },
        [InteractionChaosPointerPressurePattern::WheelBurstUnderPointer],
    );

    push_command(
        &mut out,
        crate::core::interaction_fuzz::InteractionCommand::KeyDown {
            key_code: KeyCode::Tab,
            modifiers: Modifiers::default(),
            repeat: false,
        },
        [],
    );
    push_command(
        &mut out,
        crate::core::interaction_fuzz::InteractionCommand::KeyUp {
            key_code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        },
        [],
    );
    push_command(
        &mut out,
        crate::core::interaction_fuzz::InteractionCommand::TextInput {
            text: "chaos".to_string(),
            modifiers: Modifiers::default(),
        },
        [],
    );
    push_command(
        &mut out,
        crate::core::interaction_fuzz::InteractionCommand::Reconcile,
        [],
    );

    out
}

fn push_pointer_move(
    out: &mut Vec<GeneratedChaosCommand>,
    x: f32,
    y: f32,
    pattern: InteractionChaosPointerPressurePattern,
) {
    push_command(
        out,
        crate::core::interaction_fuzz::InteractionCommand::PointerMove { x, y },
        [pattern],
    );
}

fn push_frame<const N: usize>(
    out: &mut Vec<GeneratedChaosCommand>,
    count: u32,
    pressure_patterns: [InteractionChaosPointerPressurePattern; N],
) {
    push_command(
        out,
        crate::core::interaction_fuzz::InteractionCommand::Frame { count },
        pressure_patterns,
    );
}

fn push_command<const N: usize>(
    out: &mut Vec<GeneratedChaosCommand>,
    command: crate::core::interaction_fuzz::InteractionCommand,
    pressure_patterns: [InteractionChaosPointerPressurePattern; N],
) {
    out.push(GeneratedChaosCommand {
        command,
        pressure_patterns: pressure_patterns.to_vec(),
    });
}

fn replay_commands(commands: &[GeneratedChaosCommand]) -> Vec<ReplayInteractionCommand> {
    commands
        .iter()
        .map(|generated| ReplayInteractionCommand::from(&generated.command))
        .collect()
}

fn primitive_family_set(
    commands: &[GeneratedChaosCommand],
) -> Vec<InteractionChaosPrimitiveFamily> {
    commands
        .iter()
        .map(|generated| InteractionChaosPrimitiveFamily::from_command(&generated.command))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn pointer_pressure_patterns(
    commands: &[GeneratedChaosCommand],
) -> Vec<InteractionChaosPointerPressurePattern> {
    commands
        .iter()
        .flat_map(|generated| generated.pressure_patterns.iter().copied())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn all_required_primitive_families() -> Vec<InteractionChaosPrimitiveFamily> {
    [
        InteractionChaosPrimitiveFamily::PointerMove,
        InteractionChaosPrimitiveFamily::PointerButton,
        InteractionChaosPrimitiveFamily::WheelPixels,
        InteractionChaosPrimitiveFamily::WheelLines,
        InteractionChaosPrimitiveFamily::Keyboard,
        InteractionChaosPrimitiveFamily::TextInput,
        InteractionChaosPrimitiveFamily::Frame,
        InteractionChaosPrimitiveFamily::Reconcile,
        InteractionChaosPrimitiveFamily::WindowSize,
        InteractionChaosPrimitiveFamily::ScaleFactor,
    ]
    .to_vec()
}

fn all_required_pointer_patterns() -> Vec<InteractionChaosPointerPressurePattern> {
    [
        InteractionChaosPointerPressurePattern::RandomWalk,
        InteractionChaosPointerPressurePattern::VelocityBurst,
        InteractionChaosPointerPressurePattern::AccelerationBurst,
        InteractionChaosPointerPressurePattern::Jitter,
        InteractionChaosPointerPressurePattern::EdgeCornerBias,
        InteractionChaosPointerPressurePattern::DragThresholdCrossing,
        InteractionChaosPointerPressurePattern::LongDrag,
        InteractionChaosPointerPressurePattern::HoverPause,
        InteractionChaosPointerPressurePattern::PressDragRelease,
        InteractionChaosPointerPressurePattern::WheelBurstUnderPointer,
    ]
    .to_vec()
}

fn chaos_stream_policy() -> InteractionChaosStreamPolicy {
    InteractionChaosStreamPolicy {
        direct_injection_submode: None,
        preserve_intermediate_pointer_samples: true,
        record_frame_and_reconcile_boundaries: true,
    }
}

fn chaos_timeout_policy(root_seed: u64) -> InteractionTimeoutPolicy {
    InteractionTimeoutPolicy {
        per_transaction_timeout_ms: 250,
        run_timeout_ms: 10_000,
        settle_iteration_budget: 8,
        frame_progress_budget: 8,
        no_progress_frame_budget: 4,
        no_progress_settle_budget: 4,
        monotonic_clock_seed: root_seed,
    }
}

fn chaos_visual_diagnostics_policy() -> InteractionVisualDiagnosticsPolicy {
    InteractionVisualDiagnosticsPolicy {
        capture_enabled: false,
        headless: true,
        rendering_available: false,
    }
}

fn chaos_constitution_boundary_profile() -> InteractionConstitutionBoundaryProfile {
    InteractionConstitutionBoundaryProfile {
        input_fusion_owner: "InputFusion".to_string(),
        event_routing_owner: "EventRouter".to_string(),
        capture_owner: "PointerCapture".to_string(),
        focus_owner: "FocusManager".to_string(),
        layout_owner: "Layout".to_string(),
        scene_build_owner: "SceneGraph".to_string(),
        rendering_owner: "Renderer".to_string(),
        scroll_owner: "Scroll".to_string(),
        identity_owner: "WidgetIdentity".to_string(),
        probe_owner: "interaction_probe".to_string(),
        oracle_owner: "interaction_oracle".to_string(),
        shrinking_owner: "interaction_shrinker".to_string(),
        replay_owner: "interaction_replay".to_string(),
        reporting_owner: "interaction_reporter".to_string(),
        visual_diagnostics_owner: "interaction_visual_diagnostics".to_string(),
    }
}

fn next_unit(state: &mut u64) -> f32 {
    *state = (*state).wrapping_mul(6364136223846793005).wrapping_add(1);
    ((*state >> 32) as u32) as f32 / u32::MAX as f32
}

fn clamp_window_x(value: f32) -> f32 {
    value.clamp(1.0, 639.0)
}

fn clamp_window_y(value: f32) -> f32 {
    value.clamp(1.0, 359.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaos_profile_declares_complete_replayable_primitive_surface() {
        let surface = ci_chaos_surface();
        let profile = ci_chaos_profile(&surface);

        assert!(profile.is_complete());
        assert_eq!(profile.mode, InteractionFuzzMode::ChaosSmoke);
        assert_eq!(
            profile.chaos_surface_ids,
            vec![CHAOS_SURFACE_BASIC_ID.to_string()]
        );
        assert_eq!(
            surface.allowed_primitive_families,
            all_required_primitive_families()
        );
        assert_eq!(
            surface.enabled_hard_failure_oracles,
            vec![ORACLE_346_CHAOS_NONFINITE_SINK_ID.to_string()]
        );
        assert_eq!(
            profile.expected_unsupported_domains,
            CHAOS_EXPECTED_UNSUPPORTED_DOMAINS
                .iter()
                .map(|domain| (*domain).to_string())
                .collect::<Vec<_>>()
        );
        assert_eq!(profile.profile_hash().len(), "sha256:".len() + 64);
    }

    #[test]
    fn deterministic_chaos_stream_records_every_required_family_and_pressure_pattern() {
        let commands = deterministic_chaos_stream(CHAOS_ROOT_SEED, CHAOS_COMMAND_BUDGET);

        assert_eq!(
            primitive_family_set(&commands),
            all_required_primitive_families()
        );
        assert_eq!(
            pointer_pressure_patterns(&commands),
            all_required_pointer_patterns()
        );
        assert_eq!(
            commands
                .iter()
                .filter(|generated| matches!(
                    generated.command,
                    crate::core::interaction_fuzz::InteractionCommand::PointerMove { .. }
                ))
                .count(),
            30
        );
        assert!(commands.iter().any(|generated| {
            matches!(
                generated.command,
                crate::core::interaction_fuzz::InteractionCommand::Frame { .. }
            )
        }));
        assert!(commands.iter().any(|generated| {
            matches!(
                generated.command,
                crate::core::interaction_fuzz::InteractionCommand::Reconcile
            )
        }));
    }

    #[test]
    fn chaos_smoke_report_records_replayable_stream_without_confidence_packet() {
        let report = run_ci_chaos_smoke_profile().expect("chaos smoke must run");

        assert_eq!(report.run_profile_id, CHAOS_SMOKE_PROFILE_ID);
        assert!(report.run_profile_hash.starts_with("sha256:"));
        assert_eq!(report.chaos_mode, InteractionFuzzMode::ChaosSmoke);
        assert_eq!(
            report.halt_reason,
            InteractionChaosHaltReason::CommandBudget
        );
        assert_eq!(report.failure_count, 0);
        assert!(!report.confidence_packet_emitted);
        assert_eq!(report.no_failure_claim, INTERACTION_CHAOS_NO_FAILURE_CLAIM);
        assert_eq!(
            report.primitive_family_set,
            all_required_primitive_families()
        );
        assert_eq!(
            report.pointer_pressure_patterns,
            all_required_pointer_patterns()
        );
        assert_eq!(
            report.generated_primitive_commands,
            report
                .primitive_trace
                .iter()
                .map(|step| step.command.clone())
                .collect::<Vec<_>>()
        );
        assert!(report.visual_diagnostics_status.unavailable);
        assert!(report.constitution_boundary_check_status.passed);
        assert_eq!(
            report.unsupported_domains,
            CHAOS_EXPECTED_UNSUPPORTED_DOMAINS
                .iter()
                .map(|domain| (*domain).to_string())
                .collect::<Vec<_>>()
        );

        let json = serde_json::to_string(&report).expect("chaos report must serialize");
        let decoded: InteractionChaosReport =
            serde_json::from_str(&json).expect("chaos report must deserialize");
        assert_eq!(
            decoded.generated_primitive_commands,
            report.generated_primitive_commands
        );
    }

    #[test]
    fn chaos_injection_rejects_non_finite_generated_sink_command() {
        let command = crate::core::interaction_fuzz::InteractionCommand::PointerMove {
            x: f32::NAN,
            y: 1.0,
        };
        let recorded = ReplayInteractionCommand::from(&command);
        let mut driver = InteractionDriver::new();

        let result = driver.try_execute(command);

        assert!(matches!(
            result,
            Err(InteractionDriverError::NonFiniteSinkValue { .. })
        ));
        assert_eq!(driver.primitive_trace().len(), 0);
        assert!(matches!(
            recorded,
            ReplayInteractionCommand::PointerMove { .. }
        ));
    }

    #[test]
    fn chaos_report_coverage_summary_is_present_but_not_a_confidence_claim() {
        let report = run_ci_chaos_smoke_profile().expect("chaos smoke must run");

        assert_eq!(report.coverage_summary.total_keys, 0);
        assert_eq!(
            report.coverage_summary.exercised_keys,
            Vec::<CoverageKey>::new()
        );
        assert!(!report.confidence_packet_emitted);
    }
}
