use super::*;

fn source(start: u64, count: usize) -> MockGridSource {
    MockGridSource {
        start,
        count,
        name_col: ColumnId::new(),
        selection_order: OnceCell::new(),
    }
}

#[test]
fn navigator_normal_million_row_queries_leave_finite_oracle_empty() {
    let source = source(1, 1_000_000);
    let revision = source.order_revision();
    assert_eq!(source.order_access(), OrderAccess::Windowed);
    assert_eq!(source.extent(), Extent::Exact(1_000_000));
    assert_eq!(source.mode(), UniverseMode::Snapshot);
    assert!(source.selection_order.get().is_none());
    assert!(source.row_ids().is_empty());

    for start in [0, 500_000, 999_992] {
        let ValueState::Ready(window) = source.order_window(OrderWindowRequest { revision, start, length: 8 }) else {
            panic!("the fixed snapshot must offer its bounded window");
        };
        assert_eq!((window.revision, window.start, window.row_ids.len()), (revision, start, 8));
        for (offset, row) in window.row_ids.iter().copied().enumerate() {
            let ordinal = start + offset;
            assert_eq!(row.raw(), source.start + ordinal as u64);
            assert!(matches!(source.locate_row(revision, row), ValueState::Ready(Some(index)) if index == ordinal));
            assert!(matches!(source.read_cell(row, source.name_col), ValueState::Ready(CellValue::String(_))));
        }
        assert!(source.selection_order.get().is_none());
    }

    let stale = OrderRevision(revision.0 + 1);
    assert!(matches!(
        source.order_window(OrderWindowRequest {
            revision: stale,
            start:    0,
            length:   8,
        }),
        ValueState::Missing
    ));
    assert!(matches!(source.locate_row(stale, RowId::from_raw(1)), ValueState::Missing));
    assert!(source.selection_order.get().is_none());
}

#[test]
fn navigator_explicit_finite_oracles_are_ordered_reused_and_collection_local() {
    let root = source(1, 1_000_000);
    let collection = source(1_000_001, 128);
    assert!(root.selection_order.get().is_none());
    assert!(collection.selection_order.get().is_none());

    let all = root.selection_order().expect("the finite snapshot explicitly offers Select All");
    assert_eq!(all.len(), root.count);
    assert!(all.iter().enumerate().all(|(index, row)| row.raw() == root.start + index as u64));
    let root_pointer = all.as_ptr();
    assert_eq!(root.selection_order().unwrap().as_ptr(), root_pointer);
    assert!(std::ptr::eq(all, root.selection_order.get().unwrap().as_slice()));
    assert!(collection.selection_order.get().is_none());

    let study = collection.selection_order().expect("the separate finite collection offers its own order");
    assert_eq!(study.len(), collection.count);
    assert!(study.iter().enumerate().all(|(index, row)| row.raw() == collection.start + index as u64));
    assert_eq!(collection.selection_order().unwrap().as_ptr(), study.as_ptr());
    assert_ne!(root_pointer, study.as_ptr());
    assert_eq!(root.selection_order.get().unwrap().as_ptr(), root_pointer);
    assert!(matches!(root.locate_row(root.order_revision(), study[0]), ValueState::Ready(None)));
    assert!(matches!(collection.locate_row(collection.order_revision(), all[0]), ValueState::Ready(None)));
}
