// EditorBridge Demo — End-to-end wiring proof.
//
// Proves:
//   User input → ComboBox → take_committed() → EditorBridge → EditIntent::RequestCommitEdit
//
// No ListView, TreeView, TabularSubstrate, adapters, data mutation, or persistence.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::layout::FlexParams;
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::NodeId;
use halcyon::editing::EditorBridge;
use halcyon::model::default_selection_resolver::DefaultSelectionResolver;
use halcyon::model::selection_resolver::{OptionId, ResolverHandle};
use halcyon::prelude::*;
use halcyon::widgets::combo_box::ComboBox;
use halcyon::widgets::tabular_view::{ColumnId, RowId};

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== EditorBridge Demo ===");
    println!("End-to-end: ComboBox -> EditorBridge -> EditIntent");
    println!();
    println!("Options: Alpha (1), Beta (2), Gamma (3)");
    println!("Resolver: DefaultSelectionResolver::strict()");
    println!();
    println!("Controls:");
    println!("  Click or Tab to focus ComboBox");
    println!("  Enter/Space/Down to open popup");
    println!("  Up/Down to navigate options");
    println!("  Enter to commit (prints EditIntent)");
    println!("  Click option to commit (prints EditIntent)");
    println!("  Escape to cancel (no EditIntent)");
    println!("  Tab away to cancel via blur (no EditIntent)");
    println!();
    println!("Close window to exit.");
    println!("========================\n");

    let app = App::new(AppConfig::new("EditorBridge Demo").with_size(400.0, 300.0));
    app.run(EditorBridgeDemo::new());
}

struct EditorBridgeDemo {
    row_id: RowId,
    column_id: ColumnId,
    combo_node_id: Option<NodeId>,
    placeholder: Label,
    built: bool,
}

impl EditorBridgeDemo {
    fn new() -> Self {
        Self {
            row_id: RowId::new(),
            column_id: ColumnId::new(),
            combo_node_id: None,
            placeholder: Label::new(""),
            built: false,
        }
    }
}

impl Screen for EditorBridgeDemo {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if self.built {
            return &mut self.placeholder;
        }
        self.built = true;

        let options: &[(OptionId, &str)] = &[
            (OptionId::from_raw(1), "Alpha"),
            (OptionId::from_raw(2), "Beta"),
            (OptionId::from_raw(3), "Gamma"),
        ];

        let resolver = ResolverHandle::new(DefaultSelectionResolver::strict());
        let mut combo = ComboBox::new(resolver);
        combo.set_options(options);
        combo.set_type_to_search(true);

        // Widget tree:
        // Root (Flex column)
        //   ├─ Spacer (top)
        //   ├─ Row (horizontal centering)
        //   │   ├─ Spacer (left margin)
        //   │   ├─ ComboBox (flexible fill)
        //   │   └─ Spacer (right margin)
        //   ├─ Label (instructions)
        //   └─ Spacer (bottom)
        let root = cx.mount_child(Box::new(Flex::column().with_spacing(16.0)));

        let top = cx
            .tree
            .add_child(root, Box::new(FlexSpacer::new()), None, 0);
        cx.tree.set_flex(top, FlexParams::flexible(1.0));

        let row = cx
            .tree
            .add_child(root, Box::new(Flex::row().with_spacing(0.0)), None, 1);
        cx.tree
            .add_child(row, Box::new(FixedSpacer::horizontal(32.0)), None, 0);

        let combo_id = cx.tree.add_child(row, Box::new(combo), None, 1);
        cx.tree.set_flex(combo_id, FlexParams::flexible(1.0));
        self.combo_node_id = Some(combo_id);

        cx.tree
            .add_child(row, Box::new(FixedSpacer::horizontal(32.0)), None, 2);

        cx.tree.add_child(
            root,
            Box::new(Label::new(
                "Tab to focus | Enter to open | Escape to cancel",
            )),
            None,
            2,
        );

        let bottom = cx
            .tree
            .add_child(root, Box::new(FlexSpacer::new()), None, 3);
        cx.tree.set_flex(bottom, FlexParams::flexible(1.0));

        &mut self.placeholder
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(combo_id) = self.combo_node_id else {
            return;
        };
        let Some(tree) = cx.tree.as_mut() else { return };

        // Take ComboBox out of tree → wrap in EditorBridge → poll → restore
        let Some(node) = tree.node_mut(combo_id) else {
            return;
        };
        let widget = std::mem::replace(&mut node.widget, Box::new(Label::new("")));

        let mut bridge = EditorBridge::new(self.row_id, self.column_id, widget);
        let intent = bridge.poll();
        let widget = bridge.into_editor();

        tree.replace_widget_only(combo_id, widget);

        if let Some(intent) = intent {
            println!("[editor_bridge_demo] {:?}", intent);
        }
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {
        self.built = false;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        if !self.built { true } else { false }
    }
}
