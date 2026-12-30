//! Application content visibility paired with the ordinary disclosure header.

use super::{
    commands::{Actions, Command},
    model::{FieldKey, Group, Rule, Shared, Value},
    ui::Ui,
};
use halcyon::{
    core::{
        composition::{button, mount, widget},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetTree},
    },
    utils::id::WidgetInternalId,
    widgets::{SectionBandHeader, flex::Flex},
};
use std::{cell::Cell, rc::Rc};

struct FoldHeader {
    id:      WidgetInternalId,
    open:    Rc<Cell<bool>>,
    caption: SectionBandHeader,
    marks:   [halcyon::core::icon::IconDefinition; 2],
}

impl FoldHeader {
    fn new(caption: &str, open: Rc<Cell<bool>>) -> Self {
        let marks = [[(5.0, 3.0), (12.0, 8.0), (5.0, 13.0)], [(3.0, 5.0), (13.0, 5.0), (8.0, 12.0)]];
        Self {
            id: WidgetInternalId::new(),
            open,
            caption: SectionBandHeader::new(caption),
            marks: std::array::from_fn(|i| {
                halcyon::core::icon_builder::IconBuilder::new(16.0).polygon(&marks[i]).build(
                    halcyon::core::icon::IconId(21310 + i as u32),
                    "control-room-disclosure",
                    halcyon::core::icon::IconRole::Action,
                    halcyon::core::icon::IconRenderMode::Fill,
                )
            }),
        }
    }
}

/// A normal disclosure Button; its enclosing row owner decides body visibility.
pub(super) fn mount_heading(tree: &mut WidgetTree, parent: NodeId, key: &'static str, caption: &str, model: &Shared, actions: &Actions, ui: &mut Ui) {
    let key = FieldKey(key);
    model
        .lock()
        .expect("inspector section state")
        .register(key, Group::Session, Value::Flag(true), Rule::Flag);
    let open = Rc::new(Cell::new(model.lock().expect("inspector section state").fields[&key].value.flag()));
    let value = open.clone();
    let sender = actions.clone();
    let caption = mount(
        tree,
        parent,
        button(widget(FoldHeader::new(caption, open.clone())).capture()).on_click(move || sender(Command::Value(key, Value::Flag(!value.get())))),
    )
    .expect("ordinary inspector disclosure");
    let node = tree.resolve_widget(&caption).expect("inspector heading identity");
    let button = tree
        .widget_handle::<halcyon::widgets::button::Button>(tree.parent(node).expect("inspector heading Button"))
        .expect("inspector heading type");
    tree.update_widget(&button, |button, effects| {
        button.padding = Some(halcyon::core::layout::Padding::all(0.0));
        button.set_toolbar_chrome(halcyon::core::appearance::ToolbarButtonTone::Neutral, None);
        effects.invalidate_layout();
    })
    .expect("inspector heading allocation");
    ui.projections.push(Box::new(move |tree, model| {
        let next = model.fields[&key].value.flag();
        if open.replace(next) != next {
            tree.update_widget(&caption, |_, effects| effects.invalidate_paint())
                .expect("oriented inspector disclosure");
        }
    }));
}

impl WidgetDowncast for FoldHeader {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for FoldHeader {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let size = constraints.constrain(Size::new(constraints.max_width, 24.0));
        self.caption
            .layout(cx, Constraints::tight(Size::new((size.width - 24.0).max(0.0), size.height)), &[]);
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }

        cx.scene.push_rect(rect, cx.theme.colors.surfaces.level2, 0, None);
        self.caption
            .paint(cx, RectF::new(rect.x + 24.0, rect.y, (rect.width - 24.0).max(0.0), rect.height), &[]);
        cx.scene
            .push_icon(&self.marks[usize::from(self.open.get())], rect.x + 8.0, rect.center().y - 6.0, 12.0, cx.theme.colors.typography.secondary, 2);
    }
}

struct Fold {
    id:   WidgetInternalId,
    open: Rc<Cell<bool>>,
    size: Size,
}

