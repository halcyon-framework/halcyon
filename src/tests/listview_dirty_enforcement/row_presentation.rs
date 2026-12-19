use super::*;
use crate::{core::paint::Color, engines::cell_source::Severity};

#[test]
fn listview_choice_current_window_first_frames_and_workload() {
    let sequence = [0.0, 24.0, 96.0, 720.0, 1440.0, 360.0, 48.0, 1200.0, 240.0, 1536.0, 144.0, 0.0];
    let mut f = MountedList::with_columns(ColumnScrollDomain::Scrollable, false);
    let mut samples = Vec::new();
    let mut missing = 0;
    let mut peak = 0;
    let mut created = 0;
    let mut retired = 0;
    let mut previous = f.cells();
    let mut first_frames = Vec::new();
    let source_counts = |f: &MountedList| {
        let core = f.list().test_core_weak().upgrade().unwrap();
        let core = core.borrow();
        let source = core.adapter.source();
        (source.read_count.get(), source.window_count.get(), source.policy_count.get())
    };
    let counts_before = source_counts(&f);
    let execution_before = crate::widgets::list_view::ListViewBody::<Provider>::test_execution_counts();
    for pass in 0..24 {
        for &offset in &sequence {
            f.request_scroll(offset);
            let start = std::time::Instant::now();
            let frame = f.frame(); // one ordinary Phase 2 followed by the ordinary frame
            let cpu = start.elapsed().as_nanos();
            let current = f.cells();
            peak = peak.max(current.len());
            created += current.values().filter(|id| !previous.values().any(|old| old == *id)).count();
            retired += previous.values().filter(|id| !current.values().any(|next| next == *id)).count();
            for (key, &owner) in &current {
                if let Some(old) = previous.get(key) {
                    assert_eq!(*old, owner, "overlapping resident identity must survive scrolling");
                }
            }
            let viewport = f.tree.get_absolute_paint_rect(f.scroll).unwrap();
            let body = f.tree.get_absolute_paint_rect(f.body).unwrap();
            let scroll = f.tree.cumulative_scroll_offset(f.body);
            let rows = f
                .tree
                .node(f.body)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<crate::widgets::list_view::ListViewBody<Provider>>()
                .unwrap()
                .test_realized_row_projections();
            let mut absent = Vec::new();
            for row in rows {
                let top = body.y + row.y_offset - scroll.1;
                if top >= viewport.bottom() || top + row.height <= viewport.y {
                    continue;
                }
                let key = row.row_id.raw().to_string();
                let ready = current.get(&key).is_some_and(|&owner| {
                    let node = f.tree.find_by_id(owner).unwrap();
                    let rect = f.tree.get_rect(node).unwrap();
                    f.tree.composite_editor_id(owner).is_ok() && rect.width > 0.0 && rect.height > 0.0
                });
                if !ready {
                    absent.push(row.row_id.raw());
                }
            }
            missing += absent.len();
            if pass == 0 {
                first_frames.push((offset, absent, frame.scene_built, f.tree.has_pending_composite_choice_work()));
            }
            if pass >= 4 {
                samples.push(cpu);
            }
            previous = current;
        }
    }
    samples.sort_unstable();
    let counts_after = source_counts(&f);
    let execution_after = crate::widgets::list_view::ListViewBody::<Provider>::test_execution_counts();
    assert_eq!(execution_after.0 - execution_before.0, 288);
    assert_eq!(execution_after.1 - execution_before.1, 288);
    eprintln!("choice_current_executions phase2={} layout={}", execution_after.0 - execution_before.0, execution_after.1 - execution_before.1);
    eprintln!(
        "choice_current_workload frames={} warm_samples={} resident_peak={peak} created={created} retired={retired} reads={} window_fetches={} policies={} median_ns={} p95_ns={} missing_visible={missing} first_frames={first_frames:?}",
        24 * sequence.len(),
        samples.len(),
        counts_after.0 - counts_before.0,
        counts_after.1 - counts_before.1,
        counts_after.2 - counts_before.2,
        samples[samples.len() / 2],
        samples[samples.len() * 95 / 100]
    );
    assert_eq!(missing, 0, "every first scrolled publication needs actual current Ready Choice instances");
}

