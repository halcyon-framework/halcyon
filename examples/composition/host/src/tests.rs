use super::*;
use halcyon::core::{
    app::{AppContext, ModalStack, ScreenStack},
    theme::Theme,
};
use model::{Admission, Owner};
use std::{sync::mpsc, time::Duration};

fn mounted() -> (CompositionScreen, AppContext, WidgetTree) {
    let mut screen = CompositionScreen::new();
    let mut app = AppContext::new(Theme::light());
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    screen.mount(&mut ScreenFrameContext {
        app:         &mut app,
        tree:        &mut tree,
        parent_node: parent,
    });
    (screen, app, tree)
}

fn context<R>(
    screen: &mut CompositionScreen,
    app: &mut AppContext,
    tree: &mut WidgetTree,
    operation: impl FnOnce(&mut CompositionScreen, &mut ScreenContext<'_>) -> R,
) -> R {
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let mut cx = ScreenContext::new(app, &mut screens, &mut modals, None);
    cx.tree = Some(tree);
    operation(screen, &mut cx)
}

fn command(screen: &mut CompositionScreen, app: &mut AppContext, tree: &mut WidgetTree, request: ActionRequest) -> ActionOutcome {
    let claim = screen.evaluate_action(&request, None);
    let ActionClaim::Present { subject, .. } = claim else {
        panic!("expected a current command: {claim:?}")
    };
    context(screen, app, tree, |screen, cx| {
        let outcome = screen.execute_action(cx, &request, &subject);
        screen.flush_pending_actions(cx);
        outcome
    })
}

fn clean(tree: &mut WidgetTree) {
    let nodes: Vec<_> = tree.iter_nodes().map(|(node, _)| node).collect();
    for id in nodes {
        let node = tree.node_mut(id).unwrap();
        node.dirty_layout = false;
        node.dirty_paint = false;
        node.dirty_composition = false;
    }
}

#[test]
fn complete_e1_failed_e2_fresh_e3_retains_neighbor_draft_and_document_job() {
    let (mut screen, mut app, mut tree) = mounted();
    let (wake, notified) = mpsc::channel();
    screen.transport = Some(Transport::prepare(move || wake.send(()).is_ok()).unwrap());
    let root = screen.mounted.as_ref().unwrap().root.clone();
    let content = screen.mounted.as_ref().unwrap().content.clone();
    let neighbor = screen.members[1].member.root().clone();
    let neighbor_session = screen.members[1].member.session();
    if let Member::Editor(editor) = &screen.members[1].member {
        editor.input().emit("unsaved established neighbor".into());
    }
    let (old, input, key) = match &screen.members[0].member {
        Member::Editor(editor) => (editor.session(), editor.input(), editor.draft_key()),
        _ => unreachable!(),
    };
    input.emit("preserved E1 draft".into());
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.drain_values(cx));
    assert_eq!(screen.documents.draft(old).unwrap().text, "preserved E1 draft");
    assert_eq!(command(&mut screen, &mut app, &mut tree, components::PREVIEW.request(old.serial())), ActionOutcome::Handled);
    assert_eq!(command(&mut screen, &mut app, &mut tree, components::ANALYZE.request(DocumentId::A as u64)), ActionOutcome::Handled);
    let preview = transport::tests::take(screen.transport.as_ref().unwrap());
    let document_job = transport::tests::take(screen.transport.as_ref().unwrap());
    assert_eq!(preview.completion.ticket.owner, Owner::Preview(old));
    assert_eq!(screen.ledger.outstanding(), 2, "real accepted packets remain pending at retirement");
    assert_eq!(screen.leases.len(), 2);
    assert_eq!(command(&mut screen, &mut app, &mut tree, components::REMOVE.request(old.serial())), ActionOutcome::Handled);
    let residents = tree.iter_nodes().count();
    let registrations = screen.documents.registrations();
    assert_eq!(command(&mut screen, &mut app, &mut tree, FAIL_OPEN.request(())), ActionOutcome::Handled);
    assert!(screen.notice.contains("Open refused after candidate installation"));
    assert_eq!(tree.iter_nodes().count(), residents);
    assert_eq!(screen.documents.registrations(), registrations);
    assert_eq!(command(&mut screen, &mut app, &mut tree, REOPEN.request(())), ActionOutcome::Handled);
    let fresh = screen
        .members
        .iter()
        .find_map(|slot| match &slot.member {
            Member::Editor(editor) if editor.draft_key() == key => Some(editor.session()),
            _ => None,
        })
        .unwrap();
    assert_ne!(old, fresh);
    input.emit("late E1 writer".into());
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(screen.documents.draft(fresh).unwrap().text, "preserved E1 draft");

    preview.publish();
    document_job.publish();
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(screen.ledger.outstanding(), 0);
    assert_eq!(screen.leases.len(), 2, "receipt before terminal cannot release actual leases");
    assert!(screen.ledger.describe(fresh, DocumentId::A).contains("Preview none"));
    assert_eq!(screen.ledger.jobs[0], Some(document_job.completion));
    assert_eq!(screen.ledger.admit(preview.completion, &screen.documents), Admission::Duplicate);
    assert_eq!(screen.ledger.admit(document_job.completion, &screen.documents), Admission::Duplicate);
    preview.finish();
    document_job.finish();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert!(screen.leases.is_empty());
    assert_eq!(screen.ledger.remembered(), 2);
    assert!(tree.resolve_widget(&root).is_ok());
    assert!(tree.resolve_widget(&content).is_ok());
    assert!(tree.resolve_widget(&neighbor).is_ok());
    assert!(screen.documents.current(neighbor_session));
    assert_eq!(screen.documents.draft(neighbor_session).unwrap().text, "unsaved established neighbor");
    assert!(
        screen
            .members
            .iter()
            .find(|slot| slot.member.session() == fresh)
            .unwrap()
            .member
            .revision()
            .is_some()
    );
    transport::tests::stop(screen.transport.take().unwrap());
}

