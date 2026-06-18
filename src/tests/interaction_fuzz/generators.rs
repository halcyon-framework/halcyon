//! SPEC-HAL-346 deterministic interaction generator registry.

use super::list_view_resize::{
    LIST_VIEW_RESIZE_COL_INDEX_WIDTH, LIST_VIEW_RESIZE_COL_NAME_WIDTH,
    LIST_VIEW_RESIZE_LV2_INITIAL_HORIZONTAL_SCROLL,
};
use super::registry::{
    InteractionFixtureDefinition, InteractionFixtureKind, LIST_VIEW_RESIZE_LV1_FIXTURE_ID,
    LIST_VIEW_RESIZE_LV2_FIXTURE_ID,
};
use crate::core::event::{KeyCode, Modifiers};
use crate::core::interaction_fuzz::{
    CoverageKey, EndpointTeleportationMode, IntentCommandClass, InteractionDriver,
    InteractionDriverResult, InteractionIntentCommand, KeyboardNavigationPolicy, PointerApproach,
    PointerCaptureTransitionClass, PointerMoveExposureClass, PointerPathPolicy,
    PointerPathPolicyClass, PointerPathSampleCountClass,
};
use crate::core::math::Point;

pub const GEN_346_RSZ1_ID: &str = "GEN-346-RSZ1";
pub const GEN_346_RSZ2_ID: &str = "GEN-346-RSZ2";
pub const GEN_346_PTH1_ID: &str = "GEN-346-PTH1";
pub const GEN_346_KBD1_ID: &str = "GEN-346-KBD1";

const RSZ1_GENERATOR_SEED: u64 = 0x3460_0001;
const RSZ2_GENERATOR_SEED: u64 = 0x3460_0002;
const PTH1_GENERATOR_SEED: u64 = 0x3460_1001;
const KBD1_GENERATOR_SEED: u64 = 0x3460_2001;
const HEADER_SEPARATOR_Y: f32 = 12.0;
const BODY_CELL_Y: f32 = 48.0;
const OUTSIDE_LIST_VIEW_X: f32 = -24.0;
const OUTSIDE_LIST_VIEW_Y: f32 = 20.0;

