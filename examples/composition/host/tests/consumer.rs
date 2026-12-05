use halcyon::{
    core::{
        app::{AppContext, ModalStack, ScreenContext, ScreenStack},
        theme::Theme,
        widget_tree::{WidgetAccessError, WidgetTree},
    },
    prelude::Flex,
};
use halcyon_composition_components::{DocumentEditor, DocumentId, DocumentPort, Documents, DraftKey, EditorProjection, Summary, UnavailableDocuments};

#[test]
fn separate_consumer_operates_only_the_librarys_documented_public_boundary() {
    let documents = Documents::new();
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut editor = DocumentEditor::mount(&mut tree, parent, &documents, DraftKey::new(0).unwrap(), DocumentId::A).unwrap();
    let mut summary = Summary::mount(&mut tree, parent, "Independent two-widget component", "Ready").unwrap();
    let neighbor = summary.root().clone();
    let input = editor.input();
    input.emit("owned external text through the actual form port".into());
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    documents.accept(editor.drain(&cx).unwrap()).unwrap();
    let snapshot = documents.apply(editor.session()).unwrap();
    editor
        .project(
            &mut tree,
            &EditorProjection {
                snapshot:    snapshot.clone(),
                draft:       documents.draft(editor.session()).unwrap(),
                input_error: None,
                status:      "Applied".into(),
                validation:  String::new(),
            },
        )
        .unwrap();
    summary
        .project(&mut tree, "Separate consumer", &format!("Committed revision {}", snapshot.revision))
        .unwrap();
    let baseline = tree.iter_nodes().count();
    assert!(DocumentEditor::mount(&mut tree, parent, &UnavailableDocuments, DraftKey::new(1).unwrap(), DocumentId::B).is_err());
    assert_eq!(tree.iter_nodes().count(), baseline);
    let old = editor.root().clone();
    documents.retire(editor.session());
    editor.remove(&mut tree).unwrap();
    assert_eq!(tree.resolve_widget(&old), Err(WidgetAccessError::RetiredMount));
    assert!(tree.resolve_widget(&neighbor).is_ok());
    assert_eq!(documents.registrations(), 0);
    summary.remove(&mut tree).unwrap();
    assert_eq!(tree.iter_nodes().count(), 1);
}

#[test]
fn public_wrong_tree_refusals_preserve_each_component_for_correct_tree_retry() {
    let documents = Documents::new();
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut wrong = WidgetTree::new();
    wrong.create_root(Box::new(Flex::column()), None, 0);
    let mut summary = Summary::mount(&mut tree, parent, "Retained summary", "Ready").unwrap();
    let summary_root = summary.root().clone();
    let residents = tree.iter_nodes().count();
    assert_eq!(summary.remove(&mut wrong), Err(WidgetAccessError::WrongTree));
    assert_eq!(tree.iter_nodes().count(), residents);
    assert!(tree.resolve_widget(&summary_root).is_ok());
    summary.project(&mut tree, "Retained summary", "Retry remains usable").unwrap();
    summary.remove(&mut tree).unwrap();
    assert_eq!(tree.resolve_widget(&summary_root), Err(WidgetAccessError::RetiredMount));

    let mut editor = DocumentEditor::mount(&mut tree, parent, &documents, DraftKey::new(0).unwrap(), DocumentId::A).unwrap();
    let editor_root = editor.root().clone();
    let session = editor.session();
    let residents = tree.iter_nodes().count();
    assert_eq!(editor.remove(&mut wrong), Err(WidgetAccessError::WrongTree));
    assert_eq!(tree.iter_nodes().count(), residents);
    assert!(tree.resolve_widget(&editor_root).is_ok());
    assert!(documents.current(session));
    editor.input().emit("still owned after refusal".into());
    let mut app = AppContext::new(Theme::light());
    let mut screens = ScreenStack::new();
    let mut modals = ModalStack::new();
    let cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
    documents.accept(editor.drain(&cx).unwrap()).unwrap();
    assert_eq!(documents.draft(session).unwrap().text, "still owned after refusal");
    editor.remove(&mut tree).unwrap();
    documents.retire(session);
    assert_eq!(tree.resolve_widget(&editor_root), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.iter_nodes().count(), 1);
    assert_eq!(documents.registrations(), 0);
}
