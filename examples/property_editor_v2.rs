// =============================================================================
// SPEC-HAL-260A: PropertyEditor v2 — Multi-Column Showcase Demo (Step 4 §I3)
// =============================================================================
//
// Exercises every `PropertyValue` archetype across three columns:
//
//   Property (tree column, NonData)
//   Value    (Data — primary archetype values)
//   Type     (Data — per-row archetype-name labels, rendered read-only)
//
// Archetypes exercised:
//   - String       → TextField (SPEC-HAL-013 / 014)
//   - Integer      → SpinBox (SPEC-HAL-212)
//   - Float        → SpinBox (SPEC-HAL-212)
//   - Bool         → always-mounted Checkbox (SPEC-HAL-260A §6.2)
//   - Choice       → ComboBox (SPEC-HAL-201–206)
//   - Color        → ColorPickerField (SPEC-HAL-272)
//   - KeyBinding   → KeybindEditor (SPEC-HAL-329)
//   - ReadOnly     → display-only (used explicitly in About section)
//   - Section      → heading row (SPEC-HAL-260A §6.1, §14.3)
//
// Tree hierarchy: Section → Parent (`Margins`) → Children (`Left`, `Right`).
//
// Data flow (SPEC-HAL-260A §3 Data-Layer Sovereignty):
//   - `DemoSource` owns the entire data domain (nodes + cells + revision).
//   - PE reads via `PropertyDataSource::nodes()` and `CellSource::cell()`.
//   - Edits commit through `CellSource::commit_cell`; the source bumps
//     `revision` so subsequent paints observe the new value (live `cell()`
//     reads — no extra revision-driven rebuild needed for cell-value updates).
//
// Demo Law (`DAEDALUS.md` §4 Hard Law 12): `handle_input` returns `false`
// for every event. The demo does NOT consume Escape. The framework owns
// Escape for capture release and focus reset.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::layout::FlexParams;
use halcyon::core::paint::Color;
use halcyon::core::widget::Widget;
use halcyon::model::tabular::column::ColumnId;
use halcyon::prelude::*;
use halcyon::runtime::actions::Shortcut;
use halcyon::widgets::flex::Flex;
use halcyon::widgets::label::Label;
use halcyon::widgets::property_editor_v2::{
    Cell, CellSource, PropertyDataSource, PropertyEditor, PropertyNode, PropertyValue,
};
use halcyon::widgets::scroll_area::ScrollArea;

const WINDOW_WIDTH: f32 = 720.0;
const WINDOW_HEIGHT: f32 = 720.0;

// =============================================================================
// Synthetic in-memory PropertyDataSource.
// =============================================================================

struct DemoSource {
    /// Tree topology in pre-order traversal (SPEC-HAL-259 INV-HTS-PREORDER).
    nodes: Vec<PropertyNode>,
    /// 2D cell store keyed by `(row_id, column_id)`.
    cells: HashMap<(u64, ColumnId), Cell>,
    /// Monotonic revision; bumped on every successful `commit_cell`.
    revision: u64,
    /// Next available node identifier.
    next_id: u64,
    /// ColumnId for the primary Value column.
    value_col_id: ColumnId,
    /// ColumnId for the secondary Type column.
    type_col_id: ColumnId,
}

