use super::*;
use halcyon::core::{
    app::{ModalStack, ScreenStack},
    theme::Theme,
};

fn drain(editor: &mut DocumentEditor) -> Option<DraftOutput> {
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    editor.drain(&ScreenContext::new(&mut app, &mut screens, &mut modals, None))
}

fn clean(tree: &mut WidgetTree) {
    let nodes: Vec<_> = tree.iter_nodes().map(|(id, _)| id).collect();
    for id in nodes {
        let node = tree.node_mut(id).unwrap();
        node.dirty_layout = false;
        node.dirty_paint = false;
        node.dirty_composition = false;
    }
}

#[test]
fn distinct_same_document_forms_keep_drafts_and_reject_a_retired_emission_port() {
    let documents = Documents::new();
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut a = DocumentEditor::mount(&mut tree, parent, &documents, DraftKey::new(0).unwrap(), DocumentId::A).unwrap();
    let mut b = DocumentEditor::mount(&mut tree, parent, &documents, DraftKey::new(1).unwrap(), DocumentId::A).unwrap();
    assert_ne!(a.session(), b.session());
    assert_ne!(a.root(), b.root());
    a.input().emit("first draft".into());
    b.input().emit("second draft".into());
    documents.accept(drain(&mut a).unwrap()).unwrap();
    documents.accept(drain(&mut b).unwrap()).unwrap();
    assert_eq!(documents.draft(a.session()).unwrap().text, "first draft");
    assert_eq!(documents.draft(b.session()).unwrap().text, "second draft");
    assert!(drain(&mut a).is_none());

    let old_port = a.input();
    let old_root = a.root().clone();
    let old_session = a.session();
    documents.retire(old_session);
    a.remove(&mut tree).unwrap();
    let mut fresh = DocumentEditor::mount(&mut tree, parent, &documents, DraftKey::new(0).unwrap(), DocumentId::A).unwrap();
    assert_ne!(fresh.session(), old_session);
    assert_eq!(documents.draft(fresh.session()).unwrap().text, "first draft");
    old_port.emit("late retired input".into());
    assert!(drain(&mut fresh).is_none());
    assert_eq!(tree.resolve_widget(&old_root), Err(WidgetAccessError::RetiredMount));
    assert_eq!(documents.draft(b.session()).unwrap().text, "second draft");
    assert!(tree.resolve_widget(b.root()).is_ok());
}

#[test]
fn actual_candidate_has_a_child_before_service_failure_and_cleans_only_itself() {
    let documents = Documents::new();
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    let neighbor = Summary::mount(&mut tree, parent, "Neighbor", "retained").unwrap();
    let baseline: Vec<_> = tree.iter_nodes().map(|(id, node)| (id, node.widget().id())).collect();

    tree.drain_pending_removals();
    let failed = DocumentEditor::mount(&mut tree, parent, &UnavailableDocuments, DraftKey::new(0).unwrap(), DocumentId::A);
    assert!(matches!(failed, Err(OpenError::Service(DocumentError::Unavailable))));
    let removed = tree.drain_pending_removals();
    assert_eq!(removed.len(), 2, "the actual editor and actual Summary roots");
    assert_ne!(removed[0], removed[1]);
    assert!(removed.iter().all(|id| tree.find_by_id(*id).is_none()));
    assert_eq!(tree.iter_nodes().map(|(id, node)| (id, node.widget().id())).collect::<Vec<_>>(), baseline);
    assert_eq!(documents.registrations(), 0);
    assert!(tree.resolve_widget(neighbor.root()).is_ok());
    assert!(matches!(
        DocumentEditor::mount(&mut tree, parent, &UnavailableDocuments, DraftKey::new(0).unwrap(), DocumentId::A),
        Err(OpenError::Service(DocumentError::Unavailable))
    ));
    assert_eq!(tree.iter_nodes().count(), baseline.len());
    let removed = tree.drain_pending_removals();
    assert_eq!(removed.len(), 2);
    assert_ne!(removed[0], removed[1]);
    assert!(removed.iter().all(|id| tree.find_by_id(*id).is_none()));
    assert_eq!(tree.iter_nodes().map(|(id, node)| (id, node.widget().id())).collect::<Vec<_>>(), baseline);
    assert_eq!(documents.registrations(), 0);
    assert!(tree.resolve_widget(neighbor.root()).is_ok());
}

