use super::*;
use halcyon::core::app::{AppContext, ModalStack, ScreenStack, WindowOpenErrorKind};
use halcyon::core::theme::Theme;

fn shared() -> Rc<RefCell<Experiment>> {
    Rc::new(RefCell::new(Experiment {
        name: "Initial".into(),
        mode: Mode::Survey,
        revision: 1,
    }))
}

fn context<'a>(
    app: &'a mut AppContext,
    screens: &'a mut ScreenStack,
    modals: &'a mut ModalStack,
) -> ScreenContext<'a> {
    ScreenContext::new(app, screens, modals, None)
}

#[test]
fn editor_owned_drains_preserve_conflict_then_explicit_reload_and_retired_writer_isolation() {
    let shared = shared();
    let mut a = ExperimentEditor::new(Editor::A, shared.clone());
    let mut b = ExperimentEditor::new(Editor::B, shared.clone());
    let old_name = b.values.name.writer();
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = context(&mut app, &mut screens, &mut modals);
    a.values.name.writer().set("A draft".into());
    a.values.mode.writer().set(Mode::Detailed);
    a.flush_pending_actions(&mut cx);
    b.values.name.writer().set("B committed".into());
    assert_eq!(
        b.execute_action(&mut cx, &APPLY.request(()), &ActionSubject::new(Editor::B)),
        ActionOutcome::Handled
    );
    assert_eq!(
        (shared.borrow().name.as_str(), shared.borrow().revision),
        ("B committed", 2)
    );
    assert_eq!(
        a.execute_action(&mut cx, &APPLY.request(()), &ActionSubject::new(Editor::A)),
        ActionOutcome::Handled
    );
    assert_eq!(
        (a.draft.name.as_str(), a.draft.mode, a.draft.revision),
        ("A draft", Mode::Detailed, 1)
    );
    assert!(a.status.starts_with("Conflict:"));
    assert_eq!(
        a.execute_action(&mut cx, &RELOAD.request(()), &ActionSubject::new(Editor::A)),
        ActionOutcome::Handled
    );
    assert_eq!(a.draft, *shared.borrow());
    assert_eq!(
        b.window_close_requested(&mut cx),
        WindowCloseDecision::Close
    );
    a.values.name.writer().set("Later peer commit".into());
    assert_eq!(
        a.execute_action(&mut cx, &APPLY.request(()), &ActionSubject::new(Editor::A)),
        ActionOutcome::Handled
    );
    assert_eq!(
        b.window_close_requested(&mut cx),
        WindowCloseDecision::Close,
        "a peer revision does not manufacture an unsaved local edit"
    );
    drop(b);
    let mut replacement = ExperimentEditor::new(Editor::B, shared.clone());
    old_name.set("obsolete B".into());
    assert_eq!(
        replacement.values.drain(&cx),
        (None, None),
        "retired writer cannot reach the fresh receiver before domain policy"
    );
    replacement.values.name.writer().set("fresh B".into());
    replacement.flush_pending_actions(&mut cx);
    assert_eq!(replacement.draft.name, "fresh B");
    assert_eq!(shared.borrow().name, "Later peer commit");
}

#[test]
fn clean_secondary_close_is_immediate_dirty_close_is_local_coalesced_and_never_applies() {
    let shared = shared();
    let mut b = ExperimentEditor::new(Editor::B, shared.clone());
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = context(&mut app, &mut screens, &mut modals);
    assert_eq!(
        b.window_close_requested(&mut cx),
        WindowCloseDecision::Close
    );
    b.values.name.writer().set("pending before close".into());
    assert_eq!(
        b.window_close_requested(&mut cx),
        WindowCloseDecision::KeepOpen
    );
    assert_eq!(b.draft.name, "pending before close");
    assert!(b.close_dialog);
    assert_eq!(
        b.window_close_requested(&mut cx),
        WindowCloseDecision::KeepOpen
    );
    b.close_answer.set(Some(false));
    b.flush_pending_actions(&mut cx);
    assert!(!b.close_dialog);
    assert_eq!(b.draft.name, "pending before close");
    b.close_answer.set(Some(true));
    b.flush_pending_actions(&mut cx);
    assert_eq!(
        b.window_close_requested(&mut cx),
        WindowCloseDecision::Close
    );
    assert_eq!(shared.borrow().name, "Initial");
}

#[test]
fn boxed_refusal_preserves_the_exact_supplied_non_debug_screen() {
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = context(&mut app, &mut screens, &mut modals);
    let supplied: Box<dyn Screen> = Box::new(ExperimentEditor::new(Editor::B, shared()));
    let identity = &*supplied as *const dyn Screen as *const ();
    let refusal = cx
        .open_boxed_window(WindowOptions::new("Unattached", 640, 480), supplied)
        .unwrap_err();
    assert_eq!(refusal.kind(), WindowOpenErrorKind::UnsupportedRuntime);
    let (_, returned) = refusal.into_parts();
    assert_eq!(&*returned as *const dyn Screen as *const (), identity);
}