#[test]
fn lifecycle_app_root_cover_return_retires_views_and_keeps_document_transport() {
    use halcyon::core::app::AppRoot;
    let mut screen = CompositionScreen::new();
    let documents = screen.documents.clone();
    let seed = documents.open(DraftKey::new(0).unwrap(), DocumentId::A).unwrap();
    documents
        .accept(components::DraftOutput {
            session:  seed.id,
            document: seed.document,
            key:      seed.key,
            text:     "retained root draft".into(),
        })
        .unwrap();
    documents.retire(seed.id);
    let (wake, notified) = mpsc::channel();
    screen.transport = Some(Transport::prepare(move || wake.send(()).is_ok()).unwrap());
    let work = screen.ledger.job(documents.snapshot(DocumentId::A)).unwrap();
    screen.launch(work);
    let held = transport::tests::take(screen.transport.as_ref().unwrap());
    let closed = transport::tests::closed_probe(screen.transport.as_ref().unwrap());
    screen.transport.as_ref().unwrap().start();
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut root = AppRoot::new(AppContext::new(Theme::light()), parent);
    root.push_screen(Box::new(screen));
    root.rebuild_active_view(&mut tree);
    assert_eq!(documents.registrations(), 3);
    let initial = tree.widget_handle::<Flex>(tree.children(parent)[0]).unwrap();
    let residents = tree.iter_nodes().count();

    let cover = CompositionScreen::new();
    let covered_documents = cover.documents.clone();
    root.push_screen(Box::new(cover));
    assert_eq!(documents.registrations(), 0, "actual AppRoot tree-less leave must retire every view");
    assert!(!closed(), "covered document work keeps its original producer route");
    root.rebuild_active_view(&mut tree);
    assert_eq!(tree.resolve_widget(&initial), Err(WidgetAccessError::RetiredMount));
    held.publish();
    held.finish();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();

    drop(root.pop_screen().unwrap());
    assert_eq!(covered_documents.registrations(), 0);
    root.rebuild_active_view(&mut tree);
    assert_eq!(documents.registrations(), 3);
    assert_eq!(tree.iter_nodes().count(), residents);
    assert_ne!(tree.widget_handle::<Flex>(tree.children(parent)[0]).unwrap(), initial);
    assert!(!closed(), "return must not replace or close the admitted transport");
    let request = components::ANALYZE.request(DocumentId::A as u64);
    assert!(matches!(root.screens.current_mut().unwrap().evaluate_action(&request, None),
        ActionClaim::Present { facts, .. } if facts.availability != ActionAvailability::Enabled));
    let mut settlement = ScreenStack::new();
    {
        let mut cx = ScreenContext::new(&mut root.context, &mut settlement, &mut root.modals, None);
        cx.tree = Some(&mut tree);
        root.screens.current_mut().unwrap().flush_pending_actions(&mut cx);
    }
    assert!(matches!(root.screens.current_mut().unwrap().evaluate_action(&request, None),
        ActionClaim::Present { facts, .. } if facts.availability == ActionAvailability::Enabled));
    {
        let mut cx = ScreenContext::new(&mut root.context, &mut settlement, &mut root.modals, None);
        cx.tree = Some(&mut tree);
        root.screens.current_mut().unwrap().flush_pending_actions(&mut cx);
    }
    root.clear_screens();
    assert_eq!(documents.registrations(), 0);
    assert!(closed(), "destruction closes the actual document transport");
    let restored = documents.open(DraftKey::new(0).unwrap(), DocumentId::A).unwrap();
    assert_eq!(restored.draft.text, "retained root draft");
    documents.retire(restored.id);
}