#[test]
fn listview_choice_current_window_workload_phase_attribution() {
    let sequence = [0.0, 24.0, 96.0, 720.0, 1440.0, 360.0, 48.0, 1200.0, 240.0, 1536.0, 144.0, 0.0];
    let mut f = MountedList::with_columns(ColumnScrollDomain::Scrollable, false);
    let mut samples = Vec::new();
    let mut phase_samples = Vec::new();
    let mut missing = 0;
    let mut peak = 0;
    let mut created = 0;
    let mut retired = 0;
    let mut previous = f.cells();
    let mut first_frames = Vec::new();
    let source_counts = |f: &MountedList| {
        let core = f.list().test_core_weak().upgrade().unwrap();
        let core = core.borrow();
        let source = core.adapter.source();
        (source.read_count.get(), source.window_count.get(), source.policy_count.get())
    };
    let counts_before = source_counts(&f);
    let execution_before = crate::widgets::list_view::ListViewBody::<Provider>::test_execution_counts();
    for pass in 0..24 {
        for &offset in &sequence {
            f.request_scroll(offset);
            let start = std::time::Instant::now();
            f.phase_two();
            let phase_ns = start.elapsed().as_nanos();
            let start = std::time::Instant::now();
            let frame = f.compose();
            let compose_ns = start.elapsed().as_nanos();
            let current = f.cells();
            peak = peak.max(current.len());
            assert!(current.len() <= 11, "same bounded current resident window");
            assert!(!f.tree.has_pending_composite_choice_work());
            created += current.values().filter(|id| !previous.values().any(|old| old == *id)).count();
            retired += previous.values().filter(|id| !current.values().any(|next| next == *id)).count();
            for (key, &owner) in &current {
                if let Some(old) = previous.get(key) {
                    assert_eq!(*old, owner, "overlapping resident identity must survive scrolling");
                }
            }
            let viewport = f.tree.get_absolute_paint_rect(f.scroll).unwrap();
            let body = f.tree.get_absolute_paint_rect(f.body).unwrap();
            let scroll = f.tree.cumulative_scroll_offset(f.body);
            let rows = f
                .tree
                .node(f.body)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<crate::widgets::list_view::ListViewBody<Provider>>()
                .unwrap()
                .test_realized_row_projections();
            let mut absent = Vec::new();
            for row in rows {
                let top = body.y + row.y_offset - scroll.1;
                if top >= viewport.bottom() || top + row.height <= viewport.y {
                    continue;
                }
                let key = row.row_id.raw().to_string();
                let ready = current.get(&key).is_some_and(|&owner| {
                    let node = f.tree.find_by_id(owner).unwrap();
                    let rect = f.tree.get_rect(node).unwrap();
                    assert_eq!(f.combo(owner).input_text(), key, "actual current resident value");
                    f.tree.composite_editor_id(owner).is_ok() && rect.width > 0.0 && rect.height > 0.0
                });
                if !ready {
                    absent.push(row.row_id.raw());
                }
            }
            missing += absent.len();
            if pass == 0 {
                first_frames.push((offset, absent, frame.scene_built, f.tree.has_pending_composite_choice_work()));
            }
            if pass >= 4 {
                phase_samples.push(phase_ns);
                samples.push(compose_ns);
            }
            previous = current;
        }
    }
    samples.sort_unstable();
    phase_samples.sort_unstable();
    let counts_after = source_counts(&f);
    let execution_after = crate::widgets::list_view::ListViewBody::<Provider>::test_execution_counts();
    assert_eq!(execution_after.0 - execution_before.0, 288);
    assert_eq!(execution_after.1 - execution_before.1, 288);
    eprintln!("choice_attribution_executions phase2={} layout={}", execution_after.0 - execution_before.0, execution_after.1 - execution_before.1);
    eprintln!(
        "choice_attribution_compose frames={} warm_samples={} resident_peak={peak} created={created} retired={retired} reads={} window_fetches={} policies={} median_ns={} p95_ns={} missing_visible={missing} first_frames={first_frames:?}",
        24 * sequence.len(),
        samples.len(),
        counts_after.0 - counts_before.0,
        counts_after.1 - counts_before.1,
        counts_after.2 - counts_before.2,
        samples[samples.len() / 2],
        samples[samples.len() * 95 / 100]
    );
    eprintln!(
        "choice_attribution_phase2 warm_samples={} median_ns={} p95_ns={}",
        phase_samples.len(),
        phase_samples[phase_samples.len() / 2],
        phase_samples[phase_samples.len() * 95 / 100]
    );
    assert_eq!((counts_after.0 - counts_before.0, counts_after.1 - counts_before.1, counts_after.2 - counts_before.2), (6096, 288, 6096));
    assert_eq!(peak, 11);
    assert_eq!(missing, 0, "every first scrolled publication needs actual current Ready Choice instances");
}

