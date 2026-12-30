//! Current direct Bool mirrors at the existing resident preparation boundary.

use super::*;

fn mounted(theme: &Theme) -> MountedList {
    let mut list = MountedList::with_columns_unsettled_options(ColumnScrollDomain::Scrollable, true, false);
    for _ in 0..2 {
        list.phase_two();
        list.compose_with_theme(theme);
    }
    let core = list.list().test_core_weak().upgrade().unwrap();
    assert!(!core.borrow().cms.has_composite_choice_roles(), "the registered body must handle Bool-only residency");

    list
}

fn state(list: &MountedList, owner: TreeWidgetId) -> (bool, bool) {
    let node = list.tree.find_by_id(owner).unwrap();
    let field = list.tree.node(node).unwrap().widget.as_any().downcast_ref::<Checkbox>().unwrap();

    (field.is_checked(), field.is_disabled())
}

fn project(list: &mut MountedList, values: &[(RowId, ValueState<CellValue>)]) {
    let column = list.bool_column.unwrap();
    let node = list.tree.node_mut(list.root).unwrap();
    let view = node.widget.as_any_mut().downcast_mut::<ListView<Provider>>().unwrap();
    let mut adapter = view.adapter_mut();
    let source = adapter.source_mut();
    source.bool_values.extend(values.iter().cloned());
    source.events.push(DataInvalidationEvent::CellsInvalidated {
        rows:    values.iter().map(|(row, _)| *row).collect(),
        columns: ColumnInvalidationScope::Specific(vec![column]),
    });
}

fn refresh(list: &mut MountedList) {
    let node = list.tree.node_mut(list.root).unwrap();
    node.widget.as_any_mut().downcast_mut::<ListView<Provider>>().unwrap().refresh_visible_cells();
}

fn counts(list: &MountedList) -> (usize, usize, usize) {
    let core = list.list().test_core_weak().upgrade().unwrap();
    let core = core.borrow();

    (core.adapter.source().read_count.get(), core.adapter.source().policy_count.get(), core.adapter.source().locate_count.get())
}

fn prepared_bools(list: &MountedList) -> Vec<(RowId, bool, bool)> {
    let core = list.list().test_core_weak().upgrade().unwrap();
    let core = core.borrow();
    let column = list.bool_column.unwrap();

    list.rows
        .iter()
        .filter_map(|row| {
            let cell = core.cms.realized_cell_value(row.raw(), column)?;
            let crate::engines::cell_source::PropertyValue::Bool(checked) = cell.value else {
                return None;
            };
            Some((*row, checked, cell.editable))
        })
        .collect()
}

#[test]
fn resident_bool_current_projection_paints_without_layout_and_reuses_all_mounted_rows() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut list = mounted(&theme);
        let [row, peer, untouched] = [list.rows[0], list.rows[1], list.rows[2]];
        let owners = [list.bool_owner(row), list.bool_owner(peer), list.bool_owner(untouched)];
        let mounts = owners.map(|owner| list.tree.concrete_mount(owner).unwrap());
        let node = list.tree.find_by_id(owners[0]).unwrap();
        let point = list.tree.get_absolute_paint_rect(node).unwrap().center();
        list.pointer_down(point);
        list.pointer_up(point);
        list.phase_two();
        list.compose_with_theme(&theme);
        assert_eq!(state(&list, owners[0]), (true, false));
        assert_eq!(list.writes().len(), 1, "one genuine toggle before the external projection");

        let before: Vec<_> = owners.iter().map(|owner| list.frames.local_fragment(*owner).unwrap()).collect();
        let layouts = crate::widgets::list_view::ListViewBody::<Provider>::test_execution_counts().1;
        project(
            &mut list,
            &[
                (row, ValueState::Ready(CellValue::Bool(false))),
                (peer, ValueState::Ready(CellValue::Bool(true))),
            ],
        );
        list.phase_two();
        assert_eq!(state(&list, owners[0]), (false, false));
        assert_eq!(state(&list, owners[1]), (true, false));
        for owner in &owners[..2] {
            let node = list.tree.node(list.tree.find_by_id(*owner).unwrap()).unwrap();
            assert!(node.dirty_paint);
            assert!(!node.dirty_layout);
        }
        list.compose_with_theme(&theme);
        assert_eq!(crate::widgets::list_view::ListViewBody::<Provider>::test_execution_counts().1, layouts);
        for (index, owner) in owners.into_iter().enumerate() {
            assert_eq!(list.tree.concrete_mount(owner), Some(mounts[index].clone()));
            let after = list.frames.local_fragment(owner).unwrap();
            assert_eq!(Arc::ptr_eq(&before[index], &after), index == 2, "only the changed Bool children repaint");
        }
        assert_eq!(list.writes().len(), 1, "silent synchronization must not toggle again");

        // The facade may consume the revision and prepare values before Phase 2.
        project(
            &mut list,
            &[
                (row, ValueState::Ready(CellValue::Bool(true))),
                (peer, ValueState::Ready(CellValue::Bool(false))),
            ],
        );
        {
            let node = list.tree.node_mut(list.root).unwrap();
            node.widget.as_any_mut().downcast_mut::<ListView<Provider>>().unwrap().refresh_visible_cells();
        }
        let core = list.list().test_core_weak().upgrade().unwrap();
        let reads = core.borrow().adapter.source().read_count.get();
        list.phase_two();
        assert_eq!(core.borrow().adapter.source().read_count.get(), reads, "reuse the already prepared values");
        assert_eq!(state(&list, owners[0]), (true, false));
        assert_eq!(state(&list, owners[1]), (false, false));
        list.compose_with_theme(&theme);
        assert_eq!(crate::widgets::list_view::ListViewBody::<Provider>::test_execution_counts().1, layouts);

        project(&mut list, &[(peer, ValueState::Ready(CellValue::Bool(false)))]);
        list.phase_two();
        let peer_node = list.tree.node(list.tree.find_by_id(owners[1]).unwrap()).unwrap();
        assert!(!peer_node.dirty_paint && !peer_node.dirty_layout, "equal accepted facts are inert");
        let counts = {
            let core = core.borrow();
            (core.adapter.source().read_count.get(), core.adapter.source().policy_count.get(), core.adapter.source().locate_count.get())
        };
        for _ in 0..5 {
            list.phase_two();
        }
        let core = core.borrow();
        assert_eq!(
            (core.adapter.source().read_count.get(), core.adapter.source().policy_count.get(), core.adapter.source().locate_count.get()),
            counts,
            "quiescent Bool-only phases do not traverse the provider"
        );
        assert_eq!(core.realized_cell_value_state(row.raw(), list.bool_column.unwrap()), ValueState::Ready(CellValue::Bool(true)));
        assert_eq!(list.writes().len(), 1);
    }
}