#[test]
fn lifecycle_tree_less_leave_settles_forms_retires_views_and_reflows_fresh_owners() {
    let (mut screen, mut app, mut tree) = mounted();
    command(&mut screen, &mut app, &mut tree, ADD_SUMMARY.request(()));
    let old_roots: Vec<_> = screen.members.iter().map(|slot| slot.member.root().clone()).collect();
    let old_sessions: Vec<_> = screen.members.iter().map(|slot| slot.member.session()).collect();
    let (old, input, key) = match &screen.members[0].member {
        Member::Editor(editor) => (editor.session(), editor.input(), editor.draft_key()),
        _ => unreachable!(),
    };
    let (wake, notified) = mpsc::channel();
    screen.transport = Some(Transport::prepare(move || wake.send(()).is_ok()).unwrap());
    command(&mut screen, &mut app, &mut tree, components::PREVIEW.request(old.serial()));
    command(&mut screen, &mut app, &mut tree, components::ANALYZE.request(DocumentId::A as u64));
    let preview = transport::tests::take(screen.transport.as_ref().unwrap());
    let document = transport::tests::take(screen.transport.as_ref().unwrap());
    let document_completion = document.completion;
    screen.transport.as_ref().unwrap().start();
    assert_eq!(screen.transport.as_ref().unwrap().thread_count(), 2);
    input.emit("emitted immediately before leave".into());
    screen.pending.push_back(Structural::Fail);
    let old_root = screen.mounted.as_ref().unwrap().root.clone();
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    {
        let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
        assert!(cx.tree.is_none());
        screen.on_leave(&mut cx);
    }
    assert!(screen.members.is_empty());
    assert_eq!(screen.documents.registrations(), 0);
    assert!(screen.pending.is_empty());
    assert!(screen.mounted.is_none());
    assert!(old_sessions.iter().all(|session| !screen.documents.current(*session)));
    assert!(screen.ledger.describe(old, DocumentId::A).contains("Preview retired"));
    assert_eq!(screen.ledger.outstanding(), 2);
    assert_eq!(screen.leases.len(), 2);
    assert!(!screen.transport.as_ref().unwrap().closed());

    // AppRoot owns subtree removal; this detailed owner witness mirrors that
    // public tree operation after the separate actual stack-path regression.
    let old_node = tree.resolve_widget(&old_root).unwrap();
    tree.remove_node(old_node);
    {
        let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
        screen.on_enter(&mut cx);
    }
    let parent = tree.root().unwrap();
    screen.mount(&mut ScreenFrameContext {
        app:         &mut app,
        tree:        &mut tree,
        parent_node: parent,
    });
    assert_eq!(screen.members.len(), 4, "return restores the retained heterogeneous selection");
    assert_eq!(screen.documents.registrations(), 4);
    let fresh = screen
        .members
        .iter()
        .find_map(|slot| match &slot.member {
            Member::Editor(editor) if editor.draft_key() == key => Some(editor.session()),
            _ => None,
        })
        .unwrap();
    assert!(!old_sessions.contains(&fresh));
    assert_eq!(screen.documents.draft(fresh).unwrap().text, "emitted immediately before leave");
    assert!(old_roots.iter().all(|root| tree.resolve_widget(root) == Err(WidgetAccessError::RetiredMount)));
    input.emit("late retired form".into());
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(screen.documents.draft(fresh).unwrap().text, "emitted immediately before leave");
    preview.publish();
    document.publish();
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(screen.ledger.outstanding(), 0);
    assert_eq!(screen.leases.len(), 2);
    assert_eq!(screen.ledger.jobs[0], Some(document_completion));
    assert!(screen.ledger.describe(fresh, DocumentId::A).contains("Preview none"));
    assert_eq!(screen.ledger.admit(document_completion, &screen.documents), Admission::Duplicate);
    assert_eq!(screen.ledger.admit(preview.completion, &screen.documents), Admission::Duplicate);
    preview.finish();
    document.finish();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert!(screen.leases.is_empty());
    assert_eq!(screen.ledger.remembered(), 2);
    assert!(
        screen
            .members
            .iter()
            .all(|slot| slot.member.revision() == Some(screen.documents.snapshot(slot.member.document()).revision))
    );
    clean(&mut tree);
    screen.update(&mut tree);
    assert!(tree.iter_nodes().all(|(_, n)| !n.dirty_layout && !n.dirty_paint));
    let closed = transport::tests::closed_probe(screen.transport.as_ref().unwrap());
    let handles = transport::tests::take_join_handles(screen.transport.as_mut().unwrap());
    assert_eq!(handles.len(), 2);
    let documents = screen.documents.clone();
    drop(screen);
    assert_eq!(documents.registrations(), 0);
    assert!(closed());
    // Joining already signalled workers is confined to this test, after owner drop.
    for handle in handles {
        handle.join().unwrap();
    }
}

