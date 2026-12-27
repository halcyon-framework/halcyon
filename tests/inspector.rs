#![cfg(feature = "inspector")]

use halcyon::{
    core::{
        inspector::{
            DisplayValue, InspectorEvent, InspectorInvalidation, InspectorObservation, InspectorProperty, PropertyOutcome, WATCH_CAPACITY, WATCH_LIMIT, Watch,
            WatchError, WatchReceiveError,
        },
        rect_authority::LayoutAuthorityGuard,
        widget_tree::{WidgetAccessError, WidgetTree},
    },
    widgets::{
        flex::Flex,
        image_view::ImageView,
        label::Label,
        progress_bar::ProgressBar,
        readout::{LabelValueReadout, StatusBadge},
        text_field::TextField,
    },
};
use std::{
    borrow::Cow,
    panic::{AssertUnwindSafe, catch_unwind},
};

fn property(watch: &Watch, property: InspectorProperty, outcome: PropertyOutcome) -> InspectorEvent {
    let record = watch.try_recv().unwrap();
    assert_eq!(record.observation, InspectorObservation::Property { property, outcome });
    record
}

fn effects(watch: &Watch, expected: InspectorInvalidation) {
    let record = watch.try_recv().unwrap();
    assert_eq!(record.observation, InspectorObservation::Invalidation(expected));
    assert_eq!(record.display, None);
}

const LAYOUT: InspectorInvalidation = InspectorInvalidation {
    paint:          false,
    layout:         true,
    paint_subtree:  false,
    layout_subtree: false,
};
const PAINT: InspectorInvalidation = InspectorInvalidation {
    paint:          true,
    layout:         false,
    paint_subtree:  false,
    layout_subtree: false,
};

#[test]
fn inspector_admits_exact_mounts_and_disconnects_while_paused() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let branch = tree.add_child(root, Box::new(Flex::column()), None, 0);
    let node = tree.add_child(branch, Box::new(Label::new("zero")), None, 0);
    let label = tree.widget_handle::<Label>(node).unwrap();
    let parent = tree.widget_handle::<Flex>(branch).unwrap();
    let mut other = WidgetTree::new();
    let foreign = other.create_root(Box::new(Label::new("zero")), None, 0);
    let foreign = other.widget_handle::<Label>(foreign).unwrap();
    let other_watch = other.inspector().watch(&foreign).unwrap();
    assert!(matches!(other.inspector().watch(&label), Err(WatchError::Access(WidgetAccessError::WrongTree))));

    let parent_watch = tree.inspector().watch(&parent).unwrap();
    let watch = tree.inspector().watch(&label.erase()).unwrap();
    assert!(!tree.inspector().is_enabled());
    assert_eq!(tree.set_label_text(&label, "paused"), Ok(true));
    assert_eq!(watch.try_recv(), Err(WatchReceiveError::Empty));
    tree.inspector().set_enabled(true);
    assert_eq!(tree.set_label_text(&label, "enabled"), Ok(true));
    effects(&watch, LAYOUT);
    let original = property(&watch, InspectorProperty::LabelText, PropertyOutcome::Changed);
    assert_eq!(parent_watch.try_recv(), Err(WatchReceiveError::Empty));
    assert_eq!(other.set_label_text(&foreign, "still inactive"), Ok(true));
    assert_eq!(other_watch.try_recv(), Err(WatchReceiveError::Empty));

    assert_eq!(tree.set_label_text(&label, "queued before pause"), Ok(true));
    tree.inspector().set_enabled(false);
    tree.replace_widget_only(node, Box::new(Label::new("successor")));
    effects(&watch, LAYOUT);
    let last = property(&watch, InspectorProperty::LabelText, PropertyOutcome::Changed);
    assert_eq!(last.target, original.target);
    assert!(last.sequence > original.sequence);
    assert_eq!(watch.try_recv(), Err(WatchReceiveError::Disconnected));
    assert!(matches!(tree.inspector().watch(&label), Err(WatchError::Access(WidgetAccessError::RetiredMount))));

    let successor = tree.widget_handle::<Label>(node).unwrap();
    let successor_watch = tree.inspector().watch(&successor).unwrap();
    tree.inspector().set_enabled(true);
    assert_eq!(tree.set_label_text(&successor, "separate"), Ok(true));
    effects(&successor_watch, LAYOUT);
    let next = property(&successor_watch, InspectorProperty::LabelText, PropertyOutcome::Changed);
    assert_eq!(next.target.widget_id, original.target.widget_id);
    assert_ne!(next.target.mount_generation, original.target.mount_generation);
    tree.remove_node(branch);
    assert_eq!(parent_watch.try_recv(), Err(WatchReceiveError::Disconnected));
    assert_eq!(successor_watch.try_recv(), Err(WatchReceiveError::Disconnected));
    let new_parent = tree.add_child(root, Box::new(Flex::column()), None, 0);
    let recycled = tree.add_child(new_parent, Box::new(Label::new("recycled")), None, 0);
    assert!([branch, node].contains(&recycled));
    let recycled = tree.widget_handle::<Label>(recycled).unwrap();
    let recycled_watch = tree.inspector().watch(&recycled).unwrap();
    assert_eq!(tree.set_label_text(&recycled, "first on recycled slot"), Ok(true));
    effects(&recycled_watch, LAYOUT);
    assert_ne!(property(&recycled_watch, InspectorProperty::LabelText, PropertyOutcome::Changed).target, next.target);
    drop(other);
    assert_eq!(other_watch.try_recv(), Err(WatchReceiveError::Disconnected));
    assert_eq!(watch.try_recv(), Err(WatchReceiveError::Disconnected));
}