#[test]
fn resident_bool_policy_and_replaced_lifetime_use_existing_structural_reconciliation() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut list = mounted(&theme);
        let row = list.rows[0];
        let owner = list.bool_owner(row);
        let mount = list.tree.concrete_mount(owner).unwrap();
        {
            let node = list.tree.node_mut(list.root).unwrap();
            let view = node.widget.as_any_mut().downcast_mut::<ListView<Provider>>().unwrap();
            let mut adapter = view.adapter_mut();
            adapter.source_mut().bool_policies.insert(
                row,
                CellCapabilities {
                    editable: false,
                    ..CellCapabilities::default()
                },
            );
            adapter.source_mut().events.push(DataInvalidationEvent::PolicyInvalidated {
                scope: PolicyInvalidationScope::All,
            });
        }
        list.phase_two();
        assert_eq!(state(&list, owner), (false, true));
        assert_eq!(list.tree.concrete_mount(owner), Some(mount.clone()));
        list.compose_with_theme(&theme);

        {
            let node = list.tree.node_mut(list.root).unwrap();
            let view = node.widget.as_any_mut().downcast_mut::<ListView<Provider>>().unwrap();
            let mut adapter = view.adapter_mut();
            adapter.source_mut().bool_policies.insert(
                row,
                CellCapabilities {
                    redacted: true,
                    ..CellCapabilities::default()
                },
            );
            adapter.source_mut().events.push(DataInvalidationEvent::PolicyInvalidated {
                scope: PolicyInvalidationScope::All,
            });
        }
        list.phase_two();
        assert!(list.tree.node(list.body).unwrap().dirty_layout, "retirement belongs to ordinary Layout");
        list.compose_with_theme(&theme);
        assert!(!mount.is_live());
        assert!(list.tree.find_by_id(owner).is_none());
        assert!(list.writes().is_empty());

        // A structural policy restoration uses the same normal layout path as
        // existing provider-policy fixtures; value-only projection above does not.
        list.change_provider(|source| {
            source.bool_policies.remove(&row);
            source.events.push(DataInvalidationEvent::PolicyInvalidated {
                scope: PolicyInvalidationScope::All,
            });
        });
        list.phase_two();
        list.compose_with_theme(&theme);
        let owner = list.bool_owner(row);
        let old_mount = list.tree.concrete_mount(owner).unwrap();
        let child = list.tree.find_by_id(owner).unwrap();
        list.tree.replace_widget_only(child, Box::new(Checkbox::checked(false)));
        let replacement = list.tree.widget_id_for_node(child).unwrap();
        project(&mut list, &[(row, ValueState::Ready(CellValue::Bool(true)))]);
        list.phase_two();
        assert!(!old_mount.is_live());
        assert_eq!(state(&list, replacement), (false, false), "a recycled node cannot acquire the old Bool binding");
        assert!(list.writes().is_empty());
    }
}