const RSZ_CLASSES: &[InteractionGeneratorClass] = &[InteractionGeneratorClass::ResizeGenerator];
const PTH1_CLASSES: &[InteractionGeneratorClass] = &[
    InteractionGeneratorClass::PointerPathGenerator,
    InteractionGeneratorClass::IncidentalInteractionGenerator,
    InteractionGeneratorClass::ResizeGenerator,
];
const KBD1_CLASSES: &[InteractionGeneratorClass] =
    &[InteractionGeneratorClass::KeyboardNavigationGenerator];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionGeneratorClass {
    PointerPathGenerator,
    ResizeGenerator,
    IncidentalInteractionGenerator,
    KeyboardNavigationGenerator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionGeneratorKind {
    SeparatorResize,
    ResizeWhileHorizontallyScrolled,
    IncidentalPointerPathToResize,
    KeyboardTraversalBeforeActivation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratedTargetClass {
    OutsideListView,
    RowCell,
    HeaderCell,
    Separator,
    KeyboardTraversalStep,
    KeyboardActivationTarget,
}

#[derive(Debug, Clone, Copy)]
pub struct GeneratedInteractionTarget {
    pub class: GeneratedTargetClass,
    pub point: Option<Point>,
}

impl GeneratedInteractionTarget {
    fn spatial(class: GeneratedTargetClass, point: Point) -> Self {
        Self {
            class,
            point: Some(point),
        }
    }

    fn non_spatial(class: GeneratedTargetClass) -> Self {
        Self { class, point: None }
    }

    fn point(&self) -> Point {
        self.point
            .expect("spatial generated interaction target must have a point")
    }
}

#[derive(Debug, Clone)]
pub struct GeneratedInteractionScenario {
    pub generator_id: &'static str,
    pub fixture_id: &'static str,
    pub root_seed: u64,
    pub generator_seed: u64,
    pub generator_classes: &'static [InteractionGeneratorClass],
    pub intended_target: GeneratedInteractionTarget,
    pub incidental_targets: Vec<GeneratedInteractionTarget>,
    pub intent_commands: Vec<InteractionIntentCommand>,
    pub expected_coverage: Vec<CoverageKey>,
}

impl GeneratedInteractionScenario {
    pub fn execute(&self, driver: &mut InteractionDriver) -> InteractionDriverResult<()> {
        for command in self.intent_commands.iter().cloned() {
            driver.try_execute_intent(command)?;
        }
        for key in self.path_exposure_coverage() {
            driver.record_coverage_key(key);
        }
        Ok(())
    }

    pub fn path_exposure_coverage(&self) -> Vec<CoverageKey> {
        let mut keys = Vec::new();
        push_target_exposure_coverage(&mut keys, self.intended_target, false);
        for target in self.incidental_targets.iter().copied() {
            push_target_exposure_coverage(&mut keys, target, true);
        }
        keys
    }

    pub fn uses_instant_pointer_path(&self) -> bool {
        self.intent_commands.iter().any(|command| match command {
            InteractionIntentCommand::MovePointerTo { path_policy, .. }
            | InteractionIntentCommand::DragPointerTo { path_policy, .. } => {
                matches!(path_policy, PointerPathPolicy::Instant)
            }
            InteractionIntentCommand::KeyboardNavigation { .. } => false,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct InteractionGeneratorDefinition {
    pub generator_id: &'static str,
    pub fixture_id: &'static str,
    pub kind: InteractionGeneratorKind,
    pub generator_classes: &'static [InteractionGeneratorClass],
    builder: fn(InteractionFixtureDefinition, u64) -> Option<GeneratedInteractionScenario>,
}

impl InteractionGeneratorDefinition {
    pub fn build(
        self,
        fixture: InteractionFixtureDefinition,
        root_seed: u64,
    ) -> Option<GeneratedInteractionScenario> {
        if self.fixture_id != fixture.fixture_id {
            return None;
        }
        (self.builder)(fixture, root_seed)
    }
}

pub const INTERACTION_GENERATOR_REGISTRY: [InteractionGeneratorDefinition; 4] = [
    InteractionGeneratorDefinition {
        generator_id: GEN_346_RSZ1_ID,
        fixture_id: LIST_VIEW_RESIZE_LV1_FIXTURE_ID,
        kind: InteractionGeneratorKind::SeparatorResize,
        generator_classes: RSZ_CLASSES,
        builder: build_rsz1,
    },
    InteractionGeneratorDefinition {
        generator_id: GEN_346_RSZ2_ID,
        fixture_id: LIST_VIEW_RESIZE_LV2_FIXTURE_ID,
        kind: InteractionGeneratorKind::ResizeWhileHorizontallyScrolled,
        generator_classes: RSZ_CLASSES,
        builder: build_rsz2,
    },
    InteractionGeneratorDefinition {
        generator_id: GEN_346_PTH1_ID,
        fixture_id: LIST_VIEW_RESIZE_LV1_FIXTURE_ID,
        kind: InteractionGeneratorKind::IncidentalPointerPathToResize,
        generator_classes: PTH1_CLASSES,
        builder: build_pth1,
    },
    InteractionGeneratorDefinition {
        generator_id: GEN_346_KBD1_ID,
        fixture_id: LIST_VIEW_RESIZE_LV1_FIXTURE_ID,
        kind: InteractionGeneratorKind::KeyboardTraversalBeforeActivation,
        generator_classes: KBD1_CLASSES,
        builder: build_kbd1,
    },
];

pub fn interaction_generator_registry() -> &'static [InteractionGeneratorDefinition] {
    &INTERACTION_GENERATOR_REGISTRY
}

pub fn find_interaction_generator(generator_id: &str) -> Option<InteractionGeneratorDefinition> {
    INTERACTION_GENERATOR_REGISTRY
        .iter()
        .copied()
        .find(|definition| definition.generator_id == generator_id)
}

pub fn generate_scenarios_for_fixture(
    fixture: InteractionFixtureDefinition,
    root_seed: u64,
) -> Vec<GeneratedInteractionScenario> {
    INTERACTION_GENERATOR_REGISTRY
        .iter()
        .filter_map(|definition| definition.build(fixture, root_seed))
        .collect()
}

fn build_rsz1(
    fixture: InteractionFixtureDefinition,
    root_seed: u64,
) -> Option<GeneratedInteractionScenario> {
    if fixture.kind != InteractionFixtureKind::ListViewResize {
        return None;
    }

    let separator = first_separator_target();
    let drag_dx = resize_delta(root_seed, RSZ1_GENERATOR_SEED);
    Some(GeneratedInteractionScenario {
        generator_id: GEN_346_RSZ1_ID,
        fixture_id: fixture.fixture_id,
        root_seed,
        generator_seed: RSZ1_GENERATOR_SEED,
        generator_classes: RSZ_CLASSES,
        intended_target: separator,
        incidental_targets: vec![GeneratedInteractionTarget::spatial(
            GeneratedTargetClass::HeaderCell,
            Point::new(LIST_VIEW_RESIZE_COL_INDEX_WIDTH / 2.0, HEADER_SEPARATOR_Y),
        )],
        intent_commands: vec![InteractionIntentCommand::drag_pointer_to(
            separator.point().x,
            separator.point().y,
            separator.point().x + drag_dx,
            separator.point().y,
            PointerPathPolicy::Linear { steps: 6 },
        )],
        expected_coverage: vec![
            CoverageKey::IntentCommandClass(IntentCommandClass::DragPointerTo),
            CoverageKey::PointerPathPolicyClass(PointerPathPolicyClass::Linear),
            CoverageKey::PointerPathSampleCountClass(PointerPathSampleCountClass::MultiSample),
            CoverageKey::CoalescedMoveClass(PointerMoveExposureClass::FrameSeparated),
            CoverageKey::CrossedHoverTargetClass("header_cell".to_string()),
            CoverageKey::CrossedSeparatorClass("header_separator".to_string()),
            CoverageKey::CaptureTransitionClass(PointerCaptureTransitionClass::PointerDown),
            CoverageKey::CaptureTransitionClass(
                PointerCaptureTransitionClass::DragThresholdCrossed,
            ),
            CoverageKey::CaptureTransitionClass(PointerCaptureTransitionClass::PointerUp),
            CoverageKey::IncidentalRouteTargetClass("header_cell".to_string()),
            CoverageKey::EndpointTeleportationMode(EndpointTeleportationMode::SampledPath),
        ],
    })
}

fn build_rsz2(
    fixture: InteractionFixtureDefinition,
    root_seed: u64,
) -> Option<GeneratedInteractionScenario> {
    if fixture.kind != InteractionFixtureKind::ListViewResize
        || fixture.initial_horizontal_scroll <= 0.0
    {
        return None;
    }

    let separator = scrolled_name_separator_target(fixture.initial_horizontal_scroll);
    let drag_dx = resize_delta(root_seed, RSZ2_GENERATOR_SEED);
    Some(GeneratedInteractionScenario {
        generator_id: GEN_346_RSZ2_ID,
        fixture_id: fixture.fixture_id,
        root_seed,
        generator_seed: RSZ2_GENERATOR_SEED,
        generator_classes: RSZ_CLASSES,
        intended_target: separator,
        incidental_targets: vec![GeneratedInteractionTarget::spatial(
            GeneratedTargetClass::HeaderCell,
            Point::new(separator.point().x - 24.0, HEADER_SEPARATOR_Y),
        )],
        intent_commands: vec![InteractionIntentCommand::drag_pointer_to(
            separator.point().x,
            separator.point().y,
            separator.point().x + drag_dx,
            separator.point().y,
            PointerPathPolicy::Jittered {
                steps: 7,
                amplitude: 1.25,
                seed: root_seed ^ RSZ2_GENERATOR_SEED,
            },
        )],
        expected_coverage: vec![
            CoverageKey::IntentCommandClass(IntentCommandClass::DragPointerTo),
            CoverageKey::PointerPathPolicyClass(PointerPathPolicyClass::Jittered),
            CoverageKey::PointerPathSampleCountClass(PointerPathSampleCountClass::MultiSample),
            CoverageKey::CoalescedMoveClass(PointerMoveExposureClass::FrameSeparated),
            CoverageKey::CrossedHoverTargetClass("header_cell".to_string()),
            CoverageKey::CrossedSeparatorClass("header_separator".to_string()),
            CoverageKey::CaptureTransitionClass(PointerCaptureTransitionClass::PointerDown),
            CoverageKey::CaptureTransitionClass(
                PointerCaptureTransitionClass::DragThresholdCrossed,
            ),
            CoverageKey::CaptureTransitionClass(PointerCaptureTransitionClass::PointerUp),
            CoverageKey::IncidentalRouteTargetClass("header_cell".to_string()),
            CoverageKey::EndpointTeleportationMode(EndpointTeleportationMode::SampledPath),
        ],
    })
}

fn build_pth1(
    fixture: InteractionFixtureDefinition,
    root_seed: u64,
) -> Option<GeneratedInteractionScenario> {
    if fixture.kind != InteractionFixtureKind::ListViewResize {
        return None;
    }

    let outside = GeneratedInteractionTarget::spatial(
        GeneratedTargetClass::OutsideListView,
        Point::new(OUTSIDE_LIST_VIEW_X, OUTSIDE_LIST_VIEW_Y),
    );
    let row_cell = GeneratedInteractionTarget::spatial(
        GeneratedTargetClass::RowCell,
        Point::new(LIST_VIEW_RESIZE_COL_INDEX_WIDTH + 40.0, BODY_CELL_Y),
    );
    let separator = first_separator_target();
    let drag_dx = resize_delta(root_seed, PTH1_GENERATOR_SEED);

    Some(GeneratedInteractionScenario {
        generator_id: GEN_346_PTH1_ID,
        fixture_id: fixture.fixture_id,
        root_seed,
        generator_seed: PTH1_GENERATOR_SEED,
        generator_classes: PTH1_CLASSES,
        intended_target: separator,
        incidental_targets: vec![outside, row_cell],
        intent_commands: vec![
            InteractionIntentCommand::move_pointer_to(
                outside.point().x,
                outside.point().y,
                PointerPathPolicy::EdgeAware {
                    approach: PointerApproach::HorizontalFirst,
                    steps: 4,
                },
            ),
            InteractionIntentCommand::move_pointer_to(
                row_cell.point().x,
                row_cell.point().y,
                PointerPathPolicy::Jittered {
                    steps: 5,
                    amplitude: 1.5,
                    seed: root_seed ^ PTH1_GENERATOR_SEED,
                },
            ),
            InteractionIntentCommand::drag_pointer_to(
                separator.point().x,
                separator.point().y,
                separator.point().x + drag_dx,
                separator.point().y,
                PointerPathPolicy::EdgeAware {
                    approach: PointerApproach::VerticalFirst,
                    steps: 6,
                },
            ),
        ],
        expected_coverage: vec![
            CoverageKey::IntentCommandClass(IntentCommandClass::MovePointerTo),
            CoverageKey::IntentCommandClass(IntentCommandClass::DragPointerTo),
            CoverageKey::PointerPathPolicyClass(PointerPathPolicyClass::EdgeAware),
            CoverageKey::PointerPathPolicyClass(PointerPathPolicyClass::Jittered),
            CoverageKey::PointerPathSampleCountClass(PointerPathSampleCountClass::MultiSample),
            CoverageKey::CoalescedMoveClass(PointerMoveExposureClass::FrameSeparated),
            CoverageKey::CrossedHoverTargetClass("outside_list_view".to_string()),
            CoverageKey::CrossedHoverTargetClass("row_cell".to_string()),
            CoverageKey::CrossedSeparatorClass("header_separator".to_string()),
            CoverageKey::CaptureTransitionClass(PointerCaptureTransitionClass::PointerDown),
            CoverageKey::CaptureTransitionClass(
                PointerCaptureTransitionClass::DragThresholdCrossed,
            ),
            CoverageKey::CaptureTransitionClass(PointerCaptureTransitionClass::PointerUp),
            CoverageKey::IncidentalRouteTargetClass("outside_list_view".to_string()),
            CoverageKey::IncidentalRouteTargetClass("row_cell".to_string()),
            CoverageKey::EndpointTeleportationMode(EndpointTeleportationMode::SampledPath),
        ],
    })
}

fn build_kbd1(
    fixture: InteractionFixtureDefinition,
    root_seed: u64,
) -> Option<GeneratedInteractionScenario> {
    if fixture.kind != InteractionFixtureKind::ListViewResize {
        return None;
    }

    let (keys, activation) = match (root_seed ^ KBD1_GENERATOR_SEED) % 3 {
        0 => (vec![KeyCode::Tab, KeyCode::Down], Some(KeyCode::Enter)),
        1 => (
            vec![KeyCode::Tab, KeyCode::Tab, KeyCode::Up],
            Some(KeyCode::Space),
        ),
        _ => (
            vec![KeyCode::Down, KeyCode::Down, KeyCode::End],
            Some(KeyCode::Enter),
        ),
    };

    Some(GeneratedInteractionScenario {
        generator_id: GEN_346_KBD1_ID,
        fixture_id: fixture.fixture_id,
        root_seed,
        generator_seed: KBD1_GENERATOR_SEED,
        generator_classes: KBD1_CLASSES,
        intended_target: GeneratedInteractionTarget::non_spatial(
            GeneratedTargetClass::KeyboardActivationTarget,
        ),
        incidental_targets: vec![GeneratedInteractionTarget::non_spatial(
            GeneratedTargetClass::KeyboardTraversalStep,
        )],
        intent_commands: vec![InteractionIntentCommand::keyboard_navigation(
            keys,
            activation,
            Modifiers::default(),
            KeyboardNavigationPolicy::TraversalBeforeActivation,
        )],
        expected_coverage: vec![
            CoverageKey::IntentCommandClass(IntentCommandClass::KeyboardNavigation),
            CoverageKey::KeyboardNavigationPolicy(
                KeyboardNavigationPolicy::TraversalBeforeActivation,
            ),
            CoverageKey::IncidentalRouteTargetClass("keyboard_traversal_step".to_string()),
        ],
    })
}

fn first_separator_target() -> GeneratedInteractionTarget {
    GeneratedInteractionTarget::spatial(
        GeneratedTargetClass::Separator,
        Point::new(LIST_VIEW_RESIZE_COL_INDEX_WIDTH - 1.0, HEADER_SEPARATOR_Y),
    )
}

fn scrolled_name_separator_target(initial_horizontal_scroll: f32) -> GeneratedInteractionTarget {
    GeneratedInteractionTarget::spatial(
        GeneratedTargetClass::Separator,
        Point::new(
            LIST_VIEW_RESIZE_COL_INDEX_WIDTH + LIST_VIEW_RESIZE_COL_NAME_WIDTH
                - initial_horizontal_scroll
                - 1.0,
            HEADER_SEPARATOR_Y,
        ),
    )
}

fn push_target_exposure_coverage(
    keys: &mut Vec<CoverageKey>,
    target: GeneratedInteractionTarget,
    incidental: bool,
) {
    let target_class = generated_target_class_token(target.class);
    if target.point.is_some() {
        keys.push(CoverageKey::CrossedHoverTargetClass(
            target_class.to_string(),
        ));
    }
    if target.class == GeneratedTargetClass::Separator {
        keys.push(CoverageKey::CrossedSeparatorClass(
            "header_separator".to_string(),
        ));
    }
    if incidental {
        keys.push(CoverageKey::IncidentalRouteTargetClass(
            target_class.to_string(),
        ));
    }
}

fn generated_target_class_token(class: GeneratedTargetClass) -> &'static str {
    match class {
        GeneratedTargetClass::OutsideListView => "outside_list_view",
        GeneratedTargetClass::RowCell => "row_cell",
        GeneratedTargetClass::HeaderCell => "header_cell",
        GeneratedTargetClass::Separator => "separator",
        GeneratedTargetClass::KeyboardTraversalStep => "keyboard_traversal_step",
        GeneratedTargetClass::KeyboardActivationTarget => "keyboard_activation_target",
    }
}

fn resize_delta(root_seed: u64, generator_seed: u64) -> f32 {
    match (root_seed ^ generator_seed) % 3 {
        0 => 25.0,
        1 => 33.0,
        _ => 41.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::interaction_fuzz::{PointerPathSegment, PrimitiveCommandClass};
    use crate::tests::interaction_fuzz::registry::find_interaction_fixture;

    #[test]
    fn generator_registry_order_is_deterministic() {
        let generator_ids: Vec<&str> = interaction_generator_registry()
            .iter()
            .map(|definition| definition.generator_id)
            .collect();

        assert_eq!(
            generator_ids,
            vec![
                GEN_346_RSZ1_ID,
                GEN_346_RSZ2_ID,
                GEN_346_PTH1_ID,
                GEN_346_KBD1_ID
            ]
        );
    }

    #[test]
    fn resize_generators_bind_to_expected_fixtures() {
        let lv1 = find_interaction_fixture(LIST_VIEW_RESIZE_LV1_FIXTURE_ID)
            .expect("lv1 fixture must be registered");
        let lv2 = find_interaction_fixture(LIST_VIEW_RESIZE_LV2_FIXTURE_ID)
            .expect("lv2 fixture must be registered");

        let rsz1 = find_interaction_generator(GEN_346_RSZ1_ID)
            .expect("rsz1 generator must be registered")
            .build(lv1, 7)
            .expect("rsz1 must build against lv1");
        let rsz2 = find_interaction_generator(GEN_346_RSZ2_ID)
            .expect("rsz2 generator must be registered")
            .build(lv2, 7)
            .expect("rsz2 must build against lv2");

        assert_eq!(rsz1.fixture_id, LIST_VIEW_RESIZE_LV1_FIXTURE_ID);
        assert_eq!(rsz2.fixture_id, LIST_VIEW_RESIZE_LV2_FIXTURE_ID);
        assert_eq!(rsz1.generator_classes, RSZ_CLASSES);
        assert_eq!(rsz2.generator_classes, RSZ_CLASSES);
        assert!(!rsz1.uses_instant_pointer_path());
        assert!(!rsz2.uses_instant_pointer_path());
        assert_eq!(rsz2.intended_target.class, GeneratedTargetClass::Separator);
        assert_eq!(
            rsz2.intended_target.point().x,
            LIST_VIEW_RESIZE_COL_INDEX_WIDTH + LIST_VIEW_RESIZE_COL_NAME_WIDTH
                - LIST_VIEW_RESIZE_LV2_INITIAL_HORIZONTAL_SCROLL
                - 1.0
        );

        assert!(
            find_interaction_generator(GEN_346_RSZ2_ID)
                .expect("rsz2 generator must be registered")
                .build(lv1, 7)
                .is_none()
        );
    }

    #[test]
    fn pth1_generator_uses_non_instant_incidental_path() {
        let lv1 = find_interaction_fixture(LIST_VIEW_RESIZE_LV1_FIXTURE_ID)
            .expect("lv1 fixture must be registered");
        let pth1 = find_interaction_generator(GEN_346_PTH1_ID)
            .expect("pth1 generator must be registered")
            .build(lv1, 11)
            .expect("pth1 must build against lv1");

        assert_eq!(pth1.generator_classes, PTH1_CLASSES);
        assert_eq!(pth1.intended_target.class, GeneratedTargetClass::Separator);
        assert_eq!(pth1.incidental_targets.len(), 2);
        assert!(
            pth1.incidental_targets
                .iter()
                .any(|target| target.class == GeneratedTargetClass::OutsideListView)
        );
        assert!(
            pth1.incidental_targets
                .iter()
                .any(|target| target.class == GeneratedTargetClass::RowCell)
        );
        assert!(!pth1.uses_instant_pointer_path());

        let mut driver = InteractionDriver::new();
        pth1.execute(&mut driver)
            .expect("pth1 must execute through the interaction driver");
        let metrics = driver.trace_metrics();

        assert_eq!(metrics.intent_count, 3);
        assert!(
            metrics
                .intent_steps
                .iter()
                .any(|intent| intent.path_policy_class == Some(PointerPathPolicyClass::Jittered))
        );
        assert!(
            metrics
                .intent_steps
                .iter()
                .any(|intent| intent.path_policy_class == Some(PointerPathPolicyClass::EdgeAware))
        );
        assert!(
            metrics
                .primitive_steps
                .iter()
                .any(|step| step.command_class == PrimitiveCommandClass::PointerDown)
        );
        assert!(
            driver
                .intent_trace()
                .iter()
                .flat_map(|intent| intent.expansion_steps.iter())
                .any(|step| step.segment == PointerPathSegment::ThresholdCrossing)
        );
        for key in pth1.expected_coverage.iter() {
            assert!(driver.coverage().contains(key));
        }
    }

    #[test]
    fn kbd1_generator_emits_traversal_before_activation() {
        let lv1 = find_interaction_fixture(LIST_VIEW_RESIZE_LV1_FIXTURE_ID)
            .expect("lv1 fixture must be registered");
        let kbd1 = find_interaction_generator(GEN_346_KBD1_ID)
            .expect("kbd1 generator must be registered")
            .build(lv1, 23)
            .expect("kbd1 must build against lv1");

        assert_eq!(kbd1.generator_classes, KBD1_CLASSES);
        assert_eq!(
            kbd1.intended_target.class,
            GeneratedTargetClass::KeyboardActivationTarget
        );
        assert_eq!(kbd1.intended_target.point, None);
        assert_eq!(kbd1.incidental_targets.len(), 1);
        assert_eq!(
            kbd1.incidental_targets[0].class,
            GeneratedTargetClass::KeyboardTraversalStep
        );
        assert_eq!(kbd1.incidental_targets[0].point, None);
        assert!(!kbd1.uses_instant_pointer_path());

        let mut driver = InteractionDriver::new();
        kbd1.execute(&mut driver)
            .expect("kbd1 must execute through the interaction driver");
        let metrics = driver.trace_metrics();

        assert_eq!(metrics.intent_count, 1);
        assert_eq!(
            metrics.intent_steps[0].command_class,
            IntentCommandClass::KeyboardNavigation
        );
        assert_eq!(metrics.intent_steps[0].path_policy_class, None);
        assert_eq!(
            metrics.intent_steps[0].keyboard_navigation_policy,
            Some(KeyboardNavigationPolicy::TraversalBeforeActivation)
        );
        assert!(metrics.primitive_step_count >= 6);
        assert_eq!(metrics.pointer_sample_count, 0);
        for key in kbd1.expected_coverage.iter() {
            assert!(driver.coverage().contains(key));
        }
    }

    #[test]
    fn generator_fixture_query_is_deterministic_and_fixture_scoped() {
        let lv1 = find_interaction_fixture(LIST_VIEW_RESIZE_LV1_FIXTURE_ID)
            .expect("lv1 fixture must be registered");
        let lv2 = find_interaction_fixture(LIST_VIEW_RESIZE_LV2_FIXTURE_ID)
            .expect("lv2 fixture must be registered");

        let lv1_scenarios = generate_scenarios_for_fixture(lv1, 19);
        let lv2_scenarios = generate_scenarios_for_fixture(lv2, 19);

        assert_eq!(lv1_scenarios.len(), 3);
        assert_eq!(lv2_scenarios.len(), 1);
        assert_eq!(lv1_scenarios[0].generator_id, GEN_346_RSZ1_ID);
        assert_eq!(lv1_scenarios[1].generator_id, GEN_346_PTH1_ID);
        assert_eq!(lv1_scenarios[2].generator_id, GEN_346_KBD1_ID);
        assert_eq!(lv2_scenarios[0].generator_id, GEN_346_RSZ2_ID);
        assert!(
            lv1_scenarios
                .iter()
                .chain(lv2_scenarios.iter())
                .all(|scenario| !scenario.uses_instant_pointer_path())
        );
    }
}
