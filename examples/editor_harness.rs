// EditorHarness — Reference harness for resolver-driven editor widgets.
//
// Proves:
//   - ComboBox is a pure producer.
//   - take_committed() is the only observation mechanism.
//   - No TabularSubstrate, ListView, EditIntent, EditPayload, RowId, ColumnId.
//
// Template for: PropertyEditor, DatePicker, ColorPicker, etc.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::layout::FlexParams;
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::NodeId;
use halcyon::model::default_selection_resolver::DefaultSelectionResolver;
use halcyon::model::selection_resolver::{CommittedValue, OptionId, ResolverHandle};
use halcyon::prelude::*;
use halcyon::widgets::ComboBox;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== EditorHarness ===");
    println!("Reference harness for resolver-driven editor widgets.");
    println!();
    println!("Options: Alpha (1), Beta (2), Gamma (3), Delta (4)");
    println!("Resolver: DefaultSelectionResolver::strict()");
    println!();
    println!("Controls:");
    println!("  Click or Tab to focus ComboBox");
    println!("  Enter/Space to open popup");
    println!("  Up/Down to navigate options");
    println!("  Enter to commit");
    println!("  Escape to close popup without commit");
    println!("  Type text for InputConfirm path");
    println!();
    println!("Close window to exit.");
    println!("========================\n");

    let app = App::new(AppConfig::new("EditorHarness").with_size(400.0, 300.0));
    app.run(EditorHarness::new());
}

/// Minimal screen hosting exactly one ComboBox.
/// Polls take_committed() on each flush cycle.
struct EditorHarness {
    placeholder: Label,
    combo_node_id: Option<NodeId>,
    built: bool,
}

impl EditorHarness {
    fn new() -> Self {
        Self {
            placeholder: Label::new(""),
            combo_node_id: None,
            built: false,
        }
    }
}

impl Screen for EditorHarness {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if self.built {
            return &mut self.placeholder;
        }
        self.built = true;

        // Static option snapshot (RFC-HAL-188A: replace-only)
        let options: &[(OptionId, &str)] = &[
            (OptionId::from_raw(1), "Alpha"),
            (OptionId::from_raw(2), "Beta"),
            (OptionId::from_raw(3), "Gamma"),
            (OptionId::from_raw(4), "Delta"),
        ];

        // Trivial resolver: strict (exact match, no custom values)
        let resolver = ResolverHandle::new(DefaultSelectionResolver::strict());

        // Create ComboBox and feed options
        let mut combo = ComboBox::new(resolver);
        combo.set_options(options);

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
                "Tab to focus | Enter to open | Close window to exit",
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
        // Poll ComboBox via tree access + downcast
        let Some(combo_id) = self.combo_node_id else {
            return;
        };
        let Some(tree) = cx.tree.as_mut() else { return };
        let Some(node) = tree.node_mut(combo_id) else {
            return;
        };
        let Some(combo) = node.widget.as_any_mut().downcast_mut::<ComboBox>() else {
            return;
        };

        if let Some(committed) = combo.take_committed() {
            match &committed {
                CommittedValue::ExistingOption(id) => {
                    println!(
                        "[EditorHarness] Commit: ExistingOption(OptionId({}))",
                        id.raw()
                    );
                }
                CommittedValue::CustomValue(text) => {
                    println!("[EditorHarness] Commit: CustomValue(\"{}\")", text);
                }
            }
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