impl DemoSource {
    fn new(value_col_id: ColumnId, type_col_id: ColumnId) -> Self {
        let mut s = Self {
            nodes: Vec::new(),
            cells: HashMap::new(),
            revision: 1,
            next_id: 1,
            value_col_id,
            type_col_id,
        };
        s.populate();
        s
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn add_section(&mut self, label: &str) -> u64 {
        let id = self.alloc_id();
        self.nodes.push(PropertyNode {
            node_id: id,
            label: label.into(),
            parent_id: None,
            is_section: true,
        });
        id
    }

    fn add_property(
        &mut self,
        label: &str,
        parent_id: Option<u64>,
        value: PropertyValue,
        type_label: &str,
    ) -> u64 {
        let id = self.alloc_id();
        let editable = value.is_editable();
        self.nodes.push(PropertyNode {
            node_id: id,
            label: label.into(),
            parent_id,
            is_section: false,
        });
        self.cells
            .insert((id, self.value_col_id), Cell::new(value, editable));
        self.cells.insert(
            (id, self.type_col_id),
            Cell::read_only(PropertyValue::String(type_label.into())),
        );
        id
    }

    fn populate(&mut self) {
        // ---- Section: General -------------------------------------------------
        let general = self.add_section("General");
        self.add_property(
            "Application Name",
            Some(general),
            PropertyValue::String("Halcyon".into()),
            "String",
        );
        self.add_property(
            "Auto-save",
            Some(general),
            PropertyValue::Bool(true),
            "Bool",
        );
        self.add_property(
            "Save Interval (s)",
            Some(general),
            PropertyValue::Integer(300),
            "Integer",
        );

        // ---- Section: Appearance ---------------------------------------------
        let appearance = self.add_section("Appearance");
        self.add_property(
            "Theme",
            Some(appearance),
            PropertyValue::Choice {
                selected: 1,
                options: vec!["Light".into(), "Dark".into(), "System".into()],
            },
            "Choice",
        );
        self.add_property(
            "Accent Color",
            Some(appearance),
            PropertyValue::Color(Color::from_hex(0x4A90E2)),
            "Color",
        );
        self.add_property(
            "Opacity",
            Some(appearance),
            PropertyValue::Float(0.95),
            "Float",
        );

        // ---- Section: Bindings -----------------------------------------------
        let bindings = self.add_section("Bindings");
        self.add_property(
            "Save",
            Some(bindings),
            PropertyValue::KeyBinding(Shortcut::new(
                KeyCode::Character('s'),
                true,
                false,
                false,
                false,
            )),
            "KeyBinding",
        );
        self.add_property(
            "Quit",
            Some(bindings),
            PropertyValue::KeyBinding(Shortcut::new(
                KeyCode::Character('q'),
                true,
                false,
                false,
                false,
            )),
            "KeyBinding",
        );

        // ---- Section: Layout (3-level hierarchy: Section → Parent → Children)
        let layout = self.add_section("Layout");
        let margins = self.add_property(
            "Margins",
            Some(layout),
            PropertyValue::ReadOnly(Box::new(PropertyValue::String("(expand to edit)".into()))),
            "ReadOnly",
        );
        self.add_property("Left", Some(margins), PropertyValue::Integer(8), "Integer");
        self.add_property("Right", Some(margins), PropertyValue::Integer(8), "Integer");

        // ---- Section: About (explicit ReadOnly archetype) --------------------
        let about = self.add_section("About");
        self.add_property(
            "Version",
            Some(about),
            PropertyValue::ReadOnly(Box::new(PropertyValue::String("1.0.0".into()))),
            "ReadOnly",
        );
        self.add_property(
            "Build",
            Some(about),
            PropertyValue::ReadOnly(Box::new(PropertyValue::Integer(12345))),
            "ReadOnly",
        );
    }
}

impl CellSource for DemoSource {
    fn cell(&self, row_id: u64, column_id: ColumnId) -> Option<Cell> {
        self.cells.get(&(row_id, column_id)).cloned()
    }

    fn commit_cell(&mut self, row_id: u64, column_id: ColumnId, new_value: PropertyValue) -> bool {
        eprintln!(
            "[DemoSource] commit_cell row_id={} column_id={:?} value={}",
            row_id,
            column_id,
            new_value.display_text(),
        );
        let editable = new_value.is_editable();
        self.cells
            .insert((row_id, column_id), Cell::new(new_value, editable));
        self.revision += 1;
        true
    }

    fn revision(&self) -> u64 {
        self.revision
    }
}

impl PropertyDataSource for DemoSource {
    fn nodes(&self) -> Vec<PropertyNode> {
        self.nodes
            .iter()
            .map(|n| PropertyNode {
                node_id: n.node_id,
                label: n.label.clone(),
                parent_id: n.parent_id,
                is_section: n.is_section,
            })
            .collect()
    }
}

// =============================================================================
// Demo screen.
// =============================================================================

struct PEv2DemoScreen {
    /// Returned from `Screen::build` after the tree has been mounted once;
    /// the framework's signature requires an `&mut dyn Widget` even though
    /// composition happens via `cx.mount_child` + `cx.tree.add_child`.
    placeholder: Label,
    /// Guards against re-mounting the tree on every frame. PE holds internal
    /// state through `Rc<RefCell<PropertyEditorCore>>`; rebuilding every
    /// frame would discard that state.
    built: bool,
}

impl PEv2DemoScreen {
    fn new() -> Self {
        Self {
            placeholder: Label::new(""),
            built: false,
        }
    }
}

impl Screen for PEv2DemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if self.built {
            return &mut self.placeholder;
        }
        self.built = true;