#[test]
fn lifecycle_removal_wrong_tree_keeps_both_host_member_kinds_for_retry() {
    for index in [0, 2] {
        let (mut screen, mut app, mut tree) = mounted();
        let session = screen.members[index].member.session();
        let root = screen.members[index].member.root().clone();
        let count = tree.iter_nodes().count();
        let registrations = screen.documents.registrations();
        let mut wrong = WidgetTree::new();
        wrong.create_root(Box::new(Flex::column()), None, 0);
        let error = context(&mut screen, &mut app, &mut wrong, |screen, cx| screen.remove(cx, session))
            .err()
            .expect("wrong tree must refuse");
        assert_eq!(error, WidgetAccessError::WrongTree.to_string());
        assert_eq!(screen.members.len(), 3);
        assert_eq!(screen.documents.registrations(), registrations);
        assert!(screen.documents.current(session));
        assert_eq!(tree.iter_nodes().count(), count);
        assert!(tree.resolve_widget(&root).is_ok());
        context(&mut screen, &mut app, &mut tree, |screen, cx| screen.remove(cx, session)).unwrap();
        assert!(!screen.documents.current(session));
        assert_eq!(screen.members.len(), 2);
        assert_eq!(tree.resolve_widget(&root), Err(WidgetAccessError::RetiredMount));
    }
}

#[test]
fn lifecycle_already_retired_ui_still_retires_its_logical_registration() {
    for index in [0, 2] {
        let (mut screen, mut app, mut tree) = mounted();
        let session = screen.members[index].member.session();
        let root = screen.members[index].member.root().clone();
        let node = tree.resolve_widget(&root).unwrap();
        tree.remove_node(node);
        assert_eq!(tree.resolve_widget(&root), Err(WidgetAccessError::RetiredMount));
        context(&mut screen, &mut app, &mut tree, |screen, cx| screen.remove(cx, session)).unwrap();
        assert_eq!(screen.members.len(), 2);
        assert_eq!(screen.documents.registrations(), 2);
        assert!(!screen.documents.current(session));
    }
}

