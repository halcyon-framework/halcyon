//! Explicit application expansion binding to stock headers and retained content.

use super::{
    commands::{Actions, Command},
    model::{FieldKey, Group, Rule, Shared, Value},
    ui::Ui,
};
use halcyon::{
    core::{
        composition::{mount, widget},
        layout::Alignment,
        widget_tree::{NodeId, WidgetTree},
    },
    widgets::{flex::Flex, retained_slot::RetainedSlot, section_surfaces::DisclosureSectionHeader},
};

/// Bind one actual header to the model's expansion decision. Optional content
/// is an ordinary Flex column behind a retained slot, not a second controller.
pub(super) fn bind(
    tree: &mut WidgetTree,
    parent: NodeId,
    name: &'static str,
    caption: &str,
    group: Group,
    initial: bool,
    with_body: bool,
    shared: &Shared,
    actions: &Actions,
    ui: &mut Ui,
) -> Option<NodeId> {
    let key = FieldKey(name);
    let expanded = {
        let mut model = shared.lock().expect("disclosure model");
        model.register(key, group, Value::Flag(initial), Rule::Flag);
        model.fields[&key].value.flag()
    };
    let root = if with_body {
        let column = mount(tree, parent, widget(Flex::column().with_spacing(0.0).with_align_items(Alignment::Stretch)).capture()).expect("section column");
        tree.resolve_widget(&column).expect("section column identity")
    } else {
        parent
    };
    let model = shared.clone();
    let sender = actions.clone();
    let header = mount(
        tree,
        root,
        widget(DisclosureSectionHeader::new(caption, expanded).with_inline_presentation().on_toggle(move || {
            let expanded = model.lock().expect("disclosure command").fields[&key].value.flag();
            sender(Command::Value(key, Value::Flag(!expanded)));
        }))
        .capture(),
    )
    .expect("ordinary disclosure header");

    let slot = if with_body {
        let model = shared.clone();
        Some(
            mount(
                tree,
                root,
                widget(RetainedSlot::new().with_visibility(move || model.lock().expect("section visibility").fields[&key].value.flag())).capture(),
            )
            .expect("section retained content"),
        )
    } else {
        None
    };
    let body = slot.as_ref().map(|slot| {
        let parent = tree.resolve_widget(slot).expect("section slot identity");
        let body = mount(tree, parent, widget(Flex::column().with_spacing(0.0).with_align_items(Alignment::Stretch)).capture()).expect("section body");
        tree.resolve_widget(&body).expect("section body identity")
    });

    ui.projections.push(Box::new(move |tree, model| {
        let next = model.fields[&key].value.flag();
        let changed = tree
            .update_widget(&header, |header, effects| {
                if header.expanded() == next {
                    return false;
                }

                header.set_expanded(next);
                effects.invalidate_paint();
                true
            })
            .expect("disclosure projection");
        if changed && let Some(slot) = &slot {
            tree.update_widget(slot, |_, effects| effects.invalidate_layout())
                .expect("section visibility projection");
        }
    }));

    body
}
