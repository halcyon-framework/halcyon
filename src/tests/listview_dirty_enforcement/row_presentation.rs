use super::*;
use crate::core::paint::Color;
use crate::engines::cell_source::Severity;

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
