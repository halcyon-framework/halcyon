use super::*;
use crate::core::paint::Color;
use crate::engines::cell_source::Severity;

#[test]
fn listview_cold_resident_manifest_requests_ordinary_next_frame_then_quiesces() {
    let mut f = MountedList::with_columns_unsettled(ColumnScrollDomain::Scrollable, true);
    let mut frame = f.compose();
    assert!(
        f.cells().is_empty(),
        "construction stays in the existing next Phase 2"
    );
    assert!(frame.scene_built && frame.visual_changed && !frame.needs_next_frame);
    let body = f
        .tree
        .get_absolute_paint_rect(f.body)
        .expect("current body geometry");
    let row = RectF::new(body.x, body.y, body.width, ROW_HEIGHT);
    assert!(has_row_fill(
        &frame,
        row,
        Theme::light().colors.list.row_background
    ));
    assert!(f.tree.children(f.body).into_iter().any(|node| f
        .tree
        .node(node)
        .unwrap()
        .widget
        .as_any()
        .is::<Checkbox>()));
    assert!(
        f.tree.has_pending_composite_choice_work(),
        "the current manifest requests ordinary continuation without input"
    );

    for _ in 0..4 {
        let resident_pending = f.tree.has_pending_composite_choice_work();
        if !resident_pending && !frame.needs_next_frame {
            break;
        }
        if resident_pending {
            f.phase_two();
        }
        frame = f.compose();
    }
    assert!(!f.tree.has_pending_composite_choice_work());
    assert!(
        !frame.needs_next_frame,
        "layout settles within ordinary continuation"
    );
    let stable = f.cells();
    let first = stable[&f.rows[0].raw().to_string()];
    assert!(f.tree.composite_editor_id(first).is_ok());
    let editor = f.tree.find_by_id(first).expect("live Choice widget");
    let rect = f
        .tree
        .get_absolute_paint_rect(editor)
        .expect("ready Choice geometry");
    assert!(rect.width > 0.0 && rect.height > 0.0);
    let idle = f.compose();
    assert!(
        !idle.needs_next_frame && !f.tree.has_pending_composite_choice_work(),
        "stable residents request neither deferred layout nor a further Phase 2"
    );
    assert_eq!(f.cells(), stable);
}

fn has_row_fill(frame: &RetainedSceneTestFrame, row: RectF, color: Color) -> bool {
    scene_contains(&frame.scene_root, &|node| {
        matches!(node, SceneNode::Rect(rect)
        if rect.z_index == 0 && rect.rect.y == row.y && rect.rect.height == row.height && rect.color == color.into())
    })
}

#[test]
fn listview_row_presentation_is_prepared_bounded_and_paint_only() {
    let mut f = MountedList::with_columns(ColumnScrollDomain::Scrollable, true);
    let row = f.rows[0];
    let body = f.tree.get_absolute_paint_rect(f.body).unwrap();
    let row_rect = RectF::new(body.x, body.y, body.width, ROW_HEIGHT);
    let theme = Theme::light();
    let plain = f.frame();
    let editors: Vec<_> = f.tree.children(f.body).into_iter().filter(|node|
        f.tree.node(*node).unwrap().widget.as_any().is::<Checkbox>()).map(|node|
        (node, f.tree.node(node).unwrap().id, f.tree.get_absolute_paint_rect(node), f.tree.node(node).unwrap().layout_epoch)).collect();
    assert!(!editors.is_empty());
    let body_layout_epoch = f.tree.node(f.body).unwrap().layout_epoch;
    assert!(has_row_fill(
        &plain,
        row_rect,
        theme.colors.list.row_background
    ));
    let core = f.list().test_core_weak().upgrade().unwrap();
    core.borrow_mut()
        .adapter
        .source_mut()
        .row_presentations
        .insert(
            row,
            ListViewRowPresentation::Tint {
                severity: Severity::Error,
                strength: 0.05,
            },
        );
    core.borrow_mut()
        .adapter
        .source_mut()
        .events
        .push(DataInvalidationEvent::CellsInvalidated {
            rows: vec![row],
            columns: ColumnInvalidationScope::All,
        });
    f.tree
        .node_mut(f.root)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ListView<Provider>>()
        .unwrap()
        .refresh_visible_cells();
    f.tree.mark_paint_dirty(f.body);
    let tinted = f.frame();
    assert!(has_row_fill(
        &tinted,
        row_rect,
        theme
            .colors
            .list
            .row_background
            .lerp(theme.colors.semantic.error, 0.05)
    ));
    assert_eq!(f.tree.get_absolute_paint_rect(f.body), Some(body));
    assert_eq!(f.tree.node(f.body).unwrap().layout_epoch, body_layout_epoch);
    for (node, owner, rect, layout_epoch) in editors {
        assert_eq!(f.tree.node(node).unwrap().id, owner);
        assert_eq!(f.tree.get_absolute_paint_rect(node), rect);
        assert_eq!(f.tree.node(node).unwrap().layout_epoch, layout_epoch);
    }
    let reads = core.borrow().adapter.source().row_presentation_reads.get();
    f.compose();
    assert_eq!(
        core.borrow().adapter.source().row_presentation_reads.get(),
        reads,
        "clean Paint does not query provider"
    );
    for strength in [f32::NAN, f32::INFINITY, -0.01, 1.01] {
        core.borrow_mut()
            .adapter
            .source_mut()
            .row_presentations
            .insert(row, ListViewRowPresentation::Subdued { strength });
        f.tree
            .node_mut(f.root)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ListView<Provider>>()
            .unwrap()
            .refresh_visible_cells();
        assert_eq!(core.borrow().realized_row_presentation(row), None);
    }
    f.change_provider(|source| {
        source.rows.clear();
        source.extent = Extent::Exact(0);
        source.revision = OrderRevision(2);
        source.events.push(DataInvalidationEvent::BaseOrderReplaced);
    });
    f.settle();
    assert_eq!(
        core.borrow().realized_row_presentation(row),
        None,
        "retired identities leave no presentation snapshot"
    );
}
