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
    layout::{Fit, GridBuilder, Surface},
    model::{Page, Shared},
    ui::{self, Ui},
};
use halcyon::core::widget_tree::WidgetTree;

#[cfg(test)]
use halcyon::core::widget_tree::NodeId;

#[cfg(test)]
pub(super) fn mount(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions) -> Ui {
    populate(GridBuilder::board(tree, parent), shared, actions)
}

pub(super) fn mount_board(
    tree: &mut WidgetTree,
    board: halcyon::core::widget_tree::WidgetHandle<super::layout::Grid>,
    shared: &Shared,
    actions: &Actions,
) -> Ui {
    populate(GridBuilder::from_handle(tree, board), shared, actions)
}

fn populate(mut grid: GridBuilder<'_>, shared: &Shared, actions: &Actions) -> Ui {
    let page = shared.lock().expect("sheet model").page;
    let mut ui = Ui::default();
    match page {
        Page::Anatomy => anatomy::mount(&mut grid, shared, actions, &mut ui),
        Page::Rows => rows::mount(&mut grid, shared, actions, &mut ui),
        Page::Forms => forms::mount(&mut grid, shared, actions, &mut ui),
        Page::Console => console::mount(&mut grid, shared, actions, &mut ui),
        Page::Density => density::mount(&mut grid, shared, actions, &mut ui),
    }

    grid.finish();
    ui
}

pub(super) fn pane<'a>(grid: &'a mut GridBuilder<'_>, bounds: halcyon::core::math::RectF, surface: Surface) -> GridBuilder<'a> {
    let parent = grid.reserve(bounds, Fit::Fill);
    GridBuilder::new(grid.tree, parent, bounds.width, bounds.height, surface)
}

pub(super) fn row_caption(grid: &mut GridBuilder<'_>, y: f32, caption: &str) {
    ui::caption(grid, ui::rect(12.0, y, 130.0, 26.0), caption);
}