#[test]
fn listview_choice_current_window_domains_and_resize_fallback() {
    for domain in [ColumnScrollDomain::PinnedLeft, ColumnScrollDomain::Scrollable] {
        let mut f = MountedList::with_columns(domain, true);
        let assert_current = |f: &MountedList| {
            let core = f.list().test_core_weak().upgrade().unwrap();
            let targets = core.borrow().cms.mounted_composite_choice_targets();
            let origin = f.tree.get_absolute_paint_rect(f.body).unwrap();
            let viewport = f.tree.get_absolute_paint_rect(f.scroll).unwrap();
            let scroll = f.tree.cumulative_scroll_offset(f.body);
            let mut checked = 0;
            for row in f.list().test_realized_row_projections() {
                let y = origin.y + row.y_offset - scroll.1;
                if y >= viewport.bottom() || y + row.height <= viewport.y {
                    continue;
                }
                let (_, target) = targets
                    .iter()
                    .find(|(key, _)| key.row_id == row.row_id.raw() && key.column_id == f.choice_column)
                    .expect("first-frame current resident");
                assert!(target.valid(&f.tree));
                f.assert_editor_allocation(row.row_id, f.choice_column, target.owner());
                assert_eq!(f.combo(target.owner()).input_text(), row.row_id.raw().to_string());
                checked += 1;
            }
            assert!(checked > 3);
            assert!(!f.tree.has_pending_composite_choice_work());
        };
        for offset in [720.0, 1440.0, 48.0, 360.0, 0.0] {
            f.request_scroll(offset);
            f.frame();
            assert_current(&f);
        }
        let stable = f.cells();
        f.request_scroll(960.0);
        f.view_width += 40.0;
        f.tree
            .observe_geometry_allocation(f.root, Constraints::tight(Size::new(f.view_width, VIEW_HEIGHT)), 1.0);
        f.phase_two();
        assert_eq!(f.cells(), stable, "new allocation cannot prepare from the preceding viewport");
        f.compose();
        assert!(f.tree.has_pending_composite_choice_work(), "genuine resize retains Layout discovery");
        f.frame();
        assert_current(&f);
        let stable = f.cells();
        let row = f.rows[0];
        f.tree
            .node_mut(f.scroll)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .set_anchor_row(row.raw(), 10.0);
        f.phase_two();
        assert_eq!(f.cells(), stable, "an unresolved anchor must not predict another window");
    }
}

#[test]
fn listview_cold_resident_manifest_requests_ordinary_next_frame_then_quiesces() {
    let mut f = MountedList::with_columns_unsettled(ColumnScrollDomain::Scrollable, true);
    let mut frame = f.compose();
    assert!(f.cells().is_empty(), "construction stays in the existing next Phase 2");
    assert!(frame.scene_built && frame.visual_changed && !frame.needs_next_frame);
    let body = f.tree.get_absolute_paint_rect(f.body).expect("current body geometry");
    let row = RectF::new(body.x, body.y, body.width, ROW_HEIGHT);
    assert!(has_row_fill(&frame, row, Theme::light().colors.list.row_background));
    assert!(
        f.tree
            .children(f.body)
            .into_iter()
            .any(|node| f.tree.node(node).unwrap().widget.as_any().is::<Checkbox>())
    );
    assert!(f.tree.has_pending_composite_choice_work(), "the current manifest requests ordinary continuation without input");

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
    assert!(!frame.needs_next_frame, "layout settles within ordinary continuation");
    let stable = f.cells();
    let first = stable[&f.rows[0].raw().to_string()];
    assert!(f.tree.composite_editor_id(first).is_ok());
    let editor = f.tree.find_by_id(first).expect("live Choice widget");
    let rect = f.tree.get_absolute_paint_rect(editor).expect("ready Choice geometry");
    assert!(rect.width > 0.0 && rect.height > 0.0);
    let idle = f.compose();
    assert!(!idle.needs_next_frame && !f.tree.has_pending_composite_choice_work(), "stable residents request neither deferred layout nor a further Phase 2");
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
    let mut plain = f.frame();
    plain.scene_root = f.published_nodes(&plain);
    let editors: Vec<_> = f
        .tree
        .children(f.body)
        .into_iter()
        .filter(|node| f.tree.node(*node).unwrap().widget.as_any().is::<Checkbox>())
        .map(|node| (node, f.tree.node(node).unwrap().id, f.tree.get_absolute_paint_rect(node), f.tree.node(node).unwrap().layout_epoch))
        .collect();
    assert!(!editors.is_empty());
    let body_layout_epoch = f.tree.node(f.body).unwrap().layout_epoch;
    assert!(has_row_fill(&plain, row_rect, theme.colors.list.row_background));
    let core = f.list().test_core_weak().upgrade().unwrap();
    core.borrow_mut().adapter.source_mut().row_presentations.insert(
        row,
        ListViewRowPresentation::Tint {
            severity: Severity::Error,
            strength: 0.05,
        },
    );
    core.borrow_mut().adapter.source_mut().events.push(DataInvalidationEvent::CellsInvalidated {
        rows:    vec![row],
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
    assert!(has_row_fill(&tinted, row_rect, theme.colors.list.row_background.lerp(theme.colors.semantic.error, 0.05)));
    assert_eq!(f.tree.get_absolute_paint_rect(f.body), Some(body));
    assert_eq!(f.tree.node(f.body).unwrap().layout_epoch, body_layout_epoch);
    for (node, owner, rect, layout_epoch) in editors {
        assert_eq!(f.tree.node(node).unwrap().id, owner);
        assert_eq!(f.tree.get_absolute_paint_rect(node), rect);
        assert_eq!(f.tree.node(node).unwrap().layout_epoch, layout_epoch);
    }
    let reads = core.borrow().adapter.source().row_presentation_reads.get();
    f.compose();
    assert_eq!(core.borrow().adapter.source().row_presentation_reads.get(), reads, "clean Paint does not query provider");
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
    assert_eq!(core.borrow().realized_row_presentation(row), None, "retired identities leave no presentation snapshot");
}