#[test]
fn pending_session_retires_only_untransferred_admission() {
    let documents = Documents::new();
    let key = DraftKey::new(0).unwrap();
    let session = documents.open(key, DocumentId::A).unwrap();
    let retired = session.id;
    {
        let pending = PendingSession::new(&documents, session);
        assert_eq!(pending.session().id, retired);
        assert_eq!(documents.registrations(), 1);
    }
    assert_eq!(documents.registrations(), 0);
    assert_eq!(documents.draft(retired), Err(DocumentError::Retired));
    assert_eq!(documents.draft_count(), 1, "session retirement does not discard the owned draft");

    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut editor = DocumentEditor::mount(&mut tree, parent, &documents, key, DocumentId::A).unwrap();
    assert_ne!(editor.session(), retired);
    assert_eq!(documents.registrations(), 1, "the real constructor transferred its session");
    assert!(documents.draft(editor.session()).is_ok());
    assert!(tree.resolve_widget(editor.root()).is_ok());
    documents.retire(editor.session());
    editor.remove(&mut tree).unwrap();
    assert_eq!(documents.registrations(), 0);
    assert_eq!(tree.iter_nodes().count(), 1);
}

#[test]
fn partial_projection_does_not_repeat_successful_peers_or_advance_failed_revision() {
    let documents = Documents::new();
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut editor = DocumentEditor::mount(&mut tree, parent, &documents, DraftKey::new(0).unwrap(), DocumentId::A).unwrap();
    let make = |status| EditorProjection {
        snapshot: documents.snapshot(DocumentId::A),
        draft: documents.draft(editor.session()).unwrap(),
        input_error: None,
        status,
        validation: String::new(),
    };
    let initial = make("Initial".into());
    editor.project(&mut tree, &initial).unwrap();
    let revision = editor.last_applied_revision();
    let failed = tree.resolve_widget(&editor.status).unwrap();
    tree.remove_node(failed);
    let mut changed = initial.clone();
    changed.snapshot.revision += 1;
    changed.status = "Changed".into();
    assert_eq!(editor.project(&mut tree, &changed), Err(WidgetAccessError::RetiredMount));
    assert_eq!(editor.last_applied_revision(), revision);
    clean(&mut tree);
    assert_eq!(editor.project(&mut tree, &changed), Err(WidgetAccessError::RetiredMount));
    assert!(tree.iter_nodes().all(|(_, node)| !node.dirty_layout && !node.dirty_paint));
}

#[test]
fn repeated_mount_failure_and_removal_return_resident_and_registration_counts_to_baseline() {
    let documents = Documents::new();
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    for _ in 0..32 {
        assert!(DocumentEditor::mount(&mut tree, parent, &UnavailableDocuments, DraftKey::new(0).unwrap(), DocumentId::B).is_err());
        let mut editor = DocumentEditor::mount(&mut tree, parent, &documents, DraftKey::new(0).unwrap(), DocumentId::B).unwrap();
        let root = editor.root().clone();
        documents.retire(editor.session());
        editor.remove(&mut tree).unwrap();
        assert_eq!(tree.resolve_widget(&root), Err(WidgetAccessError::RetiredMount));
        assert_eq!(tree.iter_nodes().count(), 1);
        assert_eq!(documents.registrations(), 0);
        assert_eq!(documents.draft_count(), 1);
    }
}

#[test]
fn cancel_restores_actual_oversized_widget_input_without_truncating_the_refused_draft() {
    let documents = Documents::new();
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut editor = DocumentEditor::mount(&mut tree, parent, &documents, DraftKey::new(0).unwrap(), DocumentId::A).unwrap();
    let input = match &editor.input {
        TextPresentation::Editable(input) => input.clone(),
        TextPresentation::Published(_) => panic!("fresh document is editable"),
    };
    let original = documents.snapshot(DocumentId::A);
    let too_large = "x".repeat(TEXT_LIMIT + 1);
    tree.update_widget(&input, |input, effects| {
        input.set_text(&too_large);
        effects.invalidate_layout();
    })
    .unwrap();
    editor.input().emit(too_large.clone());
    assert_eq!(documents.accept(drain(&mut editor).unwrap()), Err(DocumentError::TooLarge));
    let mut value = EditorProjection {
        snapshot:    original.clone(),
        draft:       documents.draft(editor.session()).unwrap(),
        input_error: documents.input_error(editor.session()),
        status:      "Refused".into(),
        validation:  "Too large".into(),
    };
    editor.project(&mut tree, &value).unwrap();
    assert_eq!(tree.read_widget(&input, |input| input.text().to_owned()).unwrap(), too_large);
    assert_eq!(documents.snapshot(DocumentId::A), original);
    documents.cancel(editor.session()).unwrap();
    value.input_error = None;
    value.validation.clear();
    value.draft = documents.draft(editor.session()).unwrap();
    editor.project(&mut tree, &value).unwrap();
    assert_eq!(tree.read_widget(&input, |input| input.text().to_owned()).unwrap(), original.text.as_ref());
    clean(&mut tree);
    editor.project(&mut tree, &value).unwrap();
    assert!(tree.iter_nodes().all(|(_, node)| !node.dirty_layout && !node.dirty_paint));
}
