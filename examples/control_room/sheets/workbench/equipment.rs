//! A real TreeView cell source: stable equipment identities, inclusion and readouts.

use super::*;
use halcyon::{
    core::composition::tree_view,
    engines::{
        cell_source::{Cell, CellSource, PropertyValue},
        hierarchical::NodeMeta,
    },
    widgets::{
        tabular_view::column::{Column, ColumnId, ColumnModel},
        tree_view::TreeView,
    },
};
use std::{cell::RefCell, rc::Rc};

use super::super::super::model::equipment::{ENTRIES, EquipmentSnapshot};

struct EquipmentCells {
    shared:   Shared,
    check:    ColumnId,
    name:     ColumnId,
    reading:  ColumnId,
    snapshot: EquipmentSnapshot,
    revision: u64,
}

impl EquipmentCells {
    fn new(shared: Shared, check: ColumnId, name: ColumnId, reading: ColumnId) -> Self {
        let snapshot = shared.lock().expect("equipment preparation").equipment_snapshot();
        Self {
            shared,
            check,
            name,
            reading,
            snapshot,
            revision: 1,
        }
    }

    fn publish(&mut self, snapshot: EquipmentSnapshot) -> bool {
        if self.snapshot == snapshot {
            return false;
        }
        self.snapshot = snapshot;
        self.revision += 1;
        true
    }
}

impl CellSource for EquipmentCells {
    fn cell(&self, row: u64, column: ColumnId) -> Option<Cell> {
        let index = usize::try_from(row.checked_sub(1)?).ok()?;
        let &(_, _, name, asset) = ENTRIES.get(index)?;
        let model = self.shared.lock().expect("equipment cell model");
        Some(if column == self.check {
            Cell::new(PropertyValue::Bool(model.equipment_included(row)?), true)
        } else if column == self.name {
            Cell::read_only(PropertyValue::String(name.into()))
        } else if column == self.reading {
            let value = if let Some(asset) = asset {
                if asset < 6 {
                    PropertyValue::Integer(model.asset_readings_at(asset)[7] as i64)
                } else {
                    PropertyValue::String(model.asset_summary(asset))
                }
            } else {
                PropertyValue::Integer(ENTRIES.iter().filter(|entry| entry.0 == Some(index)).count() as i64)
            };
            Cell::read_only(value)
        } else {
            return None;
        })
    }

    fn commit_cell(&mut self, row: u64, column: ColumnId, value: PropertyValue) -> bool {
        if column != self.check || row == 0 || row > ENTRIES.len() as u64 {
            return false;
        }

        let PropertyValue::Bool(value) = value else {
            return false;
        };
        let mut model = self.shared.lock().expect("equipment inclusion");
        let result = model.set_equipment_included(row, value);
        let snapshot = result.as_ref().is_ok_and(|changed| *changed).then(|| model.equipment_snapshot());
        drop(model);
        if let Some(snapshot) = snapshot {
            self.publish(snapshot);
        }
        result.is_ok()
    }

    fn revision(&self) -> u64 {
        self.revision
    }
}

fn nodes(query: &str) -> Vec<NodeMeta> {
    let query = query.trim().to_lowercase();
    let mut include = [false; ENTRIES.len()];
    for (index, entry) in ENTRIES.iter().enumerate() {
        if query.is_empty() || entry.2.to_lowercase().contains(&query) {
            include[index] = true;
            let mut parent = entry.0;
            while let Some(index) = parent {
                include[index] = true;
                parent = ENTRIES[index].0;
            }
        }
    }

    let mut mapped = [None; ENTRIES.len()];
    let mut result = Vec::new();
    for (index, &(parent, depth, label, _)) in ENTRIES.iter().enumerate() {
        if !include[index] {
            continue;
        }

        mapped[index] = Some(result.len());
        result.push(NodeMeta {
            node_id: index as u64 + 1,
            parent_index: parent.and_then(|parent| mapped[parent]),
            depth,
            label: label.into(),
            has_children: ENTRIES.iter().enumerate().any(|(child, entry)| include[child] && entry.0 == Some(index)),
        });
    }

    result
}