#[test]
fn seven_views_project_one_revision_and_a_real_refusal_never_replays_peers() {
    let (mut screen, mut app, mut tree) = mounted();
    let remove = screen.members[2].member.session();
    command(&mut screen, &mut app, &mut tree, components::REMOVE.request(remove.serial()));
    for _ in 2..VIEW_LIMIT {
        assert_eq!(command(&mut screen, &mut app, &mut tree, ADD_A.request(())), ActionOutcome::Handled);
    }
    assert_eq!(screen.members.len(), VIEW_LIMIT);
    assert_eq!(screen.documents.registrations(), VIEW_LIMIT);
    let roots: Vec<_> = screen.members.iter().map(|slot| slot.member.root().clone()).collect();
    let root = screen.mounted.as_ref().unwrap().root.clone();
    let first = screen.members[0].member.session();
    if let Member::Editor(editor) = &screen.members[0].member {
        editor.input().emit("one accepted committed revision".into());
    }
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.drain_values(cx));
    screen.documents.apply(first).unwrap();
    let retired = tree.resolve_widget(&roots[3]).unwrap();
    tree.remove_node(retired);
    screen.update(&mut tree);
    for (index, slot) in screen.members.iter().enumerate() {
        assert_eq!(slot.member.revision(), Some(if index == 3 { 1 } else { 2 }));
    }
    assert!(screen.notice.contains("Projection refused"));
    clean(&mut tree);
    screen.update(&mut tree);
    assert!(tree.iter_nodes().all(|(_, node)| !node.dirty_layout && !node.dirty_paint), "successful peers are not replayed on retry");
    assert_eq!(screen.documents.snapshot(DocumentId::A).revision, 2);
    for (index, handle) in roots.iter().enumerate() {
        assert_eq!(tree.resolve_widget(handle).is_ok(), index != 3);
    }
    assert!(tree.resolve_widget(&root).is_ok());
    assert!(!screen.take_rebuild_flag());
    let failed = screen.members[3].member.session();
    command(&mut screen, &mut app, &mut tree, components::REMOVE.request(failed.serial()));
    command(&mut screen, &mut app, &mut tree, REOPEN.request(()));
    assert_eq!(screen.members.len(), VIEW_LIMIT);
}

#[test]
fn eight_leases_require_receipt_and_terminal_with_shared_four_record_retirement_budget() {
    let (mut screen, mut app, mut tree) = mounted();
    let (wake, notified) = mpsc::channel();
    screen.transport = Some(Transport::prepare(move || wake.send(()).is_ok()).unwrap());
    let view = screen.members[0].member.session();
    let mut held = Vec::new();
    for _ in 0..model::REQUEST_LIMIT {
        assert_eq!(command(&mut screen, &mut app, &mut tree, components::PREVIEW.request(view.serial())), ActionOutcome::Handled);
        held.push(transport::tests::take(screen.transport.as_ref().unwrap()));
    }
    assert_eq!(screen.leases.len(), 8);
    for item in &held {
        item.publish();
    }
    screen.settle_transport();
    assert_eq!(screen.ledger.outstanding(), 4);
    screen.settle_transport();
    assert_eq!(screen.ledger.outstanding(), 0);
    assert_eq!(screen.leases.len(), 8);
    assert_eq!(screen.capacity(), Err(Refusal::Busy));
    assert!(matches!(command(&mut screen, &mut app, &mut tree, components::PREVIEW.request(view.serial())), ActionOutcome::Rejected(_)));
    for item in held {
        item.finish();
    }
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    screen.settle_transport();
    assert_eq!(screen.leases.len(), 4);
    screen.settle_transport();
    assert!(screen.leases.is_empty());
    assert_eq!(screen.ledger.remembered(), 8);
    assert_eq!(screen.capacity(), Ok(()));
    transport::tests::stop(screen.transport.take().unwrap());
}

