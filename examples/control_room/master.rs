//! Domain preparation and identity mapping for the ordinary virtualized List.

use super::{
    commands::{Actions, Command},
    model::{Model, Shared},
    ui::Ui,
};
use halcyon::{
    core::{
        composition::{mount, scroll_area, widget},
        ordered_selection::SelectionMode,
    },
    engines::cell_source::Severity,
    widgets::{
        list::{List, ListContentChange, ListDecoration, ListItem},
        readout::StatusMarkerPresentation,
    },
};
use std::{collections::HashMap, rc::Rc};

fn item(model: &Model, index: usize) -> ListItem {
    let asset = &model.assets[index];
    let warning = index == 1 && model.point(super::model::PointId(4)).is_some_and(|point| point.alarm());
    let severity = if warning {
        Severity::Warning
    } else if asset.running {
        Severity::Success
    } else {
        Severity::Neutral
    };
    ListItem {
        id:        asset.id,
        primary:   asset.tag.into(),
        secondary: Some(asset.title.into()),
        trailing:  Some(model.asset_summary(index)),
        leading:   Some(ListDecoration::Status(StatusMarkerPresentation::new(severity))),
    }
}

pub(super) fn mount_rows(
    tree: &mut halcyon::core::widget_tree::WidgetTree,
    parent: halcyon::core::widget_tree::NodeId,
    shared: &Shared,
    actions: &Actions,
    ui: &mut Ui,
) {
    let mapping: Rc<HashMap<_, _>> = Rc::new(
        shared
            .lock()
            .expect("equipment identities")
            .assets
            .iter()
            .enumerate()
            .map(|(index, asset)| (asset.id, index))
            .collect(),
    );
    let mut list = List::new(SelectionMode::Single);
    list.set_item_height(42.0);
    let sender = actions.clone();
    let identities = mapping.clone();
    list.set_on_choice(move |id| {
        if let Some(&index) = identities.get(&id) {
            sender(Command::SelectAsset(index));
        }
    });
    let sender = actions.clone();
    let identities = mapping.clone();
    list.set_on_item_activated(move |id| {
        if let Some(&index) = identities.get(&id) {
            sender(Command::SelectAsset(index));
        }
    });
    let handle = mount(tree, parent, scroll_area(widget(list).capture()).with_flex(halcyon::core::layout::FlexParams::new(1.0, 1.0, 1.0)))
        .expect("ordinary equipment List");
    let mut projected_query = None;
    let mut visible = Vec::new();
    ui.projections.push(Box::new(move |tree, model| {
        let query = model.asset_search.to_lowercase();
        let order_changed = projected_query.as_ref() != Some(&query);
        if order_changed {
            visible = model
                .assets
                .iter()
                .enumerate()
                .filter(|(_, asset)| query.is_empty() || asset.tag.to_lowercase().contains(&query) || asset.title.to_lowercase().contains(&query))
                .map(|(index, _)| index)
                .collect();
            projected_query = Some(query);
        }
        tree.update_widget(&handle, |list, effects| {
            if order_changed {
                match list
                    .set_items(visible.iter().map(|&index| item(model, index)).collect())
                    .expect("unique equipment identities")
                {
                    ListContentChange::Layout => effects.invalidate_layout(),
                    ListContentChange::Paint => effects.invalidate_paint(),
                    ListContentChange::Unchanged => {}
                }
            } else {
                for &index in &visible {
                    if list.update_item(item(model, index)).expect("current equipment identity") {
                        effects.invalidate_paint();
                    }
                }
            }
            let selected = visible.contains(&model.selected_asset).then(|| model.assets[model.selected_asset].id);
            if list.set_selected_item(selected).expect("immediate equipment choice") {
                effects.invalidate_paint();
            }
        })
        .expect("retained equipment projection");
    }));
}

#[cfg(test)]
mod tests {
    use super::{
        super::{model::Page, sheets},
        *,
    };
    use halcyon::{core::widget_tree::WidgetTree, widgets::flex::Flex};

    #[test]
    fn control_room_prepared_list_preserves_filtered_subject_and_silent_reentry() {
        let shared = Model::shared(Page::Console);
        let requests = Rc::new(std::cell::RefCell::new(Vec::new()));
        let sink = requests.clone();
        let actions: Actions = Rc::new(move |command| sink.borrow_mut().push(command));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let mut ui = sheets::mount(&mut tree, root, &shared, &actions);
        let snapshot = shared.lock().unwrap().clone();
        ui.project(&mut tree, &snapshot);
        let node = tree
            .iter_nodes()
            .find_map(|(id, node)| node.widget().as_any().is::<List>().then_some(id))
            .unwrap();
        let handle = tree.widget_handle::<List>(node).unwrap();
        let subject = snapshot.selected_asset;
        let identity = snapshot.assets[subject].id;
        assert!(tree.read_widget(&handle, |list| list.is_selected(subject)).unwrap());
        for query in ["no matching record", "K-2101", ""] {
            shared.lock().unwrap().asset_search = query.into();
            let snapshot = shared.lock().unwrap().clone();
            ui.project(&mut tree, &snapshot);
            assert_eq!(snapshot.selected_asset, subject);
            tree.read_widget(&handle, |list| {
                if query.is_empty() {
                    assert_eq!(list.item(subject).unwrap().id, identity);
                    assert!(list.is_selected(subject));
                } else {
                    assert!(!list.has_selection());
                }
            })
            .unwrap();
        }
        assert!(requests.borrow().is_empty());
        assert_eq!(tree.resolve_widget(&handle).unwrap(), node);
    }
}
