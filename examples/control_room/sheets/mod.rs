//! Five ordinary application compositions sharing controls and sample owners.

mod anatomy;
mod console;
mod density;
pub(super) mod forms;
mod plan_tabs;
mod rows;
mod workbench;

pub(super) use forms::modal_content;

#[cfg(test)]
pub(crate) use forms::assert_sheet03_numeric_rows;

use super::{
    commands::Actions,
    model::{Page, Shared},
    ui::Ui,
};
use halcyon::core::widget_tree::{NodeId, WidgetTree};

#[cfg(test)]
pub(super) fn mount(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions) -> Ui {
    let parent = super::compose::flow(
        tree,
        parent,
        halcyon::widgets::flex::Flex::row().with_align_items(halcyon::core::layout::Alignment::Stretch),
        halcyon::core::layout::FlexParams::new(1.0, 1.0, 1.0),
    );
    populate(tree, parent, shared, actions, Default::default())
}

#[cfg(test)]
pub(super) fn mount_board(
    tree: &mut WidgetTree,
    board: halcyon::core::widget_tree::WidgetHandle<halcyon::widgets::flex::Flex>,
    shared: &Shared,
    actions: &Actions,
) -> Ui {
    mount_board_with_preferences(tree, board, shared, actions, Default::default())
}

pub(super) fn mount_board_with_preferences(
    tree: &mut WidgetTree,
    board: halcyon::core::widget_tree::WidgetHandle<halcyon::widgets::flex::Flex>,
    shared: &Shared,
    actions: &Actions,
    preferences: super::compose::panes::Preferences,
) -> Ui {
    let parent = tree.resolve_widget(&board).expect("workspace content");
    populate(tree, parent, shared, actions, preferences)
}

fn populate(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, preferences: super::compose::panes::Preferences) -> Ui {
    let page = shared.lock().expect("sheet model").page;
    let mut ui = Ui::default();
    ui.panes = super::compose::panes::Panes::new(preferences);
    match page {
        Page::Anatomy => anatomy::mount(tree, parent, shared, actions, &mut ui),
        Page::Rows => rows::mount(tree, parent, shared, actions, &mut ui),
        Page::Forms => forms::mount(tree, parent, shared, actions, &mut ui),
        Page::Console => console::mount(tree, parent, shared, actions, &mut ui),
        Page::Density => density::mount(tree, parent, shared, actions, &mut ui),
    }

    ui
}
