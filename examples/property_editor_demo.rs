// =============================================================================
// PropertyEditor Demo (SPEC-HAL-260 Phase 1)
// =============================================================================
//
// Settings panel with 4 grouped sections + a root-level read-only entry.
// Phase 1 — display only. No editing yet.
// =============================================================================

use std::cell::RefCell;
use std::rc::Rc;

use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::FlexParams;
use halcyon::core::paint::Color;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::widgets::flex::Flex;
use halcyon::widgets::label::Label;
use halcyon::widgets::property_editor::{
    PropertyDataSource, PropertyEditor, PropertyNode, PropertyValue,
};
use halcyon::widgets::scroll_area::ScrollArea;

const WINDOW_WIDTH: f32 = 600.0;
const WINDOW_HEIGHT: f32 = 600.0;

struct SettingsSource {
    nodes: Vec<PropertyNode>,
}

impl SettingsSource {
    fn new() -> Self {
        let mut nodes: Vec<PropertyNode> = Vec::new();
        let mut next_id: u64 = 1;
        let mut alloc = || {
            let id = next_id;
            next_id += 1;
            id
        };

        // ---- Group: General ----
        let general_id = alloc();
        nodes.push(PropertyNode {
            node_id: general_id,
            label: "General".into(),
            value: PropertyValue::Section,
            editable: false,
            parent_id: None,
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Application Name".into(),
            value: PropertyValue::String("Halcyon Editor".into()),
            editable: true,
            parent_id: Some(general_id),
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Auto-save".into(),
            value: PropertyValue::Bool(true),
            editable: true,
            parent_id: Some(general_id),
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Auto-save Interval".into(),
            value: PropertyValue::Integer(300),
            editable: true,
            parent_id: Some(general_id),
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Language".into(),
            value: PropertyValue::Choice {
                selected: 0,
                options: vec!["English".into(), "Latvian".into(), "Russian".into()],
            },
            editable: true,
            parent_id: Some(general_id),
        });

        // ---- Group: Appearance ----
        let appearance_id = alloc();
        nodes.push(PropertyNode {
            node_id: appearance_id,
            label: "Appearance".into(),
            value: PropertyValue::Section,
            editable: false,
            parent_id: None,
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Theme".into(),
            value: PropertyValue::Choice {
                selected: 1,
                options: vec!["Light".into(), "Dark".into(), "System".into()],
            },
            editable: true,
            parent_id: Some(appearance_id),
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Font Size".into(),
            value: PropertyValue::Float(14.0),
            editable: true,
            parent_id: Some(appearance_id),
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Accent Color".into(),
            value: PropertyValue::Color(Color::from_hex(0x4888C8)),
            editable: true,
            parent_id: Some(appearance_id),
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Corner Radius".into(),
            value: PropertyValue::Float(2.0),
            editable: true,
            parent_id: Some(appearance_id),
        });

        // ---- Group: Keybindings ----
        let keybinds_id = alloc();
        nodes.push(PropertyNode {
            node_id: keybinds_id,
            label: "Keybindings".into(),
            value: PropertyValue::Section,
            editable: false,
            parent_id: None,
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Save".into(),
            value: PropertyValue::KeyBinding("Ctrl+S".into()),
            editable: true,
            parent_id: Some(keybinds_id),
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Undo".into(),
            value: PropertyValue::KeyBinding("Ctrl+Z".into()),
            editable: true,
            parent_id: Some(keybinds_id),
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Find".into(),
            value: PropertyValue::KeyBinding("Ctrl+F".into()),
            editable: true,
            parent_id: Some(keybinds_id),
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Build Project".into(),
            value: PropertyValue::KeyBinding("F5".into()),
            editable: true,
            parent_id: Some(keybinds_id),
        });

        // ---- Group: Network ----
        let network_id = alloc();
        nodes.push(PropertyNode {
            node_id: network_id,
            label: "Network".into(),
            value: PropertyValue::Section,
            editable: false,
            parent_id: None,
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Proxy Host".into(),
            value: PropertyValue::String("proxy.example.com".into()),
            editable: true,
            parent_id: Some(network_id),
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Proxy Port".into(),
            value: PropertyValue::Integer(8080),
            editable: true,
            parent_id: Some(network_id),
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Use SSL".into(),
            value: PropertyValue::Bool(true),
            editable: true,
            parent_id: Some(network_id),
        });
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Connection Timeout".into(),
            value: PropertyValue::Integer(30),
            editable: true,
            parent_id: Some(network_id),
        });

        // ---- Root-level read-only ----
        nodes.push(PropertyNode {
            node_id: alloc(),
            label: "Version".into(),
            value: PropertyValue::ReadOnly("0.7.0-alpha".into()),
            editable: false,
            parent_id: None,
        });

        Self { nodes }
    }
}