#[test]
fn inspector_preserves_checked_results_effects_and_display_privacy() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let label = tree.add_child(root, Box::new(Label::new("initial")), None, 0);
    let badge = tree.add_child(root, Box::new(StatusBadge::new("Ready")), None, 0);
    let image = tree.add_child(root, Box::new(ImageView::new()), None, 0);
    let field = tree.add_child(root, Box::new(TextField::new().with_max_len(Some(3))), None, 0);
    let readout = tree.add_child(root, Box::new(LabelValueReadout::new("Total", "0")), None, 0);
    let progress = tree.add_child(root, Box::new(ProgressBar::new().with_value(0.5)), None, 0);
    let label = tree.widget_handle::<Label>(label).unwrap();
    let badge = tree.widget_handle::<StatusBadge>(badge).unwrap();
    let image = tree.widget_handle::<ImageView>(image).unwrap();
    let field = tree.widget_handle::<TextField>(field).unwrap();
    let readout = tree.widget_handle::<LabelValueReadout>(readout).unwrap();
    let progress = tree.widget_handle::<ProgressBar>(progress).unwrap();
    let mut inspector = tree.inspector();
    let metadata = inspector.watch(&label).unwrap();
    let values = inspector.watch_values(&label).unwrap();
    let badge_watch = inspector.watch_values(&badge).unwrap();
    let image_watch = inspector.watch_values(&image).unwrap();
    let field_watch = inspector.watch_values(&field).unwrap();
    let readout_watch = inspector.watch_values(&readout).unwrap();
    let progress_watch = inspector.watch_values(&progress).unwrap();
    inspector.set_enabled(true);

    let text = format!("{}💡end", "é".repeat(47));
    assert_eq!(tree.set_label_text(&label, text.as_str()), Ok(true));
    effects(&metadata, LAYOUT);
    effects(&values, LAYOUT);
    let metadata_record = property(&metadata, InspectorProperty::LabelText, PropertyOutcome::Changed);
    let values_record = property(&values, InspectorProperty::LabelText, PropertyOutcome::Changed);
    assert_eq!(metadata_record.sequence, values_record.sequence);
    assert_eq!(metadata_record.display, None);
    let Some(DisplayValue::Text(preview)) = values_record.display else {
        panic!("missing explicitly requested display text");
    };
    assert_eq!(preview.as_str(), "é".repeat(47));
    assert!(preview.is_truncated());
    assert_eq!(tree.set_label_text(&label, text.as_str()), Ok(false));
    assert_eq!(property(&metadata, InspectorProperty::LabelText, PropertyOutcome::Unchanged).display, None);
    assert_eq!(property(&values, InspectorProperty::LabelText, PropertyOutcome::Unchanged).display, values_record.display);

    struct MustNotConvert;
    impl From<MustNotConvert> for Cow<'static, str> {
        fn from(_: MustNotConvert) -> Self {
            panic!("refused input was converted");
        }
    }
    {
        let _authority = LayoutAuthorityGuard::enter();
        assert!(tree.set_label_text(&label, MustNotConvert).is_err());
    }
    assert_eq!(property(&metadata, InspectorProperty::LabelText, PropertyOutcome::Rejected).display, None);
    assert_eq!(property(&values, InspectorProperty::LabelText, PropertyOutcome::Rejected).display, None);
    assert_eq!(tree.set_image_view_content(&image, None), Ok(false));
    assert_eq!(property(&image_watch, InspectorProperty::ImageViewContent, PropertyOutcome::Unchanged).display, None);
    assert_eq!(tree.set_text_field_text(&field, "éλsecret"), Ok(true));
    effects(&field_watch, LAYOUT);
    assert_eq!(property(&field_watch, InspectorProperty::TextFieldText, PropertyOutcome::Changed).display, None);
    assert_eq!(tree.set_text_field_text(&field, "éΩdifferent"), Ok(false));
    assert_eq!(property(&field_watch, InspectorProperty::TextFieldText, PropertyOutcome::Unchanged).display, None);
    assert_eq!(tree.set_status_badge_text(&badge, "Complete"), Ok(true));
    effects(&badge_watch, LAYOUT);
    assert!(matches!(property(&badge_watch, InspectorProperty::StatusBadgeText, PropertyOutcome::Changed).display,
        Some(DisplayValue::Text(text)) if text.as_str() == "Complete"));
    assert_eq!(tree.set_readout_label(&readout, "Count"), Ok(true));
    effects(&readout_watch, LAYOUT);
    assert!(matches!(property(&readout_watch, InspectorProperty::ReadoutLabel, PropertyOutcome::Changed).display,
        Some(DisplayValue::Text(text)) if text.as_str() == "Count"));
    assert_eq!(tree.set_readout_value(&readout, "8"), Ok(true));
    effects(&readout_watch, LAYOUT);
    assert!(matches!(property(&readout_watch, InspectorProperty::ReadoutValue, PropertyOutcome::Changed).display,
        Some(DisplayValue::Text(text)) if text.as_str() == "8"));
    assert_eq!(tree.set_progress_value(&progress, 2.0), Ok(true));
    effects(&progress_watch, PAINT);
    assert_eq!(property(&progress_watch, InspectorProperty::ProgressValue, PropertyOutcome::Changed).display, Some(DisplayValue::Progress(1.0)));
    assert_eq!(tree.set_progress_value(&progress, f32::INFINITY), Ok(false));
    assert_eq!(property(&progress_watch, InspectorProperty::ProgressValue, PropertyOutcome::Unchanged).display, Some(DisplayValue::Progress(1.0)));

    tree.update_widget(&label, |_, _| {}).unwrap();
    assert_eq!(metadata.try_recv(), Err(WatchReceiveError::Empty));
    assert!(
        catch_unwind(AssertUnwindSafe(|| {
            let _ = tree.update_widget(&label, |_, effects| {
                effects.invalidate_paint();
                effects.invalidate_layout_subtree();
                panic!("ordinary update unwind");
            });
        }))
        .is_err()
    );
    let subtree_layout = InspectorInvalidation {
        layout_subtree: true,
        ..InspectorInvalidation {
            paint:          false,
            layout:         false,
            paint_subtree:  false,
            layout_subtree: false,
        }
    };
    effects(&metadata, subtree_layout);
    effects(&values, subtree_layout);
    assert_eq!(metadata.try_recv(), Err(WatchReceiveError::Empty));
}

