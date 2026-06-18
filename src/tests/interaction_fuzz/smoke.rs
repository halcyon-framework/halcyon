//! SPEC-HAL-346 bounded CI smoke profile for interaction fuzzing.

use std::collections::{BTreeSet, VecDeque};

use super::constitution::{
    InteractionFuzzConstitutionCheck, InteractionFuzzRole, ORACLE_346_C1_ID,
    constitution_boundary_contracts, evaluate_constitution_boundary,
};
use super::generators::{
    GEN_346_KBD1_ID, GEN_346_PTH1_ID, GEN_346_RSZ1_ID, GEN_346_RSZ2_ID,
    GeneratedInteractionScenario, GeneratedTargetClass, generate_scenarios_for_fixture,
    interaction_generator_registry,
};
use super::registry::{
    LIST_VIEW_RESIZE_LV1_FIXTURE_ID, LIST_VIEW_RESIZE_LV2_FIXTURE_ID, find_interaction_fixture,
};
use crate::core::interaction_fuzz::{
    CoverageKey, EndpointTeleportationMode, InteractionConfidencePacket,
    InteractionConfidencePacketInput, InteractionCoverageSummary, InteractionDriver,
    InteractionDriverError, InteractionElapsedTime, InteractionInjectionPath,
    InteractionOracleEvaluation, InteractionOracleStatus, InteractionSaturationSummary,
    InteractionSettleBoundary, KeyboardNavigationPolicy, PointerCaptureTransitionClass,
    PointerMoveExposureClass, PointerPathPolicyClass, PointerPathSampleCountClass,
};

