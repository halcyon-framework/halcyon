use super::*;
use components::Documents;
use halcyon::{
    core::{
        app::{AppContext, ModalStack, ScreenStack},
        composition::mount,
        layout::Axis,
        scroll_link::ScrollAxis,
        theme::Theme,
    },
    widgets::scroll_area::ScrollArea,
};
use model::{Admission, Completion, Ledger, Owner, Work};
use std::{sync::mpsc, time::Duration};
use transport::{DRAIN_BUDGET, Transport};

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
fn sealed_scroll_body_retains_peers_through_summary_add_remove_and_reopen() {
    fn readout(
        screen: &CompositionScreen,
        tree: &WidgetTree,
        session: SessionId,
    ) -> (WidgetHandle<Flex>, WidgetHandle<Flex>, WidgetHandle<Button>, [WidgetHandle<Label>; 2]) {
        let Member::Readout {
            root,
            summary,
            document,
            revision,
            ..
        } = screen.member(session.serial()).unwrap()
        else {
            panic!("expected the actual Summary member")
        };
        let card = tree.resolve_widget(root).unwrap();
        let body = tree.resolve_widget(summary.root()).unwrap();
        let children = tree.children(card);
        assert_eq!(children.len(), 2);
        assert_eq!(children[0], body);
        let remove = tree.widget_handle::<Button>(children[1]).unwrap();
        assert_eq!(tree.read_widget(&remove, |button| button.text.clone()).unwrap().as_deref(), Some("Remove summary"));
        assert!(tree.children(children[1]).is_empty());
        assert_eq!(tree.read_widget(root, |card| (card.axis(), card.spacing())).unwrap(), (Axis::Vertical, 6.0));
        assert_eq!(tree.read_widget(summary.root(), |body| (body.axis(), body.spacing())).unwrap(), (Axis::Vertical, 4.0));
        let labels = tree.children(body);
        assert_eq!(labels.len(), 2);
        let labels = [tree.widget_handle::<Label>(labels[0]).unwrap(), tree.widget_handle::<Label>(labels[1]).unwrap()];
        let snapshot = screen.runtime.documents.snapshot(*document);
        assert_eq!(*revision, Some(snapshot.revision));
        assert_eq!(
            tree.read_widget(&labels[0], |label| label.text.clone()).unwrap(),
            format!("Summary {} · {document:?} · committed r{}", session.serial(), snapshot.revision)
        );
        assert_eq!(
            tree.read_widget(&labels[1], |label| label.text.clone()).unwrap(),
            format!("{} bytes · {}", snapshot.text.len(), screen.runtime.ledger.borrow().describe(session, *document))
        );
        (root.clone(), summary.root().clone(), remove, labels)
    }

    let (mut screen, mut app, mut tree) = mounted();
    let mounted = screen.mounted.as_ref().unwrap();
    let root = mounted.root.clone();
    let content = mounted.content.clone();
    let root_node = tree.resolve_widget(&root).unwrap();
    let content_node = tree.resolve_widget(&content).unwrap();
    let area_node = tree.node(content_node).unwrap().parent().unwrap();
    let area = tree.widget_handle::<ScrollArea>(area_node).unwrap();
    let root_children = tree.children(root_node);
    assert_eq!(root_children.len(), 5);
    assert_eq!(root_children[4], area_node);
    assert_eq!(tree.children(area_node), [content_node]);
    assert_eq!(tree.read_widget(&area, |area| (area.content(), area.supported_scroll_axis())).unwrap(), (content_node, ScrollAxis::Vertical));
    let placement = tree.node(area_node).unwrap().flex;
    let expected = FlexParams::flexible(1.0);
    assert_eq!((placement.grow, placement.shrink, placement.basis.to_bits()), (expected.grow, expected.shrink, expected.basis.to_bits()));
    assert_eq!(tree.node(area_node).unwrap().z_order, 0);
    assert_eq!(tree.node(content_node).unwrap().z_order, 0);
    assert_eq!(tree.read_widget(&content, |body| (body.axis(), body.spacing())).unwrap(), (Axis::Vertical, 12.0));
    let peers: Vec<_> = screen.members.iter().map(|slot| (slot.member.root().clone(), slot.member.session())).collect();
    let peer_nodes: Vec<_> = peers.iter().map(|(root, _)| tree.resolve_widget(root).unwrap()).collect();
    assert_eq!(tree.children(content_node), peer_nodes);
    let residents: Vec<_> = tree.iter_nodes().map(|(id, node)| (id, node.widget().id())).collect();
    let registrations = screen.runtime.documents.registrations();
    assert_eq!(registrations, 3);
    let Member::Editor(peer) = &screen.members[1].member else { unreachable!() };
    let peer_session = peer.session();
    peer.input().emit("retained peer draft λ".into());

    assert_eq!(command(&mut screen, &mut app, &mut tree, ADD_SUMMARY.request(())), ActionOutcome::Handled);
    let added = screen.members.last().unwrap();
    assert_eq!(added.index, 3);
    assert_eq!(added.member.document(), DocumentId::A);
    let session = added.member.session();
    assert!(peers.iter().all(|(_, peer)| *peer != session));
    let (card, summary, remove, labels) = readout(&screen, &tree, session);
    let card_node = tree.resolve_widget(&card).unwrap();
    let remove_node = tree.resolve_widget(&remove).unwrap();
    assert!(app.set_action_button_gate(&tree, remove_node, true), "actual existing semantic Button binding");
    let mut expected_order = peer_nodes.clone();
    expected_order.push(card_node);
    assert_eq!(tree.children(content_node), expected_order);
    assert_eq!(tree.iter_nodes().count(), residents.len() + 5);
    assert_eq!(screen.runtime.documents.registrations(), registrations + 1);
    assert_eq!(screen.runtime.documents.draft(peer_session).unwrap().text, "retained peer draft λ");
    let removed_ids: Vec<_> = [
        card_node,
        tree.resolve_widget(&summary).unwrap(),
        tree.resolve_widget(&labels[0]).unwrap(),
        tree.resolve_widget(&labels[1]).unwrap(),
        remove_node,
    ]
    .into_iter()
    .map(|node| tree.widget_id_for_node(node).unwrap())
    .collect();
    tree.drain_pending_removals();

    assert_eq!(command(&mut screen, &mut app, &mut tree, components::REMOVE.request(session.serial())), ActionOutcome::Handled);
    assert_eq!(tree.resolve_widget(&card), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&summary), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&remove), Err(WidgetAccessError::RetiredMount));
    for label in &labels {
        assert_eq!(tree.resolve_widget(label), Err(WidgetAccessError::RetiredMount));
    }
    let removed = tree.drain_pending_removals();
    assert_eq!(removed.len(), 5);
    assert_eq!(removed.into_iter().collect::<std::collections::HashSet<_>>(), removed_ids.into_iter().collect());
    assert!(!screen.runtime.documents.current(session));
    assert_eq!(screen.runtime.documents.registrations(), registrations);
    assert_eq!(tree.children(content_node), peer_nodes);
    assert_eq!(tree.iter_nodes().count(), residents.len());

    assert_eq!(command(&mut screen, &mut app, &mut tree, REOPEN.request(())), ActionOutcome::Handled);
    let fresh_session = screen.members.last().unwrap().member.session();
    assert_ne!(fresh_session, session);
    let (fresh_card, fresh_summary, fresh_remove, _) = readout(&screen, &tree, fresh_session);
    assert_ne!(fresh_card, card);
    assert_ne!(fresh_summary, summary);
    assert_ne!(fresh_remove, remove);
    assert!(app.set_action_button_gate(&tree, tree.resolve_widget(&fresh_remove).unwrap(), true));
    assert_eq!(screen.runtime.documents.registrations(), registrations + 1);
    for ((handle, session), node) in peers.iter().zip(&peer_nodes) {
        assert_eq!(tree.resolve_widget(handle), Ok(*node));
        assert!(screen.runtime.documents.current(*session));
    }
    for (node, id) in residents {
        assert_eq!(tree.node(node).unwrap().widget().id(), id);
    }
    assert_eq!(tree.resolve_widget(&root), Ok(root_node));
    assert_eq!(tree.resolve_widget(&content), Ok(content_node));
    assert_eq!(tree.resolve_widget(&area), Ok(area_node));
    assert_eq!(tree.children(root_node), root_children);
    assert_eq!(tree.children(area_node), [content_node]);
    assert_eq!(tree.read_widget(&area, ScrollArea::content).unwrap(), content_node);
    assert_eq!(screen.runtime.documents.draft(peer_session).unwrap().text, "retained peer draft λ");
}