#[test]
fn resident_bool_facade_reuses_expanded_layout_for_checked_and_disabled() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut list = mounted(&theme);
        let [row, sibling] = [list.rows[0], list.rows[2]];
        let core = list.list().test_core_weak().upgrade().unwrap();
        core.borrow_mut()
            .dispatch_intent(&TabularIntent::Expansion(ExpansionIntent::Expand { row_id: sibling }));
        list.tree.mark_layout_dirty(list.body);
        list.compose_with_theme(&theme);
        assert!(core.borrow().choice_window_basis().is_none(), "expansion excludes only accelerated scrolling");
        assert!(list.tree.find_by_id(list.row_detail()).is_some());
        let owner = list.bool_owner(row);
        let mount = list.tree.concrete_mount(owner).unwrap();
        let layouts = crate::widgets::list_view::ListViewBody::<Provider>::test_execution_counts().1;

        for (checked, disabled) in [(true, true), (false, false)] {
            for equal in [false, true] {
                project(&mut list, &[(row, ValueState::Ready(CellValue::Bool(checked)))]);
                {
                    let mut core = core.borrow_mut();
                    let source = core.adapter.source_mut();
                    source.bool_policies.insert(
                        row,
                        CellCapabilities {
                            editable: !disabled,
                            committable: true,
                            ..CellCapabilities::default()
                        },
                    );
                    source.events.push(DataInvalidationEvent::PolicyInvalidated {
                        scope: PolicyInvalidationScope::All,
                    });
                }
                refresh(&mut list);
                let before = counts(&list);
                list.phase_two();
                assert_eq!(counts(&list), before, "a prepared facade cut needs no second value, capability or locator observation");
                assert_eq!(state(&list, owner), (checked, disabled));
                let node = list.tree.node(list.tree.find_by_id(owner).unwrap()).unwrap();
                assert!(!node.dirty_layout);
                if equal {
                    assert!(!node.dirty_paint, "equal checked and disabled facts are inert");
                }
                list.compose_with_theme(&theme);
                assert_eq!(crate::widgets::list_view::ListViewBody::<Provider>::test_execution_counts().1, layouts);
                assert_eq!(list.tree.concrete_mount(owner), Some(mount.clone()));
                assert!(list.writes().is_empty());
            }
        }
    }
}

#[test]
fn resident_bool_unqualified_basis_and_order_changes_preserve_prepared_cells() {
    for after_read in [false, true] {
        let mut list = mounted(&Theme::dark());
        let row = list.rows[0];
        let before = prepared_bools(&list);
        assert!(!before.is_empty());
        project(&mut list, &[(row, ValueState::Ready(CellValue::Bool(true)))]);
        let core = list.list().test_core_weak().upgrade().unwrap();
        {
            let mut core = core.borrow_mut();
            let source = core.adapter.source_mut();
            source.bool_policy_revises = !after_read;
            source.bool_read_revises = after_read;
        }
        let reads = counts(&list).0;
        list.phase_two();
        assert_eq!(counts(&list).0 - reads, usize::from(after_read), "order is rechecked after capability and value observations");
        assert_eq!(prepared_bools(&list), before, "an unqualified observation cannot replace prepared cells with missing data");
        assert_eq!(state(&list, list.bool_owner(row)), (false, false));
        assert!(list.writes().is_empty());
    }

    let mut list = mounted(&Theme::light());
    let row = list.rows[0];
    let before = prepared_bools(&list);
    {
        let node = list.tree.node_mut(list.root).unwrap();
        node.widget.as_any_mut().downcast_mut::<ListView<Provider>>().unwrap().add_column("Extra", 80.0);
    }
    project(&mut list, &[(row, ValueState::Ready(CellValue::Bool(true)))]);
    let before_counts = counts(&list);
    list.phase_two();
    assert_eq!(counts(&list), before_counts, "an unresolved column basis grants no provider observation");
    assert_eq!(prepared_bools(&list), before);
    assert!(list.tree.node(list.body).unwrap().dirty_layout, "the real column change retains its structural owner");
}

#[test]
fn resident_bool_sparse_missing_value_retires_through_layout() {
    let theme = Theme::dark();
    let mut list = mounted(&theme);
    let row = list.rows[0];
    let owner = list.bool_owner(row);
    let mount = list.tree.concrete_mount(owner).unwrap();
    project(&mut list, &[(row, ValueState::Missing)]);
    refresh(&mut list);
    let before = counts(&list);
    list.phase_two();
    assert_eq!(counts(&list), before);
    assert!(list.tree.node(list.body).unwrap().dirty_layout);
    list.compose_with_theme(&theme);
    assert!(!mount.is_live());
    assert!(list.tree.find_by_id(owner).is_none());
    assert!(list.writes().is_empty());
}