pub const CI_SMOKE_PROFILE_ID: &str = "interaction-fuzz-ci-smoke";
const CI_SMOKE_FIXTURE_IDS: &[&str] = &[
    LIST_VIEW_RESIZE_LV1_FIXTURE_ID,
    LIST_VIEW_RESIZE_LV2_FIXTURE_ID,
];
const CI_SMOKE_ROOT_SEEDS: &[u64] = &[0x3460_C100, 0x3460_C101];
const CI_SMOKE_SATURATION_WINDOW: usize = 2;
const CI_SMOKE_TRANSACTION_BUDGET: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InteractionSmokeProfile {
    pub profile_id: &'static str,
    pub fixture_ids: &'static [&'static str],
    pub root_seeds: &'static [u64],
    pub saturation_window: usize,
    pub transaction_budget: usize,
    pub strict_failure_on_invariant_violation: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionSmokeHaltReason {
    CoverageSaturation,
    TransactionBudget,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InteractionSmokeReport {
    pub profile_id: &'static str,
    pub halt_reason: InteractionSmokeHaltReason,
    pub saturation_window: usize,
    pub final_window_new_keys: usize,
    pub confidence_packet: InteractionConfidencePacket,
    pub oracle_evaluations: Vec<InteractionOracleEvaluation>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InteractionSmokeFailure {
    MissingFixture {
        fixture_id: &'static str,
    },
    Driver(InteractionDriverError),
    OracleFailure {
        failed_oracles: Vec<InteractionOracleEvaluation>,
    },
    CoverageUnsaturated {
        frontier_keys_seen: usize,
        frontier_keys_required: usize,
    },
}

impl From<InteractionDriverError> for InteractionSmokeFailure {
    fn from(value: InteractionDriverError) -> Self {
        Self::Driver(value)
    }
}

pub const CI_SMOKE_PROFILE: InteractionSmokeProfile = InteractionSmokeProfile {
    profile_id: CI_SMOKE_PROFILE_ID,
    fixture_ids: CI_SMOKE_FIXTURE_IDS,
    root_seeds: CI_SMOKE_ROOT_SEEDS,
    saturation_window: CI_SMOKE_SATURATION_WINDOW,
    transaction_budget: CI_SMOKE_TRANSACTION_BUDGET,
    strict_failure_on_invariant_violation: true,
};

pub fn ci_smoke_profile() -> InteractionSmokeProfile {
    CI_SMOKE_PROFILE
}

pub fn run_ci_smoke_profile() -> Result<InteractionSmokeReport, InteractionSmokeFailure> {
    run_smoke_profile(CI_SMOKE_PROFILE)
}

pub fn run_smoke_profile(
    profile: InteractionSmokeProfile,
) -> Result<InteractionSmokeReport, InteractionSmokeFailure> {
    let declared_scenarios = declared_scenarios(profile)?;
    let declared_frontier = declared_frontier(&declared_scenarios);
    let declared_generator_ids = declared_generator_ids(&declared_scenarios);
    let oracle_evaluations = constitution_smoke_evaluations();
    let failed_oracles: Vec<InteractionOracleEvaluation> = oracle_evaluations
        .iter()
        .filter(|evaluation| evaluation.status == InteractionOracleStatus::Failed)
        .cloned()
        .collect();

    if profile.strict_failure_on_invariant_violation && !failed_oracles.is_empty() {
        return Err(InteractionSmokeFailure::OracleFailure { failed_oracles });
    }

    let mut driver = InteractionDriver::new();
    let mut executed_fixture_ids = BTreeSet::new();
    let mut executed_generator_ids = BTreeSet::new();
    let mut used_seed_set = BTreeSet::new();
    let mut incidental_target_classes = BTreeSet::new();
    let mut window_new_keys = VecDeque::new();
    let mut halt_reason = InteractionSmokeHaltReason::TransactionBudget;

    for scenario in declared_scenarios.iter() {
        let next_transaction_count = driver.intent_trace().len() + scenario.intent_commands.len();
        if next_transaction_count > profile.transaction_budget {
            halt_reason = InteractionSmokeHaltReason::TransactionBudget;
            break;
        }

        let before_coverage: BTreeSet<CoverageKey> = driver.coverage().keys().cloned().collect();
        scenario.execute(&mut driver)?;
        let after_coverage: BTreeSet<CoverageKey> = driver.coverage().keys().cloned().collect();
        let new_key_count = after_coverage.difference(&before_coverage).count();
        window_new_keys.push_back(new_key_count);
        if window_new_keys.len() > profile.saturation_window {
            window_new_keys.pop_front();
        }

        executed_fixture_ids.insert(scenario.fixture_id);
        executed_generator_ids.insert(scenario.generator_id);
        used_seed_set.insert(scenario.root_seed);
        for target in scenario.incidental_targets.iter() {
            incidental_target_classes.insert(target_class_token(target.class).to_string());
        }

        if frontier_saturated(&declared_frontier, driver.coverage().keys())
            && executed_generator_ids == declared_generator_ids
            && executed_fixture_ids.len() == profile.fixture_ids.len()
            && window_new_keys.len() == profile.saturation_window
            && window_new_keys.iter().all(|count| *count == 0)
        {
            halt_reason = InteractionSmokeHaltReason::CoverageSaturation;
            break;
        }
    }

    let frontier_keys_seen = declared_frontier
        .iter()
        .filter(|key| driver.coverage().contains(key))
        .count();
    let frontier_keys_required = declared_frontier.len();
    let frontier_saturated = frontier_keys_seen == frontier_keys_required;

    if profile.strict_failure_on_invariant_violation && !frontier_saturated {
        return Err(InteractionSmokeFailure::CoverageUnsaturated {
            frontier_keys_seen,
            frontier_keys_required,
        });
    }

    let coverage_summary = InteractionCoverageSummary::from_coverage(
        driver.coverage(),
        incidental_target_classes.into_iter(),
    );
    let oracle_set: Vec<String> = oracle_evaluations
        .iter()
        .map(|evaluation| evaluation.oracle_id.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let disabled_generators = disabled_generators(&executed_generator_ids);
    let failure_count = failed_oracles.len() + usize::from(!frontier_saturated);
    let confidence_packet =
        InteractionConfidencePacket::from_input(InteractionConfidencePacketInput {
            run_id: profile.profile_id.to_string(),
            halcyon_version: env!("CARGO_PKG_VERSION").to_string(),
            git_revision: "test-revision".to_string(),
            fixture_set: executed_fixture_ids
                .iter()
                .map(|fixture_id| (*fixture_id).to_string())
                .collect(),
            generator_set: executed_generator_ids
                .iter()
                .map(|generator_id| (*generator_id).to_string())
                .collect(),
            oracle_set,
            seed_set: used_seed_set.into_iter().collect(),
            injection_path: InteractionInjectionPath::IntentExpansion,
            settle_boundary: InteractionSettleBoundary::Reconcile,
            transaction_count: driver.intent_trace().len(),
            coverage_summary,
            saturation_summary: InteractionSaturationSummary {
                frontier_keys_seen,
                frontier_keys_required,
                frontier_saturated,
            },
            elapsed_time: InteractionElapsedTime {
                milliseconds: driver.intent_trace().len() as u64,
            },
            failure_count,
            skipped_oracles: Vec::new(),
            disabled_generators,
            out_of_scope_domains: Vec::new(),
        });

    Ok(InteractionSmokeReport {
        profile_id: profile.profile_id,
        halt_reason,
        saturation_window: profile.saturation_window,
        final_window_new_keys: window_new_keys.iter().sum(),
        confidence_packet,
        oracle_evaluations,
    })
}

fn declared_scenarios(
    profile: InteractionSmokeProfile,
) -> Result<Vec<GeneratedInteractionScenario>, InteractionSmokeFailure> {
    let mut scenarios = Vec::new();
    for root_seed in profile.root_seeds {
        for fixture_id in profile.fixture_ids {
            let fixture = find_interaction_fixture(fixture_id)
                .ok_or(InteractionSmokeFailure::MissingFixture { fixture_id })?;
            scenarios.extend(generate_scenarios_for_fixture(fixture, *root_seed));
        }
    }
    Ok(scenarios)
}

fn declared_frontier(scenarios: &[GeneratedInteractionScenario]) -> BTreeSet<CoverageKey> {
    scenarios
        .iter()
        .flat_map(|scenario| scenario.expected_coverage.iter().cloned())
        .collect()
}

fn declared_generator_ids(scenarios: &[GeneratedInteractionScenario]) -> BTreeSet<&'static str> {
    scenarios
        .iter()
        .map(|scenario| scenario.generator_id)
        .collect()
}

fn constitution_smoke_evaluations() -> Vec<InteractionOracleEvaluation> {
    constitution_boundary_contracts()
        .iter()
        .map(|contract| {
            evaluate_constitution_boundary(InteractionFuzzConstitutionCheck {
                role: contract.role,
                responsibilities: contract.allowed_responsibilities.to_vec(),
                forbidden_actions: Vec::new(),
                boundary_narrowed: false,
                full_confidence_claim: true,
                authority: role_authority(contract.role),
            })
        })
        .collect()
}

fn frontier_saturated<'a>(
    declared_frontier: &BTreeSet<CoverageKey>,
    observed_keys: impl Iterator<Item = &'a CoverageKey>,
) -> bool {
    let observed_keys: BTreeSet<CoverageKey> = observed_keys.cloned().collect();
    declared_frontier
        .iter()
        .all(|key| observed_keys.contains(key))
}

fn disabled_generators(executed_generator_ids: &BTreeSet<&'static str>) -> Vec<String> {
    interaction_generator_registry()
        .iter()
        .map(|definition| definition.generator_id)
        .filter(|generator_id| !executed_generator_ids.contains(generator_id))
        .map(str::to_string)
        .collect()
}

fn role_authority(role: InteractionFuzzRole) -> &'static str {
    match role {
        InteractionFuzzRole::Generator => "interaction_generator_registry",
        InteractionFuzzRole::Probe => "interaction_probe",
        InteractionFuzzRole::Oracle => "interaction_oracle",
        InteractionFuzzRole::Shrinker => "interaction_shrinker",
        InteractionFuzzRole::Replay => "interaction_replay",
        InteractionFuzzRole::Reporter => "interaction_reporter",
    }
}