pub(super) fn mount(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let mut tree = TreeView::new();
    let mut columns = ColumnModel::new();
    let check = Column::new(26.0);
    let name = Column::new(220.0);
    let reading = Column::new(94.0);
    tree.set_tree_column(name.id);
    let cells = Rc::new(RefCell::new(EquipmentCells::new(shared.clone(), check.id, name.id, reading.id)));
    tree.set_cell_source(Some(cells.clone()));
    for column in [check, name, reading] {
        columns.push(column);
    }

    tree.set_columns(columns);
    tree.set_header_visible(false);
    tree.set_footer_height(0.0);
    tree.set_tree_data(nodes(""));
    for index in [0, 1, 11] {
        tree.expand(index);
    }

    for index in [5, 8, 15, 18, 20] {
        tree.collapse(index);
    }

    {
        // Seed the declared sample identity during construction, before HTS
        // materializes its first viewport. No input or activation is delivered.
        let mut selection = tree.selection_state_mut();
        selection.selected_keys.insert(3);
        selection.focus_key = Some(3);
        selection.anchor_key = Some(3);
    }

    let sender = actions.clone();
    tree.set_activation_callback(move |id| {
        if let Some(asset) = id.checked_sub(1).and_then(|id| ENTRIES.get(id as usize)).and_then(|entry| entry.3) {
            sender(Command::SelectAsset(asset));
            sender(Command::Page(super::super::super::model::Page::Console));
        }
    });
    let parent = grid.reserve(rect(0.0, 0.0, 340.0, 370.0), Fit::Fill);
    // The real TreeView owns its opaque well and row selection. Exclude this
    // measured allocation from the surrounding application's flat backgrounds.
    let mut resident = GridBuilder::new(grid.tree, parent, 340.0, 370.0, Surface::Resident);
    let parent = resident.reserve(rect(0.0, 0.0, 340.0, 370.0), Fit::Fill);
    let mounted = Rc::new(
        install(resident.tree, parent, tree_view(tree).with_flex(FlexParams::flexible(1.0)).capture_with_body()).expect("ordinary traced equipment tree"),
    );
    ui.equipment_tree = Some(mounted.clone());
    resident.finish();
    let mut last_query = String::new();
    ui.projections.push(Box::new(move |tree, model| {
        let query = &model.fields[&FieldKey("workbench.search")].raw;
        let changed_query = query != &last_query;
        let changed_cells = cells.borrow_mut().publish(model.equipment_snapshot());
        if !changed_query && !changed_cells {
            return;
        }
        tree.update_widget(mounted.handle(), |view, effects| {
            if changed_query {
                let filtered = nodes(query);
                let expand: Vec<_> = filtered.iter().enumerate().filter_map(|(i, node)| node.has_children.then_some(i)).collect();
                view.set_tree_data(filtered);
                if !query.is_empty() {
                    for row in expand {
                        view.expand(row);
                    }
                } else {
                    for index in [5, 8, 15, 18, 20] {
                        view.collapse(index);
                    }
                    for index in [0, 1, 11] {
                        view.expand(index);
                    }
                }
                effects.invalidate_layout();
            }
            if changed_cells {
                view.refresh_visible_cells();
            }
            effects.invalidate_paint();
        })
        .expect("live equipment cell projection");
        let body = mounted.body_node(tree).expect("equipment body identity");
        if changed_query {
            tree.mark_layout_dirty(body);
        }
        tree.mark_paint_dirty(body);
        last_query.clone_from(query);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equipment_variant_source_revision_tracks_only_published_semantic_changes() {
        let shared = super::super::super::super::model::Model::shared(super::super::super::super::model::Page::Anatomy);
        let mut source = EquipmentCells::new(shared.clone(), ColumnId::new(), ColumnId::new(), ColumnId::new());
        let initial = source.revision();
        let original = shared.lock().unwrap().equipment_snapshot();
        assert!(!source.publish(original));
        for _ in 0..100 {
            assert_eq!(source.revision(), initial);
            assert!(matches!(source.cell(4, source.check).unwrap().value, PropertyValue::Bool(true)));
        }
        {
            let mut model = shared.lock().unwrap();
            model.telemetry.paused = !model.telemetry.paused;
            model.selected_asset = 4;
            model.changed();
        }
        assert!(!source.publish(shared.lock().unwrap().equipment_snapshot()));
        assert_eq!(source.revision(), initial);
        shared.lock().unwrap().set_equipment_group(true).unwrap();
        assert!(source.publish(shared.lock().unwrap().equipment_snapshot()));
        assert_eq!(source.revision(), initial + 1);
        for row in super::super::super::super::model::equipment::TRAIN_MEMBERS {
            assert!(matches!(source.cell(row, source.check).unwrap().value, PropertyValue::Bool(true)));
        }
        assert!(source.commit_cell(8, source.check, PropertyValue::Bool(false)));
        assert_eq!(source.revision(), initial + 2);
        assert_eq!(shared.lock().unwrap().equipment_summary(), (9, 10));
        assert!(!source.commit_cell(0, source.check, PropertyValue::Bool(true)));
        assert!(!source.commit_cell(23, source.check, PropertyValue::Bool(true)));
        assert!(!source.commit_cell(8, source.name, PropertyValue::Bool(true)));
        assert!(!source.commit_cell(8, source.check, PropertyValue::Integer(1)));
        let revision = source.revision();
        assert!(source.commit_cell(8, source.check, PropertyValue::Bool(false)));
        assert_eq!(source.revision(), revision);
        shared.lock().unwrap().undo_draft().unwrap();
        assert!(source.publish(shared.lock().unwrap().equipment_snapshot()));
        assert_eq!(shared.lock().unwrap().equipment_summary(), (10, 10));
    }

    #[test]
    fn equipment_variant_bound_mount_stays_quiet_and_refreshes_remote_members() {
        use super::super::super::super::model::{Model, Page, Rule, Value};
        use halcyon::{
            core::{
                app::{EngineTicker, compute_absolute_paint_rects, compute_absolute_positions, layout_tree},
                layout::Constraints,
                math::{Point, Size},
                rect_authority::LayoutAuthorityGuard,
                theme::Theme,
            },
            platform::font_manager_text_engine::FontManagerTextEngine,
        };
        for theme in [Theme::dark(), Theme::light()] {
            let shared = Model::shared(Page::Anatomy);
            shared
                .lock()
                .unwrap()
                .register(FieldKey("workbench.search"), Group::Session, Value::Text(String::new()), Rule::Text { required: false });
            let actions: Actions = Rc::new(|_| {});
            let mut tree = halcyon::core::widget_tree::WidgetTree::new();
            let root = tree.create_root(Box::new(halcyon::widgets::flex::Flex::column()), None, 0);
            let mut ui = Ui::default();
            let mut grid = GridBuilder::new(&mut tree, root, 340.0, 370.0, Surface::Pane);
            mount(&mut grid, &shared, &actions, &mut ui);
            grid.finish();
            let mounted = ui.equipment_tree.clone().unwrap();
            let body = mounted.body_node(&tree).unwrap();
            let body_identity = tree.widget_id_for_node(body);
            let mut text = FontManagerTextEngine::new();
            let mut ticker = EngineTicker::new(web_time::Instant::now());
            let mut frame = |tree: &mut halcyon::core::widget_tree::WidgetTree| {
                ticker.begin_frame();
                let _guard = LayoutAuthorityGuard::enter();
                layout_tree(tree, root, Constraints::tight(Size::new(340.0, 370.0)), &theme, &mut text, None);
                compute_absolute_positions(tree, root, Point::zero());
                compute_absolute_paint_rects(tree, root, Point::zero());
                tree.compute_viewports(root);
            };
            frame(&mut tree);
            let host = tree.resolve_widget(mounted.handle()).unwrap();
            let quiet = (tree.node(host).unwrap().dirty_layout, tree.node(body).unwrap().dirty_layout);
            assert_eq!(quiet, (false, false));
            {
                let mut model = shared.lock().unwrap();
                model.telemetry.paused = true;
                model.selected_asset = 4;
                model.changed();
            }
            let projection = shared.lock().unwrap().clone();
            ui.project(&mut tree, &projection);
            assert_eq!(
                (tree.node(host).unwrap().dirty_layout, tree.node(body).unwrap().dirty_layout),
                quiet,
                "unrelated changes leave the actual bound tree quiescent"
            );
            shared.lock().unwrap().set_equipment_group(true).unwrap();
            let projection = shared.lock().unwrap().clone();
            ui.project(&mut tree, &projection);
            // Value projection publishes paint. The existing TreeViewBody Update
            // owns any Bool reconciliation Layout; needs_update is not its flag.
            assert_eq!((tree.node(host).unwrap().dirty_layout, tree.node(body).unwrap().dirty_layout), (false, false));
            assert!(tree.node(body).unwrap().dirty_paint);
            for query in ["K-2302", "", "K-2102", ""] {
                shared.lock().unwrap().edit_text(FieldKey("workbench.search"), query.into()).unwrap();
                let projection = shared.lock().unwrap().clone();
                ui.project(&mut tree, &projection);
                frame(&mut tree);
                assert_eq!(mounted.body_node(&tree).unwrap(), body);
                assert_eq!(tree.widget_id_for_node(body), body_identity);
                assert_eq!(shared.lock().unwrap().equipment_summary(), (10, 10));
            }
            shared.lock().unwrap().undo_draft().unwrap();
            let projection = shared.lock().unwrap().clone();
            ui.project(&mut tree, &projection);
            assert!(!tree.node(host).unwrap().dirty_layout && !tree.node(body).unwrap().dirty_layout);
            assert!(tree.node(body).unwrap().dirty_paint);
            assert_eq!(shared.lock().unwrap().equipment_summary(), (2, 10));
        }
    }

    #[test]
    fn control_room_signal_tree_uses_stable_checks_counts_and_filtered_ancestors() {
        let shared = super::super::super::super::model::Model::shared(super::super::super::super::model::Page::Anatomy);
        let mut source = EquipmentCells::new(shared, ColumnId::new(), ColumnId::new(), ColumnId::new());
        assert!(matches!(source.cell(4, source.check).unwrap().value, PropertyValue::Bool(true)));
        assert!(matches!(source.cell(3, source.check).unwrap().value, PropertyValue::Bool(true)));
        assert!(matches!(source.cell(1, source.check).unwrap().value, PropertyValue::Bool(false)));
        assert!(matches!(source.cell(5, source.check).unwrap().value, PropertyValue::Bool(false)));
        assert!(source.commit_cell(4, source.check, PropertyValue::Bool(false)));
        assert!(matches!(source.cell(4, source.check).unwrap().value, PropertyValue::Bool(false)));
        assert!(matches!(source.cell(2, source.reading).unwrap().value, PropertyValue::Integer(3)));
        let filtered = nodes("K-2102");
        assert_eq!(filtered.iter().map(|node| node.node_id).collect::<Vec<_>>(), [1, 2, 4]);
        assert_eq!(filtered[2].parent_index, Some(1));
        assert_eq!(filtered[2].depth, 2);

        let shared = super::super::super::super::model::Model::shared(super::super::super::super::model::Page::Anatomy);
        let mut widgets = halcyon::core::widget_tree::WidgetTree::new();
        let root = widgets.create_root(Box::new(halcyon::widgets::flex::Flex::column()), None, 0);
        let actions: Actions = Rc::new(|_| {});
        let mut ui = Ui::default();
        let mut grid = GridBuilder::new(&mut widgets, root, 340.0, 370.0, Surface::Pane);
        mount(&mut grid, &shared, &actions, &mut ui);
        grid.finish();
        let view = widgets
            .iter_nodes()
            .find_map(|(_, node)| node.widget().as_any().downcast_ref::<TreeView>())
            .unwrap();
        let selection = view.selection_state();
        assert_eq!(selection.selected_keys.iter().copied().collect::<Vec<_>>(), [3]);
        assert_eq!(selection.focus_key, Some(3));
        assert_eq!(selection.anchor_key, Some(3));
    }
}
