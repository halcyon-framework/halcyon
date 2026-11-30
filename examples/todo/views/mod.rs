use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::{NodeId, WidgetTree};
use halcyon::prelude::Label;
use halcyon::widgets::scroll_area::ScrollArea;

pub(crate) mod inspector;
pub(crate) mod projects;
pub(crate) mod tasks;

fn mount_scroll(
    tree: &mut WidgetTree,
    parent: NodeId,
    scroll: ScrollArea,
    content: Box<dyn Widget>,
) -> NodeId {
    let scroll = tree.add_child(parent, Box::new(scroll), None, 0);
    let body = tree.add_child(scroll, content, None, 0);
    mounted_mut::<ScrollArea>(tree, scroll).wire_content(body);
    body
}

pub(crate) fn mounted_mut<W: 'static>(tree: &mut WidgetTree, id: NodeId) -> &mut W {
    tree.node_mut(id)
        .expect("live Task Planner node")
        .widget_mut()
        .as_any_mut()
        .downcast_mut::<W>()
        .expect("Task Planner widget type")
}

pub(crate) fn set_label(tree: &mut WidgetTree, id: NodeId, text: String) {
    let label = mounted_mut::<Label>(tree, id);
    if label.text != text {
        label.set_text(text);
        tree.mark_layout_dirty(id);
    }
}
