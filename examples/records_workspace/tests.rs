use super::{records_framework, *};
use records_framework::core::app::{AppContext, ModalStack, ScreenStack};

#[test]
fn document_reorder_requires_current_identity_order_and_preserves_record_state() {
    let mut screen = RecordsWorkspace::new();
    let original = screen.records.clone();
    let active = screen.active;
    for (dragged, before, order) in [
        (TabId(99), None, vec![TabId(1), TabId(2)]),
        (TabId(1), Some(TabId(99)), vec![TabId(1), TabId(2)]),
        (TabId(1), Some(TabId(1)), vec![TabId(1), TabId(2)]),
        (TabId(1), Some(TabId(2)), vec![TabId(1), TabId(2)]),
        (TabId(2), None, vec![TabId(1), TabId(2)]),
        (TabId(2), Some(TabId(1)), vec![TabId(2), TabId(1)]),
        (TabId(2), Some(TabId(1)), vec![TabId(1), TabId(1)]),
    ] {
        screen.reorder_records(TabReorderRequest { dragged, before, order });
        assert_eq!(screen.records, original);
        assert_eq!(screen.active, active);
        assert!(!screen.content_dirty);
    }
    screen.reorder_records(TabReorderRequest {
        dragged: TabId(2),
        before:  Some(TabId(1)),
        order:   vec![TabId(1), TabId(2)],
    });
    assert_eq!(screen.records, vec![original[1].clone(), original[0].clone()]);
    assert_eq!(screen.active, active);
    assert!(!screen.content_dirty);
    screen.reorder_records(TabReorderRequest {
        dragged: TabId(1),
        before:  None,
        order:   vec![TabId(1), TabId(2)],
    });
    assert_eq!(screen.records, vec![original[1].clone(), original[0].clone()], "stale preimage cannot publish a replacement order");
}

#[test]
fn drafts_and_views_survive_real_form_drains_and_refused_close() {
    let mut screen = RecordsWorkspace::new();
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    screen.values.draft.writer().set("Retained unsaved λ".into());
    screen.view_sink.set(Some(TabId(1)));
    screen.flush_pending_actions(&mut cx);
    let original = screen.records[0].clone();
    assert_eq!((&original.draft, original.view), (&"Retained unsaved λ".to_owned(), ViewId(1)));
    let description = screen.entries().entries()[0].description.clone();
    screen.document_sink.set(Some(TabId(2)));
    screen.flush_pending_actions(&mut cx);
    screen.view_sink.set(Some(TabId(3)));
    screen.values.draft.writer().set("Independent second draft".into());
    screen.flush_pending_actions(&mut cx);
    screen.document_sink.set(Some(TabId(1)));
    screen.flush_pending_actions(&mut cx);
    assert_eq!(screen.records[0], original);
    assert_eq!((&screen.records[1].draft, screen.records[1].view), (&"Independent second draft".to_owned(), ViewId(3)));
    let before = screen.records.clone();
    let active = screen.active;
    assert!(matches!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(1))), ActionOutcome::Rejected(_)));
    assert_eq!(screen.records, before);
    assert_eq!(screen.active, active);
    assert_eq!(screen.entries().entries()[0].description, description);
}

#[test]
fn explicit_close_subject_never_selects_nonactive_and_active_fallback_is_app_owned() {
    let mut screen = RecordsWorkspace::new();
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    assert_eq!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(2))), ActionOutcome::Handled);
    assert_eq!(screen.active, Some(RecordId(1)));
    screen.values.command.writer().set(Command::Reopen);
    screen.flush_pending_actions(&mut cx);
    assert_eq!(screen.active, Some(RecordId(1)));
    assert_eq!(screen.records[1].id, RecordId(2));
    let original = screen.records[0].clone();
    let replacement = screen.records[1].clone();
    screen.view_sink.set(Some(TabId(1)));
    assert_eq!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(1))), ActionOutcome::Handled);
    assert_eq!(screen.active, Some(RecordId(2)));
    let closed = screen.closed.last().unwrap();
    assert_eq!((closed.id, closed.view), (original.id, ViewId(1)), "pending view stays with the directly closed record");
    assert_eq!((&closed.draft, &closed.committed), (&original.draft, &original.committed));
    assert_eq!(screen.records[0], replacement);
    screen.flush_pending_actions(&mut cx);
    assert_eq!(screen.records[0], replacement, "later reducer cannot transfer a closed record's pending view");
    screen.values.command.writer().set(Command::Add);
    screen.flush_pending_actions(&mut cx);
    screen.select_record(RecordId(3));
    assert!(screen.close(RecordId(3)));
    assert_eq!(screen.active, Some(RecordId(2)));
    assert!(screen.close(RecordId(2)));
    assert_eq!(screen.active, None);
}

