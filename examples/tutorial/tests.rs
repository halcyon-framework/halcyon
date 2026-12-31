use super::*;

#[test]
fn tutorial_procedure_requires_the_committed_counter_and_separate_acknowledgment() {
    let mut procedure = Procedure::new();
    procedure.apply(Command::Increment);
    assert_eq!(procedure.counter, 1);
    assert!(!procedure.controller.is_active());
    procedure.apply(Command::Start);
    assert_eq!(procedure.controller.current_step_id(), Some(TutorialStepId(1)));
    procedure.apply(Command::Next);
    assert_eq!(procedure.controller.current_step_id(), Some(TutorialStepId(2)));
    let instruction = procedure.instruction().to_owned();
    procedure.apply(Command::Next);
    procedure.apply(Command::Acknowledge);
    assert_eq!(procedure.controller.current_step_id(), Some(TutorialStepId(2)));
    assert_eq!(procedure.instruction(), instruction);
    assert_eq!(procedure.counter, 1);
    assert!(!procedure.available(Command::Next));

    procedure.apply(Command::Increment);
    assert_eq!(procedure.counter, 2);
    assert_eq!(procedure.controller.current_step_id(), Some(TutorialStepId(3)));
    assert!(procedure.available(Command::Acknowledge));
    procedure.apply(Command::Acknowledge);
    assert!(!procedure.controller.is_active());
    assert_eq!(procedure.status, "Procedure complete.");
    procedure.apply(Command::Increment);
    assert_eq!(procedure.counter, 3);

    procedure.apply(Command::Start);
    procedure.apply(Command::Next);
    procedure.apply(Command::Dismiss);
    assert!(!procedure.controller.is_active());
    assert_eq!(procedure.status, "Procedure dismissed.");
    assert!(procedure.instruction.is_none());
    procedure.apply(Command::Start);
    assert_eq!(procedure.controller.current_step_id(), Some(TutorialStepId(1)));
    assert_eq!(procedure.counter, 3);

    procedure.apply(Command::Next);
    procedure.counter = u32::MAX;
    procedure.apply(Command::Increment);
    assert_eq!(procedure.counter, u32::MAX);
    assert_eq!(procedure.controller.current_step_id(), Some(TutorialStepId(2)), "a refused counter change is not task success");
}
