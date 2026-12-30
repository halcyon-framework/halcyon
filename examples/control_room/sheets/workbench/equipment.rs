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

const ENTRIES: [(Option<usize>, u32, &str, Option<usize>); 22] = [
    (None, 0, "Unit 200 · Compression", None),
    (Some(0), 1, "Train A", None),
    (Some(1), 2, "K-2101 Booster", Some(0)),
    (Some(1), 2, "K-2102 Export", Some(1)),
    (Some(1), 2, "E-2110 Aftercooler", Some(8)),
    (Some(0), 1, "Train B", None),
    (Some(5), 2, "K-2201 Booster", Some(2)),
    (Some(5), 2, "K-2202 Export", Some(3)),
    (Some(0), 1, "Train C", None),
    (Some(8), 2, "K-2301 Booster", Some(4)),
    (Some(8), 2, "K-2302 Export", Some(5)),
    (None, 0, "Unit 300 · Separation", None),
    (Some(11), 1, "V-3001 Separator", Some(9)),
    (Some(11), 1, "V-3002 Buffer", Some(10)),
    (Some(11), 1, "V-3003 Receiver", Some(11)),
    (None, 0, "Unit 400 · Utilities", None),
    (Some(15), 1, "P-2150A Lube oil", Some(6)),
    (Some(15), 1, "P-2150B Standby", Some(7)),
    (None, 0, "Unit 500 · Metering", None),
    (Some(18), 1, "Meter proving", None),
    (None, 0, "Unit 600 · Flare", None),
    (Some(20), 1, "Flare header", None),
];

struct EquipmentCells {
    shared:  Shared,
    check:   ColumnId,
    name:    ColumnId,
    reading: ColumnId,
}

impl CellSource for EquipmentCells {
    fn cell(&self, row: u64, column: ColumnId) -> Option<Cell> {
        let index = row.checked_sub(1)? as usize;
        let &(_, _, name, asset) = ENTRIES.get(index)?;
        let model = self.shared.lock().expect("equipment cell model");
        Some(if column == self.check {
            Cell::new(PropertyValue::Bool(model.equipment_checks.get(&row).copied().unwrap_or(matches!(row, 3 | 4))), true)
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
        if model.equipment_checks.get(&row).copied().unwrap_or(matches!(row, 3 | 4)) != value {
            model.equipment_checks.insert(row, value);
            model.changed();
        }

        true
    }

    fn revision(&self) -> u64 {
        self.shared.lock().expect("equipment revision").revision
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
    tree.set_cell_source(Some(Rc::new(RefCell::new(EquipmentCells {
        shared:  shared.clone(),
        check:   check.id,
        name:    name.id,
        reading: reading.id,
    }))));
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
    let mounted = install(resident.tree, parent, tree_view(tree).with_flex(FlexParams::flexible(1.0)).capture()).expect("ordinary traced equipment tree");
    resident.finish();
    let mut last_revision = 0;
    let mut last_query = String::new();
    ui.projections.push(Box::new(move |tree, model| {
        if last_revision == model.revision {
            return;
        }

        let query = &model.fields[&FieldKey("workbench.search")].raw;
        let changed_query = query != &last_query;
        tree.update_widget(&mounted, |view, effects| {
            if query != &last_query {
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

            view.refresh_visible_cells();
            effects.invalidate_layout();
            effects.invalidate_paint();
        })
        .expect("live equipment cell projection");
        let root = tree.resolve_widget(&mounted).expect("equipment tree identity");
        tree.mark_subtree_paint_dirty(root);
        if changed_query {
            let mut pending = vec![root];
            while let Some(node) = pending.pop() {
                pending.extend(tree.children(node));
                tree.mark_layout_dirty(node);
            }
        }

        last_query = query.clone();
        last_revision = model.revision;
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn control_room_signal_tree_uses_stable_checks_counts_and_filtered_ancestors() {
        let shared = super::super::super::super::model::Model::shared(super::super::super::super::model::Page::Anatomy);
        let mut source = EquipmentCells {
            shared,
            check: ColumnId::new(),
            name: ColumnId::new(),
            reading: ColumnId::new(),
        };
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
