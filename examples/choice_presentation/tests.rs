use super::*;

#[test]
fn hal421_example_value_preparation_and_action_admission() {
    let mut model = ChoiceModel::new();
    let first = OptionId::from_raw(1);
    let selected = OptionId::from_raw(2);
    assert_eq!(model.associated, selected);
    let prepared = model.prepare(first).unwrap();
    assert!(prepared.changed);
    assert_eq!((model.associated, model.value_writes), (selected, 0));
    assert!(model.prepare(OptionId::from_raw(3)).is_none());
    assert!(model.prepare(OptionId::from_raw(4)).is_none());
    assert!(model.prepare(OptionId::from_raw(99)).is_none());
    assert!(model.toggle_pin(first, SubjectAction::TogglePin));
    assert!(!model.toggle_pin(selected, SubjectAction::TogglePin));
    assert_eq!((model.associated, model.secondary_effects), (selected, 1));
    assert!(model.subject(first).unwrap().pinned);
    model.reverse_offers();
    assert_eq!(model.subjects.last().unwrap().id, first);
    // The prospective transition alone has never published anything.
    assert_eq!(model.value_writes, 0);
    assert!(model.subject(first).unwrap().pinned);
}
