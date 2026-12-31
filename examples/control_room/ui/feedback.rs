//! Ordinary shared flow compositions; the controls retain their real owners.

use super::*;
use halcyon::{
    core::composition::{Children, flex, mount},
    widgets::flex::{Flex, MessageBandStyle},
};

pub(in super::super) fn message_band<C: Children>(tree: &mut WidgetTree, parent: NodeId, style: MessageBandStyle, children: C) -> C::Output {
    mount(tree, parent, flex(Flex::row().with_message_band(style), children).with_flex(FlexParams::fixed(32.0))).expect("ordinary message band")
}

pub(in super::super) fn mount_message_band<C: Children>(
    tree: &mut WidgetTree,
    parent: halcyon::core::widget_tree::NodeId,
    style: MessageBandStyle,
    children: C,
) -> C::Output {
    mount(tree, parent, flex(Flex::row().with_message_band(style), children)).expect("ordinary message band")
}
