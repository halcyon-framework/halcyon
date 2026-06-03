// Showcase — Workbench tab: dense batch-processing / configuration console.
//
// SCAFFOLD SHELL ONLY. Establishes the region skeleton:
//   command bar  ->  SplitPane(Navigator | Workspace)  ->  console status strip
// Region interiors (source tree, presets, pipeline table, transform-panel
// wall, inspector) are filled by subsequent tasks. Placeholders mark each region.

use halcyon::core::app::ScreenFrameContext;
use halcyon::core::layout::FlexParams;
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::*;
use halcyon::widgets::divider::Divider;
use halcyon::widgets::split_pane::SplitPane;

use super::*;

impl ShowcaseScreen {
    pub(super) fn build_workbench(&mut self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        // Outer column fills the tab content area. Fixed layout (no outer
        // ScrollArea) so the SplitPane gets a bounded height from above.
        let outer = cx
            .tree
            .add_child(parent, Box::new(Flex::column().with_spacing(0.0)), None, 0);
        cx.tree.set_flex(outer, FlexParams::flexible(1.0));

        // -- Command bar (slot 0) — natural height ------------------
        let cmd_bar = cx.tree.add_child(
            outer,
            Box::new(
                Flex::row()
                    .with_spacing(8.0)
                    .with_padding(EdgeInsets::all(8.0)),
            ),
            None,
            0,
        );
        for (i, &label) in ["File", "Edit", "View", "Process", "Help"].iter().enumerate() {
            let b = cx.tree.add_child(
                cmd_bar,
                Box::new(Button::new(NodeId(0)).with_padding(6.0)),
                None,
                i as i16,
            );
            let lbl = cx.tree.add_child(b, Box::new(Label::new(label)), None, 0);
            halcyon::replace_widget!(
                cx.tree,
                b,
                Button::new(lbl).with_padding(6.0).on_click(|| {})
            );
        }
        let cmd_spacer = cx
            .tree
            .add_child(cmd_bar, Box::new(FlexSpacer::new()), None, 5);
        cx.tree.set_flex(cmd_spacer, FlexParams::flexible(1.0));
        cx.tree.add_child(
            cmd_bar,
            Box::new(Label::new("Profile: Default").with_size(11.0)),
            None,
            6,
        );

        cx.tree
            .add_child(outer, Box::new(Divider::horizontal()), None, 1);

        // -- Main area (slot 2) — SplitPane: Navigator | Workspace --
        let main_split = cx.tree.add_child(
            outer,
            Box::new(
                SplitPane::horizontal(NodeId(0), NodeId(0))
                    .initial_ratio(0.20)
                    .leading_min(180.0)
                    .trailing_min(360.0),
            ),
            None,
            2,
        );
        cx.tree.set_flex(main_split, FlexParams::flexible(1.0));

        // Left region placeholder.
        let nav_region = cx.tree.add_child(
            main_split,
            Box::new(Flex::column().with_padding(EdgeInsets::all(8.0))),
            None,
            0,
        );
        cx.tree.add_child(
            nav_region,
            Box::new(Label::new("Navigator — source tree + presets")),
            None,
            0,
        );

        // Right region placeholder.
        let work_region = cx.tree.add_child(
            main_split,
            Box::new(Flex::column().with_padding(EdgeInsets::all(8.0))),
            None,
            1,
        );
        cx.tree.add_child(
            work_region,
            Box::new(Label::new(
                "Workspace — pipeline table + transform panels + inspector",
            )),
            None,
            0,
        );

        // Bind the real child node ids into the split.
        halcyon::replace_widget!(
            cx.tree,
            main_split,
            SplitPane::horizontal(nav_region, work_region)
                .initial_ratio(0.20)
                .leading_min(180.0)
                .trailing_min(360.0)
        );

        cx.tree
            .add_child(outer, Box::new(Divider::horizontal()), None, 3);

        // -- Console status strip (slot 4) — natural height --------
        let status = cx.tree.add_child(
            outer,
            Box::new(
                Flex::row()
                    .with_spacing(16.0)
                    .with_padding(EdgeInsets::all(6.0)),
            ),
            None,
            4,
        );
        cx.tree
            .add_child(status, Box::new(Label::new("0 objects")), None, 0);
        cx.tree
            .add_child(status, Box::new(Label::new("\u{2502}")), None, 1);
        cx.tree
            .add_child(status, Box::new(Label::new("Ready")), None, 2);
        let status_spacer = cx
            .tree
            .add_child(status, Box::new(FlexSpacer::new()), None, 3);
        cx.tree.set_flex(status_spacer, FlexParams::flexible(1.0));
    }
}