impl WidgetDowncast for Fold {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Fold {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        assert_eq!(children.len(), 2, "disclosure header and retained body");
        if constraints.max_width <= 0.0 || constraints.max_height <= 0.0 {
            for &child in children {
                cx.layout_child(child, Constraints::tight(Size::zero()));
                cx.set_child_rect(child, RectF::new(0.0, 0.0, 0.0, 0.0));
            }

            self.size = Size::zero();
            return LayoutResult::fit(self.size);
        }

        let width = constraints.max_width;
        cx.layout_child(children[0], Constraints::tight(Size::new(width, 24.0)));
        cx.set_child_rect(children[0], RectF::new(0.0, 0.0, width, 24.0));
        let body = if self.open.get() {
            cx.layout_child(children[1], Constraints::new(width, width, 0.0, f32::INFINITY))
        } else {
            cx.layout_child(children[1], Constraints::tight(Size::zero()));
            Size::zero()
        };
        cx.set_child_rect(children[1], RectF::new(0.0, if self.open.get() { 24.0 } else { 0.0 }, body.width, body.height));
        self.size = constraints.constrain(Size::new(width, 24.0 + body.height));
        LayoutResult::fit(self.size)
    }

    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
    fn clip_bounds(&self) -> Option<RectF> {
        Some(RectF::new(0.0, 0.0, self.size.width, self.size.height))
    }

    fn debug_type_name(&self) -> &'static str {
        "ControlRoomRetainedSection"
    }
}

pub(super) fn mount_section(
    tree: &mut WidgetTree,
    parent: NodeId,
    key: &'static str,
    caption: &str,
    expanded: bool,
    model: &Shared,
    actions: &Actions,
    ui: &mut Ui,
) -> NodeId {
    let key = FieldKey(key);
    model
        .lock()
        .expect("section state")
        .register(key, Group::Session, Value::Flag(expanded), Rule::Flag);
    let open = Rc::new(Cell::new(model.lock().expect("section state").fields[&key].value.flag()));
    let root = mount(
        tree,
        parent,
        widget(Fold {
            id:   WidgetInternalId::new(),
            open: open.clone(),
            size: Size::zero(),
        })
        .capture(),
    )
    .expect("retained section");
    let root_node = tree.resolve_widget(&root).expect("section identity");
    let value = open.clone();
    let sender = actions.clone();
    let header = mount(
        tree,
        root_node,
        button(widget(FoldHeader::new(caption, open.clone())).capture()).on_click(move || sender(Command::Value(key, Value::Flag(!value.get())))),
    )
    .expect("ordinary disclosure header");
    let header_node = tree.resolve_widget(&header).expect("section caption identity");
    let button = tree
        .widget_handle::<halcyon::widgets::button::Button>(tree.parent(header_node).expect("section Button owner"))
        .expect("section Button");
    tree.update_widget(&button, |button, effects| {
        button.padding = Some(halcyon::core::layout::Padding::all(0.0));
        button.set_toolbar_chrome(halcyon::core::appearance::ToolbarButtonTone::Neutral, None);
        effects.invalidate_layout();
    })
    .expect("section allocation");
    let visible = open.clone();
    let slot =
        mount(tree, root_node, widget(super::layout::Slot::new().with_focus_visibility(move || visible.get())).capture()).expect("retained section visibility");
    let slot = tree.resolve_widget(&slot).expect("section body slot");
    let body = mount(tree, slot, widget(Flex::column()).capture()).expect("retained section body");
    let body_node = tree.resolve_widget(&body).expect("section content identity");
    ui.projections.push(Box::new(move |tree, model| {
        let expanded = model.fields[&key].value.flag();
        if open.get() == expanded {
            return;
        }

        open.set(expanded);
        tree.update_widget(&header, |_, effects| {
            effects.invalidate_paint();
        })
        .expect("disclosure projection");
        tree.update_widget(&root, |_, effects| effects.invalidate_layout())
            .expect("content visibility projection");
    }));
    body_node
}