#[test]
fn retarget_settles_original_subject_conflict_cancel_and_repeated_lifetimes_stay_bounded() {
    let (mut screen, mut app, mut tree) = mounted();
    let first = screen.members[0].member.session();
    let peer = screen.members[1].member.session();
    if let Member::Editor(editor) = &screen.members[0].member {
        editor.input().emit("accepted A".into());
    }
    if let Member::Editor(editor) = &screen.members[1].member {
        editor.input().emit("conflicting local A".into());
    }
    assert_eq!(command(&mut screen, &mut app, &mut tree, components::APPLY.request(first.serial())), ActionOutcome::Handled);
    assert!(matches!(command(&mut screen, &mut app, &mut tree, components::APPLY.request(peer.serial())), ActionOutcome::Rejected(_)));
    assert_eq!(screen.documents.draft(peer).unwrap().text, "conflicting local A");
    command(&mut screen, &mut app, &mut tree, components::CANCEL.request(peer.serial()));
    assert_eq!(screen.documents.draft(peer).unwrap().text, "accepted A");
    let original = screen.members[0].member.root().clone();
    command(&mut screen, &mut app, &mut tree, components::RETARGET.request(first.serial()));
    assert_eq!(tree.resolve_widget(&original), Err(WidgetAccessError::RetiredMount));
    let retargeted = screen.members.iter().find(|slot| slot.index == 0).unwrap().member.session();
    assert_eq!(screen.documents.draft(retargeted).unwrap().text, screen.documents.snapshot(DocumentId::B).text.as_ref());
    let baseline = tree.iter_nodes().count();
    for _ in 0..24 {
        let view = screen.members.iter().find(|slot| slot.index == 0).unwrap().member.session();
        command(&mut screen, &mut app, &mut tree, components::REMOVE.request(view.serial()));
        command(&mut screen, &mut app, &mut tree, FAIL_OPEN.request(()));
        command(&mut screen, &mut app, &mut tree, REOPEN.request(()));
        assert_eq!(tree.iter_nodes().count(), baseline);
        assert_eq!(screen.documents.registrations(), 3);
        assert!(screen.leases.is_empty());
        assert_eq!(screen.ledger.outstanding(), 0);
        assert!(screen.documents.draft_count() <= 14);
    }
}

#[test]
fn independent_document_jobs_duplicates_and_out_of_order_previews_use_the_production_ledger() {
    let documents = Documents::new();
    let a = documents.open(DraftKey::new(0).unwrap(), DocumentId::A).unwrap().id;
    let b = documents.open(DraftKey::new(1).unwrap(), DocumentId::B).unwrap().id;
    let mut ledger = Ledger::new();
    ledger.attach(a, DocumentId::A);
    ledger.attach(b, DocumentId::B);
    let first = ledger.preview(a, documents.snapshot(DocumentId::A)).unwrap();
    let second = ledger.preview(a, documents.snapshot(DocumentId::A)).unwrap();
    let third = ledger.preview(a, documents.snapshot(DocumentId::A)).unwrap();
    let ja = ledger.job(documents.snapshot(DocumentId::A)).unwrap();
    let jb = ledger.job(documents.snapshot(DocumentId::B)).unwrap();
    let complete = |work: &Work| Completion {
        ticket: work.ticket,
        result: Ok(components::AnalysisStats::analyze(&work.input)),
    };
    assert_eq!(ledger.admit(complete(&third), &documents), Admission::Accepted);
    assert_eq!(ledger.admit(complete(&second), &documents), Admission::Superseded);
    assert_eq!(ledger.admit(complete(&first), &documents), Admission::Superseded);
    ledger.retire(a);
    documents.retire(a);
    assert_eq!(ledger.admit(complete(&jb), &documents), Admission::Accepted);
    assert_eq!(ledger.admit(complete(&ja), &documents), Admission::Accepted);
    assert_eq!(ledger.admit(complete(&ja), &documents), Admission::Duplicate);
    assert_eq!(ledger.jobs, [Some(complete(&ja)), Some(complete(&jb))]);
    assert_eq!(ledger.outstanding(), 0);
}

#[test]
fn running_pool_repeated_requests_keep_two_threads_and_wait_for_domain_and_lease_retirement() {
    let (mut screen, mut app, mut tree) = mounted();
    let (wake, notified) = mpsc::channel();
    screen.transport = Some(Transport::new(move || wake.send(()).is_ok()).unwrap());
    let view = screen.members[0].member.session();
    for _ in 0..24 {
        assert_eq!(command(&mut screen, &mut app, &mut tree, components::PREVIEW.request(view.serial())), ActionOutcome::Handled);
        while screen.ledger.outstanding() > 0 || !screen.leases.is_empty() {
            notified.recv_timeout(Duration::from_secs(2)).unwrap();
            let before = screen.ledger.outstanding();
            screen.settle_transport();
            assert!(before - screen.ledger.outstanding() <= DRAIN_BUDGET);
        }
        assert_eq!(screen.transport.as_ref().unwrap().thread_count(), 2);
        assert!(screen.ledger.remembered() <= model::HISTORY_LIMIT);
        assert_eq!(screen.documents.registrations(), 3);
    }
    transport::tests::stop(screen.transport.take().unwrap());
}
