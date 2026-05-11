// Diagnostic example: isolate SpinBox/Slider/TextField text-shift bugs.
// Pair with [TF-DIAG] eprintln in TextField::paint().

use halcyon::core::app::{App, AppConfig, Screen, ScreenFrameContext};
use halcyon::core::paragraph::TextAlign;
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::*;
use halcyon::widgets::groupbox::GroupBox;
use halcyon::widgets::scroll_area::ScrollArea;
use halcyon::widgets::slider::{Slider, ValueFieldSide};
use halcyon::widgets::spin_box::SpinBox;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let app = App::new(AppConfig::new("TextField Alignment Diag").with_size(500.0, 400.0));
    app.run(TextAlignDiag::new());
}

struct TextAlignDiag {
    placeholder: Label,
    built: bool,
    _unused_node_id: Option<NodeId>,
}

impl TextAlignDiag {
    fn new() -> Self {
        Self {
            placeholder: Label::new(""),
            built: false,
            _unused_node_id: None,
        }
    }
}

impl Screen for TextAlignDiag {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if self.built {
            return &mut self.placeholder;
        }
        self.built = true;

        let root = cx.mount_child(Box::new(Flex::column().with_spacing(8.0)));

        // Row 1: TextField (Left, default)
        cx.tree.add_child(
            root,
            Box::new(Label::new("TextField (Left, default)")),
            None,
            0,
        );
        cx.tree.add_child(
            root,
            Box::new(TextField::new().with_placeholder("Type here...")),
            None,
            1,
        );

        // Row 2: TextField (Center)
        cx.tree
            .add_child(root, Box::new(Label::new("TextField (Center)")), None, 2);
        cx.tree.add_child(
            root,
            Box::new(
                TextField::new()
                    .with_text_align(TextAlign::Center)
                    .with_placeholder("Centered..."),
            ),
            None,
            3,
        );

        // Row 3: SpinBox (min=0, max=99999)
        cx.tree.add_child(
            root,
            Box::new(Label::new("SpinBox (min=0, max=99999)")),
            None,
            4,
        );
        let sb = SpinBox::new()
            .with_min(0)
            .with_max(99999)
            .with_value(8080)
            .with_label("Port");
        cx.tree.add_child(root, Box::new(sb), None, 5);

        // Row 4: Slider + value (Left)  — default value_field_side (Right)
        cx.tree
            .add_child(root, Box::new(Label::new("Slider + value (Left)")), None, 6);
        let sl_default = Slider::new(0.0, 100.0)
            .with_value(42.0)
            .with_value_display();
        cx.tree.add_child(root, Box::new(sl_default), None, 7);

        // Row 5: Slider + value (Left side)
        cx.tree.add_child(
            root,
            Box::new(Label::new("Slider + value (Left side)")),
            None,
            8,
        );
        let sl_left = Slider::new(0.0, 100.0)
            .with_value(42.0)
            .with_value_display()
            .with_value_field_side(ValueFieldSide::Left);
        cx.tree.add_child(root, Box::new(sl_left), None, 9);

        // Horizontal divider between flat (control) and nested test groups.
        cx.tree
            .add_child(root, Box::new(Divider::horizontal()), None, 10);

        // ─── Section: Nested (GroupBox → Flex column) ──────────────────────
        let gb1 = cx.tree.add_child(
            root,
            Box::new(GroupBox::new(NodeId(0), "Nested (GroupBox → Flex column)")),
            None,
            11,
        );
        let gb1_col = cx
            .tree
            .add_child(gb1, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            gb1,
            GroupBox::new(gb1_col, "Nested (GroupBox → Flex column)")
        );

        cx.tree
            .add_child(gb1_col, Box::new(Label::new("SpinBox (nested)")), None, 0);
        let sb_nested = SpinBox::new()
            .with_min(0)
            .with_max(99999)
            .with_value(8080)
            .with_label("Port");
        cx.tree.add_child(gb1_col, Box::new(sb_nested), None, 1);

        cx.tree.add_child(
            gb1_col,
            Box::new(Label::new("Slider + value (nested)")),
            None,
            2,
        );
        let sl_nested = Slider::new(0.0, 100.0)
            .with_value(42.0)
            .with_value_display();
        cx.tree.add_child(gb1_col, Box::new(sl_nested), None, 3);

        cx.tree.add_child(
            gb1_col,
            Box::new(Label::new("TextField Center (nested)")),
            None,
            4,
        );
        cx.tree.add_child(
            gb1_col,
            Box::new(
                TextField::new()
                    .with_text_align(TextAlign::Center)
                    .with_placeholder("Centered nested..."),
            ),
            None,
            5,
        );

        // ─── Section: Inside ScrollArea ─────────────────────────────────────
        let scroll = cx.tree.add_child(
            root,
            Box::new(ScrollArea::new(NodeId(0)).with_viewport_size(460.0, 120.0)),
            None,
            12,
        );
        let gb2 = cx.tree.add_child(
            scroll,
            Box::new(GroupBox::new(NodeId(0), "Inside ScrollArea")),
            None,
            0,
        );
        let gb2_col = cx
            .tree
            .add_child(gb2, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(cx.tree, gb2, GroupBox::new(gb2_col, "Inside ScrollArea"));
        halcyon::replace_widget!(
            cx.tree,
            scroll,
            ScrollArea::new(gb2).with_viewport_size(460.0, 120.0)
        );

        cx.tree
            .add_child(gb2_col, Box::new(Label::new("SpinBox (nested)")), None, 0);
        let sb_scroll = SpinBox::new()
            .with_min(0)
            .with_max(99999)
            .with_value(8080)
            .with_label("Port");
        cx.tree.add_child(gb2_col, Box::new(sb_scroll), None, 1);

        cx.tree.add_child(
            gb2_col,
            Box::new(Label::new("Slider + value (nested)")),
            None,
            2,
        );
        let sl_scroll = Slider::new(0.0, 100.0)
            .with_value(42.0)
            .with_value_display();
        cx.tree.add_child(gb2_col, Box::new(sl_scroll), None, 3);

        cx.tree.add_child(
            gb2_col,
            Box::new(Label::new("TextField Center (nested)")),
            None,
            4,
        );
        cx.tree.add_child(
            gb2_col,
            Box::new(
                TextField::new()
                    .with_text_align(TextAlign::Center)
                    .with_placeholder("Centered nested..."),
            ),
            None,
            5,
        );

        &mut self.placeholder
    }

    fn mark_rebuild(&mut self) {
        self.built = false;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        !self.built
    }
}