        // Construct PE empty and configure columns via the SPEC §7.2 builders.
        let mut editor = PropertyEditor::new();
        editor.add_name_column("Property");
        let value_col_id = editor.add_value_column("Value");
        let type_col_id = editor.add_value_column("Type");

        // Build the synthetic data source with the allocated column IDs,
        // then register it with PE. PE's `set_data_source` performs the
        // initial-load `rebuild_hts_data` pipeline.
        let source = Rc::new(RefCell::new(DemoSource::new(value_col_id, type_col_id)));
        editor.set_data_source(source);

        // Extract the body widget before moving the editor into the tree.
        let body_widget = editor.create_body_widget();

        // Tree composition (mirrors v1 PE demo, adapted to v2):
        //   Root (Flex column)
        //     └─ PropertyEditor (flex 1.0)
        //          └─ ScrollArea
        //               └─ PropertyEditorBody
        let root = cx.mount_child(Box::new(Flex::column()));

        let editor_id = cx.tree.add_child(root, Box::new(editor), None, 0);
        cx.tree.set_flex(editor_id, FlexParams::flexible(1.0));

        let scroll_area = ScrollArea::new_unwired();
        let scroll_area_id = cx.tree.add_child(editor_id, Box::new(scroll_area), None, 0);

        let body_id = cx
            .tree
            .add_child(scroll_area_id, Box::new(body_widget), None, 0);

        if let Some(node) = cx.tree.node_mut(scroll_area_id) {
            if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                sa.wire_content(body_id);
            }
        }

        // Auto-focus PE so keyboard navigation works without an initial click.
        cx.tree.deferred_focus = Some(editor_id);

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        // DEMO LAW (DAEDALUS.md §4 Hard Law 12): demos do not consume any
        // input. The framework owns Escape (capture release / focus reset),
        // Tab (focus traversal), and all other framework keys.
        false
    }

    fn mark_rebuild(&mut self) {
        // SPEC-HAL-018 incremental-rebuild pattern: no-op. The `built: bool`
        // guard above ensures the widget tree is constructed exactly once
        // on the first frame; this no-op prevents the engine from setting
        // an internal "needs rebuild" flag that would later cause the
        // subtree to be cleared.
    }

    fn take_rebuild_flag(&mut self) -> bool {
        // SPEC-HAL-018 incremental-rebuild pattern: always return false so
        // the engine never clears and re-asks for the screen subtree.
        // Pairs with the `built: bool` guard in `build` and is required
        // because `PropertyEditorCore` carries interactive state
        // (selection, focused_column, edit_session) that would be
        // destroyed on per-frame reconstruction of `PropertyEditor`.
        false
    }
}

// =============================================================================
// Entry point.
// =============================================================================

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== PropertyEditor v2 Demo (SPEC-HAL-260A) ===");
    println!("Columns: Property (tree) | Value | Type");
    println!();
    println!("Archetypes demonstrated:");
    println!("  String, Integer, Float, Bool, Choice, Color,");
    println!("  KeyBinding, ReadOnly, Section, Hierarchy (Margins → Left+Right).");
    println!();
    println!("Keyboard (SPEC-HAL-260A §10.5):");
    println!("  h j k l    — row / column navigation");
    println!("  i / Enter  — begin edit on focused cell");
    println!("  Enter      — commit (inside editor)");
    println!("  Escape     — cancel edit / framework-owned outside edit");
    println!("  Space      — toggle Bool / expand-collapse parent / activate");
    println!("  Tab        — commit and advance to next cell");
    println!();
    println!("Bool cells: always-mounted Checkbox (toggle commits inline).");
    println!("Commits log to stderr.");
    println!("Close the window to exit (Escape never exits the demo).");
    println!("===============================================");
    println!();

    let app =
        App::new(AppConfig::new("PropertyEditor v2 Demo").with_size(WINDOW_WIDTH, WINDOW_HEIGHT));
    app.run(PEv2DemoScreen::new());
}