#[test]
fn pending_text_precedes_close_and_category_identities_are_independent() {
    let mut screen = RecordsWorkspace::new();
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    screen.values.draft.writer().set("Pending at Close boundary".into());
    assert!(matches!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(1))), ActionOutcome::Rejected(_)));
    let records = screen.records.clone();
    screen.values.commands.writer().set(CommandCategory(1));
    screen.flush_pending_actions(&mut cx);
    assert_eq!((screen.command_category, screen.palette_category, screen.tool_mode), (CommandCategory(1), PaletteCategory(0), ToolMode(0)));
    screen.values.palette.writer().set(PaletteCategory(1));
    screen.flush_pending_actions(&mut cx);
    assert_eq!((screen.command_category, screen.palette_category, screen.tool_mode), (CommandCategory(1), PaletteCategory(1), ToolMode(0)));
    screen.values.tool.writer().set(ToolMode(1));
    screen.flush_pending_actions(&mut cx);
    assert_eq!(screen.records, records);
    assert_eq!(screen.active, Some(RecordId(1)));
}

#[test]
fn apply_freezes_current_record_and_preserves_explicit_close_and_pending_view_ownership() {
    use records_framework::runtime::actions::ActionAvailability;
    let mut screen = RecordsWorkspace::new();
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    assert!(matches!(screen.evaluate_action(&APPLY_DRAFT.request(()), None), ActionClaim::Present { subject, facts }
        if subject.value::<RecordId>() == Some(&RecordId(1)) && matches!(facts.availability, ActionAvailability::Disabled(_))));
    screen.values.draft.writer().set("first remains unsaved".into());
    screen.view_sink.set(Some(TabId(1)));
    screen.document_sink.set(Some(TabId(2)));
    screen.flush_pending_actions(&mut cx);
    let first = screen.records[0].clone();
    screen.values.draft.writer().set("second applied".into());
    screen.view_sink.set(Some(TabId(3)));
    assert_eq!(screen.execute_action(&mut cx, &APPLY_DRAFT.request(()), &ActionSubject::new(RecordId(2))), ActionOutcome::Handled);
    assert_eq!(screen.records[0], first);
    assert_eq!((&screen.records[1].committed, screen.records[1].view), (&"second applied".to_owned(), ViewId(3)));
    assert_eq!(screen.evaluate_action(&APPLY_DRAFT.request(()), Some(&ActionSubject::new(RecordId(1)))), ActionClaim::Rejected(ActionRefusal::BlockedContext));
    assert_eq!(
        screen.evaluate_action(&APPLY_DRAFT.request(()), Some(&ActionSubject::new(RecordId(99)))),
        ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime)
    );
    assert_eq!(screen.evaluate_action(&APPLY_DRAFT.request(()), Some(&ActionSubject::new(99_u64))), ActionClaim::Rejected(ActionRefusal::InvalidRequest));
    screen.select_record(RecordId(1));
    let before = screen.records.clone();
    assert_eq!(
        screen.execute_action(&mut cx, &APPLY_DRAFT.request(()), &ActionSubject::new(RecordId(2))),
        ActionOutcome::Rejected(ActionRefusal::BlockedContext)
    );
    assert_eq!(screen.records, before, "stale Apply cannot substitute the active record");
    assert_eq!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(2))), ActionOutcome::Handled);
    assert_eq!(screen.records, vec![first]);
    assert!(
        matches!(screen.evaluate_action(&CLOSE.request(()), None), ActionClaim::Present { facts, .. } if facts.availability == ActionAvailability::Enabled)
    );
    assert!(matches!(
        screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(1))),
        ActionOutcome::Rejected(ActionRefusal::Disabled(_))
    ));
    assert_eq!(screen.execute_action(&mut cx, &APPLY_DRAFT.request(()), &ActionSubject::new(RecordId(1))), ActionOutcome::Handled);
    assert_eq!(screen.execute_action(&mut cx, &CLOSE.request(()), &ActionSubject::new(RecordId(1))), ActionOutcome::Handled);
    assert_eq!(screen.evaluate_action(&APPLY_DRAFT.request(()), None), ActionClaim::Rejected(ActionRefusal::BlockedContext));
    assert_eq!(screen.evaluate_action(&CLOSE.request(()), None), ActionClaim::Rejected(ActionRefusal::BlockedContext));
}
