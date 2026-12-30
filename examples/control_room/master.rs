//! Filtered master rows retain their controls and use one resulting layout for hits.

use super::{
    commands::{Actions, Command},
    layout::{Fit, GridBuilder, Surface},
    model::Shared,
    ui::{self, Ui, rect},
};
use halcyon::{
    core::{
        composition::{mount, scroll_area, widget},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
    widgets::{button::Button, flex::Flex},
};
use std::{cell::RefCell, rc::Rc};

struct Rows {
    id:      WidgetInternalId,
    visible: Rc<RefCell<Vec<bool>>>,
    size:    Size,
}

impl WidgetDowncast for Rows {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Rows {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn paint(&self, _: &mut halcyon::core::widget::PaintContext, _: RectF, _: &[NodeId]) {}
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let visible = self.visible.borrow();
        assert_eq!(children.len(), visible.len());
        let width = constraints.max_width;
        let mut y = 0.0;
        for (&child, visible) in children.iter().zip(visible.iter()) {
            let height = if *visible { 42.0 } else { 0.0 };
            cx.layout_child(child, Constraints::tight(Size::new(width, height)));
            cx.set_child_rect(child, RectF::new(0.0, y, width, height));
            y += height;
        }

        self.size = constraints.constrain(Size::new(width, y));
        LayoutResult::fit(self.size)
    }

    fn clip_bounds(&self) -> Option<RectF> {
        Some(RectF::new(0.0, 0.0, self.size.width, self.size.height))
    }
}

pub(super) fn mount_rows(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let parent = grid.reserve(rect(0.0, 42.0, 249.0, 480.0), Fit::Fill);
    let body = mount(grid.tree, parent, scroll_area(widget(Flex::column()).capture()).with_flex(halcyon::core::layout::FlexParams::flexible(1.0)))
        .expect("master viewport");
    let body = grid.tree.resolve_widget(&body).expect("master content");
    let assets = shared.lock().expect("master rows").assets.clone();
    let visible = Rc::new(RefCell::new(vec![true; assets.len()]));
    let rows = mount(
        grid.tree,
        body,
        widget(Rows {
            id:      WidgetInternalId::new(),
            visible: visible.clone(),
            size:    Size::zero(),
        })
        .capture(),
    )
    .expect("master list");
    let root = grid.tree.resolve_widget(&rows).expect("master rows identity");
    for (index, asset) in assets.into_iter().enumerate() {
        let shown = visible.clone();
        let slot =
            mount(grid.tree, root, widget(halcyon::widgets::retained_slot::RetainedSlot::new().with_visibility(move || shown.borrow()[index])).capture())
                .expect("retained asset visibility");
        let slot = grid.tree.resolve_widget(&slot).expect("asset row slot");
        let content = mount(
            grid.tree,
            slot,
            halcyon::core::composition::button(widget(super::layout::Grid::new(249.0, 42.0, Surface::None)).capture())
                .on_click(super::commands::click(actions, Command::SelectAsset(index))),
        )
        .expect("asset row Button");
        let node = grid.tree.resolve_widget(&content).expect("asset row caption");
        let title = grid
            .tree
            .widget_handle::<Button>(grid.tree.parent(node).expect("asset row host"))
            .expect("ordinary asset Button");
        grid.tree
            .update_widget(&title, |button, effects| {
                button.padding = Some(halcyon::core::layout::Padding::all(0.0));
                button.set_toolbar_chrome(halcyon::core::appearance::ToolbarButtonTone::Neutral, None);
                effects.invalidate_layout();
            })
            .expect("asset row padding");
        let mut row = GridBuilder::from_handle(grid.tree, content);
        let square = row.add(rect(9.0, 8.0, 12.0, 12.0), Fit::Fill, super::signals::StateSquare::new(asset.running, index == 1));
        ui::label(&mut row, rect(29.0, 3.0, 143.0, 19.0), asset.tag);
        ui::muted(&mut row, rect(29.0, 22.0, 207.0, 17.0), asset.title);
        let reading = row.add(rect(161.0, 3.0, 80.0, 19.0), Fit::Fill, super::presentation::EndLabel::new(""));
        ui.projections.push(Box::new(move |tree, model| {
            let text = model.asset_summary(index);
            tree.update_widget(&reading, |label, effects| {
                if label.text != text {
                    label.text = text;
                    effects.invalidate_layout();
                }
            })
            .expect("equipment-specific readout");
        }));
        let caption = row.finish();
        ui.projections.push(Box::new(move |tree, model| {
            tree.update_widget(&caption, |grid, effects| {
                if grid.selected != (index == model.selected_asset) {
                    grid.selected = index == model.selected_asset;
                    effects.invalidate_paint();
                }
            })
            .expect("asset selection edge");
            tree.update_widget(&square, |square, effects| {
                let warning = index == 1 && model.point(super::model::PointId(4)).is_some_and(|point| point.alarm());
                let running = model.assets[index].running;
                if square.warning != warning || square.running != running {
                    square.warning = warning;
                    square.running = running;
                    effects.invalidate_paint();
                }
            })
            .expect("asset state square");
            tree.update_widget(&title, |button, effects| {
                if button.set_toolbar_chrome(
                    halcyon::core::appearance::ToolbarButtonTone::Neutral,
                    Some(halcyon::core::appearance::ProductSelectionFact {
                        owner:    halcyon::core::appearance::ProductAppearanceOwner(0x4352),
                        selected: index == model.selected_asset,
                    }),
                ) {
                    effects.invalidate_paint();
                }
            })
            .expect("master selected appearance");
        }));
    }

    ui.projections.push(Box::new(move |tree, model| {
        let query = model.asset_search.to_lowercase();
        let visible: Vec<_> = model
            .assets
            .iter()
            .map(|asset| query.is_empty() || asset.tag.to_lowercase().contains(&query) || asset.title.to_lowercase().contains(&query))
            .collect();
        tree.update_widget(&rows, |rows, effects| {
            if *rows.visible.borrow() != visible {
                *rows.visible.borrow_mut() = visible;
                effects.invalidate_layout();
            }
        })
        .expect("retained master filter");
    }));
}
