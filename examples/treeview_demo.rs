// =============================================================================
// TreeView Demo (RFC-HAL-259)
// =============================================================================
//
// Demonstrates TreeView widget driven by HierarchicalTabularSubstrate.
//
// Proves:
// 1. Expand/collapse works on click (tree control zone hit-test)
// 2. Indentation is visible (depth-based horizontal offset)
// 3. Guide lines are drawn (continuation, elbow, stem)
// 4. Scrolling works (mouse wheel)
//
// Tree structure:
//   Root 0
//     ├─ Child 1
//     │   ├─ Grandchild 3
//     │   └─ Grandchild 4
//     ├─ Child 2
//     │   └─ Grandchild 5
//     │       └─ Great-grandchild 8
//     └─ Child 6
//         ├─ Grandchild 7
//         └─ Grandchild 9
//
// =============================================================================

use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::FlexParams;
use halcyon::core::widget::Widget;
use halcyon::engines::hierarchical::NodeMeta;
use halcyon::prelude::*;
use halcyon::widgets::flex::Flex;
use halcyon::widgets::label::Label;
use halcyon::widgets::tabular_view::column::{Column, ColumnModel};
use halcyon::widgets::tree_view::TreeView;

const WINDOW_WIDTH: f32 = 600.0;
const WINDOW_HEIGHT: f32 = 500.0;

/// Build a sample tree with 10 nodes.
fn build_sample_tree() -> Vec<NodeMeta> {
    vec![
        // 0: Root (depth 0, no parent, has children)
        NodeMeta {
            parent_index: None,
            depth: 0,
            has_children: true,
        },
        // 1: Child of 0 (depth 1, has children)
        NodeMeta {
            parent_index: Some(0),
            depth: 1,
            has_children: true,
        },
        // 2: Child of 0 (depth 1, has children)
        NodeMeta {
            parent_index: Some(0),
            depth: 1,
            has_children: true,
        },
        // 3: Grandchild of 1 (depth 2, leaf)
        NodeMeta {
            parent_index: Some(1),
            depth: 2,
            has_children: false,
        },
        // 4: Grandchild of 1 (depth 2, leaf)
        NodeMeta {
            parent_index: Some(1),
            depth: 2,
            has_children: false,
        },
        // 5: Grandchild of 2 (depth 2, has children)
        NodeMeta {
            parent_index: Some(2),
            depth: 2,
            has_children: true,
        },
        // 6: Child of 0 (depth 1, has children)
        NodeMeta {
            parent_index: Some(0),
            depth: 1,
            has_children: true,
        },
        // 7: Grandchild of 6 (depth 2, leaf)
        NodeMeta {
            parent_index: Some(6),
            depth: 2,
            has_children: false,
        },
        // 8: Great-grandchild of 5 (depth 3, leaf)
        NodeMeta {
            parent_index: Some(5),
            depth: 3,
            has_children: false,
        },
        // 9: Grandchild of 6 (depth 2, leaf)
        NodeMeta {
            parent_index: Some(6),
            depth: 2,
            has_children: false,
        },
    ]
}

struct TreeViewDemoScreen {
    placeholder: Label,
    built: bool,
}

impl TreeViewDemoScreen {
    fn new() -> Self {
        Self {
            placeholder: Label::new(""),
            built: false,
        }
    }
}

impl Screen for TreeViewDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if self.built {
            return &mut self.placeholder;
        }
        self.built = true;

        // Create TreeView.
        let mut tree_view = TreeView::new();

        // Set tree data.
        tree_view.set_tree_data(build_sample_tree());

        // Set a single column for geometry resolution.
        let mut col_model = ColumnModel::new();
        col_model.push(Column::new(WINDOW_WIDTH));
        tree_view.set_columns(col_model);

        // Build widget tree: Root (Flex) → TreeView (flexible).
        let tree_root = cx.tree.root.expect("Tree must have root");
        let root = cx
            .tree
            .add_child(tree_root, Box::new(Flex::column()), None, 0);
        let tree_view_id = cx.tree.add_child(root, Box::new(tree_view), None, 0);
        cx.tree.set_flex(tree_view_id, FlexParams::flexible(1.0));

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {
        println!("=== TreeView Demo (RFC-HAL-259) ===");
        println!();
        println!("Tree structure: 10 nodes, 4 depth levels");
        println!("All parent nodes start expanded.");
        println!();
        println!("Controls:");
        println!("  - Click disclosure indicator (left zone): expand/collapse");
        println!("  - Mouse wheel: scroll vertically");
        println!();
        println!("Visual verification:");
        println!("  [ ] Root node visible at depth 0");
        println!("  [ ] Children indented at depth 1");
        println!("  [ ] Grandchildren indented at depth 2");
        println!("  [ ] Guide lines connect parents to children");
        println!("  [ ] Disclosure indicators show expanded (▼) / collapsed (▶)");
        println!("  [ ] Clicking disclosure toggles subtree visibility");
        println!();
        println!("Close window to exit.");
        println!("===================================");
    }

    fn mark_rebuild(&mut self) {}

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let app = App::new(
        AppConfig::new("TreeView Demo (RFC-HAL-259)").with_size(WINDOW_WIDTH, WINDOW_HEIGHT),
    );
    app.run(TreeViewDemoScreen::new());
}