#[test]
fn complete_e1_failed_e2_fresh_e3_retains_neighbor_draft_and_document_job() {
    let (mut screen, mut app, mut tree) = mounted();
    let (wake, notified) = mpsc::channel();
    *screen.runtime.transport.borrow_mut() = Some(Rc::new(Transport::prepare(move || wake.send(()).is_ok()).unwrap()));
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
    assert_eq!(screen.runtime.documents.draft(old).unwrap().text, "preserved E1 draft");
    assert_eq!(command(&mut screen, &mut app, &mut tree, components::PREVIEW.request(old.serial())), ActionOutcome::Handled);
    assert_eq!(command(&mut screen, &mut app, &mut tree, components::ANALYZE.request(DocumentId::A as u64)), ActionOutcome::Handled);
    let preview = transport::tests::take(screen.runtime.route().as_deref().unwrap());
    let document_job = transport::tests::take(screen.runtime.route().as_deref().unwrap());
    assert_eq!(preview.completion.ticket.owner, Owner::Preview(old));
    assert_eq!(screen.runtime.ledger.borrow().outstanding(), 2, "real accepted packets remain pending at retirement");
    assert_eq!(screen.runtime.leases.borrow().len(), 2);
    assert_eq!(command(&mut screen, &mut app, &mut tree, components::REMOVE.request(old.serial())), ActionOutcome::Handled);
    let residents = tree.iter_nodes().count();
    let registrations = screen.runtime.documents.registrations();
    assert_eq!(command(&mut screen, &mut app, &mut tree, FAIL_OPEN.request(())), ActionOutcome::Handled);
    assert!(screen.notice.contains("Open refused after candidate installation"));
    assert_eq!(tree.iter_nodes().count(), residents);
    assert_eq!(screen.runtime.documents.registrations(), registrations);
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
    assert_eq!(screen.runtime.documents.draft(fresh).unwrap().text, "preserved E1 draft");

    preview.publish();
    document_job.publish();
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(screen.runtime.ledger.borrow().outstanding(), 0);
    assert_eq!(screen.runtime.leases.borrow().len(), 2, "receipt before terminal cannot release actual leases");
    assert!(screen.runtime.ledger.borrow().describe(fresh, DocumentId::A).contains("Preview none"));
    assert_eq!(screen.runtime.ledger.borrow().jobs[0], Some(document_job.completion));
    assert_eq!(screen.runtime.ledger.borrow_mut().admit(preview.completion, &screen.runtime.documents), Admission::Duplicate);
    assert_eq!(screen.runtime.ledger.borrow_mut().admit(document_job.completion, &screen.runtime.documents), Admission::Duplicate);
    preview.finish();
    document_job.finish();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert!(screen.runtime.leases.borrow().is_empty());
    assert_eq!(screen.runtime.ledger.borrow().remembered(), 2);
    assert!(tree.resolve_widget(&root).is_ok());
    assert!(tree.resolve_widget(&content).is_ok());
    assert!(tree.resolve_widget(&neighbor).is_ok());
    assert!(screen.runtime.documents.current(neighbor_session));
    assert_eq!(screen.runtime.documents.draft(neighbor_session).unwrap().text, "unsaved established neighbor");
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
    transport::tests::stop(Rc::try_unwrap(screen.runtime.transport.borrow_mut().take().unwrap()).ok().unwrap());
}

fn paired() -> (CompositionScreen, CompositionScreen, AppContext, WidgetTree) {
    let runtime = Rc::new(Runtime::new());
    let mut primary = CompositionScreen::with_runtime(Rc::clone(&runtime), Role::Primary);
    let mut secondary = CompositionScreen::with_runtime(runtime, Role::Secondary);
    let mut app = AppContext::new(Theme::light());
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::row()), None, 0);
    for screen in [&mut primary, &mut secondary] {
        let (parent, ()) = mount(&mut tree, root, flex(Flex::column(), ()).capture()).unwrap();
        let parent_node = tree.resolve_widget(&parent).unwrap();
        screen.mount(&mut ScreenFrameContext {
            app: &mut app,
            tree: &mut tree,
            parent_node,
        });
    }
    (primary, secondary, app, tree)
}