impl PropertyDataSource for SettingsSource {
    fn properties(&self) -> Vec<PropertyNode> {
        self.nodes
            .iter()
            .map(|n| PropertyNode {
                node_id: n.node_id,
                label: n.label.clone(),
                value: n.value.clone(),
                editable: n.editable,
                parent_id: n.parent_id,
            })
            .collect()
    }

    fn revision(&self) -> u64 {
        1
    }

    fn commit(&mut self, _node_id: u64, _value: PropertyValue) -> bool {
        true
    }
}

struct PropertyEditorDemoScreen {
    placeholder: Label,
    built: bool,
}

impl PropertyEditorDemoScreen {
    fn new() -> Self {
        Self {
            placeholder: Label::new(""),
            built: false,
        }
    }
}

impl Screen for PropertyEditorDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if self.built {
            return &mut self.placeholder;
        }
        self.built = true;

        let source: Rc<RefCell<dyn PropertyDataSource>> =
            Rc::new(RefCell::new(SettingsSource::new()));

        let mut editor = PropertyEditor::new();
        editor.set_data_source(source.clone());
        editor.set_on_property_changed(|node_id, value| {
            eprintln!(
                "[PropertyEditor] commit: node_id={}, value={:?}",
                node_id, value
            );
        });
        let body_widget = editor.create_body_widget();

        // Build widget tree:
        // Root (Flex column)
        //   └─ PropertyEditor (flexible, fills remaining space)
        //        └─ ScrollArea (scroll state, scrollbars, clipping)
        //             └─ PropertyEditorBody (row content)
        let tree_root = cx.tree.root.expect("Tree must have root");
        let root = cx
            .tree
            .add_child(tree_root, Box::new(Flex::column()), None, 0);

        let editor_id = cx.tree.add_child(root, Box::new(editor), None, 0);
        cx.tree.set_flex(editor_id, FlexParams::flexible(1.0));

        let scroll_area = ScrollArea::new_unwired();
        let scroll_area_id = cx
            .tree
            .add_child(editor_id, Box::new(scroll_area), None, 0);

        let body_id = cx
            .tree
            .add_child(scroll_area_id, Box::new(body_widget), None, 0);

        if let Some(node) = cx.tree.node_mut(scroll_area_id) {
            if let Some(scroll_area_widget) = node.widget.as_any_mut().downcast_mut::<ScrollArea>()
            {
                scroll_area_widget.wire_content(body_id);
            }
        }

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {
        println!("=== PropertyEditor Demo (SPEC-HAL-260 Phase 1) ===");
        println!();
        println!("Verification:");
        println!("  [ ] Two columns: Name | Value");
        println!("  [ ] Resizable separator between columns");
        println!("  [ ] Four section groups (General, Appearance, Keybindings, Network)");
        println!("  [ ] Sections expand/collapse via disclosure triangle");
        println!("  [ ] Property values render as read-only text");
        println!("  [ ] Section rows span full width");
        println!("  [ ] Version row at root level (read-only)");
        println!();
        println!("Close window to exit.");
        println!("==================================================");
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
        AppConfig::new("PropertyEditor Demo (SPEC-HAL-260)")
            .with_size(WINDOW_WIDTH, WINDOW_HEIGHT),
    );
    app.run(PropertyEditorDemoScreen::new());
}
