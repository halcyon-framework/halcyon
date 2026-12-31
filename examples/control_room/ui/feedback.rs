//! Ordinary shared flow compositions; the controls retain their real owners.

use super::*;
use halcyon::{
    core::{
        composition::{Children, flex, mount, widget},
        layout::{Alignment, Justification},
    },
    widgets::flex::{Flex, MessageBandStyle},
};

pub(in super::super) fn message_band<C: Children>(grid: &mut GridBuilder<'_>, bounds: RectF, style: MessageBandStyle, children: C) -> C::Output {
    let parent = grid.reserve(bounds, Fit::Fill);
    mount_message_band(grid.tree, parent, style, children)
}

pub(in super::super) fn mount_message_band<C: Children>(
    tree: &mut WidgetTree,
    parent: halcyon::core::widget_tree::NodeId,
    style: MessageBandStyle,
    children: C,
) -> C::Output {
    mount(tree, parent, flex(Flex::row().with_message_band(style), children)).expect("ordinary message band")
}

pub(in super::super) fn trailing_label(grid: &mut GridBuilder<'_>, bounds: RectF, label: Label) -> WidgetHandle<Label> {
    let parent = grid.reserve(bounds, Fit::Fill);
    mount(grid.tree, parent, flex(Flex::row().with_align_items(Alignment::Center).with_justify_content(Justification::End), (widget(label).capture(),)))
        .expect("ordinary trailing label")
        .0
}