#[test]
fn schema_publication_retires_only_fields_and_refuses_old_work() {
    use components::{DocumentError, DraftOutput, TextSchema};
    use halcyon::{core::rect_authority::PaintAuthorityGuard, prelude::TextField};

    fn descendants(tree: &WidgetTree, root: &WidgetHandle<Flex>) -> Vec<halcyon::core::widget_tree::NodeId> {
        let mut nodes = tree.children(tree.resolve_widget(root).unwrap());
        let mut index = 0;
        while index < nodes.len() {
            nodes.extend(tree.children(nodes[index]));
            index += 1;
        }
        nodes
    }

    fn field(tree: &WidgetTree, root: &WidgetHandle<Flex>) -> WidgetHandle<TextField> {
        let fields: Vec<_> = descendants(tree, root)
            .into_iter()
            .filter_map(|node| tree.widget_handle::<TextField>(node).ok())
            .collect();
        assert_eq!(fields.len(), 1);
        fields[0].clone()
    }

    let (mut primary, mut secondary, mut app, mut tree) = paired();
    assert_eq!(command(&mut primary, &mut app, &mut tree, ADD_B.request(())), ActionOutcome::Handled);
    let (wake, notified) = mpsc::channel();
    *primary.runtime.transport.borrow_mut() = Some(Rc::new(Transport::prepare(move || wake.send(()).is_ok()).unwrap()));
    let route = primary.runtime.route().unwrap();
    let documents = primary.runtime.documents.clone();
    let original = documents.snapshot(DocumentId::A);
    let original_b = documents.snapshot(DocumentId::B);
    let (session, input, key, editor_root) = match &primary.members[0].member {
        Member::Editor(editor) => (editor.session(), editor.input(), editor.draft_key(), editor.root().clone()),
        _ => unreachable!(),
    };
    let (b_session, b_input, b_root) = match &primary.members[3].member {
        Member::Editor(editor) => (editor.session(), editor.input(), editor.root().clone()),
        _ => unreachable!(),
    };
    let text_field = field(&tree, &editor_root);
    let text_node = tree.resolve_widget(&text_field).unwrap();
    let slot = tree.widget_handle::<Flex>(tree.parent(text_node).unwrap()).unwrap();
    let b_field = field(&tree, &b_root);
    let draft_text = format!("SRW retained note λ\n{}", "é".repeat(150));
    input.emit(draft_text.clone());
    b_input.emit("independent B draft".into());
    context(&mut primary, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    let draft = documents.draft(session).unwrap();
    let b_draft = documents.draft(b_session).unwrap();
    assert_eq!(draft.text, draft_text);
    assert_eq!(tree.read_widget(&text_field, |field| field.text().to_owned()).unwrap(), draft_text);
    let apply = components::APPLY.request(session.serial());
    let apply_subject = match primary.evaluate_action(&apply, None) {
        ActionClaim::Present { subject, facts, .. } => {
            assert_eq!(facts.availability, ActionAvailability::Enabled);
            subject
        }
        other => panic!("expected a live enabled Apply: {other:?}"),
    };
    input.emit("an emission held before publication".into());
    let old_output = context(&mut primary, &mut app, &mut tree, |screen, cx| match &mut screen.members[0].member {
        Member::Editor(editor) => editor.drain(cx).unwrap(),
        _ => unreachable!(),
    });
    assert_eq!(command(&mut primary, &mut app, &mut tree, components::PREVIEW.request(session.serial())), ActionOutcome::Handled);
    assert_eq!(command(&mut primary, &mut app, &mut tree, components::ANALYZE.request(DocumentId::A as u64)), ActionOutcome::Handled);
    let old_preview = transport::tests::take(&route);
    let old_job = transport::tests::take(&route);
    assert_eq!(old_preview.completion.ticket.owner, Owner::Preview(session));
    assert_eq!(old_preview.completion.ticket.revision, original.revision);
    assert_eq!(old_job.completion.ticket.owner, Owner::Document(DocumentId::A));
    assert_eq!(old_job.completion.ticket.revision, original.revision);

    let publication = PUBLISH_A.request(());
    assert_eq!(primary.evaluate_action(&publication, None), ActionClaim::Absent);
    assert_eq!(CompositionScreen::new().evaluate_action(&publication, None), ActionClaim::Absent);
    assert_eq!(secondary.evaluate_action(&publication, Some(&ActionSubject::new(DocumentId::B))), ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime));
    match secondary.evaluate_action(&publication, None) {
        ActionClaim::Present { subject, facts, .. } => {
            assert_eq!(subject, ActionSubject::new(DocumentId::A));
            assert_eq!(facts.availability, ActionAvailability::Enabled);
        }
        other => panic!("expected secondary publication admission: {other:?}"),
    }

    let old_a_fields: Vec<_> = [&primary, &secondary]
        .into_iter()
        .flat_map(|screen| screen.members.iter())
        .filter_map(|slot| match &slot.member {
            Member::Editor(editor) if editor.document() == DocumentId::A => Some(field(&tree, editor.root()).erase()),
            _ => None,
        })
        .collect();
    let before: Vec<_> = tree.iter_nodes().map(|(node, _)| (node, tree.any_widget_handle(node).unwrap())).collect();
    let registrations = documents.registrations();
    let drafts = documents.draft_count();
    assert_eq!(command(&mut secondary, &mut app, &mut tree, publication.clone()), ActionOutcome::Handled);
    let published = documents.snapshot(DocumentId::A);
    assert_eq!(published.revision, original.revision + 1);
    assert_eq!(published.text, original.text);
    assert_eq!(documents.text_schema(DocumentId::A), TextSchema::Published);
    assert_eq!(documents.text_schema(DocumentId::B), TextSchema::Editable);
    assert_eq!(documents.snapshot(DocumentId::B), original_b);
    assert_eq!(documents.draft(session).unwrap(), draft);
    assert_eq!(documents.draft(b_session).unwrap(), b_draft);
    assert_eq!(documents.registrations(), registrations);
    assert_eq!(documents.draft_count(), drafts);
    assert!(tree.resolve_widget(&text_field).is_ok(), "secondary never rewrites primary's field");

    primary.update(&mut tree);
    assert_eq!(primary.members[0].member.revision(), Some(original.revision), "property projection cannot claim an unreconciled schema");
    let resident = tree.iter_nodes().count();
    {
        let _paint = PaintAuthorityGuard::enter();
        let Member::Editor(editor) = &mut primary.members[0].member else {
            unreachable!()
        };
        assert!(matches!(editor.reconcile_text_schema(&mut tree, TextSchema::Published, &published), Err(components::OpenError::Mount(_))));
    }
    assert_eq!(tree.iter_nodes().count(), resident);
    assert!(tree.resolve_widget(&text_field).is_ok());
    let field_slot = tree.resolve_widget(&slot).unwrap();
    let extra = mount(&mut tree, field_slot, widget(Label::new("Schema topology witness")).capture()).unwrap();
    context(&mut primary, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    let expected = format!("Field reconciliation refused for session {}: InvalidFieldSlot", session.serial());
    let status = &primary.mounted.as_ref().unwrap().status;
    assert_eq!(tree.read_widget(status, |label| label.text.clone()).unwrap(), expected);
    assert_eq!(tree.resolve_widget(&text_field), Ok(text_node));
    assert_eq!(primary.members[0].member.session(), session);
    assert!(documents.current(session));
    assert_eq!(documents.draft(session).unwrap(), draft);
    assert_eq!(primary.members[0].member.revision(), Some(original.revision));
    let extra_node = tree.resolve_widget(&extra).unwrap();
    tree.remove_node(extra_node);
    context(&mut primary, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(primary.members[0].member.session(), session);
    assert_eq!(primary.members[0].member.root(), &editor_root);
    assert_eq!(primary.members[0].member.revision(), Some(published.revision));
    assert!(documents.current(session));
    assert_eq!(tree.resolve_widget(&text_field), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.iter_nodes().count(), before.len(), "only one field per affected editor is replaced");
    for (node, handle) in &before {
        if old_a_fields.contains(handle) {
            assert_eq!(tree.resolve_widget(handle), Err(WidgetAccessError::RetiredMount));
        } else {
            assert_eq!(tree.resolve_widget(handle), Ok(*node), "editor, Summary, Buttons and all peers keep their exact mounts");
        }
    }

    let children = tree.children(tree.resolve_widget(&slot).unwrap());
    assert_eq!(children.len(), 1);
    let label = tree.widget_handle::<Label>(children[0]).unwrap();
    assert_eq!(tree.read_widget(&label, |label| label.text.clone()).unwrap(), format!("Published text: {}", original.text));
    assert_eq!(tree.read_widget(&b_field, |field| field.text().to_owned()).unwrap(), b_draft.text);
    let validation: Vec<_> = descendants(&tree, &editor_root)
        .into_iter()
        .filter_map(|node| tree.widget_handle::<Label>(node).ok())
        .map(|handle| tree.read_widget(&handle, |label| label.text.clone()).unwrap())
        .filter(|text| text.starts_with("Unsaved draft (base r1): "))
        .collect();
    assert_eq!(validation.len(), 1);
    assert!(validation[0].starts_with(&format!("Unsaved draft (base r1): {}…", draft_text.chars().take(120).collect::<String>())));
    assert_eq!(documents.accept(old_output), Err(DocumentError::SchemaReadOnly));
    assert_eq!(
        documents.accept(DraftOutput {
            session,
            document: DocumentId::B,
            key,
            text: "wrong subject".into()
        }),
        Err(DocumentError::WrongSubject)
    );
    input.emit("late old writer".into());
    context(&mut primary, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(documents.draft(session).unwrap(), draft);
    assert_eq!(documents.apply(session), Err(DocumentError::SchemaReadOnly));
    let old_apply = context(&mut primary, &mut app, &mut tree, |screen, cx| screen.execute_action(cx, &apply, &apply_subject));
    assert!(matches!(old_apply, ActionOutcome::Rejected(ActionRefusal::Disabled(_))));
    assert_eq!(documents.draft(session).unwrap(), draft);
    assert_eq!(documents.snapshot(DocumentId::A), published);
    assert!(matches!(command(&mut secondary, &mut app, &mut tree, publication), ActionOutcome::Rejected(ActionRefusal::Disabled(_))));
    assert_eq!(documents.publish_text_schema(DocumentId::A), Err(DocumentError::SchemaReadOnly));
    assert_eq!(documents.snapshot(DocumentId::A), published);

    old_preview.publish();
    context(&mut primary, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(primary.notice, format!("Request {}: StaleRevision", old_preview.completion.ticket.serial));
    assert_eq!(primary.runtime.ledger.borrow().outstanding(), 1);
    assert!(primary.runtime.ledger.borrow().describe(session, DocumentId::A).contains("Preview none"));
    old_job.publish();
    context(&mut primary, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(primary.runtime.ledger.borrow().jobs[0], Some(old_job.completion));
    assert!(
        primary
            .runtime
            .ledger
            .borrow()
            .describe(session, DocumentId::A)
            .contains(&format!("Document job #{} @r1:", old_job.completion.ticket.serial))
    );
    assert_eq!(command(&mut primary, &mut app, &mut tree, components::PREVIEW.request(session.serial())), ActionOutcome::Handled);
    let fresh = transport::tests::take(&route);
    assert_eq!(fresh.completion.ticket.owner, Owner::Preview(session));
    assert_eq!(fresh.completion.ticket.revision, published.revision);
    fresh.publish();
    context(&mut primary, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(primary.notice, format!("Request {}: Accepted", fresh.completion.ticket.serial));
    assert!(
        primary
            .runtime
            .ledger
            .borrow()
            .describe(session, DocumentId::A)
            .contains(&format!("Preview #{} @r2:", fresh.completion.ticket.serial))
    );
    assert_eq!(documents.draft(session).unwrap(), draft);
    assert_eq!(documents.draft(b_session).unwrap(), b_draft);

    assert_eq!(command(&mut primary, &mut app, &mut tree, components::CANCEL.request(session.serial())), ActionOutcome::Handled);
    assert_eq!(documents.draft(session).unwrap().text, published.text.as_ref());
    assert_eq!(documents.draft(session).unwrap().base_revision, published.revision);
    assert!(tree.resolve_widget(&label).is_ok(), "Cancel never remounts the published field");
    old_preview.finish();
    old_job.finish();
    fresh.finish();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    context(&mut primary, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(primary.runtime.ledger.borrow().outstanding(), 0);
    assert!(primary.runtime.leases.borrow().is_empty());
    assert_eq!(primary.runtime.ledger.borrow().remembered(), 3);
    assert!(tree.resolve_widget(&b_root).is_ok());
    assert_eq!(documents.draft(b_session).unwrap(), b_draft);
    drop(route);
    transport::tests::stop(Rc::try_unwrap(primary.runtime.transport.borrow_mut().take().unwrap()).ok().unwrap());
}

#[test]
fn shared_windows_keep_distinct_forms_conflicts_and_global_component_slots() {
    let (mut primary, mut secondary, mut app, mut tree) = paired();
    assert!(Rc::ptr_eq(&primary.runtime, &secondary.runtime));
    assert_ne!(primary.mounted.as_ref().unwrap().root, secondary.mounted.as_ref().unwrap().root);
    let (p, p_input, p_key) = match &primary.members[0].member {
        Member::Editor(editor) => (editor.session(), editor.input(), editor.draft_key()),
        _ => unreachable!(),
    };
    let (s, s_input, s_key) = match &secondary.members[0].member {
        Member::Editor(editor) => (editor.session(), editor.input(), editor.draft_key()),
        _ => unreachable!(),
    };
    assert_ne!(p, s);
    assert_ne!(p_key, s_key);
    assert_ne!(primary.members[0].member.root(), secondary.members[0].member.root());
    p_input.emit("primary independent draft".into());
    s_input.emit("secondary independent draft".into());
    context(&mut secondary, &mut app, &mut tree, |screen, cx| screen.drain_values(cx));
    assert_eq!(command(&mut primary, &mut app, &mut tree, components::APPLY.request(p.serial())), ActionOutcome::Handled);
    secondary.update(&mut tree);
    assert_eq!(secondary.runtime.documents.draft(s).unwrap().text, "secondary independent draft");
    assert_eq!(secondary.runtime.documents.draft(s).unwrap().base_revision, 1);
    assert_eq!(secondary.runtime.documents.snapshot(DocumentId::A).revision, 2);
    assert!(matches!(command(&mut secondary, &mut app, &mut tree, components::APPLY.request(s.serial())), ActionOutcome::Rejected(_)));
    assert_eq!(command(&mut secondary, &mut app, &mut tree, components::CANCEL.request(s.serial())), ActionOutcome::Handled);
    assert_eq!(secondary.runtime.documents.draft(s).unwrap().text, "primary independent draft");
    p_input.emit("primary unsaved neighbor".into());
    command(&mut primary, &mut app, &mut tree, ADD_B.request(()));
    command(&mut secondary, &mut app, &mut tree, ADD_SUMMARY.request(()));
    assert_eq!(primary.runtime.documents.registrations(), 7);
    assert_eq!(primary.members.iter().map(|slot| slot.index).collect::<Vec<_>>(), vec![0, 1, 2, 3]);
    assert_eq!(secondary.members.iter().map(|slot| slot.index).collect::<Vec<_>>(), vec![4, 5, 6]);
    assert!(matches!(command(&mut secondary, &mut app, &mut tree, ADD_A.request(())), ActionOutcome::Rejected(_)));
    let retired = secondary.members[0].member.session();
    command(&mut secondary, &mut app, &mut tree, components::RETARGET.request(retired.serial()));
    assert_eq!(primary.runtime.documents.draft(p).unwrap().text, "primary unsaved neighbor");
    assert_eq!(primary.runtime.documents.registrations(), 7);
    clean(&mut tree);
    primary.update(&mut tree);
    secondary.update(&mut tree);
    clean(&mut tree);
    primary.update(&mut tree);
    secondary.update(&mut tree);
    assert!(tree.iter_nodes().all(|(_, node)| !node.dirty_layout && !node.dirty_paint));
    assert!(primary.runtime.documents.draft_count() <= 14);
}

#[test]
fn secondary_e1_retirement_failed_e2_and_fresh_e3_preserve_peer_and_shared_document_job() {
    let (mut primary, mut secondary, mut app, mut tree) = paired();
    let (wake, notified) = mpsc::channel();
    *primary.runtime.transport.borrow_mut() = Some(Rc::new(Transport::prepare(move || wake.send(()).is_ok()).unwrap()));
    let route = primary.runtime.route().unwrap();
    let primary_root = primary.members[0].member.root().clone();
    let primary_session = primary.members[0].member.session();
    if let Member::Editor(editor) = &primary.members[0].member {
        editor.input().emit("edited established primary neighbor".into());
    }
    let (old, input, key, old_editor) = match &secondary.members[0].member {
        Member::Editor(editor) => (editor.session(), editor.input(), editor.draft_key(), editor.root().clone()),
        _ => unreachable!(),
    };
    command(&mut secondary, &mut app, &mut tree, components::PREVIEW.request(old.serial()));
    command(&mut secondary, &mut app, &mut tree, components::ANALYZE.request(DocumentId::A as u64));
    let own_preview = primary.members[0].member.session();
    command(&mut primary, &mut app, &mut tree, components::PREVIEW.request(own_preview.serial()));
    let old_preview = transport::tests::take(&route);
    let document = transport::tests::take(&route);
    let peer_preview = transport::tests::take(&route);
    assert_eq!(primary.runtime.ledger.borrow().outstanding(), 3);
    assert_eq!(primary.runtime.leases.borrow().len(), 3);
    input.emit("secondary durable unsaved E1".into());
    let screen_root = secondary.mounted.as_ref().unwrap().root.clone();
    let parent = tree.parent(tree.resolve_widget(&screen_root).unwrap()).unwrap();
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    {
        let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
        assert!(cx.tree.is_none());
        secondary.on_leave(&mut cx);
    }
    assert_eq!(primary.runtime.documents.registrations(), 3);
    assert!(!primary.runtime.documents.current(old));
    assert!(primary.runtime.documents.current(primary_session));
    assert!(primary.runtime.ledger.borrow().should_cancel(old_preview.completion.ticket));
    assert!(!primary.runtime.ledger.borrow().should_cancel(peer_preview.completion.ticket));
    assert!(!primary.runtime.ledger.borrow().should_cancel(document.completion.ticket));
    assert!(!route.closed());
    let node = tree.resolve_widget(&screen_root).unwrap();
    tree.remove_node(node);
    drop(secondary);
    assert!(!route.closed(), "one Screen cannot destroy its peer's transport");
    assert_eq!(tree.resolve_widget(&old_editor), Err(WidgetAccessError::RetiredMount));

    let residents = tree.iter_nodes().count();
    let registrations = primary.runtime.documents.registrations();
    let failure = DocumentEditor::mount(&mut tree, parent, &UnavailableDocuments, key, DocumentId::B);
    assert!(matches!(failure, Err(components::OpenError::Service(_))));
    assert_eq!(tree.iter_nodes().count(), residents, "failed candidate's installed children are removed");
    assert_eq!(primary.runtime.documents.registrations(), registrations);
    assert!(tree.resolve_widget(&primary_root).is_ok());
    assert_eq!(primary.runtime.documents.draft(primary_session).unwrap().text, "edited established primary neighbor");

    let mut fresh = CompositionScreen::with_runtime(Rc::clone(&primary.runtime), Role::Secondary);
    fresh.mount(&mut ScreenFrameContext {
        app:         &mut app,
        tree:        &mut tree,
        parent_node: parent,
    });
    let (current, new_input) = match &fresh.members[0].member {
        Member::Editor(editor) => {
            assert_eq!(editor.draft_key(), key);
            assert_ne!(editor.root(), &old_editor);
            (editor.session(), editor.input())
        }
        _ => unreachable!(),
    };
    assert_ne!(current, old);
    assert_eq!(fresh.runtime.documents.draft(current).unwrap().text, "secondary durable unsaved E1");
    assert!(fresh.runtime.ledger.borrow().describe(current, DocumentId::A).contains("Preview none"));
    assert_eq!(fresh.evaluate_action(&components::APPLY.request(old.serial()), None), ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime));
    input.emit("obsolete predecessor writer".into());
    context(&mut fresh, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(fresh.runtime.documents.draft(current).unwrap().text, "secondary durable unsaved E1");
    old_preview.publish();
    document.publish();
    peer_preview.publish();
    primary.settle_transport();
    fresh.update(&mut tree);
    assert_eq!(primary.runtime.ledger.borrow().outstanding(), 0);
    assert_eq!(primary.runtime.leases.borrow().len(), 3, "real receipts cannot precede terminal retirement");
    assert_eq!(primary.runtime.ledger.borrow().jobs[0], Some(document.completion));
    assert!(primary.runtime.ledger.borrow().describe(own_preview, DocumentId::A).contains("Preview #"));
    assert!(fresh.runtime.ledger.borrow().describe(current, DocumentId::A).contains("Preview none"));
    assert!(fresh.runtime.ledger.borrow().describe(current, DocumentId::A).contains("Document job #"));
    assert_eq!(fresh.members[0].member.revision(), Some(fresh.runtime.documents.snapshot(DocumentId::A).revision));
    new_input.emit("fresh writer belongs only to E3".into());
    context(&mut fresh, &mut app, &mut tree, |screen, cx| screen.drain_values(cx));
    assert_eq!(fresh.runtime.documents.draft(current).unwrap().text, "fresh writer belongs only to E3");
    assert_eq!(primary.runtime.documents.draft(primary_session).unwrap().text, "edited established primary neighbor");
    assert_eq!(primary.runtime.ledger.borrow_mut().admit(document.completion, &primary.runtime.documents), Admission::Duplicate);
    old_preview.finish();
    document.finish();
    peer_preview.finish();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    primary.settle_transport();
    assert!(primary.runtime.leases.borrow().is_empty());
    assert_eq!(primary.runtime.ledger.borrow().remembered(), 3);
    assert_eq!(route.thread_count(), 2);
    assert_eq!(primary.runtime.documents.registrations(), 5);
    drop(fresh);
    assert!(!route.closed());
    drop(route);
    transport::tests::stop(Rc::try_unwrap(primary.runtime.transport.borrow_mut().take().unwrap()).ok().unwrap());
}

#[test]
fn window_request_refusal_is_not_attachment_and_receipt_policy_allows_only_fresh_terminal_reopen() {
    use halcyon::core::app::{WindowViewFailure, WindowViewFailureKind};
    let (_, mut screen) = window_application();
    assert_eq!(screen.role, Role::Primary);
    let app_runtime = Rc::clone(&screen.runtime);
    let mut app = AppContext::new(Theme::light());
    let mut tree = WidgetTree::new();
    tree.create_root(Box::new(Flex::column()), None, 0);
    assert_eq!(Rc::strong_count(&app_runtime), 2);
    let outcome = command(&mut screen, &mut app, &mut tree, OPEN_WINDOW.request(()));
    assert!(matches!(outcome, ActionOutcome::Rejected(_)));
    assert!(screen.notice.contains("UnsupportedRuntime"));
    assert!(screen.secondary.is_none());
    assert_eq!(Rc::strong_count(&app_runtime), 2, "immediate refusal releases the returned exact Screen");
    assert_eq!(app_runtime.documents.registrations(), 0);
    assert!(CompositionScreen::can_open(None));
    for status in [WindowViewStatus::Queued, WindowViewStatus::Mounted, WindowViewStatus::Closing { failure: None }] {
        assert!(!CompositionScreen::can_open(Some(&status)));
    }
    for status in [
        WindowViewStatus::Closed,
        WindowViewStatus::Failed(WindowViewFailure {
            kind:    WindowViewFailureKind::ParentRetired,
            message: "retired origin".into(),
        }),
    ] {
        assert!(CompositionScreen::can_open(Some(&status)));
    }
    assert!(matches!(screen.evaluate_action(&CLOSE_WINDOW.request(()), None),
        ActionClaim::Present { facts, .. } if facts.availability != ActionAvailability::Enabled));
}

#[test]
fn lifecycle_app_root_cover_return_retires_views_and_keeps_document_transport() {
    use halcyon::core::app::AppRoot;
    for shared in [false, true] {
        let screen = if shared {
            CompositionScreen::with_runtime(Rc::new(Runtime::new()), Role::Primary)
        } else {
            CompositionScreen::new()
        };
        let documents = screen.runtime.documents.clone();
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
        *screen.runtime.transport.borrow_mut() = Some(Rc::new(Transport::prepare(move || wake.send(()).is_ok()).unwrap()));
        let work = screen.runtime.ledger.borrow_mut().job(documents.snapshot(DocumentId::A)).unwrap();
        assert!(screen.runtime.launch(work).is_none());
        let held = transport::tests::take(screen.runtime.route().as_deref().unwrap());
        let closed = transport::tests::closed_probe(screen.runtime.route().as_deref().unwrap());
        screen.runtime.route().as_deref().unwrap().start();
        let mut tree = WidgetTree::new();
        let parent = tree.create_root(Box::new(Flex::column()), None, 0);
        let mut root = AppRoot::new(AppContext::new(Theme::light()), parent);
        let screen_runtime = Rc::clone(&screen.runtime);
        root.push_screen(Box::new(screen));
        root.rebuild_active_view(&mut tree);
        assert_eq!(documents.registrations(), 3);
        let initial = tree.widget_handle::<Flex>(tree.children(parent)[0]).unwrap();
        let residents = tree.iter_nodes().count();

        let cover = if shared {
            CompositionScreen::with_runtime(Rc::clone(&screen_runtime), Role::Secondary)
        } else {
            CompositionScreen::new()
        };
        let covered_documents = cover.runtime.documents.clone();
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
        drop(screen_runtime);
        root.clear_screens();
        assert_eq!(documents.registrations(), 0);
        assert!(closed(), "destruction closes the actual document transport");
        let restored = documents.open(DraftKey::new(0).unwrap(), DocumentId::A).unwrap();
        assert_eq!(restored.draft.text, "retained root draft");
        documents.retire(restored.id);
    }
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
    *screen.runtime.transport.borrow_mut() = Some(Rc::new(Transport::prepare(move || wake.send(()).is_ok()).unwrap()));
    command(&mut screen, &mut app, &mut tree, components::PREVIEW.request(old.serial()));
    command(&mut screen, &mut app, &mut tree, components::ANALYZE.request(DocumentId::A as u64));
    let preview = transport::tests::take(screen.runtime.route().as_deref().unwrap());
    let document = transport::tests::take(screen.runtime.route().as_deref().unwrap());
    let document_completion = document.completion;
    screen.runtime.route().as_deref().unwrap().start();
    assert_eq!(screen.runtime.route().as_deref().unwrap().thread_count(), 2);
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
    assert_eq!(screen.runtime.documents.registrations(), 0);
    assert!(screen.pending.is_empty());
    assert!(screen.mounted.is_none());
    assert!(old_sessions.iter().all(|session| !screen.runtime.documents.current(*session)));
    assert!(screen.runtime.ledger.borrow().describe(old, DocumentId::A).contains("Preview retired"));
    assert_eq!(screen.runtime.ledger.borrow().outstanding(), 2);
    assert_eq!(screen.runtime.leases.borrow().len(), 2);
    assert!(!screen.runtime.route().as_deref().unwrap().closed());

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
    assert_eq!(screen.runtime.documents.registrations(), 4);
    let fresh = screen
        .members
        .iter()
        .find_map(|slot| match &slot.member {
            Member::Editor(editor) if editor.draft_key() == key => Some(editor.session()),
            _ => None,
        })
        .unwrap();
    assert!(!old_sessions.contains(&fresh));
    assert_eq!(screen.runtime.documents.draft(fresh).unwrap().text, "emitted immediately before leave");
    assert!(old_roots.iter().all(|root| tree.resolve_widget(root) == Err(WidgetAccessError::RetiredMount)));
    input.emit("late retired form".into());
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(screen.runtime.documents.draft(fresh).unwrap().text, "emitted immediately before leave");
    preview.publish();
    document.publish();
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(screen.runtime.ledger.borrow().outstanding(), 0);
    assert_eq!(screen.runtime.leases.borrow().len(), 2);
    assert_eq!(screen.runtime.ledger.borrow().jobs[0], Some(document_completion));
    assert!(screen.runtime.ledger.borrow().describe(fresh, DocumentId::A).contains("Preview none"));
    assert_eq!(screen.runtime.ledger.borrow_mut().admit(document_completion, &screen.runtime.documents), Admission::Duplicate);
    assert_eq!(screen.runtime.ledger.borrow_mut().admit(preview.completion, &screen.runtime.documents), Admission::Duplicate);
    preview.finish();
    document.finish();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert!(screen.runtime.leases.borrow().is_empty());
    assert_eq!(screen.runtime.ledger.borrow().remembered(), 2);
    assert!(
        screen
            .members
            .iter()
            .all(|slot| slot.member.revision() == Some(screen.runtime.documents.snapshot(slot.member.document()).revision))
    );
    clean(&mut tree);
    screen.update(&mut tree);
    assert!(tree.iter_nodes().all(|(_, n)| !n.dirty_layout && !n.dirty_paint));
    let closed = transport::tests::closed_probe(screen.runtime.route().as_deref().unwrap());
    let handles = {
        let mut route = screen.runtime.transport.borrow_mut();
        transport::tests::take_join_handles(Rc::get_mut(route.as_mut().unwrap()).unwrap())
    };
    assert_eq!(handles.len(), 2);
    let documents = screen.runtime.documents.clone();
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
        let registrations = screen.runtime.documents.registrations();
        let mut wrong = WidgetTree::new();
        wrong.create_root(Box::new(Flex::column()), None, 0);
        let error = context(&mut screen, &mut app, &mut wrong, |screen, cx| screen.remove(cx, session))
            .err()
            .expect("wrong tree must refuse");
        assert_eq!(error, WidgetAccessError::WrongTree.to_string());
        assert_eq!(screen.members.len(), 3);
        assert_eq!(screen.runtime.documents.registrations(), registrations);
        assert!(screen.runtime.documents.current(session));
        assert_eq!(tree.iter_nodes().count(), count);
        assert!(tree.resolve_widget(&root).is_ok());
        context(&mut screen, &mut app, &mut tree, |screen, cx| screen.remove(cx, session)).unwrap();
        assert!(!screen.runtime.documents.current(session));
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
        assert_eq!(screen.runtime.documents.registrations(), 2);
        assert!(!screen.runtime.documents.current(session));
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
    assert_eq!(screen.runtime.documents.registrations(), VIEW_LIMIT);
    let roots: Vec<_> = screen.members.iter().map(|slot| slot.member.root().clone()).collect();
    let root = screen.mounted.as_ref().unwrap().root.clone();
    let first = screen.members[0].member.session();
    if let Member::Editor(editor) = &screen.members[0].member {
        editor.input().emit("one accepted committed revision".into());
    }
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.drain_values(cx));
    screen.runtime.documents.apply(first).unwrap();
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
    assert_eq!(screen.runtime.documents.snapshot(DocumentId::A).revision, 2);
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
    *screen.runtime.transport.borrow_mut() = Some(Rc::new(Transport::prepare(move || wake.send(()).is_ok()).unwrap()));
    let view = screen.members[0].member.session();
    let mut held = Vec::new();
    for _ in 0..model::REQUEST_LIMIT {
        assert_eq!(command(&mut screen, &mut app, &mut tree, components::PREVIEW.request(view.serial())), ActionOutcome::Handled);
        held.push(transport::tests::take(screen.runtime.route().as_deref().unwrap()));
    }
    assert_eq!(screen.runtime.leases.borrow().len(), 8);
    for item in &held {
        item.publish();
    }
    screen.settle_transport();
    assert_eq!(screen.runtime.ledger.borrow().outstanding(), 4);
    screen.settle_transport();
    assert_eq!(screen.runtime.ledger.borrow().outstanding(), 0);
    assert_eq!(screen.runtime.leases.borrow().len(), 8);
    assert_eq!(screen.capacity(), Err(Refusal::Busy));
    assert!(matches!(command(&mut screen, &mut app, &mut tree, components::PREVIEW.request(view.serial())), ActionOutcome::Rejected(_)));
    for item in held {
        item.finish();
    }
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    screen.settle_transport();
    assert_eq!(screen.runtime.leases.borrow().len(), 4);
    screen.settle_transport();
    assert!(screen.runtime.leases.borrow().is_empty());
    assert_eq!(screen.runtime.ledger.borrow().remembered(), 8);
    assert_eq!(screen.capacity(), Ok(()));
    transport::tests::stop(Rc::try_unwrap(screen.runtime.transport.borrow_mut().take().unwrap()).ok().unwrap());
}

#[test]
fn retarget_refusal_keeps_the_live_editor() {
    let (mut screen, mut app, mut tree) = mounted();
    let (wake, notified) = mpsc::channel();
    *screen.runtime.transport.borrow_mut() = Some(Rc::new(Transport::prepare(move || wake.send(()).is_ok()).unwrap()));
    let documents = screen.runtime.documents.clone();
    let (session, key, root, input) = match &screen.members[0].member {
        Member::Editor(editor) => (editor.session(), editor.draft_key(), editor.root().clone(), editor.input()),
        _ => unreachable!(),
    };
    let peer = screen.members[1].member.root().clone();
    let peer_session = screen.members[1].member.session();
    let reservation = documents.open(key, DocumentId::B).unwrap();
    documents
        .accept(components::DraftOutput {
            session: reservation.id,
            document: DocumentId::B,
            key,
            text: "independent reserved B draft".into(),
        })
        .unwrap();
    let reserved_draft = documents.draft(reservation.id).unwrap();
    let snapshot = documents.snapshot(DocumentId::A);
    input.emit("A draft before Preview".into());
    assert_eq!(command(&mut screen, &mut app, &mut tree, components::PREVIEW.request(session.serial())), ActionOutcome::Handled);
    let preview = transport::tests::take(screen.runtime.route().as_deref().unwrap());
    assert_eq!(preview.completion.ticket.owner, Owner::Preview(session));
    let pending = screen.runtime.ledger.borrow().describe(session, DocumentId::A);
    let residents: Vec<_> = tree.iter_nodes().map(|(node, value)| (node, value.widget().id())).collect();
    let registrations = documents.registrations();
    let drafts = documents.draft_count();
    let node = tree.resolve_widget(&root).unwrap();
    let peer_node = tree.resolve_widget(&peer).unwrap();
    let text_slot = tree.children(node)[1];
    let field = tree.widget_handle::<halcyon::prelude::TextField>(tree.children(text_slot)[0]).unwrap();
    let field_node = tree.resolve_widget(&field).unwrap();
    let selection = screen.runtime.selection(screen.role);
    let retired = screen.retired;
    tree.drain_pending_removals();
    input.emit("A draft retained after refused retarget λ".into());

    assert_eq!(command(&mut screen, &mut app, &mut tree, components::RETARGET.request(session.serial())), ActionOutcome::Handled);
    assert_eq!(tree.resolve_widget(&root), Ok(node), "Retarget refusal must keep the original A mount");
    assert!(documents.current(session));
    assert_eq!(screen.member(session.serial()).unwrap().document(), DocumentId::A);
    assert_eq!(documents.draft(session).unwrap().text, "A draft retained after refused retarget λ");
    assert_eq!(documents.snapshot(DocumentId::A), snapshot);
    assert!(documents.current(reservation.id));
    assert_eq!(documents.draft(reservation.id).unwrap(), reserved_draft);
    assert_eq!(documents.registrations(), registrations);
    assert_eq!(documents.draft_count(), drafts);
    assert_eq!(tree.resolve_widget(&peer), Ok(peer_node));
    assert!(documents.current(peer_session));
    assert_eq!(tree.iter_nodes().map(|(node, value)| (node, value.widget().id())).collect::<Vec<_>>(), residents);
    assert_eq!(screen.notice, "Construction refused: Service(Capacity)");
    let removed = tree.drain_pending_removals();
    assert_eq!(removed.len(), 2, "the real candidate editor and Summary were installed and cleaned");
    assert_ne!(removed[0], removed[1]);
    let resident_ids: std::collections::HashSet<_> = residents.iter().map(|(node, _)| tree.widget_id_for_node(*node).unwrap()).collect();
    assert!(removed.iter().all(|id| !resident_ids.contains(id)));
    assert_eq!(tree.resolve_widget(&field), Ok(field_node));
    assert_eq!(tree.read_widget(&field, |field| field.text().to_owned()).unwrap(), "A draft retained after refused retarget λ");
    assert_eq!(screen.runtime.selection(screen.role), selection);
    assert_eq!(screen.retired, retired);
    assert_eq!(screen.runtime.ledger.borrow().describe(session, DocumentId::A), pending);
    assert!(screen.runtime.ledger.borrow().is_pending(preview.completion.ticket));
    assert!(!screen.runtime.ledger.borrow().should_cancel(preview.completion.ticket));
    preview.publish();
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert!(screen.notice.contains("Accepted"));
    assert!(screen.runtime.ledger.borrow().describe(session, DocumentId::A).contains("@r1"));
    input.emit("same surviving A input".into());
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(documents.draft(session).unwrap().text, "same surviving A input");
    assert_eq!(documents.draft(reservation.id).unwrap(), reserved_draft);
    preview.finish();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert!(screen.runtime.leases.borrow().is_empty());
    documents.retire(reservation.id);
    transport::tests::stop(Rc::try_unwrap(screen.runtime.transport.borrow_mut().take().unwrap()).ok().unwrap());
}

#[test]
fn retarget_at_seven_views_retires_only_the_predecessor_and_restores_both_drafts() {
    let (mut screen, mut app, mut tree) = mounted();
    let (wake, notified) = mpsc::channel();
    *screen.runtime.transport.borrow_mut() = Some(Rc::new(Transport::prepare(move || wake.send(()).is_ok()).unwrap()));
    let documents = screen.runtime.documents.clone();
    let (old, key, root, input) = match &screen.members[0].member {
        Member::Editor(editor) => (editor.session(), editor.draft_key(), editor.root().clone(), editor.input()),
        _ => unreachable!(),
    };
    let b = documents.open(key, DocumentId::B).unwrap();
    documents
        .accept(components::DraftOutput {
            session: b.id,
            document: DocumentId::B,
            key,
            text: "durable B draft λ".into(),
        })
        .unwrap();
    let b_draft = documents.draft(b.id).unwrap();
    documents.retire(b.id);
    while screen.members.len() < VIEW_LIMIT {
        assert_eq!(command(&mut screen, &mut app, &mut tree, ADD_A.request(())), ActionOutcome::Handled);
    }
    assert_eq!(documents.registrations(), VIEW_LIMIT);
    let mounted_root = screen.mounted.as_ref().unwrap().root.clone();
    let content = screen.mounted.as_ref().unwrap().content.clone();
    let content_node = tree.resolve_widget(&content).unwrap();
    let area_node = tree.parent(content_node).unwrap();
    let area = tree.widget_handle::<ScrollArea>(area_node).unwrap();
    let root_node = tree.resolve_widget(&root).unwrap();
    let text_slot = tree.children(root_node)[1];
    let field = tree.widget_handle::<halcyon::prelude::TextField>(tree.children(text_slot)[0]).unwrap();
    let mut previous_nodes = vec![root_node];
    let mut index = 0;
    while index < previous_nodes.len() {
        previous_nodes.extend(tree.children(previous_nodes[index]));
        index += 1;
    }
    let previous_ids: std::collections::HashSet<_> = previous_nodes.iter().map(|node| tree.widget_id_for_node(*node).unwrap()).collect();
    let peers: Vec<_> = screen
        .members
        .iter()
        .skip(1)
        .map(|slot| (slot.index, slot.member.session(), slot.member.root().clone()))
        .collect();
    let residents: Vec<_> = tree
        .iter_nodes()
        .filter(|(node, _)| !previous_nodes.contains(node))
        .map(|(node, value)| (node, value.widget().id()))
        .collect();
    let before_count = tree.iter_nodes().count();
    let expected_order: Vec<_> = tree.children(content_node).into_iter().filter(|node| *node != root_node).collect();
    if let Member::Editor(peer) = &screen.members[1].member {
        peer.input().emit("full-capacity peer draft".into());
    }
    input.emit("A draft before work".into());
    assert_eq!(command(&mut screen, &mut app, &mut tree, components::PREVIEW.request(old.serial())), ActionOutcome::Handled);
    assert_eq!(command(&mut screen, &mut app, &mut tree, components::ANALYZE.request(DocumentId::A as u64)), ActionOutcome::Handled);
    let preview = transport::tests::take(screen.runtime.route().as_deref().unwrap());
    let job = transport::tests::take(screen.runtime.route().as_deref().unwrap());
    assert_eq!(job.completion.ticket.owner, Owner::Document(DocumentId::A));
    let old_apply = components::APPLY.request(old.serial());
    let ActionClaim::Present { subject, .. } = screen.evaluate_action(&old_apply, None) else {
        unreachable!()
    };
    input.emit("latest A draft settled before retarget λ".into());
    tree.drain_pending_removals();

    assert_eq!(command(&mut screen, &mut app, &mut tree, components::RETARGET.request(old.serial())), ActionOutcome::Handled);
    let fresh = screen.members.last().unwrap();
    assert_eq!(fresh.index, key.slot());
    assert_eq!(fresh.member.document(), DocumentId::B);
    let fresh_session = fresh.member.session();
    let fresh_root = fresh.member.root().clone();
    let fresh_node = tree.resolve_widget(&fresh_root).unwrap();
    let fresh_slot = tree.children(fresh_node)[1];
    let fresh_field = tree.widget_handle::<halcyon::prelude::TextField>(tree.children(fresh_slot)[0]).unwrap();
    assert_ne!(fresh_session, old);
    assert_ne!(fresh_root, root);
    assert_ne!(fresh_field, field);
    assert_eq!(tree.resolve_widget(&root), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&field), Err(WidgetAccessError::RetiredMount));
    let removed = tree.drain_pending_removals();
    assert_eq!(removed.len(), previous_ids.len());
    assert_eq!(removed.into_iter().collect::<std::collections::HashSet<_>>(), previous_ids);
    assert!(!documents.current(old));
    assert!(documents.current(fresh_session));
    assert_eq!(documents.registrations(), VIEW_LIMIT);
    assert_eq!(screen.members.len(), VIEW_LIMIT);
    assert_eq!(tree.iter_nodes().count(), before_count);
    assert_eq!(documents.draft(fresh_session).unwrap(), b_draft);
    assert_eq!(tree.read_widget(&fresh_field, |field| field.text().to_owned()).unwrap(), b_draft.text);
    let mut order = expected_order;
    order.push(tree.resolve_widget(&fresh_root).unwrap());
    assert_eq!(tree.children(content_node), order);
    assert_eq!(screen.retired, Some((key.slot(), Kind::Editor(DocumentId::A))));
    for (node, id) in residents {
        assert_eq!(tree.node(node).unwrap().widget().id(), id);
    }
    for (index, session, root) in &peers {
        let peer = screen.members.iter().find(|slot| slot.index == *index).unwrap();
        assert_eq!(peer.member.session(), *session);
        assert_eq!(peer.member.root(), root);
        assert!(tree.resolve_widget(root).is_ok());
    }
    assert_eq!(documents.draft(peers[0].1).unwrap().text, "full-capacity peer draft");
    assert!(screen.runtime.ledger.borrow().should_cancel(preview.completion.ticket));
    assert!(!screen.runtime.ledger.borrow().should_cancel(job.completion.ticket));
    input.emit("late retired A writer".into());
    context(&mut screen, &mut app, &mut tree, |screen, cx| {
        assert_eq!(screen.execute_action(cx, &old_apply, &subject), ActionOutcome::Rejected(ActionRefusal::ObsoleteLifetime));
        screen.flush_pending_actions(cx);
    });
    assert_eq!(documents.draft(fresh_session).unwrap(), b_draft);
    assert_eq!(tree.read_widget(&fresh_field, |field| field.text().to_owned()).unwrap(), b_draft.text);
    preview.publish();
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert!(screen.notice.contains("Retired"));
    assert!(screen.runtime.ledger.borrow().describe(fresh_session, DocumentId::B).contains("Preview none"));
    job.publish();
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert_eq!(screen.runtime.ledger.borrow().jobs[0], Some(job.completion));
    assert!(screen.notice.contains("Accepted"));
    preview.finish();
    job.finish();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    context(&mut screen, &mut app, &mut tree, |screen, cx| screen.flush_pending_actions(cx));
    assert!(screen.runtime.leases.borrow().is_empty());

    assert_eq!(command(&mut screen, &mut app, &mut tree, components::RETARGET.request(fresh_session.serial())), ActionOutcome::Handled);
    let returned = screen.members.last().unwrap();
    assert_eq!(returned.index, key.slot());
    assert_eq!(returned.member.document(), DocumentId::A);
    assert_eq!(documents.draft(returned.member.session()).unwrap().text, "latest A draft settled before retarget λ");
    assert_eq!(documents.draft(returned.member.session()).unwrap().base_revision, 1);
    assert_eq!(tree.resolve_widget(&fresh_root), Err(WidgetAccessError::RetiredMount));
    assert_eq!(screen.retired, Some((key.slot(), Kind::Editor(DocumentId::B))));
    assert_eq!(documents.registrations(), VIEW_LIMIT);
    assert!(documents.draft_count() <= VIEW_LIMIT * 2);
    assert!(tree.resolve_widget(&mounted_root).is_ok());
    assert_eq!(tree.resolve_widget(&content), Ok(content_node));
    assert_eq!(tree.resolve_widget(&area), Ok(area_node));
    assert_eq!(tree.read_widget(&area, ScrollArea::content).unwrap(), content_node);
    for (index, session, root) in &peers {
        let peer = screen.members.iter().find(|slot| slot.index == *index).unwrap();
        assert_eq!(peer.member.session(), *session);
        assert_eq!(peer.member.root(), root);
        assert!(tree.resolve_widget(root).is_ok());
    }
    assert_eq!(documents.draft(peers[0].1).unwrap().text, "full-capacity peer draft");
    transport::tests::stop(Rc::try_unwrap(screen.runtime.transport.borrow_mut().take().unwrap()).ok().unwrap());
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
    assert_eq!(screen.runtime.documents.draft(peer).unwrap().text, "conflicting local A");
    command(&mut screen, &mut app, &mut tree, components::CANCEL.request(peer.serial()));
    assert_eq!(screen.runtime.documents.draft(peer).unwrap().text, "accepted A");
    let original = screen.members[0].member.root().clone();
    command(&mut screen, &mut app, &mut tree, components::RETARGET.request(first.serial()));
    assert_eq!(tree.resolve_widget(&original), Err(WidgetAccessError::RetiredMount));
    let retargeted = screen.members.iter().find(|slot| slot.index == 0).unwrap().member.session();
    assert_eq!(screen.runtime.documents.draft(retargeted).unwrap().text, screen.runtime.documents.snapshot(DocumentId::B).text.as_ref());
    let baseline = tree.iter_nodes().count();
    for _ in 0..24 {
        let view = screen.members.iter().find(|slot| slot.index == 0).unwrap().member.session();
        command(&mut screen, &mut app, &mut tree, components::REMOVE.request(view.serial()));
        command(&mut screen, &mut app, &mut tree, FAIL_OPEN.request(()));
        command(&mut screen, &mut app, &mut tree, REOPEN.request(()));
        assert_eq!(tree.iter_nodes().count(), baseline);
        assert_eq!(screen.runtime.documents.registrations(), 3);
        assert!(screen.runtime.leases.borrow().is_empty());
        assert_eq!(screen.runtime.ledger.borrow().outstanding(), 0);
        assert!(screen.runtime.documents.draft_count() <= 14);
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
    *screen.runtime.transport.borrow_mut() = Some(Rc::new(Transport::new(move || wake.send(()).is_ok()).unwrap()));
    let view = screen.members[0].member.session();
    for _ in 0..24 {
        assert_eq!(command(&mut screen, &mut app, &mut tree, components::PREVIEW.request(view.serial())), ActionOutcome::Handled);
        while screen.runtime.ledger.borrow().outstanding() > 0 || !screen.runtime.leases.borrow().is_empty() {
            notified.recv_timeout(Duration::from_secs(2)).unwrap();
            let before = screen.runtime.ledger.borrow().outstanding();
            screen.settle_transport();
            assert!(before - screen.runtime.ledger.borrow().outstanding() <= DRAIN_BUDGET);
        }
        assert_eq!(screen.runtime.route().as_deref().unwrap().thread_count(), 2);
        assert!(screen.runtime.ledger.borrow().remembered() <= model::HISTORY_LIMIT);
        assert_eq!(screen.runtime.documents.registrations(), 3);
    }
    transport::tests::stop(Rc::try_unwrap(screen.runtime.transport.borrow_mut().take().unwrap()).ok().unwrap());
}