fn target_class_token(class: GeneratedTargetClass) -> &'static str {
    match class {
        GeneratedTargetClass::OutsideListView => "outside_list_view",
        GeneratedTargetClass::RowCell => "row_cell",
        GeneratedTargetClass::HeaderCell => "header_cell",
        GeneratedTargetClass::Separator => "separator",
        GeneratedTargetClass::KeyboardTraversalStep => "keyboard_traversal_step",
        GeneratedTargetClass::KeyboardActivationTarget => "keyboard_activation_target",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::interaction_fuzz::INTERACTION_CONFIDENCE_POSITIVE_CLAIM;

    #[test]
    fn ci_smoke_profile_declares_bounded_frontier() {
        let profile = ci_smoke_profile();

        assert_eq!(profile.profile_id, CI_SMOKE_PROFILE_ID);
        assert_eq!(
            profile.fixture_ids,
            &[
                LIST_VIEW_RESIZE_LV1_FIXTURE_ID,
                LIST_VIEW_RESIZE_LV2_FIXTURE_ID
            ]
        );
        assert_eq!(profile.root_seeds, &[0x3460_C100, 0x3460_C101]);
        assert_eq!(profile.saturation_window, 2);
        assert_eq!(profile.transaction_budget, 16);
        assert!(profile.strict_failure_on_invariant_violation);
    }

    #[test]
    fn ci_smoke_run_emits_bounded_confidence_packet_artifact() {
        let report = run_ci_smoke_profile().expect("ci smoke profile must pass");
        let packet = &report.confidence_packet;

        assert_eq!(
            report.halt_reason,
            InteractionSmokeHaltReason::CoverageSaturation
        );
        assert_eq!(report.final_window_new_keys, 0);
        assert_eq!(packet.failure_count, 0);
        assert_eq!(packet.run_id, CI_SMOKE_PROFILE_ID);
        assert_eq!(packet.halcyon_version, env!("CARGO_PKG_VERSION"));
        assert_eq!(packet.positive_claim, INTERACTION_CONFIDENCE_POSITIVE_CLAIM);
        assert_eq!(
            packet.fixture_set,
            vec![
                LIST_VIEW_RESIZE_LV1_FIXTURE_ID.to_string(),
                LIST_VIEW_RESIZE_LV2_FIXTURE_ID.to_string()
            ]
        );
        assert_eq!(
            packet.generator_set,
            vec![
                GEN_346_KBD1_ID.to_string(),
                GEN_346_PTH1_ID.to_string(),
                GEN_346_RSZ1_ID.to_string(),
                GEN_346_RSZ2_ID.to_string()
            ]
        );
        assert_eq!(packet.oracle_set, vec![ORACLE_346_C1_ID.to_string()]);
        assert_eq!(packet.seed_set, vec![0x3460_C100, 0x3460_C101]);
        assert_eq!(
            packet.injection_path,
            InteractionInjectionPath::IntentExpansion
        );
        assert_eq!(packet.settle_boundary, InteractionSettleBoundary::Reconcile);
        assert!(packet.transaction_count <= CI_SMOKE_TRANSACTION_BUDGET);
        assert!(packet.saturation_summary.frontier_saturated);
        assert_eq!(
            packet.saturation_summary.frontier_keys_seen,
            packet.saturation_summary.frontier_keys_required
        );
        assert_eq!(packet.disabled_generators, Vec::<String>::new());
        assert_eq!(packet.skipped_oracles, Vec::<String>::new());
        assert_eq!(packet.out_of_scope_domains, Vec::<String>::new());
        assert!(
            packet
                .coverage_summary
                .path_policy_classes
                .contains(&PointerPathPolicyClass::Linear)
        );
        assert!(
            packet
                .coverage_summary
                .path_policy_classes
                .contains(&PointerPathPolicyClass::EdgeAware)
        );
        assert!(
            packet
                .coverage_summary
                .path_policy_classes
                .contains(&PointerPathPolicyClass::Jittered)
        );
        assert_eq!(
            packet.coverage_summary.path_sample_count_classes,
            vec![PointerPathSampleCountClass::MultiSample]
        );
        assert_eq!(
            packet.coverage_summary.coalesced_move_classes,
            vec![PointerMoveExposureClass::FrameSeparated]
        );
        assert!(
            packet
                .coverage_summary
                .crossed_hover_target_classes
                .contains(&"row_cell".to_string())
        );
        assert!(
            packet
                .coverage_summary
                .crossed_separator_classes
                .contains(&"header_separator".to_string())
        );
        assert!(
            packet
                .coverage_summary
                .capture_transition_classes
                .contains(&PointerCaptureTransitionClass::PointerDown)
        );
        assert!(
            packet
                .coverage_summary
                .capture_transition_classes
                .contains(&PointerCaptureTransitionClass::DragThresholdCrossed)
        );
        assert!(
            packet
                .coverage_summary
                .capture_transition_classes
                .contains(&PointerCaptureTransitionClass::PointerUp)
        );
        assert!(
            packet
                .coverage_summary
                .incidental_route_target_classes
                .contains(&"row_cell".to_string())
        );
        assert_eq!(
            packet.coverage_summary.keyboard_navigation_policies,
            vec![KeyboardNavigationPolicy::TraversalBeforeActivation]
        );
        assert_eq!(
            packet.coverage_summary.endpoint_teleportation_modes,
            vec![EndpointTeleportationMode::SampledPath]
        );
        assert!(
            packet
                .coverage_summary
                .incidental_target_classes
                .contains(&"row_cell".to_string())
        );
        assert!(
            packet
                .coverage_summary
                .incidental_target_classes
                .contains(&"keyboard_traversal_step".to_string())
        );
        assert!(
            report
                .oracle_evaluations
                .iter()
                .all(InteractionOracleEvaluation::passed)
        );

        let json =
            serde_json::to_string(packet).expect("confidence packet artifact must serialize");
        let decoded: InteractionConfidencePacket =
            serde_json::from_str(&json).expect("confidence packet artifact must deserialize");
        assert_eq!(
            decoded.positive_claim,
            INTERACTION_CONFIDENCE_POSITIVE_CLAIM
        );
        assert_eq!(decoded.failure_count, 0);
    }
}