#[test]
fn inspector_fifo_overflow_and_dropped_reader_reclamation_are_independent() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Label::new("untouched")), None, 0);
    let label = tree.widget_handle::<Label>(root).unwrap();
    let mut inspector = tree.inspector();
    let slow = inspector.watch(&label).unwrap();
    let fast = inspector.watch(&label).unwrap();
    let mut others: Vec<_> = (2..WATCH_LIMIT).map(|_| inspector.watch(&label).unwrap()).collect();
    assert!(matches!(inspector.watch(&label), Err(WatchError::Capacity)));
    drop(others.pop());
    let idle_replacement = inspector.watch(&label).unwrap();
    drop(others);
    drop(idle_replacement);
    inspector.set_enabled(true);

    let mut expected = Vec::new();
    for _ in 0..WATCH_CAPACITY + 7 {
        assert_eq!(tree.set_label_text(&label, "untouched"), Ok(false));
        expected.push(property(&fast, InspectorProperty::LabelText, PropertyOutcome::Unchanged).sequence);
    }
    assert_eq!(fast.dropped(), 0);
    assert_eq!(slow.dropped(), 7);
    tree.inspector().set_enabled(false);
    tree.remove_node(root);
    let drained = std::thread::spawn(move || {
        let mut sequence = Vec::new();
        loop {
            match slow.try_recv() {
                Ok(record) => sequence.push(record.sequence),
                Err(WatchReceiveError::Disconnected) => return sequence,
                Err(WatchReceiveError::Empty) => panic!("a retired full stream remained connected"),
            }
        }
    })
    .join()
    .unwrap();
    assert_eq!(drained, expected[..WATCH_CAPACITY]);
    assert_eq!(fast.try_recv(), Err(WatchReceiveError::Disconnected));
}
