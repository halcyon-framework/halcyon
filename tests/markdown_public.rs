//! Ordinary consumer API: no private renderer or test-harness imports.
use halcyon::{core::text_selection::TextSelectionPolicy, widgets::markdown::*};
use std::sync::Arc;

#[test]
fn markdown_public_document_view_and_explicit_copy_values() {
    let source: Arc<str> = "# Reader\n\n**native**\n\n```\ncode\tvalue\n```".into();
    let doc = MarkdownDocument::parse(source.clone(), MarkdownLimits::default()).unwrap();
    let style = MarkdownStyle::new("Arial", "Courier New")
        .unwrap()
        .with_size(18.0)
        .unwrap();
    let reader =
        MarkdownView::new(doc.clone(), style).with_selection_policy(TextSelectionPolicy::Enabled);
    assert!(Arc::ptr_eq(reader.document(), &doc));
    assert_eq!(reader.document().source(), source.as_ref());
    assert_eq!(doc.reading_text(), "Reader\n\nnative\n\ncode\tvalue\n");
    assert_eq!(doc.code_literal(0), Some("code\tvalue\n"));
    assert!(reader.layout_failure().is_none());
    let changed =
        MarkdownDocument::parse("new revision".into(), MarkdownLimits::default()).unwrap();
    assert!(!Arc::ptr_eq(&doc, &changed));
    assert!(matches!(
        MarkdownDocument::parse_with_cancel("x".into(), MarkdownLimits::default(), || true),
        Err(MarkdownPrepareError::Canceled)
    ));
}
